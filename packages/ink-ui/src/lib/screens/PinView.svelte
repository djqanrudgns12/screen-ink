<script>
  import { tick, untrack } from 'svelte';
  import PinResizeHandles from '../components/PinResizeHandles.svelte';
  import { DRAG_START_PX, anchorOf, nextOpacity } from '../models/pin.js';
  import {
    computeCornerFontScale,
    formatResizeHud,
    getHandleHintKey,
    isCornerDir,
  } from '../models/pinResize.js';
  import {
    DEFAULT_CARD_STYLE,
    MAX_PIN_TEXT_BYTES,
    applyRunStyle,
    clampFontSize,
    createStyleHistory,
    inspectSelectionFormat,
    normalizeRuns,
    rebaseRunsForTextEdit,
    resolveDomSelectionOffsets,
    scaleRunsFontSize,
    sliceSegments,
    toggleRunFlag,
    truncateUtf8Bytes,
  } from '../models/pinRichText.js';
  import { createImeGuard } from '../ink/drawKeys.js';
  import { normalizeImageFrame, normalizePinTheme, resolveEffectiveImageFrame } from '../models/pinThemes.js';
  import { attachSelfLayoutReporter } from '../models/selfLayoutReporter.js';
  import { createKeyThrottle, trackUi } from '../models/telemetryUi.js';
  import { locale, syncLang, t } from '../i18n/index.svelte.js';

  const pinTelemetryThrottle = createKeyThrottle(10_000);
  /** 끌기를 놓은 직후 이 시간 안의 더블클릭은 끌기 놓기가 첫 클릭으로 잡힌 것이라 닫지 않는다(ms). */
  const DRAG_DBLCLICK_GUARD_MS = 500;
  /** 첫 축소본을 기다리다 이 시간이 지나도 안 오면 원본을 그린다(ms). */
  const DISPLAY_FALLBACK_MS = 2500;

  /**
   * 클립보드 붙이기 / 화면 고정 창(이미지 · 색상 카드 · 텍스트 카드 · 8방향 리사이즈 · 외부 서식 팝업 연동).
   * @type {{
   *   client: import('@screen-ink/client').InkClient,
   *   pinId?: number,
   *   platform?: 'windows' | 'macos',
   *   directResize?: boolean,
   * }}
   */
  let { client, pinId = 0, platform: platformProp = undefined, directResize = true } = $props();

  /** @type {import('@screen-ink/client').PinView | null} */
  let info = $state.raw(null);
  /** @type {'windows' | 'macos' | null} */
  let statePlatform = $state(null);
  let opacity = $state(100);
  let tip = $state('');
  let hover = $state(false);
  let copiedField = $state('');
  let fitSent = false;
  let textReady = $state(false);
  let reflowTargetRev = $state(0);
  let lastReflowRev = 0;
  /** @type {{themeId: import('@screen-ink/client').PinThemeId, imageFrame: import('@screen-ink/client').PinImageFrame, layoutRev: number} | null} */
  let pendingStyle = null;
  let displayUrl = $state('');
  let activeImageRev = 0;
  /** @type {ReturnType<typeof setTimeout> | undefined} */
  let displayFallbackTimer;

  // 8방향 리사이즈 상태
  let resizing = $state(false);
  let resizeSessionReady = $state(false);
  let resizeDirectActive = $state(false);
  let resizeDir = $state('');
  let resizeHudText = $state('');
  let resizeSnapped100 = $state(false);
  let resizeAspectFree = $state(false);
  let hoverHandleDir = $state(/** @type {string | null} */ (null));
  let cornerStartFontPx = 13;
  let cornerStartW = 280;
  /** @type {Array<Record<string, any>>} */
  let cornerStartRuns = [];

  // 텍스트 핀 서식 & 외부 툴바 연동 상태
  let cardStyle = $state(/** @type {Record<string, any>} */ ({ ...DEFAULT_CARD_STYLE }));
  let runs = $state.raw(/** @type {Array<Record<string, any>>} */ ([]));
  let resizeStepSeq = 0;
  let resizeSessionSeq = 0;
  // 크기 조절 단계는 한 번에 하나만 보낸다(응답 전 프레임은 최신 Shift 상태 하나로 합쳐 응답 뒤 이어 보냄)
  let resizeStepBusy = false;
  /** @type {boolean | null} */
  let resizeStepQueued = null;
  // 그림 휠 확대·축소도 한 번에 하나만(트랙패드 연속 휠이 IPC·창 배치·축소 작업을 쌓지 않게)
  let zoomBusy = false;
  /** @type {{ dy: number, fx: number, fy: number } | null} */
  let zoomQueued = null;

  /** @param {Array<Record<string, any>>} list */
  function cloneRuns(list) {
    return structuredClone($state.snapshot(list));
  }
  const styleHistory = createStyleHistory(
    { text: '', fullText: undefined, truncatedLines: 0, truncatedChars: false, cardStyle: { ...DEFAULT_CARD_STYLE }, runs: [] },
    50,
  );
  let historyTick = $state(0);
  let selectionRange = $state(/** @type {{ start: number, end: number } | null} */ (null));
  let lastAnchorRect = $state(/** @type {{ x: number, y: number, w: number, h: number } | null} */ (null));
  let toolbarOpen = $state(false);
  let toolbarMode = $state(/** @type {'selection'|'card'} */ ('selection'));
  let toolbarSubOpen = $state(false);
  let focusBorrowed = $state(false);
  let bodySelecting = false;

  // 텍스트 핀 인라인 편집 모드 상태
  let editing = $state(false);
  let savingEdit = $state(false);
  let loadingFullText = $state(false);
  let draftText = $state('');
  /** @type {Array<Record<string, any>>} */
  let draftRuns = [];
  let editInitialText = '';
  let editInitialFontPx = DEFAULT_CARD_STYLE.fontSize;
  /** @type {HTMLTextAreaElement | null} */
  let textareaEl = $state(null);
  const imeGuard = createImeGuard();
  /** @type {{ text: string, runs: Array<Record<string, any>> } | null} */
  let imeSnapshot = null;
  /** @type {Promise<void>} */
  let pendingTextSync = Promise.resolve();
  /** @type {Promise<boolean> | null} */
  let commitInFlight = null;
  let suppressBlurCommit = false;
  let deferredReflowRev = 0;
  let viewEpoch = 0;

  /** @type {HTMLDivElement | null} */
  let measureEl = $state(null);
  /** @type {HTMLDivElement | null} */
  let reflowMeasureEl = $state(null);
  /** @type {HTMLDivElement | null} */
  let textBodyEl = $state(null);
  /** @type {HTMLDivElement | null} */
  let rootEl = $state(null);

  $effect(() => attachSelfLayoutReporter(rootEl, client, `ink-pin-${pinId}`));
  /** @type {number | undefined} */
  let tipTimer;
  /** @type {number | undefined} */
  let copiedTimer;
  /** @type {{ x: number, y: number } | null} */
  let down = null;
  // 앱이 창을 커서에 맞춰 옮기는 중(`pin_action('drag')` ~ `dragEnd`)
  let dragging = false;
  let dragSeq = 0;
  let dragEndedAt = 0;
  /** @type {{ el: HTMLElement | null, pointerId: number } | null} */
  let dragCapture = null;

  let resolvedPlatform = $derived(platformProp ?? statePlatform ?? (locale.os === 'mac' ? 'macos' : 'windows'));
  let isMac = $derived(resolvedPlatform === 'macos');
  let themeId = $derived(normalizePinTheme(info?.themeId));
  let imageFrame = $derived(normalizeImageFrame(info?.imageFrame));
  let effectiveImageFrame = $derived(
    info?.kind === 'image' ? resolveEffectiveImageFrame(themeId, imageFrame) : 'theme',
  );
  let isFramedImage = $derived(info?.kind === 'image' && effectiveImageFrame === 'theme');
  let showStudioBar = $derived(
    Boolean(info) && themeId === 'studio-window' && (info.kind !== 'image' || isFramedImage),
  );
  let studioKindLabel = $derived(info ? t(`pin.view.studioKind.${info.kind}`) : '');
  let logicalW = $derived(info ? (info.baseW * info.zoom) / 100 : 0);
  let logicalH = $derived(info ? (info.baseH * info.zoom) / 100 : 0);
  let tinyImage = $derived(info?.kind === 'image' && !isFramedImage && (logicalW < 36 || logicalH < 36));
  let chromeInsets = $derived.by(() => {
    if (!info || info.kind !== 'image' || !isFramedImage) {
      return { left: 0, right: 0, top: 0, bottom: 0 };
    }
    return showStudioBar
      ? { left: 6, right: 6, top: 31, bottom: 6 }
      : { left: 6, right: 6, top: 6, bottom: 6 };
  });

  let handleHintText = $derived.by(() => {
    if (!info || !hoverHandleDir || resizing) return '';
    return t(getHandleHintKey(info.kind, hoverHandleDir));
  });

  let showHint = $derived(
    !resizing &&
      !handleHintText &&
      !toolbarOpen &&
      hover &&
      info?.kind === 'image' &&
      !tinyImage &&
      Math.max(logicalW, 0) >= 180 &&
      Math.max(logicalH, 0) >= 72,
  );

  let textSegments = $derived.by(() => {
    if (info?.kind !== 'text') return [];
    const borrowed = focusBorrowed && selectionRange ? selectionRange : null;
    return sliceSegments(info.text, runs, borrowed);
  });

  let ariaLabel = $derived(
    info?.kind === 'color'
      ? t('pin.view.colorAria', { hex: info.hex })
      : info?.kind === 'text'
        ? t('pin.view.textAria')
        : t('pin.view.aria'),
  );

  function flash(msg) {
    tip = msg;
    clearTimeout(tipTimer);
    tipTimer = setTimeout(() => {
      tip = '';
    }, 1100);
  }

  function flashCopied(field, msg) {
    copiedField = field;
    flash(msg);
    clearTimeout(copiedTimer);
    copiedTimer = setTimeout(() => {
      copiedField = '';
    }, 1200);
  }

  /** @param {{themeId: import('@screen-ink/client').PinThemeId, imageFrame: import('@screen-ink/client').PinImageFrame, layoutRev: number}} ev */
  function applyStyleEvent(ev) {
    if (!info) {
      if (!pendingStyle || ev.layoutRev >= pendingStyle.layoutRev) {
        pendingStyle = ev;
      }
      return;
    }
    const curRev = info.layoutRev ?? 0;
    if (ev.layoutRev < curRev) return;
    const prevTheme = normalizePinTheme(info.themeId);
    info = {
      ...info,
      themeId: ev.themeId,
      imageFrame: ev.imageFrame,
      layoutRev: ev.layoutRev,
    };
    if (toolbarOpen) {
      void syncExternalToolbar();
    }
    if (info.kind === 'text' && !info.awaitFit && prevTheme !== ev.themeId && ev.layoutRev > lastReflowRev) {
      lastReflowRev = ev.layoutRev;
      if (editing) {
        deferredReflowRev = ev.layoutRev;
      } else {
        reflowTargetRev = ev.layoutRev;
      }
    }
  }

  function clampedTextSize(el) {
    const rect = el.getBoundingClientRect();
    return {
      w: Math.min(480, Math.max(180, Math.ceil(rect.width))),
      h: Math.min(420, Math.max(72, Math.ceil(rect.height))),
    };
  }

  function buildToolbarFormat(targetMode = toolbarMode) {
    void historyTick;
    if (info?.kind !== 'text') return { ...cardStyle };
    if (targetMode === 'selection' && selectionRange && selectionRange.end > selectionRange.start) {
      return inspectSelectionFormat(info.text.length, runs, selectionRange.start, selectionRange.end, cardStyle);
    }
    return inspectSelectionFormat(info.text.length, runs, 0, info.text.length, cardStyle);
  }

  function toolbarPayload(targetMode = toolbarMode) {
    return {
      mode: targetMode,
      anchorRect: lastAnchorRect,
      themeId,
      format: buildToolbarFormat(targetMode),
      canUndo: styleHistory.canUndo,
      canRedo: styleHistory.canRedo,
      hasSelection: Boolean(selectionRange && selectionRange.end > selectionRange.start),
    };
  }

  async function openExternalToolbar(targetMode) {
    if (!info || info.kind !== 'text') return;
    toolbarMode = targetMode;
    await client.pinToolbarOpen?.(pinId, toolbarPayload(targetMode))?.catch(() => {});
  }

  async function syncExternalToolbar(extra = {}) {
    if (!toolbarOpen || !info || info.kind !== 'text') return;
    await client.pinToolbarSync?.(pinId, { ...toolbarPayload(toolbarMode), ...extra })?.catch(() => {});
  }

  function commitRichStyle(nextCard, nextRuns) {
    cardStyle = nextCard;
    runs = nextRuns;
    const curFull = styleHistory.current?.fullText;
    styleHistory.push({
      text: info?.kind === 'text' ? info.text : '',
      fullText: curFull,
      truncatedLines: info?.kind === 'text' ? Number(info.truncatedLines ?? 0) : 0,
      truncatedChars: info?.kind === 'text' ? Boolean(info.truncatedChars) : false,
      cardStyle: { ...nextCard },
      runs: cloneRuns(nextRuns),
    });
    historyTick += 1;
    if (selectionRange && !focusBorrowed) {
      void tick().then(() => restoreDomSelection(selectionRange));
    }
    void syncExternalToolbar();
  }

  /** @param {string} targetText */
  function queueTextSync(targetText) {
    const run = pendingTextSync.then(() =>
      client.pinUpdateText
        ? client.pinUpdateText(pinId, targetText)
        : Promise.resolve({
            text: truncateUtf8Bytes(targetText.replace(/\r\n/g, '\n').replace(/\r/g, '\n'), MAX_PIN_TEXT_BYTES),
            truncatedLines: 0,
            truncatedChars: false,
            trimmedBytes: false,
          }),
    );
    pendingTextSync = run.then(
      () => {},
      () => {},
    );
    return run;
  }

  function applyDeferredReflowIfNeeded() {
    if (deferredReflowRev > 0) {
      reflowTargetRev = deferredReflowRev;
      deferredReflowRev = 0;
    }
  }

  function notifyMacTextInputFocus() {
    if (typeof window !== 'undefined') {
      window.dispatchEvent(new CustomEvent('ink-text-focus', { detail: 'pin-editor' }));
    }
  }

  async function enterEditMode() {
    if (!info || info.kind !== 'text' || !textReady || editing || loadingFullText) return;
    const epoch = viewEpoch;
    selectionRange = null;
    lastAnchorRect = null;
    window.getSelection()?.removeAllRanges();
    if (toolbarOpen) {
      void client.pinToolbarClose?.(pinId)?.catch(() => {});
    }

    const prevScrollTop = textBodyEl?.scrollTop ?? 0;
    let sourceText = info.text;
    const isTruncated = Number(info.truncatedLines ?? 0) > 0 || Boolean(info.truncatedChars);
    if (isTruncated) {
      loadingFullText = true;
      try {
        const fetched = await client.pinFullText?.(pinId);
        if (epoch !== viewEpoch) return;
        if (typeof fetched !== 'string') {
          flash(t('pin.edit.loadFailed'));
          return;
        }
        sourceText = fetched;
        if (styleHistory.current && styleHistory.current.fullText === undefined) {
          styleHistory.patchCurrent({ fullText: fetched });
        }
      } catch {
        if (epoch === viewEpoch) flash(t('pin.edit.loadFailed'));
        return;
      } finally {
        loadingFullText = false;
      }
    }

    if (epoch !== viewEpoch || !info || info.kind !== 'text') return;
    editInitialText = sourceText;
    editInitialFontPx = Number(cardStyle.fontSize) || DEFAULT_CARD_STYLE.fontSize;
    draftText = sourceText;
    draftRuns = cloneRuns(runs);
    imeSnapshot = null;
    imeGuard.end(-Infinity);
    editing = true;
    void client.pinAction(pinId, 'focus').catch(() => {});
    await tick();
    if (epoch !== viewEpoch || !editing) return;
    if (textareaEl) {
      textareaEl.focus();
      textareaEl.scrollTop = prevScrollTop;
      const len = textareaEl.value.length;
      textareaEl.setSelectionRange(len, len);
    }
  }

  /** @param {{ forceClose?: boolean }} [opts] */
  function commitEdit(opts = {}) {
    if (commitInFlight) return commitInFlight;
    commitInFlight = saveEdit(opts, viewEpoch).finally(() => {
      savingEdit = false;
      commitInFlight = null;
    });
    return commitInFlight;
  }

  /** @param {{ forceClose?: boolean }} opts @param {number} epoch */
  async function saveEdit(opts, epoch) {
    if (!editing || !info || info.kind !== 'text') {
      await pendingTextSync;
      return true;
    }
    if (imeSnapshot) {
      draftRuns = rebaseRunsForTextEdit(imeSnapshot.text, draftText, imeSnapshot.runs);
      imeSnapshot = null;
    }
    imeGuard.end(-Infinity);
    const prevScrollTop = textareaEl?.scrollTop ?? 0;
    const targetText = draftText;
    const targetRuns = cloneRuns(draftRuns);
    const fontChangedDuringEdit = (Number(cardStyle.fontSize) || DEFAULT_CARD_STYLE.fontSize) !== editInitialFontPx;

    if (targetText === editInitialText) {
      editing = false;
      if (fontChangedDuringEdit) {
        runs = normalizeRuns(info.text.length, targetRuns);
        styleHistory.push({
          text: info.text,
          fullText: styleHistory.current?.fullText,
          truncatedLines: Number(info.truncatedLines ?? 0),
          truncatedChars: Boolean(info.truncatedChars),
          cardStyle: { ...cardStyle },
          runs: cloneRuns(runs),
        });
        historyTick += 1;
      }
      applyDeferredReflowIfNeeded();
      void tick().then(() => {
        if (epoch === viewEpoch && textBodyEl) textBodyEl.scrollTop = prevScrollTop;
      });
      return true;
    }

    savingEdit = true;
    /** @type {import('@screen-ink/client').PinTextUpdateResult | undefined} */
    let res;
    try {
      res = await queueTextSync(targetText);
    } catch {
      if (epoch === viewEpoch) {
        flash(t('pin.edit.saveFailed'));
        if (opts.forceClose) {
          editing = false;
        }
      }
      return false;
    }

    if (epoch !== viewEpoch || !info || info.kind !== 'text') {
      editing = false;
      return true;
    }
    const normalizedFull = truncateUtf8Bytes(
      targetText.replace(/\r\n/g, '\n').replace(/\r/g, '\n'),
      MAX_PIN_TEXT_BYTES,
    );
    const nextDisplay = typeof res?.text === 'string' ? res.text : normalizedFull;
    const nextTruncLines = Number(res?.truncatedLines ?? 0);
    const nextTruncChars = Boolean(res?.truncatedChars);
    info = {
      ...info,
      text: nextDisplay,
      truncatedLines: nextTruncLines,
      truncatedChars: nextTruncChars,
    };
    runs = normalizeRuns(nextDisplay.length, targetRuns);
    editing = false;
    styleHistory.push({
      text: nextDisplay,
      fullText: normalizedFull,
      truncatedLines: nextTruncLines,
      truncatedChars: nextTruncChars,
      cardStyle: { ...cardStyle },
      runs: cloneRuns(runs),
    });
    historyTick += 1;
    if (res?.trimmedBytes) {
      flash(t('pin.edit.maxBytes'));
    }
    trackUi(client, 'pin_action', { action: 'edit_text' });
    applyDeferredReflowIfNeeded();
    void tick().then(() => {
      if (epoch === viewEpoch && textBodyEl) textBodyEl.scrollTop = prevScrollTop;
    });
    return true;
  }

  function onEditorFocus() {
    notifyMacTextInputFocus();
  }

  /** @param {KeyboardEvent} e */
  function onEditorKeyDown(e) {
    if (savingEdit || imeGuard.blocks(e, e.timeStamp || performance.now())) return;
    if (e.key === 'Tab' && !e.ctrlKey && !e.metaKey && !e.altKey) {
      e.preventDefault();
      const el = /** @type {HTMLTextAreaElement} */ (e.currentTarget);
      const start = el.selectionStart ?? draftText.length;
      const end = el.selectionEnd ?? start;
      if (e.shiftKey) {
        // 현재 줄 맨 앞 공백 최대 2칸(또는 탭 1개) 제거
        const lineStart = draftText.lastIndexOf('\n', Math.max(0, start - 1)) + 1;
        const removeLen = draftText.startsWith('  ', lineStart)
          ? 2
          : draftText[lineStart] === '\t' || draftText[lineStart] === ' '
            ? 1
            : 0;
        if (removeLen === 0) return;
        const nextVal = `${draftText.slice(0, lineStart)}${draftText.slice(lineStart + removeLen)}`;
        draftRuns = rebaseRunsForTextEdit(draftText, nextVal, draftRuns);
        draftText = nextVal;
        void tick().then(() => {
          if (textareaEl) {
            const ns = Math.max(lineStart, start - removeLen);
            const ne = Math.max(lineStart, end - removeLen);
            textareaEl.setSelectionRange(ns, ne);
          }
        });
        return;
      }
      const insert = '  ';
      const nextVal = `${draftText.slice(0, start)}${insert}${draftText.slice(end)}`;
      draftRuns = rebaseRunsForTextEdit(draftText, nextVal, draftRuns);
      draftText = nextVal;
      void tick().then(() => {
        if (textareaEl) {
          const caret = start + insert.length;
          textareaEl.setSelectionRange(caret, caret);
        }
      });
    }
  }

  /** @param {Event} e */
  function onEditorInput(e) {
    const el = /** @type {HTMLTextAreaElement} */ (e.currentTarget);
    const nextVal = el.value;
    if (!imeGuard.composing) {
      draftRuns = rebaseRunsForTextEdit(draftText, nextVal, draftRuns);
    }
    draftText = nextVal;
  }

  function onEditorCompStart() {
    imeGuard.start();
    imeSnapshot = { text: draftText, runs: cloneRuns(draftRuns) };
  }

  /** @param {CompositionEvent} e */
  function onEditorCompEnd(e) {
    imeGuard.end(e.timeStamp || performance.now());
    const el = /** @type {HTMLTextAreaElement} */ (e.currentTarget);
    const nextVal = el.value;
    if (imeSnapshot) {
      draftRuns = rebaseRunsForTextEdit(imeSnapshot.text, nextVal, imeSnapshot.runs);
      imeSnapshot = null;
    }
    draftText = nextVal;
  }

  function onEditorBlur() {
    if (!editing || resizing || dragging || suppressBlurCommit) return;
    void commitEdit();
  }

  async function toggleEditMode(e) {
    e?.stopPropagation();
    if (editing) {
      await commitEdit();
    } else {
      await enterEditMode();
    }
  }

  /**
   * @param {'undo'|'redo'} dir
   * @param {any} snap
   * @param {string | undefined} prevFull
   */
  function applyHistorySnapshot(dir, snap, prevFull) {
    if (!snap || !info || info.kind !== 'text') return;
    const epoch = viewEpoch;
    const prevInfo = info;
    const prevCard = { ...cardStyle };
    const prevRuns = cloneRuns(runs);

    cardStyle = snap.cardStyle;
    runs = snap.runs;
    const targetDisplay = typeof snap.text === 'string' ? snap.text : prevInfo.text;
    const targetFull = typeof snap.fullText === 'string' ? snap.fullText : targetDisplay;
    const targetTruncLines = Number(snap.truncatedLines ?? 0);
    const targetTruncChars = Boolean(snap.truncatedChars);
    const textChanged =
      (prevFull !== undefined && typeof snap.fullText === 'string' && prevFull !== targetFull) ||
      targetDisplay !== prevInfo.text ||
      targetTruncLines !== Number(prevInfo.truncatedLines ?? 0) ||
      targetTruncChars !== Boolean(prevInfo.truncatedChars);

    if (textChanged) {
      info = {
        ...prevInfo,
        text: targetDisplay,
        truncatedLines: targetTruncLines,
        truncatedChars: targetTruncChars,
      };
      selectionRange = null;
      lastAnchorRect = null;
      void queueTextSync(targetFull)
        .then((res) => {
          if (epoch !== viewEpoch || !info || info.kind !== 'text' || !res) return;
          info = {
            ...info,
            text: typeof res.text === 'string' ? res.text : targetDisplay,
            truncatedLines: Number(res.truncatedLines ?? 0),
            truncatedChars: Boolean(res.truncatedChars),
          };
        })
        .catch(() => {
          if (epoch !== viewEpoch) return;
          // Rust 동기화 실패 시 히스토리·화면 상태를 직전 상태로 되돌려 불일치를 차단한다
          if (dir === 'undo') {
            styleHistory.redo();
          } else {
            styleHistory.undo();
          }
          info = prevInfo;
          cardStyle = prevCard;
          runs = prevRuns;
          historyTick += 1;
          flash(t('pin.edit.saveFailed'));
          void syncExternalToolbar();
        });
    }
    historyTick += 1;
    if (selectionRange && !focusBorrowed) {
      void tick().then(() => restoreDomSelection(selectionRange));
    }
    void syncExternalToolbar();
  }

  function applyToolbarCommand(cmd) {
    if (!info || info.kind !== 'text' || !cmd) return;
    const textLen = info.text.length;
    const isSel = toolbarMode === 'selection' && selectionRange && selectionRange.end > selectionRange.start;
    const s = isSel ? selectionRange.start : 0;
    const e = isSel ? selectionRange.end : textLen;

    if (cmd.type === 'undo') {
      const prevFull = styleHistory.current?.fullText;
      const prev = styleHistory.undo();
      if (prev) {
        applyHistorySnapshot('undo', prev, prevFull);
      }
      return;
    }
    if (cmd.type === 'redo') {
      const prevFull = styleHistory.current?.fullText;
      const next = styleHistory.redo();
      if (next) {
        applyHistorySnapshot('redo', next, prevFull);
      }
      return;
    }
    if (cmd.type === 'copySelection') {
      const slice = selectionRange ? info.text.slice(selectionRange.start, selectionRange.end) : '';
      void copyTextSlice(slice);
      return;
    }
    if (cmd.type === 'copyAll') {
      void copyAction('copy', 'studio');
      return;
    }
    if (cmd.type === 'clearFormat') {
      if (isSel) {
        commitRichStyle(
          cardStyle,
          applyRunStyle(textLen, runs, s, e, {
            fontSize: null,
            fontFamily: null,
            color: null,
            bg: null,
            bold: null,
            italic: null,
            underline: null,
            strike: null,
          }),
        );
      } else {
        commitRichStyle({ ...DEFAULT_CARD_STYLE }, []);
      }
      return;
    }
    if (cmd.type === 'align') {
      commitRichStyle({ ...cardStyle, align: cmd.value }, runs);
      return;
    }
    if (cmd.type === 'lineHeight') {
      const lh = Number(cmd.value) || 1.52;
      commitRichStyle({ ...cardStyle, lineHeight: lh }, runs);
      return;
    }
    if (cmd.type === 'toggle') {
      const flag = cmd.flag;
      if (!['bold', 'italic', 'underline', 'strike'].includes(flag)) return;
      if (isSel) {
        commitRichStyle(cardStyle, toggleRunFlag(textLen, runs, s, e, flag, cardStyle));
      } else {
        const nextVal = !cardStyle[flag];
        const cleaned = applyRunStyle(textLen, runs, 0, textLen, { [flag]: null });
        commitRichStyle({ ...cardStyle, [flag]: nextVal }, cleaned);
      }
      return;
    }
    if (['fontSize', 'fontFamily', 'color', 'bg'].includes(cmd.type)) {
      const prop = cmd.type;
      const val = prop === 'fontSize' ? clampFontSize(cmd.value) : (cmd.value ?? '');
      if (isSel) {
        commitRichStyle(cardStyle, applyRunStyle(textLen, runs, s, e, { [prop]: val === '' ? null : val }));
      } else {
        const cleaned = applyRunStyle(textLen, runs, 0, textLen, { [prop]: null });
        commitRichStyle({ ...cardStyle, [prop]: val }, cleaned);
      }
    }
  }

  function handleSelectionCheck() {
    if (!info || info.kind !== 'text' || editing || !textBodyEl || resizing || focusBorrowed) return;
    const sel = resolveDomSelectionOffsets(textBodyEl);
    if (!sel || sel.collapsed) {
      if (selectionRange) {
        selectionRange = null;
        lastAnchorRect = null;
        if (toolbarOpen && toolbarMode === 'selection') {
          client.pinToolbarClose?.(pinId)?.catch(() => {});
        }
      }
      return;
    }
    selectionRange = { start: sel.start, end: sel.end };
    const winSel = window.getSelection();
    if (winSel && winSel.rangeCount > 0) {
      const rr = winSel.getRangeAt(0).getBoundingClientRect();
      if (rr.width > 0 || rr.height > 0) {
        lastAnchorRect = { x: rr.left, y: rr.top, w: Math.max(1, rr.width), h: Math.max(1, rr.height) };
      }
    }
    if (!toolbarOpen) {
      void openExternalToolbar('selection');
    } else {
      toolbarMode = 'selection';
      void syncExternalToolbar();
    }
  }

  function restoreDomSelection(rangeOffsets) {
    if (!textBodyEl || !rangeOffsets || rangeOffsets.end <= rangeOffsets.start) return;
    const segs = textBodyEl.querySelectorAll('[data-seg-start]');
    if (!segs.length) return;
    const docRange = document.createRange();
    let startSet = false;
    let endSet = false;
    for (const el of segs) {
      const s = Number(el.getAttribute('data-seg-start'));
      const e = Number(el.getAttribute('data-seg-end'));
      const txtNode = el.firstChild;
      if (!txtNode) continue;
      if (!startSet && rangeOffsets.start >= s && rangeOffsets.start <= e) {
        docRange.setStart(txtNode, Math.min(txtNode.textContent?.length ?? 0, rangeOffsets.start - s));
        startSet = true;
      }
      if (!endSet && rangeOffsets.end >= s && rangeOffsets.end <= e) {
        docRange.setEnd(txtNode, Math.min(txtNode.textContent?.length ?? 0, rangeOffsets.end - s));
        endSet = true;
      }
    }
    if (startSet && endSet) {
      const winSel = window.getSelection();
      winSel?.removeAllRanges();
      winSel?.addRange(docRange);
    }
  }

  $effect(() => {
    const currentClient = client;
    const currentPinId = pinId;
    return untrack(() => {
      let alive = true;
      viewEpoch += 1;
      fitSent = false;
      textReady = false;
      editing = false;
      loadingFullText = false;
      deferredReflowRev = 0;
      imeSnapshot = null;
      imeGuard.end(-Infinity);
      reflowTargetRev = 0;
      lastReflowRev = 0;
      pendingStyle = null;
      styleHistory.reset({
        text: '',
        fullText: undefined,
        truncatedLines: 0,
        truncatedChars: false,
        cardStyle: { ...DEFAULT_CARD_STYLE },
        runs: [],
      });
      historyTick += 1;

      const unsub = currentClient.subscribe((ev) => {
        if (!alive) return;
        if (ev?.type === 'pinStyle' && Number(ev.id) === Number(currentPinId)) {
          applyStyleEvent({
            themeId: normalizePinTheme(ev.themeId),
            imageFrame: normalizeImageFrame(ev.imageFrame),
            layoutRev: Number(ev.layoutRev ?? 0),
          });
        } else if (ev?.type === 'pinImageReady' && Number(ev.id) === Number(currentPinId)) {
          const rev = Number(ev.rev ?? 0);
          if (rev < activeImageRev) return;
          activeImageRev = rev;
          const nextUrl = String(ev.url ?? '');
          if (!nextUrl) return;
          clearTimeout(displayFallbackTimer);
          // 이미 그리는 주소(원본)면 다시 불러오지 않는다 — 큰 원본 BMP를 휠 한 칸마다 다시 받아 풀던 렉 제거
          if (nextUrl === displayUrl) return;
          if (typeof Image !== 'undefined') {
            const pre = new Image();
            pre.onload = () => {
              if (alive && activeImageRev === rev) {
                displayUrl = nextUrl;
              }
            };
            pre.onerror = () => {
              // 축소본을 못 받았고 아직 아무것도 안 그렸으면 원본이라도 그린다
              if (alive && activeImageRev === rev && !displayUrl && info?.kind === 'image') {
                displayUrl = info.url ?? '';
              }
            };
            pre.src = nextUrl;
          } else {
            displayUrl = nextUrl;
          }
        } else if (ev?.type === 'pinEdit' && Number(ev.id) === Number(currentPinId)) {
          void enterEditMode();
        } else if (ev?.type === 'pinToolbarCmd' && Number(ev.pinId) === Number(currentPinId)) {
          applyToolbarCommand(ev.cmd);
        } else if (ev?.type === 'pinToolbarState' && Number(ev.pinId) === Number(currentPinId)) {
          const wasBorrowed = focusBorrowed;
          toolbarOpen = Boolean(ev.open);
          toolbarMode = ev.mode === 'card' ? 'card' : 'selection';
          toolbarSubOpen = Boolean(ev.subOpen);
          focusBorrowed = Boolean(ev.focusBorrowed);
          if (wasBorrowed && !focusBorrowed && selectionRange) {
            void tick().then(() => restoreDomSelection(selectionRange));
          }
        } else if (ev?.type === 'state' && ev.state) {
          if (ev.state.platform) statePlatform = ev.state.platform;
          syncLang(ev.state);
        }
      });

      if (platformProp === undefined) {
        currentClient.getState().then((s) => {
          if (!alive || !s) return;
          statePlatform = s.platform ?? 'windows';
          syncLang(s);
        }).catch(() => {});
      }

      currentClient.pinInfo(currentPinId).then((v) => {
        if (!alive) return;
        if (!v) {
          currentClient.pinAction(currentPinId, 'close').catch(() => {});
          return;
        }
        let initial = {
          ...v,
          themeId: normalizePinTheme(v.themeId),
          imageFrame: normalizeImageFrame(v.imageFrame),
          layoutRev: Number(v.layoutRev ?? 1),
        };
        if (pendingStyle && pendingStyle.layoutRev >= initial.layoutRev) {
          initial = {
            ...initial,
            themeId: pendingStyle.themeId,
            imageFrame: pendingStyle.imageFrame,
            layoutRev: pendingStyle.layoutRev,
          };
        }
        pendingStyle = null;
        info = initial;
        if (initial.kind === 'text') {
          const isTrunc = Number(initial.truncatedLines ?? 0) > 0 || Boolean(initial.truncatedChars);
          styleHistory.reset({
            text: initial.text,
            fullText: isTrunc ? undefined : initial.text,
            truncatedLines: Number(initial.truncatedLines ?? 0),
            truncatedChars: Boolean(initial.truncatedChars),
            cardStyle: { ...cardStyle },
            runs: cloneRuns(runs),
          });
          historyTick += 1;
        }
        if (initial.kind === 'image' && activeImageRev <= 0) {
          if (initial.displayPending) {
            // 큰 그림: 앱이 창 크기 축소본을 만드는 중 — 거대한 원본을 먼저 불러오지 않고 `pinImageReady`를 기다린다
            clearTimeout(displayFallbackTimer);
            displayFallbackTimer = setTimeout(() => {
              if (alive && !displayUrl && info?.kind === 'image') {
                displayUrl = info.url ?? '';
              }
            }, DISPLAY_FALLBACK_MS);
          } else {
            displayUrl = initial.url ?? '';
            activeImageRev = Math.max(activeImageRev, Number(initial.displayRev ?? 0));
          }
        }
        textReady = initial.kind !== 'text' || !initial.awaitFit;
      }).catch(() => {});

      if (typeof window !== 'undefined') {
        window.addEventListener('ink-pin-drag-end', onRustDragEnd);
        window.addEventListener('ink-pin-resize-progress', onRustResizeProgress);
        window.addEventListener('ink-pin-resize-end', onRustResizeEnd);
      }
      return () => {
        alive = false;
        viewEpoch += 1;
        if (typeof window !== 'undefined') {
          window.removeEventListener('ink-pin-drag-end', onRustDragEnd);
          window.removeEventListener('ink-pin-resize-progress', onRustResizeProgress);
          window.removeEventListener('ink-pin-resize-end', onRustResizeEnd);
        }
        if (dragging) onPointerUp();
        if (resizing) void finishLocalResize(true);
        down = null;
        unsub?.();
        clearTimeout(tipTimer);
        clearTimeout(copiedTimer);
        clearTimeout(displayFallbackTimer);
      };
    });
  });

  let needInitialFit = $derived(info?.kind === 'text' && Boolean(info?.awaitFit));

  // 초기 텍스트 핀 1회 DOM 실측(`pinFit`) — 원시 플래그에만 의존해 무관한 info 갱신이 실측을 취소하지 않게 한다
  $effect(() => {
    if (!needInitialFit || fitSent || !measureEl) return;
    let alive = true;
    const fontsReady =
      typeof document !== 'undefined' && document.fonts?.ready
        ? document.fonts.ready.catch(() => {})
        : Promise.resolve();
    (async () => {
      await tick();
      await Promise.race([fontsReady, new Promise((r) => setTimeout(r, 150))]);
      if (!alive || fitSent || !measureEl) return;
      const { w, h } = clampedTextSize(measureEl);
      fitSent = true;
      Promise.resolve(client.pinFit?.(pinId, w, h))
        .then(() => client.pinInfo(pinId))
        .then((fresh) => {
          if (!alive) return;
          if (fresh) {
            const latest = {
              ...fresh,
              themeId: normalizePinTheme(fresh.themeId),
              imageFrame: normalizeImageFrame(fresh.imageFrame),
              layoutRev: Number(fresh.layoutRev ?? 1),
            };
            const curRev = info?.layoutRev ?? 0;
            if (latest.layoutRev < curRev && info) {
              info = {
                ...latest,
                themeId: normalizePinTheme(info.themeId),
                imageFrame: normalizeImageFrame(info.imageFrame),
                layoutRev: curRev,
              };
            } else {
              info = latest;
            }
          } else if (info && info.kind === 'text') {
            info = { ...info, baseW: w, baseH: h, naturalW: w, naturalH: h, awaitFit: false };
          }
          textReady = true;
        })
        .catch(() => {
          if (!alive) return;
          if (info && info.kind === 'text') {
            info = { ...info, baseW: w, baseH: h, naturalW: w, naturalH: h, awaitFit: false };
          }
          textReady = true;
        });
    })();
    return () => {
      alive = false;
    };
  });

  // 테마 변경 후 텍스트 카드 리플로우
  $effect(() => {
    const rev = reflowTargetRev;
    if (!rev || !info || info.kind !== 'text' || info.awaitFit || !reflowMeasureEl) return;
    let alive = true;
    /** @type {ReturnType<typeof setTimeout> | undefined} */
    let reflowTimer;
    const fontsReady =
      typeof document !== 'undefined' && document.fonts?.ready
        ? document.fonts.ready.catch(() => {})
        : Promise.resolve();
    (async () => {
      await tick();
      await Promise.race([fontsReady, new Promise((r) => setTimeout(r, 120))]);
      if (!alive || !reflowMeasureEl || reflowTargetRev !== rev) return;
      reflowTimer = setTimeout(async () => {
        if (!alive || !reflowMeasureEl || reflowTargetRev !== rev) return;
        const { w, h } = clampedTextSize(reflowMeasureEl);
        try {
          await client.pinReflow?.(pinId, rev, w, h);
        } catch {
          // ignore
        }
        if (!alive || reflowTargetRev !== rev) return;
        if (info && info.kind === 'text' && (info.layoutRev ?? 0) === rev) {
          info = { ...info, baseW: w, baseH: h };
        }
        reflowTargetRev = 0;
      }, 0);
    })();
    return () => {
      alive = false;
      clearTimeout(reflowTimer);
    };
  });

  // 문서 전역 pointerup & selectionchange 감시(본문 블록 선택 완료 감지)
  $effect(() => {
    if (!info || info.kind !== 'text') return;
    const onDocUp = () => {
      if (bodySelecting) {
        bodySelecting = false;
        queueMicrotask(handleSelectionCheck);
      }
    };
    document.addEventListener('pointerup', onDocUp);
    return () => document.removeEventListener('pointerup', onDocUp);
  });

  /** @param {unknown} raw */
  function normalizeResizeStart(raw) {
    if (raw && typeof raw === 'object') {
      const obj = /** @type {{ ok?: unknown, direct?: unknown }} */ (raw);
      const ok = Boolean(obj.ok);
      return { ok, direct: ok && Boolean(directResize) && Boolean(obj.direct) };
    }
    if (raw === true) {
      return { ok: true, direct: Boolean(directResize) };
    }
    return { ok: false, direct: false };
  }

  // 8방향 리사이즈 핸들러
  async function startPinResize(dir, shiftFree) {
    if (!info) return;
    const mySessionSeq = ++resizeSessionSeq;
    resizing = true;
    resizeSessionReady = false;
    resizeDirectActive = false;
    resizeDir = dir;
    resizeAspectFree = shiftFree;
    resizeSnapped100 = false;
    cornerStartFontPx = Number(cardStyle.fontSize) || 13;
    cornerStartW = Math.max(1, logicalW);
    cornerStartRuns = cloneRuns(editing ? draftRuns : runs);
    const raw = await client.pinResizeStart?.(pinId, dir, chromeInsets, Boolean(directResize))?.catch(() => null);
    const { ok, direct } = normalizeResizeStart(raw);
    if (!ok) {
      if (mySessionSeq === resizeSessionSeq) {
        resizing = false;
        resizeSessionReady = false;
        resizeDirectActive = false;
        resizeStepQueued = null;
        resizeDir = '';
        resizeHudText = '';
        resizeSnapped100 = false;
        resizeAspectFree = false;
      }
      return;
    }
    if (!resizing || mySessionSeq !== resizeSessionSeq) {
      await client.pinResizeEnd?.(pinId)?.catch(() => {});
      return;
    }
    resizeDirectActive = direct;
    resizeSessionReady = true;
    if (!direct) {
      await stepPinResize(shiftFree);
    }
  }

  async function stepPinResize(shiftFree) {
    if (!resizeSessionReady || resizeDirectActive || !resizing || !info) return;
    if (resizeStepBusy) {
      resizeStepQueued = Boolean(shiftFree);
      return;
    }
    resizeStepBusy = true;
    try {
      await runPinResizeStep(shiftFree);
    } finally {
      resizeStepBusy = false;
    }
    const queued = resizeStepQueued;
    resizeStepQueued = null;
    if (queued !== null && resizing) {
      await stepPinResize(queued);
    }
  }

  /** @param {{ w: number, h: number, scalePct?: number, snapped100?: boolean, aspectFree?: boolean }} res */
  function applyResizeProgress(res) {
    if (!res || !resizing || !info) return;
    info = { ...info, baseW: res.w, baseH: res.h, zoom: 100 };
    resizeSnapped100 = Boolean(res.snapped100);
    resizeAspectFree = Boolean(res.aspectFree);

    let activeFontPx = Number(cardStyle.fontSize) || 13;
    if (info.kind === 'text' && isCornerDir(resizeDir)) {
      if (!resizeAspectFree) {
        const nextFont = computeCornerFontScale(cornerStartFontPx, cornerStartW, res.w);
        const ratio = nextFont / Math.max(1, cornerStartFontPx);
        cardStyle = { ...cardStyle, fontSize: nextFont };
        const scaled = scaleRunsFontSize(cornerStartRuns, ratio);
        if (editing) {
          draftRuns = scaled;
        } else {
          runs = scaled;
        }
        activeFontPx = nextFont;
      } else {
        cardStyle = { ...cardStyle, fontSize: cornerStartFontPx };
        if (editing) {
          draftRuns = cloneRuns(cornerStartRuns);
        } else {
          runs = cornerStartRuns;
        }
      }
    }

    resizeHudText = formatResizeHud({
      kind: info.kind,
      dir: resizeDir,
      w: res.w,
      h: res.h,
      scalePct: res.scalePct,
      snapped100: res.snapped100,
      aspectFree: res.aspectFree,
      fontPx: activeFontPx,
      t,
    });
  }

  async function runPinResizeStep(shiftFree) {
    if (!resizeSessionReady || resizeDirectActive || !resizing || !info) return;
    const seq = ++resizeStepSeq;
    const res = await client.pinResizeStep?.(pinId, shiftFree)?.catch(() => null);
    if (!res || !resizing || seq !== resizeStepSeq) return;
    applyResizeProgress(res);
  }

  /**
   * @param {boolean} notifyRust
   * @param {{ w: number, h: number, zoom?: number } | null} [rustEnded]
   */
  async function finishLocalResize(notifyRust, rustEnded = null) {
    if (!resizing) return;
    const wasTextCorner = info?.kind === 'text' && isCornerDir(resizeDir);
    const wasAspectFree = resizeAspectFree;
    resizing = false;
    resizeSessionReady = false;
    resizeDirectActive = false;
    resizeStepQueued = null;
    resizeDir = '';
    resizeHudText = '';
    resizeSnapped100 = false;
    resizeAspectFree = false;
    const ended = notifyRust ? await client.pinResizeEnd?.(pinId)?.catch(() => null) : rustEnded;
    if (ended && info) {
      info = { ...info, baseW: ended.w, baseH: ended.h, zoom: ended.zoom ?? 100 };
      if (wasTextCorner && !wasAspectFree) {
        const nextFont = computeCornerFontScale(cornerStartFontPx, cornerStartW, ended.w);
        const ratio = nextFont / Math.max(1, cornerStartFontPx);
        cardStyle = { ...cardStyle, fontSize: nextFont };
        const scaled = scaleRunsFontSize(cornerStartRuns, ratio);
        if (editing) {
          draftRuns = scaled;
        } else {
          runs = scaled;
        }
      }
    }
    const finalFont = Number(cardStyle.fontSize) || 13;
    if (wasTextCorner && finalFont !== cornerStartFontPx && !editing) {
      styleHistory.push({
        text: info?.kind === 'text' ? info.text : '',
        fullText: styleHistory.current?.fullText,
        truncatedLines: info?.kind === 'text' ? Number(info.truncatedLines ?? 0) : 0,
        truncatedChars: info?.kind === 'text' ? Boolean(info.truncatedChars) : false,
        cardStyle: { ...cardStyle },
        runs: cloneRuns(runs),
      });
      historyTick += 1;
    }
    if (editing) {
      textareaEl?.focus();
    }
  }

  async function endPinResize() {
    await finishLocalResize(true, null);
  }

  async function resetPinSize() {
    if (!info) return;
    const res = await client.pinResetSize?.(pinId)?.catch(() => null);
    if (res) {
      info = { ...info, baseW: res.w, baseH: res.h, zoom: 100 };
    }
    if (info.kind === 'text' && Number(cardStyle.fontSize) !== DEFAULT_CARD_STYLE.fontSize) {
      if (editing) {
        cardStyle = { ...cardStyle, fontSize: DEFAULT_CARD_STYLE.fontSize };
      } else {
        commitRichStyle({ ...cardStyle, fontSize: DEFAULT_CARD_STYLE.fontSize }, runs);
      }
    }
    flash(t('pin.resize.reset100'));
  }

  function onPointerDown(e) {
    if (e.button === 0) {
      if (editing) suppressBlurCommit = true;
      down = { x: e.clientX, y: e.clientY };
    }
  }

  function onPointerMove(e) {
    if (!hover) hover = true;
    if (dragging) {
      if (e.buttons === 0) onPointerUp();
      return;
    }
    if (!down) return;
    if (e.buttons === 0) {
      down = null;
      return;
    }
    if (Math.hypot(e.clientX - down.x, e.clientY - down.y) >= DRAG_START_PX) {
      down = null;
      dragging = true;
      const seq = ++dragSeq;
      // 앱이 창을 커서에 맞춰 옮기는 동안 놓기(pointerup)를 이 요소가 확실히 받도록 붙잡는다
      try {
        e.currentTarget?.setPointerCapture?.(e.pointerId);
        dragCapture = { el: /** @type {HTMLElement} */ (e.currentTarget), pointerId: e.pointerId };
      } catch {
        // 붙잡기 실패: 앱이 주 단추 상태로 끌기 끝을 판정한다
      }
      client.pinAction(pinId, 'drag').catch(() => {
        if (dragging && dragSeq === seq) finishLocalDrag(false);
      });
    }
  }

  function onWinPointerMove(e) {
    if (dragging && e.buttons === 0) {
      onPointerUp();
    }
    if (resizing && e.buttons === 0) {
      void endPinResize();
    }
  }

  /** @param {boolean} notifyRust */
  function finishLocalDrag(notifyRust) {
    down = null;
    const wasDragging = dragging;
    dragging = false;
    if (wasDragging) {
      dragEndedAt = Date.now();
    }
    const cap = dragCapture;
    dragCapture = null;
    if (cap?.el) {
      try {
        cap.el.releasePointerCapture?.(cap.pointerId);
      } catch {
        // ignore
      }
    }
    if (wasDragging && notifyRust) {
      client.pinAction(pinId, 'dragEnd').catch(() => {});
    }
    if (suppressBlurCommit) {
      suppressBlurCommit = false;
      if (editing) textareaEl?.focus();
    }
  }

  function onPointerUp() {
    finishLocalDrag(true);
  }

  function onWinBlur() {
    // 끌기 시작 전(3px 미만) 대기 좌표만 비운다. 끌기 중 blur(서식 막대 전환·알림 팝업 등)는
    // 끌기를 일찍 끊지 않고, 실제 놓기는 Rust(pin_drag)의 OS 버튼 상태 판정과 종료 신호로 정리한다.
    if (!dragging) {
      down = null;
      const shouldCommitOnWinBlur = editing && !resizing && !suppressBlurCommit;
      suppressBlurCommit = false;
      if (shouldCommitOnWinBlur) {
        void commitEdit();
      }
    }
  }

  /** @param {Event} e */
  function onRustDragEnd(e) {
    const detail = /** @type {CustomEvent<{ id?: number }> | undefined} */ (e)?.detail;
    if (detail?.id != null && Number(detail.id) !== Number(pinId)) return;
    finishLocalDrag(false);
  }

  /** @param {Event} e */
  function onRustResizeProgress(e) {
    const detail = /** @type {CustomEvent<{ id?: number, w?: number, h?: number, scalePct?: number, snapped100?: boolean, aspectFree?: boolean }> | undefined} */ (e)?.detail;
    if (!detail || (detail.id != null && Number(detail.id) !== Number(pinId))) return;
    if (typeof detail.w !== 'number' || typeof detail.h !== 'number') return;
    applyResizeProgress({
      w: detail.w,
      h: detail.h,
      scalePct: detail.scalePct,
      snapped100: detail.snapped100,
      aspectFree: detail.aspectFree,
    });
  }

  /** @param {Event} e */
  function onRustResizeEnd(e) {
    const detail = /** @type {CustomEvent<{ id?: number, w?: number, h?: number, zoom?: number }> | undefined} */ (e)?.detail;
    if (!detail || (detail.id != null && Number(detail.id) !== Number(pinId))) return;
    const ended = typeof detail.w === 'number' && typeof detail.h === 'number'
      ? { w: detail.w, h: detail.h, zoom: detail.zoom ?? 100 }
      : null;
    void finishLocalResize(false, ended);
  }

  /** 끌기 손잡이(그림·색상 본체, 노트 머리, studio 막대) 더블클릭 = 닫기. 끌기를 놓은 직후의 더블클릭은 무시한다. */
  function onDragSurfaceDblClick(e) {
    if (dragging || Date.now() - dragEndedAt < DRAG_DBLCLICK_GUARD_MS) {
      e?.stopPropagation();
      return;
    }
    closePin(e);
  }

  function onContextMenu(e) {
    e.preventDefault();
    client.pinAction(pinId, 'menu').catch(() => {});
  }

  async function onWheel(e) {
    if (!info) return;
    const dy = e.deltaY < 0 ? -1 : e.deltaY > 0 ? 1 : 0;
    const mod = isMac ? e.metaKey || e.ctrlKey : e.ctrlKey;
    if (mod) {
      e.preventDefault();
      if (!dy) return;
      opacity = nextOpacity(opacity, dy);
      flash(t('pin.view.opacity', { pct: opacity }));
      if (pinTelemetryThrottle.shouldTrack('opacity')) {
        trackUi(client, 'pin_action', { action: 'opacity' });
      }
      return;
    }
    if (info.kind === 'text') {
      if (e.shiftKey && dy !== 0) {
        e.preventDefault();
        const prevPx = Number(cardStyle.fontSize) || 13;
        const nextPx = clampFontSize(prevPx + (dy < 0 ? 1 : -1));
        const ratio = nextPx / prevPx;
        if (editing) {
          cardStyle = { ...cardStyle, fontSize: nextPx };
          draftRuns = scaleRunsFontSize(draftRuns, ratio);
        } else {
          commitRichStyle({ ...cardStyle, fontSize: nextPx }, scaleRunsFontSize(runs, ratio));
        }
        const z = await client.pinZoom(pinId, dy, 0.5, 0.5);
        if (typeof z === 'number') {
          info = { ...info, zoom: z };
        }
        flash(`${Math.round(nextPx)}px`);
      }
      return;
    }
    e.preventDefault();
    if (!dy) return;
    const rect = e.currentTarget.getBoundingClientRect();
    const { fx, fy } = anchorOf(e.clientX - rect.left, e.clientY - rect.top, rect.width, rect.height);
    if (zoomBusy) {
      // 앞 단계 응답 전의 휠은 마지막 방향·자리 하나로 합친다
      zoomQueued = { dy, fx, fy };
      return;
    }
    await runImageZoom(dy, fx, fy);
  }

  async function runImageZoom(dy, fx, fy) {
    zoomBusy = true;
    try {
      const next = await client.pinZoom(pinId, dy, fx, fy);
      if (typeof next === 'number' && info) {
        info = { ...info, zoom: next };
        flash(`${next}%`);
        if (pinTelemetryThrottle.shouldTrack('zoom')) {
          trackUi(client, 'pin_action', { action: 'zoom' });
        }
      }
    } catch {
      // 확대 실패는 다음 휠에서 다시 시도
    } finally {
      zoomBusy = false;
    }
    const queued = zoomQueued;
    zoomQueued = null;
    if (queued && info && info.kind !== 'text') {
      await runImageZoom(queued.dy, queued.fx, queued.fy);
    }
  }

  async function copyTextSlice(slice) {
    try {
      await client.pinCopyText?.(pinId, slice);
      flashCopied('selection', t('pin.resize.copiedSelection'));
    } catch {
      flash(t('pin.view.copyFailed'));
    }
  }

  async function onKeyDown(e) {
    if (!info) return;
    const mod = isMac ? e.metaKey : e.ctrlKey;

    if (editing) {
      if (imeGuard.blocks(e, e.timeStamp || performance.now())) return;
      if (e.key === 'Escape') {
        e.preventDefault();
        void commitEdit();
        return;
      }
      if (mod && (e.key === 'Enter' || e.code === 'KeyE')) {
        e.preventDefault();
        void commitEdit();
        return;
      }
      if (mod && e.code === 'KeyW') {
        e.preventDefault();
        void commitEdit({ forceClose: true }).finally(() => {
          client.pinAction(pinId, 'close').catch(() => {});
        });
        return;
      }
      return;
    }

    if (e.key === 'Escape') {
      e.preventDefault();
      if (info.kind === 'text' && toolbarOpen && toolbarSubOpen) {
        await client.pinToolbarSync?.(pinId, { closeSub: true })?.catch(() => {});
        return;
      }
      if (info.kind === 'text' && (toolbarOpen || selectionRange)) {
        selectionRange = null;
        lastAnchorRect = null;
        window.getSelection()?.removeAllRanges();
        await client.pinToolbarClose?.(pinId)?.catch(() => {});
        return;
      }
      client.pinAction(pinId, 'close').catch(() => {});
      return;
    }

    if ((e.key === '0' || e.key === '1') && !e.ctrlKey && !e.metaKey && !e.altKey) {
      e.preventDefault();
      void resetPinSize();
      return;
    }

    if (!mod) return;
    if (e.code === 'KeyE' && info.kind === 'text') {
      e.preventDefault();
      void enterEditMode();
      return;
    }
    if (e.code === 'KeyW') {
      e.preventDefault();
      client.pinAction(pinId, 'close').catch(() => {});
    } else if (e.code === 'KeyC') {
      e.preventDefault();
      // 키를 누르고 있을 때의 자동 반복은 복사를 다시 보내지 않는다(큰 이미지 복사 대기열 폭주 방지)
      if (e.repeat) return;
      if (info.kind === 'text') {
        const curSel = textBodyEl ? resolveDomSelectionOffsets(textBodyEl) : null;
        const activeText = curSel && !curSel.collapsed
          ? curSel.text
          : selectionRange
            ? info.text.slice(selectionRange.start, selectionRange.end)
            : '';
        if (activeText) {
          await copyTextSlice(activeText);
          return;
        }
        await pendingTextSync;
        if (info.text.length === 0 && !info.truncatedLines && !info.truncatedChars) {
          flash(t('pin.edit.emptyNothingToCopy'));
          return;
        }
      }
      try {
        await client.pinAction(pinId, 'copy');
        flashCopied('copy', t('pin.view.copied'));
      } catch {
        flash(t('pin.view.copyFailed'));
      }
    } else if (e.code === 'KeyA' && info.kind === 'text' && textBodyEl) {
      e.preventDefault();
      const range = document.createRange();
      range.selectNodeContents(textBodyEl);
      const winSel = window.getSelection();
      winSel?.removeAllRanges();
      winSel?.addRange(range);
      queueMicrotask(handleSelectionCheck);
    } else if (e.code === 'KeyZ' && info.kind === 'text') {
      e.preventDefault();
      applyToolbarCommand({ type: e.shiftKey ? 'redo' : 'undo' });
    } else if (e.code === 'KeyY' && info.kind === 'text') {
      e.preventDefault();
      applyToolbarCommand({ type: 'redo' });
    } else if (e.code === 'KeyB' && info.kind === 'text') {
      e.preventDefault();
      toolbarMode = selectionRange ? 'selection' : 'card';
      applyToolbarCommand({ type: 'toggle', flag: 'bold' });
    } else if (e.code === 'KeyI' && info.kind === 'text') {
      e.preventDefault();
      toolbarMode = selectionRange ? 'selection' : 'card';
      applyToolbarCommand({ type: 'toggle', flag: 'italic' });
    } else if (e.code === 'KeyU' && info.kind === 'text') {
      e.preventDefault();
      toolbarMode = selectionRange ? 'selection' : 'card';
      applyToolbarCommand({ type: 'toggle', flag: 'underline' });
    } else if (e.code === 'KeyS' && info.kind === 'image') {
      e.preventDefault();
      client.pinAction(pinId, 'save').catch(() => {});
    }
  }

  async function copyAction(action, field, e) {
    e?.stopPropagation();
    if (info?.kind === 'text') {
      if (editing) {
        const ok = await commitEdit();
        if (!ok) return;
      } else {
        await pendingTextSync;
      }
      if (info.text.length === 0 && !info.truncatedLines && !info.truncatedChars) {
        flash(t('pin.edit.emptyNothingToCopy'));
        return;
      }
    }
    try {
      await client.pinAction(pinId, action);
      flashCopied(field, t('pin.view.copied'));
    } catch {
      flash(t('pin.view.copyFailed'));
    }
  }

  function closePin(e) {
    e?.stopPropagation();
    viewEpoch += 1;
    if (editing) {
      editing = false;
      imeSnapshot = null;
      imeGuard.end(-Infinity);
    }
    client.pinAction(pinId, 'close').catch(() => {});
  }

  async function toggleCardToolbar(e) {
    e?.stopPropagation();
    if (editing) {
      const ok = await commitEdit();
      if (!ok) return;
    }
    if (toolbarOpen && toolbarMode === 'card') {
      client.pinToolbarClose?.(pinId)?.catch(() => {});
    } else {
      lastAnchorRect = null;
      void openExternalToolbar('card');
    }
  }
