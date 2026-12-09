/**
 * @typedef {'windowRoot'|'titleHeader'|'sidebarPanel'|'mainPanel'|'navItem'|'cardGroup'|'rowItem'|'interactiveControl'|'spacer'} SelfSemanticRole
 *
 * @typedef {Object} SelfLayoutBox
 * @property {number} x
 * @property {number} y
 * @property {number} w
 * @property {number} h
 * @property {SelfSemanticRole} role
 * @property {boolean} interactive
 * @property {number | null} splitAxis
 * @property {number} depth
 * @property {number} stableId
 */

const MAX_BOXES = 512;

/**
 * 우선순위 순서대로 DOM 요소 역할을 식별한다. 제목·텍스트·속성 등 PII는 일절 수집하지 않는다.
 * @type {Array<{ selector: string, role: SelfSemanticRole, interactive: boolean, splitAxis: number | null, depth: number }>}
 */
const ROLE_SPECS = [
  {
    selector: '.ink-brand, .ts-topbar, .ink-wizard-header, .wiz-header, .wiz-brand, .ink-upd-chrome, [data-self-role="titleHeader"]',
    role: 'titleHeader',
    interactive: false,
    splitAxis: null,
    depth: 1,
  },
  {
    selector: '.ink-sidebar, .ink-wizard-rail, .wiz-sidebar, [data-self-role="sidebarPanel"]',
    role: 'sidebarPanel',
    interactive: false,
    splitAxis: 1,
    depth: 1,
  },
  {
    selector: '.ink-main, .ink-wizard-body, .wiz-stage, .wiz-body, [data-self-role="mainPanel"]',
    role: 'mainPanel',
    interactive: false,
    splitAxis: 1,
    depth: 1,
  },
  {
    selector: '.ink-nav-spacer, [data-self-role="spacer"]',
    role: 'spacer',
    interactive: false,
    splitAxis: null,
    depth: 2,
  },
  {
    selector: '.ink-nav-item, .ink-nav, .ink-search-trigger, [data-self-role="navItem"]',
    role: 'navItem',
    interactive: true,
    splitAxis: null,
    depth: 2,
  },
  {
    selector: '.ink-group, .ink-pin-studio-bar, .ink-search-popover, .ink-compact-search-panel, [data-self-role="cardGroup"]',
    role: 'cardGroup',
    interactive: false,
    splitAxis: null,
    depth: 2,
  },
  {
    selector: '.ink-row, .ink-search-item, [data-self-role="rowItem"]',
    role: 'rowItem',
    interactive: false,
    splitAxis: null,
    depth: 3,
  },
  {
    selector:
      '.ink-win-btn, .ink-row-control button, .ink-row-control [role="switch"], .ink-row-control [role="radiogroup"], .ink-search-field, .ink-pin-studio-bar button, .ink-pin-color-btn, .timer-shell button, .ink-update-panel button, [data-self-role="interactiveControl"]',
    role: 'interactiveControl',
    interactive: true,
    splitAxis: null,
    depth: 4,
  },
];

const CARD_ROOT_SELECTOR =
  '.ink-pin-framed-card, .ink-pin-text-card, .ink-pin-color-card, .ink-pin-tiny-wrap, .ink-pin-img, .timer-shell, .ink-update-panel, .ink-settings-win, .ink-wizard-win, .wiz-shell';

/**
 * 요소가 화면에 실제로 그려져 있는지 확인한다.
 * @param {Element | null | undefined} el
 * @returns {boolean}
 */
function isVisibleBoxElement(el) {
  if (!el || typeof el.getBoundingClientRect !== 'function') return false;
  if (el.hasAttribute?.('hidden') || el.getAttribute?.('aria-hidden') === 'true') {
    if (!el.matches?.('.ink-nav-spacer')) return false;
  }
  const view = el.ownerDocument?.defaultView ?? (typeof window !== 'undefined' ? window : null);
  if (view && typeof view.getComputedStyle === 'function') {
    const cs = view.getComputedStyle(el);
    if (cs.display === 'none' || cs.visibility === 'hidden' || cs.opacity === '0') {
      return false;
    }
  }
  return true;
}

