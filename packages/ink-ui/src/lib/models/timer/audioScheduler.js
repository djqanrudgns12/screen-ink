// Single Master Clock Lookahead Web Audio 스케줄러 (PRD §4.3 · §5.2~5.3)
import { getSoundEntry } from './soundLibrary.js';

export const LOOKAHEAD_MS = 90;
export const POLL_INTERVAL_MS = 25;

/**
 * 단조 시계 목표 시각(`targetBoundaryMs`)을 Web Audio 시계(`AudioContext.currentTime`)로 변환하고
 * 음원별 선행 무음 길이(`attackOffsetMs`)를 앞당겨 정확히 0ms 오차로 어택을 착지시킨다.
 * @param {{
 *   targetBoundaryMs: number,
 *   nowMonoMs: number,
 *   audioCurrentTime: number,
 *   outputContextTime?: number,
 *   outputPerformanceTime?: number,
 *   attackOffsetMs?: number,
 * }} params
 */
export function computeAudioScheduleTime(params) {
  const {
    targetBoundaryMs,
    nowMonoMs,
    audioCurrentTime,
    outputContextTime,
    outputPerformanceTime,
    attackOffsetMs = 0,
  } = params;

  const useOutputTimestamp = Number.isFinite(outputContextTime)
    && Number.isFinite(outputPerformanceTime)
    && outputPerformanceTime > 0
    && outputContextTime >= 0;

  // getOutputTimestamp() 브리지가 있으면 하드웨어 DAC 출력 시계와 직접 정렬
  const baseAudioTime = useOutputTimestamp
    ? outputContextTime + (targetBoundaryMs - outputPerformanceTime) / 1000
    : audioCurrentTime + (targetBoundaryMs - nowMonoMs) / 1000;

  const leadSec = Math.max(0, Number(attackOffsetMs) || 0) / 1000;
  const startAt = baseAudioTime - leadSec;
  const clampedStartAt = Math.max(audioCurrentTime, startAt);
  const lateBySec = Math.max(0, audioCurrentTime - startAt);
  return {
    startAt: clampedStartAt,
    offsetSec: lateBySec > 0.002 && lateBySec < leadSec ? lateBySec : 0,
    idealStartAt: startAt,
  };
}

/**
 * Web Audio 기반 Lookahead 스케줄러 인스턴스를 만든다.
 * @param {{
 *   getMix?: () => { volume: number, muted: boolean },
 *   onError?: (reason: string | null) => void,
 *   claimAudio?: (kind: 'tick'|'tick_check'|'end') => Promise<{ allowed: boolean }>,
 * }} [opts]
 */
