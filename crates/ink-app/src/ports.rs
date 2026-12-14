//! 포트 — 어댑터(Windows·맥·가짜·Tauri)가 채운다. 판정은 하지 않고 사실만 돌려준다.

use crate::state::{InkState, IslandEvent, OverlaySession};
use ink_domain::geometry::{MonitorLayout, PhysPoint};
use ink_domain::i18n::{tr, Lang};
use ink_domain::shortcuts::LiveBinding;
use ink_domain::snapshot::RawWindow;
pub use ink_domain::zoom_pointer::ZoomInputGate;
use serde::Serialize;
use serde_json::Value;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HotkeyError {
    /// 운영체제가 거절 — 다른 앱이 먼저 등록함
    Taken,
    Unsupported,
    Other(String),
}

impl HotkeyError {
    pub fn message(&self, lang: Lang) -> String {
        match self {
            Self::Taken => tr(lang, "error.hotkey.taken"),
            Self::Unsupported => tr(lang, "error.hotkey.unsupported"),
            Self::Other(s) => s.clone(),
        }
    }
}

impl std::fmt::Display for HotkeyError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message(Lang::Ko))
    }
}

impl std::error::Error for HotkeyError {}

/// 전역 단축키(03 §3 `HotkeyRegistry`). 눌림은 어댑터가 `InkService::on_hotkey(slot)`로 넘긴다.
pub trait HotkeyRegistry: Send {
    /// `accelerator` = `shortcuts::to_accelerator` 결과. `slot`은 눌렸을 때 돌려줄 칸 ID.
    fn register(&mut self, slot: &str, accelerator: &str) -> Result<(), HotkeyError>;
    fn unregister(&mut self, accelerator: &str);
}

/// 이 PC 사정(03 §3 `ProcessProbe` + PowerToys 설정 읽기). 창 제목은 보지 않는다.
pub trait SystemProbe: Send {
    /// 실행 중인 프로세스의 실행 파일 이름(소문자).
    fn running_apps(&self) -> Vec<String>;
    /// 다른 앱 설정 파일에서 읽은, 지금 잡혀 있는 전역 키(저수준 훅이라 등록 시험으로 안 보이는 것).
    /// 그 앱이 실행 중이 아니면 `Some(빈 목록)`, 읽을 수 없으면 `None`.
    fn live_bindings(&self) -> Option<Vec<LiveBinding>>;
    /// 이미 조회한 실행 중인 프로세스 목록을 재사용해 live_bindings를 읽는다.
    fn live_bindings_with(&self, _running_apps: &[String]) -> Option<Vec<LiveBinding>> {
        self.live_bindings()
    }
    /// UAC·잠금 화면 같은 보안 데스크톱이 앞에 있음(R-SYS-3: 단축키를 조용히 무시).
    fn secure_desktop(&self) -> bool {
        false
    }
    /// 지금 활성(전경) 창 핸들 — `Shift+F2`·F2 두 번(R-WIN-2).
    fn foreground_window(&self) -> Option<u64> {
        None
    }
    /// 맥 권한 `(화면 기록, 손쉬운 사용)`(M10, 묻지 않고 확인만). 권한 개념이 없는 플랫폼은 None.
    fn permissions(&self) -> Option<(bool, bool)> {
        None
    }
    /// 연결된 키보드와 macOS 표준 기능 키 설정(읽기 전용, 추가 권한 없음).
    fn keyboard_env(&self) -> ink_domain::shortcuts::KeyboardEnv {
        ink_domain::shortcuts::KeyboardEnv::default()
    }
    /// 이미 조회한 실행 중인 프로세스 목록을 재사용해 키보드 환경을 읽는다.
    fn keyboard_env_with(&self, _running_apps: &[String]) -> ink_domain::shortcuts::KeyboardEnv {
        self.keyboard_env()
    }
}

/// 이 PC 사정을 다시 모을 범위. `Full`이 `Permissions`를 포함한다(요청을 합칠 때 큰 쪽이 남는다).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum EnvRefresh {
    /// OS 권한·마이크·키보드만(권한 점검 화면의 주기 확인)
    Permissions,
    /// 실행 중인 앱·다른 앱의 전역 키까지(설정 창·트레이·마법사를 열 때)
    Full,
}

/// 서비스 잠금과 UI 스레드 밖에서 모은 이 PC 사정. 서비스는 `apply_*`로 반영만 하고 운영체제에 묻지 않는다.
/// OS 권한 조회는 다른 프로세스(camsvc·tccd 등)를 거치므로 UI 스레드에서 부르면 창 전체가 멈출 수 있다.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct EnvSnapshot {
    /// 맥 `(화면 기록, 손쉬운 사용)`. 권한 개념이 없는 플랫폼은 None
    pub permissions: Option<(bool, bool)>,
    /// 마이크 권한. None = 이번에는 읽지 않음(전에 읽은 값을 그대로 둔다)
    pub mic: Option<MicAccess>,
    pub keyboard: ink_domain::shortcuts::KeyboardEnv,
    /// `Full`일 때만: 실행 중인 앱(소문자 실행 파일 이름)과 다른 앱 설정 파일의 전역 키
    pub apps: Option<(Vec<String>, Option<Vec<LiveBinding>>)>,
}

impl EnvSnapshot {
    /// 탐지 포트로 모은다. 마이크는 읽지 않는다(어댑터가 시간 제한을 두고 따로 채운다).
    pub fn collect(probe: &dyn SystemProbe, scope: EnvRefresh) -> Self {
        let permissions = probe.permissions();
        match scope {
            EnvRefresh::Permissions => Self { permissions, mic: None, keyboard: probe.keyboard_env(), apps: None },
            EnvRefresh::Full => {
                let running = probe.running_apps();
                let live = probe.live_bindings_with(&running);
                let keyboard = probe.keyboard_env_with(&running);
                Self { permissions, mic: None, keyboard, apps: Some((running, live)) }
            }
        }
    }
}

/// 잠금 밖 탐지 일꾼에게 다시 모으기를 부탁한다. 결과는 어댑터가 `InkService::apply_*`로 돌려준다.
/// 서비스 잠금을 쥔 채 불려도 되도록, 구현은 기다리지 않고 바로 돌아와야 한다.
pub trait EnvRefresher: Send {
    fn request(&self, scope: EnvRefresh);
}

/// 일꾼이 없는 곳(시험·초기화 전): 아무것도 하지 않는다.
pub struct NoEnvRefresher;

impl EnvRefresher for NoEnvRefresher {
    fn request(&self, _scope: EnvRefresh) {}
}

/// 모니터별 정지 이미지 한 장. `bgra` = 헤더 없는 BGRA(위→아래, 물리 px). 여러 곳(정지 화면 창·
/// `ink://frame/…`·자르기)이 복사 없이 함께 쓰도록 `Arc`. base64로 바꾸지 않는다(03 §4 프레임 전송).
#[derive(Clone, Debug)]
pub struct Frame {
    pub monitor_id: u32,
    pub width: u32,
    pub height: u32,
    pub bgra: std::sync::Arc<Vec<u8>>,
}

/// `ScreenSource::capture` 오류가 이 말로 시작하면 운영체제 권한이 없다는 뜻(맥 화면 기록, M10).
/// 서비스는 "화면을 가져오지 못했어요" 대신 권한 안내를 띄운다.
pub const NO_SCREEN_PERMISSION: &str = "permission:screen-recording";

/// `MonitorProbe::prepare_scroll_target` 오류가 이 말로 시작하면 입력 보내기 권한(맥 손쉬운 사용)이 없다는 뜻.
pub const NO_ACCESSIBILITY_PERMISSION: &str = "permission:accessibility";

