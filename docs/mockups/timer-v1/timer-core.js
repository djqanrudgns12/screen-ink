/**
 * 슉쇽(ShookShok) 타이머 코어 엔진 — Tidy Task Toolkit v6.1.0 정밀 로직 이식 + 고도화
 * - 단조 시계(performance.now) 기반 경과/남은 시간 계산 (누적 오차 0)
 * - 1시간(60분) 카운트다운 상한 · 스톱워치 무제한 + 1/100초 + 랩타임
 * - 아날로그 극좌표/드래그/한 바퀴 경계 보존(advanceAngle)
 * - 곡선 유리 모래시계 부피 적분 역산(sandHeights)
 * - 자연어 빠른 시간 입력 파싱(parseQuickDuration)
 * - Web Audio API 네트워크-0 스튜디오 신디사이저(createStudioSound)
 */

export const MAX_MS = 60 * 60 * 1000;
export const PRESETS = [0.5, 1, 2, 3, 5, 10, 15, 20, 30, 40];
export const WARNING_LEADS = [5, 10, 20, 30, 60];
export const WARNING_DURATIONS = [null, 2, 5, 10];
export const TIMER_KINDS = ['digital', 'analog', 'hourglass', 'stopwatch'];
export const TIMER_NAMES = {
  digital: '디지털 타이머',
  analog: '아날로그 타이머',
  hourglass: '모래시계',
  stopwatch: '스톱워치',
};

export const SOUND_OPTIONS = {
  tick: [
    { id: 'clock-closeup', label: '기계식 시계' },
    { id: 'woodblock', label: '우드블록' },
    { id: 'soft-tap', label: '소프트 틱' },
    { id: 'water-drop', label: '물방울' },
  ],
  warning: [
    { id: 'double-beep', label: '이중 비프' },
    { id: 'soft-ding', label: '맑은 딩' },
    { id: 'pulse-tone', label: '잔잔한 맥박' },
  ],
  end: [
    { id: 'winning-chimes', label: '성공 차임' },
    { id: 'singing-bowl', label: '싱잉볼' },
    { id: 'clock-gong', label: '고전 종소리' },
  ],
};

const clampMs = (n) => Math.max(0, Math.min(MAX_MS, Number.isFinite(n) ? Math.round(n) : 0));

export function createTimer(kind = 'digital', durationMs = 300000) {
  return {
    kind,
    phase: 'ready', // 'ready' | 'running' | 'paused' | 'completed'
    initialMs: kind === 'stopwatch' ? 0 : clampMs(durationMs),
    remainingMs: kind === 'stopwatch' ? 0 : clampMs(durationMs),
    elapsedMs: 0,
    anchorMs: 0,
    runId: 0,
    laps: [],
  };
}

export function sampleTimer(state, now = performance.now()) {
  const delta = state.phase === 'running' ? Math.max(0, now - state.anchorMs) : 0;
  const elapsedMs = state.elapsedMs + delta;
  const remainingMs = state.kind === 'stopwatch' ? 0 : Math.max(0, state.remainingMs - delta);
  return {
    ...state,
    elapsedMs,
    remainingMs,
    phase:
      state.kind !== 'stopwatch' && state.phase === 'running' && remainingMs === 0
        ? 'completed'
        : state.phase,
  };
}

