//! Windows `win-exe` / `win-portable` 인앱 자동 업데이터 어댑터(`exe-updater` feature 전용).

use super::inflight::{InflightJournal, Restart};
use super::scheduler::{ApplyOutcome, OfferActionKind, RetryAction, Step, TransferOutcome};
use super::*;
use ink_app::package::UpdateRecord;
use ink_app::IslandKind;
use ink_domain::i18n::Lang;
use ink_platform_windows::{
    package, time,
    updater::{self, apply_nsis, OfferSource, OfferedUpdate, WinFeedReply},
};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use tauri::{AppHandle, Manager, Runtime};
use tauri_plugin_global_shortcut::GlobalShortcutExt;

pub(super) fn ui_channel(offered: &OfferedUpdate) -> &'static str {
    match offered.source {
        OfferSource::ExeInstaller { .. } | OfferSource::NoticeOnly => "win-exe",
        OfferSource::PortableZip { .. } => "win-portable",
    }
}

pub(super) fn action_kind(offered: &OfferedUpdate) -> OfferActionKind {
    match offered.source {
        OfferSource::ExeInstaller { .. } => OfferActionKind::Install,
        OfferSource::PortableZip { .. } => OfferActionKind::DownloadPortable,
        OfferSource::NoticeOnly => OfferActionKind::OpenRelease,
    }
}

fn localized_notes(lang: Lang, offered: &OfferedUpdate) -> UpdateNotes {
    let raw_items = if lang == Lang::En && !offered.note_items_en.is_empty() {
        &offered.note_items_en
    } else {
        &offered.note_items
    };
    let items = raw_items
        .iter()
        .map(|it| UpdateNoteItem {
            category: it.category.clone(),
            title: it.title.clone(),
            summary: it.summary.clone(),
        })
        .collect();
    let total_count = offered.total_changes;
    if lang == Lang::En && (!offered.highlights_en.is_empty() || !offered.changes_en.is_empty()) {
        UpdateNotes {
            highlights: offered.highlights_en.clone(),
            changes: offered.changes_en.clone(),
            items,
            total_count,
        }
    } else {
        UpdateNotes {
            highlights: offered.highlights.clone(),
            changes: offered.changes.clone(),
            items,
            total_count,
        }
    }
}

pub(super) fn make_snapshot(
    revision: u64,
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
        revision,
        offer_id: offered.offer_id(),
        action_kind: action_kind(offered).as_wire_str().into(),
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

pub(super) fn read_inflight<R: Runtime>(app: &AppHandle<R>) -> Option<InflightJournal> {
    let raw = app.state::<Ink>().lock().settings().str("update.inflight").to_string();
    if raw.trim().is_empty() {
        return None;
    }
    serde_json::from_str::<InflightJournal>(&raw).ok()
}

pub(super) fn current_nsis_exe() -> Result<String, String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    if updater::current_backend(Some(&exe)) != ink_domain::package::UpdateBackend::NsisInstaller {
        return Err("not an NSIS installation".into());
    }
    exe.canonicalize()
        .map_err(|e| e.to_string())?
        .into_os_string()
        .into_string()
        .map_err(|_| "non-UTF8 install path".into())
}

fn write_inflight<R: Runtime>(app: &AppHandle<R>, journal: Option<&InflightJournal>) -> Result<(), String> {
    let compact = journal
        .map(|j| j.to_compact_json_capped(2000))
        .transpose()?
        .unwrap_or_default();
    super::save_update_record_off_lock(app, UpdateRecord::Inflight(compact))
}

