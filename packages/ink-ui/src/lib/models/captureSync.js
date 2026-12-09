// F1 캡처 실시간 동기화·자석·낙관적 로컬 드래그·Reconcile·M-CAP-SYNC 계측 순수 모델 (R-CAP-30)

import { isPhysicalPointInMonitor } from './captureOverlay.js';

export const DRAG_SLOP = 4;
export const GRAB_LOGICAL = 8;
export const RELEASE_LOGICAL = 12;
export const GRIP_LOGICAL = 6;
export const SPAN_PAD_LOGICAL = 120;
export const FAST_STEP_LOGICAL = 36;

// CaptureView.gestureId는 숫자다. 상위 비트는 세션의 모니터 슬롯(1부터), 하위 32비트는 그 창의 누름 순번이다.
// gestureSeq는 별도로 앱이 배정하므로 다른 창의 누름 응답을 기다리지 않아도 출처가 겹치지 않는다.
const PRESS_STRIDE = 2 ** 32;

/**
 * 모니터 배율을 반영한 클릭/드래그 판정 슬롭(물리 px, Rust `selection::drag_slop_px`와 동일).
 * @param {number} scale
 * @returns {number}
 */
export function dragSlopPx(scale) {
  const s = typeof scale === 'number' && Number.isFinite(scale) && scale > 0 ? scale : 1;
  return Math.max(DRAG_SLOP, Math.round(DRAG_SLOP * s));
}

/**
 * 정렬된 정수 목록 `sorted`에서 `v`와 가장 가까운 값(`|x - v| <= within`)을 찾는다.
 * 거리가 같으면 더 작은(왼쪽/위쪽) 값을 고른다(Rust `magnet::nearest`와 동일).
 * @param {number[]} sorted
 * @param {number} v
 * @param {number} within
 * @returns {number | null}
 */
function nearest(sorted, v, within) {
  if (!Array.isArray(sorted) || sorted.length === 0) return null;
  let lo = 0;
  let hi = sorted.length;
  while (lo < hi) {
    const mid = (lo + hi) >>> 1;
    if (sorted[mid] < v) lo = mid + 1;
    else hi = mid;
  }
  const cand = [];
  if (lo > 0) cand.push(sorted[lo - 1]);
  if (lo < sorted.length) cand.push(sorted[lo]);
  let best = null;
  let bestDist = Infinity;
  for (const x of cand) {
    const d = Math.abs(x - v);
    if (d <= within && d < bestDist) {
      bestDist = d;
      best = x;
    }
  }
  return best;
}

/**
 * 한 점을 경계 목록 `edges`에 흡착/유지한다(8/12 논리 px × 배율 히스테리시스).
 * @param {{ x: number, y: number }} p
 * @param {{ xs: number[], ys: number[] }} edges
 * @param {number} scale
 * @param {{ x: number | null, y: number | null }} state
 * @returns {{ x: number, y: number }}
 */
export function snapPoint(p, edges, scale, state) {
  const s = typeof scale === 'number' && Number.isFinite(scale) && scale > 0 ? scale : 1;
  const grab = Math.round(GRAB_LOGICAL * s);
  const release = Math.round(RELEASE_LOGICAL * s);

  const axis = (v, list, key) => {
    const held = state[key];
    if (held !== null && held !== undefined) {
      if (Math.abs(v - held) <= release) {
        return held;
      }
      state[key] = null;
    }
    const n = nearest(list, v, grab);
    if (n !== null) {
      state[key] = n;
      return n;
    }
    return v;
  };

  return {
    x: axis(p.x, edges?.xs ?? [], 'x'),
    y: axis(p.y, edges?.ys ?? [], 'y'),
  };
}

/** @param {number[]} sorted @param {number} val */
function binaryHas(sorted, val) {
  let lo = 0;
  let hi = sorted.length;
  while (lo < hi) {
    const mid = (lo + hi) >>> 1;
    if (sorted[mid] < val) lo = mid + 1;
    else hi = mid;
  }
  return lo < sorted.length && sorted[lo] === val;
}

/**
 * 2D 공간 스팬 겹침 + 빠른 이동 억제 기반 자석 스냅(Rust `magnet::snap_point_spatial`과 동일).
 * @param {{ x: number, y: number }} p
 * @param {[number, number]} spanX
 * @param {[number, number]} spanY
 * @param {{ xs?: number[], ys?: number[], rects?: Array<{ x: number, y: number, w: number, h: number }> } | null | undefined} edges
 * @param {number} scale
 * @param {boolean} allowNewGrab
 * @param {{ x: number | null, y: number | null }} state
 * @returns {{ x: number, y: number }}
 */
export function snapPointSpatial(p, spanX, spanY, edges, scale, allowNewGrab, state) {
  const s = typeof scale === 'number' && Number.isFinite(scale) && scale > 0 ? scale : 1;
  const grab = Math.round(GRAB_LOGICAL * s);
  const release = Math.round(RELEASE_LOGICAL * s);
  const pad = Math.round(SPAN_PAD_LOGICAL * s);

  const xs = Array.isArray(edges?.xs) ? edges.xs : [];
  const ys = Array.isArray(edges?.ys) ? edges.ys : [];
  const rects = Array.isArray(edges?.rects) ? edges.rects : [];

  const yLo = Math.min(spanY[0], spanY[1]) - pad;
  const yHi = Math.max(spanY[0], spanY[1]) + pad;
  const xLo = Math.min(spanX[0], spanX[1]) - pad;
  const xHi = Math.max(spanX[0], spanX[1]) + pad;

  const axis = (v, globalList, key, isX) => {
    const oLo = isX ? yLo : xLo;
    const oHi = isX ? yHi : xHi;
    const activeRect = (r) => (isX ? r.y + r.h >= oLo && r.y <= oHi : r.x + r.w >= oLo && r.x <= oHi);
    const held = state[key];
    if (held !== null && held !== undefined) {
      const inGlobal = binaryHas(globalList, held);
      const inRects =
        !inGlobal &&
        rects.some((r) => activeRect(r) && (isX ? r.x === held || r.x + r.w === held : r.y === held || r.y + r.h === held));
      if (Math.abs(v - held) <= release && (inGlobal || inRects)) {
        return held;
      }
      state[key] = null;
    }
    if (!allowNewGrab) return v;

    let best = nearest(globalList, v, grab);
    let bestDist = best !== null ? Math.abs(best - v) : Infinity;
    for (const r of rects) {
      if (!activeRect(r)) continue;
      const e0 = isX ? r.x : r.y;
      const e1 = isX ? r.x + r.w : r.y + r.h;
      for (const cand of [e0, e1]) {
        const d = Math.abs(cand - v);
        if (d <= grab && (d < bestDist || (d === bestDist && (best === null || cand < best)))) {
          best = cand;
          bestDist = d;
        }
      }
    }
    if (best !== null) {
      state[key] = best;
      return best;
    }
    return v;
  };

  return {
    x: axis(p.x, xs, 'x', true),
    y: axis(p.y, ys, 'y', false),
  };
}

