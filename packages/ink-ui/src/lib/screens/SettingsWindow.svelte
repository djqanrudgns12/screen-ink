<script>
  import { withSlotLabels } from '../models/shortcutLabels.js';
  import { tick } from 'svelte';
  import AppIcon from '../icons/AppIcon.svelte';
  import Icon from '../icons/Icon.svelte';
  import Keycap from '../components/Keycap.svelte';
  import Banner from '../components/Banner.svelte';
  import SectionLabel from '../components/SectionLabel.svelte';
  import Group from '../components/Group.svelte';
  import Row from '../components/Row.svelte';
  import MakerCredit from '../components/MakerCredit.svelte';
  import ShortcutsPage from './ShortcutsPage.svelte';
  import CapturePage from './CapturePage.svelte';
  import DrawZoomPage from './DrawZoomPage.svelte';
  import GeneralPage from './GeneralPage.svelte';
  import HelpPage from './HelpPage.svelte';
  import FirstRunSheet from './FirstRunSheet.svelte';
  import { searchSettings } from '../models/settingsSearch.js';
  import { syncLang, t } from '../i18n/index.svelte.js';

  /**
   * 설정 창(S02~S05 + 사용 설명서 + 설정 찾기, 기본 900×600 · 가변 fluid 지원) + S06 첫 실행 카드.
   * 설정 창 안 Ctrl+Z(맥 Cmd+Z) = client.undo(), Ctrl+K(맥 Cmd+K) = 설정 찾기.
   * @type {{
   *   client: import('@screen-ink/client').InkClient,
   *   initialTab?: 'shortcuts' | 'capture' | 'draw' | 'general' | 'help' | 'info',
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
    initialTab = 'shortcuts',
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

  const NAV_ITEMS = [
    { id: 'shortcuts', key: 'settings.tab.shortcuts', icon: 'shortcuts' },
    { id: 'capture', key: 'settings.tab.capture', icon: 'region' },
    { id: 'draw', key: 'settings.tab.draw', icon: 'draw' },
    { id: 'general', key: 'settings.tab.general', icon: 'settings' },
    { id: 'help', key: 'settings.tab.help', icon: 'help-circle' },
  ];

  let activeTab = $state('shortcuts');
  let state = $state(null);
  let isRecordingShortcut = $state(false);
  let isTestingFkey = $state(false);
  let firstRunOpen = $state(false);
  let lastFirstRunNonce = 0;
  let noticesDismissed = $state(false);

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
    updateWidth();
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
    void client?.shortcutCapture?.(on);
  });
  $effect(() => () => {
    void client?.shortcutCapture?.(false);
    if (flashTimer) clearTimeout(flashTimer);
  });

  $effect(() => {
    activeTab = initialTab;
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
    let alive = true;
    client.getState().then((s) => {
      if (alive) {
        state = s;
        syncLang(s);
      }
    });
    const off = client.subscribe((e) => {
      if (e.type === 'state') {
        state = e.state;
        syncLang(e.state);
      }
    });
    return () => {
      alive = false;
      off();
    };
  });

  let platform = $derived(state?.platform ?? 'windows');
  let lang = $derived(state?.settings?.['general.lang'] ?? 'ko');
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
    if (searchIndex >= searchResults.length) {
      searchIndex = 0;
    }
  });

  let noticeText = $derived(
    !noticesDismissed && Array.isArray(state?.notices) && state.notices.length > 0
      ? state.notices.join(' · ')
      : '',
  );

  function switchTab(tabId) {
    activeTab = tabId;
    isRecordingShortcut = false;
    isTestingFkey = false;
    if (tabId !== 'help') helpInitialGuide = null;
  }

  async function jumpToSetting(tabId, settingId, matchTexts = []) {
    switchTab(tabId);
    searchOpen = false;
    compactSearchOpen = false;
    if (settingId?.startsWith('help:')) {
      helpInitialGuide = settingId.slice('help:'.length);
    }

    await tick();
    if (!mainEl) return;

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
        client.undo();
      }
      return;
    }

    if (e.key === 'Escape' && !e.ctrlKey && !e.altKey && !e.shiftKey && !e.metaKey) {
      if (searchOpen || compactSearchOpen) {
        e.preventDefault();
        void closeSearchPanel(true);
        return;
      }
      onClose?.();
    }
  }

  function handleFirstRunClose() {
    firstRunOpen = false;
    onFirstRunClose?.();
  }

  function handleFirstRunShortcuts() {
    firstRunOpen = false;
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

<div
  bind:this={winEl}
  role="dialog"
  aria-label={t('settings.title')}
  class="ink-settings-win {className}"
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
        <p class="ink-brand-ver ink-mono" data-tauri-drag-region="deep">{state?.version ?? '1.0.0'}</p>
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
            aria-controls="ink-search-listbox"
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

    {#each NAV_ITEMS as item (item.id)}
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
    {/each}

    <div class="ink-nav-spacer" data-tauri-drag-region></div>

    <button
      type="button"
      class="ink-nav ink-focus"
      aria-label={t('settings.tab.info')}
      title={isCompactWidth ? t('settings.tab.info') : undefined}
      data-tooltip={t('settings.tab.info')}
      data-active={activeTab === 'info' ? 'true' : undefined}
      aria-current={activeTab === 'info' ? 'page' : undefined}
      onmouseenter={(e) => showRailTooltip(e.currentTarget, t('settings.tab.info'))}
      onfocus={(e) => showRailTooltip(e.currentTarget, t('settings.tab.info'))}
      onmouseleave={hideRailTooltip}
      onblur={hideRailTooltip}
      onclick={() => {
        hideRailTooltip();
        switchTab('info');
      }}
    >
      <Icon name="info" size={16} accent={false} inverted={activeTab === 'info'} />
      <span class="ink-nav-label">{t('settings.tab.info')}</span>
    </button>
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
              aria-controls="ink-search-listbox"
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

    {#if state?.readonly || noticeText}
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
      </div>
    {/if}

    {#if activeTab === 'shortcuts'}
      <ShortcutsPage
        {client}
        onRecordingChange={(v) => (isRecordingShortcut = v)}
        onTestingChange={(v) => (isTestingFkey = v)}
      />
    {:else if activeTab === 'capture'}
      <CapturePage {client} />
    {:else if activeTab === 'draw'}
      <DrawZoomPage {client} />
    {:else if activeTab === 'general'}
      <GeneralPage
        {client}
        onTestingChange={(v) => (isTestingFkey = v)}
        onNavigateTab={(tabId) => switchTab(tabId)}
        onOpenFirstRun={() => {
          firstRunOpen = true;
          void client.run('firstRun.open');
        }}
      />
    {:else if activeTab === 'help'}
      <HelpPage
        {client}
        initialGuideId={helpInitialGuide}
        onNavigateTab={(tabId) => switchTab(tabId)}
        onOpenCheckup={(target) =>
          jumpToSetting('general', target === 'reset' ? 'general.reset' : 'general.checkup')
        }
      />
    {:else}
      <div class="ink-info-page">
        <header class="ink-info-head" data-tauri-drag-region>
          <h1 class="ink-info-title" data-tauri-drag-region>{t('settings.info.title')}</h1>
        </header>
        <div class="ink-info-body ink-scroll">
          <div class="ink-info-inner">
            <section data-setting-id="info.about">
              <SectionLabel title={t('settings.info.appSection')} />
              <Group>
                <Row label={t('settings.info.version')} sub={state?.version ?? '1.0.0'} subMono={true} />
                <Row label={t('settings.info.maker')} sub={t('settings.info.makerName')} />
                <Row label={t('settings.info.license')} sub="MIT" />
                <Row label={t('about.opensource.fontsLabel')} sub={t('about.opensource.fontsSub')} stackOnNarrow={true} />
                <Row label={t('about.opensource.iconsLabel')} sub={t('about.opensource.iconsSub')} stackOnNarrow={true} />
                <Row label={t('about.opensource.libsLabel')} sub={t('about.opensource.libsSub')} stackOnNarrow={true} />
              </Group>
            </section>
            <section>
              <SectionLabel title={t('about.privacy.section')} />
              <Group>
                <Row label={t('about.privacy.label')} sub={t('about.privacy.sub')} stackOnNarrow={true} />
              </Group>
            </section>
            <footer class="ink-info-credit">
              <p class="ink-info-credit-app">{t('settings.brand')} · v{state?.version ?? '1.0.0'}</p>
              <MakerCredit />
            </footer>
          </div>
        </div>
      </div>
    {/if}
  </main>
</div>

{#if firstRunOpen}
  <FirstRunSheet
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
    width: 900px;
    height: 600px;
    max-width: 100vw;
    max-height: 100vh;
    border-radius: var(--ink-r-window);
    overflow: hidden;
    display: flex;
    background: var(--ink-window-bg);
    color: var(--ink-text);
    box-shadow: var(--ink-shadow-window);
    font-family: var(--ink-font-sans);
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
    width: 196px;
    flex: none;
    box-sizing: border-box;
    padding: 16px 10px;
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
  }

  .ink-brand-meta {
    min-width: 0;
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
    margin: 0;
    font-size: 10.5px;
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
    font-size: 13px;
    text-align: left;
    white-space: nowrap;
    cursor: pointer;
    width: 100%;
    box-sizing: border-box;
    flex: none;
  }

  .ink-nav:hover:not([data-active='true']) {
    background: var(--ink-hover);
    color: var(--ink-text);
  }

  .ink-nav[data-active='true'] {
    background: var(--ink-nav-on-bg);
    color: var(--ink-nav-on-text);
    font-weight: 500;
  }

  .ink-nav-label {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .ink-nav-spacer {
    flex: 1;
    min-height: 8px;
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
    padding: 14px var(--ink-win-controls-reserve, 60px) 0 26px;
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

  .ink-info-page {
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
    overflow: hidden;
  }

  .ink-info-head {
    flex: none;
    padding: 18px var(--ink-win-controls-reserve, 60px) 12px 26px;
  }

  .ink-info-title {
    margin: 0;
    font-family: var(--ink-font-display);
    font-size: 19px;
    font-weight: 600;
    color: var(--ink-text);
    white-space: nowrap;
    user-select: none;
  }

  .ink-info-body {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    overscroll-behavior: contain;
    scrollbar-gutter: stable;
    padding: 2px 20px 22px 26px;
    display: flex;
    flex-direction: column;
  }

  .ink-info-inner {
    width: 100%;
    max-width: 880px;
    min-height: 100%;
    display: flex;
    flex-direction: column;
    gap: 14px;
  }

  .ink-info-credit {
    margin-top: auto;
    padding-top: 12px;
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  .ink-info-credit-app {
    margin: 0;
    font-size: 11px;
    line-height: 16px;
    color: var(--ink-sub);
    user-select: none;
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

  /* ── 반응형 5구간: Compact(<700) · Medium(700~859) · Standard(860~1119) · Wide(≥1120) · Short(H<520) ── */
  @container settings-win (width < 700px) {
    .ink-sidebar {
      width: 58px;
      padding: 12px 6px;
      align-items: center;
      gap: 4px;
    }

    .ink-brand {
      padding: 2px 0 8px;
      justify-content: center;
    }

    .ink-brand-meta {
      display: none;
    }

    .ink-nav {
      width: 38px;
      height: 36px;
      padding: 0;
      justify-content: center;
    }

    .ink-nav-label {
      display: none;
    }

    .ink-top-banners {
      padding: 12px var(--ink-win-controls-reserve, 60px) 0 16px;
    }

    .ink-info-head {
      padding: 14px var(--ink-win-controls-reserve, 60px) 10px 16px;
    }

    .ink-info-body {
      padding: 2px 12px 18px 16px;
    }
  }

  @container settings-win (width >= 700px) and (width < 860px) {
    .ink-sidebar {
      width: 164px;
      padding: 14px 8px;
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
      width: clamp(196px, 18cqw, 232px);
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

    .ink-info-head {
      padding-top: 12px;
      padding-bottom: 8px;
    }

    .ink-search-popover-list {
      max-height: min(310px, calc(100cqh - 92px));
    }
  }
</style>
