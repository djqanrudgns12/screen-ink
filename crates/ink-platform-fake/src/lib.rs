//! 가짜 어댑터 — 상태를 `Arc<Mutex<_>>`로 바깥에 내놓아 시험이 "이 PC 장면"을 꾸미고 결과를 들여다본다.

use ink_app::{
    DrawSession, Frame, HotkeyError, HotkeyRegistry, InkState, IslandEvent, Loaded, MonitorProbe, Notifier, OverlayHost, OverlaySession, Ports, ScreenSource, SettingsStore,
    StoreError, StoreLocation, SystemProbe, WindowCatalog,
};
use ink_domain::geometry::{Monitor, MonitorLayout, PhysPoint, PhysRect};
use ink_domain::shortcuts::{KeyboardEnv, LiveBinding};
use ink_domain::snapshot::{RawWindow, SelfDomNode, SurfaceSnapshot};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet, HashMap, VecDeque};
use std::sync::{Arc, Mutex};

pub mod replay;
pub mod truth;

#[derive(Debug, Default)]
pub struct HotkeyBook {
    /// 가속기 → 칸
    pub registered: BTreeMap<String, String>,
    /// 다른 앱이 이미 잡은 가속기(등록하면 Taken)
    pub taken: BTreeSet<String>,
}

#[derive(Clone, Default)]
pub struct FakeHotkeys(pub Arc<Mutex<HotkeyBook>>);

impl HotkeyRegistry for FakeHotkeys {
    fn register(&mut self, slot: &str, accelerator: &str) -> Result<(), HotkeyError> {
        let mut b = self.0.lock().unwrap_or_else(|e| e.into_inner());
        if b.taken.contains(accelerator) {
            return Err(HotkeyError::Taken);
        }
        if b.registered.contains_key(accelerator) {
            return Err(HotkeyError::Other(format!("already registered: {accelerator}")));
        }
        b.registered.insert(accelerator.to_string(), slot.to_string());
        Ok(())
    }

    fn unregister(&mut self, accelerator: &str) {
        self.0.lock().unwrap_or_else(|e| e.into_inner()).registered.remove(accelerator);
    }
}

#[derive(Debug, Default)]
pub struct ProbeScene {
    pub running: Vec<String>,
    pub live: Option<Vec<LiveBinding>>,
    pub secure_desktop: bool,
    /// 지금 활성 창(Shift+F2·F2 두 번)
    pub foreground: Option<u64>,
    /// 맥 권한 `(화면 기록, 손쉬운 사용)` — None = 권한 개념 없음(Windows)
    pub permissions: Option<(bool, bool)>,
    /// 키보드·표준 기능 키 환경(None이면 기본값)
    pub keyboard: Option<KeyboardEnv>,
    /// 이 PC 사정 읽기 횟수(실행 중 앱·설정 파일 키·권한·키보드). 잠금 안에서 OS를 부르지 않는지 시험한다.
    pub env_reads: usize,
}

#[derive(Clone, Default)]
pub struct FakeProbe(pub Arc<Mutex<ProbeScene>>);

impl SystemProbe for FakeProbe {
    fn running_apps(&self) -> Vec<String> {
        let mut scene = self.0.lock().unwrap();
        scene.env_reads += 1;
        scene.running.clone()
    }

    fn live_bindings(&self) -> Option<Vec<LiveBinding>> {
        let mut scene = self.0.lock().unwrap();
        scene.env_reads += 1;
        scene.live.clone()
    }

    fn secure_desktop(&self) -> bool {
        self.0.lock().unwrap().secure_desktop
    }

    fn foreground_window(&self) -> Option<u64> {
        self.0.lock().unwrap().foreground
    }

    fn permissions(&self) -> Option<(bool, bool)> {
        let mut scene = self.0.lock().unwrap();
        scene.env_reads += 1;
        scene.permissions
    }

    fn keyboard_env(&self) -> KeyboardEnv {
        let mut scene = self.0.lock().unwrap();
        scene.env_reads += 1;
        scene.keyboard.clone().unwrap_or_default()
    }
}

/// 화면 장면: 모니터 배치·커서·창 목록·캡처 실패 여부.
#[derive(Debug)]
pub struct Screen {
    pub layout: MonitorLayout,
    pub cursor: PhysPoint,
    pub windows: Vec<RawWindow>,
    pub capture_fails: bool,
    /// `capture_fails`일 때 돌려줄 오류(없으면 "capture failed")
    pub fail_reason: Option<String>,
    pub captures: usize,
    /// 진짜 이미지(재생 시험). 없으면 검은 작은 이미지.
    pub frames: Option<Vec<Frame>>,
    /// 스크롤 캡처: `scroll_down` 한 번마다 다음 프레임 묶음으로 바뀐다.
    pub scrolled_frames: VecDeque<Vec<Frame>>,
    /// 스크롤 캡처: `prepare_scroll_target`이 돌려줄 오류(없으면 성공)
    pub scroll_target_error: Option<String>,
    /// 스크롤 캡처: `scroll_down`이 돌려줄 오류(없으면 성공)
    pub scroll_down_error: Option<String>,
    /// 스크롤 워커 패닉 주입(준비/단계)
    pub panic_on_scroll_prepare: bool,
    pub panic_on_scroll_step: bool,
    /// 스크롤 캡처: 앞으로 이만큼은 `scroll_down`이 "건너뜀"(보조 키 누름)을 돌려준다
    pub scroll_skips: u32,
    /// 스크롤 캡처: 실제로 보낸 휠 단계 수
    pub scrolls: u32,
    /// 스크롤 캡처: 예상 세로 이동량 힌트(물리 px)
    pub scroll_step_px: Option<u32>,
    /// 스크롤 캡처 워커 지연 및 게이트(시험용)
    pub prepare_scroll_delay: std::time::Duration,
    pub capture_region_delay: std::time::Duration,
    pub scroll_down_delay: std::time::Duration,
    pub capture_region_gate: Option<Arc<(Mutex<bool>, std::sync::Condvar)>>,
    /// 창 → H 자식 창
    pub children: HashMap<u64, Vec<PhysRect>>,
    /// v3: 우리 앱 창 스냅숏
    pub self_surfaces: SurfaceSnapshot,
    /// v3: 우리 앱 창 비식별 DOM 구조 목록
    pub self_dom: HashMap<u64, Vec<SelfDomNode>>,
    /// 창 → WGC 결과(없으면 "지원 안 함" — 서비스가 스냅숏 자르기로 대체)
    pub window_shots: HashMap<u64, Result<ink_app::WindowShot, String>>,
    /// `prepare_window` 기록(F2 고르기 중 미리 준비)
    pub prepared_windows: Vec<Option<u64>>,
    /// `capture_window`를 부른 창
    pub window_captures: Vec<u64>,
    /// 비오버레이 즉시 캡처 뒤 `clear_cached_frames` 호출 횟수
    pub cached_clears: usize,
    /// `WindowCatalog::surfaces` 호출 횟수
    pub surfaces_calls: usize,
    /// 각 `ScreenSource::capture` 시점에 기록된 누적 `surfaces_calls`
    pub surfaces_at_capture: Vec<usize>,
}

impl Default for Screen {
    fn default() -> Self {
        Screen {
            layout: MonitorLayout::new(vec![
                Monitor { id: 0, bounds: PhysRect::new(0, 0, 1920, 1080), work: PhysRect::new(0, 0, 1920, 1040), scale: 1.0, primary: true },
                Monitor { id: 1, bounds: PhysRect::new(1920, 0, 2880, 1800), work: PhysRect::new(1920, 0, 2880, 1728), scale: 1.5, primary: false },
            ]),
            cursor: PhysPoint { x: 400, y: 300 },
            windows: vec![RawWindow {
                handle: 1,
                pid: 7,
                exe: "chrome.exe".into(),
                class: "Chrome_WidgetWin_1".into(),
                rect: PhysRect::new(100, 100, 1200, 800),
                visible: true,
                ..Default::default()
            }],
            capture_fails: false,
            fail_reason: None,
            captures: 0,
            frames: None,
            scrolled_frames: VecDeque::new(),
            scroll_target_error: None,
            scroll_down_error: None,
            panic_on_scroll_prepare: false,
            panic_on_scroll_step: false,
            scroll_skips: 0,
            scrolls: 0,
            scroll_step_px: None,
            prepare_scroll_delay: std::time::Duration::ZERO,
            capture_region_delay: std::time::Duration::ZERO,
            scroll_down_delay: std::time::Duration::ZERO,
            capture_region_gate: None,
            children: HashMap::new(),
            self_surfaces: SurfaceSnapshot::default(),
            self_dom: HashMap::new(),
            window_shots: HashMap::new(),
            prepared_windows: Vec::new(),
            window_captures: Vec::new(),
            cached_clears: 0,
            surfaces_calls: 0,
            surfaces_at_capture: Vec::new(),
        }
    }
}

#[derive(Clone, Default)]
pub struct FakeScreen(pub Arc<Mutex<Screen>>);

impl ScreenSource for FakeScreen {
    fn capture(&mut self, layout: &MonitorLayout) -> Result<Vec<Frame>, String> {
        let mut s = self.0.lock().unwrap();
        if s.capture_fails {
            return Err(s.fail_reason.clone().unwrap_or_else(|| "capture failed".into()));
        }
        s.captures += 1;
        let sc = s.surfaces_calls;
        s.surfaces_at_capture.push(sc);
        if let Some(f) = &s.frames {
            return Ok(f.clone());
        }
        Ok(layout.monitors.iter().map(|m| Frame { monitor_id: m.id, width: m.bounds.w as u32, height: m.bounds.h as u32, bgra: Arc::new(vec![0; 64]) }).collect())
    }

