//! 맥 자동 업데이트(R2-UPD) — **OS 도구만** 쓴다(`/usr/bin/curl`·`shasum`·`ditto`·`codesign`·`plutil`): 앱에 HTTP 라이브러리를
//! 들이지 않는다(1차 R-NET 정신 — 통신은 OS 도구가 시스템 인증서·프록시로). 서비스 잠금 밖(뒤 스레드)에서 부른다.
//!
//! Phase 1.5 규약(`B-16` · `B-18`):
//! - 현행 `latest-mac.json`은 미서명/무순번/무만료이므로 매 확인 시 **전체 GET**만 수행한다(조건부 캐시 미사용).
//! - 수동 5홉 리디렉션 루프 + 호스트 허용 목록 검사 + `CONNECT`/`1xx`/`3xx` 헤더 분리 파싱 + 256 KiB 상한 + 취소 시 자식 회수.
//! - `ditto` 해제 후 새 번들의 `Info.plist` (`CFBundleIdentifier`, 실제 `CFBundleShortVersionString`)와 `DR`을 모두 검증한다.
//! - `install`은 같은 볼륨 `.new-<pid>` 경로를 통해 교체하고, `.old-<pid>`는 다음 정상 기동(`prune_old_bundles`) 시 정리한다.

use serde::Deserialize;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// GitHub 릴리스의 최신 판 목록(공개 저장소 — 로그인 없이 받는다). `releases/latest`는 초안·미리보기 판을 뺀다.
pub const FEED_URL: &str = "https://github.com/djqanrudgns12/screen-ink/releases/latest/download/latest-mac.json";
pub const MAX_FEED_BYTES: usize = 256 * 1024;
pub const MAX_ASSET_BYTES: u64 = 128 * 1024 * 1024;
const MAX_REDIRECTS: usize = 5;
const ALLOWED_HTTPS_HOSTS: &[&str] = &[
    "github.com",
    "objects.githubusercontent.com",
    "release-assets.githubusercontent.com",
    "github-releases.githubusercontent.com",
];

static TEMP_SEQ: AtomicU64 = AtomicU64::new(1);

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
pub struct FeedNoteItem {
    #[serde(default)]
    pub category: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub summary: String,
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
    pub fn split(&self) -> (Vec<String>, Vec<String>) {
        match self {
            FeedNotes::Structured { highlights, changes } => (
                highlights.iter().map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).take(2).collect(),
                changes.iter().map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).take(3).collect(),
            ),
            FeedNotes::Flat(items) => {
                let clean: Vec<String> = items.iter().map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect();
                let hi: Vec<String> = clean.iter().take(2).cloned().collect();
                let ch: Vec<String> = clean.into_iter().skip(2).take(3).collect();
                (hi, ch)
            }
            FeedNotes::Empty => (Vec::new(), Vec::new()),
        }
    }
}

/// 목록 한 장.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Feed {
    pub version: String,
    /// 바뀐 점(객체 `{ highlights, changes }` 또는 문자열 배열)
    #[serde(default)]
    pub notes: FeedNotes,
    #[serde(default)]
    pub note_items: Vec<FeedNoteItem>,
    #[serde(default)]
    pub note_items_en: Vec<FeedNoteItem>,
    #[serde(default)]
    pub total_changes: Option<u32>,
    #[serde(default, alias = "releaseDate")]
    pub release_date: Option<String>,
    #[serde(default, alias = "sizeBytes")]
    pub size_bytes: Option<u64>,
    #[serde(default, alias = "releaseUrl")]
    pub release_url: Option<String>,
    pub url: String,
    pub sha256: String,
}

impl Feed {
    pub fn offer_id(&self) -> String {
        let short: String = self.sha256.chars().take(12).collect();
        let ver = self.version.trim().trim_start_matches(['v', 'V']);
        format!("mac:0:{ver}:mac-zip:{short}")
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DownloadProgress {
    pub percent: u8,
    pub downloaded_bytes: u64,
    pub total_bytes: u64,
    pub speed_bytes_per_sec: u64,
    pub eta_seconds: Option<u64>,
}

/// 받아서 확인까지 끝난 새 판.
#[derive(Clone, Debug, PartialEq)]
pub struct Staged {
    pub version: String,
    pub highlights: Vec<String>,
    pub changes: Vec<String>,
    pub app: PathBuf,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MacCheckError {
    RateLimited {
        status: u16,
        retry_after: Option<String>,
        date: Option<String>,
    },
    InvalidFeed(String),
    Transport {
        status: Option<u16>,
        message: String,
    },
    Cancelled,
}

impl std::fmt::Display for MacCheckError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            MacCheckError::RateLimited { status, .. } => write!(f, "rate limited (HTTP {status})"),
            MacCheckError::InvalidFeed(m) => write!(f, "{m}"),
            MacCheckError::Transport { status: Some(s), .. } => write!(f, "http status {s}"),
            MacCheckError::Transport { message, .. } => write!(f, "{message}"),
            MacCheckError::Cancelled => write!(f, "cancelled"),
        }
    }
}