</script>

<svelte:window onkeydown={onKeyDown} onblur={onWinBlur} onpointermove={onWinPointerMove} />

{#snippet headerActions()}
  {#if info?.kind === 'text'}
    <button
      type="button"
      class="ink-pin-studio-btn ink-pin-edit-btn ink-focus"
      class:ink-pin-edit-active={editing}
      disabled={loadingFullText}
      title={editing ? t('pin.edit.done') : t('pin.edit.btn')}
      aria-label={editing ? t('pin.edit.done') : t('pin.edit.btn')}
      aria-pressed={editing}
      onpointerdown={(e) => {
        e.stopPropagation();
        if (editing) e.preventDefault();
      }}
      ondblclick={(e) => e.stopPropagation()}
      onclick={toggleEditMode}
    >
      {#if editing}
        ✓
      {:else}
        <svg viewBox="0 0 16 16" width="9.5" height="9.5" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
          <path d="M11.3 2.7a1.5 1.5 0 0 1 2.1 2.1L5.8 12.4 2.5 13.5l1.1-3.3 7.7-7.5Z" />
        </svg>
      {/if}
    </button>
    <button
      type="button"
      class="ink-pin-studio-btn ink-pin-aa-btn ink-focus"
      class:ink-pin-aa-active={toolbarOpen && toolbarMode === 'card'}
      title={t('pin.toolbar.styleBtn')}
      aria-label={t('pin.toolbar.styleBtn')}
      onpointerdown={(e) => {
        e.stopPropagation();
        if (editing) e.preventDefault();
      }}
      ondblclick={(e) => e.stopPropagation()}
      onclick={toggleCardToolbar}
    >
      Aa
    </button>
  {/if}
  <button
    type="button"
    class="ink-pin-studio-btn ink-pin-copy-btn ink-focus"
    aria-label={t('pin.view.copyAria')}
    onpointerdown={(e) => {
      e.stopPropagation();
      if (editing) e.preventDefault();
    }}
    ondblclick={(e) => e.stopPropagation()}
    onclick={(e) => copyAction('copy', 'studio', e)}
  >
    {#if copiedField === 'studio'}
      ✓
    {:else}
      <svg viewBox="0 0 16 16" width="10" height="10" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
        <rect x="5.5" y="5.5" width="7" height="7" rx="1.4" />
        <path d="M3.5 10.5v-6a1 1 0 0 1 1-1h6" />
      </svg>
    {/if}
  </button>
  <button
    type="button"
    class="ink-pin-studio-btn ink-pin-studio-close ink-focus"
    aria-label={t('pin.view.closeAria')}
    onpointerdown={(e) => {
      e.stopPropagation();
      if (editing) e.preventDefault();
    }}
    ondblclick={(e) => e.stopPropagation()}
    onclick={closePin}
  >
    <span aria-hidden="true">×</span>
  </button>
{/snippet}

{#snippet studioBar()}
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div
    class="ink-pin-studio-bar"
    onpointerdown={onPointerDown}
    onpointermove={onPointerMove}
    onpointerup={onPointerUp}
    onpointercancel={onPointerUp}
    onlostpointercapture={onPointerUp}
    ondblclick={onDragSurfaceDblClick}
  >
    <span class="ink-pin-studio-dots" aria-hidden="true">
      <span class="ink-pin-studio-dot ink-pin-studio-dot-pin"></span>
      <span class="ink-pin-studio-dot"></span>
      <span class="ink-pin-studio-dot"></span>
    </span>
    <span class="ink-pin-studio-title">{editing && info?.kind === 'text' ? t('pin.edit.tag') : studioKindLabel}</span>
    <span class="ink-pin-studio-actions">
      {@render headerActions()}
    </span>
  </div>
{/snippet}

{#snippet renderedTextBody(textInfo, interactive)}
  {#if interactive && editing}
    <textarea
      class="ink-pin-text-body ink-pin-text-editor"
      bind:this={textareaEl}
      value={draftText}
      readonly={savingEdit}
      placeholder={t('pin.edit.emptyPlaceholder')}
      aria-label={t('pin.edit.editorAria')}
      spellcheck="false"
      style:font-size="{cardStyle.fontSize}px"
      style:font-family={cardStyle.fontFamily || undefined}
      style:color={cardStyle.color || undefined}
      style:background-color={cardStyle.bg || undefined}
      style:text-align={cardStyle.align}
      style:line-height={cardStyle.lineHeight}
      style:font-weight={cardStyle.bold ? '700' : undefined}
      style:font-style={cardStyle.italic ? 'italic' : undefined}
      style:text-decoration={[cardStyle.underline ? 'underline' : '', cardStyle.strike ? 'line-through' : ''].filter(Boolean).join(' ') || undefined}
      onpointerdown={(e) => e.stopPropagation()}
      ondblclick={(e) => e.stopPropagation()}
      oncontextmenu={(e) => e.stopPropagation()}
      onfocus={onEditorFocus}
      onkeydown={onEditorKeyDown}
      oninput={onEditorInput}
      oncompositionstart={onEditorCompStart}
      oncompositionend={onEditorCompEnd}
      onblur={onEditorBlur}
    ></textarea>
  {:else if interactive}
    <div
      class="ink-pin-text-body ink-pin-text-selectable"
      role="textbox"
      aria-readonly="true"
      aria-multiline="true"
      tabindex="-1"
      bind:this={textBodyEl}
      style:font-size="{cardStyle.fontSize}px"
      style:font-family={cardStyle.fontFamily || undefined}
      style:color={cardStyle.color || undefined}
      style:background-color={cardStyle.bg || undefined}
      style:text-align={cardStyle.align}
      style:line-height={cardStyle.lineHeight}
      style:font-weight={cardStyle.bold ? '700' : undefined}
      style:font-style={cardStyle.italic ? 'italic' : undefined}
      onpointerdown={(e) => {
        e.stopPropagation();
        bodySelecting = true;
      }}
      ondblclick={(e) => {
        e.stopPropagation();
        queueMicrotask(handleSelectionCheck);
      }}
      onkeyup={(e) => {
        if (e.shiftKey || e.key.startsWith('Arrow')) handleSelectionCheck();
      }}
    >
      {#if textSegments.length === 0}
        <button
          type="button"
          class="ink-pin-text-empty"
          onpointerdown={(e) => e.stopPropagation()}
          ondblclick={(e) => e.stopPropagation()}
          onclick={() => void enterEditMode()}
        >
          {t('pin.edit.emptyHint')}
        </button>
      {:else}
        {#each textSegments as seg (`${seg.start}:${seg.end}`)}<span
          data-seg-start={seg.start}
          data-seg-end={seg.end}
          class:ink-pin-seg-borrowed={seg.borrowedSelected}
          style:font-size={seg.style.fontSize ? `${seg.style.fontSize}px` : undefined}
          style:font-family={seg.style.fontFamily || undefined}
          style:color={seg.style.color || undefined}
          style:background-color={seg.style.bg || undefined}
          style:font-weight={seg.style.bold != null ? (seg.style.bold ? '700' : '400') : undefined}
          style:font-style={seg.style.italic != null ? (seg.style.italic ? 'italic' : 'normal') : undefined}
          style:text-decoration={[(seg.style.underline ?? cardStyle.underline) ? 'underline' : '', (seg.style.strike ?? cardStyle.strike) ? 'line-through' : ''].filter(Boolean).join(' ') || undefined}
        >{seg.text}</span>{/each}
      {/if}
    </div>
  {:else}
    <div class="ink-pin-text-body">{textInfo.text}</div>
  {/if}
{/snippet}

{#snippet textCardContent(textInfo, interactive)}
  {#if showStudioBar}
    {@render studioBar()}
    <div class="ink-pin-text-inner">
      {@render renderedTextBody(textInfo, interactive)}
      {#if textInfo.truncatedLines > 0 || textInfo.truncatedChars}
        <div class="ink-pin-text-foot">
          {textInfo.truncatedLines > 0
            ? t('pin.view.moreLines', { n: textInfo.truncatedLines })
            : t('pin.view.truncatedChars')}
        </div>
      {/if}
    </div>
  {:else}
    <!-- svelte-ignore a11y_no_static_element_interactions -->
    <div
      class="ink-pin-text-head"
      onpointerdown={onPointerDown}
      onpointermove={onPointerMove}
      onpointerup={onPointerUp}
      onpointercancel={onPointerUp}
      onlostpointercapture={onPointerUp}
      ondblclick={onDragSurfaceDblClick}
    >
      <span class="ink-pin-head-left">
        <span class="ink-pin-accent-dot"></span>
        <span class="ink-pin-card-tag">{editing ? t('pin.edit.tag') : 'NOTE'}</span>
      </span>
      <span class="ink-pin-head-actions">
        {@render headerActions()}
      </span>
    </div>
    {@render renderedTextBody(textInfo, interactive)}
    {#if textInfo.truncatedLines > 0 || textInfo.truncatedChars}
      <div class="ink-pin-text-foot">
        {textInfo.truncatedLines > 0
          ? t('pin.view.moreLines', { n: textInfo.truncatedLines })
          : t('pin.view.truncatedChars')}
      </div>
    {/if}
  {/if}
{/snippet}

{#if info}
  <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
  <div
    bind:this={rootEl}
    class="ink-pin-root"
    class:ink-pin-alpha={info.kind === 'image' && info.hasAlpha && !isFramedImage}
    class:ink-pin-image-auto={info.kind === 'image' && !info.hasAlpha && effectiveImageFrame === 'auto'}
    class:ink-pin-image-none={info.kind === 'image' && effectiveImageFrame === 'none'}
    class:ink-pin-card-kind={info.kind !== 'image' || isFramedImage}
    class:ink-pin-text-kind={info.kind === 'text'}
    data-pin-theme={themeId}
    data-pin-image-frame={effectiveImageFrame}
    style:opacity={opacity / 100}
    role="region"
    aria-label={ariaLabel}
    onpointerenter={() => { hover = true; }}
    onpointerleave={() => { hover = false; down = null; hoverHandleDir = null; if (!dragging) suppressBlurCommit = false; }}
    onpointerdown={info.kind === 'text' ? undefined : onPointerDown}
    onpointermove={info.kind === 'text' ? () => { if (!hover) hover = true; } : onPointerMove}
    onpointerup={info.kind === 'text' ? undefined : onPointerUp}
    onpointercancel={info.kind === 'text' ? undefined : onPointerUp}
    onlostpointercapture={info.kind === 'text' ? undefined : onPointerUp}
    ondblclick={info.kind === 'text' ? undefined : onDragSurfaceDblClick}
    oncontextmenu={onContextMenu}
    onwheel={onWheel}
  >
    {#if info.kind === 'text' && info.awaitFit && !textReady}
      <div
        class="ink-pin-text-card ink-pin-text-measure"
        class:ink-pin-studio-card={showStudioBar}
        bind:this={measureEl}
        aria-hidden="true"
      >
        {@render textCardContent(info, false)}
      </div>
    {:else}
      <div class="ink-pin-stage">
        {#if info.kind === 'image'}
          {#if isFramedImage}
            <div class="ink-pin-framed-card" class:ink-pin-studio-card={showStudioBar}>
              {#if showStudioBar}
                {@render studioBar()}
              {/if}
              <div class="ink-pin-image-frame-wrap">
                <div class="ink-pin-image-slot" class:ink-pin-slot-alpha={info.hasAlpha}>
                  {#if displayUrl}
                    <img class="ink-pin-img-contain" src={displayUrl} alt="" draggable="false" />
                  {:else}
                    <div class="ink-pin-placeholder"></div>
                  {/if}
                </div>
              </div>
            </div>
          {:else if tinyImage}
            <div class="ink-pin-tiny-wrap">
              {#if displayUrl}
                <img
                  class="ink-pin-tiny-img"
                  src={displayUrl}
                  alt=""
                  draggable="false"
                  style:width="{logicalW}px"
                  style:height="{logicalH}px"
                />
              {:else}
                <div class="ink-pin-placeholder ink-pin-tiny-img" style:width="{logicalW}px" style:height="{logicalH}px"></div>
              {/if}
            </div>
          {:else if displayUrl}
            <img class="ink-pin-img" src={displayUrl} alt="" draggable="false" />
          {:else}
            <div class="ink-pin-placeholder"></div>
          {/if}
        {:else if info.kind === 'color'}
          <div class="ink-pin-color-card" class:ink-pin-studio-card={showStudioBar}>
            {#if showStudioBar}
              {@render studioBar()}
            {/if}
            <div class="ink-pin-swatch-checker">
              <div class="ink-pin-swatch-fill" style:background-color={info.hex}>
                {#if info.a < 255}
                  <span class="ink-pin-alpha-chip">{Math.round((info.a / 255) * 100)}%</span>
                {/if}
              </div>
            </div>
            <div class="ink-pin-color-meta">
              <button
                type="button"
                class="ink-pin-color-btn ink-pin-hex-row"
                aria-label={t('pin.view.copyHexAria', { hex: info.hex })}
                onpointerdown={(e) => e.stopPropagation()}
                ondblclick={(e) => e.stopPropagation()}
                onclick={(e) => copyAction('copy', 'hex', e)}
              >
                <span class="ink-pin-hex">{info.hex}</span>
                <span class="ink-pin-copy-tag">{copiedField === 'hex' ? '✓' : 'HEX'}</span>
              </button>
              <button
                type="button"
                class="ink-pin-color-btn ink-pin-rgb-row"
                aria-label={t('pin.view.copyRgbAria', { rgb: info.rgb })}
                onpointerdown={(e) => e.stopPropagation()}
                ondblclick={(e) => e.stopPropagation()}
                onclick={(e) => copyAction('copyRgb', 'rgb', e)}
              >
                <span class="ink-pin-rgb">{info.rgb}</span>
                {#if copiedField === 'rgb'}
                  <span class="ink-pin-copy-tag">✓</span>
                {/if}
              </button>
            </div>
          </div>
        {:else}
          <div class="ink-pin-text-card" class:ink-pin-studio-card={showStudioBar} class:ink-pin-editing={editing}>
            {@render textCardContent(info, true)}
          </div>
          {#if reflowTargetRev > 0}
            <div
              class="ink-pin-text-card ink-pin-text-measure"
              class:ink-pin-studio-card={showStudioBar}
              bind:this={reflowMeasureEl}
              aria-hidden="true"
            >
              {@render textCardContent(info, false)}
            </div>
          {/if}
        {/if}
      </div>

      <PinResizeHandles
        active={hover}
        showEdgeCues={hover}
        resizing={resizing}
        directResize={!resizeSessionReady || resizeDirectActive}
        onHoverDir={(dir) => { hoverHandleDir = dir; }}
        onResizeStart={startPinResize}
        onResizeStep={stepPinResize}
        onResizeEnd={endPinResize}
        onResetSize={resetPinSize}
      />

      {#if !showStudioBar && info.kind !== 'text'}
        <div class="ink-pin-chrome" class:ink-pin-chrome-visible={hover || Boolean(tip)}>
          {#if tip}
            <span class="ink-pin-tip">{tip}</span>
          {/if}
          <button
            type="button"
            class="ink-pin-close ink-focus"
            aria-label={t('pin.view.closeAria')}
            onpointerdown={(e) => e.stopPropagation()}
            ondblclick={(e) => e.stopPropagation()}
            onclick={closePin}
          >
            <span aria-hidden="true">×</span>
          </button>
        </div>
      {:else if tip}
        <div class="ink-pin-tip-float">{tip}</div>
      {/if}

      {#if resizing && resizeHudText}
        <div
          class="ink-pin-hint ink-pin-hud"
          class:ink-pin-hud-snap={resizeSnapped100}
          class:ink-pin-hud-free={resizeAspectFree}
        >
          {resizeHudText}
        </div>
      {:else if handleHintText}
        <div class="ink-pin-hint">{handleHintText}</div>
      {:else if showHint}
        <div class="ink-pin-hint">{t('pin.view.hint')}</div>
      {/if}
    {/if}
  </div>
{/if}

<style>
  :global(html[data-view='pin']),
  :global(html[data-view='pin'] body) {
    background: transparent !important;
    margin: 0;
    padding: 0;
    width: 100%;
    height: 100%;
    overflow: hidden;
  }

  .ink-pin-root {
    position: relative;
    width: 100%;
    height: 100%;
    user-select: none;
    cursor: grab;
    overflow: hidden;
    box-sizing: border-box;
    background: transparent;
  }

  .ink-pin-text-kind {
    cursor: default;
  }

  .ink-pin-image-auto {
    border-radius: 8px;
  }

  .ink-pin-image-auto::after {
    content: '';
    position: absolute;
    inset: 0;
    border-radius: 8px;
    box-shadow: inset 0 0 0 1px var(--ink-pt-rim);
    pointer-events: none;
  }

  .ink-pin-alpha::after {
    content: '';
    position: absolute;
    inset: 0;
    border: 1px dashed transparent;
    pointer-events: none;
    transition: border-color var(--ink-t-fast) var(--ink-ease);
  }

  .ink-pin-alpha:hover::after {
    border-color: var(--ink-pt-alpha-hover);
  }

  .ink-pin-root:not(.ink-pin-text-kind):active {
    cursor: grabbing;
  }

  .ink-pin-stage {
    position: relative;
    width: 100%;
    height: 100%;
    overflow: hidden;
  }

  .ink-pin-img {
    display: block;
    width: 100%;
    height: 100%;
    object-fit: fill;
  }

  .ink-pin-tiny-wrap {
    width: 100%;
    height: 100%;
    display: flex;
    align-items: center;
    justify-content: center;
  }

  .ink-pin-tiny-img {
    display: block;
    flex: none;
    object-fit: fill;
  }

  .ink-pin-placeholder {
    width: 100%;
    height: 100%;
    background: var(--ink-pt-checker-bg);
  }

  /* 공통 테마 카드 표면 & Butter Note 상단 골드바 */
  .ink-pin-framed-card,
  .ink-pin-color-card,
  .ink-pin-text-card {
    position: relative;
    width: 100%;
    height: 100%;
    display: flex;
    flex-direction: column;
    border-radius: var(--ink-pt-radius);
    overflow: hidden;
    background: var(--ink-pt-surface);
    border: 1px solid var(--ink-pt-border);
    box-shadow: var(--ink-pt-inset);
    backdrop-filter: blur(var(--ink-pt-blur));
    -webkit-backdrop-filter: blur(var(--ink-pt-blur));
    box-sizing: border-box;
  }

  .ink-pin-root[data-pin-theme='butter-note'] .ink-pin-framed-card::before,
  .ink-pin-root[data-pin-theme='butter-note'] .ink-pin-color-card::before,
  .ink-pin-root[data-pin-theme='butter-note'] .ink-pin-text-card::before {
    content: '';
    position: absolute;
    top: 0;
    left: 0;
    right: 0;
    height: 3px;
    background: var(--ink-pt-gold-bar);
    z-index: 3;
    pointer-events: none;
  }

  /* Studio Window 25px 미니 유틸리티 창 헤더 */
  .ink-pin-studio-card {
    padding: 0 !important;
    gap: 0 !important;
  }

  .ink-pin-studio-bar {
    height: 25px;
    flex: none;
    padding: 0 7px 0 9px;
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 6px;
    background: var(--ink-pt-studio-bg);
    border-bottom: 1px solid var(--ink-pt-studio-border);
    box-sizing: border-box;
    cursor: grab;
  }

  .ink-pin-studio-bar:active {
    cursor: grabbing;
  }

  .ink-pin-studio-dots {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    flex: none;
  }

  .ink-pin-studio-dot {
    width: 6.5px;
    height: 6.5px;
    border-radius: 50%;
    background: var(--ink-pt-studio-dot);
  }

  .ink-pin-studio-dot-pin {
    background: var(--ink-pt-studio-dot-pin);
    box-shadow: var(--ink-pt-studio-dot-glow);
  }

  .ink-pin-studio-title {
    font-family: var(--ink-font-mono);
    font-size: 9.5px;
    font-weight: 600;
    letter-spacing: 0.06em;
    color: var(--ink-pt-studio-title);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .ink-pin-studio-actions,
  .ink-pin-head-actions {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    flex: none;
  }

  .ink-pin-studio-btn {
    height: 16px;
    min-width: 16px;
    padding: 0 4px;
    border: 0;
    border-radius: 999px;
    background: var(--ink-pt-studio-btn-bg);
    color: var(--ink-pt-studio-btn-fg);
    font-family: var(--ink-font-mono);
    font-size: 9px;
    font-weight: 600;
    line-height: 1;
    cursor: pointer;
    display: inline-grid;
    place-items: center;
    transition: background var(--ink-t-fast) var(--ink-ease), color var(--ink-t-fast) var(--ink-ease);
  }

  .ink-pin-studio-btn:hover,
  .ink-pin-aa-active,
  .ink-pin-edit-active {
    background: var(--ink-pt-studio-btn-hover-bg);
    color: var(--ink-pt-studio-btn-hover-fg);
  }

  .ink-pin-aa-active,
  .ink-pin-edit-active {
    background: var(--ink-pt-accent);
    color: var(--ink-pt-on-accent);
  }

  .ink-pin-studio-close {
    font-family: inherit;
    font-size: 11px;
    padding: 0;
  }

  .ink-pin-studio-close:hover {
    background: var(--ink-pt-close-hover-bg);
    color: var(--ink-pt-close-hover-fg);
  }

  /* 이미지 테마 프레임 래퍼 */
  .ink-pin-image-frame-wrap {
    flex: 1;
    min-height: 0;
    min-width: 0;
    padding: 4px;
    display: flex;
    box-sizing: border-box;
  }

  .ink-pin-image-slot {
    flex: 1;
    min-height: 0;
    min-width: 0;
    display: flex;
    align-items: center;
    justify-content: center;
    border-radius: 7px;
    overflow: hidden;
    border: 1px solid var(--ink-pt-hair);
    background: transparent;
  }

  .ink-pin-slot-alpha {
    background-color: var(--ink-pt-checker-bg);
    background-image:
      linear-gradient(45deg, var(--ink-pt-checker-cell) 25%, transparent 25%),
      linear-gradient(-45deg, var(--ink-pt-checker-cell) 25%, transparent 25%),
      linear-gradient(45deg, transparent 75%, var(--ink-pt-checker-cell) 75%),
      linear-gradient(-45deg, transparent 75%, var(--ink-pt-checker-cell) 75%);
    background-size: 12px 12px;
    background-position: 0 0, 0 6px, 6px -6px, -6px 0;
  }

  .ink-pin-img-contain {
    display: block;
    width: 100%;
    height: 100%;
    object-fit: fill;
  }

  /* 색상 카드(반응형 리사이즈) */
  .ink-pin-swatch-checker {
    position: relative;
    flex: 1;
    min-height: 36px;
    background-color: var(--ink-pt-checker-bg);
    background-image:
      linear-gradient(45deg, var(--ink-pt-checker-cell) 25%, transparent 25%),
      linear-gradient(-45deg, var(--ink-pt-checker-cell) 25%, transparent 25%),
      linear-gradient(45deg, transparent 75%, var(--ink-pt-checker-cell) 75%),
      linear-gradient(-45deg, transparent 75%, var(--ink-pt-checker-cell) 75%);
    background-size: 12px 12px;
    background-position: 0 0, 0 6px, 6px -6px, -6px 0;
  }

  .ink-pin-swatch-fill {
    position: relative;
    width: 100%;
    height: 100%;
    box-shadow: var(--ink-pt-swatch-inset);
  }

  .ink-pin-alpha-chip {
    position: absolute;
    left: 8px;
    bottom: 6px;
    padding: 1px 6px;
    border-radius: 999px;
    background: var(--ink-pt-pill-bg);
    color: var(--ink-pt-pill-fg);
    font-family: var(--ink-font-mono);
    font-size: 10px;
    font-weight: 600;
  }

  .ink-pin-color-meta {
    flex: none;
    display: flex;
    flex-direction: column;
    justify-content: center;
    gap: 2px;
    padding: 8px 11px 9px;
    border-top: 1px solid var(--ink-pt-hair);
    background: var(--ink-pt-meta-bg);
  }

  .ink-pin-studio-card .ink-pin-color-meta {
    padding: 5px 10px 6px;
  }

  .ink-pin-color-btn {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    width: 100%;
    border: 0;
    padding: 2px 4px;
    margin: 0 -4px;
    border-radius: 5px;
    background: transparent;
    color: inherit;
    text-align: left;
    cursor: pointer;
    transition: background var(--ink-t-fast) var(--ink-ease);
  }

  .ink-pin-color-btn:hover {
    background: var(--ink-pt-hover-bg);
  }

  .ink-pin-hex {
    font-family: var(--ink-font-mono);
    font-size: 14px;
    font-weight: 700;
    letter-spacing: 0.02em;
    color: var(--ink-pt-ink);
    line-height: 1.2;
  }

  .ink-pin-rgb {
    font-family: var(--ink-font-mono);
    font-size: 11px;
    color: var(--ink-pt-ink-sub);
    line-height: 1.2;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .ink-pin-copy-tag {
    font-family: var(--ink-font-mono);
    font-size: 9.5px;
    font-weight: 600;
    letter-spacing: 0.04em;
    color: var(--ink-pt-chip-fg);
    padding: 1px 5px;
    border-radius: 4px;
    background: var(--ink-pt-chip-bg);
  }

  /* 텍스트 노트 카드 */
  .ink-pin-text-card {
    gap: 6px;
    padding: 8px 13px 11px;
    color: var(--ink-pt-ink);
  }

  .ink-pin-text-inner {
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
    gap: 6px;
    padding: 9px 13px 11px;
    box-sizing: border-box;
    overflow: hidden;
  }

  .ink-pin-text-measure {
    position: fixed;
    top: 0;
    left: 0;
    width: max-content;
    height: auto;
    min-width: 180px;
    max-width: 480px;
    max-height: 420px;
    visibility: hidden;
    pointer-events: none;
  }

  .ink-pin-text-measure .ink-pin-text-body,
  .ink-pin-text-measure .ink-pin-text-inner {
    flex: none;
    overflow: visible;
  }

  .ink-pin-text-head {
    height: 22px;
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 6px;
    flex: none;
    cursor: grab;
  }

  .ink-pin-text-head:active {
    cursor: grabbing;
  }

  .ink-pin-head-left {
    display: inline-flex;
    align-items: center;
    gap: 6px;
  }

  .ink-pin-head-actions {
    opacity: 0;
    transition: opacity var(--ink-t-fast) var(--ink-ease);
  }

  .ink-pin-root:hover .ink-pin-head-actions,
  .ink-pin-root:focus-within .ink-pin-head-actions,
  .ink-pin-editing .ink-pin-head-actions {
    opacity: 1;
  }

  .ink-pin-text-card.ink-pin-editing {
    border-color: var(--ink-pt-accent);
    box-shadow: var(--ink-pt-inset), inset 0 0 0 1px var(--ink-pt-accent);
  }

  .ink-pin-accent-dot {
    width: 6.5px;
    height: 6.5px;
    border-radius: 50%;
    background: var(--ink-pt-accent);
    box-shadow: var(--ink-pt-dot-glow);
    flex: none;
  }

  .ink-pin-card-tag {
    font-family: var(--ink-font-mono);
    font-size: 9.5px;
    font-weight: 600;
    letter-spacing: 0.08em;
    color: var(--ink-pt-ink-muted);
  }

  .ink-pin-text-body {
    font-family: var(--ink-font-body);
    font-size: 13px;
    line-height: 1.52;
    color: var(--ink-pt-ink);
    white-space: pre-wrap;
    word-break: break-word;
    overflow-y: auto;
    overflow-x: hidden;
    flex: 1;
    min-height: 0;
    padding-right: 2px;
  }

  .ink-pin-text-selectable {
    user-select: text;
    -webkit-user-select: text;
    cursor: text;
  }

  .ink-pin-text-editor {
    width: 100%;
    margin: 0;
    padding: 0 2px 0 0;
    border: 0;
    outline: none;
    resize: none;
    background: transparent;
    box-sizing: border-box;
    user-select: text;
    -webkit-user-select: text;
    caret-color: var(--ink-pt-accent);
    appearance: none;
  }

  .ink-pin-text-editor::placeholder {
    color: var(--ink-pt-ink-muted);
    opacity: 0.72;
  }

  .ink-pin-text-empty {
    display: inline-block;
    padding: 0;
    border: 0;
    background: transparent;
    color: var(--ink-pt-ink-muted);
    font: inherit;
    opacity: 0.75;
    cursor: text;
    text-align: left;
  }

  .ink-pin-text-empty:hover {
    opacity: 1;
  }

  .ink-pin-text-body::-webkit-scrollbar {
    width: 5px;
  }

  .ink-pin-text-body::-webkit-scrollbar-thumb {
    border-radius: 999px;
    background: var(--ink-pt-scroll);
  }

  .ink-pin-seg-borrowed {
    background: var(--ink-pt-sel-borrowed) !important;
    border-radius: 2px;
  }

  .ink-pin-text-foot {
    flex: none;
    padding-top: 5px;
    border-top: 1px solid var(--ink-pt-hair);
    font-size: 10.5px;
    color: var(--ink-pt-ink-muted);
  }

  .ink-pin-chrome {
    position: absolute;
    top: 7px;
    right: 7px;
    display: flex;
    align-items: center;
    gap: 5px;
    opacity: 0;
    pointer-events: none;
    transition: opacity var(--ink-t-fast) var(--ink-ease);
    z-index: 7;
  }

  .ink-pin-chrome-visible,
  .ink-pin-root:hover .ink-pin-chrome,
  .ink-pin-root:focus-within .ink-pin-chrome {
    opacity: 1;
    pointer-events: auto;
  }

  .ink-pin-close {
    width: 22px;
    height: 22px;
    padding: 0;
    border: 1px solid var(--ink-pt-pill-border);
    border-radius: 50%;
    background: var(--ink-pt-pill-bg);
    color: var(--ink-pt-pill-fg);
    font-size: 14px;
    line-height: 1;
    cursor: pointer;
    pointer-events: auto;
    display: grid;
    place-items: center;
    backdrop-filter: blur(8px);
    transition: background var(--ink-t-fast) var(--ink-ease), transform var(--ink-t-fast) var(--ink-ease);
  }

  .ink-pin-close:hover {
    background: var(--ink-pt-close-hover-bg);
    color: var(--ink-pt-close-hover-fg);
    transform: scale(1.06);
  }

  .ink-pin-tip,
  .ink-pin-tip-float {
    padding: 3px 8px;
    border-radius: 999px;
    background: var(--ink-pt-pill-bg);
    border: 1px solid var(--ink-pt-pill-border);
    color: var(--ink-pt-pill-fg);
    font-family: var(--ink-font-mono);
    font-size: 11px;
    font-weight: 500;
    backdrop-filter: blur(8px);
    pointer-events: none;
  }

  .ink-pin-tip-float {
    position: absolute;
    top: 30px;
    right: 8px;
    z-index: 8;
  }

  .ink-pin-hint {
    position: absolute;
    left: 50%;
    bottom: 8px;
    transform: translateX(-50%);
    padding: 3px 9px;
    border-radius: 999px;
    background: var(--ink-pt-pill-bg);
    border: 1px solid var(--ink-pt-pill-border);
    color: var(--ink-pt-pill-fg);
    font-size: 10.5px;
    white-space: nowrap;
    pointer-events: none;
    backdrop-filter: blur(8px);
    z-index: 7;
  }

  .ink-pin-hud {
    font-family: var(--ink-font-mono);
    font-size: 11px;
    font-weight: 600;
  }

  .ink-pin-hud-snap {
    border-color: var(--ink-pt-accent);
  }

  .ink-pin-hud-free {
    color: var(--ink-pt-free-aspect);
  }
</style>
