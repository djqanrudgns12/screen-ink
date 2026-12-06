<script>
  import Keycap from './Keycap.svelte';
  import Icon from '../icons/Icon.svelte';
  import { t } from '../i18n/index.svelte.js';
  import { slotLabel } from '../models/shortcutLabels.js';
  import { eventToCombo, isClearOnly, isEscapeOnly } from '../models/keyCombo.js';
  import { formatComboReadable } from '../models/shortcutDisplay.js';
  import { formatErrorMessage, logUiError } from '../models/safeCall.js';

  /**
   * 기능 설정 화면 머리(제목 옆)의 "단축키" 칩 묶음.
   * 단축키 탭과 같은 상태(`client.getState`·`state` 이벤트)를 읽고 같은 `client.setShortcut`으로 바꾼다.
   * 그래서 어느 쪽에서 바꾸든 두 화면이 함께 바뀐다.
   * @type {{
   *   client: import('@screen-ink/client').InkClient,
   *   ids: string[],
   *   onRecordingChange?: (recording: boolean) => void,
   * }}
   */
  let { client, ids, onRecordingChange = undefined } = $props();

  let shortcuts = $state.raw(/** @type {Array<{ id: string, label: string, combo?: string, status?: string, reason?: string }>} */ ([]));
  let platform = $state(/** @type {'windows' | 'macos'} */ ('windows'));
  let readonly = $state(false);
  let recordingId = $state(/** @type {string | null} */ (null));
  let feedback = $state(/** @type {{ id: string, error: string, suggestions: string[] } | null} */ (null));
  let committing = false;
  /** @type {HTMLElement | undefined} */
  let rootEl = $state();

  $effect(() => {
    const c = client;
    let alive = true;
    /** @param {any} s */
    const apply = (s) => {
      shortcuts = s?.shortcuts ?? shortcuts;
      platform = s?.platform ?? platform;
      readonly = Boolean(s?.readonly);
    };
    c.getState()
      .then((s) => {
        if (alive) apply(s);
      })
      .catch((err) => logUiError(c, 'pageShortcuts.getState', err));
    const off = c.subscribe((e) => {
      if (alive && e.type === 'state' && e.state) apply(e.state);
    });
    return () => {
      alive = false;
      off?.();
    };
  });

  let slots = $derived(ids.map((id) => shortcuts.find((s) => s.id === id)).filter((s) => s !== undefined));
  let showNames = $derived(slots.length > 1);
  let popoverOpen = $derived(recordingId !== null || feedback !== null);

  // 녹화 중엔 설정 창이 전역 키를 잠시 풀어(`shortcutCapture`) 지금 누른 키가 이 칸으로 들어온다.
  $effect(() => {
    const on = recordingId !== null;
    onRecordingChange?.(on);
    return () => {
      if (on) onRecordingChange?.(false);
    };
  });

  $effect(() => {
    if (readonly && recordingId !== null) recordingId = null;
  });

  function stopRecording() {
    recordingId = null;
    feedback = null;
  }

  /** @param {string} id */
  function toggleRecording(id) {
    if (readonly) return;
    feedback = null;
    recordingId = recordingId === id ? null : id;
  }

  /**
   * @param {string} id
   * @param {string} combo
   */
  async function commit(id, combo) {
    if (readonly || committing) return;
    committing = true;
    try {
      const res = await client.setShortcut(id, combo);
      if (res?.ok) {
        stopRecording();
      } else {
        feedback = {
          id,
          error: res?.reason || t('shortcuts.error.cannotRegister'),
          suggestions: res?.suggestions || [],
        };
      }
    } catch (err) {
      recordingId = null;
      logUiError(client, 'pageShortcuts.setShortcut', err);
      feedback = { id, error: formatErrorMessage(err, t('error.ui.requestFailed')), suggestions: [] };
    } finally {
      committing = false;
    }
  }

  /** @param {KeyboardEvent} e */
  function handleWindowKeydown(e) {
    if (!recordingId) return;
    e.preventDefault();
    e.stopPropagation();

    if (isEscapeOnly(e)) {
      stopRecording();
      return;
    }
    if (isClearOnly(e)) {
      void commit(recordingId, '');
      return;
    }
    const combo = eventToCombo(e, platform);
    if (!combo) return;
    void commit(recordingId, combo);
  }

  /** @param {PointerEvent} e */
  function handleWindowPointerDown(e) {
    if (!popoverOpen) return;
    const target = /** @type {Node | null} */ (e.target);
    if (target && rootEl?.contains(target)) return;
    stopRecording();
  }

  /** @param {{ id: string, label: string }} row */
  function nameOf(row) {
    return slotLabel(row, t);
  }

  /** @param {{ id: string, label: string, combo?: string }} row */
  function chipAria(row) {
    const key = row.combo ? formatComboReadable(row.combo, platform) : t('shortcuts.state.empty');
    return t(readonly ? 'page.headerShortcut.chipAriaReadonly' : 'page.headerShortcut.chipAria', {
      name: nameOf(row),
      key,
    });
  }
</script>

<svelte:window onkeydown={handleWindowKeydown} onpointerdown={handleWindowPointerDown} onblur={stopRecording} />

