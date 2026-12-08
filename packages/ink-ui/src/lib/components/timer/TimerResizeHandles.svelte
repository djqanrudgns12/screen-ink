<script>
  import { onDestroy } from 'svelte';

  /**
   * 8방향 리사이즈 핸들 + 모서리 20px 동심원 호버 가이드.
   * - 변(`n`/`s`/`e`/`w`)은 `8px`(`n` `6px`) 두께 + `2px` 즉시 문턱으로 테두리를 쉽게 잡을 수 있다.
   * - 모서리(`nw`/`ne`/`sw`/`se`)는 `18×18px` + `5px` 문턱으로 더블클릭(전체화면 토글)과 충돌하지 않는다.
   * - 최대화·전체화면(`disabled = true`)일 때는 렌더하지 않으며, 호버/블러 해제 시 잔상 가이드(유령 테두리)를 즉시 지운다.
   *
   * @type {{
   *   disabled?: boolean,
   *   resizingDir?: string | null,
   *   onResizeStart: (dir: string) => void,
   *   onResizeEnd?: () => void,
   *   onDoubleTapRestore?: () => void,
   *   onCornerDoubleClick?: () => void,
   * }}
   */
  let {
    disabled = false,
    resizingDir = null,
    onResizeStart,
    onResizeEnd = undefined,
    onDoubleTapRestore = undefined,
    onCornerDoubleClick = undefined,
  } = $props();

  const HANDLES = [
    { id: 'n', cls: 'h-n', dir: 'n', corner: false },
    { id: 's', cls: 'h-s', dir: 's', corner: false },
    { id: 'e', cls: 'h-e', dir: 'e', corner: false },
    { id: 'w', cls: 'h-w', dir: 'w', corner: false },
    { id: 'nw', cls: 'h-nw', dir: 'nw', corner: true, path: 'M 3.5 14.5 A 12 12 0 0 1 14.5 3.5' },
    { id: 'ne', cls: 'h-ne', dir: 'ne', corner: true, path: 'M 3.5 3.5 A 12 12 0 0 1 14.5 14.5' },
    { id: 'sw', cls: 'h-sw', dir: 'sw', corner: true, path: 'M 14.5 14.5 A 12 12 0 0 1 3.5 3.5' },
    { id: 'se', cls: 'h-se', dir: 'se', corner: true, path: 'M 14.5 3.5 A 12 12 0 0 1 3.5 14.5' },
  ];

  const EDGE_DRAG_THRESHOLD_PX = 2;
  const CORNER_DRAG_THRESHOLD_PX = 5;
  const DOUBLE_TAP_WINDOW_MS = 340;
  const DOUBLE_TAP_RADIUS_PX = 16;
  const DBLCLICK_SUPPRESS_MS = 140;

  let hoverDir = $state(/** @type {string | null} */ (null));
  let lastTap = { id: '', at: 0, x: 0, y: 0 };
  let suppressDblUntil = 0;

  /** @type {{ dir: string, corner: boolean, x: number, y: number, pointerId: number, el: HTMLElement } | null} */
  let pendingDrag = null;
  /** @type {{ pointerId: number, el: HTMLElement | null } | null} */
  let activeResize = null;
  let winListenersAttached = false;

  function releaseActiveCapture() {
    const active = activeResize;
    activeResize = null;
    if (!active?.el) return;
    try {
      if (active.el.hasPointerCapture?.(active.pointerId) !== false) {
        active.el.releasePointerCapture?.(active.pointerId);
      }
    } catch {
      // ignore
    }
  }

  /** @param {PointerEvent} e */
  function handleWinMove(e) {
    if (!activeResize && resizingDir === null) return;
    if (e.pointerType !== 'touch' && e.buttons === 0) {
      finishActiveResize(true);
    }
  }

  /** @param {PointerEvent} e */
  function handleWinUp(e) {
    if (!activeResize && resizingDir === null) return;
    if (e.type === 'pointerup' && e.button !== 0) return;
    if (e.type === 'pointercancel' || !activeResize || e.pointerId === activeResize.pointerId) {
      finishActiveResize(true);
    }
  }

  function attachResizeWindowListeners() {
    if (typeof window === 'undefined' || winListenersAttached) return;
    winListenersAttached = true;
    window.addEventListener('pointermove', handleWinMove, true);
    window.addEventListener('pointerup', handleWinUp, true);
    window.addEventListener('pointercancel', handleWinUp, true);
  }

  function detachResizeWindowListeners() {
    if (typeof window === 'undefined' || !winListenersAttached) return;
    winListenersAttached = false;
    window.removeEventListener('pointermove', handleWinMove, true);
    window.removeEventListener('pointerup', handleWinUp, true);
    window.removeEventListener('pointercancel', handleWinUp, true);
  }

  function finishActiveResize(notify = true) {
    const wasActive = activeResize !== null || resizingDir !== null;
    releaseActiveCapture();
    detachResizeWindowListeners();
    hoverDir = null;
    if (notify && wasActive) {
      onResizeEnd?.();
    }
  }

  function clearHoverAndPending() {
    hoverDir = null;
    pendingDrag = null;
  }

  function handlePointerDown(handle, e) {
    if (disabled || e.button !== 0) return;
    e.stopPropagation();
    const now = performance.now();
    const dx = e.clientX - lastTap.x;
    const dy = e.clientY - lastTap.y;
    const dist = Math.hypot(dx, dy);

    if (lastTap.id === handle.id && now - lastTap.at <= DOUBLE_TAP_WINDOW_MS && dist <= DOUBLE_TAP_RADIUS_PX) {
      lastTap = { id: '', at: 0, x: 0, y: 0 };
      suppressDblUntil = now + DBLCLICK_SUPPRESS_MS;
      clearHoverAndPending();
      e.preventDefault();
      if (handle.corner && typeof onCornerDoubleClick === 'function') {
        onCornerDoubleClick();
      } else {
        onDoubleTapRestore?.();
      }
      return;
    }

    lastTap = { id: handle.id, at: now, x: e.clientX, y: e.clientY };
    pendingDrag = {
      dir: handle.dir,
      corner: handle.corner,
      x: e.clientX,
      y: e.clientY,
      pointerId: e.pointerId,
      el: e.currentTarget,
    };
    hoverDir = handle.corner ? handle.id : null;
    try {
      e.currentTarget.setPointerCapture?.(e.pointerId);
    } catch {
      // ignore in non-browser mocks
    }
  }

  function handlePointerMove(e) {
    if (activeResize) {
      if (e.pointerType !== 'touch' && e.buttons === 0) {
        finishActiveResize(true);
      }
      return;
    }
    if (!pendingDrag || pendingDrag.pointerId !== e.pointerId) return;
    if (e.pointerType !== 'touch' && e.buttons === 0) {
      handlePointerUp(e);
      return;
    }
    const threshold = pendingDrag.corner ? CORNER_DRAG_THRESHOLD_PX : EDGE_DRAG_THRESHOLD_PX;
    const moved = Math.hypot(e.clientX - pendingDrag.x, e.clientY - pendingDrag.y);
    if (moved >= threshold) {
      const drag = pendingDrag;
      pendingDrag = null;
      hoverDir = null;
      activeResize = { pointerId: drag.pointerId, el: drag.el };
      attachResizeWindowListeners();
      onResizeStart(drag.dir);
    }
  }

  function handlePointerUp(e) {
    if (activeResize && (e.type === 'pointercancel' || e.pointerId === activeResize.pointerId)) {
      if (e.type === 'pointerup' && e.button !== 0) return;
      finishActiveResize(true);
      return;
    }
    if (!pendingDrag || pendingDrag.pointerId !== e.pointerId) return;
    if (e.type === 'pointerup' && e.button !== 0) return;
    const drag = pendingDrag;
    pendingDrag = null;
    if (e.type === 'pointercancel') {
      hoverDir = null;
    }
    try {
      drag.el.releasePointerCapture?.(drag.pointerId);
    } catch {
      // ignore
    }
  }

  function handleLostPointerCapture(e) {
    if (activeResize && activeResize.pointerId === e.pointerId) {
      activeResize = { pointerId: activeResize.pointerId, el: null };
      return;
    }
    if (!pendingDrag || pendingDrag.pointerId !== e.pointerId) return;
    pendingDrag = null;
    hoverDir = null;
  }

  function handleDblClick(e) {
    if (performance.now() <= suppressDblUntil) {
      e.preventDefault();
      e.stopPropagation();
    }
  }

  $effect(() => {
    if (resizingDir === null && activeResize !== null) {
      releaseActiveCapture();
      detachResizeWindowListeners();
    } else if (resizingDir !== null && !disabled) {
      attachResizeWindowListeners();
    }
  });

  $effect(() => {
    if (disabled) {
      if (activeResize || resizingDir !== null) {
        finishActiveResize(true);
      }
      clearHoverAndPending();
    }
  });

  $effect(() => {
    if (typeof window === 'undefined' || disabled) return;
    const onBlurOrHide = () => clearHoverAndPending();
    window.addEventListener('blur', onBlurOrHide);
    document.addEventListener('visibilitychange', onBlurOrHide);
    return () => {
      window.removeEventListener('blur', onBlurOrHide);
      document.removeEventListener('visibilitychange', onBlurOrHide);
    };
  });

  onDestroy(() => {
    if (activeResize || resizingDir !== null) {
      finishActiveResize(true);
    } else {
      detachResizeWindowListeners();
    }
    clearHoverAndPending();
  });
