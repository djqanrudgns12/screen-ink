//! Windows `win-exe` 정적 피드(`latest-win-exe.json`) 스키마·검증·버전 비교.
use super::keys::TrustedKeySet;
use ink_domain::package::UpdateBackend;
use serde::Deserialize;
use std::collections::HashMap;

pub const FEED_URL: &str = "https://github.com/djqanrudgns12/screen-ink/releases/latest/download/latest-win-exe.json";
pub const FEED_SIG_URL: &str = "https://github.com/djqanrudgns12/screen-ink/releases/latest/download/latest-win-exe.json.minisig";
pub const ASSETS_PREFIX: &str = "https://github.com/djqanrudgns12/screen-ink/releases/download/";
pub const RELEASES_PAGE_URL: &str = "https://github.com/djqanrudgns12/screen-ink/releases/latest";
pub const MAX_FEED_BYTES: usize = 256 * 1024;
pub const MAX_ASSET_BYTES: u64 = 128 * 1024 * 1024;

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

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AuthenticodePolicy {
    #[default]
    Optional,
    Required,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct FeedAsset {
    pub filename: String,
    pub url: String,
    pub size: u64,
    pub sha256: String,
    pub signature: String,
}

#[derive(Clone, Debug, Deserialize)]
pub struct WinExeFeed {
    pub schema: u32,
    pub product: String,
    pub os: String,
    pub release_seq: u64,
    pub version: String,
    pub pub_date: String,
    pub expires_at: String,
    #[serde(default)]
    pub min_inapp_version: Option<String>,
    #[serde(default)]
    pub authenticode_policy: AuthenticodePolicy,
    #[serde(default)]
    pub notes: FeedNotes,
    #[serde(default)]
    pub notes_en: FeedNotes,
    #[serde(default)]
    pub note_items: Vec<FeedNoteItem>,
    #[serde(default)]
    pub note_items_en: Vec<FeedNoteItem>,
    #[serde(default)]
    pub total_changes: Option<u32>,
    #[serde(default)]
    pub release_url: Option<String>,
    pub assets: HashMap<String, FeedAsset>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OfferSource {
    ExeInstaller {
        target: String,
        filename: String,
        url: String,
        size: u64,
        sha256: String,
        signature: String,
        require_authenticode: bool,
    },
    PortableZip {
        target: String,
        filename: String,
        url: String,
        size: u64,
        sha256: String,
        signature: String,
        require_authenticode: bool,
    },
    NoticeOnly,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OfferedUpdate {
    pub release_seq: u64,
    pub expires_at: u64,
    pub version: String,
    pub release_date: Option<String>,
    pub size_bytes: Option<u64>,
    pub release_url: String,
    pub highlights: Vec<String>,
    pub changes: Vec<String>,
    pub highlights_en: Vec<String>,
    pub changes_en: Vec<String>,
    pub note_items: Vec<FeedNoteItem>,
    pub note_items_en: Vec<FeedNoteItem>,
    pub total_changes: Option<u32>,
    pub source: OfferSource,
}

impl OfferedUpdate {
    /// 같은 버전 내 자산 교체까지 구분하기 위한 안정적 자산 식별자.
    pub fn asset_identity(&self) -> String {
        match &self.source {
            OfferSource::ExeInstaller { target, sha256, .. } | OfferSource::PortableZip { target, sha256, .. } => {
                let prefix_len = sha256.len().min(12);
                format!("{target}:{}", &sha256[..prefix_len])
            }
            OfferSource::NoticeOnly => "notice".to_string(),
        }
    }

    /// 스케줄러·UI 간 원자 일치를 보장하는 후보 고유 ID.
    pub fn offer_id(&self) -> String {
        format!("win:{}:{}:{}", self.release_seq, self.version, self.asset_identity())
    }
}

/// 서명·만료·순번 검증이 끝난 전체 피드 결과(`next_ver <= cur_ver`여도 `release_seq`·`expires_at`을 보존한다).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ValidatedFeed {
    pub release_seq: u64,
    pub expires_at: u64,
    pub version: String,
    pub offer: Option<OfferedUpdate>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DownloadProgress {
    pub percent: u8,
    pub downloaded_bytes: u64,
    pub total_bytes: u64,
    pub speed_bytes_per_sec: u64,
    pub eta_seconds: Option<u64>,
}

pub fn parse_version(text: &str) -> Result<[u16; 4], String> {
    let mut out = [0u16; 4];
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
    format!("https://github.com/djqanrudgns12/screen-ink/releases/tag/v{clean}")
}

fn sanitize_release_url(raw: Option<String>, ver: &str) -> String {
    match raw {
        Some(url) if url.starts_with("https://github.com/djqanrudgns12/screen-ink/") && !url.contains("..") && !url.chars().any(char::is_whitespace) => url,
        _ => default_release_url(ver),
    }
}

/// Howard Hinnant civil-from-days 역산식으로 ISO-8601 UTC 문자열(`YYYY-MM-DDTHH:MM:SSZ` 또는 `YYYY-MM-DD`)을 Unix 초로 변환한다.
pub fn parse_utc_timestamp(raw: &str) -> Option<u64> {
    let s = raw.trim();
    let (date_part, time_part) = match s.split_once('T') {
        Some((d, t)) => (d, t.strip_suffix('Z')?),
        None => (s, "23:59:59"),
    };
    let mut d_it = date_part.split('-');
    let year: i64 = d_it.next()?.parse().ok()?;
    let month: i64 = d_it.next()?.parse().ok()?;
    let day: i64 = d_it.next()?.parse().ok()?;
    if d_it.next().is_some() || !(1970..=9999).contains(&year) || !(1..=12).contains(&month) || !(1..=31).contains(&day) {
        return None;
    }
    let mut t_it = time_part.split(':');
    let hour: i64 = t_it.next()?.parse().ok()?;
    let min: i64 = t_it.next()?.parse().ok()?;
    let sec_str = t_it.next()?;
    let sec: i64 = sec_str.split('.').next()?.parse().ok()?;
    if t_it.next().is_some() || !(0..=23).contains(&hour) || !(0..=59).contains(&min) || !(0..=59).contains(&sec) {
        return None;
    }
    let y = year.checked_sub(if month <= 2 { 1 } else { 0 })?;
    let era = if y >= 0 { y } else { y.checked_sub(399)? } / 400;
    let yoe = y.checked_sub(era.checked_mul(400)?)?;
    let m = month;
    let doy = (153 * (m + if m > 2 { -3 } else { 9 }) + 2) / 5 + day - 1;
    let doe = yoe.checked_mul(365)? + yoe / 4 - yoe / 100 + doy;
    let days = era.checked_mul(146_097)?.checked_add(doe)?.checked_sub(719_468)?;
    let total = days
        .checked_mul(86_400)?
        .checked_add(hour.checked_mul(3_600)?)?
        .checked_add(min.checked_mul(60)?)?
        .checked_add(sec)?;
    (total >= 0).then_some(total as u64)
}

pub fn resolve_feed_urls() -> Result<(String, String, bool), String> {
    if let Ok(custom) = std::env::var("SCREEN_INK_UPDATE_FEED") {
        let trimmed = custom.trim();
        if !trimmed.is_empty() {
            let is_local = trimmed.starts_with("http://127.0.0.1:") || trimmed.starts_with("http://localhost:");
            let is_repo = trimmed.starts_with("https://github.com/djqanrudgns12/screen-ink/");
            if !is_local && !is_repo {
                return Err("허용되지 않은 SCREEN_INK_UPDATE_FEED 주소예요".into());
            }
            let sig = format!("{trimmed}.minisig");
            return Ok((trimmed.to_string(), sig, is_local));
        }
    }
    Ok((FEED_URL.into(), FEED_SIG_URL.into(), false))
}

fn valid_filename(name: &str, ext: &str) -> bool {
    name.ends_with(ext)
        && !name.contains("..")
        && !name.is_empty()
        && name.bytes().all(|c| c.is_ascii_alphanumeric() || b"-_.".contains(&c))
}

fn valid_asset_url(url: &str, version: &str, filename: &str, allow_local: bool) -> bool {
    if allow_local && (url.starts_with("http://127.0.0.1:") || url.starts_with("http://localhost:")) {
        return url.ends_with(&format!("/{filename}")) && !url.contains("..");
    }
    let clean_ver = version.trim().trim_start_matches(['v', 'V']);
    url == format!("{ASSETS_PREFIX}v{clean_ver}/{filename}")
}

fn validate_asset(asset: &FeedAsset, version: &str, expected_ext: &str, allow_local: bool) -> Result<(), String> {
    if !valid_filename(&asset.filename, expected_ext) {
        return Err("설치 파일 이름 형식이 올바르지 않아요".into());
    }
    if !valid_asset_url(&asset.url, version, &asset.filename, allow_local) {
        return Err("허용된 공식 릴리스 다운로드 주소가 아니에요".into());
    }
    if asset.size == 0 || asset.size > MAX_ASSET_BYTES {
        return Err("설치 파일 크기가 허용 범위를 벗어났어요".into());
    }
    if asset.sha256.len() != 64 || !asset.sha256.bytes().all(|c| c.is_ascii_hexdigit()) {
        return Err("SHA-256 해시 형식이 잘못됐어요".into());
    }
    if asset.signature.trim().is_empty() {
        return Err("설치 파일 minisign 서명이 비어 있어요".into());
    }
    Ok(())
}

pub fn asset_trusted_comment(target: &str, version: &str, filename: &str) -> String {
    let clean_ver = version.trim().trim_start_matches(['v', 'V']);
    format!("shookshok|win|{target}|{clean_ver}|{filename}")
}

/// 피드 바이트의 서명을 먼저 검증한 뒤 JSON 파싱·만료·순번·버전·자산 규칙을 검사하고 `ValidatedFeed`를 반환한다.
#[allow(clippy::too_many_arguments)]
pub fn parse_and_verify_feed_full(
    feed_bytes: &[u8],
    sig_text: &str,
    now_unix: u64,
    last_seen_seq: u64,
    current_version: &str,
    backend: UpdateBackend,
    keys: &TrustedKeySet,
    allow_local_urls: bool,
) -> Result<ValidatedFeed, String> {
    if backend == UpdateBackend::Store {
        return Err("Microsoft Store에서 업데이트를 관리해요".into());
    }
    if feed_bytes.is_empty() || feed_bytes.len() > MAX_FEED_BYTES {
        return Err("업데이트 피드 크기가 허용 범위를 벗어났어요".into());
    }
    let verified_comment = keys.verify_bytes(feed_bytes, sig_text, |comment| {
        if comment.starts_with("shookshok|win|feed|") {
            Ok(())
        } else {
            Err("피드 서명 대상 표시가 올바르지 않아요".into())
        }
    })?;

    let feed: WinExeFeed = serde_json::from_slice(feed_bytes).map_err(|e| format!("업데이트 목록 형식 오류: {e}"))?;
    let clean_ver = feed.version.trim().trim_start_matches(['v', 'V']).to_string();
    let expected_comment = format!("shookshok|win|feed|{}|{}", feed.release_seq, clean_ver);
    if verified_comment != expected_comment {
        return Err("피드 서명의 순번 또는 버전이 본문과 일치하지 않아요".into());
    }
    if feed.schema != 1 || feed.product != "shookshok" || feed.os != "windows" {
        return Err("지원하지 않는 업데이트 피드 대상이에요".into());
    }
    let expires = parse_utc_timestamp(&feed.expires_at).ok_or_else(|| "피드 만료 시각 형식이 잘못됐어요".to_string())?;
    if now_unix > expires {
        return Err("업데이트 피드 유효 기간이 지났어요".into());
    }
    if feed.release_seq < last_seen_seq {
        return Err("이전 릴리스 순번으로 되돌리는 피드는 거부해요".into());
    }

    let next_ver = parse_version(&feed.version)?;
    let cur_ver = parse_version(current_version)?;
    if next_ver <= cur_ver {
        return Ok(ValidatedFeed {
            release_seq: feed.release_seq,
            expires_at: expires,
            version: clean_ver,
            offer: None,
        });
    }

    let release_date = Some(feed.pub_date.split('T').next().unwrap_or(&feed.pub_date).to_string());
    let release_url = sanitize_release_url(feed.release_url, &feed.version);
    let (highlights, changes) = feed.notes.split();
    let (highlights_en, changes_en) = feed.notes_en.split();
    let note_items = sanitize_note_items(feed.note_items);
    let note_items_en = sanitize_note_items(feed.note_items_en);
    let total_changes = feed.total_changes;

    let below_min = match feed.min_inapp_version.as_deref() {
        Some(min_v) => cur_ver < parse_version(min_v)?,
        None => false,
    };
    let require_authenticode = cfg!(feature = "require-authenticode") || feed.authenticode_policy == AuthenticodePolicy::Required;

    let (source, size_bytes) = if below_min || backend == UpdateBackend::NoticeOnly {
        (OfferSource::NoticeOnly, None)
    } else if backend == UpdateBackend::NsisInstaller {
        let target = "nsis-x64";
        let asset = feed.assets.get(target).ok_or_else(|| "Windows 설치본 항목이 피드에 없어요".to_string())?;
        validate_asset(asset, &feed.version, ".exe", allow_local_urls)?;
        (
            OfferSource::ExeInstaller {
                target: target.into(),
                filename: asset.filename.clone(),
                url: asset.url.clone(),
                size: asset.size,
                sha256: asset.sha256.to_ascii_lowercase(),
                signature: asset.signature.clone(),
                require_authenticode,
            },
            Some(asset.size),
        )
    } else {
        let target = "portable-x64";
        let asset = feed.assets.get(target).ok_or_else(|| "포터블 ZIP 항목이 피드에 없어요".to_string())?;
        validate_asset(asset, &feed.version, ".zip", allow_local_urls)?;
        (
            OfferSource::PortableZip {
                target: target.into(),
                filename: asset.filename.clone(),
                url: asset.url.clone(),
                size: asset.size,
                sha256: asset.sha256.to_ascii_lowercase(),
                signature: asset.signature.clone(),
                require_authenticode,
            },
            Some(asset.size),
        )
    };

    Ok(ValidatedFeed {
        release_seq: feed.release_seq,
        expires_at: expires,
        version: clean_ver.clone(),
        offer: Some(OfferedUpdate {
            release_seq: feed.release_seq,
            expires_at: expires,
            version: clean_ver,
            release_date,
            size_bytes,
            release_url,
            highlights,
            changes,
            highlights_en,
            changes_en,
            note_items,
            note_items_en,
            total_changes,
            source,
        }),
    })
}

fn sanitize_note_items(items: Vec<FeedNoteItem>) -> Vec<FeedNoteItem> {
    items
        .into_iter()
        .filter_map(|item| {
            let category = item.category.trim().to_ascii_lowercase();
            let title = item.title.trim().to_string();
            let summary = item.summary.trim().to_string();
            if title.is_empty() && summary.is_empty() {
                return None;
            }
            let norm_cat = match category.as_str() {
                "feature" | "polish" | "speed" | "fix" => category,
                _ => "polish".to_string(),
            };
            Some(FeedNoteItem {
                category: norm_cat,
                title,
                summary,
            })
        })
        .take(5)
        .collect()
}

/// 피드 바이트의 서명을 먼저 검증한 뒤 새 판 제안만 돌려준다(기존 호환 래퍼).
#[allow(clippy::too_many_arguments)]
pub fn parse_and_verify_feed(
    feed_bytes: &[u8],
    sig_text: &str,
    now_unix: u64,
    last_seen_seq: u64,
    current_version: &str,
    backend: UpdateBackend,
    keys: &TrustedKeySet,
    allow_local_urls: bool,
) -> Result<Option<OfferedUpdate>, String> {
    parse_and_verify_feed_full(
        feed_bytes,
        sig_text,
        now_unix,
        last_seen_seq,
        current_version,
        backend,
        keys,
        allow_local_urls,
    )
    .map(|v| v.offer)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_asset(size: u64) -> FeedAsset {
        FeedAsset {
            filename: "Shookshok_2.0.5_x64-setup.exe".into(),
            url: format!("{ASSETS_PREFIX}v2.0.5/Shookshok_2.0.5_x64-setup.exe"),
            size,
            sha256: "a".repeat(64),
            signature: "untrusted comment: sig\nsigbody\n".into(),
        }
    }

    #[test]
    fn 자산_크기_상한은_128mib로_허용되고_초과나_0은_거부한다() {
        assert_eq!(MAX_ASSET_BYTES, 128 * 1024 * 1024);
        assert!(validate_asset(&sample_asset(0), "2.0.5", ".exe", false).is_err());
        assert!(validate_asset(&sample_asset(64 * 1024 * 1024 + 1), "2.0.5", ".exe", false).is_ok());
        assert!(validate_asset(&sample_asset(MAX_ASSET_BYTES), "2.0.5", ".exe", false).is_ok());
        assert!(validate_asset(&sample_asset(MAX_ASSET_BYTES + 1), "2.0.5", ".exe", false).is_err());
    }

    #[test]
    fn 선택적_note_items_필드는_있으면_정규화되고_없어도_하위_호환된다() {
        let json = r#"{
            "schema": 1,
            "product": "shookshok",
            "os": "windows",
            "release_seq": 10,
            "version": "2.0.6",
            "pub_date": "2026-12-10T00:00:00Z",
            "expires_at": "2027-06-01T00:00:00Z",
            "notes": ["!핵심: 설명"],
            "note_items": [
                { "category": "FEATURE", "title": "  새 기능 ", "summary": "  한 줄 설명  " },
                { "category": "unknown", "title": "정리", "summary": "다듬기" }
            ],
            "total_changes": 5,
            "assets": {}
        }"#;
        let feed: WinExeFeed = serde_json::from_str(json).unwrap();
        let clean = sanitize_note_items(feed.note_items);
        assert_eq!(clean.len(), 2);
        assert_eq!(clean[0].category, "feature");
        assert_eq!(clean[0].title, "새 기능");
        assert_eq!(clean[0].summary, "한 줄 설명");
        assert_eq!(clean[1].category, "polish");
        assert_eq!(feed.total_changes, Some(5));
    }
}
