//! 단독 앱 = 플러그인 조립. 같은 플러그인을 Tidy에도 붙인다(03 §6).

#[cfg(all(feature = "store-build", feature = "exe-updater"))]
compile_error!("store-build and exe-updater features cannot be enabled together");

use std::io::Write as _;
use std::path::{Path, PathBuf};
use tauri_plugin_log::{RotationStrategy, Target, TargetKind};

const APP_IDENTIFIER: &str = "com.ssamuniverse.shookshok";
const PANIC_LOG_FILE: &str = "panic.log";
const PANIC_LOG_MAX_BYTES: u64 = 1_048_576;

/// 문자열에서 사용자 홈 디렉터리 경로 변형들을 `~`로 치환해 개인정보 노출을 막는다.
pub(crate) fn redact_home_paths_with(input: &str, homes: &[&str]) -> String {
    let mut candidates: Vec<String> = Vec::new();
    for raw in homes {
        let trimmed = raw.trim().trim_end_matches(['/', '\\']);
        if trimmed.is_empty() || trimmed == "/" || trimmed == "\\" {
            continue;
        }
        // Windows 드라이브 루트("C:")만 있는 경우는 오치환을 막기 위해 제외한다.
        if trimmed.len() == 2 && trimmed.as_bytes()[1] == b':' {
            continue;
        }
        let mut variants = vec![trimmed.to_string()];
        if trimmed.contains('\\') {
            variants.push(trimmed.replace('\\', "/"));
            variants.push(format!(r"\\?\{trimmed}"));
        }
        if trimmed.len() >= 3
            && trimmed.as_bytes()[0].is_ascii_alphabetic()
            && trimmed.as_bytes()[1] == b':'
        {
            let rest = &trimmed[1..];
            let first = trimmed.as_bytes()[0] as char;
            let upper = format!("{}{}", first.to_ascii_uppercase(), rest);
            let lower = format!("{}{}", first.to_ascii_lowercase(), rest);
            for v in [upper, lower] {
                if v.contains('\\') {
                    variants.push(v.replace('\\', "/"));
                    variants.push(format!(r"\\?\{v}"));
                }
                variants.push(v);
            }
        }
        candidates.extend(variants);
    }
    candidates.sort_by(|a, b| b.len().cmp(&a.len()).then_with(|| a.cmp(b)));
    candidates.dedup();

    let mut out = input.to_string();
    for cand in candidates {
        if out.contains(&cand) {
            out = out.replace(&cand, "~");
        }
    }
    out
}

fn collect_home_dirs() -> Vec<String> {
    ["HOME", "USERPROFILE"]
        .into_iter()
        .filter_map(|k| std::env::var(k).ok())
        .filter(|v| !v.trim().is_empty())
        .collect()
}

pub(crate) fn redact_home_paths(input: &str) -> String {
    let owned = collect_home_dirs();
    let refs: Vec<&str> = owned.iter().map(String::as_str).collect();
    redact_home_paths_with(input, &refs)
}

fn panic_payload_message(payload: &(dyn std::any::Any + Send)) -> String {
    if let Some(s) = payload.downcast_ref::<&str>() {
        (*s).to_string()
    } else if let Some(s) = payload.downcast_ref::<String>() {
        s.clone()
    } else {
        "<non-string panic payload>".to_string()
    }
}

/// Tauri `app_log_dir`와 동일한 OS별 로그 디렉터리를 환경 변수만으로 계산한다.
fn panic_log_dir(identifier: &str) -> Option<PathBuf> {
    #[cfg(target_os = "macos")]
    {
        let home = std::env::var_os("HOME")?;
        if home.is_empty() {
            return None;
        }
        Some(PathBuf::from(home).join("Library/Logs").join(identifier))
    }
    #[cfg(target_os = "windows")]
    {
        if let Some(local) = std::env::var_os("LOCALAPPDATA").filter(|v| !v.is_empty()) {
            return Some(PathBuf::from(local).join(identifier).join("logs"));
        }
        let home = std::env::var_os("USERPROFILE").filter(|v| !v.is_empty())?;
        Some(PathBuf::from(home).join("AppData/Local").join(identifier).join("logs"))
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        if let Some(xdg) = std::env::var_os("XDG_DATA_HOME").filter(|v| !v.is_empty()) {
            return Some(PathBuf::from(xdg).join(identifier).join("logs"));
        }
        let home = std::env::var_os("HOME").filter(|v| !v.is_empty())?;
        Some(PathBuf::from(home).join(".local/share").join(identifier).join("logs"))
    }
}

/// 로거 초기화 전 패닉도 남기기 위해 로그 폴더의 `panic.log`에 실패를 무시하고 덧붙인다.
pub(crate) fn append_panic_log(dir: &Path, entry: &str) {
    if std::fs::create_dir_all(dir).is_err() {
        return;
    }
    let path = dir.join(PANIC_LOG_FILE);
    let oversized = std::fs::metadata(&path)
        .map(|m| m.len() > PANIC_LOG_MAX_BYTES)
        .unwrap_or(false);
    let mut opts = std::fs::OpenOptions::new();
    opts.create(true).write(true);
    if oversized {
        opts.truncate(true);
    } else {
        opts.append(true);
    }
    if let Ok(mut file) = opts.open(&path) {
        let _ = writeln!(file, "{entry}");
    }
}

