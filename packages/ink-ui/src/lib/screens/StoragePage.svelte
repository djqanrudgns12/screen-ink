<script>
  import Group from '../components/Group.svelte';
  import Row from '../components/Row.svelte';
  import SectionLabel from '../components/SectionLabel.svelte';
  import Segmented from '../components/Segmented.svelte';
  import Switch from '../components/Switch.svelte';
  import { t, locale } from '../i18n/index.svelte.js';
  import {
    renderFilenamePreview,
    shortenPath,
    validateFilenameTemplate,
  } from '../models/template.js';

  /**
   * 파일·저장 설정 페이지 (v5 — 저장 폴더·토큰 칩·화질/포맷·최근 기록 보관 개수 승격).
   * @type {{ client: any }}
   */
  let { client } = $props();

  const TEMPLATE_TOKENS = ['{yyyy}', '{MM}', '{dd}', '{HH}', '{mm}', '{ss}', '{n}'];

  let settings = $state(/** @type {Record<string, any>} */ ({}));
  let historyCount = $state(0);
  let readonly = $state(false);
  let draftTemplate = $state('');
  let templateSynced = $state(false);

  $effect(() => {
    const c = client;
    let alive = true;
    c.getState().then((s) => {
      if (!alive) return;
      settings = s.settings ?? {};
      historyCount = Number(s.historyCount ?? 0);
      readonly = Boolean(s.readonly);
      if (!templateSynced) {
        draftTemplate = String(settings['output.template'] ?? 'Shookshok_{yyyy}{MM}{dd}_{HH}{mm}{ss}');
        templateSynced = true;
      }
    });
    const unsub = c.subscribe((e) => {
      if (!alive) return;
      if (e.type === 'state' && e.state) {
        settings = e.state.settings ?? settings;
        historyCount = Number(e.state.historyCount ?? historyCount);
        readonly = Boolean(e.state.readonly);
        const remote = e.state.settings?.['output.template'];
        if (typeof remote === 'string' && remote !== draftTemplate && document.activeElement?.getAttribute('data-template-input') !== 'true') {
          draftTemplate = remote;
        }
      }
    });
    return () => {
      alive = false;
      unsub?.();
    };
  });

  function setSetting(path, value) {
    if (readonly) return;
    settings = { ...settings, [path]: value };
    client.updateSetting(path, value);
  }

  let folder = $derived(String(settings['output.folder'] ?? ''));
  let dateSubfolder = $derived(Boolean(settings['output.dateSubfolder'] ?? false));
  let format = $derived(String(settings['output.format'] ?? 'png'));
  let quality = $derived(String(settings['output.quality'] ?? 'balanced'));
  let scaleMode = $derived(String(settings['output.scaleMode'] ?? 'native'));
  let historyMax = $derived(Number(settings['capture.historyMax'] ?? 20));

  let templateError = $derived(validateFilenameTemplate(draftTemplate, locale.lang));
  let previewName = $derived(renderFilenamePreview(draftTemplate, undefined, 1, format));
  let isPng = $derived(format === 'png');

  function commitTemplate() {
    if (readonly || templateError) return;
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
  <header class="ink-page-head" data-tauri-drag-region>
    <h1 class="ink-page-title" data-tauri-drag-region>{t('page.storage.title')}</h1>
  </header>

  <div class="ink-page-body ink-scroll">
    <div class="ink-page-inner">
  <SectionLabel title={t('page.storage.section.folder')} />
  <Group>
    <Row
      settingId="output.folder"
      label={t('page.capture.folder')}
      sub={shortenPath(folder)}
      subMono={true}
      stackOnNarrow={true}
    >
      <div class="ink-row-inline">
        <button
          type="button"
          class="ink-btn ink-focus"
          aria-label={t('page.capture.folderOpenAria')}
          onclick={() => client.run('folder.open')}
        >
          {t('general.data.openBtn')}
        </button>
        <button
          type="button"
          class="ink-btn ink-focus"
          disabled={readonly}
          onclick={() => client.run('folder.pick')}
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
      sub={t('page.storage.tokensQuickAdd')}
      stackOnNarrow={true}
    >
      <div class="ink-tpl-col">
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
          {#each TEMPLATE_TOKENS as tok (tok)}
            <button
              type="button"
              class="ink-token-chip ink-focus"
              disabled={readonly}
              onclick={() => appendToken(tok)}
            >
              {tok}
            </button>
          {/each}
        </div>
        {#if templateError}
          <p class="ink-tpl-err">{templateError}</p>
        {:else}
          <p class="ink-tpl-preview">→ {previewName}</p>
        {/if}
      </div>
    </Row>
  </Group>

  <SectionLabel title={t('page.storage.section.format')} />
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
        options={[
          { value: 'native', label: t('page.capture.scaleMode.native') },
          { value: 'logical1x', label: t('page.capture.scaleMode.logical1x') },
        ]}
        onChange={(v) => setSetting('output.scaleMode', String(v))}
      />
    </Row>
  </Group>

  <SectionLabel title={t('page.storage.section.history')} />
  <Group>
    <Row
      settingId="capture.historyMax"
      label={t('page.storage.historyMax')}
      sub={historyMax === 0 ? t('page.storage.historySubZero') : t('page.capture.historySub', { n: historyMax })}
      subMono={historyMax > 0}
      stackOnNarrow={true}
    >
      <div class="ink-row-inline">
        <Segmented
          label={t('page.storage.historyMaxAria')}
          value={historyMax}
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
          disabled={readonly || (historyMax === 0 && historyCount === 0)}
          onclick={() => client.run('capture.history.clear')}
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
    font-family: var(--ink-font-mono);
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
