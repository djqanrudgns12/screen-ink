use serde::{Deserialize, Serialize};

use crate::pin::{parse_color, truncate_utf8_bytes, ParsedColor};
use crate::settings::Settings;

/// 보관함 인덱스 스키마 버전
pub const VAULT_SCHEMA_VERSION: u32 = 1;

/// 상단 고정(잠금) 가능한 최대 항목 수
pub const MAX_PINNED_ITEMS: usize = 10;

/// 텍스트 항목 최대 저장 바이트 (128 KiB)
pub const MAX_TEXT_BYTES: usize = 131_072;

/// 카드 미리보기용 최대 글자 수
pub const MAX_PREVIEW_CHARS: usize = 180;

/// 단일 이미지 압축 본문 상한 (25 MiB)
pub const MAX_IMAGE_BLOB_BYTES: usize = 26_214_400;

/// 허용 최대 이미지 한 변 길이
pub const MAX_IMAGE_DIM: u32 = 16_384;

/// 허용 최대 이미지 총 픽셀 수 (36 MP)
pub const MAX_IMAGE_PIXELS: u64 = 36_000_000;

/// 보관함 목록 썸네일 긴 변 크기
pub const THUMB_MAX_EDGE: u32 = 320;

/// 설정 가능한 최대 보관 개수 목록
pub const ALLOWED_MAX_ITEMS: &[i64] = &[5, 10, 20, 30, 50];

/// 기본 최대 보관 개수
pub const DEFAULT_MAX_ITEMS: usize = 20;

/// 자기 복사 루프 방지 시간 창 (ms)
pub const SELF_COPY_WINDOW_MS: u64 = 800;

/// 제외 앱 목록 최대 항목 수
pub const MAX_EXCLUDED_APPS: usize = 64;

/// FIPS 180-4 SHA-256 초기 해시값
const SHA256_H0: [u32; 8] = [
    0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a,
    0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19,
];

/// FIPS 180-4 SHA-256 라운드 상수
const SHA256_K: [u32; 64] = [
    0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
    0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
    0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
    0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
    0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
    0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
    0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
    0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
];

/// 순수 Rust SHA-256 32바이트 다이제스트를 계산한다.
pub fn sha256_digest(input: &[u8]) -> [u8; 32] {
    let mut state = SHA256_H0;

    let bit_len = (input.len() as u64).wrapping_mul(8);
    let mut padded = Vec::with_capacity((input.len() + 9).div_ceil(64) * 64);
    padded.extend_from_slice(input);
    padded.push(0x80);
    while (padded.len() % 64) != 56 {
        padded.push(0);
    }
    padded.extend_from_slice(&bit_len.to_be_bytes());

    for chunk in padded.chunks_exact(64) {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([
                chunk[i * 4],
                chunk[i * 4 + 1],
                chunk[i * 4 + 2],
                chunk[i * 4 + 3],
            ]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }

        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut h] = state;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let temp1 = h
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(SHA256_K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let temp2 = s0.wrapping_add(maj);

            h = g;
            g = f;
            f = e;
            e = d.wrapping_add(temp1);
            d = c;
            c = b;
            b = a;
            a = temp1.wrapping_add(temp2);
        }

        state[0] = state[0].wrapping_add(a);
        state[1] = state[1].wrapping_add(b);
        state[2] = state[2].wrapping_add(c);
        state[3] = state[3].wrapping_add(d);
        state[4] = state[4].wrapping_add(e);
        state[5] = state[5].wrapping_add(f);
        state[6] = state[6].wrapping_add(g);
        state[7] = state[7].wrapping_add(h);
    }

    let mut out = [0u8; 32];
    for (i, word) in state.iter().enumerate() {
        out[i * 4..i * 4 + 4].copy_from_slice(&word.to_be_bytes());
    }
    out
}

/// 소문자 16진수 SHA-256 해시 문자열을 반환한다.
pub fn sha256_hex(input: &[u8]) -> String {
    let digest = sha256_digest(input);
    let mut s = String::with_capacity(64);
    for b in digest {
        use std::fmt::Write;
        let _ = write!(&mut s, "{b:02x}");
    }
    s
}

/// 이미지 고유 해시를 계산한다(가로·세로 + 정규화 픽셀 바이트).
pub fn sha256_image_rgba(width: u32, height: u32, rgba: &[u8]) -> String {
    let mut buf = Vec::with_capacity(8 + rgba.len());
    buf.extend_from_slice(&width.to_le_bytes());
    buf.extend_from_slice(&height.to_le_bytes());
    buf.extend_from_slice(rgba);
    sha256_hex(&buf)
}

/// 보관함 자동 비우기 수명 정책
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum VaultRetention {
    #[default]
    Session,
    #[serde(rename = "24h")]
    Hours24,
    #[serde(rename = "7d")]
    Days7,
    Manual,
}

