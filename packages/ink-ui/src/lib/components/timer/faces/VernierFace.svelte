<script>
  import railLight from '../../../assets/timer/vernier-rail-light.webp';
  import railDark from '../../../assets/timer/vernier-rail-dark.webp';
  import { computeVernierTrack } from '../../../models/timer/geometry.js';
  import { computeNumeralMetrics } from '../../../models/timer/fontMetrics.js';

  /**
   * @type {{
   *   mode: 'countdown'|'stopwatch',
   *   parts: any,
   *   remainingMs: number,
   *   elapsedMs: number,
   *   isDark: boolean,
   *   fontId: string,
   *   warningActive?: boolean,
   *   completed?: boolean,
   *   snugWidget?: boolean,
   *   scaleFactor?: number,
   *   onAdjustSeconds?: (deltaSec: number) => void,
   *   onKnobFeedback?: () => void,
   * }}
   */
  let {
    mode,
    parts,
    remainingMs,
    elapsedMs,
    isDark = false,
    fontId = 'mono',
    warningActive = false,
    completed = false,
    snugWidget = false,
    scaleFactor = 1,
    onAdjustSeconds = undefined,
    onKnobFeedback = undefined,
  } = $props();

  let track = $derived(computeVernierTrack({ mode, remainingMs, elapsedMs, pxPerSec: 12, periodPx: 600 }));
  let metrics = $derived(computeNumeralMetrics(parts.mainText, parts.centisText, fontId));
  let railSrc = $derived(isDark ? railDark : railLight);

  let dragging = $state(false);
  let lastX = 0;
  let accPx = 0;
  /** @type {number | null} */
  let activePointerId = null;

  const SCALE_MARKS = Array.from({ length: 64 }, (_, i) => ({
    idx: i,
    x: i * 12,
    major: i % 10 === 0,
    mid: i % 5 === 0 && i % 10 !== 0,
  }));

  function handlePointerDown(e) {
    if (mode !== 'countdown' || !onAdjustSeconds || e.button !== 0 || activePointerId !== null) return;
    activePointerId = e.pointerId;
    dragging = true;
    lastX = e.clientX;
    accPx = 0;
    try {
      e.currentTarget.setPointerCapture?.(e.pointerId);
    } catch {
      // ignore
    }
  }

  function handlePointerMove(e) {
    if (!dragging || activePointerId !== e.pointerId || !onAdjustSeconds) return;
    if (e.pointerType === 'mouse' && e.buttons === 0) {
      handlePointerUp(e);
      return;
    }
    const dx = e.clientX - lastX;
    lastX = e.clientX;
    accPx += dx;
    const step = Math.trunc(accPx / 10);
    if (step !== 0) {
      accPx -= step * 10;
      onAdjustSeconds(-step);
      onKnobFeedback?.();
    }
  }

  function handlePointerUp(e) {
    if (!dragging || activePointerId !== e.pointerId) return;
    if (e.type === 'pointerup' && e.button !== 0) return;
    activePointerId = null;
    dragging = false;
    try {
      e.currentTarget.releasePointerCapture?.(e.pointerId);
    } catch {
      // ignore
    }
  }

  function handleLostPointerCapture(e) {
    if (activePointerId !== e.pointerId) return;
    activePointerId = null;
    dragging = false;
  }

  function handleWheel(e) {
    if (mode !== 'countdown' || !onAdjustSeconds) return;
    e.preventDefault();
    const dir = e.deltaY < 0 ? 1 : -1;
    onAdjustSeconds(dir * (e.shiftKey ? 1 : 5));
    onKnobFeedback?.();
  }
</script>

<div
  class="ver-wrap"
  class:snug={snugWidget}
  class:dark={isDark}
  class:warning={warningActive}
  class:completed
  style:--ver-scale={scaleFactor}
  style:--num-font={metrics.cssFamily}
  style:--num-run-dynamic={metrics.totalRunUnits}
  role="group"
  aria-label={parts.fullText}
