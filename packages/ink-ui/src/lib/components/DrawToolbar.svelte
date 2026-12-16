<script>
  import { onDestroy } from 'svelte';
  import Icon from '../icons/Icon.svelte';
  import AnnotateGlyph from './AnnotateGlyph.svelte';
  import { t } from '../i18n/index.svelte.js';
  import { resolveInkColor } from '../ink/canvasRender.js';
  import { getBoardTemplate } from '../ink/boardTemplates.js';
  import { isLightColor } from '../models/palette.js';
  import { computeToolbarTooltipPosition } from '../models/tooltipPosition.js';
  import {
    DRAW_TOOLBAR_BOTTOM_PX,
    DRAW_TOOLBAR_DIM_OPACITY,
    DRAW_TOOLBAR_HISTORY,
    DRAW_TOOLBAR_TOOLS,
    formatDrawTooltip,
    resolveBoardToggleAction,
  } from '../models/drawToolbar.js';

  /**
   * 그리기·칠판 아래 가운데 유리 알약 도구 막대(R2-DRAW-TB):
   * - 도구: 펜 · 형광펜 · 지우개 · 도형(직선 · 사각형 · 원) · 글자
   * - 색·굵기 단추(현재 색 점 + 굵기 숫자)
   * - 되돌리기 · 다시 하기
   * - 칠판 ↔ 화면 전환 · 다 지우기 · 닫기
   * @type {{
   *   activeTool: string,
   *   color?: string,
   *   sizeValue?: number,
   *   sizeUnit?: 'px' | 'pt',
   *   background?: import('../ink/boardTemplates.js').InkBackground,
   *   autoInkColor?: boolean,
   *   mode?: 'draw' | 'board' | 'capture',
   *   zoomLinked?: boolean,
   *   canUndo?: boolean,
   *   canRedo?: boolean,
   *   hasItems?: boolean,
   *   panelOpen?: boolean,
   *   boardPickerOpen?: boolean,
   *   saveMenuOpen?: boolean,
   *   dimmed?: boolean,
   *   interactive?: boolean,
   *   platform?: 'windows' | 'macos',
   *   combos?: Record<string, string>,
   *   onTool?: (tool: (typeof DRAW_TOOLBAR_TOOLS)[number]) => void,
   *   onStyleToggle?: () => void,
   *   onUndo?: () => void,
   *   onRedo?: () => void,
   *   onBoardToggle?: (nextBackground: string) => void,
   *   onBoardPickerToggle?: () => void,
   *   onSaveToggle?: () => void,
   *   onClear?: () => void,
   *   onClose?: () => void,
   *   onHover?: (over: boolean) => void,
   *   onStyleAnchorChange?: (centerX: number | null) => void,
   *   onBoardAnchorChange?: (centerX: number | null) => void,
   *   onSaveAnchorChange?: (centerX: number | null) => void,
   * }}
   */
  let {
    activeTool = 'pen',
    color = 'R',
    sizeValue = 4,
    sizeUnit = 'px',
    background = 'frame',
    autoInkColor = true,
    mode = 'draw',
    zoomLinked = false,
    canUndo = false,
    canRedo = false,
    hasItems = false,
    panelOpen = false,
    boardPickerOpen = false,
    saveMenuOpen = false,
    dimmed = false,
    interactive = true,
    platform = 'windows',
    combos = {},
    onTool = () => {},
    onStyleToggle = () => {},
    onUndo = () => {},
    onRedo = () => {},
    onBoardToggle = () => {},
    onBoardPickerToggle = undefined,
    onSaveToggle = () => {},
    onClear = () => {},
    onClose = () => {},
    onHover = () => {},
    onStyleAnchorChange = () => {},
    onBoardAnchorChange = () => {},
    onSaveAnchorChange = () => {},
  } = $props();

  /** @type {HTMLDivElement | null} */
  let rootEl = $state(null);
  /** @type {HTMLButtonElement | null} */
  let styleBtnEl = $state(null);
  /** @type {HTMLButtonElement | null} */
  let boardBtnEl = $state(null);
  /** @type {HTMLButtonElement | null} */
  let saveBtnEl = $state(null);
  let barW = $state(0);
  /** @type {DOMRect | null} */
  let cachedBarRect = null;

  /** @type {{ text: string, anchorEl: HTMLElement } | null} */
  let tip = $state(null);
  /** @type {HTMLDivElement | null} */
  let tipEl = $state(null);
  let tipPos = $state({ left: 0, top: 0, ready: false });
  /** @type {ReturnType<typeof setTimeout> | null} */
  let tipTimer = null;

  /** @param {Event} e */
  function stop(e) {
    e.stopPropagation();
  }

  function clearTip() {
    if (tipTimer !== null) {
      clearTimeout(tipTimer);
      tipTimer = null;
    }
    tip = null;
    tipPos = { left: 0, top: 0, ready: false };
  }

  function updateTipPosition() {
    if (!tip || !rootEl || !tipEl || typeof window === 'undefined') return;
    const buttonRect = tip.anchorEl.getBoundingClientRect();
    const rawBarRect = rootEl.getBoundingClientRect();
    const barRect = { left: rawBarRect.left + rootEl.clientLeft, top: rawBarRect.top + rootEl.clientTop };
    const tipRect = tipEl.getBoundingClientRect();
    const pos = computeToolbarTooltipPosition({
      buttonRect,
      barRect,
      tipSize: {
        width: tipRect.width ? Math.ceil(tipRect.width) : tipEl.offsetWidth,
        height: tipRect.height ? Math.ceil(tipRect.height) : tipEl.offsetHeight,
      },
      viewport: { width: window.innerWidth, height: window.innerHeight },
      margin: 8,
      gap: 8,
      prefer: 'above',
    });
    tipPos = { left: pos.left, top: pos.top, ready: true };
  }

  /**
   * 0.35초 호버/포커스 지연 말풍선.
   * @param {HTMLElement | null} btn
   * @param {string} text
   */
  function scheduleTip(btn, text) {
    clearTip();
    if (!btn || !text) return;
    tipTimer = setTimeout(() => {
      tipTimer = null;
      tipPos = { left: 0, top: 0, ready: false };
      tip = { text, anchorEl: btn };
    }, 350);
  }

  /** 키보드 탭 등 :focus-visible 진입 시에만 말풍선을 예약한다(마우스 클릭·프로그래매틱 focus 복귀 시 잔존 방지). */
  function scheduleFocusTip(btn, text) {
    if (!btn || !text) return;
    try {
      if (typeof btn.matches === 'function' && !btn.matches(':focus-visible')) return;
    } catch {
      return;
    }
    scheduleTip(btn, text);
  }

  /** 외부(캔버스 포인터 다운 등)에서도 열린 툴바 말풍선을 즉시 닫는다. */
  export function clearToolbarTip() {
    clearTip();
  }

  $effect(() => {
    if (!tip || !tipEl || !rootEl || dimmed || panelOpen || boardPickerOpen || saveMenuOpen) return;
    void tip.text;
    void barW;
    updateTipPosition();
    if (typeof window === 'undefined') return;
    const onResize = () => updateTipPosition();
    window.addEventListener('resize', onResize);
    return () => window.removeEventListener('resize', onResize);
  });

  onDestroy(clearTip);

  /** 현재 도구 막대 바깥 사각형(CSS px)을 돌려준다. */
  export function getBarRect() {
    if (cachedBarRect) return cachedBarRect;
    cachedBarRect = rootEl ? rootEl.getBoundingClientRect() : null;
    return cachedBarRect;
  }

  /** 칠판 배경 단추에 포커스를 복귀한다(Esc 닫기 후 접근성). */
  export function focusBoardButton() {
    boardBtnEl?.focus?.();
  }

  /** 저장 단추에 포커스를 복귀한다(Esc 닫기 후 접근성). */
  export function focusSaveButton() {
    saveBtnEl?.focus?.();
  }

  let boardAction = $derived(resolveBoardToggleAction({ mode, background }));
  let activeBoardMeta = $derived(getBoardTemplate(background));
  let isMarker = $derived(activeTool === 'marker');
  let dotColor = $derived(
    resolveInkColor(color, background, { tool: isMarker ? 'marker' : 'pen', minimalSafeOnly: !autoInkColor }),
  );
  let dotLight = $derived(isLightColor(dotColor));
  let styleTip = $derived(formatDrawTooltip({ label: t('draw.action.style'), slot: 'd-style' }, combos, platform));
  let boardTip = $derived(
    formatDrawTooltip({ label: t('draw.boardPicker.openButton'), slot: 'd-board-picker' }, combos, platform),
  );
  let saveTipText = $derived(formatDrawTooltip({ label: t('draw.action.save'), slot: 'd-save' }, combos, platform));
  let clearTipText = $derived(formatDrawTooltip({ label: t('draw.action.clear'), slot: 'd-clear' }, combos, platform));
  let closeTipText = $derived(
    formatDrawTooltip({ label: t(zoomLinked ? 'draw.action.closeZoomDraw' : 'draw.action.close'), slot: 'd-exit' }, combos, platform),
  );

  function reportAnchors() {
    if (styleBtnEl && rootEl) {
      const r = styleBtnEl.getBoundingClientRect();
      onStyleAnchorChange(r.left + r.width / 2);
    } else {
      onStyleAnchorChange(null);
    }
    if (boardBtnEl && rootEl) {
      const r = boardBtnEl.getBoundingClientRect();
      onBoardAnchorChange(r.left + r.width / 2);
    } else {
      onBoardAnchorChange(null);
    }
    if (saveBtnEl && rootEl) {
      const r = saveBtnEl.getBoundingClientRect();
      onSaveAnchorChange(r.left + r.width / 2);
    } else {
      onSaveAnchorChange(null);
    }
  }

  $effect(() => {
    void barW;
    if (!rootEl) {
      cachedBarRect = null;
    } else {
      cachedBarRect = rootEl.getBoundingClientRect();
    }
    const onResize = () => {
      cachedBarRect = rootEl ? rootEl.getBoundingClientRect() : null;
      reportAnchors();
    };
    if (typeof window !== 'undefined') {
      window.addEventListener('resize', onResize, { passive: true });
    }
    reportAnchors();
    return () => {
      if (typeof window !== 'undefined') window.removeEventListener('resize', onResize);
    };
  });
