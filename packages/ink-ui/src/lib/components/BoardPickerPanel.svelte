<script>
  import { tick } from 'svelte';
  import Icon from '../icons/Icon.svelte';
  import { t } from '../i18n/index.svelte.js';
  import {
    BOARD_TEMPLATE_MAP,
    DARK_BOARD_IDS,
    LIGHT_BOARD_IDS,
  } from '../ink/boardTemplates.js';
  import { BOARD_THUMB_URLS } from '../ink/boardThumbs.js';
  import { defaultDrawCombo, normalizeCombo } from '../ink/drawKeys.js';
  import { formatComboReadable } from '../models/shortcutDisplay.js';
  import { INK_COLORS, isLightColor } from '../models/palette.js';

  /**
   * 칠판 배경 피커 팝오버(Shift+B):
   * - 밝은 칠판(W) 5종 · 어두운 칠판(K) 5종 5:5 대칭 카드 그리드
   * - 최근 4종 칩, [기본 칠판으로 고정 ★], [원래 화면으로(draw 전용)], [이전 / N / + 새 페이지(board 전용)]
   * @type {{
   *   open?: boolean,
   *   currentId?: string,
   *   defaultId?: string,
   *   recentIds?: ReadonlyArray<string>,
   *   mode?: 'draw' | 'board' | 'capture',
   *   pageIndex?: number,
   *   pageCount?: number,
   *   platform?: 'windows' | 'macos',
   *   combos?: Record<string, string>,
   *   pos?: { x: number, y: number, side?: 'above' | 'below' },
   *   maxHeight?: number,
   *   boxWidth?: number,
   *   boxHeight?: number,
   *   onSelect?: (id: import('../ink/boardTemplates.js').BoardTemplateId, viaKeyboard?: boolean) => void,
   *   onPinDefault?: (id: import('../ink/boardTemplates.js').BoardTemplateId) => void,
   *   onBackToScreen?: () => void,
   *   onPrevPage?: () => void,
   *   onNextPage?: () => void,
   *   onNewPage?: () => void,
   *   onClose?: () => void,
   *   onHover?: (over: boolean) => void,
   * }}
   */
  let {
    open = false,
    currentId = 'frame',
    defaultId = 'white-dot',
    recentIds = [],
    mode = 'draw',
    pageIndex = 0,
    pageCount = 1,
    platform = 'windows',
    combos = {},
    pos = { x: 0, y: 0, side: 'above' },
    maxHeight = 560,
    boxWidth = $bindable(0),
    boxHeight = $bindable(0),
    onSelect = () => {},
    onPinDefault = () => {},
    onBackToScreen = () => {},
    onPrevPage = () => {},
    onNextPage = () => {},
    onNewPage = () => {},
    onClose = () => {},
    onHover = () => {},
  } = $props();

  /** @type {HTMLDivElement | null} */
  let panelEl = $state(null);

  const ALL_ORDER = [...LIGHT_BOARD_IDS, ...DARK_BOARD_IDS];

  let pickerShortcut = $derived.by(() => {
    const raw =
      combos && Object.prototype.hasOwnProperty.call(combos, 'd-board-picker')
        ? combos['d-board-picker']
        : defaultDrawCombo('d-board-picker', platform);
    const norm = normalizeCombo(raw, platform);
    return norm ? formatComboReadable(norm, platform) : '';
  });

  let validRecentIds = $derived(
    (Array.isArray(recentIds) ? recentIds : []).filter(
      (id) => Boolean(BOARD_TEMPLATE_MAP[/** @type {import('../ink/boardTemplates.js').BoardTemplateId} */ (id)]),
    ),
  );

  $effect(() => {
    if (!open) return;
    let alive = true;
    tick().then(() => {
      if (!alive || !panelEl) return;
      const targetId = BOARD_TEMPLATE_MAP[/** @type {import('../ink/boardTemplates.js').BoardTemplateId} */ (currentId)]
        ? currentId
        : LIGHT_BOARD_IDS[0];
      const btn = panelEl.querySelector(`[data-board-radio="${targetId}"]`);
      if (btn instanceof HTMLElement) btn.focus();
      else panelEl.focus();
    });
    return () => {
      alive = false;
    };
  });

  /** @param {Event} e */
  function stop(e) {
    e.stopPropagation();
  }

  /** @param {KeyboardEvent} ev */
  function handlePanelKeyDown(ev) {
    if (ev.isComposing || ev.keyCode === 229) return;
    if (ev.code === 'Escape' || ev.key === 'Escape') {
      ev.preventDefault();
      ev.stopPropagation();
      onClose();
      return;
    }
    const target = ev.target instanceof HTMLElement ? ev.target.closest('[data-board-radio]') : null;
    if (!target) return;
    const id = /** @type {import('../ink/boardTemplates.js').BoardTemplateId} */ (target.getAttribute('data-board-radio'));
    const idx = ALL_ORDER.indexOf(id);
    if (idx < 0) return;

    let nextIdx = -1;
    const isTwoCol = typeof window !== 'undefined' && Boolean(window.matchMedia?.('(max-width: 520px)')?.matches);
    const colStep = isTwoCol ? 2 : 5;
    if (ev.code === 'ArrowRight') nextIdx = (idx + 1) % ALL_ORDER.length;
    else if (ev.code === 'ArrowLeft') nextIdx = (idx - 1 + ALL_ORDER.length) % ALL_ORDER.length;
    else if (ev.code === 'ArrowDown') nextIdx = (idx + colStep) % ALL_ORDER.length;
    else if (ev.code === 'ArrowUp') nextIdx = (idx - colStep + ALL_ORDER.length) % ALL_ORDER.length;

    if (nextIdx >= 0) {
      ev.preventDefault();
      ev.stopPropagation();
      const nextBtn = panelEl?.querySelector(`[data-board-radio="${ALL_ORDER[nextIdx]}"]`);
      if (nextBtn instanceof HTMLElement) {
        nextBtn.focus();
        nextBtn.scrollIntoView?.({ block: 'nearest' });
      }
      return;
    }

    if (ev.code === 'Enter' || ev.code === 'NumpadEnter' || ev.code === 'Space') {
      ev.preventDefault();
      ev.stopPropagation();
      onSelect(id, true);
    }
  }
