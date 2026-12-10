<script>
  import Icon from '../icons/Icon.svelte';
  import { t } from '../i18n/index.svelte.js';
  import { formatVaultClock, highlightTokens } from '../models/vault.js';

  /**
   * 클립보드 보관함 카드 (3×3 그리드 및 전체 보기 모달 공용).
   * 주 복사 버튼과 우상단 액션 버튼들을 DOM 형제로 분리해 중첩 인터랙션과 키보드 가로채기를 방지한다.
   * @type {{
   *   entry: any,
   *   variant?: 'grid' | 'all',
   *   copied?: boolean,
   *   searchQuery?: string,
   *   showPreviewAction?: boolean,
   *   onCopy?: (entry: any) => void,
   *   onContextMenu?: (e: MouseEvent, entry: any) => void,
   *   onTogglePin?: (entry: any) => void,
   *   onDelete?: (entry: any) => void,
   *   onPreviewClick?: (entry: any, el: HTMLElement) => void,
   *   onPreviewEnter?: (entry: any, el: HTMLElement) => void,
   *   onPreviewLeave?: (entry: any) => void,
   * }}
   */
  let {
    entry,
    variant = 'grid',
    copied = false,
    searchQuery = '',
    showPreviewAction = false,
    onCopy = undefined,
    onContextMenu = undefined,
    onTogglePin = undefined,
    onDelete = undefined,
    onPreviewClick = undefined,
    onPreviewEnter = undefined,
    onPreviewLeave = undefined,
  } = $props();
</script>

<div
  class="vault-cell"
  class:vault-all-cell={variant === 'all'}
  class:is-pinned={entry.pinned}
  class:is-copied={copied}
  data-entry-id={entry.id}