/// 앱 시작 시 직전 업데이트 적용 결과(`update.inflight`)와 Store↔NSIS 이중 설치 흔적을 한 번 점검하고
/// 자동 팝업 억제 대상 버전(2회 이상 적용 실패)을 돌려준다.
pub(super) fn startup_housekeeping<R: Runtime>(app: &AppHandle<R>) -> Option<String> {
    let current_ver = app.package_info().version.to_string();
    let current_clean = current_ver.trim_start_matches(['v', 'V']).to_string();
    let mut blocked_version = None;

    if let Some(mut journal) = read_inflight(app) {
        let exe = current_nsis_exe();
        let restart = journal.on_restart(&current_clean, exe.as_deref().ok());
        if let Some((action, error_code)) = restart_telemetry(&restart) {
            super::coordinator::record_update_action(app, action, false, "win-nsis", error_code);
        }
        let saved = match restart {
            Restart::Installed => write_inflight(app, None),
            Restart::Failed => {
                island(app, IslandEvent::new(IslandKind::Problem, tr(app, "update.installFailed")));
                write_inflight(app, Some(&journal))
            }
            Restart::OtherInstallation => {
                log::warn!("event=startup_housekeeping outcome=other_installation");
                Ok(())
            }
            Restart::Unchanged => Ok(()),
        };
        if let Err(e) = saved {
            log::warn!("event=startup_housekeeping outcome=inflight_save_failed err={}", e.chars().count());
        }
        if let Ok(exe_path) = exe {
            if journal.blocks_current(&exe_path) {
                blocked_version = Some(journal.to_version().to_string());
            }
        }
    }

    let cur_channel = package::detect_channel();
    if package::detect_opposite_channel_installed(cur_channel) && cur_channel == ink_domain::package::InstallChannel::Unpackaged {
        let h = app.clone();
        let _ = app.run_on_main_thread(move || {
            let state_ref = h.state::<Ink>();
            let (already_notified, lang) = {
                let service = state_ref.lock();
                (service.settings().bool("update.coexistenceNotified"), service.lang())
            };
            if already_notified {
                return;
            }
            let msg = crate::tr_for(lang, "update.coexistenceNotice");
            let mut service = state_ref.lock();
            if !service.settings().bool("update.coexistenceNotified") {
                service.island(IslandEvent::new(IslandKind::Info, msg));
                service.enqueue_update_record_detached(UpdateRecord::CoexistenceNotified);
            }
        });
    }

    let _ = package::unregister_application_restart();
    if let Ok(cache) = app.path().app_cache_dir() {
        let updates_dir = cache.join("updates");
        if let Ok(entries) = std::fs::read_dir(updates_dir) {
            for e in entries.filter_map(Result::ok) {
                let p = e.path();
                if p.extension().is_some_and(|x| x == "exe" || x == "tmp") {
                    let _ = std::fs::remove_file(p);
                }
            }
        }
    }
    blocked_version
}

/// 재시작 판정 결과를 설치 결과 통계로 옮긴다. 다른 설치본·변화 없음은 남기지 않는다.
fn restart_telemetry(restart: &Restart) -> Option<(&'static str, Option<&'static str>)> {
    match restart {
        Restart::Installed => Some(("install_verified", None)),
        Restart::Failed => Some(("install_failed", Some("restart"))),
        Restart::OtherInstallation | Restart::Unchanged => None,
    }
}

