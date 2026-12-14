<script>
  import { untrack } from 'svelte';
  import { t } from '../i18n/index.svelte.js';
  import { docToView } from '../ink/coords.js';
  import { resolveInkColor } from '../ink/canvasRender.js';
  import { BASIC_COLORS } from '../models/palette.js';

  /**
   * 단일 ElementItem 선택 시 요소 위/아래에 뜨는 플로팅 빠른 도구 막대.
   * @type {{
   *   engine: import('../ink/inkEngine.js').InkEngine,
   *   item: any,
   *   selectionBox: { x: number, y: number, w: number, h: number } | null,
   *   view: { s: number, tx: number, ty: number },
   *   viewport: { w: number, h: number },
   *   background?: string,
   *   autoInkColor?: boolean,
   *   attribution?: { spdx: string, author: string, sourceUrl: string, requiresUserAttribution: boolean, modifiedNote: string } | null,
   *   onCopyAttribution?: (creditText: string) => void,
   *   onTextFocusChange?: (focused: boolean) => void,
   *   onHover?: (over: boolean) => void,
   * }}
   */
  let {
    engine,
    item,
    selectionBox,
    view,
    viewport,
    background = 'frame',
    autoInkColor = true,
    attribution = null,
    onCopyAttribution = () => {},
    onTextFocusChange = () => {},
    onHover = () => {},
  } = $props();

  let composing = $state(false);
  let barEl = $state(/** @type {HTMLDivElement | null} */ (null));

  let hasEditableText = $derived(
    item?.assetKind === 'parametric'
      && ['badge-num', 'speech-bubble', 'thought-bubble', 'callout-box', 'sticky-note', 'ribbon-banner', 'stamp-mark'].includes(item?.params?.tpl),
  );

  let creditText = $derived.by(() => {
    if (!attribution?.requiresUserAttribution) return '';
    return `${attribution.author} (${attribution.spdx}, ${attribution.sourceUrl}) — ${attribution.modifiedNote}`;
  });

  let pos = $derived.by(() => {
    if (!selectionBox || !viewport?.w) return { x: 16, y: 16, visible: false };
    const tl = docToView(selectionBox.x, selectionBox.y, view);
    const br = docToView(selectionBox.x + selectionBox.w, selectionBox.y + selectionBox.h, view);
    const estW = barEl?.offsetWidth || (hasEditableText ? 420 : 280);
    const estH = barEl?.offsetHeight || 40;
    const cx = (tl.x + br.x) / 2;
    const x = Math.max(8, Math.min(viewport.w - estW - 8, cx - estW / 2));
    const aboveY = tl.y - estH - 12;
    const belowY = br.y + 12;
    const y = aboveY >= 8 ? aboveY : Math.min(viewport.h - estH - 8, belowY);
    return { x, y, visible: true };
  });

  let visible = $derived(Boolean(item && pos.visible));
  $effect(() => {
    if (!visible) onTextFocusChange(false);
    return () => {
      onTextFocusChange(false);
    };
  });
  // 막대가 사라질 때(✕ 삭제·Del·선택 해제·언마운트)는 커서가 위에 있어도 pointerleave가 오지 않는다 — 호버를 직접 거둔다.
  $effect(() => {
    if (!visible) {
      untrack(() => onHover(false));
      return;
    }
    return () => untrack(() => onHover(false));
  });

  /** @param {Event} e */
  function stop(e) {
    e.stopPropagation();
  }

  /** @param {string} code */
  function setItemColor(code) {
    if (!item?.id) return;
    engine.updateElementProps?.(item.id, { color: code });
  }

  function cycleOpacity() {
    if (!item?.id) return;
    const cur = Number(item.opacity ?? 1);
    const next = cur > 0.85 ? 0.72 : cur > 0.55 ? 0.45 : 1;
    engine.updateElementProps?.(item.id, { opacity: next });
  }

  function cycleStyle() {
    if (!item?.id || !item.params) return;
    const styles = ['filled', 'double', 'paren-badge', 'tag', 'bubble-tag', 'ribbon'];
    const cur = styles.indexOf(item.params.style || 'filled');
    const next = styles[(cur + 1) % styles.length];
    engine.updateElementProps?.(item.id, { params: { ...item.params, style: next } });
  }

  /** @param {Event} e */
  function onTextInput(e) {
    if (composing || !item?.id || !item.params) return;
    const val = /** @type {HTMLInputElement} */ (e.currentTarget).value;
    engine.updateElementProps?.(item.id, { params: { ...item.params, text: val } });
  }

  async function copyCredit() {
    if (!creditText) return;
    try {
      await navigator.clipboard?.writeText(creditText);
    } catch {
      // 클립보드 권한 없는 테스트 환경 폴백
    }
    onCopyAttribution(creditText);
  }
</script>

