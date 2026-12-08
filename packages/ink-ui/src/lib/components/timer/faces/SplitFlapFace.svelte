<script>
  import { computeNumeralMetrics } from '../../../models/timer/fontMetrics.js';
  import { FLIP_DURATION_MS } from '../../../models/timer/flipQueue.js';

  /**
   * @type {{
   *   mode: 'countdown'|'stopwatch',
   *   parts: any,
   *   slots: Array<{ curr: string, prev: string, next: string, flipping: boolean, flipGen: number }>,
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
    slots,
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

  let metrics = $derived(computeNumeralMetrics(parts.mainText, parts.centisText, fontId));
  let tapStart = /** @type {{ x: number, y: number, id: number } | null} */ (null);

  function handleSlotWheel(group, e) {
    if (mode !== 'countdown' || !onAdjustSeconds) return;
    e.preventDefault();
    const dir = e.deltaY < 0 ? 1 : -1;
    const step = group === 'min' ? 60 : (e.shiftKey ? 1 : 5);
    onAdjustSeconds(dir * step);
    onKnobFeedback?.();
  }

  function handleChassisPointerDown(e) {
    if (e.button !== 0 || mode !== 'countdown' || !onOpenTimeInput || e.detail !== 1) return;
    tapStart = { x: e.clientX, y: e.clientY, id: e.pointerId };
  }

  function handleChassisPointerUp(e) {
    if (!tapStart || tapStart.id !== e.pointerId) return;
    const moved = Math.hypot(e.clientX - tapStart.x, e.clientY - tapStart.y);
    tapStart = null;
    if (moved < 4 && e.button === 0 && e.detail === 1 && mode === 'countdown') {
      onOpenTimeInput?.();
    }
  }
</script>

<!-- svelte-ignore a11y_no_static_element_interactions -->
<div
  class="flip-deck"
  class:snug={snugWidget}
  class:dark={isDark}
  class:warning={warningActive}
  class:completed
  class:wide-digits={Boolean(parts.hasHours || parts.centisText)}
  style:--flip-scale={scaleFactor}
  style:--flip-dur="{FLIP_DURATION_MS}ms"
  style:--num-font={metrics.cssFamily}
  role="group"
  aria-label={parts.fullText}
  onpointerdown={handleChassisPointerDown}
  onpointerup={handleChassisPointerUp}
  onpointercancel={() => (tapStart = null)}
