<script>
  import { Switch as BitsSwitch } from 'bits-ui';

  /**
   * @type {{
   *   checked?: boolean,
   *   disabled?: boolean,
   *   label?: string,
   *   ariaLabel?: string,
   *   onCheckedChange?: (checked: boolean) => void,
   *   class?: string,
   * }}
   */
  let {
    checked = false,
    disabled = false,
    label = '',
    ariaLabel = '',
    onCheckedChange = undefined,
    class: className = '',
  } = $props();

  function handleChange(next) {
    if (next !== Boolean(checked)) {
      onCheckedChange?.(next);
    }
  }
</script>

<BitsSwitch.Root
  bind:checked={() => Boolean(checked), handleChange}
  {disabled}
  aria-label={label || ariaLabel || undefined}
  class="ink-switch ink-focus {className}"
>
  <BitsSwitch.Thumb class="ink-switch-thumb" />
</BitsSwitch.Root>

<style>
  :global(.ink-switch) {
    position: relative;
    display: inline-flex;
    align-items: center;
    width: 38px;
    height: 22px;
    padding: 2px;
    box-sizing: border-box;
    border: 0;
    border-radius: 999px;
    background: var(--ink-switch-off-bg);
    cursor: pointer;
    flex: none;
    transition: background-color 150ms cubic-bezier(0.25, 0.9, 0.35, 1);
  }

  :global(.ink-switch[data-state='checked']) {
    background: var(--ink-switch-on-bg);
  }

  :global(.ink-switch:disabled) {
    opacity: 0.45;
    cursor: not-allowed;
  }

  :global(.ink-switch-thumb) {
    display: block;
    width: 18px;
    height: 18px;
    border-radius: 50%;
    background: var(--ink-switch-off-thumb);
    box-shadow: var(--ink-shadow-thumb);
    transform: translateX(0);
    transition:
      transform 150ms cubic-bezier(0.25, 0.9, 0.35, 1),
      background-color 150ms cubic-bezier(0.25, 0.9, 0.35, 1);
  }

  :global(.ink-switch[data-state='checked'] .ink-switch-thumb) {
    transform: translateX(16px);
    background: var(--ink-switch-on-thumb);
    box-shadow: var(--ink-shadow-thumb);
  }
</style>
