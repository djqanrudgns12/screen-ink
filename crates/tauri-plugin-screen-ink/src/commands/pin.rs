use crate::export::on_main_thread;
use crate::{pin_toolbar, pins, Ink};
use serde_json::Value;
use tauri::{AppHandle, Emitter, Manager, Runtime, State};

/// 텍스트 핀 편집 동기화 응답(프런트 표시 본문·절단 상태).
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PinTextUpdatePayload {
    pub text: String,
    pub truncated_lines: u32,
    pub truncated_chars: bool,
    pub trimmed_bytes: bool,
}

/// 핀 창에 OS 키보드·IME 포커스를 준다(macOS는 Space 점프·NSApp 활성화 없이 TaoPanel key + 2벌식 IME 문맥 확보).
fn focus_pin_window<R: Runtime>(win: &tauri::WebviewWindow<R>) {
    #[cfg(target_os = "macos")]
    if let Ok(ns) = win.ns_window() {
        ink_platform_macos::window::order_front(ns);
        ink_platform_macos::window::make_key(ns);
        let _ = ink_platform_macos::window::ensure_text_input(ns);
    }
    #[cfg(windows)]
    if let Ok(hwnd) = win.hwnd() {
        ink_platform_windows::events::focus_window(hwnd.0 as isize);
    }
    #[cfg(all(not(windows), not(target_os = "macos")))]
    {
        crate::overlay::focus_raw(win);
    }
}

/// 핀 화면이 처음 묻는 것: 그림 크기·주소·배율(R-CAP-29).
#[tauri::command]
pub fn pin_info(store: State<'_, pins::PinStore>, id: u64) -> Option<pins::PinView> {
    pins::view(&store, id)
}

/// 핀 오른쪽 클릭 메뉴 동작을 다음 런루프 턴에서 안전 실행한다(`app.on_menu_event`·Windows 팝업 호스트 공용).
pub(crate) fn dispatch_pin_menu_action<R: Runtime>(app: &AppHandle<R>, id: u64, action: String) {
    if action != "closeAll" && app.state::<pins::PinStore>().get(id).is_none() {
        return;
    }
    crate::overlay::defer(app, move |app| {
        if action != "closeAll" && app.state::<pins::PinStore>().get(id).is_none() {
            return;
        }
        if action == "editText" {
            pin_toolbar::close(app, Some(id));
            let label = pins::label(id);
            if let Some(win) = app.get_webview_window(&label) {
                focus_pin_window(&win);
                let _ = app.emit_to(label.as_str(), pins::EVT_PIN_EDIT, serde_json::json!({ "id": id }));
            }
            return;
        }
        let mut ink = app.state::<Ink>().inner().lock();
        match action.as_str() {
            "copy" => {
                let _ = ink.pin_copy(id);
            }
            "copyRgb" => {
                let _ = ink.pin_copy_rgb(id);
            }
            "save" => ink.pin_save(id),
            "hideAll" => {
                ink.hide_all_pins();
            }
            "close" => ink.pin_close(id),
            "closeAll" => {
                ink.pin_close_all();
            }
            _ => {}
        }
    });
}