</script>

{#if open}
  <div
    bind:this={panelEl}
    bind:offsetWidth={boxWidth}
    bind:offsetHeight={boxHeight}
    class="ink-board-picker ink-draw-ui"
    role="dialog"
    aria-modal="false"
    aria-label={t('draw.boardPicker.title')}
    tabindex="-1"
    data-side={pos.side ?? 'above'}
    style:left={`${pos.x}px`}
    style:top={`${pos.y}px`}
    style:max-height={`${Math.max(180, Math.round(maxHeight))}px`}
    onpointerenter={() => onHover(true)}
    onpointerleave={() => onHover(false)}
    onpointerdown={stop}
    onpointermove={(e) => {
      onHover(true);
      stop(e);
    }}
    onpointerup={stop}
    ondblclick={stop}
    onwheel={stop}
    onkeydown={handlePanelKeyDown}
    oncontextmenu={(e) => {
      e.preventDefault();
      e.stopPropagation();
    }}
  >
    <div class="ink-bp-head">
      <div class="ink-bp-title-row">
        <span class="ink-bp-title">{t('draw.boardPicker.title')}</span>
        {#if pickerShortcut}
          <kbd class="ink-bp-kbd ink-mono">{pickerShortcut}</kbd>
        {/if}
      </div>
      <div class="ink-bp-head-actions">
        {#if mode === 'draw' && currentId !== 'frame'}
          <button type="button" class="ink-bp-screen-btn" onclick={onBackToScreen}>
            <Icon name="monitor" size={14} accent={false} />
            <span>{t('draw.boardPicker.backToScreen')}</span>
          </button>
        {/if}
        <button type="button" class="ink-bp-close" aria-label={t('draw.action.close')} onclick={onClose}>
          <Icon name="close" size={14} accent={false} />
        </button>
      </div>
    </div>

    <div class="ink-bp-scroll">
      {#if validRecentIds.length > 0}
        <div class="ink-bp-recent" aria-label={t('draw.boardPicker.recent')}>
          <span class="ink-bp-section-label">{t('draw.boardPicker.recent')}</span>
          <div class="ink-bp-recent-chips">
            {#each validRecentIds as rid (rid)}
              {@const tpl = BOARD_TEMPLATE_MAP[/** @type {import('../ink/boardTemplates.js').BoardTemplateId} */ (rid)]}
              <button
                type="button"
                class="ink-bp-chip"
                class:active={currentId === tpl.id}
                onclick={() => onSelect(tpl.id)}
              >
                <span
                  class="ink-bp-chip-dot"
                  class:light={isLightColor(tpl.fallbackHex)}
                  style:background={tpl.fallbackHex}
                  aria-hidden="true"
                ></span>
                <span>{t(tpl.shortLabelI18nKey)}</span>
              </button>
            {/each}
          </div>
        </div>
      {/if}

      <div class="ink-bp-groups" role="radiogroup" aria-label={t('draw.boardPicker.title')}>
        {#each [
          { key: 'light', label: t('draw.boardPicker.lightGroup'), ids: LIGHT_BOARD_IDS },
          { key: 'dark', label: t('draw.boardPicker.darkGroup'), ids: DARK_BOARD_IDS },
        ] as grp (grp.key)}
          <div class="ink-bp-group">
            <div class="ink-bp-section-label">{grp.label}</div>
            <div class="ink-bp-grid">
              {#each grp.ids as tid (tid)}
                {@const tpl = BOARD_TEMPLATE_MAP[tid]}
                {@const selected = currentId === tid}
                {@const isDefault = defaultId === tid}
                {@const penHex = INK_COLORS[tpl.recommendedColor] ?? INK_COLORS.K}
                <div class="ink-bp-card-wrap" class:selected>
                  <button
                    type="button"
                    class="ink-bp-card"
                    class:selected
                    role="radio"
                    aria-checked={selected}
                    aria-label={t(tpl.labelI18nKey)}
                    data-board-radio={tid}
                    onclick={() => onSelect(tid)}
                  >
                    <div class="ink-bp-thumb-box" style:background={tpl.fallbackHex}>
                      <img src={BOARD_THUMB_URLS[tid]} alt="" class="ink-bp-thumb" loading="eager" decoding="async" />
                      {#if selected}
                        <span class="ink-bp-check" aria-hidden="true">✓</span>
                      {/if}
                    </div>
                    <div class="ink-bp-card-meta">
                      <span class="ink-bp-card-name">{t(tpl.shortLabelI18nKey)}</span>
                      <span
                        class="ink-bp-pen-dot"
                        class:light={isLightColor(penHex)}
                        style:background={penHex}
                        title={t('draw.boardPicker.autoInkHint')}
                        aria-hidden="true"
                      ></span>
                    </div>
                  </button>
                  <button
                    type="button"
                    class="ink-bp-pin"
                    class:pinned={isDefault}
                    aria-pressed={isDefault}
                    aria-label={isDefault ? t('draw.boardPicker.pinnedDefault') : t('draw.boardPicker.pinDefault')}
                    title={isDefault ? t('draw.boardPicker.pinnedDefault') : t('draw.boardPicker.pinDefault')}
                    onclick={(e) => {
                      e.stopPropagation();
                      onPinDefault(tid);
                    }}
                  >
                    ★
                  </button>
                </div>
              {/each}
            </div>
          </div>
        {/each}
      </div>
    </div>

    {#if mode === 'board'}
      <div class="ink-bp-pages" aria-label={t('draw.boardPicker.pages')}>
        <div class="ink-bp-page-nav">
          <button
            type="button"
            class="ink-bp-page-btn"
            disabled={pageIndex <= 0}
            aria-label={t('draw.boardPicker.prevPage')}
            onclick={onPrevPage}
          >
            ◀
          </button>
          <span class="ink-bp-page-val ink-mono">{pageIndex + 1} / {pageCount}</span>
          <button
            type="button"
            class="ink-bp-page-btn"
            disabled={pageIndex >= pageCount - 1}
            aria-label={t('draw.boardPicker.nextPage')}
            onclick={onNextPage}
          >
            ▶
          </button>
        </div>
        <button type="button" class="ink-bp-new-page" onclick={onNewPage}>
          + {t('draw.boardPicker.newPage')}
        </button>
      </div>
    {/if}
  </div>
{/if}

<style>
  .ink-board-picker {
    position: fixed;
    width: min(468px, calc(100vw - 16px));
    max-height: min(560px, calc(100vh - 96px));
    display: flex;
    flex-direction: column;
    border-radius: 14px;
    background: var(--ink-dtb-bg);
    color: var(--ink-tb-fg);
    border: 1px solid var(--ink-tb-border);
    box-shadow: var(--ink-tb-shadow);
    backdrop-filter: blur(22px) saturate(1.35);
    -webkit-backdrop-filter: blur(22px) saturate(1.35);
    z-index: 26;
    overflow: hidden;
    outline: none;
    pointer-events: auto;
  }

  @media (prefers-reduced-transparency: reduce) {
    .ink-board-picker {
      background: var(--ink-glass-solid);
      backdrop-filter: none;
      -webkit-backdrop-filter: none;
    }
  }

  .ink-bp-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    padding: 10px 12px 8px;
    border-bottom: 1px solid var(--ink-tb-divider);
    flex: none;
  }

  .ink-bp-title-row {
    display: inline-flex;
    align-items: center;
    gap: 6px;
  }

  .ink-bp-title {
    font-size: 13px;
    font-weight: 600;
  }

  .ink-bp-kbd {
    font-size: 11px;
    padding: 1px 6px;
    border-radius: 5px;
    background: var(--ink-tb-hover);
    color: var(--ink-tb-sub);
  }

  .ink-bp-head-actions {
    display: inline-flex;
    align-items: center;
    gap: 6px;
  }

  .ink-bp-screen-btn {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    height: 26px;
    padding: 0 8px;
    border-radius: 7px;
    border: 1px solid var(--ink-tb-border);
    background: var(--ink-tb-hover);
    color: inherit;
    font-size: 11.5px;
    font-weight: 500;
    cursor: pointer;
  }

  .ink-bp-screen-btn:hover {
    background: var(--ink-tb-active-bg);
  }

  .ink-bp-close {
    width: 26px;
    height: 26px;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    border: 0;
    border-radius: 7px;
    background: transparent;
    color: var(--ink-tb-sub);
    cursor: pointer;
  }

  .ink-bp-close:hover {
    background: var(--ink-tb-hover);
    color: inherit;
  }

  .ink-bp-scroll {
    padding: 10px 12px 12px;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    gap: 10px;
  }

  .ink-bp-recent {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  .ink-bp-recent-chips {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }

  .ink-bp-chip {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    height: 26px;
    padding: 0 8px;
    border-radius: 999px;
    border: 1px solid var(--ink-tb-border);
    background: var(--ink-bp-card-bg);
    color: inherit;
    font-size: 11.5px;
    cursor: pointer;
  }

  .ink-bp-chip.active {
    border-color: var(--ink-accent);
    box-shadow: inset 0 0 0 1px var(--ink-accent);
  }

  .ink-bp-chip-dot,
  .ink-bp-pen-dot {
    width: 9px;
    height: 9px;
    border-radius: 999px;
    flex: none;
    box-shadow: var(--ink-draw-dot-ring);
  }

  .ink-bp-chip-dot.light,
  .ink-bp-pen-dot.light {
    box-shadow: var(--ink-swatch-ring-dark-on-light);
  }

  .ink-bp-groups {
    display: flex;
    flex-direction: column;
    gap: 10px;
  }

  .ink-bp-group {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  .ink-bp-section-label {
    font-size: 11px;
    font-weight: 600;
    color: var(--ink-tb-sub);
  }

  .ink-bp-grid {
    display: grid;
    grid-template-columns: repeat(5, minmax(0, 1fr));
    gap: 6px;
  }

  @media (max-width: 520px) {
    .ink-bp-grid {
      grid-template-columns: repeat(2, minmax(0, 1fr));
    }
  }

  .ink-bp-card-wrap {
    position: relative;
  }

  .ink-bp-card {
    width: 100%;
    padding: 4px;
    border-radius: 9px;
    border: 1px solid var(--ink-tb-border);
    background: var(--ink-bp-subtle-bg);
    color: inherit;
    display: flex;
    flex-direction: column;
    gap: 4px;
    cursor: pointer;
    text-align: left;
    transition:
      border-color 120ms ease-out,
      background-color 120ms ease-out;
  }

  .ink-bp-card:hover {
    background: var(--ink-tb-hover);
  }

  .ink-bp-card.selected {
    border-color: var(--ink-accent);
    box-shadow: inset 0 0 0 1px var(--ink-accent);
    background: var(--ink-tb-active-bg);
  }

  .ink-bp-card:focus-visible,
  .ink-bp-pin:focus-visible,
  .ink-bp-screen-btn:focus-visible,
  .ink-bp-close:focus-visible,
  .ink-bp-chip:focus-visible,
  .ink-bp-page-btn:focus-visible,
  .ink-bp-new-page:focus-visible {
    outline: 2px solid var(--ink-accent);
    outline-offset: 1px;
  }

  .ink-bp-thumb-box {
    position: relative;
    width: 100%;
    aspect-ratio: 16 / 9;
    border-radius: 6px;
    overflow: hidden;
    border: 1px solid var(--ink-tb-border);
  }

  .ink-bp-thumb {
    width: 100%;
    height: 100%;
    object-fit: cover;
    display: block;
  }

  .ink-bp-check {
    position: absolute;
    top: 3px;
    right: 3px;
    width: 16px;
    height: 16px;
    border-radius: 999px;
    background: var(--ink-accent);
    color: var(--ink-pen-fg-light);
    font-size: 10px;
    font-weight: 700;
    display: inline-flex;
    align-items: center;
    justify-content: center;
  }

  .ink-bp-card-meta {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 4px;
    padding: 0 2px;
  }

  .ink-bp-card-name {
    font-size: 10.5px;
    line-height: 1.25;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .ink-bp-pin {
    position: absolute;
    top: 6px;
    left: 6px;
    width: 18px;
    height: 18px;
    border: 0;
    border-radius: 5px;
    background: var(--ink-bp-pin-bg);
    color: var(--ink-bp-pin-fg);
    font-size: 10px;
    line-height: 1;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    cursor: pointer;
    opacity: 0;
    transition: opacity 120ms ease-out;
  }

  .ink-bp-card-wrap:hover .ink-bp-pin,
  .ink-bp-card-wrap:focus-within .ink-bp-pin,
  .ink-bp-pin.pinned {
    opacity: 1;
  }

  .ink-bp-pin.pinned {
    color: var(--ink-bp-pin-active);
    background: var(--ink-bp-pin-bg-active);
  }

  .ink-bp-pages {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    padding: 8px 12px;
    border-top: 1px solid var(--ink-tb-divider);
    flex: none;
  }

  .ink-bp-page-nav {
    display: inline-flex;
    align-items: center;
    gap: 6px;
  }

  .ink-bp-page-btn,
  .ink-bp-new-page {
    height: 26px;
    padding: 0 9px;
    border-radius: 7px;
    border: 1px solid var(--ink-tb-border);
    background: var(--ink-bp-card-bg);
    color: inherit;
    font-size: 11.5px;
    cursor: pointer;
  }

  .ink-bp-page-btn:disabled {
    opacity: 0.35;
    cursor: default;
  }

  .ink-bp-page-val {
    font-size: 11.5px;
    color: var(--ink-tb-sub);
  }

  @media (prefers-reduced-motion: reduce) {
    .ink-bp-card,
    .ink-bp-pin {
      transition: none;
    }
  }

  @media (forced-colors: active) {
    .ink-board-picker,
    .ink-bp-card,
    .ink-bp-chip {
      forced-color-adjust: none;
      background: Canvas;
      color: CanvasText;
      border-color: ButtonBorder;
    }

    .ink-bp-card.selected,
    .ink-bp-chip.active {
      border-color: Highlight;
      box-shadow: inset 0 0 0 1px Highlight;
    }
  }
</style>
