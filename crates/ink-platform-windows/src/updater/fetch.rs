//! 인프로세스 HTTPS 스트리밍 다운로드(`reqwest` + `native-tls` + `system-proxy`).
//! 조직망의 GPO 루트 인증서 및 시스템 프록시를 따르고, 리디렉션·크기 상한·취소를 직접 통제한다.
//! 재시도 대기는 호출자(스케줄러)가 `Retry-After`와 단조 마감을 기준으로 제어하며, 여기서는 절대 `sleep`하지 않는다.
use super::feed::{DownloadProgress, MAX_ASSET_BYTES, MAX_FEED_BYTES};
use reqwest::blocking::Client;
use reqwest::header::{HeaderValue, CACHE_CONTROL, CONTENT_TYPE, DATE, ETAG, IF_NONE_MATCH, RETRY_AFTER};
use reqwest::{redirect::Policy, StatusCode, Url};
use sha2::{Digest, Sha256};
use std::fmt;
use std::fs::File;
use std::io::{BufWriter, Read, Write};
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const ALLOWED_HTTPS_HOSTS: &[&str] = &[
    "github.com",
    "objects.githubusercontent.com",
    "release-assets.githubusercontent.com",
    "github-releases.githubusercontent.com",
];

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FetchSmallOutcome {
    NotModified {
        etag: Option<String>,
        resolved_tag: Option<String>,
    },
    Modified {
        body: Vec<u8>,
        etag: Option<String>,
        final_url: Url,
        resolved_tag: Option<String>,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FetchError {
    RateLimited {
        status: u16,
        retry_after: Option<String>,
        date: Option<String>,
    },
    HttpStatus(u16),
    Transport(String),
    InvalidUrl(String),
    DisallowedHost,
    TooLarge,
    Cancelled,
}

impl fmt::Display for FetchError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            FetchError::RateLimited { status, .. } => write!(f, "서버 혼잡 응답 (HTTP {status})"),
            FetchError::HttpStatus(code) => write!(f, "업데이트 목록 응답 오류 (HTTP {code})"),
            FetchError::Transport(msg) => write!(f, "업데이트 확인 연결 실패: {msg}"),
            FetchError::InvalidUrl(msg) => write!(f, "잘못된 업데이트 주소: {msg}"),
            FetchError::DisallowedHost => write!(f, "허용되지 않은 업데이트 호스트예요"),
            FetchError::TooLarge => write!(f, "업데이트 응답이 허용 크기(256 KB)를 넘었어요"),
            FetchError::Cancelled => write!(f, "업데이트 확인·내려받기가 취소됐어요"),
        }
    }
}

pub fn is_allowed_url(url: &Url, allow_local: bool) -> bool {
    if allow_local && url.scheme() == "http" {
        return matches!(url.host_str(), Some("127.0.0.1" | "localhost"));
    }
    if url.scheme() != "https" {
        return false;
    }
    let Some(host) = url.host_str() else { return false };
    ALLOWED_HTTPS_HOSTS.iter().any(|allowed| host.eq_ignore_ascii_case(allowed))
}

/// GitHub 릴리스 리디렉션 URL에서 `/releases/download/<tag>/` 또는 `/releases/tag/<tag>`의 `<tag>`를 추출한다.
pub fn extract_github_release_tag(url: &Url) -> Option<String> {
    if url.scheme() != "https" {
        return None;
    }
    let host = url.host_str()?;
    if !host.eq_ignore_ascii_case("github.com") {
        return None;
    }
    let segs: Vec<&str> = url.path_segments()?.collect();
    // /djqanrudgns12/screen-ink/releases/download/<tag>/<file>
    if segs.len() >= 6 && segs[2] == "releases" && segs[3] == "download" {
        let tag = segs[4].trim();
        if !tag.is_empty() && !tag.contains("..") {
            return Some(tag.to_string());
        }
    }
    // /djqanrudgns12/screen-ink/releases/tag/<tag>
    if segs.len() >= 5 && segs[2] == "releases" && segs[3] == "tag" {
        let tag = segs[4].trim();
        if !tag.is_empty() && !tag.contains("..") {
            return Some(tag.to_string());
        }
    }
    None
}

