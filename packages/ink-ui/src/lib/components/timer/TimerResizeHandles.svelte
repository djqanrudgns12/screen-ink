<script>
  /** @type {{ onResizeStart: (dir: string) => void, onDoubleTapRestore?: () => void }} */
  let { onResizeStart, onDoubleTapRestore = undefined } = $props();

  const HANDLES = [
    { id: 'North', cls: 'h-n', dir: 'North' },
    { id: 'South', cls: 'h-s', dir: 'South' },
    { id: 'East', cls: 'h-e', dir: 'East' },
    { id: 'West', cls: 'h-w', dir: 'West' },
    { id: 'NorthEast', cls: 'h-ne', dir: 'NorthEast' },
    { id: 'NorthWest', cls: 'h-nw', dir: 'NorthWest' },
    { id: 'SouthEast', cls: 'h-se', dir: 'SouthEast' },
    { id: 'SouthWest', cls: 'h-sw', dir: 'SouthWest' },
  ];

  const DRAG_THRESHOLD_PX = 5;
  const DOUBLE_TAP_WINDOW_MS = 340;
  const DOUBLE_TAP_RADIUS_PX = 14;
  const DBLCLICK_SUPPRESS_MS = 120;

  let lastTap = { id: '', at: 0, x: 0, y: 0 };
  let suppressDblUntil = 0;

  /** @type {{ dir: string, x: number, y: number, pointerId: number, el: HTMLElement } | null} */
  let pendingDrag = null;

  function handlePointerDown(handle, e) {
    if (e.button !== 0) return;
    const now = performance.now();
    const dx = e.clientX - lastTap.x;
    const dy = e.clientY - lastTap.y;
    const dist = Math.hypot(dx, dy);

    if (lastTap.id === handle.id && now - lastTap.at <= DOUBLE_TAP_WINDOW_MS && dist <= DOUBLE_TAP_RADIUS_PX) {
      lastTap = { id: '', at: 0, x: 0, y: 0 };
      suppressDblUntil = now + DBLCLICK_SUPPRESS_MS;
      pendingDrag = null;
      e.preventDefault();
      e.stopPropagation();
      onDoubleTapRestore?.();
      return;
    }

    lastTap = { id: handle.id, at: now, x: e.clientX, y: e.clientY };
    pendingDrag = { dir: handle.dir, x: e.clientX, y: e.clientY, pointerId: e.pointerId, el: e.currentTarget };
    e.currentTarget.setPointerCapture?.(e.pointerId);
  }

  function handlePointerMove(e) {
    if (!pendingDrag || pendingDrag.pointerId !== e.pointerId) return;
    if (e.pointerType === 'mouse' && e.buttons === 0) {
      handlePointerUp(e);
      return;
    }
    const moved = Math.hypot(e.clientX - pendingDrag.x, e.clientY - pendingDrag.y);
    if (moved >= DRAG_THRESHOLD_PX) {
      const drag = pendingDrag;
      pendingDrag = null;
      try {
        drag.el.releasePointerCapture?.(drag.pointerId);
      } catch {
        // ignore
      }
      onResizeStart(drag.dir);
    }
  }

  function handlePointerUp(e) {
    if (!pendingDrag || pendingDrag.pointerId !== e.pointerId) return;
    if (e.type === 'pointerup' && e.button !== 0) return;
    const drag = pendingDrag;
    pendingDrag = null;
    try {
      drag.el.releasePointerCapture?.(drag.pointerId);
    } catch {
      // ignore
    }
  }

  function handleLostPointerCapture(e) {
    if (!pendingDrag || pendingDrag.pointerId !== e.pointerId) return;
    pendingDrag = null;
  }

  function handleDblClick(e) {
    if (performance.now() <= suppressDblUntil) {
      e.preventDefault();
      e.stopPropagation();
    }
  }
</script>

<div class="resize-layer" aria-hidden="true">
  {#each HANDLES as h (h.id)}
    <!-- svelte-ignore a11y_no_static_element_interactions -->
    <div
      class={`rh ${h.cls}`}
      onpointerdown={(e) => handlePointerDown(h, e)}
      onpointermove={handlePointerMove}
      onpointerup={handlePointerUp}
      onpointercancel={handlePointerUp}
      onlostpointercapture={handleLostPointerCapture}
      ondblclick={handleDblClick}
    ></div>
  {/each}
</div>

<style>
  .resize-layer {
    position: absolute;
    inset: 0;
    pointer-events: none;
    z-index: 40;
  }

  .rh {
    position: absolute;
    pointer-events: auto;
  }

  .h-n { top: 0; left: 10px; right: 10px; height: 5px; cursor: ns-resize; }
  .h-s { bottom: 0; left: 10px; right: 10px; height: 5px; cursor: ns-resize; }
  .h-e { right: 0; top: 10px; bottom: 10px; width: 5px; cursor: ew-resize; }
  .h-w { left: 0; top: 10px; bottom: 10px; width: 5px; cursor: ew-resize; }
  .h-nw { top: 0; left: 0; width: 10px; height: 10px; cursor: nwse-resize; }
  .h-ne { top: 0; right: 0; width: 10px; height: 10px; cursor: nesw-resize; }
  .h-sw { bottom: 0; left: 0; width: 10px; height: 10px; cursor: nesw-resize; }
  .h-se { bottom: 0; right: 0; width: 10px; height: 10px; cursor: nwse-resize; }
</style>