    fn capture_region(&mut self, monitor: &Monitor, rect: PhysRect) -> Result<Vec<u8>, String> {
        let (gate, delay) = {
            let s = self.0.lock().unwrap();
            (s.capture_region_gate.clone(), s.capture_region_delay)
        };
        wait_rec_gate(gate, delay);
        let frames = self.capture(&MonitorLayout::new(vec![monitor.clone()]))?;
        self.clear_cached_frames();
        let frame = frames.into_iter().find(|f| f.monitor_id == monitor.id).ok_or_else(|| "monitor frame missing".to_string())?;
        let (_, _, pixels) = ink_domain::image::crop(
            &[ink_domain::image::FrameRef { bounds: monitor.bounds, w: frame.width, h: frame.height, bgra: &frame.bgra }],
            rect,
        );
        Ok(pixels)
    }

    fn cursor_sprite(&mut self) -> Option<ink_domain::image::CursorSprite> {
        None
    }

    fn clear_cached_frames(&mut self) {
        self.0.lock().unwrap().cached_clears += 1;
    }

    fn prepare_window(&mut self, window: Option<u64>) {
        self.0.lock().unwrap().prepared_windows.push(window);
    }

    fn capture_window(&mut self, window: u64, _bounds: PhysRect) -> Result<ink_app::WindowShot, String> {
        let mut s = self.0.lock().unwrap();
        s.window_captures.push(window);
        s.window_shots.get(&window).cloned().unwrap_or_else(|| Err("window capture not supported".into()))
    }
}

impl WindowCatalog for FakeScreen {
    fn windows(&self) -> Vec<RawWindow> {
        self.0.lock().unwrap().windows.clone()
    }

    fn children(&self, window: u64) -> Vec<PhysRect> {
        self.0.lock().unwrap().children.get(&window).cloned().unwrap_or_default()
    }

    fn surfaces(&self) -> SurfaceSnapshot {
        let mut s = self.0.lock().unwrap();
        s.surfaces_calls += 1;
        s.self_surfaces.clone()
    }

    fn self_dom(&self, window: u64, _expected_frame: PhysRect) -> Vec<SelfDomNode> {
        self.0.lock().unwrap().self_dom.get(&window).cloned().unwrap_or_default()
    }
}

impl MonitorProbe for FakeScreen {
    fn layout(&self) -> MonitorLayout {
        self.0.lock().unwrap().layout.clone()
    }

    fn cursor(&self) -> PhysPoint {
        self.0.lock().unwrap().cursor
    }

    fn set_cursor(&self, point: PhysPoint) {
        self.0.lock().unwrap().cursor = point;
    }

    fn prepare_scroll_target(&self) -> Result<(), String> {
        let (delay, res) = {
            let s = self.0.lock().unwrap();
            (s.prepare_scroll_delay, s.scroll_target_error.clone().map_or(Ok(()), Err))
        };
        if !delay.is_zero() {
            std::thread::sleep(delay);
        }
        res
    }

    fn scroll_down(&self) -> Result<bool, String> {
        let delay = self.0.lock().unwrap().scroll_down_delay;
        if !delay.is_zero() {
            std::thread::sleep(delay);
        }
        let mut screen = self.0.lock().unwrap();
        if screen.scroll_skips > 0 {
            screen.scroll_skips -= 1;
            return Ok(false);
        }
        if let Some(err) = screen.scroll_down_error.clone() {
            return Err(err);
        }
        screen.scrolls += 1;
        if let Some(frames) = screen.scrolled_frames.pop_front() {
            screen.frames = Some(frames);
        }
        Ok(true)
    }

    fn scroll_step_px(&self, _monitor: &Monitor) -> Option<u32> {
        self.0.lock().unwrap().scroll_step_px
    }
}

impl ink_app::service::ScrollStepPort for FakeScreen {
    fn prepare_scroll_target(&mut self) -> Result<(), String> {
        if self.0.lock().unwrap().panic_on_scroll_prepare {
            panic!("injected scroll prepare panic");
        }
        MonitorProbe::prepare_scroll_target(self)
    }

    fn prepare_scroll_target_at(&mut self, expected_cursor: PhysPoint, slop: u32) -> Result<(), String> {
        if self.0.lock().unwrap().panic_on_scroll_prepare {
            panic!("injected scroll prepare panic");
        }
        MonitorProbe::prepare_scroll_target_at(self, expected_cursor, slop)
    }

    fn capture_region(&mut self, monitor: &Monitor, rect: PhysRect) -> Result<Vec<u8>, String> {
        if self.0.lock().unwrap().panic_on_scroll_step {
            panic!("injected scroll step panic");
        }
        ScreenSource::capture_region(self, monitor, rect)
    }

    fn scroll_down(&mut self) -> Result<bool, String> {
        MonitorProbe::scroll_down(self)
    }

    fn scroll_down_at(&mut self, expected_cursor: PhysPoint, slop: u32) -> Result<bool, String> {
        MonitorProbe::scroll_down_at(self, expected_cursor, slop)
    }
}

#[derive(Debug, Default)]
pub struct OverlayLog {
    pub last_thumbnail: Option<(u32, u32, Vec<u8>)>,
    pub prepared: usize,
    /// 지금 보이는 세션과 쥔 이미지 수
    pub showing: Option<(u64, usize)>,
    pub shown: Vec<OverlaySession>,
    pub fail_show: bool,
    /// 네이티브 정지 화면 창이 있는 척(진입 시간 끝점 시험)
    pub native: bool,
    pub highlights: Vec<Option<PhysRect>>,
    /// 판서로 띄운 세션과 받은 배경 이미지 크기(칠판은 None)
    pub draws: Vec<(DrawSession, Option<(u32, u32)>)>,
    /// 판서 진입 시 함께 전달된 사전 확대 덮개 프레임 `(session, cover)`
    pub draw_covers: Vec<(u64, Option<Frame>)>,
    /// `hide_draw_cover` 호출 횟수
    pub hide_draw_cover_calls: usize,
    /// 캡처 주석(4.9): 오버레이에 부탁한 주석 층(받은 순서)
    pub commit_requests: Vec<ink_app::capture::CommitRequest>,
    /// 주석 층을 부탁할 길이 없는 척(request_commit = false)
    pub no_commit: bool,
    /// 잔상·셔터 플래시 기록 `(session, rect, is_shutter_flash)`
    pub afterimages: Vec<(u64, PhysRect, bool)>,
    /// 연속 캡처 전 진행 중 잔상 취소 호출 횟수
    pub afterimage_cancels: usize,
    /// `set_keep_warm` 이력
    pub keep_warm_log: Vec<bool>,
    /// 모니터별 가상 창 핸들
    pub overlay_handles: BTreeMap<u32, isize>,
    /// 최근 캡처 썸네일 저장소 등록 현황(`id -> (w, h)`)
    pub recent_thumbnails: BTreeMap<u64, (u32, u32)>,
    /// 첫 장면이 늦어 다시 띄우라고 부탁받은 세션(받은 순서)
    pub stall_recoveries: Vec<u64>,
}

#[derive(Clone, Default)]
pub struct FakeOverlay(pub Arc<Mutex<OverlayLog>>);

impl OverlayHost for FakeOverlay {
    fn prepare(&mut self, _layout: &MonitorLayout) {
        self.0.lock().unwrap().prepared += 1;
    }

    fn show(&mut self, session: &OverlaySession, frames: Vec<Frame>) -> Result<Option<std::time::Instant>, String> {
        let mut o = self.0.lock().unwrap();
        if o.fail_show {
            return Err("webview gone".into());
        }
        o.showing = Some((session.session, frames.len()));
        o.shown.push(session.clone());
        Ok(o.native.then(std::time::Instant::now))
    }

    fn highlight(&mut self, _session: u64, rect: Option<PhysRect>) {
        self.0.lock().unwrap().highlights.push(rect);
    }

    fn hide(&mut self, session: u64) {
        let mut o = self.0.lock().unwrap();
        if o.showing.map(|(s, _)| s) == Some(session) {
            o.showing = None;
        }
    }

    fn recover_stalled(&mut self, session: u64) -> Option<String> {
        self.0.lock().unwrap().stall_recoveries.push(session);
        Some(format!("fake re-shown {session}"))
    }

    fn thumbnail(&mut self, w: u32, h: u32, bgra: Vec<u8>) -> Option<String> {
        self.0.lock().unwrap().last_thumbnail = Some((w, h, bgra));
        Some(format!("fake://thumb/{w}x{h}"))
    }

    fn put_recent_thumbnail(&mut self, id: u64, w: u32, h: u32, _bgra: std::sync::Arc<Vec<u8>>) {
        self.0.lock().unwrap().recent_thumbnails.insert(id, (w, h));
    }

    fn retain_recent_thumbnails(&mut self, ids: &[u64]) {
        self.0
            .lock()
            .unwrap()
            .recent_thumbnails
            .retain(|id, _| ids.contains(id));
    }

    fn request_commit(&mut self, request: &ink_app::capture::CommitRequest) -> bool {
        let mut o = self.0.lock().unwrap();
        if o.no_commit {
            return false;
        }
        o.commit_requests.push(*request);
        true
    }

    fn show_draw(&mut self, session: &DrawSession, frame: Option<Frame>) -> Result<Option<String>, String> {
        self.show_draw_with_cover(session, frame, None)
    }

    fn show_draw_with_cover(
        &mut self,
        session: &DrawSession,
        frame: Option<Frame>,
        cover: Option<&Frame>,
    ) -> Result<Option<String>, String> {
        let mut o = self.0.lock().unwrap();
        if o.fail_show {
            return Err("webview gone".into());
        }
        o.showing = Some((session.session, usize::from(frame.is_some())));
        o.draws.push((session.clone(), frame.as_ref().map(|f| (f.width, f.height))));
        o.draw_covers.push((session.session, cover.cloned()));
        Ok(frame.map(|f| format!("fake://frame/{}/{}", session.session, f.monitor_id)))
    }

    fn hide_draw_cover(&mut self) {
        self.0.lock().unwrap().hide_draw_cover_calls += 1;
    }

    fn flash_afterimage(&mut self, session: u64, rect: PhysRect, _layout: &MonitorLayout) {
        self.0.lock().unwrap().afterimages.push((session, rect, false));
    }