>
  <div class="flip-chassis">
    {#if parts.hasHours}
      <span class="flip-hour-prefix">{parts.hours}:</span>
    {/if}

    <div
      class="flip-pair"
      onwheel={(e) => handleSlotWheel('min', e)}
    >
      {#each [0, 1] as idx (idx)}
        {@const slot = slots[idx] ?? { curr: '0', prev: '0', next: '0', flipping: false, flipGen: 0 }}
        <div class="flap-card" data-slot={idx} data-flipping={slot.flipping ? 'true' : 'false'}>
          <div class="flap-half top"><span>{slot.flipping ? slot.next : slot.curr}</span></div>
          <div class="flap-half bottom"><span>{slot.flipping ? slot.prev : slot.curr}</span></div>

          {#if slot.flipping}
            {#key slot.flipGen}
              <div class="flap-half top moving">
                <span>{slot.prev}</span>
                <div class="flap-shade top-shade"></div>
              </div>
              <div class="flap-half bottom moving">
                <span>{slot.next}</span>
                <div class="flap-shade bottom-shade"></div>
              </div>
            {/key}
          {/if}

          <div class="flap-hinge" aria-hidden="true"></div>
          <div class="flap-pin left" aria-hidden="true"></div>
          <div class="flap-pin right" aria-hidden="true"></div>
        </div>
      {/each}
    </div>

    <div class="flip-colon" aria-hidden="true">
      <i class="colon-dot"></i>
      <i class="colon-dot"></i>
    </div>

    <div class="flip-pair" onwheel={(e) => handleSlotWheel('sec', e)}>
      {#each [2, 3] as idx (idx)}
        {@const slot = slots[idx] ?? { curr: '0', prev: '0', next: '0', flipping: false, flipGen: 0 }}
        <div class="flap-card" data-slot={idx} data-flipping={slot.flipping ? 'true' : 'false'}>
          <div class="flap-half top"><span>{slot.flipping ? slot.next : slot.curr}</span></div>
          <div class="flap-half bottom"><span>{slot.flipping ? slot.prev : slot.curr}</span></div>

          {#if slot.flipping}
            {#key slot.flipGen}
              <div class="flap-half top moving">
                <span>{slot.prev}</span>
                <div class="flap-shade top-shade"></div>
              </div>
              <div class="flap-half bottom moving">
                <span>{slot.next}</span>
                <div class="flap-shade bottom-shade"></div>
              </div>
            {/key}
          {/if}

          <div class="flap-hinge" aria-hidden="true"></div>
          <div class="flap-pin left" aria-hidden="true"></div>
          <div class="flap-pin right" aria-hidden="true"></div>
        </div>
      {/each}
    </div>

    {#if parts.centisText}
      <span class="flip-centis">{parts.centisText}</span>
    {/if}
  </div>
</div>

<style>
  .flip-deck {
    --tile-w: clamp(22px, min(17.5cqw, 48cqh), 240px);
    --tile-h: calc(var(--tile-w) * 1.44);
    --tile-r: clamp(5px, calc(var(--tile-w) * 0.14), 22px);
    display: inline-flex;
    align-items: center;
    justify-content: center;
    max-width: 100%;
    max-height: 100%;
    user-select: none;
  }

  .flip-deck.wide-digits {
    --tile-w: clamp(20px, min(14.5cqw, 44cqh), 210px);
  }

  .flip-deck.snug {
    --tile-w: clamp(20px, min(17.5cqw, 52cqh), 180px);
    --tile-h: calc(var(--tile-w) * 1.44);
    --tile-r: clamp(4px, calc(var(--tile-w) * 0.14), 16px);
  }

  .flip-chassis {
    display: inline-flex;
    align-items: center;
    gap: clamp(4px, calc(var(--tile-w) * 0.11), 22px);
    padding: clamp(5px, calc(var(--tile-w) * 0.16), 24px) clamp(7px, calc(var(--tile-w) * 0.2), 28px);
    border-radius: clamp(10px, calc(var(--tile-w) * 0.22), 28px);
    background: var(--ink-timer-flap-chassis);
    box-shadow: var(--ink-timer-flap-chassis-shadow);
    border: 1px solid var(--ink-timer-flap-chassis-line);
    box-sizing: border-box;
    max-width: 100%;
  }

  .flip-deck.snug .flip-chassis {
    padding: clamp(4px, calc(var(--tile-w) * 0.14), 16px) clamp(6px, calc(var(--tile-w) * 0.17), 20px);
    gap: clamp(3px, calc(var(--tile-w) * 0.09), 14px);
    border-radius: clamp(8px, calc(var(--tile-w) * 0.2), 22px);
  }

  .flip-pair {
    display: inline-flex;
    gap: clamp(2.5px, calc(var(--tile-w) * 0.08), 14px);
  }

  .flip-hour-prefix,
  .flip-centis {
    font-family: var(--num-font);
    font-weight: 600;
    font-variant-numeric: tabular-nums;
    color: var(--ink-sub);
    line-height: 1;
  }

  .flip-hour-prefix {
    font-size: calc(var(--tile-h) * 0.42);
    padding-right: 2px;
  }

  .flip-centis {
    font-size: calc(var(--tile-h) * 0.28);
    align-self: flex-end;
    padding: 0 2px 4px 2px;
  }

  .flip-colon {
    display: flex;
    flex-direction: column;
    gap: calc(var(--tile-h) * 0.14);
    padding: 0 2px;
  }

  .colon-dot {
    width: clamp(3.5px, calc(var(--tile-w) * 0.085), 14px);
    height: clamp(3.5px, calc(var(--tile-w) * 0.085), 14px);
    border-radius: 50%;
    background: var(--ink-sub);
    display: block;
  }

  .flip-deck.warning .colon-dot,
  .flip-deck.completed .colon-dot {
    background: var(--ink-accent);
  }

  .flap-card {
    position: relative;
    width: var(--tile-w);
    height: var(--tile-h);
    perspective: 720px;
    transform: translateZ(0);
    border-radius: var(--tile-r);
    box-shadow: var(--ink-timer-flap-card-shadow);
  }

  .flap-half {
    position: absolute;
    left: 0;
    right: 0;
    height: 50%;
    overflow: hidden;
    backface-visibility: hidden;
    -webkit-backface-visibility: hidden;
    transform-style: preserve-3d;
    font-family: var(--num-font);
    font-weight: 600;
    font-variant-numeric: tabular-nums;
    font-size: calc(var(--tile-h) * 0.68);
    line-height: var(--tile-h);
    color: var(--ink-text);
    text-align: center;
    will-change: transform;
  }

  .flip-deck.completed .flap-half {
    color: var(--ink-accent-text);
  }

  .flip-deck.dark.completed .flap-half {
    color: var(--ink-accent);
  }

  .flap-half span {
    position: absolute;
    left: 0;
    right: 0;
    height: 200%;
    display: block;
    line-height: var(--tile-h);
  }

  .flap-half.top {
    top: 0;
    background: var(--ink-timer-flap-top);
    border-radius: var(--tile-r) var(--tile-r) 0 0;
    border-top: var(--ink-timer-flap-top-edge);
  }

  .flap-half.top span {
    top: 0;
  }

  .flap-half.bottom {
    bottom: 0;
    background: var(--ink-timer-flap-bot);
    border-radius: 0 0 var(--tile-r) var(--tile-r);
    border-bottom: var(--ink-timer-flap-bot-edge);
  }

  .flap-half.bottom span {
    top: -100%;
  }

  .flap-half.top.moving {
    z-index: 3;
    transform-origin: center bottom;
    animation: flapFoldTop var(--flip-dur, 180ms) cubic-bezier(0.32, 0.04, 0.72, 0.98) forwards;
  }

  .flap-half.bottom.moving {
    z-index: 4;
    transform-origin: center top;
    transform: rotateX(90deg);
    animation: flapUnfoldBottom var(--flip-dur, 180ms) cubic-bezier(0.32, 0.04, 0.72, 0.98) forwards;
  }

  .flap-shade {
    position: absolute;
    inset: 0;
    pointer-events: none;
    opacity: 0;
  }

  .top-shade {
    background: var(--ink-timer-flap-shade-top);
    animation: shadeIn var(--flip-dur, 180ms) linear forwards;
  }

  .bottom-shade {
    background: var(--ink-timer-flap-shade-bot);
    animation: shadeOut var(--flip-dur, 180ms) linear forwards;
  }

  .flap-hinge {
    position: absolute;
    left: 0;
    right: 0;
    top: calc(50% - 0.75px);
    height: 1.5px;
    background: var(--ink-timer-flap-hinge);
    z-index: 5;
    pointer-events: none;
  }

  .flap-pin {
    position: absolute;
    top: calc(50% - 3px);
    width: 3px;
    height: 6px;
    border-radius: 1.5px;
    background: var(--ink-line-strong);
    z-index: 6;
    pointer-events: none;
  }

  .flap-pin.left { left: 1.5px; }
  .flap-pin.right { right: 1.5px; }

  @keyframes flapFoldTop {
    0% { transform: rotateX(0deg); }
    49.9% { transform: rotateX(-90deg); }
    100% { transform: rotateX(-90deg); }
  }

  @keyframes flapUnfoldBottom {
    0% { transform: rotateX(90deg); }
    50% { transform: rotateX(90deg); }
    100% { transform: rotateX(0deg); }
  }

  @keyframes shadeIn {
    0% { opacity: 0; }
    49% { opacity: 0.7; }
    100% { opacity: 0.7; }
  }

  @keyframes shadeOut {
    0% { opacity: 0.7; }
    50% { opacity: 0.55; }
    100% { opacity: 0; }
  }
</style>
