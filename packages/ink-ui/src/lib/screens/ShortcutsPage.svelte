<script>
  import { untrack } from 'svelte';
  import { isF1SharedDrawSlot, slotLabel } from '../models/shortcutLabels.js';
  import { Tabs } from 'bits-ui';
  import { SHORTCUT_GROUPS } from '@screen-ink/client';
  import Banner from '../components/Banner.svelte';
  import Group from '../components/Group.svelte';
  import PageHeader from '../components/PageHeader.svelte';
  import Row from '../components/Row.svelte';
  import Keycap from '../components/Keycap.svelte';
  import ShortcutPresetPicker from '../components/ShortcutPresetPicker.svelte';
  import FKeyVerifyCard from '../components/FKeyVerifyCard.svelte';
  import Icon from '../icons/Icon.svelte';
  import { eventToCombo, isClearOnly, isEscapeOnly } from '../models/keyCombo.js';
  import { getFKeyGuidance } from '../models/fkeyVerify.js';
  import { formatConflictBanner, getShortcutRowDisplay } from '../models/shortcutDisplay.js';
  import { locale, syncLang, t } from '../i18n/index.svelte.js';
  import { fireAndLog, formatErrorMessage, logUiError, safeCall } from '../models/safeCall.js';
  import { exportShortcutSheetPdf } from '../pdf/download.js';

  const GROUP_I18N_KEYS = {
    capture: 'shortcuts.group.capture',
    tools: 'shortcuts.group.tools',
    quick: 'shortcuts.group.quick',
    'capture-mode': 'shortcuts.group.captureMode',
    'draw-mode': 'shortcuts.group.drawMode',
    'zoom-mode': 'shortcuts.group.zoomMode',
  };

  const GROUP_ICONS = {
    capture: 'camera',
    tools: 'pencil',
    quick: 'zap',
    'capture-mode': 'crop',
    'draw-mode': 'pen-tool',
    'zoom-mode': 'zoom-in',
  };


  /**
   * S02 설정 · 단축키 화면(F04).
   * @type {{
   *   client: import('@screen-ink/client').InkClient,
   *   onRecordingChange?: (recording: boolean) => void,
   *   onTestingChange?: (testing: boolean) => void,
   * }}
   */
  let { client, onRecordingChange = undefined, onTestingChange = undefined } = $props();

  let state = $state.raw(null);
  let scopeTab = $state('global');
  let collapsedGroups = $state(/** @type {Record<string, boolean>} */ ({}));
  let recordingId = $state(null);
  let testingFkey = $state(false);
  let fkeyCancelNonce = $state(0);
  let fkeyDismissed = $state(false);
  let fkeyCardSession = $state(false);
  let lastFingerprint = $state('');
  let shakingId = $state(null);
  let feedbackById = $state({});
  let actionError = $state('');
  let exportingPdf = $state(false);
  let committing = false;
  let scrolled = $state(false);

  $effect(() => {
    let alive = true;
    client
      .getState()
      .then((s) => {
        if (!alive) return;
        state = s;
        syncLang(s);
      })
      .catch((err) => logUiError(client, 'shortcuts.getState', err));
    const off = client.subscribe((e) => {
      if (e.type === 'state') {
        state = e.state;
        syncLang(e.state);
      }
    });
    return () => {
      alive = false;
      off();
    };
  });

  $effect(() => {
    const fp = state?.keyboard?.fingerprint ?? '';
    untrack(() => {
      if (fp && fp !== lastFingerprint) {
        if (lastFingerprint) {
          fkeyDismissed = false;
          fkeyCardSession = false;
        }
        lastFingerprint = fp;
      }
    });
  });

  $effect(() => {
    if (readonly) {
      untrack(() => {
        if (recordingId !== null) recordingId = null;
      });
    }
  });

  $effect(() => {
    onRecordingChange?.(recordingId !== null);
  });

  $effect(() => {
    onTestingChange?.(testingFkey);
  });

  function refreshKeyboardEnv() {
    fireAndLog(client, 'shortcuts.permRefresh', () => client?.run?.('perm.refresh'));
  }

  function handleWindowVisibilityChange() {
    if (typeof document !== 'undefined' && document.visibilityState === 'visible') {
      refreshKeyboardEnv();
    }
  }

  let platform = $state('windows');
  let readonly = $derived(Boolean(state?.readonly));
  let shortcuts = $derived(state?.shortcuts ?? []);
  let fkeyGuidance = $derived(getFKeyGuidance(state?.keyboard, platform, shortcuts));
  let showFkeyCard = $derived(
    scopeTab === 'global' && !fkeyDismissed && (fkeyGuidance.shouldPrompt || testingFkey || fkeyCardSession),
  );
  let globalRows = $derived(shortcuts.filter((s) => s.scope === 'global'));
  let inAppRows = $derived(shortcuts.filter((s) => s.scope !== 'global'));
  let visibleGroups = $derived(
    SHORTCUT_GROUPS.filter((g) => (scopeTab === 'global' ? g.scope === 'global' : g.scope !== 'global')),
  );
  let conflicts = $derived(state?.conflicts ?? { count: 0, app: undefined, combos: [] });
  let conflictHeadline = $derived.by(() => {
    const raw = formatConflictBanner(conflicts, platform, locale.lang);
    if (!raw) return null;
    if (!conflicts.app) {
      return { lead: '', message: t('shortcuts.conflict.generic', { n: conflicts.count }) };
    }
    return raw;
  });
  let bannerApp = $derived(scopeTab === 'global' && conflicts.count > 0 ? conflicts.app || '' : '');

  function rowsForGroup(groupId) {
    return shortcuts.filter((s) => s.group === groupId);
  }

  function groupTitle(group) {
    const key = GROUP_I18N_KEYS[group.id];
    return key ? t(key) : group.title;
  }

  function toggleGroup(groupId) {
    collapsedGroups = {
      ...collapsedGroups,
      [groupId]: !collapsedGroups[groupId],
    };
  }

  function rowLabel(row) {
    return slotLabel(row, t);
  }

  async function handleExportPdf() {
    if (exportingPdf) return;
    actionError = '';
    exportingPdf = true;
    try {
      await exportShortcutSheetPdf(client, {
        shortcuts,
        lang: locale.lang,
        os: platform,
        version: state?.version,
        fkeyStandardConfirmed: state?.keyboard?.fkeyStatus === 'standardConfirmed',
      });
    } catch (err) {
      logUiError(client, 'shortcuts.exportPdf', err);
      actionError = formatErrorMessage(err, t('file.pdf.failed'));
    } finally {
      exportingPdf = false;
    }
  }

  function startRecording(id) {
    if (readonly) return;
    fkeyCancelNonce += 1;
    if (recordingId === id) {
      recordingId = null;
      return;
    }
    recordingId = id;
    const next = { ...feedbackById };
    delete next[id];
    feedbackById = next;
  }

  function triggerShake(id) {
    shakingId = id;
    setTimeout(() => {
      if (shakingId === id) shakingId = null;
    }, 220);
  }

  async function commitCombo(id, combo) {
    if (readonly || committing) return;
    committing = true;
    actionError = '';
    try {
      const res = await client.setShortcut(id, combo);
      if (res?.ok) {
        recordingId = null;
        const next = { ...feedbackById };
        delete next[id];
        feedbackById = next;
      } else {
        feedbackById = {
          ...feedbackById,
          [id]: {
            error: res?.reason || t('shortcuts.error.cannotRegister'),
            suggestions: res?.suggestions || [],
          },
        };
        triggerShake(id);
      }
    } catch (err) {
      recordingId = null;
      logUiError(client, 'shortcuts.setShortcut', err);
      feedbackById = {
        ...feedbackById,
        [id]: {
          error: formatErrorMessage(err, t('error.ui.requestFailed')),
          suggestions: [],
        },
      };
      triggerShake(id);
    } finally {
      committing = false;
    }
  }

  function handleWindowKeydown(e) {
    if (!recordingId) return;
    e.preventDefault();
    e.stopPropagation();

    if (isEscapeOnly(e)) {
      recordingId = null;
      return;
    }

    if (isClearOnly(e)) {
      void commitCombo(recordingId, '');
      return;
    }

    const combo = eventToCombo(e, platform);
    if (!combo) return;
    void commitCombo(recordingId, combo);
  }

  function focusFirstConflict() {
    if (readonly) return;
    scopeTab = 'global';
    const first = globalRows.find((r) => r.status === 'conflict');
    if (first) startRecording(first.id);
  }

  async function resetGroup(groupId) {
    if (readonly) return;
    recordingId = null;
    actionError = '';
    feedbackById = {};
    await safeCall(client, 'shortcuts.resetGroup', () => client.resetShortcutGroup(groupId), {
      fallbackMessage: t('error.ui.requestFailed'),
      onError: (_err, msg) => {
        actionError = msg;
      },
    });
  }
