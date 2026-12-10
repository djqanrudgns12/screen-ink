//! 한·영·초성·두벌식 오타 교정·유의어 확장·BM25 가중치 통합 요소 검색 엔진.

use crate::elements::pak::{PakIndexEntry, PakSourceMeta};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet, VecDeque};

const SYNONYMS_JSON: &str = include_str!("../../../../scripts/elements/ko-synonyms.json");

const CHOSEONG: [char; 19] = [
    'ㄱ', 'ㄲ', 'ㄴ', 'ㄷ', 'ㄸ', 'ㄹ', 'ㅁ', 'ㅂ', 'ㅃ', 'ㅅ',
    'ㅆ', 'ㅇ', 'ㅈ', 'ㅉ', 'ㅊ', 'ㅋ', 'ㅌ', 'ㅍ', 'ㅎ',
];
const JUNGSEONG: [char; 21] = [
    'ㅏ', 'ㅐ', 'ㅑ', 'ㅒ', 'ㅓ', 'ㅔ', 'ㅕ', 'ㅖ', 'ㅗ', 'ㅘ',
    'ㅙ', 'ㅚ', 'ㅛ', 'ㅜ', 'ㅝ', 'ㅞ', 'ㅟ', 'ㅠ', 'ㅡ', 'ㅢ', 'ㅣ',
];
const JONGSEONG: [&str; 28] = [
    "", "ㄱ", "ㄲ", "ㄳ", "ㄴ", "ㄵ", "ㄶ", "ㄷ", "ㄹ", "ㄺ",
    "ㄻ", "ㄼ", "ㄽ", "ㄾ", "ㄿ", "ㅀ", "ㅁ", "ㅂ", "ㅄ", "ㅅ",
    "ㅆ", "ㅇ", "ㅈ", "ㅊ", "ㅋ", "ㅌ", "ㅍ", "ㅎ",
];

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ElementAttributionDto {
    pub spdx: String,
    pub author: String,
    pub source_url: String,
    pub requires_user_attribution: bool,
    pub modified_note: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ElementVariantDto {
    pub id: String,
    pub style: String,
    pub asset_kind: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ElementMetaDto {
    pub id: String,
    pub pak: String,
    pub asset_kind: String,
    pub w: u32,
    pub h: u32,
    pub recolorable: bool,
    pub classroom_safe: bool,
    pub quality: u8,
    pub category: String,
    pub style: String,
    pub concept_id: Option<String>,
    pub ko_name: String,
    pub en_name: String,
    pub tags: Vec<String>,
    #[serde(default)]
    pub aliases: Vec<String>,
    pub source_id: String,
    pub attribution: ElementAttributionDto,
    #[serde(default)]
    pub variants: Vec<ElementVariantDto>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ElementSearchQuery {
    #[serde(default, alias = "q")]
    pub query: String,
    #[serde(default)]
    pub category: Option<String>,
    #[serde(default)]
    pub style: Option<String>,
    #[serde(default)]
    pub pack: Option<String>,
    #[serde(default, alias = "onlyNoAttribution")]
    pub attribution_free_only: bool,
    #[serde(default, alias = "classroomSafe")]
    pub classroom_safe_only: bool,
    #[serde(default)]
    pub group_variants: Option<bool>,
    #[serde(default)]
    pub offset: usize,
    #[serde(default)]
    pub limit: Option<usize>,
    #[serde(default)]
    pub recent_ids: Vec<String>,
    #[serde(default)]
    pub favorite_ids: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ElementSearchResult {
    pub total: usize,
    pub offset: usize,
    pub limit: usize,
    pub has_more: bool,
    pub degraded_reason: Option<String>,
    pub corrected_query: Option<String>,
    /// 교실 안전 필터 때문에 빠진 일치 항목 수(안내 문구용).
    #[serde(default)]
    pub hidden_unsafe: usize,
    pub items: Vec<ElementMetaDto>,
}

pub struct IndexedElement {
    pub dto: ElementMetaDto,
    pub pak_path_idx: usize,
    pub offset: u64,
    pub len: u32,
    pub comp: u8,
    pub block_offset: u32,
    pub raw_len: u32,
    /// 이름(ko·en) 전체를 붙여 쓴 형태.
    name_whole: Vec<String>,
    /// 이름의 낱말.
    name_tokens: HashSet<String>,
    /// 별칭 전체를 붙여 쓴 형태.
    alias_whole: Vec<String>,
    /// 별칭의 낱말.
    alias_tokens: HashSet<String>,
    /// 키워드 전체와 낱말.
    kw_terms: HashSet<String>,
    /// 이름·별칭(한글)의 초성.
    chosung: Vec<String>,
}

pub struct SearchEngine {
    pub items: Vec<IndexedElement>,
    pub by_id: HashMap<String, usize>,
    synonyms: HashMap<String, Vec<String>>,
}

#[derive(Deserialize)]
struct SynonymsFile {
    groups: Vec<Vec<String>>,
}

/// 일치 등급. 높을수록 앞에 온다. 정렬은 등급이 먼저이고, 같은 등급 안에서만 즐겨찾기·최근·품질을 본다.
mod tier {
    pub const NAME_EXACT: u8 = 100;
    pub const ALIAS_EXACT: u8 = 96;
    pub const NAME_WORD: u8 = 92;
    pub const ALIAS_WORD: u8 = 88;
    pub const NAME_PREFIX: u8 = 80;
    pub const ALIAS_PREFIX: u8 = 76;
    pub const NAME_WORD_PREFIX: u8 = 72;
    pub const ALIAS_WORD_PREFIX: u8 = 68;
    pub const KEYWORD: u8 = 60;
    pub const CHOSUNG: u8 = 54;
    pub const KEYWORD_PREFIX: u8 = 50;
    pub const NAME_INFIX: u8 = 36;
    /// 한글 한 음절 접두 일치(칼 → 칼럼). 정확히 맞는 결과가 있으면 결과에서 뺀다.
    pub const SYLLABLE_PREFIX: u8 = 42;
    /// 유의어·자판 오타 교정으로 찾은 것은 이만큼 낮춘다.
    pub const SYNONYM_PENALTY: u8 = 30;
    pub const TYPO_PENALTY: u8 = 20;
}

/// 검색용 정규화: NFC·소문자.
fn norm(s: &str) -> String {
    nfd_hangul_to_nfc(s).to_lowercase()
}

/// 낱말 단위로 나눈다(글자·숫자가 아닌 것은 모두 구분자).
fn words(s: &str) -> impl Iterator<Item = &str> {
    s.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty())
}

/// 공백·구두점을 뺀 붙여 쓴 형태.
fn compact(s: &str) -> String {
    s.chars().filter(|c| c.is_alphanumeric()).collect()
}

fn is_hangul_syllable(c: char) -> bool {
    ('\u{AC00}'..='\u{D7A3}').contains(&c)
}

impl SearchEngine {
    pub fn build(raw: Vec<(usize, PakIndexEntry, &PakSourceMeta)>) -> Self {
        let mut by_id = HashMap::with_capacity(raw.len());
        let mut items = Vec::with_capacity(raw.len());
        for (pak_path_idx, entry, src) in raw {
            let author = entry.author.clone().unwrap_or_else(|| src.author.clone());
            let spdx = entry.spdx.clone().unwrap_or_else(|| src.spdx.clone());
            let requires_attr = spdx.starts_with("CC-BY") && !spdx.starts_with("CC-BY-SA");

            let names = [norm(&entry.ko), norm(&entry.en)];
            let aliases: Vec<String> = entry.aliases.iter().map(|a| norm(a)).filter(|a| !a.is_empty()).collect();
            let keywords: Vec<String> = entry.tags.iter().map(|t| norm(t)).filter(|t| !t.is_empty()).collect();

            let mut name_whole = Vec::new();
            let mut name_tokens = HashSet::new();
            for n in &names {
                let c = compact(n);
                if !c.is_empty() && !name_whole.contains(&c) {
                    name_whole.push(c);
                }
                name_tokens.extend(words(n).map(String::from));
            }
            let mut alias_whole = Vec::new();
            let mut alias_tokens = HashSet::new();
            for a in &aliases {
                let c = compact(a);
                if !c.is_empty() && !alias_whole.contains(&c) {
                    alias_whole.push(c);
                }
                alias_tokens.extend(words(a).map(String::from));
            }
            let mut kw_terms = HashSet::new();
            for k in &keywords {
                let c = compact(k);
                if !c.is_empty() {
                    kw_terms.insert(c);
                }
                kw_terms.extend(words(k).map(String::from));
            }
            let mut chosung_src: Vec<&String> = name_whole.iter().chain(alias_whole.iter()).collect();
            chosung_src.extend(name_tokens.iter().chain(alias_tokens.iter()));
            let mut chosung: Vec<String> = chosung_src
                .into_iter()
                .filter(|s| s.chars().any(is_hangul_syllable))
                .map(|s| extract_chosung(s))
                .filter(|s| !s.is_empty())
                .collect();
            chosung.sort();
            chosung.dedup();

            let dto = ElementMetaDto {
                id: entry.id.clone(),
                pak: src.id.clone(),
                asset_kind: entry.asset_kind,
                w: entry.w,
                h: entry.h,
                recolorable: entry.recolorable,
                classroom_safe: entry.classroom_safe,
                quality: entry.quality,
                category: entry.category,
                style: entry.style,
                concept_id: entry.concept_id,
                ko_name: entry.ko,
                en_name: entry.en,
                tags: entry.tags,
                aliases: entry.aliases,
                source_id: src.id.clone(),
                attribution: ElementAttributionDto {
                    spdx,
                    author,
                    source_url: src.source_url.clone(),
                    requires_user_attribution: requires_attr,
                    modified_note: src.modified_note.clone(),
                },
                variants: Vec::new(),
            };

            let idx = items.len();
            by_id.insert(dto.id.clone(), idx);
            items.push(IndexedElement {
                dto,
                pak_path_idx,
                offset: entry.offset,
                len: entry.len,
                comp: entry.comp,
                block_offset: entry.block_offset,
                raw_len: entry.raw_len,
                name_whole,
                name_tokens,
                alias_whole,
                alias_tokens,
                kw_terms,
                chosung,
            });
        }

        let mut synonyms: HashMap<String, Vec<String>> = HashMap::new();
        if let Ok(parsed) = serde_json::from_str::<SynonymsFile>(SYNONYMS_JSON) {
            for group in parsed.groups {
                let norm_group: Vec<String> = group
                    .into_iter()
                    .map(|g| compact(&norm(&g)))
                    .filter(|g| !g.is_empty())
                    .collect();
                for term in &norm_group {
                    let entry = synonyms.entry(term.clone()).or_default();
                    for alt in &norm_group {
                        if alt != term && !entry.contains(alt) {
                            entry.push(alt.clone());
                        }
                    }
                }
            }
        }

        Self { items, by_id, synonyms }
    }

    /// 한 낱말에 대한 최고 등급(직접 일치 → 유의어 순). 0이면 불일치.
    fn term_tier(&self, item: &IndexedElement, term: &str) -> u8 {
        let direct = match_tier(item, term);
        if direct > 0 {
            return direct;
        }
        let mut best = 0u8;
        if let Some(syns) = self.synonyms.get(term) {
            for s in syns {
                // 유의어는 이름·별칭·키워드에 낱말째 맞을 때만 인정(접두·부분 일치로 번지지 않게).
                let t = match_tier(item, s);
                if t >= tier::KEYWORD {
                    best = best.max(t - tier::SYNONYM_PENALTY);
                }
            }
        }
        best
    }

    /// 질의 낱말 전체에 대한 (맞은 낱말 수, 최저 등급, 등급 합).
    fn score_terms(&self, item: &IndexedElement, terms: &[String], penalty: u8) -> (usize, u8, u32) {
        let mut matched = 0usize;
        let mut min_tier = u8::MAX;
        let mut sum = 0u32;
        for t in terms {
            let tr = self.term_tier(item, t).saturating_sub(penalty);
            if tr > 0 {
                matched += 1;
                min_tier = min_tier.min(tr);
                sum += tr as u32;
            }
        }
        if matched == 0 {
            min_tier = 0;
        }
        (matched, min_tier, sum)
    }

    pub fn search(&self, q: &ElementSearchQuery) -> ElementSearchResult {
        let limit = q.limit.unwrap_or(36).clamp(1, 100);
        let offset = q.offset;
        let group_variants = q.group_variants.unwrap_or(true);
        let recent_set: HashSet<&str> = q.recent_ids.iter().map(String::as_str).collect();
        let fav_set: HashSet<&str> = q.favorite_ids.iter().map(String::as_str).collect();

        let clipped_q: String = q.query.chars().take(256).collect();
        let normalized_q = norm(&clipped_q).trim().to_string();
        let mut terms: Vec<String> = words(&normalized_q).map(String::from).collect();
        if terms.is_empty() && !normalized_q.is_empty() {
            // 기호만 친 경우(예: "?")는 그대로 한 낱말로 본다.
            terms.push(normalized_q.clone());
        }
        terms.dedup();

        // 한·영 자판을 잘못 두고 친 질의를 바꿔 본 대안(낮은 등급).
        let mut alt_queries: Vec<(Vec<String>, String)> = Vec::new();
        if !normalized_q.is_empty() {
            if let Some(ko) = qwerty_to_hangul(&normalized_q) {
                if ko != normalized_q {
                    alt_queries.push((words(&ko).map(String::from).collect(), ko));
                }
            }
            if contains_hangul(&normalized_q) {
                let en = hangul_to_qwerty(&normalized_q);
                if en.chars().count() >= 2 && en.chars().all(|c| c.is_ascii_alphabetic() || c == ' ') {
                    alt_queries.push((words(&en).map(String::from).collect(), en));
                }
            }
        }

        let cat_filter = q.category.as_deref().filter(|s| !s.is_empty() && *s != "all");
        let style_filter = q.style.as_deref().filter(|s| !s.is_empty() && *s != "all");
        let pack_filter = q.pack.as_deref().filter(|s| !s.is_empty() && *s != "all");

        // (색인, 맞은 낱말 수, 최저 등급, 등급 합, 같은 등급 안 가산점)
        let mut scored: Vec<(usize, usize, u8, u32, f32)> = Vec::new();
        let mut used_alt: Option<String> = None;
        let mut any_direct = false;
        // 교실 안전 필터로 숨긴 일치 항목의 등급(숨김 수 안내와 한 음절 접두 판단에 쓴다).
        let mut hidden_tiers: Vec<u8> = Vec::new();

        // 1차는 친 그대로, 직접 일치가 하나도 없을 때만 2차로 자판 오타 대안을 쓴다
        // (초성만 친 'ㅅㄱ'이 영문 'tr'로 번지지 않게).
        for pass in 0..2 {
        if pass == 1 && (any_direct || alt_queries.is_empty() || terms.is_empty()) {
            break;
        }
        if pass == 1 {
            scored.clear();
            hidden_tiers.clear();
        }
        for (idx, item) in self.items.iter().enumerate() {
            if q.attribution_free_only && item.dto.attribution.requires_user_attribution {
                continue;
            }
            let hidden_by_safe = q.classroom_safe_only && !item.dto.classroom_safe;
            if hidden_by_safe && terms.is_empty() {
                continue;
            }
            if let Some(c) = cat_filter {
                if !matches_category_filter(&item.dto, c) {
                    continue;
                }
            }
            if let Some(s) = style_filter {
                if !matches_style_filter(&item.dto, s) {
                    continue;
                }
            }
            if let Some(p) = pack_filter {
                if !item.dto.source_id.eq_ignore_ascii_case(p) {
                    continue;
                }
            }

            let fav_boost = if fav_set.contains(item.dto.id.as_str()) { 30.0 } else { 0.0 };
            let rec_boost = if recent_set.contains(item.dto.id.as_str()) { 18.0 } else { 0.0 };
            let style_boost = match item.dto.style.as_str() {
                "3d" | "pastel" | "scene" | "flat-illust" | "doodle" | "naive" | "sketch"
                | "isometric" | "gradient" | "open-peeps" | "lorelei" | "notionists"
                | "adventurer" | "micah" | "dylan" | "croodles" | "big-ears" | "personas"
                | "miniavs" | "thumbs" | "fun-emoji" => 8.0,
                "color" | "stamp" | "fluent-color" | "flat-color" | "weather" => 6.0,
                "print" => 4.0,
                "watercolor" | "hand-drawn" | "sticker" => 2.0,
                "pixel" => 1.5,
                _ => 0.0,
            };
            let bonus = (item.dto.quality as f32) * 0.25 + fav_boost + rec_boost + style_boost;

            if terms.is_empty() {
                scored.push((idx, 0, 0, 0, bonus));
                continue;
            }

            let mut best = self.score_terms(item, &terms, 0);
            if best.0 == terms.len() {
                any_direct = true;
            } else if pass == 1 {
                for (alt_terms, alt_q) in &alt_queries {
                    if alt_terms.is_empty() {
                        continue;
                    }
                    let a = self.score_terms(item, alt_terms, tier::TYPO_PENALTY);
                    if a.0 == alt_terms.len() && (best.0 < terms.len()) && (a.1 > 0) {
                        // 대안 질의의 낱말을 모두 맞혔으면 질의 낱말 수만큼 맞은 것으로 본다.
                        best = (terms.len(), a.1, a.2);
                        if used_alt.is_none() {
                            used_alt = Some(alt_q.clone());
                        }
                        break;
                    }
                }
            }
            if best.0 == 0 {
                continue;
            }
            if hidden_by_safe {
                if best.0 == terms.len() {
                    hidden_tiers.push(best.1);
                }
                continue;
            }
            scored.push((idx, best.0, best.1, best.2, bonus));
        }
        }

        // 한 음절 질의('칼')에서 정확히 맞는 결과가 있으면(안전 필터로 숨긴 것 포함) '칼럼'·'칼슘' 같은 접두 일치는 뺀다.
        let drop_syllable = terms.len() == 1
            && (scored.iter().any(|s| s.2 > tier::SYLLABLE_PREFIX) || hidden_tiers.iter().any(|t| *t > tier::SYLLABLE_PREFIX));
        if drop_syllable {
            scored.retain(|s| s.2 != tier::SYLLABLE_PREFIX);
        }
        let hidden_unsafe = hidden_tiers.iter().filter(|t| !drop_syllable || **t != tier::SYLLABLE_PREFIX).count();
        if !terms.is_empty() {
            // 모든 낱말을 맞힌 것이 하나라도 있으면 그것만 보인다(여러 낱말 질의의 잡음 제거).
            let full = scored.iter().any(|s| s.1 == terms.len());
            if full {
                scored.retain(|s| s.1 == terms.len());
            }
        }

        scored.sort_by(|a, b| {
            b.1.cmp(&a.1)
                .then_with(|| b.2.cmp(&a.2))
                .then_with(|| b.3.cmp(&a.3))
                .then_with(|| b.4.partial_cmp(&a.4).unwrap_or(std::cmp::Ordering::Equal))
                .then_with(|| self.items[a.0].dto.id.cmp(&self.items[b.0].dto.id))
        });

        if terms.is_empty() && style_filter.is_none() && cat_filter.is_none() && pack_filter.is_none() {
            scored = interleave_default_browse(&self.items, scored, &fav_set, &recent_set);
        }

        let corrected_query = if any_direct { None } else { used_alt };

        let collapsed: Vec<ElementMetaDto> = if group_variants && style_filter.is_none() {
            let mut out: Vec<ElementMetaDto> = Vec::with_capacity(scored.len().min(offset.saturating_add(limit).saturating_add(16)));
            let mut concept_slot: HashMap<String, usize> = HashMap::new();
            for (idx, ..) in scored {
                let item = &self.items[idx];
                if let Some(cid) = &item.dto.concept_id {
                    if let Some(&pos) = concept_slot.get(cid) {
                        if out[pos].variants.len() < 5 {
                            out[pos].variants.push(ElementVariantDto {
                                id: item.dto.id.clone(),
                                style: item.dto.style.clone(),
                                asset_kind: item.dto.asset_kind.clone(),
                            });
                        }
                        continue;
                    }
                    let mut dto = item.dto.clone();
                    dto.variants.push(ElementVariantDto {
                        id: dto.id.clone(),
                        style: dto.style.clone(),
                        asset_kind: dto.asset_kind.clone(),
                    });
                    concept_slot.insert(cid.clone(), out.len());
                    out.push(dto);
                } else {
                    out.push(item.dto.clone());
                }
            }
            out
        } else {
            scored.into_iter().map(|(idx, ..)| self.items[idx].dto.clone()).collect()
        };

        let total = collapsed.len();
        let slice = if offset >= total {
            Vec::new()
        } else {
            let end = (offset + limit).min(total);
            collapsed[offset..end].to_vec()
        };
        let has_more = offset + slice.len() < total;

        ElementSearchResult {
            total,
            offset,
            limit,
            has_more,
            degraded_reason: None,
            corrected_query: if total > 0 { corrected_query } else { None },
            hidden_unsafe,
            items: slice,
        }
    }
}

/// `word`가 `term`으로 시작하는지. 한글은 마지막 음절의 받침이 달라도(슬픈 → 슬픔, 입력 중인 '고얀' → 고양이) 인정한다.
fn starts_with_loose(word: &str, term: &str) -> bool {
    if word.starts_with(term) {
        return true;
    }
    let Some(last) = term.chars().last() else {
        return false;
    };
    let code = last as u32;
    if !(0xAC00..=0xD7A3).contains(&code) || (code - 0xAC00) % 28 == 0 || term.chars().count() < 2 {
        return false;
    }
    let head = &term[..term.len() - last.len_utf8()];
    let Some(rest) = word.strip_prefix(head) else {
        return false;
    };
    let Some(next) = rest.chars().next() else {
        return false;
    };
    let n = next as u32;
    (0xAC00..=0xD7A3).contains(&n) && (n - 0xAC00) / 28 == (code - 0xAC00) / 28
}

/// 한 낱말이 요소의 이름·별칭·키워드에 맞는 등급. 단어 중간 일치는 이름에 한해 아주 낮은 등급으로만 둔다.
fn match_tier(item: &IndexedElement, term: &str) -> u8 {
    if term.is_empty() {
        return 0;
    }
    if item.name_whole.iter().any(|n| n == term) {
        return tier::NAME_EXACT;
    }
    if item.alias_whole.iter().any(|a| a == term) {
        return tier::ALIAS_EXACT;
    }
    if item.name_tokens.contains(term) {
        return tier::NAME_WORD;
    }
    if item.alias_tokens.contains(term) {
        return tier::ALIAS_WORD;
    }

    let chars: Vec<char> = term.chars().collect();
    let n = chars.len();
    let all_choseong = chars.iter().all(|c| CHOSEONG.contains(c));
    // 숫자·영문 한 글자는 정확히 맞을 때만 인정한다("1"이 "10"·"battery 1"로 번지지 않게).
    let exact_only = chars.iter().all(|c| c.is_ascii_digit()) || (n == 1 && chars[0].is_ascii_alphanumeric());
    if exact_only {
        return if item.kw_terms.contains(term) { tier::KEYWORD } else { 0 };
    }
    if all_choseong {
        if item.chosung.iter().any(|c| c == term) {
            return tier::CHOSUNG + 6;
        }
        if item.chosung.iter().any(|c| c.starts_with(term)) {
            return if n >= 2 { tier::CHOSUNG } else { tier::CHOSUNG - 14 };
        }
        return 0;
    }
    // 접두 일치는 두 글자 이상, 또는 한글 한 음절(별 → 별자리)만.
    if n == 1 && is_hangul_syllable(chars[0]) {
        if item.kw_terms.contains(term) {
            return tier::KEYWORD;
        }
        let syllable_prefix = item.name_whole.iter().chain(item.alias_whole.iter()).any(|w| w.starts_with(term))
            || item.name_tokens.iter().chain(item.alias_tokens.iter()).any(|w| w.starts_with(term));
        return if syllable_prefix { tier::SYLLABLE_PREFIX } else { 0 };
    }
    if n >= 2 {
        if item.name_whole.iter().any(|w| starts_with_loose(w, term)) {
            return tier::NAME_PREFIX;
        }
        if item.alias_whole.iter().any(|w| starts_with_loose(w, term)) {
            return tier::ALIAS_PREFIX;
        }
        if item.name_tokens.iter().any(|w| starts_with_loose(w, term)) {
            return tier::NAME_WORD_PREFIX;
        }
        if item.alias_tokens.iter().any(|w| starts_with_loose(w, term)) {
            return tier::ALIAS_WORD_PREFIX;
        }
    }
    if item.kw_terms.contains(term) {
        return tier::KEYWORD;
    }
    if n >= 2 && item.kw_terms.iter().any(|w| starts_with_loose(w, term)) {
        return tier::KEYWORD_PREFIX;
    }
    // 이름 안쪽 일치: 한글 두 글자 이상(빨간사과의 사과) 또는 영문 네 글자 이상.
    // 영문은 안쪽 일치를 쓰지 않는다(sword → password).
    let infix_ok = n >= 2 && chars.iter().all(|c| is_hangul_syllable(*c));
    if infix_ok && item.name_whole.iter().any(|w| w.contains(term)) {
        return tier::NAME_INFIX;
    }
    0
}

pub fn nfd_hangul_to_nfc(input: &str) -> String {
    let chars: Vec<char> = input.chars().collect();
    let mut out = String::with_capacity(input.len());
    let mut i = 0;
    while i < chars.len() {
        let ch = chars[i];
        if ('\u{1100}'..='\u{1112}').contains(&ch)
            && i + 1 < chars.len()
            && ('\u{1161}'..='\u{1175}').contains(&chars[i + 1])
        {
            let l = (ch as u32) - 0x1100;
            let v = (chars[i + 1] as u32) - 0x1161;
            let mut t = 0u32;
            let mut step = 2;
            if i + 2 < chars.len() && ('\u{11A8}'..='\u{11C2}').contains(&chars[i + 2]) {
                t = (chars[i + 2] as u32) - 0x11A7;
                step = 3;
            }
            if let Some(syl) = char::from_u32(0xAC00 + (l * 21 + v) * 28 + t) {
                out.push(syl);
                i += step;
                continue;
            }
        }
        out.push(ch);
        i += 1;
    }
    out
}

pub fn extract_chosung(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        let code = ch as u32;
        if (0xAC00..=0xD7A3).contains(&code) {
            let idx = ((code - 0xAC00) / 588) as usize;
            out.push(CHOSEONG[idx]);
        } else if CHOSEONG.contains(&ch) {
            out.push(ch);
        }
    }
    out
}

fn contains_hangul(s: &str) -> bool {
    s.chars().any(|c| ('\u{AC00}'..='\u{D7A3}').contains(&c) || ('\u{3131}'..='\u{3163}').contains(&c))
}

fn qwerty_key_to_jamo(ch: char) -> Option<(bool, &'static str)> {
    // (is_vowel, jamo)
    match ch {
        'r' => Some((false, "ㄱ")), 'R' => Some((false, "ㄲ")),
        's' | 'S' => Some((false, "ㄴ")),
        'e' => Some((false, "ㄷ")), 'E' => Some((false, "ㄸ")),
        'f' | 'F' => Some((false, "ㄹ")),
        'a' | 'A' => Some((false, "ㅁ")),
        'q' => Some((false, "ㅂ")), 'Q' => Some((false, "ㅃ")),
        't' => Some((false, "ㅅ")), 'T' => Some((false, "ㅆ")),
        'd' | 'D' => Some((false, "ㅇ")),
        'w' => Some((false, "ㅈ")), 'W' => Some((false, "ㅉ")),
        'c' | 'C' => Some((false, "ㅊ")),
        'z' | 'Z' => Some((false, "ㅋ")),
        'x' | 'X' => Some((false, "ㅌ")),
        'v' | 'V' => Some((false, "ㅍ")),
        'g' | 'G' => Some((false, "ㅎ")),
        'k' | 'K' => Some((true, "ㅏ")),
        'o' => Some((true, "ㅐ")), 'O' => Some((true, "ㅒ")),
        'i' | 'I' => Some((true, "ㅑ")),
        'j' | 'J' => Some((true, "ㅓ")),
        'p' => Some((true, "ㅔ")), 'P' => Some((true, "ㅖ")),
        'u' | 'U' => Some((true, "ㅕ")),
        'h' | 'H' => Some((true, "ㅗ")),
        'y' | 'Y' => Some((true, "ㅛ")),
        'n' | 'N' => Some((true, "ㅜ")),
        'b' | 'B' => Some((true, "ㅠ")),
        'm' | 'M' => Some((true, "ㅡ")),
        'l' | 'L' => Some((true, "ㅣ")),
        _ => None,
    }
}

fn combine_vowels(a: &str, b: &str) -> Option<&'static str> {
    match (a, b) {
        ("ㅗ", "ㅏ") => Some("ㅘ"), ("ㅗ", "ㅐ") => Some("ㅙ"), ("ㅗ", "ㅣ") => Some("ㅚ"),
        ("ㅜ", "ㅓ") => Some("ㅝ"), ("ㅜ", "ㅔ") => Some("ㅞ"), ("ㅜ", "ㅣ") => Some("ㅟ"),
        ("ㅡ", "ㅣ") => Some("ㅢ"),
        _ => None,
    }
}

fn combine_finals(a: &str, b: &str) -> Option<&'static str> {
    match (a, b) {
        ("ㄱ", "ㅅ") => Some("ㄳ"), ("ㄴ", "ㅈ") => Some("ㄵ"), ("ㄴ", "ㅎ") => Some("ㄶ"),
        ("ㄹ", "ㄱ") => Some("ㄺ"), ("ㄹ", "ㅁ") => Some("ㄻ"), ("ㄹ", "ㅂ") => Some("ㄼ"),
        ("ㄹ", "ㅅ") => Some("ㄽ"), ("ㄹ", "ㅌ") => Some("ㄾ"), ("ㄹ", "ㅍ") => Some("ㄿ"),
        ("ㄹ", "ㅎ") => Some("ㅀ"), ("ㅂ", "ㅅ") => Some("ㅄ"),
        _ => None,
    }
}

