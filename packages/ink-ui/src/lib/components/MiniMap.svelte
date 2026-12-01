<script>
  import { chooseMinimapLabelCorner, normalizeMinimapViewport } from '../models/drawUi.js';
  import { t } from '../i18n/index.svelte.js';

  /**
   * 확대 중 위치 지도(96×60 또는 112×70, 주황 사각 = 보이는 영역, F13·F14 · 10 §5).
   * @type {{
   *   size?: 'sm' | 'md',
   *   viewport?: { x: number, y: number, w: number, h: number },
   *   label?: string,
   *   zoomText?: string,
   *   ariaLabel?: string,
   *   class?: string,
   * }}
   */
  let {
    size = 'md',
    viewport = { x: 0.3, y: 0.28, w: 0.45, h: 0.46 },
    label = undefined,
    zoomText = '',
    ariaLabel = undefined,
    class: className = '',
  } = $props();

  let resolvedLabel = $derived(label === undefined ? t('zoomUi.minimap.defaultLabel') : label);
  let resolvedAriaLabel = $derived(ariaLabel === undefined ? t('zoomUi.minimap.aria') : ariaLabel);
  let norm = $derived(normalizeMinimapViewport(viewport));
  let labelCorner = $derived(chooseMinimapLabelCorner(norm, { size, hasZoomText: Boolean(zoomText) }));
  let vx = $derived(norm.x * 100);
  let vy = $derived(norm.y * 100);
  let safeW = $derived(Math.max(norm.w, 1e-3));
  let safeH = $derived(Math.max(norm.h, 1e-3));
  let viewTransform = $derived(`translate3d(${vx}%, ${vy}%, 0) scale(${norm.w}, ${norm.h})`);
  let ringPx = $derived(1.5 / Math.sqrt(safeW * safeH));
  let viewRadius = $derived(`${(3 / safeW).toFixed(3)}px / ${(3 / safeH).toFixed(3)}px`);
  let viewShadow = $derived(norm.w > 0 && norm.h > 0 ? `0 0 0 ${ringPx.toFixed(3)}px var(--ink-accent)` : 'none');
</script>

<div aria-label={resolvedAriaLabel} class="ink-minimap {className}" data-size={size}>
  <span
    class="ink-minimap-view"
    style:transform={viewTransform}
    style:border-radius={viewRadius}
    style:box-shadow={viewShadow}
  ></span>
  {#if resolvedLabel}
    <span class="ink-minimap-label ink-mono" data-corner={labelCorner}>{resolvedLabel}</span>
  {/if}
  {#if zoomText}
    <span class="ink-minimap-zoom ink-mono">{zoomText}</span>
  {/if}
</div>

<style>
  .ink-minimap {
    position: relative;
    width: 112px;
    height: 70px;
    border-radius: 9px;
    background: var(--ink-minimap-bg);
    box-shadow: var(--ink-minimap-ring);
    overflow: hidden;
    contain: strict;
  }

  .ink-minimap[data-size='sm'] {
    width: 96px;
    height: 60px;
  }

  .ink-minimap-view {
    position: absolute;
    left: 0;
    top: 0;
    width: 100%;
    height: 100%;
    transform-origin: 0 0;
    will-change: transform;
    background: var(--ink-minimap-view-bg);
    box-sizing: border-box;
  }

  .ink-minimap-label {
    position: absolute;
    left: 7px;
    bottom: 4px;
    font-size: 9px;
    line-height: 1;
    color: var(--ink-island-sub);
    white-space: nowrap;
    pointer-events: none;
    z-index: 1;
  }

  .ink-minimap-label[data-corner='top-left'] {
    top: 4px;
    bottom: auto;
  }

  .ink-minimap-label[data-corner='bottom-right'] {
    left: auto;
    right: 7px;
  }

  .ink-minimap-label[data-corner='top-right'] {
    left: auto;
    right: 7px;
    top: 4px;
    bottom: auto;
  }

  .ink-minimap-zoom {
    position: absolute;
    right: 6px;
    bottom: 4px;
    font-size: 9px;
    line-height: 1;
    color: var(--ink-island-accent-text);
    white-space: nowrap;
    pointer-events: none;
    z-index: 1;
  }
</style>
