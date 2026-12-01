// P0-5 UI 성능 계측기 — 빌드 타임 스위치(VITE_SCREEN_INK_PERF=1)가 꺼진 운영 빌드에서는 동적 import가 제거되어 0바이트다.

export const UI_PERF_MARKER = 'SCREEN_INK_UI_PERF_V1';
const MAX_SAMPLES = 4096;
const MAX_UILOG_LEN = 380;

/**
 * 숫자 배열에서 개수·p50·p95·max를 계산한다(소수점 1자리).
 * @param {ReadonlyArray<number>} arr
 * @returns {{ n: number, p50: number, p95: number, max: number }}
 */
export function summarizeSamples(arr) {
  const n = arr.length;
  if (n === 0) return { n: 0, p50: 0, p95: 0, max: 0 };
  const sorted = [...arr].sort((a, b) => a - b);
  const pick = (/** @type {number} */ q) => {
    const idx = Math.min(n - 1, Math.max(0, Math.floor((n - 1) * q)));
    return Math.round(sorted[idx] * 10) / 10;
  };
  return {
    n,
    p50: pick(0.5),
    p95: pick(0.95),
    max: Math.round(sorted[n - 1] * 10) / 10,
  };
}

/**
 * @param {string} label
 * @param {ReadonlyArray<number>} samples
 */
function fmtPart(label, samples) {
  if (!samples.length) return '';
  const s = summarizeSamples(samples);
  return `${label}(n=${s.n} p50=${s.p50} p95=${s.p95} max=${s.max})`;
}

/**
 * 10초 창 UI 성능 요약 수집기.
 * @param {{
 *   scope: 'draw' | 'capture',
 *   log: (level: string, message: string) => void,
 *   intervalMs?: number,
 * }} opts
 */
export function createUiPerfReporter(opts) {
  const scope = opts.scope;
  const log = opts.log;
  const intervalMs = opts.intervalMs ?? 10_000;

  /** @type {number[]} */
  let paintMs = [];
  /** @type {number[]} */
  let dragGapMs = [];
  /** @type {number[]} */
  let dragWorkMs = [];
  /** @type {number[]} */
  let inToRafMs = [];
  let pendingInputTs = 0;
  let longTaskCount = 0;
  let longTaskMaxMs = 0;
  let disposed = false;

  /** @param {number[]} arr @param {number} val */
  function pushSample(arr, val) {
    if (!Number.isFinite(val) || val < 0) return;
    if (arr.length < MAX_SAMPLES) arr.push(val);
  }

  /** @type {PerformanceObserver | null} */
  let observer = null;
  if (typeof PerformanceObserver === 'function') {
    try {
      observer = new PerformanceObserver((list) => {
        for (const entry of list.getEntries()) {
          longTaskCount += 1;
          if (entry.duration > longTaskMaxMs) longTaskMaxMs = entry.duration;
        }
      });
      observer.observe({ entryTypes: ['longtask'] });
    } catch {
      observer = null;
    }
  }

  function flush() {
    const parts = [
      fmtPart('paint', paintMs),
      fmtPart('dragGap', dragGapMs),
      fmtPart('dragWork', dragWorkMs),
      fmtPart('in2raf', inToRafMs),
    ].filter(Boolean);
    if (longTaskCount > 0) {
      parts.push(`lt(n=${longTaskCount} max=${Math.round(longTaskMaxMs * 10) / 10})`);
    }
    paintMs = [];
    dragGapMs = [];
    dragWorkMs = [];
    inToRafMs = [];
    longTaskCount = 0;
    longTaskMaxMs = 0;
    if (!parts.length) return;
    const line = `[ui-perf:${scope}] ${parts.join(' ')}`;
    log('info', line.length > MAX_UILOG_LEN ? line.slice(0, MAX_UILOG_LEN) : line);
  }

  const timer =
    typeof setInterval === 'function' && intervalMs > 0
      ? setInterval(() => {
          if (!disposed) flush();
        }, intervalMs)
      : null;

  return {
    marker: UI_PERF_MARKER,
    /** @param {number} ms */
    recordPaint(ms) {
      if (!disposed) pushSample(paintMs, ms);
    },
    /** @param {number} gapMs @param {number} workMs */
    recordDragRaf(gapMs, workMs) {
      if (disposed) return;
      if (gapMs > 0 && gapMs <= 250) pushSample(dragGapMs, gapMs);
      pushSample(dragWorkMs, workMs);
    },
    /** @param {number} eventTs */
    markInput(eventTs) {
      if (disposed || pendingInputTs > 0) return;
      if (typeof eventTs === 'number' && Number.isFinite(eventTs) && eventTs > 0) {
        pendingInputTs = eventTs;
      } else if (typeof performance !== 'undefined') {
        pendingInputTs = performance.now();
      }
    },
    /** @param {number} rafAt */
    flushInputOnRaf(rafAt) {
      if (disposed || pendingInputTs <= 0) return;
      const start = pendingInputTs;
      pendingInputTs = 0;
      const delay = rafAt - start;
      // 서로 다른 시계(timeOrigin 불일치)에서 음수나 수천 ms가 나오면 무시한다.
      if (delay >= 0 && delay <= 5000) {
        pushSample(inToRafMs, delay);
      }
    },
    flush,
    dispose() {
      if (disposed) return;
      flush();
      disposed = true;
      if (timer !== null && typeof clearInterval === 'function') clearInterval(timer);
      try {
        observer?.disconnect();
      } catch {
        // 무시
      }
      observer = null;
    },
  };
}
