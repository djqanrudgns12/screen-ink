<script>
  import { Dialog } from 'bits-ui';
  import { onDestroy, onMount, tick, untrack } from 'svelte';
  import Banner from '../components/Banner.svelte';
  import Group from '../components/Group.svelte';
  import PageHeader from '../components/PageHeader.svelte';
  import Row from '../components/Row.svelte';
  import SectionLabel from '../components/SectionLabel.svelte';
  import Segmented from '../components/Segmented.svelte';
  import Sheet from '../components/Sheet.svelte';
  import Switch from '../components/Switch.svelte';
  import VaultCard from '../components/VaultCard.svelte';
  import VaultContextMenu from '../components/VaultContextMenu.svelte';
  import VaultHoverPreview from '../components/VaultHoverPreview.svelte';
  import VaultPreviewModal from '../components/VaultPreviewModal.svelte';
  import Icon from '../icons/Icon.svelte';
  import { t } from '../i18n/index.svelte.js';
  import { createOptimisticSettingUpdater, fireAndLog, logUiError } from '../models/safeCall.js';
  import {
    ALLOWED_MAX_ITEMS,
    filterVaultEntries,
    formatVaultBytes,
    paginateEntries,
  } from '../models/vault.js';

  /**
   * 설정 › 클립보드 보관함 페이지 (PRD v2.0 Studio Craft — 3×3 1px 헤어라인 콘택트 시트 · 페이지 슬라이드 · 전체 보기 시트).
   * @type {{ client: any, onShortcutRecordingChange?: (recording: boolean) => void }}
   */
  let { client, onShortcutRecordingChange = undefined } = $props();

  const GRID_PAGE_SIZE = 9;

  let settings = $state(/** @type {Record<string, any>} */ ({}));
  let readonly = $state(false);
  let scrolled = $state(false);
  let actionError = $state('');

  /** @type {import('@screen-ink/client').VaultSnapshot | null} */
  let vault = $state(null);
  let filterKind = $state(/** @type {'all'|'pinned'|'text'|'image'|'color'} */ ('all'));
  let searchQuery = $state('');
  let page = $state(0);

  let copiedId = $state('');
  let copiedTimer = /** @type {ReturnType<typeof setTimeout> | null} */ (null);

  let allModalOpen = $state(false);
  let clearSheetOpen = $state(false);
  let clearIncludePinned = $state(false);

  let addingApp = $state(false);
  let appInput = $state('');

  /** @type {{ x: number, y: number, entry: any } | null} */
  let ctxMenu = $state(null);

  /** @type {{ entry: any, anchorRect: { left: number, top: number, bottom: number, width: number, height: number } } | null} */
  let hoverPreview = $state(null);
  let hoverEnterTimer = /** @type {ReturnType<typeof setTimeout> | null} */ (null);
  let hoverLeaveTimer = /** @type {ReturnType<typeof setTimeout> | null} */ (null);
  let previewEntryId = $state(/** @type {string | null} */ (null));
  let lastPreviewFocusId = $state(/** @type {string | null} */ (null));
  /** @type {HTMLElement | null} */
  let pageEl = $state(null);

  const settingUpdater = createOptimisticSettingUpdater({
    getClient: () => client,
    labelPrefix: 'clipboard',
    getSettings: () => settings,
    setSettings: (next) => {
      settings = next;
    },
    isReadonly: () => readonly,
    getFallbackMessage: () => t('error.store.saveFailed'),
    onError: (msg) => {
      actionError = msg;
    },
    onClearError: () => {
      actionError = '';
    },
    beforeRollback: () => tick(),
  });

  onDestroy(() => {
    settingUpdater.dispose();
    if (copiedTimer) clearTimeout(copiedTimer);
    clearHoverTimers();
  });

  onMount(() => {
    const handleWindowKeydown = (/** @type {KeyboardEvent} */ e) => {
      if (e.isComposing || e.keyCode === 229) return;
      if (e.key === 'Escape' && hoverPreview && !ctxMenu && !previewEntryId) {
        e.preventDefault();
        e.stopPropagation();
        e.stopImmediatePropagation();
        dismissHoverPreview();
      }
    };
    const handleAnyScroll = () => {
      dismissHoverPreview();
    };
    window.addEventListener('keydown', handleWindowKeydown, { capture: true });
    document.addEventListener('scroll', handleAnyScroll, { capture: true });
    return () => {
      window.removeEventListener('keydown', handleWindowKeydown, { capture: true });
      document.removeEventListener('scroll', handleAnyScroll, { capture: true });
    };
  });

  $effect(() => {
    const c = client;
    let alive = true;
    c.getState()
      .then((s) => {
        if (!alive || !s) return;
        settingUpdater.markSynced();
        settings = s.settings ?? {};
        readonly = Boolean(s.readonly);
      })
      .catch((err) => logUiError(c, 'clipboard.getState', err));
    c.vaultList?.()
      .then((snap) => {
        if (!alive || !snap) return;
        vault = snap;
      })
      .catch((err) => logUiError(c, 'clipboard.vaultList', err));

    const unsub = c.subscribe((e) => {
      if (!alive) return;
      if (e.type === 'state' && e.state) {
        settingUpdater.markSynced();
        settings = e.state.settings ?? settings;
        readonly = Boolean(e.state.readonly);
      } else if (e.type === 'vault' && e.vault) {
        vault = e.vault;
      }
    });
    return () => {
      alive = false;
      unsub?.();
    };
  });

  function setSetting(path, value) {
    void settingUpdater.set(path, value);
  }

  let enabled = $derived(Boolean(settings['clipboard.enabled'] ?? true));
  let maxItems = $derived(Number(settings['clipboard.maxItems'] ?? 20));
  let retention = $derived(String(settings['clipboard.retention'] ?? 'session'));
  let autoPaste = $derived(Boolean(settings['clipboard.autoPaste'] ?? false));
  let ignoreConcealed = $derived(Boolean(settings['clipboard.ignoreConcealed'] ?? true));
  let clearOsOnPurge = $derived(Boolean(settings['clipboard.clearOsOnPurge'] ?? false));
  let excludedApps = $derived(Array.isArray(settings['clipboard.excludedApps']) ? settings['clipboard.excludedApps'] : []);

  let entries = $derived(vault?.entries ?? []);
  let pinnedCount = $derived(vault?.pinnedCount ?? entries.filter((e) => e.pinned).length);
  let unpinnedCount = $derived(Math.max(0, entries.length - pinnedCount));
  let recentCountTag = $derived(
    pinnedCount > 0
      ? t('clipboard.headerCountWithPinned', {
          unpinned: unpinnedCount,
          max: maxItems,
          pinned: pinnedCount,
          bytes: formatVaultBytes(vault?.totalBytes ?? 0),
        })
      : `${unpinnedCount} / ${maxItems} · ${formatVaultBytes(vault?.totalBytes ?? 0)}`,
  );
  let filteredEntries = $derived(filterVaultEntries(entries, { kind: filterKind, query: searchQuery }));
  let paged = $derived(paginateEntries(filteredEntries, page, GRID_PAGE_SIZE));
  let previewList = $derived(filteredEntries);
  let previewIndex = $derived(previewEntryId ? previewList.findIndex((e) => e.id === previewEntryId) : -1);
  let previewEntry = $derived(previewIndex >= 0 ? previewList[previewIndex] : null);

  $effect(() => {
    if (paged.page !== page) page = paged.page;
  });

  let prevHoverDeps = { page: 0, filterKind: 'all', searchQuery: '', allModalOpen: false };
  $effect(() => {
    const cur = { page, filterKind, searchQuery, allModalOpen };
    const changed =
      cur.page !== prevHoverDeps.page
      || cur.filterKind !== prevHoverDeps.filterKind
      || cur.searchQuery !== prevHoverDeps.searchQuery
      || cur.allModalOpen !== prevHoverDeps.allModalOpen;
    prevHoverDeps = cur;

    const liveIds = new Set(filteredEntries.map((e) => e.id));
    const activeId = untrack(() => hoverPreview?.entry?.id ?? null);
    if (changed || (activeId && !liveIds.has(activeId))) {
      dismissHoverPreview();
    }
  });

  $effect(() => {
    if (previewEntryId && !previewEntry) {
      previewEntryId = null;
    }
  });

  let gridCells = $derived.by(() => {
    const slots = /** @type {Array<any>} */ ([...paged.items]);
    while (slots.length < GRID_PAGE_SIZE) slots.push(null);
    return slots;
  });

  let pauseStateValue = $derived.by(() => {
    if (vault?.pauseIndefinite) return 'indefinite';
    if (vault?.paused) return '15m';
    return 'resume';
  });

  let pauseMinutesLeft = $derived.by(() => {
    if (!vault?.paused || !vault?.pausedUntil) return 15;
    return Math.max(1, Math.ceil((vault.pausedUntil - Date.now()) / 60_000));
  });

  const FILTER_OPTIONS = [
    { id: 'all', key: 'clipboard.filter.all' },
    { id: 'pinned', key: 'clipboard.filter.pinned' },
    { id: 'text', key: 'clipboard.filter.text' },
    { id: 'image', key: 'clipboard.filter.image' },
    { id: 'color', key: 'clipboard.filter.color' },
  ];

  async function copyEntry(entry) {
    if (!entry) return;
    ctxMenu = null;
    try {
      const res = await client?.vaultCopy?.(entry.id, false);
      if (res?.ok !== false) {
        copiedId = entry.id;
        if (copiedTimer) clearTimeout(copiedTimer);
        copiedTimer = setTimeout(() => {
          copiedId = '';
          copiedTimer = null;
        }, 850);
      }
    } catch (err) {
      actionError = t('error.store.saveFailed');
      logUiError(client, 'clipboard.vaultCopy', err);
    }
  }

  async function togglePin(entry) {
    if (!entry) return;
    ctxMenu = null;
    try {
      const next = await client?.vaultTogglePin?.(entry.id);
      if (next) vault = next;
    } catch (err) {
      logUiError(client, 'clipboard.vaultTogglePin', err);
    }
  }

  function clearHoverTimers() {
    if (hoverEnterTimer) {
      clearTimeout(hoverEnterTimer);
      hoverEnterTimer = null;
    }
    if (hoverLeaveTimer) {
      clearTimeout(hoverLeaveTimer);
      hoverLeaveTimer = null;
    }
  }

  function dismissHoverPreview() {
    clearHoverTimers();
    hoverPreview = null;
  }

  function handlePreviewEnter(entry, el) {
    if (!entry || !el || ctxMenu || previewEntryId) return;
    clearHoverTimers();
    const r = el.getBoundingClientRect();
    const anchorRect = {
      left: r.left,
      top: r.top,
      bottom: r.bottom,
      width: r.width || 26,
      height: r.height || 26,
    };
    hoverEnterTimer = setTimeout(() => {
      hoverEnterTimer = null;
      if (ctxMenu || previewEntryId) return;
      hoverPreview = { entry, anchorRect };
    }, 160);
  }

  function handlePreviewLeave() {
    if (hoverEnterTimer) {
      clearTimeout(hoverEnterTimer);
      hoverEnterTimer = null;
    }
    if (hoverLeaveTimer) clearTimeout(hoverLeaveTimer);
    hoverLeaveTimer = setTimeout(() => {
      hoverLeaveTimer = null;
      hoverPreview = null;
    }, 120);
  }

  function openPreviewModal(entry) {
    if (!entry) return;
    dismissHoverPreview();
    ctxMenu = null;
    previewEntryId = entry.id;
    lastPreviewFocusId = entry.id;
  }

  function closePreviewModal() {
    previewEntryId = null;
  }

  function restorePreviewCardFocus() {
    const targetId = lastPreviewFocusId;
    lastPreviewFocusId = null;
    if (!targetId) return;
    void tick().then(() => {
      const scope = allModalOpen ? document : (pageEl ?? document);
      const cards = Array.from(scope.querySelectorAll('[data-entry-id]'));
      const card = cards.find((el) => el.getAttribute('data-entry-id') === targetId) ?? cards[0];
      const mainBtn = /** @type {HTMLElement | null} */ (card?.querySelector('.vault-cell-main') ?? null);
      mainBtn?.focus();
    });
  }

  function stepPreview(delta) {
    if (previewIndex < 0) return;
    const next = previewList[previewIndex + delta];
    if (!next) return;
    previewEntryId = next.id;
    lastPreviewFocusId = next.id;
  }

  async function copyTextFromPreview(text, label, entry) {
    if (!text || !entry) return;
    try {
      await client?.vaultAction?.(entry.id, `copyText:${text}`);
    } catch (err) {
      logUiError(client, `clipboard.copyColor:${label}`, err);
    }
  }

  async function deleteEntry(entry) {
    if (!entry) return;
    dismissHoverPreview();
    ctxMenu = null;
    const wasPreviewOpen = previewEntryId === entry.id;
    let nextPreviewId = null;
    if (wasPreviewOpen) {
      const idx = previewList.findIndex((e) => e.id === entry.id);
      if (idx >= 0) {
        const fallback = previewList[idx + 1] ?? previewList[idx - 1] ?? null;
        nextPreviewId = fallback?.id ?? null;
      }
      if (nextPreviewId) {
        lastPreviewFocusId = nextPreviewId;
      }
    }
    try {
      const next = await client?.vaultDelete?.(entry.id);
      if (next) vault = next;
      if (wasPreviewOpen) {
        if (nextPreviewId && (vault?.entries ?? []).some((e) => e.id === nextPreviewId)) {
          previewEntryId = nextPreviewId;
        } else {
          previewEntryId = null;
        }
      }
    } catch (err) {
      logUiError(client, 'clipboard.vaultDelete', err);
    }
  }

  async function runContextAction(action, targetOverride = undefined) {
    const target = targetOverride ?? ctxMenu?.entry;
    if (!targetOverride) ctxMenu = null;
    if (!target) return;
    if (action === 'preview') {
      openPreviewModal(target);
      return;
    }
    if (action === 'copy') {
      await copyEntry(target);
      return;
    }
    if (action === 'pinToggle') {
      await togglePin(target);
      return;
    }
    if (action === 'delete') {
      await deleteEntry(target);
      return;
    }
    try {
      await client?.vaultAction?.(target.id, action);
    } catch (err) {
      logUiError(client, `clipboard.vaultAction:${action}`, err);
    }
  }

  function openContextMenu(e, entry) {
    if (!entry) return;
    e.preventDefault();
    e.stopPropagation();
    dismissHoverPreview();
    ctxMenu = { x: e.clientX, y: e.clientY, entry };
  }

  function handleClearConfirm() {
    fireAndLog(client, 'clipboard.vaultClear', async () => {
      const next = await client?.vaultClear?.(clearIncludePinned);
      if (next) vault = next;
      clearIncludePinned = false;
    });
  }

  function addExcludedApp() {
    const raw = appInput.trim();
    addingApp = false;
    appInput = '';
    if (!raw || readonly) return;
    if (!excludedApps.some((a) => String(a).toLowerCase() === raw.toLowerCase())) {
      setSetting('clipboard.excludedApps', [...excludedApps, raw]);
    }
  }

  function removeExcludedApp(target) {
    if (readonly) return;
    setSetting(
      'clipboard.excludedApps',
      excludedApps.filter((a) => String(a).toLowerCase() !== String(target).toLowerCase()),
    );
  }

  function handleWheelSlide(e) {
    dismissHoverPreview();
    if (paged.totalPages <= 1) return;
    if (e.shiftKey || Math.abs(e.deltaX) > Math.abs(e.deltaY) + 4) {
      const delta = Math.abs(e.deltaX) > Math.abs(e.deltaY) ? e.deltaX : e.deltaY;
      if (delta > 16) {
        e.preventDefault();
        page = Math.min(paged.totalPages - 1, page + 1);
      } else if (delta < -16) {
        e.preventDefault();
        page = Math.max(0, page - 1);
      }
    }
  }
