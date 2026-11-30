use super::*;
use ink_app::InkService;
use ink_domain::mode::Mode;
use ink_domain::package::{should_defer_update, UpdateDeferInput};
use ink_platform_windows::{
    events, package,
    updater::{self, OfferSource, OfferedUpdate},
};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

struct Pending {
    offered: Arc<OfferedUpdate>,
    verified_file: Option<PathBuf>,
    opened_once: bool,
}

static PENDING: Mutex<Option<Pending>> = Mutex::new(None);
static INSTALLING: AtomicBool = AtomicBool::new(false);

fn busy(s: &InkService) -> bool {
    should_defer_update(&UpdateDeferInput {
        mode_idle: matches!(s.mode(), Mode::Idle),
        recording_active: s.recording_active(),
        fullscreen_app: package::fullscreen_app_active(),
        secure_desktop: events::secure_desktop_active(),
        snooze_date: Some(s.settings().str("update.snooze")),
        today_local: &today(),
    })
}

fn ui_channel(offered: &OfferedUpdate) -> &'static str {
    match offered.source {
        OfferSource::AppInstaller(_) => "win-msix",
        OfferSource::MsixFile { .. } => "win-unpackaged",
    }
}

fn make_snapshot(
    current_version: &str,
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
        notes: UpdateNotes {
            highlights: offered.highlights.clone(),
            changes: offered.changes.clone(),
        },
        progress,
        steps: UpdateSteps::for_status(status, pct),
        error,
    }
}