pub(super) fn download_and_verify_sync<R: Runtime>(
    app: &AppHandle<R>,
    offered: Arc<OfferedUpdate>,
    cancel: Arc<AtomicBool>,
    on_progress: &dyn Fn(UpdateProgress, bool),
) -> Result<(TransferOutcome, Option<PathBuf>), String> {
    let lang = crate::lang_of(app);
    let Ok(cache) = app.path().app_cache_dir() else {
        return Ok((
            TransferOutcome::Error {
                step: Step::Download,
                retry: super::scheduler::RetryAction::Redownload,
                message: crate::tr_for(lang, "update.error.cacheDir"),
            },
            None,
        ));
    };
    let updates_dir = cache.join("updates");

    let (target, filename, url, size, sha256, signature, require_authenticode, is_portable) = match &offered.source {
        OfferSource::ExeInstaller {
            target,
            filename,
            url,
            size,
            sha256,
            signature,
            require_authenticode,
        } => (target, filename, url, *size, sha256, signature, *require_authenticode, false),
        OfferSource::PortableZip {
            target,
            filename,
            url,
            size,
            sha256,
            signature,
            require_authenticode,
        } => (target, filename, url, *size, sha256, signature, *require_authenticode, true),
        OfferSource::NoticeOnly => {
            let _ = super::open_external_url(&offered.release_url);
            return Ok((TransferOutcome::PortableCompleted, None));
        }
    };

    let spec = updater::AssetDownloadSpec {
        target,
        filename,
        url,
        version: &offered.version,
        size,
        sha256,
        signature,
        require_authenticode,
        cache: &updates_dir,
    };

    let verify_phase = Arc::new(AtomicBool::new(false));
    let vp2 = verify_phase.clone();
    let res = updater::download_and_verify_asset_for(
        &spec,
        lang,
        || !cancel.load(Ordering::Acquire),
        |p| {
            on_progress(
                UpdateProgress {
                    percent: p.percent,
                    downloaded_bytes: p.downloaded_bytes,
                    total_bytes: p.total_bytes,
                    speed_bytes_per_sec: p.speed_bytes_per_sec,
                    eta_seconds: p.eta_seconds,
                },
                false,
            );
        },
        || {
            vp2.store(true, Ordering::Release);
            on_progress(
                UpdateProgress {
                    percent: 100,
                    downloaded_bytes: size,
                    total_bytes: size,
                    speed_bytes_per_sec: 0,
                    eta_seconds: None,
                },
                true,
            );
        },
    );

    if cancel.load(Ordering::Acquire) {
        return Ok((TransferOutcome::Cancelled, None));
    }

    match res {
        Ok(path) => {
            if is_portable {
                let (tx, rx) = std::sync::mpsc::sync_channel::<bool>(1);
                let p_show = path.clone();
                if app
                    .run_on_main_thread(move || {
                        let _ = tx.send(crate::reveal_path(&p_show));
                    })
                    .is_err()
                {
                    return Ok((
                        TransferOutcome::Error {
                            step: Step::Apply,
                            retry: RetryAction::Reapply,
                            message: crate::tr_for(lang, "update.error.portableReveal"),
                        },
                        Some(path),
                    ));
                }
                let revealed = rx.recv_timeout(std::time::Duration::from_secs(5)).unwrap_or(false);
                if revealed {
                    island(app, IslandEvent::new(IslandKind::Info, crate::tr_for(lang, "update.portableSaved")));
                    Ok((TransferOutcome::PortableCompleted, None))
                } else {
                    Ok((
                        TransferOutcome::Error {
                            step: Step::Apply,
                            retry: RetryAction::Reapply,
                            message: crate::tr_for(lang, "update.error.portableReveal"),
                        },
                        Some(path),
                    ))
                }
            } else {
                Ok((TransferOutcome::Ready, Some(path)))
            }
        }
        Err(msg) => {
            let step = if verify_phase.load(Ordering::Acquire) {
                Step::Verify
            } else {
                Step::Download
            };
            Ok((
                TransferOutcome::Error {
                    step,
                    retry: super::scheduler::RetryAction::Redownload,
                    message: msg,
                },
                None,
            ))
        }
    }
}

pub(super) enum PreApplyCheck {
    Valid { release_seq: u64 },
    Withdrawn { release_seq: u64 },
    Superseded { release_seq: u64, offer: Arc<OfferedUpdate> },
    RateLimited {
        status: u16,
        retry_after: Option<String>,
        date: Option<String>,
        message: String,
    },
    Hold(String),
}

/// Ready 적용 직전 최신 서명 피드를 조건부 재조회해 철회·상위 교체를 차단한다.
pub(super) fn verify_ready_before_apply(
    current_version: &str,
    last_seen_seq: u64,
    offered: &OfferedUpdate,
    lang: Lang,
    enabled: &dyn Fn() -> bool,
) -> PreApplyCheck {
    match updater::check_metadata_v2(current_version, last_seen_seq, true, enabled) {
        Ok(WinFeedReply::Fresh { validated, .. } | WinFeedReply::NotModified { validated, .. }) => {
            let seq = validated.release_seq;
            match validated.offer {
                None => PreApplyCheck::Withdrawn { release_seq: seq },
                Some(latest) if latest.offer_id() != offered.offer_id() => PreApplyCheck::Superseded {
                    release_seq: seq,
                    offer: Arc::new(latest),
                },
                Some(_) => PreApplyCheck::Valid { release_seq: seq },
            }
        }
        Err(ink_platform_windows::updater::WinCheckError::RateLimited { status, retry_after, date }) => PreApplyCheck::RateLimited {
            status,
            retry_after,
            date,
            message: crate::tr_for(lang, "update.error.rateLimitedHold"),
        },
        Err(_) => PreApplyCheck::Hold(crate::tr_for(lang, "update.error.verifyFeedHold")),
    }
}

