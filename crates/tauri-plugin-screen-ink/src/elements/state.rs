//! 분할 `.pak` 지연 로드 · 5분 유휴 메모리 해제 · Degraded 상태 관리.

use crate::elements::pak::{
    load_pak_index, read_pak_block, read_pak_payload, PakHealthReport, PakIndexEntry, PakSourceMeta,
    COMP_ZSTD_BLOCK,
};
use crate::elements::search::{ElementMetaDto, ElementSearchQuery, ElementSearchResult, SearchEngine};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeSet, HashMap};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const BLOCK_CACHE_CAP: usize = 12;

type PakBlockKey = (usize, u64);
type BlockCacheEntry = (PakBlockKey, Arc<Vec<u8>>);

pub const PAK_FILES: [&str; 5] = [
    "emoji-3d.pak",
    "emoji-vec.pak",
    "graphics.pak",
    "illust.pak",
    "icons.pak",
];

const IDLE_DROP_AFTER: Duration = Duration::from_secs(300);

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ElementsStatus {
    pub ready: bool,
    pub degraded: bool,
    pub degraded_reason: Option<String>,
    pub total_count: usize,
    pub asset_base_url: String,
    pub packs: Vec<PakStatusItem>,
    pub paks: Vec<PakHealthReport>,
    pub categories: Vec<String>,
    pub styles: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PakStatusItem {
    pub kind: String,
    pub count: usize,
    pub sha256: String,
    pub compatible: bool,
    pub reason: Option<String>,
}

pub fn asset_base_url() -> &'static str {
    #[cfg(windows)]
    {
        "http://ink.localhost"
    }
    #[cfg(not(windows))]
    {
        "ink://localhost"
    }
}

pub(crate) struct LoadedIndex {
    pak_paths: Vec<PathBuf>,
    engine: SearchEngine,
    block_cache: Mutex<Vec<BlockCacheEntry>>,
}

#[derive(Default)]
struct ServiceState {
    loaded: Option<Arc<LoadedIndex>>,
    last_used: Option<Instant>,
    idle_timer_active: bool,
    paks_health: Vec<PakHealthReport>,
    categories: Vec<String>,
    styles: Vec<String>,
    total_count: usize,
    degraded: bool,
    initialized: bool,
}

pub struct ElementService {
    resources_dir: PathBuf,
    inner: Mutex<ServiceState>,
}

impl ElementService {
    pub fn new(resources_dir: PathBuf) -> Self {
        Self {
            resources_dir,
            inner: Mutex::new(ServiceState::default()),
        }
    }

    pub(crate) fn ensure_loaded(self: &Arc<Self>) -> Arc<LoadedIndex> {
        {
            let mut st = self.inner.lock().unwrap_or_else(|e| e.into_inner());
            st.last_used = Some(Instant::now());
            if let Some(arc) = &st.loaded {
                let res = Arc::clone(arc);
                drop(st);
                self.schedule_idle_cleanup_if_needed();
                return res;
            }
        }

        // 잠금 밖에서 `.pak` 인덱스 파싱
        let mut pak_paths = Vec::new();
        let mut paks_health = Vec::new();
        let mut loaded_paks = Vec::new();
        let mut degraded = false;

        for name in PAK_FILES {
            let p = self.resources_dir.join(name);
            if !p.exists() {
                degraded = true;
                paks_health.push(PakHealthReport {
                    file_name: name.to_string(),
                    ok: false,
                    count: 0,
                    reason: Some("missing pak file".into()),
                });
                continue;
            }
            match load_pak_index(&p) {
                Ok(pak) => {
                    let count = pak.entries.len();
                    pak_paths.push(pak.path.clone());
                    paks_health.push(PakHealthReport {
                        file_name: name.to_string(),
                        ok: true,
                        count,
                        reason: None,
                    });
                    loaded_paks.push((pak_paths.len() - 1, pak));
                }
                Err(err) => {
                    degraded = true;
                    log::warn!("elements pak degraded: {err}");
                    paks_health.push(PakHealthReport {
                        file_name: name.to_string(),
                        ok: false,
                        count: 0,
                        reason: Some(err),
                    });
                }
            }
        }

        let mut sources_owner: HashMap<String, PakSourceMeta> = HashMap::new();
        for (_, lp) in &loaded_paks {
            for (k, v) in &lp.sources {
                sources_owner.entry(k.clone()).or_insert_with(|| v.clone());
            }
        }
        let mut cats = BTreeSet::new();
        let mut styles = BTreeSet::new();
        let mut raw_rows: Vec<(usize, PakIndexEntry, &PakSourceMeta)> = Vec::new();
        for (pak_idx, lp) in loaded_paks {
            for ent in lp.entries {
                cats.insert(ent.category.clone());
                styles.insert(ent.style.clone());
                if let Some(src) = sources_owner.get(&ent.source_id) {
                    raw_rows.push((pak_idx, ent, src));
                }
            }
        }
        let engine = SearchEngine::build(raw_rows);
        let total_count = engine.items.len();
        let arc = Arc::new(LoadedIndex {
            pak_paths,
            engine,
            block_cache: Mutex::new(Vec::new()),
        });

        {
            let mut st = self.inner.lock().unwrap_or_else(|e| e.into_inner());
            st.loaded = Some(Arc::clone(&arc));
            st.last_used = Some(Instant::now());
            st.paks_health = paks_health;
            st.categories = cats.into_iter().collect();
            st.styles = styles.into_iter().collect();
            st.total_count = total_count;
            st.degraded = degraded || total_count == 0;
            st.initialized = true;
        }
        self.schedule_idle_cleanup_if_needed();
        arc
    }

