//! 창 표면 정책(Class A 네이티브 프레임·그림자 vs Class B 투명 캔버스) 중앙 관리.

use tauri::window::Color;
use tauri::{AppHandle, Manager, Runtime, WebviewWindow};

const TRANSPARENT_BG: Color = Color(0, 0, 0, 0);

#[cfg(windows)]
const SETTINGS_BG_LIGHT: Color = Color(244, 244, 241, 255); // #F4F4F1
#[cfg(windows)]
const SETTINGS_BG_DARK: Color = Color(28, 29, 33, 255); // #1C1D21
#[cfg(windows)]
const POPOVER_BG_LIGHT: Color = Color(247, 246, 243, 255); // #F7F6F3
#[cfg(windows)]
const POPOVER_BG_DARK: Color = Color(22, 23, 27, 255); // #16171B
#[cfg(windows)]
const UPDATE_BG_LIGHT: Color = Color(255, 255, 255, 255); // #FFFFFF
#[cfg(windows)]
const UPDATE_BG_DARK: Color = Color(33, 36, 44, 255); // #21242C
#[cfg(windows)]
const WIZARD_BG_LIGHT: Color = Color(243, 242, 237, 255); // #F3F2ED
#[cfg(windows)]
const WIZARD_BG_DARK: Color = Color(20, 21, 25, 255); // #141519

/// 사용자 테마 문자열(`"system"` | `"light"` | `"dark"`)을 실제 다크 여부로 해석한다.
pub fn resolve_dark(theme_pref: &str) -> bool {
    #[cfg(windows)]
    {
        ink_platform_windows::chrome::resolve_dark(theme_pref)
    }
    #[cfg(target_os = "macos")]
    {
        match theme_pref {
            "dark" => true,
            "light" => false,
            _ => ink_platform_macos::events::system_is_dark(),
        }
    }
    #[cfg(all(not(windows), not(target_os = "macos")))]
    {
        theme_pref == "dark"
    }
}

/// 현재 서비스 상태의 테마를 읽어 다크 여부를 구한다. **`Ink` 잠금 밖에서만 부른다.**
pub fn is_dark_for_app<R: Runtime>(app: &AppHandle<R>) -> bool {
    let pref = app.try_state::<crate::Ink>().map(|ink| ink.lock().settings().str("general.theme").to_string());
    resolve_dark(pref.as_deref().unwrap_or("system"))
}

#[cfg(windows)]
fn class_a_bg(is_popover: bool, dark: bool) -> Color {
    match (is_popover, dark) {
        (true, true) => POPOVER_BG_DARK,
        (true, false) => POPOVER_BG_LIGHT,
        (false, true) => SETTINGS_BG_DARK,
        (false, false) => SETTINGS_BG_LIGHT,
    }
}

/// Class A 창(`ink-settings`, `ink-popover`)에 OS 네이티브 라운드·테두리·그림자·불투명 배경을 적용한다.
/// macOS에서는 반드시 메인 스레드에서 부른다.
pub fn apply_class_a<R: Runtime>(w: &WebviewWindow<R>, is_popover: bool, dark: bool) {
    #[cfg(windows)]
    {
        if let Ok(h) = w.hwnd() {
            if is_popover {
                ink_platform_windows::chrome::apply_popover_chrome(h.0 as isize, dark);
            } else {
                ink_platform_windows::chrome::apply_native_chrome(h.0 as isize, dark, false);
            }
        }
        let _ = w.set_background_color(Some(class_a_bg(is_popover, dark)));
    }
    #[cfg(target_os = "macos")]
    {
        let radius = if is_popover {
            16.0
        } else if dark {
            18.0
        } else {
            12.0
        };
        if let Ok(ns) = w.ns_window() {
            ink_platform_macos::window::configure_native_chrome(ns, radius);
        }
        if is_popover {
            let _ = w.set_background_color(Some(TRANSPARENT_BG));
        }
    }
    #[cfg(all(not(windows), not(target_os = "macos")))]
    {
        let _ = (w, is_popover, dark);
    }
}

#[cfg(windows)]
pub(crate) fn wizard_bg(dark: bool) -> Color {
    if dark {
        WIZARD_BG_DARK
    } else {
        WIZARD_BG_LIGHT
    }
}

