// 순수 타이머 · 스톱워치 상태 머신 및 단조 시계 포맷터

export const TIMER_MODES = Object.freeze({
  COUNTDOWN: 'countdown',
  STOPWATCH: 'stopwatch',
});

export const CLOCK_FACES = Object.freeze(['aperture', 'flip', 'vernier', 'swiss']);
export const MAX_TIMER_SECONDS = 3600;
export const MIN_TIMER_SECONDS = 1;
export const PRESET_MINUTES = Object.freeze([1, 3, 5, 10, 15, 25, 45, 60]);

/**
 * 초 값을 타이머 유효 범위(1..3600) 정수로 제한한다.
 * @param {number} sec
 * @returns {number}
 */
export function clampDurationSec(sec) {
  const n = Math.round(Number(sec));
  if (!Number.isFinite(n)) return 300;
  return Math.max(MIN_TIMER_SECONDS, Math.min(MAX_TIMER_SECONDS, n));
}

/**
 * 분 단위로 깔끔히 떨어지면 "5분"("5m"), 아니면 "1분 30초"("1m 30s") 형태로 프리셋/칩 라벨을 만든다.
 * @param {number} totalSec
 * @param {(key: string, params?: Record<string, string | number>) => string} [tr]
 * @returns {string}
 */
export function formatDurationLabel(totalSec, tr) {
  const sec = Math.max(0, Math.round(totalSec));
  const m = Math.floor(sec / 60);
  const s = sec % 60;
  const fmtMin = (n) => (typeof tr === 'function' ? tr('timer.minUnit', { n }) : `${n}분`);
  const fmtSec = (n) => (typeof tr === 'function' ? tr('timer.secUnit', { n }) : `${n}초`);
  if (m > 0 && s === 0) return fmtMin(m);
  if (m === 0) return fmtSec(s);
  return `${fmtMin(m)} ${fmtSec(s)}`;
}

/**
 * 카운트다운 남은 시간(ms)을 표시용 MM:SS · 4슬롯 숫자로 분해한다.
 * `Math.ceil(ms / 1000)`를 써서 정수초 경계 `(ceil(rem/1000)-1)*1000` 알람과 정확히 같은 박자에 바뀐다.
 * @param {number} remainingMs
 */
export function formatCountdownParts(remainingMs) {
  const clamped = Math.max(0, Number(remainingMs) || 0);
  const totalSec = Math.ceil(clamped / 1000);
  const minutes = Math.floor(totalSec / 60);
  const seconds = totalSec % 60;
  const mm = String(minutes).padStart(2, '0');
  const ss = String(seconds).padStart(2, '0');
  return {
    totalSec,
    hours: 0,
    minutes,
    seconds,
    digits: [mm[0], mm[1], ss[0], ss[1]],
    mainText: `${mm}:${ss}`,
    centisText: null,
    fullText: `${mm}:${ss}`,
    hasHours: false,
  };
}

/**
 * 스톱워치 경과 시간(ms)을 `MM:SS.cc` / `H:MM:SS.cc` / `10:00:00.00` 형태로 분해한다.
 * @param {number} elapsedMs
 */
export function formatStopwatchParts(elapsedMs) {
  const clamped = Math.max(0, Number(elapsedMs) || 0);
  const totalCentis = Math.floor(clamped / 10);
  const centis = totalCentis % 100;
  const totalSec = Math.floor(totalCentis / 100);
  const hours = Math.floor(totalSec / 3600);
  const minutes = Math.floor((totalSec % 3600) / 60);
  const seconds = totalSec % 60;
  const mm = String(minutes).padStart(2, '0');
  const ss = String(seconds).padStart(2, '0');
  const cc = String(centis).padStart(2, '0');
  const mainText = hours > 0 ? `${hours}:${mm}:${ss}` : `${mm}:${ss}`;
  return {
    totalSec,
    hours,
    minutes,
    seconds,
    centis,
    digits: [mm[0], mm[1], ss[0], ss[1]],
    mainText,
    centisText: `.${cc}`,
    fullText: `${mainText}.${cc}`,
    hasHours: hours > 0,
  };
}

/**
 * 초기 타이머 상태 스냅숏을 만든다.
 * @param {{ defaultDurationSec?: number, face?: 'aperture'|'flip'|'vernier'|'swiss', mode?: 'countdown'|'stopwatch', title?: string, note?: string }} [opts]
 */
export function createTimerSnapshot(opts = {}) {
  const totalMs = clampDurationSec(opts.defaultDurationSec ?? 300) * 1000;
  return {
    mode: opts.mode === TIMER_MODES.STOPWATCH ? TIMER_MODES.STOPWATCH : TIMER_MODES.COUNTDOWN,
    face: CLOCK_FACES.includes(opts.face) ? opts.face : 'aperture',
    title: typeof opts.title === 'string' ? opts.title : '',
    note: typeof opts.note === 'string' ? opts.note : '',
    totalMs,
    baseRemainingMs: totalMs,
    baseElapsedMs: 0,
    startedAtMs: null,
    running: false,
    completed: false,
    completedAtMs: null,
    warningFired: false,
    laps: [],
  };
}