    fn flash_shutter(&mut self, session: u64, rect: PhysRect, _layout: &MonitorLayout) {
        self.0.lock().unwrap().afterimages.push((session, rect, true));
    }

    fn cancel_afterimage(&mut self) {
        self.0.lock().unwrap().afterimage_cancels += 1;
    }

    fn overlay_window_handle(&self, monitor_id: u32) -> Option<isize> {
        self.0.lock().unwrap().overlay_handles.get(&monitor_id).copied()
    }

    fn set_keep_warm(&mut self, warm: bool) {
        self.0.lock().unwrap().keep_warm_log.push(warm);
    }
}

#[derive(Debug, Default)]
pub struct Disk {
    pub file: Option<Value>,
    pub fail_writes: bool,
    pub read_only: bool,
    pub writes: usize,
    pub load_outcome: Option<ink_app::LoadOutcome>,
    pub load_notice: Option<String>,
    pub has_legacy_artifact: bool,
    pub write_delay: std::time::Duration,
    pub fail_on_write_index: Option<usize>,
    pub write_attempts: usize,
}

#[derive(Clone, Default)]
pub struct MemoryStore(pub Arc<Mutex<Disk>>);

impl SettingsStore for MemoryStore {
    fn load(&mut self) -> Loaded {
        let d = self.0.lock().unwrap();
        let outcome = d.load_outcome.unwrap_or_else(|| {
            if d.file.is_some() {
                ink_app::LoadOutcome::Loaded
            } else {
                ink_app::LoadOutcome::NotFound
            }
        });
        Loaded {
            file: d.file.clone(),
            notice: d.load_notice.clone(),
            outcome,
            has_legacy_artifact: d.has_legacy_artifact || d.file.is_some(),
        }
    }

    fn save_section(&mut self, name: &str, data: &Value) -> Result<(), StoreError> {
        let delay = self.0.lock().unwrap().write_delay;
        if !delay.is_zero() {
            std::thread::sleep(delay);
        }
        let mut d = self.0.lock().unwrap();
        d.write_attempts += 1;
        let attempt = d.write_attempts;
        if d.fail_writes || d.read_only || d.fail_on_write_index == Some(attempt) {
            return Err(StoreError::Io("disk full".into()));
        }
        let mut file = d.file.clone().unwrap_or_else(|| serde_json::json!({ "schemaVersion": 3, "sections": {} }));
        let rev = file["sections"][name]["revision"].as_u64().unwrap_or(0) + 1;
        file["sections"][name] = serde_json::json!({ "revision": rev, "data": data });
        d.file = Some(file);
        d.writes += 1;
        Ok(())
    }

    fn location(&self) -> StoreLocation {
        StoreLocation { path: "memory://settings.json".into(), portable: false, read_only: self.0.lock().unwrap().read_only }
    }
}

#[derive(Debug, Default)]
pub struct Inbox {
    pub rect_renderer: Option<std::sync::mpsc::Sender<ink_app::capture::RectRenderJob>>,
    pub islands: Vec<IslandEvent>,
    pub states: usize,
    /// `screen-ink://capture`로 보낸 고르기 상태
    pub captures: Vec<ink_app::CaptureView>,
    /// 캡처 주석 실행 취소·다시 실행 명령(세션, 모니터 id, 명령)
    pub capture_commands: Vec<(u64, u32, String)>,
    /// `screen-ink://draw`로 보낸 판서 세션
    pub draws: Vec<DrawSession>,
    /// 섬 단추 → 판서 엔진 명령(세션, 명령)
    pub draw_commands: Vec<(u64, String)>,
    /// 실시간 확대 HUD 상태(`None` = 끝)
    pub zooms: Vec<Option<ink_app::LiveZoomState>>,
    /// 창 추적 녹화 빨간 꺾쇠 변화 기록(`Some(rect)` = 표시/이동, `None` = 숨김)
    pub record_frames: Vec<Option<PhysRect>>,
    /// 우측 하단 캡처 완료 프리뷰 카드(`None` = 닫기)
    pub capture_toasts: Vec<Option<ink_app::CaptureToastEvent>>,
    /// 찰칵 소리 재생 호출 횟수
    pub shutter_sounds: usize,
    /// 비동기 이미지 저장 지연 시험 모드(`true`면 `deferred_image_saves`에 티켓만 적재)
    pub defer_image_saves: bool,
    pub deferred_image_saves: Vec<ink_app::ImageSaveTicket>,
    /// 다른 이름으로 저장 대화상자 요청(`true`면 대화상자를 열 수 있는 환경으로 보고 적재)
    pub save_as_dialog: bool,
    pub save_as_requests: Vec<ink_app::capture::SaveAsRequest>,
    /// 판서/칠판 중 F1/F2 합성 캡처 요청 수락 여부(기본 `false` — 기존 전환 테스트 보존)
    pub accept_draw_capture: bool,
    pub draw_capture_requests: Vec<ink_app::DrawCaptureRequest>,
}

#[derive(Clone, Default)]
pub struct RecordingNotifier(pub Arc<Mutex<Inbox>>);

impl Notifier for RecordingNotifier {
    fn state(&self, _state: &InkState) {
        self.0.lock().unwrap().states += 1;
    }

    fn island(&self, event: &IslandEvent) {
        self.0.lock().unwrap().islands.push(event.clone());
    }

    fn capture(&self, view: &ink_app::CaptureView) {
        self.0.lock().unwrap().captures.push(view.clone());
    }

    fn capture_command(&self, session: u64, monitor_id: u32, command: &str) {
        self.0.lock().unwrap().capture_commands.push((session, monitor_id, command.to_string()));
    }

    fn draw(&self, session: &DrawSession) {
        self.0.lock().unwrap().draws.push(session.clone());
    }

    fn draw_command(&self, session: u64, command: &str) {
        self.0.lock().unwrap().draw_commands.push((session, command.to_string()));
    }

    fn zoom(&self, state: Option<&ink_app::LiveZoomState>) {
        self.0.lock().unwrap().zooms.push(state.cloned());
    }

    fn record_frame(&self, rect: Option<PhysRect>) {
        self.0.lock().unwrap().record_frames.push(rect);
    }

    fn capture_toast(&self, event: Option<&ink_app::CaptureToastEvent>) {
        self.0.lock().unwrap().capture_toasts.push(event.cloned());
    }

    fn play_shutter_sound(&self) {
        self.0.lock().unwrap().shutter_sounds += 1;
    }

    fn spawn_rect_render(
        &self,
        job: ink_app::capture::RectRenderJob,
    ) -> Result<(), ink_app::capture::RectRenderJob> {
        match &self.0.lock().unwrap().rect_renderer {
            Some(sender) => sender.send(job).map_err(|e| e.0),
            None => Err(job),
        }
    }

    fn spawn_image_save(&self, ticket: ink_app::ImageSaveTicket) -> bool {
        let mut g = self.0.lock().unwrap();
        if g.defer_image_saves {
            g.deferred_image_saves.push(ticket);
            return true;
        }
        false
    }

    fn request_save_as(&self, req: ink_app::capture::SaveAsRequest) -> Result<(), Box<ink_app::capture::SaveAsRequest>> {
        let mut g = self.0.lock().unwrap();
        if !g.save_as_dialog {
            return Err(Box::new(req));
        }
        g.save_as_requests.push(req);
        Ok(())
    }

    fn request_draw_capture(&self, req: ink_app::DrawCaptureRequest) -> bool {
        let mut g = self.0.lock().unwrap();
        if !g.accept_draw_capture {
            return false;
        }
        g.draw_capture_requests.push(req);
        true
    }
}

/// UIA 색인 흉내: 창 → 요소들. 부탁받은 창을 기록한다.
#[derive(Debug, Default)]
pub struct ElementScene {
    pub by_window: HashMap<u64, Vec<ink_domain::recog::ElementCand>>,
    pub requested: Vec<u64>,
    pub cleared: usize,
}

#[derive(Clone, Default)]
pub struct FakeElements(pub Arc<Mutex<ElementScene>>);

impl ink_app::ElementSource for FakeElements {
    fn request(&self, window: u64, _exe: &str) {
        let mut s = self.0.lock().unwrap();
        if !s.requested.contains(&window) {
            s.requested.push(window);
        }
    }

    fn elements_at(&self, window: u64, p: PhysPoint) -> Vec<ink_domain::recog::ElementCand> {
        self.0.lock().unwrap().by_window.get(&window).map(|v| v.iter().filter(|e| e.rect.contains(p)).copied().collect()).unwrap_or_default()
    }

    fn elements(&self, window: u64) -> Vec<ink_domain::recog::ElementCand> {
        self.0.lock().unwrap().by_window.get(&window).cloned().unwrap_or_default()
    }

    fn clear(&self) {
        self.0.lock().unwrap().cleared += 1;
    }
}

#[derive(Debug, Default)]
pub struct Desk {
    pub images: Vec<(u32, u32)>,
    pub texts: Vec<String>,
    pub saved: Vec<(String, String, u32, u32)>,
    pub saved_opts: Vec<ink_domain::output::SaveImageOpts>,
    pub saved_date_dirs: Vec<Option<String>>,
    pub saved_to_paths: Vec<String>,
    pub alpha_preserved_copies: usize,
    pub clipboard_locked: bool,
    pub copy_delay: std::time::Duration,
    pub fail_save: bool,
    /// 클립보드에 넣은 그림 화소(BGRA) — `images`와 같은 순서
    pub image_bgra: Vec<Vec<u8>>,
    /// 클립보드에 넣은 이미지의 CC-BY 출처 문자열 — `images`와 같은 순서
    pub image_attributions: Vec<Option<String>>,
    /// 저장한 그림 화소(BGRA) — `saved`와 같은 순서
    pub saved_bgra: Vec<Vec<u8>>,
    /// 저장한 이미지의 CC-BY 출처 문자열 — `saved`와 같은 순서
    pub saved_attributions: Vec<Option<String>>,
    /// 저장 폴더에 이미 있는 척할 파일 이름(일련번호 건너뛰기 시험)
    pub existing_names: std::collections::HashSet<String>,
    /// `file_exists`를 부른 횟수(서비스 잠금 안 파일 확인 계측)
    pub exists_checks: usize,
    /// `file_exists` 호출 시 지연(느린 네트워크 드라이브 흉내)
    pub file_exists_delay: std::time::Duration,
}

