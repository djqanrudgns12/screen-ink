<script>
  import { t } from '../../i18n/index.svelte.js';
  import { TIMER_FONT_CATALOG, localizedFontLabel } from '../../models/timer/fontMetrics.js';
  import { localizedSoundLabel } from '../../models/soundPreview.js';
  import {
    END_SOUNDS,
    TICK_SOUNDS,
    WARNING_DURATION_OPTIONS,
    WARNING_LEAD_OPTIONS,
    WARNING_SOUNDS,
  } from '../../models/timer/soundLibrary.js';
  import { WIDGET_FORM_PRESETS } from '../../models/timer/windowBounds.js';
  import { partsToClampedSeconds, secondsToParts } from '../../models/timer/timeInput.js';
  import Icon from '../../icons/Icon.svelte';

  /**
   * @type {{
   *   prefs: any,
   *   platform?: 'macos'|'windows'|string,
   *   activeFace: string,
   *   widgetPreset?: string,
   *   currentSeconds?: number,
   *   onApplyDirectTime?: (totalSec: number, autoStart?: boolean) => void,
   *   onUpdatePref: (key: string, val: any) => void,
   *   onPreviewSound: (role: 'tick'|'warning'|'end', id: string) => void,
   *   onEnterWidgetPreset?: (id: string) => void,
   *   onClose: () => void,
   * }}
   */
  let {
    prefs,
    platform = 'macos',
    activeFace = 'aperture',
    widgetPreset = 'compact',
    currentSeconds = 300,
    onApplyDirectTime = undefined,
    onUpdatePref,
    onPreviewSound,
    onEnterWidgetPreset = undefined,
    onClose,
  } = $props();

  const FONTS = Object.values(TIMER_FONT_CATALOG);
  const PRESETS = Object.values(WIDGET_FORM_PRESETS);

  let customMin = $state('05');
  let customSec = $state('00');

  $effect(() => {
    const p = secondsToParts(currentSeconds);
    customMin = String(p.minutes).padStart(2, '0');
    customSec = String(p.seconds).padStart(2, '0');
  });

  function sanitizeDigits(v) {
    return String(v ?? '').replace(/\D+/g, '').slice(0, 2);
  }

  function notifyTextFocus(place) {
    if (typeof window !== 'undefined') {
      window.dispatchEvent(new CustomEvent('ink-text-focus', { detail: place }));
    }
  }

  function commitCustomDuration(autoStart = false) {
    const sec = partsToClampedSeconds(customMin, customSec);
    onApplyDirectTime?.(sec, autoStart);
  }

  function handleCustomDurationKeyDown(e) {
    if (e.isComposing || e.keyCode === 229) return;
    if (e.key === 'Enter') {
      e.preventDefault();
      commitCustomDuration(Boolean(e.shiftKey || e.metaKey || e.ctrlKey));
    }
  }

  let excludeHint = $derived(
    platform === 'macos'
      ? t('timer.excludeHint~mac')
      : platform === 'windows'
        ? t('timer.excludeHint~win')
        : t('timer.excludeHint.unsupported'),
  );
</script>

