<script>
  import { locale, t } from '../i18n/index.svelte.js';
  import { formatComboReadable } from '../models/shortcutDisplay.js';

  /**
   * Group 안 한 줄(라벨 · 보조 · 컨트롤) + 단축키 입력 중/오류 상태 지원.
   * @type {{
   *   label: string,
   *   sub?: string,
   *   subTitle?: string,
   *   hoverSub?: string,
   *   subMono?: boolean,
   *   status?: '' | 'ok' | 'attn' | 'danger',
   *   later?: boolean,
   *   danger?: boolean,
   *   recording?: boolean,
   *   shaking?: boolean,
   *   clickable?: boolean,
   *   stackOnNarrow?: boolean,
   *   error?: string,
   *   warning?: string,
   *   note?: string,
   *   suggestions?: string[],
   *   platform?: 'windows' | 'macos',
   *   onSelectSuggestion?: (combo: string) => void,
   *   onclick?: () => void,
   *   children?: import('svelte').Snippet,
   *   class?: string,
   * }}
   */
  let {
    label,
    sub = '',
    subTitle = '',
    hoverSub = '',
    subMono = false,
    status = '',
    later = false,
    danger = false,
    recording = false,
    shaking = false,
    clickable = false,
    stackOnNarrow = false,
    settingId = undefined,
    off = false,
    subItem = false,
    badge = '',
    error = '',
    warning = '',
    note = '',
    suggestions = [],
    platform = undefined,
    onSelectSuggestion = undefined,
    onclick = undefined,
    children = undefined,
    class: className = '',
  } = $props();

  let resolvedPlatform = $derived(platform ?? (locale.os === 'mac' ? 'macos' : 'windows'));

  function handleKeydown(e) {
    if (!clickable || !onclick) return;
    if (e.key === 'Enter' || e.key === ' ') {
      e.preventDefault();
      onclick();
    }
  }
</script>

<div
  class="ink-row-wrap {className}"
  class:is-off={off}
  class:is-sub-item={subItem}
  data-setting-id={settingId || undefined}
  data-recording={recording ? 'true' : undefined}
  data-shaking={shaking ? 'true' : undefined}
  data-stack-narrow={stackOnNarrow ? 'true' : undefined}
