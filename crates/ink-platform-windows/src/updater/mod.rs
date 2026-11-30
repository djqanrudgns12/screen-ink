//! Windows `win-exe` 인앱 자동 업데이터(`exe-updater` feature 전용).
//! Store 빌드에서는 컴파일에서 완전히 제외된다.
pub mod apply_nsis;
pub mod feed;
pub mod fetch;
pub mod keys;
pub mod verify;

pub use feed::{DownloadProgress, OfferSource, OfferedUpdate};

use crate::{package, time};
use ink_domain::package::resolve_update_backend;
use std::fs;
use std::path::{Path, PathBuf};
use tempfile::Builder;

/// 현재 실행 파일·채널·저장 정책으로 Windows 업데이트 백엔드를 판정한다.
pub fn current_backend(current_exe: Option<&Path>) -> ink_domain::package::UpdateBackend {
    let channel = package::detect_channel();
    let exe_dir = current_exe.and_then(|p| p.parent()).unwrap_or_else(|| Path::new(""));
    let storage = ink_domain::package::resolve_storage_policy(channel, has_portable_marker_in(exe_dir)).mode;
    let is_nsis = current_exe.is_some_and(package::is_nsis_install);
    resolve_update_backend(channel, storage, is_nsis)
}

fn has_portable_marker_in(exe_dir: &Path) -> bool {
    exe_dir.join("Shookshok.portable").is_file() || exe_dir.join("shookshok.portable").is_file() || exe_dir.join("screen-ink.portable").is_file()
}

/// 피드와 동반 `.minisig`를 내려받아 서명·만료·순번·버전을 검증한 뒤 새 판 제안을 돌려준다.
pub fn check_metadata(current_version: &str, last_seen_seq: u64, enabled: impl Fn() -> bool) -> Result<Option<OfferedUpdate>, String> {
    if !enabled() {
        return Ok(None);
    }
    let exe = std::env::current_exe().ok();
    let backend = current_backend(exe.as_deref());
    log::info!("업데이트 피드 확인 시작 (현재 {current_version}, 저장된 순번 {last_seen_seq}, 백엔드 {backend:?})");
    let (feed_url, sig_url, allow_local) = feed::resolve_feed_urls()?;
    let feed_bytes = fetch::fetch_small(&feed_url, allow_local)?;
    let sig_bytes = fetch::fetch_small(&sig_url, allow_local)?;
    let sig_text = String::from_utf8(sig_bytes).map_err(|_| "피드 서명이 UTF-8 형식이 아니에요".to_string())?;
    if !enabled() {
        return Ok(None);
    }
    feed::parse_and_verify_feed(
        &feed_bytes,
        &sig_text,
        time::unix_now(),
        last_seen_seq,
        current_version,
        backend,
        &keys::TrustedKeySet::builtin(),
        allow_local,
    )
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
    mut on_progress: impl FnMut(DownloadProgress),
    on_verifying: impl FnOnce(),
) -> Result<PathBuf, String> {
    let (_, _, allow_local) = feed::resolve_feed_urls()?;
    download_and_verify_asset_with(
        spec,
        allow_local,
        &keys::TrustedKeySet::builtin(),
        verify::ALLOWED_CERT_SHA256_THUMBPRINTS,
        &enabled,
        &mut on_progress,
        on_verifying,
    )
}

