//! Store 패키지 업데이트 조회와 창 소유자가 있는 설치 요청.

/// "지금 업데이트"가 실패한 까닭.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StoreFailure {
    /// `StorePackageUpdateResult.OverallState`가 완료·취소가 아닌 값.
    State(i32),
    /// WinRT 호출 자체가 실패(HRESULT).
    Api(i32),
    /// 이 실행에서는 Store API를 쓸 수 없다(패키지 신원 없음·창 묶기 실패).
    Unavailable,
}

impl StoreFailure {
    /// 관측용 짧은 오류 코드(개인 정보 없음, 32자 안).
    pub fn code(self) -> String {
        match self {
            Self::State(5) => "other_error".into(),
            Self::State(6) => "low_battery".into(),
            Self::State(7) => "wifi_recommended".into(),
            Self::State(8) => "wifi_required".into(),
            Self::State(n) => format!("state_{n}"),
            Self::Api(hr) => format!("hr_{:08x}", hr as u32),
            Self::Unavailable => "unavailable".into(),
        }
    }
}

/// "지금 업데이트"(OS 확인 대화상자를 거친 내려받기·설치)의 결과.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StoreInstallOutcome {
    Completed,
    /// 사용자가 OS 대화상자에서 취소했다.
    Canceled,
    Failed(StoreFailure),
}

/// `StorePackageUpdateState` 정수 값을 결과로 바꾼다(0 대기·1 내려받는 중·2 배포 중·3 완료·4 취소·5~8 오류).
pub fn outcome_from_overall_state(state: i32) -> StoreInstallOutcome {
    match state {
        3 => StoreInstallOutcome::Completed,
        4 => StoreInstallOutcome::Canceled,
        other => StoreInstallOutcome::Failed(StoreFailure::State(other)),
    }
}

/// 패키지 버전 네 칸을 앱 버전 표기로 바꾼다(`2.0.6.0` → `2.0.6`, 마지막 칸이 0이 아니면 그대로 넷).
pub fn version_label(major: u16, minor: u16, build: u16, revision: u16) -> String {
    if revision == 0 {
        format!("{major}.{minor}.{build}")
    } else {
        format!("{major}.{minor}.{build}.{revision}")
    }
}

#[cfg(all(windows, feature = "store-build"))]
pub use os::{check, is_supported, open_product_page, PendingUpdate};

#[cfg(all(windows, feature = "store-build"))]
mod os {
    use super::{outcome_from_overall_state, version_label, StoreFailure, StoreInstallOutcome};
    use crate::package;
    use ink_domain::package::InstallChannel;
    use windows::core::Interface;
    use windows::ApplicationModel::{Package, PackageSignatureKind};
    use windows::Services::Store::{
        StoreContext, StorePackageUpdate, StorePackageUpdateResult, StorePackageUpdateStatus,
    };
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::Shell::IInitializeWithWindow;
    use windows_collections::{IIterable, IVectorView};
    use windows_future::AsyncOperationProgressHandler;

    fn api(e: windows::core::Error) -> StoreFailure {
        StoreFailure::Api(e.code().0)
    }

    fn context_for_window(owner_hwnd: isize) -> Result<StoreContext, StoreFailure> {
        if owner_hwnd == 0 {
            return Err(StoreFailure::Unavailable);
        }
        let ctx = StoreContext::GetDefault().map_err(api)?;
        let init: IInitializeWithWindow = ctx.cast().map_err(api)?;
        // SAFETY: UI 스레드에서 이 프로세스가 소유한 창의 HWND를 전달한다.
        unsafe { init.Initialize(HWND(owner_hwnd as *mut _)) }.map_err(api)?;
        Ok(ctx)
    }

    pub fn is_supported() -> bool {
        package::is_packaged()
            && package::detect_channel() == InstallChannel::MsixStore
            && Package::Current()
                .and_then(|p| p.SignatureKind())
                .is_ok_and(|kind| kind == PackageSignatureKind::Store)
    }

