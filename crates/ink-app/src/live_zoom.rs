//! 실시간 확대(Alt+2, 단계 5): 진입 → 60 Hz 틱(배율 전환 + 커서 따라가기) → 휠 = 목표 배율 → 끝.
//! 휠은 목표 배율만 바꾸고 화면은 틱마다 그쪽으로 부드럽게 간다(커서 아래 점 고정). 1×까지 내려가도 끝내지 않는다.
//!
//! 판단은 `ink_domain::zoom`(순수), 창은 `Magnifier` 포트. 틱은 어댑터가 메인 스레드에서 부른다(`tick_zoom`).
//! 배율은 휠로만 바꾼다(어댑터 훅 — Shift+휠은 아래 앱으로). 확대 중 잠시 잡는 전역 키는 끝내기(`z-exit`, Esc) 하나뿐이고
//! 끝나면 바로 푼다(R-KEY-6). 방향키는 잡지 않는다 — 아래 앱(PPT 넘기기 등)이 받아야 한다(2026-11-26 사용자 결정).
//! 5.3 확대 중 판서는 원본 프레임과 확대 변환을 이어받는다. 원본이 없으면 돋보기를 숨기고 새로 찍는다.

use crate::draw::{DrawSource, DrawStart};
use crate::ports::{Magnifier, MagnifierFrame, NoMagnifier, PauseOutcome, SystemEvent, ZOOM_HIDE_PENDING, ZOOM_UNSUPPORTED};
use crate::service::{HotkeyOutcome, InkService};
use crate::state::DrawViewTransform;
use crate::state::{IslandEvent, IslandKind, IslandStage, LiveZoomState};
use ink_domain::geometry::{LogicalPoint, PhysPoint, PhysRect};
use ink_domain::i18n::Lang;
use ink_domain::mode::{DrawKind, Mode};
use ink_domain::shortcuts::{spoken_for, to_accelerator};
use ink_domain::zoom::{self, LiveZoomView, PanState, ZoomCommand, LIVE_ZOOM_START, ZOOM_KEYS};
use serde::Deserialize;
use std::cell::Cell;
use std::collections::BTreeMap;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

thread_local! {
    static TICK_CURSOR: Cell<Option<PhysPoint>> = const { Cell::new(None) };
}

/// 현재 `tick_zoom_with` 실행 스코프 동안 어댑터가 중복 OS 커서 질의를 피하도록 커서 좌표를 노출한다(B-11).
pub fn current_tick_cursor() -> Option<PhysPoint> {
    TICK_CURSOR.try_with(|c| c.get()).ok().flatten()
}

struct TickCursorGuard(Option<PhysPoint>);

impl TickCursorGuard {
    fn enter(cursor: PhysPoint) -> Self {
        let prev = TICK_CURSOR.try_with(|c| c.replace(Some(cursor))).ok().flatten();
        Self(prev)
    }
}

impl Drop for TickCursorGuard {
    fn drop(&mut self) {
        let prev = self.0;
        let _ = TICK_CURSOR.try_with(|c| c.set(prev));
    }
}

/// 틱 간격을 모를 때(첫 틱) 쓰는 값.
const FRAME_SEC: f64 = 1.0 / 60.0;

/// 지금 벽시계(epoch ms, 소수). HUD 웹뷰 `Date.now()`와 같은 시계라 프로세스를 건너 표본 나이를 잰다.
/// 시계를 못 읽으면 0(= HUD가 지연 보상을 하지 않는다). 할당 없음.
pub(crate) fn epoch_ms_now() -> f64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0.0, |d| d.as_secs_f64() * 1000.0)
}

/// 부드러운 종료 애니메이션이 틱 지연 등으로 길어져도 이 시간 안에 강제 정리한다.
const EXIT_SAFETY_TIMEOUT: Duration = Duration::from_millis(350);

/// 확대 HUD·가짜 클라이언트·어댑터 훅이 넘기는 입력(packages/ink-client `ZoomInput`).
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum ZoomInput {
    /// 마우스 휠 칸: 음수 위(더 확대) / 양수 아래(덜 확대). 한 칸 = 0.1배율
    Wheel {
        dy: i32,
        #[serde(default)]
        session: Option<u64>,
        #[serde(default)]
        cursor: Option<PhysPoint>,
    },
    /// 트랙패드 같은 연속 스크롤: 칸의 소수배(부호는 `Wheel`과 같음), 연속
    Scroll {
        notches: f64,
        #[serde(default)]
        session: Option<u64>,
        #[serde(default)]
        cursor: Option<PhysPoint>,
    },
    /// 좌클릭으로 화면 고정(움직임 멈춤, 휠 조정만 가능)
    Lock {
        #[serde(default)]
        session: Option<u64>,
        #[serde(default)]
        cursor: Option<PhysPoint>,
    },
    /// 우클릭으로 고정 해제(다시 커서 따라 움직임)
    Unlock {
        #[serde(default)]
        session: Option<u64>,
        #[serde(default)]
        cursor: Option<PhysPoint>,
    },
    /// 확대 화면 안 키 칸: "z-exit"(끝). 다른 칸은 무시
    Key { slot: String },
    Exit {
        #[serde(default)]
        session: Option<u64>,
    },
    /// 훅 전환 안전망(5s) 만료 시 훅과 메인 서비스 상태를 함께 정리한다(A-02).
    TransitionTimedOut {
        #[serde(default)]
        session: Option<u64>,
    },
}

/// 5.3 `Alt+1` 이어받기에 넘길 값: 모니터·원본 사각형·배율과 판서 초기 변환(A 시안 `DrawViewTransform`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ZoomHandoff {
    pub monitor_id: u32,
    /// 돋보기가 비추던 원본(가상 화면 물리 px)
    pub source: PhysRect,
    pub scale: f64,
    /// 판서 `view = { s, tx, ty }`(CSS px, 문서 = 그 모니터 논리 px)
    pub s: f64,
    pub tx: f64,
    pub ty: f64,
}

