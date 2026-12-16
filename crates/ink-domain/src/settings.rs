//! 설정 v3 — 경로("draw.width")별 스키마·기본값·검증, 단축키 표, 읽기 관용·마이그레이션(05 §1).
//!
//! 설정 창은 한 칸씩 바로 반영하므로(`updateSetting(path, value)`) 값은 점 경로 → JSON 값의 평평한 표로 둔다.
//! 저장 파일 구역 `settings`의 `data` = `{ "values": {...}, "shortcuts": {...} }`.

use crate::i18n::{tr, trf, trf_os, Lang};
use crate::naming;
use crate::pin;
use crate::shortcuts::{canonicalize, catalog, Platform};
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};
use std::collections::BTreeMap;
use std::sync::OnceLock;

pub const SCHEMA_VERSION: u32 = 3;
pub const MAX_EXCLUDED_APPS: usize = 64;
pub const MAX_RECENT_BOARDS: usize = 4;
pub const ONBOARDING_STATES: &[&str] = &["pending", "shown", "completed", "dismissed", "legacy"];
pub const WINDOW_KEY_NOTICE_STATES: &[&str] = &["none", "pending", "asked", "kept", "switched"];
/// 기본 단축키 2판(그리기·확대·타이머·칠판 = Ctrl+1~4, 창 맨 위·보관함·붙이기·숨기기 = Alt+1~4) 1회 질문 상태.
pub const DEFAULTS_V2_NOTICE_STATES: &[&str] = WINDOW_KEY_NOTICE_STATES;
/// 기본 단축키 2판 질문 마커(숨은 값). 이 키가 없는 저장 파일 = 2판 이전 앱이 쓴 파일.
pub const DEFAULTS_V2_NOTICE_KEY: &str = "keyboard.defaultsV2Notice";

/// 기본 단축키 2판 이전(1판) 기본값 — 기존 사용자에게 물을 칸과 순서(새 키 순서).
/// 여기 적힌 옛 값을 그대로 쓰는 칸만 질문 대상이고, 사용자가 직접 바꾼 칸은 건드리지 않는다.
pub const SHORTCUT_DEFAULTS_V1: &[(&str, Platform, &str)] = &[
    ("draw", Platform::Win, "Alt+1"),
    ("zoom", Platform::Win, "Alt+2"),
    ("timer", Platform::Win, "Alt+4"),
    ("board", Platform::Win, "Alt+3"),
    ("topmost", Platform::Win, "Alt+Shift+D"),
    ("clipboardVault", Platform::Win, "Alt+V"),
    ("pin", Platform::Win, "Alt+5"),
    ("pinToggle", Platform::Win, "Alt+6"),
    ("draw", Platform::Mac, "Option+1"),
    ("zoom", Platform::Mac, "Option+2"),
    ("timer", Platform::Mac, "Option+4"),
    ("board", Platform::Mac, "Option+3"),
    ("clipboardVault", Platform::Mac, "Option+V"),
    ("pin", Platform::Mac, "Option+5"),
    ("pinToggle", Platform::Mac, "Option+6"),
];

/// 1판 기본값(2판에서 바뀐 칸만). 바뀌지 않은 칸은 `None`.
pub fn legacy_v1_default(id: &str, p: Platform) -> Option<&'static str> {
    SHORTCUT_DEFAULTS_V1.iter().find(|(slot, plat, _)| *slot == id && *plat == p).map(|(_, _, combo)| *combo)
}

/// 2판 질문에서 바꿀 칸 — 아직 1판 기본값을 그대로 쓰는 칸만 `(칸, 지금 키, 새 기본 키)`로 돌려준다.
pub fn defaults_v2_changes(s: &Settings, p: Platform) -> Vec<(&'static str, &'static str, String)> {
    SHORTCUT_DEFAULTS_V1
        .iter()
        .filter(|(_, plat, _)| *plat == p)
        .filter(|(id, _, old)| s.shortcut(id) == *old)
        .filter_map(|&(id, _, old)| {
            let new = catalog().default_combo(id, p);
            (!new.is_empty() && new != old).then_some((id, old, new))
        })
        .collect()
}

/// 원본(`from_data_for` 기본값 적용 전) 설정 데이터에서 `onboarding.state`의 원시 형태를 판별한다.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RawOnboardingState {
    Missing,
    Known(&'static str),
    Unknown(String),
    Invalid,
}

/// 기본값을 채우기 전 `migrate` 직후의 설정 `data`에서 `onboarding.state` 원본 유무와 값을 읽는다.
pub fn inspect_raw_onboarding_state(data: &Value) -> RawOnboardingState {
    let Some(obj) = data.as_object() else {
        return RawOnboardingState::Missing;
    };
    let mut flat = Map::new();
    let values = obj.get("values").unwrap_or(data);
    flatten("", values, &mut flat);
    let Some(raw) = flat.get("onboarding.state") else {
        return RawOnboardingState::Missing;
    };
    let Some(s) = raw.as_str() else {
        return RawOnboardingState::Invalid;
    };
    if let Some(&known) = ONBOARDING_STATES.iter().find(|&&k| k == s) {
        RawOnboardingState::Known(known)
    } else if !s.is_empty() && s.chars().count() <= 32 && !s.chars().any(char::is_control) {
        RawOnboardingState::Unknown(s.to_string())
    } else {
        RawOnboardingState::Invalid
    }
}

pub const BOARD_TEMPLATES: [&str; 10] = [
    "white-dot",
    "white-frame",
    "paper-dot",
    "paper-grid",
    "paper-ruled",
    "green-chalk",
    "green-wood",
    "black-slate",
    "black-dot",
    "blue-dot",
];
pub const LIGHT_BOARD_TEMPLATES: [&str; 5] = ["white-dot", "white-frame", "paper-dot", "paper-grid", "paper-ruled"];
pub const DARK_BOARD_TEMPLATES: [&str; 5] = ["green-chalk", "green-wood", "black-slate", "black-dot", "blue-dot"];

#[derive(Clone, Debug)]
enum Rule {
    Bool,
    Choice(&'static [&'static str]),
    BoardRecent,
    PinMixPool,
    PinKindThemes,
    IntRange(i64, i64),
    IntSet(&'static [i64]),
    NumSet(&'static [f64]),
    /// 0.1 단위 실수 구간(10배 정수로 표현: 예 `11..=30` = `1.1..=3.0`)
    NumRangeTenths(i64, i64),
    Folder,
    Template,
    ExcludedApps,
    /// 자유 글(장치 ID 등) — 제어 문자 없이 `max`자까지
    Text(usize),
    /// 문자열 목록 — 최대 개수·길이·제어 문자 검사
    StringList { max_items: usize, max_len: usize },
}

struct Field {
    path: &'static str,
    rule: Rule,
    default: Value,
}

pub fn default_telemetry_enabled() -> bool {
    !matches!(
        option_env!("SHOOKSHOK_STORE_TELEMETRY_DEFAULT").map(str::trim),
        Some(v) if v.eq_ignore_ascii_case("0") || v.eq_ignore_ascii_case("false") || v.eq_ignore_ascii_case("off")
    )
}

fn fields() -> &'static [Field] {
    static FIELDS: OnceLock<Vec<Field>> = OnceLock::new();
    FIELDS.get_or_init(|| {
        use Rule::*;
        let f = |path, rule, default| Field { path, rule, default };
        vec![
            f("capture.result", Choice(&["copy", "save", "both"]), json!("copy")),
            f("capture.quickMode", Choice(&["screen", "active", "pick"]), json!("screen")),
            f("capture.fixedWidth", IntRange(1, 8192), json!(640)),
            f("capture.fixedHeight", IntRange(1, 8192), json!(480)),
            f("capture.quickResult", Choice(&["copy", "save", "both"]), json!("copy")),
            f("capture.quickFolder", Folder, json!("")),
            // 설정 › 화면 캡처 「이미지 파일 저장 시」: 끄면 「파일·저장」 값, 켜면 아래 값(빈 값 = 「파일·저장」 값과 같음)
            f("capture.outputCustom", Bool, json!(false)),
            f("capture.format", Choice(&["", "png", "jpg", "webp"]), json!("")),
            f("capture.quality", Choice(&["", "sharp", "balanced", "compact"]), json!("")),
            f("capture.scaleMode", Choice(&["", "native", "logical1x", "half", "max1920"]), json!("")),
            f("capture.quickOutputCustom", Bool, json!(false)),
            f("capture.quickFormat", Choice(&["", "png", "jpg", "webp"]), json!("")),
            f("capture.quickQuality", Choice(&["", "sharp", "balanced", "compact"]), json!("")),
            f("capture.quickScaleMode", Choice(&["", "native", "logical1x", "half", "max1920"]), json!("")),
            // 숨은 내부 값: 다른 이름으로 저장에 마지막으로 쓴 폴더와 그때의 지정 폴더 설정값(지정 폴더가 바뀌면 무효)
            f("capture.saveAsFolder", Folder, json!("")),
            f("capture.saveAsBase", Folder, json!("")),
            f("capture.toastDuration", Choice(&["off", "3s", "5s", "10s", "15s", "stay"]), json!("5s")),
            f("capture.cursor", Bool, json!(false)),
            f("capture.sound", Bool, json!(false)),
            f("capture.element", Bool, json!(true)),
            f("capture.magnet", Bool, json!(true)),
            f("capture.historyMax", IntRange(0, 50), json!(20)),
            f("capture.excluded", ExcludedApps, json!([])),
            // 숨은 설정(설정 화면에 없음): 고르기 중 사슬 마디마다 근거 색·점수(08 §4.5, 시험대 정답 만들기)
            f("capture.evidence", Bool, json!(false)),
            // 숨은 설정(R-CAP-30): 단일 표면(A-1) 캡처 오버레이(false면 레거시 이중 창 경로)
            f("capture.singleSurface", Bool, json!(true)),
            // 숨은 설정(R-CAP-31): 이동/Alt 드래그 중 1프레임 예측 미리보기(표시 전용, 기본 꺼짐)
            f("capture.predictPreview", Bool, json!(false)),
            // 빈 값 = 사진 폴더 아래 Shookshok(어댑터가 정함)
            f("output.folder", Folder, json!("")),
            f("output.template", Template, json!("Shookshok_{yyyy}-{MM}-{dd}_{n}")),
            f("output.format", Choice(&["png", "jpg", "webp"]), json!("png")),
            f("output.quality", Choice(&["sharp", "balanced", "compact"]), json!("balanced")),
            f("output.scaleMode", Choice(&["native", "logical1x", "half", "max1920"]), json!("native")),
            f("output.dateSubfolder", Bool, json!(false)),
            f("record.fps", IntSet(&[30, 60]), json!(30)),
            f("record.quality", Choice(&["high", "standard", "compact"]), json!("standard")),
            f("record.maxResolution", Choice(&["original", "1080p", "720p"]), json!("original")),
            f("record.mic", Bool, json!(false)),
            // 빈 값 = 기본 장치. 장치가 사라지면 마이크를 끄고 알린다(05 §1)
            f("record.micDevice", Text(256), json!("")),
            // 녹화에 커서를 넣을지(R-REC-3) · 첫 녹화 안내("판서는 영상에 함께")를 보였는지 · 지연 캡처 초(R-CAP-13)
            f("record.cursor", Bool, json!(true)),
            f("record.firstHintDone", Bool, json!(false)),
            f("capture.delay", IntSet(&[3, 5, 10]), json!(3)),
            f("draw.color", Choice(&["R", "Y", "G", "O", "B", "L", "W", "K"]), json!("R")),
            f("draw.width", IntRange(1, 30), json!(4)),
            // 캡처·그리기 표시 도구의 마지막 색·굵기·최근 색(R2-ANN-4) — 화면이 JSON 글로 쓰고 읽는다(숨은 값)
            f("annotate.style", Text(2000), json!("")),
            // 글자 도구의 마지막 글꼴 이름(R2-TXT-2, 숨은 값 — 이 컴퓨터 글꼴 이름은 밖으로 내보내지 않는다)
            f("annotate.font", Text(200), json!("")),
            f("draw.smoothing", Choice(&["off", "light", "strong"]), json!("light")),
            f("draw.straighten", Bool, json!(true)),
            f("draw.shapeOnHold", Bool, json!(true)),
            // 0.5초 멈춤 도형 보정: suggest = 물어보고 바꾸기(04 S12), auto = 바로 바꾸기(02 §3.3) — 사용자 결정 2026-11-26
            f("draw.shapeApply", Choice(&["suggest", "auto"]), json!("suggest")),
            f("draw.startZoom", NumSet(&[1.25, 1.5, 1.75, 2.0, 3.0, 4.0]), json!(1.75)),
            f("draw.keep", Bool, json!(true)),
            f("draw.esc", Choice(&["step", "exit"]), json!("step")),
            f("draw.rightClickPan", Bool, json!(true)),
            f("board.defaultTemplate", Choice(&BOARD_TEMPLATES), json!("white-dot")),
            f("board.autoInkColor", Bool, json!(true)),
            f("board.recentTemplates", BoardRecent, json!([])),
            f("board.lastLightTemplate", Choice(&LIGHT_BOARD_TEMPLATES), json!("white-dot")),
            f("board.lastDarkTemplate", Choice(&DARK_BOARD_TEMPLATES), json!("black-slate")),
            f("zoom.startScale", NumRangeTenths(11, 30), json!(1.2)),
            f("zoom.crispText", Bool, json!(true)),
            f("zoom.cursorStyle", Choice(&["brackets", "ring", "drop", "pill", "pulse"]), json!("brackets")),
            f("zoom.minimap", Bool, json!(true)),
            f("zoom.shareCompat", Bool, json!(true)),
            // v2.0 기본값 `true` 1회 기동 이관 마커(숨김 내부 키)
            f("zoom.shareCompatDefaultV2", Bool, json!(true)),
            f("general.theme", Choice(&["system", "light", "dark"]), json!("system")),
            f("general.textScale", Choice(&["normal", "large"]), json!("normal")),
            f("general.lang", Choice(&["ko", "en"]), json!("ko")),
            f("general.autostart", Bool, json!(true)),
            // 자동 업데이트(R2-UPD·PRD 12 Phase 1.5): 시작(3~8초/15~45초)·약 1시간마다(끄면 자동 통신 0), 스누즈 날짜/마지막 확인/순번/진행 저널/공존 안내(숨은 값)
            f("update.auto", Bool, json!(true)),
            f("telemetry.enabled", Bool, json!(default_telemetry_enabled())),
            f("update.snooze", Text(32), json!("")),
            f("update.lastCheckAt", Text(32), json!("")),
            f("update.lastReleaseSeq", IntRange(0, 1_000_000_000), json!(0)),
            f("update.inflight", Text(2000), json!("")),
            f("update.coexistenceNotified", Bool, json!(false)),
            f("topmost.border", IntSet(&[0, 2, 4, 6]), json!(4)),
            f("topmost.sound", Bool, json!(false)),
            // 스키마 기본값은 반드시 종료 상태("legacy")여야 구버전/누락 파일에서 "pending" 오탐이 나지 않는다.
            f("onboarding.state", Choice(ONBOARDING_STATES), json!("legacy")),
            f("onboarding.attempts", IntRange(0, 10), json!(0)),
            f("onboarding.done", Bool, json!(false)),
            // 첫 실행 마법사 카드 몇 번째 장까지 왔나(0~5, 숨은 값)
            f("onboarding.step", IntRange(0, 5), json!(0)),
            // 마법사를 완료한 앱 버전(예: "1.6.0", 숨은 값)
            f("onboarding.completedAtVersion", Text(32), json!("")),
            // macOS 권한 재시작 후 딱 1회 이어 열기 카드 번호(-1 = 없음, 0~5 = 재개할 카드)
            f("onboarding.resumeOnceStep", IntRange(-1, 5), json!(-1)),
            // 맥 권한이 전에 있었는지(M10 — 업데이트 뒤 권한 풀림 감지, 숨은 값)
            f("mac.hadScreenPerm", Bool, json!(false)),
            f("mac.hadAxPerm", Bool, json!(false)),
            // 기능 키(F1~F12) 실기 검증을 통과한 키보드 구성 지문(숨은 값)
            f("keyboard.fkeyVerified", Text(128), json!("")),
            // Windows 빠른 캡처 기본 키(F2 → Ctrl+F1) 1회 안내 상태(숨은 값)
            f("keyboard.windowKeyNotice", Choice(WINDOW_KEY_NOTICE_STATES), json!("none")),
            // 기본 단축키 2판(Ctrl+1~4 · Alt+1~4) 1회 질문 상태(숨은 값)
            f(DEFAULTS_V2_NOTICE_KEY, Choice(DEFAULTS_V2_NOTICE_STATES), json!("none")),
            // ── 타이머 4종 고도화 (PRD-타이머-고도화 §7.3, 제목·설명·남은 시간·랩·좌표는 R-LOG-1 비영속) ──
            f("timer.defaultFace", Choice(&["aperture", "flip", "vernier", "swiss"]), json!("aperture")),
            f("timer.defaultDurationSec", IntRange(1, 3600), json!(300)),
            f("timer.fontId", Choice(&["mono", "paperlogy", "freesentation", "system"]), json!("mono")),
            f("timer.titleScale", IntRange(80, 160), json!(100)),
            f("timer.noteScale", IntRange(80, 180), json!(100)),
            f("timer.noteAlign", Choice(&["auto", "center", "left"]), json!("auto")),
            f("timer.layoutFocus", Choice(&["balanced", "note", "timer"]), json!("balanced")),
            f("timer.volume", IntRange(0, 100), json!(80)),
            f("timer.muted", Bool, json!(false)),
            f("timer.tickEnabled", Bool, json!(false)),
            f(
                "timer.tickSound",
                Choice(&["clock-closeup", "flip-clack", "small-tick", "wall-clock", "woodblock", "metronome", "soft-tap", "water-drop", "button-click"]),
                json!("clock-closeup"),
            ),
            f("timer.warningEnabled", Bool, json!(true)),
            f("timer.warningSound", Choice(&["double-beep", "time-signal", "soft-ding", "chime-alert", "pulse-tone"]), json!("double-beep")),
            f("timer.warningLeadSec", IntSet(&[5, 10, 20, 30, 60]), json!(10)),
            f("timer.warningDurationSec", IntSet(&[0, 2, 5, 10, 20]), json!(5)),
            f("timer.endEnabled", Bool, json!(true)),
            f("timer.endSound", Choice(&["winning-chimes", "clock-gong", "counter-bell", "singing-bowl", "triangle"]), json!("winning-chimes")),
            f("timer.swissStepMode", Bool, json!(false)),
            f("timer.excludeFromCapture", Bool, json!(false)),
            // ── 클립보드 붙이기 7종 디자인 및 이미지 프레임 (PRD v3.1) ──
            f("pin.themeMode", Choice(&pin::PIN_THEME_MODES), json!("single")),
            f("pin.theme", Choice(&pin::PIN_THEMES), json!(pin::DEFAULT_PIN_THEME)),
            f("pin.mixPool", PinMixPool, json!(pin::DEFAULT_PIN_MIX_POOL)),
            f(
                "pin.kindThemes",
                PinKindThemes,
                json!({ "text": "butter-note", "image": "studio-window", "color": pin::DEFAULT_PIN_THEME }),
            ),
            f("pin.imageFrame", Choice(&pin::PIN_IMAGE_FRAMES), json!("auto")),

            // ── 클립보드 보관함 (PRD v2.0) ──
            f("clipboard.enabled", Bool, json!(true)),
            f(
                "clipboard.maxItems",
                IntSet(crate::vault::ALLOWED_MAX_ITEMS),
                json!(20),
            ),
            f(
                "clipboard.retention",
                Choice(&["session", "24h", "7d", "manual"]),
                json!("session"),
            ),
            f("clipboard.autoPaste", Bool, json!(false)),
            f("clipboard.ignoreConcealed", Bool, json!(true)),
            f(
                "clipboard.excludedApps",
                StringList {
                    max_items: crate::vault::MAX_EXCLUDED_APPS,
                    max_len: 128,
                },
                json!([]),
            ),
            f("clipboard.clearOsOnPurge", Bool, json!(false)),
        ]
    })
}