    pub fn open_product_page(url: &str) -> bool {
        use windows::core::{w, HSTRING};
        use windows::Win32::UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL};
        // SAFETY: 호출 동안 유효한 URI를 기본 프로토콜 처리기에 전달한다.
        let result = unsafe { ShellExecuteW(None, w!("open"), &HSTRING::from(url), None, None, SW_SHOWNORMAL) };
        result.0 as isize > 32
    }

    #[derive(Clone)]
    pub struct PendingUpdate {
        pub version: String,
        packages: Vec<Option<StorePackageUpdate>>,
    }

    /// UI 스레드에서 조회를 시작하고 WinRT 완료 통지에서 패키지 목록을 돌려준다.
    pub fn check(
        owner_hwnd: isize,
        finished: impl FnOnce(Result<Option<PendingUpdate>, StoreFailure>) + Send + 'static,
    ) -> Result<(), StoreFailure> {
        if !is_supported() {
            finished(Ok(None));
            return Ok(());
        }
        context_for_window(owner_hwnd)?
            .GetAppAndOptionalStorePackageUpdatesAsync()
            .map_err(api)?
            .when(move |result| finished(result.map_err(api).and_then(read_packages)))
            .map_err(api)
    }

    fn read_packages(updates: IVectorView<StorePackageUpdate>) -> Result<Option<PendingUpdate>, StoreFailure> {
        let size = updates.Size().map_err(api)?;
        if size == 0 {
            return Ok(None);
        }
        let current = Package::Current().and_then(|p| p.Id()).map_err(api)?;
        let family = current.FamilyName().map_err(api)?;
        let installed = current.Version().map_err(api)?;
        let installed = (installed.Major, installed.Minor, installed.Build, installed.Revision);
        let mut version = String::new();
        let mut packages = Vec::new();
        for i in 0..size {
            let update = updates.GetAt(i).map_err(api)?;
            // Package는 업데이트 대상인 설치 패키지를 가리킬 수도 있다.
            // 선택 패키지의 버전이나 현재 버전을 새 앱 버전으로 표시하지 않는다.
            if let Ok(id) = update.Package().and_then(|p| p.Id()) {
                if id.FamilyName().ok().as_ref() == Some(&family) {
                    if let Ok(v) = id.Version() {
                        if (v.Major, v.Minor, v.Build, v.Revision) > installed {
                            version = version_label(v.Major, v.Minor, v.Build, v.Revision);
                        }
                    }
                }
            }
            packages.push(Some(update));
        }
        Ok(Some(PendingUpdate { version, packages }))
    }

    impl PendingUpdate {
        /// UI 스레드에서 창을 묶고 OS 설치 대화상자를 요청한다. 결과는 비동기로 돌아온다.
        pub fn install(
            self,
            owner_hwnd: isize,
            progress: impl Fn(u8) + Send + 'static,
            finished: impl FnOnce(StoreInstallOutcome) + Send + 'static,
        ) -> Result<(), StoreFailure> {
            let ctx = context_for_window(owner_hwnd)?;
            let packages = IIterable::<StorePackageUpdate>::from(self.packages);
            let op = ctx
                .RequestDownloadAndInstallStorePackageUpdatesAsync(&packages)
                .map_err(api)?;
            let _ = op.SetProgress(&AsyncOperationProgressHandler::<
                StorePackageUpdateResult,
                StorePackageUpdateStatus,
            >::new(move |_, status| {
                progress((status.TotalDownloadProgress.clamp(0.0, 1.0) * 100.0) as u8);
                Ok(())
            }));
            op.when(move |result| {
                let outcome = match result.and_then(|r| r.OverallState()) {
                    Ok(state) => outcome_from_overall_state(state.0),
                    Err(e) if e.code().0 == 0x800704c7u32 as i32 => StoreInstallOutcome::Canceled,
                    Err(e) => StoreInstallOutcome::Failed(api(e)),
                };
                finished(outcome);
            })
            .map_err(api)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 설치_상태_정수를_완료_취소_실패로_가른다() {
        assert_eq!(outcome_from_overall_state(3), StoreInstallOutcome::Completed);
        assert_eq!(outcome_from_overall_state(4), StoreInstallOutcome::Canceled);
        assert_eq!(
            outcome_from_overall_state(5),
            StoreInstallOutcome::Failed(StoreFailure::State(5))
        );
        // 대기·내려받는 중·배포 중에서 끝났다면 완료가 아니다.
        for unfinished in [0, 1, 2] {
            assert!(matches!(
                outcome_from_overall_state(unfinished),
                StoreInstallOutcome::Failed(_)
            ));
        }
    }

    #[test]
    fn 오류_코드는_짧고_개인_정보가_없다() {
        assert_eq!(StoreFailure::State(8).code(), "wifi_required");
        assert_eq!(StoreFailure::State(1).code(), "state_1");
        assert_eq!(StoreFailure::Api(0x8007_0005_u32 as i32).code(), "hr_80070005");
        assert_eq!(StoreFailure::Unavailable.code(), "unavailable");
        for f in [
            StoreFailure::State(-1),
            StoreFailure::Api(i32::MIN),
            StoreFailure::Unavailable,
        ] {
            assert!(f.code().len() <= 32);
        }
    }

    #[test]
    fn 패키지_버전의_마지막_칸이_있으면_함께_표시한다() {
        assert_eq!(version_label(2, 0, 6, 0), "2.0.6");
        assert_eq!(version_label(2, 1, 0, 3), "2.1.0.3");
    }
}