export function transitionTimer(state, action, now = performance.now()) {
  const sampled = sampleTimer(state, now);
  const next = { ...sampled, anchorMs: now };
  const stopwatch = state.kind === 'stopwatch';

  switch (action.type) {
    case 'sample':
      return next;
    case 'start':
      if (next.phase === 'running' || (!stopwatch && next.remainingMs <= 0)) return next;
      if (next.phase === 'completed') return next;
      return { ...next, phase: 'running', runId: next.runId + (next.phase === 'ready' ? 1 : 0) };
    case 'pause':
      return next.phase === 'running' ? { ...next, phase: 'paused' } : next;
    case 'set':
      if (stopwatch || next.phase === 'running') return next;
      return {
        ...next,
        phase: next.phase === 'paused' ? 'paused' : 'ready',
        remainingMs: clampMs(action.ms ?? 0),
        initialMs: next.phase === 'paused' ? next.initialMs : clampMs(action.ms ?? 0),
        elapsedMs: next.phase === 'paused' ? next.elapsedMs : 0,
      };
    case 'adjust':
      if (stopwatch) return next;
      return transitionTimer(
        { ...next, phase: next.phase === 'completed' ? 'ready' : next.phase },
        {
          type: next.phase === 'running' ? 'adjustRunning' : 'set',
          ms: next.remainingMs + (action.ms ?? 0),
        },
        now,
      );
    case 'adjustRunning': {
      const remainingMs = clampMs(action.ms ?? 0);
      return { ...next, remainingMs, phase: remainingMs === 0 ? 'completed' : 'running' };
    }
    case 'reset':
      return { ...createTimer(state.kind, state.initialMs), runId: state.runId };
    case 'restart':
      return {
        ...createTimer(state.kind, state.initialMs),
        phase: 'running',
        anchorMs: now,
        runId: state.runId + 1,
      };
    case 'record':
      if (!stopwatch || next.phase !== 'running') return next;
      return {
        ...next,
        laps: [
          ...next.laps,
          {
            id: `${next.runId}-${next.laps.length + 1}`,
            sequence: next.laps.length + 1,
            elapsedMs: next.elapsedMs,
            splitMs: next.elapsedMs - (next.laps.at(-1)?.elapsedMs || 0),
          },
        ],
      };
    case 'switchKind': {
      const targetKind = action.kind || 'digital';
      const dur = state.initialMs > 0 ? state.initialMs : 300000;
      const fresh = createTimer(targetKind, dur);
      return fresh;
    }
    default:
      return next;
  }
}

export function formatTime(ms, stopwatch = false) {
  const safe = Math.max(0, ms);
  const seconds = stopwatch ? Math.floor(safe / 1000) : Math.ceil(safe / 1000);
  const hours = Math.floor(seconds / 3600);
  const minutes = stopwatch && hours ? Math.floor(seconds / 60) % 60 : Math.floor(seconds / 60);
  const main = `${stopwatch && hours ? `${hours}:` : ''}${String(minutes).padStart(2, '0')}:${String(seconds % 60).padStart(2, '0')}`;
  return stopwatch ? `${main}.${String(Math.floor(safe / 10) % 100).padStart(2, '0')}` : main;
}

export function sandFraction(state) {
  if (state.kind === 'stopwatch') return 0;
  const denom = state.elapsedMs + state.remainingMs;
  if (denom <= 0) return 0;
  return state.remainingMs === 0 ? 0 : Math.max(0, Math.min(1, state.remainingMs / denom));
}

/**
 * 자연어 시간 입력 파서: "5", "5m", "5분", "90s", "90초", "2:30", "1m 30s"
 * @returns {{ ok: boolean, ms?: number, error?: string }}
 */
export function parseQuickDuration(raw) {
  const s = String(raw || '').trim().toLowerCase();
  if (!s) return { ok: false, error: '시간을 입력해 주세요.' };

  let totalSec = 0;
  if (/^\d{1,2}:\d{1,2}$/.test(s)) {
    const [m, sec] = s.split(':').map(Number);
    if (sec > 59) return { ok: false, error: '초는 0~59 사이로 입력해 주세요.' };
    totalSec = m * 60 + sec;
  } else if (/^\d+(?:\.\d+)?\s*(?:s|sec|초)$/.test(s)) {
    totalSec = Math.round(parseFloat(s));
  } else if (/^\d+(?:\.\d+)?\s*(?:m|min|분)?$/.test(s)) {
    totalSec = Math.round(parseFloat(s) * 60);
  } else {
    const minM = s.match(/(\d+)\s*(?:m|min|분)/);
    const secM = s.match(/(\d+)\s*(?:s|sec|초)/);
    if (!minM && !secM) return { ok: false, error: '예: 5, 2:30, 90s, 15분' };
    totalSec = (minM ? Number(minM[1]) * 60 : 0) + (secM ? Number(secM[1]) : 0);
  }

  if (!Number.isFinite(totalSec) || totalSec <= 0) {
    return { ok: false, error: '1초 이상으로 입력해 주세요.' };
  }
  if (totalSec > 3600) {
    return { ok: false, error: '최대 60분(60:00)까지 설정할 수 있어요.' };
  }
  return { ok: true, ms: totalSec * 1000 };
}

