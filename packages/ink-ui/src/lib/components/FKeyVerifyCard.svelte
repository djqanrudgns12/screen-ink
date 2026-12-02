<script>
  import { untrack } from 'svelte';
  import Icon from '../icons/Icon.svelte';
  import Keycap from './Keycap.svelte';
  import { classifyFKeyTestEvent, getFKeyGuidance } from '../models/fkeyVerify.js';
  import { applyPreset } from '../shortcuts/presets.js';
  import { fireAndLog, formatErrorMessage, logUiError, safeCall } from '../models/safeCall.js';
  import { t } from '../i18n/index.svelte.js';

  /**
   * 범용 기능 키(F1~F12) 1초 실기 자가 진단 및 환경별 맞춤 해결 카드.
   * @type {{
   *   client: import('@screen-ink/client').InkClient,
   *   keyboard?: import('@screen-ink/client').KeyboardState | null,
   *   shortcuts?: ReadonlyArray<{ id: string, scope?: string, label?: string, combo: string }>,
   *   platform?: 'windows' | 'macos' | string,
   *   readonly?: boolean,
   *   compact?: boolean,
   *   dismissible?: boolean,
   *   delegateCapture?: boolean,
   *   cancelNonce?: number,
   *   startNonce?: number,
   *   onDismiss?: () => void,
   *   onTestingChange?: (testing: boolean) => void,
   *   onPresetApplied?: () => void,
   * }}
   */
  let {
    client,
    keyboard = null,
    shortcuts = [],
    platform = 'windows',
    readonly = false,
    compact = false,
    dismissible = false,
    delegateCapture = false,
    cancelNonce = 0,
    startNonce = 0,
    onDismiss = undefined,
    onTestingChange = undefined,
    onPresetApplied = undefined,
  } = $props();

  const TEST_TIMEOUT_MS = 4500;

  let phase = $state(/** @type {'idle' | 'arming' | 'listening' | 'passed' | 'failed'} */ ('idle'));
  let hintKey = $state(/** @type {string | null} */ (null));
  let hintPressed = $state('');
  let failReason = $state(/** @type {'media' | 'timeout'} */ ('timeout'));
  let failPressed = $state('');
  let applyingPreset = $state(false);
  let presetDone = $state(false);
  let actionError = $state('');

  let guidance = $derived(getFKeyGuidance(keyboard, platform, shortcuts));

  let alive = true;
  let seq = 0;
  let listenerActive = false;
  let captureOwned = false;
  /** @type {ReturnType<typeof setTimeout> | null} */
  let timeoutId = null;
  let lastCancelNonce = 0;
  let lastStartNonce = 0;

  function clearTimer() {
    if (timeoutId !== null) {
      clearTimeout(timeoutId);
      timeoutId = null;
    }
  }

  function detachListener() {
    if (listenerActive && typeof window !== 'undefined') {
      window.removeEventListener('keydown', handleTestKeydown, true);
    }
    listenerActive = false;
  }

  function releaseCapture() {
    if (!captureOwned) return;
    captureOwned = false;
    onTestingChange?.(false);
    if (!delegateCapture) {
      fireAndLog(client, 'fkey.releaseCapture', () => client?.shortcutCapture?.(false));
    }
  }

  function stopTest(nextPhase = 'idle') {
    seq += 1;
    clearTimer();
    detachListener();
    releaseCapture();
    phase = nextPhase;
  }

  function resetTimeout(expectedSeq) {
    clearTimer();
    timeoutId = setTimeout(() => {
      if (!alive || seq !== expectedSeq || phase !== 'listening') return;
      failReason = 'timeout';
      failPressed = '';
      stopTest('failed');
    }, TEST_TIMEOUT_MS);
  }

  /**
   * @param {KeyboardEvent} e
   */
  async function handleTestKeydown(e) {
    if (!alive || phase !== 'listening') return;
    const res = classifyFKeyTestEvent(e, guidance.targetKey);
    if (res.kind === 'ignore') return;

    e.preventDefault();
    e.stopPropagation();
    if (typeof e.stopImmediatePropagation === 'function') {
      e.stopImmediatePropagation();
    }

    if (res.kind === 'cancel') {
      stopTest('idle');
      return;
    }

    if (res.kind === 'pass') {
      if (readonly) {
        stopTest('passed');
        return;
      }
      stopTest('idle');
      const mySeq = seq;
      actionError = '';
      const r = await safeCall(client, 'fkey.verify', () => client.run('fkey.verify'), {
        fallbackMessage: t('error.ui.requestFailed'),
        onError: (_err, msg) => {
          if (alive && seq === mySeq) actionError = msg;
        },
      });
      if (!alive || seq !== mySeq) return;
      if (!r.ok) {
        phase = 'idle';
        return;
      }
      if (r.value && typeof r.value === 'object' && /** @type {{ ok?: unknown }} */ (r.value).ok === false) {
        const rawErr = /** @type {{ error?: unknown }} */ (r.value).error;
        actionError = formatErrorMessage(rawErr, t('error.ui.requestFailed'));
        logUiError(client, 'fkey.verify', rawErr ?? actionError);
        phase = 'idle';
        return;
      }
      phase = 'passed';
      return;
    }

    if (res.kind === 'media') {
      failReason = 'media';
      failPressed = res.key || '';
      stopTest('failed');
      return;
    }

    if (res.kind === 'fnHeld') {
      hintKey = 'fkey.listening.fnHeld';
      hintPressed = '';
      resetTimeout(seq);
      return;
    }

    if (res.kind === 'modifierHeld') {
      hintKey = 'fkey.listening.modHeld';
      hintPressed = '';
      resetTimeout(seq);
      return;
    }

    hintKey = 'fkey.listening.otherKey';
    hintPressed = res.key || '';
    resetTimeout(seq);
  }

  async function startTest() {
    if (applyingPreset) return;
    if (phase === 'arming' || phase === 'listening') return;

    const mySeq = ++seq;
    actionError = '';
    presetDone = false;
    hintKey = null;
    hintPressed = '';
    failPressed = '';
    phase = 'arming';
    captureOwned = true;
    onTestingChange?.(true);

    try {
      if (!delegateCapture) {
        await client?.shortcutCapture?.(true);
      }
    } catch {
      // 일부 어댑터(테스트)는 shortcutCapture가 없을 수 있다
    }

    if (!alive || seq !== mySeq) {
      releaseCapture();
      return;
    }

    phase = 'listening';
    if (typeof window !== 'undefined' && !listenerActive) {
      window.addEventListener('keydown', handleTestKeydown, true);
      listenerActive = true;
    }
    resetTimeout(mySeq);
  }

  function handleDidOther() {
    failReason = 'timeout';
    failPressed = '';
    stopTest('failed');
  }

  async function handleSwitchPreset() {
    if (readonly || applyingPreset) return;
    if (phase === 'arming' || phase === 'listening') {
      stopTest('idle');
    }
    actionError = '';
    applyingPreset = true;
    try {
      await applyPreset(client, 'lefthand', shortcuts, platform);
      presetDone = true;
      onPresetApplied?.();
    } catch (err) {
      logUiError(client, 'fkey.switchPreset', err);
      actionError = formatErrorMessage(err, t('error.ui.requestFailed'));
    } finally {
      applyingPreset = false;
    }
  }

  $effect(() => {
    const nextCancel = cancelNonce;
    untrack(() => {
      if (nextCancel !== lastCancelNonce) {
        lastCancelNonce = nextCancel;
        if (phase === 'arming' || phase === 'listening') {
          stopTest('idle');
        }
      }
    });
  });

  $effect(() => {
    const nextStart = startNonce;
    untrack(() => {
      if (nextStart !== lastStartNonce) {
        lastStartNonce = nextStart;
        if (nextStart > 0) {
          void startTest();
        }
      }
    });
  });

  $effect(() => () => {
    alive = false;
    clearTimer();
    detachListener();
    releaseCapture();
  });

  let bannerMessage = $derived(t(guidance.bannerKey, { key: guidance.targetKey }));
