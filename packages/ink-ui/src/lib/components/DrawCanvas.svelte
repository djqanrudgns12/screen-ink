<script>
  import { onMount, untrack } from 'svelte';
  import { normalizeEventTimestamp, viewToDoc } from '../ink/coords.js';
  import { acquirePooledWebglBg, releasePooledWebglBg } from '../ink/webglBg.js';
  import {
    bakeItem,
    createCanvasTextMeasurer,
    drawBackground,
    hiddenDiffBBox,
    renderActiveIncremental,
    renderItems,
    renderItemsDirty,
    sameIdSet,
  } from '../ink/canvasRender.js';
  import { BoardSurfaceCache, requestBoardAssets } from '../ink/boardSurface.js';
  import { pickSmartInkColor } from '../ink/boardContrast.js';
  import { DEFAULT_BOARD_ID, isLightBoard, normalizeBoardTemplateId } from '../ink/boardTemplates.js';
  import { defaultElementAssetCache } from '../ink/elementAssetCache.js';
  import { collectDocumentAttributions } from '../ink/elementParametric.js';
  import { trackUi } from '../models/telemetryUi.js';
  import {
    DEFAULT_FONT_FAMILY,
    DEFAULT_FONT_WEIGHT,
    normalizeFontWeight,
  } from '../models/fontPicker.js';
  import {
    isDrawToolbarToggleKey,
    matchDrawSizeBracketKey,
    resolveDrawToolbarToggleLabel,
  } from '../ink/drawKeys.js';
  import { createPenLatencyMeter } from '../ink/penMetrics.js';
  import { setLang, setOs, t } from '../i18n/index.svelte.js';
  import { comboMap, placeSaveMenu, saveMenuHints } from '../models/captureToolbar.js';
  import { computeTopIslandRect } from '../models/popoverPlacement.js';
  import { computeCursorRing, ringCursor, shouldEmitDrawFirstPaint } from '../models/drawUi.js';
  import {
    DRAW_TOOLBAR_IDLE_MS,
    DRAW_TOOLBAR_PROXIMITY_PX,
    activeDrawToolId,
    drawToolSizeToEngineWidth,
    engineWidthToDrawToolSize,
    isNearRect,
    panelToolIdForDraw,
    placeDrawColorPanel,
    placeBoardPickerPanel,
    resolveDrawToolbarVisibility,
  } from '../models/drawToolbar.js';
  import { normalizeColorValue, pushRecentColor, rgbToHex } from '../models/palette.js';
  import {
    clampToolSize,
    createDefaultAnnotateStyle,
    getToolSizeSpec,
    stepSize,
  } from '../models/inkSize.js';
  import BoardPickerPanel from './BoardPickerPanel.svelte';
  import ColorWidthPanel from './ColorWidthPanel.svelte';
  import DrawToolbar from './DrawToolbar.svelte';
  import ElementMiniBar from './ElementMiniBar.svelte';
  import ElementPanel from './ElementPanel.svelte';
  import SaveMenu from './SaveMenu.svelte';
  import TextOverlayControl from './TextOverlayControl.svelte';

  /**
   * 그리기·칠판 캔버스(A §3.1·§3.5, 4.2 · R2-DRAW-TB · R2-ANN-5):
   * - 3층 canvas(0 배경 · 1 굳힌 그리기 · 2 지금 획) + DOM 층(글자 입력 상자 · 펜 고리)
   * - 아래 가운데 유리 알약 도구 막대(DrawToolbar) + 색·굵기 패널(ColorWidthPanel) + 화면 색 따기(스포이트)
   * @type {{
   *   client?: import('@screen-ink/client').InkClient | null,
   *   engine: import('../ink/inkEngine.js').InkEngine,
   *   backgroundImage?: any,
   *   bgFailed?: boolean,
   *   readyToPaint?: boolean,
   *   nativeCoverActive?: boolean,
   *   desynchronized?: boolean,
   *   keyboard?: boolean,
   *   cursorRing?: boolean,
   *   toolbar?: boolean,
   *   zoomLinked?: boolean,
   *   deferRightClickUp?: boolean,
   *   initialCursor?: { x: number, y: number } | null,
   *   styleState?: import('../models/inkSize.js').AnnotateStyleState | null,
   *   recentBoards?: ReadonlyArray<string>,
   *   defaultBoardId?: string,
   *   saveHints?: { designated: string | null, designatedTitle: string, recent: string | null, recentTitle: string },
   *   fontFamily?: string,
   *   fontWeight?: number,
   *   recentFonts?: ReadonlyArray<string>,
   *   systemFonts?: ReadonlyArray<string>,
   *   onFont?: (family: string, weight: number) => void,
   *   onFontPreview?: (preview: { family: string, weight: number } | null) => void,
   *   onFontOpenChange?: (open: boolean) => void,
   *   onRequestSystemFonts?: () => void,
   *   onPinDefaultBoard?: (id: import('../ink/boardTemplates.js').BoardTemplateId) => void,
   *   onStyleChange?: (next: import('../models/inkSize.js').AnnotateStyleState, meta: { kind: 'color' | 'size', toolId: string, color?: string, size?: number }) => void,
   *   onEffect?: (effect: import('../ink/inkEngine.js').InkEffect) => void,
   *   onUiEvent?: (kind: 'stylePanel' | 'eyedropper' | 'toolbarToggle' | 'boardPicker' | 'undo' | 'redo' | 'clear') => void,
   *   onPenMetrics?: (summary: import('../ink/penMetrics.js').PenLatencySummary | import('../ink/penMetrics.js').PenLatencyDetail) => void,
   *   onPerfLog?: (message: string) => void,
   *   onFirstPaint?: (at: number, renderMs: number, info?: { usedGl: boolean, bgFailed: boolean }) => void,
   *   disabled?: boolean,
   *   class?: string,
   * }}
   */
  let {
    client = null,
    engine,
    backgroundImage = null,
    bgFailed = false,
    readyToPaint = true,
    nativeCoverActive = false,
    desynchronized = true,
    keyboard = true,
    cursorRing = true,
    toolbar = true,
    zoomLinked = false,
    deferRightClickUp = false,
    initialCursor = null,
    styleState = null,
    recentBoards = [],
    defaultBoardId = DEFAULT_BOARD_ID,
    saveHints = saveMenuHints(null),
    fontFamily = DEFAULT_FONT_FAMILY,
    fontWeight = DEFAULT_FONT_WEIGHT,
    recentFonts = [],
    systemFonts = [],
    onFont = undefined,
    onFontPreview = undefined,
    onFontOpenChange = undefined,
    onRequestSystemFonts = undefined,
    onPinDefaultBoard = undefined,
    onStyleChange,
    onEffect,
    onUiEvent = undefined,
    onPenMetrics,
    onPerfLog = undefined,
    onFirstPaint,
    disabled = false,
    class: className = '',
  } = $props();

  /** @type {HTMLDivElement | null} */
  let rootEl = $state(null);
  /** @type {HTMLCanvasElement | null} */
  let bgEl = $state(null);
  /** @type {HTMLDivElement | null} */
  let bgGlHostEl = $state(null);
  let glActive = $state(false);
  /** @type {HTMLCanvasElement | null} */
  let bakedEl = $state(null);
  /** @type {HTMLCanvasElement | null} */
  let activeEl = $state(null);
  /** @type {HTMLDivElement | null} */
  let ringEl = $state(null);
  /** @type {any} */
  let toolbarRef = $state(null);

  // DOM 층이 쓰는 엔진 상태(바뀔 때만 다시 넣는다)
  /** @type {import('../ink/inkEngine.js').InkEngine['editing']} */
  let editing = $state.raw(null);
  /** @type {import('../ink/inkEngine.js').TextItem | null} */
  let selectedText = $state.raw(null);
  /** @type {any} */
  let selectedElement = $state.raw(null);
  /** @type {import('../ink/inkEngine.js').Rect | null} */
  let selectionBox = $state.raw(null);
  /** @type {'nwse-resize' | 'nesw-resize' | 'ew-resize' | 'ns-resize' | 'move' | 'grabbing' | null} */
  let hoverCursor = $state(null);
  /** @type {string | null} */
  let gestureKind = $state(null);
  /** @type {number | null} */
  let resizingFontPx = $state(null);
  let overTextBar = $state(false);
  let viewState = $state.raw({ s: 1, tx: 0, ty: 0 });
  /** @type {import('../ink/inkEngine.js').InkTool} */
  let toolState = $state('pen');
  /** @type {string | null} */
  let shapeToolState = $state(null);
  /** 손(팬) 모드가 끝나면 돌아갈 도구 — 손 모드에서 보이고 바뀌는 크기는 이 도구의 것이다. */
  let prevToolState = $state('pen');
  let widthPx = $state(4);
  let colorCode = $state('R');
  /** @type {import('../ink/inkEngine.js').InkBackground} */
  let bgState = $state('frame');
  let autoInkColorState = $state(true);
  let eraserCss = $state(16);
  let canUndo = $state(false);
  let canRedo = $state(false);
  let hasItems = $state(false);
  let platformState = $state(/** @type {'windows' | 'macos'} */ ('windows'));
  /** @type {Record<string, string>} */
  let shortcutsMap = $state.raw({});
  let toolbarToggleKey = $derived(resolveDrawToolbarToggleLabel(shortcutsMap, platformState));
  let ringVisible = $state(false);
  let pressing = $state(false);
  let pendingDeferredRightClick = false;
  /** @type {number | null} */
  let activePointerId = null;
  let activeButton = -1;

  // 도구 막대 · 색·굵기 패널 상태(R2-DRAW-TB · R2-ANN-5)
  let toolbarHidden = $state(false);
  let toolbarIdleDim = $state(false);
  let overToolbar = $state(false);
  let overPanel = $state(false);
  let nearToolbar = $state(false);
  let panelOpen = $state(false);
  let elementPanelOpen = $state(false);
  let overElementPanel = $state(false);
  let overElementBar = $state(false);
  let elementSearchFocused = $state(false);
  let elementMiniTextFocused = $state(false);
  /** @type {'none' | 'number' | 'check'} */
  let stampMode = $state('none');
  let stampCounter = $state(1);
  /** @type {(() => void) | null} */
  let elementDragCleanup = null;
  let boardPickerOpen = $state(false);
  let overBoardPicker = $state(false);
  let saveMenuOpen = $state(false);
  let overSaveMenu = $state(false);
  let eyedropperActive = $state(false);
  let canEyedropper = $state(false);
  /** @type {number | null} */
  let styleAnchorX = $state(null);
  /** @type {number | null} */
  let boardAnchorX = $state(null);
  /** @type {number | null} */
  let saveAnchorX = $state(null);
  let pageIndex = $state(0);
  let pageCount = $state(1);
  let panelW = $state(284);
  let panelH = $state(216);
  let boardPickerW = $state(468);
  let boardPickerH = $state(320);
  let saveMenuW = $state(0);
  let saveMenuH = $state(0);
  let viewportW = $state(1280);
  let viewportH = $state(720);
  let barTick = $state(0);
  let localStyle = $state(createDefaultAnnotateStyle());
  /**
   * 칠판에서 쓰는 도구별 크기(이 세션만 — 화면 판서 저장값을 덮지 않는다). 글자 크기는 칠판에서도 localStyle에 함께 기억한다.
   * @type {Record<string, number>}
   */
  const boardSizes = {};
  /** @type {import('../models/inkSize.js').AnnotateStyleState | null} */
  let appliedExternalStyle = null;
  /**
   * 저장값(annotate.style)이 처음 오기 전에 사용자가 직접 바꾼 도구 — 그 크기만 저장값보다 앞선다.
   * @type {Set<string>}
   */
  const sizedBeforeStyle = new Set();
  /**
   * 지금 엔진 굵기가 속한 바탕 갈래(화면 `frame` · 칠판 `board`). 첫 동기화 때 정한다.
   * @type {'frame' | 'board' | null}
   */
  let sizeDomain = null;
  /** @type {unknown} */
  let lastShortcutsRef = null;
  /** @type {ReturnType<typeof setTimeout> | null} */
  let toolbarIdleTimer = null;

  // 그리기 상태(반응형 아님 — rAF 안에서만)
  /** @type {CanvasRenderingContext2D | null} */
  let bgCtx = null;
  /** @type {ReturnType<typeof acquirePooledWebglBg>} */
  let glEntry = null;
  /** @type {HTMLCanvasElement | null} */
  let bgGlEl = null;
  /** @type {NonNullable<ReturnType<typeof acquirePooledWebglBg>>['renderer'] | null} */
  let glBg = null;
  let glLost = false;
  /** @type {{ w: number, h: number } | null} */
  let devicePixelBox = null;
  /** @type {HTMLCanvasElement | null} */
  let eye1xCanvas = null;
  /** @type {CanvasRenderingContext2D | null} */
  let eye1xCtx = null;
  /** @type {HTMLCanvasElement | null} */
  let mosaicScratch = null;
  let lastDomDocRev = -1;
  let lastDomViewRev = -1;
  let lastDomHiddenRev = -1;
  /** @type {CanvasRenderingContext2D | null} */
  let bakedCtx = null;
  /** @type {CanvasRenderingContext2D | null} */
  let activeCtx = null;
  let dpr = 1;
  let cssW = 0;
  let cssH = 0;
  let canvasW = 0;
  let canvasH = 0;
  let sizeDirty = true;
  let domDirty = false;
  const surfaceCache = new BoardSurfaceCache();
  let bgReadyVersion = 0;
  let glUnavailable = false;
  /** @type {{ view: number, doc: number, hidden: number, active: number, bg: string, bgReady: number, autoInk: boolean, image: any, bgFailed: boolean }} */
  let drawn = { view: -1, doc: -1, hidden: -1, active: -1, bg: '', bgReady: 0, autoInk: true, image: undefined, bgFailed: false };
  /** @type {{ x: number, y: number, w: number, h: number } | null} */
  let activeDirty = null;
  /** @type {import('../ink/canvasRender.js').ActiveIncState | null} */
  let incActiveState = null;
  /** @type {HTMLCanvasElement | null} */
  let tailBackupCanvas = null;
  /** @type {Set<string>} */
  let drawnHiddenSet = new Set();
  let raf = 0;
  let firstPainted = false;
  /** @type {DOMRect | { left: number, top: number }} */
  let rootRect = { left: 0, top: 0 };
  let hasRingPos = $state(false);
  let ringX = 0;
  let ringY = 0;
  const meter = createPenLatencyMeter();
  /** @type {ReturnType<typeof import('../perf/uiPerf.js').createUiPerfReporter> | null} */
  let uiPerf = null;

  /** @param {number} w @param {number} h */
  function createCanvas(w, h) {
    const c = document.createElement('canvas');
    c.width = w;
    c.height = h;
    return c;
  }

  /** @param {number} w @param {number} h */
  function createMosaicScratch(w, h) {
    if (!mosaicScratch) mosaicScratch = document.createElement('canvas');
    if (mosaicScratch.width !== w) mosaicScratch.width = w;
    if (mosaicScratch.height !== h) mosaicScratch.height = h;
    return mosaicScratch;
  }

  /** @param {number} w @param {number} h */
  function createTailCanvas(w, h) {
    if (typeof document === 'undefined') return null;
    if (!tailBackupCanvas) tailBackupCanvas = document.createElement('canvas');
    if (tailBackupCanvas.width < w) tailBackupCanvas.width = w;
    if (tailBackupCanvas.height < h) tailBackupCanvas.height = h;
    return tailBackupCanvas;
  }

  function schedule() {
    if (!raf && typeof requestAnimationFrame === 'function') raf = requestAnimationFrame(frame);
  }

  /** @param {number} now */
  function frame(now) {
    raf = 0;
    if (import.meta.env.VITE_SCREEN_INK_PERF === '1' && uiPerf) {
      uiPerf.flushInputOnRaf(performance.now());
    }
    // tick이 내는 효과(제안 4초 만료 → suggestEnd, 멈춤 판정 등)를 버리지 않는다
    emit(engine.tick(now));
    paint();
    if (meter.pendingCount) meter.painted(performance.now());
    if (engine.needsTick()) schedule();
  }

  function ensureEye1x() {
    if (!eye1xCanvas && typeof document !== 'undefined') {
      eye1xCanvas = createCanvas(1, 1);
      eye1xCtx = eye1xCanvas.getContext('2d', { willReadFrequently: true });
    }
    return eye1xCtx;
  }

  let drawnGl = false;

  function isAwaitingNativeCoverFrame() {
    return nativeCoverActive && engine.background === 'frame' && !backgroundImage && !bgFailed;
  }

  function ensureGlBg() {
    if (glLost || glUnavailable) return null;
    if (glBg) return glBg;
    if (!bgGlHostEl) return null;
    const entry = acquirePooledWebglBg({
      onContextLost: () => {
        glLost = true;
        glActive = false;
        if (bgGlHostEl) bgGlHostEl.dataset.active = 'false';
        sizeDirty = true;
        // DZ-14-B: 컨텍스트 손실 즉시 2D 배경으로 동기 재도장해 1프레임 검정 번쩍임을 막는다
        paint();
      },
      onContextRestored: () => {
        glLost = false;
        sizeDirty = true;
        schedule();
      },
    });
    if (!entry) {
      glUnavailable = true;
      return null;
    }
    glEntry = entry;
    bgGlEl = entry.canvas;
    glBg = entry.renderer;
    bgGlEl.style.width = '100%';
    bgGlEl.style.height = '100%';
    bgGlEl.style.display = 'block';
    if (bgGlEl.parentNode !== bgGlHostEl) {
      bgGlHostEl.appendChild(bgGlEl);
    }
    return glBg;
  }

  function ensureBgCtx() {
    if (!bgEl) return null;
    if (bgEl.width !== canvasW || bgEl.height !== canvasH) {
      bgEl.width = canvasW;
      bgEl.height = canvasH;
    }
    if (!bgCtx) {
      bgCtx = bgEl.getContext('2d', { alpha: false });
    }
    return bgCtx;
  }

  function refreshEyedropperCapability() {
    if (engine.background !== 'frame' || !backgroundImage || canvasW <= 0 || canvasH <= 0) {
      canEyedropper = false;
      if (eyedropperActive) eyedropperActive = false;
      return;
    }
    const rawImg = /** @type {any} */ (backgroundImage);
    if (rawImg?.kind === 'raw-bgra') {
      const n = rawImg.width * rawImg.height * 4;
      canEyedropper =
        rawImg.data instanceof Uint8Array &&
        rawImg.width > 0 &&
        rawImg.height > 0 &&
        Number.isSafeInteger(n) &&
        rawImg.data.byteLength >= n;
      if (!canEyedropper && eyedropperActive) eyedropperActive = false;
      return;
    }
    canEyedropper = true;
  }

  /** 스포이트 실제 사용 시에만 1×1 픽셀 읽기 가능 여부(오염 여부)를 확인해 첫 페인트 4K 동기 리드백을 막는다. */
  function verifyEyedropperReadable() {
    if (!canEyedropper || engine.background !== 'frame' || !backgroundImage || canvasW <= 0 || canvasH <= 0) {
      canEyedropper = false;
      return false;
    }
    const rawImg = /** @type {any} */ (backgroundImage);
    if (rawImg?.kind === 'raw-bgra') return true;
    try {
      const ctx1 = ensureEye1x();
      if (!ctx1) {
        canEyedropper = false;
        return false;
      }
      ctx1.clearRect(0, 0, 1, 1);
      const src = !glActive && bgEl && bgEl.width > 0 && bgEl.height > 0 ? bgEl : backgroundImage;
      ctx1.drawImage(src, 0, 0, 1, 1, 0, 0, 1, 1);
      ctx1.getImageData(0, 0, 1, 1);
      return true;
    } catch {
      canEyedropper = false;
      if (eyedropperActive) eyedropperActive = false;
      return false;
    }
  }

  function paint() {
    if (domDirty) {
      domDirty = false;
      syncDom();
    }
    if (!bakedCtx || !activeCtx || canvasW === 0) return;
    const perfT0 = import.meta.env.VITE_SCREEN_INK_PERF === '1' && uiPerf ? performance.now() : 0;
    const paintStart = firstPainted ? 0 : performance.now();
    const e = engine;
    const bg = e.background;
    const image = backgroundImage;
    const viewChanged = sizeDirty || e.revs.view !== drawn.view;
    const bgChanged = bg !== drawn.bg;
    const bgReadyChanged = bgReadyVersion !== drawn.bgReady;
    const bgFailedChanged = bgFailed !== drawn.bgFailed;
    const imageChanged = image !== drawn.image;
    const autoInkChanged = e.config.autoInkColor !== drawn.autoInk;
    const dprX = cssW > 0 ? canvasW / cssW : dpr;
    const dprY = cssH > 0 ? canvasH / cssH : dpr;
    const imageW = image instanceof HTMLImageElement ? image.naturalWidth : /** @type {any} */ (image)?.width;
    const imageH = image instanceof HTMLImageElement ? image.naturalHeight : /** @type {any} */ (image)?.height;
    const base = {
      view: e.view,
      dpr,
      dprX,
      dprY,
      canvasW,
      canvasH,
      background: bg,
      minimalSafeOnly: !e.config.autoInkColor,
      image,
      imageScale: typeof imageW === 'number' && imageW > 0 ? imageW / e.doc.docSize.w : 1,
      imageScaleX: typeof imageW === 'number' && imageW > 0 ? imageW / e.doc.docSize.w : 1,
      imageScaleY: typeof imageH === 'number' && imageH > 0 ? imageH / e.doc.docSize.h : 1,
      interacting: Boolean(e.gesture),
      createCanvas: createMosaicScratch,
    };
    if (viewChanged || bgChanged || bgReadyChanged || bgFailedChanged || imageChanged) {
      let usedGl = false;
      if (bg === 'frame' && Boolean(image) && !glLost) {
        const activeGl = ensureGlBg();
        if (activeGl && bgGlEl) {
          if (bgGlEl.width !== canvasW) bgGlEl.width = canvasW;
          if (bgGlEl.height !== canvasH) bgGlEl.height = canvasH;
          usedGl = activeGl.render({
            image,
            view: e.view,
            docSize: e.doc.docSize,
            dpr,
            dprX,
            dprY,
            canvasW,
            canvasH,
            crispText: e.config.crispText,
          });
        }
      }
      glActive = usedGl;
      if (bgGlHostEl) bgGlHostEl.dataset.active = usedGl ? 'true' : 'false';
      // 배경 프레임이 도착하기 전(또는 확대 연동 실패)에는 2D 불투명 회색을 깔지 않고 투명을 유지해
      // 아래의 네이티브 정지 덮개가 그대로 보이게 한다(깜빡임·불필요한 2D 풀스크린 버퍼 할당 차단).
      const transparentFrameBg = bg === 'frame' && ((!image && !bgFailed) || (zoomLinked && bgFailed));
      if ((usedGl || transparentFrameBg) && bgEl && (bgCtx || bgEl.width > 0 || bgEl.height > 0)) {
        bgEl.width = 0;
        bgEl.height = 0;
        bgCtx = null;
      }
      if (!usedGl && !transparentFrameBg) {
        const ctx2d = ensureBgCtx();
        if (ctx2d) {
          drawBackground(ctx2d, {
            background: bg,
            image,
            createCanvas,
            skipFrameImage: false,
            zoomLinked,
            bgFailed,
            transparentWhenLoading: true,
            view: e.view,
            dpr,
            dprX,
            dprY,
            docSize: e.doc.docSize,
            canvasW,
            canvasH,
            surfaceCache,
          });
        }
        if (bg !== 'frame') {
          requestBoardAssets(bg, {
            physW: canvasW,
            physH: canvasH,
            scope: surfaceCache,
            onReady: () => {
              if (!bakedCtx) return;
              surfaceCache.evictByPrefix(`${normalizeBoardTemplateId(bg)}|`);
              bgReadyVersion += 1;
              schedule();
            },
          });
        }
      }
      if (bgChanged || imageChanged || usedGl !== drawnGl) {
        refreshEyedropperCapability();
      }
      drawnGl = usedGl;
    }
    const docChanged = e.revs.doc !== drawn.doc;
    const hiddenChanged = e.revs.hidden !== drawn.hidden;
    const mosaicNeedsRebake = imageChanged && Boolean(image) && e.items.some((it) => it.kind === 'mosaic');
    if (viewChanged || bgChanged || autoInkChanged || docChanged || hiddenChanged || mosaicNeedsRebake) {
      const canIncremental1 = !viewChanged && !bgChanged && !autoInkChanged && !mosaicNeedsRebake;
      const eraseCommitted = Boolean(
        canIncremental1 &&
          docChanged &&
          e.lastErase &&
          e.lastErase.docRev === e.revs.doc &&
          e.revs.doc === drawn.doc + 1 &&
          e.hidden.size === 0 &&
          sameIdSet(drawnHiddenSet, e.lastErase.ids),
      );
      if (eraseCommitted) {
        // 지우개로 숨겨 그려진 항목이 최종 제거됨 → 1층 재그리기 0회
      } else if (canIncremental1 && docChanged && !hiddenChanged) {
        const pending = e.getPendingAppendsSince(drawn.doc);
        if (pending) {
          for (let i = 0; i < pending.length; i++) bakeItem(bakedCtx, pending[i], base);
        } else if (
          e.lastErase &&
          e.lastErase.docRev === e.revs.doc &&
          e.revs.doc === drawn.doc + 1 &&
          e.lastErase.dirtyRect
        ) {
          renderItemsDirty(bakedCtx, e.items, e.lastErase.dirtyRect, { ...base, hidden: e.hidden });
        } else {
          const tl = viewToDoc(0, 0, e.view);
          const br = viewToDoc(cssW || e.doc.docSize.w, cssH || e.doc.docSize.h, e.view);
          const viewBounds = {
            x: Math.min(tl.dx, br.dx) - 64,
            y: Math.min(tl.dy, br.dy) - 64,
            w: Math.abs(br.dx - tl.dx) + 128,
            h: Math.abs(br.dy - tl.dy) + 128,
          };
          renderItems(bakedCtx, e.items, { ...base, hidden: e.hidden, viewBounds });
        }
      } else if (canIncremental1 && hiddenChanged && !docChanged) {
        const diffRect = hiddenDiffBBox(e.items, drawnHiddenSet, e.hidden);
        if (diffRect) {
          renderItemsDirty(bakedCtx, e.items, diffRect, { ...base, hidden: e.hidden });
        }
      } else {
        const tl = viewToDoc(0, 0, e.view);
        const br = viewToDoc(cssW || e.doc.docSize.w, cssH || e.doc.docSize.h, e.view);
        const viewBounds = {
          x: Math.min(tl.dx, br.dx) - 64,
          y: Math.min(tl.dy, br.dy) - 64,
          w: Math.abs(br.dx - tl.dx) + 128,
          h: Math.abs(br.dy - tl.dy) + 128,
        };
        renderItems(bakedCtx, e.items, { ...base, hidden: e.hidden, viewBounds });
      }
    }
    if (
      viewChanged ||
      bgChanged ||
      autoInkChanged ||
      docChanged ||
      hiddenChanged ||
      mosaicNeedsRebake ||
      (imageChanged && Boolean(image) && e.tool === 'mosaic') ||
      e.revs.active !== drawn.active
    ) {
      if (viewChanged || bgChanged || autoInkChanged || docChanged || hiddenChanged || mosaicNeedsRebake || sizeDirty) {
        incActiveState = null;
      }
      const pv = e.getPreview({ zeroCopyMove: true });
      const activeRes = renderActiveIncremental(
        activeCtx,
        {
          items: pv.items,
          movedItems: pv.movedItems,
          moveOffset: pv.moveOffset,
          marquee: pv.marquee,
          selectionBox: e.selectionBox(),
          hoverBox: e.hoverBox(),
          handles: e.selection.length === 1,
          eightWay: e.isSingleElementSelected(),
        },
        { ...base, activeCanvas: activeEl, createTailCanvas },
        activeDirty,
        incActiveState,
      );
      activeDirty = activeRes.dirty;
      incActiveState = activeRes.incState;
    }
    if (hiddenChanged) {
      drawnHiddenSet = new Set(e.hidden);
    }
    drawn = {
      view: e.revs.view,
      doc: e.revs.doc,
      hidden: e.revs.hidden,
      active: e.revs.active,
      bg,
      bgReady: bgReadyVersion,
      autoInk: e.config.autoInkColor,
      image,
      bgFailed,
    };
    sizeDirty = false;
    if (shouldEmitDrawFirstPaint({ firstPainted, readyToPaint, background: bg, hasImage: Boolean(image), bgFailed })) {
      firstPainted = true;
      const at = performance.now();
      onFirstPaint?.(at, at - paintStart, { usedGl: drawnGl, bgFailed });
    }
    if (import.meta.env.VITE_SCREEN_INK_PERF === '1' && uiPerf && perfT0 > 0) {
      uiPerf.recordPaint(performance.now() - perfT0);
    }
  }

  function syncDom() {
    const e = engine;
    const nextSelText = e.selectedTextItem();
    const nextSelEl = e.selectedElementItem?.() ?? null;
    const nextSelBox = (nextSelText || nextSelEl) ? e.selectionBox() : null;
    const nextHoverCursor = e.hoverCursor();
    const nextGestureKind = e.gesture?.kind ?? null;
    const nextResizingFontPx =
      e.gesture?.kind === 'resize' && e.gesture.fontAfter != null
        ? Math.max(1, Math.round(e.gesture.fontAfter * e.view.s))
        : null;
    const selBoxSame =
      nextSelBox === selectionBox ||
      (Boolean(nextSelBox && selectionBox) &&
        nextSelBox.x === selectionBox.x &&
        nextSelBox.y === selectionBox.y &&
        nextSelBox.w === selectionBox.w &&
        nextSelBox.h === selectionBox.h);
    if (
      e.revs.doc === lastDomDocRev &&
      e.revs.view === lastDomViewRev &&
      e.revs.hidden === lastDomHiddenRev &&
      e.editing === editing &&
      nextSelText === selectedText &&
      nextSelEl === selectedElement &&
      selBoxSame &&
      nextHoverCursor === hoverCursor &&
      nextGestureKind === gestureKind &&
      nextResizingFontPx === resizingFontPx &&
      e.tool === toolState &&
      e.shapeTool === shapeToolState &&
      e.widthPx === widthPx &&
      e.color === colorCode &&
      e.background === bgState &&
      e.config.autoInkColor === autoInkColorState &&
      e.doc.activePage === pageIndex &&
      e.doc.pages.length === pageCount &&
      (e.stampMode ?? 'none') === stampMode &&
      (e.stampCounter ?? 1) === stampCounter
    ) {
      return;
    }
    lastDomDocRev = e.revs.doc;
    lastDomViewRev = e.revs.view;
    lastDomHiddenRev = e.revs.hidden;
    if (e.editing !== editing) editing = e.editing;
    if (nextSelText !== selectedText) selectedText = nextSelText;
    if (nextSelEl !== selectedElement) selectedElement = nextSelEl;
    if (!selBoxSame) selectionBox = nextSelBox;
    stampMode = e.stampMode ?? 'none';
    stampCounter = e.stampCounter ?? 1;
    if (nextHoverCursor !== hoverCursor) hoverCursor = nextHoverCursor;
    if (nextGestureKind !== gestureKind) gestureKind = nextGestureKind;
    if (nextResizingFontPx !== resizingFontPx) resizingFontPx = nextResizingFontPx;
    if (e.view !== viewState) viewState = e.view;
    toolState = e.tool;
    prevToolState = e.prevTool;
    shapeToolState = e.shapeTool;
    widthPx = e.widthPx;
    colorCode = e.color;
    bgState = e.background;
    autoInkColorState = e.config.autoInkColor;
    pageIndex = e.doc.activePage;
    pageCount = e.doc.pages.length;
    eraserCss = e.eraserRadius * e.view.s * 2;
    canUndo = e.canUndo;
    canRedo = e.canRedo;
    hasItems = e.items.length > 0;
    platformState = e.platform;
    if (e.shortcuts !== lastShortcutsRef) {
      lastShortcutsRef = e.shortcuts;
      shortcutsMap = comboMap(e.shortcuts);
    }
    setOs(e.platform);
    if (e.lang) setLang(e.lang);

    untrack(keepEngineToolSize);
  }

  // ── 도구별 크기 기억 ──

  /** 크기를 보여 주고 바꿀 도구(손 모드면 돌아갈 도구). */
  function sizeUiToolId() {
    return activeDrawToolId(engine.tool === 'pan' ? engine.prevTool : engine.tool, engine.shapeTool);
  }

  /** @param {string} pId */
  function isBoardOnlySize(pId) {
    return engine.background !== 'frame' && pId !== 'text';
  }

  /** @param {string} pId @returns {number | undefined} */
  function savedToolSize(pId) {
    return (isBoardOnlySize(pId) ? boardSizes[pId] : undefined) ?? localStyle.tools[pId]?.size;
  }

  /** @param {string} pId @param {number} size */
  function keepToolSize(pId, size) {
    if (isBoardOnlySize(pId)) {
      boardSizes[pId] = size;
      return;
    }
    const prev = localStyle.tools[pId];
    if (prev?.size === size) return;
    localStyle = { ...localStyle, tools: { ...localStyle.tools, [pId]: { ...prev, size } } };
  }

  /**
   * 화면 ↔ 칠판으로 바탕 갈래가 바뀌었으면 그 갈래에 기억한 지금 도구의 크기를 되살린다.
   * 칠판 굵기가 화면 판서 기억(localStyle → annotate.style)으로 새지 않게, 화면 굵기가 칠판으로 새지 않게 한다.
   * 칠판에 처음 들어갈 때(칠판 기억이 없을 때)는 지금 굵기를 이어 쓰고, 글자 크기는 둘이 같이 쓴다.
   */
  function followSizeDomain() {
    const next = engine.background === 'frame' ? 'frame' : 'board';
    if (sizeDomain === next) return;
    const first = sizeDomain === null;
    sizeDomain = next;
    if (first) return;
    const pId = panelToolIdForDraw(sizeUiToolId());
    const size = next === 'board' && pId !== 'text' ? boardSizes[pId] : localStyle.tools[pId]?.size;
    if (typeof size !== 'number') return;
    if (engine.setWidth(drawToolSizeToEngineWidth(pId, size))) engine.notify();
  }

  /** 엔진 굵기를 지금 도구의 크기로 기억한다. 고르기·손은 직전 도구의 굵기가 남아 있을 뿐이라 건너뛴다. */
  function keepEngineToolSize() {
    followSizeDomain();
    if (engine.tool === 'select' || engine.tool === 'pan') return;
    const pId = panelToolIdForDraw(sizeUiToolId());
    keepToolSize(pId, engineWidthToDrawToolSize(pId, engine.widthPx));
  }

  /** 도구를 바꾼 직후, 그 도구에 기억해 둔 크기를 엔진에 되살린다. */
  function applySavedToolSize() {
    const pId = panelToolIdForDraw(sizeUiToolId());
    const size = savedToolSize(pId);
    if (typeof size !== 'number') return;
    const w = drawToolSizeToEngineWidth(pId, size);
    if (w !== engine.widthPx) engine.setWidth(w);
  }

  /** 사용자가 이 도구의 크기를 직접 바꿨다(저장값이 오기 전이면 그 값을 지킨다). @param {string} pId */
  function noteUserSized(pId) {
    if (!appliedExternalStyle) sizedBeforeStyle.add(pId);
  }

  /**
   * 휠·키로 바꾼 크기를 사용자 변경으로 적고, 글자 크기는 저장까지 한다(패널·[ ] 키는 handlePanelSize가 맡는다).
   * 다른 도구의 크기는 화면 동기화(keepEngineToolSize)가 기억한다.
   * @param {string} sizeToolBefore 바꾸기 전 sizeUiToolId()
   * @param {number} widthBefore
   */
  function rememberUserSize(sizeToolBefore, widthBefore) {
    if (engine.tool === 'select' || engine.widthPx === widthBefore || sizeUiToolId() !== sizeToolBefore) return;
    const pId = panelToolIdForDraw(sizeToolBefore);
    noteUserSized(pId);
    if (pId !== 'text') return;
    const size = engineWidthToDrawToolSize('text', engine.widthPx);
    keepToolSize('text', size);
    onStyleChange?.($state.snapshot(localStyle), { kind: 'size', toolId: 'text', size });
  }

  function resize() {
    if (!rootEl || !bakedEl || !activeEl) return;
    const r = rootEl.getBoundingClientRect();
    rootRect = r;
    dpr = window.devicePixelRatio || 1;
    cssW = r.width;
    cssH = r.height;
    viewportW = cssW;
    viewportH = cssH;
    barTick += 1;
    canvasW = devicePixelBox ? Math.max(1, Math.round(devicePixelBox.w)) : Math.max(1, Math.round(cssW * dpr));
    canvasH = devicePixelBox ? Math.max(1, Math.round(devicePixelBox.h)) : Math.max(1, Math.round(cssH * dpr));
    const needBg =
      Boolean(bgCtx) ||
      engine.background !== 'frame' ||
      (Boolean(backgroundImage) && (!glBg || glLost)) ||
      (bgFailed && !zoomLinked);
    for (const c of [needBg ? bgEl : null, bgGlEl, bakedEl, activeEl]) {
      if (!c) continue;
      if (c.width !== canvasW) c.width = canvasW;
      if (c.height !== canvasH) c.height = canvasH;
    }
    activeDirty = null;
    sizeDirty = true;
    if (cssW > 0 && cssH > 0) engine.setViewport({ w: cssW, h: cssH });
    schedule();
  }

  function resetToolbarIdle() {
    if (toolbarIdleTimer !== null) clearTimeout(toolbarIdleTimer);
    toolbarIdleDim = false;
    if (
      !toolbar ||
      toolbarHidden ||
      overToolbar ||
      overPanel ||
      overBoardPicker ||
      overSaveMenu ||
      panelOpen ||
      boardPickerOpen ||
      saveMenuOpen ||
      nearToolbar
    ) {
      return;
    }
    toolbarIdleTimer = setTimeout(() => {
      toolbarIdleTimer = null;
      if (
        !overToolbar &&
        !overPanel &&
        !overBoardPicker &&
        !overSaveMenu &&
        !panelOpen &&
        !boardPickerOpen &&
        !saveMenuOpen &&
        !nearToolbar
      ) {
        toolbarIdleDim = true;
      }
    }, DRAW_TOOLBAR_IDLE_MS);
  }

  /** @param {number} clientX @param {number} clientY */
  function updateToolbarProximity(clientX, clientY) {
    if (!toolbar || toolbarHidden) {
      nearToolbar = false;
      return;
    }
    const rect = toolbarRef?.getBarRect?.() ?? null;
    const next = isNearRect({ x: clientX, y: clientY }, rect, DRAW_TOOLBAR_PROXIMITY_PX);
    if (next !== nearToolbar) {
      nearToolbar = next;
      resetToolbarIdle();
    }
  }

  /** @param {EventTarget | null} target */
  function isUiTarget(target) {
    return (
      typeof Element === 'function' &&
      target instanceof Element &&
      Boolean(target.closest('.ink-draw-ui, .ink-el-panel, .ink-el-minibar, .ink-board-picker, .ink-text-editor-wrap, .ink-text-bar'))
    );
  }

  function leaveCanvasForUi() {
    ringVisible = false;
    if (!engine.gesture) {
      engine.pointerLeave();
    }
  }

  /** @param {ReadonlyArray<import('../ink/inkEngine.js').InkEffect>} effects */
  function emit(effects) {
    for (const fx of effects) onEffect?.(fx);
  }

  /**
   * @param {PointerEvent} ev
   * @param {PointerEvent} [parent]
   * @returns {import('../ink/inkEngine.js').PointerSample}
   */
  function sampleOf(ev, parent = ev) {
    return {
      x: ev.clientX - rootRect.left,
      y: ev.clientY - rootRect.top,
      t: normalizeEventTimestamp(ev.timeStamp),
      button: parent.button,
      buttons: parent.buttons,
      pressure: ev.pressure,
      pointerType: parent.pointerType,
      shiftKey: parent.shiftKey,
      ctrlKey: parent.ctrlKey,
      altKey: parent.altKey,
      metaKey: parent.metaKey,
    };
  }

  /** @param {HTMLElement} node */
  function initRingPos(node) {
    if (hasRingPos) {
      node.style.transform = `translate(${ringX}px, ${ringY}px)`;
    }
  }

  /** @param {PointerEvent | MouseEvent} ev */
  function moveRing(ev) {
    ringX = ev.clientX - rootRect.left;
    ringY = ev.clientY - rootRect.top;
    hasRingPos = true;
    if (!ringEl) return;
    ringEl.style.transform = `translate(${ringX}px, ${ringY}px)`;
  }

  /** @param {number} clientX @param {number} clientY */
  function pickEyedropperAt(clientX, clientY) {
    if (!canEyedropper || canvasW <= 0 || canvasH <= 0) return false;
    const x = clientX - rootRect.left;
    const y = clientY - rootRect.top;
    try {
      const rawImg = /** @type {any} */ (backgroundImage);
      if (engine.background === 'frame' && rawImg?.kind === 'raw-bgra' && rawImg.data instanceof Uint8Array && rawImg.width > 0 && rawImg.height > 0) {
        const docPt = viewToDoc(x, y, engine.view);
        const sx = Math.max(0, Math.min(rawImg.width - 1, Math.floor((docPt.dx / Math.max(1, engine.doc.docSize.w)) * rawImg.width)));
        const sy = Math.max(0, Math.min(rawImg.height - 1, Math.floor((docPt.dy / Math.max(1, engine.doc.docSize.h)) * rawImg.height)));
        const off = (sy * rawImg.width + sx) * 4;
        const d = rawImg.data;
        const hex = rgbToHex([d[off + 2], d[off + 1], d[off]]);
        handlePanelColor(hex, { recordRecent: true });
        eyedropperActive = false;
        onUiEvent?.('eyedropper');
        return true;
      }
      /** @type {Uint8ClampedArray | null} */
      let data = null;
      if (engine.background === 'frame' && backgroundImage) {
        const imgW = /** @type {any} */ (backgroundImage).naturalWidth || /** @type {any} */ (backgroundImage).width || 0;
        const imgH = /** @type {any} */ (backgroundImage).naturalHeight || /** @type {any} */ (backgroundImage).height || 0;
        const ctx1 = imgW > 0 && imgH > 0 ? ensureEye1x() : null;
        if (ctx1) {
          const docPt = viewToDoc(x, y, engine.view);
          const sx = Math.max(0, Math.min(imgW - 1, Math.floor((docPt.dx / Math.max(1, engine.doc.docSize.w)) * imgW)));
          const sy = Math.max(0, Math.min(imgH - 1, Math.floor((docPt.dy / Math.max(1, engine.doc.docSize.h)) * imgH)));
          ctx1.clearRect(0, 0, 1, 1);
          ctx1.drawImage(backgroundImage, sx, sy, 1, 1, 0, 0, 1, 1);
          data = ctx1.getImageData(0, 0, 1, 1).data;
        }
      }
      if (!data) {
        const ctx2d = ensureBgCtx();
        const ctx1 = ensureEye1x();
        if (ctx2d && ctx1 && bgEl) {
          const dprX = cssW > 0 ? canvasW / cssW : dpr;
          const dprY = cssH > 0 ? canvasH / cssH : dpr;
          const px = Math.max(0, Math.min(canvasW - 1, Math.round(x * dprX)));
          const py = Math.max(0, Math.min(canvasH - 1, Math.round(y * dprY)));
          drawBackground(ctx2d, { background: 'frame', image: backgroundImage, view: engine.view, dpr, dprX, dprY, docSize: engine.doc.docSize, canvasW, canvasH });
          ctx1.clearRect(0, 0, 1, 1);
          ctx1.drawImage(bgEl, px, py, 1, 1, 0, 0, 1, 1);
          data = ctx1.getImageData(0, 0, 1, 1).data;
        }
      }
      if (!data) return false;
      const hex = rgbToHex([data[0], data[1], data[2]]);
      handlePanelColor(hex, { recordRecent: true });
      eyedropperActive = false;
      onUiEvent?.('eyedropper');
      return true;
    } catch {
      canEyedropper = false;
      eyedropperActive = false;
      return false;
    }
  }

  /** @param {PointerEvent} ev */
  function handlePointerDown(ev) {
    if (disabled) return;
    if (isUiTarget(ev.target)) return;
    toolbarRef?.clearToolbarTip?.();
    if (boardPickerOpen) {
      boardPickerOpen = false;
      overBoardPicker = false;
    }
    if (saveMenuOpen) {
      saveMenuOpen = false;
      overSaveMenu = false;
    }
    if (rootEl) rootRect = rootEl.getBoundingClientRect();
    if (eyedropperActive) {
      ev.preventDefault();
      if (ev.button === 2) {
        eyedropperActive = false;
      } else if (ev.button === 0) {
        pickEyedropperAt(ev.clientX, ev.clientY);
      }
      resetToolbarIdle();
      return;
    }
    const isStandaloneRight = ev.button === 2 && (ev.buttons & 1) === 0;
    if (activePointerId !== null && ev.pointerId !== activePointerId) {
      // 단독 우클릭, 또는 새 primary 포인터(펜·터치는 누를 때마다 새 id): 남은 포인터는 pointerup을 놓친 것으로 본다.
      // 남은 제스처는 엔진 pointerDown이 마지막 점에서 확정한다. primary가 아닌 둘째 손가락은 무시.
      if (isStandaloneRight || ev.isPrimary) {
        activePointerId = null;
        activeButton = -1;
        pressing = false;
        pendingDeferredRightClick = false;
      } else {
        return;
      }
    }
    const isPenEraser = ev.button === 5 || (ev.pointerType === 'pen' && (ev.buttons & 32) !== 0 && (ev.button === 0 || ev.button === 5));
    const shouldCapture = ev.button === 0 || ev.button === 2 || isPenEraser;
    if (shouldCapture) {
      activePointerId = ev.pointerId;
      activeButton = ev.button;
      try {
        rootEl?.setPointerCapture(ev.pointerId);
      } catch {
        // 포인터가 이미 사라짐
      }
    }
    ev.preventDefault();
    if ((engine.tool === 'pan' || ev.button === 1) && isAwaitingNativeCoverFrame()) {
      return;
    }
    if (ev.button === 2 && zoomLinked && deferRightClickUp && !engine.gesture) {
      pendingDeferredRightClick = true;
      ringVisible = true;
      moveRing(ev);
      schedule();
      return;
    }
    pressing = ev.button === 0 || isPenEraser;
    const sample = sampleOf(ev);
    emit(engine.pointerDown(sample));
    if (!engine.gesture && !pendingDeferredRightClick) {
      activePointerId = null;
      activeButton = -1;
    }
    if (engine.gesture?.kind === 'draw') meter.mark(sample.t, 'down');
    ringVisible = true;
    moveRing(ev);
    schedule();
  }

  /** @param {PointerEvent} ev */
  function handlePointerMove(ev) {
    if (disabled) return;
    if (activePointerId !== null && ev.pointerId !== activePointerId) return;
    if (ev.pointerType === 'mouse' && ev.buttons === 0 && (engine.gesture && engine.gesture.kind !== 'swallow')) {
      const recoveredBtn = engine.gesture.button ?? (activeButton >= 0 ? activeButton : 0);
      activePointerId = null;
      activeButton = -1;
      pressing = false;
      pendingDeferredRightClick = false;
      // 다시 들어온 지점까지 선을 잇지 않고 마지막으로 그린 점에서 확정
      emit(engine.pointerUp({ ...sampleOf(ev), button: recoveredBtn }, { appendLast: false }));
      try {
        if (rootEl?.hasPointerCapture?.(ev.pointerId)) rootEl.releasePointerCapture(ev.pointerId);
      } catch {
        // 캡처가 이미 풀림
      }
      resetToolbarIdle();
      schedule();
      return;
    }
    if (!engine.gesture) updateToolbarProximity(ev.clientX, ev.clientY);
    if (isUiTarget(ev.target) && !engine.gesture) {
      leaveCanvasForUi();
      return;
    }
    const list = typeof ev.getCoalescedEvents === 'function' ? ev.getCoalescedEvents() : [];
    const rawSamples = list.length ? list : [ev];
    const batch = [];
    for (let i = 0; i < rawSamples.length; i++) batch.push(sampleOf(rawSamples[i], ev));
    emit(engine.pointerMoveBatch(batch));
    const lastTs = batch[batch.length - 1].t;
    if (import.meta.env.VITE_SCREEN_INK_PERF === '1' && uiPerf) {
      uiPerf.markInput(lastTs);
    }
    if (engine.gesture?.kind === 'draw') {
      meter.mark(lastTs, 'move');
      schedule();
    }
    moveRing(ev);
    if (!overToolbar && !overPanel && !overBoardPicker && !overSaveMenu && !overTextBar && !eyedropperActive) ringVisible = true;
    if (engine.needsTick()) schedule();
  }

  /** @param {PointerEvent} ev */
  function handlePointerUp(ev) {
    if (disabled) return;
    if (activePointerId !== null && ev.pointerId !== activePointerId) return;
    // 버튼이 달라도 모든 버튼이 떼졌으면(buttons===0) 제스처를 마친다 — 왼·오른쪽을 함께 누르고 오른쪽을 나중에 뗀 경우
    const otherButtonUp = activeButton !== -1 && ev.button !== activeButton && !pendingDeferredRightClick;
    if (otherButtonUp && ev.buttons !== 0) return;
    const upButton = otherButtonUp ? activeButton : ev.button;
    activePointerId = null;
    activeButton = -1;
    pressing = false;
    resetToolbarIdle();
    if (pendingDeferredRightClick && ev.button === 2) {
      pendingDeferredRightClick = false;
      try {
        rootEl?.releasePointerCapture(ev.pointerId);
      } catch {
        // 캡처가 이미 풀림
      }
      if (!isUiTarget(ev.target)) {
        emit(engine.rightClick());
        engine.notify();
      }
      schedule();
      return;
    }
    if (isUiTarget(ev.target) && !engine.gesture) return;
    try {
      rootEl?.releasePointerCapture(ev.pointerId);
    } catch {
      // 캡처가 이미 풀림
    }
    emit(engine.pointerUp({ ...sampleOf(ev), button: upButton }));
    moveRing(ev);
    if (!overToolbar && !overPanel && !overBoardPicker && !overSaveMenu && !overTextBar && !eyedropperActive) ringVisible = true;
    schedule();
  }

  function handlePointerCancel() {
    activePointerId = null;
    activeButton = -1;
    pressing = false;
    pendingDeferredRightClick = false;
    engine.pointerCancel();
    resetToolbarIdle();
    schedule();
  }

  /** @param {PointerEvent} ev */
  function handleLostPointerCapture(ev) {
    if (activePointerId !== ev.pointerId) return;
    activePointerId = null;
    activeButton = -1;
    pressing = false;
    pendingDeferredRightClick = false;
    if (engine.gesture) {
      emit(engine.pointerCaptureLost());
      schedule();
    }
    if (hasRingPos && !overToolbar && !overPanel && !overBoardPicker && !overSaveMenu && !overTextBar && !eyedropperActive) {
      ringVisible = true;
    }
    resetToolbarIdle();
  }

  function handlePointerLeave() {
    engine.pointerLeave();
    nearToolbar = false;
    ringVisible = false;
    resetToolbarIdle();
  }

  /** @param {PointerEvent} ev */
  function handlePointerEnter(ev) {
    if (rootEl) rootRect = rootEl.getBoundingClientRect();
    updateToolbarProximity(ev.clientX, ev.clientY);
    if (isUiTarget(ev.target) && !engine.gesture) {
      leaveCanvasForUi();
      return;
    }
    moveRing(ev);
    if (!eyedropperActive) ringVisible = true;
  }

  /** @param {MouseEvent} ev */
  function handleDblClick(ev) {
    if (isUiTarget(ev.target)) return;
    emit(
      engine.doubleClick({
        x: ev.clientX - rootRect.left,
        y: ev.clientY - rootRect.top,
        t: normalizeEventTimestamp(ev.timeStamp),
        button: 0,
      }),
    );
    schedule();
  }

  /** @param {MouseEvent} ev */
  function handleContextMenu(ev) {
    ev.preventDefault();
  }

  /** @param {WheelEvent} ev */
  function handleWheel(ev) {
    if (disabled) return;
    if (isUiTarget(ev.target)) return;
    ev.preventDefault();
    if (isAwaitingNativeCoverFrame()) return;
    if (rootEl) rootRect = rootEl.getBoundingClientRect();
    moveRing(ev);
    if (!overToolbar && !overPanel && !overBoardPicker && !overSaveMenu && !overTextBar && !eyedropperActive) ringVisible = true;
    const sizeToolBefore = sizeUiToolId();
    const widthBefore = engine.widthPx;
    emit(
      engine.wheel({
        x: ev.clientX - rootRect.left,
        y: ev.clientY - rootRect.top,
        deltaY: ev.deltaY,
        deltaMode: ev.deltaMode,
        // 비표준 wheelDeltaY(Windows 한 칸 = 120): 마우스 휠 칸과 터치패드를 가른다(zoomMotion.wheelNotches)
        wheelDeltaY: /** @type {any} */ (ev).wheelDeltaY,
        t: normalizeEventTimestamp(ev.timeStamp),
        ctrlKey: ev.ctrlKey,
        metaKey: ev.metaKey,
      }),
    );
    rememberUserSize(sizeToolBefore, widthBefore);
    // 확대는 목표 배율만 정해 두고 rAF(tick)가 부드럽게 따라간다 — needsTick이 닿을 때까지 프레임을 잇는다
    schedule();
  }

  /** @param {KeyboardEvent} ev */
  function keyInput(ev) {
    return {
      code: ev.code,
      key: ev.key,
      ctrlKey: ev.ctrlKey,
      altKey: ev.altKey,
      shiftKey: ev.shiftKey,
      metaKey: ev.metaKey,
      isComposing: ev.isComposing,
      keyCode: ev.keyCode,
      repeat: ev.repeat,
      t: normalizeEventTimestamp(ev.timeStamp),
    };
  }

  function toggleToolbarHidden() {
    toolbarHidden = !toolbarHidden;
    onUiEvent?.('toolbarToggle');
    if (toolbarHidden) {
      panelOpen = false;
      boardPickerOpen = false;
      saveMenuOpen = false;
      eyedropperActive = false;
      overToolbar = false;
      overPanel = false;
      overBoardPicker = false;
      overSaveMenu = false;
      rootEl?.focus?.();
      emit([
        {
          type: 'notice',
          text: toolbarToggleKey
            ? t('draw.notice.toolbarHidden', { key: toolbarToggleKey })
            : t('draw.notice.toolbarHiddenNoKey'),
        },
      ]);
    } else {
      // 복원 칩은 누르는 순간 사라져 pointerleave가 오지 않는다 — 칩 호버로 켠 상태를 거둔다(커서 링·유휴 감광 복구)
      overToolbar = false;
      barTick += 1;
      resetToolbarIdle();
    }
  }

  function closeBoardPicker({ restoreFocus = true } = {}) {
    if (!boardPickerOpen) return;
    boardPickerOpen = false;
    overBoardPicker = false;
    if (restoreFocus) {
      if (toolbarHidden) rootEl?.focus?.();
      else toolbarRef?.focusBoardButton?.();
    }
    resetToolbarIdle();
  }

  function closeSaveMenu({ restoreFocus = false } = {}) {
    if (!saveMenuOpen) return;
    saveMenuOpen = false;
    overSaveMenu = false;
    if (restoreFocus) {
      if (toolbarHidden) rootEl?.focus?.();
      else toolbarRef?.focusSaveButton?.();
    }
    resetToolbarIdle();
  }

  /** @param {KeyboardEvent} ev */
  function handleKeyDown(ev) {
    if (disabled || !keyboard) return;
    if (elementSearchFocused || elementMiniTextFocused) return;
    if (
      ev.target instanceof Element &&
      ev.target.closest('.ink-el-panel input, .ink-el-panel select, .ink-el-minibar input')
    ) {
      return;
    }
    if ((ev.isComposing || ev.keyCode === 229) && (ev.code === 'Escape' || ev.key === 'Escape')) return;
    if (toolbar && !ev.isComposing && ev.keyCode !== 229) {
      const esc = ev.code === 'Escape' || ev.key === 'Escape';
      if (elementPanelOpen && esc && !ev.ctrlKey && !ev.altKey && !ev.metaKey && !ev.shiftKey) {
        ev.preventDefault();
        elementPanelOpen = false;
        overElementPanel = false;
        resetToolbarIdle();
        return;
      }
      if (saveMenuOpen && esc && !ev.ctrlKey && !ev.altKey && !ev.metaKey && !ev.shiftKey) {
        ev.preventDefault();
        closeSaveMenu({ restoreFocus: true });
        return;
      }
      if (saveMenuOpen && ev.code === 'Tab') {
        return;
      }
      if (boardPickerOpen && esc && !ev.ctrlKey && !ev.altKey && !ev.metaKey && !ev.shiftKey) {
        ev.preventDefault();
        closeBoardPicker({ restoreFocus: true });
        return;
      }
      if (boardPickerOpen && ev.code === 'Tab') {
        return;
      }
      if (eyedropperActive && esc && !ev.ctrlKey && !ev.altKey && !ev.metaKey && !ev.shiftKey) {
        ev.preventDefault();
        eyedropperActive = false;
        resetToolbarIdle();
        return;
      }
      if (panelOpen && esc && !ev.ctrlKey && !ev.altKey && !ev.metaKey && !ev.shiftKey) {
        ev.preventDefault();
        panelOpen = false;
        overPanel = false;
        resetToolbarIdle();
        return;
      }
      if (!engine.editing && !engine.gesture && isDrawToolbarToggleKey(ev, engine.keymap, engine.platform)) {
        ev.preventDefault();
        toggleToolbarHidden();
        return;
      }
      if (!engine.editing && !engine.gesture && !boardPickerOpen && !saveMenuOpen) {
        const bracket = matchDrawSizeBracketKey(ev, engine.keymap, engine.platform);
        if (bracket) {
          ev.preventDefault();
          const pId = panelToolIdForDraw(sizeUiToolId());
          const spec = getToolSizeSpec(pId);
          const cur = savedToolSize(pId) ?? engineWidthToDrawToolSize(pId, engine.widthPx);
          handlePanelSize(stepSize(cur, bracket.dir, spec, { large: bracket.large }));
          resetToolbarIdle();
          return;
        }
      }
    }
    // W·K·되돌리기로 바탕 갈래가 바뀔 수 있으니, 바꾸기 전 갈래의 지금 크기를 먼저 기억해 둔다
    keepEngineToolSize();
    const sizeToolBefore = sizeUiToolId();
    const widthBefore = engine.widthPx;
    const r = engine.keyDown(keyInput(ev));
    rememberUserSize(sizeToolBefore, widthBefore);
    followSizeDomain();
    if (r.handled || ev.code === 'Tab') ev.preventDefault();
    /** @type {import('../ink/inkEngine.js').InkEffect[]} */
    const forward = [];
    for (const fx of r.effects) {
      if (fx.type === 'toggleStyle') {
        if (toolbar) handleStyleToggle();
      } else if (fx.type === 'toggleBoardPicker') {
        if (toolbar) handleBoardPickerToggle();
      } else if (fx.type === 'toggleToolbar') {
        if (toolbar) toggleToolbarHidden();
      } else if (fx.type === 'toggleElements') {
        handleElementsToggle();
      } else if (fx.type === 'toolChanged') {
        applySavedToolSize();
        engine.notify();
      } else {
        forward.push(fx);
      }
    }
    emit(forward);
    resetToolbarIdle();
    schedule();
  }

  /** @param {KeyboardEvent} ev */
  function handleKeyUp(ev) {
    if (!keyboard) return;
    const r = engine.keyUp(keyInput(ev));
    if (r.handled) ev.preventDefault();
    schedule();
  }

  function handleBlur() {
    // 창을 떠나면 누르고 있던 Tab·수정 키와 미완결 드래그/텍스트 편집을 안전하게 정리한다(DZ-17)
    activePointerId = null;
    activeButton = -1;
    pressing = false;
    eyedropperActive = false;
    pendingDeferredRightClick = false;
    for (const code of ['Tab', 'ShiftLeft', 'ControlLeft', 'AltLeft', 'MetaLeft', 'Space']) {
      engine.keyUp({ code, shiftKey: false, ctrlKey: false, altKey: false, metaKey: false });
    }
    let changed = false;
    if (engine.editing) {
      changed = engine.commitText() || changed;
    }
    if (engine.gesture) {
      engine.pointerCancel();
      changed = true;
    }
    if (changed) engine.notify();
    schedule();
  }

  // ── 도구 막대 · 색·굵기 패널 동작 ──

  function handleElementsToggle() {
    elementPanelOpen = !elementPanelOpen;
    if (elementPanelOpen) {
      panelOpen = false;
      overPanel = false;
      boardPickerOpen = false;
      overBoardPicker = false;
      saveMenuOpen = false;
      overSaveMenu = false;
      eyedropperActive = false;
      engine.setTool('select');
      applySavedToolSize();
      engine.notify();
      barTick += 1;
    } else {
      overElementPanel = false;
    }
    resetToolbarIdle();
  }

  /** @param {any} spec @param {{ x: number, y: number }} docPoint */
  function placeElementInDraw(spec, docPoint) {
    let finalSpec = spec;
    if (spec?.recolorable && bgState !== 'frame') {
      const smart = pickSmartInkColor({
        background: bgState,
        tool: 'pen',
        drawColor: engine.color,
        autoInkColor: autoInkColorState,
      });
      finalSpec = { ...spec, color: smart.color };
    }
    engine.placeElement(finalSpec, { docPoint });
    if (client) {
      trackUi(client, 'element_placed', {
        pack_kind: spec?.assetKind === 'parametric' ? 'parametric' : (spec?.sourceId || 'pack'),
        mode: engine.doc.mode,
      });
    }
    if (spec?.requiresUserAttribution) {
      const info = collectDocumentAttributions(engine.items);
      if (info.count > 0) {
        onEffect?.({ type: 'notice', text: t('elements.ccby.islandNotice', { n: info.count }) });
      }
    }
    resetToolbarIdle();
  }

  /** @param {any} spec */
  function handleDrawElementPlace(spec) {
    const c = viewToDoc((cssW || viewportW || 1280) / 2, (cssH || viewportH || 720) / 2, engine.view);
    placeElementInDraw(spec, { x: c.dx, y: c.dy });
  }

  /** @param {any} spec @param {PointerEvent} ev */
  function handleDrawElementDragStart(spec, ev) {
    if (typeof window === 'undefined') return;
    elementDragCleanup?.();
    let done = false;
    const cleanup = () => {
      if (done) return;
      done = true;
      window.removeEventListener('pointerup', onUp, true);
      window.removeEventListener('pointercancel', cleanup, true);
      if (elementDragCleanup === cleanup) elementDragCleanup = null;
    };
    /** @param {PointerEvent} up */
    const onUp = (up) => {
      cleanup();
      const el = up.target instanceof Element ? up.target : null;
      if (el?.closest('.ink-el-panel')) return;
      const sx = up.clientX - rootRect.left;
      const sy = up.clientY - rootRect.top;
      const d = viewToDoc(sx, sy, engine.view);
      placeElementInDraw(spec, { x: d.dx, y: d.dy });
    };
    void ev;
    elementDragCleanup = cleanup;
    window.addEventListener('pointerup', onUp, true);
    window.addEventListener('pointercancel', cleanup, true);
  }

  /** @param {'none' | 'number' | 'check'} mode @param {{ resetCounter?: number }} [opts] */
  function handleDrawSetStampMode(mode, opts = {}) {
    if (typeof opts?.resetCounter === 'number') {
      engine.resetStampCounter(opts.resetCounter);
    }
    engine.setStampConfig({ mode });
    resetToolbarIdle();
  }

  /** @param {any} toolItem */
  function handleToolbarTool(toolItem) {
    if (toolItem.id === 'element') {
      handleElementsToggle();
      return;
    }
    eyedropperActive = false;
    saveMenuOpen = false;
    overSaveMenu = false;
    elementPanelOpen = false;
    overElementPanel = false;
    if (toolItem.kind === 'shape' && toolItem.shape) {
      if (engine.tool === 'pen' && engine.shapeTool === toolItem.shape) {
        engine.setShapeTool(null);
      } else {
        engine.setShapeTool(toolItem.shape);
      }
    } else if (toolItem.tool) {
      engine.setTool(toolItem.tool);
    }
    applySavedToolSize();
    engine.notify();
    emit(engine.takeEffects());
    schedule();
    resetToolbarIdle();
  }

  function handleStyleToggle() {
    panelOpen = !panelOpen;
    if (panelOpen) {
      onUiEvent?.('stylePanel');
      boardPickerOpen = false;
      overBoardPicker = false;
      saveMenuOpen = false;
      overSaveMenu = false;
      barTick += 1;
    } else {
      eyedropperActive = false;
      overPanel = false;
    }
    resetToolbarIdle();
  }

  function handleBoardPickerToggle() {
    if (boardPickerOpen) {
      closeBoardPicker({ restoreFocus: true });
      return;
    }
    // 상호 배타 매트릭스: 스포이트·색패널·저장 메뉴를 닫고 피커를 연다(툴바 숨김 상태에서도 단독 오픈).
    eyedropperActive = false;
    panelOpen = false;
    overPanel = false;
    saveMenuOpen = false;
    overSaveMenu = false;
    boardPickerOpen = true;
    onUiEvent?.('boardPicker');
    barTick += 1;
    resetToolbarIdle();
  }

  function handleSaveMenuToggle() {
    if (saveMenuOpen) {
      closeSaveMenu({ restoreFocus: false });
      return;
    }
    eyedropperActive = false;
    panelOpen = false;
    overPanel = false;
    boardPickerOpen = false;
    overBoardPicker = false;
    saveMenuOpen = true;
    barTick += 1;
    resetToolbarIdle();
  }

  /**
   * @param {string} codeOrHex
   * @param {{ recordRecent?: boolean }} [opts]
   */
  function handlePanelColor(codeOrHex, { recordRecent = false } = {}) {
    const norm = normalizeColorValue(codeOrHex);
    if (!norm) return;
    engine.setColor(norm);
    engine.notify();
    const uiId = activeDrawToolId(engine.tool, engine.shapeTool);
    const pId = panelToolIdForDraw(uiId);
    const key = pId === 'eraser' ? 'pen' : pId;
    const prev = localStyle.tools[key] ?? { size: getToolSizeSpec(key).defaultVal };
    const recentColors =
      recordRecent || norm.startsWith('#') ? pushRecentColor(localStyle.recentColors, norm) : localStyle.recentColors;
    // 칠판 위에서 고른 색은 화면 주석 저장색(tools[].color / lastColor)을 덮어쓰지 않고 세션 상태만 갱신한다.
    const onBoard = engine.background !== 'frame';
    const nextStyle = onBoard
      ? { ...localStyle, recentColors }
      : {
          ...localStyle,
          lastColor: norm,
          recentColors,
          tools: { ...localStyle.tools, [key]: { ...prev, color: norm } },
        };
    localStyle = nextStyle;
    onStyleChange?.(nextStyle, { kind: 'color', toolId: uiId, color: norm });
    schedule();
    resetToolbarIdle();
  }

  /** @param {number} val */
  function handlePanelSize(val) {
    const uiId = sizeUiToolId();
    const pId = panelToolIdForDraw(uiId);
    const clamped = clampToolSize(val, getToolSizeSpec(pId));
    engine.setWidth(drawToolSizeToEngineWidth(pId, clamped));
    engine.notify();
    keepToolSize(pId, clamped);
    noteUserSized(pId);
    onStyleChange?.($state.snapshot(localStyle), { kind: 'size', toolId: uiId, size: clamped });
    schedule();
    resetToolbarIdle();
  }

  function handleEyedropperToggle() {
    if (!canEyedropper) return;
    if (!eyedropperActive && !verifyEyedropperReadable()) return;
    eyedropperActive = !eyedropperActive;
    resetToolbarIdle();
  }

  /** @param {string} nextBg @param {boolean} [viaKeyboard] */
  function handleBoardToggle(nextBg, viaKeyboard = false) {
    eyedropperActive = false;
    closeBoardPicker({ restoreFocus: viaKeyboard });
    keepEngineToolSize();
    engine.setBackground(nextBg);
    followSizeDomain();
    emit(engine.takeEffects());
    schedule();
    resetToolbarIdle();
  }

  function handleBoardPrevPage() {
    if (engine.prevBoardPage()) {
      engine.notify();
      emit(engine.takeEffects());
      schedule();
    }
    resetToolbarIdle();
  }

  function handleBoardNextPage() {
    if (engine.doc.activePage < engine.doc.pages.length - 1 && engine.gotoPage(engine.doc.activePage + 1)) {
      engine.notify();
      emit(engine.takeEffects());
      schedule();
    }
    resetToolbarIdle();
  }

  function handleBoardNewPage() {
    engine.addPage();
    engine.notify();
    emit(engine.takeEffects());
    schedule();
    resetToolbarIdle();
  }

  function handleToolbarUndo() {
    onUiEvent?.('undo');
    emit(engine.runAction('d-undo'));
    engine.notify();
    schedule();
    resetToolbarIdle();
  }

  function handleToolbarRedo() {
    onUiEvent?.('redo');
    emit(engine.runAction('d-redo'));
    engine.notify();
    schedule();
    resetToolbarIdle();
  }

  function handleToolbarClear() {
    onUiEvent?.('clear');
    emit(engine.runAction('d-clear'));
    engine.notify();
    schedule();
    resetToolbarIdle();
  }

  function handleToolbarClose() {
    panelOpen = false;
    overPanel = false;
    boardPickerOpen = false;
    overBoardPicker = false;
    saveMenuOpen = false;
    overSaveMenu = false;
    elementPanelOpen = false;
    overElementPanel = false;
    eyedropperActive = false;
    emit([{ type: 'exit', reason: 'esc' }]);
  }

  export function openElementsPanel() {
    elementPanelOpen = true;
    panelOpen = false;
    overPanel = false;
    boardPickerOpen = false;
    overBoardPicker = false;
    saveMenuOpen = false;
    overSaveMenu = false;
    eyedropperActive = false;
    engine.setTool('select');
    applySavedToolSize();
    engine.notify();
    barTick += 1;
    resetToolbarIdle();
  }

  /**
   * M5 펜 지연 요약을 내보내고 비운다(그리기를 끝내기 직전 DrawOverlay가 부른다 → drawPenMetrics).
   * @returns {import('../ink/penMetrics.js').PenLatencyDetail}
   */
  export function flushPenMetrics() {
    meter.discardPending();
    const s = meter.detail();
    meter.reset();
    if (s.n) onPenMetrics?.(s);
    return s;
  }

  /** 지금까지의 펜 지연 요약(비우지 않음). */
  export function getPenMetrics() {
    return meter.summary();
  }

  /** 세 층을 모두 다시 그린다. */
  export function redraw() {
    sizeDirty = true;
    schedule();
  }

  onMount(() => {
    if (!bakedEl || !activeEl || !rootEl) return;
    const layers = [bgEl, bakedEl, activeEl].filter(Boolean);
    bakedCtx = bakedEl.getContext('2d', { alpha: true });
    activeCtx = activeEl.getContext('2d', { alpha: true, desynchronized });
    const measureCtx = createCanvas(1, 1).getContext('2d');
    if (measureCtx) engine.measureText = createCanvasTextMeasurer(measureCtx);
    domDirty = false;
    const unsubscribe = engine.subscribe(() => {
      if (engine.editing !== editing) {
        domDirty = false;
        syncDom();
      } else {
        domDirty = true;
      }
      schedule();
    });
    const unsubAssets = defaultElementAssetCache.subscribe(() => {
      if (engine.items.some((it) => it.kind === 'element' && it.assetKind !== 'parametric')) {
        drawn.doc = -1;
        drawn.active = -1;
        schedule();
      }
    });
    syncDom();
    const root = rootEl;
    root.addEventListener('wheel', handleWheel, { passive: false });
    const ro =
      typeof ResizeObserver === 'function'
        ? new ResizeObserver((entries) => {
            const dp = entries[0]?.devicePixelContentBoxSize?.[0];
            devicePixelBox = dp && dp.inlineSize > 0 && dp.blockSize > 0 ? { w: dp.inlineSize, h: dp.blockSize } : null;
            resize();
          })
        : null;
    if (ro) {
      try {
        ro.observe(root, { box: 'device-pixel-content-box' });
      } catch {
        ro.observe(root);
      }
    }
    /** @type {MediaQueryList | null} */
    let dprQuery = null;
    const onDpr = () => {
      resize();
      watchDpr();
    };
    const watchDpr = () => {
      dprQuery?.removeEventListener('change', onDpr);
      dprQuery = typeof matchMedia === 'function' ? matchMedia(`(resolution: ${window.devicePixelRatio || 1}dppx)`) : null;
      dprQuery?.addEventListener('change', onDpr);
    };
    watchDpr();
    resize();
    resetToolbarIdle();
    let perfDisposed = false;
    if (import.meta.env.VITE_SCREEN_INK_PERF === '1') {
      void import('../perf/uiPerf.js').then(({ createUiPerfReporter }) => {
        if (perfDisposed) return;
        uiPerf = createUiPerfReporter({ scope: 'draw', log: (_lvl, msg) => onPerfLog?.(msg) });
      });
    }
    return () => {
      perfDisposed = true;
      if (import.meta.env.VITE_SCREEN_INK_PERF === '1' && uiPerf) {
        uiPerf.dispose();
        uiPerf = null;
      }
      unsubscribe();
      unsubAssets();
      elementDragCleanup?.();
      elementDragCleanup = null;
      root.removeEventListener('wheel', handleWheel);
      ro?.disconnect();
      dprQuery?.removeEventListener('change', onDpr);
      if (toolbarIdleTimer !== null) {
        clearTimeout(toolbarIdleTimer);
        toolbarIdleTimer = null;
      }
      if (raf) cancelAnimationFrame(raf);
      raf = 0;
      flushPenMetrics();
      if (glEntry) {
        releasePooledWebglBg(glEntry);
        glEntry = null;
      } else {
        glBg?.destroy();
      }
      glBg = null;
      bgGlEl = null;
      glActive = false;
      if (bgGlHostEl) bgGlHostEl.dataset.active = 'false';
      for (const layer of layers) {
        if (!layer) continue;
        layer.width = 0;
        layer.height = 0;
      }
      if (eye1xCanvas) {
        eye1xCanvas.width = 0;
        eye1xCanvas.height = 0;
        eye1xCanvas = null;
        eye1xCtx = null;
      }
      if (mosaicScratch) {
        mosaicScratch.width = 0;
        mosaicScratch.height = 0;
        mosaicScratch = null;
      }
      if (tailBackupCanvas) {
        tailBackupCanvas.width = 0;
        tailBackupCanvas.height = 0;
        tailBackupCanvas = null;
      }
      incActiveState = null;
      drawn.image = null;
      bgCtx = bakedCtx = activeCtx = null;
      surfaceCache.dispose();
    };
  });

  $effect(() => {
    if (disabled) {
      activePointerId = null;
      activeButton = -1;
      pressing = false;
      ringVisible = false;
      saveMenuOpen = false;
      overSaveMenu = false;
    }
  });

  $effect(() => {
    const img = backgroundImage;
    untrack(() => {
      if (img && bakedCtx && activeCtx && canvasW > 0) {
        if (raf) {
          cancelAnimationFrame(raf);
          raf = 0;
        }
        paint();
        if (engine.needsTick()) schedule();
        return;
      }
      schedule();
    });
  });

  $effect(() => {
    if (readyToPaint || bgFailed) schedule();
  });

  $effect(() => {
    const next = styleState;
    if (next && next !== appliedExternalStyle) untrack(() => adoptStyleState(next));
  });

  /**
   * 바깥 스타일(저장값)을 받는다. 그 뒤로는 지금 쓰는 굵기를 지키지만, 처음 한 번은 저장값이 늦게 와도
   * 그 사이 기본값으로 정해진 크기가 저장값을 덮지 않게 한다(사용자가 직접 바꾼 크기만 앞선다).
   * 펜 굵기는 draw.width가 기준이라 전처럼 지금 굵기를 지킨다.
   * @param {import('../models/inkSize.js').AnnotateStyleState} next
   */
  function adoptStyleState(next) {
    const first = !appliedExternalStyle;
    const before = localStyle;
    appliedExternalStyle = next;
    localStyle = next;
    if (!first) {
      keepEngineToolSize();
      return;
    }
    const pId = panelToolIdForDraw(sizeUiToolId());
    for (const id of Object.keys(boardSizes)) {
      if (id !== 'pen' && !sizedBeforeStyle.has(id)) delete boardSizes[id];
    }
    for (const id of sizedBeforeStyle) {
      const size = before.tools[id]?.size;
      if (id !== pId && typeof size === 'number' && !isBoardOnlySize(id)) keepToolSize(id, size);
    }
    const keepCurrent = pId === 'pen' || sizedBeforeStyle.has(pId);
    sizedBeforeStyle.clear();
    if (keepCurrent) {
      keepEngineToolSize();
    } else {
      applySavedToolSize();
      engine.notify();
    }
  }

  let activeFont = $derived(typeof fontFamily === 'string' && fontFamily.trim() ? fontFamily : DEFAULT_FONT_FAMILY);
  let activeWeight = $derived(normalizeFontWeight(fontWeight));

  $effect(() => {
    if (panelOpen && panelToolId === 'text') {
      onRequestSystemFonts?.();
    }
  });

  $effect(() => {
    const fam = activeFont;
    const w = activeWeight;
    untrack(() => {
      const cur = engine.editing;
      if (!cur) return;
      if (cur.fontFamily !== fam || /** @type {any} */ (cur).fontWeight !== w) {
        engine.editing = /** @type {any} */ ({ ...cur, fontFamily: fam, fontWeight: w });
        engine.revs.active++;
        engine.notify();
      }
    });
  });

  // 진입 순간 커서 자리 및 도구 전환 후 고리 재마운트 때 (0,0) 번쩍임 방지
  $effect(() => {
    if (initialCursor && !hasRingPos) {
      ringX = initialCursor.x;
      ringY = initialCursor.y;
      hasRingPos = true;
      const barRect = toolbar && !toolbarHidden ? toolbarRef?.getBarRect?.() : null;
      const onBar = Boolean(
        barRect &&
          barRect.width > 0 &&
          initialCursor.x >= barRect.left - rootRect.left &&
          initialCursor.x <= barRect.right - rootRect.left &&
          initialCursor.y >= barRect.top - rootRect.top &&
          initialCursor.y <= barRect.bottom - rootRect.top,
      );
      if (onBar) {
        overToolbar = true;
        ringVisible = false;
      } else {
        ringVisible = true;
      }
    }
    if (ringEl && hasRingPos) {
      ringEl.style.transform = `translate(${ringX}px, ${ringY}px)`;
    }
  });

  let ring = $derived(
    computeCursorRing({
      tool: toolState,
      color: colorCode,
      widthPx,
      background: bgState,
      eraserCss,
      minimalSafeOnly: !autoInkColorState,
    }),
  );
  let ringAllowed = $derived(
    Boolean(cursorRing && ring && !overToolbar && !overPanel && !overBoardPicker && !overSaveMenu && !overTextBar && !overElementPanel && !overElementBar && !eyedropperActive && !hoverCursor),
  );
  let activeRingCursor = $derived(ringAllowed ? ringCursor(ring) : null);
  let showDomRing = $derived(Boolean(activeRingCursor?.dom && ringVisible && hasRingPos));

  let activeUiTool = $derived(activeDrawToolId(toolState, shapeToolState));
  let toolbarActiveTool = $derived(elementPanelOpen || activeUiTool === 'select' ? 'element' : activeUiTool);
  let panelToolId = $derived(
    panelToolIdForDraw(toolState === 'pan' ? activeDrawToolId(prevToolState, shapeToolState) : activeUiTool),
  );
  let panelSpec = $derived(getToolSizeSpec(panelToolId));
  let activeToolSize = $derived(engineWidthToDrawToolSize(panelToolId, widthPx));
  let toolbarColor = $derived(editing ? editing.color : selectedText ? selectedText.color : colorCode);
  let toolbarSize = $derived(
    panelToolId === 'text' && (editing || selectedText)
      ? Math.max(8, Math.round((editing ? editing.fontSize : selectedText.fontSize) * viewState.s))
      : activeToolSize,
  );
  let displayFont = $derived(
    editing?.fontFamily || selectedText?.fontFamily || activeFont,
  );
  let displayWeight = $derived(
    normalizeFontWeight(
      /** @type {any} */ (editing)?.fontWeight ?? /** @type {any} */ (selectedText)?.fontWeight ?? activeWeight,
    ),
  );
  let textBarAvoidRects = $derived.by(() => {
    void barTick;
    void toolbarHidden;
    if (!toolbar || toolbarHidden) return [];
    const rect = toolbarRef?.getBarRect?.();
    if (!rect || rect.width <= 0) return [];
    return [{ left: rect.left - rootRect.left, top: rect.top - rootRect.top, width: rect.width, height: rect.height }];
  });
  let toolbarDrawing = $derived(
    pressing && (toolState === 'pen' || toolState === 'marker' || toolState === 'eraser'),
  );
  let toolbarVis = $derived(
    resolveDrawToolbarVisibility({
      hidden: toolbarHidden,
      drawing: toolbarDrawing,
      idleDim: toolbarIdleDim,
      hovering: overToolbar || overPanel || overBoardPicker || overSaveMenu || overTextBar || overElementPanel || overElementBar,
      panelOpen: panelOpen || boardPickerOpen || saveMenuOpen || elementPanelOpen,
      nearToolbar,
    }),
  );
  let boardPickerMaxH = $derived.by(() => {
    void barTick;
    void boardPickerOpen;
    const vh = viewportH || 720;
    const topReserve = vh < 620 ? 58 : 72;
    const rect = toolbarHidden ? null : toolbarRef?.getBarRect?.();
    const bottomEdge = rect && rect.width > 0 ? rect.top - rootRect.top - 10 : vh - 24;
    return Math.min(560, Math.max(180, Math.floor(bottomEdge - topReserve)));
  });
  let boardPickerPos = $derived.by(() => {
    void barTick;
    void boardPickerOpen;
    const vw = viewportW || 1280;
    const vh = viewportH || 720;
    const rect = toolbarHidden ? null : toolbarRef?.getBarRect?.();
    const barRect =
      rect && rect.width > 0
        ? { left: rect.left - rootRect.left, top: rect.top - rootRect.top, width: rect.width, height: rect.height }
        : null;
    const anchor = typeof boardAnchorX === 'number' ? boardAnchorX - rootRect.left : null;
    const topReserve = vh < 620 ? 58 : 72;
    const pw = Math.min(boardPickerW || 468, Math.max(240, vw - 16));
    const ph = Math.min(boardPickerH || 320, boardPickerMaxH);
    return placeBoardPickerPanel(
      barRect,
      { w: pw, h: ph },
      { w: vw, h: vh },
      anchor,
      {
        toolbarHidden,
        avoidRects: [{ left: 0, top: 0, width: vw, height: topReserve }],
      },
    );
  });
  let panelPos = $derived.by(() => {
    void barTick;
    void panelOpen;
    const vw = viewportW || 1280;
    const vh = viewportH || 720;
    const rect = toolbarRef?.getBarRect?.();
    const barRect = rect && rect.width > 0
      ? { left: rect.left - rootRect.left, top: rect.top - rootRect.top, width: rect.width, height: rect.height }
      : { left: Math.max(8, (vw - 440) / 2), top: Math.max(8, vh - 60), width: 440, height: 42 };
    const anchor = typeof styleAnchorX === 'number' ? styleAnchorX - rootRect.left : null;
    return placeDrawColorPanel(
      barRect,
      { w: panelW || 284, h: panelH || 216 },
      { w: vw, h: vh },
      anchor,
    );
  });
  let saveMenuPos = $derived.by(() => {
    void barTick;
    void saveMenuOpen;
    const vw = viewportW || 1280;
    const vh = viewportH || 720;
    const rect = toolbarRef?.getBarRect?.();
    const barRect = rect && rect.width > 0
      ? { left: rect.left - rootRect.left, top: rect.top - rootRect.top, width: rect.width, height: rect.height }
      : { left: Math.max(8, (vw - 440) / 2), top: Math.max(8, vh - 60), width: 440, height: 42 };
    const anchor = typeof saveAnchorX === 'number' && rect && rect.width > 0 ? saveAnchorX - rect.left : null;
    const topIsland = computeTopIslandRect({ left: 0, top: 0, w: vw, h: vh }, null);
    return placeSaveMenu(
      { x: barRect.left, y: barRect.top, side: 'below' },
      { w: barRect.width, h: barRect.height },
      { w: saveMenuW || 212, h: saveMenuH || 96 },
      { w: vw, h: vh },
      anchor,
      { avoidRects: topIsland ? [topIsland] : [] },
    );
  });
