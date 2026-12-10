<script>
  import { onMount, tick } from 'svelte';
  import Icon from '../icons/Icon.svelte';
  import { t } from '../i18n/index.svelte.js';
  import { formatVaultClock } from '../models/vault.js';

  /**
   * 공용 클립보드 보관함 우클릭 컨텍스트 모달 (설정 3×3·전체 보기·빠른 위젯 공용).
   * - 100% 솔리드 세라믹 배경으로 투명화 방지
   * - window 캡처 Esc 처리로 부모 모달/위젯 닫힘 연쇄 차단
   * - containment 기준 상자 오차 자가 보정
   * @type {{
   *   entry: any,
   *   anchor: { x: number, y: number },
   *   mode?: 'settings' | 'widget',
   *   showPreview?: boolean,
   *   onAction?: (action: string) => void,
   *   onClose?: () => void,
   * }}
   */
  let {
    entry,
    anchor,
    mode = 'settings',
    showPreview = false,
    onAction = undefined,
    onClose = undefined,
  } = $props();

  /** @type {HTMLDivElement | null} */
  let menuEl = $state(null);
  let appliedLeft = $state(0);
  let appliedTop = $state(0);
  let ready = $state(false);

  let headerIcon = $derived(
    entry?.kind === 'image'
      ? 'image'
      : entry?.kind === 'url'
        ? 'external-link'
        : 'clipboard',
  );

  let headerSummary = $derived.by(() => {
    if (!entry) return '';
    if (entry.kind === 'image' && entry.image) {
      return `${t('clipboard.widget.kindImage')} · ${entry.image.width}×${entry.image.height}`;
    }
    if (entry.kind === 'color' && entry.color) {
      return `${t('clipboard.badge.color')} · ${entry.color.hex}`;
    }
    if (entry.kind === 'url') {
      return `${t('clipboard.badge.url')} · ${formatVaultClock(entry.updatedAt)}`;
    }
    return `${t('clipboard.widget.kindText')} · ${formatVaultClock(entry.updatedAt)}`;
  });

  $effect(() => {
    const a = anchor;
    const e = entry;
    if (!a || !e) return;
    let cancelled = false;
    ready = false;
    void tick().then(() => {
      if (cancelled || !menuEl) return;
      const rect = menuEl.getBoundingClientRect();
      const w = rect.width || menuEl.offsetWidth || 220;
      const h = rect.height || menuEl.offsetHeight || 240;
      const cbLeft = rect.left - appliedLeft;
      const cbTop = rect.top - appliedTop;

      const vw = typeof window !== 'undefined' ? window.innerWidth : 900;
      const vh = typeof window !== 'undefined' ? window.innerHeight : 640;
      const margin = 8;

      const vx = Math.min(Math.max(margin, a.x), Math.max(margin, vw - w - margin));
      let vy = a.y;
      if (vy + h + margin > vh) {
        const flipped = a.y - h - 4;
        vy = flipped >= margin ? flipped : Math.max(margin, vh - h - margin);
      }
      vy = Math.max(margin, vy);

      appliedLeft = Math.round(vx - cbLeft);
      appliedTop = Math.round(vy - cbTop);
      ready = true;
    });
    return () => {
      cancelled = true;
    };
  });

  onMount(() => {
    const handleKeydown = (/** @type {KeyboardEvent} */ e) => {
      if (e.isComposing || e.keyCode === 229) return;
      if (e.key === 'Escape') {
        e.preventDefault();
        e.stopPropagation();
        e.stopImmediatePropagation();
        onClose?.();
        return;
      }
      if (e.key === 'ArrowDown' || e.key === 'ArrowUp' || e.key === 'Home' || e.key === 'End') {
        const items = Array.from(menuEl?.querySelectorAll('[role="menuitem"]') ?? []);
        if (items.length === 0) return;
        e.preventDefault();
        const curIdx = items.indexOf(/** @type {Element} */ (document.activeElement));
        let nextIdx = 0;
        if (e.key === 'ArrowDown') {
          nextIdx = curIdx < 0 ? 0 : (curIdx + 1) % items.length;
        } else if (e.key === 'ArrowUp') {
          nextIdx = curIdx < 0 ? items.length - 1 : (curIdx - 1 + items.length) % items.length;
        } else if (e.key === 'End') {
          nextIdx = items.length - 1;
        }
        /** @type {HTMLElement | undefined} */ (items[nextIdx])?.focus();
      }
    };

    const handlePointerDown = (/** @type {PointerEvent} */ e) => {
      if (!menuEl) return;
      const target = e.target;
      if (target instanceof Node && menuEl.contains(target)) return;
      onClose?.();
    };

    window.addEventListener('keydown', handleKeydown, { capture: true });
    document.addEventListener('pointerdown', handlePointerDown, { capture: true });
    return () => {
      window.removeEventListener('keydown', handleKeydown, { capture: true });
      document.removeEventListener('pointerdown', handlePointerDown, { capture: true });
    };
  });
