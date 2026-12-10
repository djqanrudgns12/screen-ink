<script>
  import { tick } from 'svelte';
  import Icon from '../icons/Icon.svelte';
  import { t } from '../i18n/index.svelte.js';
  import { computeVaultPreviewRect, entryMetaLabel, formatVaultClock, highlightTokens } from '../models/vault.js';

  /**
   * 클립보드 보관함 `[eye]` 아이콘 호버·포커스 플로팅 프리뷰 카드.
   * - `pointer-events: none`으로 카드/버튼 호버 이탈과 간섭하지 않는다.
   * - containment 기준 상자 오차 자가 보정 + `computeVaultPreviewRect` 기반 상하 플립/클램프.
   * @type {{
   *   entry: any,
   *   anchorRect: { left: number, top: number, bottom: number, width: number, height: number },
   *   searchQuery?: string,
   * }}
   */
  let {
    entry,
    anchorRect,
    searchQuery = '',
  } = $props();

  /** @type {HTMLDivElement | null} */
  let cardEl = $state(null);
  let appliedLeft = $state(0);
  let appliedTop = $state(0);
  let ready = $state(false);

  let cardWidthClass = $derived(
    entry?.kind === 'image'
      ? 'is-image'
      : entry?.kind === 'color'
        ? 'is-color'
        : 'is-text',
  );

  let headerIcon = $derived(
    entry?.kind === 'image'
      ? 'image'
      : entry?.kind === 'url'
        ? 'external-link'
        : entry?.kind === 'color'
          ? 'palette'
          : 'clipboard',
  );

  $effect(() => {
    const a = anchorRect;
    const e = entry;
    if (!a || !e) return;
    let cancelled = false;
    ready = false;
    void tick().then(() => {
      if (cancelled || !cardEl) return;
      const rect = cardEl.getBoundingClientRect();
      const w = rect.width || cardEl.offsetWidth || 304;
      const h = rect.height || cardEl.offsetHeight || 180;
      const cbLeft = rect.left - appliedLeft;
      const cbTop = rect.top - appliedTop;

      const vw = typeof window !== 'undefined' ? window.innerWidth : 900;
      const vh = typeof window !== 'undefined' ? window.innerHeight : 640;

      const placed = computeVaultPreviewRect({
        anchorRect: a,
        cardSize: { width: w, height: h },
        viewport: { width: vw, height: vh },
        margin: 12,
        gap: 10,
      });

      appliedLeft = Math.round(placed.left - cbLeft);
      appliedTop = Math.round(placed.top - cbTop);
      ready = true;
    });
    return () => {
      cancelled = true;
    };
  });
</script>

