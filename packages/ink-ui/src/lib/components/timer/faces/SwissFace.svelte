<script>
  import swissBezel from '../../../assets/timer/swiss-bezel.webp';
  import { computeSwissHandAngles, knobAngleDeltaDeg } from '../../../models/timer/geometry.js';
  import { computeNumeralMetrics } from '../../../models/timer/fontMetrics.js';

  /**
   * @type {{
   *   mode: 'countdown'|'stopwatch',
   *   parts: any,
   *   remainingMs: number,
   *   elapsedMs: number,
   *   totalMs: number,
   *   stepMode?: boolean,
   *   isDark: boolean,
   *   fontId: string,
   *   warningActive?: boolean,
   *   completed?: boolean,
   *   snugWidget?: boolean,
   *   scaleFactor?: number,
   *   onAdjustSeconds?: (deltaSec: number) => void,
   *   onKnobFeedback?: () => void,
   *   onOpenTimeInput?: () => void,
   * }}
   */
  let {
    mode,
    parts,
    remainingMs,
    elapsedMs,
    totalMs,
    stepMode = false,
    isDark = false,
    fontId = 'mono',
    warningActive = false,
    completed = false,
    snugWidget = false,
    scaleFactor = 1,
    onAdjustSeconds = undefined,
    onKnobFeedback = undefined,
    onOpenTimeInput = undefined,
  } = $props();

  let angles = $derived(computeSwissHandAngles({ mode, remainingMs, elapsedMs, totalMs, stepMode }));
  let metrics = $derived(computeNumeralMetrics(parts.mainText, parts.centisText, fontId));

  let dialEl = $state(null);
  let dragging = $state(false);
  let startPt = { x: 0, y: 0 };
  let didDialStep = false;
  let lastPt = { x: 0, y: 0 };
  let accDeg = 0;

  const MARKERS = Array.from({ length: 60 }, (_, i) => ({
    idx: i,
    deg: i * 6,
    five: i % 5 === 0,
    quarter: i % 15 === 0,
  }));

  const SUBDIAL_TICKS = Array.from({ length: 30 }, (_, i) => ({
    idx: i,
    deg: i * 12,
    major: i % 5 === 0,
  }));

  /** @type {{ cx: number, cy: number } | null} */
  let dialCenter = null;
  /** @type {number | null} */
  let activePointerId = null;

  function handlePointerDown(e) {
    if (mode !== 'countdown' || !dialEl || e.button !== 0 || activePointerId !== null) return;
    activePointerId = e.pointerId;
    dragging = true;
    accDeg = 0;
    didDialStep = false;
    startPt = { x: e.clientX, y: e.clientY };
    const rect = dialEl.getBoundingClientRect();
    dialCenter = { cx: rect.left + rect.width / 2, cy: rect.top + rect.height / 2 };
    lastPt = { x: e.clientX, y: e.clientY };
    try {
      e.currentTarget.setPointerCapture?.(e.pointerId);
    } catch {
      // ignore
    }
  }

  function handlePointerMove(e) {
    if (!dragging || activePointerId !== e.pointerId || !dialEl || !onAdjustSeconds) return;
    if (e.pointerType === 'mouse' && e.buttons === 0) {
      handlePointerUp(e);
      return;
    }
    if (Math.hypot(e.clientX - startPt.x, e.clientY - startPt.y) >= 4) {
      didDialStep = true;
    }
    const center =
      dialCenter ??
      (() => {
        const rect = dialEl.getBoundingClientRect();
        return { cx: rect.left + rect.width / 2, cy: rect.top + rect.height / 2 };
      })();
    const nextPt = { x: e.clientX, y: e.clientY };
    const deltaDeg = knobAngleDeltaDeg(lastPt, nextPt, center);
    lastPt = nextPt;
    accDeg += deltaDeg;
    const steps = Math.trunc(accDeg / 6);
    if (steps !== 0) {
      accDeg -= steps * 6;
      didDialStep = true;
      onAdjustSeconds(steps);
      onKnobFeedback?.();
    }
  }

  function handlePointerUp(e) {
    if (!dragging || activePointerId !== e.pointerId) return;
    if (e.type === 'pointerup' && e.button !== 0) return;
    const moved = Math.hypot(e.clientX - startPt.x, e.clientY - startPt.y);
    const shouldOpen = e.type === 'pointerup' && !didDialStep && moved < 4 && e.detail === 1;
    activePointerId = null;
    dragging = false;
    dialCenter = null;
    try {
      e.currentTarget.releasePointerCapture?.(e.pointerId);
    } catch {
      // ignore
    }
    if (shouldOpen) {
      onOpenTimeInput?.();
    }
  }

  function handleLostPointerCapture(e) {
    if (activePointerId !== e.pointerId) return;
    activePointerId = null;
    dragging = false;
    dialCenter = null;
  }

  function handleWheel(e) {
    if (mode !== 'countdown' || !onAdjustSeconds) return;
    e.preventDefault();
    onAdjustSeconds((e.deltaY < 0 ? 1 : -1) * (e.shiftKey ? 1 : 5));
    onKnobFeedback?.();
  }
</script>

<div
  bind:this={dialEl}
  class="sw-wrap"
  class:snug={snugWidget}
  class:dark={isDark}
  class:interactive={mode === 'countdown'}
  class:dragging
  class:warning={warningActive}
  class:completed
  data-no-drag={mode === 'countdown' ? 'true' : undefined}
  style:--sw-scale={scaleFactor}
  style:--num-font={metrics.cssFamily}
  style:--num-run-dynamic={metrics.totalRunUnits}
  role="group"
  aria-label={parts.fullText}
  onpointerdown={handlePointerDown}
  onpointermove={handlePointerMove}
  onpointerup={handlePointerUp}
  onpointercancel={handlePointerUp}
  onlostpointercapture={handleLostPointerCapture}
  onwheel={handleWheel}