/// 정지 캡처(03 §3 `ScreenSource`).
pub trait ScreenSource: Send {
    fn capture(&mut self, layout: &MonitorLayout) -> Result<Vec<Frame>, String>;
    /// 지정한 모니터 안의 물리 사각형 하나만 찍어 불투명 BGRA로 돌려준다(스크롤 캡처용).
    /// 기본 구현은 해당 모니터 전체를 찍은 뒤 잘라 내며, 플랫폼 어댑터가 영역 단위 캡처로 최적화할 수 있다.
    fn capture_region(&mut self, monitor: &ink_domain::geometry::Monitor, rect: ink_domain::geometry::PhysRect) -> Result<Vec<u8>, String> {
        let frames = self.capture(&MonitorLayout::new(vec![monitor.clone()]))?;
        self.clear_cached_frames();
        let frame = frames.into_iter().find(|f| f.monitor_id == monitor.id).ok_or_else(|| "monitor frame missing".to_string())?;
        let (_, _, pixels) = ink_domain::image::crop(
            &[ink_domain::image::FrameRef { bounds: monitor.bounds, w: frame.width, h: frame.height, bgra: &frame.bgra }],
            rect,
        );
        Ok(pixels)
    }
    /// 같은 순간의 커서 모양(` 키·"커서도 찍기"로 결과에 합성).
    fn cursor_sprite(&mut self) -> Option<ink_domain::image::CursorSprite> {
        None
    }
    /// 비오버레이 즉시 캡처 뒤 OS 정지 프레임 캐시(macOS CGImage 등)를 비운다.
    fn clear_cached_frames(&mut self) {}
    /// F2 고르기 중 커서 아래 창이 정해졌다 — 창 캡처 준비(item·pool·session)를 미리 해 둔다. `None` = 준비한 것 버리기.
    fn prepare_window(&mut self, _window: Option<u64>) {}
    /// F2 창 단독 캡처(가려진 부분 포함). 첫 프레임 시간 제한·보호 화면 판정(`windowshot::after_primary`)은 어댑터가 한다.
    /// 보호 화면이면 `WINDOW_PROTECTED`로 시작하는 오류. 그 밖의 실패·검정은 서비스가 정지 스냅숏 자르기로 대체한다.
    fn capture_window(&mut self, _window: u64, _bounds: ink_domain::geometry::PhysRect) -> Result<WindowShot, String> {
        Err("window capture not supported".into())
    }
}

/// Z 순서 창 목록(03 §3 `WindowCatalog`). 창 제목은 읽지 않는다. 캡처와 나란히 찍도록 `Sync`.
pub trait WindowCatalog: Send + Sync {
    fn windows(&self) -> Vec<RawWindow>;
    /// H 근거: 그 창의 보이는 자식 창 사각형(깊이 4, 물리 px). 다른 앱에 메시지를 보내지 않는 질의만.
    fn children(&self, _window: u64) -> Vec<ink_domain::geometry::PhysRect> {
        Vec::new()
    }
    /// v3: 우리 앱 창 역할·실체 경계 스냅숏(없으면 빈 스냅숏 → 기존 `own_pid` 배제와 동일).
    fn surfaces(&self) -> ink_domain::snapshot::SurfaceSnapshot {
        ink_domain::snapshot::SurfaceSnapshot::default()
    }
    /// v3: 우리 앱 창 비식별 DOM 구조 스냅숏(`expected_frame` 크기 불일치 시 빈 목록 반환).
    fn self_dom(&self, _window: u64, _expected_frame: ink_domain::geometry::PhysRect) -> Vec<ink_domain::snapshot::SelfDomNode> {
        Vec::new()
    }
}

/// 모니터 배치·배율·커서(03 §3 `MonitorProbe`).
pub trait MonitorProbe: Send {
    fn layout(&self) -> MonitorLayout;
    fn cursor(&self) -> PhysPoint;
    /// WASD 1 px 이동(S07).
    fn set_cursor(&self, _p: PhysPoint) {}
    /// 스크롤 캡처 시작 직전: 포인터 아래 최상위 창이 스크롤 대상이 될 수 있는지 보고, 필요하면 앞으로 가져온다.
    /// 우리 앱 창·작업 표시줄·바탕 화면이면 오류. 권한이 없으면 `NO_ACCESSIBILITY_PERMISSION`으로 시작하는 오류.
    fn prepare_scroll_target(&self) -> Result<(), String> {
        Err("scrolling capture not supported".into())
    }
    /// 준비 당시 기대 포인터 좌표를 확인한 뒤 스크롤 대상을 준비한다.
    fn prepare_scroll_target_at(&self, expected_cursor: PhysPoint, slop: u32) -> Result<(), String> {
        let cur = self.cursor();
        if cur.x.abs_diff(expected_cursor.x) > slop || cur.y.abs_diff(expected_cursor.y) > slop {
            return Err("pointer moved before scroll prepare".into());
        }
        self.prepare_scroll_target()
    }
    /// 현재 포인터 아래 콘텐츠를 한 단계 아래로 스크롤한다.
    /// `Ok(false)` = 이번 단계는 잠시 건너뜀(보조 키를 누르고 있음 등) — 다음 단계에서 다시 시도한다.
    fn scroll_down(&self) -> Result<bool, String> {
        Err("scrolling capture not supported".into())
    }
    /// 휠 전송 직전에 기대 포인터 좌표를 다시 대조하고 이동했으면 건너뛴다(`Ok(false)`).
    fn scroll_down_at(&self, expected_cursor: PhysPoint, slop: u32) -> Result<bool, String> {
        let cur = self.cursor();
        if cur.x.abs_diff(expected_cursor.x) > slop || cur.y.abs_diff(expected_cursor.y) > slop {
            return Ok(false);
        }
        self.scroll_down()
    }
    /// 휠 한 칸(`scroll_down`)의 예상 세로 이동량(물리 px).
    /// 고정 픽셀 델타를 보내는 플랫폼(macOS: 72 pt × 배율)만 힌트를 제공하고, 그 밖은 `None`(전수 탐색).
    fn scroll_step_px(&self, _monitor: &ink_domain::geometry::Monitor) -> Option<u32> {
        None
    }
    /// Alt를 누르고 있는지(드래그 자석 끔).
    fn alt_down(&self) -> bool {
        false
    }
}

/// A 근거(UIA): 창 하나의 하위 트리를 일꾼 스레드에서 색인해 두고, 커서 질의는 메모리에서만(08 §4.1-3, D17·D18).
pub trait ElementSource: Send {
    /// 색인을 부탁(이미 있거나 진행 중이면 무시). 끝나면 어댑터가 서비스의 `on_elements_ready`를 부른다.
    fn request(&self, window: u64, exe: &str);
    /// 색인에서 그 점을 담는 요소(없으면 빈 목록 — 아직 색인 중이어도 기다리지 않는다).
    fn elements_at(&self, window: u64, p: PhysPoint) -> Vec<ink_domain::recog::ElementCand>;
    /// 그 창 색인의 모든 사각형(드래그 자석 후보).
    fn rects(&self, window: u64) -> Vec<ink_domain::geometry::PhysRect> {
        self.elements(window).into_iter().map(|e| e.rect).collect()
    }
    /// 그 창 색인 전부(시험 사례 뜨기). 색인 전이면 빈 목록.
    fn elements(&self, _window: u64) -> Vec<ink_domain::recog::ElementCand> {
        Vec::new()
    }
    /// 모드가 끝나면 색인을 버린다(창이 바뀌었을 수 있음).
    fn clear(&self);
}

/// V 근거(정지 이미지에서 사각형 찾기). 좌표는 가상 화면 물리 px.
pub trait VisionSource: Send {
    /// 모니터 이미지 전처리를 시작(배경). 커서 모니터부터.
    fn prepare(&mut self, frames: &[Frame], layout: &MonitorLayout, cursor: PhysPoint);
    fn query(&self, _p: PhysPoint) -> Vec<ink_domain::recog::VisionCand> {
        Vec::new()
    }
    /// 경계 지지율(전처리 전이면 None).
    fn support(&self, _r: ink_domain::geometry::PhysRect) -> Option<f32> {
        None
    }
    /// ±3 px 경계 맞춤.
    fn snap(&self, r: ink_domain::geometry::PhysRect) -> ink_domain::geometry::PhysRect {
        r
    }
    /// 드래그 자석용 근처 곧은 경계(세로 x들, 가로 y들).
    fn edges_near(&self, _p: PhysPoint) -> (Vec<i32>, Vec<i32>) {
        (Vec::new(), Vec::new())
    }
    /// 가림 인지판(R2-CAP-2): 앞 창(`occluders`) 경계 ±2 px에 붙은 V 후보는 뺀다. 기본 = 가림 모름.
    fn query_occluded(&self, p: PhysPoint, _occluders: &[ink_domain::geometry::PhysRect]) -> Vec<ink_domain::recog::VisionCand> {
        self.query(p)
    }
    /// 가림 인지판 + 창 힌트(`window`) 기반 XY-Cut 분할 포함 V 후보 탐색.
    fn query_in_window_occluded(
        &self,
        p: PhysPoint,
        _window: Option<ink_domain::geometry::PhysRect>,
        occluders: &[ink_domain::geometry::PhysRect],
    ) -> Vec<ink_domain::recog::VisionCand> {
        self.query_occluded(p, occluders)
    }
    /// 가림 인지판 지지율 — 앞 창 경계에 붙은 변은 지지로 치지 않는다.
    fn support_occluded(&self, r: ink_domain::geometry::PhysRect, _occluders: &[ink_domain::geometry::PhysRect]) -> Option<f32> {
        self.support(r)
    }
    /// 가림 인지판 경계 맞춤 — 앞 창 경계로 끌려가지 않는다.
    fn snap_occluded(&self, r: ink_domain::geometry::PhysRect, _occluders: &[ink_domain::geometry::PhysRect]) -> ink_domain::geometry::PhysRect {
        self.snap(r)
    }
    /// 그림 요소의 실제 가장자리 다시 재기(R2-CAP-3: 여백·그림자·둥근 모서리). 기본 = 그대로.
    fn refine_image(&self, r: ink_domain::geometry::PhysRect) -> ink_domain::geometry::PhysRect {
        r
    }
    fn clear(&mut self);
}