/// 핀 화면 동작: close · closeAll · hideAll · copy · copyRgb · save · drag(끌어 옮기기 시작) · dragEnd(화면 pointerup으로
/// 끌기 끝) · menu(오른쪽 클릭 메뉴).
#[tauri::command]
pub async fn pin_action<R: Runtime>(
    window: tauri::WebviewWindow<R>,
    id: u64,
    action: String,
) -> Result<(), String> {
    if window.label() != pins::label(id) {
        return Err("pin window mismatch".into());
    }
    if action == "menu" {
        // 동기 커맨드 안에서 모달 NSMenu 루프를 돌리면 AppManager::plugins 락을 쥔 채
        // MainEventsCleared -> plugins.lock() 재진입으로 자기 데드락이 걸린다.
        // async 커맨드에서 플러그인 락을 놓은 뒤 메인 스레드 태스크로 메뉴를 띄운다.
        let app = window.app_handle().clone();
        let h = app.clone();
        app.run_on_main_thread(move || {
            let Some(win) = h.get_webview_window(&pins::label(id)) else {
                return;
            };
            pin_toolbar::on_pin_menu_opened(&h, id);
            // macOS: NSApp 활성화·Space 점프 없이 키 패널만 앞으로 올려 우클릭 메뉴를 연다.
            // Windows: focus_raw로 전경 전환 후 메뉴를 띄워 바깥 클릭 시 닫히게 한다.
            #[cfg(target_os = "macos")]
            if let Ok(ns) = win.ns_window() {
                ink_platform_macos::window::order_front(ns);
                ink_platform_macos::window::make_key(ns);
            }
            #[cfg(target_os = "macos")]
            {
                let store = h.state::<pins::PinStore>();
                if let Err(e) = pins::popup_menu(&win, &store, id) {
                    log::warn!("pin {id} menu: {e}");
                }
            }
            #[cfg(windows)]
            {
                let store = h.state::<pins::PinStore>();
                match pins::popup_menu_windows(&win, &store, id) {
                    Ok((selected, host_still_foreground)) => {
                        if let Some(action) = selected {
                            crate::dispatch_pin_menu_action(&h, id, action.to_string());
                        }
                        if matches!(selected, Some("copy" | "copyRgb" | "editText")) || (selected.is_none() && host_still_foreground) {
                            if let Ok(hwnd) = win.hwnd() {
                                ink_platform_windows::events::focus_window(hwnd.0 as isize);
                            }
                        }
                    }
                    Err(e) => log::warn!("pin {id} menu: {e}"),
                }
            }
            #[cfg(all(not(windows), not(target_os = "macos")))]
            {
                crate::overlay::focus_raw(&win);
                let store = h.state::<pins::PinStore>();
                if let Err(e) = pins::popup_menu(&win, &store, id) {
                    log::warn!("pin {id} menu: {e}");
                }
            }
        })
        .map_err(|e| {
            log::warn!("pin {id} menu dispatch: {e}");
            e.to_string()
        })?;
        return Ok(());
    }
    if !matches!(action.as_str(), "close" | "closeAll" | "hideAll" | "copy" | "copyRgb" | "save" | "drag" | "dragEnd" | "focus") {
        return Err(format!("unknown pin action: {action}"));
    }
    if matches!(action.as_str(), "copy" | "copyRgb") {
        return copy_pin(window.app_handle(), id, action == "copyRgb", None).await;
    }
    if action == "focus" {
        return crate::on_main_thread(window.app_handle(), move |h| -> Result<(), String> {
            pin_toolbar::close(h, Some(id));
            if let Some(win) = h.get_webview_window(&pins::label(id)) {
                focus_pin_window(&win);
            }
            Ok(())
        })
        .await?;
    }
    crate::on_main_thread(window.app_handle(), move |h| -> Result<(), String> {
        let ink = h.state::<Ink>();
        match action.as_str() {
            "close" => ink.lock().pin_close(id),
            "closeAll" => {
                ink.lock().pin_close_all();
            }
            "hideAll" => {
                ink.lock().hide_all_pins();
            }
            "save" => ink.lock().pin_save(id),
            // 맥·Windows: OS 창 끌기는 비동기 IPC로 늦게 도착하면 실패하므로(맥 `currentEvent` = LeftMouseDragged 거부,
            // Windows 이동 루프 미시작) 전역 커서를 따라 창을 직접 옮긴다(`pin_drag`).
            #[cfg(any(target_os = "macos", windows))]
            "drag" => crate::pin_drag::start(h, id)?,
            #[cfg(not(any(target_os = "macos", windows)))]
            "drag" => {
                let Some(win) = h.get_webview_window(&pins::label(id)) else {
                    return Ok(());
                };
                pin_toolbar::on_pin_move_or_resize_start(h, id);
                win.start_dragging().map_err(|e| {
                    log::warn!("pin {id} drag: {e}");
                    e.to_string()
                })?;
            }
            "dragEnd" => crate::pin_drag::end(h, id, None),
            _ => unreachable!(),
        }
        Ok(())
    })
    .await?
}

/// 핀 휠 한 칸 확대·축소(커서 자리 `fx`·`fy` = 창 안 비율). 새 배율(%).
/// WebView2 `WebMessageReceived` 콜백 안에서 `SetWindowPos` 재진입으로 앱이 굳지 않도록 async로 분리한다.
#[tauri::command]
pub async fn pin_zoom<R: Runtime>(
    app: AppHandle<R>,
    window: tauri::WebviewWindow<R>,
    id: u64,
    dy: i32,
    fx: f64,
    fy: f64,
) -> Option<u32> {
    if window.label() != pins::label(id) {
        return None;
    }
    on_main_thread(&app, move |h| pins::zoom(&window, &h.state::<pins::PinStore>(), id, dy, fx, fy))
        .await
        .ok()
        .flatten()
}

/// 텍스트 핀 WebView DOM 실측 크기를 반영해 1회 배치·표시한다.
#[tauri::command]
pub async fn pin_fit<R: Runtime>(
    app: AppHandle<R>,
    window: tauri::WebviewWindow<R>,
    id: u64,
    width: f64,
    height: f64,
) -> Result<(), String> {
    if window.label() != pins::label(id) {
        return Err("pin window mismatch".into());
    }
    on_main_thread(&app, move |h| h.state::<Ink>().lock().pin_fit(id, width, height)).await
}