/// 클립보드·저장 폴더 흉내.
#[derive(Clone, Default)]
pub struct FakeDesk(pub Arc<Mutex<Desk>>);

impl ink_app::Clipboard for FakeDesk {
    fn set_image(&mut self, w: u32, h: u32, bgra: &[u8]) -> Result<(), String> {
        self.set_image_with_xmp(w, h, bgra, None)
    }

    fn set_image_preserving_alpha(&mut self, w: u32, h: u32, bgra: &[u8]) -> Result<(), String> {
        self.set_image_preserving_alpha_with_xmp(w, h, bgra, None)
    }

    fn set_image_with_xmp(&mut self, w: u32, h: u32, bgra: &[u8], attribution: Option<&str>) -> Result<(), String> {
        let mut d = self.0.lock().unwrap();
        std::thread::sleep(d.copy_delay);
        if d.clipboard_locked {
            return Err("locked".into());
        }
        d.images.push((w, h));
        d.image_bgra.push(bgra.to_vec());
        d.image_attributions.push(attribution.map(str::to_string));
        Ok(())
    }

    fn set_image_preserving_alpha_with_xmp(
        &mut self,
        w: u32,
        h: u32,
        bgra: &[u8],
        attribution: Option<&str>,
    ) -> Result<(), String> {
        let mut d = self.0.lock().unwrap();
        std::thread::sleep(d.copy_delay);
        if d.clipboard_locked {
            return Err("locked".into());
        }
        d.alpha_preserved_copies += 1;
        d.images.push((w, h));
        d.image_bgra.push(bgra.to_vec());
        d.image_attributions.push(attribution.map(str::to_string));
        Ok(())
    }

    fn set_text(&mut self, text: &str) -> Result<(), String> {
        self.0.lock().unwrap().texts.push(text.into());
        Ok(())
    }
}

impl ink_app::FileSink for FakeDesk {
    fn file_exists(&self, _folder: &str, _date_dir: Option<&str>, file_name: &str) -> bool {
        let (delay, exists) = {
            let mut d = self.0.lock().unwrap();
            d.exists_checks += 1;
            (d.file_exists_delay, d.existing_names.contains(file_name))
        };
        if !delay.is_zero() {
            std::thread::sleep(delay);
        }
        exists
    }

    fn save_png(&mut self, folder: &str, stem: &str, w: u32, h: u32, bgra: &[u8]) -> Result<ink_app::SavedFile, String> {
        self.save_image(folder, stem, w, h, bgra, &ink_domain::output::SaveImageOpts::default(), None)
    }

    #[allow(clippy::too_many_arguments)]
    fn save_image(
        &mut self,
        folder: &str,
        stem: &str,
        w: u32,
        h: u32,
        bgra: &[u8],
        opts: &ink_domain::output::SaveImageOpts,
        date_dir: Option<&str>,
    ) -> Result<ink_app::SavedFile, String> {
        self.save_image_with_xmp(folder, stem, w, h, bgra, opts, date_dir, None)
    }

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
        attribution: Option<&str>,
    ) -> Result<ink_app::SavedFile, String> {
        let mut d = self.0.lock().unwrap();
        if d.fail_save {
            return Err("disk full".into());
        }
        let (out_w, out_h) = opts.target_size(w, h);
        let ext = opts.format.ext();
        d.saved.push((folder.into(), stem.into(), out_w, out_h));
        d.saved_opts.push(opts.clone());
        d.saved_date_dirs.push(date_dir.map(str::to_string));
        d.saved_bgra.push(bgra.to_vec());
        d.saved_attributions.push(attribution.map(str::to_string));
        let bytes = bgra.len() as u64;
        drop(d);
        let dir = match date_dir {
            Some(dd) if !folder.is_empty() => format!("{folder}\\{dd}"),
            _ => folder.to_string(),
        };
        Ok(ink_app::SavedFile {
            name: format!("{stem}.{ext}"),
            path: if dir.is_empty() { format!("{stem}.{ext}") } else { format!("{dir}\\{stem}.{ext}") },
            fell_back: folder.is_empty(),
            bytes,
        })
    }

    fn save_png_to_path(&mut self, path: &str, w: u32, h: u32, bgra: &[u8]) -> Result<ink_app::SavedFile, String> {
        self.save_image_to_path(path, w, h, bgra, &ink_domain::output::SaveImageOpts::default())
    }

    fn save_image_to_path(
        &mut self,
        path: &str,
        w: u32,
        h: u32,
        bgra: &[u8],
        opts: &ink_domain::output::SaveImageOpts,
    ) -> Result<ink_app::SavedFile, String> {
        let mut d = self.0.lock().unwrap();
        if d.fail_save {
            return Err("disk full".into());
        }
        let (out_w, out_h) = opts.target_size(w, h);
        let (folder, mut name) = match path.rsplit_once(['/', '\\']) {
            Some((dir, file)) => (dir.to_string(), file.to_string()),
            None => (String::new(), path.to_string()),
        };
        let detected = std::path::Path::new(&name)
            .extension()
            .and_then(|e| e.to_str())
            .and_then(ink_domain::output::ImageFormat::from_extension);
        let final_path = if detected.is_some() {
            path.to_string()
        } else {
            let ext = opts.format.ext();
            name = format!("{name}.{ext}");
            format!("{path}.{ext}")
        };
        let stem = match name.rsplit_once('.') {
            Some((s, _)) if !s.is_empty() => s.to_string(),
            _ => name.clone(),
        };
        d.saved.push((folder, stem, out_w, out_h));
        d.saved_opts.push(opts.clone());
        d.saved_to_paths.push(final_path.clone());
        d.saved_bgra.push(bgra.to_vec());
        Ok(ink_app::SavedFile { name, path: final_path, fell_back: false, bytes: bgra.len() as u64 })
    }

    fn write_case(&mut self, dir: &str, case: &ink_app::case::Case, frames: &[Frame]) -> Result<String, String> {
        replay::save(std::path::Path::new(dir), case, frames)?;
        Ok(format!("{dir}/{}.json", case.id))
    }
}

/// 핀 창 흉내: 연 핀(id → 자리·크기·표시상태)과 닫은 id를 기록한다.
#[derive(Debug, Default)]
pub struct PinBoard {
    pub open: BTreeMap<u64, (PhysRect, u32, u32)>,
    pub specs: BTreeMap<u64, ink_app::PinOpenSpec>,
    pub visible: BTreeMap<u64, bool>,
    pub rescued: usize,
    pub closed: Vec<u64>,
    pub fail_open: bool,
    pub style_updates: Vec<(u64, String, String, u64)>,
    pub text_updates: Vec<(u64, String, u32, bool)>,
    /// 핀 그림 화소(BGRA, 열린 핀)
    pub bgra: BTreeMap<u64, Arc<Vec<u8>>>,
}

#[derive(Clone, Default)]
pub struct FakePins(pub Arc<Mutex<PinBoard>>);

impl ink_app::PinHost for FakePins {
    fn open(&mut self, id: u64, spec: ink_app::PinOpenSpec) -> Result<(), String> {
        let mut b = self.0.lock().unwrap();
        if b.fail_open {
            return Err("no window".into());
        }
        let (w, h, bgra) = match &spec.kind {
            ink_app::PinOpenKind::Image { w, h, bgra, .. } => (*w, *h, Some(bgra.clone())),
            ink_app::PinOpenKind::Color { .. } | ink_app::PinOpenKind::Text { .. } => {
                (spec.rect.w.max(1) as u32, spec.rect.h.max(1) as u32, None)
            }
        };
        b.open.insert(id, (spec.rect, w, h));
        b.visible.insert(id, spec.show_immediately);
        b.specs.insert(id, spec);
        if let Some(px) = bgra {
            b.bgra.insert(id, px);
        }
        Ok(())
    }

    fn close(&mut self, id: u64) {
        let mut b = self.0.lock().unwrap();
        b.open.remove(&id);
        b.specs.remove(&id);
        b.visible.remove(&id);
        b.bgra.remove(&id);
        b.closed.push(id);
    }

    fn set_visible(&mut self, ids: &[u64], visible: bool) {
        let mut b = self.0.lock().unwrap();
        for id in ids {
            if b.open.contains_key(id) {
                b.visible.insert(*id, visible);
            }
        }
    }

    fn visible_origins(&self) -> Vec<PhysPoint> {
        let b = self.0.lock().unwrap();
        b.open
            .iter()
            .filter(|(id, _)| b.visible.get(id).copied().unwrap_or(false))
            .map(|(_, (rect, _, _))| PhysPoint { x: rect.x, y: rect.y })
            .collect()
    }

    fn rescue(&mut self, layout: &MonitorLayout) {
        let mut b = self.0.lock().unwrap();
        b.rescued += 1;
        let ids: Vec<u64> = b.open.keys().copied().collect();
        for id in ids {
            if let Some((rect, w, h)) = b.open.get(&id).copied() {
                let (base, zoom) = b.specs.get(&id).map(|s| (s.base_logical, s.zoom)).unwrap_or(((w.max(1) as f64, h.max(1) as f64), 100));
                if let Some(next) = ink_domain::pin::rescue_pin_to_layout(rect, base, zoom, layout) {
                    b.open.insert(id, (next, next.w.max(1) as u32, next.h.max(1) as u32));
                    if let Some(spec) = b.specs.get_mut(&id) {
                        spec.rect = next;
                    }
                }
            }
        }
    }

