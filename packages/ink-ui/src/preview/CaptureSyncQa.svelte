<script>
  import '../lib/tokens.css';
  import { onMount, untrack } from 'svelte';
  import SelectionFrame from '../lib/components/SelectionFrame.svelte';
  import IslandHost from '../lib/screens/IslandHost.svelte';
  import { setLang, setOs } from '../lib/i18n/index.svelte.js';

  /**
   * R-CAP-31 Playwright G2 픽셀 무결성·ResizeObserver 검증용 최소 하네스 (`?qa=capture-sync`).
   * @type {{ client: import('@screen-ink/client').InkClient }}
   */
  let { client } = $props();

  const params = new URLSearchParams(typeof location !== 'undefined' ? location.search : '');
  const qaMode = params.get('mode') === 'island' ? 'island' : 'frame';
  const qaBg = params.get('bg') || '';

  setLang('ko');
  setOs('windows');

  /** @type {Set<(e: any) => void>} */
  const qaListeners = new Set();
  /** @type {import('@screen-ink/client').InkClient} */
  const qaClient = untrack(() => ({
    ...client,
    subscribe(fn) {
      qaListeners.add(fn);
      const off = client.subscribe(fn);
      return () => {
        qaListeners.delete(fn);
        off();
      };
    },
  }));

  /** @type {any} */
  let frameProps = $state({
    x: 120,
    y: 80,
    width: 320,
    height: 200,
    state: 'picking',
    variant: 'region',
    scrim: true,
    instant: true,
    aligned: false,
    edges: { top: true, right: true, bottom: true, left: true },
    corners: { tl: true, tr: true, bl: true, br: true },
  });

  /** @type {HTMLCanvasElement | null} */
  let bgCanvas = $state(null);

  /** @param {string} hex */
  function paintBgCanvas(hex) {
    if (!bgCanvas || typeof window === 'undefined') return;
    const w = Math.max(1, window.innerWidth);
    const h = Math.max(1, window.innerHeight);
    bgCanvas.width = w;
    bgCanvas.height = h;
    const ctx = bgCanvas.getContext('2d');
    if (!ctx) return;
    ctx.fillStyle = hex;
    ctx.fillRect(0, 0, w, h);
  }

  onMount(() => {
    if (qaMode === 'frame' && qaBg && /^[0-9a-fA-F]{6}$/.test(qaBg)) {
      paintBgCanvas(`#${qaBg}`);
    }
    const w = /** @type {any} */ (window);
    w.__setFrameProps = (/** @type {any} */ next) => {
      frameProps = {
        edges: { top: true, right: true, bottom: true, left: true },
        corners: { tl: true, tr: true, bl: true, br: true },
        scrim: true,
        instant: true,
        aligned: false,
        variant: 'region',
        state: 'picking',
        ...next,
      };
    };
    w.__pushIsland = (/** @type {any} */ island) => {
      for (const fn of qaListeners) fn({ type: 'island', island });
    };
    w.__pushCapture = (/** @type {any} */ view) => {
      for (const fn of qaListeners) fn({ type: 'capture', view });
    };
    return () => {
      delete w.__setFrameProps;
      delete w.__pushIsland;
      delete w.__pushCapture;
    };
  });
</script>

{#if qaMode === 'island'}
  <main class="qa-stage qa-island-stage">
    <IslandHost client={qaClient} />
  </main>
{:else}
  <main class="qa-stage qa-frame-stage">
    {#if qaBg}
      <canvas bind:this={bgCanvas} class="qa-bg-canvas" aria-hidden="true"></canvas>
    {/if}
    <SelectionFrame
      x={frameProps.x}
      y={frameProps.y}
      width={frameProps.width}
      height={frameProps.height}
      state={frameProps.state}
      variant={frameProps.variant}
      scrim={frameProps.scrim}
      instant={frameProps.instant}
      aligned={frameProps.aligned}
      edges={frameProps.edges}
      corners={frameProps.corners}
      globalWidth={frameProps.globalWidth}
      globalHeight={frameProps.globalHeight}
      midX={frameProps.midX}
      midY={frameProps.midY}
    />
  </main>
{/if}

<style>
  :global(html, body) {
    margin: 0;
    padding: 0;
    width: 100%;
    height: 100%;
    overflow: hidden;
  }

  .qa-stage {
    position: fixed;
    inset: 0;
    overflow: hidden;
  }

  .qa-frame-stage {
    background: var(--ink-surface);
  }

  .qa-island-stage {
    background: var(--ink-bg);
  }

  .qa-bg-canvas {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    display: block;
    pointer-events: none;
  }
</style>
