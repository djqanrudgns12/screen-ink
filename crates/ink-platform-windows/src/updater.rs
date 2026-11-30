//! 직접 배포 MSIX의 적용은 Windows에 맡긴다. 비패키지에서는 검증한 파일의 위치만 안내한다.
use crate::package;
use ink_domain::package::{InstallChannel, APPINSTALLER_URI};
use serde::Deserialize;
use std::fs;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::time::{Duration, Instant};
use tempfile::Builder;
use windows::core::HSTRING;
use windows::ApplicationModel::Package;
use windows::Foundation::Uri;
use windows::Management::Deployment::{AddPackageByAppInstallerOptions, PackageManager};
use windows_sys::Win32::System::SystemInformation::{GetLocalTime, GetSystemDirectoryW};

const FEED: &str = "https://github.com/djqanrudgns12/screen-ink/releases/latest/download/latest-win.json";
const ASSETS: &str = "https://github.com/djqanrudgns12/screen-ink/releases/download/";
const RELEASES_TAG_PREFIX: &str = "https://github.com/djqanrudgns12/screen-ink/releases/tag/";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Payload {
    AppInstaller(String),
    VerifiedFile(PathBuf),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ready {
    pub version: String,
    pub payload: Payload,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(untagged)]
pub enum FeedNotes {
    Structured {
        #[serde(default)]
        highlights: Vec<String>,
        #[serde(default)]
        changes: Vec<String>,
    },
    Flat(Vec<String>),
    #[default]
    Empty,
}

impl FeedNotes {
    /// 피드 노트(객체 또는 문자열 배열)를 `(highlights, changes)`로 정규화한다.
    pub fn split(self) -> (Vec<String>, Vec<String>) {
        match self {
            FeedNotes::Structured { highlights, changes } => (clean_lines(highlights, 2), clean_lines(changes, 3)),
            FeedNotes::Flat(items) => split_flat_notes(items),
            FeedNotes::Empty => (Vec::new(), Vec::new()),
        }
    }
}

fn clean_lines(items: Vec<String>, limit: usize) -> Vec<String> {
    items
        .into_iter()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .take(limit)
        .collect()
}

pub fn split_flat_notes(items: Vec<String>) -> (Vec<String>, Vec<String>) {
    let clean: Vec<String> = items.into_iter().map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect();
    let has_marker = clean.iter().any(|s| s.starts_with('!') || s.starts_with("[!]"));
    if has_marker {
        let mut hi = Vec::new();
        let mut ch = Vec::new();
        for s in clean {
            if let Some(rest) = s.strip_prefix("[!]") {
                let t = rest.trim().to_string();
                if !t.is_empty() && hi.len() < 2 {
                    hi.push(t);
                }
            } else if let Some(rest) = s.strip_prefix('!') {
                let t = rest.trim().to_string();
                if !t.is_empty() && hi.len() < 2 {
                    hi.push(t);
                }
            } else if ch.len() < 3 {
                ch.push(s);
            }
        }
        return (hi, ch);
    }
    let hi: Vec<String> = clean.iter().take(2).cloned().collect();
    let ch: Vec<String> = clean.into_iter().skip(2).take(3).collect();
    (hi, ch)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OfferSource {
    AppInstaller(String),
    MsixFile { url: String, sha256: String },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OfferedUpdate {
    pub version: String,
    pub release_date: Option<String>,
    pub size_bytes: Option<u64>,
    pub release_url: String,
    pub highlights: Vec<String>,
    pub changes: Vec<String>,
    pub source: OfferSource,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DownloadProgress {
    pub percent: u8,
    pub downloaded_bytes: u64,
    pub total_bytes: u64,
    pub speed_bytes_per_sec: u64,
    pub eta_seconds: Option<u64>,
}

fn version(text: &str) -> Result<[u16; 4], String> {
    let mut out = [0; 4];
    let trimmed = text.trim().trim_start_matches(['v', 'V']);
    let parts: Vec<_> = trimmed.split('.').collect();
    if (3..=4).contains(&parts.len()) {
        for (part, slot) in parts.iter().zip(&mut out) {
            if part.is_empty() || !part.bytes().all(|c| c.is_ascii_digit()) {
                return Err("판 번호에 숫자가 아닌 자리가 있어요".into());
            }
            *slot = part.parse().map_err(|_| "판 번호가 범위를 벗어났어요")?;
        }
        return Ok(out);
    }
    Err("판 번호는 세 자리 또는 네 자리여야 해요".into())
}

pub fn default_release_url(ver: &str) -> String {
    let clean = ver.trim().trim_start_matches(['v', 'V']);
    format!("{RELEASES_TAG_PREFIX}v{clean}")
}

fn sanitize_release_url(raw: Option<String>, ver: &str) -> String {
    match raw {
        Some(url) if url.starts_with("https://github.com/djqanrudgns12/screen-ink/") => url,
        _ => default_release_url(ver),
    }
}

#[derive(Deserialize)]
struct Feed {
    version: String,
    #[serde(default)]
    notes: FeedNotes,
    #[serde(default, alias = "releaseDate")]
    release_date: Option<String>,
    #[serde(default, alias = "sizeBytes")]
    size_bytes: Option<u64>,
    #[serde(default, alias = "releaseUrl")]
    release_url: Option<String>,
    url: String,
    sha256: String,
}

fn parse_feed(body: &[u8]) -> Result<Feed, String> {
    let feed: Feed = serde_json::from_slice(body).map_err(|e| format!("업데이트 목록 형식 오류: {e}"))?;
    version(&feed.version)?;
    let prefix = format!("{ASSETS}v{}/", feed.version);
    let file = feed.url.strip_prefix(&prefix).unwrap_or_default();
    if !file.ends_with(".msix") || !file.bytes().all(|c| c.is_ascii_alphanumeric() || b"-_.".contains(&c)) {
        return Err("해당 릴리스의 MSIX 주소가 아니에요".into());
    }
    if feed.sha256.len() != 64 || !feed.sha256.bytes().all(|c| c.is_ascii_hexdigit()) {
        return Err("SHA-256 형식이 잘못됐어요".into());
    }
    Ok(feed)
}

#[derive(Deserialize)]
struct Installer {
    #[serde(rename = "MainPackage")]
    main: MainPackage,
}

#[derive(Deserialize)]
struct MainPackage {
    #[serde(rename = "@Name")]
    name: String,
    #[serde(rename = "@Publisher")]
    publisher: String,
    #[serde(rename = "@Version")]
    version: String,
}

fn package_offer(body: &[u8], name: &str, publisher: &str, installed: [u16; 4]) -> Result<Option<String>, String> {
    let xml: Installer = quick_xml::de::from_reader(body).map_err(|e| format!("앱 설치 관리자 파일 형식 오류: {e}"))?;
    if xml.main.name != name || xml.main.publisher != publisher {
        return Err("설치된 앱과 패키지 이름 또는 게시자가 달라요".into());
    }
    Ok((version(&xml.main.version)? > installed).then_some(xml.main.version))
}

pub fn local_date() -> String {
    // 현재 사용자의 지역 날짜를 읽는다.
    let mut now = unsafe { std::mem::zeroed() };
    unsafe { GetLocalTime(&mut now) };
    format!("{:04}-{:02}-{:02}", now.wYear, now.wMonth, now.wDay)
}

fn system_tool(name: &str) -> Result<Command, String> {
    let mut buffer = [0u16; 32768];
    let len = unsafe { GetSystemDirectoryW(buffer.as_mut_ptr(), buffer.len() as u32) } as usize;
    if len == 0 || len >= buffer.len() {
        return Err("Windows 시스템 폴더를 찾을 수 없어요".into());
    }
    let mut cmd = Command::new(PathBuf::from(String::from_utf16_lossy(&buffer[..len])).join(name));
    cmd.creation_flags(0x08000000); // 콘솔 창을 만들지 않는다.
    Ok(cmd)
}

fn run(cmd: &mut Command, action: &str) -> Result<Output, String> {
    let out = cmd.output().map_err(|e| format!("{action} 실패: {e}"))?;
    if !out.status.success() {
        return Err(format!("{action} 실패 ({})", out.status));
    }
    Ok(out)
}

fn download(url: &str, file: Option<&Path>) -> Result<Vec<u8>, String> {
    let mut curl = system_tool("curl.exe")?;
    curl.args(["-q", "--fail", "--silent", "--location", "--proto", "=https", "--proto-redir", "=https"]);
    match file {
        Some(path) => curl.args(["--max-time", "600", "--max-filesize", "536870912", "--output"]).arg(path),
        None => curl.args(["--max-time", "20", "--max-filesize", "131072"]),
    };
    Ok(run(curl.arg("--").arg(url), "업데이트 받기")?.stdout)
}

fn download_file_with_progress(
    url: &str,
    dest: &Path,
    total_hint: Option<u64>,
    enabled: &dyn Fn() -> bool,
    on_progress: &mut dyn FnMut(DownloadProgress),
) -> Result<(), String> {
    let mut curl = system_tool("curl.exe")?;
    curl.args([
        "-q",
        "--fail",
        "--silent",
        "--location",
        "--proto",
        "=https",
        "--proto-redir",
        "=https",
        "--max-time",
        "600",
        "--max-filesize",
        "536870912",
        "--output",
    ])
    .arg(dest)
    .arg("--")
    .arg(url);

    let mut child = curl.spawn().map_err(|e| format!("업데이트 받기 시작 실패: {e}"))?;
    let start = Instant::now();
    let total = total_hint.unwrap_or(0);
    let mut last_percent: Option<u8> = None;
    let mut last_emit = Instant::now();

    loop {
        if !enabled() {
            let _ = child.kill();
            let _ = child.wait();
            return Err("자동 업데이트 확인이 꺼졌어요".into());
        }
        match child.try_wait().map_err(|e| format!("업데이트 받기 확인 실패: {e}"))? {
            Some(status) => {
                if !status.success() {
                    return Err(format!("업데이트 받기 실패 ({status})"));
                }
                let final_bytes = fs::metadata(dest).map(|m| m.len()).unwrap_or(total);
                let final_total = if total > 0 { total } else { final_bytes };
                on_progress(DownloadProgress {
                    percent: 100,
                    downloaded_bytes: final_bytes,
                    total_bytes: final_total,
                    speed_bytes_per_sec: 0,
                    eta_seconds: None,
                });
                return Ok(());
            }
            None => {
                let downloaded = fs::metadata(dest).map(|m| m.len()).unwrap_or(0);
                let percent = if total > 0 {
                    ((downloaded.min(total).saturating_mul(100)) / total).min(99) as u8
                } else {
                    0
                };
                let elapsed_ms = start.elapsed().as_millis() as u64;
                let speed = if elapsed_ms >= 250 {
                    downloaded.saturating_mul(1000) / elapsed_ms
                } else {
                    0
                };
                let eta_seconds = if total > downloaded && speed > 0 {
                    Some((total - downloaded) / speed)
                } else {
                    None
                };
                if last_percent != Some(percent) || last_emit.elapsed() >= Duration::from_millis(250) {
                    last_percent = Some(percent);
                    last_emit = Instant::now();
                    on_progress(DownloadProgress {
                        percent,
                        downloaded_bytes: downloaded,
                        total_bytes: total,
                        speed_bytes_per_sec: speed,
                        eta_seconds,
                    });
                }
                std::thread::sleep(Duration::from_millis(120));
            }
        }
    }
}

fn verify_msix(path: &Path, sha256: &str) -> Result<(), String> {
    // 경로·해시는 셸 코드에 삽입하지 않는다. Windows의 MSIX 서명 공급자가 신뢰 체인까지 검증한다.
    let mut ps = system_tool(r"WindowsPowerShell\v1.0\powershell.exe")?;
    ps.env("INK_UPDATE_FILE", path).env("INK_UPDATE_HASH", sha256).args([
        "-NoProfile",
        "-NonInteractive",
        "-Command",
        r#"
            $ErrorActionPreference = 'Stop'
            $env:PSModulePath = [IO.Path]::Combine($PSHOME, 'Modules')
            if ((Get-FileHash -LiteralPath $env:INK_UPDATE_FILE -Algorithm SHA256).Hash -ne $env:INK_UPDATE_HASH) { exit 1 }
            if ((Get-AuthenticodeSignature -LiteralPath $env:INK_UPDATE_FILE).Status -ne 'Valid') { exit 2 }
        "#,
    ]);
    run(&mut ps, "업데이트 파일의 해시·서명 확인").map(|_| ())
}

/// 가벼운 메타데이터 확인만 수행한다(대용량 패키지 다운로드는 사용자가 [지금 업데이트]를 누를 때 시작).
pub fn check_metadata(current: &str, enabled: impl Fn() -> bool) -> Result<Option<OfferedUpdate>, String> {
    check_metadata_with(current, enabled, download)
}

fn check_metadata_with(
    current: &str,
    enabled: impl Fn() -> bool,
    fetch: impl Fn(&str, Option<&Path>) -> Result<Vec<u8>, String>,
) -> Result<Option<OfferedUpdate>, String> {
    if !enabled() {
        return Ok(None);
    }
    match package::detect_channel() {
        InstallChannel::MsixStore => Err("Microsoft Store에서 업데이트를 관리해요".into()),
        InstallChannel::MsixDirect => package::with_winrt(|| {
            let uri = package::app_installer_uri().unwrap_or_else(|| APPINSTALLER_URI.into());
            if !uri.starts_with("https://") {
                return Err("앱 설치 관리자 주소는 HTTPS여야 해요".into());
            }
            let id = Package::Current().and_then(|p| p.Id()).map_err(|e| e.to_string())?;
            let installed = id.Version().map_err(|e| e.to_string())?;
            let body = fetch(&uri, None)?;
            let offered = package_offer(
                &body,
                &id.Name().map_err(|e| e.to_string())?.to_string(),
                &id.Publisher().map_err(|e| e.to_string())?.to_string(),
                [installed.Major, installed.Minor, installed.Build, installed.Revision],
            )?;
            let Some(offered_ver) = offered else {
                return Ok(None);
            };
            // 보조 피드(latest-win.json)로 릴리스 노트·용량·날짜를 보강(실패해도 업데이트 안내는 유지).
            let mut release_date = None;
            let mut size_bytes = None;
            let mut release_url = default_release_url(&offered_ver);
            let mut highlights = Vec::new();
            let mut changes = Vec::new();
            if let Ok(feed_body) = fetch(FEED, None) {
                if let Ok(feed) = parse_feed(&feed_body) {
                    if version(&feed.version).ok() == version(&offered_ver).ok() {
                        release_date = feed.release_date;
                        size_bytes = feed.size_bytes;
                        release_url = sanitize_release_url(feed.release_url, &offered_ver);
                        let (hi, ch) = feed.notes.split();
                        highlights = hi;
                        changes = ch;
                    }
                }
            }
            Ok(Some(OfferedUpdate {
                version: offered_ver,
                release_date,
                size_bytes,
                release_url,
                highlights,
                changes,
                source: OfferSource::AppInstaller(uri),
            }))
        }),
        InstallChannel::Unpackaged => {
            let feed = parse_feed(&fetch(FEED, None)?)?;
            if version(&feed.version)? <= version(current)? || !enabled() {
                return Ok(None);
            }
            let release_url = sanitize_release_url(feed.release_url, &feed.version);
            let (highlights, changes) = feed.notes.split();
            Ok(Some(OfferedUpdate {
                version: feed.version,
                release_date: feed.release_date,
                size_bytes: feed.size_bytes,
                release_url,
                highlights,
                changes,
                source: OfferSource::MsixFile {
                    url: feed.url,
                    sha256: feed.sha256,
                },
            }))
        }
    }
}

pub struct MsixDownloadSpec<'a> {
    pub url: &'a str,
    pub sha256: &'a str,
    pub version: &'a str,
    pub cache: &'a Path,
    pub total_hint: Option<u64>,
}

/// 비패키지 MSIX를 내려받으며 진행률을 알리고 해시·Authenticode 서명을 검증한다.
pub fn download_and_verify_msix(
    spec: &MsixDownloadSpec<'_>,
    enabled: impl Fn() -> bool,
    mut on_progress: impl FnMut(DownloadProgress),
    on_verifying: impl FnOnce(),
) -> Result<PathBuf, String> {
    if !enabled() {
        return Err("자동 업데이트 확인이 꺼졌어요".into());
    }
    fs::create_dir_all(spec.cache).map_err(|e| e.to_string())?;
    let tmp = Builder::new()
        .prefix("update-")
        .suffix(".msix")
        .tempfile_in(spec.cache)
        .map_err(|e| e.to_string())?
        .into_temp_path();
    download_file_with_progress(spec.url, &tmp, spec.total_hint, &enabled, &mut on_progress)?;
    on_verifying();
    verify_msix(&tmp, spec.sha256)?;
    let path = spec.cache.join(format!("Shookshok-{}.msix", spec.version));
    let _ = fs::remove_file(&path);
    tmp.persist(&path).map_err(|e| e.to_string())?;
    Ok(path)
}

#[allow(dead_code)]
pub fn check(current: &str, cache: &Path, enabled: impl Fn() -> bool) -> Result<Option<Ready>, String> {
    check_with(current, cache, enabled, download)
}

fn check_with(
    current: &str,
    cache: &Path,
    enabled: impl Fn() -> bool,
    fetch: impl Fn(&str, Option<&Path>) -> Result<Vec<u8>, String>,
) -> Result<Option<Ready>, String> {
    let Some(offered) = check_metadata_with(current, &enabled, &fetch)? else {
        return Ok(None);
    };
    match offered.source {
        OfferSource::AppInstaller(uri) => Ok(Some(Ready {
            version: offered.version,
            payload: Payload::AppInstaller(uri),
        })),
        OfferSource::MsixFile { url, sha256 } => {
            fs::create_dir_all(cache).map_err(|e| e.to_string())?;
            let tmp = Builder::new()
                .prefix("update-")
                .suffix(".msix")
                .tempfile_in(cache)
                .map_err(|e| e.to_string())?
                .into_temp_path();
            fetch(&url, Some(&tmp))?;
            if !enabled() {
                return Ok(None);
            }
            verify_msix(&tmp, &sha256)?;
            let path = cache.join(format!("Shookshok-{}.msix", offered.version));
            let _ = fs::remove_file(&path);
            tmp.persist(&path).map_err(|e| e.to_string())?;
            Ok(Some(Ready {
                version: offered.version,
                payload: Payload::VerifiedFile(path),
            }))
        }
    }
}

/// 준비 단계와 구분하여 사용자가 누른 뒤에만 OS에 적용을 요청한다.
pub fn apply(uri: &str) -> Result<(), String> {
    package::with_winrt(|| {
        let manager = PackageManager::new().map_err(|e| e.to_string())?;
        let uri = Uri::CreateUri(&HSTRING::from(uri)).map_err(|e| e.to_string())?;
        package::register_application_restart("")?;
        let result = manager
            .AddPackageByAppInstallerFileAsync(&uri, AddPackageByAppInstallerOptions::ForceTargetAppShutdown, None)
            .and_then(|op| op.join())
            .and_then(|res| res.ExtendedErrorCode()?.ok());
        if result.is_err() {
            let _ = package::unregister_application_restart();
        }
        result.map_err(|e| format!("Windows 업데이트 적용 실패: {e}"))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    fn feed() -> serde_json::Value {
        serde_json::json!({
            "version": "0.10.0",
            "notes": ["!핵심 기능", "안정화 개선"],
            "releaseDate": "2026-12-05",
            "sizeBytes": 7759462,
            "url": format!("{ASSETS}v0.10.0/shookshok_0.10.0.0_x64_direct.msix"),
            "sha256": "a".repeat(64)
        })
    }

    #[test]
    fn 판_번호는_숫자로_비교한다() {
        assert!(version("0.10.0").unwrap() > version("0.9.99").unwrap());
        assert_eq!(version("0.10.0"), version("0.10.0.0"));
        assert!(version("0.10.0.1").unwrap() > version("0.10.0").unwrap());
        for bad in ["1", "0..0", "0.1.beta", "1.2.65536", "1.2.3.4.5"] {
            assert!(version(bad).is_err());
        }
    }

    #[test]
    fn 릴리스_목록의_주소와_해시를_검사한다() {
        let parsed = parse_feed(feed().to_string().as_bytes()).unwrap();
        assert_eq!(parsed.release_date.as_deref(), Some("2026-12-05"));
        assert_eq!(parsed.size_bytes, Some(7759462));
        let (hi, ch) = parsed.notes.split();
        assert_eq!(hi, vec!["핵심 기능"]);
        assert_eq!(ch, vec!["안정화 개선"]);

        let structured = serde_json::json!({
            "version": "1.1.0",
            "notes": { "highlights": ["H1", "H2", "H3"], "changes": ["C1", "C2", "C3", "C4"] },
            "url": format!("{ASSETS}v1.1.0/shookshok_1.1.0.0_x64_direct.msix"),
            "sha256": "b".repeat(64)
        });
        let sp = parse_feed(structured.to_string().as_bytes()).unwrap();
        let (shi, sch) = sp.notes.split();
        assert_eq!(shi, vec!["H1", "H2"]);
        assert_eq!(sch, vec!["C1", "C2", "C3"]);

        for (field, bad) in [
            ("url", "file:///other.msix"),
            ("url", &format!("{ASSETS}v0.10.0/../x.msix")),
            ("sha256", "abcd"),
            ("version", "0.9.0"),
        ] {
            let mut value = feed();
            value[field] = bad.into();
            assert!(parse_feed(value.to_string().as_bytes()).is_err());
        }
    }

    #[test]
    fn 설치된_패키지와_이름과_게시자가_같은_새_판만_안내한다() {
        let xml = br#"<AppInstaller xmlns="http://schemas.microsoft.com/appx/appinstaller/2021" Version="9.0.0.0"><MainPackage Name="Test" Publisher="CN=Test" Version="1.2.0.0"/></AppInstaller>"#;
        let check = |name, publisher, installed| package_offer(xml, name, publisher, installed);
        assert_eq!(check("Test", "CN=Test", [1, 1, 9, 0]).unwrap().as_deref(), Some("1.2.0.0"));
        assert!(check("Test", "CN=Test", [1, 2, 0, 0]).unwrap().is_none());
        assert!(check("Test", "CN=Test", [2, 0, 0, 0]).unwrap().is_none());
        assert!(check("Other", "CN=Test", [0; 4]).is_err());
        assert!(check("Test", "CN=Other", [0; 4]).is_err());
    }

    #[test]
    fn 설정을_끄면_목록과_설치_파일_요청이_모두_영이다() {
        let calls = Cell::new(0);
        let enabled = Cell::new(false);
        let cache = tempfile::tempdir().unwrap();
        let check = || {
            check_with(
                "0.1.0",
                cache.path(),
                || enabled.get(),
                |_, file| {
                    calls.set(calls.get() + 1);
                    assert!(file.is_none());
                    enabled.set(false);
                    Ok(feed().to_string().into_bytes())
                },
            )
        };
        assert!(check().unwrap().is_none());
        assert_eq!(calls.get(), 0);
        enabled.set(true);
        assert!(check().unwrap().is_none());
        assert_eq!(calls.get(), 1);
        assert_eq!(fs::read_dir(cache.path()).unwrap().count(), 0);
    }

    #[test]
    fn 메타데이터_확인은_파일을_내려받지_않고_릴리스_노트와_주소를_보존한다() {
        let offered = check_metadata_with(
            "0.1.0",
            || true,
            |url, file| {
                assert_eq!(url, FEED);
                assert!(file.is_none());
                Ok(feed().to_string().into_bytes())
            },
        )
        .unwrap()
        .unwrap();
        assert_eq!(offered.version, "0.10.0");
        assert_eq!(offered.release_date.as_deref(), Some("2026-12-05"));
        assert_eq!(offered.size_bytes, Some(7759462));
        assert_eq!(offered.release_url, "https://github.com/djqanrudgns12/screen-ink/releases/tag/v0.10.0");
        assert_eq!(offered.highlights, vec!["핵심 기능"]);
        assert_eq!(offered.changes, vec!["안정화 개선"]);
    }

    #[test]
    fn 해시가_맞아도_서명이_없으면_거절한다() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("unsigned.msix");
        fs::write(&path, b"abc").unwrap();
        let error = verify_msix(&path, "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad").unwrap_err();
        assert!(error.contains("2"), "{error}");
        assert!(verify_msix(&path, &"0".repeat(64)).unwrap_err().contains("1"));
    }
}
