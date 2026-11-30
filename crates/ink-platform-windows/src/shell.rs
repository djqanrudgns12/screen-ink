//! Windows 탐색기 파일 선택(`SHOpenFolderAndSelectItems`) 및 경로 정규화 어댑터.
//! `explorer.exe /select,` 단독 실행은 Windows 11 24H2에서 콜드 오픈·신규 파일에 간헐 누락이 있어
//! 셸 캐시 통지(`SHChangeNotify`), PIDL 기반 선택, `IShellWindows` 검증·보완을 조합한다.

use std::path::Path;

fn collapse_backslashes(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut prev_sep = false;
    for ch in s.chars() {
        if ch == '\\' {
            if !prev_sep {
                out.push('\\');
            }
            prev_sep = true;
        } else {
            prev_sep = false;
            out.push(ch);
        }
    }
    out
}

pub fn normalize_explorer_str(raw: &str) -> String {
    let replaced = raw.replace('/', "\\");
    if let Some(rest) = replaced.strip_prefix(r"\\?\UNC\") {
        let body = rest.trim_start_matches('\\');
        return format!(r"\\{}", collapse_backslashes(body));
    }
    if let Some(rest) = replaced.strip_prefix(r"\\?\") {
        return collapse_backslashes(rest);
    }
    let trimmed = replaced.trim_start_matches('\\');
    if replaced.len() - trimmed.len() >= 2 {
        format!(r"\\{}", collapse_backslashes(trimmed))
    } else {
        collapse_backslashes(&replaced)
    }
}

pub fn normalize_explorer_path(path: &Path) -> String {
    normalize_explorer_str(&path.to_string_lossy())
}

fn trim_non_root_trailing_sep(s: &str) -> &str {
    let bytes = s.as_bytes();
    if bytes.len() == 3 && bytes[1] == b':' && bytes[2] == b'\\' {
        return s;
    }
    let trimmed = s.trim_end_matches('\\');
    if trimmed.is_empty() && s.starts_with(r"\\") {
        r"\\"
    } else {
        trimmed
    }
}

pub fn paths_equal_ci(a: &str, b: &str) -> bool {
    let na = normalize_explorer_str(a);
    let nb = normalize_explorer_str(b);
    trim_non_root_trailing_sep(&na).to_lowercase() == trim_non_root_trailing_sep(&nb).to_lowercase()
}

#[cfg(windows)]
mod win {
    use super::{normalize_explorer_path, paths_equal_ci};
    use std::path::Path;
    use std::time::{Duration, Instant};
    use windows::core::{Interface, BSTR, PCWSTR};
    use windows::Win32::System::Com::{
        CoCreateInstance, CoInitializeEx, CoUninitialize, IDispatch, CLSCTX_ALL, COINIT_APARTMENTTHREADED,
    };
    use windows::Win32::System::Variant::VARIANT;
    use windows::Win32::UI::Shell::Common::ITEMIDLIST;
    use windows::Win32::UI::Shell::{
        Folder2, ILClone, ILCreateFromPathW, ILFindLastID, ILFree, ILRemoveLastID, IShellFolderViewDual,
        IShellWindows, IWebBrowserApp, SHChangeNotify, SHOpenFolderAndSelectItems, ShellWindows,
        SHCNE_CREATE, SHCNF_FLUSH, SHCNF_PATHW,
    };

    const SVSI_SELECT: i32 = 1;
    const SVSI_DESELECTOTHERS: i32 = 4;
    const SVSI_ENSUREVISIBLE: i32 = 8;
    const SVSI_FOCUSED: i32 = 16;

    struct ComGuard;

    impl Drop for ComGuard {
        fn drop(&mut self) {
            // SAFETY: 같은 스레드에서 `CoInitializeEx` 성공 시에만 생성된다.
            unsafe { CoUninitialize() };
        }
    }

    struct PidlGuard(*mut ITEMIDLIST);

    impl Drop for PidlGuard {
        fn drop(&mut self) {
            if !self.0.is_null() {
                // SAFETY: Shell 할당자가 반환한 PIDL 해제.
                unsafe { ILFree(Some(self.0.cast_const())) };
            }
        }
    }

    fn fallback_explorer_select(norm: &str) {
        if let Err(e) = std::process::Command::new("explorer").arg(format!("/select,{norm}")).spawn() {
            log::warn!("explorer /select fallback failed: {e}");
        }
    }

    fn find_matching_view(shell_windows: &IShellWindows, parent: &str) -> Option<IShellFolderViewDual> {
        // SAFETY: STA COM 스레드에서 IShellWindows 열거 및 문서 인터페이스 조회만 수행한다.
        unsafe {
            let count = shell_windows.Count().ok()?;
            for idx in 0..count {
                let Ok(disp) = shell_windows.Item(&VARIANT::from(idx)) else { continue };
                let Ok(browser) = disp.cast::<IWebBrowserApp>() else { continue };
                let Ok(doc) = browser.Document() else { continue };
                let Ok(view) = doc.cast::<IShellFolderViewDual>() else { continue };
                let Ok(folder) = view.Folder() else { continue };
                let Ok(folder2) = folder.cast::<Folder2>() else { continue };
                let Ok(self_item) = folder2.Self_() else { continue };
                let Ok(folder_path) = self_item.Path() else { continue };
                if paths_equal_ci(&folder_path.to_string(), parent) {
                    return Some(view);
                }
            }
        }
        None
    }

    fn view_has_selected(view: &IShellFolderViewDual, target_norm: &str) -> bool {
        // SAFETY: 열려 있는 셸 뷰의 현재 선택 목록을 읽기만 한다.
        unsafe {
            let Ok(items) = view.SelectedItems() else { return false };
            let Ok(count) = items.Count() else { return false };
            for idx in 0..count {
                let Ok(item) = items.Item(&VARIANT::from(idx)) else { continue };
                let Ok(item_path) = item.Path() else { continue };
                if paths_equal_ci(&item_path.to_string(), target_norm) {
                    return true;
                }
            }
        }
        false
    }