impl VaultRetention {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Session => "session",
            Self::Hours24 => "24h",
            Self::Days7 => "7d",
            Self::Manual => "manual",
        }
    }

    pub fn from_str_lossy(raw: &str) -> Self {
        match raw {
            "24h" => Self::Hours24,
            "7d" => Self::Days7,
            "manual" => Self::Manual,
            _ => Self::Session,
        }
    }

    /// 시간 기반 만료 수명(ms). `Session`과 `Manual`은 `None`.
    pub fn ttl_ms(self) -> Option<u64> {
        match self {
            Self::Hours24 => Some(24 * 60 * 60 * 1000),
            Self::Days7 => Some(7 * 24 * 60 * 60 * 1000),
            Self::Session | Self::Manual => None,
        }
    }
}

/// 보관 항목 유형
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum VaultKind {
    Text,
    Url,
    Color,
    Image,
}

/// 저장된 이미지 본문 인코딩 형식
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum VaultImageFormat {
    Webp,
    Png,
}

impl VaultImageFormat {
    pub fn ext(self) -> &'static str {
        match self {
            Self::Webp => "webp",
            Self::Png => "png",
        }
    }
}

/// 색상 스냅샷 메타데이터
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VaultColorMeta {
    pub hex: String,
    pub rgb: String,
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl From<ParsedColor> for VaultColorMeta {
    fn from(c: ParsedColor) -> Self {
        Self {
            hex: c.hex,
            rgb: c.rgb,
            r: c.r,
            g: c.g,
            b: c.b,
            a: c.a,
        }
    }
}

/// 이미지 스냅샷 메타데이터
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VaultImageMeta {
    pub width: u32,
    pub height: u32,
    pub format: VaultImageFormat,
    pub has_alpha: bool,
    pub thumb_bytes: u64,
}

/// 설정에서 파생되는 보관함 런타임 정책
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VaultPolicy {
    pub enabled: bool,
    pub max_items: usize,
    pub retention: VaultRetention,
    pub auto_paste: bool,
    pub ignore_concealed: bool,
    pub excluded_apps: Vec<String>,
    pub clear_os_on_purge: bool,
}

impl Default for VaultPolicy {
    fn default() -> Self {
        Self {
            enabled: true,
            max_items: DEFAULT_MAX_ITEMS,
            retention: VaultRetention::Session,
            auto_paste: false,
            ignore_concealed: true,
            excluded_apps: Vec::new(),
            clear_os_on_purge: false,
        }
    }
}

impl VaultPolicy {
    /// `Settings`에서 보관함 정책을 읽어 안전 기본값과 범위로 보정한다.
    pub fn from_settings(s: &Settings) -> Self {
        let max_items = s
            .get("clipboard.maxItems")
            .and_then(|v| v.as_i64())
            .filter(|v| ALLOWED_MAX_ITEMS.contains(v))
            .map(|v| v as usize)
            .unwrap_or(DEFAULT_MAX_ITEMS);
        let excluded_apps = s
            .get("clipboard.excludedApps")
            .and_then(|v| v.as_array())
            .map(|arr| {
                arr.iter()
                    .filter_map(|item| item.as_str().map(|s| s.trim().to_string()))
                    .filter(|s| !s.is_empty())
                    .take(MAX_EXCLUDED_APPS)
                    .collect()
            })
            .unwrap_or_default();

        Self {
            enabled: s.bool("clipboard.enabled"),
            max_items,
            retention: VaultRetention::from_str_lossy(s.str("clipboard.retention")),
            auto_paste: s.bool("clipboard.autoPaste"),
            ignore_concealed: s.bool("clipboard.ignoreConcealed"),
            excluded_apps,
            clear_os_on_purge: s.bool("clipboard.clearOsOnPurge"),
        }
    }
}

/// 보관함 단일 스냅샷 항목(타 앱 창 제목은 포함하지 않는다)
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VaultEntry {
    pub id: String,
    pub kind: VaultKind,
    pub sha256: String,
    pub created_at: u64,
    pub updated_at: u64,
    pub pinned: bool,
    #[serde(default)]
    pub pinned_at: u64,
    #[serde(default)]
    pub last_used_at: u64,
    pub bytes: u64,
    pub preview: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    #[serde(default)]
    pub truncated: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<VaultColorMeta>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub image: Option<VaultImageMeta>,
}

/// 업데이트/재시작 시 세션 수명 비우기를 건너뛰기 위한 핸드오프 마커
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum HandoffReason {
    Update,
    Relaunch,
}

/// `<data_dir>/clipboard-vault/handoff.json` 구조
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VaultHandoff {
    pub reason: HandoffReason,
    pub from_version: String,
    pub written_at: u64,
}

/// `<data_dir>/clipboard-vault/index.json` 영속 인덱스
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VaultIndex {
    pub schema_version: u32,
    pub last_app_version: String,
    pub clean_exit: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub paused_until: Option<u64>,
    #[serde(default)]
    pub pause_indefinite: bool,
    #[serde(default)]
    pub entries: Vec<VaultEntry>,
}

impl Default for VaultIndex {
    fn default() -> Self {
        Self {
            schema_version: VAULT_SCHEMA_VERSION,
            last_app_version: String::new(),
            clean_exit: true,
            paused_until: None,
            pause_indefinite: false,
            entries: Vec::new(),
        }
    }
}

/// 새 항목 수집 결과
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum IngestOutcome {
    Inserted {
        entry_id: String,
        evicted_ids: Vec<String>,
    },
    Promoted {
        entry_id: String,
    },
}

/// 상단 고정(잠금) 토글 결과
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TogglePinOutcome {
    Pinned(bool),
    PinLimitReached { max: usize },
    NotFound,
}

/// 앱 기동 시 인덱스 정산 결과
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StartupReconcile {
    pub updated_restored_count: usize,
    pub removed_ids: Vec<String>,
}

/// 평문 분류 결과
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ClassifiedText {
    Ignore,
    Color(ParsedColor),
    Url,
    Text,
}

/// OS 클립보드 문자열을 유형별로 분류한다.
pub fn classify_vault_text(raw: &str) -> ClassifiedText {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return ClassifiedText::Ignore;
    }
    if let Some(c) = parse_color(trimmed) {
        return ClassifiedText::Color(c);
    }
    if is_http_url(trimmed) {
        return ClassifiedText::Url;
    }
    ClassifiedText::Text
}