/// 비어 있는 V — 엔진이 없거나 끈 경우.
pub struct NoVision;

impl VisionSource for NoVision {
    fn prepare(&mut self, _frames: &[Frame], _layout: &MonitorLayout, _cursor: PhysPoint) {}
    fn clear(&mut self) {}
}

/// 캡처 핀(R-CAP-29) 및 전역 화면 고정 콘텐츠 종류.
#[derive(Clone, Debug)]
pub enum PinOpenKind {
    Image {
        w: u32,
        h: u32,
        bgra: std::sync::Arc<Vec<u8>>,
        has_alpha: bool,
        /// 워커 스레드가 미리 인코딩한 PNG(투명 이미지 전용 — UI 스레드 `serve` 블로킹 0)
        encoded_png: Option<std::sync::Arc<Vec<u8>>>,
    },
    Color {
        color: ink_domain::pin::ParsedColor,
    },
    Text {
        display: String,
        truncated_lines: u32,
        truncated_chars: bool,
        await_fit: bool,
    },
}

/// 핀 창 생성 명세(`InkService` → `PinHost`).
#[derive(Clone, Debug)]
pub struct PinOpenSpec {
    pub kind: PinOpenKind,
    pub rect: ink_domain::geometry::PhysRect,
    pub base_logical: (f64, f64),
    pub zoom: u32,
    pub show_immediately: bool,
    pub target_monitor_id: u32,
    pub target_scale: f64,
    pub anchor_cursor: ink_domain::geometry::PhysPoint,
    pub theme_id: String,
    pub image_frame: String,
    pub layout_rev: u64,
}

/// 전역 `pin` 단축키(메인 스레드) → 비동기 클립보드 읽기 워커 티켓.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PinReadTicket {
    pub seq: u64,
    pub epoch: u64,
    pub cursor: ink_domain::geometry::PhysPoint,
    pub target_monitor_id: u32,
    pub target_scale_milli: u32,
    pub pressed: std::time::Instant,
}

/// 클립보드 워커가 읽어 메인 스레드로 돌려주는 분류 결과.
#[derive(Clone, Debug)]
pub enum ClipboardPinRead {
    Image {
        w: u32,
        h: u32,
        bgra: std::sync::Arc<Vec<u8>>,
        has_alpha: bool,
        encoded_png: Option<std::sync::Arc<Vec<u8>>>,
    },
    Color(ink_domain::pin::ParsedColor),
    Text {
        full: String,
        display: String,
        truncated_lines: u32,
        truncated_chars: bool,
    },
    Empty,
    UnsupportedFile,
    RemoteFile,
    Concealed,
    AccessDenied,
    TooLarge,
    TimedOut,
    Error(String),
}

/// 캡처 핀(R-CAP-29) · 전역 화면 고정(pin/pinToggle): 창·확대·끌기·투명도는 어댑터,
/// 상태 원본(`visible`·목록·그림)은 서비스가 쥔다. 그림은 Arc라 복사 없이 함께 쓴다.
pub trait PinHost: Send {
    /// `spec.rect`(가상 화면 물리 px)에 핀 창을 만든다.
    fn open(&mut self, id: u64, spec: PinOpenSpec) -> Result<(), String>;
    fn close(&mut self, id: u64);
    /// 지정 핀들의 표시 상태(`visible`)를 일괄 전환한다(포커스 비탈취).
    fn set_visible(&mut self, ids: &[u64], visible: bool);
    /// 현재 화면에 보이는 핀들의 실제 창 원점(물리 px) — 캐스케이드 겹침 회피용.
    fn visible_origins(&self) -> Vec<ink_domain::geometry::PhysPoint> {
        Vec::new()
    }
    /// 모니터 분리/숨김 해제 뒤 화면 밖으로 나간 핀을 가장 가까운 모니터 work 안으로 구조한다.
    fn rescue(&mut self, _layout: &MonitorLayout) {}
    /// 텍스트 핀 실측 크기 반영 후 배치·표시한다(보류 중이면 배치만; `provisional = true`면 800ms 임시 배치).
    fn apply_fit(&mut self, _id: u64, _rect: ink_domain::geometry::PhysRect, _base_logical: (f64, f64), _show: bool, _provisional: bool) {}
    /// 테마·프레임 변경 후 현재 위치·배율을 유지한 채 새 논리 크기로 제자리 리플로우한다.
    fn apply_reflow(&mut self, _id: u64, _rect: ink_domain::geometry::PhysRect, _base_logical: (f64, f64), _layout_rev: u64) {}
    /// 8방향 드래그 리사이즈 또는 100% 크기 원복 후 핀 창 크기·위치를 반영한다.
    fn apply_resize(&mut self, _id: u64, _rect: ink_domain::geometry::PhysRect, _base_logical: (f64, f64), _zoom: u32) {}
    /// 설정 변경으로 배정 테마/이미지 프레임이 바뀐 열린 핀 창에 실시간 스타일을 반영한다.
    fn update_style(&mut self, _updates: &[(u64, String, String, u64)]) {}
    /// 텍스트 핀 본문 편집 뒤 표시 텍스트·절단 상태를 핀 저장소에 동기화한다.
    fn update_text(&mut self, _id: u64, _display: String, _truncated_lines: u32, _truncated_chars: bool) {}
    /// 비-블로킹 저장소 스냅숏에서 핀의 현재 물리 사각형·배율(%)을 읽는다(윈도우 동기 호출 금지).
    fn current_rect_and_zoom(&self, _id: u64) -> Option<(ink_domain::geometry::PhysRect, u32)> {
        None
    }
}

/// 핀 창을 못 만드는 곳(시험·미지원).
pub struct NoPins;

impl PinHost for NoPins {
    fn open(&mut self, _id: u64, _spec: PinOpenSpec) -> Result<(), String> {
        Err("pins not supported".into())
    }
    fn close(&mut self, _id: u64) {}
    fn set_visible(&mut self, _ids: &[u64], _visible: bool) {}
}

/// 클립보드(03 §3): 이미지는 CF_DIB + PNG, 글은 유니코드. 잠겨 있으면 어댑터가 3번 다시 해 본다(50 ms).
pub trait Clipboard: Send {
    fn set_image(&mut self, w: u32, h: u32, bgra: &[u8]) -> Result<(), String>;
    /// 반투명 핀처럼 전체 픽셀 알파를 보존해야 하는 이미지를 클립보드에 넣는다.
    fn set_image_preserving_alpha(&mut self, w: u32, h: u32, bgra: &[u8]) -> Result<(), String> {
        self.set_image(w, h, bgra)
    }
    /// `set_image`와 동일하되, PNG 포맷에 요소 CC-BY 출처 XMP 메타데이터를 함께 넣는다.
    fn set_image_with_xmp(&mut self, w: u32, h: u32, bgra: &[u8], _attribution: Option<&str>) -> Result<(), String> {
        self.set_image(w, h, bgra)
    }
    /// `set_image_preserving_alpha`와 동일하되, PNG 포맷에 요소 CC-BY 출처 XMP 메타데이터를 함께 넣는다.
    fn set_image_preserving_alpha_with_xmp(
        &mut self,
        w: u32,
        h: u32,
        bgra: &[u8],
        _attribution: Option<&str>,
    ) -> Result<(), String> {
        self.set_image_preserving_alpha(w, h, bgra)
    }
    fn set_text(&mut self, text: &str) -> Result<(), String>;
}

/// 저장 오류 문자열 접두: OS가 쓰기를 거부함(Windows 제어된 폴더 액세스·macOS 파일 접근 권한 등).
/// 서비스는 이 접두로 전용 안내를 띄우고 다른 이름으로 저장 기억 폴더를 지운다.
pub const SAVE_ERR_PERMISSION: &str = "permission-denied:";

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedFile {
    /// 화면에 보일 파일 이름(경로 없이)
    pub name: String,
    pub path: String,
    /// 설정 폴더가 없어 사진 폴더로 바꿔 저장함(R-OUT-2)
    pub fell_back: bool,
    /// 실제 디스크에 기록한 파일 크기(바이트)
    pub bytes: u64,
}

