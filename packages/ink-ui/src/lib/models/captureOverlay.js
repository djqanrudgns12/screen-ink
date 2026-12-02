// 캡처 오버레이(S07) 순수 모델 — 물리↔CSS 좌표, 확대경 샘플링·위치 뒤집기, 색 표기
import { eventToCombo } from './keyCombo.js';
import { normalizeCombo } from '../ink/drawKeys.js';
import { createWheelReader } from '../ink/zoomMotion.js';

export const MAGNIFIER_LENS = Object.freeze({
  width: 108,
  height: 84,
  zoom: 9,
  cols: 13,
  rows: 11,
  halfCols: 6,
  halfRows: 5,
  crossX: 50,
  crossY: 37,
  drawOffsetX: 50 - 6 * 9,
  drawOffsetY: 37 - 5 * 9,
});

/**
 * 오버레이 세션에서 이 창이 담당하는 모니터 항목을 찾는다.
 * @param {import('@screen-ink/client').OverlaySession | null | undefined} overlay
 * @param {number} monitorId
 * @returns {import('@screen-ink/client').OverlayMonitor | null}
 */
export function findMonitorForOverlay(overlay, monitorId) {
  if (!overlay || !Array.isArray(overlay.monitors)) return null;
  return overlay.monitors.find((m) => m.id === monitorId) ?? null;
}

/**
 * 논리 CSS 좌표(모니터 오버레이 창 안)를 반열린 `[bx, bx+bw) × [by, by+bh)` 물리 px 인덱스로 바꾼다.
 * 뷰포트 끝 경계(`local === viewport`)의 이탈은 `[bx, bx + bw - 1]`로 클램프하고,
 * 포인터 캡처 중 인접 모니터로 넘어간 드래그는 연속 좌표를 보존한다.
 * @param {number} clientX
 * @param {number} clientY
 * @param {{ bounds?: { x: number, y: number, w?: number, h?: number }, scale?: number } | null | undefined} monitor
 * @param {{ clampToBounds?: boolean }} [opts]
 * @returns {{ x: number, y: number }}
 */
export function clientToPhysicalPixel(clientX, clientY, monitor, opts = undefined) {
  const scale = monitor && typeof monitor.scale === 'number' && monitor.scale > 0 ? monitor.scale : 1;
  const bx = monitor?.bounds?.x ?? 0;
  const by = monitor?.bounds?.y ?? 0;
  const bw = monitor?.bounds?.w ?? 0;
  const bh = monitor?.bounds?.h ?? 0;
  let px = bx + Math.floor(clientX * scale);
  let py = by + Math.floor(clientY * scale);
  const clampAll = Boolean(opts?.clampToBounds);
  if (bw > 0) {
    const viewW = bw / scale;
    if (clampAll || (clientX >= -1e-3 && clientX <= viewW + 1e-3)) {
      px = Math.max(bx, Math.min(bx + bw - 1, px));
    }
  }
  if (bh > 0) {
    const viewH = bh / scale;
    if (clampAll || (clientY >= -1e-3 && clientY <= viewH + 1e-3)) {
      py = Math.max(by, Math.min(by + bh - 1, py));
    }
  }
  return { x: px, y: py };
}

/**
 * 논리 CSS 좌표(모니터 오버레이 창 안)를 가상 화면 물리 px 좌표로 바꾼다.
 * @param {number} clientX
 * @param {number} clientY
 * @param {{ bounds: { x: number, y: number, w: number, h: number }, scale?: number }} monitor
 * @returns {{ x: number, y: number }}
 */
export function clientToPhysical(clientX, clientY, monitor) {
  return clientToPhysicalPixel(clientX, clientY, monitor);
}

/**
 * 가상 화면 물리 px 좌표를 모니터 오버레이 창의 논리 CSS 좌표로 바꾼다.
 * @param {number} physX
 * @param {number} physY
 * @param {{ bounds: { x: number, y: number, w: number, h: number }, scale?: number }} monitor
 * @returns {{ x: number, y: number }}
 */
export function physicalToClient(physX, physY, monitor) {
  const scale = monitor && typeof monitor.scale === 'number' && monitor.scale > 0 ? monitor.scale : 1;
  const bx = monitor?.bounds?.x ?? 0;
  const by = monitor?.bounds?.y ?? 0;
  return {
    x: (physX - bx) / scale,
    y: (physY - by) / scale,
  };
}

/**
 * 물리 px 좌표가 해당 모니터 범위 안인지 판정한다.
 * @param {number} physX
 * @param {number} physY
 * @param {{ bounds: { x: number, y: number, w: number, h: number } } | null | undefined} monitor
 * @returns {boolean}
 */
export function isPhysicalPointInMonitor(physX, physY, monitor) {
  if (!monitor?.bounds) return false;
  const { x, y, w, h } = monitor.bounds;
  return physX >= x && physX < x + w && physY >= y && physY < y + h;
}

/**
 * 물리 px 사각형이 해당 모니터 범위와 겹치는지 판정한다(면적이 있는 겹침만 true).
 * @param {{ x: number, y: number, w: number, h: number } | null | undefined} rect
 * @param {{ bounds: { x: number, y: number, w: number, h: number } } | null | undefined} monitor
 * @returns {boolean}
 */
