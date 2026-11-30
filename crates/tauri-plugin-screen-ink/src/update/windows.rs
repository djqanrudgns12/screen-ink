//! Windows `win-exe` / `win-portable` 인앱 자동 업데이터 연결(`exe-updater` feature 전용).

use super::inflight::{InflightJournal, Restart};
use super::*;
use ink_app::package::UpdateRecord;
use ink_domain::i18n::Lang;
use ink_platform_windows::{
    package, time,
    updater::{self, apply_nsis, OfferSource, OfferedUpdate},
};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use tauri_plugin_global_shortcut::GlobalShortcutExt;

const MIN_AUTO_CHECK_INTERVAL_SECS: u64 = 20 * 3600;

struct Pending {
    offered: Arc<OfferedUpdate>,
    verified_file: Option<PathBuf>,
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

fn current_nsis_exe() -> Result<String, String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    if updater::current_backend(Some(&exe)) != ink_domain::package::UpdateBackend::NsisInstaller {
        return Err("현재 실행 파일이 NSIS 설치본이 아니에요".into());
    }
    exe.canonicalize().map_err(|e| e.to_string())?.into_os_string().into_string().map_err(|_| "설치 경로를 문자열로 저장할 수 없어요".into())
}

fn write_inflight<R: Runtime>(app: &AppHandle<R>, journal: Option<&InflightJournal>) -> Result<(), String> {
    let compact = journal.map(serde_json::to_string).transpose().map_err(|e| e.to_string())?.unwrap_or_default();
    app.state::<Ink>().lock().save_update_record(UpdateRecord::Inflight(compact))
}

