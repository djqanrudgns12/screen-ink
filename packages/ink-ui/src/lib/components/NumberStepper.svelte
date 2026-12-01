<script>
  import { tick } from 'svelte';
  import { formatStepperValue, parseStepperInput, quantizeStep, stepValue } from '../models/numberStepper.js';

  /**
   * 둥근 알약형 숫자 스텝퍼(− / 가운데 직접 입력 / +).
   * @type {{
   *   value?: number,
   *   min: number,
   *   max: number,
   *   step?: number,
   *   decimals?: number,
   *   suffix?: string,
   *   label?: string,
   *   decLabel?: string,
   *   incLabel?: string,
   *   disabled?: boolean,
   *   onChange?: (value: number) => void,
   *   class?: string,
   * }}
   */
  let {
    value = $bindable(1.2),
    min,
    max,
    step = 0.1,
    decimals = undefined,
    suffix = '',
    label = '',
    decLabel = 'Decrease',
    incLabel = 'Increase',
    disabled = false,
    onChange = undefined,
    class: className = '',
  } = $props();

  let editing = $state(false);
  let draft = $state('');
  let clampedPulse = $state(false);
  /** @type {HTMLInputElement | null} */
  let inputEl = $state(null);
  /** @type {ReturnType<typeof setTimeout> | null} */
  let pulseTimer = null;

  let opts = $derived({ min, max, step, fallback: min });
  let normalized = $derived(quantizeStep(Number(value), opts));
  let formatted = $derived(formatStepperValue(normalized, { step, decimals, suffix }));
  let atMin = $derived(normalized <= quantizeStep(min, opts) + 1e-9);
  let atMax = $derived(normalized >= quantizeStep(max, opts) - 1e-9);

  function triggerClampPulse() {
    clampedPulse = false;
    if (pulseTimer) clearTimeout(pulseTimer);
    queueMicrotask(() => {
      clampedPulse = true;
      pulseTimer = setTimeout(() => {
        clampedPulse = false;
        pulseTimer = null;
      }, 260);
    });
  }

  function applyValue(next) {
    const snapped = quantizeStep(next, { ...opts, fallback: normalized });
    if (Math.abs(snapped - normalized) >= 1e-9) {
      value = snapped;
      onChange?.(snapped);
    } else if (Math.abs(Number(value) - snapped) >= 1e-9) {
      value = snapped;
    }
    return snapped;
  }

  function stepBy(delta) {
    if (disabled) return;
    const base = editing
      ? parseStepperInput(draft, { ...opts, fallback: normalized }).value
      : normalized;
    const next = stepValue(base, delta, { ...opts, fallback: normalized });
    applyValue(next);
    if (editing) {
      draft = formatStepperValue(next, { step, decimals }).number;
      tick().then(() => inputEl?.select());
    }
  }

  async function beginEdit(initialText) {
    if (disabled) return;
    editing = true;
    draft = initialText ?? formatted.number;
    await tick();
    if (inputEl) {
      inputEl.focus();
      if (initialText === undefined) {
        inputEl.select();
      } else {
        const len = inputEl.value.length;
        inputEl.setSelectionRange(len, len);
      }
    }
  }

  function commitEdit() {
    if (!editing) return;
    const parsed = parseStepperInput(draft, { ...opts, fallback: normalized });
    editing = false;
    if (!parsed.valid) {
      triggerClampPulse();
      draft = formatted.number;
      return;
    }
    if (parsed.clamped) {
      triggerClampPulse();
    }
    applyValue(parsed.value);
    draft = formatStepperValue(parsed.value, { step, decimals }).number;
  }

  function cancelEdit() {
    editing = false;
    draft = formatted.number;
  }

  /** @param {KeyboardEvent} e */
  function handleDisplayKeydown(e) {
    if (disabled) return;
    if (e.key === 'ArrowUp' || e.key === 'ArrowRight') {
      e.preventDefault();
      stepBy(1);
    } else if (e.key === 'ArrowDown' || e.key === 'ArrowLeft') {
      e.preventDefault();
      stepBy(-1);
    } else if (e.key === 'Home') {
      e.preventDefault();
      applyValue(min);
    } else if (e.key === 'End') {
      e.preventDefault();
      applyValue(max);
    } else if (/^[0-9.]$/.test(e.key) && !e.ctrlKey && !e.metaKey && !e.altKey) {
      e.preventDefault();
      beginEdit(e.key);
    }
  }

  /** @param {KeyboardEvent} e */
  function handleInputKeydown(e) {
    if (e.key === 'Enter') {
      e.preventDefault();
      commitEdit();
    } else if (e.key === 'Escape') {
      e.preventDefault();
      e.stopPropagation();
      cancelEdit();
    } else if (e.key === 'ArrowUp') {
      e.preventDefault();
      stepBy(1);
    } else if (e.key === 'ArrowDown') {
      e.preventDefault();
      stepBy(-1);
    }
  }
</script>

<div
  class="ink-stepper {className}"
  class:is-editing={editing}
  class:is-disabled={disabled}
  class:is-clamped={clampedPulse}
  role="group"
  aria-label={label || undefined}