fn is_http_url(s: &str) -> bool {
    if s.len() <= 8 || s.chars().any(char::is_whitespace) {
        return false;
    }
    let lower = s.to_ascii_lowercase();
    (lower.starts_with("http://") || lower.starts_with("https://"))
        && lower
            .split("://")
            .nth(1)
            .is_some_and(|rest| !rest.is_empty() && !rest.starts_with('/'))
}

/// 원문 텍스트로 `VaultEntry`를 조립한다. 공백만 있으면 `None`.
pub fn prepare_text_entry(id: String, raw_text: &str, now_ms: u64) -> Option<VaultEntry> {
    let classified = classify_vault_text(raw_text);
    let (kind, color) = match classified {
        ClassifiedText::Ignore => return None,
        ClassifiedText::Color(c) => (VaultKind::Color, Some(VaultColorMeta::from(c))),
        ClassifiedText::Url => (VaultKind::Url, None),
        ClassifiedText::Text => (VaultKind::Text, None),
    };

    // 1바이트 차이나 128KiB 초과 뒤 변경도 구분되도록 원문 전체 바이트로 해시한다.
    let sha256 = sha256_hex(raw_text.as_bytes());
    let stored = truncate_utf8_bytes(raw_text, MAX_TEXT_BYTES);
    let truncated = stored.len() < raw_text.len();
    let stored_string = stored.to_string();
    let preview = build_text_preview(stored);
    let bytes = stored_string.len() as u64;

    Some(VaultEntry {
        id,
        kind,
        sha256,
        created_at: now_ms,
        updated_at: now_ms,
        pinned: false,
        pinned_at: 0,
        last_used_at: 0,
        bytes,
        preview,
        text: Some(stored_string),
        truncated,
        color,
        image: None,
    })
}

/// 이미지 메타와 압축 결과로 `VaultEntry`를 조립한다.
#[allow(clippy::too_many_arguments)]
pub fn prepare_image_entry(
    id: String,
    sha256: String,
    width: u32,
    height: u32,
    format: VaultImageFormat,
    has_alpha: bool,
    blob_bytes: u64,
    thumb_bytes: u64,
    now_ms: u64,
) -> VaultEntry {
    let preview = format!("{width}×{height}");
    VaultEntry {
        id,
        kind: VaultKind::Image,
        sha256,
        created_at: now_ms,
        updated_at: now_ms,
        pinned: false,
        pinned_at: 0,
        last_used_at: 0,
        bytes: blob_bytes.saturating_add(thumb_bytes),
        preview,
        text: None,
        truncated: false,
        color: None,
        image: Some(VaultImageMeta {
            width,
            height,
            format,
            has_alpha,
            thumb_bytes,
        }),
    }
}

/// 이미지 치수가 보관함 허용 한계 이내인지 검증한다.
pub fn image_within_limits(width: u32, height: u32) -> bool {
    width > 0
        && height > 0
        && width <= MAX_IMAGE_DIM
        && height <= MAX_IMAGE_DIM
        && (width as u64).saturating_mul(height as u64) <= MAX_IMAGE_PIXELS
}

fn build_text_preview(stored: &str) -> String {
    let compact: String = stored
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    let mut chars = compact.chars();
    let taken: String = chars.by_ref().take(MAX_PREVIEW_CHARS).collect();
    if chars.next().is_some() {
        format!("{taken}…")
    } else {
        taken
    }
}

fn normalize_app_token(raw: &str) -> String {
    let trimmed = raw.trim().trim_matches('"');
    let base = trimmed
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or(trimmed)
        .to_ascii_lowercase();
    base.strip_suffix(".exe")
        .or_else(|| base.strip_suffix(".app"))
        .unwrap_or(&base)
        .to_string()
}

