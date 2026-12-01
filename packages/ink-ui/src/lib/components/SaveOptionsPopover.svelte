<script>
  import { tick } from 'svelte';
  import ImageSizeSelect from './ImageSizeSelect.svelte';
  import Icon from '../icons/Icon.svelte';
  import { t } from '../i18n/index.svelte.js';

  /**
   * 캡처 선택 툴바 `[저장 ▾]` 일회성 포맷·화질·배율 지정 팝오버 (`R-OUT-7`, `B-07`).
   * @type {{
   *   format?: 'png'|'jpg'|'webp',
   *   quality?: 'sharp'|'balanced'|'compact',
   *   scaleMode?: import('@screen-ink/client').ImageScaleMode,
   *   canScale1x?: boolean,
   *   x?: number,
   *   y?: number,
   *   side?: 'above' | 'below' | 'left' | 'right',
   *   arrowX?: number,
   *   showArrow?: boolean,
   *   onSaveWith?: (opts: import('@screen-ink/client').SaveImageOverride) => void,
   *   onClose?: () => void,
   *   onHover?: (over: boolean) => void,
   *   boxWidth?: number,
   *   boxHeight?: number,
   * }}
   */
  let {
    format = 'png',
    quality = 'balanced',
    scaleMode = 'native',
    canScale1x = false,
    x = 0,
    y = 0,
    side = 'above',
    arrowX = 124,
    showArrow = true,
    onSaveWith = () => {},
    onClose = () => {},
    onHover = () => {},
    boxWidth = $bindable(0),
    boxHeight = $bindable(0),
  } = $props();

  let draftFormat = $state('png');
  let draftQuality = $state('balanced');
  /** @type {import('@screen-ink/client').ImageScaleMode} */
  let draftScaleMode = $state('native');
  let syncedOnce = false;
  /** @type {HTMLDivElement | null} */
  let popoverEl = $state(null);

  $effect(() => {
    if (!syncedOnce) {
      syncedOnce = true;
      draftFormat = format;
      draftQuality = quality;
      draftScaleMode = scaleMode;
    }
  });

  $effect(() => {
    const el = popoverEl;
    if (!el) return;
    let alive = true;
    void tick().then(() => {
      if (!alive || !el) return;
      const first = /** @type {HTMLElement | null} */ (
        el.querySelector('button:not(:disabled), select:not(:disabled)')
      );
      first?.focus();
    });
    return () => {
      alive = false;
    };
  });

  /** @param {KeyboardEvent} e */
  function handleKeyDown(e) {
    if (e.key === 'Escape') {
      e.preventDefault();
      e.stopPropagation();
      onClose();
      return;
    }
    if (e.key === 'Tab' && popoverEl) {
      const items = [...popoverEl.querySelectorAll('button:not(:disabled), select:not(:disabled)')];
      if (!items.length) return;
      e.preventDefault();
      const idx = items.indexOf(/** @type {Element} */ (document.activeElement));
      const next = e.shiftKey
        ? (idx <= 0 ? items.length - 1 : idx - 1)
        : (idx + 1) % items.length;
      /** @type {HTMLElement} */ (items[next]).focus();
    }
  }

  /** @param {Event} e */
  function stop(e) {
    e.stopPropagation();
  }

  function submit() {
    onSaveWith({
      format: /** @type {'png'|'jpg'|'webp'} */ (draftFormat),
      quality: /** @type {'sharp'|'balanced'|'compact'} */ (draftQuality),
      scaleMode: draftScaleMode,
    });
  }
</script>

<div
  bind:this={popoverEl}
  class="ink-save-popover"
  role="dialog"
  tabindex="-1"
  aria-label={t('capture.action.saveOptions')}
  style:transform={`translate3d(${x}px, ${y}px, 0)`}
  bind:offsetWidth={boxWidth}
  bind:offsetHeight={boxHeight}
  onpointerenter={() => onHover(true)}
  onpointerleave={() => onHover(false)}
  onfocusin={() => onHover(true)}
  onfocusout={(e) => {
    if (
      e.currentTarget instanceof HTMLElement &&
      e.relatedTarget instanceof Node &&
      e.currentTarget.contains(e.relatedTarget)
    ) {
      return;
    }
    onHover(false);
  }}
  onkeydown={handleKeyDown}
  onpointerdown={stop}
  onpointermove={stop}
  onpointerup={stop}
  ondblclick={stop}
  oncontextmenu={(e) => {
    e.preventDefault();
    e.stopPropagation();
  }}
