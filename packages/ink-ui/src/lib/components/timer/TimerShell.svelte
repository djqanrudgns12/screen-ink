<script>
  import { onDestroy } from 'svelte';
  import { t } from '../../i18n/index.svelte.js';
  import { CLOCK_FACES, PRESET_MINUTES, formatDurationLabel } from '../../models/timer/engine.js';
  import { TIMER_FONT_CATALOG } from '../../models/timer/fontMetrics.js';
  import {
    computeSmartTypography,
    isCompactControls,
    isWidgetPopoverFullSheet,
    resolveWidgetHeadline,
  } from '../../models/timer/smartLayout.js';
  import { timerDrag } from '../../models/timer/timerDrag.js';
  import Icon from '../../icons/Icon.svelte';
  import ApertureFace from './faces/ApertureFace.svelte';
  import SplitFlapFace from './faces/SplitFlapFace.svelte';
  import VernierFace from './faces/VernierFace.svelte';
  import SwissFace from './faces/SwissFace.svelte';
  import LapTimeline from './LapTimeline.svelte';
  import TimerSettingsPanel from './TimerSettingsPanel.svelte';
  import WidgetDisplayPopover from './WidgetDisplayPopover.svelte';
  import TimerResizeHandles from './TimerResizeHandles.svelte';
  import TimeDirectInputPopover from './TimeDirectInputPopover.svelte';

  /**
   * @type {{
   *   snap: any,
   *   evalState: any,
   *   prefs: any,
   *   flipSlots: any[],
   *   surface: any,
   *   winW: number,
   *   winH: number,
   *   isDark: boolean,
   *   platform?: 'macos'|'windows'|string,
   *   windowMode?: 'normal'|'widget'|'maximized'|'fullscreen',
   *   settingsOpen: boolean,
   *   widgetMode: boolean,
   *   widgetPreset: string,
   *   maximized?: boolean,
   *   fullscreen: boolean,
   *   alwaysOnTop: boolean,
   *   resizingDir?: string | null,
   *   timeInputOpen?: boolean,
   *   warningActive?: boolean,
   *   audioError?: string | null,
   *   readonlyNotice?: string | null,
   *   excludeNotice?: string | null,
   *   audioMutedByOther?: boolean,
   *   confirmCloseAllOpen?: boolean,
   *   onSelectFace: (face: string) => void,
   *   onSwitchMode: (mode: 'countdown'|'stopwatch') => void,
   *   onStartPause: () => void,
   *   onReset: () => void,
   *   onLap: () => void,
   *   onSelectDurationSec: (sec: number) => void,
   *   onAdjustSeconds: (deltaSec: number) => void,
   *   onApplyDirectTime?: (sec: number, autoStart?: boolean) => void,
   *   onOpenTimeInput?: () => void,
   *   onCloseTimeInput?: () => void,
   *   onUpdateTitle: (title: string) => void,
   *   onUpdateNote: (note: string) => void,
   *   onUpdatePref: (key: string, val: any) => void,
   *   onPreviewSound: (role: 'tick'|'warning'|'end', id: string) => void,
   *   onKnobFeedback?: () => void,
   *   onNewWindow: () => void,
   *   onTogglePinTop: () => void,
   *   onToggleWidget: (preset?: string) => void,
   *   onToggleMaximize?: () => void,
   *   onToggleFullscreen: () => void,
   *   onToggleSettings: () => void,
   *   onMinimize: () => void,
   *   onCloseWindow: () => void,
   *   onDragStart?: (opts?: { unmaximizeRatioX?: number | null, unmaximizeRatioY?: number | null }) => void,
   *   onDragEnd?: () => void,
   *   onResizeStart: (dir: string) => void,
   *   onResizeEnd?: () => void,
   *   onDoubleTapRestore: () => void,
   *   onConfirmCloseAll?: (yes: boolean) => void,
   *   rootEl?: HTMLElement | null,
   * }}
   */
  let {
    snap,
    evalState,
    prefs,
    flipSlots,
    surface,
    winW,
    winH,
    isDark = false,
    platform = 'macos',
    windowMode = 'normal',
    settingsOpen = false,
    widgetMode = false,
    widgetPreset = 'compact',
    maximized = false,
    fullscreen = false,
    alwaysOnTop = false,
    resizingDir = null,
    timeInputOpen = false,
    warningActive = false,
    audioError = null,
    readonlyNotice = null,
    excludeNotice = null,
    audioMutedByOther = false,
    confirmCloseAllOpen = false,
    onSelectFace,
    onSwitchMode,
    onStartPause,
    onReset,
    onLap,
    onSelectDurationSec,
    onAdjustSeconds,
    onApplyDirectTime = undefined,
    onOpenTimeInput = undefined,
    onCloseTimeInput = undefined,
    onUpdateTitle,
    onUpdateNote,
    onUpdatePref,
    onPreviewSound,
    onKnobFeedback = undefined,
    onNewWindow,
    onTogglePinTop,
    onToggleWidget,
    onToggleMaximize = undefined,
    onToggleFullscreen,
    onToggleSettings,
    onMinimize,
    onCloseWindow,
    onDragStart = undefined,
    onDragEnd = undefined,
    onResizeStart,
    onResizeEnd = undefined,
    onDoubleTapRestore,
    onConfirmCloseAll = undefined,
    rootEl = $bindable(null),
  } = $props();

  let mainEl = $state(null);
  let noteEl = $state(null);
  let mainW = $state(560);
  let mainH = $state(340);
  let widgetPopoverOpen = $state(false);
  let idle = $state(false);
  let prevTitlePx = 0;
  let prevNotePx = 0;

  $effect(() => {
    if (!fullscreen || settingsOpen || timeInputOpen || confirmCloseAllOpen || typeof window === 'undefined') {
      idle = false;
      return;
    }
    let timerId = null;
    const armIdle = () => {
      idle = false;
      if (timerId) clearTimeout(timerId);
      timerId = setTimeout(() => {
        idle = true;
      }, 3000);
    };
    armIdle();
    window.addEventListener('pointermove', armIdle, { passive: true });
    window.addEventListener('pointerdown', armIdle, { passive: true });
    window.addEventListener('keydown', armIdle);
    return () => {
      if (timerId) clearTimeout(timerId);
      window.removeEventListener('pointermove', armIdle);
      window.removeEventListener('pointerdown', armIdle);
      window.removeEventListener('keydown', armIdle);
    };
  });

  $effect(() => {
    const el = mainEl;
    if (!el || typeof ResizeObserver === 'undefined') return;
    const ro = new ResizeObserver((entries) => {
      for (const entry of entries) {
        const cw = Math.round(entry.contentRect.width);
        const ch = Math.round(entry.contentRect.height);
        if (cw > 0) mainW = cw;
        if (ch > 0) mainH = ch;
      }
    });
    ro.observe(el);
    return () => ro.disconnect();
  });

  $effect(() => {
    void snap.note;
    void typo.notePx;
    void typo.noteMaxHeightPx;
    void mainW;
    if (!noteEl) return;
    noteEl.style.height = 'auto';
    noteEl.style.height = `${Math.min(noteEl.scrollHeight, typo.noteMaxHeightPx)}px`;
  });

  onDestroy(() => {
    prevTitlePx = 0;
    prevNotePx = 0;
  });

  let typo = $derived.by(() => {
    const res = computeSmartTypography({
      mainW,
      mainH,
      snugWidget: surface.snugWidget,
      title: snap.title,
      note: snap.note,
      titleScale: prefs.titleScale,
      noteScale: prefs.noteScale,
      noteAlign: prefs.noteAlign,
      layoutFocus: prefs.layoutFocus,
      prevTitlePx,
      prevNotePx,
    });
    prevTitlePx = res.titlePx;
    prevNotePx = res.notePx;
    return res;
  });

  let compactControls = $derived(isCompactControls(surface, mainW));
  let widgetFullSheet = $derived(isWidgetPopoverFullSheet(mainW, mainH, winW, winH));
  let isDrawer = $derived(surface.narrowDrawer || winW < 820);
  let widgetHeadline = $derived(resolveWidgetHeadline(snap.title, snap.note, t('timer.widget.defaultHeadline')));
  let activeFontCss = $derived((TIMER_FONT_CATALOG[prefs.fontId] ?? TIMER_FONT_CATALOG.mono).cssFamily);
  let isExpanded = $derived(maximized || fullscreen);
  let isCompactQuiet = $derived(Boolean((surface.snugWidget || surface.form === 'strip' || surface.form === 'tile') && !isExpanded));
  let growFactor = $derived(Number(surface.grow ?? 0));
  let currentCountdownSec = $derived(Math.max(1, Math.round((snap.totalMs || 300000) / 1000)));
  let dragOpts = $derived({
    enabled: !settingsOpen && !timeInputOpen && !confirmCloseAllOpen && !widgetPopoverOpen,
    isExpanded,
    onDragStart,
    onDragEnd,
    onDoubleClick: onToggleMaximize ?? onDoubleTapRestore,
  });

  const FACE_KEYS = {
    aperture: 'timer.face.aperture',
    flip: 'timer.face.flip',
    vernier: 'timer.face.vernier',
    swiss: 'timer.face.swiss',
  };

  function notifyTextFocus(place) {
    if (typeof window !== 'undefined') {
      window.dispatchEvent(new CustomEvent('ink-text-focus', { detail: place }));
    }
  }

  function handleTitleKeyDown(e) {
    if (e.isComposing || e.keyCode === 229) return;
    if (e.key === 'Enter' || e.key === 'Escape') {
      e.preventDefault();
      e.stopPropagation();
      e.currentTarget.blur();
    }
  }

  function handleNoteKeyDown(e) {
    if (e.isComposing || e.keyCode === 229) return;
    if (e.key === 'Escape' || ((e.metaKey || e.ctrlKey) && e.key === 'Enter')) {
      e.preventDefault();
      e.stopPropagation();
      e.currentTarget.blur();
    }
  }

  let primaryLabel = $derived(
    evalState.running
      ? t('timer.action.pause')
      : evalState.completed
        ? t('timer.action.restart')
        : evalState.paused
          ? t('timer.action.resume')
          : t('timer.action.start'),
  );