    fn apply_fit(&mut self, id: u64, rect: PhysRect, base_logical: (f64, f64), show: bool, _provisional: bool) {
        let mut b = self.0.lock().unwrap();
        if let Some((_, w, h)) = b.open.get(&id).copied() {
            b.open.insert(id, (rect, w, h));
            b.visible.insert(id, show);
            if let Some(spec) = b.specs.get_mut(&id) {
                spec.rect = rect;
                spec.base_logical = base_logical;
                spec.show_immediately = show;
            }
        }
    }

    fn apply_reflow(&mut self, id: u64, rect: PhysRect, base_logical: (f64, f64), layout_rev: u64) {
        let mut b = self.0.lock().unwrap();
        if let Some((_, w, h)) = b.open.get(&id).copied() {
            b.open.insert(id, (rect, w, h));
            if let Some(spec) = b.specs.get_mut(&id) {
                spec.rect = rect;
                spec.base_logical = base_logical;
                spec.layout_rev = layout_rev;
            }
        }
    }

    fn update_style(&mut self, updates: &[(u64, String, String, u64)]) {
        let mut b = self.0.lock().unwrap();
        for (id, theme_id, image_frame, layout_rev) in updates {
            if let Some(spec) = b.specs.get_mut(id) {
                spec.theme_id = theme_id.clone();
                spec.image_frame = image_frame.clone();
                spec.layout_rev = *layout_rev;
            }
            b.style_updates.push((*id, theme_id.clone(), image_frame.clone(), *layout_rev));
        }
    }

    fn update_text(&mut self, id: u64, display: String, truncated_lines: u32, truncated_chars: bool) {
        let mut b = self.0.lock().unwrap();
        if let Some(spec) = b.specs.get_mut(&id) {
            if let ink_app::PinOpenKind::Text {
                display: d,
                truncated_lines: tl,
                truncated_chars: tc,
                ..
            } = &mut spec.kind
            {
                *d = display.clone();
                *tl = truncated_lines;
                *tc = truncated_chars;
            }
        }
        b.text_updates.push((id, display, truncated_lines, truncated_chars));
    }

    fn current_rect_and_zoom(&self, id: u64) -> Option<(PhysRect, u32)> {
        let b = self.0.lock().unwrap();
        let (rect, _, _) = b.open.get(&id).copied()?;
        let zoom = b.specs.get(&id).map(|s| s.zoom).unwrap_or(100);
        Some((rect, zoom))
    }
}

/// 고정 시계(2026-03-04 09:05:07).
#[derive(Clone, Default)]
pub struct FixedClock;

impl ink_app::Clock for FixedClock {
    fn local(&self) -> ink_domain::naming::NameContext {
        ink_domain::naming::NameContext { year: 2026, month: 3, day: 4, hour: 9, minute: 5, second: 7, app: None, n: 0 }
    }

    fn unix(&self) -> u64 {
        1_772_582_707
    }
}

/// 여러 가짜에 걸친 호출 순서(5.3: 돋보기 숨김 → 화면 갱신 기다림 → 캡처 → 판서 창).
/// `FakeWorld::ports()`·`magnifier_port()`가 화면·돋보기·오버레이를 감싸 이름을 남긴다:
/// `magnifier.start` · `magnifier.stop` · `magnifier.wait_hidden` · `screen.capture` · `overlay.show` · `overlay.show_draw` · `overlay.hide`.
#[derive(Clone, Default)]
pub struct Timeline(pub Arc<Mutex<Vec<&'static str>>>);

impl Timeline {
    pub fn push(&self, what: &'static str) {
        self.0.lock().unwrap().push(what);
    }

    pub fn events(&self) -> Vec<&'static str> {
        self.0.lock().unwrap().clone()
    }

    pub fn clear(&self) {
        self.0.lock().unwrap().clear();
    }
}

struct TracedScreen(FakeScreen, Timeline);

impl ScreenSource for TracedScreen {
    fn capture(&mut self, layout: &MonitorLayout) -> Result<Vec<Frame>, String> {
        self.1.push("screen.capture");
        self.0.capture(layout)
    }

    fn capture_region(&mut self, monitor: &Monitor, rect: PhysRect) -> Result<Vec<u8>, String> {
        self.0.capture_region(monitor, rect)
    }

    fn cursor_sprite(&mut self) -> Option<ink_domain::image::CursorSprite> {
        self.0.cursor_sprite()
    }

    fn clear_cached_frames(&mut self) {
        self.0.clear_cached_frames();
    }

    // 단계 6 창 캡처도 그대로 넘긴다(감싸개가 기본 구현 "지원 안 함"으로 가리지 않게)
    fn prepare_window(&mut self, window: Option<u64>) {
        self.0.prepare_window(window);
    }

    fn capture_window(&mut self, window: u64, bounds: PhysRect) -> Result<ink_app::WindowShot, String> {
        self.1.push("screen.captureWindow");
        self.0.capture_window(window, bounds)
    }
}

struct TracedOverlay(FakeOverlay, Timeline);

impl OverlayHost for TracedOverlay {
    fn prepare(&mut self, layout: &MonitorLayout) {
        self.0.prepare(layout);
    }

    fn show(&mut self, session: &OverlaySession, frames: Vec<Frame>) -> Result<Option<std::time::Instant>, String> {
        self.1.push("overlay.show");
        self.0.show(session, frames)
    }

    fn highlight(&mut self, session: u64, rect: Option<PhysRect>) {
        self.0.highlight(session, rect);
    }

    fn hide(&mut self, session: u64) {
        self.1.push("overlay.hide");
        self.0.hide(session);
    }

    fn thumbnail(&mut self, w: u32, h: u32, bgra: Vec<u8>) -> Option<String> {
        self.0.thumbnail(w, h, bgra)
    }

    fn put_recent_thumbnail(&mut self, id: u64, w: u32, h: u32, bgra: std::sync::Arc<Vec<u8>>) {
        self.0.put_recent_thumbnail(id, w, h, bgra);
    }

    fn retain_recent_thumbnails(&mut self, ids: &[u64]) {
        self.0.retain_recent_thumbnails(ids);
    }

    fn show_draw(&mut self, session: &DrawSession, frame: Option<Frame>) -> Result<Option<String>, String> {
        self.1.push("overlay.show_draw");
        self.0.show_draw(session, frame)
    }

    fn show_draw_with_cover(
        &mut self,
        session: &DrawSession,
        frame: Option<Frame>,
        cover: Option<&Frame>,
    ) -> Result<Option<String>, String> {
        self.1.push("overlay.show_draw");
        self.0.show_draw_with_cover(session, frame, cover)
    }

    fn hide_draw_cover(&mut self) {
        self.1.push("overlay.hide_draw_cover");
        self.0.hide_draw_cover();
    }

    fn flash_afterimage(&mut self, session: u64, rect: PhysRect, layout: &MonitorLayout) {
        self.0.flash_afterimage(session, rect, layout);
    }

    fn flash_shutter(&mut self, session: u64, rect: PhysRect, layout: &MonitorLayout) {
        self.0.flash_shutter(session, rect, layout);
    }

    fn cancel_afterimage(&mut self) {
        self.0.cancel_afterimage();
    }

    fn request_commit(&mut self, request: &ink_app::capture::CommitRequest) -> bool {
        self.1.push("overlay.request_commit");
        self.0.request_commit(request)
    }

    fn overlay_window_handle(&self, monitor_id: u32) -> Option<isize> {
        self.0.overlay_window_handle(monitor_id)
    }

    fn set_keep_warm(&mut self, warm: bool) {
        self.0.set_keep_warm(warm);
    }

    fn recover_stalled(&mut self, session: u64) -> Option<String> {
        self.1.push("overlay.recover_stalled");
        self.0.recover_stalled(session)
    }
}

struct TracedMagnifier(FakeMagnifier, Timeline);

impl ink_app::Magnifier for TracedMagnifier {
    fn start(&mut self, monitor: PhysRect, source: PhysRect, scale: f64) -> Result<(), String> {
        self.1.push("magnifier.start");
        self.0.start(monitor, source, scale)
    }

    fn start_frame(&mut self, monitor: PhysRect, frame: ink_app::MagnifierFrame) -> Result<(), String> {
        self.1.push("magnifier.start");
        self.0.start_frame(monitor, frame)
    }

    fn update(&mut self, source: PhysRect, scale: f64) -> Result<(), String> {
        self.0.update(source, scale)
    }

    fn update_frame(&mut self, frame: ink_app::MagnifierFrame) -> Result<(), String> {
        self.0.update_frame(frame)
    }

    fn set_share_compat(&mut self, compat: bool) {
        self.0.set_share_compat(compat);
    }

    fn prewarm(&mut self) {
        self.0.prewarm();
    }

    fn reconfigure_share_compat(&mut self, monitor: PhysRect, frame: ink_app::MagnifierFrame, compat: bool) -> Result<(), String> {
        self.0.reconfigure_share_compat(monitor, frame, compat)
    }

    fn stop(&mut self) {
        self.1.push("magnifier.stop");
        self.0.stop();
    }

    fn wait_hidden(&mut self) -> Result<(), String> {
        self.1.push("magnifier.wait_hidden");
        self.0.wait_hidden()
    }

    fn original_frame(&self) -> Option<Frame> {
        self.0.original_frame()
    }

    fn pause(&mut self) -> Result<ink_app::PauseOutcome, String> {
        self.1.push("magnifier.pause");
        self.0.pause()
    }

    fn pause_snapshot(&mut self) -> (Option<Frame>, Result<ink_app::PauseOutcome, String>) {
        self.1.push("magnifier.pause");
        self.0.pause_snapshot()
    }

    fn hide_paused(&mut self) {
        self.1.push("magnifier.hide_paused");
        self.0.hide_paused();
    }

    fn resume_frame(&mut self, frame: ink_app::MagnifierFrame, overlay_hint: Option<isize>) -> Result<(), String> {
        self.1.push("magnifier.resume_frame");
        self.0.resume_frame(frame, overlay_hint)
    }

