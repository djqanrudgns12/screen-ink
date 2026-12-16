use crate::{adapters, chrome, tr_for, Ink};
use ink_app::{IslandEvent, IslandKind};
use ink_domain::output::{ImageQuality, SaveImageOpts};
use ink_domain::vault::{
    is_excluded_app, prepare_image_entry, prepare_text_entry, sha256_image_rgba, HandoffReason,
    IngestOutcome, TogglePinOutcome, VaultColorMeta, VaultEntry, VaultHandoff, VaultImageFormat,
    VaultIndex, VaultKind, VaultPolicy, VaultRetention, MAX_IMAGE_BLOB_BYTES, THUMB_MAX_EDGE,
};
use ink_store::VaultStore;
use serde::Serialize;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, Emitter, Manager, Runtime, WebviewUrl, WindowEvent};
#[cfg(any(target_os = "macos", test))]
use ink_domain::geometry::LogicalRect;
#[cfg(any(windows, test))]
use ink_domain::geometry::{Monitor, MonitorLayout, PhysPoint, PhysRect};

pub(crate) const CLIPBOARD: &str = "ink-clipboard";
pub(crate) const EVT_VAULT: &str = "screen-ink://vault";

const WIDGET_W: f64 = 472.0;
const WIDGET_H: f64 = 396.0;
const PAUSE_15M_MS: u64 = 15 * 60 * 1000;

fn now_epoch_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

fn new_entry_id(seq: &mut u64) -> String {
    *seq = seq.wrapping_add(1);
    format!("v_{}_{}", now_epoch_ms(), *seq)
}

fn asset_base_url() -> &'static str {
    if cfg!(windows) {
        "http://ink.localhost/vault"
    } else {
        "ink://localhost/vault"
    }
}

const MIN_FREE_DISK_BYTES_FOR_IMAGE: u64 = 1_073_741_824;

pub(crate) fn has_enough_disk_space_for_image(free_bytes: Option<u64>) -> bool {
    match free_bytes {
        Some(b) => b >= MIN_FREE_DISK_BYTES_FOR_IMAGE,
        None => true,
    }
}

fn free_disk_bytes_for_vault(dir: &std::path::Path) -> Option<u64> {
    #[cfg(target_os = "macos")]
    {
        ink_platform_macos::recorder::free_bytes(dir)
    }
    #[cfg(windows)]
    {
        ink_platform_windows::recorder::free_bytes(dir)
    }
    #[cfg(all(not(windows), not(target_os = "macos")))]
    {
        let _ = dir;
        None
    }
}

