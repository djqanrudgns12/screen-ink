//! Windows `win-exe` 인앱 자동 업데이터(`exe-updater` feature 전용).
//! Store 빌드에서는 컴파일에서 완전히 제외된다.
pub mod apply_nsis;
pub mod feed;
pub mod fetch;
pub mod keys;
pub mod metered;
pub mod verify;

pub use feed::{DownloadProgress, OfferSource, OfferedUpdate, ValidatedFeed};
pub use metered::is_metered_connection;

use crate::{package, time};
use ink_domain::package::{resolve_update_backend, UpdateBackend};
use reqwest::Url;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tempfile::Builder;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WinFeedReply {
    NotModified { validated: ValidatedFeed, http_status: u16 },
    Fresh { validated: ValidatedFeed, http_status: u16 },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WinCheckError {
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

impl WinCheckError {
    pub fn from_fetch(err: fetch::FetchError) -> Self {
        match err {
            fetch::FetchError::RateLimited { status, retry_after, date } => Self::RateLimited { status, retry_after, date },
            fetch::FetchError::HttpStatus(code) => Self::Transport {
                status: Some(code),
                message: format!("HTTP {code}"),
            },
            fetch::FetchError::TooLarge
            | fetch::FetchError::DisallowedHost
            | fetch::FetchError::InvalidUrl(_)
            | fetch::FetchError::SizeMismatch => Self::InvalidFeed(err.to_string()),
            fetch::FetchError::Timeout => Self::Transport {
                status: None,
                message: "timeout".into(),
            },
            fetch::FetchError::CaptivePortal => Self::Transport {
                status: None,
                message: "captive portal".into(),
            },
            fetch::FetchError::Transport(message) | fetch::FetchError::Storage(message) => Self::Transport { status: None, message },
            fetch::FetchError::Cancelled => Self::Cancelled,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FeedCacheKey {
    pub logical_feed_url: String,
    pub resolved_tag: Option<String>,
    pub etag: String,
    pub backend: UpdateBackend,
    pub require_authenticode_cfg: bool,
}

#[derive(Clone, Debug)]
pub struct CachedFeedEntry {
    pub key: FeedCacheKey,
    pub validated: ValidatedFeed,
}

/// 메모리 전용 검증 완료 ETag 캐시(디스크 저장 금지 · 미검증 응답 저장 금지).
#[derive(Default)]
pub struct VerifiedFeedCache {
    entry: Mutex<Option<CachedFeedEntry>>,
}

impl VerifiedFeedCache {
    pub const fn new() -> Self {
        Self { entry: Mutex::new(None) }
    }

    pub fn clear(&self) {
        if let Ok(mut g) = self.entry.lock() {
            *g = None;
        }
    }

    fn candidate_etag(&self, feed_url: &str, backend: UpdateBackend, require_auth_cfg: bool, now_unix: u64, last_seen_seq: u64) -> Option<String> {
        let g = self.entry.lock().ok()?;
        let e = g.as_ref()?;
        if e.key.logical_feed_url == feed_url
            && e.key.backend == backend
            && e.key.require_authenticode_cfg == require_auth_cfg
            && now_unix <= e.validated.expires_at
            && e.validated.release_seq >= last_seen_seq
        {
            Some(e.key.etag.clone())
        } else {
            None
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn match_not_modified(
        &self,
        feed_url: &str,
        sent_etag: Option<&str>,
        resp_etag: Option<&str>,
        resolved_tag: Option<&str>,
        backend: UpdateBackend,
        require_auth_cfg: bool,
        now_unix: u64,
        last_seen_seq: u64,
    ) -> Option<ValidatedFeed> {
        let g = self.entry.lock().ok()?;
        let e = g.as_ref()?;
        if e.key.logical_feed_url != feed_url || e.key.backend != backend || e.key.require_authenticode_cfg != require_auth_cfg {
            return None;
        }
        let sent = sent_etag?;
        if e.key.etag != sent {
            return None;
        }
        if let Some(got) = resp_etag {
            if e.key.etag != got {
                return None;
            }
        }
        if e.key.resolved_tag.as_deref() != resolved_tag {
            return None;
        }
        if now_unix > e.validated.expires_at || e.validated.release_seq < last_seen_seq {
            return None;
        }
        Some(e.validated.clone())
    }

    fn store(&self, entry: CachedFeedEntry) {
        if let Ok(mut g) = self.entry.lock() {
            *g = Some(entry);
        }
    }
}

static VERIFIED_FEED_CACHE: VerifiedFeedCache = VerifiedFeedCache::new();

/// 현재 실행 파일·채널·저장 정책으로 Windows 업데이트 백엔드를 판정한다.
pub fn current_backend(current_exe: Option<&Path>) -> UpdateBackend {
    let channel = package::detect_channel();
    let exe_dir = current_exe.and_then(|p| p.parent()).unwrap_or_else(|| Path::new(""));
    let storage = ink_domain::package::resolve_storage_policy(channel, has_portable_marker_in(exe_dir)).mode;
    let is_nsis = current_exe.is_some_and(package::is_nsis_install);
    resolve_update_backend(channel, storage, is_nsis)
}

fn has_portable_marker_in(exe_dir: &Path) -> bool {
    exe_dir.join("Shookshok.portable").is_file() || exe_dir.join("shookshok.portable").is_file() || exe_dir.join("screen-ink.portable").is_file()
}

fn resolve_sig_url_for_tag(default_sig_url: &str, resolved_tag: Option<&str>, allow_local: bool) -> String {
    if !allow_local {
        if let Some(tag) = resolved_tag {
            return format!("{}{tag}/latest-win-exe.json.minisig", feed::ASSETS_PREFIX);
        }
        return default_sig_url.to_string();
    }
    if let (Some(tag), Ok(mut parsed)) = (resolved_tag, Url::parse(default_sig_url)) {
        let filename = parsed.path_segments().and_then(|mut s| s.next_back()).unwrap_or("latest-win-exe.json.minisig").to_string();
        parsed.set_path(&format!("/releases/download/{tag}/{filename}"));
        return parsed.to_string();
    }
    default_sig_url.to_string()
}

/// 조건부 요청(`If-None-Match`), 논리 확인당 단일 `Client`, 해석된 태그 기준 `.minisig` 수신을 포함한 피드 확인.
pub fn check_metadata_v2(
    current_version: &str,
    last_seen_seq: u64,
    conditional: bool,
    enabled: impl Fn() -> bool,
) -> Result<WinFeedReply, WinCheckError> {
    if !enabled() {
        return Err(WinCheckError::Cancelled);
    }
    let exe = std::env::current_exe().ok();
    let backend = current_backend(exe.as_deref());
    let (feed_url, sig_url, allow_local) = feed::resolve_feed_urls().map_err(WinCheckError::InvalidFeed)?;
    check_metadata_with_clock(
        &feed_url,
        &sig_url,
        allow_local,
        current_version,
        last_seen_seq,
        &time::unix_now,
        backend,
        &keys::TrustedKeySet::builtin(),
        conditional,
        &VERIFIED_FEED_CACHE,
        &enabled,
    )
}

#[allow(clippy::too_many_arguments)]
pub fn check_metadata_with(
    feed_url: &str,
    default_sig_url: &str,
    allow_local: bool,
    current_version: &str,
    last_seen_seq: u64,
    now_unix: u64,
    backend: UpdateBackend,
    keys: &keys::TrustedKeySet,
    conditional: bool,
    cache: &VerifiedFeedCache,
    enabled: &dyn Fn() -> bool,
) -> Result<WinFeedReply, WinCheckError> {
    check_metadata_with_clock(
        feed_url,
        default_sig_url,
        allow_local,
        current_version,
        last_seen_seq,
        &|| now_unix,
        backend,
        keys,
        conditional,
        cache,
        enabled,
    )
}

#[allow(clippy::too_many_arguments)]
pub fn check_metadata_with_clock(
    feed_url: &str,
    default_sig_url: &str,
    allow_local: bool,
    current_version: &str,
    last_seen_seq: u64,
    now_fn: &dyn Fn() -> u64,
    backend: UpdateBackend,
    keys: &keys::TrustedKeySet,
    conditional: bool,
    cache: &VerifiedFeedCache,
    enabled: &dyn Fn() -> bool,
) -> Result<WinFeedReply, WinCheckError> {
    if !enabled() {
        return Err(WinCheckError::Cancelled);
    }
    let require_auth_cfg = cfg!(feature = "require-authenticode");
    let parsed_feed = Url::parse(feed_url).map_err(|e| WinCheckError::InvalidFeed(e.to_string()))?;
    let tag_slot = Arc::new(Mutex::new(None));
    let client = fetch::build_client(allow_local, Duration::from_secs(15), Some(tag_slot.clone())).map_err(WinCheckError::from_fetch)?;

    let req_now = now_fn();
    let sent_etag = if conditional {
        cache.candidate_etag(feed_url, backend, require_auth_cfg, req_now, last_seen_seq)
    } else {
        None
    };

    let outcome = fetch::fetch_small_with_client(&client, &parsed_feed, allow_local, sent_etag.as_deref(), &tag_slot)
        .map_err(WinCheckError::from_fetch)?;

    let (feed_bytes, etag, resolved_tag) = match outcome {
        fetch::FetchSmallOutcome::NotModified { etag: resp_etag, resolved_tag } => {
            let resp_now = now_fn();
            if let Some(validated) = cache.match_not_modified(
                feed_url,
                sent_etag.as_deref(),
                resp_etag.as_deref(),
                resolved_tag.as_deref(),
                backend,
                require_auth_cfg,
                resp_now,
                last_seen_seq,
            ) {
                if !enabled() {
                    return Err(WinCheckError::Cancelled);
                }
                return Ok(WinFeedReply::NotModified { validated, http_status: 304 });
            }
            // 캐시 비어 있음·만료·ETag/태그 불일치 시 동일 Client로 무조건부 GET 1회 자동 복구한다.
            cache.clear();
            if !enabled() {
                return Err(WinCheckError::Cancelled);
            }
            match fetch::fetch_small_with_client(&client, &parsed_feed, allow_local, None, &tag_slot).map_err(WinCheckError::from_fetch)? {
                fetch::FetchSmallOutcome::Modified {
                    body,
                    etag,
                    resolved_tag,
                    ..
                } => (body, etag, resolved_tag),
                fetch::FetchSmallOutcome::NotModified { .. } => {
                    return Err(WinCheckError::Transport {
                        status: Some(304),
                        message: "unconditional request returned 304".into(),
                    });
                }
            }
        }
        fetch::FetchSmallOutcome::Modified {
            body,
            etag,
            resolved_tag,
            ..
        } => (body, etag, resolved_tag),
    };

    if !enabled() {
        return Err(WinCheckError::Cancelled);
    }

    let sig_url = resolve_sig_url_for_tag(default_sig_url, resolved_tag.as_deref(), allow_local);
    let parsed_sig = Url::parse(&sig_url).map_err(|e| WinCheckError::InvalidFeed(e.to_string()))?;
    let sig_tag_slot = Arc::new(Mutex::new(None));
    let sig_bytes = match fetch::fetch_small_with_client(&client, &parsed_sig, allow_local, None, &sig_tag_slot).map_err(WinCheckError::from_fetch)? {
        fetch::FetchSmallOutcome::Modified { body, .. } => body,
        fetch::FetchSmallOutcome::NotModified { .. } => {
            return Err(WinCheckError::Transport {
                status: Some(304),
                message: "unexpected 304 on minisig".into(),
            });
        }
    };
    let sig_text = String::from_utf8(sig_bytes).map_err(|_| WinCheckError::InvalidFeed("피드 서명이 UTF-8 형식이 아니에요".into()))?;
    if !enabled() {
        return Err(WinCheckError::Cancelled);
    }

    let verify_now = now_fn();
    let validated = feed::parse_and_verify_feed_full(
        &feed_bytes,
        &sig_text,
        verify_now,
        last_seen_seq,
        current_version,
        backend,
        keys,
        allow_local,
    )
    .map_err(WinCheckError::InvalidFeed)?;

    if !enabled() {
        return Err(WinCheckError::Cancelled);
    }

    if let Some(etag_val) = etag {
        cache.store(CachedFeedEntry {
            key: FeedCacheKey {
                logical_feed_url: feed_url.to_string(),
                resolved_tag,
                etag: etag_val,
                backend,
                require_authenticode_cfg: require_auth_cfg,
            },
            validated: validated.clone(),
        });
    }

    Ok(WinFeedReply::Fresh { validated, http_status: 200 })
}

/// 피드와 동반 `.minisig`를 내려받아 서명·만료·순번·버전을 검증한 뒤 새 판 제안을 돌려준다(기존 호환 래퍼).
pub fn check_metadata(current_version: &str, last_seen_seq: u64, enabled: impl Fn() -> bool) -> Result<Option<OfferedUpdate>, String> {
    match check_metadata_v2(current_version, last_seen_seq, false, enabled) {
        Ok(WinFeedReply::Fresh { validated, .. } | WinFeedReply::NotModified { validated, .. }) => Ok(validated.offer),
        Err(WinCheckError::Cancelled) => Ok(None),
        Err(WinCheckError::InvalidFeed(m)) | Err(WinCheckError::Transport { message: m, .. }) => Err(m),
        Err(WinCheckError::RateLimited { status, .. }) => Err(format!("서버 혼잡 응답 (HTTP {status})")),
    }
}

pub struct AssetDownloadSpec<'a> {
    pub target: &'a str,
    pub filename: &'a str,
    pub url: &'a str,
    pub version: &'a str,
    pub size: u64,
    pub sha256: &'a str,
    pub signature: &'a str,
    pub require_authenticode: bool,
    pub cache: &'a Path,
}

/// 자산을 스트리밍 다운로드한 뒤 크기·SHA-256·minisign·(정책 시)Authenticode를 검증한다.
pub fn download_and_verify_asset(
    spec: &AssetDownloadSpec<'_>,
    enabled: impl Fn() -> bool,
    on_progress: impl FnMut(DownloadProgress),
    on_verifying: impl FnOnce(),
) -> Result<PathBuf, String> {
    download_and_verify_asset_for(spec, ink_domain::i18n::Lang::Ko, enabled, on_progress, on_verifying)
}

/// 지정 언어의 오류 안내와 함께 자산을 스트리밍 다운로드·검증한다.
pub fn download_and_verify_asset_for(
    spec: &AssetDownloadSpec<'_>,
    lang: ink_domain::i18n::Lang,
    enabled: impl Fn() -> bool,
    mut on_progress: impl FnMut(DownloadProgress),
    on_verifying: impl FnOnce(),
) -> Result<PathBuf, String> {
    let (_, _, allow_local) = feed::resolve_feed_urls().map_err(|e| {
        log::warn!("event=resolve_feed_urls outcome=failed err={e}");
        ink_domain::i18n::tr(lang, "update.fetch.invalidFeedUrl")
    })?;
    download_and_verify_asset_with_lang(
        spec,
        allow_local,
        &keys::TrustedKeySet::builtin(),
        verify::ALLOWED_CERT_SHA256_THUMBPRINTS,
        lang,
        &enabled,
        &mut on_progress,
        on_verifying,
    )
}

fn replace_file_atomic(src: &Path, dst: &Path) -> std::io::Result<()> {
    use windows::core::PCWSTR;
    use windows::Win32::Storage::FileSystem::{MoveFileExW, MOVEFILE_REPLACE_EXISTING, MOVEFILE_WRITE_THROUGH};
    let to_wide = |p: &Path| -> Vec<u16> {
        use std::os::windows::ffi::OsStrExt;
        p.as_os_str().encode_wide().chain(std::iter::once(0)).collect()
    };
    let src_w = to_wide(src);
    let dst_w = to_wide(dst);
    // SAFETY: 두 널 종료 UTF-16 경로로 대상 파일을 원자적으로 덮어쓴다.
    unsafe { MoveFileExW(PCWSTR(src_w.as_ptr()), PCWSTR(dst_w.as_ptr()), MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH) }
        .map_err(|e| std::io::Error::from_raw_os_error(e.code().0))
}

#[allow(clippy::too_many_arguments)]
pub fn download_and_verify_asset_with(
    spec: &AssetDownloadSpec<'_>,
    allow_local: bool,
    keys: &keys::TrustedKeySet,
    allowed_thumbprints: &[&str],
    enabled: &dyn Fn() -> bool,
    on_progress: &mut dyn FnMut(DownloadProgress),
    on_verifying: impl FnOnce(),
) -> Result<PathBuf, String> {
    download_and_verify_asset_with_lang(
        spec,
        allow_local,
        keys,
        allowed_thumbprints,
        ink_domain::i18n::Lang::Ko,
        enabled,
        on_progress,
        on_verifying,
    )
}

#[allow(clippy::too_many_arguments)]
pub fn download_and_verify_asset_with_lang(
    spec: &AssetDownloadSpec<'_>,
    allow_local: bool,
    keys: &keys::TrustedKeySet,
    allowed_thumbprints: &[&str],
    lang: ink_domain::i18n::Lang,
    enabled: &dyn Fn() -> bool,
    on_progress: &mut dyn FnMut(DownloadProgress),
    on_verifying: impl FnOnce(),
) -> Result<PathBuf, String> {
    use ink_domain::i18n::tr;
    if !enabled() {
        return Err(tr(lang, "update.fetch.cancelled"));
    }
    fs::create_dir_all(spec.cache).map_err(|e| {
        log::warn!("event=update_cache_dir outcome=failed kind=create_dir err={}", e.kind() as u32);
        tr(lang, "update.fetch.storage")
    })?;
    let ext = if spec.filename.ends_with(".zip") { ".zip" } else { ".exe" };
    let tmp = Builder::new()
        .prefix("update-")
        .suffix(ext)
        .tempfile_in(spec.cache)
        .map_err(|e| {
            log::warn!("event=update_temp_file outcome=failed kind=tempfile err={}", e.kind() as u32);
            tr(lang, "update.fetch.storage")
        })?
        .into_temp_path();

    let (actual_size, actual_sha) = fetch::download_stream(spec.url, &tmp, spec.size, allow_local, enabled, on_progress).map_err(|e| {
        log::warn!("event=download_stream outcome=failed kind={}", e.kind_label());
        e.display_for(lang)
    })?;
    if !enabled() {
        return Err(tr(lang, "update.fetch.cancelled"));
    }
    on_verifying();
    let expected_comment = feed::asset_trusted_comment(spec.target, spec.version, spec.filename);
    let is_portable_zip = spec.filename.ends_with(".zip");
    if let Err(e) = verify::verify_downloaded_asset(
        &tmp,
        actual_size,
        &actual_sha,
        spec.size,
        spec.sha256,
        spec.signature,
        &expected_comment,
        keys,
        spec.require_authenticode,
        allowed_thumbprints,
        is_portable_zip,
    ) {
        if lang == ink_domain::i18n::Lang::En && e.chars().any(|c| ('가'..='힣').contains(&c)) {
            log::warn!("verify_downloaded_asset failed (localized fallback): {e}");
            return Err(tr(lang, "update.fetch.verifyFailed"));
        }
        return Err(e);
    }

    if !enabled() {
        return Err(tr(lang, "update.fetch.cancelled"));
    }
    let final_path = spec.cache.join(spec.filename);
    replace_file_atomic(tmp.as_ref(), &final_path).map_err(|e| {
        log::warn!("event=update_replace outcome=failed kind=replace err={}", e.kind() as u32);
        tr(lang, "update.fetch.storage")
    })?;
    let _ = tmp.keep();
    Ok(final_path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::Arc;

    #[test]
    fn 판_번호는_숫자로_비교한다() {
        assert!(feed::parse_version("1.10.0").unwrap() > feed::parse_version("1.9.99").unwrap());
        assert_eq!(feed::parse_version("1.0.0"), feed::parse_version("v1.0.0.0"));
        for bad in ["1", "0..0", "0.1.beta", "1.2.65536", "1.2.3.4.5"] {
            assert!(feed::parse_version(bad).is_err());
        }
    }

    #[test]
    fn utc_타임스탬프_파싱과_노트_분할이_정확하다() {
        assert_eq!(feed::parse_utc_timestamp("1970-01-01T00:00:00Z"), Some(0));
        assert!(feed::parse_utc_timestamp("2027-06-15T00:00:00Z").unwrap() > feed::parse_utc_timestamp("2026-11-30T00:00:00Z").unwrap());
        assert_eq!(feed::parse_utc_timestamp("2026-13-01T00:00:00Z"), None);
        assert_eq!(feed::parse_utc_timestamp("999999999999-01-01T00:00:00Z"), None);
        assert_eq!(feed::parse_utc_timestamp("10000-01-01T00:00:00Z"), None);
        assert_eq!(feed::parse_utc_timestamp("1969-12-31T23:59:59Z"), None);
        assert!(feed::parse_utc_timestamp("9999-12-31T23:59:59Z").is_some());

        let (hi, ch) = feed::FeedNotes::Flat(vec!["!핵심".into(), "수정".into()]).split();
        assert_eq!(hi, vec!["핵심"]);
        assert_eq!(ch, vec!["수정"]);
    }

    #[test]
    fn 내장_공개키_두_개가_모두_정상_파싱된다() {
        let set = keys::TrustedKeySet::builtin();
        let bad_sig = "untrusted comment: x\nRWR6wUVjYXcrOwAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=\ntrusted comment: shookshok|win|feed|1|1.0.1\nAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA==\n";
        assert!(set.verify_bytes(b"hello", bad_sig, |_| Ok(())).is_err());
    }

    // 테스트 전용 임시 키쌍(T1, T2)과 Node minisign.mjs 교차 서명 벡터(프로덕션 K1/K2 미사용)
    const T1_PUB: &str = "RWRDWiXfuC+sDigbggEIw+VQnMrqua9qBs7JaXfocsaWPviRor5L9IV3";
    const T1_ID: &str = "435a25dfb82fac0e";
    const T2_PUB: &str = "RWTieZGKN4xbvjLzd/f0x0TP6jsAwspV4L++wlyx4a9xEVlCDK9IkA37";
    const TEST_NSIS_SIG_1: &str = "untrusted comment: signature from shookshok updater key\nRURDWiXfuC+sDpRKJYyF+U5IAxDDD1IJAPlpmFJ1AZBw1BYAebF1WqSd6hC4VGnKl8rMUejsyOww6B3MX4CCSDyvOtK2RXMHqQc=\ntrusted comment: shookshok|win|nsis-x64|1.0.1|Shookshok_1.0.1_x64-setup.exe\nUtVPecix4hUYEKX9H0V/h4aACN2JeWdmXHSW/ua7nVO0xd5FXnBLtAEf4S3zYWzO5QA/eYpjJ2Kduc/Bq3iWDA==\n";
    const TEST_NSIS_SHA: &str = "e59b1b1810180eba638f89c5ca8b6c479c15cc1e42ba256bd6e7539793fad8ad";
    const TEST_PORT_SIG_1: &str = "untrusted comment: signature from shookshok updater key\nRURDWiXfuC+sDufXBjtE68NII09KtnMI3+FGCVb5fZBBvF4r0ZLYG8Axwgnl/XUM6L4BUMnioF0yuDOT4qGzVc9laZNsTIonvwk=\ntrusted comment: shookshok|win|portable-x64|1.0.1|Shookshok_1.0.1_x64-portable.zip\nrXW9XUbNbhjDhJHxnfwiDktsqD7xwPBaG+b9s7hidL7pq2iudHndzarVOJ3STWiy8Bzuj5NRfR65uHCEtaShCQ==\n";
    const TEST_FEED_JSON: &str = r#"{"schema":1,"product":"shookshok","os":"windows","release_seq":10,"version":"1.0.1","pub_date":"2026-12-01T00:00:00Z","expires_at":"2027-06-01T00:00:00Z","min_inapp_version":"0.5.0","authenticode_policy":"optional","notes":["!핵심 1","변경 1"],"notes_en":["!Highlight 1","Change 1"],"release_url":"https://github.com/djqanrudgns12/screen-ink/releases/tag/v1.0.1","assets":{"nsis-x64":{"filename":"Shookshok_1.0.1_x64-setup.exe","url":"http://127.0.0.1:PORT/Shookshok_1.0.1_x64-setup.exe","size":2048,"sha256":"e59b1b1810180eba638f89c5ca8b6c479c15cc1e42ba256bd6e7539793fad8ad","signature":"untrusted comment: signature from shookshok updater key\nRURDWiXfuC+sDpRKJYyF+U5IAxDDD1IJAPlpmFJ1AZBw1BYAebF1WqSd6hC4VGnKl8rMUejsyOww6B3MX4CCSDyvOtK2RXMHqQc=\ntrusted comment: shookshok|win|nsis-x64|1.0.1|Shookshok_1.0.1_x64-setup.exe\nUtVPecix4hUYEKX9H0V/h4aACN2JeWdmXHSW/ua7nVO0xd5FXnBLtAEf4S3zYWzO5QA/eYpjJ2Kduc/Bq3iWDA==\n"},"portable-x64":{"filename":"Shookshok_1.0.1_x64-portable.zip","url":"http://127.0.0.1:PORT/Shookshok_1.0.1_x64-portable.zip","size":1664,"sha256":"abe25350ef7912b679198a0ef7f479860f24faafa050d70372e4ff240fd6de35","signature":"untrusted comment: signature from shookshok updater key\nRURDWiXfuC+sDufXBjtE68NII09KtnMI3+FGCVb5fZBBvF4r0ZLYG8Axwgnl/XUM6L4BUMnioF0yuDOT4qGzVc9laZNsTIonvwk=\ntrusted comment: shookshok|win|portable-x64|1.0.1|Shookshok_1.0.1_x64-portable.zip\nrXW9XUbNbhjDhJHxnfwiDktsqD7xwPBaG+b9s7hidL7pq2iudHndzarVOJ3STWiy8Bzuj5NRfR65uHCEtaShCQ==\n"}}}"#;
    const TEST_FEED_SIG_T1: &str = "untrusted comment: signature from shookshok updater key\nRURDWiXfuC+sDlqgAH0K3uB+BvJajcym+K2+P2ZOrV3d2YKIz7eRP4hna/24gyIPsb7j4XLzWX8yxkO7W5/JJ0QDAgfNdizf6g4=\ntrusted comment: shookshok|win|feed|10|1.0.1\nujPx59CXYhwE5Tw6i0GLEpncJP1ZtnB6ZED3WwbiZleg4M/nSNtCDvTVI1CetXKlIc2zaTIYhrCl+SvmdMRJDw==\n";
    const TEST_FEED_SIG_T2: &str = "untrusted comment: signature from shookshok updater key\nRUTieZGKN4xbvq6dbZbsW35xfjz6bq4vUbmirbew4m/MB9AazCD928EP8nWnN4yNsXLvW9mJCUQb2TITL+rsWgase59oGH9TsQg=\ntrusted comment: shookshok|win|feed|10|1.0.1\ndl9YxeCuJ9OI5omcUWo2vXELbhsTphHlC7BnG4hNv1MYPxKUZV4kbsFAAgIKnWp1TL/2v7HxaldUncDufe/6AQ==\n";

    #[test]
    fn 폐기된_키와_변조된_피드는_거부한다() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("sample.bin");
        fs::write(&path, b"sample").unwrap();
        let sha = apply_nsis::sha256_file(&path).unwrap();
        assert_eq!(sha, "af2bdbe1aa9b6ec1e2ade1d694f41fc71a831d0268e9891562113d8a62add1bf");

        const FEED_SIG_BAD_COMMENT: &str = "untrusted comment: signature from shookshok updater key\nRURDWiXfuC+sDlqgAH0K3uB+BvJajcym+K2+P2ZOrV3d2YKIz7eRP4hna/24gyIPsb7j4XLzWX8yxkO7W5/JJ0QDAgfNdizf6g4=\ntrusted comment: shookshok|win|feed|9|1.0.1\n4zljN8qwkDqJl3jEu1QHEx5gmxYoTz0JnzeolAUR/NxuPRWkSKxLKongfdJvfzFYgL7A/QvGkH5G7y2oCgZrDQ==\n";
        const MIN_FEED_JSON: &str = r#"{"schema":1,"product":"shookshok","os":"windows","release_seq":10,"version":"1.0.1","pub_date":"2026-12-01T00:00:00Z","expires_at":"2027-06-01T00:00:00Z","min_inapp_version":"1.0.1","authenticode_policy":"optional","notes":["!핵심 1","변경 1"],"notes_en":["!Highlight 1","Change 1"],"release_url":"https://github.com/djqanrudgns12/screen-ink/releases/tag/v1.0.1","assets":{"nsis-x64":{"filename":"Shookshok_1.0.1_x64-setup.exe","url":"http://127.0.0.1:PORT/Shookshok_1.0.1_x64-setup.exe","size":2048,"sha256":"e59b1b1810180eba638f89c5ca8b6c479c15cc1e42ba256bd6e7539793fad8ad","signature":"untrusted comment: signature from shookshok updater key\nRURDWiXfuC+sDpRKJYyF+U5IAxDDD1IJAPlpmFJ1AZBw1BYAebF1WqSd6hC4VGnKl8rMUejsyOww6B3MX4CCSDyvOtK2RXMHqQc=\ntrusted comment: shookshok|win|nsis-x64|1.0.1|Shookshok_1.0.1_x64-setup.exe\nUtVPecix4hUYEKX9H0V/h4aACN2JeWdmXHSW/ua7nVO0xd5FXnBLtAEf4S3zYWzO5QA/eYpjJ2Kduc/Bq3iWDA==\n"},"portable-x64":{"filename":"Shookshok_1.0.1_x64-portable.zip","url":"http://127.0.0.1:PORT/Shookshok_1.0.1_x64-portable.zip","size":1664,"sha256":"abe25350ef7912b679198a0ef7f479860f24faafa050d70372e4ff240fd6de35","signature":"untrusted comment: signature from shookshok updater key\nRURDWiXfuC+sDufXBjtE68NII09KtnMI3+FGCVb5fZBBvF4r0ZLYG8Axwgnl/XUM6L4BUMnioF0yuDOT4qGzVc9laZNsTIonvwk=\ntrusted comment: shookshok|win|portable-x64|1.0.1|Shookshok_1.0.1_x64-portable.zip\nrXW9XUbNbhjDhJHxnfwiDktsqD7xwPBaG+b9s7hidL7pq2iudHndzarVOJ3STWiy8Bzuj5NRfR65uHCEtaShCQ==\n"}}}"#;
        const MIN_FEED_SIG_T1: &str = "untrusted comment: signature from shookshok updater key\nRURDWiXfuC+sDg6ffLWjw3aviEUJIN8qrFINQwi/HBjI5HpYHER9qgILV5MXs14unebXYfHDxYfJZCd4X/Rj6wfBEbKvduEHGg0=\ntrusted comment: shookshok|win|feed|10|1.0.1\nUwRC6/tNFJE65Fjfk0FwYNs/K86yijz+WqoORofQ9aV2UVX9FJQ1/yLfWJ9In3Khp0X//yWhGhmpY6W0jheDDw==\n";
        const BAD_URL_JSON: &str = r#"{"schema":1,"product":"shookshok","os":"windows","release_seq":10,"version":"1.0.1","pub_date":"2026-12-01T00:00:00Z","expires_at":"2027-06-01T00:00:00Z","min_inapp_version":"0.5.0","authenticode_policy":"optional","notes":["!핵심 1","변경 1"],"notes_en":["!Highlight 1","Change 1"],"release_url":"https://github.com/djqanrudgns12/screen-ink/releases/tag/v1.0.1","assets":{"nsis-x64":{"filename":"Shookshok_1.0.1_x64-setup.exe","url":"https://evil.example.com/Shookshok_1.0.1_x64-setup.exe","size":2048,"sha256":"e59b1b1810180eba638f89c5ca8b6c479c15cc1e42ba256bd6e7539793fad8ad","signature":"untrusted comment: signature from shookshok updater key\nRURDWiXfuC+sDpRKJYyF+U5IAxDDD1IJAPlpmFJ1AZBw1BYAebF1WqSd6hC4VGnKl8rMUejsyOww6B3MX4CCSDyvOtK2RXMHqQc=\ntrusted comment: shookshok|win|nsis-x64|1.0.1|Shookshok_1.0.1_x64-setup.exe\nUtVPecix4hUYEKX9H0V/h4aACN2JeWdmXHSW/ua7nVO0xd5FXnBLtAEf4S3zYWzO5QA/eYpjJ2Kduc/Bq3iWDA==\n"},"portable-x64":{"filename":"Shookshok_1.0.1_x64-portable.zip","url":"http://127.0.0.1:PORT/Shookshok_1.0.1_x64-portable.zip","size":1664,"sha256":"abe25350ef7912b679198a0ef7f479860f24faafa050d70372e4ff240fd6de35","signature":"untrusted comment: signature from shookshok updater key\nRURDWiXfuC+sDufXBjtE68NII09KtnMI3+FGCVb5fZBBvF4r0ZLYG8Axwgnl/XUM6L4BUMnioF0yuDOT4qGzVc9laZNsTIonvwk=\ntrusted comment: shookshok|win|portable-x64|1.0.1|Shookshok_1.0.1_x64-portable.zip\nrXW9XUbNbhjDhJHxnfwiDktsqD7xwPBaG+b9s7hidL7pq2iudHndzarVOJ3STWiy8Bzuj5NRfR65uHCEtaShCQ==\n"}}}"#;
        const BAD_URL_SIG_T1: &str = "untrusted comment: signature from shookshok updater key\nRURDWiXfuC+sDiXVzN6VX6ByQd/FUW9zBjL8PUWBhhhovzfcuTNrST5hw9Aa8et9qQYIhdZG8UPaN4V39zII2sKuE1w8lcmsXA4=\ntrusted comment: shookshok|win|feed|10|1.0.1\nn7x9R2DlxwXcqt6DvC30mjDe4Iezqsy+pjZjEVJmGdF1YKLPxBEKD2lovxlGtoGU+5Qgche2Q4OUH3D8XVFWDw==\n";

        let _ = (TEST_NSIS_SIG_1, TEST_PORT_SIG_1, TEST_NSIS_SHA);
        let keys = keys::TrustedKeySet::from_base64(&[T1_PUB, T2_PUB], &[]).unwrap();
        let now = feed::parse_utc_timestamp("2026-12-10T00:00:00Z").unwrap();
        let backend_nsis = ink_domain::package::UpdateBackend::NsisInstaller;
        let backend_port = ink_domain::package::UpdateBackend::PortableGuide;

        // 1. T1 유효 서명 -> ExeInstaller
        let offered = feed::parse_and_verify_feed(TEST_FEED_JSON.as_bytes(), TEST_FEED_SIG_T1, now, 1, "1.0.0", backend_nsis, &keys, true)
            .unwrap()
            .unwrap();
        assert_eq!(offered.version, "1.0.1");
        assert!(matches!(offered.source, OfferSource::ExeInstaller { .. }));
        assert_eq!(offered.highlights, vec!["핵심 1"]);
        assert_eq!(offered.changes, vec!["변경 1"]);
        assert_eq!(offered.highlights_en, vec!["Highlight 1"]);

        // 2. T2 예비 키 -> 정상 통과
        let offered_t2 = feed::parse_and_verify_feed(TEST_FEED_JSON.as_bytes(), TEST_FEED_SIG_T2, now, 1, "1.0.0", backend_nsis, &keys, true).unwrap();
        assert!(offered_t2.is_some());

        // 3. PortableGuide -> PortableZip
        let offered_p = feed::parse_and_verify_feed(TEST_FEED_JSON.as_bytes(), TEST_FEED_SIG_T1, now, 1, "1.0.0", backend_port, &keys, true)
            .unwrap()
            .unwrap();
        assert!(matches!(offered_p.source, OfferSource::PortableZip { .. }));

        // 4. 폐기된 키(T1) 거부
        let revoked = keys::TrustedKeySet::from_base64(&[T1_PUB, T2_PUB], &[T1_ID]).unwrap();
        assert!(feed::parse_and_verify_feed(TEST_FEED_JSON.as_bytes(), TEST_FEED_SIG_T1, now, 1, "1.0.0", backend_nsis, &revoked, true).is_err());

        // 5. 본문 1바이트 변조 거부
        let mut tampered = TEST_FEED_JSON.as_bytes().to_vec();
        tampered[10] ^= 0x01;
        assert!(feed::parse_and_verify_feed(&tampered, TEST_FEED_SIG_T1, now, 1, "1.0.0", backend_nsis, &keys, true).is_err());

        // 6. trusted comment 불일치 거부
        assert!(feed::parse_and_verify_feed(TEST_FEED_JSON.as_bytes(), FEED_SIG_BAD_COMMENT, now, 1, "1.0.0", backend_nsis, &keys, true).is_err());

        // 7. 만료 피드 거부
        let expired_now = feed::parse_utc_timestamp("2027-06-02T00:00:00Z").unwrap();
        assert!(feed::parse_and_verify_feed(TEST_FEED_JSON.as_bytes(), TEST_FEED_SIG_T1, expired_now, 1, "1.0.0", backend_nsis, &keys, true).is_err());

        // 8. 순번 롤백 거부
        assert!(feed::parse_and_verify_feed(TEST_FEED_JSON.as_bytes(), TEST_FEED_SIG_T1, now, 11, "1.0.0", backend_nsis, &keys, true).is_err());

        // 9. 동일/하위 버전 -> None
        assert_eq!(feed::parse_and_verify_feed(TEST_FEED_JSON.as_bytes(), TEST_FEED_SIG_T1, now, 1, "1.0.1", backend_nsis, &keys, true).unwrap(), None);
        assert_eq!(feed::parse_and_verify_feed(TEST_FEED_JSON.as_bytes(), TEST_FEED_SIG_T1, now, 1, "1.0.2", backend_nsis, &keys, true).unwrap(), None);

        // 10. min_inapp_version 미달 -> NoticeOnly
        let notice = feed::parse_and_verify_feed(MIN_FEED_JSON.as_bytes(), MIN_FEED_SIG_T1, now, 1, "1.0.0", backend_nsis, &keys, true)
            .unwrap()
            .unwrap();
        assert_eq!(notice.source, OfferSource::NoticeOnly);

        // 11. 악성 자산 URL 거부
        assert!(feed::parse_and_verify_feed(BAD_URL_JSON.as_bytes(), BAD_URL_SIG_T1, now, 1, "1.0.0", backend_nsis, &keys, true).is_err());
    }

    #[test]
    fn 로컬_http_서버로_서명_자산_e2e_검증과_실패_방어를_수행한다() {
        const T1_PUB: &str = "RWRDWiXfuC+sDigbggEIw+VQnMrqua9qBs7JaXfocsaWPviRor5L9IV3";
        const NSIS_SIG_1: &str = "untrusted comment: signature from shookshok updater key\nRURDWiXfuC+sDpRKJYyF+U5IAxDDD1IJAPlpmFJ1AZBw1BYAebF1WqSd6hC4VGnKl8rMUejsyOww6B3MX4CCSDyvOtK2RXMHqQc=\ntrusted comment: shookshok|win|nsis-x64|1.0.1|Shookshok_1.0.1_x64-setup.exe\nUtVPecix4hUYEKX9H0V/h4aACN2JeWdmXHSW/ua7nVO0xd5FXnBLtAEf4S3zYWzO5QA/eYpjJ2Kduc/Bq3iWDA==\n";
        const NSIS_SHA: &str = "e59b1b1810180eba638f89c5ca8b6c479c15cc1e42ba256bd6e7539793fad8ad";
        let valid_payload = b"FAKE-NSIS-INSTALLER-PAYLOAD-V101".repeat(64);
        assert_eq!(valid_payload.len(), 2048);

        let mut bad_payload = valid_payload.clone();
        bad_payload[0] ^= 0xff;
        let truncated_payload = valid_payload[..1024].to_vec();

        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let responses = vec![valid_payload.clone(), bad_payload, truncated_payload, valid_payload];
        let server = std::thread::spawn(move || {
            for body in responses {
                if let Ok((mut stream, _)) = listener.accept() {
                    let mut req = [0u8; 1024];
                    let _ = stream.read(&mut req);
                    let hdr = format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len());
                    let _ = stream.write_all(hdr.as_bytes());
                    let _ = stream.write_all(&body);
                }
            }
        });

        let keys = keys::TrustedKeySet::from_base64(&[T1_PUB], &[]).unwrap();
        let cache = tempfile::tempdir().unwrap();
        let url = format!("http://{addr}/Shookshok_1.0.1_x64-setup.exe");

        // 1. 정상 서명 자산 다운로드 + 스트리밍 SHA-256 + minisign 검증
        let spec = AssetDownloadSpec {
            target: "nsis-x64",
            filename: "Shookshok_1.0.1_x64-setup.exe",
            url: &url,
            version: "1.0.1",
            size: 2048,
            sha256: NSIS_SHA,
            signature: NSIS_SIG_1,
            require_authenticode: false,
            cache: cache.path(),
        };
        let saved = download_and_verify_asset_with(&spec, true, &keys, &[], &|| true, &mut |_| {}, || {}).unwrap();
        assert!(saved.is_file());

        // 2. 변조 페이로드 거부 + 임시 파일 잔여 0
        let fail_cache = tempfile::tempdir().unwrap();
        let spec_fail = AssetDownloadSpec { cache: fail_cache.path(), ..spec };
        assert!(download_and_verify_asset_with(&spec_fail, true, &keys, &[], &|| true, &mut |_| {}, || {}).is_err());
        assert_eq!(fs::read_dir(fail_cache.path()).unwrap().count(), 0);

        // 3. 잘린 페이로드 거부 + 임시 파일 잔여 0
        assert!(download_and_verify_asset_with(&spec_fail, true, &keys, &[], &|| true, &mut |_| {}, || {}).is_err());
        assert_eq!(fs::read_dir(fail_cache.path()).unwrap().count(), 0);

        // 4. require_authenticode=true 이면 무서명 파일 거부 + 임시 파일 잔여 0
        let spec_auth = AssetDownloadSpec {
            require_authenticode: true,
            ..spec_fail
        };
        assert!(download_and_verify_asset_with(&spec_auth, true, &keys, &[], &|| true, &mut |_| {}, || {}).is_err());
        assert_eq!(fs::read_dir(fail_cache.path()).unwrap().count(), 0);

        // 5. apply_nsis TOCTOU 재검사: 파일 내용 변조 시 spawn 전 거부
        fs::write(&saved, b"tampered-after-verify").unwrap();
        assert!(apply_nsis::launch_nsis_update(&saved, NSIS_SHA).is_err());

        let _ = server.join();
    }

    #[test]
    fn 실물_리허설_피드_내장키_교차_검증() {
        let Ok(dir_str) = std::env::var("SCREEN_INK_REHEARSAL_DIR") else {
            return;
        };
        let dir = PathBuf::from(dir_str);
        let feed_bytes = fs::read(dir.join("latest-win-exe.json")).unwrap();
        let sig_text = fs::read_to_string(dir.join("latest-win-exe.json.minisig")).unwrap();
        let keys = keys::TrustedKeySet::builtin();
        let offered = feed::parse_and_verify_feed(
            &feed_bytes,
            &sig_text,
            time::unix_now(),
            0,
            "0.5.0",
            ink_domain::package::UpdateBackend::NsisInstaller,
            &keys,
            false,
        )
        .unwrap()
        .expect("rehearsal feed should offer newer version");
        let OfferSource::ExeInstaller {
            target,
            filename,
            size,
            sha256,
            signature,
            ..
        } = offered.source
        else {
            panic!("expected ExeInstaller offer source");
        };
        let nsis_path = dir.join(&filename);
        let actual_sha = apply_nsis::sha256_file(&nsis_path).unwrap();
        let actual_size = fs::metadata(&nsis_path).unwrap().len();
        let comment = feed::asset_trusted_comment(&target, &offered.version, &filename);
        verify::verify_downloaded_asset(&nsis_path, actual_size, &actual_sha, size, &sha256, &signature, &comment, &keys, false, &[], false).unwrap();
    }

    #[test]
    fn 로컬_http_서버로_스트리밍_다운로드와_취소를_시뮬레이션한다() {
        let payload = vec![b'A'; 128 * 1024];
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let body = payload.clone();
        let server = std::thread::spawn(move || {
            for _ in 0..2 {
                if let Ok((mut stream, _)) = listener.accept() {
                    let mut req_buf = [0u8; 1024];
                    let _ = stream.read(&mut req_buf);
                    let header = format!(
                        "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                        body.len()
                    );
                    let _ = stream.write_all(header.as_bytes());
                    let _ = stream.write_all(&body);
                }
            }
        });

        let dir = tempfile::tempdir().unwrap();
        let dest = dir.path().join("setup.exe");
        let url = format!("http://{addr}/Shookshok_1.0.1_x64-setup.exe");
        let mut saw_progress = false;
        let (sz, sha) = fetch::download_stream(&url, &dest, payload.len() as u64, true, &|| true, &mut |p| {
            if p.downloaded_bytes > 0 {
                saw_progress = true;
            }
        })
        .unwrap();
        assert_eq!(sz, payload.len() as u64);
        assert!(saw_progress);
        assert_eq!(sha, apply_nsis::sha256_file(&dest).unwrap());

        // 취소 시뮬레이션
        let cancelled = Arc::new(AtomicBool::new(false));
        let cancel_flag = cancelled.clone();
        let dest_cancel = dir.path().join("cancel.exe");
        let res = fetch::download_stream(&url, &dest_cancel, payload.len() as u64, true, &|| !cancel_flag.load(Ordering::SeqCst), &mut |_| {
            cancelled.store(true, Ordering::SeqCst);
        });
        assert!(res.is_err());
        let _ = server.join();
    }

    #[test]
    fn 무서명_파일은_winverifytrust가_거부한다() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("unsigned.exe");
        fs::write(&p, b"not-signed").unwrap();
        assert!(verify::verify_authenticode(&p, &[]).is_err());
    }

    #[test]
    fn 악성_리디렉션_호스트와_http는_차단한다() {
        assert!(fetch::is_allowed_url(&reqwest::Url::parse("https://github.com/djqanrudgns12/screen-ink/releases/latest").unwrap(), false));
        assert!(fetch::is_allowed_url(&reqwest::Url::parse("https://objects.githubusercontent.com/abc").unwrap(), false));
        assert!(!fetch::is_allowed_url(&reqwest::Url::parse("https://evil.example.com/setup.exe").unwrap(), false));
        assert!(!fetch::is_allowed_url(&reqwest::Url::parse("http://github.com/a").unwrap(), false));
        assert!(!fetch::is_allowed_url(&reqwest::Url::parse("file:///C:/Windows/calc.exe").unwrap(), true));
    }

    #[test]
    fn 동일_버전_피드도_순번과_만료를_보존하고_304_만료_복구와_429를_구분한다() {
        let keys = keys::TrustedKeySet::from_base64(&[T1_PUB], &[]).unwrap();
        let now = feed::parse_utc_timestamp("2026-12-10T00:00:00Z").unwrap();

        // 동일 버전(1.0.1)에서도 release_seq=10과 expires_at이 보존된다.
        let same_ver = feed::parse_and_verify_feed_full(
            TEST_FEED_JSON.as_bytes(),
            TEST_FEED_SIG_T1,
            now,
            1,
            "1.0.1",
            UpdateBackend::NsisInstaller,
            &keys,
            true,
        )
        .unwrap();
        assert_eq!(same_ver.release_seq, 10);
        assert_eq!(same_ver.offer, None);

        // 해석된 태그 기준 .minisig URL 규칙
        assert_eq!(
            resolve_sig_url_for_tag(feed::FEED_SIG_URL, Some("v1.0.2"), false),
            "https://github.com/djqanrudgns12/screen-ink/releases/download/v1.0.2/latest-win-exe.json.minisig"
        );

        // 로컬 서버:
        // - /cdn?sig=signed123 -> 200+ETag
        // - /feed-429 -> 429 Retry-After
        // - /feed-500 -> 500 + Retry-After
        // - /latest-win-exe.json (hit):
        //   0: 302 -> /cdn?sig=signed123 (쿼리 포함 CDN 캐시 저장)
        //   1: 304 (.minisig 0회)
        //   2: 304 (응답 시점 만료 -> 캐시 304 거부)
        //   3: 200+ETag (무조건부 복구 GET)
        //   4: 200+ETag (만료 전 캐시 재적재)
        //   5, 6: 304 (수동 conditional=false 요청 -> If-None-Match 미전송 & 304 캐시 미적중)
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let stop_server = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let stop_srv = stop_server.clone();
        let seen_if_none_match = Arc::new(Mutex::new(Vec::<bool>::new()));
        let seen_ref = seen_if_none_match.clone();
        let server = std::thread::spawn(move || {
            let mut feed_hit = 0u32;
            while !stop_srv.load(Ordering::Acquire) {
                let Ok((mut stream, _)) = listener.accept() else { break };
                if stop_srv.load(Ordering::Acquire) {
                    break;
                }
                let mut req = [0u8; 2048];
                let n = stream.read(&mut req).unwrap_or(0);
                let req_str = String::from_utf8_lossy(&req[..n]);
                let first_line = req_str.lines().next().unwrap_or("");
                let path = first_line.split_whitespace().nth(1).unwrap_or("");
                if path == "/latest-win-exe.json" {
                    let has_inm = req_str.lines().any(|l| l.to_ascii_lowercase().starts_with("if-none-match:"));
                    seen_ref.lock().unwrap().push(has_inm);
                }
                let (status, extra_hdr, body): (&str, String, &[u8]) = if path.contains(".minisig") {
                    ("200 OK", String::new(), TEST_FEED_SIG_T1.as_bytes())
                } else if path.starts_with("/cdn") {
                    ("200 OK", "ETag: \"seq10\"\r\n".to_string(), TEST_FEED_JSON.as_bytes())
                } else if path == "/feed-429" {
                    ("429 Too Many Requests", "Retry-After: 120\r\n".to_string(), b"busy")
                } else if path == "/feed-500" {
                    ("500 Internal Server Error", "Retry-After: 45\r\n".to_string(), b"err")
                } else if path == "/latest-win-exe.json" {
                    let h = feed_hit;
                    feed_hit += 1;
                    match h {
                        0 => ("302 Found", format!("Location: http://{addr}/cdn?sig=signed123\r\n"), b""),
                        1 | 2 | 5 | 6 => ("304 Not Modified", "ETag: \"seq10\"\r\n".to_string(), b""),
                        _ => ("200 OK", "ETag: \"seq10\"\r\n".to_string(), TEST_FEED_JSON.as_bytes()),
                    }
                } else {
                    ("404 Not Found", String::new(), b"")
                };
                let resp = format!(
                    "HTTP/1.1 {status}\r\n{extra_hdr}Content-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                );
                let _ = stream.write_all(resp.as_bytes());
                if !body.is_empty() {
                    let _ = stream.write_all(body);
                }
            }
        });

        let feed_url = format!("http://{addr}/latest-win-exe.json");
        let sig_url = format!("http://{addr}/latest-win-exe.json.minisig");
        let cache = VerifiedFeedCache::new();

        // 1차 확인(hit 0 -> /cdn + .minisig): CDN 리디렉션 최종 URL에 ?sig=... 쿼리가 있어도 검증 캐시를 저장한다.
        let r1 = check_metadata_with(&feed_url, &sig_url, true, "1.0.0", 1, now, UpdateBackend::NsisInstaller, &keys, true, &cache, &|| true).unwrap();
        assert!(matches!(r1, WinFeedReply::Fresh { .. }));

        // 2차 확인(hit 1): 조건부 304 캐시 적중 (.minisig 미요청)
        let r2 = check_metadata_with(&feed_url, &sig_url, true, "1.0.0", 1, now, UpdateBackend::NsisInstaller, &keys, true, &cache, &|| true).unwrap();
        assert!(matches!(r2, WinFeedReply::NotModified { .. }));

        // 3차 확인(hit 2 -> 304 응답 도착 시점 만료 -> hit 3 무조건부 GET 복구): 요청 전에는 유효했지만 응답 시점에 만료됨
        let calls = std::sync::atomic::AtomicU32::new(0);
        let near_expiry = feed::parse_utc_timestamp("2027-06-02T00:00:00Z").unwrap();
        let err_exp = check_metadata_with_clock(
            &feed_url,
            &sig_url,
            true,
            "1.0.0",
            1,
            &|| if calls.fetch_add(1, Ordering::SeqCst) == 0 { now } else { near_expiry },
            UpdateBackend::NsisInstaller,
            &keys,
            true,
            &cache,
            &|| true,
        )
        .unwrap_err();
        assert!(matches!(err_exp, WinCheckError::InvalidFeed(_)));

        // 4차 확인(hit 4로 캐시 적재 뒤 수동 hit 5/6): 수동 무조건부 요청(conditional=false)은 If-None-Match를 보내지 않으며 304 캐시 적중도 금지한다.
        let r_reseed = check_metadata_with(&feed_url, &sig_url, true, "1.0.0", 1, now, UpdateBackend::NsisInstaller, &keys, true, &cache, &|| true).unwrap();
        assert!(matches!(r_reseed, WinFeedReply::Fresh { .. }));
        let err_manual_304 =
            check_metadata_with(&feed_url, &sig_url, true, "1.0.0", 1, now, UpdateBackend::NsisInstaller, &keys, false, &cache, &|| true).unwrap_err();
        assert!(matches!(err_manual_304, WinCheckError::Transport { status: Some(304), .. }));

        // 5차 확인(/feed-429): 429 Retry-After 구조화 반환
        let err_429 = check_metadata_with(
            &format!("http://{addr}/feed-429"),
            &sig_url,
            true,
            "1.0.0",
            1,
            now,
            UpdateBackend::NsisInstaller,
            &keys,
            false,
            &cache,
            &|| true,
        )
        .unwrap_err();
        assert!(matches!(err_429, WinCheckError::RateLimited { status: 429, retry_after: Some(ref r), .. } if r == "120"));

        // 6차 확인(/feed-500): 500 + Retry-After도 RateLimited로 분류
        let err_500 = check_metadata_with(
            &format!("http://{addr}/feed-500"),
            &sig_url,
            true,
            "1.0.0",
            1,
            now,
            UpdateBackend::NsisInstaller,
            &keys,
            false,
            &cache,
            &|| true,
        )
        .unwrap_err();
        assert!(matches!(err_500, WinCheckError::RateLimited { status: 500, retry_after: Some(ref r), .. } if r == "45"));

        stop_server.store(true, Ordering::Release);
        let _ = std::net::TcpStream::connect(addr);
        let _ = server.join();
        assert_eq!(*seen_if_none_match.lock().unwrap(), vec![false, true, true, false, false, false, false]);
    }

    #[test]
    fn 무헤더_502_제한_403_캡티브포털_html을_정확히_분류한다() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let server = std::thread::spawn(move || {
            for _ in 0..3 {
                let Ok((mut stream, _)) = listener.accept() else { break };
                let mut req = [0u8; 2048];
                let n = stream.read(&mut req).unwrap_or(0);
                let first = String::from_utf8_lossy(&req[..n]).lines().next().unwrap_or("").to_string();
                let (status, hdr, body): (&str, &str, &[u8]) = if first.contains("/502") {
                    ("502 Bad Gateway", "", b"bad gateway")
                } else if first.contains("/403-rl") {
                    ("403 Forbidden", "Retry-After: 75\r\n", b"rate limit")
                } else {
                    ("200 OK", "Content-Type: text/html; charset=utf-8\r\n", b"<!doctype html><html><body>Login</body></html>")
                };
                let resp = format!("HTTP/1.1 {status}\r\n{hdr}Content-Length: {}\r\nConnection: close\r\n\r\n", body.len());
                let _ = stream.write_all(resp.as_bytes());
                let _ = stream.write_all(body);
            }
        });

        let keys = keys::TrustedKeySet::from_base64(&[T1_PUB], &[]).unwrap();
        let now = feed::parse_utc_timestamp("2026-12-10T00:00:00Z").unwrap();
        let sig_url = format!("http://{addr}/latest-win-exe.json.minisig");
        let cache = VerifiedFeedCache::new();

        let err_502 = check_metadata_with(&format!("http://{addr}/502"), &sig_url, true, "1.0.0", 1, now, UpdateBackend::NsisInstaller, &keys, false, &cache, &|| true).unwrap_err();
        assert!(matches!(err_502, WinCheckError::Transport { status: Some(502), .. }));

        let err_403 = check_metadata_with(&format!("http://{addr}/403-rl"), &sig_url, true, "1.0.0", 1, now, UpdateBackend::NsisInstaller, &keys, false, &cache, &|| true).unwrap_err();
        assert!(matches!(err_403, WinCheckError::RateLimited { status: 403, retry_after: Some(ref r), .. } if r == "75"));

        let err_html = check_metadata_with(&format!("http://{addr}/portal"), &sig_url, true, "1.0.0", 1, now, UpdateBackend::NsisInstaller, &keys, false, &cache, &|| true).unwrap_err();
        assert!(matches!(err_html, WinCheckError::Transport { status: None, .. }));

        let _ = server.join();
    }

    #[test]
    fn 포터블_zip_authenticode_검증은_zip_자체에_winverifytrust를_부르지_않는다() {
        let dir = tempfile::tempdir().unwrap();
        let payload = b"FAKE-NSIS-INSTALLER-PAYLOAD-V101".repeat(64);
        assert_eq!(payload.len(), 2048);
        let fake_zip = dir.path().join("Shookshok_1.0.1_x64-portable.zip");
        fs::write(&fake_zip, &payload).unwrap();
        let keys = keys::TrustedKeySet::from_base64(&[T1_PUB], &[]).unwrap();
        // 유효한 minisign을 통과한 뒤 tar.exe 포터블 추출 오류로 멈춰야 하며 ZIP 자체 WinVerifyTrust 오류로 가지 않는다.
        let sig_err = verify::verify_downloaded_asset(
            &fake_zip,
            payload.len() as u64,
            TEST_NSIS_SHA,
            payload.len() as u64,
            TEST_NSIS_SHA,
            TEST_NSIS_SIG_1,
            "shookshok|win|nsis-x64|1.0.1|Shookshok_1.0.1_x64-setup.exe",
            &keys,
            true,
            &[],
            true,
        )
        .unwrap_err();
        assert!(sig_err.contains("Shookshok.exe"), "expected tar extraction failure, got {sig_err}");
        assert!(!sig_err.contains("Authenticode 서명 검증"));

        // 실제 ZIP에 무서명 Shookshok.exe를 담아 내부 PE에만 WinVerifyTrust가 호출됨을 검증한다.
        let inner_dir = dir.path().join("inner");
        fs::create_dir_all(&inner_dir).unwrap();
        fs::write(inner_dir.join("Shookshok.exe"), b"MZ-unsigned-pe").unwrap();
        let real_zip = dir.path().join("real-portable.zip");
        let zip_out = std::process::Command::new(r"C:\Windows\System32\tar.exe")
            .args(["-a", "-cf"])
            .arg(&real_zip)
            .arg("-C")
            .arg(&inner_dir)
            .arg("Shookshok.exe")
            .output()
            .unwrap();
        assert!(zip_out.status.success(), "tar.exe zip creation failed");
        let pe_err = verify::verify_portable_zip_authenticode(&real_zip, &[]).unwrap_err();
        assert!(pe_err.contains("Authenticode"), "expected WinVerifyTrust error on extracted PE, got {pe_err}");
    }

    #[test]
    fn 원자_교체는_기존_파일을_덮어쓰고_실패시_기존_파일을_보존한다() {
        let dir = tempfile::tempdir().unwrap();
        let dst = dir.path().join("installer.exe");
        let src = dir.path().join("installer.tmp");
        fs::write(&dst, b"old-binary").unwrap();
        fs::write(&src, b"new-binary").unwrap();

        replace_file_atomic(&src, &dst).unwrap();
        assert_eq!(fs::read(&dst).unwrap(), b"new-binary");
        assert!(!src.exists());

        let missing_src = dir.path().join("missing.tmp");
        assert!(replace_file_atomic(&missing_src, &dst).is_err());
        assert_eq!(fs::read(&dst).unwrap(), b"new-binary");
    }
}
