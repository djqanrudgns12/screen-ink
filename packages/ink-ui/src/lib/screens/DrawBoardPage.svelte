<script>
  import { onDestroy, tick } from 'svelte';
  import Banner from '../components/Banner.svelte';
  import Group from '../components/Group.svelte';
  import PageHeader from '../components/PageHeader.svelte';
  import Row from '../components/Row.svelte';
  import SectionLabel from '../components/SectionLabel.svelte';
  import Segmented from '../components/Segmented.svelte';
  import Switch from '../components/Switch.svelte';
  import { t, locale } from '../i18n/index.svelte.js';
  import { BOARD_THUMB_URLS } from '../ink/boardThumbs.js';
  import { LIGHT_BOARD_IDS, DARK_BOARD_IDS } from '../ink/boardTemplates.js';
  import { buildAllBoardPreviewSamples } from '../models/drawUi.js';
  import { formatComboReadable } from '../models/shortcutDisplay.js';
  import { createOptimisticSettingUpdater, logUiError } from '../models/safeCall.js';

  /**
   * 그리기·칠판 설정 페이지 (v5 — 8색 스워치 + draw.startZoom 승격 + 10종 칠판 실물 피커).
   * @type {{ client: any }}
   */
  let { client } = $props();

  const PRIMARY_COLORS = ['R', 'Y', 'G', 'O', 'B', 'L'];
  const MONO_COLORS = ['W', 'K'];
  const START_ZOOM_STEPS = [1.25, 1.5, 1.75, 2, 3, 4];

  let settings = $state(/** @type {Record<string, any>} */ ({}));
  let shortcuts = $state(/** @type {Array<{ id: string, combo?: string }>} */ ([]));
  let platform = $state('windows');
  let readonly = $state(false);
  let scrolled = $state(false);
  let actionError = $state('');

  const settingUpdater = createOptimisticSettingUpdater({
    getClient: () => client,
    labelPrefix: 'drawBoard',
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
      .catch((err) => logUiError(c, 'drawBoard.getState', err));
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

  function shortcutFor(id) {
    return shortcuts.find((s) => s.id === id)?.combo || '';
  }

  let drawColor = $derived(String(settings['draw.color'] ?? 'R'));
  let drawWidth = $derived(Number(settings['draw.width'] ?? 4));
  let smoothing = $derived(String(settings['draw.smoothing'] ?? 'light'));
  let straighten = $derived(Boolean(settings['draw.straighten'] ?? true));
  let shapeOnHold = $derived(Boolean(settings['draw.shapeOnHold'] ?? true));
  let shapeApply = $derived(String(settings['draw.shapeApply'] ?? 'suggest'));
  let startZoom = $derived(Number(settings['draw.startZoom'] ?? 1.75));
  let keepOnExit = $derived(Boolean(settings['draw.keep'] ?? true));
  let escAction = $derived(String(settings['draw.esc'] ?? 'step'));
  let rightClickPan = $derived(Boolean(settings['draw.rightClickPan'] ?? true));
  let defaultTemplate = $derived(String(settings['board.defaultTemplate'] ?? 'white-dot'));
  let autoInkColor = $derived(Boolean(settings['board.autoInkColor'] ?? true));

  let drawKey = $derived(formatComboReadable(shortcutFor('draw'), platform));
  let boardKey = $derived(formatComboReadable(shortcutFor('board'), platform));
  let undoKey = $derived(formatComboReadable(shortcutFor('d-undo') || 'Z', platform) || 'Z');
  let rawRestoreKey = $derived(shortcutFor('restore'));
  let restoreKey = $derived(rawRestoreKey ? formatComboReadable(rawRestoreKey, platform) : '');
  let pickerKey = $derived(formatComboReadable(shortcutFor('d-board-picker') || 'B', platform) || 'B');

  let boardSamples = $derived(
    buildAllBoardPreviewSamples({
      penColor: drawColor,
      penWidth: drawWidth,
      lang: locale.lang,
      autoInkColor,
    }),
  );
  let boardSampleById = $derived(Object.fromEntries(boardSamples.map((s) => [s.id, s])));
</script>

<div class="ink-page">
  <PageHeader
    icon="draw"
    title={t('page.draw.boardTitle')}
    subtitle={t('page.draw.boardSubtitle')}
    keys={[drawKey, boardKey].filter(Boolean)}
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
  <SectionLabel icon="pen-tool" title={t('page.draw.section.pen')} />
  <Group>
    <Row settingId="draw.color" label={t('page.draw.color')} stackOnNarrow={true}>
      <div class="ink-color-group" role="radiogroup" aria-label={t('page.draw.colorAria')}>
        {#each PRIMARY_COLORS as code (code)}
          <button
            type="button"
            class="ink-swatch ink-focus"
            class:is-selected={drawColor === code}
            class:is-light-fg={code === 'R' || code === 'G' || code === 'B'}
            style:--sw-bg="var(--ink-pen-{code})"
            role="radio"
            aria-checked={drawColor === code}
            aria-label={t('page.draw.colorItemAria', { color: t(`capture.color.${code}`), key: code })}
            disabled={readonly}
            onclick={() => setSetting('draw.color', code)}
          >
            <span>{code}</span>
          </button>
        {/each}
        <span class="ink-swatch-sep" aria-hidden="true"></span>
        {#each MONO_COLORS as code (code)}
          <button
            type="button"
            class="ink-swatch ink-focus"
            class:is-selected={drawColor === code}
            class:is-light-fg={code === 'K'}
            style:--sw-bg="var(--ink-pen-{code})"
            role="radio"
            aria-checked={drawColor === code}
            aria-label={t('page.draw.colorItemAria', { color: t(`capture.color.${code}`), key: code })}
            disabled={readonly}
            onclick={() => setSetting('draw.color', code)}
          >
            <span>{code}</span>
          </button>
        {/each}
      </div>
    </Row>

    <Row settingId="draw.width" label={t('page.draw.width')} sub={t('page.draw.widthSub')} stackOnNarrow={true}>
      <div class="ink-range-wrap">
        <input
          type="range"
          min="1"
          max="30"
          step="1"
          class="ink-range ink-focus"
          aria-label={t('page.draw.widthAria')}
          disabled={readonly}
          value={drawWidth}
          oninput={(e) => setSetting('draw.width', Number(e.currentTarget.value))}
        />
        <span class="ink-range-val">{drawWidth}px</span>
      </div>
    </Row>
  </Group>

  <SectionLabel icon="sliders-horizontal" title={t('page.draw.section.draw')} />
  <Group>
    <Row settingId="draw.smoothing" label={t('page.draw.smoothing')}>
      <Segmented
        label={t('page.draw.smoothing')}
        value={smoothing}
        disabled={readonly}
        options={[
          { value: 'off', label: t('page.draw.smoothing.off') },
          { value: 'light', label: t('page.draw.smoothing.light') },
          { value: 'strong', label: t('page.draw.smoothing.strong') },
        ]}
        onChange={(v) => setSetting('draw.smoothing', String(v))}
      />
    </Row>

    <Row settingId="draw.straighten" label={t('page.draw.straighten')}>
      <Switch
        checked={straighten}
        label={t('page.draw.straighten')}
        disabled={readonly}
        onCheckedChange={(v) => setSetting('draw.straighten', v)}
      />
    </Row>

    <Row
      settingId="draw.shapeOnHold"
      label={t('page.draw.shapeOnHold')}
      sub={shapeApply === 'auto' ? t('page.draw.shapeOnHoldSubAuto', { undo: undoKey }) : t('page.draw.shapeOnHoldSubSuggest')}
    >
      <Switch
        checked={shapeOnHold}
        label={t('page.draw.shapeOnHold')}
        disabled={readonly}
        onCheckedChange={(v) => setSetting('draw.shapeOnHold', v)}
      />
    </Row>

    {#if shapeOnHold}
      <Row settingId="draw.shapeApply" label={t('page.draw.shapeApply')} subItem={true}>
        <Segmented
          label={t('page.draw.shapeApply')}
          value={shapeApply}
          disabled={readonly}
          options={[
            { value: 'suggest', label: t('page.draw.shapeApply.suggest') },
            { value: 'auto', label: t('page.draw.shapeApply.auto') },
          ]}
          onChange={(v) => setSetting('draw.shapeApply', String(v))}
        />
      </Row>
    {/if}

    <Row settingId="draw.startZoom" label={t('page.draw.startZoom')} sub={t('page.draw.startZoomSub')} stackOnNarrow={true}>
      <Segmented
        label={t('page.draw.startZoomAria')}
        value={startZoom}
        disabled={readonly}
        options={START_ZOOM_STEPS.map((z) => ({ value: z, label: `${z}×` }))}
        onChange={(v) => setSetting('draw.startZoom', Number(v))}
      />
    </Row>

    <Row
      settingId="draw.keep"
      label={t('page.draw.keep')}
      sub={restoreKey ? t('page.draw.keepSub', { key: restoreKey }) : undefined}
    >
      <Switch
        checked={keepOnExit}
        label={t('page.draw.keep')}
        disabled={readonly}
        onCheckedChange={(v) => setSetting('draw.keep', v)}
      />
    </Row>

    <Row settingId="draw.esc" label={t('page.draw.esc')}>
      <Segmented
        label={t('page.draw.escAria')}
        value={escAction}
        disabled={readonly}
        options={[
          { value: 'step', label: t('page.draw.esc.step') },
          { value: 'exit', label: t('page.draw.esc.exit') },
        ]}
        onChange={(v) => setSetting('draw.esc', String(v))}
      />
    </Row>

    <Row
      settingId="draw.rightClickPan"
      label={t('page.draw.rightClickPan')}
      sub={t('page.draw.rightClickPanSub')}
    >
      <Switch
        checked={rightClickPan}
        label={t('page.draw.rightClickPan')}
        disabled={readonly}
        onCheckedChange={(v) => setSetting('draw.rightClickPan', v)}
      />
    </Row>
  </Group>

  <SectionLabel icon="presentation" title={t('page.draw.boardSection')} />
  <Group>
    <Row
      settingId="board.defaultTemplate"
      label={t('page.draw.boardDefaultLabel')}
      sub={t('page.draw.boardDefaultDesc', { shortcut: pickerKey })}
      stackOnNarrow={true}
    >
      <span class="ink-board-selected-badge">{boardSampleById[defaultTemplate]?.label ?? defaultTemplate}</span>
    </Row>

    <div class="ink-board-picker-wrap">
      <div class="ink-board-group-head">{t('page.draw.boardLightHeading')}</div>
      <div class="ink-board-grid" role="radiogroup" aria-label={t('page.draw.boardPreviewAria')}>
        {#each LIGHT_BOARD_IDS as id (id)}
          {@const sample = boardSampleById[id]}
          <button
            type="button"
            class="ink-board-tile ink-focus"
            class:is-selected={defaultTemplate === id}
            role="radio"
            aria-checked={defaultTemplate === id}
            disabled={readonly}
            onclick={() => setSetting('board.defaultTemplate', id)}
          >
            <div class="ink-board-thumb-box" style:background={sample?.bg}>
              <img class="ink-board-thumb-img" src={BOARD_THUMB_URLS[id]} alt={sample?.label ?? id} />
              <span
                class="ink-board-ink-dot"
                style:background={sample?.strokeColor}
                aria-hidden="true"
              ></span>
            </div>
            <span class="ink-board-tile-label">{sample?.label ?? id}</span>
          </button>
        {/each}
      </div>

      <div class="ink-board-group-head is-dark">{t('page.draw.boardDarkHeading')}</div>
      <div class="ink-board-grid">
        {#each DARK_BOARD_IDS as id (id)}
          {@const sample = boardSampleById[id]}
          <button
            type="button"
            class="ink-board-tile ink-focus"
            class:is-selected={defaultTemplate === id}
            role="radio"
            aria-checked={defaultTemplate === id}
            disabled={readonly}
            onclick={() => setSetting('board.defaultTemplate', id)}
          >
            <div class="ink-board-thumb-box" style:background={sample?.bg}>
              <img class="ink-board-thumb-img" src={BOARD_THUMB_URLS[id]} alt={sample?.label ?? id} />
              <span
                class="ink-board-ink-dot"
                style:background={sample?.strokeColor}
                aria-hidden="true"
              ></span>
            </div>
            <span class="ink-board-tile-label">{sample?.label ?? id}</span>
          </button>
        {/each}
      </div>
    </div>

    <Row
      settingId="board.autoInkColor"
      label={t('page.draw.boardAutoInkLabel')}
      sub={t('page.draw.boardAutoInkDesc')}
    >
      <Switch
        checked={autoInkColor}
        label={t('page.draw.boardAutoInkLabel')}
        disabled={readonly}
        onCheckedChange={(v) => setSetting('board.autoInkColor', v)}
      />
    </Row>
  </Group>
    </div>
  </div>
</div>

<style>
  .ink-color-group {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    flex-wrap: wrap;
  }

  .ink-swatch {
    width: 28px;
    height: 28px;
    border-radius: 50%;
    border: 1.5px solid var(--ink-line-strong);
    background: var(--sw-bg);
    color: var(--ink-pen-fg-dark);
    font-family: var(--ink-font-mono);
    font-size: 11px;
    font-weight: 700;
    display: grid;
    place-items: center;
    cursor: pointer;
    padding: 0;
    transition: transform var(--ink-t-fast) var(--ink-ease), box-shadow var(--ink-t-fast) var(--ink-ease);
  }

  .ink-swatch.is-light-fg {
    color: var(--ink-pen-fg-light);
  }

  .ink-swatch:hover:not(:disabled) {
    transform: translateY(-1px);
  }

  .ink-swatch.is-selected {
    box-shadow: 0 0 0 2px var(--ink-surface), 0 0 0 4px var(--ink-text);
  }

  .ink-swatch-sep {
    width: 1px;
    height: 18px;
    background: var(--ink-line-2);
    margin: 0 2px;
  }

  .ink-range-wrap {
    display: inline-flex;
    align-items: center;
    gap: 10px;
  }

  .ink-range {
    width: 132px;
    accent-color: var(--ink-invert);
    cursor: pointer;
  }

  .ink-range-val {
    min-width: 38px;
    text-align: right;
    font-family: var(--ink-font-mono);
    font-size: var(--ink-fs-sm);
    font-variant-numeric: tabular-nums;
    color: var(--ink-text-2);
  }

  .ink-board-selected-badge {
    display: inline-flex;
    align-items: center;
    padding: 3px 9px;
    border-radius: 999px;
    background: var(--ink-chip-bg);
    border: 1px solid var(--ink-line);
    font-size: var(--ink-fs-xs);
    font-weight: 500;
    color: var(--ink-text);
  }

  .ink-board-picker-wrap {
    padding: 4px 16px 14px;
    border-bottom: 1px solid var(--ink-line);
    display: flex;
    flex-direction: column;
    gap: 8px;
  }

  .ink-board-group-head {
    font-size: var(--ink-fs-xs);
    font-weight: 600;
    color: var(--ink-muted);
    margin-top: 4px;
  }

  .ink-board-group-head.is-dark {
    margin-top: 8px;
  }

  .ink-board-grid {
    display: grid;
    grid-template-columns: repeat(5, minmax(0, 1fr));
    gap: 8px;
  }

  .ink-board-tile {
    display: flex;
    flex-direction: column;
    gap: 5px;
    padding: 5px;
    border-radius: 9px;
    border: 1px solid var(--ink-card-border);
    background: var(--ink-raised);
    color: var(--ink-text-2);
    text-align: center;
    cursor: pointer;
    transition:
      border-color var(--ink-t-fast) var(--ink-ease),
      background var(--ink-t-fast) var(--ink-ease),
      box-shadow var(--ink-t-fast) var(--ink-ease);
  }

  .ink-board-tile:hover:not(:disabled) {
    border-color: var(--ink-card-border-hover);
    background: var(--ink-hover);
  }

  .ink-board-tile.is-selected {
    border-color: var(--ink-accent);
    background: var(--ink-surface);
    color: var(--ink-text);
    box-shadow: 0 0 0 1px var(--ink-accent);
  }

  .ink-board-thumb-box {
    position: relative;
    aspect-ratio: 16 / 9;
    width: 100%;
    border-radius: 6px;
    overflow: hidden;
    border: 1px solid var(--ink-line);
  }

  .ink-board-thumb-img {
    width: 100%;
    height: 100%;
    object-fit: cover;
    display: block;
  }

  .ink-board-ink-dot {
    position: absolute;
    right: 5px;
    bottom: 5px;
    width: 9px;
    height: 9px;
    border-radius: 50%;
    border: 1px solid var(--ink-callout-border);
  }

  .ink-board-tile-label {
    font-size: 11px;
    font-weight: 500;
    line-height: 1.25;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  @container settings-win (width < 580px) {
    .ink-board-grid {
      grid-template-columns: repeat(2, minmax(0, 1fr));
    }
  }
</style>