>
  {#if clickable}
    <div
      role="button"
      tabindex="0"
      class="ink-row ink-row-clickable ink-focus"
      onclick={onclick}
      onkeydown={handleKeydown}
    >
      <span class="ink-row-label" data-danger={danger ? 'true' : undefined}>
        {label}
        {#if badge}
          <span class="ink-later-tag ink-mono">{badge}</span>
        {:else if later}
          <span class="ink-later-tag">{t('common.later')}</span>
        {/if}
      </span>
      {#if sub}
        <span
          class="ink-row-sub {subMono ? 'ink-mono' : ''}"
          title={subTitle || (subMono ? sub : undefined)}
          data-recording={recording ? 'true' : undefined}
        >
          {sub}
        </span>
      {:else if hoverSub}
        <span class="ink-row-sub ink-row-sub-hover">
          {hoverSub}
        </span>
      {/if}
      {#if status}
        <span class="ink-status-dot" data-status={status} aria-hidden="true"></span>
      {/if}
      <div class="ink-row-control">
        {@render children?.()}
      </div>
    </div>
  {:else}
    <div class="ink-row">
      <span class="ink-row-label" data-danger={danger ? 'true' : undefined}>
        {label}
        {#if badge}
          <span class="ink-later-tag ink-mono">{badge}</span>
        {:else if later}
          <span class="ink-later-tag">{t('common.later')}</span>
        {/if}
      </span>
      {#if sub}
        <span
          class="ink-row-sub {subMono ? 'ink-mono' : ''}"
          title={subTitle || (subMono ? sub : undefined)}
          data-recording={recording ? 'true' : undefined}
        >
          {sub}
        </span>
      {:else if hoverSub}
        <span class="ink-row-sub ink-row-sub-hover">
          {hoverSub}
        </span>
      {/if}
      {#if status}
        <span class="ink-status-dot" data-status={status} aria-hidden="true"></span>
      {/if}
      <div class="ink-row-control">
        {@render children?.()}
      </div>
    </div>
  {/if}

  {#if error || warning || note || suggestions.length > 0}
    <div class="ink-row-feedback" role={error ? 'alert' : 'status'}>
      {#if error}
        <span class="ink-row-error">{error}</span>
      {:else if warning}
        <span class="ink-row-warn">{warning}</span>
      {:else if note}
        <span class="ink-row-note">{note}</span>
      {/if}
      {#if suggestions.length > 0}
        <div class="ink-row-suggestions">
          <span class="ink-suggest-label">{t('common.recommended')}</span>
          {#each suggestions as combo (combo)}
            <button
              type="button"
              class="ink-suggest-chip ink-mono ink-focus"
              onclick={() => onSelectSuggestion?.(combo)}
            >
              {formatComboReadable(combo, resolvedPlatform)}
            </button>
          {/each}
        </div>
      {/if}
    </div>
  {/if}
</div>

<style>
  .ink-row-wrap {
    container: ink-row / inline-size;
    border-top: 1px solid var(--ink-hair);
    transition: background-color 100ms ease;
  }

  .ink-row-wrap:first-child {
    border-top: 0;
  }

  .ink-row-wrap[data-recording='true'] {
    background: var(--ink-rec-bg);
  }

  .ink-row-wrap[data-shaking='true'] {
    animation: ink-shake 180ms ease-in-out;
  }

  .ink-row {
    display: flex;
    align-items: center;
    gap: 12px;
    min-height: 46px;
    padding: 11px 16px;
    font-size: var(--ink-fs-base);
    color: var(--ink-text);
    box-sizing: border-box;
  }

  .ink-row-clickable {
    cursor: pointer;
  }

  /* R2-FIX-6: Group overflow:hidden에 초점 테두리가 잘리지 않도록 안쪽(inset) 링으로 그린다 */
  .ink-row-clickable.ink-focus:focus-visible {
    outline: none;
    outline-offset: 0;
    box-shadow: inset 0 0 0 2px var(--ink-accent);
  }

  .ink-row-wrap:first-child .ink-row-clickable {
    border-top-left-radius: var(--ink-r-group);
    border-top-right-radius: var(--ink-r-group);
  }

  .ink-row-wrap:last-child .ink-row-clickable {
    border-bottom-left-radius: var(--ink-r-group);
    border-bottom-right-radius: var(--ink-r-group);
  }

  .ink-row-clickable:hover {
    background: var(--ink-hover);
  }

  .ink-row-wrap[data-recording='true'] .ink-row-clickable:hover {
    background: transparent;
  }

  .ink-row-wrap[data-stack-narrow='true'] .ink-row {
    flex-wrap: wrap;
    padding-top: 11px;
    padding-bottom: 11px;
    row-gap: 8px;
  }

  .ink-row-label {
    flex: 0 1 auto;
    max-width: 100%;
    display: inline-flex;
    align-items: center;
    gap: 6px;
    font-size: var(--ink-fs-base);
    font-weight: 500;
    white-space: normal;
    line-height: 1.4;
  }

  .ink-row-label[data-danger='true'] {
    color: var(--ink-danger-text);
  }

  .ink-later-tag {
    display: inline-flex;
    align-items: center;
    height: 18px;
    padding: 0 6px;
    border-radius: 5px;
    font-size: var(--ink-fs-xs);
    font-weight: 500;
    color: var(--ink-sub);
    background: var(--ink-chip-bg);
  }

  .ink-row-sub {
    flex: 1 1 180px;
    font-size: var(--ink-fs-sm);
    color: var(--ink-sub);
    white-space: normal;
    overflow: visible;
    text-overflow: clip;
    line-height: 1.45;
    word-break: keep-all;
    overflow-wrap: anywhere;
    min-width: 0;
  }

  .ink-row-sub.ink-mono {
    flex: 0 1 auto;
    max-width: 100%;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .ink-row-sub-hover {
    opacity: 0;
    pointer-events: none;
    transition: opacity 100ms ease;
  }

  .ink-row-wrap:hover .ink-row-sub-hover,
  .ink-row-wrap:focus-within .ink-row-sub-hover {
    opacity: 1;
  }

  .ink-row-sub[data-recording='true'] {
    color: var(--ink-accent-text);
    font-size: var(--ink-fs-xs);
  }

  .ink-status-dot {
    width: 6px;
    height: 6px;
    border-radius: 50%;
    flex: none;
  }

  .ink-status-dot[data-status='ok'] {
    background: var(--ink-ok);
  }

  .ink-status-dot[data-status='attn'] {
    background: var(--ink-attn);
  }

  .ink-status-dot[data-status='danger'] {
    background: var(--ink-danger);
  }

  .ink-row-control {
    display: inline-flex;
    align-items: center;
    flex: 0 0 auto;
    margin-left: auto;
    max-width: 100%;
    min-width: 0;
  }

  .ink-row-feedback {
    display: flex;
    align-items: center;
    justify-content: space-between;
    flex-wrap: wrap;
    gap: 6px 10px;
    padding: 0 13px 8px;
    font-size: 11.5px;
  }

  .ink-row-error {
    color: var(--ink-danger-text);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
    min-width: 0;
  }

  .ink-row-warn {
    color: var(--ink-accent-text);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
    min-width: 0;
  }

  .ink-row-note {
    color: var(--ink-sub);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
    min-width: 0;
  }

  .ink-row-suggestions {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    flex-wrap: wrap;
  }

  @container ink-row (max-width: 470px) {
    .ink-row-wrap[data-stack-narrow='true'] .ink-row {
      flex-wrap: wrap;
      padding-top: 7px;
      padding-bottom: 7px;
      row-gap: 6px;
    }

    .ink-row-wrap[data-stack-narrow='true'] .ink-row-label {
      flex: 1 1 auto;
      min-width: 0;
      white-space: normal;
      line-height: 1.35;
    }

    .ink-row-wrap[data-stack-narrow='true'] .ink-row-sub {
      white-space: normal;
      line-height: 1.35;
    }

    .ink-row-wrap[data-stack-narrow='true'] .ink-row-control {
      flex: 1 0 100%;
      width: 100%;
      justify-content: flex-end;
      flex-wrap: wrap;
      gap: 6px;
    }

    .ink-row-error,
    .ink-row-warn,
    .ink-row-note {
      white-space: normal;
      overflow: visible;
      text-overflow: clip;
    }
  }

  @container ink-row (max-width: 430px) {
    .ink-row-label {
      flex: 1 1 0%;
      min-width: 0;
      white-space: normal;
      line-height: 1.35;
    }

    .ink-row-sub {
      max-width: 45%;
    }
  }

  .ink-suggest-label {
    font-size: 11px;
    color: var(--ink-sub);
    white-space: nowrap;
  }

  .ink-suggest-chip {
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

  .ink-suggest-chip:hover {
    border-color: var(--ink-attn);
    color: var(--ink-accent-text);
  }

  .ink-suggest-chip:active {
    opacity: 0.85;
  }

  .ink-row-wrap.is-off > .ink-row,
  .ink-row-wrap.is-off > .ink-row-clickable {
    opacity: 0.56;
  }

  .ink-row-wrap.is-sub-item > .ink-row,
  .ink-row-wrap.is-sub-item > .ink-row-clickable {
    padding-left: 32px;
  }

  .ink-row-wrap.is-sub-item > .ink-row .ink-row-label::before,
  .ink-row-wrap.is-sub-item > .ink-row-clickable .ink-row-label::before {
    content: '└';
    margin-right: 6px;
    color: var(--ink-muted);
    font-size: var(--ink-fs-xs);
  }
</style>