/// 현재 활성/소유 앱 이름이 제외 목록과 일치하는지 판정한다(창 제목은 사용하지 않음).
pub fn is_excluded_app(excluded: &[String], current_app: Option<&str>) -> bool {
    let Some(app) = current_app else {
        return false;
    };
    let candidate_raw = app.trim().to_ascii_lowercase();
    let candidate_norm = normalize_app_token(app);
    if candidate_raw.is_empty() && candidate_norm.is_empty() {
        return false;
    }
    excluded.iter().any(|rule| {
        let r_raw = rule.trim().to_ascii_lowercase();
        if r_raw.is_empty() {
            return false;
        }
        let r_norm = normalize_app_token(rule);
        r_raw == candidate_raw || (!r_norm.is_empty() && r_norm == candidate_norm)
    })
}

impl VaultEntry {
    /// 최근 사용(`last_used_at`)과 최근 수집·승격(`updated_at`) 중 더 최근인 activity 시각을 반환한다.
    pub fn effective_activity(&self) -> u64 {
        self.updated_at.max(self.last_used_at)
    }
}

impl VaultIndex {
    /// 현재 보관된 모든 항목의 합계 바이트를 반환한다.
    pub fn total_bytes(&self) -> u64 {
        self.entries.iter().map(|e| e.bytes).sum()
    }

    /// 현재 잠긴(상단 고정) 항목 수를 반환한다.
    pub fn pinned_count(&self) -> usize {
        self.entries.iter().filter(|e| e.pinned).count()
    }

    /// 감시가 일시 중지 상태인지 반환한다.
    pub fn is_paused_at(&self, now_ms: u64) -> bool {
        self.pause_indefinite || self.paused_until.is_some_and(|until| now_ms < until)
    }

    /// 만료된 시간 제한 일시 중지를 정리한다.
    pub fn refresh_pause(&mut self, now_ms: u64) -> bool {
        if let Some(until) = self.paused_until {
            if now_ms >= until {
                self.paused_until = None;
                return true;
            }
        }
        false
    }

    /// 잠긴 항목 우선 + 잠긴 항목은 `pinned_at.max(updated_at)` · 비잠금 항목은 최신 `updated_at` 내림차순으로 정렬한다.
    pub fn sort_entries(&mut self) {
        self.entries.sort_by(|a, b| {
            b.pinned
                .cmp(&a.pinned)
                .then_with(|| {
                    if b.pinned && a.pinned {
                        b.pinned_at
                            .max(b.updated_at)
                            .cmp(&a.pinned_at.max(a.updated_at))
                    } else {
                        b.updated_at.cmp(&a.updated_at)
                    }
                })
                .then_with(|| b.created_at.cmp(&a.created_at))
                .then_with(|| b.id.cmp(&a.id))
        });
    }

    /// 항목을 다시 꺼내 썼을 때 표시 순서(`updated_at`)는 유지하고 스마트 LRU·수명용 `last_used_at`만 갱신한다.
    pub fn touch_used(&mut self, id: &str, now_ms: u64) -> bool {
        let Some(entry) = self.entries.iter_mut().find(|e| e.id == id) else {
            return false;
        };
        if now_ms > entry.last_used_at {
            entry.last_used_at = now_ms;
        }
        true
    }

    /// 동일한 SHA-256 항목이 있으면 새 슬롯을 쓰지 않고 `updated_at`을 갱신해 최상단으로 승격한다.
    pub fn promote_if_duplicate(&mut self, sha256: &str, now_ms: u64) -> Option<String> {
        let entry = self.entries.iter_mut().find(|e| e.sha256 == sha256)?;
        if entry.updated_at <= now_ms {
            entry.updated_at = now_ms;
        }
        let id = entry.id.clone();
        self.sort_entries();
        Some(id)
    }

    /// 수명(TTL)이 지난 비잠금 항목만 제거하고 제거된 ID를 반환한다(최근 재사용 `last_used_at` 포함 기준).
    pub fn prune_expired(&mut self, retention: VaultRetention, now_ms: u64) -> Vec<String> {
        let Some(ttl_ms) = retention.ttl_ms() else {
            return Vec::new();
        };
        let mut removed = Vec::new();
        self.entries.retain(|e| {
            if !e.pinned && now_ms.saturating_sub(e.effective_activity()) >= ttl_ms {
                removed.push(e.id.clone());
                false
            } else {
                true
            }
        });
        removed
    }

    /// 개수·수명 정책을 현재 목록에 적용해 제거해야 할 ID 목록을 반환한다. 잠긴 항목은 절대 삭제하지 않고 비잠금 개수 상한(`max_items`)을 독립 적용한다.
    pub fn apply_policy(&mut self, policy: &VaultPolicy, now_ms: u64) -> Vec<String> {
        let mut removed = self.prune_expired(policy.retention, now_ms);
        removed.extend(self.evict_excess_unpinned(policy.max_items));
        self.sort_entries();
        removed
    }

