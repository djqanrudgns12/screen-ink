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
    Timeout,
    CaptivePortal,
    Transport(String),
    InvalidUrl(String),
    SizeMismatch,
    Storage(String),
    DisallowedHost,
    TooLarge,
    Cancelled,
}

impl FetchError {
    pub fn kind_label(&self) -> &'static str {
        match self {
            FetchError::RateLimited { .. } => "rate_limited",
            FetchError::HttpStatus(_) => "http_status",
            FetchError::Timeout => "timeout",
            FetchError::CaptivePortal => "captive_portal",
            FetchError::Transport(_) => "transport",
            FetchError::InvalidUrl(_) => "invalid_url",
            FetchError::SizeMismatch => "size_mismatch",
            FetchError::Storage(_) => "storage",
            FetchError::DisallowedHost => "disallowed_host",
            FetchError::TooLarge => "too_large",
            FetchError::Cancelled => "cancelled",
        }
    }

    pub fn display_for(&self, lang: ink_domain::i18n::Lang) -> String {
        use ink_domain::i18n::{tr, trf};
        match self {
            FetchError::RateLimited { status, .. } => trf(lang, "update.fetch.rateLimited", &[("status", status)]),
            FetchError::HttpStatus(code) => trf(lang, "update.fetch.httpStatus", &[("code", code)]),
            FetchError::Timeout => tr(lang, "update.fetch.timeout"),
            FetchError::CaptivePortal => tr(lang, "update.fetch.captivePortal"),
            FetchError::Transport(_) => tr(lang, "update.fetch.transport"),
            FetchError::InvalidUrl(_) => tr(lang, "update.fetch.invalidUrl"),
            FetchError::SizeMismatch => tr(lang, "update.fetch.sizeMismatch"),
            FetchError::Storage(_) => tr(lang, "update.fetch.storage"),
            FetchError::DisallowedHost => tr(lang, "update.fetch.disallowedHost"),
            FetchError::TooLarge => tr(lang, "update.fetch.tooLarge"),
            FetchError::Cancelled => tr(lang, "update.fetch.cancelled"),
        }
    }
}

fn classify_reqwest_error(err: reqwest::Error) -> FetchError {
    if err.is_timeout() {
        FetchError::Timeout
    } else {
        FetchError::Transport(err.to_string())
    }
}

impl fmt::Display for FetchError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.display_for(ink_domain::i18n::Lang::Ko))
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

fn redirect_policy(allow_local: bool, tag_slot: Option<Arc<Mutex<Option<String>>>>) -> Policy {
    Policy::custom(move |attempt| {
        if attempt.previous().len() >= 5 {
            return attempt.error("too many redirects");
        }
        if !is_allowed_url(attempt.url(), allow_local) {
            return attempt.error("disallowed redirect host");
        }
        if let Some(slot) = &tag_slot {
            if let Some(tag) = extract_github_release_tag(attempt.url()) {
                if let Ok(mut guard) = slot.lock() {
                    *guard = Some(tag);
                }
            }
        }
        attempt.follow()
    })
}

/// 논리 확인 1회 동안 `.json`과 `.minisig`가 공유할 `reqwest::blocking::Client`를 만든다.
/// OS 최신 프록시 설정 반영을 위해 논리 확인마다 새로 생성한다.
pub fn build_client(allow_local: bool, timeout: Duration, tag_slot: Option<Arc<Mutex<Option<String>>>>) -> Result<Client, FetchError> {
    Client::builder()
        .connect_timeout(Duration::from_secs(8))
        .timeout(timeout)
        .tcp_keepalive(Some(Duration::from_secs(15)))
        .redirect(redirect_policy(allow_local, tag_slot))
        .user_agent("Shookshok-Updater")
        .build()
        .map_err(|e| FetchError::Transport(format!("client init failed: {e}")))
}

