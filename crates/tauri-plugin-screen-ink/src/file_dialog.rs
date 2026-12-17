//! 파일 저장·고르기 대화상자를 한곳에서 연다.
//!
//! 맥: 부모 창 없이 `runModal`(rfd 동기 대화상자 — 작업 스레드에서 메인 스레드로 넘겨 끝날 때까지 기다린다).
//! 대화상자 플러그인의 비동기 경로는 부모가 없으면 앱의 첫 창에 시트로 붙이는데, 그 창은 숨은 패널(오버레이·확대)일 수 있다.
//! 시트가 그 패널을 화면에 올리고 패널은 클릭을 받지 않아, 저장한 뒤에도 앱이 먹통처럼 보이거나 지난 확대 그림이 모니터를
//! 덮은 채 남았다. 닫을 때는 rfd가 열기 전의 키 창을 다시 앞으로 올리므로, 우리가 내린 덮개가 떠 있으면 내린다(`cover::enforce`).
//!
//! Windows·그 밖: 대화상자 플러그인. 호출한 창이 보이면 그 창을 부모로 준다 — 항상 위에 있는 판서 오버레이(단축키 표)에서
//! 열어도 대화상자가 오버레이 뒤에 깔리지 않고 그 위에 모달로 뜬다. 숨은 창(닫은 트레이 팝오버)은 부모로 주지 않는다.
//! 부모를 따로 받지 않았으면 지금 포커스된 우리 창(설정 단추·저장 단축키를 누른 창)을 부모로 쓴다 — 부모가 없으면
//! 설정 창을 한 번 누르는 순간 파일 창이 설정 뒤로 숨어 찾기 어려웠다(실기, 가져오기·내보내기·폴더 고르기).

use std::path::PathBuf;
use tauri::{AppHandle, Runtime, WebviewWindow};

/// 무엇을 고르나.
pub(crate) enum Pick {
    /// 저장할 파일(기본 이름).
    Save(String),
    /// 열 파일 하나.
    File,
    /// 폴더 하나.
    Folder,
}

/// 대화상자 한 번의 요청.
pub(crate) struct Ask<'w, R: Runtime> {
    pub pick: Pick,
    /// 파일 종류 거르개(표시 이름, 확장자들). 앞의 것이 기본 선택.
    pub filters: Vec<(String, &'static [&'static str])>,
    /// 처음 보여 줄 폴더.
    pub dir: Option<PathBuf>,
    /// 대화상자를 연 창(Windows에서 보이면 부모로). 맥은 쓰지 않는다(위 설명).
    pub parent: Option<&'w WebviewWindow<R>>,
}

impl<'w, R: Runtime> Ask<'w, R> {
    pub(crate) fn new(pick: Pick) -> Self {
        Self { pick, filters: Vec::new(), dir: None, parent: None }
    }

    pub(crate) fn filter(mut self, label: impl Into<String>, exts: &'static [&'static str]) -> Self {
        self.filters.push((label.into(), exts));
        self
    }

    pub(crate) fn dir(mut self, dir: Option<PathBuf>) -> Self {
        self.dir = dir;
        self
    }

    pub(crate) fn parent(mut self, parent: &'w WebviewWindow<R>) -> Self {
        self.parent = Some(parent);
        self
    }
}

/// 대화상자를 열고 고른 경로를 돌려준다(취소 = `None`). 작업 스레드에서 막고 기다린다.
pub(crate) async fn ask<R: Runtime>(app: &AppHandle<R>, ask: Ask<'_, R>) -> Result<Option<PathBuf>, String> {
    let Ask { pick, filters, dir, parent } = ask;
    #[cfg(target_os = "macos")]
    {
        let _ = parent;
        // 전체 화면 오버레이를 닫은 직후에도 대화상자가 다른 앱 창 뒤에 깔리지 않고 키 입력을 받게 앱을 먼저 활성화한다.
        let (tx, rx) = tokio::sync::oneshot::channel();
        if app
            .run_on_main_thread(move || {
                ink_platform_macos::window::activate_app();
                let _ = tx.send(());
            })
            .is_ok()
        {
            let _ = rx.await;
        }
        let picked = tauri::async_runtime::spawn_blocking(move || {
            let mut d = rfd::FileDialog::new();
            for (label, exts) in &filters {
                d = d.add_filter(label.as_str(), exts);
            }
            if let Some(dir) = dir {
                d = d.set_directory(dir);
            }
            match pick {
                Pick::Save(name) => d.set_file_name(name).save_file(),
                Pick::File => d.pick_file(),
                Pick::Folder => d.pick_folder(),
            }
        })
        .await
        .map_err(|e| e.to_string());
        let _ = app.run_on_main_thread(|| {
            ink_platform_macos::cover::enforce("after file dialog");
        });
        picked
    }
    #[cfg(not(target_os = "macos"))]
    {
        use tauri_plugin_dialog::DialogExt;
        let mut d = app.dialog().file();
        for (label, exts) in filters {
            d = d.add_filter(label, exts);
        }
        if let Some(dir) = dir {
            d = d.set_directory(dir);
        }
        let focused;
        let parent = match parent {
            Some(w) => Some(w),
            None => {
                focused = focused_window(app);
                focused.as_ref()
            }
        };
        if let Some(w) = parent.filter(|w| w.is_visible().unwrap_or(false)) {
            d = d.set_parent(w);
        }
        let picked = tauri::async_runtime::spawn_blocking(move || match pick {
            Pick::Save(name) => d.set_file_name(name).blocking_save_file(),
            Pick::File => d.blocking_pick_file(),
            Pick::Folder => d.blocking_pick_folder(),
        })
        .await
        .map_err(|e| e.to_string())?;
        picked.map(|p| p.into_path().map_err(|e| e.to_string())).transpose()
    }
}

/// 지금 포커스된 우리 창(보이는 것만). 부모를 받지 않은 대화상자의 부모로 쓴다.
#[cfg(not(target_os = "macos"))]
fn focused_window<R: Runtime>(app: &AppHandle<R>) -> Option<WebviewWindow<R>> {
    use tauri::Manager;
    app.webview_windows()
        .into_values()
        .find(|w| w.is_visible().unwrap_or(false) && w.is_focused().unwrap_or(false))
}

#[cfg(test)]
mod tests {
    /// 맥에서 부모 없는 대화상자 플러그인 경로(`blocking_*`)는 숨은 패널에 시트로 붙는다 — 파일 대화상자는 이 모듈로만 연다.
    /// 맥 전용 분기(`#[cfg(target_os = "macos")]` 블록 안 rfd 직접 호출)와 이 모듈 밖에서 새로 생긴 호출을 잡는다.
    #[test]
    fn 파일_대화상자는_공용_모듈로만_연다() {
        let sources: &[(&str, &str)] = &[
            ("commands/draw.rs", include_str!("commands/draw.rs")),
            ("commands/settings.rs", include_str!("commands/settings.rs")),
            ("export.rs", include_str!("export.rs")),
            ("admin_stats.rs", include_str!("admin_stats.rs")),
            ("clipboard_vault.rs", include_str!("clipboard_vault.rs")),
        ];
        for (name, src) in sources {
            for needle in ["blocking_save_file", "blocking_pick_file", "blocking_pick_folder", "rfd::FileDialog"] {
                assert!(!src.contains(needle), "{name}: `{needle}` — 파일 대화상자는 file_dialog::ask로 연다");
            }
        }
    }
}