    fn schedule_idle_cleanup_if_needed(self: &Arc<Self>) {
        let should_spawn = {
            let mut st = self.inner.lock().unwrap_or_else(|e| e.into_inner());
            if st.idle_timer_active || st.loaded.is_none() {
                false
            } else {
                st.idle_timer_active = true;
                true
            }
        };
        if !should_spawn {
            return;
        }
        if let Ok(handle) = tokio::runtime::Handle::try_current() {
            let svc = Arc::clone(self);
            handle.spawn(async move {
                loop {
                    tokio::time::sleep(IDLE_DROP_AFTER).await;
                    let mut st = svc.inner.lock().unwrap_or_else(|e| e.into_inner());
                    let expired = st
                        .last_used
                        .map(|t| t.elapsed() >= IDLE_DROP_AFTER)
                        .unwrap_or(true);
                    if expired || st.loaded.is_none() {
                        st.loaded = None;
                        st.idle_timer_active = false;
                        break;
                    }
                }
            });
        } else {
            let svc = Arc::clone(self);
            tauri::async_runtime::spawn(async move {
                loop {
                    tokio::time::sleep(IDLE_DROP_AFTER).await;
                    let mut st = svc.inner.lock().unwrap_or_else(|e| e.into_inner());
                    let expired = st
                        .last_used
                        .map(|t| t.elapsed() >= IDLE_DROP_AFTER)
                        .unwrap_or(true);
                    if expired || st.loaded.is_none() {
                        st.loaded = None;
                        st.idle_timer_active = false;
                        break;
                    }
                }
            });
        }
    }

    pub fn touch_idle(&self, open: bool) -> bool {
        let mut st = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        if open {
            st.last_used = Some(Instant::now());
            return false;
        }
        if let Some(last) = st.last_used {
            if last.elapsed() >= IDLE_DROP_AFTER {
                st.loaded = None;
                st.idle_timer_active = false;
                return true;
            }
        }
        false
    }

    pub fn status(self: &Arc<Self>) -> ElementsStatus {
        let _ = self.ensure_loaded();
        let st = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        let degraded_reason = if st.degraded {
            let msgs: Vec<String> = st
                .paks_health
                .iter()
                .filter_map(|p| p.reason.as_ref().map(|r| format!("{}: {r}", p.file_name)))
                .collect();
            Some(if msgs.is_empty() { "elements pak degraded".into() } else { msgs.join("; ") })
        } else {
            None
        };
        let packs = st
            .paks_health
            .iter()
            .map(|p| PakStatusItem {
                kind: p.file_name.trim_end_matches(".pak").to_string(),
                count: p.count,
                sha256: String::new(),
                compatible: p.ok,
                reason: p.reason.clone(),
            })
            .collect();
        ElementsStatus {
            ready: st.initialized,
            degraded: st.degraded,
            degraded_reason,
            total_count: st.total_count,
            asset_base_url: asset_base_url().to_string(),
            packs,
            paks: st.paks_health.clone(),
            categories: st.categories.clone(),
            styles: st.styles.clone(),
        }
    }

