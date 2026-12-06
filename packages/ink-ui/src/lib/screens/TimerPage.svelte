<script>
  import { onDestroy, tick } from 'svelte';
  import Banner from '../components/Banner.svelte';
  import Group from '../components/Group.svelte';
  import PageHeader from '../components/PageHeader.svelte';
  import Row from '../components/Row.svelte';
  import SectionLabel from '../components/SectionLabel.svelte';
  import Segmented from '../components/Segmented.svelte';
  import Switch from '../components/Switch.svelte';
  import Icon from '../icons/Icon.svelte';
  import { t } from '../i18n/index.svelte.js';
  import { resolveTheme, watchSystemTheme } from '../models/theme.js';
  import { createOptimisticSettingUpdater, fireAndLog, logUiError } from '../models/safeCall.js';
  import { TIMER_FACE_PREVIEWS } from '../models/timerAssets.js';
  import { TIMER_FONT_CATALOG, localizedFontLabel } from '../models/timer/fontMetrics.js';
  import {
    TICK_SOUNDS,
    WARNING_SOUNDS,
    END_SOUNDS,
    WARNING_LEAD_OPTIONS,
    WARNING_DURATION_OPTIONS,
  } from '../models/timer/soundLibrary.js';
  import { localizedSoundLabel, playTimerSoundPreview } from '../models/soundPreview.js';

  /**
   * 타이머 설정 페이지 (v5 — 19개 `timer.*` 키 전수 + 실사진 4종 베젤 + WAV 미리듣기).
   * @type {{ client: any, onShortcutRecordingChange?: (recording: boolean) => void }}
   */
  let { client, onShortcutRecordingChange = undefined } = $props();

  const DURATION_PRESETS = [
    { sec: 60, key: 'page.timer.preset.1m' },
    { sec: 180, key: 'page.timer.preset.3m' },
    { sec: 300, key: 'page.timer.preset.5m' },
    { sec: 600, key: 'page.timer.preset.10m' },
    { sec: 900, key: 'page.timer.preset.15m' },
    { sec: 1800, key: 'page.timer.preset.30m' },
  ];

  const TIMER_FONTS = Object.values(TIMER_FONT_CATALOG);

  let settings = $state(/** @type {Record<string, any>} */ ({}));
  let platform = $state('windows');
  let readonly = $state(false);
  let actionError = $state('');
  let customSeconds = $state(300);
  let syncedCustomOnce = $state(false);
  let systemDark = $state(typeof window !== 'undefined' && Boolean(window.matchMedia?.('(prefers-color-scheme: dark)').matches));

  $effect(() => {
    if (typeof window !== 'undefined' && typeof window.matchMedia === 'function') {
      systemDark = Boolean(window.matchMedia('(prefers-color-scheme: dark)').matches);
    }
    return watchSystemTheme((dark) => {
      systemDark = dark;
    });
  });

  const settingUpdater = createOptimisticSettingUpdater({
    getClient: () => client,
    labelPrefix: 'timer',
    getSettings: () => settings,
    setSettings: (next) => {
      settings = next;
    },
    isReadonly: () => readonly,
    getFallbackMessage: () => t('error.store.saveFailed'),
    onError: (msg) => {
      actionError = msg;
    },
    onClearError: () => {
      actionError = '';
    },
    beforeRollback: () => tick(),
    onRollback: (path, restored) => {
      if (path === 'timer.defaultDurationSec') {
        customSeconds = Number(restored['timer.defaultDurationSec'] ?? 300);
      }
    },
  });

  onDestroy(() => settingUpdater.dispose());

  $effect(() => {
    const c = client;
    let alive = true;
    c.getState()
      .then((s) => {
        if (!alive) return;
        settingUpdater.markSynced();
        settings = s.settings ?? {};
        platform = s.platform ?? 'windows';
        readonly = Boolean(s.readonly);
        if (!syncedCustomOnce) {
          customSeconds = Number(settings['timer.defaultDurationSec'] ?? 300);
          syncedCustomOnce = true;
        }
      })
      .catch((err) => logUiError(c, 'timer.getState', err));
    const unsub = c.subscribe((e) => {
      if (!alive) return;
      if (e.type === 'state' && e.state) {
        settingUpdater.markSynced();
        settings = e.state.settings ?? settings;
        platform = e.state.platform ?? platform;
        readonly = Boolean(e.state.readonly);
        if (typeof e.state.settings?.['timer.defaultDurationSec'] === 'number') {
          customSeconds = e.state.settings['timer.defaultDurationSec'];
        }
      }
    });
    return () => {
      alive = false;
      unsub?.();
    };
  });

  function setSetting(path, value) {
    void settingUpdater.set(path, value);
  }

  let defaultFace = $derived(String(settings['timer.defaultFace'] ?? 'aperture'));
  let defaultDurationSec = $derived(Number(settings['timer.defaultDurationSec'] ?? 300));
  let fontId = $derived(String(settings['timer.fontId'] ?? 'mono'));
  let titleScale = $derived(Number(settings['timer.titleScale'] ?? 100));
  let noteScale = $derived(Number(settings['timer.noteScale'] ?? 100));
  let noteAlign = $derived(String(settings['timer.noteAlign'] ?? 'auto'));
  let layoutFocus = $derived(String(settings['timer.layoutFocus'] ?? 'balanced'));
  let volume = $derived(Number(settings['timer.volume'] ?? 80));
  let muted = $derived(Boolean(settings['timer.muted'] ?? false));
  let tickEnabled = $derived(Boolean(settings['timer.tickEnabled'] ?? false));
  let tickSound = $derived(String(settings['timer.tickSound'] ?? 'clock-closeup'));
  let warningEnabled = $derived(Boolean(settings['timer.warningEnabled'] ?? true));
  let warningSound = $derived(String(settings['timer.warningSound'] ?? 'double-beep'));
  let warningLeadSec = $derived(Number(settings['timer.warningLeadSec'] ?? 10));
  let warningDurationSec = $derived(Number(settings['timer.warningDurationSec'] ?? 5));
  let endEnabled = $derived(Boolean(settings['timer.endEnabled'] ?? true));
  let endSound = $derived(String(settings['timer.endSound'] ?? 'winning-chimes'));
  let swissStepMode = $derived(Boolean(settings['timer.swissStepMode'] ?? false));
  let excludeFromCapture = $derived(Boolean(settings['timer.excludeFromCapture'] ?? false));

  let isDarkTheme = $derived(resolveTheme(settings['general.theme'] ?? 'system', systemDark) === 'dark');

  let excludeSub = $derived(
    platform === 'macos'
      ? t('timer.excludeHint~mac')
      : platform === 'windows'
        ? t('timer.excludeHint~win')
        : t('timer.excludeHint.unsupported'),
  );

  let isPresetDuration = $derived(DURATION_PRESETS.some((p) => p.sec === defaultDurationSec));

  function applyCustomDuration() {
    if (readonly) return;
    const clamped = Math.max(1, Math.min(3600, Math.round(Number(customSeconds) || 300)));
    customSeconds = clamped;
    setSetting('timer.defaultDurationSec', clamped);
  }
  let scrolled = $state(false);
