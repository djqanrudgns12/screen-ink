<script>
  /**
   * 그룹 위 섹션 제목. 아이콘 · 제목 · 모노 태그 · 우측 보조 슬롯을 일관되게 정렬한다.
   */
  import Icon from '../icons/Icon.svelte';

  let {
    title,
    icon = '',
    tag = '',
    actionLabel = '',
    onAction = undefined,
    right = undefined,
    class: className = '',
  } = $props();
</script>

<div class="ink-section-label {className}">
  <span class="ink-section-title">
    {#if icon}
      <span class="ink-section-icon" aria-hidden="true">
        <Icon name={icon} size={14} />
      </span>
    {/if}
    <span>{title}</span>
    {#if tag}
      <span class="ink-section-tag ink-mono">{tag}</span>
    {/if}
  </span>
  {#if right}
    <div class="ink-section-right">
      {@render right()}
    </div>
  {:else if actionLabel && onAction}
    <button type="button" class="ink-section-action ink-focus" onclick={onAction}>
      {actionLabel}
    </button>
  {/if}
</div>

<style>
  .ink-section-label {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
    margin: 12px 2px -4px;
  }

  .ink-section-label:first-child {
    margin-top: 2px;
  }

  .ink-section-title {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    min-width: 0;
    font-size: var(--ink-fs-section);
    font-weight: 600;
    letter-spacing: -0.01em;
    color: var(--ink-text-2);
    white-space: nowrap;
  }

  .ink-section-icon {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    color: var(--ink-sub);
    flex: none;
  }

  .ink-section-tag {
    display: inline-flex;
    align-items: center;
    height: 18px;
    padding: 0 6px;
    border-radius: 5px;
    background: var(--ink-chip-bg);
    border: 1px solid var(--ink-card-border);
    font-size: var(--ink-fs-xs);
    font-weight: 500;
    color: var(--ink-sub);
  }

  .ink-section-right {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    flex: none;
  }

  .ink-section-action {
    border: 0;
    background: none;
    padding: 2px 4px;
    border-radius: 5px;
    font-family: inherit;
    font-size: var(--ink-fs-sm);
    font-weight: 500;
    color: var(--ink-accent-text);
    white-space: nowrap;
    cursor: pointer;
  }

  .ink-section-action:hover {
    text-decoration: underline;
  }

  .ink-section-action:active {
    opacity: 0.85;
  }
</style>
