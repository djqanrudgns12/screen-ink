use super::store::QueuedEvent;
use serde::Serialize;
use serde_json::{Map, Value};

pub const DEFAULT_TELEMETRY_ENDPOINT: &str = "https://telemetry.ssamuniverse.com/v1/batch";
pub const TELEMETRY_MARKER_EVENT: &str = "tool_active_minute";
pub const TELEMETRY_SCHEMA_VERSION: u8 = 2;
pub const MAX_PREVIEW_ITEMS: usize = 20;

#[cfg(test)]
pub const ALL_TOOL_IDS: &[&str] = &[
    "capture_region",
    "capture_quick",
    "capture_annotate",
    "capture_toast",
    "record",
    "draw",
    "board",
    "live_zoom",
    "pin",
    "topmost",
    "timer",
    "system_ui",
];

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TelemetryPreviewSnapshot {
    pub enabled: bool,
    pub channel: String,
    pub environment: String,
    pub endpoint: String,
    pub items: Vec<QueuedEvent>,
}

pub fn resolve_endpoint() -> String {
    #[cfg(any(test, debug_assertions))]
    if let Ok(raw) = std::env::var("SCREEN_INK_TELEMETRY_ENDPOINT") {
        let trimmed = raw.trim();
        if !trimmed.is_empty() {
            return trimmed.to_string();
        }
    }
    if let Some(raw) = option_env!("TELEMETRY_ENDPOINT") {
        let trimmed = raw.trim();
        if !trimmed.is_empty() {
            return trimmed.to_string();
        }
    }
    DEFAULT_TELEMETRY_ENDPOINT.to_string()
}

pub fn resolve_environment() -> &'static str {
    // Keep the selected configuration visible in stripped release artifacts.
    let marker = match option_env!("SHOOKSHOK_TELEMETRY_ENV") {
        Some("production") => "shookshok-telemetry-env=production",
        _ => "shookshok-telemetry-env=test",
    };
    std::hint::black_box(marker)
        .strip_prefix("shookshok-telemetry-env=")
        .unwrap()
}

pub fn current_os() -> &'static str {
    if cfg!(target_os = "macos") {
        "macos"
    } else {
        "windows"
    }
}

pub fn current_arch() -> &'static str {
    if cfg!(target_arch = "aarch64") {
        "aarch64"
    } else {
        "x86_64"
    }
}

pub fn allowed_props_for(event: &str) -> Option<&'static [&'static str]> {
    Some(match event {
        "app_version_seen" => &["prev_version"],
        "app_started" => &["autostart"],
        "session_started" => &[],
        "app_active" => &[
            "prev_active_gap",
            "history_origin",
            "active_days_7",
            "active_days_28",
            "history_days",
            "install_age_bucket",
            "age_milestone",
        ],
        "app_alive" => &[
            "prev_alive_gap",
            "alive_origin",
            "alive_days_28",
            "history_days",
        ],
        "queue_dropped" => &["dropped_bucket", "kind"],
        "telemetry_gap" => &["days_bucket"],
        "active_minute" => &["tool_id"],
        "tool_active_minute" => &["tool_id"],
        "app_error" => &["area", "code"],

        "capture_started" => &["kind", "source"],
        "capture_completed" => &[
            "kind",
            "output",
            "format",
            "scale_1x",
            "override_used",
            "annotated",
            "mosaic_used",
            "smart_pick",
            "level_moves",
            "magnet_off",
        ],
        "capture_cancelled" => &["after_ms_bucket", "had_annot"],
        "capture_restored" => &[],
        "capture_color_picked" => &["action", "format"],
        "capture_quick_completed" => &["mode", "fallback", "blocked"],
        "capture_annot_used" => &["tools", "undo_count", "style_changed", "eyedropper_used"],
        "capture_toast_action" => &["action", "override_used"],

        "record_started" => &["target", "fps", "quality", "max_res", "mic", "cursor"],
        "record_finished" => &["duration_bucket", "stop_reason"],
        "record_discarded" => &[],
        "record_recovered" => &["action"],

        "draw_session_finished" => &[
            "source",
            "duration_bucket",
            "strokes_bucket",
            "tools_used",
            "shapes_used",
            "modifier_shape_used",
            "dashed_used",
            "shape_corrected_auto",
            "shape_suggest_accepted",
            "shape_suggest_rejected",
            "eyedropper_used",
            "style_panel_used",
            "zoom_used",
            "clear_used",
            "undo_redo_used",
            "toolbar_toggled",
            "cheatsheet_opened",
            "kept",
            "return_to_zoom",
        ],
        "draw_exported" => &["action"],
        "draw_restored" => &["kind"],

        "board_session_finished" => &[
            "template",
            "picker_opened",
            "switched_templates",
            "pages_count",
            "pinned_default",
            "returned_to_screen",
        ],

        "live_zoom_finished" => &[
            "duration_bucket",
            "start_scale_bucket",
            "max_scale_bucket",
            "zoom_draw_used",
            "lock_used",
            "cursor_style",
            "minimap_on",
        ],

        "pin_created" => &["source", "kind", "theme", "frame"],
        "pin_action" => &["action"],

        "topmost_action" => &["action", "source"],

        "timer_window_action" => &["action"],
        "timer_run_action" => &[
            "action",
            "mode",
            "face",
            "layout",
            "always_on_top",
            "sound_on",
        ],

        "hotkeys_paused_toggled" => &["enabled"],
        "shortcut_changed" => &["kind"],
        "shortcut_pdf_exported" => &[],
        "settings_action" => &["action", "setting_key"],
        "onboarding_decision" => &[
            "reason",
            "channel",
            "portable",
            "readonly",
            "autostart_launch",
        ],
        "onboarding_state" => &["stage"],
        "onboarding_step" => &["step"],
        "ui_surface_opened" => &["surface", "key"],
        "update_action" => &[
            "action",
            "channel",
            "update_channel",
            "error_code",
            "reason",
            "waited_bucket",
        ],
        "element_placed" => &["pack_kind", "mode"],
        "tray_item_clicked" => &["item", "view", "platform", "theme", "hotkeys_enabled"],

        _ => return None,
    })
}

pub fn sanitize_value(v: &Value) -> Option<Value> {
    match v {
        Value::Bool(b) => Some(Value::Bool(*b)),
        Value::Number(n) => {
            if n.as_f64().is_some_and(f64::is_finite) {
                Some(Value::Number(n.clone()))
            } else {
                None
            }
        }
        Value::String(s) => {
            if s.chars().count() <= 64 {
                Some(Value::String(s.clone()))
            } else {
                None
            }
        }
        Value::Array(arr) => {
            if arr.len() > 16 {
                return None;
            }
            let mut out = Vec::with_capacity(arr.len());
            for item in arr {
                let s = item.as_str()?;
                if s.is_empty() || s.chars().count() > 32 {
                    return None;
                }
                out.push(Value::String(s.to_string()));
            }
            Some(Value::Array(out))
        }
        _ => None,
    }
}

pub fn sanitize_event_props(event: &str, raw: &Map<String, Value>) -> Option<Map<String, Value>> {
    let allowed = allowed_props_for(event)?;
    let mut out = Map::new();
    for (k, v) in raw {
        if !allowed.contains(&k.as_str()) {
            continue;
        }
        if let Some(clean) = sanitize_value(v) {
            out.insert(k.clone(), clean);
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tool_ids_cover_12_families() {
        assert_eq!(ALL_TOOL_IDS.len(), 12);
    }
}