/// 저장 폴더(03 §3 `FileSink`): 폴더가 없으면 사진 폴더로, 같은 이름이면 ` (2)`, 포맷·화질·배율 옵션 적용.
pub trait FileSink: Send {
    fn save_png(&mut self, folder: &str, stem: &str, w: u32, h: u32, bgra: &[u8]) -> Result<SavedFile, String>;
    /// 투명 이미지 핀 저장처럼 전체 반투명 알파까지 보존해야 할 때 사용한다.
    fn save_png_preserving_alpha(&mut self, folder: &str, stem: &str, w: u32, h: u32, bgra: &[u8], _has_alpha: bool) -> Result<SavedFile, String> {
        self.save_png(folder, stem, w, h, bgra)
    }
    /// 설정된 포맷·화질·고해상도 배율·날짜 하위 폴더 옵션으로 이미지를 저장한다.
    #[allow(clippy::too_many_arguments)]
    fn save_image(
        &mut self,
        folder: &str,
        stem: &str,
        w: u32,
        h: u32,
        bgra: &[u8],
        _opts: &ink_domain::output::SaveImageOpts,
        _date_dir: Option<&str>,
    ) -> Result<SavedFile, String> {
        self.save_png(folder, stem, w, h, bgra)
    }
    /// `save_image`와 동일하되, PNG 저장 시 요소 CC-BY 출처 XMP 메타데이터를 함께 삽입한다.
    #[allow(clippy::too_many_arguments)]
    fn save_image_with_xmp(
        &mut self,
        folder: &str,
        stem: &str,
        w: u32,
        h: u32,
        bgra: &[u8],
        opts: &ink_domain::output::SaveImageOpts,
        date_dir: Option<&str>,
        _attribution: Option<&str>,
    ) -> Result<SavedFile, String> {
        self.save_image(folder, stem, w, h, bgra, opts, date_dir)
    }
    /// 일회성 다른 이름으로 저장: 설정 폴더를 바꾸지 않고 지정한 경로에 그대로 쓴다.
    fn save_png_to_path(&mut self, _path: &str, _w: u32, _h: u32, _bgra: &[u8]) -> Result<SavedFile, String> {
        Err("save_png_to_path not supported".into())
    }
    /// `output.folder`가 비어 있을 때 사용하는 실제 기본 저장 폴더 경로.
    fn default_folder(&self) -> String {
        String::new()
    }
    /// 저장 폴더(날짜 하위 폴더 포함)에 해당 파일명(확장자 포함)이 이미 있는지 확인한다.
    fn file_exists(&self, _folder: &str, _date_dir: Option<&str>, _file_name: &str) -> bool {
        false
    }
    /// 일회성 다른 이름으로 저장(확장자 기반 포맷 감지 + 화질/배율 옵션 적용).
    fn save_image_to_path(
        &mut self,
        path: &str,
        w: u32,
        h: u32,
        bgra: &[u8],
        _opts: &ink_domain::output::SaveImageOpts,
    ) -> Result<SavedFile, String> {
        self.save_png_to_path(path, w, h, bgra)
    }
    /// `save_image_to_path`와 동일하되, PNG 저장 시 요소 CC-BY 출처 XMP 메타데이터를 함께 삽입한다.
    fn save_image_to_path_with_xmp(
        &mut self,
        path: &str,
        w: u32,
        h: u32,
        bgra: &[u8],
        opts: &ink_domain::output::SaveImageOpts,
        _attribution: Option<&str>,
    ) -> Result<SavedFile, String> {
        self.save_image_to_path(path, w, h, bgra, opts)
    }
    /// 인식 시험 사례 쓰기(개발용, `case::Case`): `dir/<id>.json` + 모니터별 PNG(`case.monitors[].frame`). 쓴 JSON 경로.
    fn write_case(&mut self, _dir: &str, _case: &crate::case::Case, _frames: &[Frame]) -> Result<String, String> {
        Err("unsupported".into())
    }
}

/// 시계: 이름 규칙용 지역 시각과 기록용 유닉스 초.
pub trait Clock: Send {
    fn local(&self) -> ink_domain::naming::NameContext;
    fn unix(&self) -> u64;
}

/// 모니터별 오버레이 창(03 §3 `OverlayHost`). 미리 만들어 숨겨 두고, 보일 때마다 투명도를 다시 지정한다(R-SYS-6).
pub trait OverlayHost: Send {
    /// 트레이의 작은 그림 주소. 웹뷰 어댑터는 운영체제에 맞는 프로토콜을 쓴다.
    fn recent_thumbnail_url(&self, id: u64) -> String {
        format!("ink://localhost/recent/{id}")
    }

    /// 배치가 바뀌었거나 깨어났을 때 창을 모니터에 다시 맞춘다.
    fn prepare(&mut self, layout: &MonitorLayout);
    /// 정지 이미지를 넘겨받아 오버레이를 보인다. 이미지는 어댑터가 쥐고 모드가 끝나면 버린다.
    /// 정지 화면이 네이티브 창에 그려졌으면 그 순간을 돌려준다(진입 시간의 끝점). 웹뷰만이면 `None`.
    fn show(&mut self, session: &OverlaySession, frames: Vec<Frame>) -> Result<Option<std::time::Instant>, String>;
    /// 강조(어둡게 한 바탕에서 밝게 뚫을 사각형, 가상 화면 물리 px)를 옮긴다.
    fn highlight(&mut self, session: u64, rect: Option<ink_domain::geometry::PhysRect>);
    fn hide(&mut self, session: u64);
    /// 버린 캡처 되살리기(R2-UNDO-1): 오버레이 창은 숨기되 이 세션의 정지 프레임은 5초간 더 붙들어 둔다.
    fn hide_keep_frames(&mut self, session: u64) {
        self.hide(session);
    }
    /// 붙들어 둔 정지 프레임을 즉시 놓는다(5초 만료·다른 모드 시작·시스템 사건).
    fn drop_held_frames(&mut self, _session: u64) {}
    /// 결과 섬 썸네일을 쥐고 주소를 돌려준다(작은 BGRA).
    fn thumbnail(&mut self, _w: u32, _h: u32, _bgra: Vec<u8>) -> Option<String> {
        None
    }
    /// 트레이 최근 캡처 썸네일 원본(`Arc<Vec<u8>>`)을 잠금 밖 인코딩 저장소에 등록한다.
    fn put_recent_thumbnail(&mut self, _id: u64, _w: u32, _h: u32, _bgra: std::sync::Arc<Vec<u8>>) {}
    /// 살아 있는 최근 캡처 ID 목록만 남기고 만료된 썸네일 참조를 해제한다.
    fn retain_recent_thumbnails(&mut self, _ids: &[u64]) {}
    /// 판서·칠판(A §2.5): `session.monitor`의 오버레이 창 하나를 보이고 키를 받게 한다. 판서는 확대·이동과 같은
    /// 변환으로 배경을 움직여야 해서 네이티브 정지 창을 쓰지 않고, 웹뷰가 돌려준 주소의 이미지를 직접 그린다.
    /// `frame`이 없으면(칠판) 주소도 없음. 끝은 `hide(session)`. 못 하는 곳은 실패로 알린다(조용히 빈 모드가 되지 않게).
    fn show_draw(&mut self, _session: &crate::state::DrawSession, _frame: Option<Frame>) -> Result<Option<String>, String> {
        Err("draw overlay not supported".into())
    }
    /// 판서 진입 시 배경 원본 프레임(`frame`)과 함께 네이티브 정지 덮개용 사전 확대 프레임(`cover`)을 전달한다.
    /// 기본 구현은 `show_draw(session, frame)`으로 위임해 기존 어댑터와의 호환성을 보장한다.
    fn show_draw_with_cover(
        &mut self,
        session: &crate::state::DrawSession,
        frame: Option<Frame>,
        _cover: Option<&Frame>,
    ) -> Result<Option<String>, String> {
        self.show_draw(session, frame)
    }
    /// 판서 진입 직후 첫 페인트 완료(`draw_ready`)·에러·타임아웃 시 네이티브 정지 덮개를 숨긴다.
    fn hide_draw_cover(&mut self) {}
    /// 확정 직후 고른 자리에 주황 잔상 0.4초(R-CAP-26). 클릭 통과·비포커스로 띄우고 400 ms 뒤 숨긴다.
    /// 기본 구현은 no-op(가짜·미지원 어댑터 호환).
    fn flash_afterimage(&mut self, _session: u64, _rect: ink_domain::geometry::PhysRect, _layout: &MonitorLayout) {}
    /// 즉시 캡처(F2·Shift+F1·Shift+F2) 셔터 깜빡임 + 테두리 피드백(클릭 통과·포커스 비침탈).
    fn flash_shutter(&mut self, session: u64, rect: ink_domain::geometry::PhysRect, layout: &MonitorLayout) {
        self.flash_afterimage(session, rect, layout);
    }
    /// 진행 중인 잔상·셔터 플래시 창을 즉시 숨긴다(연속 캡처 시 직전 플래시가 찍히지 않게).
    fn cancel_afterimage(&mut self) {}
    /// 캡처 주석(4.9): 주석이 있는 범위의 결과를 내기 전에 오버레이에 주석 층을 부탁한다
    /// (`screen-ink://capture-commit`). 오버레이는 `InkService::capture_commit_annotated`로 답한다.
    /// 부탁을 보낼 수 없으면(기본 구현) `false` → 서비스는 주석 없이 지금 경로로 끝낸다.
    fn request_commit(&mut self, _request: &crate::capture::CommitRequest) -> bool {
        false
    }
    /// `monitor_id`에 대응하는 오버레이 창 핸들(Windows HWND) — 돋보기 재개 Z-순서 배치용.
    fn overlay_window_handle(&self, _monitor_id: u32) -> Option<isize> {
        None
    }
    /// 실시간 확대↔판서 왕복 중 오버레이 숨김 시 WebView2 메모리 강등(LOW)을 유예할지.
    fn set_keep_warm(&mut self, _warm: bool) {}
    /// 띄운 오버레이가 첫 장면을 알리지 않는다(창이 지금 Space에 없거나 웹뷰가 보이지 않는 상태로 남음) —
    /// 지금 세션 창을 한 번 다시 띄우고 키 창을 되돌린다. 로그에 남길 창 상태 요약을 돌려준다.
    fn recover_stalled(&mut self, _session: u64) -> Option<String> {
        None
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StoreError {
    Io(String),
}

impl StoreError {
    pub fn message(&self, lang: Lang) -> String {
        match self {
            Self::Io(_) => tr(lang, "error.store.saveFailed"),
        }
    }
}

impl std::fmt::Display for StoreError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message(Lang::Ko))
    }
}

