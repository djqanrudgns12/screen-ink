<script>
  import { tick } from 'svelte';
  import Icon from '../icons/Icon.svelte';
  import { t } from '../i18n/index.svelte.js';

  /**
   * 캡처 선택 툴바 `[저장]` 단추에 붙는 작은 저장 메뉴: `지정 폴더에 저장` · `다른 이름으로 저장…`.
   * 자리는 부모가 `placeSaveMenu`로 정한다(단추 바로 위/아래 6px). ↑↓·Home·End로 옮기고 Enter·Space로 고르며 Esc로 닫는다.
   * @type {{
   *   x?: number,
   *   y?: number,
   *   side?: 'above' | 'below',
   *   arrowX?: number,
   *   designated?: string | null,
   *   designatedTitle?: string,
   *   recent?: string | null,
   *   recentTitle?: string,
   *   designatedKey?: string,
   *   saveAsKey?: string,
   *   onSaveDesignated?: () => void,
   *   onSaveAs?: () => void,
   *   onClose?: () => void,
   *   onHover?: (over: boolean) => void,
   *   boxWidth?: number,
   *   boxHeight?: number,
   * }}
   */
  let {
    x = 0,
    y = 0,
    side = 'above',
    arrowX = 24,
    designated = null,
    designatedTitle = '',
    recent = null,
    recentTitle = '',
    designatedKey = '',
    saveAsKey = '',
    onSaveDesignated = () => {},
    onSaveAs = () => {},
    onClose = () => {},
    onHover = () => {},
    boxWidth = $bindable(0),
    boxHeight = $bindable(0),
  } = $props();

  /** @type {HTMLDivElement | null} */
  let menuEl = $state(null);

  let designatedHint = $derived(designated ?? t('capture.saveMenu.pictures'));
  let saveAsHint = $derived(recent ? t('capture.saveMenu.recent', { folder: recent }) : designatedHint);

  $effect(() => {
    const el = menuEl;
    if (!el) return;
    let alive = true;
    void tick().then(() => {
      if (!alive) return;
      /** @type {HTMLElement | null} */ (el.querySelector('[role="menuitem"]'))?.focus();
    });
    return () => {
      alive = false;
    };
  });

  /** @param {KeyboardEvent} e */
  function handleKeyDown(e) {
    if (e.key === 'Escape') {
      e.preventDefault();
      e.stopPropagation();
      onClose();
      return;
    }
    if (!menuEl) return;
    const items = /** @type {HTMLElement[]} */ ([...menuEl.querySelectorAll('[role="menuitem"]')]);
    if (!items.length) return;
    const idx = items.indexOf(/** @type {HTMLElement} */ (document.activeElement));
    let next = -1;
    if (e.key === 'ArrowDown' || (e.key === 'Tab' && !e.shiftKey)) next = (idx + 1) % items.length;
    else if (e.key === 'ArrowUp' || (e.key === 'Tab' && e.shiftKey)) next = idx <= 0 ? items.length - 1 : idx - 1;
    else if (e.key === 'Home') next = 0;
    else if (e.key === 'End') next = items.length - 1;
    if (next >= 0) {
      e.preventDefault();
      e.stopPropagation();
      items[next].focus();
    } else if (e.key === 'Enter' || e.key === ' ') {
      // 캡처 오버레이의 Enter(복사)·Space로 새지 않게 여기서 끝낸다(단추 click은 브라우저가 낸다)
      e.stopPropagation();
    }
  }

  /** @param {Event} e */
  function stop(e) {
    e.stopPropagation();
  }
</script>

<div
  bind:this={menuEl}
  class="ink-save-menu"
  data-side={side}
  role="menu"
  tabindex="-1"
  aria-label={t('capture.saveMenu.label')}
  style:transform={`translate3d(${x}px, ${y}px, 0)`}
  style:--ink-save-menu-origin={`${arrowX}px ${side === 'above' ? '100%' : '0%'}`}
  bind:offsetWidth={boxWidth}
  bind:offsetHeight={boxHeight}
  onpointerenter={() => onHover(true)}
  onpointerleave={() => onHover(false)}
  onkeydown={handleKeyDown}
  onpointerdown={stop}
  onpointermove={stop}
  onpointerup={stop}
  ondblclick={stop}
  oncontextmenu={(e) => {
    e.preventDefault();
    e.stopPropagation();
  }}