    pub fn search(self: &Arc<Self>, q: &ElementSearchQuery) -> ElementSearchResult {
        let idx = self.ensure_loaded();
        let mut res = idx.engine.search(q);
        let st = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        if st.degraded {
            let msgs: Vec<String> = st
                .paks_health
                .iter()
                .filter_map(|p| p.reason.clone())
                .collect();
            if !msgs.is_empty() {
                res.degraded_reason = Some(msgs.join("; "));
            }
        }
        res
    }

    pub fn meta(self: &Arc<Self>, id: &str) -> Option<ElementMetaDto> {
        let idx = self.ensure_loaded();
        let pos = *idx.engine.by_id.get(id)?;
        Some(idx.engine.items[pos].dto.clone())
    }

    pub fn load_asset(self: &Arc<Self>, id: &str) -> Result<(String, Vec<u8>), String> {
        let idx = self.ensure_loaded();
        let pos = *idx.engine.by_id.get(id).ok_or_else(|| format!("unknown element id: {id}"))?;
        let item = &idx.engine.items[pos];
        let pak_path = idx
            .pak_paths
            .get(item.pak_path_idx)
            .ok_or_else(|| "invalid pak path idx".to_string())?;
        let bytes = if item.comp == COMP_ZSTD_BLOCK {
            let cache_key = (item.pak_path_idx, item.offset);
            let cached = {
                let mut cache = idx.block_cache.lock().unwrap_or_else(|e| e.into_inner());
                if let Some(pos) = cache.iter().position(|(k, _)| *k == cache_key) {
                    let entry = cache.remove(pos);
                    let arc = Arc::clone(&entry.1);
                    cache.push(entry);
                    Some(arc)
                } else {
                    None
                }
            };
            let block = match cached {
                Some(arc) => arc,
                None => {
                    let decoded = Arc::new(read_pak_block(pak_path, item.offset, item.len)?);
                    let mut cache = idx.block_cache.lock().unwrap_or_else(|e| e.into_inner());
                    if let Some(pos) = cache.iter().position(|(k, _)| *k == cache_key) {
                        cache.remove(pos);
                    } else if cache.len() >= BLOCK_CACHE_CAP {
                        cache.remove(0);
                    }
                    cache.push((cache_key, Arc::clone(&decoded)));
                    decoded
                }
            };
            let start = item.block_offset as usize;
            let end = start
                .checked_add(item.raw_len as usize)
                .ok_or_else(|| "block slice overflow".to_string())?;
            if end > block.len() {
                return Err(format!("entry out of block bounds: {end} > {}", block.len()));
            }
            block[start..end].to_vec()
        } else {
            read_pak_payload(pak_path, item.offset, item.len, item.comp)?
        };
        let ct = if item.dto.asset_kind == "webp" {
            "image/webp"
        } else {
            "image/svg+xml"
        };
        Ok((ct.to_string(), bytes))
    }

