<script>
  import { onDestroy, untrack } from 'svelte';
  import { t } from '../i18n/index.svelte.js';
  import { docToView, normalizeEventTimestamp } from '../ink/coords.js';
  import { TEXT_LINE_HEIGHT } from '../ink/inkEngine.js';
  import { resolveInkColor } from '../ink/canvasRender.js';
  import {
    nextTextAlign,
    normalizeTextAlign,
    normalizeTextBgStyle,
    placeTextActionBar,
    resolveTextEditorAppearance,
  } from '../ink/textStyle.js';
  import { DEFAULT_FONT_FAMILY, DEFAULT_FONT_WEIGHT, buildFontFamilyStack, normalizeFontWeight } from '../models/fontPicker.js';
  import { formatComboReadable, primaryShortcut } from '../models/shortcutDisplay.js';

  /**
   * 판서(DrawCanvas)·캡처 주석(AnnotateLayer)이 공용으로 쓰는 인라인 텍스트 편집기 + 플로팅 빠른 도구 막대.
   * - 편집 중: WYSIWYG 배지/외곽선/정렬 미리보기, 자동 축소·확장 크기 측정, 포커스·IME 유지 드래그 이동 그립.
   * - 선택 중: 편집 · 스타일(일반/외곽선/배지) · 정렬 · 복제 · 삭제 빠른 버튼(모두 Undo/Redo 지원).
   * - 리사이즈 중: 실시간 포인트(pt) 배지 표시.
   * @type {{
   *   engine: import('../ink/inkEngine.js').InkEngine,
   *   editing: import('../ink/inkEngine.js').InkEngine['editing'],
   *   selectedText: import('../ink/inkEngine.js').TextItem | null,
   *   selectionBox: import('../ink/inkEngine.js').Rect | null,
   *   view: { s: number, tx: number, ty: number },
   *   viewport: { w: number, h: number },
   *   background?: import('../ink/inkEngine.js').InkBackground,
   *   autoInkColor?: boolean,
   *   activeFont?: string,
   *   activeWeight?: number,
   *   platform?: 'windows' | 'macos',
   *   gestureKind?: string | null,
   *   resizingFontPx?: number | null,
   *   hideBar?: boolean,
   *   focusDetail?: 'draw-text' | 'annot-text',
   *   stopKeyPropagation?: boolean,
   *   ariaLabel?: string,
   *   avoidRects?: ReadonlyArray<{ left: number, top: number, width: number, height: number }>,
   *   onInteracting?: (active: boolean) => void,
   * }}
   */
  let {
    engine,
    editing,
    selectedText,
    selectionBox,
    view,
    viewport,
    background = 'frame',
    autoInkColor = true,
    activeFont = DEFAULT_FONT_FAMILY,
    activeWeight = DEFAULT_FONT_WEIGHT,
    platform = 'windows',
    gestureKind = null,
    resizingFontPx = null,
    hideBar = false,
    focusDetail = 'draw-text',
    stopKeyPropagation = false,
    ariaLabel = '',
    avoidRects = [],
    onInteracting = undefined,
  } = $props();

  /** @type {HTMLTextAreaElement | null} */
  let taEl = $state(null);
  let barW = $state(224);
  let barH = $state(36);
  let draggingEdit = $state(false);

  const CLOSED_SESSION = Symbol('closed');
  /** @type {symbol | string | null} */
  let openedSessionId = CLOSED_SESSION;

  /** @type {{ pointerId: number, startClientX: number, startClientY: number, startDocX: number, startDocY: number } | null} */
  let editDrag = null;

  let doneShortcut = $derived(`${formatComboReadable(primaryShortcut('Enter', platform), platform)} · Esc`);
  let duplicateShortcut = $derived(formatComboReadable(primaryShortcut('D', platform), platform));
  let placeholderText = $derived(t('draw.text.placeholder'));

  // 편집 세션이 새로 열리거나 다른 텍스트 항목으로 전환될 때만 값 초기화·포커스(이동·스타일 변경 시 커서 점프 방지)
  $effect(() => {
    const ed = editing;
    const ta = taEl;
    if (!ed) {
      openedSessionId = CLOSED_SESSION;
      draggingEdit = false;
      editDrag = null;
      return;
    }
    const sessionKey = ed.id ?? null;
    if (!ta || openedSessionId === sessionKey) return;
    openedSessionId = sessionKey;
    untrack(() => {
      if (!ed.id) {
        const fam = activeFont || DEFAULT_FONT_FAMILY;
        const w = normalizeFontWeight(activeWeight);
        if (ed.fontFamily !== fam || /** @type {any} */ (ed).fontWeight !== w) {
          engine.editing = /** @type {any} */ ({ ...ed, fontFamily: fam, fontWeight: w });
          engine.revs.active++;
        }
      }
      ta.value = ed.text;
      ta.focus();
      ta.setSelectionRange(ta.value.length, ta.value.length);
      if (typeof window !== 'undefined') {
        window.dispatchEvent(new CustomEvent('ink-text-focus', { detail: focusDetail }));
      }
    });
  });

  // 편집 중인 인라인 텍스트 상자 치수 및 외관 계산(삭제 시에도 정확히 축소)
  let editorBox = $derived.by(() => {
    if (!editing) return null;
    const p = docToView(editing.x, editing.y, view);
    const fs = Math.max(1, editing.fontSize * view.s);
    const fam = editing.fontFamily || activeFont || DEFAULT_FONT_FAMILY;
    const weight = normalizeFontWeight(/** @type {any} */ (editing).fontWeight ?? activeWeight);
    const align = normalizeTextAlign(editing.align);
    const bgStyle = normalizeTextBgStyle(editing.bgStyle);
    const inkHex = resolveInkColor(editing.color, background, {
      tool: 'text',
      minimalSafeOnly: !autoInkColor,
    });
    const appearance = resolveTextEditorAppearance({ bgStyle, align, resolvedColor: inkHex, fontSizeView: fs });
    const sampleText = editing.text.length > 0 ? editing.text : placeholderText;
    const measured = engine.measureText(sampleText, editing.fontSize, fam, weight);
    const contentW = Math.max(measured.w * view.s + Math.max(12, fs * 0.45), fs * 1.6);
    const contentH = Math.max(measured.h, editing.fontSize * TEXT_LINE_HEIGHT) * view.s;
    return {
      left: p.vx,
      top: p.vy,
      fontSize: fs,
      contentW,
      contentH,
      totalW: contentW + appearance.padX * 2,
      totalH: contentH + appearance.padY * 2,
      familyStack: buildFontFamilyStack(fam),
      weight,
      align,
      bgStyle,
      appearance,
    };
  });

  // 선택된 텍스트의 뷰 좌표 사각형(리사이즈·액션 바 기준)
  let selectedViewRect = $derived.by(() => {
    if (!selectionBox) return null;
    const tl = docToView(selectionBox.x, selectionBox.y, view);
    const br = docToView(selectionBox.x + selectionBox.w, selectionBox.y + selectionBox.h, view);
    return {
      left: Math.min(tl.vx, br.vx),
      top: Math.min(tl.vy, br.vy),
      width: Math.max(1, Math.abs(br.vx - tl.vx)),
      height: Math.max(1, Math.abs(br.vy - tl.vy)),
    };
  });

  let activeStyle = $derived.by(() => {
    if (editing) return normalizeTextBgStyle(editing.bgStyle);
    if (selectedText) return normalizeTextBgStyle(selectedText.bgStyle);
    return 'none';
  });

  let activeAlign = $derived.by(() => {
    if (editing) return normalizeTextAlign(editing.align);
    if (selectedText) return normalizeTextAlign(selectedText.align);
    return 'left';
  });

  let showBar = $derived.by(() => {
    if (hideBar) return false;
    if (editing) return true;
    if (!selectedText || !selectedViewRect) return false;
    if (gestureKind && gestureKind !== 'swallow') return false;
    return true;
  });

  let barPos = $derived.by(() => {
    if (!showBar) return null;
    const target = editorBox
      ? { x: editorBox.left, y: editorBox.top, w: editorBox.totalW, h: editorBox.totalH }
      : selectedViewRect
        ? { x: selectedViewRect.left, y: selectedViewRect.top, w: selectedViewRect.width, h: selectedViewRect.height }
        : null;
    if (!target) return null;
    const vw = Math.max(1, viewport.w || 1280);
    const vh = Math.max(1, viewport.h || 720);
    return placeTextActionBar(target, { w: barW || 224, h: barH || 36 }, { w: vw, h: vh }, { avoidRects });
  });

  // 액션 바가 사라지면(✓ 완료·삭제·선택 해제) 커서가 위에 있어도 pointerleave가 오지 않는다 — 호버로 잡은 상태를 직접 놓는다.
  // 편집 상자를 끌고 있는 동안은 끌기가 끝날 때 놓는다.
  let barShown = $derived(Boolean(barPos));
  $effect(() => {
    if (!barShown) return;
    return () => {
      if (!untrack(() => draggingEdit)) untrack(() => onInteracting?.(false));
    };
  });
  onDestroy(() => onInteracting?.(false));

  let sizePillPos = $derived.by(() => {
    if (resizingFontPx == null || !selectedViewRect) return null;
    const vw = Math.max(1, viewport.w || 1280);
    const vh = Math.max(1, viewport.h || 720);
    const cx = selectedViewRect.left + selectedViewRect.width / 2;
    const belowY = selectedViewRect.top + selectedViewRect.height + 10;
    const aboveY = selectedViewRect.top - 30;
    return {
      left: Math.max(36, Math.min(vw - 36, cx)),
      top: belowY + 26 <= vh ? belowY : Math.max(8, aboveY),
    };
  });

  let alignTitle = $derived.by(() => {
    const next = nextTextAlign(activeAlign);
    const key = next === 'center' ? 'draw.text.alignCenter' : next === 'right' ? 'draw.text.alignRight' : 'draw.text.alignLeft';
    return t(key);
  });

  /** @param {PointerEvent} ev */
  function keepFocusDown(ev) {
    ev.preventDefault();
    ev.stopPropagation();
  }

  /** @param {Event} ev */
  function stopOnly(ev) {
    ev.stopPropagation();
  }

  /** @param {Event} ev */
  function handleTextInput(ev) {
    engine.textInput(/** @type {HTMLTextAreaElement} */ (ev.currentTarget).value);
  }

  /** @param {KeyboardEvent} ev */
  function handleTextKeyDown(ev) {
    if (stopKeyPropagation) {
      ev.stopPropagation();
    }
    if (ev.isComposing || ev.keyCode === 229) return;
    const isEsc = ev.key === 'Escape' || ev.code === 'Escape';
    const primary = platform === 'macos' ? ev.metaKey : ev.ctrlKey;
    const otherMod = platform === 'macos' ? ev.ctrlKey : ev.metaKey;
    const isCommitEnter = primary && !otherMod && !ev.altKey && !ev.shiftKey && (ev.code === 'Enter' || ev.code === 'NumpadEnter');
    if (isEsc || isCommitEnter) {
      ev.preventDefault();
      ev.stopPropagation();
      engine.commitText();
      engine.notify();
    }
  }

  /** @param {KeyboardEvent} ev */
  function handleTextKeyUp(ev) {
    if (!stopKeyPropagation) return;
    if (ev.key !== 'Alt' && ev.key !== 'Shift' && ev.key !== 'Control' && ev.key !== 'Meta' && ev.key !== 'Tab' && ev.code !== 'Tab') {
      ev.stopPropagation();
    }
  }

  /** @param {PointerEvent} ev */
  function startEditDrag(ev) {
    if (!editing || ev.button !== 0) return;
    ev.preventDefault();
    ev.stopPropagation();
    const target = /** @type {HTMLElement} */ (ev.currentTarget);
    try {
      target.setPointerCapture(ev.pointerId);
    } catch {
      // ignore
    }
    editDrag = {
      pointerId: ev.pointerId,
      startClientX: ev.clientX,
      startClientY: ev.clientY,
      startDocX: editing.x,
      startDocY: editing.y,
    };
    draggingEdit = true;
    onInteracting?.(true);
  }

  /** @param {PointerEvent} ev */
  function moveEditDrag(ev) {
    if (!editDrag || ev.pointerId !== editDrag.pointerId) return;
    if (ev.pointerType === 'mouse' && ev.buttons === 0) {
      endEditDrag(ev);
      return;
    }
    ev.preventDefault();
    ev.stopPropagation();
    const s = Math.max(0.05, view.s || 1);
    const dx = (ev.clientX - editDrag.startClientX) / s;
    const dy = (ev.clientY - editDrag.startClientY) / s;
    if (engine.setEditingPosition(editDrag.startDocX + dx, editDrag.startDocY + dy)) {
      engine.notify();
    }
  }

  /** @param {PointerEvent} ev */
  function endEditDrag(ev) {
    if (!editDrag || ev.pointerId !== editDrag.pointerId) return;
    if (ev.type === 'pointerup' && ev.button !== 0) return;
    ev.stopPropagation();
    editDrag = null;
    draggingEdit = false;
    const target = /** @type {HTMLElement} */ (ev.currentTarget);
    try {
      target.releasePointerCapture(ev.pointerId);
    } catch {
      // ignore
    }
    onInteracting?.(false);
    taEl?.focus();
  }

  /** @param {PointerEvent} ev */
  function handleLostEditDrag(ev) {
    if (!editDrag || ev.pointerId !== editDrag.pointerId) return;
    editDrag = null;
    draggingEdit = false;
    onInteracting?.(false);
    taEl?.focus();
  }

  /** @param {'none' | 'outline' | 'badge'} style */
  function pickStyle(style) {
    if (engine.setTextBgStyle(style)) engine.notify();
  }

  function cycleAlign() {
    if (engine.setTextAlign(nextTextAlign(activeAlign))) engine.notify();
  }

  function startEditSelected() {
    if (!selectedText) return;
    if (engine.editTextItem(selectedText.id)) engine.notify();
  }

  function duplicateItem() {
    if (engine.duplicateSelected()) engine.notify();
  }

  function deleteItem() {
    if (engine.deleteSelected()) engine.notify();
  }

  function finishEdit() {
    if (engine.commitText()) engine.notify();
  }

  export function getTextarea() {
    return taEl;
  }