/* --- 기하학 유틸리티 (Tidy Task geometry.js 이식) --- */

export function pointAt(degrees, radius, center = 150) {
  const angle = (degrees * Math.PI) / 180;
  return { x: center + Math.sin(angle) * radius, y: center - Math.cos(angle) * radius };
}

export function sectorPath(fraction, center = 150, radius = 112) {
  const f = Math.max(0, Math.min(1, fraction));
  if (f <= 0) return '';
  if (f >= 0.9999) {
    return `M${center} ${center - radius} A${radius} ${radius} 0 1 1 ${center} ${center + radius} A${radius} ${radius} 0 1 1 ${center} ${center - radius} Z`;
  }
  const p = pointAt(f * 360, radius, center);
  return `M${center} ${center} L${center} ${center - radius} A${radius} ${radius} 0 ${f > 0.5 ? 1 : 0} 1 ${p.x.toFixed(2)} ${p.y.toFixed(2)} Z`;
}

export function pointerAngle(x, y, center = 150) {
  return ((Math.atan2(x - center, center - y) * 180) / Math.PI + 360) % 360;
}

export function advanceAngle(current, previousPointer, pointer) {
  const delta = ((pointer - previousPointer + 540) % 360) - 180;
  return Math.max(0, Math.min(360, current + delta));
}

export function sandHeights(fraction, height = 108) {
  const f = Math.max(0, Math.min(1, fraction));
  function invert(amount, area) {
    if (amount <= 0) return 0;
    if (amount >= 1) return height;
    let low = 0;
    let high = 1;
    for (let i = 0; i < 32; i++) {
      const middle = (low + high) / 2;
      if (area(middle) < amount) low = middle;
      else high = middle;
    }
    return ((low + high) / 2) * height;
  }
  return {
    upper: invert(f, (v) => (7 * v + 75 * v * v - 25 * v * v * v) / 57),
    lower: invert(1 - f, (v) => (82 * v - 25 * v * v * v) / 57),
  };
}

/**
 * 아날로그 SVG 눈금·숫자·드래그 바늘 컨트롤러
 */
