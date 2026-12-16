use crate::tray_art::{self, TrayMode};
use crate::{
    clipboard_vault, overlay, pin_toolbar, pins, rec_frame, state_lang, timer, tr_for, trf_for, zoom_hud,
    CAPTURE_TOAST, ISLAND, POPOVER, SETTINGS, TRAY_ID, UPDATE, WIZARD,
};
use ink_app::InkState;
use ink_domain::i18n::Lang;
use std::time::{Duration, Instant};
use tauri::image::Image;
use tauri::{AppHandle, Manager, Rect, Runtime};

/// 트레이 아이콘 왼쪽 더블클릭 판정 창(숨겨진 트레이 창이 첫 클릭에 닫히지 않도록 싱글 클릭을 잠깐 보류).
pub(crate) const TRAY_DOUBLE_CLICK_WINDOW: Duration = Duration::from_millis(300);
/// 더블클릭 확정 직후 따라오는 두 번째 Left Up 1회를 무시하는 안전 상한.
pub(crate) const TRAY_DOUBLE_CLICK_UP_SUPPRESS: Duration = Duration::from_millis(500);
/// 같은 더블클릭에서 중복 이벤트가 겹칠 때 설정 창을 한 번만 열기 위한 짧은 디바운스.
pub(crate) const TRAY_DOUBLE_CLICK_DEBOUNCE: Duration = Duration::from_millis(150);

#[derive(Debug, Clone, Copy)]
pub(crate) struct TrayClick {
    pub(crate) rect: Rect,
    pub(crate) click_pt: Option<(f64, f64)>,
}

impl From<Rect> for TrayClick {
    fn from(rect: Rect) -> Self {
        Self {
            rect,
            click_pt: None,
        }
    }
}

#[derive(Clone, Copy)]
struct PendingTrayClick {
    gen: u64,
    click: TrayClick,
}

#[derive(Debug, Clone, Copy)]
pub(crate) enum TrayClickAction {
    None,
    TogglePopover(TrayClick),
    ScheduleSingleClick { gen: u64, delay: Duration },
    OpenSettings,
}

/// 트레이 아이콘 싱글 클릭(팝오버)과 왼쪽 더블클릭(설정 창)을 구분하는 상태 머신.
pub(crate) struct TrayClickState {
    double_click_window: Duration,
    pending_gen: u64,
    pending_click: Option<PendingTrayClick>,
    last_left_up: Option<Instant>,
    suppress_left_up_until: Option<Instant>,
    last_open_settings: Option<Instant>,
}

impl Default for TrayClickState {
    fn default() -> Self {
        Self::new(TRAY_DOUBLE_CLICK_WINDOW)
    }
}

impl TrayClickState {
    fn new(double_click_window: Duration) -> Self {
        Self {
            double_click_window,
            pending_gen: 0,
            pending_click: None,
            last_left_up: None,
            suppress_left_up_until: None,
            last_open_settings: None,
        }
    }

    fn cancel_pending(&mut self) {
        self.pending_gen = self.pending_gen.wrapping_add(1);
        self.pending_click = None;
    }

    fn trigger_open_settings(&mut self, now: Instant) -> TrayClickAction {
        self.cancel_pending();
        self.last_left_up = None;
        self.suppress_left_up_until = Some(now + TRAY_DOUBLE_CLICK_UP_SUPPRESS);
        if self.last_open_settings.is_some_and(|t| now.saturating_duration_since(t) < TRAY_DOUBLE_CLICK_DEBOUNCE) {
            return TrayClickAction::None;
        }
        self.last_open_settings = Some(now);
        TrayClickAction::OpenSettings
    }

    pub(crate) fn on_left_down(&mut self, now: Instant) -> TrayClickAction {
        if self.last_left_up.is_some_and(|t| now.saturating_duration_since(t) <= self.double_click_window) {
            return self.trigger_open_settings(now);
        }
        TrayClickAction::None
    }

    pub(crate) fn on_left_up(
        &mut self,
        now: Instant,
        click: impl Into<TrayClick>,
        popover_active_or_just_closed: bool,
    ) -> TrayClickAction {
        let click = click.into();
        if let Some(until) = self.suppress_left_up_until.take() {
            if now <= until {
                return TrayClickAction::None;
            }
        }
        self.last_left_up = Some(now);
        if popover_active_or_just_closed {
            self.cancel_pending();
            return TrayClickAction::TogglePopover(click);
        }
        self.pending_gen = self.pending_gen.wrapping_add(1);
        let gen = self.pending_gen;
        self.pending_click = Some(PendingTrayClick { gen, click });
        TrayClickAction::ScheduleSingleClick { gen, delay: self.double_click_window }
    }