export function createTimerAudioScheduler(opts = {}) {
  /** @type {AudioContext | null} */
  let ctx = null;
  /** @type {GainNode | null} */
  let masterGain = null;
  /** @type {Map<string, Promise<AudioBuffer | null>>} */
  const bufferPromises = new Map();
  /** @type {Map<string, AudioBuffer>} */
  const bufferCache = new Map();
  /** @type {Set<{ node: AudioBufferSourceNode, gain: GainNode, generation: number }>} */
  const activeNodes = new Set();
  const scheduledKeys = new Set();
  const MAX_SCHEDULED_KEYS = 256;

  let generation = 0;
  let disposed = false;
  let lastError = null;
  let audioOwnerAllowed = true;
  let mix = { volume: 80, muted: false };

  function setError(msg) {
    if (lastError !== msg) {
      lastError = msg;
      opts.onError?.(msg);
    }
  }

  function disconnectPair(node, gain) {
    try {
      node.disconnect();
    } catch {
      // ignore
    }
    try {
      gain.disconnect();
    } catch {
      // ignore
    }
  }

  function applyMix(volume, muted) {
    const num = Number(volume);
    mix = {
      volume: Number.isFinite(num) ? Math.max(0, Math.min(100, num)) : 0,
      muted: Boolean(muted),
    };
    if (masterGain && ctx) {
      const target = mix.muted ? 0 : mix.volume / 100;
      masterGain.gain.setTargetAtTime(target, ctx.currentTime, 0.008);
    }
  }

  function ensureContext() {
    if (disposed || typeof window === 'undefined') return null;
    const AudioCtx = window.AudioContext || window.webkitAudioContext;
    if (!AudioCtx) {
      setError('audio-unsupported');
      return null;
    }
    if (!ctx) {
      try {
        ctx = new AudioCtx({ latencyHint: 'interactive' });
        masterGain = ctx.createGain();
        masterGain.gain.value = mix.muted ? 0 : mix.volume / 100;
        masterGain.connect(ctx.destination);
      } catch {
        setError('audio-device-error');
        ctx = null;
        masterGain = null;
        return null;
      }
    }
    return ctx;
  }

  async function unlock() {
    const c = ensureContext();
    if (!c) return false;
    try {
      if (c.state !== 'running') {
        await c.resume();
      }
      setError(null);
      return c.state === 'running';
    } catch {
      setError('audio-unlock-failed');
      return false;
    }
  }

  async function loadBuffer(url) {
    if (!url || disposed) return null;
    const existing = bufferCache.get(url);
    if (existing) return existing;
    const pending = bufferPromises.get(url);
    if (pending) return pending;

    const task = (async () => {
      const c = ensureContext();
      if (!c) return null;
      try {
        const res = await fetch(url);
        if (!res.ok || disposed) return null;
        const arr = await res.arrayBuffer();
        const buf = await c.decodeAudioData(arr);
        if (disposed) return null;
        bufferCache.set(url, buf);
        return buf;
      } catch {
        return null;
      } finally {
        bufferPromises.delete(url);
      }
    })();
    bufferPromises.set(url, task);
    return task;
  }

  function preloadEntries(entries) {
    for (const e of entries) {
      if (e?.url) void loadBuffer(e.url);
    }
  }

  function cancelPending(resetKeys = true) {
    generation += 1;
    if (resetKeys) scheduledKeys.clear();
    for (const item of [...activeNodes]) {
      try {
        item.node.stop(0);
      } catch {
        // already stopped
      }
      try {
        item.node.disconnect();
      } catch {
        // ignore
      }
      try {
        item.gain.disconnect();
      } catch {
        // ignore
      }
      activeNodes.delete(item);
    }
  }

  function scheduleEntryAtMono(role, soundId, targetMonoMs, nowMonoMs, key, durationLimitSec = null) {
    if (disposed) return;
    if (mix.muted || mix.volume <= 0) return;
    if (role === 'tick' && !audioOwnerAllowed) return;
    if (key && scheduledKeys.has(key)) return;
    const c = ensureContext();
    if (!c || !masterGain || c.state !== 'running') return;
    const entry = getSoundEntry(role, soundId);
    const buf = bufferCache.get(entry.url);
    if (!buf) {
      void loadBuffer(entry.url);
      return;
    }
    if (key) {
      if (scheduledKeys.size >= MAX_SCHEDULED_KEYS) {
        const oldest = scheduledKeys.values().next().value;
        if (oldest !== undefined) scheduledKeys.delete(oldest);
      }
      scheduledKeys.add(key);
    }

    const ts = typeof c.getOutputTimestamp === 'function' ? c.getOutputTimestamp() : {};
    const { startAt, offsetSec } = computeAudioScheduleTime({
      targetBoundaryMs: targetMonoMs,
      nowMonoMs,
      audioCurrentTime: c.currentTime,
      outputContextTime: ts?.contextTime,
      outputPerformanceTime: ts?.performanceTime,
      attackOffsetMs: entry.attackOffsetMs,
    });

    const remainingDur = buf.duration - offsetSec;
    if (!Number.isFinite(remainingDur) || remainingDur <= 0) return;
    const playDur = durationLimitSec && durationLimitSec > 0 ? Math.min(remainingDur, durationLimitSec) : null;
    if (playDur !== null && playDur <= 0) return;

    const source = c.createBufferSource();
    source.buffer = buf;
    // 노브 조작 시 미세 피드백 등 가청 레벨 유지용 서브 게인
    const subGain = c.createGain();
    subGain.gain.value = role === 'knob' ? 0.35 : 1.0;
    source.connect(subGain);
    subGain.connect(masterGain);

    const myGen = generation;
    const record = { node: source, gain: subGain, generation: myGen, role };
    activeNodes.add(record);
    source.onended = () => {
      activeNodes.delete(record);
      disconnectPair(source, subGain);
    };

    try {
      if (playDur !== null) {
        source.start(startAt, offsetSec, playDur);
      } else {
        source.start(startAt, offsetSec);
      }
    } catch {
      activeNodes.delete(record);
      disconnectPair(source, subGain);
    }
  }

  /**
   * 즉시 미리듣기 또는 노브 틱 피드백을 재생한다(음량·음소거 마스터 게인 동일 적용).
   * @param {'tick'|'warning'|'end'} role
   * @param {string} soundId
   * @param {boolean} [isKnob=false]
   */
  async function playPreview(role, soundId, isKnob = false) {
    if (disposed || mix.muted || mix.volume <= 0) return;
    const startGen = generation;
    await unlock();
    if (disposed || startGen !== generation || mix.muted || mix.volume <= 0) return;
    const entry = getSoundEntry(role, soundId);
    const buf = await loadBuffer(entry.url);
    if (disposed || startGen !== generation || mix.muted || mix.volume <= 0) return;
    const c = ensureContext();
    if (!buf || buf.duration <= 0 || !c || !masterGain || c.state !== 'running') return;
    const source = c.createBufferSource();
    source.buffer = buf;
    const g = c.createGain();
    g.gain.value = isKnob ? 0.32 : 1.0;
    source.connect(g);
    g.connect(masterGain);
    const record = { node: source, gain: g, generation: startGen, role: isKnob ? 'knob' : role };
    activeNodes.add(record);
    source.onended = () => {
      activeNodes.delete(record);
      disconnectPair(source, g);
    };
    try {
      source.start(c.currentTime, 0, isKnob ? Math.min(buf.duration, 0.08) : buf.duration);
    } catch {
      activeNodes.delete(record);
      disconnectPair(source, g);
    }
  }

  function cancelTickNodes() {
    for (const item of [...activeNodes]) {
      if (item.role !== 'tick') continue;
      try {
        item.node.stop(0);
      } catch {
        // already stopped
      }
      try {
        item.node.disconnect();
      } catch {
        // ignore
      }
      try {
        item.gain.disconnect();
      } catch {
        // ignore
      }
      activeNodes.delete(item);
    }
  }

  function setAudioOwnerAllowed(allowed) {
    audioOwnerAllowed = Boolean(allowed);
    if (!audioOwnerAllowed) {
      // 소유권을 잃으면 틱 예약·재생 노드만 정리해 경고음/종료음 재생은 끊지 않는다.
      cancelTickNodes();
    }
  }

  function resetDedupeKeys() {
    scheduledKeys.clear();
  }

  function dispose() {
    if (disposed) return;
    disposed = true;
    cancelPending(true);
    bufferCache.clear();
    bufferPromises.clear();
    if (ctx) {
      const target = ctx;
      ctx = null;
      masterGain = null;
      void target.close().catch(() => {});
    }
  }

  return {
    unlock,
    applyMix,
    preloadEntries,
    scheduleEntryAtMono,
    playPreview,
    cancelPending,
    resetDedupeKeys,
    setAudioOwnerAllowed,
    dispose,
    get lastError() { return lastError; },
    get generation() { return generation; },
    get activeNodeCount() { return activeNodes.size; },
  };
}