impl std::error::Error for StoreError {}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LoadOutcome {
    #[default]
    NotFound,
    Loaded,
    RecoveredBackup,
    CorruptNoBackup,
    IoError,
}

#[derive(Clone, Debug, Default)]
pub struct Loaded {
    /// 파일 전체(`{schemaVersion, sections}`). 첫 실행이면 `None`.
    pub file: Option<Value>,
    /// 손상 복구 등 한 번 알려 줄 문구
    pub notice: Option<String>,
    /// 저장소 로드 결과 분류(`NotFound`/`Loaded`/`RecoveredBackup`/`CorruptNoBackup`/`IoError`)
    pub outcome: LoadOutcome,
    /// 본 파일이 없더라도 이전 사용 흔적(`.bak`/`.broken-*`/`settings.pre-*`/외부 흔적)이 남아 있는지
    pub has_legacy_artifact: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StoreLocation {
    pub path: String,
    pub portable: bool,
    /// 폴더에 쓸 수 없음(CD·잠긴 USB) — 메모리로만 실행
    pub read_only: bool,
}

/// 시작 읽기가 I/O 오류여서 이번 실행을 읽기 전용으로 시작했다는 저장소 알림 키(권한 없음 알림과 구분).
pub const STORE_NOTICE_READ_IO: &str = "store.notice.readIoError";

impl Loaded {
    /// 저장소가 파일을 읽지 못했다(잠김·저장 워커 이상). 파일이 없다는 뜻이 아니므로 이전 사용 흔적이 있는 것으로 둔다 —
    /// 기본값(`NotFound`)으로 두면 기존 사용자를 처음 설치로 판정한다.
    pub fn unavailable() -> Self {
        Loaded {
            file: None,
            notice: Some(STORE_NOTICE_READ_IO.to_string()),
            outcome: LoadOutcome::IoError,
            has_legacy_artifact: true,
        }
    }
}

/// 비동기 저장 워커 완료 알림 콜백(`StoreWorker` → 호출자).
pub type StoreAck = Box<dyn FnOnce(Result<(), StoreError>) + Send>;

/// 스냅숏이 디스크에 반영됐을 때(첫 시도든 다시 쓰기든) 한 번 부르는 후크.
pub type PersistHook = Box<dyn FnOnce() + Send>;

/// 비동기 저장 요청의 선택.
#[derive(Default)]
pub struct SaveRequest {
    /// 첫 시도 결과를 받는 콜백
    pub ack: Option<StoreAck>,
    /// 디스크에 반영됐을 때 부르는 후크(실패 뒤 다시 쓰기로 반영돼도 부른다)
    pub on_persisted: Option<PersistHook>,
    /// 실패하면 호출자가 되돌리고 지금 값으로 다시 저장한다 — 저장소는 이 실패한 스냅숏을 다시 쓰지 않는다.
    pub caller_rolls_back: bool,
}

/// 설정 파일(05 공통 규칙: 원자적 쓰기·백업 교대·손상 복구).
pub trait SettingsStore: Send {
    fn load(&mut self) -> Loaded;
    fn save_section(&mut self, name: &str, data: &Value) -> Result<(), StoreError>;
    /// 비동기 직렬 저장(기본 구현은 동기 `save_section` 실행 후 `ack` 호출).
    fn save_section_async(&mut self, name: &str, data: Value, ack: Option<StoreAck>) {
        self.save_section_with(name, data, SaveRequest { ack, ..SaveRequest::default() });
    }
    /// 선택을 붙인 비동기 저장(기본 구현은 동기 저장 뒤 성공이면 반영 후크, 그다음 `ack`).
    fn save_section_with(&mut self, name: &str, data: Value, req: SaveRequest) {
        let res = self.save_section(name, &data);
        if res.is_ok() {
            if let Some(hook) = req.on_persisted {
                hook();
            }
        }
        if let Some(cb) = req.ack {
            cb(res);
        }
    }
    /// 비동기 직렬 워커 백엔드인지 여부(`InkService`가 비블로킹 저장 여부를 판정한다).
    fn is_async_worker(&self) -> bool {
        false
    }
    /// 대기 중인 모든 비동기 쓰기를 완료하고 워커를 정리한다.
    fn flush_and_join(&mut self) {}
    /// 시작 읽기가 일시 I/O 오류여서 읽기 전용으로 시작했고, 아직 다시 읽기에 성공하지 못했는지.
    fn recovering(&self) -> bool {
        false
    }
    /// 읽기 전용 원인이 I/O 오류였던 저장소의 원본 파일을 다시 읽어 본다. 성공하면 쓰기 가능으로 바꾸고 파일을 돌려준다.
    fn retry_load(&mut self) -> Option<Loaded> {
        None
    }
    /// 백그라운드 다시 읽기에 성공한 파일(한 번만 돌려준다). 서비스가 받아 설정을 다시 싣는다.
    fn take_recovered(&mut self) -> Option<Loaded> {
        None
    }
    /// 다시 읽은 파일이 가져가기를 기다리는지(가져가지 않고 본다).
    fn has_recovered(&self) -> bool {
        false
    }
    fn location(&self) -> StoreLocation;
    /// 지금까지 받은 쓰기가 디스크에 반영될 때까지 기다린다(동기 저장소는 이미 반영됐으므로 바로 `Ok`).
    /// 저장 워커는 시간 상한 안에 끝나지 않았거나 실패해 다시 쓰기를 기다리는 섹션이 있으면 오류를 돌려준다.
    fn flush(&mut self) -> Result<(), StoreError> {
        Ok(())
    }
}

/// UI로 알리기(Tauri 이벤트 `screen-ink://state`·`screen-ink://island`).
pub trait Notifier: Send + Sync {
    fn state(&self, state: &InkState);
    fn island(&self, event: &IslandEvent);
    /// 녹화하던 창이 움직이거나 숨겨짐(`rect` = 새 위치·크기, `None` = 최소화·다른 Space로 숨김).
    fn record_frame(&self, _rect: Option<ink_domain::geometry::PhysRect>) {}
    /// 고르기 상태(`screen-ink://capture` 또는 모니터 Channel) — 대상 오버레이·섬이 같은 것을 그린다.
    fn capture(&self, _view: &crate::state::CaptureView) {}
    /// 드래그·조정 제스처 문맥(소유 모니터 Channel로 1회 전달).
    fn capture_gesture(&self, _monitor_id: Option<u32>, _gesture: &crate::state::CaptureGestureContext) {}
    /// 캡처 주석 실행 취소·다시 실행 명령(`screen-ink://capture-command`)을 대상 모니터 창에 전달.
    fn capture_command(&self, _session: u64, _monitor_id: u32, _command: &str) {}
    /// 판서 세션(`screen-ink://draw`) — 상태(`mode: draw`)보다 먼저 보내 오버레이가 세션을 쥔 채 화면을 바꾼다.
    fn draw(&self, _session: &crate::state::DrawSession) {}
    /// 섬 단추 → 판서 엔진(`screen-ink://draw-command`): `acceptSuggestion` · `undo`. 섬 창과 오버레이 창이 달라 서비스가 이어 준다.
    fn draw_command(&self, _session: u64, _command: &str) {}
    /// 실시간 확대 상태(`screen-ink://zoom`) — 확대 HUD(후광·위치 지도)가 그린다. 확대가 끝나면 `None`.
    fn zoom(&self, _state: Option<&crate::state::LiveZoomState>) {}
    /// 우측 하단 캡처 완료 프리뷰 카드(`screen-ink://capture-toast`, 숨길 때는 `None`).
    fn capture_toast(&self, _event: Option<&crate::state::CaptureToastEvent>) {}
    /// 캡처 완료 찰칵 소리(설정이 켜졌을 때만 서비스가 부른다).
    fn play_shutter_sound(&self) {}
    /// 워커가 없으면 소유권을 돌려주어 같은 렌더 경로를 동기로 실행한다.
    fn spawn_rect_render(
        &self,
        job: crate::capture::RectRenderJob,
    ) -> Result<(), crate::capture::RectRenderJob> {
        Err(job)
    }
    /// 백그라운드 스레드에서 이미지 인코딩·저장을 비동기로 실행할 수 있으면 `true`를 반환한다.
    fn spawn_image_save(&self, _ticket: crate::capture::ImageSaveTicket) -> bool {
        false
    }
    /// 다른 이름으로 저장 대화상자를 비동기로 연다. 결과는 `complete_image_save`(고름)·`save_as_dismissed`(취소)로
    /// 돌려준다. 열 수 없는 환경이면 요청을 돌려주어 서비스가 결과를 미저장으로 남긴다.
    fn request_save_as(&self, req: crate::capture::SaveAsRequest) -> Result<(), Box<crate::capture::SaveAsRequest>> {
        Err(Box::new(req))
    }
    /// 판서/칠판 중 F1/F2 요청: 대상 오버레이 창에 현재 확대·판서 화면 합성을 비동기로 부탁한다.
    fn request_draw_capture(&self, _req: crate::draw::DrawCaptureRequest) -> bool {
        false
    }
}

pub struct Ports {
    pub hotkeys: Box<dyn HotkeyRegistry>,
    pub probe: Box<dyn SystemProbe>,
    pub store: Box<dyn SettingsStore>,
    pub notifier: Box<dyn Notifier>,
    pub screen: Box<dyn ScreenSource>,
    pub windows: Box<dyn WindowCatalog>,
    pub monitors: Box<dyn MonitorProbe>,
    pub overlay: Box<dyn OverlayHost>,
    pub elements: Box<dyn ElementSource>,
    pub vision: Box<dyn VisionSource>,
    pub clipboard: Box<dyn Clipboard>,
    pub files: Box<dyn FileSink>,
    pub pins: Box<dyn PinHost>,
    pub clock: Box<dyn Clock>,
}

/// 시스템 사건(03 §3 `SystemEvents`, 02 §7).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SystemEvent {
    Lock,
    Unlock,
    Suspend,
    Resume,
    /// 모니터 연결·해제·배치·배율 변경
    DisplayChange,
    /// 작업 표시줄/메뉴바 배경 외관(테마 자체가 아닌 메뉴바/트레이 아이콘 명암 변경)
    TrayAppearanceChange,
    /// OS 라이트/다크 테마 변경
    ThemeChange,
}