</script>

<div class="ink-page">
  <PageHeader
    icon="timer"
    title={t('page.timer.title')}
    subtitle={t('page.timer.subtitle')}
    {client}
    shortcutIds={['timer']}
    {onShortcutRecordingChange}
    {scrolled}
  >
    {#snippet actions()}
      <button
        type="button"
        class="ink-btn is-primary ink-focus"
        onclick={() => fireAndLog(client, 'timer.open', () => client.run('timer.open'))}
      >
        <Icon name="timer" size={14} />
        <span>{t('page.timer.openPreviewBtn')}</span>
      </button>
    {/snippet}
  </PageHeader>

  <div class="ink-page-body ink-scroll" onscroll={(e) => { scrolled = e.currentTarget.scrollTop > 4; }}>
    <div class="ink-page-inner">
  {#if actionError}
    <Banner
      kind="problem"
      message={actionError}
      secondaryLabel={t('settings.close')}
      onSecondary={() => (actionError = '')}
    />
  {/if}
  <SectionLabel icon="clock" title={t('page.timer.section.face')} />
  <Group>
    <Row
      settingId="timer.defaultFace"
      label={t('page.timer.defaultFace')}
      sub={t(`page.timer.faceDesc.${defaultFace}`)}
    >
      <span class="ink-timer-face-pill">{t(`timer.face.${defaultFace}`)}</span>
    </Row>

    <div
      class="ink-timer-face-grid"
      role="radiogroup"
      aria-label={t('page.timer.defaultFace')}
    >
      {#each TIMER_FACE_PREVIEWS as face (face.id)}
        <button
          type="button"
          class="ink-face-card ink-focus"
          class:is-selected={defaultFace === face.id}
          role="radio"
          aria-checked={defaultFace === face.id}
          disabled={readonly}
          onclick={() => setSetting('timer.defaultFace', face.id)}
        >
          <div class="ink-face-visual">
            <img
              class="ink-face-img"
              src={isDarkTheme ? face.darkAsset : face.lightAsset}
              alt={t(face.nameKey)}
            />
            <span class="ink-face-sample ink-mono">{face.sample}</span>
          </div>
          <div class="ink-face-meta">
            <span class="ink-face-name">{t(face.nameKey)}</span>
            <span class="ink-face-desc">{t(face.descKey)}</span>
          </div>
        </button>
      {/each}
    </div>

    <Row
      settingId="timer.defaultDurationSec"
      label={t('page.timer.defaultDuration')}
      sub={!isPresetDuration ? t('page.timer.preset.custom', { sec: defaultDurationSec }) : undefined}
      stackOnNarrow={true}
    >
      <div class="ink-duration-controls">
        <Segmented
          label={t('page.timer.defaultDurationAria')}
          value={defaultDurationSec}
          disabled={readonly}
          options={DURATION_PRESETS.map((p) => ({ value: p.sec, label: t(p.key) }))}
          onChange={(v) => {
            const sec = Number(v);
            customSeconds = sec;
            setSetting('timer.defaultDurationSec', sec);
          }}
        />
        <div class="ink-custom-sec-wrap">
          <input
            type="number"
            min="1"
            max="3600"
            class="ink-input ink-sec-input ink-focus"
            aria-label={t('page.timer.customSecAria')}
            disabled={readonly}
            bind:value={customSeconds}
            onkeydown={(e) => {
              if (e.key === 'Enter') {
                e.preventDefault();
                applyCustomDuration();
              }
            }}
          />
          <button
            type="button"
            class="ink-btn ink-focus"
            disabled={readonly}
            onclick={applyCustomDuration}
          >
            {t('page.timer.customApply')}
          </button>
        </div>
      </div>
    </Row>

    <Row settingId="timer.swissStepMode" label={t('timer.settings.swissStepMode')}>
      <Switch
        checked={swissStepMode}
        label={t('timer.settings.swissStepMode')}
        disabled={readonly}
        onCheckedChange={(v) => setSetting('timer.swissStepMode', v)}
      />
    </Row>

    <Row settingId="timer.excludeFromCapture" label={t('timer.settings.excludeFromCapture')} sub={excludeSub}>
      <Switch
        checked={excludeFromCapture}
        label={t('timer.settings.excludeFromCapture')}
        disabled={readonly}
        onCheckedChange={(v) => setSetting('timer.excludeFromCapture', v)}
      />
    </Row>
  </Group>

  <SectionLabel icon="type" title={t('page.timer.section.typography')} />
  <Group>
    <Row settingId="timer.fontId" label={t('timer.settings.font')} stackOnNarrow={true}>
      <Segmented
        label={t('timer.settings.font')}
        value={fontId}
        disabled={readonly}
        options={TIMER_FONTS.map((f) => ({ value: f.id, label: localizedFontLabel(f, t) }))}
        onChange={(v) => setSetting('timer.fontId', String(v))}
      />
    </Row>

    <Row settingId="timer.titleScale" label={t('timer.settings.titleScale')}>
      <div class="ink-range-wrap">
        <input
          type="range"
          min="80"
          max="160"
          step="5"
          class="ink-range ink-focus"
          aria-label={t('timer.settings.titleScale')}
          disabled={readonly}
          value={titleScale}
          oninput={(e) => setSetting('timer.titleScale', Number(e.currentTarget.value))}
        />
        <span class="ink-range-val">{titleScale}%</span>
      </div>
    </Row>

    <Row settingId="timer.noteScale" label={t('timer.settings.noteScale')}>
      <div class="ink-range-wrap">
        <input
          type="range"
          min="80"
          max="180"
          step="5"
          class="ink-range ink-focus"
          aria-label={t('timer.settings.noteScale')}
          disabled={readonly}
          value={noteScale}
          oninput={(e) => setSetting('timer.noteScale', Number(e.currentTarget.value))}
        />
        <span class="ink-range-val">{noteScale}%</span>
      </div>
    </Row>

    <Row settingId="timer.noteAlign" label={t('timer.settings.noteAlign')}>
      <Segmented
        label={t('timer.settings.noteAlign')}
        value={noteAlign}
        disabled={readonly}
        options={[
          { value: 'auto', label: t('timer.settings.alignAuto') },
          { value: 'center', label: t('timer.settings.alignCenter') },
          { value: 'left', label: t('timer.settings.alignLeft') },
        ]}
        onChange={(v) => setSetting('timer.noteAlign', String(v))}
      />
    </Row>

    <Row settingId="timer.layoutFocus" label={t('timer.settings.layoutFocus')} stackOnNarrow={true}>
      <Segmented
        label={t('timer.settings.layoutFocus')}
        value={layoutFocus}
        disabled={readonly}
        options={[
          { value: 'balanced', label: t('timer.settings.focusBalanced') },
          { value: 'note', label: t('timer.settings.focusNote') },
          { value: 'timer', label: t('timer.settings.focusTimer') },
        ]}
        onChange={(v) => setSetting('timer.layoutFocus', String(v))}
      />
    </Row>
  </Group>

  <SectionLabel icon="volume-2" title={t('page.timer.section.sound')} />
  <Group>
    <Row settingId="timer.muted" label={t('timer.settings.muted')}>
      <Switch
        checked={muted}
        label={t('timer.settings.muted')}
        disabled={readonly}
        onCheckedChange={(v) => setSetting('timer.muted', v)}
      />
    </Row>

    <Row settingId="timer.volume" label={t('timer.settings.volume')} off={muted}>
      <div class="ink-range-wrap">
        <input
          type="range"
          min="0"
          max="100"
          step="5"
          class="ink-range ink-focus"
          aria-label={t('timer.settings.volume')}
          disabled={readonly || muted}
          value={volume}
          oninput={(e) => setSetting('timer.volume', Number(e.currentTarget.value))}
        />
        <span class="ink-range-val">{volume}%</span>
      </div>
    </Row>

    <Row settingId="timer.tickEnabled" label={t('timer.settings.tickEnabled')} off={muted}>
      <Switch
        checked={tickEnabled}
        label={t('timer.settings.tickEnabled')}
        disabled={readonly || muted}
        onCheckedChange={(v) => setSetting('timer.tickEnabled', v)}
      />
    </Row>

    {#if tickEnabled}
      <Row settingId="timer.tickSound" label={t('timer.settings.tickSound')} subItem={true} off={muted}>
        <div class="ink-sound-picker">
          <div class="ink-select-wrap">
            <select
              class="ink-select ink-focus"
              aria-label={t('page.timer.tickSoundAria')}
              disabled={readonly || muted}
              value={tickSound}
              onchange={(e) => setSetting('timer.tickSound', e.currentTarget.value)}
            >
              {#each TICK_SOUNDS as s (s.id)}
                <option value={s.id}>{localizedSoundLabel(s.id, t, s.label)}</option>
              {/each}
            </select>
            <span class="ink-select-chevron" aria-hidden="true">
              <Icon name="chevron-down" size={13} />
            </span>
          </div>
          <button
            type="button"
            class="ink-btn ink-sound-preview ink-focus"
            aria-label={t('page.timer.previewTickAria')}
            onclick={() => playTimerSoundPreview('tick', tickSound, muted ? 40 : volume)}
          >
            <Icon name="play" size={12} />
            <span>{t('timer.action.preview')}</span>
          </button>
        </div>
      </Row>
    {/if}

    <Row settingId="timer.warningEnabled" label={t('timer.settings.warningEnabled')} off={muted}>
      <Switch
        checked={warningEnabled}
        label={t('timer.settings.warningEnabled')}
        disabled={readonly || muted}
        onCheckedChange={(v) => setSetting('timer.warningEnabled', v)}
      />
    </Row>

    {#if warningEnabled}
      <Row settingId="timer.warningSound" label={t('timer.settings.warningSound')} subItem={true} off={muted}>
        <div class="ink-sound-picker">
          <div class="ink-select-wrap">
            <select
              class="ink-select ink-focus"
              aria-label={t('page.timer.warningSoundAria')}
              disabled={readonly || muted}
              value={warningSound}
              onchange={(e) => setSetting('timer.warningSound', e.currentTarget.value)}
            >
              {#each WARNING_SOUNDS as s (s.id)}
                <option value={s.id}>{localizedSoundLabel(s.id, t, s.label)}</option>
              {/each}
            </select>
            <span class="ink-select-chevron" aria-hidden="true">
              <Icon name="chevron-down" size={13} />
            </span>
          </div>
          <button
            type="button"
            class="ink-btn ink-sound-preview ink-focus"
            aria-label={t('page.timer.previewWarningAria')}
            onclick={() => playTimerSoundPreview('warning', warningSound, muted ? 40 : volume)}
          >
            <Icon name="play" size={12} />
            <span>{t('timer.action.preview')}</span>
          </button>
        </div>
      </Row>

      <Row settingId="timer.warningLeadSec" label={t('timer.settings.warningLead')} subItem={true} off={muted} stackOnNarrow={true}>
        <Segmented
          label={t('timer.settings.warningLead')}
          value={warningLeadSec}
          disabled={readonly || muted}
          options={WARNING_LEAD_OPTIONS.map((n) => ({ value: n, label: t('timer.secUnit', { n }) }))}
          onChange={(v) => setSetting('timer.warningLeadSec', Number(v))}
        />
      </Row>

      <Row settingId="timer.warningDurationSec" label={t('timer.settings.warningDuration')} subItem={true} off={muted} stackOnNarrow={true}>
        <Segmented
          label={t('timer.settings.warningDuration')}
          value={warningDurationSec}
          disabled={readonly || muted}
          options={WARNING_DURATION_OPTIONS.map((n) => ({
            value: n,
            label: n === 0 ? t('timer.settings.warningUntilEnd') : t('timer.secUnit', { n }),
          }))}
          onChange={(v) => setSetting('timer.warningDurationSec', Number(v))}
        />
      </Row>
    {/if}

    <Row settingId="timer.endEnabled" label={t('timer.settings.endEnabled')} off={muted}>
      <Switch
        checked={endEnabled}
        label={t('timer.settings.endEnabled')}
        disabled={readonly || muted}
        onCheckedChange={(v) => setSetting('timer.endEnabled', v)}
      />
    </Row>

    {#if endEnabled}
      <Row settingId="timer.endSound" label={t('timer.settings.endSound')} subItem={true} off={muted}>
        <div class="ink-sound-picker">
          <div class="ink-select-wrap">
            <select
              class="ink-select ink-focus"
              aria-label={t('page.timer.endSoundAria')}
              disabled={readonly || muted}
              value={endSound}
              onchange={(e) => setSetting('timer.endSound', e.currentTarget.value)}
            >
              {#each END_SOUNDS as s (s.id)}
                <option value={s.id}>{localizedSoundLabel(s.id, t, s.label)}</option>
              {/each}
            </select>
            <span class="ink-select-chevron" aria-hidden="true">
              <Icon name="chevron-down" size={13} />
            </span>
          </div>
          <button
            type="button"
            class="ink-btn ink-sound-preview ink-focus"
            aria-label={t('page.timer.previewEndAria')}
            onclick={() => playTimerSoundPreview('end', endSound, muted ? 40 : volume)}
          >
            <Icon name="play" size={12} />
            <span>{t('timer.action.preview')}</span>
          </button>
        </div>
      </Row>
    {/if}
  </Group>
    </div>
  </div>
</div>

<style>
  .ink-timer-face-pill {
    padding: 3px 9px;
    border-radius: 999px;
    background: var(--ink-chip-bg);
    border: 1px solid var(--ink-line);
    font-size: var(--ink-fs-xs);
    font-weight: 500;
    color: var(--ink-text);
  }

  .ink-timer-face-grid {
    position: relative;
    padding: 6px 16px 14px;
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 10px;
  }

  .ink-timer-face-grid::after {
    content: '';
    position: absolute;
    left: 16px;
    right: 16px;
    bottom: 0;
    height: 1px;
    background: var(--ink-row-divider);
    pointer-events: none;
  }

  .ink-face-card {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 10px 12px;
    border-radius: 10px;
    border: 1px solid var(--ink-card-border);
    background: var(--ink-raised);
    color: var(--ink-text);
    text-align: left;
    cursor: pointer;
    transition:
      border-color var(--ink-t-fast) var(--ink-ease),
      background var(--ink-t-fast) var(--ink-ease),
      box-shadow var(--ink-t-fast) var(--ink-ease);
  }

  .ink-face-card:hover:not(:disabled) {
    background: var(--ink-hover);
    border-color: var(--ink-card-border-hover);
  }

  .ink-face-card.is-selected {
    border-color: var(--ink-accent);
    background: var(--ink-surface);
    box-shadow: 0 0 0 1px var(--ink-accent);
  }

  .ink-face-visual {
    position: relative;
    flex: none;
    width: 68px;
    height: 46px;
    border-radius: 8px;
    overflow: hidden;
    background: var(--ink-surface);
    border: 1px solid var(--ink-line);
    display: grid;
    place-items: center;
  }

  .ink-face-img {
    width: 100%;
    height: 100%;
    object-fit: contain;
    display: block;
    padding: 3px;
  }

  .ink-face-sample {
    position: absolute;
    bottom: 2px;
    right: 4px;
    padding: 0 4px;
    border-radius: 4px;
    background: var(--ink-callout-bg);
    color: var(--ink-callout-fg);
    font-size: 9.5px;
    line-height: 1.4;
    font-variant-numeric: tabular-nums;
  }

  .ink-face-meta {
    display: flex;
    flex-direction: column;
    gap: 2px;
    min-width: 0;
  }

  .ink-face-name {
    font-size: var(--ink-fs-sm);
    font-weight: 600;
    color: var(--ink-text);
  }

  .ink-face-desc {
    font-size: var(--ink-fs-xs);
    color: var(--ink-sub);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .ink-duration-controls {
    display: flex;
    flex-direction: column;
    align-items: flex-end;
    gap: 6px;
  }

  .ink-custom-sec-wrap {
    display: inline-flex;
    align-items: center;
    gap: 6px;
  }

  .ink-sec-input {
    width: 82px;
    height: 28px;
    padding: 0 8px;
    font-family: var(--ink-font-mono);
    font-size: var(--ink-fs-xs);
    text-align: right;
  }

  .ink-range-wrap {
    display: inline-flex;
    align-items: center;
    gap: 10px;
  }

  .ink-range-val {
    min-width: 44px;
    text-align: right;
    font-family: var(--ink-font-mono);
    font-size: var(--ink-fs-sm);
    font-variant-numeric: tabular-nums;
    color: var(--ink-text-2);
  }

  .ink-sound-picker {
    display: inline-flex;
    align-items: center;
    gap: 6px;
  }

  .ink-sound-preview {
    gap: 4px;
    height: 28px;
    padding: 0 9px;
    font-size: var(--ink-fs-xs);
  }

  .ink-sound-preview:hover:not(:disabled) {
    background: var(--ink-play-hover-bg);
    border-color: var(--ink-accent);
    color: var(--ink-accent-text);
  }

  @container settings-win (width < 580px) {
    .ink-timer-face-grid {
      grid-template-columns: 1fr;
    }
  }
</style>