/// 시작 마법사 창(`ink-wizard`)에 테마별 OS 라운드·그림자·배경을 적용한다.
pub fn apply_wizard_chrome<R: Runtime>(w: &WebviewWindow<R>, dark: bool) {
    #[cfg(windows)]
    {
        if let Ok(h) = w.hwnd() {
            ink_platform_windows::chrome::apply_native_chrome(h.0 as isize, dark, false);
        }
        let _ = w.set_background_color(Some(wizard_bg(dark)));
    }
    #[cfg(target_os = "macos")]
    {
        let radius = if dark { 18.0 } else { 12.0 };
        if let Ok(ns) = w.ns_window() {
            ink_platform_macos::window::configure_native_chrome(ns, radius);
        }
    }
    #[cfg(all(not(windows), not(target_os = "macos")))]
    {
        let _ = (w, dark);
    }
}

#[cfg(windows)]
fn update_bg(dark: bool) -> Color {
    if dark {
        UPDATE_BG_DARK
    } else {
        UPDATE_BG_LIGHT
    }
}

/// 이동형 업데이트 창(`ink-update`)에 테마별 OS 라운드·1px 림·그림자·불투명 배경을 적용한다.
pub fn apply_update_chrome<R: Runtime>(w: &WebviewWindow<R>, dark: bool) {
    #[cfg(windows)]
    {
        if let Ok(h) = w.hwnd() {
            ink_platform_windows::chrome::apply_update_chrome(h.0 as isize, dark);
        }
        let _ = w.set_background_color(Some(update_bg(dark)));
    }
    #[cfg(target_os = "macos")]
    {
        let rim = if dark {
            [1.0, 1.0, 1.0, 0.14]
        } else {
            [0.06, 0.07, 0.10, 0.11]
        };
        if let Ok(ns) = w.ns_window() {
            ink_platform_macos::window::configure_native_chrome_with_border(ns, 20.0, Some(rim));
        }
        let _ = w.set_background_color(Some(TRANSPARENT_BG));
    }
    #[cfg(all(not(windows), not(target_os = "macos")))]
    {
        let _ = (w, dark);
    }
}

/// 타이머 위젯 창(`ink-timer-*`)에 유령 테두리 없는 보더리스 투명 크롬을 적용한다.
/// Windows는 Class B 투명 캔버스(DWM 라운드·기본 테두리 차단 + 투명 배경), macOS는 Clear + 20px(일반/위젯) 또는 0px(최대화/전체화면) 클립을 쓴다.
pub fn apply_timer_chrome_for_mode<R: Runtime>(w: &WebviewWindow<R>, dark: bool, expanded: bool) {
    let _ = dark;
    #[cfg(windows)]
    {
        if let Ok(h) = w.hwnd() {
            ink_platform_windows::chrome::apply_transparent_canvas(h.0 as isize, false);
        }
        let _ = w.set_background_color(Some(TRANSPARENT_BG));
        let _ = expanded;
    }
    #[cfg(target_os = "macos")]
    {
        if let Ok(ns) = w.ns_window() {
            if expanded {
                ink_platform_macos::window::configure_timer_chrome(ns, 0.0, false);
            } else {
                ink_platform_macos::window::configure_timer_chrome(ns, 20.0, true);
            }
        }
        let _ = w.set_background_color(Some(TRANSPARENT_BG));
    }
    #[cfg(all(not(windows), not(target_os = "macos")))]
    {
        let _ = (w, expanded);
    }
}

/// 타이머 창(`ink-timer-*`) 기본 위젯 크롬 적용(`expanded = false`).
pub fn apply_timer_chrome<R: Runtime>(w: &WebviewWindow<R>, dark: bool) {
    apply_timer_chrome_for_mode(w, dark, false);
}