</script>

<div class="ink-page" bind:this={pageEl}>
  <PageHeader
    icon="clipboard"
    title={t('settings.tab.clipboard')}
    subtitle={t('clipboard.enabled.sub')}
    {client}
    shortcutIds={['clipboardVault']}
    {onShortcutRecordingChange}
    {scrolled}
  />

  <div class="ink-page-body ink-scroll" onscroll={(e) => { scrolled = e.currentTarget.scrollTop > 4; dismissHoverPreview(); }}>
    <div class="ink-page-inner">
      {#if actionError}
        <Banner
          kind="problem"
          message={actionError}
          secondaryLabel={t('settings.close')}
          onSecondary={() => { actionError = ''; }}
        />
      {/if}

      {#if vault?.storageDegraded}
        <Banner kind="conflict" wrap={true} message={t('clipboard.storageDegraded')} />
      {/if}

      {#if vault?.accessDenied}
        <Banner
          kind="problem"
          lead="{t('clipboard.perm.deniedTitle')} · "
          message={t('clipboard.perm.deniedDesc')}
          primaryLabel={t('clipboard.paused.resume')}
          onPrimary={() => fireAndLog(client, 'clipboard.resumeDenied', async () => {
            const next = await client?.vaultPause?.('resume');
            if (next) vault = next;
          })}
        />
      {:else if vault?.paused}
        <Banner
          kind="conflict"
          message={vault.pauseIndefinite
            ? t('clipboard.paused.indefinite')
            : t('clipboard.paused.timed', { min: pauseMinutesLeft })}
          primaryLabel={t('clipboard.paused.resume')}
          onPrimary={() => fireAndLog(client, 'clipboard.resumePause', async () => {
            const next = await client?.vaultPause?.('resume');
            if (next) vault = next;
          })}
        />
      {:else if !enabled}
        <Banner kind="info" message={t('clipboard.disabledBanner')} />
      {/if}

      <SectionLabel
        class="vault-recent-head"
        icon="history"
        title={t('clipboard.section.recent')}
        tag={recentCountTag}
      >
        {#snippet right()}
          <button
            type="button"
            class="vault-dir-panel ink-focus"
            title={t('clipboard.openStorageDirTip')}
            aria-label={t('clipboard.openStorageDirTip')}
            disabled={readonly}
            onclick={() => fireAndLog(client, 'clipboard.openDir', () => client?.vaultAction?.('', 'openDir'))}
          >
            <span class="vault-dir-badge" aria-hidden="true">
              <Icon name="folder-open" size={12} />
            </span>
            <span class="vault-dir-label">{t('clipboard.openStorageDir')}</span>
            <span class="vault-dir-ext" aria-hidden="true">
              <Icon name="external-link" size={11} />
            </span>
          </button>
        {/snippet}
      </SectionLabel>

      <Group>
        <div class="vault-toolbar">
          <div class="vault-filters" role="tablist" aria-label={t('clipboard.section.recent')}>
            {#each FILTER_OPTIONS as f (f.id)}
              <button
                type="button"
                role="tab"
                aria-selected={filterKind === f.id}
                class="vault-filter-btn ink-focus"
                class:is-active={filterKind === f.id}
                onclick={() => {
                  filterKind = /** @type {any} */ (f.id);
                  page = 0;
                }}
              >
                {t(f.key)}
              </button>
            {/each}
          </div>

          <div class="vault-toolbar-right">
            <div class="vault-search-box">
              <span class="vault-search-ico" aria-hidden="true">
                <Icon name="zoom" size={12} />
              </span>
              <input
                type="text"
                class="vault-search-input ink-focus"
                placeholder={t('clipboard.search.placeholder')}
                aria-label={t('clipboard.search.placeholder')}
                bind:value={searchQuery}
                oninput={() => { page = 0; }}
              />
              {#if searchQuery.trim()}
                <span class="vault-match-chip ink-mono">
                  {t('clipboard.search.count', { n: filteredEntries.length })}
                </span>
                <button
                  type="button"
                  class="vault-clear-x ink-focus"
                  aria-label={t('clipboard.search.clear')}
                  onclick={() => { searchQuery = ''; page = 0; }}
                >
                  <Icon name="close" size={10} />
                </button>
              {/if}
            </div>

            <button
              type="button"
              class="ink-btn ink-focus vault-clear-all-btn"
              disabled={entries.length === 0 || readonly}
              onclick={() => { clearIncludePinned = false; clearSheetOpen = true; }}
            >
              {t('clipboard.clearAll')}
            </button>
          </div>
        </div>

        {#if filteredEntries.length === 0}
          <div class="vault-empty">
            <span class="vault-empty-ico" aria-hidden="true">
              <Icon name="clipboard" size={20} />
            </span>
            <p class="vault-empty-title">
              {entries.length === 0 ? t('clipboard.empty.title') : t('clipboard.empty.filtered')}
            </p>
            <p class="vault-empty-desc">{t('clipboard.empty.desc')}</p>
          </div>
        {:else}
          <div class="vault-grid-3x3" onwheel={handleWheelSlide}>
            {#each gridCells as entry, idx (entry ? entry.id : `empty-${idx}`)}
              {#if entry}
                <VaultCard
                  {entry}
                  variant="grid"
                  copied={copiedId === entry.id}
                  {searchQuery}
                  showPreviewAction={true}
                  onCopy={copyEntry}
                  onContextMenu={openContextMenu}
                  onTogglePin={togglePin}
                  onDelete={deleteEntry}
                  onPreviewClick={openPreviewModal}
                  onPreviewEnter={handlePreviewEnter}
                  onPreviewLeave={handlePreviewLeave}
                />
              {:else}
                <div class="vault-cell is-placeholder" aria-hidden="true"></div>
              {/if}
            {/each}
          </div>

          <div class="vault-pager-bar">
            <span class="vault-pager-range ink-mono">
              {t('clipboard.pager.range', { start: paged.start, end: paged.end, total: paged.total })}
            </span>

            {#if paged.totalPages > 1}
              <div class="vault-dots">
                {#each Array.from({ length: paged.totalPages }, (_, i) => i) as pi (pi)}
                  <button
                    type="button"
                    class="vault-dot ink-focus"
                    class:is-active={pi === paged.page}
                    aria-label="{pi + 1}"
                    onclick={() => { page = pi; }}
                  ></button>
                {/each}
              </div>
            {/if}

            <div class="vault-pager-actions">
              <button
                type="button"
                class="vault-nav-btn ink-focus"
                disabled={paged.page <= 0}
                aria-label={t('clipboard.pager.prev')}
                onclick={() => { page = Math.max(0, page - 1); }}
              >
                <Icon name="chevron-left" size={12} />
              </button>
              <button
                type="button"
                class="vault-nav-btn ink-focus"
                disabled={paged.page >= paged.totalPages - 1}
                aria-label={t('clipboard.pager.next')}
                onclick={() => { page = Math.min(paged.totalPages - 1, page + 1); }}
              >
                <span class="rot-180"><Icon name="chevron-left" size={12} /></span>
              </button>
              <button
                type="button"
                class="ink-btn ink-focus"
                onclick={() => {
                  ctxMenu = null;
                  allModalOpen = true;
                }}
              >
                {t('clipboard.pager.viewAll')}
              </button>
            </div>
          </div>
        {/if}
      </Group>

      <SectionLabel icon="sliders-horizontal" title={t('clipboard.section.policy')} />
      <Group>
        <Row settingId="clipboard.enabled" label={t('clipboard.enabled.label')} sub={t('clipboard.enabled.sub')}>
          <Switch
            checked={enabled}
            label={t('clipboard.enabled.label')}
            disabled={readonly}
            onCheckedChange={(v) => setSetting('clipboard.enabled', v)}
          />
        </Row>

        <Row
          settingId="clipboard.maxItems"
          label={t('clipboard.maxItems.label')}
          sub={t('clipboard.maxItems.sub')}
          stackOnNarrow={true}
        >
          <Segmented
            label={t('clipboard.maxItems.label')}
            value={maxItems}
            mono={true}
            compact={true}
            disabled={readonly}
            options={ALLOWED_MAX_ITEMS.map((n) => ({
              value: n,
              label: t('clipboard.maxItems.opt', { n }),
            }))}
            onChange={(v) => setSetting('clipboard.maxItems', Number(v))}
          />
        </Row>

        <Row
          settingId="clipboard.retention"
          label={t('clipboard.retention.label')}
          sub={t('clipboard.retention.sub')}
          stackOnNarrow={true}
        >
          <Segmented
            label={t('clipboard.retention.label')}
            value={retention}
            compact={true}
            wrap={true}
            disabled={readonly}
            options={[
              { value: 'session', label: t('clipboard.retention.session') },
              { value: '24h', label: t('clipboard.retention.24h') },
              { value: '7d', label: t('clipboard.retention.7d') },
              { value: 'manual', label: t('clipboard.retention.manual') },
            ]}
            onChange={(v) => setSetting('clipboard.retention', String(v))}
          />
        </Row>

        <Row settingId="clipboard.autoPaste" label={t('clipboard.autoPaste.label')} sub={t('clipboard.autoPaste.sub')}>
          <Switch
            checked={autoPaste}
            label={t('clipboard.autoPaste.label')}
            disabled={readonly}
            onCheckedChange={(v) => setSetting('clipboard.autoPaste', v)}
          />
        </Row>
      </Group>

      <SectionLabel icon="shield-check" title={t('clipboard.section.privacy')} />
      <Group>
        <Row
          settingId="clipboard.ignoreConcealed"
          label={t('clipboard.ignoreConcealed.label')}
          sub={t('clipboard.ignoreConcealed.sub')}
        >
          <Switch
            checked={ignoreConcealed}
            label={t('clipboard.ignoreConcealed.label')}
            disabled={readonly}
            onCheckedChange={(v) => setSetting('clipboard.ignoreConcealed', v)}
          />
        </Row>

        <Row settingId="clipboard.pause" label={t('clipboard.pause.label')} sub={t('clipboard.pause.sub')} stackOnNarrow={true}>
          <Segmented
            label={t('clipboard.pause.label')}
            value={pauseStateValue}
            compact={true}
            disabled={readonly}
            options={[
              { value: 'resume', label: t('clipboard.pause.off') },
              { value: '15m', label: t('clipboard.pause.15m') },
              { value: 'indefinite', label: t('clipboard.pause.indefinite') },
            ]}
            onChange={(v) => {
              fireAndLog(client, 'clipboard.vaultPause', async () => {
                const next = await client?.vaultPause?.(String(v));
                if (next) vault = next;
              });
            }}
          />
        </Row>

        <Row
          settingId="clipboard.excludedApps"
          label={t('clipboard.excluded.label')}
          sub={t('clipboard.excluded.sub')}
          stackOnNarrow={true}
        >
          <div class="ink-excl-wrap">
            {#each excludedApps as app (app)}
              <span class="ink-tag">
                <span>{app}</span>
                <button
                  type="button"
                  class="ink-tag-x ink-focus"
                  aria-label={t('clipboard.excluded.remove', { app })}
                  disabled={readonly}
                  onclick={() => removeExcludedApp(app)}
                >
                  ×
                </button>
              </span>
            {/each}
            {#if addingApp}
              <input
                type="text"
                class="ink-input ink-tag-input ink-focus"
                aria-label={t('clipboard.excluded.label')}
                placeholder={t('clipboard.excluded.placeholder')}
                bind:value={appInput}
                onkeydown={(e) => {
                  if (e.isComposing || e.keyCode === 229) return;
                  if (e.key === 'Enter') {
                    e.preventDefault();
                    addExcludedApp();
                  } else if (e.key === 'Escape') {
                    e.stopPropagation();
                    addingApp = false;
                    appInput = '';
                  }
                }}
                onblur={addExcludedApp}
              />
            {:else}
              <button
                type="button"
                class="ink-btn ink-focus"
                disabled={readonly || excludedApps.length >= 64}
                onclick={() => { addingApp = true; }}
              >
                {t('clipboard.excluded.add')}
              </button>
            {/if}
          </div>
        </Row>

        <Row
          settingId="clipboard.clearOsOnPurge"
          label={t('clipboard.clearOsOnPurge.label')}
          sub={t('clipboard.clearOsOnPurge.sub')}
        >
          <Switch
            checked={clearOsOnPurge}
            label={t('clipboard.clearOsOnPurge.label')}
            disabled={readonly}
            onCheckedChange={(v) => setSetting('clipboard.clearOsOnPurge', v)}
          />
        </Row>
      </Group>
    </div>
  </div>
</div>

{#if ctxMenu && !allModalOpen}
  <VaultContextMenu
    entry={ctxMenu.entry}
    anchor={{ x: ctxMenu.x, y: ctxMenu.y }}
    mode="settings"
    showPreview={true}
    onAction={runContextAction}
    onClose={() => { ctxMenu = null; }}
  />
{/if}

{#if hoverPreview && !allModalOpen && !ctxMenu && !previewEntry}
  <VaultHoverPreview
    entry={hoverPreview.entry}
    anchorRect={hoverPreview.anchorRect}
    {searchQuery}
  />
{/if}

<Dialog.Root
  open={allModalOpen}
  onOpenChange={(open) => {
    allModalOpen = open;
    if (!open) ctxMenu = null;
  }}
>
  <Dialog.Portal>
    <Dialog.Overlay class="ink-sheet-overlay" />
    <Dialog.Content class="ink-sheet-content vault-all-sheet">
      <div class="vault-all-head">
        <Dialog.Title class="ink-sheet-title">
          {t('clipboard.sheet.title', { n: filteredEntries.length })}
        </Dialog.Title>
        <button type="button" class="vault-nav-btn ink-focus" aria-label={t('clipboard.sheet.close')} onclick={() => { ctxMenu = null; allModalOpen = false; }}>
          <Icon name="close" size={13} />
        </button>
      </div>
      <div class="vault-all-grid ink-scroll" onscroll={dismissHoverPreview}>
        {#each filteredEntries as entry (entry.id)}
          <VaultCard
            {entry}
            variant="all"
            copied={copiedId === entry.id}
            {searchQuery}
            showPreviewAction={true}
            onCopy={copyEntry}
            onContextMenu={openContextMenu}
            onTogglePin={togglePin}
            onDelete={deleteEntry}
            onPreviewClick={openPreviewModal}
            onPreviewEnter={handlePreviewEnter}
            onPreviewLeave={handlePreviewLeave}
          />
        {/each}
        {#each Array.from({ length: (3 - (filteredEntries.length % 3)) % 3 }, (_, pi) => pi) as pi (pi)}
          <div class="vault-all-cell is-placeholder" aria-hidden="true"></div>
        {/each}
      </div>

      {#if ctxMenu && allModalOpen}
        <VaultContextMenu
          entry={ctxMenu.entry}
          anchor={{ x: ctxMenu.x, y: ctxMenu.y }}
          mode="settings"
          showPreview={true}
          onAction={runContextAction}
          onClose={() => { ctxMenu = null; }}
        />
      {/if}

      {#if hoverPreview && allModalOpen && !ctxMenu && !previewEntry}
        <VaultHoverPreview
          entry={hoverPreview.entry}
          anchorRect={hoverPreview.anchorRect}
          {searchQuery}
        />
      {/if}
    </Dialog.Content>
  </Dialog.Portal>
</Dialog.Root>

<VaultPreviewModal
  entry={previewEntry}
  entriesCount={previewList.length}
  currentIndex={previewIndex}
  canPrev={previewIndex > 0}
  canNext={previewIndex >= 0 && previewIndex + 1 < previewList.length}
  {searchQuery}
  onClose={closePreviewModal}
  onAfterClose={restorePreviewCardFocus}
  onPrev={() => stepPreview(-1)}
  onNext={() => stepPreview(1)}
  onCopy={copyEntry}
  onCopyText={copyTextFromPreview}
  onTogglePin={togglePin}
  onDelete={deleteEntry}
  onAction={(target, act) => runContextAction(act, target)}
/>

<Sheet
  bind:open={clearSheetOpen}
  title={t('clipboard.clearAll.title')}
  description={t('clipboard.clearAll.desc')}
  confirmLabel={t('clipboard.clearAll.confirm')}
  cancelLabel={t('clipboard.clearAll.cancel')}
  danger={true}
  dangerDelaySeconds={0}
  onConfirm={handleClearConfirm}
>
  {#if (vault?.pinnedCount ?? 0) > 0}
    <label class="vault-check-row">
      <input type="checkbox" bind:checked={clearIncludePinned} />
      <span>{t('clipboard.clearAll.includePinned', { n: vault?.pinnedCount ?? 0 })}</span>
    </label>
  {/if}
</Sheet>

<style>
  :global(.vault-recent-head) {
    flex-wrap: wrap;
    row-gap: 6px;
    margin-bottom: 6px;
  }

  :global(.vault-recent-head .ink-section-title) {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .vault-dir-panel {
    display: inline-flex;
    align-items: center;
    height: 28px;
    padding: 0 10px 0 4px;
    border-radius: 9px;
    gap: 7px;
    background: var(--ink-vault-dir-bg);
    border: 1px solid var(--ink-card-border);
    box-shadow: var(--ink-vault-dir-shadow);
    color: var(--ink-text-2);
    font-family: inherit;
    font-size: 12px;
    font-weight: 600;
    cursor: pointer;
    white-space: nowrap;
    transition:
      border-color var(--ink-t-fast) var(--ink-ease),
      background-color var(--ink-t-fast) var(--ink-ease),
      color var(--ink-t-fast) var(--ink-ease);
  }

  .vault-dir-panel:hover:not(:disabled) {
    background: var(--ink-vault-cell-hover);
    color: var(--ink-text);
  }

  .vault-dir-panel:disabled {
    opacity: 0.45;
    cursor: default;
  }

  .vault-dir-badge {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 20px;
    height: 20px;
    border-radius: 6px;
    background: var(--ink-accent-soft);
    color: var(--ink-accent-icon);
    flex-shrink: 0;
  }

  .vault-dir-ext {
    display: inline-flex;
    align-items: center;
    color: var(--ink-sub);
    transition: transform var(--ink-t-fast) var(--ink-ease);
  }

  .vault-dir-panel:hover:not(:disabled) .vault-dir-ext {
    transform: translateX(1.5px);
  }

  @media (prefers-reduced-motion: reduce) {
    .vault-dir-panel,
    .vault-dir-ext {
      transition: none;
      transform: none;
    }
  }

  .vault-toolbar {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
    padding: 10px 14px;
    border-bottom: 1px solid var(--ink-hair);
    flex-wrap: wrap;
  }

  .vault-filters {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    flex-wrap: wrap;
  }

  .vault-filter-btn {
    border: 1px solid transparent;
    background: transparent;
    color: var(--ink-sub);
    font-size: 12px;
    font-weight: 500;
    padding: 4px 9px;
    border-radius: 7px;
    cursor: pointer;
    white-space: nowrap;
  }

  .vault-filter-btn:hover {
    background: var(--ink-vault-cell-hover);
    color: var(--ink-text);
  }

  .vault-filter-btn.is-active {
    background: var(--ink-vault-cell-selected);
    border-color: var(--ink-card-border);
    color: var(--ink-text);
    font-weight: 600;
  }

  .vault-toolbar-right {
    display: inline-flex;
    align-items: center;
    gap: 8px;
    margin-left: auto;
  }

  .vault-search-box {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    padding: 4px 8px;
    border-radius: 8px;
    background: var(--ink-input-bg);
    border: 1px solid var(--ink-card-border);
    min-width: 170px;
  }

  .vault-search-ico {
    display: inline-flex;
    color: var(--ink-muted);
  }

  .vault-search-input {
    border: none;
    background: transparent;
    color: var(--ink-text);
    font-size: 12px;
    width: 112px;
    outline: none;
  }

  .vault-match-chip {
    font-size: 10.5px;
    padding: 1px 6px;
    border-radius: 999px;
    background: var(--ink-vault-mark-bg);
    color: var(--ink-vault-mark-fg);
    white-space: nowrap;
  }

  .vault-clear-x {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 16px;
    height: 16px;
    border-radius: 999px;
    border: none;
    background: var(--ink-hair);
    color: var(--ink-sub);
    cursor: pointer;
  }

  .vault-empty {
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 6px;
    padding: 36px 16px;
    text-align: center;
  }

  .vault-empty-ico {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 40px;
    height: 40px;
    border-radius: 11px;
    background: var(--ink-vault-cell-hover);
    color: var(--ink-sub);
  }

  .vault-empty-title {
    margin: 4px 0 0;
    font-size: 13px;
    font-weight: 600;
    color: var(--ink-text);
  }

  .vault-empty-desc {
    margin: 0;
    font-size: 12px;
    color: var(--ink-sub);
  }

  .vault-grid-3x3 {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: 1px;
    background: var(--ink-hair);
  }

  .vault-cell.is-placeholder {
    height: 88px;
    cursor: default;
    pointer-events: none;
    background: var(--ink-card);
  }

  .vault-pager-bar {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
    padding: 8px 14px;
    border-top: 1px solid var(--ink-hair);
  }

  .vault-pager-range {
    font-size: 11.5px;
    color: var(--ink-sub);
    font-variant-numeric: tabular-nums;
    white-space: nowrap;
  }

  .vault-dots {
    display: inline-flex;
    align-items: center;
    gap: 6px;
  }

  .vault-dot {
    width: 6px;
    height: 6px;
    padding: 0;
    border: none;
    border-radius: 999px;
    background: var(--ink-hair);
    cursor: pointer;
  }

  .vault-dot.is-active {
    width: 14px;
    background: var(--ink-accent);
  }

  .vault-pager-actions {
    display: inline-flex;
    align-items: center;
    gap: 6px;
  }

  .vault-nav-btn {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 24px;
    height: 24px;
    border-radius: 6px;
    border: 1px solid var(--ink-card-border);
    background: var(--ink-card);
    color: var(--ink-text);
    cursor: pointer;
  }

  .vault-nav-btn:disabled {
    opacity: 0.4;
    cursor: default;
  }

  .rot-180 {
    display: inline-flex;
    transform: rotate(180deg);
  }

  :global(.vault-all-sheet) {
    max-width: 680px !important;
    width: 92vw !important;
  }

  .vault-all-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    margin-bottom: 10px;
  }

  .vault-all-grid {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: 1px;
    background: var(--ink-hair);
    border: 1px solid var(--ink-hair);
    border-radius: 10px;
    overflow-y: auto;
    max-height: 410px;
  }

  .vault-all-cell.is-placeholder {
    height: 88px;
    cursor: default;
    pointer-events: none;
    background: var(--ink-card);
  }

  .vault-check-row {
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: 12.5px;
    color: var(--ink-text);
    cursor: pointer;
  }
</style>