fn build_async_client(allow_local: bool, read_timeout: Duration) -> Result<reqwest::Client, FetchError> {
    reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(8).min(read_timeout.max(Duration::from_millis(200))))
        .read_timeout(read_timeout)
        .tcp_keepalive(Some(Duration::from_secs(15)))
        .redirect(redirect_policy(allow_local, None))
        .user_agent("Shookshok-Updater")
        .build()
        .map_err(|e| FetchError::Transport(format!("client init failed: {e}")))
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
    let resp = req.send().map_err(classify_reqwest_error)?;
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
    limited.read_to_end(&mut buf).map_err(|e| {
        if e.kind() == std::io::ErrorKind::TimedOut {
            FetchError::Timeout
        } else {
            FetchError::Transport(e.to_string())
        }
    })?;
    if buf.len() > MAX_FEED_BYTES {
        return Err(FetchError::TooLarge);
    }
    if looks_like_captive_html(content_type.as_deref(), &buf) {
        return Err(FetchError::CaptivePortal);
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
/// 비동기 HTTP 응답 Future를 150ms 주기로 폴링해 취소 시 즉시 소켓을 닫고 스레드 누수 없이 종료한다.
pub fn download_stream(
    url_str: &str,
    dest: &Path,
    expected_size: u64,
    allow_local: bool,
    enabled: &dyn Fn() -> bool,
    on_progress: &mut dyn FnMut(DownloadProgress),
) -> Result<(u64, String), FetchError> {
    download_stream_with_timeouts(
        url_str,
        dest,
        expected_size,
        allow_local,
        enabled,
        on_progress,
        Duration::from_secs(30),
        Duration::from_secs(600),
    )
}

#[allow(clippy::too_many_arguments)]
fn download_stream_with_timeouts(
    url_str: &str,
    dest: &Path,
    expected_size: u64,
    allow_local: bool,
    enabled: &dyn Fn() -> bool,
    on_progress: &mut dyn FnMut(DownloadProgress),
    chunk_read_timeout: Duration,
    total_timeout: Duration,
) -> Result<(u64, String), FetchError> {
    if !enabled() {
        return Err(FetchError::Cancelled);
    }
    let parsed = Url::parse(url_str).map_err(|e| FetchError::InvalidUrl(e.to_string()))?;
    if !is_allowed_url(&parsed, allow_local) {
        return Err(FetchError::DisallowedHost);
    }
    let client = build_async_client(allow_local, chunk_read_timeout)?;
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|e| FetchError::Transport(format!("runtime init failed: {e}")))?;

    let poll_interval = Duration::from_millis(150);
    let total_deadline = Instant::now() + total_timeout;

    let result = rt.block_on(async move {
        let mut resp = {
            let mut send_fut = std::pin::pin!(
                client
                    .get(parsed)
                    .header(CACHE_CONTROL, HeaderValue::from_static("no-cache"))
                    .send()
            );
            loop {
                if !enabled() {
                    return Err(FetchError::Cancelled);
                }
                if Instant::now() >= total_deadline {
                    return Err(FetchError::Timeout);
                }
                match tokio::time::timeout(poll_interval, &mut send_fut).await {
                    Ok(res) => break res.map_err(classify_reqwest_error)?,
                    Err(_) => continue,
                }
            }
        };

        if !enabled() {
            return Err(FetchError::Cancelled);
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
            return Err(FetchError::RateLimited {
                status: status.as_u16(),
                retry_after,
                date,
            });
        }
        if !status.is_success() {
            return Err(FetchError::HttpStatus(status.as_u16()));
        }

        let total_hint = resp.content_length().unwrap_or(expected_size);
        if total_hint > MAX_ASSET_BYTES {
            return Err(FetchError::TooLarge);
        }
        if expected_size > 0 && total_hint != expected_size {
            return Err(FetchError::SizeMismatch);
        }

        let file = File::create(dest).map_err(|e| FetchError::Storage(format!("temp file create failed: {e}")))?;
        let mut writer = BufWriter::with_capacity(64 * 1024, file);
        let mut hasher = Sha256::new();
        let mut downloaded: u64 = 0;
        let total = if expected_size > 0 { expected_size } else { total_hint };
        let start = Instant::now();
        let mut last_percent: Option<u8> = None;
        let mut last_emit = Instant::now();

        loop {
            if !enabled() {
                return Err(FetchError::Cancelled);
            }
            if Instant::now() >= total_deadline {
                return Err(FetchError::Timeout);
            }
            let next_chunk = {
                let mut chunk_fut = std::pin::pin!(resp.chunk());
                loop {
                    if !enabled() {
                        return Err(FetchError::Cancelled);
                    }
                    if Instant::now() >= total_deadline {
                        return Err(FetchError::Timeout);
                    }
                    match tokio::time::timeout(poll_interval, &mut chunk_fut).await {
                        Ok(res) => break res,
                        Err(_) => continue,
                    }
                }
            };
            match next_chunk {
                Ok(Some(chunk)) => {
                    if !enabled() {
                        return Err(FetchError::Cancelled);
                    }
                    downloaded = downloaded.saturating_add(chunk.len() as u64);
                    if downloaded > MAX_ASSET_BYTES || (expected_size > 0 && downloaded > expected_size) {
                        return Err(FetchError::TooLarge);
                    }
                    writer.write_all(&chunk).map_err(|e| FetchError::Storage(format!("temp file write failed: {e}")))?;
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
                Ok(None) => break,
                Err(e) => return Err(classify_reqwest_error(e)),
            }
        }

        writer.flush().map_err(|e| FetchError::Storage(format!("temp file flush failed: {e}")))?;
        let inner = writer.into_inner().map_err(|e| FetchError::Storage(format!("temp file unwrap failed: {e}")))?;
        inner.sync_all().map_err(|e| FetchError::Storage(format!("temp file sync failed: {e}")))?;

        if expected_size > 0 && downloaded != expected_size {
            return Err(FetchError::SizeMismatch);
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
    });
    // 취소/오류 후 미완료 비동기 DNS·소켓 태스크 종료 대기로 스레드가 멈추지 않도록 백그라운드 종료한다.
    rt.shutdown_background();
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;
    use std::sync::atomic::{AtomicBool, Ordering};

    #[test]
    fn 블랙홀_서버에서_다운로드_취소시_지연_없이_종료한다() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let hold_open = Arc::new(AtomicBool::new(true));
        let hold_srv = hold_open.clone();
        let srv = std::thread::spawn(move || {
            if let Ok((mut stream, _)) = listener.accept() {
                let mut buf = [0u8; 512];
                let _ = stream.read(&mut buf);
                while hold_srv.load(Ordering::Acquire) {
                    std::thread::sleep(Duration::from_millis(20));
                }
            }
        });

        let enabled = Arc::new(AtomicBool::new(true));
        let en_bg = enabled.clone();
        let (done_tx, done_rx) = std::sync::mpsc::channel::<()>();
        let canceller = std::thread::spawn(move || {
            let _ = done_rx.recv_timeout(Duration::from_millis(200));
            en_bg.store(false, Ordering::Release);
        });

        let tmp = tempfile::NamedTempFile::new().unwrap();
        let started = Instant::now();
        let res = download_stream_with_timeouts(
            &format!("http://127.0.0.1:{port}/setup.exe"),
            tmp.path(),
            1024,
            true,
            &|| enabled.load(Ordering::Acquire),
            &mut |_| {},
            Duration::from_secs(30),
            Duration::from_secs(30),
        );
        let elapsed = started.elapsed();
        hold_open.store(false, Ordering::Release);
        let _ = done_tx.send(());
        let _ = canceller.join();
        let _ = srv.join();
        assert_eq!(res, Err(FetchError::Cancelled));
        assert!(elapsed < Duration::from_secs(2), "cancel took too long: {elapsed:?}");
    }

    #[test]
    fn 본문_중단_블랙홀_서버에서_다운로드_취소시_즉시_종료한다() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let hold_open = Arc::new(AtomicBool::new(true));
        let hold_srv = hold_open.clone();
        let srv = std::thread::spawn(move || {
            if let Ok((mut stream, _)) = listener.accept() {
                let mut buf = [0u8; 512];
                let _ = stream.read(&mut buf);
                let _ = stream.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 4096\r\n\r\npartial");
                let _ = stream.flush();
                while hold_srv.load(Ordering::Acquire) {
                    std::thread::sleep(Duration::from_millis(20));
                }
            }
        });

        let enabled = Arc::new(AtomicBool::new(true));
        let en_bg = enabled.clone();
        let (done_tx, done_rx) = std::sync::mpsc::channel::<()>();
        let canceller = std::thread::spawn(move || {
            let _ = done_rx.recv_timeout(Duration::from_millis(200));
            en_bg.store(false, Ordering::Release);
        });

        let tmp = tempfile::NamedTempFile::new().unwrap();
        let started = Instant::now();
        let res = download_stream_with_timeouts(
            &format!("http://127.0.0.1:{port}/setup.exe"),
            tmp.path(),
            4096,
            true,
            &|| enabled.load(Ordering::Acquire),
            &mut |_| {},
            Duration::from_secs(30),
            Duration::from_secs(30),
        );
        let elapsed = started.elapsed();
        hold_open.store(false, Ordering::Release);
        let _ = done_tx.send(());
        let _ = canceller.join();
        let _ = srv.join();
        assert_eq!(res, Err(FetchError::Cancelled));
        assert!(elapsed < Duration::from_secs(2), "body cancel took too long: {elapsed:?}");
    }

    #[test]
    fn fetch_오류_영어_및_한국어_표시는_언어가_섞이지_않고_원인별로_구분된다() {
        use ink_domain::i18n::Lang;
        let samples = [
            FetchError::RateLimited {
                status: 429,
                retry_after: None,
                date: None,
            },
            FetchError::HttpStatus(503),
            FetchError::Timeout,
            FetchError::CaptivePortal,
            FetchError::Transport("client init failed: internal".into()),
            FetchError::InvalidUrl("bad url".into()),
            FetchError::SizeMismatch,
            FetchError::Storage("temp file create failed: disk full".into()),
            FetchError::DisallowedHost,
            FetchError::TooLarge,
            FetchError::Cancelled,
        ];
        for err in &samples {
            let en = err.display_for(Lang::En);
            assert!(!en.is_empty());
            assert!(!en.chars().any(|c| ('가'..='힣').contains(&c)), "hangul in en: {en}");

            let ko = err.display_for(Lang::Ko);
            assert!(!ko.is_empty());
            assert!(!ko.contains("timed out"), "mixed en in ko: {ko}");
            assert!(!ko.contains("temp file"), "mixed en in ko: {ko}");
            assert!(!ko.contains("client init"), "mixed en in ko: {ko}");
            assert!(!ko.contains("bad url"), "mixed en in ko: {ko}");
        }
        let storage_ko = FetchError::Storage("disk full".into()).display_for(Lang::Ko);
        let transport_ko = FetchError::Transport("conn reset".into()).display_for(Lang::Ko);
        let timeout_ko = FetchError::Timeout.display_for(Lang::Ko);
        let size_ko = FetchError::SizeMismatch.display_for(Lang::Ko);
        assert!(!storage_ko.contains("연결"));
        assert_ne!(storage_ko, transport_ko);
        assert_ne!(timeout_ko, transport_ko);
        assert_ne!(size_ko, transport_ko);
    }
}