>
  <img src={swissBezel} alt="" class="sw-bezel" draggable="false" />

  <svg class="sw-svg" viewBox="0 0 240 240" aria-hidden="true">
    <circle cx="120" cy="120" r="96" class="sw-face" />
    <circle cx="120" cy="120" r="91" class="sw-rehaut" />

    <g class="sw-markers">
      {#each MARKERS as m (m.idx)}
        <line
          x1="120"
          y1={m.quarter ? 30 : m.five ? 32 : 35}
          x2="120"
          y2={m.quarter ? 42 : m.five ? 40 : 38}
          class:quarter={m.quarter}
          class:five={m.five}
          transform="rotate({m.deg} 120 120)"
        />
      {/each}
    </g>

    <!-- 상단 30분 서브다이얼 -->
    <g transform="translate(120, 79)">
      <circle cx="0" cy="0" r="23" class="sw-subdial" />
      {#each SUBDIAL_TICKS as t (t.idx)}
        <line
          x1="0"
          y1={t.major ? -21 : -21}
          x2="0"
          y2={t.major ? -16 : -18.5}
          class="sw-subtick"
          class:major={t.major}
          transform="rotate({t.deg})"
        />
      {/each}
      <line x1="0" y1="4" x2="0" y2="-16" class="sw-subhand" transform="rotate({angles.minuteDeg})" />
      <circle cx="0" cy="0" r="2.2" class="sw-pinion" />
    </g>

    <!-- 중앙 정밀 초침(카운터웨이트 포함) -->
    <g transform="rotate({angles.secondDeg} 120 120)">
      <line x1="120" y1="146" x2="120" y2="33" class="sw-second-hand" />
      <circle cx="120" cy="143" r="3" class="sw-counterweight" />
      <circle cx="120" cy="120" r="4.8" class="sw-cap" />
      <circle cx="120" cy="120" r="1.8" class="sw-cap-inner" />
    </g>
  </svg>

  <div class="sw-digital-window">
    <span class="sw-main">{parts.mainText}</span>
    {#if parts.centisText}
      <span class="sw-cc">{parts.centisText}</span>
    {/if}
  </div>
</div>

<style>
  .sw-wrap {
    --sw-size: clamp(88px, min(92cqw, 92cqh), 760px);
    position: relative;
    width: var(--sw-size);
    height: var(--sw-size);
    min-width: 80px;
    min-height: 80px;
    border-radius: 50%;
    display: grid;
    place-items: center;
    user-select: none;
    touch-action: none;
  }

  .sw-wrap.snug {
    --sw-size: clamp(78px, min(94cqw, 94cqh), 420px);
  }

  .sw-wrap.interactive { cursor: grab; }
  .sw-wrap.dragging { cursor: grabbing; }

  .sw-bezel {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    object-fit: contain;
    pointer-events: none;
    filter: var(--ink-timer-swiss-bezel-shadow);
  }

  .sw-svg {
    position: relative;
    width: 100%;
    height: 100%;
    z-index: 1;
    pointer-events: none;
  }

  .sw-face {
    fill: var(--ink-timer-swiss-face);
  }

  .sw-rehaut {
    fill: none;
    stroke: var(--ink-line);
    stroke-width: 1;
    opacity: 0.7;
  }

  .sw-markers line {
    stroke: var(--ink-muted);
    stroke-width: 0.9;
  }

  .sw-markers line.five {
    stroke: var(--ink-sub);
    stroke-width: 1.4;
  }

  .sw-markers line.quarter {
    stroke: var(--ink-text);
    stroke-width: 2.4;
    stroke-linecap: round;
  }

  .sw-subdial {
    fill: var(--ink-timer-swiss-subdial-bg);
    stroke: var(--ink-line-strong);
    stroke-width: 0.8;
  }

  .sw-subtick {
    stroke: var(--ink-muted);
    stroke-width: 0.7;
  }

  .sw-subtick.major {
    stroke: var(--ink-text);
    stroke-width: 1.1;
  }

  .sw-subhand {
    stroke: var(--ink-text);
    stroke-width: 1.6;
    stroke-linecap: round;
  }

  .sw-pinion {
    fill: var(--ink-text);
  }

  .sw-second-hand {
    stroke: var(--ink-accent);
    stroke-width: 2;
    stroke-linecap: round;
  }

  .sw-counterweight {
    fill: var(--ink-accent);
  }

  .sw-cap {
    fill: var(--ink-text);
  }

  .sw-cap-inner {
    fill: var(--ink-accent);
  }

  .sw-digital-window {
    position: absolute;
    bottom: 24%;
    z-index: 2;
    display: inline-flex;
    align-items: baseline;
    justify-content: center;
    padding: 3px 9px;
    border-radius: 6px;
    background: var(--ink-surface);
    border: 1px solid var(--ink-line);
    box-shadow: var(--ink-timer-recess-shadow);
    font-family: var(--num-font);
    font-weight: 600;
    font-variant-numeric: tabular-nums;
    letter-spacing: -0.02em;
    color: var(--ink-text);
    line-height: 1.1;
    pointer-events: none;
  }

  .sw-main {
    font-size: calc(var(--sw-size) * 0.115 / max(1, var(--num-run-dynamic, 3.2) / 3.5));
    white-space: nowrap;
  }

  .sw-cc {
    font-size: calc(var(--sw-size) * 0.068);
    color: var(--ink-sub);
    margin-left: 1px;
  }

  .sw-wrap.completed .sw-main {
    color: var(--ink-accent-text);
  }

  .sw-wrap.dark.completed .sw-main {
    color: var(--ink-accent);
  }
</style>
