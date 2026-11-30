//! 인프로세스 HTTPS 스트리밍 다운로드(`reqwest` + `native-tls` + `system-proxy`).
//! 학교망의 GPO 루트 인증서 및 시스템 프록시를 따르고, 리디렉션·크기 상한·취소를 직접 통제한다.
use super::feed::{DownloadProgress, MAX_ASSET_BYTES, MAX_FEED_BYTES};
use reqwest::blocking::Client;
use reqwest::header::{HeaderValue, CACHE_CONTROL, RETRY_AFTER};
use reqwest::{redirect::Policy, StatusCode, Url};
use sha2::{Digest, Sha256};
use std::fs::File;
use std::io::{BufWriter, Read, Write};
use std::path::Path;
use std::time::{Duration, Instant};

const ALLOWED_HTTPS_HOSTS: &[&str] = &[
    "github.com",
    "objects.githubusercontent.com",
    "release-assets.githubusercontent.com",
    "github-releases.githubusercontent.com",
];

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

fn build_client(allow_local: bool, timeout: Duration) -> Result<Client, String> {
    let policy = Policy::custom(move |attempt| {
        if attempt.previous().len() >= 5 {
            return attempt.error("리디렉션 횟수가 너무 많아요");
        }
        if !is_allowed_url(attempt.url(), allow_local) {
            return attempt.error("허용되지 않은 업데이트 다운로드 호스트로의 이동을 차단했어요");
        }
        attempt.follow()
    });
    Client::builder()
        .connect_timeout(Duration::from_secs(10))
        .timeout(timeout)
        .redirect(policy)
        .user_agent("Shookshok-Updater")
        .build()
        .map_err(|e| format!("업데이트 통신 초기화 실패: {e}"))
}

fn retry_delay_from(headers: &reqwest::header::HeaderMap, attempt: usize) -> Duration {
    if let Some(secs) = headers.get(RETRY_AFTER).and_then(|v| v.to_str().ok()).and_then(|s| s.trim().parse::<u64>().ok()) {
        return Duration::from_secs(secs.clamp(1, 10));
    }
    Duration::from_secs((attempt as u64 + 1).min(5))
}

/// 피드 JSON / `.minisig` 같은 작은 메타데이터를 최대 256 KiB까지 내려받는다.
pub fn fetch_small(url_str: &str, allow_local: bool) -> Result<Vec<u8>, String> {
    let parsed = Url::parse(url_str).map_err(|e| format!("잘못된 피드 주소: {e}"))?;
    if !is_allowed_url(&parsed, allow_local) {
        return Err("허용되지 않은 피드 호스트예요".into());
    }
    let client = build_client(allow_local, Duration::from_secs(30))?;
    let mut last_err = String::new();
    for attempt in 0..=2 {
        match client.get(parsed.clone()).header(CACHE_CONTROL, HeaderValue::from_static("no-cache")).send() {
            Ok(resp) => {
                let status = resp.status();
                if matches!(status, StatusCode::TOO_MANY_REQUESTS | StatusCode::SERVICE_UNAVAILABLE | StatusCode::BAD_GATEWAY | StatusCode::GATEWAY_TIMEOUT)
                    && attempt < 2
                {
                    let wait = retry_delay_from(resp.headers(), attempt);
                    std::thread::sleep(wait);
                    continue;
                }
                if !status.is_success() {
                    return Err(format!("업데이트 목록 응답 오류 (HTTP {})", status.as_u16()));
                }
                if let Some(len) = resp.content_length() {
                    if len > MAX_FEED_BYTES as u64 {
                        return Err("업데이트 목록이 너무 커서 받지 않았어요".into());
                    }
                }
                let mut buf = Vec::new();
                let mut limited = resp.take((MAX_FEED_BYTES + 1) as u64);
                limited.read_to_end(&mut buf).map_err(|e| format!("업데이트 목록 읽기 실패: {e}"))?;
                if buf.len() > MAX_FEED_BYTES {
                    return Err("업데이트 목록이 허용 크기(256 KB)를 넘었어요".into());
                }
                return Ok(buf);
            }
            Err(e) => {
                last_err = format!("업데이트 확인 연결 실패: {e}");
                if attempt < 2 {
                    std::thread::sleep(Duration::from_secs(attempt as u64 + 1));
                }
            }
        }
    }
    Err(last_err)
}