/// 논리 확인 1회 동안 `.json`과 `.minisig`가 공유할 `reqwest::blocking::Client`를 만든다.
/// OS 최신 프록시 설정 반영을 위해 논리 확인마다 새로 생성한다.
pub fn build_client(allow_local: bool, timeout: Duration, tag_slot: Option<Arc<Mutex<Option<String>>>>) -> Result<Client, FetchError> {
    let policy = Policy::custom(move |attempt| {
        if attempt.previous().len() >= 5 {
            return attempt.error("리디렉션 횟수가 너무 많아요");
        }
        if !is_allowed_url(attempt.url(), allow_local) {
            return attempt.error("허용되지 않은 업데이트 다운로드 호스트로의 이동을 차단했어요");
        }
        if let Some(slot) = &tag_slot {
            if let Some(tag) = extract_github_release_tag(attempt.url()) {
                if let Ok(mut guard) = slot.lock() {
                    *guard = Some(tag);
                }
            }
        }
        attempt.follow()
    });
    Client::builder()
        .connect_timeout(Duration::from_secs(8))
        .timeout(timeout)
        .tcp_keepalive(Some(Duration::from_secs(15)))
        .redirect(policy)
        .user_agent("Shookshok-Updater")
        .build()
        .map_err(|e| FetchError::Transport(format!("초기화 실패: {e}")))
}

fn looks_like_captive_html(content_type: Option<&str>, body: &[u8]) -> bool {
    if content_type.is_some_and(|ct| ct.to_ascii_lowercase().contains("text/html")) {
        return true;
    }
    let sample_len = body.len().min(256);
    if let Ok(text) = std::str::from_utf8(&body[..sample_len]) {
        let lower = text.trim_start().to_ascii_lowercase();
        return lower.starts_with("<!doctype") || lower.starts_with("<html");
    }
    false
}

/// 공유 클라이언트와 선택적 `If-None-Match`로 작은 메타데이터(최대 256 KiB)를 요청한다.
/// 내부 `sleep`·자동 재시도를 수행하지 않고, 304/429/5xx를 구조화된 값으로 그대로 돌려준다.
pub fn fetch_small_with_client(
    client: &Client,
    url: &Url,
    allow_local: bool,
    if_none_match: Option<&str>,
    tag_slot: &Arc<Mutex<Option<String>>>,
) -> Result<FetchSmallOutcome, FetchError> {
    if !is_allowed_url(url, allow_local) {
        return Err(FetchError::DisallowedHost);
    }
    if let Ok(mut guard) = tag_slot.lock() {
        *guard = extract_github_release_tag(url);
    }
    let mut req = client.get(url.clone()).header(CACHE_CONTROL, HeaderValue::from_static("no-cache"));
    if let Some(etag) = if_none_match {
        if let Ok(val) = HeaderValue::from_str(etag) {
            req = req.header(IF_NONE_MATCH, val);
        }
    }
    let resp = req.send().map_err(|e| FetchError::Transport(e.to_string()))?;
    let status = resp.status();
    let etag = resp
        .headers()
        .get(ETAG)
        .and_then(|v| v.to_str().ok())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    let resolved_tag = tag_slot
        .lock()
        .ok()
        .and_then(|g| g.clone())
        .or_else(|| extract_github_release_tag(resp.url()));

    if status == StatusCode::NOT_MODIFIED {
        return Ok(FetchSmallOutcome::NotModified { etag, resolved_tag });
    }
    let retry_after = resp.headers().get(RETRY_AFTER).and_then(|v| v.to_str().ok()).map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
    let date = resp.headers().get(DATE).and_then(|v| v.to_str().ok()).map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
    let rate_limit_remaining_zero = resp
        .headers()
        .get("x-ratelimit-remaining")
        .and_then(|v| v.to_str().ok())
        .is_some_and(|s| s.trim() == "0");
    let content_type = resp.headers().get(CONTENT_TYPE).and_then(|v| v.to_str().ok()).map(|s| s.to_string());
    if matches!(status, StatusCode::TOO_MANY_REQUESTS | StatusCode::SERVICE_UNAVAILABLE)
        || (status == StatusCode::FORBIDDEN && (retry_after.is_some() || rate_limit_remaining_zero))
        || (status.is_server_error() && retry_after.is_some())
    {
        return Err(FetchError::RateLimited {
            status: status.as_u16(),
            retry_after,
            date,
        });
    }
    if !status.is_success() {
        return Err(FetchError::HttpStatus(status.as_u16()));
    }
    if let Some(len) = resp.content_length() {
        if len > MAX_FEED_BYTES as u64 {
            return Err(FetchError::TooLarge);
        }
    }
    let final_url = resp.url().clone();
    let mut buf = Vec::new();
    let mut limited = resp.take((MAX_FEED_BYTES + 1) as u64);
    limited.read_to_end(&mut buf).map_err(|e| FetchError::Transport(e.to_string()))?;
    if buf.len() > MAX_FEED_BYTES {
        return Err(FetchError::TooLarge);
    }
    if looks_like_captive_html(content_type.as_deref(), &buf) {
        return Err(FetchError::Transport("captive portal html response".into()));
    }
    Ok(FetchSmallOutcome::Modified {
        body: buf,
        etag,
        final_url,
        resolved_tag,
    })
}