export function isPhysicalRectOverlappingMonitor(rect, monitor) {
  if (!rect || !monitor?.bounds) return false;
  if (rect.w <= 0 || rect.h <= 0) return false;
  const { x, y, w, h } = monitor.bounds;
  if (w <= 0 || h <= 0) return false;
  return rect.x < x + w && rect.x + rect.w > x && rect.y < y + h && rect.y + rect.h > y;
}

/**
 * 가상 화면 물리 px 사각형을 모니터 오버레이 창의 논리 CSS 사각형으로 바꾼다.
 * 좌표 = (rect - monitor.bounds) / scale.
 * @param {{ x: number, y: number, w: number, h: number }} rect
 * @param {{ bounds: { x: number, y: number, w: number, h: number }, scale?: number }} monitor
 * @returns {{ x: number, y: number, width: number, height: number }}
 */
export function physicalRectToClient(rect, monitor) {
  const scale = monitor && typeof monitor.scale === 'number' && monitor.scale > 0 ? monitor.scale : 1;
  const bx = monitor?.bounds?.x ?? 0;
  const by = monitor?.bounds?.y ?? 0;
  return {
    x: (rect.x - bx) / scale,
    y: (rect.y - by) / scale,
    width: rect.w / scale,
    height: rect.h / scale,
  };
}

/**
 * 세션의 첫 강조 사각형(물리 px)이 이 모니터와 겹치면 논리 CSS 사각형을 돌려주고, 아니면 null.
 * @param {{ x: number, y: number, w: number, h: number } | null | undefined} highlight
 * @param {{ bounds: { x: number, y: number, w: number, h: number }, scale?: number } | null | undefined} monitor
 * @returns {{ x: number, y: number, width: number, height: number } | null}
 */
export function resolveMonitorHighlight(highlight, monitor) {
  if (!highlight || !monitor) return null;
  if (!isPhysicalRectOverlappingMonitor(highlight, monitor)) return null;
  return physicalRectToClient(highlight, monitor);
}

/**
 * 전역 정수 물리 사각형 `physRect`을 대상 모니터의 CSS 좌표와 A-1 단일 표면 기하(공유 경계 4선·실제 외곽 변·실제 귀)로 변환한다.
 * - 독립 x/width 반올림 없이 공유 경계 `(edge - origin) / scale`만 사용한다(125/150/200% 이음새 0px 규칙).
 * - 모니터 접합부에 잘린 면에는 가짜 테두리/꺾쇠/손잡이가 생기지 않도록 실제 전역 외곽 변·귀 여부만 true로 표시한다.
 * @param {{ x: number, y: number, w: number, h: number } | null | undefined} physRect
 * @param {{ bounds: { x: number, y: number, w: number, h: number }, scale?: number } | null | undefined} monitor
 */
export function computeA1SelectionGeometry(physRect, monitor) {
  if (!physRect || !monitor?.bounds) return null;
  if (physRect.w <= 0 || physRect.h <= 0) return null;
  const { x: bx, y: by, w: bw, h: bh } = monitor.bounds;
  if (bw <= 0 || bh <= 0) return null;

  const L = Math.round(physRect.x);
  const T = Math.round(physRect.y);
  const R = L + Math.round(physRect.w);
  const B = T + Math.round(physRect.h);
  if (R <= L || B <= T) return null;

  const cL = Math.max(L, bx);
  const cT = Math.max(T, by);
  const cR = Math.min(R, bx + bw);
  const cB = Math.min(B, by + bh);
  if (cL >= cR || cT >= cB) return null;

  const scale = typeof monitor.scale === 'number' && monitor.scale > 0 ? monitor.scale : 1;
  const xL = (cL - bx) / scale;
  const xR = (cR - bx) / scale;
  const yT = (cT - by) / scale;
  const yB = (cB - by) / scale;

  const top = T >= by && T < by + bh;
  const bottom = B > by && B <= by + bh;
  const left = L >= bx && L < bx + bw;
  const right = R > bx && R <= bx + bw;

  const globalWidth = (R - L) / scale;
  const globalHeight = (B - T) / scale;
  const midX = ((L + R) / 2 - bx) / scale;
  const midY = ((T + B) / 2 - by) / scale;

  return {
    x: xL,
    y: yT,
    width: xR - xL,
    height: yB - yT,
    xL,
    xR,
    yT,
    yB,
    globalWidth,
    globalHeight,
    edges: { top, right, bottom, left },
    corners: {
      tl: top && left,
      tr: top && right,
      bl: bottom && left,
      br: bottom && right,
    },
    midX: globalWidth >= 48 && midX >= xL && midX <= xR ? midX : null,
    midY: globalHeight >= 48 && midY >= yT && midY <= yB ? midY : null,
  };
}