{#if slots.length > 0}
  <div class="ink-page-sc" bind:this={rootEl} role="group" aria-label={t('page.headerShortcut.groupAria')}>
    <span class="ink-page-sc-label" aria-hidden="true">
      <Icon name="shortcuts" size={13} />
      <span>{t('page.headerShortcut.label')}</span>
    </span>
    {#each slots as row (row.id)}
      {@const isRec = recordingId === row.id}
      <button
        type="button"
        class="ink-page-sc-chip ink-focus"
        class:is-recording={isRec}
        class:is-attn={!isRec && row.status === 'conflict'}
        data-shortcut-id={row.id}
        disabled={readonly}
        aria-pressed={isRec}
        aria-label={chipAria(row)}
        title={readonly ? undefined : row.status === 'conflict' && row.reason ? row.reason : t('page.headerShortcut.editTip')}
        onclick={() => toggleRecording(row.id)}
      >
        {#if showNames}
          <span class="ink-page-sc-name">{nameOf(row)}</span>
        {/if}
        {#if row.combo}
          <Keycap combo={row.combo} {platform} variant={isRec ? 'waiting' : 'default'} />
        {:else}
          <span class="ink-page-sc-empty">{isRec ? t('shortcuts.state.recording') : t('shortcuts.state.empty')}</span>
        {/if}
        {#if !readonly}
          <span class="ink-page-sc-edit" aria-hidden="true"><Icon name="pencil" size={11} /></span>
        {/if}
      </button>
    {/each}

    {#if popoverOpen}
      <div class="ink-page-sc-pop" role={feedback?.error ? 'alert' : 'status'}>
        {#if feedback?.error}
          <span class="ink-page-sc-error">{feedback.error}</span>
        {/if}
        {#if recordingId !== null}
          <span class="ink-page-sc-hint">{t('shortcuts.recording.hint')}</span>
        {/if}
        {#if feedback && feedback.suggestions.length > 0 && !readonly}
          {@const target = feedback.id}
          <div class="ink-page-sc-suggest">
            <span class="ink-page-sc-suggest-label">{t('common.recommended')}</span>
            {#each feedback.suggestions as combo (combo)}
              <button
                type="button"
                class="ink-page-sc-suggest-chip ink-mono ink-focus"
                onclick={() => commit(target, combo)}
              >
                {formatComboReadable(combo, platform)}
              </button>
            {/each}
          </div>
        {/if}
      </div>
    {/if}
  </div>
{/if}

<style>
  .ink-page-sc {
    position: relative;
    display: inline-flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 6px;
    min-width: 0;
  }

  .ink-page-sc-label {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    font-size: var(--ink-fs-xs);
    font-weight: 500;
    color: var(--ink-sub);
    white-space: nowrap;
    user-select: none;
  }

  .ink-page-sc-chip {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    height: 28px;
    padding: 0 6px 0 4px;
    border: 1px solid var(--ink-line);
    border-radius: var(--ink-r-ctrl);
    background: var(--ink-surface);
    color: var(--ink-text-2);
    font-family: inherit;
    font-size: var(--ink-fs-xs);
    white-space: nowrap;
    cursor: pointer;
    transition:
      background-color var(--ink-t-fast) var(--ink-ease),
      border-color var(--ink-t-fast) var(--ink-ease);
  }

  .ink-page-sc-chip:has(.ink-page-sc-name) {
    padding-left: 9px;
  }

  .ink-page-sc-chip:hover:not(:disabled) {
    background: var(--ink-hover);
    border-color: var(--ink-line-strong);
  }

  .ink-page-sc-chip.is-recording {
    border-color: var(--ink-attn);
    background: var(--ink-accent-soft);
    box-shadow: var(--ink-attn-ring);
  }

  .ink-page-sc-chip.is-attn {
    border-color: var(--ink-attn);
  }

  .ink-page-sc-chip:disabled {
    cursor: default;
    padding-right: 4px;
  }

  .ink-page-sc-name {
    font-weight: 500;
    color: var(--ink-text);
  }

  .ink-page-sc-empty {
    padding: 0 4px;
    color: var(--ink-sub);
  }

  .ink-page-sc-chip.is-recording .ink-page-sc-empty {
    color: var(--ink-accent-text);
  }

  .ink-page-sc-edit {
    display: inline-flex;
    align-items: center;
    color: var(--ink-sub);
  }

  .ink-page-sc-chip:hover .ink-page-sc-edit,
  .ink-page-sc-chip.is-recording .ink-page-sc-edit {
    color: var(--ink-accent-text);
  }

  .ink-page-sc-pop {
    position: absolute;
    top: calc(100% + 6px);
    left: 0;
    z-index: 5;
    display: flex;
    flex-direction: column;
    gap: 6px;
    width: max-content;
    max-width: min(360px, calc(100vw - 48px));
    padding: 8px 10px;
    border: 1px solid var(--ink-line);
    border-radius: var(--ink-r-popover);
    background: var(--ink-popover-solid);
    box-shadow: var(--ink-shadow-popover);
    font-size: 11.5px;
    line-height: 1.4;
  }

  .ink-page-sc-hint {
    color: var(--ink-text-2);
  }

  .ink-page-sc-error {
    color: var(--ink-danger-text);
  }

  .ink-page-sc-suggest {
    display: inline-flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 5px;
  }

  .ink-page-sc-suggest-label {
    font-size: 11px;
    color: var(--ink-sub);
    white-space: nowrap;
  }

  .ink-page-sc-suggest-chip {
    height: 20px;
    padding: 0 7px;
    border-radius: var(--ink-r-key);
    border: 1px solid var(--ink-line-strong);
    background: var(--ink-surface);
    color: var(--ink-text);
    font-size: 10.5px;
    white-space: nowrap;
    cursor: pointer;
  }

  .ink-page-sc-suggest-chip:hover {
    border-color: var(--ink-attn);
    color: var(--ink-accent-text);
  }
</style>