/// 적용 직전 재검사 → 백업 → `update.inflight` 기록 → SHA-256 재확인 → NSIS 무인 설치 실행 + 성공 시 핀 해제/종료 · 실패 시 롤백.
pub(super) fn apply_ready_on_main<R: Runtime>(app: &AppHandle<R>, offered: Arc<OfferedUpdate>, path: Option<PathBuf>) -> ApplyOutcome {
    let lang = crate::lang_of(app);
    let Some(path) = path else {
        return ApplyOutcome::Failed {
            message: crate::tr_for(lang, "update.error.missingStaged"),
            retry: RetryAction::Redownload,
        };
    };

    if time::unix_now() > offered.expires_at {
        let _ = std::fs::remove_file(&path);
        return ApplyOutcome::Failed {
            message: crate::tr_for(lang, "update.error.feedExpired"),
            retry: RetryAction::Redownload,
        };
    }

    match &offered.source {
        OfferSource::PortableZip { sha256, .. } => {
            let hash = apply_nsis::sha256_file_io(&path).map_err(|e| crate::trf_for(lang, "update.error.readInstaller", &[("err", &e)]));
            if let Err(outcome) = verify_staged_hash(lang, &path, sha256, hash) {
                return outcome;
            }
            if crate::reveal_path(&path) {
                island(app, IslandEvent::new(IslandKind::Info, crate::tr_for(lang, "update.portableSaved")));
                ApplyOutcome::PortableCompleted
            } else {
                ApplyOutcome::Failed {
                    message: crate::tr_for(lang, "update.error.portableReveal"),
                    retry: RetryAction::Reapply,
                }
            }
        }
        OfferSource::NoticeOnly => {
            let _ = super::open_external_url(&offered.release_url);
            ApplyOutcome::PortableCompleted
        }
        OfferSource::ExeInstaller { sha256, .. } => {
            // 판서 세션·녹화 저장 중이면 절대 종료/적용하지 않고 Ready 상태를 유지한다.
            let (busy, settings_path) = {
                let state_ref = app.state::<Ink>();
                let ink = state_ref.lock();
                (ink.has_active_session_or_recording(), PathBuf::from(ink.store_path()))
            };
            if busy {
                island(app, IslandEvent::new(IslandKind::Info, crate::tr_for(lang, "update.busyKeepReady")));
                return ApplyOutcome::BusyKeepReady;
            }

            let Ok(nsis_exe) = current_nsis_exe() else {
                return ApplyOutcome::Failed {
                    message: crate::tr_for(lang, "update.error.nsisOnly"),
                    retry: RetryAction::OpenRelease,
                };
            };

            // 최종 SHA-256 검증을 단축키 해제 전에 먼저 수행한다.
            let hash = apply_nsis::sha256_file_io(&path).map_err(|e| crate::trf_for(lang, "update.error.readInstaller", &[("err", &e)]));
            if let Err(outcome) = verify_staged_hash(lang, &path, sha256, hash) {
                return outcome;
            }

            // 백업이 최신 설정을 담도록 밀린 쓰기를 먼저 반영한다(서비스 잠금 밖). 못 끝내도 종료 때 한 번 더 쓰므로 경고만 남긴다.
            if let Some(store) = app.try_state::<ink_store::StoreHandle>() {
                if !store.flush_bounded() {
                    log::warn!("event=apply_prepared settings_flush=incomplete");
                }
            }
            let current_clean = app.package_info().version.to_string().trim_start_matches(['v', 'V']).to_string();
            if let Err(e) = ink_store::backup_pre_update(&settings_path, &current_clean) {
                log::warn!("event=apply_prepared outcome=backup_failed");
                return ApplyOutcome::Failed {
                    message: e,
                    retry: RetryAction::Reapply,
                };
            }

            let prev = read_inflight(app);
            let journal = InflightJournal::begin(current_clean, &offered.version, nsis_exe, localized_notes(lang, &offered), prev.as_ref());
            if let Err(e) = write_inflight(app, Some(&journal)) {
                return ApplyOutcome::Failed {
                    message: e,
                    retry: RetryAction::Reapply,
                };
            }

            let _ = package::register_application_restart("--restarted-after-update");
            let _ = app.global_shortcut().unregister_all();

            match apply_nsis::launch_nsis_update(&path, sha256) {
                Ok(()) => {
                    // 실행 성공 뒤에만 핀을 해제해 실패 시 핀이 사라지지 않게 보장한다.
                    app.state::<Ink>().lock().unpin_all(false);
                    // app.exit(0)이 텔레메트리 flush_shutdown을 바로 트리거하므로 종료 직전에 먼저 기록한다.
                    super::coordinator::record_update_action(app, "install_launched", false, "win-nsis", None);
                    crate::clipboard_vault::mark_update_handoff(app);
                    app.exit(0);
                    ApplyOutcome::LaunchedExit
                }
                Err(e) => {
                    // 롤백: 단축키 복원, Restart 등록 해제, 직전 저널 상태로 복원
                    let _ = package::unregister_application_restart();
                    let _ = write_inflight(app, prev.as_ref());
                    app.state::<Ink>().lock().restore_hotkeys();
                    island(app, IslandEvent::new(IslandKind::Problem, crate::tr_for(lang, "update.installFailed")));
                    launch_failure(lang, &path, e)
                }
            }
        }
    }
}