/// `Magnifier::start` 오류가 이 말로 시작하면 이 운영체제·빌드에는 실시간 확대가 없다는 뜻(맥 1차·가짜 기본).
pub const ZOOM_UNSUPPORTED: &str = "unsupported:live-zoom";

/// 직전 확대 창의 숨김을 아직 확인할 수 없어 다음 표시를 보류했다.
pub const ZOOM_HIDE_PENDING: &str = "zoom:hide-pending";

/// 실시간 확대(03 §3 `Magnifier`, R-ZOOM-1·4): 모니터를 덮는 돋보기 창을 띄우고 원본 사각형·배율만 바꾼다.
/// 연속 좌표 `ViewportF`와 고정 상태 `locked`를 함께 넘겨 실수 서브픽셀 렌더와 고정 모드를 지원한다.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MagnifierFrame {
    pub session: u64,
    pub monitor_id: u32,
    pub source: ink_domain::geometry::PhysRect,
    pub viewport: ink_domain::zoom::ViewportF,
    pub locked: bool,
    pub crisp_text: bool,
}

/// `Magnifier::pause` 결과 — 일시 정지 직후 배경 창이 화면에 남아 있는지.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PauseOutcome {
    /// 돋보기 창을 화면에 동결 유지(Zero-Flicker 2단계 숨김 대기).
    FrozenBackdrop,
    /// `WinMagnifier` 폴백 등: `pause()` 단계에서 이미 숨김 완료(스레드는 Warm 유지).
    HiddenWarm,
    /// Warm pause 미지원: 기존 `stop` 폴백.
    StoppedFallback,
}

/// 판단(따라가기·고정·단계·끝내기)은 서비스가 한다. 자기 창(섬·HUD·팝오버)을 돋보기 원본에서 빼는 일은 어댑터가 안다.
pub trait Magnifier: Send {
    /// `monitor`(가상 화면 물리 px) 전체를 덮어 `source`를 `scale`배로 비춘다. 첫 그림이 나올 때까지 기다린다.
    fn start(&mut self, monitor: ink_domain::geometry::PhysRect, source: ink_domain::geometry::PhysRect, scale: f64) -> Result<(), String>;
    /// 연속 좌표·세션·고정 상태까지 전달하는 시작 메서드(기본 구현은 `start` 위임).
    fn start_frame(&mut self, monitor: ink_domain::geometry::PhysRect, frame: MagnifierFrame) -> Result<(), String> {
        self.start(monitor, frame.source, frame.viewport.scale)
    }
    /// 틱마다 원본·배율(같은 값이어도 부른다 — 어댑터의 멈춤 감시 신호). 돋보기가 스스로 멈췄으면 `Err`.
    fn update(&mut self, source: ink_domain::geometry::PhysRect, scale: f64) -> Result<(), String>;
    /// 연속 좌표·세션·고정 상태까지 전달하는 갱신 메서드(기본 구현은 `update` 위임).
    fn update_frame(&mut self, frame: MagnifierFrame) -> Result<(), String> {
        self.update(frame.source, frame.viewport.scale)
    }
    /// 원격 화면 공유 호환 모드 여부(Windows: WGC `WDA_EXCLUDEFROMCAPTURE` 대신 `WinMagnifier` 사용).
    fn set_share_compat(&mut self, _compat: bool) {}
    /// `set_share_compat` 반영 후 어댑터의 셰이더·GPU 호스트를 비차단 예열한다.
    fn prewarm(&mut self) {}
    /// 활성 `LiveZoom` 도중 `zoom.shareCompat` 변경 시 현재 뷰포트를 유지한 채 백엔드·공유 속성을 즉시 전환한다.
    fn reconfigure_share_compat(&mut self, _monitor: ink_domain::geometry::PhysRect, _frame: MagnifierFrame, compat: bool) -> Result<(), String> {
        self.set_share_compat(compat);
        Ok(())
    }
    fn stop(&mut self);
    /// `stop` 뒤 곧바로 정지 캡처를 할 때(5.3 판서 이어받기·확대 중 캡처 키) 숨긴 돋보기가 화면에서 실제로
    /// 사라질 때까지(화면 갱신 한 번) 기다린다 — 확대 화면이 캡처에 찍히지 않게.
    /// 숨김과 합성을 확인하지 못하면 오류를 반환한다. 이미 숨김을 마친 어댑터는 즉시 성공한다.
    fn wait_hidden(&mut self) -> Result<(), String> {
        Ok(())
    }
    /// 지금 돋보기에 표시한 마지막 완전한 원본. 앱 창·커서를 제외한 모니터 전체를 물리 해상도로 돌려준다.
    fn original_frame(&self) -> Option<Frame> {
        None
    }
    /// `ZoomDraw` 진입을 위해 파이프라인·훅 스레드는 웜 유지한 채 일시 정지한다.
    fn pause(&mut self) -> Result<PauseOutcome, String> {
        self.stop();
        Ok(PauseOutcome::StoppedFallback)
    }
    /// `ZoomDraw` 진입용 원자 스냅샷: 원본 프레임 복사와 일시 정지를 한 번에 수행한다.
    fn pause_snapshot(&mut self) -> (Option<Frame>, Result<PauseOutcome, String>) {
        let frame = self.original_frame();
        let outcome = self.pause();
        (frame, outcome)
    }
    /// `DrawOverlay` 첫 페인트 커밋(`draw_ready`) 직후 동결 유지하던 배경 창을 숨긴다.
    fn hide_paused(&mut self) {}
    /// 일시 정지된 돋보기를 지정된 뷰포트로 재개한다(`overlay_hint`는 Z-순서 배치용).
    fn resume_frame(&mut self, _frame: MagnifierFrame, _overlay_hint: Option<isize>) -> Result<(), String> {
        Err("resume not supported".into())
    }
    /// `overlay.hide()` 직후 호출 — WGC FramePool 드레인·커서 동기화·훅 재활성화 마무리.
    fn finish_resume(&mut self, _frame: MagnifierFrame) -> Result<(), String> {
        Ok(())
    }
    /// `show_draw()` 완료 직후 훅 상태를 `Transitioning → Paused`로 전환한다.
    fn mark_draw_visible(&mut self) {}
    /// `Transitioning` 상태에서 판서 진입이 취소/실패했을 때 훅 상태를 즉시 `Active`로 되돌린다(`DZ-02`).
    fn cancel_transition(&mut self) {}
    /// 디스플레이 변경·절전 복귀 시 돋보기 레이어 색공간·EDR 프로파일을 재적용한다(`NEW-14`).
    fn refresh_display_profile(&mut self) {}
    /// 좌클릭 가로채기 훅이 실제로 활성인지(macOS 손쉬운 사용 권한 미허용 시 false).
    fn supports_click_draw(&self) -> bool {
        true
    }
}

