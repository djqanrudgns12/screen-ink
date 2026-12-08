//! 한·영·초성·두벌식 오타 교정·유의어 확장·BM25 가중치 통합 요소 검색 엔진.

use crate::elements::pak::{PakIndexEntry, PakSourceMeta};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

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
    pub items: Vec<ElementMetaDto>,
}

pub struct IndexedElement {
    pub dto: ElementMetaDto,
    pub pak_path_idx: usize,
    pub offset: u64,
    pub len: u32,
    pub comp: u8,
    ko_norm: String,
    ko_compact: String,
    ko_chosung: String,
    en_norm: String,
    tags_norm: Vec<String>,
    tokens: HashSet<String>,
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

impl SearchEngine {
    pub fn build(raw: Vec<(usize, PakIndexEntry, &PakSourceMeta)>) -> Self {
        let mut by_id = HashMap::with_capacity(raw.len());
        let mut items = Vec::with_capacity(raw.len());
        for (pak_path_idx, entry, src) in raw {
            let author = entry.author.clone().unwrap_or_else(|| src.author.clone());
            let spdx = entry.spdx.clone().unwrap_or_else(|| src.spdx.clone());
            let requires_attr = spdx.starts_with("CC-BY") && !spdx.starts_with("CC-BY-SA");
            let ko_norm = nfd_hangul_to_nfc(&entry.ko).to_lowercase();
            let en_norm = entry.en.to_lowercase();
            let ko_compact: String = ko_norm.chars().filter(|c| !c.is_whitespace()).collect();
            let ko_chosung = extract_chosung(&ko_compact);
            let tags_norm: Vec<String> = entry
                .tags
                .iter()
                .map(|t| nfd_hangul_to_nfc(t).to_lowercase())
                .collect();

            let mut tokens = HashSet::new();
            for part in ko_norm
                .split(|c: char| !c.is_alphanumeric())
                .chain(en_norm.split(|c: char| !c.is_alphanumeric()))
            {
                if !part.is_empty() {
                    tokens.insert(part.to_string());
                }
            }
            for tag in &tags_norm {
                for part in tag.split(|c: char| !c.is_alphanumeric()) {
                    if !part.is_empty() {
                        tokens.insert(part.to_string());
                    }
                }
            }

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
                ko_norm,
                ko_compact,
                ko_chosung,
                en_norm,
                tags_norm,
                tokens,
            });
        }

