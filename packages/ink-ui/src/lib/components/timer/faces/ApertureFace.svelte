<script>
  import bezelLight from '../../../assets/timer/aperture-bezel-light.webp';
  import bezelDark from '../../../assets/timer/aperture-bezel-dark.webp';
  import { computeApertureArc, knobAngleDeltaDeg } from '../../../models/timer/geometry.js';
  import { computeNumeralMetrics } from '../../../models/timer/fontMetrics.js';

  /**
   * @type {{
   *   mode: 'countdown'|'stopwatch',
   *   parts: any,
   *   ratio: number,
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
    ratio,
    isDark = false,
    fontId = 'mono',
    warningActive = false,
    completed = false,
    snugWidget = false,
    scaleFactor = 1,
    onAdjustSeconds = undefined,
    onKnobFeedback = undefined,
  } = $props();

  let dialEl = $state(null);
  let dragging = $state(false);
  let lastPt = { x: 0, y: 0 };
  let accDeg = 0;

  let arc = $derived(computeApertureArc(88, ratio));
  let metrics = $derived(computeNumeralMetrics(parts.mainText, parts.centisText, fontId));
  let bezelSrc = $derived(isDark ? bezelDark : bezelLight);

  const TICKS = Array.from({ length: 60 }, (_, i) => ({
    deg: i * 6,
    major: i % 5 === 0,
  }));

  /** @type {{ cx: number, cy: number } | null} */
  let dialCenter = null;
  /** @type {number | null} */
  let activePointerId = null;

  function handlePointerDown(e) {
    if (mode !== 'countdown' || !dialEl || !onAdjustSeconds || e.button !== 0 || activePointerId !== null) return;
    activePointerId = e.pointerId;
    dragging = true;
    accDeg = 0;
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
    const stepDeg = 6; // 6도 = 1초
    const steps = Math.trunc(accDeg / stepDeg);
    if (steps !== 0) {
      accDeg -= steps * stepDeg;
      onAdjustSeconds(steps);
      onKnobFeedback?.();
    }
  }

  function handlePointerUp(e) {
    if (!dragging || activePointerId !== e.pointerId) return;
    if (e.type === 'pointerup' && e.button !== 0) return;
    activePointerId = null;
    dragging = false;
    dialCenter = null;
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
    dialCenter = null;
  }

  function handleWheel(e) {
    if (mode !== 'countdown' || !onAdjustSeconds) return;
    e.preventDefault();
    const step = e.shiftKey ? 1 : 5;
    const dir = e.deltaY < 0 ? 1 : -1;
    onAdjustSeconds(dir * step);
    onKnobFeedback?.();
  }
</script>

<div
  bind:this={dialEl}
  class="ap-wrap"
  class:snug={snugWidget}
  class:interactive={mode === 'countdown'}
  class:dragging
  class:warning={warningActive}
  class:completed
  style:--dial-scale={scaleFactor}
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
  <img src={bezelSrc} alt="" class="ap-bezel" draggable="false" />

  <svg class="ap-svg" viewBox="0 0 240 240" aria-hidden="true">
    <g class="ap-ticks">
      {#each TICKS as tick (tick.deg)}
        <line
          x1="120"
          y1={tick.major ? 22 : 26}
          x2="120"
          y2="30"
          class:major={tick.major}
          transform="rotate({tick.deg} 120 120)"
        />
      {/each}
    </g>

    <circle cx="120" cy="120" r="88" class="ap-track" />
    <circle
      cx="120"
      cy="120"
      r="88"
      class="ap-progress"
      class:accent={warningActive || completed}
      stroke-dasharray={arc.circumference}
      stroke-dashoffset={arc.dashOffset}
      transform="rotate(-90 120 120)"
    />

    <g transform="rotate({arc.indicatorDeg} 120 120)">
      <circle cx="120" cy="32" r="3.6" class="ap-pip" />
    </g>
  </svg>

  <div class="ap-readout">
    <span class="ap-main">{parts.mainText}</span>
    {#if parts.centisText}
      <span class="ap-cc">{parts.centisText}</span>
    {/if}
  </div>
</div>

<style>
  .ap-wrap {
    --dial-size: calc(min(276px, 42vh, 84vw) * var(--dial-scale, 1));
    position: relative;
    width: var(--dial-size);
    height: var(--dial-size);
    min-width: 128px;
    min-height: 128px;
    border-radius: 50%;
    display: grid;
    place-items: center;
    user-select: none;
    touch-action: none;
  }

  .ap-wrap.snug {
    --dial-size: calc(min(156px, 60vh, 72vw) * var(--dial-scale, 1));
  }

  .ap-wrap.interactive {
    cursor: grab;
  }

  .ap-wrap.dragging {
    cursor: grabbing;
  }

  .ap-bezel {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    object-fit: contain;
    pointer-events: none;
    filter: var(--ink-timer-dial-shadow);
  }

  .ap-svg {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    z-index: 1;
    pointer-events: none;
  }

  .ap-ticks line {
    stroke: var(--ink-line-strong);
    stroke-width: 1;
    opacity: 0.55;
  }

  .ap-ticks line.major {
    stroke: var(--ink-sub);
    stroke-width: 1.5;
    opacity: 0.9;
  }

  .ap-track {
    fill: none;
    stroke: var(--ink-line);
    stroke-width: 3.5;
    opacity: 0.48;
  }

  .ap-progress {
    fill: none;
    stroke: var(--ink-text);
    stroke-width: 3.8;
    stroke-linecap: round;
    transition: stroke 160ms ease;
  }

  .ap-progress.accent {
    stroke: var(--ink-accent);
  }

  .ap-pip {
    fill: var(--ink-accent);
  }

  .ap-readout {
    position: relative;
    z-index: 2;
    display: inline-flex;
    align-items: baseline;
    justify-content: center;
    padding: 0 12px;
    max-width: 68%;
    font-family: var(--num-font);
    font-weight: 600;
    font-variant-numeric: tabular-nums;
    letter-spacing: -0.025em;
    color: var(--ink-text);
    line-height: 1;
    text-align: center;
  }

  .ap-wrap.completed .ap-main {
    color: var(--ink-accent-text);
  }

  :global([data-theme='dark']) .ap-wrap.completed .ap-main {
    color: var(--ink-accent);
  }

  .ap-main {
    font-size: calc(var(--dial-size) * 0.22 / max(1, var(--num-run-dynamic, 3.2) / 3.2));
    white-space: nowrap;
  }

  .ap-cc {
    font-size: calc(var(--dial-size) * 0.105 / max(1, var(--num-run-dynamic, 3.2) / 3.2));
    color: var(--ink-sub);
    margin-left: 1px;
    white-space: nowrap;
  }

  @media (prefers-reduced-motion: reduce) {
    .ap-progress {
      transition: none;
    }
  }
</style>
