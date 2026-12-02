<script>
  import Icon from '../icons/Icon.svelte';
  import Keycap from './Keycap.svelte';
  import { t } from '../i18n/index.svelte.js';
  import { formatErrorMessage, logUiError } from '../models/safeCall.js';
  import {
    SHORTCUT_PRESETS,
    applyPreset,
    detectActivePreset,
    previewPresetWithClient,
    undoPresetApply,
  } from '../shortcuts/presets.js';

  const SLOT_I18N_KEYS = {
    region: 'shortcuts.slot.region',
    window: 'shortcuts.slot.window',
    record: 'shortcuts.slot.record',
    draw: 'shortcuts.slot.draw',
    zoom: 'shortcuts.slot.zoom',
    board: 'shortcuts.slot.board',
    last: 'shortcuts.slot.last',
    active: 'shortcuts.slot.active',
    delay: 'shortcuts.slot.delay',
    restore: 'shortcuts.slot.restore',
    pause: 'shortcuts.slot.pause',
    pin: 'shortcuts.slot.pin',
    pinToggle: 'shortcuts.slot.pinToggle',
  };

  /**
   * 단축키 추천 묶음 선택기(R2-KEY-6):
   * [발표용 기본] · [캡처 중심] · [한 손으로(왼손)] 선택 → 바뀔 키 미리보기(겹침 표시) → [적용] → [되돌리기].
   * @type {{
   *   client: import('@screen-ink/client').InkClient,
   *   shortcuts: ReadonlyArray<{ id: string, label?: string, combo: string }>,
   *   platform?: 'windows' | 'macos',
   *   compact?: boolean,
   *   readonly?: boolean,
   *   slotLabel?: (row: { id: string, label?: string }) => string,
   * }}
   */
  let {
    client,
    shortcuts = [],
    platform = 'windows',
    compact = false,
    readonly = false,
    slotLabel = undefined,
  } = $props();

  let selectedId = $state(/** @type {string | null} */ (null));
  let previewData = $state(/** @type {Awaited<ReturnType<typeof previewPresetWithClient>> | null} */ (null));
  let loadingPreview = $state(false);
  let applying = $state(false);
  let showAllPreview = $state(false);
  let lastApplied = $state(
    /** @type {{ undoSteps: number, failedCount: number, previous: Array<{ id: string, combo: string }> } | null} */ (null),
  );
  let undoIncomplete = $state(false);
  let presetError = $state('');
  let previewSeq = 0;

  let activePresetId = $derived(detectActivePreset(shortcuts, platform));
  let previewLimit = $derived(compact ? 4 : 6);

  function resolveSlotLabel(item) {
    if (slotLabel) return slotLabel(item);
    const key = SLOT_I18N_KEYS[item.id];
    return key ? t(key) : item.label || item.id;
  }

  async function selectPreset(presetId) {
    if (applying) return;
    presetError = '';
    if (selectedId === presetId) {
      previewSeq += 1;
      selectedId = null;
      previewData = null;
      loadingPreview = false;
      showAllPreview = false;
      return;
    }
    const reqSeq = ++previewSeq;
    selectedId = presetId;
    previewData = null;
    showAllPreview = false;
    loadingPreview = true;
    try {
      const res = await previewPresetWithClient(client, presetId, shortcuts, platform);
      if (reqSeq === previewSeq && selectedId === presetId) {
        previewData = res;
      }
    } catch (err) {
      logUiError(client, 'preset.preview', err);
      if (reqSeq === previewSeq) {
        selectedId = null;
        previewData = null;
        presetError = formatErrorMessage(err, t('error.ui.requestFailed'));
      }
    } finally {
      if (reqSeq === previewSeq) loadingPreview = false;
    }
  }

  function closePreview() {
    previewSeq += 1;
    selectedId = null;
    previewData = null;
    loadingPreview = false;
    showAllPreview = false;
  }

  async function handleApply() {
    if (readonly || !selectedId || applying) return;
    const targetId = selectedId;
    applying = true;
    presetError = '';
    try {
      const res = await applyPreset(client, targetId, shortcuts, platform);
      undoIncomplete = false;
      lastApplied = { undoSteps: res.undoSteps, failedCount: res.failed.length, previous: res.previous };
      closePreview();
    } catch (err) {
      logUiError(client, 'preset.apply', err);
      presetError = formatErrorMessage(err, t('error.ui.requestFailed'));
    } finally {
      applying = false;
    }
  }

  async function handleUndo() {
    if (readonly || !lastApplied || applying) return;
    const steps = lastApplied.undoSteps;
    const prev = lastApplied.previous;
    applying = true;
    presetError = '';
    try {
      undoIncomplete = !(await undoPresetApply(client, steps, prev));
      lastApplied = null;
    } catch (err) {
      logUiError(client, 'preset.undo', err);
      undoIncomplete = true;
      presetError = formatErrorMessage(err, t('error.ui.requestFailed'));
    } finally {
      applying = false;
    }
  }