export function buildAnalogDialSvg(svg, {
  range = 60,
  center = 150,
  tickOuter = 132,
  tickMajorInner = 120,
  tickMinorInner = 125,
  numRadius = 102,
  sectorRadius = 115,
  handRadius = 86,
  minimal = false,
  showNumbers = true,
  onSetMs = () => {},
} = {}) {
  const ns = 'http://www.w3.org/2000/svg';
  const mk = (tag, attrs = {}) => {
    const el = document.createElementNS(ns, tag);
    for (const [k, v] of Object.entries(attrs)) el.setAttribute(k, String(v));
    return el;
  };

  svg.innerHTML = '';
  const sector = mk('path', { class: 'dial-sector', d: '' });
  const ticksG = mk('g', { class: 'dial-ticks' });
  const numsG = mk('g', { class: 'dial-numbers' });
  const handLine = mk('line', {
    class: 'dial-hand',
    x1: center,
    y1: center,
    x2: center,
    y2: center - handRadius,
    'stroke-linecap': 'round',
  });
  const hubOuter = mk('circle', { class: 'dial-hub-outer', cx: center, cy: center, r: minimal ? 7 : 9 });
  const hubInner = mk('circle', { class: 'dial-hub-inner', cx: center, cy: center, r: minimal ? 2.5 : 3.2 });
  const tipRing = mk('circle', { class: 'dial-tip', cx: center, cy: center - handRadius, r: minimal ? 4 : 5.5 });
  const hitRing = mk('circle', {
    class: 'dial-hit',
    cx: center,
    cy: center - handRadius,
    r: 28,
    fill: 'transparent',
    style: 'cursor: grab;',
  });

  for (let i = 0; i < range; i++) {
    const major = i % 5 === 0;
    if (minimal && !major) continue;
    const deg = (i / range) * 360;
    const p1 = pointAt(deg, major ? tickMajorInner : tickMinorInner, center);
    const p2 = pointAt(deg, tickOuter, center);
    ticksG.appendChild(mk('line', {
      x1: p1.x.toFixed(2),
      y1: p1.y.toFixed(2),
      x2: p2.x.toFixed(2),
      y2: p2.y.toFixed(2),
      class: major ? 'tick-major' : 'tick-minor',
      'stroke-linecap': 'round',
    }));
  }

  if (showNumbers && !minimal) {
    const count = range / 5;
    for (let i = 0; i < count; i++) {
      const deg = (i / count) * 360;
      const p = pointAt(deg, numRadius, center);
      const t = mk('text', {
        x: p.x.toFixed(2),
        y: p.y.toFixed(2),
        dy: '0.35em',
        'text-anchor': 'middle',
        class: 'dial-num',
      });
      t.textContent = String(i * 5);
      numsG.appendChild(t);
    }
  }

  svg.append(sector, ticksG, numsG, handLine, hubOuter, hubInner, tipRing, hitRing);

  let currentRange = range;
  let currentAngle = 0;
  let editable = true;
  let gesture = null;

  function render(remainingMs, isEditable, dialRange) {
    editable = isEditable;
    if (dialRange && dialRange !== currentRange) {
      currentRange = dialRange;
      buildAnalogDialSvg(svg, {
        range: dialRange,
        center,
        tickOuter,
        tickMajorInner,
        tickMinorInner,
        numRadius,
        sectorRadius,
        handRadius,
        minimal,
        showNumbers,
        onSetMs,
      });
      return;
    }
    if (!gesture) {
      currentAngle = Math.max(0, Math.min(360, (remainingMs / (currentRange * 60000)) * 360));
    }
    const f = currentAngle / 360;
    sector.setAttribute('d', sectorPath(f, center, sectorRadius));
    const tip = pointAt(currentAngle, handRadius, center);
    handLine.setAttribute('x2', tip.x.toFixed(2));
    handLine.setAttribute('y2', tip.y.toFixed(2));
    tipRing.setAttribute('cx', tip.x.toFixed(2));
    tipRing.setAttribute('cy', tip.y.toFixed(2));
    hitRing.setAttribute('cx', tip.x.toFixed(2));
    hitRing.setAttribute('cy', tip.y.toFixed(2));
    tipRing.style.display = editable ? '' : 'none';
    hitRing.style.display = editable ? '' : 'none';
  }

  const toLocal = (e) => {
    const m = svg.getScreenCTM();
    return m ? new DOMPoint(e.clientX, e.clientY).matrixTransform(m.inverse()) : null;
  };

  svg.onpointerdown = (e) => {
    if (!editable || e.button !== 0) return;
    const p = toLocal(e);
    if (!p) return;
    const distFromCenter = Math.hypot(p.x - center, p.y - center);
    if (distFromCenter < 18 || distFromCenter > tickOuter + 14) return;
    e.preventDefault();
    const pa = pointerAngle(p.x, p.y, center);
    const tip = pointAt(currentAngle, handRadius, center);
    const nearTip = Math.hypot(p.x - tip.x, p.y - tip.y) <= 32;
    const startAngle = nearTip ? currentAngle : pa;
    currentAngle = (Math.round((startAngle / 360) * currentRange) / currentRange) * 360;
    gesture = { id: e.pointerId, angle: startAngle, prev: pa };
    svg.setPointerCapture(e.pointerId);
    render(0, editable);
  };

  svg.onpointermove = (e) => {
    if (!gesture || gesture.id !== e.pointerId) return;
    const p = toLocal(e);
    if (!p || Math.hypot(p.x - center, p.y - center) < 18) return;
    const pa = pointerAngle(p.x, p.y, center);
    gesture.angle = advanceAngle(gesture.angle, gesture.prev, pa);
    gesture.prev = pa;
    const snappedMin = Math.round((gesture.angle / 360) * currentRange);
    currentAngle = (snappedMin / currentRange) * 360;
    render(0, editable);
    onSetMs(snappedMin * 60000, true);
  };

  const endGesture = (e) => {
    if (!gesture) return;
    const snappedMin = Math.round((currentAngle / 360) * currentRange);
    gesture = null;
    try {
      if (svg.hasPointerCapture(e.pointerId)) svg.releasePointerCapture(e.pointerId);
    } catch {}
    onSetMs(snappedMin * 60000, false);
  };

  svg.onpointerup = endGesture;
  svg.onpointercancel = () => { gesture = null; };

  return { render };
}