>
  <button
    type="button"
    class="ink-stepper-btn ink-focus"
    aria-label={decLabel}
    title={decLabel}
    disabled={disabled || atMin}
    onpointerdown={(e) => e.preventDefault()}
    onclick={() => stepBy(-1)}
  >
    <svg viewBox="0 0 14 14" class="ink-stepper-icon" aria-hidden="true">
      <path d="M3 7h8" fill="none" stroke="currentColor" stroke-width="1.65" stroke-linecap="round" />
    </svg>
  </button>

  <div class="ink-stepper-center">
    {#if editing}
      <input
        bind:this={inputEl}
        type="text"
        role="spinbutton"
        inputmode="decimal"
        class="ink-stepper-input"
        value={draft}
        aria-label={label || undefined}
        aria-valuemin={min}
        aria-valuemax={max}
        aria-valuenow={normalized}
        aria-valuetext={formatted.text}
        oninput={(e) => { draft = e.currentTarget.value; }}
        onblur={commitEdit}
        onkeydown={handleInputKeydown}
      />
    {:else}
      <button
        type="button"
        class="ink-stepper-value ink-focus"
        role="spinbutton"
        aria-label={label || undefined}
        aria-valuemin={min}
        aria-valuemax={max}
        aria-valuenow={normalized}
        aria-valuetext={formatted.text}
        {disabled}
        onclick={() => beginEdit(undefined)}
        onkeydown={handleDisplayKeydown}
      >
        <span class="ink-stepper-num">{formatted.number}</span>{#if formatted.suffix}<span class="ink-stepper-suffix">{formatted.suffix}</span>{/if}
      </button>
    {/if}
  </div>

  <button
    type="button"
    class="ink-stepper-btn ink-focus"
    aria-label={incLabel}
    title={incLabel}
    disabled={disabled || atMax}
    onpointerdown={(e) => e.preventDefault()}
    onclick={() => stepBy(1)}
  >
    <svg viewBox="0 0 14 14" class="ink-stepper-icon" aria-hidden="true">
      <path d="M7 3v8M3 7h8" fill="none" stroke="currentColor" stroke-width="1.65" stroke-linecap="round" />
    </svg>
  </button>
</div>

<style>
  .ink-stepper {
    display: inline-flex;
    align-items: center;
    height: 36px;
    padding: 2px 3px;
    gap: 2px;
    border-radius: 10px;
    background: var(--ink-raised);
    border: 1px solid var(--ink-card-border);
    box-shadow: var(--ink-tile-shadow);
    flex: none;
    transition:
      border-color var(--ink-t-fast) var(--ink-ease),
      box-shadow var(--ink-t-fast) var(--ink-ease),
      background-color var(--ink-t-fast) var(--ink-ease);
  }

  .ink-stepper:hover:not(.is-disabled):not(.is-editing) {
    border-color: var(--ink-card-border-hover);
  }

  .ink-stepper.is-editing {
    background: var(--ink-input-bg, var(--ink-surface));
    border-color: var(--ink-focus-ring);
    box-shadow: 0 0 0 2px color-mix(in srgb, var(--ink-focus-ring) 22%, transparent);
  }

  .ink-stepper.is-disabled {
    opacity: 0.45;
  }

  .ink-stepper.is-clamped {
    animation: ink-stepper-nudge 240ms var(--ink-ease);
  }

  @keyframes ink-stepper-nudge {
    0%, 100% { transform: translateX(0); }
    25% { transform: translateX(-3px); }
    65% { transform: translateX(3px); }
  }

  .ink-stepper-btn {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 30px;
    height: 30px;
    padding: 0;
    border: 0;
    border-radius: 7px;
    background: transparent;
    color: var(--ink-sub);
    cursor: pointer;
    flex: none;
    transition:
      background-color var(--ink-t-fast) var(--ink-ease),
      color var(--ink-t-fast) var(--ink-ease),
      transform var(--ink-t-fast) var(--ink-ease),
      opacity var(--ink-t-fast) var(--ink-ease);
  }

  .ink-stepper-btn:hover:not(:disabled) {
    background: var(--ink-hover);
    color: var(--ink-text);
  }

  .ink-stepper-btn:active:not(:disabled) {
    background: var(--ink-press);
    transform: scale(0.93);
  }

  .ink-stepper-btn:disabled {
    opacity: 0.3;
    cursor: not-allowed;
  }

  .ink-stepper-icon {
    width: 14px;
    height: 14px;
    display: block;
  }

  .ink-stepper-center {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    min-width: 58px;
    height: 30px;
  }

  .ink-stepper-value {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: 1px;
    width: 100%;
    height: 100%;
    padding: 0 6px;
    border: 0;
    border-radius: 7px;
    background: transparent;
    color: var(--ink-text);
    font-family: inherit;
    font-size: var(--ink-fs-base);
    font-weight: 600;
    font-variant-numeric: tabular-nums;
    line-height: 1;
    cursor: text;
    transition: background-color var(--ink-t-fast) var(--ink-ease);
  }

  .ink-stepper-value:hover:not(:disabled) {
    background: var(--ink-hover);
  }

  .ink-stepper-value:disabled {
    cursor: not-allowed;
  }

  .ink-stepper-suffix {
    font-size: var(--ink-fs-sm);
    font-weight: 500;
    color: var(--ink-sub);
    line-height: 1;
  }

  .ink-stepper-input {
    width: 56px;
    height: 30px;
    padding: 0 4px;
    border: 0;
    border-radius: 6px;
    background: transparent;
    color: var(--ink-text);
    font-family: inherit;
    font-size: var(--ink-fs-base);
    font-weight: 600;
    font-variant-numeric: tabular-nums;
    line-height: 30px;
    text-align: center;
    outline: none;
  }

  @media (prefers-reduced-motion: reduce) {
    .ink-stepper.is-clamped {
      animation: none;
    }
  }
</style>