/**
 * 단조 시계 시각 `nowMs` 기준으로 현재 남은/경과 시간과 완료 여부를 순수 계산한다.
 * @param {ReturnType<typeof createTimerSnapshot>} snap
 * @param {number} nowMs
 */
export function evaluateTimer(snap, nowMs) {
  if (snap.mode === TIMER_MODES.COUNTDOWN) {
    let remainingMs = snap.baseRemainingMs;
    if (snap.running && snap.startedAtMs != null) {
      remainingMs = Math.max(0, snap.baseRemainingMs - Math.max(0, nowMs - snap.startedAtMs));
    }
    const completed = remainingMs <= 0 && (snap.completed || (snap.running && snap.startedAtMs != null));
    const running = snap.running && !completed;
    const progress = snap.totalMs > 0 ? Math.max(0, Math.min(1, remainingMs / snap.totalMs)) : 0;
    const parts = formatCountdownParts(remainingMs);
    return {
      mode: snap.mode,
      face: snap.face,
      running,
      completed,
      paused: !running && !completed && remainingMs < snap.totalMs && remainingMs > 0,
      idle: !running && !completed && remainingMs === snap.totalMs,
      totalMs: snap.totalMs,
      remainingMs,
      elapsedMs: Math.max(0, snap.totalMs - remainingMs),
      progress,
      elapsedRatio: 1 - progress,
      parts,
      hasActiveSession: running || snap.laps.length > 0 || (remainingMs < snap.totalMs && remainingMs > 0),
    };
  }

  let elapsedMs = snap.baseElapsedMs;
  if (snap.running && snap.startedAtMs != null) {
    elapsedMs = snap.baseElapsedMs + Math.max(0, nowMs - snap.startedAtMs);
  }
  const parts = formatStopwatchParts(elapsedMs);
  const progress = ((elapsedMs % 60000) / 60000);
  return {
    mode: snap.mode,
    face: snap.face,
    running: snap.running,
    completed: false,
    paused: !snap.running && elapsedMs > 0,
    idle: !snap.running && elapsedMs === 0,
    totalMs: snap.totalMs,
    remainingMs: 0,
    elapsedMs,
    progress,
    elapsedRatio: progress,
    parts,
    hasActiveSession: snap.running || elapsedMs > 0 || snap.laps.length > 0,
  };
}

/**
 * 타이머 또는 스톱워치를 시작/재개한다(완료 상태면 처음 시간에서 다시 시작).
 * @param {ReturnType<typeof createTimerSnapshot>} snap
 * @param {number} nowMs
 */
export function startTimer(snap, nowMs) {
  if (snap.running) return snap;
  if (snap.mode === TIMER_MODES.COUNTDOWN) {
    const startRem = snap.baseRemainingMs <= 0 || snap.completed ? snap.totalMs : snap.baseRemainingMs;
    return {
      ...snap,
      baseRemainingMs: startRem,
      startedAtMs: nowMs,
      running: true,
      completed: false,
      completedAtMs: null,
      warningFired: startRem === snap.totalMs ? false : snap.warningFired,
    };
  }
  return {
    ...snap,
    startedAtMs: nowMs,
    running: true,
    completed: false,
  };
}

/**
 * 실행 중인 타이머/스톱워치를 일시정지한다.
 * @param {ReturnType<typeof createTimerSnapshot>} snap
 * @param {number} nowMs
 */
export function pauseTimer(snap, nowMs) {
  if (!snap.running) return snap;
  const ev = evaluateTimer(snap, nowMs);
  if (snap.mode === TIMER_MODES.COUNTDOWN) {
    return {
      ...snap,
      baseRemainingMs: ev.remainingMs,
      startedAtMs: null,
      running: false,
      completed: ev.completed,
      completedAtMs: ev.completed ? nowMs : snap.completedAtMs,
    };
  }
  return {
    ...snap,
    baseElapsedMs: ev.elapsedMs,
    startedAtMs: null,
    running: false,
  };
}

/**
 * 완료 시점에 상태를 종결로 확정한다.
 * @param {ReturnType<typeof createTimerSnapshot>} snap
 * @param {number} nowMs
 */
export function completeTimer(snap, nowMs) {
  if (snap.mode !== TIMER_MODES.COUNTDOWN) return snap;
  return {
    ...snap,
    baseRemainingMs: 0,
    startedAtMs: null,
    running: false,
    completed: true,
    completedAtMs: nowMs,
  };
}