>
  {#if showArrow && (side === 'above' || side === 'below')}
    <span class="ink-save-arrow" data-side={side} style:left={`${arrowX}px`} aria-hidden="true"></span>
  {/if}

  <div class="ink-save-head">
    <span class="ink-save-title">{t('captureToast.options.title')}</span>
    <button
      type="button"
      class="ink-save-close ink-focus"
      aria-label={t('captureToast.action.dismiss')}
      onclick={() => onClose()}
    >
      <Icon name="close" size={12} stroke={2} />
    </button>
  </div>

  <div class="ink-save-section">
    <span class="ink-save-label">{t('captureToast.options.formatAria')}</span>
    <div class="ink-save-seg" role="group" aria-label={t('captureToast.options.formatAria')}>
      {#each ['png', 'jpg', 'webp'] as fmt (fmt)}
        <button
          type="button"
          class="ink-save-seg-btn ink-focus"
          class:active={draftFormat === fmt}
          aria-pressed={draftFormat === fmt}
          onclick={() => (draftFormat = fmt)}
        >
          {fmt === 'png' ? 'PNG' : fmt === 'jpg' ? 'JPG' : 'WebP'}
        </button>
      {/each}
    </div>
  </div>

  <div class="ink-save-section">
    <div class="ink-save-head">
      <span class="ink-save-label">{t('captureToast.options.qualityAria')}</span>
      {#if draftFormat === 'png'}
        <span class="ink-save-note">{t('captureToast.options.lossless')}</span>
      {/if}
    </div>
    <div class="ink-save-seg" class:disabled={draftFormat === 'png'} role="group" aria-label={t('captureToast.options.qualityAria')}>
      {#each ['sharp', 'balanced', 'compact'] as q (q)}
        <button
          type="button"
          class="ink-save-seg-btn ink-focus"
          class:active={draftQuality === q}
          disabled={draftFormat === 'png'}
          aria-pressed={draftQuality === q}
          onclick={() => (draftQuality = q)}
        >
          {t(`capture.saveOpts.${q}`)}
        </button>
      {/each}
    </div>
  </div>

  <ImageSizeSelect bind:value={draftScaleMode} {canScale1x} />

  <button type="button" class="ink-save-submit ink-focus" onclick={submit}>
    {t('captureToast.options.save')}
  </button>
</div>

<style>
  .ink-save-popover {
    --sp-bg: var(--ink-cw-bg);
    --sp-fg: var(--ink-cw-fg);
    --sp-sub: var(--ink-cw-sub);
    --sp-border: var(--ink-cw-border);
    --sp-soft: var(--ink-cw-soft);
    --sp-shadow: var(--ink-cw-shadow);
    --ink-size-select-opt-bg: var(--ink-surface);
    --ink-size-select-opt-fg: var(--ink-text);

    position: absolute;
    left: 0;
    top: 0;
    width: 248px;
    padding: 12px;
    box-sizing: border-box;
    border-radius: 14px;
    background: var(--sp-bg);
    color: var(--sp-fg);
    border: 1px solid var(--sp-border);
    box-shadow: var(--sp-shadow);
    backdrop-filter: blur(22px) saturate(1.4);
    -webkit-backdrop-filter: blur(22px) saturate(1.4);
    display: flex;
    flex-direction: column;
    gap: 10px;
    cursor: default;
    pointer-events: auto;
    will-change: transform;
    z-index: 7;
  }

  @media (prefers-reduced-transparency: reduce) {
    .ink-save-popover {
      --sp-bg: var(--ink-glass-solid);
      backdrop-filter: none;
      -webkit-backdrop-filter: none;
    }
  }

  .ink-save-arrow {
    position: absolute;
    width: 10px;
    height: 10px;
    background: var(--sp-bg);
    border-right: 1px solid var(--sp-border);
    border-bottom: 1px solid var(--sp-border);
    transform: translateX(-50%) rotate(45deg);
    pointer-events: none;
  }

  .ink-save-arrow[data-side='above'] {
    bottom: -6px;
  }

  .ink-save-arrow[data-side='below'] {
    top: -6px;
    transform: translateX(-50%) rotate(225deg);
  }

  .ink-save-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
  }

  .ink-save-title {
    font-size: 12px;
    font-weight: 600;
    color: var(--sp-fg);
  }

  .ink-save-close {
    width: 22px;
    height: 22px;
    border: 0;
    border-radius: 6px;
    display: grid;
    place-items: center;
    background: transparent;
    color: var(--sp-sub);
    cursor: pointer;
  }

  .ink-save-close:hover {
    background: var(--sp-soft);
    color: var(--sp-fg);
  }

  .ink-save-section {
    display: flex;
    flex-direction: column;
    gap: 5px;
  }

  .ink-save-label {
    font-size: 11px;
    font-weight: 600;
    color: var(--sp-sub);
  }

  .ink-save-note {
    font-size: 10.5px;
    color: var(--sp-sub);
  }

  .ink-save-seg {
    display: grid;
    grid-template-columns: repeat(3, 1fr);
    gap: 3px;
    padding: 2px;
    border-radius: 8px;
    background: var(--sp-soft);
  }

  .ink-save-seg.disabled {
    opacity: 0.48;
  }

  .ink-save-seg-btn {
    height: 24px;
    border: 0;
    border-radius: 6px;
    background: transparent;
    color: var(--sp-sub);
    font-size: 11.5px;
    font-weight: 500;
    cursor: pointer;
    transition: background-color 120ms ease, color 120ms ease;
  }

  .ink-save-seg-btn.active {
    background: var(--ink-accent);
    color: var(--ink-on-accent);
    font-weight: 600;
  }

  .ink-save-seg-btn:disabled {
    cursor: default;
  }

  .ink-save-submit {
    height: 30px;
    border: 0;
    border-radius: 8px;
    background: var(--ink-accent);
    color: var(--ink-on-accent);
    font-size: 12px;
    font-weight: 600;
    cursor: pointer;
  }

  .ink-save-submit:hover {
    filter: brightness(1.06);
  }
</style>