/**
 * 네트워크-0 스튜디오 Web Audio 신디사이저 (미리듣기 + 틱/경고/종료 재생)
 */
export function createStudioSound() {
  let ctx = null;
  const ensure = () => {
    if (!ctx) {
      const AC = window.AudioContext || window.webkitAudioContext;
      if (AC) ctx = new AC();
    }
    if (ctx && ctx.state === 'suspended') ctx.resume().catch(() => {});
    return ctx;
  };

  const tone = (freq, dur, type = 'sine', gainVal = 0.14, delay = 0) => {
    const c = ensure();
    if (!c) return;
    const t = c.currentTime + delay;
    const osc = c.createOscillator();
    const g = c.createGain();
    osc.type = type;
    osc.frequency.setValueAtTime(freq, t);
    g.gain.setValueAtTime(0.0001, t);
    g.gain.exponentialRampToValueAtTime(gainVal, t + 0.008);
    g.gain.exponentialRampToValueAtTime(0.0001, t + dur);
    osc.connect(g);
    g.connect(c.destination);
    osc.start(t);
    osc.stop(t + dur + 0.02);
  };

  return {
    tick(style = 'clock-closeup') {
      if (style === 'woodblock') tone(680, 0.045, 'triangle', 0.08);
      else if (style === 'soft-tap') tone(420, 0.03, 'sine', 0.06);
      else if (style === 'water-drop') tone(920, 0.06, 'sine', 0.07);
      else tone(1180, 0.025, 'triangle', 0.055);
    },
    warning(style = 'double-beep') {
      if (style === 'soft-ding') {
        tone(880, 0.18, 'sine', 0.12);
      } else if (style === 'pulse-tone') {
        tone(520, 0.14, 'triangle', 0.1);
      } else {
        tone(784, 0.09, 'sine', 0.11, 0);
        tone(784, 0.09, 'sine', 0.11, 0.13);
      }
    },
    end(style = 'winning-chimes') {
      if (style === 'singing-bowl') {
        tone(432, 1.4, 'sine', 0.16, 0);
        tone(864, 1.0, 'sine', 0.06, 0.02);
      } else if (style === 'clock-gong') {
        tone(392, 0.9, 'triangle', 0.16, 0);
        tone(587, 0.9, 'sine', 0.10, 0.04);
      } else {
        tone(523.25, 0.25, 'sine', 0.13, 0);
        tone(659.25, 0.25, 'sine', 0.13, 0.12);
        tone(783.99, 0.42, 'sine', 0.15, 0.24);
        tone(1046.5, 0.65, 'sine', 0.14, 0.38);
      }
    },
  };
}