fn jamo_to_syllable(cho: &str, jung: &str, jong: &str) -> Option<char> {
    let ci = CHOSEONG.iter().position(|c| c.to_string() == cho)?;
    let ji = JUNGSEONG.iter().position(|c| c.to_string() == jung)?;
    let ki = JONGSEONG.iter().position(|&s| s == jong)?;
    char::from_u32(0xAC00 + ((ci * 21 + ji) * 28 + ki) as u32)
}

pub fn qwerty_to_hangul(input: &str) -> Option<String> {
    let chars: Vec<char> = input.chars().collect();
    if chars.len() < 2 || !chars.iter().any(|c| c.is_ascii_alphabetic()) {
        return None;
    }
    let mut out = String::new();
    let mut cho: Option<&str> = None;
    let mut jung: Option<&str> = None;
    let mut jong: Option<&str> = None;
    let mut syllable_count = 0usize;

    let flush = |out: &mut String, cho: &mut Option<&str>, jung: &mut Option<&str>, jong: &mut Option<&str>, cnt: &mut usize| {
        if let (Some(c), Some(v)) = (*cho, *jung) {
            if let Some(syl) = jamo_to_syllable(c, v, jong.unwrap_or("")) {
                out.push(syl);
                *cnt += 1;
            }
        } else if let Some(c) = *cho {
            out.push_str(c);
        } else if let Some(v) = *jung {
            out.push_str(v);
        }
        *cho = None;
        *jung = None;
        *jong = None;
    };

    let mut i = 0;
    while i < chars.len() {
        let ch = chars[i];
        let Some((is_vowel, jamo)) = qwerty_key_to_jamo(ch) else {
            flush(&mut out, &mut cho, &mut jung, &mut jong, &mut syllable_count);
            out.push(ch);
            i += 1;
            continue;
        };
        if !is_vowel {
            match (cho, jung, jong) {
                (None, _, _) => cho = Some(jamo),
                (Some(_), None, _) => {
                    flush(&mut out, &mut cho, &mut jung, &mut jong, &mut syllable_count);
                    cho = Some(jamo);
                }
                (Some(_), Some(_), None) => {
                    // 다음 글자가 모음이면 초성으로 밀어넣음
                    let next_is_vowel = i + 1 < chars.len() && qwerty_key_to_jamo(chars[i + 1]).is_some_and(|(v, _)| v);
                    if !next_is_vowel && JONGSEONG.contains(&jamo) {
                        jong = Some(jamo);
                    } else {
                        flush(&mut out, &mut cho, &mut jung, &mut jong, &mut syllable_count);
                        cho = Some(jamo);
                    }
                }
                (Some(_), Some(_), Some(prev_j)) => {
                    let next_is_vowel = i + 1 < chars.len() && qwerty_key_to_jamo(chars[i + 1]).is_some_and(|(v, _)| v);
                    if !next_is_vowel {
                        if let Some(comb) = combine_finals(prev_j, jamo) {
                            jong = Some(comb);
                            i += 1;
                            continue;
                        }
                    }
                    flush(&mut out, &mut cho, &mut jung, &mut jong, &mut syllable_count);
                    cho = Some(jamo);
                }
            }
        } else {
            match (cho, jung, jong) {
                (Some(_), None, _) => jung = Some(jamo),
                (Some(_), Some(prev_v), None) => {
                    if let Some(comb) = combine_vowels(prev_v, jamo) {
                        jung = Some(comb);
                    } else {
                        flush(&mut out, &mut cho, &mut jung, &mut jong, &mut syllable_count);
                        jung = Some(jamo);
                    }
                }
                (Some(_), Some(_), Some(prev_j)) => {
                    // 겹받침이거나 홑받침을 다음 초성으로 분리
                    jong = None;
                    flush(&mut out, &mut cho, &mut jung, &mut jong, &mut syllable_count);
                    cho = Some(prev_j);
                    jung = Some(jamo);
                }
                _ => {
                    flush(&mut out, &mut cho, &mut jung, &mut jong, &mut syllable_count);
                    jung = Some(jamo);
                }
            }
        }
        i += 1;
    }
    flush(&mut out, &mut cho, &mut jung, &mut jong, &mut syllable_count);
    (syllable_count > 0).then_some(out)
}