<aside class="ts-panel" aria-label={t('timer.settings.title')}>
  <header class="ts-head">
    <h3>{t('timer.settings.title')}</h3>
    <button type="button" class="ts-close" onclick={onClose} aria-label={t('timer.action.close')}>
      <Icon name="close" size={14} />
    </button>
  </header>

  <div class="ts-scroll">
    {#if onApplyDirectTime}
      <section class="ts-group">
        <h4 class="ts-group-title">{t('timer.settings.section.duration')}</h4>
        <div class="ts-duration-row">
          <div class="ts-duration-fields">
            <input
              type="text"
              inputmode="numeric"
              class="ts-time-box"
              aria-label={t('timer.timeInput.minutes')}
              value={customMin}
              oninput={(e) => (customMin = sanitizeDigits(e.currentTarget.value))}
              onfocus={() => notifyTextFocus('timer-settings-time')}
              onkeydown={handleCustomDurationKeyDown}
            />
            <span class="ts-time-sep" aria-hidden="true">:</span>
            <input
              type="text"
              inputmode="numeric"
              class="ts-time-box"
              aria-label={t('timer.timeInput.seconds')}
              value={customSec}
              oninput={(e) => (customSec = sanitizeDigits(e.currentTarget.value))}
              onfocus={() => notifyTextFocus('timer-settings-time')}
              onkeydown={handleCustomDurationKeyDown}
            />
          </div>
          <div class="ts-duration-btns">
            <button type="button" class="ts-pill" onclick={() => commitCustomDuration(false)}>
              {t('timer.timeInput.apply')}
            </button>
            <button type="button" class="ts-pill active" onclick={() => commitCustomDuration(true)}>
              {t('timer.timeInput.applyAndStart')}
            </button>
          </div>
        </div>
        <p class="ts-hint">{t('timer.timeInput.rangeHint')}</p>
      </section>
    {/if}

    <section class="ts-group">
      <h4 class="ts-group-title">{t('timer.settings.section.typography')}</h4>

      <label class="ts-field">
        <span>{t('timer.settings.font')}</span>
        <select
          value={prefs.fontId}
          onchange={(e) => onUpdatePref('fontId', e.currentTarget.value)}
        >
          {#each FONTS as font (font.id)}
            <option value={font.id}>{localizedFontLabel(font, t)}</option>
          {/each}
        </select>
      </label>

      <label class="ts-field">
        <div class="ts-row-top">
          <span>{t('timer.settings.titleScale')}</span>
          <strong class="ts-num">{prefs.titleScale}%</strong>
        </div>
        <input
          type="range"
          min="80"
          max="160"
          step="5"
          value={prefs.titleScale}
          oninput={(e) => onUpdatePref('titleScale', Number(e.currentTarget.value))}
        />
      </label>

      <label class="ts-field">
        <div class="ts-row-top">
          <span>{t('timer.settings.noteScale')}</span>
          <strong class="ts-num">{prefs.noteScale}%</strong>
        </div>
        <input
          type="range"
          min="80"
          max="180"
          step="5"
          value={prefs.noteScale}
          oninput={(e) => onUpdatePref('noteScale', Number(e.currentTarget.value))}
        />
      </label>

      <div class="ts-field">
        <span>{t('timer.settings.noteAlign')}</span>
        <div class="ts-seg">
          {#each [
            { id: 'auto', labelKey: 'timer.settings.alignAuto' },
            { id: 'center', labelKey: 'timer.settings.alignCenter' },
            { id: 'left', labelKey: 'timer.settings.alignLeft' },
          ] as opt (opt.id)}
            <button
              type="button"
              class:active={prefs.noteAlign === opt.id}
              onclick={() => onUpdatePref('noteAlign', opt.id)}
            >
              {t(opt.labelKey)}
            </button>
          {/each}
        </div>
      </div>

      <div class="ts-field">
        <span>{t('timer.settings.layoutFocus')}</span>
        <div class="ts-seg">
          {#each [
            { id: 'balanced', labelKey: 'timer.settings.focusBalanced' },
            { id: 'note', labelKey: 'timer.settings.focusNote' },
            { id: 'timer', labelKey: 'timer.settings.focusTimer' },
          ] as opt (opt.id)}
            <button
              type="button"
              class:active={prefs.layoutFocus === opt.id}
              onclick={() => onUpdatePref('layoutFocus', opt.id)}
            >
              {t(opt.labelKey)}
            </button>
          {/each}
        </div>
      </div>
    </section>

    <section class="ts-group">
      <h4 class="ts-group-title">{t('timer.settings.section.sound')}</h4>

      <label class="ts-field">
        <div class="ts-row-top">
          <span>{t('timer.settings.volume')}</span>
          <strong class="ts-num">{prefs.muted ? 0 : prefs.volume}%</strong>
        </div>
        <div class="ts-vol-line">
          <input
            type="range"
            min="0"
            max="100"
            step="5"
            value={prefs.volume}
            oninput={(e) => onUpdatePref('volume', Number(e.currentTarget.value))}
          />
          <button
            type="button"
            class="ts-pill"
            class:active={prefs.muted}
            onclick={() => onUpdatePref('muted', !prefs.muted)}
          >
            {t('timer.settings.muted')}
          </button>
        </div>
      </label>

      <div class="ts-toggle-row">
        <label>
          <input
            type="checkbox"
            checked={prefs.tickEnabled}
            onchange={(e) => onUpdatePref('tickEnabled', e.currentTarget.checked)}
          />
          <span>{t('timer.settings.tickEnabled')}</span>
        </label>
        <button
          type="button"
          class="ts-preview-btn"
          onclick={() => onPreviewSound('tick', prefs.tickSound)}
        >
          {t('timer.action.preview')}
        </button>
      </div>
      {#if prefs.tickEnabled}
        <select
          class="ts-sub-select"
          value={prefs.tickSound}
          aria-label={t('timer.settings.tickSound')}
          onchange={(e) => {
            onUpdatePref('tickSound', e.currentTarget.value);
            onPreviewSound('tick', e.currentTarget.value);
          }}
        >
          {#each TICK_SOUNDS as s (s.id)}
            <option value={s.id}>{localizedSoundLabel(s.id, t, s.label)}</option>
          {/each}
        </select>
      {/if}

      <div class="ts-toggle-row">
        <label>
          <input
            type="checkbox"
            checked={prefs.warningEnabled}
            onchange={(e) => onUpdatePref('warningEnabled', e.currentTarget.checked)}
          />
          <span>{t('timer.settings.warningEnabled')}</span>
        </label>
        <button
          type="button"
          class="ts-preview-btn"
          onclick={() => onPreviewSound('warning', prefs.warningSound)}
        >
          {t('timer.action.preview')}
        </button>
      </div>
      {#if prefs.warningEnabled}
        <div class="ts-sub-grid">
          <select
            value={prefs.warningSound}
            aria-label={t('timer.settings.warningSound')}
            onchange={(e) => {
              onUpdatePref('warningSound', e.currentTarget.value);
              onPreviewSound('warning', e.currentTarget.value);
            }}
          >
            {#each WARNING_SOUNDS as s (s.id)}
              <option value={s.id}>{localizedSoundLabel(s.id, t, s.label)}</option>
            {/each}
          </select>
          <div class="ts-pair">
            <select
              value={String(prefs.warningLeadSeconds)}
              aria-label={t('timer.settings.warningLead')}
              onchange={(e) => onUpdatePref('warningLeadSeconds', Number(e.currentTarget.value))}
            >
              {#each WARNING_LEAD_OPTIONS as sec (sec)}
                <option value={String(sec)}>{t('timer.secUnit', { n: sec })}</option>
              {/each}
            </select>
            <select
              value={String(prefs.warningDurationSeconds ?? 0)}
              aria-label={t('timer.settings.warningDuration')}
              onchange={(e) => {
                const raw = Number(e.currentTarget.value);
                onUpdatePref('warningDurationSeconds', raw === 0 ? null : raw);
              }}
            >
              {#each WARNING_DURATION_OPTIONS as sec (sec)}
                <option value={String(sec)}>
                  {sec === 0 ? t('timer.settings.warningUntilEnd') : t('timer.secUnit', { n: sec })}
                </option>
              {/each}
            </select>
          </div>
        </div>
      {/if}

      <div class="ts-toggle-row">
        <label>
          <input
            type="checkbox"
            checked={prefs.endEnabled}
            onchange={(e) => onUpdatePref('endEnabled', e.currentTarget.checked)}
          />
          <span>{t('timer.settings.endEnabled')}</span>
        </label>
        <button
          type="button"
          class="ts-preview-btn"
          onclick={() => onPreviewSound('end', prefs.endSound)}
        >
          {t('timer.action.preview')}
        </button>
      </div>
      {#if prefs.endEnabled}
        <select
          class="ts-sub-select"
          value={prefs.endSound}
          aria-label={t('timer.settings.endSound')}
          onchange={(e) => {
            onUpdatePref('endSound', e.currentTarget.value);
            onPreviewSound('end', e.currentTarget.value);
          }}
        >
          {#each END_SOUNDS as s (s.id)}
            <option value={s.id}>{localizedSoundLabel(s.id, t, s.label)}</option>
          {/each}
        </select>
      {/if}
    </section>

    <section class="ts-group">
      <h4 class="ts-group-title">{t('timer.settings.section.faceAndWindow')}</h4>

      {#if activeFace === 'swiss'}
        <div class="ts-toggle-row">
          <label>
            <input
              type="checkbox"
              checked={prefs.swissStepMode}
              onchange={(e) => onUpdatePref('swissStepMode', e.currentTarget.checked)}
            />
            <span>{t('timer.settings.swissStepMode')}</span>
          </label>
        </div>
      {/if}

      {#if onEnterWidgetPreset}
        <div class="ts-field">
          <span>{t('timer.settings.widgetShape')}</span>
          <div class="ts-seg wrap">
            {#each PRESETS as p (p.id)}
              <button
                type="button"
                class:active={widgetPreset === p.id}
                onclick={() => onEnterWidgetPreset(p.id)}
              >
                {t(p.labelKey)}
              </button>
            {/each}
          </div>
        </div>
      {/if}

      <div class="ts-toggle-row">
        <label>
          <input
            type="checkbox"
            checked={prefs.excludeFromCapture}
            onchange={(e) => onUpdatePref('excludeFromCapture', e.currentTarget.checked)}
          />
          <span>{t('timer.settings.excludeFromCapture')}</span>
        </label>
      </div>
      <p class="ts-hint">{excludeHint}</p>
    </section>
  </div>
</aside>

<style>
  .ts-panel {
    width: 100%;
    height: 100%;
    display: flex;
    flex-direction: column;
    background: var(--ink-sidebar);
    border-left: 1px solid var(--ink-line);
    color: var(--ink-text);
  }

  .ts-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 12px 14px;
    border-bottom: 1px solid var(--ink-hair);
    flex-shrink: 0;
  }

  .ts-head h3 {
    margin: 0;
    font-size: 13px;
    font-weight: 600;
  }

  .ts-close {
    width: 26px;
    height: 26px;
    border: none;
    border-radius: 7px;
    background: transparent;
    color: var(--ink-sub);
    display: grid;
    place-items: center;
    cursor: pointer;
  }

  .ts-close:hover { background: var(--ink-hover); color: var(--ink-text); }

  .ts-scroll {
    flex: 1;
    overflow-y: auto;
    padding: 12px 14px 18px;
    display: flex;
    flex-direction: column;
    gap: 14px;
  }

  .ts-group {
    display: flex;
    flex-direction: column;
    gap: 9px;
    padding: 10px 11px;
    border-radius: 10px;
    background: var(--ink-surface);
    border: 1px solid var(--ink-line);
  }

  .ts-group-title {
    margin: 0 0 2px;
    font-size: 11px;
    font-weight: 600;
    color: var(--ink-sub);
    letter-spacing: 0.01em;
  }

  .ts-field {
    display: flex;
    flex-direction: column;
    gap: 5px;
    font-size: 12px;
    color: var(--ink-text-2);
  }

  .ts-row-top {
    display: flex;
    align-items: center;
    justify-content: space-between;
  }

  .ts-num {
    font-family: 'IBM Plex Mono', monospace;
    font-weight: 600;
    font-size: 11.5px;
    color: var(--ink-text);
  }

  select {
    width: 100%;
    padding: 5px 8px;
    border-radius: 7px;
    border: 1px solid var(--ink-line);
    background: var(--ink-input-bg);
    color: var(--ink-text);
    font-size: 12px;
  }

  input[type='range'] {
    width: 100%;
    accent-color: var(--ink-accent);
  }

  .ts-vol-line {
    display: flex;
    align-items: center;
    gap: 8px;
  }

  .ts-seg {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: 4px;
  }

  .ts-seg.wrap {
    grid-template-columns: repeat(2, minmax(0, 1fr));
  }

  .ts-seg button,
  .ts-pill,
  .ts-preview-btn {
    border: 1px solid var(--ink-line);
    background: var(--ink-raised);
    color: var(--ink-text-2);
    font-size: 11.5px;
    font-weight: 500;
    padding: 5px 7px;
    border-radius: 7px;
    white-space: nowrap;
    cursor: pointer;
  }

  .ts-seg button.active,
  .ts-pill.active {
    background: var(--ink-invert);
    color: var(--ink-on-invert);
    border-color: var(--ink-invert);
  }

  .ts-toggle-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
  }

  .ts-toggle-row label {
    display: flex;
    align-items: center;
    gap: 7px;
    font-size: 12px;
    color: var(--ink-text);
    cursor: pointer;
  }

  .ts-toggle-row input {
    accent-color: var(--ink-accent);
  }

  .ts-preview-btn {
    padding: 3px 8px;
    font-size: 11px;
  }

  .ts-sub-grid {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  .ts-pair {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 6px;
  }

  .ts-hint {
    margin: 0;
    font-size: 11px;
    line-height: 1.45;
    color: var(--ink-sub);
    word-break: keep-all;
  }

  .ts-duration-row {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }

  .ts-duration-fields {
    display: flex;
    align-items: center;
    gap: 6px;
  }

  .ts-time-box {
    width: 56px;
    padding: 5px 6px;
    border-radius: 7px;
    border: 1px solid var(--ink-line);
    background: var(--ink-input-bg);
    color: var(--ink-text);
    font-family: 'IBM Plex Mono', monospace;
    font-size: 15px;
    font-weight: 600;
    font-variant-numeric: tabular-nums;
    text-align: center;
  }

  .ts-time-sep {
    font-family: 'IBM Plex Mono', monospace;
    font-size: 15px;
    font-weight: 600;
    color: var(--ink-sub);
  }

  .ts-duration-btns {
    display: flex;
    gap: 6px;
  }

  .ts-duration-btns .ts-pill {
    flex: 1;
  }
</style>