/**
 * CaptureView(우선) 또는 진입 첫 강조를 이 모니터의 SelectionFrame 속성으로 바꾼다.
 * view가 한 번 도착한 뒤에는 view.rect가 null이어도 옛 highlight로 되돌아가지 않는다.
 * 전 구간 0 ms 즉시 전환(`instant: true`) 원칙을 따른다(R-CAP-30 · 10 §6).
 * @param {import('@screen-ink/client').CaptureView | null | undefined} view
 * @param {{ x: number, y: number, w: number, h: number } | null | undefined} sessionHighlight
 * @param {{ bounds: { x: number, y: number, w: number, h: number }, scale?: number } | null | undefined} monitor
 */
export function resolveCaptureFrame(view, sessionHighlight, monitor) {
  if (!monitor) return null;
  if (view) {
    const a1 = computeA1SelectionGeometry(view.rect, monitor);
    if (!a1) return null;
    const css = physicalRectToClient(view.rect, monitor);
    return {
      ...css,
      x: a1.x,
      y: a1.y,
      width: a1.width,
      height: a1.height,
      unclipped: css,
      state: /** @type {'picking' | 'confirmed'} */ (view.phase === 'confirmed' ? 'confirmed' : 'picking'),
      instant: true,
      physRect: view.rect,
      a1,
    };
  }
  const a1 = computeA1SelectionGeometry(sessionHighlight, monitor);
  if (!a1) return null;
  const css = physicalRectToClient(sessionHighlight, monitor);
  return {
    x: a1.x,
    y: a1.y,
    width: a1.width,
    height: a1.height,
    unclipped: css,
    state: /** @type {'picking'} */ ('picking'),
    instant: true,
    physRect: sessionHighlight,
    a1,
  };
}

/** F2 창 캡처 강조 모서리 둥글기 기본값(CSS px, OS 기본값 상수 — 04 S10). */
export const WINDOW_CORNER_RADIUS = Object.freeze({
  macos: 10,
  windows: 8,
});

/**
 * F2 창 캡처 강조 모서리 둥글기(CSS px)를 계산한다.
 * 창 크기가 아주 작을 때는 짧은 변의 절반으로 가둔다.
 * @param {'windows' | 'macos' | string} [platform='windows']
 * @param {{ width?: number, height?: number, w?: number, h?: number } | null} [size]
 * @returns {number}
 */
export function windowCornerRadius(platform = 'windows', size = null) {
  const base = platform === 'macos' || platform === 'mac' ? WINDOW_CORNER_RADIUS.macos : WINDOW_CORNER_RADIUS.windows;
  if (!size) return base;
  const w = Number.isFinite(size.width) ? /** @type {number} */ (size.width) : Number.isFinite(size.w) ? /** @type {number} */ (size.w) : Infinity;
  const h = Number.isFinite(size.height) ? /** @type {number} */ (size.height) : Number.isFinite(size.h) ? /** @type {number} */ (size.h) : Infinity;
  const cap = Math.floor(Math.min(Math.max(0, w), Math.max(0, h)) / 2);
  return Number.isFinite(cap) ? Math.min(base, cap) : base;
}

/**
 * 캡처 세션 종류(`sessionKind`)에 따른 `SelectionFrame` 변형.
 * F2(`window`)만 둥근 주황 테두리(`window`)를 쓰고, F1(`region`)·녹화(`record`)는 기존 네 귀 꺾쇠를 유지한다.
 * @param {'region' | 'window' | 'record' | string | null | undefined} sessionKind
 * @returns {'region' | 'window'}
 */
export function selectionFrameVariant(sessionKind) {
  return sessionKind === 'window' ? 'window' : 'region';
}

/**
 * 물리 px 사각형 크기를 고정폭 배지 문자열(`718×40`)로 바꾼다.
 * @param {{ w: number, h: number } | null | undefined} rect
 * @returns {string}
 */
export function formatRectSize(rect) {
  if (!rect || !Number.isFinite(rect.w) || !Number.isFinite(rect.h)) return '';
  const w = Math.round(rect.w);
  const h = Math.round(rect.h);
  if (w <= 0 || h <= 0) return '';
  return `${w}×${h}`;
}

/**
 * 물리 px 안내선 선분을 이 모니터 영역([bx, bx+bw] × [by, by+bh], 경계 포함)으로 자르고 논리 CSS 좌표로 바꾼다.
 * 겹치지 않거나 길이가 0이면 null.
 * @param {{ x1: number, y1: number, x2: number, y2: number } | null | undefined} guide
 * @param {{ bounds: { x: number, y: number, w: number, h: number }, scale?: number } | null | undefined} monitor
 * @returns {{ x1: number, y1: number, x2: number, y2: number } | null}
 */
