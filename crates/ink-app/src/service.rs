//! InkService — 설정 바로 반영(R-SET-0), 단축키 즉시 등록 트랜잭션(R-KEY-3, 02 §6), 창 안 되돌리기.
//!
//! 단축키 바꾸기 = "새 키 등록 → 성공하면 옛 키 해제 → 저장". 어느 단계든 실패하면 옛 키 그대로.
//! 카탈로그로 추정한 다른 앱 겹침(Snipaste 등)은 실제로 등록해 보고 확인하고,
//! 규칙·이 표·설정 파일에서 읽은 키(PowerToys 저수준 훅)는 등록이 성공해도 막는다.

use crate::ports::{HotkeyError, LoadOutcome, NoopPresentationProbe, PersistHook, Ports, PresentationProbe, PresentationState, SaveRequest, StoreAck, StoreError, SystemEvent};
use crate::state::*;
use ink_domain::geometry::MonitorLayout;
use ink_domain::i18n::{tr, trf, Lang};
use ink_domain::mode::{self, Mode, ModeCommand};
use ink_domain::settings::{self, ExcludedApp, LoadError, RawOnboardingState, Settings};
use ink_domain::shortcuts::{canonicalize, catalog, resolve_fkey_status, spoken_for, to_accelerator, Analysis, Environment, KeyboardEnv, Level, Platform, SlotDef};
use ink_domain::snapshot::{filter_windows_with_surfaces, CaptureKind, Snapshot};
use ink_domain::timing::{self, EntryTiming, Stats};
use ink_domain::window_layout::{self, SettingsWindowLayout, WindowSection};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::sync::{Arc, Mutex};
use std::time::Instant;

/// 스크롤 캡처 워커 스레드가 잠금 밖에서 한 스텝의 대상 준비·영역 캡처·휠 스크롤을 수행하기 위한 포트.
pub trait ScrollStepPort: Send + 'static {
    fn prepare_scroll_target(&mut self) -> Result<(), String>;
    fn prepare_scroll_target_at(&mut self, _expected_cursor: ink_domain::geometry::PhysPoint, _slop: u32) -> Result<(), String> {
        self.prepare_scroll_target()
    }
    fn capture_region(&mut self, monitor: &ink_domain::geometry::Monitor, rect: ink_domain::geometry::PhysRect) -> Result<Vec<u8>, String>;
    fn scroll_down(&mut self) -> Result<bool, String>;
    fn scroll_down_at(&mut self, _expected_cursor: ink_domain::geometry::PhysPoint, _slop: u32) -> Result<bool, String> {
        self.scroll_down()
    }
}

/// 화면 포트 한 몸(`ScreenSource` + `MonitorProbe` — Windows `WindowsScreen`·맥 `MacScreen`)을 스크롤 워커 포트로 쓴다.
/// 동기 경로(`ports.screen`·`ports.monitors`)와 같은 플랫폼 함수를 워커 스레드에서 부를 뿐이라 이어 붙인 픽셀이 같다.
pub struct ScreenScrollPort<T>(pub T);

impl<T: crate::ports::ScreenSource + crate::ports::MonitorProbe + 'static> ScrollStepPort for ScreenScrollPort<T> {
    fn prepare_scroll_target(&mut self) -> Result<(), String> {
        crate::ports::MonitorProbe::prepare_scroll_target(&self.0)
    }

    fn prepare_scroll_target_at(&mut self, expected_cursor: ink_domain::geometry::PhysPoint, slop: u32) -> Result<(), String> {
        crate::ports::MonitorProbe::prepare_scroll_target_at(&self.0, expected_cursor, slop)
    }

    fn capture_region(&mut self, monitor: &ink_domain::geometry::Monitor, rect: ink_domain::geometry::PhysRect) -> Result<Vec<u8>, String> {
        crate::ports::ScreenSource::capture_region(&mut self.0, monitor, rect)
    }

    fn scroll_down(&mut self) -> Result<bool, String> {
        crate::ports::MonitorProbe::scroll_down(&self.0)
    }

    fn scroll_down_at(&mut self, expected_cursor: ink_domain::geometry::PhysPoint, slop: u32) -> Result<bool, String> {
        crate::ports::MonitorProbe::scroll_down_at(&self.0, expected_cursor, slop)
    }
}

/// 진입 시간 표본을 몇 개까지 기억할지(M1 통계, n ≥ 100).
const TIMING_KEEP: usize = 500;

/// 단축키를 잠시 꺼도 남겨 두는 칸(`` Alt+` ``).
pub const PAUSE_SLOT: &str = "pause";
/// 지연 촬영 카운트다운·스크롤 캡처 동안에만 임시 임대하는 취소 키(Esc) 전용 칸.
pub const DELAY_CANCEL_SLOT: &str = "__delay_cancel__";
const PROBE_SLOT: &str = "__probe";