    pub fn notices_text(&self) -> String {
        let p = self.resources_dir.join("THIRD-PARTY-NOTICES.txt");
        std::fs::read_to_string(&p).unwrap_or_else(|_| {
            "ShookShok Third-Party Notices file is unavailable in this development workspace.\n"
                .to_string()
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn workspace_elements_dir() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../apps/screen-ink/src-tauri/resources/elements")
    }

    #[test]
    fn 실제_분할_pak_5종을_로드하고_한영초성오타_및_필터_에셋을_검증한다() {
        let dir = workspace_elements_dir();
        if !dir.join("emoji-3d.pak").exists() {
            panic!("elements pak dir missing: {}", dir.display());
        }
        let svc = Arc::new(ElementService::new(dir));
        let st = svc.status();
        assert!(!st.degraded, "degraded_reason={:?}", st.degraded_reason);
        assert_eq!(st.packs.len(), 5);
        assert!(st.total_count >= 25_000, "total_count={}", st.total_count);
        assert!(st.packs.iter().all(|p| p.compatible && p.count > 0));

        for (q, min_hits) in [("별", 1usize), ("arrow", 5), ("ㅂ", 1), ("quf", 1)] {
            let res = svc.search(&ElementSearchQuery {
                query: q.to_string(),
                classroom_safe_only: true,
                limit: Some(10),
                ..Default::default()
            });
            assert!(res.total >= min_hits, "query={q} returned {} hits", res.total);
        }

        for style in ["icons", "illust", "color", "3d"] {
            let res = svc.search(&ElementSearchQuery {
                style: Some(style.to_string()),
                classroom_safe_only: true,
                limit: Some(5),
                ..Default::default()
            });
            assert!(res.total > 0 && !res.items.is_empty(), "style={style} returned 0");
        }

        let sample = svc.search(&ElementSearchQuery {
            query: "star".to_string(),
            limit: Some(1),
            ..Default::default()
        });
        let id = &sample.items[0].id;
        let (ct, bytes) = svc.load_asset(id).expect("load_asset should succeed");
        assert!(ct == "image/svg+xml" || ct == "image/webp");
        assert!(!bytes.is_empty());
        assert!(!svc.notices_text().trim().is_empty());
    }
}

#[cfg(test)]
mod golden_tests {
    use super::*;
    use std::path::PathBuf;
    use std::sync::Arc;

    const GOLDEN_JSON: &str = include_str!("../../../../scripts/elements/golden-queries.json");

    #[derive(serde::Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct Golden {
        min_precision: f64,
        queries: Vec<GoldenQuery>,
    }

    #[derive(serde::Deserialize)]
    struct GoldenQuery {
        q: String,
        rel: String,
        #[serde(default)]
        must: Vec<String>,
        #[serde(default)]
        forbid: Vec<String>,
        /// 교실 안전 필터를 켠 채로 찾는다(기본 켬, 앱 기본값과 같음).
        #[serde(default = "default_true")]
        safe: bool,
    }

    fn default_true() -> bool {
        true
    }

    /// 실제 요소 팩에서 골든 질의의 정밀도·필수·금지 항목을 잰다.
    /// `ELEMENTS_GOLDEN_BASELINE=1`이면 단언 없이 보고만 한다(현재 판 측정용).
    #[test]
    fn 골든_질의로_실제_팩의_검색_정확도를_잰다() {
        let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../apps/screen-ink/src-tauri/resources/elements");
        let svc = Arc::new(ElementService::new(dir));
        let golden: Golden = serde_json::from_str(GOLDEN_JSON).expect("golden json");
        let baseline = std::env::var_os("ELEMENTS_GOLDEN_BASELINE").is_some();
        let mut failures: Vec<String> = Vec::new();
        let mut precision_sum = 0.0f64;

        for g in &golden.queries {
            let rel = regex::Regex::new(&g.rel).expect("rel regex");
            let res = svc.search(&ElementSearchQuery {
                query: g.q.clone(),
                classroom_safe_only: g.safe,
                limit: Some(24),
                ..Default::default()
            });
            let label = |it: &ElementMetaDto| {
                format!(
                    "{} | {} | {} | {}",
                    it.ko_name,
                    it.en_name,
                    it.aliases.join(","),
                    it.tags.join(",")
                )
                .to_lowercase()
            };
            let name = |it: &ElementMetaDto| {
                format!("{} | {} | {}", it.ko_name, it.en_name, it.aliases.join(",")).to_lowercase()
            };
            let shown = res.items.len().max(1);
            let relevant = res
                .items
                .iter()
                .filter(|it| rel.is_match(&label(it)))
                .count();
            let precision = relevant as f64 / shown as f64;
            precision_sum += precision;
            let top12: Vec<String> = res.items.iter().take(12).map(name).collect();
            for m in &g.must {
                let re = regex::Regex::new(m).expect("must regex");
                if !top12.iter().any(|n| re.is_match(n)) {
                    failures.push(format!("[{}] 상위 12개에 '{}' 없음", g.q, m));
                }
            }
            for f in &g.forbid {
                let re = regex::Regex::new(f).expect("forbid regex");
                for it in &res.items {
                    if re.is_match(&name(it)) {
                        failures.push(format!("[{}] 금지 항목 '{}'", g.q, name(it)));
                    }
                }
            }
            if precision < golden.min_precision {
                let bad: Vec<String> = res
                    .items
                    .iter()
                    .filter(|it| !rel.is_match(&label(it)))
                    .take(5)
                    .map(name)
                    .collect();
                failures.push(format!(
                    "[{}] 정밀도 {:.2} (총 {}건) 관련 없음 예: {:?}",
                    g.q, precision, res.total, bad
                ));
            }
        }
        let mean = precision_sum / golden.queries.len() as f64;
        println!(
            "골든 질의 {}개 · 평균 정밀도 {:.3} · 실패 {}",
            golden.queries.len(),
            mean,
            failures.len()
        );
        for f in &failures {
            println!("  {f}");
        }
        if !baseline {
            assert!(
                failures.is_empty(),
                "골든 질의 실패 {}건 (평균 정밀도 {:.3})",
                failures.len(),
                mean
            );
        }
    }
}