pub fn check<R: Runtime>(app: &AppHandle<R>, manual: bool) {
    if !auto_on(app) {
        if manual {
            island(app, IslandEvent::new(IslandKind::Info, tr(app, "update.autoOff")));
        }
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
    let result = updater::check_metadata(&current_ver, || auto_on(app));
    CHECKING.store(false, Ordering::SeqCst);
    if !auto_on(app) {
        return;
    }
    match result {
        Ok(Some(offered)) => {
            let offered = Arc::new(offered);
            *PENDING.lock().unwrap_or_else(|e| e.into_inner()) = Some(Pending {
                offered: offered.clone(),
                verified_file: None,
                opened_once: false,
            });
            offer(app, offered, manual);
        }
        Ok(None) => {
            if manual {
                // Microsoft Store 채널은 Store 관리 안내로 구분한다.
                if matches!(package::detect_channel(), ink_domain::package::InstallChannel::MsixStore) {
                    island(app, IslandEvent::new(IslandKind::Info, tr(app, "update.storeManaged")));
                } else {
                    island(app, IslandEvent::new(IslandKind::Info, tr(app, "update.latest")));
                }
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
        let mut pending = PENDING.lock().unwrap_or_else(|e| e.into_inner());
        let Some(item) = pending.as_mut().filter(|p| Arc::ptr_eq(&p.offered, &offered)) else {
            return;
        };
        let ink = h.state::<Ink>();
        let s = ink.lock();
        if !s.settings().bool("update.auto") {
            *pending = None;
            return;
        }
        if !immediate && busy(&s) {
            drop(s);
            drop(pending);
            let h2 = h.clone();
            std::thread::spawn(move || {
                std::thread::sleep(RETRY);
                offer(&h2, offered, false);
            });
            return;
        }
        let current_ver = h.package_info().version.to_string();
        let total = offered.size_bytes.unwrap_or(0);
        let snap = make_snapshot(
            &current_ver,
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
        item.opened_once = true;
        drop(s);
        drop(pending);
        publish(&h, snap);
        open_window(&h);
    });
}

fn reopen_when_idle<R: Runtime>(app: &AppHandle<R>) {
    let h = app.clone();
    let _ = app.run_on_main_thread(move || {
        let already_visible = h.get_webview_window(UPDATE).and_then(|w| w.is_visible().ok()).unwrap_or(false);
        if already_visible {
            open_window(&h);
            return;
        }
        let is_busy = busy(&h.state::<Ink>().lock());
        if !is_busy {
            open_window(&h);
        } else {
            let h2 = h.clone();
            std::thread::spawn(move || {
                std::thread::sleep(RETRY);
                if current_state().is_some_and(|s| s.status == "ready") {
                    reopen_when_idle(&h2);
                }
            });
        }
    });
}

pub(super) fn defer_snoozed<R: Runtime>(app: &AppHandle<R>) {
    let mut pending = PENDING.lock().unwrap_or_else(|e| e.into_inner());
    let Some(item) = pending.as_mut() else { return };
    if item.opened_once {
        item.opened_once = false;
        let offered = item.offered.clone();
        drop(pending);
        offer(app, offered, false);
    }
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
    if !auto_on(app) {
        INSTALLING.store(false, Ordering::SeqCst);
        return;
    }
    let current_ver = app.package_info().version.to_string();
    let total = offered.size_bytes.unwrap_or(0);

    match &offered.source {
        OfferSource::AppInstaller(_) => {
            // AppInstaller 경로: 즉시 검증·준비 상태로 전환해 사용자에게 재시작 적용 단추를 제공한다.
            publish(
                app,
                make_snapshot(
                    &current_ver,
                    &offered,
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
            INSTALLING.store(false, Ordering::SeqCst);
        }
        OfferSource::MsixFile { url, sha256 } => {
            let url = url.clone();
            let sha256 = sha256.clone();
            let offered_bg = offered.clone();
            let h = app.clone();
            publish(
                app,
                make_snapshot(
                    &current_ver,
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
            std::thread::spawn(move || {
                let res = h
                    .path()
                    .app_cache_dir()
                    .map_err(|e| e.to_string())
                    .and_then(|cache| {
                        let spec = updater::MsixDownloadSpec {
                            url: &url,
                            sha256: &sha256,
                            version: &offered_bg.version,
                            cache: &cache.join("updates"),
                            total_hint: offered_bg.size_bytes,
                        };
                        updater::download_and_verify_msix(
                            &spec,
                            || auto_on(&h),
                            |p| {
                                publish(
                                    &h,
                                    make_snapshot(
                                        &current_ver,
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
                        reopen_when_idle(&h);
                    }
                    Err(e) => {
                        log::warn!("업데이트 받기·검증 실패: {e}");
                        let step = if e.contains("해시") || e.contains("서명") { "verify" } else { "download" };
                        let pct = if step == "verify" { 100 } else { current_state().map(|s| s.progress.percent).unwrap_or(0) };
                        publish(
                            &h,
                            make_snapshot(
                                &current_ver,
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
    }
}

pub(super) fn relaunch<R: Runtime>(app: &AppHandle<R>) {
    let (offered, verified_file) = {
        let pending = PENDING.lock().unwrap_or_else(|e| e.into_inner());
        let Some(item) = pending.as_ref() else { return };
        (item.offered.clone(), item.verified_file.clone())
    };
    let current_ver = app.package_info().version.to_string();
    let total = offered.size_bytes.unwrap_or(0);

    match &offered.source {
        OfferSource::MsixFile { .. } => {
            if let Some(path) = verified_file {
                crate::reveal_path(&path);
                island(app, IslandEvent::new(IslandKind::Info, tr(app, "update.revealFile")));
                hide_window(app);
            }
        }
        OfferSource::AppInstaller(uri) => {
            let uri = uri.clone();
            let offered_bg = offered.clone();
            let h = app.clone();
            publish(
                app,
                make_snapshot(
                    &current_ver,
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
            std::thread::spawn(move || {
                if !auto_on(&h) {
                    return;
                }
                if let Err(e) = updater::apply(&uri) {
                    log::warn!("업데이트 적용 실패: {e}");
                    island(&h, IslandEvent::new(IslandKind::Problem, tr(&h, "update.installFailed")));
                    publish(
                        &h,
                        make_snapshot(
                            &current_ver,
                            &offered_bg,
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
            });
        }
    }
}
