<script>
  import { tick } from 'svelte';
  import { t } from '../../i18n/index.svelte.js';
  import { partsToClampedSeconds, secondsToParts } from '../../models/timer/timeInput.js';
  import Icon from '../../icons/Icon.svelte';

  /**
   * 카운트다운 시간 직접 입력 팝오버 (`MM:SS`, 00:01 ~ 60:00).
   * - 열릴 때 실행 중인 타이머를 일시정지하지 않는다.
   * - 작은 위젯 창에서도 잘리지 않도록 뷰포트 내부 컴팩트 시트로 뜬다.
   *
   * @type {{
   *   open: boolean,
   *   currentSeconds: number,
   *   onApply: (totalSec: number, autoStart?: boolean) => void,
   *   onClose: () => void,
   * }}
   */
  let {
    open = false,
    currentSeconds = 300,
    onApply,
    onClose,
  } = $props();

  let minutesStr = $state('05');
  let secondsStr = $state('00');
  /** @type {HTMLInputElement | null} */
  let minInputEl = $state(null);

  $effect(() => {
    if (!open) return;
    const { minutes, seconds } = secondsToParts(currentSeconds);
    minutesStr = String(minutes).padStart(2, '0');
    secondsStr = String(seconds).padStart(2, '0');
    void tick().then(() => {
      minInputEl?.focus();
      minInputEl?.select();
    });
  });

  function currentTotalSec() {
    return partsToClampedSeconds(minutesStr, secondsStr);
  }

  function nudgeSeconds(deltaSec) {
    const next = partsToClampedSeconds(0, currentTotalSec() + deltaSec);
    const { minutes, seconds } = secondsToParts(next);
    minutesStr = String(minutes).padStart(2, '0');
    secondsStr = String(seconds).padStart(2, '0');
  }

  function submit(autoStart = false) {
    onApply(currentTotalSec(), autoStart);
    onClose();
  }

  /** @param {KeyboardEvent} e */
  function handleKeyDown(e) {
    if (e.isComposing || e.keyCode === 229) return;
    if (e.key === 'Escape') {
      e.preventDefault();
      e.stopPropagation();
      onClose();
      return;
    }
    if (e.key === 'Enter') {
      e.preventDefault();
      e.stopPropagation();
      submit(Boolean(e.shiftKey || e.metaKey || e.ctrlKey));
      return;
    }
    if (e.code === 'Space') {
      e.stopPropagation();
    }
  }

  /** @param {'min'|'sec'} field @param {KeyboardEvent} e */
  function handleArrowStep(field, e) {
    if (e.key === 'ArrowUp' || e.key === 'ArrowDown') {
      e.preventDefault();
      const sign = e.key === 'ArrowUp' ? 1 : -1;
      nudgeSeconds(field === 'min' ? sign * 60 : sign);
    }
  }

  function sanitizeDigits(val, maxLen = 2) {
    return String(val ?? '').replace(/\D+/g, '').slice(0, maxLen);
  }

  function notifyTextFocus(place) {
    if (typeof window !== 'undefined') {
      window.dispatchEvent(new CustomEvent('ink-text-focus', { detail: place }));
    }
  }
</script>