    fn finish_resume(&mut self, frame: ink_app::MagnifierFrame) -> Result<(), String> {
        self.1.push("magnifier.finish_resume");
        self.0.finish_resume(frame)
    }

    fn mark_draw_visible(&mut self) {
        self.1.push("magnifier.mark_draw_visible");
        self.0.mark_draw_visible();
    }

    fn cancel_transition(&mut self) {
        self.1.push("magnifier.cancel_transition");
        self.0.cancel_transition();
    }

    fn refresh_display_profile(&mut self) {
        self.0.refresh_display_profile();
    }

    fn supports_click_draw(&self) -> bool {
        self.0.supports_click_draw()
    }
}

/// 한 장면에 필요한 가짜 넷을 함께 만들고, 손잡이를 돌려준다.
#[derive(Clone, Default)]
pub struct FakeWorld {
    pub hotkeys: FakeHotkeys,
    pub probe: FakeProbe,
    pub store: MemoryStore,
    pub notifier: RecordingNotifier,
    pub screen: FakeScreen,
    pub overlay: FakeOverlay,
    pub elements: FakeElements,
    pub desk: FakeDesk,
    pub pins: FakePins,
    /// 실시간 확대 돋보기(`InkService::set_magnifier(w.magnifier_port())`로 꽂는다)
    pub magnifier: FakeMagnifier,
    /// 진짜 V 엔진(그 자리에서 전처리)을 쓸지
    pub vision: bool,
    /// 화면·돋보기·오버레이 호출 순서
    pub timeline: Timeline,
    /// 녹화기(`install_recorder`로 서비스에 끼운다)
    pub recorder: FakeRecorder,
}

impl FakeWorld {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn ports(&self) -> Ports {
        self.ports_with_store(Box::new(self.store.clone()))
    }

    pub fn ports_with_store(&self, store: Box<dyn SettingsStore>) -> Ports {
        Ports {
            hotkeys: Box::new(self.hotkeys.clone()),
            probe: Box::new(self.probe.clone()),
            store,
            notifier: Box::new(self.notifier.clone()),
            screen: Box::new(TracedScreen(self.screen.clone(), self.timeline.clone())),
            windows: Box::new(self.screen.clone()),
            monitors: Box::new(self.screen.clone()),
            overlay: Box::new(TracedOverlay(self.overlay.clone(), self.timeline.clone())),
            elements: Box::new(self.elements.clone()),
            vision: if self.vision { Box::new(ink_app::VisionEngine::blocking()) } else { Box::new(ink_app::NoVision) },
            clipboard: Box::new(self.desk.clone()),
            files: Box::new(self.desk.clone()),
            clock: Box::new(FixedClock),
            pins: Box::new(self.pins.clone()),
        }
    }

    pub fn running(&self, exe: &[&str]) -> &Self {
        self.probe.0.lock().unwrap().running = exe.iter().map(|s| s.to_string()).collect();
        self
    }

    pub fn keyboard(&self, env: KeyboardEnv) -> &Self {
        self.probe.0.lock().unwrap().keyboard = Some(env);
        self
    }

    pub fn taken(&self, accels: &[&str]) -> &Self {
        self.hotkeys.0.lock().unwrap().taken = accels.iter().map(|s| s.to_string()).collect();
        self
    }

    pub fn is_registered(&self, accel: &str) -> bool {
        self.hotkeys.0.lock().unwrap().registered.contains_key(accel)
    }

    pub fn registered_count(&self) -> usize {
        self.hotkeys.0.lock().unwrap().registered.len()
    }

    pub fn last_island(&self) -> Option<IslandEvent> {
        self.notifier.0.lock().unwrap().islands.last().cloned()
    }

    pub fn saved(&self) -> Option<Value> {
        self.store.0.lock().unwrap().file.clone()
    }

    /// 가짜 녹화기를 서비스에 끼운다(끼우는 순간 남은 녹화를 찾는다).
    pub fn install_recorder(&self, svc: &mut ink_app::InkService) {
        svc.set_recorder(Box::new(self.recorder.clone()));
    }

    /// 스크롤 캡처 워커 스레드 포트를 서비스에 연결한다.
    pub fn install_scroll_worker(&self, svc: &mut ink_app::InkService) {
        svc.set_scroll_port(Box::new(self.screen.clone()));
    }

    pub fn islands(&self) -> Vec<IslandEvent> {
        self.notifier.0.lock().unwrap().islands.clone()
    }

    pub fn last_capture_toast(&self) -> Option<ink_app::CaptureToastEvent> {
        self.notifier.0.lock().unwrap().capture_toasts.last().cloned().flatten()
    }

    pub fn capture_toast_events(&self) -> Vec<Option<ink_app::CaptureToastEvent>> {
        self.notifier.0.lock().unwrap().capture_toasts.clone()
    }
}

// ───────────── 녹화(단계 6) ─────────────

/// 녹화기 흉내: 파일은 메모리 표(경로 → 바이트)에만 쓴다.
#[derive(Debug)]
pub struct RecBook {
    pub prepared: usize,
    pub started: Vec<ink_app::RecStartOpts>,
    pub active: bool,
    pub stopped: usize,
    pub aborted: usize,
    /// `start` 비동기 지연 및 결정적 게이트(비동기 녹화 시험용)
    pub start_delay: std::time::Duration,
    pub stop_delay: std::time::Duration,
    pub keep_delay: std::time::Duration,
    pub audio_inputs_delay: std::time::Duration,
    pub start_gate: Option<Arc<(Mutex<bool>, std::sync::Condvar)>>,
    pub start_gate_entered: Option<Arc<(Mutex<bool>, std::sync::Condvar)>>,
    pub stop_gate: Option<Arc<(Mutex<bool>, std::sync::Condvar)>>,
    pub reset_gate: Option<Arc<(Mutex<bool>, std::sync::Condvar)>>,
    pub keep_gate: Option<Arc<(Mutex<bool>, std::sync::Condvar)>>,
    pub keep_gate_entered: Option<Arc<(Mutex<bool>, std::sync::Condvar)>>,
    /// 비정상 상태 경합 카운터: `!active`에서 `stop()` 호출 / `active`에서 `start()` 호출
    pub empty_handle_stops: usize,
    pub duplicate_starts: usize,
    pub resets: usize,
    /// 다음 `prepare`가 패닉을 일으킨다(워커 단절 복구 시험용).
    pub panic_on_prepare: bool,
    /// 다음 `start`가 패닉을 일으킨다(워커 단절 복구 시험용).
    pub panic_on_start: bool,
    /// 다음 `stop`이 패닉을 일으킨다(워커 단절 복구 시험용).
    pub panic_on_stop: bool,
    /// 다음 `reset_preserving_temp`가 패닉을 일으킨다(교체 워커 초기화 패닉 시험용).
    pub panic_on_reset: bool,
    /// 다음 `start`가 이 오류로 실패
    pub fail_start: Option<String>,
    /// 다음 `stop`이 이 오류로 실패(임시 파일은 남김)
    pub fail_stop: Option<String>,
    /// 다음 상태 틱에 "스스로 멈춤"으로 돌려줄 이유
    pub failure: Option<String>,
    pub mic: bool,
    pub mic_access: ink_app::MicAccess,
    pub mic_requests: usize,
    /// `mic_access` 읽기 횟수(실기기에서는 OS 권한 서비스를 거치는 호출)
    pub mic_reads: usize,
    pub mic_active_override: Option<bool>,
    pub audio_inputs: Vec<(String, String)>,
    pub window_rect: Option<Option<PhysRect>>,
    pub free: Option<u64>,
    /// 녹화가 쓴 바이트(멈출 때 통계로)
    pub bytes: u64,
    pub elapsed_ms: u64,
    /// 임시 폴더의 파일(경로 → 바이트)
    pub temp_files: BTreeMap<String, u64>,
    /// 저장 폴더로 옮긴 것: (임시 경로, 폴더, 이름)
    pub kept: Vec<(String, String, String)>,
    pub deleted: Vec<String>,
    pub leftovers: Vec<ink_domain::recording::Leftover>,
    /// 이 임시 경로는 `keep_file` 호출 시 실패를 돌려준다(부분 복구 실패 시험용).
    pub fail_keep_paths: std::collections::HashSet<String>,
    /// 지정 폴더 쓰기 실패 시 대체 저장되는 실제 폴더(비어 있지 않으면 대체 저장 시뮬레이션).
    pub fallback_dir: Option<String>,
}

impl Default for RecBook {
    fn default() -> Self {
        Self {
            prepared: 0,
            started: Vec::new(),
            active: false,
            stopped: 0,
            aborted: 0,
            start_delay: std::time::Duration::ZERO,
            stop_delay: std::time::Duration::ZERO,
            keep_delay: std::time::Duration::ZERO,
            audio_inputs_delay: std::time::Duration::ZERO,
            start_gate: None,
            start_gate_entered: None,
            stop_gate: None,
            reset_gate: None,
            keep_gate: None,
            keep_gate_entered: None,
            empty_handle_stops: 0,
            duplicate_starts: 0,
            resets: 0,
            panic_on_prepare: false,
            panic_on_start: false,
            panic_on_stop: false,
            panic_on_reset: false,
            fail_start: None,
            fail_stop: None,
            failure: None,
            mic: false,
            mic_access: ink_app::MicAccess::Granted,
            mic_requests: 0,
            mic_reads: 0,
            mic_active_override: None,
            audio_inputs: Vec::new(),
            window_rect: None,
            free: None,
            bytes: 0,
            elapsed_ms: 0,
            temp_files: BTreeMap::new(),
            kept: Vec::new(),
            deleted: Vec::new(),
            leftovers: Vec::new(),
            fail_keep_paths: std::collections::HashSet::new(),
            fallback_dir: None,
        }
    }
}

const REC_GATE_WAIT_CAP: std::time::Duration = std::time::Duration::from_secs(5);

