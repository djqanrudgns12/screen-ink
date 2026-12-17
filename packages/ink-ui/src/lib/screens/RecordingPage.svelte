<script>
  import { onDestroy, tick } from 'svelte';
  import Banner from '../components/Banner.svelte';
  import Group from '../components/Group.svelte';
  import PageHeader from '../components/PageHeader.svelte';
  import Row from '../components/Row.svelte';
  import SectionLabel from '../components/SectionLabel.svelte';
  import Segmented from '../components/Segmented.svelte';
  import Switch from '../components/Switch.svelte';
  import Sheet from '../components/Sheet.svelte';
  import { t } from '../i18n/index.svelte.js';
  import { createOptimisticSettingUpdater, fireAndLog, logUiError } from '../models/safeCall.js';

  /**
   * 화면 녹화 설정 페이지 (v6 — Studio Craft 헤더·Lucide 섹션·공유 버튼).
   * @type {{ client: any, onShortcutRecordingChange?: (recording: boolean) => void }}
   */
  let { client, onShortcutRecordingChange = undefined } = $props();

  let settings = $state(/** @type {Record<string, any>} */ ({}));
  let microphone = $state(/** @type {'granted' | 'notDetermined' | 'denied' | 'unsupported' | null} */ (null));
  let readonly = $state(false);
  let micSheetOpen = $state(false);
  let selectedMic = $state('');
  let rawMicDevices = $state(/** @type {Array<{ id: string, label: string }>} */ ([]));
  let scrolled = $state(false);
  let actionError = $state('');
  let micReqSeq = 0;
  let mounted = true;

  const settingUpdater = createOptimisticSettingUpdater({
    getClient: () => client,
    labelPrefix: 'recording',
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
  });

  onDestroy(() => {
    mounted = false;
    micReqSeq += 1;
    settingUpdater.dispose();
    stopMicWatch();
  });

  /** @type {ReturnType<typeof setInterval> | null} */
  let micWatch = null;
  function stopMicWatch() {
    if (micWatch) clearInterval(micWatch);
    micWatch = null;
  }
  function refreshMicPermission() {
    fireAndLog(client, 'recording.permRefresh', () => client.run('perm.refresh'));
  }
  /** 마이크 [허용 요청]·[열기] 뒤 30초 동안 1.5초마다 다시 읽어, OS 허용 창·설정에서 켠 순간 안내 줄이 사라지게 한다(일반 탭과 같은 방식). */
  function requestMicPermission() {
    fireAndLog(client, 'recording.permMic', () => client.run('perm.microphone'));
    stopMicWatch();
    let left = 20;
    micWatch = setInterval(() => {
      refreshMicPermission();
      left -= 1;
      if (left <= 0 || microphone === 'granted') stopMicWatch();
    }, 1500);
  }
  /** 시스템 설정에서 돌아오면 안내 줄을 다시 맞춘다 — 권한이 아직 없을 때만 읽는다. */
  function handleWindowFocus() {
    if (microphone === 'denied' || microphone === 'notDetermined') refreshMicPermission();
  }

  async function loadAudioInputs() {
    const seq = ++micReqSeq;
    const reqClient = client;
    try {
      const list = await reqClient.audioInputs?.();
      if (!mounted || seq !== micReqSeq || reqClient !== client) return;
      rawMicDevices = Array.isArray(list) ? list : [];
    } catch (err) {
      logUiError(reqClient, 'recording.audioInputs', err);
      if (!mounted || seq !== micReqSeq || reqClient !== client) return;
      rawMicDevices = [];
    }
  }

  $effect(() => {
    const c = client;
    let alive = true;
    c.getState()
      .then((s) => {
        if (!alive) return;
        settingUpdater.markSynced();
        settings = s.settings ?? {};
        microphone = s.microphone ?? null;
        readonly = Boolean(s.readonly);
      })
      .catch((err) => logUiError(c, 'recording.getState', err));
    void loadAudioInputs();
    const unsub = c.subscribe((e) => {
      if (!alive) return;
      if (e.type === 'state' && e.state) {
        settingUpdater.markSynced();
        settings = e.state.settings ?? settings;
        if ('microphone' in e.state) {
          microphone = e.state.microphone ?? null;
        }
        readonly = Boolean(e.state.readonly);
      }
    });
    return () => {
      alive = false;
      micReqSeq += 1;
      unsub?.();
    };
  });

  function setSetting(path, value) {
    void settingUpdater.set(path, value);
  }

  let recordQuality = $derived(String(settings['record.quality'] ?? 'standard'));
  let recordMaxRes = $derived(String(settings['record.maxResolution'] ?? 'original'));
  let recordFps = $derived(Number(settings['record.fps'] ?? 30));
  let recordCursor = $derived(Boolean(settings['record.cursor'] ?? true));
  let recordMic = $derived(Boolean(settings['record.mic'] ?? false));
  let micDeviceId = $derived(String(settings['record.micDevice'] ?? ''));

  let estimatedMbPerMin = $derived.by(() => {
    const pixels = recordMaxRes === '720p' ? 1280 * 720 : recordMaxRes === '1080p' ? 1920 * 1080 : 2560 * 1440;
    const bpp = recordQuality === 'high' ? 0.12 : recordQuality === 'compact' ? 0.05 : 0.08;
    const bps = Math.min(16_000_000, Math.max(1_000_000, pixels * recordFps * bpp));
    return Math.max(1, Math.round((bps * 60) / 8 / 1_000_000));
  });

  let activeMicLabel = $derived.by(() => {
    if (!recordMic) return t('page.recording.micSub');
    if (!micDeviceId) return t('page.capture.micDefault');
    const found = rawMicDevices.find((d) => d.id === micDeviceId);
    if (found) return found.label;
    if (micDeviceId === 'built-in') return t('page.capture.micBuiltIn');
    if (micDeviceId === 'usb') return t('page.capture.micUsb');
    return micDeviceId;
  });

  function onToggleMic(next) {
    if (readonly) return;
    if (next && !recordMic) {
      selectedMic = micDeviceId;
      loadAudioInputs();
      micSheetOpen = true;
    } else {
      setSetting('record.mic', false);
    }
  }

  function openMicPicker() {
    selectedMic = micDeviceId;
    loadAudioInputs();
    micSheetOpen = true;
  }

  function confirmMic() {
    setSetting('record.micDevice', selectedMic);
    setSetting('record.mic', true);
    micSheetOpen = false;
  }