    /// 새 항목을 수집한다. 잠금 항목(최대 10개)을 보호하며 비잠금 항목 수 상한(`policy.max_items`)을 독립 적용한다.
    pub fn ingest(
        &mut self,
        mut candidate: VaultEntry,
        policy: &VaultPolicy,
        now_ms: u64,
    ) -> IngestOutcome {
        if let Some(entry_id) = self.promote_if_duplicate(&candidate.sha256, now_ms) {
            return IngestOutcome::Promoted { entry_id };
        }

        let mut evicted_ids = self.prune_expired(policy.retention, now_ms);

        // 추가될 비잠금 1칸을 비우기 위해 기존 비잠금 항목에서 가장 오래 미사용된 항목을 정리한다.
        let target_unpinned_before_insert = policy.max_items.saturating_sub(1);
        evicted_ids.extend(self.evict_excess_unpinned(target_unpinned_before_insert));

        if candidate.created_at == 0 {
            candidate.created_at = now_ms;
        }
        candidate.updated_at = now_ms;
        candidate.pinned = false;
        let entry_id = candidate.id.clone();
        self.entries.push(candidate);
        self.sort_entries();

        IngestOutcome::Inserted {
            entry_id,
            evicted_ids,
        }
    }

    fn evict_excess_unpinned(&mut self, max_unpinned_items: usize) -> Vec<String> {
        let mut unpinned_indices: Vec<usize> = self
            .entries
            .iter()
            .enumerate()
            .filter(|(_, e)| !e.pinned)
            .map(|(idx, _)| idx)
            .collect();
        let unpinned_count = unpinned_indices.len();
        if unpinned_count <= max_unpinned_items {
            return Vec::new();
        }
        let excess = unpinned_count - max_unpinned_items;

        // 가장 오래 미사용된(effective_activity 오름차순) 비잠금 항목 순서대로 인덱스를 모은다.
        unpinned_indices.sort_by(|&ia, &ib| {
            let a = &self.entries[ia];
            let b = &self.entries[ib];
            a.effective_activity()
                .cmp(&b.effective_activity())
                .then_with(|| a.updated_at.cmp(&b.updated_at))
                .then_with(|| a.created_at.cmp(&b.created_at))
                .then_with(|| a.id.cmp(&b.id))
        });

        let mut drop_flags = vec![false; self.entries.len()];
        let mut evicted_ids = Vec::with_capacity(excess);
        for &idx in unpinned_indices.iter().take(excess) {
            drop_flags[idx] = true;
            evicted_ids.push(self.entries[idx].id.clone());
        }

        if !evicted_ids.is_empty() {
            let mut pos = 0;
            self.entries.retain(|_| {
                let keep = !drop_flags[pos];
                pos += 1;
                keep
            });
        }
        evicted_ids
    }

    /// 잠금(상단 고정) 상태를 토글한다. 고정 시 원복 순서를 지키기 위해 `updated_at`을 보존하고 `pinned_at`만 기록한다.
    pub fn toggle_pin(&mut self, id: &str, now_ms: u64) -> TogglePinOutcome {
        let Some(pos) = self.entries.iter().position(|e| e.id == id) else {
            return TogglePinOutcome::NotFound;
        };
        if self.entries[pos].pinned {
            self.entries[pos].pinned = false;
            self.sort_entries();
            return TogglePinOutcome::Pinned(false);
        }
        if self.pinned_count() >= MAX_PINNED_ITEMS {
            return TogglePinOutcome::PinLimitReached {
                max: MAX_PINNED_ITEMS,
            };
        }
        self.entries[pos].pinned = true;
        self.entries[pos].pinned_at = now_ms;
        self.sort_entries();
        TogglePinOutcome::Pinned(true)
    }

    /// 단일 항목을 삭제한다(잠금 여부 무관하게 명시 삭제 허용).
    pub fn remove_entry(&mut self, id: &str) -> bool {
        let before = self.entries.len();
        self.entries.retain(|e| e.id != id);
        self.entries.len() < before
    }

    /// 비잠금 또는 전체 항목을 비운다. 삭제된 ID 목록을 반환한다.
    pub fn clear_entries(&mut self, include_pinned: bool) -> Vec<String> {
        let mut removed = Vec::new();
        self.entries.retain(|e| {
            if include_pinned || !e.pinned {
                removed.push(e.id.clone());
                false
            } else {
                true
            }
        });
        removed
    }

    /// 명시적 사용자 종료(`app.quit`) 시 `clean_exit = true`를 기록하고 `session` 모드 비잠금 항목을 비운다.
    pub fn on_explicit_quit(&mut self, retention: VaultRetention) -> Vec<String> {
        self.clean_exit = true;
        if retention == VaultRetention::Session {
            self.clear_entries(false)
        } else {
            Vec::new()
        }
    }