/// 실시간 확대가 없는 곳(맥 1차·시험 기본값). 서비스는 "아직 쓸 수 없어요" 섬을 띄운다.
pub struct NoMagnifier;

impl Magnifier for NoMagnifier {
    fn start(&mut self, _monitor: ink_domain::geometry::PhysRect, _source: ink_domain::geometry::PhysRect, _scale: f64) -> Result<(), String> {
        Err(ZOOM_UNSUPPORTED.into())
    }

    fn update(&mut self, _source: ink_domain::geometry::PhysRect, _scale: f64) -> Result<(), String> {
        Err(ZOOM_UNSUPPORTED.into())
    }

    fn stop(&mut self) {}
}

/// 패키지 모드(MSIX) 런타임 사실 읽기(D3 · 11-distribution §5).
/// 어댑터는 OS 사실만 돌려주고, 정책 판정은 `ink_domain::package`가 한다.
pub trait PackageRuntime: Send + Sync {
    fn channel(&self) -> ink_domain::package::InstallChannel {
        ink_domain::package::InstallChannel::Unpackaged
    }

    /// 패키지 모드일 때만 `Some(PackageFullName)`.
    fn package_full_name(&self) -> Option<String> {
        None
    }

    /// `.appinstaller`로 설치된 직접 배포판일 때만 `Some(uri)`.
    fn app_installer_uri(&self) -> Option<String> {
        None
    }

    /// 발표·전체 화면 앱이 앞에 있는지(`SHQueryUserNotificationState`).
    fn fullscreen_app_active(&self) -> bool {
        false
    }

    /// 업데이트 적용 직후 자동 재시작 등록(`RegisterApplicationRestart`).
    fn register_restart(&self, _args: &str) -> Result<(), String> {
        Ok(())
    }
}

/// 비패키지(NSIS·포터블)·맥·시험용 기본 패키지 런타임.
pub struct UnpackagedRuntime;

impl PackageRuntime for UnpackagedRuntime {}

/// 업데이터 자동 팝업 방해 금지(`G2`) 판정 결과(PRD 12 §9.6).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PresentationState {
    /// 전경 전체화면 발표·영상·미확정 차단 요소가 없음(자동 팝업 허용).
    Clear,
    /// 전경 전체화면/발표 모드 활성.
    Blocked,
    /// 판정 불가 또는 일반 최대화/Stage Manager 등과 구분 불가(안전 보류).
    Unknown,
}

/// 업데이터용 전경 전체화면·발표 감지 포트(양 OS 명시 주입, 추가 TCC 권한 불필요).
pub trait PresentationProbe: Send + Sync {
    fn probe(&self) -> PresentationState;
}

/// 미지원·시험용 기본 발표 감지 어댑터(`Clear`).
pub struct NoopPresentationProbe;

impl PresentationProbe for NoopPresentationProbe {
    fn probe(&self) -> PresentationState {
        PresentationState::Clear
    }
}

/// 로그인 자동 실행 제어 포트(D3: 비패키지 Run 키 / MSIX StartupTask 분기).
pub trait AutostartControl: Send {
    fn backend(&self) -> ink_domain::package::AutostartBackend {
        ink_domain::package::AutostartBackend::RegistryRun
    }

    fn is_enabled(&self) -> Result<bool, String> {
        Ok(false)
    }

    fn set_enabled(&mut self, enabled: bool) -> Result<ink_domain::package::AutostartNotice, String> {
        Ok(ink_domain::package::AutostartNotice {
            effective_enabled: enabled,
            blocked_by_user: false,
            blocked_by_policy: false,
            guidance_ko: None,
        })
    }
}

/// 개발 빌드·미지원 환경·시험용 기본 자동 실행 제어.
pub struct NoopAutostart;

impl AutostartControl for NoopAutostart {}

/// 사전 다운로드까지 끝난 업데이트 정보(D10 · H-distribution §2.5).
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReadyUpdate {
    pub version: String,
    /// `"store"` | `"direct"`
    pub channel: &'static str,
}

/// 운영체제 API 기반 업데이터 포트(D3·D10: 앱 프로세스 네트워크 0 원칙 유지).
pub trait Updater: Send {
    /// OS API로 업데이트 확인 + 백그라운드 사전 다운로드 완료 여부 확인.
    /// 이미 준비 완료된 새 버전이 있으면 `Some(ReadyUpdate)`. 실패 시 `Err`(무시, 앱 동작 영향 0).
    fn check_and_stage(&mut self) -> Result<Option<ReadyUpdate>, String> {
        Ok(None)
    }

    /// 클릭 한 번 설치 + `RegisterApplicationRestart` 자동 재시작.
    fn install_and_restart(&mut self) -> Result<(), String> {
        Err("updater not available".into())
    }
}

/// 1차 비패키지 빌드(NSIS·포터블)·맥·시험용 기본 업데이터.
pub struct NoopUpdater;

impl Updater for NoopUpdater {}
// ───────────── F2 창 캡처 · F3 녹화(단계 6) ─────────────

/// `ScreenSource::capture_window` 오류가 이 말로 시작하면 보호 화면(표시 선호도·DRM) — "이 창은 가져올 수 없어요".
pub const WINDOW_PROTECTED: &str = "window:protected";

/// 창 한 장(BGRA, 위→아래, 물리 px).
#[derive(Clone, Debug)]
pub struct WindowShot {
    pub width: u32,
    pub height: u32,
    pub bgra: Vec<u8>,
    /// 디버그 로그용 방식 이름("wgc" …) — 창 제목은 담지 않는다
    pub method: &'static str,
    /// Win11 둥근 모서리 반지름(물리 px, 0 = 각짐) — 서비스가 알파로 깎는다
    pub corner_radius: u32,
    /// OS 창 캡처가 실제 반환한 픽셀의 유효 배율(모니터 배율과 다를 때 이중 축소 방지, `B-06`)
    pub effective_scale: Option<f64>,
}

/// `Recorder::start` 오류가 이 말로 시작하면 이 플랫폼에는 아직 녹화가 없다.
pub const REC_UNSUPPORTED: &str = "recording not supported";
/// Windows의 선택적 미디어 기능이 설치되지 않음.
pub const REC_MEDIA_FEATURE_PACK_MISSING: &str = "media feature pack missing";
/// 녹화하던 창이 닫혀 스스로 멈춤(`Recorder::take_failure`).
pub const REC_WINDOW_CLOSED: &str = "rec:window-closed";
/// 인코더를 만들지 못해 녹화가 시작되지 못함(`Recorder::take_failure`) — 저장할 것이 없다.
pub const REC_ENCODER_FAILED: &str = "rec:encoder";

#[derive(Clone, Debug)]
pub struct RecStartOpts {
    pub target: ink_domain::recording::RecTarget,
    /// `%TEMP%\shookshok\rec-<id>.mp4` — 마무리가 끝나야 저장 폴더로 옮긴다
    pub temp_path: std::path::PathBuf,
    /// 확정 인코딩 비디오 크기(짝수, `maxResolution` 적용 후)
    pub video_size: (u32, u32),
    /// 30 | 60
    pub fps: u32,
    /// 목표 비트레이트(bps, `recording::bitrate_for`)
    pub bitrate: u32,
    /// `None` = 마이크 끔, `Some("")` = 기본 장치
    pub mic_device: Option<String>,
    pub capture_cursor: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RecStats {
    pub elapsed_ms: u64,
    pub bytes: u64,
    pub frames: u64,
    /// 영상 크기(짝수). 시작 전이면 0
    pub width: u32,
    pub height: u32,
}

/// 마이크 권한 상태(단계 6.5). 권한 개념이 없는 플랫폼은 기본 `Granted`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MicAccess {
    Granted,
    NotDetermined,
    Denied,
}

