<script>
  import { onDestroy, onMount, tick } from 'svelte';
  import Icon from '../icons/Icon.svelte';
  import { t } from '../i18n/index.svelte.js';
  import { fireAndLog, logUiError } from '../models/safeCall.js';
  import {
    entryMetaLabel,
    filterVaultEntries,
    formatVaultClock,
    highlightTokens,
    moveGridIndex,
    paginateEntries,
  } from '../models/vault.js';

  /**
   * 빠른 클립보드 보관함 플로팅 위젯 (472px 보더리스 Editorial Glass · 2×4 콘택트 시트 · 검색 활성 시 인라인 전문 드로어).
   * @type {{ client: import('@screen-ink/client').InkClient }}
   */
  let { client } = $props();

  const WIDGET_PAGE_SIZE = 8;

  /** @type {import('@screen-ink/client').VaultSnapshot | null} */
  let vault = $state(null);
  let filterKind = $state(/** @type {'all'|'pinned'|'text'|'image'|'color'} */ ('all'));
  let query = $state('');
  let page = $state(0);
  let selectedIndex = $state(0);

  /** @type {HTMLInputElement | null} */
  let searchEl = $state(null);

  /** @type {{ x: number, y: number, entry: any } | null} */
  let ctxMenu = $state(null);

  const FILTER_OPTIONS = [
    { id: 'all', key: 'clipboard.filter.all' },
    { id: 'pinned', key: 'clipboard.filter.pinned' },
    { id: 'text', key: 'clipboard.filter.text' },
    { id: 'image', key: 'clipboard.filter.image' },
    { id: 'color', key: 'clipboard.filter.color' },
  ];

  async function refreshList() {
    try {
      const snap = await client?.vaultList?.();
      if (snap) vault = snap;
    } catch (err) {
      logUiError(client, 'vaultWidget.list', err);
    }
  }

  onMount(() => {
    void refreshList();
    void tick().then(() => {
      searchEl?.focus({ preventScroll: true });
    });
  });

  onDestroy(() => {
    if (ctxMenu) {
      fireAndLog(client, 'vaultWidget.blurGuardCleanup', () => client?.vaultSetBlurGuard?.(false));
    }
  });

  $effect(() => {
    const c = client;
    let alive = true;
    const unsub = c.subscribe((e) => {
      if (!alive) return;
      if (e.type === 'vault' && e.vault) {
        vault = e.vault;
      }
    });
    return () => {
      alive = false;
      unsub?.();
    };
  });

  let entries = $derived(vault?.entries ?? []);
  let filtered = $derived(filterVaultEntries(entries, { kind: filterKind, query }));
  let searchActive = $derived(query.trim().length > 0);
  let paged = $derived(paginateEntries(filtered, page, WIDGET_PAGE_SIZE));
  let visibleList = $derived(searchActive ? filtered : paged.items);

  $effect(() => {
    if (paged.page !== page) page = paged.page;
  });

  $effect(() => {
    const len = visibleList.length;
    if (len === 0) {
      selectedIndex = -1;
    } else if (selectedIndex < 0 || selectedIndex >= len) {
      selectedIndex = 0;
    }
  });

  let selectedEntry = $derived(
    selectedIndex >= 0 && selectedIndex < visibleList.length ? visibleList[selectedIndex] : null,
  );

  let deckSlots = $derived.by(() => {
    const out = /** @type {Array<any>} */ ([...paged.items]);
    while (out.length < WIDGET_PAGE_SIZE) out.push(null);
    return out;
  });

  let pauseMinutesLeft = $derived.by(() => {
    if (!vault?.paused || !vault?.pausedUntil) return 15;
    return Math.max(1, Math.ceil((vault.pausedUntil - Date.now()) / 60_000));
  });

  function closeCtxMenu() {
    if (!ctxMenu) return;
    ctxMenu = null;
    fireAndLog(client, 'vaultWidget.blurGuardOff', () => client?.vaultSetBlurGuard?.(false));
  }

  function openCtxMenu(e, entry) {
    if (!entry) return;
    e.preventDefault();
    e.stopPropagation();
    const vw = typeof window !== 'undefined' ? window.innerWidth : 472;
    const vh = typeof window !== 'undefined' ? window.innerHeight : 396;
    ctxMenu = {
      x: Math.min(e.clientX, Math.max(8, vw - 188)),
      y: Math.min(e.clientY, Math.max(8, vh - 210)),
      entry,
    };
    fireAndLog(client, 'vaultWidget.blurGuardOn', () => client?.vaultSetBlurGuard?.(true));
  }

  async function copyAndClose(entry) {
    if (!entry) return;
    closeCtxMenu();
    try {
      await client?.vaultCopy?.(entry.id, true);
    } catch (err) {
      logUiError(client, 'vaultWidget.copy', err);
    }
  }

  async function togglePin(entry) {
    if (!entry) return;
    closeCtxMenu();
    try {
      const next = await client?.vaultTogglePin?.(entry.id);
      if (next) vault = next;
    } catch (err) {
      logUiError(client, 'vaultWidget.togglePin', err);
    }
  }

  async function deleteItem(entry) {
    if (!entry) return;
    closeCtxMenu();
    try {
      const next = await client?.vaultDelete?.(entry.id);
      if (next) vault = next;
    } catch (err) {
      logUiError(client, 'vaultWidget.delete', err);
    }
  }

  async function runMenuAction(action) {
    const target = ctxMenu?.entry;
    closeCtxMenu();
    if (!target) return;
    if (action === 'copy') {
      await copyAndClose(target);
      return;
    }
    if (action === 'pinToggle') {
      await togglePin(target);
      return;
    }
    if (action === 'delete') {
      await deleteItem(target);
      return;
    }
    try {
      await client?.vaultAction?.(target.id, action);
    } catch (err) {
      logUiError(client, `vaultWidget.action:${action}`, err);
    }
  }

  function handleKeydown(e) {
    if (e.isComposing || e.keyCode === 229) return;
    if (e.key === 'Escape') {
      e.preventDefault();
      e.stopPropagation();
      if (ctxMenu) {
        closeCtxMenu();
      } else if (query) {
        query = '';
        page = 0;
        searchEl?.focus();
      } else {
        fireAndLog(client, 'vaultWidget.closeEsc', () => client?.vaultClose?.());
      }
      return;
    }

    if (ctxMenu) return;

    const inSearch = typeof document !== 'undefined' && document.activeElement === searchEl;
    if (e.key === 'Enter' && selectedEntry) {
      e.preventDefault();
      void copyAndClose(selectedEntry);
      return;
    }

    if (e.key === 'PageDown' && !searchActive && paged.page < paged.totalPages - 1) {
      e.preventDefault();
      page = paged.page + 1;
      selectedIndex = 0;
      return;
    }
    if (e.key === 'PageUp' && !searchActive && paged.page > 0) {
      e.preventDefault();
      page = paged.page - 1;
      selectedIndex = 0;
      return;
    }

    // 검색어가 비어 있으면(창을 열면 검색 칸에 포커스가 가 있어도) 1~8은 즉시 복사한다.
    // 검색어를 입력하기 시작한 뒤의 숫자는 검색 칸에 그대로 들어간다.
    if (!searchActive && e.key >= '1' && e.key <= '8' && !e.ctrlKey && !e.altKey && !e.metaKey) {
      const idx = Number(e.key) - 1;
      const item = paged.items[idx];
      if (item) {
        e.preventDefault();
        void copyAndClose(item);
      }
      return;
    }

    if (searchActive) {
      if (e.key === 'ArrowDown') {
        e.preventDefault();
        if (visibleList.length > 0) {
          selectedIndex = Math.min(visibleList.length - 1, selectedIndex + 1);
        }
      } else if (e.key === 'ArrowUp') {
        e.preventDefault();
        if (visibleList.length > 0) {
          selectedIndex = Math.max(0, selectedIndex - 1);
        }
      }
      return;
    }

    const allowHorizNav = !inSearch || query.length === 0;
    if (e.key === 'ArrowUp' || e.key === 'ArrowDown' || ((e.key === 'ArrowLeft' || e.key === 'ArrowRight') && allowHorizNav)) {
      e.preventDefault();
      const mv = moveGridIndex(selectedIndex, 2, paged.items.length, e.key);
      if (mv.pageDelta !== 0 && paged.totalPages > 1) {
        const nextPage = (paged.page + mv.pageDelta + paged.totalPages) % paged.totalPages;
        page = nextPage;
        selectedIndex = mv.pageDelta > 0 ? 0 : Math.max(0, Math.min(WIDGET_PAGE_SIZE - 1, mv.nextIndex));
      } else {
        selectedIndex = mv.nextIndex;
      }
    }
  }
