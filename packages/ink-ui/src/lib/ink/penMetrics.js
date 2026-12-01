// M5 펜 지연 계측(A §3.6, R-DRAW-5) — 입력 사건 시각(event.timeStamp)부터 그 표본을 그린 직후
// performance.now()까지의 소프트웨어 지연을 모아 { n, p50, p95, max }로 요약한다. DOM 의존 0.

/** @typedef {{ n: number, p50: number, p95: number, max: number }} PenLatencySummary */
/** @typedef {{ n: number, p50: number, p95: number, max: number, over50: number, maxIndex?: number, maxKind?: 'down' | 'move' }} PenLatencyDetail */

/** 표본을 이만큼까지만 보관(오래된 것부터 덮어씀). */
export const PEN_LATENCY_SPIKE_MS = 50;
export const PEN_METRICS_MAX_SAMPLES = 20000;

/**
 * 가장 가까운 순위 백분위(0.1 ms 반올림).
 * @param {ArrayLike<number>} values
 * @returns {PenLatencySummary}
 */
export function summarizeLatency(values) {
  const n = values.length;
  if (!n) return { n: 0, p50: 0, p95: 0, max: 0 };
  const sorted = Array.from(values).sort((a, b) => a - b);
  const pick = (/** @type {number} */ q) => sorted[Math.min(n - 1, Math.max(0, Math.ceil(q * n) - 1))];
  const r = (/** @type {number} */ v) => Math.round(v * 10) / 10;
  return { n, p50: r(pick(0.5)), p95: r(pick(0.95)), max: r(sorted[n - 1]) };
}

/**
 * 펜 지연 측정기. mark(사건 시각) → 그린 뒤 painted(지금) 한 번에 대기 중 표본의 지연을 기록.
 * @param {{ maxSamples?: number }} [opts]
 */
export function createPenLatencyMeter(opts = {}) {
  const cap = opts.maxSamples ?? PEN_METRICS_MAX_SAMPLES;
  /** @type {number[]} */
  let samples = [];
  /** @type {('down' | 'move')[]} */
  let kinds = [];
  /** @type {number[]} */
  let seqIndices = [];
  let head = 0;
  /** @type {Array<{ t: number, kind: 'down' | 'move' }>} */
  let pending = [];
  let totalSeen = 0;

  /**
   * @param {number} ms
   * @param {'down' | 'move'} [kind='move']
   */
  const record = (ms, kind = 'move') => {
    if (!(ms >= 0) || !Number.isFinite(ms)) return;
    const normKind = kind === 'down' ? 'down' : 'move';
    totalSeen += 1;
    if (samples.length < cap) {
      samples.push(ms);
      kinds.push(normKind);
      seqIndices.push(totalSeen);
    } else {
      samples[head] = ms;
      kinds[head] = normKind;
      seqIndices[head] = totalSeen;
      head = (head + 1) % cap;
    }
  };
  return {
    /**
     * @param {number} eventTimeStamp
     * @param {'down' | 'move'} [kind='move']
     */
    mark(eventTimeStamp, kind = 'move') {
      pending.push({ t: eventTimeStamp, kind: kind === 'down' ? 'down' : 'move' });
    },
    /** 그린 직후 부른다. @param {number} now */
    painted(now) {
      if (!pending.length) return 0;
      for (const entry of pending) record(now - entry.t, entry.kind);
      const k = pending.length;
      pending = [];
      return k;
    },
    /** 실제 페인트 없이 종료될 때 미그린 대기 표본을 가짜 지연으로 넣지 않고 버린다. */
    discardPending() {
      pending = [];
    },
    record,
    get count() {
      return samples.length;
    },
    get pendingCount() {
      return pending.length;
    },
    /** @returns {PenLatencySummary} */
    summary() {
      return summarizeLatency(samples);
    },
    /** @returns {PenLatencyDetail} */
    detail() {
      const base = summarizeLatency(samples);
      const len = samples.length;
      let over50Count = 0;
      let maxVal = -1;
      let maxIndex = 0;
      /** @type {'down' | 'move' | undefined} */
      let maxKind = undefined;
      for (let i = 0; i < len; i++) {
        const idx = len < cap ? i : (head + i) % cap;
        const val = samples[idx];
        if (val > PEN_LATENCY_SPIKE_MS) over50Count += 1;
        if (val > maxVal) {
          maxVal = val;
          maxIndex = seqIndices[idx];
          maxKind = kinds[idx];
        }
      }
      return {
        ...base,
        over50: over50Count,
        ...(maxIndex > 0 ? { maxIndex, maxKind } : {}),
      };
    },
    reset() {
      samples = [];
      kinds = [];
      seqIndices = [];
      pending = [];
      head = 0;
      totalSeen = 0;
    },
  };
}