>
  <button
    type="button"
    class="vault-cell-main ink-focus"
    aria-label={entry.preview || entry.kind}
    onclick={() => onCopy?.(entry)}
    oncontextmenu={(e) => onContextMenu?.(e, entry)}
  >
    <span class="vault-cell-top">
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
    </span>

    <span class="vault-cell-body">
      {#if entry.kind === 'image' && entry.image}
        <span class="vault-thumb-row">
          <img class="vault-thumb" src={entry.image.thumbUrl} alt="" loading="lazy" />
          <span class="vault-thumb-dims ink-mono">
            {entry.image.width}×{entry.image.height}
          </span>
        </span>
      {:else if entry.kind === 'color' && entry.color}
        <span class="vault-color-row">
          <span class="vault-swatch" style:background={entry.color.hex}></span>
          <span class="vault-color-copy">
            <span class="vault-color-hex ink-mono">{entry.color.hex}</span>
            <span class="vault-color-rgb ink-mono">{entry.color.rgb}</span>
          </span>
        </span>
      {:else if entry.kind === 'url'}
        <span class="vault-snippet is-url">
          {#each highlightTokens(entry.preview, searchQuery) as tok, ti (ti)}
            <span class:is-hit={tok.hit}>{tok.text}</span>
          {/each}
        </span>
      {:else}
        <span class="vault-snippet">
          {#each highlightTokens(entry.preview, searchQuery) as tok, ti (ti)}
            <span class:is-hit={tok.hit}>{tok.text}</span>
          {/each}
        </span>
      {/if}
    </span>
  </button>

  <div class="vault-cell-actions">
    {#if showPreviewAction}
      <button
        type="button"
        class="vault-mini-act is-preview ink-focus"
        aria-label={t('clipboard.action.preview')}
        title={t('clipboard.action.preview')}
        onclick={(e) => onPreviewClick?.(entry, e.currentTarget)}
        onpointerenter={(e) => onPreviewEnter?.(entry, e.currentTarget)}
        onfocus={(e) => onPreviewEnter?.(entry, e.currentTarget)}
        onpointerleave={() => onPreviewLeave?.(entry)}
        onblur={() => onPreviewLeave?.(entry)}
      >
        <Icon name="eye" size={14} />
      </button>
    {/if}

    <button
      type="button"
      class="vault-mini-act is-pin ink-focus"
      class:is-pinned={entry.pinned}
      aria-label={t(entry.pinned ? 'clipboard.ctx.unlock' : 'clipboard.ctx.lock')}
      title={t(entry.pinned ? 'clipboard.ctx.unlock' : 'clipboard.ctx.lock')}
      onclick={() => onTogglePin?.(entry)}
    >
      <Icon name="lock" size={14} />
    </button>

    <button
      type="button"
      class="vault-mini-act is-danger ink-focus"
      aria-label={t('clipboard.ctx.delete')}
      title={t('clipboard.ctx.delete')}
      onclick={() => onDelete?.(entry)}
    >
      <Icon name="trash" size={14} />
    </button>
  </div>

  {#if copied}
    <span class="vault-copied-pill" role="status">
      <Icon name="check" size={10} />
      <span>{t('clipboard.badge.copied')}</span>
    </span>
  {/if}
</div>

<style>
  .vault-cell {
    position: relative;
    height: 88px;
    background: var(--ink-card);
    overflow: hidden;
    transition: background-color 120ms ease;
  }

  .vault-cell.is-pinned {
    background: color-mix(in srgb, var(--ink-vault-pin-bg) 45%, var(--ink-card));
  }

  .vault-cell:hover,
  .vault-cell:focus-within {
    background: var(--ink-vault-cell-hover);
  }

  .vault-cell-main {
    width: 100%;
    height: 100%;
    display: flex;
    flex-direction: column;
    justify-content: space-between;
    gap: 6px;
    padding: 8px 10px;
    border: none;
    background: transparent;
    color: inherit;
    font: inherit;
    text-align: left;
    cursor: pointer;
    overflow: hidden;
  }

  .vault-cell-top {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 4px;
    min-height: 16px;
    min-width: 0;
  }

  .vault-cell-meta {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    max-width: 100%;
    min-width: 0;
    font-size: 10.5px;
    color: var(--ink-muted);
    font-variant-numeric: tabular-nums;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .vault-pin-dot {
    width: 6px;
    height: 6px;
    border-radius: 999px;
    background: var(--ink-accent);
    flex-shrink: 0;
  }

  .vault-cell-actions {
    position: absolute;
    top: 6px;
    right: 6px;
    z-index: 2;
    display: inline-flex;
    align-items: center;
    gap: 4px;
    padding: 2px;
    border-radius: 9px;
    background: var(--ink-vault-actions-bg);
    border: 1px solid var(--ink-card-border);
    box-shadow: var(--ink-vault-actions-shadow);
    opacity: 0;
    pointer-events: none;
    transition: opacity 100ms ease;
  }

  .vault-cell:hover .vault-cell-actions,
  .vault-cell:focus-within .vault-cell-actions {
    opacity: 1;
    pointer-events: auto;
  }

  .vault-mini-act {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 26px;
    height: 26px;
    border: none;
    border-radius: 7px;
    background: transparent;
    color: var(--ink-sub);
    cursor: pointer;
    transition:
      background-color var(--ink-t-fast) var(--ink-ease),
      color var(--ink-t-fast) var(--ink-ease);
  }

  .vault-mini-act:hover {
    background: var(--ink-vault-cell-selected);
    color: var(--ink-text);
  }

  .vault-mini-act.is-pin.is-pinned {
    background: var(--ink-vault-cell-selected);
    color: var(--ink-accent-icon);
  }

  .vault-mini-act.is-danger:hover {
    background: var(--ink-danger-soft);
    color: var(--ink-danger-text);
  }

  .vault-cell-body {
    flex: 1;
    min-height: 0;
    display: flex;
    align-items: center;
    width: 100%;
  }

  .vault-snippet {
    margin: 0;
    width: 100%;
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
    height: 40px;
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

  @media (prefers-reduced-motion: reduce) {
    .vault-cell,
    .vault-cell-actions,
    .vault-mini-act {
      transition: none;
    }
  }
</style>
