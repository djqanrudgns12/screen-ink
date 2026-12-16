//! F1 고르기·결과(단계 3): 오버레이 입력 → 고르기 상태 기계 → 강조(네이티브)·보기(UI) → 복사·저장·기록.
//!
//! 근거는 정지 순간 스냅숏(W) + 자식 창(H, 창마다 한 번) + UIA 색인(A, 일꾼 스레드 — 기다리지 않음) +
//! 이미지(V, 배경 전처리)에서 모아 `recog::build_chain`으로 합친다. 커서가 움직일 때 다른 앱에 묻지 않는다.

use crate::pending::PendingOp;
use crate::ports::{ClipboardPinRead, ElementSource, Frame, MonitorProbe, PinOpenKind, PinOpenSpec, PinReadTicket, Ports, VisionSource, WindowCatalog};
use crate::service::InkService;
use crate::state::{
    CaptureGestureContext, CaptureToastEvent, CaptureToastKind, CaptureToastSource, CaptureView, IslandEvent, IslandKind, OverlayMonitor, OverlaySession,
};
use ink_domain::geometry::{LogicalPoint, LogicalRect, Monitor, PhysPoint, PhysRect};
use ink_domain::history::{History, HistoryEntry};
use ink_domain::image::{self, FrameRef};
use ink_domain::magnet::Edges;
use ink_domain::mode::Mode;
use ink_domain::naming;
use ink_domain::pin as pin_math;
use ink_domain::output::{ImageFormat, ImageQuality, OutputChoice, OutputProfile, SaveImageOpts, SaveImageOverride, ScaleMode};
use ink_domain::recog::{build_chain_with, metrics_of, Evidence, Node, RecogMetrics};
use ink_domain::modekeys::CaptureKeys;
use ink_domain::selection::{Button, Command, Context, Effect, Input, Key, Phase, Selector};
use ink_domain::settings::ExcludedApp;
use ink_domain::snapshot::{CaptureKind, RawWindow, SelfDomNode, Snapshot, SurfaceSnapshot};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashMap, VecDeque};
use std::sync::Arc;
use std::time::Instant;

/// 단일 표면(A-1) 활성화 여부를 설정(`capture.singleSurface`)과 환경 변수로 결정한다.
/// `SCREEN_INK_LEGACY_FREEZE=1` 또는 `SCREEN_INK_CAPTURE_RENDERER=legacy`면 즉시 레거시 경로로 롤백한다.
pub fn resolve_single_surface(setting: bool) -> bool {
    if std::env::var("SCREEN_INK_LEGACY_FREEZE").is_ok_and(|v| v == "1") {
        return false;
    }
    match std::env::var("SCREEN_INK_CAPTURE_RENDERER").as_deref() {
        Ok("legacy") => false,
        Ok("single") => true,
        _ => setting,
    }
}

/// 이동 배치 안의 단일 포인터 표본(coalesced 포함).
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MoveSample {
    pub x: i32,
    pub y: i32,
    #[serde(default)]
    pub alt: Option<bool>,
    #[serde(default)]
    pub shift: Option<bool>,
    #[serde(default)]
    pub seq: Option<u64>,
}

/// `M-CAP-SYNC` 개인정보 0 구간 히스토그램 요약(좌표·창 제목·이미지 없음).
#[derive(Clone, Debug, Default, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CaptureSyncMetrics {
    #[serde(default)]
    pub samples: usize,
    #[serde(default)]
    pub p50_ms: f64,
    #[serde(default)]
    pub p95_ms: f64,
    #[serde(default)]
    pub max_ms: f64,
    #[serde(default)]
    pub rtt_p50_ms: f64,
    #[serde(default)]
    pub rtt_p95_ms: f64,
    #[serde(default)]
    pub remote_p50_ms: f64,
    #[serde(default)]
    pub remote_p95_ms: f64,
    #[serde(default)]
    pub coalesced_samples: u64,
    #[serde(default)]
    pub batches_sent: u64,
    #[serde(default)]
    pub stale_seq_discarded: u64,
    #[serde(default)]
    pub reconcile_count: u64,
    #[serde(default)]
    pub channel_events: u64,
    #[serde(default)]
    pub event_to_next_raf_p50_ms: f64,
    #[serde(default)]
    pub event_to_next_raf_p95_ms: f64,
    #[serde(default)]
    pub jank_ratio: f64,
    #[serde(default)]
    pub render_task_p95_ms: f64,
}

/// 느린 앱 문턱(R-CAP-15): 하위 트리 색인이 이 시간을 2번 넘으면 그 앱은 창 단위로만.
/// 색인은 일꾼 스레드라 화면은 기다리지 않는다 — 문턱은 "강조가 늦게 바뀌어 튀어 보이는" 앱을 거른다.
/// Windows 실기 릴리스 실측(2026-11-26): Chrome·Electron 앱 80~210 ms → 2.4배 여유.
const SLOW_INDEX_MS: f64 = 500.0;

/// 창마다 연속인 IPC 순번과 같은 누름에서 나온 입력들의 세션 내 공통 키.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CaptureInputOrder {
    pub session: u64,
    pub monitor_id: u32,
    pub serial: u64,
    pub press_id: Option<u64>,
}

const CAPTURE_INPUT_GRACE_MS: u64 = 200;
const MAX_PENDING_INPUTS: usize = 128;

struct OrderedInput {
    deadline_ms: u64,
    takeover: bool,
    order: CaptureInputOrder,
    input: Box<dyn FnOnce(&InkService) -> CaptureInput + Send>,
    applied: Box<dyn FnOnce(Option<u64>) + Send>,
}

#[derive(Default)]
struct CaptureInbox {
    applied: HashMap<u32, u64>,
    pending: VecDeque<OrderedInput>,
    owner: Option<CaptureInputOrder>,
    owner_active_ms: u64,
    ended_press: HashMap<u32, u64>,
    timer_running: bool,
    cancelling_owner: bool,
    // 놓기 뒤에도 확정 방송이 어느 누름의 결과인지 보존한다.
    press_id: Option<u64>,
}

impl CaptureInbox {
    fn press_ended(&self, order: CaptureInputOrder) -> bool {
        order.press_id.zip(self.ended_press.get(&order.monitor_id))
            .is_some_and(|(press, ended)| press <= *ended)
    }

    fn finish_owner(&mut self) {
        if let Some(owner) = self.owner.take() {
            if let Some(press) = owner.press_id {
                self.ended_press.insert(owner.monitor_id, press);
            }
        }
    }

    fn acknowledge_discard(&mut self, order: CaptureInputOrder) {
        let last = self.applied.entry(order.monitor_id).or_default();
        if last.checked_add(1) == Some(order.serial) { *last = order.serial; }
    }

    // 각 창의 가장 이른 순번부터 복구한다. 먼저 도착한 놓기가 자기 누름을 앞지를 수 없다.
    fn next_timeout(&self) -> Option<(u64, usize)> {
        let mut heads = HashMap::<u32, usize>::new();
        for (i, entry) in self.pending.iter().enumerate() {
            let head = heads.entry(entry.order.monitor_id).or_insert(i);
            if entry.order.serial < self.pending[*head].order.serial { *head = i; }
        }
        heads.into_values().map(|i| {
            let entry = &self.pending[i];
            let competing = self.owner.is_some_and(|owner| owner.monitor_id != entry.order.monitor_id);
            let deadline = if self.press_ended(entry.order) {
                0
            } else if competing && entry.takeover {
                entry.deadline_ms.max(self.owner_active_ms.saturating_add(CAPTURE_INPUT_GRACE_MS))
            } else {
                entry.deadline_ms
            };
            (deadline, i)
        }).min()
    }

    fn pop_ready(&mut self) -> Option<OrderedInput> {
        let index = self.pending.iter().position(|item| {
            let order = item.order;
            self.owner.is_none_or(|owner| owner.monitor_id == order.monitor_id)
                && Some(order.serial) == self.applied.get(&order.monitor_id).copied().unwrap_or(0).checked_add(1)
        })?;
        let item = self.pending.remove(index)?;
        self.applied.insert(item.order.monitor_id, item.order.serial);
        Some(item)
    }

    fn discard_through(&mut self, monitor_id: u32, serial: u64) {
        let last = self.applied.entry(monitor_id).or_default();
        *last = (*last).max(serial);
        for entry in std::mem::take(&mut self.pending) {
            if entry.order.monitor_id == monitor_id && entry.order.serial <= serial {
                (entry.applied)(None);
            } else {
                self.pending.push_back(entry);
            }
        }
    }

    fn first_serial(&self, monitor_id: u32) -> Option<u64> {
        self.pending.iter().filter(|p| p.order.monitor_id == monitor_id).map(|p| p.order.serial).min()
    }
}

