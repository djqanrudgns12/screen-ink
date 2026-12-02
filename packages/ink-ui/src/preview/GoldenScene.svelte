<script>
  import '../lib/tokens.css';
  import { onMount, untrack } from 'svelte';
  import DrawCanvas from '../lib/components/DrawCanvas.svelte';
  import CaptureToolbar from '../lib/components/CaptureToolbar.svelte';
  import Island from '../lib/components/Island.svelte';
  import ZoomHud from '../lib/screens/ZoomHud.svelte';
  import OnboardingWizard from '../lib/screens/OnboardingWizard.svelte';
  import { applyTheme, setLang, setOs, t } from '../lib/index.js';
  import { InkEngine, createInkDocument, MARKER_OPACITY } from '../lib/ink/inkEngine.js';
  import { withBBox } from '../lib/ink/hitTest.js';
  import { ensureBoardAssetsLoaded } from '../lib/ink/boardSurface.js';
  import { normalizeBackgroundId } from '../lib/ink/boardTemplates.js';
  import {
    TOOLBAR_ACTIONS,
    TOOLBAR_ANNOTATE_TOOLS,
    TOOLBAR_HISTORY,
  } from '../lib/models/captureToolbar.js';

  /** @type {{ client: import('@screen-ink/client').InkClient }} */
  let { client } = $props();

  const params = new URLSearchParams(typeof location !== 'undefined' ? location.search : '');
  const mode = params.get('golden') || 'draw';
  const lang = params.get('lang') === 'en' ? 'en' : 'ko';
  const theme = params.get('theme') === 'dark' ? 'dark' : 'light';
  const platform = /** @type {'windows' | 'macos'} */ (params.get('platform') === 'macos' ? 'macos' : 'windows');
  const boardId = normalizeBackgroundId(params.get('board') || 'white-dot');

  const cursorStyle = /** @type {'brackets' | 'ring' | 'drop' | 'pill' | 'pulse'} */ (
    params.get('style') || 'brackets'
  );
  const cursorLocked = params.get('locked') === '1';
  const renderPointer = params.get('pointer') === '1';
  const wizardStep = Number.isFinite(Number(params.get('step'))) ? Number(params.get('step')) : 0;

  setLang(lang);
  setOs(platform);
  if (typeof document !== 'undefined') {
    applyTheme(document.documentElement, theme, false);
    if (mode === 'zoom-cursor') {
      document.documentElement.dataset.view = 'zoom-hud';
    }
  }

  let goldenReady = $state(false);
  /** @type {any} */
  let drawCanvasRef = $state(null);
  /** @type {HTMLCanvasElement | null} */
  let frameImg = $state.raw(null);

  const DOC_W = 1280;
  const DOC_H = 720;

  /** 모자이크·정지 화면 검증용 결정적 배경 이미지(1280×720). */
  function createDeterministicFrame() {
    const c = document.createElement('canvas');
    c.width = DOC_W;
    c.height = DOC_H;
    const g = c.getContext('2d');
    if (!g) return c;
    const grad = g.createLinearGradient(0, 0, DOC_W, DOC_H);
    grad.addColorStop(0, '#EDF2F7');
    grad.addColorStop(1, '#CBD5E1');
    g.fillStyle = grad;
    g.fillRect(0, 0, DOC_W, DOC_H);
    // 격자 + 모자이크 샘플 영역(고대비 블록)
    g.strokeStyle = 'rgba(15, 23, 42, 0.12)';
    g.lineWidth = 1;
    for (let x = 0; x <= DOC_W; x += 64) {
      g.beginPath();
      g.moveTo(x + 0.5, 0);
      g.lineTo(x + 0.5, DOC_H);
      g.stroke();
    }
    for (let y = 0; y <= DOC_H; y += 64) {
      g.beginPath();
      g.moveTo(0, y + 0.5);
      g.lineTo(DOC_W, y + 0.5);
      g.stroke();
    }
    g.fillStyle = '#1D4ED8';
    g.fillRect(880, 440, 140, 180);
    g.fillStyle = '#EA580C';
    g.fillRect(1020, 440, 140, 180);
    g.fillStyle = '#0F172A';
    g.fillRect(920, 480, 200, 100);
    return c;
  }

  /** 펜·필압·형광펜·도형·텍스트·모자이크가 모두 담긴 결정적 판서 문서. */
  function createGoldenDrawEngine() {
    const dpr = typeof window !== 'undefined' ? window.devicePixelRatio || 1 : 1;
    const engine = new InkEngine({
      docOptions: {
        id: 'golden-draw',
        mode: boardId === 'frame' ? 'draw' : 'board',
        background: boardId,
        docSize: { w: DOC_W, h: DOC_H },
        physSize: { w: Math.round(DOC_W * dpr), h: Math.round(DOC_H * dpr) },
        scale: dpr,
      },
      viewport: { w: DOC_W, h: DOC_H },
      platform: 'windows',
      lang: 'ko',
    });

    const penPts = Array.from({ length: 24 }, (_, i) => ({
      x: 90 + i * 11,
      y: 120 + Math.sin(i * 0.45) * 28,
      p: 0.5,
      t: i * 8,
    }));
    const varPts = Array.from({ length: 30 }, (_, i) => ({
      x: 90 + i * 10,
      y: 230 + Math.cos(i * 0.35) * 24,
      p: 0.2 + 0.75 * (0.5 + 0.5 * Math.sin(i * 0.3)),
      t: i * 8,
    }));
    const markerPts1 = Array.from({ length: 18 }, (_, i) => ({
      x: 90 + i * 16,
      y: 340 + Math.sin(i * 0.4) * 14,
      p: 0.5,
      t: i * 8,
    }));
    const markerPts2 = Array.from({ length: 18 }, (_, i) => ({
      x: 150 + i * 12,
      y: 315 + i * 4,
      p: 0.5,
      t: i * 8,
    }));
    const dashedPts = Array.from({ length: 16 }, (_, i) => ({
      x: 90 + i * 18,
      y: 440 + Math.sin(i * 0.5) * 16,
      p: 0.5,
      t: i * 8,
    }));

    const items = [
      withBBox({ id: 'g-pen', kind: 'stroke', tool: 'pen', color: 'R', width: 5, opacity: 1, dashed: false, points: penPts }),
      withBBox({ id: 'g-var', kind: 'stroke', tool: 'pen', color: 'K', width: 6, opacity: 1, dashed: false, points: varPts }),
      withBBox({ id: 'g-mk1', kind: 'stroke', tool: 'marker', color: 'Y', width: 18, opacity: MARKER_OPACITY, dashed: false, points: markerPts1 }),
      withBBox({ id: 'g-mk2', kind: 'stroke', tool: 'marker', color: 'G', width: 18, opacity: MARKER_OPACITY, dashed: false, points: markerPts2 }),
      withBBox({ id: 'g-dash', kind: 'stroke', tool: 'pen', color: 'B', width: 4, opacity: 1, dashed: true, points: dashedPts }),
      withBBox({ id: 'g-line', kind: 'shape', shape: 'line', color: 'O', width: 4, opacity: 1, dashed: false, x1: 480, y1: 110, x2: 760, y2: 145 }),
      withBBox({ id: 'g-rect', kind: 'shape', shape: 'rect', color: 'B', width: 4, opacity: 1, dashed: false, x1: 480, y1: 195, x2: 760, y2: 315 }),
      withBBox({ id: 'g-arrow', kind: 'shape', shape: 'arrow', color: 'R', width: 5, opacity: 1, dashed: true, x1: 480, y1: 385, x2: 760, y2: 435, headLen: 18 }),
      withBBox({ id: 'g-ellipse', kind: 'shape', shape: 'ellipse', color: 'G', width: 4, opacity: 1, dashed: false, x1: 490, y1: 485, x2: 750, y2: 615 }),
      withBBox({
        id: 'g-text-plain',
        kind: 'text',
        color: 'K',
        fontFamily: 'Freesentation',
        fontWeight: 600,
        fontSize: 28,
        x: 860,
        y: 105,
        w: 310,
        h: 40,
        text: 'Golden Ink 123',
        align: 'left',
        bgStyle: 'none',
      }),
      withBBox({
        id: 'g-text-outline',
        kind: 'text',
        color: 'W',
        fontFamily: 'Freesentation',
        fontWeight: 600,
        fontSize: 28,
        x: 860,
        y: 185,
        w: 310,
        h: 40,
        text: 'Outline Label 45',
        align: 'left',
        bgStyle: 'outline',
      }),
      withBBox({
        id: 'g-text-badge',
        kind: 'text',
        color: 'B',
        fontFamily: 'Freesentation',
        fontWeight: 600,
        fontSize: 26,
        x: 860,
        y: 265,
        w: 310,
        h: 48,
        text: 'Badge Text 67',
        align: 'center',
        bgStyle: 'badge',
      }),
      withBBox({ id: 'g-mosaic', kind: 'mosaic', x: 880, y: 440, w: 280, h: 180, blockSize: 16 }),
    ];

    const doc = createInkDocument({
      id: 'golden-draw',
      mode: boardId === 'frame' ? 'draw' : 'board',
      background: boardId,
      docSize: { w: DOC_W, h: DOC_H },
      physSize: { w: Math.round(DOC_W * dpr), h: Math.round(DOC_H * dpr) },
      scale: dpr,
    });
    doc.pages[0].background = boardId;
    doc.pages[0].items = items;
    engine.loadDocument(doc);
    return engine;
  }

  const drawEngine = mode === 'draw' ? createGoldenDrawEngine() : null;

  /** ZoomHud 골든용 결정적 가짜 클라이언트. */
  const mockZoomClient = {
    ...untrack(() => client),
    subscribe(fn) {
      let active = true;
      queueMicrotask(() => {
        if (!active) return;
        fn({
          type: 'zoom',
          zoom: {
            session: 1,
            cursorStyle,
            locked: cursorLocked,
            cursorCss: { x: 140, y: 100 },
            scaleLabel: '×2.0',
            viewport: { x: 0.25, y: 0.25, w: 0.5, h: 0.5 },
            monitorLabel: 'Display 1',
          },
        });
      });
      return () => {
        active = false;
      };
    },
  };

  onMount(async () => {
    if (mode === 'draw' && typeof document !== 'undefined') {
      if (boardId === 'frame') {
        frameImg = createDeterministicFrame();
      } else {
        const dpr = window.devicePixelRatio || 1;
        await ensureBoardAssetsLoaded(boardId, { physW: Math.round(DOC_W * dpr), physH: Math.round(DOC_H * dpr) });
      }
      drawCanvasRef?.redraw?.();
    }
    if (typeof document !== 'undefined' && document.fonts?.ready) {
      await document.fonts.ready;
    }
    await new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r)));
    goldenReady = true;
  });