/// 실행 중이면 "그 앱을 계속 쓴다"로 보는 대체 앱(02 §6.2-2). 값 = 카탈로그 keepKey.
const KNOWN_APPS: [(&str, &str); 5] = [
    ("snipaste.exe", "snipaste"),
    ("icanzoomit.exe", "icanzoomit"),
    ("zoomit.exe", "zoomit"),
    ("zoomit64.exe", "zoomit"),
    ("powertoys.exe", "powertoys"),
];

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum FailureKind {
    Analysis,
    Taken,
    Unsupported,
    Message(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Failure {
    kind: FailureKind,
    reason: String,
    owner: Option<String>,
}

impl Failure {
    fn reason_for(&self, lang: Lang, analysis: Option<&Analysis>) -> String {
        match &self.kind {
            FailureKind::Analysis => analysis.and_then(|a| a.reason_for(lang)).unwrap_or_else(|| self.reason.clone()),
            FailureKind::Taken => self
                .owner
                .as_ref()
                .map(|o| trf(lang, "shortcut.reason.owner", &[("owner", o)]))
                .unwrap_or_else(|| tr(lang, "error.hotkey.taken")),
            FailureKind::Unsupported => tr(lang, "error.hotkey.unsupported"),
            FailureKind::Message(s) => s.clone(),
        }
    }
}

#[derive(Clone, Debug)]
pub(crate) enum StartupNotice {
    KeyOrText(String),
    NewerSchema(u32),
    LoadFailedReset(LoadError),
    ReadOnlyDir,
    Text(String),
}

impl StartupNotice {
    fn render(&self, lang: Lang) -> String {
        match self {
            Self::KeyOrText(s) => tr(lang, s),
            Self::NewerSchema(v) => LoadError::NewerSchema(*v).message(lang),
            Self::LoadFailedReset(e) => {
                let err = e.message(lang);
                trf(lang, "error.settings.loadFailedReset", &[("err", &err)])
            }
            Self::ReadOnlyDir => tr(lang, "error.settings.readOnlyDir"),
            Self::Text(s) => s.clone(),
        }
    }
}

#[derive(Clone, Debug)]
pub(crate) enum Undo {
    Setting { path: String, prev: Value },
    Shortcut { id: String, prev: String },
    Batch(Vec<Undo>),
    /// 가져오기처럼 한꺼번에 바뀐 것 — 통째로 되돌린다
    Whole(Box<Settings>),
}

/// 가져오기 미리 보기(05 §1 C: "12개 항목이 바뀌어요" 시트).
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportPreview {
    pub ok: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    pub changes: Vec<settings::Change>,
    /// 읽을 수 없어 처음 값으로 둔 항목
    pub warnings: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HotkeyOutcome {
    /// 아직 서비스가 처리하지 않는 동작 — 칸 ID(어댑터가 처리하거나 "준비 중")
    Start(String),
    /// 캡처 모드를 시작·전환·끝냄
    Captured,
    /// 실시간 확대를 시작·끝냄·배율 바꿈(live_zoom.rs)
    Zoom,
    /// 활성 창의 맨 위 고정 키를 처리함
    Topmost,
    /// 전역 화면 고정(클립보드 워커에 비동기 읽기 요청)
    PinFromClipboard(crate::ports::PinReadTicket),
    /// 전역 화면 고정 / 숨기기·보이기 처리 완료
    Pin,
    /// 단축키 잠시 끄기·켜기를 처리함
    Toggled(bool),
    Ignored,
    /// 판서·칠판을 시작·전환·끝냄(판서 중 직전 판서 키 = 그 자리 복원)
    Draw,
    /// 수업·발표 타이머 창 열기 또는 포커스(Alt+4 / Option+4)
    Timer,
    /// 클립보드 보관함 빠른 위젯 열기·닫기(Alt+V / Option+V)
    ClipboardVault,
}

fn ms(d: std::time::Duration) -> f64 {
    d.as_secs_f64() * 1000.0
}

/// 오버레이 진입 시 모니터별 준비 완료(`overlayReady(session, monitorId, epoch)`)를 추적한다(R-CAP-30).
pub(crate) struct PendingEntry {
    pub(crate) pressed: Instant,
    pub(crate) timing: EntryTiming,
    pub(crate) epoch: u64,
    pub(crate) expected_monitors: BTreeSet<u32>,
    pub(crate) ready_monitors: BTreeSet<u32>,
    pub(crate) cursor_monitor: Option<u32>,
    pub(crate) cursor_ready_ms: Option<f64>,
    pub(crate) all_ready_ms: Option<f64>,
    /// 오버레이를 띄운 순간(서비스 시계 ms) — 첫 장면 감시의 기준점.
    pub(crate) shown_ms: u64,
    /// 첫 장면이 늦어 창을 한 번 다시 띄웠는지.
    pub(crate) recovered: bool,
    /// 이 세션에서 오버레이가 사용자 조작(포인터·키)을 한 번이라도 넘겼는지 — 창이 살아 있다는 증거.
    pub(crate) user_input: bool,
}

/// 커서 모니터 오버레이가 이 시간 안에 첫 장면을 알리지 않으면 창을 한 번 다시 띄운다.
/// 맥 전체 화면 Space에서 패널이 지금 Space에 합류하지 못하면 웹뷰가 그리지도 입력을 받지도 못한다
/// (정지 화면 네이티브 창만 보여 "범위 선택 화면은 떴는데 캡처가 안 됨"). 정상 진입은 0.1~0.5초.
pub(crate) const ENTRY_STALL_RECOVER_MS: u64 = 800;
/// 다시 띄운 뒤에도 첫 장면도 사용자 조작도 없으면 이 시간에 캡처를 닫고 알린다(조용히 멈춰 있지 않게).
pub(crate) const ENTRY_STALL_GIVE_UP_MS: u64 = 3_000;

impl PendingEntry {
    /// 커서 모니터(모르면 아무 모니터) 오버레이가 첫 장면을 그렸는지.
    pub(crate) fn cursor_scene_ready(&self) -> bool {
        self.timing.ready_ms.is_some()
            || self.cursor_ready_ms.is_some()
            || (self.cursor_monitor.is_none() && !self.ready_monitors.is_empty())
    }

    /// 다음 감시 시점(서비스 시계 ms). 할 일이 없으면 None.
    pub(crate) fn stall_deadline_ms(&self) -> Option<u64> {
        if self.cursor_scene_ready() {
            None
        } else if !self.recovered {
            Some(self.shown_ms.saturating_add(ENTRY_STALL_RECOVER_MS))
        } else if !self.user_input {
            Some(self.shown_ms.saturating_add(ENTRY_STALL_GIVE_UP_MS))
        } else {
            None
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WindowLayoutSave {
    Saved,
    Unchanged,
    Readonly,
    Failed,
}

pub struct PendingSettingUpdate {
    pub path: String,
    pub prev: Value,
    pub rev: u64,
}

pub enum SettingUpdateStep {
    Done(Box<UpdateResult>),
    Pending(PendingSettingUpdate),
}

pub struct PendingUndo {
    pub(crate) entry: Undo,
    /// 꺼낸 되돌리기 기록의 원래 개정(실패하면 같은 자리로 되돌려 넣는다)
    pub(crate) entry_rev: u64,
    pub(crate) prev_snapshot: Settings,
    /// 이 되돌리기가 바꾼 키(값 경로·`shortcuts.<id>`)
    pub(crate) changed: Vec<String>,
    pub rev: u64,
}

pub enum UndoStep {
    Done(Box<UpdateResult>),
    Pending(PendingUndo),
}

pub struct PendingResetAll {
    pub(crate) prev_settings: Settings,
    pub(crate) changed: Vec<String>,
    /// 초기화가 비운 되돌리기 기록(실패하면 되살린다)
    pub(crate) stashed_history: Vec<(u64, Undo)>,
    pub rev: u64,
}

pub enum ResetAllStep {
    Done(Box<InkState>),
    Pending(PendingResetAll),
}

pub struct PendingApplyImport {
    pub(crate) prev_settings: Settings,
    pub(crate) changed: Vec<String>,
    pub rev: u64,
}

pub enum ApplyImportStep {
    Done(Box<UpdateResult>),
    Pending(PendingApplyImport),
}

pub struct PendingSetShortcut {
    pub id: String,
    pub prev: String,
    pub combo: String,
    pub status: RowStatus,
    pub rev: u64,
}

pub enum SetShortcutStep {
    Done(SetShortcutResult),
    Pending(PendingSetShortcut),
}

pub struct PendingResetShortcutGroup {
    pub(crate) done: Vec<Undo>,
    pub failed: usize,
    pub rev: u64,
    /// 묶음 기본값 복원인지, 기본 단축키 2판 질문의 [새 키로 바꾸기]인지(끝 섬 문구·질문 마커가 다르다).
    pub(crate) purpose: ShortcutBatchPurpose,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ShortcutBatchPurpose {
    ResetGroup,
    DefaultsNotice,
}

pub enum ResetShortcutGroupStep {
    Done(Box<InkState>),
    Pending(PendingResetShortcutGroup),
}

/// 디스크 쓰기 성공이 확인된 설정 스냅숏(개정별) — 쓰기 실패 롤백의 기준.
/// 요청 `r`이 실패하면 `r`보다 앞서 예약돼 성공한 마지막 스냅숏의 값으로 되돌린다. 뒤의 쓰기는 `r`의 (실패한) 값을
/// 함께 실었을 수 있어 기준이 될 수 없다. 저장 워커 스레드의 완료 콜백이 쓰기 순서대로 기록하므로 `finish_*` 순서와 무관하다.
#[derive(Default)]
pub(crate) struct DurableSettings {
    snapshots: BTreeMap<u64, Settings>,
    /// 완료(`finish_*`)를 기다리는 ack 쓰기 개정 — 이보다 앞선 기준 스냅숏 하나는 남겨 둔다
    inflight: BTreeSet<u64>,
}

/// 기준 스냅숏을 이만큼 넘게 쌓지 않는다(완료가 오지 않은 요청이 남아도 메모리가 늘지 않게).
const DURABLE_SNAPSHOTS_MAX: usize = 32;

impl DurableSettings {
    fn initial(rev: u64, settings: Settings) -> Self {
        let mut d = Self::default();
        d.snapshots.insert(rev, settings);
        d
    }

    /// 가장 오래 기다리는 요청보다 앞선 마지막 스냅숏과 그 뒤 것만 남긴다(기다리는 요청이 없으면 마지막 하나).
    fn prune(&mut self) {
        let floor = match self.inflight.first() {
            Some(&min) => self.snapshots.range(..min).next_back().map(|(r, _)| *r),
            None => self.snapshots.keys().next_back().copied(),
        };
        if let Some(floor) = floor {
            self.snapshots = self.snapshots.split_off(&floor);
        }
        while self.snapshots.len() > DURABLE_SNAPSHOTS_MAX {
            self.snapshots.pop_first();
        }
    }

    /// 개정 `rev`보다 앞서 성공한 마지막 스냅숏에서 키 값을 꺼낸다.
    fn value_before(&self, rev: u64, key: &str) -> Option<Value> {
        self.snapshots
            .range(..rev)
            .next_back()
            .and_then(|(_, s)| settings_key_value(s, key))
    }
}

/// `finish_*`가 끝나면(돌아가는 모든 길에서) 그 요청의 대기 표시를 지우고 기준 스냅숏을 정리한다.
pub(crate) struct InflightGuard {
    cell: Arc<Mutex<DurableSettings>>,
    revs: Vec<u64>,
}

impl Drop for InflightGuard {
    fn drop(&mut self) {
        let mut d = lock_durable(&self.cell);
        for rev in &self.revs {
            d.inflight.remove(rev);
        }
        d.prune();
    }
}

fn lock_durable(cell: &Mutex<DurableSettings>) -> std::sync::MutexGuard<'_, DurableSettings> {
    cell.lock().unwrap_or_else(|e| e.into_inner())
}

fn note_durable(cell: &Mutex<DurableSettings>, rev: u64, snapshot: Settings) {
    let mut d = lock_durable(cell);
    d.snapshots.insert(rev, snapshot);
    d.prune();
}

/// 단축키 표(`rows`)를 만든 입력. 상태를 보낼 때마다 73칸 충돌 분석을 다시 하지 않도록, 입력이 같으면 지난 표를 쓴다.
/// 표는 언어·단축키 값·OS 등록 여부·등록 실패·다른 앱 환경으로만 정해진다(카탈로그·플랫폼은 고정).
pub(crate) struct RowsInput {
    lang: Lang,
    shortcuts: BTreeMap<String, String>,
    registered: Vec<String>,
    failures: BTreeMap<String, Failure>,
    env: Environment,
}

impl RowsInput {
    fn of(svc: &InkService) -> Self {
        RowsInput {
            lang: svc.lang(),
            shortcuts: svc.settings.shortcuts.clone(),
            registered: svc.registered.keys().cloned().collect(),
            failures: svc.failures.clone(),
            env: svc.env.clone(),
        }
    }

    fn matches(&self, svc: &InkService) -> bool {
        self.lang == svc.lang()
            && self.shortcuts == svc.settings.shortcuts
            && self.registered.len() == svc.registered.len()
            && self.registered.iter().zip(svc.registered.keys()).all(|(a, b)| a == b)
            && self.failures == svc.failures
            && self.env == svc.env
    }
}

/// 잠긴 채 시작한 순간의 메모리 값(백업 또는 처음 값).
pub(crate) struct RecoveryBase {
    ranges: ink_domain::history::History,
}

/// 이번 실행에서 손댄 키(값 경로·`shortcuts.<id>`)의 메모리 값을 디스크 설정 위에 얹는다. 값이 시작 값으로
/// 돌아왔어도(바꿨다가 되돌림) 사용자의 마지막 선택이므로 얹는다. 시작 마법사 키는 디스크 기준이라 얹지 않는다.
fn overlay_session_changes<'a>(disk: &mut Settings, mem: &Settings, touched: impl Iterator<Item = &'a String>) {
    for key in touched {
        if key.starts_with("onboarding.") {
            continue;
        }
        match key.strip_prefix("shortcuts.") {
            Some(id) => {
                if let Some(combo) = mem.shortcuts.get(id) {
                    disk.shortcuts.insert(id.to_string(), combo.clone());
                }
            }
            None => {
                if let Some(val) = mem.values.get(key) {
                    disk.values.insert(key.clone(), val.clone());
                }
            }
        }
    }
}

/// 디스크 범위 기록에 이번 실행에서 새로 남긴 기록을 앞에 합친다(같은 범위는 하나로, 최신이 앞, `max`까지).
fn merge_session_ranges(
    disk: &ink_domain::history::History,
    mem: &ink_domain::history::History,
    base: &ink_domain::history::History,
    max: usize,
) -> ink_domain::history::History {
    let mut entries: Vec<ink_domain::history::HistoryEntry> = mem.entries.iter().filter(|e| !base.entries.contains(e)).cloned().collect();
    for e in &disk.entries {
        if !entries.iter().any(|x| x.rect == e.rect && x.layout == e.layout) {
            entries.push(e.clone());
        }
    }
    entries.sort_by_key(|e| std::cmp::Reverse(e.at));
    entries.truncate(max);
    ink_domain::history::History { entries }
}

/// 회복 때 디스크에서 읽은 시작 마법사 키를 시작 로드와 같은 규칙으로 정리한다(이번 실행에서는 자동으로 열지 않는다).
/// 디스크의 '기다림'(`pending`)과 한 번 이어 열기(`resumeOnceStep`)는 시도 상한 전이면 그대로 둬 다음 실행이 다시 시도한다.
fn normalize_onboarding_from_disk(data: &Value, s: &mut Settings, platform: Platform, lang: Lang) {
    let raw = settings::inspect_raw_onboarding_state(data);
    let attempts = s.get("onboarding.attempts").and_then(Value::as_u64).unwrap_or(0).min(u64::from(u8::MAX)) as u8;
    let resume = s.get("onboarding.resumeOnceStep").and_then(Value::as_i64).filter(|n| (0..=5).contains(n));
    let finish = |s: &mut Settings| {
        let _ = s.set_for("onboarding.done", &Value::Bool(true), platform, lang);
        let _ = s.set_for("onboarding.resumeOnceStep", &serde_json::json!(-1), platform, lang);
    };
    let pending = raw == settings::RawOnboardingState::Known("pending");
    if resume.is_some() || pending {
        if attempts >= MAX_WIZARD_ATTEMPTS {
            if pending {
                let _ = s.set_for("onboarding.state", &serde_json::json!("dismissed"), platform, lang);
            }
            finish(s);
        }
        return;
    }
    match raw {
        settings::RawOnboardingState::Missing | settings::RawOnboardingState::Invalid => {
            let _ = s.set_for("onboarding.state", &serde_json::json!("legacy"), platform, lang);
            finish(s);
        }
        settings::RawOnboardingState::Unknown(_) | settings::RawOnboardingState::Known(_) => {
            if !s.bool("onboarding.done") || s.get("onboarding.resumeOnceStep").and_then(Value::as_i64).unwrap_or(-1) != -1 {
                finish(s);
            }
        }
    }
}

/// 되돌리기 기록이 바꾼 키(값 경로·`shortcuts.<id>`)와 원래 값. `Whole`은 키를 특정하지 않는다.
fn undo_prevs(entry: &Undo) -> Vec<(String, Value)> {
    match entry {
        Undo::Setting { path, prev } => vec![(path.clone(), prev.clone())],
        Undo::Shortcut { id, prev } => vec![(shortcut_key(id), Value::String(prev.clone()))],
        Undo::Batch(list) => list.iter().flat_map(undo_prevs).collect(),
        Undo::Whole(_) => Vec::new(),
    }
}

/// 기록이 키를 되돌리는지(`Whole`은 모든 키).
fn undo_touches(entry: &Undo, key: &str) -> bool {
    match entry {
        Undo::Setting { path, .. } => path == key,
        Undo::Shortcut { id, .. } => key.strip_prefix("shortcuts.") == Some(id.as_str()),
        Undo::Batch(list) => list.iter().any(|e| undo_touches(e, key)),
        Undo::Whole(_) => true,
    }
}

/// 기록이 키를 되돌릴 때 갈 값을 바꾼다.
fn set_undo_prev(entry: &mut Undo, key: &str, value: &Value) {
    match entry {
        Undo::Setting { path, prev } if path == key => *prev = value.clone(),
        Undo::Shortcut { id, prev } if key.strip_prefix("shortcuts.") == Some(id.as_str()) => {
            *prev = value.as_str().unwrap_or_default().to_string();
        }
        Undo::Batch(list) => {
            for e in list.iter_mut() {
                set_undo_prev(e, key, value);
            }
        }
        Undo::Whole(prev) => match key.strip_prefix("shortcuts.") {
            Some(id) => {
                prev.shortcuts.insert(id.to_string(), value.as_str().unwrap_or_default().to_string());
            }
            None => {
                prev.values.insert(key.to_string(), value.clone());
            }
        },
        _ => {}
    }
}

fn shortcut_key(id: &str) -> String {
    format!("shortcuts.{id}")
}

/// 설정에서 키(값 경로·`shortcuts.<id>`) 하나의 값을 꺼낸다.
fn settings_key_value(s: &Settings, key: &str) -> Option<Value> {
    match key.strip_prefix("shortcuts.") {
        Some(id) => s.shortcuts.get(id).map(|c| Value::String(c.clone())),
        None => s.get(key).cloned(),
    }
}

/// 두 설정 사이에 바뀐 키(값 경로·`shortcuts.<id>`).
fn changed_keys(before: &Settings, after: &Settings) -> Vec<String> {
    before.diff(after).into_iter().map(|c| c.path).collect()
}

fn batch_shortcut_keys(done: &[Undo]) -> Vec<String> {
    done.iter()
        .filter_map(|e| match e {
            Undo::Shortcut { id, .. } => Some(shortcut_key(id)),
            _ => None,
        })
        .collect()
}

/// 설정 창 배치 저장 추적 — 디스크 쓰기가 성공(ack)한 뒤에만 `persisted`를 갱신한다.
#[derive(Default)]
pub(crate) struct WindowPersist {
    persisted: Option<SettingsWindowLayout>,
    persisted_seq: u64,
    inflight: Option<(u64, SettingsWindowLayout)>,
    seq: u64,
}

/// 시작 시 초기 설정 마법사(`ink-wizard`)를 자동으로 띄울지 여부.
/// - `FreshInstall`: 설정 파일이 전혀 없는 진짜 최초 설치(읽기 전용 제외) 또는 아직 화면 확인(`seen`) 전 재시도
/// - `ResumeOnce(step)`: macOS 권한 재시작으로 딱 1회 특정 카드부터 이어 열기
/// - `Silent`: 기존 설치 · 업데이트 · 손상 복구 · 읽기 전용 · 자동 실행 · 발표 모드 · 정책 차단 등 자동 열기 금지
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StartupWizardTrigger {
    FreshInstall,
    ResumeOnce(u8),
    Silent,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WizardOpenRequest {
    Official(u8),
    Replay(u8),
}

pub const MAX_WIZARD_ATTEMPTS: u8 = 3;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct StartupContext {
    pub autostart_launch: bool,
    pub presentation_blocked: bool,
    pub policy_disabled: bool,
    pub store_to_nsis: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OnboardingReason {
    Fresh,
    PendingRetry,
    AttemptsExhausted,
    AutostartLaunch,
    PresentationBlocked,
    ReadOnly,
    LegacyNoStateKey,
    AlreadyFinished,
    UnknownStatePreserved,
    LegacyArtifact,
    CorruptReset,
    IoError,
    StoreToNsis,
    ResumeOnce,
    PolicyDisabled,
    NewerSchema,
}

impl OnboardingReason {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Fresh => "fresh",
            Self::PendingRetry => "pending_retry",
            Self::AttemptsExhausted => "attempts_exhausted",
            Self::AutostartLaunch => "autostart_launch",
            Self::PresentationBlocked => "presentation_blocked",
            Self::ReadOnly => "readonly",
            Self::LegacyNoStateKey => "legacy_no_state_key",
            Self::AlreadyFinished => "already_finished",
            Self::UnknownStatePreserved => "unknown_state_preserved",
            Self::LegacyArtifact => "legacy_artifact",
            Self::CorruptReset => "corrupt_reset",
            Self::IoError => "io_error",
            Self::StoreToNsis => "store_to_nsis",
            Self::ResumeOnce => "resume_once",
            Self::PolicyDisabled => "policy",
            Self::NewerSchema => "newer_schema",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StartupWizardDecision {
    pub trigger: StartupWizardTrigger,
    pub reason: OnboardingReason,
    pub attempt: u8,
    pub legacy_nudge: bool,
    pub readonly_nudge: bool,
    pub exhausted_nudge: bool,
    pub deferred_autostart: bool,
    pub deferred_presentation: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WizardAttemptResult {
    Proceed(u8),
    Exhausted,
}

pub struct InkService {
    pub(crate) ports: Ports,
    pub(crate) platform: Platform,
    pub(crate) version: String,
    pub(crate) settings: Settings,
    pub(crate) settings_revision: u64,
    /// 키(값 경로·`shortcuts.<id>`)별 마지막 메모리 변경 개정 — 실패 롤백은 이 개정이 그 요청 것일 때만 한다.
    pub(crate) setting_key_rev: BTreeMap<String, u64>,
    pub(crate) durable: Arc<Mutex<DurableSettings>>,
    pub(crate) env: Environment,
    pub(crate) hotkeys_enabled: bool,
    /// 설정에서 단축키를 녹화하는 중(R2-KEY-REC) — 전역 키를 모두 조용히 풀어 둔다
    pub(crate) capturing_keys: bool,
    /// 칸 → 등록한 가속기
    pub(crate) registered: BTreeMap<String, String>,
    /// 등록하지 못한 전역 칸과 이유
    pub(crate) failures: BTreeMap<String, Failure>,
    /// 실패한 줄마다 보여 준 첫 추천 — 다른 줄과 겹치지 않게
    pub(crate) offered: BTreeMap<String, String>,
    /// 되돌리기 기록(개정, 항목) — 저장을 기다리는 변경도 시작 단계에서 넣어 Ctrl+Z 순서를 지킨다.
    pub(crate) history: Vec<(u64, Undo)>,
    /// 저장 실패로 빼야 했지만 이미 되돌리기로 꺼내져 있던 기록의 개정(되돌리기가 실패해도 다시 넣지 않는다)
    pub(crate) dropped_history: BTreeSet<u64>,
    pub(crate) readonly: bool,
    /// 시작 읽기 I/O 오류로 읽기 전용 — 저장소가 다시 읽기에 성공하면 설정을 다시 싣는다
    pub(crate) store_recovering: bool,
    pub(crate) notices: Vec<StartupNotice>,
    pub(crate) topmost: crate::topmost::TopmostState,
    // ── 모드·캡처(단계 2) ──
    pub(crate) shutting_down: bool,
    tick_wake: Option<std::sync::mpsc::SyncSender<()>>,
    pub(crate) epoch: Instant,
    pub(crate) mode: Mode,
    pub(crate) session_seq: u64,
    /// 지난번 오버레이를 맞춘 배치 — 지문이 다르면 다시 맞춘다
    pub(crate) prepared: Option<MonitorLayout>,
    pub(crate) overlay_epoch: u64,
    pub(crate) snapshot: Option<Snapshot>,
    /// (단축키 시각, 진입 계측, 모니터별 준비) — UI가 그렸다고 알리면 마감
    pub(crate) pending: Option<PendingEntry>,
    pub(crate) ready_samples: VecDeque<f64>,
    pub(crate) secure_notified: bool,
    // ── 고르기·결과(단계 3) ──
    pub(crate) cap: crate::capture::CaptureState,
    // ── 판서·칠판(단계 4) ──
    pub(crate) draw: crate::draw::DrawState,
    // ── 실시간 확대(단계 5) ──
    pub(crate) zoom: crate::live_zoom::ZoomState,
    // ── 패키지 모드·자동 실행·업데이터(D3) ──
    pub(crate) pkg: crate::package::PackageState,
    // ── 창 캡처·바로 캡처·녹화(단계 6) ──
    pub(crate) rec: crate::record::RecordState,
    // ── 맥 권한(M10) ──
    pub(crate) permissions: Option<crate::state::Permissions>,
    pub(crate) microphone: Option<crate::state::MicStatus>,
    /// 이 PC 사정을 잠금 밖에서 다시 모아 달라고 부탁하는 곳(어댑터의 탐지 일꾼)
    pub(crate) env_refresher: Box<dyn crate::ports::EnvRefresher>,
    /// 손쉬운 사용 칩을 이번 실행에 보였음(캡처 모드 섬에 한 번만)
    pub(crate) ax_chip_shown: bool,
    /// 설정 창 배치(`sections["window"]`) — 일반 설정·undo·내보내기와 독립
    pub(crate) window_layout: WindowSection,
    pub(crate) window_persist: Arc<Mutex<WindowPersist>>,
    // ── 기능 키(F1~F12) 환경 및 검증 상태 ──
    pub(crate) keyboard_env: KeyboardEnv,
    pub(crate) keyboard_state: KeyboardState,
    pub(crate) telemetry: std::sync::Arc<dyn crate::ports::TelemetrySink>,
    pub(crate) startup_wizard: StartupWizardTrigger,
    pub(crate) startup_decision: StartupWizardDecision,
    pub(crate) settings_persisted: bool,
    pub(crate) wizard_session_active: bool,
    io_fallback_start: bool,
    /// 잠긴 채(읽기 전용으로) 시작했을 때의 설정·범위 기록·창 배치 — 회복 때 이번 실행에서 바뀐 것만 디스크 위에 얹는다.
    recovery_base: Option<RecoveryBase>,
    /// 이번 실행에서 설정 창 배치 저장을 요청했는지(회복 때 디스크 값보다 이번 실행의 배치를 지킨다)
    window_saved_in_session: bool,
    /// 이번 실행에서 사용자 명령이 대상으로 삼은 키(모두 처음으로·가져오기·F키 확인 등) — 값이 그대로여도 회복 때
    /// 디스크 값보다 앞선다. 실패 롤백용 `setting_key_rev`와 따로 둔다.
    session_touched: BTreeSet<String>,
    /// 단축키 표를 실제로 만든 횟수(상태 방송 비용 확인용)
    rows_built: std::sync::atomic::AtomicU64,
    /// 마지막으로 만든 단축키 표와 그 입력
    rows_cache: Mutex<Option<(RowsInput, Arc<[ShortcutRow]>)>>,
    /// 저장소 회복 등으로 OS 효과(자동 실행·통계·자동 업데이트 등)를 지금 설정에 다시 맞춰야 함
    runtime_resync: bool,
    /// 방금 롤백에서 '지금 키를 그대로 두었다' 안내를 띄움 — 이어지는 일반 저장 실패 안내로 덮지 않는다
    kept_conflict_island: bool,
    pub(crate) startup_nudge_emitted: bool,
    pub(crate) last_saved_island_path: Option<String>,
    pub(crate) presentation_probe: Arc<dyn PresentationProbe>,
    pub(crate) startup_autostart_launch: bool,
    pub(crate) startup_policy_disabled: bool,
    pub(crate) window_notice_jit_armed: bool,
    /// 기본 단축키 2판 질문: 옛 키로 그 기능을 쓴 뒤 평소 상태로 돌아오면 1회 묻는다(시작 섬을 못 띄운 경우).
    pub(crate) defaults_notice_jit_armed: bool,
}

/// 권한 단추 동작(M10) — 플러그인이 받아 요청 + 설정 칸 열기를 한다.
pub const ACTION_PERM_SCREEN: &str = "perm.screen";
pub const ACTION_PERM_AX: &str = "perm.accessibility";
pub const ACTION_PERM_MIC: &str = "perm.microphone";
/// 권한을 다시 읽는다(R2-ONB-2 — 첫 실행 카드·설정 점검이 열려 있는 동안 1초마다). 바뀌었을 때만 상태를 보낸다.
pub const ACTION_PERM_REFRESH: &str = "perm.refresh";
/// 기능 키(F1~F12) 검증·초기화·외부 설정 열기 동작.
pub const ACTION_FKEY_VERIFY: &str = "fkey.verify";
pub const ACTION_FKEY_RESET: &str = "fkey.reset";
pub const ACTION_FKEY_OPEN_SETTINGS: &str = "fkey.openSettings";
pub const ACTION_FKEY_OPEN_LOGI: &str = "fkey.openLogi";
/// Windows 빠른 캡처 기본 키(`F2` → `Ctrl+F1`) 1회 안내 섬·배너 액션.
pub const ACTION_SETTINGS_OPEN_SHORTCUTS: &str = "settings.openShortcuts";
pub const ACTION_WINDOW_NOTICE_SWITCH: &str = "shortcut.windowNotice.switch";
pub const ACTION_WINDOW_NOTICE_KEEP: &str = "shortcut.windowNotice.keep";
/// 기존 사용자에게 기본 단축키 2판(Ctrl+1~4 · Alt+1~4)으로 바꿀지 1회 묻는 섬·배너 액션.
pub const ACTION_DEFAULTS_NOTICE_SWITCH: &str = "shortcut.defaultsNotice.switch";
pub const ACTION_DEFAULTS_NOTICE_KEEP: &str = "shortcut.defaultsNotice.keep";
/// 기본 단축키 2판 질문 섬 표시 시간(ms) — 바뀌는 키를 읽고 고를 시간을 준다.
pub const DEFAULTS_NOTICE_ISLAND_MS: u32 = 20_000;
/// 권한 안내 섬은 설정 앱을 다녀올 동안 남겨 둔다.
pub const PERMISSION_ISLAND_MS: u32 = 15_000;
/// Windows 빠른 캡처 단축키 변경 1회 안내 섬 표시 시간(ms).
pub const WINDOW_KEY_NOTICE_ISLAND_MS: u32 = 15_000;

fn peek_lang(file: &Value) -> Lang {
    let s = file
        .pointer("/sections/settings/data/values/general.lang")
        .or_else(|| file.pointer("/sections/settings/data/general.lang"))
        .or_else(|| file.pointer("/sections/settings/data/general/lang"))
        .and_then(Value::as_str)
        .unwrap_or("");
    Lang::from_setting(s)
}

fn failure_of(a: &Analysis, lang: Lang) -> Failure {
    let top = a.hard_block().or_else(|| a.top());
    Failure {
        kind: FailureKind::Analysis,
        reason: a.reason_for(lang).or_else(|| top.map(|t| t.what.clone())).unwrap_or_else(|| tr(lang, "error.hotkey.unusable")),
        owner: top.and_then(|t| t.owner.clone()),
    }
}

impl InkService {
    /// 모드 섬 둘째 줄(처음 3번과 `?`일 때만 보임 — 섬 호스트가 정함).
    pub(crate) fn capture_island(&self, kind: CaptureKind) -> IslandEvent {
        let (text, variant, hints): (String, &str, Vec<(String, String)>) = match kind {
            CaptureKind::Region => (
                self.t("island.capture.regionTitle"),
                "region",
                vec![
                    (self.t("island.hint.key.wheel"), self.t("island.hint.resize")),
                    ("Tab".into(), self.t("island.hint.window")),
                    ("Enter".into(), self.t("island.hint.copy")),
                    ("Esc".into(), self.t("island.hint.cancel")),
                ],
            ),
            CaptureKind::Window => {
                let win_key = self
                    .key_text("window")
                    .unwrap_or_else(|| catalog().default_combo("window", self.platform));
                (
                    self.t("island.capture.windowTitle"),
                    "window",
                    vec![
                        (self.t("island.hint.key.click"), self.t("island.hint.shoot")),
                        (win_key, self.t("island.hint.currentWindow")),
                        ("Esc".into(), self.t("island.hint.cancel")),
                    ],
                )
            }
            CaptureKind::Fixed => (
                self.t("island.capture.fixedTitle"),
                "region",
                vec![
                    (self.t("island.hint.key.click"), self.t("island.hint.shoot")),
                    ("Enter".into(), self.t("island.hint.shoot")),
                    ("Esc".into(), self.t("island.hint.cancel")),
                ],
            ),
            CaptureKind::Freehand => (
                self.t("island.capture.freehandTitle"),
                "region",
                vec![(self.t("island.hint.key.drag"), self.t("island.hint.draw")), ("Esc".into(), self.t("island.hint.cancel"))],
            ),
            CaptureKind::Scroll => (
                self.t("island.capture.scrollTitle"),
                "region",
                vec![(self.t("island.hint.key.drag"), self.t("island.hint.area")), ("Esc".into(), self.t("island.hint.cancel"))],
            ),
            CaptureKind::Record => (
                self.t("island.capture.recordTitle"),
                "region",
                vec![
                    (self.t("island.hint.key.drag"), self.t("island.hint.area")),
                    (self.t("island.hint.key.click"), self.t("island.hint.monitor")),
                    ("Esc".into(), self.t("island.hint.cancel")),
                ],
            ),
        };
        let pairs: Vec<(&str, &str)> = hints.iter().map(|(k, l)| (k.as_str(), l.as_str())).collect();
        let mut ev = IslandEvent::new(IslandKind::Mode, text).variant(variant).hints(&pairs);
        ev.mode = Some(kind.slot().into());
        ev.avoid_rect = match (kind, self.snapshot.as_ref()) {
            (CaptureKind::Window, Some(snap)) => self.cap.drawn.or_else(|| snap.window_at(snap.cursor, true).map(|w| w.rect)),
            (_, Some(snap)) => self.cap.selector.as_ref().and_then(|s| s.rect()).or_else(|| snap.default_highlight()),
            (_, None) => None,
        };
        ev
    }

    pub fn new(ports: Ports, platform: Platform, version: impl Into<String>) -> Self {
        Self::new_with_context(ports, platform, version, StartupContext::default())
    }

    pub fn new_with_context(mut ports: Ports, platform: Platform, version: impl Into<String>, ctx: StartupContext) -> Self {
        let loaded = ports.store.load();
        // 범위 기록(05 §4) — 설정과 같은 파일의 history 구역
        let ranges = loaded
            .file
            .as_ref()
            .and_then(|f| f.pointer("/sections/history/data"))
            .and_then(|v| serde_json::from_value::<ink_domain::history::History>(v.clone()).ok())
            .unwrap_or_default();
        let window_layout = window_layout::parse_window_section(loaded.file.as_ref());
        let mut notices: Vec<StartupNotice> = loaded.notice.into_iter().map(StartupNotice::KeyOrText).collect();
        let mut readonly = ports.store.location().read_only || loaded.outcome == LoadOutcome::IoError;
        let mut migrated_pin_shortcut = false;
        let mut migrated_share_compat = false;
        let mut save_onboarding_heal = false;
        let mut settings_persisted = false;
        let mut decision = StartupWizardDecision {
            trigger: StartupWizardTrigger::Silent,
            reason: OnboardingReason::Fresh,
            attempt: 0,
            legacy_nudge: false,
            readonly_nudge: false,
            exhausted_nudge: false,
            deferred_autostart: false,
            deferred_presentation: false,
        };

        let mark_legacy_mem = |s: &mut Settings, lang: Lang| {
            let _ = s.set_for("onboarding.state", &serde_json::json!("legacy"), platform, lang);
            let _ = s.set_for("onboarding.done", &Value::Bool(true), platform, lang);
            let _ = s.set_for("onboarding.resumeOnceStep", &serde_json::json!(-1), platform, lang);
        };

        let settings = match loaded.file {
            None => {
                let mut s = Settings::defaults(platform);
                match loaded.outcome {
                    LoadOutcome::IoError => {
                        readonly = true;
                        mark_legacy_mem(&mut s, Lang::Ko);
                        decision.reason = OnboardingReason::IoError;
                    }
                    LoadOutcome::CorruptNoBackup => {
                        mark_legacy_mem(&mut s, Lang::Ko);
                        decision.reason = OnboardingReason::CorruptReset;
                        save_onboarding_heal = !readonly;
                    }
                    _ => {
                        if ctx.policy_disabled {
                            mark_legacy_mem(&mut s, Lang::Ko);
                            decision.reason = OnboardingReason::PolicyDisabled;
                        } else if ctx.store_to_nsis {
                            mark_legacy_mem(&mut s, Lang::Ko);
                            decision.reason = OnboardingReason::StoreToNsis;
                            save_onboarding_heal = !readonly;
                        } else if loaded.has_legacy_artifact {
                            mark_legacy_mem(&mut s, Lang::Ko);
                            decision.reason = OnboardingReason::LegacyArtifact;
                            save_onboarding_heal = !readonly;
                        } else if readonly {
                            mark_legacy_mem(&mut s, Lang::Ko);
                            decision.reason = OnboardingReason::ReadOnly;
                            decision.readonly_nudge = true;
                        } else {
                            // 진짜 최초 설치: 창이 화면에 그려지고 `seen` ACK를 받기 전까지는 절대 디스크에 쓰지 않는다.
                            let _ = s.set_for("onboarding.state", &serde_json::json!("pending"), platform, Lang::Ko);
                            let _ = s.set_for("onboarding.attempts", &serde_json::json!(0), platform, Lang::Ko);
                            let _ = s.set_for("onboarding.done", &Value::Bool(false), platform, Lang::Ko);
                            let _ = s.set_for("onboarding.step", &serde_json::json!(0), platform, Lang::Ko);
                            let _ = s.set_for("onboarding.resumeOnceStep", &serde_json::json!(-1), platform, Lang::Ko);
                            if ctx.autostart_launch {
                                decision.reason = OnboardingReason::AutostartLaunch;
                                decision.deferred_autostart = true;
                            } else if ctx.presentation_blocked {
                                decision.reason = OnboardingReason::PresentationBlocked;
                                decision.deferred_presentation = true;
                            } else {
                                decision.trigger = StartupWizardTrigger::FreshInstall;
                                decision.reason = OnboardingReason::Fresh;
                            }
                        }
                    }
                }
                s
            }
            Some(file) => {
                let init_lang = peek_lang(&file);
                match settings::migrate(&file) {
                    Ok(data) => {
                        let raw_state = settings::inspect_raw_onboarding_state(&data);
                        let (mut s, warnings) = Settings::from_data_for(&data, platform, init_lang);
                        settings_persisted = true;
                        migrated_share_compat = settings::migrate_share_compat_default_v2(&data, &mut s, platform, init_lang);
                        let _ = settings::init_window_key_notice(&data, &mut s, platform, readonly, init_lang);
                        let _ = settings::init_defaults_v2_notice(&data, &mut s, platform, readonly, init_lang);
                        if let Some(sc) = data.get("shortcuts").and_then(Value::as_object) {
                            migrated_pin_shortcut = ["pin", "pinToggle"].into_iter().any(|id| {
                                sc.get(id)
                                    .and_then(Value::as_str)
                                    .is_some_and(|old| !old.is_empty() && old != s.shortcut(id))
                            });
                        }
                        notices.extend(warnings.into_iter().map(StartupNotice::Text));
                        let resume_step = s
                            .get("onboarding.resumeOnceStep")
                            .and_then(Value::as_i64)
                            .filter(|&n| (0..=5).contains(&n));
                        let attempts = s
                            .get("onboarding.attempts")
                            .and_then(Value::as_u64)
                            .unwrap_or(0)
                            .min(u64::from(u8::MAX)) as u8;
                        decision.attempt = attempts;

                        if readonly {
                            if matches!(raw_state, RawOnboardingState::Missing | RawOnboardingState::Invalid) {
                                let _ = s.set_for("onboarding.state", &serde_json::json!("legacy"), platform, init_lang);
                            }
                            let _ = s.set_for("onboarding.done", &Value::Bool(true), platform, init_lang);
                            let _ = s.set_for("onboarding.resumeOnceStep", &serde_json::json!(-1), platform, init_lang);
                            // 잠김(I/O 오류)으로 백업 값에서 시작했으면 이유를 구분한다 — 이번 실행은 조용히(Silent) 둔다.
                            decision.reason = if loaded.outcome == LoadOutcome::IoError {
                                OnboardingReason::IoError
                            } else {
                                OnboardingReason::ReadOnly
                            };
                        } else if let Some(step) = resume_step.filter(|_| !ctx.policy_disabled) {
                            if attempts >= MAX_WIZARD_ATTEMPTS {
                                if raw_state == RawOnboardingState::Known("pending") {
                                    let _ = s.set_for("onboarding.state", &serde_json::json!("dismissed"), platform, init_lang);
                                }
                                let _ = s.set_for("onboarding.done", &Value::Bool(true), platform, init_lang);
                                let _ = s.set_for("onboarding.resumeOnceStep", &serde_json::json!(-1), platform, init_lang);
                                save_onboarding_heal = true;
                                decision.reason = OnboardingReason::AttemptsExhausted;
                                decision.exhausted_nudge = true;
                            } else if ctx.autostart_launch {
                                decision.reason = OnboardingReason::AutostartLaunch;
                                decision.deferred_autostart = true;
                            } else if ctx.presentation_blocked {
                                decision.reason = OnboardingReason::PresentationBlocked;
                                decision.deferred_presentation = true;
                            } else {
                                // `resumeOnceStep`은 창이 실제로 화면에 뜬 뒤 `seen` ACK 시점에만 `-1`로 소비한다.
                                decision.trigger = StartupWizardTrigger::ResumeOnce(step as u8);
                                decision.reason = OnboardingReason::ResumeOnce;
                            }
                        } else if raw_state == RawOnboardingState::Known("pending") {
                            if ctx.policy_disabled {
                                mark_legacy_mem(&mut s, init_lang);
                                save_onboarding_heal = true;
                                decision.reason = OnboardingReason::PolicyDisabled;
                            } else if attempts >= MAX_WIZARD_ATTEMPTS {
                                let _ = s.set_for("onboarding.state", &serde_json::json!("dismissed"), platform, init_lang);
                                let _ = s.set_for("onboarding.done", &Value::Bool(true), platform, init_lang);
                                let _ = s.set_for("onboarding.resumeOnceStep", &serde_json::json!(-1), platform, init_lang);
                                save_onboarding_heal = true;
                                decision.reason = OnboardingReason::AttemptsExhausted;
                                decision.exhausted_nudge = true;
                            } else if ctx.autostart_launch {
                                decision.reason = OnboardingReason::AutostartLaunch;
                                decision.deferred_autostart = true;
                            } else if ctx.presentation_blocked {
                                decision.reason = OnboardingReason::PresentationBlocked;
                                decision.deferred_presentation = true;
                            } else {
                                decision.trigger = StartupWizardTrigger::FreshInstall;
                                decision.reason = OnboardingReason::PendingRetry;
                            }
                        } else {
                            let prev_resume = s.get("onboarding.resumeOnceStep").and_then(Value::as_i64).unwrap_or(-1);
                            let prev_done = s.bool("onboarding.done");
                            let completed_empty = s.str("onboarding.completedAtVersion").is_empty();
                            match raw_state {
                                RawOnboardingState::Missing => {
                                    mark_legacy_mem(&mut s, init_lang);
                                    save_onboarding_heal = true;
                                    decision.reason = OnboardingReason::LegacyNoStateKey;
                                    decision.legacy_nudge = completed_empty
                                        && loaded.outcome == LoadOutcome::Loaded
                                        && !ctx.autostart_launch
                                        && !ctx.presentation_blocked
                                        && !ctx.policy_disabled;
                                }
                                RawOnboardingState::Unknown(_) => {
                                    // 미래 버전 상태값은 보존한 채, 미완료/재개 플래그만 조용히 정리한다.
                                    if !prev_done || prev_resume != -1 {
                                        let _ = s.set_for("onboarding.done", &Value::Bool(true), platform, init_lang);
                                        let _ = s.set_for("onboarding.resumeOnceStep", &serde_json::json!(-1), platform, init_lang);
                                        save_onboarding_heal = true;
                                    }
                                    decision.reason = OnboardingReason::UnknownStatePreserved;
                                }
                                RawOnboardingState::Invalid => {
                                    mark_legacy_mem(&mut s, init_lang);
                                    save_onboarding_heal = true;
                                    decision.reason = OnboardingReason::AlreadyFinished;
                                }
                                RawOnboardingState::Known(_) => {
                                    let policy_cleared_resume = resume_step.is_some() && ctx.policy_disabled;
                                    if policy_cleared_resume || !prev_done || prev_resume != -1 {
                                        let _ = s.set_for("onboarding.done", &Value::Bool(true), platform, init_lang);
                                        let _ = s.set_for("onboarding.resumeOnceStep", &serde_json::json!(-1), platform, init_lang);
                                        save_onboarding_heal = true;
                                    }
                                    decision.reason = if policy_cleared_resume {
                                        OnboardingReason::PolicyDisabled
                                    } else {
                                        OnboardingReason::AlreadyFinished
                                    };
                                }
                            }
                        }
                        s
                    }
                    Err(LoadError::NewerSchema(v)) => {
                        readonly = true;
                        notices.push(StartupNotice::NewerSchema(v));
                        let data = file.pointer("/sections/settings/data").cloned().unwrap_or(Value::Null);
                        let mut s = Settings::from_data_for(&data, platform, init_lang).0;
                        let _ = s.set_for("onboarding.done", &Value::Bool(true), platform, init_lang);
                        let _ = s.set_for("onboarding.resumeOnceStep", &serde_json::json!(-1), platform, init_lang);
                        decision.reason = OnboardingReason::NewerSchema;
                        s
                    }
                    Err(e) => {
                        notices.push(StartupNotice::LoadFailedReset(e));
                        let mut s = Settings::defaults(platform);
                        mark_legacy_mem(&mut s, init_lang);
                        save_onboarding_heal = !readonly;
                        decision.reason = OnboardingReason::CorruptReset;
                        s
                    }
                }
            }
        };
        let store_recovering = ports.store.recovering();
        // 읽기 I/O 오류로 읽기 전용이면 저장소 알림(`store.notice.readIoError`)이 따로 있다 — "권한 없음"으로 알리지 않는다.
        if ports.store.location().read_only
            && loaded.outcome != LoadOutcome::IoError
            && !store_recovering
            && !notices.iter().any(|n| matches!(n, StartupNotice::NewerSchema(_)))
        {
            notices.push(StartupNotice::ReadOnlyDir);
        }
        let window_persist = WindowPersist {
            persisted: if readonly { None } else { window_layout.settings.clone() },
            ..WindowPersist::default()
        };
        // 잠김(I/O 오류)으로 시작하면 지금 값은 백업·처음 값이라 디스크 값이 아니다 — 롤백 기준으로 쓰지 않는다.
        let durable = if loaded.outcome == LoadOutcome::IoError {
            Arc::new(Mutex::new(DurableSettings::default()))
        } else {
            Arc::new(Mutex::new(DurableSettings::initial(1, settings.clone())))
        };
        let recovery_base = store_recovering.then(|| RecoveryBase { ranges: ranges.clone() });
        let startup_wizard = decision.trigger;
        let mut svc = InkService {
            ports,
            platform,
            version: version.into(),
            settings,
            settings_revision: 1,
            setting_key_rev: BTreeMap::new(),
            durable,
            env: catalog().default_environment(),
            hotkeys_enabled: true,
            capturing_keys: false,
            registered: BTreeMap::new(),
            failures: BTreeMap::new(),
            offered: BTreeMap::new(),
            history: Vec::new(),
            dropped_history: BTreeSet::new(),
            readonly,
            store_recovering,
            notices,
            topmost: Default::default(),
            shutting_down: false,
            tick_wake: None,
            epoch: Instant::now(),
            mode: Mode::Idle,
            session_seq: 0,
            prepared: None,
            overlay_epoch: 0,
            snapshot: None,
            pending: None,
            ready_samples: VecDeque::new(),
            secure_notified: false,
            cap: crate::capture::CaptureState::with_ranges_for_platform(ranges, platform),
            draw: Default::default(),
            zoom: Default::default(),
            pkg: Default::default(),
            rec: Default::default(),
            permissions: None,
            microphone: None,
            env_refresher: Box::new(crate::ports::NoEnvRefresher),
            ax_chip_shown: false,
            window_layout,
            window_persist: Arc::new(Mutex::new(window_persist)),
            keyboard_env: KeyboardEnv::default(),
            keyboard_state: KeyboardState::default(),
            telemetry: std::sync::Arc::new(crate::ports::NoopTelemetry),
            startup_wizard,
            startup_decision: decision,
            settings_persisted,
            wizard_session_active: false,
            io_fallback_start: loaded.outcome == LoadOutcome::IoError,
            recovery_base,
            window_saved_in_session: false,
            session_touched: BTreeSet::new(),
            rows_built: std::sync::atomic::AtomicU64::new(0),
            rows_cache: Mutex::new(None),
            runtime_resync: false,
            kept_conflict_island: false,
            startup_nudge_emitted: false,
            last_saved_island_path: None,
            presentation_probe: Arc::new(NoopPresentationProbe),
            startup_autostart_launch: ctx.autostart_launch,
            startup_policy_disabled: ctx.policy_disabled,
            window_notice_jit_armed: false,
            defaults_notice_jit_armed: false,
        };
        // 시작 때는 마이크를 묻지 않는다(다른 프로세스를 거치는 호출). 어댑터의 탐지 일꾼이 곧 채운다.
        let startup_env = crate::ports::EnvSnapshot::collect(&*svc.ports.probe, crate::ports::EnvRefresh::Full);
        svc.apply_environment_quiet(startup_env);
        svc.prepare_overlays();
        if (migrated_pin_shortcut || migrated_share_compat || save_onboarding_heal) && !svc.readonly {
            if let Err(e) = svc.save() {
                log::warn!("migrated/heal save failed: {e:?}");
            }
        }
        svc
    }

    // ───────────── 읽기 ─────────────

    pub fn platform(&self) -> Platform {
        self.platform
    }

    pub fn last_saved_island_path(&self) -> Option<String> {
        self.last_saved_island_path.clone()
    }

    pub(crate) fn record_saved_island_path(&mut self, path: &str) {
        if !path.trim().is_empty() {
            self.last_saved_island_path = Some(path.to_string());
        }
    }

    pub fn set_telemetry(&mut self, sink: std::sync::Arc<dyn crate::ports::TelemetrySink>) {
        self.telemetry = sink;
    }

    pub fn set_presentation_probe(&mut self, probe: std::sync::Arc<dyn PresentationProbe>) {
        self.presentation_probe = probe;
    }

    pub(crate) fn track(&self, event: crate::ports::TelemetryEvent) {
        self.telemetry.record(event);
    }

    pub(crate) fn track_error(&self, area: &'static str, code: &'static str) {
        self.telemetry.record(
            crate::ports::TelemetryEvent::passive("app_error", None)
                .prop("area", area)
                .prop("code", code),
        );
    }

    pub fn settings(&self) -> &Settings {
        &self.settings
    }

    /// 마지막으로 기억한 설정 창(`ink-settings`) 배치.
    pub fn settings_window_layout(&self) -> Option<SettingsWindowLayout> {
        self.window_layout.settings.clone()
    }

    /// 설정 창 배치를 독립 섹션(`sections["window"]`)에 기록한다.
    /// undo·`InkState` 브로드캐스트·`settings` 리비전·단축키 재등록을 일으키지 않으며 `readonly`일 때는 디스크에 쓰지 않는다.
    /// 저장됨 기억(`persisted`)은 디스크 쓰기 성공(ack) 뒤에만 갱신한다 — 쓰기가 실패하면 같은 배치도 다음 호출에서 다시 쓴다.
    /// 저장 워커에서는 `Saved` = 쓰기 접수(실패해도 워커가 물러서며 다시 쓴다).
    pub fn save_settings_window_layout(&mut self, layout: SettingsWindowLayout) -> WindowLayoutSave {
        if self.readonly {
            if self.window_layout.settings.as_ref() == Some(&layout) {
                return WindowLayoutSave::Unchanged;
            }
            self.window_saved_in_session = true;
            self.window_layout.version = window_layout::WINDOW_LAYOUT_VERSION;
            self.window_layout.settings = Some(layout);
            return WindowLayoutSave::Readonly;
        }
        {
            let wp = self.window_persist.lock().unwrap_or_else(|e| e.into_inner());
            let latest = wp.inflight.as_ref().map(|(_, l)| l).or(wp.persisted.as_ref());
            if latest == Some(&layout) {
                return WindowLayoutSave::Unchanged;
            }
        }
        self.window_saved_in_session = true;
        self.window_layout.version = window_layout::WINDOW_LAYOUT_VERSION;
        self.window_layout.settings = Some(layout.clone());
        if !self.ensure_settings_persisted() {
            // 설정 구역을 못 썼으면 배치도 쓰지 않는다 — 다음 호출에서 다시 시도한다.
            return WindowLayoutSave::Failed;
        }
        match serde_json::to_value(&self.window_layout) {
            Ok(val) => {
                if self.ports.store.is_async_worker() {
                    let seq = {
                        let mut wp = self.window_persist.lock().unwrap_or_else(|e| e.into_inner());
                        wp.seq += 1;
                        wp.inflight = Some((wp.seq, layout.clone()));
                        wp.seq
                    };
                    let cell = Arc::clone(&self.window_persist);
                    let ack: StoreAck = Box::new(move |res| {
                        let mut wp = cell.lock().unwrap_or_else(|e| e.into_inner());
                        if res.is_ok() && seq >= wp.persisted_seq {
                            wp.persisted = Some(layout);
                            wp.persisted_seq = seq;
                        }
                        if wp.inflight.as_ref().is_some_and(|(s, _)| *s == seq) {
                            wp.inflight = None;
                        }
                    });
                    self.ports.store.save_section_async("window", val, Some(ack));
                    return WindowLayoutSave::Saved;
                }
                if let Err(e) = self.ports.store.save_section("window", &val) {
                    log::warn!("settings window layout save skipped: {}", e.message(self.lang()));
                    return WindowLayoutSave::Failed;
                }
                self.window_persist.lock().unwrap_or_else(|e| e.into_inner()).persisted = Some(layout);
                WindowLayoutSave::Saved
            }
            Err(e) => {
                log::warn!("settings window layout serialize failed: {e}");
                WindowLayoutSave::Failed
            }
        }
    }

    pub(crate) fn is_onboarding_save_deferred(&self) -> bool {
        self.settings.str("onboarding.state") == "pending" && !self.settings_persisted
    }

    /// `window`/`history` 섹션을 단독 저장해 다음 실행에서 `LoadError::NotSettings`가 나지 않도록 필요 시 `settings` 섹션을 먼저 기록한다.
    /// 설정 구역이 저장됐거나(저장 워커는 접수) 이미 있으면 `true`. 실패하거나 읽기 전용이면 `false` — 이때는
    /// 창 배치·범위 기록도 쓰지 않는다(설정 구역 없이 다른 구역만 있는 파일은 다음 실행에서 손상으로 보여 마법사가 안 뜬다).
    pub(crate) fn ensure_settings_persisted(&mut self) -> bool {
        if self.readonly {
            return false;
        }
        if self.settings_persisted {
            return true;
        }
        match self.save() {
            Ok(()) => self.settings_persisted,
            Err(e) => {
                log::warn!("ensure settings persisted failed: {e:?}");
                false
            }
        }
    }

    /// 설정 파일이 잠겨 백업·처음 값으로 시작해, 아직 그 값을 OS(자동 실행·통계·자동 업데이트)에 반영하지 않는 중인지.
    /// 저장소가 원본을 다시 읽으면 풀린다.
    /// 범위 기록을 자를 상한. 상한을 줄이는 저장이 아직 끝나지 않았으면(실패하면 되돌아간다) 마지막으로 디스크에
    /// 저장된 값과 지금 값 가운데 큰 쪽을 쓴다 — 실패로 되돌아간 뒤 이미 잘린 기록을 되살릴 수 없으므로.
    pub(crate) fn history_max_for_trim(&self) -> usize {
        let now = self.settings.get("capture.historyMax").and_then(Value::as_u64).unwrap_or(20);
        let durable = lock_durable(&self.durable)
            .snapshots
            .values()
            .next_back()
            .and_then(|s| s.get("capture.historyMax").and_then(Value::as_u64))
            .unwrap_or(now);
        now.max(durable) as usize
    }

    pub fn runtime_effects_held(&self) -> bool {
        self.io_fallback_start
    }

    /// 키 하나의 OS 반영을 보류 중인지 — 잠긴 채 시작했고 이번 실행에서 사용자가 그 키를 직접 바꾸지 않았을 때.
    pub fn runtime_key_held(&self, key: &str) -> bool {
        self.io_fallback_start && !self.setting_key_rev.contains_key(key)
    }

    /// OS 효과를 지금 설정에 다시 맞추라는 신호를 한 번 꺼낸다(저장소 회복 뒤).
    pub fn take_runtime_resync(&mut self) -> bool {
        std::mem::take(&mut self.runtime_resync)
    }

    pub fn wizard_open_request(&self, requested_step: u8) -> WizardOpenRequest {
        match self.should_route_second_instance_to_wizard() {
            Some(step) => WizardOpenRequest::Official(step),
            None => WizardOpenRequest::Replay(requested_step.min(5)),
        }
    }

    /// 렌더링 확인 전 창이 사라져도 다음 실행의 재시도 상태를 보존한다.
    pub fn end_wizard_session(&mut self) {
        self.wizard_session_active = false;
    }

    pub fn startup_wizard_decision(&self) -> StartupWizardDecision {
        self.startup_decision
    }

    pub fn startup_wizard_trigger(&self) -> StartupWizardTrigger {
        self.startup_wizard
    }

    /// 아직 시작 마법사를 마치지 않은 새 설치인지(발표 중이라 마법사가 미뤄진 경우 포함).
    /// MSIX판 바탕화면 바로가기를 첫 장에서 제안할지 정할 때 쓴다.
    pub fn is_onboarding_pending(&self) -> bool {
        self.settings.str("onboarding.state") == "pending" && !self.settings.bool("onboarding.done")
    }

    pub fn is_first_run(&self) -> bool {
        self.startup_wizard == StartupWizardTrigger::FreshInstall
            && self.settings.str("onboarding.state") == "pending"
            && !self.settings.bool("onboarding.done")
    }

    /// 두 번째 실행(또는 트레이/지연 전환) 시 설정 창 대신 시작 마법사로 보내야 하는지 검사한다.
    pub fn should_route_second_instance_to_wizard(&self) -> Option<u8> {
        if self.readonly {
            return None;
        }
        if let Some(step) = self
            .settings
            .get("onboarding.resumeOnceStep")
            .and_then(Value::as_i64)
            .filter(|&n| (0..=5).contains(&n))
        {
            return Some(step as u8);
        }
        if self.settings.str("onboarding.state") == "pending" {
            let attempts = self.settings.get("onboarding.attempts").and_then(Value::as_u64).unwrap_or(0) as u8;
            if attempts < MAX_WIZARD_ATTEMPTS {
                let step = self.settings.get("onboarding.step").and_then(Value::as_u64).unwrap_or(0).min(5) as u8;
                return Some(step);
            }
        }
        None
    }

    fn apply_seen_fields(&mut self, lang: Lang) -> bool {
        let mut changed = false;
        if self.settings.str("onboarding.state") == "pending" {
            let _ = self.settings.set_for("onboarding.state", &serde_json::json!("shown"), self.platform, lang);
            changed = true;
        }
        if !self.settings.bool("onboarding.done") {
            let _ = self.settings.set_for("onboarding.done", &Value::Bool(true), self.platform, lang);
            changed = true;
        }
        if self.settings.get("onboarding.resumeOnceStep").and_then(Value::as_i64).unwrap_or(-1) != -1 {
            let _ = self.settings.set_for("onboarding.resumeOnceStep", &serde_json::json!(-1), self.platform, lang);
            changed = true;
        }
        self.wizard_session_active = false;
        changed
    }

    /// 마법사 창 `build()` 직전에 호출해 시도 횟수(`onboarding.attempts`)를 기록한다.
    /// 시도 상한(`MAX_WIZARD_ATTEMPTS`)을 초과하면 더 이상 자동 오픈하지 않고 `dismissed` + 대체 안내로 전환한다.
    pub fn record_wizard_attempt(&mut self) -> WizardAttemptResult {
        if self.readonly {
            self.wizard_session_active = false;
            return WizardAttemptResult::Exhausted;
        }
        let lang = self.lang();
        let attempts = self
            .settings
            .get("onboarding.attempts")
            .and_then(Value::as_u64)
            .unwrap_or(0)
            .min(u64::from(u8::MAX)) as u8;
        if attempts >= MAX_WIZARD_ATTEMPTS {
            if self.settings.str("onboarding.state") == "pending" {
                let _ = self.settings.set_for("onboarding.state", &serde_json::json!("dismissed"), self.platform, lang);
            }
            let _ = self.settings.set_for("onboarding.done", &Value::Bool(true), self.platform, lang);
            let _ = self.settings.set_for("onboarding.resumeOnceStep", &serde_json::json!(-1), self.platform, lang);
            self.startup_decision.exhausted_nudge = true;
            self.wizard_session_active = false;
            let _ = self.save();
            self.emit_state();
            return WizardAttemptResult::Exhausted;
        }
        let next = attempts.saturating_add(1);
        let _ = self.settings.set_for("onboarding.attempts", &serde_json::json!(next), self.platform, lang);
        if self.settings.str("onboarding.state") == "legacy" && !self.settings_persisted {
            let _ = self.settings.set_for("onboarding.state", &serde_json::json!("pending"), self.platform, lang);
        }
        if !self.readonly {
            // 창을 만들다 앱이 죽어도 시도 횟수가 남아야 3회 상한이 작동한다 — 저장 워커는 접수만 하므로
            // 창을 만들기 전에 디스크 반영을 기다린다(시간 상한 안에 못 끝내면 기록만 남기고 그대로 연다).
            let res = self.save().map_err(|f| f.reason).and_then(|()| {
                let lang = self.lang();
                self.ports.store.flush().map_err(|e| e.message(lang))
            });
            if let Err(e) = res {
                log::warn!("wizard attempt save failed: {e}");
            }
        }
        self.wizard_session_active = false;
        self.emit_state();
        WizardAttemptResult::Proceed(next)
    }

    pub fn wizard_rendered(&mut self) {
        self.wizard_session_active = true;
    }

    /// Visual `seen` ACK 수신 시점에 호출: `pending -> shown`, `done=true`, `resumeOnceStep=-1` 확정.
    pub fn commit_wizard_seen(&mut self) -> bool {
        let lang = self.lang();
        let changed = self.apply_seen_fields(lang);
        if changed && !self.readonly {
            if let Err(e) = self.save() {
                log::warn!("wizard commit_seen save failed: {e:?}");
            }
        }
        if changed {
            self.emit_state();
        }
        changed
    }

    /// 하위 호환 별칭: `seen` ACK 커밋으로 위임한다.
    pub fn commit_wizard_opened(&mut self) {
        let _ = self.commit_wizard_seen();
    }

    /// 현재 마법사 카드 위치(0~5)를 저장한다(Undo 대상 아님, 사용자 상호작용이므로 `seen` 동시 확정).
    pub fn set_wizard_step(&mut self, step: u8) {
        let lang = self.lang();
        let clamped = i64::from(step.min(5));
        let _ = self.apply_seen_fields(lang);
        let _ = self.settings.set_for("onboarding.step", &serde_json::json!(clamped), self.platform, lang);
        if !self.readonly {
            if let Err(e) = self.save() {
                log::warn!("wizard set_step save failed: {e:?}");
            }
        }
        self.emit_state();
    }

    /// 마법사 최종 완료 기록(`completedAtVersion` 포함, Undo 대상 아님).
    pub fn complete_wizard(&mut self) {
        let lang = self.lang();
        let ver = self.version.clone();
        let _ = self.settings.set_for("onboarding.state", &serde_json::json!("completed"), self.platform, lang);
        let _ = self.settings.set_for("onboarding.done", &Value::Bool(true), self.platform, lang);
        let _ = self.settings.set_for("onboarding.step", &serde_json::json!(5), self.platform, lang);
        let _ = self.settings.set_for("onboarding.completedAtVersion", &Value::String(ver), self.platform, lang);
        let _ = self.settings.set_for("onboarding.resumeOnceStep", &serde_json::json!(-1), self.platform, lang);
        self.wizard_session_active = false;
        if !self.readonly {
            if let Err(e) = self.save() {
                log::warn!("wizard complete save failed: {e:?}");
            }
        }
        self.emit_state();
    }

    /// 사용자가 마법사를 닫거나(`X`/`나중에`) 상세 설정으로 이동할 때 호출한다.
    /// 이미 `completed`/`legacy`/미래 상태인 경우에는 상태를 덮어쓰지 않는다.
    pub fn dismiss_wizard(&mut self) -> bool {
        let lang = self.lang();
        let cur_state = self.settings.str("onboarding.state").to_string();
        let prev_done = self.settings.bool("onboarding.done");
        let prev_resume = self.settings.get("onboarding.resumeOnceStep").and_then(Value::as_i64).unwrap_or(-1);
        let mut changed = false;
        if matches!(cur_state.as_str(), "pending" | "shown") {
            let _ = self.settings.set_for("onboarding.state", &serde_json::json!("dismissed"), self.platform, lang);
            changed = true;
        }
        if !prev_done {
            let _ = self.settings.set_for("onboarding.done", &Value::Bool(true), self.platform, lang);
            changed = true;
        }
        if prev_resume != -1 {
            let _ = self.settings.set_for("onboarding.resumeOnceStep", &serde_json::json!(-1), self.platform, lang);
            changed = true;
        }
        self.wizard_session_active = false;
        if changed {
            if !self.readonly {
                if let Err(e) = self.save() {
                    log::warn!("wizard dismiss save failed: {e:?}");
                }
            }
            self.emit_state();
        }
        changed
    }

    /// macOS 권한 반영 재시작 직전에 다음 실행 딱 1회만 이어 열기 카드 번호를 기록한다.
    pub fn mark_wizard_resume_once(&mut self, step: u8) {
        let lang = self.lang();
        let clamped = i64::from(step.min(5));
        if self.settings.str("onboarding.state") == "pending" {
            let _ = self.settings.set_for("onboarding.state", &serde_json::json!("shown"), self.platform, lang);
        }
        let _ = self.settings.set_for("onboarding.attempts", &serde_json::json!(0), self.platform, lang);
        let _ = self.settings.set_for("onboarding.done", &Value::Bool(true), self.platform, lang);
        let _ = self.settings.set_for("onboarding.step", &serde_json::json!(clamped), self.platform, lang);
        let _ = self.settings.set_for("onboarding.resumeOnceStep", &serde_json::json!(clamped), self.platform, lang);
        self.wizard_session_active = false;
        if !self.readonly {
            if let Err(e) = self.save() {
                log::warn!("wizard mark_resume_once save failed: {e:?}");
            }
        }
    }

    /// 섬 창 준비 후 1회성 안내 섬(시도 상한·읽기 전용·1.8.x 미노출자·자동 실행 연기)을 띄운다.
    pub fn emit_startup_onboarding_nudge(&mut self, presentation_blocked: bool) -> bool {
        if self.startup_nudge_emitted {
            return false;
        }
        let btn = self.t("island.onboarding.openBtn");
        let ev = if self.startup_decision.exhausted_nudge {
            Some(
                IslandEvent::new(IslandKind::Info, self.t("island.onboarding.exhausted"))
                    .detail(self.t("island.onboarding.exhaustedDetail"))
                    .button(&btn, "wizard.open", None)
                    .duration_ms(12_000),
            )
        } else if self.startup_decision.readonly_nudge {
            Some(
                IslandEvent::new(IslandKind::Info, self.t("error.settings.readOnlyDir"))
                    .detail(self.t("island.onboarding.readonlyDetail"))
                    .button(&btn, "wizard.open", None)
                    .duration_ms(12_000),
            )
        } else if self.startup_decision.legacy_nudge {
            Some(
                IslandEvent::new(IslandKind::Info, self.t("island.onboarding.legacyNudge"))
                    .detail(self.t("island.onboarding.legacyNudgeDetail"))
                    .button(&btn, "wizard.open", None)
                    .duration_ms(12_000),
            )
        } else if self.startup_decision.deferred_autostart && !presentation_blocked {
            Some(
                IslandEvent::new(IslandKind::Info, self.t("island.onboarding.autostartDeferred"))
                    .detail(self.t("island.onboarding.autostartDeferredDetail"))
                    .button(&btn, "wizard.open", None)
                    .duration_ms(12_000),
            )
        } else {
            None
        };
        if let Some(ev) = ev {
            self.startup_nudge_emitted = true;
            self.island(ev);
            true
        } else {
            false
        }
    }

    pub fn state(&self) -> InkState {
        let shortcuts = self.rows();
        let bad: Vec<&ShortcutRow> = shortcuts.iter().filter(|r| r.status == RowStatus::Conflict && r.scope == "global").collect();
        let owners: BTreeSet<Option<&String>> = bad.iter().map(|r| r.owner.as_ref()).collect();
        let app = match owners.into_iter().collect::<Vec<_>>().as_slice() {
            [Some(o)] => Some((*o).clone()),
            _ => None,
        };
        let channel = self.pkg.channel;
        let mut location = self.ports.store.location();
        location.portable = ink_domain::package::resolve_storage_policy(channel, location.portable).use_portable_dir;
        InkState {
            platform: match self.platform {
                Platform::Win => "windows",
                Platform::Mac => "macos",
            },
            theme: self.settings.str("general.theme").to_string(),
            hotkeys_enabled: self.hotkeys_enabled,
            pinned_count: self.topmost.pinned.len() as u32,
            pins: self.cap.pins.len() as u32,
            hidden_pins: self.cap.pins.values().filter(|p| !p.visible).count() as u32,
            recent_captures: self.cap.recent.views(self.clock_ms()),
            recording: self.recording_view(),
            settings: self.settings.values.clone(),
            settings_revision: self.settings_revision,
            conflicts: ConflictSummary { count: bad.len(), app, combos: bad.iter().map(|r| r.combo.clone()).collect() },
            shortcuts,
            version: self.version.clone(),
            readonly: self.readonly,
            location,
            default_output_folder: self.ports.files.default_folder(),
            history_count: self.cap.ranges.entries.len(),
            channel,
            autostart_notice: self.pkg.autostart_notice.as_ref().and_then(|n| n.guidance(self.lang())),
            desktop_shortcut: self.pkg.desktop_shortcut,
            desktop_shortcut_offer: self.pkg.desktop_shortcut_offer,
            notices: self.notices.iter().map(|n| n.render(self.lang())).collect(),
            mode: self.mode,
            permissions: self.permissions,
            microphone: self.microphone,
            keyboard: self.keyboard_state.clone(),
            window_key_notice: self.window_key_notice_view(),
            defaults_notice: self.defaults_notice_view(),
        }
    }

    fn assigned_except(&self, id: &str) -> BTreeMap<String, String> {
        self.settings.shortcuts.iter().filter(|(k, _)| k.as_str() != id).map(|(k, v)| (k.clone(), v.clone())).collect()
    }

    fn slot(&self, id: &str) -> Option<&'static SlotDef> {
        catalog().slot(id).filter(|s| !(self.platform == Platform::Mac && s.windows_only))
    }

    fn analyze(&self, slot: &SlotDef, combo: &str) -> Analysis {
        catalog().analyze_for(slot, self.platform, combo, &self.assigned_except(&slot.id), &self.env, self.lang())
    }

    fn status_of(a: &Analysis) -> RowStatus {
        if a.empty {
            return RowStatus::Off;
        }
        match a.level {
            Level::Block => RowStatus::Conflict,
            Level::Warn => RowStatus::Warn,
            Level::Ok | Level::Repl => RowStatus::Ok,
        }
    }

    /// 단축키 표를 실제로 만든 횟수(캐시 확인용).
    #[doc(hidden)]
    pub fn shortcut_rows_built(&self) -> u64 {
        self.rows_built.load(std::sync::atomic::Ordering::Relaxed)
    }

    /// 단축키 표. 입력이 지난번과 같으면 다시 분석하지 않고 지난 표(`Arc<[ShortcutRow]>`)를 공유해 돌려준다.
    fn rows(&self) -> Arc<[ShortcutRow]> {
        let mut cache = self.rows_cache.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((input, rows)) = cache.as_ref() {
            if input.matches(self) {
                return Arc::clone(rows);
            }
        }
        let rows: Arc<[ShortcutRow]> = Arc::from(self.build_rows());
        *cache = Some((RowsInput::of(self), Arc::clone(&rows)));
        rows
    }

    fn build_rows(&self) -> Vec<ShortcutRow> {
        self.rows_built.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let lang = self.lang();
        catalog()
            .slots_for(self.platform)
            .map(|s| {
                let combo = self.settings.shortcut(&s.id).to_string();
                let mut a = self.analyze(s, &combo);
                if self.registered.contains_key(&s.id) {
                    a = a.confirmed_free();
                }
                let (status, reason, owner) = match self.failures.get(&s.id) {
                    Some(f) => (RowStatus::Conflict, Some(f.reason_for(lang, Some(&a))), f.owner.clone()),
                    None => {
                        let status = Self::status_of(&a);
                        let reason = if a.empty { Some(self.t("shortcut.emptyHint")) } else { a.reason_for(lang) };
                        (status, reason, a.top().and_then(|t| t.owner.clone()))
                    }
                };
                ShortcutRow {
                    id: s.id.clone(),
                    scope: s.scope.clone(),
                    group: s.group.clone(),
                    label: s.label.clone(),
                    combo,
                    status,
                    reason,
                    owner,
                    later: s.later,
                    windows_only: s.windows_only,
                }
            })
            .collect()
    }

    // ───────────── 이 PC 사정 ─────────────

    /// 실행 중인 대체 앱과 설정 파일의 키를 다시 읽고, 실패했던 줄을 다시 등록해 본다
    /// (Snipaste를 끄고 설정 창을 열면 F1이 저절로 살아난다).
    /// 맥 권한을 다시 확인한다(M10). 있으면 "전에 있었음"을 기록하고, 전에 있었는데 지금 없으면 풀림으로 표시.
    pub fn refresh_permissions(&mut self) -> Option<Permissions> {
        let pair = self.ports.probe.permissions()?;
        Some(self.apply_permissions(pair))
    }

    /// 탐지 일꾼을 끼운다(어댑터). 끼우기 전에는 부탁이 아무 일도 하지 않는다.
    pub fn set_env_refresher(&mut self, refresher: Box<dyn crate::ports::EnvRefresher>) {
        self.env_refresher = refresher;
    }

    /// 이 PC 사정을 잠금 밖에서 다시 모아 달라고 부탁한다. 결과는 나중에 [`Self::apply_environment`]로 들어온다.
    pub fn request_env_refresh(&self, scope: crate::ports::EnvRefresh) {
        self.env_refresher.request(scope);
    }

    fn apply_permissions(&mut self, (screen, accessibility): (bool, bool)) -> Permissions {
        let had_screen = self.settings.bool("mac.hadScreenPerm");
        let had_ax = self.settings.bool("mac.hadAxPerm");
        let defer_save = self.is_onboarding_save_deferred();
        for (key, now, had) in [("mac.hadScreenPerm", screen, had_screen), ("mac.hadAxPerm", accessibility, had_ax)] {
            if now && !had && self.settings.set(key, &Value::Bool(true)).is_ok() && !self.readonly && !defer_save {
                if let Err(e) = self.save() {
                    log::warn!("permission flag save failed: {e:?}");
                }
            }
        }
        let p = Permissions { screen, accessibility, screen_revoked: had_screen && !screen, accessibility_revoked: had_ax && !accessibility };
        self.permissions = Some(p);
        p
    }

    /// 녹화 마이크 권한을 지금 바로 읽는다(맥·Windows 공통). OS 권한 서비스를 거치므로 UI 스레드에서는
    /// 부르지 않는다 — 평소에는 탐지 일꾼이 읽은 값([`Self::apply_environment`])을 쓴다.
    pub fn refresh_microphone(&mut self) -> crate::state::MicStatus {
        let access = self.rec.recorder_mic_supported().then(|| self.rec.recorder_mic_access());
        self.apply_microphone(access).unwrap_or(crate::state::MicStatus::Unsupported)
    }

    /// 마이크 값을 반영한다. `None`은 "이번에는 못 읽음" — 앞 값을 그대로 둔다.
    pub(crate) fn apply_microphone(&mut self, access: Option<crate::ports::MicAccess>) -> Option<crate::state::MicStatus> {
        use crate::state::MicStatus;
        if !self.rec.recorder_mic_supported() {
            self.microphone = Some(MicStatus::Unsupported);
        } else if let Some(access) = access {
            self.rec.set_cached_mic_access(Some(access));
            self.microphone = Some(match access {
                crate::ports::MicAccess::Granted => MicStatus::Granted,
                crate::ports::MicAccess::NotDetermined => MicStatus::NotDetermined,
                crate::ports::MicAccess::Denied => MicStatus::Denied,
            });
        } else if self.microphone == Some(MicStatus::Unsupported) {
            // 녹화기를 끼우기 전에 남은 "지원 안 함"은 틀린 값이다. 다음 탐지까지 모름으로 둔다.
            self.microphone = None;
        }
        self.microphone
    }

    /// 잠금 밖에서 조회한 마이크 권한 상태를 서비스 상태에 반영한다.
    pub fn apply_microphone_status(&mut self, status: crate::state::MicStatus) {
        let access = match status {
            crate::state::MicStatus::Granted => Some(crate::ports::MicAccess::Granted),
            crate::state::MicStatus::NotDetermined => Some(crate::ports::MicAccess::NotDetermined),
            crate::state::MicStatus::Denied => Some(crate::ports::MicAccess::Denied),
            crate::state::MicStatus::Unsupported => None,
        };
        if access.is_some() {
            self.rec.set_cached_mic_access(access);
        }
        if self.microphone != Some(status) {
            self.microphone = Some(status);
            self.emit_state();
        }
    }

    /// 권한 점검의 마이크 [허용 요청]: 아직 묻지 않았으면 OS 허용 창을 띄우고 true. 이미 정해졌으면 false
    /// (그때는 어댑터가 시스템 설정의 마이크 칸을 연다 — 거기서만 켤 수 있다).
    pub fn request_microphone_if_undetermined(&mut self) -> bool {
        if self.refresh_microphone() == crate::state::MicStatus::NotDetermined {
            self.rec.request_recorder_mic_access();
            return true;
        }
        false
    }

    /// 권한을 다시 읽고 **바뀌었으면** 상태를 보낸다(R2-ONB-2). 켜지는 순간 카드에 체크가 뜨게 하는 감시용. 바뀌었으면 true.
    /// 화면 기록·손쉬운 사용은 맥만, 마이크는 두 OS 모두. 키보드·표준 기능 키 상태 변화도 함께 감지한다.
    /// 이 호출은 OS 권한 서비스를 직접 거친다(시험·동기 경로용). 앱은 탐지 일꾼이 같은 일을 잠금 밖에서 한다.
    pub fn poll_permissions(&mut self) -> bool {
        let snap = self.collect_env_now(crate::ports::EnvRefresh::Permissions);
        self.apply_environment(snap)
    }

    /// 지금 이 스레드에서 이 PC 사정을 모은다(마이크 포함). 시험과 동기 래퍼만 쓴다.
    fn collect_env_now(&mut self, scope: crate::ports::EnvRefresh) -> crate::ports::EnvSnapshot {
        let mut snap = crate::ports::EnvSnapshot::collect(&*self.ports.probe, scope);
        snap.mic = self.rec.recorder_mic_supported().then(|| self.rec.recorder_mic_access());
        snap
    }

    /// 탐지 일꾼이 잠금 밖에서 모은 이 PC 사정을 반영한다. 다른 프로세스를 부르지 않는다.
    /// 바뀐 게 있으면 상태를 보내고 true(권한이 켜지는 순간 카드에 체크가 뜨게).
    pub fn apply_environment(&mut self, snap: crate::ports::EnvSnapshot) -> bool {
        let changed = self.apply_environment_quiet(snap);
        if changed {
            self.emit_state();
        }
        changed
    }

    /// [`Self::apply_environment`]에서 상태 보내기만 뺀 것(시작 때·동기 래퍼).
    pub(crate) fn apply_environment_quiet(&mut self, snap: crate::ports::EnvSnapshot) -> bool {
        let failed_before: Vec<String> = self.failures.keys().cloned().collect();
        let before = (self.permissions, self.microphone, self.env.clone(), self.keyboard_state.clone());
        if let Some(pair) = snap.permissions {
            self.apply_permissions(pair);
        }
        self.apply_microphone(snap.mic);
        let apps_read = snap.apps.is_some();
        if let Some((running_list, live)) = snap.apps {
            self.apply_running_apps(&running_list, live);
        }
        // 기능 키 칸(env.fkey_status 등)은 앱 목록을 다시 만든 뒤에 채운다.
        self.sync_keyboard_from_env(snap.keyboard);
        if apps_read && self.hotkeys_enabled && !self.capturing_keys {
            let failed: Vec<String> = self.failures.keys().cloned().collect();
            for id in failed {
                let combo = self.settings.shortcut(&id).to_string();
                let _ = self.register_slot(&id, &combo);
            }
        }
        let failed_after: Vec<String> = self.failures.keys().cloned().collect();
        before != (self.permissions, self.microphone, self.env.clone(), self.keyboard_state.clone()) || failed_before != failed_after
    }

    fn sync_keyboard_from_env(&mut self, kenv: KeyboardEnv) -> bool {
        let verified_fp = self.settings.str("keyboard.fkeyVerified");
        let fkey_status = resolve_fkey_status(self.platform, &kenv, verified_fp);
        let verified = !verified_fp.is_empty() && !kenv.fingerprint.is_empty() && verified_fp == kenv.fingerprint;
        let next = KeyboardState {
            fkey_status,
            mac_fn_state: kenv.mac_fn_state,
            has_apple: kenv.has_apple,
            has_third_party: kenv.has_third_party,
            vendor_hint: kenv.vendor_hint,
            logi_options_running: kenv.logi_options_running,
            logi_options_installed: kenv.logi_options_installed,
            karabiner_running: kenv.karabiner_running,
            verified,
            fingerprint: kenv.fingerprint.clone(),
        };
        let changed = next != self.keyboard_state;
        self.env.fkey_status = next.fkey_status;
        self.env.keyboard_vendor = next.vendor_hint;
        self.keyboard_env = kenv;
        self.keyboard_state = next;
        changed
    }

    /// 연결된 키보드와 macOS 표준 기능 키 설정을 다시 읽어 `env`·`keyboard_state`에 반영한다.
    pub fn refresh_keyboard(&mut self) -> bool {
        let kenv = self.ports.probe.keyboard_env();
        self.sync_keyboard_from_env(kenv)
    }

    /// 1초 F1 실기 검증 통과: 현재 키보드 지문을 저장해 표준 F키 동작을 확정한다(Undo 대상 아님).
    pub fn mark_fkey_verified(&mut self) -> InkState {
        let mut kenv = self.ports.probe.keyboard_env();
        let fp = if kenv.fingerprint.is_empty() {
            let fallback = format!("{}|fn=u|dev=verified", self.platform.as_str());
            kenv.fingerprint = fallback.clone();
            fallback
        } else {
            kenv.fingerprint.clone()
        };
        if let Err(e) = self.settings.set_for("keyboard.fkeyVerified", &Value::String(fp), self.platform, self.lang()) {
            log::warn!("fkeyVerified set failed: {e:?}");
        } else {
            // 잠긴 동안 한 확인도 회복 때 남게 사용자 명령의 대상 키로 기록한다.
            self.session_touched.insert("keyboard.fkeyVerified".into());
            if !self.readonly {
                if let Err(e) = self.save() {
                    log::warn!("fkeyVerified save failed: {e:?}");
                }
            }
        }
        self.sync_keyboard_from_env(kenv);
        self.track(
            crate::ports::TelemetryEvent::activity("shortcut_changed", Some("system_ui"))
                .prop("kind", "fkey_verify"),
        );
        self.emit_and_return_state()
    }

    /// 저장된 기능 키 검증 지문을 지워 다시 미검증 상태로 돌린다(Undo 대상 아님).
    pub fn clear_fkey_verified(&mut self) -> InkState {
        if let Err(e) = self.settings.set_for("keyboard.fkeyVerified", &Value::String(String::new()), self.platform, self.lang()) {
            log::warn!("fkeyVerified clear failed: {e:?}");
        } else {
            self.session_touched.insert("keyboard.fkeyVerified".into());
            if !self.readonly {
                if let Err(e) = self.save() {
                    log::warn!("fkeyVerified clear save failed: {e:?}");
                }
            }
        }
        self.refresh_keyboard();
        self.emit_and_return_state()
    }

    /// 시작할 때 한 번: 업데이트·재서명 뒤 화면 기록 권한이 풀렸으면 바로 알린다(M10).
    pub fn startup_permission_check(&mut self) {
        if self.refresh_permissions().is_some_and(|p| p.screen_revoked) {
            let ev = IslandEvent::new(IslandKind::Problem, self.t("island.perm.screenRevoked"))
                .detail(self.t("island.perm.screenRevokedDetail"))
                .button(&self.t("island.perm.openScreenBtn"), ACTION_PERM_SCREEN, None)
                .duration_ms(PERMISSION_ISLAND_MS);
            self.island(ev);
        }
    }

    /// 화면 기록 권한 없음 섬(M10): 단추 하나로 요청 + 설정 칸 열기(맥만 생긴다 — Windows는 권한 개념 없음).
    pub(crate) fn no_screen_permission_island(&self) -> IslandEvent {
        IslandEvent::new(IslandKind::Problem, self.t("island.perm.screenNeeded"))
            .detail(self.t("island.perm.screenDetail"))
            .button(&self.t("island.perm.openScreenBtn"), ACTION_PERM_SCREEN, None)
            .duration_ms(PERMISSION_ISLAND_MS)
    }

    /// Windows 기존 `F2` 사용자가 새 기본 키(`Ctrl+F1`) 안내 대상(섬 또는 배너)인지 확인한다.
    pub(crate) fn window_key_notice_pending(&self) -> bool {
        self.platform == Platform::Win
            && !self.readonly
            && self.settings.str("keyboard.windowKeyNotice") == "pending"
            && self.settings.shortcut("window") == "F2"
    }

    /// 설정 창 상단 배너에 내려줄 안내 상태를 계산한다(답할 때까지 유지, 조건 불충족 시 `None`).
    pub(crate) fn window_key_notice_view(&self) -> Option<WindowKeyNoticeView> {
        if self.platform != Platform::Win || self.readonly {
            return None;
        }
        if !matches!(self.settings.str("keyboard.windowKeyNotice"), "pending" | "asked") {
            return None;
        }
        if self.settings.shortcut("window") != "F2" {
            return None;
        }
        let recommended = catalog().default_combo("window", Platform::Win);
        let conflict_blocked = self
            .slot("window")
            .is_some_and(|slot| self.analyze(slot, &recommended).level == Level::Block);
        Some(WindowKeyNoticeView {
            current_combo: "F2".into(),
            recommended_combo: recommended,
            conflict_blocked,
        })
    }

    /// `window` 슬롯이 `F2` 외의 값으로 확정된 직후 안내 마커를 `switched`로 종료한다.
    pub fn mark_window_key_notice_switched_if_needed(&mut self) {
        if self.readonly {
            return;
        }
        if matches!(self.settings.str("keyboard.windowKeyNotice"), "pending" | "asked")
            && self.settings.shortcut("window") != "F2"
        {
            self.enqueue_update_record_detached(crate::package::UpdateRecord::WindowKeyNotice("switched"));
        }
    }

    /// `pending` 상태가 실패 등으로 중복 섬을 띄우지 않게 `asked`로 올려 배너만 남긴다.
    pub fn mark_window_key_notice_asked_if_pending(&mut self) {
        if !self.readonly && self.settings.str("keyboard.windowKeyNotice") == "pending" {
            self.enqueue_update_record_detached(crate::package::UpdateRecord::WindowKeyNotice("asked"));
        }
    }

    /// Windows 기존 사용자에게 `F2 → Ctrl+F1` 1회 질문 섬을 띄우고 상태를 `asked`로 소비한다.
    pub fn emit_window_key_notice_island(&mut self, presentation_blocked: bool, from_startup: bool) -> bool {
        if !self.window_key_notice_pending() {
            return false;
        }
        if presentation_blocked || self.wizard_session_active || self.startup_policy_disabled || self.mode != Mode::Idle {
            return false;
        }
        if from_startup
            && (self.startup_autostart_launch || self.startup_wizard != StartupWizardTrigger::Silent || self.startup_nudge_emitted)
        {
            return false;
        }
        let rec = catalog().default_combo("window", Platform::Win);
        let conflict = self
            .slot("window")
            .is_some_and(|slot| self.analyze(slot, &rec).level == Level::Block);
        let mut ev = IslandEvent::new(IslandKind::Info, self.tf("island.windowKeyNotice.title", &[("new", &rec)]))
            .detail(self.t("island.windowKeyNotice.detail"))
            .duration_ms(WINDOW_KEY_NOTICE_ISLAND_MS);
        ev = if conflict {
            ev.button(&self.t("island.windowKeyNotice.settingsBtn"), ACTION_SETTINGS_OPEN_SHORTCUTS, None)
                .secondary(&self.t("island.windowKeyNotice.keepBtn"), ACTION_WINDOW_NOTICE_KEEP, None)
        } else {
            ev.button(
                &self.tf("island.windowKeyNotice.switchBtn", &[("new", &rec)]),
                ACTION_WINDOW_NOTICE_SWITCH,
                None,
            )
            .secondary(&self.t("island.windowKeyNotice.keepBtn"), ACTION_WINDOW_NOTICE_KEEP, None)
        };
        self.window_notice_jit_armed = false;
        self.enqueue_update_record_detached(crate::package::UpdateRecord::WindowKeyNotice("asked"));
        self.island(ev);
        self.emit_state();
        true
    }

    /// 첫 빠른 캡처(`window`) 완료 직후 대기 중이던 1회 안내 섬을 방해 없는 상태에서만 띄운다.
    pub(crate) fn maybe_emit_window_key_notice_jit(&mut self) {
        if self.mode != Mode::Idle || !self.window_key_notice_pending() {
            return;
        }
        let blocked = self.presentation_probe.probe() == PresentationState::Blocked;
        let _ = self.emit_window_key_notice_island(blocked, false);
    }

    /// [F2 그대로 쓰기] 비동기 저장 성공 뒤 안내 섬·상태 갱신을 마무리한다.
    pub fn notify_window_key_notice_kept(&mut self) {
        self.window_notice_jit_armed = false;
        self.island(IslandEvent::new(IslandKind::Result, self.t("island.windowKeyNotice.keptDone")));
        self.emit_state();
    }

    /// [F2 그대로 쓰기] 동기 저장(테스트/직접 호출용).
    pub fn keep_window_key_notice(&mut self) -> Result<(), String> {
        self.window_notice_jit_armed = false;
        self.save_update_record(crate::package::UpdateRecord::WindowKeyNotice("kept"))?;
        self.notify_window_key_notice_kept();
        Ok(())
    }

    /// [Ctrl+F1로 바꾸기] 실패 시 기존 `F2` 등록과 `asked` 배너 상태를 유지하고 실패 섬을 띄운다.
    pub fn notify_window_key_notice_switch_failed(&mut self, res: &SetShortcutResult) {
        self.mark_window_key_notice_asked_if_pending();
        let reason = res
            .reason
            .clone()
            .unwrap_or_else(|| self.t("error.hotkey.taken"));
        let mut ev = IslandEvent::new(IslandKind::Problem, reason)
            .button(&self.t("island.windowKeyNotice.settingsBtn"), ACTION_SETTINGS_OPEN_SHORTCUTS, None);
        if let Some(first) = res.suggestions.first() {
            let key_disp = spoken_for(first, self.platform, self.lang());
            ev = ev.detail(self.tf("island.windowKeyNotice.suggestDetail", &[("combo", &key_disp)]));
        }
        self.island(ev);
        self.emit_state();
    }

    /// [Ctrl+F1로 바꾸기] 동기 처리(테스트/직접 호출용).
    pub fn switch_window_key_notice(&mut self) -> SetShortcutResult {
        if self.settings.shortcut("window") != "F2" {
            self.mark_window_key_notice_switched_if_needed();
            self.emit_state();
            return SetShortcutResult {
                ok: true,
                status: RowStatus::Ok,
                reason: None,
                owner: None,
                suggestions: vec![],
            };
        }
        let rec = catalog().default_combo("window", Platform::Win);
        let res = self.set_shortcut("window", &rec);
        if !res.ok {
            self.notify_window_key_notice_switch_failed(&res);
        }
        res
    }

    // ───────────── 기본 단축키 2판(Ctrl+1~4 · Alt+1~4) 1회 질문 ─────────────
    //
    // 업데이트만으로는 키를 바꾸지 않는다. 기존 사용자 중 옛 기본값을 그대로 쓰는 칸이 있으면 한 번 묻고,
    // [새 키로 바꾸기]는 그 칸만 바꾼다(직접 바꾼 칸은 그대로). 어느 쪽을 고르든 마커가 남아 다시 묻지 않는다.

    /// 아직 옛 기본값을 쓰는 칸 — `(칸, 지금 키, 새 기본 키)`.
    fn defaults_notice_changes(&self) -> Vec<(&'static str, &'static str, String)> {
        if self.readonly {
            return Vec::new();
        }
        settings::defaults_v2_changes(&self.settings, self.platform)
    }

    /// 섬 문구용 키 표기(Windows `Ctrl+1`, 맥 `⌃1`).
    fn combo_text(&self, combo: &str) -> String {
        match self.platform {
            Platform::Win => combo.to_string(),
            Platform::Mac => spoken_for(combo, Platform::Mac, self.lang()),
        }
    }

    /// 아직 묻지 않은(섬을 띄울) 상태인지.
    pub(crate) fn defaults_notice_pending(&self) -> bool {
        !self.readonly
            && self.settings.str(settings::DEFAULTS_V2_NOTICE_KEY) == "pending"
            && !self.defaults_notice_changes().is_empty()
    }

    /// 설정 창 상단 배너에 내려줄 질문 상태(답할 때까지 유지, 바꿀 칸이 없으면 `None`).
    pub(crate) fn defaults_notice_view(&self) -> Option<DefaultsNoticeView> {
        if self.readonly || !matches!(self.settings.str(settings::DEFAULTS_V2_NOTICE_KEY), "pending" | "asked") {
            return None;
        }
        let changes: Vec<DefaultsNoticeChange> = self
            .defaults_notice_changes()
            .into_iter()
            .map(|(id, old, new)| DefaultsNoticeChange { id: id.into(), current_combo: old.into(), recommended_combo: new })
            .collect();
        (!changes.is_empty()).then_some(DefaultsNoticeView { changes })
    }

    /// 사용자가 해당 칸을 모두 직접 바꿔 물을 것이 없어지면 질문을 `switched`로 끝낸다.
    pub fn mark_defaults_notice_switched_if_needed(&mut self) {
        if self.readonly {
            return;
        }
        if matches!(self.settings.str(settings::DEFAULTS_V2_NOTICE_KEY), "pending" | "asked") && self.defaults_notice_changes().is_empty() {
            self.defaults_notice_jit_armed = false;
            self.enqueue_update_record_detached(crate::package::UpdateRecord::DefaultsNotice("switched"));
        }
    }

    /// 섬을 한 번 띄웠거나 바꾸기에 실패하면 `asked`로 올려 설정 창 배너만 남긴다.
    fn mark_defaults_notice_asked_if_pending(&mut self) {
        if !self.readonly && self.settings.str(settings::DEFAULTS_V2_NOTICE_KEY) == "pending" {
            self.enqueue_update_record_detached(crate::package::UpdateRecord::DefaultsNotice("asked"));
        }
    }

    /// 기존 사용자에게 새 기본 단축키로 바꿀지 1회 묻는 섬. 띄우면 상태를 `asked`로 소비한다.
    pub fn emit_defaults_notice_island(&mut self, presentation_blocked: bool, from_startup: bool) -> bool {
        if !self.defaults_notice_pending() {
            return false;
        }
        if presentation_blocked || self.wizard_session_active || self.startup_policy_disabled || self.mode != Mode::Idle {
            return false;
        }
        if from_startup
            && (self.startup_autostart_launch || self.startup_wizard != StartupWizardTrigger::Silent || self.startup_nudge_emitted)
        {
            return false;
        }
        let summary = self
            .defaults_notice_changes()
            .iter()
            .map(|(id, _, new)| format!("{} {}", self.t(&format!("shortcuts.slot.{id}")), self.combo_text(new)))
            .collect::<Vec<_>>()
            .join(" · ");
        let ev = IslandEvent::new(IslandKind::Info, self.t("island.defaultsNotice.title"))
            .detail(summary)
            .duration_ms(DEFAULTS_NOTICE_ISLAND_MS)
            .button(&self.t("island.defaultsNotice.switchBtn"), ACTION_DEFAULTS_NOTICE_SWITCH, None)
            .secondary(&self.t("island.defaultsNotice.keepBtn"), ACTION_DEFAULTS_NOTICE_KEEP, None);
        self.defaults_notice_jit_armed = false;
        self.enqueue_update_record_detached(crate::package::UpdateRecord::DefaultsNotice("asked"));
        self.island(ev);
        self.emit_state();
        true
    }

    /// 시작 섬을 못 띄운 사용자(자동 시작·발표 중 등)가 옛 키로 그 기능을 쓰고 평소 상태로 돌아오면 1회 묻는다.
    pub(crate) fn maybe_emit_defaults_notice_jit(&mut self) {
        if !self.defaults_notice_jit_armed || self.mode != Mode::Idle {
            return;
        }
        self.defaults_notice_jit_armed = false;
        if !self.defaults_notice_pending() {
            return;
        }
        let blocked = self.presentation_probe.probe() == PresentationState::Blocked;
        let _ = self.emit_defaults_notice_island(blocked, false);
    }

    /// 전역 단축키가 눌린 칸이 질문 대상(옛 기본값 그대로)이면 기능이 끝난 뒤 물을 수 있게 표시해 둔다.
    pub(crate) fn arm_defaults_notice_jit(&mut self, slot: &str) {
        if self.defaults_notice_pending() && self.defaults_notice_changes().iter().any(|(id, _, _)| *id == slot) {
            self.defaults_notice_jit_armed = true;
        }
    }

    /// [지금 키 그대로] 저장 성공 뒤 마무리.
    pub fn notify_defaults_notice_kept(&mut self) {
        self.defaults_notice_jit_armed = false;
        self.island(
            IslandEvent::new(IslandKind::Result, self.t("island.defaultsNotice.keptDone")).detail(self.t("island.defaultsNotice.keptDetail")),
        );
        self.emit_state();
    }

    /// [지금 키 그대로] 동기 저장(시험·직접 호출용).
    pub fn keep_defaults_notice(&mut self) -> Result<(), String> {
        self.defaults_notice_jit_armed = false;
        self.save_update_record(crate::package::UpdateRecord::DefaultsNotice("kept"))?;
        self.notify_defaults_notice_kept();
        Ok(())
    }

    /// [새 키로 바꾸기] 1단계(잠금 안): 옛 기본값을 쓰는 칸만 새 기본 키로 한꺼번에 바꾸고 저장을 예약한다.
    /// 다른 키와 겹치거나 등록에 실패한 칸은 이전 키를 지킨다. 한 칸도 못 바꾸면 질문을 배너로 남긴다.
    pub fn begin_defaults_notice_switch_with_ack(&mut self, ack: StoreAck) -> ResetShortcutGroupStep {
        let changes = self.defaults_notice_changes();
        if changes.is_empty() {
            self.mark_defaults_notice_switched_if_needed();
            return ResetShortcutGroupStep::Done(Box::new(self.emit_and_return_state()));
        }
        let targets: Vec<(&'static SlotDef, String)> =
            changes.iter().filter_map(|(id, _, new)| self.slot(id).map(|slot| (slot, new.clone()))).collect();
        let (done, failed) = self.stage_shortcut_batch(&targets);
        self.defaults_notice_jit_armed = false;
        if done.is_empty() {
            self.mark_defaults_notice_asked_if_pending();
            self.island(
                IslandEvent::new(IslandKind::Problem, self.tp("island.defaultsNotice.failed", failed.max(1) as u64))
                    .detail(self.t("island.defaultsNotice.failedDetail"))
                    .button(&self.t("island.defaultsNotice.settingsBtn"), ACTION_SETTINGS_OPEN_SHORTCUTS, None),
            );
            return ResetShortcutGroupStep::Done(Box::new(self.emit_and_return_state()));
        }
        self.settings_revision += 1;
        let rev = self.settings_revision;
        let keys = batch_shortcut_keys(&done);
        self.mark_changed_keys(&keys, rev);
        self.push_history(rev, Undo::Batch(done.clone()));
        let pending = PendingResetShortcutGroup { done, failed, rev, purpose: ShortcutBatchPurpose::DefaultsNotice };
        if self.readonly {
            return ResetShortcutGroupStep::Done(Box::new(self.finish_reset_shortcut_group(pending, Ok(()))));
        }
        self.enqueue_settings_save(Some(ack));
        ResetShortcutGroupStep::Pending(pending)
    }

    /// [새 키로 바꾸기] 동기 처리(시험·직접 호출용) — 바로 저장하고 실패하면 되돌린다.
    pub fn switch_defaults_notice(&mut self) -> InkState {
        let changes = self.defaults_notice_changes();
        if changes.is_empty() {
            self.mark_defaults_notice_switched_if_needed();
            return self.emit_and_return_state();
        }
        let targets: Vec<(&'static SlotDef, String)> =
            changes.iter().filter_map(|(id, _, new)| self.slot(id).map(|slot| (slot, new.clone()))).collect();
        let (done, failed) = self.stage_shortcut_batch(&targets);
        self.defaults_notice_jit_armed = false;
        if done.is_empty() {
            self.mark_defaults_notice_asked_if_pending();
            self.island(
                IslandEvent::new(IslandKind::Problem, self.tp("island.defaultsNotice.failed", failed.max(1) as u64))
                    .detail(self.t("island.defaultsNotice.failedDetail"))
                    .button(&self.t("island.defaultsNotice.settingsBtn"), ACTION_SETTINGS_OPEN_SHORTCUTS, None),
            );
            return self.emit_and_return_state();
        }
        if self.save().is_err() {
            self.revert(Undo::Batch(done));
            self.island(IslandEvent::new(IslandKind::Problem, self.t("island.capture.saveError")));
            return self.emit_and_return_state();
        }
        let rev = self.settings_revision;
        let keys = batch_shortcut_keys(&done);
        self.mark_changed_keys(&keys, rev);
        self.push_history(rev, Undo::Batch(done));
        self.finish_defaults_notice_switched(failed);
        self.emit_and_return_state()
    }

    /// [새 키로 바꾸기] 저장 성공 뒤: 질문을 `switched`로 끝내고(되돌리기 뒤에도 다시 묻지 않음) 결과 섬을 띄운다.
    fn finish_defaults_notice_switched(&mut self, failed: usize) {
        if !self.readonly && matches!(self.settings.str(settings::DEFAULTS_V2_NOTICE_KEY), "pending" | "asked") {
            self.enqueue_update_record_detached(crate::package::UpdateRecord::DefaultsNotice("switched"));
        }
        let lang = self.lang();
        self.refresh_cancel_esc_and_island();
        self.mark_window_key_notice_switched_if_needed();
        let ev = if failed == 0 {
            IslandEvent::new(IslandKind::Result, self.t("island.defaultsNotice.switchedDone"))
        } else {
            IslandEvent::new(IslandKind::Result, self.tp("island.defaultsNotice.switchedPartial", failed as u64))
                .detail(self.t("island.defaultsNotice.failedDetail"))
        };
        self.island(ev.undo_button_for(lang));
        self.track(
            crate::ports::TelemetryEvent::activity("shortcut_changed", Some("system_ui"))
                .prop("kind", "defaults_v2"),
        );
    }

    /// 지금 이 스레드에서 이 PC 사정을 다시 읽어 반영한다(상태는 보내지 않음). OS 권한 서비스를 거치므로
    /// 앱은 [`Self::request_env_refresh`]를 쓰고, 이 함수는 시험·동기 경로만 쓴다.
    pub fn refresh_environment(&mut self) {
        let snap = self.collect_env_now(crate::ports::EnvRefresh::Full);
        self.apply_environment_quiet(snap);
    }

    /// 실행 중인 대체 앱과 설정 파일의 키로 `env`를 새로 만든다.
    fn apply_running_apps(&mut self, running_list: &[String], live: Option<Vec<ink_domain::shortcuts::LiveBinding>>) {
        let running: BTreeSet<String> = running_list.iter().map(|s| s.to_lowercase()).collect();
        let mut env = catalog().default_environment();
        for v in env.keep.values_mut() {
            *v = false;
        }
        for (exe, key) in KNOWN_APPS {
            if running.contains(exe) {
                env.keep.insert(key.to_string(), true);
            }
        }
        match live {
            // 설정 파일에서 정확한 키를 읽었으면 카탈로그 추정(PowerToys 기본 키)은 버린다
            Some(live) => {
                env.keep.insert("powertoys".into(), false);
                env.keep.insert("powertoysAot".into(), false);
                env.live = live;
            }
            None => {
                let pt = running.contains("powertoys.exe");
                env.keep.insert("powertoys".into(), pt);
                env.keep.insert("powertoysAot".into(), pt);
            }
        }
        self.env = env;
    }

    pub fn environment(&self) -> &Environment {
        &self.env
    }

    // ───────────── 단축키 등록 ─────────────

    /// 시작할 때 전역 칸 전부 등록. 실패한 줄은 이유와 함께 남고 앱은 계속 돈다(05 §2 C).
    pub fn start(&mut self) -> usize {
        let ids: Vec<String> = catalog().slots_for(self.platform).filter(|s| s.is_global()).map(|s| s.id.clone()).collect();
        for id in ids {
            if !self.hotkeys_enabled && id != PAUSE_SLOT {
                continue;
            }
            let combo = self.settings.shortcut(&id).to_string();
            let _ = self.register_slot(&id, &combo);
        }
        if self.platform == Platform::Win {
            log::info!("전역 단축키 등록 {}개, 실패 {}개", self.registered.len(), self.failures.len());
        }
        self.failures.len()
    }

    pub fn set_native_first_move(&mut self, enabled: bool) {
        self.cap.native_first_move = enabled;
    }

    /// 칸 하나를 지금 값으로 등록(이미 등록돼 있으면 해제 후). 설정은 건드리지 않는다.
    fn register_slot(&mut self, id: &str, combo: &str) -> Result<(), Failure> {
        if let Some(old) = self.registered.remove(id) {
            self.ports.hotkeys.unregister(&old);
        }
        self.failures.remove(id);
        if combo.is_empty() {
            return Ok(());
        }
        let Some(slot) = self.slot(id) else { return Ok(()) };
        if !slot.is_global() || (!self.hotkeys_enabled && id != PAUSE_SLOT) {
            return Ok(());
        }
        let r = self.try_register(slot, combo);
        match &r {
            Ok(accel) if self.capturing_keys => self.ports.hotkeys.unregister(accel),
            Ok(accel) => {
                self.registered.insert(id.to_string(), accel.clone());
            }
            Err(f) => {
                self.failures.insert(id.to_string(), f.clone());
            }
        }
        r.map(|_| ())
    }

    /// 이미 저장했던 값은 다른 앱이 키를 먼저 잡았어도 복원한다. 등록 결과는 해당 줄에 남긴다.
    fn restore_shortcut(&mut self, id: &str, prev: &str) {
        // 되돌릴 키를 그사이 다른 칸이 쓰면 두 칸이 같은 키를 갖게 된다 — 되돌리지 않고 지금 값을 둔다.
        if !prev.is_empty() && self.settings.shortcuts.iter().any(|(other, c)| other != id && c == prev) {
            log::warn!("shortcut restore skipped: previous key is used by another slot");
            return;
        }
        self.settings.shortcuts.insert(id.to_string(), prev.to_string());
        self.offered.remove(id);
        let _ = self.register_slot(id, prev);
    }

    /// 판정 → 가속기 → 운영체제 등록. 성공하면 가속기.
    fn try_register(&mut self, slot: &SlotDef, combo: &str) -> Result<String, Failure> {
        let lang = self.lang();
        let a = self.analyze(slot, combo);
        if a.hard_block().is_some() {
            return Err(failure_of(&a, lang));
        }
        let accel = to_accelerator(combo, self.platform).ok_or_else(|| Failure {
            kind: FailureKind::Unsupported,
            reason: self.t("error.hotkey.unsupported"),
            owner: None,
        })?;
        match self.ports.hotkeys.register(&slot.id, &accel) {
            Ok(()) => Ok(accel),
            Err(HotkeyError::Taken) => {
                // 실제 실행 중인 후보가 하나일 때만 앱 이름을 표시한다.
                let mut candidates = a.items.iter().filter(|i| i.verifiable && i.level == Level::Block).filter_map(|i| i.owner.as_ref());
                let owner = candidates.next().filter(|first| candidates.all(|other| other == *first)).cloned();
                let reason = owner
                    .as_ref()
                    .map(|o| self.tf("shortcut.reason.owner", &[("owner", o)]))
                    .unwrap_or_else(|| self.t("error.hotkey.taken"));
                Err(Failure { kind: FailureKind::Taken, reason, owner })
            }
            Err(e) => Err(Failure { kind: FailureKind::Message(e.message(lang)), reason: e.message(lang), owner: None }),
        }
    }

    /// 추천 3개 — 판정 통과 + (전역이면) 지금 실제로 등록 가능 + 다른 실패 줄의 첫 추천과 다르게.
    fn suggest(&mut self, slot: &SlotDef) -> Vec<String> {
        let avoid: BTreeSet<String> = self.offered.iter().filter(|(k, _)| k.as_str() != slot.id).map(|(_, v)| v.clone()).collect();
        let candidates = catalog().suggestions(slot, self.platform, &self.assigned_except(&slot.id), &self.env, &avoid, 8);
        let mut out = Vec::new();
        for c in candidates {
            if slot.is_global() && self.hotkeys_enabled {
                let Some(accel) = to_accelerator(&c.combo, self.platform) else { continue };
                if self.ports.hotkeys.register(PROBE_SLOT, &accel).is_err() {
                    continue;
                }
                self.ports.hotkeys.unregister(&accel);
            }
            out.push(c.combo);
            if out.len() == 3 {
                break;
            }
        }
        if let Some(first) = out.first() {
            self.offered.insert(slot.id.clone(), first.clone());
        }
        out
    }

    /// 새 키 등록 → 옛 키 해제 → 설정 반영. 실패하면 OS 등록 상태를 포함한 모든 변경을 되돌린다.
    fn apply_shortcut(&mut self, slot: &SlotDef, combo: &str) -> Result<RowStatus, Failure> {
        let lang = self.lang();
        if !self.settings.shortcuts.contains_key(&slot.id) {
            return Err(Failure {
                kind: FailureKind::Message(self.t("error.hotkey.unknownSlot")),
                reason: self.t("error.hotkey.unknownSlot"),
                owner: None,
            });
        }
        let canonical = canonicalize(combo, self.platform).ok_or_else(|| Failure {
            kind: FailureKind::Message(self.t("error.hotkey.badCombo")),
            reason: self.t("error.hotkey.badCombo"),
            owner: None,
        })?;
        let prev_combo = self.settings.shortcut(&slot.id).to_string();
        let a = self.analyze(slot, &canonical);
        if a.hard_block().is_some() {
            return Err(failure_of(&a, lang));
        }
        let live = slot.is_global() && (self.hotkeys_enabled || slot.id == PAUSE_SLOT);
        let mut status = Self::status_of(&a);
        if live && !canonical.is_empty() && self.capturing_keys {
            // 녹화 중: 다른 앱이 쓰는지 운영체제에 한 번 물어보고(등록 → 바로 해제) 진짜 등록은 녹화가 끝날 때
            let accel = self.try_register(slot, &canonical)?;
            self.ports.hotkeys.unregister(&accel);
            self.registered.remove(&slot.id);
            status = Self::status_of(&a.confirmed_free());
        } else if live && !canonical.is_empty() {
            let accel = self.try_register(slot, &canonical)?;
            if let Some(old) = self.registered.insert(slot.id.clone(), accel.clone()) {
                if old != accel {
                    self.ports.hotkeys.unregister(&old);
                }
            }
            status = Self::status_of(&a.confirmed_free());
        } else if let Some(old) = self.registered.remove(&slot.id) {
            self.ports.hotkeys.unregister(&old);
        }
        if let Err(e) = self.settings.set_shortcut(&slot.id, &canonical, self.platform) {
            self.restore_shortcut(&slot.id, &prev_combo);
            return Err(Failure {
                kind: FailureKind::Message(e.message(lang)),
                reason: e.message(lang),
                owner: None,
            });
        }
        self.failures.remove(&slot.id);
        self.offered.remove(&slot.id);
        Ok(status)
    }

    fn fail_result(&mut self, slot: Option<&SlotDef>, f: Failure) -> SetShortcutResult {
        let suggestions = slot.map(|s| self.suggest(s)).unwrap_or_default();
        SetShortcutResult { ok: false, status: RowStatus::Conflict, reason: Some(f.reason), owner: f.owner, suggestions }
    }

    /// 1단계(잠금 안): 단축키 설정 변경을 메모리·OS에 반영하고 저장 워커 완료 콜백을 예약한다.
    pub fn begin_set_shortcut_with_ack(&mut self, id: &str, combo: &str, ack: StoreAck) -> SetShortcutStep {
        let lang = self.lang();
        let Some(slot) = self.slot(id) else {
            return SetShortcutStep::Done(self.fail_result(
                None,
                Failure {
                    kind: FailureKind::Message(self.t("error.hotkey.unknownSlot")),
                    reason: self.t("error.hotkey.unknownSlot"),
                    owner: None,
                },
            ));
        };
        let Some(combo) = canonicalize(combo, self.platform) else {
            return SetShortcutStep::Done(self.fail_result(
                Some(slot),
                Failure {
                    kind: FailureKind::Message(self.t("error.hotkey.badCombo")),
                    reason: self.t("error.hotkey.badCombo"),
                    owner: None,
                },
            ));
        };
        let prev = self.settings.shortcut(id).to_string();
        if combo == prev && !self.failures.contains_key(id) {
            let a = self.analyze(slot, &combo);
            let a = if self.registered.contains_key(id) { a.confirmed_free() } else { a };
            let status = Self::status_of(&a);
            let reason = if status == RowStatus::Warn { a.reason_for(lang) } else { None };
            return SetShortcutStep::Done(SetShortcutResult {
                ok: true,
                status,
                reason,
                owner: None,
                suggestions: vec![],
            });
        }
        // 시작 마법사 창이 떠 있는 동안 단축키를 바꾸면(추천 묶음 포함) 마법사를 본 것으로 확정한다.
        if self.wizard_session_active {
            let _ = self.apply_seen_fields(lang);
        }
        match self.apply_shortcut(slot, &combo) {
            Ok(status) => {
                self.settings_revision += 1;
                let rev = self.settings_revision;
                self.setting_key_rev.insert(shortcut_key(id), rev);
                // 되돌리기 기록은 저장을 기다리기 전에 넣는다 — 대기 중 Ctrl+Z도 방금 변경을 되돌린다.
                self.push_history(rev, Undo::Shortcut { id: id.to_string(), prev: prev.clone() });
                let pending = PendingSetShortcut {
                    id: id.to_string(),
                    prev,
                    combo,
                    status,
                    rev,
                };
                if self.readonly {
                    return SetShortcutStep::Done(self.finish_set_shortcut(pending, Ok(())));
                }
                self.enqueue_settings_save(Some(ack));
                SetShortcutStep::Pending(pending)
            }
            Err(f) => {
                let r = self.fail_result(Some(slot), f);
                self.emit_state();
                SetShortcutStep::Done(r)
            }
        }
    }

    /// 2단계(잠금 안): 단축키 저장 완료·실패 롤백을 반영한다.
    pub fn finish_set_shortcut(&mut self, pending: PendingSetShortcut, write_res: Result<(), StoreError>) -> SetShortcutResult {
        let _inflight = self.inflight_guard(&[pending.rev]);
        let lang = self.lang();
        if let Err(err) = write_res {
            // 그 사이 같은 칸을 다시 바꿨으면(개정이 다르면) 되돌리지 않는다. 되돌릴 값은 마지막으로 디스크에 성공한 키.
            self.drop_history(pending.rev);
            let prev = Value::String(pending.prev.clone());
            let key = shortcut_key(&pending.id);
            if !self.restore_failed_keys(std::slice::from_ref(&key), pending.rev, &|_| Some(prev.clone())).is_empty() {
                self.refresh_cancel_esc_and_island();
            }
            self.resave_settings();
            self.save_error_island();
            self.emit_state();
            let reason = err.message(lang);
            return self.fail_result(
                None,
                Failure {
                    kind: FailureKind::Message(reason.clone()),
                    reason,
                    owner: None,
                },
            );
        }
        self.refresh_cancel_esc_and_island();
        self.mark_window_key_notice_switched_if_needed();
        self.mark_defaults_notice_switched_if_needed();
        let ev = if pending.combo.is_empty() {
            IslandEvent::new(IslandKind::Result, self.t("island.settings.shortcutCleared"))
                .detail(self.t("shortcut.emptyHint"))
                .undo_button_for(lang)
        } else {
            let key_name = spoken_for(&pending.combo, self.platform, lang);
            IslandEvent::new(
                IslandKind::Result,
                self.tf("island.settings.shortcutChanged", &[("combo", &key_name)]),
            )
            .undo_button_for(lang)
        };
        self.island(ev);
        self.track(
            crate::ports::TelemetryEvent::activity("shortcut_changed", Some("system_ui"))
                .prop("kind", "single"),
        );
        self.emit_state();
        let reason = if pending.status == RowStatus::Warn {
            self.slot(&pending.id)
                .and_then(|slot| self.analyze(slot, &pending.combo).reason_for(lang))
        } else {
            None
        };
        SetShortcutResult {
            ok: true,
            status: pending.status,
            reason,
            owner: None,
            suggestions: vec![],
        }
    }

    /// 키를 누르는 순간(S02). 빈 값 = 비우기.
    pub fn set_shortcut(&mut self, id: &str, combo: &str) -> SetShortcutResult {
        let lang = self.lang();
        let Some(slot) = self.slot(id) else {
            return self.fail_result(None, Failure { kind: FailureKind::Message(self.t("error.hotkey.unknownSlot")), reason: self.t("error.hotkey.unknownSlot"), owner: None });
        };
        let Some(combo) = canonicalize(combo, self.platform) else {
            return self.fail_result(Some(slot), Failure { kind: FailureKind::Message(self.t("error.hotkey.badCombo")), reason: self.t("error.hotkey.badCombo"), owner: None });
        };
        let prev = self.settings.shortcut(id).to_string();
        if combo == prev && !self.failures.contains_key(id) {
            let a = self.analyze(slot, &combo);
            let a = if self.registered.contains_key(id) { a.confirmed_free() } else { a };
            let status = Self::status_of(&a);
            let reason = if status == RowStatus::Warn { a.reason_for(lang) } else { None };
            return SetShortcutResult { ok: true, status, reason, owner: None, suggestions: vec![] };
        }
        let seen_before = if self.wizard_session_active {
            self.apply_seen_fields(lang)
        } else {
            false
        };
        let _ = seen_before;
        match self.apply_shortcut(slot, &combo) {
            Ok(status) => {
                if let Err(f) = self.save() {
                    self.restore_shortcut(id, &prev);
                    self.island(IslandEvent::new(IslandKind::Problem, self.t("island.capture.saveError")));
                    return self.fail_result(None, f);
                }
                let rev = self.settings_revision;
                self.setting_key_rev.insert(shortcut_key(id), rev);
                self.push_history(rev, Undo::Shortcut { id: id.to_string(), prev });
                self.refresh_cancel_esc_and_island();
                self.mark_window_key_notice_switched_if_needed();
                self.mark_defaults_notice_switched_if_needed();
                let ev = if combo.is_empty() {
                    IslandEvent::new(IslandKind::Result, self.t("island.settings.shortcutCleared")).detail(self.t("shortcut.emptyHint")).undo_button_for(lang)
                } else {
                    let key_name = spoken_for(&combo, self.platform, lang);
                    IslandEvent::new(IslandKind::Result, self.tf("island.settings.shortcutChanged", &[("combo", &key_name)])).undo_button_for(lang)
                };
                self.island(ev);
                self.track(
                    crate::ports::TelemetryEvent::activity("shortcut_changed", Some("system_ui"))
                        .prop("kind", "single"),
                );
                self.emit_state();
                let reason = if status == RowStatus::Warn { self.analyze(slot, &combo).reason_for(lang) } else { None };
                SetShortcutResult { ok: true, status, reason, owner: None, suggestions: vec![] }
            }
            Err(f) => {
                let r = self.fail_result(Some(slot), f);
                self.emit_state();
                r
            }
        }
    }

    /// 누르기 전 미리 보기(입력 중 표시·실패 줄의 추천 다시 받기). 등록은 하지 않는다.
    pub fn preview_shortcut(&mut self, id: &str, combo: &str) -> PreviewResult {
        let lang = self.lang();
        let Some(slot) = self.slot(id) else {
            return PreviewResult { status: RowStatus::Conflict, reason: Some(self.t("error.hotkey.unknownSlot")), owner: None, suggestions: vec![] };
        };
        let Some(combo) = canonicalize(combo, self.platform) else {
            return PreviewResult { status: RowStatus::Conflict, reason: Some(self.t("error.hotkey.badCombo")), owner: None, suggestions: vec![] };
        };
        let a = self.analyze(slot, &combo);
        let status = Self::status_of(&a);
        let suggestions = if status == RowStatus::Conflict || self.failures.contains_key(id) {
            let avoid: BTreeSet<String> = self.offered.iter().filter(|(k, _)| k.as_str() != id).map(|(_, v)| v.clone()).collect();
            catalog().suggestions(slot, self.platform, &self.assigned_except(id), &self.env, &avoid, 3)
        } else {
            vec![]
        };
        PreviewResult { status, reason: a.reason_for(lang), owner: a.top().and_then(|t| t.owner.clone()), suggestions }
    }

    fn stage_reset_shortcut_group(&mut self, group: &str) -> (Vec<Undo>, usize) {
        let targets: Vec<(&'static SlotDef, String)> = catalog()
            .slots_for(self.platform)
            .filter(|s| s.group == group)
            .map(|s| (s, catalog().default_combo(&s.id, self.platform)))
            .collect();
        self.stage_shortcut_batch(&targets)
    }

    /// 여러 칸을 한꺼번에 새 키로 바꾼다(서로 맞바꾼 키도 함께). 다른 키와 막히거나 운영체제 등록에 실패한 줄은
    /// 이전 값을 지키고 실패 수에 센다. 한 줄이 옛 키를 되찾으면 그 키에 기대던 줄도 함께 되돌린다.
    fn stage_shortcut_batch(&mut self, targets: &[(&'static SlotDef, String)]) -> (Vec<Undo>, usize) {
        let slots: Vec<&'static SlotDef> = targets.iter().map(|(slot, _)| *slot).collect();
        let lang = self.lang();
        let mut candidate = self.settings.shortcuts.clone();
        for (slot, combo) in targets {
            candidate.insert(slot.id.clone(), combo.clone());
        }
        let mut planned: Vec<(&'static SlotDef, String, String)> = Vec::new();
        let mut failed = 0usize;
        for &slot in &slots {
            let prev = self.settings.shortcut(&slot.id).to_string();
            let def = candidate.get(&slot.id).cloned().unwrap_or_default();
            if def == prev && !self.failures.contains_key(&slot.id) {
                continue;
            }
            let mut others = candidate.clone();
            others.remove(&slot.id);
            let a = catalog().analyze_for(slot, self.platform, &def, &others, &self.env, lang);
            if a.hard_block().is_some() {
                candidate.insert(slot.id.clone(), prev);
                failed += 1;
            } else {
                planned.push((slot, prev, def));
            }
        }
        // 전역 키를 맞바꿨을 때 옛 키가 OS 등록을 막지 않도록 먼저 푼 뒤 새 키를 등록한다.
        for (slot, _, _) in &planned {
            if slot.is_global() {
                if let Some(old) = self.registered.remove(&slot.id) {
                    self.ports.hotkeys.unregister(&old);
                }
            }
        }
        // 설정에 계획을 먼저 반영해야 운영체제 등록 때도 같은 배정으로 충돌을 판정한다.
        for (slot, _, def) in &planned {
            self.settings.shortcuts.insert(slot.id.clone(), def.clone());
        }
        let mut reverted = BTreeSet::new();
        for (slot, _, def) in &planned {
            if self.register_slot(&slot.id, def).is_err() {
                reverted.insert(slot.id.clone());
            }
        }
        // 한 줄이 옛 키를 되찾으면 그 키에 의존한 다른 줄도 함께 되돌린다.
        loop {
            let mut changed = false;
            for (slot, prev, _) in &planned {
                if reverted.contains(&slot.id) {
                    self.settings.shortcuts.insert(slot.id.clone(), prev.clone());
                }
            }
            for (slot, _, def) in &planned {
                if !reverted.contains(&slot.id) && self.analyze(slot, def).hard_block().is_some() {
                    changed |= reverted.insert(slot.id.clone());
                }
            }
            if !changed {
                break;
            }
        }
        for id in &reverted {
            if let Some(accel) = self.registered.remove(id) {
                self.ports.hotkeys.unregister(&accel);
            }
        }
        let mut done = Vec::new();
        for (slot, prev, _) in planned {
            if reverted.contains(&slot.id) {
                self.restore_shortcut(&slot.id, &prev);
                failed += 1;
            } else {
                self.offered.remove(&slot.id);
                done.push(Undo::Shortcut { id: slot.id.clone(), prev });
            }
        }
        (done, failed)
    }

    /// 1단계(잠금 안): 묶음 기본값 복원을 메모리에 적용하고 워커 저장을 예약한다.
    pub fn begin_reset_shortcut_group_with_ack(&mut self, group: &str, ack: StoreAck) -> ResetShortcutGroupStep {
        let (done, failed) = self.stage_reset_shortcut_group(group);
        if done.is_empty() {
            if failed > 0 {
                self.island(IslandEvent::new(
                    IslandKind::Problem,
                    self.tp("island.settings.shortcutsRestoredPartial", failed as u64),
                ));
            }
            return ResetShortcutGroupStep::Done(Box::new(self.emit_and_return_state()));
        }
        self.settings_revision += 1;
        let rev = self.settings_revision;
        let keys = batch_shortcut_keys(&done);
        self.mark_changed_keys(&keys, rev);
        self.push_history(rev, Undo::Batch(done.clone()));
        let pending = PendingResetShortcutGroup { done, failed, rev, purpose: ShortcutBatchPurpose::ResetGroup };
        if self.readonly {
            return ResetShortcutGroupStep::Done(Box::new(self.finish_reset_shortcut_group(pending, Ok(()))));
        }
        self.enqueue_settings_save(Some(ack));
        ResetShortcutGroupStep::Pending(pending)
    }

    /// 2단계(잠금 안): 묶음 기본값 복원 저장 결과 또는 실패 롤백을 반영한다.
    pub fn finish_reset_shortcut_group(&mut self, pending: PendingResetShortcutGroup, write_res: Result<(), StoreError>) -> InkState {
        let _inflight = self.inflight_guard(&[pending.rev]);
        if write_res.is_err() {
            self.drop_history(pending.rev);
            let prevs: BTreeMap<String, Value> = pending
                .done
                .iter()
                .filter_map(|e| match e {
                    Undo::Shortcut { id, prev } => Some((shortcut_key(id), Value::String(prev.clone()))),
                    _ => None,
                })
                .collect();
            let keys: Vec<String> = prevs.keys().cloned().collect();
            if !self.restore_failed_keys(&keys, pending.rev, &|k| prevs.get(k).cloned()).is_empty() {
                self.refresh_cancel_esc_and_island();
            }
            self.resave_settings();
            self.save_error_island();
            return self.emit_and_return_state();
        }
        if pending.purpose == ShortcutBatchPurpose::DefaultsNotice {
            self.finish_defaults_notice_switched(pending.failed);
            return self.emit_and_return_state();
        }
        let lang = self.lang();
        self.refresh_cancel_esc_and_island();
        self.mark_window_key_notice_switched_if_needed();
        self.mark_defaults_notice_switched_if_needed();
        let text = if pending.failed == 0 {
            self.t("island.settings.shortcutsRestored")
        } else {
            self.tp("island.settings.shortcutsRestoredPartial", pending.failed as u64)
        };
        self.island(IslandEvent::new(IslandKind::Result, text).undo_button_for(lang));
        self.track(
            crate::ports::TelemetryEvent::activity("shortcut_changed", Some("system_ui"))
                .prop("kind", "reset_group"),
        );
        self.emit_and_return_state()
    }

    /// 묶음 [기본값] — 그 묶음만 확정본 값으로(서로 맞바꾼 키도 한꺼번에 복원). 등록 실패 줄은 이전 값 유지 + 이유(05 §2 U).
    pub fn reset_shortcut_group(&mut self, group: &str) -> InkState {
        let (done, failed) = self.stage_reset_shortcut_group(group);
        if !done.is_empty() {
            if self.save().is_err() {
                self.revert(Undo::Batch(done));
                self.island(IslandEvent::new(IslandKind::Problem, self.t("island.capture.saveError")));
                return self.emit_and_return_state();
            }
            let lang = self.lang();
            let rev = self.settings_revision;
            let keys = batch_shortcut_keys(&done);
            self.mark_changed_keys(&keys, rev);
            self.push_history(rev, Undo::Batch(done));
            self.refresh_cancel_esc_and_island();
            self.mark_window_key_notice_switched_if_needed();
            self.mark_defaults_notice_switched_if_needed();
            let text = if failed == 0 {
                self.t("island.settings.shortcutsRestored")
            } else {
                self.tp("island.settings.shortcutsRestoredPartial", failed as u64)
            };
            self.island(IslandEvent::new(IslandKind::Result, text).undo_button_for(lang));
            self.track(
                crate::ports::TelemetryEvent::activity("shortcut_changed", Some("system_ui"))
                    .prop("kind", "reset_group"),
            );
        } else if failed > 0 {
            self.island(IslandEvent::new(IslandKind::Problem, self.tp("island.settings.shortcutsRestoredPartial", failed as u64)));
        }
        self.emit_and_return_state()
    }

    /// 현재 떠 있는 모드 섬(스크롤·지연·캡처·판서·확대·녹화)을 지금 언어·단축키 설정으로 다시 보낸다.
    fn refresh_active_island(&mut self) {
        if self.cap.scroll.is_some() {
            self.island(self.scroll_island());
            return;
        }
        if let Some(d) = self.rec.delay {
            self.island(self.delay_island(d.shown));
            return;
        }
        match self.mode {
            Mode::Capture { kind, .. } => {
                self.island(self.capture_island(kind));
                if kind == CaptureKind::Window {
                    self.hover_window(self.ports.monitors.cursor(), true);
                } else {
                    self.emit_capture();
                }
            }
            Mode::Draw { .. } => self.emit_draw_island(),
            Mode::LiveZoom { .. } => {
                if let Some(v) = self.zoom.view {
                    self.island(self.zoom_island(v.target));
                }
            }
            Mode::Recording { .. } => {
                let elapsed = self.clock_ms().saturating_sub(self.rec.started_ms);
                self.island(self.record_island(elapsed));
            }
            Mode::Idle => {}
        }
    }

    /// 단축키가 바뀐 뒤 진행 중인 스크롤·지연 캡처의 임시 Esc 겹침 여부와 모드 섬 키캡을 갱신한다.
    fn refresh_cancel_esc_and_island(&mut self) {
        if self.cap.scroll.is_some() || self.rec.delay.is_some() {
            self.release_delay_esc();
            self.hold_cancel_esc();
        }
        if self.cap.scroll.is_some() {
            self.island(self.scroll_island());
        } else if let Some(d) = self.rec.delay {
            self.island(self.delay_island(d.shown));
        }
    }

    /// 지금 화면 언어(설정 `general.lang`, R2-I18N).
    pub fn lang(&self) -> ink_domain::i18n::Lang {
        ink_domain::i18n::Lang::from_setting(self.settings.str("general.lang"))
    }

    /// 지금 언어로 키의 글(Rust가 만드는 섬·오류·메뉴 글은 이것으로 — 문자열을 코드에 박지 않는다).
    /// 지금 OS 변형(`key~mac`·`key~win`)이 있으면 그것을 쓴다(R2-OSFIT-1).
    pub(crate) fn t(&self, key: &str) -> String {
        ink_domain::i18n::tr_os(self.lang(), self.platform, key)
    }

    /// [`Self::t`] + `{이름}` 끼우기.
    pub(crate) fn tf(&self, key: &str, args: &[(&str, &dyn std::fmt::Display)]) -> String {
        ink_domain::i18n::trf_os(self.lang(), self.platform, key, args)
    }

    /// 복수형 선택(`{base}.one` / `{base}.other`) + `{n}` 끼우기.
    pub(crate) fn tp(&self, base: &str, n: u64) -> String {
        let key = if n == 1 { format!("{base}.one") } else { format!("{base}.other") };
        self.tf(&key, &[("n", &n)])
    }

    /// 단축키 잠시 끄기(`` Alt+` ``만 남김) · 다시 켜기(실패 줄 보고).
    pub fn set_hotkeys_enabled(&mut self, enabled: bool) -> InkState {
        if enabled == self.hotkeys_enabled {
            return self.state();
        }
        if self.capturing_keys {
            // 녹화 중: 값만 바꾸고 등록은 녹화가 끝날 때(`end_shortcut_capture` → `start`)
            self.hotkeys_enabled = enabled;
            return self.state();
        }
        self.hotkeys_enabled = enabled;
        if enabled {
            self.start();
            let bad = self.failures.len();
            let ev = if bad == 0 {
                IslandEvent::new(IslandKind::Info, self.t("island.hotkeys.on"))
            } else {
                IslandEvent::new(IslandKind::Problem, self.tp("island.hotkeys.onSomeCount", bad as u64))
            };
            self.island(ev);
        } else {
            self.cancel_delay_quiet();
            let ids: Vec<String> = self.registered.keys().filter(|k| k.as_str() != PAUSE_SLOT).cloned().collect();
            for id in ids {
                if let Some(accel) = self.registered.remove(&id) {
                    self.ports.hotkeys.unregister(&accel);
                }
            }
            self.failures.retain(|k, _| k == PAUSE_SLOT);
            let pause = self.settings.shortcut(PAUSE_SLOT);
            let mut ev = IslandEvent::new(IslandKind::Off, self.t("island.hotkeys.off"));
            if !pause.is_empty() {
                ev = ev.detail(spoken_for(pause, self.platform, self.lang()));
            }
            self.island(ev);
        }
        self.track(
            crate::ports::TelemetryEvent::activity("hotkeys_paused_toggled", Some("system_ui"))
                .prop("enabled", enabled),
        );
        self.emit_and_return_state()
    }

    /// 설정에서 단축키 녹화를 시작한다(R2-KEY-REC-1): 녹화 칸이 키를 받도록 **모든 전역 키(잠시 끄기 칸 포함)를 조용히 푼다**.
    /// 섬을 띄우지 않고 `hotkeys_enabled`도 그대로다(사용자가 끈 것과 다름). 이미 녹화 중이면 아무 일도 없다.
    pub fn begin_shortcut_capture(&mut self) {
        if self.capturing_keys {
            return;
        }
        self.capturing_keys = true;
        self.cancel_delay_quiet();
        for (_, accel) in std::mem::take(&mut self.registered) {
            self.ports.hotkeys.unregister(&accel);
        }
        log::debug!("shortcut capture begin");
    }

    /// 녹화를 끝낸다 — 지금 설정 값으로 전역 키를 다시 등록한다(끈 상태면 잠시 끄기 칸만). 녹화 중이 아니면 아무 일도 없다.
    /// 설정 창이 닫히거나 뒤로 가거나 시간이 지나면 어댑터가 부른다(R2-KEY-REC-2) — 몇 번 불러도 안전.
    pub fn end_shortcut_capture(&mut self) {
        if !self.capturing_keys {
            return;
        }
        self.capturing_keys = false;
        let bad = self.start();
        log::debug!("shortcut capture end ({bad} failures)");
        self.emit_state();
    }

    pub fn capturing_shortcut(&self) -> bool {
        self.capturing_keys
    }

    /// 어댑터가 전역 키 눌림을 넘긴다.
    pub fn on_hotkey(&mut self, slot: &str) -> HotkeyOutcome {
        self.on_hotkey_at(slot, Instant::now())
    }

    /// `pressed` = 어댑터가 키를 받은 순간(진입 계측 M1의 시작점).
    pub fn on_hotkey_at(&mut self, slot: &str, pressed: Instant) -> HotkeyOutcome {
        if self.shutting_down {
            return HotkeyOutcome::Ignored;
        }
        // 지연 취소(Esc) 전용 임시 칸은 게이트(단축키 정지·녹화·미등록)보다 먼저 처리해 전역 Esc 잠김을 막는다(CAP-01/NEW-04).
        if slot == DELAY_CANCEL_SLOT {
            if self.cap.scroll.is_some() {
                self.cancel_scroll_capture();
            } else {
                self.cancel_delay_with_notice();
            }
            return HotkeyOutcome::Captured;
        }
        // 녹화 중에는 운영체제가 키를 못 풀었더라도 아무것도 실행하지 않는다(R2-KEY-REC-4 이중 안전)
        if self.capturing_keys {
            return HotkeyOutcome::Ignored;
        }
        if slot == PAUSE_SLOT {
            let next = !self.hotkeys_enabled;
            self.set_hotkeys_enabled(next);
            return HotkeyOutcome::Toggled(next);
        }
        // 기본 단축키 2판 질문: 옛 기본 키로 그리기·확대·칠판을 쓰면 그 기능이 끝난 뒤 한 번 묻는다
        if matches!(slot, "draw" | "zoom" | "board") && self.hotkeys_enabled && self.registered.contains_key(slot) {
            self.arm_defaults_notice_jit(slot);
        }
        // 실시간 확대·확대 안 키·확대 중 다른 모드 키(live_zoom.rs)
        if let Some(out) = self.zoom_hotkey(slot, pressed) {
            return out;
        }
        if !self.hotkeys_enabled || !self.registered.contains_key(slot) {
            return HotkeyOutcome::Ignored;
        }
        if let Some(outcome) = self.on_draw_hotkey(slot, pressed) {
            return outcome;
        }
        // 단계 6: 녹화 중 F3 = 중지, 바로 캡처 키 4종(R-CAP-13)
        if let Some(outcome) = self.stage6_hotkey(slot) {
            return outcome;
        }
        if slot == "topmost" && self.platform == Platform::Win {
            self.toggle_topmost();
            return HotkeyOutcome::Topmost;
        }
        if slot == "pin" {
            return self.request_clipboard_pin(pressed);
        }
        if slot == "pinToggle" {
            return self.toggle_pins_visibility();
        }
        if slot == "timer" {
            return HotkeyOutcome::Timer;
        }
        if slot == "clipboardVault" {
            return HotkeyOutcome::ClipboardVault;
        }
        if slot == "window"
            && self.settings.str("capture.quickMode") != "pick"
            && !matches!(self.mode, Mode::Capture { kind: CaptureKind::Window, .. })
        {
            self.window_notice_jit_armed = self.window_key_notice_pending();
            self.trigger_quick_capture_with(None, true);
            return HotkeyOutcome::Captured;
        }
        let allow_transient = |kind: CaptureKind| {
            matches!(
                kind,
                CaptureKind::Region | CaptureKind::Fixed | CaptureKind::Freehand | CaptureKind::Scroll | CaptureKind::Window
            )
        };
        match mode::on_hotkey(&self.mode, slot, self.now_ms()) {
            ModeCommand::Start(kind) => {
                if slot == "window" && kind == CaptureKind::Window {
                    self.window_notice_jit_armed = self.window_key_notice_pending();
                } else {
                    self.window_notice_jit_armed = false;
                }
                self.begin_capture_with_detail(kind, pressed, "hotkey", allow_transient(kind));
                HotkeyOutcome::Captured
            }
            ModeCommand::Switch(kind) => {
                if slot == "window" && kind == CaptureKind::Window {
                    self.window_notice_jit_armed = self.window_key_notice_pending();
                } else {
                    self.window_notice_jit_armed = false;
                }
                self.end_capture_quiet();
                self.begin_capture_with_detail(kind, pressed, "hotkey", allow_transient(kind));
                HotkeyOutcome::Captured
            }
            ModeCommand::End => {
                self.window_notice_jit_armed = false;
                self.end_capture();
                HotkeyOutcome::Captured
            }
            ModeCommand::ActiveWindow => {
                // F2 두 번(400 ms 안) = 지금 활성 창(R-WIN-2)
                self.window_notice_jit_armed = self.window_key_notice_pending();
                self.end_capture_quiet();
                self.capture_active_window_with(None, true);
                HotkeyOutcome::Captured
            }
            ModeCommand::Ignore => HotkeyOutcome::Start(slot.to_string()),
            // 판서 명령은 위 on_draw_hotkey가 이미 처리했다
            ModeCommand::StartDraw(_) | ModeCommand::SwitchDraw(_) | ModeCommand::DrawRestore => HotkeyOutcome::Draw,
        }
    }

    // ───────────── 캡처 진입(단계 2): 정지 스냅숏 → 오버레이 ─────────────

    pub(crate) fn now_ms(&self) -> u64 {
        self.epoch.elapsed().as_millis() as u64
    }

    /// 현재 모니터 배치(진단 기록 묶기 R2-DIAG-1용 — 장치 이름 없이 해상도·배율만).
    pub fn monitor_layout(&self) -> MonitorLayout {
        self.ports.monitors.layout()
    }

    pub fn mode(&self) -> Mode {
        self.mode
    }

    pub fn snapshot(&self) -> Option<&Snapshot> {
        self.snapshot.as_ref()
    }

    /// 강조를 옮긴다(단계 3의 커서 질의 결과·Tab·휠). 지금 세션일 때만.
    pub fn set_highlight(&mut self, rect: Option<ink_domain::geometry::PhysRect>) {
        if let Mode::Capture { session, .. } = self.mode {
            self.ports.overlay.highlight(session, rect);
        }
    }

    /// 배치가 바뀌었으면 오버레이 창을 모니터에 다시 맞춘다. 바뀌었으면 true.
    pub(crate) fn prepare_overlays(&mut self) -> bool {
        let layout = self.ports.monitors.layout();
        if self.prepared.as_ref().map(|l| l.fingerprint()) == Some(layout.fingerprint()) {
            return false;
        }
        self.ports.overlay.prepare(&layout);
        self.prepared = Some(layout);
        true
    }

    pub(crate) fn excluded_apps(&self) -> Vec<ExcludedApp> {
        self.settings.get("capture.excluded").and_then(|v| serde_json::from_value(v.clone()).ok()).unwrap_or_default()
    }

    /// F2·트레이 [빠른 캡처] 실행: `capture.quickMode` 설정(`screen` | `active` | `pick`)에 따라 분기한다.
    pub fn trigger_quick_capture(&mut self, fallback_window: Option<u64>) {
        self.trigger_quick_capture_with(fallback_window, false);
    }

    pub(crate) fn trigger_quick_capture_with(&mut self, fallback_window: Option<u64>, allow_transient: bool) {
        if !self.prepare_zoom_for_capture() {
            return;
        }
        self.end_capture_quiet();
        self.end_draw_for_switch();
        match self.settings.str("capture.quickMode") {
            "active" => self.capture_active_window_with(fallback_window, true),
            "pick" => self.begin_capture_with_detail(
                CaptureKind::Window,
                Instant::now(),
                if allow_transient { "hotkey" } else { "tray" },
                allow_transient,
            ),
            _ => self.capture_quick_screen(),
        }
    }

    /// 트레이 메뉴·명령에서 시작(단축키가 꺼져 있어도). 이미 캡처 중이면 새로 시작.
    pub fn start_capture(&mut self, kind: CaptureKind) {
        self.start_capture_with_detail(kind, "tray", false);
    }

    /// 지연 촬영(`allow_transient=true`) 등 옵션과 함께 캡처를 시작한다.
    pub fn start_capture_with(&mut self, kind: CaptureKind, allow_transient: bool) {
        self.start_capture_with_detail(kind, "tray", allow_transient);
    }

    pub(crate) fn start_capture_with_detail(&mut self, kind: CaptureKind, source: &'static str, allow_transient: bool) {
        if self.shutting_down {
            return;
        }
        // 확대·판서 중이면 정리한 뒤 찍는다(확대 화면이 찍히거나 판서 오버레이가 남지 않게)
        if !self.prepare_zoom_for_capture() {
            return;
        }
        self.end_capture_quiet();
        self.end_draw_for_switch();
        self.begin_capture_with_detail(kind, Instant::now(), source, allow_transient);
    }

    /// 캡처 먼저 → 표시 나중(R-CAP-1). 창 목록과 이미지는 같은 순간(08 §4.1-2): 창 목록(가벼움)을 바로 앞에서 찍는다.
    pub(crate) fn begin_capture_with_detail(&mut self, kind: CaptureKind, pressed: Instant, telemetry_source: &'static str, allow_transient: bool) {
        let _ = self.begin_capture_with_frames(
            kind,
            pressed,
            telemetry_source,
            allow_transient,
            Vec::new(),
            std::collections::BTreeSet::new(),
        );
    }

    /// 사전 합성된 프레임(판서·확대 중 `F1`)이 있으면 해당 모니터는 OS 재촬영 없이 쓰고, 없는 모니터만 찍어 영역 고르기에 들어간다.
    pub(crate) fn begin_capture_with_frames(
        &mut self,
        kind: CaptureKind,
        pressed: Instant,
        telemetry_source: &'static str,
        allow_transient: bool,
        pre_frames: Vec<crate::Frame>,
        synthetic_monitors: std::collections::BTreeSet<u32>,
    ) -> bool {
        if self.shutting_down {
            return false;
        }
        if kind != CaptureKind::Window {
            self.window_notice_jit_armed = false;
        }
        self.cancel_delay_quiet();
        if self.ports.probe.secure_desktop() {
            if !self.secure_notified {
                self.secure_notified = true;
                self.island(IslandEvent::new(IslandKind::Off, self.t("island.security")).variant("security"));
            }
            return false;
        }
        // 맥 스크롤 캡처는 휠 사건을 보내야 한다 — 영역을 고르게 한 뒤에 막지 않고 들어가기 전에 알린다
        if kind == CaptureKind::Scroll && self.scroll_needs_permission() {
            return false;
        }
        if pre_frames.is_empty() {
            if let Some(target) = self.cap.return_target.take() {
                self.discard_capture_return_target(target);
            }
            if let Some((_, target)) = self.cap.deferred_return_for_save_as.take() {
                self.discard_capture_return_target(target);
            }
        }
        // 새 캡처가 지난 프리뷰 카드·[판서로]·버린 주석 되살리기를 덮는다 — 쥐어 둔 프레임을 놓는다
        self.dismiss_capture_toast();
        self.cap.handoff = None;
        self.clear_discarded_capture();
        let t = Instant::now();
        self.prepare_overlays();
        self.ports.overlay.cancel_afterimage();
        let layout = self.prepared.clone().unwrap_or_default();
        let cursor = self.ports.monitors.cursor();
        let probe_ms = ms(t.elapsed());

        let mut pre_by_mon = std::collections::HashMap::<u32, crate::Frame>::new();
        for f in pre_frames {
            if layout.monitors.iter().any(|m| {
                m.id == f.monitor_id && f.width == m.bounds.w.max(0) as u32 && f.height == m.bounds.h.max(0) as u32
            }) {
                pre_by_mon.insert(f.monitor_id, f);
            }
        }
        let missing_monitors: Vec<_> = layout.monitors.iter().filter(|m| !pre_by_mon.contains_key(&m.id)).cloned().collect();

        // `surfaces()`는 Tauri 창 getter를 거쳐 메인 스레드 이벤트 루프를 요구하므로(CORE-01/NEW-01),
        // 반드시 `std::thread::scope` 진입 전에 메인 스레드에서 선행 수집한다(macOS SCK 제외 ID 갱신 포함).
        let t_surf = Instant::now();
        let surfaces = self.ports.windows.surfaces();
        let surf_ms = ms(t_surf.elapsed());

        // 창 목록과 이미지를 나란히 — 없는 모니터만 OS에서 찍는다
        let Ports { windows: catalog, screen, .. } = &mut self.ports;
        let catalog: &dyn crate::ports::WindowCatalog = catalog.as_ref();
        let ((raw, windows_only_ms), (captured, capture_ms)) = if missing_monitors.is_empty() {
            let tw = Instant::now();
            let raw = catalog.windows();
            ((raw, ms(tw.elapsed())), (Ok(Vec::new()), 0.0))
        } else {
            let missing_layout = MonitorLayout::new(missing_monitors);
            std::thread::scope(|s| {
                let list = s.spawn(|| {
                    let t = Instant::now();
                    let raw = catalog.windows();
                    (raw, ms(t.elapsed()))
                });
                let t = Instant::now();
                let captured = screen.capture(&missing_layout);
                let cap = (captured, ms(t.elapsed()));
                let listed = list.join().unwrap_or_default();
                (listed, cap)
            })
        };
        let windows_ms = surf_ms + windows_only_ms;
        // 커서 모양도 같은 순간에(오버레이가 뜨기 전 — 뜬 뒤엔 십자 커서로 바뀜)
        self.cap.cursor = if !synthetic_monitors.is_empty() && synthetic_monitors.len() >= layout.monitors.len() {
            None
        } else {
            self.ports.screen.cursor_sprite()
        };
        let extra_frames = match captured {
            Ok(f) => f,
            Err(e) if e.starts_with(crate::NO_SCREEN_PERMISSION) => {
                log::warn!("capture failed: {e}");
                // 조용히 실패하지 않는다(M10): 단추 하나로 요청 + 설정 칸 열기
                self.island(self.no_screen_permission_island());
                return false;
            }
            Err(e) => {
                log::warn!("capture failed: {e}");
                self.island(IslandEvent::new(IslandKind::Problem, self.t("island.capture.screenError")));
                return false;
            }
        };
        for f in extra_frames {
            pre_by_mon.insert(f.monitor_id, f);
        }
        let frames: Vec<crate::Frame> = layout.monitors.iter().filter_map(|m| pre_by_mon.remove(&m.id)).collect();
        if frames.is_empty() {
            log::warn!("capture failed: no frames");
            self.island(IslandEvent::new(IslandKind::Problem, self.t("island.capture.screenError")));
            return false;
        }
        self.cap.synthetic_monitors = synthetic_monitors;

        self.session_seq += 1;
        let session = self.session_seq;
        self.overlay_epoch += 1;
        let overlay_epoch = self.overlay_epoch;
        // 고정·자유형·스크롤은 WebView가 모양대로 스크림을 그린다 — 네이티브 창은 원본 정지 프레임만(레거시 강제보다 앞선다)
        let single_surface = kind.uses_custom_selection() || crate::capture::resolve_single_surface(self.settings.bool("capture.singleSurface"));
        let magnet_enabled = self.settings.bool("capture.magnet");
        let windows = filter_windows_with_surfaces(&raw, &layout, std::process::id(), &self.excluded_apps(), &surfaces, allow_transient);
        self.cap.self_surfaces = surfaces.clone();
        if self.case_dir_on() {
            let own = std::process::id();
            self.cap.raw = raw
                .into_iter()
                .filter(|w| {
                    w.pid != own
                        || surfaces
                            .find(w.handle)
                            .is_some_and(|r| r.role.is_capturable_user_surface(allow_transient, r.effective_exclude))
                })
                .collect();
        }
        let snapshot = Snapshot { id: session, kind, layout: layout.clone(), windows, cursor };
        // 기본 강조: F1·F3 = 커서 모니터 전체(작업 표시줄 포함), F2 = 커서 아래 창(Snapshot::default_highlight)
        let highlight = snapshot.default_highlight();
        let overlay = OverlaySession {
            session,
            kind,
            cursor,
            native_frame: false,
            single_surface,
            magnet_enabled,
            epoch: overlay_epoch,
            highlight,
            monitors: layout
                .monitors
                .iter()
                .map(|m| OverlayMonitor { id: m.id, bounds: m.bounds, work: m.work, scale: m.scale, primary: m.primary, frame_url: None })
                .collect(),
            fixed_size: (kind == CaptureKind::Fixed).then(|| self.fixed_capture_size()),
            restored_annotations: None,
        };
        self.cap.single_surface = single_surface;
        self.cap.layout_version = overlay_epoch;
        self.cap.last_session = session;

        // 자르기·V 전처리용으로 쥐어 둔다(픽셀은 Arc라 복사 없음)
        let kept = frames.clone();
        // 근거 준비는 화면을 띄우기 전에 배경에서 시작한다 — 커서 아래 창 UIA 색인(미리 깨우기, D9)과
        // V 전처리가 정지 화면 그리기와 겹친다(08 §4.7 "캡처와 겹쳐서 0 ms 추가"). 메인 스레드는 기다리지 않는다.
        self.cap.probe = crate::capture::EntryProbe { pressed: Some(pressed), window: snapshot.window_at(cursor, true).map(|w| w.handle), ..Default::default() };
        if !kind.uses_custom_selection() {
            self.warm_evidence(&snapshot, &kept, cursor);
        }

        let t = Instant::now();
        let painted_at = match self.ports.overlay.show(&overlay, frames) {
            Ok(at) => at,
            Err(e) => {
                log::warn!("overlay show failed: {e}");
                self.cap.synthetic_monitors.clear();
                self.ports.overlay.hide(session);
                self.end_selection();
                self.island(IslandEvent::new(IslandKind::Problem, self.t("island.capture.openError")));
                return false;
            }
        };
        let show_ms = ms(t.elapsed());

        let expected_monitors: BTreeSet<u32> = layout.monitors.iter().map(|m| m.id).collect();
        let cursor_monitor = layout.nearest(cursor).map(|m| m.id);
        let timing = EntryTiming {
            probe_ms,
            windows_ms,
            capture_ms,
            show_ms,
            frame_ms: painted_at.map(|at| ms(at.saturating_duration_since(pressed))),
            monitors: layout.monitors.len(),
            windows: snapshot.windows.len(),
            ..Default::default()
        };
        self.pending = Some(PendingEntry {
            pressed,
            timing,
            epoch: overlay_epoch,
            expected_monitors,
            ready_monitors: BTreeSet::new(),
            cursor_monitor,
            cursor_ready_ms: None,
            all_ready_ms: None,
            shown_ms: self.clock_ms(),
            recovered: false,
            user_input: false,
        });
        self.snapshot = Some(snapshot);
        self.cap.delay_capture = telemetry_source == "delay";
        self.mode = Mode::Capture { session, kind, started_ms: self.now_ms() };
        if kind == CaptureKind::Region || telemetry_source == "delay" {
            let cap_kind = if telemetry_source == "delay" { "delay" } else { "region" };
            let src = if telemetry_source == "delay" { "hotkey" } else { telemetry_source };
            self.track(
                crate::ports::TelemetryEvent::activity("capture_started", Some("capture_region"))
                    .prop("kind", cap_kind)
                    .prop("source", src),
            );
        }
        let mut ev = self.capture_island(kind);
        // 맥: 손쉬운 사용이 없으면 요소(A)를 못 잡는다 — 이번 실행 첫 캡처의 모드 섬에 칩 하나(M10, 거절해도 W·V로 캡처)
        if self.permissions.is_some_and(|p| !p.accessibility) && !self.ax_chip_shown {
            self.ax_chip_shown = true;
            ev.chip = Some(IslandButton { label: self.t("island.perm.axChip"), action: ACTION_PERM_AX.into() });
        }
        self.island(ev);
        self.emit_state();
        // 고르기 시작: 상태 기계(근거는 위에서 이미 준비 중)
        if kind.uses_custom_selection() {
            self.cap.frames = kept;
        } else {
            self.start_selection(kept, cursor);
        }
        // 단계 6: F2 = 커서 아래 창 강조 + 창 캡처 준비, F3 = 녹화기 미리 준비
        self.after_entry(kind, cursor);
        true
    }

    /// UI가 정지 화면을 그렸다(단건 호출, 하위 호환) → 계측 한 줄(M1).
    pub fn overlay_ready(&mut self, session: u64) -> Option<EntryTiming> {
        self.overlay_ready_monitor(session, None, None, None, None)
    }

    /// `ui_load_ms`·`ui_paint_ms` = UI가 잰 세션 알림→이미지 load, load→그림.
    pub fn overlay_ready_with(&mut self, session: u64, ui_load_ms: Option<f64>, ui_paint_ms: Option<f64>) -> Option<EntryTiming> {
        self.overlay_ready_monitor(session, None, None, ui_load_ms, ui_paint_ms)
    }

    /// 모니터별 `(session, monitorId, epoch)` 준비 신호 처리(R-CAP-30).
    /// 커서 모니터 첫 정상 장면과 마지막 보조 모니터 준비 시각을 분리 계측한다.
    pub fn overlay_ready_monitor(
        &mut self,
        session: u64,
        monitor_id: Option<u32>,
        epoch: Option<u64>,
        ui_load_ms: Option<f64>,
        ui_paint_ms: Option<f64>,
    ) -> Option<EntryTiming> {
        if !matches!(self.mode, Mode::Capture { session: s, .. } if s == session) {
            return None;
        }
        let elapsed = {
            let p = self.pending.as_mut()?;
            if epoch.is_some_and(|e| e != p.epoch) {
                return None;
            }
            let elapsed = ms(p.pressed.elapsed());
            match monitor_id {
                None => {
                    p.timing.ready_ms = Some(elapsed);
                    p.timing.ui_load_ms = ui_load_ms;
                    p.timing.ui_paint_ms = ui_paint_ms;
                    elapsed
                }
                Some(mid) => {
                    if !p.expected_monitors.is_empty() && !p.expected_monitors.contains(&mid) {
                        return None;
                    }
                    if !p.ready_monitors.insert(mid) {
                        return None;
                    }
                    if p.cursor_monitor == Some(mid) && p.cursor_ready_ms.is_none() {
                        p.cursor_ready_ms = Some(elapsed);
                        p.timing.ui_load_ms = ui_load_ms;
                        p.timing.ui_paint_ms = ui_paint_ms;
                        log::debug!("overlay scene cursor monitor ready (mon {mid}, session {session}, epoch {}): {elapsed:.1} ms", p.epoch);
                    } else if p.cursor_monitor.is_none() && p.timing.ui_paint_ms.is_none() {
                        p.timing.ui_load_ms = ui_load_ms;
                        p.timing.ui_paint_ms = ui_paint_ms;
                    }
                    if !p.expected_monitors.is_empty() && p.ready_monitors.len() < p.expected_monitors.len() {
                        return None;
                    }
                    p.all_ready_ms = Some(elapsed);
                    p.timing.ready_ms = p.cursor_ready_ms.or(p.all_ready_ms);
                    log::debug!("overlay scene all monitors ready (session {session}, monitors {}): {elapsed:.1} ms", p.expected_monitors.len());
                    elapsed
                }
            }
        };
        let _ = elapsed;
        let pending = self.pending.take()?;
        self.record_timing(&pending.timing);
        Some(pending.timing)
    }

    /// 첫 장면 감시(틱에서 부른다). 커서 모니터 오버레이가 [`ENTRY_STALL_RECOVER_MS`] 안에 그리지 못하면 창을 한 번
    /// 다시 띄우고, [`ENTRY_STALL_GIVE_UP_MS`]까지 장면도 사용자 조작도 없으면 캡처를 닫고 섬으로 알린다.
    pub(crate) fn tick_entry_watchdog(&mut self, now: u64) {
        let Mode::Capture { session, .. } = self.mode else { return };
        let Some(p) = self.pending.as_mut() else { return };
        if p.cursor_scene_ready() {
            return;
        }
        let waited = now.saturating_sub(p.shown_ms);
        let monitor = p.cursor_monitor;
        if !p.recovered {
            if waited < ENTRY_STALL_RECOVER_MS {
                return;
            }
            p.recovered = true;
            let diag = self.ports.overlay.recover_stalled(session);
            log::warn!(
                "overlay stalled: cursor monitor {monitor:?} not ready after {waited} ms (session {session}); re-shown{}",
                diag.map(|d| format!(" ({d})")).unwrap_or_default()
            );
            self.wake_ticker();
            return;
        }
        if p.user_input || waited < ENTRY_STALL_GIVE_UP_MS {
            return;
        }
        log::warn!("overlay stalled: no scene or input from monitor {monitor:?} after {waited} ms (session {session}); closing capture");
        self.end_capture();
        self.island(IslandEvent::new(IslandKind::Problem, self.t("island.capture.stalled")));
    }

    /// 첫 장면 감시까지 남은 시간(틱 예약용).
    pub(crate) fn entry_watch_delay(&self) -> Option<std::time::Duration> {
        if !matches!(self.mode, Mode::Capture { .. }) {
            return None;
        }
        let deadline = self.pending.as_ref()?.stall_deadline_ms()?;
        Some(std::time::Duration::from_millis(deadline.saturating_sub(self.clock_ms())))
    }

    /// 오버레이가 사용자 조작을 넘겼다 — 창이 살아 있으니 첫 장면이 늦어도 닫지 않는다.
    pub(crate) fn note_entry_user_input(&mut self) {
        if let Some(p) = self.pending.as_mut() {
            p.user_input = true;
        }
    }

    pub(crate) fn record_timing(&mut self, timing: &EntryTiming) {
        log::info!("{}", timing.log_line());
        if self.ready_samples.len() == TIMING_KEEP {
            self.ready_samples.pop_front();
        }
        self.ready_samples.push_back(timing.entry_ms());
    }

    /// 이번 실행의 진입 시간 통계(p50·p95).
    pub fn entry_stats(&self) -> Option<Stats> {
        timing::stats(&self.ready_samples.iter().copied().collect::<Vec<_>>())
    }

    /// 다른 모드로 전환할 때 호출하는 조용한 종료(보류 핀을 표시하지 않는다).
    pub(crate) fn end_capture_quiet(&mut self) {
        self.end_capture_internal(false);
    }

    /// 모드 끝(Esc·우클릭·같은 키·잠금). 정지 이미지는 어댑터가 버린다.
    pub fn end_capture(&mut self) {
        self.end_capture_internal(true);
    }

    fn end_capture_internal(&mut self, flush_pins: bool) {
        self.cancel_scroll_capture();
        let Mode::Capture { session, .. } = self.mode else { return };
        self.cap.synthetic_monitors.clear();
        let return_target = self.cap.return_target.take();
        self.ports.overlay.hide(session);
        // 녹화 중이면 녹화 상태로 돌아간다(녹화는 캡처와 겹칠 수 있음)
        self.transition_to_rest(crate::mode_coordinator::ModeTransitionOpts::mode_only());
        self.cap.delay_capture = false;
        self.snapshot = None;
        self.end_selection();
        self.after_capture_end();
        // UI가 알리기 전에 끝났어도 네이티브 정지 화면·커서 모니터 준비 시간은 남긴다
        if let Some(p) = self.pending.take() {
            let mut timing = p.timing;
            if timing.ready_ms.is_none() {
                timing.ready_ms = p.cursor_ready_ms.or(p.all_ready_ms);
            }
            if timing.frame_ms.is_some() || timing.ready_ms.is_some() {
                self.record_timing(&timing);
            }
        }
        self.island(IslandEvent::new(IslandKind::End, ""));
        if let Some(target) = return_target {
            if flush_pins {
                self.resume_capture_return_target(target);
            } else {
                self.discard_capture_return_target(target);
            }
        }
        if flush_pins && matches!(self.mode, Mode::Idle | Mode::Recording { .. }) {
            self.flush_deferred_pins();
        }
        self.emit_state();
    }

    pub(crate) fn resume_capture_return_target(&mut self, target: crate::capture::CaptureReturnTarget) {
        match target {
            crate::capture::CaptureReturnTarget::LiveZoom => self.resume_zoom_from_capture(),
            crate::capture::CaptureReturnTarget::Draw(sus) => self.resume_draw_from_capture(*sus),
        }
    }

    pub(crate) fn discard_capture_return_target(&mut self, target: crate::capture::CaptureReturnTarget) {
        match target {
            crate::capture::CaptureReturnTarget::LiveZoom => {
                self.end_suspended_zoom(false);
            }
            crate::capture::CaptureReturnTarget::Draw(sus) => {
                self.stash_suspended_draw_kept(&sus);
                if sus.session.zoom_linked {
                    self.end_suspended_zoom(false);
                }
            }
        }
    }

    /// 잠금·절전이면 모드를 끝내고, 배치가 바뀌었거나 깨어나면 오버레이를 다시 맞춘다(R-SYS-3, 02 §7).
    pub fn on_system_event(&mut self, ev: SystemEvent) {
        self.draw_on_system_event(ev);
        self.zoom_system_event(ev);
        // 잠금·절전·화면 구성 변경 뒤의 프리뷰 카드·[판서로]·되살리기는 쓸 수 없다 — 쥐어 둔 범위·프레임을 놓는다
        if matches!(ev, SystemEvent::Lock | SystemEvent::Suspend | SystemEvent::DisplayChange) {
            if let Some(target) = self.cap.return_target.take() {
                self.discard_capture_return_target(target);
            }
            if let Some((_, target)) = self.cap.deferred_return_for_save_as.take() {
                self.discard_capture_return_target(target);
            }
            self.dismiss_capture_toast();
            self.clear_recent();
            self.cap.handoff = None;
            self.clear_discarded_capture();
        }
        // 단계 6: 잠금·절전·모니터 해제 → 녹화 자동 중지·저장(05 §8). 배치를 다시 맞추기 전에 본다
        self.record_on_system_event(ev);
        match ev {
            SystemEvent::Lock | SystemEvent::Suspend => {
                self.cancel_delay_quiet();
                self.cap.pin_epoch += 1;
                self.cap.pin_read_inflight = None;
                self.end_capture_quiet();
            }
            SystemEvent::DisplayChange => {
                self.overlay_epoch += 1;
                // 스크롤 캡처는 이어 붙인 부분까지 결과로 낸다(배치가 바뀌어도 이미 찍은 픽셀은 맞다)
                self.interrupt_scroll_capture();
                if matches!(self.mode, Mode::Capture { .. }) {
                    self.end_capture();
                    self.island(IslandEvent::new(IslandKind::Info, self.t("island.capture.displayChanged")));
                }
                self.prepare_overlays();
                let layout = self.ports.monitors.layout();
                self.ports.pins.rescue(&layout);
            }
            SystemEvent::Unlock | SystemEvent::Resume => {
                self.secure_notified = false;
                // 깨어난 뒤에는 지문이 같아도 창을 다시 맞춘다(투명도·위치 재지정, R-SYS-6)
                self.prepared = None;
                self.prepare_overlays();
                self.flush_deferred_pins();
            }
            SystemEvent::ThemeChange | SystemEvent::TrayAppearanceChange => self.emit_state(),
        }
    }

    // ───────────── 설정 ─────────────

    fn apply_setting_in_memory_effects(&mut self, path: &str) {
        if path == "topmost.border" {
            self.update_border_style();
        }
        if path.starts_with("pin.") {
            self.on_pin_style_settings_changed();
        }
        if path == "keyboard.fkeyVerified" {
            let kenv = self.keyboard_env.clone();
            self.sync_keyboard_from_env(kenv);
        }
        if path == "zoom.cursorStyle" || path == "zoom.minimap" {
            self.emit_zoom();
        }
        if path == "zoom.shareCompat" {
            self.on_zoom_share_compat_changed();
        }
        if path == "capture.historyMax" {
            let max = self.settings.get("capture.historyMax").and_then(|v| v.as_u64()).unwrap_or(20) as usize;
            if self.cap.ranges.entries.len() > max {
                self.cap.ranges.entries.truncate(max);
                if self.ensure_settings_persisted() {
                    if let Ok(v) = serde_json::to_value(&self.cap.ranges) {
                        self.ports.store.save_section_async("history", v, None);
                    }
                }
            }
        }
        if path == "general.lang" {
            self.emit_zoom();
            self.refresh_active_island();
        }
    }

    /// 바뀐 키(값 경로·`shortcuts.<id>`)마다 이 요청의 개정을 남긴다.
    fn mark_changed_keys(&mut self, keys: &[String], rev: u64) {
        for key in keys {
            self.setting_key_rev.insert(key.clone(), rev);
        }
    }

    /// 1단계(잠금 안): 설정을 검증·메모리에 반영하고 단조 `settings_revision`을 발급해 워커 저장을 예약한다.
    pub fn begin_update_setting_with_ack(&mut self, path: &str, value: &Value, ack: StoreAck) -> SettingUpdateStep {
        let lang = self.lang();
        let prev = match self.settings.set_for(path, value, self.platform, lang) {
            Ok(prev) => prev,
            Err(e) => {
                return SettingUpdateStep::Done(Box::new(UpdateResult {
                    ok: false,
                    error: Some(e.message(lang)),
                    state: self.state(),
                }));
            }
        };
        if prev == *self.settings.get(path).unwrap_or(&Value::Null) {
            return SettingUpdateStep::Done(Box::new(UpdateResult {
                ok: true,
                error: None,
                state: self.state(),
            }));
        }
        // 시작 마법사 창이 떠 있는 동안 설정을 바꾸면 마법사를 본 것으로 확정한다(같은 저장에 함께 실린다).
        if self.wizard_session_active && !path.starts_with("onboarding.") {
            let _ = self.apply_seen_fields(lang);
        }
        self.settings_revision += 1;
        let rev = self.settings_revision;
        self.setting_key_rev.insert(path.to_string(), rev);
        if !path.starts_with("onboarding.") {
            // 저장을 기다리기 전에 넣는다 — 대기 중 Ctrl+Z가 이전 변경을 되돌리지 않게.
            self.push_history(rev, Undo::Setting { path: path.to_string(), prev: prev.clone() });
        }
        let pending = PendingSettingUpdate {
            path: path.to_string(),
            prev,
            rev,
        };
        if self.readonly {
            return SettingUpdateStep::Done(Box::new(self.finish_update_setting(pending, Ok(()))));
        }
        self.enqueue_settings_save(Some(ack));
        SettingUpdateStep::Pending(pending)
    }

    /// 2단계(잠금 안): 저장 워커 응답을 반영한다(실패 시 동일 키 최신 여부에 따라 롤백·UI 알림).
    pub fn finish_update_setting(&mut self, pending: PendingSettingUpdate, write_res: Result<(), StoreError>) -> UpdateResult {
        let _inflight = self.inflight_guard(&[pending.rev]);
        let lang = self.lang();
        if let Err(err) = write_res {
            if !pending.path.starts_with("onboarding.") {
                self.drop_history(pending.rev);
            }
            // 같은 키를 그 뒤에 또 바꿨으면 되돌리지 않는다. 되돌릴 값은 직전 메모리 값이 아니라
            // 마지막으로 디스크에 성공한 값이다 — 연속 실패가 한 번도 저장되지 않은 값을 남기지 않게.
            let prev = pending.prev.clone();
            let restored = self.restore_failed_keys(std::slice::from_ref(&pending.path), pending.rev, &|_| Some(prev.clone()));
            self.after_bulk_restore(&restored);
            self.resave_settings();
            self.save_error_island();
            return UpdateResult {
                ok: false,
                error: Some(err.message(lang)),
                state: self.emit_and_return_state(),
            };
        }
        self.apply_setting_in_memory_effects(&pending.path);
        self.track(
            crate::ports::TelemetryEvent::activity("settings_action", Some("system_ui"))
                .prop("action", "updated")
                .prop("setting_key", pending.path.as_str()),
        );
        UpdateResult {
            ok: true,
            error: None,
            state: self.emit_and_return_state(),
        }
    }

    /// 바꾸는 순간 바로 반영(R-SET-0). 검증 실패·저장 실패면 값은 그대로.
    pub fn update_setting(&mut self, path: &str, value: &Value) -> UpdateResult {
        let lang = self.lang();
        let prev = match self.settings.set_for(path, value, self.platform, lang) {
            Ok(prev) => prev,
            Err(e) => return UpdateResult { ok: false, error: Some(e.message(lang)), state: self.state() },
        };
        if prev == *self.settings.get(path).unwrap_or(&Value::Null) {
            return UpdateResult { ok: true, error: None, state: self.state() };
        }
        if self.wizard_session_active && !path.starts_with("onboarding.") {
            let _ = self.apply_seen_fields(lang);
        }
        if let Err(f) = self.save() {
            let _ = self.settings.set_for(path, &prev, self.platform, lang);
            self.island(IslandEvent::new(IslandKind::Problem, self.t("island.capture.saveError")));
            return UpdateResult { ok: false, error: Some(f.reason), state: self.state() };
        }
        let rev = self.settings_revision;
        self.setting_key_rev.insert(path.to_string(), rev);
        if !path.starts_with("onboarding.") {
            self.push_history(rev, Undo::Setting { path: path.to_string(), prev });
        }
        self.apply_setting_in_memory_effects(path);
        self.track(
            crate::ports::TelemetryEvent::activity("settings_action", Some("system_ui"))
                .prop("action", "updated")
                .prop("setting_key", path),
        );
        UpdateResult { ok: true, error: None, state: self.emit_and_return_state() }
    }

    /// 설정 창을 열 때·닫을 때 — 되돌리기 기록은 "이번에 연 동안"만(05 §1).
    pub fn begin_settings_session(&mut self) {
        self.poll_store_recovery();
        self.history.clear();
        self.dropped_history.clear();
        self.offered.clear();
        // 대체 앱·권한·마이크는 탐지 일꾼이 잠금 밖에서 다시 읽고, 바뀌면 상태를 다시 보낸다.
        self.request_env_refresh(crate::ports::EnvRefresh::Full);
        self.emit_state();
    }

    pub fn can_undo(&self) -> bool {
        !self.history.is_empty()
    }

    /// 1단계(잠금 안): 실행 취소를 메모리에 적용하고 워커 저장을 예약한다.
    pub fn begin_undo_with_ack(&mut self, ack: StoreAck) -> UndoStep {
        let Some((entry_rev, entry)) = self.history.pop() else {
            return UndoStep::Done(Box::new(UpdateResult {
                ok: false,
                error: None,
                state: self.state(),
            }));
        };
        let prev_snapshot = self.settings.clone();
        self.revert(entry.clone());
        self.settings_revision += 1;
        let rev = self.settings_revision;
        let changed = changed_keys(&prev_snapshot, &self.settings);
        self.mark_changed_keys(&changed, rev);
        let pending = PendingUndo {
            entry,
            entry_rev,
            prev_snapshot,
            changed,
            rev,
        };
        if self.readonly {
            return UndoStep::Done(Box::new(self.finish_undo(pending, Ok(()))));
        }
        self.enqueue_settings_save(Some(ack));
        UndoStep::Pending(pending)
    }

    /// 2단계(잠금 안): 실행 취소 저장 결과 또는 실패 롤백을 반영한다.
    pub fn finish_undo(&mut self, pending: PendingUndo, write_res: Result<(), StoreError>) -> UpdateResult {
        let _inflight = self.inflight_guard(&[pending.rev]);
        let lang = self.lang();
        match write_res {
            Ok(()) => {
                self.track(
                    crate::ports::TelemetryEvent::activity("settings_action", Some("system_ui"))
                        .prop("action", "undo"),
                );
                UpdateResult {
                    ok: true,
                    error: None,
                    state: self.emit_and_return_state(),
                }
            }
            Err(err) => {
                // 되돌리기가 바꾼 키 가운데 그 뒤로 아무도 안 바꾼 것만 마지막 디스크 값으로. 기록은 제자리로.
                let prev = &pending.prev_snapshot;
                let restored = self.restore_failed_keys(&pending.changed, pending.rev, &|k| settings_key_value(prev, k));
                self.after_bulk_restore(&restored);
                if !self.dropped_history.remove(&pending.entry_rev) {
                    self.push_history(pending.entry_rev, pending.entry);
                }
                self.resave_settings();
                self.save_error_island();
                UpdateResult {
                    ok: false,
                    error: Some(err.message(lang)),
                    state: self.emit_and_return_state(),
                }
            }
        }
    }

    /// 마지막 변경 되돌리기(설정 창 Ctrl+Z · 섬 [되돌리기]).
    pub fn undo(&mut self) -> UpdateResult {
        let Some((entry_rev, entry)) = self.history.pop() else {
            return UpdateResult { ok: false, error: None, state: self.state() };
        };
        let current = self.settings.clone();
        self.revert(entry.clone());
        let saved = self.save();
        if saved.is_err() {
            self.revert(Undo::Whole(Box::new(current)));
            self.push_history(entry_rev, entry);
        } else {
            let changed = changed_keys(&current, &self.settings);
            let rev = self.settings_revision;
            self.mark_changed_keys(&changed, rev);
            self.track(
                crate::ports::TelemetryEvent::activity("settings_action", Some("system_ui"))
                    .prop("action", "undo"),
            );
        }
        UpdateResult { ok: saved.is_ok(), error: saved.err().map(|f| f.reason), state: self.emit_and_return_state() }
    }

    fn revert(&mut self, entry: Undo) {
        let lang = self.lang();
        match entry {
            Undo::Setting { path, prev } => {
                let _ = self.settings.set_for(&path, &prev, self.platform, lang);
                if path == "topmost.border" {
                    self.update_border_style();
                } else if path.starts_with("pin.") {
                    self.on_pin_style_settings_changed();
                } else if path == "zoom.cursorStyle" || path == "zoom.minimap" {
                    self.emit_zoom();
                } else if path == "zoom.shareCompat" {
                    self.on_zoom_share_compat_changed();
                } else if path == "keyboard.fkeyVerified" {
                    let kenv = self.keyboard_env.clone();
                    self.sync_keyboard_from_env(kenv);
                } else if path == "general.lang" {
                    self.emit_zoom();
                    self.refresh_active_island();
                }
            }
            Undo::Shortcut { id, prev } => {
                self.restore_shortcut(&id, &prev);
                self.refresh_cancel_esc_and_island();
            }
            Undo::Batch(list) => {
                for entry in &list {
                    if let Undo::Shortcut { id, prev } = entry {
                        if let Some(accel) = self.registered.remove(id) {
                            self.ports.hotkeys.unregister(&accel);
                        }
                        self.settings.shortcuts.insert(id.clone(), prev.clone());
                    }
                }
                for e in list.into_iter().rev() {
                    self.revert(e);
                }
            }
            Undo::Whole(prev) => {
                let mut next = *prev;
                next.preserve_internal_runtime_from(&self.settings);
                self.settings = next;
                let kenv = self.keyboard_env.clone();
                self.sync_keyboard_from_env(kenv);
                self.reregister_all();
            }
        }
    }

    /// 등록을 모두 풀고 지금 설정으로 다시(가져오기·모두 처음으로·통째 되돌리기).
    fn reregister_all(&mut self) {
        self.cancel_delay_quiet();
        self.update_border_style();
        self.on_pin_style_settings_changed();
        self.on_zoom_share_compat_changed();
        self.emit_zoom();
        let all: Vec<String> = std::mem::take(&mut self.registered).into_values().collect();
        for accel in all {
            self.ports.hotkeys.unregister(&accel);
        }
        self.failures.clear();
        self.offered.clear();
        // 녹화 중이면 녹화가 끝날 때 다시 등록한다
        if !self.capturing_keys {
            self.start();
        }
    }

    // ───────────── 내보내기 · 가져오기 · 모두 처음으로 (05 §1) ─────────────

    /// 내보낼 파일 내용(설정만, 기록·로그 제외).
    pub fn export_file(&self) -> Value {
        settings::export_file(&self.settings)
    }

    fn read_import(&self, file: &Value) -> Result<(Settings, Vec<String>), String> {
        let lang = self.lang();
        let data = settings::migrate(file).map_err(|e| e.message(lang))?;
        Ok(Settings::from_import_data_for(&data, self.platform, lang))
    }

    pub fn is_readonly(&self) -> bool {
        self.readonly
    }

    pub fn has_active_session_or_recording(&self) -> bool {
        // 스크롤 캡처·지연 촬영은 모드가 Idle인 채 커서·휠·취소 키를 쥐고 있다 — 업데이트 재시작이 끼어들면 안 된다
        self.mode != Mode::Idle || self.recording_busy() || self.cap.scroll.is_some() || self.rec.delay.is_some()
    }

    /// 업데이트 적용 직전 실행 실패 시 해제했던 전역 단축키와 훅 상태를 복원한다(`B-18`).
    pub fn restore_hotkeys(&mut self) {
        self.reregister_all();
    }

    /// 무엇이 바뀌는지만 본다(취소하면 변경 0, 내부 업데이트 운영 키 제외).
    pub fn preview_import(&self, file: &Value) -> ImportPreview {
        match self.read_import(file) {
            Ok((next, warnings)) => ImportPreview { ok: true, error: None, changes: self.settings.diff_user_settings(&next), warnings },
            Err(e) => ImportPreview { ok: false, error: Some(e), changes: vec![], warnings: vec![] },
        }
    }

    /// 1단계(잠금 안): 가져올 설정을 메모리에 반영하고 워커 저장을 예약한다.
    pub fn begin_apply_import_with_ack(&mut self, file: &Value, ack: StoreAck) -> ApplyImportStep {
        let (mut next, _) = match self.read_import(file) {
            Ok(x) => x,
            Err(e) => {
                return ApplyImportStep::Done(Box::new(UpdateResult {
                    ok: false,
                    error: Some(e),
                    state: self.state(),
                }));
            }
        };
        next.preserve_internal_runtime_from(&self.settings);
        next.preserve_export_excluded_from(&self.settings);
        let prev_settings = std::mem::replace(&mut self.settings, next);
        self.touch_all_user_keys();
        self.settings_revision += 1;
        let rev = self.settings_revision;
        let changed = changed_keys(&prev_settings, &self.settings);
        self.mark_changed_keys(&changed, rev);
        self.push_history(rev, Undo::Whole(Box::new(prev_settings.clone())));
        let pending = PendingApplyImport { prev_settings, changed, rev };
        if self.readonly {
            return ApplyImportStep::Done(Box::new(self.finish_apply_import(pending, Ok(()))));
        }
        self.enqueue_settings_save(Some(ack));
        ApplyImportStep::Pending(pending)
    }

    /// 2단계(잠금 안): 가져오기 저장 결과 또는 실패 롤백을 반영한다.
    pub fn finish_apply_import(&mut self, pending: PendingApplyImport, write_res: Result<(), StoreError>) -> UpdateResult {
        let _inflight = self.inflight_guard(&[pending.rev]);
        let lang = self.lang();
        if let Err(err) = write_res {
            // 통째로 덮지 않는다 — 가져오기가 바꾼 키 가운데 그 뒤로 아무도 안 바꾼 것만 마지막 디스크 값으로.
            // 내부 업데이트 키는 처음부터 보존했으므로 건드리지 않는다.
            self.drop_history(pending.rev);
            let prev = &pending.prev_settings;
            let restored = self.restore_failed_keys(&pending.changed, pending.rev, &|k| settings_key_value(prev, k));
            self.after_bulk_restore(&restored);
            self.resave_settings();
            self.save_error_island();
            return UpdateResult {
                ok: false,
                error: Some(err.message(lang)),
                state: self.emit_and_return_state(),
            };
        }
        let kenv = self.keyboard_env.clone();
        self.sync_keyboard_from_env(kenv);
        self.reregister_all();
        self.mark_window_key_notice_switched_if_needed();
        self.mark_defaults_notice_switched_if_needed();
        let bad = self.failures.len();
        let text = if bad == 0 {
            self.t("island.settings.imported")
        } else {
            self.tp("island.settings.importedWithConflicts", bad as u64)
        };
        self.island(IslandEvent::new(IslandKind::Result, text).undo_button_for(self.lang()));
        self.track(
            crate::ports::TelemetryEvent::activity("settings_action", Some("system_ui"))
                .prop("action", "import"),
        );
        UpdateResult {
            ok: true,
            error: None,
            state: self.emit_and_return_state(),
        }
    }

    /// [가져오기]를 누르면 한 번에 반영(되돌리기 기록 1건). 겹친 단축키 줄만 실패로 남는다(05 §11-11).
    pub fn apply_import(&mut self, file: &Value) -> UpdateResult {
        let (mut next, _) = match self.read_import(file) {
            Ok(x) => x,
            Err(e) => return UpdateResult { ok: false, error: Some(e), state: self.state() },
        };
        next.preserve_internal_runtime_from(&self.settings);
        next.preserve_export_excluded_from(&self.settings);
        let prev = std::mem::replace(&mut self.settings, next);
        self.touch_all_user_keys();
        if let Err(f) = self.save() {
            self.settings = prev;
            self.island(IslandEvent::new(IslandKind::Problem, self.t("island.capture.saveError")));
            return UpdateResult { ok: false, error: Some(f.reason), state: self.state() };
        }
        let rev = self.settings_revision;
        let changed = changed_keys(&prev, &self.settings);
        self.mark_changed_keys(&changed, rev);
        self.push_history(rev, Undo::Whole(Box::new(prev)));
        let kenv = self.keyboard_env.clone();
        self.sync_keyboard_from_env(kenv);
        self.reregister_all();
        self.mark_window_key_notice_switched_if_needed();
        self.mark_defaults_notice_switched_if_needed();
        let bad = self.failures.len();
        let text = if bad == 0 {
            self.t("island.settings.imported")
        } else {
            self.tp("island.settings.importedWithConflicts", bad as u64)
        };
        self.island(IslandEvent::new(IslandKind::Result, text).undo_button_for(self.lang()));
        self.track(
            crate::ports::TelemetryEvent::activity("settings_action", Some("system_ui"))
                .prop("action", "import"),
        );
        UpdateResult { ok: true, error: None, state: self.emit_and_return_state() }
    }

    /// 1단계(잠금 안): 모두 초기화를 메모리에 반영하고 워커 저장을 예약한다.
    pub fn begin_reset_all_with_ack(&mut self, ack: StoreAck) -> ResetAllStep {
        let onboarding = self.settings.get("onboarding.done").cloned();
        let onboarding_state = self.settings.str("onboarding.state").to_string();
        let mut next = Settings::defaults(self.platform);
        next.preserve_internal_runtime_from(&self.settings);
        let prev_settings = std::mem::replace(&mut self.settings, next);
        self.touch_all_user_keys();
        let onboarding_val = match onboarding {
            Some(Value::Bool(true)) => Value::Bool(true),
            _ if onboarding_state != "pending" || !self.is_first_run() => Value::Bool(true),
            Some(v) => v,
            None => Value::Bool(false),
        };
        let _ = self
            .settings
            .set_for("onboarding.done", &onboarding_val, self.platform, self.lang());
        // 기다리던 시작 마법사를 '모두 처음으로'로 정리했으면 닫은 것으로 남긴다(다음 실행에 다시 뜨지 않게).
        if onboarding_state == "pending" && onboarding_val == Value::Bool(true) {
            let _ = self
                .settings
                .set_for("onboarding.state", &serde_json::json!("dismissed"), self.platform, self.lang());
        }
        self.settings_revision += 1;
        let rev = self.settings_revision;
        let changed = changed_keys(&prev_settings, &self.settings);
        self.mark_changed_keys(&changed, rev);
        // 초기화는 되돌리기 기록을 비운다 — 대기 중 Ctrl+Z가 초기화 이전 기록을 꺼내지 않게 지금 치워 두고 실패하면 되살린다.
        let stashed_history = std::mem::take(&mut self.history);
        let pending = PendingResetAll {
            prev_settings,
            changed,
            stashed_history,
            rev,
        };
        if self.readonly {
            return ResetAllStep::Done(Box::new(self.finish_reset_all(pending, Ok(()))));
        }
        self.enqueue_settings_save(Some(ack));
        ResetAllStep::Pending(pending)
    }

    /// 2단계(잠금 안): 모두 초기화 저장 결과 또는 실패 롤백을 반영한다.
    pub fn finish_reset_all(&mut self, pending: PendingResetAll, write_res: Result<(), StoreError>) -> InkState {
        let _inflight = self.inflight_guard(&[pending.rev]);
        if write_res.is_err() {
            // 그 사이 다른 키 변경·내부 업데이트 키를 지우지 않게 초기화가 바꾼 키만 마지막 디스크 값으로.
            let prev = &pending.prev_settings;
            let restored = self.restore_failed_keys(&pending.changed, pending.rev, &|k| settings_key_value(prev, k));
            self.after_bulk_restore(&restored);
            let mut stashed = pending.stashed_history;
            let dropped = std::mem::take(&mut self.dropped_history);
            stashed.retain(|(rev, _)| !dropped.contains(rev));
            self.dropped_history = dropped.into_iter().filter(|rev| !stashed.iter().any(|(r, _)| r == rev)).collect();
            let newer = std::mem::replace(&mut self.history, stashed);
            for (rev, entry) in newer {
                self.push_history(rev, entry);
            }
            self.resave_settings();
            self.save_error_island();
            return self.emit_and_return_state();
        }
        self.clear_kept_ink();
        let kenv = self.keyboard_env.clone();
        self.sync_keyboard_from_env(kenv);
        self.reregister_all();
        self.mark_window_key_notice_switched_if_needed();
        self.mark_defaults_notice_switched_if_needed();
        self.island(IslandEvent::new(IslandKind::Result, self.t("island.settings.reset")));
        self.track(
            crate::ports::TelemetryEvent::activity("settings_action", Some("system_ui"))
                .prop("action", "reset_all"),
        );
        self.emit_and_return_state()
    }

    /// 모두 처음으로(확인 시트 뒤). 첫 실행 안내·업데이트 내부 상태(`lastReleaseSeq`·`inflight`·`snooze` 등)는 보존한다.
    pub fn reset_all(&mut self) -> InkState {
        let onboarding = self.settings.get("onboarding.done").cloned();
        let onboarding_state = self.settings.str("onboarding.state").to_string();
        let mut next = Settings::defaults(self.platform);
        next.preserve_internal_runtime_from(&self.settings);
        let prev = std::mem::replace(&mut self.settings, next);
        self.touch_all_user_keys();
        let onboarding_val = match onboarding {
            Some(Value::Bool(true)) => Value::Bool(true),
            _ if onboarding_state != "pending" || !self.is_first_run() => Value::Bool(true),
            Some(v) => v,
            None => Value::Bool(false),
        };
        let _ = self.settings.set_for("onboarding.done", &onboarding_val, self.platform, self.lang());
        if onboarding_state == "pending" && onboarding_val == Value::Bool(true) {
            let _ = self.settings.set_for("onboarding.state", &serde_json::json!("dismissed"), self.platform, self.lang());
        }
        if self.save().is_err() {
            self.settings = prev;
            self.island(IslandEvent::new(IslandKind::Problem, self.t("island.capture.saveError")));
            return self.state();
        }
        let rev = self.settings_revision;
        let changed = changed_keys(&prev, &self.settings);
        self.mark_changed_keys(&changed, rev);
        self.history.clear();
        self.clear_kept_ink();
        let kenv = self.keyboard_env.clone();
        self.sync_keyboard_from_env(kenv);
        self.reregister_all();
        self.mark_window_key_notice_switched_if_needed();
        self.mark_defaults_notice_switched_if_needed();
        self.island(IslandEvent::new(IslandKind::Result, self.t("island.settings.reset")));
        self.track(
            crate::ports::TelemetryEvent::activity("settings_action", Some("system_ui"))
                .prop("action", "reset_all"),
        );
        self.emit_and_return_state()
    }

    // ───────────── 내부 ─────────────

    pub fn store_path(&self) -> String {
        self.ports.store.location().path
    }

    /// 지금까지 접수한 설정·기록 쓰기가 디스크에 반영될 때까지(상한 있음) 기다린다. 저장 워커는 계속 돈다 —
    /// 설정 폴더 열기·업데이트 전 백업처럼 파일을 바로 읽어야 할 때 쓴다. 종료 때 워커를 멈추는 것은 `StoreHandle::flush_and_join`.
    pub fn flush_store(&mut self) {
        if let Err(e) = self.ports.store.flush() {
            log::warn!("settings store flush failed: {e}");
        }
    }

    fn save(&mut self) -> Result<(), Failure> {
        self.settings_revision += 1;
        if self.readonly {
            return Ok(());
        }
        let lang = self.lang();
        self.persist_settings_now()
            .map_err(|e| Failure { kind: FailureKind::Message(e.message(lang)), reason: e.message(lang), owner: None })
    }

    /// 지금 메모리 설정을 저장한다. 저장 워커면 접수만 하고 돌아온다 — 디스크 쓰기가 실패하면 워커가 그 섹션을
    /// 밀린 것으로 남겨 다시 쓴다. 동기 저장소면 바로 쓰고 성공 시 디스크 기준값을 갱신한다.
    pub(crate) fn persist_settings_now(&mut self) -> Result<(), crate::ports::StoreError> {
        if self.ports.store.is_async_worker() {
            self.enqueue_settings_save(None);
            return Ok(());
        }
        self.ports.store.save_section("settings", &self.settings.to_data())?;
        self.settings_persisted = true;
        note_durable(&self.durable, self.settings_revision, self.settings.clone());
        Ok(())
    }

    /// 실행 취소 기록(`history`)을 건드리지 않고 내부 불리언 설정만 갱신·저장한다.
    pub(crate) fn set_internal_bool_setting(&mut self, path: &str, value: bool) {
        let val = Value::Bool(value);
        if self.settings.get(path) == Some(&val) {
            return;
        }
        let lang = self.lang();
        if self.settings.set_for(path, &val, self.platform, lang).is_ok() {
            if let Err(f) = self.save() {
                log::warn!("internal setting save failed ({path}): {}", f.reason);
            }
        }
    }

    /// 설정 구역 쓰기를 예약한다(개정 = 지금 `settings_revision`). 쓰기가 성공하면 저장 워커 스레드에서 바로
    /// 그 스냅숏을 "마지막으로 디스크에 성공한 값"으로 남겨 실패 롤백 기준으로 쓴다.
    pub(crate) fn enqueue_settings_save(&mut self, ack: Option<StoreAck>) {
        let rev = self.settings_revision;
        if ack.is_some() {
            self.track_inflight(rev);
        }
        let snapshot = self.settings.clone();
        let data = snapshot.to_data();
        let durable = Arc::clone(&self.durable);
        // 설정 구역 쓰기를 접수했다 — 창 배치·범위 기록이 설정 구역보다 먼저 디스크에 가지 않는다(저장소가 순서를 지킨다).
        self.settings_persisted = true;
        // 디스크에 들어간 때(실패 뒤 다시 쓰기로 들어가도) 그 스냅숏을 롤백 기준으로 남긴다.
        let on_persisted: PersistHook = Box::new(move || note_durable(&durable, rev, snapshot));
        // 완료를 기다리는 요청은 실패하면 호출자가 되돌리고 다시 저장한다 — 저장소가 실패한 값을 따로 다시 쓰면 안 된다.
        let caller_rolls_back = ack.is_some();
        self.ports.store.save_section_with("settings", data, SaveRequest { ack, on_persisted: Some(on_persisted), caller_rolls_back });
    }

    /// 쓰기 실패를 처리한 뒤 조건 없이 지금 메모리 스냅숏을 다시 저장한다(비대기).
    /// 롤백한 값과 그 사이 다른 변경·내부 기록이 함께 디스크로 가 메모리와 디스크가 다시 같아진다.
    pub(crate) fn resave_settings(&mut self) {
        if self.readonly {
            return;
        }
        self.settings_revision += 1;
        self.enqueue_settings_save(None);
    }

    /// ack 쓰기 요청이 완료를 기다리기 시작함(그보다 앞선 기준 스냅숏을 지우지 않게).
    fn track_inflight(&self, rev: u64) {
        lock_durable(&self.durable).inflight.insert(rev);
    }

    /// ack 쓰기 요청의 완료 처리(`finish_*`)가 끝날 때 대기 표시를 지운다 — 롤백 기준을 다 쓴 뒤에 지워지게 가드로.
    pub(crate) fn inflight_guard(&self, revs: &[u64]) -> InflightGuard {
        InflightGuard { cell: Arc::clone(&self.durable), revs: revs.to_vec() }
    }

    /// 쓰기에 실패한 요청(`rev`)이 바꾼 키 가운데 아직 그 요청의 개정인 것만, 그 요청보다 앞서 디스크에 성공한
    /// 마지막 값(모르면 `fallback`)으로 되돌린다. 그 사이 다른 요청이 같은 키를 바꿨으면 건드리지 않는다.
    /// 단축키는 OS 등록도 맞춘다. 되돌린 키 목록을 돌려준다.
    pub(crate) fn restore_failed_keys(&mut self, keys: &[String], rev: u64, fallback: &dyn Fn(&str) -> Option<Value>) -> Vec<String> {
        let mut restored = Vec::new();
        let mut shortcut_targets = Vec::new();
        for key in keys {
            if self.setting_key_rev.get(key) != Some(&rev) {
                continue;
            }
            let durable = lock_durable(&self.durable).value_before(rev, key);
            let Some(target) = durable.or_else(|| fallback(key)) else {
                continue;
            };
            match key.strip_prefix("shortcuts.") {
                Some(id) => shortcut_targets.push((id.to_string(), target.as_str().unwrap_or_default().to_string())),
                None => {
                    self.settings.values.insert(key.clone(), target);
                }
            }
            restored.push(key.clone());
        }
        if !shortcut_targets.is_empty() {
            let kept = self.restore_shortcut_set(&shortcut_targets);
            if !kept.is_empty() {
                restored.retain(|k| !kept.iter().any(|id| k.strip_prefix("shortcuts.") == Some(id.as_str())));
                self.island(IslandEvent::new(IslandKind::Problem, self.t("island.settings.shortcutKeptOnConflict")));
                self.kept_conflict_island = true;
            }
        }
        if !restored.is_empty() {
            self.settings_revision += 1;
            let now = self.settings_revision;
            for key in &restored {
                self.setting_key_rev.insert(key.clone(), now);
            }
        }
        restored
    }

    /// 여러 단축키를 한꺼번에 되돌린다 — 바뀌는 칸의 등록을 먼저 모두 풀고 다시 등록해 맞바꾼 키도 서로 막지 않는다.
    /// 이미 같은 키로 등록돼 있는 칸은 건드리지 않는다. 되돌릴 키를 그사이 다른 칸(함께 되돌리는 칸 제외)이 쓰고 있으면
    /// 되돌리지 않고 지금 값을 둔다 — 두 칸이 같은 키를 가지면 다음 실행에서 둘 다 등록에 실패한다. 그런 칸 목록을 돌려준다.
    fn restore_shortcut_set(&mut self, targets: &[(String, String)]) -> Vec<String> {
        let restoring: BTreeSet<&str> = targets.iter().map(|(id, _)| id.as_str()).collect();
        let mut kept = Vec::new();
        let mut need = Vec::new();
        for (id, combo) in targets {
            let taken = !combo.is_empty()
                && self
                    .settings
                    .shortcuts
                    .iter()
                    .any(|(other, c)| other != id && !restoring.contains(other.as_str()) && c == combo);
            if taken {
                kept.push(id.clone());
                continue;
            }
            self.settings.shortcuts.insert(id.clone(), combo.clone());
            self.offered.remove(id);
            let want = if combo.is_empty() { None } else { to_accelerator(combo, self.platform) };
            if want.is_some() && self.registered.get(id) == want.as_ref() && !self.failures.contains_key(id) {
                continue;
            }
            if let Some(old) = self.registered.remove(id) {
                self.ports.hotkeys.unregister(&old);
            }
            need.push((id.clone(), combo.clone()));
        }
        for (id, combo) in need {
            let _ = self.register_slot(&id, &combo);
        }
        kept
    }

    /// 키 여러 개를 되돌린 뒤 메모리 효과(테두리·고정 스타일·확대·언어·기능 키)와 단축키 섬을 다시 맞춘다.
    fn after_bulk_restore(&mut self, restored: &[String]) {
        let mut any_shortcut = false;
        for key in restored {
            if key.starts_with("shortcuts.") {
                any_shortcut = true;
            } else {
                self.apply_setting_in_memory_effects(key);
            }
        }
        if any_shortcut {
            self.refresh_cancel_esc_and_island();
        }
    }

    /// 사용자 명령이 설정 전체(모두 처음으로·가져오기)를 대상으로 삼았음을 남긴다 — 내부 운영·시작 마법사 키를 뺀
    /// 모든 값과 단축키. 값이 그대로인 키도 포함한다(회복 때 그 선택이 디스크 값보다 앞서게).
    fn touch_all_user_keys(&mut self) {
        let values: Vec<String> = self.settings.values.keys().filter(|k| !settings::is_internal_runtime_key(k)).cloned().collect();
        let shortcuts: Vec<String> = self.settings.shortcuts.keys().map(|id| shortcut_key(id)).collect();
        self.session_touched.extend(values);
        self.session_touched.extend(shortcuts);
    }

    /// 저장 실패 뒤 안내. 롤백에서 '지금 키를 그대로 두었다'를 방금 띄웠으면 그 안내(더 구체적인 이유)를 남긴다.
    pub fn save_error_island(&mut self) {
        if std::mem::take(&mut self.kept_conflict_island) {
            return;
        }
        self.island(IslandEvent::new(IslandKind::Problem, self.t("island.capture.saveError")));
    }

    /// 되돌리기 기록을 개정 순서대로 넣는다(보통은 맨 뒤).
    pub(crate) fn push_history(&mut self, rev: u64, entry: Undo) {
        let pos = self.history.partition_point(|(r, _)| *r <= rev);
        self.history.insert(pos, (rev, entry));
    }

    /// 저장에 실패한 요청의 되돌리기 기록을 뺀다. 이미 되돌리기로 꺼내져 있으면 그 되돌리기가 실패해도
    /// 다시 넣지 않게 표시해 둔다.
    fn drop_history(&mut self, rev: u64) {
        if let Some(pos) = self.history.iter().position(|(r, _)| *r == rev) {
            let (_, dropped) = self.history.remove(pos);
            // 실패한 변경이 바꾼 키의 원래 값을 같은 키의 다음 기록으로 넘긴다 — 그 기록을 되돌리면 실패 전 값으로 간다.
            for (key, prev) in undo_prevs(&dropped) {
                if let Some((_, later)) = self.history[pos..].iter_mut().find(|(_, e)| undo_touches(e, &key)) {
                    set_undo_prev(later, &key, &prev);
                }
            }
        } else {
            self.dropped_history.insert(rev);
        }
    }

    /// 시작 읽기 I/O 오류로 읽기 전용이던 저장소가 원본을 다시 읽었으면 설정을 다시 싣고 쓰기 가능으로 돌아간다.
    /// 주기 틱·설정 창 열기 때 부른다. 읽기 전용 동안 메모리에서만 바꾼 사용자 설정은 디스크 값으로 대신한다.
    pub fn poll_store_recovery(&mut self) {
        if !self.store_recovering {
            return;
        }
        // 회복 표시를 먼저 읽는다. 저장소는 파일을 내려놓은 뒤에 표시를 끄므로, 꺼진 표시를 봤다면 파일은 이미 있다.
        // 순서가 거꾸로면 '파일 없음'을 본 직후 표시가 꺼져 회복을 놓치고 그 실행 내내 읽기 전용으로 남는다.
        let still_recovering = self.ports.store.recovering();
        let Some(loaded) = self.ports.store.take_recovered() else {
            if !still_recovering {
                self.store_recovering = false;
            }
            return;
        };
        self.store_recovering = false;
        if self.ports.store.location().read_only {
            return;
        }
        self.readonly = false;
        self.notices.retain(|n| {
            !matches!(n, StartupNotice::ReadOnlyDir)
                && !matches!(n, StartupNotice::KeyOrText(k) if k == crate::ports::STORE_NOTICE_READ_IO)
        });
        let base = self.recovery_base.take();
        let before = self.settings.clone();
        let mut save_window = None;
        let file = loaded.file.as_ref();
        if let Some(file) = file {
            // 경고·검증 문구는 시작 로드와 같이 파일의 언어로 만든다.
            let file_lang = peek_lang(file);
            match settings::migrate(file) {
                Ok(data) => {
                    let (mut next, warnings) = Settings::from_data_for(&data, self.platform, file_lang);
                    for w in warnings {
                        log::warn!("recovered settings field: {w}");
                    }
                    // 시작 마법사 상태는 디스크 값을 기준으로 정리한다 — 잠김 동안 메모리에 둔 대체 값(완료 처리)이
                    // 디스크의 '기다림'을 덮으면 새 사용자에게 마법사가 다시는 뜨지 않는다. 이번 실행은 계속 조용히 둔다.
                    normalize_onboarding_from_disk(&data, &mut next, self.platform, file_lang);
                    settings::migrate_share_compat_default_v2(&data, &mut next, self.platform, file_lang);
                    settings::init_window_key_notice(&data, &mut next, self.platform, self.readonly, file_lang);
                    settings::init_defaults_v2_notice(&data, &mut next, self.platform, self.readonly, file_lang);
                    // 다시 저장이 실패하면 시작 때 대체 값이 아니라 지금 디스크 값으로 되돌린다.
                    *lock_durable(&self.durable) = DurableSettings::initial(self.settings_revision, next.clone());
                    // 읽기 전용인 동안 사용자가 손댄 설정·단축키는 지킨다(손대지 않은 키는 디스크 값). 읽기 전용 중에는
                    // 저장이 일어나지 않아 롤백도 없으므로 손댄 키 기록에는 사용자 명령만 남는다.
                    let touched: BTreeSet<&String> = self.setting_key_rev.keys().chain(self.session_touched.iter()).collect();
                    overlay_session_changes(&mut next, &self.settings, touched.into_iter());
                    if next.shortcut("window") != "F2" && matches!(next.str("keyboard.windowKeyNotice"), "pending" | "asked") {
                        let _ = next.set_for("keyboard.windowKeyNotice", &Value::String("switched".into()), self.platform, file_lang);
                    }
                    if matches!(next.str(settings::DEFAULTS_V2_NOTICE_KEY), "pending" | "asked")
                        && settings::defaults_v2_changes(&next, self.platform).is_empty()
                    {
                        let _ = next.set_for(settings::DEFAULTS_V2_NOTICE_KEY, &Value::String("switched".into()), self.platform, file_lang);
                    }
                    self.settings = next;
                    self.settings_persisted = file.pointer("/sections/settings").is_some();
                }
                Err(e) => log::warn!("recovered settings unreadable, keeping memory values: {e:?}"),
            }
        }
        // 다시 읽은 파일이 없어도(잠긴 사이 지워짐) 이번 실행의 범위 기록·창 배치는 디스크로 옮긴다.
        let disk_ranges = file
            .and_then(|f| f.pointer("/sections/history/data"))
            .and_then(|v| serde_json::from_value::<ink_domain::history::History>(v.clone()).ok())
            .unwrap_or_default();
        let max = self.settings.get("capture.historyMax").and_then(|v| v.as_u64()).unwrap_or(20) as usize;
        let ranges = match base.as_ref() {
            Some(base) => merge_session_ranges(&disk_ranges, &self.cap.ranges, &base.ranges, max),
            None => disk_ranges.clone(),
        };
        let save_history = ranges != disk_ranges;
        self.cap.ranges = ranges;
        let disk_window = window_layout::parse_window_section(file);
        let window_changed = std::mem::take(&mut self.window_saved_in_session);
        *self.window_persist.lock().unwrap_or_else(|e| e.into_inner()) = WindowPersist {
            persisted: disk_window.settings.clone(),
            ..WindowPersist::default()
        };
        if window_changed && self.window_layout.settings != disk_window.settings {
            save_window = self.window_layout.settings.clone();
        } else {
            self.window_layout = disk_window;
        }
        self.history.clear();
        self.dropped_history.clear();
        // 이제 디스크 값으로 돈다 — 보류했던 OS 효과를 지금 설정에 맞추게 알린다.
        self.io_fallback_start = false;
        self.runtime_resync = true;
        let kenv = self.keyboard_env.clone();
        self.sync_keyboard_from_env(kenv);
        self.reregister_all();
        // 백업·처음 값과 디스크 값이 다른 키의 메모리 효과(떠 있는 섬의 언어 등)를 지금 값으로 맞춘다.
        let changed = changed_keys(&before, &self.settings);
        self.after_bulk_restore(&changed);
        // 설정 구역을 먼저 다시 쓰고(디스크 = 메모리), 합친 범위 기록·이번 실행 창 배치를 뒤따라 쓴다.
        self.resave_settings();
        if save_history {
            if let Ok(v) = serde_json::to_value(&self.cap.ranges) {
                self.ports.store.save_section_async("history", v, None);
            }
        }
        if let Some(layout) = save_window {
            let _ = self.save_settings_window_layout(layout);
        }
        match loaded.notice {
            // 다시 읽은 원본이 손상이라 백업에서 되살렸거나 처음 값으로 시작했으면 그 안내를 알림 목록과 섬에 싣는다.
            Some(notice) => {
                let notice = StartupNotice::KeyOrText(notice);
                let text = notice.render(self.lang());
                self.notices.push(notice);
                self.island(IslandEvent::new(IslandKind::Problem, text));
            }
            None => self.island(IslandEvent::new(IslandKind::Result, self.t("island.settings.storeRecovered"))),
        }
        self.emit_state();
    }

    /// 녹화 마무리 예약과 모드·오버레이·핀 정리를 시작한다. 비동기 워커가 돌고 있으면 대기 핸들을 반환한다.
    pub fn begin_shutdown(&mut self) -> Option<crate::record::RecordWaiter> {
        if self.shutting_down {
            return self.record_waiter();
        }
        self.shutting_down = true;
        self.stop_recording();
        self.cancel_scroll_capture();
        self.end_zoom();
        self.end_draw_for_switch();
        self.end_capture_quiet();
        self.cancel_delay_quiet();
        self.clear_discarded_capture();
        self.flush_deferred_pins();
        self.unpin_all(false);
        self.record_waiter()
    }

    /// 사용자 종료가 녹화 마무리 대기를 넘겨 보류되었을 때 다시 종료를 시도할 수 있도록 잠금을 해제한다.
    pub fn cancel_shutdown(&mut self) {
        self.shutting_down = false;
    }

    /// 비동기 녹화 마무리 결과를 반영한 뒤 전역 단축키를 모두 해제한다.
    pub fn complete_shutdown(&mut self) {
        self.poll_record_worker();
        for accel in std::mem::take(&mut self.registered).into_values() {
            self.ports.hotkeys.unregister(&accel);
        }
    }

    /// 종료 시 녹화 파일 마무리 대기 상한. 전체 종료 상한(5초) 안에서 설정 flush 시간을 남긴다.
    pub const SHUTDOWN_RECORD_WAIT: std::time::Duration = std::time::Duration::from_millis(3_000);

    /// 녹화 파일부터 닫은 뒤 화면 모드와 임시·전역 단축키를 한 번만 정리한다.
    pub fn shutdown(&mut self) {
        self.shutdown_with_budget(Self::SHUTDOWN_RECORD_WAIT);
    }

    /// 지정한 녹화 마무리 대기 상한 안에서 종료 정리를 수행한다(`Starting -> Started -> StopAndKeep` 연쇄 포함).
    pub fn shutdown_with_budget(&mut self, record_wait: std::time::Duration) {
        let deadline = std::time::Instant::now() + record_wait;
        if let Some(waiter) = self.begin_shutdown() {
            let _ = waiter.wait_timeout(record_wait);
        }
        loop {
            self.poll_record_worker();
            let Some(waiter) = self.record_waiter() else {
                break;
            };
            let Some(rem) = deadline.checked_duration_since(std::time::Instant::now()) else {
                break;
            };
            if rem.is_zero() || !waiter.wait_timeout(rem) {
                break;
            }
        }
        self.complete_shutdown();
    }

    pub fn set_tick_waker(&mut self, wake: std::sync::mpsc::SyncSender<()>) {
        self.rec.set_tick_waker(wake.clone());
        self.tick_wake = Some(wake);
    }

    pub(crate) fn wake_ticker(&self) {
        if let Some(wake) = &self.tick_wake {
            let _ = wake.try_send(());
        }
    }

    pub(crate) fn emit_and_return_state(&self) -> InkState {
        self.wake_ticker();
        let state = self.state();
        self.ports.notifier.state(&state);
        state
    }

    pub fn emit_state(&self) {
        self.wake_ticker();
        self.ports.notifier.state(&self.state());
    }

    pub fn island(&self, e: IslandEvent) {
        self.wake_ticker();
        self.ports.notifier.island(&e);
    }
}

impl Drop for InkService {
    fn drop(&mut self) {
        self.cancel_scroll_capture();
        self.release_delay_esc();
    }
}
