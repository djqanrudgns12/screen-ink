<script>
  import { DropdownMenu, Separator } from 'bits-ui';
  import { t } from '../i18n/index.svelte.js';
  import { pullPopoverMenuFocus, resolveMenuKeyAction, resolvePopoverEscape } from '../models/trayMenu.js';

  /**
   * 메뉴 막대 / 작업 표시줄 팝오버 컨테이너(C02-A · Pure Ceramic Slim).
   * - 너비 236pt(글자 크게 256pt), 4슬롯 시맨틱 타이포, macOS 연속 곡률 세라믹 유리 / Windows Class A 세라믹.
   * - ↑↓·←→·Home·End·Enter·Esc·첫 글자(한글 초성/음절·영어) 및 하위 뷰 뒤로가기를 지원한다.
   * @type {{
   *   open?: boolean,
   *   label?: string,
   *   platform?: 'windows' | 'macos',
   *   textScale?: 'normal' | 'large',
   *   inSubView?: boolean,
   *   onBack?: () => void,
   *   onClose?: () => void,
   *   onOpenChange?: (open: boolean) => void,
   *   onOpenSettings?: () => void,
   *   trigger?: import('svelte').Snippet,
   *   header?: import('svelte').Snippet,
   *   footer?: import('svelte').Snippet,
   *   children?: import('svelte').Snippet,
   *   rootEl?: HTMLElement | null,
   *   class?: string,
   * }}
   */
  let {
    open = $bindable(true),
    label = '',
    platform = 'windows',
    textScale = 'normal',
    inSubView = false,
    onBack = undefined,
    onClose = undefined,
    onOpenChange = undefined,
    onOpenSettings = undefined,
    trigger = undefined,
    header = undefined,
    footer = undefined,
    children = undefined,
    rootEl = $bindable(null),
    class: className = '',
  } = $props();

  let menuEl = $state(null);
  let resolvedLabel = $derived(label || t('tray.menu.aria'));

  $effect(() => {
    rootEl = trigger ? null : (open ? menuEl : null);
    return () => {
      rootEl = null;
    };
  });

  // 팝오버 창이 열리거나 초점을 받으면 메뉴로 초점을 옮긴다 — 문서 본문에 초점이 있으면 방향키·Enter·첫 글자가
  // 메뉴 처리기에 닿지 않았다(2026-11-28 Windows 화면 확인 #1). 메뉴 안 항목에 이미 있으면 그대로 둔다.
  $effect(() => {
    if (!open || !menuEl) return;
    const el = menuEl;
    const pull = () => {
      pullPopoverMenuFocus(el, document.activeElement);
    };
    // 창이 다시 보이면(다시 열림) 지난번 항목 초점을 지우고 메뉴에서 새로 시작한다.
    const reopen = () => {
      pullPopoverMenuFocus(el, document.activeElement, { reset: true });
    };
    const onVisibility = () => {
      if (!document.hidden) reopen();
    };
    pull();
    window.addEventListener('focus', reopen);
    document.addEventListener('visibilitychange', onVisibility);
    return () => {
      window.removeEventListener('focus', reopen);
      document.removeEventListener('visibilitychange', onVisibility);
    };
  });

  function handleMenuKeydown(e) {
    if (!menuEl && e.key !== 'Escape' && e.code !== 'Escape') return;

    const nodes = menuEl
      ? /** @type {HTMLElement[]} */ (
          Array.from(menuEl.querySelectorAll('[role="menuitem"], [role="menuitemcheckbox"]'))
        )
      : [];
    const items = nodes.map((el) => ({
      label: el.dataset.menuLabel || el.textContent || '',
      disabled: el.hasAttribute('disabled') || el.getAttribute('aria-disabled') === 'true',
    }));
    const currentIdx = nodes.indexOf(/** @type {HTMLElement} */ (document.activeElement));

    const result = resolveMenuKeyAction(
      {
        key: e.key,
        code: e.code,
        shiftKey: e.shiftKey,
        isComposing: e.isComposing,
        ctrlKey: e.ctrlKey,
        metaKey: e.metaKey,
        altKey: e.altKey,
      },
      items,
      currentIdx,
      { inSubView },
    );

    if (result.type === 'back') {
      e.preventDefault();
      onBack?.();
    } else if (result.type === 'close') {
      e.preventDefault();
      const next = resolvePopoverEscape({ hasTrigger: Boolean(trigger), open });
      open = next.open;
      if (next.notifyOpenChange) onOpenChange?.(false);
      if (
        next.shouldResetFocus &&
        document.activeElement instanceof HTMLElement &&
        menuEl?.contains(document.activeElement)
      ) {
        document.activeElement.blur();
      }
      onClose?.();
    } else if (result.type === 'focus') {
      e.preventDefault();
      nodes[result.index]?.focus();
    } else if (result.type === 'activate') {
      e.preventDefault();
      nodes[result.index]?.click();
    } else if (result.type === 'settings') {
      e.preventDefault();
      onOpenSettings?.();
    }
  }

  function handleWindowKeydown(e) {
    if (!open || trigger || !onOpenSettings) return;
    if (!e.altKey && !e.shiftKey && (e.ctrlKey || e.metaKey) && (e.code === 'Comma' || e.key === ',')) {
      e.preventDefault();
      onOpenSettings();
    }
  }