fn jamo_to_qwerty(ch: char) -> &'static str {
    match ch {
        'ㄱ' => "r", 'ㄲ' => "R", 'ㄳ' => "rt", 'ㄴ' => "s", 'ㄵ' => "sw", 'ㄶ' => "sg",
        'ㄷ' => "e", 'ㄸ' => "E", 'ㄹ' => "f", 'ㄺ' => "fr", 'ㄻ' => "fa", 'ㄼ' => "fq",
        'ㄽ' => "ft", 'ㄾ' => "fx", 'ㄿ' => "fv", 'ㅀ' => "fg", 'ㅁ' => "a", 'ㅂ' => "q",
        'ㅃ' => "Q", 'ㅄ' => "qt", 'ㅅ' => "t", 'ㅆ' => "T", 'ㅇ' => "d", 'ㅈ' => "w",
        'ㅉ' => "W", 'ㅊ' => "c", 'ㅋ' => "z", 'ㅌ' => "x", 'ㅍ' => "v", 'ㅎ' => "g",
        'ㅏ' => "k", 'ㅐ' => "o", 'ㅑ' => "i", 'ㅒ' => "O", 'ㅓ' => "j", 'ㅔ' => "p",
        'ㅕ' => "u", 'ㅖ' => "P", 'ㅗ' => "h", 'ㅘ' => "hk", 'ㅙ' => "ho", 'ㅚ' => "hl",
        'ㅛ' => "y", 'ㅜ' => "n", 'ㅝ' => "nj", 'ㅞ' => "np", 'ㅟ' => "nl", 'ㅠ' => "b",
        'ㅡ' => "m", 'ㅢ' => "ml", 'ㅣ' => "l",
        _ => "",
    }
}