/// 시험 게이트가 패닉·단언 실패로 열리지 못한 채 스레드가 영구 대기하지 않도록 Drop에서 해제한다.
pub struct RecGateGuard(pub Arc<(Mutex<bool>, std::sync::Condvar)>);

impl RecGateGuard {
    pub fn release(&self) {
        let (lock, cv) = &*self.0;
        let mut ready = lock.lock().unwrap_or_else(|e| e.into_inner());
        *ready = true;
        cv.notify_all();
    }
}

impl Drop for RecGateGuard {
    fn drop(&mut self) {
        self.release();
    }
}

/// 워커가 `FakeRecorder::start`의 게이트 지점에 도달할 때까지 최대 `timeout` 동안 기다린다.
pub fn wait_rec_gate_entered(entered: &Arc<(Mutex<bool>, std::sync::Condvar)>, timeout: std::time::Duration) -> bool {
    let (lock, cv) = &**entered;
    let deadline = std::time::Instant::now() + timeout;
    let mut ready = lock.lock().unwrap_or_else(|e| e.into_inner());
    while !*ready {
        let Some(rem) = deadline.checked_duration_since(std::time::Instant::now()) else {
            return false;
        };
        if rem.is_zero() {
            return false;
        }
        let (next, res) = cv.wait_timeout(ready, rem).unwrap_or_else(|e| e.into_inner());
        ready = next;
        if res.timed_out() && !*ready {
            return false;
        }
    }
    true
}

fn wait_rec_gate(gate: Option<Arc<(Mutex<bool>, std::sync::Condvar)>>, delay: std::time::Duration) {
    if let Some(g) = gate {
        let (lock, cv) = &*g;
        let deadline = std::time::Instant::now() + REC_GATE_WAIT_CAP;
        let mut ready = lock.lock().unwrap_or_else(|e| e.into_inner());
        while !*ready {
            let rem = deadline
                .checked_duration_since(std::time::Instant::now())
                .filter(|d| !d.is_zero())
                .unwrap_or_else(|| panic!("wait_rec_gate timed out after {REC_GATE_WAIT_CAP:?}"));
            let (next, res) = cv.wait_timeout(ready, rem).unwrap_or_else(|e| e.into_inner());
            ready = next;
            if res.timed_out() && !*ready {
                panic!("wait_rec_gate timed out after {REC_GATE_WAIT_CAP:?}");
            }
        }
    }
    if !delay.is_zero() {
        std::thread::sleep(delay);
    }
}

#[derive(Clone, Default)]
pub struct FakeRecorder(pub Arc<Mutex<RecBook>>);

pub const FAKE_TEMP_DIR: &str = "T:/tmp/shookshok";

impl ink_app::Recorder for FakeRecorder {
    fn prepare(&mut self) {
        let panic_now = {
            let mut b = self.0.lock().unwrap();
            b.prepared += 1;
            b.panic_on_prepare
        };
        if panic_now {
            panic!("simulated recorder prepare panic");
        }
    }

    fn start(&mut self, opts: ink_app::RecStartOpts) -> Result<(), String> {
        let (gate, entered, delay) = {
            let mut b = self.0.lock().unwrap();
            if b.active {
                b.duplicate_starts += 1;
                return Err("already recording".into());
            }
            (b.start_gate.clone(), b.start_gate_entered.clone(), b.start_delay)
        };
        if let Some(sig) = entered {
            let (lock, cv) = &*sig;
            *lock.lock().unwrap_or_else(|e| e.into_inner()) = true;
            cv.notify_all();
        }
        wait_rec_gate(gate, delay);
        let mut b = self.0.lock().unwrap();
        if b.panic_on_start {
            drop(b);
            panic!("simulated recorder start panic");
        }
        if b.active {
            b.duplicate_starts += 1;
            return Err("already recording".into());
        }
        if let Some(e) = b.fail_start.take() {
            return Err(e);
        }
        b.temp_files.insert(opts.temp_path.to_string_lossy().into_owned(), 0);
        b.started.push(opts);
        b.active = true;
        Ok(())
    }

    fn stats(&self) -> ink_app::RecStats {
        let b = self.0.lock().unwrap();
        let (width, height) = b.started.last().map(|o| ink_domain::recording::even_size(o.target.rect().w as u32, o.target.rect().h as u32)).unwrap_or((0, 0));
        ink_app::RecStats { elapsed_ms: b.elapsed_ms, bytes: b.bytes, frames: b.elapsed_ms * 30 / 1000, width, height }
    }

    fn stop(&mut self) -> Result<ink_app::RecStats, String> {
        let (gate, delay) = {
            let mut b = self.0.lock().unwrap();
            if !b.active {
                b.empty_handle_stops += 1;
                return Err("not recording".into());
            }
            (b.stop_gate.clone(), b.stop_delay)
        };
        wait_rec_gate(gate, delay);
        let stats = self.stats();
        let mut b = self.0.lock().unwrap();
        if b.panic_on_stop {
            drop(b);
            panic!("simulated recorder stop panic");
        }
        if !b.active {
            b.empty_handle_stops += 1;
            return Err("not recording".into());
        }
        b.active = false;
        b.stopped += 1;
        if let Some(e) = b.fail_stop.take() {
            return Err(e);
        }
        if let Some(o) = b.started.last() {
            let path = o.temp_path.to_string_lossy().into_owned();
            let bytes = b.bytes;
            b.temp_files.insert(path, bytes);
        }
        Ok(stats)
    }

    fn abort(&mut self) {
        let mut b = self.0.lock().unwrap();
        b.active = false;
        b.aborted += 1;
        if let Some(o) = b.started.last() {
            let path = o.temp_path.to_string_lossy().into_owned();
            b.temp_files.remove(&path);
        }
    }

    fn reset_preserving_temp(&mut self) {
        let gate = self.0.lock().unwrap_or_else(|e| e.into_inner()).reset_gate.clone();
        wait_rec_gate(gate, std::time::Duration::ZERO);
        let mut b = self.0.lock().unwrap_or_else(|e| e.into_inner());
        if b.panic_on_reset {
            drop(b);
            panic!("simulated recorder reset panic");
        }
        b.active = false;
        b.failure = None;
        b.window_rect = None;
        b.resets += 1;
    }

    fn take_failure(&mut self) -> Option<String> {
        self.0.lock().unwrap().failure.take()
    }

    fn mic_supported(&self) -> bool {
        self.0.lock().unwrap().mic
    }

    fn mic_access(&self) -> ink_app::MicAccess {
        let mut book = self.0.lock().unwrap();
        book.mic_reads += 1;
        book.mic_access
    }

    fn request_mic_access(&mut self) {
        self.0.lock().unwrap().mic_requests += 1;
    }

    fn mic_active(&self) -> Option<bool> {
        self.0.lock().unwrap().mic_active_override
    }

    fn audio_inputs(&self) -> Vec<(String, String)> {
        let (delay, inputs) = {
            let b = self.0.lock().unwrap();
            (b.audio_inputs_delay, b.audio_inputs.clone())
        };
        if !delay.is_zero() {
            std::thread::sleep(delay);
        }
        inputs
    }

    fn take_window_rect(&mut self) -> Option<Option<PhysRect>> {
        self.0.lock().unwrap().window_rect.take()
    }

    fn temp_dir(&self) -> Option<std::path::PathBuf> {
        Some(std::path::PathBuf::from(FAKE_TEMP_DIR))
    }

    fn leftovers(&self) -> Vec<ink_domain::recording::Leftover> {
        self.0.lock().unwrap().leftovers.clone()
    }

    fn free_bytes(&self, _folder: &str) -> Option<u64> {
        self.0.lock().unwrap().free
    }

    fn keep_file(&mut self, temp: &std::path::Path, folder: &str, stem: &str) -> Result<ink_app::SavedFile, String> {
        let (delay, gate, entered) = {
            let b = self.0.lock().unwrap();
            (b.keep_delay, b.keep_gate.clone(), b.keep_gate_entered.clone())
        };
        if let Some(sig) = entered {
            let (lock, cv) = &*sig;
            *lock.lock().unwrap_or_else(|e| e.into_inner()) = true;
            cv.notify_all();
        }
        wait_rec_gate(gate, delay);
        let mut b = self.0.lock().unwrap();
        let t = temp.to_string_lossy().into_owned();
        if b.fail_keep_paths.contains(&t) {
            return Err("simulated keep failure".into());
        }
        if b.temp_files.remove(&t).is_none() && !b.leftovers.iter().any(|l| l.path == t) {
            return Err("no such temp file".into());
        }
        let (actual_folder, fell_back) = if let Some(fb) = b.fallback_dir.clone() {
            (fb, true)
        } else {
            (folder.to_string(), folder.is_empty())
        };
        b.kept.push((t, actual_folder.clone(), stem.into()));
        Ok(ink_app::SavedFile {
            name: format!("{stem}.mp4"),
            path: format!("{}/{stem}.mp4", actual_folder.trim_end_matches(['/', '\\'])),
            fell_back,
            bytes: 0,
        })
    }

    fn keep_file_in(&mut self, temp: &std::path::Path, folder: &str, date_dir: Option<&str>, stem: &str) -> Result<ink_app::SavedFile, String> {
        let mut target = folder.trim().to_string();
        if let Some(d) = date_dir.filter(|s| !s.is_empty()) {
            if target.is_empty() {
                target = d.to_string();
            } else {
                target = format!("{}/{}", target.trim_end_matches(['/', '\\']), d);
            }
        }
        self.keep_file(temp, &target, stem)
    }

    fn delete_file(&mut self, temp: &std::path::Path) -> Result<(), String> {
        let mut b = self.0.lock().unwrap();
        let t = temp.to_string_lossy().into_owned();
        b.temp_files.remove(&t);
        b.deleted.push(t);
        Ok(())
    }
}