fn launch_failure(lang: Lang, path: &std::path::Path, error: apply_nsis::LaunchNsisError) -> ApplyOutcome {
    use apply_nsis::LaunchNsisError;
    let (message, retry) = match error {
        LaunchNsisError::Missing => (crate::tr_for(lang, "update.error.missingStaged"), RetryAction::Redownload),
        LaunchNsisError::IntegrityMismatch => {
            discard_changed_file(path);
            (crate::tr_for(lang, "update.error.integrityChanged"), RetryAction::Redownload)
        }
        LaunchNsisError::Read(e) => (crate::trf_for(lang, "update.error.readInstaller", &[("err", &e)]), RetryAction::Reapply),
        LaunchNsisError::Launch(e) => (crate::trf_for(lang, "update.error.launchInstaller", &[("err", &e)]), RetryAction::Reapply),
    };
    ApplyOutcome::Failed { message, retry }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::update::scheduler::{
        reduce, CheckTrigger, ClockAndDate, ClockSample, Effect, Event, GatePresentation, GateSnapshot, Offer, PlatformKind, PopupState,
        SchedulerConfig, SchedulerCore, SuppressionPolicy,
    };

    #[test]
    fn 재시작_판정은_설치_확인과_재시작_실패만_통계로_남긴다() {
        assert_eq!(restart_telemetry(&Restart::Installed), Some(("install_verified", None)));
        assert_eq!(restart_telemetry(&Restart::Failed), Some(("install_failed", Some("restart"))));
        assert_eq!(restart_telemetry(&Restart::OtherInstallation), None);
        assert_eq!(restart_telemetry(&Restart::Unchanged), None);
    }

    #[test]
    fn launch_nsis_무결성_불일치시_파일삭제와_재다운로드로_분기한다() {
        let path = std::env::temp_dir().join(format!("shookshok-launch-test-{}.tmp", std::process::id()));
        std::fs::write(&path, b"test fixture").unwrap();
        let busy = apply_nsis::LaunchNsisError::Launch(std::io::ErrorKind::PermissionDenied.into());
        assert!(matches!(launch_failure(Lang::Ko, &path, busy), ApplyOutcome::Failed { retry: RetryAction::Reapply, .. }));
        assert!(path.is_file());
        // 첫 시도는 내용 불일치, 다음 시도는 파일 없음이다.
        for _ in 0..2 {
            let error = apply_nsis::launch_nsis_update(&path, &"0".repeat(64)).unwrap_err();
            assert!(matches!(launch_failure(Lang::Ko, &path, error), ApplyOutcome::Failed { retry: RetryAction::Redownload, .. }));
            assert!(!path.exists());
        }
    }

    #[test]
    fn windows_업데이터_보류_및_오류_문구는_영어설정에서_한글을_포함하지_않는다() {
        let path = std::env::temp_dir().join(format!("shookshok-en-upd-{}.tmp", std::process::id()));
        std::fs::write(&path, b"fixture").unwrap();
        let errors = [
            apply_nsis::LaunchNsisError::Missing,
            apply_nsis::LaunchNsisError::IntegrityMismatch,
            apply_nsis::LaunchNsisError::Read(std::io::Error::from(std::io::ErrorKind::PermissionDenied)),
            apply_nsis::LaunchNsisError::Launch(std::io::Error::from(std::io::ErrorKind::NotFound)),
        ];
        for err in errors {
            if let ApplyOutcome::Failed { message, .. } = launch_failure(Lang::En, &path, err) {
                assert!(!message.is_empty());
                assert!(!message.chars().any(|c| ('가'..='힣').contains(&c)), "hangul in en: {message}");
            } else {
                panic!("expected ApplyOutcome::Failed");
            }
        }
        let _ = std::fs::remove_file(&path);
        let en_busy = crate::tr_for(Lang::En, "update.busyKeepReady");
        assert!(!en_busy.chars().any(|c| ('가'..='힣').contains(&c)), "hangul in en: {en_busy}");
    }

    fn dummy_offered(ver: &str, seq: u64) -> OfferedUpdate {
        OfferedUpdate {
            release_seq: seq,
            expires_at: 2_000_000_000,
            version: ver.into(),
            release_date: Some("2026-12-01".into()),
            size_bytes: Some(2048),
            release_url: "https://github.com/djqanrudgns12/screen-ink/releases/tag/v1.0.1".into(),
            highlights: vec!["핵심".into()],
            changes: vec!["수정".into()],
            highlights_en: vec!["Highlight".into()],
            changes_en: vec!["Fix".into()],
            note_items: Vec::new(),
            note_items_en: Vec::new(),
            total_changes: None,
            source: OfferSource::ExeInstaller {
                target: "nsis-x64".into(),
                filename: "Shookshok_1.0.1_x64-setup.exe".into(),
                url: "https://github.com/djqanrudgns12/screen-ink/releases/download/v1.0.1/Shookshok_1.0.1_x64-setup.exe".into(),
                size: 2048,
                sha256: "0".repeat(64),
                signature: "sig".into(),
                require_authenticode: false,
            },
        }
    }

    #[test]
    fn 무교착으로_확인_기록과_후보_스냅숏을_저장한다() {
        let world = ink_platform_fake::FakeWorld::new();
        let mut service = ink_app::InkService::new(world.ports(), ink_domain::shortcuts::Platform::Win, "1.0.0");
        service.save_update_record(UpdateRecord::LastReleaseSeq(42)).unwrap();
        assert_eq!(service.settings().get("update.lastReleaseSeq").and_then(serde_json::Value::as_u64), Some(42));

        let offered = dummy_offered("1.0.1", 42);
        let snap = make_snapshot(7, "1.0.0", Lang::Ko, &offered, "available", UpdateProgress::default(), None);
        assert_eq!(snap.revision, 7);
        assert_eq!(snap.action_kind, "install");
        assert!(snap.offer_id.starts_with("win:42:1.0.1:"));
    }

    #[test]
    fn 온보딩_진행_중에는_자동_업데이트_팝업이_보류되고_종료_시_재평가된다() {
        let offered = dummy_offered("1.0.1", 42);
        let mut core = SchedulerCore::new(
            SchedulerConfig {
                platform: PlatformKind::Windows,
                current_version: "1.0.0".into(),
                auto_enabled: true,
                last_success_unix: 0,
                retry_not_before_unix: 0,
                last_release_seq: 1,
                delay_override_secs: Some(0),
            },
            SuppressionPolicy::default(),
            GateSnapshot {
                mode_idle: true,
                presentation: GatePresentation::Clear,
                locked_or_secure: false,
                onboarding_open: true,
                shortcut_capture: false,
            },
            99,
        );
        let now = ClockAndDate {
            clock: ClockSample {
                mono_ms: 1000,
                unix_secs: 1_760_000_000,
            },
            local_date: "2026-12-01".into(),
            secs_until_local_midnight: 43_200,
        };
        core.offer = super::scheduler::OfferLifecycle::Available(Offer {
            id: offered.offer_id(),
            version: offered.version,
            release_seq: offered.release_seq,
            expires_at: Some(offered.expires_at),
            action_kind: OfferActionKind::Install,
        });
        let blocked_gate = core.gate;
        let eff_deferred = reduce(&mut core, Event::GateChanged { gate: blocked_gate }, now.clone());
        assert!(!eff_deferred.iter().any(|e| matches!(e, Effect::ShowWindow { .. })));
        assert!(matches!(core.popup, PopupState::Deferred { reasons, .. } if reasons.onboarding_open));

        let clear_gate = GateSnapshot {
            onboarding_open: false,
            ..core.gate
        };
        let eff_clear = reduce(&mut core, Event::GateChanged { gate: clear_gate }, now);
        assert!(eff_clear.iter().any(|e| matches!(e, Effect::ShowWindow { focus: false, .. })));
        let _ = CheckTrigger::Startup;
    }
}