</script>

{#if editorBox}
  <div
    class="ink-text-editor-wrap ink-draw-ui ink-text-overlay"
    role="presentation"
    data-bg-style={editorBox.bgStyle}
    data-dragging={draggingEdit ? 'true' : undefined}
    style:left={`${editorBox.left}px`}
    style:top={`${editorBox.top}px`}
    style:padding={`${editorBox.appearance.padY}px ${editorBox.appearance.padX}px`}
    style:background={editorBox.appearance.background}
    style:border-radius={`${editorBox.appearance.borderRadius}px`}
    onpointerdown={stopOnly}
    ondblclick={stopOnly}
  >
    <textarea
      bind:this={taEl}
      class="ink-text-editor-input"
      aria-label={ariaLabel || t('draw.canvas.textLabel')}
      placeholder={placeholderText}
      spellcheck="false"
      autocomplete="off"
      rows="1"
      style:width={`${editorBox.contentW}px`}
      style:height={`${editorBox.contentH}px`}
      style:font-size={`${editorBox.fontSize}px`}
      style:font-family={editorBox.familyStack}
      style:font-weight={editorBox.weight}
      style:color={editorBox.appearance.textColor}
      style:caret-color={editorBox.appearance.caretColor}
      style:text-align={editorBox.appearance.textAlign}
      style:text-shadow={editorBox.appearance.textShadow}
      oninput={handleTextInput}
      onkeydown={handleTextKeyDown}
      onkeyup={handleTextKeyUp}
      oncompositionstart={() => engine.compositionStart()}
      oncompositionend={(ev) => engine.compositionEnd(normalizeEventTimestamp(ev.timeStamp))}
    ></textarea>
  </div>
{/if}

{#if barPos}
  <div
    class="ink-text-bar ink-draw-ui ink-text-overlay"
    role="toolbar"
    tabindex="-1"
    aria-label={t('draw.text.barLabel')}
    data-mode={editing ? 'edit' : 'select'}
    data-side={barPos.side}
    style:left={`${barPos.x}px`}
    style:top={`${barPos.y}px`}
    bind:clientWidth={barW}
    bind:clientHeight={barH}
    onpointerenter={() => onInteracting?.(true)}
    onpointerleave={() => {
      if (!draggingEdit) onInteracting?.(false);
    }}
    onpointerdown={keepFocusDown}
    onpointermove={stopOnly}
    onpointerup={stopOnly}
    ondblclick={stopOnly}
    onwheel={stopOnly}
    oncontextmenu={(ev) => {
      ev.preventDefault();
      ev.stopPropagation();
    }}
  >
    {#if editing}
      <button
        type="button"
        class="ink-tb-btn ink-tb-grip"
        class:grabbing={draggingEdit}
        title={t('draw.text.move')}
        aria-label={t('draw.text.move')}
        onpointerdown={startEditDrag}
        onpointermove={moveEditDrag}
        onpointerup={endEditDrag}
        onpointercancel={endEditDrag}
        onlostpointercapture={handleLostEditDrag}
      >
        <svg viewBox="0 0 16 16" width="14" height="14" fill="currentColor" aria-hidden="true">
          <circle cx="5.5" cy="4" r="1.2" />
          <circle cx="10.5" cy="4" r="1.2" />
          <circle cx="5.5" cy="8" r="1.2" />
          <circle cx="10.5" cy="8" r="1.2" />
          <circle cx="5.5" cy="12" r="1.2" />
          <circle cx="10.5" cy="12" r="1.2" />
        </svg>
      </button>
    {:else}
      <button
        type="button"
        class="ink-tb-btn"
        title={`${t('draw.text.edit')} (F2)`}
        aria-label={t('draw.text.edit')}
        onpointerdown={keepFocusDown}
        onclick={startEditSelected}
      >
        <svg viewBox="0 0 16 16" width="14" height="14" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
          <path d="M11.3 2.7a1.5 1.5 0 0 1 2.1 2.1L5.6 12.6 2.5 13.5l.9-3.1 7.9-7.7Z" />
        </svg>
      </button>
    {/if}

    <span class="ink-tb-sep" aria-hidden="true"></span>

    <div class="ink-tb-group" role="group">
      <button
        type="button"
        class="ink-tb-btn ink-tb-style"
        class:active={activeStyle === 'none'}
        aria-pressed={activeStyle === 'none'}
        title={t('draw.text.styleNone')}
        aria-label={t('draw.text.styleNone')}
        onpointerdown={keepFocusDown}
        onclick={() => pickStyle('none')}
      >
        <span class="ink-tb-glyph-plain" aria-hidden="true">A</span>
      </button>
      <button
        type="button"
        class="ink-tb-btn ink-tb-style"
        class:active={activeStyle === 'outline'}
        aria-pressed={activeStyle === 'outline'}
        title={t('draw.text.styleOutline')}
        aria-label={t('draw.text.styleOutline')}
        onpointerdown={keepFocusDown}
        onclick={() => pickStyle('outline')}
      >
        <span class="ink-tb-glyph-outline" aria-hidden="true">A</span>
      </button>
      <button
        type="button"
        class="ink-tb-btn ink-tb-style"
        class:active={activeStyle === 'badge'}
        aria-pressed={activeStyle === 'badge'}
        title={t('draw.text.styleBadge')}
        aria-label={t('draw.text.styleBadge')}
        onpointerdown={keepFocusDown}
        onclick={() => pickStyle('badge')}
      >
        <span class="ink-tb-glyph-badge" aria-hidden="true"></span>
      </button>
    </div>

    <button
      type="button"
      class="ink-tb-btn"
      title={alignTitle}
      aria-label={alignTitle}
      onpointerdown={keepFocusDown}
      onclick={cycleAlign}
    >
      <svg viewBox="0 0 16 16" width="14" height="14" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" aria-hidden="true">
        {#if activeAlign === 'center'}
          <line x1="2.5" y1="4" x2="13.5" y2="4" />
          <line x1="4.5" y1="8" x2="11.5" y2="8" />
          <line x1="3.5" y1="12" x2="12.5" y2="12" />
        {:else if activeAlign === 'right'}
          <line x1="2.5" y1="4" x2="13.5" y2="4" />
          <line x1="6" y1="8" x2="13.5" y2="8" />
          <line x1="4.5" y1="12" x2="13.5" y2="12" />
        {:else}
          <line x1="2.5" y1="4" x2="13.5" y2="4" />
          <line x1="2.5" y1="8" x2="10" y2="8" />
          <line x1="2.5" y1="12" x2="11.5" y2="12" />
        {/if}
      </svg>
    </button>

    <span class="ink-tb-sep" aria-hidden="true"></span>

    {#if editing}
      <button
        type="button"
        class="ink-tb-btn ink-tb-done"
        title={`${t('draw.text.done')} (${doneShortcut})`}
        aria-label={t('draw.text.done')}
        onpointerdown={keepFocusDown}
        onclick={finishEdit}
      >
        <svg viewBox="0 0 16 16" width="14" height="14" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
          <polyline points="3.2 8.4 6.5 11.7 13 4.5" />
        </svg>
      </button>
    {:else}
      <button
        type="button"
        class="ink-tb-btn"
        title={`${t('draw.text.duplicate')} (${duplicateShortcut})`}
        aria-label={t('draw.text.duplicate')}
        onpointerdown={keepFocusDown}
        onclick={duplicateItem}
      >
        <svg viewBox="0 0 16 16" width="14" height="14" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
          <rect x="5.5" y="5.5" width="8" height="8" rx="1.6" />
          <path d="M10.5 5.5V3.9A1.4 1.4 0 0 0 9.1 2.5H3.9A1.4 1.4 0 0 0 2.5 3.9v5.2a1.4 1.4 0 0 0 1.4 1.4h1.6" />
        </svg>
      </button>
      <button
        type="button"
        class="ink-tb-btn ink-tb-danger"
        title={`${t('draw.text.delete')} (Del)`}
        aria-label={t('draw.text.delete')}
        onpointerdown={keepFocusDown}
        onclick={deleteItem}
      >
        <svg viewBox="0 0 16 16" width="14" height="14" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
          <path d="M3 4.5h10" />
          <path d="M6.2 4.5V3.3c0-.45.35-.8.8-.8h2c.45 0 .8.35.8.8v1.2" />
          <path d="M4.3 4.5l.6 8.1c.05.5.47.9.98.9h4.24c.5 0 .93-.4.98-.9l.6-8.1" />
        </svg>
      </button>
    {/if}
  </div>
{/if}

{#if sizePillPos && resizingFontPx != null}
  <div
    class="ink-text-size-pill ink-draw-ui ink-text-overlay ink-mono"
    style:left={`${sizePillPos.left}px`}
    style:top={`${sizePillPos.top}px`}
    aria-hidden="true"
  >
    {resizingFontPx}pt
  </div>
{/if}

<style>
  .ink-text-editor-wrap {
    position: absolute;
    box-sizing: border-box;
    outline: 1.5px dashed var(--ink-annot-outline);
    outline-offset: 3px;
    pointer-events: auto;
    z-index: 16;
    transition: background-color 120ms ease-out;
  }

  .ink-text-editor-wrap[data-dragging='true'] {
    outline-style: solid;
  }

  .ink-text-editor-input {
    display: block;
    margin: 0;
    padding: 0;
    border: none;
    outline: none;
    background: transparent;
    resize: none;
    overflow: hidden;
    white-space: pre;
    line-height: 1.3;
    caret-color: currentColor;
    pointer-events: auto;
  }

  .ink-text-editor-input::placeholder {
    color: currentColor;
    opacity: 0.42;
  }

  .ink-text-bar {
    position: absolute;
    display: inline-flex;
    align-items: center;
    gap: 2px;
    height: 34px;
    padding: 0 5px;
    box-sizing: border-box;
    border-radius: 999px;
    background: var(--ink-dtb-bg);
    color: var(--ink-tb-fg);
    border: 1px solid var(--ink-tb-border);
    box-shadow: var(--ink-tb-shadow);
    backdrop-filter: blur(18px) saturate(1.35);
    -webkit-backdrop-filter: blur(18px) saturate(1.35);
    pointer-events: auto;
    cursor: default;
    user-select: none;
    -webkit-user-select: none;
    z-index: 21;
    animation: ink-text-bar-in 120ms cubic-bezier(0.2, 0.9, 0.2, 1);
  }

  @keyframes ink-text-bar-in {
    from {
      opacity: 0;
      transform: translateY(3px) scale(0.97);
    }
    to {
      opacity: 1;
      transform: translateY(0) scale(1);
    }
  }

  @media (prefers-reduced-transparency: reduce) {
    .ink-text-bar {
      background: var(--ink-glass-solid);
      backdrop-filter: none;
      -webkit-backdrop-filter: none;
    }
  }

  .ink-tb-group {
    display: inline-flex;
    align-items: center;
    gap: 1px;
  }

  .ink-tb-sep {
    width: 1px;
    height: 16px;
    margin: 0 2px;
    background: var(--ink-tb-divider);
    flex: none;
  }

  .ink-tb-btn {
    position: relative;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 26px;
    height: 26px;
    padding: 0;
    border: 0;
    border-radius: 7px;
    background: transparent;
    color: inherit;
    cursor: pointer;
    transition:
      background-color 110ms ease-out,
      color 110ms ease-out;
  }

  .ink-tb-btn:hover {
    background: var(--ink-tb-hover);
  }

  .ink-tb-btn:focus-visible {
    outline: 2px solid var(--ink-accent);
    outline-offset: 1px;
  }

  .ink-tb-btn.active {
    background: var(--ink-tb-active-bg);
    color: var(--ink-accent);
  }

  .ink-tb-grip {
    cursor: grab;
    opacity: 0.78;
  }

  .ink-tb-grip:hover {
    opacity: 1;
  }

  .ink-tb-grip.grabbing {
    cursor: grabbing;
    background: var(--ink-tb-hover);
    opacity: 1;
  }

  .ink-tb-done {
    color: var(--ink-accent);
  }

  .ink-tb-done:hover {
    background: var(--ink-tb-active-bg);
  }

  .ink-tb-danger:hover {
    background: var(--ink-danger-soft);
    color: var(--ink-danger-text);
  }

  .ink-tb-glyph-plain,
  .ink-tb-glyph-outline,
  .ink-tb-glyph-badge {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    font-size: 12px;
    font-weight: 700;
    line-height: 1;
  }

  .ink-tb-glyph-outline {
    width: 18px;
    height: 18px;
    border-radius: 5px;
    border: 1.4px solid currentColor;
    font-size: 11px;
  }

  .ink-tb-glyph-badge {
    width: 18px;
    height: 18px;
    border-radius: 5px;
    background: currentColor;
    font-size: 11px;
    position: relative;
  }

  .ink-tb-glyph-badge::after {
    content: 'A';
    position: absolute;
    color: var(--ink-glass-solid);
    font-size: 11px;
    font-weight: 700;
    line-height: 1;
  }

  .ink-text-size-pill {
    position: absolute;
    transform: translateX(-50%);
    padding: 2px 8px;
    border-radius: 999px;
    font-size: 11px;
    font-weight: 600;
    line-height: 1.4;
    background: var(--ink-tip-bg);
    color: var(--ink-tip-fg);
    box-shadow: var(--ink-tip-shadow);
    pointer-events: none;
    white-space: nowrap;
    z-index: 22;
  }
</style>
