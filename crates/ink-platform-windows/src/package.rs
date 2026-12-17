//! Windows MSIX 패키지 모드 감지·StartupTask·전체 화면 감지·자동 재시작 등록 어댑터(D3 · 11-distribution §5·§7).
//!
//! - `Cargo.toml` 기능(feature)을 늘리지 않고 시스템 DLL(`kernel32.dll`, `shell32.dll`, `combase.dll`)을
//!   동적 조회해 호출한다(네트워크 0 원칙 및 타 작업 흐름과 `Cargo.toml` 충돌 방지).
//! - 비패키지 실행 시에는 `GetCurrentPackageFullName` 한 번(`APPMODEL_ERROR_NO_PACKAGE = 15700`)으로
//!   즉시 반환해 WinRT 초기화를 건너뛴다.

use ink_app::ports::{AutostartControl, PackageRuntime, PresentationProbe, PresentationState};
use ink_domain::package::{
    autostart_backend, classify_channel, evaluate_startup_task, AutostartBackend, AutostartNotice, InstallChannel, PackageSignature,
    StartupTaskState, STARTUP_TASK_ID,
};
use std::ffi::c_void;
use std::ptr::null_mut;
use std::time::{Duration, Instant};
use windows::core::{GUID, HRESULT};
use windows_sys::Win32::Foundation::{FreeLibrary, HMODULE};
use windows_sys::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress, LoadLibraryW};

const ERROR_SUCCESS: i32 = 0;
const ERROR_INSUFFICIENT_BUFFER: i32 = 122;
const RESTART_NO_CRASH: u32 = 1;
const RESTART_NO_HANG: u32 = 2;
const RESTART_NO_REBOOT: u32 = 8;

/// WinRT 인터페이스 IID (`windows 0.62.2` 메타데이터 기준 검증됨).
const IID_IPACKAGE_STATICS: GUID = GUID::from_u128(0x4e534bdf_2960_4878_97a4_9624deb72f2d);
const IID_IPACKAGE4: GUID = GUID::from_u128(0x65aed1ae_b95b_450c_882b_6255187f397e);
const IID_IPACKAGE6: GUID = GUID::from_u128(0x8b1ad942_12d7_4754_ae4e_638cbc0e3a2e);
const IID_ISTARTUP_TASK_STATICS: GUID = GUID::from_u128(0xee5b60bd_a148_41a7_b26e_e8b88a1e62f8);
const IID_IAPP_INSTANCE_STATICS: GUID = GUID::from_u128(0x9d11e77f_9ea6_47af_a6ec_46784c5ba254);
const IID_IACTIVATED_EVENT_ARGS: GUID = GUID::from_u128(0xcf651713_cd08_4fd8_b697_a281b6544e2e);
const IID_IASYNC_INFO: GUID = GUID::from_u128(0x00000036_0000_0000_c000_000000000046);
const ACTIVATION_KIND_STARTUP_TASK: i32 = 1020;

const RO_INIT_MULTITHREADED: i32 = 1;
const S_OK: i32 = 0;
const S_FALSE: i32 = 1;
const RPC_E_CHANGED_MODE: i32 = -2147417850; // 0x80010106

const ASYNC_STATUS_STARTED: i32 = 0;
const ASYNC_STATUS_COMPLETED: i32 = 1;
const ASYNC_STATUS_CANCELED: i32 = 2;

const WINRT_WAIT_TIMEOUT: Duration = Duration::from_secs(5);

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

struct LoadedModule {
    handle: HMODULE,
    owned: bool,
}

impl LoadedModule {
    fn existing(name: &str) -> Option<Self> {
        let w = wide(name);
        // SAFETY: NUL 종료 UTF-16 문자열로 이미 로드된 모듈 핸들만 조회한다.
        let handle = unsafe { GetModuleHandleW(w.as_ptr()) };
        if handle.is_null() {
            None
        } else {
            Some(Self { handle, owned: false })
        }
    }

    fn load(name: &str) -> Option<Self> {
        let w = wide(name);
        // SAFETY: 시스템 DLL을 로드하고 Drop에서 해제한다.
        let handle = unsafe { LoadLibraryW(w.as_ptr()) };
        if handle.is_null() {
            None
        } else {
            Some(Self { handle, owned: true })
        }
    }

    fn proc(&self, symbol: &[u8]) -> Option<unsafe extern "system" fn() -> isize> {
        debug_assert!(symbol.ends_with(&[0]));
        // SAFETY: 유효한 모듈 핸들과 NUL 종료 ASCII 심볼 이름을 넘긴다.
        unsafe { GetProcAddress(self.handle, symbol.as_ptr()) }
    }
}

impl Drop for LoadedModule {
    fn drop(&mut self) {
        if self.owned && !self.handle.is_null() {
            // SAFETY: `LoadLibraryW`로 직접 올린 모듈만 해제한다.
            unsafe {
                FreeLibrary(self.handle);
            }
        }
    }
}

// ───────────────────────── Win32 패키지·알림·재시작 API ─────────────────────────

type GetCurrentPackageNameFn = unsafe extern "system" fn(*mut u32, *mut u16) -> i32;

fn query_package_name(symbol: &[u8]) -> Option<String> {
    let k32 = LoadedModule::existing("kernel32.dll")?;
    let proc = k32.proc(symbol)?;
    // SAFETY: `kernel32.dll`의 `GetCurrentPackageFullName`/`GetCurrentPackageFamilyName` 시그니처와 같다.
    let func: GetCurrentPackageNameFn = unsafe { std::mem::transmute::<unsafe extern "system" fn() -> isize, GetCurrentPackageNameFn>(proc) };

    let mut len: u32 = 0;
    // SAFETY: 길이만 먼저 묻는다.
    let rc = unsafe { func(&mut len, null_mut()) };
    if rc != ERROR_INSUFFICIENT_BUFFER || len == 0 {
        return None;
    }

    let mut buf = vec![0u16; len as usize];
    // SAFETY: OS가 요구한 길이만큼 할당한 버퍼를 넘긴다.
    let rc = unsafe { func(&mut len, buf.as_mut_ptr()) };
    if rc != ERROR_SUCCESS {
        return None;
    }
    let text_len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    Some(String::from_utf16_lossy(&buf[..text_len]))
}

/// 현재 프로세스가 MSIX 패키지 컨텍스트로 실행 중인지(가장 싼 판정, Win8+).
pub fn is_packaged() -> bool {
    let Some(k32) = LoadedModule::existing("kernel32.dll") else {
        return false;
    };
    let Some(proc) = k32.proc(b"GetCurrentPackageFullName\0") else {
        return false;
    };
    // SAFETY: `GetCurrentPackageFullName` 시그니처와 같다.
    let func: GetCurrentPackageNameFn = unsafe { std::mem::transmute::<unsafe extern "system" fn() -> isize, GetCurrentPackageNameFn>(proc) };
    let mut len: u32 = 0;
    // SAFETY: 버퍼 없이 길이만 조회한다. 패키지면 `ERROR_INSUFFICIENT_BUFFER`, 아니면 `APPMODEL_ERROR_NO_PACKAGE(15700)`.
    unsafe { func(&mut len, null_mut()) == ERROR_INSUFFICIENT_BUFFER }
}

/// 패키지 모드일 때 현재 패키지의 FullName(`Name_Version_Arch__PublisherId`).
pub fn current_package_full_name() -> Option<String> {
    query_package_name(b"GetCurrentPackageFullName\0")
}

/// 패키지 모드일 때 현재 패키지의 FamilyName(`Name_PublisherId`).
pub fn current_package_family_name() -> Option<String> {
    query_package_name(b"GetCurrentPackageFamilyName\0")
}

