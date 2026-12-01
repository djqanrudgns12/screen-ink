<script>
  import Icon from '../icons/Icon.svelte';
  import Keycap from './Keycap.svelte';
  import { classifyFKeyTestEvent, getFKeyGuidance } from '../models/fkeyVerify.js';
  import { applyPreset } from '../shortcuts/presets.js';
  import { t } from '../i18n/index.svelte.js';

  /**
   * 범용 기능 키(F1~F12) 1초 실기 자가 진단 및 환경별 맞춤 해결 카드.
   * @type {{
   *   client: import('@screen-ink/client').InkClient,
   *   keyboard?: import('@screen-ink/client').KeyboardState | null,
   *   shortcuts?: ReadonlyArray<{ id: string, scope?: string, label?: string, combo: string }>,
   *   platform?: 'windows' | 'macos' | string,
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
      void client?.shortcutCapture?.(false);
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
      stopTest('passed');
      await client.run('fkey.verify');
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
    if (applyingPreset) return;
    if (phase === 'arming' || phase === 'listening') {
      stopTest('idle');
    }
    applyingPreset = true;
    try {
      await applyPreset(client, 'lefthand', shortcuts, platform);
      presetDone = true;
      onPresetApplied?.();
    } finally {
      applyingPreset = false;
    }
  }

  $effect(() => {
    if (cancelNonce !== lastCancelNonce) {
      lastCancelNonce = cancelNonce;
      if (phase === 'arming' || phase === 'listening') {
        stopTest('idle');
      }
    }
  });

  $effect(() => {
    if (startNonce !== lastStartNonce) {
      lastStartNonce = startNonce;
      if (startNonce > 0) {
        void startTest();
      }
    }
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
        <button type="button" class="ink-fkey-btn ink-fkey-btn-sec ink-focus" onclick={onDismiss}>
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
        <button type="button" class="ink-fkey-btn ink-fkey-btn-sec ink-focus" onclick={onDismiss}>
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
        <button type="button" class="ink-fkey-btn ink-fkey-btn-sec ink-focus" onclick={handleDidOther}>
          {t('fkey.action.didOther')}
        </button>
        <button type="button" class="ink-fkey-btn ink-fkey-btn-ghost ink-focus" onclick={() => stopTest('idle')}>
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
        <button type="button" class="ink-fkey-btn ink-fkey-btn-pri ink-focus" onclick={startTest}>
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
          class="ink-fkey-btn ink-fkey-btn-pri ink-focus"
          disabled={applyingPreset}
          onclick={handleSwitchPreset}
        >
          {t('fkey.action.switchPreset')}
        </button>
        {#if guidance.canOpenLogiApp}
          <button
            type="button"
            class="ink-fkey-btn ink-fkey-btn-sec ink-focus"
            onclick={() => client.run('fkey.openLogi')}
          >
            {t('fkey.action.openLogi')}
          </button>
        {/if}
        {#if guidance.canOpenMacSettings}
          <button
            type="button"
            class="ink-fkey-btn ink-fkey-btn-sec ink-focus"
            onclick={() => client.run('fkey.openSettings')}
          >
            {t('fkey.action.openSettings')}
          </button>
        {/if}
        {#if dismissible && onDismiss}
          <button type="button" class="ink-fkey-btn ink-fkey-btn-ghost ink-focus" onclick={onDismiss}>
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
        <button type="button" class="ink-fkey-btn ink-fkey-btn-pri ink-focus" onclick={startTest}>
          {t('fkey.action.test', { key: guidance.targetKey })}
        </button>
        {#if guidance.canOpenLogiApp && !compact}
          <button
            type="button"
            class="ink-fkey-btn ink-fkey-btn-sec ink-focus"
            onclick={() => client.run('fkey.openLogi')}
          >
            {t('fkey.action.openLogi')}
          </button>
        {:else if guidance.canOpenMacSettings && guidance.status === 'macMediaDefault' && !compact}
          <button
            type="button"
            class="ink-fkey-btn ink-fkey-btn-sec ink-focus"
            onclick={() => client.run('fkey.openSettings')}
          >
            {t('fkey.action.openSettings')}
          </button>
        {/if}
        {#if dismissible && onDismiss}
          <button
            type="button"
            class="ink-fkey-btn ink-fkey-btn-ghost ink-focus"
            aria-label={t('fkey.action.dismiss')}
            onclick={onDismiss}
          >
            <Icon name="close" size={12} />
          </button>
        {/if}
      </div>
    </div>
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

  .ink-fkey-btn {
    border: 0;
    height: 26px;
    padding: 0 10px;
    border-radius: var(--ink-r-btn);
    font-family: inherit;
    font-size: 12px;
    font-weight: 500;
    white-space: nowrap;
    cursor: pointer;
    display: inline-flex;
    align-items: center;
    justify-content: center;
  }

  .ink-fkey-btn:disabled {
    opacity: 0.6;
    cursor: wait;
  }

  .ink-fkey-btn-pri {
    background: var(--ink-invert);
    color: var(--ink-on-invert);
  }

  .ink-fkey-btn-sec {
    background: var(--ink-btn-sec-bg);
    box-shadow: var(--ink-btn-sec-shadow);
    color: var(--ink-text);
  }

  .ink-fkey-btn-sec:hover:not(:disabled) {
    background: var(--ink-hover);
  }

  .ink-fkey-btn-ghost {
    background: transparent;
    color: var(--ink-sub);
    padding: 0 7px;
  }

  .ink-fkey-btn-ghost:hover {
    background: var(--ink-hover);
    color: var(--ink-text);
  }
</style>
