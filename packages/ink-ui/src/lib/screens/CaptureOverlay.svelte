<script>
  import { untrack } from 'svelte';
  import AnnotateLayer from '../components/AnnotateLayer.svelte';
  import CaptureToolbar from '../components/CaptureToolbar.svelte';
  import ColorWidthPanel from '../components/ColorWidthPanel.svelte';
  import ElementPanel from '../components/ElementPanel.svelte';
  import SaveOptionsPopover from '../components/SaveOptionsPopover.svelte';
  import SaveMenu from '../components/SaveMenu.svelte';
  import Magnifier from '../components/Magnifier.svelte';
  import SelectionFrame from '../components/SelectionFrame.svelte';
  import { setLang, syncLang, t } from '../i18n/index.svelte.js';
  import { fireAndLog } from '../models/command.js';
  import { formatComboReadable } from '../models/shortcutDisplay.js';
  import { summarizeCaptureAnnotations, trackUi } from '../models/telemetryUi.js';
  import {
    TOOLBAR_ACTIONS,
    TOOLBAR_ANNOTATE_TOOLS,
    TOOLBAR_HISTORY,
    TOOLBAR_STYLE_TRIGGER,
    comboMap,
    estimateToolbarWidth,
    formatSizeBadge,
    placeSizeBadge,
    placeToolOptions,
    placeSaveMenu,
    saveMenuHints,
    placeToolbar,
    toggleAnnotTool,
    toolbarOwner,
    toolbarTooltip,
  } from '../models/captureToolbar.js';
  import {
    MOSAIC_BLOCK_DEFAULT,
    anchorToCss,
    annotDocOptions,
    annotEngineSettings,
    annotKeyRoute,
    annotTarget,
    buildCaptureKeymap,
    clampMosaicBlock,
    cssToDoc,
    exportAnnotationAsync,
    matchCaptureAnnotKey,
    normalizeAnnotTool,
    shouldBlockCapturePointer,
    syncAnnotToolFromView,
    createAnnotSizeWheel,
  } from '../models/captureAnnotate.js';
  import { collectDocumentAttributions } from '../ink/elementParametric.js';
  import { buildDrawKeymap } from '../ink/drawKeys.js';
  import { eventToCombo } from '../models/keyCombo.js';
  import {
    normalizeColorValue,
    pushRecentColor,
    rgbToHex,
  } from '../models/palette.js';
  import {
    clampToolSize,
    createDefaultAnnotateStyle,
    getToolSizeSpec,
    parseAnnotateStyle,
    serializeAnnotateStyle,
    stepSize,
  } from '../models/inkSize.js';
  import {
    DEFAULT_FONT_FAMILY,
    DEFAULT_FONT_WEIGHT,
    normalizeFontWeight,
    parseFontSetting,
    pushRecentFont,
    serializeFontSetting,
  } from '../models/fontPicker.js';
  import { computeBottomIslandRect, computeTopIslandRect, rectsOverlap } from '../models/popoverPlacement.js';
  import { TEXT_SIZE_MUL, createInkEngine, itemCount } from '../ink/inkEngine.js';
  import { CAPTURE_WHEEL_DIRECTION } from '../ink/wheelStepper.js';
  import { evidenceBoxes } from '../models/evidence.js';
  import { gripCursor } from '../models/selectionGrip.js';
  import { createCaptureSyncController, visualSignatureOf } from '../models/captureSync.js';
  import {
    MAGNIFIER_LENS,
    magnifierImagePixel,
    overlayGripCursor,
    clientToPhysical,
    computeCustomBadgePosition,
    computeFixedCaptureRect,
    computeMagnifierPosition,
    computeSampleRect,
    findMonitorForOverlay,
    isPhysicalPointInMonitor,
    isPhysicalRectOverlappingMonitor,
    physicalRectToClient,
    physicalToClient,
    resolveCaptureFrame,
    resolveCaptureStageHint,
    resolveCustomSelectionKey,
    resolveMonitorGuides,
    selectionFrameVariant,
    shouldPreventCaptureKey,
    toCaptureKeyInput,
    toCapturePointerInput,
    createWheelAccumulator,
    windowCornerRadius,
  } from '../models/captureOverlay.js';

  /**
   * S07 캡처 오버레이 화면(모니터 1개 = 창 1개).
   * - nativeFrame=true(Windows 네이티브 정지 화면):
   *   바탕은 완전 투명(`<img>`·`--ink-scrim` 없음), 첫 강조(highlight)가 이 모니터와 겹치면
   *   SelectionFrame 테두리·꺾쇠만 표시. 세션 알림 뒤 rAF 2회에 overlayReady(session, {loadMs: 0, paintMs})를
   *   1회 호출하고, 그 뒤에 보이지 않는 `<img crossorigin="anonymous">`로 frameUrl을 늦게 읽어
   *   오프스크린 캔버스 준비가 끝난 시점부터 확대경을 보여 준다.
   * - nativeFrame=false(맥 등):
   *   정지 `<img>` + 50% 어둡게(강조 사각형이 있으면 SelectionFrame으로 밝게 뚫기),
   *   img load → rAF 2회 뒤 overlayReady(session, {loadMs, paintMs}) 1회 호출 후 오프스크린 캔버스 준비.
   * @type {{
   *   client: import('@screen-ink/client').InkClient,
   *   monitorId?: number,
   *   selection?: {
   *     x: number,
   *     y: number,
   *     width: number,
   *     height: number,
   *     state?: 'picking' | 'confirmed' | 'recording' | 'afterimage',
   *   } | null,
   *   class?: string,
   * }}
   */
  let { client, monitorId = 0, selection = null, class: className = '' } = $props();

  /** @type {number | null} */
  let activeSession = $state(null);
  /** @type {import('@screen-ink/client').OverlaySession['kind']} */
  let sessionKind = $state('region');
  /** 고정 영역·자유형·스크롤: 요소 사슬 없이 오버레이가 모양을 직접 받는다(Rust `FinishCustom`). */
  let customSelection = $derived(['fixed', 'freehand', 'scroll'].includes(sessionKind));
  /** @type {[number, number] | null} */
  let fixedSize = $state(null);
  /** 화면에 그리는 점(물리 px). 자유형은 `freehandBuf`에 모았다가 프레임당 한 번만 바꿔 경로 재계산을 줄인다. */
  /** @type {{x: number, y: number}[]} */
  let customPoints = $state.raw([]);
  /** @type {{x: number, y: number}[]} */
  let freehandBuf = [];
  let freehandRaf = 0;
  /** @type {number | null} */
  let customPointer = $state(null);
  let nativeFrame = $state(false);
  let singleSurface = $state(false);
  let sessionEpoch = $state(0);
  /** @type {import('@screen-ink/client').PhysRect | null} */
  let sessionHighlight = $state.raw(null);
  /** @type {import('@screen-ink/client').CaptureView | null} */
  let captureView = $state.raw(null);
  /** @type {import('@screen-ink/client').CaptureView | null} */
  let optimisticView = $state.raw(null);
  let effectiveView = $derived(optimisticView ?? captureView);
  /** @type {import('@screen-ink/client').OverlayMonitor | null} */
  let monitor = $state.raw(null);
  let frameUrl = $state('');
  let deferredLoad = $state(false);
  /** 이 세션의 모든 모니터(선택 툴바를 어느 모니터에 띄울지) */
  /** @type {import('@screen-ink/client').OverlayMonitor[]} */
  let sessionMonitors = $state.raw([]);
  /** 칸 id → 지금 키(툴팁) */
  /** @type {Record<string, string>} */
  let combos = $state.raw({});
  /** @type {'windows' | 'macos'} */
  let platform = $state('windows');
  let toolbarW = $state(0);
  let toolbarH = $state(0);
  let overToolbar = $state(false);

  /** @type {'hex' | 'rgb'} */
  let colorFormat = $state('hex');
  // 범위 휠·주석 크기 휠은 같은 변환기(ink/wheelStepper.js): 마우스 휠 칸 판정은 판서와 같고, 트랙패드 감도는 예전 그대로,
  // 쓸기·관성 꼬리·가속 휠은 제스처마다 두 칸 남짓. 방향은 맥 설정을 따른다(CAPTURE_WHEEL_DIRECTION).
  // 플랫폼은 상태를 받은 뒤 정해지므로 읽을 때마다 묻는다
  const wheelAccum = createWheelAccumulator({ platform: () => platform, notchPx: 36, idleResetMs: 180, direction: CAPTURE_WHEEL_DIRECTION });
  const annotSizeWheel = createAnnotSizeWheel({ platform: () => platform, direction: CAPTURE_WHEEL_DIRECTION });
  /** @type {{ x: number, y: number } | null} */
  let cursorCss = $state.raw(null);
  /** @type {{ x: number, y: number } | null} */
  let cursorPhys = $state.raw(null);
  /** @type {[number, number, number]} */
  let rgb = $state.raw([255, 255, 255]);
  /** @type {{ sx: number, sy: number, sw: number, sh: number, dstCol: number, dstRow: number } | null} */
  let magSampleRect = $state.raw(null);
  let magSampleRev = $state(0);
  let sampleOk = $state(false);
  let magnifierReady = $state(false);
  let viewportW = $state(typeof window !== 'undefined' ? window.innerWidth : 1920);
  let viewportH = $state(typeof window !== 'undefined' ? window.innerHeight : 1080);

  /** @type {HTMLImageElement | null} */
  let imgEl = $state(null);
  /** @type {HTMLImageElement | null} */
  let loaderImgEl = $state(null);
  /** @type {HTMLDivElement | null} */
  let rootEl = $state(null);

  /** @type {HTMLCanvasElement | null} */
  let offscreenCanvas = $state.raw(null);
  /** @type {CanvasRenderingContext2D | null} */
  let offscreenCtx = null;
  let offscreenW = 0;
  let offscreenH = 0;
  /** @type {any} */
  let rawBgraSource = $state.raw(null);
  /** @type {{ width: number, height: number, data: Uint8ClampedArray } | null} */
  let magPatch = $state.raw(null);
  /** @type {Uint8ClampedArray | null} */
  let magPatchBuf = null;
  /** @type {{ width: number, height: number, data: Uint8ClampedArray } | null} */
  let magPatchObj = null;
  let lastSampledPx = -1;
  let lastSampledPy = -1;

  /** @type {number | null} */
  let readyScheduledSession = null;
  /** @type {number | null} */
  let readySentSession = null;
  /** @type {number | null} */
  let deferredLoadedSession = null;
  let sessionReceivedAt = 0;
  let raf1 = 0;
  let raf2 = 0;
  /** @type {ReturnType<typeof setTimeout> | null} */
  let deferTimer = null;
  /** @type {AbortController | null} */
  let frameRequest = null;
  let moveRaf = 0;
  let firstHighlightRaf = 0;
  let pendingInputAt = 0;
  let pendingEventTs = 0;
  let lastDragRafAt = 0;
  /** @type {ReturnType<typeof import('../perf/uiPerf.js').createUiPerfReporter> | null} */
  let uiPerf = null;
  let lastPerfDragRaf = 0;
  let predictPreviewEnabled = $state(false);
  let activeMoveGrip = $state(false);
  /** @type {{ dx: number, dy: number } | null} */
  let predictOffsetCss = $state.raw(null);
  /** @type {MessageChannel | null} */
  let renderMeasureChannel = null;
  /** @type {number | null} */
  let firstHighlightReportedSession = null;
  /** @type {number | null} */
  let metricsReportedSession = null;
  /** @type {number | null} */
  let capturedPointerId = null;
  /** @type {number | null} */
  let activePointerId = null;
  /** @type {number | null} */
  let swallowPointerId = null;
  /** @type {number | null} */
  let chordCancelledPointerId = null;
  /** @type {{ x: number, y: number } | null} */
  let lastSentCursorPhys = null;
  let syncedMonitorHover = false;
  /** @type {{ left: number, top: number, width: number, height: number } | null} */
  let cachedRootRect = null;
  /** @type {Array<{ clientX: number, clientY: number, shiftKey?: boolean }>} */
  let pendingPointerBatch = [];
  let pendingPointerAlt = false;
  let pendingPointerShift = false;
  /** @type {{ clientX: number, clientY: number } | null} */
  let pendingPointer = null;
  let syncCtrl = createCaptureSyncController({
    sendInput: sendCaptureInput,
  });

  // ── 캡처 주석(4.9, R-CAP-28): 판서 엔진을 범위 안 문서로. 결과 판정은 Rust, 주석 층은 부탁받으면 보낸다 ──
  /** @type {string | null} 고른 주석 도구(null = 범위 조정) */
  let annotTool = $state(null);
  /**
   * 이 창의 주석(세션당 하나, 처음 도구를 고를 때 만든다). anchor = 그때 범위 왼쪽 위(물리 px) = 문서 원점.
   * @type {{ session: number, engine: import('../ink/inkEngine.js').InkEngine, anchor: { x: number, y: number }, off: () => void } | null}
   */
  let annot = $state.raw(null);
  let annotCanUndo = $state(false);
  let annotCanRedo = $state(false);
  let sessionAnnotCanUndo = $state(false);
  let sessionAnnotCanRedo = $state(false);
  let annotEditing = $state(false);
  let annotHasMosaic = $state(false);
  let annotColor = $state('R');
  let annotWidth = $state(4);
  let annotBlock = $state(MOSAIC_BLOCK_DEFAULT);
  let annotStyle = $state.raw(createDefaultAnnotateStyle());
  let lastSyncedStyleRaw = '';
  let annotFont = $state(DEFAULT_FONT_FAMILY);
  let annotFontWeight = $state(DEFAULT_FONT_WEIGHT);
  /** @type {string[]} */
  let annotRecentFonts = $state.raw([]);
  /** @type {{ family: string, weight: number } | null} */
  let annotFontPreview = $state.raw(null);
  let lastSyncedFontRaw = '';
  /** @type {string[]} */
  let systemFonts = $state.raw([]);
  let systemFontsLoaded = false;
  let fontFallbackNotice = $state('');
  /** @type {ReturnType<typeof setTimeout> | null} */
  let fontFallbackTimer = null;
  let ccbyNotice = $state('');
  /** @type {ReturnType<typeof setTimeout> | null} */
  let ccbyNoticeTimer = null;
  let panelOpen = $state(false);
  let elementPanelOpen = $state(false);
  let overElementPanel = $state(false);
  let elementSearchFocused = $state(false);
  let elementMiniTextFocused = $state(false);
  /** @type {'none' | 'number' | 'check'} */
  let stampMode = $state('none');
  let stampCounter = $state(1);
  /** @type {(() => void) | null} */
  let elementDragCleanup = null;
  let saveMenuOpen = $state(false);
  // `[저장]` 단추 메뉴(지정 폴더에 저장 · 다른 이름으로 저장…) — `▾` 옵션 팝오버(`saveMenuOpen`)와 동시에 열리지 않는다
  let saveChoiceOpen = $state(false);
  let saveHints = $state(saveMenuHints(null));
  let saveChoiceW = $state(0);
  let saveChoiceH = $state(0);
  /** @type {number | null} */
  let saveMainAnchorX = $state(null);
  let saveOptsW = $state(248);
  let saveOptsH = $state(0);
  let eyedropperActive = $state(false);
  let hasOffscreenPixels = $state(false);
  /** @type {number | null} */
  let toolbarAnchorX = $state(null);
  /** @type {number | null} */
  let saveAnchorX = $state(null);
  let outputDefaults = $state({ format: 'png', quality: 'balanced', scaleMode: 'native' });
  /** 마지막으로 Rust에 알린 주석 개수·문서 버전·스택 깊이(개수 변화 또는 항목 변경 시 스냅숏 전달) */
  let annotReported = 0;
  let annotReportedDocRev = -1;
  let annotReportedUndoDepth = 0;
  let annotReportedRedoDepth = 0;
  let annotUndoCount = 0;
  let annotStyleChanged = false;
  let annotEyedropperUsed = false;
  let annotSessionTracked = false;
  let optsW = $state(284);
  let optsH = $state(216);
  let overOpts = $state(false);
  /** @type {Record<string, any>} 판서 설정(색·굵기·떨림 보정 — 주석도 같은 값) */
  let drawSettings = {};
  /** @type {Array<{ id: string, combo: string }>} */
  let shortcutRows = $state.raw([]);
  let drawKeymap = $derived(buildDrawKeymap(shortcutRows, platform));
  let captureKeymap = $derived(buildCaptureKeymap(shortcutRows, platform));

  // ── 확정 직후 주황 잔상 0.4초(R-CAP-26): Rust가 창마다 screen-ink://afterimage(그 창 CSS 사각형) ──
  /** @type {{ token: number, x: number, y: number, width: number, height: number } | null} */
  let afterimage = $state(null);
  let afterimageSeq = 0;
  /** @type {ReturnType<typeof setTimeout> | null} */
  let afterimageTimer = null;
  /** 세션이 끝난 뒤에도 잔상 좌표를 바꿀 수 있게(가짜 클라이언트처럼 css가 없는 알림) */
  /** @type {import('@screen-ink/client').OverlayMonitor | null} */
  let lastMonitor = null;

  function nowMs() {
    return typeof performance !== 'undefined' && typeof performance.now === 'function'
      ? performance.now()
      : Date.now();
  }

  /** @param {number} ms */
  function roundMs(ms) {
    return Math.max(0, Math.round(ms * 10) / 10);
  }

  // 주석 개수·스냅샷은 앞 응답을 기다리지 않고 부른 순서대로 바로 보낸다.
  // 결과 명령(고정·복사·저장)이 같은 IPC 순서로 뒤따르므로, 대기열에 묶어 두면 명령이 먼저 닿아
  // Rust가 주석(모자이크) 없이 원본을 낼 수 있다.
  /** @param {{ session: number, monitorId: number, count: number, snapshot?: any }} p */
  function sendAnnotations(p) {
    fireAndLog(client, 'capture.annotations', () =>
      p.snapshot !== undefined
        ? client.captureAnnotations(p.session, p.monitorId, p.count, p.snapshot)
        : client.captureAnnotations(p.session, p.monitorId, p.count),
    );
  }

  function flushSyncMetrics(session = activeSession, mon = monitor) {
    if (session === null || !mon || metricsReportedSession === session) return;
    const summary = syncCtrl.metrics.summary();
    metricsReportedSession = session;
    if (summary.samples > 0 && typeof client.captureInput === 'function') {
      fireAndLog(client, 'capture.syncMetrics', () => {
        return client.captureInput({ type: 'syncMetrics', session, monitorId: mon.id, summary });
      });
    }
  }

  function cancelPendingWork() {
    frameRequest?.abort();
    frameRequest = null;
    if (raf1 && typeof cancelAnimationFrame === 'function') cancelAnimationFrame(raf1);
    if (raf2 && typeof cancelAnimationFrame === 'function') cancelAnimationFrame(raf2);
    if (moveRaf && typeof cancelAnimationFrame === 'function') cancelAnimationFrame(moveRaf);
    if (firstHighlightRaf && typeof cancelAnimationFrame === 'function') cancelAnimationFrame(firstHighlightRaf);
    if (deferTimer !== null) clearTimeout(deferTimer);
    raf1 = 0;
    raf2 = 0;
    moveRaf = 0;
    firstHighlightRaf = 0;
    pendingInputAt = 0;
    pendingEventTs = 0;
    lastDragRafAt = 0;
    predictOffsetCss = null;
    deferTimer = null;
    pendingPointer = null;
    pendingPointerBatch = [];
  }

  function scheduleRenderTaskMetric(rafStart) {
    if (syncCtrl.activeGestureId <= 0) return;
    if (typeof MessageChannel !== 'undefined') {
      if (!renderMeasureChannel) renderMeasureChannel = new MessageChannel();
      const ch = renderMeasureChannel;
      ch.port1.onmessage = () => {
        syncCtrl.metrics.recordRenderTask(nowMs() - rafStart);
      };
      ch.port2.postMessage(null);
    } else if (typeof setTimeout === 'function') {
      setTimeout(() => syncCtrl.metrics.recordRenderTask(nowMs() - rafStart), 0);
    }
  }

  function releaseOffscreen() {
    if (offscreenCanvas) {
      offscreenCanvas.width = 0;
      offscreenCanvas.height = 0;
    }
    offscreenCanvas = null;
    offscreenCtx = null;
    if (rawBgraSource) {
      try {
        rawBgraSource.close?.();
      } catch {
        // 무시
      }
      rawBgraSource = null;
    }
    magPatch = null;
    lastSampledPx = -1;
    lastSampledPy = -1;
    offscreenW = 0;
    offscreenH = 0;
    hasOffscreenPixels = false;
    magSampleRect = null;
    sampleOk = false;
  }

  function syncActiveMoveGrip() {
    activeMoveGrip = syncCtrl.activeGrip?.kind === 'move';
  }

  function clearOverlay() {
    flushSyncMetrics();
    flushAnnotStyleSave();
    // 모드가 끝남 — 주석은 버린다(Rust 쪽 세션도 끝났으니 알리지 않음)
    dropAnnot(false);
    cancelPendingWork();
    releaseOffscreen();
    if (imgEl) {
      imgEl.removeAttribute('src');
    }
    if (loaderImgEl) {
      loaderImgEl.removeAttribute('src');
    }
    activeSession = null;
    resetCustomDrag();
    nativeFrame = false;
    singleSurface = false;
    sessionEpoch = 0;
    firstHighlightReportedSession = null;
    capturedPointerId = null;
    activePointerId = null;
    swallowPointerId = null;
    chordCancelledPointerId = null;
    lastSentCursorPhys = null;
    syncedMonitorHover = false;
    cachedRootRect = null;
    sessionHighlight = null;
    captureView = null;
    optimisticView = null;
    syncCtrl.resetSession({ session: null, monitors: [], ownerMonitor: null });
    syncActiveMoveGrip();
    monitor = null;
    sessionMonitors = [];
    overToolbar = false;
    frameUrl = '';
    deferredLoad = false;
    cursorCss = null;
    cursorPhys = null;
    magSampleRect = null;
    sampleOk = false;
    rgb = [255, 255, 255];
    magnifierReady = false;
    colorFormat = 'hex';
    wheelAccum.reset();
    readyScheduledSession = null;
    deferredLoadedSession = null;
    sessionAnnotCanUndo = false;
    sessionAnnotCanRedo = false;
  }

  function sampleAtCursor() {
    if (!monitor || !cursorPhys || (!rawBgraSource && !offscreenCtx)) {
      lastSampledPx = -1;
      lastSampledPy = -1;
      magSampleRect = null;
      sampleOk = false;
      return;
    }
    const pixel = magnifierImagePixel(cursorPhys, monitor);
    if (!pixel || pixel.x >= offscreenW || pixel.y >= offscreenH) {
      lastSampledPx = -1;
      lastSampledPy = -1;
      magSampleRect = null;
      sampleOk = false;
      return;
    }
    const { x: px, y: py } = pixel;
    if (sampleOk && px === lastSampledPx && py === lastSampledPy) {
      return;
    }
    const rect = computeSampleRect(px, py, offscreenW, offscreenH);
    if (rect.sw <= 0 || rect.sh <= 0) {
      lastSampledPx = -1;
      lastSampledPy = -1;
      magSampleRect = null;
      sampleOk = false;
      return;
    }
    if (rawBgraSource && typeof rawBgraSource.samplePatch === 'function') {
      const needLen = MAGNIFIER_LENS.cols * MAGNIFIER_LENS.rows * 4;
      if (!magPatchBuf || magPatchBuf.length !== needLen) {
        magPatchBuf = new Uint8ClampedArray(needLen);
        magPatchObj = { width: MAGNIFIER_LENS.cols, height: MAGNIFIER_LENS.rows, data: magPatchBuf };
      }
      const sampled = rawBgraSource.samplePatch(px, py, rect, MAGNIFIER_LENS.cols, MAGNIFIER_LENS.rows, magPatchBuf);
      if (sampled) {
        rgb = sampled.rgb;
        if (!magPatchObj || magPatchObj.width !== sampled.patch.width || magPatchObj.height !== sampled.patch.height) {
          magPatchObj = { width: sampled.patch.width, height: sampled.patch.height, data: sampled.patch.data };
        }
        magPatch = magPatchObj;
        magSampleRect = rect;
        magSampleRev += 1;
        lastSampledPx = px;
        lastSampledPy = py;
        sampleOk = true;
        return;
      }
    }
    if (!offscreenCtx) {
      lastSampledPx = -1;
      lastSampledPy = -1;
      magSampleRect = null;
      sampleOk = false;
      return;
    }
    try {
      // 1×1 중심 픽셀만 읽고, 확대 패치는 Magnifier에서 offscreenCanvas → lensCanvas CPU 직접 blit한다.
      const pxData = offscreenCtx.getImageData(px, py, 1, 1).data;
      rgb = [pxData[0], pxData[1], pxData[2]];
      magPatch = null;
      magSampleRect = rect;
      magSampleRev += 1;
      lastSampledPx = px;
      lastSampledPy = py;
      sampleOk = true;
    } catch {
      lastSampledPx = -1;
      lastSampledPy = -1;
      magSampleRect = null;
      sampleOk = false;
      // 교차 출처 등으로 픽셀 읽기가 막혀도 좌표·오버레이 동작은 유지한다.
      releaseOffscreen();
    }
  }

  /**
   * 첫 그림이 끝난 뒤에만 오프스크린 캔버스를 한 번 만든다.
   * `raw-bgra`는 N-01에 따라 4K 전체 RGBA 변환을 하지 않고 원시 버퍼를 유지한 채 확대경 13×11만 직접 샘플링한다.
   * @param {number} session
   * @param {HTMLImageElement | ImageBitmap | { kind: 'raw-bgra', width: number, height: number, data: Uint8Array | null, toCanvasSource?: () => any, samplePatch?: (...args: any[]) => any, close?: () => void } | null} sourceImg
   * @param {boolean} requirePixels  true면 픽셀을 읽을 수 있을 때만 확대경을 연다(nativeFrame 늦은 읽기)
   */
  function initOffscreenCanvas(session, sourceImg, requirePixels = false) {
    if (session !== activeSession) return;
    let drawn = false;
    const width = sourceImg && ('naturalWidth' in sourceImg ? sourceImg.naturalWidth : sourceImg.width);
    const height = sourceImg && ('naturalHeight' in sourceImg ? sourceImg.naturalHeight : sourceImg.height);
    if (
      sourceImg &&
      width &&
      height &&
      'kind' in sourceImg &&
      sourceImg.kind === 'raw-bgra' &&
      sourceImg.data instanceof Uint8Array &&
      sourceImg.data.byteLength >= width * height * 4 &&
      typeof sourceImg.samplePatch === 'function'
    ) {
      releaseOffscreen();
      rawBgraSource = sourceImg;
      offscreenW = width;
      offscreenH = height;
      drawn = true;
    } else if (sourceImg && width && height && typeof document !== 'undefined') {
      const canvas = document.createElement('canvas');
      canvas.width = width;
      canvas.height = height;
      const ctx = canvas.getContext('2d', { willReadFrequently: true });
      if (ctx) {
        try {
          if ('kind' in sourceImg && sourceImg.kind === 'raw-bgra') {
            const fallbackCanvas = sourceImg.toCanvasSource?.();
            if (fallbackCanvas) {
              ctx.drawImage(fallbackCanvas, 0, 0);
              drawn = true;
            }
          } else {
            ctx.drawImage(/** @type {CanvasImageSource} */ (sourceImg), 0, 0);
            drawn = true;
          }
          if (drawn) {
            releaseOffscreen();
            offscreenCanvas = canvas;
            offscreenCtx = ctx;
            offscreenW = canvas.width;
            offscreenH = canvas.height;
          } else {
            canvas.width = 0;
            canvas.height = 0;
          }
        } catch {
          releaseOffscreen();
        }
      }
    }
    if (drawn) {
      hasOffscreenPixels = true;
    }
    if (requirePixels && !drawn) {
      magnifierReady = false;
      return;
    }
    magnifierReady = true;
    if (cursorCss) {
      sampleAtCursor();
    }
  }

  /** 네이티브 정지 창 위의 확대경·모자이크에 쓸 픽셀만 옮긴다. @param {number} session */
  async function loadNativePixels(session) {
    if (client.drawFrame && frameUrl.startsWith('http://ink.localhost/')) {
      const request = new AbortController();
      frameRequest = request;
      const bitmap = await client.drawFrame(session, request.signal).catch(() => null);
      try {
        if (request.signal.aborted || session !== activeSession) return;
        if (bitmap) {
          initOffscreenCanvas(session, bitmap, true);
          if (hasOffscreenPixels) return;
        }
      } finally {
        if (bitmap && bitmap !== rawBgraSource) bitmap.close?.();
        if (frameRequest === request) frameRequest = null;
      }
    }
    deferredLoad = true;
  }

  /**
   * nativeFrame=true에서 늦게 읽은 숨겨진 `<img>`가 끝나면 오프스크린 캔버스에 옮기고 DOM 이미지를 비운다.
   * @param {number | null} session
   */
  function handleDeferredImgLoad(session) {
    if (session === null || session !== activeSession) return;
    if (deferredLoadedSession === session) return;
    deferredLoadedSession = session;
    const el = loaderImgEl;
    initOffscreenCanvas(session, el, true);
    if (el) {
      el.removeAttribute('src');
    }
    deferredLoad = false;
  }

  /** @param {number | null} session */
  function handleDeferredImgError(session) {
    if (session === null || session !== activeSession) return;
    deferredLoadedSession = session;
    if (loaderImgEl) {
      loaderImgEl.removeAttribute('src');
    }
    deferredLoad = false;
    magnifierReady = false;
  }

  /**
   * 다음 animation frame 2회를 기다렸다가 overlayReady를 세션당 한 번 호출한다.
   * @param {number | null} session
   * @param {{ isNative: boolean, hasImage: boolean, loadMs: number, paintStartAt: number }} opts
   */
  function scheduleReady(session, { isNative, hasImage, loadMs, paintStartAt }) {
    if (session === null || session !== activeSession) return;
    if (readyScheduledSession === session || readySentSession === session) return;
    readyScheduledSession = session;

    const done = () => {
      if (session !== activeSession || readySentSession === session) return;
      readySentSession = session;
      const paintMs = roundMs(nowMs() - paintStartAt);
      fireAndLog(client, 'capture.overlayReady', () => {
        return client.overlayReady(session, {
          monitorId: monitor?.id,
          epoch: sessionEpoch,
          loadMs: roundMs(loadMs),
          paintMs,
        });
      });
      deferTimer = setTimeout(() => {
        deferTimer = null;
        if (session !== activeSession) return;
        // 사용자 지정 선택은 확대경을 쓰지 않는다 — 픽셀을 읽지 않는다(유령 확대경·4K 디코딩 방지)
        if (customSelection) return;
        if (isNative) {
          if (frameUrl) {
            void loadNativePixels(session);
          }
        } else if (hasImage) {
          initOffscreenCanvas(session, imgEl, false);
        } else {
          magnifierReady = true;
        }
      }, 0);
    };

    if (typeof requestAnimationFrame !== 'function') {
      done();
      return;
    }

    raf1 = requestAnimationFrame(() => {
      raf1 = 0;
      if (session !== activeSession) return;
      if (singleSurface && isNative) {
        done();
        return;
      }
      raf2 = requestAnimationFrame(() => {
        raf2 = 0;
        done();
      });
    });
  }

  // ─────────────── 캡처 주석(4.9) ───────────────

  /** @param {number} w @param {number} h */
  function createCanvas(w, h) {
    const c = document.createElement('canvas');
    c.width = w;
    c.height = h;
    return c;
  }

  /**
   * 되살리기(R2-UNDO-1)용 주석 스냅샷 직렬화.
   * @param {{ anchor: { x: number, y: number }, engine: import('../ink/inkEngine.js').InkEngine }} a
   * @param {import('@screen-ink/client').OverlayMonitor} mon
   */
  function serializeAnnotSnapshot(a, mon) {
    return {
      monitorId: mon.id,
      anchor: { x: a.anchor.x, y: a.anchor.y },
      document: a.engine.exportDocument(),
    };
  }

  /**
   * @param {any} list
   * @param {number} targetMonitorId
   */
  function findRestoredAnnotation(list, targetMonitorId) {
    if (Array.isArray(list)) {
      return list.find((item) => item && item.monitorId === targetMonitorId && item.document) ?? null;
    }
    if (list && typeof list === 'object' && list.monitorId === targetMonitorId && list.document) {
      return list;
    }
    return null;
  }

  /**
   * 엔진이 바뀔 때마다: 단추 상태 + 주석 개수·스냅샷·스택 깊이가 바뀌면 Rust에 알린다(결과 경로 및 되살리기·다중 모니터 동기화).
   * @param {import('../ink/inkEngine.js').InkEngine} engine
   */
  function syncAnnot(engine) {
    const a = annot;
    if (!a || a.engine !== engine) return;
    const n = itemCount(engine.doc);
    const hasEditingText = Boolean(engine.editing && String(engine.editing.text ?? '').trim().length > 0);
    const effectiveCount = n + (hasEditingText ? 1 : 0);
    const docRev = engine.revs.doc;
    annotCanUndo = engine.canUndo;
    annotCanRedo = engine.canRedo;
    annotEditing = Boolean(engine.editing);
    annotHasMosaic = engine.items.some((it) => it.kind === 'mosaic');
    annotColor = engine.color;
    annotWidth = engine.widthPx;
    stampMode = engine.stampMode ?? 'none';
    stampCounter = engine.stampCounter ?? 1;
    if (effectiveCount !== annotReported || (effectiveCount > 0 && docRev !== annotReportedDocRev)) {
      annotReported = effectiveCount;
      annotReportedDocRev = docRev;
      if (monitor && activeSession === a.session && typeof client.captureAnnotations === 'function') {
        sendAnnotations({
          session: a.session,
          monitorId: monitor.id,
          count: effectiveCount,
          snapshot: effectiveCount > 0 ? serializeAnnotSnapshot(a, monitor) : null,
        });
      }
    }
    const undoDepth = engine.undoStack.length;
    const redoDepth = engine.redoStack.length;
    if (undoDepth !== annotReportedUndoDepth || redoDepth !== annotReportedRedoDepth) {
      annotReportedUndoDepth = undoDepth;
      annotReportedRedoDepth = redoDepth;
      if (monitor && activeSession === a.session) {
        sendCaptureInput({ type: 'annotHistorySync', monitorId: monitor.id, undoDepth, redoDepth });
      }
    }
  }

  /** 이 세션의 주석 엔진(없으면 지금 범위로 만든다). */
  function ensureAnnot() {
    if (annot && annot.session === activeSession) return annot;
    const rect = effectiveView?.rect;
    if (activeSession === null || !monitor || !rect || !(rect.w > 0) || !(rect.h > 0)) return null;
    const engine = createInkEngine({
      docOptions: annotDocOptions(activeSession, rect, monitor),
      platform,
      shortcuts: shortcutRows.length ? shortcutRows : undefined,
      settings: annotEngineSettings(drawSettings),
    });
    const a = { session: activeSession, engine, anchor: { x: rect.x, y: rect.y }, off: () => {} };
    annot = a;
    annotReported = 0;
    annotReportedDocRev = -1;
    annotReportedUndoDepth = 0;
    annotReportedRedoDepth = 0;
    a.off = engine.subscribe(syncAnnot);
    syncAnnot(engine);
    return a;
  }

  /** @type {ReturnType<typeof setTimeout> | null} */
  let annotStyleSaveTimer = null;
  let pendingAnnotStyleRaw = '';

  function flushAnnotStyleSave() {
    if (annotStyleSaveTimer !== null) {
      clearTimeout(annotStyleSaveTimer);
      annotStyleSaveTimer = null;
    }
    if (!pendingAnnotStyleRaw || typeof client?.updateSetting !== 'function') {
      pendingAnnotStyleRaw = '';
      return;
    }
    const raw = pendingAnnotStyleRaw;
    pendingAnnotStyleRaw = '';
    Promise.resolve(client.updateSetting('annotate.style', raw)).catch(() => {});
  }

  /** @param {any} next */
  function persistAnnotStyle(next) {
    annotStyle = next;
    annotStyleChanged = true;
    const raw = serializeAnnotateStyle(next);
    if (raw === lastSyncedStyleRaw && !pendingAnnotStyleRaw) return;
    lastSyncedStyleRaw = raw;
    pendingAnnotStyleRaw = raw;
    if (typeof client?.updateSetting === 'function') {
      if (annotStyleSaveTimer !== null) clearTimeout(annotStyleSaveTimer);
      annotStyleSaveTimer = setTimeout(flushAnnotStyleSave, 150);
    }
  }

  /**
   * 도구별 저장된 색·크기를 엔진과 모자이크 상태에 반영한다.
   * @param {string} toolId
   * @param {import('../ink/inkEngine.js').InkEngine} engine
   * @param {import('../models/inkSize.js').AnnotateStyleState} style
   */
  function applyToolStyleToEngine(toolId, engine, style) {
    const spec = getToolSizeSpec(toolId);
    const entry = style.tools[toolId] ?? { color: style.lastColor, size: spec.defaultVal };
    const size = clampToolSize(entry.size, spec);
    if (toolId === 'mosaic') {
      annotBlock = size;
      return;
    }
    if (toolId === 'eraser') {
      engine.widthPx = size / 3;
    } else if (toolId === 'text') {
      engine.widthPx = size / TEXT_SIZE_MUL;
    } else {
      engine.widthPx = size;
    }
    if (entry.color) {
      const norm = normalizeColorValue(entry.color);
      if (norm) engine.setColor(norm);
    }
  }

  function clearFontFallbackNotice() {
    if (fontFallbackTimer !== null) {
      clearTimeout(fontFallbackTimer);
      fontFallbackTimer = null;
    }
    fontFallbackNotice = '';
  }

  function showFontFallbackNotice() {
    clearFontFallbackNotice();
    fontFallbackNotice = t('font.fallbackNotice');
    fontFallbackTimer = setTimeout(() => {
      fontFallbackTimer = null;
      fontFallbackNotice = '';
    }, 3200);
  }

  function clearCcbyNotice() {
    if (ccbyNoticeTimer !== null) {
      clearTimeout(ccbyNoticeTimer);
      ccbyNoticeTimer = null;
    }
    ccbyNotice = '';
  }

  /** @param {string} msg */
  function showCcbyNotice(msg) {
    clearCcbyNotice();
    ccbyNotice = msg;
    ccbyNoticeTimer = setTimeout(() => {
      ccbyNoticeTimer = null;
      ccbyNotice = '';
    }, 3400);
  }

  /** @param {string} family @param {number} weight */
  function setAnnotFont(family, weight) {
    const normW = normalizeFontWeight(weight);
    const nextRecent = pushRecentFont(annotRecentFonts, family, normW);
    annotFont = family;
    annotFontWeight = normW;
    annotRecentFonts = nextRecent;
    annotFontPreview = null;
    const raw = serializeFontSetting({ family, weight: normW, recent: nextRecent });
    lastSyncedFontRaw = raw;
    if (typeof client?.updateSetting === 'function') {
      Promise.resolve(client.updateSetting('annotate.font', raw)).catch(() => {});
    }
    const a = annot;
    if (a?.engine.setTextFont(family, normW)) {
      a.engine.notify();
    }
  }

  /** @param {{ family: string, weight: number } | null} pv */
  function handleFontPreview(pv) {
    annotFontPreview = pv
      ? { family: pv.family, weight: normalizeFontWeight(pv.weight) }
      : null;
  }

  /** @param {boolean} report  지금 세션이 이어지면 Rust에 "0개"를 알린다(범위를 버림) */
  function dropAnnot(report) {
    const a = annot;
    if (!a) return;
    a.off();
    if (report && annotReported > 0 && monitor && activeSession === a.session && typeof client.captureAnnotations === 'function') {
      sendAnnotations({
        session: a.session,
        monitorId: monitor.id,
        count: 0,
      });
    }
    annot = null;
    annotTool = null;
    annotCanUndo = false;
    annotCanRedo = false;
    sessionAnnotCanUndo = false;
    sessionAnnotCanRedo = false;
    annotEditing = false;
    annotHasMosaic = false;
    annotReported = 0;
    annotReportedDocRev = -1;
    annotReportedUndoDepth = 0;
    annotReportedRedoDepth = 0;
    annotUndoCount = 0;
    annotStyleChanged = false;
    annotEyedropperUsed = false;
    annotSessionTracked = false;
    annotSizeWheel.reset();
    annotFontPreview = null;
    panelOpen = false;
    elementPanelOpen = false;
    overElementPanel = false;
    elementSearchFocused = false;
    elementMiniTextFocused = false;
    stampMode = 'none';
    stampCounter = 1;
    elementDragCleanup?.();
    elementDragCleanup = null;
    clearCcbyNotice();
    saveMenuOpen = false;
    saveChoiceOpen = false;
    eyedropperActive = false;
    overOpts = false;
  }

  /** 입력 중인 글자를 확정하고 선택·호버를 정리(결과·도구 바꾸기 전에) */
  function flushAnnotText() {
    const a = annot;
    if (!a) return;
    let changed = false;
    if (a.engine.editing) {
      a.engine.commitText();
      changed = true;
    }
    if (a.engine.selection.length) {
      a.engine.selection = [];
      a.engine.revs.active++;
      changed = true;
    }
    if (a.engine.clearHover()) changed = true;
    if (changed) a.engine.notify();
  }

  /**
   * 주석 도구를 이 창에 반영한다(사용자 선택 또는 Rust 동기화 수신).
   * @param {string | null} next
   */
  function applyAnnotTool(next) {
    const norm = normalizeAnnotTool(next);
    if (norm === annotTool) return;
    eyedropperActive = false;
    if (norm) {
      const a = ensureAnnot();
      if (!a) return;
      const target = annotTarget(norm);
      if (target.shape) a.engine.setShapeTool(target.shape);
      else if (target.engineTool) a.engine.setTool(target.engineTool);
      else {
        if (a.engine.editing) a.engine.commitText();
        if (a.engine.selection.length) {
          a.engine.selection = [];
          a.engine.revs.active++;
        }
        a.engine.clearHover();
      }
      applyToolStyleToEngine(norm, a.engine, annotStyle);
      a.engine.notify();
      if (norm === 'element') {
        elementPanelOpen = true;
      } else {
        elementPanelOpen = false;
        overElementPanel = false;
        a.engine.setStampConfig?.({ mode: 'none' });
      }
      // 도구를 고를 때 색·굵기 패널을 저절로 열지 않는다 — 패널이 범위(그릴 자리)를 가린다(2026-11-27 실기).
      // 패널은 색·굵기 단추로만 연다.
    } else {
      flushAnnotText();
      panelOpen = false;
      elementPanelOpen = false;
      overElementPanel = false;
      annot?.engine?.setStampConfig?.({ mode: 'none' });
    }
    saveMenuOpen = false;
    saveChoiceOpen = false;
    annotTool = norm;
  }

  /**
   * 툴바·단축키 도구 선택: 같은 도구 = 해제(범위 조정으로). 세션 모든 오버레이 창에 알린다.
   * @param {string} id
   */
  function selectTool(id) {
    if (id === 'element' && annotTool === 'element' && !elementPanelOpen) {
      elementPanelOpen = true;
      return;
    }
    const next = toggleAnnotTool(annotTool, id);
    if (next === annotTool) return;
    applyAnnotTool(next);
    sendCaptureInput({ type: 'annotTool', tool: annotTool });
  }

  /** @param {any} spec @param {{ x: number, y: number }} docPoint */
  function placeCaptureElementAt(spec, docPoint) {
    const a = ensureAnnot();
    if (!a) return;
    a.engine.placeElement(spec, { docPoint });
    trackUi(client, 'element_placed', {
      pack_kind: spec.assetKind === 'parametric' ? 'parametric' : (spec.sourceId || 'pack'),
      mode: 'capture',
    });
    if (spec.requiresUserAttribution) {
      const info = collectDocumentAttributions(a.engine.items);
      if (info.count > 0) {
        showCcbyNotice(t('elements.ccby.islandNotice', { n: info.count }));
      }
    }
  }

  /** @param {any} spec */
  function handleElementPanelPlace(spec) {
    const mon = monitor;
    const anchor = annot?.anchor ?? (effectiveView?.rect ? { x: effectiveView.rect.x, y: effectiveView.rect.y } : null);
    const rect = displayFrame;
    const docPoint =
      rect && mon && anchor
        ? cssToDoc(rect.x + rect.width / 2, rect.y + rect.height / 2, anchorToCss(anchor, mon))
        : { x: 120, y: 120 };
    placeCaptureElementAt(spec, docPoint);
  }

  /** @param {any} spec @param {PointerEvent} ev */
  function handleElementDragStart(spec, ev) {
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
      const rect = measureRootRect();
      const cssX = up.clientX - (rect?.left ?? 0);
      const cssY = up.clientY - (rect?.top ?? 0);
      const a = ensureAnnot();
      const anchorCss = a && monitor ? anchorToCss(a.anchor, monitor) : { x: 0, y: 0 };
      placeCaptureElementAt(spec, cssToDoc(cssX, cssY, anchorCss));
    };
    void ev;
    elementDragCleanup = cleanup;
    window.addEventListener('pointerup', onUp, true);
    window.addEventListener('pointercancel', cleanup, true);
  }

  /** @param {'none' | 'number' | 'check'} mode @param {{ resetCounter?: number }} [opts] */
  function handleSetCaptureStampMode(mode, opts = {}) {
    if (annotTool !== 'element') {
      applyAnnotTool('element');
      elementPanelOpen = true;
      sendCaptureInput({ type: 'annotTool', tool: annotTool });
    }
    const a = ensureAnnot();
    if (!a) return;
    if (typeof opts?.resetCounter === 'number') {
      a.engine.resetStampCounter(opts.resetCounter);
    }
    a.engine.setStampConfig({ mode });
  }

  /**
   * 패널이 열린 채로 패널·툴바 바깥(범위·그림)을 누르면 패널만 닫고, 그 누름은 그대로 도구 동작으로 흘려보낸다.
   * 잡는 단계(capture)에서 보므로 표시 층이 누름을 먼저 받아도 닫힌다.
   * @param {PointerEvent} e
   */
  function closePanelOnOutsidePress(e) {
    // 스포이트로 색을 따는 누름은 그대로(따고 나면 패널이 다시 열린다)
    if ((!(panelOpen || elementPanelOpen) || eyedropperActive) && !saveMenuOpen && !saveChoiceOpen) return;
    const el = /** @type {Element | null} */ (e.target instanceof Element ? e.target : null);
    if (el?.closest('.ink-cw-panel, .ink-el-panel, .ink-el-minibar, .ink-save-popover, .ink-save-menu, [role="toolbar"]')) return;
    const closingSaveMenuOnly = (saveMenuOpen || saveChoiceOpen) && !annotTool;
    panelOpen = false;
    elementPanelOpen = false;
    overElementPanel = false;
    saveMenuOpen = false;
    saveChoiceOpen = false;
    overOpts = false;
    setEyedropperActive(false);
    if (closingSaveMenuOnly) {
      swallowPointerId = e.pointerId;
      e.stopImmediatePropagation();
      e.stopPropagation();
      e.preventDefault();
    }
  }

  function toggleStylePanel() {
    saveMenuOpen = false;
    saveChoiceOpen = false;
    elementPanelOpen = false;
    overElementPanel = false;
    if (!annotTool) {
      // 색·굵기 단추는 패널을 열라고 누르는 것 — 도구가 없으면 펜을 고르면서 패널도 연다(첫 누름에 안 열리던 것, 2026-11-28 화면 확인)
      selectTool('pen');
      panelOpen = true;
      return;
    }
    panelOpen = !panelOpen;
    if (!panelOpen) setEyedropperActive(false);
  }

  function toggleSaveMenu() {
    if (!saveMenuOpen) {
      panelOpen = false;
      elementPanelOpen = false;
      overElementPanel = false;
      saveChoiceOpen = false;
      setEyedropperActive(false);
    }
    saveMenuOpen = !saveMenuOpen;
  }

  function toggleSaveChoice() {
    if (!saveChoiceOpen) {
      panelOpen = false;
      elementPanelOpen = false;
      overElementPanel = false;
      saveMenuOpen = false;
      setEyedropperActive(false);
    }
    saveChoiceOpen = !saveChoiceOpen;
    if (!saveChoiceOpen) overOpts = false;
  }

  function closeSaveChoice() {
    saveChoiceOpen = false;
    overOpts = false;
  }

  /** 저장 메뉴 `지정 폴더에 저장`: 기존 `[저장]` 단추·Ctrl+S와 같은 명령 */
  function handleSaveDesignated() {
    closeSaveChoice();
    handleToolbarCommand('save');
  }

  /** 저장 메뉴 `다른 이름으로 저장…`: 판정·주석 합성은 Rust, 대화상자는 오버레이를 닫은 뒤 어댑터가 연다 */
  function handleSaveAs() {
    closeSaveChoice();
    flushAnnotText();
    syncCtrl.onBarrierInput({ type: 'saveAs' });
  }

  /** @param {import('@screen-ink/client').SaveImageOverride} opts */
  function handleSaveWith(opts) {
    saveMenuOpen = false;
    overOpts = false;
    flushAnnotText();
    syncCtrl.onBarrierInput({ type: 'saveWith', opts });
  }

  /**
   * @param {string} codeOrHex
   * @param {{ recordRecent?: boolean }} [opts]
   */
  function setAnnotColor(codeOrHex, { recordRecent = false } = {}) {
    const norm = normalizeColorValue(codeOrHex);
    if (!norm) return;
    const a = ensureAnnot();
    if (a) {
      a.engine.setColor(/** @type {any} */ (norm));
      a.engine.notify();
    }
    const key = annotTool && annotTool !== 'mosaic' && annotTool !== 'eraser' ? annotTool : 'pen';
    const spec = getToolSizeSpec(key);
    const prev = annotStyle.tools[key] ?? { size: spec.defaultVal };
    const recentColors =
      recordRecent || norm.startsWith('#') ? pushRecentColor(annotStyle.recentColors, norm) : annotStyle.recentColors;
    persistAnnotStyle({
      ...annotStyle,
      lastColor: norm,
      recentColors,
      tools: { ...annotStyle.tools, [key]: { ...prev, color: norm } },
    });
  }

  /** @param {number} val */
  function setAnnotSize(val) {
    const key = annotTool ?? 'pen';
    const spec = getToolSizeSpec(key);
    const clamped = clampToolSize(val, spec);
    if (key === 'mosaic') {
      annotBlock = clamped;
    } else {
      const a = ensureAnnot();
      if (a) {
        if (key === 'text') {
          a.engine.setWidth(clamped / TEXT_SIZE_MUL);
        } else if (key === 'eraser') {
          a.engine.widthPx = clamped / 3;
          a.engine.revs.active++;
        } else {
          a.engine.widthPx = clamped;
          a.engine.revs.active++;
        }
        a.engine.notify();
      }
    }
    const prev = annotStyle.tools[key] ?? { size: spec.defaultVal };
    persistAnnotStyle({
      ...annotStyle,
      tools: { ...annotStyle.tools, [key]: { ...prev, size: clamped } },
    });
  }

  /** @param {boolean} next */
  function setEyedropperActive(next) {
    const target = Boolean(next) && hasOffscreenPixels;
    if (eyedropperActive === target) return;
    eyedropperActive = target;
    if (sessionMonitors.length > 1) {
      sendCaptureInput({ type: 'command', name: target ? 'eyedropper-on' : 'eyedropper-off' });
    }
  }

  function toggleEyedropper() {
    if (!hasOffscreenPixels) return;
    setEyedropperActive(!eyedropperActive);
  }

  /** @param {'undo' | 'redo'} dir */
  function annotHistory(dir) {
    if (sessionMonitors.length > 1) {
      sendCaptureInput({ type: 'annotHistory', dir });
      return;
    }
    if (dir === 'undo') annotUndoCount += 1;
    const a = annot;
    if (!a) return;
    a.engine.runAction(dir === 'undo' ? 'd-undo' : 'd-redo');
    a.engine.notify();
  }

  /** @param {string} name */
  function handleToolbarCommand(name) {
    if (name === 'annot.undo') return annotHistory('undo');
    if (name === 'annot.redo') return annotHistory('redo');
    // 쓰던 글자를 먼저 확정 → 개수 알림이 결과 단추보다 먼저 Rust에 닿는다
    flushAnnotText();
    syncCtrl.onBarrierInput({ type: 'command', name });
  }

  /**
   * Ctrl(맥 Cmd)+휠: 현재 도구 크기 한 단계 증감.
   * @param {WheelEvent} e
   */
  function annotWheelStep(e) {
    const dir = annotSizeWheel.push(e);
    if (!dir) return;
    const key = annotTool ?? 'pen';
    const spec = getToolSizeSpec(key);
    const cur = key === 'mosaic' ? annotBlock : annotStyle.tools[key]?.size ?? spec.defaultVal;
    setAnnotSize(stepSize(cur, dir, spec, { large: e.shiftKey }));
  }

  /**
   * Rust의 부탁(주석이 있는 범위의 결과): 투명 주석 층 + 모자이크 사각형을 원본 바이트로 보낸다.
   * 주석을 쥔 창만 답한다.
   * @param {import('@screen-ink/client').CaptureCommitRequest} req
   */
  async function handleCommitRequest(req) {
    flushAnnotStyleSave();
    const mon = monitor;
    if (!mon || activeSession === null || req.session !== activeSession) return;
    if (typeof client.captureCommitAnnotated !== 'function') return;
    const sendFailed = () => {
      fireAndLog(client, 'capture.commitFailed', () => {
        return client.captureCommitAnnotated(
          { session: req.session, seq: req.seq, action: req.action, monitorId: mon.id, w: 0, h: 0, mosaics: [], failed: true },
          new Uint8Array(0),
        );
      });
    };
    const a = annot;
    if (!a || a.session !== req.session) {
      sendFailed();
      return;
    }
    flushAnnotText();
    const items = a.engine.items;
    if (!items.length) {
      annotReported = 0;
      if (typeof client.captureAnnotations === 'function') {
        sendAnnotations({
          session: a.session,
          monitorId: mon.id,
          count: 0,
        });
      }
      return; // 개수 0 알림이 먼저 갔다 — Rust가 주석 없이 낸다
    }
    try {
      const scale = mon.scale > 0 ? mon.scale : 1;
      const clipRect = sessionMonitors.length > 1
        ? (() => {
            const mb = mon.bounds;
            const x0 = Math.max(req.rect.x, mb.x);
            const y0 = Math.max(req.rect.y, mb.y);
            const x1 = Math.min(req.rect.x + req.rect.w, mb.x + mb.w);
            const y1 = Math.min(req.rect.y + req.rect.h, mb.y + mb.h);
            return { x: x0, y: y0, w: Math.max(0, x1 - x0), h: Math.max(0, y1 - y0) };
          })()
        : null;
      const out = await exportAnnotationAsync(items, {
        anchor: a.anchor,
        rect: req.rect,
        scale,
        clipRect,
        createCanvas,
      });
      if (activeSession !== req.session || annot !== a) return;
      if (out.fontFallback) {
        showFontFallbackNotice();
      }
      if (!annotSessionTracked && items.length > 0) {
        annotSessionTracked = true;
        trackUi(
          client,
          'capture_annot_used',
          summarizeCaptureAnnotations(items, {
            undoCount: annotUndoCount,
            styleChanged: annotStyleChanged,
            eyedropperUsed: annotEyedropperUsed,
          }),
        );
      }
      const attrInfo = collectDocumentAttributions(items);
      await client.captureCommitAnnotated(
        {
          session: req.session,
          seq: req.seq,
          action: req.action,
          monitorId: mon.id,
          w: out.w,
          h: out.h,
          mosaics: out.mosaics,
          ...(attrInfo.count > 0 ? { attribution: attrInfo.summary } : {}),
        },
        out.rgba,
      );
    } catch {
      if (activeSession === req.session && monitor?.id === mon.id) {
        sendFailed();
      }
    }
  }

  // ─────────────── 주황 잔상(R-CAP-26) ───────────────

  function reducedMotion() {
    try {
      return typeof matchMedia === 'function' && matchMedia('(prefers-reduced-motion: reduce)').matches;
    } catch {
      return false;
    }
  }

  function clearAfterimage() {
    if (afterimageTimer !== null) clearTimeout(afterimageTimer);
    afterimageTimer = null;
    afterimage = null;
  }

  /**
   * 확정 직후 고른 자리에 0.4초. 창은 Rust가 클릭 통과로 띄우고 400 ms 뒤 숨긴다.
   * prefers-reduced-motion: reduce면 그리지 않는다(10 §6).
   * @param {import('@screen-ink/client').AfterimageEvent} ev
   */
  function showAfterimage(ev) {
    if (!ev?.rect) return;
    if (typeof ev.monitorId === 'number' && ev.monitorId !== monitorId) return;
    // 이미 새 세션이 떠 있으면 지난 잔상은 버린다
    if (activeSession !== null && ev.session !== activeSession) return;
    clearAfterimage();
    if (reducedMotion()) return;
    const mon = monitor ?? lastMonitor;
    const css = ev.css
      ? { x: ev.css.x, y: ev.css.y, width: ev.css.w, height: ev.css.h }
      : mon && isPhysicalRectOverlappingMonitor(ev.rect, mon)
        ? physicalRectToClient(ev.rect, mon)
        : null;
    if (!css) return;
    // 고르기 화면(어둡게·툴바)이 아직 남아 있으면 걷고 잔상만
    if (activeSession !== null) clearOverlay();
    const token = ++afterimageSeq;
    const durationMs = Math.max(0, ev.durationMs ?? 400);
    afterimage = { token, flash: Boolean(ev.flash), durationMs, ...css };
    afterimageTimer = setTimeout(
      () => {
        afterimageTimer = null;
        if (afterimage?.token === token) afterimage = null;
      },
      durationMs + 40,
    );
  }

  function handleMainImgLoad() {
    if (activeSession === null || nativeFrame) return;
    const loadedAt = nowMs();
    scheduleReady(activeSession, {
      isNative: false,
      hasImage: true,
      loadMs: loadedAt - sessionReceivedAt,
      paintStartAt: loadedAt,
    });
  }

  function handleMainImgError() {
    if (activeSession === null || nativeFrame) return;
    scheduleReady(activeSession, {
      isNative: false,
      hasImage: false,
      loadMs: 0,
      paintStartAt: sessionReceivedAt,
    });
  }

  /** @param {import('@screen-ink/client').CaptureView} view */
  function onIncomingCaptureView(view) {
    if (activeSession === null || view?.session !== activeSession) return;
    const t0 = nowMs();
    const held = syncCtrl.activeGestureId > 0;
    const syncRes = syncCtrl.onServerView(view);
    if (held && syncCtrl.activeGestureId === 0) cancelSelectionPointer();
    if (!syncRes?.applied) return;
    view = syncRes.latestView ?? view;
    captureView = view;
    syncActiveMoveGrip();
    const nextView = syncCtrl.currentView ?? view;
    // 시각 상태 변화 없는 서버 에코는 optimisticView 재대입을 건너뛰어 불필요한 Svelte 재평가를 줄인다.
    if (!optimisticView || syncRes.visualChanged || visualSignatureOf(optimisticView) !== visualSignatureOf(nextView)) {
      optimisticView = nextView;
    }
    if (syncCtrl.activeGestureId > 0) {
      syncCtrl.metrics.recordRemoteApply(nowMs() - t0);
    }
    sessionAnnotCanUndo = Boolean(view.annotCanUndo);
    sessionAnnotCanRedo = Boolean(view.annotCanRedo);
    // 우클릭으로 범위를 버리면(다시 고르기) 주석도 버린다
    if (view.phase === 'hover') {
      syncedMonitorHover = false;
      if (annot) dropAnnot(true);
      else if (annotTool) applyAnnotTool(null);
    } else {
      const syncedTool = syncAnnotToolFromView(annotTool, view);
      if (syncedTool !== annotTool) applyAnnotTool(syncedTool);
    }
  }

  $effect(() => {
    const targetMonitorId = monitorId;
    let disposed = false;
    /** @type {(() => void) | null} */
    let channelOff = null;

    if (typeof client.subscribeCaptureChannel === 'function') {
      Promise.resolve(
        client.subscribeCaptureChannel(targetMonitorId, (ev) => {
          if (disposed || !ev) return;
          if (ev.kind === 'gesture' && ev.gesture) {
            syncCtrl.onServerGesture(ev.gesture);
            syncActiveMoveGrip();
            if (syncCtrl.currentView) optimisticView = syncCtrl.currentView;
          } else if (ev.kind === 'view' && ev.view) {
            onIncomingCaptureView(ev.view);
          }
        }),
      )
        .then((unsub) => {
          if (disposed) unsub?.();
          else channelOff = unsub ?? null;
        })
        .catch(() => {});
    }

    const off = client.subscribe((e) => {
      if (e.type === 'overlay') {
        flushSyncMetrics();
        // 새 세션: 지난 주석·잔상은 버린다
        dropAnnot(false);
        clearAfterimage();
        cancelPendingWork();
        releaseOffscreen();
        magSampleRect = null;
        sampleOk = false;
        rgb = [255, 255, 255];
        magnifierReady = false;
        deferredLoad = false;
        deferredLoadedSession = null;
        colorFormat = 'hex';
        metricsReportedSession = null;

        const mon = findMonitorForOverlay(e.overlay, targetMonitorId);
        if (!mon) {
          clearOverlay();
          return;
        }

        const isNative = Boolean(e.overlay.nativeFrame);
        const nextUrl = mon.frameUrl || '';
        if (imgEl && (isNative || frameUrl !== nextUrl)) {
          imgEl.removeAttribute('src');
        }
        if (loaderImgEl) {
          loaderImgEl.removeAttribute('src');
        }

        sessionReceivedAt = nowMs();
        lastMonitor = mon;
        activeSession = e.overlay.session;
        sessionKind = e.overlay.kind;
        fixedSize = e.overlay.fixedSize ?? null;
        resetCustomDrag();
        nativeFrame = isNative;
        singleSurface = Boolean(e.overlay.singleSurface);
        sessionEpoch = typeof e.overlay.epoch === 'number' ? e.overlay.epoch : 0;
        firstHighlightReportedSession = null;
        sessionHighlight = e.overlay.highlight ?? null;
        captureView = null;
        optimisticView = null;
        monitor = mon;
        sessionMonitors = Array.isArray(e.overlay.monitors) ? e.overlay.monitors : [];
        overToolbar = false;
        frameUrl = nextUrl;
        readyScheduledSession = null;
        readySentSession = null;
        capturedPointerId = null;
        activePointerId = null;
        swallowPointerId = null;
        chordCancelledPointerId = null;
        lastSentCursorPhys = null;
        syncedMonitorHover = false;
        cachedRootRect = rootEl?.getBoundingClientRect() ?? null;
        syncCtrl.resetSession({
          session: e.overlay.session,
          monitors: sessionMonitors,
          ownerMonitor: mon,
          allowLocalDrag: e.overlay.kind !== 'window',
          magnetEnabled: e.overlay.magnetEnabled ?? true,
        });
        syncActiveMoveGrip();

        if (e.overlay.cursor && isPhysicalPointInMonitor(e.overlay.cursor.x, e.overlay.cursor.y, mon)) {
          cursorPhys = { x: Math.round(e.overlay.cursor.x), y: Math.round(e.overlay.cursor.y) };
          if (sessionKind === 'fixed') customPoints = [cursorPhys];
          cursorCss = physicalToClient(e.overlay.cursor.x, e.overlay.cursor.y, mon);
        } else {
          cursorPhys = null;
          cursorCss = null;
        }

        if (isNative) {
          scheduleReady(e.overlay.session, {
            isNative: true,
            hasImage: false,
            loadMs: 0,
            paintStartAt: sessionReceivedAt,
          });
        } else if (!nextUrl) {
          scheduleReady(e.overlay.session, {
            isNative: false,
            hasImage: false,
            loadMs: 0,
            paintStartAt: sessionReceivedAt,
          });
        }

        const restored = findRestoredAnnotation(e.overlay.restoredAnnotations, mon.id);
        if (restored) {
          const baseRect = e.overlay.highlight ?? mon.bounds;
          const anchor =
            restored.anchor && typeof restored.anchor.x === 'number' && typeof restored.anchor.y === 'number'
              ? { x: restored.anchor.x, y: restored.anchor.y }
              : { x: baseRect.x, y: baseRect.y };
          const doc = restored.document;
          const engine = createInkEngine({
            docOptions: {
              ...annotDocOptions(e.overlay.session, baseRect, mon),
              pages: Array.isArray(doc.pages) ? doc.pages : undefined,
              activePage: typeof doc.activePage === 'number' ? doc.activePage : 0,
            },
            platform,
            shortcuts: shortcutRows.length ? shortcutRows : undefined,
            settings: annotEngineSettings(drawSettings),
          });
          const a = { session: e.overlay.session, engine, anchor, off: () => {} };
          annot = a;
          annotReported = itemCount(engine.doc);
          annotReportedDocRev = engine.revs.doc;
          annotReportedUndoDepth = engine.undoStack.length;
          annotReportedRedoDepth = engine.redoStack.length;
          annotCanUndo = engine.canUndo;
          annotCanRedo = engine.canRedo;
          annotEditing = Boolean(engine.editing);
          annotHasMosaic = engine.items.some((it) => it.kind === 'mosaic');
          annotColor = engine.color;
          annotWidth = engine.widthPx;
          a.off = engine.subscribe(syncAnnot);
        }
      } else if (e.type === 'capture') {
        if (e.view) {
          onIncomingCaptureView(e.view);
        }
      } else if (e.type === 'captureGesture') {
        if (e.gesture && activeSession !== null && e.gesture.session === activeSession) {
          syncCtrl.onServerGesture(e.gesture);
          syncActiveMoveGrip();
          if (syncCtrl.currentView) optimisticView = syncCtrl.currentView;
        }
      } else if (e.type === 'captureCommand') {
        if (activeSession !== null && e.session === activeSession && monitor && e.monitorId === monitor.id) {
          const command = String(e.command);
          if (command === 'magnifier-rgb' || command === 'magnifier-hex') {
            colorFormat = command === 'magnifier-rgb' ? 'rgb' : 'hex';
          } else if (command === 'eyedropper-on' || command === 'eyedropper-off') {
            eyedropperActive = command === 'eyedropper-on' && hasOffscreenPixels;
          } else if (annot?.session === activeSession && command === 'clear-redo') {
            annot.engine.redoStack = [];
            annotCanRedo = false;
            annotReportedRedoDepth = 0;
            annot.engine.notify();
          } else if (annot?.session === activeSession && (command === 'redo' || command === 'undo')) {
            if (command === 'undo') annotUndoCount += 1;
            annot.engine.runAction(command === 'redo' ? 'd-redo' : 'd-undo');
            annot.engine.notify();
          }
        }
      } else if (e.type === 'captureCommit') {
        handleCommitRequest(e.request);
      } else if (e.type === 'afterimage') {
        showAfterimage(e.afterimage);
      } else if (e.type === 'draw') {
        // 잔상 0.4초 중에 판서가 열림([판서로]·Alt+1) — 판서 화면 위에 주황 틀을 남기지 않는다
        clearAfterimage();
      } else if (e.type === 'state') {
        applyStateKeys(e.state);
        const mode = e.state?.mode;
        if (!mode || mode.mode !== 'capture') {
          clearOverlay();
        } else if (activeSession !== null && mode.session !== activeSession) {
          clearOverlay();
        }
      }
    });

    return () => {
      disposed = true;
      flushAnnotStyleSave();
      channelOff?.();
      off();
      clearOverlay();
      clearAfterimage();
      clearFontFallbackNotice();
      clearCcbyNotice();
      elementDragCleanup?.();
      elementDragCleanup = null;
      if (renderMeasureChannel) {
        renderMeasureChannel.port1.onmessage = null;
        renderMeasureChannel.port1.close();
        renderMeasureChannel.port2.close();
        renderMeasureChannel = null;
      }
    };
  });

  // 이미 브라우저 캐시에 들어 있던 이미지라 onload가 앞서 지나간 경우에도 overlayReady를 보장한다.
  $effect(() => {
    const session = activeSession;
    const isNative = nativeFrame;
    const url = frameUrl;
    const el = imgEl;
    if (
      !isNative &&
      session !== null &&
      url &&
      el &&
      el.complete &&
      el.naturalWidth > 0 &&
      readyScheduledSession !== session
    ) {
      const loadedAt = nowMs();
      scheduleReady(session, {
        isNative: false,
        hasImage: true,
        loadMs: loadedAt - sessionReceivedAt,
        paintStartAt: loadedAt,
      });
    }
  });

  // nativeFrame 늦은 읽기 이미지가 이미 캐시에 있어 onload를 놓친 경우를 처리한다.
  $effect(() => {
    const session = activeSession;
    const isNative = nativeFrame;
    const loading = deferredLoad;
    const el = loaderImgEl;
    if (
      isNative &&
      loading &&
      session !== null &&
      el &&
      el.complete &&
      el.naturalWidth > 0 &&
      deferredLoadedSession !== session
    ) {
      handleDeferredImgLoad(session);
    }
  });

  /**
   * 설정 상태에서 툴팁에 쓸 지금 키·플랫폼을 꺼낸다.
   * @param {any} state
   */
  function applyStateKeys(state) {
    if (!state) return;
    syncLang(state);
    if (typeof location !== 'undefined') {
      const qLang = new URLSearchParams(location.search).get('lang');
      if (qLang) setLang(qLang);
    }
    if (Array.isArray(state.shortcuts)) combos = comboMap(state.shortcuts);
    if (typeof state.platform === 'string') platform = state.platform === 'macos' || state.platform === 'mac' ? 'macos' : 'windows';
    // 캡처 주석: 판서 설정(색·굵기)·판서 키(실행 취소·다시 실행) + annotate.style + capture.predictPreview
    if (state.settings && typeof state.settings === 'object') {
      drawSettings = state.settings;
      saveHints = saveMenuHints(state.settings);
      // 이 화면(영역 캡처)의 「이미지 파일 저장 시」 직접 설정이 켜져 있으면 그 값, 빈 항목은 파일·저장 탭 값
      const ownOutput = state.settings['capture.outputCustom'] === true;
      const pickOutput = (/** @type {string} */ own, /** @type {string} */ base) =>
        ownOutput && state.settings[own] ? state.settings[own] : state.settings[base];
      const fmt = pickOutput('capture.format', 'output.format');
      const qual = pickOutput('capture.quality', 'output.quality');
      const scaleMode = pickOutput('capture.scaleMode', 'output.scaleMode');
      outputDefaults = {
        format: fmt === 'jpg' || fmt === 'webp' ? fmt : 'png',
        quality: qual === 'sharp' || qual === 'compact' ? qual : 'balanced',
        scaleMode: ['logical1x', 'half', 'max1920'].includes(String(scaleMode)) ? String(scaleMode) : 'native',
      };
      predictPreviewEnabled = Boolean(state.settings['capture.predictPreview']);
      const rawStyle = state.settings['annotate.style'];
      if (typeof rawStyle === 'string' && rawStyle !== lastSyncedStyleRaw) {
        lastSyncedStyleRaw = rawStyle;
        annotStyle = parseAnnotateStyle(rawStyle);
        if (annotTool === 'mosaic') {
          annotBlock = annotStyle.tools.mosaic?.size ?? annotBlock;
        } else if (annotTool && annot) {
          applyToolStyleToEngine(annotTool, annot.engine, annotStyle);
          annot.engine.notify();
        }
      }
      const rawFont = state.settings['annotate.font'];
      if (typeof rawFont === 'string' && rawFont !== lastSyncedFontRaw) {
        lastSyncedFontRaw = rawFont;
        const parsedFont = parseFontSetting(rawFont);
        annotFont = parsedFont.family;
        annotFontWeight = parsedFont.weight;
        annotRecentFonts = parsedFont.recent;
      }
    }
    if (Array.isArray(state.shortcuts)) {
      shortcutRows = state.shortcuts;
      annot?.engine.setShortcuts(state.shortcuts);
    }
  }

  $effect(() => {
    let alive = true;
    if (typeof client?.getState === 'function') {
      Promise.resolve(client.getState())
        .then((s) => {
          if (alive) applyStateKeys(s);
        })
        .catch(() => {});
    }
    return () => {
      alive = false;
    };
  });

  $effect(() => {
    if (import.meta.env.VITE_SCREEN_INK_PERF !== '1') return;
    let alive = true;
    void import('../perf/uiPerf.js').then(({ createUiPerfReporter }) => {
      if (!alive) return;
      uiPerf = createUiPerfReporter({
        scope: 'capture',
        log: (level, msg) => client.uiLog?.(level, msg),
      });
    });
    return () => {
      alive = false;
      uiPerf?.dispose();
      uiPerf = null;
    };
  });

  $effect(() => {
    if (annotTool !== 'text' || !panelOpen || systemFontsLoaded || typeof client?.systemFonts !== 'function') return;
    let alive = true;
    systemFontsLoaded = true;
    Promise.resolve(client.systemFonts())
      .then((list) => {
        if (alive && Array.isArray(list)) systemFonts = list;
      })
      .catch(() => {
        if (alive) systemFontsLoaded = false;
      });
    return () => {
      alive = false;
    };
  });

  /** @param {(import('@screen-ink/client').CaptureInput & {order?: import('@screen-ink/client').CaptureInputOrder}) | null} input */
  function sendCaptureInput(input) {
    if (!input || activeSession === null || typeof client.captureInput !== 'function') return;
    return client.captureInput(input);
  }

  function measureRootRect() {
    if (!rootEl) return cachedRootRect;
    const rect = rootEl.getBoundingClientRect();
    cachedRootRect = rect;
    viewportW = rect.width || viewportW;
    viewportH = rect.height || viewportH;
    return rect;
  }

  function flushPointerMove() {
    moveRaf = 0;
    const rafStart = nowMs();
    if (import.meta.env.VITE_SCREEN_INK_PERF === '1' && uiPerf) {
      uiPerf.flushInputOnRaf(rafStart);
    }
    const batch = pendingPointerBatch;
    const pt = pendingPointer;
    const alt = pendingPointerAlt;
    const shift = pendingPointerShift;
    const inputStartAt = pendingInputAt;
    const eventTs = pendingEventTs;
    pendingPointerBatch = [];
    pendingPointer = null;
    pendingInputAt = 0;
    pendingEventTs = 0;
    if (!pt || !monitor || activeSession === null) return;

    const rect = cachedRootRect ?? measureRootRect();
    const localX = rect ? pt.clientX - rect.left : pt.clientX;
    const localY = rect ? pt.clientY - rect.top : pt.clientY;

    cursorCss = { x: localX, y: localY };
    cursorPhys = clientToPhysical(localX, localY, monitor);

    if (eyedropperActive) {
      if (magnifierReady && (rawBgraSource || offscreenCtx)) sampleAtCursor();
      return;
    }

    const isMovingBox = syncCtrl.activeGestureId > 0 && syncCtrl.activeGrip?.kind === 'move';
    if (magnifierReady && (rawBgraSource || offscreenCtx) && !(isMovingBox && !eyedropperActive)) {
      sampleAtCursor();
    }
    if (syncCtrl.isPendingRelease) {
      return;
    }
    if (effectiveView?.phase === 'confirmed' && syncCtrl.activeGestureId === 0) {
      // 확정 유휴 상태에서는 60~144Hz 이동 IPC·샘플 배열 할당을 생략하고, 이 모니터 첫 진입 1회만 커서 위치를 알린다.
      if (!syncedMonitorHover) {
        syncedMonitorHover = true;
        lastSentCursorPhys = { x: cursorPhys.x, y: cursorPhys.y };
        syncCtrl.onBarrierInput({ type: 'move', x: cursorPhys.x, y: cursorPhys.y });
      }
      return;
    }

    const src = batch.length > 0 ? batch : [pt];
    const samples = [];
    for (const item of src) {
      const inp = toCapturePointerInput('move', item, monitor, rect);
      if (!inp) continue;
      samples.push({
        x: inp.x,
        y: inp.y,
        inside: isPhysicalPointInMonitor(inp.x, inp.y, monitor),
        shift: item.shiftKey !== undefined ? Boolean(item.shiftKey) : shift,
      });
    }
    if (samples.length > 0) {
      const lastSample = samples[samples.length - 1];
      syncedMonitorHover = true;
      lastSentCursorPhys = { x: lastSample.x, y: lastSample.y };
      syncCtrl.onPointerMoveSamples(samples, alt, shift);
      if (syncCtrl.activeGestureId > 0) {
        const v = syncCtrl.currentView;
        if (v) optimisticView = v;
        if (inputStartAt > 0) {
          syncCtrl.metrics.recordInputToPaint(nowMs() - inputStartAt);
        }
        if (eventTs > 0) {
          syncCtrl.metrics.recordEventToNextRaf(rafStart - eventTs);
        }
        if (lastDragRafAt > 0) {
          syncCtrl.metrics.recordDragFrameDelta(rafStart - lastDragRafAt, 16.67);
        }
        lastDragRafAt = rafStart;
        scheduleRenderTaskMetric(rafStart);
        if (import.meta.env.VITE_SCREEN_INK_PERF === '1' && uiPerf) {
          uiPerf.recordDragRaf(lastPerfDragRaf > 0 ? rafStart - lastPerfDragRaf : 0, nowMs() - rafStart);
          lastPerfDragRaf = rafStart;
        }
      }
    }
  }

  /** @param {PointerEvent} e */
  function customPoint(e) {
    const rect = cachedRootRect ?? measureRootRect();
    const point = clientToPhysical(e.clientX - (rect?.left ?? 0), e.clientY - (rect?.top ?? 0), monitor);
    const bounds = monitor.bounds;
    return {
      x: Math.max(bounds.x, Math.min(bounds.x + bounds.w - 1, point.x)),
      y: Math.max(bounds.y, Math.min(bounds.y + bounds.h - 1, point.y)),
    };
  }

  /** Rust가 받는 자유형 점 상한(`finish_custom_selection`)보다 하나 적게 — 손을 뗄 때 끝점을 더한다. */
  const FREEHAND_MAX_POINTS = 4095;

  function resetCustomDrag() {
    if (freehandRaf && typeof cancelAnimationFrame === 'function') cancelAnimationFrame(freehandRaf);
    freehandRaf = 0;
    freehandBuf = [];
    customPoints = [];
    customPointer = null;
  }

  function flushFreehand() {
    const t0 = import.meta.env.VITE_SCREEN_INK_PERF === '1' && uiPerf ? nowMs() : 0;
    if (import.meta.env.VITE_SCREEN_INK_PERF === '1' && uiPerf) {
      uiPerf.flushInputOnRaf(t0);
    }
    freehandRaf = 0;
    customPoints = freehandBuf.slice();
    if (import.meta.env.VITE_SCREEN_INK_PERF === '1' && uiPerf && t0 > 0) {
      uiPerf.recordDragRaf(lastPerfDragRaf > 0 ? t0 - lastPerfDragRaf : 0, nowMs() - t0);
      lastPerfDragRaf = t0;
    }
  }

  /** @param {{x: number, y: number}} point */
  function pushFreehand(point) {
    const last = freehandBuf[freehandBuf.length - 1];
    if (last && Math.hypot(point.x - last.x, point.y - last.y) < 2 * (monitor?.scale ?? 1)) return;
    // 상한에 닿으면 조용히 끊지 않고 점을 하나 걸러 솎는다(처음·끝은 남김) — 긴 경로도 끝까지 이어진다
    if (freehandBuf.length >= FREEHAND_MAX_POINTS) {
      const n = freehandBuf.length;
      freehandBuf = freehandBuf.filter((_, i) => i % 2 === 0 || i === n - 1);
    }
    freehandBuf.push(point);
    if (!freehandRaf) {
      if (typeof requestAnimationFrame === 'function') freehandRaf = requestAnimationFrame(flushFreehand);
      else flushFreehand();
    }
  }

  /** @param {PointerEvent} e */
  function moveCustomPointer(e) {
    const point = customPoint(e);
    if (!point) return;
    if (sessionKind === 'fixed') {
      customPoints = [point];
    } else if (customPointer === e.pointerId && customPoints.length) {
      if (sessionKind === 'scroll') customPoints = [customPoints[0], point];
      else pushFreehand(point);
    }
  }

  /**
   * 확정은 Rust가 세션으로 거른다(끝난 세션의 두 번째 확정은 버림) — 화면 쪽에서 잠그지 않는다(실패 시 영구 먹통 방지).
   * @param {{x: number, y: number}[]} points
   */
  function submitCustomSelection(points) {
    if (activeSession === null) return;
    sendCaptureInput({ type: 'finishCustom', session: activeSession, points });
  }

  /** @param {number} localX @param {number} localY */
  function updateGripCss(localX, localY) {
    if (confirmedClientRect && !annotTool) {
      const next = gripCursor(confirmedClientRect, localX, localY);
      if (next !== gripCss) gripCss = next;
    } else if (gripCss) {
      gripCss = '';
    }
  }

  function syncCursorBeforeBarrier() {
    if (!cursorPhys || effectiveView?.phase !== 'confirmed') return;
    if (!lastSentCursorPhys || lastSentCursorPhys.x !== cursorPhys.x || lastSentCursorPhys.y !== cursorPhys.y) {
      lastSentCursorPhys = { x: cursorPhys.x, y: cursorPhys.y };
      syncCtrl.onBarrierInput({ type: 'move', x: cursorPhys.x, y: cursorPhys.y });
    }
  }

  /** @param {PointerEvent} e */
  function handlePointerMove(e) {
    if (activeSession === null || !monitor) return;
    if (swallowPointerId !== null && e.pointerId === swallowPointerId) {
      if (e.pointerType === 'mouse' && e.buttons === 0) {
        swallowPointerId = null;
      } else {
        return;
      }
    }
    if (import.meta.env.VITE_SCREEN_INK_PERF === '1' && uiPerf) {
      uiPerf.markInput(e.timeStamp);
    }
    if (customSelection) return moveCustomPointer(e);
    const rect = cachedRootRect ?? measureRootRect();
    if (eyedropperActive) {
      pendingPointer = { clientX: e.clientX, clientY: e.clientY };
      if (!moveRaf && typeof requestAnimationFrame === 'function') {
        moveRaf = requestAnimationFrame(flushPointerMove);
      } else if (typeof requestAnimationFrame !== 'function') {
        flushPointerMove();
      }
      return;
    }
    // 주석 도구를 고른 동안 범위 밖 움직임은 고르기에 보내지 않는다(범위 안은 주석 층이 받음)
    if (shouldBlockCapturePointer(annotTool, effectiveView)) return;
    if (e.pointerType === 'mouse' && e.buttons === 0 && (syncCtrl.activeGestureId > 0 || activePointerId !== null || capturedPointerId !== null || chordCancelledPointerId !== null)) {
      if (capturedPointerId !== null) {
        try {
          rootEl?.releasePointerCapture?.(capturedPointerId);
        } catch {
          // 이미 풀림
        }
        capturedPointerId = null;
      }
      activePointerId = null;
      chordCancelledPointerId = null;
      if (syncCtrl.activeGestureId > 0) {
        handlePointerCancelOrLost(e);
      }
    }
    if (e.pointerType === 'mouse' && e.button === 2 && (e.buttons & 2) !== 0 && activePointerId !== null) {
      handlePointerDown(e);
      return;
    }
    if (activePointerId !== null && e.pointerId !== activePointerId) return;
    // 확정한 범위 위: 안 = 옮기기, 변·귀 = 늘리기·줄이기 커서(끄는 동안에는 down 시 잡은 커서를 유지한다)
    const dragging = effectiveView?.phase === 'drag' || syncCtrl.activeGestureId > 0;
    if (!dragging) {
      updateGripCss(rect ? e.clientX - rect.left : e.clientX, rect ? e.clientY - rect.top : e.clientY);
    }
    const suppressMoveIpc =
      (effectiveView?.phase === 'confirmed' && syncCtrl.activeGestureId === 0) || syncCtrl.isPendingRelease;
    if (!suppressMoveIpc) {
      if (pendingInputAt === 0) pendingInputAt = nowMs();
      if (pendingEventTs === 0 && typeof e.timeStamp === 'number' && e.timeStamp > 0) {
        pendingEventTs = e.timeStamp;
      }
      const coalesced = typeof e.getCoalescedEvents === 'function' ? e.getCoalescedEvents() : null;
      if (coalesced && coalesced.length > 0) {
        for (const ce of coalesced) {
          pendingPointerBatch.push({ clientX: ce.clientX, clientY: ce.clientY, shiftKey: ce.shiftKey });
        }
      } else {
        pendingPointerBatch.push({ clientX: e.clientX, clientY: e.clientY, shiftKey: e.shiftKey });
      }
    }
    pendingPointer = { clientX: e.clientX, clientY: e.clientY };
    pendingPointerAlt = Boolean(e.altKey);
    pendingPointerShift = Boolean(e.shiftKey);
    if (predictPreviewEnabled && syncCtrl.activeGestureId > 0 && syncCtrl.activeGrip?.kind === 'move' && typeof e.getPredictedEvents === 'function') {
      const pred = e.getPredictedEvents();
      const p0 = pred && pred.length > 0 ? pred[0] : null;
      if (p0) {
        const dx = Math.max(-24, Math.min(24, Math.round(p0.clientX - e.clientX)));
        const dy = Math.max(-24, Math.min(24, Math.round(p0.clientY - e.clientY)));
        predictOffsetCss = dx === 0 && dy === 0 ? null : { dx, dy };
      } else {
        predictOffsetCss = null;
      }
    } else if (predictOffsetCss) {
      predictOffsetCss = null;
    }
    if (!moveRaf && typeof requestAnimationFrame === 'function') {
      moveRaf = requestAnimationFrame(flushPointerMove);
    } else if (typeof requestAnimationFrame !== 'function') {
      flushPointerMove();
    }
  }

  /** @param {PointerEvent} e */
  function handlePointerDown(e) {
    if (activeSession === null || !monitor) return;
    swallowPointerId = null;
    if (customSelection) {
      if (e.button === 2) {
        e.preventDefault();
        if (customPointer !== null) {
          try {
            rootEl?.releasePointerCapture?.(customPointer);
          } catch {
            // 이미 풀림
          }
        }
        resetCustomDrag();
        sendCaptureInput({ type: 'command', name: 'cancel' });
        return;
      }
      if (e.button !== 0 || customPointer !== null) return;
      const point = customPoint(e);
      if (!point) return;
      if (sessionKind === 'fixed') {
        submitCustomSelection([point]);
      } else {
        freehandBuf = [point];
        customPoints = [point];
        customPointer = e.pointerId;
        try {
          rootEl?.setPointerCapture?.(e.pointerId);
        } catch {
          // 포인터가 이미 사라졌으면 잡지 못해도 그대로 그린다
        }
      }
      return;
    }
    if (eyedropperActive) {
      e.preventDefault();
      e.stopPropagation();
      if (e.button === 2) {
        setEyedropperActive(false);
        return;
      }
      if (e.button === 0) {
        if (!hasOffscreenPixels || (!rawBgraSource && !offscreenCtx)) {
          setEyedropperActive(false);
          return;
        }
        const rect = cachedRootRect ?? measureRootRect();
        const localX = rect ? e.clientX - rect.left : e.clientX;
        const localY = rect ? e.clientY - rect.top : e.clientY;
        cursorCss = { x: localX, y: localY };
        cursorPhys = clientToPhysical(localX, localY, monitor);
        sampleAtCursor();
        const hex = rgbToHex(rgb);
        setAnnotColor(hex, { recordRecent: true });
        annotEyedropperUsed = true;
        setEyedropperActive(false);
        panelOpen = true;
      }
      return;
    }
    if (shouldBlockCapturePointer(annotTool, effectiveView)) {
      if (e.button === 0 && annotEditing) {
        flushAnnotText();
      } else if (e.button === 2 && annotTool) {
        // 도구를 고른 동안 범위 밖 클릭은 범위를 바꾸지 않는다. 우클릭 = 도구 해제(범위 조정으로)
        e.preventDefault();
        selectTool(annotTool);
      }
      return;
    }
    const rect = cachedRootRect ?? measureRootRect();
    const input = toCapturePointerInput('down', e, monitor, rect);
    if (!input) return;
    if (e.button === 2) {
      e.preventDefault();
      if (capturedPointerId !== null || activePointerId !== null) {
        chordCancelledPointerId = capturedPointerId ?? activePointerId;
      }
      if (capturedPointerId !== null) {
        try {
          rootEl?.releasePointerCapture?.(capturedPointerId);
        } catch {
          // 이미 풀림
        }
        capturedPointerId = null;
      }
      activePointerId = null;
    }
    // 끌어서 옆 모니터로 나가도 이동·놓기를 이 창이 계속 받는다(모니터를 넘는 범위)
    if (e.button === 0) {
      if (activePointerId !== null && e.pointerId !== activePointerId) {
        if (!e.isPrimary) return;
        if (capturedPointerId !== null) {
          try {
            rootEl?.releasePointerCapture?.(capturedPointerId);
          } catch {
            // 이미 풀림
          }
          capturedPointerId = null;
        }
      }
      activePointerId = e.pointerId;
      chordCancelledPointerId = null;
      try {
        rootEl?.setPointerCapture?.(e.pointerId);
        capturedPointerId = e.pointerId;
      } catch {
        // 포인터가 이미 없어짐 — 창 안에서만 끌린다
      }
    }
    const localX = rect ? e.clientX - rect.left : e.clientX;
    const localY = rect ? e.clientY - rect.top : e.clientY;
    if (e.button === 0) {
      updateGripCss(localX, localY);
    }
    lastDragRafAt = 0;
    predictOffsetCss = null;
    cursorCss = { x: localX, y: localY };
    cursorPhys = { x: input.x, y: input.y };
    lastSentCursorPhys = { x: input.x, y: input.y };
    syncedMonitorHover = true;
    if (magnifierReady && (rawBgraSource || offscreenCtx)) {
      sampleAtCursor();
    }
    syncCtrl.onPointerDown({ x: input.x, y: input.y }, input.button, Boolean(e.altKey), Boolean(e.shiftKey));
    syncActiveMoveGrip();
    if (syncCtrl.currentView) {
      optimisticView = syncCtrl.currentView;
    }
  }

  /** @param {PointerEvent} e */
  function handlePointerUp(e) {
    if (activePointerId !== null && e.pointerId !== activePointerId) return;
    if (e.button !== 0 && e.button !== 2) return;
    finishPointerUp(e);
    // 도구가 바뀌거나 좌표가 사라져 정상 놓기를 보내지 못한 경우에도 같은 누름을 닫는다.
    if (e.button === 0 && syncCtrl.activeGestureId > 0) cancelSelectionPointer();
  }

  /** @param {PointerEvent} e */
  function finishPointerUp(e) {
    if (activeSession === null || !monitor) return;
    if (swallowPointerId !== null && e.pointerId === swallowPointerId) {
      swallowPointerId = null;
      return;
    }
    if (chordCancelledPointerId !== null && e.pointerId === chordCancelledPointerId && e.button === 0) {
      chordCancelledPointerId = null;
      return;
    }
    if (customSelection) {
      if (customPointer !== e.pointerId) return;
      try {
        rootEl?.releasePointerCapture?.(e.pointerId);
      } catch {
        // 이미 풀렸다
      }
      const point = customPoint(e);
      const start = customPoints[0];
      const path = freehandBuf;
      resetCustomDrag();
      if (point && start) {
        submitCustomSelection(sessionKind === 'scroll' ? [start, point] : [...path, point]);
      }
      return;
    }
    if (e.button === 0) {
      if (activePointerId === null && syncCtrl.activeGestureId === 0) return;
      activePointerId = null;
    }
    if (capturedPointerId === e.pointerId) {
      capturedPointerId = null;
      try {
        rootEl?.releasePointerCapture?.(e.pointerId);
      } catch {
        // 이미 풀림
      }
    }
    predictOffsetCss = null;
    lastDragRafAt = 0;
    if (shouldBlockCapturePointer(annotTool, effectiveView)) {
      gripCss = '';
      return;
    }
    if (pendingPointer) {
      if (moveRaf && typeof cancelAnimationFrame === 'function') {
        cancelAnimationFrame(moveRaf);
        moveRaf = 0;
      }
      flushPointerMove();
    }
    const rect = cachedRootRect ?? measureRootRect();
    const input = toCapturePointerInput('up', e, monitor, rect);
    if (!input) {
      gripCss = '';
      return;
    }
    lastSentCursorPhys = { x: input.x, y: input.y };
    syncCtrl.onPointerUp({ x: input.x, y: input.y }, input.button, Boolean(e.altKey), Boolean(e.shiftKey));
    syncActiveMoveGrip();
    if (syncCtrl.currentView) {
      optimisticView = syncCtrl.currentView;
    }
    const localX = rect ? e.clientX - rect.left : e.clientX;
    const localY = rect ? e.clientY - rect.top : e.clientY;
    updateGripCss(localX, localY);
    if (magnifierReady && (rawBgraSource || offscreenCtx)) {
      sampleAtCursor();
    }
  }

  /** @param {PointerEvent} [e] */
  function handlePointerCancelOrLost(e) {
    if (activeSession === null) return;
    if (swallowPointerId !== null && e?.pointerId === swallowPointerId) {
      swallowPointerId = null;
      return;
    }
    if (customSelection) {
      if (!e || customPointer === e.pointerId) {
        if (sessionKind === 'fixed') customPointer = null;
        else resetCustomDrag();
      }
      return;
    }
    // 정상 pointerup에서 capturedPointerId를 이미 비운 뒤 발생한 lostpointercapture는 취소로 보지 않는다.
    if (e?.type === 'lostpointercapture' && capturedPointerId === null) return;
    if (e?.pointerId !== undefined && activePointerId !== null && e.pointerId !== activePointerId) return;
    cancelSelectionPointer();
  }

  function cancelSelectionPointer() {
    const captured = capturedPointerId;
    capturedPointerId = null;
    if (captured !== null && rootEl?.hasPointerCapture?.(captured)) {
      rootEl.releasePointerCapture(captured);
    }
    activePointerId = null;
    chordCancelledPointerId = null;
    gripCss = '';
    predictOffsetCss = null;
    lastDragRafAt = 0;
    pendingEventTs = 0;
    pendingPointer = null;
    pendingPointerBatch = [];
    if (syncCtrl.activeGestureId > 0) {
      syncCtrl.onPointerCancelOrLost();
      syncActiveMoveGrip();
      optimisticView = captureView;
    }
  }

  /** @param {MouseEvent} e */
  function handleDblClick(e) {
    if (activeSession === null || !monitor || customSelection) return;
    if (shouldBlockCapturePointer(annotTool, effectiveView)) return; // 도구를 고른 동안 더블클릭은 복사가 아니다
    const rect = cachedRootRect ?? measureRootRect();
    const input = toCapturePointerInput('dblclick', e, monitor, rect);
    if (!input) return;
    syncCtrl.onBarrierInput(input);
  }

  /** @param {WheelEvent} e */
  function handleWheel(e) {
    if (activeSession === null || !monitor) return;
    if (customSelection) {
      e.preventDefault();
      return;
    }
    if (shouldBlockCapturePointer(annotTool, effectiveView)) {
      // 주석 중 휠: Ctrl(맥 Cmd)+휠 = 굵기·모자이크 칸, 그냥 휠은 삼킨다(확정 뒤 범위는 휠로 바뀌지 않음)
      e.preventDefault();
      if (annotTool && (e.ctrlKey || e.metaKey)) annotWheelStep(e);
      return;
    }
    const input = wheelAccum.push(e);
    if (!input) {
      e.preventDefault();
      return;
    }
    e.preventDefault();
    syncCtrl.onBarrierInput(input);
  }

  $effect(() => {
    const el = rootEl;
    if (!el) return;
    if (activeSession !== null) {
      measureRootRect();
    }
    el.addEventListener('wheel', handleWheel, { passive: false });
    return () => el.removeEventListener('wheel', handleWheel);
  });

  function handlePointerLeave() {
    if (customSelection && sessionKind === 'fixed') customPoints = [];
    gripCss = '';
    if (capturedPointerId === null && syncCtrl.activeGestureId === 0) {
      if (moveRaf && typeof cancelAnimationFrame === 'function') {
        cancelAnimationFrame(moveRaf);
        moveRaf = 0;
      }
      pendingPointer = null;
      pendingPointerBatch = [];
      pendingInputAt = 0;
    }
    cursorCss = null;
    cursorPhys = null;
    swallowPointerId = null;
    syncedMonitorHover = false;
  }

  /** @param {MouseEvent} e */
  function handleContextMenu(e) {
    if (activeSession === null) return;
    e.preventDefault();
  }

  const CAPTURE_MOD_CODES = new Set([
    'ShiftLeft',
    'ShiftRight',
    'ControlLeft',
    'ControlRight',
    'AltLeft',
    'AltRight',
    'MetaLeft',
    'MetaRight',
  ]);
  const CAPTURE_NO_REPEAT_IDS = new Set(['c-pin', 'c-copy', 'c-save', 'c-saveAs', 'c-quick', 'c-cancel']);

  /** @param {EventTarget | null} target */
  function isTextEditingTarget(target) {
    return (
      (typeof HTMLTextAreaElement !== 'undefined' && target instanceof HTMLTextAreaElement) ||
      (typeof HTMLInputElement !== 'undefined' && target instanceof HTMLInputElement) ||
      (typeof HTMLElement !== 'undefined' && target instanceof HTMLElement && target.isContentEditable)
    );
  }

  /** @param {KeyboardEvent} e */
  function handleKeydown(e) {
    if (activeSession === null) return;
    if (customSelection) {
      const action = resolveCustomSelectionKey(e, { sessionKind, combos, platform });
      if (action) {
        e.preventDefault();
        if (e.repeat) return;
        if (action === 'cancel') {
          resetCustomDrag();
          sendCaptureInput({ type: 'command', name: 'cancel' });
        } else {
          // 커서가 다른 모니터에 있으면 이 창에는 점이 없다 — 빈 점이면 Rust가 지금 OS 커서 기준으로 찍는다
          submitCustomSelection(customPoints);
        }
      }
      return;
    }
    // 주석 글자 상자 · 글꼴 검색 · contenteditable 안 키는 그 입력칸이 맡는다(Enter 복사·Esc 취소·Ctrl+V 붙여넣기로 새지 않게)
    if (isTextEditingTarget(e.target)) {
      return;
    }
    // 저장 옵션 팝오버 내부 포커스일 때는 Tab/Enter/Space가 버튼에 그대로 작동하게 두고 Esc만 팝오버를 닫는다.
    if (saveMenuOpen && e.target instanceof Element && e.target.closest('.ink-save-popover')) {
      if (e.key === 'Escape') {
        e.preventDefault();
        saveMenuOpen = false;
        overOpts = false;
      }
      return;
    }
    // 저장 메뉴 안 키(↑↓·Enter·Esc)는 메뉴가 맡는다
    if (saveChoiceOpen && e.target instanceof Element && e.target.closest('.ink-save-menu')) {
      return;
    }
    const confirmed = effectiveView?.phase === 'confirmed';
    if ((saveMenuOpen || saveChoiceOpen) && e.key === 'Escape') {
      e.preventDefault();
      saveMenuOpen = false;
      saveChoiceOpen = false;
      overOpts = false;
      return;
    }
    // 확정 후 도형 수정 키 드래그(Shift 직선·Ctrl/Cmd 사각형·Tab 타원·Ctrl+Shift 화살표) Alt+1과 동일하게 동기화
    if (confirmed && annot?.engine) {
      const modChanged = annot.engine.updateModsFromKey(e, true);
      if (modChanged && annot.engine.gesture?.kind === 'draw') {
        annot.engine.revs.active++;
        annot.engine.notify();
      }
      if (e.code === 'Tab' && !annotEditing) {
        e.preventDefault();
        return;
      }
      if (e.code && CAPTURE_MOD_CODES.has(e.code) && e.key !== 'Shift' && e.key !== 'Alt') {
        syncCtrl.onBarrierInput(toCaptureKeyInput(e));
        return;
      }
    }
    const annotKey = matchCaptureAnnotKey(e, {
      editing: annotEditing,
      panelInputFocused: elementSearchFocused || elementMiniTextFocused,
      eyedropper: eyedropperActive,
      confirmed,
      toolActive: Boolean(annotTool),
      panelOpen: toolbarShown && (panelOpen || elementPanelOpen),
      keymap: drawKeymap,
      captureKeymap,
      platform,
    });
    if (annotKey) {
      if (annotKey.type === 'commitText') {
        e.preventDefault();
        flushAnnotText();
        return;
      }
      if (annotKey.type === 'text') return;
      e.preventDefault();
      if (e.repeat && (annotKey.type === 'tool' || annotKey.type === 'stamp' || annotKey.type === 'style' || annotKey.type === 'clear' || annotKey.type === 'closePanel' || annotKey.type === 'cancelEyedropper')) {
        return;
      }
      if (annotKey.type === 'cancelEyedropper') {
        setEyedropperActive(false);
      } else if (annotKey.type === 'closePanel') {
        panelOpen = false;
        elementPanelOpen = false;
        overElementPanel = false;
      } else if (annotKey.type === 'style') {
        toggleStylePanel();
      } else if (annotKey.type === 'clear') {
        if (annot && annot.engine.items.length > 0) {
          annot.engine.runAction('d-clear');
          annot.engine.notify();
        }
      } else if (annotKey.type === 'tool') {
        selectTool(annotKey.id);
      } else if (annotKey.type === 'stamp') {
        if (annotTool !== 'element') {
          applyAnnotTool('element');
          elementPanelOpen = false;
          sendCaptureInput({ type: 'annotTool', tool: annotTool });
        }
        const a = ensureAnnot();
        if (a) {
          a.engine.setStampConfig({
            mode: a.engine.stampMode === annotKey.mode ? 'none' : annotKey.mode,
          });
        }
      } else if (annotKey.type === 'color') {
        setAnnotColor(annotKey.code);
      } else if (annotKey.type === 'size') {
        const key = annotTool ?? 'pen';
        const spec = getToolSizeSpec(key);
        const cur = key === 'mosaic' ? annotBlock : annotStyle.tools[key]?.size ?? spec.defaultVal;
        setAnnotSize(stepSize(cur, annotKey.dir, spec, { large: annotKey.large }));
      }
      return;
    }
    if (annot) {
      const route = annotKeyRoute(e, {
        editing: annotEditing,
        panelInputFocused: elementSearchFocused || elementMiniTextFocused,
        toolActive: Boolean(annotTool),
        keymap: drawKeymap,
        platform,
      });
      if (route === 'text') return;
      if (route === 'release') {
        // 선택된 텍스트가 있으면 첫 Esc = 선택 해제, 다음 Esc = 도구 해제(주석 유지), 도구가 없을 때 Esc = 캡처 취소(Rust)
        e.preventDefault();
        if (!e.repeat) {
          if (annot.engine.selection.length > 0) {
            annot.engine.selection = [];
            annot.engine.clearHover();
            annot.engine.revs.active++;
            annot.engine.notify();
          } else if (annotTool) {
            selectTool(annotTool);
          }
        }
        return;
      }
      if (!annotEditing && !annot.engine.gesture && annot.engine.selection.length > 0) {
        const primary = platform === 'macos' ? e.metaKey : e.ctrlKey;
        const otherMod = platform === 'macos' ? e.ctrlKey : e.metaKey;
        const isSelectionAction =
          (!e.ctrlKey && !e.altKey && !e.metaKey && !e.shiftKey && (e.code === 'Delete' || e.code === 'Backspace' || e.code === 'F2')) ||
          (primary && !otherMod && !e.altKey && !e.shiftKey && e.code === 'KeyD') ||
          (!e.ctrlKey && !e.altKey && !e.metaKey && (e.code === 'ArrowLeft' || e.code === 'ArrowRight' || e.code === 'ArrowUp' || e.code === 'ArrowDown'));
        if (isSelectionAction) {
          const res = annot.engine.keyDown({
            code: e.code,
            key: e.key,
            ctrlKey: e.ctrlKey,
            altKey: e.altKey,
            shiftKey: e.shiftKey,
            metaKey: e.metaKey,
            isComposing: e.isComposing,
            keyCode: e.keyCode,
            repeat: e.repeat,
            t: e.timeStamp,
          });
          if (res.handled) {
            e.preventDefault();
            return;
          }
        }
      }
      if (route === 'undo' || route === 'redo') {
        const canAnnotUndo = sessionMonitors.length > 1 ? sessionAnnotCanUndo : annotCanUndo;
        if (
          route === 'undo' &&
          !annotTool &&
          !annotEditing &&
          !canAnnotUndo &&
          effectiveView?.phase === 'confirmed'
        ) {
          // 주석 도구가 비활성이며 주석 되돌리기가 없을 때는 확정 영역(Ctrl+Z) 되돌리기로 전달한다.
          e.preventDefault();
        } else {
          e.preventDefault();
          annotHistory(route);
          return;
        }
      } else if (route === 'swallow') {
        e.preventDefault();
        return;
      }
    }
    const gestureBusy = syncCtrl.activeGestureId > 0 || effectiveView?.phase === 'drag';
    if (e.key === 'Shift') {
      if (e.repeat) return;
      syncCtrl.onShiftChange(true);
      if (syncCtrl.currentView) optimisticView = syncCtrl.currentView;
      if (gestureBusy) return;
    }
    if (e.key === 'Alt') {
      if (e.repeat) return;
      syncCtrl.onAltChange(true);
      if (syncCtrl.currentView) optimisticView = syncCtrl.currentView;
      if (gestureBusy) return;
    }
    if (shouldPreventCaptureKey(e, { combos, platform })) {
      e.preventDefault();
    }
    if (e.repeat) {
      const combo = eventToCombo(e, platform);
      const capId = combo ? captureKeymap.get(combo) : null;
      if (capId && CAPTURE_NO_REPEAT_IDS.has(capId)) return;
    }
    syncCursorBeforeBarrier();
    syncCtrl.onBarrierInput(toCaptureKeyInput(e));
  }

  /** @param {KeyboardEvent} e */
  function handleWindowKeyup(e) {
    if (activeSession === null) return;
    if (annot?.engine) {
      const modChanged = annot.engine.updateModsFromKey(e, false);
      if (modChanged && annot.engine.gesture?.kind === 'draw') {
        annot.engine.revs.active++;
        annot.engine.notify();
      }
    }
    if (e.key === 'Alt') {
      syncCtrl.onAltChange(false);
      if (syncCtrl.currentView) optimisticView = syncCtrl.currentView;
    }
    if (e.key === 'Shift') {
      syncCtrl.onShiftChange(false);
      if (syncCtrl.currentView) optimisticView = syncCtrl.currentView;
    }
  }

  function handleWindowBlur() {
    if (activeSession === null) return;
    // Alt+Tab·알림 등으로 창이 포커스를 잃으면 그리던 자유형·스크롤 드래그만 버린다(오버레이는 그대로, 다시 그리면 됨)
    if (customSelection && customPointer !== null && sessionKind !== 'fixed') resetCustomDrag();
    wheelAccum.reset();
    if (capturedPointerId !== null) {
      try {
        rootEl?.releasePointerCapture?.(capturedPointerId);
      } catch {
        // 이미 풀림
      }
      capturedPointerId = null;
    }
    activePointerId = null;
    swallowPointerId = null;
    chordCancelledPointerId = null;
    syncedMonitorHover = false;
    if (annot?.engine) {
      const modChanged = annot.engine.updateModsFromKey(
        { code: 'Tab', shiftKey: false, ctrlKey: false, altKey: false, metaKey: false },
        false,
      );
      if (modChanged) annot.engine.notify();
    }
    syncCtrl.onAltChange(false);
    syncCtrl.onShiftChange(false);
    predictOffsetCss = null;
    if (syncCtrl.activeGestureId > 0) {
      syncCtrl.onPointerCancelOrLost();
      syncActiveMoveGrip();
      optimisticView = captureView;
    }
  }

  function handleResize() {
    if (typeof window === 'undefined') return;
    viewportW = window.innerWidth;
    viewportH = window.innerHeight;
    if (rootEl) cachedRootRect = rootEl.getBoundingClientRect();
  }

  /** 확정한 범위 위 커서 모양(selectionGrip.js) */
  let gripCss = $state('');
  let confirmedClientRect = $derived.by(() => {
    if (customSelection) return null;
    if (activeFrame?.state === 'confirmed') return activeFrame.unclipped ?? activeFrame;
    if (effectiveView?.phase === 'confirmed' && effectiveView?.rect && monitor) {
      return physicalRectToClient(effectiveView.rect, monitor);
    }
    return null;
  });
  $effect(() => {
    const rect = confirmedClientRect;
    const tool = annotTool;
    const dragging = effectiveView?.phase === 'drag' || syncCtrl.activeGestureId > 0;
    const curGrip = untrack(() => gripCss);
    if (!rect || tool) {
      if (!dragging && curGrip) gripCss = '';
      return;
    }
    const curPos = untrack(() => cursorCss);
    if (!dragging && curPos) {
      const next = gripCursor(rect, curPos.x, curPos.y);
      if (next !== curGrip) gripCss = next;
    }
  });

  /** 사용자 지정 선택 모양: SVG 경로 + 물리 px 사각형(크기 배지) + 화면 좌표 사각형(배지 위치). */
  let customShape = $derived.by(() => {
    if (!customSelection || !monitor || !customPoints.length) return null;
    const bounds = monitor.bounds;
    /** @param {{x: number, y: number, w: number, h: number}} r */
    const box = (r) => {
      const a = physicalToClient(r.x, r.y, monitor);
      const b = physicalToClient(r.x + r.w, r.y + r.h, monitor);
      return { rect: r, client: { x: a.x, y: a.y, w: b.x - a.x, h: b.y - a.y }, path: `M${a.x} ${a.y}H${b.x}V${b.y}H${a.x}Z` };
    };
    if (sessionKind === 'fixed' && fixedSize) {
      const rect = computeFixedCaptureRect(customPoints[0], fixedSize, bounds);
      return rect ? box(rect) : null;
    }
    if (sessionKind === 'scroll' && customPoints.length === 2) {
      // Rust `PhysRect::spanning`처럼 끝점을 포함한다(미리보기와 결과가 1 px까지 같게)
      const [p, q] = customPoints;
      return box({ x: Math.min(p.x, q.x), y: Math.min(p.y, q.y), w: Math.abs(p.x - q.x) + 1, h: Math.abs(p.y - q.y) + 1 });
    }
    if (sessionKind === 'freehand' && customPoints.length > 1) {
      const path = 'M' + customPoints.map((p) => {
        const cx = Math.max(bounds.x, Math.min(bounds.x + bounds.w - 1, p.x));
        const cy = Math.max(bounds.y, Math.min(bounds.y + bounds.h - 1, p.y));
        const c = physicalToClient(cx, cy, monitor);
        return `${c.x} ${c.y}`;
      }).join('L') + 'Z';
      return { rect: null, client: null, path };
    }
    return null;
  });

  let customPath = $derived(customShape?.path ?? '');
  /** 고정 영역·스크롤은 저장될 물리 픽셀 크기를 보여 준다(고정 영역 크기 단위·스크롤 최소 크기 판단용). */
  let customBadgeText = $derived(customShape?.rect ? formatSizeBadge(customShape.rect) : '');
  let customBadgePos = $derived(
    computeCustomBadgePosition(customShape?.client, { w: viewportW, h: viewportH }, customBadgeText),
  );
  let customLiveText = $derived.by(() => {
    if (!customSelection || activeSession === null) return '';
    if (sessionKind === 'fixed' && fixedSize) {
      const badge = formatSizeBadge({ w: fixedSize[0], h: fixedSize[1] });
      return badge ? `${t('page.capture.fixedTitle')} ${badge}` : t('page.capture.fixedTitle');
    }
    if (sessionKind === 'freehand') return t('tray.capture.freehand');
    if (sessionKind === 'scroll') return t('tray.capture.scroll');
    return '';
  });

  let activeFrame = $derived.by(() => {
    if (customSelection) return null;
    if (selection) {
      return {
        x: selection.x,
        y: selection.y,
        width: selection.width,
        height: selection.height,
        state: selection.state ?? 'picking',
        instant: false,
      };
    }
    return resolveCaptureFrame(effectiveView, sessionHighlight, monitor);
  });
  let displayFrame = $derived.by(() => {
    if (!activeFrame) return null;
    if (!predictPreviewEnabled || !predictOffsetCss || effectiveView?.phase !== 'drag') return activeFrame;
    let nextX = activeFrame.x + predictOffsetCss.dx;
    let nextY = activeFrame.y + predictOffsetCss.dy;
    if (activeFrame.x >= 0 && activeFrame.x + activeFrame.width <= viewportW) {
      nextX = Math.max(0, Math.min(Math.max(0, viewportW - activeFrame.width), nextX));
    }
    if (activeFrame.y >= 0 && activeFrame.y + activeFrame.height <= viewportH) {
      nextY = Math.max(0, Math.min(Math.max(0, viewportH - activeFrame.height), nextY));
    }
    return {
      ...activeFrame,
      x: nextX,
      y: nextY,
    };
  });

  let showScrim = $derived(!nativeFrame || singleSurface);
  let activeGuides = $derived(resolveMonitorGuides(effectiveView?.guides, monitor));
  // 숨은 "인식 근거 보기"(capture.evidence)
  let evidence = $derived(evidenceBoxes(effectiveView?.evidence, monitor));

  // 선택 툴바(R-CAP-27): 확정한 범위의 오른쪽 아래 귀가 있는 모니터에만
  let toolbarOwnerMatch = $derived(
    Boolean(
      monitor &&
        activeFrame &&
        effectiveView?.rect &&
        toolbarOwner(effectiveView.rect, sessionMonitors.length ? sessionMonitors : [monitor]) === monitor.id,
    ),
  );
  let toolbarShown = $derived(Boolean(effectiveView?.phase === 'confirmed' && toolbarOwnerMatch));
  let toolbarMounted = $state(false);
  $effect.pre(() => {
    if (toolbarShown) {
      toolbarMounted = true;
    } else if (activeSession === null || effectiveView?.phase === 'hover' || !toolbarOwnerMatch) {
      toolbarMounted = false;
    }
    if (!toolbarShown) {
      overToolbar = false;
      overOpts = false;
    }
  });
  let toolbarTips = $derived.by(() => {
    /** @type {Record<string, string>} */
    const tips = {};
    const dragWord = t('pdf.key.drag');
    for (const item of [...TOOLBAR_ACTIONS, ...TOOLBAR_HISTORY]) {
      tips[item.id] = toolbarTooltip(item, combos, platform, item.labelKey ? t(item.labelKey) : item.label);
    }
    for (const tool of TOOLBAR_ANNOTATE_TOOLS) {
      tips[tool.id] = toolbarTooltip(tool, combos, platform, tool.labelKey ? t(tool.labelKey) : tool.label, { dragWord });
    }
    tips[TOOLBAR_STYLE_TRIGGER.id] = toolbarTooltip(
      TOOLBAR_STYLE_TRIGGER,
      combos,
      platform,
      t(TOOLBAR_STYLE_TRIGGER.labelKey),
    );
    return tips;
  });
  /** @type {{ w: number, h: number }} */
  let toolbarSize = $derived({
    w: toolbarW || estimateToolbarWidth([TOOLBAR_ANNOTATE_TOOLS, [TOOLBAR_STYLE_TRIGGER], TOOLBAR_HISTORY, TOOLBAR_ACTIONS]),
    h: toolbarH || 40,
  });
  let toolbarPos = $derived(
    toolbarShown && activeFrame
      ? placeToolbar(activeFrame, { w: viewportW, h: viewportH }, toolbarSize, {
          avoidRects: topIslandRect && !islandAtBottom ? [topIslandRect] : [],
        })
      : /** @type {{ x: number, y: number, side: 'below' | 'above' | 'inside' }} */ ({ x: 0, y: 0, side: 'below' }),
  );
  // 색·굵기 패널(R2-FIX-11): 고른 도구 단추 위에 붙는 작은 카드
  let activeToolSize = $derived.by(() => {
    const key = annotTool ?? 'pen';
    const spec = getToolSizeSpec(key);
    if (key === 'mosaic') return clampToolSize(annotBlock, spec);
    return clampToolSize(annotStyle.tools[key]?.size ?? spec.defaultVal, spec);
  });
  let activeToolColor = $derived.by(() => {
    const key = annotTool ?? 'pen';
    if (key === 'mosaic' || key === 'eraser') return annotStyle.lastColor;
    return annotStyle.tools[key]?.color ?? annotColor ?? annotStyle.lastColor;
  });
  let effectiveFont = $derived(annotFontPreview?.family ?? annotFont);
  let effectiveFontWeight = $derived(annotFontPreview?.weight ?? annotFontWeight);
  let frameVariant = $derived(selectionFrameVariant(sessionKind));
  let frameRadius = $derived(
    frameVariant === 'window' ? windowCornerRadius(platform, activeFrame ?? undefined) : undefined,
  );
  let topIslandRect = $derived(computeTopIslandRect({ w: viewportW, h: viewportH }, monitor));
  let islandBodyRect = $derived(
    computeTopIslandRect({ w: viewportW, h: viewportH }, monitor, {
      width: 520,
      height: 68,
      topOffset: 14,
    }),
  );
  let islandAtBottom = $derived(Boolean(activeFrame && islandBodyRect && rectsOverlap(activeFrame, islandBodyRect)));
  // 섬이 아래에 붙으면 그 안내 카드가 요소 패널 아래쪽을 덮지 않게 패널이 피할 자리
  let bottomIslandRect = $derived(islandAtBottom ? computeBottomIslandRect({ w: viewportW, h: viewportH }, monitor) : null);
  let workTopPx = $derived.by(() => {
    if (!monitor?.bounds || !monitor?.work) return 0;
    const scale = monitor.scale > 0 ? monitor.scale : 1;
    return Math.max(0, (monitor.work.y - monitor.bounds.y) / scale);
  });
  let panelAvoidRects = $derived(topIslandRect ? [topIslandRect] : []);
  let optsPos = $derived(
    toolbarShown && panelOpen && annotTool
      ? placeToolOptions(
          toolbarPos,
          toolbarSize,
          { w: optsW || 284, h: optsH || 216 },
          { w: viewportW, h: viewportH },
          toolbarAnchorX,
          { avoidRects: panelAvoidRects, selection: activeFrame },
        )
      : /** @type {{ x: number, y: number, side: 'above' | 'below', arrowX: number, showArrow: boolean }} */ ({
          x: 0,
          y: 0,
          side: 'below',
          arrowX: 0,
          showArrow: false,
        }),
  );
  let saveOptsPos = $derived(
    toolbarShown && saveMenuOpen
      ? placeToolOptions(
          toolbarPos,
          toolbarSize,
          { w: saveOptsW || 248, h: saveOptsH || 176 },
          { w: viewportW, h: viewportH },
          saveAnchorX,
          { avoidRects: panelAvoidRects, selection: activeFrame },
        )
      : /** @type {{ x: number, y: number, side: 'above' | 'below', arrowX: number, showArrow: boolean }} */ ({
          x: 0,
          y: 0,
          side: 'below',
          arrowX: 0,
          showArrow: false,
        }),
  );
  // 저장 메뉴: 저장 단추 바로 위/아래에만 붙는다(색·굵기 패널처럼 범위를 피해 멀리 가지 않음)
  let saveChoicePos = $derived(
    toolbarShown && saveChoiceOpen
      ? placeSaveMenu(toolbarPos, toolbarSize, { w: saveChoiceW || 212, h: saveChoiceH || 96 }, { w: viewportW, h: viewportH }, saveMainAnchorX, {
          avoidRects: panelAvoidRects,
        })
      : /** @type {{ x: number, y: number, side: 'above' | 'below', arrowX: number }} */ ({ x: 0, y: 0, side: 'above', arrowX: 24 }),
  );
  let saveCanScale1x = $derived.by(() => {
    const r = effectiveView?.rect ?? sessionHighlight;
    if (!r || !(r.w > 0) || !(r.h > 0) || !monitor || !(monitor.scale > 1.01)) return false;
    const hit = sessionMonitors.filter((m) => {
      const b = m?.bounds;
      return b && r.x < b.x + b.w && r.x + r.w > b.x && r.y < b.y + b.h && r.y + r.h > b.y;
    });
    if (hit.length <= 1) return (hit[0]?.scale ?? monitor.scale) > 1.01;
    const first = hit[0].scale ?? 1;
    return first > 1.01 && hit.every((m) => Math.abs((m.scale ?? 1) - first) <= 0.01);
  });
  let sizeBadgeRect = $derived(effectiveView ? effectiveView.rect : sessionHighlight);
  let sizeBadgeText = $derived(activeFrame && sizeBadgeRect ? formatSizeBadge(sizeBadgeRect) : '');
  // 매 프레임 offsetWidth 측정으로 인한 리플로우를 막기 위해 고정폭 글자 길이로 폭을 추산한다.
  let badgeSize = $derived.by(() => {
    if (!sizeBadgeText) return { w: 92, h: 24 };
    let w = 18;
    for (let i = 0; i < sizeBadgeText.length; i++) {
      const code = sizeBadgeText.charCodeAt(i);
      w += code >= 0xac00 && code <= 0xd7af ? 11.2 : 6.6;
    }
    return { w: Math.ceil(w), h: 24 };
  });
  let sizeBadgePos = $derived(
    displayFrame
      ? placeSizeBadge(
          displayFrame,
          { w: viewportW, h: viewportH },
          badgeSize,
          frameVariant === 'window'
            ? {
                corner: 'top-right',
                avoidRects: toolbarShown
                  ? [...panelAvoidRects, { x: toolbarPos.x, y: toolbarPos.y, w: toolbarSize.w, h: toolbarSize.h }]
                  : panelAvoidRects,
              }
            : {
                avoidRects: toolbarShown
                  ? [{ x: toolbarPos.x, y: toolbarPos.y, w: toolbarSize.w, h: toolbarSize.h }]
                  : [],
              },
        )
      : { x: 0, y: 0, inside: false },
  );
  let stageHint = $derived(
    resolveCaptureStageHint({
      phase: effectiveView?.phase ?? 'hover',
      annotTool,
      eyedropperActive,
      islandAtBottom,
      toolbarAtBottom: toolbarShown && toolbarPos.y > viewportH - 96,
      workTopPx,
    }),
  );
  let stageHintText = $derived.by(() => {
    if (!stageHint) return '';
    if (stageHint.key === 'capture.hint.confirmed') {
      const copyKey = formatComboReadable(combos['c-copy'] || 'Enter', platform) || 'Enter';
      return t('capture.hint.confirmed', { copyKey });
    }
    return t(stageHint.key);
  });
  // 주석 층: 이 창 주석이 있고 범위가 정해진 동안(다시 끄는 중에도 같은 화면 자리에 남아 지금 범위로 잘린다)
  let annotVisible = $derived(
    Boolean(annot && annot.session === activeSession && monitor && activeFrame && (effectiveView?.phase === 'confirmed' || effectiveView?.phase === 'drag')),
  );
  let annotAnchorCss = $derived(annot && monitor ? anchorToCss(annot.anchor, monitor) : { x: 0, y: 0 });
  let mosaicOriginDoc = $derived.by(() => {
    if (!annot || !monitor) return { x: 0, y: 0 };
    const scale = monitor.scale > 0 ? monitor.scale : 1;
    return {
      x: (monitor.bounds.x - annot.anchor.x) / scale,
      y: (monitor.bounds.y - annot.anchor.y) / scale,
    };
  });

  $effect(() => {
    const sess = activeSession;
    const mon = monitor;
    const isSingle = singleSurface;
    const hasFrame = Boolean(activeFrame);
    const hasView = Boolean(captureView);
    const seq = effectiveView?.seq ?? 0;
    if (!isSingle || sess === null || !mon || !hasFrame || !hasView || firstHighlightReportedSession === sess) return;
    firstHighlightReportedSession = sess;
    const sendApplied = () => {
      firstHighlightRaf = 0;
      if (activeSession !== sess) return;
      sendCaptureInput({ type: 'sceneApplied', session: sess, monitorId: mon.id, seq, kind: 'firstHighlight' });
    };
    if (typeof requestAnimationFrame === 'function') {
      firstHighlightRaf = requestAnimationFrame(sendApplied);
    } else {
      sendApplied();
    }
  });

  let movingSelection = $derived(effectiveView?.phase === 'drag' && activeMoveGrip);
  let magnifierVisible = $derived(
    Boolean(
      !customSelection &&
        magnifierReady &&
        cursorCss &&
        cursorPhys &&
        (!annotTool || eyedropperActive) &&
        !(toolbarShown && (overToolbar || overOpts || overElementPanel || saveMenuOpen || saveChoiceOpen)) &&
        (!movingSelection || eyedropperActive),
    ),
  );
  let canSampleColor = $derived(sessionKind === 'region' && magnifierVisible && sampleOk);
  $effect(() => {
    if (!canSampleColor || activeSession === null || !monitor) return;
    const session = activeSession;
    const monitorId = monitor.id;
    const captureClient = /** @type {typeof client & {captureInput(input: {type:'magnifierReady', session:number, monitorId:number, ready:boolean}): Promise<void>}} */ (client);
    /** @param {boolean} ready */
    const report = (ready) => captureClient.captureInput({ type: 'magnifierReady', session, monitorId, ready });
    void report(true);
    return () => {
      if (activeSession === session) void report(false);
    };
  });

  let magBoxW = $derived(colorFormat === 'rgb' ? 214 : 186);
  let magPos = $derived(
    cursorCss
      ? computeMagnifierPosition(cursorCss.x, cursorCss.y, viewportW, viewportH, magBoxW, 111)
      : { x: 0, y: 0, flipX: false, flipY: false },
  );
