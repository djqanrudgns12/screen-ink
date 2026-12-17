//! 자동 업데이트 흐름(R2-UPD) 및 이동형 업데이트 플로팅 팝업(`ink-update`) 상태·창 관리.
//!
//! - 확인·다운로드·서명 검증은 단일 `Condvar` 조정 스레드(`coordinator`)와 **서비스 잠금 밖** 워커에서 실행하며,
//!   진행 상태는 `screen-ink://update` (`UpdateSnapshot`) 및 `screen-ink://update-check-finished` 이벤트로 발행한다.
//! - 맥: `ink_platform_macos::updater` (`/usr/bin/curl` · `shasum` · `codesign` · DR/Info.plist 일치 검증).
//! - Windows (`exe-updater` feature): `ink_platform_windows::updater` (`latest-win-exe.json` · minisign · SHA-256 · WinVerifyTrust · NSIS).
//! - Windows Store: Store 패키지 신원이 있으면 운영체제의 업데이트 API를 쓴다.

use crate::UPDATE;
#[cfg(any(target_os = "macos", windows))]
use crate::{tr, Ink, SETTINGS};
#[cfg(any(target_os = "macos", all(windows, any(feature = "exe-updater", feature = "store-build"))))]
use crate::{EVT_UPDATE, POPOVER};
use ink_app::ports::PresentationProbe;
#[cfg(any(target_os = "macos", all(windows, feature = "exe-updater")))]
use ink_app::ports::PresentationState;
#[cfg(any(target_os = "macos", windows))]
use ink_app::IslandEvent;
use ink_app::SystemEvent;
use serde::Serialize;
use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
#[cfg(any(target_os = "macos", all(windows, feature = "exe-updater")))]
use std::sync::atomic::AtomicU64;
use std::sync::{Arc, Mutex};
use tauri::{AppHandle, Manager, Runtime};
#[cfg(any(target_os = "macos", all(windows, any(feature = "exe-updater", feature = "store-build"))))]
use tauri::{Emitter, LogicalSize, WebviewUrl, WindowEvent};

pub const ACTION_CHECK: &str = "update.check";
pub const ACTION_OPEN: &str = "update.open";
pub const ACTION_INSTALL: &str = "update.install";
pub const ACTION_RELAUNCH: &str = "update.relaunch";
pub const ACTION_RETRY: &str = "update.retry";
pub const ACTION_CANCEL: &str = "update.cancel";
pub const ACTION_SNOOZE: &str = "update.snooze";
pub const ACTION_HIDE: &str = "update.hide";
pub const ACTION_OPEN_NOTES: &str = "update.openReleaseNotes";
/// Microsoft Store 판: Store 앱의 상품 페이지를 연다.
pub const ACTION_OPEN_STORE: &str = "update.openStore";
#[cfg(any(target_os = "macos", windows))]
pub const EVT_UPDATE_CHECK_FINISHED: &str = "screen-ink://update-check-finished";

#[cfg(any(target_os = "macos", all(windows, any(feature = "exe-updater", feature = "store-build")), test))]
const UPDATE_WINDOW_W: f64 = 548.0;
#[cfg(any(target_os = "macos", all(windows, any(feature = "exe-updater", feature = "store-build")), test))]
const UPDATE_WINDOW_H: f64 = 304.0;

#[cfg(any(target_os = "macos", all(windows, any(feature = "exe-updater", feature = "store-build")), test))]
pub(crate) fn compute_update_window_size(work: ink_domain::geometry::PhysRect, scale: f64) -> (f64, f64) {
    let s = if scale.is_finite() && scale > 0.25 && scale <= 8.0 { scale } else { 1.0 };
    let avail_w = (f64::from(work.w.max(0)) / s).floor().max(1.0);
    let avail_h = (f64::from(work.h.max(0)) / s).floor().max(1.0);
    let w = if avail_w >= UPDATE_WINDOW_W + 16.0 {
        UPDATE_WINDOW_W
    } else {
        UPDATE_WINDOW_W
            .min((avail_w - 16.0).max((avail_w * 0.94).floor()))
            .min(avail_w)
            .max(1.0)
            .round()
    };
    let h = if avail_h >= UPDATE_WINDOW_H + 16.0 {
        UPDATE_WINDOW_H
    } else {
        UPDATE_WINDOW_H
            .min((avail_h - 16.0).max((avail_h * 0.94).floor()))
            .min(avail_h)
            .max(1.0)
            .round()
    };
    (w, h)
}

#[cfg(any(target_os = "macos", all(windows, any(feature = "exe-updater", feature = "store-build")), test))]
use crate::settings_window::window_fits_in_work_area;

#[cfg(any(target_os = "macos", all(windows, any(feature = "exe-updater", feature = "store-build"))))]
fn position_update_window<R: Runtime>(w: &tauri::WebviewWindow<R>, rect: ink_domain::geometry::PhysRect) {
    #[cfg(target_os = "macos")]
    if let Ok(ns) = w.ns_window() {
        let space = ink_platform_macos::space();
        if ink_platform_macos::window::place_rect(ns, &space, rect) {
            return;
        }
    }
    let _ = w.set_position(tauri::PhysicalPosition::new(rect.x, rect.y));
    // 배율이 다른 모니터로 옮기면 창 라이브러리가 크기를 새 배율로 다시 맞추지 않을 때가 있다
    // (Windows '끄는 동안 창 내용 표시'가 꺼져 있으면 옛 픽셀 크기를 그대로 둔다). 그러면 창은 100% 기준
    // 픽셀인데 화면은 125%로 그려져 오른쪽·아래가 잘린다. 옮긴 뒤 목표 모니터 배율의 픽셀 크기를 다시 준다.
    let _ = w.set_size(tauri::PhysicalSize::new(rect.w.max(1) as u32, rect.h.max(1) as u32));
}
#[cfg(any(target_os = "macos", windows))]
const CHECK_RESULTS_CAPACITY: usize = 16;

#[cfg(any(target_os = "macos", all(windows, feature = "exe-updater"), test))]
const RELEASE_URL_PREFIX: &str = "https://github.com/djqanrudgns12/screen-ink/";

static CURRENT: Mutex<UpdateStateEnvelope> = Mutex::new(UpdateStateEnvelope {
    revision: 0,
    snapshot: None,
});
static CHECK_RESULTS: Mutex<VecDeque<UpdateCheckFinishedPayload>> = Mutex::new(VecDeque::new());
static UPDATE_WINDOW_OPEN: AtomicBool = AtomicBool::new(false);
#[cfg(any(target_os = "macos", all(windows, feature = "exe-updater")))]
static ACTIVE_SHOW_TICKET: AtomicU64 = AtomicU64::new(0);

pub(crate) fn is_window_open() -> bool {
    UPDATE_WINDOW_OPEN.load(Ordering::Acquire)
}

// 업데이트 순수 스케줄러는 앱 계층(`ink_app::update`)이 가진다. 기존 경로(`update::scheduler`)는 그대로 쓴다.
#[cfg(any(target_os = "macos", all(windows, feature = "exe-updater"), test))]
pub use ink_app::update as scheduler;
#[cfg(any(target_os = "macos", all(windows, feature = "exe-updater"), test))]
pub mod state_file;

#[cfg(any(target_os = "macos", all(windows, feature = "exe-updater")))]
pub(crate) mod coordinator;

