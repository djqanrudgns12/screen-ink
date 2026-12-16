const COMMANDS: &[&str] = &[
    "get_state",
    "window_content_ready",
    "take_pending_settings_tab",
    "get_storage_stats",
    "get_update_state",
    "get_update_check_result",
    "update_setting",
    "preview_shortcut",
    "set_shortcut",
    "reset_shortcut_group",
    "undo",
    "set_hotkeys_enabled",
    "shortcut_capture",
    "save_pdf",
    "system_fonts",
    "audio_inputs",
    "text_focus",
    "run",
    "preview_import",
    "apply_import",
    "reset_all",
    "overlay_ready",
    "capture_channel",
    "capture_input",
    "pin_info",
    "pin_action",
    "pin_zoom",
    "pin_fit",
    "pin_reflow",
    "pin_resize_start",
    "pin_resize_step",
    "pin_resize_end",
    "pin_reset_size",
    "pin_copy_text",
    "pin_full_text",
    "pin_update_text",
    "pin_toolbar_open",
    "pin_toolbar_sync",
    "pin_toolbar_close",
    "pin_toolbar_command",
    "pin_toolbar_layout",
    "pin_toolbar_set_focusable",
    "pin_toolbar_drag_start",
    "pin_toolbar_drag_step",
    "pin_toolbar_drag_end",
    "draw_ready",
    "draw_finish",
    "draw_restore",
    "draw_export",
    "draw_export_reserve",
    "draw_capture_ready",
    "draw_island",
    "draw_pen_metrics",
    "zoom_input",
    "capture_annotations",
    "capture_commit_annotated",
    "export_diagnostics",
    "ui_log",
    "timer_ready",
    "timer_set_capture_exclude",
    "timer_other_rects",
    "timer_claim_audio",
    "timer_set_active",
    "timer_force_close_all",
    "timer_set_window_mode",
    "timer_set_always_on_top",
    "timer_drag_start",
    "timer_drag_end",
    "timer_resize_start",
    "timer_resize_end",
    "save_last_with",
    "set_capture_toast_focusable",
    "report_self_layout",
    "analytics_track",
    "get_telemetry_preview",
    "admin_stats_status",
    "admin_stats_query",
    "admin_stats_save_report",
    "admin_stats_open_link",
    "vault_list",
    "vault_copy",
    "vault_toggle_pin",
    "vault_delete",
    "vault_clear",
    "vault_pause",
    "vault_action",
    "vault_open_settings",
    "vault_close",
    "vault_set_blur_guard",
    "elements_status",
    "elements_search",
    "elements_meta",
    "elements_blob_put",
    "elements_notices",
    "elements_touch_idle",
];

fn validate_telemetry_build_config() {
    for key in [
        "TELEMETRY_ENDPOINT",
        "TELEMETRY_REQUIRE_CONFIG",
        "SHOOKSHOK_STORE_TELEMETRY_DEFAULT",
        "SHOOKSHOK_TELEMETRY_ENV",
    ] {
        println!("cargo:rerun-if-env-changed={key}");
    }
    let telemetry_enabled = std::env::var_os("CARGO_FEATURE_TELEMETRY").is_some();
    let require_cfg = std::env::var("TELEMETRY_REQUIRE_CONFIG").ok().as_deref() == Some("1");
    if !(telemetry_enabled && require_cfg) {
        return;
    }
    let endpoint = std::env::var("TELEMETRY_ENDPOINT")
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "https://telemetry.ssamuniverse.com/v1/batch".to_string());
    if !endpoint.starts_with("https://")
        || !endpoint.ends_with("/v1/batch")
        || endpoint.contains("posthog.com")
        || endpoint.contains("phc_")
    {
        panic!("Invalid TELEMETRY_ENDPOINT for release telemetry build: '{endpoint}'");
    }
}

fn main() {
    validate_telemetry_build_config();
    tauri_plugin::Builder::new(COMMANDS).build();
    // 플러그인의 모의 Tauri 런타임 시험 EXE도 TaskDialogIndirect를 가져온다.
    // 앱 설치본과 달리 이 크레이트의 시험 바이너리에는 기본 매니페스트가 없다.
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows")
        && std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc")
    {
        println!("cargo:rustc-link-arg=/MANIFEST:EMBED");
        println!("cargo:rustc-link-arg=/MANIFESTDEPENDENCY:type='win32' name='Microsoft.Windows.Common-Controls' version='6.0.0.0' processorArchitecture='*' publicKeyToken='6595b64144ccf1df' language='*'");
    }
}
