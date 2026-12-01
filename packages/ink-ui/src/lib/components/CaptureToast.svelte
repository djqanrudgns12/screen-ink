<script>
  import { tick } from 'svelte';
  import ImageSizeSelect from './ImageSizeSelect.svelte';
  import Icon from '../icons/Icon.svelte';
  import { t } from '../i18n/index.svelte.js';

  /**
   * 시안 C 최종: 우측 하단 캡처 완료 프리뷰 카드 (`420×118px`).
   * 좌측 16:10 썸네일 + 우측 3행 계층(상태/제목 + 제안/대상 + 액션 알약) + 하단 매립형 2px 진행 바.
   * `[파일로 저장 | ▾]` 클릭 시 420×118 크기 그대로 인플레이스 포맷/화질/1× 옵션 뷰로 전환된다.
   * @type {{
   *   view: import('../models/captureToast.js').buildCaptureToastView extends (...a: any[]) => infer R ? R : any,
   *   progress?: number,
   *   paused?: boolean,
   *   entering?: boolean,
   *   leaving?: boolean,
   *   optionsOpen?: boolean,
   *   saving?: boolean,
   *   onAction?: (action: string) => void,
   *   onToggleOptions?: (open: boolean) => void,
   *   onSaveWith?: (opts: import('@screen-ink/client').SaveImageOverride) => void,
   *   onSaveAsWith?: (opts: import('@screen-ink/client').SaveImageOverride) => void,
   *   onDismiss?: () => void,
   *   onmouseenter?: () => void,
   *   onmouseleave?: () => void,
   *   onfocusin?: (e: FocusEvent) => void,
   *   onfocusout?: (e: FocusEvent) => void,
   *   class?: string,
   * }}
   */
  let {
    view,
    progress = 1,
    paused = false,
    entering = false,
    leaving = false,
    optionsOpen = false,
    saving = false,
    onAction = undefined,
    onToggleOptions = undefined,
    onSaveWith = undefined,
    onSaveAsWith = undefined,
    onDismiss = undefined,
    onmouseenter = undefined,
    onmouseleave = undefined,
    onfocusin = undefined,
    onfocusout = undefined,
    class: className = '',
  } = $props();

  let clampedProgress = $derived(Math.max(0, Math.min(1, Number.isFinite(progress) ? progress : 1)));

  let draftFormat = $state('png');
  let draftQuality = $state('balanced');
  /** @type {import('@screen-ink/client').ImageScaleMode} */
  let draftScaleMode = $state('native');
  let lastViewId = -1;
  /** @type {HTMLElement | null} */
  let cardEl = $state(null);
  /** @type {HTMLDivElement | null} */
  let optionsEl = $state(null);
  let prevOptionsOpen = false;

  $effect(() => {
    const id = view?.id ?? -1;
    const def = view?.defaultOpts;
    if (id !== lastViewId || !optionsOpen) {
      lastViewId = id;
      draftFormat = def?.format ?? 'png';
      draftQuality = def?.quality ?? 'balanced';
      draftScaleMode = def?.scaleMode ?? 'native';
    }
  });

  $effect(() => {
    const wasOpen = prevOptionsOpen;
    prevOptionsOpen = optionsOpen;
    if (!optionsOpen) {
      if (wasOpen) {
        let alive = true;
        void tick().then(() => {
          if (!alive || !cardEl) return;
          const caretBtn = /** @type {HTMLElement | null} */ (
            cardEl.querySelector('.ink-toast-split-caret')
          );
          caretBtn?.focus();
        });
        return () => {
          alive = false;
        };
      }
      return;
    }
    let alive = true;
    void tick().then(() => {
      if (!alive || !optionsEl) return;
      const firstBtn = /** @type {HTMLElement | null} */ (
        optionsEl.querySelector('button:not(:disabled)')
      );
      firstBtn?.focus();
    });
    return () => {
      alive = false;
    };
  });

  function currentOpts() {
    return {
      format: /** @type {'png'|'jpg'|'webp'} */ (draftFormat),
      quality: /** @type {'sharp'|'balanced'|'compact'} */ (draftQuality),
      scaleMode: draftScaleMode,
    };
  }

  function submitSaveWith() {
    if (saving) return;
    onSaveWith?.(currentOpts());
  }

  function submitSaveAsWith() {
    if (saving) return;
    if (onSaveAsWith) {
      onSaveAsWith(currentOpts());
    } else {
      onAction?.('capture.saveLastAs');
    }
  }

  /** @param {KeyboardEvent} e */
  function handleOptionsKeyDown(e) {
    if (!optionsOpen) return;
    if (e.key === 'Escape') {
      e.preventDefault();
      e.stopPropagation();
      onToggleOptions?.(false);
      return;
    }
    if (e.key === 'Tab' && optionsEl) {
      const items = [...optionsEl.querySelectorAll('button:not(:disabled), select:not(:disabled)')];
      if (!items.length) return;
      e.preventDefault();
      const idx = items.indexOf(/** @type {Element} */ (document.activeElement));
      const next = e.shiftKey
        ? (idx <= 0 ? items.length - 1 : idx - 1)
        : (idx + 1) % items.length;
      /** @type {HTMLElement} */ (items[next]).focus();
    }
  }

  function handleContextMenu(e) {
    e.preventDefault();
    onDismiss?.();
  }