</script>

{#if !disabled}
  <div class="resize-layer" aria-hidden="true">
    {#each HANDLES as h (h.id)}
      {@const showArc = h.corner && (hoverDir === h.id || resizingDir === h.id)}
      <!-- svelte-ignore a11y_no_static_element_interactions -->
      <div
        class={`rh ${h.cls}`}
        class:corner={h.corner}
        class:active={resizingDir === h.id}
        data-resize-dir={h.dir}
        onpointerenter={() => {
          if (h.corner && !disabled) hoverDir = h.id;
        }}
        onpointerleave={() => {
          if (hoverDir === h.id) hoverDir = null;
        }}
        onpointerdown={(e) => handlePointerDown(h, e)}
        onpointermove={handlePointerMove}
        onpointerup={handlePointerUp}
        onpointercancel={handlePointerUp}
        onlostpointercapture={handleLostPointerCapture}
        ondblclick={handleDblClick}
      >
        {#if h.corner}
          <svg
            class="corner-arc"
            class:visible={showArc}
            class:active={resizingDir === h.id}
            viewBox="0 0 18 18"
          >
            <path d={h.path} />
          </svg>
        {/if}
      </div>
    {/each}
  </div>
{/if}

<style>
  .resize-layer {
    position: fixed;
    inset: 0;
    pointer-events: none;
    z-index: 60;
  }

  .rh {
    position: absolute;
    pointer-events: auto;
    user-select: none;
  }

  .rh.corner {
    z-index: 65;
    width: 18px;
    height: 18px;
    display: grid;
    place-items: center;
  }

  .h-n { top: 0; left: 18px; right: 18px; height: 6px; cursor: ns-resize; }
  .h-s { bottom: 0; left: 18px; right: 18px; height: 8px; cursor: ns-resize; }
  .h-e { right: 0; top: 18px; bottom: 18px; width: 8px; cursor: ew-resize; }
  .h-w { left: 0; top: 18px; bottom: 18px; width: 8px; cursor: ew-resize; }
  .h-nw { top: 0; left: 0; cursor: nwse-resize; clip-path: polygon(0 0, 100% 0, 100% 34%, 56% 56%, 45% 100%, 0 100%); }
  .h-ne { top: 0; right: 0; cursor: nesw-resize; clip-path: polygon(0 0, 100% 0, 100% 100%, 55% 100%, 44% 56%, 0 34%); }
  .h-sw { bottom: 0; left: 0; cursor: nesw-resize; clip-path: polygon(0 0, 45% 0, 56% 44%, 100% 56%, 100% 100%, 0 100%); }
  .h-se { bottom: 0; right: 0; cursor: nwse-resize; clip-path: polygon(55% 0, 100% 0, 100% 100%, 0 100%, 0 56%, 44% 44%); }

  .corner-arc {
    width: 18px;
    height: 18px;
    opacity: 0;
    transition: opacity 120ms ease;
    pointer-events: none;
  }

  .corner-arc.visible {
    opacity: 1;
  }

  .corner-arc path {
    fill: none;
    stroke: var(--ink-timer-handle-arc);
    stroke-width: 2;
    stroke-linecap: round;
    transition: stroke 120ms ease;
  }

  .corner-arc.active path {
    stroke: var(--ink-timer-handle-arc-active);
  }
</style>
