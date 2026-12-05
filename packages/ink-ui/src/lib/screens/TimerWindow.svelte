<script>
  import { onDestroy, onMount, untrack } from 'svelte';
  import { t } from '../i18n/index.svelte.js';
  import { trackUi } from '../models/telemetryUi.js';
  import {
    CLOCK_FACES,
    TIMER_MODES,
    adjustCountdownSeconds,
    completeTimer,
    createTimerSnapshot,
    evaluateTimer,
    pauseTimer,
    recordLap,
    resetTimer,
    setCountdownDurationSec,
    startTimer,
    switchClockFace,
    switchTimerMode,
  } from '../models/timer/engine.js';
  import { computeAlarmPlan, resolveResumeRecovery } from '../models/timer/alarmPlan.js';
  import { getSoundEntry } from '../models/timer/soundLibrary.js';
  import { LOOKAHEAD_MS, POLL_INTERVAL_MS, createTimerAudioScheduler } from '../models/timer/audioScheduler.js';
  import { createFlipQueue } from '../models/timer/flipQueue.js';
  import { createDisplaySyncController, fromRustSettings } from '../models/timer/timerDisplayPreferences.js';
  import { classifyTimerSurface } from '../models/timer/smartLayout.js';
  import {
    DEFAULT_NORMAL_BOUNDS,
    PROGRAMMATIC_MOVE_LOCK_MS,
    SNAP_DEBOUNCE_MS,
    WIDGET_FORM_PRESETS,
    createWindowModeTracker,
    snapWindowPosition,
  } from '../models/timer/windowBounds.js';
  import TimerShell from '../components/timer/TimerShell.svelte';
  import { attachSelfLayoutReporter } from '../models/selfLayoutReporter.js';

  /**
   * @type {{
   *   client: import('@screen-ink/client').InkClient,
   *   timerId?: number,
   *   initialFace?: 'aperture'|'flip'|'vernier'|'swiss',
   * }}
   */
  let { client, timerId = 1, initialFace = undefined } = $props();

  const initialQueryFace = (() => {
    if (initialFace && CLOCK_FACES.includes(initialFace)) return initialFace;
    if (typeof location !== 'undefined') {
      const f = new URLSearchParams(location.search).get('face');
      if (f && CLOCK_FACES.includes(f)) return f;
    }
    return undefined;
  })();

  let windowLabel = $state(untrack(() => `ink-timer-${timerId || 1}`));
  let platform = $state('macos');
  let isDark = $state(false);

  let winW = $state(typeof window !== 'undefined' ? window.innerWidth || 920 : 920);
  let winH = $state(typeof window !== 'undefined' ? window.innerHeight || 620 : 620);

  let settingsOpen = $state(false);
  let widgetPreset = $state('compact');
  let widgetMode = $state(false);
  let fullscreen = $state(false);
  let alwaysOnTop = $state(false);

  let audioError = $state(null);
  let readonlyNotice = $state(null);
  let excludeNotice = $state(null);
  let audioMutedByOther = $state(false);
  let confirmCloseAllOpen = $state(false);

  let nowMs = $state(typeof performance !== 'undefined' ? performance.now() : Date.now());
  let snap = $state.raw(createTimerSnapshot({
    face: initialQueryFace ?? 'aperture',
    defaultDurationSec: 300,
  }));
  let prefs = $state.raw(fromRustSettings(null));

  let flipQueue = createFlipQueue(['0', '5', '0', '0']);
  let flipSlots = $state.raw(flipQueue.snapshot());

  let modeTracker = createWindowModeTracker();
  let tauriWindow = null;
  let programmaticMoveLock = false;
  let moveLockTimer = null;
  let snapDebounceTimer = null;
  let boundsRefreshTimer = null;
  let reducedMotion = false;
  let syncActiveLoops = () => {};
  let completionClaiming = false;
  let completedTrackedForRun = false;
  /** @type {number | null} */
  let startedAtWallMs = null;
  let boundaryError = $state(null);
  /** @type {HTMLElement | null} */
  let shellEl = $state(null);

  $effect(() => attachSelfLayoutReporter(shellEl, client, windowLabel));

  function currentTimerLayout() {
    if (fullscreen) return 'fullscreen';
    if (widgetMode || surface.snugWidget) return 'widget';
    return 'window';
  }

  /**
   * @param {'start' | 'resume' | 'pause' | 'reset' | 'lap' | 'completed'} action
   * @param {any} [snapOverride]
   */
  function trackTimerRunAction(action, snapOverride = snap) {
    trackUi(client, 'timer_run_action', {
      action,
      mode: snapOverride?.mode === TIMER_MODES.STOPWATCH ? 'stopwatch' : 'countdown',
      face: String(snapOverride?.face || 'aperture'),
      layout: currentTimerLayout(),
      always_on_top: Boolean(alwaysOnTop),
      sound_on: !prefs.muted && Number(prefs.volume) > 0,
    });
  }

  const audio = createTimerAudioScheduler({
    onError: (reason) => {
      audioError = reason;
    },
  });

  const syncCtrl = createDisplaySyncController({
    t,
    updateSetting: (path, val) => client.updateSetting(path, val),
    onChange: (stateSnap) => {
      prefs = stateSnap.prefs;
      readonlyNotice = stateSnap.readonly ? (stateSnap.saveError ?? 'readonly') : stateSnap.saveError;
      audio.applyMix(prefs.volume, prefs.muted);
    },
  });

  let evalState = $derived(evaluateTimer(snap, nowMs));
  let surface = $derived(classifyTimerSurface(winW, winH));

  $effect(() => {
    void client.timerSetActive?.(evalState.hasActiveSession)?.catch?.(() => {});
  });
  let activePlan = $derived(computeAlarmPlan({
    mode: snap.mode,
    totalMs: snap.totalMs,
    remainingMs: evalState.remainingMs,
    elapsedMs: evalState.elapsedMs,
    warningEnabled: prefs.warningEnabled,
    warningLeadSec: prefs.warningLeadSeconds,
    warningDurationSec: prefs.warningDurationSeconds,
    endEnabled: prefs.endEnabled,
    warningFired: snap.warningFired,
  }));

  // R-LOG-1: 제목·설명·남은 시간·랩·좌표가 console.error / ui_log를 통해 진단 ZIP으로 나가지 않도록 마스킹 토큰 등록
  $effect(() => {
    if (typeof window === 'undefined') return;
    window.__INK_REDACT_STRINGS__ = window.__INK_REDACT_STRINGS__ ?? new Map();
    const tokens = [];
    if (snap.title && snap.title.trim().length >= 2) tokens.push(snap.title.trim());
    if (snap.note && snap.note.trim().length >= 2) {
      tokens.push(snap.note.trim());
      for (const line of snap.note.split(/\r?\n/)) {
        const clean = line.trim();
        if (clean.length >= 2) tokens.push(clean);
      }
    }
    window.__INK_REDACT_STRINGS__.set(windowLabel, tokens);
  });

  function readDarkThemeFromDom() {
    if (typeof document === 'undefined') return false;
    const explicit = document.documentElement.dataset.theme;
    if (explicit === 'dark') return true;
    if (explicit === 'light') return false;
    return Boolean(window.matchMedia?.('(prefers-color-scheme: dark)').matches);
  }

  function armProgrammaticLock() {
    programmaticMoveLock = true;
    if (moveLockTimer) clearTimeout(moveLockTimer);
    moveLockTimer = setTimeout(() => {
      programmaticMoveLock = false;
    }, PROGRAMMATIC_MOVE_LOCK_MS);
  }

  async function applyBoundsTwoPass(rect) {
    if (!tauriWindow || !rect) return;
    armProgrammaticLock();
    try {
      const { LogicalPosition, LogicalSize, PhysicalPosition } = await import('@tauri-apps/api/window');
      if (platform === 'windows' && Number.isFinite(rect.physX) && Number.isFinite(rect.physY)) {
        await tauriWindow
          .setPosition(new PhysicalPosition(Math.round(rect.physX), Math.round(rect.physY)))
          .catch(() => {});
      } else {
        await tauriWindow.setPosition(new LogicalPosition(rect.x, rect.y)).catch(() => {});
      }
      await tauriWindow.setSize(new LogicalSize(rect.width, rect.height)).catch(() => {});
      // DPI 다른 모니터 경계 교차 시 OS 스케일 보정용 2-pass 크기 재적용
      await tauriWindow.setSize(new LogicalSize(rect.width, rect.height)).catch(() => {});
    } finally {
      armProgrammaticLock();
    }
  }

  async function refreshCurrentBounds(isSnugNow = false) {
    if (!tauriWindow) return;
    try {
      const [rawScale, pos, size] = await Promise.all([
        tauriWindow.scaleFactor(),
        tauriWindow.outerPosition(),
        tauriWindow.outerSize(),
      ]);
      const scale = Math.max(0.5, rawScale);
      modeTracker.recordBounds({
        x: pos.x / scale,
        y: pos.y / scale,
        width: size.width / scale,
        height: size.height / scale,
        physX: pos.x,
        physY: pos.y,
      }, isSnugNow);
    } catch {
      // ignore in fake/non-tauri
    }
  }

  function scheduleRefreshBounds(isSnugNow = false) {
    if (!tauriWindow) return;
    if (boundsRefreshTimer) clearTimeout(boundsRefreshTimer);
    boundsRefreshTimer = setTimeout(() => {
      boundsRefreshTimer = null;
      if (!programmaticMoveLock) void refreshCurrentBounds(isSnugNow);
    }, 120);
  }

  function preloadSelectedAudio() {
    audio.preloadEntries([
      getSoundEntry('tick', prefs.tickSound),
      getSoundEntry('warning', prefs.warningSound),
      getSoundEntry('end', prefs.endSound),
    ]);
  }

  function scheduleSnapAfterMove() {
    if (!tauriWindow || programmaticMoveLock || modeTracker.state.fullscreen) return;
    if (snapDebounceTimer) clearTimeout(snapDebounceTimer);
    snapDebounceTimer = setTimeout(async () => {
      if (!tauriWindow || programmaticMoveLock || modeTracker.state.fullscreen) return;
      try {
        const [{ currentMonitor }, otherRects] = await Promise.all([
          import('@tauri-apps/api/window'),
          client.timerOtherRects?.() ?? [],
        ]);
        const mon = await currentMonitor().catch(() => null);
        const scale = Math.max(0.5, await tauriWindow.scaleFactor());
        const pos = await tauriWindow.outerPosition();
        const size = await tauriWindow.outerSize();
        const current = {
          x: pos.x / scale,
          y: pos.y / scale,
          width: size.width / scale,
          height: size.height / scale,
        };
        const wa = mon?.workArea
          ? {
              x: mon.workArea.position.x / mon.scaleFactor,
              y: mon.workArea.position.y / mon.scaleFactor,
              width: mon.workArea.size.width / mon.scaleFactor,
              height: mon.workArea.size.height / mon.scaleFactor,
            }
          : { x: 0, y: 0, width: window.screen?.availWidth || 1440, height: window.screen?.availHeight || 900 };
        if (platform === 'windows') {
          const { PhysicalPosition } = await import('@tauri-apps/api/window');
          const currentPhys = {
            x: pos.x,
            y: pos.y,
            width: size.width,
            height: size.height,
          };
          const waPhys = mon?.workArea
            ? {
                x: mon.workArea.position.x,
                y: mon.workArea.position.y,
                width: mon.workArea.size.width,
                height: mon.workArea.size.height,
              }
            : {
                x: Math.round(wa.x * scale),
                y: Math.round(wa.y * scale),
                width: Math.round(wa.width * scale),
                height: Math.round(wa.height * scale),
              };
          const otherPhys = (otherRects || []).map((r) => ({
            label: r.label,
            x: Number.isFinite(r.physX) ? r.physX : r.x * scale,
            y: Number.isFinite(r.physY) ? r.physY : r.y * scale,
            width: Number.isFinite(r.physW) ? r.physW : r.width * scale,
            height: Number.isFinite(r.physH) ? r.physH : r.height * scale,
          }));
          const snappedPhys = snapWindowPosition(currentPhys, waPhys, otherPhys, Math.max(8, Math.round(12 * scale)));
          if (Math.abs(snappedPhys.x - currentPhys.x) > 1 || Math.abs(snappedPhys.y - currentPhys.y) > 1) {
            armProgrammaticLock();
            try {
              await tauriWindow.setPosition(new PhysicalPosition(snappedPhys.x, snappedPhys.y)).catch(() => {});
            } finally {
              armProgrammaticLock();
            }
          }
          modeTracker.recordBounds(
            {
              x: snappedPhys.x / scale,
              y: snappedPhys.y / scale,
              width: snappedPhys.width / scale,
              height: snappedPhys.height / scale,
              physX: snappedPhys.x,
              physY: snappedPhys.y,
            },
            surface.snugWidget || widgetMode,
          );
          return;
        }
        const snapped = snapWindowPosition(current, wa, otherRects);
        if (Math.abs(snapped.x - current.x) > 1 || Math.abs(snapped.y - current.y) > 1) {
          await applyBoundsTwoPass(snapped);
        }
        modeTracker.recordBounds(snapped, surface.snugWidget || widgetMode);
      } catch {
        // ignore
      }
    }, SNAP_DEBOUNCE_MS);
  }

  async function syncAudioOwnershipOnStart() {
    if (!client.timerClaimAudio) return;
    try {
      const res = await client.timerClaimAudio('tick');
      const allowed = Boolean(res?.allowed);
      audioMutedByOther = !allowed;
      audio.setAudioOwnerAllowed(allowed);
    } catch {
      // ignore
    }
  }

  let startPauseInFlight = false;

  async function handleStartPause() {
    if (startPauseInFlight) return;
    startPauseInFlight = true;
    try {
      if (snap.running) {
        const tPause = performance.now();
        nowMs = tPause;
        snap = pauseTimer(snap, tPause);
        startedAtWallMs = null;
        audio.cancelPending(true);
        flipQueue.cancelAll(evaluateTimer(snap, tPause).parts.digits);
        flipSlots = flipQueue.snapshot();
        trackTimerRunAction('pause');
      } else {
        await audio.unlock();
        preloadSelectedAudio();
        completionClaiming = false;
        completedTrackedForRun = false;
        const resumed =
          snap.mode === TIMER_MODES.STOPWATCH
            ? (snap.baseElapsedMs ?? 0) > 0
            : snap.baseRemainingMs > 0 && snap.baseRemainingMs < snap.totalMs;
        audio.resetDedupeKeys();
        await syncAudioOwnershipOnStart();
        const tStart = performance.now();
        nowMs = tStart;
        startedAtWallMs = Date.now();
        snap = startTimer(snap, tStart);
        trackTimerRunAction(resumed ? 'resume' : 'start');
      }
      syncActiveLoops();
    } finally {
      startPauseInFlight = false;
    }
  }

  function handleReset() {
    const t = performance.now();
    nowMs = t;
    audio.cancelPending(true);
    completionClaiming = false;
    completedTrackedForRun = false;
    startedAtWallMs = null;
    snap = resetTimer(snap);
    const ev = evaluateTimer(snap, t);
    flipQueue.cancelAll(ev.parts.digits);
    flipSlots = flipQueue.snapshot();
    syncActiveLoops();
    trackTimerRunAction('reset');
  }

  function handleLap() {
    const t = performance.now();
    nowMs = t;
    snap = recordLap(snap, t);
    trackTimerRunAction('lap');
  }

  function handleSelectFace(face) {
    if (!CLOCK_FACES.includes(face) || snap.face === face) return;
    const t = performance.now();
    nowMs = t;
    snap = switchClockFace(snap, face);
    flipQueue.cancelAll(evaluateTimer(snap, t).parts.digits);
    flipSlots = flipQueue.snapshot();
    syncActiveLoops();
  }

  function handleSwitchMode(mode) {
    if (snap.mode === mode) return;
    const t = performance.now();
    nowMs = t;
    audio.cancelPending(true);
    startedAtWallMs = null;
    snap = switchTimerMode(snap, mode === TIMER_MODES.STOPWATCH ? TIMER_MODES.STOPWATCH : TIMER_MODES.COUNTDOWN, t);
    flipQueue.cancelAll(evaluateTimer(snap, t).parts.digits);
    flipSlots = flipQueue.snapshot();
    syncActiveLoops();
  }

  function handleSelectDurationSec(sec) {
    const t = performance.now();
    nowMs = t;
    audio.cancelPending(true);
    completionClaiming = false;
    startedAtWallMs = null;
    snap = setCountdownDurationSec(snap, sec);
    const ev = evaluateTimer(snap, t);
    flipQueue.cancelAll(ev.parts.digits);
    flipSlots = flipQueue.snapshot();
    syncActiveLoops();
  }

  function handleAdjustSeconds(deltaSec) {
    const t = performance.now();
    nowMs = t;
    const next = adjustCountdownSeconds(snap, deltaSec, t);
    snap = next;
    if (next.running) {
      startedAtWallMs = Date.now();
      audio.cancelPending(true);
    }
    const ev = evaluateTimer(next, t);
    if (snap.face === 'flip') {
      if (flipQueue.updateDigits(ev.parts.digits, t, { immediate: reducedMotion })) {
        flipSlots = flipQueue.snapshot();
        syncActiveLoops();
      }
    }
  }

  async function handleUpdatePref(key, value) {
    if (key === 'excludeFromCapture') {
      try {
        const res = await client.timerSetCaptureExclude?.(Boolean(value));
        if (res && !res.effective && value) {
          excludeNotice = t('timer.status.excludeFailed');
        } else {
          excludeNotice = null;
        }
      } catch {
        excludeNotice = t('timer.status.excludeFailed');
      }
    }
    if (key === 'tickSound' || key === 'warningSound' || key === 'endSound' || key === 'tickEnabled') {
      audio.cancelPending(true);
      if (key === 'tickSound') audio.preloadEntries([getSoundEntry('tick', value)]);
      else if (key === 'warningSound') audio.preloadEntries([getSoundEntry('warning', value)]);
      else if (key === 'endSound') audio.preloadEntries([getSoundEntry('end', value)]);
    }
    await syncCtrl.updatePref(key, value);
  }

  function handlePreviewSound(role, id) {
    void audio.playPreview(role, id, false);
  }

  function handleKnobFeedback() {
    if (prefs.tickEnabled && !prefs.muted && prefs.volume > 0) {
      void audio.playPreview('tick', prefs.tickSound, true);
    }
  }

  async function handleTogglePinTop() {
    const next = !alwaysOnTop;
    alwaysOnTop = next;
    modeTracker.setAlwaysOnTop(next);
    if (tauriWindow) {
      await tauriWindow.setAlwaysOnTop(next).catch(() => {});
    }
  }

  async function handleToggleWidget(presetId = undefined) {
    if (!presetId && widgetMode) {
      const exit = modeTracker.exitWidget();
      widgetMode = false;
      alwaysOnTop = exit?.setAlwaysOnTop ?? false;
      if (tauriWindow && exit) {
        await tauriWindow.setAlwaysOnTop(alwaysOnTop).catch(() => {});
        await applyBoundsTwoPass(exit.target);
      } else {
        winW = DEFAULT_NORMAL_BOUNDS.width;
        winH = DEFAULT_NORMAL_BOUNDS.height;
      }
      return;
    }

    await refreshCurrentBounds(surface.snugWidget || widgetMode);
    if (widgetMode && presetId) {
      // 이미 위젯 모드에서 다른 프리셋 선택
      const dim = WIDGET_FORM_PRESETS[presetId] ?? WIDGET_FORM_PRESETS.compact;
      widgetPreset = dim.id;
      const target = { ...modeTracker.state.widgetBounds, width: dim.width, height: dim.height };
      modeTracker.recordBounds(target, true);
      if (tauriWindow) await applyBoundsTwoPass(target);
      else { winW = dim.width; winH = dim.height; }
      return;
    }

    const enter = modeTracker.enterWidget(presetId ?? widgetPreset);
    if (!enter) return;
    widgetMode = true;
    widgetPreset = modeTracker.state.widgetPreset;
    settingsOpen = false;
    alwaysOnTop = true;
    if (tauriWindow) {
      await tauriWindow.setAlwaysOnTop(true).catch(() => {});
      await applyBoundsTwoPass(enter.target);
    } else {
      winW = enter.target.width;
      winH = enter.target.height;
    }
  }

  async function handleToggleFullscreen() {
    if (!fullscreen) {
      await refreshCurrentBounds(surface.snugWidget || widgetMode);
      modeTracker.enterFullscreen({ settingsOpen, isShrunkSnug: !widgetMode && surface.snugWidget });
      fullscreen = true;
      if (tauriWindow) {
        await tauriWindow.setFullscreen(true).catch(() => {});
      }
    } else {
      const exit = modeTracker.exitFullscreen();
      fullscreen = false;
      if (tauriWindow) {
        await tauriWindow.setFullscreen(false).catch(() => {});
      }
      if (exit) {
        settingsOpen = exit.restoreSettings;
        widgetMode = modeTracker.state.widgetMode;
        alwaysOnTop = exit.restoreAlwaysOnTop;
        if (tauriWindow) {
          await tauriWindow.setAlwaysOnTop(alwaysOnTop).catch(() => {});
          await applyBoundsTwoPass(exit.target);
        }
      }
    }
  }

  async function handleDoubleTapRestore() {
    if (fullscreen) {
      await handleToggleFullscreen();
      return;
    }
    if (widgetMode) {
      await handleToggleWidget();
      return;
    }
    if (tauriWindow) {
      const target = {
        ...modeTracker.state.normalBounds,
        width: DEFAULT_NORMAL_BOUNDS.width,
        height: DEFAULT_NORMAL_BOUNDS.height,
      };
      await applyBoundsTwoPass(target);
    }
  }

  async function handleResizeStart(dir) {
    if (!tauriWindow || fullscreen) return;
    try {
      await tauriWindow.startResizeDragging(dir);
    } catch {
      // ignore
    }
  }

  async function handleMinimize() {
    if (tauriWindow) await tauriWindow.minimize().catch(() => {});
  }

  async function closeSelfCleanly() {
    audio.dispose();
    if (tauriWindow) await tauriWindow.close().catch(() => {});
  }

  function handleConfirmCloseAll(yes) {
    confirmCloseAllOpen = false;
    if (yes) {
      if (typeof client.timerForceCloseAll === 'function') {
        void client.timerForceCloseAll().catch(() => {
          void closeSelfCleanly();
        });
      } else {
        void closeSelfCleanly();
      }
    }
  }

  async function handleSystemResume(tNow) {
    await audio.unlock();
    if (!snap.running || snap.startedAtMs == null) return;
    const monoElapsed = Math.max(0, tNow - snap.startedAtMs);
    const wallElapsed = startedAtWallMs != null ? Math.max(0, Date.now() - startedAtWallMs) : monoElapsed;
    const driftMs = wallElapsed - monoElapsed;
    if (driftMs > 1500) {
      snap = { ...snap, startedAtMs: snap.startedAtMs - driftMs };
      nowMs = tNow;
    }
    if (snap.mode !== TIMER_MODES.COUNTDOWN) {
      audio.cancelPending(true);
      return;
    }
    const rawRem = snap.baseRemainingMs - (tNow - snap.startedAtMs);
    if (rawRem <= 0) {
      const overdueMs = Math.abs(rawRem);
      const rec = resolveResumeRecovery(overdueMs);
      audio.cancelPending(true);
      const resumeGen = audio.generation;
      startedAtWallMs = null;
      snap = completeTimer(snap, tNow);
      if (!completedTrackedForRun) {
        completedTrackedForRun = true;
        trackTimerRunAction('completed');
      }
      flipQueue.cancelAll(evaluateTimer(snap, tNow).parts.digits);
      flipSlots = flipQueue.snapshot();
      if (rec.playEndSoundOnce && prefs.endEnabled) {
        const claim = client.timerClaimAudio ? await client.timerClaimAudio('end').catch(() => ({ allowed: true })) : { allowed: true };
        if (audio.generation !== resumeGen) return;
        if (claim?.allowed) {
          void audio.playPreview('end', prefs.endSound, false);
        }
      }
    } else {
      // 진행 중 복귀 시 지나간 틱 예약만 비우고 새 경계부터 다시 스케줄
      audio.cancelPending(true);
    }
  }

  onMount(() => {
    let alive = true;
    isDark = readDarkThemeFromDom();
    const domObs = typeof MutationObserver !== 'undefined'
      ? new MutationObserver(() => {
          isDark = readDarkThemeFromDom();
        })
      : null;
    domObs?.observe(document.documentElement, { attributes: true, attributeFilter: ['data-theme'] });

    const media = typeof window !== 'undefined' && window.matchMedia
      ? window.matchMedia('(prefers-color-scheme: dark)')
      : null;
    const onMedia = () => { isDark = readDarkThemeFromDom(); };
    media?.addEventListener?.('change', onMedia);

    const motionMedia = typeof window !== 'undefined' && window.matchMedia
      ? window.matchMedia('(prefers-reduced-motion: reduce)')
      : null;
    const syncReducedMotion = () => {
      reducedMotion = Boolean(motionMedia?.matches);
    };
    syncReducedMotion();
    motionMedia?.addEventListener?.('change', syncReducedMotion);

    const onResizeWin = () => {
      winW = window.innerWidth || 920;
      winH = window.innerHeight || 620;
      scheduleRefreshBounds(surface.snugWidget || widgetMode);
    };
    window.addEventListener('resize', onResizeWin);

    const onKeyGlobal = (e) => {
      if (e.isComposing || e.keyCode === 229 || e.defaultPrevented) return;
      const tag = e.target?.tagName?.toLowerCase();
      if (tag === 'input' || tag === 'textarea' || tag === 'select' || e.target?.isContentEditable) return;
      if (e.code === 'Space') {
        e.preventDefault();
        void handleStartPause();
      } else if (e.key === 'Escape' && fullscreen) {
        e.preventDefault();
        void handleToggleFullscreen();
      }
    };
    window.addEventListener('keydown', onKeyGlobal);

    const onBeforeUnload = () => {
      audio.dispose();
    };
    window.addEventListener('beforeunload', onBeforeUnload);

    let unsubResize = null;
    let unsubMove = null;
    if (typeof window !== 'undefined' && window.__TAURI_INTERNALS__) {
      void (async () => {
        try {
          const { getCurrentWindow } = await import('@tauri-apps/api/window');
          if (!alive) return;
          tauriWindow = getCurrentWindow();
          windowLabel = tauriWindow.label;
          const offResize = await tauriWindow.onResized(() => {
            if (!alive) return;
            if (!programmaticMoveLock) scheduleRefreshBounds(surface.snugWidget || widgetMode);
          });
          if (!alive) {
            offResize();
            return;
          }
          unsubResize = offResize;
          const offMove = await tauriWindow.onMoved(() => {
            if (alive) scheduleSnapAfterMove();
          });
          if (!alive) {
            offMove();
            return;
          }
          unsubMove = offMove;
          if (client.whenEventsReady && !(await client.whenEventsReady())) return;
          if (!alive) return;
          const ready = await client.timerReady?.();
          if (!alive) return;
          if (ready) {
            windowLabel = ready.windowLabel || windowLabel;
            platform = ready.platform || platform;
            if (ready.audioOwner && ready.audioOwner !== windowLabel) {
              audioMutedByOther = true;
              audio.setAudioOwnerAllowed(false);
            }
            if (ready.excludeRequested && !ready.excludeEffective) {
              excludeNotice = t('timer.status.excludeFailed');
            }
          }
        } catch {
          // ignore
        }
      })();
    }

    let initializedFaceFromSettings = Boolean(initialQueryFace);
    void client.getState().then((s) => {
      if (!alive || !s) return;
      platform = s.platform || platform;
      syncCtrl.applyRemoteState(s);
      const nextPrefs = fromRustSettings(s.settings);
      if (!initializedFaceFromSettings && CLOCK_FACES.includes(nextPrefs.defaultFace)) {
        initializedFaceFromSettings = true;
        snap = {
          ...createTimerSnapshot({
            face: nextPrefs.defaultFace,
            defaultDurationSec: nextPrefs.defaultDurationSec,
          }),
          title: snap.title,
          note: snap.note,
        };
        const ev = evaluateTimer(snap, performance.now());
        flipQueue.cancelAll(ev.parts.digits);
        flipSlots = flipQueue.snapshot();
      }
    });

    const unsubClient = client.subscribe((ev) => {
      if (ev.type === 'state') {
        platform = ev.state.platform || platform;
        syncCtrl.applyRemoteState(ev.state);
      } else if (ev.type === 'timerAudioOwner') {
        const isOwner = !ev.owner || ev.owner === windowLabel;
        audioMutedByOther = !isOwner;
        audio.setAudioOwnerAllowed(isOwner);
      } else if (ev.type === 'systemPower' && ev.kind === 'resume') {
        void handleSystemResume(performance.now());
      } else if (ev.type === 'timerCloseAll') {
        if (ev.force) {
          void closeSelfCleanly();
        } else if (evalState.hasActiveSession && (!ev.promptOwner || ev.promptOwner === windowLabel)) {
          confirmCloseAllOpen = true;
        } else if (!evalState.hasActiveSession) {
          void closeSelfCleanly();
        }
      }
    });

    // 실행 중이거나 플립 카드가 움직이는 동안에만 60fps rAF·오디오 루프를 가동한다(유휴 시 CPU 0%)
    let rafId = 0;
    /** @type {ReturnType<typeof setInterval> | null} */
    let audioTimer = null;

    const hasActiveFlip = () => snap.face === 'flip' && flipSlots.some((s) => s.flipping);

    const handleCountdownCompleted = (tNow) => {
      if (!alive || !snap.running || snap.mode !== TIMER_MODES.COUNTDOWN || completionClaiming) {
        return false;
      }
      const curEval = evaluateTimer(snap, tNow);
      if (curEval.remainingMs > 0) return false;
      completionClaiming = true;
      nowMs = tNow;
      audio.cancelPending(true);
      const completionGen = audio.generation;
      startedAtWallMs = null;
      snap = completeTimer(snap, tNow);
      if (!completedTrackedForRun) {
        completedTrackedForRun = true;
        trackTimerRunAction('completed');
      }
      flipQueue.cancelAll(['0', '0', '0', '0']);
      flipSlots = flipQueue.snapshot();
      if (prefs.endEnabled) {
        void (async () => {
          const claim = client.timerClaimAudio ? await client.timerClaimAudio('end').catch(() => ({ allowed: true })) : { allowed: true };
          if (!alive || audio.generation !== completionGen) return;
          if (claim?.allowed) {
            void audio.playPreview('end', prefs.endSound, false);
          }
        })();
      }
      syncActiveLoops();
      return true;
    };

    const runAudioTick = () => {
      if (!alive) return;
      const tNow = performance.now();
      if (handleCountdownCompleted(tNow)) return;
      const curEval = evaluateTimer(snap, tNow);
      if (!curEval.running) return;
      const plan = computeAlarmPlan({
        mode: snap.mode,
        totalMs: snap.totalMs,
        remainingMs: curEval.remainingMs,
        elapsedMs: curEval.elapsedMs,
        warningEnabled: prefs.warningEnabled,
        warningLeadSec: prefs.warningLeadSeconds,
        warningDurationSec: prefs.warningDurationSeconds,
        endEnabled: prefs.endEnabled,
        warningFired: snap.warningFired,
      });

      if (plan.shouldTriggerWarningNow && !snap.warningFired) {
        snap = { ...snap, warningFired: true };
        audio.scheduleEntryAtMono(
          'warning',
          prefs.warningSound,
          tNow,
          tNow,
          `warn-${snap.startedAtMs}`,
          plan.warningDurationSeconds,
        );
      }

      if (prefs.tickEnabled && plan.nextTickWaitMs != null && plan.nextTickWaitMs <= LOOKAHEAD_MS) {
        const targetBoundaryMs = tNow + plan.nextTickWaitMs;
        const boundaryId = snap.mode === 'countdown'
          ? `tick-cd-${plan.nextTickRemainingMs}`
          : `tick-sw-${plan.nextTickElapsedMs}`;
        // 카운트다운 종료 0ms 경계에는 틱 대신 종료 알림음만 출력
        if (snap.mode !== 'countdown' || plan.nextTickRemainingMs > 0) {
          audio.scheduleEntryAtMono('tick', prefs.tickSound, targetBoundaryMs, tNow, boundaryId);
        }
      }
    };

    const stepFrame = () => {
      rafId = 0;
      if (!alive) return;
      const tNow = performance.now();
      nowMs = tNow;
      const curEval = evaluateTimer(snap, tNow);
      if (snap.face === 'flip') {
        const changed = flipQueue.updateDigits(curEval.parts.digits, tNow, { immediate: reducedMotion });
        const settled = flipQueue.tick(tNow);
        if (changed || settled) {
          flipSlots = flipQueue.snapshot();
        }
      }
      handleCountdownCompleted(tNow);
      syncActiveLoops();
    };

    syncActiveLoops = () => {
      if (!alive) return;
      if ((snap.running || hasActiveFlip()) && !rafId) {
        rafId = requestAnimationFrame(stepFrame);
      } else if (!snap.running && !hasActiveFlip() && rafId) {
        cancelAnimationFrame(rafId);
        rafId = 0;
      }
      if (snap.running && audioTimer === null) {
        audioTimer = setInterval(runAudioTick, POLL_INTERVAL_MS);
      } else if (!snap.running && audioTimer !== null) {
        clearInterval(audioTimer);
        audioTimer = null;
      }
    };
    syncActiveLoops();

    return () => {
      alive = false;
      syncActiveLoops = () => {};
      if (rafId) cancelAnimationFrame(rafId);
      if (audioTimer !== null) clearInterval(audioTimer);
      if (boundsRefreshTimer) clearTimeout(boundsRefreshTimer);
      if (moveLockTimer) clearTimeout(moveLockTimer);
      if (snapDebounceTimer) clearTimeout(snapDebounceTimer);
      domObs?.disconnect();
      media?.removeEventListener?.('change', onMedia);
      motionMedia?.removeEventListener?.('change', syncReducedMotion);
      window.removeEventListener('resize', onResizeWin);
      window.removeEventListener('keydown', onKeyGlobal);
      window.removeEventListener('beforeunload', onBeforeUnload);
      unsubClient?.();
      unsubResize?.();
      unsubMove?.();
      if (typeof window !== 'undefined' && window.__INK_REDACT_STRINGS__ instanceof Map) {
        window.__INK_REDACT_STRINGS__.delete(windowLabel);
      }
      audio.dispose();
    };
  });

  onDestroy(() => {
    audio.dispose();
  });