    pub(crate) fn on_left_double_click(&mut self, now: Instant) -> TrayClickAction {
        self.trigger_open_settings(now)
    }

    pub(crate) fn on_other_button_up(&mut self, click: impl Into<TrayClick>) -> TrayClickAction {
        self.cancel_pending();
        self.last_left_up = None;
        self.suppress_left_up_until = None;
        TrayClickAction::TogglePopover(click.into())
    }

    pub(crate) fn on_timer(&mut self, gen: u64) -> Option<TrayClick> {
        let pending = self.pending_click?;
        if pending.gen != gen {
            return None;
        }
        self.pending_click = None;
        Some(pending.click)
    }
}

#[test]
fn tray_popover_timer_preserves_mouse_up_point() {
    let mut state = TrayClickState::default();
    let click = TrayClick {
        rect: Rect::default(),
        click_pt: Some((3610.0, 60.0)),
    };
    let TrayClickAction::ScheduleSingleClick { gen, .. } =
        state.on_left_up(Instant::now(), click, false)
    else {
        panic!("single click was not scheduled");
    };
    assert_eq!(state.on_timer(gen).unwrap().click_pt, click.click_pt);
}

/// 트레이가 포커스를 받기 직전의 창. 명령 실행 때 프로세스와 속성을 다시 확인한다.
#[cfg(windows)]
#[derive(Default)]
pub(crate) struct TrayPinTarget {
    pub(crate) before_click: Option<(u64, u32)>,
    pub(crate) pending: Option<(u64, u32)>,
    pub(crate) opened: Option<(u64, u32)>,
}

pub(crate) fn light_taskbar() -> bool {
    #[cfg(windows)]
    {
        ink_platform_windows::taskbar_is_light()
    }
    #[cfg(target_os = "macos")]
    {
        ink_platform_macos::events::menu_bar_is_light()
    }
    #[cfg(all(not(windows), not(target_os = "macos")))]
    {
        false
    }
}

// ───────────────────────── 트레이 · 창 ─────────────────────────

pub(crate) fn tray_image(mode: TrayMode, light: bool) -> Image<'static> {
    let (rgba, w, h) = tray_art::render(mode, light);
    Image::new_owned(rgba, w, h)
}

pub(crate) fn tooltip_for(lang: Lang, hotkeys_enabled: bool, conflicts: usize, pinned_count: u32) -> String {
    let mut t = tr_for(lang, "common.appTitle");
    if !hotkeys_enabled {
        t.push_str(" · ");
        t.push_str(&tr_for(lang, "plugin.tray.paused"));
    } else if conflicts == 1 {
        t.push_str(" · ");
        t.push_str(&tr_for(lang, "plugin.tray.conflicts.one"));
    } else if conflicts > 1 {
        t.push_str(" · ");
        t.push_str(&trf_for(lang, "plugin.tray.conflicts.other", &[("n", &conflicts)]));
    }
    if pinned_count == 1 {
        t.push_str(" · ");
        t.push_str(&tr_for(lang, "plugin.tray.topmost.one"));
    } else if pinned_count > 1 {
        t.push_str(" · ");
        t.push_str(&trf_for(lang, "plugin.tray.topmost.other", &[("n", &pinned_count)]));
    }
    t
}

/// 새 버전 후보가 있으면 툴팁 첫 줄에 "새 버전 X"를 둔다(팝업 억제·보류·미루기와 무관).
pub(crate) fn with_update_line(lang: Lang, base: String, update_version: Option<&str>) -> String {
    match update_version.map(str::trim) {
        Some("") => format!("{}\n{base}", tr_for(lang, "tray.update.lineUnknown")),
        Some(v) => format!("{}\n{base}", trf_for(lang, "tray.update.line", &[("version", &v)])),
        None => base,
    }
}

pub(crate) fn tooltip_base(state: &InkState) -> String {
    tooltip_for(state_lang(state), state.hotkeys_enabled, state.conflicts.count, state.pinned_count)
}

pub(crate) fn tooltip(state: &InkState) -> String {
    with_update_line(state_lang(state), tooltip_base(state), crate::update::tray_update_version().as_deref())
}

