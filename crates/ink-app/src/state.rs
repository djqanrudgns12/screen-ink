//! UI로 나가는 모양 — `packages/ink-client/src/index.js`의 JSDoc 타입과 1:1(camelCase).

use crate::ports::StoreLocation;
use ink_domain::i18n::{tr, Lang};
use ink_domain::shortcuts::Suggestion;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum RowStatus {
    Ok,
    Warn,
    Conflict,
    Off,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShortcutRow {
    pub id: String,
    pub scope: String,
    pub group: String,
    pub label: String,
    pub combo: String,
    pub status: RowStatus,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub owner: Option<String>,
    pub later: bool,
    pub windows_only: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConflictSummary {
    pub count: usize,
    /// 겹친 원인이 모두 한 앱이면 그 이름(S02 맨 위 알림 · R-KEY-5 "끄는 법" 먼저)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub app: Option<String>,
    pub combos: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Recording {
    pub active: bool,
    pub elapsed_ms: u64,
    // ── 단계 6(05 §8) ──
    pub phase: ink_domain::recording::RecPhase,
    pub bytes: u64,
    pub width: u32,
    pub height: u32,
    pub fps: u32,
    pub mic_on: bool,
    /// 이 OS·녹화기가 마이크 녹음을 지원하는지(설정 화면 안내용)
    pub mic_supported: bool,
    /// 녹화 범위(물리 px, 시작 순간) — 빨간 꺾쇠 창 자리
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rect: Option<ink_domain::geometry::PhysRect>,
    /// "monitor" | "region" | "window"
    #[serde(skip_serializing_if = "Option::is_none")]
    pub target: Option<&'static str>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RecentCaptureView {
    pub id: u64,
    /// 찍은 시각(유닉스 초).
    pub captured_at: u64,
    pub thumb_url: String,
}

fn serialize_arc_slice<T: Serialize, S: serde::Serializer>(
    items: &std::sync::Arc<[T]>,
    serializer: S,
) -> Result<S::Ok, S::Error> {
    items.as_ref().serialize(serializer)
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InkState {
    /// "windows" | "macos"
    pub platform: &'static str,
    pub theme: String,
    pub hotkeys_enabled: bool,
    pub pinned_count: u32,
    /// 캡처 핀 개수(R-CAP-29) — 트레이 "핀 n개 · 모두 닫기"
    pub pins: u32,
    /// 현재 숨겨져 있는 핀 개수(`pinToggle`)
    pub hidden_pins: u32,
    pub recent_captures: Vec<RecentCaptureView>,
    pub recording: Recording,
    pub settings: BTreeMap<String, Value>,
    /// 단조 증가 설정 개정 번호 — 다중 타이머 창 실시간 설정 동기화 및 역전 방지용
    pub settings_revision: u64,
    #[serde(serialize_with = "serialize_arc_slice")]
    pub shortcuts: std::sync::Arc<[ShortcutRow]>,
    pub conflicts: ConflictSummary,
    pub version: String,
    /// 더 새 스키마·쓸 수 없는 폴더 — 바꿔도 저장하지 않음
    pub readonly: bool,
    pub location: StoreLocation,
    /// `output.folder`가 비어 있을 때 사용하는 실제 기본 저장 폴더 경로.
    pub default_output_folder: String,
    /// `settings.json`에 현재 보관 중인 캡처 영역 기록 개수.
    pub history_count: usize,
    /// 설치 채널(`unpackaged` | `msix-store` | `msix-direct`) — 설정 위치 표기(`MSIX 패키지`/`설치`/`포터블`)와 자동 실행 분기
    pub channel: ink_domain::package::InstallChannel,
    /// 로그인 자동 실행 안내(MSIX `StartupTask`가 `DisabledByUser`·정책 차단일 때 설정 화면 한 줄)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub autostart_notice: Option<String>,
    /// MSIX판 바탕화면 바로가기가 있는지. 앱이 바로가기를 다루지 않는 판(비패키지·맥)·아직 확인 전이면 없음
    #[serde(skip_serializing_if = "Option::is_none")]
    pub desktop_shortcut: Option<bool>,
    /// 새 설치 마법사 첫 장에서 바로가기를 기본 켜짐으로 제안 중인지(사용자가 '다음'을 누를 때 적용)
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub desktop_shortcut_offer: bool,
    /// 시작할 때 한 번 알려 줄 문구(손상 복구·읽을 수 없던 값)
    pub notices: Vec<String>,
    /// 지금 모드(`{mode:'idle'}` · `{mode:'capture', session, kind, startedMs}`)
    pub mode: ink_domain::mode::Mode,
    /// 맥 화면 기록·손쉬운 사용 권한(M10). Windows는 없음
    #[serde(skip_serializing_if = "Option::is_none")]
    pub permissions: Option<Permissions>,
    /// 녹화 마이크 권한(맥·Windows 공통). 녹화기가 마이크를 못 쓰는 OS·판이면 `Unsupported`
    #[serde(skip_serializing_if = "Option::is_none")]
    pub microphone: Option<MicStatus>,
    /// 키보드·기능 키(F1~F12) 동작 상태 및 제조사 힌트
    pub keyboard: KeyboardState,
    /// Windows 기존 사용자(`F2` → `Ctrl+F1`) 1회 전환 안내 배너 상태
    #[serde(skip_serializing_if = "Option::is_none")]
    pub window_key_notice: Option<WindowKeyNoticeView>,
    /// 기존 사용자에게 기본 단축키 2판(Ctrl+1~4 · Alt+1~4)으로 바꿀지 1회 묻는 배너 상태
    #[serde(skip_serializing_if = "Option::is_none")]
    pub defaults_notice: Option<DefaultsNoticeView>,
}

/// 기본 단축키 2판 질문 배너 정보 — 아직 옛 기본값을 쓰는 칸만 담는다(직접 바꾼 칸은 빠진다).
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DefaultsNoticeView {
    pub changes: Vec<DefaultsNoticeChange>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DefaultsNoticeChange {
    pub id: String,
    pub current_combo: String,
    pub recommended_combo: String,
}

/// Windows 빠른 캡처 기본 키(`F2` → `Ctrl+F1`) 전환 안내 배너 정보.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WindowKeyNoticeView {
    pub current_combo: String,
    pub recommended_combo: String,
    pub conflict_blocked: bool,
}

/// 키보드·기능 키(F1~F12) 환경 및 검증 상태.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct KeyboardState {
    pub fkey_status: ink_domain::shortcuts::FKeyStatus,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mac_fn_state: Option<bool>,
    pub has_apple: bool,
    pub has_third_party: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub vendor_hint: Option<ink_domain::shortcuts::KeyboardVendor>,
    pub logi_options_running: bool,
    pub logi_options_installed: bool,
    pub karabiner_running: bool,
    pub verified: bool,
    pub fingerprint: String,
}

/// 녹화 마이크 권한 상태 — 설정 › 일반 › 권한 점검의 마이크 줄.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum MicStatus {
    Granted,
    /// 아직 묻지 않음 — [허용 요청]이 OS 허용 창을 띄운다
    NotDetermined,
    /// 꺼짐·막힘 — 시스템 설정에서 켜야 한다
    Denied,
    Unsupported,
}

/// 맥 권한 상태(M10). `*_revoked` = 전에는 있었는데 지금 없음(업데이트·재서명 뒤 풀림 감지).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Permissions {
    pub screen: bool,
    pub accessibility: bool,
    pub screen_revoked: bool,
    pub accessibility_revoked: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum IslandKind {
    Result,
    Problem,
    Info,
    Mode,
    Off,
    /// 모드가 끝남 — 모드 섬을 거둔다
    End,
}

/// 오버레이 한 세션(UI로 나감). 정지 이미지 주소는 어댑터가 채운다.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OverlaySession {
    pub session: u64,
    pub kind: ink_domain::snapshot::CaptureKind,
    pub monitors: Vec<OverlayMonitor>,
    /// 단축키 순간 커서(물리 px, 가상 화면)
    pub cursor: ink_domain::geometry::PhysPoint,
    /// 정지 화면을 네이티브 창이 이미 그리고 있음 — UI는 이미지·어둡게(또는 단일 표면 A-1 스크림)를 그린다.
    pub native_frame: bool,
    /// 단일 표면(A-1) 모드 여부: true면 네이티브 창은 순수 밝은 원본 전용, WebView가 4-quad 스크림·테두리를 그린다.
    #[serde(default)]
    pub single_surface: bool,
    /// 자동 맞춤(`capture.magnet`) 활성화 여부.
    pub magnet_enabled: bool,
    /// 모니터별 준비 신호 세대(epoch): 구세대·모니터 재연결 응답을 거른다.
    #[serde(default)]
    pub epoch: u64,
    /// 첫 강조(가상 화면 물리 px) — 단계 2는 커서 아래 창, 단계 3에서 요소까지
    #[serde(skip_serializing_if = "Option::is_none")]
    pub highlight: Option<ink_domain::geometry::PhysRect>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fixed_size: Option<(i32, i32)>,
    /// 캡처 주석 되살리기(R2-UNDO-1): 복원할 주석 스냅숏 목록(모니터 id · anchor · InkDocument JSON)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub restored_annotations: Option<serde_json::Value>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OverlayMonitor {
    pub id: u32,
    pub bounds: ink_domain::geometry::PhysRect,
    pub work: ink_domain::geometry::PhysRect,
    pub scale: f64,
    pub primary: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub frame_url: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct IslandButton {
    pub label: String,
    /// `InkClient.run`/`undo`로 되돌아올 동작 이름
    pub action: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct IslandHint {
    pub key: String,
    pub label: String,
}

/// 드래그·조정 시작 시 Rust가 소유 WebView에 1회 발급하는 제스처 문맥(R-CAP-30).
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CaptureGestureContext {
    pub session: u64,
    pub gesture_id: u64,
    pub base_seq: u64,
    pub mode: ink_domain::selection::GestureMode,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub grip: Option<ink_domain::selection::Grip>,
    pub down: ink_domain::geometry::PhysPoint,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub anchor: Option<ink_domain::geometry::PhysPoint>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub base: Option<ink_domain::geometry::PhysRect>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub from: Option<ink_domain::geometry::PhysPoint>,
    pub edges: ink_domain::magnet::Edges,
    pub snap_state: ink_domain::magnet::SnapState,
    pub virtual_bounds: ink_domain::geometry::PhysRect,
    pub layout_version: u64,
}

/// 고르기 상태(UI로) — `SelectionView` + 세션.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CaptureView {
    /// 네이티브 섬 창을 놓을 모니터. 피할 사각형은 아래 고르기 상태와 같다.
    #[serde(skip)]
    pub island_monitor: Option<ink_domain::geometry::Monitor>,
    /// 이번 갱신을 받을 모니터 집합(`oldRect ∪ newRect ∪ cursor`). None이면 전 모니터.
    #[serde(skip)]
    pub target_monitors: Option<Vec<u32>>,
    pub session: u64,
    /// `Channel`과 `EVT_CAPTURE` 혼용 시 동일 `seq` 뷰 역전 방지용 단조 증가 순번(`CAP-18`).
    #[serde(default)]
    pub view_seq: u64,
    #[serde(flatten)]
    pub selection: ink_domain::selection::SelectionView,
    /// 지금 고른 주석 도구(세션 단위 — 모든 오버레이 창이 같은 도구를 쓴다).
    pub annot_tool: Option<String>,
    /// 세션 전체 주석의 실행 취소·다시 실행 가능 여부.
    pub annot_can_undo: bool,
    pub annot_can_redo: bool,
    /// 입력 순서 번호(구 seq 응답 폐기·tail replay 조정용).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub seq: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gesture_id: Option<u64>,
    /// 서버 단조 제스처 순번(멀티 모니터 간 역전 방지용).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gesture_seq: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub snap_state: Option<ink_domain::magnet::SnapState>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cursor: Option<ink_domain::geometry::PhysPoint>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gesture: Option<CaptureGestureContext>,
}

/// 섬 이벤트의 호스트 표시 단계(내부 제어 전용 — 프런트엔드 JSON 계약 불변).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum IslandStage {
    #[default]
    Commit,
    Prepare,
    CancelPrepare,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct IslandEvent {
    /// 캡처 모드 섬을 처음 보일 때 피할 물리 사각형.
    #[serde(skip)]
    pub avoid_rect: Option<ink_domain::geometry::PhysRect>,
    /// 호스트가 네이티브 창을 표시하기 전에 UI만 미리 준비할지 여부.
    #[serde(skip)]
    pub stage: IslandStage,
    pub kind: IslandKind,
    pub text: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub button: Option<IslandButton>,
    /// 섬 모양(region·window·record·security …) — 없으면 kind로 정함
    #[serde(skip_serializing_if = "Option::is_none")]
    pub variant: Option<String>,
    /// 모드 섬의 모드 이름(사용 횟수 세기 — 키 안내 둘째 줄은 처음 3번만)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mode: Option<String>,
    /// 고정폭 값(크기 `718×40` 등)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub value: Option<String>,
    /// 둘째 줄 키 안내
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub hints: Vec<IslandHint>,
    /// 결과 섬 썸네일 주소
    #[serde(rename = "thumbUrl", skip_serializing_if = "Option::is_none")]
    pub thumb_url: Option<String>,
    /// 단추 옆 키캡(예: "Ctrl+S")
    #[serde(rename = "buttonKey", skip_serializing_if = "Option::is_none")]
    pub button_key: Option<String>,
    /// 추천 칩 하나(02 §1.6 — 지금 할 수 있을 때만)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub chip: Option<IslandButton>,
    /// 판서 섬(`variant: "draw"`)의 지금 색 점(R·Y·G·O·B·L·W·K)
    #[serde(rename = "penColor", skip_serializing_if = "Option::is_none")]
    pub pen_color: Option<String>,
    /// 보드 대비 보정 후 실제 화면에 쓰이는 펜 HEX (`#RRGGBB`)
    #[serde(rename = "penHex", skip_serializing_if = "Option::is_none")]
    pub pen_hex: Option<String>,
    /// 판서 섬의 굵기(`4px`)
    #[serde(rename = "penWidth", skip_serializing_if = "Option::is_none")]
    pub pen_width: Option<String>,
    /// 주 단추 옆 보조 단추(결과 섬 [판서로] → `capture.toDraw`, B §2.3) — 누르면 `InkClient.run(action)`
    #[serde(rename = "secondaryButton", skip_serializing_if = "Option::is_none")]
    pub secondary_button: Option<IslandButton>,
    /// 보조 단추 옆 키캡(예: "Alt+1") — 단추가 넘치면 UI가 생략(사용자 결정 #4)
    #[serde(rename = "secondaryButtonKey", skip_serializing_if = "Option::is_none")]
    pub secondary_button_key: Option<String>,
    /// 판서 섬 4초 무동작 40% 물러남(R-UI-5) — 판서 화면이 알려 준 값
    #[serde(rename = "idleDim", skip_serializing_if = "Option::is_none")]
    pub idle_dim: Option<bool>,
    /// 커서가 섬 가까이 오면 비켜 감(04 S12)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub avoid: Option<bool>,
    /// 지연 캡처 섬의 남은 초(`variant: "delay"`)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub countdown: Option<u32>,
    /// 녹화 섬의 마이크 꺼짐 아이콘
    #[serde(rename = "micOff", skip_serializing_if = "std::ops::Not::not")]
    pub mic_off: bool,
    /// 보이는 시간(ms) — 없으면 종류별 기본값(UI `islandQueue`). 권한 안내처럼 설정 앱을 다녀올 동안 남겨 둘 때
    #[serde(rename = "durationMs", skip_serializing_if = "Option::is_none")]
    pub duration_ms: Option<u32>,
    /// 모드 섬을 고정 배치할 모니터 id(멀티 모니터에서 커서 이동으로 섬이 점프하지 않게)
    #[serde(rename = "monitorId", skip_serializing_if = "Option::is_none")]
    pub monitor_id: Option<u32>,
}

impl IslandEvent {
    pub fn new(kind: IslandKind, text: impl Into<String>) -> Self {
        Self {
            avoid_rect: None,
            stage: IslandStage::Commit,
            kind,
            text: text.into(),
            detail: None,
            button: None,
            variant: None,
            mode: None,
            value: None,
            hints: Vec::new(),
            thumb_url: None,
            button_key: None,
            chip: None,
            pen_color: None,
            pen_hex: None,
            pen_width: None,
            secondary_button: None,
            secondary_button_key: None,
            idle_dim: None,
            avoid: None,
            countdown: None,
            mic_off: false,
            duration_ms: None,
            monitor_id: None,
        }
    }

    /// 섬이 놓일 모니터 id를 고정한다.
    pub fn monitor(mut self, id: u32) -> Self {
        self.monitor_id = Some(id);
        self
    }

    /// 호스트 표시 단계(Commit / Prepare / CancelPrepare)를 설정한다.
    pub fn with_stage(mut self, stage: IslandStage) -> Self {
        self.stage = stage;
        self
    }

    /// 보이는 시간(ms)을 정한다.
    pub fn duration_ms(mut self, ms: u32) -> Self {
        self.duration_ms = Some(ms);
        self
    }

    pub fn button(mut self, label: &str, action: &str, key: Option<&str>) -> Self {
        self.button = Some(IslandButton { label: label.into(), action: action.into() });
        self.button_key = key.map(String::from);
        self
    }

    /// 주 단추 옆 보조 단추(결과 섬 [판서로]).
    pub fn secondary(mut self, label: &str, action: &str, key: Option<&str>) -> Self {
        self.secondary_button = Some(IslandButton { label: label.into(), action: action.into() });
        self.secondary_button_key = key.filter(|k| !k.is_empty()).map(String::from);
        self
    }

    pub fn variant(mut self, v: &str) -> Self {
        self.variant = Some(v.into());
        self
    }

    pub fn hints(mut self, list: &[(&str, &str)]) -> Self {
        self.hints = list.iter().map(|(k, l)| IslandHint { key: (*k).into(), label: (*l).into() }).collect();
        self
    }

    pub fn detail(mut self, d: impl Into<String>) -> Self {
        self.detail = Some(d.into());
        self
    }

    pub fn undo_button(self) -> Self {
        self.undo_button_for(Lang::Ko)
    }

    pub fn undo_button_for(mut self, lang: Lang) -> Self {
        self.button = Some(IslandButton { label: tr(lang, "island.action.undo"), action: "undo".into() });
        self
    }
}

// ───────────── 판서·칠판(A §2.5) ─────────────

/// 확대·이동(`view = {s, tx, ty}`, A §2.1). `s` 1~8, `tx`·`ty` = 화면 CSS px에서 문서 원점 자리(≤ 0).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct DrawViewTransform {
    pub s: f64,
    pub tx: f64,
    pub ty: f64,
}

impl Default for DrawViewTransform {
    fn default() -> Self {
        DrawViewTransform { s: 1.0, tx: 0.0, ty: 0.0 }
    }
}

/// 보관 판서를 지금 모니터에 불러올 수 있는지(02 §3.6).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum KeptCompat {
    /// 보관한 판서가 없음
    None,
    /// 같은 모니터·같은 크기·같은 배율 — 그대로
    Same,
    /// 같은 모니터인데 배율(또는 같은 비율의 해상도)만 바뀜 — 문서 크기 비율로 옮김
    Rescaled,
    /// 다른 모니터 — 불러올 수 없음
    DifferentMonitor,
}