/// 패키지 모드일 때 현재 앱의 사용자 모델 ID(`PackageFamilyName!AppId`).
pub fn current_application_user_model_id() -> Option<String> {
    query_package_name(b"GetCurrentApplicationUserModelId\0")
}

/// 현재 실행 중인 설치 채널(`Unpackaged` / `MsixStore` / `MsixDirect`)을 판정한다.
/// 실행 중에는 바뀌지 않으므로 한 번만 판정한다(`Package.Current`는 다른 프로세스를 거친다).
pub fn detect_channel() -> InstallChannel {
    static CHANNEL: std::sync::OnceLock<InstallChannel> = std::sync::OnceLock::new();
    *CHANNEL.get_or_init(|| {
        if !is_packaged() {
            return InstallChannel::Unpackaged;
        }
        let info = query_winrt_package_info();
        classify_channel(true, info.app_installer_uri.is_some(), info.signature)
    })
}

/// `.appinstaller`로 설치된 직접 배포판이면 해당 `.appinstaller` 주소를 돌려준다.
pub fn app_installer_uri() -> Option<String> {
    if !is_packaged() {
        return None;
    }
    query_winrt_package_info().app_installer_uri
}

fn read_hkcu_sz(subkey: &str, value_name: &str) -> Option<String> {
    read_reg_sz(windows_sys::Win32::System::Registry::HKEY_CURRENT_USER, subkey, value_name)
}

fn read_reg_sz(hkey: windows_sys::Win32::System::Registry::HKEY, subkey: &str, value_name: &str) -> Option<String> {
    use windows_sys::Win32::System::Registry::{RegGetValueW, RRF_RT_REG_SZ};
    let key_w = wide(subkey);
    let val_w = wide(value_name);
    let mut bytes: u32 = 0;
    let rc = unsafe { RegGetValueW(hkey, key_w.as_ptr(), val_w.as_ptr(), RRF_RT_REG_SZ, null_mut(), null_mut(), &mut bytes) };
    if rc != ERROR_SUCCESS as u32 || bytes < 2 {
        return None;
    }
    let mut buf = vec![0u16; (bytes as usize).div_ceil(2)];
    let rc = unsafe { RegGetValueW(hkey, key_w.as_ptr(), val_w.as_ptr(), RRF_RT_REG_SZ, null_mut(), buf.as_mut_ptr().cast(), &mut bytes) };
    if rc != ERROR_SUCCESS as u32 {
        return None;
    }
    let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    let text = String::from_utf16_lossy(&buf[..end]).trim().to_string();
    (!text.is_empty()).then_some(text)
}

fn read_reg_dword(hkey: windows_sys::Win32::System::Registry::HKEY, subkey: &str, value_name: &str) -> Option<u32> {
    use windows_sys::Win32::System::Registry::{RegGetValueW, RRF_RT_REG_DWORD};
    let key_w = wide(subkey);
    let val_w = wide(value_name);
    let mut data: u32 = 0;
    let mut bytes: u32 = std::mem::size_of::<u32>() as u32;
    // SAFETY: DWORD 크기 버퍼 하나를 넘겨 레지스트리 값을 읽기만 한다.
    let rc = unsafe {
        RegGetValueW(
            hkey,
            key_w.as_ptr(),
            val_w.as_ptr(),
            RRF_RT_REG_DWORD,
            null_mut(),
            (&mut data as *mut u32).cast(),
            &mut bytes,
        )
    };
    (rc == ERROR_SUCCESS as u32).then_some(data)
}

/// 현재 사용자 Run 레지스트리(`HKCU\...\Run\<value_name>`) 값을 읽는다.
pub fn hkcu_run_value(value_name: &str) -> Option<String> {
    read_hkcu_sz(r"Software\Microsoft\Windows\CurrentVersion\Run", value_name)
}

/// 컴퓨터 전체 Run 레지스트리(`HKLM\...\Run\<value_name>`) 값을 읽는다. 옛 판이 관리자 권한으로 돌 때 여기에 쓴 값을 찾는 데 쓴다.
pub fn hklm_run_value(value_name: &str) -> Option<String> {
    read_reg_sz(
        windows_sys::Win32::System::Registry::HKEY_LOCAL_MACHINE,
        r"Software\Microsoft\Windows\CurrentVersion\Run",
        value_name,
    )
}

/// 관리자 정책(`HKLM/HKCU\...\Policies\...` `DisableOnboarding=1`) 또는 설정 폴더 `.disable-onboarding` 마커 여부를 반환한다.
pub fn is_onboarding_disabled_by_policy(config_dir: Option<&std::path::Path>) -> bool {
    use windows_sys::Win32::System::Registry::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE};
    const POLICY_SUBKEYS: &[&str] = &[
        r"SOFTWARE\Policies\Shookshok",
        r"SOFTWARE\Policies\com.ssamuniverse.shookshok",
    ];
    let reg_disabled = POLICY_SUBKEYS.iter().any(|subkey| {
        read_reg_dword(HKEY_LOCAL_MACHINE, subkey, "DisableOnboarding") == Some(1)
            || read_reg_dword(HKEY_CURRENT_USER, subkey, "DisableOnboarding") == Some(1)
    });
    reg_disabled || config_dir.is_some_and(is_onboarding_disabled_by_marker)
}

fn is_onboarding_disabled_by_marker(config_dir: &std::path::Path) -> bool {
    config_dir.join(".disable-onboarding").is_file()
}

fn normalize_dir_key(path: &std::path::Path) -> String {
    let s = path.to_string_lossy().replace('/', "\\");
    s.trim_end_matches('\\').to_ascii_lowercase()
}

/// NSIS currentUser 설치 레코드의 설치 경로(`InstallLocation` 또는 `UninstallString` 부모)를 읽는다.
pub fn nsis_install_location() -> Option<std::path::PathBuf> {
    const SUBKEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\Shookshok";
    if let Some(loc) = read_hkcu_sz(SUBKEY, "InstallLocation") {
        return Some(nsis_location_path(&loc).to_path_buf());
    }
    let uninst = read_hkcu_sz(SUBKEY, "UninstallString")?;
    let trimmed = uninst.trim().trim_matches('"');
    std::path::Path::new(trimmed).parent().map(|p| p.to_path_buf())
}

// Tauri NSIS는 공백이 없는 경로도 큰따옴표 한 쌍으로 감싸서 기록한다.
fn nsis_location_path(loc: &str) -> &std::path::Path {
    std::path::Path::new(loc.strip_prefix('"').and_then(|p| p.strip_suffix('"')).unwrap_or(loc))
}

/// 현재 실행 중인 비패키지 앱이 NSIS 설치본인지 판정한다(`uninstall.exe` 동거 + HKCU `InstallLocation` 일치).
pub fn is_nsis_install(exe_path: &std::path::Path) -> bool {
    let Some(exe_dir) = exe_path.parent() else { return false };
    is_nsis_install_with(exe_dir, nsis_install_location().as_deref())
}

fn is_nsis_install_with(exe_dir: &std::path::Path, registered_dir: Option<&std::path::Path>) -> bool {
    if !exe_dir.join("uninstall.exe").is_file() {
        return false;
    }
    let Some(reg) = registered_dir else { return false };
    normalize_dir_key(exe_dir) == normalize_dir_key(reg)
}

fn store_package_dir_exists(local_app_data: &std::path::Path) -> bool {
    let packages = local_app_data.join("Packages");
    let Ok(entries) = std::fs::read_dir(packages) else { return false };
    entries.filter_map(Result::ok).any(|e| {
        let name = e.file_name();
        let s = name.to_string_lossy();
        ink_domain::package::is_store_package_family(&s) && e.path().is_dir()
    })
}