</script>

{#if entry}
  <div
    bind:this={menuEl}
    class="vault-ctx-menu"
    class:vw-ctx-menu={mode === 'widget'}
    class:is-positioned={ready}
    role="menu"
    tabindex="-1"
    style:left="{appliedLeft}px"
    style:top="{appliedTop}px"
    onpointerdown={(e) => e.stopPropagation()}
  >
    <div class="vault-ctx-head">
      {#if entry.kind === 'color' && entry.color}
        <span class="vault-ctx-swatch" style:background={entry.color.hex} aria-hidden="true"></span>
      {:else}
        <span class="vault-ctx-head-ico" aria-hidden="true">
          <Icon name={headerIcon} size={12} />
        </span>
      {/if}
      <span class="vault-ctx-head-title ink-mono">{headerSummary}</span>
    </div>

    <div class="vault-ctx-list">
      <button
        type="button"
        role="menuitem"
        class="vault-ctx-item ink-focus"
        class:vw-ctx-item={mode === 'widget'}
        onclick={() => onAction?.('copy')}
      >
        <span class="vault-ctx-ico" aria-hidden="true"><Icon name="copy" size={13} /></span>
        <span>{t('clipboard.ctx.copy')}</span>
      </button>

      {#if showPreview && mode === 'settings'}
        <button
          type="button"
          role="menuitem"
          class="vault-ctx-item ink-focus"
          onclick={() => onAction?.('preview')}
        >
          <span class="vault-ctx-ico" aria-hidden="true"><Icon name="eye" size={13} /></span>
          <span>{t('clipboard.action.preview')}</span>
        </button>
      {/if}

      <button
        type="button"
        role="menuitem"
        class="vault-ctx-item ink-focus"
        class:vw-ctx-item={mode === 'widget'}
        onclick={() => onAction?.('pinToScreen')}
      >
        <span class="vault-ctx-ico" aria-hidden="true"><Icon name="pin" size={13} /></span>
        <span>{t('clipboard.ctx.pinScreen')}</span>
      </button>

      {#if entry.kind === 'image'}
        <button
          type="button"
          role="menuitem"
          class="vault-ctx-item ink-focus"
          class:vw-ctx-item={mode === 'widget'}
          onclick={() => onAction?.('openDraw')}
        >
          <span class="vault-ctx-ico" aria-hidden="true"><Icon name="draw" size={13} /></span>
          <span>{t('clipboard.ctx.drawEdit')}</span>
        </button>
        <button
          type="button"
          role="menuitem"
          class="vault-ctx-item ink-focus"
          class:vw-ctx-item={mode === 'widget'}
          onclick={() => onAction?.('saveFile')}
        >
          <span class="vault-ctx-ico" aria-hidden="true"><Icon name="save" size={13} /></span>
          <span>{t('clipboard.ctx.saveFile')}</span>
        </button>
      {:else if entry.kind === 'url'}
        <button
          type="button"
          role="menuitem"
          class="vault-ctx-item ink-focus"
          class:vw-ctx-item={mode === 'widget'}
          onclick={() => onAction?.('openUrl')}
        >
          <span class="vault-ctx-ico" aria-hidden="true"><Icon name="external-link" size={13} /></span>
          <span>{t('clipboard.ctx.openUrl')}</span>
        </button>
      {/if}

      <div class="vault-ctx-sep" aria-hidden="true"></div>

      <button
        type="button"
        role="menuitem"
        class="vault-ctx-item ink-focus"
        class:vw-ctx-item={mode === 'widget'}
        class:is-pinned={entry.pinned}
        onclick={() => onAction?.('pinToggle')}
      >
        <span class="vault-ctx-ico" aria-hidden="true"><Icon name="lock" size={13} /></span>
        <span>{t(entry.pinned ? 'clipboard.ctx.unlock' : 'clipboard.ctx.lock')}</span>
      </button>

      <button
        type="button"
        role="menuitem"
        class="vault-ctx-item is-danger ink-focus"
        class:vw-ctx-item={mode === 'widget'}
        onclick={() => onAction?.('delete')}
      >
        <span class="vault-ctx-ico" aria-hidden="true"><Icon name="trash" size={13} /></span>
        <span>{t('clipboard.ctx.delete')}</span>
      </button>
    </div>
  </div>
{/if}

<style>
  .vault-ctx-menu {
    position: fixed;
    z-index: 95;
    min-width: 212px;
    max-width: 256px;
    border-radius: 13px;
    background: var(--ink-vault-menu-bg);
    border: 1px solid var(--ink-vault-menu-border);
    box-shadow: var(--ink-vault-menu-shadow);
    color: var(--ink-text);
    font-family: var(--ink-font-sans);
    overflow: hidden;
    user-select: none;
  }

  .vault-ctx-head {
    display: flex;
    align-items: center;
    gap: 7px;
    padding: 7px 10px;
    background: var(--ink-vault-menu-head-bg);
    border-bottom: 1px solid var(--ink-hair);
    min-width: 0;
  }

  .vault-ctx-head-ico {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 18px;
    height: 18px;
    border-radius: 5px;
    background: var(--ink-vault-menu-icon-bg);
    color: var(--ink-sub);
    flex-shrink: 0;
  }

  .vault-ctx-swatch {
    width: 14px;
    height: 14px;
    border-radius: 4px;
    border: 1px solid var(--ink-card-border);
    flex-shrink: 0;
  }

  .vault-ctx-head-title {
    font-size: 11px;
    font-weight: 600;
    color: var(--ink-sub);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .vault-ctx-list {
    padding: 6px;
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  .vault-ctx-item {
    display: flex;
    align-items: center;
    gap: 9px;
    width: 100%;
    padding: 5px 8px;
    border: none;
    border-radius: 8px;
    background: transparent;
    color: var(--ink-text);
    font-family: inherit;
    font-size: 12.5px;
    font-weight: 500;
    text-align: left;
    cursor: pointer;
    white-space: nowrap;
    transition: background var(--ink-t-fast) var(--ink-ease);
  }

  .vault-ctx-ico {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 24px;
    height: 24px;
    border-radius: 7px;
    background: var(--ink-vault-menu-icon-bg);
    color: var(--ink-sub);
    flex-shrink: 0;
    transition:
      background var(--ink-t-fast) var(--ink-ease),
      color var(--ink-t-fast) var(--ink-ease);
  }

  .vault-ctx-item:hover {
    background: var(--ink-vault-cell-hover);
  }

  .vault-ctx-item:hover .vault-ctx-ico {
    color: var(--ink-text);
  }

  .vault-ctx-item.is-pinned .vault-ctx-ico {
    background: var(--ink-vault-cell-selected);
    color: var(--ink-accent-icon);
  }

  .vault-ctx-item.is-danger {
    color: var(--ink-danger-text);
  }

  .vault-ctx-item.is-danger .vault-ctx-ico {
    background: var(--ink-danger-soft);
    color: var(--ink-danger-text);
  }

  .vault-ctx-item.is-danger:hover {
    background: var(--ink-danger-soft);
  }

  .vault-ctx-sep {
    height: 1px;
    margin: 3px 6px;
    background: var(--ink-hair);
  }
</style>