/**
 * 안정적인 비식별 FNV-1a 정수 식별자를 계산한다.
 * @param {string} key
 * @returns {number}
 */
function stableHash(key) {
  let h = 2166136261 >>> 0;
  for (let i = 0; i < key.length; i += 1) {
    h ^= key.charCodeAt(i);
    h = Math.imul(h, 16777619) >>> 0;
  }
  return h;
}

/**
 * 루트 DOM에서 비식별 기하 박스 목록(`SelfLayoutBox[]`)을 추출한다.
 * @param {HTMLElement | null | undefined} rootEl
 * @returns {SelfLayoutBox[]}
 */
export function collectSelfLayoutBoxes(rootEl) {
  if (!rootEl || typeof rootEl.getBoundingClientRect !== 'function') return [];

  /** @type {SelfLayoutBox[]} */
  const out = [];
  /** @type {Set<Element>} */
  const seenEls = new Set();
  /** @type {Set<string>} */
  const seenRectRoles = new Set();

  const pushBox = (el, role, interactive, splitAxis, depth, ordinal) => {
    if (out.length >= MAX_BOXES) return;
    if (!isVisibleBoxElement(el)) return;
    const rect = el.getBoundingClientRect();
    const x = Number(rect.left ?? rect.x ?? 0);
    const y = Number(rect.top ?? rect.y ?? 0);
    const w = Number(rect.width ?? 0);
    const h = Number(rect.height ?? 0);
    if (!Number.isFinite(x) || !Number.isFinite(y) || !Number.isFinite(w) || !Number.isFinite(h)) return;
    if (w < 2 || h < 2) return;
    const geomKey = `${role}:${Math.round(x * 2)}:${Math.round(y * 2)}:${Math.round(w * 2)}:${Math.round(h * 2)}`;
    if (seenRectRoles.has(geomKey)) return;
    seenRectRoles.add(geomKey);
    out.push({
      x,
      y,
      w,
      h,
      role,
      interactive: Boolean(interactive),
      splitAxis,
      depth,
      stableId: stableHash(`${role}#${ordinal}`),
    });
  };

  // PinView 같은 투명 외곽 창은 그림자 padding을 제외한 실제 카드 요소가 있으면 그것을 windowRoot로 쓴다.
  const cardEl =
    rootEl.classList?.contains('ink-pin-root') && typeof rootEl.querySelector === 'function'
      ? rootEl.querySelector(CARD_ROOT_SELECTOR)
      : null;
  const winEl = cardEl ?? rootEl;
  seenEls.add(winEl);
  pushBox(winEl, 'windowRoot', false, null, 0, 0);

  if (typeof rootEl.querySelectorAll !== 'function') {
    return out;
  }

  for (const spec of ROLE_SPECS) {
    if (out.length >= MAX_BOXES) break;
    const list = rootEl.querySelectorAll(spec.selector);
    let ordinal = 0;
    for (const el of list) {
      if (out.length >= MAX_BOXES) break;
      if (seenEls.has(el)) continue;
      seenEls.add(el);
      pushBox(el, spec.role, spec.interactive, spec.splitAxis, spec.depth, ordinal);
      ordinal += 1;
    }
  }

  return out;
}

/**
 * 박스 배열의 변화 여부를 빠르게 비교하기 위한 서명 문자열.
 * @param {SelfLayoutBox[]} boxes
 * @param {number} scale
 * @returns {string}
 */
export function layoutSignature(boxes, scale = 1) {
  let s = `${Math.round(scale * 1000)}|`;
  for (const b of boxes) {
    s += `${b.role}:${Math.round(b.x)}:${Math.round(b.y)}:${Math.round(b.w)}:${Math.round(b.h)};`;
  }
  return s;
}

