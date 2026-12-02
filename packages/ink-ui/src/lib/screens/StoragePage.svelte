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
  import { t, locale } from '../i18n/index.svelte.js';
  import { createOptimisticSettingUpdater, fireAndLog, logUiError } from '../models/safeCall.js';
  import {
    DEFAULT_FILENAME_PREFIX,
    DEFAULT_FILENAME_TEMPLATE,
    buildFilenameTemplate,
    parseFilenameTemplate,
    renderFilenamePreview,
    shortenPath,
    validateFilenamePrefix,
    validateFilenameTemplate,
  } from '../models/template.js';

  /**
   * 파일·저장 설정 페이지 (저장 폴더·단순화 파일명·화질/포맷·캡처 영역 기록).
   * @type {{ client: any }}
   */
  let { client } = $props();

  let settings = $state(/** @type {Record<string, any>} */ ({}));
  let defaultOutputFolder = $state('');
  let historyCount = $state(0);
  let recentSig = $state('');
  let storageStats = $state(/** @type {{ folder: string, imageCount: number, exists: boolean } | null} */ (null));
  let readonly = $state(false);
  let scrolled = $state(false);
  let actionError = $state('');
  let draftTemplate = $state(DEFAULT_FILENAME_TEMPLATE);
  let draftPrefix = $state(DEFAULT_FILENAME_PREFIX);
  let customOpen = $state(false);
  let templateSynced = $state(false);
  let statsReqSeq = 0;

  function applyRemoteTemplate(raw, initialize = false) {
    const tpl = String(raw || DEFAULT_FILENAME_TEMPLATE);
    draftTemplate = tpl;
    const parsed = parseFilenameTemplate(tpl);
    if (parsed.preset !== 'custom') {
      draftPrefix = parsed.prefix;
    }
    if (initialize) {
      customOpen = parsed.preset === 'custom';
      templateSynced = true;
    }
  }

  function applyStateSnapshot(s, initialize = false) {
    settings = s.settings ?? settings;
    defaultOutputFolder = String(s.defaultOutputFolder ?? defaultOutputFolder);
    historyCount = Number(s.historyCount ?? 0);
    readonly = Boolean(s.readonly);
    const rec = Array.isArray(s.recentCaptures) ? s.recentCaptures : [];
    recentSig = `${rec.length}:${rec[0]?.id ?? 0}`;
    const remote = s.settings?.['output.template'];
    if (initialize && !templateSynced) {
      applyRemoteTemplate(remote, true);
    } else if (
      typeof remote === 'string' &&
      remote !== draftTemplate &&
      document.activeElement?.getAttribute('data-template-input') !== 'true' &&
      document.activeElement?.getAttribute('data-prefix-input') !== 'true'
    ) {
      applyRemoteTemplate(remote, false);
    }
  }

  async function refreshStorageStats() {
    if (typeof client.getStorageStats !== 'function') return;
    const seq = ++statsReqSeq;
    try {
      const stats = await client.getStorageStats();
      if (seq === statsReqSeq && stats) {
        storageStats = stats;
      }
    } catch {
      // ignore transient errors in preview/mock
    }
  }

  const settingUpdater = createOptimisticSettingUpdater({
    getClient: () => client,
    labelPrefix: 'storage',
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
      if (path === 'output.template') {
        applyRemoteTemplate(restored['output.template'], false);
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
        applyStateSnapshot(s, true);
      })
      .catch((err) => logUiError(c, 'storage.getState', err));
    const unsub = c.subscribe((e) => {
      if (!alive) return;
      if (e.type === 'state' && e.state) {
        settingUpdater.markSynced();
        applyStateSnapshot(e.state, !templateSynced);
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

  let folder = $derived(String(settings['output.folder'] ?? ''));
  let effectiveFolder = $derived(folder || defaultOutputFolder);
  let dateSubfolder = $derived(Boolean(settings['output.dateSubfolder'] ?? false));
  let format = $derived(String(settings['output.format'] ?? 'png'));
  let quality = $derived(String(settings['output.quality'] ?? 'balanced'));
  let scaleMode = $derived(String(settings['output.scaleMode'] ?? 'native'));
  let historyMax = $derived(Number(settings['capture.historyMax'] ?? 20));

  $effect(() => {
    // 저장 폴더·날짜 하위폴더 설정이나 최근 캡처가 바뀔 때마다 저장된 사진 수를 갱신한다.
    void effectiveFolder;
    void dateSubfolder;
    void recentSig;
    refreshStorageStats();
  });

  $effect(() => {
    const onFocus = () => refreshStorageStats();
    window.addEventListener('focus', onFocus);
    return () => window.removeEventListener('focus', onFocus);
  });

  let parsedTemplate = $derived(parseFilenameTemplate(draftTemplate));
  let prefixError = $derived(validateFilenamePrefix(draftPrefix, locale.lang));
  let templateError = $derived(validateFilenameTemplate(draftTemplate, locale.lang));
  let previewName = $derived(renderFilenamePreview(draftTemplate, undefined, 1, format));
  let isPng = $derived(format === 'png');

  let tokenChips = $derived([
    { token: '{yyyy}', label: t('page.storage.token.yyyy') },
    { token: '{MM}', label: t('page.storage.token.MM') },
    { token: '{dd}', label: t('page.storage.token.dd') },
    { token: '{HH}', label: t('page.storage.token.HH') },
    { token: '{mm}', label: t('page.storage.token.mm') },
    { token: '{ss}', label: t('page.storage.token.ss') },
    { token: '{n}', label: t('page.storage.token.n') },
    { token: locale.lang === 'en' ? '{app}' : '{앱}', label: t('page.storage.token.app') },
  ]);

  function selectPreset(preset) {
    if (readonly) return;
    const prefix = parsedTemplate.preset === 'custom' && !draftPrefix ? DEFAULT_FILENAME_PREFIX : draftPrefix;
    if (validateFilenamePrefix(prefix, locale.lang)) return;
    const nextTpl = buildFilenameTemplate(preset, prefix);
    draftPrefix = prefix;
    draftTemplate = nextTpl;
    customOpen = false;
    setSetting('output.template', nextTpl);
  }

  function onPrefixInput() {
    if (readonly || parsedTemplate.preset === 'custom') return;
    if (validateFilenamePrefix(draftPrefix, locale.lang)) return;
    draftTemplate = buildFilenameTemplate(parsedTemplate.preset, draftPrefix);
  }

  function commitPrefix() {
    if (readonly || parsedTemplate.preset === 'custom') return;
    if (validateFilenamePrefix(draftPrefix, locale.lang)) return;
    const nextTpl = buildFilenameTemplate(parsedTemplate.preset, draftPrefix);
    draftTemplate = nextTpl;
    if (nextTpl !== settings['output.template']) {
      setSetting('output.template', nextTpl);
    }
  }

  function commitTemplate() {
    if (readonly || templateError) return;
    const parsed = parseFilenameTemplate(draftTemplate);
    if (parsed.preset !== 'custom') {
      draftPrefix = parsed.prefix;
    }
    if (draftTemplate !== settings['output.template']) {
      setSetting('output.template', draftTemplate);
    }
  }

  function appendToken(token) {
    if (readonly) return;
    const sep = draftTemplate && !draftTemplate.endsWith('_') && !draftTemplate.endsWith('-') ? '_' : '';
    draftTemplate = `${draftTemplate}${sep}${token}`;
    if (!validateFilenameTemplate(draftTemplate, locale.lang)) {
      setSetting('output.template', draftTemplate);
    }
  }
</script>

<div class="ink-page">
  <PageHeader
    icon="folder"
    title={t('page.storage.title')}
    subtitle={t('page.storage.subtitle')}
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
  <SectionLabel icon="folder-open" title={t('page.storage.section.folder')} />
  <Group>
    <Row
      settingId="output.folder"
      label={t('page.capture.folder')}
      sub={effectiveFolder ? shortenPath(effectiveFolder, 34) : ''}
      subTitle={effectiveFolder}
      subMono={true}
      badge={storageStats ? (storageStats.imageCount > 0 ? t('page.storage.savedCount', { n: storageStats.imageCount }) : t('page.storage.savedCountEmpty')) : ''}
      stackOnNarrow={true}
    >
      <div class="ink-row-inline">
        <button
          type="button"
          class="ink-btn ink-focus"
          aria-label={t('page.capture.folderOpenAria')}
          onclick={() => fireAndLog(client, 'storage.folderOpen', () => client.run('folder.open'))}
        >
          {t('general.data.openBtn')}
        </button>
        <button
          type="button"
          class="ink-btn ink-focus"
          disabled={readonly}
          onclick={() => fireAndLog(client, 'storage.folderPick', () => client.run('folder.pick'))}
        >
          {t('common.change')}
        </button>
      </div>
    </Row>

    <Row
      settingId="output.dateSubfolder"
      label={t('page.capture.dateSubfolder')}
      sub={t('page.capture.dateSubfolderSub')}
    >
      <Switch
        checked={dateSubfolder}
        label={t('page.capture.dateSubfolder')}
        disabled={readonly}
        onCheckedChange={(v) => setSetting('output.dateSubfolder', v)}
      />
    </Row>

    <Row
      settingId="output.template"
      label={t('page.capture.template')}
      sub={parsedTemplate.preset === 'custom' ? t('page.storage.nameCustomActive') : undefined}
      subLead={parsedTemplate.preset === 'custom' ? '' : t('page.storage.templateLead')}
      subCode={parsedTemplate.preset === 'custom' ? '' : previewName}
      stackOnNarrow={true}
    >
      <div class="ink-tpl-col">
        <Segmented
          label={t('page.storage.nameStyleAria')}
          value={parsedTemplate.preset === 'custom' ? '' : parsedTemplate.preset}
          disabled={readonly}
          options={[
            { value: 'date-seq', label: t('page.storage.namePreset.dateSeq') },
            { value: 'seq', label: t('page.storage.namePreset.seq') },
            { value: 'date-time', label: t('page.storage.namePreset.dateTime') },
          ]}
          onChange={(v) => selectPreset(String(v))}
        />

        {#if parsedTemplate.preset !== 'custom' && !customOpen}
          <div class="ink-prefix-row">
            <span class="ink-prefix-label">{t('page.storage.namePrefix')}</span>
            <input
              type="text"
              class="ink-input ink-prefix-input ink-focus"
              data-prefix-input="true"
              aria-label={t('page.storage.namePrefixAria')}
              aria-invalid={Boolean(prefixError)}
              placeholder={t('page.storage.namePrefixPlaceholder')}
              disabled={readonly}
              bind:value={draftPrefix}
              oninput={onPrefixInput}
              onblur={commitPrefix}
              onkeydown={(e) => {
                if (e.key === 'Enter') {
                  e.preventDefault();
                  commitPrefix();
                }
              }}
            />
          </div>
          {#if prefixError}
            <p class="ink-tpl-err">{prefixError}</p>
          {/if}
        {/if}

        <button
          type="button"
          class="ink-custom-toggle ink-focus"
          aria-expanded={customOpen}
          onclick={() => (customOpen = !customOpen)}
        >
          <span>{t('page.storage.nameCustomToggle')}</span>
          <span class="ink-custom-chevron" class:is-open={customOpen} aria-hidden="true">
            <Icon name="chevron-down" size={13} />
          </span>
        </button>

        {#if customOpen}
          <input
            type="text"
            class="ink-input ink-tpl-input ink-focus"
            data-template-input="true"
            aria-label={t('page.capture.templateAria')}
            aria-invalid={Boolean(templateError)}
            disabled={readonly}
            bind:value={draftTemplate}
            onblur={commitTemplate}
            onkeydown={(e) => {
              if (e.key === 'Enter') {
                e.preventDefault();
                commitTemplate();
              }
            }}
          />
          <div class="ink-token-row">
            {#each tokenChips as chip (chip.token)}
              <button
                type="button"
                class="ink-token-chip ink-focus"
                title={chip.token}
                disabled={readonly}
                onclick={() => appendToken(chip.token)}
              >
                {chip.label}
              </button>
            {/each}
          </div>
          {#if templateError}
            <p class="ink-tpl-err">{templateError}</p>
          {:else}
            <p class="ink-tpl-preview">
              <Icon name="arrow-right" size={12} />
              <span class="ink-mono">{previewName}</span>
            </p>
          {/if}
        {/if}
      </div>
    </Row>
  </Group>

  <SectionLabel icon="file-image" title={t('page.storage.section.format')} />
  <Group>
    <Row
      settingId="output.format"
      label={t('page.capture.format')}
      sub={t('page.capture.formatSub')}
      stackOnNarrow={true}
    >
      <Segmented
        label={t('page.capture.formatAria')}
        value={format}
        disabled={readonly}
        options={[
          { value: 'png', label: t('page.capture.format.png') },
          { value: 'jpg', label: t('page.capture.format.jpg') },
          { value: 'webp', label: t('page.capture.format.webp') },
        ]}
        onChange={(v) => setSetting('output.format', String(v))}
      />
    </Row>

    <Row
      settingId="output.quality"
      label={t('page.capture.quality')}
      sub={isPng ? t('page.capture.qualityPngNote') : t('page.capture.qualitySub')}
      off={isPng}
      stackOnNarrow={true}
    >
      <Segmented
        label={t('page.capture.qualityAria')}
        value={quality}
        disabled={readonly || isPng}
        options={[
          { value: 'sharp', label: t('page.capture.quality.sharp') },
          { value: 'balanced', label: t('page.capture.quality.balanced') },
          { value: 'compact', label: t('page.capture.quality.compact') },
        ]}
        onChange={(v) => setSetting('output.quality', String(v))}
      />
    </Row>

    <Row
      settingId="output.scaleMode"
      label={t('page.capture.scaleMode')}
      sub={t('page.capture.scaleModeSub')}
      stackOnNarrow={true}
    >
      <Segmented
        label={t('page.capture.scaleModeAria')}
        value={scaleMode}
        wrap={true}
        disabled={readonly}
        options={[
          { value: 'native', label: t('page.capture.scaleMode.native') },
          { value: 'logical1x', label: t('page.capture.scaleMode.logical1x') },
          { value: 'half', label: t('capture.saveOpts.scale.half') },
          { value: 'max1920', label: t('capture.saveOpts.scale.max1920') },
        ]}
        onChange={(v) => setSetting('output.scaleMode', String(v))}
      />
    </Row>
  </Group>

  <SectionLabel icon="history" title={t('page.storage.section.history')} />
  <Group>
    <Row
      settingId="capture.historyMax"
      label={t('page.storage.historyMax')}
      sub={historyMax === 0 ? t('page.storage.historySubZero') : t('page.storage.historySubActive', { count: historyCount, max: historyMax })}
      badge={historyMax > 0 ? `${historyCount}/${historyMax}` : ''}
      stackOnNarrow={true}
    >
      <div class="ink-row-inline">
        <Segmented
          label={t('page.storage.historyMaxAria')}
          value={historyMax}
          disabled={readonly}
          options={[
            { value: 0, label: t('page.storage.historyMax.0') },
            { value: 10, label: t('page.storage.historyMax.10') },
            { value: 20, label: t('page.storage.historyMax.20') },
            { value: 50, label: t('page.storage.historyMax.50') },
          ]}
          onChange={(v) => setSetting('capture.historyMax', Number(v))}
        />
        <button
          type="button"
          class="ink-btn ink-focus"
          disabled={readonly || historyCount === 0}
          onclick={() => fireAndLog(client, 'storage.historyClear', () => client.run('capture.history.clear'))}
        >
          {t('page.capture.historyClear')}
        </button>
      </div>
    </Row>
  </Group>
    </div>
  </div>
</div>

<style>
  .ink-row-inline {
    display: inline-flex;
    align-items: center;
    gap: 8px;
    flex-wrap: wrap;
    justify-content: flex-end;
  }

  .ink-tpl-col {
    display: flex;
    flex-direction: column;
    align-items: flex-end;
    gap: 6px;
    max-width: 100%;
  }

  .ink-prefix-row {
    display: inline-flex;
    align-items: center;
    gap: 8px;
    max-width: 100%;
  }

  .ink-prefix-label {
    font-size: var(--ink-fs-xs);
    color: var(--ink-sub);
    white-space: nowrap;
  }

  .ink-prefix-input {
    width: min(210px, 100%);
    font-size: var(--ink-fs-sm);
  }

  .ink-custom-toggle {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    border: 0;
    background: transparent;
    padding: 2px 4px;
    font-size: var(--ink-fs-xs);
    color: var(--ink-sub);
    cursor: pointer;
    border-radius: 4px;
  }

  .ink-custom-chevron {
    display: inline-flex;
    align-items: center;
    transition: transform var(--ink-t-fast) var(--ink-ease);
  }

  .ink-custom-chevron.is-open {
    transform: rotate(180deg);
  }

  .ink-custom-toggle:hover {
    color: var(--ink-text);
  }

  .ink-tpl-input {
    width: min(308px, 100%);
    font-family: var(--ink-font-mono);
    font-size: var(--ink-fs-sm);
  }

  .ink-token-row {
    display: flex;
    flex-wrap: wrap;
    gap: 4px;
    justify-content: flex-end;
    max-width: min(308px, 100%);
  }

  .ink-token-chip {
    border: 1px solid var(--ink-line);
    border-radius: 6px;
    background: var(--ink-surface);
    color: var(--ink-text-2);
    padding: 2px 7px;
    font-size: 11px;
    cursor: pointer;
    transition: background var(--ink-t-fast) var(--ink-ease), border-color var(--ink-t-fast) var(--ink-ease);
  }

  .ink-token-chip:hover:not(:disabled) {
    background: var(--ink-accent-soft);
    border-color: var(--ink-accent);
    color: var(--ink-accent-text);
  }

  .ink-tpl-preview {
    margin: 0;
    font-family: var(--ink-font-mono);
    font-size: var(--ink-fs-xs);
    color: var(--ink-accent-text);
    word-break: break-all;
    text-align: right;
  }

  .ink-tpl-err {
    margin: 0;
    font-size: var(--ink-fs-xs);
    color: var(--ink-danger);
    text-align: right;
  }
</style>