export function clipGuideToMonitor(guide, monitor) {
  if (!guide || !monitor?.bounds) return null;
  const { x: bx, y: by, w: bw, h: bh } = monitor.bounds;
  if (bw <= 0 || bh <= 0) return null;

  const { x1, y1, x2, y2 } = guide;
  if (![x1, y1, x2, y2].every(Number.isFinite)) return null;

  const minX = bx;
  const maxX = bx + bw;
  const minY = by;
  const maxY = by + bh;

  const dx = x2 - x1;
  const dy = y2 - y1;
  let t0 = 0;
  let t1 = 1;

  const clip = (p, q) => {
    if (p === 0) return q >= 0;
    const r = q / p;
    if (p < 0) {
      if (r > t1) return false;
      if (r > t0) t0 = r;
    } else {
      if (r < t0) return false;
      if (r < t1) t1 = r;
    }
    return true;
  };

  if (
    !clip(-dx, x1 - minX) ||
    !clip(dx, maxX - x1) ||
    !clip(-dy, y1 - minY) ||
    !clip(dy, maxY - y1)
  ) {
    return null;
  }

  const cx1 = x1 + t0 * dx;
  const cy1 = y1 + t0 * dy;
  const cx2 = x1 + t1 * dx;
  const cy2 = y1 + t1 * dy;

  if (Math.abs(cx2 - cx1) < 1e-6 && Math.abs(cy2 - cy1) < 1e-6) {
    return null;
  }

  const p1 = physicalToClient(cx1, cy1, monitor);
  const p2 = physicalToClient(cx2, cy2, monitor);
  return { x1: p1.x, y1: p1.y, x2: p2.x, y2: p2.y };
}

/**
 * 자석 안내선 배열에서 이 모니터와 겹치는 부분만 골라 논리 CSS 선분 배열로 바꾼다.
 * @param {{ x1: number, y1: number, x2: number, y2: number }[] | null | undefined} guides
 * @param {{ bounds: { x: number, y: number, w: number, h: number }, scale?: number } | null | undefined} monitor
 * @returns {{ x1: number, y1: number, x2: number, y2: number }[]}
 */
export function resolveMonitorGuides(guides, monitor) {
  if (!Array.isArray(guides) || !monitor) return [];
  const out = [];
  for (const g of guides) {
    const clipped = clipGuideToMonitor(g, monitor);
    if (clipped) out.push(clipped);
  }
  return out;
}

/**
 * 포인터·마우스 이벤트를 CaptureInput('move'|'down'|'up'|'dblclick')으로 바꾼다.
 * 좌클릭(0)·우클릭(2) 외 버튼은 무시한다.
 * @param {'move' | 'down' | 'up' | 'dblclick'} type
 * @param {{ clientX: number, clientY: number, button?: number } | null | undefined} event
 * @param {{ bounds: { x: number, y: number, w: number, h: number }, scale?: number } | null | undefined} monitor
 * @param {{ left: number, top: number } | null | undefined} [rootRect]
 * @returns {import('@screen-ink/client').CaptureInput | null}
 */
export function toCapturePointerInput(type, event, monitor, rootRect = null) {
  if (!event || !monitor) return null;
  if (!Number.isFinite(event.clientX) || !Number.isFinite(event.clientY)) return null;
  const localX = rootRect ? event.clientX - rootRect.left : event.clientX;
  const localY = rootRect ? event.clientY - rootRect.top : event.clientY;
  const { x, y } = clientToPhysical(localX, localY, monitor);

  if (type === 'move') {
    return { type: 'move', x, y };
  }
  if (event.button !== 0 && event.button !== 2) {
    return null;
  }
  return { type, x, y, button: event.button };
}

/**
 * 휠 이벤트를 CaptureInput('wheel')으로 바꾼다. 위(deltaY < 0) = -1(넓히기), 아래 = 1(좁히기).
 * @param {{ deltaY?: number } | null | undefined} event
 * @returns {{ type: 'wheel', dy: -1 | 1 } | null}
 */
export function toCaptureWheelInput(event) {
  if (!event || !Number.isFinite(event.deltaY) || event.deltaY === 0) return null;
  return { type: 'wheel', dy: event.deltaY < 0 ? -1 : 1 };
}

/**
 * 범위 고르기 휠(사건 하나에 ±1칸). 마우스 휠 칸인지는 판서와 같은 판정(`zoomMotion.createWheelReader`)으로 가린다.
 * 마우스 휠 칸(맥 천천히 한 칸 = 4.000244 px, Windows 120 단위, 줄·쪽 단위)은 사건마다 바로 한 칸 —
 * 예전 36 px 누적 + 180 ms 초기화로는 맥에서 천천히 굴리면 아무리 굴려도 반응하지 않았다.
 * 트랙패드·고해상도 휠은 예전 감도 그대로: `notchPx`(36 CSS px)를 모아 한 칸, 한 사건이 80 px 이상이면 바로 한 칸.
 * `idleResetMs` 넘게 쉬거나 방향이 바뀌면 모은 것을 버린다.
 * @param {{ platform?: 'windows' | 'macos' | (() => 'windows' | 'macos'), notchPx?: number, idleResetMs?: number }} [opts]
 */