/// Store 판과 NSIS 판이 동시에 설치되어 있는지 감지한다(Feature 무관).
pub fn detect_opposite_channel_installed(current_channel: InstallChannel) -> bool {
    match current_channel {
        InstallChannel::MsixStore => nsis_install_location().is_some_and(|dir| dir.join("uninstall.exe").is_file()),
        InstallChannel::Unpackaged => std::env::var_os("LOCALAPPDATA")
            .map(std::path::PathBuf::from)
            .is_some_and(|dir| store_package_dir_exists(&dir)),
        InstallChannel::MsixDirect => false,
    }
}

/// MSIX 패키지별 VFS Roaming 경로에
/// 기존 설정 파일(또는 `.bak`)이 남아 있는지 확인한다.
pub fn store_vfs_settings_exist_in(local_app_data: &std::path::Path) -> bool {
    let packages = local_app_data.join("Packages");
    let Ok(entries) = std::fs::read_dir(packages) else { return false };
    entries.filter_map(Result::ok).any(|e| {
        let name = e.file_name();
        let s = name.to_string_lossy();
        if !ink_domain::package::is_store_package_family(&s) || !e.path().is_dir() {
            return false;
        }
        let roaming = e.path().join("LocalCache").join("Roaming");
        ["Shookshok", "screen-ink"].iter().any(|folder| {
            let dir = roaming.join(folder);
            dir.join("settings.json").is_file() || dir.join("settings.json.bak").is_file()
        })
    })
}

/// 현재 사용자 `LOCALAPPDATA` 아래 Store VFS 경로에 기존 설정 흔적이 있는지 확인한다.
pub fn store_vfs_settings_exist() -> bool {
    std::env::var_os("LOCALAPPDATA")
        .map(std::path::PathBuf::from)
        .is_some_and(|dir| store_vfs_settings_exist_in(&dir))
}

/// `SHQueryUserNotificationState`의 `QUNS_BUSY`(전체 화면 앱 실행 중 또는 발표 설정 적용).
const QUNS_BUSY: i32 = 2;

/// 화면 좌표 사각형(왼쪽·위·오른쪽·아래, 오른쪽·아래는 끝 바로 다음 픽셀).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ScreenRect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

/// 전경 창이 모니터를 덮는 모양. 판정 근거를 관측·시험할 수 있게 사실만으로 나눈다.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ForegroundCover {
    /// 모니터를 다 덮지 않는다(일반 창, 제목 표시줄이 있는 최대화 창).
    None,
    /// 최대화가 아닌 창(또는 작업 영역을 넘어 늘린 최대화 창)이 모니터 전체를 덮는다 — 발표·영상·브라우저 전체 화면.
    Fullscreen,
    /// 제목 표시줄 없는 최대화 창이 작업 표시줄 자동 숨김(작업 영역 = 모니터 영역) 때문에 모니터를 덮는다.
    /// 모양만으로는 진짜 전체 화면과 구별되지 않아 셸 상태로 한 번 더 가린다([`presentation_from`]).
    ZoomedBorderless,
}

/// 전경 창의 사실(최대화 여부·제목 표시줄 유무·화면 좌표 내용 영역·모니터 영역·작업 영역)로 덮는 모양을 판정한다.
pub fn classify_foreground_cover(zoomed: bool, has_caption: bool, client: ScreenRect, monitor: ScreenRect, work: ScreenRect) -> ForegroundCover {
    if zoomed && has_caption {
        return ForegroundCover::None;
    }
    let covers = client.left <= monitor.left && client.top <= monitor.top && client.right >= monitor.right && client.bottom >= monitor.bottom;
    if !covers {
        return ForegroundCover::None;
    }
    // 작업 표시줄이 보이면 최대화 창은 작업 영역까지만 커진다. 그런데도 모니터를 덮었다면 앱이 일부러 늘린 전체 화면이다.
    if zoomed && work == monitor {
        ForegroundCover::ZoomedBorderless
    } else {
        ForegroundCover::Fullscreen
    }
}

/// 셸 알림 상태와 전경 창 덮음으로 발표 상태를 정한다(Option A Fail-Open: 명백한 `Blocked`만 보류).
/// - 셸이 발표·전체 화면(D3D)·발표 모드(1·3·4)라고 하면 보류한다.
/// - 모니터를 덮는 비최대화 창은 셸 상태와 무관하게 보류한다(셸이 분류하지 않는 브라우저 영상·슬라이드 쇼).
/// - 자동 숨김 작업 표시줄 위의 제목 없는 최대화 창은 셸도 전체 화면(`QUNS_BUSY`)이라고 할 때만 보류한다.
///   셸이 알림을 받는 상태라고 하면 평범한 최대화 앱으로 보고 업데이트 안내를 막지 않는다.
pub fn presentation_from(shell_state: i32, cover: Option<ForegroundCover>) -> PresentationState {
    if matches!(shell_state, 1 | 3 | 4) {
        return PresentationState::Blocked;
    }
    match cover {
        Some(ForegroundCover::Fullscreen) => PresentationState::Blocked,
        Some(ForegroundCover::ZoomedBorderless) if shell_state == QUNS_BUSY => PresentationState::Blocked,
        Some(ForegroundCover::ZoomedBorderless | ForegroundCover::None) | None => PresentationState::Clear,
    }
}

/// 발표·전체 화면 앱이 앞에 있는지 3상태로 판정한다(Option A Fail-Open: 명백한 `Blocked`만 보류).
pub fn presentation_state() -> PresentationState {
    use windows_sys::Win32::UI::Shell::SHQueryUserNotificationState;
    let mut state: i32 = 0;
    // SAFETY: `SHQueryUserNotificationState(QUERY_USER_NOTIFICATION_STATE*) -> HRESULT`.
    let hr = unsafe { SHQueryUserNotificationState(&mut state) };
    if hr != S_OK {
        return PresentationState::Clear;
    }
    if matches!(state, 1 | 3 | 4) {
        return PresentationState::Blocked;
    }
    // `QUNS_BUSY(2)`는 교실 복제 화면 등 오탐이 잦으므로 전경 모니터 덮음과 교차 판정한다.
    let cover = foreground_cover();
    if cover == Some(ForegroundCover::ZoomedBorderless) {
        log::debug!("event=presentation_probe cover=zoomed_borderless shell_state={state}");
    }
    presentation_from(state, cover)
}

/// 발표·전체 화면 앱이 앞에 있는지(`SHQueryUserNotificationState`).
pub fn fullscreen_app_active() -> bool {
    presentation_state() == PresentationState::Blocked
}