/**
 * 창 루트에 DOM 레이아웃 보고자를 붙이고 해제 함수를 돌려준다.
 * ResizeObserver·MutationObserver·capture scroll·resize 이벤트를 rAF 1회로 병합하고
 * 동일 시그니처 중복 전송을 막는다.
 * @param {HTMLElement | null | undefined} rootEl
 * @param {{ reportSelfLayout?: (payload: { label?: string, boxes: SelfLayoutBox[], rev?: number, scale?: number }) => Promise<void> } | null | undefined} client
 * @param {string} label
 * @returns {() => void}
 */
export function attachSelfLayoutReporter(rootEl, client, label) {
  if (!rootEl || typeof client?.reportSelfLayout !== 'function') {
    return () => {};
  }

  let disposed = false;
  let rafId = null;
  /** @type {ReturnType<typeof setTimeout> | null} */
  let debounceTimer = null;
  let rev = 0;
  let prevSig = '';

  const flush = () => {
    rafId = null;
    if (disposed) return;
    const scale =
      typeof window !== 'undefined' && Number.isFinite(window.devicePixelRatio) && window.devicePixelRatio > 0
        ? window.devicePixelRatio
        : 1;
    const boxes = collectSelfLayoutBoxes(rootEl);
    if (boxes.length === 0) return;
    const vp =
      typeof window !== 'undefined' && Number.isFinite(window.innerWidth) && Number.isFinite(window.innerHeight)
        ? `${Math.round(window.innerWidth)}x${Math.round(window.innerHeight)}`
        : '';
    const sig = `${vp}@${layoutSignature(boxes, scale)}`;
    if (sig === prevSig) return;
    prevSig = sig;
    rev += 1;
    try {
      const res = client.reportSelfLayout({ label, boxes, rev, scale });
      if (res && typeof res.catch === 'function') {
        res.catch(() => {});
      }
    } catch {
      // 보고 실패는 UX를 막지 않음 (W+V 자동 폴백)
    }
  };

  const schedule = (immediate = false) => {
    if (disposed) return;
    if (immediate) {
      if (debounceTimer !== null) {
        clearTimeout(debounceTimer);
        debounceTimer = null;
      }
      if (rafId !== null) return;
      if (typeof requestAnimationFrame === 'function') {
        rafId = requestAnimationFrame(flush);
      } else {
        flush();
      }
      return;
    }
    if (debounceTimer !== null) return;
    debounceTimer = setTimeout(() => {
      debounceTimer = null;
      schedule(true);
    }, 150);
  };

  // 초기 마운트 직후 1회 보고
  schedule(true);

  const ro =
    typeof ResizeObserver === 'function'
      ? new ResizeObserver(() => schedule())
      : null;
  ro?.observe(rootEl);

  const mo =
    typeof MutationObserver === 'function'
      ? new MutationObserver(() => schedule())
      : null;
  mo?.observe(rootEl, {
    childList: true,
    subtree: true,
    attributes: true,
    attributeFilter: ['class', 'hidden', 'data-open', 'aria-expanded', 'data-active'],
  });

  const onScroll = () => schedule();
  const onResize = () => schedule();
  rootEl.addEventListener?.('scroll', onScroll, { capture: true, passive: true });
  if (typeof window !== 'undefined') {
    window.addEventListener?.('resize', onResize, { passive: true });
  }

  return () => {
    disposed = true;
    if (debounceTimer !== null) {
      clearTimeout(debounceTimer);
      debounceTimer = null;
    }
    if (rafId !== null && typeof cancelAnimationFrame === 'function') {
      cancelAnimationFrame(rafId);
      rafId = null;
    }
    ro?.disconnect();
    mo?.disconnect();
    rootEl.removeEventListener?.('scroll', onScroll, { capture: true });
    if (typeof window !== 'undefined') {
      window.removeEventListener?.('resize', onResize);
    }
  };
}
