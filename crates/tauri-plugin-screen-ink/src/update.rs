//! 자동 업데이트 흐름(R2-UPD) 및 이동형 업데이트 플로팅 팝업(`ink-update`) 상태·창 관리.
//!
//! - 확인·다운로드·서명 검증은 **서비스 잠금 밖** 뒤 스레드에서 실행하고,
//!   진행 상태는 `screen-ink://update` 이벤트(`UpdateSnapshot`)로 실시간 발행한다.
//! - 맥: `ink_platform_macos::updater` (`/usr/bin/curl` · `shasum` · `codesign` · DR 일치 검증).
//! - Windows (`exe-updater` feature): `ink_platform_windows::updater` (`latest-win-exe.json` · minisign · SHA-256 · WinVerifyTrust · NSIS).
//! - Windows Store (`!exe-updater` 기본): 네트워크·외부 업데이터 코드가 전혀 컴파일되지 않는 무통신 스텁.

use crate::{tr, Ink, EVT_UPDATE, UPDATE};
use ink_app::{IslandEvent, IslandKind};
#[cfg(not(windows))]
use ink_domain::mode::Mode;
use serde::Serialize;
#[cfg(any(not(windows), feature = "exe-updater"))]
use std::sync::atomic::AtomicBool;
#[cfg(not(windows))]
use std::sync::atomic::Ordering;
use std::sync::Mutex;
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager, Runtime, WebviewUrl, WindowEvent};

pub const ACTION_CHECK: &str = "update.check";
pub const ACTION_OPEN: &str = "update.open";
pub const ACTION_INSTALL: &str = "update.install";
pub const ACTION_RELAUNCH: &str = "update.relaunch";
pub const ACTION_RETRY: &str = "update.retry";
pub const ACTION_SNOOZE: &str = "update.snooze";
pub const ACTION_HIDE: &str = "update.hide";
pub const ACTION_OPEN_NOTES: &str = "update.openReleaseNotes";

#[cfg(not(windows))]
const FIRST_DELAY: Duration = Duration::from_secs(600);
#[cfg(not(windows))]
const EVERY: Duration = Duration::from_secs(24 * 3600);
#[cfg(not(windows))]
const RETRY: Duration = Duration::from_secs(300);

const UPDATE_WINDOW_W: f64 = 344.0;
const UPDATE_WINDOW_H: f64 = 516.0;
#[cfg(any(not(windows), feature = "exe-updater", test))]
const RELEASE_URL_PREFIX: &str = "https://github.com/djqanrudgns12/screen-ink/";

#[cfg(any(not(windows), feature = "exe-updater"))]
static CHECKING: AtomicBool = AtomicBool::new(false);
static CURRENT: Mutex<Option<UpdateSnapshot>> = Mutex::new(None);

// 재시작 판정은 OS 호출과 분리해 모든 개발 환경에서 같은 저널을 시험한다.
#[cfg(any(all(windows, feature = "exe-updater"), test))]
mod inflight {
    use super::UpdateNotes;
    use serde::{Deserialize, Serialize};

