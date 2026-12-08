<script>
  import { Dialog } from 'bits-ui';
  import { onDestroy, tick } from 'svelte';
  import Banner from '../components/Banner.svelte';
  import Group from '../components/Group.svelte';
  import PageHeader from '../components/PageHeader.svelte';
  import Row from '../components/Row.svelte';
  import SectionLabel from '../components/SectionLabel.svelte';
  import Segmented from '../components/Segmented.svelte';
  import Sheet from '../components/Sheet.svelte';
  import Switch from '../components/Switch.svelte';
  import Icon from '../icons/Icon.svelte';
  import { t } from '../i18n/index.svelte.js';
  import { createOptimisticSettingUpdater, fireAndLog, logUiError } from '../models/safeCall.js';
  import {
    ALLOWED_MAX_BYTES,
    ALLOWED_MAX_ITEMS,
    filterVaultEntries,
    formatVaultBytes,
    formatVaultClock,
    highlightTokens,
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
  let maxBytes = $derived(Number(settings['clipboard.maxBytes'] ?? 262_144_000));
  let retention = $derived(String(settings['clipboard.retention'] ?? 'session'));
  let autoPaste = $derived(Boolean(settings['clipboard.autoPaste'] ?? false));
  let ignoreConcealed = $derived(Boolean(settings['clipboard.ignoreConcealed'] ?? true));
  let clearOsOnPurge = $derived(Boolean(settings['clipboard.clearOsOnPurge'] ?? false));
  let excludedApps = $derived(Array.isArray(settings['clipboard.excludedApps']) ? settings['clipboard.excludedApps'] : []);

  let entries = $derived(vault?.entries ?? []);
  let filteredEntries = $derived(filterVaultEntries(entries, { kind: filterKind, query: searchQuery }));
  let paged = $derived(paginateEntries(filteredEntries, page, GRID_PAGE_SIZE));

  $effect(() => {
    if (paged.page !== page) page = paged.page;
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

  async function deleteEntry(entry) {
    if (!entry) return;
    ctxMenu = null;
    try {
      const next = await client?.vaultDelete?.(entry.id);
      if (next) vault = next;
    } catch (err) {
      logUiError(client, 'clipboard.vaultDelete', err);
    }
  }

  async function runContextAction(action) {
    const target = ctxMenu?.entry;
    ctxMenu = null;
    if (!target) return;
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
    const vw = typeof window !== 'undefined' ? window.innerWidth : 900;
    const vh = typeof window !== 'undefined' ? window.innerHeight : 640;
    const x = Math.min(e.clientX, Math.max(8, vw - 200));
    const y = Math.min(e.clientY, Math.max(8, vh - 230));
    ctxMenu = { x, y, entry };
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

<svelte:window
  onpointerdown={() => {
    if (ctxMenu) ctxMenu = null;
  }}
  onkeydown={(e) => {
    if (e.isComposing || e.keyCode === 229) return;
    if (e.key === 'Escape' && ctxMenu) {
      e.preventDefault();
      e.stopPropagation();
      ctxMenu = null;
    }
  }}
/>

<div class="ink-page">
  <PageHeader
    icon="clipboard"
    title={t('settings.tab.clipboard')}
    subtitle={t('clipboard.enabled.sub')}
    {client}
    shortcutIds={['clipboardVault']}
    {onShortcutRecordingChange}
    {scrolled}
  />

  <div class="ink-page-body ink-scroll" onscroll={(e) => { scrolled = e.currentTarget.scrollTop > 4; }}>
    <div class="ink-page-inner">
      {#if actionError}
        <Banner
          kind="problem"
          message={actionError}
          secondaryLabel={t('settings.close')}
          onSecondary={() => { actionError = ''; }}
        />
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
        icon="history"
        title={t('clipboard.section.recent')}
        tag="{entries.length} / {maxItems} · {formatVaultBytes(vault?.totalBytes ?? 0)}"
      />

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
                <div
                  role="button"
                  tabindex="0"
                  class="vault-cell ink-focus"
                  class:is-pinned={entry.pinned}
                  class:is-copied={copiedId === entry.id}
                  aria-label={entry.preview || entry.kind}
                  onclick={() => copyEntry(entry)}
                  oncontextmenu={(e) => openContextMenu(e, entry)}
                  onkeydown={(e) => {
                    if (e.isComposing || e.keyCode === 229) return;
                    if (e.key === 'Enter' || e.key === ' ') {
                      e.preventDefault();
                      e.stopPropagation();
                      void copyEntry(entry);
                    }
                  }}
                >
                  <div class="vault-cell-top">
                    <span class="vault-cell-meta ink-mono">
                      {#if entry.pinned}
                        <span class="vault-pin-dot" aria-hidden="true"></span>
                      {/if}
                      {formatVaultClock(entry.updatedAt)}
                      {#if entry.kind === 'url'}
                        · {t('clipboard.badge.url')}
                      {:else if entry.kind === 'color'}
                        · {t('clipboard.badge.color')}
                      {:else if entry.truncated}
                        · {t('clipboard.badge.truncated')}
                      {/if}
                    </span>

                    <div class="vault-cell-actions">
                      <button
                        type="button"
                        class="vault-mini-act ink-focus"
                        class:is-pinned={entry.pinned}
                        aria-label={t(entry.pinned ? 'clipboard.ctx.unlock' : 'clipboard.ctx.lock')}
                        title={t(entry.pinned ? 'clipboard.ctx.unlock' : 'clipboard.ctx.lock')}
                        onclick={(e) => {
                          e.stopPropagation();
                          void togglePin(entry);
                        }}
                      >
                        <Icon name="lock" size={11} />
                      </button>
                      <button
                        type="button"
                        class="vault-mini-act ink-focus"
                        aria-label={t('clipboard.ctx.delete')}
                        title={t('clipboard.ctx.delete')}
                        onclick={(e) => {
                          e.stopPropagation();
                          void deleteEntry(entry);
                        }}
                      >
                        <Icon name="trash" size={11} />
                      </button>
                    </div>
                  </div>

                  <div class="vault-cell-body">
                    {#if entry.kind === 'image' && entry.image}
                      <div class="vault-thumb-row">
                        <img class="vault-thumb" src={entry.image.thumbUrl} alt="" loading="lazy" />
                        <span class="vault-thumb-dims ink-mono">
                          {entry.image.width}×{entry.image.height}
                        </span>
                      </div>
                    {:else if entry.kind === 'color' && entry.color}
                      <div class="vault-color-row">
                        <span class="vault-swatch" style:background={entry.color.hex}></span>
                        <div class="vault-color-copy">
                          <span class="vault-color-hex ink-mono">{entry.color.hex}</span>
                          <span class="vault-color-rgb ink-mono">{entry.color.rgb}</span>
                        </div>
                      </div>
                    {:else if entry.kind === 'url'}
                      <p class="vault-snippet is-url">
                        {#each highlightTokens(entry.preview, searchQuery) as tok, ti (ti)}
                          <span class:is-hit={tok.hit}>{tok.text}</span>
                        {/each}
                      </p>
                    {:else}
                      <p class="vault-snippet">
                        {#each highlightTokens(entry.preview, searchQuery) as tok, ti (ti)}
                          <span class:is-hit={tok.hit}>{tok.text}</span>
                        {/each}
                      </p>
                    {/if}
                  </div>

                  {#if copiedId === entry.id}
                    <span class="vault-copied-pill" role="status">
                      <Icon name="check" size={10} />
                      <span>{t('clipboard.badge.copied')}</span>
                    </span>
                  {/if}
                </div>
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
                onclick={() => { allModalOpen = true; }}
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
          settingId="clipboard.maxBytes"
          label={t('clipboard.maxBytes.label')}
          sub={t('clipboard.maxBytes.sub')}
          stackOnNarrow={true}
        >
          <Segmented
            label={t('clipboard.maxBytes.label')}
            value={maxBytes}
            mono={true}
            compact={true}
            disabled={readonly}
            options={ALLOWED_MAX_BYTES.map((b) => ({
              value: b,
              label: formatVaultBytes(b),
            }))}
            onChange={(v) => setSetting('clipboard.maxBytes', Number(v))}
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

{#if ctxMenu}
  <div
    class="vault-ctx-menu"
    role="menu"
    tabindex="-1"
    style:left="{ctxMenu.x}px"
    style:top="{ctxMenu.y}px"
    onpointerdown={(e) => e.stopPropagation()}
  >
    <button type="button" role="menuitem" class="vault-ctx-item ink-focus" onclick={() => runContextAction('copy')}>
      <Icon name="copy" size={14} />
      <span>{t('clipboard.ctx.copy')}</span>
    </button>
    <button type="button" role="menuitem" class="vault-ctx-item ink-focus" onclick={() => runContextAction('pinToScreen')}>
      <Icon name="pin" size={14} />
      <span>{t('clipboard.ctx.pinScreen')}</span>
    </button>
    {#if ctxMenu.entry.kind === 'image'}
      <button type="button" role="menuitem" class="vault-ctx-item ink-focus" onclick={() => runContextAction('openDraw')}>
        <Icon name="draw" size={14} />
        <span>{t('clipboard.ctx.drawEdit')}</span>
      </button>
      <button type="button" role="menuitem" class="vault-ctx-item ink-focus" onclick={() => runContextAction('saveFile')}>
        <Icon name="save" size={14} />
        <span>{t('clipboard.ctx.saveFile')}</span>
      </button>
    {:else if ctxMenu.entry.kind === 'url'}
      <button type="button" role="menuitem" class="vault-ctx-item ink-focus" onclick={() => runContextAction('openUrl')}>
        <Icon name="external-link" size={14} />
        <span>{t('clipboard.ctx.openUrl')}</span>
      </button>
    {/if}
    <div class="vault-ctx-sep" aria-hidden="true"></div>
    <button type="button" role="menuitem" class="vault-ctx-item ink-focus" onclick={() => runContextAction('pinToggle')}>
      <Icon name="lock" size={14} />
      <span>{t(ctxMenu.entry.pinned ? 'clipboard.ctx.unlock' : 'clipboard.ctx.lock')}</span>
    </button>
    <button type="button" role="menuitem" class="vault-ctx-item is-danger ink-focus" onclick={() => runContextAction('delete')}>
      <Icon name="trash" size={14} />
      <span>{t('clipboard.ctx.delete')}</span>
    </button>
  </div>
{/if}

<Dialog.Root bind:open={allModalOpen}>
  <Dialog.Portal>
    <Dialog.Overlay class="ink-sheet-overlay" />
    <Dialog.Content class="ink-sheet-content vault-all-sheet">
      <div class="vault-all-head">
        <Dialog.Title class="ink-sheet-title">
          {t('clipboard.sheet.title', { n: filteredEntries.length })}
        </Dialog.Title>
        <button type="button" class="vault-nav-btn ink-focus" aria-label={t('clipboard.sheet.close')} onclick={() => { allModalOpen = false; }}>
          <Icon name="close" size={13} />
        </button>
      </div>
      <div class="vault-all-grid ink-scroll">
        {#each filteredEntries as entry (entry.id)}
          <button
            type="button"
            class="vault-all-cell ink-focus"
            class:is-pinned={entry.pinned}
            class:is-copied={copiedId === entry.id}
            onclick={() => copyEntry(entry)}
            oncontextmenu={(e) => openContextMenu(e, entry)}
          >
            <span class="vault-cell-meta ink-mono">
              {#if entry.pinned}<span class="vault-pin-dot" aria-hidden="true"></span>{/if}
              {formatVaultClock(entry.updatedAt)}
            </span>
            {#if entry.kind === 'image' && entry.image}
              <div class="vault-thumb-row">
                <img class="vault-thumb" src={entry.image.thumbUrl} alt="" />
                <span class="vault-thumb-dims ink-mono">
                  {entry.image.width}×{entry.image.height}
                </span>
              </div>
            {:else if entry.kind === 'color' && entry.color}
              <div class="vault-color-row">
                <span class="vault-swatch" style:background={entry.color.hex}></span>
                <div class="vault-color-copy">
                  <span class="vault-color-hex ink-mono">{entry.color.hex}</span>
                  <span class="vault-color-rgb ink-mono">{entry.color.rgb}</span>
                </div>
              </div>
            {:else}
              <p class="vault-snippet" class:is-url={entry.kind === 'url'}>{entry.preview}</p>
            {/if}
            {#if copiedId === entry.id}
              <span class="vault-copied-pill"><Icon name="check" size={10} /> {t('clipboard.badge.copied')}</span>
            {/if}
          </button>
        {/each}
        {#each Array.from({ length: (3 - (filteredEntries.length % 3)) % 3 }, (_, pi) => pi) as pi (pi)}
          <div class="vault-all-cell is-placeholder" aria-hidden="true"></div>
        {/each}
      </div>
    </Dialog.Content>
  </Dialog.Portal>
</Dialog.Root>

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

  .vault-cell {
    position: relative;
    display: flex;
    flex-direction: column;
    justify-content: space-between;
    gap: 6px;
    height: 76px;
    padding: 8px 10px;
    background: var(--ink-card);
    cursor: pointer;
    overflow: hidden;
    text-align: left;
    transition: background-color 120ms ease;
  }

  .vault-cell.is-pinned {
    background: color-mix(in srgb, var(--ink-vault-pin-bg) 45%, var(--ink-card));
  }

  .vault-cell:hover {
    background: var(--ink-vault-cell-hover);
  }

  .vault-cell.is-placeholder {
    cursor: default;
    pointer-events: none;
    background: var(--ink-card);
  }

  .vault-cell-top {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 4px;
    min-height: 16px;
  }

  .vault-cell-meta {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    font-size: 10.5px;
    color: var(--ink-muted);
    font-variant-numeric: tabular-nums;
    white-space: nowrap;
  }

  .vault-pin-dot {
    width: 6px;
    height: 6px;
    border-radius: 999px;
    background: var(--ink-accent);
    flex-shrink: 0;
  }

  .vault-cell-actions {
    display: inline-flex;
    align-items: center;
    gap: 2px;
    opacity: 0;
    transition: opacity 100ms ease;
  }

  .vault-cell:hover .vault-cell-actions,
  .vault-cell:focus-within .vault-cell-actions {
    opacity: 1;
  }

  .vault-mini-act {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 20px;
    height: 20px;
    border: none;
    border-radius: 5px;
    background: transparent;
    color: var(--ink-sub);
    cursor: pointer;
  }

  .vault-mini-act.is-pinned,
  .vault-mini-act:hover {
    background: var(--ink-vault-cell-selected);
    color: var(--ink-text);
  }

  .vault-cell-body {
    flex: 1;
    min-height: 0;
    display: flex;
    align-items: center;
  }

  .vault-snippet {
    margin: 0;
    font-size: 12px;
    line-height: 1.4;
    color: var(--ink-text);
    display: -webkit-box;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    -webkit-box-orient: vertical;
    overflow: hidden;
    word-break: keep-all;
    overflow-wrap: break-word;
  }

  .vault-snippet.is-url {
    color: var(--ink-accent);
    word-break: normal;
    overflow-wrap: anywhere;
  }

  .is-hit {
    background: var(--ink-vault-mark-bg);
    color: var(--ink-vault-mark-fg);
    border-radius: 3px;
    padding: 0 2px;
  }

  .vault-thumb-row {
    display: flex;
    align-items: center;
    gap: 8px;
    width: 100%;
  }

  .vault-thumb {
    width: 56px;
    height: 36px;
    object-fit: cover;
    border-radius: 5px;
    border: 1px solid var(--ink-hair);
    flex-shrink: 0;
  }

  .vault-thumb-dims {
    font-size: 11px;
    color: var(--ink-sub);
    font-variant-numeric: tabular-nums;
    white-space: nowrap;
  }

  .vault-color-row {
    display: flex;
    align-items: center;
    gap: 8px;
    min-width: 0;
  }

  .vault-swatch {
    width: 22px;
    height: 22px;
    border-radius: 6px;
    border: 1px solid var(--ink-hair);
    flex-shrink: 0;
  }

  .vault-color-copy {
    display: flex;
    flex-direction: column;
    min-width: 0;
  }

  .vault-color-hex {
    font-size: 12px;
    font-weight: 600;
    color: var(--ink-text);
  }

  .vault-color-rgb {
    font-size: 10.5px;
    color: var(--ink-muted);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .vault-copied-pill {
    position: absolute;
    right: 8px;
    bottom: 6px;
    display: inline-flex;
    align-items: center;
    gap: 3px;
    padding: 2px 7px;
    border-radius: 999px;
    background: var(--ink-ok-soft);
    color: var(--ink-ok);
    font-size: 10.5px;
    font-weight: 600;
    white-space: nowrap;
    pointer-events: none;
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

  .vault-ctx-menu {
    position: fixed;
    z-index: 60;
    min-width: 186px;
    padding: 5px;
    border-radius: 10px;
    background: var(--ink-card);
    border: 1px solid var(--ink-card-border);
    box-shadow: var(--ink-card-shadow);
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  .vault-ctx-item {
    display: flex;
    align-items: center;
    gap: 8px;
    width: 100%;
    padding: 6px 9px;
    border: none;
    border-radius: 6px;
    background: transparent;
    color: var(--ink-text);
    font-size: 12.5px;
    text-align: left;
    cursor: pointer;
    white-space: nowrap;
  }

  .vault-ctx-item:hover {
    background: var(--ink-vault-cell-hover);
  }

  .vault-ctx-item.is-danger {
    color: var(--ink-danger);
  }

  .vault-ctx-sep {
    height: 1px;
    margin: 3px 4px;
    background: var(--ink-hair);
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

  .vault-all-cell {
    position: relative;
    display: flex;
    flex-direction: column;
    gap: 6px;
    min-height: 76px;
    padding: 9px 10px;
    border: none;
    background: var(--ink-card);
    text-align: left;
    cursor: pointer;
  }

  .vault-all-cell:hover {
    background: var(--ink-vault-cell-hover);
  }

  .vault-all-cell.is-pinned {
    background: color-mix(in srgb, var(--ink-vault-pin-bg) 45%, var(--ink-card));
  }

  .vault-all-cell.is-placeholder {
    cursor: default;
    pointer-events: none;
  }

  .vault-all-cell.is-placeholder:hover {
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

  @media (prefers-reduced-motion: reduce) {
    .vault-cell,
    .vault-cell-actions {
      transition: none;
    }
  }
</style>
