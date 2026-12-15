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
  import { shortenPath } from '../models/template.js';
  import { playShutterPreview } from '../models/soundPreview.js';
  import { formatComboReadable } from '../models/shortcutDisplay.js';
  import { parseFixedSizeInput } from '../models/settingsMeta.js';
  import { createOptimisticSettingUpdater, fireAndLog, logUiError } from '../models/safeCall.js';

  /**
   * 화면 캡처 설정 페이지 (v6 — Studio Craft 헤더·Lucide 섹션·인라인 키캡·공유 버튼).
   * @type {{ client: any, onShortcutRecordingChange?: (recording: boolean) => void }}
   */
  let { client, onShortcutRecordingChange = undefined } = $props();

  let settings = $state(/** @type {Record<string, any>} */ ({}));
  let shortcuts = $state(/** @type {Array<{ id: string, combo?: string }>} */ ([]));
  let platform = $state('windows');
  let readonly = $state(false);
  let actionError = $state('');
  let addingApp = $state(false);
  let appInput = $state('');
  let scrolled = $state(false);
  let fixedDraft = $state({
    'capture.fixedWidth': '640',
    'capture.fixedHeight': '480',
  });
  /** @type {'capture.fixedWidth' | 'capture.fixedHeight' | null} */
  let focusedFixedId = null;

  function syncFixedDrafts(nextSettings) {
    for (const [id, fallback] of [
      ['capture.fixedWidth', 640],
      ['capture.fixedHeight', 480],
    ]) {
      if (focusedFixedId === id) continue;
      fixedDraft[id] = String(Number(nextSettings?.[id] ?? fallback));
    }
  }

  const settingUpdater = createOptimisticSettingUpdater({
    getClient: () => client,
    labelPrefix: 'capture',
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
      if (path === 'capture.fixedWidth' || path === 'capture.fixedHeight') {
        const fallback = path === 'capture.fixedWidth' ? 640 : 480;
        fixedDraft[path] = String(Number(restored[path] ?? fallback));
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
        shortcuts = s.shortcuts ?? [];
        platform = s.platform ?? 'windows';
        readonly = Boolean(s.readonly);
        syncFixedDrafts(settings);
      })
      .catch((err) => logUiError(c, 'capture.getState', err));
    const unsub = c.subscribe((e) => {
      if (!alive) return;
      if (e.type === 'state' && e.state) {
        settingUpdater.markSynced();
        settings = e.state.settings ?? settings;
        shortcuts = e.state.shortcuts ?? shortcuts;
        platform = e.state.platform ?? platform;
        readonly = Boolean(e.state.readonly);
        syncFixedDrafts(settings);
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

  function shortcutFor(id) {
    return shortcuts.find((s) => s.id === id)?.combo || '';
  }

  /**
   * 고정 영역 크기 입력값을 1..=8192 정수로 확정하거나 직전 정상값으로 되돌린다.
   * @param {'capture.fixedWidth' | 'capture.fixedHeight'} id
   * @param {HTMLInputElement} input
   */
  function commitFixedSize(id, input) {
    const initial = id === 'capture.fixedWidth' ? 640 : 480;
    const fallback = Number(settings[id] ?? initial);
    const res = parseFixedSizeInput(input.value, fallback);
    const nextText = String(res.value);
    fixedDraft[id] = nextText;
    input.value = nextText;
    if (res.ok && res.value !== fallback) {
      setSetting(id, res.value);
    }
  }

  let result = $derived(String(settings['capture.result'] ?? 'copy'));
  let toastDuration = $derived(String(settings['capture.toastDuration'] ?? '5s'));
  let captureCursor = $derived(Boolean(settings['capture.cursor'] ?? false));
  let captureSound = $derived(Boolean(settings['capture.sound'] ?? false));
  let captureDelay = $derived(Number(settings['capture.delay'] ?? 3));

  let quickMode = $derived(String(settings['capture.quickMode'] ?? 'screen'));
  let quickResult = $derived(String(settings['capture.quickResult'] ?? 'copy'));
  let quickFolder = $derived(String(settings['capture.quickFolder'] ?? ''));

  let element = $derived(Boolean(settings['capture.element'] ?? true));
  let magnet = $derived(Boolean(settings['capture.magnet'] ?? true));
  let excluded = $derived(Array.isArray(settings['capture.excluded']) ? settings['capture.excluded'] : []);

  let quickKey = $derived(formatComboReadable(shortcutFor('window'), platform));
  let regionKey = $derived(formatComboReadable(shortcutFor('region'), platform));

  /**
   * 캡처 종류별 「이미지 파일 저장 시」 설정 키(빈 항목 = 파일·저장 탭 값을 따른다).
   * @typedef {{ custom: string, format: string, quality: string, scale: string }} FileSaveKeys
   */
  /** @type {FileSaveKeys} */
  const REGION_FILE_KEYS = { custom: 'capture.outputCustom', format: 'capture.format', quality: 'capture.quality', scale: 'capture.scaleMode' };
  /** @type {FileSaveKeys} */
  const QUICK_FILE_KEYS = {
    custom: 'capture.quickOutputCustom',
    format: 'capture.quickFormat',
    quality: 'capture.quickQuality',
    scale: 'capture.quickScaleMode',
  };

  /**
   * 묶음의 실제 값: 항목이 비었거나 모르는 값이면 파일·저장 탭 값.
   * @param {string} key
   * @param {string} baseKey
   * @param {string[]} allowed
   * @param {string} fallback
   */
  function fileSaveValue(key, baseKey, allowed, fallback) {
    const own = String(settings[key] ?? '');
    if (allowed.includes(own)) return own;
    const base = String(settings[baseKey] ?? '');
    return allowed.includes(base) ? base : fallback;
  }
  let cursorKey = $derived(formatComboReadable(shortcutFor('c-cursor') || 'C', platform) || 'C');
  let rawDelayKey = $derived(shortcutFor('delay'));
  let delayKey = $derived(rawDelayKey ? formatComboReadable(rawDelayKey, platform) : '');

  function addExcluded() {
    const name = appInput.trim();
    if (!name || readonly) {
      addingApp = false;
      appInput = '';
      return;
    }
    if (!excluded.some((x) => String(x?.exe ?? '').toLowerCase() === name.toLowerCase())) {
      setSetting('capture.excluded', [...excluded, { exe: name, mode: 'exclude', auto: false }]);
    }
    addingApp = false;
    appInput = '';
  }

  function removeExcluded(targetExe) {
    if (readonly) return;
    setSetting(
      'capture.excluded',
      excluded.filter((x) => x?.exe !== targetExe),
    );
  }
</script>

{#snippet fileSaveRows(keys)}
  {@const custom = Boolean(settings[keys.custom] ?? false)}
  {@const fmt = fileSaveValue(keys.format, 'output.format', ['png', 'jpg', 'webp'], 'png')}
  {@const qual = fileSaveValue(keys.quality, 'output.quality', ['sharp', 'balanced', 'compact'], 'balanced')}
  {@const scale = fileSaveValue(keys.scale, 'output.scaleMode', ['native', 'logical1x', 'half', 'max1920'], 'native')}
  <Row settingId={keys.custom} label={t('page.capture.fileSave')} sub={t('page.capture.fileSaveSub')} stackOnNarrow={true}>
    <Segmented
      label={t('page.capture.fileSaveAria')}
      value={custom ? 'custom' : 'default'}
      disabled={readonly}
      options={[
        { value: 'default', label: t('page.capture.fileSave.default') },
        { value: 'custom', label: t('page.capture.fileSave.custom') },
      ]}
      onChange={(v) => setSetting(keys.custom, v === 'custom')}
    />
  </Row>
  {#if custom}
    <!-- ink-row-wrap: 다음 줄이 구분선을 그리게 한다(이 상자 위에는 그리지 않음) -->
    <div class="ink-row-wrap ink-file-opts-wrap">
      <div class="ink-file-opts" role="group" aria-label={t('page.capture.fileSave.panelAria')}>
        <div class="ink-file-opt" data-setting-id={keys.format}>
          <span class="ink-file-opt-label">{t('page.capture.fileSave.format')}</span>
          <Segmented
            label={t('page.capture.fileSave.format')}
            compact={true}
            value={fmt}
            disabled={readonly}
            options={[
              { value: 'png', label: t('page.capture.format.png') },
              { value: 'jpg', label: t('page.capture.format.jpg') },
              { value: 'webp', label: t('page.capture.format.webp') },
            ]}
            onChange={(v) => setSetting(keys.format, String(v))}
          />
        </div>
        <div class="ink-file-opt" data-setting-id={keys.quality}>
          <span class="ink-file-opt-label">
            {t('page.capture.fileSave.quality')}
            {#if fmt === 'png'}<em>{t('page.capture.fileSave.pngNote')}</em>{/if}
          </span>
          <Segmented
            label={t('page.capture.fileSave.quality')}
            compact={true}
            value={qual}
            disabled={readonly || fmt === 'png'}
            options={[
              { value: 'sharp', label: t('capture.saveOpts.sharp') },
              { value: 'balanced', label: t('capture.saveOpts.balanced') },
              { value: 'compact', label: t('capture.saveOpts.compact') },
            ]}
            onChange={(v) => setSetting(keys.quality, String(v))}
          />
        </div>
        <div class="ink-file-opt" data-setting-id={keys.scale}>
          <span class="ink-file-opt-label">{t('page.capture.fileSave.scale')}</span>
          <Segmented
            label={t('page.capture.fileSave.scale')}
            compact={true}
            value={scale}
            disabled={readonly}
            options={[
              { value: 'native', label: t('page.capture.fileSave.scale.native') },
              { value: 'logical1x', label: t('page.capture.fileSave.scale.logical1x') },
              { value: 'half', label: t('capture.saveOpts.scale.half') },
              { value: 'max1920', label: t('page.capture.fileSave.scale.max1920') },
            ]}
            onChange={(v) => setSetting(keys.scale, String(v))}
          />
        </div>
      </div>
    </div>
  {/if}
{/snippet}

<div class="ink-page">
  <PageHeader
    icon="region"
    title={t('page.capture.title')}
    subtitle={t('page.capture.subtitle')}
    {client}
    shortcutIds={['region', 'window']}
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
  <SectionLabel icon="image" title={t('page.capture.section.result')} tag={regionKey || undefined} />
  <Group>
    <Row settingId="capture.result" label={t('page.capture.result')} stackOnNarrow={true}>
      <Segmented
        label={t('page.capture.resultAria')}
        value={result}
        disabled={readonly}
        options={[
          { value: 'copy', label: t('page.capture.result.copy') },
          { value: 'save', label: t('page.capture.result.save') },
          { value: 'both', label: t('page.capture.result.both') },
        ]}
        onChange={(v) => setSetting('capture.result', String(v))}
      />
    </Row>

    {@render fileSaveRows(REGION_FILE_KEYS)}

    <Row
      settingId="capture.toastDuration"
      label={t('page.capture.toastDuration')}
      sub={t('page.capture.toastDurationSub')}
      stackOnNarrow={true}
    >
      <Segmented
        label={t('page.capture.toastDurationAria')}
        value={toastDuration}
        disabled={readonly}
        options={[
          { value: 'off', label: t('page.capture.toastDuration.off') },
          { value: '3s', label: t('page.capture.toastDuration.3s') },
          { value: '5s', label: t('page.capture.toastDuration.5s') },
          { value: '10s', label: t('page.capture.toastDuration.10s') },
          { value: '15s', label: t('page.capture.toastDuration.15s') },
          { value: 'stay', label: t('page.capture.toastDuration.stay') },
        ]}
        onChange={(v) => setSetting('capture.toastDuration', String(v))}
      />
    </Row>

    <Row settingId="capture.cursor" label={t('page.capture.cursor')} sub={t('page.capture.cursorSub', { key: cursorKey })}>
      <Switch
        checked={captureCursor}
        label={t('page.capture.cursor')}
        disabled={readonly}
        onCheckedChange={(v) => setSetting('capture.cursor', v)}
      />
    </Row>

    <Row settingId="capture.sound" label={t('page.capture.sound')} sub={t('page.capture.soundSub')}>
      <div class="ink-row-inline">
        <button
          type="button"
          class="ink-btn ink-sound-preview ink-focus"
          aria-label={t('page.capture.soundPreviewAria')}
          onclick={playShutterPreview}
        >
          <Icon name="play" size={12} />
          <span>{t('page.capture.soundPreview')}</span>
        </button>
        <Switch
          checked={captureSound}
          label={t('page.capture.sound')}
          disabled={readonly}
          onCheckedChange={(v) => setSetting('capture.sound', v)}
        />
      </div>
    </Row>

    <Row
      settingId="capture.delay"
      label={t('page.capture.delay')}
      sub={t('page.capture.delaySub', { key: delayKey || t('help.card.unset') })}
      stackOnNarrow={true}
    >
      <Segmented
        label={t('page.capture.delayAria')}
        value={captureDelay}
        disabled={readonly}
        options={[
          { value: 3, label: t('page.capture.delay.3s') },
          { value: 5, label: t('page.capture.delay.5s') },
          { value: 10, label: t('page.capture.delay.10s') },
        ]}
        onChange={(v) => setSetting('capture.delay', Number(v))}
      />
    </Row>
  </Group>

  <SectionLabel icon="zap" title={t('page.capture.section.quick')} tag={quickKey || undefined} />
  <Group>
    <Row
      settingId="capture.quickMode"
      label={quickKey ? t('page.capture.quickMode', { key: quickKey }) : t('page.capture.quickModeUnset')}
      sub={t(`page.capture.quickModeSub.${quickMode}`)}
      stackOnNarrow={true}
    >
      <Segmented
        label={t('page.capture.quickModeAria')}
        value={quickMode}
        disabled={readonly}
        options={[
          { value: 'screen', label: t('page.capture.quickMode.screen') },
          { value: 'active', label: t('page.capture.quickMode.active') },
          { value: 'pick', label: t('page.capture.quickMode.pick') },
        ]}
        onChange={(v) => setSetting('capture.quickMode', String(v))}
      />
    </Row>

    <Row settingId="capture.quickResult" label={t('page.capture.quickResult')} stackOnNarrow={true}>
      <Segmented
        label={t('page.capture.quickResultAria')}
        value={quickResult}
        disabled={readonly}
        options={[
          { value: 'copy', label: t('page.capture.quickResult.copy') },
          { value: 'save', label: t('page.capture.quickResult.save') },
          { value: 'both', label: t('page.capture.quickResult.both') },
        ]}
        onChange={(v) => setSetting('capture.quickResult', String(v))}
      />
    </Row>

    <Row
      settingId="capture.quickFolder"
      label={t('page.capture.quickFolder')}
      sub={quickFolder ? shortenPath(quickFolder) : t('page.capture.quickFolderDefault')}
      subMono={Boolean(quickFolder)}
      stackOnNarrow={true}
    >
      <div class="ink-row-inline">
        <button
          type="button"
          class="ink-btn ink-focus"
          aria-label={t('page.capture.quickFolderOpenAria')}
          onclick={() => fireAndLog(client, 'capture.folderOpenQuick', () => client.run('folder.openQuick'))}
        >
          {t('general.data.openBtn')}
        </button>
        <button
          type="button"
          class="ink-btn ink-focus"
          disabled={readonly}
          onclick={() => fireAndLog(client, 'capture.folderPickQuick', () => client.run('folder.pickQuick'))}
        >
          {t('common.change')}
        </button>
        {#if quickFolder}
          <button
            type="button"
            class="ink-btn ink-focus"
            disabled={readonly}
            onclick={() => fireAndLog(client, 'capture.folderResetQuick', () => client.run('folder.resetQuick'))}
          >
            {t('page.capture.quickFolderReset')}
          </button>
        {/if}
      </div>
    </Row>

    {@render fileSaveRows(QUICK_FILE_KEYS)}
  </Group>

  <SectionLabel icon="crop" title={t('page.capture.fixedTitle')} />
  <Group>
    {#each /** @type {const} */ ([['Width', 640], ['Height', 480]]) as [axis, initial] (axis)}
      {@const id = /** @type {'capture.fixedWidth' | 'capture.fixedHeight'} */ (`capture.fixed${axis}`)}
      <Row settingId={id} label={t(`page.capture.fixed${axis}`)} sub={axis === 'Height' ? t('page.capture.fixedSub') : undefined}>
        <input
          class="ink-input ink-fixed-input ink-focus"
          name={id}
          aria-label={t(`page.capture.fixed${axis}`)}
          type="text"
          inputmode="numeric"
          value={fixedDraft[id]}
          disabled={readonly}
          onfocus={() => {
            focusedFixedId = id;
          }}
          oninput={(e) => {
            fixedDraft[id] = e.currentTarget.value;
          }}
          onchange={(e) => commitFixedSize(id, e.currentTarget)}
          onblur={(e) => {
            if (focusedFixedId === id) focusedFixedId = null;
            commitFixedSize(id, e.currentTarget);
          }}
          onkeydown={(e) => {
            if (e.key === 'Enter') {
              e.preventDefault();
              commitFixedSize(id, e.currentTarget);
            } else if (e.key === 'Escape') {
              e.preventDefault();
              e.stopPropagation();
              const fb = String(Number(settings[id] ?? initial));
              fixedDraft[id] = fb;
              e.currentTarget.value = fb;
            }
          }}
        />
      </Row>
    {/each}
  </Group>

  <SectionLabel icon="scan-search" title={t('page.capture.section.smart')} />
  <Group>
    <Row settingId="capture.element" label={t('page.capture.element')} sub={t('page.capture.elementSub')}>
      <Switch
        checked={element}
        label={t('page.capture.element')}
        disabled={readonly}
        onCheckedChange={(v) => setSetting('capture.element', v)}
      />
    </Row>

    <Row settingId="capture.magnet" label={t('page.capture.magnet')} sub={t('page.capture.magnetSub')}>
      <Switch
        checked={magnet}
        label={t('page.capture.magnet')}
        disabled={readonly}
        onCheckedChange={(v) => setSetting('capture.magnet', v)}
      />
    </Row>

    <Row
      settingId="capture.excluded"
      label={t('page.capture.excluded')}
      sub={t('page.capture.excludedAutoNote')}
      stackOnNarrow={true}
    >
      <div class="ink-excl-wrap">
        {#each excluded as item (item.exe)}
          <span class="ink-tag">
            <span>{item.exe}</span>
            <button
              type="button"
              class="ink-tag-x ink-focus"
              aria-label={t('page.capture.excludedRemoveAria', { app: item.exe })}
              disabled={readonly}
              onclick={() => removeExcluded(item.exe)}
            >
              ×
            </button>
          </span>
        {/each}
        {#if addingApp}
          <input
            type="text"
            class="ink-input ink-tag-input ink-focus"
            aria-label={t('page.capture.excludedInputAria')}
            placeholder={t('page.capture.excludedPlaceholder')}
            bind:value={appInput}
            onkeydown={(e) => {
              if (e.key === 'Enter') {
                e.preventDefault();
                addExcluded();
              } else if (e.key === 'Escape') {
                e.stopPropagation();
                addingApp = false;
                appInput = '';
              }
            }}
            onblur={addExcluded}
          />
        {:else}
          <button
            type="button"
            class="ink-btn ink-focus"
            disabled={readonly}
            onclick={() => (addingApp = true)}
          >
            {t('common.add')}
          </button>
        {/if}
      </div>
    </Row>
  </Group>
    </div>
  </div>
</div>

<style>
  /* 「이미지 파일 저장 시」 직접 설정: 줄 아래 옅은 안쪽 상자, 3칸을 얇은 세로선으로 나눈다 */
  .ink-file-opts-wrap {
    padding: 0 16px 13px;
    container-type: inline-size;
  }

  .ink-file-opts {
    display: grid;
    grid-template-columns: repeat(3, minmax(max-content, 1fr));
    padding: 9px 0 11px;
    border-radius: 10px;
    background: color-mix(in srgb, var(--ink-bg) 55%, var(--ink-group-bg));
    border: 1px solid var(--ink-row-divider);
  }

  .ink-file-opt {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 5px;
    min-width: 0;
    padding: 0 16px;
  }

  .ink-file-opt + .ink-file-opt {
    border-left: 1px solid var(--ink-row-divider);
  }

  .ink-file-opt-label {
    display: inline-flex;
    align-items: baseline;
    gap: 6px;
    font-size: var(--ink-fs-xs);
    font-weight: 500;
    color: var(--ink-sub);
  }

  .ink-file-opt-label em {
    font-style: normal;
    font-weight: 400;
    color: var(--ink-muted);
  }

  /* 좁은 창: 세로선 없이 왼쪽부터 줄바꿈(기본 규칙보다 뒤에 둬야 이긴다) */
  @container (max-width: 560px) {
    .ink-file-opts {
      display: flex;
      flex-wrap: wrap;
      gap: 8px 24px;
      padding: 9px 16px 11px;
    }

    .ink-file-opt {
      padding: 0;
    }

    .ink-file-opt + .ink-file-opt {
      border-left: 0;
    }
  }

  .ink-fixed-input {
    width: 88px;
    padding: 4px 7px;
    font-variant-numeric: tabular-nums;
    text-align: right;
  }

  .ink-row-inline {
    display: inline-flex;
    align-items: center;
    gap: 8px;
    flex-wrap: wrap;
    justify-content: flex-end;
  }

  .ink-sound-preview {
    gap: 4px;
    height: 26px;
    padding: 0 9px;
    font-size: var(--ink-fs-xs);
  }

  .ink-sound-preview:hover:not(:disabled) {
    background: var(--ink-play-hover-bg);
    border-color: var(--ink-accent);
    color: var(--ink-accent-text);
  }

  .ink-excl-wrap {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    align-items: center;
    justify-content: flex-end;
  }

  .ink-tag {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    height: 26px;
    padding: 0 8px 0 10px;
    border-radius: 999px;
    background: var(--ink-chip-bg);
    border: 1px solid var(--ink-line);
    font-family: var(--ink-font-mono);
    font-size: var(--ink-fs-xs);
    color: var(--ink-text-2);
  }

  .ink-tag-x {
    border: 0;
    background: transparent;
    color: var(--ink-muted);
    cursor: pointer;
    font-size: 14px;
    line-height: 1;
    padding: 0 2px;
    border-radius: 4px;
  }

  .ink-tag-x:hover:not(:disabled) {
    color: var(--ink-danger);
  }

  .ink-tag-input {
    width: 132px;
    height: 26px;
    padding: 0 8px;
    font-size: var(--ink-fs-xs);
  }
</style>