    #[derive(Debug, Deserialize, Serialize)]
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

#[cfg(all(windows, feature = "exe-updater"))]
mod windows;
#[cfg(all(windows, feature = "exe-updater"))]
pub use windows::check;

#[cfg(all(windows, not(feature = "exe-updater")))]
mod windows_store_stub;
#[cfg(all(windows, not(feature = "exe-updater")))]
pub use windows_store_stub::check;

#[cfg(target_os = "macos")]
static OFFERED_MAC: Mutex<Option<ink_platform_macos::updater::Feed>> = Mutex::new(None);
#[cfg(target_os = "macos")]
static STAGED_MAC: Mutex<Option<ink_platform_macos::updater::Staged>> = Mutex::new(None);
#[cfg(target_os = "macos")]
static INSTALLING_MAC: AtomicBool = AtomicBool::new(false);

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateNotes {
    pub highlights: Vec<String>,
    pub changes: Vec<String>,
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

impl UpdateSteps {
    #[cfg(any(not(windows), feature = "exe-updater", test))]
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

pub fn current_state() -> Option<UpdateSnapshot> {
    CURRENT.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

#[cfg(any(not(windows), feature = "exe-updater"))]
pub(super) fn publish<R: Runtime>(app: &AppHandle<R>, snap: UpdateSnapshot) {
    *CURRENT.lock().unwrap_or_else(|e| e.into_inner()) = Some(snap.clone());
    if let Err(e) = app.emit(EVT_UPDATE, snap) {
        log::warn!("업데이트 상태 이벤트 전송 실패: {e}");
    }
}

#[cfg(windows)]
fn record_coexistence_notice<R: Runtime>(app: &AppHandle<R>) {
    let result = app.state::<Ink>().lock().save_update_record(ink_app::package::UpdateRecord::CoexistenceNotified);
    if let Err(e) = result {
        log::warn!("업데이트 중복 설치 안내 기록 저장 실패: {e}");
    }
}

#[cfg(any(not(windows), feature = "exe-updater"))]
fn auto_on<R: Runtime>(app: &AppHandle<R>) -> bool {
    app.state::<Ink>().lock().settings().bool("update.auto")
}

fn island<R: Runtime>(app: &AppHandle<R>, ev: IslandEvent) {
    let h = app.clone();
    let _ = app.run_on_main_thread(move || h.state::<Ink>().lock().island(ev));
}

#[cfg(any(not(windows), feature = "exe-updater", test))]
pub fn validate_release_url(url: &str) -> bool {
    let trimmed = url.trim();
    trimmed.starts_with(RELEASE_URL_PREFIX)
        && !trimmed.chars().any(|c| c.is_control() || c.is_whitespace())
        && !trimmed.contains("..")
}

#[cfg(any(not(windows), feature = "exe-updater"))]
pub(super) fn open_external_url(url: &str) -> Result<(), String> {
    if !validate_release_url(url) {
        return Err("허용되지 않은 릴리스 노트 주소입니다".into());
    }
    #[cfg(windows)]
    let res = std::process::Command::new("explorer").arg(url).spawn();
    #[cfg(target_os = "macos")]
    let res = std::process::Command::new("/usr/bin/open").arg(url).spawn();
    #[cfg(all(not(windows), not(target_os = "macos")))]
    let res = std::process::Command::new("xdg-open").arg(url).spawn();
    res.map(|_| ()).map_err(|e| format!("브라우저 열기 실패: {e}"))
}

/// 이동형 업데이트 플로팅 창(`ink-update`)을 연다. 이미 있으면 앞으로 가져온다.
/// **`Ink` 잠금 밖에서만 부른다(Windows WebView2 생성 교착 회피).**
pub fn open_window<R: Runtime>(app: &AppHandle<R>) {
    let h = app.clone();
    if let Err(e) = app.run_on_main_thread(move || {
        let dark = crate::chrome::is_dark_for_app(&h);
        if let Some(w) = h.get_webview_window(UPDATE) {
            crate::chrome::apply_update_chrome(&w, dark);
            show_update_window(&w);
            if let Some(snap) = current_state() {
                if let Err(e) = w.emit(EVT_UPDATE, snap) {
                    log::warn!("업데이트 팝업에 상태 전송 실패: {e}");
                }
            }
            return;
        }
        let mut builder = crate::app_window(&h, UPDATE, WebviewUrl::App("index.html?view=update".into()))
            .title(tr(&h, "plugin.window.update"))
            .inner_size(UPDATE_WINDOW_W, UPDATE_WINDOW_H)
            .resizable(false)
            .minimizable(false)
            .maximizable(false)
            .decorations(false)
            .shadow(true)
            .always_on_top(true)
            .visible(false)
            .center();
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
                crate::chrome::apply_update_chrome(&w, dark);
                let win_ref = w.clone();
                w.on_window_event(move |e| {
                    if let WindowEvent::CloseRequested { api, .. } = e {
                        // 다운로드 중 닫기(X/Esc) 시에도 백그라운드 작업이 끊기지 않도록 숨김 처리한다.
                        api.prevent_close();
                        let _ = win_ref.hide();
                    }
                });
                show_update_window(&w);
            }
            Err(e) => log::warn!("업데이트 팝업 창을 만들지 못했습니다: {e}"),
        }
    }) {
        log::warn!("업데이트 팝업 열기를 메인 스레드에 전달하지 못했습니다: {e}");
    }
}

fn show_update_window<R: Runtime>(w: &tauri::WebviewWindow<R>) {
    if let Err(e) = w.show() {
        log::warn!("업데이트 팝업 표시 실패: {e}");
        return;
    }
    log::info!("업데이트 팝업 표시 요청 성공");
    if let Err(e) = w.set_focus() {
        log::warn!("업데이트 팝업 포커스 요청 실패: {e}");
    }
}

pub fn hide_window<R: Runtime>(app: &AppHandle<R>) {
    let h = app.clone();
    let _ = app.run_on_main_thread(move || {
        if let Some(w) = h.get_webview_window(UPDATE) {
            let _ = w.hide();
        }
    });
}

#[cfg(target_os = "macos")]
fn prune_installed_updates<R: Runtime>(app: &AppHandle<R>) {
    use ink_platform_macos::updater;
    let (Some(bundle), Ok(cache)) = (updater::current_bundle(), app.path().app_cache_dir()) else { return };
    if bundle.starts_with(&cache) {
        return;
    }
    if let Err(e) = updater::prune_installed_updates(&cache, &app.package_info().version.to_string()) {
        log::warn!("업데이트 캐시를 정리하지 못했습니다: {e}");
    }
}

#[cfg(all(windows, feature = "exe-updater"))]
fn jitter_range(min_secs: u64, max_secs: u64) -> Duration {
    let span = max_secs.saturating_sub(min_secs).max(1);
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.subsec_nanos() as u64)
        .unwrap_or(0);
    let pid = std::process::id() as u64;
    let mix = nanos ^ pid.wrapping_mul(2_654_435_761);
    Duration::from_secs(min_secs + (mix % (span + 1)))
}

/// 앱 시작 시 채널·기능 플래그에 따라 자동 업데이트 스케줄러(또는 Store 공존 안내)를 시작한다.
pub fn schedule<R: Runtime>(app: &AppHandle<R>) {
    #[cfg(all(windows, not(feature = "exe-updater")))]
    {
        let app = app.clone();
        std::thread::Builder::new()
            .name("ink-store-housekeep".into())
            .spawn(move || {
                std::thread::sleep(Duration::from_secs(4));
                windows_store_stub::startup_housekeeping(&app);
            })
            .ok();
    }
    #[cfg(all(windows, feature = "exe-updater"))]
    {
        let first = std::env::var("SCREEN_INK_UPDATE_DELAY_SECS")
            .ok()
            .and_then(|v| v.parse().ok())
            .map(Duration::from_secs)
            .unwrap_or_else(|| jitter_range(10, 45));
        let app = app.clone();
        std::thread::Builder::new()
            .name("ink-update".into())
            .spawn(move || {
                std::thread::sleep(Duration::from_secs(3));
                windows::startup_housekeeping(&app);
                std::thread::sleep(first.saturating_sub(Duration::from_secs(3)));
                loop {
                    if auto_on(&app) {
                        windows::auto_check_if_due(&app);
                    }
                    // 24시간 ± 2시간 무작위 간격(학교 NAT 동시 요청 분산)
                    std::thread::sleep(jitter_range(22 * 3600, 26 * 3600));
                }
            })
            .ok();
    }
    #[cfg(not(windows))]
    {
        let first = std::env::var("SCREEN_INK_UPDATE_DELAY_SECS").ok().and_then(|v| v.parse().ok()).map(Duration::from_secs).unwrap_or(FIRST_DELAY);
        let app = app.clone();
        std::thread::Builder::new()
            .name("ink-update".into())
            .spawn(move || {
                #[cfg(target_os = "macos")]
                prune_installed_updates(&app);
                std::thread::sleep(first);
                loop {
                    if auto_on(&app) {
                        check(&app, false);
                    }
                    std::thread::sleep(EVERY);
                }
            })
            .ok();
    }
}

#[cfg(target_os = "macos")]
fn snapshot_from_mac_feed(app_version: &str, feed: &ink_platform_macos::updater::Feed, status: &str, progress: UpdateProgress, error: Option<UpdateError>) -> UpdateSnapshot {
    let (highlights, changes) = feed.notes.split();
    let release_url = feed
        .release_url
        .clone()
        .filter(|u| validate_release_url(u))
        .unwrap_or_else(|| format!("{RELEASE_URL_PREFIX}releases/tag/v{}", feed.version.trim_start_matches(['v', 'V'])));
    let pct = progress.percent;
    let signature_state = match status {
        "error" => "failed",
        "ready" | "applying" => "verified",
        _ => "trusted",
    }
    .to_string();
    UpdateSnapshot {
        status: status.into(),
        channel: "mac-app".into(),
        current_version: app_version.into(),
        next_version: feed.version.trim_start_matches(['v', 'V']).into(),
        release_date: feed.release_date.clone(),
        size_bytes: feed.size_bytes,
        signature_state,
        release_url: Some(release_url),
        notes: UpdateNotes { highlights, changes },
        progress,
        steps: UpdateSteps::for_status(status, pct),
        error,
    }
}

/// 확인(뒤 스레드에서 부른다). `manual` = 설정의 [지금 확인].
#[cfg(not(windows))]
pub fn check<R: Runtime>(app: &AppHandle<R>, manual: bool) {
    if !auto_on(app) {
        if manual {
            island(app, IslandEvent::new(IslandKind::Info, tr(app, "update.autoOff")));
        }
        return;
    }
    if manual {
        if let Some(cur) = current_state() {
            if matches!(cur.status.as_str(), "downloading" | "verifying" | "ready" | "applying") {
                open_window(app);
                return;
            }
        }
    }
    if CHECKING.swap(true, Ordering::SeqCst) {
        return;
    }
    let result = fetch_available(app);
    CHECKING.store(false, Ordering::SeqCst);
    match result {
        Ok(Some(snap)) => offer(app, snap, manual),
        Ok(None) if manual => island(app, IslandEvent::new(IslandKind::Info, tr(app, "update.latest"))),
        Ok(None) => {}
        Err(e) => {
            log::warn!("update check failed: {e}");
            if manual {
                island(app, IslandEvent::new(IslandKind::Problem, tr(app, "update.failed")));
            }
        }
    }
}

#[cfg(target_os = "macos")]
fn fetch_available<R: Runtime>(app: &AppHandle<R>) -> Result<Option<UpdateSnapshot>, String> {
    use ink_platform_macos::updater;
    if updater::current_bundle().is_none() {
        return Err("not running from an app bundle (dev build)".into());
    }
    let current_ver = app.package_info().version.to_string();
    let Some(feed) = updater::check_metadata(updater::FEED_URL, &current_ver)? else {
        *OFFERED_MAC.lock().unwrap_or_else(|e| e.into_inner()) = None;
        return Ok(None);
    };
    let total = feed.size_bytes.unwrap_or(0);
    let snap = snapshot_from_mac_feed(
        &current_ver,
        &feed,
        "available",
        UpdateProgress {
            percent: 0,
            downloaded_bytes: 0,
            total_bytes: total,
            speed_bytes_per_sec: 0,
            eta_seconds: None,
        },
        None,
    );
    *OFFERED_MAC.lock().unwrap_or_else(|e| e.into_inner()) = Some(feed);
    *STAGED_MAC.lock().unwrap_or_else(|e| e.into_inner()) = None;
    Ok(Some(snap))
}

#[cfg(not(any(windows, target_os = "macos")))]
fn fetch_available<R: Runtime>(app: &AppHandle<R>) -> Result<Option<UpdateSnapshot>, String> {
    let cur = app.package_info().version.to_string();
    let r = app.state::<Ink>().lock().check_update()?;
    Ok(r.map(|u| UpdateSnapshot {
        status: "available".into(),
        channel: u.channel.into(),
        current_version: cur,
        next_version: u.version,
        release_date: None,
        size_bytes: None,
        signature_state: "trusted".into(),
        release_url: None,
        notes: UpdateNotes {
            highlights: Vec::new(),
            changes: Vec::new(),
        },
        progress: UpdateProgress::default(),
        steps: UpdateSteps::for_status("available", 0),
        error: None,
    }))
}

#[cfg(target_os = "macos")]
fn reopen_when_idle_mac<R: Runtime>(app: &AppHandle<R>) {
    let h = app.clone();
    let _ = app.run_on_main_thread(move || {
        let visible = h.get_webview_window(UPDATE).and_then(|w| w.is_visible().ok()).unwrap_or(false);
        let ink = h.state::<Ink>();
        let idle = {
            let s = ink.lock();
            if !visible && !allow_auto_popup(s.settings().str("update.snooze"), &local_today()) {
                return;
            }
            matches!(s.mode(), Mode::Idle)
        };
        if visible || idle {
            open_window(&h);
        } else {
            let h2 = h.clone();
            std::thread::spawn(move || {
                std::thread::sleep(RETRY);
                if current_state().is_some_and(|s| s.status == "ready") {
                    reopen_when_idle_mac(&h2);
                }
            });
        }
    });
}

/// 준비된 새 판을 이동형 업데이트 창으로 알린다. 자동 확인 중 사용/오늘 스누즈 상태면 5분 뒤 재시도.
#[cfg(not(windows))]
fn offer<R: Runtime>(app: &AppHandle<R>, snap: UpdateSnapshot, immediate: bool) {
    publish(app, snap.clone());
    if !immediate {
        let busy = {
            let ink = app.state::<Ink>();
            let s = ink.lock();
            !matches!(s.mode(), Mode::Idle) || !allow_auto_popup(s.settings().str("update.snooze"), &local_today())
        };
        if busy {
            let app = app.clone();
            std::thread::spawn(move || {
                std::thread::sleep(RETRY);
                offer(&app, snap, false);
            });
            return;
        }
    }
    open_window(app);
}

/// [지금 업데이트] / [다시 시도]: 뒤 스레드에서 다운로드·검증을 진행하고 `screen-ink://update`로 상태를 보고한다.
pub fn install<R: Runtime>(app: &AppHandle<R>) {
    #[cfg(target_os = "macos")]
    {
        use ink_platform_macos::updater;
        if INSTALLING_MAC.swap(true, Ordering::SeqCst) {
            return;
        }
        let Some(feed) = OFFERED_MAC.lock().unwrap_or_else(|e| e.into_inner()).clone() else {
            INSTALLING_MAC.store(false, Ordering::SeqCst);
            return;
        };
        let Some(bundle) = updater::current_bundle() else {
            INSTALLING_MAC.store(false, Ordering::SeqCst);
            return;
        };
        let Ok(cache) = app.path().app_cache_dir() else {
            INSTALLING_MAC.store(false, Ordering::SeqCst);
            return;
        };
        let current_ver = app.package_info().version.to_string();
        let initial_total = feed.size_bytes.unwrap_or(0);
        publish(
            app,
            snapshot_from_mac_feed(
                &current_ver,
                &feed,
                "downloading",
                UpdateProgress {
                    percent: 0,
                    downloaded_bytes: 0,
                    total_bytes: initial_total,
                    speed_bytes_per_sec: 0,
                    eta_seconds: None,
                },
                None,
            ),
        );
        let h = app.clone();
        std::thread::spawn(move || {
            let res = updater::stage_with_progress(
                &feed,
                &bundle,
                &cache,
                |p| {
                    publish(
                        &h,
                        snapshot_from_mac_feed(
                            &current_ver,
                            &feed,
                            "downloading",
                            UpdateProgress {
                                percent: p.percent,
                                downloaded_bytes: p.downloaded_bytes,
                                total_bytes: p.total_bytes,
                                speed_bytes_per_sec: p.speed_bytes_per_sec,
                                eta_seconds: p.eta_seconds,
                            },
                            None,
                        ),
                    );
                },
                || {
                    let total = feed.size_bytes.unwrap_or(0);
                    publish(
                        &h,
                        snapshot_from_mac_feed(
                            &current_ver,
                            &feed,
                            "verifying",
                            UpdateProgress {
                                percent: 100,
                                downloaded_bytes: total,
                                total_bytes: total,
                                speed_bytes_per_sec: 0,
                                eta_seconds: None,
                            },
                            None,
                        ),
                    );
                },
            );
            INSTALLING_MAC.store(false, Ordering::SeqCst);
            match res {
                Ok(staged) => {
                    *STAGED_MAC.lock().unwrap_or_else(|e| e.into_inner()) = Some(staged);
                    let total = current_state().and_then(|s| s.size_bytes).unwrap_or(initial_total);
                    publish(
                        &h,
                        snapshot_from_mac_feed(
                            &current_ver,
                            &feed,
                            "ready",
                            UpdateProgress {
                                percent: 100,
                                downloaded_bytes: total,
                                total_bytes: total,
                                speed_bytes_per_sec: 0,
                                eta_seconds: None,
                            },
                            None,
                        ),
                    );
                    reopen_when_idle_mac(&h);
                }
                Err(e) => {
                    log::warn!("update stage failed: {e}");
                    let step = if e.contains("sha256") || e.contains("signature") { "verify" } else { "download" };
                    let pct = if step == "verify" { 100 } else { current_state().map(|s| s.progress.percent).unwrap_or(0) };
                    publish(
                        &h,
                        snapshot_from_mac_feed(
                            &current_ver,
                            &feed,
                            "error",
                            UpdateProgress {
                                percent: pct,
                                downloaded_bytes: 0,
                                total_bytes: initial_total,
                                speed_bytes_per_sec: 0,
                                eta_seconds: None,
                            },
                            Some(UpdateError {
                                step: step.into(),
                                message: e,
                            }),
                        ),
                    );
                }
            }
        });
    }
    #[cfg(all(windows, feature = "exe-updater"))]
    windows::install(app);
    #[cfg(all(windows, not(feature = "exe-updater")))]
    windows_store_stub::install(app);
    #[cfg(not(any(windows, target_os = "macos")))]
    {
        let r = app.state::<Ink>().lock().install_update();
        if let Err(e) = r {
            log::warn!("update install failed: {e}");
        }
    }
}

/// [지금 다시 시작하여 적용] / [설치 파일 위치 열기]: 검증 완료된 패키지를 적용한다.
pub fn relaunch<R: Runtime>(app: &AppHandle<R>) {
    #[cfg(target_os = "macos")]
    {
        use ink_platform_macos::updater;
        let staged = STAGED_MAC.lock().unwrap_or_else(|e| e.into_inner()).clone();
        let (Some(staged), Some(bundle)) = (staged, updater::current_bundle()) else { return };
        if let Some(mut snap) = current_state() {
            snap.status = "applying".into();
            snap.steps = UpdateSteps::for_status("applying", 100);
            publish(app, snap);
        }
        match updater::install(&staged, &bundle) {
            Ok(()) => app.exit(0),
            Err(e) => {
                log::warn!("update install failed: {e}");
                island(app, IslandEvent::new(IslandKind::Problem, tr(app, "update.installFailed")));
                if let Some(mut snap) = current_state() {
                    snap.status = "error".into();
                    snap.signature_state = "failed".into();
                    snap.steps = UpdateSteps::for_status("error", 100);
                    snap.error = Some(UpdateError {
                        step: "apply".into(),
                        message: e,
                    });
                    publish(app, snap);
                }
            }
        }
    }
    #[cfg(all(windows, feature = "exe-updater"))]
    windows::relaunch(app);
    #[cfg(all(windows, not(feature = "exe-updater")))]
    windows_store_stub::relaunch(app);
    #[cfg(not(any(windows, target_os = "macos")))]
    {
        let r = app.state::<Ink>().lock().install_update();
        if let Err(e) = r {
            log::warn!("update install failed: {e}");
        }
    }
}

/// [전체 변경 이력 보기]: 허용된 GitHub 릴리스 URL만 OS 기본 브라우저로 연다.
pub fn open_release_notes<R: Runtime>(_app: &AppHandle<R>) {
    #[cfg(any(not(windows), feature = "exe-updater"))]
    {
        let url = current_state().and_then(|s| s.release_url);
        if let Some(url) = url {
            if let Err(e) = open_external_url(&url) {
                log::warn!("{e}");
            }
        }
    }
}

#[cfg(windows)]
use ink_platform_windows::time::local_date as local_today;

#[cfg(target_os = "macos")]
fn local_today() -> String {
    let now = ink_platform_macos::local_time();
    format!("{:04}-{:02}-{:02}", now.year, now.month, now.day)
}

// 네이티브 업데이터가 없는 플랫폼의 기존 대체 경로.
#[cfg(not(any(windows, target_os = "macos")))]
use crate::today as local_today;

#[cfg(any(not(windows), feature = "exe-updater", test))]
fn allow_auto_popup(snooze: &str, today: &str) -> bool {
    snooze != today
}

/// "오늘은 그만": 오늘 날짜를 기록하고 팝업을 숨긴다.
pub fn snooze<R: Runtime>(app: &AppHandle<R>) {
    let result = app.state::<Ink>().lock().update_setting("update.snooze", &serde_json::Value::String(local_today()));
    if !result.ok {
        log::warn!("오늘 업데이트 알림 끄기 저장 실패: {}", result.error.as_deref().unwrap_or("원인 미상"));
    }
    hide_window(app);
    #[cfg(all(windows, feature = "exe-updater"))]
    windows::on_snoozed();
}

#[cfg(test)]
mod tests {
    use super::*;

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
            UpdateNotes { highlights: vec!["새 기능".into()], changes: vec!["오류 수정".into()] },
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
        assert_eq!(v["currentVersion"], "1.0.0");
        assert_eq!(v["nextVersion"], "1.1.0");
        assert_eq!(v["releaseDate"], "2026-12-05");
        assert_eq!(v["sizeBytes"], 7759462);
        assert_eq!(v["signatureState"], "trusted");
        assert_eq!(v["progress"]["downloadedBytes"], 5121245);
        assert_eq!(v["steps"]["download"], "active");
        assert_eq!(v["steps"]["verify"], "wait");
    }
}