>
  <span class="ink-save-menu-arrow" data-side={side} style:left={`${arrowX}px`} aria-hidden="true"></span>
  <div class="ink-save-menu-body">
    <button
      type="button"
      class="ink-save-menu-item"
      role="menuitem"
      data-action="save-designated"
      title={designatedTitle || undefined}
      onclick={(e) => {
        e.stopPropagation();
        onSaveDesignated();
      }}
    >
      <span class="ink-save-menu-icon is-accent" aria-hidden="true"><Icon name="save" size={15} accent={false} /></span>
      <span class="ink-save-menu-text">
        <span class="ink-save-menu-label">{t('capture.saveMenu.designated')}</span>
        <span class="ink-save-menu-hint">{designatedHint}</span>
      </span>
      {#if designatedKey}<kbd class="ink-save-menu-key">{designatedKey}</kbd>{/if}
    </button>
    <button
      type="button"
      class="ink-save-menu-item"
      role="menuitem"
      data-action="save-as"
      title={recentTitle || designatedTitle || undefined}
      onclick={(e) => {
        e.stopPropagation();
        onSaveAs();
      }}
    >
      <span class="ink-save-menu-icon" aria-hidden="true"><Icon name="folder" size={15} accent={false} /></span>
      <span class="ink-save-menu-text">
        <span class="ink-save-menu-label">{t('capture.saveMenu.saveAs')}</span>
        <span class="ink-save-menu-hint">{saveAsHint}</span>
      </span>
      {#if saveAsKey}<kbd class="ink-save-menu-key">{saveAsKey}</kbd>{/if}
    </button>
  </div>
</div>

<style>
  .ink-save-menu {
    --sm-bg: var(--ink-tb-bg);
    --sm-fg: var(--ink-tb-fg);
    --sm-sub: var(--ink-cw-sub);
    --sm-border: var(--ink-tb-border);
    --sm-hover: var(--ink-tb-hover);

    position: absolute;
    left: 0;
    top: 0;
    min-width: 196px;
    max-width: 280px;
    box-sizing: border-box;
    pointer-events: auto;
    cursor: default;
    will-change: transform;
    z-index: 7;
  }

  .ink-save-menu-body {
    display: flex;
    flex-direction: column;
    gap: 2px;
    padding: 5px;
    border-radius: 14px;
    background: var(--sm-bg);
    color: var(--sm-fg);
    border: 1px solid var(--sm-border);
    box-shadow: var(--ink-tb-shadow);
    backdrop-filter: blur(22px) saturate(1.4);
    -webkit-backdrop-filter: blur(22px) saturate(1.4);
    transform-origin: var(--ink-save-menu-origin, 50% 100%);
    animation: ink-save-menu-in 140ms cubic-bezier(0.2, 0.9, 0.3, 1.25) both;
  }

  @keyframes ink-save-menu-in {
    from {
      opacity: 0;
      transform: scale(0.92);
    }
    to {
      opacity: 1;
      transform: none;
    }
  }

  @media (prefers-reduced-motion: reduce) {
    .ink-save-menu-body {
      animation: none;
    }
  }

  @media (prefers-reduced-transparency: reduce) {
    .ink-save-menu-body {
      --sm-bg: var(--ink-glass-solid);
      backdrop-filter: none;
      -webkit-backdrop-filter: none;
    }
  }

  .ink-save-menu-arrow {
    position: absolute;
    width: 9px;
    height: 9px;
    background: var(--sm-bg);
    border-right: 1px solid var(--sm-border);
    border-bottom: 1px solid var(--sm-border);
    transform: translateX(-50%) rotate(45deg);
    pointer-events: none;
    z-index: 1;
  }

  .ink-save-menu-arrow[data-side='above'] {
    bottom: -4px;
  }

  .ink-save-menu-arrow[data-side='below'] {
    top: -4px;
    transform: translateX(-50%) rotate(225deg);
  }

  .ink-save-menu-item {
    display: flex;
    align-items: center;
    gap: 9px;
    width: 100%;
    min-height: 40px;
    padding: 5px 10px 5px 6px;
    border: 0;
    border-radius: 10px;
    background: transparent;
    color: inherit;
    text-align: left;
    cursor: pointer;
    transition: background-color 110ms ease-out, transform 110ms ease-out;
  }

  .ink-save-menu-item:hover,
  .ink-save-menu-item:focus-visible {
    background: var(--sm-hover);
  }

  .ink-save-menu-item:active {
    transform: scale(0.98);
  }

  .ink-save-menu-item:focus-visible {
    outline: 2px solid var(--ink-accent);
    outline-offset: -1px;
  }

  .ink-save-menu-icon {
    flex: none;
    display: grid;
    place-items: center;
    width: 28px;
    height: 28px;
    border-radius: 8px;
    background: var(--sm-hover);
  }

  .ink-save-menu-icon.is-accent {
    background: var(--ink-accent);
    color: var(--ink-on-accent);
  }

  .ink-save-menu-key {
    flex: none;
    margin-left: auto;
    padding: 2px 6px;
    border-radius: 5px;
    background: var(--sm-hover);
    color: var(--sm-sub);
    font: 500 10.5px/1.2 var(--ink-font-mono, ui-monospace, monospace);
    white-space: nowrap;
  }

  .ink-save-menu-text {
    flex: 1 1 auto;
    display: flex;
    flex-direction: column;
    min-width: 0;
    gap: 1px;
  }

  .ink-save-menu-label {
    font-size: 12.5px;
    font-weight: 600;
    line-height: 1.25;
    white-space: nowrap;
  }

  .ink-save-menu-hint {
    font-size: 10.5px;
    line-height: 1.25;
    color: var(--sm-sub);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
    max-width: 150px;
  }

  @media (prefers-reduced-motion: reduce) {
    .ink-save-menu-item {
      transition: none;
    }
  }
</style>