/** @param {any} grip */
export function isCornerGrip(grip) {
  return Boolean(grip && grip.kind === 'edges' && (grip.left || grip.right) && (grip.top || grip.bottom));
}

/** @param {number} v @param {number} lo @param {number} hi */
function clampInt(v, lo, hi) {
  if (v < lo) return lo;
  if (v > hi) return hi;
  return v;
}

/**
 * 두 점 → 가상 화면 `bounds` 안 사각형(끝 포함 아님, 최소 1×1).
 * Rust `magnet::rect_between_clamped`와 비트·정수 동일 규칙.
 * @param {{ x: number, y: number }} a
 * @param {{ x: number, y: number }} b
 * @param {{ x: number, y: number, w: number, h: number } | null | undefined} bounds
 * @returns {{ x: number, y: number, w: number, h: number }}
 */
export function rectBetweenClamped(a, b, bounds) {
  if (!bounds || bounds.w <= 0 || bounds.h <= 0) {
    const x0 = Math.min(a.x, b.x);
    const y0 = Math.min(a.y, b.y);
    const x1 = Math.max(a.x, b.x);
    const y1 = Math.max(a.y, b.y);
    return { x: x0, y: y0, w: Math.max(1, x1 - x0), h: Math.max(1, y1 - y0) };
  }
  const br = bounds.x + bounds.w;
  const bb = bounds.y + bounds.h;
  const ax = clampInt(a.x, bounds.x, br);
  const ay = clampInt(a.y, bounds.y, bb);
  const bx = clampInt(b.x, bounds.x, br);
  const by = clampInt(b.y, bounds.y, bb);
  const x = clampInt(Math.min(ax, bx), bounds.x, br - 1);
  const y = clampInt(Math.min(ay, by), bounds.y, bb - 1);
  const r = clampInt(Math.max(ax, bx), x + 1, br);
  const bot = clampInt(Math.max(ay, by), y + 1, bb);
  return { x, y, w: r - x, h: bot - y };
}

/**
 * 확정 사각형의 잡힌 부위 판정(Rust `selection::grip_at`과 동일).
 * @param {{ x: number, y: number, w: number, h: number }} rect
 * @param {{ x: number, y: number }} p
 * @param {number} tol
 */
export function gripAt(rect, p, tol) {
  const t = Math.max(1, tol);
  const r = rect.x + rect.w;
  const b = rect.y + rect.h;
  if (p.x < rect.x - t || p.x > r + t || p.y < rect.y - t || p.y > b + t) return null;
  const pick = (da, db) => {
    const na = Math.abs(da) <= t;
    const nb = Math.abs(db) <= t;
    if (na && nb) {
      return [Math.abs(da) <= Math.abs(db), Math.abs(da) > Math.abs(db)];
    }
    return [na, nb];
  };
  const [left, right] = pick(p.x - rect.x, p.x - r);
  const [top, bottom] = pick(p.y - rect.y, p.y - b);
  if (left || right || top || bottom) {
    return { kind: 'edges', left, top, right, bottom };
  }
  if (p.x >= rect.x && p.x < r && p.y >= rect.y && p.y < b) {
    return { kind: 'move' };
  }
  return null;
}

/**
 * 확정한 범위를 `from` → `to`로 끈 결과(Rust `selection::adjust_rect_ext`와 동일).
 * @param {{ x: number, y: number, w: number, h: number }} base
 * @param {{ kind: 'move' } | { kind: 'edges', left: boolean, top: boolean, right: boolean, bottom: boolean }} grip
 * @param {{ x: number, y: number }} from
 * @param {{ x: number, y: number }} to
 * @param {{ x: number, y: number, w: number, h: number }} bounds
 * @param {boolean} [shiftLock=false]
 */
export function adjustRectExt(base, grip, from, to, bounds, shiftLock = false) {
  if (grip.kind === 'move') {
    const x = clampInt(base.x + to.x - from.x, bounds.x, Math.max(bounds.x, bounds.x + bounds.w - base.w));
    const y = clampInt(base.y + to.y - from.y, bounds.y, Math.max(bounds.y, bounds.y + bounds.h - base.h));
    return { x, y, w: base.w, h: base.h };
  }
  if (bounds.w <= 0 || bounds.h <= 0) return { ...bounds };
  const br = bounds.x + bounds.w;
  const bb = bounds.y + bounds.h;
  const cx = clampInt(to.x, bounds.x, br);
  const cy = clampInt(to.y, bounds.y, bb);
  if (shiftLock && (grip.left || grip.right) && (grip.top || grip.bottom) && base.w > 0 && base.h > 0) {
    const ax = grip.right ? base.x : base.x + base.w;
    const ay = grip.bottom ? base.y : base.y + base.h;
    const dx = cx - ax;
    const dy = cy - ay;
    const sx = dx < 0 ? -1 : dx > 0 ? 1 : grip.right ? 1 : -1;
    const sy = dy < 0 ? -1 : dy > 0 ? 1 : grip.bottom ? 1 : -1;
    const aw = Math.abs(dx);
    const ah = Math.abs(dy);
    const roundPos = (v) => Math.floor(v + 0.5);
    const bw = base.w;
    const bh = base.h;
    let w;
    let h;
    if (aw * bh >= ah * bw) {
      w = Math.max(1, aw);
      h = Math.max(1, roundPos((w * bh) / bw));
    } else {
      h = Math.max(1, ah);
      w = Math.max(1, roundPos((h * bw) / bh));
    }
    const maxW = Math.max(1, sx > 0 ? br - ax : ax - bounds.x);
    const maxH = Math.max(1, sy > 0 ? bb - ay : ay - bounds.y);
    if (w > maxW) {
      w = maxW;
      h = clampInt(roundPos((w * bh) / bw), 1, maxH);
    }
    if (h > maxH) {
      h = maxH;
      w = clampInt(roundPos((h * bw) / bh), 1, maxW);
    }
    return rectBetweenClamped({ x: ax, y: ay }, { x: ax + sx * w, y: ay + sy * h }, bounds);
  }
  const l = grip.left ? cx : base.x;
  const r = grip.right ? cx : base.x + base.w;
  const t = grip.top ? cy : base.y;
  const b = grip.bottom ? cy : base.y + base.h;
  const x = clampInt(Math.min(l, r), bounds.x, br - 1);
  const y = clampInt(Math.min(t, b), bounds.y, bb - 1);
  const right = clampInt(Math.max(l, r), x + 1, br);
  const bottom = clampInt(Math.max(t, b), y + 1, bb);
  return { x, y, w: right - x, h: bottom - y };
}