/// 테마를 따라 다시 칠할 Class A 창과 팝오버형 여부. 지연 생성 창(`ink-clipboard`)은 만들어져 있을 때만 맞춘다.
/// 팝오버형 여부는 창을 만들 때 `apply_class_a`에 준 값과 같아야 한다.
fn class_a_theme_targets() -> [(&'static str, bool); 4] {
    [
        (crate::SETTINGS, false),
        (crate::WIZARD, false),
        (crate::POPOVER, true),
        (crate::clipboard_vault::CLIPBOARD, true),
    ]
}

/// 테마가 바뀌었을 때 열린/숨은 Class A 창(`ink-settings`, `ink-popover`, `ink-clipboard`)과 `ink-update`의 네이티브 프레임·배경을 맞춘다.
pub fn sync_class_a_theme<R: Runtime>(app: &AppHandle<R>, dark: bool) {
    for (label, is_popover) in class_a_theme_targets() {
        let Some(w) = app.get_webview_window(label) else { continue };
        #[cfg(windows)]
        {
            if let Ok(h) = w.hwnd() {
                if is_popover {
                    ink_platform_windows::chrome::sync_popover_chrome_theme(h.0 as isize, dark);
                } else {
                    ink_platform_windows::chrome::sync_native_chrome_theme(h.0 as isize, dark);
                }
            }
            let bg = if label == crate::WIZARD {
                wizard_bg(dark)
            } else {
                class_a_bg(is_popover, dark)
            };
            let _ = w.set_background_color(Some(bg));
        }
        #[cfg(target_os = "macos")]
        {
            if label == crate::WIZARD {
                apply_wizard_chrome(&w, dark);
            } else {
                apply_class_a(&w, is_popover, dark);
            }
        }
        #[cfg(all(not(windows), not(target_os = "macos")))]
        {
            let _ = (w, is_popover, dark);
        }
    }
    if let Some(w) = app.get_webview_window(crate::UPDATE) {
        apply_update_chrome(&w, dark);
    }
}

/// macOS Class A 창의 크기·배율 변경 뒤 그림자 윤곽을 갱신한다.
#[cfg(target_os = "macos")]
pub fn invalidate_macos_shadow<R: Runtime>(w: &WebviewWindow<R>) {
    if let Ok(ns) = w.ns_window() {
        ink_platform_macos::window::invalidate_shadow(ns);
    }
}

/// Class B 투명 캔버스 창(`ink-island`, `ink-pin-*`, `ink-overlay-*`, `ink-zoom-hud`, `ink-rec-frame`)에
/// 네이티브 모서리/테두리 차단(Windows) 및 투명 WebView 배경을 적용한다.
pub fn apply_class_b<R: Runtime>(w: &WebviewWindow<R>, disable_transitions: bool) {
    #[cfg(windows)]
    {
        if let Ok(h) = w.hwnd() {
            ink_platform_windows::chrome::apply_transparent_canvas(h.0 as isize, disable_transitions);
        }
    }
    #[cfg(not(windows))]
    {
        let _ = disable_transitions;
    }
    let _ = w.set_background_color(Some(TRANSPARENT_BG));
}

/// 시스템 복구 사건(`Resume`, `Unlock`, `DisplayChange`, `ThemeChange`) 뒤 모든 Class B 투명 캔버스 창과
/// 타이머 위젯 창(`ink-timer-*`)의 투명·테두리 차단을 일괄 재적용한다(`R-SYS-6`).
#[cfg(any(windows, target_os = "macos"))]
pub fn restore_all_transparent_windows<R: Runtime>(app: &AppHandle<R>) {
    let timer_store = app.try_state::<crate::timer::TimerStore>();
    for (label, w) in app.webview_windows() {
        if label.starts_with(crate::timer::PREFIX) {
            let expanded = timer_store
                .as_ref()
                .is_some_and(|s| s.is_expanded(&label));
            apply_timer_chrome_for_mode(&w, false, expanded);
            continue;
        }
        let is_class_b = label == crate::ISLAND
            || label == crate::CAPTURE_TOAST
            || label == crate::pin_toolbar::PIN_TOOLBAR
            || label == crate::zoom_hud::LABEL
            || crate::rec_frame::is_rec_frame_label(&label)
            || crate::overlay::is_overlay_label(&label)
            || label.starts_with(crate::pins::PREFIX);
        if is_class_b {
            apply_class_b(&w, true);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 테마_동기화는_지연_생성한_보관함_창도_팝오버형으로_다시_칠한다() {
        let targets = class_a_theme_targets();
        assert!(
            targets.contains(&(crate::clipboard_vault::CLIPBOARD, true)),
            "보관함 창은 만들 때 팝오버형 Class A로 칠하므로 테마가 바뀌어도 같은 방식으로 맞춘다"
        );
        assert!(targets.contains(&(crate::POPOVER, true)));
        assert!(targets.contains(&(crate::SETTINGS, false)));
        assert!(targets.contains(&(crate::WIZARD, false)));
        let mut labels: Vec<_> = targets.iter().map(|(l, _)| *l).collect();
        labels.sort_unstable();
        labels.dedup();
        assert_eq!(labels.len(), targets.len(), "같은 창을 두 번 칠하지 않는다");

        // 아직 만들지 않은 창은 건너뛴다
        let app = tauri::test::mock_app();
        sync_class_a_theme(app.handle(), true);
    }
}