/// 전역 패닉 훅을 설치한다(비식별 스레드·위치·메시지·백트레이스를 기록하고 기존 훅을 이어 부른다).
fn install_panic_hook() {
    let prev_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let thread_name = std::thread::current()
                .name()
                .unwrap_or("<unnamed>")
                .to_string();
            let location = info
                .location()
                .map(|l| format!("{}:{}:{}", l.file(), l.line(), l.column()))
                .unwrap_or_else(|| "<unknown>".to_string());
            let message = panic_payload_message(info.payload());
            let backtrace = std::backtrace::Backtrace::force_capture();
            let ts = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_secs())
                .unwrap_or(0);

            let raw = format!(
                "[panic ts={ts}] thread={thread_name} at={location} msg={message}\nbacktrace:\n{backtrace}"
            );
            let redacted = redact_home_paths(&raw);

            log::error!("{redacted}");
            eprintln!("{redacted}");
            if let Some(dir) = panic_log_dir(APP_IDENTIFIER) {
                append_panic_log(&dir, &redacted);
            }
        }));
        prev_hook(info);
    }));
}

pub fn run() {
    install_panic_hook();
    // 진단할 때만 SCREEN_INK_LOG=debug — 우리 크레이트만 자세히(강조 사슬·V 시간 등)
    let ours = if std::env::var("SCREEN_INK_LOG").as_deref() == Ok("debug") { log::LevelFilter::Debug } else { log::LevelFilter::Info };
    let builder = tauri::Builder::default()
        // 두 번째 실행은 새로 뜨지 않고 설정 창을 앞으로(05 §11-1). Store↔NSIS 혼재 시 1회 공존 안내 포함.
        .plugin(tauri_plugin_single_instance::init(|app, argv, _cwd| tauri_plugin_screen_ink::handle_second_instance(app, &argv)))
        // 로그: 사건마다 한 줄, 창 제목·파일 이름·사용자 이름은 쓰지 않는다(05 §9). 파일당 2MB.
        .plugin(
            tauri_plugin_log::Builder::new()
                .targets([Target::new(TargetKind::LogDir { file_name: Some("Shookshok".into()) }), Target::new(TargetKind::Stdout)])
                .level(log::LevelFilter::Info)
                .level_for("ink_app", ours)
                .level_for("tauri_plugin_screen_ink", ours)
                .level_for("ink_platform_windows", ours)
                .level_for("ink_platform_macos", ours)
                .max_file_size(2_000_000)
                .rotation_strategy(RotationStrategy::KeepOne)
                .build(),
        );
    tauri_plugin_screen_ink::install(builder)
        .run(tauri::generate_context!())
        .expect("슉쇽을 시작하지 못했어요");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn redact_home_paths_replaces_posix_home() {
        let input = "at /Users/alice/projects/screen-ink/src/lib.rs:10 in /Users/alice/.cargo";
        let out = redact_home_paths_with(input, &["/Users/alice/"]);
        assert_eq!(out, "at ~/projects/screen-ink/src/lib.rs:10 in ~/.cargo");
    }

    #[test]
    fn redact_home_paths_replaces_windows_variants() {
        let input = r"path1=C:\Users\alice\AppData\Local\Shookshok path2=C:/Users/alice/docs path3=\\?\C:\Users\alice\x path4=c:\Users\alice\y";
        let out = redact_home_paths_with(input, &[r"C:\Users\alice\"]);
        assert_eq!(out, "path1=~\\AppData\\Local\\Shookshok path2=~/docs path3=~\\x path4=~\\y");
    }

    #[test]
    fn redact_home_paths_handles_unicode_and_ignores_root() {
        let input = "user=/Users/홍길동/Desktop root=/ drv=C:\\temp";
        let out = redact_home_paths_with(input, &["", "/", "\\", "C:", "/Users/홍길동"]);
        assert_eq!(out, "user=~/Desktop root=/ drv=C:\\temp");
    }

    #[test]
    fn redact_home_paths_prefers_longest_prefix() {
        let input = "a=/Users/alice/sub/file b=/Users/alice/other";
        let out = redact_home_paths_with(input, &["/Users/alice", "/Users/alice/sub"]);
        assert_eq!(out, "a=~/file b=~/other");
    }

    #[test]
    fn append_panic_log_writes_to_temp_dir() {
        let dir = std::env::temp_dir().join(format!(
            "screen-ink-panic-test-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        ));
        append_panic_log(&dir, "[panic] test line 1");
        append_panic_log(&dir, "[panic] test line 2");
        let content = std::fs::read_to_string(dir.join(PANIC_LOG_FILE)).expect("panic.log 읽기");
        assert!(content.contains("[panic] test line 1"));
        assert!(content.contains("[panic] test line 2"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