</script>

<svelte:window onkeydown={handleKeydown} onkeyup={handleWindowKeyup} onblur={handleWindowBlur} onresize={handleResize} />

{#if activeSession !== null && monitor}
  <div
    bind:this={rootEl}
    class="ink-overlay {className}"
    data-kind={sessionKind}
    data-session={activeSession}
    data-phase={effectiveView?.phase ?? 'hover'}
    data-native-frame={nativeFrame ? 'true' : undefined}
    data-single-surface={singleSurface ? 'true' : undefined}
    data-annot-tool={annotTool ?? undefined}
    data-eyedropper={eyedropperActive ? 'true' : undefined}
    style:cursor={overlayGripCursor(
      activeFrame?.state ?? (confirmedClientRect ? 'confirmed' : undefined),
      annotTool,
      eyedropperActive,
      toolbarShown && (overToolbar || overOpts || overElementPanel) ? '' : gripCss,
      effectiveView?.phase === 'drag',
    )}
    role="application"
    aria-label={t('capture.overlay.label')}
    onpointerdown={handlePointerDown}
    onpointerdowncapture={closePanelOnOutsidePress}
    onpointermove={handlePointerMove}
    onpointerup={handlePointerUp}
    onpointercancel={handlePointerCancelOrLost}
    onlostpointercapture={handlePointerCancelOrLost}
    onpointerleave={handlePointerLeave}
    ondblclick={handleDblClick}
    oncontextmenu={handleContextMenu}
  >
    {#if !nativeFrame && frameUrl}
      <img
        bind:this={imgEl}
        class="ink-overlay-img"
        src={frameUrl}
        crossorigin="anonymous"
        alt=""
        decoding="sync"
        draggable="false"
        onload={handleMainImgLoad}
        onerror={handleMainImgError}
      />
    {/if}

    {#if nativeFrame && deferredLoad && frameUrl}
      <img
        bind:this={loaderImgEl}
        class="ink-overlay-loader"
        src={frameUrl}
        crossorigin="anonymous"
        alt=""
        decoding="async"
        aria-hidden="true"
        onload={() => handleDeferredImgLoad(activeSession)}
        onerror={() => handleDeferredImgError(activeSession)}
      />
    {/if}

    {#if customSelection}
      <svg class="ink-custom-selection" aria-hidden="true">
        <path d={`M-99999 -99999H99999V99999H-99999Z ${customPath}`} fill-rule="evenodd" />
        {#if customPath}<path class="ink-custom-outline" d={customPath} />{/if}
      </svg>
      {#if customBadgeText}
        <div
          class="ink-size-badge ink-mono"
          data-variant="region"
          style:transform={`translate3d(${customBadgePos.x}px, ${customBadgePos.y}px, 0)`}
          aria-hidden="true"
        >
          {customBadgeText}
        </div>
      {/if}
      {#if customLiveText}
        <div class="ink-sr-only" role="status" aria-live="polite" aria-atomic="true">
          {customLiveText}
        </div>
      {/if}
    {:else if displayFrame}
      <SelectionFrame
        x={displayFrame.x}
        y={displayFrame.y}
        width={displayFrame.width}
        height={displayFrame.height}
        state={displayFrame.state}
        variant={frameVariant}
        radius={frameRadius}
        instant={displayFrame.instant}
        scrim={showScrim}
        edges={displayFrame.a1?.edges}
        corners={displayFrame.a1?.corners}
        globalWidth={displayFrame.a1?.globalWidth}
        globalHeight={displayFrame.a1?.globalHeight}
        midX={displayFrame.a1?.midX}
        midY={displayFrame.a1?.midY}
        viewportWidth={viewportW}
        viewportHeight={viewportH}
        bump={effectiveView?.phase === 'hover' ? (effectiveView.edgeBump ?? 0) : 0}
        bumpDir={effectiveView?.edgeDir ?? 0}
      />
    {:else if showScrim}
      <div class="ink-overlay-scrim" aria-hidden="true"></div>
    {/if}

    {#if annotVisible && annot && monitor && displayFrame}
      <AnnotateLayer
        engine={annot.engine}
        tool={eyedropperActive ? null : annotTool}
        frame={displayFrame}
        anchorCss={annotAnchorCss}
        scale={monitor.scale > 0 ? monitor.scale : 1}
        {platform}
        mosaicBlock={annotBlock}
        mosaicImage={rawBgraSource ?? offscreenCanvas}
        mosaicOriginX={mosaicOriginDoc.x}
        mosaicOriginY={mosaicOriginDoc.y}
        fontFamily={effectiveFont}
        fontWeight={effectiveFontWeight}
        liveClip={effectiveView?.phase === 'drag'}
        onFontFallback={showFontFallbackNotice}
        onRightClick={() => annotTool && selectTool(annotTool)}
        onElementTextFocusChange={(f) => (elementMiniTextFocused = f)}
        onCopyAttribution={() => showCcbyNotice(t('elements.ccby.copied'))}
      />
    {/if}

    {#if activeGuides.length > 0}
      <svg class="ink-overlay-guides" aria-hidden="true">
        {#each activeGuides as g, i (i)}
          <line
            x1={g.x1}
            y1={g.y1}
            x2={g.x2}
            y2={g.y2}
            stroke="var(--ink-guide)"
            stroke-width="1"
            shape-rendering="crispEdges"
          />
        {/each}
      </svg>
    {/if}

    {#if evidence.length > 0}
      <svg class="ink-overlay-evidence" aria-hidden="true" data-evidence={evidence.length}>
        {#each evidence as b, i (i)}
          <rect
            x={b.x + 0.5}
            y={b.y + 0.5}
            width={Math.max(0, b.width - 1)}
            height={Math.max(0, b.height - 1)}
            fill="none"
            stroke={b.color}
            stroke-width={b.current ? 2 : 1}
            stroke-dasharray={b.hidden ? '4 3' : undefined}
          />
          <text class="ink-overlay-evidence-tag" x={b.x + 4} y={b.y + 13} fill={b.color}>{b.tag}</text>
        {/each}
      </svg>
    {/if}

    {#if sizeBadgeText}
      <div
        class="ink-size-badge ink-mono"
        data-variant={frameVariant}
        data-inside={sizeBadgePos.inside ? 'true' : undefined}
        data-dragging={effectiveView?.phase === 'drag' ? 'true' : undefined}
        style:transform={`translate3d(${sizeBadgePos.x}px, ${sizeBadgePos.y}px, 0)`}
        aria-hidden="true"
      >
        {sizeBadgeText}
      </div>
    {/if}

    {#if toolbarMounted}
      <CaptureToolbar
        hidden={!toolbarShown}
        actions={TOOLBAR_ACTIONS}
        tools={TOOLBAR_ANNOTATE_TOOLS}
        history={TOOLBAR_HISTORY}
        activeTool={annotTool}
        {panelOpen}
        {saveMenuOpen}
        {saveChoiceOpen}
        activeColor={activeToolColor}
        activeSize={activeToolSize}
        activeFont={effectiveFont}
        activeFontWeight={effectiveFontWeight}
        isMarker={annotTool === 'marker'}
        canUndo={sessionMonitors.length > 1 ? sessionAnnotCanUndo : annotCanUndo}
        canRedo={sessionMonitors.length > 1 ? sessionAnnotCanRedo : annotCanRedo}
        tooltips={toolbarTips}
        x={toolbarPos.x}
        y={toolbarPos.y}
        bind:width={toolbarW}
        bind:height={toolbarH}
        onHover={(v) => (overToolbar = v)}
        onAnchorChange={(cx) => (toolbarAnchorX = cx)}
        onSaveAnchorChange={(cx) => (saveAnchorX = cx)}
        onSaveMainAnchorChange={(cx) => (saveMainAnchorX = cx)}
        onStyleToggle={toggleStylePanel}
        onSaveMenuToggle={toggleSaveMenu}
        onSaveChoiceToggle={toggleSaveChoice}
        onTool={selectTool}
        onCommand={handleToolbarCommand}
      />
      {#if toolbarShown && saveChoiceOpen}
        <SaveMenu
          x={saveChoicePos.x}
          y={saveChoicePos.y}
          side={saveChoicePos.side}
          arrowX={saveChoicePos.arrowX}
          designated={saveHints.designated}
          designatedTitle={saveHints.designatedTitle}
          recent={saveHints.recent}
          recentTitle={saveHints.recentTitle}
          designatedKey={formatComboReadable(combos['c-save'] ?? '', platform)}
          saveAsKey={formatComboReadable(combos['c-saveAs'] ?? '', platform)}
          bind:boxWidth={saveChoiceW}
          bind:boxHeight={saveChoiceH}
          onSaveDesignated={handleSaveDesignated}
          onSaveAs={handleSaveAs}
          onClose={closeSaveChoice}
          onHover={(v) => (overOpts = v)}
        />
      {/if}
      {#if toolbarShown && saveMenuOpen}
        <SaveOptionsPopover
          format={/** @type {'png'|'jpg'|'webp'} */ (outputDefaults.format)}
          quality={/** @type {'sharp'|'balanced'|'compact'} */ (outputDefaults.quality)}
          scaleMode={/** @type {import('@screen-ink/client').ImageScaleMode} */ (outputDefaults.scaleMode)}
          canScale1x={saveCanScale1x}
          x={saveOptsPos.x}
          y={saveOptsPos.y}
          side={saveOptsPos.side}
          arrowX={saveOptsPos.arrowX}
          showArrow={saveOptsPos.showArrow}
          bind:boxWidth={saveOptsW}
          bind:boxHeight={saveOptsH}
          onSaveWith={handleSaveWith}
          onClose={() => {
            saveMenuOpen = false;
            overOpts = false;
          }}
          onHover={(v) => (overOpts = v)}
        />
      {/if}
      {#if toolbarShown && panelOpen && annotTool}
        <ColorWidthPanel
          toolId={annotTool}
          color={activeToolColor}
          size={activeToolSize}
          recentColors={annotStyle.recentColors}
          font={annotFont}
          fontWeight={annotFontWeight}
          recentFonts={annotRecentFonts}
          {systemFonts}
          {eyedropperActive}
          showEyedropper={hasOffscreenPixels}
          displayScale={monitor.scale > 0 ? monitor.scale : 1}
          zoomScale={1}
          x={optsPos.x}
          y={optsPos.y}
          side={optsPos.side}
          arrowX={optsPos.arrowX}
          showArrow={optsPos.showArrow}
          avoidRects={panelAvoidRects}
          bind:boxWidth={optsW}
          bind:boxHeight={optsH}
          onColor={setAnnotColor}
          onSize={setAnnotSize}
          onFont={setAnnotFont}
          onFontPreview={handleFontPreview}
          onEyedropper={toggleEyedropper}
          onHover={(v) => (overOpts = v)}
        />
      {/if}
      {#if toolbarShown && elementPanelOpen}
        <ElementPanel
          {client}
          open={true}
          viewport={{ w: viewportW, h: viewportH }}
          initialX={Math.max(12, Math.min(viewportW - 532, toolbarPos.x))}
          initialY={Math.max(12, toolbarPos.y - Math.min(680, viewportH - 96) - 8)}
          avoidRects={[
            { x: toolbarPos.x, y: toolbarPos.y, w: toolbarSize.w, h: toolbarSize.h },
            ...(bottomIslandRect ? [{ x: bottomIslandRect.left, y: bottomIslandRect.top, w: bottomIslandRect.width, h: bottomIslandRect.height }] : []),
          ]}
          islandDock={islandAtBottom ? 'bottom' : 'top'}
          {stampMode}
          {stampCounter}
          focusDetail="annot-elements"
          onClose={() => {
            elementPanelOpen = false;
            overElementPanel = false;
          }}
          onPlace={handleElementPanelPlace}
          onDragStartElement={handleElementDragStart}
          onSetStampMode={handleSetCaptureStampMode}
          onSearchFocusChange={(f) => (elementSearchFocused = f)}
          onHover={(v) => (overElementPanel = v)}
        />
      {/if}
    {/if}

    {#if stageHint && stageHintText}
      <div
        class="ink-stage-hint"
        data-top={stageHint.placement === 'top' ? 'true' : undefined}
        style:top={stageHint.placement === 'top' && stageHint.topPx !== null ? `${stageHint.topPx}px` : undefined}
        aria-live="polite"
      >
        {stageHintText}
      </div>
    {/if}

    {#if magnifierVisible}
      <div
        class="ink-overlay-mag"
        style:transform={`translate3d(${magPos.x}px, ${magPos.y}px, 0)`}
      >
        <Magnifier
          {rgb}
          coord={cursorPhys}
          format={colorFormat}
          copyKey={canSampleColor && effectiveView?.phase !== 'confirmed'
            ? formatComboReadable(combos['c-color'] ?? 'C', platform)
            : ''}
          flipX={magPos.flipX}
          flipY={magPos.flipY}
          sourceCanvas={rawBgraSource ? null : offscreenCanvas}
          patch={rawBgraSource ? magPatch : null}
          sampleRect={magSampleRect}
          sampleRev={magSampleRev}
        />
      </div>
    {/if}
  </div>
{/if}

{#if fontFallbackNotice || ccbyNotice}
  <div
    class="ink-font-notice"
    style:top={!islandAtBottom && topIslandRect ? `${Math.round(topIslandRect.y + topIslandRect.h + 8)}px` : undefined}
    role="status"
    aria-live="polite"
  >
    {fontFallbackNotice || ccbyNotice}
  </div>
{/if}

{#if afterimage}
  <!-- 확정 직후 고른 자리 주황 잔상 또는 즉시 캡처 셔터 플래시(R-CAP-26). 창은 클릭 통과(Rust), 여기도 포인터를 받지 않는다 -->
  <div class="ink-afterimage-layer" aria-hidden="true">
    {#key afterimage.token}
      {#if afterimage.flash}
        <div
          class="ink-shutter-flash"
          style:left="{afterimage.x}px"
          style:top="{afterimage.y}px"
          style:width="{afterimage.width}px"
          style:height="{afterimage.height}px"
          style:--shutter-ms="{afterimage.durationMs}ms"
        ></div>
      {:else}
        <SelectionFrame
          x={afterimage.x}
          y={afterimage.y}
          width={afterimage.width}
          height={afterimage.height}
          state="afterimage"
          scrim={false}
          instant
          label={t('capture.afterimage.label')}
        />
      {/if}
    {/key}
  </div>
{/if}

<style>
  .ink-custom-selection {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    pointer-events: none;
    fill: var(--ink-scrim-capture);
  }

  .ink-custom-outline {
    fill: none;
    stroke: var(--ink-accent);
    stroke-width: 2;
  }

  .ink-sr-only {
    position: absolute;
    width: 1px;
    height: 1px;
    padding: 0;
    margin: -1px;
    overflow: hidden;
    clip: rect(0, 0, 0, 0);
    white-space: nowrap;
    border: 0;
  }

  .ink-overlay {
    position: fixed;
    inset: 0;
    width: 100vw;
    height: 100vh;
    overflow: hidden;
    background: transparent;
    cursor: crosshair;
    cursor: var(--ink-cursor-crosshair, crosshair);
    user-select: none;
    -webkit-user-select: none;
    z-index: 40;
  }

  /* 주석 도구를 고른 동안 범위 밖은 고르기 십자가 아니다 */
  .ink-overlay[data-annot-tool] {
    cursor: default;
  }

  .ink-overlay[data-eyedropper='true'] {
    cursor: crosshair;
    cursor: var(--ink-cursor-crosshair, crosshair);
  }

  .ink-size-badge {
    position: absolute;
    left: 0;
    top: 0;
    contain: layout style paint;
    will-change: transform;
    padding: 3px 8px;
    border-radius: 7px;
    background: var(--ink-badge-bg);
    color: var(--ink-badge-fg);
    font-size: 11px;
    font-weight: 500;
    line-height: 1.3;
    border: 1px solid var(--ink-badge-border);
    box-shadow: var(--ink-badge-shadow);
    backdrop-filter: blur(14px);
    -webkit-backdrop-filter: blur(14px);
    pointer-events: none;
    white-space: nowrap;
    z-index: 5;
  }

  .ink-size-badge[data-variant='window'] {
    background: var(--ink-accent);
    color: var(--ink-on-accent);
    border-color: transparent;
    border-radius: 6px;
    font-weight: 600;
    backdrop-filter: none;
    -webkit-backdrop-filter: none;
  }

  .ink-size-badge[data-dragging='true'] {
    backdrop-filter: none;
    -webkit-backdrop-filter: none;
  }

  .ink-stage-hint {
    position: fixed;
    left: 50%;
    bottom: 16px;
    transform: translateX(-50%);
    padding: 5px 12px;
    border-radius: 999px;
    background: var(--ink-stage-bg);
    color: var(--ink-stage-fg);
    font-size: 12px;
    line-height: 1.3;
    border: 1px solid var(--ink-stage-border);
    box-shadow: var(--ink-stage-shadow);
    backdrop-filter: blur(16px);
    -webkit-backdrop-filter: blur(16px);
    pointer-events: none;
    white-space: nowrap;
    z-index: 4;
  }

  .ink-stage-hint[data-top='true'] {
    bottom: auto;
    top: 16px;
  }

  .ink-afterimage-layer {
    position: fixed;
    inset: 0;
    width: 100vw;
    height: 100vh;
    overflow: hidden;
    pointer-events: none;
    background: transparent;
    z-index: 41;
  }

  .ink-shutter-flash {
    position: absolute;
    box-sizing: border-box;
    pointer-events: none;
    border-radius: 2px;
    background: var(--ink-shutter-flash-bg);
    box-shadow: var(--ink-shutter-flash-shadow);
    animation: ink-shutter-flash var(--shutter-ms, 320ms) cubic-bezier(0.22, 1, 0.36, 1) forwards;
  }

  @keyframes ink-shutter-flash {
    0% {
      opacity: 0.96;
    }
    24% {
      opacity: 0.82;
    }
    100% {
      opacity: 0;
    }
  }

  .ink-overlay-img {
    position: absolute;
    inset: 0;
    width: 100vw;
    height: 100vh;
    display: block;
    object-fit: fill;
    pointer-events: none;
  }

  .ink-overlay-loader {
    position: absolute;
    left: 0;
    top: 0;
    width: 1px;
    height: 1px;
    opacity: 0;
    pointer-events: none;
  }

  .ink-overlay-scrim {
    position: absolute;
    inset: 0;
    background: var(--ink-scrim-capture, var(--ink-scrim));
    pointer-events: none;
  }

  .ink-overlay-guides {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    overflow: visible;
    pointer-events: none;
  }

  .ink-overlay-evidence {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    overflow: visible;
    pointer-events: none;
  }

  .ink-overlay-evidence-tag {
    font-family: var(--ink-font-mono);
    font-size: 11px;
    paint-order: stroke;
    stroke: var(--ink-evidence-stroke);
    stroke-width: 3px;
  }

  .ink-overlay-mag {
    position: absolute;
    left: 0;
    top: 0;
    pointer-events: none;
    will-change: transform;
  }

  .ink-font-notice {
    position: fixed;
    left: 50%;
    top: 16px;
    transform: translateX(-50%);
    padding: 6px 14px;
    border-radius: 999px;
    background: var(--ink-hud-bg);
    color: var(--ink-island-text);
    font-size: 12px;
    font-weight: 500;
    line-height: 1.3;
    border: 1px solid var(--ink-hud-border);
    box-shadow: var(--ink-hud-shadow);
    pointer-events: none;
    white-space: nowrap;
    z-index: 45;
  }
</style>
