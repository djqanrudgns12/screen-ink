<script>
  import { onDestroy, onMount, untrack } from 'svelte';
  import { t } from '../i18n/index.svelte.js';
  import { PARAMETRIC_CATALOG, formatStampText } from '../ink/elementParametric.js';
  import { resolveElementUrl, setElementAssetBase } from '../ink/elementAssetCache.js';

  const PREFS_KEY = 'shookshok.elements.prefs.v1';
  const PAGE_SIZE = 36;

  /**
   * Canva 스타일 오프라인 요소(스티커·이모지·수채화·일러스트·강의 스탬프) 패널.
   * @type {{
   *   client?: import('@screen-ink/client').InkClient | null,
   *   open?: boolean,
   *   viewport?: { w: number, h: number },
   *   initialX?: number | null,
   *   initialY?: number | null,
   *   stampMode?: 'none' | 'number' | 'check',
   *   stampCounter?: number,
   *   onClose?: () => void,
   *   onPlace?: (spec: any, clientPos?: { x: number, y: number }) => void,
   *   onDragStartElement?: (spec: any, ev: PointerEvent) => void,
   *   onSetStampMode?: (mode: 'none' | 'number' | 'check', opts?: { resetCounter?: number }) => void,
   *   onSearchFocusChange?: (focused: boolean) => void,
   *   onHover?: (over: boolean) => void,
   *   focusDetail?: string,
   * }}
   */
  let {
    client = null,
    open = false,
    viewport = { w: 1280, h: 800 },
    initialX = null,
    initialY = null,
    stampMode = 'none',
    stampCounter = 1,
    onClose = () => {},
    onPlace = () => {},
    onDragStartElement = undefined,
    onSetStampMode = () => {},
    onSearchFocusChange = () => {},
    onHover = () => {},
    focusDetail = 'elements-search',
  } = $props();

  let panelEl = $state(/** @type {HTMLDivElement | null} */ (null));
  let searchEl = $state(/** @type {HTMLInputElement | null} */ (null));
  let pos = $state({ x: 24, y: 76, dragged: false });
  let dragState = $state(/** @type {{ pointerId: number, startX: number, startY: number, origX: number, origY: number } | null} */ (null));

  let query = $state('');
  let composing = $state(false);
  let selectedStyle = $state('all');
  let selectedCategory = $state('all');
  let onlyNoAttribution = $state(false);
  let classroomSafe = $state(true);

  let status = $state(/** @type {any} */ (null));
  let loading = $state(false);
  let total = $state(0);
  let hasMore = $state(false);
  let correctedQuery = $state(/** @type {string | null} */ (null));
  let items = $state(/** @type {any[]} */ ([]));
  let recentIds = $state(/** @type {string[]} */ ([]));
  let favoriteIds = $state(/** @type {string[]} */ ([]));
  let searchTimer = /** @type {ReturnType<typeof setTimeout> | null} */ (null);
  let searchSeq = 0;

  const STYLES = [
    'all',
    'parametric',
    '3d',
    'color',
    'flat',
    'watercolor',
    'stamp',
    'illust',
    'icons',
  ];

  const CATEGORIES = [
    'all',
    'emoji',
    'watercolor',
    'stamps',
    'shapes',
    'arrows',
    'characters',
    'illustration',
    'education',
    'science',
    'nature',
    'icons',
  ];

  function loadPrefs() {
    try {
      const raw = globalThis.localStorage?.getItem(PREFS_KEY);
      if (!raw) return;
      const p = JSON.parse(raw);
      if (Array.isArray(p?.recentIds)) recentIds = p.recentIds.slice(0, 24);
      if (Array.isArray(p?.favoriteIds)) favoriteIds = p.favoriteIds.slice(0, 64);
    } catch {
      // localStorage 미지원 환경 무시
    }
  }

  function savePrefs() {
    try {
      globalThis.localStorage?.setItem(
        PREFS_KEY,
        JSON.stringify({ recentIds: recentIds.slice(0, 24), favoriteIds: favoriteIds.slice(0, 64) }),
      );
    } catch {
      // 무시
    }
  }

  /** @param {string} id */
  function recordRecent(id) {
    recentIds = [id, ...recentIds.filter((x) => x !== id)].slice(0, 24);
    savePrefs();
  }

  /** @param {string} id */
  function toggleFavorite(id) {
    if (favoriteIds.includes(id)) favoriteIds = favoriteIds.filter((x) => x !== id);
    else favoriteIds = [id, ...favoriteIds].slice(0, 64);
    savePrefs();
  }

  /** @param {string} styleId */
  function backendStyleFilter(styleId) {
    if (styleId === 'all' || styleId === 'parametric') return undefined;
    return styleId;
  }

  /** @param {string} _styleId @param {string} catId */
  function backendCategoryFilter(_styleId, catId) {
    if (catId && catId !== 'all') return catId;
    return undefined;
  }

  let matchingParametric = $derived.by(() => {
    if (selectedStyle !== 'all' && selectedStyle !== 'parametric') return [];
    const q = query.trim().toLowerCase();
    return PARAMETRIC_CATALOG.filter((p) => {
      if (selectedCategory !== 'all') {
        const matchesDirect = p.category === selectedCategory;
        const matchesMapped =
          (selectedCategory === 'shapes' && (p.category === 'callouts' || p.category === 'handdrawn')) ||
          (selectedCategory === 'arrows' && p.params?.shape === 'arrow') ||
          (selectedCategory === 'education' && (p.category === 'stamps' || p.category === 'callouts'));
        if (!matchesDirect && !matchesMapped) return false;
      }
      if (!q) return true;
      const hay = `${p.nameKo || p.koName || ''} ${p.nameEn || p.enName || ''} ${p.subCategory || ''} ${(p.tags || []).join(' ')} ${p.category}`.toLowerCase();
      return hay.includes(q);
    });
  });

  async function initBackend() {
    if (!client?.elementsStatus) return;
    try {
      const st = await client.elementsStatus();
      status = st;
      if (st?.assetBaseUrl) setElementAssetBase(st.assetBaseUrl);
    } catch {
      status = { ready: true, degraded: true, degradedReason: 'status failed', totalCount: 0, packs: [] };
    }
  }

  async function runSearch(append = false) {
    if (!client?.elementsSearch || selectedStyle === 'parametric') {
      items = [];
      total = 0;
      hasMore = false;
      correctedQuery = null;
      return;
    }
    const seq = ++searchSeq;
    const offset = append ? items.length : 0;
    loading = true;
    try {
      const res = await client.elementsSearch({
        q: query.trim(),
        category: backendCategoryFilter(selectedStyle, selectedCategory),
        style: backendStyleFilter(selectedStyle),
        onlyNoAttribution: onlyNoAttribution,
        classroomSafe: classroomSafe,
        offset,
        limit: PAGE_SIZE,
        recentIds,
        favoriteIds,
      });
      if (seq !== searchSeq) return;
      total = Number(res?.total ?? 0);
      hasMore = Boolean(res?.hasMore);
      correctedQuery = res?.correctedQuery ?? null;
      const next = Array.isArray(res?.items) ? res.items : [];
      items = append ? [...items, ...next] : next;
      if (res?.degradedReason && status) {
        status = { ...status, degraded: true, degradedReason: res.degradedReason };
      }
    } catch {
      if (seq !== searchSeq) return;
      if (!append) {
        items = [];
        total = 0;
        hasMore = false;
      }
    } finally {
      if (seq === searchSeq) loading = false;
    }
  }

  function scheduleSearch() {
    if (searchTimer) clearTimeout(searchTimer);
    searchTimer = setTimeout(() => {
      searchTimer = null;
      void runSearch(false);
    }, 120);
  }

  $effect(() => {
    if (open) {
      untrack(() => {
        if (!pos.dragged) {
          const pw = 332;
          const ph = 460;
          const sx = initialX != null ? initialX : Math.max(12, viewport.w - pw - 20);
          const sy = initialY != null ? initialY : 76;
          pos = {
            x: Math.max(8, Math.min(viewport.w - pw - 8, sx)),
            y: Math.max(8, Math.min(viewport.h - ph - 8, sy)),
            dragged: false,
          };
        }
        client?.elementsTouchIdle?.(true).catch(() => {});
        if (!status) void initBackend();
        void runSearch(false);
      });
    } else {
      untrack(() => {
        onSearchFocusChange(false);
        client?.elementsTouchIdle?.(false).catch(() => {});
      });
    }
  });

  onMount(() => {
    loadPrefs();
  });

  onDestroy(() => {
    if (searchTimer) clearTimeout(searchTimer);
    onSearchFocusChange(false);
  });

  /** @param {PointerEvent} e */
  function startHeaderDrag(e) {
    if (e.button !== 0 || !panelEl) return;
    e.stopPropagation();
    const target = /** @type {HTMLElement} */ (e.currentTarget);
    target.setPointerCapture(e.pointerId);
    dragState = { pointerId: e.pointerId, startX: e.clientX, startY: e.clientY, origX: pos.x, origY: pos.y };
  }

  /** @param {PointerEvent} e */
  function moveHeaderDrag(e) {
    if (!dragState || e.pointerId !== dragState.pointerId) return;
    const pw = panelEl?.offsetWidth || 332;
    const ph = panelEl?.offsetHeight || 460;
    const nx = Math.max(8, Math.min(viewport.w - pw - 8, dragState.origX + (e.clientX - dragState.startX)));
    const ny = Math.max(8, Math.min(viewport.h - ph - 8, dragState.origY + (e.clientY - dragState.startY)));
    pos = { x: nx, y: ny, dragged: true };
  }

  /** @param {PointerEvent} e */
  function endHeaderDrag(e) {
    if (!dragState || e.pointerId !== dragState.pointerId) return;
    dragState = null;
  }

  /** @param {any} item */
  function toPlaceSpec(item) {
    if (item.assetKind === 'parametric') {
      return {
        elementId: item.elementId,
        assetKind: 'parametric',
        defaultSizePx: item.defaultSizePx || 96,
        aspectRatio: item.defaultAspect || item.aspectRatio || 1,
        recolorable: item.recolorable !== false,
        params: structuredClone(item.params || {}),
        attribution: null,
        requiresUserAttribution: false,
      };
    }
    const attr = item.attribution?.requiresUserAttribution ? item.attribution : null;
    const attributionText = attr
      ? `${attr.author} (${attr.spdx}, ${attr.sourceUrl})${attr.modifiedNote ? ` — ${attr.modifiedNote}` : ''}`
      : '';
    return {
      elementId: item.id,
      assetKind: item.assetKind === 'webp' ? 'webp' : 'svg',
      defaultSizePx: 112,
      aspectRatio: item.w && item.h ? item.w / item.h : 1,
      recolorable: Boolean(item.recolorable),
      sourceId: item.sourceId || '',
      attribution: attr,
      requiresUserAttribution: Boolean(attr),
      attributionText,
    };
  }

  /** @param {any} item */
  function placeClick(item) {
    const id = item.id || item.elementId;
    if (id) recordRecent(id);
    onPlace(toPlaceSpec(item));
  }

  /** @param {any} item @param {PointerEvent} e */
  function handleTilePointerDown(item, e) {
    if (e.button !== 0 || !onDragStartElement) return;
    const startX = e.clientX;
    const startY = e.clientY;
    let moved = false;
    const onMove = (/** @type {PointerEvent} */ mv) => {
      if (!moved && Math.hypot(mv.clientX - startX, mv.clientY - startY) >= 6) {
        moved = true;
        cleanup();
        const id = item.id || item.elementId;
        if (id) recordRecent(id);
        onDragStartElement(toPlaceSpec(item), mv);
      }
    };
    const cleanup = () => {
      window.removeEventListener('pointermove', onMove, true);
      window.removeEventListener('pointerup', cleanup, true);
      window.removeEventListener('pointercancel', cleanup, true);
    };
    window.addEventListener('pointermove', onMove, true);
    window.addEventListener('pointerup', cleanup, true);
    window.addEventListener('pointercancel', cleanup, true);
  }

  /** @param {any} tplId */
  function quickPlaceParametric(tplId) {
    const found = PARAMETRIC_CATALOG.find((p) => p.params?.tpl === tplId);
    if (found) placeClick(found);
  }

  /** @param {Event} e */
  function stop(e) {
    e.stopPropagation();
  }