/**
 * 확정한 범위를 `from` → `to`로 끈 결과(Rust `selection::adjust_rect`와 동일).
 * @param {{ x: number, y: number, w: number, h: number }} base
 * @param {{ kind: 'move' } | { kind: 'edges', left: boolean, top: boolean, right: boolean, bottom: boolean }} grip
 * @param {{ x: number, y: number }} from
 * @param {{ x: number, y: number }} to
 * @param {{ x: number, y: number, w: number, h: number }} bounds
 */
export function adjustRect(base, grip, from, to, bounds) {
  return adjustRectExt(base, grip, from, to, bounds, false);
}

/**
 * 표시 상태 변화 여부 판정용 경량 시그니처(무효 에코 스킵용).
 * @param {any} view
 * @returns {string}
 */
export function visualSignatureOf(view) {
  if (!view) return '';
  const r = view.rect;
  const rectKey = r ? `${r.x},${r.y},${r.w},${r.h}` : 'null';
  const guides = Array.isArray(view.guides) ? view.guides.map((g) => `${g.x1},${g.y1},${g.x2},${g.y2}`).join(';') : '';
  const ev = Array.isArray(view.evidence) ? view.evidence.length : 0;
  return `${view.session ?? ''}|${view.phase ?? ''}|${rectKey}|${guides}|${view.magnet ? 1 : 0}|${view.cursorIncluded ? 1 : 0}|${view.help ? 1 : 0}|${view.annotTool ?? ''}|${ev}|${view.edgeBump ?? 0}`;
}

/**
 * @param {{ x: number, y: number, w: number, h: number }} rect
 * @param {{ x: number | null, y: number | null }} state
 */
export function guidesOf(rect, state) {
  const out = [];
  if (state.x !== null && state.x !== undefined) {
    out.push({ x1: state.x, y1: rect.y, x2: state.x, y2: rect.y + rect.h });
  }
  if (state.y !== null && state.y !== undefined) {
    out.push({ x1: rect.x, y1: state.y, x2: rect.x + rect.w, y2: state.y });
  }
  return out;
}

/**
 * 점 `p`에서 가장 가까운 모니터 배율을 찾는다(Rust `MonitorLayout::nearest`와 동일).
 * @param {Array<{ bounds: { x: number, y: number, w: number, h: number }, scale?: number }>} monitors
 * @param {{ x: number, y: number }} p
 */
export function scaleAt(monitors, p) {
  if (!Array.isArray(monitors) || monitors.length === 0) return 1;
  let best = monitors[0];
  let bestDist = Infinity;
  for (const m of monitors) {
    if (isPhysicalPointInMonitor(p.x, p.y, m)) {
      return typeof m.scale === 'number' && m.scale > 0 ? m.scale : 1;
    }
    const dx = p.x < m.bounds.x ? m.bounds.x - p.x : p.x >= m.bounds.x + m.bounds.w ? p.x - (m.bounds.x + m.bounds.w) : 0;
    const dy = p.y < m.bounds.y ? m.bounds.y - p.y : p.y >= m.bounds.y + m.bounds.h ? p.y - (m.bounds.y + m.bounds.h) : 0;
    const d2 = dx * dx + dy * dy;
    if (d2 < bestDist) {
      bestDist = d2;
      best = m;
    }
  }
  return typeof best?.scale === 'number' && best.scale > 0 ? best.scale : 1;
}

/**
 * @param {Array<{ bounds: { x: number, y: number, w: number, h: number } }>} monitors
 */
export function virtualBoundsOf(monitors) {
  if (!Array.isArray(monitors) || monitors.length === 0) {
    return { x: 0, y: 0, w: 0, h: 0 };
  }
  let x0 = Infinity;
  let y0 = Infinity;
  let x1 = -Infinity;
  let y1 = -Infinity;
  for (const m of monitors) {
    x0 = Math.min(x0, m.bounds.x);
    y0 = Math.min(y0, m.bounds.y);
    x1 = Math.max(x1, m.bounds.x + m.bounds.w);
    y1 = Math.max(y1, m.bounds.y + m.bounds.h);
  }
  return { x: x0, y: y0, w: Math.max(0, x1 - x0), h: Math.max(0, y1 - y0) };
}

/** @param {number[]} arr */
function summaryStats(arr) {
  if (!arr.length) return { n: 0, p50: 0, p95: 0, max: 0 };
  const s = [...arr].sort((a, b) => a - b);
  const pct = (p) => s[Math.min(s.length - 1, Math.max(0, Math.ceil((p / 100) * s.length) - 1))];
  return { n: s.length, p50: pct(50), p95: pct(95), max: s[s.length - 1] };
}

/**
 * `M-CAP-SYNC` 개인정보 0 구간 히스토그램 수집기(좌표·창 제목·이미지 저장 0건).
 */