fn field(path: &str) -> Option<&'static Field> {
    fields().iter().find(|f| f.path == path)
}

/// 옛 이름 → 지금 이름(초안 v1·v2, 사람이 쓴 파일).
const RENAMED: [(&str, &str); 3] = [("detection.excluded", "capture.excluded"), ("output.name", "output.template"), ("general.startup", "general.autostart")];

/// 옛 기본값 → 지금 기본값(앱 이름을 슉쇽으로 바꾸기 전 파일 및 단순화 이전 기본 파일명 틀). 설정 파일은 값을 모두 적어 두어서,
/// 옛 기본값을 그대로 쓰던 PC도 새 기본값으로 자연스럽게 옮긴다(사용자가 직접 고친 틀은 보존).
const OLD_DEFAULTS: [(&str, &str); 2] = [
    ("output.template", "screen-ink_{yyyy}{MM}{dd}_{HH}{mm}{ss}"),
    ("output.template", "Shookshok_{yyyy}{MM}{dd}_{HH}{mm}{ss}"),
];

/// 옛 전역 단축키 기본값 → 옮길 키(2026-12-01 `pin`·`pinToggle`을 Alt/⌥+5·6으로 교체) — 커스텀/비움은 건드리지 않고,
/// 옮길 키가 다른 슬롯과 Block 충돌하지 않을 때만 안전하게 교체한다. 2판 이전 파일에만 적용한다
/// (`pin`·`pinToggle`은 1판 키로 옮긴 뒤 2판 질문이 새 키를 묻는다).
const OLD_SHORTCUT_DEFAULTS: &[(&str, Platform, &str, &str)] = &[
    ("pin", Platform::Win, "Alt+Shift+V", "Alt+5"),
    ("pin", Platform::Mac, "Option+Shift+V", "Option+5"),
    ("pinToggle", Platform::Win, "Alt+Shift+H", "Alt+6"),
    ("pinToggle", Platform::Mac, "Option+Shift+H", "Option+6"),
    // 캡처 중 Ctrl+Shift+S(⇧⌘S)를 다른 이름으로 저장(c-saveAs)에 넘기고 빠른 저장 폴더 저장은 Ctrl+Alt+S(⌥⌘S)로
    ("c-quick", Platform::Win, "Ctrl+Shift+S", "Ctrl+Alt+S"),
    ("c-quick", Platform::Mac, "Shift+Cmd+S", "Option+Cmd+S"),
];

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SettingError {
    UnknownKey(String),
    Invalid { path: String, reason: String },
    UnknownSlot(String),
    BadCombo(String),
}

impl SettingError {
    pub fn message(&self, lang: Lang) -> String {
        match self {
            Self::UnknownKey(path) => trf(lang, "error.settings.unknown", &[("path", path)]),
            Self::Invalid { reason, .. } => reason.clone(),
            Self::UnknownSlot(id) => trf(lang, "error.settings.unknownSlot", &[("id", id)]),
            Self::BadCombo(combo) => trf(lang, "error.settings.badCombo", &[("combo", combo)]),
        }
    }
}

impl std::fmt::Display for SettingError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message(Lang::Ko))
    }
}

impl std::error::Error for SettingError {}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LoadError {
    NotSettings,
    NewerSchema(u32),
}

impl LoadError {
    pub fn message(&self, lang: Lang) -> String {
        match self {
            Self::NotSettings => tr(lang, "error.settings.notSettings"),
            Self::NewerSchema(v) => trf(lang, "error.settings.newerVersion", &[("version", v)]),
        }
    }
}

impl std::fmt::Display for LoadError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message(Lang::Ko))
    }
}

impl std::error::Error for LoadError {}

fn invalid(path: &str, reason: impl Into<String>) -> SettingError {
    SettingError::Invalid { path: path.to_string(), reason: reason.into() }
}

/// 한 칸 검증 — 통과하면 저장할 정규화 값.
pub fn validate(path: &str, value: &Value) -> Result<Value, SettingError> {
    validate_for(path, value, Platform::Win, Lang::Ko)
}

/// 플랫폼·언어별 한 칸 검증(예외 앱은 Windows `.exe` vs 맥 앱 이름, R2-FIX-5).
pub fn validate_for(path: &str, value: &Value, p: Platform, lang: Lang) -> Result<Value, SettingError> {
    let f = field(path).ok_or_else(|| SettingError::UnknownKey(path.to_string()))?;
    match &f.rule {
        Rule::Bool => value.as_bool().map(Value::Bool).ok_or_else(|| invalid(path, tr(lang, "error.settings.bool"))),
        Rule::Choice(list) => match value.as_str() {
            Some(s) if list.contains(&s) => Ok(json!(s)),
            _ => Err(invalid(path, trf(lang, "error.settings.choice", &[("options", &list.join("·"))]))),
        },
        Rule::BoardRecent => validate_board_recent(path, value, lang),
        Rule::PinMixPool => validate_pin_mix_pool(path, value, lang),
        Rule::PinKindThemes => validate_pin_kind_themes(path, value, lang),
        Rule::IntRange(lo, hi) => match as_int(value) {
            Some(n) if (*lo..=*hi).contains(&n) => Ok(json!(n)),
            _ => Err(invalid(path, trf(lang, "error.settings.range", &[("lo", lo), ("hi", hi)]))),
        },
        Rule::IntSet(set) => match as_int(value) {
            Some(n) if set.contains(&n) => Ok(json!(n)),
            _ => {
                let options = set.iter().map(|n| n.to_string()).collect::<Vec<_>>().join("·");
                Err(invalid(path, trf(lang, "error.settings.choice", &[("options", &options)])))
            }
        },
        Rule::NumSet(set) => match value.as_f64() {
            Some(x) if set.iter().any(|s| (s - x).abs() < 1e-9) => Ok(json!(x)),
            _ => {
                let options = set.iter().map(|n| n.to_string()).collect::<Vec<_>>().join("·");
                Err(invalid(path, trf(lang, "error.settings.choice", &[("options", &options)])))
            }
        },
        Rule::NumRangeTenths(lo, hi) => {
            let valid = value.as_f64().filter(|x| x.is_finite()).and_then(|x| {
                let scaled = x * 10.0;
                let rounded = scaled.round();
                if (scaled - rounded).abs() <= 1e-6 {
                    let tenths = rounded as i64;
                    if (*lo..=*hi).contains(&tenths) {
                        return Some(tenths as f64 / 10.0);
                    }
                }
                None
            });
            match valid {
                Some(norm) => Ok(json!(norm)),
                None => {
                    let lo_s = format!("{:.1}", *lo as f64 / 10.0);
                    let hi_s = format!("{:.1}", *hi as f64 / 10.0);
                    Err(invalid(path, trf(lang, "error.settings.range", &[("lo", &lo_s), ("hi", &hi_s)])))
                }
            }
        }
        Rule::Folder => match value.as_str() {
            Some(s) if s.chars().count() <= naming::MAX_PATH_CHARS && !s.chars().any(char::is_control) => Ok(json!(s.trim())),
            _ => Err(invalid(path, tr(lang, "error.settings.folder"))),
        },
        Rule::Template => {
            let s = value.as_str().ok_or_else(|| invalid(path, tr(lang, "error.settings.string")))?;
            naming::validate(s).map_err(|e| invalid(path, e.message(lang)))?;
            Ok(json!(s.trim()))
        }
        Rule::ExcludedApps => validate_excluded(path, value, p, lang),
        Rule::Text(max) => match value.as_str() {
            Some(s) if s.chars().count() <= *max && !s.chars().any(char::is_control) => Ok(json!(s)),
            _ => Err(invalid(path, trf(lang, "error.settings.maxChars", &[("max", max)]))),
        },
        Rule::StringList { max_items, max_len } => {
            validate_string_list(path, value, *max_items, *max_len, lang)
        }
    }
}

fn validate_string_list(
    path: &str,
    value: &Value,
    max_items: usize,
    max_len: usize,
    lang: Lang,
) -> Result<Value, SettingError> {
    let Some(arr) = value.as_array() else {
        let msg = match lang {
            Lang::Ko => format!("최대 {max_items}개 문자열 목록이어야 합니다"),
            Lang::En => format!("Expected a list of up to {max_items} strings"),
        };
        return Err(invalid(path, msg));
    };
    if arr.len() > max_items {
        let msg = match lang {
            Lang::Ko => format!("최대 {max_items}개까지만 지정할 수 있습니다"),
            Lang::En => format!("Up to {max_items} entries are allowed"),
        };
        return Err(invalid(path, msg));
    }
    let mut cleaned: Vec<Value> = Vec::with_capacity(arr.len());
    let mut seen = std::collections::HashSet::new();
    for item in arr {
        let Some(raw) = item.as_str() else {
            let msg = match lang {
                Lang::Ko => "문자열 항목만 입력할 수 있습니다".to_string(),
                Lang::En => "Only string entries are allowed".to_string(),
            };
            return Err(invalid(path, msg));
        };
        let trimmed = raw.trim();
        if trimmed.is_empty()
            || trimmed.chars().count() > max_len
            || trimmed.chars().any(char::is_control)
        {
            return Err(invalid(
                path,
                trf(lang, "error.settings.maxChars", &[("max", &max_len)]),
            ));
        }
        let key = trimmed.to_ascii_lowercase();
        if seen.insert(key) {
            cleaned.push(json!(trimmed));
        }
    }
    Ok(Value::Array(cleaned))
}