/// 피드 JSON / `.minisig` 같은 작은 메타데이터를 최대 256 KiB까지 단발 GET으로 내려받는다.
pub fn fetch_small(url_str: &str, allow_local: bool) -> Result<Vec<u8>, FetchError> {
    let parsed = Url::parse(url_str).map_err(|e| FetchError::InvalidUrl(e.to_string()))?;
    let tag_slot = Arc::new(Mutex::new(None));
    let client = build_client(allow_local, Duration::from_secs(30), Some(tag_slot.clone()))?;
    match fetch_small_with_client(&client, &parsed, allow_local, None, &tag_slot)? {
        FetchSmallOutcome::Modified { body, .. } => Ok(body),
        FetchSmallOutcome::NotModified { .. } => Err(FetchError::HttpStatus(304)),
    }
}

/// 대용량 설치본/포터블 ZIP을 임시 파일로 스트리밍 수신하면서 SHA-256·크기 상한·취소를 처리한다.
/// HTTP 수신은 전용 리더 스레드가 담당하고, 호출 스레드는 150ms 주기로 취소 토큰을 확인해 대기 중에도 즉시 중단한다.
pub fn download_stream(
    url_str: &str,
    dest: &Path,
    expected_size: u64,
    allow_local: bool,
    enabled: &dyn Fn() -> bool,
    on_progress: &mut dyn FnMut(DownloadProgress),
) -> Result<(u64, String), FetchError> {
    use std::sync::mpsc::{self, RecvTimeoutError};

    enum StreamMsg {
        Header { total_hint: u64 },
        Chunk(Vec<u8>),
        Eof,
        Err(FetchError),
    }

    if !enabled() {
        return Err(FetchError::Cancelled);
    }
    let parsed = Url::parse(url_str).map_err(|e| FetchError::InvalidUrl(e.to_string()))?;
    if !is_allowed_url(&parsed, allow_local) {
        return Err(FetchError::DisallowedHost);
    }
    let client = build_client(allow_local, Duration::from_secs(600), None)?;
    let (tx, rx) = mpsc::sync_channel::<StreamMsg>(4);
    let cancelled_flag = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let cancel_reader = cancelled_flag.clone();

    if std::thread::Builder::new()
        .name("ink-win-dl-stream".into())
        .spawn(move || {
            let mut resp = match client
                .get(parsed)
                .header(CACHE_CONTROL, HeaderValue::from_static("no-cache"))
                .send()
            {
                Ok(r) => r,
                Err(e) => {
                    let _ = tx.send(StreamMsg::Err(FetchError::Transport(e.to_string())));
                    return;
                }
            };
            if cancel_reader.load(std::sync::atomic::Ordering::Acquire) {
                return;
            }
            let status = resp.status();
            let retry_after = resp
                .headers()
                .get(RETRY_AFTER)
                .and_then(|v| v.to_str().ok())
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty());
            let date = resp
                .headers()
                .get(DATE)
                .and_then(|v| v.to_str().ok())
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty());
            if matches!(
                status,
                StatusCode::TOO_MANY_REQUESTS | StatusCode::SERVICE_UNAVAILABLE | StatusCode::BAD_GATEWAY | StatusCode::GATEWAY_TIMEOUT
            ) || (status.is_server_error() && retry_after.is_some())
            {
                let _ = tx.send(StreamMsg::Err(FetchError::RateLimited {
                    status: status.as_u16(),
                    retry_after,
                    date,
                }));
                return;
            }
            if !status.is_success() {
                let _ = tx.send(StreamMsg::Err(FetchError::HttpStatus(status.as_u16())));
                return;
            }
            let total_hint = resp.content_length().unwrap_or(expected_size);
            if total_hint > MAX_ASSET_BYTES || (expected_size > 0 && total_hint != expected_size) {
                let _ = tx.send(StreamMsg::Err(FetchError::InvalidUrl(
                    "서버가 안내한 파일 크기가 피드 정보와 달라요".into(),
                )));
                return;
            }
            if tx.send(StreamMsg::Header { total_hint }).is_err() {
                return;
            }
            let mut buf = [0u8; 32 * 1024];
            loop {
                if cancel_reader.load(std::sync::atomic::Ordering::Acquire) {
                    return;
                }
                match resp.read(&mut buf) {
                    Ok(0) => {
                        let _ = tx.send(StreamMsg::Eof);
                        return;
                    }
                    Ok(n) => {
                        if cancel_reader.load(std::sync::atomic::Ordering::Acquire) {
                            return;
                        }
                        if tx.send(StreamMsg::Chunk(buf[..n].to_vec())).is_err() {
                            return;
                        }
                    }
                    Err(e) => {
                        let _ = tx.send(StreamMsg::Err(FetchError::Transport(format!("수신 오류: {e}"))));
                        return;
                    }
                }
            }
        })
        .is_err()
    {
        return Err(FetchError::Transport("다운로드 스레드를 시작하지 못했어요".into()));
    }

    let total_hint = loop {
        if !enabled() {
            cancelled_flag.store(true, std::sync::atomic::Ordering::Release);
            drop(rx);
            return Err(FetchError::Cancelled);
        }
        match rx.recv_timeout(Duration::from_millis(150)) {
            Ok(StreamMsg::Header { total_hint }) => break total_hint,
            Ok(StreamMsg::Err(e)) => return Err(e),
            Ok(StreamMsg::Eof) => break expected_size,
            Ok(StreamMsg::Chunk(_)) => {
                return Err(FetchError::Transport("응답 헤더 전에 본문이 도착했어요".into()));
            }
            Err(RecvTimeoutError::Timeout) => continue,
            Err(RecvTimeoutError::Disconnected) => {
                return Err(FetchError::Transport("수신 연결이 예기치 않게 끊겼어요".into()));
            }
        }
    };

    let file = File::create(dest).map_err(|e| FetchError::Transport(format!("임시 파일 생성 실패: {e}")))?;
    let mut writer = BufWriter::with_capacity(64 * 1024, file);
    let mut hasher = Sha256::new();
    let mut downloaded: u64 = 0;
    let total = if expected_size > 0 { expected_size } else { total_hint };
    let start = Instant::now();
    let mut last_percent: Option<u8> = None;
    let mut last_emit = Instant::now();

    loop {
        if !enabled() {
            cancelled_flag.store(true, std::sync::atomic::Ordering::Release);
            drop(rx);
            return Err(FetchError::Cancelled);
        }
        match rx.recv_timeout(Duration::from_millis(150)) {
            Ok(StreamMsg::Chunk(chunk)) => {
                if !enabled() {
                    cancelled_flag.store(true, std::sync::atomic::Ordering::Release);
                    drop(rx);
                    return Err(FetchError::Cancelled);
                }
                downloaded = downloaded.saturating_add(chunk.len() as u64);
                if downloaded > MAX_ASSET_BYTES || (expected_size > 0 && downloaded > expected_size) {
                    cancelled_flag.store(true, std::sync::atomic::Ordering::Release);
                    drop(rx);
                    return Err(FetchError::TooLarge);
                }
                writer.write_all(&chunk).map_err(|e| FetchError::Transport(format!("임시 파일 쓰기 실패: {e}")))?;
                hasher.update(&chunk);

                let percent = downloaded.min(total).saturating_mul(100).checked_div(total).unwrap_or(0).min(99) as u8;
                let elapsed_ms = start.elapsed().as_millis() as u64;
                let speed = if elapsed_ms >= 250 {
                    downloaded.saturating_mul(1000).checked_div(elapsed_ms).unwrap_or(0)
                } else {
                    0
                };
                let eta_seconds = total.saturating_sub(downloaded).checked_div(speed).filter(|_| total > downloaded);
                if last_percent != Some(percent) || last_emit.elapsed() >= Duration::from_millis(200) {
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
            }
            Ok(StreamMsg::Eof) => break,
            Ok(StreamMsg::Err(e)) => {
                cancelled_flag.store(true, std::sync::atomic::Ordering::Release);
                return Err(e);
            }
            Ok(StreamMsg::Header { .. }) => {}
            Err(RecvTimeoutError::Timeout) => continue,
            Err(RecvTimeoutError::Disconnected) => {
                cancelled_flag.store(true, std::sync::atomic::Ordering::Release);
                return Err(FetchError::Transport("다운로드 스레드가 중단됐어요".into()));
            }
        }
    }

    writer.flush().map_err(|e| FetchError::Transport(format!("임시 파일 마무리 실패: {e}")))?;
    let inner = writer.into_inner().map_err(|e| FetchError::Transport(format!("임시 파일 플러시 실패: {e}")))?;
    inner.sync_all().map_err(|e| FetchError::Transport(format!("임시 파일 디스크 동기화 실패: {e}")))?;

    if expected_size > 0 && downloaded != expected_size {
        return Err(FetchError::InvalidUrl(format!("내려받은 크기({downloaded})가 기대값({expected_size})과 달라요")));
    }

    let digest = hasher.finalize();
    let mut hex = String::with_capacity(64);
    for b in digest {
        use std::fmt::Write;
        let _ = write!(hex, "{b:02x}");
    }
    on_progress(DownloadProgress {
        percent: 100,
        downloaded_bytes: downloaded,
        total_bytes: downloaded,
        speed_bytes_per_sec: 0,
        eta_seconds: None,
    });
    Ok((downloaded, hex))
}
