<script>
  import { RadioGroup } from 'bits-ui';

  /**
   * @typedef {{ value: string | number, label: string, count?: number }} SegmentOption
   * @type {{
   *   options: SegmentOption[],
   *   value?: string | number,
   *   label?: string,
   *   mono?: boolean,
   *   compact?: boolean,
   *   wrap?: boolean,
   *   disabled?: boolean,
   *   onChange?: (value: any) => void | boolean | Promise<boolean | void>,
   *   class?: string,
   * }}
   */
  let {
    options = [],
    value = $bindable(''),
    label = '',
    mono = false,
    compact = false,
    wrap = false,
    disabled = false,
    onChange = undefined,
    class: className = '',
  } = $props();

  let strValue = $derived(String(value));

  async function handleChange(next) {
    const found = options.find((o) => String(o.value) === next);
    const resolved = found ? found.value : next;
    const previous = value;
    value = resolved;
    const result = onChange?.(resolved);
    if (!result || typeof result.then !== 'function') return;
    // 바꾸기가 실패했다고 알려 오면(false·거부), 그 사이 다른 값으로 바뀌지 않았을 때만 이전 선택으로 되돌린다.
    let ok = true;
    try {
      ok = (await result) !== false;
    } catch {
      ok = false;
    }
    if (!ok && value === resolved) value = previous;
  }
</script>

<RadioGroup.Root
  value={strValue}
  onValueChange={handleChange}
  orientation="horizontal"
  {disabled}
  aria-label={label || undefined}
  class="ink-seg {mono ? 'ink-mono' : ''} {compact ? 'is-compact' : ''} {wrap ? 'is-wrap' : ''} {className}"
>
  {#each options as opt (String(opt.value))}
    <RadioGroup.Item
      value={String(opt.value)}
      class="ink-seg-item ink-focus"
    >
      <span>{opt.label}</span>
      {#if opt.count !== undefined}
        <span class="ink-seg-count ink-mono">{opt.count}</span>
      {/if}
    </RadioGroup.Item>
  {/each}
</RadioGroup.Root>

<style>
  :global(.ink-seg) {
    display: inline-flex;
    align-items: center;
    flex-wrap: wrap;
    max-width: 100%;
    box-sizing: border-box;
    padding: var(--ink-seg-pad);
    gap: var(--ink-seg-gap);
    border-radius: var(--ink-r-seg);
    background: var(--ink-seg-bg);
    box-shadow: var(--ink-seg-ring);
    border: 1px solid var(--ink-card-border);
    background-clip: padding-box;
    flex: 0 1 auto;
  }

  :global(.ink-seg.is-wrap) {
    justify-content: flex-start;
  }

  :global(.ink-seg.is-wrap .ink-seg-item::before) {
    display: none;
  }

  :global(.ink-seg-item) {
    position: relative;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: 5px;
    min-height: var(--ink-seg-item-h);
    padding: 4px 11px;
    border: 0;
    border-radius: var(--ink-r-seg-item);
    background: transparent;
    color: var(--ink-sub);
    font-family: inherit;
    font-size: var(--ink-fs-sm);
    font-weight: 500;
    line-height: 1.2;
    white-space: nowrap;
    cursor: pointer;
    transition:
      background-color var(--ink-t-fast) var(--ink-ease),
      color var(--ink-t-fast) var(--ink-ease),
      box-shadow var(--ink-t-fast) var(--ink-ease);
  }

  :global(.ink-seg-item + .ink-seg-item::before) {
    content: '';
    position: absolute;
    left: -1px;
    top: 50%;
    width: 1px;
    height: 12px;
    transform: translateY(-50%);
    background: var(--ink-seg-sep);
    pointer-events: none;
    transition: opacity var(--ink-t-fast) var(--ink-ease);
  }

  :global(.ink-seg-item[data-state='checked']::before),
  :global(.ink-seg-item[data-state='checked'] + .ink-seg-item::before) {
    opacity: 0;
  }

  :global(.ink-seg-item:hover:not([data-state='checked'])) {
    color: var(--ink-text);
  }

  :global(.ink-seg-item[data-state='checked']) {
    background: var(--ink-seg-active-bg);
    color: var(--ink-seg-active-text);
    box-shadow: var(--ink-seg-active-shadow);
    font-weight: 600;
  }

  :global(.ink-seg-item:active) {
    opacity: 0.85;
  }

  .ink-seg-count {
    font-size: var(--ink-fs-xs);
    color: var(--ink-sub);
  }

  :global(.ink-seg-item[data-state='checked']) .ink-seg-count {
    color: var(--ink-accent-text);
  }

  :global(.ink-seg.is-compact .ink-seg-item) {
    padding: 3px 8px;
    font-size: var(--ink-fs-xs);
  }

  :global(.ink-seg[data-disabled]) {
    opacity: 0.45;
  }

  :global(.ink-seg[data-disabled] .ink-seg-item) {
    cursor: not-allowed;
  }
</style>