{#if open}
  <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
  <div
    class="td-scrim"
    data-time-input-popover="true"
    data-no-drag="true"
    role="dialog"
    aria-modal="true"
    aria-label={t('timer.timeInput.title')}
    tabindex="-1"
    onkeydown={handleKeyDown}
    onclick={(e) => {
      if (e.target === e.currentTarget) onClose();
    }}
  >
    <div class="td-card">
      <header class="td-head">
        <span>{t('timer.timeInput.title')}</span>
        <button type="button" class="td-close" onclick={onClose} aria-label={t('timer.action.close')}>
          <Icon name="close" size={13} />
        </button>
      </header>

      <div class="td-inputs">
        <label class="td-unit">
          <input
            bind:this={minInputEl}
            type="text"
            inputmode="numeric"
            class="td-num-input"
            aria-label={t('timer.timeInput.minutes')}
            value={minutesStr}
            oninput={(e) => (minutesStr = sanitizeDigits(e.currentTarget.value))}
            onfocus={() => notifyTextFocus('timer-time-min')}
            onkeydown={(e) => handleArrowStep('min', e)}
          />
          <span>{t('timer.timeInput.minutes')}</span>
        </label>

        <span class="td-colon" aria-hidden="true">:</span>

        <label class="td-unit">
          <input
            type="text"
            inputmode="numeric"
            class="td-num-input"
            aria-label={t('timer.timeInput.seconds')}
            value={secondsStr}
            oninput={(e) => (secondsStr = sanitizeDigits(e.currentTarget.value))}
            onfocus={() => notifyTextFocus('timer-time-sec')}
            onkeydown={(e) => handleArrowStep('sec', e)}
          />
          <span>{t('timer.timeInput.seconds')}</span>
        </label>
      </div>

      <div class="td-quick">
        <button type="button" class="td-chip" onclick={() => nudgeSeconds(10)}>+{t('timer.secUnit', { n: 10 })}</button>
        <button type="button" class="td-chip" onclick={() => nudgeSeconds(60)}>+{t('timer.minUnit', { n: 1 })}</button>
        <button type="button" class="td-chip" onclick={() => nudgeSeconds(300)}>+{t('timer.minUnit', { n: 5 })}</button>
      </div>

      <p class="td-hint">{t('timer.timeInput.hint')}</p>

      <div class="td-actions">
        <button type="button" class="td-btn-sec" onclick={onClose}>
          {t('timer.timeInput.cancel')}
        </button>
        <button type="button" class="td-btn-sec" data-time-apply="true" onclick={() => submit(false)}>
          {t('timer.timeInput.apply')}
        </button>
        <button type="button" class="td-btn-pri" data-time-apply-start="true" onclick={() => submit(true)}>
          {t('timer.timeInput.applyAndStart')}
        </button>
      </div>
    </div>
  </div>
{/if}

<style>
  .td-scrim {
    position: absolute;
    inset: 0;
    z-index: 50;
    display: flex;
    align-items: center;
    justify-content: center;
    padding: 8px;
    background: var(--ink-timer-popover-scrim);
  }

  .td-card {
    width: min(290px, calc(100% - 16px));
    max-height: calc(100% - 16px);
    overflow-y: auto;
    border-radius: 14px;
    background: var(--ink-timer-input-popover-bg);
    box-shadow: var(--ink-timer-input-popover-shadow), inset 0 0 0 1px var(--ink-timer-widget-rim);
    padding: 10px 12px;
    display: flex;
    flex-direction: column;
    gap: 8px;
    color: var(--ink-text);
  }

  .td-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    font-size: 12px;
    font-weight: 600;
  }

  .td-close {
    width: 22px;
    height: 22px;
    border: none;
    border-radius: 6px;
    background: transparent;
    color: var(--ink-sub);
    display: grid;
    place-items: center;
    cursor: pointer;
  }

  .td-close:hover {
    background: var(--ink-hover);
    color: var(--ink-text);
  }

  .td-inputs {
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 6px;
  }

  .td-unit {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 3px;
    font-size: 10.5px;
    color: var(--ink-sub);
  }

  .td-num-input {
    width: 64px;
    padding: 6px 4px;
    border: none;
    border-radius: 9px;
    background: var(--ink-timer-input-field-bg);
    box-shadow: inset 0 0 0 1px var(--ink-line);
    color: var(--ink-text);
    font-family: 'IBM Plex Mono', monospace;
    font-size: 20px;
    font-weight: 600;
    font-variant-numeric: tabular-nums;
    text-align: center;
    outline: none;
  }

  .td-num-input:focus {
    box-shadow: inset 0 0 0 1.5px var(--ink-accent);
  }

  .td-colon {
    font-family: 'IBM Plex Mono', monospace;
    font-size: 20px;
    font-weight: 600;
    color: var(--ink-sub);
    margin-bottom: 16px;
  }

  .td-quick {
    display: flex;
    justify-content: center;
    gap: 5px;
    flex-wrap: wrap;
  }

  .td-chip {
    border: none;
    border-radius: 99px;
    background: var(--ink-timer-header-pill-bg);
    color: var(--ink-text-2);
    font-size: 11px;
    font-weight: 500;
    padding: 3px 9px;
    cursor: pointer;
  }

  .td-chip:hover {
    background: var(--ink-timer-header-pill-hover);
    color: var(--ink-text);
  }

  .td-hint {
    margin: 0;
    font-size: 10.5px;
    color: var(--ink-sub);
    text-align: center;
    word-break: keep-all;
  }

  .td-actions {
    display: flex;
    justify-content: flex-end;
    gap: 5px;
    flex-wrap: wrap;
  }

  .td-btn-sec,
  .td-btn-pri {
    border: none;
    border-radius: 8px;
    font-size: 11.5px;
    font-weight: 600;
    padding: 5px 10px;
    cursor: pointer;
    white-space: nowrap;
  }

  .td-btn-sec {
    background: var(--ink-timer-header-pill-bg);
    color: var(--ink-text);
  }

  .td-btn-sec:hover {
    background: var(--ink-timer-header-pill-hover);
  }

  .td-btn-pri {
    background: var(--ink-accent);
    color: var(--ink-on-accent);
  }

  @media (max-height: 220px) {
    .td-card {
      padding: 6px 9px;
      gap: 5px;
    }

    .td-quick,
    .td-hint {
      display: none;
    }

    .td-num-input {
      width: 52px;
      padding: 3px 4px;
      font-size: 16px;
    }
  }
</style>