fn run(cmd: &mut Command) -> Result<String, String> {
    let out = cmd.output().map_err(|e| format!("{e}"))?;
    if !out.status.success() {
        return Err(format!("command failed ({})", out.status.code().unwrap_or(-1)));
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

/// `a`가 `b`보다 새 판인가(`0.10.0` > `0.9.3`, 앞의 `v`·뒤의 `-beta` 같은 꼬리는 숫자 부분만 본다).
pub fn is_newer(a: &str, b: &str) -> bool {
    let Some(pa) = normalized_version_parts(a) else {
        return false;
    };
    let Some(pb) = normalized_version_parts(b) else {
        return false;
    };
    for i in 0..pa.len().max(pb.len()) {
        let (x, y) = (pa.get(i).copied().unwrap_or(0), pb.get(i).copied().unwrap_or(0));
        if x != y {
            return x > y;
        }
    }
    false
}

pub fn normalized_version_parts(v: &str) -> Option<Vec<u64>> {
    let parts: Vec<u64> = v
        .trim()
        .trim_start_matches(['v', 'V'])
        .split(['.', '-', '+'])
        .map_while(|p| p.parse::<u64>().ok())
        .collect();
    if parts.is_empty() {
        None
    } else {
        Some(parts)
    }
}

pub fn same_version(a: &str, b: &str) -> bool {
    let (Some(mut pa), Some(mut pb)) = (normalized_version_parts(a), normalized_version_parts(b)) else {
        return false;
    };
    while pa.last() == Some(&0) && pa.len() > 1 {
        pa.pop();
    }
    while pb.last() == Some(&0) && pb.len() > 1 {
        pb.pop();
    }
    pa == pb
}

fn parse_scheme_host(url: &str) -> Option<(&str, &str, &str)> {
    let (scheme, rest) = url.split_once("://")?;
    let authority_end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let authority = &rest[..authority_end];
    if authority.is_empty() || authority.contains('@') {
        return None;
    }
    let host = if authority.starts_with('[') {
        let end = authority.find(']')?;
        &authority[1..end]
    } else {
        authority.split(':').next().unwrap_or("")
    };
    let origin = &url[..scheme.len() + 3 + authority_end];
    Some((scheme, host, origin))
}

pub fn is_allowed_http_url(url: &str, allow_local: bool) -> bool {
    if cfg!(test) && url.starts_with("file://") {
        return true;
    }
    let Some((scheme, host, _)) = parse_scheme_host(url) else {
        return false;
    };
    if allow_local && scheme.eq_ignore_ascii_case("http") {
        return host.eq_ignore_ascii_case("127.0.0.1") || host.eq_ignore_ascii_case("localhost");
    }
    if !scheme.eq_ignore_ascii_case("https") {
        return false;
    }
    ALLOWED_HTTPS_HOSTS.iter().any(|allowed| host.eq_ignore_ascii_case(allowed))
}

pub fn resolve_feed_url() -> Result<(String, bool), String> {
    if let Ok(custom) = std::env::var("SCREEN_INK_UPDATE_FEED") {
        let trimmed = custom.trim();
        if !trimmed.is_empty() {
            let allow_local = trimmed.starts_with("http://127.0.0.1:") || trimmed.starts_with("http://localhost:");
            let is_repo = trimmed.starts_with("https://github.com/djqanrudgns12/screen-ink/");
            if !allow_local && !is_repo && !(cfg!(test) && trimmed.starts_with("file://")) {
                return Err("feed: disallowed override url".into());
            }
            return Ok((trimmed.to_string(), allow_local));
        }
    }
    Ok((FEED_URL.to_string(), false))
}

fn resolve_redirect_url(current_url: &str, location: &str) -> Result<String, String> {
    let loc = location.trim();
    if loc.is_empty() || loc.chars().any(char::is_control) {
        return Err("invalid redirect location".into());
    }
    if loc.contains("://") {
        return Ok(loc.to_string());
    }
    let (_, _, origin) = parse_scheme_host(current_url).ok_or_else(|| "invalid current url".to_string())?;
    if loc.starts_with('/') {
        Ok(format!("{origin}{loc}"))
    } else {
        let base_path = current_url.split(['?', '#']).next().unwrap_or(current_url);
        let dir = base_path.rfind('/').map(|idx| &base_path[..=idx]).unwrap_or(origin);
        Ok(format!("{dir}{loc}"))
    }
}

#[derive(Debug, Default, PartialEq, Eq)]
struct ParsedHeaders {
    status: Option<u16>,
    location: Option<String>,
    retry_after: Option<String>,
    date: Option<String>,
    etag: Option<String>,
    content_type: Option<String>,
    rate_limit_remaining: Option<String>,
}

/// `-D`로 기록된 헤더 덤프에서 `CONNECT` 및 `1xx` 응답 블록을 버리고 최종 HTTP 응답 블록만 파싱한다.
fn parse_final_http_headers(raw: &str) -> ParsedHeaders {
    let mut blocks: Vec<Vec<&str>> = Vec::new();
    let mut current: Vec<&str> = Vec::new();
    for line in raw.lines() {
        let trimmed = line.trim_end_matches('\r');
        if trimmed.is_empty() {
            if !current.is_empty() {
                blocks.push(std::mem::take(&mut current));
            }
        } else {
            current.push(trimmed);
        }
    }
    if !current.is_empty() {
        blocks.push(current);
    }

    let mut chosen: Option<&Vec<&str>> = None;
    for block in &blocks {
        let Some(first) = block.first() else { continue };
        let Some(code) = parse_http_status_line(first) else { continue };
        if (100..200).contains(&code) || first.contains("Connection established") {
            continue;
        }
        chosen = Some(block);
    }

    let Some(lines) = chosen else {
        return ParsedHeaders::default();
    };
    let mut out = ParsedHeaders {
        status: lines.first().and_then(|l| parse_http_status_line(l)),
        ..Default::default()
    };
    for line in &lines[1..] {
        if let Some((k, v)) = line.split_once(':') {
            let val = v.trim();
            if k.eq_ignore_ascii_case("location") {
                out.location = Some(val.to_string());
            } else if k.eq_ignore_ascii_case("retry-after") {
                out.retry_after = Some(val.to_string());
            } else if k.eq_ignore_ascii_case("date") {
                out.date = Some(val.to_string());
            } else if k.eq_ignore_ascii_case("etag") && !val.is_empty() {
                out.etag = Some(val.to_string());
            } else if k.eq_ignore_ascii_case("content-type") && !val.is_empty() {
                out.content_type = Some(val.to_string());
            } else if k.eq_ignore_ascii_case("x-ratelimit-remaining") && !val.is_empty() {
                out.rate_limit_remaining = Some(val.to_string());
            }
        }
    }
    out
}

fn parse_http_status_line(line: &str) -> Option<u16> {
    if !line.starts_with("HTTP/") {
        return None;
    }
    line.split_whitespace().nth(1)?.parse::<u16>().ok()
}

fn next_temp_path(prefix: &str, suffix: &str) -> PathBuf {
    let seq = TEMP_SEQ.fetch_add(1, Ordering::Relaxed);
    std::env::temp_dir().join(format!("{prefix}-{}-{seq}{suffix}", std::process::id()))
}

struct TempPathGuard(PathBuf);
impl Drop for TempPathGuard {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

/// 목록 글 → [`Feed`]. 주소는 https만(목록·파일 모두 — 위조 목록이 다른 곳을 가리키지 못하게 GitHub만).
pub fn parse_feed(json: &str) -> Result<Feed, String> {
    parse_feed_with_local(json, false)
}

pub fn parse_feed_with_local(json: &str, allow_local: bool) -> Result<Feed, String> {
    let f: Feed = serde_json::from_str(json).map_err(|e| format!("feed: {e}"))?;
    let ok_host = f.url.starts_with("https://github.com/djqanrudgns12/screen-ink/releases/download/")
        || (allow_local && (f.url.starts_with("http://127.0.0.1:") || f.url.starts_with("http://localhost:")))
        || (cfg!(test) && f.url.starts_with("file://"));
    if !ok_host {
        return Err("feed: unexpected download url".into());
    }
    if f.sha256.len() != 64 || !f.sha256.chars().all(|c| c.is_ascii_hexdigit()) {
        return Err("feed: bad sha256".into());
    }
    Ok(f)
}

fn looks_like_captive_html(content_type: Option<&str>, body: &[u8]) -> bool {
    if content_type.is_some_and(|ct| ct.to_ascii_lowercase().contains("text/html")) {
        return true;
    }
    let sample = &body[..body.len().min(256)];
    if let Ok(text) = std::str::from_utf8(sample) {
        let lower = text.trim_start().to_ascii_lowercase();
        return lower.starts_with("<!doctype") || lower.starts_with("<html");
    }
    false
}

fn extract_github_release_tag(url: &str) -> Option<String> {
    let rest = url.strip_prefix("https://")?.split(['?', '#']).next()?;
    let mut segs = rest.split('/');
    let host = segs.next()?;
    if !host.eq_ignore_ascii_case("github.com") {
        return None;
    }
    let _owner = segs.next()?;
    let _repo = segs.next()?;
    if segs.next()? != "releases" {
        return None;
    }
    let kind = segs.next()?;
    if kind == "download" || kind == "tag" {
        let tag = segs.next()?.trim();
        if !tag.is_empty() && !tag.contains("..") {
            return Some(tag.to_string());
        }
    }
    None
}

const MAC_FEED_CACHE_TTL_SECS: u64 = 6 * 3600;

#[derive(Clone, Debug)]
struct MacCachedFeed {
    feed_url: String,
    resolved_tag: Option<String>,
    etag: String,
    fetched_unix: u64,
    feed: Feed,
}

#[derive(Default)]
pub struct MacFeedCache {
    entry: Mutex<Option<MacCachedFeed>>,
}

impl MacFeedCache {
    pub const fn new() -> Self {
        Self { entry: Mutex::new(None) }
    }

    pub fn clear(&self) {
        if let Ok(mut g) = self.entry.lock() {
            *g = None;
        }
    }

    fn candidate_etag(&self, feed_url: &str, now_unix: u64) -> Option<String> {
        let g = self.entry.lock().ok()?;
        let e = g.as_ref()?;
        if e.feed_url == feed_url && now_unix >= e.fetched_unix && now_unix - e.fetched_unix <= MAC_FEED_CACHE_TTL_SECS {
            Some(e.etag.clone())
        } else {
            None
        }
    }

    fn match_not_modified(
        &self,
        feed_url: &str,
        sent_etag: Option<&str>,
        resp_etag: Option<&str>,
        resolved_tag: Option<&str>,
        now_unix: u64,
    ) -> Option<Feed> {
        let g = self.entry.lock().ok()?;
        let e = g.as_ref()?;
        let sent = sent_etag?;
        if e.feed_url != feed_url || e.etag != sent {
            return None;
        }
        if let Some(got) = resp_etag {
            if e.etag != got {
                return None;
            }
        }
        if e.resolved_tag.as_deref() != resolved_tag {
            return None;
        }
        if now_unix < e.fetched_unix || now_unix - e.fetched_unix > MAC_FEED_CACHE_TTL_SECS {
            return None;
        }
        Some(e.feed.clone())
    }

    fn store(&self, entry: MacCachedFeed) {
        if let Ok(mut g) = self.entry.lock() {
            *g = Some(entry);
        }
    }
}

static MAC_FEED_CACHE: MacFeedCache = MacFeedCache::new();

#[derive(Clone, Debug, PartialEq)]
pub enum MacFeedReply {
    NotModified { offer: Option<Feed>, http_status: u16 },
    Fresh { offer: Option<Feed>, http_status: u16 },
}

fn unix_now_secs() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

fn curl_fetch_once(
    url: &str,
    allow_local: bool,
    if_none_match: Option<&str>,
    cancel: &dyn Fn() -> bool,
) -> Result<(ParsedHeaders, Vec<u8>), MacCheckError> {
    if !cancel() {
        return Err(MacCheckError::Cancelled);
    }
    if !is_allowed_http_url(url, allow_local) {
        return Err(MacCheckError::InvalidFeed("feed: disallowed host".into()));
    }
    if cfg!(test) && url.starts_with("file://") {
        let path = url.strip_prefix("file://").unwrap_or("");
        let data = fs::read(path).map_err(|_| MacCheckError::Transport {
            status: None,
            message: "file read failed".into(),
        })?;
        if data.len() > MAX_FEED_BYTES {
            return Err(MacCheckError::InvalidFeed("feed too large".into()));
        }
        return Ok((ParsedHeaders { status: Some(200), ..Default::default() }, data));
    }

    let hdr_path = next_temp_path("shookshok-mac-hdr", ".txt");
    let _hdr_guard = TempPathGuard(hdr_path.clone());
    let proto = if allow_local { "=https,http" } else { "=https" };
    let mut cmd = Command::new("/usr/bin/curl");
    cmd.args([
        "--disable",
        "-sS",
        "--connect-timeout",
        "8",
        "--max-time",
        "15",
        "--max-filesize",
        "262144",
        "--proto",
        proto,
        "-H",
        "Cache-Control: no-cache",
    ]);
    if let Some(etag) = if_none_match {
        cmd.arg("-H").arg(format!("If-None-Match: {etag}"));
    }
    cmd.arg("-D").arg(&hdr_path).arg(url).stdout(Stdio::piped()).stderr(Stdio::null());
    let mut child = cmd.spawn().map_err(|_| MacCheckError::Transport {
        status: None,
        message: "curl spawn failed".into(),
    })?;

    let mut body = Vec::new();
    if let Some(mut stdout) = child.stdout.take() {
        let mut buf = [0u8; 8192];
        loop {
            if !cancel() {
                let _ = child.kill();
                let _ = child.wait();
                return Err(MacCheckError::Cancelled);
            }
            match stdout.read(&mut buf) {
                Ok(0) => break,
                Ok(n) => {
                    if !cancel() {
                        let _ = child.kill();
                        let _ = child.wait();
                        return Err(MacCheckError::Cancelled);
                    }
                    if body.len().saturating_add(n) > MAX_FEED_BYTES {
                        let _ = child.kill();
                        let _ = child.wait();
                        return Err(MacCheckError::InvalidFeed("feed exceeds 256 KiB limit".into()));
                    }
                    body.extend_from_slice(&buf[..n]);
                }
                Err(_) => break,
            }
        }
    }

    let status = child.wait().map_err(|_| MacCheckError::Transport {
        status: None,
        message: "curl wait failed".into(),
    })?;
    let raw_hdr = fs::read_to_string(&hdr_path).unwrap_or_default();
    let headers = parse_final_http_headers(&raw_hdr);

    if status.code() == Some(63) {
        return Err(MacCheckError::InvalidFeed("feed exceeds 256 KiB limit".into()));
    }
    let Some(code) = headers.status else {
        return Err(MacCheckError::Transport {
            status: None,
            message: format!("missing http status (exit={})", status.code().unwrap_or(-1)),
        });
    };
    if matches!(code, 429 | 503)
        || (code == 403 && (headers.retry_after.is_some() || headers.rate_limit_remaining.as_deref() == Some("0")))
        || ((500..=599).contains(&code) && headers.retry_after.is_some())
    {
        return Err(MacCheckError::RateLimited {
            status: code,
            retry_after: headers.retry_after,
            date: headers.date,
        });
    }
    if code == 304 {
        return Ok((headers, Vec::new()));
    }
    if matches!(code, 301 | 302 | 303 | 307 | 308) {
        if !status.success() {
            return Err(MacCheckError::Transport {
                status: Some(code),
                message: format!("curl failed on redirect {code}"),
            });
        }
        return Ok((headers, body));
    }
    if !status.success() || code != 200 {
        return Err(MacCheckError::Transport {
            status: Some(code),
            message: format!("http status {code}"),
        });
    }
    if looks_like_captive_html(headers.content_type.as_deref(), &body) {
        return Err(MacCheckError::Transport {
            status: None,
            message: "captive portal html response".into(),
        });
    }
    Ok((headers, body))
}

type FeedHopOutcome = (Option<String>, Option<String>, Option<Feed>, u16);

fn fetch_feed_hops(
    url: &str,
    allow_local: bool,
    if_none_match: Option<&str>,
    cancel: &dyn Fn() -> bool,
) -> Result<FeedHopOutcome, MacCheckError> {
    let mut current = url.to_string();
    let mut resolved_tag = extract_github_release_tag(&current);
    for hop in 0..=MAX_REDIRECTS {
        let (headers, body) = curl_fetch_once(&current, allow_local, if_none_match, cancel)?;
        if headers.status == Some(304) {
            return Ok((resolved_tag, headers.etag, None, 304));
        }
        if let Some(code) = headers.status.filter(|c| matches!(c, 301 | 302 | 303 | 307 | 308)) {
            if hop >= MAX_REDIRECTS {
                return Err(MacCheckError::Transport {
                    status: Some(code),
                    message: "too many redirects".into(),
                });
            }
            let loc = headers.location.ok_or_else(|| MacCheckError::Transport {
                status: Some(code),
                message: "redirect without location".into(),
            })?;
            let next = resolve_redirect_url(&current, &loc).map_err(|_| MacCheckError::InvalidFeed("bad redirect url".into()))?;
            if !is_allowed_http_url(&next, allow_local) {
                return Err(MacCheckError::InvalidFeed("disallowed redirect host".into()));
            }
            if let Some(tag) = extract_github_release_tag(&next) {
                resolved_tag = Some(tag);
            }
            current = next;
            continue;
        }
        let text = String::from_utf8(body).map_err(|_| MacCheckError::InvalidFeed("feed is not utf-8".into()))?;
        let feed = parse_feed_with_local(&text, allow_local).map_err(MacCheckError::InvalidFeed)?;
        return Ok((resolved_tag, headers.etag, Some(feed), 200));
    }
    Err(MacCheckError::Transport {
        status: None,
        message: "too many redirects".into(),
    })
}

/// Phase 1.5 macOS 피드 수신(무조건부 전체 GET · 수동 5홉 리디렉션 + 호스트 검사 · `Retry-After` 판독).
pub fn fetch_feed_v2(url: &str, allow_local: bool, cancel: &dyn Fn() -> bool) -> Result<Feed, MacCheckError> {
    match fetch_feed_hops(url, allow_local, None, cancel)? {
        (_, _, Some(feed), _) => Ok(feed),
        (_, _, None, status) => Err(MacCheckError::Transport {
            status: Some(status),
            message: "unexpected 304 on unconditional request".into(),
        }),
    }
}

/// 목록 받기(하드닝된 단발 GET 래퍼).
pub fn fetch_feed(url: &str) -> Result<Feed, String> {
    let allow_local = url.starts_with("http://127.0.0.1:") || url.starts_with("http://localhost:");
    fetch_feed_v2(url, allow_local, &|| true).map_err(|e| e.to_string())
}

/// 조건부 ETag/304 지원 메타데이터 확인(Phase 1.5 vNext 코디네이터용).
pub fn check_metadata_v2_conditional(
    feed_url: &str,
    current_version: &str,
    allow_local: bool,
    conditional: bool,
    cancel: &dyn Fn() -> bool,
) -> Result<MacFeedReply, MacCheckError> {
    check_metadata_v2_with_cache(feed_url, current_version, allow_local, conditional, &MAC_FEED_CACHE, &unix_now_secs, cancel)
}

pub fn check_metadata_v2_with_cache(
    feed_url: &str,
    current_version: &str,
    allow_local: bool,
    conditional: bool,
    cache: &MacFeedCache,
    now_fn: &dyn Fn() -> u64,
    cancel: &dyn Fn() -> bool,
) -> Result<MacFeedReply, MacCheckError> {
    let sent_etag = if conditional {
        cache.candidate_etag(feed_url, now_fn())
    } else {
        None
    };
    let (resolved_tag, resp_etag, maybe_feed, status) = fetch_feed_hops(feed_url, allow_local, sent_etag.as_deref(), cancel)?;
    if status == 304 {
        let now_u = now_fn();
        if let Some(cached) = cache.match_not_modified(feed_url, sent_etag.as_deref(), resp_etag.as_deref(), resolved_tag.as_deref(), now_u) {
            let offer = is_newer(&cached.version, current_version).then_some(cached);
            return Ok(MacFeedReply::NotModified { offer, http_status: 304 });
        }
        cache.clear();
        let (tag2, etag2, feed2_opt, status2) = fetch_feed_hops(feed_url, allow_local, None, cancel)?;
        let Some(feed2) = feed2_opt else {
            return Err(MacCheckError::Transport {
                status: Some(status2),
                message: "unexpected 304 on unconditional retry".into(),
            });
        };
        if let Some(etag_val) = etag2 {
            cache.store(MacCachedFeed {
                feed_url: feed_url.to_string(),
                resolved_tag: tag2,
                etag: etag_val,
                fetched_unix: now_fn(),
                feed: feed2.clone(),
            });
        }
        let offer = is_newer(&feed2.version, current_version).then_some(feed2);
        return Ok(MacFeedReply::Fresh { offer, http_status: status2 });
    }
    let Some(feed) = maybe_feed else {
        return Err(MacCheckError::Transport {
            status: Some(status),
            message: "missing feed body".into(),
        });
    };
    if let Some(etag_val) = resp_etag {
        cache.store(MacCachedFeed {
            feed_url: feed_url.to_string(),
            resolved_tag,
            etag: etag_val,
            fetched_unix: now_fn(),
            feed: feed.clone(),
        });
    }
    let offer = is_newer(&feed.version, current_version).then_some(feed);
    Ok(MacFeedReply::Fresh { offer, http_status: status })
}

/// 구조화 오류를 포함한 메타데이터 확인(기존 호환 래퍼).
pub fn check_metadata_v2(feed_url: &str, current_version: &str, allow_local: bool, cancel: &dyn Fn() -> bool) -> Result<Option<Feed>, MacCheckError> {
    let feed = fetch_feed_v2(feed_url, allow_local, cancel)?;
    if !is_newer(&feed.version, current_version) {
        return Ok(None);
    }
    Ok(Some(feed))
}

/// 메타데이터만 먼저 확인한다(새 판이 있을 때만 `Some(Feed)`).
pub fn check_metadata(feed_url: &str, current_version: &str) -> Result<Option<Feed>, String> {
    let allow_local = feed_url.starts_with("http://127.0.0.1:") || feed_url.starts_with("http://localhost:");
    check_metadata_v2(feed_url, current_version, allow_local, &|| true).map_err(|e| e.to_string())
}

/// 지금 돌고 있는 앱 꾸러미(`…/Shookshok.app`). 개발 실행(꾸러미 밖)이면 None.
pub fn current_bundle() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let app = exe.parent()?.parent()?.parent()?.to_path_buf();
    (app.extension().is_some_and(|e| e == "app")).then_some(app)
}

#[derive(Debug, Deserialize)]
struct InfoPlistFields {
    #[serde(rename = "CFBundleIdentifier", default)]
    bundle_id: String,
    #[serde(rename = "CFBundleShortVersionString", default)]
    short_version: String,
}

/// `.app/Contents/Info.plist`에서 `(CFBundleIdentifier, CFBundleShortVersionString)`을 직접 읽는다.
pub fn read_bundle_info(app: &Path) -> Result<(String, String), String> {
    let plist = app.join("Contents/Info.plist");
    if !plist.is_file() {
        return Err("missing Info.plist".into());
    }
    let json = run(Command::new("/usr/bin/plutil").args(["-convert", "json", "-o", "-"]).arg(&plist))?;
    let parsed: InfoPlistFields = serde_json::from_str(&json).map_err(|e| format!("info.plist parse: {e}"))?;
    let bid = parsed.bundle_id.trim().to_string();
    let ver = parsed.short_version.trim().to_string();
    if bid.is_empty() || ver.is_empty() {
        return Err("incomplete Info.plist".into());
    }
    Ok((bid, ver))
}

/// 꾸러미의 지정 요구 사항(`codesign -dr -`의 `designated => …`).
pub fn designated_requirement(app: &Path) -> Result<String, String> {
    let out = Command::new("/usr/bin/codesign").args(["-dr", "-"]).arg(app).output().map_err(|e| e.to_string())?;
    let text = format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
    text.lines().find_map(|l| l.strip_prefix("designated => ")).map(|s| s.trim().to_string()).ok_or_else(|| "no designated requirement".into())
}

/// `candidate`가 서명이 온전하고 `requirement`(지금 앱의 DR)를 만족하는지.
pub fn verify_same_signer(candidate: &Path, requirement: &str) -> Result<(), String> {
    run(Command::new("/usr/bin/codesign").args(["--verify", "--deep", "--strict"]).arg(candidate))?;
    run(Command::new("/usr/bin/codesign").arg("--verify").arg(format!("-R={requirement}")).arg(candidate))?;
    Ok(())
}

fn release_number(version: &str, separator: char) -> Option<[u64; 3]> {
    let mut parts = version.split(separator);
    let mut numbers = [0; 3];
    for number in &mut numbers {
        let part = parts.next()?;
        if !part.bytes().all(|c| c.is_ascii_digit()) {
            return None;
        }
        *number = part.parse().ok()?;
    }
    parts.next().is_none().then_some(numbers)
}

/// 실행 중인 꾸러미까지 설치가 끝난 판을 정리한다. 받는 중이거나 설치를 기다리는 새 판은 남긴다.
pub fn prune_installed_updates(cache: &Path, installed: &str) -> std::io::Result<()> {
    let Some(installed) = release_number(installed, '.') else { return Ok(()) };
    let entries = match fs::read_dir(cache) {
        Ok(entries) => entries,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(e),
    };
    for entry in entries {
        let entry = entry?;
        let name = entry.file_name();
        let version = name.to_str().and_then(|s| s.strip_prefix("update-")).and_then(|s| release_number(s, '_'));
        if version.is_some_and(|v| v <= installed) && entry.file_type()?.is_dir() {
            if let Err(e) = fs::remove_dir_all(entry.path()) {
                log::warn!("설치한 업데이트 캐시를 지우지 못했습니다: {e}");
            }
        }
    }
    Ok(())
}

/// 새 앱이 목표 버전으로 정상 기동한 뒤 이전에 옆으로 옮겨 둔 `.old-to-<target_ver>-<pid>` 및 잔여 `.new-<pid>` 꾸러미를 정리한다(`B-18`).
/// 목표 버전이 현재 실행 버전과 일치하는 백업만 지워, 롤백된 예전 실행에서는 백업을 보존한다.
pub fn prune_old_bundles(current_app: &Path, current_version: &str) -> std::io::Result<()> {
    let Some(parent) = current_app.parent() else { return Ok(()) };
    let Some(cur_rel) = release_number(current_version, '.') else {
        return Ok(());
    };
    let app_name = current_app.file_name().and_then(|n| n.to_str()).unwrap_or("app");
    let old_to_prefix = format!(".{app_name}.old-to-");
    let new_prefix = format!(".{app_name}.new-");
    let entries = match fs::read_dir(parent) {
        Ok(e) => e,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(e),
    };
    for entry in entries {
        let entry = entry?;
        let name = entry.file_name();
        let Some(s) = name.to_str() else { continue };
        if s.starts_with(&new_prefix) {
            let _ = fs::remove_dir_all(entry.path());
            continue;
        }
        if let Some(rest) = s.strip_prefix(&old_to_prefix) {
            // 형식: <ver_with_underscores>-<pid>
            let Some((ver_part, pid_part)) = rest.rsplit_once('-') else {
                continue;
            };
            if pid_part.is_empty() || !pid_part.bytes().all(|b| b.is_ascii_digit()) {
                continue;
            }
            if release_number(ver_part, '_') == Some(cur_rel) {
                let _ = fs::remove_dir_all(entry.path());
            }
        }
    }
    Ok(())
}

fn sha256_of(file: &Path) -> Result<String, String> {
    let out = run(Command::new("/usr/bin/shasum").args(["-a", "256"]).arg(file))?;
    out.split_whitespace().next().map(str::to_ascii_lowercase).ok_or_else(|| "shasum: no output".into())
}

fn download_with_progress(
    url: &str,
    zip: &Path,
    total_hint: Option<u64>,
    allow_local: bool,
    cancel: &dyn Fn() -> bool,
    on_progress: &mut dyn FnMut(DownloadProgress),
) -> Result<(), String> {
    let proto = if allow_local && cfg!(test) {
        "=https,http,file"
    } else if allow_local {
        "=https,http"
    } else if cfg!(test) {
        "=https,file"
    } else {
        "=https"
    };

    let mut current = url.to_string();
    for hop in 0..=MAX_REDIRECTS {
        if !cancel() {
            return Err("download cancelled".into());
        }
        if !is_allowed_http_url(&current, allow_local) {
            return Err("download: disallowed host".into());
        }
        let hdr_path = next_temp_path("shookshok-mac-dl-hdr", ".txt");
        let _hdr_guard = TempPathGuard(hdr_path.clone());
        let max_size_arg = MAX_ASSET_BYTES.to_string();
        let mut child = Command::new("/usr/bin/curl")
            .args([
                "--disable",
                "-sS",
                "--connect-timeout",
                "10",
                "--max-time",
                "600",
                "--max-filesize",
                &max_size_arg,
                "--proto",
                proto,
                "-D",
            ])
            .arg(&hdr_path)
            .arg("-o")
            .arg(zip)
            .arg(&current)
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| format!("{e}"))?;
        let start = Instant::now();
        let total = total_hint.unwrap_or(0);
        let mut last_percent: Option<u8> = None;
        let mut last_emit = Instant::now();

        loop {
            if !cancel() {
                let _ = child.kill();
                let _ = child.wait();
                return Err("download cancelled".into());
            }
            match child.try_wait().map_err(|e| format!("{e}"))? {
                Some(status) => {
                    let raw_hdr = fs::read_to_string(&hdr_path).unwrap_or_default();
                    let headers = parse_final_http_headers(&raw_hdr);
                    if let Some(code) = headers.status.filter(|c| matches!(c, 301 | 302 | 303 | 307 | 308)) {
                        let _ = fs::remove_file(zip);
                        if !status.success() {
                            return Err(format!("download curl failed on redirect ({code})"));
                        }
                        if hop >= MAX_REDIRECTS {
                            return Err(format!("download too many redirects ({code})"));
                        }
                        let loc = headers.location.ok_or_else(|| "redirect without location".to_string())?;
                        let next = resolve_redirect_url(&current, &loc)?;
                        if !is_allowed_http_url(&next, allow_local) {
                            return Err("download: disallowed redirect host".into());
                        }
                        current = next;
                        break;
                    }
                    let is_local_file = cfg!(test) && current.starts_with("file://");
                    if !status.success() || (!is_local_file && headers.status != Some(200)) {
                        return Err(format!("download failed ({})", headers.status.unwrap_or(0)));
                    }
                    let final_bytes = fs::metadata(zip).map(|m| m.len()).unwrap_or(total);
                    if final_bytes > MAX_ASSET_BYTES {
                        let _ = fs::remove_file(zip);
                        return Err("download too large".into());
                    }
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
                    let downloaded = fs::metadata(zip).map(|m| m.len()).unwrap_or(0);
                    if downloaded > MAX_ASSET_BYTES {
                        let _ = child.kill();
                        let _ = child.wait();
                        let _ = fs::remove_file(zip);
                        return Err("download too large".into());
                    }
                    let percent = downloaded.min(total).saturating_mul(100).checked_div(total).unwrap_or(0).min(99) as u8;
                    let elapsed_ms = start.elapsed().as_millis() as u64;
                    let speed = if elapsed_ms >= 250 {
                        downloaded.saturating_mul(1000).checked_div(elapsed_ms).unwrap_or(0)
                    } else {
                        0
                    };
                    let eta_seconds = total.saturating_sub(downloaded).checked_div(speed).filter(|_| total > downloaded);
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
    Err("download: too many redirects".into())
}

/// 새 판이 있으면 받아서 확인까지(`cache` 아래). 새 판이 없으면 Ok(None). 실패는 Err(앱 동작에는 영향 없음).
pub fn check_and_stage(feed_url: &str, current_version: &str, current_app: &Path, cache: &Path) -> Result<Option<Staged>, String> {
    let feed = fetch_feed(feed_url)?;
    if !is_newer(&feed.version, current_version) {
        return Ok(None);
    }
    stage(&feed, current_app, cache).map(Some)
}

/// 목록 하나를 받아 확인까지(시험이 file:// 목록으로 부른다).
pub fn stage(feed: &Feed, current_app: &Path, cache: &Path) -> Result<Staged, String> {
    stage_with_progress(feed, current_app, cache, |_| {}, || {})
}

/// 다운로드 진행률과 검증 전환 콜백을 받으며 스테이징한다.
pub fn stage_with_progress(
    feed: &Feed,
    current_app: &Path,
    cache: &Path,
    on_progress: impl FnMut(DownloadProgress),
    on_verifying: impl FnOnce(),
) -> Result<Staged, String> {
    stage_with_progress_cancellable(feed, current_app, cache, &|| true, on_progress, on_verifying)
}

/// 취소 토큰·Info.plist 실제 번들 ID 및 실제 번들 버전 검증을 포함한 스테이징.
pub fn stage_with_progress_cancellable(
    feed: &Feed,
    current_app: &Path,
    cache: &Path,
    cancel: &dyn Fn() -> bool,
    mut on_progress: impl FnMut(DownloadProgress),
    on_verifying: impl FnOnce(),
) -> Result<Staged, String> {
    if !cancel() {
        return Err("stage cancelled".into());
    }
    let requirement = designated_requirement(current_app)?;
    let (cur_bundle_id, cur_bundle_ver) = read_bundle_info(current_app)?;
    let allow_local = feed.url.starts_with("http://127.0.0.1:") || feed.url.starts_with("http://localhost:");
    let dir = cache.join(format!("update-{}", feed.version.replace(['/', '\\', '.'], "_")));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;

    let cleanup = || {
        let _ = fs::remove_dir_all(&dir);
    };

    let zip = dir.join("update.zip");
    if let Err(e) = download_with_progress(&feed.url, &zip, feed.size_bytes, allow_local, cancel, &mut on_progress) {
        cleanup();
        return Err(e);
    }
    if !cancel() {
        cleanup();
        return Err("stage cancelled".into());
    }
    on_verifying();
    let got = match sha256_of(&zip) {
        Ok(h) => h,
        Err(e) => {
            cleanup();
            return Err(e);
        }
    };
    if got != feed.sha256.to_ascii_lowercase() {
        cleanup();
        return Err("sha256 mismatch".into());
    }
    let out = dir.join("unpacked");
    if let Err(e) = run(Command::new("/usr/bin/ditto").args(["-x", "-k"]).arg(&zip).arg(&out)) {
        cleanup();
        return Err(e);
    }
    let app = match fs::read_dir(&out)
        .map_err(|e| e.to_string())
        .and_then(|rd| rd.filter_map(Result::ok).map(|e| e.path()).find(|p| p.extension().is_some_and(|x| x == "app")).ok_or_else(|| "no .app in update".to_string()))
    {
        Ok(p) => p,
        Err(e) => {
            cleanup();
            return Err(e);
        }
    };

    let (staged_bundle_id, staged_ver) = match read_bundle_info(&app) {
        Ok(info) => info,
        Err(e) => {
            cleanup();
            return Err(e);
        }
    };
    if staged_bundle_id != cur_bundle_id {
        cleanup();
        return Err("bundle identifier mismatch".into());
    }
    if !same_version(&staged_ver, &feed.version) {
        cleanup();
        return Err("bundle version does not match feed version".into());
    }
    if !is_newer(&staged_ver, &cur_bundle_ver) {
        cleanup();
        return Err("bundle version is not newer than current app".into());
    }
    if let Err(e) = verify_same_signer(&app, &requirement) {
        cleanup();
        return Err(format!("signature: {e}"));
    }
    if !cancel() {
        cleanup();
        return Err("stage cancelled".into());
    }
    let (highlights, changes) = feed.notes.split();
    log::info!("event=transfer_finished platform=mac outcome=ready");
    Ok(Staged {
        version: staged_ver,
        highlights,
        changes,
        app,
    })
}

/// 준비된 새 판으로 바꾸고 다시 연다. 성공하면 부른 쪽이 곧바로 앱을 끝내야 한다(셸이 1초 뒤 새 앱을 연다).
/// 같은 볼륨 `.new-<pid>`를 복사한 직후 서명·번들 ID·버전을 직접 재검증한 뒤에만 교체하며, `.old-to-<ver>-<pid>`는 목표 버전으로 정상 기동한 뒤에만 지운다(`B-18`).
pub fn install(staged: &Staged, current_app: &Path) -> Result<(), String> {
    let requirement = designated_requirement(current_app)?;
    let (cur_bundle_id, cur_bundle_ver) = read_bundle_info(current_app)?;
    let parent = current_app.parent().ok_or("no parent")?;
    let name = current_app.file_name().and_then(|n| n.to_str()).unwrap_or("app");
    let pid = std::process::id();
    let clean_target_ver = staged
        .version
        .trim()
        .trim_start_matches(['v', 'V'])
        .replace(['.', '/', '\\', '-'], "_");
    let new_stage = parent.join(format!(".{name}.new-{pid}"));
    let old_backup = parent.join(format!(".{name}.old-to-{clean_target_ver}-{pid}"));
    let _ = fs::remove_dir_all(&new_stage);

    if let Err(e) = run(Command::new("/usr/bin/ditto").arg(&staged.app).arg(&new_stage)) {
        let _ = fs::remove_dir_all(&new_stage);
        return Err(format!("copy new: {e}"));
    }
    let (new_bundle_id, new_ver) = match read_bundle_info(&new_stage) {
        Ok(v) => v,
        Err(e) => {
            let _ = fs::remove_dir_all(&new_stage);
            return Err(format!("verify new info: {e}"));
        }
    };
    if new_bundle_id != cur_bundle_id {
        let _ = fs::remove_dir_all(&new_stage);
        return Err("new bundle identifier mismatch".into());
    }
    if !same_version(&new_ver, &staged.version) || !is_newer(&new_ver, &cur_bundle_ver) {
        let _ = fs::remove_dir_all(&new_stage);
        return Err("new bundle version mismatch".into());
    }
    if let Err(e) = verify_same_signer(&new_stage, &requirement) {
        let _ = fs::remove_dir_all(&new_stage);
        return Err(format!("new signature: {e}"));
    }
    swap_bundle_with_backup(current_app, &new_stage, &old_backup)?;
    let script = format!("sleep 1 && /usr/bin/open {app}", app = shell_quote(current_app));
    if let Err(e) = Command::new("/bin/sh").args(["-c", &script]).spawn() {
        let _ = fs::remove_dir_all(current_app);
        let _ = fs::rename(&old_backup, current_app);
        return Err(format!("launch relaunch: {e}"));
    }
    log::info!("event=apply_prepared platform=mac outcome=ok");
    Ok(())
}

fn swap_bundle_with_backup(current_app: &Path, new_stage: &Path, old_backup: &Path) -> Result<(), String> {
    let _ = fs::remove_dir_all(old_backup);
    if let Err(e) = fs::rename(current_app, old_backup) {
        let _ = fs::remove_dir_all(new_stage);
        return Err(format!("move old: {e}"));
    }
    if let Err(e) = fs::rename(new_stage, current_app) {
        let _ = fs::rename(old_backup, current_app);
        let _ = fs::remove_dir_all(new_stage);
        return Err(format!("activate new: {e}"));
    }
    Ok(())
}

fn shell_quote(p: &Path) -> String {
    format!("'{}'", p.to_string_lossy().replace('\'', r"'\''"))
}

// ───────────────────────── 계량(데이터 요금) 연결 판정 ─────────────────────────

/// 지금 경로가 고비용(휴대폰 테더링·셀룰러)이거나 저데이터 모드면 계량 연결로 본다.
pub fn path_is_metered(expensive: bool, constrained: bool) -> bool {
    expensive || constrained
}

#[link(name = "Network", kind = "framework")]
extern "C" {
    fn nw_path_monitor_create() -> *mut std::ffi::c_void;
    fn nw_path_monitor_set_queue(monitor: *mut std::ffi::c_void, queue: *mut std::ffi::c_void);
    fn nw_path_monitor_set_update_handler(monitor: *mut std::ffi::c_void, handler: &block2::Block<dyn Fn(*mut std::ffi::c_void)>);
    fn nw_path_monitor_start(monitor: *mut std::ffi::c_void);
    fn nw_path_monitor_cancel(monitor: *mut std::ffi::c_void);
    fn nw_path_is_expensive(path: *mut std::ffi::c_void) -> bool;
    fn nw_path_is_constrained(path: *mut std::ffi::c_void) -> bool;
    fn nw_release(obj: *mut std::ffi::c_void);
}

extern "C" {
    fn dispatch_get_global_queue(identifier: isize, flags: usize) -> *mut std::ffi::c_void;
}

/// 경로 감시는 비동기 콜백이라 첫 갱신 하나만 짧게 기다린다. 늦거나 실패하면 계량 아님으로 본다.
const PATH_PROBE_WAIT: Duration = Duration::from_millis(800);
/// `QOS_CLASS_UTILITY`
const QOS_CLASS_UTILITY: isize = 0x11;

/// 지금 기본 네트워크 경로가 계량 연결인지(Network.framework의 고비용·저데이터 모드 표시).
/// 경로 감시가 첫 갱신을 시간 안에 주지 않거나 만들 수 없으면 `false`(계량 아님) — 미리 받지 않아도
/// 사용자가 [업데이트]를 누를 때 받는 지금 흐름은 그대로다. 서비스 잠금 밖 뒤 스레드에서 부른다.
pub fn is_metered_connection() -> bool {
    let (tx, rx) = std::sync::mpsc::channel::<bool>();
    let handler = block2::RcBlock::new(move |path: *mut std::ffi::c_void| {
        if path.is_null() {
            return;
        }
        // SAFETY: 처리기가 불리는 동안 `path`는 유효한 `nw_path_t`다. 읽기만 한다.
        let metered = unsafe { path_is_metered(nw_path_is_expensive(path), nw_path_is_constrained(path)) };
        let _ = tx.send(metered);
    });
    // SAFETY: Network.framework C API. 감시기는 처리기를 복사해 붙잡고, 취소·해제 뒤에는 더 부르지 않는다.
    unsafe {
        let monitor = nw_path_monitor_create();
        if monitor.is_null() {
            return false;
        }
        nw_path_monitor_set_queue(monitor, dispatch_get_global_queue(QOS_CLASS_UTILITY, 0));
        nw_path_monitor_set_update_handler(monitor, &handler);
        nw_path_monitor_start(monitor);
        let metered = rx.recv_timeout(PATH_PROBE_WAIT).unwrap_or(false);
        nw_path_monitor_cancel(monitor);
        nw_release(monitor);
        metered
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 고비용이나_저데이터_모드_경로는_계량이다() {
        assert!(!path_is_metered(false, false));
        assert!(path_is_metered(true, false));
        assert!(path_is_metered(false, true));
        assert!(path_is_metered(true, true));
    }

    #[test]
    fn 계량_판정은_멈추지_않고_돌아온다() {
        let started = Instant::now();
        let _ = is_metered_connection();
        assert!(started.elapsed() < Duration::from_secs(5), "path probe hung: {:?}", started.elapsed());
    }

    #[test]
    fn 회귀_설치한_판까지의_캐시만_지운다() {
        use std::os::unix::fs::symlink;
        let root = std::env::temp_dir().join(format!("shookshok-prune-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir(&root).unwrap();
        let cache = root.join("cache");
        prune_installed_updates(&cache, "0.10.0").unwrap();
        for name in ["update-0_9_2", "update-0_10_0", "update-0_11_0", "update-unknown", "update-0_9_0-extra", "other"] {
            fs::create_dir_all(cache.join(name)).unwrap();
            fs::write(cache.join(name).join("update.zip"), b"zip").unwrap();
        }
        fs::write(cache.join("update-0_1_0"), b"file").unwrap();
        symlink(cache.join("other"), cache.join("update-0_2_0")).unwrap();
        prune_installed_updates(&cache, "0.10.0").unwrap();
        let old_removed = !cache.join("update-0_9_2").exists() && !cache.join("update-0_10_0").exists();
        for name in ["update-0_11_0", "update-unknown", "update-0_9_0-extra", "other"] {
            assert_eq!(fs::read(cache.join(name).join("update.zip")).unwrap(), b"zip");
        }
        assert!(cache.join("update-0_2_0").is_symlink());
        assert!(cache.join("update-0_1_0").is_file());
        fs::remove_dir_all(root).unwrap();
        assert!(old_removed, "옛 판과 현재 판 캐시가 남았다");
    }

    #[test]
    fn 판_비교() {
        assert!(is_newer("0.2.0", "0.1.0"));
        assert!(is_newer("0.10.0", "0.9.3"));
        assert!(is_newer("v1.0.0", "0.99.99"));
        assert!(!is_newer("0.1.0", "0.1.0"));
        assert!(!is_newer("0.1.0", "0.2.0"));
        assert!(is_newer("0.2.1-beta", "0.2.0"));
        assert!(!is_newer("garbage", "0.1.0"));
        assert!(same_version("1.0.1", "v1.0.1.0"));
        assert!(!same_version("1.0.1", "1.0.2"));
    }

    #[test]
    fn 목록은_github_주소와_올바른_해시만() {
        let ok = r#"{"version":"0.2.0","notes":["a","b"],"url":"https://github.com/djqanrudgns12/screen-ink/releases/download/v0.2.0/Shookshok_0.2.0_aarch64.app.zip","sha256":"0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef"}"#;
        let f = parse_feed(ok).expect("feed");
        assert_eq!((f.version.as_str(), f.notes.split().0.len()), ("0.2.0", 2));
        assert!(parse_feed(&ok.replace("github.com/djqanrudgns12", "evil.example.com/x")).is_err(), "다른 곳 주소는 거절");
        assert!(parse_feed(&ok.replace("0123456789abcdef0123", "xyz")).is_err(), "해시 형식");
        assert!(parse_feed("{}").is_err());
    }

    #[test]
    fn 따옴표가_든_경로도_셸에서_안전() {
        assert_eq!(shell_quote(Path::new("/A/it's.app")), r"'/A/it'\''s.app'");
    }

    #[test]
    fn 다중_홉_헤더_덤프에서_최종_응답과_retry_after만_파싱한다() {
        let dump = concat!(
            "HTTP/1.1 200 Connection established\r\n\r\n",
            "HTTP/1.1 100 Continue\r\n\r\n",
            "HTTP/2 302\r\nlocation: https://objects.githubusercontent.com/file\r\n\r\n",
            "HTTP/2 429\r\nretry-after: 120\r\ndate: Mon, 01 Dec 2026 00:00:00 GMT\r\n\r\n",
        );
        let parsed = parse_final_http_headers(dump);
        assert_eq!(parsed.status, Some(429));
        assert_eq!(parsed.retry_after.as_deref(), Some("120"));
        assert_eq!(parsed.date.as_deref(), Some("Mon, 01 Dec 2026 00:00:00 GMT"));
        assert_eq!(parsed.location, None);
    }

    #[test]
    fn 로컬_http_서버로_429_302차단_256kb초과_취소와_정리를_검증한다() {
        use std::io::{Read as _, Write as _};
        use std::net::TcpListener;
        use std::sync::atomic::{AtomicBool, Ordering as AtOrd};
        use std::sync::Arc;

        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let ok_json = format!(
            r#"{{"version":"1.2.0","url":"http://{addr}/app.zip","sha256":"0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef"}}"#
        );
        let oversized = vec![b'x'; MAX_FEED_BYTES + 1024];

        let server = std::thread::spawn(move || {
            for _ in 0..7 {
                let Ok((mut stream, _)) = listener.accept() else { break };
                let mut req = [0u8; 2048];
                let n = stream.read(&mut req).unwrap_or(0);
                let first = String::from_utf8_lossy(&req[..n]).lines().next().unwrap_or("").to_string();
                let (status, hdr, body): (&str, String, Vec<u8>) = if first.contains("/429") {
                    ("429 Too Many Requests", "Retry-After: 90\r\n".into(), b"busy".to_vec())
                } else if first.contains("/500-ra") {
                    ("500 Internal Server Error", "Retry-After: 33\r\n".into(), b"err".to_vec())
                } else if first.contains("/204") {
                    ("204 No Content", String::new(), b"".to_vec())
                } else if first.contains("/redir-ok") {
                    ("302 Found", format!("Location: http://{addr}/ok\r\n"), b"".to_vec())
                } else if first.contains("/redir-evil") {
                    ("302 Found", "Location: https://evil.example.com/feed.json\r\n".into(), b"".to_vec())
                } else if first.contains("/too-big") {
                    ("200 OK", String::new(), oversized.clone())
                } else {
                    ("200 OK", String::new(), ok_json.as_bytes().to_vec())
                };
                let resp = format!("HTTP/1.1 {status}\r\n{hdr}Content-Length: {}\r\nConnection: close\r\n\r\n", body.len());
                let _ = stream.write_all(resp.as_bytes());
                if !body.is_empty() {
                    let _ = stream.write_all(&body);
                }
            }
        });

        // 1. 429 + Retry-After 구조화 반환
        let err_429 = fetch_feed_v2(&format!("http://{addr}/429"), true, &|| true).unwrap_err();
        assert!(matches!(err_429, MacCheckError::RateLimited { status: 429, retry_after: Some(ref r), .. } if r == "90"));

        // 1-1. 500 + Retry-After도 RateLimited로 분류
        let err_500 = fetch_feed_v2(&format!("http://{addr}/500-ra"), true, &|| true).unwrap_err();
        assert!(matches!(err_500, MacCheckError::RateLimited { status: 500, retry_after: Some(ref r), .. } if r == "33"));

        // 1-2. 204 No Content 등 200 외 응답 거부
        let err_204 = fetch_feed_v2(&format!("http://{addr}/204"), true, &|| true).unwrap_err();
        assert!(matches!(err_204, MacCheckError::Transport { status: Some(204), .. }));

        // 2. 허용된 localhost 302 리디렉션 -> 성공
        let f_ok = fetch_feed_v2(&format!("http://{addr}/redir-ok"), true, &|| true).unwrap();
        assert_eq!(f_ok.version, "1.2.0");

        // 3. 비허용 외부 호스트 302 리디렉션 -> 차단
        let err_evil = fetch_feed_v2(&format!("http://{addr}/redir-evil"), true, &|| true).unwrap_err();
        assert!(matches!(err_evil, MacCheckError::InvalidFeed(_)));

        // 4. 256 KiB 초과 -> 차단
        let err_big = fetch_feed_v2(&format!("http://{addr}/too-big"), true, &|| true).unwrap_err();
        assert!(matches!(err_big, MacCheckError::InvalidFeed(_)));

        // 5. 취소된 다운로드 -> 즉시 오류
        let cancel = Arc::new(AtomicBool::new(true));
        let root_cancel = next_temp_path("shookshok-mac-cancel", "");
        fs::create_dir_all(&root_cancel).unwrap();
        let zip_out = root_cancel.join("cancel.zip");
        let err_c = download_with_progress(&format!("http://{addr}/ok"), &zip_out, None, true, &|| !cancel.load(AtOrd::SeqCst), &mut |_| {});
        let _ = fs::remove_dir_all(&root_cancel);
        assert!(err_c.is_err());

        let _ = server.join();
    }

    #[test]
    fn mac_조건부_304_ttl_만료_및_무헤더_502_캡티브_html을_검증한다() {
        use std::io::{Read as _, Write as _};
        use std::net::TcpListener;

        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let ok_json = format!(
            r#"{{"version":"1.3.0","url":"http://{addr}/app.zip","sha256":"0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef"}}"#
        );
        let server = std::thread::spawn(move || {
            for idx in 0..5 {
                let Ok((mut stream, _)) = listener.accept() else { break };
                let mut req = [0u8; 2048];
                let n = stream.read(&mut req).unwrap_or(0);
                let first = String::from_utf8_lossy(&req[..n]).lines().next().unwrap_or("").to_string();
                let (status, hdr, body): (&str, &str, Vec<u8>) = if first.contains("/502") {
                    ("502 Bad Gateway", "", b"bad gateway".to_vec())
                } else if first.contains("/portal") {
                    ("200 OK", "Content-Type: text/html\r\n", b"<html>login</html>".to_vec())
                } else if idx == 1 {
                    ("304 Not Modified", "ETag: \"mac-e1\"\r\n", Vec::new())
                } else {
                    ("200 OK", "ETag: \"mac-e1\"\r\n", ok_json.as_bytes().to_vec())
                };
                let resp = format!("HTTP/1.1 {status}\r\n{hdr}Content-Length: {}\r\nConnection: close\r\n\r\n", body.len());
                let _ = stream.write_all(resp.as_bytes());
                if !body.is_empty() {
                    let _ = stream.write_all(&body);
                }
            }
        });

        let cache = MacFeedCache::new();
        let url = format!("http://{addr}/latest-mac.json");
        let r1 = check_metadata_v2_with_cache(&url, "1.0.0", true, true, &cache, &|| 1_000, &|| true).unwrap();
        assert!(matches!(r1, MacFeedReply::Fresh { offer: Some(ref f), http_status: 200 } if f.version == "1.3.0"));

        let r2 = check_metadata_v2_with_cache(&url, "1.0.0", true, true, &cache, &|| 1_100, &|| true).unwrap();
        assert!(matches!(r2, MacFeedReply::NotModified { offer: Some(ref f), http_status: 304 } if f.version == "1.3.0"));

        // TTL 만료 후에는 200 Fresh로 복구한다.
        let r3 = check_metadata_v2_with_cache(&url, "1.0.0", true, true, &cache, &|| 1_000 + MAC_FEED_CACHE_TTL_SECS + 10, &|| true).unwrap();
        assert!(matches!(r3, MacFeedReply::Fresh { offer: Some(_), http_status: 200 }));

        let err_502 = check_metadata_v2_with_cache(&format!("http://{addr}/502"), "1.0.0", true, false, &cache, &|| 2_000, &|| true).unwrap_err();
        assert!(matches!(err_502, MacCheckError::Transport { status: Some(502), .. }));

        let err_html = check_metadata_v2_with_cache(&format!("http://{addr}/portal"), "1.0.0", true, false, &cache, &|| 2_000, &|| true).unwrap_err();
        assert!(matches!(err_html, MacCheckError::Transport { status: None, .. }));

        let _ = server.join();
    }

    #[test]
    fn info_plist_번들_id와_실제_버전_불일치를_거절하고_old_정리를_수행한다() {
        let dir_path = next_temp_path("shookshok-mac-plist", "");
        let _ = fs::remove_dir_all(&dir_path);
        fs::create_dir_all(&dir_path).unwrap();
        struct DirGuard(PathBuf);
        impl Drop for DirGuard {
            fn drop(&mut self) {
                let _ = fs::remove_dir_all(&self.0);
            }
        }
        let _guard = DirGuard(dir_path.clone());
        let make_app = |name: &str, bundle_id: &str, ver: &str| -> PathBuf {
            let app = dir_path.join(name);
            let contents = app.join("Contents");
            let macos = contents.join("MacOS");
            fs::create_dir_all(&macos).unwrap();
            let bin = macos.join("Shookshok");
            fs::copy("/usr/bin/true", &bin).unwrap();
            let plist = format!(
                r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleIdentifier</key><string>{bundle_id}</string>
<key>CFBundleExecutable</key><string>Shookshok</string>
<key>CFBundleShortVersionString</key><string>{ver}</string>
<key>CFBundlePackageType</key><string>APPL</string>
</dict></plist>"#
            );
            fs::write(contents.join("Info.plist"), plist).unwrap();
            let req_arg = format!("=designated => identifier \"{bundle_id}\"");
            let sign = Command::new("/usr/bin/codesign")
                .args(["-f", "-s", "-", "--identifier", bundle_id, "-r", &req_arg])
                .arg(&app)
                .output()
                .unwrap();
            assert!(sign.status.success());
            app
        };

        let cur_app = make_app("Shookshok.app", "com.ssamuniverse.shookshok", "1.0.0");
        let bad_ver_app = make_app("StageBadVer.app", "com.ssamuniverse.shookshok", "1.0.0");
        let zip_bad_ver = dir_path.join("bad-ver.zip");
        // ditto로 Shookshok.app 이름으로 묶기 위해 임시 폴더 경유
        let stage_src = dir_path.join("src1");
        fs::create_dir_all(&stage_src).unwrap();
        run(Command::new("/usr/bin/ditto").arg(&bad_ver_app).arg(stage_src.join("Shookshok.app"))).unwrap();
        run(Command::new("/usr/bin/ditto").args(["-c", "-k", "--keepParent"]).arg(stage_src.join("Shookshok.app")).arg(&zip_bad_ver)).unwrap();

        let feed_mismatch = Feed {
            version: "1.0.1".into(),
            notes: FeedNotes::Empty,
            note_items: Vec::new(),
            note_items_en: Vec::new(),
            total_changes: None,
            release_date: None,
            size_bytes: None,
            release_url: None,
            url: format!("file://{}", zip_bad_ver.display()),
            sha256: sha256_of(&zip_bad_ver).unwrap(),
        };
        let cache = dir_path.join("cache");
        let err = stage(&feed_mismatch, &cur_app, &cache).unwrap_err();
        assert!(err.contains("version"), "expected version mismatch error, got {err}");
        assert!(!cache.join("update-1_0_1").exists(), "실패 시 스테이징 폴더가 남아서는 안 된다");

        // 번들 ID 불일치 거절 확인
        let bad_bid_app = make_app("StageBadId.app", "com.evil.fake", "1.0.1");
        let stage_src2 = dir_path.join("src2");
        fs::create_dir_all(&stage_src2).unwrap();
        run(Command::new("/usr/bin/ditto").arg(&bad_bid_app).arg(stage_src2.join("Shookshok.app"))).unwrap();
        let zip_bad_bid = dir_path.join("bad-bid.zip");
        run(Command::new("/usr/bin/ditto").args(["-c", "-k", "--keepParent"]).arg(stage_src2.join("Shookshok.app")).arg(&zip_bad_bid)).unwrap();
        let feed_bad_bid = Feed {
            version: "1.0.1".into(),
            notes: FeedNotes::Empty,
            note_items: Vec::new(),
            note_items_en: Vec::new(),
            total_changes: None,
            release_date: None,
            size_bytes: None,
            release_url: None,
            url: format!("file://{}", zip_bad_bid.display()),
            sha256: sha256_of(&zip_bad_bid).unwrap(),
        };
        let err_bid = stage(&feed_bad_bid, &cur_app, &cache).unwrap_err();
        assert!(err_bid.contains("identifier"), "expected bundle id mismatch, got {err_bid}");

        // install 직전 .new 재검증: 스테이징 후 Info.plist가 변조된 경우 기존 앱을 교체하지 않는다.
        let tampered_app = make_app("StageTampered.app", "com.ssamuniverse.shookshok", "1.0.1");
        fs::write(
            tampered_app.join("Contents").join("Info.plist"),
            r#"<?xml version="1.0" encoding="UTF-8"?><plist version="1.0"><dict><key>CFBundleIdentifier</key><string>com.evil.tampered</string><key>CFBundleShortVersionString</key><string>1.0.1</string></dict></plist>"#,
        )
        .unwrap();
        let staged_tampered = Staged {
            version: "1.0.1".into(),
            highlights: Vec::new(),
            changes: Vec::new(),
            app: tampered_app,
        };
        let err_inst = install(&staged_tampered, &cur_app).unwrap_err();
        assert!(err_inst.contains("identifier") || err_inst.contains("signature"), "expected install re-verify error, got {err_inst}");
        assert!(cur_app.exists(), "실패 시 기존 앱 번들은 그대로 보존돼야 한다");

        // prune_old_bundles가 현재 실행 버전과 일치하는 .old-to-<ver>-<pid>만 지우고 다른 버전 백업은 보존하는지 확인
        let old_matched = dir_path.join(".Shookshok.app.old-to-1_0_0-123");
        let old_other = dir_path.join(".Shookshok.app.old-to-1_0_2-456");
        let new_stub = dir_path.join(".Shookshok.app.new-123");
        fs::create_dir_all(&old_matched).unwrap();
        fs::create_dir_all(&old_other).unwrap();
        fs::create_dir_all(&new_stub).unwrap();
        prune_old_bundles(&cur_app, "1.0.0").unwrap();
        assert!(!old_matched.exists() && !new_stub.exists());
        assert!(old_other.exists(), "현재 버전과 다른 목표 백업은 보존돼야 한다");
    }

    #[test]
    fn 비ascii_해시에서도_offer_id가_패닉하지_않는다() {
        let feed = Feed {
            version: "1.0.1".into(),
            notes: FeedNotes::Empty,
            note_items: Vec::new(),
            note_items_en: Vec::new(),
            total_changes: None,
            release_date: None,
            size_bytes: None,
            release_url: None,
            url: "https://github.com/djqanrudgns12/screen-ink/releases/download/v1.0.1/Shookshok.zip".into(),
            sha256: "a가나다라마바사아자차카타".into(),
        };
        let id = feed.offer_id();
        assert_eq!(id, "mac:0:1.0.1:mac-zip:a가나다라마바사아자차카");
    }

    #[test]
    fn 기존_백업_폴더가_있어도_새_번들_교체가_성공한다() {
        let root = std::env::temp_dir().join(format!("shookshok-mac-swap-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let cur = root.join("Shookshok.app");
        let new_stage = root.join(".Shookshok.app.new-1");
        let old_backup = root.join(".Shookshok.app.old-to-1_0_1-1");
        fs::create_dir_all(&cur).unwrap();
        fs::create_dir_all(&new_stage).unwrap();
        fs::create_dir_all(&old_backup).unwrap();
        fs::write(cur.join("marker.txt"), b"old").unwrap();
        fs::write(new_stage.join("marker.txt"), b"new").unwrap();
        fs::write(old_backup.join("stale.txt"), b"stale").unwrap();

        swap_bundle_with_backup(&cur, &new_stage, &old_backup).unwrap();
        assert_eq!(fs::read(cur.join("marker.txt")).unwrap(), b"new");
        assert_eq!(fs::read(old_backup.join("marker.txt")).unwrap(), b"old");
        assert!(!old_backup.join("stale.txt").exists());
        assert!(!new_stage.exists());
        let _ = fs::remove_dir_all(&root);
    }
}
