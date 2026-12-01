<script>
  import { locale, t } from '../i18n/index.svelte.js';
  import { formatComboReadable } from '../models/shortcutDisplay.js';
  import { parseInlineKbd } from '../models/inlineKbd.js';

  /**
   * Group 안 한 줄(라벨 · 보조 설명 · 컨트롤) + 인라인 키캡 · 하위 안내선 · 단축키 입력 상태 지원.
   * @type {{
   *   label: string,
   *   sub?: string,
   *   subLead?: string,
   *   subCode?: string,
   *   subTitle?: string,
   *   hoverSub?: string,
   *   subMono?: boolean,
   *   compact?: boolean,
   *   status?: '' | 'ok' | 'attn' | 'danger',
   *   later?: boolean,
   *   danger?: boolean,
   *   recording?: boolean,
   *   shaking?: boolean,
   *   clickable?: boolean,
   *   stackOnNarrow?: boolean,
   *   settingId?: string,
   *   off?: boolean,
   *   subItem?: boolean,
   *   badge?: string,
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
    subLead = '',
    subCode = '',
    subTitle = '',
    hoverSub = '',
    subMono = false,
    compact = false,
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
  let subParts = $derived(sub ? parseInlineKbd(sub) : []);

  function handleKeydown(e) {
    if (!clickable || !onclick) return;
    if (e.key === 'Enter' || e.key === ' ') {
      e.preventDefault();
      onclick();
    }
  }
</script>

{#snippet rowContent()}
  <div class="ink-row-main">
    <div class="ink-row-head">
      <span class="ink-row-label" data-danger={danger ? 'true' : undefined}>
        {label}
        {#if badge}
          <span class="ink-later-tag ink-mono">{badge}</span>
        {:else if later}
          <span class="ink-later-tag">{t('common.later')}</span>
        {/if}
      </span>
      {#if status}
        <span class="ink-status-dot" data-status={status} aria-hidden="true"></span>
      {/if}
      {#if !sub && !subLead && !subCode && hoverSub}
        <span class="ink-row-sub-inline ink-row-sub-hover">{hoverSub}</span>
      {/if}
    </div>

    {#if subLead || subCode}
      <div class="ink-row-sub ink-row-sub-split" title={subTitle || subCode || undefined}>
        {#if subLead}
          <span class="ink-sub-lead">{subLead}</span>
        {/if}
        {#if subCode}
          <span class="ink-sub-code ink-mono">{subCode}</span>
        {/if}
      </div>
    {:else if sub}
      <span
        class="ink-row-sub {subMono ? 'ink-mono' : ''}"
        title={subTitle || (subMono ? sub : undefined)}
        data-recording={recording ? 'true' : undefined}
      >
        {#each subParts as part, idx (idx)}
          {#if part.kind === 'kbd'}
            <kbd class="ink-inline-kbd">{part.text}</kbd>
          {:else}
            {part.text}
          {/if}
        {/each}
      </span>
    {/if}
  </div>

  <div class="ink-row-control">
    {@render children?.()}
  </div>
{/snippet}

<div
  class="ink-row-wrap {className}"
  class:is-off={off}
  class:is-sub-item={subItem}
  class:is-compact={compact}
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
      {@render rowContent()}
    </div>
  {:else}
    <div class="ink-row">
      {@render rowContent()}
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
    position: relative;
    container: ink-row / inline-size;
    transition: background-color var(--ink-t-fast) var(--ink-ease);
  }

  :global(.ink-row-wrap) + .ink-row-wrap::before {
    content: '';
    position: absolute;
    left: 16px;
    right: 16px;
    top: 0;
    height: 1px;
    background: var(--ink-row-divider);
    pointer-events: none;
  }

  :global(.ink-row-wrap.is-sub-item) + .ink-row-wrap::before,
  :global(.ink-row-wrap) + .ink-row-wrap.is-sub-item::before {
    left: 28px;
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
    justify-content: space-between;
    gap: 16px;
    min-height: 46px;
    padding: 11px 16px;
    font-size: var(--ink-fs-base);
    color: var(--ink-text);
    box-sizing: border-box;
  }

  .ink-row-wrap.is-compact > .ink-row,
  .ink-row-wrap.is-compact > .ink-row-clickable {
    min-height: 42px;
    padding: 9px 16px;
    gap: 12px;
  }

  .ink-row-clickable {
    cursor: pointer;
  }

  /* Group overflow:hidden에 초점 테두리가 잘리지 않도록 inset 링 사용 */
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

  .ink-row-main {
    display: flex;
    flex-direction: column;
    gap: 2px;
    flex: 1 1 180px;
    min-width: 0;
  }

  .ink-row-head {
    display: flex;
    align-items: center;
    gap: 8px;
    min-width: 0;
    flex-wrap: wrap;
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
    word-break: keep-all;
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
    border: 1px solid var(--ink-card-border);
  }

  .ink-row-sub {
    display: block;
    font-size: var(--ink-fs-sm);
    color: var(--ink-sub);
    white-space: normal;
    line-height: 1.45;
    word-break: keep-all;
    overflow-wrap: anywhere;
    min-width: 0;
  }

  .ink-row-sub.ink-mono {
    max-width: 100%;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .ink-row-sub-split {
    display: flex;
    align-items: baseline;
    flex-wrap: wrap;
    gap: 4px 8px;
  }

  .ink-sub-lead {
    font-size: var(--ink-fs-sm);
    color: var(--ink-sub);
    word-break: keep-all;
  }

  .ink-sub-code {
    font-size: var(--ink-fs-xs);
    color: var(--ink-text-2);
    max-width: 100%;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .ink-row-sub-inline {
    font-size: var(--ink-fs-xs);
    color: var(--ink-sub);
    white-space: nowrap;
  }

  .ink-row-sub-hover {
    opacity: 0;
    pointer-events: none;
    transition: opacity var(--ink-t-fast) var(--ink-ease);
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
    gap: 8px;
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
    padding: 0 16px 10px;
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
      padding-top: 10px;
      padding-bottom: 10px;
      row-gap: 8px;
    }

    .ink-row-wrap[data-stack-narrow='true'] .ink-row-main {
      flex: 1 1 100%;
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
    padding-left: 28px;
  }

  .ink-row-wrap.is-sub-item > .ink-row-feedback {
    padding-left: 28px;
  }

  .ink-row-wrap.is-sub-item::after {
    content: '';
    position: absolute;
    left: 16px;
    top: 10px;
    bottom: 10px;
    width: 2px;
    border-radius: 99px;
    background: var(--ink-line-strong);
    pointer-events: none;
  }
</style>