/// 셸이 발표 모드로 분류하지 않은 브라우저 영상·슬라이드 쇼도 확인한다. 판정은 [`classify_foreground_cover`]가 한다.
fn foreground_cover() -> Option<ForegroundCover> {
    use windows_sys::Win32::{
        Foundation::{POINT, RECT},
        Graphics::Gdi::{ClientToScreen, GetMonitorInfoW, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONULL},
        UI::WindowsAndMessaging::{GetClientRect, GetForegroundWindow, GetShellWindow, GetWindowLongW, GetWindowThreadProcessId, IsZoomed, GWL_STYLE, WS_CAPTION},
    };
    // 전경 창의 내용 영역만 읽는다. 자체 창·작업 표시줄·바탕 화면·NULL 전경은 제외한다.
    unsafe {
        let hwnd = GetForegroundWindow();
        if hwnd.is_null() {
            return Some(ForegroundCover::None);
        }
        let mut pid: u32 = 0;
        GetWindowThreadProcessId(hwnd, &mut pid);
        if pid == std::process::id() {
            return Some(ForegroundCover::None);
        }
        if hwnd == GetShellWindow()
            || matches!(
                crate::screen::class_name(hwnd).as_str(),
                "Progman" | "WorkerW" | "Shell_TrayWnd" | "Shell_SecondaryTrayWnd"
            )
        {
            return Some(ForegroundCover::None);
        }
        let style = GetWindowLongW(hwnd, GWL_STYLE) as u32;
        let zoomed = IsZoomed(hwnd) != 0;
        let has_caption = (style & WS_CAPTION) == WS_CAPTION;
        if zoomed && has_caption {
            return Some(ForegroundCover::None);
        }
        let monitor = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONULL);
        if monitor.is_null() {
            return Some(ForegroundCover::None);
        }
        let mut info: MONITORINFO = std::mem::zeroed();
        info.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
        let mut client: RECT = std::mem::zeroed();
        let mut origin = POINT { x: 0, y: 0 };
        if GetMonitorInfoW(monitor, &mut info) == 0 || GetClientRect(hwnd, &mut client) == 0 || ClientToScreen(hwnd, &mut origin) == 0 {
            return Some(ForegroundCover::None);
        }
        let rect = |r: RECT| ScreenRect {
            left: r.left,
            top: r.top,
            right: r.right,
            bottom: r.bottom,
        };
        let client_screen = ScreenRect {
            left: origin.x,
            top: origin.y,
            right: origin.x + client.right,
            bottom: origin.y + client.bottom,
        };
        Some(classify_foreground_cover(zoomed, has_caption, client_screen, rect(info.rcMonitor), rect(info.rcWork)))
    }
}

/// 업데이트·패치로 종료된 뒤 Windows가 앱을 다시 켜도록 등록한다(`RegisterApplicationRestart`).
/// 충돌·응답 없음·재부팅 시 자동 재시작은 끄고 업데이트 적용 직후에만 켠다.
pub fn register_application_restart(args: &str) -> Result<(), String> {
    let k32 = LoadedModule::existing("kernel32.dll").ok_or_else(|| "kernel32.dll을 찾을 수 없어요".to_string())?;
    let proc = k32.proc(b"RegisterApplicationRestart\0").ok_or_else(|| "RegisterApplicationRestart가 없어요".to_string())?;
    type RegisterFn = unsafe extern "system" fn(*const u16, u32) -> i32;
    // SAFETY: `RegisterApplicationRestart(PCWSTR, DWORD) -> HRESULT`.
    let func: RegisterFn = unsafe { std::mem::transmute::<unsafe extern "system" fn() -> isize, RegisterFn>(proc) };
    let w = wide(args);
    let flags = RESTART_NO_CRASH | RESTART_NO_HANG | RESTART_NO_REBOOT;
    // SAFETY: NUL 종료 UTF-16 인자 문자열을 넘긴다.
    let hr = unsafe { func(w.as_ptr(), flags) };
    if hr >= 0 {
        Ok(())
    } else {
        Err(format!("RegisterApplicationRestart 실패: {hr:#010x}"))
    }
}

/// `RegisterApplicationRestart` 등록을 해제한다.
pub fn unregister_application_restart() -> Result<(), String> {
    let k32 = LoadedModule::existing("kernel32.dll").ok_or_else(|| "kernel32.dll을 찾을 수 없어요".to_string())?;
    let proc = k32.proc(b"UnregisterApplicationRestart\0").ok_or_else(|| "UnregisterApplicationRestart가 없어요".to_string())?;
    type UnregisterFn = unsafe extern "system" fn() -> i32;
    // SAFETY: `UnregisterApplicationRestart() -> HRESULT`.
    let func: UnregisterFn = unsafe { std::mem::transmute::<unsafe extern "system" fn() -> isize, UnregisterFn>(proc) };
    // SAFETY: 인자 없음.
    let hr = unsafe { func() };
    if hr >= 0 {
        Ok(())
    } else {
        Err(format!("UnregisterApplicationRestart 실패: {hr:#010x}"))
    }
}

// ───────────────────────── WinRT COM 최소 래퍼 (`combase.dll`) ─────────────────────────

#[repr(C)]
struct IUnknownVtbl {
    query_interface: unsafe extern "system" fn(*mut c_void, *const GUID, *mut *mut c_void) -> HRESULT,
    add_ref: unsafe extern "system" fn(*mut c_void) -> u32,
    release: unsafe extern "system" fn(*mut c_void) -> u32,
}

#[repr(C)]
struct IInspectableVtbl {
    base: IUnknownVtbl,
    get_iids: unsafe extern "system" fn(*mut c_void, *mut u32, *mut *mut GUID) -> HRESULT,
    get_runtime_class_name: unsafe extern "system" fn(*mut c_void, *mut *mut c_void) -> HRESULT,
    get_trust_level: unsafe extern "system" fn(*mut c_void, *mut i32) -> HRESULT,
}

#[repr(C)]
struct IPackageStaticsVtbl {
    base: IInspectableVtbl,
    current: unsafe extern "system" fn(*mut c_void, *mut *mut c_void) -> HRESULT,
}

#[repr(C)]
struct IPackage4Vtbl {
    base: IInspectableVtbl,
    signature_kind: unsafe extern "system" fn(*mut c_void, *mut i32) -> HRESULT,
}

#[repr(C)]
struct IPackage6Vtbl {
    base: IInspectableVtbl,
    get_app_installer_info: unsafe extern "system" fn(*mut c_void, *mut *mut c_void) -> HRESULT,
}

#[repr(C)]
struct IAppInstallerInfoVtbl {
    base: IInspectableVtbl,
    uri: unsafe extern "system" fn(*mut c_void, *mut *mut c_void) -> HRESULT,
}

#[repr(C)]
struct IUriRuntimeClassVtbl {
    base: IInspectableVtbl,
    absolute_uri: unsafe extern "system" fn(*mut c_void, *mut *mut c_void) -> HRESULT,
}

#[repr(C)]
struct IStartupTaskStaticsVtbl {
    base: IInspectableVtbl,
    get_for_current_package_async: unsafe extern "system" fn(*mut c_void, *mut *mut c_void) -> HRESULT,
    get_async: unsafe extern "system" fn(*mut c_void, *mut c_void, *mut *mut c_void) -> HRESULT,
}

#[repr(C)]
struct IStartupTaskVtbl {
    base: IInspectableVtbl,
    request_enable_async: unsafe extern "system" fn(*mut c_void, *mut *mut c_void) -> HRESULT,
    disable: unsafe extern "system" fn(*mut c_void) -> HRESULT,
    state: unsafe extern "system" fn(*mut c_void, *mut i32) -> HRESULT,
}

#[repr(C)]
struct IAppInstanceStaticsVtbl {
    base: IInspectableVtbl,
    recommended_instance: unsafe extern "system" fn(*mut c_void, *mut *mut c_void) -> HRESULT,
    get_activated_event_args: unsafe extern "system" fn(*mut c_void, *mut *mut c_void) -> HRESULT,
}

#[repr(C)]
struct IActivatedEventArgsVtbl {
    base: IInspectableVtbl,
    kind: unsafe extern "system" fn(*mut c_void, *mut i32) -> HRESULT,
}

#[repr(C)]
struct IAsyncInfoVtbl {
    base: IInspectableVtbl,
    id: unsafe extern "system" fn(*mut c_void, *mut u32) -> HRESULT,
    status: unsafe extern "system" fn(*mut c_void, *mut i32) -> HRESULT,
    error_code: unsafe extern "system" fn(*mut c_void, *mut HRESULT) -> HRESULT,
    cancel: unsafe extern "system" fn(*mut c_void) -> HRESULT,
    close: unsafe extern "system" fn(*mut c_void) -> HRESULT,
}