</script>

<svelte:window
  onkeydown={handleKeydown}
  onpointerdown={() => {
    if (ctxMenu) closeCtxMenu();
  }}
  onfocus={() => {
    if (!ctxMenu && (typeof document === 'undefined' || !document.activeElement || document.activeElement === document.body)) {
      searchEl?.focus({ preventScroll: true });
    }
  }}
/>

<div class="vault-widget-shell" role="dialog" aria-label={t('clipboard.widget.aria')}>
  <header class="vw-head" data-tauri-drag-region>
    <div class="vw-search-wrap">
      <span class="vw-search-ico" aria-hidden="true">
        <Icon name="zoom" size={14} />
      </span>
      <input
        bind:this={searchEl}
        type="text"
        class="vw-search-input ink-focus"
        placeholder={t('clipboard.search.placeholder')}
        aria-label={t('clipboard.search.placeholder')}
        bind:value={query}
        oninput={() => {
          page = 0;
          selectedIndex = 0;
        }}
      />
      {#if searchActive}
        <span class="vw-match-chip ink-mono">
          {t('clipboard.search.count', { n: filtered.length })}
        </span>
        <button
          type="button"
          class="vw-search-clear ink-focus"
          aria-label={t('clipboard.search.clear')}
          onclick={() => {
            query = '';
            page = 0;
            searchEl?.focus();
          }}
        >
          <Icon name="close" size={10} />
        </button>
      {/if}
    </div>

    <div class="vw-head-actions">
      <button
        type="button"
        class="vw-icon-btn ink-focus"
        aria-label={t('clipboard.widget.openSettings')}
        title={t('clipboard.widget.openSettings')}
        onclick={() => fireAndLog(client, 'vaultWidget.openSettings', () => client?.vaultOpenSettings?.())}
      >
        <Icon name="settings" size={14} />
      </button>
      <button
        type="button"
        class="vw-icon-btn ink-focus"
        aria-label={t('clipboard.widget.close')}
        title={t('clipboard.widget.close')}
        onclick={() => fireAndLog(client, 'vaultWidget.close', () => client?.vaultClose?.())}
      >
        <Icon name="close" size={14} />
      </button>
    </div>
  </header>

  {#if vault?.accessDenied}
    <div class="vw-notice is-problem">
      <span>{t('clipboard.perm.deniedTitle')}</span>
      <button
        type="button"
        class="vw-notice-btn ink-focus"
        onclick={() => fireAndLog(client, 'vaultWidget.resumeDenied', async () => {
          const next = await client?.vaultPause?.('resume');
          if (next) vault = next;
        })}
      >
        {t('clipboard.paused.resume')}
      </button>
    </div>
  {:else if vault?.paused}
    <div class="vw-notice is-warn">
      <span>
        {vault.pauseIndefinite
          ? t('clipboard.paused.indefinite')
          : t('clipboard.paused.timed', { min: pauseMinutesLeft })}
      </span>
      <button
        type="button"
        class="vw-notice-btn ink-focus"
        onclick={() => fireAndLog(client, 'vaultWidget.resume', async () => {
          const next = await client?.vaultPause?.('resume');
          if (next) vault = next;
        })}
      >
        {t('clipboard.paused.resume')}
      </button>
    </div>
  {/if}

  <div class="vw-filter-bar">
    <div class="vw-filters" role="tablist">
      {#each FILTER_OPTIONS as f (f.id)}
        <button
          type="button"
          role="tab"
          aria-selected={filterKind === f.id}
          class="vw-filter-btn ink-focus"
          class:is-active={filterKind === f.id}
          onclick={() => {
            filterKind = /** @type {any} */ (f.id);
            page = 0;
            selectedIndex = 0;
          }}
        >
          {t(f.key)}
        </button>
      {/each}
    </div>

    {#if !searchActive}
      <div class="vw-pager ink-mono">
        <button
          type="button"
          class="vw-pager-arrow ink-focus"
          disabled={paged.page <= 0}
          aria-label={t('clipboard.pager.prev')}
          onclick={() => { page = Math.max(0, paged.page - 1); selectedIndex = 0; }}
        >
          <Icon name="chevron-left" size={11} />
        </button>
        <span class="vw-pager-num">{paged.page + 1} / {paged.totalPages}</span>
        <button
          type="button"
          class="vw-pager-arrow ink-focus"
          disabled={paged.page >= paged.totalPages - 1}
          aria-label={t('clipboard.pager.next')}
          onclick={() => { page = Math.min(paged.totalPages - 1, paged.page + 1); selectedIndex = 0; }}
        >
          <span class="rot-180"><Icon name="chevron-left" size={11} /></span>
        </button>
      </div>
    {/if}
  </div>

  <div class="vw-body">
    {#if filtered.length === 0}
      <div class="vw-empty">
        <Icon name="clipboard" size={20} />
        <p>{entries.length === 0 ? t('clipboard.empty.title') : t('clipboard.empty.filtered')}</p>
      </div>
    {:else if !searchActive}
      <div class="vw-grid-2x4">
        {#each deckSlots as entry, idx (entry ? entry.id : `empty-${idx}`)}
          {#if entry}
            <div
              role="button"
              tabindex="0"
              class="vw-cell ink-focus"
              class:is-selected={selectedIndex === idx}
              class:is-pinned={entry.pinned}
              onclick={() => void copyAndClose(entry)}
              oncontextmenu={(e) => openCtxMenu(e, entry)}
              onmouseenter={() => { selectedIndex = idx; }}
              onkeydown={(e) => {
                if (e.isComposing || e.keyCode === 229) return;
                if (e.key === 'Enter' || e.key === ' ') {
                  e.preventDefault();
                  e.stopPropagation();
                  void copyAndClose(entry);
                }
              }}
            >
              <span class="vw-slot-num ink-mono">{idx + 1}</span>
              <div class="vw-cell-content">
                {#if entry.kind === 'image' && entry.image}
                  <img class="vw-thumb" src={entry.image.thumbUrl} alt="" />
                  <div class="vw-cell-sub">
                    <span class="vw-line-1 ink-mono">{entry.image.width}×{entry.image.height}</span>
                    <span class="vw-line-2 ink-mono">{String(entry.image.format).toUpperCase()}</span>
                  </div>
                {:else if entry.kind === 'color' && entry.color}
                  <span class="vw-swatch" style:background={entry.color.hex}></span>
                  <div class="vw-cell-sub">
                    <span class="vw-line-1 ink-mono">{entry.color.hex}</span>
                    <span class="vw-line-2 ink-mono">{entry.color.rgb}</span>
                  </div>
                {:else}
                  <div class="vw-cell-sub">
                    <span class="vw-line-1" class:is-url={entry.kind === 'url'}>
                      {entry.preview}
                    </span>
                    <span class="vw-line-2 ink-mono">{formatVaultClock(entry.updatedAt)}</span>
                  </div>
                {/if}
              </div>
              {#if entry.pinned}
                <span class="vw-pin-dot" aria-hidden="true"></span>
              {/if}
            </div>
          {:else}
            <div class="vw-cell is-placeholder" aria-hidden="true"></div>
          {/if}
        {/each}
      </div>
    {:else}
      <div class="vw-search-split">
        <div class="vw-match-list ink-scroll" role="listbox">
          {#each visibleList as entry, idx (entry.id)}
            <button
              type="button"
              role="option"
              aria-selected={selectedIndex === idx}
              class="vw-match-row ink-focus"
              class:is-selected={selectedIndex === idx}
              onclick={() => {
                selectedIndex = idx;
              }}
              ondblclick={() => void copyAndClose(entry)}
              oncontextmenu={(e) => openCtxMenu(e, entry)}
            >
              <span class="vw-kind-tag">
                {#if entry.pinned}<span class="vw-pin-dot" aria-hidden="true"></span>{/if}
                {entry.kind === 'image'
                  ? t('clipboard.widget.kindImage')
                  : entry.kind === 'color'
                    ? t('clipboard.widget.kindColor')
                    : entry.kind === 'url'
                      ? t('clipboard.widget.kindUrl')
                      : t('clipboard.widget.kindText')}
              </span>
              <span class="vw-match-text">
                {#each highlightTokens(entry.preview, query) as tok, ti (ti)}
                  <span class:is-hit={tok.hit}>{tok.text}</span>
                {/each}
              </span>
              <span class="vw-match-time ink-mono">{formatVaultClock(entry.updatedAt)}</span>
            </button>
          {/each}
        </div>

        {#if selectedEntry}
          <div class="vw-preview-drawer">
            <div class="vw-drawer-body ink-scroll">
              {#if selectedEntry.kind === 'image' && selectedEntry.image}
                <div class="vw-drawer-img-wrap">
                  <img class="vw-drawer-img" src={selectedEntry.image.blobUrl} alt="" />
                  <span class="ink-mono vw-drawer-meta">
                    {selectedEntry.image.width}×{selectedEntry.image.height} · {String(selectedEntry.image.format).toUpperCase()}
                  </span>
                </div>
              {:else if selectedEntry.kind === 'color' && selectedEntry.color}
                <div class="vw-drawer-color">
                  <span class="vw-drawer-swatch" style:background={selectedEntry.color.hex}></span>
                  <div class="ink-mono">
                    <div>{selectedEntry.color.hex}</div>
                    <div class="vw-drawer-sub">{selectedEntry.color.rgb}</div>
                  </div>
                </div>
              {:else}
                <p class="vw-drawer-full">
                  {#each highlightTokens(selectedEntry.text ?? selectedEntry.preview ?? '', query) as tok, ti (ti)}
                    <span class:is-hit={tok.hit}>{tok.text}</span>
                  {/each}
                </p>
              {/if}
            </div>
            <div class="vw-drawer-foot">
              <span class="vw-drawer-meta ink-mono">
                {formatVaultClock(selectedEntry.updatedAt)} · {entryMetaLabel(selectedEntry, t)}
              </span>
              <div class="vw-drawer-btns">
                <button
                  type="button"
                  class="ink-btn ink-focus"
                  onclick={() => fireAndLog(client, 'vaultDrawer.pin', () => client?.vaultAction?.(selectedEntry.id, 'pinToScreen'))}
                >
                  {t('clipboard.widget.previewPin')}
                </button>
                <button
                  type="button"
                  class="vw-primary-btn ink-focus"
                  onclick={() => void copyAndClose(selectedEntry)}
                >
                  {t('clipboard.widget.previewCopy')}
                </button>
              </div>
            </div>
          </div>
        {/if}
      </div>
    {/if}
  </div>

  <footer class="vw-foot">
    <span class="vw-foot-meta ink-mono">
      {#if searchActive}
        {t('clipboard.search.count', { n: filtered.length })} / {entries.length}
      {:else if selectedEntry}
        {formatVaultClock(selectedEntry.updatedAt)} · {entryMetaLabel(selectedEntry, t)}
      {:else}
        {entries.length}
      {/if}
    </span>
    <span class="vw-foot-hints">{t('clipboard.widget.hints')}</span>
  </footer>
</div>

{#if ctxMenu}
  <div
    class="vw-ctx-menu"
    role="menu"
    tabindex="-1"
    style:left="{ctxMenu.x}px"
    style:top="{ctxMenu.y}px"
    onpointerdown={(e) => e.stopPropagation()}
  >
    <button type="button" role="menuitem" class="vw-ctx-item ink-focus" onclick={() => runMenuAction('copy')}>
      <Icon name="copy" size={13} />
      <span>{t('clipboard.ctx.copy')}</span>
    </button>
    <button type="button" role="menuitem" class="vw-ctx-item ink-focus" onclick={() => runMenuAction('pinToScreen')}>
      <Icon name="pin" size={13} />
      <span>{t('clipboard.ctx.pinScreen')}</span>
    </button>
    {#if ctxMenu.entry.kind === 'image'}
      <button type="button" role="menuitem" class="vw-ctx-item ink-focus" onclick={() => runMenuAction('openDraw')}>
        <Icon name="draw" size={13} />
        <span>{t('clipboard.ctx.drawEdit')}</span>
      </button>
      <button type="button" role="menuitem" class="vw-ctx-item ink-focus" onclick={() => runMenuAction('saveFile')}>
        <Icon name="save" size={13} />
        <span>{t('clipboard.ctx.saveFile')}</span>
      </button>
    {:else if ctxMenu.entry.kind === 'url'}
      <button type="button" role="menuitem" class="vw-ctx-item ink-focus" onclick={() => runMenuAction('openUrl')}>
        <Icon name="external-link" size={13} />
        <span>{t('clipboard.ctx.openUrl')}</span>
      </button>
    {/if}
    <div class="vw-ctx-sep" aria-hidden="true"></div>
    <button type="button" role="menuitem" class="vw-ctx-item ink-focus" onclick={() => runMenuAction('pinToggle')}>
      <Icon name="lock" size={13} />
      <span>{t(ctxMenu.entry.pinned ? 'clipboard.ctx.unlock' : 'clipboard.ctx.lock')}</span>
    </button>
    <button type="button" role="menuitem" class="vw-ctx-item is-danger ink-focus" onclick={() => runMenuAction('delete')}>
      <Icon name="trash" size={13} />
      <span>{t('clipboard.ctx.delete')}</span>
    </button>
  </div>
{/if}

<style>
  .vault-widget-shell {
    width: 100%;
    max-width: 472px;
    height: 100vh;
    min-height: 360px;
    max-height: 396px;
    display: flex;
    flex-direction: column;
    background: var(--ink-vault-glass);
    backdrop-filter: blur(22px) saturate(1.4);
    -webkit-backdrop-filter: blur(22px) saturate(1.4);
    border: 1px solid var(--ink-hair);
    border-radius: 14px;
    color: var(--ink-text);
    font-family: var(--ink-font-sans);
    overflow: hidden;
    box-sizing: border-box;
  }

  @supports not ((backdrop-filter: blur(1px)) or (-webkit-backdrop-filter: blur(1px))) {
    .vault-widget-shell {
      background: var(--ink-vault-glass-solid);
    }
  }

  .vw-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    padding: 8px 10px 8px 12px;
    border-bottom: 1px solid var(--ink-hair);
  }

  .vw-search-wrap {
    flex: 1;
    min-width: 0;
    display: flex;
    align-items: center;
    gap: 6px;
  }

  .vw-search-ico {
    display: inline-flex;
    color: var(--ink-muted);
    flex-shrink: 0;
  }

  .vw-search-input {
    flex: 1;
    min-width: 0;
    border: none;
    background: transparent;
    color: var(--ink-text);
    font-size: 13px;
    outline: none;
  }

  .vw-match-chip {
    font-size: 10.5px;
    padding: 1px 6px;
    border-radius: 999px;
    background: var(--ink-vault-mark-bg);
    color: var(--ink-vault-mark-fg);
    white-space: nowrap;
  }

  .vw-search-clear {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 17px;
    height: 17px;
    border: none;
    border-radius: 999px;
    background: var(--ink-hair);
    color: var(--ink-sub);
    cursor: pointer;
    flex-shrink: 0;
  }

  .vw-head-actions {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    flex-shrink: 0;
  }

  .vw-icon-btn {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 26px;
    height: 26px;
    border-radius: 7px;
    border: none;
    background: transparent;
    color: var(--ink-sub);
    cursor: pointer;
  }

  .vw-icon-btn:hover {
    background: var(--ink-vault-cell-hover);
    color: var(--ink-text);
  }

  .vw-notice {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    padding: 5px 12px;
    font-size: 11.5px;
    border-bottom: 1px solid var(--ink-hair);
  }

  .vw-notice.is-warn {
    background: var(--ink-vault-pin-bg);
    color: var(--ink-text);
  }

  .vw-notice.is-problem {
    background: var(--ink-danger-soft);
    color: var(--ink-danger);
  }

  .vw-notice-btn {
    border: none;
    border-radius: 6px;
    background: var(--ink-card);
    color: var(--ink-text);
    font-size: 11px;
    font-weight: 600;
    padding: 2px 8px;
    cursor: pointer;
    white-space: nowrap;
  }

  .vw-filter-bar {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 6px;
    padding: 5px 10px;
    border-bottom: 1px solid var(--ink-hair);
  }

  .vw-filters {
    display: inline-flex;
    align-items: center;
    gap: 3px;
  }

  .vw-filter-btn {
    border: none;
    background: transparent;
    color: var(--ink-sub);
    font-size: 11.5px;
    font-weight: 500;
    padding: 3px 8px;
    border-radius: 6px;
    cursor: pointer;
    white-space: nowrap;
  }

  .vw-filter-btn.is-active {
    background: var(--ink-vault-cell-selected);
    color: var(--ink-text);
    font-weight: 600;
  }

  .vw-pager {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    font-size: 11px;
    color: var(--ink-sub);
    font-variant-numeric: tabular-nums;
  }

  .vw-pager-arrow {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 20px;
    height: 20px;
    border: none;
    border-radius: 5px;
    background: transparent;
    color: var(--ink-text);
    cursor: pointer;
  }

  .vw-pager-arrow:disabled {
    opacity: 0.35;
    cursor: default;
  }

  .rot-180 {
    display: inline-flex;
    transform: rotate(180deg);
  }

  .vw-body {
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
  }

  .vw-empty {
    flex: 1;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 6px;
    color: var(--ink-muted);
    font-size: 12.5px;
  }

  .vw-grid-2x4 {
    flex: 1;
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    grid-template-rows: repeat(4, minmax(0, 1fr));
    gap: 1px;
    background: var(--ink-hair);
    min-height: 0;
  }

  .vw-cell {
    position: relative;
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 6px 10px;
    background: var(--ink-card);
    cursor: pointer;
    overflow: hidden;
    min-height: 0;
  }

  .vw-cell.is-pinned {
    background: color-mix(in srgb, var(--ink-vault-pin-bg) 42%, var(--ink-card));
  }

  .vw-cell:hover {
    background: var(--ink-vault-cell-hover);
  }

  .vw-cell.is-selected {
    background: var(--ink-vault-cell-selected);
    box-shadow: inset 2px 0 0 var(--ink-accent);
  }

  .vw-cell.is-placeholder {
    pointer-events: none;
    cursor: default;
    background: var(--ink-card);
  }

  .vw-slot-num {
    width: 16px;
    height: 16px;
    border-radius: 4px;
    background: var(--ink-input-bg);
    color: var(--ink-sub);
    font-size: 10px;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    flex-shrink: 0;
  }

  .vw-cell.is-selected .vw-slot-num {
    background: var(--ink-accent);
    color: var(--ink-on-accent);
    font-weight: 700;
  }

  .vw-cell-content {
    flex: 1;
    min-width: 0;
    display: flex;
    align-items: center;
    gap: 8px;
  }

  .vw-thumb {
    width: 36px;
    height: 28px;
    object-fit: cover;
    border-radius: 4px;
    border: 1px solid var(--ink-hair);
    flex-shrink: 0;
  }

  .vw-swatch {
    width: 18px;
    height: 18px;
    border-radius: 5px;
    border: 1px solid var(--ink-hair);
    flex-shrink: 0;
  }

  .vw-cell-sub {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 1px;
  }

  .vw-line-1 {
    font-size: 12px;
    font-weight: 500;
    color: var(--ink-text);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .vw-line-1.is-url {
    color: var(--ink-accent);
  }

  .vw-line-2 {
    font-size: 10px;
    color: var(--ink-muted);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .vw-pin-dot {
    width: 6px;
    height: 6px;
    border-radius: 999px;
    background: var(--ink-accent);
    flex-shrink: 0;
  }

  .vw-search-split {
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
  }

  .vw-match-list {
    flex: 0 1 auto;
    min-height: 34px;
    max-height: 144px;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
  }

  .vw-match-row {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 7px 12px;
    border: none;
    border-bottom: 1px solid var(--ink-hair);
    background: transparent;
    color: var(--ink-text);
    text-align: left;
    cursor: pointer;
  }

  .vw-match-row:hover {
    background: var(--ink-vault-cell-hover);
  }

  .vw-match-row.is-selected {
    background: var(--ink-vault-cell-selected);
    box-shadow: inset 2px 0 0 var(--ink-accent);
  }

  .vw-kind-tag {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    font-size: 10.5px;
    padding: 1px 6px;
    border-radius: 5px;
    background: var(--ink-input-bg);
    color: var(--ink-sub);
    white-space: nowrap;
    flex-shrink: 0;
  }

  .vw-match-text {
    flex: 1;
    min-width: 0;
    font-size: 12px;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .vw-match-time {
    font-size: 10.5px;
    color: var(--ink-muted);
    flex-shrink: 0;
  }

  .is-hit {
    background: var(--ink-vault-mark-bg);
    color: var(--ink-vault-mark-fg);
    border-radius: 3px;
    padding: 0 2px;
  }

  .vw-preview-drawer {
    display: flex;
    flex-direction: column;
    flex: 1 1 auto;
    min-height: 118px;
    background: var(--ink-vault-drawer-bg);
    border-top: 1px solid var(--ink-hair);
  }

  .vw-drawer-body {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    padding: 8px 12px;
  }

  .vw-drawer-full {
    margin: 0;
    font-size: 12px;
    line-height: 1.48;
    color: var(--ink-text);
    white-space: pre-wrap;
    word-break: break-word;
  }

  .vw-drawer-img-wrap {
    display: flex;
    align-items: center;
    gap: 10px;
  }

  .vw-drawer-img {
    max-width: 150px;
    max-height: 76px;
    border-radius: 6px;
    border: 1px solid var(--ink-hair);
    object-fit: contain;
  }

  .vw-drawer-color {
    display: flex;
    align-items: center;
    gap: 10px;
  }

  .vw-drawer-swatch {
    width: 28px;
    height: 28px;
    border-radius: 7px;
    border: 1px solid var(--ink-hair);
  }

  .vw-drawer-sub {
    font-size: 11px;
    color: var(--ink-sub);
  }

  .vw-drawer-foot {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    padding: 6px 12px;
    border-top: 1px solid var(--ink-hair);
  }

  .vw-drawer-meta {
    font-size: 10.5px;
    color: var(--ink-sub);
    white-space: nowrap;
  }

  .vw-drawer-btns {
    display: inline-flex;
    align-items: center;
    gap: 6px;
  }

  .vw-primary-btn {
    border: none;
    border-radius: 7px;
    background: var(--ink-accent);
    color: var(--ink-on-accent);
    font-size: 11.5px;
    font-weight: 600;
    padding: 4px 10px;
    cursor: pointer;
    white-space: nowrap;
  }

  .vw-foot {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    padding: 6px 12px;
    border-top: 1px solid var(--ink-hair);
    font-size: 11px;
    color: var(--ink-sub);
  }

  .vw-foot-meta,
  .vw-foot-hints {
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .vw-ctx-menu {
    position: fixed;
    z-index: 60;
    min-width: 176px;
    padding: 4px;
    border-radius: 9px;
    background: var(--ink-card);
    border: 1px solid var(--ink-card-border);
    box-shadow: var(--ink-card-shadow);
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  .vw-ctx-item {
    display: flex;
    align-items: center;
    gap: 7px;
    width: 100%;
    padding: 5px 8px;
    border: none;
    border-radius: 6px;
    background: transparent;
    color: var(--ink-text);
    font-size: 12px;
    text-align: left;
    cursor: pointer;
    white-space: nowrap;
  }

  .vw-ctx-item:hover {
    background: var(--ink-vault-cell-hover);
  }

  .vw-ctx-item.is-danger {
    color: var(--ink-danger);
  }

  .vw-ctx-sep {
    height: 1px;
    margin: 2px 4px;
    background: var(--ink-hair);
  }
</style>
