//! 판서·칠판(Alt+1 · Alt+3 · Alt+Shift+1, A §2.5·§3.7): 진입·보관·복원·내보내기·섬·계측.
//!
//! 경계(A §3.7): 포인터·획 보정·렌더·실행 취소는 모두 웹뷰(`inkEngine.js` + `DrawCanvas`)가 맡는다.
//! Rust는 ① 진입 순간 커서 모니터 한 장 캡처·그 모니터 오버레이 띄우기 ② `keptInk` 메모리 보관·복원 판정
//! ③ 합성 결과의 클립보드 복사·파일 저장 ④ 판서 섬·전역 단축키·시스템 사건(잠금·모니터 변경) 종료만 한다.
//!
//! 판서 문서는 웹뷰에만 있다. 그래서 Rust가 먼저 끝낸 경우(같은 키·다른 모드 키·잠금·화면 구성 변경)에는
//! 끝난 세션을 하나 기억해 두고, 웹뷰가 뒤이어 보내는 `drawFinish`(늦은 끝) 한 번을 받아 보관한다.

use crate::capture::CAPTURE_FRAME_TTL;
use crate::ports::{Frame, SavedFile, SystemEvent, NO_SCREEN_PERMISSION};
use crate::service::{HotkeyOutcome, InkService};
use crate::state::{DrawSession, DrawViewTransform, IslandEvent, IslandKind, KeptCompat, OverlayMonitor};
use ink_domain::geometry::MonitorLayout;
use ink_domain::i18n::{tr, trf, Lang};
use ink_domain::image;
use ink_domain::mode::{self, DrawKind, Mode, ModeCommand};
use ink_domain::settings::Settings;
use ink_domain::shortcuts::{spoken_for, Platform};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::time::Instant;

/// 내보내기(`draw_export`) 원본 바이트 IPC의 머리글 이름(소문자). 본문 = 헤더 없는 RGBA(또는 BGRA) 바이트.
pub const EXPORT_ACTION: &str = "x-ink-action";
pub const EXPORT_W: &str = "x-ink-w";
pub const EXPORT_H: &str = "x-ink-h";
/// 선택 — 있으면 지금 세션과 같을 때만 받는다
pub const EXPORT_SESSION: &str = "x-ink-session";
/// 선택 — `rgba`(기본, 캔버스 getImageData) | `bgra`
pub const EXPORT_FORMAT: &str = "x-ink-format";
/// 선택 — 입력 순간 `draw_export_reserve`로 발급한 예약 순번
pub const EXPORT_TICKET: &str = "x-ink-ticket";
/// 한 변 상한(16K) — 잘못된 머리글로 큰 버퍼를 잡지 않게
const EXPORT_MAX_SIDE: u32 = 16_384;
/// 섬 안내 한 줄 길이 상한(글자)
const NOTICE_MAX_CHARS: usize = 60;
/// 결과 섬이 떠 있다고 보는 시간 — UI 결과 섬 1.2초(동작 줄이기면 2초, `islandQueue`) 중 긴 쪽.
/// 이 안의 판서 키는 [판서로]와 같다. 지나면 보통 판서(커서 모니터 1×).
pub const RESULT_ISLAND_TO_DRAW: std::time::Duration = std::time::Duration::from_millis(2000);
/// 섬 단추가 판서 엔진에 보낼 수 있는 명령(`run` 동작 `draw.<명령>`)
pub const DRAW_COMMANDS: [&str; 2] = ["acceptSuggestion", "undo"];

const INK_COLORS: [&str; 16] = ["R", "Y", "B", "G", "W", "K", "O", "L", "NV", "PU", "PK", "TL", "BR", "GR", "LY", "SB"];
const TOOLS: [&str; 6] = ["pen", "marker", "text", "select", "eraser", "pan"];

fn normalize_board_bg(raw: &str) -> Option<&'static str> {
    match raw.trim() {
        "frame" => Some("frame"),
        "white" | "white-dot" => Some("white-dot"),
        "white-frame" => Some("white-frame"),
        "paper-dot" => Some("paper-dot"),
        "paper-grid" => Some("paper-grid"),
        "paper-ruled" => Some("paper-ruled"),
        "green-chalk" => Some("green-chalk"),
        "green-wood" => Some("green-wood"),
        "black" | "black-slate" => Some("black-slate"),
        "black-dot" => Some("black-dot"),
        "blue-dot" => Some("blue-dot"),
        _ => None,
    }
}

fn is_light_board_bg(bg: &str) -> bool {
    matches!(bg, "white-dot" | "white-frame" | "paper-dot" | "paper-grid" | "paper-ruled")
}

fn board_short_i18n_key(bg: &str) -> &'static str {
    match normalize_board_bg(bg).unwrap_or("white-dot") {
        "white-frame" => "board.short.whiteFrame",
        "paper-dot" => "board.short.paperDot",
        "paper-grid" => "board.short.paperGrid",
        "paper-ruled" => "board.short.paperRuled",
        "green-chalk" => "board.short.greenChalk",
        "green-wood" => "board.short.greenWood",
        "black-slate" => "board.short.blackSlate",
        "black-dot" => "board.short.blackDot",
        "blue-dot" => "board.short.blueDot",
        _ => "board.short.whiteDot",
    }
}

fn valid_hex_color(raw: &str) -> Option<String> {
    let s = raw.trim();
    if s.len() == 7 && s.starts_with('#') && s[1..].bytes().all(|b| b.is_ascii_hexdigit()) {
        Some(s.to_ascii_uppercase())
    } else {
        None
    }
}

fn fallback_board_pen_hex(code: &str, bg: &str) -> &'static str {
    if is_light_board_bg(bg) {
        match code {
            "R" => "#E5484D",
            "Y" => "#B45309",
            "G" => "#15803D",
            "O" => "#C2410C",
            "B" => "#2563EB",
            "L" => "#4D7C0F",
            "W" | "K" => "#1A1A1A",
            "NV" => "#1E3A8A",
            "PU" => "#8B5CF6",
            "PK" => "#EC4899",
            "TL" => "#0E7490",
            "BR" => "#92400E",
            "GR" => "#6B7280",
            "LY" => "#B45309",
            "SB" => "#0369A1",
            _ => "#1A1A1A",
        }
    } else {
        match code {
            "R" => "#FCA5A5",
            "Y" => "#FDE047",
            "G" => "#6EE7B7",
            "O" => "#FB923C",
            "B" => "#93C5FD",
            "L" => "#86EFAC",
            "W" | "K" => "#FFFFFF",
            "NV" => "#93C5FD",
            "PU" => "#C4B5FD",
            "PK" => "#EC4899",
            "TL" => "#06B6D4",
            "BR" => "#FDBA74",
            "GR" => "#D1D5DB",
            "LY" => "#FEF08A",
            "SB" => "#7DD3FC",
            _ => "#FFFFFF",
        }
    }
}

fn ms(d: std::time::Duration) -> f64 {
    d.as_secs_f64() * 1000.0
}

// ───────────────────────── UI와 주고받는 모양 ─────────────────────────

/// 보관 판서(05 §7) — 메모리에 한 장, 디스크에 쓰지 않는다. 모니터·지문·크기·배율은 세션에서 Rust가 채운다.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct KeptInk {
    pub monitor_id: u32,
    pub layout_fingerprint: String,
    pub phys_w: u32,
    pub phys_h: u32,
    pub scale: f64,
    /// 칠판(Alt+3)에서 보관함 — 직전 판서 열기(Alt+Shift+1)는 칠판으로 다시 연다
    #[serde(default)]
    pub board: bool,
    /// InkDocument JSON v1(A §2.2). Rust는 항목 수만 센다.
    pub document: Value,
}

/// `drawFinish` 종료 목적.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum DrawFinishAction {
    #[default]
    Exit,
    ReturnToZoom,
}

/// `drawFinish` 내용(A §2.5).
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DrawFinish {
    pub session: u64,
    #[serde(default)]
    pub action: DrawFinishAction,
    /// 보관할지(설정 `draw.keep`이 꺼져 있으면 무시)
    #[serde(default)]
    pub keep: bool,
    #[serde(default)]
    pub kept: Option<KeptPayload>,
    /// `ReturnToZoom` 시 현재 `DrawCanvas` 뷰 변환(판서 중 휠 확대·팬 승계용)
    #[serde(default)]
    pub view: Option<DrawViewTransform>,
}

/// UI가 넘기는 보관 내용 — `{document}`만 쓴다(KeptInk 모양 전체를 보내도 나머지는 세션 값으로 바뀐다).
#[derive(Clone, Debug, Default, Deserialize)]
pub struct KeptPayload {
    #[serde(default)]
    pub document: Value,
}

/// `drawRestore` 결과. `kept`는 Same·Rescaled일 때만, `resume`은 F1 복귀 재개 시.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DrawRestoreResult {
    pub status: KeptCompat,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub kept: Option<KeptInk>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub resume: Option<Value>,
}

/// 판서/칠판 중 `F1`/`F2` 합성 캡처 종류.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum DrawCaptureKind {
    Region,
    QuickScreen,
}

/// 서비스 → 판서 오버레이(`screen-ink://draw-capture-request`):
/// 현재 보이는 확대·판서 화면(미니맵·툴바·섬 제외)을 모니터 물리 해상도로 합성해 보내 달라고 요청한다.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DrawCaptureRequest {
    pub seq: u64,
    pub session: u64,
    pub monitor_id: u32,
    pub kind: DrawCaptureKind,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DrawCaptureReplyHeader {
    pub seq: u64,
    pub session: u64,
    pub ok: bool,
    #[serde(default)]
    pub w: u32,
    #[serde(default)]
    pub h: u32,
    #[serde(default)]
    pub zoomed: bool,
    #[serde(default)]
    pub board: bool,
    #[serde(default)]
    pub format: Option<String>,
    #[serde(default)]
    pub resume: Option<Value>,
}

/// 판서 캡처 응답 머리 JSON 상한(8 MiB — 큰 획·실행 취소 스택 수용).
pub const MAX_DRAW_CAPTURE_META: usize = 8 << 20;

/// 판서/칠판 중 `F1`/`F2` 합성 결과 원본 바이트를 푼 것.
#[derive(Clone, Debug, PartialEq)]
pub struct DrawCaptureReply {
    pub header: DrawCaptureReplyHeader,
    /// BGRA(`header.w × header.h × 4`) — 입력이 RGBA면 디코드 시 제자리 스왑한다.
    pub bgra: Vec<u8>,
}

impl DrawCaptureReply {
    /// `[머리 길이 u32 LE][머리 JSON(UTF-8)][RGBA|BGRA]`(`packages/ink-client` `encodeDrawCaptureReply`와 1:1).
    pub fn decode(body: &[u8]) -> Result<Self, String> {
        let len: [u8; 4] = body.get(..4).and_then(|b| b.try_into().ok()).ok_or("draw capture body too short")?;
        let n = u32::from_le_bytes(len) as usize;
        if n > MAX_DRAW_CAPTURE_META {
            return Err("draw capture meta too large".into());
        }
        let head = body.get(4..4 + n).ok_or("draw capture meta cut short")?;
        let header: DrawCaptureReplyHeader = serde_json::from_slice(head).map_err(|e| format!("draw capture meta: {e}"))?;
        let mut px = body[4 + n..].to_vec();
        if header.ok {
            let expected = (header.w as usize)
                .checked_mul(header.h as usize)
                .and_then(|p| p.checked_mul(4))
                .ok_or_else(|| "draw capture dimensions overflow".to_string())?;
            if expected == 0 || px.len() != expected {
                return Err("draw capture size mismatch".into());
            }
            if !header.format.as_deref().is_some_and(|f| f.eq_ignore_ascii_case("bgra")) {
                rgba_to_bgra(&mut px);
            }
        }
        Ok(Self { header, bgra: px })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExportAction {
    Copy,
    Save,
    SaveAs,
}

/// 내보내기 머리글을 읽은 것.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DrawExportMeta {
    pub action: ExportAction,
    pub w: u32,
    pub h: u32,
    pub session: Option<u64>,
    /// 본문이 이미 BGRA(기본은 RGBA → Rust가 바꾼다)
    pub bgra: bool,
    /// 입력 순간 미리 발급받은 예약 티켓(`x-ink-ticket`)
    pub ticket: Option<u64>,
}

impl DrawExportMeta {
    /// 머리글 하나 읽기(`get(이름)` — 대소문자는 어댑터가 맞춘다) → 메타. 바이트 수는 [`Self::byte_len`]과 견준다.
    pub fn parse(get: impl Fn(&str) -> Option<String>) -> Result<Self, String> {
        let action = match get(EXPORT_ACTION).as_deref().map(str::trim) {
            Some("copy") => ExportAction::Copy,
            Some("save") => ExportAction::Save,
            Some("saveAs") | Some("save-as") => ExportAction::SaveAs,
            other => return Err(format!("unknown export action: {}", other.unwrap_or("-"))),
        };
        let side = |name: &str| -> Result<u32, String> {
            let v: u32 = get(name).and_then(|s| s.trim().parse().ok()).ok_or_else(|| format!("missing {name}"))?;
            if v == 0 || v > EXPORT_MAX_SIDE {
                return Err(format!("bad {name}: {v}"));
            }
            Ok(v)
        };
        let (w, h) = (side(EXPORT_W)?, side(EXPORT_H)?);
        let session = match get(EXPORT_SESSION) {
            Some(s) => Some(s.trim().parse::<u64>().map_err(|_| format!("bad {EXPORT_SESSION}"))?),
            None => None,
        };
        let bgra = match get(EXPORT_FORMAT).as_deref().map(str::trim) {
            None | Some("rgba") => false,
            Some("bgra") => true,
            Some(other) => return Err(format!("unknown pixel format: {other}")),
        };
        let ticket = match get(EXPORT_TICKET) {
            Some(s) => Some(s.trim().parse::<u64>().map_err(|_| format!("bad {EXPORT_TICKET}"))?),
            None => None,
        };
        Ok(DrawExportMeta { action, w, h, session, bgra, ticket })
    }