pub fn download_and_verify_asset_with(
    spec: &AssetDownloadSpec<'_>,
    allow_local: bool,
    keys: &keys::TrustedKeySet,
    allowed_thumbprints: &[&str],
    enabled: &dyn Fn() -> bool,
    on_progress: &mut dyn FnMut(DownloadProgress),
    on_verifying: impl FnOnce(),
) -> Result<PathBuf, String> {
    if !enabled() {
        return Err("업데이트 내려받기가 취소됐어요".into());
    }
    fs::create_dir_all(spec.cache).map_err(|e| format!("캐시 폴더 생성 실패: {e}"))?;
    let ext = if spec.filename.ends_with(".zip") { ".zip" } else { ".exe" };
    let tmp = Builder::new()
        .prefix("update-")
        .suffix(ext)
        .tempfile_in(spec.cache)
        .map_err(|e| format!("임시 파일 생성 실패: {e}"))?
        .into_temp_path();

    let (actual_size, actual_sha) = fetch::download_stream(spec.url, &tmp, spec.size, allow_local, enabled, on_progress)?;
    on_verifying();
    let expected_comment = feed::asset_trusted_comment(spec.target, spec.version, spec.filename);
    verify::verify_downloaded_asset(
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
    )?;

    let final_path = spec.cache.join(spec.filename);
    let _ = fs::remove_file(&final_path);
    tmp.persist(&final_path).map_err(|e| format!("검증 완료 파일 저장 실패: {e}"))?;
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

    #[test]
    fn 폐기된_키와_변조된_피드는_거부한다() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("sample.bin");
        fs::write(&path, b"sample").unwrap();
        let sha = apply_nsis::sha256_file(&path).unwrap();
        assert_eq!(sha, "af2bdbe1aa9b6ec1e2ade1d694f41fc71a831d0268e9891562113d8a62add1bf");

        // 테스트 전용 임시 키쌍(T1, T2)과 Node minisign.mjs 교차 서명 벡터(프로덕션 K1/K2 미사용)
        const T1_PUB: &str = "RWRDWiXfuC+sDigbggEIw+VQnMrqua9qBs7JaXfocsaWPviRor5L9IV3";
        const T1_ID: &str = "435a25dfb82fac0e";
        const T2_PUB: &str = "RWTieZGKN4xbvjLzd/f0x0TP6jsAwspV4L++wlyx4a9xEVlCDK9IkA37";

        const NSIS_SIG_1: &str = "untrusted comment: signature from shookshok updater key\nRURDWiXfuC+sDpRKJYyF+U5IAxDDD1IJAPlpmFJ1AZBw1BYAebF1WqSd6hC4VGnKl8rMUejsyOww6B3MX4CCSDyvOtK2RXMHqQc=\ntrusted comment: shookshok|win|nsis-x64|1.0.1|Shookshok_1.0.1_x64-setup.exe\nUtVPecix4hUYEKX9H0V/h4aACN2JeWdmXHSW/ua7nVO0xd5FXnBLtAEf4S3zYWzO5QA/eYpjJ2Kduc/Bq3iWDA==\n";
        const PORT_SIG_1: &str = "untrusted comment: signature from shookshok updater key\nRURDWiXfuC+sDufXBjtE68NII09KtnMI3+FGCVb5fZBBvF4r0ZLYG8Axwgnl/XUM6L4BUMnioF0yuDOT4qGzVc9laZNsTIonvwk=\ntrusted comment: shookshok|win|portable-x64|1.0.1|Shookshok_1.0.1_x64-portable.zip\nrXW9XUbNbhjDhJHxnfwiDktsqD7xwPBaG+b9s7hidL7pq2iudHndzarVOJ3STWiy8Bzuj5NRfR65uHCEtaShCQ==\n";
        const FEED_JSON: &str = r#"{"schema":1,"product":"shookshok","os":"windows","release_seq":10,"version":"1.0.1","pub_date":"2026-12-01T00:00:00Z","expires_at":"2027-06-01T00:00:00Z","min_inapp_version":"0.5.0","authenticode_policy":"optional","notes":["!핵심 1","변경 1"],"notes_en":["!Highlight 1","Change 1"],"release_url":"https://github.com/djqanrudgns12/screen-ink/releases/tag/v1.0.1","assets":{"nsis-x64":{"filename":"Shookshok_1.0.1_x64-setup.exe","url":"http://127.0.0.1:PORT/Shookshok_1.0.1_x64-setup.exe","size":2048,"sha256":"e59b1b1810180eba638f89c5ca8b6c479c15cc1e42ba256bd6e7539793fad8ad","signature":"untrusted comment: signature from shookshok updater key\nRURDWiXfuC+sDpRKJYyF+U5IAxDDD1IJAPlpmFJ1AZBw1BYAebF1WqSd6hC4VGnKl8rMUejsyOww6B3MX4CCSDyvOtK2RXMHqQc=\ntrusted comment: shookshok|win|nsis-x64|1.0.1|Shookshok_1.0.1_x64-setup.exe\nUtVPecix4hUYEKX9H0V/h4aACN2JeWdmXHSW/ua7nVO0xd5FXnBLtAEf4S3zYWzO5QA/eYpjJ2Kduc/Bq3iWDA==\n"},"portable-x64":{"filename":"Shookshok_1.0.1_x64-portable.zip","url":"http://127.0.0.1:PORT/Shookshok_1.0.1_x64-portable.zip","size":1664,"sha256":"abe25350ef7912b679198a0ef7f479860f24faafa050d70372e4ff240fd6de35","signature":"untrusted comment: signature from shookshok updater key\nRURDWiXfuC+sDufXBjtE68NII09KtnMI3+FGCVb5fZBBvF4r0ZLYG8Axwgnl/XUM6L4BUMnioF0yuDOT4qGzVc9laZNsTIonvwk=\ntrusted comment: shookshok|win|portable-x64|1.0.1|Shookshok_1.0.1_x64-portable.zip\nrXW9XUbNbhjDhJHxnfwiDktsqD7xwPBaG+b9s7hidL7pq2iudHndzarVOJ3STWiy8Bzuj5NRfR65uHCEtaShCQ==\n"}}}"#;
        const FEED_SIG_T1: &str = "untrusted comment: signature from shookshok updater key\nRURDWiXfuC+sDlqgAH0K3uB+BvJajcym+K2+P2ZOrV3d2YKIz7eRP4hna/24gyIPsb7j4XLzWX8yxkO7W5/JJ0QDAgfNdizf6g4=\ntrusted comment: shookshok|win|feed|10|1.0.1\nujPx59CXYhwE5Tw6i0GLEpncJP1ZtnB6ZED3WwbiZleg4M/nSNtCDvTVI1CetXKlIc2zaTIYhrCl+SvmdMRJDw==\n";
        const FEED_SIG_T2: &str = "untrusted comment: signature from shookshok updater key\nRUTieZGKN4xbvq6dbZbsW35xfjz6bq4vUbmirbew4m/MB9AazCD928EP8nWnN4yNsXLvW9mJCUQb2TITL+rsWgase59oGH9TsQg=\ntrusted comment: shookshok|win|feed|10|1.0.1\ndl9YxeCuJ9OI5omcUWo2vXELbhsTphHlC7BnG4hNv1MYPxKUZV4kbsFAAgIKnWp1TL/2v7HxaldUncDufe/6AQ==\n";
        const FEED_SIG_BAD_COMMENT: &str = "untrusted comment: signature from shookshok updater key\nRURDWiXfuC+sDlqgAH0K3uB+BvJajcym+K2+P2ZOrV3d2YKIz7eRP4hna/24gyIPsb7j4XLzWX8yxkO7W5/JJ0QDAgfNdizf6g4=\ntrusted comment: shookshok|win|feed|9|1.0.1\n4zljN8qwkDqJl3jEu1QHEx5gmxYoTz0JnzeolAUR/NxuPRWkSKxLKongfdJvfzFYgL7A/QvGkH5G7y2oCgZrDQ==\n";
        const MIN_FEED_JSON: &str = r#"{"schema":1,"product":"shookshok","os":"windows","release_seq":10,"version":"1.0.1","pub_date":"2026-12-01T00:00:00Z","expires_at":"2027-06-01T00:00:00Z","min_inapp_version":"1.0.1","authenticode_policy":"optional","notes":["!핵심 1","변경 1"],"notes_en":["!Highlight 1","Change 1"],"release_url":"https://github.com/djqanrudgns12/screen-ink/releases/tag/v1.0.1","assets":{"nsis-x64":{"filename":"Shookshok_1.0.1_x64-setup.exe","url":"http://127.0.0.1:PORT/Shookshok_1.0.1_x64-setup.exe","size":2048,"sha256":"e59b1b1810180eba638f89c5ca8b6c479c15cc1e42ba256bd6e7539793fad8ad","signature":"untrusted comment: signature from shookshok updater key\nRURDWiXfuC+sDpRKJYyF+U5IAxDDD1IJAPlpmFJ1AZBw1BYAebF1WqSd6hC4VGnKl8rMUejsyOww6B3MX4CCSDyvOtK2RXMHqQc=\ntrusted comment: shookshok|win|nsis-x64|1.0.1|Shookshok_1.0.1_x64-setup.exe\nUtVPecix4hUYEKX9H0V/h4aACN2JeWdmXHSW/ua7nVO0xd5FXnBLtAEf4S3zYWzO5QA/eYpjJ2Kduc/Bq3iWDA==\n"},"portable-x64":{"filename":"Shookshok_1.0.1_x64-portable.zip","url":"http://127.0.0.1:PORT/Shookshok_1.0.1_x64-portable.zip","size":1664,"sha256":"abe25350ef7912b679198a0ef7f479860f24faafa050d70372e4ff240fd6de35","signature":"untrusted comment: signature from shookshok updater key\nRURDWiXfuC+sDufXBjtE68NII09KtnMI3+FGCVb5fZBBvF4r0ZLYG8Axwgnl/XUM6L4BUMnioF0yuDOT4qGzVc9laZNsTIonvwk=\ntrusted comment: shookshok|win|portable-x64|1.0.1|Shookshok_1.0.1_x64-portable.zip\nrXW9XUbNbhjDhJHxnfwiDktsqD7xwPBaG+b9s7hidL7pq2iudHndzarVOJ3STWiy8Bzuj5NRfR65uHCEtaShCQ==\n"}}}"#;
        const MIN_FEED_SIG_T1: &str = "untrusted comment: signature from shookshok updater key\nRURDWiXfuC+sDg6ffLWjw3aviEUJIN8qrFINQwi/HBjI5HpYHER9qgILV5MXs14unebXYfHDxYfJZCd4X/Rj6wfBEbKvduEHGg0=\ntrusted comment: shookshok|win|feed|10|1.0.1\nUwRC6/tNFJE65Fjfk0FwYNs/K86yijz+WqoORofQ9aV2UVX9FJQ1/yLfWJ9In3Khp0X//yWhGhmpY6W0jheDDw==\n";
        const BAD_URL_JSON: &str = r#"{"schema":1,"product":"shookshok","os":"windows","release_seq":10,"version":"1.0.1","pub_date":"2026-12-01T00:00:00Z","expires_at":"2027-06-01T00:00:00Z","min_inapp_version":"0.5.0","authenticode_policy":"optional","notes":["!핵심 1","변경 1"],"notes_en":["!Highlight 1","Change 1"],"release_url":"https://github.com/djqanrudgns12/screen-ink/releases/tag/v1.0.1","assets":{"nsis-x64":{"filename":"Shookshok_1.0.1_x64-setup.exe","url":"https://evil.example.com/Shookshok_1.0.1_x64-setup.exe","size":2048,"sha256":"e59b1b1810180eba638f89c5ca8b6c479c15cc1e42ba256bd6e7539793fad8ad","signature":"untrusted comment: signature from shookshok updater key\nRURDWiXfuC+sDpRKJYyF+U5IAxDDD1IJAPlpmFJ1AZBw1BYAebF1WqSd6hC4VGnKl8rMUejsyOww6B3MX4CCSDyvOtK2RXMHqQc=\ntrusted comment: shookshok|win|nsis-x64|1.0.1|Shookshok_1.0.1_x64-setup.exe\nUtVPecix4hUYEKX9H0V/h4aACN2JeWdmXHSW/ua7nVO0xd5FXnBLtAEf4S3zYWzO5QA/eYpjJ2Kduc/Bq3iWDA==\n"},"portable-x64":{"filename":"Shookshok_1.0.1_x64-portable.zip","url":"http://127.0.0.1:PORT/Shookshok_1.0.1_x64-portable.zip","size":1664,"sha256":"abe25350ef7912b679198a0ef7f479860f24faafa050d70372e4ff240fd6de35","signature":"untrusted comment: signature from shookshok updater key\nRURDWiXfuC+sDufXBjtE68NII09KtnMI3+FGCVb5fZBBvF4r0ZLYG8Axwgnl/XUM6L4BUMnioF0yuDOT4qGzVc9laZNsTIonvwk=\ntrusted comment: shookshok|win|portable-x64|1.0.1|Shookshok_1.0.1_x64-portable.zip\nrXW9XUbNbhjDhJHxnfwiDktsqD7xwPBaG+b9s7hidL7pq2iudHndzarVOJ3STWiy8Bzuj5NRfR65uHCEtaShCQ==\n"}}}"#;
        const BAD_URL_SIG_T1: &str = "untrusted comment: signature from shookshok updater key\nRURDWiXfuC+sDiXVzN6VX6ByQd/FUW9zBjL8PUWBhhhovzfcuTNrST5hw9Aa8et9qQYIhdZG8UPaN4V39zII2sKuE1w8lcmsXA4=\ntrusted comment: shookshok|win|feed|10|1.0.1\nn7x9R2DlxwXcqt6DvC30mjDe4Iezqsy+pjZjEVJmGdF1YKLPxBEKD2lovxlGtoGU+5Qgche2Q4OUH3D8XVFWDw==\n";

        let _ = (NSIS_SIG_1, PORT_SIG_1);
        let keys = keys::TrustedKeySet::from_base64(&[T1_PUB, T2_PUB], &[]).unwrap();
        let now = feed::parse_utc_timestamp("2026-12-10T00:00:00Z").unwrap();
        let backend_nsis = ink_domain::package::UpdateBackend::NsisInstaller;
        let backend_port = ink_domain::package::UpdateBackend::PortableGuide;

        // 1. T1 유효 서명 -> ExeInstaller
        let offered = feed::parse_and_verify_feed(FEED_JSON.as_bytes(), FEED_SIG_T1, now, 1, "1.0.0", backend_nsis, &keys, true)
            .unwrap()
            .unwrap();
        assert_eq!(offered.version, "1.0.1");
        assert!(matches!(offered.source, OfferSource::ExeInstaller { .. }));
        assert_eq!(offered.highlights, vec!["핵심 1"]);
        assert_eq!(offered.changes, vec!["변경 1"]);
        assert_eq!(offered.highlights_en, vec!["Highlight 1"]);

        // 2. T2 예비 키 -> 정상 통과
        let offered_t2 = feed::parse_and_verify_feed(FEED_JSON.as_bytes(), FEED_SIG_T2, now, 1, "1.0.0", backend_nsis, &keys, true).unwrap();
        assert!(offered_t2.is_some());

        // 3. PortableGuide -> PortableZip
        let offered_p = feed::parse_and_verify_feed(FEED_JSON.as_bytes(), FEED_SIG_T1, now, 1, "1.0.0", backend_port, &keys, true)
            .unwrap()
            .unwrap();
        assert!(matches!(offered_p.source, OfferSource::PortableZip { .. }));

        // 4. 폐기된 키(T1) 거부
        let revoked = keys::TrustedKeySet::from_base64(&[T1_PUB, T2_PUB], &[T1_ID]).unwrap();
        assert!(feed::parse_and_verify_feed(FEED_JSON.as_bytes(), FEED_SIG_T1, now, 1, "1.0.0", backend_nsis, &revoked, true).is_err());

        // 5. 본문 1바이트 변조 거부
        let mut tampered = FEED_JSON.as_bytes().to_vec();
        tampered[10] ^= 0x01;
        assert!(feed::parse_and_verify_feed(&tampered, FEED_SIG_T1, now, 1, "1.0.0", backend_nsis, &keys, true).is_err());

        // 6. trusted comment 불일치 거부
        assert!(feed::parse_and_verify_feed(FEED_JSON.as_bytes(), FEED_SIG_BAD_COMMENT, now, 1, "1.0.0", backend_nsis, &keys, true).is_err());

        // 7. 만료 피드 거부
        let expired_now = feed::parse_utc_timestamp("2027-06-02T00:00:00Z").unwrap();
        assert!(feed::parse_and_verify_feed(FEED_JSON.as_bytes(), FEED_SIG_T1, expired_now, 1, "1.0.0", backend_nsis, &keys, true).is_err());

        // 8. 순번 롤백 거부
        assert!(feed::parse_and_verify_feed(FEED_JSON.as_bytes(), FEED_SIG_T1, now, 11, "1.0.0", backend_nsis, &keys, true).is_err());

        // 9. 동일/하위 버전 -> None
        assert_eq!(feed::parse_and_verify_feed(FEED_JSON.as_bytes(), FEED_SIG_T1, now, 1, "1.0.1", backend_nsis, &keys, true).unwrap(), None);
        assert_eq!(feed::parse_and_verify_feed(FEED_JSON.as_bytes(), FEED_SIG_T1, now, 1, "1.0.2", backend_nsis, &keys, true).unwrap(), None);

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
        verify::verify_downloaded_asset(&nsis_path, actual_size, &actual_sha, size, &sha256, &signature, &comment, &keys, false, &[]).unwrap();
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
}