/// 실시간 확대 돋보기 흉내: 띄운 모니터·원본·배율과 갱신 기록. 실패도 꾸밀 수 있다.
#[derive(Debug, Default)]
pub struct MagnifierLog {
    /// 지금 띄운 돋보기(모니터, 원본, 배율)
    pub running: Option<(PhysRect, PhysRect, f64)>,
    pub last_frame: Option<ink_app::MagnifierFrame>,
    pub share_compat: bool,
    pub reconfigures: Vec<bool>,
    pub prewarms: usize,
    pub share_compat_at_prewarm: Option<bool>,
    pub starts: usize,
    pub stops: usize,
    /// 원본·배율 갱신(틱·휠)
    pub updates: Vec<(PhysRect, f64)>,
    /// `Some(오류)`면 start가 실패
    pub fail_start: Option<String>,
    /// 다음 update부터 실패(돋보기가 스스로 멈춘 흉내)
    pub fail_update: bool,
    /// 숨겼지만 화면 합성에는 아직 남아 있음(`stop` 뒤 `wait_hidden` 전) — 이때 찍으면 확대 화면이 찍힌다
    pub on_screen: bool,
    pub waits: usize,
    pub hide_unconfirmed: bool,
    /// 이 횟수만큼 `wait_hidden`이 아직 숨김 응답이 없다고 답한 뒤 성공한다(늦게 끝난 명령 흉내)
    pub hide_late_waits: usize,
    pub paused_view: Option<(PhysRect, PhysRect, f64)>,
    pub pauses: usize,
    pub hide_paused_calls: usize,
    pub resumes: usize,
    pub finish_resumes: usize,
    pub draw_visible_marks: usize,
    pub original_frame: Option<Frame>,
    pub pause_outcome: Option<ink_app::PauseOutcome>,
    /// `Some(오류)`면 `pause`가 실패한다(돋보기는 그대로 화면에 남음 — 고정 명령 시간 초과 흉내)
    pub fail_pause: Option<String>,
    pub fail_resume_remaining: usize,
    pub fail_finish_resume_remaining: usize,
    pub transition_cancels: usize,
    pub display_profile_refreshes: usize,
    pub click_draw_supported: Option<bool>,
    pub resume_overlay_hints: Vec<Option<isize>>,
    /// 현재 저수준 마우스/탭 훅이 살아 있는지
    pub hook_active: bool,
    /// 현재 입력 관문 상태(실제 Windows/macOS 훅과 동일한 전이 규칙)
    pub input_gate: ink_app::ZoomInputGate,
    /// 입력 관문 전이 이력
    pub gate_history: Vec<ink_app::ZoomInputGate>,
}

impl MagnifierLog {
    fn set_gate(&mut self, gate: ink_app::ZoomInputGate) {
        self.input_gate = gate;
        self.gate_history.push(gate);
    }
}

#[derive(Clone, Default)]
pub struct FakeMagnifier(pub Arc<Mutex<MagnifierLog>>);

impl ink_app::Magnifier for FakeMagnifier {
    fn start(&mut self, monitor: PhysRect, source: PhysRect, scale: f64) -> Result<(), String> {
        let mut m = self.0.lock().unwrap();
        if let Some(e) = m.fail_start.clone() {
            return Err(e);
        }
        if m.running.is_some() || m.paused_view.is_some() {
            return Err("already running".into());
        }
        m.starts += 1;
        m.running = Some((monitor, source, scale));
        m.on_screen = true;
        m.hook_active = m.click_draw_supported.unwrap_or(true);
        if m.hook_active {
            m.set_gate(ink_app::ZoomInputGate::Active);
        } else {
            m.set_gate(ink_app::ZoomInputGate::PassThrough);
        }
        Ok(())
    }

    fn start_frame(&mut self, monitor: PhysRect, frame: ink_app::MagnifierFrame) -> Result<(), String> {
        self.start(monitor, frame.source, frame.viewport.scale)?;
        self.0.lock().unwrap().last_frame = Some(frame);
        Ok(())
    }

    fn update(&mut self, source: PhysRect, scale: f64) -> Result<(), String> {
        let mut m = self.0.lock().unwrap();
        if m.fail_update || m.running.is_none() {
            m.running = None;
            m.hook_active = false;
            m.set_gate(ink_app::ZoomInputGate::PassThrough);
            return Err("magnifier stopped".into());
        }
        m.updates.push((source, scale));
        if let Some(r) = m.running.as_mut() {
            r.1 = source;
            r.2 = scale;
        }
        Ok(())
    }

    fn update_frame(&mut self, frame: ink_app::MagnifierFrame) -> Result<(), String> {
        self.update(frame.source, frame.viewport.scale)?;
        self.0.lock().unwrap().last_frame = Some(frame);
        Ok(())
    }

    fn set_share_compat(&mut self, compat: bool) {
        self.0.lock().unwrap().share_compat = compat;
    }

    fn prewarm(&mut self) {
        let mut m = self.0.lock().unwrap();
        m.prewarms += 1;
        m.share_compat_at_prewarm = Some(m.share_compat);
    }

    fn reconfigure_share_compat(&mut self, monitor: PhysRect, frame: ink_app::MagnifierFrame, compat: bool) -> Result<(), String> {
        let mut m = self.0.lock().unwrap();
        m.share_compat = compat;
        m.reconfigures.push(compat);
        m.running = Some((monitor, frame.source, frame.viewport.scale));
        m.last_frame = Some(frame);
        m.hook_active = m.click_draw_supported.unwrap_or(true);
        if m.hook_active {
            m.set_gate(ink_app::ZoomInputGate::Active);
        }
        Ok(())
    }

    fn stop(&mut self) {
        let mut m = self.0.lock().unwrap();
        let was_active = m.running.take().is_some() || m.paused_view.take().is_some() || m.hook_active;
        if was_active {
            m.stops += 1;
        }
        m.hook_active = false;
        m.set_gate(ink_app::ZoomInputGate::PassThrough);
        m.last_frame = None;
    }

    fn wait_hidden(&mut self) -> Result<(), String> {
        let mut m = self.0.lock().unwrap();
        m.waits += 1;
        if m.hide_unconfirmed {
            return Err("hide acknowledgement pending".into());
        }
        if m.hide_late_waits > 0 {
            m.hide_late_waits -= 1;
            return Err("hide acknowledgement pending".into());
        }
        if m.running.is_none() {
            m.on_screen = false;
        }
        Ok(())
    }

    fn original_frame(&self) -> Option<Frame> {
        self.0.lock().unwrap().original_frame.clone()
    }

    fn pause(&mut self) -> Result<ink_app::PauseOutcome, String> {
        let mut m = self.0.lock().unwrap();
        if let Some(e) = m.fail_pause.clone() {
            return Err(e);
        }
        let Some(r) = m.running.take() else {
            return Err("magnifier not active".into());
        };
        m.pauses += 1;
        let outcome = m.pause_outcome.unwrap_or(if m.original_frame.is_some() {
            ink_app::PauseOutcome::FrozenBackdrop
        } else {
            ink_app::PauseOutcome::HiddenWarm
        });
        if outcome == ink_app::PauseOutcome::StoppedFallback {
            m.paused_view = None;
            m.on_screen = false;
            m.hook_active = false;
            m.set_gate(ink_app::ZoomInputGate::PassThrough);
        } else {
            m.paused_view = Some(r);
            m.on_screen = outcome == ink_app::PauseOutcome::FrozenBackdrop;
            if m.hook_active {
                m.set_gate(ink_app::ZoomInputGate::Transitioning);
            }
        }
        Ok(outcome)
    }

    fn hide_paused(&mut self) {
        let mut m = self.0.lock().unwrap();
        m.hide_paused_calls += 1;
        m.on_screen = false;
    }

    fn resume_frame(&mut self, frame: ink_app::MagnifierFrame, overlay_hint: Option<isize>) -> Result<(), String> {
        let mut m = self.0.lock().unwrap();
        m.resume_overlay_hints.push(overlay_hint);
        if m.fail_resume_remaining > 0 {
            m.fail_resume_remaining -= 1;
            return Err("injected resume failure".into());
        }
        let prev = m.paused_view.take().ok_or_else(|| "magnifier not paused".to_string())?;
        m.resumes += 1;
        m.running = Some((prev.0, frame.source, frame.viewport.scale));
        m.last_frame = Some(frame);
        m.on_screen = true;
        if m.hook_active {
            m.set_gate(ink_app::ZoomInputGate::Active);
        }
        Ok(())
    }

    fn finish_resume(&mut self, _frame: ink_app::MagnifierFrame) -> Result<(), String> {
        let mut m = self.0.lock().unwrap();
        if m.fail_finish_resume_remaining > 0 {
            m.fail_finish_resume_remaining -= 1;
            return Err("injected finish_resume failure".into());
        }
        m.finish_resumes += 1;
        if m.hook_active {
            m.set_gate(ink_app::ZoomInputGate::Active);
        }
        Ok(())
    }

    fn mark_draw_visible(&mut self) {
        let mut m = self.0.lock().unwrap();
        m.draw_visible_marks += 1;
        if m.hook_active {
            m.set_gate(ink_app::ZoomInputGate::PassThrough);
        }
    }

    fn cancel_transition(&mut self) {
        let mut m = self.0.lock().unwrap();
        m.transition_cancels += 1;
        if m.hook_active {
            m.set_gate(ink_app::ZoomInputGate::Active);
        }
    }

    fn refresh_display_profile(&mut self) {
        self.0.lock().unwrap().display_profile_refreshes += 1;
    }

    fn supports_click_draw(&self) -> bool {
        self.0.lock().unwrap().click_draw_supported.unwrap_or(true)
    }
}

impl FakeWorld {
    /// `InkService::set_magnifier`에 넘길 돋보기(같은 기록·같은 호출 순서를 본다).
    pub fn magnifier_port(&self) -> Box<dyn ink_app::Magnifier> {
        Box::new(TracedMagnifier(self.magnifier.clone(), self.timeline.clone()))
    }

    pub fn last_zoom(&self) -> Option<Option<ink_app::LiveZoomState>> {
        self.notifier.0.lock().unwrap().zooms.last().cloned()
    }
}