</script>

<section class="ink-presets" class:is-compact={compact} aria-label={t('page.shortcuts.preset.aria')}>
  <div class="ink-presets-head">
    <div class="ink-presets-titles">
      <span class="ink-presets-icon" aria-hidden="true">
        <Icon name="layout-grid" size={14} />
      </span>
      <span class="ink-presets-title">{t('page.shortcuts.preset.title')}</span>
      {#if !compact}
        <span class="ink-presets-sub">{t('page.shortcuts.preset.sub')}</span>
      {/if}
    </div>
  </div>

  <div class="ink-presets-grid" role="group" aria-label={t('page.shortcuts.preset.aria')}>
    {#each SHORTCUT_PRESETS as preset (preset.id)}
      {@const isCurrent = activePresetId === preset.id}
      {@const isSelected = selectedId === preset.id}
      <button
        type="button"
        class="ink-preset-card ink-focus"
        data-preset={preset.id}
        data-current={isCurrent ? 'true' : undefined}
        data-selected={isSelected ? 'true' : undefined}
        aria-pressed={isSelected}
        onclick={() => selectPreset(preset.id)}
      >
        <span class="ink-preset-top">
          <span class="ink-preset-name">{t(preset.titleKey)}</span>
          {#if isCurrent}
            <span class="ink-preset-badge" data-tone="ok">{t('page.shortcuts.preset.current')}</span>
          {:else if preset.badgeKey && !compact}
            <span class="ink-preset-badge">{t(preset.badgeKey)}</span>
          {/if}
        </span>
        {#if !compact}
          <span class="ink-preset-desc">{t(preset.descKey)}</span>
        {/if}
      </button>
    {/each}
  </div>

  {#if selectedId && (loadingPreview || previewData)}
    {@const allChanges = previewData?.changes ?? []}
    {@const visibleChanges = showAllPreview
      ? allChanges
      : allChanges.slice(0, previewLimit)}
    {@const hiddenCount = Math.max(0, allChanges.length - visibleChanges.length)}
    <div class="ink-preset-preview" role="region" aria-label={t('page.shortcuts.preset.previewTitle')}>
      <div class="ink-preset-preview-head">
        <span class="ink-preset-preview-title">
          {t('page.shortcuts.preset.previewTitle')}
          {#if !loadingPreview && allChanges.length > 0}
            <span class="ink-preset-preview-count ink-mono">({allChanges.length})</span>
          {/if}
        </span>
        {#if !loadingPreview && (previewData?.conflictCount ?? 0) > 0}
          <span class="ink-preset-conflict-pill">
            <Icon name="warning-triangle" size={12} />
            <span>{t('page.shortcuts.preset.conflictSummary', { n: previewData?.conflictCount ?? 0 })}</span>
          </span>
        {/if}
      </div>

      {#if loadingPreview}
        <p class="ink-preset-same">{t('page.shortcuts.preset.loading')}</p>
      {:else if allChanges.length === 0}
        <p class="ink-preset-same">{t('page.shortcuts.preset.sameAsCurrent')}</p>
      {:else}
        <ul class="ink-preset-diff-list">
          {#each visibleChanges as item (item.id)}
            <li class="ink-preset-diff-row" data-status={item.status}>
              <span class="ink-preset-diff-main">
                <span class="ink-preset-diff-label">{resolveSlotLabel(item)}</span>
                {#if item.status === 'conflict'}
                  <span class="ink-preset-tag" data-kind="conflict">
                    {item.owner || t('page.shortcuts.preset.conflictTag')}
                  </span>
                {:else if item.status === 'warn'}
                  <span class="ink-preset-tag" data-kind="warn">
                    {t('page.shortcuts.preset.warnTag')}
                  </span>
                {/if}
              </span>
              <span class="ink-preset-diff-keys">
                {#if item.before}
                  <Keycap combo={item.before} {platform} variant="dim" />
                {:else}
                  <span class="ink-preset-empty">{t('page.shortcuts.preset.emptyKey')}</span>
                {/if}
                <span class="ink-preset-arrow" aria-hidden="true">
                  <Icon name="arrow-right" size={12} />
                </span>
                <Keycap combo={item.after} {platform} />
              </span>
            </li>
            {#if item.reason && (item.status === 'conflict' || item.status === 'warn')}
              <li class="ink-preset-diff-reason">{item.reason}</li>
            {/if}
          {/each}
        </ul>
        {#if hiddenCount > 0}
          <button
            type="button"
            class="ink-preset-more ink-focus"
            onclick={() => (showAllPreview = true)}
          >
            {t('page.shortcuts.preset.moreCount', { n: hiddenCount })}
          </button>
        {/if}
      {/if}

      <div class="ink-preset-actions">
        <button
          type="button"
          class="ink-btn is-sm ink-focus"
          disabled={applying}
          onclick={closePreview}
        >
          {t('common.cancel')}
        </button>
        {#if !loadingPreview && allChanges.length > 0}
          <button
            type="button"
            class="ink-btn is-primary is-sm ink-focus"
            disabled={readonly || applying}
            onclick={handleApply}
          >
            {applying ? t('page.shortcuts.preset.applying') : t('page.shortcuts.preset.apply')}
          </button>
        {/if}
      </div>
    </div>
  {:else if undoIncomplete}
    <div class="ink-preset-applied" role="status">{t('page.shortcuts.preset.undoIncomplete')}</div>
  {:else if lastApplied}
    <div class="ink-preset-applied" role="status">
      <span class="ink-preset-applied-text">
        <Icon name="check-circle" size={14} />
        <span>
          {lastApplied.failedCount > 0
            ? t('page.shortcuts.preset.appliedPartial', { n: lastApplied.failedCount })
            : t('page.shortcuts.preset.applied')}
        </span>
      </span>
      {#if lastApplied.undoSteps > 0}
        <button
          type="button"
          class="ink-btn is-sm ink-focus"
          disabled={readonly || applying}
          onclick={handleUndo}
        >
          {t('page.shortcuts.preset.undo')}
        </button>
      {/if}
    </div>
  {/if}
  {#if presetError}
    <p class="ink-preset-error" role="alert">{presetError}</p>
  {/if}
</section>

<style>
  .ink-presets {
    container: ink-presets / inline-size;
    display: flex;
    flex-direction: column;
    gap: 8px;
  }

  .ink-presets-head {
    display: flex;
    align-items: baseline;
    justify-content: space-between;
    gap: 8px;
  }

  .ink-presets-titles {
    display: flex;
    align-items: center;
    gap: 7px;
    flex-wrap: wrap;
  }

  .ink-presets-icon {
    display: inline-flex;
    align-items: center;
    color: var(--ink-sub);
  }

  .ink-presets-title {
    font-size: 12px;
    font-weight: 600;
    color: var(--ink-text-2);
  }

  .ink-presets-sub {
    font-size: 11.5px;
    color: var(--ink-sub);
  }

  .ink-presets-grid {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: 8px;
  }

  .ink-preset-card {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 4px;
    padding: 9px 11px;
    border: 0;
    border-radius: var(--ink-r-group);
    background: var(--ink-group-bg);
    box-shadow: var(--ink-group-ring);
    color: var(--ink-text);
    font-family: inherit;
    text-align: left;
    cursor: pointer;
    transition: background-color 110ms ease, box-shadow 110ms ease;
  }

  .ink-presets.is-compact .ink-preset-card {
    padding: 7px 9px;
  }

  .ink-preset-card:hover {
    background: var(--ink-hover);
  }

  .ink-preset-card[data-current='true'] {
    box-shadow: inset 0 0 0 1px var(--ink-preset-current-border), var(--ink-group-ring);
  }

  .ink-preset-card[data-selected='true'] {
    background: var(--ink-rec-bg);
    box-shadow: inset 0 0 0 1.5px var(--ink-accent-icon);
  }

  .ink-preset-top {
    width: 100%;
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 6px;
  }

  .ink-preset-name {
    font-size: 12.5px;
    font-weight: 600;
    color: var(--ink-text);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .ink-presets.is-compact .ink-preset-top {
    flex-wrap: wrap;
    row-gap: 3px;
    column-gap: 5px;
  }

  .ink-presets.is-compact .ink-preset-name {
    font-size: 12px;
    white-space: normal;
    overflow: visible;
    text-overflow: clip;
    line-height: 1.25;
  }

  .ink-preset-badge {
    flex: none;
    padding: 1px 6px;
    border-radius: 999px;
    background: var(--ink-chip-bg);
    color: var(--ink-sub);
    font-size: 10.5px;
    font-weight: 600;
    white-space: nowrap;
  }

  .ink-preset-badge[data-tone='ok'] {
    background: color-mix(in srgb, var(--ink-ok) 15%, transparent);
    color: var(--ink-ok);
  }

  .ink-preset-desc {
    font-size: 11px;
    line-height: 1.35;
    color: var(--ink-sub);
  }

  .ink-preset-preview {
    padding: 10px 12px;
    border-radius: var(--ink-r-group);
    background: var(--ink-group-bg);
    box-shadow: var(--ink-group-ring);
    display: flex;
    flex-direction: column;
    gap: 8px;
  }

  .ink-preset-preview-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
  }

  .ink-preset-preview-title {
    font-size: 12px;
    font-weight: 600;
    color: var(--ink-text);
  }

  .ink-preset-preview-count {
    font-weight: 500;
    color: var(--ink-sub);
  }

  .ink-preset-conflict-pill {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    padding: 2px 7px;
    border-radius: 999px;
    background: var(--ink-attn-bg);
    color: var(--ink-accent-text);
    font-size: 11px;
    font-weight: 600;
  }

  .ink-preset-same {
    margin: 0;
    font-size: 12px;
    color: var(--ink-sub);
  }

  .ink-preset-diff-list {
    margin: 0;
    padding: 0;
    list-style: none;
    display: flex;
    flex-direction: column;
    gap: 5px;
  }

  .ink-preset-diff-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
    min-height: 24px;
    font-size: 12px;
  }

  .ink-preset-diff-main {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    min-width: 0;
  }

  .ink-preset-diff-label {
    color: var(--ink-text);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .ink-preset-tag {
    flex: none;
    padding: 1px 6px;
    border-radius: 999px;
    font-size: 10.5px;
    font-weight: 600;
    background: var(--ink-attn-bg);
    color: var(--ink-accent-text);
  }

  .ink-preset-tag[data-kind='conflict'] {
    background: color-mix(in srgb, var(--ink-danger) 14%, transparent);
    color: var(--ink-danger-text);
  }

  .ink-preset-diff-reason {
    margin: -2px 0 2px;
    font-size: 11px;
    color: var(--ink-sub);
  }

  .ink-preset-diff-keys {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    flex: none;
  }

  .ink-preset-arrow {
    font-size: 11px;
    color: var(--ink-sub);
  }

  .ink-preset-empty {
    font-size: 11px;
    color: var(--ink-sub);
  }

  .ink-preset-more {
    align-self: flex-start;
    padding: 2px 0;
    border: 0;
    background: transparent;
    color: var(--ink-accent-text);
    font-family: inherit;
    font-size: 11.5px;
    font-weight: 600;
    cursor: pointer;
  }

  .ink-preset-actions {
    display: flex;
    justify-content: flex-end;
    gap: 6px;
  }

  .ink-preset-applied {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    padding: 8px 12px;
    border-radius: var(--ink-r-group);
    background: color-mix(in srgb, var(--ink-ok) 12%, transparent);
    box-shadow: inset 0 0 0 1px color-mix(in srgb, var(--ink-ok) 32%, transparent);
  }

  .ink-preset-applied-text {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    font-size: 12px;
    font-weight: 600;
    color: var(--ink-text);
  }

  .ink-preset-applied-text :global(svg) {
    color: var(--ink-ok);
  }

  .ink-preset-error {
    margin: 0;
    padding: 7px 10px;
    border-radius: var(--ink-r-row);
    background: var(--ink-danger-soft);
    border: 1px solid var(--ink-banner-problem-border);
    color: var(--ink-danger-text);
    font-size: 12px;
  }

  @container ink-presets (max-width: 560px) {
    .ink-presets-grid {
      grid-template-columns: repeat(2, minmax(0, 1fr));
    }
  }

  @container settings-win (width < 640px) {
    .ink-presets-grid {
      grid-template-columns: minmax(0, 1fr);
    }
  }

  @container ink-presets (max-width: 440px) {
    .ink-presets-grid {
      grid-template-columns: minmax(0, 1fr);
    }

    .ink-preset-preview-head,
    .ink-preset-diff-row,
    .ink-preset-applied {
      flex-wrap: wrap;
      row-gap: 6px;
    }

    .ink-preset-diff-keys {
      margin-left: auto;
    }
  }
</style>
