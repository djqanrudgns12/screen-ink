<script module>
  import { recordDrawModeUse } from '../models/drawUi.js';

  /** 세션별 판서/칠판 사용 횟수(2줄→1줄 전환 시 섬 높이 추정용). @type {Map<string, Set<number>>} */
  const seenDrawModeSessions = new Map();
</script>

<script>
  import { onMount, untrack } from 'svelte';
  import CheatSheet from './CheatSheet.svelte';
  import DrawCanvas from '../components/DrawCanvas.svelte';
  import MiniMap from '../components/MiniMap.svelte';
  import { syncLang, t } from '../i18n/index.svelte.js';
  import { InkEngine, documentOptionsFromSession } from '../ink/inkEngine.js';
  import { exportDrawDocumentRgbaAsync } from '../ink/canvasRender.js';
  import { collectDocumentAttributions } from '../ink/elementParametric.js';
  import { ensureBoardAssetsLoaded } from '../ink/boardSurface.js';
  import { DEFAULT_BOARD_ID, isLightBoard, normalizeBoardTemplateId, updateRecentBoardTemplates } from '../ink/boardTemplates.js';
  import {
    DEFAULT_FONT_FAMILY,
    DEFAULT_FONT_WEIGHT,
    normalizeFontWeight,
    parseFontSetting,
    pushRecentFont,
    serializeFontSetting,
  } from '../models/fontPicker.js';
  import { BASIC_COLOR_CODES } from '../models/palette.js';
  import { parseAnnotateStyle, serializeAnnotateStyle } from '../models/inkSize.js';
  import { buildDrawIslandPatch, clampDrawSettingWidth } from '../models/drawToolbar.js';
  import { saveMenuHints } from '../models/captureToolbar.js';
  import { summarizeBoardSession, summarizeDrawSession } from '../models/telemetryUi.js';
  import { fireAndLog, formatErrorMessage, safeCall } from '../models/safeCall.js';
  import {
    DRAW_IDLE_DIM_MS,
    DRAW_MINIMAP_MARGIN_PX,
    ISLAND_AVOID_MARGIN_PX,
    drawMinimapState,
    estimateDrawIslandHeight,
    estimateTopIslandRect,
    hasNativeDrawCover,
    isDrawCanvasReady,
    sessionCursorToCss,
    shouldAvoidIsland,
    shouldClearAvoidOnOverlayLeave,
  } from '../models/drawUi.js';

  /**
   * S12 Alt+1 판서 · S14 Alt+3 칠판 — 오버레이 창(모니터 1개) 하나에 판서 한 번(A §2.4·§3.7).
   * 그리기(포인터·획·확대·Undo·Esc 단계·스마트 우클릭·키 29칸)는 InkEngine + DrawCanvas가,
   * 이 화면은 그 결과(InkEffect)를 InkClient로 잇는다:
   *   exit → drawFinish(문서 보관) · copy/save → 모니터 전체 합성 → drawExport(원본 바이트) ·
   *   restore → drawRestore → engine.restoreKept · help → 단축키 한 장 · notice/suggest → drawIsland ·
   *   섬 단추(drawCommand) → acceptSuggestion · undo · 첫 그림 → drawReady(M4) · 펜 지연 → drawPenMetrics(M5).
   * Rust가 먼저 끝내면(같은 키·다른 모드 키·잠금·화면 구성 변경) 상태가 바뀌어 이 화면이 내려가고,
   * 그때 문서를 늦은 끝(drawFinish)으로 보내 보관한다(문서는 웹뷰에만 있음).
   * @type {{
   *   client: import('@screen-ink/client').InkClient,
   *   session: import('@screen-ink/client').DrawSession,
   *   monitorId?: number,
   *   platform?: 'windows' | 'macos',
   *   onStateSync?: (state: any, sourceSession: number) => void,
   *   class?: string,
   * }}
   */
  let {
    client,
    session,
    monitorId = 0,
    platform: initialPlatform = undefined,
    onStateSync = undefined,
    class: className = '',
  } = $props();

  // 세션 하나 = 엔진 하나(App.svelte가 세션마다 이 화면을 새로 만든다 — {#key})
  const engine = untrack(() => {
    const resolvedPlatform =
      initialPlatform === 'macos' || /** @type {any} */ (client)?.platform === 'macos'
        ? 'macos'
        : initialPlatform === 'windows' || /** @type {any} */ (client)?.platform === 'windows'
          ? 'windows'
          : undefined;
    return new InkEngine({
      docOptions: documentOptionsFromSession(session),
      view: session.initialView,
      zoomLinked: Boolean(session.zoomLinked),
      autoInkColor: session.autoInkColor,
      initialDrawColor: session.initialDrawColor,
      ...(resolvedPlatform ? { platform: resolvedPlatform } : {}),
      viewport: {
        w: typeof window !== 'undefined' ? window.innerWidth : session.monitor.bounds.w,
        h: typeof window !== 'undefined' ? window.innerHeight : session.monitor.bounds.h,
      },
    });
  });
  const sessionId = untrack(() => session.session);
  const drawModeUseCount = untrack(() =>
    recordDrawModeUse(seenDrawModeSessions, session.zoomLinked ? 'zoom-draw' : session.board ? 'board' : 'draw', sessionId),
  );

  let helpOpen = $state(false);
  /** @type {any} */
  let bgImage = $state.raw(null);
  let bgFailed = $state(false);
  /** @type {any} */
  let canvasRef = $state(null);
  let minimap = $state.raw(drawMinimapState(engine.view, engine.viewport, engine.doc.docSize));
  let initialCursor = $derived(sessionCursorToCss(session));

  let frameUrl = $derived(session.board ? '' : session.monitor?.frameUrl || '');
  // 네이티브 정지 덮개(1× 화면 판서 및 네이티브 확대 연동 판서)가 이미 화면을 덮고 있으면 배경 이미지 도착 전에도 즉시 판서를 시작할 수 있다.
  let nativeCoverReady = $derived(Boolean(frameUrl) && hasNativeDrawCover(session));
  // Alt+Shift+1 / F1 복귀 재개가 끝나기 전에는 빈 캔버스가 먼저 보이지 않게 대기한다(W47-A).
  let restorePending = $state(untrack(() => Boolean(session.restoreOnOpen || session.resumeOnOpen)));
  let canvasReady = $derived(
    isDrawCanvasReady({ frameUrl, bgFailed, hasBgImage: bgImage !== null, restorePending, nativeCoverReady }),
  );

  let finished = false;
  let unmounted = false;
  let resyncGeneration = 0;
  let closing = $state(false);
  let readySent = false;
  let pendingEarlyRightUp = false;
  /** @type {number | null} */
  let earlyRightPointerId = null;
  let readyRaf1 = 0;
  let readyRaf2 = 0;
  /** @type {ReturnType<typeof setTimeout> | null} */
  let readyWatchdog = null;
  /** @type {ReturnType<typeof setTimeout> | null} */
  let postFinishResyncTimer = null;
  let imageReadyAt = 0;
  let stateApplied = false;
  /** @type {number | null} */
  let lastSettingsRevision = null;
  /** @type {string | null} */
  let lastShortcutsSig = null;
  /** @type {Record<string, any> | null} */
  let lastPatch = null;
  let lastSyncedStyleRaw = '';
  let lastSyncedFontRaw = '';
  /** @type {import('../models/inkSize.js').AnnotateStyleState | null} */
  let drawStyle = $state.raw(null);
  let drawFont = $state(DEFAULT_FONT_FAMILY);
  let drawFontWeight = $state(DEFAULT_FONT_WEIGHT);
  /** @type {string[]} */
  let drawRecentFonts = $state.raw([]);
  /** @type {{ family: string, weight: number } | null} */
  let drawFontPreview = $state.raw(null);
  let effectiveDrawFont = $derived(drawFontPreview?.family ?? drawFont);
  let effectiveDrawFontWeight = $derived(drawFontPreview?.weight ?? drawFontWeight);
  /** @type {string[]} */
  let systemFonts = $state.raw([]);
  let systemFontsLoaded = false;
  /** @type {import('../ink/boardTemplates.js').BoardTemplateId[]} */
  let recentBoards = $state.raw([]);
  /** @type {import('../ink/boardTemplates.js').BoardTemplateId} */
  let defaultBoardId = $state(untrack(() => normalizeBoardTemplateId(session.boardTemplate, DEFAULT_BOARD_ID)));
  let saveHints = $state(saveMenuHints(null));
  let teleUndoRedoUsed = false;
  let teleClearUsed = false;
  let teleStylePanelUsed = false;
  let teleEyedropperUsed = false;
  let teleZoomUsed = false;
  let teleToolbarToggled = false;
  let teleCheatsheetOpened = false;
  let teleSuggestAccepted = false;
  let teleSuggestRejected = false;
  let teleEraserUsed = false;
  let telePickerOpened = false;
  let teleSwitchedTemplates = false;
  let telePinnedDefault = false;
  let teleReturnedToScreen = false;
  let localExportSeq = 0;
  let latestCopySeq = 0;
  /** @type {Set<Promise<void>>} */
  const pendingExports = new Set();
  let idleDim = false;
  let cursorAvoid = false;
  let leftOverlay = false;
  /** @type {ReturnType<typeof setTimeout> | null} */
  let idleTimer = null;
  const mountedAt = nowMs();

  function nowMs() {
    return typeof performance !== 'undefined' && typeof performance.now === 'function' ? performance.now() : Date.now();
  }

  /** @type {Promise<void> | undefined} */
  let loadingFrame;
  const deferredFrameCloses = new Set();

  function releaseFrameResource(img) {
    if (!img) return;
    if (typeof img.close === 'function') img.close();
    if (typeof img.removeAttribute === 'function') img.removeAttribute('src');
  }

  function closeFrameSafely(img) {
    if (!img) return;
    if (pendingExports.size > 0) {
      deferredFrameCloses.add(img);
      return;
    }
    releaseFrameResource(img);
  }

  function flushDeferredFrameCloses() {
    if (pendingExports.size > 0 || deferredFrameCloses.size === 0) return;
    for (const img of deferredFrameCloses) {
      releaseFrameResource(img);
    }
    deferredFrameCloses.clear();
  }

  function logUi(level, message) {
    if (typeof client.uiLog === 'function') {
      void Promise.resolve(client.uiLog(level, message)).catch(() => {});
    } else {
      console.debug(`[draw:${level}]`, message);
    }
  }

  $effect(() => {
    const url = frameUrl;
    if (!url) return;
    const abort = new AbortController();
    /** @type {ImageBitmap | null} */
    let bitmap = null;
    /** @type {HTMLImageElement | null} */
    let fallbackImage = null;
    loadingFrame = (async () => {
      if (client.drawFrame && url.startsWith('http://ink.localhost/')) {
        bitmap = await client.drawFrame(sessionId, abort.signal);
        if (abort.signal.aborted) {
          closeFrameSafely(bitmap);
          return;
        }
      }
      let image = /** @type {any} */ (bitmap);
      if (!image) {
        const decodeOnce = async () => {
          const img = new Image();
          fallbackImage = img;
          img.crossOrigin = 'anonymous';
          img.decoding = 'async';
          img.src = url;
          await img.decode();
          return img;
        };
        try {
          image = await decodeOnce();
        } catch {
          if (abort.signal.aborted) return;
          image = await decodeOnce();
        }
      }
      if (!abort.signal.aborted) {
        imageReadyAt = nowMs();
        bgImage = image;
      }
    })().catch(() => {
      if (!abort.signal.aborted) {
        bgFailed = true;
        logUi('warn', 'draw frame decode failed');
      }
    });
    return () => {
      abort.abort();
      const curBg = bgImage;
      if (fallbackImage && fallbackImage !== curBg) {
        closeFrameSafely(fallbackImage);
      }
      if (curBg && curBg !== bitmap) closeFrameSafely(curBg);
      closeFrameSafely(bitmap);
      if (pendingExports.size === 0) {
        bgImage = null;
      }
    };
  });

  function clearReadyWatchdog() {
    if (readyWatchdog !== null) {
      clearTimeout(readyWatchdog);
      readyWatchdog = null;
    }
  }

  /** @param {number} delayMs */
  function armReadyWatchdog(delayMs) {
    clearReadyWatchdog();
    if (readySent || finished) return;
    readyWatchdog = setTimeout(() => {
      readyWatchdog = null;
      if (readySent || finished) return;
      if (session.zoomLinked && frameUrl && bgImage === null && !bgFailed) return;
      logUi('warn', 'draw reveal watchdog fallback');
      sendReady(nowMs(), 0, { usedGl: false, bgFailed });
    }, delayMs);
  }

  $effect(() => {
    const waitingZoomFrame = Boolean(session.zoomLinked && frameUrl && bgImage === null && !bgFailed);
    if (waitingZoomFrame || readySent || finished) return;
    if (session.zoomLinked && frameUrl) {
      armReadyWatchdog(250);
    }
  });

  onMount(() => {
    const initAct = session?.initialAction;
    if (initAct === 'element') {
      queueMicrotask(() => {
        if (!finished) canvasRef?.openElementsPanel?.();
      });
    } else if (initAct === 'number' || initAct === 'check') {
      engine.setStampConfig({ mode: initAct });
    }
    if (!session.zoomLinked || !frameUrl) {
      armReadyWatchdog(1200);
    }
    return clearReadyWatchdog;
  });

  /**
   * RevealGate: `paint() → rAF(합성 커밋) → drawReady(네이티브 덮개 해제)` 순서를 지킨다.
   * @param {number} at 첫 그림을 마친 시각
   * @param {number} [renderMs] 캔버스 그리기 시간
   * @param {{ usedGl: boolean, bgFailed: boolean }} [paintInfo]
   */
  function sendReady(at, renderMs, paintInfo) {
    if (readySent) return;
    readySent = true;
    clearReadyWatchdog();
    const paintMs = at - mountedAt;
    const loadMs = imageReadyAt ? imageReadyAt - mountedAt : undefined;
    if (paintInfo) {
      logUi(
        'info',
        `draw first-paint renderMs=${(renderMs ?? 0).toFixed(1)} usedGl=${Boolean(paintInfo.usedGl)} bgFailed=${Boolean(paintInfo.bgFailed)}`,
      );
    }
    if (typeof requestAnimationFrame === 'function') {
      readyRaf1 = requestAnimationFrame(() => {
        readyRaf1 = 0;
        if (session.zoomLinked) {
          readyRaf2 = requestAnimationFrame(() => {
            readyRaf2 = 0;
            if (!finished) fireAndLog(client, 'draw.ready', () => client.drawReady(sessionId, paintMs, loadMs, renderMs));
          });
          return;
        }
        if (!finished) fireAndLog(client, 'draw.ready', () => client.drawReady(sessionId, paintMs, loadMs, renderMs));
      });
      return;
    }
    fireAndLog(client, 'draw.ready', () => client.drawReady(sessionId, paintMs, loadMs, renderMs));
  }

  // ───────────── 설정·키(화면 안 키는 설정값에서, R-KEY-6) ─────────────

  /**
   * @param {ReadonlyArray<{ id: string, combo: string }> | null | undefined} shortcuts
   * @param {'windows' | 'macos'} platform
   */
  function computeShortcutsSignature(shortcuts, platform) {
    if (!Array.isArray(shortcuts)) return `${platform}|null`;
    return `${platform}|${shortcuts.map((s) => `${s?.id ?? ''}:${s?.combo ?? ''}`).join('\0')}`;
  }

  /** @param {any} state */
  function applyState(state) {
    if (!state) return;
    const isInitial = !stateApplied;
    syncLang(state);
    const platform = state.platform === 'macos' ? 'macos' : 'windows';
    const platformChanged = engine.platform !== platform;
    if (platformChanged) engine.platform = platform;
    if (Array.isArray(state.shortcuts)) {
      const nextSig = computeShortcutsSignature(state.shortcuts, platform);
      if (isInitial || platformChanged || nextSig !== lastShortcutsSig) {
        lastShortcutsSig = nextSig;
        engine.setShortcuts(state.shortcuts);
      }
    }
    const nextRev = typeof state.settingsRevision === 'number' ? state.settingsRevision : null;
    const settingsChanged = isInitial || nextRev === null || nextRev !== lastSettingsRevision;
    // 처음 한 번은 펜 색·굵기도 설정값으로(그 뒤에는 그리는 중 바꾼 값을 지킨다)
    if (state.settings && settingsChanged) {
      lastSettingsRevision = nextRev;
      saveHints = saveMenuHints(state.settings);
      engine.setSettings(state.settings, { initial: isInitial });
      recentBoards = updateRecentBoardTemplates(state.settings['board.recentTemplates']);
      defaultBoardId = normalizeBoardTemplateId(state.settings['board.defaultTemplate'], DEFAULT_BOARD_ID);
      const rawStyle = typeof state.settings['annotate.style'] === 'string' ? state.settings['annotate.style'] : '';
      if (rawStyle && rawStyle !== lastSyncedStyleRaw) {
        lastSyncedStyleRaw = rawStyle;
        drawStyle = parseAnnotateStyle(rawStyle);
      }
      const rawFont = typeof state.settings['annotate.font'] === 'string' ? state.settings['annotate.font'] : '';
      if (rawFont !== lastSyncedFontRaw) {
        lastSyncedFontRaw = rawFont;
        const parsed = parseFontSetting(rawFont);
        drawFont = parsed.family;
        drawFontWeight = parsed.weight;
        drawRecentFonts = parsed.recent;
      }
    }
    stateApplied = true;
    pushIsland();
  }

  function ensureSystemFontsLoaded() {
    if (systemFontsLoaded || typeof client?.systemFonts !== 'function') return;
    systemFontsLoaded = true;
    Promise.resolve(client.systemFonts())
      .then((list) => {
        if (!finished && Array.isArray(list)) systemFonts = list;
      })
      .catch(() => {
        if (!finished) systemFontsLoaded = false;
      });
  }

  /** @param {string} family @param {number} weight */
  function handleDrawFont(family, weight) {
    const normW = normalizeFontWeight(weight);
    const nextRecent = pushRecentFont(drawRecentFonts, family, normW);
    drawFont = family;
    drawFontWeight = normW;
    drawRecentFonts = nextRecent;
    drawFontPreview = null;
    const raw = serializeFontSetting({ family, weight: normW, recent: nextRecent });
    lastSyncedFontRaw = raw;
    if (typeof client?.updateSetting === 'function') {
      fireAndLog(client, 'draw.updateFont', () => client.updateSetting('annotate.font', raw));
    }
    if (engine.setTextFont(family, normW)) {
      engine.notify();
    }
  }

  /** @param {{ family: string, weight: number } | null} pv */
  function handleDrawFontPreview(pv) {
    drawFontPreview = pv ? { family: pv.family, weight: normalizeFontWeight(pv.weight) } : null;
  }

  /** @type {ReturnType<typeof setTimeout> | null} */
  let styleSaveTimer = null;
  /** @type {Array<[string, unknown]>} */
  let pendingStyleSaves = [];

  function flushStyleSaves() {
    if (styleSaveTimer !== null) {
      clearTimeout(styleSaveTimer);
      styleSaveTimer = null;
    }
    if (!pendingStyleSaves.length || typeof client?.updateSetting !== 'function') {
      pendingStyleSaves = [];
      return;
    }
    const batch = pendingStyleSaves;
    pendingStyleSaves = [];
    for (const [k, v] of batch) {
      fireAndLog(client, `draw.updateStyle:${k}`, () => client.updateSetting(k, v));
    }
  }

  function queueStyleSetting(path, value) {
    const idx = pendingStyleSaves.findIndex(([k]) => k === path);
    if (idx >= 0) pendingStyleSaves[idx] = [path, value];
    else pendingStyleSaves.push([path, value]);
    if (styleSaveTimer !== null) clearTimeout(styleSaveTimer);
    styleSaveTimer = setTimeout(flushStyleSaves, 150);
  }

  /**
   * 도구 막대·색 굵기 패널 변경을 설정에 저장한다.
   * - 칠판(`background !== 'frame'`) 위에서는 세션 전용 스타일 상태만 갱신하고 `draw.color`/`draw.width`/`tools[].color`/`lastColor`를 오염시키지 않는다.
   *   글자 크기(`tools.text.size`)만은 화면·칠판 공통으로 마지막 값을 기억한다.
   * @param {import('../models/inkSize.js').AnnotateStyleState} next
   * @param {{ kind: 'color' | 'size', toolId: string, color?: string, size?: number }} meta
   */
  function handleStyleChange(next, meta) {
    drawStyle = next;
    const onBoard = engine.background !== 'frame';
    if (typeof client?.updateSetting !== 'function') return;
    if (onBoard) {
      // 칠판에서는 최근 색 팔레트와 글자 크기만 기존 annotate.style에 안전 병합(도구별 저장색·lastColor·draw.color 보존)
      const textSize = meta?.kind === 'size' && meta.toolId === 'text' ? meta.size : undefined;
      if ((lastSyncedStyleRaw || (stateApplied && textSize)) && Array.isArray(next?.recentColors)) {
        const base = parseAnnotateStyle(lastSyncedStyleRaw);
        if (textSize) base.tools.text = { ...base.tools.text, size: textSize };
        const merged = serializeAnnotateStyle({ ...base, recentColors: next.recentColors });
        if (merged !== lastSyncedStyleRaw) {
          lastSyncedStyleRaw = merged;
          queueStyleSetting('annotate.style', merged);
        }
      }
      return;
    }
    const raw = serializeAnnotateStyle(next);
    if (raw !== lastSyncedStyleRaw) {
      lastSyncedStyleRaw = raw;
      queueStyleSetting('annotate.style', raw);
    }
    if (
      meta?.kind === 'size' &&
      typeof meta.size === 'number' &&
      (meta.toolId === 'pen' || meta.toolId === 'line' || meta.toolId === 'rect' || meta.toolId === 'ellipse')
    ) {
      queueStyleSetting('draw.width', clampDrawSettingWidth(meta.size));
    }
    if (meta?.kind === 'color' && meta.color && BASIC_COLOR_CODES.includes(meta.color)) {
      queueStyleSetting('draw.color', meta.color);
    }
  }

  /** @param {import('../ink/boardTemplates.js').BoardTemplateId} templateId */
  function handlePinDefaultBoard(templateId) {
    const id = normalizeBoardTemplateId(templateId, DEFAULT_BOARD_ID);
    defaultBoardId = id;
    telePinnedDefault = true;
    if (typeof client?.updateSetting === 'function') {
      fireAndLog(client, 'draw.pinDefaultBoard', () => client.updateSetting('board.defaultTemplate', id));
    }
  }

  /** @param {'stylePanel' | 'eyedropper' | 'toolbarToggle' | 'boardPicker' | 'undo' | 'redo' | 'clear'} kind */
  function handleCanvasUiEvent(kind) {
    if (kind === 'stylePanel') teleStylePanelUsed = true;
    else if (kind === 'eyedropper') teleEyedropperUsed = true;
    else if (kind === 'toolbarToggle') teleToolbarToggled = true;
    else if (kind === 'boardPicker') telePickerOpened = true;
    else if (kind === 'undo' || kind === 'redo') teleUndoRedoUsed = true;
    else if (kind === 'clear') teleClearUsed = true;
  }

  /** @param {any} [preDoc] */
  function buildFinishSummary(preDoc = engine.doc) {
    const doc = preDoc ?? engine.doc;
    if (engine.view.s > 1.001) teleZoomUsed = true;
    for (const cmd of engine.undoStack) {
      if (cmd.type === 'clear') teleClearUsed = true;
      if (cmd.type === 'remove') teleEraserUsed = true;
    }
    if (engine.redoStack.length > 0) teleUndoRedoUsed = true;
    if (session.board) {
      return summarizeBoardSession(doc, {
        template: normalizeBoardTemplateId(engine.background === 'frame' ? defaultBoardId : engine.background, defaultBoardId),
        pickerOpened: telePickerOpened,
        switchedTemplates: teleSwitchedTemplates,
        pinnedDefault: telePinnedDefault,
        returnedToScreen: teleReturnedToScreen || engine.background === 'frame',
      });
    }
    return summarizeDrawSession(doc, {
      eraserUsed: teleEraserUsed,
      shapeCorrectedAuto: engine.config.shapeApply === 'auto' && !teleSuggestAccepted && engine.undoStack.some((cmd) => cmd.type === 'correct'),
      shapeSuggestAccepted: teleSuggestAccepted,
      shapeSuggestRejected: teleSuggestRejected,
      eyedropperUsed: teleEyedropperUsed,
      stylePanelUsed: teleStylePanelUsed,
      zoomUsed: teleZoomUsed,
      clearUsed: teleClearUsed,
      undoRedoUsed: teleUndoRedoUsed,
      toolbarToggled: teleToolbarToggled,
      cheatsheetOpened: teleCheatsheetOpened,
    });
  }

  // ───────────── 그리기 섬 ─────────────

  function patchOf() {
    return buildDrawIslandPatch(sessionId, engine.islandPatch, { idleDim, avoid: cursorAvoid });
  }

  let lastIdleResetAt = 0;

  function resetIdleTimer() {
    const now = nowMs();
    if (!idleDim && idleTimer !== null && now - lastIdleResetAt < 500) return;
    lastIdleResetAt = now;
    if (idleTimer !== null) clearTimeout(idleTimer);
    if (idleDim) {
      idleDim = false;
      pushIsland();
    }
    idleTimer = setTimeout(() => {
      idleTimer = null;
      if (finished || idleDim) return;
      idleDim = true;
      pushIsland();
    }, DRAW_IDLE_DIM_MS);
  }

  function islandRectOpts() {
    return {
      monitor: session.monitor,
      height: estimateDrawIslandHeight({ modeUseCount: drawModeUseCount, helpOpen }),
    };
  }

  let cachedIslandRectKey = '';
  /** @type {ReturnType<typeof estimateTopIslandRect>} */
  let cachedIslandRect = null;

  function getCachedTopIslandRect(vw) {
    const m = session.monitor;
    const key = `${vw}|${drawModeUseCount}|${helpOpen ? 1 : 0}|${m?.scale ?? 1}|${m?.bounds?.x ?? 0}|${m?.bounds?.y ?? 0}|${m?.work?.x ?? 0}|${m?.work?.w ?? 0}`;
    if (key !== cachedIslandRectKey) {
      cachedIslandRectKey = key;
      cachedIslandRect = estimateTopIslandRect(vw, islandRectOpts());
    }
    return cachedIslandRect;
  }

  /** @param {PointerEvent} e */
  function handleOverlayPointerMove(e) {
    resetIdleTimer();
    const vw = typeof window !== 'undefined' ? window.innerWidth : engine.viewport.w;
    const rect = getCachedTopIslandRect(vw);
    const nextAvoid =
      !engine.suggestion && shouldAvoidIsland({ x: e.clientX, y: e.clientY }, rect, ISLAND_AVOID_MARGIN_PX);
    const returningToClear = leftOverlay && !nextAvoid;
    leftOverlay = false;
    if (nextAvoid !== cursorAvoid || returningToClear) {
      cursorAvoid = nextAvoid;
      pushIsland(returningToClear);
    }
  }

  /** @param {PointerEvent} e */
  function handleOverlayPointerLeave(e) {
    leftOverlay = true;
    const vw = typeof window !== 'undefined' ? window.innerWidth : engine.viewport.w;
    if (cursorAvoid && shouldClearAvoidOnOverlayLeave({ x: e.clientX, y: e.clientY }, vw, islandRectOpts())) {
      cursorAvoid = false;
      pushIsland();
    }
  }

  let lastMinimapViewRev = -1;
  let lastMinimapViewportW = -1;
  let lastMinimapViewportH = -1;
  let lastMinimapDocW = -1;
  let lastMinimapDocH = -1;

  function syncMinimap() {
    const viewRev = engine.revs.view;
    const vw = engine.viewport.w;
    const vh = engine.viewport.h;
    const dw = engine.doc.docSize.w;
    const dh = engine.doc.docSize.h;
    if (
      viewRev === lastMinimapViewRev &&
      vw === lastMinimapViewportW &&
      vh === lastMinimapViewportH &&
      dw === lastMinimapDocW &&
      dh === lastMinimapDocH
    ) {
      return;
    }
    lastMinimapViewRev = viewRev;
    lastMinimapViewportW = vw;
    lastMinimapViewportH = vh;
    lastMinimapDocW = dw;
    lastMinimapDocH = dh;
    minimap = drawMinimapState(engine.view, engine.viewport, engine.doc.docSize);
  }

  /** @param {Record<string, any> | null} a @param {Record<string, any> | null} b */
  function sameDrawIslandPatch(a, b) {
    if (!a || !b) return false;
    return (
      a.session === b.session &&
      a.color === b.color &&
      a.penHex === b.penHex &&
      a.tool === b.tool &&
      a.widthPx === b.widthPx &&
      a.zoom === b.zoom &&
      a.background === b.background &&
      a.pageIndex === b.pageIndex &&
      a.pageCount === b.pageCount &&
      a.suggestion === b.suggestion &&
      a.idleDim === b.idleDim &&
      a.avoid === b.avoid &&
      a.notice === b.notice &&
      a.noticeAction === b.noticeAction
    );
  }

  /** 섬 한 줄이 바뀔 때만 drawIsland(포인터 이동마다 IPC를 타지 않게). @param {boolean} [force=false] */
  function pushIsland(force = false) {
    const p = patchOf();
    if (!force && sameDrawIslandPatch(p, lastPatch)) return;
    lastPatch = p;
    fireAndLog(client, 'draw.island', () => client.drawIsland(p));
  }
  // Rust가 진입 섬을 설정값으로 이미 띄웠다 — 처음 모양은 보내지 않는다
  lastPatch = patchOf();

  $effect(() => {
    let alive = true;
    Promise.resolve(client.getState())
      .then((s) => {
        if (alive) applyState(s);
      })
      .catch(() => {});
    const off = client.subscribe((e) => {
      if (e.type === 'state') applyState(e.state);
      else if (e.type === 'drawCommand' && e.session === sessionId) runCommand(e.command);
      else if (e.type === 'drawCaptureRequest' && e.session === sessionId) void handleDrawCaptureRequest(e);
    });
    const unsubscribe = engine.subscribe(() => {
      syncMinimap();
      resetIdleTimer();
      // 손(팬) 모드도 섬을 갱신한다(도구·배율 표시) — 팬 이동마다 같은 패치는 sameDrawIslandPatch가 걸러 IPC 0
      const gk = engine.gesture?.kind;
      if (gk !== 'draw' && gk !== 'erase' && gk !== 'move' && gk !== 'resize' && gk !== 'marquee') {
        pushIsland();
      }
    });
    syncMinimap();
    resetIdleTimer();
    return () => {
      alive = false;
      flushStyleSaves();
      if (idleTimer !== null) {
        clearTimeout(idleTimer);
        idleTimer = null;
      }
      off();
      unsubscribe();
    };
  });

  /** 섬 단추 → 엔진(멈춤 도형 [바꾸기] · 모두 지우기 [되돌리기]). @param {string} command */
  function runCommand(command) {
    if (command === 'acceptSuggestion') {
      for (const fx of engine.acceptSuggestion()) handleEffect(fx);
    } else if (command === 'undo') {
      teleUndoRedoUsed = true;
      if (engine.undo()) engine.notify();
    }
    canvasRef?.redraw?.();
  }

  // ───────────── 엔진 효과 ─────────────

  /** @param {import('../ink/inkEngine.js').InkEffect} fx */
  function handleEffect(fx) {
    switch (fx.type) {
      case 'exit':
        void finish();
        break;
      case 'returnToZoom':
        void returnToZoom(fx.view);
        break;
      case 'copy':
      case 'save':
      case 'saveAs':
        void exportImage(fx.type);
        break;
      case 'restore':
        void restore();
        break;
      case 'help':
        helpOpen = fx.open;
        if (fx.open) {
          teleCheatsheetOpened = true;
          engine.pointerLeave();
        }
        break;
      case 'centerCursor':
        // 1× 복귀는 엔진이 했다 — 운영체제 커서는 옮기지 않는다
        break;
      case 'notice': {
        if (fx.action === 'undo') teleClearUsed = true;
        lastPatch = null;
        const noticePatch = { ...patchOf(), notice: fx.text, ...(fx.action === 'undo' ? { noticeAction: 'undo' } : {}) };
        fireAndLog(client, 'draw.islandNotice', () => client.drawIsland(noticePatch));
        lastPatch = patchOf();
        break;
      }
      case 'suggest':
        pushIsland();
        break;
      case 'suggestEnd':
        if (fx.accepted) teleSuggestAccepted = true;
        else teleSuggestRejected = true;
        pushIsland();
        break;
      case 'boardChanged': {
        if (fx.templateId === 'frame') {
          teleReturnedToScreen = true;
        } else if (session.board) {
          teleSwitchedTemplates = true;
        }
        const nextRecent = updateRecentBoardTemplates(recentBoards, fx.templateId);
        recentBoards = nextRecent;
        if (typeof client?.updateSetting === 'function') {
          fireAndLog(client, 'draw.recentBoards', () => client.updateSetting('board.recentTemplates', nextRecent));
          const tplKey = isLightBoard(fx.templateId) ? 'board.lastLightTemplate' : 'board.lastDarkTemplate';
          fireAndLog(client, 'draw.lastBoard', () => client.updateSetting(tplKey, fx.templateId));
        }
        break;
      }
    }
  }

  /**
   * Ctrl+C · Ctrl+S · 다운로드 메뉴: 현재 보이는 확대·이동 시야(배경/칠판 + 판서 항목)를 모니터 물리 해상도로 합성 → 원본 바이트.
   * - 입력 즉시 문서를 스냅샷하고 Rust 티켓을 선예약(`drawExportReserve`)해 디코딩 직후 `Esc` 종료 경합에도 완료를 보장한다.
   * @param {'copy' | 'save' | 'saveAs'} action
   */
  async function exportImage(action) {
    if (engine.editing) engine.commitText();
    const snapDoc = engine.exportDocument();
    const { w, h } = snapDoc.physSize;
    if (!(w > 0 && h > 0) || typeof document === 'undefined') return;
    const seq = ++localExportSeq;
    if (action === 'copy') latestCopySeq = seq;
    const activeBg = snapDoc.pages[snapDoc.activePage]?.background ?? 'frame';

    const work = (async () => {
      try {
        const reserved =
          typeof client.drawExportReserve === 'function'
            ? await client.drawExportReserve(action, w, h, sessionId)
            : { ok: true, ticket: undefined };
        if (reserved && reserved.ok === false) return;

        if (activeBg === 'frame') {
          if (!bgImage) {
            await loadingFrame;
            if (!bgImage) return;
          }
        } else {
          await ensureBoardAssetsLoaded(activeBg, { physW: w, physH: h });
        }
        if (action === 'copy' && seq !== latestCopySeq) return;

        let pixels;
        const activeItems = snapDoc.pages[snapDoc.activePage]?.items ?? [];
        const attrInfo = collectDocumentAttributions(activeItems);
        try {
          /** @param {number} mw @param {number} mh */
          const createCanvas = (mw, mh) =>
            typeof OffscreenCanvas === 'function' ? new OffscreenCanvas(mw, mh) : Object.assign(document.createElement('canvas'), { width: mw, height: mh });
          const exported = await exportDrawDocumentRgbaAsync(snapDoc, {
            image: bgImage,
            createCanvas,
            minimalSafeOnly: !engine.config.autoInkColor,
            view: snapDoc.view,
          });
          if (exported?.elementDecodeFallback) {
            logUi('warn', 'draw export element decode fallback');
          }
          pixels = exported?.rgba ?? null;
          if (!pixels) return;
        } catch {
          logUi('warn', '판서 내보내기에서 캔버스 픽셀을 읽지 못했습니다');
          return;
        }
        if (action === 'copy' && seq !== latestCopySeq) return;
        const exportRes = await client.drawExport(action, pixels, {
          w,
          h,
          session: sessionId,
          ...(reserved?.ticket != null ? { ticket: reserved.ticket } : {}),
          ...(attrInfo.count > 0 ? { attribution: attrInfo.summary } : {}),
        });
        if (exportRes && exportRes.ok === false && exportRes.error !== 'cancelled') {
          logUi('warn', `draw export rejected: ${exportRes.error ?? 'unknown'}`);
        } else if (attrInfo.count > 0 && action !== 'copy') {
          handleEffect({ type: 'notice', text: t('elements.ccby.islandNotice', { n: attrInfo.count }) });
        }
      } catch (err) {
        logUi('warn', `draw export failed: ${formatErrorMessage(err, 'unknown')}`);
      }
    })();

    pendingExports.add(work);
    try {
      await work;
    } finally {
      pendingExports.delete(work);
      if (pendingExports.size === 0) {
        if (finished || (bgImage && deferredFrameCloses.has(bgImage))) {
          bgImage = null;
        }
        flushDeferredFrameCloses();
      }
    }
  }

  /**
   * 판서·칠판 중 F1/F2 요청: 현재 보이는 확대·판서 화면(미니맵·툴바·섬 제외)을 모니터 물리 해상도로 합성해 Rust로 돌려준다.
   * @param {import('@screen-ink/client').DrawCaptureRequest} req
   */
  async function handleDrawCaptureRequest(req) {
    const replyFail = async () => {
      if (typeof client.drawCaptureReady === 'function') {
        await fireAndLog(client, 'draw.captureReadyFail', () => client.drawCaptureReady({ seq: req.seq, session: sessionId, ok: false }));
      }
    };
    if (finished || typeof document === 'undefined' || typeof client.drawCaptureReady !== 'function') {
      await replyFail();
      return;
    }
    const work = (async () => {
      try {
        if (engine.editing) engine.commitText();
        const snapDoc = engine.exportDocument();
        const { w, h } = snapDoc.physSize;
        if (!(w > 0 && h > 0)) {
          await replyFail();
          return;
        }
        const activeBg = snapDoc.pages[snapDoc.activePage]?.background ?? 'frame';
        if (activeBg === 'frame') {
          if (!bgImage) {
            await loadingFrame;
            if (!bgImage) {
              await replyFail();
              return;
            }
          }
        } else {
          await ensureBoardAssetsLoaded(activeBg, { physW: w, physH: h });
        }
        const createCanvas = (/** @type {number} */ mw, /** @type {number} */ mh) =>
          typeof OffscreenCanvas === 'function' ? new OffscreenCanvas(mw, mh) : Object.assign(document.createElement('canvas'), { width: mw, height: mh });
        const exported = await exportDrawDocumentRgbaAsync(snapDoc, {
          image: bgImage,
          createCanvas,
          minimalSafeOnly: !engine.config.autoInkColor,
          view: snapDoc.view,
        });
        if (exported?.elementDecodeFallback) {
          logUi('warn', 'draw capture element decode fallback');
        }
        const pixels = exported?.rgba ?? null;
        if (!pixels) {
          await replyFail();
          return;
        }
        const zoomed = Math.abs((snapDoc.view?.s ?? 1) - 1) > 0.001;
        const board = activeBg !== 'frame';
        const resume = req.kind === 'region' ? engine.exportResumeState() : undefined;
        await client.drawCaptureReady(
          {
            seq: req.seq,
            session: sessionId,
            ok: true,
            w,
            h,
            zoomed,
            board,
            format: 'rgba',
            ...(resume ? { resume } : {}),
          },
          pixels,
        );
      } catch (err) {
        logUi('warn', `draw capture synthesis failed: ${formatErrorMessage(err, 'unknown')}`);
        await replyFail();
      }
    })();

    pendingExports.add(work);
    try {
      await work;
    } finally {
      pendingExports.delete(work);
      if (pendingExports.size === 0) {
        if (finished || (bgImage && deferredFrameCloses.has(bgImage))) {
          bgImage = null;
        }
        flushDeferredFrameCloses();
      }
    }
  }

  /** Ctrl+Shift+R · restoreOnOpen · F1 복귀 재개 — Rust 판정/상태 → 엔진에 싣기. */
  async function restore() {
    try {
      const r = await client.drawRestore(sessionId);
      if (finished) return;
      if (r?.resume) {
        engine.hydrateResumeState(r.resume);
      } else {
        for (const fx of engine.restoreKept(r?.kept ?? null, r?.status ?? 'none')) handleEffect(fx);
      }
    } catch (err) {
      logUi('warn', `draw restore failed: ${formatErrorMessage(err, 'unknown')}`);
    } finally {
      restorePending = false;
      canvasRef?.redraw?.();
    }
  }

  // Alt+Shift+1 또는 F1 복귀 재개: 열자마자 복원. 판서 중 다시 누르면 같은 세션이 true로 한 번 더 온다
  $effect(() => {
    if (session.restoreOnOpen || session.resumeOnOpen) untrack(() => restore());
  });

  // ───────────── 끝내기 · 늦은 끝 ─────────────

  /** 진행 중인 비동기 내보내기를 최대 timeoutMs까지 기다린다. */
  async function flushPendingExports(timeoutMs = 5000) {
    if (pendingExports.size === 0) return;
    let timer;
    await Promise.race([
      Promise.allSettled([...pendingExports]),
      new Promise((resolve) => {
        timer = setTimeout(resolve, timeoutMs);
      }),
    ]);
    if (timer) clearTimeout(timer);
  }

  function clearPostFinishResync() {
    resyncGeneration += 1;
    if (postFinishResyncTimer !== null) {
      clearTimeout(postFinishResyncTimer);
      postFinishResyncTimer = null;
    }
  }

  async function resyncOverlayState(context) {
    if (unmounted || typeof client?.getState !== 'function') return;
    const generation = ++resyncGeneration;
    const st = await safeCall(client, context, () => client.getState());
    // 이전 종료 요청의 응답이 새 판서나 재시도의 상태를 덮지 않게 부모 호출 전에 거른다.
    if (unmounted || generation !== resyncGeneration || session.session !== sessionId || !st.ok || !st.value) return;
    if (st.value.mode?.mode === 'draw' && st.value.mode.session !== sessionId) return;
    onStateSync?.(st.value, sessionId);
    applyState(st.value);
    if (st.value.mode?.mode === 'draw') {
      closing = false;
      finished = false;
    }
  }

  function releaseClosingFrame() {
    const closingImg = bgImage;
    bgImage = null;
    closeFrameSafely(closingImg);
    flushDeferredFrameCloses();
  }

  function schedulePostFinishResync() {
    clearPostFinishResync();
    if (unmounted || typeof client?.getState !== 'function') return;
    postFinishResyncTimer = setTimeout(() => {
      postFinishResyncTimer = null;
      if (!unmounted) {
        void resyncOverlayState('draw.finish.reconcile');
      }
    }, 250);
  }

  /** ZoomDraw → LiveZoom 복귀(그린 내용은 보관하지 않고 현재 확대·이동만 승계). 세션당 한 번. */
  async function returnToZoom(view) {
    if (finished) return;
    finished = true;
    closing = true;
    pendingEarlyRightUp = false;
    clearReadyWatchdog();
    clearPostFinishResync();
    const savedView = view ? { s: view.s, tx: view.tx, ty: view.ty } : { ...engine.view };
    if (readyRaf1 && typeof cancelAnimationFrame === 'function') cancelAnimationFrame(readyRaf1);
    if (readyRaf2 && typeof cancelAnimationFrame === 'function') cancelAnimationFrame(readyRaf2);
    readyRaf1 = 0;
    readyRaf2 = 0;
    try {
      canvasRef?.flushPenMetrics?.();
    } catch {
      // 캔버스가 먼저 내려갔으면 내려갈 때 스스로 보냈다
    }
    const summary = buildFinishSummary();
    await flushPendingExports(5000);
    const finishOpts = { session: sessionId, action: 'returnToZoom', keep: false, view: savedView };
    const res = await safeCall(client, 'draw.finishReturnToZoom', () => client.drawFinish(finishOpts, summary));
    if (!res.ok || /** @type {any} */ (res.value)?.ok === false) {
      if (unmounted) {
        releaseClosingFrame();
        return;
      }
      closing = false;
      finished = false;
      await resyncOverlayState('draw.finishReturnToZoom.resync');
      return;
    }
    releaseClosingFrame();
    schedulePostFinishResync();
  }

  /** 판서 끝(보관 여부는 Rust가 draw.keep·항목 수로 정한다). 세션당 한 번. */
  async function finish(opts = {}) {
    if (finished) return;
    finished = true;
    if (!opts.fromUnmount) closing = true;
    pendingEarlyRightUp = false;
    clearReadyWatchdog();
    clearPostFinishResync();
    flushStyleSaves();
    if (readyRaf1 && typeof cancelAnimationFrame === 'function') cancelAnimationFrame(readyRaf1);
    if (readyRaf2 && typeof cancelAnimationFrame === 'function') cancelAnimationFrame(readyRaf2);
    readyRaf1 = 0;
    readyRaf2 = 0;
    try {
      canvasRef?.flushPenMetrics?.();
    } catch {
      // 캔버스가 먼저 내려갔으면 내려갈 때 스스로 보냈다
    }
    const doc = engine.hasItems() ? engine.exportDocument() : null;
    const summary = buildFinishSummary(doc ?? engine.doc);
    await flushPendingExports(5000);
    if (opts.fromUnmount) {
      releaseClosingFrame();
    }
    const finishOpts = { session: sessionId, keep: true, kept: doc ? { document: doc } : undefined };
    const res = await safeCall(client, 'draw.finish', () => client.drawFinish(finishOpts, summary));
    if (!res.ok || /** @type {any} */ (res.value)?.ok === false) {
      if (unmounted || opts.fromUnmount) {
        releaseClosingFrame();
        return;
      }
      closing = false;
      finished = false;
      await resyncOverlayState('draw.finish.resync');
      return;
    }
    if (!opts.fromUnmount) {
      releaseClosingFrame();
      schedulePostFinishResync();
    }
  }

  $effect(() => {
    void session.session;
    pendingEarlyRightUp = false;
  });

  $effect(() => {
    return () => {
      unmounted = true;
      clearPostFinishResync();
      void finish({ fromUnmount: true });
    };
  });

  /** @param {PointerEvent} e */
  function handleOverlayPointerDown(e) {
    resetIdleTimer();
    if (!canvasReady && session.zoomLinked && e.button === 2) {
      e.preventDefault();
      if (session.deferRightClickUp) {
        pendingEarlyRightUp = true;
        earlyRightPointerId = e.pointerId;
        try {
          e.currentTarget?.setPointerCapture?.(e.pointerId);
        } catch {
          // 일부 환경은 미지원
        }
      } else {
        void returnToZoom(session.initialView);
      }
    }
  }

  /** @param {PointerEvent} e */
  function handleOverlayPointerUp(e) {
    if (pendingEarlyRightUp && e.button === 2 && (earlyRightPointerId === null || earlyRightPointerId === e.pointerId)) {
      e.preventDefault();
      pendingEarlyRightUp = false;
      earlyRightPointerId = null;
      try {
        if (e.currentTarget?.hasPointerCapture?.(e.pointerId)) {
          e.currentTarget.releasePointerCapture(e.pointerId);
        }
      } catch {
        // 무시
      }
      void returnToZoom(session.initialView);
    }
  }

  /** @param {PointerEvent} e */
  function handleOverlayPointerCancel(e) {
    if (earlyRightPointerId !== null && e.pointerId !== earlyRightPointerId) return;
    pendingEarlyRightUp = false;
    earlyRightPointerId = null;
    try {
      if (e.currentTarget?.hasPointerCapture?.(e.pointerId)) {
        e.currentTarget.releasePointerCapture(e.pointerId);
      }
    } catch {
      // 무시
    }
  }

  /** @param {PointerEvent} e */
  function handleOverlayLostPointerCapture(e) {
    if (!pendingEarlyRightUp || earlyRightPointerId !== e.pointerId) return;
    pendingEarlyRightUp = false;
    earlyRightPointerId = null;
  }

  /** @param {MouseEvent} e */
  function handleContextMenu(e) {
    e.preventDefault();
  }
