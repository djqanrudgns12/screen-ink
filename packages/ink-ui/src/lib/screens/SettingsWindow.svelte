<script module>
  import CapturePage from './CapturePage.svelte';

  /** @type {Record<string, () => Promise<{ default: any }>>} */
  const TAB_LOADERS = {
    recording: () => import('./RecordingPage.svelte'),
    draw: () => import('./DrawBoardPage.svelte'),
    zoom: () => import('./ZoomPage.svelte'),
    pin: () => import('./PinPage.svelte'),
    clipboard: () => import('./ClipboardPage.svelte'),
    timer: () => import('./TimerPage.svelte'),
    storage: () => import('./StoragePage.svelte'),
    shortcuts: () => import('./ShortcutsPage.svelte'),
    general: () => import('./GeneralPage.svelte'),
    help: () => import('./HelpPage.svelte'),
    info: () => import('./AboutPage.svelte'),
    stats: () => import('./AdminStatsPage.svelte'),
  };

  /** @type {Map<string, any>} */
  const TAB_COMPONENT_CACHE = new Map([['capture', CapturePage]]);
  /** @type {Map<string, Promise<any>>} */
  const TAB_INFLIGHT = new Map();
  /** @type {Set<() => void>} */
  const TAB_CACHE_LISTENERS = new Set();

  /** @type {any} */
  let cachedFirstRunSheet = null;
  /** @type {Promise<any> | null} */
  let inflightFirstRunSheet = null;

  function notifyTabCacheUpdated() {
    for (const listener of TAB_CACHE_LISTENERS) {
      listener();
    }
  }

  /**
   * 이미 로드되어 모듈 캐시에 들어 있는 설정 탭 컴포넌트를 동기 반환한다.
   * @param {string} tabId
   * @returns {any}
   */
  export function getCachedTabComponent(tabId) {
    return TAB_COMPONENT_CACHE.get(tabId) ?? null;
  }

  /**
   * 설정 탭 컴포넌트를 동적 로드하고 모듈 맵에 캐시한다.
   * 이미 로드된 탭은 즉시 캐시에서 반환하고, 진행 중인 로드는 같은 Promise를 공유한다.
   * @param {string} tabId
   * @returns {Promise<any>}
   */
  export function loadSettingsTabComponent(tabId) {
    const cached = TAB_COMPONENT_CACHE.get(tabId);
    if (cached) return Promise.resolve(cached);
    const inflight = TAB_INFLIGHT.get(tabId);
    if (inflight) return inflight;
    const loader = TAB_LOADERS[tabId];
    if (!loader) return Promise.resolve(CapturePage);
    const promise = loader().then(
      (mod) => {
        TAB_INFLIGHT.delete(tabId);
        const comp = mod?.default ?? null;
        if (comp) {
          TAB_COMPONENT_CACHE.set(tabId, comp);
          notifyTabCacheUpdated();
        }
        return comp;
      },
      (err) => {
        TAB_INFLIGHT.delete(tabId);
        throw err;
      },
    );
    TAB_INFLIGHT.set(tabId, promise);
    return promise;
  }

  /** @returns {Promise<any>} */
  function loadFirstRunSheetComponent() {
    if (cachedFirstRunSheet) return Promise.resolve(cachedFirstRunSheet);
    if (inflightFirstRunSheet) return inflightFirstRunSheet;
    const promise = import('./FirstRunSheet.svelte').then(
      (mod) => {
        inflightFirstRunSheet = null;
        cachedFirstRunSheet = mod?.default ?? null;
        if (cachedFirstRunSheet) notifyTabCacheUpdated();
        return cachedFirstRunSheet;
      },
      (err) => {
        inflightFirstRunSheet = null;
        throw err;
      },
    );
    inflightFirstRunSheet = promise;
    return promise;
  }
</script>