/** 슉쇽 정밀 1.5px 선 아이콘 SVG 헬퍼 (이모지 전면 금지) */
export const INK_ICONS = {
  play: `<svg viewBox="0 0 24 24" fill="currentColor"><path d="M7.5 5.6v12.8c0 .8.9 1.3 1.6.9l10.2-6.4c.7-.4.7-1.4 0-1.8L9.1 4.7c-.7-.4-1.6.1-1.6.9z"/></svg>`,
  pause: `<svg viewBox="0 0 24 24" fill="currentColor"><rect x="6.5" y="5" width="4" height="14" rx="1.3"/><rect x="13.5" y="5" width="4" height="14" rx="1.3"/></svg>`,
  reset: `<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M3 12a9 9 0 1 0 3-6.7L3 8"/><path d="M3 3v5h5"/></svg>`,
  flag: `<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M5 21V4"/><path d="M5 4h12l-2 4 2 4H5"/></svg>`,
  pin: `<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M12 17v5"/><path d="M9 10.76a2 2 0 0 1-1.11 1.79l-1.78.9A2 2 0 0 0 5 15.24V16a1 1 0 0 0 1 1h12a1 1 0 0 0 1-1v-.76a2 2 0 0 0-1.11-1.79l-1.78-.9A2 2 0 0 1 15 10.76V7a1 1 0 0 1 1-1 2 2 0 0 0 0-4H8a2 2 0 0 0 0 4 1 1 0 0 1 1 1z"/></svg>`,
  volume: `<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><polygon points="11 5 6 9 2 9 2 15 6 15 11 19 11 5"/><path d="M15.5 8.5a5 5 0 0 1 0 7"/><path d="M19 5a10 10 0 0 1 0 14"/></svg>`,
  volumeOff: `<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><polygon points="11 5 6 9 2 9 2 15 6 15 11 19 11 5"/><line x1="22" y1="9" x2="16" y2="15"/><line x1="16" y1="9" x2="22" y2="15"/></svg>`,
  sliders: `<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><line x1="4" y1="7" x2="20" y2="7"/><line x1="4" y1="17" x2="20" y2="17"/><circle cx="9" cy="7" r="2.2" fill="currentColor"/><circle cx="15" cy="17" r="2.2" fill="currentColor"/></svg>`,
  pip: `<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><rect x="3" y="4" width="18" height="16" rx="2.5"/><rect x="12" y="11" width="7" height="6" rx="1.2" fill="currentColor" stroke="none"/></svg>`,
  expand: `<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><polyline points="15 3 21 3 21 9"/><polyline points="9 21 3 21 3 15"/><line x1="21" y1="3" x2="14" y2="10"/><line x1="3" y1="21" x2="10" y2="14"/></svg>`,
  check: `<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round"><polyline points="20 6 9 17 4 12"/></svg>`,
  type: `<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><polyline points="4 7 4 4 20 4 20 7"/><line x1="9" y1="20" x2="15" y2="20"/><line x1="12" y1="4" x2="12" y2="20"/></svg>`,
  note: `<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M12 20h9"/><path d="M16.5 3.5a2.1 2.1 0 0 1 3 3L7 19l-4 1 1-4Z"/></svg>`,
  digital: `<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><rect x="3" y="6" width="18" height="12" rx="2.5"/><path d="M8 12h.01M12 12h.01M16 12h.01"/></svg>`,
  analog: `<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="9"/><path d="M12 7v5l3.5 2"/></svg>`,
  hourglass: `<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M6 3h12"/><path d="M6 21h12"/><path d="M7 3v3a5 5 0 0 0 5 5 5 5 0 0 0 5-5V3"/><path d="M7 21v-3a5 5 0 0 1 5-5 5 5 0 0 1 5 5v3"/></svg>`,
  stopwatch: `<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="13" r="8"/><path d="M12 9v4l2.5 1.5"/><path d="M10 2h4"/><path d="m18.5 6.5 1.5-1.5"/></svg>`,
  eyeOff: `<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M9.88 9.88a3 3 0 1 0 4.24 4.24"/><path d="M10.73 5.08A10.43 10.43 0 0 1 12 5c7 0 10 7 10 7a13.16 13.16 0 0 1-1.67 2.68"/><path d="M6.61 6.61A13.52 13.52 0 0 0 2 12s3 7 10 7a9.74 9.74 0 0 0 5.39-1.61"/><line x1="2" y1="2" x2="22" y2="22"/></svg>`,
  sun: `<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="4"/><path d="M12 2v2M12 20v2M4.93 4.93l1.41 1.41M17.66 17.66l1.41 1.41M2 12h2M20 12h2M6.34 17.66l-1.41 1.41M19.07 4.93l-1.41 1.41"/></svg>`,
  moon: `<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M12 3a6 6 0 0 0 9 9 9 9 0 1 1-9-9Z"/></svg>`,
};