    /// 앱 기동 시 버전 변화·업데이트 핸드오프·수명을 기준으로 보관함 정산 상태를 결정한다.
    pub fn reconcile_startup(
        &mut self,
        current_version: &str,
        retention: VaultRetention,
        handoff: Option<&VaultHandoff>,
        now_ms: u64,
    ) -> StartupReconcile {
        let is_update = handoff.is_some_and(|h| h.reason == HandoffReason::Update)
            || (!self.last_app_version.is_empty() && self.last_app_version != current_version);
        let is_relaunch = handoff.is_some_and(|h| h.reason == HandoffReason::Relaunch);

        let mut updated_restored_count = 0usize;
        let mut removed_ids = Vec::new();

        if is_update {
            // 업데이트 직후에는 session 수명·크래시 여부와 무관하게 모든 항목을 100% 복원한다.
            updated_restored_count = self.entries.len();
        } else if !is_relaunch {
            if retention == VaultRetention::Session {
                removed_ids.extend(self.clear_entries(false));
            } else {
                removed_ids.extend(self.prune_expired(retention, now_ms));
            }
        }

        self.refresh_pause(now_ms);
        self.last_app_version = current_version.to_string();
        self.clean_exit = false;
        self.sort_entries();

        StartupReconcile {
            updated_restored_count,
            removed_ids,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text_entry(id: &str, text: &str, ts: u64) -> VaultEntry {
        prepare_text_entry(id.to_string(), text, ts).expect("valid text")
    }

    fn sized_image_entry(id: &str, hash_seed: &str, bytes: u64, ts: u64) -> VaultEntry {
        prepare_image_entry(
            id.to_string(),
            sha256_hex(hash_seed.as_bytes()),
            1920,
            1080,
            VaultImageFormat::Webp,
            false,
            bytes,
            4096,
            ts,
        )
    }

    #[test]
    fn sha256_nist_표준_벡터와_일치한다() {
        assert_eq!(
            sha256_hex(b""),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        assert_eq!(
            sha256_hex(b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq"),
            "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1"
        );
    }

    #[test]
    fn 공백은_무시하고_색상_링크_일반_글을_정확히_분류한다() {
        assert_eq!(classify_vault_text("   \n\t "), ClassifiedText::Ignore);
        assert!(matches!(classify_vault_text("#FF6B2B"), ClassifiedText::Color(_)));
        assert!(matches!(
            classify_vault_text("rgb(255, 107, 43)"),
            ClassifiedText::Color(_)
        ));
        assert_eq!(
            classify_vault_text("https://shookshok.kr/docs"),
            ClassifiedText::Url
        );
        assert_eq!(
            classify_vault_text("http://localhost:5173/test"),
            ClassifiedText::Url
        );
        assert_eq!(
            classify_vault_text("https://a.com\nhttps://b.com"),
            ClassifiedText::Text
        );
    }

    #[test]
    fn 중복_복사는_최상단으로_승격하고_1바이트만_달라도_새로_저장한다() {
        let mut idx = VaultIndex::default();
        let policy = VaultPolicy::default();

        assert!(matches!(
            idx.ingest(text_entry("1", "hello", 100), &policy, 100),
            IngestOutcome::Inserted { .. }
        ));
        assert!(matches!(
            idx.ingest(text_entry("2", "world", 200), &policy, 200),
            IngestOutcome::Inserted { .. }
        ));
        // 완전 동일한 문자열은 승격만 일어난다.
        assert_eq!(
            idx.ingest(text_entry("3", "hello", 300), &policy, 300),
            IngestOutcome::Promoted {
                entry_id: "1".to_string()
            }
        );
        assert_eq!(idx.entries.len(), 2);
        assert_eq!(idx.entries[0].id, "1");

        // 공백 1바이트만 달라도 새 항목으로 추가한다.
        assert!(matches!(
            idx.ingest(text_entry("4", "hello ", 400), &policy, 400),
            IngestOutcome::Inserted { .. }
        ));
        assert_eq!(idx.entries.len(), 3);
    }

    #[test]
    fn 잠금은_최대_10개이고_개수_상한_축소시에도_삭제하지_않고_비잠금_슬롯은_독립_유지한다() {
        let mut idx = VaultIndex::default();
        let policy = VaultPolicy {
            max_items: 20,
            ..Default::default()
        };
        for i in 0..12 {
            idx.ingest(text_entry(&format!("e{i}"), &format!("t{i}"), i as u64 + 1), &policy, i as u64 + 1);
        }
        for i in 0..10 {
            assert_eq!(
                idx.toggle_pin(&format!("e{i}"), 100 + i as u64),
                TogglePinOutcome::Pinned(true)
            );
        }
        // 11번째 잠금은 거절
        assert_eq!(
            idx.toggle_pin("e10", 200),
            TogglePinOutcome::PinLimitReached { max: 10 }
        );

        // 비잠금 상한을 5로 낮춰도 잠긴 10개는 보존되고 남은 2개 비잠금도 5 이하이므로 유지됨
        let small = VaultPolicy {
            max_items: 5,
            ..Default::default()
        };
        let removed = idx.apply_policy(&small, 300);
        assert!(removed.is_empty());
        assert_eq!(idx.entries.len(), 12);

        // 비잠금 4건 추가 수집 시 총 비잠금 5건(2+3)까지 채워지고 가장 오래된 비잠금이 순환 퇴거된다(잠금 10개는 불변).
        for k in 0..4 {
            idx.ingest(text_entry(&format!("n{k}"), &format!("nv{k}"), 400 + k), &small, 400 + k);
        }
        assert_eq!(idx.pinned_count(), 10);
        let unpinned_count = idx.entries.iter().filter(|e| !e.pinned).count();
        assert_eq!(unpinned_count, 5);
        assert_eq!(idx.entries.len(), 15);
        assert!(!idx.entries.iter().any(|e| e.id == "e10"));
    }

    #[test]
    fn 비잠금_상한_5개와_잠금_5개_상태에서_일반_항목_순환_퇴거가_독립_동작한다() {
        let mut idx = VaultIndex::default();
        let policy = VaultPolicy {
            max_items: 5,
            ..Default::default()
        };
        for i in 0..5 {
            idx.ingest(sized_image_entry(&format!("p{i}"), &format!("p{i}"), 60_000_000, i + 1), &policy, i + 1);
            assert_eq!(idx.toggle_pin(&format!("p{i}"), 10 + i), TogglePinOutcome::Pinned(true));
        }
        for i in 0..5 {
            assert!(matches!(
                idx.ingest(sized_image_entry(&format!("u{i}"), &format!("u{i}"), 60_000_000, 20 + i), &policy, 20 + i),
                IngestOutcome::Inserted { .. }
            ));
        }
        assert_eq!(idx.entries.len(), 10);

        // 6번째 일반 항목 수집 시 잠금 5개는 보호하고 가장 오래된 u0만 퇴거한다(총 용량 상한 없음).
        let outcome = idx.ingest(sized_image_entry("u5", "u5", 60_000_000, 30), &policy, 30);
        assert_eq!(
            outcome,
            IngestOutcome::Inserted {
                entry_id: "u5".into(),
                evicted_ids: vec!["u0".into()],
            }
        );
        assert_eq!(idx.pinned_count(), 5);
        assert_eq!(idx.entries.iter().filter(|e| !e.pinned).count(), 5);
        assert!(!idx.entries.iter().any(|e| e.id == "u0"));
    }

    #[test]
    fn 업데이트와_명시종료_판정이_정확하다() {
        let mut idx = VaultIndex {
            last_app_version: "0.9.0".to_string(),
            ..Default::default()
        };
        let policy = VaultPolicy::default();

        idx.ingest(text_entry("p1", "keep-me", 10), &policy, 10);
        idx.toggle_pin("p1", 11);
        idx.ingest(text_entry("u1", "ephemeral", 12), &policy, 12);

        // 1) 버전이 달라진 기동 (MSIX/NSIS/DMG 공통): session 모드라도 전 항목 100% 유지
        let r = idx.reconcile_startup("0.9.1", VaultRetention::Session, None, 20);
        assert_eq!(r.updated_restored_count, 2);
        assert!(r.removed_ids.is_empty());
        assert_eq!(idx.entries.len(), 2);

        // 2) 같은 버전에서 업데이트 핸드오프가 있는 경우: 역시 전 항목 유지
        let handoff = VaultHandoff {
            reason: HandoffReason::Update,
            from_version: "0.9.1".into(),
            written_at: 30,
        };
        let r2 = idx.reconcile_startup("0.9.1", VaultRetention::Session, Some(&handoff), 35);
        assert_eq!(r2.updated_restored_count, 2);
        assert_eq!(idx.entries.len(), 2);

        // 3) 같은 버전 일반 기동 (크래시 복구 등): session 모드면 비잠금만 정리, 잠금은 유지
        let r3 = idx.reconcile_startup("0.9.1", VaultRetention::Session, None, 40);
        assert_eq!(r3.updated_restored_count, 0);
        assert_eq!(r3.removed_ids, vec!["u1".to_string()]);
        assert_eq!(idx.entries.len(), 1);
        assert_eq!(idx.entries[0].id, "p1");
    }

    #[test]
    fn 제외_앱_매칭은_대소문자와_확장자를_정규화한다() {
        let rules = vec!["1Password".to_string(), "Bitwarden.exe".to_string()];
        assert!(is_excluded_app(&rules, Some("1Password.exe")));
        assert!(is_excluded_app(&rules, Some("/Applications/1Password.app")));
        assert!(is_excluded_app(&rules, Some("bitwarden")));
        assert!(!is_excluded_app(&rules, Some("Notepad.exe")));
        assert!(!is_excluded_app(&rules, None));
    }

    #[test]
    fn 설정에서_보관함_정책을_안전하게_읽는다() {
        let mut s = Settings::defaults(crate::Platform::Win);
        let p0 = VaultPolicy::from_settings(&s);
        assert!(p0.enabled);
        assert_eq!(p0.max_items, 20);
        assert_eq!(p0.retention, VaultRetention::Session);
        assert!(!p0.auto_paste);
        assert!(p0.ignore_concealed);
        assert!(p0.excluded_apps.is_empty());
        assert!(!p0.clear_os_on_purge);

        s.set("clipboard.enabled", &serde_json::json!(false)).unwrap();
        s.set("clipboard.maxItems", &serde_json::json!(50)).unwrap();
        s.set("clipboard.retention", &serde_json::json!("7d")).unwrap();
        s.set("clipboard.autoPaste", &serde_json::json!(true)).unwrap();
        s.set("clipboard.ignoreConcealed", &serde_json::json!(false)).unwrap();
        s.set("clipboard.excludedApps", &serde_json::json!(["1Password", "Bitwarden.exe"])).unwrap();
        s.set("clipboard.clearOsOnPurge", &serde_json::json!(true)).unwrap();

        let p1 = VaultPolicy::from_settings(&s);
        assert!(!p1.enabled);
        assert_eq!(p1.max_items, 50);
        assert_eq!(p1.retention, VaultRetention::Days7);
        assert!(p1.auto_paste);
        assert!(!p1.ignore_concealed);
        assert_eq!(p1.excluded_apps, vec!["1Password", "Bitwarden.exe"]);
        assert!(p1.clear_os_on_purge);
    }

    #[test]
    fn 고정_해제는_updated_at을_보존하고_해제_시_즉시_퇴거하지_않는다() {
        let mut idx = VaultIndex::default();
        let policy = VaultPolicy {
            max_items: 5,
            ..Default::default()
        };
        idx.ingest(text_entry("old", "old", 100), &policy, 100);
        assert_eq!(idx.toggle_pin("old", 900), TogglePinOutcome::Pinned(true));
        let pinned_entry = idx.entries.iter().find(|e| e.id == "old").unwrap();
        assert_eq!(pinned_entry.updated_at, 100);
        assert_eq!(pinned_entry.pinned_at, 900);

        for i in 1..=5 {
            idx.ingest(text_entry(&format!("u{i}"), &format!("u{i}"), 200 + i * 10), &policy, 200 + i * 10);
        }
        assert_eq!(idx.entries.len(), 6);

        // 잠금 해제 순간에는 즉시 apply_policy로 항목을 날리지 않는다(비잠금 6개 공존 허용).
        assert_eq!(idx.toggle_pin("old", 1000), TogglePinOutcome::Pinned(false));
        assert_eq!(idx.entries.len(), 6);
        assert_eq!(idx.entries.iter().find(|e| e.id == "old").unwrap().updated_at, 100);
    }

    #[test]
    fn 최근_재사용_항목은_표시_순서를_유지한_채_스마트_lru_퇴거에서_생존한다() {
        let mut idx = VaultIndex::default();
        let policy = VaultPolicy {
            max_items: 5,
            ..Default::default()
        };
        for i in 1..=5 {
            idx.ingest(text_entry(&format!("e{i}"), &format!("text-{i}"), i * 100), &policy, i * 100);
        }
        // e1(updated_at=100)을 시각 900에 재사용 -> 표시 순서는 여전히 updated_at 기준(맨 뒤)이지만, LRU에서 e2(200)보다 생존한다.
        assert!(idx.touch_used("e1", 900));
        assert_eq!(idx.entries[0].id, "e5");
        assert_eq!(idx.entries.last().unwrap().id, "e1");

        let outcome = idx.ingest(text_entry("e6", "text-6", 1000), &policy, 1000);
        assert_eq!(
            outcome,
            IngestOutcome::Inserted {
                entry_id: "e6".into(),
                evicted_ids: vec!["e2".into()],
            }
        );
        assert!(idx.entries.iter().any(|e| e.id == "e1"));
        assert!(!idx.entries.iter().any(|e| e.id == "e2"));
    }

    #[test]
    fn 최근_재사용은_수명_만료에서도_항목을_보호하고_v1_스키마와_양방향_호환된다() {
        let mut idx = VaultIndex::default();
        let policy = VaultPolicy {
            retention: VaultRetention::Hours24,
            ..Default::default()
        };
        let ttl = VaultRetention::Hours24.ttl_ms().unwrap();
        idx.ingest(text_entry("reused", "a", 1000), &policy, 1000);
        idx.ingest(text_entry("idle", "b", 2000), &policy, 2000);
        assert!(idx.touch_used("reused", ttl - 100));

        let removed = idx.prune_expired(VaultRetention::Hours24, 2000 + ttl);
        assert_eq!(removed, vec!["idle".to_string()]);
        assert_eq!(idx.entries.len(), 1);
        assert_eq!(idx.entries[0].id, "reused");

        // pinnedAt/lastUsedAt이 없는 구 v1 JSON도 역직렬화 가능
        let v1_json = serde_json::json!({
            "id": "v1-1",
            "kind": "text",
            "sha256": "abc",
            "createdAt": 10,
            "updatedAt": 20,
            "pinned": false,
            "bytes": 5,
            "preview": "hello",
            "text": "hello",
            "truncated": false
        });
        let parsed: VaultEntry = serde_json::from_value(v1_json).unwrap();
        assert_eq!(parsed.pinned_at, 0);
        assert_eq!(parsed.last_used_at, 0);

        // 신규 필드가 포함된 JSON도 미지 필드 무시(구버전 호환 계약) 전제를 만족한다.
        let v2_val = serde_json::to_value(&parsed).unwrap();
        assert!(v2_val.get("pinnedAt").is_some());
        assert!(v2_val.get("lastUsedAt").is_some());
    }
}
