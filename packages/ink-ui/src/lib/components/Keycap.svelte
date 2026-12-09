<script>
  import { keycaps } from '@screen-ink/client';

  const SYMBOL_KEY_CODES = new Set([0x2325, 0x2318, 0x21e7, 0x2303, 0x232b, 0x23ce, 0x21e5, 0x238b]);
  const isSymbolKey = (k) =>
    typeof k === 'string' && k.length === 1 && SYMBOL_KEY_CODES.has(k.codePointAt(0) ?? 0);

  /**
   * @type {{
   *   label?: string,
   *   keys?: string[],
   *   combo?: string,
   *   platform?: 'windows' | 'macos',
   *   variant?: 'default' | 'focus' | 'waiting' | 'dim' | 'island' | 'hover' | 'ghost' | 'ghost-hero' | 'ghost-dim',
   *   class?: string,
   * }}
   */
  let {
    label = '',
    keys = undefined,
    combo = '',
    platform = 'windows',
    variant = 'default',
    class: className = '',
  } = $props();

  let items = $derived(
    Array.isArray(keys) && keys.length
      ? keys
      : combo
        ? keycaps(combo, platform)
        : label
          ? [label]
          : [],
  );
</script>

{#if items.length > 0}
  <span class="ink-keycaps {className}" data-variant={variant}>
    {#each items as k, i (i)}
      <kbd
        class="ink-kbd ink-mono"
        data-variant={variant}
        data-symbol={isSymbolKey(k) ? 'true' : undefined}
      >{k}</kbd>
    {/each}
  </span>
{/if}

<style>
  .ink-keycaps {
    display: inline-flex;
    align-items: center;
    gap: 3px;
    flex: none;
  }

  .ink-keycaps[data-variant^='ghost'] {
    gap: 1.5px;
  }

  .ink-kbd {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    min-width: 22px;
    height: 22px;
    padding: 0 6px;
    box-sizing: border-box;
    border-radius: var(--ink-r-key);
    font-size: var(--ink-fs-xs);
    font-weight: 500;
    line-height: 1;
    white-space: nowrap;
    color: var(--ink-text-2);
    background: var(--ink-key-bg);
    border: 1px solid var(--ink-key-border);
    box-shadow: var(--ink-key-shadow);
  }

  .ink-kbd[data-variant^='ghost'] {
    min-width: 0;
    height: auto;
    padding: 0;
    border: 0;
    border-radius: 0;
    background: transparent;
    box-shadow: none;
    font-family: var(--ink-tray-font-shortcut);
    font-size: calc(10px + var(--ink-font-bump) * 0.5);
    font-weight: 500;
    letter-spacing: -0.02em;
    color: var(--ink-tray-shortcut-fg);
  }

  .ink-kbd[data-variant='ghost-hero'] {
    color: var(--ink-tray-hero-primary-sub);
    font-size: calc(10.5px + var(--ink-font-bump) * 0.5);
  }

  .ink-kbd[data-variant='ghost-dim'] {
    color: var(--ink-tray-shortcut-fg);
    opacity: 0.45;
  }

  .ink-kbd[data-variant^='ghost'][data-symbol='true'] {
    font-family: var(--ink-tray-font-symbol);
    font-size: 0.94em;
    vertical-align: -0.02em;
  }

  .ink-kbd[data-variant='hover'] {
    background: var(--ink-key-hover-bg);
  }

  .ink-kbd[data-variant='focus'] {
    color: var(--ink-key-on-invert-text);
    background: var(--ink-key-on-invert-bg);
    border-color: var(--ink-key-on-invert-border);
  }

  .ink-kbd[data-variant='waiting'] {
    color: var(--ink-accent-text);
    background: var(--ink-surface);
    border-color: var(--ink-attn);
    animation: ink-breathe 1.4s ease-in-out infinite;
  }

  .ink-kbd[data-variant='dim'] {
    color: var(--ink-muted);
    background: transparent;
    border-color: var(--ink-line-soft);
  }

  .ink-kbd[data-variant='island'] {
    color: var(--ink-island-text-2);
    background: var(--ink-island-key-bg);
    border-color: transparent;
    border-radius: 5px;
    height: 18px;
    padding: 0 6px;
  }
</style>