/// 오버레이가 넘기는 입력(packages/ink-client CaptureInput).
#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum CaptureInput {
    MagnifierReady { session: u64, #[serde(rename = "monitorId")] monitor_id: u32, ready: bool },
    Move { x: i32, y: i32 },
    FinishCustom { session: u64, points: Vec<PhysPoint> },
    /// 순서 보존 포인터 이동 묶음(coalesced 표본 전체).
    MoveBatch {
        #[serde(default)]
        session: Option<u64>,
        #[serde(default, rename = "gestureId")]
        gesture_id: Option<u64>,
        #[serde(default)]
        samples: Vec<MoveSample>,
    },
    Wheel { dy: i32 },
    Down { x: i32, y: i32, #[serde(default)] button: u8 },
    /// 제스처 순서·Alt·Shift 스냅숏을 포함한 누름 장벽.
    GestureDown {
        x: i32,
        y: i32,
        #[serde(default)]
        button: u8,
        #[serde(default)]
        alt: Option<bool>,
        #[serde(default)]
        shift: Option<bool>,
        #[serde(default)]
        seq: Option<u64>,
        #[serde(default, rename = "gestureId")]
        gesture_id: Option<u64>,
    },
    Up { x: i32, y: i32, #[serde(default)] button: u8 },
    /// 대기 이동 꼬리를 원자적으로 소비하는 놓기 장벽.
    GestureUp {
        x: i32,
        y: i32,
        #[serde(default)]
        button: u8,
        #[serde(default)]
        alt: Option<bool>,
        #[serde(default)]
        shift: Option<bool>,
        #[serde(default)]
        seq: Option<u64>,
        #[serde(default, rename = "gestureId")]
        gesture_id: Option<u64>,
        #[serde(default, rename = "tailMoves")]
        tail_moves: Vec<MoveSample>,
    },
    /// 드래그·조정 중 Alt 수식키 전환 장벽.
    Alt {
        down: bool,
        #[serde(default)]
        seq: Option<u64>,
        #[serde(default, rename = "gestureId")]
        gesture_id: Option<u64>,
    },
    /// 드래그·조정 중 Shift 수식키 전환 장벽(코너 비율 고정).
    Shift {
        down: bool,
        #[serde(default)]
        seq: Option<u64>,
        #[serde(default, rename = "gestureId")]
        gesture_id: Option<u64>,
    },
    /// 포인터 취소·캡처 상실 시 제스처 안전 정리.
    CancelGesture {
        #[serde(default, rename = "gestureId")]
        gesture_id: Option<u64>,
    },
    /// 단일 표면 WebView 실제 rAF 적용 완료 시각 보고(진짜 W20 끝점).
    SceneApplied {
        session: u64,
        #[serde(rename = "monitorId")]
        monitor_id: u32,
        seq: u64,
        kind: String,
    },
    /// `M-CAP-SYNC` 개인정보 0 구간 히스토그램 요약.
    SyncMetrics {
        session: u64,
        #[serde(rename = "monitorId")]
        monitor_id: u32,
        summary: CaptureSyncMetrics,
    },
    Dblclick { x: i32, y: i32 },
    Key { key: String, code: String, #[serde(default)] ctrl: bool, #[serde(default)] shift: bool, #[serde(default)] alt: bool, #[serde(default)] meta: bool },
    /// 선택 툴바 단추(R-CAP-27): "copy" | "save" | "quickSave" | "cancel"
    Command { name: String },
    /// 선택 툴바 `[저장 ▾]` 일회성 포맷·화질·배율 지정 저장(`R-OUT-7`, `B-07`).
    SaveWith { opts: SaveImageOverride },
    /// 선택 툴바 `[저장]` 메뉴의 `다른 이름으로 저장…`: 주석까지 합성한 뒤 OS 저장 대화상자를 연다.
    SaveAs,
    /// 세션 단위 주석 도구 선택/해제(모든 오버레이 창 동기화).
    AnnotTool { tool: Option<String> },
    /// 세션 단위 주석 실행 취소·다시 실행 요청("undo" | "redo").
    AnnotHistory { dir: String },
    /// 모니터 창 주석 스택 깊이 동기화.
    AnnotHistorySync {
        #[serde(rename = "monitorId")]
        monitor_id: u32,
        #[serde(rename = "undoDepth")]
        undo_depth: u32,
        #[serde(rename = "redoDepth")]
        redo_depth: u32,
    },
}

impl CaptureInput {
    /// 사람이 오버레이에서 한 조작(포인터·키·명령)인지. 화면이 자동으로 보내는 준비·계측·동기화 알림은 아니다.
    /// 첫 장면 감시는 이것이 한 번이라도 오면 창이 살아 있다고 보고 캡처를 닫지 않는다.
    pub fn is_user_action(&self) -> bool {
        // 새 입력을 더하면 여기서 사람 조작인지 정한다(빠짐없는 match).
        match self {
            CaptureInput::Move { .. }
            | CaptureInput::MoveBatch { .. }
            | CaptureInput::FinishCustom { .. }
            | CaptureInput::Wheel { .. }
            | CaptureInput::Down { .. }
            | CaptureInput::GestureDown { .. }
            | CaptureInput::Up { .. }
            | CaptureInput::GestureUp { .. }
            | CaptureInput::Alt { .. }
            | CaptureInput::Shift { .. }
            | CaptureInput::Dblclick { .. }
            | CaptureInput::Key { .. }
            | CaptureInput::Command { .. }
            | CaptureInput::SaveWith { .. }
            | CaptureInput::SaveAs
            | CaptureInput::AnnotTool { .. }
            | CaptureInput::AnnotHistory { .. } => true,
            CaptureInput::MagnifierReady { .. }
            | CaptureInput::CancelGesture { .. }
            | CaptureInput::SceneApplied { .. }
            | CaptureInput::SyncMetrics { .. }
            | CaptureInput::AnnotHistorySync { .. } => false,
        }
    }
}

fn normalize_annot_tool(tool: Option<String>) -> Option<String> {
    match tool.as_deref() {
        Some("line" | "rect" | "ellipse" | "arrow" | "pen" | "marker" | "mosaic" | "text" | "eraser" | "select" | "element") => tool,
        _ => None,
    }
}

impl From<CaptureInput> for Input {
    fn from(i: CaptureInput) -> Input {
        let btn = |b: u8| if b == 2 { Button::Right } else { Button::Left };
        match i {
            CaptureInput::Move { x, y } => Input::Move(PhysPoint { x, y }),
            CaptureInput::MoveBatch { samples, .. } => {
                samples.last().map_or(Input::Key(Key::default()), |s| Input::MoveWithMods { point: PhysPoint { x: s.x, y: s.y }, alt: s.alt, shift: s.shift })
            }
            CaptureInput::Wheel { dy } => Input::Wheel(dy.signum()),
            CaptureInput::Down { x, y, button } => Input::Down(PhysPoint { x, y }, btn(button)),
            CaptureInput::GestureDown { x, y, button, alt, shift, .. } => {
                Input::DownWithMods { point: PhysPoint { x, y }, button: btn(button), alt, shift }
            }
            CaptureInput::Up { x, y, button } => Input::Up(PhysPoint { x, y }, btn(button)),
            CaptureInput::GestureUp { x, y, button, alt, shift, .. } => Input::UpWithMods { point: PhysPoint { x, y }, button: btn(button), alt, shift },
            CaptureInput::Alt { down, .. } => Input::Alt(down),
            CaptureInput::Shift { down, .. } => Input::Shift(down),
            CaptureInput::Dblclick { x, y } => Input::DoubleClick(PhysPoint { x, y }),
            CaptureInput::Key { key, code, ctrl, shift, alt, meta } => Input::Key(Key { key, code, ctrl, shift, alt, meta }),
            CaptureInput::Command { name } => match name.as_str() {
                "copy" => Input::Command(Command::Copy),
                "pin" => Input::Command(Command::Pin),
                "save" => Input::Command(Command::Save),
                "quickSave" => Input::Command(Command::QuickSave),
                // 모르는 단추는 취소로 바꾸지 않는다 — 아무 일도 없게(빈 키)
                "cancel" => Input::Command(Command::Cancel),
                _ => Input::Key(Key::default()),
            },
            CaptureInput::FinishCustom { .. }
            | CaptureInput::MagnifierReady { .. }
            | CaptureInput::CancelGesture { .. }
            | CaptureInput::SceneApplied { .. }
            | CaptureInput::SyncMetrics { .. }
            | CaptureInput::SaveWith { .. }
            | CaptureInput::SaveAs
            | CaptureInput::AnnotTool { .. }
            | CaptureInput::AnnotHistory { .. }
            | CaptureInput::AnnotHistorySync { .. } => Input::Key(Key::default()),
        }
    }
}

/// 다른 이름으로 저장 대화상자 한 건: 그림·옵션 스냅숏 티켓, 기본 파일 이름, 시작 폴더 후보(앞이 우선).
/// 후보의 존재 여부는 어댑터가 메인 스레드 밖에서 확인한다(끊긴 네트워크 드라이브·OS 보호 폴더).
#[derive(Clone, Debug)]
pub struct SaveAsRequest {
    pub ticket: ImageSaveTicket,
    pub file_name: String,
    pub candidates: Vec<String>,
}

/// 다른 위치 저장 대화상자가 열린 동안 후속 캡처가 와도 원래 선택한 화면을 저장하도록 보관하는 스냅샷.
#[derive(Clone)]
pub struct PendingSaveAs {
    pub folder: String,
    pub file_name: String,
    pub(crate) capture: LastCapture,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SaveTicketKind {
    InitialCapture,
    ToastSave,
    SaveAs,
    Pin,
}

#[derive(Clone, Debug)]
pub struct ImageSaveTicket {
    pub req_seq: u64,
    pub capture_id: u64,
    pub pin_id: Option<u64>,
    pub kind: SaveTicketKind,
    pub folder: String,
    pub stem: String,
    pub date_dir: Option<String>,
    pub w: u32,
    pub h: u32,
    pub bgra: Arc<Vec<u8>>,
    pub app: Option<String>,
    pub hex: Option<String>,
    pub thumb_url: Option<String>,
    pub occluded_included: bool,
    pub monitor_id: Option<u32>,
    pub opts: SaveImageOpts,
    pub source: CaptureToastSource,
    pub target_folder: String,
    pub can_draw: bool,
    pub copied: bool,
    pub is_toast_trigger: bool,
    pub expected_toast_id: Option<u64>,
    /// 자동 저장이면 일련번호 사양 — 저장 워커가 잠금 밖에서 같은 이름 파일을 건너뛰어 `stem`을 정한다.
    /// [다른 위치…] 저장처럼 이름이 정해진 티켓은 `None`.
    pub seq: Option<SaveSeqSpec>,
    /// CC-BY 요소가 포함된 경우 PNG `iTXt` XMP에 기록할 출처 요약(일반 캡처는 `None`).
    pub attribution: Option<String>,
}

impl ImageSaveTicket {
    /// `seq`가 있으면 `exists(파일 이름)`가 거짓인 첫 번호로 `stem`을 다시 정하고 고른 번호를 `seq.start_n`에 남긴다.
    /// 저장 워커가 파일을 쓰기 직전에(같은 순번 경합을 막는 이름 잠금 안에서) 부른다.
    pub fn resolve_seq(&mut self, exists: impl Fn(&str) -> bool) {
        if let Some(spec) = self.seq.as_mut() {
            let (stem, n) = spec.resolve(exists);
            spec.start_n = n;
            self.stem = stem;
        }
    }
}

/// 자동 저장 이름의 일련번호를 잠금 밖에서 정하기 위한 사양. 메인은 오늘 다음 번호(`start_n`)만 예약하고,
/// 같은 이름 파일이 이미 있으면 저장 워커가 `start_n`부터 최대 1,000번 건너뛴다. 고른 번호는 완료 때 오늘 순번에 반영한다.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SaveSeqSpec {
    pub template: String,
    pub base: naming::NameContext,
    pub start_n: u32,
    pub ext: String,
}

impl SaveSeqSpec {
    /// `exists(파일 이름)`가 거짓인 첫 번호와 그 번호의 파일 이름 줄기.
    pub fn resolve(&self, exists: impl Fn(&str) -> bool) -> (String, u32) {
        let n = first_free_seq(&self.template, &self.base, &self.ext, self.start_n, exists);
        let mut ctx = self.base.clone();
        ctx.n = n;
        (naming::render(&self.template, &ctx).unwrap_or_else(|_| "Shookshok".into()), n)
    }

    pub(crate) fn day(&self) -> (u16, u8, u8) {
        (self.base.year, self.base.month, self.base.day)
    }
}

/// `start_n`(최소 1)부터 `{n}` 자리에 넣어 본 파일 이름이 없는 첫 번호. 1,000번 안에 못 찾으면 `start_n`.
/// `{n}`이 없는 템플릿은 확인 없이 `start_n`.
pub(crate) fn first_free_seq(template: &str, base: &naming::NameContext, ext: &str, start_n: u32, exists: impl Fn(&str) -> bool) -> u32 {
    let first = start_n.max(1);
    if !template.contains("{n}") {
        return first;
    }
    let mut ctx = base.clone();
    for offset in 0..1_000u32 {
        let candidate = first.saturating_add(offset);
        ctx.n = candidate;
        let Ok(stem) = naming::render(template, &ctx) else {
            return candidate;
        };
        if !exists(&format!("{stem}.{ext}")) {
            return candidate;
        }
    }
    first
}

/// 마지막 결과(프리뷰 카드 [저장]·[다른 위치…]·[복사]·[HEX 복사]가 모드 밖에서 쓴다).
#[derive(Clone)]
pub(crate) struct LastCapture {
    pub id: u64,
    pub w: u32,
    pub h: u32,
    pub bgra: Arc<Vec<u8>>,
    pub app: Option<String>,
    pub hex: Option<String>,
    pub source: CaptureToastSource,
    pub target_folder: String,
    pub saved_path: Option<String>,
    pub saved_name: Option<String>,
    pub saved_bytes: Option<u64>,
    pub saved_format: Option<ImageFormat>,
    pub saved_width: Option<u32>,
    pub saved_height: Option<u32>,
    pub saved_quality: Option<ImageQuality>,
    pub saved_scale_mode: Option<ScaleMode>,
    pub thumb_url: Option<String>,
    pub copied: bool,
    pub occluded_included: bool,
    pub monitor_id: Option<u32>,
    pub has_alpha: bool,
    pub source_scale: f64,
    pub scale_known: bool,
    pub spans_mixed_dpi: bool,
    pub attribution: Option<String>,
    /// 파일로 저장할 때 형식·화질·해상도를 읽을 설정 묶음(캡처 종류별 「이미지 파일 저장 시」).
    pub output_profile: OutputProfile,
}

/// 결과 섬 [판서로]가 정지 프레임을 쥐고 있는 시간(B §2.3·§5 — M3 대기 메모리). 지나면 프레임만 놓고,
/// 그 뒤 [판서로]는 지금 화면을 새로 찍어 같은 배율 공식으로 연다.
pub const CAPTURE_FRAME_TTL: std::time::Duration = std::time::Duration::from_secs(30);

/// 주석이 있는 캡처를 닫기·Esc로 버린 뒤 섬 [되살리기]로 복원할 수 있는 시간(R2-UNDO-1).
pub const CAPTURE_UNDO_TTL: std::time::Duration = std::time::Duration::from_secs(5);
pub const ACTION_CAPTURE_RESTORE: &str = "capture.restore";

/// 주석이 있던 캡처를 버릴 때 5초간만 붙들어 두는 상태(R2-UNDO-1).
/// 5초가 지나거나 다른 모드가 시작되거나 시스템 사건이 오면 즉시 비워 메모리를 0으로 돌려준다.
#[derive(Clone)]
pub(crate) struct DiscardedCapture {
    pub old_session: u64,
    pub kind: CaptureKind,
    pub snapshot: Snapshot,
    pub frames: Vec<Frame>,
    pub cursor_sprite: Option<image::CursorSprite>,
    pub rect: PhysRect,
    pub annot_items: BTreeMap<u32, u32>,
    pub annot_snapshots: BTreeMap<u32, serde_json::Value>,
    pub at: Instant,
}

/// 결과 섬 [판서로](3e-handoff): 방금 고른 범위와 그 모니터 전체 정지 프레임(Arc — 복사 없음, 4K ≈ 33 MB 한 장).
/// 다음 모드 진입·잠금·화면 구성 변경이면 통째로 버리고, 30초가 지나면 프레임만 놓는다.
#[derive(Clone)]
pub(crate) struct CaptureHandoff {
    /// 고른 범위(가상 화면 물리 px)
    pub rect: PhysRect,
    /// 범위 가운데가 속한 모니터
    pub monitor_id: u32,
    pub layout_fingerprint: String,
    pub frame: Option<Frame>,
    pub at: Instant,
}

/// 텍스트 핀 본문 편집 동기화 결과(표시 본문·절단 상태).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PinTextUpdate {
    pub display: String,
    pub truncated_lines: u32,
    pub truncated_chars: bool,
    pub trimmed_bytes: bool,
}

/// 열린 핀 하나의 서비스 측 원본 레코드(SSOT).
#[derive(Clone)]
pub(crate) enum PinContent {
    Image {
        capture: Box<LastCapture>,
        has_alpha: bool,
    },
    Color(pin_math::ParsedColor),
    Text {
        full: String,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum FitStage {
    Unmeasured,
    ProvisionalFit,
    MeasuredFit,
    Fixed,
}

#[derive(Clone)]
pub(crate) struct PinRecord {
    pub content: PinContent,
    pub visible: bool,
    pub deferred_show: bool,
    pub natural_logical: (f64, f64),
    pub base_logical: (f64, f64),
    pub anchor_cursor: PhysPoint,
    pub target_monitor_id: u32,
    pub fit_stage: FitStage,
    pub theme_id: String,
    pub image_frame: String,
    pub layout_rev: u64,
}

impl PinRecord {
    fn pixel_count(&self) -> u64 {
        match &self.content {
            PinContent::Image { capture, .. } => u64::from(capture.w) * u64::from(capture.h),
            PinContent::Color(_) | PinContent::Text { .. } => 0,
        }
    }

    fn content_kind(&self) -> pin_math::PinContentKind {
        match &self.content {
            PinContent::Image { .. } => pin_math::PinContentKind::Image,
            PinContent::Color(_) => pin_math::PinContentKind::Color,
            PinContent::Text { .. } => pin_math::PinContentKind::Text,
        }
    }

    fn fit_ready(&self) -> bool {
        self.fit_stage != FitStage::Unmeasured
    }
}

/// 렌더 요청은 불변 프레임을 공유한다. 모니터의 겹침 순서도 캡처 시점 그대로다.
struct RectSource {
    frames: Vec<(PhysRect, Frame)>,
    cursor: Option<image::CursorSprite>,
    app: Option<String>,
}

impl RectSource {
    fn render(
        self,
        rect: PhysRect,
        layer: Option<&AnnotLayer>,
    ) -> (u32, u32, Vec<u8>, Option<String>) {
        let refs: Vec<_> = self
            .frames
            .iter()
            .map(|(bounds, frame)| FrameRef {
                bounds: *bounds,
                w: frame.width,
                h: frame.height,
                bgra: &frame.bgra,
            })
            .collect();
        let (w, h, mut px) = image::crop(&refs, rect);
        if let Some(c) = self.cursor.as_ref() {
            image::composite_cursor(&mut px, w, h, (rect.x, rect.y), c);
        }
        if let Some(layer) = layer {
            layer.apply(&mut px, w, h);
        }
        (w, h, px, self.app)
    }
}

pub(crate) struct PreparedRect {
    w: u32,
    h: u32,
    pixels: Vec<u8>,
    app: Option<String>,
    hex: Option<String>,
    has_alpha: bool,
    previews: crate::recent::CapturePreviews,
}

impl PreparedRect {
    pub(crate) fn new(
        (w, h, pixels, app): (u32, u32, Vec<u8>, Option<String>),
        masked: bool,
    ) -> Self {
        let (rgb, has_alpha) = if masked {
            let scan = image::scan_bgra(w, h, &pixels);
            (scan.uniform_rgb, scan.has_alpha)
        } else {
            (image::uniform_color(w, h, &pixels), false)
        };
        let hex = rgb.map(|[r, g, b]| format!("#{r:02X}{g:02X}{b:02X}"));
        let previews = crate::recent::CapturePreviews::new(w, h, &pixels);
        Self {
            w,
            h,
            pixels,
            app,
            hex,
            has_alpha,
            previews,
        }
    }
}

/// 정지 프레임을 잠금 밖에서 렌더한 뒤 메인 루프에서 결과를 반영한다.
pub struct RectRenderJob {
    pub request_id: u64,
    render: Box<dyn FnOnce() -> RectRenderCommit + Send>,
}

impl RectRenderJob {
    pub fn render(self) -> RectRenderCommit {
        (self.render)()
    }
}

pub type RectRenderCommit = Box<dyn FnOnce(&mut InkService) + Send>;

/// 작업 스레드는 바이트를 기록하고 메인 루프는 결과에 따른 상태 변경을 맡는다.
pub type ClipboardCompletion = Box<dyn FnOnce(&mut InkService, Result<(), String>) + Send>;
type ClipboardWriter = Box<dyn Fn(ClipboardJob) -> Result<(), ClipboardJob> + Send>;

enum ClipboardContent {
    Image {
        w: u32,
        h: u32,
        pixels: Arc<Vec<u8>>,
        alpha: Option<bool>,
        attribution: Option<String>,
    },
    Text(String),
}

impl ClipboardContent {
    fn image(last: &LastCapture) -> Self {
        // 외부 클립보드에서 온 핀은 알파 정보가 없을 수 있다.
        let alpha =
            (last.has_alpha || last.source != CaptureToastSource::Pin).then_some(last.has_alpha);
        Self::Image {
            w: last.w,
            h: last.h,
            pixels: last.bgra.clone(),
            alpha,
            attribution: last.attribution.clone(),
        }
    }
}

pub struct ClipboardJob {
    content: ClipboardContent,
    complete: ClipboardCompletion,
}

impl ClipboardJob {
    pub fn execute(self, clipboard: &mut dyn crate::Clipboard) -> (ClipboardCompletion, Result<(), String>) {
        let result = match self.content {
            ClipboardContent::Image { w, h, pixels, alpha, attribution } => {
                if alpha.unwrap_or_else(|| image::has_any_transparency(&pixels)) {
                    clipboard.set_image_preserving_alpha_with_xmp(w, h, &pixels, attribution.as_deref())
                } else {
                    clipboard.set_image_with_xmp(w, h, &pixels, attribution.as_deref())
                }
            }
            ClipboardContent::Text(text) => clipboard.set_text(&text),
        };
        (self.complete, result)
    }
}

#[derive(Default)]
pub struct CaptureState {
    clipboard_writer: Option<ClipboardWriter>,
    rect_request: u64,
    pending_rect: Option<u64>,
    /// 네이티브 커서 선조회를 사용하는 플랫폼 능력값(기본값은 `Platform::Win`에서 활성화, 시험에서 양쪽 경로 모두 주입 가능).
    pub(crate) native_first_move: bool,
    /// 첫 입력 전에는 네이티브 커서로 웹뷰에 아직 전달되지 않은 이동을 확인한다.
    native_move_pending: bool,
    pub(crate) single_surface: bool,
    pub(crate) delay_capture: bool,
    pub(crate) layout_version: u64,
    pub(crate) last_session: u64,
    pub(crate) gesture_seq: u64,
    inbox: CaptureInbox,
    pub(crate) last_input_seq: u64,
    pub(crate) view_seq: u64,
    pub(crate) prev_broadcast_rect: Option<PhysRect>,
    pub(crate) prev_view_sig: Option<(Phase, Option<String>, bool, bool, bool, bool)>,
    pub(crate) pending_gesture_ctx: Option<CaptureGestureContext>,
    magnifier_monitors: BTreeSet<u32>,
    magnifier_rgb: bool,
    pub(crate) selector: Option<Selector>,
    pub(crate) repeat: Option<crate::capture_extra::RepeatTarget>,
    pub(crate) scroll: Option<crate::capture_extra::ScrollSession>,
    pub(crate) frames: Vec<Frame>,
    pub(crate) children: HashMap<u64, Vec<PhysRect>>,
    pub(crate) self_surfaces: SurfaceSnapshot,
    pub(crate) self_dom: HashMap<u64, Vec<SelfDomNode>>,
    pub(crate) ranges: History,
    pub(crate) last: Option<LastCapture>,
    pub(crate) recent: crate::recent::RecentCaptures,
    /// 결과 섬 [판서로]가 쓸 범위·정지 프레임(3e-handoff)
    pub(crate) handoff: Option<CaptureHandoff>,
    /// 오늘 저장한 순번({n})
    pub(crate) save_seq: u32,
    pub(crate) save_day: (u16, u8, u8),
    /// 실행 파일 → 색인이 느렸던 횟수
    pub(crate) slow: HashMap<String, u32>,
    /// 진입 순간의 커서 모양
    pub(crate) cursor: Option<image::CursorSprite>,
    /// 마지막으로 그린 강조(바뀔 때만 진단 로그)
    pub(crate) drawn: Option<PhysRect>,
    /// 개발용: 확정할 때마다 인식 시험 사례를 쓸 폴더(`SCREEN_INK_CASE_DIR`)
    pub(crate) case_dir: Option<String>,
    /// 사례용 거르기 전 창 목록(우리 창 뺌) — 사례를 쓸 때만 채운다
    pub(crate) raw: Vec<RawWindow>,
    /// 진입 계측(08 §4.7): 첫 근거 도착·커서 이동 질의 시간 — 모드가 끝날 때 한 줄
    pub(crate) probe: EntryProbe,
    /// 캡처 핀(R-CAP-29) 및 전역 화면 고정(pin/pinToggle): id → 상태 원본(앱을 끄면 사라진다).
    pub(crate) pins: std::collections::BTreeMap<u64, PinRecord>,
    pub(crate) pin_seq: u64,
    pub(crate) pin_epoch: u64,
    pub(crate) pin_read_seq: u64,
    pub(crate) pin_read_inflight: Option<PendingOp<()>>,
    pub(crate) pin_theme_picker: pin_math::PinThemePicker,
    /// 캡처 주석(4.9): 오버레이가 알린 주석 개수·결과 부탁·지금 합칠 층
    pub(crate) annot: AnnotState,
    /// 주석이 있던 캡처를 버린 직후 5초간 되살리기용으로 붙들어 둔 상태(R2-UNDO-1)
    pub(crate) discarded: Option<DiscardedCapture>,
    /// 마지막 사슬의 판정 계측 숫자(R2-CAP-6) — 확정 때 한 줄
    pub(crate) metrics: Option<Vec<RecogMetrics>>,
    /// 우측 하단 완료 프리뷰 카드 순번·마지막 상태
    pub(crate) toast_seq: u64,
    pub(crate) last_toast: Option<CaptureToastEvent>,
    /// 현재 `last_toast`가 가리키는 캡처 ID(`B-08`: 새 캡처 시작 뒤 이전 토스트 클릭 차단).
    pub(crate) last_toast_capture_id: Option<u64>,
    /// 비동기 저장·스냅샷 경합 가드 (`B-08`, `B-15`)
    pub(crate) capture_seq: u64,
    pub(crate) save_req_seq: u64,
    pub(crate) inflight_save: Option<(u64, u64, String)>,
    pub(crate) dismissed_toast_ids: VecDeque<u64>,
    /// 툴바 `다른 이름으로 저장…`으로 확정 중인 고르기 세션 — 결과를 낼 때 지정 폴더 저장 대신 대화상자를 연다.
    pub(crate) save_as_session: Option<u64>,
    /// `F1` 종료·취소 후 자동으로 복귀할 원 모드(`Draw` / `ZoomDraw` / `Board` / `LiveZoom`)
    pub(crate) return_target: Option<CaptureReturnTarget>,
    /// `F1 → 다른 이름으로 저장…` 시 OS 대화상자가 닫힐 때까지 원 모드 복귀를 미룬 슬롯 `(capture_id, target)`
    pub(crate) deferred_return_for_save_as: Option<(u64, CaptureReturnTarget)>,
    /// 확대·칠판 합성 프레임이 들어 있는 모니터 — 하부 창·UIA·`{app}` 추출을 끈다.
    pub(crate) synthetic_monitors: BTreeSet<u32>,
}

/// `F1` 영역 캡처가 끝난 뒤 돌아갈 원 모드 상태.
pub(crate) enum CaptureReturnTarget {
    LiveZoom,
    Draw(Box<crate::draw::SuspendedDraw>),
}

/// 한 번의 고르기 동안 잰 것(08 §4.7 "첫 강조 ≤ 진입 + 30 ms", "커서 이동 질의 ≤ 5 ms").
#[derive(Default)]
pub(crate) struct EntryProbe {
    /// 단축키를 받은 순간
    pub(crate) pressed: Option<Instant>,
    /// 첫 후보 사슬의 강조를 네이티브 창에 반영한 시각.
    pub(crate) first_highlight_ms: Option<f64>,
    /// 첫 후보를 만든 이동의 처리 시작·계산 완료 시각.
    pub(crate) first_move: Option<(Instant, Instant)>,
    /// 진입 순간 커서 아래 창
    pub(crate) window: Option<u64>,
    /// 커서 자리 V 전처리가 처음 준비된 시각: (배경에서 끝난 때, 메인 스레드가 받은 때) 단축키부터 ms
    pub(crate) v_ms: Option<(f64, f64)>,
    /// 커서 아래 창 UIA 색인: (배경에서 끝난 때, 메인 스레드가 받은 때, 색인에 걸린 시간) ms
    pub(crate) a_ms: Option<(f64, f64, f64)>,
    /// 커서 이동 한 번의 질의(고르기 상태 기계 + 사슬 만들기) ms
    pub(crate) moves: Vec<f64>,
}

const MAX_PROBE_MOVES: usize = 20_000;

fn ms_since(t: Instant) -> f64 {
    t.elapsed().as_secs_f64() * 1000.0
}

impl EntryProbe {
    /// `selection probe` 한 줄(종류·시간만, 창 제목 없음).
    pub(crate) fn line(&self) -> Option<String> {
        self.pressed?;
        let moves = ink_domain::timing::stats(&self.moves)
            .map_or("moves 0".to_string(), |s| format!("moves {} p50 {:.2} p95 {:.2} max {:.2} ms", s.n, s.p50, s.p95, s.max));
        let v = self.v_ms.map_or("-".to_string(), |(bg, main)| format!("{bg:.1} (main {main:.1})"));
        let a = self.a_ms.map_or("-".to_string(), |(bg, main, took)| format!("{bg:.1} (main {main:.1}, index {took:.0})"));
        Some(format!("selection probe: V first {v} ms, A first {a} ms, {moves}"))
    }
}

impl CaptureState {
    pub fn with_ranges(ranges: History) -> Self {
        CaptureState { ranges, ..Default::default() }
    }

    pub fn with_ranges_for_platform(ranges: History, platform: ink_domain::shortcuts::Platform) -> Self {
        CaptureState {
            ranges,
            native_first_move: platform == ink_domain::shortcuts::Platform::Win,
            ..Default::default()
        }
    }
}

/// 고르기 상태 기계에 주는 바깥 사정.
struct Ctx<'a> {
    snap: &'a Snapshot,
    windows: &'a dyn WindowCatalog,
    elements: &'a dyn ElementSource,
    vision: &'a dyn VisionSource,
    monitors: &'a dyn MonitorProbe,
    children: &'a mut HashMap<u64, Vec<PhysRect>>,
    self_dom: &'a mut HashMap<u64, Vec<SelfDomNode>>,
    ranges: &'a History,
    /// 마지막 사슬의 계측 숫자(R2-CAP-6)
    metrics: &'a mut Option<Vec<RecogMetrics>>,
    /// 확대·칠판 합성 프레임 모니터 ID(하부 창/UIA 억제)
    synthetic_monitors: &'a BTreeSet<u32>,
}

impl Context for Ctx<'_> {
    fn chain_at(&mut self, p: PhysPoint, elements_on: bool) -> (Vec<Node>, Option<u64>) {
        let monitor_info = self.snap.layout.nearest(p);
        let synthetic = monitor_info.is_some_and(|m| self.synthetic_monitors.contains(&m.id));
        let w = if synthetic { None } else { self.snap.window_at(p, true) };
        let monitor = monitor_info.map(|m| m.bounds).unwrap_or_default();
        let scale = monitor_info.map(|m| m.scale).unwrap_or(1.0);
        let virt = self.snap.layout.virtual_bounds();
        let mut dom: &[SelfDomNode] = &[];
        let mut kids: &[PhysRect] = &[];
        let els = match w {
            Some(w) if w.is_self_surface => {
                // 자기 창은 UIA/MSAA/AX OS 질의 0회(교착 차단) — rAF SelfDOM + V만 사용
                if elements_on {
                    let windows = self.windows;
                    dom = self.self_dom.entry(w.handle).or_insert_with(|| windows.self_dom(w.handle, w.rect)).as_slice();
                }
                Vec::new()
            }
            Some(w) if elements_on && !w.window_only => {
                self.elements.request(w.handle, &w.exe);
                let windows = self.windows;
                kids = self.children.entry(w.handle).or_insert_with(|| windows.children(w.handle)).as_slice();
                self.elements.elements_at(w.handle, p)
            }
            _ => Vec::new(),
        };
        // 그 창보다 앞에 있는 창들(가림 인지 R2-CAP-1) — V 후보·지지율·경계 맞춤도 앞 창 경계를 쓰지 않는다(R2-CAP-2)
        let occ = w.map(|w| ink_domain::recog::occluders_of(&self.snap.windows, w.handle)).unwrap_or_default();
        let vis = if elements_on {
            self.vision.query_in_window_occluded(p, w.map(|w| w.rect), &occ)
        } else {
            Vec::new()
        };
        let vision = self.vision;
        let sup_opt = |r: PhysRect| vision.support_occluded(r, &occ);
        let snap = |r: PhysRect| vision.snap_occluded(r, &occ);
        // 그림 요소의 실제 가장자리(R2-CAP-3: 여백·그림자·둥근 모서리)
        let refine = |r: PhysRect| vision.refine_image(r);
        let ev = Evidence {
            point: p,
            window: w.map(|w| w.rect),
            children: kids,
            elements: &els,
            vision: &vis,
            monitor,
            virtual_bounds: virt,
            occluders: &occ,
            support: None,
            snap: Some(&snap),
        };
        let opts = ink_domain::recog::RecogOptions {
            refine_image: Some(&refine),
            support_opt: Some(&sup_opt),
            scale,
            window_is_tool: w.is_some_and(|w| w.tool),
            self_dom: dom,
        };
        let chain = build_chain_with(&ev, &opts);
        // 계측(R2-CAP-6, 숫자만): 확정 때 고른 단계와 함께 한 줄로 남긴다
        let metrics = self.metrics.get_or_insert_with(Vec::new);
        metrics.clear();
        metrics.extend((0..chain.len()).map(|level| metrics_of(&ev, &chain, level)));
        (chain, w.map(|w| w.handle))
    }

    fn edges(&mut self, around: PhysPoint) -> Edges {
        let mut e = Edges::default();
        let (xs, ys) = self.vision.edges_near(around);
        e.extend(
            self.snap.layout.monitors.iter().flat_map(|m| [m.bounds.x, m.bounds.right(), m.work.x, m.work.right()]).chain(xs),
            self.snap.layout.monitors.iter().flat_map(|m| [m.bounds.y, m.bounds.bottom(), m.work.y, m.work.bottom()]).chain(ys),
        );
        let synthetic = self.snap.layout.nearest(around).is_some_and(|m| self.synthetic_monitors.contains(&m.id));
        let mut spatial: Vec<PhysRect> = if synthetic {
            Vec::new()
        } else {
            self.snap.windows.iter().map(|w| w.rect).collect()
        };
        if !synthetic {
            if let Some(w) = self.snap.window_at(around, true) {
                spatial.extend(self.elements.rects(w.handle));
                if let Some(kids) = self.children.get(&w.handle) {
                    spatial.extend(kids.iter().copied());
                }
            }
        }
        e.set_rects(spatial);
        e
    }

    fn monitor_at(&self, p: PhysPoint) -> PhysRect {
        self.snap.layout.nearest(p).map(|m| m.bounds).unwrap_or_default()
    }

    fn virtual_bounds(&self) -> PhysRect {
        self.snap.layout.virtual_bounds()
    }

    fn scale_at(&self, p: PhysPoint) -> f64 {
        self.snap.layout.nearest(p).map(|m| m.scale).unwrap_or(1.0)
    }

    fn history(&self) -> Vec<PhysRect> {
        self.ranges.for_layout(&self.snap.layout.fingerprint())
    }

    fn alt_down(&self) -> bool {
        self.monitors.alt_down()
    }
}

/// 서비스 필드에서 Ctx를 만든다(필드별로 빌려 상태 기계와 함께 쓸 수 있게).
macro_rules! ctx {
    ($s:expr, $snap:expr) => {{
        let Ports { windows, elements, vision, monitors, .. } = &$s.ports;
        Ctx {
            snap: $snap,
            windows: windows.as_ref(),
            elements: elements.as_ref(),
            vision: vision.as_ref(),
            monitors: monitors.as_ref(),
            children: &mut $s.cap.children,
            self_dom: &mut $s.cap.self_dom,
            ranges: &$s.cap.ranges,
            metrics: &mut $s.cap.metrics,
            synthetic_monitors: &$s.cap.synthetic_monitors,
        }
    }};
}

impl InkService {
    pub fn set_clipboard_writer(&mut self, write: impl Fn(ClipboardJob) -> Result<(), ClipboardJob> + Send + 'static) {
        self.cap.clipboard_writer = Some(Box::new(write));
    }

    fn write_clipboard(
        &mut self,
        content: ClipboardContent,
        complete: impl FnOnce(&mut InkService, Result<(), String>) + Send + 'static,
    ) -> Result<(), String> {
        let job = ClipboardJob { content, complete: Box::new(complete) };
        let (complete, result) = if let Some(write) = &self.cap.clipboard_writer {
            match write(job) {
                Ok(()) => return Ok(()),
                Err(job) => (job.complete, Err("clipboard worker unavailable".into())),
            }
        } else {
            job.execute(self.ports.clipboard.as_mut())
        };
        complete(self, result.clone());
        result
    }

    fn copy_error(&self, area: &'static str, error: &str) {
        let code = copy_error_code(error);
        log::warn!("클립보드 쓰기 실패({area}/{code}): {error}");
        self.track_error(area, code);
        self.island(IslandEvent::new(IslandKind::Problem, self.t("island.capture.copyError")));
    }
}

/// 클립보드 복사 실패 원인을 집계 가능한 고정 오류 코드로 분류한다.
pub(crate) fn copy_error_code(error: &str) -> &'static str {
    let lower = error.to_ascii_lowercase();
    if lower.contains("busy") {
        "copy_busy"
    } else if lower.contains("worker") || lower.contains("panicked") {
        "copy_worker"
    } else if lower.contains("empty") || lower.contains("short image") || lower.contains("overflow") || lower.contains("too large") {
        "copy_invalid"
    } else if lower.contains("setclipboarddata") || lower.contains("globalalloc") || lower.contains("pasteboard refused") {
        "copy_os_failed"
    } else {
        "copy_failed"
    }
}

impl InkService {

    /// 근거 준비 시작(배경): 커서 아래 창 UIA 색인·자식창 캐시(자기 창 제외 0회) + V 전처리. 정지 화면을 띄우기 **전에** 부른다.
    pub(crate) fn warm_evidence(&mut self, snap: &Snapshot, frames: &[Frame], cursor: PhysPoint) {
        let on_synthetic = snap.layout.nearest(cursor).is_some_and(|m| self.cap.synthetic_monitors.contains(&m.id));
        if !on_synthetic && self.settings.bool("capture.element") {
            if let Some(w) = snap.window_at(cursor, true) {
                if w.is_self_surface {
                    let windows = self.ports.windows.as_ref();
                    self.cap.self_dom.entry(w.handle).or_insert_with(|| windows.self_dom(w.handle, w.rect));
                } else if !w.window_only {
                    self.ports.elements.request(w.handle, &w.exe);
                    let windows = self.ports.windows.as_ref();
                    self.cap.children.entry(w.handle).or_insert_with(|| windows.children(w.handle));
                }
            }
        }
        self.ports.vision.prepare(frames, &snap.layout, cursor);
    }

    /// 진입 직후: 고르기 상태 기계를 만들고 첫 보기를 내보낸다(근거는 `warm_evidence`가 이미 준비 중).
    pub(crate) fn start_selection(&mut self, frames: Vec<Frame>, cursor: PhysPoint) {
        let Some(snap) = self.snapshot.take() else { return };
        self.cap.frames = frames;
        // 화면 안 키는 지금 설정값(R-KEY-6) — 설정을 바꾸면 다음 진입부터
        let keys = CaptureKeys::from_lookup(|id| self.settings.shortcut(id).to_string());
        let evidence = self.settings.bool("capture.evidence");
        let elements = self.settings.bool("capture.element");
        let magnet = self.settings.bool("capture.magnet");
        let sel = {
            let ctx = ctx!(self, &snap);
            Selector::new(cursor, &ctx)
                .with_keys(keys)
                .with_evidence(evidence)
                .with_elements(elements)
                .with_magnet(magnet)
        };
        self.cap.selector = Some(sel);
        self.snapshot = Some(snap);
        if self.cap.native_first_move {
            self.cap.native_move_pending = matches!(self.mode, Mode::Capture { kind: CaptureKind::Region, .. });
            if self.first_native_move() {
                return;
            }
        }
        self.emit_capture();
    }

    /// 창을 여는 동안 실제로 이동한 커서를 먼저 처리한다. 제자리면 모니터 전체 강조를 유지한다.
    fn first_native_move(&mut self) -> bool {
        if !self.cap.native_first_move || !self.cap.native_move_pending || self.cap.metrics.is_some() {
            return false;
        }
        let Some(origin) = self.cap.selector.as_ref().and_then(Selector::hover_point) else { return false };
        let cursor = self.ports.monitors.cursor();
        if cursor == origin {
            return false;
        }
        self.capture_input(CaptureInput::Move { x: cursor.x, y: cursor.y });
        self.cap.metrics.is_some()
    }

    /// 되살리기 진입(R2-UNDO-1): 확정 범위 그대로 고르기 상태 기계를 열고 강조를 맞춘다.
    pub(crate) fn start_selection_confirmed(&mut self, frames: Vec<Frame>, cursor: PhysPoint, rect: PhysRect) {
        let Some(snap) = self.snapshot.take() else { return };
        self.cap.frames = frames;
        let keys = CaptureKeys::from_lookup(|id| self.settings.shortcut(id).to_string());
        let evidence = self.settings.bool("capture.evidence");
        let elements = self.settings.bool("capture.element");
        let magnet = self.settings.bool("capture.magnet");
        let sel = {
            let ctx = ctx!(self, &snap);
            Selector::new(cursor, &ctx)
                .with_keys(keys)
                .with_evidence(evidence)
                .with_elements(elements)
                .with_magnet(magnet)
                .with_confirmed(rect)
        };
        self.cap.selector = Some(sel);
        self.snapshot = Some(snap);
        self.cap.drawn = Some(rect);
        if let Some(session) = self.session() {
            self.ports.overlay.highlight(session, Some(rect));
        }
        self.emit_capture();
    }

    /// 모드 끝: 색인·전처리·이미지를 버린다.
    pub(crate) fn end_selection(&mut self) {
        self.cap.pending_rect = None;
        if let Some(line) = self.cap.probe.line() {
            log::info!("{line}");
        }
        self.cap.native_move_pending = false;
        self.cap.magnifier_monitors.clear();
        self.cap.magnifier_rgb = false;
        for entry in self.cap.inbox.pending.drain(..) { (entry.applied)(None); }
        self.cap.inbox = CaptureInbox::default();
        self.cap.gesture_seq = 0;
        self.cap.last_input_seq = 0;
        self.cap.prev_broadcast_rect = None;
        self.cap.prev_view_sig = None;
        self.cap.pending_gesture_ctx = None;
        self.cap.probe = EntryProbe::default();
        self.cap.selector = None;
        self.cap.metrics = None;
        self.cap.frames.clear();
        self.cap.children.clear();
        self.cap.self_surfaces = Default::default();
        self.cap.self_dom.clear();
        self.cap.cursor = None;
        self.cap.drawn = None;
        self.cap.raw.clear();
        self.cap.annot.tool = None;
        self.cap.annot.pending = None;
        self.cap.annot.depths.clear();
        self.cap.annot.undo_stack.clear();
        self.cap.annot.redo_stack.clear();
        self.ports.elements.clear();
        self.ports.vision.clear();
    }

    pub(crate) fn session(&self) -> Option<u64> {
        match self.mode {
            Mode::Capture { session, .. } => Some(session),
            _ => None,
        }
    }

    /// `oldRect ∪ newRect ∪ cursor`와 교차하는 모니터 합집합을 계산한다(방금 벗어난 모니터의 잔여 선도 즉시 지우기 위함).
    pub(crate) fn affected_monitor_ids(&self, prev: Option<PhysRect>, next: Option<PhysRect>, cursor: PhysPoint) -> Option<Vec<u32>> {
        let snap = self.snapshot.as_ref()?;
        let mut ids = Vec::new();
        for m in &snap.layout.monitors {
            let hit_prev = prev.is_some_and(|r| !r.is_empty() && r.intersect(&m.bounds).is_some());
            let hit_next = next.is_some_and(|r| !r.is_empty() && r.intersect(&m.bounds).is_some());
            let hit_cursor = m.bounds.contains(cursor);
            if hit_prev || hit_next || hit_cursor {
                ids.push(m.id);
            }
        }
        Some(ids)
    }

    pub fn capture_monitor_bounds(&self, monitor_id: u32) -> Option<PhysRect> {
        self.snapshot.as_ref()?.layout.monitors.iter().find(|m| m.id == monitor_id).map(|m| m.bounds)
    }

    pub fn current_cursor(&self) -> PhysPoint {
        self.ports.monitors.cursor()
    }

    pub(crate) fn next_capture_view_seq(&mut self) -> u64 {
        self.cap.view_seq = self.cap.view_seq.saturating_add(1);
        self.cap.view_seq
    }

    pub(crate) fn emit_capture(&mut self) {
        // F2 섬의 경로와 강조는 hover_window가 함께 보낸다.
        if self.window_picking() {
            return;
        }
        let view_seq = self.next_capture_view_seq();
        let (Some(session), Some(sel)) = (self.session(), self.cap.selector.as_ref()) else { return };
        let selection = sel.view();
        let snap_state = sel.snap_state();
        let cursor = sel.cursor();
        let annot_tool = if matches!(selection.phase, Phase::Confirmed) {
            self.active_annot_tool()
        } else {
            None
        };
        let (annot_can_undo, annot_can_redo) = self.annot_history_flags(session);
        let island_monitor = self.snapshot.as_ref().and_then(|snap| snap.island_monitor(selection.rect, cursor)).cloned();
        let view_sig = (
            selection.phase.clone(),
            annot_tool.clone(),
            annot_can_undo,
            annot_can_redo,
            selection.help,
            selection.cursor_included,
        );
        let broadcast_all = self.cap.inbox.cancelling_owner || self.cap.prev_view_sig.as_ref() != Some(&view_sig) || selection.phase == Phase::Confirmed;
        let target_monitors = if broadcast_all {
            None
        } else {
            self.affected_monitor_ids(self.cap.prev_broadcast_rect, selection.rect, cursor)
        };
        self.cap.prev_view_sig = Some(view_sig);
        self.cap.prev_broadcast_rect = selection.rect;
        let gesture = self.cap.pending_gesture_ctx.take();
        let gesture_id = if self.cap.inbox.applied.is_empty() {
            (self.cap.gesture_seq > 0 && selection.phase == Phase::Drag).then_some(self.cap.gesture_seq)
        } else {
            // 0은 첫 누름 전에 발행한 호버다. 이전 형식의 보기는 원래의 선택적 번호를 유지한다.
            Some(self.cap.inbox.press_id.unwrap_or(0))
        };
        self.ports.notifier.capture(&CaptureView {
            island_monitor,
            target_monitors,
            session,
            view_seq,
            selection,
            annot_tool,
            annot_can_undo,
            annot_can_redo,
            // 서버가 유실된 누름을 끝낸 방송에는 대응하는 화면 입력 순번이 없다.
            seq: (!self.cap.inbox.cancelling_owner).then_some(self.cap.last_input_seq),
            gesture_id,
            gesture_seq: (self.cap.gesture_seq > 0).then_some(self.cap.gesture_seq),
            snap_state: Some(snap_state),
            cursor: Some(cursor),
            gesture,
        });
    }

    fn make_gesture_ctx(&self, g: ink_domain::selection::GestureSnapshot) -> CaptureGestureContext {
        let Some(session) = self.session() else {
            unreachable!("session required for gesture context");
        };
        CaptureGestureContext {
            session,
            gesture_id: self.cap.inbox.press_id.unwrap_or(self.cap.gesture_seq),
            base_seq: self.cap.last_input_seq,
            mode: g.mode,
            grip: g.grip,
            down: g.down,
            anchor: g.anchor,
            base: g.base,
            from: g.from,
            edges: g.edges,
            snap_state: g.snap_state,
            virtual_bounds: g.virtual_bounds,
            layout_version: self.cap.layout_version,
        }
    }

    /// 처리한 왼쪽 누름에 배정한 번호. 이동·해제는 같은 번호로 이어진다.
    pub fn capture_input_ack(&mut self, input: CaptureInput) -> Option<u64> {
        let previous = self.cap.gesture_seq;
        self.capture_input(input);
        (self.cap.gesture_seq > previous).then_some(self.cap.gesture_seq)
    }

    /// 창 순번 검사 뒤 적용 직전에 좌표를 보정한다. 시각은 어댑터의 단조 시계 또는 시험 시계에서 받는다.
    pub fn capture_ordered_input(
        &mut self,
        order: CaptureInputOrder,
        now: u64,
        input: CaptureInput,
        resolve: impl FnOnce(&Self, CaptureInput) -> CaptureInput + Send + 'static,
        applied: impl FnOnce(Option<u64>) + Send + 'static,
    ) {
        let inbox = &self.cap.inbox;
        if self.session() != Some(order.session) || order.serial <= inbox.applied.get(&order.monitor_id).copied().unwrap_or(0)
            || inbox.pending.iter().any(|p| p.order.monitor_id == order.monitor_id && p.order.serial == order.serial)
        {
            applied(None);
            return;
        }
        // 순번을 기다리며 쌓이는 입력도 창이 살아 있다는 증거다(적용 전이어도 첫 장면 감시가 캡처를 닫지 않게).
        if input.is_user_action() {
            self.note_entry_user_input();
        }
        if matches!(&input, CaptureInput::Key { key, code, .. } if key == "Escape" || code == "Escape")
            || matches!(&input, CaptureInput::Command { name } if name == "cancel")
        {
            self.cap.inbox.discard_through(order.monitor_id, order.serial);
            applied(self.capture_input_ack(input));
            return;
        }
        if self.cap.inbox.press_ended(order) {
            self.cap.inbox.acknowledge_discard(order);
            applied(None);
            self.drain_capture_inputs(now);
            return;
        }
        let takeover = matches!(input, CaptureInput::GestureDown { .. } | CaptureInput::Key { .. }
            | CaptureInput::Command { .. } | CaptureInput::Dblclick { .. } | CaptureInput::Wheel { .. });
        self.cap.inbox.pending.push_back(OrderedInput {
            takeover,
            order, deadline_ms: now.saturating_add(CAPTURE_INPUT_GRACE_MS),
            input: Box::new(move |service| resolve(service, input)), applied: Box::new(applied),
        });
        self.drain_capture_inputs(now);
    }

    /// 대기열마다 타이머 하나만 예약한다. 평상시에는 틱이나 타이머가 필요 없다.
    pub fn take_capture_input_timer(&mut self, now: u64) -> Option<std::time::Duration> {
        let inbox = &mut self.cap.inbox;
        if inbox.timer_running { return None; }
        let (deadline, _) = inbox.next_timeout()?;
        inbox.timer_running = true;
        Some(std::time::Duration::from_millis(deadline.saturating_sub(now)))
    }

    pub fn poll_capture_input_timer(&mut self, session: u64, now: u64) -> Option<std::time::Duration> {
        if self.session() != Some(session) { return None; }
        self.cap.inbox.timer_running = false;
        self.drain_capture_inputs(now);
        self.take_capture_input_timer(now)
    }

    /// 창이 사라졌을 때 그때까지의 누름만 해제한다.
    pub fn release_capture_window(&mut self, through: CaptureInputOrder, now: u64) {
        if self.session() != Some(through.session) { return; }
        self.cap.inbox.discard_through(through.monitor_id, through.serial);
        if self.cap.inbox.owner.is_some_and(|owner| owner.monitor_id == through.monitor_id && owner.serial <= through.serial) {
            self.cancel_capture_owner();
        }
        self.drain_capture_inputs(now);
    }

    fn cancel_capture_owner(&mut self) {
        self.cap.inbox.finish_owner();
        self.cap.inbox.cancelling_owner = true;
        let previous = self.cap.view_seq;
        self.cancel_selection_gesture();
        if self.cap.view_seq == previous { self.emit_capture(); }
        self.cap.inbox.cancelling_owner = false;
    }

    fn recover_blocked_input(&mut self, now: u64) -> bool {
        let inbox = &mut self.cap.inbox;
        let Some((deadline, index)) = inbox.next_timeout() else { return false };
        let entry = &inbox.pending[index];
        let order = entry.order;
        let full = inbox.pending.len() >= MAX_PENDING_INPUTS;
        if deadline > now && !full { return false; }

        let monitor = inbox.owner.map_or(order.monitor_id, |owner| owner.monitor_id);
        let ended = inbox.press_ended(order);
        let takeover = monitor != order.monitor_id && entry.takeover && !ended;
        if !ended && (full || takeover || monitor == order.monitor_id) {
            // 이미 도착한 소유 창의 놓기는 유실 순번 너머에 있어도 인계 전에 적용한다.
            if let Some(serial) = inbox.first_serial(monitor) {
                inbox.applied.insert(monitor, serial - 1);
                return true;
            }
        }
        if takeover && deadline <= now {
            self.cancel_capture_owner();
        } else {
            // 인계를 기다리며 상한에 닿으면 마지막 요청을 돌려보내 소유 창의 유예를 지킨다.
            let drop_index = if takeover { inbox.pending.len() - 1 } else { index };
            let dropped = inbox.pending.remove(drop_index).expect("대기 입력");
            inbox.acknowledge_discard(dropped.order);
            (dropped.applied)(None);
        }
        true
    }

    fn drain_capture_inputs(&mut self, now: u64) {
        loop {
            let Some(OrderedInput { order, input, applied, .. }) = self.cap.inbox.pop_ready() else {
                if !self.recover_blocked_input(now) { break; }
                continue;
            };
            if self.cap.inbox.press_ended(order) {
                applied(None);
                continue;
            }
            let mut input = input(self);
            let ends = matches!(input,
                CaptureInput::GestureUp { button: 0, .. } | CaptureInput::CancelGesture { .. } | CaptureInput::GestureDown { button: 2, .. }
            );
            if let Some(press_id) = order.press_id {
                if matches!(input, CaptureInput::GestureDown { button: 0, .. }) {
                    self.cap.inbox.finish_owner();
                    self.cap.inbox.owner = Some(order);
                    self.cap.inbox.press_id = Some(press_id);
                    self.cap.last_input_seq = 0;
                } else if self.cap.inbox.owner.map(|owner| owner.monitor_id) != Some(order.monitor_id) || self.cap.inbox.press_id != Some(press_id) {
                    applied(None);
                    continue;
                }
                // 창의 제안 번호는 오래될 수 있다. 이미 누름 키를 대조했으므로 후속 입력은 실제 배정 번호를 쓴다.
                match &mut input {
                    CaptureInput::MoveBatch { gesture_id, .. } | CaptureInput::GestureUp { gesture_id, .. }
                    | CaptureInput::Alt { gesture_id, .. } | CaptureInput::Shift { gesture_id, .. }
                    | CaptureInput::CancelGesture { gesture_id } => *gesture_id = Some(self.cap.gesture_seq),
                    _ => {}
                }
            }
            if self.cap.inbox.owner.is_some_and(|owner| owner.monitor_id == order.monitor_id) {
                self.cap.inbox.owner_active_ms = now;
            }
            let previous_view = self.cap.view_seq;
            let ack = self.capture_input_ack(input);
            if ends && order.press_id.is_some() && self.session() == Some(order.session) {
                self.cap.inbox.finish_owner();
                if self.cap.view_seq == previous_view {
                    self.emit_capture();
                }
            }
            applied(ack);
        }
    }

    fn cancel_selection_gesture(&mut self) {
        let (Some(_), Some(mut sel), Some(snap)) = (self.session(), self.cap.selector.take(), self.snapshot.take()) else { return };
        let effect = {
            let mut ctx = ctx!(self, &snap);
            sel.cancel_gesture(&mut ctx)
        };
        self.cap.pending_gesture_ctx = None;
        self.cap.selector = Some(sel);
        self.snapshot = Some(snap);
        self.apply(effect);
    }

    /// 오버레이 입력 한 건.
    pub fn capture_input(&mut self, input: CaptureInput) {
        if input.is_user_action() {
            self.note_entry_user_input();
        }
        if let CaptureInput::MagnifierReady { session, monitor_id, ready } = input {
            if self.session() == Some(session) {
                if ready {
                    self.cap.magnifier_monitors.insert(monitor_id);
                } else {
                    self.cap.magnifier_monitors.remove(&monitor_id);
                }
            }
            return;
        }
        if let CaptureInput::SceneApplied { session, monitor_id, seq: _, kind } = input {
            if self.session() == Some(session)
                && kind == "firstHighlight"
                && self.cap.native_first_move
                && self.cap.probe.first_highlight_ms.is_none()
                && self.cap.metrics.is_some()
            {
                if let Some(pressed) = self.cap.probe.pressed {
                    let elapsed = ms_since(pressed);
                    self.cap.probe.first_highlight_ms = Some(elapsed);
                    log::info!("highlight first [{elapsed:.1} ms] (webview mon {monitor_id})");
                }
            }
            return;
        }
        if let CaptureInput::SyncMetrics { session, monitor_id, summary } = input {
            if (self.session() == Some(session) || self.cap.last_session == session) && summary.samples > 0 {
                log::info!(
                    "M-CAP-SYNC mon={monitor_id} n={} p50={:.2} p95={:.2} max={:.2} rtt_p95={:.2} rem_p95={:.2} raf_p50={:.2} raf_p95={:.2} jank={:.3} task_p95={:.2} ms coalesced={} batches={} stale={} reconcile={} ch={}",
                    summary.samples,
                    summary.p50_ms,
                    summary.p95_ms,
                    summary.max_ms,
                    summary.rtt_p95_ms,
                    summary.remote_p95_ms,
                    summary.event_to_next_raf_p50_ms,
                    summary.event_to_next_raf_p95_ms,
                    summary.jank_ratio,
                    summary.render_task_p95_ms,
                    summary.coalesced_samples,
                    summary.batches_sent,
                    summary.stale_seq_discarded,
                    summary.reconcile_count,
                    summary.channel_events
                );
            }
            return;
        }
        // 이미 확정한 선택은 결과가 도착할 때까지 추가 오버레이 입력으로 바꾸지 않는다.
        if self.cap.pending_rect.is_some() {
            return;
        }
        if self.cap.native_first_move && !matches!(input, CaptureInput::Move { .. } | CaptureInput::MoveBatch { .. }) {
            self.cap.native_move_pending = false;
        }
        if let CaptureInput::FinishCustom { session, points } = input {
            self.finish_custom_selection(session, points);
            return;
        }
        if matches!(self.mode, Mode::Capture { kind, .. } if kind.uses_custom_selection()) {
            if matches!(&input, CaptureInput::Command { name } if name == "cancel") {
                self.end_capture();
            }
            return;
        }
        // F2는 창 하나만 고른다(요소 사슬 없음, 02 §2) — 단계 6 창 캡처
        if self.window_picking() {
            return self.window_input(input);
        }
        match input {
            CaptureInput::AnnotTool { tool } => {
                self.set_annot_tool(tool);
                return;
            }
            CaptureInput::AnnotHistory { dir } => {
                self.on_annot_history(&dir);
                return;
            }
            CaptureInput::AnnotHistorySync { monitor_id, undo_depth, redo_depth } => {
                self.on_annot_history_sync(monitor_id, undo_depth, redo_depth);
                return;
            }
            CaptureInput::Command { name } if name == "eyedropper-on" || name == "eyedropper-off" => {
                if let (Some(session), Some(snap)) = (self.session(), &self.snapshot) {
                    for mon in &snap.layout.monitors {
                        self.ports.notifier.capture_command(session, mon.id, &name);
                    }
                }
                return;
            }
            _ => {}
        }
        if self.active_annot_tool().is_some() {
            match &input {
                CaptureInput::Move { .. }
                | CaptureInput::MoveBatch { .. }
                | CaptureInput::Down { .. }
                | CaptureInput::GestureDown { .. }
                | CaptureInput::Up { .. }
                | CaptureInput::GestureUp { .. }
                | CaptureInput::Alt { .. }
                | CaptureInput::Shift { .. }
                | CaptureInput::Dblclick { .. }
                | CaptureInput::Wheel { .. } => return,
                CaptureInput::Key { key, code, ctrl, shift, alt, meta } => {
                    if (code == "Escape" || key == "Escape") && !*ctrl && !*shift && !*alt && !*meta {
                        self.set_annot_tool(None);
                        return;
                    }
                    if matches!(code.as_str(), "ArrowLeft" | "ArrowRight" | "ArrowUp" | "ArrowDown") {
                        return;
                    }
                }
                CaptureInput::Command { .. }
                | CaptureInput::CancelGesture { .. }
                | CaptureInput::FinishCustom { .. }
                | CaptureInput::SaveWith { .. }
                | CaptureInput::SaveAs
                | CaptureInput::MagnifierReady { .. }
                | CaptureInput::SceneApplied { .. }
                | CaptureInput::SyncMetrics { .. }
                | CaptureInput::AnnotTool { .. }
                | CaptureInput::AnnotHistory { .. }
                | CaptureInput::AnnotHistorySync { .. } => {}
            }
        }
        match &input {
            CaptureInput::MoveBatch { gesture_id, .. }
            | CaptureInput::GestureUp { gesture_id, .. }
            | CaptureInput::CancelGesture { gesture_id }
            | CaptureInput::Alt { gesture_id, .. }
            | CaptureInput::Shift { gesture_id, .. }
                if gesture_id.is_some_and(|gid| gid > 0 && gid < self.cap.gesture_seq) => return,
            _ => {}
        }
        match input {
            CaptureInput::MoveBatch { session, samples, .. } => {
                if session.is_some_and(|s| Some(s) != self.session()) || samples.is_empty() {
                    return;
                }
                let (Some(_), Some(mut sel), Some(snap)) = (self.session(), self.cap.selector.take(), self.snapshot.take()) else { return };
                let before = (sel.mode_name(), sel.rect());
                let before_phase = sel.view().phase;
                let window = sel.highlighted_window();
                let t = Instant::now();
                let mut effect = Effect::None;
                {
                    let mut ctx = ctx!(self, &snap);
                    if sel.is_settled_hover() || sel.is_idle_confirmed() {
                        for s in &samples {
                            if let Some(seq) = s.seq {
                                self.cap.last_input_seq = self.cap.last_input_seq.max(seq);
                            }
                        }
                        if let Some(s) = samples.last() {
                            effect = sel.handle(Input::MoveWithMods { point: PhysPoint { x: s.x, y: s.y }, alt: s.alt, shift: s.shift }, &mut ctx);
                        }
                    } else {
                        for s in samples {
                            if let Some(seq) = s.seq {
                                self.cap.last_input_seq = self.cap.last_input_seq.max(seq);
                            }
                            let e = sel.handle(Input::MoveWithMods { point: PhysPoint { x: s.x, y: s.y }, alt: s.alt, shift: s.shift }, &mut ctx);
                            if !matches!(e, Effect::None) {
                                effect = e;
                            }
                        }
                    }
                }
                if self.cap.probe.moves.len() < MAX_PROBE_MOVES {
                    self.cap.probe.moves.push(ms_since(t));
                }
                if self.cap.native_first_move && self.cap.probe.first_move.is_none() && self.cap.metrics.is_some() {
                    self.cap.probe.first_move = Some((t, Instant::now()));
                }
                let after_phase = sel.view().phase;
                if !matches!(effect, Effect::Cancel) {
                    self.clear_annot_on_non_confirmed(&before_phase, &after_phase);
                }
                if before_phase != Phase::Drag && after_phase == Phase::Drag {
                    if let Some(gs) = sel.gesture_snapshot(snap.layout.virtual_bounds()) {
                        self.cap.pending_gesture_ctx = Some(self.make_gesture_ctx(gs));
                    }
                }
                self.cap.selector = Some(sel);
                self.snapshot = Some(snap);
                if self.record_picking() && self.record_effect(&effect, before, window) {
                    return;
                }
                self.apply(effect);
                return;
            }
            CaptureInput::GestureUp { x, y, button, alt, shift, seq, tail_moves, .. } => {
                if let Some(s) = seq {
                    self.cap.last_input_seq = self.cap.last_input_seq.max(s);
                }
                let (Some(_), Some(mut sel), Some(snap)) = (self.session(), self.cap.selector.take(), self.snapshot.take()) else { return };
                let before = (sel.mode_name(), sel.rect());
                let before_phase = sel.view().phase;
                let window = sel.highlighted_window();
                let btn = if button == 2 { Button::Right } else { Button::Left };
                let effect = {
                    let mut ctx = ctx!(self, &snap);
                    for tm in tail_moves {
                        if let Some(ts) = tm.seq {
                            self.cap.last_input_seq = self.cap.last_input_seq.max(ts);
                        }
                        sel.handle(Input::MoveWithMods { point: PhysPoint { x: tm.x, y: tm.y }, alt: tm.alt, shift: tm.shift }, &mut ctx);
                    }
                    sel.handle(Input::UpWithMods { point: PhysPoint { x, y }, button: btn, alt, shift }, &mut ctx)
                };
                let phase = sel.view().phase;
                if !matches!(effect, Effect::Cancel) {
                    self.clear_annot_on_non_confirmed(&before_phase, &phase);
                }
                self.cap.pending_gesture_ctx = None;
                self.cap.selector = Some(sel);
                self.snapshot = Some(snap);
                if self.record_picking() && self.record_effect(&effect, before, window) {
                    return;
                }
                self.apply(effect);
                return;
            }
            CaptureInput::CancelGesture { .. } => {
                self.cancel_selection_gesture();
                return;
            }
            CaptureInput::SaveWith { opts } => {
                self.toolbar_save(Some(opts), false);
                return;
            }
            CaptureInput::SaveAs => {
                self.toolbar_save(None, true);
                return;
            }
            _ => {}
        }
        let is_move = matches!(input, CaptureInput::Move { .. });
        let is_left_down = matches!(input, CaptureInput::Down { button: 0, .. } | CaptureInput::GestureDown { button: 0, .. });
        let down_gesture_id = match &input {
            CaptureInput::GestureDown { gesture_id, .. } => *gesture_id,
            _ => None,
        };
        let input_seq = match &input {
            CaptureInput::GestureDown { seq, .. } | CaptureInput::Alt { seq, .. } | CaptureInput::Shift { seq, .. } => *seq,
            _ => None,
        };
        if let Some(s) = input_seq {
            self.cap.last_input_seq = self.cap.last_input_seq.max(s);
        }
        let input = Input::from(input);
        if let Input::Key(k) = &input {
            if self.magnifier_key(k) {
                return;
            }
        }
        let (Some(_), Some(mut sel), Some(snap)) = (self.session(), self.cap.selector.take(), self.snapshot.take()) else { return };
        // F3: 확정 직전 고르기 방식(창 단계였는지)으로 녹화 대상을 정한다
        let before = (sel.mode_name(), sel.rect());
        let before_phase = sel.view().phase;
        let window = sel.highlighted_window();
        let t = Instant::now();
        if is_left_down {
            self.cap.gesture_seq = self.cap.gesture_seq.saturating_add(1).max(down_gesture_id.unwrap_or(0));
        }
        let (effect, armed_ctx) = {
            let mut ctx = ctx!(self, &snap);
            let eff = sel.handle(input, &mut ctx);
            let armed = if is_left_down { sel.armed_gesture(&mut ctx) } else { None };
            (eff, armed)
        };
        if let Some(g) = armed_ctx {
            let owner_id = snap.layout.nearest(g.down).map(|m| m.id);
            let gctx = self.make_gesture_ctx(g);
            self.cap.selector = Some(sel);
            self.snapshot = Some(snap);
            self.ports.notifier.capture_gesture(owner_id, &gctx);
            if self.record_picking() && self.record_effect(&effect, before, window) {
                return;
            }
            self.apply(effect);
            return;
        }
        if is_move && self.cap.probe.moves.len() < MAX_PROBE_MOVES {
            self.cap.probe.moves.push(ms_since(t));
        }
        if self.cap.native_first_move && is_move && self.cap.probe.first_move.is_none() && self.cap.metrics.is_some() {
            self.cap.probe.first_move = Some((t, Instant::now()));
        }
        let phase = sel.view().phase;
        if !matches!(effect, Effect::Cancel) {
            self.clear_annot_on_non_confirmed(&before_phase, &phase);
        }
        self.cap.selector = Some(sel);
        self.snapshot = Some(snap);
        if self.record_picking() && self.record_effect(&effect, before, window) {
            return;
        }
        self.apply(effect);
    }

    /// UIA 색인이 끝났다(어댑터 일꾼 → 메인 스레드). 느린 앱은 창 단위로 강등(R-CAP-15).
    pub fn on_elements_ready(&mut self, window: u64, exe: &str, took_ms: f64) {
        self.on_elements_ready_at(window, exe, took_ms, Instant::now());
    }

    /// `at` = 일꾼 스레드에서 색인이 끝난 순간(메인 스레드로 넘어오는 지연과 나눠 잼).
    pub fn on_elements_ready_at(&mut self, window: u64, exe: &str, took_ms: f64, at: Instant) {
        if let (Some(p), None) = (self.cap.probe.pressed, self.cap.probe.a_ms) {
            if self.cap.probe.window == Some(window) {
                let bg = at.saturating_duration_since(p).as_secs_f64() * 1000.0;
                self.cap.probe.a_ms = Some((bg, ms_since(p), took_ms));
            }
        }
        if took_ms > SLOW_INDEX_MS && !exe.is_empty() {
            let n = self.cap.slow.entry(exe.to_string()).or_default();
            *n += 1;
            if *n == 2 {
                self.demote_slow_app(exe);
            }
        }
        let (Some(_), Some(mut sel), Some(snap)) = (self.session(), self.cap.selector.take(), self.snapshot.take()) else { return };
        let related = snap.windows.iter().any(|w| w.handle == window);
        let effect = if related {
            let mut ctx = ctx!(self, &snap);
            sel.refresh(&mut ctx)
        } else {
            Effect::None
        };
        self.cap.selector = Some(sel);
        self.snapshot = Some(snap);
        self.apply(effect);
    }

    /// V 전처리가 끝났다 — 강조 사슬을 다시 만든다.
    pub fn on_vision_ready(&mut self) {
        self.on_vision_ready_at(Instant::now());
    }

    /// `at` = 배경 스레드에서 전처리가 끝난 순간.
    pub fn on_vision_ready_at(&mut self, at: Instant) {
        if let (Some(p), None, Some(snap)) = (self.cap.probe.pressed, self.cap.probe.v_ms, self.snapshot.as_ref()) {
            // 커서 자리가 준비됐을 때만(다른 모니터 전처리가 먼저 끝난 것은 세지 않음)
            if self.ports.vision.support(PhysRect::new(snap.cursor.x, snap.cursor.y, 1, 1)).is_some() {
                let bg = at.saturating_duration_since(p).as_secs_f64() * 1000.0;
                self.cap.probe.v_ms = Some((bg, ms_since(p)));
            }
        }
        if self.cap.native_first_move && self.first_native_move() {
            return;
        }
        let (Some(_), Some(mut sel), Some(snap)) = (self.session(), self.cap.selector.take(), self.snapshot.take()) else { return };
        let effect = {
            let mut ctx = ctx!(self, &snap);
            sel.refresh(&mut ctx)
        };
        self.cap.selector = Some(sel);
        self.snapshot = Some(snap);
        self.apply(effect);
    }

    fn demote_slow_app(&mut self, exe: &str) {
        let mut list: Vec<ExcludedApp> = self.settings.get("capture.excluded").and_then(|v| serde_json::from_value(v.clone()).ok()).unwrap_or_default();
        if list.iter().any(|e| e.exe.eq_ignore_ascii_case(exe)) {
            return;
        }
        list.push(ExcludedApp { exe: exe.to_string(), mode: "windowOnly".into(), auto: true });
        if self.update_setting("capture.excluded", &serde_json::to_value(list).unwrap_or_default()).ok {
            self.island(IslandEvent::new(IslandKind::Info, self.tf("island.capture.excludedAuto", &[("app", &exe)])).undo_button_for(self.lang()));
        }
    }

    /// 툴바 저장 메뉴(`▾` 일회성 옵션 저장 · `다른 이름으로 저장…`): 고르기 상태 기계의 저장 판정을 그대로 거친다.
    fn toolbar_save(&mut self, opts: Option<SaveImageOverride>, save_as: bool) {
        let (Some(_), Some(mut sel), Some(snap)) = (self.session(), self.cap.selector.take(), self.snapshot.take()) else { return };
        let before = (sel.mode_name(), sel.rect());
        let window = sel.highlighted_window();
        let effect = {
            let mut ctx = ctx!(self, &snap);
            sel.handle(Input::Command(Command::Save), &mut ctx)
        };
        self.cap.selector = Some(sel);
        self.snapshot = Some(snap);
        if self.record_picking() && self.record_effect(&effect, before, window) {
            return;
        }
        match effect {
            // 다른 이름으로 저장은 빠른 저장 정책과 무관하게 늘 대화상자로 간다
            Effect::Save { rect, .. } if save_as => self.commit_with_opts(CommitAction::SaveAs, rect, None),
            Effect::Save { rect, quick } => {
                let action = if quick { CommitAction::QuickSave } else { CommitAction::Save };
                self.commit_with_opts(action, rect, opts);
            }
            other => self.apply(other),
        }
    }

    fn apply(&mut self, effect: Effect) {
        match effect {
            Effect::None => {}
            Effect::Redraw => self.redraw(),
            Effect::SetCursor(p) => {
                self.ports.monitors.set_cursor(p);
                self.redraw();
            }
            Effect::Notice(key) => self.island(IslandEvent::new(IslandKind::Info, self.t(key))),
            Effect::Cancel => self.cancel_capture(),
            // 주석이 없으면 commit = 지금 경로 그대로(finish·pin_rect), 있으면 오버레이에 주석 층을 부탁
            Effect::Copy(rect) => self.commit(CommitAction::Copy, rect),
            Effect::Save { rect, quick } => self.commit(if quick { CommitAction::QuickSave } else { CommitAction::Save }, rect),
            Effect::SaveAs(rect) => self.commit(CommitAction::SaveAs, rect),
            Effect::Pin(rect) => {
                if !self.record_picking() {
                    self.commit(CommitAction::Pin, rect);
                }
            }
        }
    }

    fn redraw(&mut self) {
        let (Some(session), Some(sel)) = (self.session(), self.cap.selector.as_ref()) else { return };
        let rect = sel.rect();
        if rect != self.cap.drawn && log::log_enabled!(log::Level::Debug) {
            // 진단: 종류 이름만(창 제목·파일 이름 없음, 05 §9)
            let v = sel.view();
            log::debug!("highlight {:?} level {} path {}", rect, v.level, v.path.join(" > "));
        }
        self.cap.drawn = rect;
        let paint = (self.cap.native_first_move && self.cap.probe.first_highlight_ms.is_none() && self.cap.probe.first_move.is_some()).then(Instant::now);
        self.ports.overlay.highlight(session, rect);
        // 단일 표면(A-1) 모드에서는 WebView가 rAF 적용 뒤 SceneApplied(firstHighlight)를 보낼 때만 W20을 기록한다(스텁 금지).
        if self.cap.native_first_move
            && !self.cap.single_surface
            && self.cap.probe.first_highlight_ms.is_none()
            && self.cap.metrics.is_some()
            && rect.is_some()
            && sel.hover_point().is_some()
        {
            if let Some(pressed) = self.cap.probe.pressed {
                let elapsed = ms_since(pressed);
                self.cap.probe.first_highlight_ms = Some(elapsed);
                log::info!("highlight first [{elapsed:.1} ms]");
                if let (Some((received, computed)), Some(paint)) = (self.cap.probe.first_move, paint) {
                    let since_press = |at: Instant| at.duration_since(pressed).as_secs_f64() * 1000.0;
                    log::debug!("첫 강조 구간 이동 {:.2} 후보 {:.2} 그리기 시작 {:.2} ms", since_press(received), since_press(computed), since_press(paint));
                }
            }
        }
        self.emit_capture();
    }

    /// 개발용 사례 폴더(사람 정답 도구). `None`이면 끈다.
    pub fn set_case_dir(&mut self, dir: Option<String>) {
        self.cap.case_dir = dir.filter(|d| !d.trim().is_empty());
    }

    pub(crate) fn case_dir_on(&self) -> bool {
        self.cap.case_dir.is_some()
    }

    /// 확정한 범위를 정답으로 진입 순간을 사례로 쓴다(08 §5.2). 점 = 강조를 고른 커서 자리(드래그면 가운데).
    fn write_case(&mut self, truth: PhysRect) {
        let (Some(dir), Some(snap)) = (self.cap.case_dir.clone(), self.snapshot.as_ref()) else { return };
        let t = self.ports.clock.local();
        let id = format!("case-{:04}{:02}{:02}-{:02}{:02}{:02}-{}", t.year, t.month, t.day, t.hour, t.minute, t.second, snap.id);
        let at = self.cap.selector.as_ref().and_then(|s| s.hover_point()).unwrap_or(PhysPoint { x: truth.x + truth.w / 2, y: truth.y + truth.h / 2 });
        let label = self.cap.selector.as_ref().map(|s| s.view().path.last().cloned().unwrap_or_default()).unwrap_or_default();
        let mut elements = std::collections::BTreeMap::new();
        for w in &self.cap.raw {
            if self.cap.self_surfaces.find(w.handle).is_none() {
                let els = self.ports.elements.elements(w.handle);
                if !els.is_empty() {
                    elements.insert(w.handle, els);
                }
            }
        }
        let mut self_dom = self.cap.self_dom.iter().map(|(k, v)| (*k, v.clone())).collect::<std::collections::BTreeMap<_, _>>();
        for w in snap.windows.iter().filter(|w| w.is_self_surface) {
            self_dom.entry(w.handle).or_insert_with(|| self.ports.windows.self_dom(w.handle, w.rect));
        }
        self_dom.retain(|_, v| !v.is_empty());
        let case = crate::case::Case {
            schema: crate::case::CASE_SCHEMA,
            id: id.clone(),
            note: String::new(),
            monitors: snap
                .layout
                .monitors
                .iter()
                .filter(|m| self.cap.frames.iter().any(|f| f.monitor_id == m.id))
                .map(|m| crate::case::CaseMonitor { monitor: m.clone(), frame: crate::case::Case::frame_name(&id, m.id) })
                .collect(),
            cursor: snap.cursor,
            windows: self.cap.raw.clone(),
            elements,
            children: self.cap.children.iter().map(|(k, v)| (*k, v.clone())).collect(),
            self_surfaces: self.cap.self_surfaces.records.clone(),
            self_dom,
            points: vec![crate::case::CasePoint { at, truth, label }],
        };
        match self.ports.files.write_case(&dir, &case, &self.cap.frames) {
            Ok(path) => log::info!("case written {path}"),
            Err(e) => log::warn!("case not written: {e}"),
        }
    }

    pub(crate) fn resolve_capture_folder(&self, quick_policy: bool) -> String {
        if quick_policy {
            let quick = self.settings.str("capture.quickFolder").trim();
            if !quick.is_empty() {
                return quick.to_string();
            }
        }
        self.settings.str("output.folder").to_string()
    }

    pub(crate) fn resolve_capture_result(&self, quick_policy: bool) -> String {
        self.settings.str(if quick_policy { "capture.quickResult" } else { "capture.result" }).to_string()
    }

    pub(crate) fn preview_thumbnail(&mut self, w: u32, h: u32, bgra: &[u8], fallback: String) -> String {
        let (tw, th, px) = image::thumbnail(w, h, bgra, 560, 360);
        self.ports.overlay.thumbnail(tw, th, px).unwrap_or(fallback)
    }

    /// 묶음의 형식·화질·해상도(직접 설정이 꺼졌거나 빈 항목은 「파일·저장」 값).
    pub(crate) fn output_choice(&self, profile: OutputProfile) -> OutputChoice {
        OutputChoice::resolve(profile, |k| self.settings.str(k), |k| self.settings.bool(k))
    }

    pub(crate) fn save_opts_for_scale(
        &self,
        profile: OutputProfile,
        source_scale: f64,
        scale_known: bool,
        spans_mixed_dpi: bool,
        has_alpha: bool,
    ) -> SaveImageOpts {
        let choice = self.output_choice(profile);
        SaveImageOpts {
            format: choice.format,
            quality: choice.quality,
            scale_mode: choice.scale_mode,
            date_subfolder: self.settings.bool("output.dateSubfolder"),
            source_scale,
            scale_known,
            spans_mixed_dpi,
            has_alpha,
        }
    }

    pub(crate) fn current_date_dir(&self) -> Option<String> {
        self.settings
            .bool("output.dateSubfolder")
            .then(|| naming::date_folder_name(&self.ports.clock.local()))
    }

    pub(crate) fn current_save_opts(&self, last: &LastCapture, ov: Option<&SaveImageOverride>) -> SaveImageOpts {
        let base = self.save_opts_for_scale(last.output_profile, last.source_scale, last.scale_known, last.spans_mixed_dpi, last.has_alpha);
        let mut opts = match ov {
            Some(o) => base.with_override(o),
            None => base,
        };
        let (w, h) = opts.target_size(last.w, last.h);
        if opts.format.max_dimension().is_some_and(|limit| w.max(h) > limit) {
            opts.format = ImageFormat::Png;
        }
        opts
    }

    pub(crate) fn capture_scale_for_rect(rect: PhysRect, layout: &ink_domain::geometry::MonitorLayout) -> (f64, bool, bool) {
        let mut scale: Option<f64> = None;
        for m in &layout.monitors {
            if m.bounds.intersect(&rect).is_some() {
                let s = if m.scale.is_finite() && m.scale > 0.0 { m.scale } else { 1.0 };
                match scale {
                    None => scale = Some(s),
                    Some(prev) if (prev - s).abs() > 0.01 => return (1.0, true, true),
                    Some(_) => {}
                }
            }
        }
        match scale {
            Some(s) => (s, true, false),
            None => (1.0, false, false),
        }
    }

    pub(crate) fn is_toast_dismissed(&self, id: u64) -> bool {
        self.cap.dismissed_toast_ids.contains(&id)
    }

    pub(crate) fn make_toast_event(
        &self,
        kind: CaptureToastKind,
        last: &LastCapture,
        fell_back_pictures: bool,
        morphed: bool,
        can_draw: bool,
    ) -> CaptureToastEvent {
        let draw_key = can_draw.then(|| self.settings.shortcut("draw").trim().to_string()).filter(|k| !k.is_empty());
        // 아직 저장 전이면 이 결과의 묶음(F1·빠른 캡처·기본)이 정한 값을 보여 준다
        let choice = self.output_choice(last.output_profile);
        let format = Some(last.saved_format.unwrap_or(choice.format).as_str().to_string());
        let quality = Some(last.saved_quality.unwrap_or(choice.quality).as_str().to_string());
        let can_scale_1x = last.scale_known && !last.spans_mixed_dpi && last.source_scale > 1.01;
        let selected = last.saved_scale_mode.unwrap_or(choice.scale_mode).as_str();
        let scale_mode = if selected == "logical1x" && !can_scale_1x { "native" } else { selected };
        CaptureToastEvent {
            id: 0,
            kind,
            source: last.source,
            width: last.saved_width.unwrap_or(last.w),
            height: last.saved_height.unwrap_or(last.h),
            thumb_url: last.thumb_url.clone(),
            hex: last.hex.clone(),
            saved_path: last.saved_path.clone(),
            saved_name: last.saved_name.clone(),
            saved_bytes: last.saved_bytes,
            format,
            quality,
            scale_mode: Some(scale_mode.to_owned()),
            can_scale_1x,
            target_folder: last.target_folder.clone(),
            fell_back_pictures,
            occluded_included: last.occluded_included,
            morphed,
            can_draw,
            draw_key,
            duration: self.settings.str("capture.toastDuration").to_string(),
            monitor_id: last.monitor_id,
        }
    }

    pub(crate) fn emit_capture_toast(&mut self, mut event: CaptureToastEvent) {
        let duration = self.settings.str("capture.toastDuration").to_string();
        if duration == "off" && (!event.morphed || self.cap.last_toast.is_none()) {
            return;
        }
        self.cap.toast_seq += 1;
        event.id = self.cap.toast_seq;
        event.duration = duration;
        self.cap.last_toast = Some(event.clone());
        self.cap.last_toast_capture_id = self.cap.last.as_ref().map(|l| l.id);
        self.ports.notifier.capture_toast(Some(&event));
    }

    /// 현재 떠 있는 완료 프리뷰 카드를 즉시 닫는다.
    pub fn dismiss_capture_toast(&mut self) {
        if let Some(old) = self.cap.last_toast.take() {
            self.cap.last_toast_capture_id = None;
            self.record_dismissed_toast(old.id);
            self.ports.notifier.capture_toast(None);
        }
    }

    fn record_dismissed_toast(&mut self, id: u64) {
        if !self.cap.dismissed_toast_ids.contains(&id) {
            if self.cap.dismissed_toast_ids.len() >= 32 {
                self.cap.dismissed_toast_ids.pop_front();
            }
            self.cap.dismissed_toast_ids.push_back(id);
        }
    }

    /// UI·타이머가 이미 카드를 숨긴 뒤 서비스의 마지막 토스트 상태만 정리한다(`notifier.capture_toast(None)` 미재전송).
    pub fn clear_capture_toast(&mut self, id: Option<u64>) {
        if let Some(cid) = id {
            self.record_dismissed_toast(cid);
        }
        let should_clear = match (self.cap.last_toast.as_ref(), id) {
            (Some(last), Some(cid)) => last.id == cid,
            (Some(_), None) => true,
            (None, _) => false,
        };
        if should_clear {
            self.cap.last_toast = None;
            self.cap.last_toast_capture_id = None;
        }
    }

    pub(crate) fn maybe_play_shutter_sound(&self) {
        if self.settings.bool("capture.sound") {
            self.ports.notifier.play_shutter_sound();
        }
    }

    /// 범위 확정 → 자르기 → (복사 | 저장) → 기록 → 모드 끝 → 완료 프리뷰 카드.
    pub(crate) fn finish(&mut self, rect: PhysRect, save: bool, _quick: bool) {
        self.finish_with(rect, save, false, CaptureToastSource::Region);
    }

    /// 범위·출처(F1/F2/Shift+F1) 정책에 맞춰 결과를 내보내고 우측 하단 프리뷰 카드를 알린다.
    pub(crate) fn finish_with(&mut self, rect: PhysRect, save: bool, quick_policy: bool, source: CaptureToastSource) {
        self.finish_with_opts(rect, save, quick_policy, source, None);
    }

    pub(crate) fn finish_with_opts(
        &mut self,
        rect: PhysRect,
        save: bool,
        quick_policy: bool,
        source: CaptureToastSource,
        save_opts: Option<SaveImageOverride>,
    ) {
        self.finish_rect(rect, save, quick_policy, source, save_opts, None);
    }

    pub(crate) fn finish_shape(
        &mut self,
        rect: PhysRect,
        save: bool,
        quick_policy: bool,
        source: CaptureToastSource,
        polygon: Option<Vec<PhysPoint>>,
    ) {
        self.finish_rect(rect, save, quick_policy, source, None, polygon);
    }

    fn finish_rect(
        &mut self,
        rect: PhysRect,
        save: bool,
        quick_policy: bool,
        source: CaptureToastSource,
        save_opts: Option<SaveImageOverride>,
        polygon: Option<Vec<PhysPoint>>,
    ) {
        if self.cap.case_dir.is_some() {
            self.write_case(rect);
        }
        if let Some(session) = self.session() {
            if source == CaptureToastSource::Region
                && polygon.is_none()
                && !self.annotated()
                && self.cap.annot.layer.is_none()
            {
                let Some(input) = self.rect_source(rect) else {
                    return;
                };
                self.cap.rect_request += 1;
                let request_id = self.cap.rect_request;
                self.cap.pending_rect = Some(request_id);
                let job = RectRenderJob {
                    request_id,
                    render: Box::new(move || {
                        let prepared = PreparedRect::new(input.render(rect, None), false);
                        Box::new(move |service| {
                            if service.session() == Some(session)
                                && service.cap.pending_rect == Some(request_id)
                            {
                                service.cap.pending_rect = None;
                                service.finish_rendered_rect(
                                    rect,
                                    prepared,
                                    save,
                                    quick_policy,
                                    source,
                                    save_opts,
                                    None,
                                );
                            }
                        })
                    }),
                };
                if let Err(job) = self.ports.notifier.spawn_rect_render(job) {
                    job.render()(self);
                }
                return;
            }
        }
        let Some((w, h, mut px, app)) = self.render_rect(rect) else { return };
        let masked = polygon.is_some();
        if let Some(points) = polygon.as_ref() {
            image::mask_polygon(&mut px, rect, points);
            if px.chunks_exact(4).all(|p| p[3] == 0) {
                // 선만 그은 자유형 — 결과 없이 고르기를 이어 간다(다시 그리면 된다)
                self.island(IslandEvent::new(IslandKind::Info, self.t("island.capture.freehandTooSmall")));
                return;
            }
        }
        let prepared = PreparedRect::new((w, h, px, app), masked);
        self.finish_rendered_rect(
            rect,
            prepared,
            save,
            quick_policy,
            source,
            save_opts,
            polygon,
        );
    }

    /// 종료하거나 다른 선택으로 넘어간 뒤 도착한 실패는 현재 캡처에 영향을 주지 않는다.
    pub fn fail_rect_render(&mut self, request_id: u64) {
        if self.cap.pending_rect == Some(request_id) {
            self.end_capture();
            self.island(IslandEvent::new(
                IslandKind::Problem,
                self.t("island.capture.screenError"),
            ));
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn finish_rendered_rect(
        &mut self,
        rect: PhysRect,
        prepared: PreparedRect,
        save: bool,
        quick_policy: bool,
        source: CaptureToastSource,
        save_opts: Option<SaveImageOverride>,
        polygon: Option<Vec<PhysPoint>>,
    ) {
        // 자유형의 바깥 사각형은 "직전 범위"(Shift+F1)로 남기지 않는다 — 모양 없이 사각형으로 다시 찍혀 놀라게 된다
        if polygon.is_none() {
            self.remember_range(rect);
        }
        if let Some(snap) = self.snapshot.as_ref() {
            use crate::capture_extra::RepeatTarget;
            self.cap.repeat = Some(match source {
                CaptureToastSource::Desktop => RepeatTarget::Desktop,
                CaptureToastSource::QuickScreen => RepeatTarget::QuickScreen,
                _ => RepeatTarget::Region { rect, layout: snap.layout.fingerprint(), source, quick_policy, polygon },
            });
        }
        self.deliver_rect(rect, prepared, save, quick_policy, source, save_opts, false);
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn deliver_rect(
        &mut self,
        rect: PhysRect,
        prepared: PreparedRect,
        save: bool,
        quick_policy: bool,
        source: CaptureToastSource,
        save_opts: Option<SaveImageOverride>,
        partial: bool,
    ) {
        let PreparedRect {
            w,
            h,
            pixels: px,
            app,
            hex,
            has_alpha,
            previews,
        } = prepared;
        let is_overlay_capture = matches!(self.mode, Mode::Capture { .. });
        // 툴바 `다른 이름으로 저장…`으로 확정한 같은 세션의 결과일 때만(다른 경로로 새지 않게 세션을 대조)
        let save_as = self.cap.save_as_session.take().is_some_and(|s| is_overlay_capture && self.session() == Some(s));
        let was_annotated = self.annotated();
        let mosaic_used = self.cap.annot.layer.as_ref().is_some_and(|l| !l.mosaics.is_empty());
        let is_delay_capture = self.cap.delay_capture;
        let is_region_capture = matches!(source, CaptureToastSource::Region);
        let feedback_layout = self.snapshot.as_ref().map(|s| s.layout.clone()).unwrap_or_else(|| self.ports.monitors.layout());
        let feedback_session = self.session().or_else(|| self.snapshot.as_ref().map(|s| s.id)).unwrap_or(self.session_seq);
        let use_shutter_flash = !is_overlay_capture || matches!(source, CaptureToastSource::QuickScreen | CaptureToastSource::ActiveWindow | CaptureToastSource::LastRange);
        let target_folder = self.resolve_capture_folder(quick_policy);
        let handoff = self.handoff_of(rect);
        let monitor_id = handoff.as_ref().map(|h| h.monitor_id).or_else(|| {
            feedback_layout.nearest(PhysPoint { x: rect.x + rect.w / 2, y: rect.y + rect.h / 2 }).map(|m| m.id)
        });
        let (source_scale, scale_known, spans_mixed_dpi) = Self::capture_scale_for_rect(rect, &feedback_layout);
        let bgra = Arc::new(px);
        self.cap.capture_seq += 1;
        let cap_id = self.cap.capture_seq;
        let attribution = self.cap.annot.layer.as_ref().and_then(|l| l.attribution.clone());
        let mut capture = LastCapture {
            id: cap_id,
            w,
            h,
            bgra,
            app,
            hex,
            source,
            target_folder,
            saved_path: None,
            saved_name: None,
            saved_bytes: None,
            saved_format: None,
            saved_width: None,
            saved_height: None,
            saved_quality: None,
            saved_scale_mode: None,
            thumb_url: None,
            copied: false,
            occluded_included: false,
            monitor_id,
            has_alpha,
            source_scale,
            scale_known,
            spans_mixed_dpi,
            attribution,
            // 빠른 캡처 결과만 빠른 캡처 묶음. F1 화면의 빠른 저장(Ctrl+Alt+S)은 폴더만 빠른 캡처 것을 쓰고
            // 형식·화질·해상도는 누른 키(F1) 쪽을 따른다.
            output_profile: OutputProfile::for_capture(quick_policy && source != CaptureToastSource::Region),
        };
        let thumb_url = self.remember_prepared_capture(&capture, previews);
        capture.thumb_url = Some(thumb_url);
        self.cap.last = Some(capture);
        if is_overlay_capture && save_as {
            if let Some(target) = self.cap.return_target.take() {
                self.cap.deferred_return_for_save_as = Some((cap_id, target));
            }
        }
        // 화면을 먼저 돌려준다(클립보드·파일은 그 뒤)
        if is_overlay_capture {
            self.end_capture();
        } else {
            self.emit_state();
        }
        if !matches!(self.mode, Mode::Draw { .. } | Mode::LiveZoom { .. }) {
            if use_shutter_flash {
                self.ports.overlay.flash_shutter(feedback_session, rect, &feedback_layout);
            } else {
                self.ports.overlay.flash_afterimage(feedback_session, rect, &feedback_layout);
            }
        }
        self.maybe_play_shutter_sound();
        let to_draw = handoff.is_some();
        self.cap.handoff = handoff;

        if save_as {
            if is_region_capture {
                let opts = self.cap.last.as_ref().map(|l| self.current_save_opts(l, save_opts.as_ref()));
                if let Some(opts) = opts {
                    self.emit_capture_completed(is_delay_capture, "save", opts.format.ext(),
                        opts.scale_mode == ink_domain::output::ScaleMode::Logical1x, save_opts.is_some(), was_annotated, mosaic_used);
                }
            }
            self.start_save_as_dialog(save_opts, to_draw);
            return;
        }

        let result = self.resolve_capture_result(quick_policy);
        let do_copy = !save && result != "save";
        let do_save = save || result == "save" || result == "both";
        let Some(last) = self.cap.last.clone() else { return };
        let opts = self.current_save_opts(&last, save_opts.as_ref());
        let completed = move |s: &Self| {
            if is_region_capture {
                s.emit_capture_completed(is_delay_capture, if do_save { "save" } else { "copy" },
                    opts.format.ext(), opts.scale_mode == ink_domain::output::ScaleMode::Logical1x,
                    save_opts.is_some(), was_annotated, mosaic_used);
            }
        };
        self.deliver_capture_output(last, opts, do_copy, do_save, to_draw, partial, completed);
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn deliver_capture_output(
        &mut self,
        last: LastCapture,
        opts: SaveImageOpts,
        copy: bool,
        save: bool,
        can_draw: bool,
        partial: bool,
        completed: impl FnOnce(&Self) + Send + 'static,
    ) {
        let save_ticket = save.then(|| {
            let (target, seq) = self.reserve_save_target_with_ext(&last.target_folder, last.app.clone(), opts.format.ext());
            self.cap.save_req_seq += 1;
            ImageSaveTicket {
                req_seq: self.cap.save_req_seq,
                capture_id: last.id,
                pin_id: None,
                kind: SaveTicketKind::InitialCapture,
                folder: target.folder,
                stem: target.stem,
                date_dir: target.date_dir,
                w: last.w,
                h: last.h,
                bgra: last.bgra.clone(),
                app: last.app.clone(),
                hex: last.hex.clone(),
                thumb_url: last.thumb_url.clone(),
                occluded_included: last.occluded_included,
                monitor_id: last.monitor_id,
                opts,
                source: last.source,
                target_folder: last.target_folder.clone(),
                can_draw,
                copied: false,
                is_toast_trigger: false,
                expected_toast_id: None,
                seq: Some(seq),
                attribution: last.attribution.clone(),
            }
        });
        let content = ClipboardContent::image(&last);
        let session = self.session_seq;
        let finish = move |s: &mut Self, result: Result<(), String>| {
            let current = s.cap.last.as_mut().filter(|c| c.id == last.id);
            let latest = current.is_some() && session == s.session_seq;
            let copied = copy && result.is_ok();
            if let Some(cur) = current {
                cur.copied |= copied;
            }
            if let Err(e) = &result {
                if latest {
                    s.window_notice_jit_armed = false;
                    s.copy_error("capture", e);
                }
            }
            if partial && latest && result.is_ok() {
                s.island(IslandEvent::new(IslandKind::Info, s.t("island.capture.scrollPartial")));
            }
            if save || copied {
                completed(s);
            }
            if let Some(mut ticket) = save_ticket {
                ticket.copied = copied;
                s.dispatch_image_save(ticket);
            } else if latest && copied {
                let ev = s.make_toast_event(CaptureToastKind::Copy, &last, false, false, can_draw);
                s.emit_capture_toast(ev);
                if std::mem::take(&mut s.window_notice_jit_armed) {
                    s.maybe_emit_window_key_notice_jit();
                }
            }
        };
        if copy {
            let _ = self.write_clipboard(content, finish);
        } else {
            finish(self, Ok(()));
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn emit_capture_completed(
        &self,
        delay_capture: bool,
        output: &'static str,
        format: &'static str,
        scale_1x: bool,
        override_used: bool,
        annotated: bool,
        mosaic_used: bool,
    ) {
        self.track(
            crate::ports::TelemetryEvent::activity("capture_completed", Some("capture_region"))
                .prop("kind", if delay_capture { "delay" } else { "region" })
                .prop("output", output)
                .prop("format", format)
                .prop("scale_1x", scale_1x)
                .prop("override_used", override_used)
                .prop("annotated", annotated)
                .prop("mosaic_used", mosaic_used)
                .prop("smart_pick", "auto")
                .prop("level_moves", "0")
                .prop("magnet_off", !self.settings.bool("capture.magnet")),
        );
    }

    /// [판서로]에 넘길 것: 범위 가운데가 속한 모니터(없으면 가까운 모니터)와 그 모니터 정지 프레임(Arc 복제 — 픽셀 복사 없음).
    fn handoff_of(&self, rect: PhysRect) -> Option<CaptureHandoff> {
        let snap = self.snapshot.as_ref()?;
        let center = PhysPoint { x: rect.x + rect.w / 2, y: rect.y + rect.h / 2 };
        let mon = snap.layout.monitor_at(center).or_else(|| snap.layout.nearest(center))?;
        let frame = self.cap.frames.iter().find(|f| f.monitor_id == mon.id).cloned();
        Some(CaptureHandoff { rect, monitor_id: mon.id, layout_fingerprint: snap.layout.fingerprint(), frame, at: Instant::now() })
    }

    /// [판서로] 프레임을 30초 넘게 쥐고 있으면 놓는다(어댑터가 결과 섬을 띄운 뒤 그만큼 지나 부른다). 놓았으면 true.
    /// 범위는 남겨 둔다 — 그 뒤 [판서로]는 지금 화면을 새로 찍는다.
    pub fn expire_capture_frame(&mut self) -> bool {
        self.expire_capture_frame_at(Instant::now())
    }

    /// `now` = 지금 시각(시험은 30초 뒤를 준다).
    pub fn expire_capture_frame_at(&mut self, now: Instant) -> bool {
        match self.cap.handoff.as_mut() {
            Some(h) if h.frame.is_some() && now.saturating_duration_since(h.at) >= CAPTURE_FRAME_TTL => {
                h.frame = None;
                true
            }
            _ => false,
        }
    }

    /// [판서로]가 정지 프레임을 쥐고 있는지(시험·진단).
    pub fn capture_frame_held(&self) -> bool {
        self.cap.handoff.as_ref().is_some_and(|h| h.frame.is_some())
    }

    /// 확정한 범위의 결과 그림(정지 이미지 자르기 + 커서 합성)과 그 자리 앱 이름(파일 이름 {app}).
    fn render_rect(&self, rect: PhysRect) -> Option<(u32, u32, Vec<u8>, Option<String>)> {
        Some(
            self.rect_source(rect)?
                .render(rect, self.cap.annot.layer.as_ref()),
        )
    }

    fn rect_source(&self, rect: PhysRect) -> Option<RectSource> {
        let snap = self.snapshot.as_ref()?;
        let frames = self.cap.frames.iter().filter_map(|frame| {
            let monitor = snap.layout.monitors.iter().find(|m| m.id == frame.monitor_id)?;
            Some((monitor.bounds, frame.clone()))
        }).collect();
        let toggled = self.cap.selector.as_ref().is_some_and(|s| s.cursor_included());
        let cursor = if self.settings.bool("capture.cursor") != toggled { self.cap.cursor.clone() } else { None };
        let center = PhysPoint { x: rect.x + rect.w / 2, y: rect.y + rect.h / 2 };
        let on_synth = snap.layout.nearest(center).is_some_and(|m| self.cap.synthetic_monitors.contains(&m.id));
        let app = if on_synth {
            None
        } else {
            snap.window_at(center, true).map(|w| w.exe.trim_end_matches(".exe").to_string()).filter(|s| !s.is_empty())
        };
        Some(RectSource { frames, cursor, app })
    }

    /// 범위 기록(사각형만 — R·쉼표·마침표로 다시 고르기).
    pub(crate) fn remember_range(&mut self, rect: PhysRect) {
        let Some(snap) = self.snapshot.as_ref() else { return };
        let mode_name = self.cap.selector.as_ref().map(|s| s.mode_name()).unwrap_or("drag");
        let layout = snap.layout.fingerprint();
        let max = self.history_max_for_trim();
        self.cap.ranges.push(HistoryEntry { rect, layout, mode: mode_name.into(), at: self.ports.clock.unix() }, max);
        if self.ensure_settings_persisted() {
            if let Ok(v) = serde_json::to_value(&self.cap.ranges) {
                let _ = self.ports.store.save_section("history", &v);
            }
        }
    }

    pub(crate) fn total_pin_pixels(&self) -> u64 {
        self.cap.pins.values().map(PinRecord::pixel_count).sum()
    }

    fn pin_monitor_for(&self, layout: &ink_domain::geometry::MonitorLayout, cursor: PhysPoint) -> Option<Monitor> {
        layout.monitor_at(cursor).or_else(|| layout.nearest(cursor)).or_else(|| layout.primary()).cloned()
    }

    fn emit_pin_limit_island(&self, text: String) {
        let btn = self.t("tray.action.closeAll");
        self.island(IslandEvent::new(IslandKind::Problem, text).button(&btn, "pins.closeAll", None));
    }

    fn visible_pin_logical_origins(&self, monitor: &Monitor) -> Vec<LogicalPoint> {
        self.ports
            .pins
            .visible_origins()
            .into_iter()
            .map(|p| monitor.to_local_logical(p))
            .collect()
    }

    #[allow(clippy::too_many_arguments)]
    fn make_pin_capture(
        &mut self,
        w: u32,
        h: u32,
        bgra: Arc<Vec<u8>>,
        app: Option<String>,
        monitor_id: Option<u32>,
        has_alpha: bool,
        source_scale: f64,
        scale_known: bool,
        spans_mixed_dpi: bool,
        attribution: Option<String>,
    ) -> LastCapture {
        self.cap.capture_seq += 1;
        LastCapture {
            id: self.cap.capture_seq,
            w,
            h,
            bgra,
            app,
            hex: None,
            source: CaptureToastSource::Pin,
            target_folder: self.resolve_capture_folder(false),
            output_profile: OutputProfile::Default,
            saved_path: None,
            saved_name: None,
            saved_bytes: None,
            saved_format: None,
            saved_width: None,
            saved_height: None,
            saved_quality: None,
            saved_scale_mode: None,
            thumb_url: None,
            copied: false,
            occluded_included: false,
            monitor_id,
            has_alpha,
            source_scale,
            scale_known,
            spans_mixed_dpi,
            attribution,
        }
    }

    /// 전역 `pin` 단축키/트레이 요청: 잠금 안에서 상태·상한·중복만 빠르게 판정하고 티켓을 발급한다.
    pub fn request_clipboard_pin(&mut self, pressed: Instant) -> crate::service::HotkeyOutcome {
        if self.ports.probe.secure_desktop() {
            return crate::service::HotkeyOutcome::Ignored;
        }
        if matches!(self.mode, Mode::Capture { .. } | Mode::Draw { .. }) || self.cap.scroll.is_some() {
            log::debug!("pin ignored during capture/draw/scroll mode");
            return crate::service::HotkeyOutcome::Ignored;
        }
        if self.cap.pins.len() >= pin_math::MAX_PINS {
            self.emit_pin_limit_island(self.tf("island.pin.limitReached", &[("max", &pin_math::MAX_PINS)]));
            return crate::service::HotkeyOutcome::Pin;
        }
        let pressed_ms = pressed.saturating_duration_since(self.epoch).as_millis() as u64;
        if self
            .cap
            .pin_read_inflight
            .as_ref()
            .is_some_and(|op| !op.is_expired(pressed_ms))
        {
            return crate::service::HotkeyOutcome::Pin;
        }

        let layout = self.ports.monitors.layout();
        let cursor = self.ports.monitors.cursor();
        let (target_monitor_id, target_scale_milli) = self
            .pin_monitor_for(&layout, cursor)
            .map(|m| (m.id, (m.scale * 1000.0).round() as u32))
            .unwrap_or((0, 1000));

        self.cap.pin_read_seq += 1;
        let seq = self.cap.pin_read_seq;
        self.cap.pin_read_inflight = Some(PendingOp::new(
            self.cap.pin_epoch,
            seq,
            pressed_ms.saturating_add(5_000),
            (),
        ));
        crate::service::HotkeyOutcome::PinFromClipboard(PinReadTicket {
            seq,
            epoch: self.cap.pin_epoch,
            cursor,
            target_monitor_id,
            target_scale_milli,
            pressed,
        })
    }

    /// 비동기 클립보드 워커가 읽은 결과를 메인 스레드에서 검증 후 핀 창으로 생성한다.
    pub fn commit_clipboard_pin(&mut self, ticket: PinReadTicket, result: ClipboardPinRead) -> bool {
        let Some(op) = &self.cap.pin_read_inflight else { return false };
        if !op.matches_response(ticket.epoch, ticket.seq) {
            return false;
        }
        self.cap.pin_read_inflight = None;

        if self.cap.pin_epoch != ticket.epoch {
            return false;
        }
        if matches!(self.mode, Mode::Capture { .. } | Mode::Draw { .. }) {
            return false;
        }

        let live_zoom = matches!(self.mode, Mode::LiveZoom { .. });
        self.create_pin_from_read(
            ticket.cursor,
            Some(ticket.target_monitor_id),
            result,
            live_zoom,
            "clipboard",
        )
    }

    /// 클립보드 보관함 우클릭 [화면에 고정]에서 선택한 항목으로 즉시 핀 창을 만든다.
    pub fn pin_from_vault(&mut self, result: ClipboardPinRead) -> bool {
        if matches!(self.mode, Mode::Capture { .. } | Mode::Draw { .. }) {
            return false;
        }
        let cursor = self.ports.monitors.cursor();
        let live_zoom = matches!(self.mode, Mode::LiveZoom { .. });
        self.create_pin_from_read(cursor, None, result, live_zoom, "clipboard_vault")
    }

    fn create_pin_from_read(
        &mut self,
        cursor: PhysPoint,
        target_monitor_id: Option<u32>,
        result: ClipboardPinRead,
        live_zoom: bool,
        telemetry_source: &str,
    ) -> bool {
        let notify_info = |svc: &Self, key: &str| {
            if !live_zoom {
                svc.island(IslandEvent::new(IslandKind::Info, svc.t(key)).variant("pin"));
            }
        };
        let notify_problem = |svc: &Self, key: &str| {
            if !live_zoom {
                svc.island(IslandEvent::new(IslandKind::Problem, svc.t(key)));
            }
        };

        match result {
            ClipboardPinRead::Empty => {
                log::info!("pin skipped: clipboard empty");
                notify_info(self, "island.pin.clipboardEmpty");
                return false;
            }
            ClipboardPinRead::UnsupportedFile => {
                log::info!("pin skipped: unsupported file");
                notify_info(self, "island.pin.clipboardUnsupportedFile");
                return false;
            }
            ClipboardPinRead::RemoteFile => {
                log::info!("pin skipped: remote or icloud file");
                notify_info(self, "island.pin.clipboardRemoteFile");
                return false;
            }
            ClipboardPinRead::Concealed => {
                log::info!("pin skipped: concealed clipboard");
                notify_info(self, "island.pin.clipboardConcealed");
                return false;
            }
            ClipboardPinRead::AccessDenied => {
                log::info!("pin skipped: clipboard access denied");
                notify_problem(self, "island.pin.clipboardAccessDenied");
                return false;
            }
            ClipboardPinRead::TooLarge => {
                log::info!("pin skipped: clipboard too large");
                notify_problem(self, "island.pin.clipboardTooLarge");
                return false;
            }
            ClipboardPinRead::TimedOut => {
                log::info!("pin skipped: clipboard read timed out");
                notify_problem(self, "island.pin.clipboardTimeout");
                return false;
            }
            ClipboardPinRead::Error(e) => {
                log::warn!("clipboard pin read failed: {e}");
                notify_problem(self, "island.capture.pinError");
                return false;
            }
            _ => {}
        }

        if self.cap.pins.len() >= pin_math::MAX_PINS {
            if !live_zoom {
                self.emit_pin_limit_island(self.tf("island.pin.limitReached", &[("max", &pin_math::MAX_PINS)]));
            }
            return false;
        }

        let layout = self.ports.monitors.layout();
        let Some(monitor) = target_monitor_id
            .and_then(|id| layout.monitors.iter().find(|m| m.id == id).cloned())
            .or_else(|| self.pin_monitor_for(&layout, cursor))
        else {
            notify_problem(self, "island.capture.pinError");
            return false;
        };

        let work_logical = LogicalRect {
            x: 0.0,
            y: 0.0,
            w: monitor.work.w as f64 / monitor.scale,
            h: monitor.work.h as f64 / monitor.scale,
        };
        let work_origin = monitor.to_local_logical(PhysPoint { x: monitor.work.x, y: monitor.work.y });
        let work_local = LogicalRect { x: work_origin.x, y: work_origin.y, w: work_logical.w, h: work_logical.h };
        let cursor_local = monitor.to_local_logical(cursor);
        let existing_origins = self.visible_pin_logical_origins(&monitor);

        let content_kind = match &result {
            ClipboardPinRead::Image { .. } => pin_math::PinContentKind::Image,
            ClipboardPinRead::Color(_) => pin_math::PinContentKind::Color,
            ClipboardPinRead::Text { .. } => pin_math::PinContentKind::Text,
            _ => return false,
        };
        let prefs = self.pin_style_prefs();
        let theme_id = self.cap.pin_theme_picker.pick(&prefs, content_kind);
        let image_frame = prefs.image_frame.clone();
        let layout_rev: u64 = 1;

        let (kind_tag, content, base_logical, zoom, show_immediately, fit_stage, open_kind) = match result {
            ClipboardPinRead::Image { w, h, bgra, has_alpha, encoded_png } => {
                let px_count = u64::from(w) * u64::from(h);
                if w == 0 || h == 0 || w > pin_math::MAX_PIN_DIM || h > pin_math::MAX_PIN_DIM || px_count > pin_math::MAX_PIN_PIXELS {
                    notify_problem(self, "island.pin.clipboardTooLarge");
                    return false;
                }
                if self.total_pin_pixels().saturating_add(px_count) > pin_math::MAX_TOTAL_PIN_PIXELS {
                    if !live_zoom {
                        self.emit_pin_limit_island(self.t("island.pin.memoryLimit"));
                    }
                    return false;
                }
                let (base_logical, zoom) = pin_math::normalize_clipboard_image_base(w, h, monitor.scale, (work_local.w, work_local.h));
                let capture = self.make_pin_capture(
                    w,
                    h,
                    bgra.clone(),
                    None,
                    Some(monitor.id),
                    has_alpha,
                    monitor.scale,
                    true,
                    false,
                    None,
                );
                (
                    "image",
                    PinContent::Image { capture: Box::new(capture), has_alpha },
                    base_logical,
                    zoom,
                    !live_zoom,
                    FitStage::Fixed,
                    PinOpenKind::Image { w, h, bgra, has_alpha, encoded_png },
                )
            }
            ClipboardPinRead::Color(color) => (
                "color",
                PinContent::Color(color.clone()),
                pin_math::COLOR_CARD_LOGICAL,
                100,
                !live_zoom,
                FitStage::Fixed,
                PinOpenKind::Color { color },
            ),
            ClipboardPinRead::Text { full, display, truncated_lines, truncated_chars } => (
                "text",
                PinContent::Text { full },
                pin_math::TEXT_CARD_MAX_LOGICAL,
                100,
                false, // WebView DOM 측정 후 `pin_fit`에서 최종 배치·표시
                FitStage::Unmeasured,
                PinOpenKind::Text { display, truncated_lines, truncated_chars, await_fit: true },
            ),
            _ => return false,
        };

        let frame_logical = pin_math::frame_logical_size(base_logical, zoom);
        let placed_local = pin_math::place_pin_logical(cursor_local, frame_logical, work_local, &existing_origins);
        let rect_phys = monitor.rect_to_physical(&placed_local);

        self.cap.pin_seq += 1;
        let id = self.cap.pin_seq;
        let spec = PinOpenSpec {
            kind: open_kind,
            rect: rect_phys,
            base_logical,
            zoom,
            show_immediately,
            target_monitor_id: monitor.id,
            target_scale: monitor.scale,
            anchor_cursor: cursor,
            theme_id: theme_id.clone(),
            image_frame: image_frame.clone(),
            layout_rev,
        };

        match self.ports.pins.open(id, spec) {
            Ok(()) => {
                log::info!(
                    "pin open #{id} source={telemetry_source} kind={kind_tag} theme={theme_id} logical={:.0}x{:.0} zoom={zoom} immediate={show_immediately}",
                    base_logical.0,
                    base_logical.1
                );
                self.track(
                    crate::ports::TelemetryEvent::activity("pin_created", Some("pin"))
                        .prop("source", telemetry_source)
                        .prop("kind", kind_tag)
                        .prop("theme", theme_id.clone())
                        .prop("frame", image_frame.clone()),
                );
                self.cap.pins.insert(
                    id,
                    PinRecord {
                        content,
                        visible: true,
                        deferred_show: live_zoom,
                        natural_logical: base_logical,
                        base_logical,
                        anchor_cursor: cursor,
                        target_monitor_id: monitor.id,
                        fit_stage,
                        theme_id,
                        image_frame,
                        layout_rev,
                    },
                );
                self.emit_state();
                true
            }
            Err(e) => {
                log::warn!("clipboard pin open failed: {e}");
                self.track_error("pin", "clipboard_open_failed");
                notify_problem(self, "island.capture.pinError");
                false
            }
        }
    }

    fn pin_style_prefs(&self) -> pin_math::PinStylePrefs {
        pin_math::PinStylePrefs::from_get(|p| self.settings.get(p))
    }

    /// 설정 변경 시 열려 있는(숨김 포함) 모든 핀의 테마/프레임을 규칙에 맞게 다시 맞추고 실시간 브로드캐스트한다.
    pub(crate) fn on_pin_style_settings_changed(&mut self) {
        if self.cap.pins.is_empty() {
            return;
        }
        let prefs = self.pin_style_prefs();
        let mut updates = Vec::new();
        for (&id, rec) in &mut self.cap.pins {
            let kind = rec.content_kind();
            let next_theme = self.cap.pin_theme_picker.reconcile_open(&rec.theme_id, &prefs, kind);
            let next_frame = prefs.image_frame.clone();
            if next_theme != rec.theme_id || next_frame != rec.image_frame {
                rec.theme_id = next_theme.clone();
                rec.image_frame = next_frame.clone();
                rec.layout_rev += 1;
                updates.push((id, next_theme, next_frame, rec.layout_rev));
            }
        }
        if !updates.is_empty() {
            self.ports.pins.update_style(&updates);
        }
    }

    /// 비동기 창 생성 실패 시 예약된 핀 레코드·개수·픽셀 예산을 즉시 롤백한다.
    pub fn on_pin_open_failed(&mut self, id: u64) {
        if self.cap.pins.remove(&id).is_some() {
            self.emit_state();
            if !matches!(self.mode, Mode::LiveZoom { .. }) {
                self.island(IslandEvent::new(IslandKind::Problem, self.t("island.pin.openFailed")));
            }
        }
    }

    /// 우클릭 메뉴 [모두 숨기기]: 멱등하게 보이는 핀만 전부 숨긴다(이미 모두 숨겨져 있으면 아무 일도 안 함).
    pub fn hide_all_pins(&mut self) -> usize {
        if self.ports.probe.secure_desktop() {
            return 0;
        }
        let ids: Vec<u64> = self
            .cap
            .pins
            .iter()
            .filter_map(|(&id, rec)| rec.visible.then_some(id))
            .collect();
        if ids.is_empty() {
            return 0;
        }
        let total = self.cap.pins.len() as u64;
        for id in &ids {
            if let Some(rec) = self.cap.pins.get_mut(id) {
                rec.visible = false;
                rec.deferred_show = false;
            }
        }
        self.ports.pins.set_visible(&ids, false);
        self.track(crate::ports::TelemetryEvent::activity("pin_action", Some("pin")).prop("action", "hide_all"));
        self.emit_state();
        if !matches!(self.mode, Mode::LiveZoom { .. }) {
            let mut ev = IslandEvent::new(IslandKind::Info, self.tp("island.pin.hidden", total)).variant("pin");
            if let Some(k) = self.key_text("pinToggle") {
                ev = ev.hints(&[(&k, &self.t("shortcuts.slot.pinToggle"))]);
            }
            self.island(ev);
        }
        ids.len()
    }

    /// 전역 `pinToggle` / 트레이 줄 클릭: 보이는 핀이 하나라도 있으면 전부 숨기고, 전부 숨김 상태면 다시 보인다.
    pub fn toggle_pins_visibility(&mut self) -> crate::service::HotkeyOutcome {
        if self.ports.probe.secure_desktop() {
            return crate::service::HotkeyOutcome::Ignored;
        }
        if matches!(self.mode, Mode::Capture { .. } | Mode::Draw { .. }) {
            log::debug!("pinToggle ignored during capture/draw mode");
            return crate::service::HotkeyOutcome::Ignored;
        }
        let live_zoom = matches!(self.mode, Mode::LiveZoom { .. });
        if self.cap.pins.is_empty() {
            if !live_zoom {
                self.island(IslandEvent::new(IslandKind::Info, self.t("island.pin.none")).variant("pin"));
            }
            return crate::service::HotkeyOutcome::Pin;
        }

        let any_visible = self.cap.pins.values().any(|p| p.visible);
        let ids: Vec<u64> = self.cap.pins.keys().copied().collect();
        let count = ids.len() as u64;
        log::info!("pin toggle: {} {} pin(s)", if any_visible { "hide" } else { "show" }, count);
        if any_visible {
            for rec in self.cap.pins.values_mut() {
                rec.visible = false;
                rec.deferred_show = false;
            }
            self.ports.pins.set_visible(&ids, false);
            self.track(crate::ports::TelemetryEvent::activity("pin_action", Some("pin")).prop("action", "hide_all"));
            self.emit_state();
            if !live_zoom {
                let mut ev = IslandEvent::new(IslandKind::Info, self.tp("island.pin.hidden", count)).variant("pin");
                if let Some(k) = self.key_text("pinToggle") {
                    ev = ev.hints(&[(&k, &self.t("shortcuts.slot.pinToggle"))]);
                }
                self.island(ev);
            }
        } else {
            let mut show_ids = Vec::with_capacity(ids.len());
            for (&id, rec) in &mut self.cap.pins {
                rec.visible = true;
                rec.deferred_show = live_zoom;
                if !live_zoom && (rec.fit_ready() || !matches!(rec.content, PinContent::Text { .. })) {
                    show_ids.push(id);
                }
            }
            if !live_zoom {
                let layout = self.ports.monitors.layout();
                self.ports.pins.rescue(&layout);
                if !show_ids.is_empty() {
                    self.ports.pins.set_visible(&show_ids, true);
                }
                self.island(IslandEvent::new(IslandKind::Info, self.tp("island.pin.shown", count)).variant("pin"));
            }
            self.track(crate::ports::TelemetryEvent::activity("pin_action", Some("pin")).prop("action", "show_all"));
            self.emit_state();
        }
        crate::service::HotkeyOutcome::Pin
    }

    /// 텍스트 핀이 WebView DOM으로 실측한 CSS 크기를 받아 배치·표시한다.
    /// `provisional = true`(800ms 워치독)가 먼저 와도, 이후 실제 DOM 실측(`provisional = false`)은 1회 추가 정밀 보정한다.
    pub fn pin_fit(&mut self, id: u64, css_w: f64, css_h: f64) {
        self.pin_fit_with_stage(id, css_w, css_h, false);
    }

    pub fn pin_fit_provisional(&mut self, id: u64, css_w: f64, css_h: f64) {
        self.pin_fit_with_stage(id, css_w, css_h, true);
    }

    fn pin_fit_with_stage(&mut self, id: u64, css_w: f64, css_h: f64, provisional: bool) {
        let Some(existing) = self.cap.pins.get(&id).cloned() else { return };
        match existing.fit_stage {
            FitStage::MeasuredFit | FitStage::Fixed => return,
            FitStage::ProvisionalFit if provisional => return,
            FitStage::ProvisionalFit | FitStage::Unmeasured => {}
        }
        let layout = self.ports.monitors.layout();
        let Some(monitor) = layout
            .monitors
            .iter()
            .find(|m| m.id == existing.target_monitor_id && m.bounds.contains(existing.anchor_cursor))
            .cloned()
            .or_else(|| self.pin_monitor_for(&layout, existing.anchor_cursor))
        else {
            return;
        };
        let work_w = monitor.work.w as f64 / monitor.scale;
        let work_h = monitor.work.h as f64 / monitor.scale;
        let Some((fit_w, fit_h)) = pin_math::clamp_text_fit(css_w, css_h, (work_w, work_h)) else { return };

        let rect_phys = if existing.fit_stage == FitStage::ProvisionalFit {
            let (cur_pos, cur_zoom) = self
                .ports
                .pins
                .current_rect_and_zoom(id)
                .map(|(r, z)| (PhysPoint { x: r.x, y: r.y }, z))
                .unwrap_or((existing.anchor_cursor, 100));
            let Some(r) = pin_math::clamp_pin_resize_at(cur_pos, (fit_w, fit_h), cur_zoom, &layout) else { return };
            r
        } else {
            let work_origin = monitor.to_local_logical(PhysPoint { x: monitor.work.x, y: monitor.work.y });
            let work_local = LogicalRect { x: work_origin.x, y: work_origin.y, w: work_w, h: work_h };
            let cursor_local = monitor.to_local_logical(existing.anchor_cursor);
            let existing_origins = self.visible_pin_logical_origins(&monitor);
            let placed_local = pin_math::place_pin_logical(cursor_local, (fit_w, fit_h), work_local, &existing_origins);
            monitor.rect_to_physical(&placed_local)
        };

        let suspended = matches!(self.mode, Mode::Capture { .. } | Mode::Draw { .. } | Mode::LiveZoom { .. });
        let show = existing.visible && !suspended;
        let next_stage = if provisional { FitStage::ProvisionalFit } else { FitStage::MeasuredFit };
        log::info!("pin fit #{id} stage={next_stage:?} css={css_w:.0}x{css_h:.0} -> {fit_w:.0}x{fit_h:.0} show={show}");
        if let Some(rec) = self.cap.pins.get_mut(&id) {
            rec.natural_logical = (fit_w, fit_h);
            rec.base_logical = (fit_w, fit_h);
            rec.fit_stage = next_stage;
            rec.deferred_show = existing.visible && suspended;
        }
        self.ports.pins.apply_fit(id, rect_phys, (fit_w, fit_h), show, provisional);
    }

    /// 8방향 드래그 리사이즈 확정 결과를 서비스 상태 원본에 반영한다(`natural_logical`은 불변 유지).
    pub fn pin_resize_commit(&mut self, id: u64, base_logical: (f64, f64)) {
        if !base_logical.0.is_finite() || !base_logical.1.is_finite() {
            return;
        }
        if let Some(rec) = self.cap.pins.get_mut(&id) {
            rec.base_logical = base_logical;
        }
    }

    /// 핀 크기·배율을 원본 100%(`natural_logical`)로 되돌린다(창 중심 유지·작업 영역 클램핑).
    pub fn pin_reset_size(&mut self, id: u64) -> Option<(PhysRect, (f64, f64))> {
        let natural = self.cap.pins.get(&id)?.natural_logical;
        let layout = self.ports.monitors.layout();
        let cur_rect = self.ports.pins.current_rect_and_zoom(id).map(|(r, _)| r);
        let center = cur_rect
            .map(|r| PhysPoint { x: r.x + r.w / 2, y: r.y + r.h / 2 })
            .or_else(|| self.cap.pins.get(&id).map(|r| r.anchor_cursor))?;
        let monitor = layout
            .monitor_at(center)
            .or_else(|| layout.nearest(center))
            .or_else(|| layout.primary())?;
        let scale = monitor.scale.max(0.5);
        let (fw, fh) = pin_math::frame_logical_size(natural, 100);
        let w = ((fw * scale).round() as i32).max(1).min(monitor.work.w.max(1));
        let h = ((fh * scale).round() as i32).max(1).min(monitor.work.h.max(1));
        let max_x = (monitor.work.right() - w).max(monitor.work.x);
        let max_y = (monitor.work.bottom() - h).max(monitor.work.y);
        let x = (center.x - w / 2).clamp(monitor.work.x, max_x);
        let y = (center.y - h / 2).clamp(monitor.work.y, max_y);
        let rect_phys = PhysRect::new(x, y, w, h);
        if let Some(rec) = self.cap.pins.get_mut(&id) {
            rec.base_logical = natural;
        }
        self.ports.pins.apply_resize(id, rect_phys, natural, 100);
        Some((rect_phys, natural))
    }

    /// 텍스트 핀에서 드래그로 선택한 일부분만 OS 클립보드에 복사한다(비어 있으면 전체 원본 fallback).
    pub fn pin_copy_text_slice(&mut self, id: u64, text: &str) -> Result<(), String> {
        self.pin_copy_request(id, false, Some(text.to_owned()), |_| {})
    }

    /// 텍스트 핀의 전체 원문(최대 64 KiB)을 조회한다(표시 상한으로 잘린 핀 편집 시 원문 유실 방지).
    pub fn pin_full_text(&self, id: u64) -> Option<String> {
        match &self.cap.pins.get(&id)?.content {
            PinContent::Text { full } => Some(full.clone()),
            _ => None,
        }
    }

    /// 텍스트 핀 본문을 수정해 서비스 원본(`full`)과 호스트 표시 저장소를 동기화한다.
    pub fn pin_update_text(&mut self, id: u64, raw: &str) -> Result<PinTextUpdate, String> {
        let Some(rec) = self.cap.pins.get_mut(&id) else {
            return Err("pin not found".into());
        };
        let PinContent::Text { full } = &mut rec.content else {
            return Err("pin is not text".into());
        };
        let normalized = pin_math::normalize_pin_text_edit(raw);
        *full = normalized.full;
        self.ports.pins.update_text(
            id,
            normalized.display.clone(),
            normalized.truncated_lines,
            normalized.truncated_chars,
        );
        Ok(PinTextUpdate {
            display: normalized.display,
            truncated_lines: normalized.truncated_lines,
            truncated_chars: normalized.truncated_chars,
            trimmed_bytes: normalized.trimmed_bytes,
        })
    }

    /// 테마·프레임 변경 후 텍스트 핀이 새 레이아웃을 재측정해 제자리 크기만 갱신한다(위치·배율 유지).
    pub fn pin_reflow(&mut self, id: u64, layout_rev: u64, css_w: f64, css_h: f64) {
        let Some(existing) = self.cap.pins.get(&id).cloned() else { return };
        if existing.layout_rev != layout_rev || !existing.fit_ready() {
            return;
        }
        if !matches!(existing.content, PinContent::Text { .. }) {
            return;
        }
        let layout = self.ports.monitors.layout();
        let (cur_pos, cur_zoom) = self
            .ports
            .pins
            .current_rect_and_zoom(id)
            .map(|(r, z)| (PhysPoint { x: r.x, y: r.y }, z))
            .unwrap_or((existing.anchor_cursor, 100));
        let Some(monitor) = layout
            .monitor_at(cur_pos)
            .or_else(|| layout.nearest(cur_pos))
            .or_else(|| layout.primary())
        else {
            return;
        };
        let work_w = monitor.work.w as f64 / monitor.scale;
        let work_h = monitor.work.h as f64 / monitor.scale;
        let Some((fit_w, fit_h)) = pin_math::clamp_text_fit(css_w, css_h, (work_w, work_h)) else { return };
        let Some(rect_phys) = pin_math::clamp_pin_resize_at(cur_pos, (fit_w, fit_h), cur_zoom, &layout) else { return };
        if let Some(rec) = self.cap.pins.get_mut(&id) {
            rec.base_logical = (fit_w, fit_h);
            rec.fit_stage = FitStage::MeasuredFit;
        }
        self.ports.pins.apply_reflow(id, rect_phys, (fit_w, fit_h), layout_rev);
    }

    /// LiveZoom/Capture/Draw 종료 후 Idle/Recording으로 돌아왔을 때 보류해 둔 핀을 일괄 표시한다.
    pub(crate) fn flush_deferred_pins(&mut self) {
        if !matches!(self.mode, Mode::Idle | Mode::Recording { .. }) {
            return;
        }
        let mut ids = Vec::new();
        for (id, rec) in &mut self.cap.pins {
            if rec.visible && rec.deferred_show {
                rec.deferred_show = false;
                if rec.fit_ready() || !matches!(rec.content, PinContent::Text { .. }) {
                    ids.push(*id);
                }
            }
        }
        if !ids.is_empty() {
            let layout = self.ports.monitors.layout();
            self.ports.pins.rescue(&layout);
            self.ports.pins.set_visible(&ids, true);
        }
    }

    /// 툴바 [고정](R-CAP-29): 고른 범위를 원래 자리에 떠 있는 그림 창으로. 모드는 끝난다.
    fn pin_rect(&mut self, rect: PhysRect) {
        let Some((w, h, px, app)) = self.render_rect(rect) else { return };
        let was_annotated = self.annotated();
        let mosaic_used = self.cap.annot.layer.as_ref().is_some_and(|l| !l.mosaics.is_empty());
        let attribution = self.cap.annot.layer.as_ref().and_then(|l| l.attribution.clone());
        let is_delay_capture = self.cap.delay_capture;
        let pin_layout = self.snapshot.as_ref().map(|s| s.layout.clone()).unwrap_or_else(|| self.ports.monitors.layout());
        let (source_scale, scale_known, spans_mixed_dpi) = Self::capture_scale_for_rect(rect, &pin_layout);
        let has_alpha = image::has_any_transparency(&px);
        self.remember_range(rect);
        if let Some(snap) = self.snapshot.as_ref() {
            self.cap.repeat = Some(crate::capture_extra::RepeatTarget::Region {
                rect,
                layout: snap.layout.fingerprint(),
                source: CaptureToastSource::Region,
                quick_policy: false,
                polygon: None,
            });
        }
        self.end_capture();
        // 확대 중 F1에서 고정하면 확대로 돌아온다 — 클립보드 핀처럼 확대를 끝낼 때(flush_deferred_pins) 보인다
        let defer_show = matches!(self.mode, Mode::LiveZoom { .. });

        if self.cap.pins.len() >= pin_math::MAX_PINS {
            self.emit_pin_limit_island(self.tf("island.pin.limitReached", &[("max", &pin_math::MAX_PINS)]));
            return;
        }
        let px_count = u64::from(w) * u64::from(h);
        if self.total_pin_pixels().saturating_add(px_count) > pin_math::MAX_TOTAL_PIN_PIXELS {
            self.emit_pin_limit_island(self.t("island.pin.memoryLimit"));
            return;
        }

        let layout = self.ports.monitors.layout();
        let center = PhysPoint { x: rect.x + rect.w / 2, y: rect.y + rect.h / 2 };
        let origin_monitor = self.pin_monitor_for(&layout, center);
        let origin_scale = origin_monitor.as_ref().map_or(1.0, |m| m.scale).max(0.5);
        let target_monitor_id = origin_monitor.as_ref().map_or(0, |m| m.id);
        let base_logical = (w as f64 / origin_scale, h as f64 / origin_scale);
        let prefs = self.pin_style_prefs();
        let theme_id = self.cap.pin_theme_picker.pick(&prefs, pin_math::PinContentKind::Image);
        let image_frame = prefs.image_frame.clone();
        let layout_rev: u64 = 1;

        self.cap.pin_seq += 1;
        let id = self.cap.pin_seq;
        let bgra = Arc::new(px);
        let spec = PinOpenSpec {
            kind: PinOpenKind::Image { w, h, bgra: bgra.clone(), has_alpha, encoded_png: None },
            rect,
            base_logical,
            zoom: 100,
            show_immediately: !defer_show,
            target_monitor_id,
            target_scale: origin_scale,
            anchor_cursor: center,
            theme_id: theme_id.clone(),
            image_frame: image_frame.clone(),
            layout_rev,
        };
        match self.ports.pins.open(id, spec) {
            Ok(()) => {
                let capture = self.make_pin_capture(
                    w,
                    h,
                    bgra,
                    app,
                    Some(target_monitor_id),
                    has_alpha,
                    source_scale,
                    scale_known,
                    spans_mixed_dpi,
                    attribution,
                );
                self.remember_capture(&capture);
                self.emit_capture_completed(is_delay_capture, "pin", "png", false, false, was_annotated, mosaic_used);
                self.track(
                    crate::ports::TelemetryEvent::activity("pin_created", Some("pin"))
                        .prop("source", "capture")
                        .prop("kind", "image")
                        .prop("theme", theme_id.clone())
                        .prop("frame", image_frame.clone()),
                );
                self.cap.pins.insert(
                    id,
                    PinRecord {
                        content: PinContent::Image { capture: Box::new(capture), has_alpha },
                        visible: true,
                        deferred_show: defer_show,
                        natural_logical: base_logical,
                        base_logical,
                        anchor_cursor: center,
                        target_monitor_id,
                        fit_stage: FitStage::Fixed,
                        theme_id,
                        image_frame,
                        layout_rev,
                    },
                );
                self.maybe_play_shutter_sound();
                self.emit_state();
            }
            Err(e) => {
                log::warn!("pin open failed: {e}");
                self.track_error("pin", "open_failed");
                self.island(IslandEvent::new(IslandKind::Problem, self.t("island.capture.pinError")));
            }
        }
    }

    /// 핀 닫기(더블클릭·Esc·메뉴). 좀비 창을 남기지 않기 위해 목록 유무와 무관하게 창 닫기를 요청한다.
    pub fn pin_close(&mut self, id: u64) {
        let removed = self.cap.pins.remove(&id).is_some();
        self.ports.pins.close(id);
        if removed {
            self.track(crate::ports::TelemetryEvent::activity("pin_action", Some("pin")).prop("action", "close"));
            self.emit_state();
        }
    }

    /// OS 창이 서비스 밖(⌘W·Alt+F4 등)에서 먼저 닫혔을 때 서비스 상태를 동기화한다.
    pub fn on_pin_window_destroyed(&mut self, id: u64) {
        if self.cap.pins.remove(&id).is_some() {
            self.emit_state();
        }
    }

    /// 핀 모두 닫기(메뉴·트레이). 닫은 개수.
    pub fn pin_close_all(&mut self) -> usize {
        self.cap.pin_epoch += 1;
        self.cap.pin_read_inflight = None;
        let ids: Vec<u64> = self.cap.pins.keys().copied().collect();
        for id in &ids {
            self.ports.pins.close(*id);
        }
        self.cap.pins.clear();
        if !ids.is_empty() {
            self.track(crate::ports::TelemetryEvent::activity("pin_action", Some("pin")).prop("action", "close_all"));
            self.emit_state();
        }
        ids.len()
    }

    /// 핀 메뉴 [복사] / 단축키 ⌘C (성공 여부를 반환해 UI가 거짓 체크를 띄우지 않게 한다).
    pub fn pin_copy(&mut self, id: u64) -> Result<(), String> {
        self.pin_copy_request(id, false, None, |_| {})
    }

    pub fn pin_copy_rgb(&mut self, id: u64) -> Result<(), String> {
        self.pin_copy_request(id, true, None, |_| {})
    }

    /// IPC는 큐 접수와 실제 복사 성공을 구별해 완료 후 응답한다.
    pub fn pin_copy_request(
        &mut self,
        id: u64,
        rgb: bool,
        selection: Option<String>,
        done: impl FnOnce(Result<(), String>) + Send + 'static,
    ) -> Result<(), String> {
        let Some(rec) = self.cap.pins.get(&id) else {
            done(Ok(()));
            return Ok(());
        };
        let track = selection.is_none();
        let selected = selection.filter(|t| !t.is_empty()).map(|t| t.replace("\r\n", "\n"));
        let content = selected.map_or_else(|| rec.content.clone(), |full| PinContent::Text { full });
        let (text, color) = match content {
            PinContent::Color(c) => (if rgb { c.rgb } else { c.hex }, true),
            _ if rgb => {
                done(Ok(()));
                return Ok(());
            }
            PinContent::Text { full } => (full, false),
            PinContent::Image { capture: p, has_alpha } => {
                let mut p = *p;
                p.has_alpha |= has_alpha;
                self.cap.capture_seq += 1;
                p.id = self.cap.capture_seq;
                return self.write_clipboard(ClipboardContent::image(&p), move |s, result| {
                    match &result {
                        Ok(()) => {
                            if s.cap.capture_seq == p.id {
                                let fallback = s.ports.overlay.recent_thumbnail_url(id);
                                p.thumb_url =
                                    Some(p.thumb_url.take().unwrap_or_else(|| s.preview_thumbnail(p.w, p.h, &p.bgra, fallback)));
                                p.copied = true;
                                p.saved_path = None;
                                p.saved_name = None;
                                p.saved_bytes = None;
                                p.saved_format = None;
                                p.saved_width = None;
                                p.saved_height = None;
                                p.saved_quality = None;
                                p.saved_scale_mode = None;
                                p.target_folder = s.resolve_capture_folder(false);
                                s.cap.handoff = None;
                                s.cap.last = Some(p.clone());
                                let ev = s.make_toast_event(CaptureToastKind::Copy, &p, false, false, false);
                                s.emit_capture_toast(ev);
                            }
                            s.track(crate::ports::TelemetryEvent::activity("pin_action", Some("pin")).prop("action", "copy"));
                        }
                        Err(e) => s.copy_error("pin", e),
                    }
                    done(result);
                });
            }
        };
        let label = color.then(|| text.clone());
        self.write_clipboard(ClipboardContent::Text(text), move |s, result| {
            match &result {
                Ok(()) => {
                    let text =
                        label.map_or_else(|| s.t("island.pin.textCopied"), |value| s.tf("island.capture.copiedHex", &[("hex", &value)]));
                    s.island(IslandEvent::new(IslandKind::Result, text).variant("result"));
                    if track {
                        s.track(
                            crate::ports::TelemetryEvent::activity("pin_action", Some("pin"))
                                .prop("action", if rgb { "copy_rgb" } else { "copy" }),
                        );
                    }
                }
                Err(e) => s.copy_error("pin", e),
            }
            done(result);
        })
    }

    /// 핀 메뉴·웹뷰 [저장] / 단축키 ⌘S — 백그라운드 워커 비동기 저장 및 늦은 핀 저장의 최신 캡처 덮어쓰기 차단(`B-08`).
    pub fn pin_save(&mut self, id: u64) {
        let Some(rec) = self.cap.pins.get(&id).cloned() else { return };
        let PinContent::Image { capture: p, has_alpha } = rec.content else { return };
        let mut p = *p;
        let folder = self.resolve_capture_folder(false);
        p.target_folder = folder.clone();
        let fallback = self.ports.overlay.recent_thumbnail_url(id);
        let thumb = p.thumb_url.clone().unwrap_or_else(|| self.preview_thumbnail(p.w, p.h, &p.bgra, fallback));
        self.cap.capture_seq += 1;
        let cap_id = self.cap.capture_seq;
        let mut opts = self.current_save_opts(&p, None);
        let (target, seq) = self.reserve_save_target_with_ext(&folder, p.app.clone(), opts.format.ext());
        opts.has_alpha = opts.has_alpha || has_alpha;
        self.cap.save_req_seq += 1;
        let ticket = ImageSaveTicket {
            req_seq: self.cap.save_req_seq,
            capture_id: cap_id,
            pin_id: Some(id),
            kind: SaveTicketKind::Pin,
            folder: target.folder,
            stem: target.stem,
            date_dir: target.date_dir,
            w: p.w,
            h: p.h,
            bgra: p.bgra.clone(),
            app: p.app.clone(),
            hex: p.hex.clone(),
            thumb_url: Some(thumb),
            occluded_included: false,
            monitor_id: p.monitor_id,
            opts,
            source: CaptureToastSource::Pin,
            target_folder: folder,
            can_draw: false,
            copied: false,
            is_toast_trigger: false,
            expected_toast_id: None,
            seq: Some(seq),
            attribution: p.attribution.clone(),
        };
        self.track(crate::ports::TelemetryEvent::activity("pin_action", Some("pin")).prop("action", "save"));
        self.dispatch_image_save(ticket);
    }

    pub fn pin_count(&self) -> usize {
        self.cap.pins.len()
    }

    pub fn hidden_pin_count(&self) -> usize {
        self.cap.pins.values().filter(|p| !p.visible).count()
    }

    /// 프리뷰 카드 [파일로 저장] — 마지막 결과를 대상 폴더에 저장하고 제자리 변형.
    pub fn save_last(&mut self) {
        self.save_last_for(None, None);
    }

    /// 프리뷰 카드 [파일로 저장] · 인플레이스 저장 옵션 뷰 확정(`B-08`, `SIM-10`).
    pub fn save_last_for(&mut self, toast_id: Option<u64>, ov: Option<SaveImageOverride>) {
        let Some(last) = self.cap.last.clone() else {
            if toast_id.is_none() {
                self.island(IslandEvent::new(IslandKind::Info, self.t("island.capture.nothingToSave")));
            }
            return;
        };
        if let Some(tid) = toast_id {
            if self.is_toast_dismissed(tid)
                || self.cap.last_toast.as_ref().is_none_or(|t| t.id != tid)
                || self.cap.last_toast_capture_id != Some(last.id)
            {
                return;
            }
        }
        let opts = self.current_save_opts(&last, ov.as_ref());
        let opts_key = opts.opts_key();
        if self.cap.inflight_save.as_ref().is_some_and(|(_, cid, k)| *cid == last.id && k == &opts_key) {
            return;
        }
        let folder = last.target_folder.clone();
        let (target, seq) = self.reserve_save_target_with_ext(&folder, last.app.clone(), opts.format.ext());
        self.cap.save_req_seq += 1;
        let req_seq = self.cap.save_req_seq;
        self.cap.inflight_save = Some((req_seq, last.id, opts_key));
        let can_draw = self.cap.handoff.is_some();
        let expected_toast_id = toast_id.or_else(|| self.cap.last_toast.as_ref().map(|t| t.id));
        self.track(
            crate::ports::TelemetryEvent::activity("capture_toast_action", Some("capture_toast"))
                .prop("action", "save_last")
                .prop("override_used", ov.is_some()),
        );
        let ticket = ImageSaveTicket {
            req_seq,
            capture_id: last.id,
            pin_id: None,
            kind: SaveTicketKind::ToastSave,
            folder: target.folder,
            stem: target.stem,
            date_dir: target.date_dir,
            w: last.w,
            h: last.h,
            bgra: last.bgra.clone(),
            app: last.app.clone(),
            hex: last.hex.clone(),
            thumb_url: last.thumb_url.clone(),
            occluded_included: last.occluded_included,
            monitor_id: last.monitor_id,
            opts,
            source: last.source,
            target_folder: folder,
            can_draw,
            copied: last.copied,
            is_toast_trigger: true,
            expected_toast_id,
            seq: Some(seq),
            attribution: last.attribution.clone(),
        };
        self.dispatch_image_save(ticket);
    }

    pub(crate) fn dispatch_image_save(&mut self, mut ticket: ImageSaveTicket) {
        if self.ports.notifier.spawn_image_save(ticket.clone()) {
            return;
        }
        // 저장 워커가 없으면(시험·폴백) 예전처럼 여기서 같은 이름 파일을 건너뛴다
        if ticket.seq.is_some() {
            let (folder, date_dir) = (ticket.folder.clone(), ticket.date_dir.clone());
            let files = &self.ports.files;
            ticket.resolve_seq(|name| files.file_exists(&folder, date_dir.as_deref(), name));
        }
        let res = self.ports.files.save_image_with_xmp(
            &ticket.folder,
            &ticket.stem,
            ticket.w,
            ticket.h,
            &ticket.bgra,
            &ticket.opts,
            ticket.date_dir.as_deref(),
            ticket.attribution.as_deref(),
        );
        self.complete_image_save(ticket, res);
    }

    /// 비동기 저장 워커 완료 반영(메인 스레드, `B-08`, `B-15`, `SIM-6`, `SIM-10`).
    pub fn complete_image_save(&mut self, ticket: ImageSaveTicket, result: Result<crate::ports::SavedFile, String>) {
        // 워커가 같은 이름 파일을 건너뛰어 고른 번호를 오늘 순번에 반영한다(다음 저장이 그 뒤에서 시작하게).
        // 단, 일회성 [다른 위치…] 저장이나 저장 실패는 오늘 자동 저장 순번을 소모하지 않는다.
        if result.is_ok() && ticket.kind != SaveTicketKind::SaveAs {
            if let Some(spec) = &ticket.seq {
                if self.cap.save_day == spec.day() {
                    self.cap.save_seq = self.cap.save_seq.max(spec.start_n);
                }
            }
        }
        if self.cap.inflight_save.as_ref().is_some_and(|(seq, _, _)| *seq == ticket.req_seq) {
            self.cap.inflight_save = None;
        }
        match result {
            Ok(saved) => {
                let (saved_w, saved_h) = ticket.opts.target_size(ticket.w, ticket.h);
                if ticket.kind == SaveTicketKind::Pin {
                    let superseded_by_newer = self.cap.last.as_ref().is_some_and(|l| l.id > ticket.capture_id);
                    if superseded_by_newer {
                        let ev = self.save_result_island(Ok(saved));
                        self.island(ev);
                        return;
                    }
                    let pin_fmt = std::path::Path::new(&saved.path)
                        .extension()
                        .and_then(|e| e.to_str())
                        .and_then(ImageFormat::from_extension)
                        .unwrap_or(ticket.opts.format);
                    let pin_last = LastCapture {
                        id: ticket.capture_id,
                        w: ticket.w,
                        h: ticket.h,
                        bgra: ticket.bgra,
                        app: ticket.app,
                        hex: ticket.hex,
                        source: CaptureToastSource::Pin,
                        target_folder: ticket.target_folder,
                        saved_path: Some(saved.path),
                        saved_name: Some(saved.name),
                        saved_bytes: Some(saved.bytes),
                        saved_format: Some(pin_fmt),
                        saved_width: Some(saved_w),
                        saved_height: Some(saved_h),
                        saved_quality: Some(ticket.opts.quality),
                        saved_scale_mode: Some(ticket.opts.scale_mode),
                        thumb_url: ticket.thumb_url,
                        copied: false,
                        occluded_included: false,
                        monitor_id: ticket.monitor_id,
                        has_alpha: ticket.opts.has_alpha,
                        source_scale: ticket.opts.source_scale,
                        scale_known: ticket.opts.scale_known,
                        spans_mixed_dpi: ticket.opts.spans_mixed_dpi,
                        attribution: ticket.attribution,
                        output_profile: OutputProfile::Default,
                    };
                    self.cap.handoff = None;
                    self.cap.last = Some(pin_last.clone());
                    let ev = self.make_toast_event(CaptureToastKind::Save, &pin_last, saved.fell_back, false, false);
                    self.emit_capture_toast(ev);
                    return;
                }

                if ticket.kind == SaveTicketKind::SaveAs {
                    let t = self.ports.clock.local();
                    let day = (t.year, t.month, t.day);
                    if self.cap.save_day != day {
                        self.cap.save_day = day;
                        self.cap.save_seq = 0;
                    }
                    self.cap.save_seq += 1;
                    // 다음 다른 이름으로 저장은 방금 고른 폴더에서 시작한다(지정 폴더 저장·단축키 저장은 그대로)
                    if let Some(parent) = parent_folder_of(&saved.path) {
                        self.remember_save_as_folder(Some(&parent));
                    }
                }

                let detected_fmt = std::path::Path::new(&saved.path)
                    .extension()
                    .and_then(|e| e.to_str())
                    .and_then(ImageFormat::from_extension)
                    .unwrap_or(ticket.opts.format);

                let is_latest_capture = self.cap.last.as_ref().is_some_and(|l| l.id == ticket.capture_id);
                if is_latest_capture {
                    if let Some(cur) = self.cap.last.as_mut() {
                        if ticket.kind == SaveTicketKind::SaveAs {
                            if let Some(parent) = parent_folder_of(&saved.path) {
                                cur.target_folder = parent;
                            }
                        }
                        cur.saved_path = Some(saved.path.clone());
                        cur.saved_name = Some(saved.name.clone());
                        cur.saved_bytes = Some(saved.bytes);
                        cur.saved_format = Some(detected_fmt);
                        cur.saved_width = Some(saved_w);
                        cur.saved_height = Some(saved_h);
                        cur.saved_quality = Some(ticket.opts.quality);
                        cur.saved_scale_mode = Some(ticket.opts.scale_mode);
                    }
                } else {
                    // 이미 더 새로운 캡처로 교체된 경우 토스트/최신 상태를 덮어쓰지 않고 조용히 끝낸다(`SIM-6`).
                    if ticket.kind == SaveTicketKind::SaveAs {
                        self.resume_deferred_return_for_save_as(ticket.capture_id);
                    }
                    return;
                }

                // 닫기(`dismiss`) 시작된 토스트는 절대 부활시키지 않는다(`B-08`, `SIM-10`).
                if ticket.is_toast_trigger {
                    let toast_matches = self.cap.last_toast.as_ref().is_some_and(|t| {
                        !self.is_toast_dismissed(t.id)
                            && ticket.expected_toast_id.is_none_or(|exp| exp == t.id)
                    });
                    if !toast_matches {
                        if ticket.kind == SaveTicketKind::SaveAs {
                            self.resume_deferred_return_for_save_as(ticket.capture_id);
                        }
                        return;
                    }
                }

                let Some(snapshot) = self.cap.last.clone() else {
                    if ticket.kind == SaveTicketKind::SaveAs {
                        self.resume_deferred_return_for_save_as(ticket.capture_id);
                    }
                    return;
                };
                let kind = if ticket.copied || snapshot.copied { CaptureToastKind::Both } else { CaptureToastKind::Save };
                let can_draw = if ticket.is_toast_trigger { self.cap.handoff.is_some() } else { ticket.can_draw };
                let ev = self.make_toast_event(kind, &snapshot, saved.fell_back, ticket.is_toast_trigger, can_draw);
                self.emit_capture_toast(ev);
                if ticket.kind == SaveTicketKind::InitialCapture && std::mem::take(&mut self.window_notice_jit_armed) {
                    self.maybe_emit_window_key_notice_jit();
                }
                if ticket.kind == SaveTicketKind::SaveAs {
                    self.resume_deferred_return_for_save_as(ticket.capture_id);
                }
            }
            Err(e) => {
                self.window_notice_jit_armed = false;
                log::warn!("save failed: {e}");
                let denied = e.starts_with(crate::ports::SAVE_ERR_PERMISSION);
                let key = match (denied, self.platform) {
                    (true, ink_domain::shortcuts::Platform::Mac) => "island.capture.saveDeniedMac",
                    (true, _) => "island.capture.saveDeniedWin",
                    (false, _) => "island.capture.saveError",
                };
                self.island(IslandEvent::new(IslandKind::Problem, self.t(key)));
                if ticket.kind == SaveTicketKind::SaveAs {
                    if denied {
                        // 쓸 수 없는 폴더를 다음 시작 위치로 남기지 않는다
                        self.remember_save_as_folder(None);
                    }
                    self.save_as_dismissed(ticket.capture_id, ticket.is_toast_trigger);
                }
            }
        }
    }

    /// 프리뷰 카드 [클립보드에 복사] — 마지막 결과를 클립보드에 넣고 제자리 변형.
    pub fn copy_last(&mut self) {
        let Some(last) = self.cap.last.as_ref() else {
            self.island(IslandEvent::new(IslandKind::Info, self.t("island.capture.nothingToSave")));
            return;
        };
        let id = last.id;
        let toast = self.cap.last_toast.as_ref().map(|t| t.id);
        let _ = self.write_clipboard(ClipboardContent::image(last), move |s, result| {
            if let Err(e) = result {
                s.copy_error("capture", &e);
                return;
            }
            let Some(current) = s.cap.last.as_mut().filter(|c| c.id == id) else { return };
            current.copied = true;
            let last = current.clone();
            if toast != s.cap.last_toast.as_ref().map(|t| t.id) {
                return;
            }
            let kind = if last.saved_path.is_some() { CaptureToastKind::Both } else { CaptureToastKind::Copy };
            let ev = s.make_toast_event(kind, &last, false, true, s.cap.handoff.is_some());
            s.emit_capture_toast(ev);
            s.track(crate::ports::TelemetryEvent::activity("capture_toast_action", Some("capture_toast")).prop("action", "copy_last"));
        });
    }

    /// 일회성 [다른 위치…] 저장 대화상자용 기본 폴더·파일 이름과 현재 캡처 스냅샷을 함께 반환한다.
    pub fn prepare_save_last_as(&self) -> Option<PendingSaveAs> {
        let capture = self.cap.last.clone()?;
        let (folder, file_name) = self.last_save_suggestion()?;
        Some(PendingSaveAs { folder, file_name, capture })
    }

    /// 일회성 [다른 위치…] 저장 대화상자의 기본 폴더·파일 이름 제안(순번 상태를 바꾸지 않고 읽기만).
    pub fn last_save_suggestion(&self) -> Option<(String, String)> {
        let last = self.cap.last.as_ref()?;
        let mut t = self.ports.clock.local();
        let template = self.settings.str("output.template").to_string();
        let fmt = self.current_save_opts(last, None).format;
        let date_dir = self.current_date_dir();
        t.app = last.app.clone();
        t.n = self.peek_save_seq(&template, &t, &last.target_folder, date_dir.as_deref(), fmt.ext());
        let stem = naming::render(&template, &t).unwrap_or_else(|_| "Shookshok".into());
        Some((last.target_folder.clone(), format!("{stem}.{}", fmt.ext())))
    }

    /// `[다른 위치…]` 저장 대화상자를 열기 직전 대상 이미지·옵션을 티켓에 스냅숏 고정한다(`B-15`).
    pub fn begin_save_last_as(&mut self, toast_id: Option<u64>, ov: Option<SaveImageOverride>) -> Option<SaveAsRequest> {
        let last = self.cap.last.clone()?;
        if let Some(tid) = toast_id {
            if self.is_toast_dismissed(tid)
                || self.cap.last_toast.as_ref().is_none_or(|t| t.id != tid)
                || self.cap.last_toast_capture_id != Some(last.id)
            {
                return None;
            }
        }
        let expected_toast_id = toast_id.or_else(|| self.cap.last_toast.as_ref().map(|t| t.id));
        let can_draw = self.cap.handoff.is_some();
        let req = self.save_as_request(&last, ov.as_ref(), true, expected_toast_id, can_draw);
        self.track(
            crate::ports::TelemetryEvent::activity("capture_toast_action", Some("capture_toast"))
                .prop("action", "save_as")
                .prop("override_used", ov.is_some()),
        );
        Some(req)
    }

    /// 다른 이름으로 저장 요청 한 건: 티켓(그림·옵션 스냅숏) + 기본 파일 이름 + 시작 폴더 후보.
    fn save_as_request(
        &mut self,
        last: &LastCapture,
        ov: Option<&SaveImageOverride>,
        is_toast_trigger: bool,
        expected_toast_id: Option<u64>,
        can_draw: bool,
    ) -> SaveAsRequest {
        let mut t = self.ports.clock.local();
        let template = self.settings.str("output.template").to_string();
        let opts = self.current_save_opts(last, ov);
        let date_dir = self.current_date_dir();
        t.app = last.app.clone();
        let spec = self.peek_save_seq_spec(&template, &t, opts.format.ext());
        t.n = spec.start_n;
        let stem = naming::render(&template, &t).unwrap_or_else(|_| "Shookshok".into());
        let file_name = format!("{stem}.{}", opts.format.ext());
        let folder = last.target_folder.clone();
        let designated_folder = if folder.trim().is_empty() { self.ports.files.default_folder() } else { folder.clone() };
        let candidates = ink_domain::output::save_as_dir_candidates(
            self.settings.str("capture.saveAsFolder"),
            self.settings.str("capture.saveAsBase"),
            self.settings.str("output.folder"),
            &designated_folder,
            date_dir.as_deref(),
        );
        self.cap.save_req_seq += 1;
        let ticket = ImageSaveTicket {
            req_seq: self.cap.save_req_seq,
            capture_id: last.id,
            pin_id: None,
            kind: SaveTicketKind::SaveAs,
            folder: folder.clone(),
            stem,
            date_dir: None,
            w: last.w,
            h: last.h,
            bgra: last.bgra.clone(),
            app: last.app.clone(),
            hex: last.hex.clone(),
            thumb_url: last.thumb_url.clone(),
            occluded_included: last.occluded_included,
            monitor_id: last.monitor_id,
            opts,
            source: last.source,
            target_folder: folder,
            can_draw,
            copied: last.copied,
            is_toast_trigger,
            expected_toast_id,
            seq: Some(spec),
            attribution: last.attribution.clone(),
        };
        SaveAsRequest { ticket, file_name, candidates }
    }

    /// 툴바 `다른 이름으로 저장…`: 결과(`cap.last`)를 확정하고 오버레이를 닫은 뒤 어댑터에 대화상자를 부탁한다.
    /// 대화상자를 열 수 없는 환경이면 결과를 버리지 않고 미저장 카드를 띄운다.
    fn start_save_as_dialog(&mut self, ov: Option<SaveImageOverride>, can_draw: bool) {
        let Some(last) = self.cap.last.clone() else { return };
        let req = self.save_as_request(&last, ov.as_ref(), false, None, can_draw);
        if self.ports.notifier.request_save_as(req).is_err() {
            log::warn!("save-as dialog unavailable; keeping capture as unsaved");
            self.save_as_dismissed(last.id, false);
        }
    }

    /// 다른 이름으로 저장 대화상자를 취소했거나 열지 못했다. 툴바에서 시작했으면(`from_toast == false`)
    /// 방금 확정한 결과가 사라지지 않게 미저장 카드(`저장`·`다른 이름으로…`)를 띄운다. 기억 폴더는 그대로.
    pub fn save_as_dismissed(&mut self, capture_id: u64, from_toast: bool) {
        if from_toast {
            return;
        }
        if let Some(last) = self.cap.last.clone().filter(|l| l.id == capture_id && l.saved_path.is_none()) {
            let can_draw = self.cap.handoff.is_some();
            let ev = self.make_toast_event(CaptureToastKind::Unsaved, &last, false, false, can_draw);
            self.emit_capture_toast(ev);
        }
        self.resume_deferred_return_for_save_as(capture_id);
    }

    fn resume_deferred_return_for_save_as(&mut self, capture_id: u64) {
        let Some((id, target)) = self.cap.deferred_return_for_save_as.take() else {
            return;
        };
        if id != capture_id || !matches!(self.mode, Mode::Idle | Mode::Recording { .. }) {
            self.discard_capture_return_target(target);
            return;
        }
        self.resume_capture_return_target(target);
    }

    /// 다른 이름으로 저장에 실제로 쓴 폴더를 기억한다(`None` = 기억 지우기). 기준 = 지금 지정 폴더 설정값 —
    /// 사용자가 지정 폴더를 바꾸면 기억은 자동으로 무효가 된다(`save_as_dir_candidates`).
    pub(crate) fn remember_save_as_folder(&mut self, folder: Option<&str>) {
        if self.readonly {
            return;
        }
        let lang = self.lang();
        let folder = folder.map(str::trim).unwrap_or("");
        let base = if folder.is_empty() { String::new() } else { self.settings.str("output.folder").to_string() };
        let mut next = self.settings.clone();
        if next.set_for("capture.saveAsFolder", &serde_json::json!(folder), self.platform, lang).is_err()
            || next.set_for("capture.saveAsBase", &serde_json::json!(base), self.platform, lang).is_err()
        {
            log::debug!("save-as folder not remembered (invalid path)");
            return;
        }
        if next == self.settings {
            return;
        }
        self.settings_revision += 1;
        let rev = self.settings_revision;
        for key in ["capture.saveAsFolder", "capture.saveAsBase"] {
            if next.get(key) != self.settings.get(key) {
                self.setting_key_rev.insert(key.to_string(), rev);
            }
        }
        self.settings = next;
        if let Err(e) = self.persist_settings_now() {
            log::warn!("save-as folder memory not persisted: {}", e.message(lang));
        }
        self.emit_state();
    }

    /// 대화상자를 열기 직전에 잡아 둔 스냅샷을 지정 경로에 저장한다(대화상자 중 새 캡처 경합 방지).
    pub fn save_snapshot_to_path(&mut self, pending: PendingSaveAs, path: &str) {
        let last = pending.capture;
        let opts = self.current_save_opts(&last, None);
        self.cap.save_req_seq += 1;
        let ticket = ImageSaveTicket {
            req_seq: self.cap.save_req_seq,
            capture_id: last.id,
            pin_id: None,
            kind: SaveTicketKind::SaveAs,
            folder: pending.folder.clone(),
            stem: pending.file_name,
            date_dir: None,
            w: last.w,
            h: last.h,
            bgra: last.bgra.clone(),
            app: last.app.clone(),
            hex: last.hex.clone(),
            thumb_url: last.thumb_url.clone(),
            occluded_included: last.occluded_included,
            monitor_id: last.monitor_id,
            opts: opts.clone(),
            source: last.source,
            target_folder: last.target_folder,
            can_draw: self.cap.handoff.is_some(),
            copied: last.copied,
            is_toast_trigger: true,
            expected_toast_id: self.cap.last_toast.as_ref().map(|t| t.id),
            seq: None,
            attribution: last.attribution.clone(),
        };
        let res = self.ports.files.save_image_to_path_with_xmp(path, ticket.w, ticket.h, &ticket.bgra, &opts, ticket.attribution.as_deref());
        self.complete_image_save(ticket, res);
    }

    /// 일회성 [다른 위치…] 저장(동기/시험 호환 경로) — 티켓 스냅숏 후 지정 경로에 저장한다.
    pub fn save_last_to_path(&mut self, path: &str) {
        let Some(SaveAsRequest { mut ticket, .. }) = self.begin_save_last_as(None, None) else {
            self.island(IslandEvent::new(IslandKind::Info, self.t("island.capture.nothingToSave")));
            return;
        };
        ticket.seq = None;
        let res = self.ports.files.save_image_to_path_with_xmp(path, ticket.w, ticket.h, &ticket.bgra, &ticket.opts, ticket.attribution.as_deref());
        self.complete_image_save(ticket, res);
    }

    /// 마지막으로 저장한 파일 전체 경로(프리뷰 카드 [탐색기에서 열기]용).
    pub fn last_saved_path(&self) -> Option<String> {
        self.cap.last.as_ref().and_then(|l| l.saved_path.clone())
    }

    /// 오늘의 기본 순번 `start_n`부터 시작해 `{n}` 토큰이 있을 때 이미 존재하는 파일명을 건너뛴 첫 순번을 찾는다.
    pub(crate) fn next_available_seq(
        &self,
        template: &str,
        base: &naming::NameContext,
        folder: &str,
        date_dir: Option<&str>,
        ext: &str,
        start_n: u32,
    ) -> u32 {
        first_free_seq(template, base, ext, start_n, |name| self.ports.files.file_exists(folder, date_dir, name))
    }

    /// 상태를 바꾸지 않고 다음 저장 순번을 계산한다(미리보기용).
    pub(crate) fn peek_save_seq(&self, template: &str, base: &naming::NameContext, folder: &str, date_dir: Option<&str>, ext: &str) -> u32 {
        let day = (base.year, base.month, base.day);
        let start_n = if self.cap.save_day == day { self.cap.save_seq + 1 } else { 1 };
        self.next_available_seq(template, base, folder, date_dir, ext, start_n)
    }

    /// 잠금 밖에서 같은 이름 파일을 건너뛸 수 있도록 오늘 다음 순번 사양만 만든다(읽기 전용).
    pub(crate) fn peek_save_seq_spec(&self, template: &str, base: &naming::NameContext, ext: &str) -> SaveSeqSpec {
        let day = (base.year, base.month, base.day);
        let start_n = if self.cap.save_day == day { self.cap.save_seq + 1 } else { 1 };
        SaveSeqSpec {
            template: template.to_string(),
            base: base.clone(),
            start_n: start_n.max(1),
            ext: ext.to_string(),
        }
    }

    /// 다음 저장 순번을 할당하고 `save_seq`를 갱신한다.
    pub(crate) fn allocate_save_seq(&mut self, template: &str, base: &naming::NameContext, folder: &str, date_dir: Option<&str>, ext: &str) -> u32 {
        let day = (base.year, base.month, base.day);
        if self.cap.save_day != day {
            self.cap.save_day = day;
            self.cap.save_seq = 0;
        }
        let next = self.next_available_seq(template, base, folder, date_dir, ext, self.cap.save_seq + 1);
        self.cap.save_seq = next;
        next
    }

    /// 자동 저장 대상: 폴더·날짜 폴더를 정하고 오늘 다음 번호만 예약한다. 같은 이름 파일 확인(최대 1,000번)은
    /// 저장 워커가 잠금 밖에서 하고(`ImageSaveTicket::resolve_seq`), 워커가 없으면 `dispatch_image_save`가 한다.
    pub(crate) fn reserve_save_target_with_ext(&mut self, folder: &str, app: Option<String>, ext: &str) -> (crate::draw::DrawSaveTarget, SaveSeqSpec) {
        let mut base = self.ports.clock.local();
        base.app = app;
        let template = self.settings.str("output.template").to_string();
        let date_dir = self.current_date_dir();
        let day = (base.year, base.month, base.day);
        if self.cap.save_day != day {
            self.cap.save_day = day;
            self.cap.save_seq = 0;
        }
        self.cap.save_seq = self.cap.save_seq.saturating_add(1);
        let spec = SaveSeqSpec { template, base, start_n: self.cap.save_seq.max(1), ext: ext.to_string() };
        let mut ctx = spec.base.clone();
        ctx.n = spec.start_n;
        let stem = naming::render(&spec.template, &ctx).unwrap_or_else(|_| "Shookshok".into());
        let target = crate::draw::DrawSaveTarget {
            folder: folder.to_string(),
            stem,
            opts: self.save_opts_for_scale(OutputProfile::Default, 1.0, false, false, false),
            date_dir,
            seq: None,
        };
        (target, spec)
    }

    /// 저장 결과를 결과/문제 섬 알림으로 바꾼다(판서 내보내기용).
    pub(crate) fn save_result_island(&mut self, result: Result<crate::ports::SavedFile, String>) -> IslandEvent {
        match result {
            Ok(f) => {
                self.record_saved_island_path(&f.path);
                let title = self.t(if f.fell_back { "island.capture.savedPictures" } else { "island.capture.saved" });
                let mut ev = IslandEvent::new(IslandKind::Result, title).variant("result").button(&self.t("island.action.openFolder"), "folder.openSaved", None);
                ev.detail = Some(f.name);
                ev
            }
            Err(e) => {
                log::warn!("save failed: {e}");
                IslandEvent::new(IslandKind::Problem, self.t("island.capture.saveError"))
            }
        }
    }

    /// 키 초점이 다른 모니터에 있어도 커서 모니터의 정지 원본과 같은 표기를 쓴다.
    fn magnifier_key(&mut self, k: &Key) -> bool {
        if !matches!(self.mode, Mode::Capture { kind: CaptureKind::Region, .. }) {
            return false;
        }
        if k.key == "Shift" && !k.ctrl && !k.alt && !k.meta {
            // 드래그·범위 조정 중에는 Shift를 코너 비율 고정에 쓰므로 HEX/RGB 전환을 막는다.
            if self.cap.selector.as_ref().is_some_and(Selector::is_gesture_active) {
                return false;
            }
            self.cap.magnifier_rgb = !self.cap.magnifier_rgb;
            let fmt = if self.cap.magnifier_rgb { "rgb" } else { "hex" };
            self.track(
                crate::ports::TelemetryEvent::activity("capture_color_picked", Some("capture_region"))
                    .prop("action", "toggle_format")
                    .prop("format", fmt),
            );
            let command = if self.cap.magnifier_rgb { "magnifier-rgb" } else { "magnifier-hex" };
            if let (Some(session), Some(snap)) = (self.session(), &self.snapshot) {
                for mon in &snap.layout.monitors {
                    self.ports.notifier.capture_command(session, mon.id, command);
                }
            }
            return true;
        }
        let Some(sel) = self.cap.selector.as_ref().filter(|s| s.picking_color()) else { return false };
        if !ink_domain::modekeys::matches(self.settings.shortcut("c-color"), k) {
            return false;
        }
        let p = sel.cursor();
        let Some(mon) = self.snapshot.as_ref().and_then(|s| s.layout.monitor_at(p)) else { return true };
        if !self.cap.magnifier_monitors.contains(&mon.id) {
            return true;
        }
        let Some(f) = self.cap.frames.iter().find(|f| f.monitor_id == mon.id) else { return true };
        let (x, y) = ((p.x - mon.bounds.x) as u32, (p.y - mon.bounds.y) as u32);
        if x < f.width && y < f.height {
            let offset = (y as usize * f.width as usize + x as usize) * 4;
            if let Some([b, g, r, _]) = f.bgra.get(offset..offset + 4) {
                let value = if self.cap.magnifier_rgb { format!("{r}, {g}, {b}") } else { format!("#{r:02X}{g:02X}{b:02X}") };
                let fmt = if self.cap.magnifier_rgb { "rgb" } else { "hex" };
                let event = crate::ports::TelemetryEvent::activity("capture_color_picked", Some("capture_region"))
                    .prop("action", "copy_pixel").prop("format", fmt);
                self.copy_color(value, event);
            }
        }
        true
    }

    /// 섬 칩 [#RRGGBB 복사].
    pub fn copy_last_hex(&mut self) {
        let Some(hex) = self.cap.last.as_ref().and_then(|l| l.hex.clone()) else { return };
        self.copy_color(hex, crate::ports::TelemetryEvent::activity("capture_toast_action", Some("capture_toast")).prop("action", "copy_hex"));
    }

    fn copy_color(&mut self, hex: String, event: crate::ports::TelemetryEvent) {
        let _ = self.write_clipboard(ClipboardContent::Text(hex.clone()), move |s, result| {
            match result {
                Ok(()) => {
                    s.island(IslandEvent::new(IslandKind::Result, s.tf("island.capture.copiedHex", &[("hex", &hex)])).variant("result"));
                    s.track(event);
                }
                Err(e) => s.copy_error("capture", &e),
            }
        });
    }

    /// 범위 기록 모두 지우기(트레이·설정 [기록 지우기]).
    pub fn clear_ranges(&mut self) -> usize {
        if self.readonly {
            return 0;
        }
        let n = self.cap.ranges.entries.len();
        let persist = self.ensure_settings_persisted();
        self.cap.ranges.entries.clear();
        if persist {
            if let Ok(v) = serde_json::to_value(&self.cap.ranges) {
                let _ = self.ports.store.save_section("history", &v);
            }
        }
        if n > 0 {
            self.track(
                crate::ports::TelemetryEvent::activity("settings_action", Some("system_ui"))
                    .prop("action", "clear_recent"),
            );
        }
        self.emit_state();
        n
    }
}

// ─────────────── 캡처 주석 결과(4.9, R-CAP-28 · B §2.1 "합성 결과 전달 계약") ───────────────
//
// 주석이 0개 = 지금 경로 그대로(`finish`·`pin_rect`). 1개 이상이면:
//   ① 오버레이가 개수를 알린다(`capture_annotations`, 0 ↔ n이 바뀔 때)
//   ② 고르기 상태 기계가 복사·저장·핀을 내면(키·단추·더블클릭 — 판정은 늘 Rust, R-KEY-6)
//      서비스가 오버레이에 주석 층을 부탁한다(`OverlayHost::request_commit` → `screen-ink://capture-commit`)
//   ③ 오버레이가 투명 주석 층 RGBA + 모자이크 사각형을 원본 바이트로 보낸다(`capture_commit_annotated`)
//   ④ `render_rect`가 자른 원본에 모자이크(원본 화소) → 주석 층 알파 합성 → 복사·저장·핀(R-CAP-29)

/// 주석 결과로 낼 동작.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum CommitAction {
    Copy,
    Save,
    QuickSave,
    Pin,
    /// 다른 이름으로 저장(합성 뒤 OS 저장 대화상자)
    SaveAs,
}

/// 서비스 → 오버레이: "이 범위(물리 px)의 주석 층을 보내 줘". `seq`가 같은 답만 받는다.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CommitRequest {
    pub session: u64,
    pub seq: u64,
    pub action: CommitAction,
    pub rect: PhysRect,
}

/// 오버레이 → 서비스 머리 JSON. `w`·`h` = 주석 층 크기(= 범위 물리 크기), 층이 없으면 0.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CommitMeta {
    pub session: u64,
    pub seq: u64,
    pub action: CommitAction,
    #[serde(default)]
    pub monitor_id: Option<u32>,
    #[serde(default)]
    pub w: u32,
    #[serde(default)]
    pub h: u32,
    /// 결과 그림 기준 물리 px(왼쪽 위 = 범위 왼쪽 위)
    #[serde(default)]
    pub mosaics: Vec<image::MosaicRect>,
    /// 프런트엔드 커밋 준비 실패/무효 응답 표시(`CAP-02`/`NEW-05` — 즉시 pending 해제용).
    #[serde(default)]
    pub failed: bool,
    /// CC-BY 요소 포함 시 PNG XMP에 넣을 출처 요약.
    #[serde(default)]
    pub attribution: Option<String>,
}

/// 원본 바이트 IPC 본문을 푼 것.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AnnotatedCommit {
    pub meta: CommitMeta,
    /// 곧은 알파 RGBA(`getImageData` 그대로) w×h×4, 또는 빈 것(모자이크만)
    pub overlay: Vec<u8>,
}

/// 머리 JSON 한도(모자이크 4096개도 넉넉) · 모자이크 개수 한도.
pub const MAX_COMMIT_META: usize = 1 << 20;
pub const MAX_COMMIT_MOSAICS: usize = 4096;
const MAX_ANNOT_UNDO: usize = 200;

impl AnnotatedCommit {
    /// 본문 = `[머리 길이 u32 LE][머리 JSON(UTF-8)][주석 층 RGBA]` (packages/ink-client `encodeAnnotatedCommit`과 1:1).
    pub fn decode(body: &[u8]) -> Result<Self, String> {
        let len: [u8; 4] = body.get(..4).and_then(|b| b.try_into().ok()).ok_or("annotation body too short")?;
        let n = u32::from_le_bytes(len) as usize;
        if n > MAX_COMMIT_META {
            return Err("annotation meta too large".into());
        }
        let head = body.get(4..4 + n).ok_or("annotation meta cut short")?;
        let meta: CommitMeta = serde_json::from_slice(head).map_err(|e| format!("annotation meta: {e}"))?;
        Ok(Self { meta, overlay: body[4 + n..].to_vec() })
    }
}

/// 지금 결과에 합칠 주석(서비스가 `render_rect` 동안만 쥔다).
#[derive(Clone, Debug, Default)]
pub(crate) struct AnnotLayer {
    mosaics: Vec<image::MosaicRect>,
    overlays: Vec<Vec<u8>>,
    attribution: Option<String>,
}

impl AnnotLayer {
    fn apply(&self, px: &mut [u8], w: u32, h: u32) {
        image::apply_mosaic(px, w, h, &self.mosaics);
        for overlay in &self.overlays {
            if !overlay.is_empty() {
                image::composite_rgba_over_bgra(px, overlay, w, h);
            }
        }
    }
}

#[derive(Debug)]
struct CommitPart {
    order: u64,
    monitor_id: Option<u32>,
    mosaics: Vec<image::MosaicRect>,
    overlay: Vec<u8>,
    attribution: Option<String>,
}

pub(crate) fn parent_folder_of(path: &str) -> Option<String> {
    let native = std::path::Path::new(path)
        .parent()
        .map(|p| p.to_string_lossy().into_owned())
        .filter(|s| !s.is_empty());
    if native.is_some() {
        return native;
    }
    let trimmed = path.trim_end_matches(['/', '\\']);
    let (dir, _) = trimmed.rsplit_once(['/', '\\'])?;
    if dir.is_empty() {
        trimmed.starts_with('/').then(|| "/".to_string())
    } else {
        Some(dir.to_string())
    }
}

#[derive(Debug)]
struct PendingCommit {
    op: crate::pending::PendingOp<()>,
    request: CommitRequest,
    save_opts: Option<SaveImageOverride>,
    expected: BTreeSet<u32>,
    received: BTreeSet<u32>,
    parts: Vec<CommitPart>,
}

/// 세션 하나의 주석 사정. 다른 세션 값은 쓰지 않는다(모드가 끝나도 지울 필요 없음).
#[derive(Debug, Default)]
pub(crate) struct AnnotState {
    session: u64,
    tool: Option<String>,
    /// 모니터(오버레이 창) → 그 창 주석 개수
    items: BTreeMap<u32, u32>,
    /// 모니터(오버레이 창) → 처음 주석을 그린 순서(합성 순서)
    order: BTreeMap<u32, u64>,
    order_seq: u64,
    /// 모니터(오버레이 창) → 되살리기용 직렬화 주석(anchor · InkDocument JSON)
    snapshots: BTreeMap<u32, serde_json::Value>,
    /// 모니터별 실행 취소·다시 실행 깊이 및 세션 통합 스택
    depths: BTreeMap<u32, (u32, u32)>,
    undo_stack: Vec<u32>,
    redo_stack: Vec<u32>,
    seq: u64,
    pending: Option<PendingCommit>,
    layer: Option<AnnotLayer>,
}

impl InkService {
    fn ensure_annot_session(&mut self, session: u64) -> &mut AnnotState {
        let a = &mut self.cap.annot;
        if a.session != session {
            *a = AnnotState { session, ..Default::default() };
        }
        a
    }

    fn clear_annot_on_non_confirmed(&mut self, before_phase: &Phase, after_phase: &Phase) {
        if *after_phase != Phase::Confirmed {
            self.cap.annot.tool = None;
            if *before_phase != Phase::Hover && *after_phase == Phase::Hover {
                self.cap.annot.items.clear();
                self.cap.annot.snapshots.clear();
                self.cap.annot.order.clear();
                self.cap.annot.order_seq = 0;
                self.cap.annot.pending = None;
                self.cap.annot.depths.clear();
                self.cap.annot.undo_stack.clear();
                self.cap.annot.redo_stack.clear();
            }
        }
    }

    fn active_annot_tool(&self) -> Option<String> {
        let session = self.session()?;
        if self.cap.annot.session != session {
            return None;
        }
        let sel = self.cap.selector.as_ref()?;
        if sel.view().phase != ink_domain::selection::Phase::Confirmed {
            return None;
        }
        self.cap.annot.tool.clone()
    }

    fn annot_history_flags(&self, session: u64) -> (bool, bool) {
        if self.cap.annot.session != session {
            return (false, false);
        }
        (!self.cap.annot.undo_stack.is_empty(), !self.cap.annot.redo_stack.is_empty())
    }

    fn set_annot_tool(&mut self, tool: Option<String>) {
        let Some(session) = self.session() else { return };
        let confirmed = self.cap.selector.as_ref().is_some_and(|s| s.view().phase == ink_domain::selection::Phase::Confirmed);
        let next = if confirmed { normalize_annot_tool(tool) } else { None };
        let a = self.ensure_annot_session(session);
        a.tool = next;
        self.emit_capture();
    }

    fn on_annot_history_sync(&mut self, monitor_id: u32, undo_depth: u32, redo_depth: u32) {
        let Some(session) = self.session() else { return };
        let a = self.ensure_annot_session(session);
        let prev = a.depths.get(&monitor_id).copied().unwrap_or((0, 0));
        let at_undo_cap = undo_depth >= MAX_ANNOT_UNDO as u32 && redo_depth == 0;
        if prev == (undo_depth, redo_depth) && !at_undo_cap {
            return;
        }
        a.depths.insert(monitor_id, (undo_depth, redo_depth));
        let mut pushed_new_stroke = false;
        if undo_depth > prev.0 {
            for _ in 0..(undo_depth - prev.0).min(MAX_ANNOT_UNDO as u32) {
                if a.undo_stack.len() >= MAX_ANNOT_UNDO {
                    a.undo_stack.remove(0);
                }
                a.undo_stack.push(monitor_id);
            }
            pushed_new_stroke = redo_depth == 0;
        } else if at_undo_cap && a.undo_stack.last().copied() != Some(monitor_id) {
            if a.undo_stack.len() >= MAX_ANNOT_UNDO {
                a.undo_stack.remove(0);
            }
            a.undo_stack.push(monitor_id);
            pushed_new_stroke = true;
        } else if undo_depth == 0 && prev.0 > 0 {
            a.undo_stack.retain(|&m| m != monitor_id);
            if redo_depth == 0 {
                a.redo_stack.retain(|&m| m != monitor_id);
            }
        }
        let mut cleared_monitors = Vec::new();
        if pushed_new_stroke {
            a.redo_stack.clear();
            for (&other_mid, entry) in a.depths.iter_mut() {
                if other_mid != monitor_id && entry.1 > 0 {
                    entry.1 = 0;
                    cleared_monitors.push(other_mid);
                }
            }
        }
        for other_mid in cleared_monitors {
            self.ports.notifier.capture_command(session, other_mid, "clear-redo");
        }
        self.emit_capture();
    }

    fn on_annot_history(&mut self, dir: &str) {
        let Some(session) = self.session() else { return };
        let a = self.ensure_annot_session(session);
        let cmd = match dir {
            "undo" => {
                let Some(mid) = a.undo_stack.pop() else { return };
                a.redo_stack.push(mid);
                if let Some(entry) = a.depths.get_mut(&mid) {
                    entry.0 = entry.0.saturating_sub(1);
                    entry.1 = entry.1.saturating_add(1);
                }
                "undo"
            }
            "redo" => {
                let Some(mid) = a.redo_stack.pop() else { return };
                if a.undo_stack.len() >= MAX_ANNOT_UNDO {
                    a.undo_stack.remove(0);
                }
                a.undo_stack.push(mid);
                if let Some(entry) = a.depths.get_mut(&mid) {
                    entry.0 = entry.0.saturating_add(1);
                    entry.1 = entry.1.saturating_sub(1);
                }
                "redo"
            }
            _ => return,
        };
        let target_monitor = match cmd {
            "undo" => *a.redo_stack.last().unwrap(),
            _ => *a.undo_stack.last().unwrap(),
        };
        self.ports.notifier.capture_command(session, target_monitor, cmd);
        self.emit_capture();
    }

    /// 오버레이가 주석 개수를 알린다(0 ↔ n이 바뀔 때). 지금 세션이 아니면 무시.
    /// 부탁해 둔 결과가 있는데 주석이 모두 사라졌으면(창이 주석을 버림) 기다리지 않고 지금 경로로 끝낸다.
    pub fn capture_annotations(&mut self, session: u64, monitor: u32, items: u32) {
        self.capture_annotations_with_data(session, monitor, items, None);
    }

    /// 오버레이가 주석 개수와 되살리기용 주석 직렬화 데이터를 함께 알린다(R2-UNDO-1).
    pub fn capture_annotations_with_data(&mut self, session: u64, monitor: u32, items: u32, data: Option<serde_json::Value>) {
        if self.session() != Some(session) {
            return;
        }
        if items > 0 {
            // 결과에는 뒤늦게 도착한 주석이 없으므로 원본 렌더 요청을 폐기한다.
            self.cap.pending_rect = None;
        }
        let a = self.ensure_annot_session(session);
        if items == 0 {
            a.items.remove(&monitor);
            a.snapshots.remove(&monitor);
            a.order.remove(&monitor);
            if let Some(p) = a.pending.as_mut() {
                p.expected.remove(&monitor);
            }
        } else {
            a.items.insert(monitor, items);
            if !a.order.contains_key(&monitor) {
                a.order_seq += 1;
                a.order.insert(monitor, a.order_seq);
            }
            if let Some(d) = data {
                a.snapshots.insert(monitor, d);
            }
        }
        if !self.annotated() {
            if let Some(p) = self.cap.annot.pending.take() {
                self.commit_plain_with_opts(p.request.action, p.request.rect, p.save_opts);
            }
            return;
        }
        if self.cap.annot.pending.as_ref().is_some_and(|p| p.expected.is_subset(&p.received)) {
            self.finish_pending_commit();
        }
    }

    /// [닫기]·Esc로 캡처를 버릴 때: 주석이 하나라도 있으면 5초간 프레임·범위·주석을 붙들고 [되살리기] 섬을 띄운다(R2-UNDO-1).
    pub(crate) fn cancel_capture(&mut self) {
        let Mode::Capture { session, kind, started_ms } = self.mode else { return };
        let elapsed = self.now_ms().saturating_sub(started_ms);
        let had_annot = self.annotated();
        self.track(
            crate::ports::TelemetryEvent::activity("capture_cancelled", Some("capture_region"))
                .prop("after_ms_bucket", crate::after_ms_bucket(elapsed))
                .prop("had_annot", had_annot),
        );
        let rect = self.cap.selector.as_ref().and_then(|s| s.rect());
        // 확대·판서 도중 잠시 연 캡처는 주석이 있어도 붙들지 않고 원래 확대·판서로 바로 돌아간다
        // (붙들면 쉬게 둔 확대·판서가 유휴 모드에 고아로 남는다).
        if self.cap.return_target.is_some()
            || !had_annot
            || self.snapshot.is_none()
            || self.cap.frames.is_empty()
            || rect.is_none()
        {
            self.end_capture();
            return;
        }
        let rect = rect.unwrap();
        self.clear_discarded_capture();
        let snapshot = self.snapshot.take().expect("checked above");
        let frames = std::mem::take(&mut self.cap.frames);
        let cursor_sprite = self.cap.cursor.take();
        let annot_items = self.cap.annot.items.clone();
        let annot_snapshots = self.cap.annot.snapshots.clone();
        self.ports.overlay.hide_keep_frames(session);
        self.transition_to_rest(crate::mode_coordinator::ModeTransitionOpts::mode_only());
        self.cap.synthetic_monitors.clear();
        self.cap.delay_capture = false;
        self.end_selection();
        self.after_capture_end();
        if let Some(p) = self.pending.take() {
            let mut timing = p.timing;
            if timing.ready_ms.is_none() {
                timing.ready_ms = p.cursor_ready_ms.or(p.all_ready_ms);
            }
            if timing.frame_ms.is_some() || timing.ready_ms.is_some() {
                self.record_timing(&timing);
            }
        }
        self.cap.discarded = Some(DiscardedCapture {
            old_session: session,
            kind,
            snapshot,
            frames,
            cursor_sprite,
            rect,
            annot_items,
            annot_snapshots,
            at: Instant::now(),
        });
        self.island(IslandEvent::new(IslandKind::End, ""));
        let ev = IslandEvent::new(IslandKind::Info, self.t("island.capture.annotDiscarded"))
            .button(&self.t("island.capture.annotRestoreBtn"), ACTION_CAPTURE_RESTORE, None)
            .duration_ms(CAPTURE_UNDO_TTL.as_millis() as u32);
        self.island(ev);
        // 캡처 중 표시를 미뤄 둔 핀은 버린 캡처와 상관없이 지금 보인다(end_capture와 같은 규칙)
        self.flush_deferred_pins();
        self.emit_state();
    }

    /// 버린 주석 캡처를 같은 정지 화면·같은 범위·같은 주석으로 다시 연다(R2-UNDO-1).
    pub fn restore_discarded_capture(&mut self) -> bool {
        self.restore_discarded_capture_at(Instant::now())
    }

    /// `now` = 지금 시각(5초 만료 판정용, 시험은 나중 시각을 넘긴다).
    pub fn restore_discarded_capture_at(&mut self, now: Instant) -> bool {
        let Some(d) = self.cap.discarded.take() else { return false };
        if now.saturating_duration_since(d.at) >= CAPTURE_UNDO_TTL || self.ports.probe.secure_desktop() {
            self.ports.overlay.drop_held_frames(d.old_session);
            return false;
        }
        if !self.prepare_zoom_for_capture() {
            self.cap.discarded = Some(d);
            return false;
        }
        self.prepare_overlays();
        let layout = self.prepared.clone().unwrap_or_default();
        if layout.fingerprint() != d.snapshot.layout.fingerprint() {
            self.ports.overlay.drop_held_frames(d.old_session);
            return false;
        }
        self.end_capture();
        self.end_draw_for_switch();

        self.session_seq += 1;
        let session = self.session_seq;
        self.overlay_epoch += 1;
        let overlay_epoch = self.overlay_epoch;
        let single_surface = resolve_single_surface(self.settings.bool("capture.singleSurface"));
        let magnet_enabled = self.settings.bool("capture.magnet");
        let restored_annotations = (!d.annot_snapshots.is_empty()).then(|| serde_json::Value::Array(d.annot_snapshots.values().cloned().collect()));
        let overlay = OverlaySession {
            session,
            kind: d.kind,
            cursor: d.snapshot.cursor,
            native_frame: false,
            single_surface,
            magnet_enabled,
            epoch: overlay_epoch,
            highlight: Some(d.rect),
            monitors: layout
                .monitors
                .iter()
                .map(|m| OverlayMonitor { id: m.id, bounds: m.bounds, work: m.work, scale: m.scale, primary: m.primary, frame_url: None })
                .collect(),
            fixed_size: None,
            restored_annotations,
        };
        self.cap.single_surface = single_surface;
        self.cap.layout_version = overlay_epoch;
        self.cap.last_session = session;
        let kept = d.frames.clone();
        self.warm_evidence(&d.snapshot, &kept, d.snapshot.cursor);
        if let Err(e) = self.ports.overlay.show(&overlay, d.frames) {
            log::warn!("capture restore overlay show failed: {e}");
            self.ports.overlay.drop_held_frames(d.old_session);
            self.ports.overlay.hide(session);
            self.end_selection();
            self.island(IslandEvent::new(IslandKind::Problem, self.t("island.capture.openError")));
            return false;
        }
        let mut snap = d.snapshot;
        snap.id = session;
        let cursor = snap.cursor;
        self.snapshot = Some(snap);
        self.cap.cursor = d.cursor_sprite;
        self.mode = Mode::Capture { session, kind: d.kind, started_ms: self.now_ms() };
        let order: BTreeMap<u32, u64> = d.annot_items.keys().enumerate().map(|(i, &m)| (m, (i + 1) as u64)).collect();
        let order_seq = order.len() as u64;
        self.cap.annot = AnnotState { session, items: d.annot_items, order, order_seq, snapshots: d.annot_snapshots, ..Default::default() };
        let mut event = self.capture_island(d.kind);
        event.avoid_rect = Some(d.rect);
        self.island(event);
        self.emit_state();
        self.start_selection_confirmed(kept, cursor, d.rect);
        self.after_entry(d.kind, cursor);
        self.track(crate::ports::TelemetryEvent::activity("capture_restored", Some("capture_region")));
        true
    }

    /// 5초가 지난 되살리기 대기를 비우고 정지 프레임을 놓는다. 놓았으면 true.
    pub fn expire_discarded_capture(&mut self) -> bool {
        self.expire_discarded_capture_at(Instant::now())
    }

    pub fn expire_discarded_capture_at(&mut self, now: Instant) -> bool {
        let Some(d) = self.cap.discarded.as_ref() else { return false };
        if now.saturating_duration_since(d.at) < CAPTURE_UNDO_TTL {
            return false;
        }
        self.clear_discarded_capture()
    }

    /// 다른 모드가 시작되거나 시스템 사건이 오면 붙들어 둔 정지 프레임을 즉시 놓는다(메모리 남김 0).
    pub fn clear_discarded_capture(&mut self) -> bool {
        let Some(d) = self.cap.discarded.take() else { return false };
        self.ports.overlay.drop_held_frames(d.old_session);
        true
    }

    /// 버린 주석 캡처의 프레임을 아직 붙들고 있는지(시험·진단).
    pub fn discarded_capture_held(&self) -> bool {
        self.cap.discarded.is_some()
    }

    /// 지금 세션에 주석이 하나라도 있는지.
    pub fn capture_annotated(&self) -> bool {
        self.annotated()
    }

    fn annotated(&self) -> bool {
        self.session().is_some_and(|s| self.cap.annot.session == s && self.cap.annot.items.values().any(|&n| n > 0))
    }

    fn picked_metrics(&self) -> Option<&RecogMetrics> {
        let level = self.cap.selector.as_ref()?.picked_level()?;
        self.cap.metrics.as_ref()?.get(level)
    }

    /// 고르기 상태 기계가 낸 결과. 주석이 없으면 지금 경로, 있으면 오버레이에 주석 층을 부탁한다.
    fn commit(&mut self, action: CommitAction, rect: PhysRect) {
        self.commit_with_opts(action, rect, None);
    }

    fn commit_with_opts(&mut self, action: CommitAction, rect: PhysRect, save_opts: Option<SaveImageOverride>) {
        let Some(session) = self.session() else { return };
        // 판정 계측(R2-CAP-6): 숫자만 — 근거 종류 비트·가림 비율·고른 단계/사슬 길이(창 제목 없음)
        if let Some(m) = self.picked_metrics() {
            log::info!(
                "capture pick: level {} of {}, sources {:#05b}, occluded {:.0}%",
                m.picked_level,
                m.chain_len,
                m.sources,
                m.occluded_ratio * 100.0
            );
        } else {
            log::info!("capture pick: manual");
        }
        if !self.annotated() {
            self.commit_plain_with_opts(action, rect, save_opts);
            return;
        }
        let now = self.clock_ms();
        self.tick_annot_commit(now);
        // 주석 있는 핀 커밋이 이미 진행 중이면 중복 핀 생성 방지
        if action == CommitAction::Pin && self.cap.annot.pending.as_ref().is_some_and(|p| p.request.session == session && p.request.action == CommitAction::Pin) {
            return;
        }
        let expected: BTreeSet<u32> = self.cap.annot.items.iter().filter(|(_, &n)| n > 0).map(|(&m, _)| m).collect();
        self.cap.annot.seq += 1;
        let req = CommitRequest { session, seq: self.cap.annot.seq, action, rect };
        if self.ports.overlay.request_commit(&req) {
            self.wake_ticker();
            self.cap.annot.pending = Some(PendingCommit {
                op: PendingOp::new(session, req.seq, now.saturating_add(5_000), ()),
                request: req,
                save_opts,
                expected,
                received: BTreeSet::new(),
                parts: Vec::new(),
            });
        } else {
            // 실패 안전: 주석/모자이크가 빠진 원본 이미지를 내보내지 않고 오류를 알린 뒤 캡처를 유지한다.
            self.cap.annot.pending = None;
            log::warn!("annotation request not delivered; aborting commit without leaking plain capture");
            self.island(IslandEvent::new(IslandKind::Problem, self.t("island.capture.annotCommitError")));
        }
    }

    fn finish_pending_commit(&mut self) {
        let Some(mut p) = self.cap.annot.pending.take() else { return };
        p.parts.sort_by_key(|part| (part.order, part.monitor_id.unwrap_or(u32::MAX)));
        let mut mosaics = Vec::new();
        let mut overlays = Vec::new();
        let mut attrs: Vec<String> = Vec::new();
        for part in p.parts {
            mosaics.extend(part.mosaics);
            if !part.overlay.is_empty() {
                overlays.push(part.overlay);
            }
            if let Some(a) = part.attribution {
                let t = a.trim();
                if !t.is_empty() && !attrs.iter().any(|x| x == t) {
                    attrs.push(t.to_string());
                }
            }
        }
        mosaics.truncate(MAX_COMMIT_MOSAICS);
        let attribution = if attrs.is_empty() { None } else { Some(attrs.join(" | ")) };
        self.cap.annot.layer = Some(AnnotLayer { mosaics, overlays, attribution });
        self.commit_plain_with_opts(p.request.action, p.request.rect, p.save_opts);
        self.cap.annot.layer = None;
    }

    fn commit_plain_with_opts(&mut self, action: CommitAction, rect: PhysRect, save_opts: Option<SaveImageOverride>) {
        match action {
            CommitAction::Copy => self.finish(rect, false, false),
            CommitAction::Save => self.finish_with_opts(rect, true, false, CaptureToastSource::Region, save_opts),
            CommitAction::QuickSave => self.finish_with_opts(rect, true, true, CaptureToastSource::Region, save_opts),
            CommitAction::Pin => self.pin_rect(rect),
            CommitAction::SaveAs => {
                self.cap.save_as_session = self.session();
                self.finish_with_opts(rect, false, false, CaptureToastSource::Region, save_opts);
                // 렌더가 비동기면 결과를 낼 때까지 남겨 두고, 동기 경로가 끝났거나 실패했으면 여기서 떼어 낸다
                if self.cap.pending_rect.is_none() {
                    self.cap.save_as_session = None;
                }
            }
        }
    }

    /// 오버레이가 보낸 주석 층으로 부탁해 둔 결과를 낸다. 세션·순번이 다르면(늦은 답·두 번 답) 무시.
    /// 층 크기가 범위와 다르면 해당 층은 건너뛴다(잘못 겹치지 않게).
    pub fn capture_commit_annotated(&mut self, commit: AnnotatedCommit) {
        let Some(session) = self.session() else { return };
        let now = self.clock_ms();
        let AnnotatedCommit { meta, overlay } = commit;
        let Some(pending_expired) = self
            .cap
            .annot
            .pending
            .as_ref()
            .filter(|p| p.op.matches_response(meta.session, meta.seq) && p.request.session == session)
            .map(|p| p.op.is_expired(now))
        else {
            log::debug!("annotation answer ignored (session {} seq {})", meta.session, meta.seq);
            return;
        };
        if pending_expired {
            self.cap.annot.pending = None;
            log::warn!("annotation answer arrived after expiration (session {} seq {})", meta.session, meta.seq);
            self.island(IslandEvent::new(IslandKind::Problem, self.t("island.capture.annotCommitError")));
            return;
        }
        if meta.failed {
            self.cap.annot.pending = None;
            log::warn!("annotation commit failed on overlay (session {} seq {})", meta.session, meta.seq);
            self.island(IslandEvent::new(IslandKind::Problem, self.t("island.capture.annotCommitError")));
            return;
        }
        let Some(pending) = self.cap.annot.pending.as_mut() else { return };
        let mid = match meta.monitor_id {
            Some(id) => {
                if !pending.expected.contains(&id) || !pending.received.insert(id) {
                    log::debug!("annotation answer ignored (monitor {id} session {} seq {})", meta.session, meta.seq);
                    return;
                }
                id
            }
            None => {
                let Some(next) = pending.expected.difference(&pending.received).next().copied() else {
                    log::debug!("annotation answer ignored (no expected monitor left)");
                    return;
                };
                pending.received.insert(next);
                next
            }
        };
        let req = pending.request;
        let (w, h) = (req.rect.w.max(0) as u32, req.rect.h.max(0) as u32);
        let sized = overlay.is_empty() || (meta.w == w && meta.h == h && overlay.len() as u64 == u64::from(w) * u64::from(h) * 4);
        if !sized {
            // 실패 안전: 층 크기가 어긋나면 모자이크/주석이 빠진 평면 이미지를 내보내지 않고 오류만 알린다.
            log::warn!("annotation layer {}x{} ({} bytes) does not match range {w}x{h}", meta.w, meta.h, overlay.len());
            self.cap.annot.pending = None;
            self.island(IslandEvent::new(IslandKind::Problem, self.t("island.capture.annotCommitError")));
            return;
        }
        let order_key = self.cap.annot.order.get(&mid).copied().unwrap_or(u64::MAX);
        pending.parts.push(CommitPart {
            order: order_key,
            monitor_id: Some(mid),
            mosaics: meta.mosaics,
            overlay,
            attribution: meta.attribution,
        });
        if pending.expected.is_subset(&pending.received) {
            self.finish_pending_commit();
        }
    }

    /// 틱으로 처리할 일이 없는 동안에는 메인 루프로 아무것도 보내지 않는다.
    pub fn next_tick_delay(&self) -> Option<std::time::Duration> {
        use std::time::Duration;
        // 녹화·스크롤 워커가 결과를 올렸으면 바로 반영한다 — 워커는 완료 때 티커를 깨우므로 휴면 중이어도 여기로 온다.
        if self.has_ready_async_work() {
            return Some(Duration::ZERO);
        }
        // 워커가 일하는 중(시작·마무리·복구·스크롤 단계)에는 깨움을 놓쳐도 다음 틱에 거두게 루프를 살려 둔다.
        if self.recording_active() || self.rec.delay.is_some() || self.cap.scroll.is_some()
            || self.has_pending_record_work()
            || self.has_pending_scroll_work()
            || !self.topmost.pinned.is_empty()
            || (self.rec.leftovers_pending && self.mode == Mode::Idle)
        {
            return Some(Duration::from_millis(250));
        }
        let annotation = self.cap.annot.pending.as_ref()
            .map(|p| Duration::from_millis(p.op.deadline_ms.saturating_sub(self.clock_ms())));
        let discarded = self.cap.discarded.as_ref().map(|d| CAPTURE_UNDO_TTL.saturating_sub(d.at.elapsed()));
        let recent = (!self.cap.recent.views(0).is_empty()).then_some(Duration::from_secs(60));
        // 잠긴 설정 파일의 회복을 기다리는 동안은 주기 틱을 돌리지 않는다 — 저장소가 다시 읽으면 틱을 깨운다.
        let store_recovery = (self.store_recovering && self.ports.store.has_recovered()).then_some(Duration::ZERO);
        let entry_watch = self.entry_watch_delay();
        [annotation, discarded, recent, store_recovery, entry_watch].into_iter().flatten().min()
    }

    pub(crate) fn tick_annot_commit(&mut self, now: u64) {
        if self.cap.annot.pending.as_ref().is_some_and(|p| p.op.is_expired(now)) {
            self.cap.annot.pending = None;
            log::warn!("annotation commit timed out waiting for overlay layers; aborting commit");
            self.island(IslandEvent::new(IslandKind::Problem, self.t("island.capture.annotCommitError")));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 진입_계측은_진입했을_때만_한_줄() {
        assert_eq!(EntryProbe::default().line(), None, "진입 안 했으면 없음");
        let p = EntryProbe {
            pressed: Some(Instant::now()),
            window: Some(1),
            v_ms: Some((12.34, 40.0)),
            a_ms: Some((95.0, 120.0, 80.4)),
            moves: vec![0.5, 1.0, 2.0],
            first_highlight_ms: None,
            first_move: None,
        };
        let line = p.line().unwrap();
        assert!(line.contains("V first 12.3 (main 40.0) ms"), "{line}");
        assert!(line.contains("A first 95.0 (main 120.0, index 80) ms"), "{line}");
        assert!(line.contains("moves 3 p50 1.00 p95 2.00 max 2.00 ms"), "{line}");
        let none = EntryProbe { pressed: Some(Instant::now()), ..Default::default() }.line().unwrap();
        assert!(none.contains("V first - ms, A first - ms, moves 0"), "{none}");
    }

    #[test]
    fn 확정시_잔상_호출되고_취소시_호출안됨() {
        use crate::ports::*;
        use crate::state::{InkState, OverlaySession};
        use ink_domain::geometry::{Monitor, MonitorLayout};
        use ink_domain::naming::NameContext;
        use ink_domain::shortcuts::Platform;
        use ink_domain::snapshot::CaptureKind;
        use std::sync::Mutex;

        #[derive(Clone, Default)]
        struct Log(Arc<Mutex<Vec<String>>>);
        impl OverlayHost for Log {
            fn prepare(&mut self, _layout: &MonitorLayout) {}
            fn show(&mut self, _session: &OverlaySession, _frames: Vec<Frame>) -> Result<Option<Instant>, String> {
                Ok(None)
            }
            fn highlight(&mut self, _session: u64, _rect: Option<PhysRect>) {}
            fn hide(&mut self, session: u64) {
                self.0.lock().unwrap().push(format!("hide:{session}"));
            }
            fn flash_afterimage(&mut self, session: u64, rect: PhysRect, layout: &MonitorLayout) {
                self.0.lock().unwrap().push(format!("flash:{session}:{}x{}:{}", rect.w, rect.h, layout.monitors.len()));
            }
        }

        struct Stub;
        impl HotkeyRegistry for Stub {
            fn register(&mut self, _s: &str, _a: &str) -> Result<(), HotkeyError> { Ok(()) }
            fn unregister(&mut self, _a: &str) {}
        }
        impl SystemProbe for Stub {
            fn running_apps(&self) -> Vec<String> { vec![] }
            fn live_bindings(&self) -> Option<Vec<ink_domain::shortcuts::LiveBinding>> { Some(vec![]) }
        }
        impl SettingsStore for Stub {
            fn load(&mut self) -> Loaded { Loaded::default() }
            fn save_section(&mut self, _n: &str, _d: &serde_json::Value) -> Result<(), StoreError> { Ok(()) }
            fn location(&self) -> StoreLocation { StoreLocation::default() }
        }
        impl Notifier for Stub {
            fn state(&self, _s: &InkState) {}
            fn island(&self, _e: &IslandEvent) {}
        }
        impl ScreenSource for Stub {
            fn capture(&mut self, layout: &MonitorLayout) -> Result<Vec<Frame>, String> {
                Ok(layout.monitors.iter().map(|m| Frame { monitor_id: m.id, width: m.bounds.w as u32, height: m.bounds.h as u32, bgra: Arc::new(vec![0; (m.bounds.w * m.bounds.h * 4) as usize]) }).collect())
            }
        }
        impl WindowCatalog for Stub {
            fn windows(&self) -> Vec<RawWindow> { vec![] }
        }
        impl MonitorProbe for Stub {
            fn layout(&self) -> MonitorLayout {
                MonitorLayout::new(vec![Monitor { id: 0, bounds: PhysRect::new(0, 0, 64, 48), work: PhysRect::new(0, 0, 64, 48), scale: 1.0, primary: true }])
            }
            fn cursor(&self) -> PhysPoint { PhysPoint { x: 10, y: 10 } }
        }
        impl ElementSource for Stub {
            fn request(&self, _w: u64, _e: &str) {}
            fn elements_at(&self, _w: u64, _p: PhysPoint) -> Vec<ink_domain::recog::ElementCand> { vec![] }
            fn clear(&self) {}
        }
        impl Clipboard for Stub {
            fn set_image(&mut self, _w: u32, _h: u32, _bgra: &[u8]) -> Result<(), String> { Ok(()) }
            fn set_text(&mut self, _t: &str) -> Result<(), String> { Ok(()) }
        }
        impl FileSink for Stub {
            fn save_png(&mut self, _f: &str, stem: &str, _w: u32, _h: u32, _bgra: &[u8]) -> Result<SavedFile, String> {
                Ok(SavedFile { name: format!("{stem}.png"), path: format!("{stem}.png"), fell_back: false, bytes: 0 })
            }
        }
        impl Clock for Stub {
            fn local(&self) -> NameContext { NameContext { year: 2026, month: 11, day: 26, hour: 10, minute: 0, second: 0, app: None, n: 0 } }
            fn unix(&self) -> u64 { 0 }
        }

        let log = Log::default();
        let ports = Ports {
            hotkeys: Box::new(Stub),
            probe: Box::new(Stub),
            store: Box::new(Stub),
            notifier: Box::new(Stub),
            screen: Box::new(Stub),
            windows: Box::new(Stub),
            monitors: Box::new(Stub),
            overlay: Box::new(log.clone()),
            elements: Box::new(Stub),
            vision: Box::new(NoVision),
            clipboard: Box::new(Stub),
            files: Box::new(Stub),
            pins: Box::new(NoPins),
            clock: Box::new(Stub),
        };
        let mut svc = InkService::new(ports, Platform::Win, "test");
        svc.start_capture(CaptureKind::Region);
        svc.capture_input(CaptureInput::Command { name: "copy".into() });
        assert_eq!(log.0.lock().unwrap().as_slice(), ["hide:1", "flash:1:64x48:1"]);

        log.0.lock().unwrap().clear();
        svc.start_capture(CaptureKind::Region);
        svc.capture_input(CaptureInput::Command { name: "cancel".into() });
        assert_eq!(log.0.lock().unwrap().as_slice(), ["hide:2"]);
    }

    /// `[머리 길이 u32 LE][머리 JSON][RGBA]` 본문 만들기(ink-client encodeAnnotatedCommit과 같은 모양).
    fn body(meta: &str, rgba: &[u8]) -> Vec<u8> {
        let mut b = (meta.len() as u32).to_le_bytes().to_vec();
        b.extend_from_slice(meta.as_bytes());
        b.extend_from_slice(rgba);
        b
    }

    #[test]
    fn 주석_본문은_머리_길이_json_rgba로_푼다() {
        let c = AnnotatedCommit::decode(&body(
            r#"{"session":3,"seq":2,"action":"quickSave","w":1,"h":1,"mosaics":[{"x":0,"y":0,"w":4,"h":4,"block":2}]}"#,
            &[255, 0, 0, 255],
        ))
        .unwrap();
        assert_eq!(c.meta.session, 3);
        assert_eq!(c.meta.seq, 2);
        assert_eq!(c.meta.action, CommitAction::QuickSave);
        assert_eq!(c.meta.mosaics, vec![image::MosaicRect { x: 0, y: 0, w: 4, h: 4, block: 2 }]);
        assert_eq!(c.overlay, vec![255, 0, 0, 255]);
        // 층 없이 모자이크만·w/h 생략
        let only = AnnotatedCommit::decode(&body(r#"{"session":1,"seq":1,"action":"pin"}"#, &[])).unwrap();
        assert!(only.overlay.is_empty() && only.meta.mosaics.is_empty() && only.meta.w == 0);
        // 망가진 본문
        assert!(AnnotatedCommit::decode(&[1, 0]).is_err(), "길이 4바이트도 없음");
        assert!(AnnotatedCommit::decode(&body("{", &[])).is_err(), "JSON 아님");
        let mut cut = body(r#"{"session":1,"seq":1,"action":"copy"}"#, &[]);
        cut.truncate(10);
        assert!(AnnotatedCommit::decode(&cut).is_err(), "머리가 잘림");
        assert!(AnnotatedCommit::decode(&body(r#"{"session":1,"seq":1,"action":"print"}"#, &[])).is_err(), "모르는 동작");
        let huge = ((MAX_COMMIT_META + 1) as u32).to_le_bytes();
        assert!(AnnotatedCommit::decode(&huge).is_err(), "머리 한도");
    }

    #[test]
    fn 주석_버릴때만_5초_되살리기_섬과_복원_및_만료_해제() {
        use crate::ports::*;
        use crate::state::{InkState, OverlaySession};
        use ink_domain::geometry::{Monitor, MonitorLayout};
        use ink_domain::naming::NameContext;
        use ink_domain::shortcuts::Platform;
        use ink_domain::snapshot::CaptureKind;
        use std::sync::Mutex;

        #[derive(Clone, Default)]
        struct Rec {
            events: Vec<String>,
            shown: Vec<OverlaySession>,
            islands: Vec<IslandEvent>,
            captures: usize,
        }

        #[derive(Clone, Default)]
        struct Fake(Arc<Mutex<Rec>>);

        impl OverlayHost for Fake {
            fn prepare(&mut self, _layout: &MonitorLayout) {}
            fn show(&mut self, session: &OverlaySession, _frames: Vec<Frame>) -> Result<Option<Instant>, String> {
                let mut g = self.0.lock().unwrap();
                g.events.push(format!("show:{}", session.session));
                g.shown.push(session.clone());
                Ok(None)
            }
            fn highlight(&mut self, _session: u64, _rect: Option<PhysRect>) {}
            fn hide(&mut self, session: u64) {
                self.0.lock().unwrap().events.push(format!("hide:{session}"));
            }
            fn hide_keep_frames(&mut self, session: u64) {
                self.0.lock().unwrap().events.push(format!("hide_keep:{session}"));
            }
            fn drop_held_frames(&mut self, session: u64) {
                self.0.lock().unwrap().events.push(format!("drop_held:{session}"));
            }
        }
        impl Notifier for Fake {
            fn state(&self, _s: &InkState) {}
            fn island(&self, e: &IslandEvent) {
                self.0.lock().unwrap().islands.push(e.clone());
            }
        }
        impl ScreenSource for Fake {
            fn capture(&mut self, layout: &MonitorLayout) -> Result<Vec<Frame>, String> {
                self.0.lock().unwrap().captures += 1;
                Ok(layout
                    .monitors
                    .iter()
                    .map(|m| Frame { monitor_id: m.id, width: m.bounds.w as u32, height: m.bounds.h as u32, bgra: Arc::new(vec![7; (m.bounds.w * m.bounds.h * 4) as usize]) })
                    .collect())
            }
        }
        struct Stub;
        impl HotkeyRegistry for Stub {
            fn register(&mut self, _s: &str, _a: &str) -> Result<(), HotkeyError> { Ok(()) }
            fn unregister(&mut self, _a: &str) {}
        }
        impl SystemProbe for Stub {
            fn foreground_window(&self) -> Option<u64> { Some(7) }
            fn running_apps(&self) -> Vec<String> { vec![] }
            fn live_bindings(&self) -> Option<Vec<ink_domain::shortcuts::LiveBinding>> { Some(vec![]) }
        }
        impl SettingsStore for Stub {
            fn load(&mut self) -> Loaded { Loaded::default() }
            fn save_section(&mut self, _n: &str, _d: &serde_json::Value) -> Result<(), StoreError> { Ok(()) }
            fn location(&self) -> StoreLocation { StoreLocation::default() }
        }
        impl WindowCatalog for Stub {
            fn windows(&self) -> Vec<RawWindow> {
                vec![RawWindow { handle: 7, rect: PhysRect::new(0, 0, 80, 64), visible: true, ..Default::default() }]
            }
        }
        impl MonitorProbe for Stub {
            fn layout(&self) -> MonitorLayout {
                MonitorLayout::new(vec![Monitor { id: 0, bounds: PhysRect::new(0, 0, 128, 96), work: PhysRect::new(0, 0, 128, 96), scale: 1.0, primary: true }])
            }
            fn cursor(&self) -> PhysPoint { PhysPoint { x: 20, y: 20 } }
        }
        impl ElementSource for Stub {
            fn request(&self, _w: u64, _e: &str) {}
            fn elements_at(&self, _w: u64, _p: PhysPoint) -> Vec<ink_domain::recog::ElementCand> { vec![] }
            fn clear(&self) {}
        }
        impl Clipboard for Stub {
            fn set_image(&mut self, _w: u32, _h: u32, _bgra: &[u8]) -> Result<(), String> { Ok(()) }
            fn set_text(&mut self, _t: &str) -> Result<(), String> { Ok(()) }
        }
        impl FileSink for Stub {
            fn save_png(&mut self, _f: &str, stem: &str, _w: u32, _h: u32, _bgra: &[u8]) -> Result<SavedFile, String> {
                Ok(SavedFile { name: format!("{stem}.png"), path: format!("{stem}.png"), fell_back: false, bytes: 0 })
            }
        }
        impl Clock for Stub {
            fn local(&self) -> NameContext { NameContext { year: 2026, month: 11, day: 27, hour: 15, minute: 0, second: 0, app: None, n: 0 } }
            fn unix(&self) -> u64 { 0 }
        }

        let make_svc = |rec: &Fake| {
            let ports = Ports {
                hotkeys: Box::new(Stub),
                probe: Box::new(Stub),
                store: Box::new(Stub),
                notifier: Box::new(rec.clone()),
                screen: Box::new(rec.clone()),
                windows: Box::new(Stub),
                monitors: Box::new(Stub),
                overlay: Box::new(rec.clone()),
                elements: Box::new(Stub),
                vision: Box::new(NoVision),
                clipboard: Box::new(Stub),
                files: Box::new(Stub),
                pins: Box::new(NoPins),
                clock: Box::new(Stub),
            };
            InkService::new(ports, Platform::Mac, "test")
        };

        let mut pin_svc = make_svc(&Fake::default());
        pin_svc.cap.pins.insert(
            1,
            PinRecord {
                content: PinContent::Text {
                    full: "test".into(),
                },
                visible: true,
                deferred_show: false,
                natural_logical: (100.0, 50.0),
                base_logical: (100.0, 50.0),
                anchor_cursor: PhysPoint::default(),
                target_monitor_id: 0,
                fit_stage: FitStage::MeasuredFit,
                theme_id: String::new(),
                image_frame: String::new(),
                layout_rev: 0,
            },
        );
        pin_svc.pin_resize_commit(1, (120.0, 60.0));
        assert_eq!(pin_svc.cap.pins[&1].base_logical, (120.0, 60.0));
        for size in [
            (f64::NAN, 60.0),
            (120.0, f64::INFINITY),
            (120.0, f64::NEG_INFINITY),
        ] {
            pin_svc.pin_resize_commit(1, size);
            assert_eq!(pin_svc.cap.pins[&1].base_logical, (120.0, 60.0), "{size:?}");
        }

        // 1) 주석이 없으면 지금처럼 그냥 닫힌다
        let rec = Fake::default();
        let mut svc = make_svc(&rec);
        svc.start_capture(CaptureKind::Region);
        svc.capture_input(CaptureInput::Command { name: "cancel".into() });
        assert_eq!(svc.mode(), Mode::Idle);
        assert!(!svc.discarded_capture_held());
        {
            let g = rec.0.lock().unwrap();
            assert!(g.events.contains(&"hide:1".to_string()));
            assert!(!g.events.iter().any(|e| e.starts_with("hide_keep:")));
            assert!(!g.islands.iter().any(|i| i.button.as_ref().is_some_and(|b| b.action == ACTION_CAPTURE_RESTORE)));
        }

        // 2) 주석이 있을 때 Esc/닫기 → 5초 되살리기 섬 + 프레임 유지 → 되살리기(화면 재찍기 0회)
        let rec = Fake::default();
        let mut svc = make_svc(&rec);
        svc.start_capture(CaptureKind::Region);
        // 드래그로 범위 확정
        svc.capture_input(CaptureInput::Down { x: 10, y: 12, button: 0 });
        svc.capture_input(CaptureInput::Move { x: 70, y: 52 });
        svc.capture_input(CaptureInput::Up { x: 70, y: 52, button: 0 });
        let want_rect = svc.cap.selector.as_ref().unwrap().rect().unwrap();
        let snap_json = serde_json::json!({ "monitorId": 0, "anchor": { "x": want_rect.x, "y": want_rect.y }, "document": { "pages": [{ "id": "page-1", "items": [{ "id": "s1" }] }] } });
        svc.capture_annotations_with_data(1, 0, 1, Some(snap_json.clone()));
        let captures_before_cancel = rec.0.lock().unwrap().captures;

        svc.capture_input(CaptureInput::Command { name: "cancel".into() });
        assert_eq!(svc.mode(), Mode::Idle);
        assert!(svc.discarded_capture_held());
        {
            let g = rec.0.lock().unwrap();
            assert!(g.events.contains(&"hide_keep:1".to_string()));
            let isl = g.islands.last().unwrap();
            assert_eq!(isl.text, "주석을 지웠어요");
            assert_eq!(isl.duration_ms, Some(5000));
            let btn = isl.button.as_ref().unwrap();
            assert_eq!(btn.label, "되살리기");
            assert_eq!(btn.action, ACTION_CAPTURE_RESTORE);
        }

        assert!(svc.restore_discarded_capture());
        assert!(!svc.discarded_capture_held());
        assert!(matches!(svc.mode(), Mode::Capture { session: 2, .. }));
        assert!(svc.capture_annotated());
        assert_eq!(svc.cap.selector.as_ref().unwrap().rect(), Some(want_rect));
        assert_eq!(svc.cap.selector.as_ref().unwrap().view().phase, ink_domain::selection::Phase::Confirmed);
        {
            let g = rec.0.lock().unwrap();
            assert_eq!(g.captures, captures_before_cancel, "정지 프레임을 재사용해 새로 찍지 않음");
            let shown = g.shown.last().unwrap();
            assert_eq!(shown.session, 2);
            assert_eq!(shown.highlight, Some(want_rect));
            assert_eq!(shown.restored_annotations, Some(serde_json::json!([snap_json])));
        }

        // 3) 5초 만료되면 프레임을 놓고 되살리기 불가
        svc.capture_input(CaptureInput::Command { name: "cancel".into() });
        assert!(svc.discarded_capture_held());
        let future = svc.cap.discarded.as_ref().unwrap().at + CAPTURE_UNDO_TTL;
        assert!(svc.expire_discarded_capture_at(future));
        assert!(!svc.discarded_capture_held());
        assert!(!svc.restore_discarded_capture_at(future));
        assert!(rec.0.lock().unwrap().events.contains(&"drop_held:2".to_string()));

        // 4) 다른 모드가 시작되거나 시스템 잠금이면 즉시 놓음
        svc.start_capture(CaptureKind::Region);
        svc.capture_annotations_with_data(3, 0, 1, Some(snap_json));
        svc.capture_input(CaptureInput::Command { name: "cancel".into() });
        assert!(svc.discarded_capture_held());
        svc.start_capture(CaptureKind::Region);
        assert!(!svc.discarded_capture_held());
        assert!(rec.0.lock().unwrap().events.contains(&"drop_held:3".to_string()));

        // 사슬을 한 단계 넓혀 클릭하고, 취소 뒤 다음 세션에 계측이 남는지 본다.
        svc.capture_input(CaptureInput::Move { x: 30, y: 30 });
        svc.capture_input(CaptureInput::Wheel { dy: -1 });
        assert_eq!(svc.picked_metrics().unwrap().picked_level, 1);
        svc.capture_input(CaptureInput::Down { x: 30, y: 30, button: 0 });
        svc.capture_input(CaptureInput::Up { x: 30, y: 30, button: 0 });
        let picked = svc.picked_metrics().unwrap();
        assert_eq!((picked.picked_level, picked.chain_len, picked.sources), (1, 2, 0));
        svc.capture_input(CaptureInput::Command { name: "cancel".into() });
        assert!(svc.cap.metrics.is_none());

        // 다른 바로 캡처가 시작되는 순간 이전 주석과 정지 프레임을 함께 놓는다.
        for slot in ["active", "delay"] {
            let rec = Fake::default();
            let mut svc = make_svc(&rec);
            svc.start_capture(CaptureKind::Region);
            svc.capture_annotations_with_data(1, 0, 1, None);
            svc.capture_input(CaptureInput::Command { name: "cancel".into() });
            assert!(svc.discarded_capture_held());
            svc.start_quick(slot);
            assert!(!svc.discarded_capture_held(), "{slot}");
            assert!(rec.0.lock().unwrap().events.contains(&"drop_held:1".to_string()), "{slot}");
        }
    }

    #[test]
    fn 다중모니터_gesture_seq와_호버배치_및_shift_활성제스처_방지() {
        use crate::ports::*;
        use crate::state::{InkState, OverlaySession};
        use ink_domain::geometry::{Monitor, MonitorLayout};
        use ink_domain::naming::NameContext;
        use ink_domain::shortcuts::Platform;
        use ink_domain::snapshot::CaptureKind;
        use std::sync::Mutex;

        #[derive(Clone, Default)]
        struct CapRec(Arc<Mutex<CapRecInner>>);
        #[derive(Default)]
        struct CapRecInner {
            views: Vec<CaptureView>,
            commands: Vec<String>,
            copied_texts: Vec<String>,
        }
        impl OverlayHost for CapRec {
            fn prepare(&mut self, _layout: &MonitorLayout) {}
            fn show(&mut self, _session: &OverlaySession, _frames: Vec<Frame>) -> Result<Option<Instant>, String> {
                Ok(None)
            }
            fn highlight(&mut self, _session: u64, _rect: Option<PhysRect>) {}
            fn hide(&mut self, _session: u64) {}
        }

        struct Stub(CapRec);
        impl HotkeyRegistry for Stub {
            fn register(&mut self, _s: &str, _a: &str) -> Result<(), HotkeyError> { Ok(()) }
            fn unregister(&mut self, _a: &str) {}
        }
        impl SystemProbe for Stub {
            fn running_apps(&self) -> Vec<String> { vec![] }
            fn live_bindings(&self) -> Option<Vec<ink_domain::shortcuts::LiveBinding>> { Some(vec![]) }
        }
        impl SettingsStore for Stub {
            fn load(&mut self) -> Loaded { Loaded::default() }
            fn save_section(&mut self, _n: &str, _d: &serde_json::Value) -> Result<(), StoreError> { Ok(()) }
            fn location(&self) -> StoreLocation { StoreLocation::default() }
        }
        impl Notifier for Stub {
            fn state(&self, _s: &InkState) {}
            fn island(&self, _e: &IslandEvent) {}
            fn capture(&self, view: &CaptureView) {
                self.0 .0.lock().unwrap().views.push(view.clone());
            }
            fn capture_command(&self, _session: u64, _monitor_id: u32, command: &str) {
                self.0 .0.lock().unwrap().commands.push(command.to_string());
            }
        }
        impl ScreenSource for Stub {
            fn capture(&mut self, layout: &MonitorLayout) -> Result<Vec<Frame>, String> {
                Ok(layout
                    .monitors
                    .iter()
                    .map(|m| Frame {
                        monitor_id: m.id,
                        width: m.bounds.w as u32,
                        height: m.bounds.h as u32,
                        bgra: Arc::new(vec![0xAA; (m.bounds.w * m.bounds.h * 4) as usize]),
                    })
                    .collect())
            }
        }
        impl WindowCatalog for Stub {
            fn windows(&self) -> Vec<RawWindow> { vec![] }
        }
        impl MonitorProbe for Stub {
            fn layout(&self) -> MonitorLayout {
                MonitorLayout::new(vec![
                    Monitor { id: 0, bounds: PhysRect::new(0, 0, 1920, 1080), work: PhysRect::new(0, 0, 1920, 1080), scale: 1.0, primary: true },
                    Monitor { id: 1, bounds: PhysRect::new(1920, 0, 1920, 1080), work: PhysRect::new(1920, 0, 1920, 1080), scale: 1.0, primary: false },
                ])
            }
            fn cursor(&self) -> PhysPoint { PhysPoint { x: 200, y: 200 } }
        }
        impl ElementSource for Stub {
            fn request(&self, _w: u64, _e: &str) {}
            fn elements_at(&self, _w: u64, _p: PhysPoint) -> Vec<ink_domain::recog::ElementCand> { vec![] }
            fn clear(&self) {}
        }
        impl Clipboard for Stub {
            fn set_image(&mut self, _w: u32, _h: u32, _bgra: &[u8]) -> Result<(), String> { Ok(()) }
            fn set_text(&mut self, t: &str) -> Result<(), String> {
                self.0 .0.lock().unwrap().copied_texts.push(t.to_string());
                Ok(())
            }
        }
        impl FileSink for Stub {
            fn save_png(&mut self, _f: &str, stem: &str, _w: u32, _h: u32, _bgra: &[u8]) -> Result<SavedFile, String> {
                Ok(SavedFile { name: format!("{stem}.png"), path: format!("{stem}.png"), fell_back: false, bytes: 0 })
            }
        }
        impl Clock for Stub {
            fn local(&self) -> NameContext { NameContext { year: 2026, month: 11, day: 30, hour: 10, minute: 0, second: 0, app: None, n: 0 } }
            fn unix(&self) -> u64 { 0 }
        }

        let rec = CapRec::default();
        let ports = Ports {
            hotkeys: Box::new(Stub(rec.clone())),
            probe: Box::new(Stub(rec.clone())),
            store: Box::new(Stub(rec.clone())),
            notifier: Box::new(Stub(rec.clone())),
            screen: Box::new(Stub(rec.clone())),
            windows: Box::new(Stub(rec.clone())),
            monitors: Box::new(Stub(rec.clone())),
            overlay: Box::new(rec.clone()),
            elements: Box::new(Stub(rec.clone())),
            vision: Box::new(NoVision),
            clipboard: Box::new(Stub(rec.clone())),
            files: Box::new(Stub(rec.clone())),
            pins: Box::new(NoPins),
            clock: Box::new(Stub(rec.clone())),
        };

        let mut svc = InkService::new(ports, Platform::Win, "test");
        svc.start_capture(CaptureKind::Region);

        // 1) idle hover 중 Shift는 RGB/HEX 토글을 보낸다
        svc.capture_input(CaptureInput::Key { key: "Shift".into(), code: "ShiftLeft".into(), ctrl: false, shift: true, alt: false, meta: false });
        assert_eq!(rec.0.lock().unwrap().commands, vec!["magnifier-rgb".to_string(), "magnifier-rgb".to_string()]);

        // 2) MagnifierReady(true) 보고 + C 키 색 복사 동작 확인
        svc.capture_input(CaptureInput::MagnifierReady { session: 1, monitor_id: 0, ready: true });
        svc.capture_input(CaptureInput::Key { key: "c".into(), code: "KeyC".into(), ctrl: false, shift: false, alt: false, meta: false });
        assert_eq!(rec.0.lock().unwrap().copied_texts, vec!["170, 170, 170".to_string()]);

        // 3) settled hover MoveBatch(16표본 coalesced): last_input_seq = max(seq) 반영
        svc.capture_input(CaptureInput::Move { x: 240, y: 240 });
        let samples: Vec<MoveSample> = (1..=16).map(|i| MoveSample { x: 240 + i, y: 240, alt: Some(false), shift: Some(false), seq: Some(100 + i as u64) }).collect();
        svc.capture_input(CaptureInput::MoveBatch { session: Some(1), gesture_id: None, samples });
        assert_eq!(svc.cap.last_input_seq, 116);

        // 4) 첫 제스처(gestureId=1) 진행 중 Shift 키는 magnifier-hex 토글을 막는다
        rec.0.lock().unwrap().commands.clear();
        svc.capture_input(CaptureInput::GestureDown { x: 200, y: 200, button: 0, alt: Some(false), shift: None, seq: Some(117), gesture_id: Some(1) });
        svc.capture_input(CaptureInput::MoveBatch {
            session: Some(1),
            gesture_id: Some(1),
            samples: vec![MoveSample { x: 500, y: 400, alt: Some(false), shift: Some(false), seq: Some(118) }],
        });
        svc.capture_input(CaptureInput::Key { key: "Shift".into(), code: "ShiftLeft".into(), ctrl: false, shift: true, alt: false, meta: false });
        assert!(rec.0.lock().unwrap().commands.is_empty(), "활성 제스처 중 Shift는 RGB/HEX 전환을 억제한다");

        svc.capture_input(CaptureInput::GestureUp { x: 500, y: 400, button: 0, alt: Some(false), shift: Some(false), seq: Some(119), gesture_id: Some(1), tail_moves: vec![] });
        // 우클릭 → hover 복귀 후 gesture_id=None 이동도 버려지지 않는다
        svc.capture_input(CaptureInput::Down { x: 500, y: 400, button: 2 });
        svc.capture_input(CaptureInput::Up { x: 500, y: 400, button: 2 });
        svc.capture_input(CaptureInput::MoveBatch {
            session: Some(1),
            gesture_id: None,
            samples: vec![MoveSample { x: 2100, y: 300, alt: Some(false), shift: Some(false), seq: Some(120) }],
        });
        assert_eq!(svc.cap.last_input_seq, 120);
        // 두 번째 제스처는 gesture_seq=2로 단조 증가한다 (slop 돌파 후 MoveBatch 시 emit_capture 발동)
        svc.capture_input(CaptureInput::GestureDown { x: 2100, y: 300, button: 0, alt: Some(false), shift: None, seq: Some(121), gesture_id: Some(2) });
        assert_eq!(svc.cap.gesture_seq, 2);
        svc.capture_input(CaptureInput::MoveBatch {
            session: Some(1),
            gesture_id: Some(2),
            samples: vec![MoveSample { x: 2300, y: 450, alt: Some(false), shift: Some(false), seq: Some(122) }],
        });
        let last_view = rec.0.lock().unwrap().views.last().unwrap().clone();
        assert_eq!(last_view.gesture_seq, Some(2));

        // 5) Confirmed 상태에서 바깥 클릭 시 단조 확장 + 전체 브로드캐스트, 바깥 드래그 시에도 gesture_seq 동기화
        svc.capture_input(CaptureInput::GestureUp { x: 2300, y: 450, button: 0, alt: Some(false), shift: Some(false), seq: Some(123), gesture_id: Some(2), tail_moves: vec![] });
        let before_expand = rec.0.lock().unwrap().views.last().unwrap().clone();
        assert_eq!(before_expand.selection.phase, Phase::Confirmed);
        assert_eq!(before_expand.selection.rect, Some(PhysRect::new(2100, 300, 200, 150)));

        // 바깥 클릭(모니터 0 x=500, y=380 -> 세로는 기존 [300..450) 안쪽이므로 불변, 가로만 500..2300으로 확장)
        svc.capture_input(CaptureInput::GestureDown { x: 500, y: 380, button: 0, alt: Some(false), shift: Some(false), seq: Some(124), gesture_id: Some(3) });
        assert_eq!(svc.cap.gesture_seq, 3);
        svc.capture_input(CaptureInput::GestureUp { x: 500, y: 380, button: 0, alt: Some(false), shift: Some(false), seq: Some(125), gesture_id: Some(3), tail_moves: vec![] });
        let expanded_view = rec.0.lock().unwrap().views.last().unwrap().clone();
        assert_eq!(expanded_view.selection.phase, Phase::Confirmed);
        assert_eq!(expanded_view.selection.rect, Some(PhysRect::new(500, 300, 1800, 150)));
        assert_eq!(expanded_view.target_monitors, None, "Confirmed 상태 갱신은 모든 모니터 창으로 전파된다");

        // Confirmed 바깥 드래그 시 armed_gesture가 None이어도 gesture_seq=4 동기화 + MoveBatch에 gesture_id=Some(4) 유지
        svc.capture_input(CaptureInput::GestureDown { x: 100, y: 100, button: 0, alt: Some(false), shift: Some(false), seq: Some(126), gesture_id: Some(4) });
        assert_eq!(svc.cap.gesture_seq, 4);
        svc.capture_input(CaptureInput::MoveBatch {
            session: Some(1),
            gesture_id: Some(4),
            samples: vec![MoveSample { x: 300, y: 250, alt: Some(false), shift: Some(false), seq: Some(127) }],
        });
        let redrag_view = rec.0.lock().unwrap().views.last().unwrap().clone();
        assert_eq!(redrag_view.selection.phase, Phase::Drag);
        assert_eq!(redrag_view.gesture_id, Some(4));
        assert_eq!(redrag_view.selection.rect, Some(PhysRect::new(100, 100, 200, 150)));
    }

    #[test]
    fn 다른위치_저장_대화상자_중_후속_캡처가_와도_원래_스냅샷을_저장한다() {
        use crate::*;
        use ink_domain::geometry::{Monitor, MonitorLayout};
        use ink_domain::naming::NameContext;
        use ink_domain::shortcuts::Platform;
        use ink_domain::snapshot::CaptureKind;
        use std::sync::Mutex;

        #[derive(Default)]
        struct StateSpy {
            pixel_fill: u8,
            saved: Vec<(String, u32, u32, Vec<u8>)>,
        }
        #[derive(Clone, Default)]
        struct Spy(Arc<Mutex<StateSpy>>);
        impl OverlayHost for Spy {
            fn prepare(&mut self, _layout: &MonitorLayout) {}
            fn show(&mut self, _session: &OverlaySession, _frames: Vec<Frame>) -> Result<Option<Instant>, String> { Ok(None) }
            fn highlight(&mut self, _session: u64, _rect: Option<PhysRect>) {}
            fn hide(&mut self, _session: u64) {}
        }
        impl Notifier for Spy {
            fn state(&self, _s: &InkState) {}
            fn island(&self, _e: &IslandEvent) {}
        }
        impl ScreenSource for Spy {
            fn capture(&mut self, layout: &MonitorLayout) -> Result<Vec<Frame>, String> {
                let fill = self.0.lock().unwrap().pixel_fill;
                Ok(layout
                    .monitors
                    .iter()
                    .map(|m| Frame { monitor_id: m.id, width: m.bounds.w as u32, height: m.bounds.h as u32, bgra: Arc::new(vec![fill; (m.bounds.w * m.bounds.h * 4) as usize]) })
                    .collect())
            }
        }
        impl FileSink for Spy {
            fn save_png(&mut self, _f: &str, stem: &str, _w: u32, _h: u32, _bgra: &[u8]) -> Result<SavedFile, String> {
                Ok(SavedFile { name: format!("{stem}.png"), path: format!("{stem}.png"), fell_back: false, bytes: 0 })
            }
            fn save_png_to_path(&mut self, path: &str, w: u32, h: u32, bgra: &[u8]) -> Result<SavedFile, String> {
                self.0.lock().unwrap().saved.push((path.to_string(), w, h, bgra.to_vec()));
                let name = std::path::Path::new(path).file_name().and_then(|n| n.to_str()).unwrap_or("saved.png").to_string();
                Ok(SavedFile { name, path: path.to_string(), fell_back: false, bytes: 0 })
            }
        }
        struct Stub;
        impl HotkeyRegistry for Stub {
            fn register(&mut self, _s: &str, _a: &str) -> Result<(), HotkeyError> { Ok(()) }
            fn unregister(&mut self, _a: &str) {}
        }
        impl SystemProbe for Stub {
            fn foreground_window(&self) -> Option<u64> { Some(7) }
            fn running_apps(&self) -> Vec<String> { vec![] }
            fn live_bindings(&self) -> Option<Vec<ink_domain::shortcuts::LiveBinding>> { Some(vec![]) }
        }
        impl SettingsStore for Stub {
            fn load(&mut self) -> Loaded { Loaded::default() }
            fn save_section(&mut self, _n: &str, _d: &serde_json::Value) -> Result<(), StoreError> { Ok(()) }
            fn location(&self) -> StoreLocation { StoreLocation::default() }
        }
        impl WindowCatalog for Stub {
            fn windows(&self) -> Vec<RawWindow> { vec![] }
        }
        impl MonitorProbe for Stub {
            fn layout(&self) -> MonitorLayout {
                MonitorLayout::new(vec![Monitor { id: 0, bounds: PhysRect::new(0, 0, 128, 96), work: PhysRect::new(0, 0, 128, 96), scale: 1.0, primary: true }])
            }
            fn cursor(&self) -> PhysPoint { PhysPoint { x: 20, y: 20 } }
        }
        impl ElementSource for Stub {
            fn request(&self, _w: u64, _e: &str) {}
            fn elements_at(&self, _w: u64, _p: PhysPoint) -> Vec<ink_domain::recog::ElementCand> { vec![] }
            fn clear(&self) {}
        }
        impl Clipboard for Stub {
            fn set_image(&mut self, _w: u32, _h: u32, _bgra: &[u8]) -> Result<(), String> { Ok(()) }
            fn set_text(&mut self, _t: &str) -> Result<(), String> { Ok(()) }
        }
        impl Clock for Stub {
            fn local(&self) -> NameContext { NameContext { year: 2026, month: 12, day: 1, hour: 4, minute: 0, second: 0, app: None, n: 0 } }
            fn unix(&self) -> u64 { 0 }
        }

        let spy = Spy(Arc::new(Mutex::new(StateSpy { pixel_fill: 17, saved: vec![] })));
        let ports = Ports {
            hotkeys: Box::new(Stub),
            probe: Box::new(Stub),
            store: Box::new(Stub),
            notifier: Box::new(spy.clone()),
            screen: Box::new(spy.clone()),
            windows: Box::new(Stub),
            monitors: Box::new(Stub),
            overlay: Box::new(spy.clone()),
            elements: Box::new(Stub),
            vision: Box::new(NoVision),
            clipboard: Box::new(Stub),
            files: Box::new(spy.clone()),
            pins: Box::new(NoPins),
            clock: Box::new(Stub),
        };
        let mut svc = InkService::new(ports, Platform::Win, "test");

        // 1) 첫 번째 캡처 (60x40, pixel_fill = 17)
        svc.start_capture(CaptureKind::Region);
        svc.capture_input(CaptureInput::Down { x: 10, y: 12, button: 0 });
        svc.capture_input(CaptureInput::Move { x: 70, y: 52 });
        svc.capture_input(CaptureInput::Up { x: 70, y: 52, button: 0 });
        svc.capture_input(CaptureInput::Command { name: "copy".into() });
        let pending = svc.prepare_save_last_as().expect("first capture snapshot exists");

        // 2) 저장 대화상자 열린 동안 두 번째 캡처 (30x20, pixel_fill = 99)
        spy.0.lock().unwrap().pixel_fill = 99;
        svc.start_capture(CaptureKind::Region);
        svc.capture_input(CaptureInput::Down { x: 0, y: 0, button: 0 });
        svc.capture_input(CaptureInput::Move { x: 30, y: 20 });
        svc.capture_input(CaptureInput::Up { x: 30, y: 20, button: 0 });
        svc.capture_input(CaptureInput::Command { name: "copy".into() });
        assert_eq!(svc.cap.last.as_ref().unwrap().w, 30);

        // 3) 원래 대화상자 완료 시 스냅샷(60x40, 17)이 파일로 저장되고 cap.last(30x20)는 유지된다
        svc.save_snapshot_to_path(pending, "/tmp/qa-save-as-race.png");
        let saved = spy.0.lock().unwrap().saved.clone();
        assert_eq!(saved.len(), 1);
        assert_eq!(saved[0].0, "/tmp/qa-save-as-race.png");
        assert_eq!((saved[0].1, saved[0].2), (60, 40));
        assert!(saved[0].3.chunks_exact(4).all(|px| px[0] == 17 && px[1] == 17 && px[2] == 17 && px[3] == 255));
        assert_eq!(svc.cap.last.as_ref().unwrap().w, 30);
    }

    #[test]
    fn 클립보드_복사_실패는_원인별_오류_코드를_구분해_기록한다() {
        use crate::*;
        use ink_domain::geometry::{Monitor, MonitorLayout};
        use ink_domain::naming::NameContext;
        use ink_domain::shortcuts::Platform;
        use ink_domain::snapshot::CaptureKind;
        use std::sync::{Arc, Mutex};

        #[derive(Clone, Default)]
        struct ErrorSpy(Arc<Mutex<Vec<(String, String)>>>);
        impl TelemetrySink for ErrorSpy {
            fn record(&self, event: TelemetryEvent) {
                if event.name == "app_error" {
                    let area = event.props.get("area").and_then(|v| v.as_str()).unwrap_or("").to_string();
                    let code = event.props.get("code").and_then(|v| v.as_str()).unwrap_or("").to_string();
                    self.0.lock().unwrap().push((area, code));
                }
            }
        }

        struct ErrClip(Arc<Mutex<String>>);
        impl Clipboard for ErrClip {
            fn set_image(&mut self, _w: u32, _h: u32, _bgra: &[u8]) -> Result<(), String> {
                Err(self.0.lock().unwrap().clone())
            }
            fn set_text(&mut self, _t: &str) -> Result<(), String> {
                Err(self.0.lock().unwrap().clone())
            }
        }

        struct Stub;
        impl Notifier for Stub {
            fn state(&self, _s: &InkState) {}
            fn island(&self, _e: &IslandEvent) {}
        }
        impl ScreenSource for Stub {
            fn capture(&mut self, layout: &MonitorLayout) -> Result<Vec<Frame>, String> {
                Ok(layout
                    .monitors
                    .iter()
                    .map(|m| Frame { monitor_id: m.id, width: m.bounds.w as u32, height: m.bounds.h as u32, bgra: Arc::new(vec![200u8; (m.bounds.w * m.bounds.h * 4) as usize]) })
                    .collect())
            }
        }
        impl OverlayHost for Stub {
            fn prepare(&mut self, _layout: &MonitorLayout) {}
            fn show(&mut self, _session: &OverlaySession, _frames: Vec<Frame>) -> Result<Option<Instant>, String> { Ok(None) }
            fn highlight(&mut self, _session: u64, _rect: Option<PhysRect>) {}
            fn hide(&mut self, _session: u64) {}
        }
        impl FileSink for Stub {
            fn save_png(&mut self, _f: &str, stem: &str, _w: u32, _h: u32, _p: &[u8]) -> Result<SavedFile, String> {
                Ok(SavedFile { name: format!("{stem}.png"), path: format!("{stem}.png"), fell_back: false, bytes: 0 })
            }
        }
        impl HotkeyRegistry for Stub {
            fn register(&mut self, _s: &str, _a: &str) -> Result<(), HotkeyError> { Ok(()) }
            fn unregister(&mut self, _a: &str) {}
        }
        impl SystemProbe for Stub {
            fn foreground_window(&self) -> Option<u64> { Some(1) }
            fn running_apps(&self) -> Vec<String> { vec![] }
            fn live_bindings(&self) -> Option<Vec<ink_domain::shortcuts::LiveBinding>> { Some(vec![]) }
        }
        impl SettingsStore for Stub {
            fn load(&mut self) -> Loaded { Loaded::default() }
            fn save_section(&mut self, _n: &str, _d: &serde_json::Value) -> Result<(), StoreError> { Ok(()) }
            fn location(&self) -> StoreLocation { StoreLocation::default() }
        }
        impl WindowCatalog for Stub {
            fn windows(&self) -> Vec<RawWindow> { vec![] }
        }
        impl MonitorProbe for Stub {
            fn layout(&self) -> MonitorLayout {
                MonitorLayout::new(vec![Monitor { id: 0, bounds: PhysRect::new(0, 0, 100, 100), work: PhysRect::new(0, 0, 100, 100), scale: 1.0, primary: true }])
            }
            fn cursor(&self) -> PhysPoint { PhysPoint { x: 10, y: 10 } }
        }
        impl ElementSource for Stub {
            fn request(&self, _w: u64, _e: &str) {}
            fn elements_at(&self, _w: u64, _p: PhysPoint) -> Vec<ink_domain::recog::ElementCand> { vec![] }
            fn clear(&self) {}
        }
        impl Clock for Stub {
            fn local(&self) -> NameContext { NameContext { year: 2026, month: 12, day: 9, hour: 5, minute: 0, second: 0, app: None, n: 0 } }
            fn unix(&self) -> u64 { 0 }
        }

        let err_msg = Arc::new(Mutex::new("clipboard busy".to_string()));
        let spy = ErrorSpy::default();
        let ports = Ports {
            hotkeys: Box::new(Stub),
            probe: Box::new(Stub),
            store: Box::new(Stub),
            notifier: Box::new(Stub),
            screen: Box::new(Stub),
            windows: Box::new(Stub),
            monitors: Box::new(Stub),
            overlay: Box::new(Stub),
            elements: Box::new(Stub),
            vision: Box::new(NoVision),
            clipboard: Box::new(ErrClip(err_msg.clone())),
            files: Box::new(Stub),
            pins: Box::new(NoPins),
            clock: Box::new(Stub),
        };
        let mut svc = InkService::new(ports, Platform::Win, "test");
        svc.set_telemetry(Arc::new(spy.clone()));

        // 1) 캡처 복사: busy
        svc.start_capture(CaptureKind::Region);
        svc.capture_input(CaptureInput::Down { x: 0, y: 0, button: 0 });
        svc.capture_input(CaptureInput::Move { x: 40, y: 40 });
        svc.capture_input(CaptureInput::Up { x: 40, y: 40, button: 0 });
        svc.capture_input(CaptureInput::Command { name: "copy".into() });

        // 2) 프리뷰 재복사: OS 쓰기 거부
        *err_msg.lock().unwrap() = "SetClipboardData failed".into();
        svc.copy_last();

        // 3) 프리뷰 재복사: 워커 대기열 포화/중단
        svc.set_clipboard_writer(Err);
        svc.copy_last();

        // 4) 판서 내보내기 복사: busy
        let ticket = DrawExportTicket {
            session: 1,
            seq: 1,
            meta: DrawExportMeta { action: ExportAction::Copy, w: 40, h: 40, session: Some(1), bgra: false, ticket: None },
            save_target: None,
            monitor_id: 0,
            scale: 1.0,
        };
        let _ = svc.complete_draw_export_copy(&ticket, (1, 1, vec![0; 4]), Err("clipboard busy".into()));

        assert_eq!(
            *spy.0.lock().unwrap(),
            vec![
                ("capture".to_string(), "copy_busy".to_string()),
                ("capture".to_string(), "copy_os_failed".to_string()),
                ("capture".to_string(), "copy_worker".to_string()),
                ("draw".to_string(), "copy_busy".to_string()),
            ]
        );
    }

    #[test]
    fn 네이티브_첫_이동_능력값은_런타임_분기_양쪽_모두에서_정확히_동작한다() {
        use crate::*;
        use ink_domain::geometry::{Monitor, MonitorLayout};
        use ink_domain::naming::NameContext;
        use ink_domain::shortcuts::Platform;
        use ink_domain::snapshot::CaptureKind;
        use std::sync::atomic::{AtomicI32, Ordering};

        struct MovingMonitors {
            cx: Arc<AtomicI32>,
        }
        impl MonitorProbe for MovingMonitors {
            fn layout(&self) -> MonitorLayout {
                MonitorLayout::new(vec![Monitor {
                    id: 0,
                    bounds: PhysRect::new(0, 0, 200, 120),
                    work: PhysRect::new(0, 0, 200, 120),
                    scale: 1.0,
                    primary: true,
                }])
            }
            fn cursor(&self) -> PhysPoint {
                let x = self.cx.fetch_add(40, Ordering::SeqCst);
                PhysPoint { x, y: 30 }
            }
        }
        struct Stub;
        impl HotkeyRegistry for Stub {
            fn register(&mut self, _s: &str, _a: &str) -> Result<(), HotkeyError> { Ok(()) }
            fn unregister(&mut self, _a: &str) {}
        }
        impl SystemProbe for Stub {
            fn running_apps(&self) -> Vec<String> { vec![] }
            fn live_bindings(&self) -> Option<Vec<ink_domain::shortcuts::LiveBinding>> { Some(vec![]) }
        }
        impl SettingsStore for Stub {
            fn load(&mut self) -> Loaded { Loaded::default() }
            fn save_section(&mut self, _n: &str, _d: &serde_json::Value) -> Result<(), StoreError> { Ok(()) }
            fn location(&self) -> StoreLocation { StoreLocation::default() }
        }
        impl Notifier for Stub {
            fn state(&self, _s: &InkState) {}
            fn island(&self, _e: &IslandEvent) {}
        }
        impl ScreenSource for Stub {
            fn capture(&mut self, layout: &MonitorLayout) -> Result<Vec<Frame>, String> {
                Ok(layout
                    .monitors
                    .iter()
                    .map(|m| Frame {
                        monitor_id: m.id,
                        width: m.bounds.w as u32,
                        height: m.bounds.h as u32,
                        bgra: Arc::new(vec![120u8; (m.bounds.w * m.bounds.h * 4) as usize]),
                    })
                    .collect())
            }
        }
        impl WindowCatalog for Stub {
            fn windows(&self) -> Vec<RawWindow> {
                vec![RawWindow {
                    handle: 10,
                    rect: PhysRect::new(40, 10, 80, 60),
                    visible: true,
                    ..Default::default()
                }]
            }
        }
        impl OverlayHost for Stub {
            fn prepare(&mut self, _layout: &MonitorLayout) {}
            fn show(&mut self, _session: &OverlaySession, _frames: Vec<Frame>) -> Result<Option<Instant>, String> { Ok(None) }
            fn highlight(&mut self, _session: u64, _rect: Option<PhysRect>) {}
            fn hide(&mut self, _session: u64) {}
        }
        impl ElementSource for Stub {
            fn request(&self, _w: u64, _e: &str) {}
            fn elements_at(&self, _w: u64, _p: PhysPoint) -> Vec<ink_domain::recog::ElementCand> { vec![] }
            fn clear(&self) {}
        }
        impl Clipboard for Stub {
            fn set_image(&mut self, _w: u32, _h: u32, _bgra: &[u8]) -> Result<(), String> { Ok(()) }
            fn set_text(&mut self, _t: &str) -> Result<(), String> { Ok(()) }
        }
        impl FileSink for Stub {
            fn save_png(&mut self, _f: &str, stem: &str, _w: u32, _h: u32, _p: &[u8]) -> Result<SavedFile, String> {
                Ok(SavedFile { name: format!("{stem}.png"), path: format!("{stem}.png"), fell_back: false, bytes: 0 })
            }
        }
        impl Clock for Stub {
            fn local(&self) -> NameContext { NameContext { year: 2026, month: 12, day: 15, hour: 3, minute: 0, second: 0, app: None, n: 0 } }
            fn unix(&self) -> u64 { 0 }
        }

        let make = |platform: Platform, override_flag: Option<bool>| {
            let cx = Arc::new(AtomicI32::new(10));
            let ports = Ports {
                hotkeys: Box::new(Stub),
                probe: Box::new(Stub),
                store: Box::new(Stub),
                notifier: Box::new(Stub),
                screen: Box::new(Stub),
                windows: Box::new(Stub),
                monitors: Box::new(MovingMonitors { cx }),
                overlay: Box::new(Stub),
                elements: Box::new(Stub),
                vision: Box::new(NoVision),
                clipboard: Box::new(Stub),
                files: Box::new(Stub),
                pins: Box::new(NoPins),
                clock: Box::new(Stub),
            };
            let mut svc = InkService::new(ports, platform, "test");
            if let Some(flag) = override_flag {
                svc.set_native_first_move(flag);
            }
            svc
        };

        // 1) native_first_move = true: 창을 여는 동안 이동한 네이티브 커서를 즉시 반영해 첫 후보 계측을 채운다.
        let mut win_like = make(Platform::Mac, Some(true));
        win_like.start_capture(CaptureKind::Region);
        assert!(win_like.cap.metrics.is_some());
        assert!(win_like.cap.probe.first_move.is_some());

        // 2) native_first_move = false: 웹뷰 첫 입력이 올 때까지 진입 시점 원점을 유지한다.
        let mut mac_like = make(Platform::Win, Some(false));
        mac_like.start_capture(CaptureKind::Region);
        assert!(mac_like.cap.metrics.is_none());
        assert!(mac_like.cap.probe.first_move.is_none());
    }
}
