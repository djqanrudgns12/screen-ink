<script>
  import { onDestroy, onMount, untrack } from 'svelte';
  import { locale, t } from '../i18n/index.svelte.js';
  import { PARAMETRIC_CATALOG } from '../ink/elementParametric.js';
  import { resolveElementUrl, setElementAssetBase } from '../ink/elementAssetCache.js';
  import { POPOVER_EDGE, computeTopIslandRect, placeAvoidingRects, rectsOverlap } from '../models/popoverPlacement.js';

  const PREFS_KEY = 'shookshok.elements.prefs.v1';
  const PAGE_SIZE = 96;
  const SEARCH_DEBOUNCE_MS = 150;
  const PANEL_DEFAULT_WIDTH = 520;
  const PANEL_DEFAULT_HEIGHT = 680;
  const PANEL_HEIGHT_MARGIN = 96;
  const PANEL_MIN_WIDTH = 240;
  const PANEL_MIN_HEIGHT = 160;

  /**
   * 오프라인 요소(스티커·이모지·수채화·일러스트·빠른 강의 스탬프) 패널.
   * @type {{
   *   client?: import('@screen-ink/client').InkClient | null,
   *   open?: boolean,
   *   viewport?: { w: number, h: number },
   *   initialX?: number | null,
   *   initialY?: number | null,
   *   avoidRects?: Array<{ x: number, y: number, w: number, h: number }>,
   *   islandDock?: 'top' | 'bottom',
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
    avoidRects = [],
    islandDock = 'top',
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

  let panelEl = $state(/** @type {HTMLElement | null} */ (null));
  let searchEl = $state(/** @type {HTMLInputElement | null} */ (null));
  let scrollEl = $state(/** @type {HTMLDivElement | null} */ (null));
  let sentinelEl = $state(/** @type {HTMLDivElement | null} */ (null));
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
  let loadingMore = $state(false);
  let loadMoreError = $state(false);
  let hasSearched = $state(false);
  let observerAvailable = $state(true);
  let total = $state(0);
  let hasMore = $state(false);
  let correctedQuery = $state(/** @type {string | null} */ (null));
  /** 교실 안전 필터 때문에 숨은 일치 수(백엔드 hiddenUnsafe). */
  let hiddenUnsafe = $state(0);
  let items = $state(/** @type {any[]} */ ([]));
  let recentIds = $state(/** @type {string[]} */ ([]));
  let favoriteIds = $state(/** @type {string[]} */ ([]));
  let searchTimer = /** @type {ReturnType<typeof setTimeout> | null} */ (null);
  let searchSeq = 0;
  let fetchedOffset = 0;
  /** @type {IntersectionObserver | null} */
  let activeObserver = null;

  const STYLES = [
    'all',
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

  /**
   * 화면 크기에 맞춘 패널 너비·높이·격자 열 수를 계산한다.
   * 기본 520×min(680, 화면 높이 - 96), 좁은 화면에서는 POPOVER_EDGE 안으로 줄어든다.
   * @param {{ w: number, h: number } | null | undefined} vp
   */
  function computePanelBounds(vp) {
    const vw = Number.isFinite(vp?.w) && /** @type {number} */ (vp?.w) > 0 ? /** @type {number} */ (vp?.w) : 1280;
    const vh = Number.isFinite(vp?.h) && /** @type {number} */ (vp?.h) > 0 ? /** @type {number} */ (vp?.h) : 800;
    const edgeSpan = POPOVER_EDGE * 2;
    const availW = Math.max(0, vw - edgeSpan);
    const w = Math.round(availW >= PANEL_MIN_WIDTH ? Math.min(PANEL_DEFAULT_WIDTH, availW) : Math.max(160, availW || vw));
    const availH = Math.max(0, vh - edgeSpan);
    const preferredH = Math.min(PANEL_DEFAULT_HEIGHT, Math.max(PANEL_MIN_HEIGHT, vh - PANEL_HEIGHT_MARGIN));
    const h = Math.round(availH >= PANEL_MIN_HEIGHT ? Math.min(preferredH, availH) : Math.max(120, availH || vh));
    const cols = w >= 460 ? 6 : w >= 380 ? 5 : 4;
    return { w, h, vw, vh, cols };
  }

  /**
   * 초기 패널 좌표를 화면 경계·상단 섬 회피 규칙에 맞춰 계산한다.
   * @param {{ w: number, h: number }} vp
   * @param {{ w: number, h: number, vw: number, vh: number }} dims
   * @param {number | null} ix
   * @param {number | null} iy
   * @param {Array<{ x: number, y: number, w: number, h: number }>} [avoid]
   */
  function computeInitialPos(vp, dims, ix, iy, avoid = []) {
    const edge = POPOVER_EDGE;
    const maxX = Math.max(edge, dims.vw - dims.w - edge);
    const maxY = Math.max(edge, dims.vh - dims.h - edge);
    const rawX = ix != null ? ix : dims.vw - dims.w - 20;
    const rawY = iy != null ? iy : 76;
    if (avoid.length > 0) {
      // 가려선 안 되는 사각형(캡처 툴바)이 있으면 그 위·아래·옆 중 겹치지 않는 자리에 연다.
      // 섬이 아래에 붙었으면 위쪽 섬 자리는 비어 있다(아래 섬은 호출한 쪽이 avoid에 넣는다).
      const island = islandDock === 'top' ? computeTopIslandRect(vp) : null;
      const placed = placeAvoidingRects(
        { x: rawX, y: rawY },
        { w: dims.w, h: dims.h },
        { w: dims.vw, h: dims.vh },
        island ? [...avoid, island] : avoid,
        { edge },
      );
      return { x: placed.x, y: placed.y };
    }
    const x = Math.round(Math.max(edge, Math.min(maxX, rawX)));
    let y = Math.round(Math.max(edge, Math.min(maxY, rawY)));
    const island = computeTopIslandRect(vp);
    if (island && rectsOverlap({ left: x, top: y, width: dims.w, height: dims.h }, island, 4)) {
      const belowIsland = Math.round(island.bottom + 6);
      if (belowIsland <= maxY) {
        y = belowIsland;
      }
    }
    return { x, y };
  }

  let panelDims = $derived(computePanelBounds(viewport));

  let clampedPos = $derived.by(() => {
    const edge = POPOVER_EDGE;
    const maxX = Math.max(edge, panelDims.vw - panelDims.w - edge);
    const maxY = Math.max(edge, panelDims.vh - panelDims.h - edge);
    return {
      x: Math.round(Math.max(edge, Math.min(maxX, pos.x))),
      y: Math.round(Math.max(edge, Math.min(maxY, pos.y))),
    };
  });

  let formattedTotal = $derived.by(() => {
    const num = Number.isFinite(total) ? Math.max(0, Math.floor(total)) : 0;
    try {
      return new Intl.NumberFormat(locale.lang === 'en' ? 'en-US' : 'ko-KR').format(num);
    } catch {
      return String(num);
    }
  });

  /** @param {any} item */
  function itemDisplayName(item) {
    if (locale.lang === 'en') return item.enName || item.koName || '';
    return item.koName || item.enName || '';
  }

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
    if (styleId === 'all') return undefined;
    return styleId;
  }

  /** @param {string} _styleId @param {string} catId */
  function backendCategoryFilter(_styleId, catId) {
    if (catId && catId !== 'all') return catId;
    return undefined;
  }

  function cancelScheduledSearch() {
    if (searchTimer) {
      clearTimeout(searchTimer);
      searchTimer = null;
    }
  }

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
    if (!append) {
      cancelScheduledSearch();
    }
    if (!client?.elementsSearch) {
      items = [];
      total = 0;
      hasMore = false;
      correctedQuery = null;
      hasSearched = true;
      fetchedOffset = 0;
      loading = false;
      loadingMore = false;
      loadMoreError = false;
      return;
    }
    if (append) {
      if (loading || loadingMore || !hasMore) return;
    }
    const seq = ++searchSeq;
    const offset = append ? fetchedOffset : 0;
    if (append) {
      loadingMore = true;
      loadMoreError = false;
    } else {
      loading = true;
      loadingMore = false;
      loadMoreError = false;
      if (scrollEl) scrollEl.scrollTop = 0;
    }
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
      const rawNext = Array.isArray(res?.items) ? res.items : [];
      const filteredNext = rawNext.filter(
        (it) => it && it.assetKind !== 'parametric' && it.style !== 'parametric',
      );
      total = Number(res?.total ?? 0);
      correctedQuery = res?.correctedQuery ?? null;
      hiddenUnsafe = Number(res?.hiddenUnsafe ?? 0);
      hasSearched = true;
      if (append) {
        const seen = new Set(items.map((it) => it.id));
        const uniqueNext = filteredNext.filter((it) => !seen.has(it.id));
        items = uniqueNext.length ? [...items, ...uniqueNext] : items;
        fetchedOffset = offset + rawNext.length;
        hasMore = Boolean(res?.hasMore) && rawNext.length > 0 && uniqueNext.length > 0;
      } else {
        const seen = new Set();
        const uniqueNext = filteredNext.filter((it) => {
          if (seen.has(it.id)) return false;
          seen.add(it.id);
          return true;
        });
        items = uniqueNext;
        fetchedOffset = rawNext.length;
        hasMore = Boolean(res?.hasMore) && rawNext.length > 0;
      }
      if (res?.degradedReason && status) {
        status = { ...status, degraded: true, degradedReason: res.degradedReason };
      }
      if (append && hasMore && activeObserver && sentinelEl && scrollEl) {
        const targetEl = sentinelEl;
        const scroller = scrollEl;
        const io = activeObserver;
        requestAnimationFrame(() => {
          if (seq !== searchSeq || !open || activeObserver !== io) return;
          if (scroller.scrollHeight > 0 && scroller.scrollTop + scroller.clientHeight + 120 >= scroller.scrollHeight) {
            io.unobserve(targetEl);
            io.observe(targetEl);
          }
        });
      }
    } catch {
      if (seq !== searchSeq) return;
      if (append) {
        loadMoreError = true;
      } else {
        items = [];
        total = 0;
        hasMore = false;
        fetchedOffset = 0;
        hasSearched = true;
      }
    } finally {
      if (seq === searchSeq) {
        if (append) loadingMore = false;
        else loading = false;
      }
    }
  }

  function scheduleSearch() {
    cancelScheduledSearch();
    searchTimer = setTimeout(() => {
      searchTimer = null;
      void runSearch(false);
    }, SEARCH_DEBOUNCE_MS);
  }

  $effect(() => {
    if (open) {
      untrack(() => {
        if (!pos.dragged) {
          const dims = computePanelBounds(viewport);
          const next = computeInitialPos(viewport, dims, initialX, initialY, avoidRects);
          pos = { x: next.x, y: next.y, dragged: false };
        }
        client?.elementsTouchIdle?.(true).catch(() => {});
        if (!status) void initBackend();
        void runSearch(false);
      });
    } else {
      untrack(() => {
        cancelScheduledSearch();
        searchSeq += 1;
        loading = false;
        loadingMore = false;
        onSearchFocusChange(false);
        client?.elementsTouchIdle?.(false).catch(() => {});
      });
    }
  });

  $effect(() => {
    const canObserve = typeof globalThis.IntersectionObserver === 'function';
    observerAvailable = canObserve;
    if (!open || !canObserve || !scrollEl || !sentinelEl || !hasMore || loadMoreError) {
      activeObserver = null;
      return;
    }
    const io = new globalThis.IntersectionObserver(
      (entries) => {
        if (entries.some((entry) => entry.isIntersecting)) {
          void runSearch(true);
        }
      },
      {
        root: scrollEl,
        rootMargin: '120px 0px',
        threshold: 0,
      },
    );
    activeObserver = io;
    io.observe(sentinelEl);
    return () => {
      io.disconnect();
      if (activeObserver === io) activeObserver = null;
    };
  });

  onMount(() => {
    loadPrefs();
  });

  onDestroy(() => {
    cancelScheduledSearch();
    searchSeq += 1;
    onSearchFocusChange(false);
  });

  /** @param {PointerEvent} e */
  function startHeaderDrag(e) {
    if (e.button !== 0 || !panelEl) return;
    e.stopPropagation();
    const target = /** @type {HTMLElement} */ (e.currentTarget);
    target.setPointerCapture(e.pointerId);
    dragState = { pointerId: e.pointerId, startX: e.clientX, startY: e.clientY, origX: clampedPos.x, origY: clampedPos.y };
  }

  /** @param {PointerEvent} e */
  function moveHeaderDrag(e) {
    if (!dragState || e.pointerId !== dragState.pointerId) return;
    const pw = panelEl?.offsetWidth || panelDims.w;
    const ph = panelEl?.offsetHeight || panelDims.h;
    const edge = POPOVER_EDGE;
    const maxX = Math.max(edge, panelDims.vw - pw - edge);
    const maxY = Math.max(edge, panelDims.vh - ph - edge);
    const nx = Math.max(edge, Math.min(maxX, dragState.origX + (e.clientX - dragState.startX)));
    const ny = Math.max(edge, Math.min(maxY, dragState.origY + (e.clientY - dragState.startY)));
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
    style:left={`${clampedPos.x}px`}
    style:top={`${clampedPos.y}px`}
    style:width={`${panelDims.w}px`}
    style:height={`${panelDims.h}px`}
    style:--ink-el-cols={panelDims.cols}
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
              e.preventDefault();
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

    <div class="ink-el-meta">
      <span class="ink-el-count" aria-live="polite">
        {#if hasSearched}
          {t('elements.section.results', { n: formattedTotal })}
        {/if}
      </span>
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
      {#if classroomSafe && hiddenUnsafe > 0}
        <button
          type="button"
          class="ink-el-corrected"
          title={t('elements.search.hiddenUnsafeHint')}
          onclick={() => {
            classroomSafe = false;
            void runSearch(false);
          }}
        >
          {t('elements.search.hiddenUnsafe', { n: hiddenUnsafe.toLocaleString() })}
        </button>
      {/if}
    </div>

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

    <div class="ink-el-chips" role="tablist" aria-label={t('elements.panel.title')}>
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

    <div class="ink-el-quick" role="group" aria-label={t('elements.quick.title')}>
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

    <div class="ink-el-scroll" bind:this={scrollEl}>
      {#if items.length}
        <div class="ink-el-grid">
          {#each items as item (item.id)}
            {@const isFav = favoriteIds.includes(item.id)}
            {@const displayName = itemDisplayName(item)}
            {@const tileTitle = item.attribution?.requiresUserAttribution
              ? `${displayName} — ${t('elements.ccby.tooltip', { author: item.attribution.author })}`
              : displayName}
            <div class="ink-el-cell">
              <button
                type="button"
                class="ink-el-tile"
                aria-label={tileTitle}
                title={tileTitle}
                onpointerdown={(e) => handleTilePointerDown(item, e)}
                onclick={() => placeClick(item)}
              >
                <img
                  src={resolveElementUrl(item.id, item.assetRef)}
                  alt={displayName}
                  loading="lazy"
                  decoding="async"
                />
              </button>
              <span class="ink-el-name" title={displayName}>{displayName}</span>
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
          {#if loadMoreError || !observerAvailable}
            <button
              type="button"
              class="ink-el-more"
              disabled={loadingMore}
              onclick={() => void runSearch(true)}
            >
              {loadingMore ? t('elements.loadingMore') : t('elements.loadMore')}
            </button>
          {:else}
            <div bind:this={sentinelEl} class="ink-el-sentinel">
              {#if loadingMore}
                <span class="ink-el-loading-more" role="status" aria-live="polite">
                  {t('elements.loadingMore')}
                </span>
              {/if}
            </div>
          {/if}
        {/if}
      {:else if !loading}
        <div class="ink-el-empty">{t('elements.empty')}</div>
      {/if}
    </div>
  </aside>
{/if}

<style>
  .ink-el-panel {
    position: fixed;
    z-index: 55;
    width: min(520px, calc(100vw - 16px));
    max-width: calc(100vw - 16px);
    height: min(680px, calc(100vh - 96px));
    max-height: calc(100vh - 16px);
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
    flex-shrink: 0;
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
    flex-shrink: 0;
    padding: 6px 12px;
    background: var(--ink-attn-bg);
    color: var(--ink-attn);
    font-size: var(--ink-fs-xs);
    border-bottom: 1px solid var(--ink-line);
  }
  .ink-el-search-row {
    flex-shrink: 0;
    position: relative;
    padding: 8px 12px 4px;
  }
  .ink-el-search {
    width: 100%;
    height: 34px;
    padding: 0 30px 0 10px;
    border-radius: var(--ink-r-ctrl);
    border: 1px solid var(--ink-line-2);
    background: var(--ink-input-bg);
    color: var(--ink-text);
    font-size: var(--ink-fs-xs);
  }
  .ink-el-clear {
    position: absolute;
    right: 18px;
    top: 14px;
    width: 22px;
    height: 22px;
    border: none;
    background: transparent;
    color: var(--ink-muted);
    cursor: pointer;
  }
  .ink-el-meta {
    flex-shrink: 0;
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    min-height: 22px;
    padding: 2px 12px 4px;
  }
  .ink-el-count {
    font-size: var(--ink-fs-xs);
    font-weight: 600;
    color: var(--ink-sub);
    font-variant-numeric: tabular-nums;
  }
  .ink-el-corrected {
    padding: 2px 8px;
    border-radius: var(--ink-r-key);
    border: none;
    background: var(--ink-accent-soft);
    color: var(--ink-accent-text);
    font-size: var(--ink-fs-xs);
    text-align: left;
    cursor: pointer;
  }
  .ink-el-filters {
    flex-shrink: 0;
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 4px 12px 6px;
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
    height: 26px;
    padding: 0 8px;
    border-radius: var(--ink-r-key);
    border: 1px solid var(--ink-line);
    background: var(--ink-input-bg);
    color: var(--ink-text);
    font-size: var(--ink-fs-xs);
  }
  .ink-el-chips {
    flex-shrink: 0;
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 6px;
    padding: 6px 12px 8px;
    border-bottom: 1px solid var(--ink-hair);
  }
  .ink-el-chip {
    flex: 0 0 auto;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    min-height: 26px;
    padding: 4px 10px;
    border-radius: var(--ink-r-island);
    border: 1px solid var(--ink-line);
    background: var(--ink-chip-bg);
    color: var(--ink-text-2);
    font-size: var(--ink-fs-xs);
    line-height: 1.25;
    white-space: nowrap;
    cursor: pointer;
  }
  .ink-el-chip.active {
    background: var(--ink-invert);
    color: var(--ink-on-invert);
    border-color: var(--ink-invert);
  }
  .ink-el-quick {
    flex-shrink: 0;
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 6px;
    padding: 6px 12px;
    background: var(--ink-raised);
    border-bottom: 1px solid var(--ink-hair);
  }
  .ink-el-qbtn {
    display: inline-flex;
    align-items: center;
    min-height: 26px;
    padding: 3px 8px;
    border-radius: var(--ink-r-key);
    border: 1px solid var(--ink-line);
    background: var(--ink-surface);
    color: var(--ink-text);
    font-size: var(--ink-fs-xs);
    line-height: 1.25;
    white-space: nowrap;
    cursor: pointer;
  }
  .ink-el-qbtn.active {
    background: var(--ink-accent-soft);
    color: var(--ink-accent-text);
    border-color: var(--ink-accent);
  }
  .ink-el-scroll {
    flex: 1 1 auto;
    min-height: 0;
    overflow-y: auto;
    padding: 10px 12px 14px;
  }
  .ink-el-grid {
    display: grid;
    grid-template-columns: repeat(var(--ink-el-cols, 6), minmax(0, 1fr));
    gap: 8px 6px;
  }
  .ink-el-cell {
    position: relative;
    display: flex;
    flex-direction: column;
    min-width: 0;
  }
  .ink-el-tile {
    width: 100%;
    aspect-ratio: 1;
    display: flex;
    align-items: center;
    justify-content: center;
    padding: 4px;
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
  .ink-el-tile:focus-visible {
    outline: 2px solid var(--ink-focus-ring);
    outline-offset: 1px;
  }
  .ink-el-tile img {
    width: 100%;
    height: 100%;
    object-fit: contain;
    display: block;
    pointer-events: none;
  }
  .ink-el-name {
    display: block;
    width: 100%;
    margin-top: 3px;
    padding: 0 2px;
    font-size: 11px;
    line-height: 1.3;
    color: var(--ink-sub);
    text-align: center;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
    user-select: none;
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
    background: var(--ink-popover-solid);
    color: var(--ink-muted);
    font-size: 12px;
    line-height: 1;
    cursor: pointer;
    opacity: 0;
  }
  .ink-el-cell:hover .ink-el-fav,
  .ink-el-cell:focus-within .ink-el-fav,
  .ink-el-fav.active {
    opacity: 1;
  }
  .ink-el-fav.active {
    color: var(--ink-accent);
  }
  .ink-el-sentinel {
    display: flex;
    align-items: center;
    justify-content: center;
    min-height: 24px;
    margin-top: 8px;
  }
  .ink-el-loading-more {
    font-size: var(--ink-fs-xs);
    color: var(--ink-muted);
  }
  .ink-el-more {
    width: 100%;
    margin-top: 10px;
    padding: 7px 10px;
    border-radius: var(--ink-r-ctrl);
    border: 1px solid var(--ink-line);
    background: var(--ink-raised);
    color: var(--ink-text);
    font-size: var(--ink-fs-xs);
    cursor: pointer;
  }
  .ink-el-more:disabled {
    opacity: 0.6;
    cursor: default;
  }
  .ink-el-empty {
    padding: 28px 8px;
    text-align: center;
    color: var(--ink-muted);
    font-size: var(--ink-fs-xs);
  }
</style>