</script>

<div class="golden-root" data-golden-mode={mode} data-golden-ready={goldenReady ? 'true' : 'false'} data-theme={theme}>
  {#if mode === 'draw' && drawEngine}
    <div class="golden-draw-stage">
      <DrawCanvas
        bind:this={drawCanvasRef}
        engine={drawEngine}
        backgroundImage={frameImg}
        toolbar={false}
        cursorRing={false}
        desynchronized={false}
      />
    </div>
  {:else if mode === 'zoom-cursor'}
    <div class="golden-zoom-stage" data-theme={theme}>
      <ZoomHud client={/** @type {any} */ (mockZoomClient)} />
      {#if renderPointer}
        <svg class="golden-zoom-pointer" viewBox="0 0 14 21" fill="none" shape-rendering="geometricPrecision" aria-hidden="true">
          <path
            d="M1 1.2L1 17.6L4.9 13.7L7.6 19.5L9.9 18.4L7.2 12.6L12.6 12.6L1 1.2Z"
            fill="#FFFFFF"
            stroke="#121212"
            stroke-width="1.5"
            stroke-linejoin="round"
          />
        </svg>
      {/if}
    </div>
  {:else if mode === 'capture-toolbar'}
    <div class="golden-toolbar-stage" data-theme={theme}>
      <CaptureToolbar
        actions={TOOLBAR_ACTIONS}
        tools={TOOLBAR_ANNOTATE_TOOLS}
        history={TOOLBAR_HISTORY}
        activeTool="pen"
        activeColor="R"
        activeSize={4}
        canUndo={true}
        canRedo={false}
        x={24}
        y={24}
      />
    </div>
  {:else if mode === 'island'}
    <div class="golden-island-stage" data-theme={theme}>
      <div class="golden-island-grid">
        <Island variant="region" {platform} text={t('island.capture.regionTitle')} path={['Code', 'Editor']} level={1} value="640×480" />
        <Island variant="result" {platform} text={t('island.capture.copied')} value="640×480" detail={t('island.capture.pasteHint')} valueMuted={true} button={{ label: t('common.save'), key: 'Enter' }} progressDurationMs={1200} paused={true} />
        <Island variant="draw" {platform} penColor="R" text={t('island.draw.title', { tool: t('island.draw.tool.pen') })} penWidth="4px" value="×1.5" keys={['?']} />
        <Island variant="board" {platform} penColor="W" text={t('island.draw.boardTitle', { bg: t('island.draw.board.black') })} value="1 / 1" keys={['W', 'K']} />
        <Island variant="zoom" {platform} text={t('island.zoom.title')} value="×2.0" keys={['LClick']} />
        <Island variant="record" {platform} text="00:42" detail="1920×1080" micOff={true} button={{ label: t('island.record.stopBtn'), key: 'F3', stop: true }} />
      </div>
    </div>
  {:else if mode === 'wizard'}
    <div class="golden-wizard-stage" data-theme={theme}>
      <OnboardingWizard {client} initialStep={wizardStep} />
    </div>
  {/if}
</div>

<style>
  :global(html),
  :global(body) {
    margin: 0;
    padding: 0;
  }

  .golden-root {
    width: 100%;
    min-height: 100vh;
  }

  .golden-draw-stage {
    position: fixed;
    inset: 0;
    width: 1280px;
    height: 720px;
    overflow: hidden;
  }

  .golden-draw-stage :global(.ink-draw) {
    position: absolute;
    inset: 0;
  }

  .golden-zoom-stage {
    position: fixed;
    inset: 0;
    background: var(--ink-bg);
  }

  .golden-zoom-pointer {
    position: fixed;
    left: 0;
    top: 0;
    width: 14px;
    height: 21px;
    transform: translate3d(140px, 100px, 0);
    pointer-events: none;
    filter: drop-shadow(0 1px 1.5px rgba(0, 0, 0, 0.35));
  }

  .golden-toolbar-stage {
    position: relative;
    width: 960px;
    height: 140px;
    background: var(--ink-bg);
  }

  .golden-island-stage {
    width: 1080px;
    padding: 24px;
    background: var(--ink-bg);
  }

  .golden-island-grid {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 14px;
  }

  .golden-wizard-stage {
    width: 1000px;
    height: 640px;
    overflow: hidden;
    background: var(--ink-bg);
  }
</style>