    pub fn byte_len(&self) -> usize {
        self.w as usize * self.h as usize * 4
    }
}

/// 입력 시점 내보내기 예약 결과(`drawExportReserve`).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DrawExportReservation {
    pub ok: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ticket: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

/// `drawExport` 결과(`{ok, name?}`). `error`는 진단용(화면 문구는 섬이 보인다).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DrawExported {
    pub ok: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

impl DrawExported {
    pub fn fail(e: &str) -> Self {
        DrawExported { ok: false, name: None, error: Some(e.into()) }
    }
}

/// 판서 저장 대상(메인 스레드에서 이름·순번·출력 옵션을 예약해 작업 스레드에 넘긴다).
#[derive(Clone, Debug, PartialEq)]
pub struct DrawSaveTarget {
    pub folder: String,
    pub stem: String,
    pub opts: ink_domain::output::SaveImageOpts,
    pub date_dir: Option<String>,
    /// 잠금 밖(저장 작업자)에서 같은 이름 파일을 건너뛰어 `stem`을 정하기 위한 일련번호 사양.
    pub seq: Option<crate::capture::SaveSeqSpec>,
}

impl DrawSaveTarget {
    /// `seq`가 있으면 `exists(파일 이름)`가 거짓인 첫 번호로 `stem`을 다시 정하고 고른 번호를 `seq.start_n`에 남긴다.
    pub fn resolve_seq(&mut self, exists: impl Fn(&str) -> bool) {
        if let Some(spec) = self.seq.as_mut() {
            let (stem, n) = spec.resolve(exists);
            spec.start_n = n;
            self.stem = stem;
        }
    }
}

/// 판서 "다른 이름으로 저장…" 대화상자 요청 — 기본 파일명·시작 폴더 후보·저장 옵션.
#[derive(Clone, Debug, PartialEq)]
pub struct DrawSaveAsRequest {
    pub file_name: String,
    pub candidates: Vec<String>,
    pub opts: ink_domain::output::SaveImageOpts,
}

/// 판서 내보내기 예약표 — 1차 검증과 순번(`seq`)·저장 대상만 담는다.
#[derive(Clone, Debug, PartialEq)]
pub struct DrawExportTicket {
    pub session: u64,
    pub seq: u64,
    pub meta: DrawExportMeta,
    pub save_target: Option<DrawSaveTarget>,
    pub monitor_id: u32,
    pub scale: f64,
}

/// 작업 스레드에서 순수 변환(RGBA→BGRA·썸네일)을 끝낸 판서 내보내기 데이터.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PreparedDrawExport {
    pub meta: DrawExportMeta,
    pub bgra: Vec<u8>,
    pub thumb_w: u32,
    pub thumb_h: u32,
    pub thumb_bgra: Vec<u8>,
}

/// 무거운 순수 픽셀 변환(RGBA→BGRA, 160×96 썸네일)을 작업 스레드에서 수행한다.
pub fn prepare_draw_export(meta: DrawExportMeta, mut px: Vec<u8>) -> Result<PreparedDrawExport, &'static str> {
    if px.len() != meta.byte_len() {
        log::warn!("draw export size mismatch: {} bytes for {}x{}", px.len(), meta.w, meta.h);
        return Err("size mismatch");
    }
    if !meta.bgra {
        rgba_to_bgra(&mut px);
    }
    let (thumb_w, thumb_h, thumb_bgra) = image::thumbnail(meta.w, meta.h, &px, 160, 96);
    Ok(PreparedDrawExport { meta, bgra: px, thumb_w, thumb_h, thumb_bgra })
}

/// `drawIsland` 조각 — 보낸 것만 바꾼다(나머지는 지난 값).
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct DrawIslandPatch {
    /// 있으면 지금 세션과 같을 때만
    pub session: Option<u64>,
    /// R·Y·G·O·B·L·W·K
    pub color: Option<String>,
    /// 보드 대비 보정 후 실제 표시 색 (`#RRGGBB`)
    pub pen_hex: Option<String>,
    /// pen · marker · text · select · eraser · pan
    pub tool: Option<String>,
    /// 화면 기준 굵기 1~30
    pub width_px: Option<f64>,
    /// 확대 배율 1~8
    pub zoom: Option<f64>,
    pub page_index: Option<u32>,
    pub page_count: Option<u32>,
    /// frame · white · black — 판서 중 W·K로 바탕을 바꿨을 때
    pub background: Option<String>,
    /// 4초 무동작 물러남 — 섬 창에 그대로 넘긴다
    pub idle_dim: Option<bool>,
    /// 커서가 섬 가까이 — 섬이 비켜 감
    pub avoid: Option<bool>,
    /// 보정·안내 한 줄("수평으로 맞췄어요" 등) — 모드 섬 위에 잠깐
    pub notice: Option<String>,
    /// 안내에 붙일 단추: `undo` = [되돌리기](모두 지우기 뒤)
    pub notice_action: Option<String>,
    /// 0.5초 멈춤 도형 제안("원으로 바꿀까요? · Enter") — 조각마다 보낸다(없으면 걷힘). 섬 [바꾸기] = 엔진 acceptSuggestion
    pub suggestion: Option<String>,
}

/// 포인터 입력 이벤트 종류 — 스파이크 진단 로그용(개인정보 0).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PenEventKind {
    Down,
    Move,
}

/// `drawPenMetrics` — 소프트웨어 펜 지연(M5) 요약.
#[derive(Clone, Copy, Debug, Default, PartialEq, Deserialize)]
pub struct PenSample {
    pub n: u32,
    pub p50: f64,
    pub p95: f64,
    pub max: f64,
    #[serde(default)]
    pub over50: u32,
    #[serde(default, rename = "maxIndex")]
    pub max_index: Option<u32>,
    #[serde(default, rename = "maxKind")]
    pub max_kind: Option<PenEventKind>,
}

impl PenSample {
    /// 계측 한 줄(05 §9). 값이 이상하면 `None`.
    pub fn log_line(&self) -> Option<String> {
        let ok = |v: f64| v.is_finite() && (0.0..60_000.0).contains(&v);
        if self.n == 0 || !ok(self.p50) || !ok(self.p95) || !ok(self.max) {
            return None;
        }
        let base = format!("pen latency n={} p50={:.1} p95={:.1} max={:.1} ms", self.n, self.p50, self.p95, self.max);
        if self.over50 == 0 {
            return Some(base);
        }
        let mut extra = format!(" (over50={}", self.over50);
        if let Some(idx) = self.max_index.filter(|&i| i > 0) {
            extra.push_str(&format!(" max#={idx}"));
        }
        if let Some(kind) = self.max_kind {
            let label = match kind {
                PenEventKind::Down => "down",
                PenEventKind::Move => "move",
            };
            extra.push_str(&format!(" kind={label}"));
        }
        extra.push(')');
        Some(format!("{base}{extra}"))
    }
}

// ───────────────────────── 순수 판정 ─────────────────────────

/// 보관 판서를 이 모니터에 불러올 수 있는지(02 §3.6).
/// 같은 모니터 id·같은 물리 크기·같은 배율 = Same(다른 모니터 구성은 상관없음 — 문서는 그 모니터 왼쪽 위 기준).
/// 같은 id인데 배율·해상도가 바뀌었어도 가로세로 비율이 같으면 한 비율로 옮길 수 있어 Rescaled. 그 밖은 DifferentMonitor.
pub fn kept_compat(kept: Option<&KeptInk>, monitor: &OverlayMonitor) -> KeptCompat {
    let Some(k) = kept else { return KeptCompat::None };
    if k.monitor_id != monitor.id || k.phys_w == 0 || k.phys_h == 0 || monitor.bounds.w <= 0 || monitor.bounds.h <= 0 {
        return KeptCompat::DifferentMonitor;
    }
    let (w, h) = (monitor.bounds.w as u32, monitor.bounds.h as u32);
    if k.phys_w == w && k.phys_h == h && (k.scale - monitor.scale).abs() < 0.005 {
        return KeptCompat::Same;
    }
    let kept_aspect = k.phys_w as f64 / k.phys_h as f64;
    let aspect = w as f64 / h as f64;
    if (kept_aspect - aspect).abs() / aspect < 0.01 {
        KeptCompat::Rescaled
    } else {
        KeptCompat::DifferentMonitor
    }
}

/// InkDocument의 항목 수(쪽마다 `items`). 쪽이 없으면 맨 위 `items`(05 §6 모양).
pub fn ink_items(doc: &Value) -> usize {
    let items = |v: &Value| v.get("items").and_then(Value::as_array).map_or(0, Vec::len);
    match doc.get("pages").and_then(Value::as_array) {
        Some(pages) => pages.iter().map(items).sum(),
        None => items(doc),
    }
}

/// RGBA(캔버스 `getImageData`) → BGRA(클립보드·PNG 포트) 제자리 바꾸기.
pub fn rgba_to_bgra(px: &mut [u8]) {
    for p in px.chunks_exact_mut(4) {
        let v = u32::from_le_bytes([p[0], p[1], p[2], p[3]]);
        let swapped = (v & 0xFF00_FF00) | ((v & 0x00FF_0000) >> 16) | ((v & 0x0000_00FF) << 16);
        p.copy_from_slice(&swapped.to_le_bytes());
    }
}

fn tool_label(tool: &str, lang: Lang) -> String {
    let key = match tool {
        "marker" => "island.draw.tool.marker",
        "text" => "island.draw.tool.text",
        "select" => "island.draw.tool.select",
        "eraser" => "island.draw.tool.eraser",
        "pan" => "island.draw.tool.pan",
        _ => "island.draw.tool.pen",
    };
    tr(lang, key)
}

/// 확대 배율 글자: 1.25·1.75는 두 자리, 나머지는 한 자리(`×2.0`, 실시간 확대 섬과 같은 모양).
fn zoom_label(z: f64) -> String {
    let r = (z * 100.0).round() / 100.0;
    if ((r * 10.0).round() - r * 10.0).abs() < 1e-9 {
        format!("×{r:.1}")
    } else {
        format!("×{r:.2}")
    }
}

/// `mode enter draw [N ms] (capture a, show b, ui paint c)` — 진입 계측(M4) 한 줄. 칠판은 `mode enter board`.
pub fn entry_line(board: bool, total_ms: f64, capture_ms: f64, show_ms: f64, paint_ms: Option<f64>) -> String {
    entry_line_from(DrawSource::Key, 1.0, board, total_ms, capture_ms, show_ms, paint_ms)
}

/// 판서 진입이 어디서 왔나 — 계측 줄 `from …`(05 §9 숫자만).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum DrawSource {
    /// 판서 키·트레이(커서 모니터를 새로 찍는다) — 줄 모양은 예전 그대로
    Key,
    /// 실시간 확대 중 Alt+1. 숨김 시간에는 새로 찍을 때만 화면 갱신 대기가 포함된다.
    Zoom { hide_ms: f64, reused: bool },
    /// 결과 섬 [판서로](3e-handoff) — `reused` = 방금 고른 범위의 정지 프레임을 다시 씀(새로 찍지 않음)
    Capture { reused: bool },
    /// 트레이에서 고른 캡처. 현재 화면을 새로 찍지 않는다.
    Recent { id: u64 },
}

/// 진입 계측 한 줄(출처 포함): `mode enter draw [61 ms] (from zoom, scale 2.5, hide 18, capture 35, show 3, ui paint 5)`,
/// `mode enter draw [12 ms] (from capture, scale 4.22, frame reused, capture 0, show 3, ui paint 6)`. 키 = [`entry_line`]과 같음.
pub fn entry_line_from(source: DrawSource, scale: f64, board: bool, total_ms: f64, capture_ms: f64, show_ms: f64, paint_ms: Option<f64>) -> String {
    let what = if board { "board" } else { "draw" };
    let paint = paint_ms.filter(|v| v.is_finite() && *v >= 0.0).map_or(String::new(), |p| format!(", ui paint {p:.0}"));
    let s = (scale * 100.0).round() / 100.0;
    let from = match source {
        DrawSource::Key => String::new(),
        DrawSource::Recent { .. } => format!("from recent, scale {s}, "),
        DrawSource::Zoom { hide_ms, reused: true } => format!("from zoom, scale {s}, frame reused, hide {hide_ms:.0}, "),
        DrawSource::Zoom { hide_ms, reused: false } => format!("from zoom, scale {s}, hide {hide_ms:.0}, "),
        DrawSource::Capture { reused: true } => format!("from capture, scale {s}, frame reused, "),
        DrawSource::Capture { reused: false } => format!("from capture, scale {s}, "),
    };
    format!("mode enter {what} [{total_ms:.0} ms] ({from}capture {capture_ms:.0}, show {show_ms:.0}{paint})")
}

    /// 판서 섬 한 줄의 지금 값(색·도구·굵기·배율·쪽·바탕·도형 제안).
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Look {
    color: String,
    pen_hex: Option<String>,
    tool: String,
    width: f64,
    zoom: f64,
    page: u32,
    pages: u32,
    background: String,
    suggestion: Option<String>,
    idle_dim: Option<bool>,
    avoid: Option<bool>,
}

impl Default for Look {
    fn default() -> Self {
        Look { color: "R".into(), pen_hex: None, tool: "pen".into(), width: 4.0, zoom: 1.0, page: 0, pages: 1, background: "frame".into(), suggestion: None, idle_dim: None, avoid: None }
    }
}

impl Look {
    fn from_settings(s: &Settings, board: bool) -> Self {
        let mut look = Look::default();
        let color = s.str("draw.color");
        if INK_COLORS.contains(&color) {
            look.color = color.into();
        }
        if let Some(w) = s.get("draw.width").and_then(Value::as_f64) {
            look.width = w.clamp(1.0, 30.0);
        }
        if board {
            let bg = normalize_board_bg(s.str("board.defaultTemplate")).filter(|b| *b != "frame").unwrap_or("white-dot");
            look.background = bg.into();
            if s.bool("board.autoInkColor") {
                look.color = if is_light_board_bg(bg) { "K" } else { "W" }.into();
            }
            look.pen_hex = Some(fallback_board_pen_hex(&look.color, bg).into());
        }
        look
    }

    fn merge(&mut self, p: &DrawIslandPatch) {
        let mut color_or_bg_changed = false;
        if let Some(c) = p.color.as_deref().filter(|c| INK_COLORS.contains(c)) {
            self.color = c.into();
            color_or_bg_changed = true;
        }
        if let Some(t) = p.tool.as_deref().filter(|t| TOOLS.contains(t)) {
            self.tool = t.into();
        }
        if let Some(w) = p.width_px.filter(|w| w.is_finite()) {
            self.width = w.clamp(1.0, 30.0);
        }
        if let Some(z) = p.zoom.filter(|z| z.is_finite()) {
            self.zoom = z.clamp(1.0, 8.0);
        }
        if let Some(n) = p.page_count.filter(|n| *n >= 1) {
            self.pages = n;
        }
        if let Some(i) = p.page_index {
            self.page = i;
        }
        self.page = self.page.min(self.pages - 1);
        if let Some(b) = p.background.as_deref().and_then(normalize_board_bg) {
            self.background = b.into();
            color_or_bg_changed = true;
        }
        if let Some(hex) = p.pen_hex.as_deref().and_then(valid_hex_color) {
            self.pen_hex = Some(hex);
        } else if color_or_bg_changed {
            self.pen_hex = if self.background == "frame" { None } else { Some(fallback_board_pen_hex(&self.color, &self.background).into()) };
        }
        if p.idle_dim.is_some() {
            self.idle_dim = p.idle_dim;
        }
        if p.avoid.is_some() {
            self.avoid = p.avoid;
        }
        self.suggestion = p.suggestion.as_deref().map(str::trim).filter(|s| !s.is_empty()).map(|s| s.chars().take(NOTICE_MAX_CHARS).collect());
    }
}