export function createSyncMetricsCollector() {
  /** @type {number[]} */
  const inputToPaint = [];
  /** @type {number[]} */
  const ipcRoundTrip = [];
  /** @type {number[]} */
  const remoteApply = [];
  /** @type {number[]} */
  const eventToNextRaf = [];
  /** @type {number[]} */
  const renderTask = [];
  let coalescedSamples = 0;
  let batchesSent = 0;
  let staleSeqDiscarded = 0;
  let reconcileCount = 0;
  let channelEvents = 0;
  let dragFrames = 0;
  let jankFrames = 0;

  return {
    recordInputToPaint(ms) {
      if (Number.isFinite(ms) && ms >= 0 && inputToPaint.length < 4000) inputToPaint.push(ms);
    },
    recordIpcRoundTrip(ms) {
      if (Number.isFinite(ms) && ms >= 0 && ipcRoundTrip.length < 4000) ipcRoundTrip.push(ms);
    },
    recordRemoteApply(ms) {
      if (Number.isFinite(ms) && ms >= 0 && remoteApply.length < 4000) remoteApply.push(ms);
    },
    recordEventToNextRaf(ms) {
      if (Number.isFinite(ms) && ms >= 0 && ms <= 500 && eventToNextRaf.length < 4000) eventToNextRaf.push(ms);
    },
    recordDragFrameDelta(dtMs, budgetMs = 16.67) {
      if (!Number.isFinite(dtMs) || dtMs <= 0 || dtMs > 200) return;
      dragFrames += 1;
      if (dtMs > budgetMs * 1.5) jankFrames += 1;
    },
    recordRenderTask(ms) {
      if (Number.isFinite(ms) && ms >= 0 && ms <= 500 && renderTask.length < 4000) renderTask.push(ms);
    },
    addCoalesced(n) {
      coalescedSamples += Math.max(0, n | 0);
    },
    incBatch() {
      batchesSent += 1;
    },
    incStale() {
      staleSeqDiscarded += 1;
    },
    incReconcile() {
      reconcileCount += 1;
    },
    incChannelEvent() {
      channelEvents += 1;
    },
    summary() {
      const i2p = summaryStats(inputToPaint);
      const rtt = summaryStats(ipcRoundTrip);
      const rem = summaryStats(remoteApply);
      const raf = summaryStats(eventToNextRaf);
      const task = summaryStats(renderTask);
      return {
        samples: i2p.n,
        p50Ms: i2p.p50,
        p95Ms: i2p.p95,
        maxMs: i2p.max,
        rttP50Ms: rtt.p50,
        rttP95Ms: rtt.p95,
        remoteP50Ms: rem.p50,
        remoteP95Ms: rem.p95,
        coalescedSamples,
        batchesSent,
        staleSeqDiscarded,
        reconcileCount,
        channelEvents,
        eventToNextRafP50Ms: raf.p50,
        eventToNextRafP95Ms: raf.p95,
        jankRatio: dragFrames > 0 ? jankFrames / dragFrames : 0,
        renderTaskP95Ms: task.p95,
      };
    },
  };
}

/**
 * 캡처 제스처 상태·낙관적 로컬 드래그·순서 보존 배치·(session, gestureId, seq) 조정을 관리한다.
 * @param {{
 *   sendInput: (input: any) => Promise<{gestureId: number} | null | void> | void,
 *   nowMs?: () => number,
 * }} opts
 */