    fn select_in_view(view: &IShellFolderViewDual, file_name: &str) {
        // SAFETY: STA COM 스레드에서 대상 폴더 내 항목을 찾아 선택 플래그를 적용한다.
        unsafe {
            let Ok(folder) = view.Folder() else { return };
            let Ok(item) = folder.ParseName(&BSTR::from(file_name)) else { return };
            let Ok(disp) = item.cast::<IDispatch>() else { return };
            let var = VARIANT::from(disp);
            let _ = view.SelectItem(&var, SVSI_SELECT | SVSI_DESELECTOTHERS | SVSI_ENSUREVISIBLE | SVSI_FOCUSED);
        }
    }

    pub fn reveal_file(path: &Path) {
        let norm = normalize_explorer_path(path);
        let parent_norm = path.parent().map(normalize_explorer_path);
        let file_name = path.file_name().and_then(|n| n.to_str()).map(str::to_string);

        std::thread::spawn(move || {
            // SAFETY: 전용 워커 스레드에서 STA COM을 초기화하고 `CoUninitialize`로 짝을 맞춘다.
            let _com = unsafe {
                if CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_err() {
                    fallback_explorer_select(&norm);
                    return;
                }
                ComGuard
            };

            let wide: Vec<u16> = norm.encode_utf16().chain(std::iter::once(0)).collect();
            // SAFETY: null 종료 UTF-16 경로로 셸 디렉터리 캐시에 새 파일 생성을 알린다.
            unsafe {
                SHChangeNotify(SHCNE_CREATE, SHCNF_PATHW | SHCNF_FLUSH, Some(wide.as_ptr().cast()), None);
            }

            // SAFETY: `wide`는 null 종료되어 있고, 반환된 PIDL은 `PidlGuard`가 해제한다.
            let full_pidl = unsafe { ILCreateFromPathW(PCWSTR(wide.as_ptr())) };
            if full_pidl.is_null() {
                fallback_explorer_select(&norm);
                return;
            }
            let full_guard = PidlGuard(full_pidl);

            // SAFETY: `full_guard.0`은 유효한 PIDL이며, `folder_guard`가 복제본을 해제한다.
            let open_res = unsafe {
                let folder_pidl = ILClone(full_guard.0.cast_const());
                let _folder_guard = PidlGuard(folder_pidl);
                if !folder_pidl.is_null() && ILRemoveLastID(Some(folder_pidl)).as_bool() {
                    let child: *const ITEMIDLIST = ILFindLastID(full_guard.0.cast_const()).cast_const();
                    let items = [child];
                    SHOpenFolderAndSelectItems(folder_pidl.cast_const(), Some(&items), 0)
                } else {
                    SHOpenFolderAndSelectItems(full_guard.0.cast_const(), None, 0)
                }
            };

            if let Err(e) = open_res {
                log::warn!("SHOpenFolderAndSelectItems failed: {e}");
                fallback_explorer_select(&norm);
                return;
            }

            let (Some(parent), Some(fname)) = (parent_norm.as_deref(), file_name.as_deref()) else {
                return;
            };

            let mut select_attempts = 0usize;
            let mut last_select_at: Option<Instant> = None;
            for _ in 0..15 {
                std::thread::sleep(Duration::from_millis(100));
                // SAFETY: STA 스레드에서 `ShellWindows` COM 객체 생성·조회만 수행한다.
                let Ok(shell_windows) = (unsafe { CoCreateInstance::<_, IShellWindows>(&ShellWindows, None, CLSCTX_ALL) }) else {
                    continue;
                };
                let Some(view) = find_matching_view(&shell_windows, parent) else {
                    continue;
                };
                if view_has_selected(&view, &norm) {
                    return;
                }
                let can_retry = last_select_at.map_or(true, |t| t.elapsed() >= Duration::from_millis(150));
                if select_attempts < 2 && can_retry {
                    select_in_view(&view, fname);
                    select_attempts += 1;
                    last_select_at = Some(Instant::now());
                }
            }
        });
    }
}

#[cfg(windows)]
pub use win::reveal_file;

#[cfg(test)]
mod tests {
    use super::{normalize_explorer_path, normalize_explorer_str, paths_equal_ci};
    use std::path::Path;

    #[test]
    fn 탐색기_경로_정규화는_구분자_verbatim_unc를_올바로_정리한다() {
        assert_eq!(normalize_explorer_path(Path::new("C:/a/b.png")), r"C:\a\b.png");
        assert_eq!(normalize_explorer_path(Path::new("C:/a//b.png")), r"C:\a\b.png");
        assert_eq!(normalize_explorer_str(r"\\?\C:\a\b.png"), r"C:\a\b.png");
        assert_eq!(normalize_explorer_str(r"\\?\UNC\srv\sh\a.png"), r"\\srv\sh\a.png");
        assert_eq!(normalize_explorer_path(Path::new("//srv/sh/a.png")), r"\\srv\sh\a.png");
    }

    #[test]
    fn 대소문자와_끝_구분자를_무시하고_경로를_비교한다() {
        assert!(paths_equal_ci("C:/Users/BodyKing/Exports/", r"c:\users\bodyking\exports"));
        assert!(paths_equal_ci(r"\\?\C:\Exports\Shot.PNG", "c:/exports/shot.png"));
        assert!(paths_equal_ci(r"C:\", "C:/"));
        assert!(!paths_equal_ci(r"C:\Exports\a.png", r"C:\Exports\b.png"));
    }
}