export function createWheelAccumulator(opts = undefined) {
  const notchPx = opts?.notchPx ?? 36;
  const idleResetMs = opts?.idleResetMs ?? 180;
  const reader = createWheelReader(opts?.platform ?? 'windows');
  let accum = 0;
  let lastSign = 0;
  let lastTs = 0;
  return {
    /**
     * @param {{ deltaY?: number, deltaMode?: number, wheelDeltaY?: number, timeStamp?: number } | null | undefined} event
     * @returns {{ type: 'wheel', dy: -1 | 1 } | null}
     */
    push(event) {
      if (!event || typeof event.deltaY !== 'number' || !Number.isFinite(event.deltaY) || event.deltaY === 0) return null;
      const ts = typeof event.timeStamp === 'number' && Number.isFinite(event.timeStamp) && event.timeStamp > 0 ? event.timeStamp : Date.now();
      const w = reader.read(/** @type {{ deltaY: number, deltaMode?: number, wheelDeltaY?: number }} */ (event), ts);
      if (!w) return null;
      const sign = w.notches < 0 ? -1 : 1;
      if ((lastTs > 0 && ts - lastTs > idleResetMs) || (lastSign !== 0 && sign !== lastSign)) {
        accum = 0;
      }
      lastTs = ts;
      lastSign = sign;
      const dyRaw = event.deltaY;
      if (w.discrete || Math.abs(dyRaw) >= 80) {
        accum = 0;
        return { type: 'wheel', dy: sign };
      }
      // 트랙패드(연속 판정은 늘 픽셀 단위 사건): notchPx가 차면 한 칸, 사건 하나에 한 칸까지
      accum += dyRaw;
      if (Math.abs(accum) >= notchPx) {
        accum -= sign * notchPx;
        if (Math.abs(accum) >= notchPx) accum = 0;
        return { type: 'wheel', dy: sign };
      }
      return null;
    },
    reset() {
      accum = 0;
      lastSign = 0;
      lastTs = 0;
    },
  };
}

const CAPTURE_ALWAYS_PREVENT_CODES = new Set([
  'Escape',
  'Tab',
  'Enter',
  'NumpadEnter',
  'ArrowUp',
  'ArrowDown',
  'ArrowLeft',
  'ArrowRight',
  'AltLeft',
  'AltRight',
]);

const CAPTURE_PLAIN_PREVENT_CODES = new Set([
  'KeyW',
  'KeyA',
  'KeyS',
  'KeyD',
  'KeyR',
  'KeyC',
  'Comma',
  'Period',
  'Backquote',
  'Slash',
]);

const CAPTURE_PLAIN_PREVENT_KEYS = new Set(['Escape', 'Tab', 'Enter', '?', ',', '.', '`']);

/**
 * 캡처 오버레이 keydown에서 브라우저 기본 동작(Tab 포커스·Ctrl+A/C/S/V·방향키 스크롤·Alt 메뉴 등)을 막을지 판정한다.
 * `opts.combos` / `opts.platform`이 주어지면 `c-pin`(Ctrl+V) 등 활성 캡처 단축키까지 동적으로 막는다.
 * @param {{ key?: string, code?: string, ctrlKey?: boolean, shiftKey?: boolean, altKey?: boolean, metaKey?: boolean } | null | undefined} event
 * @param {{ combos?: Record<string, string> | null, platform?: 'windows' | 'macos' }} [opts]
 * @returns {boolean}
 */
export function shouldPreventCaptureKey(event, opts = {}) {
  if (!event) return false;
  const code = event.code || '';
  const key = event.key || '';
  const platform = opts.platform === 'macos' ? 'macos' : 'windows';

  if (CAPTURE_ALWAYS_PREVENT_CODES.has(code) || key === 'Escape' || key === 'Tab' || key === 'Enter' || key === 'Alt') {
    return true;
  }
  const combo = eventToCombo(event, platform);
  if (combo && opts.combos) {
    for (const [id, raw] of Object.entries(opts.combos)) {
      if (id.startsWith('c-') && raw && raw.toLowerCase() === combo.toLowerCase()) {
        return true;
      }
    }
  }
  const primaryOnly = platform === 'macos' ? Boolean(event.metaKey && !event.ctrlKey && !event.altKey) : Boolean(event.ctrlKey && !event.altKey && !event.metaKey);
  if (primaryOnly) {
    if (code === 'KeyA' || code === 'KeyC' || /^[acAC]$/.test(key)) return true;
    if (!opts.combos && (code === 'KeyS' || code === 'KeyV' || /^[svSV]$/.test(key))) return true;
    return false;
  }
  if (!event.ctrlKey && !event.altKey && !event.metaKey) {
    if (CAPTURE_PLAIN_PREVENT_CODES.has(code) || CAPTURE_PLAIN_PREVENT_KEYS.has(key)) {
      return true;
    }
  }
  return false;
}

/**
 * 키보드 이벤트를 CaptureInput('key')으로 바꾼다.
 * 한글 IME 조합 중에도 물리 code를 그대로 넘겨 Rust가 판단할 수 있게 한다.
 * @param {{ key?: string, code?: string, ctrlKey?: boolean, shiftKey?: boolean, altKey?: boolean } | null | undefined} event
 * @returns {{ type: 'key', key: string, code: string, ctrl: boolean, shift: boolean, alt: boolean } | null}
 */
export function toCaptureKeyInput(event) {
  if (!event) return null;
  const key = typeof event.key === 'string' ? event.key : '';
  const code = typeof event.code === 'string' ? event.code : '';
  if (!key && !code) return null;
  return {
    type: 'key',
    key,
    code,
    ctrl: Boolean(event.ctrlKey),
    shift: Boolean(event.shiftKey),
    alt: Boolean(event.altKey),
    meta: Boolean(event.metaKey),
  };
}