<script>
  import { withSlotLabels } from '../models/shortcutLabels.js';
  import { onDestroy, tick, untrack } from 'svelte';
  import AppIcon from '../icons/AppIcon.svelte';
  import Icon from '../icons/Icon.svelte';
  import Keycap from '../components/Keycap.svelte';
  import Banner from '../components/Banner.svelte';
  import { searchSettings } from '../models/settingsSearch.js';
  import { formatDefaultsNoticeList } from '../models/shortcutDisplay.js';
  import { attachSelfLayoutReporter } from '../models/selfLayoutReporter.js';
  import { createKeyThrottle, trackUi } from '../models/telemetryUi.js';
  import { fireAndLog, logUiError } from '../models/safeCall.js';
  import { syncLang, t } from '../i18n/index.svelte.js';

  const settingsSurfaceThrottle = createKeyThrottle(60_000);

  /**
   * 설정 창(v5 Studio Graphite — 11개 메뉴 3구역 사이드바 · 기본 980×680 · 가변 fluid 지원) + 첫 실행 카드.
   * 설정 창 안 Undo / Find 단축키 지원.
   * @type {{
   *   client: import('@screen-ink/client').InkClient,
   *   initialTab?: 'capture' | 'recording' | 'draw' | 'zoom' | 'pin' | 'clipboard' | 'timer' | 'storage' | 'shortcuts' | 'general' | 'help' | 'info' | 'guide' | 'about' | 'stats',
   *   tabNonce?: number,
   *   firstRun?: boolean,
   *   firstRunNonce?: number,
   *   initialHelpGuide?: string | null,
   *   fluid?: boolean,
   *   maximized?: boolean,
   *   onMinimize?: () => void,
   *   onToggleMaximize?: () => void,
   *   onClose?: () => void,
   *   onFirstRunClose?: () => void,
   *   class?: string,
   * }}
   */
  let {
    client,
    initialTab = 'capture',
    tabNonce = 0,
    firstRun = false,
    firstRunNonce = 0,
    initialHelpGuide = null,
    fluid = false,
    maximized = false,
    onMinimize = undefined,
    onToggleMaximize = undefined,
    onClose = undefined,
    onFirstRunClose = undefined,
    class: className = '',
  } = $props();

  const FEATURE_NAV_ITEMS = [
    { id: 'capture', key: 'settings.tab.capture', icon: 'region' },
    { id: 'recording', key: 'settings.tab.recording', icon: 'record' },
    { id: 'draw', key: 'settings.tab.draw', icon: 'draw' },
    { id: 'zoom', key: 'settings.tab.zoom', icon: 'zoom' },
    { id: 'pin', key: 'settings.tab.pin', icon: 'pin' },
    { id: 'clipboard', key: 'settings.tab.clipboard', icon: 'clipboard' },
    { id: 'timer', key: 'settings.tab.timer', icon: 'timer' },
  ];

  const COMMON_NAV_ITEMS = [
    { id: 'storage', key: 'settings.tab.storage', icon: 'folder' },
    { id: 'shortcuts', key: 'settings.tab.shortcuts', icon: 'shortcuts' },
    { id: 'general', key: 'settings.tab.general', icon: 'settings' },
  ];

  const FOOTER_NAV_ITEMS = [
    { id: 'help', key: 'settings.tab.help', icon: 'help-circle' },
    { id: 'info', key: 'settings.tab.info', icon: 'info' },
  ];

  const VALID_TABS = new Set([
    ...FEATURE_NAV_ITEMS.map((x) => x.id),
    ...COMMON_NAV_ITEMS.map((x) => x.id),
    ...FOOTER_NAV_ITEMS.map((x) => x.id),
  ]);

  // 관리자 통계 탭: 이 PC에 관리자 키 파일이 있을 때만 보인다(키 값은 화면에 오지 않는다).
  const STATS_NAV_ITEM = { id: 'stats', key: 'settings.tab.stats', icon: 'bar-chart' };
  /** @type {import('@screen-ink/client').AdminStatsStatus | null} */
  let adminStatus = $state.raw(null);
  let footerNavItems = $derived(adminStatus?.present ? [STATS_NAV_ITEM, ...FOOTER_NAV_ITEMS] : FOOTER_NAV_ITEMS);
  $effect(() => {
    const probe = client?.adminStatsStatus;
    if (typeof probe !== 'function') return;
    let alive = true;
    probe()
      .then((st) => {
        if (!alive) return;
        adminStatus = st;
        // 통계 탭으로 열라고 했는데 상태가 늦게 왔으면 지금 연다.
        if (st?.present && untrack(() => initialTab) === 'stats') activeTab = 'stats';
      })
      .catch(() => {});
    return () => {
      alive = false;
    };
  });

  function normalizeTabId(tabId) {
    if (tabId === 'guide') return 'help';
    if (tabId === 'about') return 'info';
    if (tabId === 'stats') return untrack(() => adminStatus?.present) ? 'stats' : 'capture';
    return VALID_TABS.has(tabId) ? tabId : 'capture';
  }

  let activeTab = $state(untrack(() => normalizeTabId(initialTab)));
  let state = $state.raw(null);
  let isRecordingShortcut = $state(false);
  let isTestingFkey = $state(false);
  let isInHelpDetail = $state(false);
  let firstRunOpen = $state(untrack(() => Boolean(firstRun)));
  let lastFirstRunNonce = 0;
  let noticesDismissed = $state(false);
  let tabCacheRev = $state(0);

  const onTabCacheUpdated = () => {
    tabCacheRev += 1;
  };
  TAB_CACHE_LISTENERS.add(onTabCacheUpdated);
  onDestroy(() => {
    TAB_CACHE_LISTENERS.delete(onTabCacheUpdated);
  });

  function ensureTabLoaded(tabId) {
    if (getCachedTabComponent(tabId)) return;
    loadSettingsTabComponent(tabId).catch((err) => logUiError(client, `settings.loadTab.${tabId}`, err));
  }

  function ensureFirstRunLoaded() {
    if (cachedFirstRunSheet) return;
    loadFirstRunSheetComponent().catch((err) => logUiError(client, 'settings.loadFirstRun', err));
  }

  ensureTabLoaded(untrack(() => activeTab));
  if (untrack(() => firstRunOpen)) {
    ensureFirstRunLoaded();
  }

  let ActiveTabComp = $derived.by(() => {
    void tabCacheRev;
    return getCachedTabComponent(activeTab);
  });

  let FirstRunSheetComp = $derived.by(() => {
    void tabCacheRev;
    return cachedFirstRunSheet;
  });

  // 설정 찾기(R2-SET-1) + 반응형 Compact 레일
  let searchQuery = $state('');
  let searchOpen = $state(false);
  let compactSearchOpen = $state(false);
  let isCompactWidth = $state(false);
  let popoverPos = $state({ left: 12, top: 96 });
  let railTooltip = $state(/** @type {{ text: string, top: number } | null} */ (null));
  let searchIndex = $state(0);
  let helpInitialGuide = $state(/** @type {string | null} */ (null));
  /** @type {HTMLElement | null} */
  let winEl = $state(null);
  /** @type {HTMLElement | null} */
  let searchBoxEl = $state(null);
  /** @type {HTMLButtonElement | null} */
  let searchTriggerEl = $state(null);
  /** @type {HTMLElement | null} */
  let searchLayerEl = $state(null);
  /** @type {HTMLInputElement | null} */
  let searchInputEl = $state(null);
  /** @type {HTMLElement | null} */
  let mainEl = $state(null);

  $effect(() => attachSelfLayoutReporter(winEl, client, 'ink-settings'));
  let flashTimer = /** @type {ReturnType<typeof setTimeout> | null} */ (null);
  let lastFlashedEl = /** @type {HTMLElement | null} */ (null);

  function showRailTooltip(el, text) {
    if (!isCompactWidth || !winEl || !el || !text) {
      railTooltip = null;
      return;
    }
    const wr = winEl.getBoundingClientRect();
    const er = el.getBoundingClientRect();
    railTooltip = {
      text,
      top: Math.max(12, Math.round(er.top - wr.top + er.height / 2)),
    };
  }

  function hideRailTooltip() {
    railTooltip = null;
  }

  function syncPopoverPos() {
    if (!winEl || !searchBoxEl) return;
    const wr = winEl.getBoundingClientRect();
    const sr = searchBoxEl.getBoundingClientRect();
    if (wr.width <= 0 || sr.width <= 0) return;
    popoverPos = {
      left: Math.max(8, Math.round(sr.left - wr.left)),
      top: Math.max(44, Math.round(sr.bottom - wr.top + 6)),
    };
  }

  $effect(() => {
    if (!winEl || typeof ResizeObserver === 'undefined') return;
    const updateWidth = (entries) => {
      if (!winEl) return;
      const boxW = entries?.[0]?.contentBoxSize?.[0]?.inlineSize ?? entries?.[0]?.contentRect?.width;
      const w = typeof boxW === 'number' && boxW > 0 ? boxW : winEl.getBoundingClientRect().width;
      if (w > 0) {
        const nextCompact = w < 700;
        if (nextCompact !== isCompactWidth) {
          const wasSearchFocused = typeof document !== 'undefined' && document.activeElement === searchInputEl;
          const selStart = wasSearchFocused ? (searchInputEl?.selectionStart ?? null) : null;
          const selEnd = wasSearchFocused ? (searchInputEl?.selectionEnd ?? null) : null;
          if (nextCompact && searchOpen) {
            compactSearchOpen = true;
          } else if (!nextCompact) {
            compactSearchOpen = false;
            railTooltip = null;
          }
          isCompactWidth = nextCompact;
          if (wasSearchFocused && (nextCompact ? searchOpen : true)) {
            void tick().then(() => {
              if (!searchInputEl) return;
              searchInputEl.focus({ preventScroll: true });
              if (selStart !== null && selEnd !== null) {
                try {
                  searchInputEl.setSelectionRange(selStart, selEnd);
                } catch {
                  // 일부 입력 모드 예외 무시
                }
              }
            });
          }
        }
      }
      if (searchOpen && !isCompactWidth) syncPopoverPos();
    };
    let roRafId = null;
    const scheduleWidthUpdate = (entries) => {
      if (roRafId !== null) return;
      roRafId = requestAnimationFrame(() => {
        roRafId = null;
        updateWidth(entries);
      });
    };
    untrack(() => updateWidth());
    const ro = new ResizeObserver((entries) => scheduleWidthUpdate(entries));
    ro.observe(winEl);
    return () => {
      ro.disconnect();
      if (roRafId !== null) {
        cancelAnimationFrame(roRafId);
        roRafId = null;
      }
    };
  });

  $effect(() => {
    if (searchOpen && !isCompactWidth) {
      syncPopoverPos();
    }
  });

  $effect(() => {
    const on = isRecordingShortcut || isTestingFkey;
    fireAndLog(client, 'settings.shortcutCapture', () => client?.shortcutCapture?.(on));
  });
  $effect(() => () => {
    fireAndLog(client, 'settings.shortcutCaptureCleanup', () => client?.shortcutCapture?.(false));
    if (flashTimer) clearTimeout(flashTimer);
  });

  let lastTabNonce = untrack(() => tabNonce);
  $effect(() => {
    const target = initialTab;
    const nonce = tabNonce;
    untrack(() => {
      if (nonce !== lastTabNonce) {
        lastTabNonce = nonce;
        switchTab(target);
      } else {
        const nextTab = normalizeTabId(target);
        activeTab = nextTab;
        ensureTabLoaded(nextTab);
      }
    });
  });

  $effect(() => {
    const tab = activeTab;
    untrack(() => ensureTabLoaded(tab));
  });

  $effect(() => {
    helpInitialGuide = initialHelpGuide;
  });

  $effect(() => {
    firstRunOpen = firstRun;
  });

  $effect(() => {
    if (firstRunNonce > 0 && firstRunNonce !== lastFirstRunNonce) {
      lastFirstRunNonce = firstRunNonce;
      firstRunOpen = true;
    }
  });

  $effect(() => {
    if (firstRunOpen) {
      untrack(() => ensureFirstRunLoaded());
    }
  });

  $effect(() => {
    let alive = true;
    client
      .getState()
      .then((s) => {
        if (alive) {
          state = s;
          syncLang(s);
        }
      })
      .catch((err) => logUiError(client, 'settings.getState', err));
    const off = client.subscribe((e) => {
      if (e.type === 'state') {
        state = e.state;
        syncLang(e.state);
      } else if (e.type === 'settingsTab' && e.tab) {
        switchTab(e.tab);
      }
    });
    if (typeof client.takePendingSettingsTab === 'function') {
      Promise.resolve(client.whenEventsReady?.())
        .then(() => (alive ? client.takePendingSettingsTab?.() : null))
        .then((tab) => {
          if (alive && typeof tab === 'string' && tab) {
            switchTab(tab);
          }
        })
        .catch((err) => logUiError(client, 'settings.takePendingSettingsTab', err));
    }
    return () => {
      alive = false;
      off();
    };
  });

  let platform = $derived(state?.platform ?? 'windows');
  let lang = $derived(state?.settings?.['general.lang'] ?? 'ko');
  let textScale = $derived(state?.settings?.['general.textScale'] === 'large' ? 'large' : 'normal');
  let searchResults = $derived(
    searchSettings(searchQuery, {
      lang,
      platform,
      shortcuts: withSlotLabels(state?.shortcuts ?? [], t),
      translate: t,
      limit: 8,
    }),
  );

  $effect(() => {
    const len = searchResults.length;
    untrack(() => {
      if (searchIndex >= len) {
        searchIndex = 0;
      }
    });
  });

  let noticeText = $derived(
    !noticesDismissed && Array.isArray(state?.notices) && state.notices.length > 0
      ? state.notices.join(' · ')
      : '',
  );
  let windowKeyNotice = $derived(!state?.readonly ? (state?.windowKeyNotice ?? null) : null);
  let windowKeyNoticeLabel = $derived(windowKeyNotice?.recommendedCombo ?? '');
  let defaultsNotice = $derived(
    !state?.readonly && (state?.defaultsNotice?.changes?.length ?? 0) > 0 ? state.defaultsNotice : null,
  );
  let defaultsNoticeList = $derived(defaultsNotice ? formatDefaultsNoticeList(defaultsNotice, platform, lang) : '');

  function switchTab(tabId) {
    const target = normalizeTabId(tabId);
    // 관리자 통계 탭 열람은 사용 통계에 남기지 않는다.
    if (activeTab !== target && target !== 'stats' && settingsSurfaceThrottle.shouldTrack(`settings_tab:${target}`)) {
      trackUi(client, 'ui_surface_opened', { surface: 'settings_tab', key: target });
    }
    activeTab = target;
    ensureTabLoaded(target);
    isRecordingShortcut = false;
    isTestingFkey = false;
    if (target !== 'help') {
      helpInitialGuide = null;
      isInHelpDetail = false;
    }
  }

  async function jumpToSetting(tabId, settingId, matchTexts = []) {
    const targetTab = normalizeTabId(tabId);
    switchTab(targetTab);
    searchOpen = false;
    compactSearchOpen = false;
    if (settingId?.startsWith('help:')) {
      helpInitialGuide = settingId.slice('help:'.length);
    }

    if (!getCachedTabComponent(targetTab)) {
      try {
        await loadSettingsTabComponent(targetTab);
      } catch (err) {
        logUiError(client, `settings.loadTab.${targetTab}`, err);
        return;
      }
    }
    await tick();
    if (!mainEl || activeTab !== targetTab) return;

    const findTarget = () => {
      if (!mainEl) return null;
      if (settingId) {
        const direct = /** @type {HTMLElement | null} */ (
          mainEl.querySelector(`[data-setting-id="${settingId}"]`)
        );
        if (direct) return direct;
      }
      if (matchTexts.length > 0) {
        const needles = matchTexts.map((m) => m.toLowerCase());
        const rows = mainEl.querySelectorAll('.ink-row-wrap, .ink-help-card');
        for (const el of rows) {
          const label = el.querySelector('.ink-row-label, .ink-help-card-title')?.textContent?.toLowerCase() ?? '';
          if (needles.some((n) => label.includes(n))) {
            return /** @type {HTMLElement} */ (el);
          }
        }
      }
      return null;
    };

    const highlight = () => {
      const target = findTarget();
      if (!target) return;
      target.scrollIntoView({ block: 'center', behavior: 'auto' });
      if (lastFlashedEl) lastFlashedEl.classList.remove('ink-search-flash');
      if (flashTimer) clearTimeout(flashTimer);
      target.classList.remove('ink-search-flash');
      // 리플로우 후 클래스를 붙여 반복 선택에도 반짝임이 재생된다
      void target.offsetWidth;
      target.classList.add('ink-search-flash');
      lastFlashedEl = target;
      flashTimer = setTimeout(() => {
        target.classList.remove('ink-search-flash');
      }, 1400);
    };

    if (typeof requestAnimationFrame === 'function') {
      requestAnimationFrame(highlight);
    } else {
      highlight();
    }
  }

  async function openSearchAndFocus() {
    if (settingsSurfaceThrottle.shouldTrack('settings_search')) {
      trackUi(client, 'ui_surface_opened', { surface: 'settings_search' });
    }
    if (isCompactWidth) {
      compactSearchOpen = true;
    } else {
      syncPopoverPos();
    }
    searchOpen = true;
    await tick();
    searchInputEl?.focus();
    searchInputEl?.select();
  }

  async function closeSearchPanel(restoreTriggerFocus = false) {
    searchOpen = false;
    compactSearchOpen = false;
    searchInputEl?.blur();
    if (restoreTriggerFocus && isCompactWidth) {
      await tick();
      searchTriggerEl?.focus();
    }
  }

  function handleSearchKeydown(e) {
    if (e.key === 'ArrowDown') {
      e.preventDefault();
      if (searchResults.length > 0) {
        searchOpen = true;
        searchIndex = (searchIndex + 1) % searchResults.length;
      }
    } else if (e.key === 'ArrowUp') {
      e.preventDefault();
      if (searchResults.length > 0) {
        searchOpen = true;
        searchIndex = (searchIndex - 1 + searchResults.length) % searchResults.length;
      }
    } else if (e.key === 'Enter' && searchResults.length > 0) {
      e.preventDefault();
      const picked = searchResults[searchIndex] ?? searchResults[0];
      if (picked) void jumpToSetting(picked.tab, picked.id, picked.matchTexts);
    } else if (e.key === 'Escape') {
      e.preventDefault();
      e.stopPropagation();
      if (searchQuery) {
        searchQuery = '';
      } else {
        void closeSearchPanel(true);
      }
    }
  }

  function handleCompactPanelKeydown(e) {
    if (e.key === 'Escape' && !e.ctrlKey && !e.altKey && !e.shiftKey && !e.metaKey) {
      e.preventDefault();
      e.stopPropagation();
      if (searchQuery) {
        searchQuery = '';
        searchInputEl?.focus();
      } else {
        void closeSearchPanel(true);
      }
    }
  }

  function handleWindowPointerdown(e) {
    if (!searchOpen && !compactSearchOpen) return;
    const target = /** @type {Node | null} */ (e.target);
    if (!target) return;
    if (searchLayerEl?.contains(target) || searchBoxEl?.contains(target) || searchTriggerEl?.contains(target)) {
      return;
    }
    searchOpen = false;
    compactSearchOpen = false;
  }

  function handleWindowKeydown(e) {
    if (e.defaultPrevented || isRecordingShortcut || isTestingFkey || firstRunOpen) return;
    if (typeof document !== 'undefined' && document.querySelector('[data-dialog-content]')) {
      return;
    }

    const tag = e.target?.tagName;
    const isEditable = tag === 'INPUT' || tag === 'TEXTAREA' || e.target?.isContentEditable;
    const isMac = state?.platform === 'macos';
    const primaryMod = isMac ? e.metaKey && !e.ctrlKey : e.ctrlKey && !e.metaKey;

    if (primaryMod && !e.altKey && !e.shiftKey && (e.code === 'KeyK' || e.key.toLowerCase() === 'k')) {
      e.preventDefault();
      void openSearchAndFocus();
      return;
    }

    if (primaryMod && !e.altKey && !e.shiftKey && (e.code === 'KeyZ' || e.key.toLowerCase() === 'z')) {
      if (!isEditable) {
        e.preventDefault();
        fireAndLog(client, 'settings.undo', () => client.undo());
      }
      return;
    }

    if (e.key === 'Escape' && !e.ctrlKey && !e.altKey && !e.shiftKey && !e.metaKey) {
      if (searchOpen || compactSearchOpen) {
        e.preventDefault();
        void closeSearchPanel(true);
        return;
      }
      if (activeTab === 'help' && isInHelpDetail) {
        return;
      }
      onClose?.();
    }
  }

  function handleFirstRunClose() {
    firstRunOpen = false;
    fireAndLog(client, 'settings.firstRunClosed', () => client?.run?.('firstRun.closed'));
    onFirstRunClose?.();
  }

  function handleFirstRunShortcuts() {
    firstRunOpen = false;
    fireAndLog(client, 'settings.firstRunClosed', () => client?.run?.('firstRun.closed'));
    switchTab('shortcuts');
    onFirstRunClose?.();
  }