/// 대용량 설치본/포터블 ZIP을 임시 파일로 스트리밍 수신하면서 SHA-256·크기 상한·취소를 처리한다.
pub fn download_stream(
    url_str: &str,
    dest: &Path,
    expected_size: u64,
    allow_local: bool,
    enabled: &dyn Fn() -> bool,
    on_progress: &mut dyn FnMut(DownloadProgress),
) -> Result<(u64, String), String> {
    if !enabled() {
        return Err("자동 업데이트 확인이 꺼졌거나 취소됐어요".into());
    }
    let parsed = Url::parse(url_str).map_err(|e| format!("잘못된 다운로드 주소: {e}"))?;
    if !is_allowed_url(&parsed, allow_local) {
        return Err("허용되지 않은 다운로드 호스트예요".into());
    }
    let client = build_client(allow_local, Duration::from_secs(300))?;
    let mut resp_opt = None;
    for attempt in 0..=1 {
        if !enabled() {
            return Err("업데이트 내려받기가 취소됐어요".into());
        }
        match client.get(parsed.clone()).header(CACHE_CONTROL, HeaderValue::from_static("no-cache")).send() {
            Ok(resp) => {
                let status = resp.status();
                if matches!(status, StatusCode::TOO_MANY_REQUESTS | StatusCode::SERVICE_UNAVAILABLE | StatusCode::BAD_GATEWAY | StatusCode::GATEWAY_TIMEOUT)
                    && attempt == 0
                {
                    let wait = retry_delay_from(resp.headers(), attempt);
                    std::thread::sleep(wait);
                    continue;
                }
                if !status.is_success() {
                    return Err(format!("설치 파일 내려받기 오류 (HTTP {})", status.as_u16()));
                }
                resp_opt = Some(resp);
                break;
            }
            Err(e) => {
                if attempt == 0 && enabled() {
                    std::thread::sleep(Duration::from_secs(1));
                    continue;
                }
                return Err(format!("설치 파일 연결 실패: {e}"));
            }
        }
    }
    let resp = resp_opt.ok_or_else(|| "설치 파일 연결 실패".to_string())?;
    let total_hint = resp.content_length().unwrap_or(expected_size);
    if total_hint > MAX_ASSET_BYTES || (expected_size > 0 && total_hint != expected_size) {
        return Err("서버가 안내한 파일 크기가 피드 정보와 달라요".into());
    }

    let file = File::create(dest).map_err(|e| format!("임시 파일 생성 실패: {e}"))?;
    let mut writer = BufWriter::with_capacity(64 * 1024, file);
    let mut reader = resp;
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 32 * 1024];
    let mut downloaded: u64 = 0;
    let total = if expected_size > 0 { expected_size } else { total_hint };
    let start = Instant::now();
    let mut last_percent: Option<u8> = None;
    let mut last_emit = Instant::now();

    loop {
        if !enabled() {
            return Err("업데이트 내려받기가 취소됐어요".into());
        }
        let n = reader.read(&mut buf).map_err(|e| format!("설치 파일 수신 중 오류: {e}"))?;
        if n == 0 {
            break;
        }
        downloaded = downloaded.saturating_add(n as u64);
        if downloaded > MAX_ASSET_BYTES || (expected_size > 0 && downloaded > expected_size) {
            return Err("내려받은 파일이 예상 크기를 초과해 중단했어요".into());
        }
        writer.write_all(&buf[..n]).map_err(|e| format!("임시 파일 쓰기 실패: {e}"))?;
        hasher.update(&buf[..n]);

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

    writer.flush().map_err(|e| format!("임시 파일 마무리 실패: {e}"))?;
    let inner = writer.into_inner().map_err(|e| format!("임시 파일 플러시 실패: {e}"))?;
    inner.sync_all().map_err(|e| format!("임시 파일 디스크 동기화 실패: {e}"))?;

    if expected_size > 0 && downloaded != expected_size {
        return Err(format!("내려받은 크기({downloaded})가 기대값({expected_size})과 달라요"));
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