>
  <div class="ver-readout">
    <span class="ver-main">{parts.mainText}</span>
    {#if parts.centisText}
      <span class="ver-cc">{parts.centisText}</span>
    {/if}
  </div>

  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div
    class="ver-rail-window"
    class:interactive={mode === 'countdown'}
    class:dragging
    onpointerdown={handlePointerDown}
    onpointermove={handlePointerMove}
    onpointerup={handlePointerUp}
    onpointercancel={handlePointerUp}
    onlostpointercapture={handleLostPointerCapture}
    onwheel={handleWheel}
  >
    <div
      class="ver-rail-bg"
      style:background-image={`url(${railSrc})`}
      style:background-position-x={`${track.railShiftPx}px`}
    ></div>

    <div
      class="ver-ticks"
      style:transform={`translate3d(${track.minorShiftPx - 120}px, 0, 0)`}
    >
      {#each SCALE_MARKS as m (m.idx)}
        <div class="ver-tick" class:major={m.major} class:mid={m.mid} style:left={`${m.x}px`}></div>
      {/each}
    </div>

    <div class="ver-fade" aria-hidden="true"></div>
    <div class="ver-needle" aria-hidden="true">
      <i class="ver-needle-cap top"></i>
      <i class="ver-needle-line"></i>
      <i class="ver-needle-cap bot"></i>
    </div>
  </div>
</div>

<style>
  .ver-wrap {
    width: min(560px, 92%);
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 14px;
    user-select: none;
  }

  .ver-wrap.snug {
    gap: 8px;
  }

  .ver-readout {
    display: inline-flex;
    align-items: baseline;
    justify-content: center;
    font-family: var(--num-font);
    font-weight: 600;
    font-variant-numeric: tabular-nums;
    letter-spacing: -0.03em;
    color: var(--ink-text);
    line-height: 1;
  }

  .ver-main {
    font-size: calc(clamp(2.4rem, 7.2vw, 4.3rem) * var(--ver-scale, 1) / max(1, var(--num-run-dynamic, 3.2) / 3.4));
    white-space: nowrap;
  }

  .ver-wrap.snug .ver-main {
    font-size: calc(clamp(1.7rem, 11vw, 2.6rem) / max(1, var(--num-run-dynamic, 3.2) / 3.4));
  }

  .ver-cc {
    font-size: calc(clamp(1.1rem, 2.8vw, 1.7rem) * var(--ver-scale, 1));
    color: var(--ink-sub);
    margin-left: 2px;
  }

  .ver-wrap.completed .ver-main {
    color: var(--ink-accent-text);
  }

  .ver-wrap.dark.completed .ver-main {
    color: var(--ink-accent);
  }

  .ver-rail-window {
    position: relative;
    width: 100%;
    height: 76px;
    border-radius: 12px;
    overflow: hidden;
    background: var(--ink-raised);
    border: 1px solid var(--ink-line);
    box-shadow: var(--ink-timer-rail-shadow);
    touch-action: none;
  }

  .ver-wrap.snug .ver-rail-window {
    height: 44px;
    border-radius: 9px;
  }

  .ver-rail-window.interactive {
    cursor: ew-resize;
  }

  .ver-rail-bg {
    position: absolute;
    inset: 0;
    background-repeat: repeat-x;
    background-size: 600px 100%;
    opacity: 0.45;
    pointer-events: none;
  }

  .ver-ticks {
    position: absolute;
    top: 0;
    bottom: 0;
    left: 0;
    width: 840px;
    pointer-events: none;
    will-change: transform;
  }

  .ver-tick {
    position: absolute;
    bottom: 0;
    width: 1px;
    height: 16px;
    background: var(--ink-sub);
    opacity: 0.52;
  }

  .ver-tick.mid {
    height: 26px;
    opacity: 0.76;
  }

  .ver-tick.major {
    width: 1.5px;
    height: 40px;
    background: var(--ink-text);
    opacity: 0.92;
  }

  .ver-wrap.snug .ver-tick { height: 10px; }
  .ver-wrap.snug .ver-tick.mid { height: 16px; }
  .ver-wrap.snug .ver-tick.major { height: 24px; }

  .ver-fade {
    position: absolute;
    inset: 0;
    background: linear-gradient(
      90deg,
      var(--ink-surface) 0%,
      transparent 16%,
      transparent 84%,
      var(--ink-surface) 100%
    );
    pointer-events: none;
  }

  .ver-needle {
    position: absolute;
    top: 0;
    bottom: 0;
    left: 50%;
    transform: translateX(-50%);
    width: 2px;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: space-between;
    pointer-events: none;
  }

  .ver-needle-line {
    width: 2px;
    flex: 1;
    background: var(--ink-accent);
  }

  .ver-needle-cap {
    width: 7px;
    height: 5px;
    background: var(--ink-accent);
  }

  .ver-needle-cap.top {
    clip-path: polygon(0 0, 100% 0, 50% 100%);
  }

  .ver-needle-cap.bot {
    clip-path: polygon(50% 0, 100% 100%, 0 100%);
  }
</style>