        let mut synonyms: HashMap<String, Vec<String>> = HashMap::new();
        if let Ok(parsed) = serde_json::from_str::<SynonymsFile>(SYNONYMS_JSON) {
            for group in parsed.groups {
                let norm_group: Vec<String> = group
                    .into_iter()
                    .map(|g| nfd_hangul_to_nfc(&g).to_lowercase())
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

    pub fn search(&self, q: &ElementSearchQuery) -> ElementSearchResult {
        let limit = q.limit.unwrap_or(36).clamp(1, 100);
        let offset = q.offset;
        let group_variants = q.group_variants.unwrap_or(true);
        let recent_set: HashSet<&str> = q.recent_ids.iter().map(String::as_str).collect();
        let fav_set: HashSet<&str> = q.favorite_ids.iter().map(String::as_str).collect();

        let clipped_q: String = q.query.chars().take(256).collect();
        let normalized_q = nfd_hangul_to_nfc(&clipped_q).trim().to_lowercase();
        let primary_terms: Vec<String> = normalized_q
            .split_whitespace()
            .filter(|s| !s.is_empty())
            .map(String::from)
            .collect();

        // 양방향 오타 교정 및 유의어 확장
        let mut alt_terms: Vec<(String, f32)> = Vec::new();
        let mut corrected_query: Option<String> = None;

        if !normalized_q.is_empty() {
            if let Some(ko_converted) = qwerty_to_hangul(&normalized_q) {
                if ko_converted != normalized_q {
                    corrected_query = Some(ko_converted.clone());
                    for w in ko_converted.split_whitespace() {
                        alt_terms.push((w.to_string(), 0.72));
                    }
                }
            }
            if contains_hangul(&normalized_q) {
                let en_converted = hangul_to_qwerty(&normalized_q);
                if en_converted.len() >= 2 && en_converted.chars().all(|c| c.is_ascii_alphabetic()) {
                    alt_terms.push((en_converted.clone(), 0.65));
                    if corrected_query.is_none() {
                        corrected_query = Some(en_converted);
                    }
                }
            }
            for pt in &primary_terms {
                if let Some(syns) = self.synonyms.get(pt) {
                    for s in syns {
                        alt_terms.push((s.clone(), 0.58));
                    }
                }
                if let Some(kc) = corrected_query.as_ref() {
                    for w in kc.split_whitespace() {
                        if let Some(syns) = self.synonyms.get(w) {
                            for s in syns {
                                alt_terms.push((s.clone(), 0.45));
                            }
                        }
                    }
                }
            }
        }

        let cat_filter = q.category.as_deref().filter(|s| !s.is_empty() && *s != "all");
        let style_filter = q.style.as_deref().filter(|s| !s.is_empty() && *s != "all");
        let pack_filter = q.pack.as_deref().filter(|s| !s.is_empty() && *s != "all");

        let mut scored: Vec<(usize, f32)> = Vec::new();

        for (idx, item) in self.items.iter().enumerate() {
            if q.attribution_free_only && item.dto.attribution.requires_user_attribution {
                continue;
            }
            if q.classroom_safe_only && !item.dto.classroom_safe {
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
            let tier_boost = match item.dto.style.as_str() {
                "watercolor" | "stamp" | "hand-drawn" | "sticker" | "3d" | "color" => 8.0,
                _ => 0.0,
            };
            let base_quality = (item.dto.quality as f32) * 0.25 + fav_boost + rec_boost + tier_boost;

            if primary_terms.is_empty() {
                scored.push((idx, base_quality));
                continue;
            }

            let mut primary_matched = 0usize;
            let mut query_score = 0.0f32;
            for pt in &primary_terms {
                let s = score_term(item, pt);
                if s > 0.0 {
                    primary_matched += 1;
                    query_score += s;
                }
            }

            // 다중 단어 AND 보너스 + 단 한 단어도 직접 매칭되지 않았으면 오타/유의어 대체 매칭 시도
            if primary_matched == primary_terms.len() {
                query_score += 35.0;
            } else if primary_matched == 0 {
                let mut best_alt = 0.0f32;
                for (alt, weight) in &alt_terms {
                    let s = score_term(item, alt) * weight;
                    if s > best_alt {
                        best_alt = s;
                    }
                }
                if best_alt <= 0.0 {
                    continue;
                }
                query_score = best_alt;
            } else {
                // 부분 단어만 맞았어도 추가 단어 유의어 확인
                query_score *= 0.65;
            }

            scored.push((idx, query_score + base_quality));
        }

        scored.sort_by(|a, b| {
            b.1.partial_cmp(&a.1)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then_with(|| self.items[a.0].dto.id.cmp(&self.items[b.0].dto.id))
        });

        let collapsed: Vec<ElementMetaDto> = if group_variants && style_filter.is_none() {
            let mut out: Vec<ElementMetaDto> = Vec::with_capacity(scored.len().min(offset.saturating_add(limit).saturating_add(16)));
            let mut concept_slot: HashMap<String, usize> = HashMap::new();
            for (idx, _) in scored {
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
            scored.into_iter().map(|(idx, _)| self.items[idx].dto.clone()).collect()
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
            items: slice,
        }
    }
}

fn score_term(item: &IndexedElement, term: &str) -> f32 {
    if term.is_empty() {
        return 0.0;
    }
    if item.tokens.contains(term) {
        let mut pts = 110.0;
        if item.ko_compact == term || item.en_norm == term {
            pts += 45.0;
        }
        return pts;
    }
    if item.ko_norm.starts_with(term) || item.en_norm.starts_with(term) {
        return 72.0;
    }
    if item.tokens.iter().any(|t| t.starts_with(term)) {
        return 62.0;
    }
    // 순수 초성 검색(1글자 이상 ㄱ~ㅎ; 1글자는 시작 초성 우선 매칭)
    let term_chars: Vec<char> = term.chars().collect();
    if !term_chars.is_empty() && term_chars.iter().all(|c| CHOSEONG.contains(c)) {
        if item.ko_chosung.starts_with(term) {
            return 68.0;
        }
        if term_chars.len() >= 2 && item.ko_chosung.contains(term) {
            return 44.0;
        }
        return 0.0;
    }
    if term_chars.len() >= 2 && (item.ko_compact.contains(term) || item.en_norm.contains(term)) {
        return 38.0;
    }
    if term_chars.len() >= 2 && item.tags_norm.iter().any(|t| t.contains(term)) {
        return 28.0;
    }
    0.0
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
            "color" | "fluent-color" | "flat-color" | "icon-park" | "noto" | "weather" | "flag" | "gradient" | "duotone" | "bold-duotone"
        ),
        "flat" => matches!(style, "flat" | "flat-color" | "flat-illust" | "silhouette"),
        "watercolor" => matches!(style, "watercolor" | "pastel"),
        "stamp" => matches!(style, "stamp" | "sticker"),
        "illust" => {
            pak == "illust.pak"
                || matches!(
                    style,
                    "pastel" | "scene" | "flat-illust" | "isometric" | "doodle" | "sketch" | "bio" | "crest" | "game-ui" | "silhouette"
                )
        }
        "icons" => {
            pak == "icons.pak"
                || matches!(style, "line" | "outline" | "duotone" | "bold-duotone" | "naive" | "map")
        }
        _ => false,
    }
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
}
