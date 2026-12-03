<script>
  import { HANDLE_CURSORS, RESIZE_DIRS } from '../models/pinResize.js';

  /**
   * 핀 8방향 투명 리사이즈 히트존 + 은은한 4모서리 L자 큐.
   * - 드래그 중 Shift 키 누름/뗌을 실시간 감지해 즉시 비율 고정 ↔ 자유 비율로 전환.
   * - rAF 1프레임 1회 스로틀.
   * - 테두리/코너 더블클릭 시 100% 원본 크기 복원.
   *
   * @type {{
   *   disabled?: boolean,
   *   active?: boolean,
   *   showEdgeCues?: boolean,
   *   resizing?: boolean,
   *   directResize?: boolean,
   *   onHoverDir?: (dir: string | null) => void,
   *   onResizeStart?: (dir: 'n'|'s'|'e'|'w'|'ne'|'nw'|'se'|'sw', shiftFree: boolean) => void,
   *   onResizeStep?: (shiftFree: boolean) => void,
   *   onResizeEnd?: () => void,
   *   onResetSize?: () => void,
   * }}
   */
  let {
    disabled = false,
    active = false,
    showEdgeCues = false,
    resizing = undefined,
    directResize = false,
    onHoverDir = () => {},
    onResizeStart = () => {},
    onResizeStep = () => {},
    onResizeEnd = () => {},
    onResetSize = () => {},
  } = $props();

  let draggingDir = $state(/** @type {string | null} */ (null));
  let shiftFree = false;
  let rafId = 0;
  /** @type {ReturnType<typeof setTimeout> | null} */
  let hoverTimer = null;

  function scheduleStep() {
    if (rafId) return;
    rafId = requestAnimationFrame(() => {
      rafId = 0;
      if (draggingDir) {
        onResizeStep(shiftFree);
      }
    });
  }

  function finishDrag() {
    if (!draggingDir) return;
    draggingDir = null;
    if (rafId) {
      cancelAnimationFrame(rafId);
      rafId = 0;
    }
    onResizeEnd();
  }

  function onHandleEnter(dir) {
    if (disabled || draggingDir) return;
    if (hoverTimer) clearTimeout(hoverTimer);
    hoverTimer = setTimeout(() => {
      hoverTimer = null;
      if (!draggingDir) onHoverDir(dir);
    }, 120);
  }

  function onHandleLeave() {
    if (hoverTimer) {
      clearTimeout(hoverTimer);
      hoverTimer = null;
    }
    if (!draggingDir) onHoverDir(null);
  }

  /**
   * @param {'n'|'s'|'e'|'w'|'ne'|'nw'|'se'|'sw'} dir
   * @param {PointerEvent} e
   */
  function handleDown(dir, e) {
    if (disabled || e.button !== 0) return;
    e.stopPropagation();
    e.preventDefault();
    if (hoverTimer) {
      clearTimeout(hoverTimer);
      hoverTimer = null;
    }
    onHoverDir(null);
    shiftFree = e.shiftKey;
    draggingDir = dir;
    try {
      /** @type {HTMLElement} */ (e.currentTarget).setPointerCapture(e.pointerId);
    } catch {
      // fallback: window listener catches move/up
    }
    onResizeStart(dir, shiftFree);
  }

  /** @param {PointerEvent} e */
  function handleMove(e) {
    if (!draggingDir) return;
    e.stopPropagation();
    if (e.buttons === 0) {
      finishDrag();
      return;
    }
    if (e.shiftKey !== shiftFree) {
      shiftFree = e.shiftKey;
    }
    if (!directResize) {
      scheduleStep();
    }
  }

  /** @param {PointerEvent} e */
  function handleUp(e) {
    if (!draggingDir) return;
    e.stopPropagation();
    try {
      if (/** @type {HTMLElement} */ (e.currentTarget).hasPointerCapture?.(e.pointerId)) {
        /** @type {HTMLElement} */ (e.currentTarget).releasePointerCapture(e.pointerId);
      }
    } catch {
      // ignore
    }
    finishDrag();
  }

  /** @param {KeyboardEvent} e */
  function onWinKey(e) {
    if (!draggingDir || directResize) return;
    if (e.key === 'Shift' || e.shiftKey !== shiftFree) {
      const next = e.type === 'keydown' ? (e.key === 'Shift' ? true : e.shiftKey) : (e.key === 'Shift' ? false : e.shiftKey);
      if (next !== shiftFree) {
        shiftFree = next;
        scheduleStep();
      }
    }
  }

  $effect(() => {
    if (resizing === false && draggingDir) {
      draggingDir = null;
      if (rafId) {
        cancelAnimationFrame(rafId);
        rafId = 0;
      }
    }
  });

  $effect(() => {
    return () => {
      if (hoverTimer) clearTimeout(hoverTimer);
      if (rafId) cancelAnimationFrame(rafId);
    };
  });