</script>

<svelte:window onkeydown={handleWindowKeydown} />

{#if trigger}
  <DropdownMenu.Root
    {open}
    onOpenChange={(next) => {
      open = next;
      onOpenChange?.(next);
      if (!next) onClose?.();
    }}
  >
    <DropdownMenu.Trigger>
      {@render trigger()}
    </DropdownMenu.Trigger>
    <DropdownMenu.Portal>
      <DropdownMenu.Content
        class="ink-popover {className}"
        data-platform={platform}
        data-text-scale={textScale}
        aria-label={resolvedLabel}
        sideOffset={6}
      >
        {#if header}
          <div class="ink-popover-head" data-self-role="titleHeader">{@render header()}</div>
          <Separator.Root class="ink-popover-sep" />
        {/if}
        <div class="ink-popover-body">{@render children?.()}</div>
        {#if footer}
          <Separator.Root class="ink-popover-sep ink-popover-sep-foot" />
          <div class="ink-popover-foot" data-self-role="cardGroup">{@render footer()}</div>
        {/if}
      </DropdownMenu.Content>
    </DropdownMenu.Portal>
  </DropdownMenu.Root>
{:else if open}
  <div
    bind:this={menuEl}
    role="menu"
    aria-label={resolvedLabel}
    data-platform={platform}
    data-text-scale={textScale}
    tabindex="-1"
    onkeydown={handleMenuKeydown}
    class="ink-popover ink-popover-open {className}"
  >
    {#if header}
      <div class="ink-popover-head" data-self-role="titleHeader">{@render header()}</div>
      <Separator.Root class="ink-popover-sep" />
    {/if}
    <div class="ink-popover-body">{@render children?.()}</div>
    {#if footer}
      <Separator.Root class="ink-popover-sep ink-popover-sep-foot" />
      <div class="ink-popover-foot" data-self-role="cardGroup">{@render footer()}</div>
    {/if}
  </div>
{/if}

<style>
  /* 라이트(C02-A)·다크(C02-E): 236px 초슬림 세라믹 표면 + OS별 반경/글래스 조율 */
  :global(.ink-popover) {
    width: 236px;
    box-sizing: border-box;
    padding: 8px;
    border-radius: var(--ink-tray-r-shell);
    background: var(--ink-tray-shell-solid);
    color: var(--ink-text);
    box-shadow: var(--ink-tray-glass-shadow);
    font-family: var(--ink-tray-font-label);
    font-size: calc(12px + var(--ink-font-bump));
    letter-spacing: var(--ink-tracking-ko);
    outline: none;
  }

  :global(.ink-popover[data-text-scale='large']) {
    width: 256px;
  }

  :global(.ink-popover[data-platform='macos']) {
    background: var(--ink-tray-shell-mac);
    backdrop-filter: blur(28px) saturate(165%);
    -webkit-backdrop-filter: blur(28px) saturate(165%);
    -webkit-font-smoothing: antialiased;
    -moz-osx-font-smoothing: grayscale;
  }

  :global(.ink-popover[data-platform='windows']) {
    --ink-tray-r-shell: 8px;
    --ink-tray-r-major: 8px;
    --ink-tray-r-tile: 7px;
    --ink-tray-r-chip: 5px;
    background: var(--ink-tray-shell-solid);
    backdrop-filter: none;
    -webkit-backdrop-filter: none;
    font-weight: 500;
  }

  @media (prefers-reduced-transparency: reduce) {
    :global(.ink-popover),
    :global(.ink-popover[data-platform='macos']),
    :global(.ink-popover[data-platform='windows']) {
      background: var(--ink-tray-shell-solid);
      backdrop-filter: none;
      -webkit-backdrop-filter: none;
    }
  }

  .ink-popover-open {
    animation: ink-popover-in 120ms var(--ink-ease);
  }

  @keyframes ink-popover-in {
    from {
      opacity: 0;
    }
    to {
      opacity: 1;
    }
  }

  .ink-popover-head {
    display: flex;
    align-items: center;
    gap: 6px;
    min-height: 24px;
    padding: 0 2px;
  }

  .ink-popover-body {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  .ink-popover-foot {
    display: flex;
    flex-direction: column;
    gap: 0;
  }

  :global(.ink-popover-sep) {
    height: 1px;
    background: var(--ink-tray-sep);
    margin: 5px 2px;
    border: 0;
  }

  :global(.ink-popover-sep-foot) {
    margin: 6px 2px 5px;
  }
</style>