/// 테마·이미지 프레임 설정 변경 뒤 텍스트 핀의 새 DOM 실측 크기를 반영해 제자리 크기만 갱신한다.
#[tauri::command]
pub async fn pin_reflow<R: Runtime>(
    app: AppHandle<R>,
    window: tauri::WebviewWindow<R>,
    id: u64,
    layout_rev: u64,
    width: f64,
    height: f64,
) -> Result<(), String> {
    if window.label() != pins::label(id) {
        return Err("pin window mismatch".into());
    }
    on_main_thread(&app, move |h| h.state::<Ink>().lock().pin_reflow(id, layout_rev, width, height)).await
}

/// 8방향 드래그 리사이즈 시작(OS 커서·원본 비율 스냅숏 + 직접 경로 협상).
#[tauri::command]
pub async fn pin_resize_start<R: Runtime>(
    app: AppHandle<R>,
    window: tauri::WebviewWindow<R>,
    id: u64,
    dir: ink_domain::pin::ResizeDir,
    insets: Option<ink_domain::pin::PinChromeInsets>,
    direct: Option<bool>,
) -> Result<pins::PinResizeStartResult, String> {
    if window.label() != pins::label(id) {
        return Err("pin window mismatch".into());
    }
    on_main_thread(&app, move |h| {
        crate::pin_resize::start(
            h,
            &window,
            &h.state::<pins::PinStore>(),
            id,
            dir,
            insets.unwrap_or_default(),
            direct.unwrap_or(true),
        )
    })
    .await
}

/// 8방향 드래그 리사이즈 60fps 단계(실시간 OS 커서 + Shift 자유 비율 반영, 원자 창 위치·크기 갱신).
#[tauri::command]
pub async fn pin_resize_step<R: Runtime>(
    app: AppHandle<R>,
    window: tauri::WebviewWindow<R>,
    id: u64,
    shift_free: bool,
) -> Result<Option<pins::PinResizeStepPayload>, String> {
    if window.label() != pins::label(id) {
        return Err("pin window mismatch".into());
    }
    on_main_thread(&app, move |h| {
        crate::pin_resize::step(&window, &h.state::<pins::PinStore>(), id, shift_free)
    })
    .await
}

/// 8방향 드래그 리사이즈 종료(100% 기준 크기 커밋 + <65% 이미지 120ms Lanczos3 다운샘플 예약 + 툴바 재부착).
#[tauri::command]
pub async fn pin_resize_end<R: Runtime>(
    app: AppHandle<R>,
    window: tauri::WebviewWindow<R>,
    id: u64,
) -> Result<Option<pins::PinResizeEndPayload>, String> {
    if window.label() != pins::label(id) {
        return Err("pin window mismatch".into());
    }
    on_main_thread(&app, move |h| crate::pin_resize::end(h, &h.state::<pins::PinStore>(), id, None)).await
}

/// 핀 크기·배율 100% 원복(더블탭/`0`/`1`).
#[tauri::command]
pub async fn pin_reset_size<R: Runtime>(
    app: AppHandle<R>,
    window: tauri::WebviewWindow<R>,
    id: u64,
) -> Result<Option<pins::PinResizeEndPayload>, String> {
    if window.label() != pins::label(id) {
        return Err("pin window mismatch".into());
    }
    on_main_thread(&app, move |h| pins::reset_size(h, &h.state::<pins::PinStore>(), id)).await
}

/// 텍스트 핀 선택 영역(또는 전체) OS 클립보드 복사.
#[tauri::command]
pub async fn pin_copy_text<R: Runtime>(window: tauri::WebviewWindow<R>, id: u64, text: String) -> Result<(), String> {
    if window.label() != pins::label(id) {
        return Err("pin window mismatch".into());
    }
    copy_pin(window.app_handle(), id, false, Some(text)).await
}

/// 텍스트 핀 전체 원문(최대 64 KiB) 조회 — 표시 상한으로 잘린 텍스트 핀 편집 진입 시 원문 유실 방지.
#[tauri::command]
pub async fn pin_full_text<R: Runtime>(
    app: AppHandle<R>,
    window: tauri::WebviewWindow<R>,
    id: u64,
) -> Result<Option<String>, String> {
    if window.label() != pins::label(id) {
        return Err("pin window mismatch".into());
    }
    on_main_thread(&app, move |h| h.state::<Ink>().lock().pin_full_text(id)).await
}

