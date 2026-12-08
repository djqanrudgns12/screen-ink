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
use std::path::PathBuf;
use std::sync::{mpsc, Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, Emitter, Manager, Runtime, WebviewUrl, WindowEvent};

pub(crate) const CLIPBOARD: &str = "ink-clipboard";
pub(crate) const EVT_VAULT: &str = "screen-ink://vault";
pub(crate) const EVT_SETTINGS_TAB: &str = "screen-ink://settings-tab";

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

fn format_mb_limit(bytes: u64) -> String {
    let mb = (bytes as f64) / (1024.0 * 1024.0);
    format!("{mb:.0}MB")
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
    pub max_bytes: u64,
    pub max_items: usize,
    pub pinned_count: usize,
    pub auto_paste: bool,
    pub retention: VaultRetention,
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
    watcher: WatcherHandle,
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
                watcher: WatcherHandle::None,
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
            max_bytes: rt.policy.max_bytes,
            max_items: rt.policy.max_items,
            pinned_count,
            auto_paste: rt.policy.auto_paste,
            retention: rt.policy.retention,
            entries,
        }
    }

    pub(crate) fn snapshot(&self) -> VaultSnapshot {
        let now_ms = now_epoch_ms();
        let mut rt_guard = self.rt.lock().unwrap_or_else(|e| e.into_inner());
        let rt = &mut *rt_guard;
        let expired_pause = rt.index.refresh_pause(now_ms);
        let pruned = rt.index.prune_expired(rt.policy.retention, now_ms);
        for id in &pruned {
            rt.store.remove_entry_files(id);
        }
        if expired_pause || !pruned.is_empty() {
            rt.index.sort_entries();
            let _ = rt.store.save_index(&rt.index);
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

fn emit_vault_snapshot<R: Runtime>(app: &AppHandle<R>, snap: &VaultSnapshot) {
    let _ = app.emit(EVT_VAULT, snap);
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
        let (mut index, warn) = rt.store.load_index_with_warning();
        if let Some(w) = warn {
            log::warn!("clipboard vault index fallback: {w}");
        }
        let handoff = rt.store.take_handoff();
        let reconcile = index.reconcile_startup(&current_ver, policy.retention, handoff.as_ref(), now_ms);
        for id in &reconcile.removed_ids {
            rt.store.remove_entry_files(id);
        }
        let policy_removed = index.apply_policy(&policy, now_ms);
        for id in &policy_removed {
            rt.store.remove_entry_files(id);
        }
        let gc_count = rt.store.gc_orphans(&index);
        if gc_count > 0 {
            log::info!("clipboard vault startup gc removed {gc_count} orphan files");
        }
        if let Err(e) = rt.store.save_index(&index) {
            log::warn!("clipboard vault startup save_index failed: {e}");
        }
        let watch = policy.enabled && !index.is_paused_at(now_ms);
        rt.policy = policy;
        rt.pending_update_restored = reconcile.updated_restored_count;
        rt.index = index;
        (reconcile.updated_restored_count, watch)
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
        for id in &removed {
            rt.store.remove_entry_files(id);
        }
        if pause_changed {
            refresh_watcher_active(rt, now_ms);
        }
        if !pause_changed && removed.is_empty() {
            return;
        }
        rt.index.sort_entries();
        let _ = rt.store.save_index(&rt.index);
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
                    let msg = tr_for(lang, "island.vault.capacitySkipped")
                        .replace("{limit}", &format_mb_limit(policy.max_bytes));
                    emit_island_msg(app, IslandKind::Problem, msg);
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
                    let msg = tr_for(lang, "island.vault.capacitySkipped")
                        .replace("{limit}", &format_mb_limit(policy.max_bytes));
                    emit_island_msg(app, IslandKind::Problem, msg);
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
                    for evicted in evicted_ids {
                        rt.store.remove_entry_files(&evicted);
                    }
                    let _ = rt.store.save_index(&rt.index);
                    let snap = VaultManager::snapshot_locked(&rt, now_ms);
                    drop(rt);
                    emit_vault_snapshot(app, &snap);
                }
                IngestOutcome::Promoted { .. } => {
                    let _ = rt.store.save_index(&rt.index);
                    let snap = VaultManager::snapshot_locked(&rt, now_ms);
                    drop(rt);
                    emit_vault_snapshot(app, &snap);
                }
                IngestOutcome::SkippedCapacity { max_bytes, .. } => {
                    drop(rt);
                    let lang = lang_for_app(app);
                    let msg = tr_for(lang, "island.vault.capacitySkipped")
                        .replace("{limit}", &format_mb_limit(max_bytes));
                    emit_island_msg(app, IslandKind::Problem, msg);
                }
                IngestOutcome::SkippedSlotLimit { .. } => {}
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
                let msg = tr_for(lang, "island.vault.capacitySkipped")
                    .replace("{limit}", &format_mb_limit(policy.max_bytes));
                emit_island_msg(app, IslandKind::Problem, msg);
                return;
            }

            let sha256 = sha256_image_rgba(w, h, &bgra);
            {
                let mut rt = mgr.rt.lock().unwrap_or_else(|e| e.into_inner());
                rt.access_denied = false;
                if rt.self_copy.matches_sha(&sha256) {
                    return;
                }
                if rt.index.promote_if_duplicate(&sha256, now_ms).is_some() {
                    let _ = rt.store.save_index(&rt.index);
                    let snap = VaultManager::snapshot_locked(&rt, now_ms);
                    drop(rt);
                    emit_vault_snapshot(app, &snap);
                    return;
                }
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
                let msg = tr_for(lang, "island.vault.capacitySkipped")
                    .replace("{limit}", &format_mb_limit(policy.max_bytes));
                emit_island_msg(app, IslandKind::Problem, msg);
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
            let current_policy = rt.policy.clone();
            match rt.index.ingest(entry, &current_policy, now_ms) {
                IngestOutcome::Inserted { evicted_ids, .. } => {
                    for evicted in evicted_ids {
                        rt.store.remove_entry_files(&evicted);
                    }
                    let _ = rt.store.save_index(&rt.index);
                    let snap = VaultManager::snapshot_locked(&rt, now_ms);
                    drop(rt);
                    emit_vault_snapshot(app, &snap);
                }
                IngestOutcome::Promoted { .. } => {
                    store.remove_entry_files(&id);
                    let _ = rt.store.save_index(&rt.index);
                    let snap = VaultManager::snapshot_locked(&rt, now_ms);
                    drop(rt);
                    emit_vault_snapshot(app, &snap);
                }
                IngestOutcome::SkippedCapacity { max_bytes, .. } => {
                    drop(rt);
                    store.remove_entry_files(&id);
                    let lang = lang_for_app(app);
                    let msg = tr_for(lang, "island.vault.capacitySkipped")
                        .replace("{limit}", &format_mb_limit(max_bytes));
                    emit_island_msg(app, IslandKind::Problem, msg);
                }
                IngestOutcome::SkippedSlotLimit { .. } => {
                    drop(rt);
                    store.remove_entry_files(&id);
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
        for id in &removed {
            rt.store.remove_entry_files(id);
        }
        rt.policy = policy;
        refresh_watcher_active(&mut rt, now_ms);
        if rt.policy.enabled && !rt.index.is_paused_at(now_ms) {
            rt.access_denied = false;
        }
        let _ = rt.store.save_index(&rt.index);
        VaultManager::snapshot_locked(&rt, now_ms)
    };
    emit_vault_snapshot(app, &snap);
}

#[cfg_attr(not(any(target_os = "macos", all(windows, feature = "exe-updater"))), allow(dead_code))]
pub(crate) fn mark_update_handoff<R: Runtime>(app: &AppHandle<R>) {
    let Some(mgr) = app.try_state::<Arc<VaultManager>>() else {
        return;
    };
    let ver = app.package_info().version.to_string();
    let rt = mgr.rt.lock().unwrap_or_else(|e| e.into_inner());
    let handoff = VaultHandoff {
        reason: HandoffReason::Update,
        from_version: ver,
        written_at: now_epoch_ms(),
    };
    let _ = rt.store.write_handoff(&handoff);
    let _ = rt.store.save_index(&rt.index);
}

pub(crate) fn mark_relaunch_handoff<R: Runtime>(app: &AppHandle<R>) {
    let Some(mgr) = app.try_state::<Arc<VaultManager>>() else {
        return;
    };
    let ver = app.package_info().version.to_string();
    let rt = mgr.rt.lock().unwrap_or_else(|e| e.into_inner());
    let handoff = VaultHandoff {
        reason: HandoffReason::Relaunch,
        from_version: ver,
        written_at: now_epoch_ms(),
    };
    let _ = rt.store.write_handoff(&handoff);
    let _ = rt.store.save_index(&rt.index);
}

pub(crate) fn on_explicit_user_quit<R: Runtime>(app: &AppHandle<R>) {
    let Some(mgr) = app.try_state::<Arc<VaultManager>>() else {
        return;
    };
    let (removed, clear_os) = {
        let mut rt_guard = mgr.rt.lock().unwrap_or_else(|e| e.into_inner());
        let rt = &mut *rt_guard;
        rt.watcher.set_active(false);
        if rt.store.has_handoff() {
            let _ = rt.store.save_index(&rt.index);
            return;
        }
        let removed = rt.index.on_explicit_quit(rt.policy.retention);
        for id in &removed {
            rt.store.remove_entry_files(id);
        }
        let _ = rt.store.save_index(&rt.index);
        (
            !removed.is_empty(),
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

pub(crate) fn build_window<R: Runtime>(app: &AppHandle<R>) -> tauri::Result<()> {
    let dark = chrome::is_dark_for_app(app);
    let mut builder = crate::app_window(app, CLIPBOARD, WebviewUrl::App("index.html?view=clipboard".into()))
        .title(crate::tr(app, "plugin.window.clipboard"))
        .inner_size(WIDGET_W, WIDGET_H)
        .resizable(false)
        .decorations(false)
        .shadow(true)
        .always_on_top(true)
        .skip_taskbar(true)
        .visible(false);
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
            }
            Ok(())
        }
        Err(e) => {
            log::error!("clipboard vault window build failed: {e}");
            Err(e)
        }
    }
}

pub(crate) fn hide_window<R: Runtime>(app: &AppHandle<R>) {
    if let Some(mgr) = app.try_state::<Arc<VaultManager>>() {
        mgr.set_blur_guard(false);
    }
    if let Some(w) = app.get_webview_window(CLIPBOARD) {
        let _ = w.hide();
    }
}

pub(crate) fn toggle_window<R: Runtime>(app: &AppHandle<R>) {
    let Some(w) = app.get_webview_window(CLIPBOARD) else {
        return;
    };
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

    if let Some(mgr) = app.try_state::<Arc<VaultManager>>() {
        mgr.set_blur_guard(false);
        let snap = mgr.snapshot();
        let _ = app.emit_to(CLIPBOARD, EVT_VAULT, &snap);
    }

    let dark = chrome::is_dark_for_app(app);
    chrome::apply_class_a(&w, true, dark);

    #[cfg(target_os = "macos")]
    {
        let cursor = ink_platform_macos::display::cursor_pt();
        let space = ink_platform_macos::space();
        let cursor_phys = space.to_phys(cursor.0, cursor.1);
        let layout = space.layout();
        if let Some(mon) = layout.nearest(cursor_phys) {
            let work_pt = space.rect_to_points(mon.work);
            let tx = (work_pt.x + (work_pt.w - WIDGET_W) / 2.0).max(work_pt.x + 8.0);
            let ty = (work_pt.y + (work_pt.h - WIDGET_H) / 2.0).max(work_pt.y + 8.0);
            if let Ok(ns) = w.ns_window() {
                ink_platform_macos::window::move_top_left_logical(ns, tx, ty);
                ink_platform_macos::window::configure(ns, ink_platform_macos::window::Role::Popover);
                ink_platform_macos::window::order_front(ns);
                ink_platform_macos::window::make_key(ns);
            }
        } else if let Ok(ns) = w.ns_window() {
            ink_platform_macos::window::order_front(ns);
            ink_platform_macos::window::make_key(ns);
        }
    }

    #[cfg(windows)]
    {
        let cursor = ink_platform_windows::screen::cursor_pos();
        let layout = ink_platform_windows::screen::monitor_layout();
        if let Some(mon) = layout.nearest(cursor) {
            let ww = (WIDGET_W * mon.scale).round() as i32;
            let wh = (WIDGET_H * mon.scale).round() as i32;
            let x = (mon.work.x + (mon.work.w - ww) / 2).max(mon.work.x);
            let y = (mon.work.y + (mon.work.h - wh) / 2).max(mon.work.y);
            let _ = w.set_size(tauri::LogicalSize::new(WIDGET_W, WIDGET_H));
            let _ = w.set_position(tauri::PhysicalPosition::new(x, y));
        }
        let _ = w.show();
        let _ = w.set_focus();
    }
}

pub(crate) fn list_snapshot<R: Runtime>(app: &AppHandle<R>) -> VaultSnapshot {
    app.try_state::<Arc<VaultManager>>()
        .map(|m| m.snapshot())
        .unwrap_or_else(|| VaultSnapshot {
            enabled: true,
            paused: false,
            paused_until: None,
            pause_indefinite: false,
            access_denied: false,
            total_bytes: 0,
            max_bytes: ink_domain::vault::DEFAULT_MAX_BYTES,
            max_items: ink_domain::vault::DEFAULT_MAX_ITEMS,
            pinned_count: 0,
            auto_paste: false,
            retention: VaultRetention::Session,
            entries: Vec::new(),
        })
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
        let mut prepared = adapters::prepare_clipboard_image(w, h, &bgra, png)?;
        let mut ok = false;
        for attempt in 0..4 {
            let h_dispatch = app.clone();
            let h_main = app.clone();
            let (tx, rx) = mpsc::sync_channel::<Result<(), adapters::ClipboardPutError>>(1);
            let prep_ptr = &mut prepared as *mut adapters::PreparedClipboardImage as usize;
            if h_dispatch
                .run_on_main_thread(move || {
                    // SAFETY: rx.recv()가 끝날 때까지 호출자 스택의 `prepared`는 살아 있다.
                    let prep = unsafe { &mut *(prep_ptr as *mut adapters::PreparedClipboardImage) };
                    let _ = tx.send(adapters::try_put_prepared_clipboard(&h_main, prep));
                })
                .is_err()
            {
                return Err("main thread unavailable".into());
            }
            match rx.recv_timeout(Duration::from_secs(2)) {
                Ok(Ok(())) => {
                    ok = true;
                    break;
                }
                Ok(Err(adapters::ClipboardPutError::Busy)) if attempt < 3 => {
                    std::thread::sleep(Duration::from_millis(40));
                }
                Ok(Err(adapters::ClipboardPutError::Busy)) => {
                    return Err("clipboard busy".into());
                }
                Ok(Err(adapters::ClipboardPutError::Failed(e))) => return Err(e),
                Err(_) => return Err("clipboard write timed out".into()),
            }
        }
        if !ok {
            return Err("clipboard write failed".into());
        }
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
            let _ = rt.store.save_index(&rt.index);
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
            rt.store.remove_entry_files(id);
            let _ = rt.store.save_index(&rt.index);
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
        for id in &removed {
            rt.store.remove_entry_files(id);
        }
        let _ = rt.store.save_index(&rt.index);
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
        let _ = rt.store.save_index(&rt.index);
        VaultManager::snapshot_locked(&rt, now_ms)
    };
    emit_vault_snapshot(app, &snap);
    snap
}

pub(crate) fn run_action<R: Runtime>(app: &AppHandle<R>, id: &str, action: &str) -> Result<(), String> {
    let Some(mgr) = app.try_state::<Arc<VaultManager>>() else {
        return Err("vault manager not initialized".into());
    };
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
            Ok(())
        }
        "saveFile" => {
            if entry.kind != VaultKind::Image {
                return Err("saveFile only supported for image entries".into());
            }
            let (w, h, bgra, has_alpha, _) = decode_entry_bgra(&store, &entry)?;
            let default_name = format!("clipboard-{}.png", entry.id);
            let picked: Option<PathBuf> = {
                #[cfg(target_os = "macos")]
                {
                    rfd::FileDialog::new()
                        .set_file_name(&default_name)
                        .add_filter("PNG Image", &["png"])
                        .add_filter("WebP Image", &["webp"])
                        .save_file()
                }
                #[cfg(not(target_os = "macos"))]
                {
                    use tauri_plugin_dialog::DialogExt;
                    app.dialog()
                        .file()
                        .set_file_name(&default_name)
                        .add_filter("PNG Image", &["png"])
                        .add_filter("WebP Image", &["webp"])
                        .blocking_save_file()
                        .and_then(|p| p.into_path().ok())
                }
            };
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