/// 판서 모드 섬(04 S12·S14): 판서 = `[●] 그리기 · 펜 4px ×1.75`, 칠판 = `칠판 · 흰색 1 / 1`.
#[cfg(test)]
pub(crate) fn draw_island_event(board: bool, look: &Look, kept_hint: Option<&str>, lang: Lang) -> IslandEvent {
    draw_island_event_with(board, look, kept_hint, false, None, lang)
}

pub(crate) fn draw_island_event_with(
    board: bool,
    look: &Look,
    kept_hint: Option<&str>,
    zoom_linked: bool,
    monitor_id: Option<u32>,
    lang: Lang,
) -> IslandEvent {
    let on_board = board || look.background != "frame";
    let mut ev = if on_board {
        let bg = tr(lang, board_short_i18n_key(&look.background));
        let h_bg = tr(lang, "island.draw.hint.bg");
        let h_keep = tr(lang, "island.draw.hint.keep");
        let h_keys = tr(lang, "island.hint.shortcuts");
        let mut ev = if zoom_linked {
            let h_right = tr(lang, "island.hint.key.rightClick");
            let h_return = tr(lang, "island.draw.hint.returnZoom");
            IslandEvent::new(IslandKind::Mode, trf(lang, "island.draw.boardTitle", &[("bg", &bg)]))
                .variant("board")
                .hints(&[(&h_right, &h_return), ("W·K", &h_bg), ("Esc", &h_keep)])
        } else {
            IslandEvent::new(IslandKind::Mode, trf(lang, "island.draw.boardTitle", &[("bg", &bg)]))
                .variant("board")
                .hints(&[("W·K", &h_bg), ("Esc", &h_keep), ("?", &h_keys)])
        };
        ev.value = Some(format!("{} / {}", look.page + 1, look.pages));
        ev.pen_color = Some(look.color.clone());
        ev.pen_hex = look.pen_hex.clone();
        ev
    } else {
        let tool = tool_label(&look.tool, lang);
        let h_wheel = tr(lang, "island.hint.key.wheel");
        let h_zoom = tr(lang, "island.zoom.hint.scale");
        let h_keep = tr(lang, "island.draw.hint.keep");
        let h_keys = tr(lang, "island.hint.shortcuts");
        let mut ev = if zoom_linked {
            let h_right = tr(lang, "island.hint.key.rightClick");
            let h_return = tr(lang, "island.draw.hint.returnZoom");
            let h_exit = tr(lang, "island.zoom.hint.exit");
            IslandEvent::new(IslandKind::Mode, trf(lang, "island.draw.title", &[("tool", &tool)]))
                .variant("draw")
                .hints(&[(&h_right, &h_return), (&h_wheel, &h_zoom), ("Esc", &h_exit)])
        } else {
            IslandEvent::new(IslandKind::Mode, trf(lang, "island.draw.title", &[("tool", &tool)]))
                .variant("draw")
                .hints(&[(&h_wheel, &h_zoom), ("Esc", &h_keep), ("?", &h_keys)])
        };
        ev.pen_color = Some(look.color.clone());
        ev.pen_hex = look.pen_hex.clone();
        ev.pen_width = Some(format!("{}px", look.width.round() as i64));
        if look.zoom > 1.0 + 1e-9 {
            ev.value = Some(zoom_label(look.zoom));
        }
        ev
    };
    ev.mode = Some(if zoom_linked { "zoom-draw" } else if board { "board" } else { "draw" }.into());
    ev.monitor_id = monitor_id;
    ev.idle_dim = look.idle_dim;
    ev.avoid = look.avoid;
    if let Some(h) = kept_hint {
        ev.detail = Some(h.into());
    } else if !on_board {
        let detail_key = if zoom_linked {
            "island.draw.detailZoomLinked"
        } else if look.tool == "pan" {
            "island.draw.detailPan"
        } else if look.zoom > 1.0 + 1e-9 {
            "island.draw.detailZoomed"
        } else {
            "island.draw.detail"
        };
        ev.detail = Some(tr(lang, detail_key));
    } else if zoom_linked {
        ev.detail = Some(tr(lang, "island.draw.detailZoomLinked"));
    }
    // 멈춤 도형 제안(제안형): 그동안 섬 글이 제안이 되고 [바꾸기] = 엔진 acceptSuggestion(Enter와 같음)
    if let Some(s) = &look.suggestion {
        ev.text = s.clone();
        ev.detail = None;
        ev = ev.button(&tr(lang, "island.draw.acceptSuggestion"), "draw.acceptSuggestion", None);
    }
    ev
}

// ───────────────────────── 서비스 상태 ─────────────────────────

/// Rust가 먼저 끝낸 세션 — 늦은 `drawFinish` 한 번을 받는다.
#[derive(Clone, Debug)]
pub(crate) struct Ended {
    session: DrawSession,
    /// 보관했어요 섬을 띄우지 않음(다른 모드로 넘어감·잠금·화면 변경)
    quiet: bool,
    started_ms: u64,
    telemetry_source: &'static str,
}

/// 진입 계측(M4): 단축키 순간과 단계별 시간 — UI가 그렸다고 알리면 한 줄.
#[derive(Clone, Copy, Debug)]
pub(crate) struct DrawEntry {
    pressed: Instant,
    capture_ms: f64,
    show_ms: f64,
    source: DrawSource,
    scale: f64,
}

/// 판서를 어떻게 여나 — 기본(`Default`) = 판서 키: 커서 모니터를 새로 찍고 1×.
/// 5.3(확대 → 판서)은 그 모니터·확대 변환, 3e-handoff([판서로])는 그 모니터·고른 범위 맞춤 변환·이미 찍은 프레임.
#[derive(Clone, Debug)]
pub(crate) struct DrawStart {
    /// 대상 모니터(없으면 커서 모니터). 배치에서 사라졌으면 커서 모니터 + 1×(변환·프레임은 버림)
    pub monitor_id: Option<u32>,
    /// 다시 쓸 정지 이미지(그 모니터 것일 때만 쓴다) — 있으면 화면을 다시 찍지 않는다
    pub frame: Option<Frame>,
    pub view: DrawViewTransform,
    pub source: DrawSource,
    /// `Alt+2` 실시간 확대 연동 세션 여부
    pub zoom_linked: bool,
    /// `F1` 복귀 시 방금 만든 캡처 프리뷰 카드를 지우지 않는다
    pub preserve_toast: bool,
    /// `F1` 일시 정지 전 웹뷰 엔진 상태(문서·도구·색·실행취소·뷰)
    pub resume_state: Option<Value>,
    pub keep_started_ms: Option<u64>,
    pub keep_source_label: Option<&'static str>,
    pub keep_look: Option<Look>,
    pub was_restored: bool,
    pub initial_action: Option<String>,
}