</script>

{#if view}
  <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
  <section
    bind:this={cardEl}
    class="ink-toast-card {className}"
    class:is-entering={entering}
    class:is-leaving={leaving}
    class:is-paused={paused}
    class:is-options={optionsOpen}
    role="status"
    aria-live="polite"
    aria-label={view.ariaLabel}
    {onmouseenter}
    {onmouseleave}
    {onfocusin}
    {onfocusout}
    onkeydown={handleOptionsKeyDown}
    oncontextmenu={handleContextMenu}
  >
    {#if optionsOpen}
      <div class="ink-toast-options" bind:this={optionsEl}>
        <div class="ink-toast-opt-row">
          <div class="ink-toast-seg" role="group" aria-label={t('captureToast.options.formatAria')}>
            {#each ['png', 'jpg', 'webp'] as fmt (fmt)}
              <button
                type="button"
                class="ink-toast-seg-btn ink-focus"
                class:is-active={draftFormat === fmt}
                aria-pressed={draftFormat === fmt}
                onclick={() => (draftFormat = fmt)}
              >
                {fmt === 'png' ? 'PNG' : fmt === 'jpg' ? 'JPG' : 'WebP'}
              </button>
            {/each}
          </div>

          <ImageSizeSelect bind:value={draftScaleMode} canScale1x={view.canScale1x} />

          <button
            type="button"
            class="ink-toast-close ink-focus"
            aria-label={t('captureToast.options.back')}
            onclick={() => onToggleOptions?.(false)}
          >
            <Icon name="close" size={12} stroke={2} />
          </button>
        </div>

        <div class="ink-toast-opt-row">
          <div
            class="ink-toast-seg"
            class:is-disabled={draftFormat === 'png'}
            role="group"
            aria-label={t('captureToast.options.qualityAria')}
          >
            {#each ['sharp', 'balanced', 'compact'] as q (q)}
              <button
                type="button"
                class="ink-toast-seg-btn ink-focus"
                class:is-active={draftQuality === q}
                disabled={draftFormat === 'png'}
                aria-pressed={draftQuality === q}
                onclick={() => (draftQuality = q)}
              >
                {t(`capture.saveOpts.${q}`)}
              </button>
            {/each}
          </div>

          {#if draftFormat === 'png'}
            <span class="ink-toast-opt-note">{t('captureToast.options.lossless')}</span>
          {/if}
        </div>

        <div class="ink-toast-row-actions">
          <button
            type="button"
            class="ink-toast-cta is-amber ink-focus"
            disabled={saving}
            onclick={submitSaveWith}
          >
            {saving ? t('captureToast.options.saving') : t('captureToast.options.save')}
          </button>
          <button
            type="button"
            class="ink-toast-secondary ink-focus"
            disabled={saving}
            onclick={submitSaveAsWith}
          >
            {t('captureToast.action.saveAs')}
          </button>
        </div>
      </div>
    {:else}
      <div class="ink-toast-thumb">
        {#if view.thumbUrl}
          <img src={view.thumbUrl} alt="" draggable="false" />
        {:else}
          <div class="ink-toast-thumb-empty" aria-hidden="true">
            <Icon name="region" size={20} stroke={1.6} />
          </div>
        {/if}

        {#if view.hexChip}
          <button
            type="button"
            class="ink-toast-hex-pill ink-mono ink-focus"
            onclick={() => onAction?.(view.hexChip.action)}
            title={view.hexChip.label}
          >
            <span class="ink-toast-hex-swatch" style:background={view.hexChip.label}></span>
            <span>{view.hexChip.label}</span>
          </button>
        {/if}

        <span class="ink-toast-size-pill ink-mono">{view.sizeLabel}</span>
      </div>

      <div class="ink-toast-body">
        <div class="ink-toast-row-head">
          <span class="ink-toast-badge" aria-hidden="true">
            <Icon name="check" size={12} stroke={2.4} />
          </span>
          {#key `${view.id}:${view.title}`}
            <span class="ink-toast-title">{view.title}</span>
          {/key}
          <button
            type="button"
            class="ink-toast-close ink-focus"
            aria-label={view.dismissAria}
            onclick={() => onDismiss?.()}
          >
            <Icon name="close" size={12} stroke={2} />
          </button>
        </div>

        <div class="ink-toast-row-sub">
          {#if view.subLead}
            <span class="ink-toast-sub-lead">{view.subLead}</span>
          {/if}
          {#if view.subLead && view.subTarget}
            <span class="ink-toast-sub-sep" aria-hidden="true">·</span>
          {/if}
          {#if view.subTarget}
            <span class="ink-toast-sub-target ink-mono" title={view.subTargetTitle}>
              {view.subTarget}
            </span>
          {/if}
          {#if view.savedSizeLabel}
            <span class="ink-toast-sub-sep" aria-hidden="true">·</span>
            <span class="ink-toast-sub-lead ink-mono">{view.savedSizeLabel}</span>
          {/if}
          {#if view.occludedNote}
            <span class="ink-toast-sub-sep" aria-hidden="true">·</span>
            <span class="ink-toast-sub-lead">{view.occludedNote}</span>
          {/if}
        </div>

        <div class="ink-toast-row-actions">
          {#if view.showFormatSplit}
            <div class="ink-toast-split">
              <button
                type="button"
                class="ink-toast-cta ink-toast-split-main ink-focus"
                class:is-amber={view.primary.tone === 'amber'}
                class:is-light={view.primary.tone === 'light'}
                disabled={saving}
                onclick={() => onAction?.(view.primary.action)}
              >
                {view.primary.label}
              </button>
              <button
                type="button"
                class="ink-toast-cta ink-toast-split-caret ink-focus"
                class:is-amber={view.primary.tone === 'amber'}
                class:is-light={view.primary.tone === 'light'}
                disabled={saving}
                aria-label={t('captureToast.action.options')}
                aria-expanded={optionsOpen}
                onclick={() => onToggleOptions?.(true)}
              >
                <span aria-hidden="true">▾</span>
              </button>
            </div>
          {:else}
            <button
              type="button"
              class="ink-toast-cta ink-focus"
              class:is-amber={view.primary.tone === 'amber'}
              class:is-light={view.primary.tone === 'light'}
              disabled={saving && view.primary.action === 'capture.saveLast'}
              onclick={() => onAction?.(view.primary.action)}
            >
              {view.primary.label}
            </button>
          {/if}

          {#if view.secondary}
            <button
              type="button"
              class="ink-toast-secondary ink-focus"
              onclick={() => onAction?.(view.secondary.action)}
            >
              {view.secondary.label}
            </button>
          {/if}

          {#if view.drawAction}
            <button
              type="button"
              class="ink-toast-draw ink-focus"
              title={view.drawAction.title}
              aria-label={view.drawAction.ariaLabel}
              onclick={() => onAction?.(view.drawAction.action)}
            >
              <Icon name="draw" size={14} stroke={1.8} />
            </button>
          {/if}
        </div>
      </div>
    {/if}

    {#if view.showProgress}
      <div class="ink-toast-progress" aria-hidden="true">
        <div
          class="ink-toast-progress-fill"
          style:transform={`scaleX(${clampedProgress})`}
        ></div>
      </div>
    {/if}
  </section>
{/if}

<style>
  .ink-toast-card {
    box-sizing: border-box;
    width: 420px;
    height: 118px;
    padding: 12px 14px 14px 12px;
    border-radius: 16px;
    position: relative;
    overflow: hidden;
    display: flex;
    align-items: stretch;
    gap: 12px;
    background: var(--ink-toast-bg);
    border: 1px solid var(--ink-toast-border);
    box-shadow: var(--ink-toast-shadow);
    backdrop-filter: blur(22px) saturate(140%);
    -webkit-backdrop-filter: blur(22px) saturate(140%);
    color: var(--ink-toast-text);
    font-family: var(--ink-font-sans);
    user-select: none;
    pointer-events: auto;
  }

  .ink-toast-card.is-entering {
    animation: ink-toast-enter 200ms cubic-bezier(0.2, 0, 0, 1) forwards;
  }

  .ink-toast-card.is-leaving {
    animation: ink-toast-leave 160ms ease-in forwards;
    pointer-events: none;
  }

  @keyframes ink-toast-enter {
    from {
      opacity: 0;
      transform: translateY(10px) scale(0.97);
    }
    to {
      opacity: 1;
      transform: translateY(0) scale(1);
    }
  }

  @keyframes ink-toast-leave {
    from {
      opacity: 1;
      transform: translateY(0);
    }
    to {
      opacity: 0;
      transform: translateY(6px);
    }
  }

  .ink-toast-thumb {
    width: 138px;
    height: 92px;
    flex: none;
    border-radius: 10px;
    overflow: hidden;
    position: relative;
    background: var(--ink-toast-thumb-bg);
    box-shadow: inset 0 0 0 1px var(--ink-toast-thumb-ring);
  }

  .ink-toast-thumb img {
    display: block;
    width: 100%;
    height: 100%;
    object-fit: cover;
  }

  .ink-toast-thumb-empty {
    width: 100%;
    height: 100%;
    display: grid;
    place-items: center;
    color: var(--ink-toast-text-meta);
  }

  .ink-toast-size-pill {
    position: absolute;
    right: 6px;
    bottom: 6px;
    padding: 2px 6px;
    border-radius: 5px;
    background: var(--ink-toast-pill-bg);
    color: var(--ink-toast-text);
    font-size: 10.5px;
    font-weight: 500;
    line-height: 1.2;
    font-variant-numeric: tabular-nums;
    letter-spacing: 0.01em;
    pointer-events: none;
  }

  .ink-toast-hex-pill {
    position: absolute;
    left: 6px;
    bottom: 6px;
    display: inline-flex;
    align-items: center;
    gap: 4px;
    padding: 2px 5px;
    border: 0;
    border-radius: 5px;
    background: var(--ink-toast-hex-bg);
    color: var(--ink-toast-text);
    font-size: 10px;
    line-height: 1.2;
    cursor: pointer;
    transition: background-color 120ms ease;
  }

  .ink-toast-hex-pill:hover {
    background: var(--ink-toast-hex-hover-bg);
  }

  .ink-toast-hex-swatch {
    width: 8px;
    height: 8px;
    border-radius: 2px;
    box-shadow: inset 0 0 0 1px var(--ink-toast-hex-swatch-ring);
  }

  .ink-toast-body {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
  }

  .ink-toast-row-head {
    height: 22px;
    display: flex;
    align-items: center;
    gap: 7px;
    min-width: 0;
  }

  .ink-toast-badge {
    width: 16px;
    height: 16px;
    flex: none;
    border-radius: 50%;
    display: grid;
    place-items: center;
    background: var(--ink-toast-ok-bg);
    color: var(--ink-toast-ok);
  }

  .ink-toast-title {
    min-width: 0;
    font-size: 13.5px;
    font-weight: 600;
    line-height: 1.2;
    letter-spacing: -0.01em;
    color: var(--ink-toast-text);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
    animation: ink-toast-swap 120ms ease-out;
  }

  @keyframes ink-toast-swap {
    from {
      opacity: 0.45;
    }
    to {
      opacity: 1;
    }
  }

  .ink-toast-close {
    margin-left: auto;
    flex: none;
    width: 22px;
    height: 22px;
    border: 0;
    border-radius: 50%;
    display: grid;
    place-items: center;
    background: transparent;
    color: var(--ink-toast-close-text);
    cursor: pointer;
    transition: background-color 120ms ease, color 120ms ease;
  }

  .ink-toast-close:hover {
    background: var(--ink-toast-cta-ghost-bg);
    color: var(--ink-toast-text);
  }

  .ink-toast-row-sub {
    height: 18px;
    margin-top: 2px;
    display: flex;
    align-items: center;
    gap: 5px;
    min-width: 0;
    overflow: hidden;
  }

  .ink-toast-sub-lead {
    flex: none;
    font-size: 11.5px;
    font-weight: 400;
    color: var(--ink-toast-text-sub);
    white-space: nowrap;
  }

  .ink-toast-sub-sep {
    flex: none;
    font-size: 11px;
    color: var(--ink-toast-text-meta);
  }

  .ink-toast-sub-target {
    min-width: 0;
    font-size: 11px;
    font-weight: 400;
    color: var(--ink-toast-text-meta);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .ink-toast-row-actions {
    height: 28px;
    margin-top: auto;
    display: flex;
    align-items: center;
    gap: 6px;
    min-width: 0;
  }

  .ink-toast-cta,
  .ink-toast-secondary,
  .ink-toast-draw {
    border: 0;
    font-family: var(--ink-font-sans);
    cursor: pointer;
    transition: opacity 120ms ease, background-color 120ms ease, transform 90ms ease;
  }

  .ink-toast-cta:active,
  .ink-toast-secondary:active,
  .ink-toast-draw:active {
    transform: scale(0.97);
  }

  .ink-toast-cta {
    height: 28px;
    padding: 0 12px;
    border-radius: 999px;
    font-size: 12px;
    font-weight: 600;
    white-space: nowrap;
    flex: none;
  }

  .ink-toast-cta.is-amber {
    background: var(--ink-toast-cta-amber-bg);
    color: var(--ink-toast-cta-amber-text);
  }

  .ink-toast-cta.is-amber:hover {
    opacity: 0.92;
  }

  .ink-toast-cta.is-light {
    background: var(--ink-toast-cta-light-bg);
    color: var(--ink-toast-cta-light-text);
  }

  .ink-toast-cta.is-light:hover {
    opacity: 0.9;
  }

  .ink-toast-secondary {
    height: 28px;
    padding: 0 10px;
    border-radius: 999px;
    font-size: 12px;
    font-weight: 500;
    white-space: nowrap;
    flex: none;
    background: var(--ink-toast-cta-ghost-bg);
    box-shadow: inset 0 0 0 1px var(--ink-toast-cta-ghost-border);
    color: var(--ink-toast-cta-ghost-text);
  }

  .ink-toast-secondary:hover {
    background: var(--ink-toast-cta-ghost-hover-bg);
  }

  .ink-toast-draw {
    margin-left: auto;
    flex: none;
    width: 28px;
    height: 28px;
    border-radius: 50%;
    display: grid;
    place-items: center;
    background: var(--ink-toast-cta-ghost-bg);
    box-shadow: inset 0 0 0 1px var(--ink-toast-cta-ghost-border);
    color: var(--ink-toast-draw-text);
  }

  .ink-toast-draw:hover {
    background: var(--ink-toast-cta-ghost-hover-bg);
    color: var(--ink-toast-text);
  }

  .ink-toast-split {
    display: inline-flex;
    align-items: center;
    flex: none;
    border-radius: 999px;
  }

  .ink-toast-split-main {
    border-top-right-radius: 0;
    border-bottom-right-radius: 0;
    padding-right: 9px;
  }

  .ink-toast-split-caret {
    border-top-left-radius: 0;
    border-bottom-left-radius: 0;
    padding: 0 8px 0 6px;
    border-left: 1px solid color-mix(in srgb, var(--ink-toast-cta-amber-text) 22%, transparent);
    font-size: 11px;
    display: inline-flex;
    align-items: center;
    justify-content: center;
  }

  .ink-toast-options {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    justify-content: space-between;
  }

  .ink-toast-opt-row {
    display: flex;
    align-items: center;
    gap: 6px;
    min-width: 0;
    height: 24px;
  }

  .ink-toast-seg {
    display: inline-flex;
    align-items: center;
    gap: 2px;
    padding: 2px;
    border-radius: 999px;
    background: var(--ink-toast-cta-ghost-bg);
    box-shadow: inset 0 0 0 1px var(--ink-toast-cta-ghost-border);
  }

  .ink-toast-seg.is-disabled {
    opacity: 0.45;
  }

  .ink-toast-seg-btn {
    height: 20px;
    padding: 0 9px;
    border: 0;
    border-radius: 999px;
    background: transparent;
    color: var(--ink-toast-text-sub);
    font-family: var(--ink-font-sans);
    font-size: 11px;
    font-weight: 500;
    cursor: pointer;
    white-space: nowrap;
    transition: background-color 120ms ease, color 120ms ease;
  }

  .ink-toast-seg-btn.is-active {
    background: var(--ink-toast-cta-amber-bg);
    color: var(--ink-toast-cta-amber-text);
    font-weight: 600;
  }

  .ink-toast-seg-btn:disabled {
    cursor: default;
  }


  .ink-toast-options {
    --ink-size-select-bg: var(--ink-toast-cta-ghost-bg);
    --ink-size-select-fg: var(--ink-toast-cta-ghost-text);
    --ink-size-select-border: var(--ink-toast-cta-ghost-border);
    --ink-size-select-h: 22px;
    --ink-size-select-opt-bg: var(--ink-toast-thumb-bg);
    --ink-size-select-opt-fg: var(--ink-toast-text);
  }

  .ink-toast-opt-note {
    font-size: 11px;
    color: var(--ink-toast-text-meta);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .ink-toast-cta:disabled,
  .ink-toast-secondary:disabled {
    opacity: 0.55;
    cursor: default;
    transform: none;
  }

  .ink-toast-progress {
    position: absolute;
    left: 0;
    right: 0;
    bottom: 0;
    height: 2px;
    background: var(--ink-toast-progress-track);
    pointer-events: none;
  }

  .ink-toast-progress-fill {
    width: 100%;
    height: 100%;
    transform-origin: left center;
    background: var(--ink-toast-progress-fill);
    transition: background-color 140ms ease;
    will-change: transform;
  }

  .ink-toast-card.is-paused .ink-toast-progress-fill {
    background: var(--ink-toast-progress-paused);
  }

  @media (prefers-reduced-motion: reduce) {
    .ink-toast-card.is-entering,
    .ink-toast-card.is-leaving,
    .ink-toast-title {
      animation: none;
    }
    .ink-toast-progress {
      display: none;
    }
  }

  @media (forced-colors: active) {
    .ink-toast-card {
      background: Canvas;
      color: CanvasText;
      border: 1px solid CanvasText;
      box-shadow: none;
      backdrop-filter: none;
    }
    .ink-toast-cta.is-amber,
    .ink-toast-cta.is-light {
      background: Highlight;
      color: HighlightText;
    }
    .ink-toast-secondary,
    .ink-toast-draw,
    .ink-toast-close {
      border: 1px solid ButtonText;
      color: ButtonText;
      background: ButtonFace;
    }
    .ink-toast-progress-fill {
      background: Highlight;
    }
  }
</style>