/**
 * 확대경과 클립보드는 고르기 입력과 같은 가상 화면 물리 좌표에서 원본 화소를 읽는다.
 * @param {{x: number, y: number}} cursor
 * @param {{bounds: {x: number, y: number, w: number, h: number}}} monitor
 */
export function magnifierImagePixel(cursor, monitor) {
  if (!isPhysicalPointInMonitor(cursor.x, cursor.y, monitor)) return null;
  return { x: cursor.x - monitor.bounds.x, y: cursor.y - monitor.bounds.y };
}

/**
 * 뷰포트 CSS 좌표를 오프스크린 정지 이미지의 정수 픽셀 좌표로 바꾼다.
 * 실제 오버레이 창(뷰포트 = 물리/scale, 이미지 = 물리)에서는 clientX*scale과 1:1이다.
 * @param {number} clientX
 * @param {number} clientY
 * @param {number} viewportW
 * @param {number} viewportH
 * @param {number} imageW
 * @param {number} imageH
 * @returns {{ x: number, y: number }}
 */
export function clientToImagePixel(clientX, clientY, viewportW, viewportH, imageW, imageH) {
  if (viewportW <= 0 || viewportH <= 0 || imageW <= 0 || imageH <= 0) {
    return { x: 0, y: 0 };
  }
  const rawX = Math.floor((clientX / viewportW) * imageW);
  const rawY = Math.floor((clientY / viewportH) * imageH);
  return {
    x: Math.max(0, Math.min(imageW - 1, rawX)),
    y: Math.max(0, Math.min(imageH - 1, rawY)),
  };
}

/**
 * 중심 픽셀 주변에서 getImageData로 읽을 안전한 이미지 사각형과 패치 안 붙여넣기 오프셋을 계산한다.
 * @param {number} centerX
 * @param {number} centerY
 * @param {number} imageW
 * @param {number} imageH
 * @param {number} [halfCols]
 * @param {number} [halfRows]
 * @returns {{ sx: number, sy: number, sw: number, sh: number, dstCol: number, dstRow: number }}
 */
export function computeSampleRect(
  centerX,
  centerY,
  imageW,
  imageH,
  halfCols = MAGNIFIER_LENS.halfCols,
  halfRows = MAGNIFIER_LENS.halfRows,
) {
  const x0 = centerX - halfCols;
  const y0 = centerY - halfRows;
  const x1 = centerX + halfCols + 1;
  const y1 = centerY + halfRows + 1;

  const sx = Math.max(0, Math.min(imageW, x0));
  const sy = Math.max(0, Math.min(imageH, y0));
  const ex = Math.max(0, Math.min(imageW, x1));
  const ey = Math.max(0, Math.min(imageH, y1));

  return {
    sx,
    sy,
    sw: Math.max(0, ex - sx),
    sh: Math.max(0, ey - sy),
    dstCol: sx - x0,
    dstRow: sy - y0,
  };
}

/**
 * getImageData 결과를 13×11 확대경 패치 버퍼와 가운데 픽셀 RGB로 정리한다.
 * 화면 가장자리 밖 칸은 투명(0,0,0,0)으로 비워 둔다.
 * @param {Uint8ClampedArray} srcData
 * @param {{ sw: number, sh: number, dstCol: number, dstRow: number }} rect
 * @param {number} [cols]
 * @param {number} [rows]
 * @param {number} [halfCols]
 * @param {number} [halfRows]
 * @returns {{ data: Uint8ClampedArray, width: number, height: number, centerRgb: [number, number, number] }}
 */
export function buildMagnifierPatch(
  srcData,
  rect,
  cols = MAGNIFIER_LENS.cols,
  rows = MAGNIFIER_LENS.rows,
  halfCols = MAGNIFIER_LENS.halfCols,
  halfRows = MAGNIFIER_LENS.halfRows,
) {
  const data = new Uint8ClampedArray(cols * rows * 4);
  const { sw, sh, dstCol, dstRow } = rect;

  for (let row = 0; row < sh; row += 1) {
    const targetRow = dstRow + row;
    if (targetRow < 0 || targetRow >= rows) continue;
    for (let col = 0; col < sw; col += 1) {
      const targetCol = dstCol + col;
      if (targetCol < 0 || targetCol >= cols) continue;
      const sIdx = (row * sw + col) * 4;
      const dIdx = (targetRow * cols + targetCol) * 4;
      data[dIdx] = srcData[sIdx];
      data[dIdx + 1] = srcData[sIdx + 1];
      data[dIdx + 2] = srcData[sIdx + 2];
      data[dIdx + 3] = srcData[sIdx + 3];
    }
  }

  const cIdx = (halfRows * cols + halfCols) * 4;
  /** @type {[number, number, number]} */
  const centerRgb =
    data[cIdx + 3] > 0 ? [data[cIdx], data[cIdx + 1], data[cIdx + 2]] : [255, 255, 255];

  return { data, width: cols, height: rows, centerRgb };
}