/// 사용자 설정 내보내기·가져오기·되돌리기(`Undo::Whole`)·일반 `update_setting` IPC에서 제외할 내부 운영 키.
pub const INTERNAL_RUNTIME_KEYS: &[&str] = &[
    "update.snooze",
    "update.lastCheckAt",
    "update.lastReleaseSeq",
    "update.inflight",
    "update.coexistenceNotified",
    "onboarding.state",
    "onboarding.attempts",
    "onboarding.done",
    "onboarding.step",
    "onboarding.completedAtVersion",
    "onboarding.resumeOnceStep",
    "zoom.shareCompatDefaultV2",
    "keyboard.windowKeyNotice",
    DEFAULTS_V2_NOTICE_KEY,
    // 이 기기 경로라 내보내기·가져오기·되돌리기에서 뺀다
    "capture.saveAsFolder",
    "capture.saveAsBase",
];

pub fn is_internal_runtime_key(path: &str) -> bool {
    INTERNAL_RUNTIME_KEYS.contains(&path)
}

/// 기기별 개인정보 보호를 위해 설정 내보내기·가져오기에서만 제외하는 사용자 키(일반 설정 변경 IPC와 로컬 저장은 허용).
pub const EXPORT_EXCLUDED_KEYS: &[&str] = &[
    "clipboard.excludedApps",
];

pub fn is_export_excluded_key(path: &str) -> bool {
    EXPORT_EXCLUDED_KEYS.contains(&path)
}

/// 내보내기 파일(05 §1 R): 사용자 설정만, 기록·로그·내부 업데이트 운영 키·기기 전용 제외 앱 목록 제외.
pub fn export_file(s: &Settings) -> Value {
    let mut values = s.values.clone();
    for key in INTERNAL_RUNTIME_KEYS.iter().chain(EXPORT_EXCLUDED_KEYS.iter()) {
        values.remove(*key);
    }
    json!({ "schemaVersion": SCHEMA_VERSION, "app": "shookshok", "settings": { "values": values, "shortcuts": s.shortcuts } })
}

