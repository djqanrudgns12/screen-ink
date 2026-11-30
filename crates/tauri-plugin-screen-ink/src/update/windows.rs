//! Windows `win-exe` / `win-portable` 인앱 자동 업데이터 연결(`exe-updater` feature 전용).

use super::*;
use ink_domain::i18n::Lang;
use ink_platform_windows::{
    package, time,
    updater::{self, apply_nsis, OfferSource, OfferedUpdate},
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use tauri_plugin_global_shortcut::GlobalShortcutExt;

const MIN_AUTO_CHECK_INTERVAL_SECS: u64 = 20 * 3600;
const MAX_INAPP_FAILURES_PER_TARGET: u32 = 2;

struct Pending {
    offered: Arc<OfferedUpdate>,
    verified_file: Option<PathBuf>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
struct InflightJournal {
    from: String,
    to: String,
    attempts: u32,
}

static PENDING: Mutex<Option<Pending>> = Mutex::new(None);
static INSTALLING: AtomicBool = AtomicBool::new(false);
static CANCEL_DOWNLOAD: AtomicBool = AtomicBool::new(false);

fn ui_channel(offered: &OfferedUpdate) -> &'static str {
    match offered.source {
        OfferSource::ExeInstaller { .. } | OfferSource::NoticeOnly => "win-exe",
        OfferSource::PortableZip { .. } => "win-portable",
    }
}

fn localized_notes(lang: Lang, offered: &OfferedUpdate) -> UpdateNotes {
    if lang == Lang::En && (!offered.highlights_en.is_empty() || !offered.changes_en.is_empty()) {
        UpdateNotes {
            highlights: offered.highlights_en.clone(),
            changes: offered.changes_en.clone(),
        }
    } else {
        UpdateNotes {
            highlights: offered.highlights.clone(),
            changes: offered.changes.clone(),
        }
    }
}

fn make_snapshot(
    current_version: &str,
    lang: Lang,
    offered: &OfferedUpdate,
    status: &str,
    progress: UpdateProgress,
    error: Option<UpdateError>,
) -> UpdateSnapshot {
    let signature_state = match status {
        "error" => "failed",
        "ready" | "applying" => "verified",
        _ => "trusted",
    };
    let pct = progress.percent;
    UpdateSnapshot {
        status: status.into(),
        channel: ui_channel(offered).into(),
        current_version: current_version.trim_start_matches(['v', 'V']).into(),
        next_version: offered.version.trim_start_matches(['v', 'V']).into(),
        release_date: offered.release_date.clone(),
        size_bytes: offered.size_bytes,
        signature_state: signature_state.into(),
        release_url: Some(offered.release_url.clone()),
        notes: localized_notes(lang, offered),
        progress,
        steps: UpdateSteps::for_status(status, pct),
        error,
    }
}

fn read_inflight<R: Runtime>(app: &AppHandle<R>) -> Option<InflightJournal> {
    let raw = app.state::<Ink>().lock().settings().str("update.inflight").to_string();
    if raw.trim().is_empty() {
        return None;
    }
    serde_json::from_str::<InflightJournal>(&raw).ok()
}

/// 앱 시작 시 직전 업데이트 적용 결과(`update.inflight`)와 Store↔NSIS 이중 설치 흔적을 한 번 점검한다.
pub(super) fn startup_housekeeping<R: Runtime>(app: &AppHandle<R>) {
    let current_ver = app.package_info().version.to_string();
    let current_clean = current_ver.trim_start_matches(['v', 'V']).to_string();

    if let Some(journal) = read_inflight(app) {
        if current_clean == journal.to {
            let _ = app.state::<Ink>().lock().update_setting("update.inflight", &Value::String(String::new()));
        } else if current_clean == journal.from && journal.attempts >= 1 {
            island(app, IslandEvent::new(IslandKind::Problem, tr(app, "update.installFailed")));
        }
    }

    let (already_notified, channel) = {
        let ink = app.state::<Ink>();
        let s = ink.lock();
        (s.settings().bool("update.coexistenceNotified"), s.install_channel())
    };
    if !already_notified && package::detect_opposite_channel_installed(channel) {
        let _ = app.state::<Ink>().lock().update_setting("update.coexistenceNotified", &Value::Bool(true));
        island(app, IslandEvent::new(IslandKind::Info, tr(app, "update.coexistenceNotice")));
    }
}

pub(super) fn auto_check_if_due<R: Runtime>(app: &AppHandle<R>) {
    let last_at: Option<u64> = {
        let ink = app.state::<Ink>();
        let s = ink.lock();
        s.settings().str("update.lastCheckAt").trim().parse().ok()
    };
    if let Some(prev) = last_at {
        if time::unix_now().saturating_sub(prev) < MIN_AUTO_CHECK_INTERVAL_SECS {
            return;
        }
    }
    check(app, false);
}

pub fn check<R: Runtime>(app: &AppHandle<R>, manual: bool) {
    if !manual && !auto_on(app) {
        return;
    }
    if matches!(package::detect_channel(), ink_domain::package::InstallChannel::MsixStore) {
        if manual {
            island(app, IslandEvent::new(IslandKind::Info, tr(app, "update.storeManaged")));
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

    let current_ver = app.package_info().version.to_string();
    let last_seq = {
        let ink = app.state::<Ink>();
        let s = ink.lock();
        s.settings().get("update.lastReleaseSeq").and_then(|v| v.as_u64()).unwrap_or(0)
    };
    let result = updater::check_metadata(&current_ver, last_seq, || manual || auto_on(app));
    CHECKING.store(false, Ordering::SeqCst);

    if result.is_ok() {
        let now_str = time::unix_now().to_string();
        let _ = app.state::<Ink>().lock().update_setting("update.lastCheckAt", &Value::String(now_str));
    }

    match result {
        Ok(Some(offered)) => {
            if !manual && !auto_on(app) {
                return;
            }
            if offered.release_seq > last_seq {
                if let Ok(n) = i64::try_from(offered.release_seq) {
                    let _ = app.state::<Ink>().lock().update_setting("update.lastReleaseSeq", &Value::from(n));
                }
            }
            if !manual {
                if let Some(journal) = read_inflight(app) {
                    if journal.to == offered.version && journal.attempts >= MAX_INAPP_FAILURES_PER_TARGET {
                        log::warn!("대상 판 {} 적용이 {}회 실패해 자동 팝업을 건너뜁니다.", offered.version, journal.attempts);
                        return;
                    }
                }
            }
            let offered = Arc::new(offered);
            *PENDING.lock().unwrap_or_else(|e| e.into_inner()) = Some(Pending {
                offered: offered.clone(),
                verified_file: None,
            });
            offer(app, offered, manual);
        }
        Ok(None) => {
            if manual {
                island(app, IslandEvent::new(IslandKind::Info, tr(app, "update.latest")));
            }
        }
        Err(e) => {
            log::warn!("업데이트 확인 실패: {e}");
            if manual {
                island(app, IslandEvent::new(IslandKind::Problem, tr(app, "update.failed")));
            }
        }
    }
}

fn offer<R: Runtime>(app: &AppHandle<R>, offered: Arc<OfferedUpdate>, immediate: bool) {
    let h = app.clone();
    let _ = app.run_on_main_thread(move || {
        let pending = PENDING.lock().unwrap_or_else(|e| e.into_inner());
        if !pending.as_ref().is_some_and(|p| Arc::ptr_eq(&p.offered, &offered)) {
            return;
        }
        drop(pending);

        let (lang, snoozed_today) = {
            let ink = h.state::<Ink>();
            let s = ink.lock();
            (s.lang(), s.settings().str("update.snooze") == today())
        };
        if !immediate && snoozed_today {
            return;
        }

        let current_ver = h.package_info().version.to_string();
        let total = offered.size_bytes.unwrap_or(0);
        let snap = make_snapshot(
            &current_ver,
            lang,
            &offered,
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
        publish(&h, snap);
        open_window(&h);
    });
}

pub(super) fn on_snoozed() {
    CANCEL_DOWNLOAD.store(true, Ordering::SeqCst);
}

pub(super) fn install<R: Runtime>(app: &AppHandle<R>) {
    if INSTALLING.swap(true, Ordering::SeqCst) {
        return;
    }
    let offered = {
        let pending = PENDING.lock().unwrap_or_else(|e| e.into_inner());
        pending.as_ref().map(|p| p.offered.clone())
    };
    let Some(offered) = offered else {
        INSTALLING.store(false, Ordering::SeqCst);
        return;
    };

    if matches!(offered.source, OfferSource::NoticeOnly) {
        INSTALLING.store(false, Ordering::SeqCst);
        if let Err(e) = open_external_url(&offered.release_url) {
            log::warn!("{e}");
        }
        hide_window(app);
        return;
    }

    let current_ver = app.package_info().version.to_string();
    let lang = app.state::<Ink>().lock().lang();
    let total = offered.size_bytes.unwrap_or(0);
    let (target, filename, url, size, sha256, signature, require_authenticode) = match &offered.source {
        OfferSource::ExeInstaller {
            target,
            filename,
            url,
            size,
            sha256,
            signature,
            require_authenticode,
        }
        | OfferSource::PortableZip {
            target,
            filename,
            url,
            size,
            sha256,
            signature,
            require_authenticode,
        } => (
            target.clone(),
            filename.clone(),
            url.clone(),
            *size,
            sha256.clone(),
            signature.clone(),
            *require_authenticode,
        ),
        OfferSource::NoticeOnly => {
            INSTALLING.store(false, Ordering::SeqCst);
            return;
        }
    };

    CANCEL_DOWNLOAD.store(false, Ordering::SeqCst);
    publish(
        app,
        make_snapshot(
            &current_ver,
            lang,
            &offered,
            "downloading",
            UpdateProgress {
                percent: 0,
                downloaded_bytes: 0,
                total_bytes: total,
                speed_bytes_per_sec: 0,
                eta_seconds: None,
            },
            None,
        ),
    );

    let offered_bg = offered.clone();
    let h = app.clone();
    std::thread::spawn(move || {
        let res = h.path().app_cache_dir().map_err(|e| e.to_string()).and_then(|cache| {
            let update_dir = cache.join("updates");
            let spec = updater::AssetDownloadSpec {
                target: &target,
                filename: &filename,
                url: &url,
                version: &offered_bg.version,
                size,
                sha256: &sha256,
                signature: &signature,
                require_authenticode,
                cache: &update_dir,
            };
            updater::download_and_verify_asset(
                &spec,
                || !CANCEL_DOWNLOAD.load(Ordering::SeqCst),
                |p| {
                    publish(
                        &h,
                        make_snapshot(
                            &current_ver,
                            lang,
                            &offered_bg,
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
                    publish(
                        &h,
                        make_snapshot(
                            &current_ver,
                            lang,
                            &offered_bg,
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
            )
        });
        INSTALLING.store(false, Ordering::SeqCst);
        match res {
            Ok(path) => {
                if let Some(item) = PENDING.lock().unwrap_or_else(|e| e.into_inner()).as_mut() {
                    if Arc::ptr_eq(&item.offered, &offered_bg) {
                        item.verified_file = Some(path);
                    }
                }
                publish(
                    &h,
                    make_snapshot(
                        &current_ver,
                        lang,
                        &offered_bg,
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
                open_window(&h);
            }
            Err(e) => {
                log::warn!("업데이트 받기·검증 실패: {e}");
                let step = if e.contains("해시") || e.contains("서명") || e.contains("Authenticode") || e.contains("지문") {
                    "verify"
                } else {
                    "download"
                };
                let pct = if step == "verify" {
                    100
                } else {
                    current_state().map(|s| s.progress.percent).unwrap_or(0)
                };
                publish(
                    &h,
                    make_snapshot(
                        &current_ver,
                        lang,
                        &offered_bg,
                        "error",
                        UpdateProgress {
                            percent: pct,
                            downloaded_bytes: 0,
                            total_bytes: total,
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

pub(super) fn relaunch<R: Runtime>(app: &AppHandle<R>) {
    let (offered, verified_file) = {
        let pending = PENDING.lock().unwrap_or_else(|e| e.into_inner());
        let Some(item) = pending.as_ref() else { return };
        (item.offered.clone(), item.verified_file.clone())
    };
    let current_ver = app.package_info().version.to_string();
    let current_clean = current_ver.trim_start_matches(['v', 'V']).to_string();
    let lang = app.state::<Ink>().lock().lang();
    let total = offered.size_bytes.unwrap_or(0);

    match &offered.source {
        OfferSource::NoticeOnly => {
            if let Err(e) = open_external_url(&offered.release_url) {
                log::warn!("{e}");
            }
            hide_window(app);
        }
        OfferSource::PortableZip { .. } => {
            if let Some(path) = verified_file {
                crate::reveal_path(&path);
                island(app, IslandEvent::new(IslandKind::Info, tr(app, "update.portableGuide")));
                hide_window(app);
            }
        }
        OfferSource::ExeInstaller { sha256, .. } => {
            let Some(path) = verified_file else {
                island(app, IslandEvent::new(IslandKind::Problem, tr(app, "update.installFailed")));
                return;
            };
            publish(
                app,
                make_snapshot(
                    &current_ver,
                    lang,
                    &offered,
                    "applying",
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
            island(app, IslandEvent::new(IslandKind::Info, tr(app, "update.applying")));

            // 1. 설정 pre-update 백업 & update.inflight 저널 기록 (단일행 JSON)
            let settings_path = PathBuf::from(app.state::<Ink>().lock().state().location.path);
            if let Err(e) = ink_store::backup_pre_update(&settings_path, &current_clean) {
                log::warn!("업데이트 전 설정 백업 실패: {e}");
            }
            let prev_attempts = read_inflight(app).filter(|j| j.to == offered.version).map(|j| j.attempts).unwrap_or(0);
            let journal = InflightJournal {
                from: current_clean,
                to: offered.version.clone(),
                attempts: prev_attempts.saturating_add(1),
            };
            if let Ok(compact) = serde_json::to_string(&journal) {
                let _ = app.state::<Ink>().lock().update_setting("update.inflight", &Value::String(compact));
            }

            // 2. 창 배치·설정 저장 + 단축키/핀 정리
            crate::capture_and_flush_settings(app);
            let _ = app.global_shortcut().unregister_all();
            app.state::<Ink>().lock().unpin_all(false);

            // 3. 실행 직전 SHA-256 TOCTOU 재검사 후 무인 NSIS 설치기 실행 + 앱 종료
            match apply_nsis::launch_nsis_update(&path, sha256) {
                Ok(()) => app.exit(0),
                Err(e) => {
                    log::warn!("NSIS 업데이트 적용 실패: {e}");
                    island(app, IslandEvent::new(IslandKind::Problem, tr(app, "update.installFailed")));
                    publish(
                        app,
                        make_snapshot(
                            &current_ver,
                            lang,
                            &offered,
                            "error",
                            UpdateProgress {
                                percent: 100,
                                downloaded_bytes: total,
                                total_bytes: total,
                                speed_bytes_per_sec: 0,
                                eta_seconds: None,
                            },
                            Some(UpdateError {
                                step: "apply".into(),
                                message: e,
                            }),
                        ),
                    );
                }
            }
        }
    }
}