#[repr(C)]
struct IAsyncOperationPtrVtbl {
    base: IInspectableVtbl,
    set_completed: unsafe extern "system" fn(*mut c_void, *mut c_void) -> HRESULT,
    completed: unsafe extern "system" fn(*mut c_void, *mut *mut c_void) -> HRESULT,
    get_results: unsafe extern "system" fn(*mut c_void, *mut *mut c_void) -> HRESULT,
}

#[repr(C)]
struct IAsyncOperationI32Vtbl {
    base: IInspectableVtbl,
    set_completed: unsafe extern "system" fn(*mut c_void, *mut c_void) -> HRESULT,
    completed: unsafe extern "system" fn(*mut c_void, *mut *mut c_void) -> HRESULT,
    get_results: unsafe extern "system" fn(*mut c_void, *mut i32) -> HRESULT,
}

struct ComPtr(*mut c_void);

impl ComPtr {
    fn from_raw(raw: *mut c_void) -> Option<Self> {
        if raw.is_null() {
            None
        } else {
            Some(Self(raw))
        }
    }

    fn as_ptr(&self) -> *mut c_void {
        self.0
    }

    unsafe fn vtbl<T>(&self) -> &T {
        &*(*(self.0 as *const *const T))
    }

    fn query(&self, iid: &GUID) -> Result<ComPtr, HRESULT> {
        let mut out: *mut c_void = null_mut();
        // SAFETY: `self.0`은 유효한 COM 객체 포인터이며 `IUnknown::QueryInterface`는 슬롯 0이다.
        let hr = unsafe { (self.vtbl::<IUnknownVtbl>().query_interface)(self.0, iid, &mut out) };
        if hr.is_ok() {
            ComPtr::from_raw(out).ok_or(HRESULT(-2147467261)) // E_POINTER
        } else {
            Err(hr)
        }
    }
}

impl Drop for ComPtr {
    fn drop(&mut self) {
        if !self.0.is_null() {
            // SAFETY: 소유한 COM 참조 하나를 해제한다.
            unsafe {
                (self.vtbl::<IUnknownVtbl>().release)(self.0);
            }
        }
    }
}

type RoInitializeFn = unsafe extern "system" fn(i32) -> i32;
type RoUninitializeFn = unsafe extern "system" fn();
type RoGetActivationFactoryFn = unsafe extern "system" fn(*mut c_void, *const GUID, *mut *mut c_void) -> HRESULT;
type WindowsCreateStringFn = unsafe extern "system" fn(*const u16, u32, *mut *mut c_void) -> HRESULT;
type WindowsDeleteStringFn = unsafe extern "system" fn(*mut c_void) -> HRESULT;
type WindowsGetStringRawBufferFn = unsafe extern "system" fn(*mut c_void, *mut u32) -> *const u16;

struct ComBase {
    _module: LoadedModule,
    ro_init: RoInitializeFn,
    ro_uninit: RoUninitializeFn,
    ro_factory: RoGetActivationFactoryFn,
    create_string: WindowsCreateStringFn,
    delete_string: WindowsDeleteStringFn,
    raw_buffer: WindowsGetStringRawBufferFn,
}

struct RoGuard<'a> {
    api: &'a ComBase,
    should_uninit: bool,
}

impl Drop for RoGuard<'_> {
    fn drop(&mut self) {
        if self.should_uninit {
            // SAFETY: 이 스레드에서 `RoInitialize`가 성공한 경우에만 짝을 맞춰 호출한다.
            unsafe {
                (self.api.ro_uninit)();
            }
        }
    }
}

struct HString<'a> {
    api: &'a ComBase,
    raw: *mut c_void,
}

impl<'a> HString<'a> {
    fn new(api: &'a ComBase, s: &str) -> Result<Self, String> {
        let utf16: Vec<u16> = s.encode_utf16().collect();
        let mut raw: *mut c_void = null_mut();
        // SAFETY: UTF-16 슬라이스와 길이를 넘겨 새 HSTRING을 만든다.
        let hr = unsafe { (api.create_string)(utf16.as_ptr(), utf16.len() as u32, &mut raw) };
        if hr.is_ok() {
            Ok(Self { api, raw })
        } else {
            Err(format!("WindowsCreateString 실패: {:#010x}", hr.0 as u32))
        }
    }

    fn from_raw(api: &'a ComBase, raw: *mut c_void) -> Self {
        Self { api, raw }
    }

    fn to_rust_string(&self) -> Option<String> {
        if self.raw.is_null() {
            return None;
        }
        let mut len: u32 = 0;
        // SAFETY: 유효한 HSTRING 핸들에서 읽기 전용 버퍼 포인터와 길이를 읽는다.
        let ptr = unsafe { (self.api.raw_buffer)(self.raw, &mut len) };
        if ptr.is_null() {
            return None;
        }
        // SAFETY: `WindowsGetStringRawBuffer`가 돌려준 버퍼는 `len` u16 단위 동안 유효하다.
        let slice = unsafe { std::slice::from_raw_parts(ptr, len as usize) };
        Some(String::from_utf16_lossy(slice))
    }
}

impl Drop for HString<'_> {
    fn drop(&mut self) {
        if !self.raw.is_null() {
            // SAFETY: 소유한 HSTRING을 해제한다.
            unsafe {
                let _ = (self.api.delete_string)(self.raw);
            }
        }
    }
}

impl ComBase {
    fn load() -> Result<Self, String> {
        let module = LoadedModule::load("combase.dll").ok_or_else(|| "combase.dll을 로드하지 못했어요".to_string())?;
        macro_rules! sym {
            ($name:literal, $ty:ty) => {{
                let p = module.proc($name).ok_or_else(|| format!("combase 심볼 누락"))?;
                // SAFETY: `combase.dll` WinRT 공용 C ABI 함수 시그니처와 일치한다.
                unsafe { std::mem::transmute::<unsafe extern "system" fn() -> isize, $ty>(p) }
            }};
        }
        Ok(Self {
            ro_init: sym!(b"RoInitialize\0", RoInitializeFn),
            ro_uninit: sym!(b"RoUninitialize\0", RoUninitializeFn),
            ro_factory: sym!(b"RoGetActivationFactory\0", RoGetActivationFactoryFn),
            create_string: sym!(b"WindowsCreateString\0", WindowsCreateStringFn),
            delete_string: sym!(b"WindowsDeleteString\0", WindowsDeleteStringFn),
            raw_buffer: sym!(b"WindowsGetStringRawBuffer\0", WindowsGetStringRawBufferFn),
            _module: module,
        })
    }

    fn init_thread(&self) -> Result<RoGuard<'_>, String> {
        // SAFETY: 현재 스레드에서 WinRT 초기화를 시도한다. 이미 STA로 초기화된 스레드(`RPC_E_CHANGED_MODE`)는 그대로 쓴다.
        let hr = unsafe { (self.ro_init)(RO_INIT_MULTITHREADED) };
        match hr {
            S_OK | S_FALSE => Ok(RoGuard { api: self, should_uninit: true }),
            RPC_E_CHANGED_MODE => Ok(RoGuard { api: self, should_uninit: false }),
            other => Err(format!("RoInitialize 실패: {:#010x}", other as u32)),
        }
    }

    fn activation_factory(&self, class_name: &str, iid: &GUID) -> Result<ComPtr, String> {
        let h = HString::new(self, class_name)?;
        let mut out: *mut c_void = null_mut();
        // SAFETY: 유효한 클래스 이름 HSTRING과 인터페이스 IID로 WinRT 팩토리를 요청한다.
        let hr = unsafe { (self.ro_factory)(h.raw, iid, &mut out) };
        if hr.is_ok() {
            ComPtr::from_raw(out).ok_or_else(|| format!("{class_name} 팩토리가 비어 있어요"))
        } else {
            Err(format!("RoGetActivationFactory({class_name}) 실패: {:#010x}", hr.0 as u32))
        }
    }
}