pub(crate) fn set_tray_icon<R: Runtime>(app: &AppHandle<R>, mode: TrayMode, light: bool) {
    if let Some(tray) = app.tray_by_id(TRAY_ID) {
        let _ = tray.set_icon(Some(tray_image(mode, light)));
    }
}

/// 창 이름별 제목 번역 키. 지연 생성 창(보관함 등)과 모니터·번호별 창(오버레이·핀·타이머·보조 녹화 테두리)도 포함한다.
fn window_title_key(label: &str) -> Option<&'static str> {
    let key = match label {
        POPOVER => "plugin.window.popover",
        ISLAND => "plugin.window.island",
        CAPTURE_TOAST => "plugin.window.captureToast",
        pin_toolbar::PIN_TOOLBAR => "plugin.window.pinToolbar",
        SETTINGS => "plugin.window.settings",
        WIZARD => "plugin.window.wizard",
        UPDATE => "plugin.window.update",
        clipboard_vault::CLIPBOARD => "plugin.window.clipboard",
        zoom_hud::LABEL => "plugin.window.zoomHud",
        l if rec_frame::is_rec_frame_label(l) => "plugin.window.recFrame",
        l if overlay::is_overlay_label(l) => "plugin.window.overlay",
        l if l.starts_with(pins::PREFIX) => "plugin.window.pin",
        l if l.starts_with(timer::PREFIX) => "plugin.window.timer",
        _ => return None,
    };
    Some(key)
}

/// 언어가 바뀌면 지금 있는 창의 제목을 다시 쓴다(아직 만들지 않은 창은 만들 때 새 언어로 받는다).
pub(crate) fn refresh_window_titles<R: Runtime>(app: &AppHandle<R>, lang: Lang) {
    for (label, w) in app.webview_windows() {
        if let Some(key) = window_title_key(&label) {
            let _ = w.set_title(&tr_for(lang, key));
        }
    }
}

#[cfg(test)]
mod tooltip_tests {
    use super::*;

    #[test]
    fn 언어를_바꾸면_지연_생성한_보관함과_보조_녹화_테두리_제목도_다시_쓴다() {
        assert_eq!(window_title_key(clipboard_vault::CLIPBOARD), Some("plugin.window.clipboard"));
        assert_eq!(window_title_key(rec_frame::REC_FRAME), Some("plugin.window.recFrame"));
        assert_eq!(window_title_key("ink-rec-frame-2"), Some("plugin.window.recFrame"), "모니터별 보조 녹화 테두리");
        assert_eq!(window_title_key(pin_toolbar::PIN_TOOLBAR), Some("plugin.window.pinToolbar"), "핀 접두사와 헷갈리지 않는다");
        assert_eq!(window_title_key("ink-pin-3"), Some("plugin.window.pin"));
        assert_eq!(window_title_key("ink-overlay-1"), Some("plugin.window.overlay"));
        assert_eq!(window_title_key("ink-timer-2"), Some("plugin.window.timer"));
        assert_eq!(window_title_key("main"), None);
        for label in [POPOVER, ISLAND, CAPTURE_TOAST, SETTINGS, WIZARD, UPDATE, zoom_hud::LABEL, clipboard_vault::CLIPBOARD, rec_frame::REC_FRAME] {
            let key = window_title_key(label).unwrap_or_else(|| panic!("{label} 제목 키 없음"));
            for lang in [Lang::Ko, Lang::En] {
                assert_ne!(tr_for(lang, key), key, "{key} 번역이 있어야 한다");
            }
        }
    }

    #[test]
    fn 새_버전이_있으면_툴팁_첫_줄에_보인다() {
        assert_eq!(with_update_line(Lang::Ko, "슉쇽".into(), Some("2.0.6")), "새 버전 2.0.6\n슉쇽");
        assert_eq!(with_update_line(Lang::En, "Shookshok".into(), Some("2.0.6")), "New version 2.0.6\nShookshok");
        assert_eq!(with_update_line(Lang::Ko, "슉쇽 · 단축키 꺼짐".into(), None), "슉쇽 · 단축키 꺼짐");
        assert_eq!(with_update_line(Lang::Ko, "슉쇽".into(), Some("  ")), "새 버전 있음\n슉쇽");
        assert_eq!(with_update_line(Lang::En, "Shookshok".into(), Some("")), "Update available\nShookshok");
    }
}