</script>

<svelte:window
  onkeydown={handleWindowKeydown}
  onfocus={refreshKeyboardEnv}
  onvisibilitychange={handleWindowVisibilityChange}
/>

<div class="ink-page">
  <Tabs.Root
    value={scopeTab}
    class="ink-shortcuts-tabs-root"
    onValueChange={(v) => {
      scopeTab = v;
      recordingId = null;
      fkeyCancelNonce += 1;
    }}
  >
    <PageHeader
      icon="shortcuts"
      title={t('shortcuts.title')}
      subtitle={t('shortcuts.subtitle')}
      {scrolled}
    >
      {#snippet actions()}
        <button
          type="button"
          class="ink-btn ink-focus"
          disabled={exportingPdf}
          onclick={handleExportPdf}
        >
          <Icon name="save" size={14} />
          <span>{exportingPdf ? t('pdf.action.generating') : t('pdf.action.download')}</span>
        </button>
      {/snippet}
      {#snippet footer()}
        <Tabs.List aria-label={t('shortcuts.scope.aria')} class="ink-scope-tabs">
          <Tabs.Trigger value="global" class="ink-scope-tab ink-focus">
            <span>{t('shortcuts.scope.global')}</span>
            <span class="ink-scope-count ink-mono">{globalRows.length}</span>
          </Tabs.Trigger>
          <Tabs.Trigger value="inapp" class="ink-scope-tab ink-focus">
            <span>{t('shortcuts.scope.inapp')}</span>
            <span class="ink-scope-count ink-mono">{inAppRows.length}</span>
          </Tabs.Trigger>
        </Tabs.List>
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
    {#if scopeTab === 'global' && conflictHeadline}
      <Banner
        kind="conflict"
        lead={conflictHeadline.lead}
        message={conflictHeadline.message}
        primaryLabel={conflicts.app ? t('shortcuts.conflict.howto') : readonly ? '' : t('shortcuts.conflict.change')}
        onPrimary={conflicts.app
          ? () => fireAndLog(client, 'shortcuts.conflictHowto', () => client.run('snipaste.howto'))
          : readonly
            ? undefined
            : focusFirstConflict}
        secondaryLabel={conflicts.app && !readonly ? t('shortcuts.conflict.change') : ''}
        onSecondary={conflicts.app && !readonly ? focusFirstConflict : undefined}
      />
    {/if}

    {#if showFkeyCard}
      <FKeyVerifyCard
        {client}
        keyboard={state?.keyboard}
        {shortcuts}
        {platform}
        {readonly}
        dismissible={true}
        delegateCapture={Boolean(onTestingChange)}
        cancelNonce={fkeyCancelNonce}
        onDismiss={() => {
          fkeyDismissed = true;
          fkeyCardSession = false;
        }}
        onTestingChange={(v) => {
          testingFkey = v;
          if (v) {
            recordingId = null;
            fkeyCardSession = true;
          }
        }}
        onPresetApplied={() => {
          fkeyCardSession = true;
        }}
      />
    {/if}

    {#if scopeTab === 'global'}
      <ShortcutPresetPicker {client} {shortcuts} {platform} {readonly} slotLabel={rowLabel} />
    {/if}

    {#each visibleGroups as group (group.id)}
      {@const items = rowsForGroup(group.id)}
      {@const collapsed = Boolean(collapsedGroups[group.id])}
      {#if items.length > 0}
        <section class="ink-section">
          <div class="ink-shortcut-group-head">
            <button
              type="button"
              class="ink-group-collapse-btn ink-focus"
              aria-expanded={!collapsed}
              aria-label={t('page.shortcuts.collapseGroupAria', { name: groupTitle(group) })}
              onclick={() => toggleGroup(group.id)}
            >
              <span class="ink-group-chevron" class:is-collapsed={collapsed} aria-hidden="true">
                <Icon name="chevron-down" size={14} />
              </span>
              <span class="ink-group-icon" aria-hidden="true">
                <Icon name={GROUP_ICONS[group.id] ?? 'sliders-horizontal'} size={14} />
              </span>
              <span class="ink-group-name">{groupTitle(group)}</span>
              <span class="ink-group-count ink-mono">{items.length}</span>
            </button>
            <button
              type="button"
              class="ink-group-reset-btn ink-focus"
              disabled={readonly}
              onclick={() => resetGroup(group.id)}
            >
              {t('shortcuts.action.resetGroup')}
            </button>
          </div>
          {#if !collapsed}
            <Group>
              {#each items as row (row.id)}
                {@const isRec = recordingId === row.id}
                {@const disp = getShortcutRowDisplay(row, {
                  isRecording: isRec,
                  feedback: feedbackById[row.id],
                  bannerApp,
                })}
                <Row
                  settingId={`shortcut:${row.id}`}
                  label={rowLabel(row)}
                  compact={true}
                  later={Boolean(row.later)}
                  recording={isRec}
                  shaking={shakingId === row.id}
                  clickable={!readonly}
                  status={disp.dotStatus}
                  sub={isRec ? t('shortcuts.recording.hint') : disp.sub}
                  hoverSub={disp.hoverSub}
                  note={disp.note || (isF1SharedDrawSlot(row.id) ? t('shortcuts.sharedF1Draw') : undefined)}
                  error={disp.error}
                  warning={disp.warning}
                  suggestions={readonly ? [] : disp.suggestions}
                  onSelectSuggestion={readonly ? undefined : (combo) => commitCombo(row.id, combo)}
                  onclick={readonly ? undefined : () => startRecording(row.id)}
                >
                  {#if row.combo}
                    <Keycap
                      combo={row.combo}
                      {platform}
                      variant={isRec ? 'waiting' : 'default'}
                    />
                  {:else}
                    <span class="ink-empty-key">{isRec ? t('shortcuts.state.recording') : t('shortcuts.state.empty')}</span>
                  {/if}
                </Row>
              {/each}
            </Group>
          {/if}
        </section>
      {/if}
    {/each}
    </div>
  </div>
  </Tabs.Root>
</div>

<style>
  :global(.ink-shortcuts-tabs-root) {
    display: flex;
    flex-direction: column;
    flex: 1;
    min-height: 0;
    overflow: hidden;
  }

  .ink-shortcut-group-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    padding: 0 2px 7px;
  }

  .ink-group-collapse-btn {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    border: 0;
    background: transparent;
    padding: 2px 6px 2px 2px;
    border-radius: 6px;
    font-family: inherit;
    color: var(--ink-text-2);
    cursor: pointer;
  }

  .ink-group-collapse-btn:hover {
    background: var(--ink-hover);
    color: var(--ink-text);
  }

  .ink-group-chevron {
    display: inline-flex;
    align-items: center;
    color: var(--ink-muted);
    transition: transform var(--ink-t-fast) var(--ink-ease);
  }

  .ink-group-icon {
    display: inline-flex;
    align-items: center;
    color: var(--ink-sub);
  }

  .ink-group-chevron.is-collapsed {
    transform: rotate(-90deg);
  }

  .ink-group-name {
    font-size: var(--ink-fs-section);
    font-weight: 600;
  }

  .ink-group-count {
    font-size: 11px;
    color: var(--ink-muted);
  }

  .ink-group-reset-btn {
    border: 0;
    background: transparent;
    padding: 2px 6px;
    border-radius: 6px;
    font-family: inherit;
    font-size: var(--ink-fs-xs);
    font-weight: 500;
    color: var(--ink-accent-text);
    cursor: pointer;
  }

  .ink-group-reset-btn:hover:not(:disabled) {
    background: var(--ink-accent-soft);
  }

  .ink-group-reset-btn:disabled {
    opacity: 0.45;
    cursor: not-allowed;
  }

  :global(.ink-scope-tabs) {
    display: inline-flex;
    padding: 2px;
    gap: var(--ink-seg-gap);
    border-radius: var(--ink-r-seg);
    background: var(--ink-seg-bg);
    box-shadow: var(--ink-seg-ring);
    overflow: hidden;
  }

  :global(.ink-scope-tab) {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    height: 26px;
    padding: 0 12px;
    border: 0;
    border-radius: var(--ink-r-seg-item);
    background: transparent;
    color: var(--ink-sub);
    font-family: inherit;
    font-size: 12px;
    font-weight: 500;
    white-space: nowrap;
    cursor: pointer;
    transition:
      background-color var(--ink-t-fast) var(--ink-ease),
      color var(--ink-t-fast) var(--ink-ease),
      box-shadow var(--ink-t-fast) var(--ink-ease);
  }

  :global(.ink-scope-tab:hover:not([data-state='active'])) {
    color: var(--ink-text);
  }

  :global(.ink-scope-tab[data-state='active']) {
    background: var(--ink-seg-active-bg);
    color: var(--ink-seg-active-text);
    box-shadow: var(--ink-seg-active-shadow);
    font-weight: 600;
  }

  .ink-scope-count {
    font-size: 11px;
    color: var(--ink-sub);
  }

  :global(.ink-scope-tab[data-state='active']) .ink-scope-count {
    color: var(--ink-accent-text);
  }

  .ink-section {
    display: flex;
    flex-direction: column;
  }

  .ink-empty-key {
    font-size: 11px;
    color: var(--ink-sub);
    white-space: nowrap;
  }
</style>