/// 텍스트 핀 본문 편집 내용을 서비스 원본과 핀 저장소에 동기화한다.
#[tauri::command]
pub async fn pin_update_text<R: Runtime>(
    app: AppHandle<R>,
    window: tauri::WebviewWindow<R>,
    id: u64,
    text: String,
) -> Result<PinTextUpdatePayload, String> {
    if window.label() != pins::label(id) {
        return Err("pin window mismatch".into());
    }
    let updated = on_main_thread(&app, move |h| h.state::<Ink>().lock().pin_update_text(id, &text)).await??;
    Ok(PinTextUpdatePayload {
        text: updated.display,
        truncated_lines: updated.truncated_lines,
        truncated_chars: updated.truncated_chars,
        trimmed_bytes: updated.trimmed_bytes,
    })
}

async fn copy_pin<R: Runtime>(app: &AppHandle<R>, id: u64, rgb: bool, selection: Option<String>) -> Result<(), String> {
    let (tx, mut rx) = tauri::async_runtime::channel(1);
    on_main_thread(app, move |h| {
        let _ = h.state::<Ink>().lock().pin_copy_request(id, rgb, selection, move |result| { let _ = tx.try_send(result); });
    }).await?;
    rx.recv().await.ok_or_else(|| "clipboard worker stopped".to_string())?
}

/// 외부 서식 팝업(`ink-pinbar`) 열기(노트 카드 바깥쪽 하단 1순위 자동 배치).
#[tauri::command]
pub async fn pin_toolbar_open<R: Runtime>(
    app: AppHandle<R>,
    pin_id: u64,
    payload: pin_toolbar::PinToolbarOpenPayload,
) -> Result<u64, String> {
    on_main_thread(&app, move |h| pin_toolbar::open(h, pin_id, payload)).await
}

/// 외부 서식 팝업(`ink-pinbar`) 서식·상태·선택 영역 동기화.
#[tauri::command]
pub async fn pin_toolbar_sync<R: Runtime>(
    app: AppHandle<R>,
    pin_id: u64,
    payload: pin_toolbar::PinToolbarSyncPayload,
) -> Result<(), String> {
    on_main_thread(&app, move |h| pin_toolbar::sync(h, pin_id, payload)).await
}

/// 외부 서식 팝업(`ink-pinbar`) 닫기.
#[tauri::command]
pub async fn pin_toolbar_close<R: Runtime>(app: AppHandle<R>, pin_id: Option<u64>) -> Result<(), String> {
    on_main_thread(&app, move |h| pin_toolbar::close(h, pin_id)).await
}

/// 외부 서식 팝업(`ink-pinbar`) 버튼 명령을 활성 핀 창으로 전달.
#[tauri::command]
pub fn pin_toolbar_command<R: Runtime>(app: AppHandle<R>, session_seq: u64, cmd: Value) -> Result<(), String> {
    pin_toolbar::command(&app, session_seq, cmd)
}

/// 외부 서식 팝업(`ink-pinbar`) 메인 바/서브 팝오버 크기 보고 → 단일 창 동적 확장 및 재배치.
#[tauri::command]
pub async fn pin_toolbar_layout<R: Runtime>(
    app: AppHandle<R>,
    session_seq: u64,
    bar_w: f64,
    bar_h: f64,
    sub_open: bool,
    sub_w: Option<f64>,
    sub_h: Option<f64>,
) -> Result<(), String> {
    on_main_thread(&app, move |h| pin_toolbar::layout(h, session_seq, bar_w, bar_h, sub_open, sub_w, sub_h)).await
}

/// 외부 서식 팝업(`<input>` 글꼴 검색·크기 직접 입력) 2-트랙 포커스 대여 전환.
#[tauri::command]
pub async fn pin_toolbar_set_focusable<R: Runtime>(app: AppHandle<R>, session_seq: u64, focusable: bool) -> Result<(), String> {
    on_main_thread(&app, move |h| pin_toolbar::set_focusable(h, session_seq, focusable)).await
}

/// 외부 서식 팝업 그립(`[⠿]`) 드래그 시작 또는 더블클릭 자동 배치 복원.
#[tauri::command]
pub async fn pin_toolbar_drag_start<R: Runtime>(app: AppHandle<R>, session_seq: u64, reset_to_auto: Option<bool>) -> Result<(), String> {
    on_main_thread(&app, move |h| pin_toolbar::drag_start(h, session_seq, reset_to_auto.unwrap_or(false))).await
}

/// 외부 서식 팝업 그립 드래그 스텝(실시간 OS 커서).
#[tauri::command]
pub async fn pin_toolbar_drag_step<R: Runtime>(app: AppHandle<R>, session_seq: u64) -> Result<(), String> {
    on_main_thread(&app, move |h| pin_toolbar::drag_step(h, session_seq)).await
}

/// 외부 서식 팝업 그립 드래그 종료.
#[tauri::command]
pub async fn pin_toolbar_drag_end<R: Runtime>(app: AppHandle<R>, session_seq: u64) -> Result<(), String> {
    on_main_thread(&app, move |h| pin_toolbar::drag_end(h, session_seq)).await
}