/**
 * 커서 위치와 뷰포트 크기에 따라 확대경 좌표와 반대쪽 뒤집기(flipX·flipY)를 계산한다.
 * 기본은 커서 오른쪽 아래, 화면 가장자리에 닿으면 반대쪽으로 넘긴다.
 * @param {number} cursorX
 * @param {number} cursorY
 * @param {number} viewportW
 * @param {number} viewportH
 * @param {number} [boxW=196]
 * @param {number} [boxH=111]
 * @param {{ offset?: number, margin?: number }} [opts]
 * @returns {{ x: number, y: number, flipX: boolean, flipY: boolean }}
 */
export function computeMagnifierPosition(
  cursorX,
  cursorY,
  viewportW,
  viewportH,
  boxW = 196,
  boxH = 111,
  { offset = 18, margin = 8 } = {},
) {
  const flipX = cursorX + offset + boxW > viewportW - margin;
  const flipY = cursorY + offset + boxH > viewportH - margin;

  const rawX = flipX ? cursorX - offset - boxW : cursorX + offset;
  const rawY = flipY ? cursorY - offset - boxH : cursorY + offset;

  const maxX = Math.max(margin, viewportW - boxW - margin);
  const maxY = Math.max(margin, viewportH - boxH - margin);

  return {
    x: Math.round(Math.max(margin, Math.min(maxX, rawX))),
    y: Math.round(Math.max(margin, Math.min(maxY, rawY))),
    flipX,
    flipY,
  };
}

/**
 * 채널 값을 0~255 정수로 맞춘다.
 * @param {number} n
 * @returns {number}
 */
export function clampByte(n) {
  if (!Number.isFinite(n)) return 0;
  return Math.max(0, Math.min(255, Math.round(n)));
}

/**
 * RGB 배열을 `#RRGGBB` 대문자 표기로 바꾼다.
 * @param {[number, number, number] | number[]} rgb
 * @returns {string}
 */
export function formatHex(rgb) {
  const r = clampByte(rgb?.[0] ?? 0).toString(16).padStart(2, '0');
  const g = clampByte(rgb?.[1] ?? 0).toString(16).padStart(2, '0');
  const b = clampByte(rgb?.[2] ?? 0).toString(16).padStart(2, '0');
  return `#${(r + g + b).toUpperCase()}`;
}

/**
 * RGB 배열을 `R, G, B` 표기로 바꾼다.
 * @param {[number, number, number] | number[]} rgb
 * @returns {string}
 */
export function formatRgb(rgb) {
  return `${clampByte(rgb?.[0] ?? 0)}, ${clampByte(rgb?.[1] ?? 0)}, ${clampByte(rgb?.[2] ?? 0)}`;
}

/**
 * 선택된 표기 방식('hex' | 'rgb')으로 색 문자열을 돌려준다.
 * @param {[number, number, number] | number[]} rgb
 * @param {'hex' | 'rgb'} [format='hex']
 * @returns {string}
 */
export function formatColor(rgb, format = 'hex') {
  return format === 'rgb' ? formatRgb(rgb) : formatHex(rgb);
}

/**
 * HEX ↔ RGB 색 표기를 전환한다(Shift).
 * @param {'hex' | 'rgb'} format
 * @returns {'hex' | 'rgb'}
 */
export function toggleColorFormat(format) {
  return format === 'rgb' ? 'hex' : 'rgb';
}

/**
 * 확정 범위에서 손잡이를 조작할 때만 인라인 커서를 쓴다.
 * @param {string | undefined} state
 * @param {string | null} tool
 * @param {boolean} eyedropper
 * @param {string} cursor
 */
export function overlayGripCursor(state, tool, eyedropper, cursor, draggingGrip = false) {
  return (state === 'confirmed' || draggingGrip) && !tool && !eyedropper && cursor ? cursor : undefined;
}

/**
 * 캡처 오버레이 하단/상단 보조 안내 알약(`ink-stage-hint`)의 문구 키와 위치를 계산한다.
 * 고르기 단계(`hover`/`drag`)에서는 섬 자체가 안내이므로 중복 알약을 띄우지 않는다(04-screens.md "안내는 섬 하나").
 * @param {{
 *   phase?: string | null,
 *   annotTool?: string | null,
 *   eyedropperActive?: boolean,
 *   islandAtBottom?: boolean,
 *   toolbarAtBottom?: boolean,
 *   workTopPx?: number,
 * }} [opts]
 * @returns {{ key: string, placement: 'top' | 'bottom', topPx: number | null } | null}
 */
export function resolveCaptureStageHint({
  phase = 'hover',
  annotTool = null,
  eyedropperActive = false,
  islandAtBottom = false,
  toolbarAtBottom = false,
  workTopPx = 0,
} = {}) {
  let key = null;
  if (eyedropperActive) key = 'capture.hint.eyedropper';
  else if (annotTool) key = 'capture.hint.annotating';
  else if (phase === 'confirmed') key = 'capture.hint.confirmed';
  if (!key) return null;

  if (islandAtBottom) {
    const safeWorkTop = Number.isFinite(workTopPx) ? Math.max(0, workTopPx) : 0;
    return { key, placement: 'top', topPx: Math.max(16, Math.round(safeWorkTop) + 16) };
  }
  if (toolbarAtBottom) return null;
  return { key, placement: 'bottom', topPx: null };
}

