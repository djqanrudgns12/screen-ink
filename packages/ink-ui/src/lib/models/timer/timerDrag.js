// 타이머 위젯 드래그 Svelte 액션
// - `data-tauri-drag-region` 대신 4px 이동 문턱 뒤 Rust 120Hz 드래그를 시작해 클릭·더블클릭과 충돌하지 않는다.
// - 최대화/전체화면 상태에서 끌면 커서 비율 좌표를 계산해 즉시 복원(drag-to-unmaximize)한다.

const DRAG_THRESHOLD_PX = 4;
const EXCLUDED_SELECTOR =
  'button, input, textarea, select, option, a, label, [contenteditable="true"], [contenteditable=""], [data-no-drag], .rh';

/**
 * @param {HTMLElement} node
 * @param {{
 *   enabled?: boolean,
 *   isExpanded?: boolean,
 *   onDragStart?: (opts: { unmaximizeRatioX: number | null, unmaximizeRatioY: number | null }) => void,
 *   onDragEnd?: () => void,
 *   onDoubleClick?: (e: MouseEvent) => void,
 * }} [initialOptions]
 */
export function timerDrag(node, initialOptions = {}) {
  let opts = { enabled: true, isExpanded: false, ...initialOptions };

  /** @type {{ x: number, y: number, pointerId: number, ratioX: number, ratioY: number } | null} */
  let pending = null;
  let dragging = false;

  /** @param {EventTarget | null} target */
  function isExcludedTarget(target) {
    if (!target || typeof /** @type {any} */ (target).closest !== 'function') return false;
    return Boolean(/** @type {Element} */ (target).closest(EXCLUDED_SELECTOR));
  }

  function finishDrag() {
    pending = null;
    if (!dragging) return;
    dragging = false;
    detachWindowListeners();
    opts.onDragEnd?.();
  }

  /** @param {PointerEvent} e */
  function handleWindowMove(e) {
    if (!pending || pending.pointerId !== e.pointerId) return;
    if (e.pointerType === 'mouse' && e.buttons === 0) {
      pending = null;
      detachWindowListeners();
      return;
    }
    const dist = Math.hypot(e.clientX - pending.x, e.clientY - pending.y);
    if (dist >= DRAG_THRESHOLD_PX) {
      const snapPending = pending;
      pending = null;
      dragging = true;
      opts.onDragStart?.({
        unmaximizeRatioX: opts.isExpanded ? snapPending.ratioX : null,
        unmaximizeRatioY: opts.isExpanded ? snapPending.ratioY : null,
      });
    }
  }

  /** @param {PointerEvent} e */
  function handleWindowUp(e) {
    if (pending && pending.pointerId === e.pointerId) {
      pending = null;
      if (!dragging) detachWindowListeners();
    }
    if (dragging) {
      finishDrag();
    }
  }

  function handleWindowBlur() {
    pending = null;
    if (dragging) {
      finishDrag();
    } else {
      detachWindowListeners();
    }
  }

  function attachWindowListeners() {
    if (typeof window === 'undefined') return;
    window.addEventListener('pointermove', handleWindowMove, true);
    window.addEventListener('pointerup', handleWindowUp, true);
    window.addEventListener('pointercancel', handleWindowUp, true);
    window.addEventListener('blur', handleWindowBlur);
  }

  function detachWindowListeners() {
    if (typeof window === 'undefined') return;
    window.removeEventListener('pointermove', handleWindowMove, true);
    window.removeEventListener('pointerup', handleWindowUp, true);
    window.removeEventListener('pointercancel', handleWindowUp, true);
    window.removeEventListener('blur', handleWindowBlur);
  }

  /** @param {PointerEvent} e */
  function handlePointerDown(e) {
    if (!opts.enabled || e.button !== 0 || isExcludedTarget(e.target)) return;
    // 더블클릭(e.detail >= 2)은 드래그로 전환하지 않고 최대화/복원 토글로 넘긴다
    if (e.detail >= 2) {
      pending = null;
      detachWindowListeners();
      return;
    }
    const vw = typeof window !== 'undefined' && window.innerWidth > 0 ? window.innerWidth : 560;
    const vh = typeof window !== 'undefined' && window.innerHeight > 0 ? window.innerHeight : 380;
    pending = {
      x: e.clientX,
      y: e.clientY,
      pointerId: e.pointerId,
      ratioX: Math.max(0.05, Math.min(0.95, e.clientX / vw)),
      ratioY: Math.max(0.04, Math.min(0.5, e.clientY / vh)),
    };
    attachWindowListeners();
  }

  /** @param {MouseEvent} e */
  function handleDoubleClick(e) {
    if (!opts.enabled || isExcludedTarget(e.target)) return;
    pending = null;
    dragging = false;
    detachWindowListeners();
    e.preventDefault();
    opts.onDoubleClick?.(e);
  }

  node.addEventListener('pointerdown', handlePointerDown);
  node.addEventListener('dblclick', handleDoubleClick);

  return {
    update(nextOptions = {}) {
      opts = { enabled: true, isExpanded: false, ...nextOptions };
    },
    destroy() {
      node.removeEventListener('pointerdown', handlePointerDown);
      node.removeEventListener('dblclick', handleDoubleClick);
      pending = null;
      dragging = false;
      detachWindowListeners();
    },
  };
}