/**
 * 현재 모드를 초기 상태로 되돌린다(다른 모드·제목·설명·디자인은 유지).
 * @param {ReturnType<typeof createTimerSnapshot>} snap
 */
export function resetTimer(snap) {
  if (snap.mode === TIMER_MODES.COUNTDOWN) {
    return {
      ...snap,
      baseRemainingMs: snap.totalMs,
      startedAtMs: null,
      running: false,
      completed: false,
      completedAtMs: null,
      warningFired: false,
    };
  }
  return {
    ...snap,
    baseElapsedMs: 0,
    startedAtMs: null,
    running: false,
    laps: [],
  };
}

/**
 * 프리셋 또는 목표 초로 카운트다운 시간을 즉시 설정한다.
 * @param {ReturnType<typeof createTimerSnapshot>} snap
 * @param {number} durationSec
 */
export function setCountdownDurationSec(snap, durationSec) {
  const totalMs = clampDurationSec(durationSec) * 1000;
  return {
    ...snap,
    mode: TIMER_MODES.COUNTDOWN,
    totalMs,
    baseRemainingMs: totalMs,
    startedAtMs: null,
    running: false,
    completed: false,
    completedAtMs: null,
    warningFired: false,
  };
}

/**
 * 실행/정지 중 어느 상태에서든 카운트다운 시간을 deltaSec만큼 조절한다.
 * @param {ReturnType<typeof createTimerSnapshot>} snap
 * @param {number} deltaSec
 * @param {number} nowMs
 */
export function adjustCountdownSeconds(snap, deltaSec, nowMs) {
  const ev = evaluateTimer(snap, nowMs);
  const deltaMs = Math.round(deltaSec * 1000);
  if (snap.running) {
    const nextRem = Math.max(1000, Math.min(MAX_TIMER_SECONDS * 1000, ev.remainingMs + deltaMs));
    const nextTotal = Math.max(snap.totalMs, nextRem);
    return {
      ...snap,
      totalMs: nextTotal,
      baseRemainingMs: nextRem,
      startedAtMs: nowMs,
      completed: false,
      completedAtMs: null,
      warningFired: deltaSec > 0 ? false : snap.warningFired,
    };
  }
  const baseSec = ev.idle || snap.completed ? Math.round(snap.totalMs / 1000) : Math.ceil(ev.remainingMs / 1000);
  const clampedSec = clampDurationSec(baseSec + Math.round(deltaSec));
  const ms = clampedSec * 1000;
  const nextTotal = ev.idle || snap.completed ? ms : Math.max(snap.totalMs, ms);
  return {
    ...snap,
    totalMs: nextTotal,
    baseRemainingMs: ms,
    startedAtMs: null,
    completed: false,
    completedAtMs: null,
    warningFired: false,
  };
}

/**
 * 현재 스톱워치 또는 카운트다운의 랩 구간을 기록한다.
 * @param {ReturnType<typeof createTimerSnapshot>} snap
 * @param {number} nowMs
 */
export function recordLap(snap, nowMs) {
  const ev = evaluateTimer(snap, nowMs);
  const cumulativeMs = Math.round(ev.mode === TIMER_MODES.STOPWATCH ? ev.elapsedMs : Math.max(0, snap.totalMs - ev.remainingMs));
  const prevTotal = snap.laps.length > 0 ? snap.laps[snap.laps.length - 1].cumulativeMs : 0;
  const splitMs = Math.max(0, cumulativeMs - prevTotal);
  const entry = {
    index: snap.laps.length + 1,
    splitMs,
    cumulativeMs,
    text: formatStopwatchParts(cumulativeMs).fullText,
    splitText: formatStopwatchParts(splitMs).fullText,
  };
  return {
    ...snap,
    laps: [...snap.laps, entry],
  };
}

/**
 * 모드 전환 시 다른 모드의 상태·제목·설명·시계 디자인을 손실 없이 보존한다.
 * @param {ReturnType<typeof createTimerSnapshot>} snap
 * @param {'countdown'|'stopwatch'} nextMode
 * @param {number} nowMs
 */
export function switchTimerMode(snap, nextMode, nowMs) {
  if (snap.mode === nextMode) return snap;
  const paused = pauseTimer(snap, nowMs);
  return {
    ...paused,
    mode: nextMode === TIMER_MODES.STOPWATCH ? TIMER_MODES.STOPWATCH : TIMER_MODES.COUNTDOWN,
  };
}

/**
 * 시계 디자인 탭 전환 시 시간·제목·설명·실행 상태를 그대로 유지한다.
 * @param {ReturnType<typeof createTimerSnapshot>} snap
 * @param {'aperture'|'flip'|'vernier'|'swiss'} face
 */
export function switchClockFace(snap, face) {
  if (!CLOCK_FACES.includes(face) || snap.face === face) return snap;
  return { ...snap, face };
}