fn wait_async(op: &ComPtr) -> Result<(), String> {
    let info = op.query(&IID_IASYNC_INFO).map_err(|hr| format!("IAsyncInfo 질의 실패: {:#010x}", hr.0 as u32))?;
    let start = Instant::now();
    loop {
        let mut status: i32 = ASYNC_STATUS_STARTED;
        // SAFETY: `info`는 `IAsyncInfo` 인터페이스 포인터다.
        let hr = unsafe { (info.vtbl::<IAsyncInfoVtbl>().status)(info.as_ptr(), &mut status) };
        if hr.is_err() {
            return Err(format!("IAsyncInfo::Status 실패: {:#010x}", hr.0 as u32));
        }
        match status {
            ASYNC_STATUS_STARTED => {
                if start.elapsed() >= WINRT_WAIT_TIMEOUT {
                    // SAFETY: 시간 초과 시 비동기 작업 취소를 요청한다.
                    unsafe {
                        let _ = (info.vtbl::<IAsyncInfoVtbl>().cancel)(info.as_ptr());
                    }
                    return Err("WinRT 비동기 호출 시간 초과".into());
                }
                std::thread::sleep(Duration::from_millis(2));
            }
            ASYNC_STATUS_COMPLETED => return Ok(()),
            ASYNC_STATUS_CANCELED => return Err("WinRT 비동기 호출이 취소됐어요".into()),
            _ => {
                let mut err_hr = HRESULT(0);
                // SAFETY: 오류 코드를 조회한다.
                unsafe {
                    let _ = (info.vtbl::<IAsyncInfoVtbl>().error_code)(info.as_ptr(), &mut err_hr);
                }
                return Err(format!("WinRT 비동기 호출 오류: {:#010x}", err_hr.0 as u32));
            }
        }
    }
}

struct WinRtPackageInfo {
    signature: PackageSignature,
    app_installer_uri: Option<String>,
}

fn query_winrt_package_info() -> WinRtPackageInfo {
    let mut out = WinRtPackageInfo {
        signature: PackageSignature::Unknown,
        app_installer_uri: None,
    };
    let Ok(com) = ComBase::load() else {
        return out;
    };
    let Ok(_guard) = com.init_thread() else {
        return out;
    };
    let Ok(statics) = com.activation_factory("Windows.ApplicationModel.Package", &IID_IPACKAGE_STATICS) else {
        return out;
    };
    let mut pkg_raw: *mut c_void = null_mut();
    // SAFETY: `statics`는 `IPackageStatics` 포인터다.
    let hr = unsafe { (statics.vtbl::<IPackageStaticsVtbl>().current)(statics.as_ptr(), &mut pkg_raw) };
    let Some(pkg) = hr.is_ok().then(|| ComPtr::from_raw(pkg_raw)).flatten() else {
        return out;
    };

    if let Ok(pkg4) = pkg.query(&IID_IPACKAGE4) {
        let mut kind: i32 = -1;
        // SAFETY: `pkg4`는 `IPackage4` 포인터다.
        if unsafe { (pkg4.vtbl::<IPackage4Vtbl>().signature_kind)(pkg4.as_ptr(), &mut kind) }.is_ok() {
            out.signature = PackageSignature::from_winrt(kind);
        }
    }

    if let Ok(pkg6) = pkg.query(&IID_IPACKAGE6) {
        let mut info_raw: *mut c_void = null_mut();
        // SAFETY: `pkg6`는 `IPackage6` 포인터다. AppInstaller가 없으면 `info_raw`는 null이다.
        let hr = unsafe { (pkg6.vtbl::<IPackage6Vtbl>().get_app_installer_info)(pkg6.as_ptr(), &mut info_raw) };
        if hr.is_ok() {
            if let Some(info) = ComPtr::from_raw(info_raw) {
                let mut uri_raw: *mut c_void = null_mut();
                // SAFETY: `info`는 `IAppInstallerInfo` 포인터다.
                let hr = unsafe { (info.vtbl::<IAppInstallerInfoVtbl>().uri)(info.as_ptr(), &mut uri_raw) };
                if hr.is_ok() {
                    if let Some(uri_obj) = ComPtr::from_raw(uri_raw) {
                        let mut hraw: *mut c_void = null_mut();
                        // SAFETY: `uri_obj`는 `IUriRuntimeClass` 포인터다.
                        if unsafe { (uri_obj.vtbl::<IUriRuntimeClassVtbl>().absolute_uri)(uri_obj.as_ptr(), &mut hraw) }.is_ok() {
                            let hstr = HString::from_raw(&com, hraw);
                            out.app_installer_uri = hstr.to_rust_string();
                        }
                    }
                }
            }
        }
    }
    out
}

// ───────────────────────── StartupTask API (`Windows.ApplicationModel.StartupTask`) ─────────────────────────

fn get_startup_task(com: &ComBase, task_id: &str) -> Result<ComPtr, String> {
    let statics = com.activation_factory("Windows.ApplicationModel.StartupTask", &IID_ISTARTUP_TASK_STATICS)?;
    let id = HString::new(com, task_id)?;
    let mut op_raw: *mut c_void = null_mut();
    // SAFETY: `statics`는 `IStartupTaskStatics` 포인터이며 `GetAsync`는 슬롯 7이다.
    let hr = unsafe { (statics.vtbl::<IStartupTaskStaticsVtbl>().get_async)(statics.as_ptr(), id.raw, &mut op_raw) };
    if hr.is_err() {
        return Err(format!("StartupTask::GetAsync 실패: {:#010x}", hr.0 as u32));
    }
    let op = ComPtr::from_raw(op_raw).ok_or_else(|| "StartupTask::GetAsync 작업이 비어 있어요".to_string())?;
    wait_async(&op)?;

    let mut task_raw: *mut c_void = null_mut();
    // SAFETY: 완료된 `IAsyncOperation<StartupTask>`에서 결과를 꺼낸다.
    let hr = unsafe { (op.vtbl::<IAsyncOperationPtrVtbl>().get_results)(op.as_ptr(), &mut task_raw) };
    if hr.is_err() {
        return Err(format!("StartupTask::GetAsync 결과 오류: {:#010x}", hr.0 as u32));
    }
    ComPtr::from_raw(task_raw).ok_or_else(|| "StartupTask 객체가 비어 있어요".to_string())
}

fn read_task_state(task: &ComPtr) -> Result<StartupTaskState, String> {
    let mut raw: i32 = -1;
    // SAFETY: `task`는 `IStartupTask` 포인터다.
    let hr = unsafe { (task.vtbl::<IStartupTaskVtbl>().state)(task.as_ptr(), &mut raw) };
    if hr.is_err() {
        return Err(format!("StartupTask::State 실패: {:#010x}", hr.0 as u32));
    }
    StartupTaskState::from_winrt(raw).ok_or_else(|| format!("알 수 없는 StartupTaskState: {raw}"))
}

/// 패키지 모드에서 `StartupTask` 현재 상태를 조회한다. 비패키지에서는 즉시 오류를 돌려준다.
pub fn startup_task_state(task_id: &str) -> Result<StartupTaskState, String> {
    if !is_packaged() {
        return Err("패키지 모드에서만 StartupTask를 쓸 수 있어요".into());
    }
    let com = ComBase::load()?;
    let _guard = com.init_thread()?;
    let task = get_startup_task(&com, task_id)?;
    read_task_state(&task)
}

