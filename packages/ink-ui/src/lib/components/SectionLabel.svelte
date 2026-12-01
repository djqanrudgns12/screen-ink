<script>
  /**
   * @type {{
   *   title: string,
   *   tag?: string,
   *   actionLabel?: string,
   *   onAction?: () => void,
   *   class?: string,
   * }}
   */
  let {
    title,
    tag = '',
    actionLabel = '',
    onAction = undefined,
    class: className = '',
  } = $props();
</script>

<div class="ink-section-label {className}">
  <span class="ink-section-title">
    {title}
    {#if tag}
      <span class="ink-section-tag ink-mono">{tag}</span>
    {/if}
  </span>
  {#if actionLabel && onAction}
    <button type="button" class="ink-section-action ink-focus" onclick={onAction}>
      {actionLabel}
    </button>
  {/if}
</div>

<style>
  .ink-section-label {
    display: flex;
    align-items: baseline;
    justify-content: space-between;
    margin: 0 2px 8px;
    gap: 8px;
  }

  .ink-section-title {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    font-size: var(--ink-fs-md);
    font-weight: 600;
    letter-spacing: -0.01em;
    color: var(--ink-text-2);
    white-space: nowrap;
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