</script>

<div
  bind:this={rootEl}
  bind:offsetWidth={barW}
  class="ink-draw-toolbar ink-draw-ui"
  role="toolbar"
  tabindex="-1"
  aria-label={t('draw.toolbar.label')}
  data-dimmed={dimmed ? 'true' : undefined}
  data-interactive={interactive ? 'true' : 'false'}
  style:bottom={`${DRAW_TOOLBAR_BOTTOM_PX}px`}
  style:opacity={dimmed ? DRAW_TOOLBAR_DIM_OPACITY : 1}
  onpointerenter={() => onHover(true)}
  onpointerleave={() => {
    onHover(false);
    clearTip();
  }}
  onpointerdown={stop}
  onpointermove={(e) => {
    onHover(true);
    stop(e);
  }}
  onpointerup={stop}
  ondblclick={stop}
  onwheel={stop}
  oncontextmenu={(e) => {
    e.preventDefault();
    e.stopPropagation();
  }}
>
  {#if tip && !dimmed && !panelOpen && !boardPickerOpen && !saveMenuOpen}
    <div
      bind:this={tipEl}
      class="ink-draw-tip"
      role="tooltip"
      style:left={`${tipPos.left}px`}
      style:top={`${tipPos.top}px`}
      style:visibility={tipPos.ready ? 'visible' : 'hidden'}
    >
      {tip.text}
    </div>
  {/if}

  {#each DRAW_TOOLBAR_TOOLS as tool (tool.id)}
    {@const active = activeTool === tool.id}
    {@const tipText = formatDrawTooltip(
      { label: t(tool.labelKey), slot: tool.slot, modKey: tool.modKey },
      combos,
      platform,
      { dragWord: t('pdf.key.drag') },
    )}
    <button
      type="button"
      class="ink-draw-btn"
      class:active
      data-tool={tool.id}
      aria-pressed={active}
      aria-label={tipText}
      onpointerenter={(e) => scheduleTip(e.currentTarget, tipText)}
      onpointerleave={clearTip}
      onfocus={(e) => scheduleFocusTip(e.currentTarget, tipText)}
      onblur={clearTip}
      onclick={(e) => {
        e.stopPropagation();
        clearTip();
        onTool(tool);
      }}
    >
      <AnnotateGlyph name={tool.icon} size={18} filled={active} />
    </button>
  {/each}

  <span class="ink-draw-divider" aria-hidden="true"></span>

  <button
    bind:this={styleBtnEl}
    type="button"
    class="ink-draw-style-btn"
    class:active={panelOpen}
    data-action="style"
    aria-pressed={panelOpen}
    aria-expanded={panelOpen}
    aria-label={`${styleTip} (${sizeValue}${sizeUnit})`}
    onpointerenter={(e) => scheduleTip(e.currentTarget, styleTip)}
    onpointerleave={clearTip}
    onfocus={(e) => scheduleFocusTip(e.currentTarget, styleTip)}
    onblur={clearTip}
    onclick={(e) => {
      e.stopPropagation();
      clearTip();
      onStyleToggle();
    }}
  >
    <span
      class="ink-draw-style-dot"
      class:light={dotLight}
      class:marker={isMarker}
      style:background={dotColor}
    ></span>
    <span class="ink-draw-style-size ink-mono">{sizeValue}{sizeUnit}</span>
  </button>

  <span class="ink-draw-divider" aria-hidden="true"></span>

  {#each DRAW_TOOLBAR_HISTORY as h (h.id)}
    {@const enabled = h.id === 'undo' ? canUndo : canRedo}
    {@const tipText = formatDrawTooltip({ label: t(h.labelKey), slot: h.slot }, combos, platform)}
    <button
      type="button"
      class="ink-draw-btn"
      data-action={h.id}
      disabled={!enabled}
      aria-label={tipText}
      onpointerenter={(e) => scheduleTip(e.currentTarget, tipText)}
      onpointerleave={clearTip}
      onfocus={(e) => scheduleFocusTip(e.currentTarget, tipText)}
      onblur={clearTip}
      onclick={(e) => {
        e.stopPropagation();
        clearTip();
        if (h.id === 'undo') onUndo();
        else onRedo();
      }}
    >
      <Icon name={h.icon} size={18} accent={false} />
    </button>
  {/each}

  <span class="ink-draw-divider" aria-hidden="true"></span>

  <button
    bind:this={boardBtnEl}
    type="button"
    class="ink-draw-board-btn"
    class:active={boardPickerOpen}
    data-action="board-toggle"
    aria-haspopup="dialog"
    aria-expanded={boardPickerOpen}
    aria-label={boardTip}
    onpointerenter={(e) => scheduleTip(e.currentTarget, boardTip)}
    onpointerleave={clearTip}
    onfocus={(e) => scheduleFocusTip(e.currentTarget, boardTip)}
    onblur={clearTip}
    onclick={(e) => {
      e.stopPropagation();
      clearTip();
      if (onBoardPickerToggle) onBoardPickerToggle();
      else onBoardToggle(boardAction.nextBackground);
    }}
  >
    {#if activeBoardMeta}
      <span
        class="ink-draw-board-swatch"
        class:light={isLightColor(activeBoardMeta.fallbackHex)}
        style:background={activeBoardMeta.fallbackHex}
        aria-hidden="true"
      ></span>
    {:else}
      <Icon name={boardAction.icon} size={17} accent={false} />
    {/if}
    <span class="ink-draw-board-caret" aria-hidden="true">▾</span>
  </button>

  <button
    bind:this={saveBtnEl}
    type="button"
    class="ink-draw-btn"
    class:active={saveMenuOpen}
    data-action="save"
    aria-haspopup="menu"
    aria-expanded={saveMenuOpen}
    aria-label={saveTipText}
    onpointerenter={(e) => scheduleTip(e.currentTarget, saveTipText)}
    onpointerleave={clearTip}
    onfocus={(e) => scheduleFocusTip(e.currentTarget, saveTipText)}
    onblur={clearTip}
    onclick={(e) => {
      e.stopPropagation();
      clearTip();
      onSaveToggle();
    }}
  >
    <Icon name="save" size={18} accent={false} />
  </button>

  <button
    type="button"
    class="ink-draw-btn"
    data-action="clear"
    disabled={!hasItems}
    aria-label={clearTipText}
    onpointerenter={(e) => scheduleTip(e.currentTarget, clearTipText)}
    onpointerleave={clearTip}
    onfocus={(e) => scheduleFocusTip(e.currentTarget, clearTipText)}
    onblur={clearTip}
    onclick={(e) => {
      e.stopPropagation();
      clearTip();
      onClear();
    }}
  >
    <Icon name="trash" size={18} accent={false} />
  </button>

  <button
    type="button"
    class="ink-draw-btn"
    data-action="close"
    aria-label={closeTipText}
    onpointerenter={(e) => scheduleTip(e.currentTarget, closeTipText)}
    onpointerleave={clearTip}
    onfocus={(e) => scheduleFocusTip(e.currentTarget, closeTipText)}
    onblur={clearTip}
    onclick={(e) => {
      e.stopPropagation();
      clearTip();
      onClose();
    }}
  >
    <Icon name="close" size={18} accent={false} />
  </button>
</div>

<style>
  .ink-draw-toolbar {
    --dtb-bg: var(--ink-dtb-bg);
    --dtb-fg: var(--ink-tb-fg);
    --dtb-sub: var(--ink-tb-sub);
    --dtb-hover: var(--ink-tb-hover);
    --dtb-active-bg: var(--ink-tb-active-bg);
    --dtb-divider: var(--ink-tb-divider);
    --dtb-border: var(--ink-tb-border);
    --dtb-shadow: var(--ink-tb-shadow);
    --dtb-tip-bg: var(--ink-tip-bg);
    --dtb-tip-fg: var(--ink-tip-fg);

    position: absolute;
    left: 50%;
    transform: translateX(-50%);
    display: inline-flex;
    align-items: center;
    gap: 2px;
    height: 42px;
    padding: 0 5px;
    box-sizing: border-box;
    border-radius: 999px;
    background: var(--dtb-bg);
    color: var(--dtb-fg);
    border: 1px solid var(--dtb-border);
    box-shadow: var(--dtb-shadow);
    backdrop-filter: blur(22px) saturate(1.4);
    -webkit-backdrop-filter: blur(22px) saturate(1.4);
    cursor: default;
    pointer-events: auto;
    transition: opacity 180ms ease-out;
    z-index: 22;
  }

  .ink-draw-toolbar[data-interactive='false'] {
    pointer-events: none;
  }

  @media (prefers-reduced-transparency: reduce) {
    .ink-draw-toolbar {
      --dtb-bg: var(--ink-glass-solid);
      backdrop-filter: none;
      -webkit-backdrop-filter: none;
    }
  }

  .ink-draw-btn,
  .ink-draw-style-btn,
  .ink-draw-board-btn {
    position: relative;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    height: 32px;
    padding: 0;
    border: 0;
    border-radius: 999px;
    background: transparent;
    color: var(--dtb-fg);
    cursor: pointer;
    transition:
      background-color 120ms ease-out,
      color 120ms ease-out;
  }

  .ink-draw-btn {
    width: 32px;
    border-radius: 8px;
  }

  .ink-draw-board-btn {
    min-width: 38px;
    gap: 4px;
    padding: 0 7px;
    border-radius: 8px;
  }

  .ink-draw-board-swatch {
    width: 13px;
    height: 13px;
    border-radius: 4px;
    box-shadow: var(--ink-draw-dot-ring);
    flex: none;
  }

  .ink-draw-board-swatch.light {
    box-shadow: var(--ink-swatch-ring-dark-on-light);
  }

  .ink-draw-board-caret {
    font-size: 10px;
    line-height: 1;
    opacity: 0.78;
  }

  .ink-draw-style-btn {
    gap: 6px;
    padding: 0 9px;
    border-radius: 999px;
  }

  .ink-draw-btn:hover,
  .ink-draw-style-btn:hover,
  .ink-draw-board-btn:hover {
    background: var(--dtb-hover);
  }

  .ink-draw-btn:focus-visible,
  .ink-draw-style-btn:focus-visible,
  .ink-draw-board-btn:focus-visible {
    outline: 2px solid var(--ink-accent);
    outline-offset: 1px;
  }

  .ink-draw-btn:disabled {
    opacity: 0.32;
    cursor: default;
  }

  .ink-draw-btn:disabled:hover {
    background: transparent;
  }

  .ink-draw-btn.active,
  .ink-draw-style-btn.active,
  .ink-draw-board-btn.active {
    background: var(--dtb-active-bg);
    color: var(--ink-accent);
    box-shadow: inset 0 0 0 1.5px var(--ink-accent);
  }

  .ink-draw-style-dot {
    width: 12px;
    height: 12px;
    border-radius: 999px;
    flex: none;
    box-shadow: var(--ink-draw-style-dot-ring);
  }

  .ink-draw-style-dot.light {
    box-shadow: var(--ink-draw-style-dot-ring-light);
  }

  .ink-draw-style-dot.marker {
    opacity: 0.55;
  }

  .ink-draw-style-size {
    font-size: 11.5px;
    font-weight: 600;
    color: inherit;
    line-height: 1;
  }

  .ink-draw-divider {
    flex: none;
    width: 1px;
    height: 18px;
    margin: 0 3px;
    background: var(--dtb-divider);
  }

  .ink-draw-tip {
    position: absolute;
    left: 0;
    top: 0;
    transform: none;
    padding: 4px 8px;
    border-radius: 6px;
    background: var(--dtb-tip-bg);
    color: var(--dtb-tip-fg);
    font-size: 11px;
    font-weight: 500;
    line-height: 1.25;
    white-space: nowrap;
    width: max-content;
    max-width: calc(100vw - 16px);
    overflow: hidden;
    text-overflow: ellipsis;
    pointer-events: none;
    box-shadow: var(--ink-tip-shadow);
    z-index: 20;
  }
</style>