</script>

<svelte:window onkeydown={handleKeyDown} onkeyup={handleKeyUp} onblur={handleBlur} />

<div
  bind:this={rootEl}
  class="ink-draw {className}"
  tabindex="-1"
  data-board={bgState !== 'frame' ? 'true' : undefined}
  data-board-tone={bgState === 'frame' ? 'frame' : isLightBoard(bgState) ? 'light' : 'dark'}
  data-tool={toolState}
  data-shape={shapeToolState ?? undefined}
  data-hover-cursor={hoverCursor ?? undefined}
  data-eyedropper={eyedropperActive ? 'true' : undefined}
  data-pressing={pressing ? 'true' : undefined}
  style:cursor={activeRingCursor?.css ?? undefined}
  role="application"
  aria-label={t('draw.canvas.label')}
  onpointerdown={handlePointerDown}
  onpointermove={handlePointerMove}
  onpointerup={handlePointerUp}
  onpointercancel={handlePointerCancel}
  onlostpointercapture={handleLostPointerCapture}
  onpointerleave={handlePointerLeave}
  onpointerenter={handlePointerEnter}
  ondblclick={handleDblClick}
  oncontextmenu={handleContextMenu}
>
  <canvas bind:this={bgEl} class="ink-draw-layer ink-draw-bg"></canvas>
  <div bind:this={bgGlHostEl} class="ink-draw-layer ink-draw-bg-gl" data-active={glActive ? 'true' : 'false'} aria-hidden="true"></div>
  <canvas bind:this={bakedEl} class="ink-draw-layer ink-draw-baked"></canvas>
  <canvas bind:this={activeEl} class="ink-draw-layer ink-draw-active"></canvas>

  <TextOverlayControl
    {engine}
    {editing}
    {selectedText}
    {selectionBox}
    view={viewState}
    viewport={{ w: viewportW, h: viewportH }}
    background={bgState}
    autoInkColor={autoInkColorState}
    {activeFont}
    {activeWeight}
    platform={platformState}
    {gestureKind}
    {resizingFontPx}
    hideBar={eyedropperActive || boardPickerOpen || saveMenuOpen}
    focusDetail="draw-text"
    ariaLabel={t('draw.canvas.textLabel')}
    avoidRects={textBarAvoidRects}
    onInteracting={(v) => {
      overTextBar = v;
      if (v) leaveCanvasForUi();
      resetToolbarIdle();
    }}
  />

  {#if selectedElement && !editing && !eyedropperActive && !boardPickerOpen && !saveMenuOpen}
    <ElementMiniBar
      {engine}
      item={selectedElement}
      {selectionBox}
      view={viewState}
      viewport={{ w: viewportW, h: viewportH }}
      background={bgState}
      autoInkColor={autoInkColorState}
      attribution={selectedElement.attribution ?? null}
      onTextFocusChange={(f) => (elementMiniTextFocused = f)}
      onHover={(v) => {
        overElementBar = v;
        if (v) leaveCanvasForUi();
        resetToolbarIdle();
      }}
      onCopyAttribution={() => onEffect?.({ type: 'notice', text: t('elements.ccby.copied') })}
    />
  {/if}

  {#if showDomRing && ring}
    <div
      bind:this={ringEl}
      use:initRingPos
      class="ink-draw-ring"
      data-kind={ring.kind}
      data-eraser={ring.kind === 'eraser' ? 'true' : undefined}
      data-dashed={ring.dashed ? 'true' : undefined}
      data-visible={ringVisible ? 'true' : undefined}
      style:width={`${ring.diameter}px`}
      style:height={`${ring.diameter}px`}
      style:margin-left={`${-ring.diameter / 2}px`}
      style:margin-top={`${-ring.diameter / 2}px`}
      style:border-color={ring.color}
    >
      {#if ring.dot > 0}
        <span
          class="ink-draw-ring-dot"
          style:width={`${ring.dot}px`}
          style:height={`${ring.dot}px`}
          style:background={ring.color}
          style:opacity={ring.dotOpacity}
        ></span>
      {/if}
    </div>
  {/if}

  {#if toolbar}
    {#if toolbarVis.visible}
      <DrawToolbar
        bind:this={toolbarRef}
        activeTool={toolbarActiveTool}
        color={toolbarColor}
        sizeValue={toolbarSize}
        sizeUnit={panelSpec.unit}
        background={bgState}
        autoInkColor={autoInkColorState}
        mode={engine.doc.mode}
        {zoomLinked}
        {canUndo}
        {canRedo}
        {hasItems}
        {panelOpen}
        {boardPickerOpen}
        {saveMenuOpen}
        dimmed={toolbarVis.dimmed}
        interactive={toolbarVis.interactive}
        platform={platformState}
        combos={shortcutsMap}
        onTool={handleToolbarTool}
        onStyleToggle={handleStyleToggle}
        onUndo={handleToolbarUndo}
        onRedo={handleToolbarRedo}
        onBoardToggle={handleBoardToggle}
        onBoardPickerToggle={handleBoardPickerToggle}
        onSaveToggle={handleSaveMenuToggle}
        onClear={handleToolbarClear}
        onClose={handleToolbarClose}
        onHover={(v) => {
          overToolbar = v;
          if (v) leaveCanvasForUi();
          resetToolbarIdle();
        }}
        onStyleAnchorChange={(cx) => (styleAnchorX = cx)}
        onBoardAnchorChange={(cx) => (boardAnchorX = cx)}
        onSaveAnchorChange={(cx) => (saveAnchorX = cx)}
      />

      {#if saveMenuOpen}
        <div
          class="ink-draw-panel-wrap ink-draw-ui"
          role="presentation"
          onpointerenter={() => leaveCanvasForUi()}
          onpointerdown={(e) => e.stopPropagation()}
          onpointermove={(e) => {
            leaveCanvasForUi();
            e.stopPropagation();
          }}
          onpointerup={(e) => e.stopPropagation()}
          ondblclick={(e) => e.stopPropagation()}
          onwheel={(e) => e.stopPropagation()}
        >
          <SaveMenu
            x={saveMenuPos.x}
            y={saveMenuPos.y}
            side={saveMenuPos.side}
            arrowX={saveMenuPos.arrowX}
            designated={saveHints.designated}
            designatedTitle={saveHints.designatedTitle}
            recent={saveHints.recent}
            recentTitle={saveHints.recentTitle}
            bind:boxWidth={saveMenuW}
            bind:boxHeight={saveMenuH}
            onSaveDesignated={() => {
              closeSaveMenu();
              onEffect?.({ type: 'save' });
            }}
            onSaveAs={() => {
              closeSaveMenu();
              onEffect?.({ type: 'saveAs' });
            }}
            onClose={() => closeSaveMenu({ restoreFocus: true })}
            onHover={(v) => {
              overSaveMenu = v;
              if (v) leaveCanvasForUi();
              resetToolbarIdle();
            }}
          />
        </div>
      {/if}

      {#if panelOpen}
        <div
          class="ink-draw-panel-wrap ink-draw-ui"
          role="presentation"
          onpointerenter={() => leaveCanvasForUi()}
          onpointerdown={(e) => e.stopPropagation()}
          onpointermove={(e) => {
            leaveCanvasForUi();
            e.stopPropagation();
          }}
          onpointerup={(e) => e.stopPropagation()}
          ondblclick={(e) => e.stopPropagation()}
          onwheel={(e) => e.stopPropagation()}
        >
          <ColorWidthPanel
            toolId={panelToolId}
            color={toolbarColor}
            size={toolbarSize}
            recentColors={localStyle.recentColors}
            font={displayFont}
            fontWeight={displayWeight}
            {recentFonts}
            {systemFonts}
            {eyedropperActive}
            showEyedropper={canEyedropper}
            displayScale={engine.doc.scale || 1}
            zoomScale={viewState.s}
            x={panelPos.x}
            y={panelPos.y}
            side={panelPos.side}
            arrowX={panelPos.arrowX}
            bind:boxWidth={panelW}
            bind:boxHeight={panelH}
            onColor={handlePanelColor}
            onSize={handlePanelSize}
            {onFont}
            {onFontPreview}
            onFontOpenChange={(open) => {
              onFontOpenChange?.(open);
              resetToolbarIdle();
            }}
            onEyedropper={handleEyedropperToggle}
            onHover={(v) => {
              overPanel = v;
              if (v) leaveCanvasForUi();
              resetToolbarIdle();
            }}
          />
        </div>
      {/if}
    {:else}
      <button
        type="button"
        class="ink-draw-restore-chip ink-draw-ui"
        aria-label={toolbarToggleKey ? `${t('draw.toolbar.show')} (${toolbarToggleKey})` : t('draw.toolbar.show')}
        onpointerenter={() => {
          overToolbar = true;
          leaveCanvasForUi();
        }}
        onpointermove={() => leaveCanvasForUi()}
        onpointerleave={() => {
          overToolbar = false;
        }}
        onpointerdown={(e) => e.stopPropagation()}
        onclick={(e) => {
          e.stopPropagation();
          toggleToolbarHidden();
        }}
      >
        <span>{t('draw.toolbar.show')}</span>
        {#if toolbarToggleKey}
          <span class="ink-draw-restore-key ink-mono">{toolbarToggleKey}</span>
        {/if}
      </button>
    {/if}

    {#if boardPickerOpen}
      <BoardPickerPanel
        open={boardPickerOpen}
        currentId={bgState}
        defaultId={defaultBoardId}
        recentIds={recentBoards}
        mode={engine.doc.mode}
        {pageIndex}
        {pageCount}
        platform={platformState}
        combos={shortcutsMap}
        pos={boardPickerPos}
        maxHeight={boardPickerMaxH}
        bind:boxWidth={boardPickerW}
        bind:boxHeight={boardPickerH}
        onSelect={(id, viaKeyboard) => handleBoardToggle(id, Boolean(viaKeyboard))}
        onPinDefault={(id) => onPinDefaultBoard?.(id)}
        onBackToScreen={() => handleBoardToggle('frame')}
        onPrevPage={handleBoardPrevPage}
        onNextPage={handleBoardNextPage}
        onNewPage={handleBoardNewPage}
        onClose={() => closeBoardPicker({ restoreFocus: true })}
        onHover={(v) => {
          overBoardPicker = v;
          if (v) leaveCanvasForUi();
          resetToolbarIdle();
        }}
      />
    {/if}

    {#if eyedropperActive}
      <div class="ink-draw-eye-hint ink-draw-ui" aria-live="polite">
        {t('draw.eyedropper.hint')}
      </div>
    {/if}
  {/if}

  {#if elementPanelOpen}
    <ElementPanel
      {client}
      open={true}
      viewport={{ w: viewportW || 1280, h: viewportH || 720 }}
      initialX={Math.max(12, (viewportW || 1280) - 532)}
      initialY={84}
      {stampMode}
      {stampCounter}
      focusDetail="draw-elements"
      onClose={() => {
        elementPanelOpen = false;
        overElementPanel = false;
      }}
      onPlace={handleDrawElementPlace}
      onDragStartElement={handleDrawElementDragStart}
      onSetStampMode={handleDrawSetStampMode}
      onSearchFocusChange={(f) => (elementSearchFocused = f)}
      onHover={(v) => {
        overElementPanel = v;
        if (v) leaveCanvasForUi();
        resetToolbarIdle();
      }}
    />
  {/if}
</div>

<style>
  .ink-draw {
    position: relative;
    width: 100%;
    height: 100%;
    overflow: hidden;
    touch-action: none;
    user-select: none;
    -webkit-user-select: none;
    cursor: crosshair;
    cursor: var(--ink-cursor-crosshair, crosshair);
    background: transparent;
  }

  .ink-draw[data-board='true'] {
    background: var(--ink-island);
  }

  .ink-draw[data-eyedropper='true'] {
    cursor: crosshair;
    cursor: var(--ink-cursor-crosshair, crosshair);
  }

  .ink-draw[data-tool='text'] {
    cursor: text;
  }

  .ink-draw[data-tool='select'] {
    cursor: default;
  }

  .ink-draw[data-tool='pan'] {
    cursor: grab;
  }

  .ink-draw[data-tool='pan'][data-pressing='true'] {
    cursor: grabbing;
  }

  .ink-draw[data-hover-cursor='move'] {
    cursor: move;
  }

  .ink-draw[data-hover-cursor='grabbing'] {
    cursor: grabbing;
  }

  .ink-draw[data-hover-cursor='nwse-resize'] {
    cursor: nwse-resize;
  }

  .ink-draw[data-hover-cursor='nesw-resize'] {
    cursor: nesw-resize;
  }

  .ink-draw[data-hover-cursor='ew-resize'] {
    cursor: ew-resize;
  }

  .ink-draw[data-hover-cursor='ns-resize'] {
    cursor: ns-resize;
  }

  .ink-draw-layer {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    pointer-events: none;
  }

  .ink-draw-bg-gl {
    opacity: 0;
  }

  .ink-draw-bg-gl[data-active='true'] {
    opacity: 1;
  }

  .ink-draw-bg-gl > :global(canvas) {
    width: 100%;
    height: 100%;
    display: block;
  }

  .ink-draw:focus {
    outline: none;
  }

  .ink-draw[data-board-tone='light'] :global(.ink-text-editor-wrap) {
    outline-color: var(--ink-board-outline-light);
  }

  .ink-draw[data-board-tone='dark'] :global(.ink-text-editor-wrap) {
    outline-color: var(--ink-board-outline-dark);
  }

  .ink-draw-ring {
    position: absolute;
    left: 0;
    top: 0;
    box-sizing: border-box;
    border: 1.5px solid;
    border-radius: 50%;
    box-shadow: var(--ink-draw-ring-shadow);
    pointer-events: none;
    display: none;
    will-change: transform;
  }

  .ink-draw-ring[data-visible='true'] {
    display: block;
  }

  .ink-draw-ring[data-dashed='true'] {
    border-style: dashed;
  }

  .ink-draw-ring[data-eraser='true'] {
    border-width: 1.5px;
  }

  .ink-draw-ring-dot {
    position: absolute;
    left: 50%;
    top: 50%;
    border-radius: 50%;
    box-shadow: var(--ink-draw-dot-ring);
    transform: translate(-50%, -50%);
  }

  .ink-draw-panel-wrap {
    position: absolute;
    inset: 0;
    pointer-events: none;
    z-index: 24;
  }

  .ink-draw-panel-wrap :global(.ink-cw-panel),
  .ink-draw-panel-wrap :global(.ink-save-menu) {
    z-index: 25;
  }

  .ink-draw-restore-chip {
    position: absolute;
    left: 50%;
    bottom: 14px;
    transform: translateX(-50%);
    display: inline-flex;
    align-items: center;
    gap: 6px;
    padding: 5px 11px;
    border-radius: 999px;
    border: 1px solid var(--ink-hud-border);
    background: var(--ink-hud-bg-soft);
    color: var(--ink-island-text);
    font-size: 11.5px;
    font-weight: 500;
    cursor: pointer;
    opacity: 0.48;
    backdrop-filter: blur(16px);
    -webkit-backdrop-filter: blur(16px);
    transition: opacity 150ms ease-out;
    z-index: 22;
  }

  .ink-draw-restore-chip:hover,
  .ink-draw-restore-chip:focus-visible {
    opacity: 1;
  }

  .ink-draw-restore-chip:focus-visible {
    outline: 2px solid var(--ink-accent);
    outline-offset: 2px;
  }

  .ink-draw-restore-key {
    padding: 1px 5px;
    border-radius: 4px;
    background: var(--ink-hud-key-bg);
    font-size: 10.5px;
  }

  .ink-draw-eye-hint {
    position: absolute;
    left: 50%;
    bottom: 70px;
    transform: translateX(-50%);
    padding: 5px 12px;
    border-radius: 999px;
    background: var(--ink-hud-bg-eye);
    color: var(--ink-island-text);
    border: 1px solid var(--ink-hud-border);
    font-size: 12px;
    line-height: 1.3;
    pointer-events: none;
    white-space: nowrap;
    z-index: 26;
  }
</style>
