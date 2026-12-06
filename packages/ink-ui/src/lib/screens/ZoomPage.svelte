<script>
  import { onDestroy, tick } from 'svelte';
  import Banner from '../components/Banner.svelte';
  import Group from '../components/Group.svelte';
  import NumberStepper from '../components/NumberStepper.svelte';
  import PageHeader from '../components/PageHeader.svelte';
  import Row from '../components/Row.svelte';
  import SectionLabel from '../components/SectionLabel.svelte';
  import Switch from '../components/Switch.svelte';
  import Icon from '../icons/Icon.svelte';
  import { t } from '../i18n/index.svelte.js';
  import { formatComboReadable } from '../models/shortcutDisplay.js';
  import { parseInlineKbd } from '../models/inlineKbd.js';
  import { createOptimisticSettingUpdater, logUiError } from '../models/safeCall.js';

  /**
   * 화면 확대 설정 페이지 (v5 — 시작 배율·선명도·5종 커서 타일·원클릭 판서 요약·Windows 공유 호환).
   * @type {{ client: any, onShortcutRecordingChange?: (recording: boolean) => void }}
   */
  let { client, onShortcutRecordingChange = undefined } = $props();

  const CURSOR_STYLES = ['brackets', 'ring', 'drop', 'pill', 'pulse'];

  let settings = $state(/** @type {Record<string, any>} */ ({}));
  let shortcuts = $state(/** @type {Array<{ id: string, combo?: string }>} */ ([]));
  let platform = $state('windows');
  let readonly = $state(false);
  let scrolled = $state(false);
  let actionError = $state('');

  const settingUpdater = createOptimisticSettingUpdater({
    getClient: () => client,
    labelPrefix: 'zoom',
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
      })
      .catch((err) => logUiError(c, 'zoom.getState', err));
    const unsub = c.subscribe((e) => {
      if (!alive) return;
      if (e.type === 'state' && e.state) {
        settingUpdater.markSynced();
        settings = e.state.settings ?? settings;
        shortcuts = e.state.shortcuts ?? shortcuts;
        platform = e.state.platform ?? platform;
        readonly = Boolean(e.state.readonly);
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

  let startScale = $derived(Number(settings['zoom.startScale'] ?? 1.2));
  let crispText = $derived(Boolean(settings['zoom.crispText'] ?? true));
  let cursorStyle = $derived(String(settings['zoom.cursorStyle'] ?? 'brackets'));
  let minimap = $derived(Boolean(settings['zoom.minimap'] ?? true));
  let shareCompat = $derived(Boolean(settings['zoom.shareCompat'] ?? true));
  let rawZoomKey = $derived(shortcuts.find((s) => s.id === 'zoom')?.combo || '');
  let zoomKey = $derived(rawZoomKey ? formatComboReadable(rawZoomKey, platform) : '');
  let calloutSubParts = $derived(parseInlineKbd(t('page.zoom.calloutSub')));
</script>

<div class="ink-page">
  <PageHeader
    icon="zoom"
    title={t('page.zoom.title')}
    subtitle={t('page.zoom.subtitle')}
    {client}
    shortcutIds={['zoom']}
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
  <SectionLabel icon="zoom-in" title={t('page.zoom.section.behavior')} />
  <Group>
    <Row
      settingId="zoom.startScale"
      label={t('page.draw.zoomStartScale')}
      sub={zoomKey ? t('page.zoom.startScaleSub', { key: zoomKey }) : undefined}
      stackOnNarrow={true}
    >
      <NumberStepper
        label={t('page.zoom.startScaleAria')}
        decLabel={t('page.zoom.startScaleDec')}
        incLabel={t('page.zoom.startScaleInc')}
        value={startScale}
        min={1.1}
        max={3.0}
        step={0.1}
        suffix="×"
        disabled={readonly}
        onChange={(v) => setSetting('zoom.startScale', v)}
      />
    </Row>

    <Row
      settingId="zoom.crispText"
      label={t('page.zoom.crispText')}
      sub={t(platform === 'windows' && shareCompat ? 'page.zoom.crispTextSub.shareCompat' : crispText ? 'page.zoom.crispTextSub.crisp' : 'page.zoom.crispTextSub.standard')}
    >
      <Switch
        checked={crispText}
        label={t('page.zoom.crispText')}
        disabled={readonly}
        onCheckedChange={(v) => setSetting('zoom.crispText', v)}
      />
    </Row>
  </Group>

  <SectionLabel icon="mouse-pointer-2" title={t('page.zoom.section.cursor')} />
  <Group>
    <Row settingId="zoom.cursorStyle" label={t('page.draw.zoomCursorStyle')} stackOnNarrow={true}>
      <span class="ink-cursor-active-name">{t(`page.draw.zoomCursorStyle.${cursorStyle}`)}</span>
    </Row>

    <div
      class="ink-zoom-cursor-grid"
      role="radiogroup"
      aria-label={t('page.draw.zoomCursorPreviewAria')}
    >
      {#each CURSOR_STYLES as styleId (styleId)}
        <button
          type="button"
          class="ink-cursor-tile ink-focus"
          class:is-selected={cursorStyle === styleId}
          role="radio"
          aria-checked={cursorStyle === styleId}
          disabled={readonly}
          onclick={() => setSetting('zoom.cursorStyle', styleId)}
        >
          <div class="ink-cursor-stage" aria-hidden="true">
            <svg viewBox="0 0 64 40" class="ink-cursor-svg">
              {#if styleId === 'brackets'}
                <path d="M18 13h5M18 13v5M46 13h-5M46 13v5M18 27h5M18 27v-5M46 27h-5M46 27v-5" fill="none" stroke="var(--ink-accent)" stroke-width="2" stroke-linecap="round" />
              {:else if styleId === 'ring'}
                <circle cx="32" cy="20" r="10" fill="none" stroke="var(--ink-accent)" stroke-width="1.8" />
              {:else if styleId === 'drop'}
                <circle cx="39" cy="26" r="4" fill="var(--ink-accent)" />
              {:else if styleId === 'pill'}
                <rect x="33" y="21" width="20" height="12" rx="6" fill="var(--ink-invert)" />
                <text x="43" y="29.5" text-anchor="middle" font-size="7" font-weight="700" fill="var(--ink-on-invert)">2×+</text>
              {:else}
                <circle cx="32" cy="20" r="12" fill="none" stroke="var(--ink-accent)" stroke-width="1.4" stroke-dasharray="3 2" />
              {/if}
              <path d="M29 13l7 8.5-3.2.5 1.8 4.2-1.7.7-1.8-4.2-2.1 2.2z" fill="var(--ink-text)" />
            </svg>
          </div>
          <span class="ink-cursor-title">{t(`page.draw.zoomCursorStyle.${styleId}`)}</span>
          <span class="ink-cursor-sub">{t(`page.draw.zoomCursorStyleSub.${styleId}`)}</span>
        </button>
      {/each}
    </div>

    <Row
      settingId="zoom.minimap"
      label={t('page.draw.zoomMinimap')}
      sub={t('page.draw.zoomMinimapSub')}
    >
      <Switch
        checked={minimap}
        label={t('page.draw.zoomMinimap')}
        disabled={readonly}
        onCheckedChange={(v) => setSetting('zoom.minimap', v)}
      />
    </Row>

    <Row
      settingId="zoom.shareCompat"
      label={t('page.draw.zoomShareCompat')}
      sub={t('page.draw.zoomShareCompatSub')}
    >
      <Switch
        checked={shareCompat}
        label={t('page.draw.zoomShareCompat')}
        disabled={readonly}
        onCheckedChange={(v) => setSetting('zoom.shareCompat', v)}
      />
    </Row>
  </Group>

  <div class="ink-zoom-callout">
    <div class="ink-zoom-callout-icon" aria-hidden="true">
      <Icon name="compass" size={16} />
    </div>
    <div class="ink-zoom-callout-body">
      <div class="ink-zoom-callout-title">{t('page.zoom.calloutTitle')}</div>
      <div class="ink-zoom-callout-sub">
        {#each calloutSubParts as part, idx (idx)}
          {#if part.kind === 'kbd'}
            <kbd class="ink-inline-kbd">{part.text}</kbd>
          {:else}
            {part.text}
          {/if}
        {/each}
      </div>
    </div>
  </div>
    </div>
  </div>
</div>

<style>
  .ink-cursor-active-name {
    font-size: var(--ink-fs-xs);
    font-weight: 500;
    color: var(--ink-accent-text);
  }

  .ink-zoom-cursor-grid {
    position: relative;
    padding: 8px 16px 14px;
    display: grid;
    grid-template-columns: repeat(5, minmax(0, 1fr));
    gap: 8px;
  }

  .ink-zoom-cursor-grid::after {
    content: '';
    position: absolute;
    left: 16px;
    right: 16px;
    bottom: 0;
    height: 1px;
    background: var(--ink-row-divider);
    pointer-events: none;
  }

  .ink-cursor-tile {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 4px;
    padding: 8px 6px;
    border-radius: 9px;
    border: 1px solid var(--ink-card-border);
    background: var(--ink-raised);
    color: var(--ink-text);
    text-align: center;
    cursor: pointer;
    transition: border-color var(--ink-t-fast) var(--ink-ease), background var(--ink-t-fast) var(--ink-ease);
  }

  .ink-cursor-tile:hover:not(:disabled) {
    background: var(--ink-hover);
    border-color: var(--ink-card-border-hover);
  }

  .ink-cursor-tile.is-selected {
    border-color: var(--ink-accent);
    background: var(--ink-surface);
    box-shadow: 0 0 0 1px var(--ink-accent);
  }

  .ink-cursor-stage {
    width: 100%;
    height: 40px;
    border-radius: 6px;
    background: var(--ink-surface);
    border: 1px solid var(--ink-line);
    display: grid;
    place-items: center;
  }

  .ink-cursor-svg {
    width: 64px;
    height: 40px;
    display: block;
  }

  .ink-cursor-title {
    font-size: var(--ink-fs-xs);
    font-weight: 600;
    color: var(--ink-text);
  }

  .ink-cursor-sub {
    font-size: 11px;
    line-height: 1.3;
    color: var(--ink-muted);
  }

  .ink-zoom-callout {
    margin-top: 8px;
    display: flex;
    align-items: flex-start;
    gap: 12px;
    padding: 13px 15px;
    border-radius: var(--ink-r-card);
    border: 1px solid var(--ink-card-border);
    background: var(--ink-surface);
    box-shadow: var(--ink-group-ring);
  }

  .ink-zoom-callout-icon {
    flex: none;
    width: 32px;
    height: 32px;
    border-radius: var(--ink-r-tile);
    background: var(--ink-tile-bg);
    border: 1px solid var(--ink-tile-border);
    box-shadow: var(--ink-tile-shadow);
    color: var(--ink-tile-ink);
    display: grid;
    place-items: center;
  }

  .ink-zoom-callout-title {
    font-size: var(--ink-fs-sm);
    font-weight: 600;
    color: var(--ink-text);
  }

  .ink-zoom-callout-sub {
    margin-top: 3px;
    font-size: var(--ink-fs-xs);
    line-height: 1.5;
    color: var(--ink-sub);
  }

  @container settings-win (width < 580px) {
    .ink-zoom-cursor-grid {
      grid-template-columns: repeat(2, minmax(0, 1fr));
    }
  }
</style>