</script>

{#if open}
  <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_noninteractive_element_interactions -->
  <aside
    bind:this={panelEl}
    class="ink-el-panel"
    aria-label={t('elements.panel.title')}
    style:left={`${pos.x}px`}
    style:top={`${pos.y}px`}
    onpointerenter={() => onHover(true)}
    onpointerleave={() => onHover(false)}
    onpointerdown={stop}
    onpointerup={stop}
    onclick={stop}
    ondblclick={stop}
    onwheel={stop}
  >
    <header
      role="presentation"
      class="ink-el-header"
      title={t('elements.panel.dragMove')}
      onpointerdown={startHeaderDrag}
      onpointermove={moveHeaderDrag}
      onpointerup={endHeaderDrag}
      onpointercancel={endHeaderDrag}
      onlostpointercapture={endHeaderDrag}
    >
      <span class="ink-el-title">{t('elements.panel.title')}</span>
      <button
        type="button"
        class="ink-el-close"
        aria-label={t('elements.panel.close')}
        onpointerdown={stop}
        onclick={() => onClose()}
      >
        ✕
      </button>
    </header>

    {#if status?.degraded}
      <div class="ink-el-degraded" role="status">
        {t('elements.degraded')}
      </div>
    {/if}

    <div class="ink-el-search-row">
      <input
        bind:this={searchEl}
        type="search"
        class="ink-el-search"
        value={query}
        placeholder={t('elements.search.placeholder')}
        aria-label={t('elements.search.placeholder')}
        onfocus={() => {
          onSearchFocusChange(true);
          client?.textFocus?.(focusDetail).catch(() => {});
        }}
        onblur={() => onSearchFocusChange(false)}
        oncompositionstart={() => { composing = true; }}
        oncompositionend={(e) => {
          composing = false;
          query = /** @type {HTMLInputElement} */ (e.currentTarget).value;
          scheduleSearch();
        }}
        oninput={(e) => {
          query = /** @type {HTMLInputElement} */ (e.currentTarget).value;
          if (!composing) scheduleSearch();
        }}
        onkeydown={(e) => {
          e.stopPropagation();
          if (e.key === 'Escape') {
            if (query) {
              query = '';
              void runSearch(false);
            } else {
              searchEl?.blur();
            }
          } else if (e.key === 'Enter' && !composing) {
            void runSearch(false);
          }
        }}
      />
      {#if query}
        <button
          type="button"
          class="ink-el-clear"
          aria-label={t('elements.search.clear')}
          onclick={() => {
            query = '';
            void runSearch(false);
            searchEl?.focus();
          }}
        >
          ✕
        </button>
      {/if}
    </div>

    {#if correctedQuery && correctedQuery !== query.trim()}
      <button
        type="button"
        class="ink-el-corrected"
        onclick={() => {
          query = correctedQuery || '';
          void runSearch(false);
        }}
      >
        {t('elements.search.corrected', { q: correctedQuery })}
      </button>
    {/if}

    <div class="ink-el-filters">
      <label class="ink-el-toggle">
        <input
          type="checkbox"
          checked={onlyNoAttribution}
          onchange={(e) => {
            onlyNoAttribution = /** @type {HTMLInputElement} */ (e.currentTarget).checked;
            void runSearch(false);
          }}
        />
        <span>{t('elements.filter.noAttribution')}</span>
      </label>
      <label class="ink-el-toggle">
        <input
          type="checkbox"
          checked={classroomSafe}
          onchange={(e) => {
            classroomSafe = /** @type {HTMLInputElement} */ (e.currentTarget).checked;
            void runSearch(false);
          }}
        />
        <span>{t('elements.filter.classroomSafe')}</span>
      </label>
      <select
        class="ink-el-cat-select"
        aria-label={t('elements.category.all')}
        value={selectedCategory}
        onchange={(e) => {
          selectedCategory = /** @type {HTMLSelectElement} */ (e.currentTarget).value;
          void runSearch(false);
        }}
      >
        {#each CATEGORIES as cat (cat)}
          <option value={cat}>{t(`elements.category.${cat}`)}</option>
        {/each}
      </select>
    </div>

    <div class="ink-el-chips" role="tablist">
      {#each STYLES as st (st)}
        <button
          type="button"
          role="tab"
          aria-selected={selectedStyle === st}
          class="ink-el-chip"
          class:active={selectedStyle === st}
          onclick={() => {
            selectedStyle = st;
            void runSearch(false);
          }}
        >
          {t(`elements.style.${st}`)}
        </button>
      {/each}
    </div>

    <div class="ink-el-quick">
      <button
        type="button"
        class="ink-el-qbtn"
        class:active={stampMode === 'number'}
        onclick={() => onSetStampMode(stampMode === 'number' ? 'none' : 'number')}
      >
        ① {t('elements.quick.numberMode')} ({stampCounter})
      </button>
      {#if stampCounter > 1 || stampMode === 'number'}
        <button
          type="button"
          class="ink-el-qbtn"
          onclick={() => onSetStampMode('number', { resetCounter: 1 })}
        >
          {t('elements.quick.resetCounter')}
        </button>
      {/if}
      <button
        type="button"
        class="ink-el-qbtn"
        class:active={stampMode === 'check'}
        onclick={() => onSetStampMode(stampMode === 'check' ? 'none' : 'check')}
      >
        ✓ {t('elements.quick.checkMode')}
      </button>
      <button type="button" class="ink-el-qbtn" onclick={() => quickPlaceParametric('speech-bubble')}>
        💬 {t('elements.quick.callout')}
      </button>
      <button type="button" class="ink-el-qbtn" onclick={() => quickPlaceParametric('sticky-note')}>
        📝 {t('elements.quick.postit')}
      </button>
    </div>

    <div class="ink-el-scroll">
      {#if matchingParametric.length}
        <div class="ink-el-sec-title">{t('elements.style.parametric')} ({matchingParametric.length})</div>
        <div class="ink-el-grid">
          {#each matchingParametric as p (p.id)}
            {@const glyph =
              p.params?.format
                ? formatStampText(1, p.params.format)
                : p.params?.symbol ||
                  p.params?.text ||
                  (p.params?.tpl === 'bracket'
                    ? '{ }'
                    : p.params?.tpl === 'simple-table'
                      ? '⊞'
                      : p.params?.shape === 'arrow'
                        ? '➜'
                        : p.params?.shape === 'underline'
                          ? '═'
                          : '◆')}
            <button
              type="button"
              class="ink-el-tile parametric"
              title={`${p.nameKo || p.koName} (${p.nameEn || p.enName})`}
              onpointerdown={(e) => handleTilePointerDown(p, e)}
              onclick={() => placeClick(p)}
            >
              <span class="ink-el-param-glyph">{glyph}</span>
              <span class="ink-el-param-name">{p.nameKo || p.koName}</span>
            </button>
          {/each}
        </div>
      {/if}

      {#if items.length}
        <div class="ink-el-sec-title">{t('elements.section.results', { n: total })}</div>
        <div class="ink-el-grid">
          {#each items as item (item.id)}
            {@const isFav = favoriteIds.includes(item.id)}
            <div class="ink-el-cell">
              <button
                type="button"
                class="ink-el-tile"
                aria-label={item.attribution?.requiresUserAttribution
                  ? `${item.koName || item.enName} — ${t('elements.ccby.tooltip', { author: item.attribution.author })}`
                  : (item.koName || item.enName)}
                title={item.attribution?.requiresUserAttribution
                  ? `${item.koName || item.enName} — ${t('elements.ccby.tooltip', { author: item.attribution.author })}`
                  : (item.koName || item.enName)}
                onpointerdown={(e) => handleTilePointerDown(item, e)}
                onclick={() => placeClick(item)}
              >
                <img
                  src={resolveElementUrl(item.id, item.assetRef)}
                  alt={item.koName || item.enName}
                  loading="lazy"
                  decoding="async"
                />
              </button>
              {#if item.attribution?.requiresUserAttribution}
                <span class="ink-el-cc" title={t('elements.ccby.tooltip', { author: item.attribution.author })}>
                  {t('elements.ccby.badge')}
                </span>
              {/if}
              <button
                type="button"
                class="ink-el-fav"
                class:active={isFav}
                aria-label={isFav ? t('elements.favorite.remove') : t('elements.favorite.add')}
                onclick={() => toggleFavorite(item.id)}
              >
                {isFav ? '★' : '☆'}
              </button>
            </div>
          {/each}
        </div>

        {#if hasMore}
          <button
            type="button"
            class="ink-el-more"
            disabled={loading}
            onclick={() => void runSearch(true)}
          >
            {t('elements.loadMore')}
          </button>
        {/if}
      {:else if !loading && !matchingParametric.length}
        <div class="ink-el-empty">{t('elements.empty')}</div>
      {/if}
    </div>
  </aside>
{/if}

<style>
  .ink-el-panel {
    position: fixed;
    z-index: 55;
    width: 332px;
    max-height: min(520px, calc(100vh - 96px));
    display: flex;
    flex-direction: column;
    background: var(--ink-popover-solid);
    color: var(--ink-text);
    border-radius: var(--ink-r-popover);
    box-shadow: var(--ink-shadow-popover);
    font-family: var(--ink-font-body);
    font-size: var(--ink-fs-sm);
    pointer-events: auto;
    overflow: hidden;
  }
  .ink-el-header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 8px 12px;
    background: var(--ink-raised);
    border-bottom: 1px solid var(--ink-line);
    cursor: move;
    user-select: none;
  }
  .ink-el-title {
    font-weight: 600;
    font-size: var(--ink-fs-sm);
  }
  .ink-el-close {
    width: 24px;
    height: 24px;
    border: none;
    border-radius: var(--ink-r-key);
    background: transparent;
    color: var(--ink-sub);
    cursor: pointer;
  }
  .ink-el-close:hover {
    background: var(--ink-hover);
    color: var(--ink-text);
  }
  .ink-el-degraded {
    padding: 6px 12px;
    background: var(--ink-attn-bg);
    color: var(--ink-attn);
    font-size: var(--ink-fs-xs);
    border-bottom: 1px solid var(--ink-line);
  }
  .ink-el-search-row {
    position: relative;
    padding: 8px 10px 4px;
  }
  .ink-el-search {
    width: 100%;
    height: 32px;
    padding: 0 28px 0 10px;
    border-radius: var(--ink-r-ctrl);
    border: 1px solid var(--ink-line-2);
    background: var(--ink-input-bg);
    color: var(--ink-text);
    font-size: var(--ink-fs-xs);
  }
  .ink-el-clear {
    position: absolute;
    right: 16px;
    top: 13px;
    width: 22px;
    height: 22px;
    border: none;
    background: transparent;
    color: var(--ink-muted);
    cursor: pointer;
  }
  .ink-el-corrected {
    margin: 2px 10px 4px;
    padding: 4px 8px;
    border-radius: var(--ink-r-key);
    border: none;
    background: var(--ink-accent-soft);
    color: var(--ink-accent-text);
    font-size: var(--ink-fs-xs);
    text-align: left;
    cursor: pointer;
  }
  .ink-el-filters {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 4px 10px;
    font-size: var(--ink-fs-xs);
    color: var(--ink-text-2);
    flex-wrap: wrap;
  }
  .ink-el-toggle {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    cursor: pointer;
  }
  .ink-el-cat-select {
    margin-left: auto;
    height: 24px;
    padding: 0 6px;
    border-radius: var(--ink-r-key);
    border: 1px solid var(--ink-line);
    background: var(--ink-input-bg);
    color: var(--ink-text);
    font-size: var(--ink-fs-xs);
  }
  .ink-el-chips {
    display: flex;
    gap: 4px;
    padding: 4px 10px;
    overflow-x: auto;
    border-bottom: 1px solid var(--ink-hair);
  }
  .ink-el-chip {
    flex: 0 0 auto;
    padding: 3px 8px;
    border-radius: var(--ink-r-island);
    border: 1px solid var(--ink-line);
    background: var(--ink-chip-bg);
    color: var(--ink-text-2);
    font-size: var(--ink-fs-xs);
    cursor: pointer;
  }
  .ink-el-chip.active {
    background: var(--ink-invert);
    color: var(--ink-on-invert);
    border-color: var(--ink-invert);
  }
  .ink-el-quick {
    display: flex;
    flex-wrap: wrap;
    gap: 4px;
    padding: 6px 10px;
    background: var(--ink-raised);
    border-bottom: 1px solid var(--ink-hair);
  }
  .ink-el-qbtn {
    padding: 3px 7px;
    border-radius: var(--ink-r-key);
    border: 1px solid var(--ink-line);
    background: var(--ink-surface);
    color: var(--ink-text);
    font-size: var(--ink-fs-xs);
    cursor: pointer;
  }
  .ink-el-qbtn.active {
    background: var(--ink-accent-soft);
    color: var(--ink-accent-text);
    border-color: var(--ink-accent);
  }
  .ink-el-scroll {
    flex: 1;
    overflow-y: auto;
    padding: 8px 10px 12px;
  }
  .ink-el-sec-title {
    font-size: var(--ink-fs-xs);
    font-weight: 600;
    color: var(--ink-sub);
    margin: 4px 0 6px;
  }
  .ink-el-grid {
    display: grid;
    grid-template-columns: repeat(4, minmax(0, 1fr));
    gap: 6px;
    margin-bottom: 10px;
  }
  .ink-el-cell {
    position: relative;
  }
  .ink-el-tile {
    width: 100%;
    aspect-ratio: 1;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    padding: 6px;
    border-radius: var(--ink-r-row);
    border: 1px solid var(--ink-card-border);
    background: var(--ink-surface);
    color: var(--ink-text);
    cursor: pointer;
    overflow: hidden;
  }
  .ink-el-tile:hover {
    border-color: var(--ink-accent);
    background: var(--ink-raised);
  }
  .ink-el-tile img {
    width: 100%;
    height: 100%;
    max-width: 56px;
    max-height: 56px;
    object-fit: contain;
    pointer-events: none;
  }
  .ink-el-param-glyph {
    font-size: var(--ink-fs-md);
    font-weight: 700;
  }
  .ink-el-param-name {
    font-size: 10px;
    color: var(--ink-sub);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
    max-width: 100%;
  }
  .ink-el-cc {
    position: absolute;
    top: 3px;
    left: 3px;
    padding: 0 4px;
    border-radius: 4px;
    background: var(--ink-callout-bg);
    color: var(--ink-callout-fg);
    font-size: 9px;
    pointer-events: none;
  }
  .ink-el-fav {
    position: absolute;
    top: 2px;
    right: 2px;
    width: 18px;
    height: 18px;
    border: none;
    border-radius: 4px;
    background: transparent;
    color: var(--ink-muted);
    font-size: 12px;
    line-height: 1;
    cursor: pointer;
    opacity: 0;
  }
  .ink-el-cell:hover .ink-el-fav,
  .ink-el-fav.active {
    opacity: 1;
  }
  .ink-el-fav.active {
    color: var(--ink-accent);
  }
  .ink-el-more {
    width: 100%;
    padding: 6px;
    border-radius: var(--ink-r-ctrl);
    border: 1px solid var(--ink-line);
    background: var(--ink-raised);
    color: var(--ink-text);
    font-size: var(--ink-fs-xs);
    cursor: pointer;
  }
  .ink-el-empty {
    padding: 24px 8px;
    text-align: center;
    color: var(--ink-muted);
    font-size: var(--ink-fs-xs);
  }
</style>