</script>

<div class="ink-fkey-card" data-compact={compact ? 'true' : undefined} data-phase={phase} role="region" aria-label={t('general.checkup.fkeyLabel')}>
  {#if presetDone}
    <div class="ink-fkey-row">
      <span class="ink-fkey-icon" data-ok="true" aria-hidden="true">
        <Icon name="check-circle" size={16} />
      </span>
      <p class="ink-fkey-msg">{t('fkey.presetApplied')}</p>
      {#if dismissible && onDismiss}
        <button type="button" class="ink-btn is-sm ink-focus" onclick={onDismiss}>
          {t('fkey.action.dismiss')}
        </button>
      {/if}
    </div>
  {:else if phase === 'passed'}
    <div class="ink-fkey-row">
      <span class="ink-fkey-icon" data-ok="true" aria-hidden="true">
        <Icon name="check-circle" size={16} />
      </span>
      <div class="ink-fkey-copy">
        <p class="ink-fkey-title">{t('fkey.passed.title', { key: guidance.targetKey })}</p>
        <p class="ink-fkey-sub">{t('fkey.passed.desc')}</p>
      </div>
      {#if dismissible && onDismiss}
        <button type="button" class="ink-btn is-sm ink-focus" onclick={onDismiss}>
          {t('fkey.action.dismiss')}
        </button>
      {/if}
    </div>
  {:else if phase === 'arming' || phase === 'listening'}
    <div class="ink-fkey-row">
      <span class="ink-fkey-icon" data-active="true" aria-hidden="true">
        <Icon name="shortcuts" size={16} />
      </span>
      <div class="ink-fkey-copy">
        <p class="ink-fkey-title">
          {hintKey ? t(hintKey, { key: guidance.targetKey, pressed: hintPressed }) : t('fkey.listening.prompt', { key: guidance.targetKey })}
        </p>
      </div>
      <Keycap label={guidance.targetKey} variant="waiting" />
      <div class="ink-fkey-actions">
        <button type="button" class="ink-btn is-sm ink-focus" onclick={handleDidOther}>
          {t('fkey.action.didOther')}
        </button>
        <button type="button" class="ink-btn is-ghost is-sm ink-focus" onclick={() => stopTest('idle')}>
          {t('fkey.action.cancel')}
        </button>
      </div>
    </div>
  {:else if phase === 'failed'}
    <div class="ink-fkey-col">
      <div class="ink-fkey-row">
        <span class="ink-fkey-icon" data-warn="true" aria-hidden="true">
          <Icon name="warning-triangle" size={16} />
        </span>
        <div class="ink-fkey-copy">
          <p class="ink-fkey-title">
            {failReason === 'media'
              ? t('fkey.failed.mediaTitle', { key: guidance.targetKey, pressed: failPressed })
              : t('fkey.failed.timeoutTitle', { key: guidance.targetKey })}
          </p>
        </div>
        <button type="button" class="ink-btn is-primary is-sm ink-focus" onclick={startTest}>
          {t('fkey.action.retest')}
        </button>
      </div>

      <ul class="ink-fkey-guides">
        {#each guidance.guideKeys as gKey (gKey)}
          <li>{t(gKey)}</li>
        {/each}
      </ul>

      <div class="ink-fkey-footer-actions">
        <button
          type="button"
          class="ink-btn is-primary is-sm ink-focus"
          disabled={readonly || applyingPreset}
          onclick={handleSwitchPreset}
        >
          {t('fkey.action.switchPreset')}
        </button>
        {#if guidance.canOpenLogiApp}
          <button
            type="button"
            class="ink-btn is-sm ink-focus"
            onclick={() => fireAndLog(client, 'fkey.openLogi', () => client.run('fkey.openLogi'))}
          >
            {t('fkey.action.openLogi')}
          </button>
        {/if}
        {#if guidance.canOpenMacSettings}
          <button
            type="button"
            class="ink-btn is-sm ink-focus"
            onclick={() => fireAndLog(client, 'fkey.openSettings', () => client.run('fkey.openSettings'))}
          >
            {t('fkey.action.openSettings')}
          </button>
        {/if}
        {#if dismissible && onDismiss}
          <button type="button" class="ink-btn is-ghost is-sm ink-focus" onclick={onDismiss}>
            {t('fkey.action.dismiss')}
          </button>
        {/if}
      </div>
    </div>
  {:else}
    <div class="ink-fkey-row">
      <span class="ink-fkey-icon" data-warn={guidance.status !== 'unknown' ? 'true' : undefined} aria-hidden="true">
        <Icon name={guidance.status === 'unknown' ? 'info' : 'warning-triangle'} size={16} />
      </span>
      <p class="ink-fkey-msg">{bannerMessage}</p>
      <div class="ink-fkey-actions">
        <button type="button" class="ink-btn is-primary is-sm ink-focus" onclick={startTest}>
          {t('fkey.action.test', { key: guidance.targetKey })}
        </button>
        {#if guidance.canOpenLogiApp && !compact}
          <button
            type="button"
            class="ink-btn is-sm ink-focus"
            onclick={() => fireAndLog(client, 'fkey.openLogi', () => client.run('fkey.openLogi'))}
          >
            {t('fkey.action.openLogi')}
          </button>
        {:else if guidance.canOpenMacSettings && guidance.status === 'macMediaDefault' && !compact}
          <button
            type="button"
            class="ink-btn is-sm ink-focus"
            onclick={() => fireAndLog(client, 'fkey.openSettings', () => client.run('fkey.openSettings'))}
          >
            {t('fkey.action.openSettings')}
          </button>
        {/if}
        {#if dismissible && onDismiss}
          <button
            type="button"
            class="ink-btn is-ghost is-sm ink-focus"
            aria-label={t('fkey.action.dismiss')}
            onclick={onDismiss}
          >
            <Icon name="close" size={12} />
          </button>
        {/if}
      </div>
    </div>
  {/if}
  {#if actionError}
    <p class="ink-fkey-error" role="alert">{actionError}</p>
  {/if}
</div>

<style>
  .ink-fkey-card {
    border-radius: var(--ink-r-group);
    background: var(--ink-group-bg);
    box-shadow: var(--ink-group-ring);
    padding: 9px 11px 9px 13px;
  }

  .ink-fkey-card[data-phase='listening'],
  .ink-fkey-card[data-phase='arming'] {
    background: var(--ink-rec-bg);
    box-shadow: var(--ink-accent-ring);
  }

  .ink-fkey-card[data-phase='failed'] {
    box-shadow: var(--ink-attn-ring);
  }

  .ink-fkey-card[data-compact='true'] {
    padding: 8px 10px 8px 12px;
  }

  .ink-fkey-col {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }

  .ink-fkey-row {
    display: flex;
    align-items: center;
    gap: 9px;
    flex-wrap: wrap;
  }

  .ink-fkey-icon {
    display: inline-flex;
    flex: none;
    color: var(--ink-text-2);
  }

  .ink-fkey-icon[data-warn='true'] {
    color: var(--ink-attn);
  }

  .ink-fkey-icon[data-ok='true'] {
    color: var(--ink-ok);
  }

  .ink-fkey-icon[data-active='true'] {
    color: var(--ink-accent-icon);
  }

  .ink-fkey-copy {
    flex: 1 1 200px;
    min-width: 0;
  }

  .ink-fkey-msg,
  .ink-fkey-title {
    margin: 0;
    flex: 1 1 200px;
    min-width: 0;
    font-size: 12.5px;
    line-height: 1.4;
    color: var(--ink-text);
  }

  .ink-fkey-title {
    font-weight: 500;
  }

  .ink-fkey-sub {
    margin: 2px 0 0;
    font-size: 11.5px;
    color: var(--ink-sub);
  }

  .ink-fkey-guides {
    margin: 0;
    padding-left: 24px;
    display: flex;
    flex-direction: column;
    gap: 3px;
    font-size: 12px;
    line-height: 1.45;
    color: var(--ink-text-2);
  }

  .ink-fkey-actions,
  .ink-fkey-footer-actions {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    flex-wrap: wrap;
  }

  .ink-fkey-footer-actions {
    padding-left: 24px;
  }

  .ink-fkey-error {
    margin: 6px 0 0;
    font-size: 12px;
    color: var(--ink-danger-text);
  }
</style>