</script>

<svelte:window onfocus={handleWindowFocus} />

<div class="ink-page">
  <PageHeader
    icon="record"
    title={t('page.recording.title')}
    subtitle={t('page.recording.subtitle')}
    {client}
    shortcutIds={['record']}
    {onShortcutRecordingChange}
    {scrolled}
  />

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
  <SectionLabel icon="film" title={t('page.recording.section.video')} />
  <Group>
    <Row
      settingId="record.quality"
      label={t('page.capture.recordQuality')}
      sub={t('page.capture.recordQualitySub', {
        res: t(`page.capture.recordRes.${recordMaxRes}`),
        fps: recordFps,
        mb: estimatedMbPerMin,
      })}
      stackOnNarrow={true}
    >
      <Segmented
        label={t('page.capture.recordQualityAria')}
        value={recordQuality}
        disabled={readonly}
        options={[
          { value: 'high', label: t('page.capture.recordQuality.high') },
          { value: 'standard', label: t('page.capture.recordQuality.standard') },
          { value: 'compact', label: t('page.capture.recordQuality.compact') },
        ]}
        onChange={(v) => setSetting('record.quality', String(v))}
      />
    </Row>

    <Row
      settingId="record.maxResolution"
      label={t('page.capture.recordRes')}
      sub={t('page.capture.recordResSub')}
      stackOnNarrow={true}
    >
      <Segmented
        label={t('page.capture.recordResAria')}
        value={recordMaxRes}
        disabled={readonly}
        options={[
          { value: 'original', label: t('page.capture.recordRes.original') },
          { value: '1080p', label: t('page.capture.recordRes.1080p') },
          { value: '720p', label: t('page.capture.recordRes.720p') },
        ]}
        onChange={(v) => setSetting('record.maxResolution', String(v))}
      />
    </Row>

    <Row settingId="record.fps" label={t('page.capture.fps')}>
      <Segmented
        label={t('page.capture.fpsAria')}
        value={recordFps}
        disabled={readonly}
        options={[
          { value: 30, label: '30 fps' },
          { value: 60, label: '60 fps' },
        ]}
        onChange={(v) => setSetting('record.fps', Number(v))}
      />
    </Row>

    <Row settingId="record.cursor" label={t('page.recording.cursor')} sub={t('page.recording.cursorSub')}>
      <Switch
        checked={recordCursor}
        label={t('page.recording.cursor')}
        disabled={readonly}
        onCheckedChange={(v) => setSetting('record.cursor', v)}
      />
    </Row>
  </Group>

  <SectionLabel icon="mic" title={t('page.recording.section.audio')} />
  <Group>
    <Row settingId="record.mic" label={t('page.capture.mic')} sub={activeMicLabel} stackOnNarrow={true}>
      <div class="ink-row-inline">
        {#if recordMic}
          <button
            type="button"
            class="ink-btn ink-focus"
            disabled={readonly}
            onclick={openMicPicker}
          >
            {t('common.change')}
          </button>
        {/if}
        <Switch
          checked={recordMic}
          label={t('page.capture.mic')}
          disabled={readonly}
          onCheckedChange={onToggleMic}
        />
      </div>
    </Row>
  </Group>

  {#if microphone === 'denied' || microphone === 'notDetermined'}
    <p class="ink-mic-perm-note">
      <span>{microphone === 'notDetermined' ? t('general.checkup.micAsk') : t('general.checkup.micOff')}</span>
      <button type="button" class="ink-btn ink-focus" onclick={requestMicPermission}>
        {microphone === 'denied' ? t('general.checkup.openBtn') : t('general.checkup.micRequestBtn')}
      </button>
    </p>
  {/if}
    </div>
  </div>
</div>

<Sheet
  bind:open={micSheetOpen}
  title={t('page.capture.micSheetTitle')}
  description={t('page.capture.micSheetDesc')}
  confirmLabel={t('page.capture.micSheetConfirm')}
  cancelLabel={t('common.cancel')}
  onConfirm={confirmMic}
>
  <div class="ink-mic-list">
    <button
      type="button"
      class="ink-mic-option ink-focus"
      class:is-selected={selectedMic === ''}
      onclick={() => (selectedMic = '')}
    >
      <span>{t('page.capture.micDefault')}</span>
    </button>
    {#each rawMicDevices as dev (dev.id)}
      <button
        type="button"
        class="ink-mic-option ink-focus"
        class:is-selected={selectedMic === dev.id}
        onclick={() => (selectedMic = dev.id)}
      >
        <span>{dev.label}</span>
      </button>
    {/each}
    {#if rawMicDevices.length === 0}
      <p class="ink-mic-empty">{t('page.capture.micUnavailable')}</p>
    {/if}
  </div>
</Sheet>

<style>
  .ink-row-inline {
    display: inline-flex;
    align-items: center;
    gap: 8px;
  }

  .ink-mic-perm-note {
    margin: 10px 4px 0;
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
    padding: 8px 12px;
    border-radius: var(--ink-r-row);
    background: var(--ink-attn-bg);
    box-shadow: var(--ink-attn-ring);
    font-size: var(--ink-fs-sm);
    color: var(--ink-text-2);
  }

  .ink-mic-list {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  .ink-mic-option {
    display: flex;
    align-items: center;
    justify-content: space-between;
    width: 100%;
    padding: 9px 12px;
    border-radius: var(--ink-r-btn);
    border: 1px solid var(--ink-line);
    background: var(--ink-raised);
    color: var(--ink-text);
    font-family: inherit;
    font-size: var(--ink-fs-sm);
    text-align: left;
    cursor: pointer;
  }

  .ink-mic-option:hover {
    background: var(--ink-hover);
  }

  .ink-mic-option.is-selected {
    border-color: var(--ink-accent);
    background: var(--ink-accent-soft);
    color: var(--ink-accent-text);
    font-weight: 600;
  }

  .ink-mic-empty {
    margin: 4px 0 0;
    font-size: var(--ink-fs-xs);
    color: var(--ink-muted);
  }
</style>