/// 프런트엔드(`ClipboardPage` · `ClipboardVaultWindow`)로 전달하는 스냅샷 DTO.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VaultEntryDto {
    pub id: String,
    pub kind: VaultKind,
    pub created_at: u64,
    pub updated_at: u64,
    pub pinned: bool,
    pub bytes: u64,
    pub preview: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    pub truncated: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color: Option<VaultColorMeta>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub image: Option<VaultImageDto>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VaultImageDto {
    pub width: u32,
    pub height: u32,
    pub format: VaultImageFormat,
    pub has_alpha: bool,
    pub thumb_url: String,
    pub blob_url: String,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VaultSnapshot {
    pub enabled: bool,
    pub paused: bool,
    pub paused_until: Option<u64>,
    pub pause_indefinite: bool,
    pub access_denied: bool,
    pub total_bytes: u64,
    pub max_items: usize,
    pub pinned_count: usize,
    pub auto_paste: bool,
    pub retention: VaultRetention,
    pub storage_degraded: bool,
    pub entries: Vec<VaultEntryDto>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VaultCopyResult {
    pub ok: bool,
    pub auto_pasted: bool,
}

#[derive(Default)]
struct SelfCopyGuard {
    last_seq: Option<i64>,
    last_sha256: Option<String>,
    expires_at: Option<Instant>,
}

impl SelfCopyGuard {
    fn arm_before_write(&mut self, sha256: String) {
        self.last_sha256 = Some(sha256);
        self.expires_at = Some(Instant::now() + Duration::from_millis(800));
    }

    fn mark_after_write(&mut self, seq: i64) {
        self.last_seq = Some(seq);
        self.expires_at = Some(Instant::now() + Duration::from_millis(800));
    }

    fn matches_seq(&self, seq: i64) -> bool {
        self.expires_at.is_some_and(|exp| Instant::now() <= exp) && self.last_seq == Some(seq)
    }

    fn matches_sha(&self, sha256: &str) -> bool {
        self.expires_at.is_some_and(|exp| Instant::now() <= exp)
            && self.last_sha256.as_deref() == Some(sha256)
    }
}

enum WatcherHandle {
    #[cfg(windows)]
    Win(ink_platform_windows::clipboard::WindowsClipboardWatcher),
    #[cfg(target_os = "macos")]
    Mac(ink_platform_macos::clipboard::MacClipboardWatcher),
    #[allow(dead_code)]
    None,
}

impl WatcherHandle {
    fn set_active(&self, active: bool) {
        match self {
            #[cfg(windows)]
            Self::Win(w) => w.set_active(active),
            #[cfg(target_os = "macos")]
            Self::Mac(w) => w.set_active(active),
            Self::None => {
                let _ = active;
            }
        }
    }
}

struct VaultRuntime {
    store: VaultStore,
    index: VaultIndex,
    policy: VaultPolicy,
    access_denied: bool,
    blur_guard: bool,
    next_seq: u64,
    self_copy: SelfCopyGuard,
    pending_update_restored: usize,
    exit_handoff: Option<HandoffReason>,
    watcher: WatcherHandle,
    dirty_index: bool,
    pending_file_deletes: Vec<String>,
    session_ephemeral_images: HashSet<String>,
}

enum VaultJob {
    OsClipboardChanged(i64),
    ExpireCheck,
}

/// 클립보드 보관함 상태·직렬 수집 워커 관리기. `Ink::lock()` 보유 중 절대 호출하지 않는다.
pub(crate) struct VaultManager {
    rt: Mutex<VaultRuntime>,
    worker_tx: Mutex<Option<mpsc::Sender<VaultJob>>>,
}

impl VaultManager {
    pub(crate) fn new(data_dir: &PathBuf) -> Self {
        let store = VaultStore::new(data_dir);
        Self {
            rt: Mutex::new(VaultRuntime {
                store,
                index: VaultIndex::default(),
                policy: VaultPolicy::default(),
                access_denied: false,
                blur_guard: false,
                next_seq: 1,
                self_copy: SelfCopyGuard::default(),
                pending_update_restored: 0,
                exit_handoff: None,
                watcher: WatcherHandle::None,
                dirty_index: false,
                pending_file_deletes: Vec::new(),
                session_ephemeral_images: HashSet::new(),
            }),
            worker_tx: Mutex::new(None),
        }
    }

    fn snapshot_locked(rt: &VaultRuntime, now_ms: u64) -> VaultSnapshot {
        let base = asset_base_url();
        let paused = rt.index.is_paused_at(now_ms);
        let total_bytes = rt.index.total_bytes();
        let pinned_count = rt.index.pinned_count();
        let entries = rt
            .index
            .entries
            .iter()
            .map(|e| VaultEntryDto {
                id: e.id.clone(),
                kind: e.kind,
                created_at: e.created_at,
                updated_at: e.updated_at,
                pinned: e.pinned,
                bytes: e.bytes,
                preview: e.preview.clone(),
                text: e.text.clone(),
                truncated: e.truncated,
                color: e.color.clone(),
                image: e.image.as_ref().map(|img| VaultImageDto {
                    width: img.width,
                    height: img.height,
                    format: img.format,
                    has_alpha: img.has_alpha,
                    thumb_url: format!("{base}/thumb/{}?v={}", e.id, e.updated_at),
                    blob_url: format!("{base}/blob/{}?v={}", e.id, e.updated_at),
                }),
            })
            .collect();

        VaultSnapshot {
            enabled: rt.policy.enabled,
            paused,
            paused_until: rt.index.paused_until,
            pause_indefinite: rt.index.pause_indefinite,
            access_denied: rt.access_denied,
            total_bytes,
            max_items: rt.policy.max_items,
            pinned_count,
            auto_paste: rt.policy.auto_paste,
            retention: rt.policy.retention,
            storage_degraded: rt.store.is_preserve_mode(),
            entries,
        }
    }

    pub(crate) fn snapshot(&self) -> VaultSnapshot {
        let now_ms = now_epoch_ms();
        let mut rt_guard = self.rt.lock().unwrap_or_else(|e| e.into_inner());
        let rt = &mut *rt_guard;
        let expired_pause = rt.index.refresh_pause(now_ms);
        let pruned = rt.index.prune_expired(rt.policy.retention, now_ms);
        if expired_pause || !pruned.is_empty() || rt.dirty_index || !rt.pending_file_deletes.is_empty() {
            if expired_pause || !pruned.is_empty() {
                rt.index.sort_entries();
            }
            commit_index_and_gc(rt, pruned);
        }
        Self::snapshot_locked(rt, now_ms)
    }

    pub(crate) fn set_blur_guard(&self, active: bool) {
        self.rt.lock().unwrap_or_else(|e| e.into_inner()).blur_guard = active;
    }

    pub(crate) fn is_blur_guarded(&self) -> bool {
        self.rt.lock().unwrap_or_else(|e| e.into_inner()).blur_guard
    }
}

/// 보관함 스냅숏을 받을 창. 트레이 팝오버는 열려 있을 때만(숨은 동안은 깨우지 않고, 열 때 한 번 받는다).
fn is_vault_event_target(label: &str, popover_open: bool) -> bool {
    matches!(label, CLIPBOARD | crate::SETTINGS) || (popover_open && label == crate::POPOVER)
}

fn emit_vault_snapshot<R: Runtime>(app: &AppHandle<R>, snap: &VaultSnapshot) {
    let popover_open = crate::windows::is_popover_open();
    let _ = crate::emit_to_labels(app, EVT_VAULT, snap, |label| is_vault_event_target(label, popover_open));
}

/// 트레이 팝오버를 열기 직전 지금 보관함 상태를 한 번 보낸다(숨은 동안 건너뛴 변경을 따라잡는다).
/// `Ink::lock()`을 쥔 채 부르지 않는다.
pub(crate) fn emit_snapshot_to_popover<R: Runtime>(app: &AppHandle<R>) {
    if let Some(mgr) = app.try_state::<Arc<VaultManager>>() {
        let snap = mgr.snapshot();
        let _ = app.emit_to(crate::POPOVER, EVT_VAULT, &snap);
    }
}

fn emit_island_msg<R: Runtime>(app: &AppHandle<R>, kind: IslandKind, text: String) {
    let h = app.clone();
    let _ = app.run_on_main_thread(move || {
        if let Some(ink) = h.try_state::<Ink>() {
            ink.lock().island(IslandEvent::new(kind, text));
        }
    });
}

fn lang_for_app<R: Runtime>(app: &AppHandle<R>) -> ink_domain::i18n::Lang {
    app.try_state::<Ink>()
        .map(|ink| ink.lock().lang())
        .unwrap_or_default()
}

struct StartupReconcileOutcome {
    index: VaultIndex,
    updated_restored_count: usize,
    dirty_index: bool,
    pending_file_deletes: Vec<String>,
}

fn push_pending_deletes(queue: &mut Vec<String>, ids: Vec<String>) {
    for id in ids {
        if !queue.iter().any(|existing| existing == &id) {
            queue.push(id);
        }
    }
}

fn touch_used_locked(rt: &mut VaultRuntime, id: &str, now_ms: u64) -> bool {
    if rt.index.touch_used(id, now_ms) {
        rt.dirty_index = true;
        true
    } else {
        false
    }
}

/// 인덱스를 먼저 디스크에 저장하고, 성공한 뒤에만 연결된 블롭·썸네일 파일을 삭제한다.
/// - 보존 모드에서는 기존 디스크 파일(`index.json`·기존 `blobs/`·`thumbs/`)을 건드리지 않고
///   이번 세션에 만든 임시 이미지만 정리한다.
/// - 일반 모드에서 인덱스 저장이 실패하면 메모리는 유지하고 `dirty_index`와 대기 큐에 남겨 재시도한다.
fn commit_index_and_gc(rt: &mut VaultRuntime, removed_ids: Vec<String>) -> bool {
    push_pending_deletes(&mut rt.pending_file_deletes, removed_ids);

    if rt.store.is_preserve_mode() {
        let pending = std::mem::take(&mut rt.pending_file_deletes);
        for id in pending {
            if rt.session_ephemeral_images.remove(&id) {
                rt.store.remove_entry_files(&id);
            }
        }
        rt.dirty_index = false;
        return true;
    }

    match rt.store.save_index(&rt.index) {
        Ok(()) => {
            let pending = std::mem::take(&mut rt.pending_file_deletes);
            for id in pending {
                rt.store.remove_entry_files(&id);
            }
            rt.dirty_index = false;
            true
        }
        Err(e) => {
            log::warn!("clipboard vault save_index failed (deferred gc): {e}");
            rt.dirty_index = true;
            false
        }
    }
}

/// 앱 기동 시 인덱스 로드·정산·저장을 수행하고 저장 성공 뒤에만 만료·고아 파일을 정리한다.
/// 읽기 오류·손상·상위 스키마로 원본 보호 모드가 켜지면 `handoff.json`·`index.json`·`blobs/`·`thumbs/`를 건드리지 않는다.
fn reconcile_store_on_startup(
    store: &VaultStore,
    policy: &VaultPolicy,
    current_ver: &str,
    now_ms: u64,
) -> StartupReconcileOutcome {
    let loaded = store.load_index_checked();
    if let Some(warn) = loaded.warning() {
        log::warn!("clipboard vault index preserved after load failure: {warn}");
    }
    if loaded.is_preserved() {
        return StartupReconcileOutcome {
            index: VaultIndex::default(),
            updated_restored_count: 0,
            dirty_index: false,
            pending_file_deletes: Vec::new(),
        };
    }
    let mut index = loaded.index;
    let handoff = store.take_handoff();
    let reconcile = index.reconcile_startup(current_ver, policy.retention, handoff.as_ref(), now_ms);
    let mut removed = reconcile.removed_ids;
    removed.extend(index.apply_policy(policy, now_ms));

    match store.save_index(&index) {
        Ok(()) => {
            for id in &removed {
                store.remove_entry_files(id);
            }
            let gc_count = store.gc_orphans(&index);
            if gc_count > 0 {
                log::info!("clipboard vault startup gc removed {gc_count} orphan files");
            }
            StartupReconcileOutcome {
                index,
                updated_restored_count: reconcile.updated_restored_count,
                dirty_index: false,
                pending_file_deletes: Vec::new(),
            }
        }
        Err(e) => {
            log::warn!("clipboard vault startup save_index failed (deferred gc): {e}");
            StartupReconcileOutcome {
                index,
                updated_restored_count: reconcile.updated_restored_count,
                dirty_index: true,
                pending_file_deletes: removed,
            }
        }
    }
}

/// 앱 설정/인덱스 로드, 업데이트 보존 판정, 고아 정리, OS 감시자 기동.
pub(crate) fn init_on_setup<R: Runtime>(app: &AppHandle<R>, data_dir: &PathBuf) {
    let mgr = Arc::new(VaultManager::new(data_dir));
    let (policy, current_ver) = {
        let ink = app.state::<Ink>();
        let svc = ink.lock();
        (
            VaultPolicy::from_settings(svc.settings()),
            app.package_info().version.to_string(),
        )
    };

    let now_ms = now_epoch_ms();
    let (restored_after_update, should_watch) = {
        let mut rt = mgr.rt.lock().unwrap_or_else(|e| e.into_inner());
        let outcome = reconcile_store_on_startup(&rt.store, &policy, &current_ver, now_ms);
        let watch = policy.enabled && !outcome.index.is_paused_at(now_ms);
        rt.policy = policy;
        rt.pending_update_restored = outcome.updated_restored_count;
        rt.dirty_index = outcome.dirty_index;
        rt.pending_file_deletes = outcome.pending_file_deletes;
        rt.index = outcome.index;
        (outcome.updated_restored_count, watch)
    };

    let (tx, rx) = mpsc::channel::<VaultJob>();
    *mgr.worker_tx.lock().unwrap_or_else(|e| e.into_inner()) = Some(tx.clone());

    let app_w = app.clone();
    let mgr_w = mgr.clone();
    if let Err(e) = std::thread::Builder::new()
        .name("shookshok-vault-worker".into())
        .spawn(move || run_vault_worker(app_w, mgr_w, rx))
    {
        log::error!("spawn vault worker failed: {e}");
    }

    let watcher = start_os_watcher(should_watch, tx.clone());
    mgr.rt.lock().unwrap_or_else(|e| e.into_inner()).watcher = watcher;

    // 시간 경과 일시정지 복귀 및 수명 만료 확인용 저부하 주기 확인(30초)
    let tx_timer = tx;
    tauri::async_runtime::spawn(async move {
        loop {
            tokio::time::sleep(Duration::from_secs(30)).await;
            if tx_timer.send(VaultJob::ExpireCheck).is_err() {
                break;
            }
        }
    });

    app.manage(mgr);

    if restored_after_update > 0 {
        let h = app.clone();
        tauri::async_runtime::spawn(async move {
            tokio::time::sleep(Duration::from_millis(1400)).await;
            let Some(mgr) = h.try_state::<Arc<VaultManager>>() else {
                return;
            };
            let count = {
                let mut rt = mgr.rt.lock().unwrap_or_else(|e| e.into_inner());
                let n = rt.pending_update_restored;
                rt.pending_update_restored = 0;
                n
            };
            if count > 0 {
                let lang = lang_for_app(&h);
                let msg = tr_for(lang, "island.vault.preservedAfterUpdate")
                    .replace("{n}", &count.to_string());
                emit_island_msg(&h, IslandKind::Info, msg);
            }
        });
    }
}

fn start_os_watcher(active: bool, tx: mpsc::Sender<VaultJob>) -> WatcherHandle {
    #[cfg(windows)]
    {
        match ink_platform_windows::clipboard::WindowsClipboardWatcher::start(active, move |seq| {
            let _ = tx.send(VaultJob::OsClipboardChanged(seq as i64));
        }) {
            Ok(w) => WatcherHandle::Win(w),
            Err(e) => {
                log::warn!("windows clipboard watcher failed: {e}");
                WatcherHandle::None
            }
        }
    }
    #[cfg(target_os = "macos")]
    {
        match ink_platform_macos::clipboard::MacClipboardWatcher::start(active, move |cc| {
            let _ = tx.send(VaultJob::OsClipboardChanged(cc as i64));
        }) {
            Ok(w) => WatcherHandle::Mac(w),
            Err(e) => {
                log::warn!("macos clipboard watcher failed: {e}");
                WatcherHandle::None
            }
        }
    }
    #[cfg(all(not(windows), not(target_os = "macos")))]
    {
        let _ = (active, tx);
        WatcherHandle::None
    }
}

fn refresh_watcher_active(rt: &mut VaultRuntime, now_ms: u64) {
    rt.index.refresh_pause(now_ms);
    let active = rt.policy.enabled && !rt.index.is_paused_at(now_ms);
    rt.watcher.set_active(active);
}

fn run_vault_worker<R: Runtime>(app: AppHandle<R>, mgr: Arc<VaultManager>, rx: mpsc::Receiver<VaultJob>) {
    while let Ok(job) = rx.recv() {
        match job {
            VaultJob::OsClipboardChanged(seq) => handle_os_clipboard_change(&app, &mgr, seq),
            VaultJob::ExpireCheck => handle_expire_check(&app, &mgr),
        }
    }
}

fn handle_expire_check<R: Runtime>(app: &AppHandle<R>, mgr: &VaultManager) {
    let now_ms = now_epoch_ms();
    let snap = {
        let mut rt_guard = mgr.rt.lock().unwrap_or_else(|e| e.into_inner());
        let rt = &mut *rt_guard;
        let pause_changed = rt.index.refresh_pause(now_ms);
        let removed = rt.index.prune_expired(rt.policy.retention, now_ms);
        if pause_changed {
            refresh_watcher_active(rt, now_ms);
        }
        let list_changed = pause_changed || !removed.is_empty();
        if !list_changed && !rt.dirty_index && rt.pending_file_deletes.is_empty() {
            return;
        }
        if list_changed {
            rt.index.sort_entries();
        }
        commit_index_and_gc(rt, removed);
        if !list_changed {
            return;
        }
        VaultManager::snapshot_locked(rt, now_ms)
    };
    emit_vault_snapshot(app, &snap);
}

fn handle_os_clipboard_change<R: Runtime>(app: &AppHandle<R>, mgr: &VaultManager, seq: i64) {
    let now_ms = now_epoch_ms();
    let policy = {
        let mut rt = mgr.rt.lock().unwrap_or_else(|e| e.into_inner());
        refresh_watcher_active(&mut rt, now_ms);
        if !rt.policy.enabled || rt.index.is_paused_at(now_ms) {
            return;
        }
        if rt.self_copy.matches_seq(seq) {
            return;
        }
        rt.policy.clone()
    };

    enum ReadPayload {
        Skip,
        #[allow(dead_code)]
        AccessDenied,
        Text {
            raw: String,
            owner_app: Option<String>,
        },
        Image {
            w: u32,
            h: u32,
            bgra: Vec<u8>,
            has_alpha: bool,
            owner_app: Option<String>,
        },
    }

    let payload = {
        #[cfg(windows)]
        {
            let owner = adapters::clipboard_owner(app);
            let (_, res) = ink_platform_windows::clipboard::read_for_vault(
                owner,
                policy.ignore_concealed,
                |bytes| {
                    adapters::decode_png_for_pin(bytes)
                        .map_err(ink_platform_windows::clipboard::DibError::Invalid)
                },
            );
            match res {
                ink_platform_windows::clipboard::VaultClipboardRead::Text { raw, owner_app } => {
                    ReadPayload::Text { raw, owner_app }
                }
                ink_platform_windows::clipboard::VaultClipboardRead::Image {
                    w,
                    h,
                    bgra,
                    has_alpha,
                    owner_app,
                } => ReadPayload::Image {
                    w,
                    h,
                    bgra,
                    has_alpha,
                    owner_app,
                },
                ink_platform_windows::clipboard::VaultClipboardRead::Empty
                | ink_platform_windows::clipboard::VaultClipboardRead::IgnoredFile
                | ink_platform_windows::clipboard::VaultClipboardRead::Concealed => ReadPayload::Skip,
                ink_platform_windows::clipboard::VaultClipboardRead::TooLarge => {
                    let lang = lang_for_app(app);
                    emit_island_msg(
                        app,
                        IslandKind::Problem,
                        tr_for(lang, "island.vault.imageTooLargeBytes"),
                    );
                    ReadPayload::Skip
                }
                ink_platform_windows::clipboard::VaultClipboardRead::Error(e) => {
                    log::debug!("clipboard vault win read skip: {e}");
                    ReadPayload::Skip
                }
            }
        }
        #[cfg(target_os = "macos")]
        {
            let (_, res) = ink_platform_macos::clipboard::read_for_vault(policy.ignore_concealed);
            match res {
                ink_platform_macos::clipboard::VaultClipboardRead::AccessDenied => {
                    ReadPayload::AccessDenied
                }
                ink_platform_macos::clipboard::VaultClipboardRead::Text { raw, owner_app } => {
                    ReadPayload::Text { raw, owner_app }
                }
                ink_platform_macos::clipboard::VaultClipboardRead::Image {
                    w,
                    h,
                    bgra,
                    has_alpha,
                    owner_app,
                } => ReadPayload::Image {
                    w,
                    h,
                    bgra,
                    has_alpha,
                    owner_app,
                },
                ink_platform_macos::clipboard::VaultClipboardRead::Empty
                | ink_platform_macos::clipboard::VaultClipboardRead::IgnoredFile
                | ink_platform_macos::clipboard::VaultClipboardRead::Concealed => ReadPayload::Skip,
                ink_platform_macos::clipboard::VaultClipboardRead::TooLarge => {
                    let lang = lang_for_app(app);
                    emit_island_msg(
                        app,
                        IslandKind::Problem,
                        tr_for(lang, "island.vault.imageTooLargeBytes"),
                    );
                    ReadPayload::Skip
                }
                ink_platform_macos::clipboard::VaultClipboardRead::Error(e) => {
                    log::debug!("clipboard vault mac read skip: {e}");
                    ReadPayload::Skip
                }
            }
        }
        #[cfg(all(not(windows), not(target_os = "macos")))]
        {
            let _ = (app, seq, &policy);
            ReadPayload::Skip
        }
    };

    match payload {
        ReadPayload::Skip => (),
        ReadPayload::AccessDenied => {
            let snap = {
                let mut rt = mgr.rt.lock().unwrap_or_else(|e| e.into_inner());
                rt.access_denied = true;
                rt.watcher.set_active(false);
                VaultManager::snapshot_locked(&rt, now_ms)
            };
            emit_vault_snapshot(app, &snap);
            let lang = lang_for_app(app);
            emit_island_msg(app, IslandKind::Problem, tr_for(lang, "island.vault.accessDenied"));
        }
        ReadPayload::Text { raw, owner_app } => {
            if is_excluded_app(&policy.excluded_apps, owner_app.as_deref()) {
                return;
            }
            let raw_sha = ink_domain::vault::sha256_hex(raw.as_bytes());
            let mut rt = mgr.rt.lock().unwrap_or_else(|e| e.into_inner());
            rt.access_denied = false;
            if rt.self_copy.matches_sha(&raw_sha) {
                return;
            }
            let id = new_entry_id(&mut rt.next_seq);
            let Some(entry) = prepare_text_entry(id, &raw, now_ms) else {
                return;
            };
            let current_policy = rt.policy.clone();
            match rt.index.ingest(entry, &current_policy, now_ms) {
                IngestOutcome::Inserted { evicted_ids, .. } => {
                    commit_index_and_gc(&mut rt, evicted_ids);
                    let snap = VaultManager::snapshot_locked(&rt, now_ms);
                    drop(rt);
                    emit_vault_snapshot(app, &snap);
                }
                IngestOutcome::Promoted { .. } => {
                    commit_index_and_gc(&mut rt, Vec::new());
                    let snap = VaultManager::snapshot_locked(&rt, now_ms);
                    drop(rt);
                    emit_vault_snapshot(app, &snap);
                }
            }
        }
        ReadPayload::Image {
            w,
            h,
            bgra,
            has_alpha,
            owner_app,
        } => {
            if is_excluded_app(&policy.excluded_apps, owner_app.as_deref()) {
                return;
            }
            if !ink_domain::vault::image_within_limits(w, h) {
                let lang = lang_for_app(app);
                emit_island_msg(
                    app,
                    IslandKind::Problem,
                    tr_for(lang, "island.vault.imageTooLargeDim"),
                );
                return;
            }

            let sha256 = sha256_image_rgba(w, h, &bgra);
            let vault_root = {
                let mut rt = mgr.rt.lock().unwrap_or_else(|e| e.into_inner());
                rt.access_denied = false;
                if rt.self_copy.matches_sha(&sha256) {
                    return;
                }
                if rt.index.promote_if_duplicate(&sha256, now_ms).is_some() {
                    commit_index_and_gc(&mut rt, Vec::new());
                    let snap = VaultManager::snapshot_locked(&rt, now_ms);
                    drop(rt);
                    emit_vault_snapshot(app, &snap);
                    return;
                }
                rt.store.root().to_path_buf()
            };

            let free_bytes = free_disk_bytes_for_vault(&vault_root);
            if !has_enough_disk_space_for_image(free_bytes) {
                log::warn!(
                    "clipboard vault skipped image ingest due to low free disk space: {:?} bytes at {:?}",
                    free_bytes,
                    vault_root
                );
                return;
            }

            let real_alpha = has_alpha && ink_domain::image::has_any_transparency(&bgra);
            let format = if real_alpha {
                VaultImageFormat::Png
            } else {
                VaultImageFormat::Webp
            };
            let encoded_blob = match format {
                VaultImageFormat::Png => adapters::encode_png_preserving_alpha(w, h, &bgra, true),
                VaultImageFormat::Webp => adapters::encode_webp(w, h, &bgra, ImageQuality::Sharp, false),
            };
            let Ok(blob_bytes) = encoded_blob else {
                return;
            };
            if blob_bytes.len() > MAX_IMAGE_BLOB_BYTES {
                let lang = lang_for_app(app);
                emit_island_msg(
                    app,
                    IslandKind::Problem,
                    tr_for(lang, "island.vault.imageTooLargeBytes"),
                );
                return;
            }

            let scale = (THUMB_MAX_EDGE as f64 / w as f64)
                .min(THUMB_MAX_EDGE as f64 / h as f64)
                .min(1.0);
            let tw = ((w as f64 * scale).round() as u32).max(1);
            let th = ((h as f64 * scale).round() as u32).max(1);
            let thumb_bgra = if tw < w || th < h {
                ink_domain::image::downscale_premul(w, h, &bgra, tw, th)
            } else {
                bgra
            };
            let Ok(thumb_bytes) =
                adapters::encode_webp(tw, th, &thumb_bgra, ImageQuality::Balanced, real_alpha)
            else {
                return;
            };

            let (store, id) = {
                let mut rt = mgr.rt.lock().unwrap_or_else(|e| e.into_inner());
                let id = new_entry_id(&mut rt.next_seq);
                (rt.store.clone(), id)
            };

            if store.write_blob(&id, format, &blob_bytes).is_err()
                || store.write_thumb(&id, &thumb_bytes).is_err()
            {
                store.remove_entry_files(&id);
                return;
            }

            let entry = prepare_image_entry(
                id.clone(),
                sha256,
                w,
                h,
                format,
                real_alpha,
                blob_bytes.len() as u64,
                thumb_bytes.len() as u64,
                now_ms,
            );

            let mut rt = mgr.rt.lock().unwrap_or_else(|e| e.into_inner());
            if rt.store.is_preserve_mode() {
                rt.session_ephemeral_images.insert(id.clone());
            }
            let current_policy = rt.policy.clone();
            match rt.index.ingest(entry, &current_policy, now_ms) {
                IngestOutcome::Inserted { evicted_ids, .. } => {
                    commit_index_and_gc(&mut rt, evicted_ids);
                    let snap = VaultManager::snapshot_locked(&rt, now_ms);
                    drop(rt);
                    emit_vault_snapshot(app, &snap);
                }
                IngestOutcome::Promoted { .. } => {
                    rt.session_ephemeral_images.remove(&id);
                    store.remove_entry_files(&id);
                    commit_index_and_gc(&mut rt, Vec::new());
                    let snap = VaultManager::snapshot_locked(&rt, now_ms);
                    drop(rt);
                    emit_vault_snapshot(app, &snap);
                }
            }
        }
    }
}

pub(crate) fn sync_policy<R: Runtime>(app: &AppHandle<R>, policy: VaultPolicy) {
    let Some(mgr) = app.try_state::<Arc<VaultManager>>() else {
        return;
    };
    let now_ms = now_epoch_ms();
    let snap = {
        let mut rt = mgr.rt.lock().unwrap_or_else(|e| e.into_inner());
        if rt.policy == policy {
            return;
        }
        let removed = rt.index.apply_policy(&policy, now_ms);
        rt.policy = policy;
        refresh_watcher_active(&mut rt, now_ms);
        if rt.policy.enabled && !rt.index.is_paused_at(now_ms) {
            rt.access_denied = false;
        }
        commit_index_and_gc(&mut rt, removed);
        VaultManager::snapshot_locked(&rt, now_ms)
    };
    emit_vault_snapshot(app, &snap);
}

#[cfg_attr(not(any(target_os = "macos", all(windows, feature = "exe-updater"))), allow(dead_code))]
pub(crate) fn mark_update_handoff<R: Runtime>(app: &AppHandle<R>) {
    mark_handoff(app, HandoffReason::Update);
}

pub(crate) fn mark_relaunch_handoff<R: Runtime>(app: &AppHandle<R>) {
    mark_handoff(app, HandoffReason::Relaunch);
}

fn mark_handoff<R: Runtime>(app: &AppHandle<R>, reason: HandoffReason) {
    let Some(mgr) = app.try_state::<Arc<VaultManager>>() else {
        return;
    };
    let mut rt = mgr.rt.lock().unwrap_or_else(|e| e.into_inner());
    rt.exit_handoff = Some(reason);
    if rt.store.is_preserve_mode() {
        return;
    }
    let handoff = VaultHandoff {
        reason,
        from_version: app.package_info().version.to_string(),
        written_at: now_epoch_ms(),
    };
    if let Err(e) = rt.store.write_handoff(&handoff) {
        log::warn!("clipboard vault {reason:?} handoff write failed: {e}");
    }
    if !commit_index_and_gc(&mut rt, Vec::new()) {
        log::warn!("clipboard vault {reason:?} index save failed");
    }
}

pub(crate) fn on_exit<R: Runtime>(app: &AppHandle<R>) {
    let Some(mgr) = app.try_state::<Arc<VaultManager>>() else {
        return;
    };
    let (removed, clear_os) = {
        let mut rt_guard = mgr.rt.lock().unwrap_or_else(|e| e.into_inner());
        let rt = &mut *rt_guard;
        rt.watcher.set_active(false);
        if let Some(reason) = rt.exit_handoff {
            if !commit_index_and_gc(rt, Vec::new()) {
                log::warn!("clipboard vault {reason:?} exit index save failed");
            }
            return;
        }
        let purged = rt.index.on_explicit_quit(rt.policy.retention);
        let had_purged = !purged.is_empty();
        let mut to_gc = purged;
        if rt.store.is_preserve_mode() {
            let ephem: Vec<String> = rt.session_ephemeral_images.iter().cloned().collect();
            push_pending_deletes(&mut to_gc, ephem);
        }
        commit_index_and_gc(rt, to_gc);
        (
            had_purged,
            rt.policy.retention == VaultRetention::Session && rt.policy.clear_os_on_purge,
        )
    };
    if removed && clear_os {
        clear_os_clipboard(app);
    }
}

fn clear_os_clipboard<R: Runtime>(app: &AppHandle<R>) {
    #[cfg(windows)]
    {
        let owner = adapters::clipboard_owner(app);
        let _ = ink_platform_windows::clipboard::clear_clipboard(owner);
    }
    #[cfg(target_os = "macos")]
    {
        let _ = app;
        ink_platform_macos::clipboard::clear_clipboard();
    }
    #[cfg(all(not(windows), not(target_os = "macos")))]
    {
        let _ = app;
    }
}

pub(crate) fn read_asset<R: Runtime>(app: &AppHandle<R>, kind: &str, id: &str) -> Option<(&'static str, Vec<u8>)> {
    let mgr = app.try_state::<Arc<VaultManager>>()?;
    let rt = mgr.rt.lock().unwrap_or_else(|e| e.into_inner());
    let entry = rt.index.entries.iter().find(|e| e.id == id)?;
    let img = entry.image.as_ref()?;
    let fmt = img.format;
    let store = rt.store.clone();
    drop(rt);
    match kind {
        "thumb" => store.read_thumb(id).map(|b| ("image/webp", b)),
        "blob" => {
            let mime = match fmt {
                VaultImageFormat::Webp => "image/webp",
                VaultImageFormat::Png => "image/png",
            };
            store.read_blob(id, fmt).map(|b| (mime, b))
        }
        _ => None,
    }
}

pub(crate) type DecodedVaultImage = (u32, u32, Vec<u8>, bool, Option<Vec<u8>>);

pub(crate) fn decode_entry_bgra(
    store: &VaultStore,
    entry: &VaultEntry,
) -> Result<DecodedVaultImage, String> {
    let img = entry.image.as_ref().ok_or_else(|| "not an image entry".to_string())?;
    let bytes = store
        .read_blob(&entry.id, img.format)
        .ok_or_else(|| "vault image blob missing".to_string())?;
    match img.format {
        VaultImageFormat::Png => {
            let (w, h, bgra, has_alpha) = adapters::decode_png_for_pin(&bytes)?;
            Ok((w, h, bgra, has_alpha, Some(bytes)))
        }
        VaultImageFormat::Webp => {
            let decoded = webp::Decoder::new(&bytes)
                .decode()
                .ok_or_else(|| "webp decode failed".to_string())?;
            let (w, h) = (decoded.width(), decoded.height());
            let alpha = decoded.is_alpha();
            let raw = &*decoded;
            let px = (w as usize)
                .checked_mul(h as usize)
                .ok_or_else(|| "image overflow".to_string())?;
            let mut bgra = Vec::with_capacity(px * 4);
            if alpha {
                for c in raw.chunks_exact(4) {
                    bgra.extend_from_slice(&[c[2], c[1], c[0], c[3]]);
                }
            } else {
                for c in raw.chunks_exact(3) {
                    bgra.extend_from_slice(&[c[2], c[1], c[0], 255]);
                }
            }
            Ok((w, h, bgra, alpha, None))
        }
    }
}

#[cfg(target_os = "macos")]
fn register_recording_exclusion(ns: *mut std::ffi::c_void) {
    if !crate::qa_capturable() {
        if let Some(id) = ink_platform_macos::window::window_number(ns) {
            ink_platform_macos::recorder::set_clipboard_recorder_exclude_window(id);
        }
    }
}

pub(crate) fn build_window<R: Runtime>(app: &AppHandle<R>) -> tauri::Result<tauri::WebviewWindow<R>> {
    let dark = chrome::is_dark_for_app(app);
    let mut builder = crate::app_window(app, CLIPBOARD, WebviewUrl::App("index.html?view=clipboard".into()))
        .title(crate::tr(app, "plugin.window.clipboard"))
        .inner_size(WIDGET_W, WIDGET_H)
        .resizable(false)
        .decorations(false)
        .shadow(true)
        .always_on_top(true)
        .skip_taskbar(true)
        .visible(false)
        // 공용 처리(Windows 웹뷰 메모리 추적, `app_window`)를 이 처리기가 대신하므로 그대로 하고,
        // 첫 호출에 만든 창이면 페이지가 다 뜬 이 때 띄운다.
        .on_page_load(|window, page| {
            if matches!(page.event(), tauri::webview::PageLoadEvent::Finished) {
                #[cfg(windows)]
                crate::overlay::track_webview_memory(&window);
                let app = window.app_handle().clone();
                let a = app.clone();
                let _ = app.run_on_main_thread(move || show_pending(&a));
            }
        });
    #[cfg(target_os = "macos")]
    {
        builder = builder
            .transparent(true)
            .accept_first_mouse(true)
            .tabbing_identifier(ink_platform_macos::window::PANEL_KEY_TAG);
    }
    #[cfg(not(target_os = "macos"))]
    {
        builder = builder.transparent(false);
    }

    match builder.build() {
        Ok(win) => {
            chrome::apply_class_a(&win, true, dark);
            crate::exclude_from_capture(app, CLIPBOARD);
            let h = app.clone();
            win.on_window_event(move |e| match e {
                WindowEvent::Focused(false) => {
                    let guarded = h
                        .try_state::<Arc<VaultManager>>()
                        .is_some_and(|m| m.is_blur_guarded());
                    if !guarded {
                        if let Some(w) = h.get_webview_window(CLIPBOARD) {
                            let _ = w.hide();
                        }
                    }
                }
                WindowEvent::CloseRequested { api, .. } => {
                    api.prevent_close();
                    if let Some(w) = h.get_webview_window(CLIPBOARD) {
                        let _ = w.hide();
                    }
                }
                _ => {}
            });
            #[cfg(target_os = "macos")]
            if let Ok(ns) = win.ns_window() {
                ink_platform_macos::window::configure(ns, ink_platform_macos::window::Role::Popover);
                register_recording_exclusion(ns);
            }
            Ok(win)
        }
        Err(e) => {
            log::error!("clipboard vault window build failed: {e}");
            Err(e)
        }
    }
}

pub(crate) fn ensure_window<R: Runtime>(app: &AppHandle<R>) -> Option<tauri::WebviewWindow<R>> {
    if let Some(w) = app.get_webview_window(CLIPBOARD) {
        return Some(w);
    }
    build_window(app).ok()
}

pub(crate) fn hide_window<R: Runtime>(app: &AppHandle<R>) {
    FIRST_SHOW_PENDING.store(false, Ordering::SeqCst);
    if let Some(mgr) = app.try_state::<Arc<VaultManager>>() {
        mgr.set_blur_guard(false);
    }
    if let Some(w) = app.get_webview_window(CLIPBOARD) {
        let _ = w.hide();
    }
}

#[cfg(any(target_os = "macos", test))]
fn widget_rect_in_logical_work(work: LogicalRect) -> LogicalRect {
    let w = WIDGET_W.min(work.w.max(1.0));
    let h = WIDGET_H.min(work.h.max(1.0));
    let max_x = work.x + (work.w - w).max(0.0);
    let max_y = work.y + (work.h - h).max(0.0);
    let x = (work.x + (work.w - w) / 2.0).clamp(work.x, max_x);
    let y = (work.y + (work.h - h) / 2.0).clamp(work.y, max_y);
    LogicalRect { x, y, w, h }
}

#[cfg(any(windows, test))]
fn widget_rect_in_phys_work(work: PhysRect, scale: f64) -> PhysRect {
    let eff_scale = scale.max(0.5);
    let w = ((WIDGET_W * eff_scale).round() as i32).clamp(1, work.w.max(1));
    let h = ((WIDGET_H * eff_scale).round() as i32).clamp(1, work.h.max(1));
    let max_x = work.x + (work.w - w).max(0);
    let max_y = work.y + (work.h - h).max(0);
    let x = (work.x + (work.w - w) / 2).clamp(work.x, max_x);
    let y = (work.y + (work.h - h) / 2).clamp(work.y, max_y);
    PhysRect::new(x, y, w, h)
}

#[cfg(any(windows, test))]
fn widget_placement_phys(layout: &MonitorLayout, cursor: PhysPoint) -> Option<(Monitor, PhysRect)> {
    let mon = layout
        .monitor_at(cursor)
        .or_else(|| layout.nearest(cursor))
        .or_else(|| layout.primary())?
        .clone();
    let rect = widget_rect_in_phys_work(mon.work, mon.scale);
    Some((mon, rect))
}

#[cfg(any(windows, test))]
fn place_widget_windows_passes(
    mon: &Monitor,
    rect: PhysRect,
    mut move_only: impl FnMut(i32, i32),
    mut set_rect: impl FnMut(i32, i32, i32, i32),
    mut read_scale: impl FnMut() -> Option<f64>,
    mut read_outer_size: impl FnMut() -> Option<(u32, u32)>,
) {
    let target_scale = mon.scale.max(0.5);
    // 1단계: 위치만 먼저 대상 모니터로 옮겨 WM_DPICHANGED가 새 크기를 왜곡하지 않게 한다.
    move_only(rect.x, rect.y);

    // 2단계: 대상 모니터 작업 영역 안으로 클램프된 물리 위치·크기를 원자 적용한다.
    set_rect(rect.x, rect.y, rect.w, rect.h);

    // 3단계: OS가 물리 크기를 다시 조정했거나 실제 창 배율이 목표 배율과 다르면 최종 보정한다.
    let after_scale = read_scale().unwrap_or(target_scale).max(0.5);
    let adj = widget_rect_in_phys_work(mon.work, after_scale);
    let size_mismatch = read_outer_size().is_some_and(|(cur_w, cur_h)| {
        (cur_w as i32 - adj.w).abs() > 1 || (cur_h as i32 - adj.h).abs() > 1
    });
    if size_mismatch || (after_scale - target_scale).abs() > 0.02 {
        set_rect(adj.x, adj.y, adj.w, adj.h);
    }
}

/// 첫 호출에 만든 창을 페이지가 다 뜬 뒤 띄울 차례인지.
static FIRST_SHOW_PENDING: AtomicBool = AtomicBool::new(false);
/// 페이지 로드 신호가 오지 않을 때 대신 띄우는 시한.
const FIRST_SHOW_FALLBACK: Duration = Duration::from_millis(1500);

/// 띄울 차례가 남아 있으면 띄운다(페이지 로드 완료·대체 시한 중 먼저 온 쪽 한 번).
fn show_pending<R: Runtime>(app: &AppHandle<R>) {
    if !FIRST_SHOW_PENDING.swap(false, Ordering::SeqCst) {
        return;
    }
    if let Some(w) = app.get_webview_window(CLIPBOARD) {
        show_widget(app, &w);
    }
}

pub(crate) fn toggle_window<R: Runtime>(app: &AppHandle<R>) {
    // 보관함 창은 첫 사용 때 만든다. 만들자마자 띄우면 Windows에서 첫 호출의 창이 보이지 않고 두 번째 호출에서야
    // 떴다(실기: 숨은 창은 15 ms에 생겼으나 2.2초 동안 표시되지 않음). 미리 만들어 두던 때처럼 페이지가 다 뜬 뒤 띄운다.
    let fresh = app.get_webview_window(CLIPBOARD).is_none();
    if fresh {
        FIRST_SHOW_PENDING.store(true, Ordering::SeqCst);
    }
    let Some(w) = ensure_window(app) else {
        FIRST_SHOW_PENDING.store(false, Ordering::SeqCst);
        return;
    };
    if fresh {
        let h = app.clone();
        tauri::async_runtime::spawn(async move {
            tokio::time::sleep(FIRST_SHOW_FALLBACK).await;
            let a = h.clone();
            let _ = h.run_on_main_thread(move || show_pending(&a));
        });
        return;
    }
    let visible = w.is_visible().unwrap_or(false);
    #[cfg(target_os = "macos")]
    let on_space = w
        .ns_window()
        .is_ok_and(ink_platform_macos::window::on_active_space);
    #[cfg(not(target_os = "macos"))]
    let on_space = true;

    if visible && on_space {
        hide_window(app);
        return;
    }
    show_widget(app, &w);
}

/// 커서가 있는 모니터에 자리를 잡아 띄우고 포커스를 준다.
fn show_widget<R: Runtime>(app: &AppHandle<R>, w: &tauri::WebviewWindow<R>) {
    FIRST_SHOW_PENDING.store(false, Ordering::SeqCst);
    if let Some(mgr) = app.try_state::<Arc<VaultManager>>() {
        mgr.set_blur_guard(false);
        let snap = mgr.snapshot();
        let _ = app.emit_to(CLIPBOARD, EVT_VAULT, &snap);
    }

    let dark = chrome::is_dark_for_app(app);
    chrome::apply_class_a(w, true, dark);

    #[cfg(target_os = "macos")]
    {
        let cursor = ink_platform_macos::display::cursor_pt();
        let space = ink_platform_macos::space();
        let cursor_phys = space.to_phys(cursor.0, cursor.1);
        let layout = space.layout();
        if let Some(mon) = layout
            .monitor_at(cursor_phys)
            .or_else(|| layout.nearest(cursor_phys))
            .or_else(|| layout.primary())
        {
            let work_pt = space.rect_to_points(mon.work);
            let rect_l = widget_rect_in_logical_work(LogicalRect {
                x: work_pt.x,
                y: work_pt.y,
                w: work_pt.w,
                h: work_pt.h,
            });
            if let Ok(ns) = w.ns_window() {
                let rf = ink_platform_macos::coords::RectF::new(
                    rect_l.x, rect_l.y, rect_l.w, rect_l.h,
                );
                ink_platform_macos::window::place_rect_logical(ns, rf);
                ink_platform_macos::window::configure(ns, ink_platform_macos::window::Role::Popover);
                register_recording_exclusion(ns);
                ink_platform_macos::window::order_front(ns);
                ink_platform_macos::window::make_key(ns);
            }
        } else if let Ok(ns) = w.ns_window() {
            register_recording_exclusion(ns);
            ink_platform_macos::window::order_front(ns);
            ink_platform_macos::window::make_key(ns);
        }
    }

    #[cfg(windows)]
    {
        let cursor = ink_platform_windows::screen::cursor_pos();
        let layout = ink_platform_windows::screen::monitor_layout();
        if let Some((mon, rect)) = widget_placement_phys(&layout, cursor) {
            if let Ok(hwnd) = w.hwnd() {
                let h = hwnd.0 as isize;
                place_widget_windows_passes(
                    &mon,
                    rect,
                    |x, y| {
                        let _ = ink_platform_windows::events::move_window_nosize(h, x, y, true);
                    },
                    |x, y, ww, wh| {
                        let _ = ink_platform_windows::events::set_window_rect_atomic(
                            h, x, y, ww, wh, true,
                        );
                    },
                    || w.scale_factor().ok(),
                    || w.outer_size().ok().map(|s| (s.width, s.height)),
                );
            } else {
                let _ = w.set_position(tauri::PhysicalPosition::new(rect.x, rect.y));
                let _ = w.set_size(tauri::PhysicalSize::new(rect.w as u32, rect.h as u32));
            }
        }
        let _ = w.show();
        let _ = w.set_focus();
    }

    #[cfg(not(any(windows, target_os = "macos")))]
    {
        let _ = w.center();
        let _ = w.show();
        let _ = w.set_focus();
    }
}

pub(crate) fn empty_snapshot() -> VaultSnapshot {
    VaultSnapshot {
        enabled: true,
        paused: false,
        paused_until: None,
        pause_indefinite: false,
        access_denied: false,
        total_bytes: 0,
        max_items: ink_domain::vault::DEFAULT_MAX_ITEMS,
        pinned_count: 0,
        auto_paste: false,
        retention: VaultRetention::Session,
        storage_degraded: false,
        entries: Vec::new(),
    }
}

pub(crate) fn list_snapshot<R: Runtime>(app: &AppHandle<R>) -> VaultSnapshot {
    app.try_state::<Arc<VaultManager>>()
        .map(|m| m.snapshot())
        .unwrap_or_else(empty_snapshot)
}

struct SharedPrepared<P> {
    prepared: Mutex<Option<P>>,
    cancelled: AtomicBool,
}

type MainThreadTask = Box<dyn FnOnce() + Send + 'static>;

fn dispatch_prepared_clipboard_with_retry<P: Send + 'static>(
    prepared: P,
    max_attempts: usize,
    timeout: Duration,
    retry_delay: Duration,
    mut dispatch_main: impl FnMut(MainThreadTask) -> Result<(), ()>,
    try_put: impl Fn(&mut P) -> Result<(), adapters::ClipboardPutError> + Send + Sync + 'static,
) -> Result<(), String> {
    let shared = Arc::new(SharedPrepared {
        prepared: Mutex::new(Some(prepared)),
        cancelled: AtomicBool::new(false),
    });
    let try_put = Arc::new(try_put);
    let mut ok = false;

    for attempt in 0..max_attempts {
        let (tx, rx) = mpsc::sync_channel::<Result<(), adapters::ClipboardPutError>>(1);
        let shared_main = shared.clone();
        let try_put_main = try_put.clone();
        let dispatched = dispatch_main(Box::new(move || {
            if shared_main.cancelled.load(Ordering::Acquire) {
                if let Ok(mut g) = shared_main.prepared.try_lock() {
                    g.take();
                }
                return;
            }
            let mut guard = shared_main.prepared.lock().unwrap_or_else(|e| e.into_inner());
            if shared_main.cancelled.load(Ordering::Acquire) {
                guard.take();
                return;
            }
            let res = match guard.as_mut() {
                Some(prep) => {
                    let r = try_put_main(prep);
                    if r.is_ok() {
                        guard.take();
                    }
                    r
                }
                None => Err(adapters::ClipboardPutError::Failed(
                    "clipboard payload unavailable".into(),
                )),
            };
            let _ = tx.send(res);
        }));
        if dispatched.is_err() {
            shared.cancelled.store(true, Ordering::Release);
            if let Ok(mut g) = shared.prepared.try_lock() {
                g.take();
            }
            return Err("main thread unavailable".into());
        }
        match rx.recv_timeout(timeout) {
            Ok(Ok(())) => {
                ok = true;
                break;
            }
            Ok(Err(adapters::ClipboardPutError::Busy)) if attempt + 1 < max_attempts => {
                if !retry_delay.is_zero() {
                    std::thread::sleep(retry_delay);
                }
            }
            Ok(Err(adapters::ClipboardPutError::Busy)) => {
                shared.cancelled.store(true, Ordering::Release);
                return Err("clipboard busy".into());
            }
            Ok(Err(adapters::ClipboardPutError::Failed(e))) => {
                shared.cancelled.store(true, Ordering::Release);
                return Err(e);
            }
            Err(_) => {
                shared.cancelled.store(true, Ordering::Release);
                if let Ok(mut g) = shared.prepared.try_lock() {
                    g.take();
                }
                return Err("clipboard write timed out".into());
            }
        }
    }

    if !ok {
        return Err("clipboard write failed".into());
    }
    Ok(())
}

pub(crate) fn copy_entry<R: Runtime>(app: &AppHandle<R>, id: &str, from_widget: bool) -> Result<VaultCopyResult, String> {
    let Some(mgr) = app.try_state::<Arc<VaultManager>>() else {
        return Err("vault manager not initialized".into());
    };
    let (entry, store, auto_paste) = {
        let mut rt = mgr.rt.lock().unwrap_or_else(|e| e.into_inner());
        let Some(entry) = rt.index.entries.iter().find(|e| e.id == id).cloned() else {
            return Err("vault entry not found".into());
        };
        rt.self_copy.arm_before_write(entry.sha256.clone());
        (entry, rt.store.clone(), rt.policy.auto_paste)
    };

    if entry.kind == VaultKind::Image {
        let (w, h, bgra, _alpha, png) = decode_entry_bgra(&store, &entry)?;
        let prepared = adapters::prepare_clipboard_image(w, h, &bgra, png)?;
        let h_dispatch = app.clone();
        let h_main = app.clone();
        dispatch_prepared_clipboard_with_retry(
            prepared,
            4,
            Duration::from_secs(2),
            Duration::from_millis(40),
            move |task| h_dispatch.run_on_main_thread(task).map_err(|_| ()),
            move |prep| adapters::try_put_prepared_clipboard(&h_main, prep),
        )?;
    } else {
        let text = entry
            .text
            .clone()
            .or_else(|| entry.color.as_ref().map(|c| c.hex.clone()))
            .unwrap_or_default();
        #[cfg(windows)]
        {
            let owner = adapters::clipboard_owner(app);
            ink_platform_windows::clipboard::set_text(owner, &text)?;
        }
        #[cfg(target_os = "macos")]
        {
            ink_platform_macos::clipboard::set_text(&text)?;
        }
        #[cfg(not(any(windows, target_os = "macos")))]
        {
            let _ = (app, text);
            return Err("clipboard write not supported on this platform".into());
        }
    }

    let current_seq: i64 = {
        #[cfg(windows)]
        {
            ink_platform_windows::clipboard::clipboard_seq() as i64
        }
        #[cfg(target_os = "macos")]
        {
            ink_platform_macos::clipboard::change_count() as i64
        }
        #[cfg(all(not(windows), not(target_os = "macos")))]
        {
            0
        }
    };
    {
        let mut rt = mgr.rt.lock().unwrap_or_else(|e| e.into_inner());
        rt.self_copy.mark_after_write(current_seq);
        touch_used_locked(&mut rt, id, now_epoch_ms());
    }

    if !from_widget {
        return Ok(VaultCopyResult {
            ok: true,
            auto_pasted: false,
        });
    }

    let h_hide = app.clone();
    let _ = app.run_on_main_thread(move || hide_window(&h_hide));

    let lang = lang_for_app(app);
    if auto_paste {
        std::thread::sleep(Duration::from_millis(120));
        #[cfg(windows)]
        let pasted = ink_platform_windows::clipboard::send_paste_ctrl_v().unwrap_or(false);
        #[cfg(target_os = "macos")]
        let pasted = ink_platform_macos::clipboard::send_paste_cmd_v().unwrap_or(false);
        #[cfg(all(not(windows), not(target_os = "macos")))]
        let pasted = false;

        if !pasted {
            #[cfg(target_os = "macos")]
            emit_island_msg(app, IslandKind::Info, tr_for(lang, "island.vault.autoPasteNeedAx"));
            #[cfg(not(target_os = "macos"))]
            emit_island_msg(app, IslandKind::Info, tr_for(lang, "island.vault.copied"));
        } else {
            emit_island_msg(app, IslandKind::Info, tr_for(lang, "island.vault.copied"));
        }
        return Ok(VaultCopyResult {
            ok: true,
            auto_pasted: pasted,
        });
    }

    emit_island_msg(app, IslandKind::Info, tr_for(lang, "island.vault.copied"));
    Ok(VaultCopyResult {
        ok: true,
        auto_pasted: false,
    })
}

pub(crate) fn toggle_pin<R: Runtime>(app: &AppHandle<R>, id: &str) -> VaultSnapshot {
    let Some(mgr) = app.try_state::<Arc<VaultManager>>() else {
        return list_snapshot(app);
    };
    let now_ms = now_epoch_ms();
    let (snap, limit_hit) = {
        let mut rt = mgr.rt.lock().unwrap_or_else(|e| e.into_inner());
        let outcome = rt.index.toggle_pin(id, now_ms);
        let limit_hit = matches!(outcome, TogglePinOutcome::PinLimitReached { .. });
        if !limit_hit {
            commit_index_and_gc(&mut rt, Vec::new());
        }
        (VaultManager::snapshot_locked(&rt, now_ms), limit_hit)
    };
    if limit_hit {
        let lang = lang_for_app(app);
        let msg = tr_for(lang, "island.vault.pinLimitReached").replace("{max}", "10");
        emit_island_msg(app, IslandKind::Info, msg);
    }
    emit_vault_snapshot(app, &snap);
    snap
}

pub(crate) fn delete_entry<R: Runtime>(app: &AppHandle<R>, id: &str) -> VaultSnapshot {
    let Some(mgr) = app.try_state::<Arc<VaultManager>>() else {
        return list_snapshot(app);
    };
    let now_ms = now_epoch_ms();
    let snap = {
        let mut rt = mgr.rt.lock().unwrap_or_else(|e| e.into_inner());
        if rt.index.remove_entry(id) {
            commit_index_and_gc(&mut rt, vec![id.to_string()]);
        }
        VaultManager::snapshot_locked(&rt, now_ms)
    };
    emit_vault_snapshot(app, &snap);
    snap
}

pub(crate) fn clear_entries<R: Runtime>(app: &AppHandle<R>, include_pinned: bool) -> VaultSnapshot {
    let Some(mgr) = app.try_state::<Arc<VaultManager>>() else {
        return list_snapshot(app);
    };
    let now_ms = now_epoch_ms();
    let (snap, clear_os) = {
        let mut rt = mgr.rt.lock().unwrap_or_else(|e| e.into_inner());
        let removed = rt.index.clear_entries(include_pinned);
        if !removed.is_empty() || rt.dirty_index || !rt.pending_file_deletes.is_empty() {
            commit_index_and_gc(&mut rt, removed);
        }
        (VaultManager::snapshot_locked(&rt, now_ms), rt.policy.clear_os_on_purge)
    };
    if clear_os {
        clear_os_clipboard(app);
    }
    emit_vault_snapshot(app, &snap);
    snap
}

pub(crate) fn set_pause<R: Runtime>(app: &AppHandle<R>, mode: &str) -> VaultSnapshot {
    let Some(mgr) = app.try_state::<Arc<VaultManager>>() else {
        return list_snapshot(app);
    };
    let now_ms = now_epoch_ms();
    let snap = {
        let mut rt = mgr.rt.lock().unwrap_or_else(|e| e.into_inner());
        match mode {
            "15m" => {
                rt.index.pause_indefinite = false;
                rt.index.paused_until = Some(now_ms.saturating_add(PAUSE_15M_MS));
            }
            "indefinite" => {
                rt.index.pause_indefinite = true;
                rt.index.paused_until = None;
            }
            _ => {
                rt.index.pause_indefinite = false;
                rt.index.paused_until = None;
                rt.access_denied = false;
            }
        }
        refresh_watcher_active(&mut rt, now_ms);
        commit_index_and_gc(&mut rt, Vec::new());
        VaultManager::snapshot_locked(&rt, now_ms)
    };
    emit_vault_snapshot(app, &snap);
    snap
}

pub(crate) fn copy_text_for_vault<R: Runtime>(
    app: &AppHandle<R>,
    mgr: &VaultManager,
    raw_text: &str,
) -> Result<(), String> {
    arm_self_copy_for_text(mgr, raw_text)?;
    #[cfg(windows)]
    {
        let owner = adapters::clipboard_owner(app);
        ink_platform_windows::clipboard::set_text(owner, raw_text)?;
    }
    #[cfg(target_os = "macos")]
    {
        let _ = app;
        ink_platform_macos::clipboard::set_text(raw_text)?;
    }
    #[cfg(all(not(windows), not(target_os = "macos")))]
    {
        let _ = app;
    }
    let current_seq: i64 = {
        #[cfg(windows)]
        {
            ink_platform_windows::clipboard::clipboard_seq() as i64
        }
        #[cfg(target_os = "macos")]
        {
            ink_platform_macos::clipboard::change_count() as i64
        }
        #[cfg(all(not(windows), not(target_os = "macos")))]
        {
            0
        }
    };
    mgr.rt
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .self_copy
        .mark_after_write(current_seq);
    Ok(())
}

fn arm_self_copy_for_text(mgr: &VaultManager, raw_text: &str) -> Result<(), String> {
    if raw_text.is_empty() {
        return Err("empty text".into());
    }
    let sha = ink_domain::vault::sha256_hex(raw_text.as_bytes());
    mgr.rt
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .self_copy
        .arm_before_write(sha);
    Ok(())
}

pub(crate) fn run_action<R: Runtime>(app: &AppHandle<R>, id: &str, action: &str) -> Result<(), String> {
    let Some(mgr) = app.try_state::<Arc<VaultManager>>() else {
        return Err("vault manager not initialized".into());
    };
    if let Some(raw_text) = action.strip_prefix("copyText:") {
        return copy_text_for_vault(app, &mgr, raw_text);
    }
    if action == "openDir" {
        let root = {
            let rt = mgr.rt.lock().unwrap_or_else(|e| e.into_inner());
            rt.store.root().to_path_buf()
        };
        let target = resolve_openable_storage_dir(&root);
        crate::export::open_folder(&target);
        return Ok(());
    }
    let (entry, store) = {
        let rt = mgr.rt.lock().unwrap_or_else(|e| e.into_inner());
        let entry = rt
            .index
            .entries
            .iter()
            .find(|e| e.id == id)
            .cloned()
            .ok_or_else(|| "vault entry not found".to_string())?;
        (entry, rt.store.clone())
    };

    let h_hide = app.clone();
    let _ = app.run_on_main_thread(move || hide_window(&h_hide));

    match action {
        "pinToScreen" => {
            let pin_read = match entry.kind {
                VaultKind::Color => {
                    let text = entry
                        .text
                        .clone()
                        .or_else(|| entry.color.as_ref().map(|c| c.hex.clone()))
                        .unwrap_or_default();
                    if let Some(c) = ink_domain::pin::parse_color(text.trim()) {
                        ink_app::ClipboardPinRead::Color(c)
                    } else {
                        return Err("invalid color entry".into());
                    }
                }
                VaultKind::Text | VaultKind::Url => {
                    let full = entry.text.clone().unwrap_or_default();
                    let bounded = ink_domain::pin::truncate_utf8_bytes(
                        &full,
                        ink_domain::pin::MAX_CLIPBOARD_TEXT_BYTES,
                    );
                    match ink_domain::pin::classify_text(bounded) {
                        ink_domain::pin::ClassifiedText::Empty => return Err("empty text".into()),
                        ink_domain::pin::ClassifiedText::Color(c) => {
                            ink_app::ClipboardPinRead::Color(c)
                        }
                        ink_domain::pin::ClassifiedText::Text {
                            full,
                            display,
                            truncated_lines,
                            truncated_chars,
                        } => ink_app::ClipboardPinRead::Text {
                            full,
                            display,
                            truncated_lines,
                            truncated_chars,
                        },
                    }
                }
                VaultKind::Image => {
                    let (w, h, bgra, has_alpha, encoded_png) = decode_entry_bgra(&store, &entry)?;
                    ink_app::ClipboardPinRead::Image {
                        w,
                        h,
                        bgra: Arc::new(bgra),
                        has_alpha,
                        encoded_png: encoded_png.map(Arc::new),
                    }
                }
            };
            let h_main = app.clone();
            let _ = app.run_on_main_thread(move || {
                if let Some(ink) = h_main.try_state::<Ink>() {
                    ink.lock().pin_from_vault(pin_read);
                }
            });
            {
                let mut rt = mgr.rt.lock().unwrap_or_else(|e| e.into_inner());
                touch_used_locked(&mut rt, id, now_epoch_ms());
            }
            Ok(())
        }
        "openDraw" => {
            if entry.kind != VaultKind::Image {
                return Err("draw only supported for image entries".into());
            }
            let (w, h, bgra, _, _) = decode_entry_bgra(&store, &entry)?;
            let h_main = app.clone();
            let _ = app.run_on_main_thread(move || {
                if let Some(ink) = h_main.try_state::<Ink>() {
                    ink.lock().start_draw_with_image(w, h, bgra);
                }
            });
            {
                let mut rt = mgr.rt.lock().unwrap_or_else(|e| e.into_inner());
                touch_used_locked(&mut rt, id, now_epoch_ms());
            }
            Ok(())
        }
        "saveFile" => {
            if entry.kind != VaultKind::Image {
                return Err("saveFile only supported for image entries".into());
            }
            let (w, h, bgra, has_alpha, _) = decode_entry_bgra(&store, &entry)?;
            let default_name = format!("clipboard-{}.png", entry.id);
            // 공용 대화상자로 연다 — 맥은 앱을 먼저 활성화하고 닫은 뒤 덮개를 정리한다(숨은 패널에 붙지 않게).
            // 이 함수는 `spawn_blocking` 작업 스레드에서 돌아 비동기 대화상자를 여기서 기다려도 된다.
            let picked = tauri::async_runtime::block_on(crate::file_dialog::ask(
                app,
                crate::file_dialog::Ask::new(crate::file_dialog::Pick::Save(default_name))
                    .filter("PNG Image", &["png"])
                    .filter("WebP Image", &["webp"]),
            ))?;
            let Some(path) = picked else {
                return Ok(());
            };
            let opts = SaveImageOpts {
                format: ink_domain::output::ImageFormat::Png,
                has_alpha,
                ..Default::default()
            };
            adapters::save_image_to_path_direct(&path.to_string_lossy(), w, h, &bgra, &opts)?;
            let lang = lang_for_app(app);
            emit_island_msg(app, IslandKind::Result, tr_for(lang, "island.vault.savedFile"));
            Ok(())
        }
        "openUrl" => {
            if entry.kind != VaultKind::Url {
                return Err("not a url entry".into());
            }
            let raw = entry.text.unwrap_or_default();
            let trimmed = raw.trim();
            let lower = trimmed.to_ascii_lowercase();
            if !(lower.starts_with("http://") || lower.starts_with("https://"))
                || trimmed.chars().any(char::is_whitespace)
                || trimmed.chars().any(char::is_control)
            {
                return Err("disallowed url scheme".into());
            }
            #[cfg(windows)]
            let res = std::process::Command::new("explorer").arg(trimmed).spawn();
            #[cfg(target_os = "macos")]
            let res = std::process::Command::new("/usr/bin/open").arg(trimmed).spawn();
            #[cfg(all(not(windows), not(target_os = "macos")))]
            let res = std::process::Command::new("xdg-open").arg(trimmed).spawn();
            res.map(|_| ()).map_err(|e| format!("open url failed: {e}"))
        }
        _ => Err(format!("unknown vault action: {action}")),
    }
}

pub(crate) fn open_settings<R: Runtime>(app: &AppHandle<R>) {
    hide_window(app);
    crate::settings_window::open_settings_tab(app, "clipboard");
}

/// MSIX(패키지) 실행에서 앱 데이터 경로를 탐색기로 열 수 있는 실제 경로로 바꾼다. 파일·폴더 모두 받는다.
///
/// 패키지 앱이 처음 만든 `%APPDATA%`·`%LOCALAPPDATA%` 아래 파일은 패키지 전용 위치
/// (`%LOCALAPPDATA%\Packages\<PFN>\LocalCache\{Roaming,Local}\…`)에 쌓이고, 앱 안에서만 원래 경로로 보인다.
/// 탐색기는 패키지 밖이라 원래 경로를 그대로 열어, Store판만 깐 PC에서는 빈 폴더가, 직접 설치본과 함께 깐 PC에서는
/// 직접 설치본의 파일이 열린다. 전용 위치에 실제로 있을 때만 그쪽을 돌려주고, 아니면 받은 경로 그대로다.
#[cfg_attr(not(any(windows, test)), allow(dead_code))]
pub(crate) fn resolve_openable_storage_dir_for_os(
    root: &Path,
    is_packaged: bool,
    package_family_name: Option<&str>,
    roaming_app_data: Option<&Path>,
    local_app_data: Option<&Path>,
) -> PathBuf {
    if !is_packaged {
        return root.to_path_buf();
    }
    let (Some(pfn), Some(local)) = (package_family_name.filter(|s| !s.is_empty()), local_app_data)
    else {
        return root.to_path_buf();
    };
    let roaming_rel = roaming_app_data
        .and_then(|roaming| root.strip_prefix(roaming).ok())
        .map(Path::to_path_buf)
        .or_else(|| {
            let comps: Vec<_> = root.components().collect();
            let pos = comps.iter().position(|c| {
                c.as_os_str()
                    .to_string_lossy()
                    .eq_ignore_ascii_case("Roaming")
            })?;
            let tail: PathBuf = comps[pos + 1..].iter().collect();
            (!tail.as_os_str().is_empty()).then_some(tail)
        });
    let packages = local.join("Packages");
    let (kind, rel) = match roaming_rel {
        Some(rel) => ("Roaming", rel),
        None => match root.strip_prefix(local) {
            // 이미 패키지 전용 위치(`Local\Packages\…`)를 가리키면 그대로 둔다.
            Ok(rel) if !root.starts_with(&packages) && !rel.as_os_str().is_empty() => ("Local", rel.to_path_buf()),
            _ => return root.to_path_buf(),
        },
    };
    let vfs = packages.join(pfn).join("LocalCache").join(kind).join(rel);
    if vfs.exists() {
        vfs
    } else {
        root.to_path_buf()
    }
}

/// [`resolve_openable_storage_dir_for_os`]를 지금 실행에 맞춰 부른다(만들지 않음 — 파일 경로도 그대로 받는다).
pub(crate) fn resolve_openable_path(path: &Path) -> PathBuf {
    #[cfg(windows)]
    {
        let packaged = ink_platform_windows::package::is_packaged();
        let pfn = ink_platform_windows::package::current_package_family_name();
        let roaming = std::env::var_os("APPDATA").map(PathBuf::from);
        let local = std::env::var_os("LOCALAPPDATA").map(PathBuf::from);
        resolve_openable_storage_dir_for_os(
            path,
            packaged,
            pfn.as_deref(),
            roaming.as_deref(),
            local.as_deref(),
        )
    }
    #[cfg(not(windows))]
    {
        path.to_path_buf()
    }
}

pub(crate) fn resolve_openable_storage_dir(root: &Path) -> PathBuf {
    let _ = std::fs::create_dir_all(root);
    resolve_openable_path(root)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicUsize;

    #[test]
    fn 이미지_복사_타임아웃_후_지연_실행과_busy_재시도가_안전하게_동작한다() {
        // 1) Busy 2회 후 3회째 성공 — prepared 소유권이 재시도 동안 유지된다.
        let calls = Arc::new(AtomicUsize::new(0));
        let calls_ref = calls.clone();
        let res = dispatch_prepared_clipboard_with_retry(
            vec![1u8, 2, 3, 4],
            4,
            Duration::from_millis(200),
            Duration::ZERO,
            |task| {
                task();
                Ok(())
            },
            move |payload| {
                assert_eq!(payload.as_slice(), &[1, 2, 3, 4]);
                let n = calls_ref.fetch_add(1, Ordering::SeqCst);
                if n < 2 {
                    Err(adapters::ClipboardPutError::Busy)
                } else {
                    Ok(())
                }
            },
        );
        assert!(res.is_ok(), "{res:?}");
        assert_eq!(calls.load(Ordering::SeqCst), 3);

        // 2) 타임아웃으로 호출자 스택이 반환된 뒤 메인 스레드 클로저가 지연 실행되어도 안전하게 무시된다.
        let delayed: Arc<Mutex<Vec<MainThreadTask>>> = Arc::new(Mutex::new(Vec::new()));
        let delayed_ref = delayed.clone();
        let put_hits = Arc::new(AtomicUsize::new(0));
        let put_hits_ref = put_hits.clone();
        let timed_out = dispatch_prepared_clipboard_with_retry(
            vec![9u8; 64],
            4,
            Duration::from_millis(15),
            Duration::ZERO,
            move |task| {
                delayed_ref.lock().unwrap().push(task);
                Ok(())
            },
            move |_payload| {
                put_hits_ref.fetch_add(1, Ordering::SeqCst);
                Ok(())
            },
        );
        assert_eq!(timed_out.err().as_deref(), Some("clipboard write timed out"));
        let tasks: Vec<_> = delayed.lock().unwrap().drain(..).collect();
        assert_eq!(tasks.len(), 1);
        for task in tasks {
            task();
        }
        assert_eq!(
            put_hits.load(Ordering::SeqCst),
            0,
            "타임아웃 취소 후 지연 실행된 클로저는 클립보드를 덮어쓰지 않아야 한다"
        );
    }

    #[test]
    fn 보관함_스냅숏은_보관함_설정창과_열린_트레이_팝오버에만_보낸다() {
        assert!(is_vault_event_target(CLIPBOARD, false));
        assert!(is_vault_event_target(crate::SETTINGS, false));
        assert!(!is_vault_event_target(crate::POPOVER, false), "숨은 팝오버는 클립보드 변경마다 깨우지 않는다");
        assert!(is_vault_event_target(crate::POPOVER, true), "열린 팝오버는 미리보기·잠금 배지를 바로 갱신한다");
        assert!(!is_vault_event_target(crate::ISLAND, true));
        assert!(!is_vault_event_target("ink-overlay-0", true));
    }

    #[test]
    fn 트레이_팝오버를_열기_직전_지금_보관함_상태를_보낸다() {
        use tauri::Listener;

        let app = tauri::test::mock_app();
        let dir = std::env::temp_dir().join(format!("shookshok-vault-popover-{}-{}", std::process::id(), now_epoch_ms()));
        let _ = std::fs::remove_dir_all(&dir);
        app.manage(Arc::new(VaultManager::new(&dir)));
        let popover = tauri::WebviewWindowBuilder::new(&app, crate::POPOVER, tauri::WebviewUrl::default())
            .build()
            .expect("popover test window");
        let other = tauri::WebviewWindowBuilder::new(&app, crate::ISLAND, tauri::WebviewUrl::default())
            .build()
            .expect("island test window");
        let (tx, rx) = std::sync::mpsc::channel();
        popover.listen(EVT_VAULT, move |event| {
            tx.send(event.payload().to_owned()).unwrap();
        });
        let (other_tx, other_rx) = std::sync::mpsc::channel();
        other.listen(EVT_VAULT, move |event| {
            other_tx.send(event.payload().to_owned()).unwrap();
        });

        emit_snapshot_to_popover(app.handle());

        let payload = rx.try_recv().expect("팝오버가 보관함 스냅숏을 받아야 한다");
        assert!(payload.contains("\"entries\""), "보관함 스냅숏 형식이어야 한다: {payload}");
        assert!(other_rx.try_recv().is_err(), "다른 창에는 보내지 않는다");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn 업데이트_인수인계_기록_실패에도_종료와_다음_기동에서_세션_항목을_보존한다() {
        let app = tauri::test::mock_app();
        let dir = std::env::temp_dir().join(format!("shookshok-vault-update-{}-{}", std::process::id(), now_epoch_ms()));
        let mgr = Arc::new(VaultManager::new(&dir));
        let id = "update-image";
        let fmt = VaultImageFormat::Png;
        let (store, policy) = {
            let mut rt = mgr.rt.lock().unwrap();
            rt.policy.retention = VaultRetention::Session;
            rt.policy.clear_os_on_purge = false;
            rt.index.last_app_version = app.package_info().version.to_string();
            rt.index.entries.push(prepare_image_entry(id.into(), "hash".into(), 1, 1, fmt, false, 4, 5, 1));
            rt.store.save_index(&rt.index).unwrap();
            rt.store.write_blob(id, fmt, b"blob").unwrap();
            rt.store.write_thumb(id, b"thumb").unwrap();
            (rt.store.clone(), rt.policy.clone())
        };
        app.manage(mgr);
        // 파일을 디렉터리로 막아 읽기 전용 권한·실행 계정에 관계없이 원자 교체만 실패시킨다.
        std::fs::create_dir(store.handoff_path()).unwrap();
        mark_update_handoff(app.handle());
        assert!(!store.has_handoff());
        on_exit(app.handle());
        on_exit(app.handle());
        let outcome = reconcile_store_on_startup(&store, &policy, "next-version", 2);
        assert_eq!(outcome.updated_restored_count, 1);
        assert_eq!(outcome.index.entries[0].id, id);
        assert_eq!(store.read_blob(id, fmt).as_deref(), Some(b"blob".as_slice()));
        assert_eq!(store.read_thumb(id).as_deref(), Some(b"thumb".as_slice()));
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn 기동_정산은_손상_인덱스일_때_블롭과_핸드오프를_삭제하지_않는다() {
        let dir = std::env::temp_dir().join(format!(
            "shookshok-vault-reconcile-{}-{}",
            std::process::id(),
            now_epoch_ms()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();

        let store = VaultStore::new(&dir);
        store.write_blob("keep-1", VaultImageFormat::Png, b"png-bytes").unwrap();
        store.write_thumb("keep-1", b"thumb-bytes").unwrap();
        store
            .write_handoff(&VaultHandoff {
                reason: HandoffReason::Update,
                from_version: "1.9.1".into(),
                written_at: 1000,
            })
            .unwrap();
        std::fs::write(store.index_path(), b"{corrupt").unwrap();

        let outcome = reconcile_store_on_startup(&store, &VaultPolicy::default(), "1.10.0", 2000);
        assert!(outcome.index.entries.is_empty());
        assert_eq!(outcome.updated_restored_count, 0);
        assert!(store.is_preserve_mode());
        assert_eq!(store.read_blob("keep-1", VaultImageFormat::Png).as_deref(), Some(b"png-bytes".as_slice()));
        assert_eq!(store.read_thumb("keep-1").as_deref(), Some(b"thumb-bytes".as_slice()));
        assert!(store.has_handoff(), "손상 보호 모드에서는 handoff.json도 소비하지 않는다");
        assert_eq!(std::fs::read(store.index_path()).unwrap(), b"{corrupt");

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn 혼합_배율_200퍼센트_주모니터와_100퍼센트_보조모니터에서_위젯_배치와_순서를_검증한다() {
        let primary = Monitor {
            id: 1,
            bounds: PhysRect::new(0, 0, 3840, 2160),
            work: PhysRect::new(0, 0, 3840, 2080),
            scale: 2.0,
            primary: true,
        };
        let secondary = Monitor {
            id: 2,
            bounds: PhysRect::new(3840, 0, 1920, 1080),
            work: PhysRect::new(3840, 0, 1920, 1040),
            scale: 1.0,
            primary: false,
        };
        let layout = MonitorLayout {
            monitors: vec![primary.clone(), secondary.clone()],
        };

        // 1) 200% 주 모니터 커서 → 944×792 중앙 배치, 작업 영역 안
        let (m1, r1) = widget_placement_phys(&layout, PhysPoint { x: 1000, y: 500 }).unwrap();
        assert_eq!(m1.id, 1);
        assert_eq!((r1.w, r1.h), (944, 792));
        assert!(r1.x >= primary.work.x && r1.right() <= primary.work.right());
        assert!(r1.y >= primary.work.y && r1.bottom() <= primary.work.bottom());

        // 2) 100% 보조 모니터 커서 → 472×396 중앙 배치, 보조 작업 영역 안
        let (m2, r2) = widget_placement_phys(&layout, PhysPoint { x: 4200, y: 300 }).unwrap();
        assert_eq!(m2.id, 2);
        assert_eq!((r2.w, r2.h), (472, 396));
        assert_eq!(r2.x, 3840 + (1920 - 472) / 2);
        assert_eq!(r2.y, (1040 - 396) / 2);
        assert!(r2.x >= secondary.work.x && r2.right() <= secondary.work.right());
        assert!(r2.y >= secondary.work.y && r2.bottom() <= secondary.work.bottom());

        // 3) 200% → 100% 전환 시 위치 이동(move_only)을 크기 설정(set_rect)보다 먼저 수행하고,
        //    OS가 200% 크기로 튀었으면 3단계에서 100% 크기로 보정한다.
        let ops = std::cell::RefCell::new(Vec::<String>::new());
        let mut read_count = 0usize;
        place_widget_windows_passes(
            &m2,
            r2,
            |x, y| ops.borrow_mut().push(format!("move:{x},{y}")),
            |x, y, w, h| ops.borrow_mut().push(format!("rect:{x},{y},{w},{h}")),
            || Some(1.0),
            || {
                read_count += 1;
                Some((944, 792))
            },
        );
        assert_eq!(read_count, 1);
        assert_eq!(
            ops.into_inner(),
            vec![
                format!("move:{},{}", r2.x, r2.y),
                format!("rect:{},{},472,396", r2.x, r2.y),
                format!("rect:{},{},472,396", r2.x, r2.y),
            ]
        );

        // 4) 작은 작업 영역(400×300)에서도 영역 밖으로 넘치지 않게 클램프된다.
        let tiny = Monitor {
            id: 3,
            bounds: PhysRect::new(-400, 0, 400, 300),
            work: PhysRect::new(-400, 0, 400, 300),
            scale: 1.0,
            primary: false,
        };
        let tiny_layout = MonitorLayout { monitors: vec![tiny.clone()] };
        let (_, rt) = widget_placement_phys(&tiny_layout, PhysPoint { x: -200, y: 150 }).unwrap();
        assert_eq!(rt, PhysRect::new(-400, 0, 400, 300));

        // 5) 논리 좌표 배치(macOS)도 작은 작업 영역에서 클램프된다.
        let l_small = widget_rect_in_logical_work(LogicalRect { x: 100.0, y: 50.0, w: 360.0, h: 280.0 });
        assert_eq!(l_small, LogicalRect { x: 100.0, y: 50.0, w: 360.0, h: 280.0 });
    }

    #[test]
    fn 보존_모드에서는_세션_수집을_유지하고_기존_손상파일과_블롭을_건드리지_않는다() {
        let app = tauri::test::mock_app();
        let dir = std::env::temp_dir().join(format!(
            "shookshok-vault-preserve-session-{}-{}",
            std::process::id(),
            now_epoch_ms()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        let mgr = Arc::new(VaultManager::new(&dir));
        let store = {
            let mut rt = mgr.rt.lock().unwrap();
            rt.store.write_blob("legacy-1", VaultImageFormat::Png, b"legacy-blob").unwrap();
            rt.store.write_thumb("legacy-1", b"legacy-thumb").unwrap();
            std::fs::write(rt.store.index_path(), b"{corrupt-preserve-session").unwrap();
            let outcome = reconcile_store_on_startup(&rt.store, &VaultPolicy::default(), "2.0.5", 1000);
            assert!(rt.store.is_preserve_mode());
            assert!(outcome.index.entries.is_empty());
            rt.index = outcome.index;
            rt.store.clone()
        };
        app.manage(mgr.clone());

        let snap0 = mgr.snapshot();
        assert!(snap0.storage_degraded, "보존 모드에서는 storage_degraded가 true여야 한다");

        // 세션 중 텍스트 수집 및 임시 이미지 수집 후 delete_entry / on_exit 경로를 거쳐도 기존 파일은 보존되고 임시 파일만 정리된다.
        let text_entry = prepare_text_entry("sess-text-1".into(), "session note", 2000).unwrap();
        let img_entry = prepare_image_entry(
            "sess-img-1".into(),
            ink_domain::vault::sha256_hex(b"sess-img"),
            64,
            64,
            VaultImageFormat::Webp,
            false,
            128,
            32,
            2100,
        );
        {
            let mut rt = mgr.rt.lock().unwrap();
            rt.store.write_blob("sess-img-1", VaultImageFormat::Webp, b"sess-blob").unwrap();
            rt.store.write_thumb("sess-img-1", b"sess-thumb").unwrap();
            rt.session_ephemeral_images.insert("sess-img-1".into());
            let policy = VaultPolicy {
                max_items: 5,
                ..VaultPolicy::default()
            };
            let _ = rt.index.ingest(text_entry, &policy, 2000);
            let _ = rt.index.ingest(img_entry, &policy, 2100);
            commit_index_and_gc(&mut rt, Vec::new());
        }

        let after_snap = delete_entry(app.handle(), "sess-img-1");
        assert!(after_snap.storage_degraded);
        assert_eq!(after_snap.entries.len(), 1);
        assert_eq!(after_snap.entries[0].id, "sess-text-1");
        assert!(store.read_blob("sess-img-1", VaultImageFormat::Webp).is_none());
        assert!(store.read_thumb("sess-img-1").is_none());
        assert_eq!(store.read_blob("legacy-1", VaultImageFormat::Png).as_deref(), Some(b"legacy-blob".as_slice()));
        assert_eq!(store.read_thumb("legacy-1").as_deref(), Some(b"legacy-thumb".as_slice()));
        assert_eq!(std::fs::read(store.index_path()).unwrap(), b"{corrupt-preserve-session");

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn 일반_모드에서_인덱스_저장_실패_시_파일을_먼저_삭제하지_않고_성공_후_지연_정리한다() {
        let app = tauri::test::mock_app();
        let dir = std::env::temp_dir().join(format!(
            "shookshok-vault-deferred-gc-{}-{}",
            std::process::id(),
            now_epoch_ms()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        let mgr = Arc::new(VaultManager::new(&dir));
        let img = prepare_image_entry(
            "img-1".into(),
            ink_domain::vault::sha256_hex(b"img-1"),
            100,
            80,
            VaultImageFormat::Png,
            false,
            64,
            16,
            1000,
        );
        let store = {
            let mut rt = mgr.rt.lock().unwrap();
            rt.store.write_blob("img-1", VaultImageFormat::Png, b"blob-1").unwrap();
            rt.store.write_thumb("img-1", b"thumb-1").unwrap();
            rt.index.entries.push(img);
            rt.store.save_index(&rt.index).unwrap();

            // 원자 교체 실패를 재현하기 위해 index.json 경로를 디렉터리로 막는다.
            std::fs::remove_file(rt.store.index_path()).unwrap();
            std::fs::create_dir(rt.store.index_path()).unwrap();
            rt.store.clone()
        };
        app.manage(mgr.clone());

        let snap = delete_entry(app.handle(), "img-1");
        assert!(snap.entries.is_empty(), "메모리 삭제는 유지되어야 한다");
        {
            let rt = mgr.rt.lock().unwrap();
            assert!(rt.dirty_index);
            assert_eq!(rt.pending_file_deletes, vec!["img-1".to_string()]);
        }
        assert_eq!(store.read_blob("img-1", VaultImageFormat::Png).as_deref(), Some(b"blob-1".as_slice()));
        assert_eq!(store.read_thumb("img-1").as_deref(), Some(b"thumb-1".as_slice()));

        // 저장 장애 해소 후 ExpireCheck가 지연 저장과 파일 삭제를 일괄 완료한다.
        std::fs::remove_dir_all(store.index_path()).unwrap();
        handle_expire_check(app.handle(), &mgr);
        {
            let rt = mgr.rt.lock().unwrap();
            assert!(!rt.dirty_index);
            assert!(rt.pending_file_deletes.is_empty());
        }
        assert!(store.read_blob("img-1", VaultImageFormat::Png).is_none());
        assert!(store.read_thumb("img-1").is_none());
        assert!(store.load_index().entries.is_empty());

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn 디스크_여유_공간_1gib_미만이면_이미지는_건너뛰고_텍스트는_수집한다() {
        assert!(!has_enough_disk_space_for_image(Some(MIN_FREE_DISK_BYTES_FOR_IMAGE - 1)));
        assert!(has_enough_disk_space_for_image(Some(MIN_FREE_DISK_BYTES_FOR_IMAGE)));
        assert!(has_enough_disk_space_for_image(None));

        let mut idx = VaultIndex::default();
        let policy = VaultPolicy::default();
        let simulated_free = Some(MIN_FREE_DISK_BYTES_FOR_IMAGE / 2);
        if has_enough_disk_space_for_image(simulated_free) {
            let img = prepare_image_entry(
                "skip-img".into(),
                ink_domain::vault::sha256_hex(b"skip-img"),
                100,
                100,
                VaultImageFormat::Webp,
                false,
                2048,
                64,
                100,
            );
            let _ = idx.ingest(img, &policy, 100);
        }
        let txt = prepare_text_entry("keep-txt".into(), "small note", 200).unwrap();
        let outcome = idx.ingest(txt, &policy, 200);
        assert!(matches!(outcome, IngestOutcome::Inserted { .. }));
        assert_eq!(idx.entries.len(), 1);
        assert_eq!(idx.entries[0].id, "keep-txt");
    }

    #[test]
    fn 사용_기록_touch_used는_즉시_저장하지_않고_주기_정산에서_지연_플러시된다() {
        let app = tauri::test::mock_app();
        let dir = std::env::temp_dir().join(format!(
            "shookshok-vault-touch-used-{}-{}",
            std::process::id(),
            now_epoch_ms()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        let mgr = Arc::new(VaultManager::new(&dir));
        let txt = prepare_text_entry("txt-1".into(), "hello", 1000).unwrap();
        let store = {
            let mut rt = mgr.rt.lock().unwrap();
            rt.index.entries.push(txt);
            rt.store.save_index(&rt.index).unwrap();
            rt.store.clone()
        };
        app.manage(mgr.clone());

        {
            let mut rt = mgr.rt.lock().unwrap();
            assert!(touch_used_locked(&mut rt, "txt-1", 5000));
            assert!(!touch_used_locked(&mut rt, "deleted-id", 6000));
            assert!(rt.dirty_index);
            assert_eq!(rt.index.entries[0].last_used_at, 5000);
        }
        // 즉시 디스크 저장(sync_all)이 일어나지 않았으므로 디스크상 last_used_at은 아직 0이다.
        assert_eq!(store.load_index().entries[0].last_used_at, 0);

        // ExpireCheck가 지연 플래그(dirty_index)를 보고 디스크에 일괄 플러시한다.
        handle_expire_check(app.handle(), &mgr);
        {
            let rt = mgr.rt.lock().unwrap();
            assert!(!rt.dirty_index);
        }
        assert_eq!(store.load_index().entries[0].last_used_at, 5000);

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn copy_text_동작은_빈_문자열을_거부하고_자기복사_가드를_무장한다() {
        let dir = std::env::temp_dir().join(format!(
            "shookshok-vault-copytext-{}-{}",
            std::process::id(),
            now_epoch_ms()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        let mgr = VaultManager::new(&dir);

        assert_eq!(arm_self_copy_for_text(&mgr, "").unwrap_err(), "empty text");
        assert!(arm_self_copy_for_text(&mgr, "rgb(255, 107, 43)").is_ok());

        let expected_sha = ink_domain::vault::sha256_hex(b"rgb(255, 107, 43)");
        let rt = mgr.rt.lock().unwrap();
        assert!(rt.self_copy.matches_sha(&expected_sha));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn msix_가상화_시_localcache_실경로가_존재하면_우선_반환한다() {
        let base = std::env::temp_dir().join(format!(
            "shookshok-vault-msix-vfs-{}-{}",
            std::process::id(),
            now_epoch_ms()
        ));
        let _ = std::fs::remove_dir_all(&base);
        let roaming = base.join("Roaming");
        let root = roaming.join("Shookshok").join("clipboard-vault");
        let local = base.join("Local");
        let pfn = "Shookshok.App_abc123";
        let expected_vfs = local
            .join("Packages")
            .join(pfn)
            .join("LocalCache")
            .join("Roaming")
            .join("Shookshok")
            .join("clipboard-vault");

        // 1) LocalCache 실경로 부재 시 기본 경로 유지
        assert_eq!(
            resolve_openable_storage_dir_for_os(&root, true, Some(pfn), Some(&roaming), Some(&local)),
            root
        );

        // 2) LocalCache 실경로 존재 시 MSIX 가상화 경로 우선 반환
        std::fs::create_dir_all(&expected_vfs).unwrap();
        assert_eq!(
            resolve_openable_storage_dir_for_os(&root, true, Some(pfn), Some(&roaming), Some(&local)),
            expected_vfs
        );

        // 3) 비패키징 실행 시 항상 기본 경로 반환
        assert_eq!(
            resolve_openable_storage_dir_for_os(&root, false, Some(pfn), Some(&roaming), Some(&local)),
            root
        );

        // 4) 설정 파일처럼 파일 경로도 같은 규칙으로 바꾼다.
        let settings = roaming.join("Shookshok").join("settings.json");
        let vfs_settings = local.join("Packages").join(pfn).join("LocalCache").join("Roaming").join("Shookshok").join("settings.json");
        assert_eq!(
            resolve_openable_storage_dir_for_os(&settings, true, Some(pfn), Some(&roaming), Some(&local)),
            settings
        );
        std::fs::write(&vfs_settings, b"{}").unwrap();
        assert_eq!(
            resolve_openable_storage_dir_for_os(&settings, true, Some(pfn), Some(&roaming), Some(&local)),
            vfs_settings
        );

        // 5) 로그처럼 `%LOCALAPPDATA%` 아래 경로는 LocalCache\Local로 바꾸고, 이미 패키지 위치면 그대로 둔다.
        let logs = local.join("com.ssamuniverse.shookshok").join("logs");
        let vfs_logs = local.join("Packages").join(pfn).join("LocalCache").join("Local").join("com.ssamuniverse.shookshok").join("logs");
        assert_eq!(
            resolve_openable_storage_dir_for_os(&logs, true, Some(pfn), Some(&roaming), Some(&local)),
            logs
        );
        std::fs::create_dir_all(&vfs_logs).unwrap();
        assert_eq!(
            resolve_openable_storage_dir_for_os(&logs, true, Some(pfn), Some(&roaming), Some(&local)),
            vfs_logs
        );
        assert_eq!(
            resolve_openable_storage_dir_for_os(&vfs_logs, true, Some(pfn), Some(&roaming), Some(&local)),
            vfs_logs
        );

        let _ = std::fs::remove_dir_all(&base);
    }
}