</script>

<svelte:boundary
  onerror={(err) => {
    boundaryError = err instanceof Error ? 'render-error' : 'unknown-error';
  }}
>
  <TimerShell
    bind:rootEl={shellEl}
    {snap}
    {evalState}
    {prefs}
    {flipSlots}
    {surface}
    {winW}
    {winH}
    {isDark}
    {platform}
    {settingsOpen}
    {widgetMode}
    {widgetPreset}
    {fullscreen}
    {alwaysOnTop}
    warningActive={activePlan.warningWindowActive}
    {audioError}
    {readonlyNotice}
    {excludeNotice}
    {audioMutedByOther}
    {confirmCloseAllOpen}
    onSelectFace={handleSelectFace}
    onSwitchMode={handleSwitchMode}
    onStartPause={handleStartPause}
    onReset={handleReset}
    onLap={handleLap}
    onSelectDurationSec={handleSelectDurationSec}
    onAdjustSeconds={handleAdjustSeconds}
    onUpdateTitle={(title) => { snap = { ...snap, title }; }}
    onUpdateNote={(note) => { snap = { ...snap, note }; }}
    onUpdatePref={handleUpdatePref}
    onPreviewSound={handlePreviewSound}
    onKnobFeedback={handleKnobFeedback}
    onNewWindow={() => client.run('timer.new')}
    onTogglePinTop={handleTogglePinTop}
    onToggleWidget={handleToggleWidget}
    onToggleFullscreen={handleToggleFullscreen}
    onToggleSettings={() => { settingsOpen = !settingsOpen; }}
    onMinimize={handleMinimize}
    onCloseWindow={() => { void closeSelfCleanly(); }}
    onResizeStart={handleResizeStart}
    onDoubleTapRestore={() => { void handleDoubleTapRestore(); }}
    onConfirmCloseAll={handleConfirmCloseAll}
  />

  {#snippet failed(_error, reset)}
    <div class="boundary-fallback" role="alert">
      <div class="boundary-card">
        <h3>{t('timer.boundary.title')}</h3>
        <p>{t('timer.boundary.desc')}{#if boundaryError} ({boundaryError}){/if}</p>
        <button type="button" onclick={reset}>{t('timer.boundary.retry')}</button>
      </div>
    </div>
  {/snippet}
</svelte:boundary>

<style>
  .boundary-fallback {
    width: 100vw;
    height: 100vh;
    display: grid;
    place-items: center;
    background: var(--ink-surface);
    color: var(--ink-text);
    border-radius: 16px;
    border: 1px solid var(--ink-line);
    padding: 20px;
  }

  .boundary-card {
    max-width: 320px;
    text-align: center;
  }

  .boundary-card h3 {
    margin: 0 0 8px;
    font-size: 15px;
    font-weight: 600;
  }

  .boundary-card p {
    margin: 0 0 14px;
    font-size: 12.5px;
    color: var(--ink-sub);
    line-height: 1.5;
  }

  .boundary-card button {
    border: none;
    background: var(--ink-invert);
    color: var(--ink-on-invert);
    font-size: 13px;
    font-weight: 600;
    padding: 8px 18px;
    border-radius: 8px;
    cursor: pointer;
  }
</style>