/// 패키지 모드에서 `StartupTask`를 켜거나 끈 뒤 결과 상태를 돌려준다.
pub fn set_startup_task_enabled(task_id: &str, enabled: bool) -> Result<StartupTaskState, String> {
    if !is_packaged() {
        return Err("패키지 모드에서만 StartupTask를 쓸 수 있어요".into());
    }
    let com = ComBase::load()?;
    let _guard = com.init_thread()?;
    let task = get_startup_task(&com, task_id)?;
    if enabled {
        let mut op_raw: *mut c_void = null_mut();
        // SAFETY: `task`는 `IStartupTask` 포인터다.
        let hr = unsafe { (task.vtbl::<IStartupTaskVtbl>().request_enable_async)(task.as_ptr(), &mut op_raw) };
        if hr.is_err() {
            return Err(format!("StartupTask::RequestEnableAsync 실패: {:#010x}", hr.0 as u32));
        }
        let op = ComPtr::from_raw(op_raw).ok_or_else(|| "RequestEnableAsync 작업이 비어 있어요".to_string())?;
        wait_async(&op)?;
        let mut raw_state: i32 = -1;
        // SAFETY: 완료된 `IAsyncOperation<StartupTaskState>`에서 정수 상태를 꺼낸다.
        let hr = unsafe { (op.vtbl::<IAsyncOperationI32Vtbl>().get_results)(op.as_ptr(), &mut raw_state) };
        if hr.is_err() {
            return Err(format!("RequestEnableAsync 결과 오류: {:#010x}", hr.0 as u32));
        }
        StartupTaskState::from_winrt(raw_state).ok_or_else(|| format!("알 수 없는 StartupTaskState: {raw_state}"))
    } else {
        // SAFETY: `task`는 `IStartupTask` 포인터다.
        let hr = unsafe { (task.vtbl::<IStartupTaskVtbl>().disable)(task.as_ptr()) };
        if hr.is_err() {
            return Err(format!("StartupTask::Disable 실패: {:#010x}", hr.0 as u32));
        }
        read_task_state(&task)
    }
}

// ───────────────────────── 포트 구현 (`ink-app::ports`) ─────────────────────────

/// Windows `PackageRuntime` 어댑터.
#[derive(Clone, Copy, Debug, Default)]
pub struct WindowsPackageRuntime;

/// Windows 발표·전체 화면 상태 탐지기(`PopupGate` G2).
#[derive(Clone, Copy, Debug, Default)]
pub struct WindowsPresentationProbe;

impl PresentationProbe for WindowsPresentationProbe {
    fn probe(&self) -> PresentationState {
        presentation_state()
    }
}

impl PackageRuntime for WindowsPackageRuntime {
    fn channel(&self) -> InstallChannel {
        detect_channel()
    }

    fn package_full_name(&self) -> Option<String> {
        current_package_full_name()
    }

    fn app_installer_uri(&self) -> Option<String> {
        app_installer_uri()
    }

    fn fullscreen_app_active(&self) -> bool {
        fullscreen_app_active()
    }

    fn register_restart(&self, args: &str) -> Result<(), String> {
        register_application_restart(args)
    }
}

/// MSIX 패키지 모드용 `AutostartControl` 어댑터(`Windows.ApplicationModel.StartupTask`).
#[derive(Clone, Copy, Debug)]
pub struct WindowsStartupTaskAutostart {
    task_id: &'static str,
}

impl Default for WindowsStartupTaskAutostart {
    fn default() -> Self {
        Self::new(STARTUP_TASK_ID)
    }
}

impl WindowsStartupTaskAutostart {
    pub const fn new(task_id: &'static str) -> Self {
        Self { task_id }
    }
}

impl AutostartControl for WindowsStartupTaskAutostart {
    fn backend(&self) -> AutostartBackend {
        autostart_backend(detect_channel())
    }

    fn is_enabled(&self) -> Result<bool, String> {
        Ok(startup_task_state(self.task_id)?.is_enabled())
    }

    fn set_enabled(&mut self, enabled: bool) -> Result<AutostartNotice, String> {
        let state = set_startup_task_enabled(self.task_id, enabled)?;
        Ok(evaluate_startup_task(enabled, state))
    }
}

fn resolve_cached_bool(
    cache: &std::sync::atomic::AtomicU8,
    probe: impl FnOnce() -> Result<bool, ()>,
) -> bool {
    use std::sync::atomic::Ordering;
    match cache.load(Ordering::Acquire) {
        1 => return false,
        2 => return true,
        _ => {}
    }
    match probe() {
        Ok(value) => {
            cache.store(if value { 2 } else { 1 }, Ordering::Release);
            value
        }
        Err(()) => false,
    }
}