#[cfg(any(target_os = "macos", all(windows, feature = "exe-updater")))]
pub(super) fn save_update_record_off_lock<R: Runtime>(
    app: &AppHandle<R>,
    record: ink_app::package::UpdateRecord,
) -> Result<(), String> {
    let (tx, rx) = std::sync::mpsc::sync_channel(1);
    let step = app.state::<Ink>().lock().begin_update_record_with_ack(
        record,
        Box::new(move |res| {
            let _ = tx.send(res);
        }),
    )?;
    match step {
        ink_app::UpdateRecordStep::Done => Ok(()),
        ink_app::UpdateRecordStep::Pending(pending) => {
            let write_res = rx
                .recv()
                .map_err(|_| ink_app::StoreError::Io("store worker closed".into()))
                .and_then(|r| r);
            app.state::<Ink>()
                .lock()
                .finish_update_record(pending, write_res)
        }
    }
}

#[cfg(all(windows, feature = "exe-updater"))]
mod windows;

#[cfg(all(windows, not(feature = "exe-updater")))]
mod windows_store_stub;

/// Store판과 일반 설치본이 함께 깔린 것을 한 번만 알린다(메인 스레드에서 부른다).
/// 섬 창이 사건을 받을 수 있을 때 불러야 한다 — 받지 못한 채 '알렸음'만 남으면 다시는 뜨지 않는다.
#[cfg(windows)]
fn emit_coexistence_notice<R: Runtime>(app: &AppHandle<R>) {
    let state_ref = app.state::<Ink>();
    let mut service = state_ref.lock();
    if service.settings().bool("update.coexistenceNotified") {
        return;
    }
    let msg = crate::tr_for(service.lang(), "update.coexistenceNotice");
    // 기본 1.2초로는 한 줄 문구도 다 읽기 어렵다 — 실행 안내와 같이 6초 둔다(마우스를 올리면 멈춘다).
    service.island(IslandEvent::new(ink_app::IslandKind::Info, msg).duration_ms(6_000));
    service.enqueue_update_record_detached(ink_app::package::UpdateRecord::CoexistenceNotified);
}

// Store 판 앱 안 업데이트(공식 Store API). 상태 기계는 모든 OS에서 시험한다.
#[cfg(any(all(windows, feature = "store-build"), test))]
mod store;

#[cfg(any(all(windows, feature = "exe-updater"), test))]
fn verify_staged_hash(
    lang: ink_domain::i18n::Lang,
    path: &std::path::Path,
    expected: &str,
    hash: Result<String, String>,
) -> Result<(), scheduler::ApplyOutcome> {
    use scheduler::{ApplyOutcome, RetryAction};
    let (message, retry) = match hash {
        Ok(actual) if actual.eq_ignore_ascii_case(expected) => return Ok(()),
        Ok(_) => {
            discard_changed_file(path);
            (crate::tr_for(lang, "update.error.hashChanged"), RetryAction::Redownload)
        }
        Err(message) => {
            // 해시를 읽지 못하면 보존한다. 경로가 없다고 확인된 경우에만 다시 받는다.
            let retry = if matches!(path.try_exists(), Ok(false)) { RetryAction::Redownload } else { RetryAction::Reapply };
            (message, retry)
        }
    };
    Err(ApplyOutcome::Failed { message, retry })
}

#[cfg(any(all(windows, feature = "exe-updater"), test))]
fn discard_changed_file(path: &std::path::Path) {
    if let Err(e) = std::fs::remove_file(path) {
        if e.kind() != std::io::ErrorKind::NotFound {
            log::warn!("업데이트 설치 파일 삭제 실패: {e}");
        }
    }
}

// 재시작 판정은 OS 호출과 분리해 모든 개발 환경에서 같은 저널을 시험한다.
#[cfg(any(all(windows, feature = "exe-updater"), test))]
mod inflight {
    use super::UpdateNotes;
    use serde::{Deserialize, Serialize};

    #[derive(Clone, Debug, Deserialize, Serialize)]
    pub(super) struct InflightJournal {
        from: String,
        to: String,
        #[serde(default)]
        target_exe: String,
        #[serde(default)]
        notes: Vec<String>,
        attempts: u32,
        // 이번 설치가 결과 확인을 기다리는 동안만 참이다. 예전 저널은 시작할 때 이미 횟수를 올렸다.
        #[serde(default)]
        awaiting_restart: bool,
    }

    #[derive(Debug, PartialEq, Eq)]
    pub(super) enum Restart {
        Installed,
        Failed,
        OtherInstallation,
        Unchanged,
    }

    impl InflightJournal {
        pub(super) fn begin(from: String, to: &str, target_exe: String, notes: UpdateNotes, previous: Option<&Self>) -> Self {
            let attempts = previous.map_or(0, |j| j.failures_for(to, &target_exe));
            Self {
                from,
                to: to.into(),
                target_exe,
                notes: notes.highlights.into_iter().chain(notes.changes).collect(),
                attempts,
                awaiting_restart: true,
            }
        }

        // 입력 경로는 NSIS 채널을 확인한 뒤 canonicalize한 절대 경로다.
        fn matches_exe(&self, exe: &str) -> bool {
            !self.target_exe.is_empty() && self.target_exe.to_lowercase() == exe.to_lowercase()
        }

        fn failures_for(&self, to: &str, exe: &str) -> u32 {
            if self.to == to && (self.target_exe.is_empty() || self.matches_exe(exe)) {
                self.attempts
            } else {
                0
            }
        }

        pub(super) fn blocks_offer(&self, to: &str, nsis_exe: &str) -> bool {
            self.failures_for(to, nsis_exe) >= 2
        }

        #[cfg(all(windows, feature = "exe-updater"))]
        pub(super) fn blocks_current(&self, nsis_exe: &str) -> bool {
            self.blocks_offer(&self.to, nsis_exe)
        }

        #[cfg_attr(not(any(windows, test)), allow(dead_code))]
        pub(super) fn to_version(&self) -> &str {
            &self.to
        }

        /// 필수 복구 필드(`from`, `to`, `target_exe`, `attempts`, `awaiting_restart`)를 우선 직렬화한 뒤
        /// 남는 바이트 예산에 맞춰 `notes`를 절단해 `max_len` 이하를 보장한다(`B-18`).
        #[cfg_attr(not(any(windows, test)), allow(dead_code))]
        pub(super) fn to_compact_json_capped(&self, max_len: usize) -> Result<String, String> {
            let full = serde_json::to_string(self).map_err(|e| e.to_string())?;
            if full.len() <= max_len {
                return Ok(full);
            }
            let base = Self {
                notes: Vec::new(),
                ..self.clone()
            };
            let base_json = serde_json::to_string(&base).map_err(|e| e.to_string())?;
            if base_json.len() > max_len {
                return Err(format!("업데이트 진행 저널 필수 필드가 허용 상한({max_len}바이트)을 넘었어요"));
            }
            if base_json.len() == max_len {
                return Ok(base_json);
            }
            let mut fitted_notes = Vec::new();
            for line in &self.notes {
                let mut candidate = Self {
                    notes: fitted_notes.clone(),
                    ..base.clone()
                };
                candidate.notes.push(line.clone());
                let json = serde_json::to_string(&candidate).map_err(|e| e.to_string())?;
                if json.len() <= max_len {
                    fitted_notes.push(line.clone());
                } else {
                    // 남는 공간에 맞춰 한 줄을 안전하게 UTF-8 경계로 절단한다.
                    let mut truncated = line.clone();
                    while !truncated.is_empty() {
                        truncated.pop();
                        let mut partial = fitted_notes.clone();
                        if !truncated.is_empty() {
                            partial.push(format!("{truncated}…"));
                        }
                        let try_cand = Self { notes: partial, ..base.clone() };
                        if serde_json::to_string(&try_cand).map(|s| s.len() <= max_len).unwrap_or(false) {
                            if !truncated.is_empty() {
                                fitted_notes.push(format!("{truncated}…"));
                            }
                            break;
                        }
                    }
                    break;
                }
            }
            serde_json::to_string(&Self { notes: fitted_notes, ..base }).map_err(|e| e.to_string())
        }