impl Default for DrawStart {
    fn default() -> Self {
        DrawStart {
            monitor_id: None,
            frame: None,
            view: DrawViewTransform::default(),
            source: DrawSource::Key,
            zoom_linked: false,
            preserve_toast: false,
            resume_state: None,
            keep_started_ms: None,
            keep_source_label: None,
            keep_look: None,
            was_restored: false,
            initial_action: None,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct PendingDrawCapture {
    pub seq: u64,
    pub session: u64,
    pub kind: DrawCaptureKind,
    pub pressed: Instant,
}

#[derive(Clone, Debug)]
pub(crate) struct SuspendedDraw {
    pub session: DrawSession,
    pub active_frame: Option<Frame>,
    pub resume: Option<Value>,
    pub view: DrawViewTransform,
    pub started_ms: u64,
    pub source_label: &'static str,
    pub look: Look,
    pub was_restored: bool,
}

#[derive(Default)]
pub struct DrawState {
    /// 지금 판서(모드가 Draw일 때만)
    pub(crate) session: Option<DrawSession>,
    pub(crate) active_frame: Option<Frame>,
    pub(crate) kept: Option<KeptInk>,
    pub(crate) ended: std::collections::VecDeque<Ended>,
    pub(crate) entry: Option<DrawEntry>,
    pub(crate) look: Look,
    /// 이번 판서에서 이미 불러옴 — 섬의 "이전 판서" 힌트를 거둔다
    pub(crate) restored: bool,
    /// 비동기 내보내기 순번과 가장 최근 복사 순번(느린 이전 복사가 새 복사를 덮지 않게)
    pub(crate) export_seq: u64,
    pub(crate) latest_copy_seq: u64,
    /// 입력 시점 미리 예약한 비동기 내보내기 티켓 목록(Esc 직후에도 예약된 내보내기 완료 허용)
    pub(crate) reserved_exports: Vec<DrawExportTicket>,
    /// "다른 이름으로 저장…" OS 대화상자가 열려 있는 판서 세션(이 동안 F1/F2 중복 진입 방지)
    pub(crate) dialog_open: Option<u64>,
    pub(crate) pending_capture: Option<PendingDrawCapture>,
    pub(crate) capture_req_seq: u64,
    pub(crate) pending_resume: Option<(u64, Value)>,
    pub(crate) suspended_sessions: std::collections::VecDeque<u64>,
    pub(crate) active_started_ms: u64,
    pub(crate) active_source: &'static str,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum EndWhy {
    /// 같은 판서 키 — 사용자가 끝냄(보관 섬을 보인다)
    Hotkey,
    /// 다른 모드 키 — 곧 다른 모드 섬이 뜬다
    Switch,
    /// 일반 판서 → 실시간 확대 전환(보관 섬 없이 조용히 전환, DZ-10)
    ReturnToZoom,
    /// 잠금·절전
    System,
    /// 모니터 연결·해제·배율 변경
    Display,
}

impl InkService {
    // ───────────── 읽기 ─────────────

    pub fn draw_session(&self) -> Option<&DrawSession> {
        self.draw.session.as_ref()
    }

    pub fn kept_ink(&self) -> Option<&KeptInk> {
        self.draw.kept.as_ref()
    }

    fn active_draw(&self, session: u64) -> Option<&DrawSession> {
        match self.mode {
            Mode::Draw { session: s, .. } if s == session => self.draw.session.as_ref().filter(|d| d.session == session),
            _ => None,
        }
    }

    /// 섬에 쓸 키 글자: Windows = 표준 표기(`Alt+Shift+1`), 맥 = 기호. 비운 칸이면 None.
    pub(crate) fn key_text(&self, slot: &str) -> Option<String> {
        let combo = self.settings.shortcut(slot);
        if combo.is_empty() {
            return None;
        }
        Some(match self.platform {
            Platform::Win => combo.to_string(),
            Platform::Mac => spoken_for(combo, Platform::Mac, self.lang()),
        })
    }

    // ───────────── 단축키 · 트레이 ─────────────

    /// 판서 칸이거나 판서 중이면 처리해서 결과를, 아니면 `None`(캡처 흐름으로).
    /// 판서 중 캡처 키 = 판서를 끝내고(보관은 늦은 끝으로) `None` — 캡처 흐름이 쉬는 상태에서 시작한다.
    pub(crate) fn on_draw_hotkey(&mut self, slot: &str, pressed: Instant) -> Option<HotkeyOutcome> {
        let drawing = matches!(self.mode, Mode::Draw { .. });
        // 결과 섬이 떠 있는 동안 판서 키 = 결과 섬 [판서로](키캡 `Alt 1`과 맞춤, 메인 결정) — 고른 범위가 꽉 차게
        if slot == "draw" && matches!(self.mode, Mode::Idle | Mode::Recording { .. }) && self.result_island_up(pressed) {
            self.capture_to_draw_at(pressed);
            return Some(HotkeyOutcome::Draw);
        }
        // 판서 중 실시간 확대 키: 확대 연동 세션(ZoomDraw)이면 확대+판서 전체 종료, 일반 판서면 조용히 끝내고 확대로 전환(DZ-10)
        if drawing && slot == ink_domain::zoom::ZOOM_SLOT {
            let zoom_linked = matches!(self.mode, Mode::Draw { zoom_linked: true, .. });
            if zoom_linked {
                self.end_draw(EndWhy::Hotkey);
                return Some(HotkeyOutcome::Draw);
            }
            self.end_draw(EndWhy::ReturnToZoom);
            return Some(self.zoom_hotkey(slot, pressed).unwrap_or(HotkeyOutcome::Ignored));
        }
        // 판서·칠판 중 F1(region)/F2(window): 현재 확대·판서 상태를 풀지 않고 합성 화면으로 캡처
        if drawing && matches!(slot, "region" | "window") {
            let Mode::Draw { session, .. } = self.mode else { return None };
            if self.draw.dialog_open == Some(session) || self.draw.pending_capture.is_some() {
                return Some(HotkeyOutcome::Ignored);
            }
            let ds = self.draw.session.as_ref()?;
            let kind = if slot == "region" { DrawCaptureKind::Region } else { DrawCaptureKind::QuickScreen };
            if kind == DrawCaptureKind::QuickScreen {
                let layout = self.ports.monitors.layout();
                let cursor = self.ports.monitors.cursor();
                if let Some(cursor_mon) = layout.monitor_at(cursor).or_else(|| layout.nearest(cursor)).cloned() {
                    if cursor_mon.id != ds.monitor.id {
                        if self.secure_blocked() {
                            return Some(HotkeyOutcome::Captured);
                        }
                        match self.ports.screen.capture(&MonitorLayout::new(vec![cursor_mon.clone()])) {
                            Ok(frames) if !frames.is_empty() => {
                                self.capture_rect_with_frames(
                                    cursor_mon.bounds,
                                    layout,
                                    frames,
                                    true,
                                    crate::state::CaptureToastSource::QuickScreen,
                                    false,
                                );
                            }
                            Err(e) if e.starts_with(NO_SCREEN_PERMISSION) => {
                                log::warn!("draw F2 other monitor failed: {e}");
                                self.island(self.no_screen_permission_island());
                            }
                            other => {
                                log::warn!("draw F2 other monitor failed: {}", other.err().as_deref().unwrap_or("no frames"));
                                self.island(IslandEvent::new(IslandKind::Problem, self.t("island.capture.screenError")));
                            }
                        }
                        return Some(HotkeyOutcome::Captured);
                    }
                }
            }
            if self.ports.probe.secure_desktop() {
                if !self.secure_notified {
                    self.secure_notified = true;
                    self.island(IslandEvent::new(IslandKind::Off, self.t("island.security")).variant("security"));
                }
                return Some(HotkeyOutcome::Captured);
            }
            self.draw.capture_req_seq += 1;
            let seq = self.draw.capture_req_seq;
            let req = DrawCaptureRequest { seq, session, monitor_id: ds.monitor.id, kind };
            if self.ports.notifier.request_draw_capture(req) {
                self.draw.pending_capture = Some(PendingDrawCapture {
                    seq,
                    session,
                    kind,
                    pressed,
                });
                return Some(HotkeyOutcome::Captured);
            }
            self.end_draw(EndWhy::Switch);
            return self.pass_after_zoom_hidden();
        }
        let now = self.epoch.elapsed().as_millis() as u64;
        match mode::on_hotkey(&self.mode, slot, now) {
            ModeCommand::StartDraw(kind) => {
                self.begin_draw(kind, pressed);
                Some(HotkeyOutcome::Draw)
            }
            ModeCommand::SwitchDraw(kind) => {
                if !self.end_for_switch() { return Some(HotkeyOutcome::Ignored); }
                self.begin_draw(kind, pressed);
                Some(HotkeyOutcome::Draw)
            }
            ModeCommand::DrawRestore => {
                self.restore_in_place();
                Some(HotkeyOutcome::Draw)
            }
            ModeCommand::End if drawing => {
                self.end_draw(EndWhy::Hotkey);
                Some(HotkeyOutcome::Draw)
            }
            ModeCommand::Switch(_) if drawing => {
                self.end_draw(EndWhy::Switch);
                if slot == "record" && self.recording_busy() { return None; }
                self.pass_after_zoom_hidden()
            }
            _ => None,
        }
    }

    /// 트레이·명령에서 시작(단축키가 꺼져 있어도). 지금 모드는 끝내고 새로 — 판서 중 "직전 판서 열기"는 그 자리 복원,
    /// 실시간 확대 중 판서는 Alt+1과 같이 그 순간 확대 화면 그대로 이어받는다(5.3).
    pub fn start_draw(&mut self, kind: DrawKind) {
        if kind == DrawKind::Restore && matches!(self.mode, Mode::Draw { board: false, .. }) {
            self.restore_in_place();
            return;
        }
        if kind == DrawKind::Draw && matches!(self.mode, Mode::LiveZoom { .. }) && !self.zoom.exiting {
            self.zoom_to_draw(Instant::now());
            return;
        }
        if self.end_for_switch() {
            self.begin_draw(kind, Instant::now());
        }
    }

    /// 방금 확정한 캡처의 결과 섬([판서로] 단추)이 아직 떠 있을 때인지 — 섬은 화면이 걷어서 Rust는 시간으로 가늠한다.
    fn result_island_up(&self, pressed: Instant) -> bool {
        self.cap.handoff.as_ref().is_some_and(|h| pressed.saturating_duration_since(h.at) < RESULT_ISLAND_TO_DRAW)
    }

    /// 판서 중이면 다른 모드로 넘어가려고 끝낸다(보관은 웹뷰의 늦은 `drawFinish`로). 판서가 아니면 아무것도 안 함.
    pub(crate) fn end_draw_for_switch(&mut self) {
        if matches!(self.mode, Mode::Draw { .. }) {
            self.end_draw(EndWhy::Switch);
        }
    }

    /// 다른 모드로 넘어가기 전 지금 모드 끝. 확대는 돋보기가 화면에서 사라질 때까지 기다린다(곧 찍을 수 있다).
    fn end_for_switch(&mut self) -> bool {
        match self.mode {
            Mode::Capture { .. } => self.end_capture_quiet(),
            Mode::Draw { .. } => self.end_draw(EndWhy::Switch),
            Mode::LiveZoom { .. } | Mode::Idle | Mode::Recording { .. } => {}
        }
        self.prepare_zoom_for_capture()
    }

    /// 결과 섬 [판서로](3e-handoff, `capture.toDraw`): 방금 고른 범위가 꽉 차게 확대한 채 그 모니터 판서로(≤ 150 ms).
    /// 확정 순간 쥐어 둔 그 모니터 정지 프레임을 다시 쓴다(화면을 다시 찍지 않음 — 섬이 떠 있던 장면 그대로).
    /// 프레임이 30초를 넘었거나 모니터 구성이 바뀌었으면 지금 화면을 새로 찍어 같은 배율 공식으로 연다.
    pub fn capture_to_draw(&mut self) {
        self.capture_to_draw_at(Instant::now());
    }

    /// `pressed` = 단추를 받은 순간(진입 계측의 시작점이자 30초 판정의 지금 — 시험은 나중 시각을 준다).
    pub fn capture_to_draw_at(&mut self, pressed: Instant) {
        self.dismiss_capture_toast();
        if self.cap.handoff.is_some() && !self.end_for_switch() { return; }
        let Some(h) = self.cap.handoff.take() else {
            self.island(IslandEvent::new(IslandKind::Info, self.t("island.draw.noCapture")));
            return;
        };
        self.track(
            crate::ports::TelemetryEvent::activity("capture_toast_action", Some("capture_toast"))
                .prop("action", "to_draw"),
        );
        let layout = self.ports.monitors.layout();
        let same_layout = layout.fingerprint() == h.layout_fingerprint;
        let young = pressed.saturating_duration_since(h.at) < CAPTURE_FRAME_TTL;
        let fresh = h.frame.filter(|_| same_layout && young);
        let center = ink_domain::geometry::PhysPoint { x: h.rect.x + h.rect.w / 2, y: h.rect.y + h.rect.h / 2 };
        // 같은 구성이면 그 모니터, 바뀌었으면 지금 구성에서 범위 가운데의 모니터(없으면 커서 모니터)
        let mon = if same_layout { layout.monitors.iter().find(|m| m.id == h.monitor_id) } else { layout.monitor_at(center) }.cloned();
        let Some(mon) = mon else {
            self.begin_draw(DrawKind::Draw, pressed);
            return;
        };
        let (s, tx, ty) = ink_domain::zoom::fit_rect_view(mon.bounds, mon.scale, h.rect);
        let reused = fresh.is_some();
        self.begin_draw_with(
            DrawKind::Draw,
            pressed,
            DrawStart {
                monitor_id: Some(mon.id),
                frame: fresh,
                view: DrawViewTransform { s, tx, ty },
                source: DrawSource::Capture { reused },
                zoom_linked: false,
                ..Default::default()
            },
        );
    }

    /// 트레이에서 고른 원본으로 판서를 연다. 찍은 뒤 바뀐 화면이나 다른 판서의 주석은 섞지 않는다.
    pub fn reopen_capture(&mut self, id: u64) {
        if self.cap.recent.get(id, self.clock_ms()).is_none() {
            return;
        }
        self.track(
            crate::ports::TelemetryEvent::activity("capture_toast_action", Some("capture_toast"))
                .prop("action", "reopen"),
        );
        if !self.end_for_switch() { return; }
        self.begin_draw_with(DrawKind::Draw, Instant::now(), DrawStart { source: DrawSource::Recent { id }, ..Default::default() });
    }

    /// 클립보드 보관함 이미지를 커서 모니터 가운데에 맞춰 배치하고 판서 모드로 연다.
    pub fn start_draw_with_image(&mut self, w: u32, h: u32, bgra: Vec<u8>) -> bool {
        let Some(need) = (w as usize).checked_mul(h as usize).and_then(|px| px.checked_mul(4)) else {
            return false;
        };
        if w == 0 || h == 0 || bgra.len() < need {
            return false;
        }
        if !self.end_for_switch() {
            return false;
        }
        let layout = self.ports.monitors.layout();
        let cursor = self.ports.monitors.cursor();
        let Some(mon) = layout.nearest(cursor).cloned() else {
            self.island(IslandEvent::new(IslandKind::Problem, self.t("island.capture.screenError")));
            return false;
        };
        let (mw, mh) = (mon.bounds.w.max(1) as u32, mon.bounds.h.max(1) as u32);
        let (frame, rect) = if (w, h) == (mw, mh) {
            (
                Frame {
                    monitor_id: mon.id,
                    width: mw,
                    height: mh,
                    bgra: std::sync::Arc::new(bgra),
                },
                mon.bounds,
            )
        } else {
            let scaled;
            let (rw, rh, pixels) = if w > mw || h > mh {
                let (tw, th, p) = image::thumbnail(w, h, &bgra, mw, mh);
                scaled = p;
                (tw, th, scaled.as_slice())
            } else {
                (w, h, bgra.as_slice())
            };
            let rect = ink_domain::geometry::PhysRect::new(
                mon.bounds.x + (mon.bounds.w - rw as i32) / 2,
                mon.bounds.y + (mon.bounds.h - rh as i32) / 2,
                rw as i32,
                rh as i32,
            );
            let (_, _, canvas) = image::crop(
                &[image::FrameRef {
                    bounds: rect,
                    w: rw,
                    h: rh,
                    bgra: pixels,
                }],
                mon.bounds,
            );
            (
                Frame {
                    monitor_id: mon.id,
                    width: mw,
                    height: mh,
                    bgra: std::sync::Arc::new(canvas),
                },
                rect,
            )
        };
        let (s, tx, ty) = ink_domain::zoom::fit_rect_view(mon.bounds, mon.scale, rect);
        self.begin_draw_with(
            DrawKind::Draw,
            Instant::now(),
            DrawStart {
                monitor_id: Some(mon.id),
                frame: Some(frame),
                view: DrawViewTransform { s, tx, ty },
                source: DrawSource::Capture { reused: true },
                keep_source_label: Some("clipboard_vault"),
                ..Default::default()
            },
        );
        matches!(self.mode, Mode::Draw { .. })
    }

    // ───────────── 진입 ─────────────

    fn begin_draw(&mut self, kind: DrawKind, pressed: Instant) {
        self.begin_draw_with(kind, pressed, DrawStart::default());
    }

    /// 모니터 한 장 캡처(칠판은 건너뜀, 넘겨받은 프레임이 있으면 그대로) → 그 모니터 오버레이 창 → 세션 알림 → 모드 → 섬.
    pub(crate) fn begin_draw_with(&mut self, kind: DrawKind, pressed: Instant, start: DrawStart) {
        self.cancel_delay_quiet();
        if self.ports.probe.secure_desktop() {
            if start.zoom_linked {
                self.abort_zoom_linked_to_rest();
            }
            if !self.secure_notified {
                self.secure_notified = true;
                self.island(IslandEvent::new(IslandKind::Off, self.t("island.security")).variant("security"));
            }
            return;
        }
        // 새 모드에 들어가면 프리뷰 카드·[판서로]·되살리기는 더 누를 수 없다 — 쥐어 둔 프레임을 놓는다(F1 복귀 제외)
        if start.resume_state.is_none() {
            if let Some((_, target)) = self.cap.deferred_return_for_save_as.take() {
                self.discard_capture_return_target(target);
            }
        }
        if !start.preserve_toast {
            self.dismiss_capture_toast();
            self.cap.handoff = None;
            self.clear_discarded_capture();
        }
        self.prepare_overlays();
        let layout = self.prepared.clone().unwrap_or_default();
        let cursor = self.ports.monitors.cursor();
        let DrawStart {
            monitor_id,
            mut frame,
            mut view,
            mut source,
            zoom_linked,
            preserve_toast: _,
            resume_state,
            keep_started_ms,
            keep_source_label,
            keep_look,
            was_restored,
            initial_action,
        } = start;
        let wanted = monitor_id.and_then(|id| layout.monitors.iter().find(|m| m.id == id)).cloned();
        if let (Some(id), None) = (monitor_id, wanted.as_ref()) {
            log::warn!("draw: monitor {id} is gone — cursor monitor at 1x");
            frame = None;
            view = DrawViewTransform::default();
        }
        let Some(mon) = wanted.or_else(|| layout.nearest(cursor).cloned()) else {
            log::warn!("draw: no monitor in layout");
            if zoom_linked {
                self.abort_zoom_linked_to_rest();
            }
            self.island(IslandEvent::new(IslandKind::Problem, self.t("island.capture.screenError")));
            return;
        };
        if !self.settings.bool("draw.keep") {
            self.draw.kept = None;
        }
        // 직전 판서 열기: 칠판에서 보관했으면 칠판으로 연다
        let board = match kind {
            DrawKind::Board => true,
            DrawKind::Draw => false,
            DrawKind::Restore => self.draw.kept.as_ref().is_some_and(|k| k.board),
        };
        let telemetry_source = keep_source_label.unwrap_or(if board {
            "board"
        } else {
            match source {
                DrawSource::Capture { .. } => "capture",
                DrawSource::Recent { .. } => "recent",
                DrawSource::Zoom { .. } => "zoom",
                DrawSource::Key => {
                    if kind == DrawKind::Restore {
                        "restore"
                    } else {
                        "hotkey"
                    }
                }
            }
        });

        // 넘겨받은 모니터와 물리 해상도가 지금도 같아야 원본을 쓸 수 있다.
        let reuse = frame.take().filter(|f| f.monitor_id == mon.id && f.width == mon.bounds.w as u32 && f.height == mon.bounds.h as u32);
        if let DrawSource::Zoom { hide_ms, reused } = &mut source {
            *reused = reuse.is_some();
            if !*reused {
                let t = Instant::now();
                if zoom_linked && self.zoom.suspended.as_ref().is_some_and(|s| s.backdrop_visible) {
                    if let Some(s) = self.zoom.suspended.as_mut() {
                        s.backdrop_visible = false;
                    }
                    self.zoom.magnifier.hide_paused();
                }
                self.zoom.hide_pending = true;
                if !self.confirm_zoom_hidden_for_handoff() {
                    self.abort_zoom_linked_to_rest();
                    self.notify_zoom_hide_pending();
                    return;
                }
                *hide_ms += ms(t.elapsed());
            }
        }
        let t = Instant::now();
        let frame = if board {
            None
        } else if let DrawSource::Recent { id } = source {
            let Some(entry) = self.cap.recent.get(id, self.clock_ms()) else {
                if zoom_linked {
                    self.abort_zoom_linked_to_rest();
                }
                return;
            };
            let (frame, rect) = entry.draw_frame(mon.id, mon.bounds);
            let (s, tx, ty) = ink_domain::zoom::fit_rect_view(mon.bounds, mon.scale, rect);
            view = DrawViewTransform { s, tx, ty };
            Some(frame)
        } else if let Some(f) = reuse {
            Some(f)
        } else {
            let _ = self.ports.windows.surfaces();
            match self.ports.screen.capture(&MonitorLayout::new(vec![mon.clone()])) {
                Ok(frames) => match frames.into_iter().find(|f| f.monitor_id == mon.id) {
                    Some(f) => Some(f),
                    None => {
                        log::warn!("draw capture: no frame for the cursor monitor");
                        if zoom_linked {
                            self.abort_zoom_linked_to_rest();
                        }
                        self.island(IslandEvent::new(IslandKind::Problem, self.t("island.capture.screenError")));
                        return;
                    }
                },
                Err(e) if e.starts_with(NO_SCREEN_PERMISSION) => {
                    log::warn!("draw capture failed: {e}");
                    self.track_error("draw", "no_permission");
                    if zoom_linked {
                        self.abort_zoom_linked_to_rest();
                    }
                    self.island(self.no_screen_permission_island());
                    return;
                }
                Err(e) => {
                    log::warn!("draw capture failed: {e}");
                    self.track_error("draw", "screen_failed");
                    if zoom_linked {
                        self.abort_zoom_linked_to_rest();
                    }
                    self.island(IslandEvent::new(IslandKind::Problem, self.t("island.capture.screenError")));
                    return;
                }
            }
        };
        let capture_ms = ms(t.elapsed());

        self.session_seq += 1;
        let session = self.session_seq;
        let monitor = OverlayMonitor { id: mon.id, bounds: mon.bounds, work: mon.work, scale: mon.scale, primary: mon.primary, frame_url: None };
        let kept_compatible = kept_compat(self.draw.kept.as_ref(), &monitor);
        // 칠판은 F1 복귀가 아닐 때만 1×(F1 복귀·이어받기는 전달된 view 유지)
        let initial_view = if board && resume_state.is_none() { DrawViewTransform::default() } else { view };
        let defer_right_click_up = zoom_linked;
        let board_template = normalize_board_bg(self.settings.str("board.defaultTemplate"))
            .filter(|b| *b != "frame")
            .unwrap_or("white-dot")
            .to_string();
        let auto_ink_color = self.settings.bool("board.autoInkColor");
        let initial_draw_color = self.settings.str("draw.color").to_string();
        let mut ds = DrawSession {
            session,
            board,
            monitor,
            layout_fingerprint: layout.fingerprint(),
            initial_view,
            restore_on_open: kind == DrawKind::Restore,
            resume_on_open: resume_state.is_some(),
            has_kept: self.draw.kept.is_some(),
            kept_compatible,
            cursor,
            zoom_linked,
            defer_right_click_up,
            board_template,
            auto_ink_color,
            initial_draw_color,
            initial_action,
        };

        let cover = if zoom_linked && !self.zoom.suspended.as_ref().is_some_and(|s| s.backdrop_visible) {
            // F1 복귀 시 일시 정지된 돋보기에는 판서 중 바뀐 확대·이동이 반영되지 않는다.
            let DrawViewTransform { s, tx, ty } = ds.initial_view;
            let viewport = ink_domain::zoom::from_draw_transform(
                ds.monitor.bounds,
                ds.monitor.scale,
                s,
                tx,
                ty,
            );
            frame
                .as_ref()
                .and_then(|f| Self::sample_zoom_frame_for(viewport, f))
        } else {
            None
        };
        self.draw.active_frame = frame.clone();
        let t = Instant::now();
        match self.ports.overlay.show_draw_with_cover(&ds, frame, cover.as_ref()) {
            Ok(url) => ds.monitor.frame_url = url,
            Err(e) => {
                log::warn!("draw overlay show failed: {e}");
                self.track_error("draw", "open_failed");
                self.draw.active_frame = None;
                self.ports.overlay.hide(session);
                if zoom_linked {
                    self.abort_zoom_linked_to_rest();
                }
                self.island(IslandEvent::new(IslandKind::Problem, self.t("island.draw.openError")));
                return;
            }
        }
        if zoom_linked {
            self.zoom.magnifier.mark_draw_visible();
        }
        let show_ms = ms(t.elapsed());

        self.draw.entry = Some(DrawEntry { pressed, capture_ms, show_ms, source, scale: initial_view.s });
        self.draw.restored = was_restored;
        self.draw.pending_resume = resume_state.map(|state| (session, state));
        self.draw.look = keep_look.unwrap_or_else(|| Look::from_settings(&self.settings, board));
        // 섬의 배율도 처음부터 이어받은 값(UI는 첫 모양을 다시 보내지 않는다)
        self.draw.look.zoom = initial_view.s.clamp(ink_domain::zoom::DRAW_MIN_ZOOM, ink_domain::zoom::DRAW_MAX_ZOOM);
        let started_ms = keep_started_ms.unwrap_or_else(|| self.now_ms());
        self.draw.active_started_ms = started_ms;
        self.draw.active_source = telemetry_source;
        self.mode = Mode::Draw { session, board, monitor_id: ds.monitor.id, started_ms, zoom_linked };
        if kind == DrawKind::Restore && self.draw.kept.is_some() {
            self.track(crate::ports::TelemetryEvent::activity("draw_restored", Some("draw")).prop("kind", "hotkey"));
        }
        // 새 세션 시작 시 이전 세션의 미소비 복사 예약만 정리(직전 닫기 직전의 Save/SaveAs 예약은 보존)
        self.draw.reserved_exports.retain(|t| t.session == session || matches!(t.meta.action, ExportAction::Save | ExportAction::SaveAs));
        // 세션 먼저, 상태 나중 — 오버레이가 세션을 쥔 채 판서 화면으로 바뀐다
        self.ports.notifier.draw(&ds);
        self.draw.session = Some(ds);
        self.emit_state();
        self.emit_draw_island();
    }

    /// UI가 배경을 그렸다 → 진입 계측(M4) 한 줄 + 판서·`ZoomDraw` 동결 배경 숨김. 진입 시간(ms)을 돌려준다.
    pub fn draw_ready(&mut self, session: u64, paint_ms: Option<f64>) -> Option<f64> {
        self.active_draw(session)?;
        self.ports.overlay.hide_draw_cover();
        if let Some(s) = self.zoom.suspended.as_mut().filter(|s| s.backdrop_visible) {
            s.backdrop_visible = false;
            self.zoom.magnifier.hide_paused();
        }
        let (total, line) = self.entry_measure(paint_ms)?;
        self.draw.entry = None;
        log::info!("{line}");
        Some(total)
    }

    /// 현재 판서 세션이 원본 배경 프레임을 메모리에 쥐고 있는지(진단·단위 시험용).
    pub fn has_active_draw_frame(&self) -> bool {
        self.draw.active_frame.is_some()
    }

    /// `draw_ready`가 영구 누락된 비정상 상황에서 정지 덮개·동결 배경을 내리는 안전 타임아웃.
    pub fn timeout_draw_ready(&mut self, session: u64) -> bool {
        if self.active_draw(session).is_none() || self.draw.entry.is_none() {
            return false;
        }
        self.draw.entry = None;
        self.ports.overlay.hide_draw_cover();
        if let Some(s) = self.zoom.suspended.as_mut().filter(|s| s.backdrop_visible) {
            s.backdrop_visible = false;
            self.zoom.magnifier.hide_paused();
        }
        self.track_error("draw", "ready_timeout");
        self.island(IslandEvent::new(IslandKind::Problem, self.t("island.draw.openError")));
        true
    }

    /// 지금 판서가 아직 그려지기 전이면 진입 계측 줄(`draw_ready`가 남기는 것과 같은 모양, 출처 포함).
    pub fn draw_entry_line(&self, paint_ms: Option<f64>) -> Option<String> {
        self.entry_measure(paint_ms).map(|(_, line)| line)
    }

    fn entry_measure(&self, paint_ms: Option<f64>) -> Option<(f64, String)> {
        let board = self.draw.session.as_ref()?.board;
        let e = self.draw.entry.as_ref()?;
        let total = ms(e.pressed.elapsed());
        Some((total, entry_line_from(e.source, e.scale, board, total, e.capture_ms, e.show_ms, paint_ms)))
    }

    // ───────────── 끝 · 보관 ─────────────

    /// 오버레이를 숨기고 쉬는 상태로. 끝난 세션을 돌려준다.
    pub(crate) fn close_draw_with(&mut self, settle_suspended: bool) -> Option<DrawSession> {
        let Mode::Draw { session, zoom_linked, .. } = self.mode else { return None };
        self.ports.overlay.hide(session);
        if zoom_linked || self.zoom.suspended.is_some() {
            self.end_suspended_zoom(settle_suspended);
        }
        // 녹화 중이면 녹화 상태로 돌아간다(단계 6)
        self.transition_to_rest(crate::mode_coordinator::ModeTransitionOpts::mode_only());
        let ds = self.clear_active_draw_fields();
        self.island(IslandEvent::new(IslandKind::End, ""));
        self.emit_state();
        ds
    }

    /// Rust가 먼저 끝냄(같은 키·다른 모드·잠금·화면 변경). 문서는 웹뷰에 있어 늦은 `drawFinish`를 기다린다.
    fn end_draw(&mut self, why: EndWhy) {
        let started_ms = self.draw.active_started_ms;
        let telemetry_source = self.draw.active_source;
        let Some(ds) = self.close_draw_with(why == EndWhy::ReturnToZoom) else { return };
        if self.draw.ended.len() >= 8 {
            self.draw.ended.pop_front();
        }
        self.draw.ended.push_back(Ended { session: ds, quiet: why != EndWhy::Hotkey, started_ms, telemetry_source });
        if why == EndWhy::Display {
            self.island(IslandEvent::new(IslandKind::Info, self.t("island.draw.displayChanged")));
        }
        if matches!(why, EndWhy::Hotkey | EndWhy::Display) {
            self.flush_deferred_pins();
        }
    }

    fn emit_draw_or_board_finished(
        &mut self,
        ds: &DrawSession,
        started_ms: u64,
        source_label: &'static str,
        kept: bool,
        return_to_zoom: bool,
        summary: Option<&serde_json::Value>,
    ) {
        let map = summary.and_then(serde_json::Value::as_object);
        if ds.board {
            let mut ev = crate::ports::TelemetryEvent::activity("board_session_finished", Some("board"));
            if let Some(m) = map {
                for key in ["template", "picker_opened", "switched_templates", "pages_count", "pinned_default", "returned_to_screen"] {
                    if let Some(v) = m.get(key) {
                        ev.props.insert(key.to_string(), v.clone());
                    }
                }
            }
            if !ev.props.contains_key("template") {
                ev.props.insert("template".into(), serde_json::Value::from(ds.board_template.clone()));
            }
            self.track(ev);
        } else {
            let elapsed_secs = self.now_ms().saturating_sub(started_ms) / 1000;
            let mut ev = crate::ports::TelemetryEvent::activity("draw_session_finished", Some("draw"));
            if let Some(m) = map {
                for (k, v) in m {
                    if matches!(k.as_str(), "source" | "duration_bucket" | "kept" | "return_to_zoom") {
                        continue;
                    }
                    ev.props.insert(k.clone(), v.clone());
                }
            }
            ev = ev
                .prop("source", source_label)
                .prop("duration_bucket", crate::duration_bucket_secs(elapsed_secs))
                .prop("kept", kept)
                .prop("return_to_zoom", return_to_zoom);
            self.track(ev);
        }
    }

    /// 판서 끝(Esc·우클릭 1×) · `ZoomDraw` 우클릭 복귀(`ReturnToZoom`) 또는 Rust가 먼저 끝낸 세션의 늦은 끝.
    /// `Exit`에서 `keep && 항목 ≥ 1 && draw.keep`이면 보관. `ReturnToZoom`은 보관하지 않는다.
    pub fn draw_finish(&mut self, f: DrawFinish) {
        self.draw_finish_with_summary(f, None);
    }

    pub fn draw_finish_with_summary(&mut self, f: DrawFinish, summary: Option<serde_json::Value>) {
        if let Some(pos) = self.draw.suspended_sessions.iter().position(|&s| s == f.session) {
            self.draw.suspended_sessions.remove(pos);
            return;
        }
        if f.action == DrawFinishAction::ReturnToZoom {
            if let Some(ds) = self.active_draw(f.session).cloned() {
                if ds.zoom_linked && self.zoom.suspended.is_some() {
                    let started_ms = self.draw.active_started_ms;
                    let telemetry_source = self.draw.active_source;
                    self.emit_draw_or_board_finished(&ds, started_ms, telemetry_source, false, true, summary.as_ref());
                    self.resume_zoom_from_draw(f.session, f.view);
                    return;
                }
            }
        }
        if let Some(ds) = self.active_draw(f.session).cloned() {
            let started_ms = self.draw.active_started_ms;
            let telemetry_source = self.draw.active_source;
            let kept = self.keep_ink(&ds, f.keep, f.kept);
            self.close_draw_with(false);
            self.flush_deferred_pins();
            self.emit_draw_or_board_finished(&ds, started_ms, telemetry_source, kept, false, summary.as_ref());
            if kept {
                self.island(self.kept_island());
            } else {
                self.maybe_emit_defaults_notice_jit();
            }
            return;
        }
        // 기다리던 세션일 때만 꺼낸다 — 빠른 연속 전환에서도 세션 ID로 정확히 매칭한다(DZ-10).
        if let Some(pos) = self.draw.ended.iter().position(|e| e.session.session == f.session) {
            if let Some(e) = self.draw.ended.remove(pos) {
                let keep_flag = if f.action == DrawFinishAction::ReturnToZoom && e.session.zoom_linked {
                    false
                } else {
                    f.keep
                };
                let kept = self.keep_ink(&e.session, keep_flag, f.kept);
                self.emit_draw_or_board_finished(&e.session, e.started_ms, e.telemetry_source, kept, false, summary.as_ref());
                if kept && !e.quiet {
                    self.island(self.kept_island());
                } else if !e.quiet {
                    self.maybe_emit_defaults_notice_jit();
                }
            }
        }
        // 그 밖(이미 받은 끝·모르는 세션)은 무시
    }

    fn keep_ink(&mut self, ds: &DrawSession, keep: bool, kept: Option<KeptPayload>) -> bool {
        if !self.settings.bool("draw.keep") {
            // 설정을 끄면 보관도 지운다(05 §7 D)
            self.draw.kept = None;
            return false;
        }
        let Some(document) = kept.map(|k| k.document) else { return false };
        if !keep || ink_items(&document) == 0 {
            return false;
        }
        self.draw.kept = Some(KeptInk {
            monitor_id: ds.monitor.id,
            layout_fingerprint: ds.layout_fingerprint.clone(),
            phys_w: ds.monitor.bounds.w.max(0) as u32,
            phys_h: ds.monitor.bounds.h.max(0) as u32,
            scale: ds.monitor.scale,
            board: ds.board,
            document,
        });
        true
    }

    fn kept_island(&self) -> IslandEvent {
        let mut ev = IslandEvent::new(IslandKind::Result, self.t("island.draw.kept"));
        if let Some(k) = self.key_text("restore") {
            ev = ev.detail(self.tf("island.draw.keptDetail", &[("key", &k)]));
        }
        ev
    }

    /// 전체 초기화(05 §7 D).
    pub(crate) fn clear_kept_ink(&mut self) {
        self.draw.kept = None;
    }

    /// 잠금·절전·화면 구성 변경이면 판서를 안전하게 끝낸다(보관은 늦은 끝으로, 02 §7·05 §11-7).
    pub(crate) fn draw_on_system_event(&mut self, ev: SystemEvent) {
        if !matches!(self.mode, Mode::Draw { .. }) {
            return;
        }
        match ev {
            SystemEvent::Lock | SystemEvent::Suspend => self.end_draw(EndWhy::System),
            SystemEvent::DisplayChange => self.end_draw(EndWhy::Display),
            SystemEvent::Unlock | SystemEvent::Resume | SystemEvent::TrayAppearanceChange | SystemEvent::ThemeChange => {}
        }
    }

    // ───────────── 복원 ─────────────

    /// 판서 중 직전 판서 키 — 같은 세션을 `restoreOnOpen: true`로 다시 알린다(UI가 `drawRestore`를 부른다).
    fn restore_in_place(&mut self) {
        let Some(ds) = self.draw.session.as_mut() else { return };
        ds.restore_on_open = true;
        let ds = ds.clone();
        self.ports.notifier.draw(&ds);
    }

    /// Ctrl+Shift+R · Alt+Shift+1 또는 F1 복귀 재개(`resumeOnOpen`).
    pub fn draw_restore(&mut self, session: u64) -> DrawRestoreResult {
        if self.draw.pending_resume.as_ref().is_some_and(|(s, _)| *s == session) {
            let Some((_, resume)) = self.draw.pending_resume.take() else {
                return DrawRestoreResult { status: KeptCompat::None, kept: None, resume: None };
            };
            if let Some(ds) = self.draw.session.as_mut() {
                ds.resume_on_open = false;
            }
            return DrawRestoreResult { status: KeptCompat::None, kept: None, resume: Some(resume) };
        }
        let Some(monitor) = self.active_draw(session).map(|d| d.monitor.clone()) else {
            return DrawRestoreResult { status: KeptCompat::None, kept: None, resume: None };
        };
        if !self.settings.bool("draw.keep") {
            self.draw.kept = None;
        }
        let status = kept_compat(self.draw.kept.as_ref(), &monitor);
        let kept = if matches!(status, KeptCompat::Same | KeptCompat::Rescaled) { self.draw.kept.clone() } else { None };
        if let Some(ds) = self.draw.session.as_mut() {
            ds.restore_on_open = false;
        }
        if kept.is_some() {
            self.draw.restored = true;
            self.track(crate::ports::TelemetryEvent::activity("draw_restored", Some("draw")).prop("kind", "in_session"));
            // 섬의 "이전 판서" 안내를 거둔다
            self.emit_draw_island();
        }
        // 불러옴·배율 맞춤·다른 모니터 문구는 엔진(restoreKept)이 drawIsland 안내로 낸다 — 겹치지 않게 Rust는 "없음"만
        if status == KeptCompat::None {
            self.island(IslandEvent::new(IslandKind::Info, self.t("island.draw.noKept")));
        }
        DrawRestoreResult { status, kept, resume: None }
    }

    // ───────────── F1/F2 유지 캡처 ─────────────

    /// 오버레이가 판서/칠판 중 현재 보이는 확대 화면을 합성해 응답했을 때 `F1`/`F2`를 이어서 실행한다.
    pub fn complete_draw_capture(&mut self, reply: DrawCaptureReply) {
        let Some(pending) = self.draw.pending_capture.take() else { return };
        if reply.header.seq != pending.seq || reply.header.session != pending.session {
            self.draw.pending_capture = Some(pending);
            return;
        }
        if !matches!(self.mode, Mode::Draw { session, .. } if session == pending.session) {
            return;
        }
        let Some(ds) = self.draw.session.as_ref().cloned() else {
            self.fallback_draw_capture_async(pending);
            return;
        };
        let valid_size = reply.header.ok
            && reply.header.w > 0
            && reply.header.h > 0
            && i64::from(reply.header.w) == i64::from(ds.monitor.bounds.w)
            && i64::from(reply.header.h) == i64::from(ds.monitor.bounds.h)
            && reply.bgra.len() == (reply.header.w as usize) * (reply.header.h as usize) * 4;
        if !valid_size {
            self.fallback_draw_capture_async(pending);
            return;
        }
        let frame = Frame {
            monitor_id: ds.monitor.id,
            width: reply.header.w,
            height: reply.header.h,
            bgra: std::sync::Arc::new(reply.bgra),
        };
        match pending.kind {
            DrawCaptureKind::QuickScreen => {
                let layout = self.ports.monitors.layout();
                let synthetic = reply.header.zoomed || reply.header.board || ds.board;
                self.capture_rect_with_frames(
                    ds.monitor.bounds,
                    layout,
                    vec![frame],
                    true,
                    crate::state::CaptureToastSource::QuickScreen,
                    synthetic,
                );
            }
            DrawCaptureKind::Region => {
                let resume_view = reply
                    .header
                    .resume
                    .as_ref()
                    .and_then(|r| r.get("view"))
                    .and_then(|v| serde_json::from_value::<DrawViewTransform>(v.clone()).ok())
                    .filter(|v| {
                        v.s.is_finite()
                            && v.tx.is_finite()
                            && v.ty.is_finite()
                            && v.s >= ink_domain::zoom::DRAW_MIN_ZOOM
                            && v.s <= ink_domain::zoom::DRAW_MAX_ZOOM
                    })
                    .unwrap_or(ds.initial_view);
                let mut look = self.draw.look.clone();
                look.zoom = resume_view.s.clamp(ink_domain::zoom::DRAW_MIN_ZOOM, ink_domain::zoom::DRAW_MAX_ZOOM);
                let sus = SuspendedDraw {
                    session: ds.clone(),
                    active_frame: self.draw.active_frame.take(),
                    resume: reply.header.resume,
                    view: resume_view,
                    started_ms: self.draw.active_started_ms,
                    source_label: self.draw.active_source,
                    look,
                    was_restored: self.draw.restored,
                };
                if self.draw.suspended_sessions.len() >= 8 {
                    self.draw.suspended_sessions.pop_front();
                }
                self.draw.suspended_sessions.push_back(ds.session);
                if let Some(s) = self.zoom.suspended.as_mut().filter(|s| s.backdrop_visible) {
                    s.backdrop_visible = false;
                    self.zoom.magnifier.hide_paused();
                }
                self.draw.session = None;
                self.draw.entry = None;
                self.draw.pending_resume = None;
                self.draw.dialog_open = None;
                self.transition_to_rest(crate::mode_coordinator::ModeTransitionOpts::mode_only());
                self.cap.return_target = Some(crate::capture::CaptureReturnTarget::Draw(Box::new(sus)));
                let mut synthetic = std::collections::BTreeSet::new();
                if reply.header.zoomed || reply.header.board || ds.board {
                    synthetic.insert(ds.monitor.id);
                }
                if !self.begin_capture_with_frames(
                    ink_domain::snapshot::CaptureKind::Region,
                    pending.pressed,
                    "hotkey",
                    false,
                    vec![frame],
                    synthetic,
                ) {
                    if let Some(target) = self.cap.return_target.take() {
                        self.resume_capture_return_target(target);
                    }
                }
            }
        }
    }

    /// 오버레이 합성 응답이 1500ms 내에 오지 않을 때 구버전 전환 경로로 안전 폴백한다.
    pub fn timeout_draw_capture(&mut self, seq: u64) {
        let Some(pending) = self.draw.pending_capture else { return };
        if pending.seq != seq {
            return;
        }
        self.draw.pending_capture = None;
        if !matches!(self.mode, Mode::Draw { session, .. } if session == pending.session) {
            return;
        }
        self.fallback_draw_capture_async(pending);
    }

    fn fallback_draw_capture_async(&mut self, pending: PendingDrawCapture) {
        if !matches!(self.mode, Mode::Draw { session, .. } if session == pending.session) {
            return;
        }
        self.end_draw(EndWhy::Switch);
        if !self.confirm_zoom_hidden() {
            self.notify_zoom_hide_pending();
            return;
        }
        match pending.kind {
            DrawCaptureKind::Region => {
                self.begin_capture_with_detail(ink_domain::snapshot::CaptureKind::Region, pending.pressed, "hotkey", false);
            }
            DrawCaptureKind::QuickScreen => {
                self.capture_quick_screen();
            }
        }
    }

    /// `F1` 종료·취소 후 일시 정지해 둔 판서·확대판서·칠판 상태로 그대로 복귀한다(새 캡처 토스트 보존).
    pub(crate) fn resume_draw_from_capture(&mut self, sus: SuspendedDraw) {
        let layout = self.ports.monitors.layout();
        let same_layout = layout.fingerprint() == sus.session.layout_fingerprint;
        let same_mon = same_layout && layout.monitors.iter().any(|m| m.id == sus.session.monitor.id);
        if !same_mon {
            self.stash_suspended_draw_kept(&sus);
            if sus.session.zoom_linked {
                self.end_suspended_zoom(false);
            }
            self.flush_deferred_pins();
            self.island(IslandEvent::new(IslandKind::Info, self.t("island.draw.displayChanged")));
            self.emit_state();
            return;
        }
        let kind = if sus.session.board { DrawKind::Board } else { DrawKind::Draw };
        self.begin_draw_with(
            kind,
            Instant::now(),
            DrawStart {
                monitor_id: Some(sus.session.monitor.id),
                frame: sus.active_frame,
                view: sus.view,
                source: DrawSource::Key,
                zoom_linked: sus.session.zoom_linked,
                preserve_toast: true,
                resume_state: sus.resume,
                keep_started_ms: Some(sus.started_ms),
                keep_source_label: Some(sus.source_label),
                keep_look: Some(sus.look),
                was_restored: sus.was_restored,
                initial_action: None,
            },
        );
    }

    /// 복귀 없이 취소·모니터 변경·잠금으로 일시 정지된 판서를 정리할 때 직전 판서 보관(`draw.keep`)을 반영한다.
    pub(crate) fn stash_suspended_draw_kept(&mut self, sus: &SuspendedDraw) {
        if !self.settings.bool("draw.keep") {
            return;
        }
        let Some(doc) = sus.resume.as_ref().and_then(|r| r.get("document")).cloned() else {
            return;
        };
        if ink_items(&doc) == 0 {
            return;
        }
        self.draw.kept = Some(KeptInk {
            monitor_id: sus.session.monitor.id,
            layout_fingerprint: sus.session.layout_fingerprint.clone(),
            phys_w: sus.session.monitor.bounds.w.max(0) as u32,
            phys_h: sus.session.monitor.bounds.h.max(0) as u32,
            scale: sus.session.monitor.scale,
            board: sus.session.board,
            document: doc,
        });
    }

    // ───────────── 내보내기 ─────────────

    /// 0단계(입력 순간 · 메인 스레드): 비동기 에셋 디코딩 전에 내보내기 티켓(순번·저장 이름)을 먼저 예약한다.
    /// 이후 Esc로 판서가 닫히더라도 예약된 티켓은 `begin_draw_export`에서 소비해 완료까지 이어진다.
    pub fn reserve_draw_export(&mut self, action: ExportAction, w: u32, h: u32, session_filter: Option<u64>) -> Result<DrawExportTicket, DrawExported> {
        let Mode::Draw { session, .. } = self.mode else { return Err(DrawExported::fail("not drawing")) };
        if session_filter.is_some_and(|s| s != session) {
            return Err(DrawExported::fail("stale session"));
        }
        let Some(bounds) = self.draw.session.as_ref().map(|d| d.monitor.bounds) else {
            return Err(DrawExported::fail("not drawing"));
        };
        if i64::from(w) != i64::from(bounds.w) || i64::from(h) != i64::from(bounds.h) {
            log::warn!("draw export reserve rejected: {}x{} is not the monitor size {}x{}", w, h, bounds.w, bounds.h);
            return Err(DrawExported::fail("not monitor size"));
        }
        if w == 0 || h == 0 || w > EXPORT_MAX_SIDE || h > EXPORT_MAX_SIDE {
            return Err(DrawExported::fail("bad dimensions"));
        }
        self.draw.export_seq += 1;
        let seq = self.draw.export_seq;
        if action == ExportAction::Copy {
            self.draw.latest_copy_seq = seq;
            // 복사는 최신 요청만 유효하므로 앞선 미소비 복사 예약을 정리해 저장 예약이 밀리지 않게 한다.
            self.draw.reserved_exports.retain(|t| t.meta.action != ExportAction::Copy);
        }
        let (monitor_id, scale) = self.draw.session.as_ref().map_or((0, 1.0), |d| (d.monitor.id, d.monitor.scale));
        let save_target = (action == ExportAction::Save).then(|| self.make_draw_save_target());
        let meta = DrawExportMeta { action, w, h, session: Some(session), bgra: false, ticket: Some(seq) };
        let ticket = DrawExportTicket { session, seq, meta, save_target, monitor_id, scale };
        if self.draw.reserved_exports.len() >= 64 {
            if let Some(pos) = self.draw.reserved_exports.iter().position(|t| t.meta.action == ExportAction::Copy) {
                self.draw.reserved_exports.remove(pos);
            } else {
                self.draw.reserved_exports.remove(0);
            }
        }
        self.draw.reserved_exports.push(ticket.clone());
        Ok(ticket)
    }

    /// 1단계(메인 스레드): 모드·세션·모니터 크기·바이트 길이를 검증하고 내보내기 순번과 저장 파일명을 예약(또는 선예약 티켓 소비)한다.
    pub fn begin_draw_export(&mut self, meta: DrawExportMeta, byte_len: usize) -> Result<DrawExportTicket, DrawExported> {
        if let Some(seq) = meta.ticket {
            let Some(pos) = self.draw.reserved_exports.iter().position(|t| t.seq == seq) else {
                return Err(DrawExported::fail("stale ticket"));
            };
            let mut ticket = self.draw.reserved_exports.remove(pos);
            if ticket.meta.action != meta.action || ticket.meta.w != meta.w || ticket.meta.h != meta.h {
                return Err(DrawExported::fail("ticket mismatch"));
            }
            if meta.session.is_some_and(|s| s != ticket.session) {
                return Err(DrawExported::fail("stale session"));
            }
            if byte_len != meta.byte_len() {
                log::warn!("draw export size mismatch: {} bytes for {}x{}", byte_len, meta.w, meta.h);
                return Err(DrawExported::fail("size mismatch"));
            }
            if let Err(reason) = self.draw_export_valid(&ticket) {
                return Err(DrawExported::fail(reason));
            }
            ticket.meta = meta;
            return Ok(ticket);
        }
        let Mode::Draw { session, .. } = self.mode else { return Err(DrawExported::fail("not drawing")) };
        if meta.session.is_some_and(|s| s != session) {
            return Err(DrawExported::fail("stale session"));
        }
        let Some(bounds) = self.draw.session.as_ref().map(|d| d.monitor.bounds) else {
            return Err(DrawExported::fail("not drawing"));
        };
        if i64::from(meta.w) != i64::from(bounds.w) || i64::from(meta.h) != i64::from(bounds.h) {
            log::warn!("draw export rejected: {}x{} is not the monitor size {}x{}", meta.w, meta.h, bounds.w, bounds.h);
            return Err(DrawExported::fail("not monitor size"));
        }
        if byte_len != meta.byte_len() {
            log::warn!("draw export size mismatch: {} bytes for {}x{}", byte_len, meta.w, meta.h);
            return Err(DrawExported::fail("size mismatch"));
        }
        self.draw.export_seq += 1;
        let seq = self.draw.export_seq;
        if meta.action == ExportAction::Copy {
            self.draw.latest_copy_seq = seq;
        }
        let (monitor_id, scale) = self.draw.session.as_ref().map_or((0, 1.0), |d| (d.monitor.id, d.monitor.scale));
        let save_target = (meta.action == ExportAction::Save).then(|| self.make_draw_save_target());
        Ok(DrawExportTicket { session, seq, meta, save_target, monitor_id, scale })
    }

    /// OS "다른 이름으로 저장…" 대화상자가 열림/닫힘 상태임을 기록한다.
    pub fn set_draw_dialog_open(&mut self, session: Option<u64>) {
        self.draw.dialog_open = session;
    }

    /// OS "다른 이름으로 저장…" 대화상자를 띄우기 직전, 판서 네이티브 정지 덮개와 `ZoomDraw` 동결 배경을 내려
    /// 저장 패널과 화면이 겹치거나 가려지지 않게 정리한다.
    pub fn hide_draw_covers_for_dialog(&mut self) {
        self.ports.overlay.hide_draw_cover();
        if let Some(s) = self.zoom.suspended.as_mut().filter(|s| s.backdrop_visible) {
            s.backdrop_visible = false;
            self.zoom.magnifier.hide_paused();
        }
    }

    /// 판서 "다른 이름으로 저장…" 대화상자용 기본 파일명·시작 폴더 후보·인코딩 옵션을 만든다(`capture::save_as_request`와 동일 규칙).
    pub fn make_draw_save_as_request(&self, ticket: &DrawExportTicket) -> DrawSaveAsRequest {
        let folder = self.resolve_capture_folder(false);
        let date_dir = self.current_date_dir();
        let scale = if ticket.scale.is_finite() && ticket.scale > 0.0 { ticket.scale } else { 1.0 };
        let mut opts = self.save_opts_for_scale(ink_domain::output::OutputProfile::Default, scale, scale > 0.0, false, false);
        let (target_w, target_h) = opts.target_size(ticket.meta.w, ticket.meta.h);
        if opts.format.max_dimension().is_some_and(|limit| target_w.max(target_h) > limit) {
            opts.format = ink_domain::output::ImageFormat::Png;
        }
        let template = self.settings.str("output.template").to_string();
        let mut t = self.ports.clock.local();
        t.n = self.peek_save_seq(&template, &t, &folder, date_dir.as_deref(), opts.format.ext());
        let stem = ink_domain::naming::render(&template, &t).unwrap_or_else(|_| "Shookshok".into());
        let file_name = format!("{stem}.{}", opts.format.ext());
        let designated_folder = if folder.trim().is_empty() { self.ports.files.default_folder() } else { folder };
        let candidates = ink_domain::output::save_as_dir_candidates(
            self.settings.str("capture.saveAsFolder"),
            self.settings.str("capture.saveAsBase"),
            self.settings.str("output.folder"),
            &designated_folder,
            date_dir.as_deref(),
        );
        DrawSaveAsRequest { file_name, candidates, opts }
    }

    fn make_draw_save_target(&mut self) -> DrawSaveTarget {
        let folder = self.settings.str("output.folder").to_string();
        let scale = self.draw.session.as_ref().map(|d| d.monitor.scale).unwrap_or(1.0);
        let opts = self.save_opts_for_scale(ink_domain::output::OutputProfile::Default, scale, scale > 0.0, false, false);
        let (mut t, spec) = self.reserve_save_target_with_ext(&folder, None, opts.format.ext());
        t.opts = opts;
        t.seq = Some(spec);
        t
    }

    /// 2단계(메인 스레드): 작업 스레드가 끝났을 때 더 새 복사가 앞서지 않았는지 확인한다.
    /// 세션·모니터 검증은 1단계에서 끝났다. 그 뒤에 판서가 닫혀도(Ctrl+C → 곧바로 Esc는 흔한 흐름)
    /// 사용자가 누른 복사·저장은 그대로 반영한다 — 예전 동기 경로도 끝내기보다 먼저 끝났다.
    /// 순번은 판서 세션이 바뀌어도 이어지므로(초기화하지 않음) 앞 세션의 늦은 복사가 새 복사를 덮지 못한다.
    pub fn draw_export_valid(&self, ticket: &DrawExportTicket) -> Result<(), &'static str> {
        if ticket.meta.action == ExportAction::Copy && ticket.seq < self.draw.latest_copy_seq {
            return Err("superseded");
        }
        Ok(())
    }

    /// 3단계(복사 반영 · 메인 스레드): OS 클립보드 등록 결과에 따라 썸네일과 결과/문제 섬을 알린다.
    pub fn complete_draw_export_copy(&mut self, ticket: &DrawExportTicket, thumb: (u32, u32, Vec<u8>), result: Result<(), String>) -> DrawExported {
        if let Err(e) = self.draw_export_valid(ticket) {
            return DrawExported::fail(e);
        }
        let thumb_url = self.ports.overlay.thumbnail(thumb.0, thumb.1, thumb.2);
        match result {
            Ok(()) => {
                self.track(
                    crate::ports::TelemetryEvent::activity("draw_exported", Some("draw"))
                        .prop("action", "copy"),
                );
                let mut ev = IslandEvent::new(IslandKind::Result, self.t("island.capture.copied"))
                    .variant("result")
                    .detail(self.t("island.capture.pasteHint"));
                ev.value = Some(format!("{}×{}", ticket.meta.w, ticket.meta.h));
                ev.thumb_url = thumb_url;
                self.island(ev);
                DrawExported { ok: true, name: None, error: None }
            }
            Err(e) => {
                let code = crate::capture::copy_error_code(&e);
                log::warn!("clipboard({code}): {e}");
                self.track_error("draw", code);
                self.island(IslandEvent::new(IslandKind::Problem, self.t("island.capture.copyError")));
                DrawExported::fail("clipboard")
            }
        }
    }

    /// 3단계(저장 반영 · 메인 스레드): 파일 쓰기 결과에 따라 썸네일과 결과/문제 섬을 알린다.
    pub fn complete_draw_export_save(&mut self, ticket: &DrawExportTicket, thumb: (u32, u32, Vec<u8>), result: Result<SavedFile, String>) -> DrawExported {
        if let Err(e) = self.draw_export_valid(ticket) {
            return DrawExported::fail(e);
        }
        if result.is_ok() {
            if let Some(spec) = ticket.save_target.as_ref().and_then(|t| t.seq.as_ref()) {
                if self.cap.save_day == spec.day() {
                    self.cap.save_seq = self.cap.save_seq.max(spec.start_n);
                }
            }
        }
        let thumb_url = self.ports.overlay.thumbnail(thumb.0, thumb.1, thumb.2);
        let mut ev = self.save_result_island(result);
        let ok = ev.kind == IslandKind::Result;
        let name = if ok { ev.detail.clone() } else { None };
        if ok {
            ev.thumb_url = thumb_url;
            self.track(
                crate::ports::TelemetryEvent::activity("draw_exported", Some("draw"))
                    .prop("action", "save"),
            );
        } else {
            self.track_error("draw", "save_failed");
        }
        self.island(ev);
        DrawExported { ok, name, error: (!ok).then(|| "save failed".to_string()) }
    }

    /// 3단계(다른 이름으로 저장 반영 · 메인 스레드): 순번·기억 폴더 갱신 + 썸네일/결과/권한 문제 섬을 알린다.
    pub fn complete_draw_export_save_as(&mut self, ticket: &DrawExportTicket, thumb: (u32, u32, Vec<u8>), result: Result<SavedFile, String>) -> DrawExported {
        if let Err(e) = self.draw_export_valid(ticket) {
            return DrawExported::fail(e);
        }
        let thumb_url = self.ports.overlay.thumbnail(thumb.0, thumb.1, thumb.2);
        match result {
            Ok(saved) => {
                let t = self.ports.clock.local();
                let day = (t.year, t.month, t.day);
                if self.cap.save_day != day {
                    self.cap.save_day = day;
                    self.cap.save_seq = 0;
                }
                self.cap.save_seq += 1;
                if let Some(parent) = crate::capture::parent_folder_of(&saved.path) {
                    self.remember_save_as_folder(Some(&parent));
                }
                let mut ev = self.save_result_island(Ok(saved));
                let name = ev.detail.clone();
                ev.thumb_url = thumb_url;
                self.track(
                    crate::ports::TelemetryEvent::activity("draw_exported", Some("draw"))
                        .prop("action", "save_as"),
                );
                self.island(ev);
                DrawExported { ok: true, name, error: None }
            }
            Err(e) => {
                log::warn!("draw save-as failed: {e}");
                let denied = e.starts_with(crate::ports::SAVE_ERR_PERMISSION);
                if denied {
                    self.remember_save_as_folder(None);
                }
                let key = match (denied, self.platform) {
                    (true, ink_domain::shortcuts::Platform::Mac) => "island.capture.saveDeniedMac",
                    (true, _) => "island.capture.saveDeniedWin",
                    (false, _) => "island.capture.saveError",
                };
                self.track_error("draw", "save_failed");
                self.island(IslandEvent::new(IslandKind::Problem, self.t(key)));
                DrawExported::fail("save failed")
            }
        }
    }

    /// 티켓 발급 전·외부 경로 오류에서도 복사/저장 문제 섬을 띄운다.
    pub fn notify_draw_export_error(&mut self, action: ExportAction, err: &str) -> DrawExported {
        match action {
            ExportAction::Copy => {
                log::warn!("clipboard: {err}");
                self.island(IslandEvent::new(IslandKind::Problem, self.t("island.capture.copyError")));
                DrawExported::fail("clipboard")
            }
            ExportAction::Save | ExportAction::SaveAs => {
                log::warn!("save failed: {err}");
                self.island(IslandEvent::new(IslandKind::Problem, self.t("island.capture.saveError")));
                DrawExported::fail("save failed")
            }
        }
    }

    /// 포트 기반 반영(동기/시험용): 준비된 픽셀을 서비스의 `Clipboard`/`FileSink` 포트로 내보낸다.
    pub fn finish_draw_export(&mut self, ticket: &DrawExportTicket, prepared: PreparedDrawExport) -> DrawExported {
        if let Err(e) = self.draw_export_valid(ticket) {
            return DrawExported::fail(e);
        }
        if prepared.meta.w != ticket.meta.w || prepared.meta.h != ticket.meta.h || prepared.bgra.len() != ticket.meta.byte_len() {
            return DrawExported::fail("size mismatch");
        }
        let thumb = (prepared.thumb_w, prepared.thumb_h, prepared.thumb_bgra);
        match ticket.meta.action {
            ExportAction::Copy => {
                let res = self.ports.clipboard.set_image(prepared.meta.w, prepared.meta.h, &prepared.bgra);
                self.complete_draw_export_copy(ticket, thumb, res)
            }
            ExportAction::Save => {
                let mut resolved_ticket = ticket.clone();
                let res = match resolved_ticket.save_target.as_mut() {
                    Some(target) => {
                        if target.seq.is_some() {
                            let (folder, date_dir) = (target.folder.clone(), target.date_dir.clone());
                            let files = &self.ports.files;
                            target.resolve_seq(|name| files.file_exists(&folder, date_dir.as_deref(), name));
                        }
                        self.ports.files.save_image(
                            &target.folder,
                            &target.stem,
                            prepared.meta.w,
                            prepared.meta.h,
                            &prepared.bgra,
                            &target.opts,
                            target.date_dir.as_deref(),
                        )
                    }
                    None => Err("missing save target".into()),
                };
                self.complete_draw_export_save(&resolved_ticket, thumb, res)
            }
            ExportAction::SaveAs => DrawExported::fail("save-as requires dialog"),
        }
    }

    /// 합성된 원본 바이트(배경 + 판서, base64 아님) → 클립보드 또는 저장 폴더(캡처 저장과 같은 이름 규칙).
    /// 확대 중이어도 늘 **모니터 전체**(물리 해상도 그대로)를 받는다 — 크기가 대상 모니터와 다르면 거절(사용자 결정 2026-11-26).
    pub fn draw_export(&mut self, meta: DrawExportMeta, px: Vec<u8>) -> DrawExported {
        let ticket = match self.begin_draw_export(meta, px.len()) {
            Ok(t) => t,
            Err(e) => return e,
        };
        let prepared = match prepare_draw_export(meta, px) {
            Ok(p) => p,
            Err(e) => return DrawExported::fail(e),
        };
        self.finish_draw_export(&ticket, prepared)
    }

    // ───────────── 섬 · 계측 ─────────────

    fn kept_hint(&self) -> Option<String> {
        let ds = self.draw.session.as_ref()?;
        if self.draw.restored || ds.restore_on_open || !matches!(ds.kept_compatible, KeptCompat::Same | KeptCompat::Rescaled) {
            return None;
        }
        let key = self.key_text("d-restore").or_else(|| self.key_text("restore"))?;
        Some(self.tf("island.draw.restoreHint", &[("key", &key)]))
    }

    pub(crate) fn emit_draw_island(&self) {
        let Some(ds) = self.draw.session.as_ref() else { return };
        let hint = self.kept_hint();
        self.island(draw_island_event_with(ds.board, &self.draw.look, hint.as_deref(), ds.zoom_linked, Some(ds.monitor.id), self.lang()));
    }

    /// 판서 섬 한 줄 갱신(색·도구·굵기·배율·쪽) + 안내 한 줄.
    pub fn draw_island(&mut self, patch: DrawIslandPatch) {
        let Mode::Draw { session, .. } = self.mode else { return };
        if patch.session.is_some_and(|s| s != session) {
            return;
        }
        self.draw.look.merge(&patch);
        self.emit_draw_island();
        if let Some(n) = patch.notice.as_deref().map(str::trim).filter(|n| !n.is_empty()) {
            let mut ev = IslandEvent::new(IslandKind::Info, n.chars().take(NOTICE_MAX_CHARS).collect::<String>());
            if patch.notice_action.as_deref() == Some("undo") {
                ev = ev.button(&self.t("island.action.undo"), "draw.undo", None);
            }
            self.island(ev);
        }
    }

    /// 섬 단추(`draw.acceptSuggestion` · `draw.undo`) → 지금 판서 오버레이의 엔진으로. 판서 중이 아니면 무시.
    pub fn draw_command(&mut self, command: &str) -> bool {
        let Mode::Draw { session, .. } = self.mode else { return false };
        if !DRAW_COMMANDS.contains(&command) {
            return false;
        }
        self.ports.notifier.draw_command(session, command);
        true
    }

    /// 펜 지연(M5) 한 줄을 로그에. 쓴 줄을 돌려준다.
    pub fn draw_pen_metrics(&mut self, sample: PenSample) -> Option<String> {
        let line = sample.log_line()?;
        log::info!("{line}");
        Some(line)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ink_domain::geometry::PhysRect;
    use serde_json::json;

    fn mon(id: u32, w: i32, h: i32, scale: f64) -> OverlayMonitor {
        OverlayMonitor { id, bounds: PhysRect::new(0, 0, w, h), work: PhysRect::new(0, 0, w, h), scale, primary: id == 0, frame_url: None }
    }

    fn kept(id: u32, w: u32, h: u32, scale: f64) -> KeptInk {
        KeptInk { monitor_id: id, layout_fingerprint: String::new(), phys_w: w, phys_h: h, scale, board: false, document: json!({}) }
    }

    #[test]
    fn 보관_판서는_같은_모니터_배율_다른_모니터를_가린다() {
        let m = mon(0, 1920, 1080, 1.0);
        assert_eq!(kept_compat(None, &m), KeptCompat::None);
        assert_eq!(kept_compat(Some(&kept(0, 1920, 1080, 1.0)), &m), KeptCompat::Same);
        // 배율만 바뀜(물리 크기 같음) · 같은 비율 해상도 바뀜
        assert_eq!(kept_compat(Some(&kept(0, 1920, 1080, 1.5)), &m), KeptCompat::Rescaled);
        assert_eq!(kept_compat(Some(&kept(0, 3840, 2160, 2.0)), &m), KeptCompat::Rescaled);
        // 같은 id라도 비율이 다르면 옮길 수 없다
        assert_eq!(kept_compat(Some(&kept(0, 1280, 1024, 1.0)), &m), KeptCompat::DifferentMonitor);
        assert_eq!(kept_compat(Some(&kept(1, 1920, 1080, 1.0)), &m), KeptCompat::DifferentMonitor);
        assert_eq!(kept_compat(Some(&kept(0, 0, 0, 1.0)), &m), KeptCompat::DifferentMonitor);
    }

    #[test]
    fn 항목_수는_쪽마다_더하고_모양이_틀리면_0() {
        let doc = json!({ "pages": [ { "items": [{}, {}] }, { "items": [{}] }, {} ] });
        assert_eq!(ink_items(&doc), 3);
        assert_eq!(ink_items(&json!({ "items": [{}] })), 1);
        assert_eq!(ink_items(&json!({ "pages": [] })), 0);
        assert_eq!(ink_items(&json!(null)), 0);
        assert_eq!(ink_items(&json!({ "pages": "x" })), 0);
    }

    #[test]
    fn 내보내기_머리글을_읽고_틀리면_거절() {
        let headers = |pairs: &'static [(&'static str, &'static str)]| move |k: &str| pairs.iter().find(|(n, _)| *n == k).map(|(_, v)| v.to_string());
        let m = DrawExportMeta::parse(headers(&[("x-ink-action", "copy"), ("x-ink-w", "1920"), ("x-ink-h", " 1080 ")])).unwrap();
        assert_eq!(m, DrawExportMeta { action: ExportAction::Copy, w: 1920, h: 1080, session: None, bgra: false, ticket: None });
        assert_eq!(m.byte_len(), 1920 * 1080 * 4);
        let m = DrawExportMeta::parse(headers(&[("x-ink-action", "save"), ("x-ink-w", "2"), ("x-ink-h", "3"), ("x-ink-session", "7"), ("x-ink-format", "bgra"), ("x-ink-ticket", "42")])).unwrap();
        assert_eq!((m.action, m.session, m.bgra, m.ticket), (ExportAction::Save, Some(7), true, Some(42)));
        assert!(DrawExportMeta::parse(headers(&[("x-ink-action", "saveAs"), ("x-ink-w", "2"), ("x-ink-h", "3")])).is_ok());
        assert!(DrawExportMeta::parse(headers(&[("x-ink-action", "print"), ("x-ink-w", "2"), ("x-ink-h", "3")])).is_err());
        assert!(DrawExportMeta::parse(headers(&[("x-ink-action", "copy"), ("x-ink-w", "0"), ("x-ink-h", "3")])).is_err());
        assert!(DrawExportMeta::parse(headers(&[("x-ink-action", "copy"), ("x-ink-w", "99999"), ("x-ink-h", "3")])).is_err());
        assert!(DrawExportMeta::parse(headers(&[("x-ink-action", "copy"), ("x-ink-h", "3")])).is_err());
        assert!(DrawExportMeta::parse(headers(&[("x-ink-action", "copy"), ("x-ink-w", "2"), ("x-ink-h", "3"), ("x-ink-format", "argb")])).is_err());
        assert!(DrawExportMeta::parse(headers(&[("x-ink-action", "copy"), ("x-ink-w", "2"), ("x-ink-h", "3"), ("x-ink-session", "x")])).is_err());
    }

    #[test]
    fn rgba는_bgra로_빨강_파랑만_바꾼다() {
        let mut px = vec![1, 2, 3, 4, 10, 20, 30, 40];
        rgba_to_bgra(&mut px);
        assert_eq!(px, vec![3, 2, 1, 4, 30, 20, 10, 40]);
    }

    #[test]
    fn 펜_지연_한_줄과_이상한_값_거르기() {
        let s = PenSample { n: 240, p50: 8.24, p95: 14.6, max: 31.0, ..Default::default() };
        assert_eq!(s.log_line().as_deref(), Some("pen latency n=240 p50=8.2 p95=14.6 max=31.0 ms"));
        assert_eq!(PenSample { n: 0, ..s }.log_line(), None);
        assert_eq!(PenSample { p95: f64::NAN, ..s }.log_line(), None);
        assert_eq!(PenSample { max: -1.0, ..s }.log_line(), None);

        // 50ms 초과 스파이크가 있으면 over50/max#/kind 진단 꼬리를 붙인다(camelCase JSON 역직렬화 포함).
        let spike: PenSample = serde_json::from_value(json!({
            "n": 2909,
            "p50": 4.5,
            "p95": 8.3,
            "max": 209.2,
            "over50": 1,
            "maxIndex": 1204,
            "maxKind": "down"
        }))
        .unwrap();
        assert_eq!(
            spike.log_line().as_deref(),
            Some("pen latency n=2909 p50=4.5 p95=8.3 max=209.2 ms (over50=1 max#=1204 kind=down)")
        );
    }

    #[test]
    fn 진입_계측_한_줄() {
        assert_eq!(entry_line(false, 92.4, 41.2, 3.4, Some(12.6)), "mode enter draw [92 ms] (capture 41, show 3, ui paint 13)");
        assert_eq!(entry_line(true, 30.0, 0.0, 2.0, None), "mode enter board [30 ms] (capture 0, show 2)");
        // 출처: 확대 이어받기(5.3)·결과 섬 [판서로](3e-handoff) — 키 진입 줄은 예전 그대로
        assert_eq!(entry_line_from(DrawSource::Key, 2.0, false, 92.4, 41.2, 3.4, None), "mode enter draw [92 ms] (capture 41, show 3)");
        assert_eq!(
            entry_line_from(DrawSource::Zoom { hide_ms: 17.6, reused: false }, 2.5, false, 61.0, 35.2, 3.0, Some(5.0)),
            "mode enter draw [61 ms] (from zoom, scale 2.5, hide 18, capture 35, show 3, ui paint 5)"
        );
        assert_eq!(
            entry_line_from(DrawSource::Capture { reused: true }, 4.22, false, 12.0, 0.01, 3.0, Some(6.0)),
            "mode enter draw [12 ms] (from capture, scale 4.22, frame reused, capture 0, show 3, ui paint 6)"
        );
        assert_eq!(entry_line_from(DrawSource::Capture { reused: false }, 1.0, false, 80.0, 40.0, 3.0, None), "mode enter draw [80 ms] (from capture, scale 1, capture 40, show 3)");
    }

    #[test]
    fn 판서_섬은_색_도구_굵기_배율_칠판은_바탕과_쪽() {
        let mut look = Look::default();
        let ev = draw_island_event(false, &look, Some("Ctrl+Shift+R 방금 그리기"), Lang::Ko);
        assert_eq!((ev.kind, ev.text.as_str(), ev.variant.as_deref(), ev.mode.as_deref()), (IslandKind::Mode, "그리기 · 펜", Some("draw"), Some("draw")));
        assert_eq!((ev.pen_color.as_deref(), ev.pen_width.as_deref(), ev.value.as_deref()), (Some("R"), Some("4px"), None));
        assert_eq!(ev.detail.as_deref(), Some("Ctrl+Shift+R 방금 그리기"));

        look.merge(&DrawIslandPatch { color: Some("B".into()), tool: Some("marker".into()), width_px: Some(99.0), zoom: Some(1.75), ..Default::default() });
        let ev = draw_island_event(false, &look, None, Lang::Ko);
        assert_eq!((ev.text.as_str(), ev.pen_color.as_deref(), ev.pen_width.as_deref(), ev.value.as_deref()), ("그리기 · 형광펜", Some("B"), Some("30px"), Some("×1.75")));
        let ev_en = draw_island_event(false, &look, None, Lang::En);
        assert_eq!(ev_en.text.as_str(), "Draw · Highlighter");
        // 모르는 값은 버린다
        look.merge(&DrawIslandPatch { color: Some("pink".into()), tool: Some("laser".into()), zoom: Some(2.0), ..Default::default() });
        let ev = draw_island_event(false, &look, None, Lang::Ko);
        assert_eq!((ev.text.as_str(), ev.pen_color.as_deref(), ev.value.as_deref()), ("그리기 · 형광펜", Some("B"), Some("×2.0")));

        let mut board = Look { background: "white".into(), ..Look::default() };
        let ev = draw_island_event(true, &board, None, Lang::Ko);
        assert_eq!((ev.text.as_str(), ev.variant.as_deref(), ev.value.as_deref(), ev.mode.as_deref()), ("칠판 · 도트 화이트", Some("board"), Some("1 / 1"), Some("board")));
        let ev_en = draw_island_event(true, &board, None, Lang::En);
        assert_eq!(ev_en.text.as_str(), "Board · Dot White");
        board.merge(&DrawIslandPatch { background: Some("black".into()), pen_hex: Some("#93c5fd".into()), page_index: Some(5), page_count: Some(3), ..Default::default() });
        let ev = draw_island_event(true, &board, None, Lang::Ko);
        assert_eq!((ev.text.as_str(), ev.value.as_deref(), ev.pen_hex.as_deref()), ("칠판 · 블랙 슬레이트", Some("3 / 3"), Some("#93C5FD")));
        board.merge(&DrawIslandPatch { background: Some("green-chalk".into()), ..Default::default() });
        let ev = draw_island_event(true, &board, None, Lang::Ko);
        assert_eq!((ev.text.as_str(), ev.pen_hex.as_deref()), ("칠판 · 초록 칠판", Some("#FCA5A5")));
        // 판서(Alt+1) 중 W = 흰 칠판 바탕 — 섬은 칠판 모양, 모드 이름은 그대로 draw
        let w = Look { background: "white".into(), ..Look::default() };
        let ev = draw_island_event(false, &w, None, Lang::Ko);
        assert_eq!((ev.text.as_str(), ev.mode.as_deref()), ("칠판 · 도트 화이트", Some("draw")));
    }

    #[test]
    fn 판서_세션과_보관_판서는_camel_case() {
        let ds = DrawSession {
            session: 3,
            board: false,
            monitor: mon(0, 1920, 1080, 1.0),
            layout_fingerprint: "0,0,1920,1080@100".into(),
            initial_view: DrawViewTransform::default(),
            restore_on_open: true,
            resume_on_open: false,
            has_kept: true,
            kept_compatible: KeptCompat::DifferentMonitor,
            cursor: ink_domain::geometry::PhysPoint { x: 5, y: 6 },
            zoom_linked: false,
            defer_right_click_up: false,
            board_template: "green-chalk".into(),
            auto_ink_color: true,
            initial_draw_color: "R".into(),
            initial_action: None,
        };
        let v = serde_json::to_value(&ds).unwrap();
        assert_eq!(v["layoutFingerprint"], "0,0,1920,1080@100");
        assert_eq!(v["initialView"], json!({ "s": 1.0, "tx": 0.0, "ty": 0.0 }));
        assert_eq!((v["restoreOnOpen"].clone(), v["hasKept"].clone(), v["keptCompatible"].clone()), (json!(true), json!(true), json!("differentMonitor")));
        assert_eq!((v["boardTemplate"].clone(), v["autoInkColor"].clone(), v["initialDrawColor"].clone()), (json!("green-chalk"), json!(true), json!("R")));
        assert_eq!(v["monitor"]["bounds"]["w"], 1920);
        let k = serde_json::to_value(kept(1, 10, 20, 1.5)).unwrap();
        assert_eq!(k, json!({ "monitorId": 1, "layoutFingerprint": "", "physW": 10, "physH": 20, "scale": 1.5, "board": false, "document": {} }));
        // UI가 KeptInk 전체를 보내도 document만 쓴다
        let f: DrawFinish = serde_json::from_value(json!({ "session": 2, "keep": true, "kept": { "monitorId": 9, "document": { "items": [1] } } })).unwrap();
        assert_eq!((f.session, f.keep, ink_items(&f.kept.unwrap().document)), (2, true, 1));
        let p: DrawIslandPatch = serde_json::from_value(json!({ "color": "G", "penHex": "#6EE7B7", "widthPx": 6, "pageCount": 2 })).unwrap();
        assert_eq!((p.color.as_deref(), p.pen_hex.as_deref(), p.width_px, p.page_count), (Some("G"), Some("#6EE7B7"), Some(6.0), Some(2)));
    }

    #[test]
    fn 확장_16색과_라임_칠판_대비색은_프런트_계약과_일치한다() {
        assert_eq!(INK_COLORS.len(), 16);
        assert_eq!(fallback_board_pen_hex("L", "white-dot"), "#4D7C0F");
        assert_eq!(fallback_board_pen_hex("NV", "white-dot"), "#1E3A8A");
        assert_eq!(fallback_board_pen_hex("NV", "black-slate"), "#93C5FD");
        assert_eq!(fallback_board_pen_hex("LY", "paper-grid"), "#B45309");
        assert_eq!(fallback_board_pen_hex("LY", "green-chalk"), "#FEF08A");
        assert_eq!(fallback_board_pen_hex("SB", "white-frame"), "#0369A1");
        assert_eq!(fallback_board_pen_hex("SB", "black-dot"), "#7DD3FC");
    }

    #[test]
    fn rgba_to_bgra는_워드_단위_채널_스왑에서도_정확히_일치한다() {
        let mut buf = vec![11u8, 22, 33, 44, 55, 66, 77, 88, 99];
        rgba_to_bgra(&mut buf);
        assert_eq!(buf, vec![33, 22, 11, 44, 77, 66, 55, 88, 99]);
    }
}