/// `ZoomDraw` 진입 동안 일시 정지된 `LiveZoom` 문맥(우클릭 복귀 시 그대로 재개).
#[derive(Clone, Debug)]
pub(crate) struct SuspendedZoom {
    pub zoom_session: u64,
    pub monitor_id: u32,
    pub monitor_scale: f64,
    pub monitor_index: usize,
    pub view: LiveZoomView,
    pub layout_fingerprint: String,
    pub share_compat: bool,
    pub backdrop_visible: bool,
    pub warm_paused: bool,
    pub paused_at: Instant,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct ZoomSettingsCache {
    pub revision: u64,
    pub lang: Lang,
    pub crisp_text: bool,
    pub cursor_style: &'static str,
    pub show_minimap: bool,
}

impl Default for ZoomSettingsCache {
    fn default() -> Self {
        Self {
            revision: 0,
            lang: Lang::Ko,
            crisp_text: true,
            cursor_style: zoom::DEFAULT_ZOOM_CURSOR_STYLE,
            show_minimap: true,
        }
    }
}

/// 멈춤 표본 디바운스 기준(틱 수 및 최소 경과 시간 — 240 Hz 환경에서 1px 저속 이동 오탐 방지).
const STOP_DEBOUNCE_MIN_TICKS: u32 = 2;
const STOP_DEBOUNCE_MIN_SEC: f64 = 0.025;
const STOP_FAST_SPEED: f64 = 600.0; // CSS px/s
const STOP_FAST_MIN_SEC: f64 = 0.010;
const MOVE_MAX_GAP_SEC: f64 = 0.070;
const STOP_DEBOUNCE_EPS_SEC: f64 = 1e-6;
/// MiniMap 논리 격자 크기(`MiniMap.svelte` 112×70) — 비교 키 양자화 기준.
const MINIMAP_GRID_W: f64 = 112.0;
const MINIMAP_GRID_H: f64 = 70.0;

#[inline]
pub(crate) fn quantize_minimap_vp(vp: ink_domain::zoom::NormRect) -> (i32, i32, i32, i32) {
    (
        (vp.x * MINIMAP_GRID_W).round() as i32,
        (vp.y * MINIMAP_GRID_H).round() as i32,
        (vp.w * MINIMAP_GRID_W).round() as i32,
        (vp.h * MINIMAP_GRID_H).round() as i32,
    )
}

#[derive(Default)]
struct CursorMotion {
    last: Option<LogicalPoint>,
    moving: bool,
    fast: bool,
    still_ticks: u32,
    still_sec: f64,
    // 최근 네 이동 구간에서 입력을 기다린 틱 수. 마우스보다 빠른 화면의 빈 틱을 구분한다.
    gaps: [u8; 4],
}

impl CursorMotion {
    /// 이동 또는 멈춤을 새로 관측했을 때만 표본 시각을 갱신한다.
    fn update(&mut self, cursor: Option<LogicalPoint>, dt: f64) -> bool {
        if cursor != self.last {
            let elapsed = self.still_sec + dt;
            self.fast = false;
            if let (Some(prev), Some(next)) = (self.last, cursor) {
                if dt > 0.0 && elapsed <= MOVE_MAX_GAP_SEC {
                    self.fast = (next.x - prev.x).hypot(next.y - prev.y) >= STOP_FAST_SPEED * elapsed;
                    self.gaps.rotate_left(1);
                    self.gaps[3] = self.still_ticks.min(u8::MAX.into()) as u8;
                } else {
                    self.gaps = [0; 4];
                }
            } else {
                self.gaps = [0; 4];
            }
            self.last = cursor;
            self.moving = cursor.is_some();
            self.still_ticks = 0;
            self.still_sec = 0.0;
            return true;
        }
        if dt <= 0.0 || cursor.is_none() {
            return false;
        }
        // 멈춤을 보낸 뒤에도 다음 이동까지의 시간을 재서 긴 정지를 고속 구간에서 제외한다.
        self.still_sec += dt;
        self.still_ticks = self.still_ticks.saturating_add(1);
        if !self.moving {
            return false;
        }
        let (ticks, seconds) = if self.fast && self.still_sec <= MOVE_MAX_GAP_SEC {
            (u32::from(*self.gaps.iter().max().unwrap()) + 1, STOP_FAST_MIN_SEC)
        } else {
            (STOP_DEBOUNCE_MIN_TICKS, STOP_DEBOUNCE_MIN_SEC)
        };
        if self.still_ticks >= ticks && self.still_sec + STOP_DEBOUNCE_EPS_SEC >= seconds {
            self.moving = false;
            return true;
        }
        false
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct ZoomEmitKey {
    session: u64,
    monitor_id: u32,
    monitor_index: usize,
    lang: Lang,
    target_bits: u64,
    vp_grid: (i32, i32, i32, i32),
    vp_exact_settled: bool,
    cursor_css_bits: Option<(u64, u64)>,
    /// 속도·입력 간격에 따라 확정된 움직임·멈춤 상태.
    moving: bool,
    cursor_style: &'static str,
    show_minimap: bool,
    locked: bool,
}

/// 숨김 확인을 재시도하는 동안 직접 호출된 화면 캡처에도 같은 오류를 전달한다.
struct UnconfirmedZoom(String);

impl crate::ScreenSource for UnconfirmedZoom {
    fn capture(&mut self, _: &ink_domain::geometry::MonitorLayout) -> Result<Vec<crate::Frame>, String> {
        Err(self.0.clone())
    }
}

pub struct ZoomState {
    pub(crate) hide_pending: bool,
    screen_before_timeout: Option<Box<dyn crate::ScreenSource>>,
    click_draw_advertised: bool,
    pub(crate) magnifier: Box<dyn Magnifier>,
    pub(crate) view: Option<LiveZoomView>,
    /// `ZoomDraw` 동안 일시 정지해 둔 확대 상태
    pub(crate) suspended: Option<SuspendedZoom>,
    /// 그 모니터 배율(CSS px 환산)
    pub(crate) monitor_scale: f64,
    pub(crate) monitor_index: usize,
    pub(crate) monitor_label: String,
    pub(crate) monitor_label_lang: Option<Lang>,
    /// 마지막 틱의 커서(후광 자리)
    pub(crate) cursor: PhysPoint,
    /// `cursor`를 읽은 벽시계 시각(epoch ms) — HUD 지연 보상 기준
    pub(crate) cursor_t: f64,
    /// 마지막 유효 커서 이동(또는 확정 멈춤) 표본 시각(epoch ms)
    pub(crate) cursor_sample_t: f64,
    cursor_motion: CursorMotion,
    /// 휠 훅이 찍은 커서 좌표(다음 틱 1회 보간 피벗에 우선 사용)
    pub(crate) pending_cursor: Option<PhysPoint>,
    /// 확대 중에만 잡은 키: 칸 → 가속기
    pub(crate) keys: BTreeMap<String, String>,
    pub(crate) last_tick: Option<Instant>,
    /// 마지막으로 보낸 HUD 상태의 값 비교 키(같으면 할당 없이 즉시 반환)
    pub(crate) last_sent_key: Option<ZoomEmitKey>,
    pub(crate) settings_cache: ZoomSettingsCache,
    pub(crate) cached_scale_target_bits: u64,
    pub(crate) cached_scale_label: String,
    hud_state: LiveZoomState,
    pub(crate) entered: Option<Instant>,
    pub(crate) ticks: u64,
    pub(crate) emit_cursor_move: u64,
    pub(crate) emit_stop: u64,
    pub(crate) emit_minimap: u64,
    pub(crate) emit_other: u64,
    pub(crate) start_scale: f64,
    pub(crate) max_scale: f64,
    pub(crate) zoom_draw_used: bool,
    pub(crate) lock_used: bool,
    /// 부드러운 축소 종료 애니메이션 진행 중 여부 (`1.0×` 수렴 시 최종 정리)
    pub(crate) exiting: bool,
    pub(crate) exiting_since: Option<Instant>,
}

impl Default for ZoomState {
    fn default() -> Self {
        ZoomState {
            hide_pending: false,
            screen_before_timeout: None,
            click_draw_advertised: false,
            magnifier: Box::new(NoMagnifier),
            view: None,
            suspended: None,
            monitor_scale: 1.0,
            monitor_index: 0,
            monitor_label: String::new(),
            monitor_label_lang: None,
            cursor: PhysPoint::default(),
            cursor_t: 0.0,
            cursor_sample_t: 0.0,
            cursor_motion: CursorMotion::default(),
            pending_cursor: None,
            keys: BTreeMap::new(),
            last_tick: None,
            last_sent_key: None,
            settings_cache: ZoomSettingsCache::default(),
            cached_scale_target_bits: u64::MAX,
            cached_scale_label: String::new(),
            hud_state: LiveZoomState {
                session: 0,
                monitor_id: 0,
                monitor_label: String::new(),
                scale: 1.0,
                scale_label: String::new(),
                viewport: ink_domain::zoom::NormRect { x: 0.0, y: 0.0, w: 1.0, h: 1.0 },
                monitor_scale: 1.0,
                cursor_css: None,
                cursor_style: String::new(),
                show_minimap: true,
                locked: false,
                sample_t: 0.0,
            },
            entered: None,
            ticks: 0,
            emit_cursor_move: 0,
            emit_stop: 0,
            emit_minimap: 0,
            emit_other: 0,
            start_scale: 1.0,
            max_scale: 1.0,
            zoom_draw_used: false,
            lock_used: false,
            exiting: false,
            exiting_since: None,
        }
    }
}

fn ms(d: std::time::Duration) -> f64 {
    d.as_secs_f64() * 1000.0
}

impl InkService {
    /// 돋보기 어댑터를 꽂는다(기본 = `NoMagnifier`). `Ports`를 바꾸지 않으려고 따로 받는다.
    pub fn set_magnifier(&mut self, magnifier: Box<dyn Magnifier>) {
        self.end_zoom();
        self.end_suspended_zoom(false);
        if !self.confirm_zoom_hidden() {
            self.demote_zoom_linked_draw_if_active();
            return;
        }
        self.zoom.magnifier = magnifier;
        self.zoom.magnifier.set_share_compat(self.settings.bool("zoom.shareCompat"));
        self.zoom.magnifier.prewarm();
    }

    /// `zoom.shareCompat` 변경·되돌리기·가져오기 직후 어댑터 공유 정책·예열·활성 세션을 즉시 동기화한다.
    pub(crate) fn on_zoom_share_compat_changed(&mut self) {
        let compat = self.settings.bool("zoom.shareCompat");
        if let Mode::LiveZoom { session, .. } = self.mode {
            if !self.zoom.exiting {
                if let Some(view) = self.zoom.view {
                    let cfg = self.sync_zoom_settings();
                    let frame = MagnifierFrame {
                        session,
                        monitor_id: view.monitor_id,
                        source: view.source,
                        viewport: view.viewport,
                        locked: view.pan_state == PanState::Locked,
                        crisp_text: cfg.crisp_text,
                    };
                    if let Err(e) = self.zoom.magnifier.reconfigure_share_compat(view.monitor_bounds, frame, compat) {
                        log::warn!("live zoom shareCompat reconfigure failed: {e}");
                        self.end_zoom_internal(true);
                        self.notify_zoom_stopped(&e);
                        return;
                    }
                    self.emit_zoom();
                    return;
                }
            }
        }
        self.zoom.magnifier.set_share_compat(compat);
        if !self.zooming() && self.zoom.suspended.is_none() {
            self.zoom.magnifier.prewarm();
        }
    }

    pub fn zoom_view(&self) -> Option<LiveZoomView> {
        self.zoom.view.filter(|_| self.zooming())
    }

    /// 부드러운 축소 종료 애니메이션이 진행 중인지.
    pub fn zoom_exiting(&self) -> bool {
        self.zooming() && self.zoom.exiting
    }

    /// 5.3에 넘길 값(확대 중이고 종료 애니메이션 중이 아닐 때만).
    pub fn zoom_handoff(&self) -> Option<ZoomHandoff> {
        if self.zoom.exiting {
            return None;
        }
        let v = self.zoom_view()?;
        let (s, tx, ty) = zoom::to_draw_transform(&v, self.zoom.monitor_scale);
        Some(ZoomHandoff { monitor_id: v.monitor_id, source: v.source, scale: v.scale, s, tx, ty })
    }

    fn zooming(&self) -> bool {
        matches!(self.mode, Mode::LiveZoom { .. })
    }

    /// 트레이·명령에서 시작(단축키가 꺼져 있어도). 확대 중이면 새로 시작한다(캡처 메뉴와 같은 규칙).
    pub fn start_zoom(&mut self) {
        self.end_zoom_internal(false);
        self.end_capture_quiet();
        // 판서 중이면 판서를 끝내고(보관은 늦은 끝으로) 확대로 — 판서 중 Alt+2와 같다(이어받기 일꾼이 찾은 버그)
        self.end_draw_for_switch();
        self.begin_zoom(Instant::now());
    }

    /// `on_hotkey_at`이 먼저 묻는다. `None` = 확대와 무관하거나 확대를 끝낸 뒤 원래 처리로 넘김.
    pub(crate) fn zoom_hotkey(&mut self, slot: &str, pressed: Instant) -> Option<HotkeyOutcome> {
        // 유휴 모드에서 바로 오버레이를 여는 키도 직전 종료의 숨김을 확인한다.
        // 단, 비동기 녹화 시작/진행/마무리 중 F3 중지 키는 숨김 관문에 가로채이지 않고 통과한다.
        if self.zoom.hide_pending
            && self.zoom.suspended.is_none()
            && !(slot == "record" && self.recording_busy())
            && matches!(ink_domain::mode::on_hotkey(&self.mode, slot, self.now_ms()), ink_domain::mode::ModeCommand::Start(_) | ink_domain::mode::ModeCommand::StartDraw(_))
            && self.hotkeys_enabled
            && self.registered.contains_key(slot)
        {
            return self.pass_after_zoom_hidden();
        }
        let cmd = zoom::on_hotkey(&self.mode, slot)?;
        // 전역 칸은 서비스가 등록한 것만(단축키를 잠시 껐으면 무시), 확대 안 키는 확대 중 잡은 것만
        let allowed = if ZOOM_KEYS.contains(&slot) { self.zoom.keys.contains_key(slot) } else { self.hotkeys_enabled && self.registered.contains_key(slot) };
        if !allowed {
            return None;
        }
        match cmd {
            ZoomCommand::Start => self.begin_zoom(pressed),
            ZoomCommand::SwitchFromCapture => {
                self.end_capture_quiet();
                self.begin_zoom(pressed);
            }
            ZoomCommand::End => {
                if self.zoom.exiting {
                    if slot == zoom::ZOOM_SLOT {
                        self.cancel_exit_and_reenter();
                    } else {
                        self.end_zoom_internal(true);
                    }
                } else {
                    self.begin_exit_zoom();
                }
            }
            ZoomCommand::EndThenPass => {
                // 다음 모드가 곧 화면을 찍는다(F1·F2·F3·직전 판서 열기) — 돋보기가 사라진 뒤에 넘긴다
                self.end_zoom_internal(false);
                if slot == "record" && self.recording_busy() {
                    return None;
                }
                return self.pass_after_zoom_hidden();
            }
            ZoomCommand::CaptureRegion | ZoomCommand::CaptureQuick => {
                if self.zoom.exiting {
                    self.end_zoom_internal(false);
                    return self.pass_after_zoom_hidden();
                }
                if cmd == ZoomCommand::CaptureQuick {
                    return Some(self.capture_quick_during_zoom());
                }
                return Some(self.capture_region_during_zoom(pressed));
            }
            ZoomCommand::ToDraw => {
                if self.zoom.exiting {
                    self.end_zoom_internal(false);
                    return self.pass_after_zoom_hidden();
                }
                self.zoom_to_draw(pressed);
                return Some(HotkeyOutcome::Draw);
            }
        }
        Some(HotkeyOutcome::Zoom)
    }

    pub(crate) fn pass_after_zoom_hidden(&mut self) -> Option<HotkeyOutcome> {
        if self.confirm_zoom_hidden() {
            return None;
        }
        self.notify_zoom_hide_pending();
        Some(HotkeyOutcome::Ignored)
    }

    fn notify_zoom_stopped(&mut self, error: &str) {
        if error.starts_with(ZOOM_HIDE_PENDING) {
            self.notify_zoom_hide_pending();
        } else {
            self.island(IslandEvent::new(IslandKind::Problem, self.t("island.zoom.stopped")).detail(self.t("island.zoom.stoppedDetail")));
        }
    }

    pub(crate) fn notify_zoom_hide_pending(&mut self) {
        self.island(IslandEvent::new(IslandKind::Problem, self.t("island.capture.screenError")).detail(self.t("island.zoom.hidePending")));
    }

    /// 확대 중 판서는 돋보기를 웜 유지(`pause`)한 채 그 모니터와 배율·원본을 이어받아 `ZoomDraw`로 진입한다.
    pub(crate) fn zoom_to_draw(&mut self, pressed: Instant) {
        self.pause_zoom_for_draw(pressed, None);
    }

    /// `LiveZoom` 좌클릭 또는 `Alt+1`: 돋보기 파이프라인을 웜 일시 정지하고 `ZoomDraw`(`zoom_linked = true`)로 진입한다.
    pub(crate) fn pause_zoom_for_draw(&mut self, pressed: Instant, cursor: Option<PhysPoint>) {
        self.pause_zoom_for_draw_with_action(pressed, cursor, None);
    }

    pub(crate) fn pause_zoom_for_draw_with_action(
        &mut self,
        pressed: Instant,
        cursor: Option<PhysPoint>,
        initial_action: Option<String>,
    ) {
        if self.zoom.exiting {
            self.zoom.magnifier.cancel_transition();
            return;
        }
        let Mode::LiveZoom { session: zoom_session, .. } = self.mode else {
            self.zoom.magnifier.cancel_transition();
            return;
        };
        let Some(mut view) = self.zoom.view.take() else {
            self.zoom.magnifier.cancel_transition();
            return;
        };
        if let Some(c) = cursor {
            self.zoom.cursor = c;
        }
        self.zoom.zoom_draw_used = true;
        self.zoom.lock_used = true;
        zoom::lock_view(&mut view);
        let (s, tx, ty) = zoom::to_draw_transform(&view, self.zoom.monitor_scale);
        let t = Instant::now();
        let (frame, pause_res) = self.zoom.magnifier.pause_snapshot();
        let hide_ms = ms(t.elapsed());
        let (warm_paused, backdrop_visible) = match pause_res {
            Ok(PauseOutcome::FrozenBackdrop) => (true, true),
            Ok(PauseOutcome::HiddenWarm) => (true, false),
            Ok(PauseOutcome::StoppedFallback) => (false, false),
            Err(error) => {
                // 고정이 실패해도 판서는 연다: 돋보기를 멈추고 사라진 것을 확인한 뒤 깨끗한 화면을 새로 찍는다(같은 확대 위치).
                if !self.recover_failed_zoom_pause("draw", &error) {
                    self.end_zoom_internal(true);
                    self.notify_zoom_hide_pending();
                    return;
                }
                (false, false)
            }
        };
        self.unregister_zoom_keys();
        let layout_fingerprint = self.ports.monitors.layout().fingerprint();
        let share_compat = self.settings.bool("zoom.shareCompat");
        self.zoom.suspended = Some(SuspendedZoom {
            zoom_session,
            monitor_id: view.monitor_id,
            monitor_scale: self.zoom.monitor_scale,
            monitor_index: self.zoom.monitor_index,
            view,
            layout_fingerprint,
            share_compat,
            backdrop_visible,
            warm_paused,
            paused_at: Instant::now(),
        });
        self.zoom.pending_cursor = None;
        self.zoom.last_tick = None;
        self.zoom.last_sent_key = None;
        self.ports.notifier.zoom(None);
        // `LiveZoom → ZoomDraw` 전환에서는 `IslandKind::End`를 발행하지 않아 섬이 스프링 모핑으로 이어진다.
        self.ports.overlay.set_keep_warm(true);
        let start = DrawStart {
            monitor_id: Some(view.monitor_id),
            frame,
            view: DrawViewTransform { s, tx, ty },
            source: DrawSource::Zoom { hide_ms, reused: false },
            zoom_linked: true,
            initial_action,
            ..Default::default()
        };
        self.begin_draw_with(DrawKind::Draw, pressed, start);
    }

    /// `ZoomDraw` 우클릭 복귀: 판서 중 바뀐 확대·팬을 역변환해 일시 정지 중이던 `LiveZoom`으로 즉시 복귀한다.
    pub(crate) fn resume_zoom_from_draw(&mut self, draw_session: u64, view_override: Option<DrawViewTransform>) {
        let Some(mut sus) = self.zoom.suspended.take() else {
            self.close_draw_with(false);
            self.flush_deferred_pins();
            return;
        };
        let same_layout = self.ports.monitors.layout().fingerprint() == sus.layout_fingerprint;
        if same_layout {
            if let Some(v) = view_override {
                zoom::apply_draw_transform_and_resume(&mut sus.view, sus.monitor_scale, v.s, v.tx, v.ty);
            } else {
                zoom::unlock_view(&mut sus.view);
            }
        }
        let _ = self.resume_suspended_zoom_session(sus, Some(draw_session), false);
    }

    /// `LiveZoom` 중 `F1` 캡처 종료·취소 후 원래 확대 상태(`Following`/`Locked` 포함)로 복귀한다.
    /// 방금 만들어진 캡처 프리뷰 카드를 지우지 않기 위해 `dismiss_capture_toast()`는 절대 부르지 않는다.
    pub(crate) fn resume_zoom_from_capture(&mut self) {
        let Some(mut sus) = self.zoom.suspended.take() else { return };
        if sus.view.pan_state == PanState::Following {
            sus.view.cancel_enter();
            sus.view.reengage_remaining_sec = zoom::REENGAGE_BLEND_SEC;
        }
        let _ = self.resume_suspended_zoom_session(sus, None, true);
    }

    fn resume_suspended_zoom_session(
        &mut self,
        sus: SuspendedZoom,
        closing_draw_session: Option<u64>,
        preserve_pan_state: bool,
    ) -> bool {
        let t0 = Instant::now();
        let layout = self.ports.monitors.layout();
        let cursor = self.ports.monitors.cursor();
        let same_layout = layout.fingerprint() == sus.layout_fingerprint;
        let mon = same_layout.then(|| layout.monitors.iter().find(|m| m.id == sus.monitor_id)).flatten().cloned();
        let Some(mon) = mon else {
            log::warn!("zoom return: monitor/layout changed — ending");
            if let Some(ds) = closing_draw_session {
                self.ports.overlay.hide(ds);
                self.clear_active_draw_fields();
            }
            self.ports.overlay.set_keep_warm(false);
            self.stop_zoom_device();
            self.emit_live_zoom_finished();
            self.transition_to_rest(crate::mode_coordinator::ModeTransitionOpts::end_island());
            self.flush_deferred_pins();
            self.island(IslandEvent::new(IslandKind::Info, self.t("island.draw.displayChanged")));
            self.emit_state();
            return false;
        };

        let next_session = self.session_seq + 1;
        let crisp_text = self.settings.bool("zoom.crispText");
        let share_compat = self.settings.bool("zoom.shareCompat");
        let locked = preserve_pan_state && sus.view.pan_state == PanState::Locked;
        let frame = MagnifierFrame {
            session: next_session,
            monitor_id: mon.id,
            source: sus.view.source,
            viewport: sus.view.viewport,
            locked,
            crisp_text,
        };
        let need_cold = !sus.warm_paused || share_compat != sus.share_compat;
        let mut resumed_warm = false;
        let mut ok = false;
        if !need_cold {
            let overlay_hint = closing_draw_session.and_then(|_| self.ports.overlay.overlay_window_handle(mon.id));
            match self.zoom.magnifier.resume_frame(frame, overlay_hint) {
                Ok(()) => {
                    if let Some(ds) = closing_draw_session {
                        self.ports.overlay.hide(ds);
                        self.clear_active_draw_fields();
                    }
                    match self.zoom.magnifier.finish_resume(frame) {
                        Ok(()) => {
                            ok = true;
                            resumed_warm = true;
                        }
                        Err(e) => {
                            log::warn!("zoom finish_resume failed ({e}) — retrying cold start");
                            self.stop_zoom_device();
                        }
                    }
                }
                Err(e) => {
                    log::warn!("zoom warm resume failed ({e}) — retrying cold start");
                    self.stop_zoom_device();
                }
            }
        } else {
            self.stop_zoom_device();
        }
        if !ok {
            if let Some(ds) = closing_draw_session {
                self.ports.overlay.hide(ds);
                self.clear_active_draw_fields();
            }
            self.zoom.magnifier.set_share_compat(share_compat);
            if let Err(e) = self.zoom.magnifier.start_frame(mon.bounds, frame) {
                self.zoom.hide_pending = true;
                log::warn!("zoom cold resume failed: {e}");
                self.ports.overlay.set_keep_warm(false);
                self.emit_live_zoom_finished();
                self.transition_to_rest(crate::mode_coordinator::ModeTransitionOpts::end_island());
                self.flush_deferred_pins();
                self.notify_zoom_stopped(&e);
                self.emit_state();
                return false;
            }
        }

        self.session_seq = next_session;
        self.mode = Mode::LiveZoom {
            session: next_session,
            monitor_id: mon.id,
            started_ms: self.epoch.elapsed().as_millis() as u64,
        };
        self.zoom.view = Some(sus.view);
        self.zoom.monitor_scale = mon.scale;
        self.zoom.monitor_index = layout.monitors.iter().position(|m| m.id == mon.id).unwrap_or(sus.monitor_index);
        let lang = self.lang();
        self.zoom.monitor_label = zoom::monitor_label_for(self.zoom.monitor_index, lang);
        self.zoom.monitor_label_lang = Some(lang);
        self.zoom.cursor = cursor;
        self.zoom.cursor_t = epoch_ms_now();
        self.zoom.cursor_sample_t = self.zoom.cursor_t;
        self.zoom.cursor_motion = CursorMotion::default();
        self.zoom.pending_cursor = None;
        self.zoom.last_tick = Some(Instant::now());
        self.zoom.last_sent_key = None;
        if self.zoom.entered.is_none() {
            self.zoom.entered = Some(Instant::now());
        }
        self.zoom.ticks = 0;
        self.zoom.emit_cursor_move = 0;
        self.zoom.emit_stop = 0;
        self.zoom.emit_minimap = 0;
        self.zoom.emit_other = 0;
        self.zoom.exiting = false;
        self.zoom.exiting_since = None;
        self.clear_zoom_hide_pending();
        self.zoom.click_draw_advertised = self.zoom.magnifier.supports_click_draw();
        self.register_zoom_keys();
        self.island(self.zoom_island(sus.view.scale));
        self.emit_state();
        self.emit_zoom();
        log::info!(
            "zoom return: total={:.1}ms from_session={} warm={} scale={:.2} locked={}",
            ms(t0.elapsed()),
            sus.zoom_session,
            resumed_warm,
            sus.view.scale,
            locked
        );
        true
    }

    pub(crate) fn sample_zoom_frame_for(viewport: zoom::ViewportF, orig: &crate::Frame) -> Option<crate::Frame> {
        let expected = (orig.width as usize).checked_mul(orig.height as usize).and_then(|p| p.checked_mul(4))?;
        if expected == 0 {
            return None;
        }
        // 테스트용 짧은 스텁 프레임(예: 64B)은 픽셀 리샘플링 없이 통과시키고, 실제 프레임은 엄격히 뷰포트로 샘플링한다.
        if orig.bgra.len() < expected {
            return (!orig.bgra.is_empty()).then(|| orig.clone());
        }
        let sampled = ink_domain::image::sample_viewport_bgra(
            &orig.bgra,
            (orig.width, orig.height),
            (viewport.ox, viewport.oy, viewport.scale),
            (orig.width, orig.height),
        );
        if sampled.len() != expected {
            return None;
        }
        Some(crate::Frame {
            monitor_id: orig.monitor_id,
            width: orig.width,
            height: orig.height,
            bgra: std::sync::Arc::new(sampled),
        })
    }

    /// `LiveZoom` 중 `F2`: `capture.quickMode`와 무관하게 확대를 유지한 채 현재 커서 모니터를 즉시 캡처한다.
    fn capture_quick_during_zoom(&mut self) -> HotkeyOutcome {
        if self.secure_blocked() {
            return HotkeyOutcome::Captured;
        }
        let Mode::LiveZoom { session: zoom_session, .. } = self.mode else {
            return HotkeyOutcome::Ignored;
        };
        let Some(view) = self.zoom.view else {
            return HotkeyOutcome::Ignored;
        };
        let layout = self.ports.monitors.layout();
        let cursor = self.ports.monitors.cursor();
        let Some(cursor_mon) = layout.monitor_at(cursor).or_else(|| layout.nearest(cursor)).cloned() else {
            self.island(IslandEvent::new(IslandKind::Problem, self.t("island.capture.screenError")));
            return HotkeyOutcome::Captured;
        };
        if cursor_mon.id != view.monitor_id {
            match self.ports.screen.capture(&ink_domain::geometry::MonitorLayout::new(vec![cursor_mon.clone()])) {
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
                Err(e) if e.starts_with(crate::NO_SCREEN_PERMISSION) => {
                    log::warn!("zoom F2 capture failed: {e}");
                    self.island(self.no_screen_permission_island());
                }
                other => {
                    log::warn!("zoom F2 capture failed: {}", other.err().as_deref().unwrap_or("no frames"));
                    self.island(IslandEvent::new(IslandKind::Problem, self.t("island.capture.screenError")));
                }
            }
            return HotkeyOutcome::Captured;
        }

        let mon_w = cursor_mon.bounds.w.max(0) as u32;
        let mon_h = cursor_mon.bounds.h.max(0) as u32;
        if let Some(zoomed) = self
            .zoom
            .magnifier
            .original_frame()
            .filter(|f| f.monitor_id == cursor_mon.id && f.width == mon_w && f.height == mon_h)
            .and_then(|orig| Self::sample_zoom_frame_for(view.viewport, &orig))
        {
            self.capture_rect_with_frames(
                cursor_mon.bounds,
                layout,
                vec![zoomed],
                true,
                crate::state::CaptureToastSource::QuickScreen,
                view.scale > 1.001,
            );
            return HotkeyOutcome::Captured;
        }

        // 폴백: 원본 프레임이 없으면 돋보기를 잠시 내려 모니터를 찍은 뒤 같은 확대 상태로 즉시 복귀
        let (paused_orig, pause_res) = self.zoom.magnifier.pause_snapshot();
        let warm_paused = match pause_res {
            Ok(PauseOutcome::FrozenBackdrop) => {
                self.zoom.magnifier.hide_paused();
                true
            }
            Ok(PauseOutcome::HiddenWarm) => true,
            Ok(PauseOutcome::StoppedFallback) => false,
            Err(error) => {
                if !self.recover_failed_zoom_pause("F2", &error) {
                    self.end_zoom_internal(true);
                    self.notify_zoom_hide_pending();
                    return HotkeyOutcome::Ignored;
                }
                false
            }
        };
        let paused_zoomed = paused_orig
            .filter(|f| f.monitor_id == cursor_mon.id && f.width == mon_w && f.height == mon_h)
            .and_then(|orig| Self::sample_zoom_frame_for(view.viewport, &orig));
        let zoomed_frame = if let Some(z) = paused_zoomed {
            Ok(z)
        } else {
            self.zoom.hide_pending = true;
            if !self.confirm_zoom_hidden_for_handoff() {
                self.end_zoom_internal(true);
                self.notify_zoom_hide_pending();
                return HotkeyOutcome::Ignored;
            }
            match self.ports.screen.capture(&ink_domain::geometry::MonitorLayout::new(vec![cursor_mon.clone()])) {
                Ok(frames) => match frames
                    .into_iter()
                    .find(|f| f.monitor_id == cursor_mon.id)
                    .and_then(|orig| Self::sample_zoom_frame_for(view.viewport, &orig))
                {
                    Some(z) => Ok(z),
                    None => Err("no frame".to_string()),
                },
                Err(e) => Err(e),
            }
        };

        let sus = SuspendedZoom {
            zoom_session,
            monitor_id: view.monitor_id,
            monitor_scale: self.zoom.monitor_scale,
            monitor_index: self.zoom.monitor_index,
            view,
            layout_fingerprint: layout.fingerprint(),
            share_compat: self.settings.bool("zoom.shareCompat"),
            backdrop_visible: false,
            warm_paused,
            paused_at: Instant::now(),
        };
        let _ = self.resume_suspended_zoom_session(sus, None, true);
        match zoomed_frame {
            Ok(frame) => {
                self.capture_rect_with_frames(
                    cursor_mon.bounds,
                    layout,
                    vec![frame],
                    true,
                    crate::state::CaptureToastSource::QuickScreen,
                    view.scale > 1.001,
                );
            }
            Err(e) if e.starts_with(crate::NO_SCREEN_PERMISSION) => {
                log::warn!("zoom F2 capture failed: {e}");
                self.island(self.no_screen_permission_island());
            }
            Err(e) => {
                log::warn!("zoom F2 capture failed: {e}");
                self.island(IslandEvent::new(IslandKind::Problem, self.t("island.capture.screenError")));
            }
        }
        HotkeyOutcome::Captured
    }

    /// `LiveZoom` 중 `F1`: 확대 상태(`Following`/`Locked` 포함)를 보존한 채 일시 정지하고 현재 확대 화면으로 영역 캡처에 진입한다.
    fn capture_region_during_zoom(&mut self, pressed: Instant) -> HotkeyOutcome {
        if self.secure_blocked() {
            return HotkeyOutcome::Captured;
        }
        let Mode::LiveZoom { session: zoom_session, .. } = self.mode else {
            return HotkeyOutcome::Ignored;
        };
        let Some(view) = self.zoom.view else {
            return HotkeyOutcome::Ignored;
        };
        let layout = self.ports.monitors.layout();
        let Some(mon) = layout.monitors.iter().find(|m| m.id == view.monitor_id).cloned() else {
            self.end_zoom_internal(true);
            self.island(IslandEvent::new(IslandKind::Problem, self.t("island.capture.screenError")));
            return HotkeyOutcome::Captured;
        };
        let mon_w = mon.bounds.w.max(0) as u32;
        let mon_h = mon.bounds.h.max(0) as u32;
        let cached_orig = self
            .zoom
            .magnifier
            .original_frame()
            .filter(|f| f.monitor_id == mon.id && f.width == mon_w && f.height == mon_h);

        let (paused_orig, pause_res) = self.zoom.magnifier.pause_snapshot();
        let (warm_paused, backdrop_was_visible) = match pause_res {
            Ok(PauseOutcome::FrozenBackdrop) => {
                self.zoom.magnifier.hide_paused();
                (true, true)
            }
            Ok(PauseOutcome::HiddenWarm) => (true, false),
            Ok(PauseOutcome::StoppedFallback) => (false, false),
            Err(error) => {
                if !self.recover_failed_zoom_pause("F1", &error) {
                    self.end_zoom_internal(true);
                    self.notify_zoom_hide_pending();
                    return HotkeyOutcome::Ignored;
                }
                (false, false)
            }
        };
        let orig = paused_orig
            .filter(|f| f.monitor_id == mon.id && f.width == mon_w && f.height == mon_h)
            .or(cached_orig);

        if orig.is_none() || !warm_paused || (backdrop_was_visible && layout.monitors.len() > 1) {
            self.zoom.hide_pending = true;
            if !self.confirm_zoom_hidden_for_handoff() {
                self.end_zoom_internal(true);
                self.notify_zoom_hide_pending();
                return HotkeyOutcome::Ignored;
            }
        }
        let pre_frames = match orig {
            Some(f) => match Self::sample_zoom_frame_for(view.viewport, &f) {
                Some(zf) => vec![zf],
                None => {
                    self.end_zoom_internal(true);
                    self.island(IslandEvent::new(IslandKind::Problem, self.t("island.capture.screenError")));
                    return HotkeyOutcome::Captured;
                }
            },
            None => match self.ports.screen.capture(&layout) {
                Ok(frames) => {
                    let mut out = Vec::with_capacity(frames.len());
                    let mut zoomed_ok = false;
                    for f in frames {
                        if f.monitor_id == mon.id {
                            let Some(zf) = Self::sample_zoom_frame_for(view.viewport, &f) else {
                                self.end_zoom_internal(true);
                                self.island(IslandEvent::new(IslandKind::Problem, self.t("island.capture.screenError")));
                                return HotkeyOutcome::Captured;
                            };
                            out.push(zf);
                            zoomed_ok = true;
                        } else {
                            out.push(f);
                        }
                    }
                    if !zoomed_ok {
                        self.end_zoom_internal(true);
                        self.island(IslandEvent::new(IslandKind::Problem, self.t("island.capture.screenError")));
                        return HotkeyOutcome::Captured;
                    }
                    out
                }
                Err(e) if e.starts_with(crate::NO_SCREEN_PERMISSION) => {
                    log::warn!("zoom F1 capture failed: {e}");
                    self.end_zoom_internal(true);
                    self.island(self.no_screen_permission_island());
                    return HotkeyOutcome::Captured;
                }
                other => {
                    log::warn!("zoom F1 capture failed: {}", other.err().as_deref().unwrap_or("no frames"));
                    self.end_zoom_internal(true);
                    self.island(IslandEvent::new(IslandKind::Problem, self.t("island.capture.screenError")));
                    return HotkeyOutcome::Captured;
                }
            },
        };

        if warm_paused {
            self.zoom.magnifier.mark_draw_visible();
        }
        self.zoom.view = None;
        self.unregister_zoom_keys();
        self.zoom.pending_cursor = None;
        self.zoom.last_tick = None;
        self.zoom.last_sent_key = None;
        self.ports.notifier.zoom(None);
        self.zoom.suspended = Some(SuspendedZoom {
            zoom_session,
            monitor_id: view.monitor_id,
            monitor_scale: self.zoom.monitor_scale,
            monitor_index: self.zoom.monitor_index,
            view,
            layout_fingerprint: layout.fingerprint(),
            share_compat: self.settings.bool("zoom.shareCompat"),
            backdrop_visible: false,
            warm_paused,
            paused_at: Instant::now(),
        });
        self.transition_to_rest(crate::mode_coordinator::ModeTransitionOpts::mode_only());
        self.cap.return_target = Some(crate::capture::CaptureReturnTarget::LiveZoom);
        let mut synthetic = std::collections::BTreeSet::new();
        if view.scale > 1.001 {
            synthetic.insert(mon.id);
        }
        if !self.begin_capture_with_frames(
            ink_domain::snapshot::CaptureKind::Region,
            pressed,
            "hotkey",
            false,
            pre_frames,
            synthetic,
        ) {
            if let Some(target) = self.cap.return_target.take() {
                self.discard_capture_return_target(target);
            }
            self.flush_deferred_pins();
        }
        HotkeyOutcome::Captured
    }

    /// `ZoomDraw` 종료/전환 시 일시 정지 중이던 확대 자원을 정리한다.
    pub(crate) fn end_suspended_zoom(&mut self, settle_hidden: bool) {
        self.ports.overlay.set_keep_warm(false);
        let Some(_) = self.zoom.suspended.take() else { return };
        self.stop_zoom_device();
        self.emit_live_zoom_finished();
        if settle_hidden {
            self.confirm_zoom_hidden();
        }
    }

    /// 일시 정지된 확대 세션 번호(세대 타이머 식별용).
    pub fn suspended_zoom_session(&self) -> Option<u64> {
        self.zoom.suspended.as_ref().map(|s| s.zoom_session)
    }

    /// 지정한 확대 세션 세대에 해당하는 동결 배경만 내린다(이전 판서 타이머가 새 세션을 건드리지 않게 보호).
    pub fn hide_paused_zoom_for_session(&mut self, zoom_session: u64) -> bool {
        let Some(sus) = self.zoom.suspended.as_mut() else { return false };
        if sus.zoom_session == zoom_session && sus.backdrop_visible {
            sus.backdrop_visible = false;
            self.zoom.magnifier.hide_paused();
            return true;
        }
        false
    }

    /// UI `draw_ready`가 400 ms 안에 오지 않을 때 동결 배경 창 고착을 막는 안전 타임아웃.
    pub fn hide_paused_zoom_if_stale(&mut self) {
        let Some(sus) = self.zoom.suspended.as_mut() else { return };
        if sus.backdrop_visible && sus.paused_at.elapsed() >= std::time::Duration::from_millis(400) {
            sus.backdrop_visible = false;
            self.zoom.magnifier.hide_paused();
        }
    }

    fn stop_zoom_device(&mut self) {
        self.zoom.magnifier.stop();
        self.zoom.hide_pending = true;
    }

    /// 판서·캡처 전환에서 돋보기 고정(`pause_snapshot`)이 실패했을 때(예: 큰 화면에서 고정 명령이 시간 예산을 넘김).
    /// 돋보기를 멈추고 화면에서 사라진 것을 확인하면 `true` — 호출자는 `StoppedFallback`처럼 깨끗한 화면을 새로 찍어 이어 간다.
    /// 사라짐을 확인하지 못하면 `false`(확대 화면이 섞인 캡처를 막는다).
    fn recover_failed_zoom_pause(&mut self, what: &str, error: &str) -> bool {
        log::warn!("zoom {what} pause failed: {error} — stopping the magnifier for a clean capture");
        self.track_error("zoom", "pause_failed");
        self.stop_zoom_device();
        self.confirm_zoom_hidden_for_handoff()
    }

    /// 확대에서 판서·F1·F2로 넘어가며 화면을 새로 찍기 전의 숨김 확인. 돋보기 스레드가 앞선 고정·숨김 명령을
    /// 아직 처리하는 중이면(큰 화면·바쁜 GPU) 첫 응답이 프레임 예산을 넘길 수 있어, 바로 실패로 끝내지 않고 잠깐 더 기다린다.
    /// 끝내 확인하지 못하면 `false`(확대 화면이 섞인 캡처를 막는다)와 오류 통계를 남긴다.
    pub(crate) fn confirm_zoom_hidden_for_handoff(&mut self) -> bool {
        const WAIT: std::time::Duration = std::time::Duration::from_millis(600);
        let deadline = Instant::now() + WAIT;
        while self.zoom.hide_pending && Instant::now() < deadline {
            // 첫 호출이 숨김을 보내고, 다음 호출들은 늦게 온 응답만 확인한다.
            if self.zoom.magnifier.wait_hidden().is_ok() {
                self.clear_zoom_hide_pending();
                return true;
            }
            std::thread::sleep(std::time::Duration::from_millis(16));
        }
        if self.confirm_zoom_hidden() {
            return true;
        }
        self.track_error("zoom", "hide_unconfirmed");
        false
    }

    fn clear_zoom_hide_pending(&mut self) {
        if let Some(screen) = self.zoom.screen_before_timeout.take() {
            self.ports.screen = screen;
        }
        self.zoom.hide_pending = false;
    }

    pub(crate) fn confirm_zoom_hidden(&mut self) -> bool {
        if !self.zoom.hide_pending {
            return true;
        }
        match self.zoom.magnifier.wait_hidden() {
            Ok(()) => {
                self.clear_zoom_hide_pending();
                true
            }
            Err(error) => {
                log::warn!("zoom hide unconfirmed: {error}");
                if self.zoom.screen_before_timeout.is_none() {
                    let blocked = Box::new(UnconfirmedZoom(error));
                    self.zoom.screen_before_timeout = Some(std::mem::replace(&mut self.ports.screen, blocked));
                }
                false
            }
        }
    }

    pub(crate) fn end_zoom_settled(&mut self) -> bool {
        if self.zooming() {
            self.end_zoom_internal(false);
        } else if self.zoom.suspended.is_some() {
            self.end_suspended_zoom(false);
        }
        self.confirm_zoom_hidden()
    }

    pub(crate) fn prepare_zoom_for_capture(&mut self) -> bool {
        if self.end_zoom_settled() {
            return true;
        }
        self.dismiss_capture_toast();
        if let Some((_, target)) = self.cap.deferred_return_for_save_as.take() {
            self.discard_capture_return_target(target);
        }
        self.demote_zoom_linked_draw_if_active();
        self.notify_zoom_hide_pending();
        false
    }

    /// 커서 모니터에 돋보기를 띄운다. 실패하면 모드는 그대로(쉬는 중).
    fn begin_zoom(&mut self, pressed: Instant) {
        self.cancel_delay_quiet();
        if self.ports.probe.secure_desktop() {
            if !self.secure_notified {
                self.secure_notified = true;
                self.island(IslandEvent::new(IslandKind::Off, self.t("island.security")).variant("security"));
            }
            return;
        }
        self.dismiss_capture_toast();
        if let Some((_, target)) = self.cap.deferred_return_for_save_as.take() {
            self.discard_capture_return_target(target);
        }
        let t = Instant::now();
        let layout = self.ports.monitors.layout();
        let cursor = self.ports.monitors.cursor();
        let cursor_t = epoch_ms_now();
        let Some(monitor) = layout.monitor_at(cursor).or_else(|| layout.nearest(cursor)).cloned() else {
            self.island(IslandEvent::new(IslandKind::Problem, self.t("island.zoom.noScreen")));
            return;
        };
        let index = layout.monitors.iter().position(|m| m.id == monitor.id).unwrap_or(0);
        let start_scale = self.settings.get("zoom.startScale").and_then(|v| v.as_f64()).unwrap_or(LIVE_ZOOM_START);
        let view = LiveZoomView::enter(monitor.id, monitor.bounds, start_scale, cursor);
        let probe_ms = ms(t.elapsed());

        let next_session = self.session_seq + 1;
        let share_compat = self.settings.bool("zoom.shareCompat");
        let crisp_text = self.settings.bool("zoom.crispText");
        self.zoom.magnifier.set_share_compat(share_compat);
        let t_prepare = Instant::now();
        self.island(self.zoom_island_for(Some(view), view.target).with_stage(IslandStage::Prepare));
        let prepare_ms = ms(t_prepare.elapsed());
        let frame = MagnifierFrame {
            session: next_session,
            monitor_id: monitor.id,
            source: view.source,
            viewport: view.viewport,
            locked: view.pan_state == PanState::Locked,
            crisp_text,
        };
        let t = Instant::now();
        if let Err(e) = self.zoom.magnifier.start_frame(monitor.bounds, frame) {
            self.zoom.hide_pending = true;
            log::warn!("live zoom start failed: {e}");
            self.island(IslandEvent::new(IslandKind::End, "").with_stage(IslandStage::CancelPrepare));
            if e.starts_with(ZOOM_HIDE_PENDING) {
                self.notify_zoom_hide_pending();
                return;
            }
            let text = if e.starts_with(ZOOM_UNSUPPORTED) { self.t("island.zoom.unsupported") } else { self.t("island.zoom.startError") };
            self.island(IslandEvent::new(IslandKind::Problem, text));
            return;
        }
        let start_ms = ms(t.elapsed());

        // 확대 섬이 결과 섬을 덮는다 — [판서로]·되살리기로 쥐어 둔 프레임을 놓는다
        self.cap.handoff = None;
        self.clear_discarded_capture();
        self.session_seq = next_session;
        let session = self.session_seq;
        let lang = self.lang();
        self.mode = Mode::LiveZoom { session, monitor_id: monitor.id, started_ms: self.epoch.elapsed().as_millis() as u64 };
        self.zoom.view = Some(view);
        self.zoom.monitor_scale = monitor.scale;
        self.zoom.monitor_index = index;
        self.zoom.monitor_label = zoom::monitor_label_for(index, lang);
        self.zoom.monitor_label_lang = Some(lang);
        self.zoom.cursor = cursor;
        self.zoom.cursor_t = cursor_t;
        self.zoom.cursor_sample_t = cursor_t;
        self.zoom.cursor_motion = CursorMotion::default();
        self.zoom.pending_cursor = None;
        self.zoom.last_sent_key = None;
        self.zoom.entered = Some(pressed);
        self.zoom.ticks = 0;
        self.zoom.emit_cursor_move = 0;
        self.zoom.emit_stop = 0;
        self.zoom.emit_minimap = 0;
        self.zoom.emit_other = 0;
        self.zoom.start_scale = view.target;
        self.zoom.max_scale = view.target;
        self.zoom.zoom_draw_used = false;
        self.zoom.lock_used = false;
        self.zoom.exiting = false;
        self.zoom.exiting_since = None;
        self.clear_zoom_hide_pending();
        self.zoom.click_draw_advertised = self.zoom.magnifier.supports_click_draw();
        self.register_zoom_keys();
        self.island(self.zoom_island(view.target));
        self.emit_state();
        self.emit_zoom();
        // HUD·섬 초기 발행 뒤에 기준 시각을 찍어 첫 틱 dt가 과도하게 커지지 않게 한다.
        self.zoom.last_tick = Some(Instant::now());
        // 계측 줄(05 §9): 숫자만. 진입 = 단축키 → 돋보기 첫 그림
        log::info!(
            "mode enter zoom [{} ms] (probe {}, prepare {}, magnifier {}, scale {}, monitors {})",
            ms(pressed.elapsed()).round() as i64,
            probe_ms.round() as i64,
            prepare_ms.round() as i64,
            start_ms.round() as i64,
            view.target,
            layout.monitors.len()
        );
    }

    /// 사용자 종료(Alt+2·Esc): 이미 `1.0×` 부근이면 즉시 끝내고, 확대 중이면 `1.0×`까지 부드럽게 축소한 뒤 정리한다.
    fn begin_exit_zoom(&mut self) {
        if !self.zooming() {
            self.end_suspended_zoom(false);
            return;
        }
        if self.zoom.exiting {
            self.end_zoom_internal(true);
            return;
        }
        let already_unit = self.zoom.view.is_none_or(|v| v.scale <= zoom::LIVE_ZOOM_MIN + zoom::EXIT_SCALE_SNAP);
        if already_unit {
            self.end_zoom_internal(true);
            return;
        }
        self.zoom.exiting = true;
        self.zoom.exiting_since = Some(Instant::now());
        self.zoom.pending_cursor = None;
        if let Some(ref mut v) = self.zoom.view {
            v.cancel_enter();
            v.target = zoom::LIVE_ZOOM_MIN;
            v.reengage_remaining_sec = 0.0;
        }
        self.zoom.last_sent_key = None;
        self.ports.notifier.zoom(None);
        self.island(IslandEvent::new(IslandKind::End, ""));
        self.zoom.last_tick = Some(Instant::now());
    }

    /// 부드러운 종료 애니메이션 도중 `Alt+2`를 다시 누르면 종료를 취소하고 현재 배율에서 자연스럽게 다시 확대한다.
    fn cancel_exit_and_reenter(&mut self) {
        self.zoom.exiting = false;
        self.zoom.exiting_since = None;
        let start_scale = self.settings.get("zoom.startScale").and_then(|v| v.as_f64()).unwrap_or(LIVE_ZOOM_START);
        let target = if start_scale.is_finite() {
            start_scale.clamp(zoom::LIVE_ZOOM_MIN, zoom::LIVE_ZOOM_MAX)
        } else {
            LIVE_ZOOM_START
        };
        if let Some(mut v) = self.zoom.view {
            v.begin_enter(target);
            v.pan_state = PanState::Following;
            self.zoom.max_scale = self.zoom.max_scale.max(v.target);
            self.zoom.view = Some(v);
            self.zoom.last_sent_key = None;
            self.island(self.zoom_island(v.target));
            self.emit_zoom();
            self.zoom.last_tick = Some(Instant::now());
        }
    }

    /// 확대 끝(Alt+2·Esc·잠금·다른 모드 키). 확대 중이 아니면 잔여 일시 정지 상태만 정리한다.
    pub fn end_zoom(&mut self) {
        self.end_zoom_internal(true);
    }

    pub(crate) fn emit_live_zoom_finished(&mut self) {
        let Some(at) = self.zoom.entered.take() else { return };
        log::info!(
            "mode exit zoom ({} ticks, {:.1} s, hud_emit move={} stop={} map={} other={})",
            self.zoom.ticks,
            at.elapsed().as_secs_f64(),
            self.zoom.emit_cursor_move,
            self.zoom.emit_stop,
            self.zoom.emit_minimap,
            self.zoom.emit_other
        );
        self.track(
            crate::ports::TelemetryEvent::activity("live_zoom_finished", Some("live_zoom"))
                .prop("duration_bucket", crate::duration_bucket_secs(at.elapsed().as_secs()))
                .prop("start_scale_bucket", crate::scale_bucket(self.zoom.start_scale))
                .prop("max_scale_bucket", crate::scale_bucket(self.zoom.max_scale))
                .prop("zoom_draw_used", self.zoom.zoom_draw_used)
                .prop("lock_used", self.zoom.lock_used)
                .prop("cursor_style", self.settings.str("zoom.cursorStyle").to_string())
                .prop("minimap_on", self.settings.bool("zoom.minimap")),
        );
    }

    fn end_zoom_internal(&mut self, flush_pins: bool) {
        if !self.zooming() {
            self.end_suspended_zoom(false);
            return;
        }
        let was_exiting = std::mem::take(&mut self.zoom.exiting);
        self.zoom.exiting_since = None;
        self.stop_zoom_device();
        self.ports.overlay.set_keep_warm(false);
        self.unregister_zoom_keys();
        // 녹화 중이면 녹화 상태로 돌아간다(단계 6)
        self.transition_to_rest(crate::mode_coordinator::ModeTransitionOpts::mode_only());
        self.emit_live_zoom_finished();
        self.zoom.view = None;
        self.zoom.pending_cursor = None;
        self.zoom.cursor_motion = CursorMotion::default();
        self.zoom.last_tick = None;
        self.zoom.last_sent_key = None;
        self.zoom.monitor_label_lang = None;
        if !was_exiting {
            self.ports.notifier.zoom(None);
            self.island(IslandEvent::new(IslandKind::End, ""));
        }
        if flush_pins {
            self.flush_deferred_pins();
        }
        self.emit_state();
        self.maybe_emit_defaults_notice_jit();
    }

    /// 어댑터가 60 Hz로 부른다(메인 스레드). 확대 중이 아니면 `false` — 틱을 멈추면 된다.
    pub fn tick_zoom(&mut self) -> bool {
        let now = Instant::now();
        let dt = self.zoom.last_tick.map_or(FRAME_SEC, |t| now.saturating_duration_since(t).as_secs_f64());
        self.zoom.last_tick = Some(now);
        self.tick_zoom_with(dt)
    }

    /// 설정 리비전이 바뀌었을 때만 확대 관련 설정을 한 번에 갱신한다(틱 핫패스 `BTreeMap` 조회 0회).
    #[inline]
    fn sync_zoom_settings(&mut self) -> ZoomSettingsCache {
        if self.zoom.settings_cache.revision == self.settings_revision {
            return self.zoom.settings_cache;
        }
        let lang = self.lang();
        let cache = ZoomSettingsCache {
            revision: self.settings_revision,
            lang,
            crisp_text: self.settings.bool("zoom.crispText"),
            cursor_style: zoom::normalize_cursor_style(self.settings.str("zoom.cursorStyle")),
            show_minimap: self.settings.bool("zoom.minimap"),
        };
        if self.zoom.monitor_label_lang != Some(lang) || self.zoom.monitor_label.is_empty() {
            self.zoom.monitor_label = zoom::monitor_label_for(self.zoom.monitor_index, lang);
            self.zoom.monitor_label_lang = Some(lang);
        }
        self.zoom.settings_cache = cache;
        cache
    }

    /// 틱 하나(시험은 `dt_sec`를 직접 준다): 커서 읽기 → 따라가기/고정·배율 → 돋보기 갱신 → HUD(바뀔 때만).
    pub fn tick_zoom_with(&mut self, dt_sec: f64) -> bool {
        let Mode::LiveZoom { session, .. } = self.mode else {
            return false;
        };
        let Some(mut view) = self.zoom.view else { return false };
        let cfg = self.sync_zoom_settings();
        if self.zoom.exiting {
            if self.zoom.exiting_since.is_some_and(|t| t.elapsed() >= EXIT_SAFETY_TIMEOUT) {
                self.end_zoom_internal(true);
                return false;
            }
            let done = zoom::step_exit_view(&mut view, dt_sec);
            self.zoom.view = Some(view);
            self.zoom.ticks += 1;
            if done {
                self.end_zoom_internal(true);
                return false;
            }
            return self.push_view(session, view, cfg.crisp_text);
        }
        let cursor = self.ports.monitors.cursor();
        // 읽은 바로 그 시각을 표본에 붙인다 — 메인 큐·잠금·IPC가 늦어도 HUD가 그만큼을 보상한다.
        let cursor_t = epoch_ms_now();
        let eff_cursor = if view.pan_state == PanState::Locked {
            self.zoom.pending_cursor.unwrap_or(cursor)
        } else {
            self.zoom.pending_cursor = None;
            cursor
        };
        zoom::step_view(&mut view, eff_cursor, dt_sec);
        if view.settled() {
            self.zoom.pending_cursor = None;
        }
        self.zoom.view = Some(view);
        self.zoom.cursor = cursor;
        self.zoom.cursor_t = cursor_t;
        self.zoom.ticks += 1;
        // HUD(커서 이펙트)를 돋보기 갱신보다 먼저 보낸다: 둘 다 같은 메인 스레드 차례에서 돌므로
        // 돋보기 그리기(맥 Metal 인코드·Windows 원본 갱신)만큼 웹뷰 쪽이 먼저 출발한다.
        // 돋보기가 스스로 멈춰 확대가 끝나면 `push_view`가 곧바로 HUD를 거둔다(`None`).
        self.emit_zoom_with(cfg, dt_sec);
        let _cursor_guard = TickCursorGuard::enter(cursor);
        self.push_view(session, view, cfg.crisp_text)
    }

    /// HUD·가짜 클라이언트·어댑터 훅 입력.
    pub fn zoom_input(&mut self, input: ZoomInput) {
        let Mode::LiveZoom { session: active_session, .. } = self.mode else {
            if matches!(
                input,
                ZoomInput::Wheel { .. }
                    | ZoomInput::Scroll { .. }
                    | ZoomInput::Lock { .. }
                    | ZoomInput::Unlock { .. }
                    | ZoomInput::TransitionTimedOut { .. }
            ) {
                if self.zoom.suspended.is_some() {
                    self.zoom.magnifier.mark_draw_visible();
                } else {
                    self.stop_zoom_device();
                    self.track_error("zoom", "orphan_hook");
                }
            }
            return;
        };
        if let ZoomInput::TransitionTimedOut { session } = input {
            if session.is_none() || session == Some(active_session) {
                self.zoom.magnifier.cancel_transition();
                self.emit_zoom();
            }
            return;
        }
        let valid_session = |s: Option<u64>| s.is_none() || s == Some(active_session);
        if self.zoom.exiting {
            match input {
                ZoomInput::Lock { .. } => self.zoom.magnifier.cancel_transition(),
                ZoomInput::Key { slot } if slot == zoom::ZOOM_EXIT_SLOT => self.end_zoom_internal(true),
                ZoomInput::Exit { session } if valid_session(session) => self.end_zoom_internal(true),
                _ => {}
            }
            return;
        }
        match input {
            ZoomInput::Wheel { dy, session, cursor } => {
                if valid_session(session) {
                    self.zoom_step(dy as f64, true, cursor);
                }
            }
            ZoomInput::Scroll { notches, session, cursor } => {
                if valid_session(session) {
                    self.zoom_step(notches, false, cursor);
                }
            }
            ZoomInput::Lock { session, cursor } => {
                if !valid_session(session) {
                    self.zoom.magnifier.cancel_transition();
                    return;
                }
                self.pause_zoom_for_draw(Instant::now(), cursor);
            }
            ZoomInput::Unlock { session, cursor } => {
                if !valid_session(session) {
                    return;
                }
                if let Some(c) = cursor {
                    self.zoom.cursor = c;
                    self.zoom.cursor_t = epoch_ms_now();
                }
                let Some(mut view) = self.zoom_view() else { return };
                if view.pan_state == PanState::Locked {
                    zoom::unlock_view(&mut view);
                    self.zoom.view = Some(view);
                    self.zoom.pending_cursor = None;
                    let cfg = self.sync_zoom_settings();
                    let target = view.target;
                    if !self.push_view(active_session, view, cfg.crisp_text) {
                        return;
                    }
                    self.island(self.zoom_island(target));
                    self.emit_zoom();
                }
            }
            ZoomInput::Key { slot } => {
                if slot == zoom::ZOOM_EXIT_SLOT {
                    self.begin_exit_zoom();
                } else if matches!(slot.as_str(), "d-element" | "d-number" | "d-check") {
                    let act = match slot.as_str() {
                        "d-element" => "element",
                        "d-number" => "number",
                        _ => "check",
                    };
                    self.pause_zoom_for_draw_with_action(Instant::now(), None, Some(act.to_string()));
                }
            }
            ZoomInput::Exit { session } => {
                if valid_session(session) {
                    self.begin_exit_zoom();
                }
            }
            ZoomInput::TransitionTimedOut { .. } => {}
        }
    }

    /// 잠금·절전·화면 구성 변경이면 확대를 끝낸다(02 §7). `on_system_event`가 먼저 부른다.
    pub(crate) fn zoom_system_event(&mut self, ev: SystemEvent) {
        if matches!(ev, SystemEvent::DisplayChange | SystemEvent::Resume) {
            // 캐시된 돋보기 패널의 색공간·EDR 프로파일을 유휴 상태에서도 최신 디스플레이에 맞춘다(NEW-14).
            self.zoom.magnifier.refresh_display_profile();
        }
        if !self.zooming() {
            return;
        }
        match ev {
            SystemEvent::Lock | SystemEvent::Suspend => self.end_zoom_internal(false),
            SystemEvent::DisplayChange => {
                self.end_zoom();
                self.island(IslandEvent::new(IslandKind::Info, self.t("island.zoom.displayChanged")));
            }
            SystemEvent::Unlock | SystemEvent::Resume | SystemEvent::TrayAppearanceChange | SystemEvent::ThemeChange => {}
        }
    }

    /// 목표 배율을 휠 칸만큼 옮긴다(화면은 틱이 부드럽게 따라간다). 1×·8×에서 멈춘다(끝내지 않음).
    /// 섬은 목표 배율을 바로 보인다 — 같은 글자면 다시 띄우지 않는다(트랙패드는 한 칸 안에서도 자주 온다).
    fn zoom_step(&mut self, notches: f64, snap: bool, cursor: Option<PhysPoint>) {
        let Some(mut view) = self.zoom_view() else { return };
        if let Some(c) = cursor {
            self.zoom.pending_cursor = Some(c);
        }
        let next = zoom::wheel_target(view.target, notches, snap);
        if (next - view.target).abs() < 1e-9 {
            return;
        }
        let before = zoom::format_live_scale(view.target);
        view.cancel_enter();
        view.target = next;
        self.zoom.max_scale = self.zoom.max_scale.max(view.target);
        self.zoom.view = Some(view);
        if zoom::format_live_scale(next) != before {
            self.island(self.zoom_island(next));
        }
    }

    /// 돋보기에 지금 원본·배율·연속 좌표·고정 상태. 돋보기가 스스로 멈췄으면 확대를 끝내고 `false`.
    fn push_view(&mut self, session: u64, view: LiveZoomView, crisp_text: bool) -> bool {
        let frame = MagnifierFrame {
            session,
            monitor_id: view.monitor_id,
            source: view.source,
            viewport: view.viewport,
            locked: view.pan_state == PanState::Locked,
            crisp_text,
        };
        match self.zoom.magnifier.update_frame(frame) {
            Ok(()) => {
                let available = self.zoom.magnifier.supports_click_draw();
                if self.zoom.click_draw_advertised != available && !self.zoom.exiting {
                    self.zoom.click_draw_advertised = available;
                    self.island(self.zoom_island(view.target));
                }
                true
            }
            Err(e) => {
                log::warn!("live zoom update failed: {e}");
                self.end_zoom();
                self.notify_zoom_stopped(&e);
                false
            }
        }
    }

    /// 확대 섬(04 S13): 1줄 `detail`에 휠 배율·좌클릭 판서(또는 무권한 시 단축키)·종료 안내를 상시 표시하고, 2줄 `hints`에 보조 키 안내.
    pub(crate) fn zoom_island(&self, scale: f64) -> IslandEvent {
        self.zoom_island_for(self.zoom.view, scale)
    }

    pub(crate) fn zoom_island_for(&self, view: Option<LiveZoomView>, scale: f64) -> IslandEvent {
        let lang = self.lang();
        let locked = view.is_some_and(|v| v.pan_state == PanState::Locked);
        let click_draw = self.zoom.magnifier.supports_click_draw();
        let draw = self.settings.shortcut("draw");
        let exit = self.settings.shortcut(zoom::ZOOM_EXIT_SLOT);
        let mut hints = Vec::new();
        if click_draw || self.platform != ink_domain::shortcuts::Platform::Win {
            hints.push((self.t("island.hint.key.wheel"), self.t("island.zoom.hint.scale")));
        }
        if locked && click_draw {
            hints.push((self.t("island.hint.key.rightClick"), self.t("island.zoom.hint.unlock")));
        } else if click_draw {
            hints.push((self.t("island.hint.key.click"), self.t("island.zoom.hint.draw")));
        }
        if !draw.is_empty() {
            hints.push((spoken_for(draw, self.platform, lang), self.t("island.zoom.hint.freezeDraw")));
        }
        if !exit.is_empty() {
            hints.push((spoken_for(exit, self.platform, lang), self.t("island.zoom.hint.exit")));
        }
        let pairs: Vec<(&str, &str)> = hints.iter().map(|(k, l)| (k.as_str(), l.as_str())).collect();
        let detail = if locked && click_draw {
            self.t("island.zoom.detailLocked")
        } else if !click_draw {
            let draw_key = self.key_text("draw").unwrap_or_else(|| "Alt+1".into());
            self.tf("island.zoom.detailNoTap", &[("drawKey", &draw_key)])
        } else {
            self.t("island.zoom.detailFollowing")
        };
        let mut ev = IslandEvent::new(IslandKind::Mode, self.t("island.zoom.title")).variant("zoom").detail(detail).hints(&pairs);
        ev.mode = Some(zoom::ZOOM_SLOT.into());
        ev.value = Some(zoom::format_live_scale(scale));
        if let Some(v) = view {
            ev.monitor_id = Some(v.monitor_id);
        }
        ev
    }

    /// HUD 상태(외부 설정 변경·진입 호출 시 캐시를 강제 갱신한 뒤 바뀐 때만 보낸다).
    pub(crate) fn emit_zoom(&mut self) {
        self.zoom.settings_cache.revision = 0;
        let cfg = self.sync_zoom_settings();
        self.emit_zoom_with(cfg, 0.0);
    }

    /// 틱 핫패스용 HUD 발행(캐시된 설정 사용 · 숫자 비교 선단락으로 정상 상태 0-할당).
    fn emit_zoom_with(&mut self, cfg: ZoomSettingsCache, dt_sec: f64) {
        if self.zoom.exiting {
            return;
        }
        let (Mode::LiveZoom { session, .. }, Some(view)) = (self.mode, self.zoom.view) else { return };
        if self.zoom.monitor_label_lang != Some(cfg.lang) || self.zoom.monitor_label.is_empty() {
            self.zoom.monitor_label = zoom::monitor_label_for(self.zoom.monitor_index, cfg.lang);
            self.zoom.monitor_label_lang = Some(cfg.lang);
        }
        let cursor = self.zoom.cursor;
        let dpi = self.zoom.monitor_scale;
        let locked = view.pan_state == PanState::Locked;
        // 마우스 위치대로 확대하거나 고정 상태에서는 실제 화면 커서가 놓인 자리 = 핫스팟이다.
        let m = view.monitor_bounds;
        let cursor_css = m.contains(cursor).then(|| LogicalPoint { x: (cursor.x - m.x) as f64 / dpi, y: (cursor.y - m.y) as f64 / dpi });
        let viewport = zoom::viewport(&view);
        let target_bits = view.target.to_bits();
        let cursor_css_bits = cursor_css.map(|p| (p.x.to_bits(), p.y.to_bits()));
        if self.zoom.cursor_motion.update(cursor_css, dt_sec) {
            self.zoom.cursor_sample_t = self.zoom.cursor_t;
        }
        let moving = self.zoom.cursor_motion.moving;
        let vp_grid = if cfg.show_minimap { quantize_minimap_vp(viewport) } else { (0, 0, 0, 0) };
        let settled_now = view.settled();
        let vp_exact_settled = cfg.show_minimap && settled_now && (!moving || cursor_css_bits.is_none());
        let key = ZoomEmitKey {
            session,
            monitor_id: view.monitor_id,
            monitor_index: self.zoom.monitor_index,
            lang: cfg.lang,
            target_bits,
            vp_grid,
            vp_exact_settled,
            cursor_css_bits,
            moving,
            cursor_style: cfg.cursor_style,
            show_minimap: cfg.show_minimap,
            locked,
        };
        if self.zoom.last_sent_key == Some(key) {
            return;
        }
        if let Some(prev) = self.zoom.last_sent_key {
            if prev.cursor_css_bits != key.cursor_css_bits {
                self.zoom.emit_cursor_move += 1;
            } else if prev.moving && !key.moving {
                self.zoom.emit_stop += 1;
            } else if prev.vp_grid != key.vp_grid || (!prev.vp_exact_settled && key.vp_exact_settled) {
                self.zoom.emit_minimap += 1;
            } else {
                self.zoom.emit_other += 1;
            }
        } else {
            self.zoom.emit_other += 1;
        }
        if self.zoom.cached_scale_target_bits != target_bits || self.zoom.cached_scale_label.is_empty() {
            self.zoom.cached_scale_label = zoom::format_live_scale(view.target);
            self.zoom.cached_scale_target_bits = target_bits;
        }
        let hud = &mut self.zoom.hud_state;
        hud.session = session;
        hud.monitor_id = view.monitor_id;
        if hud.monitor_label != self.zoom.monitor_label {
            hud.monitor_label.clone_from(&self.zoom.monitor_label);
        }
        hud.scale = view.scale;
        if hud.scale_label != self.zoom.cached_scale_label {
            hud.scale_label.clone_from(&self.zoom.cached_scale_label);
        }
        hud.viewport = viewport;
        hud.monitor_scale = dpi;
        hud.cursor_css = cursor_css;
        if hud.cursor_style != cfg.cursor_style {
            hud.cursor_style.clear();
            hud.cursor_style.push_str(cfg.cursor_style);
        }
        hud.show_minimap = cfg.show_minimap;
        hud.locked = locked;
        hud.sample_t = self.zoom.cursor_sample_t;
        self.ports.notifier.zoom(Some(&self.zoom.hud_state));
        self.zoom.last_sent_key = Some(key);
    }

    /// 확대 안 키(Esc)를 잠시 잡는다. 비운 칸·전역 칸과 같은 키·운영체제가 거절한 키는 건너뛴다(로그만).
    fn register_zoom_keys(&mut self) {
        for id in ZOOM_KEYS {
            let combo = self.settings.shortcut(id).to_string();
            if combo.is_empty() {
                continue;
            }
            let Some(accel) = to_accelerator(&combo, self.platform) else { continue };
            if self.registered.values().any(|a| *a == accel) {
                continue;
            }
            match self.ports.hotkeys.register(id, &accel) {
                Ok(()) => {
                    self.zoom.keys.insert(id.to_string(), accel);
                }
                Err(e) => log::info!("zoom key {id} not registered: {e}"),
            }
        }
    }

    fn unregister_zoom_keys(&mut self) {
        for (_, accel) in std::mem::take(&mut self.zoom.keys) {
            self.ports.hotkeys.unregister(&accel);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ports::*;
    use crate::service::InkService;
    use crate::state::{DrawSession, InkState};
    use ink_domain::geometry::{Monitor, MonitorLayout, PhysPoint, PhysRect};
    use ink_domain::naming::NameContext;
    use ink_domain::shortcuts::Platform;
    use ink_domain::snapshot::RawWindow;
    use std::sync::{Arc, Mutex};

    #[derive(Clone, Default)]
    struct TestCap {
        draw_sessions: Arc<Mutex<Vec<DrawSession>>>,
        draw_cover: Arc<Mutex<Option<Frame>>>,
        capture_request: Arc<Mutex<Option<crate::draw::DrawCaptureRequest>>>,
        zoom_ptrs: Arc<Mutex<Vec<(usize, usize, usize)>>>,
        cursor_pos: Arc<Mutex<PhysPoint>>,
    }

    struct StubPort {
        cap: TestCap,
    }

    impl HotkeyRegistry for StubPort {
        fn register(&mut self, _s: &str, _a: &str) -> Result<(), HotkeyError> { Ok(()) }
        fn unregister(&mut self, _a: &str) {}
    }
    impl SystemProbe for StubPort {
        fn running_apps(&self) -> Vec<String> { vec![] }
        fn live_bindings(&self) -> Option<Vec<ink_domain::shortcuts::LiveBinding>> { Some(vec![]) }
    }
    impl SettingsStore for StubPort {
        fn load(&mut self) -> Loaded { Loaded::default() }
        fn save_section(&mut self, _n: &str, _d: &serde_json::Value) -> Result<(), StoreError> { Ok(()) }
        fn location(&self) -> StoreLocation { StoreLocation::default() }
    }
    impl Notifier for StubPort {
        fn state(&self, _s: &InkState) {}
        fn island(&self, _e: &IslandEvent) {}
        fn draw(&self, session: &DrawSession) {
            self.cap.draw_sessions.lock().unwrap().push(session.clone());
        }
        fn request_draw_capture(&self, req: crate::draw::DrawCaptureRequest) -> bool {
            *self.cap.capture_request.lock().unwrap() = Some(req);
            true
        }
        fn zoom(&self, state: Option<&LiveZoomState>) {
            if let Some(st) = state {
                self.cap.zoom_ptrs.lock().unwrap().push((
                    st.monitor_label.as_ptr() as usize,
                    st.scale_label.as_ptr() as usize,
                    st.cursor_style.as_ptr() as usize,
                ));
            }
        }
    }
    impl ScreenSource for StubPort {
        fn capture(&mut self, layout: &MonitorLayout) -> Result<Vec<Frame>, String> {
            Ok(layout.monitors.iter().map(|m| Frame {
                monitor_id: m.id,
                width: m.bounds.w as u32,
                height: m.bounds.h as u32,
                bgra: Arc::new(vec![0; (m.bounds.w * m.bounds.h * 4) as usize]),
            }).collect())
        }
    }
    impl WindowCatalog for StubPort {
        fn windows(&self) -> Vec<RawWindow> { vec![] }
    }
    impl MonitorProbe for StubPort {
        fn layout(&self) -> MonitorLayout {
            MonitorLayout::new(vec![Monitor { id: 0, bounds: PhysRect::new(0, 0, 1280, 720), work: PhysRect::new(0, 0, 1280, 720), scale: 1.0, primary: true }])
        }
        fn cursor(&self) -> PhysPoint {
            let p = *self.cap.cursor_pos.lock().unwrap();
            if p == PhysPoint::default() {
                PhysPoint { x: 640, y: 360 }
            } else {
                p
            }
        }
    }
    impl OverlayHost for StubPort {
        fn prepare(&mut self, _layout: &MonitorLayout) {}
        fn show(&mut self, _session: &crate::state::OverlaySession, _frames: Vec<Frame>) -> Result<Option<Instant>, String> { Ok(None) }
        fn highlight(&mut self, _session: u64, _rect: Option<PhysRect>) {}
        fn hide(&mut self, _session: u64) {}
        fn show_draw(&mut self, _session: &DrawSession, _frame: Option<Frame>) -> Result<Option<String>, String> {
            Ok(Some("ink://localhost/frame/1".into()))
        }
        fn show_draw_with_cover(
            &mut self,
            session: &DrawSession,
            frame: Option<Frame>,
            cover: Option<&Frame>,
        ) -> Result<Option<String>, String> {
            *self.cap.draw_cover.lock().unwrap() = cover.cloned();
            self.show_draw(session, frame)
        }
    }
    impl ElementSource for StubPort {
        fn request(&self, _w: u64, _e: &str) {}
        fn elements_at(&self, _w: u64, _p: PhysPoint) -> Vec<ink_domain::recog::ElementCand> { vec![] }
        fn clear(&self) {}
    }
    impl Clipboard for StubPort {
        fn set_image(&mut self, _w: u32, _h: u32, _bgra: &[u8]) -> Result<(), String> { Ok(()) }
        fn set_text(&mut self, _t: &str) -> Result<(), String> { Ok(()) }
    }
    impl FileSink for StubPort {
        fn save_png(&mut self, _f: &str, stem: &str, _w: u32, _h: u32, _bgra: &[u8]) -> Result<SavedFile, String> {
            Ok(SavedFile { name: format!("{stem}.png"), path: format!("{stem}.png"), fell_back: false, bytes: 0 })
        }
    }
    impl Clock for StubPort {
        fn local(&self) -> NameContext { NameContext { year: 2026, month: 12, day: 8, hour: 10, minute: 0, second: 0, app: None, n: 0 } }
        fn unix(&self) -> u64 { 0 }
    }

    struct StubMag;
    impl Magnifier for StubMag {
        fn start(&mut self, _m: PhysRect, _s: PhysRect, _sc: f64) -> Result<(), String> { Ok(()) }
        fn update(&mut self, _s: PhysRect, _sc: f64) -> Result<(), String> { Ok(()) }
        fn stop(&mut self) {}
        fn pause(&mut self) -> Result<PauseOutcome, String> { Ok(PauseOutcome::HiddenWarm) }
        fn original_frame(&self) -> Option<Frame> {
            let bgra = (0..720)
                .flat_map(|y| (0..1280).flat_map(move |x| [x as u8, y as u8, 0, 255]))
                .collect();
            Some(Frame {
                monitor_id: 0,
                width: 1280,
                height: 720,
                bgra: Arc::new(bgra),
            })
        }
    }

    fn mk_zoom_svc(cap: TestCap) -> InkService {
        let mk = || StubPort { cap: cap.clone() };
        let ports = Ports {
            hotkeys: Box::new(mk()),
            probe: Box::new(mk()),
            store: Box::new(mk()),
            notifier: Box::new(mk()),
            screen: Box::new(mk()),
            windows: Box::new(mk()),
            monitors: Box::new(mk()),
            overlay: Box::new(mk()),
            elements: Box::new(mk()),
            vision: Box::new(NoVision),
            clipboard: Box::new(mk()),
            files: Box::new(mk()),
            pins: Box::new(NoPins),
            clock: Box::new(mk()),
        };
        let mut svc = InkService::new(ports, Platform::Win, "test");
        svc.set_magnifier(Box::new(StubMag));
        svc
    }

    #[test]
    fn 확대판서_f1_취소시_덮개가_현재_배율과_이동량을_따른다() {
        let cap = TestCap::default();
        let mut svc = mk_zoom_svc(cap.clone());
        svc.start();
        svc.start_zoom();
        zoom::apply_draw_transform_and_resume(
            svc.zoom.view.as_mut().unwrap(),
            1.0,
            2.0,
            -640.0,
            -360.0,
        );
        svc.zoom_input(ZoomInput::Lock {
            session: None,
            cursor: None,
        });
        assert_eq!(svc.draw_session().unwrap().initial_view.s, 2.0);
        cap.draw_cover.lock().unwrap().take().unwrap();

        assert_eq!(svc.on_hotkey("region"), HotkeyOutcome::Captured);
        let req = cap.capture_request.lock().unwrap().take().unwrap();
        svc.complete_draw_capture(crate::draw::DrawCaptureReply {
            header: serde_json::from_value(serde_json::json!({
                "seq": req.seq, "session": req.session, "ok": true, "w": 1280, "h": 720, "zoomed": true,
                "resume": { "view": { "s": 4.0, "tx": -400.0, "ty": -200.0 } }
            })).unwrap(),
            bgra: vec![0; 1280 * 720 * 4],
        });
        assert!(matches!(svc.mode(), Mode::Capture { .. }));
        svc.capture_input(crate::CaptureInput::Command {
            name: "cancel".into(),
        });
        let resumed = svc.draw_session().unwrap();
        assert!(resumed.resume_on_open && resumed.zoom_linked);
        let view = resumed.initial_view;
        assert_eq!((view.s, view.tx, view.ty), (4.0, -400.0, -200.0));

        // 원본의 B·G 채널에 좌표를 넣었으므로 떨어진 두 점으로 원점과 배율을 함께 검증한다.
        let cover = cap.draw_cover.lock().unwrap().take().unwrap();
        for (x, y) in [(0, 0), (400, 320)] {
            let i = (y * 1280 + x) * 4;
            assert_eq!(
                &cover.bgra[i..i + 2],
                &[(100 + x / 4) as u8, (50 + y / 4) as u8]
            );
        }
    }

    #[test]
    fn 확대중_요소와_스탬프_키가_zoom_draw로_초기동작을_전달한다() {
        for (slot, expect_action) in [("d-element", "element"), ("d-number", "number"), ("d-check", "check")] {
            let cap = TestCap::default();
            let mut svc = mk_zoom_svc(cap.clone());
            svc.start_zoom();
            assert!(matches!(svc.mode(), ink_domain::mode::Mode::LiveZoom { .. }));
            svc.zoom_input(ZoomInput::Key { slot: slot.to_string() });
            assert!(
                matches!(svc.mode(), ink_domain::mode::Mode::Draw { zoom_linked: true, .. }),
                "slot={slot} should enter zoomed Draw mode, got {:?}",
                svc.mode()
            );
            let sessions = cap.draw_sessions.lock().unwrap();
            let last = sessions.last().expect("DrawSession emitted");
            assert!(last.zoom_linked);
            assert_eq!(last.initial_action.as_deref(), Some(expect_action));
        }
    }

    #[test]
    fn 확대_240hz_커서_틱은_문자열_버퍼를_재사용하고_단축키_표는_arc로_공유된다() {
        let cap = TestCap::default();
        let mut svc = mk_zoom_svc(cap.clone());

        // 1) state() 연속 호출 시 단축키 표 59+행을 깊은 복제하지 않고 동일 Arc 슬라이스를 공유하며 JSON 모양은 배열 그대로다.
        let s1 = svc.state();
        let s2 = svc.state();
        assert!(Arc::ptr_eq(&s1.shortcuts, &s2.shortcuts));
        let json_val = serde_json::to_value(&s1).expect("InkState JSON 직렬화");
        assert!(json_val["shortcuts"].is_array());
        assert_eq!(json_val["shortcuts"].as_array().unwrap().len(), s1.shortcuts.len());

        // 2) 240Hz 커서 이동 틱 동안 LiveZoomState의 문자열 버퍼 3개는 재할당 없이 제자리 재사용된다.
        svc.start_zoom();
        for step in 1..=240 {
            *cap.cursor_pos.lock().unwrap() = PhysPoint {
                x: 100 + (step * 4) % 1000,
                y: 80 + (step * 3) % 560,
            };
            svc.tick_zoom_with(1.0 / 240.0);
        }
        let ptrs = cap.zoom_ptrs.lock().unwrap();
        assert!(ptrs.len() > 50, "커서 이동 틱마다 HUD 상태가 발신되어야 한다");
        let first = ptrs[0];
        assert!(
            ptrs.iter().all(|&p| p == first),
            "240Hz 커서 이동 틱 동안 monitor_label/scale_label/cursor_style 힙 재할당이 0회여야 한다"
        );
    }
}