/// 앱 시작 시 직전 업데이트 적용 결과(`update.inflight`)와 Store↔NSIS 이중 설치 흔적을 한 번 점검한다.
pub(super) fn startup_housekeeping<R: Runtime>(app: &AppHandle<R>) {
    let current_ver = app.package_info().version.to_string();
    let current_clean = current_ver.trim_start_matches(['v', 'V']).to_string();

    if let Some(mut journal) = read_inflight(app) {
        let exe = current_nsis_exe();
        let saved = match journal.on_restart(&current_clean, exe.as_deref().ok()) {
            Restart::Installed => write_inflight(app, None),
            Restart::Failed => {
                island(app, IslandEvent::new(IslandKind::Problem, tr(app, "update.installFailed")));
                write_inflight(app, Some(&journal))
            }
            Restart::OtherInstallation => {
                log::warn!("NSIS 설치 채널과 대상 실행 경로를 확인할 수 없어 업데이트 적용 기록을 보존합니다.");
                Ok(())
            }
            Restart::Unchanged => Ok(()),
        };
        if let Err(e) = saved {
            log::warn!("업데이트 적용 기록 저장 실패: {e}");
        }
    }

    let (already_notified, channel) = {
        let ink = app.state::<Ink>();
        let s = ink.lock();
        (s.settings().bool("update.coexistenceNotified"), s.install_channel())
    };
    if !already_notified && package::detect_opposite_channel_installed(channel) {
        record_coexistence_notice(app);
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
    check_once(app, manual);
    CHECKING.store(false, Ordering::SeqCst);
}

fn check_once<R: Runtime>(app: &AppHandle<R>, manual: bool) {
    let current_ver = app.package_info().version.to_string();
    let last_seq = {
        let ink = app.state::<Ink>();
        let s = ink.lock();
        s.settings().get("update.lastReleaseSeq").and_then(|v| v.as_u64()).unwrap_or(0)
    };
    let candidate = match updater::check_metadata(&current_ver, last_seq, || manual || auto_on(app)) {
        Ok(candidate) => candidate,
        Err(e) => {
            log::warn!("업데이트 확인 실패: {e}");
            if manual {
                island(app, IslandEvent::new(IslandKind::Problem, tr(app, "update.failed")));
            }
            return;
        }
    };
    finish_check(app, &current_ver, last_seq, candidate, manual);
}

fn finish_check<R: Runtime>(app: &AppHandle<R>, current_ver: &str, last_seq: u64, candidate: Option<OfferedUpdate>, manual: bool) {
    if !manual && !auto_on(app) {
        log::info!("확인 중 자동 업데이트가 꺼져 결과를 건너뜁니다.");
        return;
    }
    let release_seq = candidate.as_ref().map(|o| o.release_seq);
    if let Some(offered) = &candidate {
        log::info!("업데이트 확인 성공: {current_ver} → {} (순번 {}, 수동 확인 {manual})", offered.version, offered.release_seq);
    } else {
        log::info!("업데이트 확인 완료: 제안 없음 (현재 {current_ver}, 수동 확인 {manual})");
    }
    let at = time::unix_now();
    let saved = app.state::<Ink>().lock().save_update_record(UpdateRecord::Checked { at, release_seq });
    match saved {
        Ok(()) => log::info!("업데이트 확인 기록 저장 완료 (시각 {at}, 순번 {})", release_seq.unwrap_or(last_seq)),
        Err(e) => log::warn!("업데이트 확인 기록 저장 실패 (시각 {at}): {e}"),
    }

    let Some(offered) = candidate else {
        if manual {
            island(app, IslandEvent::new(IslandKind::Info, tr(app, "update.latest")));
        }
        return;
    };
    if !manual {
        if let Some(journal) = read_inflight(app) {
            if current_nsis_exe().is_ok_and(|exe| journal.blocks_offer(&offered.version, &exe)) {
                log::warn!("대상 판 {} 적용이 2회 이상 실패해 자동 팝업을 건너뜁니다.", offered.version);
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

fn offer<R: Runtime>(app: &AppHandle<R>, offered: Arc<OfferedUpdate>, immediate: bool) {
    let h = app.clone();
    if let Err(e) = app.run_on_main_thread(move || {
        let pending = PENDING.lock().unwrap_or_else(|e| e.into_inner());
        if !pending.as_ref().is_some_and(|p| Arc::ptr_eq(&p.offered, &offered)) {
            log::info!("대기 중인 제안이 바뀌어 {} 팝업을 건너뜁니다.", offered.version);
            return;
        }
        drop(pending);

        let (lang, allow_auto) = {
            let ink = h.state::<Ink>();
            let s = ink.lock();
            (s.lang(), s.settings().bool("update.auto") && allow_auto_popup(s.settings().str("update.snooze"), &local_today()))
        };
        if !immediate && !allow_auto {
            log::info!("자동 업데이트 또는 오늘 알림이 꺼져 {} 팝업을 건너뜁니다.", offered.version);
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
        log::info!("업데이트 {} 제안을 발행하고 팝업을 엽니다.", offered.version);
        publish(&h, snap);
        open_window(&h);
    }) {
        log::warn!("업데이트 제안을 메인 스레드에 전달하지 못했습니다: {e}");
    }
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
                let visible = h.get_webview_window(UPDATE).and_then(|w| w.is_visible().ok()).unwrap_or(false);
                if visible || allow_auto_popup(h.state::<Ink>().lock().settings().str("update.snooze"), &local_today()) {
                    open_window(&h);
                }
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
            let applied = current_nsis_exe().and_then(|exe| {
                let mut journal = InflightJournal::begin(current_clean, &offered.version, exe, localized_notes(lang, &offered), read_inflight(app).as_ref());
                write_inflight(app, Some(&journal))?;

                // 2. 창 배치·설정 저장 + 단축키/핀 정리
                crate::capture_and_flush_settings(app);
                let _ = app.global_shortcut().unregister_all();
                app.state::<Ink>().lock().unpin_all(false);

                // 3. 실행 직전 SHA-256 재검사 후 무인 NSIS 설치기를 시작한다.
                apply_nsis::launch_nsis_update(&path, sha256).inspect_err(|_| {
                    journal.record_failure();
                    if let Err(e) = write_inflight(app, Some(&journal)) {
                        log::warn!("업데이트 실패 횟수 저장 실패: {e}");
                    }
                })
            });
            match applied {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 첫_실행에서_확인_기록을_저장한_뒤_업데이트_창을_연다() {
        let world = ink_platform_fake::FakeWorld::new();
        let service = ink_app::InkService::new(world.ports(), ink_domain::shortcuts::Platform::Win, "1.0.0");
        assert!(service.is_first_run());
        let mut context = tauri::test::mock_context(tauri::test::noop_assets());
        context.package_info_mut().version = "1.0.0".parse().unwrap();
        let app = tauri::test::mock_builder().build(context).unwrap();
        app.manage(Ink(Mutex::new(service)));
        let candidate = OfferedUpdate {
            release_seq: 11,
            version: "1.0.1".into(),
            release_date: None,
            size_bytes: None,
            release_url: String::new(),
            highlights: Vec::new(),
            changes: Vec::new(),
            highlights_en: Vec::new(),
            changes_en: Vec::new(),
            source: OfferSource::NoticeOnly,
        };
        let states = world.notifier.0.lock().unwrap().states;
        finish_check(app.handle(), "1.0.0", 0, Some(candidate), false);
        let saved = world.saved().unwrap();
        let values = &saved["sections"]["settings"]["data"]["values"];
        assert!(values["update.lastCheckAt"].as_str().unwrap().parse::<u64>().is_ok());
        assert_eq!(values["update.lastReleaseSeq"], 11);
        assert_eq!(world.notifier.0.lock().unwrap().states, states);
        let snapshot = current_state().unwrap();
        assert_eq!(snapshot.status, "available");
        assert_eq!(snapshot.current_version, "1.0.0");
        assert_eq!(snapshot.next_version, "1.0.1");
        assert!(app.get_webview_window(UPDATE).is_some());
        CURRENT.lock().unwrap().take();
        PENDING.lock().unwrap().take();
    }
}
