<script>
  import { Dialog } from 'bits-ui';
  import { t } from '../i18n/index.svelte.js';

  /**
   * 가운데 확인 시트(bits-ui Dialog 기반). 위험 단추는 3초 뒤 활성(10 §5).
   * @type {{
   *   open?: boolean,
   *   title: string,
   *   description?: string,
   *   confirmLabel?: string,
   *   cancelLabel?: string,
   *   confirmDisabled?: boolean,
   *   width?: 'sm' | 'md',
   *   danger?: boolean,
   *   dangerDelaySeconds?: number,
   *   onConfirm?: () => void,
   *   onCancel?: () => void,
   *   onOpenChange?: (open: boolean) => void,
   *   children?: import('svelte').Snippet,
   * }}
   */
  let {
    open = $bindable(false),
    title,
    description = '',
    confirmLabel = undefined,
    cancelLabel = undefined,
    confirmDisabled = false,
    width = 'sm',
    danger = false,
    dangerDelaySeconds = 3,
    onConfirm = undefined,
    onCancel = undefined,
    onOpenChange = undefined,
    children = undefined,
  } = $props();

  let resolvedConfirmLabel = $derived(confirmLabel === undefined ? t('common.confirm') : confirmLabel);
  let resolvedCancelLabel = $derived(cancelLabel === undefined ? t('common.cancel') : cancelLabel);

  let remaining = $state(0);

  $effect(() => {
    if (!open || !danger || dangerDelaySeconds <= 0) {
      remaining = 0;
      return;
    }
    remaining = dangerDelaySeconds;
    const timer = setInterval(() => {
      remaining = Math.max(0, remaining - 1);
      if (remaining === 0) clearInterval(timer);
    }, 1000);
    return () => clearInterval(timer);
  });

  function handleOpenChange(next) {
    open = next;
    onOpenChange?.(next);
    if (!next) onCancel?.();
  }

  function handleConfirm() {
    if (confirmDisabled || (danger && remaining > 0)) return;
    onConfirm?.();
    open = false;
    onOpenChange?.(false);
  }
</script>

<Dialog.Root {open} onOpenChange={handleOpenChange}>
  <Dialog.Portal>
    <Dialog.Overlay class="ink-sheet-overlay" />
    <Dialog.Content class="ink-sheet-content" data-width={width}>
      <Dialog.Title class="ink-sheet-title">{title}</Dialog.Title>
      {#if description}
        <Dialog.Description class="ink-sheet-desc">{description}</Dialog.Description>
      {/if}
      {#if children}
        <div class="ink-sheet-body">
          {@render children()}
        </div>
      {/if}
      <div class="ink-sheet-footer">
        <Dialog.Close class="ink-btn ink-focus">
          {resolvedCancelLabel}
        </Dialog.Close>
        {#if resolvedConfirmLabel}
          <button
            type="button"
            class="ink-btn ink-focus"
            class:is-danger={danger}
            class:is-primary={!danger}
            disabled={confirmDisabled || (danger && remaining > 0)}
            onclick={handleConfirm}
          >
            {resolvedConfirmLabel}{#if danger && remaining > 0} <span class="ink-mono">({remaining})</span>{/if}
          </button>
        {/if}
      </div>
    </Dialog.Content>
  </Dialog.Portal>
</Dialog.Root>

<style>
  :global(.ink-sheet-overlay) {
    position: fixed;
    inset: 0;
    z-index: 60;
    background: var(--ink-sheet-scrim);
  }

  :global(.ink-sheet-content) {
    container-type: inline-size;
    position: fixed;
    inset: 14px;
    margin: auto;
    height: fit-content;
    z-index: 61;
    width: min(380px, calc(100vw - 28px));
    width: min(380px, calc(100dvw - 28px));
    max-height: calc(100vh - 28px);
    max-height: calc(100dvh - 28px);
    box-sizing: border-box;
    padding: 20px 22px 18px;
    border-radius: var(--ink-r-window);
    border: 1px solid var(--ink-card-border);
    background: var(--ink-surface);
    color: var(--ink-text);
    box-shadow: var(--ink-shadow-window);
    font-family: var(--ink-font-sans);
    display: flex;
    flex-direction: column;
    outline: none;
  }

  :global(.ink-sheet-content[data-width='md']) {
    width: min(440px, calc(100vw - 28px));
    width: min(440px, calc(100dvw - 28px));
  }

  :global(.ink-sheet-title) {
    flex: none;
    margin: 0;
    font-family: var(--ink-font-display);
    font-size: 16px;
    font-weight: 700;
    letter-spacing: -0.02em;
    color: var(--ink-text);
  }

  :global(.ink-sheet-desc) {
    flex: none;
    margin: 8px 0 0;
    font-size: 13px;
    line-height: 1.5;
    color: var(--ink-text-2);
  }

  .ink-sheet-body {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    overscroll-behavior: contain;
    margin-top: 14px;
  }

  .ink-sheet-footer {
    flex: none;
    margin-top: 18px;
    display: flex;
    justify-content: flex-end;
    flex-wrap: wrap;
    gap: 8px;
  }
</style>