</script>

<div
  bind:this={rootEl}
  class="timer-shell"
  class:snug={surface.snugWidget}
  class:widget={widgetMode}
  class:maximized
  class:fullscreen
  class:expanded={isExpanded}
  class:quiet={isCompactQuiet}
  class:idle
  class:force-show-chrome={widgetPopoverOpen || timeInputOpen || confirmCloseAllOpen || settingsOpen}
  class:completed={evalState.completed}
  data-platform={platform}
  data-window-mode={windowMode}
  data-expanded={isExpanded ? 'true' : 'false'}
  data-form={surface.form ?? 'card'}
  data-idle={idle ? 'true' : 'false'}
  data-face={snap.face}
  data-mode={snap.mode}
  style:--grow={growFactor}
  tabindex="-1"
>
  <TimerResizeHandles
    disabled={isExpanded}
    {resizingDir}
    {onResizeStart}
    {onResizeEnd}
    {onDoubleTapRestore}
    onCornerDoubleClick={onToggleFullscreen}
  />

  <!-- 보더리스 위젯 상단 드래그 바 & 시계 4종 탭 -->
  <header class="ts-topbar" use:timerDrag={dragOpts}>
    <div class="ts-brand-tabs">
      {#if !surface.snugWidget && surface.showHeaderModes !== false}
        <div class="face-tabs" role="tablist" aria-label={t('timer.appTitle')} data-no-drag="true">
          {#each CLOCK_FACES as face (face)}
            <button
              type="button"
              role="tab"
              aria-selected={snap.face === face}
              class="face-tab"
              class:active={snap.face === face}
              data-face-tab={face}
              onclick={() => onSelectFace(face)}
            >
              {t(FACE_KEYS[face])}
            </button>
          {/each}
        </div>

        <div class="mode-seg" role="group" aria-label={t('timer.mode.countdown')} data-no-drag="true">
          <button
            type="button"
            class:active={snap.mode === 'countdown'}
            onclick={() => onSwitchMode('countdown')}
          >
            {t('timer.mode.countdown')}
          </button>
          <button
            type="button"
            class:active={snap.mode === 'stopwatch'}
            onclick={() => onSwitchMode('stopwatch')}
          >
            {t('timer.mode.stopwatch')}
          </button>
        </div>
      {:else}
        <span class="snug-headline">{widgetHeadline}</span>
      {/if}
    </div>

    <div class="ts-win-tools" data-no-drag="true">
      {#if !surface.snugWidget}
        <button
          type="button"
          class="icon-btn"
          title={t('timer.action.newWindow')}
          aria-label={t('timer.action.newWindow')}
          onclick={onNewWindow}
        >
          <span class="plus-glyph" aria-hidden="true">+</span>
        </button>
      {/if}
      <button
        type="button"
        class="icon-btn"
        class:accent-on={alwaysOnTop}
        title={t('timer.action.pinTop')}
        aria-label={t('timer.action.pinTop')}
        onclick={onTogglePinTop}
      >
        <Icon name="pin" size={14} accent={alwaysOnTop} />
      </button>
      <button
        type="button"
        class="icon-btn"
        class:accent-on={widgetMode}
        title={widgetMode ? t('timer.action.exitWidget') : t('timer.action.widget')}
        aria-label={widgetMode ? t('timer.action.exitWidget') : t('timer.action.widget')}
        onclick={() => onToggleWidget()}
      >
        <Icon name="layout-grid" size={13} />
      </button>
      {#if !surface.snugWidget || maximized}
        <button
          type="button"
          class="icon-btn"
          class:accent-on={maximized}
          data-maximize-btn="true"
          title={maximized ? t('timer.action.restore') : t('timer.action.maximize')}
          aria-label={maximized ? t('timer.action.restore') : t('timer.action.maximize')}
          onclick={() => (onToggleMaximize ?? onDoubleTapRestore)?.()}
        >
          <Icon name={maximized ? 'window-restore' : 'window-maximize'} size={13} />
        </button>
      {/if}
      {#if !surface.snugWidget || fullscreen}
        <button
          type="button"
          class="icon-btn"
          class:accent-on={fullscreen}
          data-fullscreen-btn="true"
          title={fullscreen ? t('timer.action.exitFullscreen') : t('timer.action.fullscreen')}
          aria-label={fullscreen ? t('timer.action.exitFullscreen') : t('timer.action.fullscreen')}
          onclick={onToggleFullscreen}
        >
          <svg width="13" height="13" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
            {#if fullscreen}
              <polyline points="4 14 10 14 10 20" />
              <polyline points="20 10 14 10 14 4" />
              <line x1="14" y1="10" x2="21" y2="3" />
              <line x1="3" y1="21" x2="10" y2="14" />
            {:else}
              <polyline points="15 3 21 3 21 9" />
              <polyline points="9 21 3 21 3 15" />
              <line x1="21" y1="3" x2="14" y2="10" />
              <line x1="3" y1="21" x2="10" y2="14" />
            {/if}
          </svg>
        </button>
      {/if}
      <button
        type="button"
        class="icon-btn"
        class:accent-on={settingsOpen || widgetPopoverOpen}
        title={t('timer.action.settings')}
        aria-label={t('timer.action.settings')}
        data-settings-toggle="true"
        onclick={() => {
          if (surface.snugWidget) widgetPopoverOpen = !widgetPopoverOpen;
          else onToggleSettings();
        }}
      >
        <Icon name="settings" size={14} />
      </button>
      {#if !surface.snugWidget}
        <button
          type="button"
          class="icon-btn"
          title={t('timer.action.minimize')}
          aria-label={t('timer.action.minimize')}
          onclick={onMinimize}
        >
          <Icon name="window-minimize" size={13} />
        </button>
      {/if}
      <button
        type="button"
        class="icon-btn close-btn"
        title={t('timer.action.close')}
        aria-label={t('timer.action.close')}
        onclick={onCloseWindow}
      >
        <Icon name="close" size={13} />
      </button>
    </div>
  </header>

  <div class="ts-body">
    <main class="ts-main" bind:this={mainEl} use:timerDrag={dragOpts}>
      <!-- 비차단 상태 배너 -->
      {#if audioError || readonlyNotice || excludeNotice || (audioMutedByOther && prefs.tickEnabled && evalState.running)}
        <div class="ts-notices" role="status">
          {#if audioError}<span class="notice warn">{t('timer.status.audioError')}</span>{/if}
          {#if readonlyNotice}<span class="notice warn">{readonlyNotice === 'readonly' ? t('timer.status.readonly') : readonlyNotice}</span>{/if}
          {#if excludeNotice}<span class="notice warn">{excludeNotice}</span>{/if}
          {#if audioMutedByOther && prefs.tickEnabled && evalState.running}
            <span class="notice info">{t('timer.status.audioMutedOwner')}</span>
          {/if}
        </div>
      {/if}

      <div class="ts-stage" class:strip-row={surface.form === 'strip'} style:--clock-scale={surface.dialScale * typo.focusClockScale}>
        {#if evalState.completed}
          <div class="done-pill">{t('timer.status.completed')}</div>
        {/if}

        <div class="clock-slot">
          {#if snap.face === 'aperture'}
            <ApertureFace
              mode={snap.mode}
              parts={evalState.parts}
              ratio={evalState.progress}
              {isDark}
              fontId={prefs.fontId}
              {warningActive}
              completed={evalState.completed}
              snugWidget={surface.snugWidget}
              scaleFactor={surface.dialScale * typo.focusClockScale}
              {onAdjustSeconds}
              {onKnobFeedback}
              {onOpenTimeInput}
            />
          {:else if snap.face === 'flip'}
            <SplitFlapFace
              mode={snap.mode}
              parts={evalState.parts}
              slots={flipSlots}
              {isDark}
              fontId={prefs.fontId}
              {warningActive}
              completed={evalState.completed}
              snugWidget={surface.snugWidget}
              scaleFactor={surface.dialScale * typo.focusClockScale}
              {onAdjustSeconds}
              {onKnobFeedback}
              {onOpenTimeInput}
            />
          {:else if snap.face === 'vernier'}
            <VernierFace
              mode={snap.mode}
              parts={evalState.parts}
              remainingMs={evalState.remainingMs}
              elapsedMs={evalState.elapsedMs}
              {isDark}
              fontId={prefs.fontId}
              {warningActive}
              completed={evalState.completed}
              snugWidget={surface.snugWidget}
              scaleFactor={surface.dialScale * typo.focusClockScale}
              {onAdjustSeconds}
              {onKnobFeedback}
              {onOpenTimeInput}
            />
          {:else}
            <SwissFace
              mode={snap.mode}
              parts={evalState.parts}
              remainingMs={evalState.remainingMs}
              elapsedMs={evalState.elapsedMs}
              totalMs={snap.totalMs}
              stepMode={prefs.swissStepMode}
              {isDark}
              fontId={prefs.fontId}
              {warningActive}
              completed={evalState.completed}
              snugWidget={surface.snugWidget}
              scaleFactor={surface.dialScale * typo.focusClockScale}
              {onAdjustSeconds}
              {onKnobFeedback}
              {onOpenTimeInput}
            />
          {/if}
        </div>

        <!-- 시계 바로 아래 활동 제목 + 그 아래 활동 설명 (사용자 지시 필수 구조) -->
        {#if !surface.snugWidget}
          <div class="text-block">
            <input
              type="text"
              class="timer-title-input"
              placeholder={t('timer.title.placeholder')}
              value={snap.title}
              style:font-size={`${typo.titlePx}px`}
              style:font-family={prefs.fontId === 'paperlogy' || prefs.fontId === 'system' ? activeFontCss : "'Paperlogy', 'Freesentation', sans-serif"}
              oninput={(e) => onUpdateTitle(e.currentTarget.value)}
              onfocus={() => notifyTextFocus('timer-title')}
              onkeydown={handleTitleKeyDown}
            />

            <textarea
              bind:this={noteEl}
              class="timer-note-input"
              rows={Math.max(1, Math.min(6, typo.noteLineCount))}
              placeholder={t('timer.note.placeholder')}
              title={t('timer.note.hint')}
              value={snap.note}
              style:font-size={`${typo.notePx}px`}
              style:max-height={`${typo.noteMaxHeightPx}px`}
              style:text-align={typo.noteAlign}
              style:--note-max-h={`${typo.noteMaxHeightPx}px`}
              oninput={(e) => onUpdateNote(e.currentTarget.value)}
              onfocus={() => notifyTextFocus('timer-note')}
              onkeydown={handleNoteKeyDown}
            ></textarea>
          </div>
        {/if}

        <div class="controls-dock" class:compact={compactControls} data-no-drag="true">
          <div class="primary-actions">
            {#if snap.mode === 'countdown' && !surface.snugWidget}
              <button type="button" class="nudge-btn" onclick={() => onAdjustSeconds(-60)}>-{t('timer.minUnit', { n: 1 })}</button>
            {/if}

            <button
              type="button"
              class="btn-primary"
              data-running={evalState.running ? 'true' : 'false'}
              onclick={onStartPause}
            >
              {primaryLabel}
            </button>

            <button type="button" class="btn-secondary" onclick={onReset}>
              {t('timer.action.reset')}
            </button>

            {#if snap.mode === 'countdown' && onOpenTimeInput}
              <button
                type="button"
                class="nudge-btn time-edit-btn"
                data-edit-time-btn="true"
                title={t('timer.timeInput.title')}
                aria-label={t('timer.action.editTime')}
                onclick={() => onOpenTimeInput?.()}
              >
                <Icon name="clock" size={13} />
                {#if !surface.snugWidget}
                  <span>{t('timer.action.editTime')}</span>
                {/if}
              </button>
            {/if}

            {#if snap.mode === 'stopwatch' && !surface.snugWidget}
              <button type="button" class="btn-secondary" onclick={onLap} disabled={!evalState.running && evalState.elapsedMs === 0}>
                {t('timer.action.lap')}
              </button>
            {/if}

            {#if snap.mode === 'countdown' && !surface.snugWidget}
              <button type="button" class="nudge-btn" onclick={() => onAdjustSeconds(60)}>+{t('timer.minUnit', { n: 1 })}</button>
            {/if}
          </div>

          {#if snap.mode === 'countdown' && surface.showInlinePresets !== false && !surface.snugWidget}
            <div class="preset-row" role="group" aria-label={t('timer.mode.countdown')}>
              {#each PRESET_MINUTES as mins (mins)}
                {@const sec = mins * 60}
                <button
                  type="button"
                  class="preset-chip"
                  class:active={!evalState.running && snap.totalMs === sec * 1000 && evalState.idle}
                  onclick={() => onSelectDurationSec(sec)}
                >
                  {formatDurationLabel(sec, t)}
                </button>
              {/each}
            </div>
          {/if}
        </div>

        {#if snap.mode === 'stopwatch' && snap.laps.length > 0 && !surface.snugWidget}
          <LapTimeline laps={snap.laps} />
        {/if}
      </div>

      <WidgetDisplayPopover
        open={widgetPopoverOpen}
        fullSheet={widgetFullSheet}
        {prefs}
        {widgetPreset}
        {onUpdatePref}
        onSelectPreset={(id) => {
          onToggleWidget(id);
        }}
        onClose={() => (widgetPopoverOpen = false)}
      />
    </main>

    {#if settingsOpen && !surface.snugWidget}
      <div class="settings-container" class:drawer={isDrawer}>
        <TimerSettingsPanel
          {prefs}
          {platform}
          activeFace={snap.face}
          {widgetPreset}
          currentSeconds={currentCountdownSec}
          {onApplyDirectTime}
          {onUpdatePref}
          {onPreviewSound}
          onEnterWidgetPreset={(id) => onToggleWidget(id)}
          onClose={onToggleSettings}
        />
      </div>
    {/if}
  </div>

  <TimeDirectInputPopover
    open={timeInputOpen && snap.mode === 'countdown'}
    currentSeconds={currentCountdownSec}
    onApply={(sec, autoStart) => onApplyDirectTime?.(sec, autoStart)}
    onClose={() => onCloseTimeInput?.()}
  />

  {#if confirmCloseAllOpen}
    <div class="confirm-scrim" role="dialog" aria-modal="true" aria-label={t('timer.confirmCloseAll.title')}>
      <div class="confirm-card">
        <h4>{t('timer.confirmCloseAll.title')}</h4>
        <p>{t('timer.confirmCloseAll.desc')}</p>
        <div class="confirm-actions">
          <button type="button" class="btn-secondary" onclick={() => onConfirmCloseAll?.(false)}>
            {t('timer.confirmCloseAll.cancel')}
          </button>
          <button type="button" class="btn-danger" onclick={() => onConfirmCloseAll?.(true)}>
            {t('timer.confirmCloseAll.confirm')}
          </button>
        </div>
      </div>
    </div>
  {/if}
</div>

<style>
  .timer-shell {
    position: relative;
    width: 100vw;
    height: 100vh;
    display: flex;
    flex-direction: column;
    background: var(--ink-timer-widget-bg-solid);
    color: var(--ink-text);
    border-radius: 20px;
    border: none;
    box-shadow:
      inset 0 0 0 1px var(--ink-timer-widget-rim),
      inset 0 1px 0 var(--ink-timer-widget-specular),
      inset 0 -1px 0 var(--ink-timer-widget-bottom-rim);
    backdrop-filter: none;
    -webkit-backdrop-filter: none;
    overflow: hidden;
    box-sizing: border-box;
    font-family: 'Freesentation', sans-serif;
    outline: none;
  }

  .timer-shell[data-platform='macos'] {
    background: var(--ink-timer-widget-bg-glass);
    backdrop-filter: blur(28px) saturate(165%);
    -webkit-backdrop-filter: blur(28px) saturate(165%);
  }

  .timer-shell.expanded,
  .timer-shell.fullscreen {
    border-radius: 0;
    border: none;
    box-shadow: none;
  }

  .timer-shell:focus {
    outline: none;
  }

  .ts-topbar {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
    padding: 10px 16px 4px;
    min-height: 40px;
    background: transparent;
    flex-shrink: 0;
    user-select: none;
    cursor: grab;
    transition: opacity 180ms ease;
  }

  .ts-topbar:active {
    cursor: grabbing;
  }

  .timer-shell.snug .ts-topbar {
    min-height: 30px;
    padding: 8px 14px 2px;
  }

  .timer-shell.quiet:not(:hover):not(:focus-within):not(.force-show-chrome) .ts-topbar,
  .timer-shell.idle .ts-topbar {
    opacity: 0;
    pointer-events: none;
  }

  .timer-shell.quiet:not(:hover):not(:focus-within):not(.force-show-chrome) .controls-dock,
  .timer-shell.idle .controls-dock {
    opacity: 0.14;
    transition: opacity 180ms ease;
  }

  .timer-shell.quiet.idle .controls-dock {
    opacity: 0;
  }

  .ts-brand-tabs {
    display: flex;
    align-items: center;
    gap: 8px;
    min-width: 0;
  }

  .face-tabs,
  .mode-seg {
    display: inline-flex;
    align-items: center;
    padding: 2px;
    border-radius: 9px;
    background: var(--ink-timer-header-pill-bg);
    gap: 2px;
  }

  .face-tab,
  .mode-seg button {
    border: none;
    background: transparent;
    color: var(--ink-sub);
    font-size: 11.5px;
    font-weight: 600;
    padding: 4px 9px;
    border-radius: 7px;
    white-space: nowrap;
    cursor: pointer;
    transition: background 120ms ease, color 120ms ease;
  }

  .face-tab:hover,
  .mode-seg button:hover {
    background: var(--ink-timer-header-pill-hover);
    color: var(--ink-text);
  }

  .face-tab.active,
  .mode-seg button.active {
    background: var(--ink-surface);
    color: var(--ink-text);
    box-shadow: var(--ink-timer-card-shadow);
  }

  .face-tab.active {
    box-shadow: inset 0 -2px 0 var(--ink-accent), var(--ink-timer-card-shadow);
  }

  .snug-headline {
    font-size: 11.5px;
    font-weight: 600;
    color: var(--ink-text-2);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .ts-win-tools {
    display: flex;
    align-items: center;
    gap: 3px;
  }

  .icon-btn {
    width: 26px;
    height: 26px;
    border: none;
    border-radius: 7px;
    background: transparent;
    color: var(--ink-sub);
    display: grid;
    place-items: center;
    cursor: pointer;
    flex-shrink: 0;
  }

  .icon-btn:hover { background: var(--ink-hover); color: var(--ink-text); }
  .icon-btn.accent-on { background: var(--ink-accent-soft); color: var(--ink-accent-icon); }
  .icon-btn.close-btn:hover { background: var(--ink-timer-danger-hover-bg); color: var(--ink-danger); }

  .plus-glyph { font-size: 16px; font-weight: 500; line-height: 1; }

  .ts-body {
    flex: 1;
    min-height: 0;
    display: flex;
    position: relative;
  }

  .ts-main {
    flex: 1 1 0;
    min-width: 0;
    min-height: 0;
    position: relative;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    padding: 6px 16px 12px;
    overflow: hidden;
  }

  .timer-shell.snug .ts-main {
    padding: 4px 10px 8px;
  }

  .ts-notices {
    position: absolute;
    top: 8px;
    left: 14px;
    right: 14px;
    display: flex;
    flex-wrap: wrap;
    justify-content: center;
    gap: 6px;
    z-index: 10;
    pointer-events: none;
  }

  .notice {
    font-size: 11px;
    font-weight: 500;
    padding: 3px 9px;
    border-radius: 99px;
    border: 1px solid var(--ink-line);
    background: var(--ink-raised);
    color: var(--ink-text-2);
  }

  .notice.warn {
    background: var(--ink-attn-bg);
    color: var(--ink-attn);
    border-color: var(--ink-timer-warn-border);
  }

  .ts-stage {
    width: 100%;
    height: 100%;
    flex: 1 1 0;
    min-height: 0;
    max-width: none;
    margin: 0;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: clamp(6px, calc(8px + var(--grow, 0) * 10px), 22px);
  }

  .ts-stage.strip-row {
    flex-direction: row;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
  }

  .ts-stage.strip-row .controls-dock {
    width: auto;
    flex-shrink: 0;
  }

  .timer-shell.snug .ts-stage {
    gap: 6px;
  }

  .done-pill {
    font-size: 12px;
    font-weight: 600;
    padding: 3px 12px;
    border-radius: 99px;
    background: var(--ink-accent-soft);
    color: var(--ink-accent-text);
    border: 1px solid var(--ink-timer-warn-border);
    flex-shrink: 0;
  }

  :global([data-theme='dark']) .done-pill {
    color: var(--ink-accent);
  }

  .clock-slot {
    container-type: size;
    flex: 1 1 0;
    min-height: 0;
    min-width: 140px;
    display: flex;
    align-items: center;
    justify-content: center;
    width: 100%;
    position: relative;
  }

  .text-block {
    width: min(640px, 94%);
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 4px;
  }

  .timer-title-input {
    width: 100%;
    border: none;
    background: transparent;
    color: var(--ink-text);
    font-weight: 600;
    text-align: center;
    line-height: 1.28;
    padding: 3px 8px;
    border-radius: 7px;
    word-break: keep-all;
    overflow-wrap: break-word;
    outline: none;
  }

  .timer-title-input:hover,
  .timer-title-input:focus {
    background: var(--ink-hover);
  }

  .timer-title-input::placeholder,
  .timer-note-input::placeholder {
    color: var(--ink-muted);
    font-weight: 400;
  }

  .timer-note-input {
    width: 100%;
    border: none;
    background: transparent;
    color: var(--ink-text-2);
    font-family: 'Freesentation', sans-serif;
    font-weight: 400;
    line-height: 1.54;
    padding: 4px 10px;
    border-radius: 7px;
    resize: none;
    overflow-y: auto;
    word-break: keep-all;
    overflow-wrap: break-word;
    outline: none;
    max-height: var(--note-max-h, 120px);
  }

  .timer-note-input:hover,
  .timer-note-input:focus {
    background: var(--ink-hover);
  }

  .controls-dock {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 8px;
    width: 100%;
  }

  .primary-actions {
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 8px;
    flex-wrap: wrap;
  }

  .controls-dock.compact .primary-actions {
    gap: 6px;
  }

  .btn-primary {
    border: none;
    background: var(--ink-invert);
    color: var(--ink-on-invert);
    font-size: 13px;
    font-weight: 600;
    padding: 8px 20px;
    border-radius: 9px;
    white-space: nowrap;
    cursor: pointer;
  }

  .timer-shell.snug .btn-primary {
    font-size: 11.5px;
    padding: 5px 14px;
    border-radius: 7px;
  }

  .btn-primary[data-running='true'] {
    background: var(--ink-accent);
    color: var(--ink-on-accent);
  }

  .btn-secondary,
  .nudge-btn {
    border: 1px solid var(--ink-line);
    background: var(--ink-btn-sec-bg);
    color: var(--ink-text);
    font-size: 12.5px;
    font-weight: 500;
    padding: 7px 14px;
    border-radius: 9px;
    white-space: nowrap;
    cursor: pointer;
  }

  .nudge-btn {
    padding: 7px 10px;
    font-family: 'IBM Plex Mono', monospace;
    font-size: 11.5px;
    color: var(--ink-sub);
  }

  .time-edit-btn {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    font-family: 'Freesentation', sans-serif;
  }

  .timer-shell.snug .time-edit-btn {
    padding: 5px 8px;
  }

  .timer-shell.snug .btn-secondary {
    font-size: 11.5px;
    padding: 5px 11px;
    border-radius: 7px;
  }

  .btn-secondary:hover,
  .nudge-btn:hover { background: var(--ink-hover); }

  .btn-secondary:disabled { opacity: 0.42; cursor: default; }

  .preset-row {
    display: flex;
    align-items: center;
    justify-content: center;
    flex-wrap: wrap;
    gap: 5px;
  }

  .preset-chip {
    border: 1px solid var(--ink-line);
    background: var(--ink-chip-bg);
    color: var(--ink-sub);
    font-size: 11px;
    font-weight: 500;
    padding: 3px 9px;
    border-radius: 99px;
    white-space: nowrap;
    cursor: pointer;
  }

  .preset-chip:hover { color: var(--ink-text); background: var(--ink-hover); }

  .preset-chip.active {
    background: var(--ink-invert);
    color: var(--ink-on-invert);
    border-color: var(--ink-invert);
  }

  .settings-container {
    width: 304px;
    flex-shrink: 0;
    height: 100%;
    z-index: 25;
  }

  .settings-container.drawer {
    position: absolute;
    top: 0;
    right: 0;
    bottom: 0;
    width: min(304px, 92vw);
    box-shadow: var(--ink-timer-drawer-shadow);
  }

  .confirm-scrim {
    position: absolute;
    inset: 0;
    z-index: 50;
    display: grid;
    place-items: center;
    background: var(--ink-sheet-scrim);
  }

  .confirm-card {
    width: min(320px, 88vw);
    border-radius: 14px;
    background: var(--ink-surface);
    border: 1px solid var(--ink-line);
    padding: 18px;
    box-shadow: var(--ink-timer-modal-shadow);
  }

  .confirm-card h4 { margin: 0 0 6px; font-size: 14px; font-weight: 600; }
  .confirm-card p { margin: 0 0 14px; font-size: 12.5px; color: var(--ink-sub); line-height: 1.5; }
  .confirm-actions { display: flex; justify-content: flex-end; gap: 8px; }

  .btn-danger {
    border: none;
    background: var(--ink-danger);
    color: var(--ink-upd-btn-on-status);
    font-size: 12.5px;
    font-weight: 600;
    padding: 7px 14px;
    border-radius: 8px;
    cursor: pointer;
  }
</style>