fn as_int(v: &Value) -> Option<i64> {
    v.as_i64().or_else(|| v.as_f64().filter(|x| x.fract() == 0.0).map(|x| x as i64))
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExcludedApp {
    /// 실행 파일 이름만(경로 X)
    pub exe: String,
    /// exclude = 찾지 않음 · windowOnly = 창 단위로만
    pub mode: String,
    /// 느려서 자동으로 넣은 항목
    #[serde(default)]
    pub auto: bool,
}

fn valid_excluded_name(name: &str, p: Platform) -> bool {
    let lower = name.to_ascii_lowercase();
    if name.is_empty() || name.chars().any(char::is_control) || name.contains(['\\', '/', ':']) {
        return false;
    }
    match p {
        Platform::Win => lower.ends_with(".exe") && lower != ".exe",
        Platform::Mac => name.chars().count() <= 128 && !lower.ends_with(".exe") && lower != ".app",
    }
}

fn validate_board_recent(path: &str, value: &Value, lang: Lang) -> Result<Value, SettingError> {
    let arr = value.as_array().ok_or_else(|| invalid(path, tr(lang, "error.settings.listFormat")))?;
    let mut out: Vec<String> = Vec::with_capacity(MAX_RECENT_BOARDS);
    for entry in arr {
        let Some(s) = entry.as_str() else {
            return Err(invalid(path, tr(lang, "error.settings.listFormat")));
        };
        if !BOARD_TEMPLATES.contains(&s) {
            return Err(invalid(path, trf(lang, "error.settings.choice", &[("options", &BOARD_TEMPLATES.join("·"))])));
        }
        if !out.iter().any(|x| x == s) && out.len() < MAX_RECENT_BOARDS {
            out.push(s.to_string());
        }
    }
    Ok(json!(out))
}

fn validate_pin_mix_pool(path: &str, value: &Value, lang: Lang) -> Result<Value, SettingError> {
    let arr = value.as_array().ok_or_else(|| invalid(path, tr(lang, "error.settings.listFormat")))?;
    let mut out: Vec<String> = Vec::with_capacity(pin::PIN_THEMES.len());
    for entry in arr {
        let Some(s) = entry.as_str() else {
            return Err(invalid(path, tr(lang, "error.settings.listFormat")));
        };
        if !pin::PIN_THEMES.contains(&s) {
            return Err(invalid(path, trf(lang, "error.settings.choice", &[("options", &pin::PIN_THEMES.join("·"))])));
        }
        if !out.iter().any(|x| x == s) && out.len() < pin::PIN_THEMES.len() {
            out.push(s.to_string());
        }
    }
    if out.is_empty() {
        return Err(invalid(path, trf(lang, "error.settings.choice", &[("options", &pin::PIN_THEMES.join("·"))])));
    }
    Ok(json!(out))
}

fn validate_pin_kind_themes(path: &str, value: &Value, lang: Lang) -> Result<Value, SettingError> {
    let obj = value.as_object().ok_or_else(|| invalid(path, tr(lang, "error.settings.listFormat")))?;
    let choice_err = || invalid(path, trf(lang, "error.settings.choice", &[("options", &pin::PIN_THEMES.join("·"))]));
    for k in obj.keys() {
        if !matches!(k.as_str(), "text" | "image" | "color") {
            return Err(choice_err());
        }
    }
    let mut normalized = Map::new();
    for k in ["text", "image", "color"] {
        let Some(v) = obj.get(k).and_then(Value::as_str) else {
            return Err(choice_err());
        };
        if !pin::PIN_THEMES.contains(&v) {
            return Err(choice_err());
        }
        normalized.insert(k.to_string(), json!(v));
    }
    Ok(Value::Object(normalized))
}

fn validate_excluded(path: &str, value: &Value, p: Platform, lang: Lang) -> Result<Value, SettingError> {
    let list: Vec<ExcludedApp> = serde_json::from_value(value.clone()).map_err(|_| invalid(path, tr(lang, "error.settings.listFormat")))?;
    if list.len() > MAX_EXCLUDED_APPS {
        return Err(invalid(path, trf(lang, "error.settings.maxItems", &[("max", &MAX_EXCLUDED_APPS)])));
    }
    let mut seen = std::collections::BTreeSet::new();
    let mut out = Vec::with_capacity(list.len());
    for mut app in list {
        app.exe = app.exe.trim().to_string();
        if !valid_excluded_name(&app.exe, p) {
            return Err(invalid(path, trf_os(lang, p, "error.settings.invalidApp", &[("name", &app.exe)])));
        }
        if !matches!(app.mode.as_str(), "exclude" | "windowOnly") {
            return Err(invalid(path, tr(lang, "error.settings.invalidExcludedMode")));
        }
        let lower = app.exe.to_lowercase();
        if !seen.insert(lower) {
            return Err(invalid(path, trf(lang, "error.settings.duplicateApp", &[("name", &app.exe)])));
        }
        out.push(app);
    }
    Ok(serde_json::to_value(out).expect("직렬화"))
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Settings {
    pub values: BTreeMap<String, Value>,
    /// 칸 ID → 조합(빈 값 = 비움). 그 플랫폼 칸만 있다.
    pub shortcuts: BTreeMap<String, String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Change {
    pub path: String,
    pub before: Value,
    pub after: Value,
}

impl Settings {
    pub fn defaults(p: Platform) -> Self {
        Settings {
            values: fields().iter().map(|f| (f.path.to_string(), f.default.clone())).collect(),
            shortcuts: catalog().defaults(p),
        }
    }

    pub fn default_value(path: &str) -> Option<Value> {
        field(path).map(|f| f.default.clone())
    }

    pub fn paths() -> impl Iterator<Item = &'static str> {
        fields().iter().map(|f| f.path)
    }

    pub fn get(&self, path: &str) -> Option<&Value> {
        self.values.get(path)
    }

    pub fn bool(&self, path: &str) -> bool {
        self.get(path).and_then(Value::as_bool).unwrap_or(false)
    }

    pub fn str(&self, path: &str) -> &str {
        self.get(path).and_then(Value::as_str).unwrap_or("")
    }

    /// 검증 뒤 바꾸고 이전 값을 돌려준다(되돌리기 기록용).
    pub fn set(&mut self, path: &str, value: &Value) -> Result<Value, SettingError> {
        self.set_for(path, value, Platform::Win, Lang::Ko)
    }

    pub fn set_for(&mut self, path: &str, value: &Value, p: Platform, lang: Lang) -> Result<Value, SettingError> {
        let v = validate_for(path, value, p, lang)?;
        Ok(self.values.insert(path.to_string(), v).unwrap_or(Value::Null))
    }

    pub fn shortcut(&self, id: &str) -> &str {
        self.shortcuts.get(id).map(String::as_str).unwrap_or("")
    }

    /// 구조 검사만(칸이 있는지·읽을 수 있는 키인지). 겹침 판정은 `Catalog::analyze`에서.
    pub fn set_shortcut(&mut self, id: &str, combo: &str, p: Platform) -> Result<String, SettingError> {
        if !self.shortcuts.contains_key(id) {
            return Err(SettingError::UnknownSlot(id.to_string()));
        }
        let c = canonicalize(combo, p).ok_or_else(|| SettingError::BadCombo(combo.to_string()))?;
        Ok(self.shortcuts.insert(id.to_string(), c).unwrap_or_default())
    }

    pub fn to_data(&self) -> Value {
        json!({ "values": self.values, "shortcuts": self.shortcuts })
    }

    /// 저장 구역 `data`(또는 가져온 파일)를 읽는다. 모르는 키는 버리고, 틀린 값은 기본값으로 두고 경고를 모은다.
    /// 평평한 `values` 표와 중첩된 객체(`{"draw": {"width": 4}}`) 둘 다 받는다.
    pub fn from_data(data: &Value, p: Platform) -> (Settings, Vec<String>) {
        Self::from_data_for(data, p, Lang::Ko)
    }

    /// 시작 로드용 — 저장된 사용자 키는 지금 규칙과 겹쳐도 값을 보존한다(등록 때 충돌로 표시).
    pub fn from_data_for(data: &Value, p: Platform, lang: Lang) -> (Settings, Vec<String>) {
        Self::from_data_inner(data, p, lang, false)
    }

    /// 가져오기용 — 전역 단축키가 다른 칸과 겹치거나 규칙상 막히는 키면 경고를 남기고 기본값(또는 비움)으로 둔다.
    pub fn from_import_data_for(data: &Value, p: Platform, lang: Lang) -> (Settings, Vec<String>) {
        Self::from_data_inner(data, p, lang, true)
    }

    fn from_data_inner(data: &Value, p: Platform, lang: Lang, strict_global: bool) -> (Settings, Vec<String>) {
        let mut s = Settings::defaults(p);
        let mut warnings = Vec::new();
        let Some(obj) = data.as_object() else {
            warnings.push(tr(lang, "error.settings.invalidFormat"));
            return (s, warnings);
        };
        let mut flat = Map::new();
        if let Some(values) = obj.get("values") {
            if values.is_object() {
                flatten("", values, &mut flat);
            } else {
                warnings.push(tr(lang, "error.settings.invalidFormat"));
            }
        } else {
            flatten("", data, &mut flat);
        }
        for (old, new) in RENAMED {
            if let Some(v) = flat.remove(old) {
                flat.entry(new.to_string()).or_insert(v);
            }
        }
        for (path, old) in OLD_DEFAULTS {
            if flat.get(path).and_then(Value::as_str) == Some(old) {
                flat.remove(path);
            }
        }
        for (path, v) in &flat {
            if path.starts_with("shortcuts.") || field(path).is_none() {
                continue;
            }
            if strict_global && is_export_excluded_key(path) {
                continue;
            }
            if path == "onboarding.state" || path == "keyboard.windowKeyNotice" || path == DEFAULTS_V2_NOTICE_KEY {
                // 미래 버전에서 도입한 알 수 없는 내부 상태값은 다운그레이드 시에도 경고 없이 그대로 보존한다.
                if let Some(raw_state) = v.as_str() {
                    if !raw_state.is_empty() && raw_state.chars().count() <= 32 && !raw_state.chars().any(char::is_control) {
                        s.values.insert(path.clone(), json!(raw_state));
                    }
                }
                continue;
            }
            if let Err(e) = s.set_for(path, v, p, lang) {
                let err = e.message(lang);
                warnings.push(trf(lang, "error.settings.fieldFallback", &[("path", path), ("err", &err)]));
            }
        }
        let raw_shortcuts = obj.get("shortcuts");
        if let Some(raw_sc) = raw_shortcuts {
            if !raw_sc.is_object() {
                warnings.push(tr(lang, "error.settings.invalidFormat"));
            }
        }
        let shortcuts = raw_shortcuts.and_then(Value::as_object);
        // 2판 질문 마커가 없는 파일 = 2판 이전 앱이 쓴 파일. 빠진 칸은 그 판의 기본값으로 채워야
        // 업데이트만으로 키가 바뀌지 않는다(바꿀지는 2판 질문에서 사용자가 고른다).
        let pre_v2 = !flat.contains_key(DEFAULTS_V2_NOTICE_KEY);
        let file_default = |id: &str| -> String {
            match legacy_v1_default(id, p) {
                Some(old) if pre_v2 => old.to_string(),
                _ => catalog().default_combo(id, p),
            }
        };
        if let Some(map) = shortcuts {
            let platform_slots: Vec<_> = catalog().slots_for(p).collect();
            let env = catalog().default_environment();
            s.shortcuts.clear();
            let mut needs_default = Vec::new();
            // 저장 파일에 없던(새로 생긴) 칸 — 구 기본값을 옮긴 뒤 비어 있으면 한 번 더 기본값을 채운다
            let mut added: Vec<String> = Vec::new();
            // 1차: 플랫폼 슬롯 순으로 저장된 사용자 키·명시적 비움("")을 보존하고 비문자열은 걸러낸다.
            //      가져오기(`strict_global`)일 때만 전역 키 충돌·규칙 위반도 걸러낸다.
            for slot in &platform_slots {
                let Some(v) = map.get(&slot.id) else {
                    continue;
                };
                let Some(c) = v.as_str() else {
                    warnings.push(trf(lang, "error.settings.shortcutFallback", &[("id", &slot.id)]));
                    needs_default.push(slot.id.clone());
                    continue;
                };
                match canonicalize(c, p) {
                    Some(norm) => {
                        if strict_global
                            && slot.is_global()
                            && !norm.is_empty()
                            && catalog()
                                .analyze_for(slot, p, &norm, &s.shortcuts, &env, lang)
                                .hard_block()
                                .is_some()
                        {
                            warnings.push(trf(lang, "error.settings.shortcutFallback", &[("id", &slot.id)]));
                            needs_default.push(slot.id.clone());
                        } else {
                            s.shortcuts.insert(slot.id.clone(), norm);
                        }
                    }
                    None => {
                        warnings.push(trf(lang, "error.settings.shortcutFallback", &[("id", &slot.id)]));
                        needs_default.push(slot.id.clone());
                    }
                }
            }
            // 2차: 새로 추가된 칸(또는 1차에서 잘못된 값)만 기존 사용자 키와 안 겹칠 때 기본값으로 채운다.
            for slot in &platform_slots {
                if s.shortcuts.contains_key(&slot.id) && !needs_default.contains(&slot.id) {
                    continue;
                }
                if !s.shortcuts.contains_key(&slot.id) {
                    added.push(slot.id.clone());
                }
                let def = file_default(&slot.id);
                let fill = if def.is_empty() {
                    String::new()
                } else if catalog().analyze_for(slot, p, &def, &s.shortcuts, &env, lang).level < crate::shortcuts::Level::Block {
                    def
                } else {
                    String::new()
                };
                s.shortcuts.insert(slot.id.clone(), fill);
            }
            // 3차: 미사용 구 기본값이 저장된 경우(2판 이전 파일), 옮길 키가 다른 슬롯과 Block 충돌하지 않으면 안전하게 교체한다.
            for &(slot_id, plat, old_combo, new_def) in OLD_SHORTCUT_DEFAULTS {
                if plat != p || !pre_v2 {
                    continue;
                }
                if s.shortcuts.get(slot_id).map(String::as_str) != Some(old_combo) {
                    continue;
                }
                let Some(slot_def) = platform_slots.iter().find(|slot| slot.id == slot_id) else {
                    continue;
                };
                if catalog().analyze_for(slot_def, p, new_def, &s.shortcuts, &env, lang).level < crate::shortcuts::Level::Block {
                    s.shortcuts.insert(slot_id.to_string(), new_def.to_string());
                }
            }
            // 4차: 구 기본값이 비켜 준 자리 — 새 칸이 2차에서 겹쳐 비었으면 지금 다시 채운다
            //      (예: 빠른 저장이 Ctrl+Shift+S를 내주면 다른 이름으로 저장이 그 키를 받는다).
            for id in &added {
                if s.shortcuts.get(id).is_some_and(|c| !c.is_empty()) {
                    continue;
                }
                let Some(slot_def) = platform_slots.iter().find(|slot| &slot.id == id) else { continue };
                let def = file_default(id);
                if !def.is_empty() && catalog().analyze_for(slot_def, p, &def, &s.shortcuts, &env, lang).level < crate::shortcuts::Level::Block {
                    s.shortcuts.insert(id.clone(), def);
                }
            }
        }
        (s, warnings)
    }

    /// 가져오기 확인 시트용 — 바뀌는 항목 목록("12개 항목이 바뀌어요").
    pub fn diff(&self, other: &Settings) -> Vec<Change> {
        self.diff_filtered(other, false)
    }

    /// 가져오기·미리보기용 — 내부 업데이트 운영 키를 제외한 사용자 설정 변경만 비교한다.
    pub fn diff_user_settings(&self, other: &Settings) -> Vec<Change> {
        self.diff_filtered(other, true)
    }

    fn diff_filtered(&self, other: &Settings, skip_internal: bool) -> Vec<Change> {
        let mut out = Vec::new();
        for (path, before) in &self.values {
            if skip_internal && (is_internal_runtime_key(path) || is_export_excluded_key(path)) {
                continue;
            }
            let after = other.values.get(path).cloned().unwrap_or(Value::Null);
            if *before != after {
                out.push(Change { path: path.clone(), before: before.clone(), after });
            }
        }
        for (id, before) in &self.shortcuts {
            let after = other.shortcut(id);
            if before != after {
                out.push(Change { path: format!("shortcuts.{id}"), before: json!(before), after: json!(after) });
            }
        }
        out
    }

    /// `source`의 내부 업데이트 운영 키(`INTERNAL_RUNTIME_KEYS`)를 현재 설정 위로 보존한다.
    pub fn preserve_internal_runtime_from(&mut self, source: &Settings) {
        for key in INTERNAL_RUNTIME_KEYS {
            if let Some(val) = source.get(key) {
                self.values.insert((*key).to_string(), val.clone());
            }
        }
    }

    /// 가져오기 적용 시 기기 전용 제외 키(`EXPORT_EXCLUDED_KEYS`)를 현재 설정 위로 보존한다.
    pub fn preserve_export_excluded_from(&mut self, source: &Settings) {
        for key in EXPORT_EXCLUDED_KEYS {
            if let Some(val) = source.get(key) {
                self.values.insert((*key).to_string(), val.clone());
            }
        }
    }
}

/// 저장 파일의 `settings` 구역 모양이 깨졌는지(`data`·`values`·`shortcuts`가 객체가 아님).
/// 시작 로드는 이런 구역을 기본값으로 대신하므로, 저장소가 다음 저장이 덮기 전에 원본 사본을 남길 때 쓴다.
pub fn settings_section_malformed(file: &Value) -> bool {
    let Some(section) = file.pointer("/sections/settings") else {
        return false;
    };
    let Some(data) = section.get("data").and_then(Value::as_object) else {
        return true;
    };
    data.get("values").is_some_and(|v| !v.is_object()) || data.get("shortcuts").is_some_and(|v| !v.is_object())
}

/// 객체를 점 경로로 편다. 배열·값은 그대로 잎.
fn flatten(prefix: &str, v: &Value, out: &mut Map<String, Value>) {
    match v.as_object() {
        Some(obj) if prefix.is_empty() || field(prefix).is_none() => {
            for (k, child) in obj {
                let key = if prefix.is_empty() { k.clone() } else { format!("{prefix}.{k}") };
                flatten(&key, child, out);
            }
        }
        _ => {
            out.insert(prefix.to_string(), v.clone());
        }
    }
}

/// 파일 전체 `{schemaVersion, sections:{settings:{revision,data}}}` 또는 내보낸 파일 `{schemaVersion, settings:{...}}`에서
/// 설정 `data`를 꺼내 v3로 맞춘다. v1·v2(초안)는 평평하게 펴서 이름 바꾸기만 하면 된다.
pub fn migrate(file: &Value) -> Result<Value, LoadError> {
    let obj = file.as_object().ok_or(LoadError::NotSettings)?;
    let raw_version = obj.get("schemaVersion").and_then(Value::as_u64).ok_or(LoadError::NotSettings)?;
    if raw_version == 0 {
        return Err(LoadError::NotSettings);
    }
    if raw_version > u64::from(SCHEMA_VERSION) {
        return Err(LoadError::NewerSchema(u32::try_from(raw_version).unwrap_or(u32::MAX)));
    }
    let data = obj
        .get("sections")
        .and_then(|s| s.get("settings"))
        .and_then(|s| s.get("data"))
        .or_else(|| obj.get("settings"))
        .ok_or(LoadError::NotSettings)?;
    let data_obj = data.as_object().ok_or(LoadError::NotSettings)?;
    if data_obj.get("values").is_some_and(|v| !v.is_object()) {
        return Err(LoadError::NotSettings);
    }
    if data_obj.get("shortcuts").is_some_and(|v| !v.is_object()) {
        return Err(LoadError::NotSettings);
    }
    Ok(data.clone())
}

/// 기존 `settings.json`에 `zoom.shareCompatDefaultV2` 마커가 없을 때만 1회 `zoom.shareCompat = true`로
/// 승격하고 마커를 기록한다. `import_settings`·`NewerSchema`·`Err` 경로에서는 호출하지 않아야
/// 사용자가 이후 선택한 `false`가 덮어써지지 않는다.
pub fn migrate_share_compat_default_v2(raw_data: &Value, s: &mut Settings, platform: Platform, lang: Lang) -> bool {
    let Some(obj) = raw_data.as_object() else {
        return false;
    };
    let mut flat = Map::new();
    let values = obj.get("values").unwrap_or(raw_data);
    flatten("", values, &mut flat);
    if flat.get("zoom.shareCompatDefaultV2").and_then(Value::as_bool) == Some(true) {
        return false;
    }
    let _ = s.set_for("zoom.shareCompat", &Value::Bool(true), platform, lang);
    let _ = s.set_for("zoom.shareCompatDefaultV2", &Value::Bool(true), platform, lang);
    true
}

/// 2판 이전 설정 파일(마커 없음)에서 아직 1판 기본값을 그대로 쓰는 칸이 하나라도 있고 저장 가능한
/// 상태(`!readonly`)일 때만 메모리 상태를 `pending`으로 올린다. 신규 설치·이미 마커가 있는 파일·
/// 해당 칸을 모두 직접 바꾼 사용자는 건드리지 않는다(값은 절대 여기서 바꾸지 않는다).
pub fn init_defaults_v2_notice(raw_data: &Value, s: &mut Settings, platform: Platform, readonly: bool, lang: Lang) -> bool {
    if readonly {
        return false;
    }
    let Some(obj) = raw_data.as_object() else {
        return false;
    };
    let mut flat = Map::new();
    let values = obj.get("values").unwrap_or(raw_data);
    flatten("", values, &mut flat);
    if flat.contains_key(DEFAULTS_V2_NOTICE_KEY) {
        return false;
    }
    if defaults_v2_changes(s, platform).is_empty() {
        return false;
    }
    s.set_for(DEFAULTS_V2_NOTICE_KEY, &Value::String("pending".into()), platform, lang).is_ok()
}

/// Windows 기존 설치(`window == "F2"`)에 새 기본 키(`Ctrl+F1`) 전환 안내를 최초 1회 띄우기 위해
/// 원본 `settings.json`에 `keyboard.windowKeyNotice` 키가 없고 현재 `window == "F2"`이며
/// 저장 가능한 상태(`!readonly`)일 때만 메모리 상태를 `pending`으로 올린다.
/// 신규 설치·macOS·커스텀/비움 키·이미 마커가 기록된 파일은 건드리지 않는다.
pub fn init_window_key_notice(raw_data: &Value, s: &mut Settings, platform: Platform, readonly: bool, lang: Lang) -> bool {
    if platform != Platform::Win || readonly {
        return false;
    }
    let Some(obj) = raw_data.as_object() else {
        return false;
    };
    let mut flat = Map::new();
    let values = obj.get("values").unwrap_or(raw_data);
    flatten("", values, &mut flat);
    if flat.contains_key("keyboard.windowKeyNotice") {
        return false;
    }
    if s.shortcut("window") != "F2" {
        return false;
    }
    s.set_for("keyboard.windowKeyNotice", &Value::String("pending".into()), platform, lang).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 기본값은_모두_자기_검증을_통과한다() {
        for f in fields() {
            assert_eq!(validate(f.path, &f.default).as_ref(), Ok(&f.default), "{}", f.path);
        }
        let s = Settings::defaults(Platform::Win);
        assert_eq!(s.shortcuts.len(), 76);
        assert_eq!(Settings::defaults(Platform::Mac).shortcuts.len(), 75);
    }

    #[test]
    fn v3_마이그레이션은_기존_커스텀과_비움을_보존하고_신규칸을_안전하게_채운다() {
        let mut raw = json!({
            "d-pen": "1",
            "c-pin": "",
            "c-copy": "P"
        });
        let data = json!({ "shortcuts": raw });
        let (s, w) = Settings::from_data(&data, Platform::Win);
        assert!(w.is_empty(), "{w:?}");
        // 사용자 기존 키와 명시적 비움 보존
        assert_eq!(s.shortcut("d-pen"), "1");
        assert_eq!(s.shortcut("c-pin"), "");
        assert_eq!(s.shortcut("c-copy"), "P");
        // d-line 기본값("1")은 d-pen("1")과 겹치므로 비움 유지
        assert_eq!(s.shortcut("d-line"), "");
        // 안 겹치는 신규 기본값은 채워짐
        assert_eq!(s.shortcut("d-rect"), "2");
        assert_eq!(s.shortcut("d-style"), "I");
        assert_eq!(s.shortcut("d-toolbar"), "V");
        let _ = raw.take();
    }

    #[test]
    fn 도형_보정은_기본_물어보기_바로_바꾸기만_더() {
        let mut s = Settings::defaults(Platform::Win);
        assert_eq!(s.str("draw.shapeApply"), "suggest");
        assert!(s.set("draw.shapeApply", &json!("maybe")).is_err());
        assert_eq!(s.set("draw.shapeApply", &json!("auto")), Ok(json!("suggest")));
        assert_eq!(s.str("draw.shapeApply"), "auto");
    }

    #[test]
    fn 확대_시작배율과_공유호환_설정을_검증한다() {
        let mut s = Settings::defaults(Platform::Win);
        assert_eq!(s.get("zoom.startScale"), Some(&json!(1.2)));
        assert!(s.bool("zoom.shareCompat"));
        assert!(s.bool("zoom.shareCompatDefaultV2"));
        for valid in [1.1, 1.2, 1.3, 1.5, 1.8, 2.0, 2.5, 2.9, 3.0] {
            assert!(s.set("zoom.startScale", &json!(valid)).is_ok(), "{valid}");
        }
        // 부동소수점 오차(1.1 + 0.2 = 1.3000000000000003)도 0.1 격자로 정규화
        assert!(s.set("zoom.startScale", &json!(1.1_f64 + 0.2_f64)).is_ok());
        assert_eq!(s.get("zoom.startScale"), Some(&json!(1.3)));
        for invalid in [0.5, 1.0, 1.05, 1.25, 3.1, 10.0] {
            assert!(s.set("zoom.startScale", &json!(invalid)).is_err(), "{invalid}");
        }
        assert!(s.set("zoom.startScale", &json!("1.5")).is_err());
        assert_eq!(s.set("zoom.shareCompat", &json!(false)), Ok(json!(true)));
        assert!(!s.bool("zoom.shareCompat"));
    }

    #[test]
    fn 공유호환_v2_이관은_최초_1회만_승격하고_이후_opt_out과_가져오기를_보존한다() {
        // 1) 구 설정 파일(V2 마커 없음, shareCompat=false) → 기동 이관 시 true로 1회 승격
        let legacy = json!({ "values": { "zoom.shareCompat": false }, "shortcuts": {} });
        let (mut s, _) = Settings::from_data_for(&legacy, Platform::Win, Lang::Ko);
        assert!(!s.bool("zoom.shareCompat"), "from_data_for 자체는 값을 바꾸지 않아야 함");
        assert!(migrate_share_compat_default_v2(&legacy, &mut s, Platform::Win, Lang::Ko));
        assert!(s.bool("zoom.shareCompat"));
        assert!(s.bool("zoom.shareCompatDefaultV2"));

        // 2) 이후 사용자가 명시적으로 false로 끈 뒤 재로드하면 V2 마커로 인해 false 유지
        s.set("zoom.shareCompat", &json!(false)).unwrap();
        let saved = s.to_data();
        let (mut reloaded, _) = Settings::from_data_for(&saved, Platform::Win, Lang::Ko);
        assert!(!migrate_share_compat_default_v2(&saved, &mut reloaded, Platform::Win, Lang::Ko));
        assert!(!reloaded.bool("zoom.shareCompat"));

        // 3) V2 마커가 export/diff에서 격리되는지 확인
        let exported = export_file(&s);
        let vals = exported["settings"]["values"].as_object().unwrap();
        assert!(!vals.contains_key("zoom.shareCompatDefaultV2"));
        let diff = reloaded.diff_user_settings(&Settings::defaults(Platform::Win));
        assert!(diff.iter().all(|c| c.path != "zoom.shareCompatDefaultV2"));
    }

    #[test]
    fn 확대_커서_스타일_검증과_기존_파일_하위호환() {
        let mut s = Settings::defaults(Platform::Win);
        assert_eq!(s.str("zoom.cursorStyle"), "brackets");
        for valid in ["brackets", "ring", "drop", "pill", "pulse"] {
            assert!(s.set("zoom.cursorStyle", &json!(valid)).is_ok(), "{valid}");
            assert_eq!(s.str("zoom.cursorStyle"), valid);
        }
        assert!(s.set("zoom.cursorStyle", &json!("halo")).is_err());
        assert!(s.set("zoom.cursorStyle", &json!("")).is_err());

        // 기존 v3 파일에 zoom.cursorStyle이 없고 삭제된 zoom.follow가 남아 있어도 경고 없이 읽고 기본값으로 채운다
        let (legacy, warnings) = Settings::from_data(
            &json!({ "values": { "zoom.minimap": false, "zoom.follow": "smooth" } }),
            Platform::Win,
        );
        assert!(warnings.is_empty(), "{warnings:?}");
        assert_eq!(legacy.str("zoom.cursorStyle"), "brackets");
        assert!(!legacy.bool("zoom.minimap"));
        assert!(legacy.get("zoom.follow").is_none());
    }

    #[test]
    fn f2_빠른_캡처와_완료_프리뷰_설정_검증과_구버전_하위호환() {
        let mut s = Settings::defaults(Platform::Win);
        assert_eq!(s.str("capture.quickMode"), "screen");
        assert_eq!(s.str("capture.quickResult"), "copy");
        assert_eq!(s.str("capture.quickFolder"), "");
        assert_eq!(s.str("capture.toastDuration"), "5s");

        for mode in ["screen", "active", "pick"] {
            assert!(s.set("capture.quickMode", &json!(mode)).is_ok(), "{mode}");
        }
        assert!(s.set("capture.quickMode", &json!("window")).is_err());

        for res in ["copy", "save", "both"] {
            assert!(s.set("capture.quickResult", &json!(res)).is_ok(), "{res}");
        }
        assert!(s.set("capture.quickResult", &json!("pin")).is_err());

        for dur in ["off", "3s", "5s", "10s", "15s", "stay"] {
            assert!(s.set("capture.toastDuration", &json!(dur)).is_ok(), "{dur}");
        }
        assert!(s.set("capture.toastDuration", &json!("20s")).is_err());
        assert!(s.set("capture.toastDuration", &json!("desktop")).is_err());

        assert!(s.set("capture.quickFolder", &json!("D:\\Captures\\Quick")).is_ok());

        // 구버전 파일에 삭제된 full 단축키가 있고 새 4개 키가 없어도 경고 없이 읽고 기본값으로 채운다
        let (legacy, warnings) = Settings::from_data(
            &json!({
                "values": { "capture.result": "both" },
                "shortcuts": { "full": "Ctrl+F1", "window": "F2" }
            }),
            Platform::Win,
        );
        assert!(warnings.is_empty(), "{warnings:?}");
        assert!(!legacy.shortcuts.contains_key("full"));
        assert_eq!(legacy.shortcut("window"), "F2");
        assert_eq!(legacy.str("capture.quickMode"), "screen");
        assert_eq!(legacy.str("capture.quickResult"), "copy");
        assert_eq!(legacy.str("capture.quickFolder"), "");
        assert_eq!(legacy.str("capture.toastDuration"), "5s");
    }

    #[test]
    fn 범위_밖은_거부하고_이전_값을_돌려준다() {
        let mut s = Settings::defaults(Platform::Win);
        assert!(s.set("draw.width", &json!(31)).is_err());
        assert!(s.set("draw.width", &json!(0)).is_err());
        assert_eq!(s.set("draw.width", &json!(12)), Ok(json!(4)));
        assert_eq!(s.set("draw.startZoom", &json!(2)), Ok(json!(1.75)));
        assert!(s.set("record.fps", &json!(45)).is_err());
        assert!(s.set("general.theme", &json!("pink")).is_err());
        assert_eq!(s.set("nope.key", &json!(1)), Err(SettingError::UnknownKey("nope.key".into())));
        assert!(s.set("output.template", &json!("a/{yyyy}")).is_err());
    }

    #[test]
    fn 찾지_않을_앱_목록_검사() {
        let ok = json!([{ "exe": " hwp.exe ", "mode": "windowOnly", "auto": true }]);
        assert_eq!(validate("capture.excluded", &ok).unwrap()[0]["exe"], "hwp.exe");
        assert!(validate("capture.excluded", &json!([{ "exe": "C:\\a\\hwp.exe", "mode": "exclude" }])).is_err());
        assert!(validate("capture.excluded", &json!([{ "exe": "a.exe", "mode": "exclude" }, { "exe": "A.EXE", "mode": "exclude" }])).is_err());
        let many: Vec<Value> = (0..65).map(|i| json!({ "exe": format!("a{i}.exe"), "mode": "exclude" })).collect();
        assert!(validate("capture.excluded", &Value::Array(many)).is_err());
    }

    #[test]
    fn 읽기는_관대하게_틀린_값은_기본값과_경고() {
        let data = json!({
            "values": { "draw.width": 99, "draw.color": "G", "mystery": true },
            "shortcuts": { "active": "ctrl+alt+f2", "region": "Ctrl+Q+W", "ghost": "F9" }
        });
        let (s, warnings) = Settings::from_data(&data, Platform::Win);
        assert_eq!(s.get("draw.width"), Some(&json!(4)));
        assert_eq!(s.get("draw.color"), Some(&json!("G")));
        assert_eq!(s.shortcut("active"), "Ctrl+Alt+F2");
        assert_eq!(s.shortcut("region"), "F1");
        assert_eq!(warnings.len(), 2, "{warnings:?}");
    }

    #[test]
    fn 중첩된_옛_파일도_읽는다() {
        let file = json!({ "schemaVersion": 2, "settings": { "draw": { "width": 6 }, "detection": { "excluded": [{ "exe": "hwp.exe", "mode": "exclude" }] } } });
        let data = migrate(&file).unwrap();
        let (s, w) = Settings::from_data(&data, Platform::Win);
        assert!(w.is_empty(), "{w:?}");
        assert_eq!(s.get("draw.width"), Some(&json!(6)));
        assert_eq!(s.get("capture.excluded").unwrap()[0]["exe"], "hwp.exe");
    }

    #[test]
    fn 옛_기본_파일_이름_틀은_새_기본값으로() {
        let (s, w) = Settings::from_data(&json!({ "values": { "output.template": "screen-ink_{yyyy}{MM}{dd}_{HH}{mm}{ss}" } }), Platform::Mac);
        assert!(w.is_empty(), "{w:?}");
        assert_eq!(s.str("output.template"), "Shookshok_{yyyy}-{MM}-{dd}_{n}");
        let (s, w) = Settings::from_data(&json!({ "values": { "output.template": "Shookshok_{yyyy}{MM}{dd}_{HH}{mm}{ss}" } }), Platform::Win);
        assert!(w.is_empty(), "{w:?}");
        assert_eq!(s.str("output.template"), "Shookshok_{yyyy}-{MM}-{dd}_{n}");
        // 사용자가 고친 틀은 그대로
        let (s, _) = Settings::from_data(&json!({ "values": { "output.template": "screen-ink_{HH}{mm}" } }), Platform::Mac);
        assert_eq!(s.str("output.template"), "screen-ink_{HH}{mm}");
    }

    #[test]
    fn 저장_구역_왕복과_새_스키마_거부() {
        let mut s = Settings::defaults(Platform::Win);
        s.set("zoom.minimap", &json!(false)).unwrap();
        s.set_shortcut("active", "Ctrl+Alt+F2", Platform::Win).unwrap();
        let file = json!({ "schemaVersion": 3, "sections": { "settings": { "revision": 7, "data": s.to_data() } } });
        let (back, w) = Settings::from_data(&migrate(&file).unwrap(), Platform::Win);
        assert!(w.is_empty());
        assert_eq!(back, s);
        assert_eq!(migrate(&json!({ "schemaVersion": 4, "sections": {} })), Err(LoadError::NewerSchema(4)));
        assert_eq!(migrate(&json!({ "hello": 1 })), Err(LoadError::NotSettings));
    }

    #[test]
    fn 내보낸_파일은_그대로_다시_읽힌다() {
        let mut s = Settings::defaults(Platform::Win);
        s.set("record.micDevice", &json!("{0.0.1.00000000}.{abc}")).unwrap();
        s.set_shortcut("pin", "", Platform::Win).unwrap();
        let (back, w) = Settings::from_data(&migrate(&export_file(&s)).unwrap(), Platform::Win);
        assert!(w.is_empty(), "{w:?}");
        assert_eq!(back, s);
        assert!(validate("record.micDevice", &json!("a\u{0007}")).is_err());
    }

    #[test]
    fn 바뀌는_항목_세기() {
        let a = Settings::defaults(Platform::Win);
        let mut b = a.clone();
        b.set("draw.width", &json!(8)).unwrap();
        b.set_shortcut("pin", "", Platform::Win).unwrap();
        let d = a.diff(&b);
        assert_eq!(d.len(), 2);
        assert_eq!(d[1].path, "shortcuts.pin");
    }

    #[test]
    fn 예외_앱_검증은_os별_규칙을_따르고_영어로도_말한다() {
        // R2-FIX-5: 맥은 앱/번들 이름 허용(.exe 거부), Windows는 .exe 필수
        let mac_ok = json!([{ "exe": " Safari ", "mode": "windowOnly" }, { "exe": "com.apple.Keynote", "mode": "exclude" }]);
        assert_eq!(validate_for("capture.excluded", &mac_ok, Platform::Mac, Lang::Ko).unwrap()[0]["exe"], "Safari");
        let mac_bad = validate_for("capture.excluded", &json!([{ "exe": "hwp.exe", "mode": "exclude" }]), Platform::Mac, Lang::Ko).unwrap_err();
        assert!(mac_bad.message(Lang::Ko).contains("Safari"), "{mac_bad}");
        let mac_bad_en = validate_for("capture.excluded", &json!([{ "exe": "hwp.exe", "mode": "exclude" }]), Platform::Mac, Lang::En).unwrap_err();
        assert!(mac_bad_en.message(Lang::En).contains("e.g. Safari"), "{mac_bad_en}");

        let win_bad = validate_for("capture.excluded", &json!([{ "exe": "Safari", "mode": "exclude" }]), Platform::Win, Lang::En).unwrap_err();
        assert!(win_bad.message(Lang::En).contains("e.g. hwp.exe"), "{win_bad}");
        assert!(validate_for("capture.excluded", &json!([{ "exe": ".exe", "mode": "exclude" }]), Platform::Win, Lang::Ko).is_err());

        // 영어 오류·경고
        assert_eq!(validate_for("draw.width", &json!(99), Platform::Win, Lang::En).unwrap_err().message(Lang::En), "Choose a value between 1 and 30");
        let (_, w_en) = Settings::from_data_for(&json!("bad"), Platform::Win, Lang::En);
        assert_eq!(w_en, vec!["Invalid settings · started with defaults"]);
        assert_eq!(LoadError::NotSettings.message(Lang::En), "Not a Shookshok settings file");
        assert_eq!(LoadError::NewerSchema(4).message(Lang::En), "Read-only: from newer v4");
    }

    #[test]
    fn 기능_키_검증_지문_설정_저장_왕복과_길이_검증() {
        let mut s = Settings::defaults(Platform::Mac);
        assert_eq!(s.str("keyboard.fkeyVerified"), "");
        assert!(s.set("keyboard.fkeyVerified", &json!("mac|fn=1|dev=046d:c548")).is_ok());
        assert_eq!(s.str("keyboard.fkeyVerified"), "mac|fn=1|dev=046d:c548");
        assert!(s.set("keyboard.fkeyVerified", &json!("x".repeat(129))).is_err());
        assert!(s.set("keyboard.fkeyVerified", &json!("bad\nline")).is_err());

        let (back, w) = Settings::from_data(&migrate(&export_file(&s)).unwrap(), Platform::Mac);
        assert!(w.is_empty(), "{w:?}");
        assert_eq!(back.str("keyboard.fkeyVerified"), "mac|fn=1|dev=046d:c548");
    }

    #[test]
    fn 구_핀_기본_단축키_마이그레이션은_충돌과_사용자_변경을_존중한다() {
        // 1) Win/Mac 모두 미사용 구 기본값은 Alt/Option+5·6으로 교체
        let (win, w1) = Settings::from_data(
            &json!({ "shortcuts": { "pin": "Alt+Shift+V", "pinToggle": "Alt+Shift+H" } }),
            Platform::Win,
        );
        assert!(w1.is_empty(), "{w1:?}");
        assert_eq!(win.shortcut("pin"), "Alt+5");
        assert_eq!(win.shortcut("pinToggle"), "Alt+6");

        let (mac, w2) = Settings::from_data(
            &json!({ "shortcuts": { "pin": "Option+Shift+V", "pinToggle": "Option+Shift+H" } }),
            Platform::Mac,
        );
        assert!(w2.is_empty(), "{w2:?}");
        assert_eq!(mac.shortcut("pin"), "Option+5");
        assert_eq!(mac.shortcut("pinToggle"), "Option+6");

        // 2) 커스텀 값("F3")과 명시적 비움("")은 건드리지 않는다
        let (custom, _) = Settings::from_data(
            &json!({ "shortcuts": { "pin": "F3", "pinToggle": "" } }),
            Platform::Win,
        );
        assert_eq!(custom.shortcut("pin"), "F3");
        assert_eq!(custom.shortcut("pinToggle"), "");

        // 3) 다른 슬롯이 이미 Option+5를 점유 중이면 pin의 구 기본값("Option+Shift+V")을 보존하고,
        //    충돌하지 않는 pinToggle("Option+Shift+H")만 "Option+6"으로 교체한다.
        let (conflict, _) = Settings::from_data(
            &json!({ "shortcuts": { "draw": "Option+5", "pin": "Option+Shift+V", "pinToggle": "Option+Shift+H" } }),
            Platform::Mac,
        );
        assert_eq!(conflict.shortcut("draw"), "Option+5");
        assert_eq!(conflict.shortcut("pin"), "Option+Shift+V");
        assert_eq!(conflict.shortcut("pinToggle"), "Option+6");
    }

    #[test]
    fn 빠른저장의_구_기본키는_다른이름저장에_넘기고_사용자_변경은_존중한다() {
        // 1) 새 칸이 없던 옛 설정 + 빠른 저장이 구 기본값 그대로 → 빠른 저장은 Ctrl+Alt+S, 다른 이름으로 저장이 Ctrl+Shift+S
        let (win, w1) = Settings::from_data(&json!({ "shortcuts": { "c-save": "Ctrl+S", "c-quick": "Ctrl+Shift+S" } }), Platform::Win);
        assert!(w1.is_empty(), "{w1:?}");
        assert_eq!(win.shortcut("c-save"), "Ctrl+S");
        assert_eq!(win.shortcut("c-quick"), "Ctrl+Alt+S");
        assert_eq!(win.shortcut("c-saveAs"), "Ctrl+Shift+S");
        let (mac, _) = Settings::from_data(&json!({ "shortcuts": { "c-save": "Cmd+S", "c-quick": "Shift+Cmd+S" } }), Platform::Mac);
        assert_eq!(mac.shortcut("c-quick"), "Option+Cmd+S");
        assert_eq!(mac.shortcut("c-saveAs"), "Shift+Cmd+S");

        // 2) 빠른 저장을 직접 바꿨거나 비웠으면 그대로, 다른 이름으로 저장은 기본값
        let (custom, _) = Settings::from_data(&json!({ "shortcuts": { "c-quick": "Ctrl+Q" } }), Platform::Win);
        assert_eq!(custom.shortcut("c-quick"), "Ctrl+Q");
        assert_eq!(custom.shortcut("c-saveAs"), "Ctrl+Shift+S");
        let (cleared, _) = Settings::from_data(&json!({ "shortcuts": { "c-quick": "" } }), Platform::Win);
        assert_eq!(cleared.shortcut("c-quick"), "");
        assert_eq!(cleared.shortcut("c-saveAs"), "Ctrl+Shift+S");

        // 3) 다른 칸이 Ctrl+Alt+S를 이미 쓰면 빠른 저장은 구 기본값을 지키고 다른 이름으로 저장은 비운다(막힘 없음)
        let (busy, _) = Settings::from_data(&json!({ "shortcuts": { "c-full": "Ctrl+Alt+S", "c-quick": "Ctrl+Shift+S" } }), Platform::Win);
        assert_eq!(busy.shortcut("c-quick"), "Ctrl+Shift+S");
        assert_eq!(busy.shortcut("c-saveAs"), "");

        // 4) 새로 설치 = 새 기본값
        let fresh = Settings::defaults(Platform::Win);
        assert_eq!((fresh.shortcut("c-saveAs"), fresh.shortcut("c-quick")), ("Ctrl+Shift+S", "Ctrl+Alt+S"));
    }

    #[test]
    fn 칠판_템플릿_설정_5종_검증_및_recent_중복_4개_상한() {
        let mut s = Settings::defaults(Platform::Win);
        assert_eq!(s.str("board.defaultTemplate"), "white-dot");
        assert!(s.bool("board.autoInkColor"));
        assert_eq!(s.get("board.recentTemplates"), Some(&json!([])));
        assert_eq!(s.str("board.lastLightTemplate"), "white-dot");
        assert_eq!(s.str("board.lastDarkTemplate"), "black-slate");

        assert!(s.set("board.defaultTemplate", &json!("green-chalk")).is_ok());
        assert!(s.set("board.defaultTemplate", &json!("blue-grid")).is_err());
        assert!(s.set("board.lastLightTemplate", &json!("black-slate")).is_err());
        assert!(s.set("board.lastDarkTemplate", &json!("white-dot")).is_err());

        s.set(
            "board.recentTemplates",
            &json!(["green-chalk", "paper-grid", "green-chalk", "blue-dot", "white-frame", "paper-ruled"]),
        )
        .unwrap();
        assert_eq!(s.get("board.recentTemplates"), Some(&json!(["green-chalk", "paper-grid", "blue-dot", "white-frame"])));
        assert!(s.set("board.recentTemplates", &json!(["white-dot", "invalid-id"])).is_err());
        assert!(s.set("board.recentTemplates", &json!("white-dot")).is_err());
    }

    #[test]
    fn 타이머_설정_경계와_음원_허용_목록() {
        let mut s = Settings::defaults(Platform::Win);
        assert_eq!(s.str("timer.defaultFace"), "aperture");
        assert_eq!(s.get("timer.defaultDurationSec"), Some(&json!(300)));
        assert_eq!(s.get("timer.warningDurationSec"), Some(&json!(5)));

        assert!(s.set_for("timer.defaultFace", &json!("swiss"), Platform::Win, Lang::Ko).is_ok());
        assert!(s.set_for("timer.defaultFace", &json!("matrix"), Platform::Win, Lang::Ko).is_err());
        assert!(s.set_for("timer.tickSound", &json!("flip-clack"), Platform::Win, Lang::Ko).is_ok());
        assert!(s.set_for("timer.tickSound", &json!("unknown-sound"), Platform::Win, Lang::Ko).is_err());
        assert!(s.set_for("timer.titleScale", &json!(160), Platform::Win, Lang::Ko).is_ok());
        assert!(s.set_for("timer.titleScale", &json!(180), Platform::Win, Lang::Ko).is_err());
        assert!(s.set_for("timer.noteScale", &json!(180), Platform::Win, Lang::Ko).is_ok());
        assert!(s.set_for("timer.warningDurationSec", &json!(0), Platform::Win, Lang::Ko).is_ok());
        assert!(s.set_for("timer.warningDurationSec", &json!(15), Platform::Win, Lang::Ko).is_err());
    }

    #[test]
    fn 클립보드_붙이기_7종_테마_설정_검증_및_내보내기_왕복() {
        let mut s = Settings::defaults(Platform::Mac);
        assert_eq!(s.str("pin.themeMode"), "single");
        assert_eq!(s.str("pin.theme"), "frosted-tahoe");
        assert_eq!(s.str("pin.imageFrame"), "auto");
        assert_eq!(
            s.get("pin.mixPool"),
            Some(&json!(["frosted-tahoe", "butter-note", "sage-botanical", "lavender-mist"]))
        );
        assert_eq!(
            s.get("pin.kindThemes"),
            Some(&json!({ "text": "butter-note", "image": "studio-window", "color": "frosted-tahoe" }))
        );

        // 제외된 3종(graphite-paper·ink-editorial·mono-terminal)과 빈 mixPool은 거부
        assert!(s.set("pin.theme", &json!("graphite-paper")).is_err());
        assert!(s.set("pin.mixPool", &json!([])).is_err());
        assert!(s.set("pin.mixPool", &json!(["frosted-tahoe", "mono-terminal"])).is_err());
        assert!(s.set("pin.kindThemes", &json!({ "text": "butter-note", "image": "ink-editorial", "color": "frosted-tahoe" })).is_err());
        assert!(s.set("pin.kindThemes", &json!({ "text": "butter-note", "image": "studio-window" })).is_err());

        // 중복 제거 & 정상 변경
        s.set("pin.themeMode", &json!("mix-random")).unwrap();
        s.set("pin.mixPool", &json!(["lavender-mist", "obsidian-glass", "lavender-mist"])).unwrap();
        assert_eq!(s.get("pin.mixPool"), Some(&json!(["lavender-mist", "obsidian-glass"])));
        s.set("pin.kindThemes", &json!({ "text": "mist-slate", "image": "sage-botanical", "color": "obsidian-glass" })).unwrap();
        s.set("pin.imageFrame", &json!("theme")).unwrap();

        // flatten() & 내보내기/가져오기 시 kindThemes 중첩 객체가 쪼개지지 않고 단일 리프로 보존
        let (back, w) = Settings::from_data(&migrate(&export_file(&s)).unwrap(), Platform::Mac);
        assert!(w.is_empty(), "{w:?}");
        assert_eq!(back.str("pin.themeMode"), "mix-random");
        assert_eq!(back.get("pin.mixPool"), Some(&json!(["lavender-mist", "obsidian-glass"])));
        assert_eq!(
            back.get("pin.kindThemes"),
            Some(&json!({ "text": "mist-slate", "image": "sage-botanical", "color": "obsidian-glass" }))
        );
        assert_eq!(back.str("pin.imageFrame"), "theme");

        // 중첩 형식 파일({ "pin": { "theme": "butter-note", "kindThemes": { ... } } })도 찢어지지 않고 로드
        let nested = json!({
            "pin": {
                "theme": "butter-note",
                "kindThemes": { "text": "obsidian-glass", "image": "mist-slate", "color": "lavender-mist" }
            }
        });
        let (loaded, w2) = Settings::from_data(&nested, Platform::Win);
        assert!(w2.is_empty(), "{w2:?}");
        assert_eq!(loaded.str("pin.theme"), "butter-note");
        assert_eq!(
            loaded.get("pin.kindThemes"),
            Some(&json!({ "text": "obsidian-glass", "image": "mist-slate", "color": "lavender-mist" }))
        );
    }

    #[test]
    fn 출력_화질_녹화_설정_하위호환과_토큰_검증() {
        // 구버전 v3 설정(신규 6키 누락)을 읽으면 경고 0건 + 안전한 기본값 채움
        let old = json!({
            "values": { "output.template": "custom_{yyyy}", "record.fps": 60 },
            "shortcuts": {}
        });
        let (s, w) = Settings::from_data(&old, Platform::Win);
        assert!(w.is_empty(), "{w:?}");
        assert_eq!(s.str("output.format"), "png");
        assert_eq!(s.str("output.quality"), "balanced");
        assert_eq!(s.str("output.scaleMode"), "native");
        assert!(!s.bool("output.dateSubfolder"));
        assert_eq!(s.str("record.quality"), "standard");
        assert_eq!(s.str("record.maxResolution"), "original");

        // 유효/비유효 값 검증
        assert!(validate("output.format", &json!("jpg")).is_ok());
        assert!(validate("output.format", &json!("webp")).is_ok());
        assert!(validate("output.format", &json!("avif")).is_err());
        assert!(validate("output.quality", &json!("sharp")).is_ok());
        assert!(validate("output.scaleMode", &json!("logical1x")).is_ok());
        assert!(validate("record.quality", &json!("high")).is_ok());
        assert!(validate("record.maxResolution", &json!("1080p")).is_ok());
        assert!(validate("record.maxResolution", &json!("4k")).is_err());
    }

    #[test]
    fn 캡처별_이미지_파일_저장_설정_기본값과_검증() {
        // 이 키들이 없는 이전 설정 파일 = 기본값(끔·빈 값)으로 채우고 경고 없음
        let (s, w) = Settings::from_data(&json!({ "values": { "output.format": "jpg" }, "shortcuts": {} }), Platform::Win);
        assert!(w.is_empty(), "{w:?}");
        for custom in ["capture.outputCustom", "capture.quickOutputCustom"] {
            assert!(!s.bool(custom), "{custom}");
        }
        for key in ["capture.format", "capture.quality", "capture.scaleMode", "capture.quickFormat", "capture.quickQuality", "capture.quickScaleMode"] {
            assert_eq!(s.str(key), "", "{key}");
            assert!(validate(key, &json!("")).is_ok(), "{key}: 빈 값 = 기본값과 같음");
        }
        assert!(validate("capture.outputCustom", &json!(true)).is_ok());
        assert!(validate("capture.outputCustom", &json!("on")).is_err());
        assert!(validate("capture.format", &json!("webp")).is_ok());
        assert!(validate("capture.quickFormat", &json!("avif")).is_err());
        assert!(validate("capture.quality", &json!("compact")).is_ok());
        assert!(validate("capture.quickQuality", &json!("best")).is_err());
        assert!(validate("capture.scaleMode", &json!("max1920")).is_ok());
        assert!(validate("capture.quickScaleMode", &json!("quarter")).is_err());

        // 잘못된 값이 든 파일은 기본값(빈 값)으로 고쳐 읽는다
        let (fixed, _) = Settings::from_data(&json!({ "values": { "capture.quickFormat": "gif", "capture.outputCustom": "yes" } }), Platform::Win);
        assert_eq!(fixed.str("capture.quickFormat"), "");
        assert!(!fixed.bool("capture.outputCustom"));
    }

    #[test]
    fn general_글자크기_설정은_하위호환과_유효값만_허용한다() {
        let old = json!({ "values": { "general.theme": "light" }, "shortcuts": {} });
        let (s, w) = Settings::from_data(&old, Platform::Mac);
        assert!(w.is_empty(), "{w:?}");
        assert_eq!(s.str("general.textScale"), "normal");
        assert_eq!(validate("general.textScale", &json!("large")).unwrap(), json!("large"));
        assert!(validate("general.textScale", &json!("huge")).is_err());
    }

    #[test]
    fn 내보내기와_diff와_보존은_내부_업데이트_운영_키를_격리한다() {
        let mut cur = Settings::defaults(Platform::Win);
        cur.set("update.snooze", &json!("2026-12-01")).unwrap();
        cur.set("update.lastCheckAt", &json!("1796000000")).unwrap();
        cur.set("update.lastReleaseSeq", &json!(42)).unwrap();
        cur.set("update.inflight", &json!(r#"{"from":"1.0.0","to":"1.0.1"}"#)).unwrap();
        cur.set("update.coexistenceNotified", &json!(true)).unwrap();
        cur.set("update.auto", &json!(false)).unwrap();

        let exported = export_file(&cur);
        let vals = exported["settings"]["values"].as_object().unwrap();
        assert_eq!(vals.get("update.auto"), Some(&json!(false)));
        for key in INTERNAL_RUNTIME_KEYS {
            assert!(!vals.contains_key(*key), "내부 키 {key}가 내보내기에 포함됨");
        }

        let mut imported = Settings::defaults(Platform::Win);
        imported.set("draw.width", &json!(10)).unwrap();
        let diff = cur.diff_user_settings(&imported);
        assert!(diff.iter().all(|c| !is_internal_runtime_key(&c.path)));
        assert!(diff.iter().any(|c| c.path == "update.auto"));
        assert!(diff.iter().any(|c| c.path == "draw.width"));

        imported.preserve_internal_runtime_from(&cur);
        assert_eq!(imported.get("update.lastReleaseSeq"), Some(&json!(42)));
        assert_eq!(imported.str("update.snooze"), "2026-12-01");
        assert!(imported.str("update.inflight").contains("1.0.1"));
        assert!(imported.bool("update.coexistenceNotified"));
        assert!(imported.bool("update.auto"));
    }

    #[test]
    fn 확대_텍스트_선명도_보정_기본값과_하위호환_검증() {
        let old = json!({ "values": { "zoom.startScale": 1.5 }, "shortcuts": {} });
        let (s, w) = Settings::from_data(&old, Platform::Win);
        assert!(w.is_empty(), "{w:?}");
        assert!(s.bool("zoom.crispText"));
        assert_eq!(validate("zoom.crispText", &json!(false)).unwrap(), json!(false));
        assert!(validate("zoom.crispText", &json!("crisp")).is_err());
    }

    #[test]
    fn 온보딩_내부_키는_내보내기_diff_가져오기에서_격리되고_보존된다() {
        let mut cur = Settings::defaults(Platform::Win);
        assert_eq!(cur.str("onboarding.state"), "legacy");
        assert_eq!(cur.get("onboarding.attempts"), Some(&json!(0)));
        cur.set("onboarding.state", &json!("completed")).unwrap();
        cur.set("onboarding.attempts", &json!(2)).unwrap();
        cur.set("onboarding.done", &json!(true)).unwrap();
        cur.set("onboarding.step", &json!(5)).unwrap();
        cur.set("onboarding.completedAtVersion", &json!("1.6.0")).unwrap();
        cur.set("onboarding.resumeOnceStep", &json!(3)).unwrap();

        let exported = export_file(&cur);
        let vals = exported["settings"]["values"].as_object().unwrap();
        for key in [
            "onboarding.state",
            "onboarding.attempts",
            "onboarding.done",
            "onboarding.step",
            "onboarding.completedAtVersion",
            "onboarding.resumeOnceStep",
        ] {
            assert!(!vals.contains_key(key), "온보딩 키 {key}가 내보내기에 포함됨");
        }

        let imported = Settings::defaults(Platform::Win);
        let diff = cur.diff_user_settings(&imported);
        assert!(diff.iter().all(|c| !c.path.starts_with("onboarding.")));

        let mut next = imported.clone();
        next.preserve_internal_runtime_from(&cur);
        assert_eq!(next.str("onboarding.state"), "completed");
        assert_eq!(next.get("onboarding.attempts"), Some(&json!(2)));
        assert!(next.bool("onboarding.done"));
        assert_eq!(next.get("onboarding.step"), Some(&json!(5)));
        assert_eq!(next.str("onboarding.completedAtVersion"), "1.6.0");
        assert_eq!(next.get("onboarding.resumeOnceStep"), Some(&json!(3)));

        assert!(validate("onboarding.state", &json!("pending")).is_ok());
        assert!(validate("onboarding.state", &json!("unknown_future")).is_err());
        assert!(validate("onboarding.attempts", &json!(3)).is_ok());
        assert!(validate("onboarding.attempts", &json!(11)).is_err());
        assert!(validate("onboarding.step", &json!(5)).is_ok());
        assert!(validate("onboarding.step", &json!(6)).is_err());
        assert!(validate("onboarding.resumeOnceStep", &json!(-1)).is_ok());
        assert!(validate("onboarding.resumeOnceStep", &json!(5)).is_ok());
        assert!(validate("onboarding.resumeOnceStep", &json!(-2)).is_err());

        // 원본 키 검사 및 미래 상태 다운그레이드 무경고 보존
        assert_eq!(inspect_raw_onboarding_state(&json!({ "values": {} })), RawOnboardingState::Missing);
        assert_eq!(
            inspect_raw_onboarding_state(&json!({ "values": { "onboarding.state": "pending" } })),
            RawOnboardingState::Known("pending")
        );
        assert_eq!(
            inspect_raw_onboarding_state(&json!({ "onboarding": { "state": "v2_guided" } })),
            RawOnboardingState::Unknown("v2_guided".into())
        );
        assert_eq!(
            inspect_raw_onboarding_state(&json!({ "values": { "onboarding.state": 123 } })),
            RawOnboardingState::Invalid
        );

        let future = json!({ "values": { "onboarding.state": "v2_guided" } });
        let (downgraded, w_future) = Settings::from_data(&future, Platform::Win);
        assert!(w_future.is_empty(), "{w_future:?}");
        assert_eq!(downgraded.str("onboarding.state"), "v2_guided");

        let invalid_state = json!({ "values": { "onboarding.state": 42 } });
        let (repaired_state, w_invalid) = Settings::from_data(&invalid_state, Platform::Win);
        assert!(w_invalid.is_empty(), "{w_invalid:?}");
        assert_eq!(repaired_state.str("onboarding.state"), "legacy");
    }

    #[test]
    fn 고정영역과_저장배율_새_설정은_내보내기_가져오기_구버전_호환을_유지한다() {
        let mut s = Settings::defaults(Platform::Win);
        assert_eq!(s.get("capture.fixedWidth"), Some(&json!(640)));
        assert_eq!(s.get("capture.fixedHeight"), Some(&json!(480)));
        assert_eq!(s.str("output.scaleMode"), "native");

        assert!(s.set("capture.fixedWidth", &json!(1)).is_ok());
        assert!(s.set("capture.fixedWidth", &json!(8192)).is_ok());
        assert!(s.set("capture.fixedWidth", &json!(0)).is_err());
        assert!(s.set("capture.fixedHeight", &json!(8193)).is_err());
        for mode in ["native", "logical1x", "half", "max1920"] {
            assert!(s.set("output.scaleMode", &json!(mode)).is_ok(), "{mode}");
        }
        assert!(s.set("output.scaleMode", &json!("quarter")).is_err());

        // 내보내기 → 마이그레이션 → 가져오기 왕복 보존
        s.set("capture.fixedWidth", &json!(1280)).unwrap();
        s.set("capture.fixedHeight", &json!(720)).unwrap();
        s.set("output.scaleMode", &json!("max1920")).unwrap();
        let exported = export_file(&s);
        let data = migrate(&exported).unwrap();
        let (reimported, warnings) = Settings::from_data(&data, Platform::Win);
        assert!(warnings.is_empty(), "{warnings:?}");
        assert_eq!(reimported.get("capture.fixedWidth"), Some(&json!(1280)));
        assert_eq!(reimported.get("capture.fixedHeight"), Some(&json!(720)));
        assert_eq!(reimported.str("output.scaleMode"), "max1920");

        // 구버전 설정(새 키 없음) → 기본값 유지
        let legacy = json!({ "schemaVersion": 3, "settings": { "values": { "output.format": "png" }, "shortcuts": {} } });
        let (from_legacy, warnings) = Settings::from_data(&migrate(&legacy).unwrap(), Platform::Mac);
        assert!(warnings.is_empty(), "{warnings:?}");
        assert_eq!(from_legacy.get("capture.fixedWidth"), Some(&json!(640)));
        assert_eq!(from_legacy.get("capture.fixedHeight"), Some(&json!(480)));
        assert_eq!(from_legacy.str("output.scaleMode"), "native");

        // 잘못된 값 포함 시 경고와 함께 기본값 폴백
        let broken = json!({ "values": { "capture.fixedWidth": 0, "output.scaleMode": "invalid" } });
        let (repaired, warnings) = Settings::from_data(&broken, Platform::Win);
        assert_eq!(warnings.len(), 2);
        assert_eq!(repaired.get("capture.fixedWidth"), Some(&json!(640)));
        assert_eq!(repaired.str("output.scaleMode"), "native");
    }

    #[test]
    fn 버전0_오버플로_비객체_중복단축키_가져오기_검증() {
        // 1) schemaVersion: 0 및 2^32 (as u32 절삭 시 0으로 우회되던 버그) 거부
        assert_eq!(
            migrate(&json!({ "schemaVersion": 0, "settings": { "values": {} } })),
            Err(LoadError::NotSettings)
        );
        assert_eq!(
            migrate(&json!({ "schemaVersion": 1u64 << 32, "settings": { "values": {} } })),
            Err(LoadError::NewerSchema(u32::MAX))
        );

        // 2) 비객체 settings/values/shortcuts 거부
        assert_eq!(
            migrate(&json!({ "schemaVersion": 3, "settings": null })),
            Err(LoadError::NotSettings)
        );
        assert_eq!(
            migrate(&json!({ "schemaVersion": 3, "settings": { "values": null } })),
            Err(LoadError::NotSettings)
        );
        assert_eq!(
            migrate(&json!({ "schemaVersion": 3, "settings": { "values": [] } })),
            Err(LoadError::NotSettings)
        );
        assert_eq!(
            migrate(&json!({ "schemaVersion": 3, "settings": { "values": {}, "shortcuts": [] } })),
            Err(LoadError::NotSettings)
        );

        // 3) from_data_for 직접 호출 시에도 비객체 values/shortcuts·중복 전역 키·단일문자 전역 키·비문자열 슬롯을 경계 방어
        let (s_bad_types, w_bad_types) = Settings::from_data(&json!({ "values": [], "shortcuts": [] }), Platform::Win);
        assert!(!w_bad_types.is_empty());
        assert_eq!(s_bad_types.shortcut("region"), Settings::defaults(Platform::Win).shortcut("region"));

        let (s_dup, w_dup) = Settings::from_import_data_for(
            &json!({
                "values": {},
                "shortcuts": {
                    "region": "F1",
                    "window": "F1",
                    "fixed": "A",
                    "freehand": 123
                }
            }),
            Platform::Win,
            Lang::Ko,
        );
        // 중복 전역 키("F1")와 단일문자 전역 키("A"), 비문자열(123)은 경고를 남기고 안전하게 대체되어야 한다.
        assert!(!w_dup.is_empty(), "{w_dup:?}");
        assert_eq!(s_dup.shortcut("region"), "F1");
        assert_ne!(s_dup.shortcut("window"), "F1");
        assert_ne!(s_dup.shortcut("fixed"), "A");

        // 4) 시작 로드(`from_data`)는 겹친 예전 사용자 키를 기본값으로 바꾸지 않고 보존한다
        let (s_keep, _) = Settings::from_data(
            &json!({ "values": {}, "shortcuts": { "region": "F1", "window": "F1", "freehand": 123 } }),
            Platform::Win,
        );
        assert_eq!(s_keep.shortcut("region"), "F1");
        assert_eq!(s_keep.shortcut("window"), "F1");

        // 5) 깨진 설정 구역 모양 판정
        assert!(settings_section_malformed(&json!({ "sections": { "settings": { "data": { "values": [] } } } })));
        assert!(settings_section_malformed(&json!({ "sections": { "settings": { "data": null } } })));
        assert!(settings_section_malformed(&json!({ "sections": { "settings": { "data": { "values": {}, "shortcuts": "x" } } } })));
        assert!(!settings_section_malformed(&json!({ "sections": { "settings": { "data": { "values": {}, "shortcuts": {} } } } })));
        assert!(!settings_section_malformed(&json!({ "sections": { "history": { "data": {} } } })));
    }

    /// 1판 앱이 쓴 설정 파일(옛 기본값 그대로, 2판 질문 마커 없음).
    fn v1_file(p: Platform) -> Value {
        let mut s = Settings::defaults(p);
        for &(id, plat, old) in SHORTCUT_DEFAULTS_V1 {
            if plat == p {
                s.shortcuts.insert(id.to_string(), old.to_string());
            }
        }
        let mut data = s.to_data();
        data["values"].as_object_mut().unwrap().remove(DEFAULTS_V2_NOTICE_KEY);
        data
    }

    #[test]
    fn 기본_단축키_2판은_새_설치에만_쓰고_기존_사용자는_값을_지킨_채_한_번만_묻는다() {
        // 1) 새 설치 = 새 기본값, 물을 것 없음
        let win = Settings::defaults(Platform::Win);
        for (id, want) in [
            ("draw", "Ctrl+1"),
            ("zoom", "Ctrl+2"),
            ("timer", "Ctrl+3"),
            ("board", "Ctrl+4"),
            ("topmost", "Alt+1"),
            ("clipboardVault", "Alt+2"),
            ("pin", "Alt+3"),
            ("pinToggle", "Alt+4"),
        ] {
            assert_eq!(win.shortcut(id), want, "{id}");
        }
        let mac = Settings::defaults(Platform::Mac);
        for (id, want) in [
            ("draw", "Ctrl+1"),
            ("zoom", "Ctrl+2"),
            ("timer", "Ctrl+3"),
            ("board", "Ctrl+4"),
            ("clipboardVault", "Option+2"),
            ("pin", "Option+3"),
            ("pinToggle", "Option+4"),
        ] {
            assert_eq!(mac.shortcut(id), want, "{id}");
        }
        assert_eq!(win.str(DEFAULTS_V2_NOTICE_KEY), "none");
        assert!(defaults_v2_changes(&win, Platform::Win).is_empty());
        assert!(defaults_v2_changes(&mac, Platform::Mac).is_empty());

        // 2) 1판 파일 → 업데이트만으로는 키가 그대로, 질문 대기. 읽기 전용이면 묻지 않는다
        for p in [Platform::Win, Platform::Mac] {
            let raw = v1_file(p);
            let (mut s, warnings) = Settings::from_data_for(&raw, p, Lang::Ko);
            assert!(warnings.is_empty(), "{warnings:?}");
            for &(id, plat, old) in SHORTCUT_DEFAULTS_V1 {
                if plat == p {
                    assert_eq!(s.shortcut(id), old, "{p:?} {id}");
                }
            }
            assert!(init_defaults_v2_notice(&raw, &mut s, p, false, Lang::Ko));
            assert_eq!(s.str(DEFAULTS_V2_NOTICE_KEY), "pending");
            let expected = SHORTCUT_DEFAULTS_V1.iter().filter(|e| e.1 == p).count();
            assert_eq!(defaults_v2_changes(&s, p).len(), expected);
            for (id, old, new) in defaults_v2_changes(&s, p) {
                assert_eq!(new, catalog().default_combo(id, p), "{id}");
                assert_ne!(new, old);
            }
            let (mut s_ro, _) = Settings::from_data_for(&raw, p, Lang::Ko);
            assert!(!init_defaults_v2_notice(&raw, &mut s_ro, p, true, Lang::Ko));
            assert_eq!(s_ro.str(DEFAULTS_V2_NOTICE_KEY), "none");
        }

        // 3) 직접 바꾼 칸은 질문에서 빠지고, 모두 직접 바꿨으면 묻지 않는다
        let mut one_custom = v1_file(Platform::Win);
        one_custom["shortcuts"]["draw"] = json!("Alt+Shift+Q");
        let (mut s1, _) = Settings::from_data_for(&one_custom, Platform::Win, Lang::Ko);
        assert!(init_defaults_v2_notice(&one_custom, &mut s1, Platform::Win, false, Lang::Ko));
        let ids: Vec<&str> = defaults_v2_changes(&s1, Platform::Win).into_iter().map(|c| c.0).collect();
        assert!(!ids.contains(&"draw"));
        assert_eq!(ids.len(), 7);
        assert_eq!(s1.shortcut("draw"), "Alt+Shift+Q");

        let mut all_custom = v1_file(Platform::Win);
        for (i, &(id, _, _)) in SHORTCUT_DEFAULTS_V1.iter().filter(|e| e.1 == Platform::Win).enumerate() {
            all_custom["shortcuts"][id] = json!(format!("F{}", 13 + i));
        }
        let (mut s_all, _) = Settings::from_data_for(&all_custom, Platform::Win, Lang::Ko);
        assert!(!init_defaults_v2_notice(&all_custom, &mut s_all, Platform::Win, false, Lang::Ko));
        assert_eq!(s_all.str(DEFAULTS_V2_NOTICE_KEY), "none");

        // 4) 이미 답했거나 마커가 있는 파일은 다시 묻지 않고 마커를 지킨다
        for state in ["none", "asked", "kept", "switched"] {
            let mut marked = v1_file(Platform::Win);
            marked["values"][DEFAULTS_V2_NOTICE_KEY] = json!(state);
            let (mut s_m, _) = Settings::from_data_for(&marked, Platform::Win, Lang::Ko);
            assert!(!init_defaults_v2_notice(&marked, &mut s_m, Platform::Win, false, Lang::Ko));
            assert_eq!(s_m.str(DEFAULTS_V2_NOTICE_KEY), state);
            assert_eq!(s_m.shortcut("draw"), "Alt+1", "답한 뒤에도 키는 파일 그대로");
        }

        // 5) 1판 파일에 칸이 빠졌으면(보관함이 없던 판) 1판 키로 채워 업데이트만으로 바뀌지 않게 한다.
        //    2판 파일에서 빠진 칸은 새 기본값.
        let mut no_vault = v1_file(Platform::Win);
        no_vault["shortcuts"].as_object_mut().unwrap().remove("clipboardVault");
        let (s_nv, _) = Settings::from_data_for(&no_vault, Platform::Win, Lang::Ko);
        assert_eq!(s_nv.shortcut("clipboardVault"), "Alt+V");
        let mut v2_missing = Settings::defaults(Platform::Win).to_data();
        v2_missing["shortcuts"].as_object_mut().unwrap().remove("clipboardVault");
        let (s_v2m, _) = Settings::from_data_for(&v2_missing, Platform::Win, Lang::Ko);
        assert_eq!(s_v2m.shortcut("clipboardVault"), "Alt+2");

        // 6) 아주 옛 붙이기 키(Alt+Shift+V)는 1판 키로 옮긴 뒤 질문 대상. 2판 파일에서 사용자가 고른 같은 키는 그대로
        let mut old_pin = v1_file(Platform::Win);
        old_pin["shortcuts"]["pin"] = json!("Alt+Shift+V");
        let (s_op, _) = Settings::from_data_for(&old_pin, Platform::Win, Lang::Ko);
        assert_eq!(s_op.shortcut("pin"), "Alt+5");
        assert!(defaults_v2_changes(&s_op, Platform::Win).iter().any(|c| c.0 == "pin"));
        let mut v2_pin = Settings::defaults(Platform::Win).to_data();
        v2_pin["shortcuts"]["pin"] = json!("Alt+Shift+V");
        let (s_v2p, _) = Settings::from_data_for(&v2_pin, Platform::Win, Lang::Ko);
        assert_eq!(s_v2p.shortcut("pin"), "Alt+Shift+V");

        // 7) 마커는 내보내기·설정 비교에서 빠지고 내부 키로 보존된다
        let raw = v1_file(Platform::Win);
        let (mut s_x, _) = Settings::from_data_for(&raw, Platform::Win, Lang::Ko);
        init_defaults_v2_notice(&raw, &mut s_x, Platform::Win, false, Lang::Ko);
        let exported = export_file(&s_x);
        assert!(!exported["settings"]["values"].as_object().unwrap().contains_key(DEFAULTS_V2_NOTICE_KEY));
        assert!(s_x.diff_user_settings(&Settings::defaults(Platform::Win)).iter().all(|c| c.path != DEFAULTS_V2_NOTICE_KEY));
        let mut target = Settings::defaults(Platform::Win);
        target.preserve_internal_runtime_from(&s_x);
        assert_eq!(target.str(DEFAULTS_V2_NOTICE_KEY), "pending");
    }

    #[test]
    fn windows_빠른캡처_1회안내_판정과_마커_격리를_검증한다() {
        // 1) 구 설정 파일(Windows, window == "F2", 마커 없음, !readonly) → pending 진입
        let old_f2 = json!({ "values": {}, "shortcuts": { "window": "F2" } });
        let (mut s_old, _) = Settings::from_data_for(&old_f2, Platform::Win, Lang::Ko);
        assert_eq!(s_old.str("keyboard.windowKeyNotice"), "none", "from_data_for만으로는 기본값 none");
        assert!(init_window_key_notice(&old_f2, &mut s_old, Platform::Win, false, Lang::Ko));
        assert_eq!(s_old.str("keyboard.windowKeyNotice"), "pending");

        // 2) readonly / macOS / 커스텀 키 / 빈 키 → none 유지
        let (mut s_ro, _) = Settings::from_data_for(&old_f2, Platform::Win, Lang::Ko);
        assert!(!init_window_key_notice(&old_f2, &mut s_ro, Platform::Win, true, Lang::Ko));
        assert_eq!(s_ro.str("keyboard.windowKeyNotice"), "none");

        let (mut s_mac, _) = Settings::from_data_for(&old_f2, Platform::Mac, Lang::Ko);
        assert!(!init_window_key_notice(&old_f2, &mut s_mac, Platform::Mac, false, Lang::Ko));
        assert_eq!(s_mac.str("keyboard.windowKeyNotice"), "none");

        for custom in ["Alt+W", ""] {
            let raw = json!({ "values": {}, "shortcuts": { "window": custom } });
            let (mut s_c, _) = Settings::from_data_for(&raw, Platform::Win, Lang::Ko);
            assert!(!init_window_key_notice(&raw, &mut s_c, Platform::Win, false, Lang::Ko));
            assert_eq!(s_c.str("keyboard.windowKeyNotice"), "none");
        }

        // 3) 구 파일이라도 window 슬롯이 빠져 있었거나 shortcuts 객체가 없으면 새 기본값(Ctrl+F1)이 채워져 대상 아님
        let no_window = json!({ "values": {}, "shortcuts": { "region": "F1" } });
        let (mut s_nw, _) = Settings::from_data_for(&no_window, Platform::Win, Lang::Ko);
        assert_eq!(s_nw.shortcut("window"), "Ctrl+F1");
        assert!(!init_window_key_notice(&no_window, &mut s_nw, Platform::Win, false, Lang::Ko));
        assert_eq!(s_nw.str("keyboard.windowKeyNotice"), "none");

        // 4) 이미 마커가 있는 파일(예: 신규 설치 후 사용자가 직접 F2로 바꾼 뒤 재기동) → 마커 보존
        for state in ["none", "asked", "kept", "switched"] {
            let marked = json!({
                "values": { "keyboard.windowKeyNotice": state },
                "shortcuts": { "window": "F2" }
            });
            let (mut s_m, _) = Settings::from_data_for(&marked, Platform::Win, Lang::Ko);
            assert!(!init_window_key_notice(&marked, &mut s_m, Platform::Win, false, Lang::Ko));
            assert_eq!(s_m.str("keyboard.windowKeyNotice"), state);
        }

        // 5) 중첩 형태 values 내 마커도 flat 인식으로 보존
        let nested_marked = json!({
            "keyboard": { "windowKeyNotice": "kept" },
            "shortcuts": { "window": "F2" }
        });
        let (mut s_nm, _) = Settings::from_data_for(&nested_marked, Platform::Win, Lang::Ko);
        assert!(!init_window_key_notice(&nested_marked, &mut s_nm, Platform::Win, false, Lang::Ko));
        assert_eq!(s_nm.str("keyboard.windowKeyNotice"), "kept");

        // 6) 내보내기·diff·보존 격리 확인
        let exported = export_file(&s_old);
        assert!(!exported["settings"]["values"].as_object().unwrap().contains_key("keyboard.windowKeyNotice"));
        let diff = s_old.diff_user_settings(&Settings::defaults(Platform::Win));
        assert!(diff.iter().all(|c| c.path != "keyboard.windowKeyNotice"));

        let mut target = Settings::defaults(Platform::Win);
        target.preserve_internal_runtime_from(&s_old);
        assert_eq!(target.str("keyboard.windowKeyNotice"), "pending");

        // 7) 미래 판 알 수 없는 값 또는 비정상 타입도 사용자 경고 배너(warnings)를 만들지 않는다
        let future = json!({
            "values": { "keyboard.windowKeyNotice": "v2_snoozed" },
            "shortcuts": { "window": "F2" }
        });
        let (mut s_f, w_f) = Settings::from_data_for(&future, Platform::Win, Lang::Ko);
        assert!(w_f.is_empty());
        assert_eq!(s_f.str("keyboard.windowKeyNotice"), "v2_snoozed");
        assert!(!init_window_key_notice(&future, &mut s_f, Platform::Win, false, Lang::Ko));

        let bad_type = json!({
            "values": { "keyboard.windowKeyNotice": 99 },
            "shortcuts": { "window": "F2" }
        });
        let (s_bt, w_bt) = Settings::from_data_for(&bad_type, Platform::Win, Lang::Ko);
        assert!(w_bt.is_empty());
        assert_eq!(s_bt.str("keyboard.windowKeyNotice"), "none");
    }

    #[test]
    fn 클립보드_보관함_설정은_유효값과_제외앱목록과_구버전폴백을_검증한다() {
        let mut s = Settings::defaults(Platform::Win);
        assert!(s.bool("clipboard.enabled"));
        assert_eq!(s.get("clipboard.maxItems"), Some(&json!(20)));
        assert_eq!(s.str("clipboard.retention"), "session");
        assert!(!s.bool("clipboard.autoPaste"));
        assert!(s.bool("clipboard.ignoreConcealed"));
        assert_eq!(s.get("clipboard.excludedApps"), Some(&json!([])));
        assert!(!s.bool("clipboard.clearOsOnPurge"));

        for n in [5, 10, 20, 30, 50] {
            assert!(s.set("clipboard.maxItems", &json!(n)).is_ok(), "{n}");
        }
        assert!(s.set("clipboard.maxItems", &json!(15)).is_err());

        for r in ["session", "24h", "7d", "manual"] {
            assert!(s.set("clipboard.retention", &json!(r)).is_ok(), "{r}");
        }
        assert!(s.set("clipboard.retention", &json!("1h")).is_err());

        // 대소문자 중복 제거 및 공백 정리
        let prev_apps = s
            .set(
                "clipboard.excludedApps",
                &json!([" 1Password ", "1password", "KeePass.exe"]),
            )
            .unwrap();
        assert_eq!(prev_apps, json!([]));
        assert_eq!(
            s.get("clipboard.excludedApps"),
            Some(&json!(["1Password", "KeePass.exe"]))
        );

        // 제어문자·64개 초과 거부
        assert!(s
            .set("clipboard.excludedApps", &json!(["bad\napp"]))
            .is_err());
        let too_many: Vec<String> = (0..65).map(|i| format!("app-{i}")).collect();
        assert!(s.set("clipboard.excludedApps", &json!(too_many)).is_err());

        // 로컬 디스크 저장(to_data → from_data)은 보존하고, 내보내기(export_file)에서는 제외된다
        let (reloaded, warnings) = Settings::from_data(&s.to_data(), Platform::Mac);
        assert!(warnings.is_empty(), "{warnings:?}");
        assert_eq!(
            reloaded.get("clipboard.excludedApps"),
            Some(&json!(["1Password", "KeePass.exe"]))
        );
        let exported = export_file(&s);
        assert!(exported.pointer("/settings/values/clipboard.excludedApps").is_none());

        // 구버전 파일(clipboard.* 누락) 로드 시 안전 기본값 폴백
        let legacy = json!({
            "schemaVersion": 3,
            "settings": { "values": { "output.format": "png" }, "shortcuts": {} }
        });
        let (from_legacy, warnings) = Settings::from_data(&migrate(&legacy).unwrap(), Platform::Mac);
        assert!(warnings.is_empty(), "{warnings:?}");
        assert!(from_legacy.bool("clipboard.enabled"));
        assert_eq!(from_legacy.get("clipboard.maxItems"), Some(&json!(20)));
        assert_eq!(from_legacy.str("clipboard.retention"), "session");
        assert!(from_legacy.bool("clipboard.ignoreConcealed"));

        // 구버전 settings.json에 제거된 clipboard.maxBytes가 남아 있어도 경고 없이 안전 로드된다
        let legacy_max_bytes = json!({
            "schemaVersion": 3,
            "settings": { "values": { "clipboard.maxBytes": 262_144_000_i64, "clipboard.maxItems": 30 }, "shortcuts": {} }
        });
        let (from_old_vault, old_warnings) =
            Settings::from_data(&migrate(&legacy_max_bytes).unwrap(), Platform::Win);
        assert!(old_warnings.is_empty(), "{old_warnings:?}");
        assert_eq!(from_old_vault.get("clipboard.maxItems"), Some(&json!(30)));
    }

    #[test]
    fn 설정_내보내기에서_제외앱목록을_빼고_가져오기에서도_무시한다() {
        let mut s = Settings::defaults(Platform::Win);
        s.set("clipboard.excludedApps", &json!(["PassVault", "KeySafe.exe"]))
            .unwrap();
        s.set("clipboard.maxItems", &json!(30)).unwrap();

        // 1) export_file 결과에는 clipboard.excludedApps 키와 앱 이름이 포함되지 않아야 한다
        let exported = export_file(&s);
        let serialized = serde_json::to_string(&exported).unwrap();
        assert!(
            exported.pointer("/settings/values/clipboard.excludedApps").is_none(),
            "내보내기 JSON에 clipboard.excludedApps가 포함되면 안 된다"
        );
        assert!(!serialized.contains("PassVault"));
        assert!(!serialized.contains("KeySafe.exe"));

        // 2) 수동으로 clipboard.excludedApps를 넣은 가져오기 파일도 가져오기에서 무시해야 한다
        let crafted = json!({
            "schemaVersion": SCHEMA_VERSION,
            "app": "shookshok",
            "settings": {
                "values": {
                    "clipboard.maxItems": 50,
                    "clipboard.excludedApps": ["SecretApp", "OtherPass.exe"]
                },
                "shortcuts": {}
            }
        });
        let data = migrate(&crafted).unwrap();
        let (imported, warnings) = Settings::from_import_data_for(&data, Platform::Win, Lang::Ko);
        assert!(warnings.is_empty(), "{warnings:?}");
        assert_eq!(imported.get("clipboard.maxItems"), Some(&json!(50)));
        assert_eq!(
            imported.get("clipboard.excludedApps"),
            Some(&json!([])),
            "가져오기에서는 clipboard.excludedApps를 무시해야 한다"
        );

        // 3) diff_user_settings도 clipboard.excludedApps 차이를 변경으로 표시하지 않아야 한다
        let diff = s.diff_user_settings(&imported);
        assert!(
            diff.iter().all(|c| c.path != "clipboard.excludedApps"),
            "가져오기 미리보기 diff에 clipboard.excludedApps가 나오면 안 된다: {diff:?}"
        );

        // 4) 반면 디스크 영속 로드(from_data)는 로컬 기기의 제외 앱 목록을 정상 보존해야 한다
        let (loaded, load_warnings) = Settings::from_data(&s.to_data(), Platform::Win);
        assert!(load_warnings.is_empty(), "{load_warnings:?}");
        assert_eq!(
            loaded.get("clipboard.excludedApps"),
            Some(&json!(["PassVault", "KeySafe.exe"]))
        );
    }
}