</script>

<svelte:window onkeydown={resetIdleTimer} onblur={() => { pendingEarlyRightUp = false; earlyRightPointerId = null; }} />

<div
  class="ink-draw-overlay {className}"
  data-monitor={monitorId}
  data-board={session.board ? 'true' : undefined}
  role="presentation"
  style:pointer-events={closing ? 'none' : undefined}
  onpointermove={handleOverlayPointerMove}
  onpointerdown={handleOverlayPointerDown}
  onpointerup={handleOverlayPointerUp}
  onpointercancel={handleOverlayPointerCancel}
  onlostpointercapture={handleOverlayLostPointerCapture}
  onpointerleave={handleOverlayPointerLeave}
  onwheel={resetIdleTimer}
  oncontextmenu={handleContextMenu}
>
  <div class="ink-draw-canvas-wrap" data-ready={canvasReady ? 'true' : undefined}>
    <DrawCanvas
      bind:this={canvasRef}
      {client}
      {engine}
      backgroundImage={bgImage}
      {bgFailed}
      readyToPaint={!restorePending}
      nativeCoverActive={nativeCoverReady}
      keyboard={!helpOpen && !closing}
      disabled={closing}
      zoomLinked={Boolean(session.zoomLinked)}
      deferRightClickUp={Boolean(session.deferRightClickUp)}
      {initialCursor}
      styleState={drawStyle}
      {recentBoards}
      {defaultBoardId}
      {saveHints}
      fontFamily={effectiveDrawFont}
      fontWeight={effectiveDrawFontWeight}
      recentFonts={drawRecentFonts}
      {systemFonts}
      onFont={handleDrawFont}
      onFontPreview={handleDrawFontPreview}
      onRequestSystemFonts={ensureSystemFontsLoaded}
      onPinDefaultBoard={handlePinDefaultBoard}
      onStyleChange={handleStyleChange}
      onEffect={handleEffect}
      onUiEvent={handleCanvasUiEvent}
      onPenMetrics={(sample) => fireAndLog(client, 'draw.penMetrics', () => client.drawPenMetrics(sample))}
      onPerfLog={import.meta.env.VITE_SCREEN_INK_PERF === '1' ? (msg) => logUi('info', msg) : undefined}
      onFirstPaint={sendReady}
    />
  </div>

  {#if minimap.visible}
    <div
      class="ink-draw-minimap"
      aria-hidden="true"
      style:right={`${DRAW_MINIMAP_MARGIN_PX}px`}
      style:bottom={`${DRAW_MINIMAP_MARGIN_PX}px`}
    >
      <MiniMap size="sm" viewport={minimap.viewport} label="" />
    </div>
  {/if}

  {#if helpOpen}
    <CheatSheet {client} mode="draw" bind:open={helpOpen} onClose={() => (engine.helpOpen = false)} />
  {/if}
</div>

<style>
  .ink-draw-overlay {
    position: fixed;
    inset: 0;
    overflow: hidden;
    user-select: none;
    touch-action: none;
    background: transparent;
  }

  .ink-draw-canvas-wrap {
    position: absolute;
    inset: 0;
    visibility: hidden;
  }

  .ink-draw-canvas-wrap[data-ready='true'] {
    visibility: visible;
  }

  .ink-draw-canvas-wrap :global(.ink-draw) {
    position: absolute;
    inset: 0;
  }

  .ink-draw-minimap {
    position: absolute;
    pointer-events: none;
    z-index: 20;
  }
</style>