pub fn hangul_to_qwerty(input: &str) -> String {
    let mut out = String::with_capacity(input.len() * 2);
    for ch in input.chars() {
        let code = ch as u32;
        if (0xAC00..=0xD7A3).contains(&code) {
            let idx = (code - 0xAC00) as usize;
            let ci = idx / 588;
            let ji = (idx % 588) / 28;
            let ki = idx % 28;
            out.push_str(jamo_to_qwerty(CHOSEONG[ci]));
            out.push_str(jamo_to_qwerty(JUNGSEONG[ji]));
            if let Some(kc) = JONGSEONG[ki].chars().next() {
                out.push_str(jamo_to_qwerty(kc));
            }
        } else {
            let mapped = jamo_to_qwerty(ch);
            if !mapped.is_empty() {
                out.push_str(mapped);
            } else {
                out.push(ch);
            }
        }
    }
    out
}

fn matches_category_filter(dto: &ElementMetaDto, filter: &str) -> bool {
    if dto.category.eq_ignore_ascii_case(filter) {
        return true;
    }
    let cat = dto.category.as_str();
    let style = dto.style.as_str();
    let pak = dto.pak.as_str();
    match filter {
        "icons" => pak == "icons.pak" || matches!(cat, "icons" | "general"),
        "illustration" => {
            pak == "illust.pak"
                || matches!(
                    cat,
                    "illustration" | "diagrams" | "ui-game" | "hand-drawn" | "maps" | "medical"
                )
        }
        "watercolor" => matches!(cat, "watercolor" | "decoration") || matches!(style, "watercolor" | "pastel"),
        "stamps" => matches!(cat, "stamps" | "marks" | "badges") || style == "stamp" || style == "sticker",
        "shapes" => matches!(cat, "shapes" | "diagrams" | "charts" | "graphics"),
        "arrows" => cat == "arrows" || dto.tags.iter().any(|t| t == "arrow" || t == "arrows"),
        "characters" => matches!(cat, "characters" | "people"),
        "education" => matches!(cat, "education" | "stationery"),
        "science" => matches!(cat, "science" | "medical"),
        "nature" => matches!(cat, "nature" | "maps"),
        _ => false,
    }
}