export function createCaptureSyncController({ sendInput, nowMs = () => (typeof performance !== 'undefined' ? performance.now() : Date.now()) }) {
  /** @type {number | null} */
  let session = null;
  let monitors = /** @type {any[]} */ ([]);
  /** @type {any | null} */
  let ownerMonitor = null;
  let virtualBounds = { x: 0, y: 0, w: 0, h: 0 };
  let allowLocalDrag = true;
  let magnetEnabled = true;

  let gestureSeq = 0;
  let monitorSlot = 0;
  let pressCount = 0;
  let serial = 0;
  const pending = new Set();
  let nextSeq = 0;
  let lastAckedSeq = 0;
  let lastViewSeq = 0;
  let altDown = false;
  let shiftDown = false;
  let extrapolatingPaused = false;
  let inFlight = false;
  /** @type {Array<{ x: number, y: number, alt: boolean, shift: boolean, seq: number, sentAt: number }>} */
  let queuedMoves = [];
  /** @type {Array<{ x: number, y: number, alt: boolean, shift: boolean, seq: number, sentAt: number }>} */
  let unackedSamples = [];
  /** @type {Map<number, number>} */
  const sentTimeBySeq = new Map();
  /** @param {number} seq @param {number} ts */
  function recordSentTime(seq, ts) {
    sentTimeBySeq.set(seq, ts);
    if (sentTimeBySeq.size > 256) {
      const oldest = sentTimeBySeq.keys().next().value;
      if (oldest !== undefined) sentTimeBySeq.delete(oldest);
    }
  }
  let ipcChain = Promise.resolve();
  let metrics = createSyncMetricsCollector();

  /** @type {{
   *   gestureId: number,
   *   pressId?: number,
   *   acknowledgedId?: number,
   *   downSeq: number,
   *   released: boolean,
   *   upSeq: number,
   *   mode: 'armed' | 'drag' | 'adjust',
   *   grip: any,
   *   down: { x: number, y: number },
   *   anchor: { x: number, y: number } | null,
   *   base: { x: number, y: number, w: number, h: number } | null,
   *   from: { x: number, y: number } | null,
   *   edges: { xs: number[], ys: number[], rects?: any[] },
   *   snapState: { x: number | null, y: number | null },
   *   lastRaw: { x: number, y: number } | null,
   *   fastStreak: number,
   *   cur: { x: number, y: number } | null,
   *   localView: any | null,
   *   authorityConfirmed: boolean,
   *   serverSnapState: { x: number | null, y: number | null },
   *   serverLastRaw: { x: number, y: number } | null,
   *   serverFastStreak: number,
   *   serverAlt: boolean | null,
   * } | null} */
  let active = null;

  /** @type {any | null} */
  let serverView = null;

  /** @param {any} input @param {typeof active} [gesture] */
  function enqueueRpc(input, gesture = null) {
    const sess = session;
    const proposed = gesture?.gestureId;
    // 포인터 입력 전의 휠은 기존 순서로 호버 단계를 고른다. 첫 포인터부터 창 순번을 사용한다.
    const hoverWheel = input.type === 'wheel' && serial === 0;
    const order = monitorSlot && sess !== null && !hoverWheel
      ? { session: sess, monitorId: ownerMonitor.id, serial: ++serial, pressId: gesture?.pressId }
      : undefined;
    const send = async () => {
      if (session !== sess) return;
      const payload = gesture ? { ...input, gestureId: gesture.acknowledgedId ?? proposed } : input;
      const result = sendInput(order ? { ...payload, order } : payload);
      if (input.type !== 'gestureDown' || !gesture || !result) {
        await result;
        return;
      }
      const acknowledged = Promise.resolve(result).then((ack) => {
        if (!ack || session !== sess || !Number.isSafeInteger(ack.gestureId) || ack.gestureId <= 0) return;
        gesture.acknowledgedId = ack.gestureId;
        gesture.gestureId = ack.gestureId;
        gestureSeq = Math.max(gestureSeq, ack.gestureId);
        if (gesture.localView) gesture.localView.gestureId = ack.gestureId;
      });
      if (order) return acknowledged;
      // 모니터 정보가 없는 호출은 기존 번호 기반 입력 계약을 사용한다.
      let timeout;
      try {
        await Promise.race([acknowledged, new Promise((resolve) => { timeout = setTimeout(resolve, 250); })]);
      } finally {
        clearTimeout(timeout);
      }
    };
    const cancel = (input.type === 'key' && (input.key === 'Escape' || input.code === 'Escape'))
      || (input.type === 'command' && input.name === 'cancel');
    if (order || cancel) {
      const delivery = cancel ? send() : ipcChain.then(send);
      const rpc = delivery.catch(() => {
        // 재전송해도 같은 창 순번은 서비스에서 한 번만 적용한다.
        if (order && ['gestureDown', 'gestureUp', 'cancelGesture'].includes(input.type)) return send();
      }).catch(() => {});

      pending.add(rpc);
      void rpc.then(() => pending.delete(rpc));
      return rpc;
    }
    ipcChain = ipcChain.then(send).catch(() => {});
    return ipcChain;
  }

  function flushPendingBatchIfReady() {
    if (session === null || inFlight || queuedMoves.length === 0) return;
    const batch = queuedMoves.splice(0, queuedMoves.length);
    inFlight = true;
    metrics.incBatch();
    // 비제스처 호버 이동에서는 gestureId를 비워 타 모니터 제스처 후 순번 역전 드롭을 방지한다.
    const gesture = active && !active.released ? active : null;
    const sess = session;
    const payload = {
      type: 'moveBatch',
      session: sess,
      samples: batch.map((s) => ({ x: s.x, y: s.y, alt: s.alt, shift: s.shift, seq: s.seq })),
    };
    enqueueRpc(payload, gesture).then(() => {
      if (session !== sess) return;
      inFlight = false;
      if (queuedMoves.length > 0) {
        flushPendingBatchIfReady();
      }
    });
  }

  /** @param {{ lastRaw: { x: number, y: number } | null, fastStreak: number }} g @param {{ x: number, y: number }} p @param {number} scale */
  function stepAllowGrab(g, p, scale) {
    const s = typeof scale === 'number' && Number.isFinite(scale) && scale > 0 ? scale : 1;
    const maxStep = Math.round(FAST_STEP_LOGICAL * s);
    let allow = true;
    if (g.lastRaw === null) {
      g.fastStreak = 0;
    } else {
      const step = Math.max(Math.abs(p.x - g.lastRaw.x), Math.abs(p.y - g.lastRaw.y));
      if (step > maxStep) {
        g.fastStreak = Math.min(255, (g.fastStreak ?? 0) + 1);
        allow = g.fastStreak < 2;
      } else {
        g.fastStreak = 0;
      }
    }
    g.lastRaw = { x: p.x, y: p.y };
    return allow;
  }

  /** @param {{ x: number, y: number }} p @param {boolean} alt @param {boolean} [shift=shiftDown] @param {any} [g=active] @param {boolean} [useStepFilter=true] */
  function stepGestureSample(p, alt, shift = shiftDown, g = active, useStepFilter = true) {
    if (!g) return;
    const useMagnet = magnetEnabled && !alt;
    if (g.mode === 'armed') {
      const slop = dragSlopPx(scaleAt(monitors, g.down));
      const far = Math.abs(p.x - g.down.x) > slop || Math.abs(p.y - g.down.y) > slop;
      if (!far) return;
      if (g.grip && g.base) {
        g.mode = 'adjust';
        g.from = g.from ?? g.down;
        g.snapState = { x: null, y: null };
        g.lastRaw = null;
        g.fastStreak = 0;
      } else {
        g.mode = 'drag';
        const sSnap = { x: null, y: null };
        g.anchor = useMagnet
          ? snapPointSpatial(g.down, [g.down.x, g.down.x], [g.down.y, g.down.y], g.edges, scaleAt(monitors, g.down), true, sSnap)
          : { ...g.down };
        g.snapState = { x: null, y: null };
        g.lastRaw = null;
        g.fastStreak = 0;
      }
    }

    const s = scaleAt(monitors, p);
    const allowNewGrab = useStepFilter ? stepAllowGrab(g, p, s) : ((g.fastStreak = 0), true);

    if (g.mode === 'drag' && g.anchor) {
      let curPt;
      if (useMagnet) {
        const spanX = /** @type {[number, number]} */ ([Math.min(g.anchor.x, p.x), Math.max(g.anchor.x, p.x)]);
        const spanY = /** @type {[number, number]} */ ([Math.min(g.anchor.y, p.y), Math.max(g.anchor.y, p.y)]);
        curPt = snapPointSpatial(p, spanX, spanY, g.edges, s, allowNewGrab, g.snapState);
      } else {
        g.snapState = { x: null, y: null };
        curPt = { ...p };
      }
      g.cur = curPt;
      const rect = rectBetweenClamped(g.anchor, curPt, virtualBounds);
      g.localView = {
        ...(serverView ?? {}),
        session,
        gestureId: g.gestureId,
        seq: nextSeq,
        phase: 'drag',
        rect,
        path: [],
        level: -1,
        guides: guidesOf(rect, g.snapState),
        magnet: useMagnet,
      };
    } else if (g.mode === 'adjust' && g.base && g.grip && g.from) {
      const shiftCorner = Boolean(shift) && isCornerGrip(g.grip);
      let to;
      if (useMagnet && g.grip.kind !== 'move' && !shiftCorner) {
        const lx = g.grip.left ? p.x : g.base.x;
        const rx = g.grip.right ? p.x : g.base.x + g.base.w;
        const ty = g.grip.top ? p.y : g.base.y;
        const by = g.grip.bottom ? p.y : g.base.y + g.base.h;
        to = snapPointSpatial(
          p,
          [Math.min(lx, rx), Math.max(lx, rx)],
          [Math.min(ty, by), Math.max(ty, by)],
          g.edges,
          s,
          allowNewGrab,
          g.snapState,
        );
      } else {
        g.snapState = { x: null, y: null };
        to = { ...p };
      }
      g.cur = to;
      const rect = adjustRectExt(g.base, g.grip, g.from, to, virtualBounds, shiftCorner);
      g.localView = {
        ...(serverView ?? {}),
        session,
        gestureId: g.gestureId,
        seq: nextSeq,
        phase: 'drag',
        rect,
        path: [],
        level: -1,
        guides: guidesOf(rect, g.snapState),
        magnet: useMagnet,
      };
    }
  }

  function currentActiveView() {
    if (active && (active.mode === 'drag' || active.mode === 'adjust') && active.localView && !extrapolatingPaused) {
      return active.localView;
    }
    return serverView;
  }

  return {
    /** @param {{ session: number | null, monitors: any[], ownerMonitor: any, allowLocalDrag?: boolean, magnetEnabled?: boolean }} init */
    resetSession(init) {
      if (session !== init.session) {
        pressCount = 0;
        serial = 0;
        pending.clear();
      }
      session = init.session;
      monitors = Array.isArray(init.monitors) ? init.monitors : [];
      ownerMonitor = init.ownerMonitor ?? null;
      monitorSlot = monitors.findIndex((m) => m.id === ownerMonitor?.id) + 1;
      allowLocalDrag = init.allowLocalDrag ?? true;
      magnetEnabled = init.magnetEnabled ?? true;
      virtualBounds = virtualBoundsOf(monitors);
      gestureSeq = 0;
      nextSeq = 0;
      lastAckedSeq = 0;
      lastViewSeq = 0;
      altDown = false;
      shiftDown = false;
      extrapolatingPaused = false;
      inFlight = false;
      queuedMoves = [];
      unackedSamples = [];
      sentTimeBySeq.clear();
      active = null;
      serverView = null;
      metrics = createSyncMetricsCollector();
    },

    get currentView() {
      return currentActiveView();
    },

    get activeGestureId() {
      return active && !active.released ? active.gestureId : 0;
    },

    get activeGrip() {
      return active && !active.released ? active.grip : null;
    },

    get isPendingRelease() {
      return Boolean(active && active.released);
    },

    get metrics() {
      return metrics;
    },

    /** @param {{ x: number, y: number }} p @param {0 | 2} button @param {boolean} [alt=false] @param {boolean} [shift=shiftDown] */
    onPointerDown(p, button, alt = false, shift = shiftDown) {
      if (session === null) return;
      altDown = Boolean(alt);
      shiftDown = Boolean(shift);
      const interrupted = active && !active.released ? active : null;
      if (interrupted && button === 0) this.onPointerCancelOrLost();
      // 아직 보내지 않은 호버 표본이 새 누름의 끌기로 들어가지 않게 한다.
      if (queuedMoves.length) {
        void enqueueRpc({ type: 'moveBatch', session, samples: queuedMoves.splice(0) }, interrupted);
      }
      unackedSamples = [];
      const seq = ++nextSeq;
      recordSentTime(seq, nowMs());
      if (button === 0 && allowLocalDrag) {
        gestureSeq += 1;
        const confirmedRect =
          serverView?.phase === 'confirmed' && serverView?.rect
            ? serverView.rect
            : active?.released && active.localView?.rect
              ? active.localView.rect
              : null;
        const monScale = scaleAt(monitors, p);
        const grip = confirmedRect ? gripAt(confirmedRect, p, Math.round(GRIP_LOGICAL * monScale)) : null;
        const edges =
          grip?.kind === 'move'
            ? { xs: [], ys: [], rects: [] }
            : ownerMonitor
              ? {
                  xs: [ownerMonitor.bounds.x, ownerMonitor.bounds.x + ownerMonitor.bounds.w].sort((a, b) => a - b),
                  ys: [ownerMonitor.bounds.y, ownerMonitor.bounds.y + ownerMonitor.bounds.h].sort((a, b) => a - b),
                  rects: [],
                }
              : { xs: [], ys: [], rects: [] };
        active = {
          gestureId: gestureSeq,
          pressId: monitorSlot ? monitorSlot * PRESS_STRIDE + ++pressCount : undefined,
          downSeq: seq,
          released: false,
          upSeq: 0,
          mode: 'armed',
          grip,
          down: { x: p.x, y: p.y },
          anchor: grip ? null : { x: p.x, y: p.y },
          base: grip && confirmedRect ? { ...confirmedRect } : null,
          from: grip ? { x: p.x, y: p.y } : null,
          edges,
          snapState: { x: null, y: null },
          lastRaw: null,
          fastStreak: 0,
          cur: null,
          localView: null,
          authorityConfirmed: false,
          serverSnapState: { x: null, y: null },
          serverLastRaw: null,
          serverFastStreak: 0,
          serverAlt: altDown,
        };
        extrapolatingPaused = false;
      } else {
        active = null;
        queuedMoves = [];
        unackedSamples = [];
      }
      void enqueueRpc({
        type: 'gestureDown',
        x: p.x,
        y: p.y,
        button,
        alt: altDown,
        shift: shiftDown,
        seq,
      }, button === 2 ? interrupted : active);
    },

    /**
     * @param {Array<{ x: number, y: number, inside?: boolean, shift?: boolean }>} samples
     * @param {boolean} [alt=altDown]
     * @param {boolean} [shift=shiftDown]
     */
    onPointerMoveSamples(samples, alt = altDown, shift = shiftDown) {
      if (session === null || !Array.isArray(samples) || samples.length === 0) return;
      altDown = Boolean(alt);
      shiftDown = Boolean(shift);
      metrics.addCoalesced(samples.length);
      const now = nowMs();

      for (const s of samples) {
        const sShift = s.shift !== undefined ? Boolean(s.shift) : shiftDown;
        const lastQueued = queuedMoves[queuedMoves.length - 1];
        if (lastQueued && lastQueued.x === s.x && lastQueued.y === s.y && lastQueued.alt === altDown && lastQueued.shift === sShift) {
          continue;
        }
        const seq = ++nextSeq;
        recordSentTime(seq, now);
        const item = { x: s.x, y: s.y, alt: altDown, shift: sShift, seq, sentAt: now };
        queuedMoves.push(item);

        const inside = s.inside !== undefined ? s.inside : ownerMonitor ? isPhysicalPointInMonitor(s.x, s.y, ownerMonitor) : true;
        if (!inside) {
          extrapolatingPaused = true;
        } else if (extrapolatingPaused) {
          extrapolatingPaused = false;
        }

        if (active && !active.released) {
          unackedSamples.push(item);
          if (inside) {
            stepGestureSample(s, altDown, sShift, active, true);
          }
        }
      }
      flushPendingBatchIfReady();
    },

    /** @param {boolean} down */
    onAltChange(down) {
      if (session === null) return;
      const next = Boolean(down);
      if (next === altDown) return;
      altDown = next;
      const seq = ++nextSeq;
      recordSentTime(seq, nowMs());
      const hasLive = Boolean(active && !active.released);
      if (hasLive && active && (active.mode === 'drag' || active.mode === 'adjust') && active.cur && !extrapolatingPaused) {
        const pt = unackedSamples[unackedSamples.length - 1] ?? active.cur;
        unackedSamples.push({ x: pt.x, y: pt.y, alt: altDown, shift: shiftDown, seq, sentAt: nowMs() });
        stepGestureSample(pt, altDown, shiftDown, active, false);
      }
      void enqueueRpc({ type: 'alt', down: altDown, seq }, hasLive ? active : null);
    },

    /** @param {boolean} down */
    onShiftChange(down) {
      if (session === null) return;
      const next = Boolean(down);
      if (next === shiftDown) return;
      shiftDown = next;
      const seq = ++nextSeq;
      recordSentTime(seq, nowMs());
      const hasLive = Boolean(active && !active.released);
      if (hasLive && active && (active.mode === 'drag' || active.mode === 'adjust') && active.cur && !extrapolatingPaused) {
        const pt = unackedSamples[unackedSamples.length - 1] ?? active.cur;
        unackedSamples.push({ x: pt.x, y: pt.y, alt: altDown, shift: shiftDown, seq, sentAt: nowMs() });
        stepGestureSample(pt, altDown, shiftDown, active, false);
      }
      void enqueueRpc({ type: 'shift', down: shiftDown, seq }, hasLive ? active : null);
    },

    /** @param {{ x: number, y: number }} p @param {0 | 2} button @param {boolean} [alt=altDown] @param {boolean} [shift=shiftDown] */
    onPointerUp(p, button, alt = altDown, shift = shiftDown) {
      if (session === null) return;
      altDown = Boolean(alt);
      shiftDown = Boolean(shift);
      const seq = ++nextSeq;
      recordSentTime(seq, nowMs());
      const tailMoves = queuedMoves.splice(0, queuedMoves.length).map((s) => ({
        x: s.x,
        y: s.y,
        alt: s.alt,
        shift: s.shift,
        seq: s.seq,
      }));
      const gesture = active && !active.released ? active : null;
      if (button === 0 && active && !active.released) {
        if (active.mode === 'armed') {
          // 클릭(슬롭 이내)은 버튼 해제 즉시 제스처를 종료해 후속 이동이 좀비 드래그로 승격되지 않게 한다.
          active = null;
          unackedSamples = [];
          extrapolatingPaused = false;
        } else {
          if (ownerMonitor && isPhysicalPointInMonitor(p.x, p.y, ownerMonitor)) {
            stepGestureSample(p, altDown, shiftDown, active, false);
          }
          // 드래그·조정은 권위 confirmed가 올 때까지 localView만 동결 유지하고 추가 이동/부활을 차단한다.
          active.released = true;
          active.upSeq = seq;
          unackedSamples = [];
        }
      }
      void enqueueRpc({
        type: 'gestureUp',
        x: p.x,
        y: p.y,
        button,
        alt: altDown,
        shift: shiftDown,
        seq,
        tailMoves,
      }, gesture);
    },

    onPointerCancelOrLost() {
      if (session === null) return;
      queuedMoves = [];
      unackedSamples = [];
      extrapolatingPaused = false;
      if (!active || active.released) return;
      const gesture = active;
      active = null;
      void enqueueRpc({ type: 'cancelGesture' }, gesture);
    },

    flush() {
      return Promise.all([ipcChain, ...pending]);
    },

    /** @param {any} input */
    onBarrierInput(input) {
      if (session === null || !input) return;
      // 미전송 이동도 키·더블클릭보다 앞선 순번을 받아야 한다.
      if (queuedMoves.length) {
        void enqueueRpc({ type: 'moveBatch', session, samples: queuedMoves.splice(0) }, active && !active.released ? active : null);
      }
      void enqueueRpc(input);
    },

    /** @param {any} ctx */
    onServerGesture(ctx) {
      if (!ctx || session === null || ctx.session !== session) return;
      const scoped = ctx.gestureId >= PRESS_STRIDE;
      if (scoped && ctx.gestureId !== active?.pressId) return;
      if (!scoped && typeof ctx.gestureId === 'number') {
        gestureSeq = Math.max(gestureSeq, ctx.gestureId);
      }
      // 이미 종료·해제된 클릭/드래그 뒤에 지연 도착한 제스처 문맥은 부활시키지 않는다.
      if (!active || active.released) return;
      if (!scoped && ctx.gestureId < active.gestureId) {
        metrics.incStale();
        return;
      }
      const promoted = !scoped && ctx.gestureId > active.gestureId;
      if (!scoped) active.gestureId = ctx.gestureId;
      active.mode = ctx.mode === 'armed' ? 'armed' : ctx.mode;
      active.edges = ctx.edges ?? active.edges;
      if (ctx.grip !== undefined) active.grip = ctx.grip;
      if (ctx.anchor) active.anchor = ctx.anchor;
      if (ctx.base) active.base = ctx.base;
      if (ctx.from) active.from = ctx.from;
      active.serverSnapState = { ...(ctx.snapState ?? { x: null, y: null }) };
      active.authorityConfirmed = true;
      if (ctx.virtualBounds) virtualBounds = ctx.virtualBounds;

      const baseSeq = typeof ctx.baseSeq === 'number' ? ctx.baseSeq : 0;
      unackedSamples = unackedSamples.filter((s) => s.seq > baseSeq);
      if (promoted && unackedSamples.length > 0) {
        for (const s of unackedSamples) {
          if (!queuedMoves.some((q) => q.seq === s.seq)) queuedMoves.push(s);
        }
        flushPendingBatchIfReady();
      }
      if (unackedSamples.length > 0 && !extrapolatingPaused) {
        active.snapState = { ...active.serverSnapState };
        active.lastRaw = active.serverLastRaw ? { ...active.serverLastRaw } : null;
        active.fastStreak = active.serverFastStreak;
        active.mode = ctx.mode === 'armed' ? 'armed' : ctx.mode;
        for (const s of unackedSamples) {
          stepGestureSample(s, s.alt, s.shift, active, true);
        }
      }
    },

    /** @param {any} view */
    onServerView(view) {
      if (!view || session === null || view.session !== session) {
        return { applied: false, visualChanged: false };
      }
      metrics.incChannelEvent();

      const prevSig = visualSignatureOf(currentActiveView());
      const vSeq = typeof view.seq === 'number' ? view.seq : null;
      const viewSeq = typeof view.viewSeq === 'number' ? view.viewSeq : null;
      // 놓기 방송이 더 최신인 다른 창의 화면에 추월돼도, 그 놓기에 대한 확인은 소비한다.
      if (active?.pressId && view.gestureId === active.pressId && view.phase !== 'drag'
        && (vSeq === null || (active.released && vSeq >= active.upSeq))) {
        // 입력 순번이 없는 자기 누름의 종료는 서비스가 창 이탈·유예 만료로 취소한 경우다.
        if (vSeq === null) queuedMoves = [];
        active = null;
        unackedSamples = [];
        extrapolatingPaused = false;
        if (viewSeq !== null && viewSeq > 0 && viewSeq <= lastViewSeq) {
          return { applied: true, visualChanged: visualSignatureOf(serverView) !== prevSig, latestView: serverView };
        }
      }
      if (viewSeq !== null && viewSeq > 0) {
        if (viewSeq <= lastViewSeq) {
          metrics.incStale();
          return { applied: false, visualChanged: false };
        }
        lastViewSeq = viewSeq;
      }
      const vGid = typeof view.gestureId === 'number' ? view.gestureId : null;
      if (typeof view.gestureSeq === 'number') {
        gestureSeq = Math.max(gestureSeq, view.gestureSeq);
      }
      const scoped = vGid === 0 || (vGid !== null && vGid >= PRESS_STRIDE);
      if (vGid !== null && !scoped) {
        gestureSeq = Math.max(gestureSeq, vGid);
      }

      if (scoped && (!active || vGid !== active.pressId)) {
        // 타 창 또는 앞선 누름의 방송도 배경 선택 상태에는 반영한다. 로컬 입력 꼬리는 그 소유자만 닫는다.
        serverView = view;
        return { applied: true, visualChanged: visualSignatureOf(currentActiveView()) !== prevSig };
      }
      if (vSeq !== null) {
        if (!scoped && vSeq < lastAckedSeq) {
          metrics.incStale();
          return { applied: false, visualChanged: false };
        }
        lastAckedSeq = vSeq;
        const sentAt = sentTimeBySeq.get(vSeq);
        if (sentAt !== undefined) {
          metrics.recordIpcRoundTrip(nowMs() - sentAt);
          sentTimeBySeq.delete(vSeq);
        }
        for (const k of sentTimeBySeq.keys()) {
          if (k <= vSeq) sentTimeBySeq.delete(k);
        }
      }
      if (active && !scoped && vGid !== null && vGid < active.gestureId) {
        metrics.incStale();
        return { applied: false, visualChanged: false };
      }

      if (view.gesture) {
        this.onServerGesture(view.gesture);
      }

      if (active && active.released) {
        if (scoped) {
          return { applied: false, visualChanged: false };
        }
        const sameOrUnknownGesture = vGid === null || vGid === active.gestureId;
        if (view.phase === 'drag' && sameOrUnknownGesture && (vSeq === null || vSeq < active.upSeq)) {
          // 버튼 해제 직후 도착한 같은 제스처의 이전 중간 drag 뷰는 무시해 최종 사각형 역행과 serverView 오염을 막는다.
          return { applied: false, visualChanged: false };
        }
        serverView = view;
        active = null;
        unackedSamples = [];
        extrapolatingPaused = false;
        return { applied: true, visualChanged: visualSignatureOf(currentActiveView()) !== prevSig };
      }
      serverView = view;
      if (active && vSeq !== null && vSeq < active.downSeq) {
        return { applied: true, visualChanged: visualSignatureOf(currentActiveView()) !== prevSig };
      }
      if (vSeq !== null) {
        const acked = unackedSamples.filter((s) => s.seq <= vSeq);
        if (active && acked.length > 0) {
          if (active.mode !== 'armed' || view.phase === 'drag') {
            const tracker = {
              lastRaw: active.serverLastRaw ? { ...active.serverLastRaw } : null,
              fastStreak: active.serverFastStreak,
            };
            for (const s of acked) {
              stepAllowGrab(tracker, s, scaleAt(monitors, s));
            }
            active.serverLastRaw = tracker.lastRaw;
            active.serverFastStreak = tracker.fastStreak;
          } else {
            const lastAcked = acked[acked.length - 1];
            active.serverLastRaw = { x: lastAcked.x, y: lastAcked.y };
          }
        }
        unackedSamples = unackedSamples.filter((s) => s.seq > vSeq);
      }

      if (view.phase !== 'drag') {
        if (scoped && active) return { applied: true, visualChanged: visualSignatureOf(currentActiveView()) !== prevSig };
        active = null;
        unackedSamples = [];
        extrapolatingPaused = false;
        return { applied: true, visualChanged: visualSignatureOf(currentActiveView()) !== prevSig };
      }

      if (active && (scoped || vGid === active.gestureId)) {
        if (view.snapState) {
          active.serverSnapState = { x: view.snapState.x ?? null, y: view.snapState.y ?? null };
        }
        if (unackedSamples.length > 0 && !extrapolatingPaused) {
          const prevRect = active.localView?.rect;
          active.snapState = { ...active.serverSnapState };
          active.lastRaw = active.serverLastRaw ? { ...active.serverLastRaw } : null;
          active.fastStreak = active.serverFastStreak;
          if (view.phase === 'drag' && active.mode === 'armed') {
            active.mode = active.grip ? 'adjust' : 'drag';
          }
          for (const s of unackedSamples) {
            stepGestureSample(s, s.alt, s.shift, active, true);
          }
          const nextRect = active.localView?.rect;
          if (
            prevRect &&
            nextRect &&
            (prevRect.x !== nextRect.x || prevRect.y !== nextRect.y || prevRect.w !== nextRect.w || prevRect.h !== nextRect.h)
          ) {
            metrics.incReconcile();
          }
        } else {
          active.localView = view;
          active.snapState = { ...active.serverSnapState };
        }
      }
      return { applied: true, visualChanged: visualSignatureOf(currentActiveView()) !== prevSig };
    },
  };
}