/// MSIX 패키지 실행에서 Windows `StartupTask`(`ActivationKind::StartupTask = 1020`)로 기동됐는지 판별한다.
pub fn is_startup_task_activation() -> bool {
    static CACHED: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);
    resolve_cached_bool(&CACHED, || {
        if !is_packaged() {
            return Ok(false);
        }
        let com = ComBase::load().map_err(|_| ())?;
        let _guard = com.init_thread().map_err(|_| ())?;
        let statics = com
            .activation_factory("Windows.ApplicationModel.AppInstance", &IID_IAPP_INSTANCE_STATICS)
            .map_err(|_| ())?;
        let mut args_raw: *mut c_void = null_mut();
        // SAFETY: `statics`는 `IAppInstanceStatics` 포인터다.
        let hr = unsafe { (statics.vtbl::<IAppInstanceStaticsVtbl>().get_activated_event_args)(statics.as_ptr(), &mut args_raw) };
        if !hr.is_ok() {
            return Err(());
        }
        let Some(args) = ComPtr::from_raw(args_raw) else {
            return Ok(false);
        };
        let ev = args.query(&IID_IACTIVATED_EVENT_ARGS).map_err(|_| ())?;
        let mut kind: i32 = -1;
        // SAFETY: `ev`는 `IActivatedEventArgs` 포인터다.
        let hr = unsafe { (ev.vtbl::<IActivatedEventArgsVtbl>().kind)(ev.as_ptr(), &mut kind) };
        if !hr.is_ok() {
            return Err(());
        }
        Ok(kind == ACTIVATION_KIND_STARTUP_TASK)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const MONITOR: ScreenRect = ScreenRect {
        left: 0,
        top: 0,
        right: 1920,
        bottom: 1080,
    };
    /// 작업 표시줄이 아래에 보이는 작업 영역
    const WORK_WITH_TASKBAR: ScreenRect = ScreenRect {
        left: 0,
        top: 0,
        right: 1920,
        bottom: 1040,
    };

    #[test]
    fn 제목_표시줄이_있는_최대화_창은_전체_화면이_아니다() {
        // 자동 숨김이라 작업 영역이 모니터와 같아도 제목 표시줄이 있으면 평범한 최대화 창이다.
        assert_eq!(classify_foreground_cover(true, true, MONITOR, MONITOR, MONITOR), ForegroundCover::None);
        assert_eq!(classify_foreground_cover(true, true, WORK_WITH_TASKBAR, MONITOR, WORK_WITH_TASKBAR), ForegroundCover::None);
    }

    #[test]
    fn 자동_숨김_작업_표시줄_위의_제목_없는_최대화_창은_따로_구분하고_셸이_전체_화면이라_할_때만_보류한다() {
        let cover = classify_foreground_cover(true, false, MONITOR, MONITOR, MONITOR);
        assert_eq!(cover, ForegroundCover::ZoomedBorderless);
        // 셸이 알림을 받는 상태(5)면 평범한 최대화 앱으로 본다.
        assert_eq!(presentation_from(5, Some(cover)), PresentationState::Clear);
        // 셸도 전체 화면 앱 실행 중(QUNS_BUSY)이라고 하면 보류한다.
        assert_eq!(presentation_from(QUNS_BUSY, Some(cover)), PresentationState::Blocked);
    }

    #[test]
    fn 작업_표시줄이_보일_때_작업_영역만_채운_제목_없는_최대화_창은_전체_화면이_아니다() {
        assert_eq!(classify_foreground_cover(true, false, WORK_WITH_TASKBAR, MONITOR, WORK_WITH_TASKBAR), ForegroundCover::None);
    }

    #[test]
    fn 작업_표시줄이_보이는데도_모니터를_덮게_늘린_최대화_창은_전체_화면이다() {
        assert_eq!(classify_foreground_cover(true, false, MONITOR, MONITOR, WORK_WITH_TASKBAR), ForegroundCover::Fullscreen);
    }

    #[test]
    fn 모니터를_덮는_비최대화_창은_셸_상태와_무관하게_전체_화면으로_보류한다() {
        let cover = classify_foreground_cover(false, false, MONITOR, MONITOR, WORK_WITH_TASKBAR);
        assert_eq!(cover, ForegroundCover::Fullscreen);
        assert_eq!(presentation_from(5, Some(cover)), PresentationState::Blocked);
        assert_eq!(presentation_from(QUNS_BUSY, Some(cover)), PresentationState::Blocked);
        // 자동 숨김이어도 최대화가 아니면 그대로 전체 화면이다.
        assert_eq!(classify_foreground_cover(false, false, MONITOR, MONITOR, MONITOR), ForegroundCover::Fullscreen);
    }

    #[test]
    fn 셸의_발표_상태는_전경_창과_무관하게_보류하고_덮지_않으면_통과한다() {
        for shell in [1, 3, 4] {
            assert_eq!(presentation_from(shell, Some(ForegroundCover::None)), PresentationState::Blocked);
        }
        assert_eq!(presentation_from(QUNS_BUSY, Some(ForegroundCover::None)), PresentationState::Clear);
        assert_eq!(presentation_from(QUNS_BUSY, None), PresentationState::Clear);
        let partial = ScreenRect {
            left: 100,
            top: 100,
            right: 900,
            bottom: 700,
        };
        assert_eq!(classify_foreground_cover(false, false, partial, MONITOR, MONITOR), ForegroundCover::None);
    }

    #[test]
    fn 비패키지_환경에서_패키지_아님으로_판정한다() {
        assert!(!is_packaged());
        assert_eq!(current_package_full_name(), None);
        assert_eq!(current_package_family_name(), None);
        assert_eq!(app_installer_uri(), None);
        assert_eq!(detect_channel(), InstallChannel::Unpackaged);

        let rt = WindowsPackageRuntime;
        assert_eq!(rt.channel(), InstallChannel::Unpackaged);
        assert_eq!(rt.package_full_name(), None);
        assert_eq!(rt.app_installer_uri(), None);
    }

    #[test]
    fn 비패키지_환경에서_startup_task는_오류를_돌려준다() {
        assert!(startup_task_state(STARTUP_TASK_ID).is_err());
        let mut ctrl = WindowsStartupTaskAutostart::default();
        assert_eq!(ctrl.backend(), AutostartBackend::RegistryRun);
        assert!(ctrl.is_enabled().is_err());
        assert!(ctrl.set_enabled(true).is_err());
    }

    #[test]
    fn 재시작_등록과_해제가_동작한다() {
        register_application_restart("--restarted-after-update").expect("RegisterApplicationRestart");
        unregister_application_restart().expect("UnregisterApplicationRestart");
    }

    #[test]
    fn 전체화면_알림_상태_조회가_정상_반환한다() {
        // 읽기 전용 OS 질의가 예외 없이 bool을 돌려준다.
        let _active = fullscreen_app_active();
    }

    #[test]
    fn 스토어_패키지_이름_c9149c5d의_설정을_찾는다() {
        let root = std::env::temp_dir().join(format!("shookshok-store-family-{}", std::process::id()));
        let packages = root.join("Packages");
        let legacy_settings = std::path::Path::new("LocalCache").join("Roaming").join("screen-ink");
        for (family, expected) in [("C9149C5D.ShookShokOther_abc", false), ("c9149c5d.SHOOKSHOK_abc", true)] {
            let roaming = packages.join(family).join(&legacy_settings);
            std::fs::create_dir_all(&roaming).unwrap();
            std::fs::write(roaming.join("settings.json.bak"), b"{}").unwrap();
            assert_eq!(store_package_dir_exists(&root), expected);
            assert_eq!(store_vfs_settings_exist_in(&root), expected);
            std::fs::remove_dir_all(packages.join(family)).unwrap();
        }
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn nsis_설치_여부와_상대_채널_폴더_감지가_정확하다() {
        let root = std::env::temp_dir().join(format!("shookshok-pkg-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let install_dir = root.join("Shookshok");
        std::fs::create_dir_all(&install_dir).unwrap();
        assert!(!is_nsis_install_with(&install_dir, Some(&install_dir)));
        std::fs::write(install_dir.join("uninstall.exe"), b"stub").unwrap();
        assert!(is_nsis_install_with(&install_dir, Some(&install_dir)));
        let quoted = format!("\"{}\"", install_dir.display());
        assert!(is_nsis_install_with(&install_dir, Some(nsis_location_path(&quoted))));
        assert!(!is_nsis_install_with(&install_dir, Some(&root.join("Other"))));
        assert!(!is_nsis_install_with(&install_dir, None));

        let local_app = root.join("LocalAppData");
        std::fs::create_dir_all(local_app.join("Packages")).unwrap();
        assert!(!store_package_dir_exists(&local_app));
        assert!(!store_vfs_settings_exist_in(&local_app));
        let pkg_dir = local_app.join("Packages\\com.ssamuniverse.shookshok_abc123");
        std::fs::create_dir_all(&pkg_dir).unwrap();
        assert!(store_package_dir_exists(&local_app));
        assert!(!store_vfs_settings_exist_in(&local_app));
        let vfs_dir = pkg_dir.join("LocalCache\\Roaming\\Shookshok");
        std::fs::create_dir_all(&vfs_dir).unwrap();
        std::fs::write(vfs_dir.join("settings.json"), b"{}").unwrap();
        assert!(store_vfs_settings_exist_in(&local_app));

        let cfg = root.join("Cfg");
        std::fs::create_dir_all(&cfg).unwrap();
        assert!(!is_onboarding_disabled_by_marker(&cfg));
        std::fs::write(cfg.join(".disable-onboarding"), b"").unwrap();
        assert!(is_onboarding_disabled_by_marker(&cfg));
        assert!(!is_startup_task_activation());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn 일시_활성화_조회_실패는_캐시하지_않고_다음_시도에서_성공을_고정한다() {
        let cache = std::sync::atomic::AtomicU8::new(0);
        let mut calls = 0usize;
        assert!(!resolve_cached_bool(&cache, || {
            calls += 1;
            Err(())
        }));
        assert_eq!(calls, 1);
        assert!(resolve_cached_bool(&cache, || {
            calls += 1;
            Ok(true)
        }));
        assert_eq!(calls, 2);
        assert!(resolve_cached_bool(&cache, || {
            calls += 1;
            Ok(false)
        }));
        assert_eq!(calls, 2);
    }
}