/// 화면 녹화(03 §3 `Recorder`, 05 §8). 파일 옮기기·남은 녹화 찾기도 여기 — 임시 폴더는 어댑터가 안다.
pub trait Recorder: Send {
    /// F3 고르기에 들어갈 때 — 시간이 드는 준비(MF 시작·장치)를 녹화 시작 전에 끝낸다.
    fn prepare(&mut self) {}
    fn start(&mut self, opts: RecStartOpts) -> Result<(), String>;
    fn stats(&self) -> RecStats;
    /// 정상 마무리(인코더 비우기 + moov). 시작 1초 안이어도 최소 1프레임을 넣어 손상 0(R-REC-1).
    /// 실패하면 임시 파일은 남겨 둔다(다음 시작 때 복구 제안).
    fn stop(&mut self) -> Result<RecStats, String>;
    /// 버리기 — 인코더를 멈추고 임시 파일을 지운다.
    fn abort(&mut self);
    /// 워커 패닉 뒤 임시 파일을 디스크에 보존한 채 내부 활성 세션·스트림·스레드 상태만 초기화한다.
    fn reset_preserving_temp(&mut self) {}
    /// 녹화가 스스로 멈춘 이유(창 닫힘 `REC_WINDOW_CLOSED`·장치 오류). 한 번만 돌려준다.
    fn take_failure(&mut self) -> Option<String> {
        None
    }
    /// 마이크를 함께 녹음할 수 있는지(R-REC-3). 아니면 서비스가 마이크를 끄고 한 번 알린다.
    fn mic_supported(&self) -> bool {
        false
    }
    /// 마이크 권한 상태(단계 6.5).
    fn mic_access(&self) -> MicAccess {
        MicAccess::Granted
    }
    /// 마이크 권한을 요청한다(비동기 — 첫 녹화 등).
    fn request_mic_access(&mut self) {}
    /// 시작 직후 실제로 마이크 트랙이 붙었는지(없거나 장치 분리로 영상만 녹화하면 `Some(false)`).
    fn mic_active(&self) -> Option<bool> {
        None
    }
    /// 이번 녹화에서 장치를 열 때 접근을 거부당했는지(이미 받은 결과만 반환).
    fn mic_start_denied(&self) -> bool {
        false
    }
    /// 마이크 장치 목록 `[(id, 이름)]`(설정 창).
    fn audio_inputs(&self) -> Vec<(String, String)> {
        Vec::new()
    }
    /// 창 추적 녹화 중 대상 창 자리 변화(`Some(Some(rect))` = 표시/이동, `Some(None)` = 최소화·다른 Space 숨김, `None` = 변화 없음 또는 미지원).
    fn take_window_rect(&mut self) -> Option<Option<ink_domain::geometry::PhysRect>> {
        None
    }
    /// 임시 녹화 폴더(`%TEMP%\shookshok`). 없으면 녹화를 시작하지 않는다.
    fn temp_dir(&self) -> Option<std::path::PathBuf> {
        None
    }
    /// 끝나지 않은 녹화(임시 폴더의 `rec-*.mp4`, 지금 녹화 중인 것 빼고).
    fn leftovers(&self) -> Vec<ink_domain::recording::Leftover> {
        Vec::new()
    }
    /// 저장 폴더(빈 값 = 기본 폴더)의 남은 바이트.
    fn free_bytes(&self, _folder: &str) -> Option<u64> {
        None
    }
    /// 임시 파일을 저장 폴더로(이름 규칙 `stem` + `.mp4`, 같은 이름이면 ` (2)`, 다른 드라이브면 복사 → 확인 → 지움).
    fn keep_file(&mut self, _temp: &std::path::Path, _folder: &str, _stem: &str) -> Result<SavedFile, String> {
        Err(REC_UNSUPPORTED.into())
    }
    /// 날짜 하위 폴더(`output.dateSubfolder`)를 포함해 임시 파일을 저장 폴더(또는 기본 폴더 폴백)로 옮긴다(`CAP-10`).
    fn keep_file_in(&mut self, temp: &std::path::Path, folder: &str, date_dir: Option<&str>, stem: &str) -> Result<SavedFile, String> {
        if let Some(d) = date_dir.filter(|s| !s.is_empty()) {
            let trimmed = folder.trim();
            if !trimmed.is_empty() {
                let sub = std::path::Path::new(trimmed).join(d);
                return self.keep_file(temp, &sub.to_string_lossy(), stem);
            }
        }
        self.keep_file(temp, folder, stem)
    }
    /// 남은 녹화 지우기(복구 섬 [지우기]).
    fn delete_file(&mut self, _temp: &std::path::Path) -> Result<(), String> {
        Err(REC_UNSUPPORTED.into())
    }
}

/// 녹화가 없는 곳(맥 1차·시험 기본).
pub struct NoRecorder;

impl Recorder for NoRecorder {
    fn start(&mut self, _opts: RecStartOpts) -> Result<(), String> {
        Err(REC_UNSUPPORTED.into())
    }
    fn stats(&self) -> RecStats {
        RecStats::default()
    }
    fn stop(&mut self) -> Result<RecStats, String> {
        Err(REC_UNSUPPORTED.into())
    }
    fn abort(&mut self) {}
}
/// 창 고정 중 운영체제가 알려 준 결과.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PinError {
    AccessDenied,
    Gone,
    Unsupported,
    Other(String),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BorderStyle {
    pub thickness_px: u32,
    pub color_rgb: u32,
}

pub trait WindowPinner: Send {
    fn candidate(&self, _hwnd: u64) -> Option<ink_domain::topmost::CandidateWindow> { None }
    fn forget_destroyed(&mut self, _hwnd: u64) {}
    fn foreground(&self) -> Option<ink_domain::topmost::CandidateWindow> { None }
    fn pin(&mut self, _hwnd: u64, _border: BorderStyle) -> Result<(), PinError> { Err(PinError::Unsupported) }
    fn unpin(&mut self, _hwnd: u64) -> Result<(), PinError> { Err(PinError::Unsupported) }
    fn update_border_style(&mut self, _border: BorderStyle) {}
    fn cleanup_orphans(&mut self) -> usize { 0 }
    fn unpin_all(&mut self) {}
    /// 창이 살아 있고 아직 우리 고정 표시를 가졌는지 확인한다.
    fn is_alive(&self, _hwnd: u64) -> bool { false }
    fn play_pin_sound(&self) {}
}

#[derive(Default)]
pub struct UnsupportedWindowPinner;
impl WindowPinner for UnsupportedWindowPinner {}

/// 익명 사용 통계 이벤트(네이티브 SSOT + WebView 브리지 공용).
#[derive(Clone, Debug)]
pub struct TelemetryEvent {
    pub name: &'static str,
    pub tool_id: Option<&'static str>,
    pub counts_as_activity: bool,
    pub props: serde_json::Map<String, Value>,
}

impl TelemetryEvent {
    pub fn activity(name: &'static str, tool_id: Option<&'static str>) -> Self {
        Self {
            name,
            tool_id,
            counts_as_activity: true,
            props: serde_json::Map::new(),
        }
    }

    pub fn passive(name: &'static str, tool_id: Option<&'static str>) -> Self {
        Self {
            name,
            tool_id,
            counts_as_activity: false,
            props: serde_json::Map::new(),
        }
    }

    pub fn prop(mut self, key: &str, value: impl Into<Value>) -> Self {
        self.props.insert(key.to_string(), value.into());
        self
    }

    pub fn prop_opt(mut self, key: &str, value: Option<Value>) -> Self {
        if let Some(v) = value {
            self.props.insert(key.to_string(), v);
        }
        self
    }
}

/// 핫패스 무지연 통계 싱크 포트(`try_send`만 수행해 캡처 진입 시간 `M1`을 막지 않는다).
pub trait TelemetrySink: Send + Sync {
    fn record(&self, event: TelemetryEvent);
}

#[derive(Default)]
pub struct NoopTelemetry;

impl TelemetrySink for NoopTelemetry {
    fn record(&self, _event: TelemetryEvent) {}
}

pub fn duration_bucket_secs(secs: u64) -> &'static str {
    if secs < 60 {
        "<1m"
    } else if secs < 300 {
        "1_5m"
    } else if secs < 900 {
        "5_15m"
    } else {
        "15m+"
    }
}

pub fn after_ms_bucket(ms: u64) -> &'static str {
    if ms < 1_000 {
        "<1s"
    } else if ms < 5_000 {
        "1_5s"
    } else {
        "5s+"
    }
}

pub fn strokes_bucket(count: usize) -> &'static str {
    match count {
        0 => "0",
        1..=5 => "1_5",
        6..=20 => "6_20",
        _ => "21+",
    }
}

pub fn scale_bucket(scale: f64) -> &'static str {
    if scale < 2.0 {
        "1_2x"
    } else if scale < 3.0 {
        "2_3x"
    } else if scale < 5.0 {
        "3_5x"
    } else {
        "5x+"
    }
}