</script>

<svelte:window onkeydown={handleWindowKeydown} onpointerdown={handleWindowPointerdown} />

{#snippet searchResultsList()}
  <div
    id="ink-search-listbox"
    class="ink-search-popover-list ink-scroll"
    role="listbox"
    aria-label={t('settings.search.resultsAria')}
  >
    {#if searchResults.length === 0}
      <p class="ink-search-empty">{t('settings.search.empty')}</p>
    {:else}
      {#each searchResults as item, idx (item.id)}
        <button
          id="ink-search-opt-{idx}"
          type="button"
          role="option"
          aria-selected={idx === searchIndex}
          class="ink-search-item ink-focus"
          data-active={idx === searchIndex ? 'true' : undefined}
          onmouseenter={() => (searchIndex = idx)}
          onclick={() => jumpToSetting(item.tab, item.id, item.matchTexts)}
        >
          <span class="ink-search-item-main">
            <span class="ink-search-item-title">{item.title}</span>
            <span class="ink-search-item-tab">{item.tabLabel}</span>
          </span>
          {#if item.combo}
            <Keycap combo={item.combo} {platform} variant="dim" />
          {/if}
        </button>
      {/each}
    {/if}
  </div>
{/snippet}

{#snippet navButton(item)}
  {@const on = activeTab === item.id}
  <button
    type="button"
    class="ink-nav ink-focus"
    aria-label={t(item.key)}
    title={isCompactWidth ? t(item.key) : undefined}
    data-tooltip={t(item.key)}
    data-active={on ? 'true' : undefined}
    aria-current={on ? 'page' : undefined}
    onmouseenter={(e) => showRailTooltip(e.currentTarget, t(item.key))}
    onfocus={(e) => showRailTooltip(e.currentTarget, t(item.key))}
    onmouseleave={hideRailTooltip}
    onblur={hideRailTooltip}
    onclick={() => {
      hideRailTooltip();
      switchTab(item.id);
    }}
  >
    <Icon name={item.icon} size={16} accent={on} inverted={on} />
    <span class="ink-nav-label">{t(item.key)}</span>
  </button>
{/snippet}

<div
  bind:this={winEl}
  role="dialog"
  aria-label={t('settings.title')}
  class="ink-settings-win {className}"
  data-text-scale={textScale}
  data-fluid={fluid ? 'true' : undefined}
  data-maximized={maximized ? 'true' : undefined}
  data-has-min={onMinimize ? 'true' : undefined}
  data-has-max={onToggleMaximize ? 'true' : undefined}
>
  <nav aria-label={t('settings.nav.aria')} class="ink-sidebar">
    <div class="ink-brand" data-tauri-drag-region="deep">
      <span class="ink-brand-icon" data-tauri-drag-region="deep">
        <AppIcon size={28} />
      </span>
      <div class="ink-brand-meta" data-tauri-drag-region="deep">
        <p class="ink-brand-name" data-tauri-drag-region="deep">{t('settings.brand')}</p>
        <p class="ink-brand-ver ink-mono" data-tauri-drag-region="deep">{state?.version ?? '2.1.10'}</p>
      </div>
    </div>

    {#if isCompactWidth}
      <button
        bind:this={searchTriggerEl}
        type="button"
        class="ink-search-trigger ink-focus"
        aria-label={t('settings.search.open')}
        aria-expanded={compactSearchOpen}
        title={t('settings.search.open')}
        data-tooltip={t('settings.search.open')}
        data-active={compactSearchOpen ? 'true' : undefined}
        onmouseenter={(e) => showRailTooltip(e.currentTarget, t('settings.search.open'))}
        onfocus={(e) => showRailTooltip(e.currentTarget, t('settings.search.open'))}
        onmouseleave={hideRailTooltip}
        onblur={hideRailTooltip}
        onclick={() => {
          hideRailTooltip();
          if (compactSearchOpen) {
            void closeSearchPanel(false);
          } else {
            void openSearchAndFocus();
          }
        }}
      >
        <Icon name="zoom" size={16} />
      </button>
    {:else}
      <div bind:this={searchBoxEl} class="ink-search-box">
        <div class="ink-search-field">
          <span class="ink-search-icon" aria-hidden="true">
            <Icon name="zoom" size={13} />
          </span>
          <input
            bind:this={searchInputEl}
            type="text"
            role="combobox"
            aria-expanded={searchOpen && searchQuery.trim().length > 0}
            aria-controls={searchOpen && searchQuery.trim().length > 0 ? 'ink-search-listbox' : undefined}
            aria-activedescendant={searchOpen && searchQuery.trim().length > 0 && searchResults[searchIndex]
              ? `ink-search-opt-${searchIndex}`
              : undefined}
            class="ink-search-input ink-focus"
            placeholder={t('settings.search.placeholder')}
            aria-label={t('settings.search.aria')}
            bind:value={searchQuery}
            onfocus={() => {
              syncPopoverPos();
              searchOpen = true;
            }}
            oninput={() => {
              syncPopoverPos();
              searchOpen = true;
              searchIndex = 0;
            }}
            onkeydown={handleSearchKeydown}
          />
          {#if searchQuery}
            <button
              type="button"
              class="ink-search-clear ink-focus"
              aria-label={t('settings.search.clear')}
              onclick={() => {
                searchQuery = '';
                searchInputEl?.focus();
              }}
            >
              <Icon name="close" size={11} />
            </button>
          {:else}
            <span class="ink-search-kbd ink-mono" aria-hidden="true">{t('settings.search.shortcut')}</span>
          {/if}
        </div>
      </div>
    {/if}

    <div class="ink-nav-section-label">{t('settings.navSection.features')}</div>
    {#each FEATURE_NAV_ITEMS as item (item.id)}
      {@render navButton(item)}
    {/each}

    <div class="ink-nav-section-label">{t('settings.navSection.common')}</div>
    {#each COMMON_NAV_ITEMS as item (item.id)}
      {@render navButton(item)}
    {/each}

    <div class="ink-nav-spacer" data-tauri-drag-region></div>
    <div class="ink-nav-divider" aria-hidden="true"></div>

    {#each footerNavItems as item (item.id)}
      {@render navButton(item)}
    {/each}
  </nav>

  {#if isCompactWidth && railTooltip}
    <div class="ink-rail-tooltip" role="tooltip" style:top={`${railTooltip.top}px`}>
      {railTooltip.text}
    </div>
  {/if}

  {#if (isCompactWidth && compactSearchOpen) || (!isCompactWidth && searchOpen && searchQuery.trim().length > 0)}
    <div bind:this={searchLayerEl} class="ink-search-layer">
      {#if isCompactWidth && compactSearchOpen}
        <div
          class="ink-compact-search-panel"
          role="dialog"
          tabindex="-1"
          aria-label={t('settings.search.aria')}
          onkeydown={handleCompactPanelKeydown}
        >
          <div class="ink-search-field">
            <span class="ink-search-icon" aria-hidden="true">
              <Icon name="zoom" size={13} />
            </span>
            <input
              bind:this={searchInputEl}
              type="text"
              role="combobox"
              aria-expanded={searchQuery.trim().length > 0}
              aria-controls={searchQuery.trim().length > 0 ? 'ink-search-listbox' : undefined}
              aria-activedescendant={searchQuery.trim().length > 0 && searchResults[searchIndex]
                ? `ink-search-opt-${searchIndex}`
                : undefined}
              class="ink-search-input ink-focus"
              placeholder={t('settings.search.placeholder')}
              aria-label={t('settings.search.aria')}
              bind:value={searchQuery}
              oninput={() => {
                searchOpen = true;
                searchIndex = 0;
              }}
              onkeydown={handleSearchKeydown}
            />
            {#if searchQuery}
              <button
                type="button"
                class="ink-search-clear ink-focus"
                aria-label={t('settings.search.clear')}
                onclick={() => {
                  searchQuery = '';
                  searchInputEl?.focus();
                }}
              >
                <Icon name="close" size={11} />
              </button>
            {:else}
              <button
                type="button"
                class="ink-search-clear ink-focus"
                aria-label={t('settings.close')}
                onclick={() => void closeSearchPanel(true)}
              >
                <Icon name="close" size={11} />
              </button>
            {/if}
          </div>
          {#if searchQuery.trim().length > 0}
            <div class="ink-compact-search-results">
              {@render searchResultsList()}
            </div>
          {/if}
        </div>
      {:else}
        <div
          class="ink-search-popover"
          style:left={`${popoverPos.left}px`}
          style:top={`${popoverPos.top}px`}
        >
          {@render searchResultsList()}
        </div>
      {/if}
    </div>
  {/if}

  <main bind:this={mainEl} class="ink-main">
    <div class="ink-win-controls">
      {#if onMinimize}
        <button
          type="button"
          aria-label={t('settings.minimize')}
          class="ink-win-btn ink-focus"
          onclick={() => onMinimize?.()}
        >
          <Icon name="window-minimize" size={15} />
        </button>
      {/if}
      {#if onToggleMaximize}
        <button
          type="button"
          aria-label={maximized ? t('settings.restore') : t('settings.maximize')}
          class="ink-win-btn ink-focus"
          onclick={() => onToggleMaximize?.()}
        >
          <Icon name={maximized ? 'window-restore' : 'window-maximize'} size={15} />
        </button>
      {/if}
      <button
        type="button"
        aria-label={t('settings.close')}
        class="ink-win-btn ink-close-btn ink-focus"
        onclick={() => onClose?.()}
      >
        <Icon name="close" size={16} />
      </button>
    </div>

    {#if state?.readonly || noticeText || windowKeyNotice || defaultsNotice}
      <div class="ink-top-banners">
        {#if state?.readonly}
          <Banner
            kind="conflict"
            message={t('settings.readonly')}
          />
        {/if}
        {#if noticeText}
          <Banner
            kind="info"
            message={noticeText}
            secondaryLabel={t('settings.close')}
            onSecondary={() => (noticesDismissed = true)}
          />
        {/if}
        {#if windowKeyNotice}
          <Banner
            kind={windowKeyNotice.conflictBlocked ? 'conflict' : 'info'}
            wrap={true}
            lead={t('banner.windowKeyNotice.lead')}
            message={t(windowKeyNotice.conflictBlocked ? 'banner.windowKeyNotice.conflictMessage' : 'banner.windowKeyNotice.message', { new: windowKeyNoticeLabel })}
            primaryLabel={windowKeyNotice.conflictBlocked ? t('banner.windowKeyNotice.settingsBtn') : t('banner.windowKeyNotice.switchBtn', { new: windowKeyNoticeLabel })}
            onPrimary={() => {
              if (windowKeyNotice.conflictBlocked) {
                switchTab('shortcuts');
              } else {
                fireAndLog(client, 'settings.windowKeyNotice.switch', () => client.run('shortcut.windowNotice.switch'));
              }
            }}
            secondaryLabel={t('banner.windowKeyNotice.keepBtn')}
            onSecondary={() => fireAndLog(client, 'settings.windowKeyNotice.keep', () => client.run('shortcut.windowNotice.keep'))}
          />
        {/if}
        {#if defaultsNotice}
          <Banner
            kind="info"
            wrap={true}
            lead={t('banner.defaultsNotice.lead')}
            message={t('banner.defaultsNotice.message', { list: defaultsNoticeList })}
            primaryLabel={t('banner.defaultsNotice.switchBtn')}
            onPrimary={() => fireAndLog(client, 'settings.defaultsNotice.switch', () => client.run('shortcut.defaultsNotice.switch'))}
            secondaryLabel={t('banner.defaultsNotice.keepBtn')}
            onSecondary={() => fireAndLog(client, 'settings.defaultsNotice.keep', () => client.run('shortcut.defaultsNotice.keep'))}
          />
        {/if}
      </div>
    {/if}

    {#if activeTab === 'capture'}
      <CapturePage {client} onShortcutRecordingChange={(v) => (isRecordingShortcut = v)} />
    {:else if !ActiveTabComp}
      <div class="ink-page" aria-busy="true"></div>
    {:else if activeTab === 'recording' || activeTab === 'draw' || activeTab === 'zoom' || activeTab === 'pin' || activeTab === 'clipboard' || activeTab === 'timer'}
      {#key activeTab}
        <ActiveTabComp {client} onShortcutRecordingChange={(v) => (isRecordingShortcut = v)} />
      {/key}
    {:else if activeTab === 'storage'}
      <ActiveTabComp {client} />
    {:else if activeTab === 'shortcuts'}
      <ActiveTabComp
        {client}
        onRecordingChange={(v) => (isRecordingShortcut = v)}
        onTestingChange={(v) => (isTestingFkey = v)}
      />
    {:else if activeTab === 'general'}
      <ActiveTabComp
        {client}
        onTestingChange={(v) => (isTestingFkey = v)}
        onNavigateTab={(tabId) => switchTab(tabId)}
      />
    {:else if activeTab === 'help'}
      <ActiveTabComp
        {client}
        initialGuideId={helpInitialGuide}
        onNavigateTab={(tabId) => switchTab(tabId)}
        onDetailChange={(inDetail) => {
          isInHelpDetail = inDetail;
          if (!inDetail) helpInitialGuide = null;
        }}
        onOpenCheckup={(target) =>
          jumpToSetting('general', target === 'reset' ? 'general.reset' : 'general.checkup')
        }
        onOpenFirstRun={() => {
          fireAndLog(client, 'settings.openWizard', () => client.run('wizard.open'));
        }}
      />
    {:else if activeTab === 'stats'}
      <ActiveTabComp {client} status={adminStatus} />
    {:else}
      <ActiveTabComp {client} />
    {/if}
  </main>
</div>

{#if firstRunOpen && FirstRunSheetComp}
  <FirstRunSheetComp
    {client}
    bind:open={firstRunOpen}
    onTestingChange={(v) => (isTestingFkey = v)}
    onClose={handleFirstRunClose}
    onChangeShortcuts={handleFirstRunShortcuts}
  />
{/if}

<style>
  .ink-settings-win {
    --ink-win-controls-reserve: 60px;
    container: settings-win / size;
    position: relative;
    width: 980px;
    height: 680px;
    max-width: 100vw;
    max-height: 100vh;
    border-radius: var(--ink-r-window);
    overflow: hidden;
    display: flex;
    background: var(--ink-window-bg);
    color: var(--ink-text);
    box-shadow: var(--ink-shadow-window);
    font-family: var(--ink-font-sans);
    font-size: var(--ink-fs-base);
  }

  .ink-settings-win[data-has-min='true'],
  .ink-settings-win[data-has-max='true'] {
    --ink-win-controls-reserve: 90px;
  }

  .ink-settings-win[data-has-min='true'][data-has-max='true'] {
    --ink-win-controls-reserve: 120px;
  }

  .ink-settings-win[data-fluid='true'] {
    width: 100%;
    height: 100%;
    max-width: none;
    max-height: none;
  }

  .ink-settings-win[data-maximized='true'] {
    border-radius: 0;
    box-shadow: none;
  }

  .ink-sidebar {
    position: relative;
    width: 224px;
    flex: none;
    box-sizing: border-box;
    padding: 16px 12px 14px;
    background: var(--ink-sidebar);
    border-right: 1px solid var(--ink-sidebar-border);
    display: flex;
    flex-direction: column;
    gap: 2px;
    z-index: 2;
  }

  .ink-brand {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 4px 10px 12px;
    user-select: none;
  }

  .ink-brand-icon {
    display: inline-flex;
    flex: none;
    pointer-events: none;
  }

  .ink-brand-meta {
    min-width: 0;
    pointer-events: none;
  }

  .ink-brand-name {
    margin: 0;
    font-family: var(--ink-font-display);
    font-size: 13px;
    font-weight: 600;
    color: var(--ink-text);
    white-space: nowrap;
  }

  .ink-brand-ver {
    display: inline-block;
    margin: 2px 0 0;
    padding: 1px 6px;
    border-radius: 5px;
    background: var(--ink-chip-bg);
    font-family: var(--ink-font-mono);
    font-size: 10px;
    font-weight: 500;
    line-height: 1.4;
    color: var(--ink-sub);
  }

  .ink-search-box {
    position: relative;
    margin: 0 2px 10px;
  }

  .ink-search-trigger {
    position: relative;
    width: 38px;
    height: 34px;
    margin: 0 0 6px;
    border: 0;
    border-radius: var(--ink-r-row);
    background: var(--ink-input-bg);
    box-shadow: inset 0 0 0 1px var(--ink-line);
    color: var(--ink-text-2);
    display: grid;
    place-items: center;
    cursor: pointer;
    flex: none;
  }

  .ink-search-trigger:hover,
  .ink-search-trigger[data-active='true'] {
    background: var(--ink-hover);
    color: var(--ink-text);
  }

  .ink-search-field {
    display: flex;
    align-items: center;
    gap: 6px;
    height: 29px;
    padding: 0 8px;
    border-radius: var(--ink-r-row);
    background: var(--ink-input-bg);
    box-shadow: inset 0 0 0 1px var(--ink-line);
  }

  .ink-search-field:focus-within {
    box-shadow: inset 0 0 0 1.5px var(--ink-accent);
  }

  .ink-search-icon {
    display: inline-flex;
    color: var(--ink-sub);
    flex: none;
  }

  .ink-search-input {
    flex: 1;
    min-width: 0;
    border: 0;
    padding: 0;
    background: transparent;
    color: var(--ink-text);
    font-family: inherit;
    font-size: 12px;
    outline: none;
  }

  .ink-search-input::placeholder {
    color: var(--ink-sub);
  }

  .ink-search-kbd {
    font-size: 10px;
    color: var(--ink-sub);
    flex: none;
    user-select: none;
  }

  .ink-search-clear {
    width: 18px;
    height: 18px;
    border: 0;
    padding: 0;
    border-radius: 50%;
    background: var(--ink-raised);
    color: var(--ink-sub);
    display: grid;
    place-items: center;
    cursor: pointer;
    flex: none;
  }

  .ink-search-clear:hover {
    color: var(--ink-text);
  }

  /* 사이드바 스크롤과 분리된 형제 검색 레이어(Short 높이에서도 팝오버 좌우 절단 방지) */
  .ink-search-layer {
    position: absolute;
    inset: 0;
    pointer-events: none;
    z-index: 40;
  }

  .ink-search-popover {
    position: absolute;
    pointer-events: auto;
    width: min(286px, calc(100cqw - 24px));
    padding: 6px;
    border-radius: var(--ink-r-popover);
    background: var(--ink-surface);
    box-shadow: var(--ink-shadow-popover);
    box-sizing: border-box;
  }

  .ink-compact-search-panel {
    position: absolute;
    left: 66px;
    top: 14px;
    width: min(310px, calc(100cqw - 80px));
    pointer-events: auto;
    padding: 8px;
    border-radius: var(--ink-r-popover);
    background: var(--ink-surface);
    box-shadow: var(--ink-shadow-popover);
    display: flex;
    flex-direction: column;
    gap: 6px;
    box-sizing: border-box;
  }

  .ink-compact-search-results {
    display: flex;
    flex-direction: column;
  }

  .ink-search-popover-list {
    max-height: min(310px, calc(100cqh - 110px));
    overflow-y: auto;
    overscroll-behavior: contain;
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  .ink-search-empty {
    margin: 0;
    padding: 12px 10px;
    font-size: 12px;
    color: var(--ink-sub);
    text-align: center;
  }

  .ink-search-item {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    width: 100%;
    padding: 7px 9px;
    border: 0;
    border-radius: var(--ink-r-row);
    background: transparent;
    color: var(--ink-text);
    font-family: inherit;
    text-align: left;
    cursor: pointer;
  }

  .ink-search-item[data-active='true'],
  .ink-search-item:hover {
    background: var(--ink-hover);
  }

  .ink-search-item-main {
    display: flex;
    flex-direction: column;
    gap: 1px;
    min-width: 0;
  }

  .ink-search-item-title {
    font-size: 12.5px;
    font-weight: 500;
    color: var(--ink-text);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .ink-search-item-tab {
    font-size: 11px;
    color: var(--ink-sub);
  }

  .ink-nav-section-label {
    padding: 8px 10px 3px;
    font-size: 11px;
    font-weight: 600;
    letter-spacing: 0.02em;
    color: var(--ink-muted);
    user-select: none;
  }

  .ink-nav {
    position: relative;
    display: flex;
    align-items: center;
    gap: 10px;
    height: 31px;
    padding: 0 10px;
    border: 0;
    border-radius: var(--ink-r-row);
    background: transparent;
    color: var(--ink-text-2);
    font-family: inherit;
    font-size: var(--ink-fs-base);
    text-align: left;
    white-space: nowrap;
    cursor: pointer;
    width: 100%;
    box-sizing: border-box;
    flex: none;
    transition:
      background-color var(--ink-t-fast) var(--ink-ease),
      color var(--ink-t-fast) var(--ink-ease);
  }

  .ink-nav:hover:not([data-active='true']) {
    background: var(--ink-hover);
    color: var(--ink-text);
  }

  .ink-nav[data-active='true'] {
    background: var(--ink-nav-on-bg);
    color: var(--ink-nav-on-text);
    font-weight: 600;
  }

  .ink-nav-label {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .ink-nav-spacer {
    flex: 1;
    min-height: 6px;
  }

  .ink-nav-divider {
    height: 1px;
    margin: 4px 8px 6px;
    background: var(--ink-line);
    flex: none;
  }

  .ink-main {
    container: settings-main / inline-size;
    position: relative;
    flex: 1;
    min-width: 0;
    min-height: 0;
    display: flex;
    flex-direction: column;
    overflow: hidden;
    box-sizing: border-box;
  }

  @keyframes ink-search-pulse {
    0% {
      background-color: color-mix(in srgb, var(--ink-accent) 26%, transparent);
      box-shadow: inset 0 0 0 1.5px var(--ink-accent);
    }
    70% {
      background-color: color-mix(in srgb, var(--ink-accent) 14%, transparent);
      box-shadow: inset 0 0 0 1.5px var(--ink-accent);
    }
    100% {
      background-color: transparent;
      box-shadow: none;
    }
  }

  :global(.ink-search-flash) {
    border-radius: var(--ink-r-row);
    animation: ink-search-pulse 1.35s ease-out;
  }

  .ink-top-banners {
    flex: none;
    display: flex;
    flex-direction: column;
    gap: 8px;
    padding: 40px var(--ink-win-controls-reserve, 96px) 0 32px;
  }

  .ink-top-banners + :global(.ink-page .ink-page-head) {
    padding-top: 12px;
  }

  :global(.ink-page) {
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
    overflow: hidden;
  }

  :global(.ink-page-head) {
    flex: none;
    width: 100%;
    max-width: calc(660px + 56px);
    margin: 0 auto;
    box-sizing: border-box;
    padding: 36px 24px 16px 32px;
  }

  :global(.ink-page-title) {
    margin: 0;
    font-family: var(--ink-font-display);
    font-size: var(--ink-fs-lg);
    font-weight: 700;
    letter-spacing: -0.025em;
    color: var(--ink-text);
    white-space: nowrap;
    user-select: none;
  }

  :global(.ink-page-body) {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    overscroll-behavior: contain;
    scrollbar-gutter: stable;
    padding: 2px 24px 28px 32px;
  }

  :global(.ink-page-inner) {
    width: 100%;
    max-width: 660px;
    margin: 0 auto;
    display: flex;
    flex-direction: column;
    gap: 12px;
  }

  :global(.ink-input) {
    height: 30px;
    padding: 0 10px;
    border-radius: var(--ink-r-btn);
    border: 1px solid var(--ink-btn-border);
    background: var(--ink-surface);
    color: var(--ink-text);
    font-family: inherit;
    font-size: var(--ink-fs-sm);
    box-sizing: border-box;
    outline: none;
  }

  :global(.ink-input:focus-visible) {
    border-color: var(--ink-accent);
  }

  .ink-win-controls {
    position: absolute;
    top: 12px;
    right: 12px;
    z-index: 5;
    display: inline-flex;
    align-items: center;
    gap: 4px;
  }

  .ink-win-btn {
    width: 26px;
    height: 26px;
    border: 0;
    border-radius: var(--ink-close-r);
    background: var(--ink-close-bg);
    color: var(--ink-text-2);
    display: grid;
    place-items: center;
    cursor: pointer;
  }

  .ink-win-btn:hover {
    background: var(--ink-hover);
    color: var(--ink-text);
  }

  .ink-rail-tooltip {
    position: absolute;
    left: 66px;
    transform: translateY(-50%);
    padding: 4px 8px;
    border-radius: var(--ink-r-row);
    background: var(--ink-tip-bg);
    color: var(--ink-tip-fg);
    box-shadow: var(--ink-tip-shadow);
    font-size: 11.5px;
    font-weight: 500;
    white-space: nowrap;
    pointer-events: none;
    z-index: 40;
  }

  /* ── 반응형 5구간: Compact(<700) · Medium(700~879) · Standard(880~1119) · Wide(≥1120) · Short(H<520) ── */
  @container settings-win (width < 700px) {
    .ink-sidebar {
      width: 58px;
      padding: 12px 6px;
      align-items: center;
      gap: 3px;
    }

    .ink-brand {
      padding: 2px 0 8px;
      justify-content: center;
    }

    .ink-brand-meta,
    .ink-nav-section-label {
      display: none;
    }

    .ink-nav {
      width: 38px;
      height: 32px;
      padding: 0;
      justify-content: center;
    }

    .ink-nav-label {
      display: none;
    }

    .ink-nav-divider {
      width: 24px;
      margin: 4px 0;
    }

    .ink-top-banners {
      padding: 40px var(--ink-win-controls-reserve, 96px) 0 18px;
    }

    :global(.ink-page-head) {
      max-width: calc(660px + 32px);
      padding: 40px 14px 10px 18px;
    }

    :global(.ink-page-body) {
      padding: 2px 14px 20px 18px;
    }
  }

  @container settings-win (width >= 700px) and (width < 880px) {
    .ink-sidebar {
      width: 204px;
      padding: 14px 10px;
    }

    .ink-brand {
      padding: 2px 6px 10px;
    }

    .ink-search-kbd {
      display: none;
    }
  }

  @container settings-win (width >= 1120px) {
    .ink-sidebar {
      width: clamp(224px, 18cqw, 248px);
    }
  }

  @container settings-win (height < 520px) {
    .ink-sidebar {
      padding-top: 10px;
      padding-bottom: 10px;
      overflow-y: auto;
      overscroll-behavior: contain;
    }

    .ink-brand {
      padding-bottom: 6px;
    }

    .ink-search-box {
      margin-bottom: 6px;
    }

    :global(.ink-page-head) {
      padding-top: 40px;
      padding-bottom: 8px;
    }

    .ink-search-popover-list {
      max-height: min(310px, calc(100cqh - 92px));
    }
  }
</style>