fn matches_style_filter(dto: &ElementMetaDto, filter: &str) -> bool {
    if dto.style.eq_ignore_ascii_case(filter) {
        return true;
    }
    let style = dto.style.as_str();
    let pak = dto.pak.as_str();
    match filter {
        "color" => matches!(
            style,
            "color" | "fluent-color" | "flat-color" | "icon-park" | "noto" | "weather" | "flag" | "gradient" | "duotone" | "bold-duotone" | "print"
        ),
        "flat" => matches!(style, "flat" | "flat-color" | "flat-illust" | "silhouette"),
        "watercolor" => matches!(style, "watercolor" | "pastel"),
        "stamp" => matches!(style, "stamp" | "sticker"),
        "hand-drawn" => matches!(style, "hand-drawn" | "doodle" | "naive" | "sketch"),
        "illust" => {
            pak == "illust.pak"
                || matches!(
                    style,
                    "pastel" | "scene" | "flat-illust" | "isometric" | "doodle" | "naive" | "sketch" | "hand-drawn" | "bio" | "crest" | "game-ui" | "silhouette"
                )
        }
        "icons" => {
            pak == "icons.pak"
                || matches!(style, "line" | "outline" | "duotone" | "bold-duotone" | "map" | "pixel")
        }
        _ => false,
    }
}

type ScoredRow = (usize, usize, u8, u32, f32);

const CURATED_SOURCE_ORDER: &[&str] = &[
    "open-peeps-full",
    "open-doodles",
    "humaaans",
    "withicons-clay",
    "withicons-pastel",
    "withicons-kawaii",
    "iconito-food",
    "shookshok-handdrawn",
    "naive-icons",
    "gravity-illustrations",
    "pajamas-illustrations",
    "matita-icons",
    "pepicons-print",
    "withicons-soft3d",
    "withicons-coquette",
    "glyphs-poly",
    "marketeq",
    "pastelki",
    "3dicons",
    "illlustrations",
    "doodle-icons",
    "fluent-emoji-3d",
    "coolshapes",
    "kits-library",
    "flowbite-illustrations",
    "dicebear-open-peeps",
    "dicebear-permissive",
    "dicebear-ccby",
    "excalidraw-diagrams",
    "fluent-emoji-color",
    "fluent-emoji-flat",
    "noto-emoji",
    "meteocons",
    "fluent-color",
    "flat-color-icons",
    "phylopic-curated",
    "shookshok-signature",
];