</script>

<svelte:window onkeydown={onWinKey} onkeyup={onWinKey} onpointermove={handleMove} onpointerup={handleUp} onblur={finishDrag} />

{#if !disabled}
  <div class="ink-pin-handles" class:ink-pin-handles-cues={showEdgeCues || Boolean(draggingDir) || active} aria-hidden="true">
    {#each RESIZE_DIRS as dir (dir)}
      <!-- svelte-ignore a11y_no_static_element_interactions -->
      <div
        class="ink-pin-handle ink-pin-handle-{dir}"
        class:ink-pin-handle-active={draggingDir === dir}
        style:cursor={HANDLE_CURSORS[dir]}
        onpointerenter={() => onHandleEnter(dir)}
        onpointerleave={onHandleLeave}
        onpointerdown={(e) => handleDown(dir, e)}
        onpointermove={handleMove}
        onpointerup={handleUp}
        onpointercancel={handleUp}
        onlostpointercapture={finishDrag}
        ondblclick={(e) => {
          e.stopPropagation();
          e.preventDefault();
          onResetSize();
        }}
      ></div>
    {/each}
    <span class="ink-pin-cue ink-pin-cue-nw"></span>
    <span class="ink-pin-cue ink-pin-cue-ne"></span>
    <span class="ink-pin-cue ink-pin-cue-sw"></span>
    <span class="ink-pin-cue ink-pin-cue-se"></span>
  </div>
{/if}

<style>
  .ink-pin-handles {
    position: absolute;
    inset: 0;
    pointer-events: none;
    z-index: 6;
  }

  .ink-pin-handle {
    position: absolute;
    pointer-events: auto;
    touch-action: none;
  }

  .ink-pin-handle-n { top: 0; left: 10px; right: 10px; height: 6px; }
  .ink-pin-handle-s { bottom: 0; left: 10px; right: 10px; height: 6px; }
  .ink-pin-handle-w { left: 0; top: 10px; bottom: 10px; width: 6px; }
  .ink-pin-handle-e { right: 0; top: 10px; bottom: 10px; width: 6px; }
  .ink-pin-handle-nw { top: 0; left: 0; width: 12px; height: 12px; }
  .ink-pin-handle-ne { top: 0; right: 0; width: 12px; height: 12px; }
  .ink-pin-handle-sw { bottom: 0; left: 0; width: 12px; height: 12px; }
  .ink-pin-handle-se { bottom: 0; right: 0; width: 12px; height: 12px; }

  .ink-pin-cue {
    position: absolute;
    width: 7px;
    height: 7px;
    opacity: 0;
    pointer-events: none;
    transition: opacity var(--ink-t-fast) var(--ink-ease);
    border-color: var(--ink-pt-handle-cue);
    border-style: solid;
    border-width: 0;
  }

  .ink-pin-handles-cues .ink-pin-cue {
    opacity: 0.72;
  }

  .ink-pin-cue-nw { top: 3px; left: 3px; border-top-width: 1.75px; border-left-width: 1.75px; border-top-left-radius: 3px; }
  .ink-pin-cue-ne { top: 3px; right: 3px; border-top-width: 1.75px; border-right-width: 1.75px; border-top-right-radius: 3px; }
  .ink-pin-cue-sw { bottom: 3px; left: 3px; border-bottom-width: 1.75px; border-left-width: 1.75px; border-bottom-left-radius: 3px; }
  .ink-pin-cue-se { bottom: 3px; right: 3px; border-bottom-width: 1.75px; border-right-width: 1.75px; border-bottom-right-radius: 3px; }
</style>