/**
 * 사용자 지정 선택(fixed·freehand·scroll)에서 `c-cancel`·`c-copy` 사용자 재지정 조합을 판정한다.
 * - `c-cancel`(기본 `Esc`) 또는 순수 `Esc` → `'cancel'` (취소 우선)
 * - `sessionKind === 'fixed'`일 때 `c-copy`(기본 `Enter`) 또는 순수 `Enter` → `'submit'`
 * - 한글 IME 조합 중(`Process`)이어도 물리 `code` 기반 `eventToCombo`로 판정한다.
 * @param {{ key?: string, code?: string, ctrlKey?: boolean, shiftKey?: boolean, altKey?: boolean, metaKey?: boolean } | null | undefined} event
 * @param {{ sessionKind?: string, combos?: Record<string, string> | null, platform?: 'windows' | 'macos' }} [opts]
 * @returns {'cancel' | 'submit' | null}
 */
export function resolveCustomSelectionKey(event, { sessionKind = '', combos = null, platform = 'windows' } = {}) {
  if (!event) return null;
  const resolvedPlatform = platform === 'macos' ? 'macos' : 'windows';
  const combo = eventToCombo(event, resolvedPlatform);
  const cancelNorm = normalizeCombo(combos?.['c-cancel'] || 'Esc', resolvedPlatform) || 'Esc';
  const isPureEsc = combo === 'Esc' || (!combo && event.key === 'Escape' && !event.ctrlKey && !event.altKey && !event.shiftKey && !event.metaKey);
  if ((combo && combo.toLowerCase() === cancelNorm.toLowerCase()) || isPureEsc) {
    return 'cancel';
  }
  if (sessionKind === 'fixed') {
    const copyNorm = normalizeCombo(combos?.['c-copy'] || 'Enter', resolvedPlatform) || 'Enter';
    const isPureEnter = combo === 'Enter' || (!combo && event.key === 'Enter' && !event.ctrlKey && !event.altKey && !event.shiftKey && !event.metaKey);
    if ((combo && combo.toLowerCase() === copyNorm.toLowerCase()) || isPureEnter) {
      return 'submit';
    }
  }
  return null;
}

/**
 * 고정 영역 미리보기 사각형(물리 px)을 계산한다 — Rust `capture_extra.rs` Fixed 분기와 정확히 같은 정수 식.
 * @param {{ x: number, y: number } | null | undefined} point
 * @param {[number, number] | number[] | null | undefined} fixedSize
 * @param {{ x: number, y: number, w: number, h: number } | null | undefined} bounds
 * @returns {{ x: number, y: number, w: number, h: number } | null}
 */
export function computeFixedCaptureRect(point, fixedSize, bounds) {
  if (!point || !fixedSize || !bounds) return null;
  if (!(bounds.w > 0) || !(bounds.h > 0)) return null;
  const rawW = Number(fixedSize[0]);
  const rawH = Number(fixedSize[1]);
  if (!Number.isFinite(rawW) || !Number.isFinite(rawH) || rawW <= 0 || rawH <= 0) return null;
  const w = Math.max(1, Math.min(Math.round(rawW), bounds.w));
  const h = Math.max(1, Math.min(Math.round(rawH), bounds.h));
  const clampAxis = (v, lo, hi) => Math.max(lo, Math.min(hi, v));
  const x = clampAxis(Math.round(point.x) - Math.floor(w / 2), bounds.x, bounds.x + bounds.w - w);
  const y = clampAxis(Math.round(point.y) - Math.floor(h / 2), bounds.y, bounds.y + bounds.h - h);
  return { x, y, w, h };
}

/**
 * 사용자 지정 선택(고정·스크롤) 크기 배지가 화면 네 모서리에서 잘리지 않도록 좌표를 계산한다.
 * @param {{ x: number, y: number, w: number, h: number } | null | undefined} clientRect
 * @param {{ w: number, h: number }} viewport
 * @param {string} badgeText
 * @returns {{ x: number, y: number }}
 */
export function computeCustomBadgePosition(clientRect, viewport, badgeText = '') {
  if (!clientRect) return { x: 0, y: 0 };
  const vw = Math.max(0, viewport?.w ?? 0);
  const vh = Math.max(0, viewport?.h ?? 0);
  const edge = 8;
  const gap = 6;
  const bw = Math.max(64, Math.ceil(18 + String(badgeText).length * 6.8));
  const bh = 24;
  const clamp = (v, lo, hi) => Math.max(lo, Math.min(hi, v));
  const x = Math.round(clamp(clientRect.x, edge, Math.max(edge, vw - bw - edge)));
  const below = clientRect.y + clientRect.h + gap;
  if (below + bh <= vh - edge) {
    return { x, y: Math.round(Math.max(edge, below)) };
  }
  const above = clientRect.y - bh - gap;
  if (above >= edge) {
    return { x, y: Math.round(Math.min(Math.max(edge, vh - bh - edge), above)) };
  }
  const insideY = clamp(clientRect.y + edge, edge, Math.max(edge, vh - bh - edge));
  return { x, y: Math.round(insideY) };
}