/// 판서 한 번(UI로 `screen-ink://draw`). 오버레이 창 `ink-overlay-<monitor.id>` 하나만 쓴다.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DrawSession {
    pub session: u64,
    /// false = Alt+1 판서(정지 화면 위), true = Alt+3 칠판(빈 바탕, `monitor.frameUrl` 없음)
    pub board: bool,
    /// 대상 모니터(bounds·scale·frameUrl). 판서는 웹뷰가 frameUrl을 직접 그린다(네이티브 정지 창 없음)
    pub monitor: OverlayMonitor,
    /// 진입 순간 모니터 구성 지문(`MonitorLayout::fingerprint`)
    pub layout_fingerprint: String,
    /// 시작 확대·이동 — 기본 {s:1,tx:0,ty:0}(실시간 확대·[판서로]에서 넘어오면 그 값)
    pub initial_view: DrawViewTransform,
    /// Alt+Shift+1(직전 판서 바로 열기) — 열자마자 `drawRestore`. 판서 중 다시 누르면 같은 세션이 true로 한 번 더 온다
    pub restore_on_open: bool,
    /// F1 캡처 완료·취소 후 복귀 재개 — 열자마자 `drawRestore`로 이전 판서/줌 상태를 안내 없이 복원한다
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub resume_on_open: bool,
    /// 보관한 판서가 있음(섬 "Ctrl+Shift+R 이전 판서")
    pub has_kept: bool,
    pub kept_compatible: KeptCompat,
    /// 단축키 순간 커서(물리 px, 가상 화면) — 첫 이동 전 펜 고리 자리
    pub cursor: ink_domain::geometry::PhysPoint,
    /// `Alt+2` 실시간 확대에서 진입해 우클릭으로 확대 이동 복귀가 가능한 연동 세션인지
    #[serde(default)]
    pub zoom_linked: bool,
    /// macOS 손쉬운 사용 권한 미허용 시 우클릭 `pointerup`에서 확대 복귀를 보낼지
    #[serde(default)]
    pub defer_right_click_up: bool,
    /// 칠판 기본 템플릿 ID (`board.defaultTemplate`)
    pub board_template: String,
    /// 칠판 진입/전환 시 고대비 펜 색 자동 추천 여부 (`board.autoInkColor`)
    pub auto_ink_color: bool,
    /// 일반 판서 기본 펜 색 코드 (`draw.color`)
    pub initial_draw_color: String,
    /// `Alt+2` 실시간 확대 중 단축키로 전환된 경우 열 초기 도구/스탬프 액션 (`"element" | "number" | "check"`)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub initial_action: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SetShortcutResult {
    pub ok: bool,
    pub status: RowStatus,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub owner: Option<String>,
    pub suggestions: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PreviewResult {
    pub status: RowStatus,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub owner: Option<String>,
    pub suggestions: Vec<Suggestion>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateResult {
    pub ok: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    pub state: InkState,
}

/// 실시간 확대 상태(`screen-ink://zoom`, R-ZOOM-6 · 04 S13) — 확대 HUD(커서 표시기 + 위치 지도)가 그린다.
/// 확대가 끝나면 이벤트 값은 `null`.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LiveZoomState {
    pub session: u64,
    pub monitor_id: u32,
    /// "모니터 1"(배치 순서) — 창 제목·장치 이름은 쓰지 않는다
    pub monitor_label: String,
    pub scale: f64,
    /// 섬·배지 글자(`×2.0`)
    pub scale_label: String,
    /// 위치 지도용 0..1 사각형(원본 / 모니터)
    pub viewport: ink_domain::zoom::NormRect,
    /// 모니터 논리 좌표 한 단위에 해당하는 물리 픽셀 수.
    pub monitor_scale: f64,
    /// 모니터 왼쪽 위 기준 논리 좌표. HUD는 웹뷰의 실제 장치 배율로 변환한다.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cursor_css: Option<ink_domain::geometry::LogicalPoint>,
    /// 설정 `zoom.cursorStyle` ("brackets" | "ring" | "drop" | "pill" | "pulse")
    pub cursor_style: String,
    /// 설정 `zoom.minimap`
    pub show_minimap: bool,
    /// 화면 고정 여부(좌클릭 고정 / 우클릭 해제)
    #[serde(default)]
    pub locked: bool,
    /// `cursor_css`를 만든 커서를 읽은 벽시계 시각(epoch ms, 소수). HUD는 이 시각부터 화면에 보일 때까지의
    /// 지연을 최근 두 표본의 속도로 보상(외삽)한다. 0 = 모름(보상하지 않고 받은 자리 그대로).
    #[serde(rename = "sampleT")]
    pub sample_t: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum CaptureToastKind {
    Copy,
    Save,
    Both,
    /// 다른 이름으로 저장을 취소·실패해 아직 어디에도 내보내지 않은 결과(`저장`·`다른 이름으로…`)
    Unsaved,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum CaptureToastSource {
    Region,
    QuickScreen,
    ActiveWindow,
    WindowPick,
    LastRange,
    Desktop,
    Fixed,
    Freehand,
    Scroll,
    Pin,
}

/// 우측 하단 캡처 완료 프리뷰 카드(`screen-ink://capture-toast`, 시안 C 최종).
/// 모든 캡처 경로(F1·F2·Shift+F1·Shift+F2·지연·핀)의 성공 알림을 하나로 통일한다.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CaptureToastEvent {
    pub id: u64,
    pub kind: CaptureToastKind,
    pub source: CaptureToastSource,
    pub width: u32,
    pub height: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub thumb_url: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hex: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub saved_path: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub saved_name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub saved_bytes: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub format: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub quality: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub scale_mode: Option<String>,
    pub can_scale_1x: bool,
    pub target_folder: String,
    pub fell_back_pictures: bool,
    pub occluded_included: bool,
    pub morphed: bool,
    pub can_draw: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub draw_key: Option<String>,
    pub duration: String,
    /// 이 프리뷰를 띄울 모니터 id(호스트 창 배치용, 직렬화 제외)
    #[serde(skip)]
    pub monitor_id: Option<u32>,
}