{#if item && pos.visible}
  <!-- svelte-ignore a11y_click_events_have_key_events -->
  <div
    bind:this={barEl}
    class="ink-el-minibar"
    role="toolbar"
    aria-label={t('elements.mini.barLabel')}
    tabindex="-1"
    style:left={`${pos.x}px`}
    style:top={`${pos.y}px`}
    onpointerdown={stop}
    onpointermove={(e) => {
      onHover(true);
      stop(e);
    }}
    onpointerup={stop}
    onpointerenter={() => onHover(true)}
    onpointerleave={() => onHover(false)}
    onclick={stop}
    ondblclick={stop}
  >
    {#if item.recolorable}
      <div class="ink-el-colors" role="group" aria-label={t('elements.mini.color')}>
        {#each BASIC_COLORS as c (c.code)}
          {@const hex = resolveInkColor(c.code, background, { minimalSafeOnly: !autoInkColor })}
          <button
            type="button"
            class="ink-el-dot"
            class:active={item.color === c.code}
            data-color={c.code}
            aria-label={t(c.labelKey)}
            title={t(c.labelKey)}
            style:background={hex}
            onclick={() => setItemColor(c.code)}
          ></button>
        {/each}
      </div>
      <span class="ink-el-sep" aria-hidden="true"></span>
    {/if}

    {#if hasEditableText}
      <input
        type="text"
        class="ink-el-text-input"
        value={item.params?.text ?? ''}
        aria-label={t('elements.mini.textLabel')}
        maxlength={40}
        onfocus={() => onTextFocusChange(true)}
        onblur={() => onTextFocusChange(false)}
        oncompositionstart={() => { composing = true; }}
        oncompositionend={(e) => {
          composing = false;
          onTextInput(e);
        }}
        oninput={onTextInput}
        onkeydown={(e) => {
          e.stopPropagation();
          if (e.key === 'Enter' || e.key === 'Escape') {
            /** @type {HTMLInputElement} */ (e.currentTarget).blur();
          }
        }}
      />
      <button
        type="button"
        class="ink-el-btn"
        onclick={cycleStyle}
        title={t('elements.mini.styleLabel')}
        aria-label={t('elements.mini.styleLabel')}
      >
        {item.params?.style === 'double'
          ? '□'
          : item.params?.style === 'paren-badge'
            ? '()'
            : item.params?.style === 'tag'
              ? '◒'
              : item.params?.style === 'bubble-tag'
                ? '[]'
                : item.params?.style === 'ribbon'
                  ? '='
                  : '■'}
      </button>
      <span class="ink-el-sep" aria-hidden="true"></span>
    {/if}

    <button
      type="button"
      class="ink-el-btn"
      title={t('elements.mini.opacity')}
      aria-label={t('elements.mini.opacity')}
      onclick={cycleOpacity}
    >
      {Math.round(Number(item.opacity ?? 1) * 100)}%
    </button>

    <button
      type="button"
      class="ink-el-btn"
      title={t('elements.mini.bringFront')}
      aria-label={t('elements.mini.bringFront')}
      onclick={() => engine.reorderSelected('front')}
    >
      ↑
    </button>
    <button
      type="button"
      class="ink-el-btn"
      title={t('elements.mini.sendBack')}
      aria-label={t('elements.mini.sendBack')}
      onclick={() => engine.reorderSelected('back')}
    >
      ↓
    </button>
    <button
      type="button"
      class="ink-el-btn"
      title={t('elements.mini.duplicate')}
      aria-label={t('elements.mini.duplicate')}
      onclick={() => {
        if (engine.duplicateSelected()) engine.notify();
      }}
    >
      +
    </button>
    <button
      type="button"
      class="ink-el-btn danger"
      title={t('elements.mini.delete')}
      aria-label={t('elements.mini.delete')}
      onclick={() => {
        if (engine.deleteSelected()) engine.notify();
      }}
    >
      ✕
    </button>

    {#if attribution?.requiresUserAttribution}
      <span class="ink-el-sep" aria-hidden="true"></span>
      <button
        type="button"
        class="ink-el-btn ccby"
        title={t('elements.ccby.tooltip', { author: attribution.author })}
        onclick={copyCredit}
      >
        {t('elements.mini.copyAttribution')}
      </button>
    {/if}
  </div>
{/if}

<style>
  .ink-el-minibar {
    position: absolute;
    z-index: 60;
    display: inline-flex;
    align-items: center;
    gap: 4px;
    padding: 4px 8px;
    border-radius: var(--ink-r-island);
    background: var(--ink-toast-bg);
    color: var(--ink-toast-text);
    border: 1px solid var(--ink-toast-border);
    box-shadow: var(--ink-toast-shadow);
    font-family: var(--ink-font-body);
    font-size: var(--ink-fs-xs);
    pointer-events: auto;
    user-select: none;
  }
  .ink-el-colors {
    display: inline-flex;
    align-items: center;
    gap: 4px;
  }
  .ink-el-dot {
    width: 14px;
    height: 14px;
    border-radius: var(--ink-r-island);
    border: 1.5px solid var(--ink-toast-hex-swatch-ring);
    cursor: pointer;
    padding: 0;
    transition: transform var(--ink-t-fast) var(--ink-ease);
  }
  .ink-el-dot.active {
    transform: scale(1.22);
    outline: 2px solid var(--ink-accent);
    outline-offset: 1px;
  }
  .ink-el-sep {
    width: 1px;
    height: 16px;
    background: var(--ink-toast-border);
    margin: 0 2px;
  }
  .ink-el-text-input {
    width: 88px;
    height: 24px;
    padding: 0 6px;
    border-radius: var(--ink-r-key);
    border: 1px solid var(--ink-toast-border);
    background: var(--ink-island-key-bg);
    color: var(--ink-island-text);
    font-size: var(--ink-fs-xs);
  }
  .ink-el-btn {
    height: 24px;
    min-width: 24px;
    padding: 0 6px;
    border-radius: var(--ink-r-key);
    border: none;
    background: var(--ink-toast-cta-ghost-bg);
    color: var(--ink-toast-cta-ghost-text);
    font-size: var(--ink-fs-xs);
    cursor: pointer;
  }
  .ink-el-btn:hover {
    background: var(--ink-toast-cta-ghost-hover-bg);
  }
  .ink-el-btn.danger:hover {
    background: var(--ink-toast-cta-danger-bg);
    color: var(--ink-island-danger);
  }
  .ink-el-btn.ccby {
    color: var(--ink-island-accent-text);
  }
</style>