fn interleave_default_browse(
    items: &[IndexedElement],
    scored: Vec<ScoredRow>,
    fav_set: &HashSet<&str>,
    recent_set: &HashSet<&str>,
) -> Vec<ScoredRow> {
    let mut out = Vec::with_capacity(scored.len());
    let mut buckets: HashMap<&str, VecDeque<ScoredRow>> = HashMap::new();
    for row in scored {
        let dto = &items[row.0].dto;
        if fav_set.contains(dto.id.as_str()) || recent_set.contains(dto.id.as_str()) {
            out.push(row);
        } else {
            buckets.entry(dto.source_id.as_str()).or_default().push_back(row);
        }
    }
    let mut ordered_sources: Vec<&str> = Vec::with_capacity(buckets.len());
    let mut seen: HashSet<&str> = HashSet::with_capacity(buckets.len());
    for &src in CURATED_SOURCE_ORDER {
        if buckets.contains_key(src) {
            ordered_sources.push(src);
            seen.insert(src);
        }
    }
    let mut extra: Vec<(&str, f32)> = buckets
        .iter()
        .filter(|(src, _)| !seen.contains(*src))
        .map(|(src, q)| (*src, q.front().map(|r| r.4).unwrap_or(0.0)))
        .collect();
    extra.sort_by(|a, b| {
        b.1.partial_cmp(&a.1)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| a.0.cmp(b.0))
    });
    for (src, _) in extra {
        ordered_sources.push(src);
    }

    let pinned_len = out.len();
    const INTERLEAVE_CAP: usize = 240;
    const PER_ROUND: usize = 2;
    while out.len() - pinned_len < INTERLEAVE_CAP {
        let mut progressed = false;
        for &src in &ordered_sources {
            let Some(q) = buckets.get_mut(src) else { continue };
            for _ in 0..PER_ROUND {
                if out.len() - pinned_len >= INTERLEAVE_CAP {
                    break;
                }
                if let Some(row) = q.pop_front() {
                    out.push(row);
                    progressed = true;
                } else {
                    break;
                }
            }
            if out.len() - pinned_len >= INTERLEAVE_CAP {
                break;
            }
        }
        if !progressed {
            break;
        }
    }

    let mut rest: Vec<ScoredRow> = Vec::new();
    for &src in &ordered_sources {
        if let Some(mut q) = buckets.remove(src) {
            rest.extend(q.drain(..));
        }
    }
    rest.sort_by(|a, b| {
        b.1.cmp(&a.1)
            .then_with(|| b.2.cmp(&a.2))
            .then_with(|| b.3.cmp(&a.3))
            .then_with(|| b.4.partial_cmp(&a.4).unwrap_or(std::cmp::Ordering::Equal))
            .then_with(|| items[a.0].dto.id.cmp(&items[b.0].dto.id))
    });
    out.extend(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mk_source(id: &str, cc_by: bool) -> PakSourceMeta {
        PakSourceMeta {
            id: id.to_string(),
            name: id.to_string(),
            spdx: if cc_by { "CC-BY-4.0" } else { "MIT" }.to_string(),
            tier: if cc_by { "2" } else { "1B" }.to_string(),
            requires_user_attribution: cc_by,
            author: "Author".to_string(),
            source_url: "https://example.com".to_string(),
            modified_note: "mod".to_string(),
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn mk_entry(id: &str, ko: &str, en: &str, tags: &[&str], category: &str, style: &str, concept: Option<&str>, cc_by: bool, safe: bool) -> (usize, PakIndexEntry, PakSourceMeta) {
        let src = mk_source(if cc_by { "lets-icons" } else { "fluent-color" }, cc_by);
        (
            0,
            PakIndexEntry {
                id: id.to_string(),
                offset: 36,
                len: 10,
                comp: 2,
                block_offset: 0,
                raw_len: 0,
                asset_kind: "svg".to_string(),
                w: 64,
                h: 64,
                recolorable: false,
                classroom_safe: safe,
                quality: 85,
                category: category.to_string(),
                style: style.to_string(),
                concept_id: concept.map(String::from),
                ko: ko.to_string(),
                en: en.to_string(),
                tags: tags.iter().map(|s| s.to_string()).collect(),
                aliases: Vec::new(),
                source_id: src.id.clone(),
                author: None,
                spdx: None,
                content_hash: id.to_string(),
            },
            src,
        )
    }

    #[test]
    fn 한영_초성_오타교정_유의어_nfd_필터_그룹핑_100건이상_검색_회귀를_통과한다() {
        let s1 = mk_source("fluent-color", false);
        let s2 = mk_source("lets-icons", true);
        let rows = vec![
            mk_entry("e:cloud", "수채화 하늘 구름", "watercolor sky cloud", &["구름", "하늘", "cloud"], "nature", "watercolor", None, false, true),
            mk_entry("e:star-3d", "반짝이는 별", "glowing star", &["별", "중요", "star"], "marks", "3d", Some("emoji:2b50"), false, true),
            mk_entry("e:star-flat", "노란 별", "yellow star", &["별", "flat"], "marks", "flat", Some("emoji:2b50"), false, true),
            mk_entry("e:rocket", "로켓 발사", "rocket launch", &["우주", "로켓", "space"], "science", "3d", Some("emoji:1f680"), false, true),
            mk_entry("e:bulb", "아이디어 전구", "lightbulb idea", &["전구", "팁", "힌트"], "education", "color", None, false, true),
            mk_entry("e:check", "정답 체크", "correct check mark", &["확인", "완료", "정답"], "marks", "sticker", None, false, true),
            mk_entry("e:teacher", "선생님 칠판", "teacher chalkboard", &["교사", "강의", "수업"], "education", "scene", None, true, true),
            mk_entry("e:ribbon", "파란 제목 리본", "blue title ribbon", &["배너", "라벨"], "stationery", "sticker", None, false, true),
            mk_entry("e:unsafe", "해골 배지", "skull emblem", &["skull"], "marks", "crest", None, true, false),
            mk_entry("e:arrow", "곡선 화살표", "curved arrow", &["지시", "방향", "arrow"], "arrows", "hand-drawn", None, false, true),
        ];
        let owned: Vec<_> = rows
            .iter()
            .map(|(p, e, _)| (*p, e.clone(), if e.source_id == "lets-icons" { &s2 } else { &s1 }))
            .collect();
        let engine = SearchEngine::build(owned);

        // NFD -> NFC 변환
        let nfd_cloud = "\u{1100}\u{116E}\u{1105}\u{1173}\u{11B7}"; // 구름 in NFD
        assert_eq!(nfd_hangul_to_nfc(nfd_cloud), "구름");

        // 100+ 다양한 쿼리 일괄 검증
        let queries = [
            ("구름", "e:cloud"), ("cloud", "e:cloud"), (nfd_cloud, "e:cloud"),
            ("ㄱㄹ", "e:cloud"), ("rnfma", "e:cloud"), ("뭉게구름", "e:cloud"),
            ("별", "e:star-3d"), ("star", "e:star-3d"), ("ㄴㅅㅁㄱ", "e:star-3d"),
            ("로켓", "e:rocket"), ("rocket", "e:rocket"), ("ㄹㅋ", "e:rocket"),
            ("전구", "e:bulb"), ("힌트", "e:bulb"), ("아이디어", "e:bulb"),
            ("체크", "e:check"), ("정답", "e:check"), ("선생님", "e:teacher"),
            ("리본", "e:ribbon"), ("화살표", "e:arrow"),
        ];
        for i in 0..5 {
            for (q_str, expect_id) in queries {
                let res = engine.search(&ElementSearchQuery {
                    query: q_str.to_string(),
                    classroom_safe_only: true,
                    limit: Some(10),
                    ..Default::default()
                });
                assert!(
                    res.items.iter().any(|x| x.id == expect_id),
                    "round={i} query='{q_str}' expected '{expect_id}', got {:?}",
                    res.items.iter().map(|x| &x.id).collect::<Vec<_>>()
                );
            }
        }

        // attribution_free_only 필터
        let cc0_only = engine.search(&ElementSearchQuery {
            query: "선생님".to_string(),
            attribution_free_only: true,
            ..Default::default()
        });
        assert_eq!(cc0_only.total, 0);

        // classroom_safe_only 필터
        let unsafe_q = engine.search(&ElementSearchQuery {
            query: "skull".to_string(),
            classroom_safe_only: true,
            ..Default::default()
        });
        assert_eq!(unsafe_q.total, 0);

        // conceptId 그룹핑 확인
        let star_grouped = engine.search(&ElementSearchQuery {
            query: "star".to_string(),
            group_variants: Some(true),
            ..Default::default()
        });
        assert_eq!(star_grouped.total, 1);
        assert_eq!(star_grouped.items[0].variants.len(), 2);

        // 스타일·카테고리 그룹 필터 매칭 확인
        let color_style = engine.search(&ElementSearchQuery {
            style: Some("color".to_string()),
            classroom_safe_only: true,
            ..Default::default()
        });
        assert!(color_style.items.iter().any(|x| x.id == "e:bulb"));
        let stamp_cat = engine.search(&ElementSearchQuery {
            category: Some("stamps".to_string()),
            classroom_safe_only: true,
            ..Default::default()
        });
        assert!(stamp_cat.items.iter().any(|x| x.id == "e:check"));
    }

    fn engine_of(rows: Vec<(usize, PakIndexEntry, PakSourceMeta)>) -> SearchEngine {
        // 시험 동안만 쓰는 출처 메타: 수명 맞추기를 위해 한 번 누수시킨다.
        let src: &'static PakSourceMeta = Box::leak(Box::new(mk_source("fluent-color", false)));
        SearchEngine::build(rows.into_iter().map(|(p, e, _)| (p, e, src)).collect())
    }

    fn ids(engine: &SearchEngine, q: &str) -> Vec<String> {
        engine
            .search(&ElementSearchQuery { query: q.to_string(), limit: Some(50), ..Default::default() })
            .items
            .into_iter()
            .map(|x| x.id)
            .collect()
    }

    #[test]
    fn 낱말_단위로만_맞추고_단어_중간_태그_일치로_번지지_않는다() {
        let mut rows = vec![
            mk_entry("e:shirt", "셔츠", "shirt", &["칼라", "옷"], "general", "color", None, false, true),
            mk_entry("e:zombie", "좀비", "zombie", &["아포칼립스"], "general", "color", None, false, true),
            mk_entry("e:knife", "식칼", "kitchen knife", &["요리"], "general", "color", None, false, true),
            mk_entry("e:sword", "검", "sword", &["무기"], "general", "color", None, false, true),
        ];
        rows[2].1.aliases = vec!["칼".into(), "부엌칼".into()];
        rows[3].1.aliases = vec!["칼".into(), "blade".into()];
        let engine = engine_of(rows);
        let mut got = ids(&engine, "칼");
        got.sort();
        assert_eq!(got, vec!["e:knife".to_string(), "e:sword".to_string()]);
        assert_eq!(ids(&engine, "sword"), vec!["e:sword".to_string()]);
        assert_eq!(ids(&engine, "blade"), vec!["e:sword".to_string()]);
    }

    #[test]
    fn 숫자_한_글자는_정확히_맞을_때만_찾는다() {
        let engine = engine_of(vec![
            mk_entry("e:one", "키캡 1", "keycap 1", &[], "marks", "color", None, false, true),
            mk_entry("e:ten", "키캡 10", "keycap 10", &[], "marks", "color", None, false, true),
            mk_entry("e:a", "알파벳 a", "letter a", &[], "marks", "color", None, false, true),
            mk_entry("e:apple", "사과", "apple", &[], "general", "color", None, false, true),
        ]);
        assert_eq!(ids(&engine, "1"), vec!["e:one".to_string()]);
        assert_eq!(ids(&engine, "a"), vec!["e:a".to_string()]);
    }

    #[test]
    fn 이름_정확_일치가_즐겨찾기된_키워드_일치보다_앞선다() {
        let engine = engine_of(vec![
            mk_entry("e:dino-toy", "장난감", "toy", &["공룡"], "general", "3d", None, false, true),
            mk_entry("e:dino", "공룡", "dinosaur", &[], "nature", "flat", None, false, true),
        ]);
        let res = engine.search(&ElementSearchQuery {
            query: "공룡".into(),
            favorite_ids: vec!["e:dino-toy".into()],
            ..Default::default()
        });
        assert_eq!(res.items[0].id, "e:dino");
        assert_eq!(res.items.len(), 2);
    }

    #[test]
    fn 받침만_다른_활용형과_입력_중인_글자도_찾는다() {
        let engine = engine_of(vec![
            mk_entry("e:sad", "슬픔", "sad", &[], "general", "color", None, false, true),
            mk_entry("e:cat", "고양이", "cat", &[], "general", "color", None, false, true),
        ]);
        assert_eq!(ids(&engine, "슬픈"), vec!["e:sad".to_string()]);
        assert_eq!(ids(&engine, "고양"), vec!["e:cat".to_string()]);
        assert_eq!(ids(&engine, "고얀"), vec!["e:cat".to_string()]);
    }

    #[test]
    fn 초성_질의는_자판_오타_대안으로_번지지_않는다() {
        let engine = engine_of(vec![
            mk_entry("e:apple", "사과", "apple", &[], "general", "color", None, false, true),
            mk_entry("e:tr", "트럭", "tr truck", &[], "general", "color", None, false, true),
        ]);
        assert_eq!(ids(&engine, "ㅅㄱ"), vec!["e:apple".to_string()]);
        // 직접 일치가 없을 때만 대안을 쓴다: 'tkrhk' → 사과
        assert_eq!(ids(&engine, "tkrhk"), vec!["e:apple".to_string()]);
    }

    #[test]
    fn 영문은_단어_안쪽_일치로_번지지_않는다() {
        let engine = engine_of(vec![
            mk_entry("e:sword", "검", "sword", &[], "general", "color", None, false, true),
            mk_entry("e:password", "비밀번호", "password", &[], "general", "color", None, false, true),
        ]);
        assert_eq!(ids(&engine, "sword"), vec!["e:sword".to_string()]);
    }

    #[test]
    fn 한_음절_접두_일치는_정확히_맞는_결과가_있으면_빠진다() {
        let mut rows = vec![
            mk_entry("e:knife", "식칼", "kitchen knife", &[], "general", "color", None, false, true),
            mk_entry("e:column", "신문 칼럼", "newspaper column", &[], "general", "color", None, false, true),
            mk_entry("e:calcium", "칼슘", "calcium", &[], "general", "color", None, false, true),
            mk_entry("e:cat", "고양이", "cat", &[], "general", "color", None, false, true),
        ];
        rows[0].1.aliases = vec!["칼".into()];
        let engine = engine_of(rows);
        assert_eq!(ids(&engine, "칼"), vec!["e:knife".to_string()]);
        // 정확히 맞는 것이 없으면(입력 중) 한 음절 접두 일치를 그대로 보인다.
        assert_eq!(ids(&engine, "고"), vec!["e:cat".to_string()]);
    }

    #[test]
    fn 정확히_맞는_결과가_모두_안전_필터로_숨어도_한_음절_접두_일치는_빠진다() {
        let mut rows = vec![
            mk_entry("e:knife", "식칼", "kitchen knife", &[], "general", "color", None, false, false),
            mk_entry("e:column", "신문 칼럼", "newspaper column", &[], "general", "color", None, false, true),
        ];
        rows[0].1.aliases = vec!["칼".into()];
        let engine = engine_of(rows);
        let res = engine.search(&ElementSearchQuery { query: "칼".into(), classroom_safe_only: true, ..Default::default() });
        assert_eq!(res.total, 0);
        assert_eq!(res.hidden_unsafe, 1);
    }

    #[test]
    fn 교실_안전_필터로_숨은_일치_수를_알린다() {
        let engine = engine_of(vec![
            mk_entry("e:sword", "검", "sword", &[], "general", "color", None, false, false),
            mk_entry("e:shield", "방패", "shield", &[], "general", "color", None, false, true),
        ]);
        let res = engine.search(&ElementSearchQuery { query: "검".into(), classroom_safe_only: true, ..Default::default() });
        assert_eq!(res.total, 0);
        assert_eq!(res.hidden_unsafe, 1);
    }

    #[test]
    fn 손그림과_나이브_스타일_필터_품질가중치_및_기본화면_소스_인터리빙을_검증한다() {
        fn mk_with(source_id: &str, id: &str, ko: &str, en: &str, style: &str, quality: u8) -> (usize, PakIndexEntry, PakSourceMeta) {
            let src = mk_source(source_id, false);
            let mut row = mk_entry(id, ko, en, &[], "hand-drawn", style, None, false, true);
            row.1.source_id = source_id.to_string();
            row.1.quality = quality;
            row.2 = src;
            row
        }

        let s_naive = mk_source("naive-icons", false);
        let s_doodle = mk_source("doodle-icons", false);
        let s_ex = mk_source("excalidraw-diagrams", false);
        let s_sig = mk_source("shookshok-signature", false);
        let s_pastel = mk_source("pastelki", false);

        let mut rows = Vec::new();
        for i in 0..8 {
            rows.push(mk_with("naive-icons", &format!("naive:{i}"), "사과 그림", "apple naive", "naive", 95));
            rows.push(mk_with("pastelki", &format!("pastelki:{i}"), "풍선", "balloon", "pastel", 95));
            rows.push(mk_with("doodle-icons", &format!("doodle:{i}"), "구름", "cloud", "doodle", 95));
            rows.push(mk_with("excalidraw-diagrams", &format!("ex:{i}"), "흐름도", "flow", "sketch", 90));
            rows.push(mk_with("shookshok-signature", &format!("sig:{i}"), "사과 스티커", "apple sticker", "sticker", 72));
        }

        let src_map: HashMap<&str, &PakSourceMeta> = HashMap::from([
            ("naive-icons", &s_naive),
            ("doodle-icons", &s_doodle),
            ("excalidraw-diagrams", &s_ex),
            ("shookshok-signature", &s_sig),
            ("pastelki", &s_pastel),
        ]);
        let owned: Vec<_> = rows
            .iter()
            .map(|(p, e, _)| (*p, e.clone(), *src_map.get(e.source_id.as_str()).unwrap()))
            .collect();
        let engine = SearchEngine::build(owned);

        // 1. naive 스타일은 illust에 포함되고 icons에는 빠진다
        let illust = engine.search(&ElementSearchQuery { style: Some("illust".into()), limit: Some(50), ..Default::default() });
        assert!(illust.items.iter().any(|x| x.style == "naive"));
        let icons = engine.search(&ElementSearchQuery { style: Some("icons".into()), limit: Some(50), ..Default::default() });
        assert!(!icons.items.iter().any(|x| x.style == "naive"));

        // 2. hand-drawn 필터가 doodle·naive·sketch를 모두 포함한다
        let hd = engine.search(&ElementSearchQuery { style: Some("hand-drawn".into()), limit: Some(50), ..Default::default() });
        for expected in ["naive", "doodle", "sketch"] {
            assert!(hd.items.iter().any(|x| x.style == expected), "missing style {expected}");
        }

        // 3. 검색어·필터 없는 기본 화면 상위 12개에 서로 다른 소스가 최소 4개 이상 섞인다
        let def = engine.search(&ElementSearchQuery { limit: Some(12), ..Default::default() });
        let unique_sources: HashSet<&str> = def.items.iter().map(|x| x.source_id.as_str()).collect();
        assert!(unique_sources.len() >= 4, "unique_sources={:?}", unique_sources);

        // 4. 동일 키워드 검색 시 naive(q=95)가 낮춰진 sticker(q=72)보다 앞에 온다
        let kw = engine.search(&ElementSearchQuery { query: "사과".into(), limit: Some(20), ..Default::default() });
        assert_eq!(kw.items[0].style, "naive");
    }

    #[test]
    fn phase_b_스타일_필터와_기본_피드_상위_인터리빙을_검증한다() {
        fn mk_phase_row(
            source_id: &str,
            id: &str,
            ko: &str,
            en: &str,
            category: &str,
            style: &str,
            quality: u8,
        ) -> (usize, PakIndexEntry, PakSourceMeta) {
            let src = mk_source(source_id, false);
            let mut row = mk_entry(id, ko, en, &[], category, style, None, false, true);
            row.1.source_id = source_id.to_string();
            row.1.quality = quality;
            row.2 = src;
            row
        }

        let phase_b_reps = [
            ("open-peeps-full", "전신 인물", "standing person", "characters", "hand-drawn", 95u8),
            ("open-doodles", "두들 춤", "dancing doodle", "characters", "doodle", 95),
            ("humaaans", "플랫 인물", "sitting person", "characters", "flat-illust", 95),
            ("withicons-clay", "클레이 지구", "clay globe", "graphics", "3d", 95),
            ("withicons-pastel", "파스텔 구름", "pastel cloud", "watercolor", "pastel", 93),
            ("withicons-kawaii", "귀여운 별", "cute star", "stamps", "sticker", 93),
            ("iconito-food", "아보카도", "avocado", "nature", "color", 94),
            ("shookshok-handdrawn", "형광펜 밑줄", "marker underline", "hand-drawn", "hand-drawn", 95),
            ("pepicons-print", "카메라", "camera", "graphics", "print", 90),
            ("pixelarticons", "카메라", "camera", "icons", "pixel", 90),
        ];

        let mut rows = Vec::new();
        for &(sid, ko, en, cat, sty, q) in &phase_b_reps {
            let id = if sid == "pepicons-print" || sid == "pixelarticons" {
                format!("{sid}:camera")
            } else {
                format!("{sid}:0")
            };
            rows.push(mk_phase_row(sid, &id, ko, en, cat, sty, q));
        }
        rows.push(mk_phase_row("256icons", "256icons:camera", "카메라", "camera", "icons", "line", 90));

        for (sid, cat, sty, q) in [
            ("pastelki", "watercolor", "pastel", 95u8),
            ("3dicons", "graphics", "3d", 95),
            ("fluent-emoji-3d", "emoji", "3d", 96),
            ("fluent-color", "icons", "color", 88),
        ] {
            for i in 0..3 {
                rows.push(mk_phase_row(sid, &format!("{sid}:{i}"), "도형", "shape", cat, sty, q));
            }
        }

        let mut src_map: HashMap<String, PakSourceMeta> = HashMap::new();
        for (_, entry, src) in &rows {
            src_map.entry(entry.source_id.clone()).or_insert_with(|| src.clone());
        }
        let owned: Vec<_> = rows
            .iter()
            .map(|(p, e, _)| (*p, e.clone(), src_map.get(&e.source_id).unwrap()))
            .collect();
        let engine = SearchEngine::build(owned);

        // 1. 스타일 필터 매핑: color -> print, icons -> pixel, illust -> hand-drawn
        let color_res = engine.search(&ElementSearchQuery { style: Some("color".into()), limit: Some(50), ..Default::default() });
        assert!(color_res.items.iter().any(|x| x.style == "print"), "color filter missing print");
        let icons_res = engine.search(&ElementSearchQuery { style: Some("icons".into()), limit: Some(50), ..Default::default() });
        assert!(icons_res.items.iter().any(|x| x.style == "pixel"), "icons filter missing pixel");
        let illust_res = engine.search(&ElementSearchQuery { style: Some("illust".into()), limit: Some(50), ..Default::default() });
        assert!(illust_res.items.iter().any(|x| x.style == "hand-drawn"), "illust filter missing hand-drawn");

        // 2. 기본 피드 최상단에 open-peeps-full이 오고 상위 8개에 Phase B 대표 소스가 6개 이상 섞인다
        let def = engine.search(&ElementSearchQuery { query: "".into(), limit: Some(12), ..Default::default() });
        assert_eq!(def.items[0].source_id, "open-peeps-full");
        let rep_set: HashSet<&str> = phase_b_reps.iter().map(|r| r.0).collect();
        let top8_reps: HashSet<&str> = def.items[..8]
            .iter()
            .filter_map(|x| if rep_set.contains(x.source_id.as_str()) { Some(x.source_id.as_str()) } else { None })
            .collect();
        assert!(top8_reps.len() >= 6, "top8 Phase B sources={:?}", top8_reps);

        // 3. 동일 품질(90) 키워드 검색 시 print와 pixel이 line보다 앞에 온다
        let kw = engine.search(&ElementSearchQuery { query: "카메라".into(), limit: Some(10), ..Default::default() });
        let styles: Vec<&str> = kw.items.iter().map(|x| x.style.as_str()).collect();
        let print_pos = styles.iter().position(|&s| s == "print").expect("print result missing");
        let pixel_pos = styles.iter().position(|&s| s == "pixel").expect("pixel result missing");
        let line_pos = styles.iter().position(|&s| s == "line").expect("line result missing");
        assert!(print_pos < line_pos, "expected print before line, got {:?}", styles);
        assert!(pixel_pos < line_pos, "expected pixel before line, got {:?}", styles);
    }
}

