// F1 캡처 실시간 동기화·자석·낙관적 로컬 드래그·Reconcile·M-CAP-SYNC 계측 순수 모델 (R-CAP-30)

import { isPhysicalPointInMonitor } from './captureOverlay.js';

export const DRAG_SLOP = 4;
export const GRAB_LOGICAL = 8;
export const RELEASE_LOGICAL = 12;
export const GRIP_LOGICAL = 6;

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
 * 확정한 범위를 `from` → `to`로 끈 결과(Rust `selection::adjust_rect`와 동일).
 * @param {{ x: number, y: number, w: number, h: number }} base
 * @param {{ kind: 'move' } | { kind: 'edges', left: boolean, top: boolean, right: boolean, bottom: boolean }} grip
 * @param {{ x: number, y: number }} from
 * @param {{ x: number, y: number }} to
 * @param {{ x: number, y: number, w: number, h: number }} bounds
 */
export function adjustRect(base, grip, from, to, bounds) {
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
  let coalescedSamples = 0;
  let batchesSent = 0;
  let staleSeqDiscarded = 0;
  let reconcileCount = 0;
  let channelEvents = 0;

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
      };
    },
  };
}

/**
 * 캡처 제스처 상태·낙관적 로컬 드래그·순서 보존 배치·(session, gestureId, seq) 조정을 관리한다.
 * @param {{
 *   sendInput: (input: any) => Promise<void> | void,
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

  let gestureSeq = 0;
  let nextSeq = 0;
  let lastAckedSeq = 0;
  let altDown = false;
  let extrapolatingPaused = false;
  let inFlight = false;
  /** @type {Array<{ x: number, y: number, alt: boolean, seq: number, sentAt: number }>} */
  let queuedMoves = [];
  /** @type {Array<{ x: number, y: number, alt: boolean, seq: number, sentAt: number }>} */
  let unackedSamples = [];
  /** @type {Map<number, number>} */
  const sentTimeBySeq = new Map();
  let ipcChain = Promise.resolve();
  let metrics = createSyncMetricsCollector();

  /** @type {{
   *   gestureId: number,
   *   mode: 'armed' | 'drag' | 'adjust',
   *   grip: any,
   *   down: { x: number, y: number },
   *   anchor: { x: number, y: number } | null,
   *   base: { x: number, y: number, w: number, h: number } | null,
   *   from: { x: number, y: number } | null,
   *   edges: { xs: number[], ys: number[] },
   *   snapState: { x: number | null, y: number | null },
   *   cur: { x: number, y: number } | null,
   *   localView: any | null,
   *   authorityConfirmed: boolean,
   *   serverSnapState: { x: number | null, y: number | null },
   *   serverAlt: boolean | null,
   * } | null} */
  let active = null;

  /** @type {any | null} */
  let serverView = null;

  /** @param {any} input */
  function enqueueRpc(input) {
    const p = ipcChain.then(() => sendInput(input));
    ipcChain = p.catch(() => {});
    return p;
  }

  function flushPendingBatchIfReady() {
    if (session === null || inFlight || queuedMoves.length === 0) return;
    const batch = queuedMoves.splice(0, queuedMoves.length);
    inFlight = true;
    metrics.incBatch();
    const gid = active?.gestureId ?? gestureSeq;
    const sess = session;
    const payload = {
      type: 'moveBatch',
      session: sess,
      gestureId: gid,
      samples: batch.map((s) => ({ x: s.x, y: s.y, alt: s.alt, seq: s.seq })),
    };
    enqueueRpc(payload).finally(() => {
      inFlight = false;
      if (session === sess && queuedMoves.length > 0) {
        flushPendingBatchIfReady();
      }
    });
  }

  /** @param {{ x: number, y: number }} p @param {boolean} alt */
  function stepGestureSample(p, alt, g = active) {
    if (!g) return;
    if (g.mode === 'armed') {
      const far = Math.abs(p.x - g.down.x) > DRAG_SLOP || Math.abs(p.y - g.down.y) > DRAG_SLOP;
      if (!far) return;
      if (g.grip && g.base) {
        g.mode = 'adjust';
        g.from = g.from ?? g.down;
        g.snapState = { x: null, y: null };
      } else {
        g.mode = 'drag';
        const sSnap = { x: null, y: null };
        g.anchor = !alt ? snapPoint(g.down, g.edges, scaleAt(monitors, g.down), sSnap) : { ...g.down };
        g.snapState = { x: null, y: null };
      }
    }

    if (g.mode === 'drag' && g.anchor) {
      let curPt;
      if (!alt) {
        curPt = snapPoint(p, g.edges, scaleAt(monitors, p), g.snapState);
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
        magnet: !alt,
      };
    } else if (g.mode === 'adjust' && g.base && g.grip && g.from) {
      let to;
      if (!alt && g.grip.kind !== 'move') {
        to = snapPoint(p, g.edges, scaleAt(monitors, p), g.snapState);
      } else {
        g.snapState = { x: null, y: null };
        to = { ...p };
      }
      g.cur = to;
      const rect = adjustRect(g.base, g.grip, g.from, to, virtualBounds);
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
        magnet: !alt,
      };
    }
  }

  return {
    /** @param {{ session: number | null, monitors: any[], ownerMonitor: any, allowLocalDrag?: boolean }} init */
    resetSession(init) {
      session = init.session;
      monitors = Array.isArray(init.monitors) ? init.monitors : [];
      ownerMonitor = init.ownerMonitor ?? null;
      allowLocalDrag = init.allowLocalDrag ?? true;
      virtualBounds = virtualBoundsOf(monitors);
      gestureSeq = 0;
      nextSeq = 0;
      lastAckedSeq = 0;
      altDown = false;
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
      if (active && (active.mode === 'drag' || active.mode === 'adjust') && active.localView && !extrapolatingPaused) {
        return active.localView;
      }
      return serverView;
    },

    get activeGestureId() {
      return active?.gestureId ?? 0;
    },

    get metrics() {
      return metrics;
    },

    /** @param {{ x: number, y: number }} p @param {0 | 2} button @param {boolean} alt */
    onPointerDown(p, button, alt = false) {
      if (session === null) return;
      altDown = Boolean(alt);
      const seq = ++nextSeq;
      sentTimeBySeq.set(seq, nowMs());
      if (button === 0 && allowLocalDrag) {
        gestureSeq += 1;
        const confirmed = serverView?.phase === 'confirmed' && serverView?.rect;
        const monScale = scaleAt(monitors, p);
        const grip = confirmed ? gripAt(serverView.rect, p, Math.round(GRIP_LOGICAL * monScale)) : null;
        const edges = ownerMonitor
          ? {
              xs: [ownerMonitor.bounds.x, ownerMonitor.bounds.x + ownerMonitor.bounds.w].sort((a, b) => a - b),
              ys: [ownerMonitor.bounds.y, ownerMonitor.bounds.y + ownerMonitor.bounds.h].sort((a, b) => a - b),
            }
          : { xs: [], ys: [] };
        active = {
          gestureId: gestureSeq,
          downSeq: seq,
          mode: 'armed',
          grip,
          down: { x: p.x, y: p.y },
          anchor: grip ? null : { x: p.x, y: p.y },
          base: grip ? { ...serverView.rect } : null,
          from: grip ? { x: p.x, y: p.y } : null,
          edges,
          snapState: { x: null, y: null },
          cur: null,
          localView: null,
          authorityConfirmed: false,
          serverSnapState: { x: null, y: null },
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
        seq,
        gestureId: active ? active.gestureId : undefined,
      });
    },

    /**
     * @param {Array<{ x: number, y: number, inside?: boolean }>} samples
     * @param {boolean} alt
     */
    onPointerMoveSamples(samples, alt = altDown) {
      if (session === null || !Array.isArray(samples) || samples.length === 0) return;
      altDown = Boolean(alt);
      metrics.addCoalesced(samples.length);
      const now = nowMs();

      for (const s of samples) {
        const lastQueued = queuedMoves[queuedMoves.length - 1];
        if (lastQueued && lastQueued.x === s.x && lastQueued.y === s.y && lastQueued.alt === altDown) {
          continue;
        }
        const seq = ++nextSeq;
        sentTimeBySeq.set(seq, now);
        const item = { x: s.x, y: s.y, alt: altDown, seq, sentAt: now };
        queuedMoves.push(item);

        const inside = s.inside !== undefined ? s.inside : ownerMonitor ? isPhysicalPointInMonitor(s.x, s.y, ownerMonitor) : true;
        if (!inside) {
          extrapolatingPaused = true;
        } else if (extrapolatingPaused) {
          extrapolatingPaused = false;
        }

        if (active) {
          unackedSamples.push(item);
          if (inside) {
            stepGestureSample(s, altDown, active);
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
      sentTimeBySeq.set(seq, nowMs());
      if (active && (active.mode === 'drag' || active.mode === 'adjust') && active.cur && !extrapolatingPaused) {
        const pt = unackedSamples[unackedSamples.length - 1] ?? active.cur;
        unackedSamples.push({ x: pt.x, y: pt.y, alt: altDown, seq, sentAt: nowMs() });
        stepGestureSample(pt, altDown, active);
      }
      void enqueueRpc({ type: 'alt', down: altDown, seq, gestureId: active?.gestureId });
    },

    /** @param {{ x: number, y: number }} p @param {0 | 2} button @param {boolean} alt */
    onPointerUp(p, button, alt = altDown) {
      if (session === null) return;
      altDown = Boolean(alt);
      const seq = ++nextSeq;
      sentTimeBySeq.set(seq, nowMs());
      const tailMoves = queuedMoves.splice(0, queuedMoves.length).map((s) => ({
        x: s.x,
        y: s.y,
        alt: s.alt,
        seq: s.seq,
      }));
      const gid = active?.gestureId ?? gestureSeq;
      if (button === 0 && active) {
        if ((active.mode === 'drag' || active.mode === 'adjust') && ownerMonitor && isPhysicalPointInMonitor(p.x, p.y, ownerMonitor)) {
          stepGestureSample(p, altDown, active);
        }
        // 확정 후 Rust 응답이 곧바로 대체하므로, localView는 잠시 유지하되 권위 confirmed를 기다린다.
        unackedSamples = [];
      }
      void enqueueRpc({ type: 'gestureUp', x: p.x, y: p.y, button, alt: altDown, seq, gestureId: gid, tailMoves });
    },

    onPointerCancelOrLost() {
      if (session === null) return;
      queuedMoves = [];
      unackedSamples = [];
      extrapolatingPaused = false;
      const gid = active?.gestureId ?? gestureSeq;
      active = null;
      void enqueueRpc({ type: 'cancelGesture', gestureId: gid });
    },

    flush() {
      return ipcChain;
    },

    /** @param {any} input */
    onBarrierInput(input) {
      if (session === null || !input) return;
      flushPendingBatchIfReady();
      void enqueueRpc(input);
    },

    /** @param {any} ctx */
    onServerGesture(ctx) {
      if (!ctx || session === null || ctx.session !== session) return;
      if (active && ctx.gestureId < active.gestureId) {
        metrics.incStale();
        return;
      }
      if (!active || ctx.gestureId > active.gestureId) {
        active = {
          gestureId: ctx.gestureId,
          downSeq: typeof ctx.baseSeq === 'number' ? ctx.baseSeq : 0,
          mode: ctx.mode,
          grip: ctx.grip ?? null,
          down: ctx.down,
          anchor: ctx.anchor ?? null,
          base: ctx.base ?? null,
          from: ctx.from ?? null,
          edges: ctx.edges ?? { xs: [], ys: [] },
          snapState: { ...(ctx.snapState ?? { x: null, y: null }) },
          cur: null,
          localView: null,
          authorityConfirmed: true,
          serverSnapState: { ...(ctx.snapState ?? { x: null, y: null }) },
          serverAlt: altDown,
        };
      } else {
        active.edges = ctx.edges ?? active.edges;
        if (ctx.grip !== undefined) active.grip = ctx.grip;
        if (ctx.anchor) active.anchor = ctx.anchor;
        if (ctx.base) active.base = ctx.base;
        if (ctx.from) active.from = ctx.from;
        active.serverSnapState = { ...(ctx.snapState ?? { x: null, y: null }) };
        active.authorityConfirmed = true;
      }
      if (ctx.virtualBounds) virtualBounds = ctx.virtualBounds;

      const baseSeq = typeof ctx.baseSeq === 'number' ? ctx.baseSeq : 0;
      unackedSamples = unackedSamples.filter((s) => s.seq > baseSeq);
      if (unackedSamples.length > 0 && !extrapolatingPaused) {
        active.snapState = { ...active.serverSnapState };
        if (ctx.mode === 'armed') {
          active.mode = 'armed';
        } else {
          active.mode = ctx.mode;
        }
        for (const s of unackedSamples) {
          stepGestureSample(s, s.alt, active);
        }
      }
    },

    /** @param {any} view */
    onServerView(view) {
      if (!view || session === null || view.session !== session) return;
      metrics.incChannelEvent();

      const vSeq = typeof view.seq === 'number' ? view.seq : null;
      const vGid = typeof view.gestureId === 'number' ? view.gestureId : null;

      if (vSeq !== null) {
        if (vSeq < lastAckedSeq) {
          metrics.incStale();
          return;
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
      if (active && vGid !== null && vGid < active.gestureId) {
        metrics.incStale();
        return;
      }

      if (view.gesture) {
        this.onServerGesture(view.gesture);
      }

      serverView = view;
      if (active && vSeq !== null && vSeq < active.downSeq) {
        return;
      }
      if (vSeq !== null) {
        unackedSamples = unackedSamples.filter((s) => s.seq > vSeq);
      }

      if (view.phase !== 'drag') {
        active = null;
        unackedSamples = [];
        extrapolatingPaused = false;
        return;
      }

      if (active && vGid === active.gestureId) {
        if (view.snapState) {
          active.serverSnapState = { x: view.snapState.x ?? null, y: view.snapState.y ?? null };
        }
        if (unackedSamples.length > 0 && !extrapolatingPaused) {
          const prevRect = active.localView?.rect;
          active.snapState = { ...active.serverSnapState };
          if (view.phase === 'drag' && active.mode === 'armed') {
            active.mode = active.grip ? 'adjust' : 'drag';
          }
          for (const s of unackedSamples) {
            stepGestureSample(s, s.alt, active);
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
    },
  };
}