{#if entry}
  <div
    bind:this={cardEl}
    class="vault-hover-preview {cardWidthClass}"
    class:is-positioned={ready}
    role="tooltip"
    style:left="{appliedLeft}px"
    style:top="{appliedTop}px"
  >
    <div class="vault-hp-head">
      <span class="vault-hp-ico" aria-hidden="true">
        <Icon name={headerIcon} size={12} />
      </span>
      <span class="vault-hp-meta ink-mono">
        {formatVaultClock(entry.updatedAt)} · {entryMetaLabel(entry, t)}
      </span>
    </div>

    <div class="vault-hp-body">
      {#if entry.kind === 'image' && entry.image}
        <div class="vault-hp-stage" class:is-checker={entry.image.hasAlpha}>
          <img
            class="vault-hp-img"
            src={entry.image.thumbUrl}
            alt={entryMetaLabel(entry, t)}
          />
        </div>
      {:else if entry.kind === 'color' && entry.color}
        <div class="vault-hp-color">
          <div class="vault-hp-swatch" style:background={entry.color.hex}></div>
          <div class="vault-hp-color-meta ink-mono">
            <span class="vault-hp-color-hex">{entry.color.hex}</span>
            <span class="vault-hp-color-rgb">{entry.color.rgb}</span>
          </div>
        </div>
      {:else}
        <pre class="vault-hp-text" class:is-url={entry.kind === 'url'}>{#each highlightTokens(entry.text || entry.preview, searchQuery) as tok, ti (ti)}<span class:is-hit={tok.hit}>{tok.text}</span>{/each}</pre>
      {/if}
    </div>
  </div>
{/if}

<style>
  .vault-hover-preview {
    position: fixed;
    z-index: 85;
    pointer-events: none;
    border-radius: 12px;
    background: var(--ink-vault-menu-bg);
    border: 1px solid var(--ink-vault-menu-border);
    box-shadow: var(--ink-vault-menu-shadow);
    overflow: hidden;
    opacity: 0;
    transform: translateY(3px) scale(0.985);
    transition:
      opacity 110ms var(--ink-ease),
      transform 110ms var(--ink-ease);
  }

  .vault-hover-preview.is-positioned {
    opacity: 1;
    transform: none;
  }

  .vault-hover-preview.is-image {
    width: min(304px, calc(100vw - 24px));
  }

  .vault-hover-preview.is-text {
    width: min(340px, calc(100vw - 24px));
  }

  .vault-hover-preview.is-color {
    width: min(280px, calc(100vw - 24px));
  }

  .vault-hp-head {
    display: flex;
    align-items: center;
    gap: 7px;
    padding: 7px 10px;
    background: var(--ink-vault-menu-head-bg);
    border-bottom: 1px solid var(--ink-hair);
  }

  .vault-hp-ico {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 20px;
    height: 20px;
    border-radius: 6px;
    background: var(--ink-vault-menu-icon-bg);
    color: var(--ink-sub);
    flex-shrink: 0;
  }

  .vault-hp-meta {
    font-size: 11px;
    font-weight: 500;
    color: var(--ink-sub);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .vault-hp-body {
    padding: 10px;
  }

  .vault-hp-stage {
    display: flex;
    align-items: center;
    justify-content: center;
    border-radius: 8px;
    border: 1px solid var(--ink-hair);
    background: var(--ink-vault-drawer-bg);
    padding: 4px;
    overflow: hidden;
  }

  .vault-hp-stage.is-checker {
    background-color: var(--ink-vault-checker-bg);
    background-image:
      linear-gradient(45deg, var(--ink-vault-checker-cell) 25%, transparent 25%),
      linear-gradient(-45deg, var(--ink-vault-checker-cell) 25%, transparent 25%),
      linear-gradient(45deg, transparent 75%, var(--ink-vault-checker-cell) 75%),
      linear-gradient(-45deg, transparent 75%, var(--ink-vault-checker-cell) 75%);
    background-size: 14px 14px;
    background-position: 0 0, 0 7px, 7px -7px, -7px 0;
  }

  .vault-hp-img {
    display: block;
    max-width: 280px;
    max-height: 180px;
    width: auto;
    height: auto;
    object-fit: contain;
    border-radius: 5px;
  }

  .vault-hp-text {
    margin: 0;
    font-family: inherit;
    font-size: 12px;
    line-height: 1.48;
    color: var(--ink-text);
    white-space: pre-wrap;
    word-break: keep-all;
    overflow-wrap: anywhere;
    display: -webkit-box;
    -webkit-line-clamp: 10;
    line-clamp: 10;
    -webkit-box-orient: vertical;
    overflow: hidden;
  }

  .vault-hp-text.is-url {
    color: var(--ink-accent);
    word-break: break-all;
  }

  .is-hit {
    background: var(--ink-vault-mark-bg);
    color: var(--ink-vault-mark-fg);
    border-radius: 3px;
    padding: 0 2px;
  }

  .vault-hp-color {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }

  .vault-hp-swatch {
    width: 100%;
    height: 80px;
    border-radius: 8px;
    border: 1px solid var(--ink-hair);
  }

  .vault-hp-color-meta {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    font-size: 11.5px;
  }

  .vault-hp-color-hex {
    font-weight: 600;
    color: var(--ink-text);
  }

  .vault-hp-color-rgb {
    color: var(--ink-sub);
  }

  @media (prefers-reduced-motion: reduce) {
    .vault-hover-preview {
      transition: none;
    }
  }
</style>
