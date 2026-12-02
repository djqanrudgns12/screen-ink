<script>
  import { t } from '../../i18n/index.svelte.js';
  import { TIMER_FONT_CATALOG, localizedFontLabel } from '../../models/timer/fontMetrics.js';
  import { WIDGET_FORM_PRESETS } from '../../models/timer/windowBounds.js';
  import Icon from '../../icons/Icon.svelte';

  /**
   * @type {{
   *   open: boolean,
   *   fullSheet: boolean,
   *   prefs: any,
   *   widgetPreset: string,
   *   onUpdatePref: (key: string, val: any) => void,
   *   onSelectPreset: (id: string) => void,
   *   onClose: () => void,
   * }}
   */
  let {
    open,
    fullSheet = false,
    prefs,
    widgetPreset = 'compact',
    onUpdatePref,
    onSelectPreset,
    onClose,
  } = $props();

  const FONTS = Object.values(TIMER_FONT_CATALOG);
  const PRESETS = Object.values(WIDGET_FORM_PRESETS);

  function handleKeyDown(e) {
    if (e.isComposing || e.keyCode === 229) return;
    if (e.key === 'Escape') {
      e.preventDefault();
      e.stopPropagation();
      onClose();
    }
  }

  $effect(() => {
    if (!open || typeof window === 'undefined') return;
    window.addEventListener('keydown', handleKeyDown, true);
    return () => {
      window.removeEventListener('keydown', handleKeyDown, true);
    };
  });
</script>

{#if open}
  <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
  <div
    class="wd-backdrop"
    class:full-sheet={fullSheet}
    role="dialog"
    aria-modal="true"
    aria-label={t('timer.settings.title')}
    tabindex="-1"
    onkeydown={handleKeyDown}
    onclick={(e) => {
      if (e.target === e.currentTarget) onClose();
    }}
  >
    <div class="wd-popover">
      <header class="wd-head">
        <span>{t('timer.settings.title')}</span>
        <button type="button" class="wd-close" onclick={onClose} aria-label={t('timer.action.close')}>
          <Icon name="close" size={14} />
        </button>
      </header>

      <div class="wd-body">
        <div class="wd-row">
          <span class="wd-label">{t('timer.settings.widgetShape')}</span>
          <div class="wd-chips">
            {#each PRESETS as p (p.id)}
              <button
                type="button"
                class="wd-chip"
                class:active={widgetPreset === p.id}
                onclick={() => onSelectPreset(p.id)}
              >
                {t(p.labelKey)}
              </button>
            {/each}
          </div>
        </div>

        <div class="wd-row">
          <span class="wd-label">{t('timer.settings.font')}</span>
          <select
            class="wd-select"
            value={prefs.fontId}
            onchange={(e) => onUpdatePref('fontId', e.currentTarget.value)}
          >
            {#each FONTS as f (f.id)}
              <option value={f.id}>{localizedFontLabel(f, t)}</option>
            {/each}
          </select>
        </div>

        <div class="wd-row">
          <span class="wd-label">{t('timer.settings.titleScale')} · {prefs.titleScale}%</span>
          <input
            type="range"
            min="80"
            max="160"
            step="5"
            value={prefs.titleScale}
            oninput={(e) => onUpdatePref('titleScale', Number(e.currentTarget.value))}
          />
        </div>

        <div class="wd-row">
          <span class="wd-label">{t('timer.settings.volume')} · {prefs.muted ? 0 : prefs.volume}%</span>
          <div class="wd-inline">
            <input
              type="range"
              min="0"
              max="100"
              step="5"
              value={prefs.volume}
              oninput={(e) => onUpdatePref('volume', Number(e.currentTarget.value))}
            />
            <button
              type="button"
              class="wd-chip"
              class:active={prefs.muted}
              onclick={() => onUpdatePref('muted', !prefs.muted)}
            >
              {t('timer.settings.muted')}
            </button>
          </div>
        </div>

        <div class="wd-row toggle">
          <label class="wd-check">
            <input
              type="checkbox"
              checked={prefs.excludeFromCapture}
              onchange={(e) => onUpdatePref('excludeFromCapture', e.currentTarget.checked)}
            />
            <span>{t('timer.settings.excludeFromCapture')}</span>
          </label>
        </div>
      </div>
    </div>
  </div>
{/if}

<style>
  .wd-backdrop {
    position: absolute;
    inset: 0;
    z-index: 35;
    display: flex;
    align-items: flex-end;
    justify-content: flex-end;
    padding: 8px;
    background: var(--ink-timer-popover-scrim);
  }

  .wd-backdrop.full-sheet {
    padding: 0;
    align-items: stretch;
    justify-content: stretch;
  }

  .wd-popover {
    width: min(296px, 100%);
    max-height: 100%;
    overflow-y: auto;
    border-radius: 12px;
    background: var(--ink-surface);
    border: 1px solid var(--ink-line);
    box-shadow: var(--ink-timer-popover-shadow);
    padding: 8px 10px;
    display: flex;
    flex-direction: column;
    gap: 7px;
  }

  .wd-backdrop.full-sheet .wd-popover {
    width: 100%;
    height: 100%;
    border-radius: 0;
    border: none;
  }

  .wd-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    font-size: 12px;
    font-weight: 600;
    color: var(--ink-text);
  }

  .wd-close {
    border: none;
    background: transparent;
    color: var(--ink-sub);
    width: 24px;
    height: 24px;
    border-radius: 6px;
    display: grid;
    place-items: center;
    cursor: pointer;
  }

  .wd-close:hover { background: var(--ink-hover); color: var(--ink-text); }

  .wd-body {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  .wd-row {
    display: flex;
    flex-direction: column;
    gap: 4px;
  }

  .wd-label {
    font-size: 11px;
    font-weight: 500;
    color: var(--ink-sub);
  }

  .wd-chips {
    display: flex;
    flex-wrap: wrap;
    gap: 4px;
  }

  .wd-chip {
    border: 1px solid var(--ink-line);
    background: var(--ink-raised);
    color: var(--ink-text-2);
    font-size: 11px;
    font-weight: 500;
    padding: 4px 8px;
    border-radius: 7px;
    white-space: nowrap;
    cursor: pointer;
  }

  .wd-chip.active {
    background: var(--ink-invert);
    color: var(--ink-on-invert);
    border-color: var(--ink-invert);
  }

  .wd-select {
    font-size: 12px;
    padding: 5px 8px;
    border-radius: 7px;
    border: 1px solid var(--ink-line);
    background: var(--ink-input-bg);
    color: var(--ink-text);
  }

  .wd-inline {
    display: flex;
    align-items: center;
    gap: 8px;
  }

  .wd-inline input[type='range'],
  .wd-row input[type='range'] {
    flex: 1;
    accent-color: var(--ink-accent);
  }

  .wd-check {
    display: flex;
    align-items: center;
    gap: 7px;
    font-size: 11.5px;
    color: var(--ink-text);
    cursor: pointer;
  }

  .wd-check input {
    accent-color: var(--ink-accent);
  }
</style>