        pub(super) fn record_failure(&mut self) {
            if self.awaiting_restart {
                self.attempts = self.attempts.saturating_add(1);
                self.awaiting_restart = false;
            }
        }

        pub(super) fn on_restart(&mut self, version: &str, nsis_exe: Option<&str>) -> Restart {
            if !nsis_exe.is_some_and(|exe| self.matches_exe(exe)) {
                return Restart::OtherInstallation;
            }
            if version == self.to {
                Restart::Installed
            } else if version == self.from && self.awaiting_restart {
                self.record_failure();
                Restart::Failed
            } else {
                Restart::Unchanged
            }
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateNoteItem {
    pub category: String,
    pub title: String,
    pub summary: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateNotes {
    pub highlights: Vec<String>,
    pub changes: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub items: Vec<UpdateNoteItem>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub total_count: Option<u32>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateProgress {
    pub percent: u8,
    pub downloaded_bytes: u64,
    pub total_bytes: u64,
    pub speed_bytes_per_sec: u64,
    pub eta_seconds: Option<u64>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateSteps {
    pub feed: String,
    pub download: String,
    pub verify: String,
    pub apply: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateError {
    pub step: String,
    pub message: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateSnapshot {
    pub revision: u64,
    pub offer_id: String,
    pub action_kind: String,
    pub status: String,
    pub channel: String,
    pub current_version: String,
    pub next_version: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub release_date: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub size_bytes: Option<u64>,
    pub signature_state: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub release_url: Option<String>,
    pub notes: UpdateNotes,
    pub progress: UpdateProgress,
    pub steps: UpdateSteps,
    pub error: Option<UpdateError>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateStateEnvelope {
    pub revision: u64,
    pub snapshot: Option<UpdateSnapshot>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateCheckFinishedPayload {
    pub request_id: String,
    pub outcome: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub retry_after_secs: Option<u64>,
}

impl UpdateSteps {
    #[cfg(any(
        target_os = "macos",
        all(windows, any(feature = "exe-updater", feature = "store-build")),
        test
    ))]
    pub fn for_status(status: &str, percent: u8) -> Self {
        match status {
            "downloading" => Self {
                feed: "done".into(),
                download: "active".into(),
                verify: "wait".into(),
                apply: "wait".into(),
            },
            "verifying" => Self {
                feed: "done".into(),
                download: "done".into(),
                verify: "active".into(),
                apply: "wait".into(),
            },
            "ready" => Self {
                feed: "done".into(),
                download: "done".into(),
                verify: "done".into(),
                apply: "wait".into(),
            },
            "applying" => Self {
                feed: "done".into(),
                download: "done".into(),
                verify: "done".into(),
                apply: "active".into(),
            },
            "error" if percent >= 100 => Self {
                feed: "done".into(),
                download: "done".into(),
                verify: "error".into(),
                apply: "wait".into(),
            },
            "error" => Self {
                feed: "done".into(),
                download: "error".into(),
                verify: "wait".into(),
                apply: "wait".into(),
            },
            _ => Self {
                feed: "done".into(),
                download: "wait".into(),
                verify: "wait".into(),
                apply: "wait".into(),
            },
        }
    }
}

pub fn current_state_envelope() -> UpdateStateEnvelope {
    CURRENT.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

#[cfg(any(target_os = "macos", all(windows, feature = "exe-updater")))]
pub fn current_state() -> Option<UpdateSnapshot> {
    CURRENT.lock().unwrap_or_else(|e| e.into_inner()).snapshot.clone()
}

pub fn get_update_check_result(request_id: &str) -> Option<UpdateCheckFinishedPayload> {
    CHECK_RESULTS
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .iter()
        .rfind(|entry| entry.request_id == request_id)
        .cloned()
}

#[cfg(any(target_os = "macos", windows))]
pub(super) fn record_and_emit_check_finished<R: Runtime>(app: &AppHandle<R>, payload: UpdateCheckFinishedPayload) {
    {
        let mut guard = CHECK_RESULTS.lock().unwrap_or_else(|e| e.into_inner());
        if guard.len() >= CHECK_RESULTS_CAPACITY {
            guard.pop_front();
        }
        guard.push_back(payload.clone());
    }
    if let Err(e) = crate::emit_to_labels(app, EVT_UPDATE_CHECK_FINISHED, payload, |label| {
        matches!(label, SETTINGS | UPDATE)
    }) {
        log::warn!("event=check_finished_emit outcome=failed err={}", e.to_string().chars().count());
    }
}

#[cfg(any(target_os = "macos", all(windows, any(feature = "exe-updater", feature = "store-build"))))]
pub(super) fn publish<R: Runtime>(app: &AppHandle<R>, revision: u64, snap: Option<UpdateSnapshot>) {
    let envelope = UpdateStateEnvelope {
        revision,
        snapshot: snap,
    };
    *CURRENT.lock().unwrap_or_else(|e| e.into_inner()) = envelope.clone();
    if let Err(e) = crate::emit_to_labels(app, EVT_UPDATE, envelope, |label| {
        matches!(label, POPOVER | SETTINGS | UPDATE)
    }) {
        log::warn!("event=update_snapshot_emit outcome=failed err={}", e.to_string().chars().count());
    }
    // 트레이 툴팁 첫 줄(새 버전)도 업데이트 상태가 바뀔 때 다시 계산한다.
    crate::notifier::refresh_tray_tooltip(app);
}

/// 트레이 툴팁·팝오버에 보일 새 버전. 후보가 있으면 팝업 억제·보류·미루기와 무관하게 돌려준다.
/// 빈 문자열은 "후보는 있지만 판을 모름"(Store가 대상 판을 알려 주지 않을 때)이다.
pub(crate) fn tray_update_version() -> Option<String> {
    let guard = CURRENT.lock().unwrap_or_else(|e| e.into_inner());
    let snap = guard.snapshot.as_ref()?;
    tray_version_of(&snap.status, &snap.channel, &snap.next_version)
}

/// 팝오버 `resolveTrayUpdateLine`과 같은 상태 목록.
const TRAY_LINE_STATUSES: [&str; 6] = ["available", "downloading", "verifying", "ready", "applying", "error"];

fn tray_version_of(status: &str, channel: &str, next_version: &str) -> Option<String> {
    if !TRAY_LINE_STATUSES.contains(&status) {
        return None;
    }
    let version = next_version.trim().trim_start_matches(['v', 'V']).trim();
    if version.bytes().any(|b| b.is_ascii_digit()) {
        Some(version.to_string())
    } else if channel == "win-store" {
        Some(String::new())
    } else {
        None
    }
}

#[cfg(test)]
#[test]
fn 트레이_새_버전은_판을_모르는_store_후보도_보인다() {
    assert_eq!(tray_version_of("available", "win-nsis", "v2.0.6"), Some("2.0.6".into()));
    assert_eq!(tray_version_of("applying", "win-store", "2.0.6"), Some("2.0.6".into()));
    assert_eq!(tray_version_of("available", "win-store", "—"), Some(String::new()));
    assert_eq!(tray_version_of("available", "mac", "—"), None);
    assert_eq!(tray_version_of("error", "win-nsis", ""), None);
    assert_eq!(tray_version_of("latest", "mac", "2.0.6"), None);
}

/// 트레이 클릭·설정 열기 같은 사용자 복귀 신호. 마지막 확인에서 5분이 지났으면 바로 조건부 확인을 한다.
pub fn note_user_return<R: Runtime>(_app: &AppHandle<R>) {
    #[cfg(any(target_os = "macos", all(windows, feature = "exe-updater")))]
    coordinator::note_user_return();
}

/// 트레이 아이콘 클릭(누름 해제·두 번 누름)인지. 마우스가 지나가기만 한 것은 아니다.
#[cfg(any(target_os = "macos", all(windows, feature = "exe-updater"), test))]
fn is_tray_user_click(event: &tauri::tray::TrayIconEvent) -> bool {
    use tauri::tray::{MouseButtonState, TrayIconEvent};
    matches!(
        event,
        TrayIconEvent::Click {
            button_state: MouseButtonState::Up,
            ..
        } | TrayIconEvent::DoubleClick { .. }
    )
}

#[cfg(any(target_os = "macos", windows))]
fn island<R: Runtime>(app: &AppHandle<R>, ev: IslandEvent) {
    let h = app.clone();
    let _ = app.run_on_main_thread(move || h.state::<Ink>().lock().island(ev));
}

#[cfg(any(target_os = "macos", all(windows, feature = "exe-updater"), test))]
pub fn validate_release_url(url: &str) -> bool {
    let trimmed = url.trim();
    trimmed.starts_with(RELEASE_URL_PREFIX)
        && !trimmed.chars().any(|c| c.is_control() || c.is_whitespace())
        && !trimmed.contains("..")
}

#[cfg(any(target_os = "macos", all(windows, feature = "exe-updater")))]
pub(super) fn open_external_url(url: &str) -> Result<(), String> {
    if !validate_release_url(url) {
        return Err("허용되지 않은 릴리스 노트 주소입니다".into());
    }
    #[cfg(windows)]
    let res = std::process::Command::new("explorer").arg(url).spawn();
    #[cfg(target_os = "macos")]
    let res = std::process::Command::new("/usr/bin/open").arg(url).spawn();
    res.map(|_| ()).map_err(|e| format!("브라우저 열기 실패: {e}"))
}

#[cfg(any(target_os = "macos", all(windows, feature = "exe-updater")))]
pub(super) fn open_window_with_focus<R: Runtime>(
    app: &AppHandle<R>,
    offer_id: String,
    ticket: scheduler::ShowTicket,
    focus: bool,
    probe: Arc<dyn PresentationProbe>,
) {
    ACTIVE_SHOW_TICKET.store(ticket.0, Ordering::Release);
    let h = app.clone();
    if let Err(e) = app.run_on_main_thread(move || {
        // P1 #4: 메인 스레드 진입 직후 티켓·후보·라이브 게이트를 다시 확인해 뒤늦은 자동 팝업/포커스 탈취를 막는다.
        if coordinator::is_stopping() || ACTIVE_SHOW_TICKET.load(Ordering::Acquire) != ticket.0 {
            coordinator::push_msg(coordinator::CoordMsg::ShowWindowResult {
                ticket,
                shown: false,
                blocked_gate: None,
            });
            return;
        }
        if !current_state().as_ref().is_some_and(|s| s.offer_id == offer_id) {
            coordinator::push_msg(coordinator::CoordMsg::ShowWindowResult {
                ticket,
                shown: false,
                blocked_gate: None,
            });
            return;
        }
        if !focus {
            let mode_idle = h.state::<Ink>().lock().mode() == ink_domain::mode::Mode::Idle;
            let locked = coordinator::os_locked_or_secure_now();
            let onboarding = coordinator::is_onboarding_open_now();
            let shortcut_cap = coordinator::is_shortcut_capture_now();
            let pres = probe.probe();
            if !mode_idle || locked || onboarding || shortcut_cap || pres == PresentationState::Blocked {
                let blocked_gate = scheduler::GateSnapshot {
                    mode_idle,
                    presentation: coordinator::to_gate_presentation(pres),
                    locked_or_secure: locked,
                    onboarding_open: onboarding,
                    shortcut_capture: shortcut_cap,
                };
                coordinator::push_msg(coordinator::CoordMsg::ShowWindowResult {
                    ticket,
                    shown: false,
                    blocked_gate: Some(blocked_gate),
                });
                return;
            }
        }

        let shown = show_offer_window(&h, focus, || !coordinator::is_stopping() && ACTIVE_SHOW_TICKET.load(Ordering::Acquire) == ticket.0);
        coordinator::push_msg(coordinator::CoordMsg::ShowWindowResult { ticket, shown, blocked_gate: None });
    }) {
        log::warn!("event=update_window_dispatch outcome=failed err={}", e.to_string().chars().count());
        coordinator::push_msg(coordinator::CoordMsg::ShowWindowResult {
            ticket,
            shown: false,
            blocked_gate: None,
        });
    }
}

#[cfg(any(target_os = "macos", all(windows, any(feature = "exe-updater", feature = "store-build"))))]
fn show_offer_window<R: Runtime>(h: &AppHandle<R>, focus: bool, valid: impl Fn() -> bool) -> bool {
    let dark = crate::chrome::is_dark_for_app(h);
    let monitors = crate::current_monitors();
    if let Some(w) = h.get_webview_window(UPDATE) {
        crate::chrome::apply_update_chrome(&w, dark);
        resync_reopened_update_window(h);
        let _ = h.emit_to(UPDATE, EVT_UPDATE, current_state_envelope());
        let target_mon = match (w.outer_position(), w.outer_size()) {
            (Ok(pos), Ok(sz)) => monitors
                .nearest(ink_domain::geometry::PhysPoint {
                    x: pos.x + sz.width as i32 / 2,
                    y: pos.y + sz.height as i32 / 2,
                })
                .or_else(|| monitors.primary()),
            _ => monitors.primary(),
        };
        if let Some(mon) = target_mon {
            let (want_w, want_h) = compute_update_window_size(mon.work, mon.scale);
            let _ = w.set_size(LogicalSize::new(want_w, want_h));
            let fits = w.is_visible().unwrap_or(false)
                && match (w.outer_position(), w.outer_size()) {
                    (Ok(pos), Ok(sz)) => {
                        window_fits_in_work_area(pos.x, pos.y, sz.width as i32, sz.height as i32, mon.work)
                    }
                    _ => false,
                };
            if !fits {
                let rect = crate::settings_window::centered_work_rect_phys(mon.work, want_w, want_h, mon.scale);
                position_update_window(&w, rect);
            }
        } else {
            let _ = w.center();
        }
        return show_update_window(&w, focus);
    }
    let (win_w, win_h, work_rect) = if let Some(mon) = monitors.primary() {
        let (ww, wh) = compute_update_window_size(mon.work, mon.scale);
        let rect = crate::settings_window::centered_work_rect_phys(mon.work, ww, wh, mon.scale);
        (ww, wh, Some(rect))
    } else {
        (UPDATE_WINDOW_W, UPDATE_WINDOW_H, None)
    };
    let mut builder = crate::app_window(h, UPDATE, WebviewUrl::App("index.html?view=update".into()))
        .title(tr(h, "plugin.window.update"))
        .inner_size(win_w, win_h)
        .resizable(false)
        .minimizable(false)
        .maximizable(false)
        .decorations(false)
        .shadow(true)
        .always_on_top(true)
        .visible(false);
    if work_rect.is_none() {
        builder = builder.center();
    }
    #[cfg(target_os = "macos")]
    {
        builder = builder.transparent(true);
    }
    #[cfg(not(target_os = "macos"))]
    {
        builder = builder.transparent(false);
    }
    match builder.build() {
        Ok(w) => {
            if !valid() {
                let _ = w.destroy();
                return false;
            }
            if let Some(rect) = work_rect {
                position_update_window(&w, rect);
            }
            crate::chrome::apply_update_chrome(&w, dark);
            let win_ref = w.clone();
            w.on_window_event(move |e| {
                if let WindowEvent::CloseRequested { api, .. } = e {
                    // 다운로드 중 닫기(X/Esc) 시에도 백그라운드 작업이 끊기지 않도록 숨김 처리하고 스케줄러에 알린다.
                    api.prevent_close();
                    hide_window(win_ref.app_handle());
                } else if matches!(e, WindowEvent::Destroyed) {
                    UPDATE_WINDOW_OPEN.store(false, Ordering::Release);
                    if let Some(sls) = win_ref.app_handle().try_state::<crate::surfaces::SelfLayoutStore>() {
                        sls.remove_label(crate::UPDATE);
                    }
                }
            });
            show_update_window(&w, focus)
        }
        Err(e) => {
            log::warn!("event=update_window_build outcome=failed err={}", e.to_string().chars().count());
            false
        }
    }
}

/// 숨겨 둔 업데이트 창을 다시 보이기 직전. 숨은 동안에는 핀·녹화 변화가 이 창으로 가지 않으므로
/// 먼저 열림으로 표시해 이제부터의 변화를 받게 한 뒤 지금 상태를 한 번 보낸다(설치 차단 판정이 옛 상태에 머물지 않게).
/// 표시에 실패하면 `show_update_window`가 닫힘으로 되돌린다. 서비스 잠금은 상태를 읽는 동안만 쥔다.
#[cfg(any(target_os = "macos", all(windows, any(feature = "exe-updater", feature = "store-build"))))]
fn resync_reopened_update_window<R: Runtime>(h: &AppHandle<R>) {
    UPDATE_WINDOW_OPEN.store(true, Ordering::Release);
    let Some(ink) = h.try_state::<Ink>() else { return };
    let st = ink.lock().state();
    let _ = h.emit_to(UPDATE, crate::EVT_STATE, &st);
}

#[cfg(any(target_os = "macos", all(windows, any(feature = "exe-updater", feature = "store-build"))))]
fn show_update_window<R: Runtime>(w: &tauri::WebviewWindow<R>, focus: bool) -> bool {
    if !focus {
        #[cfg(windows)]
        {
            let shown = w
                .hwnd()
                .is_ok_and(|hwnd| ink_platform_windows::events::set_window_shown(hwnd.0 as isize, true));
            UPDATE_WINDOW_OPEN.store(shown, Ordering::Release);
            return shown;
        }
        #[cfg(target_os = "macos")]
        {
            let shown = w
                .ns_window()
                .is_ok_and(ink_platform_macos::window::show_non_activating);
            UPDATE_WINDOW_OPEN.store(shown, Ordering::Release);
            return shown;
        }
        #[cfg(not(any(windows, target_os = "macos")))]
        {
            UPDATE_WINDOW_OPEN.store(false, Ordering::Release);
            return false;
        }
    }
    if let Err(e) = w.show() {
        log::warn!("event=popup_show outcome=failed err={}", e.to_string().chars().count());
        UPDATE_WINDOW_OPEN.store(false, Ordering::Release);
        return false;
    }
    UPDATE_WINDOW_OPEN.store(true, Ordering::Release);
    if focus {
        if let Err(e) = w.set_focus() {
            log::warn!("event=focus_requested outcome=failed err={}", e.to_string().chars().count());
        } else {
            log::info!("event=focus_requested outcome=ok");
        }
    }
    true
}

fn hide_update_webview<R: Runtime>(w: &tauri::WebviewWindow<R>) {
    UPDATE_WINDOW_OPEN.store(false, Ordering::Release);
    let _ = w.hide();
    #[cfg(windows)]
    if let Ok(hwnd) = w.hwnd() {
        // 자동 팝업(`focus == false`)은 `tao`의 `WindowFlags::VISIBLE`을 갱신하지 않는
        // Win32 `SetWindowPos(SWP_SHOWWINDOW | SWP_NOACTIVATE)`로 표시되므로,
        // `w.hide()`가 `diff == empty`로 조기 반환되더라도 확실히 숨기도록 Win32 `SW_HIDE`를 함께 호출한다.
        ink_platform_windows::events::set_window_shown(hwnd.0 as isize, false);
    }
}

#[cfg(any(target_os = "macos", all(windows, feature = "exe-updater")))]
pub(super) fn hide_window_only<R: Runtime>(app: &AppHandle<R>) {
    UPDATE_WINDOW_OPEN.store(false, Ordering::Release);
    ACTIVE_SHOW_TICKET.store(0, Ordering::Release);
    let h = app.clone();
    let _ = app.run_on_main_thread(move || {
        if let Some(w) = h.get_webview_window(UPDATE) {
            hide_update_webview(&w);
        }
    });
}

/// 수동으로 현재 업데이트 제안이나 Store 안내를 연다.
pub fn open_window<R: Runtime>(_app: &AppHandle<R>) {
    #[cfg(any(target_os = "macos", all(windows, feature = "exe-updater")))]
    {
        if current_state().is_some() {
            coordinator::push_msg(coordinator::CoordMsg::OpenManualWindow);
        }
    }
    #[cfg(all(windows, feature = "store-build"))]
    store::open_window(_app);
}

pub fn hide_window<R: Runtime>(app: &AppHandle<R>) {
    UPDATE_WINDOW_OPEN.store(false, Ordering::Release);
    #[cfg(any(target_os = "macos", all(windows, feature = "exe-updater")))]
    ACTIVE_SHOW_TICKET.store(0, Ordering::Release);
    let h = app.clone();
    let _ = app.run_on_main_thread(move || {
        if let Some(w) = h.get_webview_window(UPDATE) {
            hide_update_webview(&w);
        }
    });
    #[cfg(any(target_os = "macos", all(windows, feature = "exe-updater")))]
    coordinator::push_msg(coordinator::CoordMsg::HidePopup);
}

#[cfg(target_os = "macos")]
pub(super) fn prune_installed_updates<R: Runtime>(app: &AppHandle<R>) {
    use ink_platform_macos::updater;
    let (Some(bundle), Ok(cache)) = (updater::current_bundle(), app.path().app_cache_dir()) else { return };
    if bundle.starts_with(&cache) {
        return;
    }
    if let Err(e) = updater::prune_installed_updates(&cache, &app.package_info().version.to_string()) {
        log::warn!("event=prune_updates outcome=failed err={}", e.to_string().chars().count());
    }
}

/// 앱 시작 시 채널·기능 플래그에 따라 자동 업데이트 스케줄러(또는 Store 무통신 하우스키핑)를 시작한다.
pub fn schedule<R: Runtime>(app: &AppHandle<R>, probe: Arc<dyn PresentationProbe>) {
    #[cfg(all(windows, not(feature = "exe-updater")))]
    {
        #[cfg(feature = "store-build")]
        store::start(app, probe);
        #[cfg(not(feature = "store-build"))]
        let _ = probe;
        let app = app.clone();
        std::thread::Builder::new()
            .name("ink-store-housekeep".into())
            .spawn(move || {
                std::thread::sleep(std::time::Duration::from_secs(4));
                windows_store_stub::startup_housekeeping(&app);
            })
            .ok();
    }
    #[cfg(any(target_os = "macos", all(windows, feature = "exe-updater")))]
    {
        coordinator::start(app.clone(), probe);
        // 트레이 아이콘 처리기(팝오버·설정)는 그대로 두고, 전역 듣기로 클릭만 사용자 복귀 신호로 받는다.
        app.on_tray_icon_event(|_, event| {
            if is_tray_user_click(&event) {
                coordinator::note_user_return();
            }
        });
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    {
        let _ = (app, probe);
    }
}

pub fn check_with_request<R: Runtime>(app: &AppHandle<R>, manual: bool, request_id: Option<String>) {
    #[cfg(all(windows, not(feature = "exe-updater")))]
    {
        #[cfg(feature = "store-build")]
        if manual && store::manual_check(request_id.clone()) { return; }
        windows_store_stub::check(app, manual, request_id);
    }

    #[cfg(any(target_os = "macos", all(windows, feature = "exe-updater")))]
    {
        let _ = app;
        if manual {
            coordinator::push_msg(coordinator::CoordMsg::ManualCheck(request_id));
        }
    }

    #[cfg(not(any(windows, target_os = "macos")))]
    {
        let _ = (app, manual, request_id);
    }
}

pub fn install<R: Runtime>(_app: &AppHandle<R>, expected_offer_id: Option<String>) {
    let _ = &expected_offer_id;
    #[cfg(any(target_os = "macos", all(windows, feature = "exe-updater")))]
    coordinator::push_msg(coordinator::CoordMsg::RequestTransfer { expected_offer_id });
    #[cfg(all(windows, feature = "store-build"))]
    store::request_install(_app, expected_offer_id);
}

/// Microsoft Store 판의 [Store 열기]. 다른 판에서는 아무것도 하지 않는다.
pub fn open_store<R: Runtime>(_app: &AppHandle<R>) -> Result<(), String> {
    #[cfg(all(windows, feature = "store-build"))]
    { store::open_store(_app) }
    #[cfg(not(all(windows, feature = "store-build")))]
    { Ok(()) }
}

pub fn relaunch<R: Runtime>(_app: &AppHandle<R>, expected_offer_id: Option<String>) {
    let _ = &expected_offer_id;
    #[cfg(any(target_os = "macos", all(windows, feature = "exe-updater")))]
    coordinator::push_msg(coordinator::CoordMsg::RequestRelaunch { expected_offer_id });
}

pub fn cancel_transfer<R: Runtime>(_app: &AppHandle<R>) {
    #[cfg(any(target_os = "macos", all(windows, feature = "exe-updater")))]
    coordinator::push_msg(coordinator::CoordMsg::CancelTransfer);
}

pub fn snooze<R: Runtime>(_app: &AppHandle<R>) {
    #[cfg(any(target_os = "macos", all(windows, feature = "exe-updater")))]
    coordinator::push_msg(coordinator::CoordMsg::SnoozeToday);
}

pub fn open_release_notes<R: Runtime>(_app: &AppHandle<R>) {
    #[cfg(any(target_os = "macos", all(windows, feature = "exe-updater")))]
    coordinator::push_msg(coordinator::CoordMsg::OpenReleaseNotes);
}

pub fn set_auto_enabled<R: Runtime>(_app: &AppHandle<R>, enabled: bool) {
    let _ = enabled;
    #[cfg(any(target_os = "macos", all(windows, feature = "exe-updater")))]
    coordinator::push_msg(coordinator::CoordMsg::AutoEnabled(enabled));
}

/// 설정 파일이 잠겨 읽기 전용으로 시작했다가 다시 쓸 수 있게 되었음을 업데이트 조정자에 알린다(확인 기록 저장 재개).
pub fn set_store_writable<R: Runtime>(_app: &AppHandle<R>) {
    #[cfg(any(target_os = "macos", all(windows, feature = "exe-updater")))]
    coordinator::push_msg(coordinator::CoordMsg::StoreWritable);
}

pub fn set_onboarding_open<R: Runtime>(_app: &AppHandle<R>, open: bool) {
    let _ = open;
    #[cfg(any(target_os = "macos", all(windows, feature = "exe-updater")))]
    coordinator::set_onboarding_open_flag(open);
    #[cfg(all(windows, feature = "store-build"))]
    store::ONBOARDING_OPEN.store(open, Ordering::Release);
}

pub fn set_shortcut_capture<R: Runtime>(_app: &AppHandle<R>, active: bool) {
    let _ = active;
    #[cfg(any(target_os = "macos", all(windows, feature = "exe-updater")))]
    coordinator::set_shortcut_capture_flag(active);
    #[cfg(all(windows, feature = "store-build"))]
    store::SHORTCUT_CAPTURE.store(active, Ordering::Release);
}

pub fn on_mode_idle<R: Runtime>(_app: &AppHandle<R>, idle: bool) {
    let _ = idle;
    #[cfg(any(target_os = "macos", all(windows, feature = "exe-updater")))]
    coordinator::set_mode_idle_flag(idle);
}

pub fn on_system_event<R: Runtime>(_app: &AppHandle<R>, ev: SystemEvent) {
    let _ = ev;
    #[cfg(any(target_os = "macos", all(windows, feature = "exe-updater")))]
    coordinator::handle_system_event(ev);
}

pub fn begin_shutdown<R: Runtime>(_app: &AppHandle<R>) {
    #[cfg(any(target_os = "macos", all(windows, feature = "exe-updater")))]
    coordinator::begin_shutdown();
    #[cfg(all(windows, feature = "store-build"))]
    store::stop();
}

pub fn flush_shutdown<R: Runtime>(_app: &AppHandle<R>) {
    #[cfg(any(target_os = "macos", all(windows, feature = "exe-updater")))]
    coordinator::flush_shutdown();
}

#[cfg(all(windows, test))]
use ink_platform_windows::time::local_date as local_today;

#[cfg(all(target_os = "macos", test))]
fn local_today() -> String {
    let now = ink_platform_macos::local_time();
    format!("{:04}-{:02}-{:02}", now.year, now.month, now.day)
}

#[cfg(all(not(any(windows, target_os = "macos")), test))]
use crate::today as local_today;

#[cfg(test)]
fn allow_auto_popup(snooze: &str, today: &str) -> bool {
    snooze != today
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(any(target_os = "macos", all(windows, any(feature = "exe-updater", feature = "store-build"))))]
    #[test]
    fn 숨겨_둔_업데이트_창을_다시_열면_열림으로_표시한_뒤_지금_상태를_보낸다() {
        use tauri::Listener;

        let world = ink_platform_fake::FakeWorld::new();
        let mut svc = ink_app::InkService::new(world.ports(), ink_domain::shortcuts::Platform::Win, "test");
        svc.start();
        let app = tauri::test::mock_app();
        app.manage(Ink(Mutex::new(svc)));
        let update_win = tauri::WebviewWindowBuilder::new(&app, UPDATE, tauri::WebviewUrl::default())
            .build()
            .expect("update test window");
        let (tx, rx) = std::sync::mpsc::channel();
        update_win.listen(crate::EVT_STATE, move |event| {
            tx.send(event.payload().to_owned()).unwrap();
        });

        // 창을 닫아 숨긴 동안에는 상태 변화가 걸러진다
        UPDATE_WINDOW_OPEN.store(false, Ordering::Release);
        resync_reopened_update_window(app.handle());

        assert!(is_window_open(), "다시 여는 순간부터 상태 변화를 받아야 한다");
        let payload = rx.try_recv().expect("다시 열 때 지금 상태를 한 번 받아야 한다");
        assert!(payload.contains("\"pins\""), "앱 상태 형식이어야 한다: {payload}");
        UPDATE_WINDOW_OPEN.store(false, Ordering::Release);
    }

    #[test]
    fn 트레이_아이콘을_누르면_사용자_복귀로_보고_지나가기는_무시한다() {
        use tauri::tray::{MouseButton, MouseButtonState, TrayIconEvent, TrayIconId};
        let id = TrayIconId::new("main");
        let position = tauri::PhysicalPosition::new(0.0, 0.0);
        let rect = tauri::Rect::default();
        let click = |button_state| TrayIconEvent::Click {
            id: id.clone(),
            position,
            rect,
            button: MouseButton::Left,
            button_state,
        };
        assert!(is_tray_user_click(&click(MouseButtonState::Up)));
        assert!(!is_tray_user_click(&click(MouseButtonState::Down)));
        assert!(is_tray_user_click(&TrayIconEvent::DoubleClick {
            id: id.clone(),
            position,
            rect,
            button: MouseButton::Left,
        }));
        assert!(!is_tray_user_click(&TrayIconEvent::Enter { id, position, rect }));
    }

    #[test]
    fn 설치_파일은_읽기_오류에서_보존하고_해시가_달라야_삭제한다() {
        use ink_domain::i18n::Lang;
        use scheduler::{ApplyOutcome, RetryAction};
        let path = std::env::temp_dir().join(format!("shookshok-staged-hash-{}", std::process::id()));
        let fixture = b"verified download";
        std::fs::write(&path, fixture).unwrap();

        let read_failure = verify_staged_hash(Lang::Ko, &path, "abcd", Err("파일 사용 중".into()));
        assert!(matches!(read_failure, Err(ApplyOutcome::Failed { retry: RetryAction::Reapply, .. })));
        assert_eq!(std::fs::read(&path).unwrap(), fixture);
        assert_eq!(verify_staged_hash(Lang::Ko, &path, "abcd", Ok("ABCD".into())), Ok(()));
        assert_eq!(std::fs::read(&path).unwrap(), fixture);

        let mismatch = verify_staged_hash(Lang::Ko, &path, "abcd", Ok("dcba".into()));
        assert!(matches!(mismatch, Err(ApplyOutcome::Failed { retry: RetryAction::Redownload, .. })));
        assert!(!path.exists());
        let missing = verify_staged_hash(Lang::Ko, &path, "abcd", Err("파일 없음".into()));
        assert!(matches!(missing, Err(ApplyOutcome::Failed { retry: RetryAction::Redownload, .. })));
    }

    #[test]
    fn 영어_설정에서_업데이트_보류와_오류_안내에_한글이_없다() {
        use ink_domain::i18n::Lang;
        use scheduler::ApplyOutcome;
        let keys = [
            "update.busyKeepReady",
            "update.devBundle",
            "update.portableSaved",
            "update.error.applyStart",
            "update.error.cacheDir",
            "update.error.downloadAborted",
            "update.error.downloadSpawn",
            "update.error.feedExpired",
            "update.error.hashChanged",
            "update.error.integrityChanged",
            "update.error.launchInstaller",
            "update.error.missingStaged",
            "update.error.noOffer",
            "update.error.nsisOnly",
            "update.error.portableReveal",
            "update.error.preapplySpawn",
            "update.error.rateLimitedHold",
            "update.error.readInstaller",
            "update.error.saveSeqInstall",
            "update.error.saveSeqReplace",
            "update.error.verifyFeedHold",
            "update.fetch.cancelled",
            "update.fetch.captivePortal",
            "update.fetch.disallowedHost",
            "update.fetch.httpStatus",
            "update.fetch.invalidFeedUrl",
            "update.fetch.invalidUrl",
            "update.fetch.rateLimited",
            "update.fetch.sizeMismatch",
            "update.fetch.storage",
            "update.fetch.timeout",
            "update.fetch.tooLarge",
            "update.fetch.transport",
            "update.fetch.verifyFailed",
        ];
        for key in keys {
            let ko = crate::tr_for(Lang::Ko, key);
            let en = crate::tr_for(Lang::En, key);
            assert_ne!(ko, key, "ko missing: {key}");
            assert_ne!(en, key, "en missing: {key}");
            assert!(!en.chars().any(|c| ('가'..='힣').contains(&c)), "en has hangul for {key}: {en}");
        }
        assert!(!crate::tr_for(Lang::Ko, "update.error.nsisOnly").contains("NSIS"));
        let path = std::env::temp_dir().join(format!("shookshok-staged-en-{}", std::process::id()));
        std::fs::write(&path, b"fixture").unwrap();
        let err = verify_staged_hash(Lang::En, &path, "abcd", Ok("dcba".into())).unwrap_err();
        if let ApplyOutcome::Failed { message, .. } = err {
            assert!(!message.chars().any(|c| ('가'..='힣').contains(&c)), "en has hangul: {message}");
        } else {
            panic!("expected ApplyOutcome::Failed");
        }
    }

    #[test]
    fn 지역_날짜는_연월일_형식이다() {
        let date = local_today();
        assert_eq!(date.len(), 10);
        for (i, byte) in date.bytes().enumerate() {
            if matches!(i, 4 | 7) {
                assert_eq!(byte, b'-');
            } else {
                assert!(byte.is_ascii_digit());
            }
        }
        assert!((1..=12).contains(&date[5..7].parse::<u8>().unwrap()));
        assert!((1..=31).contains(&date[8..].parse::<u8>().unwrap()));
    }

    #[test]
    fn 지역_자정이_지나면_자동_팝업을_다시_허용한다() {
        assert!(!allow_auto_popup("2026-11-30", "2026-11-30"));
        assert!(allow_auto_popup("2026-11-30", "2026-12-01"));
        assert!(allow_auto_popup("", "2026-11-30"));
    }

    const EXE: &str = r"C:\Apps\Shookshok.exe";

    fn begin_install(to: &str, previous: Option<&inflight::InflightJournal>) -> inflight::InflightJournal {
        inflight::InflightJournal::begin(
            "1.0.0".into(),
            to,
            EXE.into(),
            UpdateNotes {
                highlights: vec!["새 기능".into()],
                changes: vec!["오류 수정".into()],
                ..Default::default()
            },
            previous,
        )
    }

    #[test]
    fn 옛_저널은_읽되_경로_확인_없이_완료하지_않는다() {
        let mut legacy: inflight::InflightJournal = serde_json::from_str(r#"{"from":"1.0.0","to":"1.1.0","attempts":2}"#).unwrap();
        assert_eq!(legacy.on_restart("1.1.0", Some(EXE)), inflight::Restart::OtherInstallation);
        assert!(legacy.blocks_offer("1.1.0", EXE));
        assert!(!legacy.blocks_offer("1.2.0", EXE));
    }

    #[test]
    fn 저널에_실행_경로와_노트를_저장하고_같은_설치만_완료한다() {
        let journal = begin_install("1.1.0", None);
        let raw = serde_json::to_value(journal).unwrap();
        assert_eq!(raw["target_exe"], EXE);
        assert_eq!(raw["notes"], serde_json::json!(["새 기능", "오류 수정"]));
        assert_eq!(raw["attempts"], 0);

        let mut restored: inflight::InflightJournal = serde_json::from_value(raw).unwrap();
        assert_eq!(restored.on_restart("1.1.0", None), inflight::Restart::OtherInstallation);
        assert_eq!(restored.on_restart("1.0.0", Some(r"D:\Other\Shookshok.exe")), inflight::Restart::OtherInstallation);
        assert_eq!(restored.on_restart("1.1.0", Some(r"D:\Other\Shookshok.exe")), inflight::Restart::OtherInstallation);
        assert_eq!(restored.on_restart("1.1.0", Some(r"c:\apps\SHOOKSHOK.exe")), inflight::Restart::Installed);
    }

    #[test]
    fn 같은_설치에서_같은_판이_두_번_실패해야_자동_제안을_멈춘다() {
        use inflight::Restart;
        let mut first = begin_install("1.1.0", None);
        assert_eq!(first.on_restart("1.0.0", Some(EXE)), Restart::Failed);
        let raw = serde_json::to_value(&first).unwrap();
        assert_eq!(raw["attempts"], 1);
        let mut first: inflight::InflightJournal = serde_json::from_value(raw).unwrap();
        assert_eq!(first.on_restart("1.0.0", Some(EXE)), Restart::Unchanged);
        assert!(!first.blocks_offer("1.1.0", EXE));

        let mut retry = begin_install("1.1.0", Some(&first));
        assert_eq!(retry.on_restart("1.0.0", Some(EXE)), Restart::Failed);
        assert!(retry.blocks_offer("1.1.0", EXE));
        assert!(!retry.blocks_offer("1.1.0", r"D:\Other\Shookshok.exe"));
        assert!(!retry.blocks_offer("1.2.0", EXE));
        assert_eq!(serde_json::to_value(begin_install("1.2.0", Some(&retry))).unwrap()["attempts"], 0);
    }

    #[test]
    fn inflight_저널은_필수_필드_우선_직렬화로_2000바이트를_넘지_않는다() {
        let huge = inflight::InflightJournal::begin(
            "1.0.0".into(),
            "1.1.0",
            EXE.into(),
            UpdateNotes {
                highlights: vec!["a".repeat(1500), "b".repeat(1500)],
                changes: vec!["c".repeat(1500)],
                ..Default::default()
            },
            None,
        );
        let compact = huge.to_compact_json_capped(2000).unwrap();
        assert!(compact.len() <= 2000, "compact json len={}", compact.len());
        let parsed: inflight::InflightJournal = serde_json::from_str(&compact).unwrap();
        assert_eq!(parsed.to_version(), "1.1.0");

        let oversized_path = inflight::InflightJournal::begin("1.0.0".into(), "1.1.0", "X".repeat(2100), UpdateNotes::default(), None);
        assert!(oversized_path.to_compact_json_capped(2000).is_err());
    }

    #[test]
    fn 릴리스_노트_외부_주소는_공식_저장소_https만_허용한다() {
        assert!(validate_release_url("https://github.com/djqanrudgns12/screen-ink/releases/tag/v1.1.0"));
        assert!(!validate_release_url("https://evil.example.com/screen-ink"));
        assert!(!validate_release_url("http://github.com/djqanrudgns12/screen-ink/releases"));
        assert!(!validate_release_url("file:///C:/Windows/System32/calc.exe"));
        assert!(!validate_release_url("https://github.com/djqanrudgns12/screen-ink/releases/../evil"));
        assert!(!validate_release_url("https://github.com/djqanrudgns12/screen-ink/releases\nfoo"));
    }

    #[test]
    fn 업데이트_스냅숏_직렬화가_ui_계약과_일치한다() {
        let snap = UpdateSnapshot {
            revision: 3,
            offer_id: "win:10:1.1.0:nsis:abc".into(),
            action_kind: "install".into(),
            status: "downloading".into(),
            channel: "win-exe".into(),
            current_version: "1.0.0".into(),
            next_version: "1.1.0".into(),
            release_date: Some("2026-12-05".into()),
            size_bytes: Some(7759462),
            signature_state: "trusted".into(),
            release_url: Some("https://github.com/djqanrudgns12/screen-ink/releases/tag/v1.1.0".into()),
            notes: UpdateNotes {
                highlights: vec!["기능 1".into()],
                changes: vec!["수정 1".into()],
                items: vec![UpdateNoteItem {
                    category: "feature".into(),
                    title: "새 기능".into(),
                    summary: "한 줄 설명".into(),
                }],
                total_count: Some(5),
            },
            progress: UpdateProgress {
                percent: 66,
                downloaded_bytes: 5121245,
                total_bytes: 7759462,
                speed_bytes_per_sec: 3565158,
                eta_seconds: Some(1),
            },
            steps: UpdateSteps::for_status("downloading", 66),
            error: None,
        };
        let v = serde_json::to_value(&snap).unwrap();
        assert_eq!(v["revision"], 3);
        assert_eq!(v["offerId"], "win:10:1.1.0:nsis:abc");
        assert_eq!(v["actionKind"], "install");
        assert_eq!(v["currentVersion"], "1.0.0");
        assert_eq!(v["nextVersion"], "1.1.0");
        assert_eq!(v["releaseDate"], "2026-12-05");
        assert_eq!(v["sizeBytes"], 7759462);
        assert_eq!(v["signatureState"], "trusted");
        assert_eq!(v["progress"]["downloadedBytes"], 5121245);
        assert_eq!(v["steps"]["download"], "active");
        assert_eq!(v["steps"]["verify"], "wait");
        assert_eq!(v["notes"]["items"][0]["category"], "feature");
        assert_eq!(v["notes"]["totalCount"], 5);
    }

    #[test]
    fn 작은_화면에서_업데이트_창은_작업_영역_안으로_줄어들고_네_변_포함을_검사한다() {
        use ink_domain::geometry::PhysRect;

        assert_eq!(
            compute_update_window_size(PhysRect::new(0, 0, 1920, 1040), 1.0),
            (548.0, 304.0)
        );
        assert_eq!(
            compute_update_window_size(PhysRect::new(0, 0, 1366, 718), 1.25),
            (548.0, 304.0)
        );

        for (work, scale) in [
            (PhysRect::new(0, 0, 1280, 660), 1.5),
            (PhysRect::new(0, 0, 1280, 720), 2.0),
            (PhysRect::new(-1280, -200, 1280, 660), 1.5),
            (PhysRect::new(0, 0, 600, 400), 2.0),
        ] {
            let (w, h) = compute_update_window_size(work, scale);
            let avail_w = f64::from(work.w) / scale;
            let avail_h = f64::from(work.h) / scale;
            assert!(w <= avail_w, "w={w} > avail_w={avail_w}");
            assert!(h <= avail_h, "h={h} > avail_h={avail_h}");
            let placed = crate::settings_window::centered_work_rect_phys(work, w, h, scale);
            assert!(window_fits_in_work_area(
                placed.x, placed.y, placed.w, placed.h, work
            ));
        }

        // 비정상 배율은 1.0으로 안전하게 폴백한다.
        for bad_scale in [0.0, f64::NAN] {
            let (w, h) = compute_update_window_size(PhysRect::new(0, 0, 1280, 660), bad_scale);
            assert!((1.0..=548.0).contains(&w) && (1.0..=304.0).contains(&h));
        }

        // 중심은 작업 영역 안이지만 하단·우측이 잘리면 false여야 한다.
        let work = PhysRect::new(0, 0, 1280, 660);
        assert!(!window_fits_in_work_area(468, 200, 344, 516, work));
        assert!(!window_fits_in_work_area(1000, 100, 344, 400, work));
        assert!(window_fits_in_work_area(468, 12, 516, 636, work));
        assert!(!window_fits_in_work_area(
            -1290,
            -200,
            344,
            400,
            PhysRect::new(-1280, -200, 1280, 660)
        ));
    }
}
