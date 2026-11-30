(() => {
const T = (window.ShookTimerV2 = window.ShookTimerV2 || {});
/**
 * 슉쇽(ShookShok) 타이머 v2 코어 엔진 — Tidy Task Toolkit v6.1.0 전수조사 정밀 이식 + 통합 탭 레지스트리
 * - 단조 시계(performance.now) 기반 경과/남은 시간 계산 (누적 오차 0)
 * - alarmPlan + createAlarmTracker (중복·누락 없는 경고/종료 스케줄링)
 * - SOUND_GROUPS · SOUND_LIBRARY (티크/경고/종료 카테고리화)
 * - CLOCK_TABS (수용 2종 + 신규 제안 5종 통합 멀티탭 메타데이터)
 * - 아날로그 극좌표/드래그(advanceAngle), 모래시계 부피 적분(sandHeights), 자연어 입력 파싱
 */

const MAX_MS = 60 * 60 * 1000;
const PRESETS = [0.5, 1, 2, 3, 5, 10, 15, 20, 30, 40];
const WARNING_LEADS = [5, 10, 20, 30, 60];
const WARNING_DURATIONS = [null, 2, 5, 10, 20];

const CLOCK_TABS = [
  {
    id: 'aperture',
    file: '01-aperture.html',
    badge: '수용 · 개편',
    badgeTone: 'accepted',
    name: '어퍼처',
    subtitle: '광학 아크 다이얼',
    defaultKind: 'digital',
    desc: '라이카·브라운 절삭 베젤 안에 광학 아크와 대형 숫자·포인터 드래그를 결합하고 제목 아래 설명 배치를 적용했습니다.',
  },
  {
    id: 'flip',
    file: '02-split-flap.html',
    badge: '수용 · 개편',
    badgeTone: 'accepted',
    name: '스플릿 플립',
    subtitle: '기계식 3D 플랩',
    defaultKind: 'digital',
    desc: '알루미늄 플립 섀시와 우측 오렌지 노브 조작을 유지한 채 활동 제목·설명을 상단에 통일 배치했습니다.',
  },
  {
    id: 'vernier',
    file: '03-horizon-vernier.html',
    badge: '신규 1',
    badgeTone: 'new',
    name: '버니어',
    subtitle: '선형 정밀 눈금자',
    defaultKind: 'digital',
    desc: '상단 대형 숫자와 하단 수평 아노다이즈드 레일·앰버 포인터 드래그로 남은 시간을 직관적으로 가늠합니다.',
  },
  {
    id: 'swiss',
    file: '04-swiss-horology.html',
    badge: '신규 2',
    badgeTone: 'new',
    name: '스위스',
    subtitle: '티타늄 아날로그',
    defaultKind: 'analog',
    desc: 'Mondaine × Braun BC02 감성의 극박형 티타늄 베젤, 바통 눈금, 잔여 부채꼴과 6시 방향 미니멀 디지털 창입니다.',
  },
  {
    id: 'hourglass',
    file: '05-quartz-hourglass.html',
    badge: '신규 3',
    badgeTone: 'new',
    name: '모래시계',
    subtitle: '붕규산 유리 적분',
    defaultKind: 'hourglass',
    desc: '곡선 유리 부피 적분(sandHeights) 기반 앰버 모래 흐름과 우측 정밀 디지털 판독을 결합한 스튜디오 오브제입니다.',
  },
  {
    id: 'matrix',
    file: '06-dot-matrix.html',
    badge: '신규 4',
    badgeTone: 'new',
    name: '매트릭스',
    subtitle: '리세스드 도트 글래스',
    defaultKind: 'digital',
    desc: 'TE × Braun 모노블록 검은 유리 창 안에 5×7 원형 도트 매트릭스 숫자와 하단 30-도트 진행 바를 정밀 렌더링합니다.',
  },
  {
    id: 'chrono',
    file: '07-studio-chrono.html',
    badge: '신규 5',
    badgeTone: 'new',
    name: '크로노',
    subtitle: '스톱워치 · 랩 겸용',
    defaultKind: 'stopwatch',
    desc: '스페이스 그레이 오벌 크로노그래프 베젤과 1/100초·60초 스윕 포인터, 카운트다운↔스톱워치 즉시 전환을 지원합니다.',
  },
];

const SOUND_GROUPS = {
  tick: { clock: '시계', rhythm: '리듬', light: '가벼운 소리' },
  warning: { beep: '전자음', tone: '맑은 소리', tension: '긴장감' },
  end: { bell: '종 · 벨', calm: '차분한 소리', bright: '밝은 알림' },
};

const SOUND_LIBRARY = {
  tick: [
    { id: 'clock-closeup', label: '기계식 시계', group: 'clock' },
    { id: 'small-tick', label: '작은 초침', group: 'clock' },
    { id: 'wall-clock', label: '벽시계', group: 'clock' },
    { id: 'woodblock', label: '우드블록', group: 'rhythm' },
    { id: 'metronome', label: '메트로놈', group: 'rhythm' },
    { id: 'soft-tap', label: '부드러운 톡', group: 'light' },
    { id: 'water-drop', label: '작은 물방울', group: 'light' },
    { id: 'button-click', label: '버튼 클릭', group: 'light' },
  ],
  warning: [
    { id: 'double-beep', label: '이중 비프', group: 'beep' },
    { id: 'time-signal', label: '라디오 시보', group: 'beep' },
    { id: 'soft-ding', label: '부드러운 딩', group: 'tone' },
    { id: 'chime-alert', label: '알림 멜로디', group: 'tone' },
    { id: 'pulse-tone', label: '잔잔한 맥박', group: 'tension' },
  ],
  end: [
    { id: 'winning-chimes', label: '성공 차임', group: 'bright' },
    { id: 'clock-gong', label: '고전 시계 종', group: 'bell' },
    { id: 'counter-bell', label: '호출 벨', group: 'bell' },
    { id: 'singing-bowl', label: '싱잉볼', group: 'calm' },
    { id: 'triangle', label: '트라이앵글', group: 'calm' },
  ],
};

const clampMs = (n) => Math.max(0, Math.min(MAX_MS, Number.isFinite(n) ? Math.round(n) : 0));

function createTimer(kind = 'digital', durationMs = 300000) {
  return {
    kind,
    phase: 'ready',
    initialMs: kind === 'stopwatch' ? 0 : clampMs(durationMs),
    remainingMs: kind === 'stopwatch' ? 0 : clampMs(durationMs),
    elapsedMs: 0,
    anchorMs: 0,
    runId: 0,
    laps: [],
  };
}

function sampleTimer(state, now = performance.now()) {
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

function transitionTimer(state, action, now = performance.now()) {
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
      return { ...createTimer(state.kind, state.initialMs || 300000), runId: state.runId };
    case 'restart':
      return {
        ...createTimer(state.kind, state.initialMs || 300000),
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
    case 'toggleMode': {
      // 탭 전환이 아닌 같은 시계 안에서의 카운트다운 ↔ 스톱워치 모드 전환 (남은 시간/초기값 보존)
      const targetKind = action.kind === 'stopwatch' ? 'stopwatch' : 'digital';
      if (targetKind === state.kind) return next;
      if (targetKind === 'stopwatch') {
        return {
          ...next,
          kind: 'stopwatch',
          phase: 'ready',
          elapsedMs: 0,
          laps: [],
        };
      }
      const restore = next.initialMs > 0 ? next.initialMs : 300000;
      return {
        ...createTimer('digital', restore),
        runId: next.runId,
      };
    }
    default:
      return next;
  }
}

/* --- Tidy Task alarmPlan.js 정밀 이식 --- */
function createAlarmTracker() {
  return { runId: -1, warningStart: null, lead: null };
}

function alarmPlan(state, prefs, tracker) {
  if (tracker.runId !== state.runId || tracker.lead !== prefs.warningLeadSeconds) {
    tracker.runId = state.runId;
    tracker.warningStart = null;
    tracker.lead = prefs.warningLeadSeconds ?? 10;
  }
  if (state.phase !== 'running') return null;
  if (state.kind === 'stopwatch') {
    return { tick: !!prefs.tickEnabled, endIn: null, warningIn: null, warningFor: 0, end: false };
  }
  const r = state.remainingMs / 1000;
  const e = state.elapsedMs / 1000;
  const lead = prefs.warningLeadSeconds ?? 10;
  if (r > lead || tracker.warningStart == null) {
    tracker.warningStart = e + Math.max(0, r - lead);
  }
  const warningIn = Math.max(0, tracker.warningStart - e);
  const consumed = Math.max(0, e - tracker.warningStart);
  const warningFor = Math.max(
    0,
    Math.min(
      r - warningIn,
      prefs.warningDurationSeconds == null ? Infinity : prefs.warningDurationSeconds - consumed,
    ),
  );
  return {
    tick: !!prefs.tickEnabled,
    endIn: r,
    end: prefs.endEnabled === true,
    warningIn: prefs.warningEnabled && warningFor > 0 ? warningIn : null,
    warningFor,
  };
}

function formatTime(ms, stopwatch = false) {
  const safe = Math.max(0, ms);
  const seconds = stopwatch ? Math.floor(safe / 1000) : Math.ceil(safe / 1000);
  const hours = Math.floor(seconds / 3600);
  const minutes = stopwatch && hours ? Math.floor(seconds / 60) % 60 : Math.floor(seconds / 60);
  const main = `${stopwatch && hours ? `${hours}:` : ''}${String(minutes).padStart(2, '0')}:${String(seconds % 60).padStart(2, '0')}`;
  return stopwatch ? `${main}.${String(Math.floor(safe / 10) % 100).padStart(2, '0')}` : main;
}

function sandFraction(state) {
  if (state.kind === 'stopwatch') return 0;
  const denom = state.elapsedMs + state.remainingMs;
  if (denom <= 0) return 0;
  return state.remainingMs === 0 ? 0 : Math.max(0, Math.min(1, state.remainingMs / denom));
}

function parseQuickDuration(raw) {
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
function pointAt(degrees, radius, center = 150) {
  const angle = (degrees * Math.PI) / 180;
  return { x: center + Math.sin(angle) * radius, y: center - Math.cos(angle) * radius };
}

function sectorPath(fraction, center = 150, radius = 112) {
  const f = Math.max(0, Math.min(1, fraction));
  if (f <= 0) return '';
  if (f >= 0.9999) {
    return `M${center} ${center - radius} A${radius} ${radius} 0 1 1 ${center} ${center + radius} A${radius} ${radius} 0 1 1 ${center} ${center - radius} Z`;
  }
  const p = pointAt(f * 360, radius, center);
  return `M${center} ${center} L${center} ${center - radius} A${radius} ${radius} 0 ${f > 0.5 ? 1 : 0} 1 ${p.x.toFixed(2)} ${p.y.toFixed(2)} Z`;
}

function arcPath(fraction, center = 150, radius = 118) {
  const f = Math.max(0, Math.min(1, fraction));
  if (f <= 0.001) return '';
  const clamped = Math.min(0.9999, f);
  const start = pointAt(0, radius, center);
  const end = pointAt(clamped * 360, radius, center);
  return `M ${start.x.toFixed(2)} ${start.y.toFixed(2)} A ${radius} ${radius} 0 ${clamped > 0.5 ? 1 : 0} 1 ${end.x.toFixed(2)} ${end.y.toFixed(2)}`;
}

function pointerAngle(x, y, center = 150) {
  return ((Math.atan2(x - center, center - y) * 180) / Math.PI + 360) % 360;
}

function advanceAngle(current, previousPointer, pointer) {
  const delta = ((pointer - previousPointer + 540) % 360) - 180;
  return Math.max(0, Math.min(360, current + delta));
}

function sandHeights(fraction, height = 108) {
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

function createStudioSound() {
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
      else if (style === 'metronome') tone(880, 0.035, 'square', 0.04);
      else if (style === 'soft-tap') tone(420, 0.03, 'sine', 0.06);
      else if (style === 'water-drop') tone(920, 0.06, 'sine', 0.07);
      else if (style === 'button-click') tone(1040, 0.022, 'triangle', 0.05);
      else tone(1180, 0.025, 'triangle', 0.055);
    },
    warning(style = 'double-beep') {
      if (style === 'soft-ding') tone(880, 0.2, 'sine', 0.12);
      else if (style === 'time-signal') {
        tone(440, 0.08, 'sine', 0.1, 0);
        tone(880, 0.18, 'sine', 0.12, 0.14);
      } else if (style === 'chime-alert') {
        tone(659, 0.12, 'sine', 0.1, 0);
        tone(880, 0.16, 'sine', 0.11, 0.11);
      } else if (style === 'pulse-tone') tone(520, 0.15, 'triangle', 0.1);
      else {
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
        tone(587, 0.9, 'sine', 0.1, 0.04);
      } else if (style === 'counter-bell') {
        tone(1318, 0.55, 'sine', 0.15, 0);
      } else if (style === 'triangle') {
        tone(1568, 0.7, 'sine', 0.12, 0);
      } else {
        tone(523.25, 0.25, 'sine', 0.13, 0);
        tone(659.25, 0.25, 'sine', 0.13, 0.12);
        tone(783.99, 0.42, 'sine', 0.15, 0.24);
        tone(1046.5, 0.65, 'sine', 0.14, 0.38);
      }
    },
  };
}

const INK_ICONS = {
  play: `<svg viewBox="0 0 24 24" fill="currentColor"><path d="M7.5 5.6v12.8c0 .8.9 1.3 1.6.9l10.2-6.4c.7-.4.7-1.4 0-1.8L9.1 4.7c-.7-.4-1.6.1-1.6.9z"/></svg>`,
  pause: `<svg viewBox="0 0 24 24" fill="currentColor"><rect x="6.5" y="5" width="4" height="14" rx="1.3"/><rect x="13.5" y="5" width="4" height="14" rx="1.3"/></svg>`,
  reset: `<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M3 12a9 9 0 1 0 3-6.7L3 8"/><path d="M3 3v5h5"/></svg>`,
  flag: `<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M5 21V4"/><path d="M5 4h12l-2 4 2 4H5"/></svg>`,
  pin: `<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M12 17v5"/><path d="M9 10.76a2 2 0 0 1-1.11 1.79l-1.78.9A2 2 0 0 0 5 15.24V16a1 1 0 0 0 1 1h12a1 1 0 0 0 1-1v-.76a2 2 0 0 0-1.11-1.79l-1.78-.9A2 2 0 0 1 15 10.76V7a1 1 0 0 1 1-1 2 2 0 0 0 0-4H8a2 2 0 0 0 0 4 1 1 0 0 1 1 1z"/></svg>`,
  volume: `<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><polygon points="11 5 6 9 2 9 2 15 6 15 11 19 11 5"/><path d="M15.5 8.5a5 5 0 0 1 0 7"/><path d="M19 5a10 10 0 0 1 0 14"/></svg>`,
  sliders: `<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><line x1="4" y1="7" x2="20" y2="7"/><line x1="4" y1="17" x2="20" y2="17"/><circle cx="9" cy="7" r="2.2" fill="currentColor"/><circle cx="15" cy="17" r="2.2" fill="currentColor"/></svg>`,
  pip: `<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><rect x="3" y="4" width="18" height="16" rx="2.5"/><rect x="12" y="11" width="7" height="6" rx="1.2" fill="currentColor" stroke="none"/></svg>`,
  expand: `<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><polyline points="15 3 21 3 21 9"/><polyline points="9 21 3 21 3 15"/><line x1="21" y1="3" x2="14" y2="10"/><line x1="3" y1="21" x2="10" y2="14"/></svg>`,
  eyeOff: `<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M9.88 9.88a3 3 0 1 0 4.24 4.24"/><path d="M10.73 5.08A10.43 10.43 0 0 1 12 5c7 0 10 7 10 7a13.16 13.16 0 0 1-1.67 2.68"/><path d="M6.61 6.61A13.52 13.52 0 0 0 2 12s3 7 10 7a9.74 9.74 0 0 0 5.39-1.61"/><line x1="2" y1="2" x2="22" y2="22"/></svg>`,
  sun: `<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="4"/><path d="M12 2v2M12 20v2M4.93 4.93l1.41 1.41M17.66 17.66l1.41 1.41M2 12h2M20 12h2M6.34 17.66l-1.41 1.41M19.07 4.93l-1.41 1.41"/></svg>`,
  moon: `<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M12 3a6 6 0 0 0 9 9 9 9 0 1 1-9-9Z"/></svg>`,
  list: `<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><line x1="8" y1="6" x2="21" y2="6"/><line x1="8" y1="12" x2="21" y2="12"/><line x1="8" y1="18" x2="21" y2="18"/><line x1="3" y1="6" x2="3.01" y2="6"/><line x1="3" y1="12" x2="3.01" y2="12"/><line x1="3" y1="18" x2="3.01" y2="18"/></svg>`,
  plus: `<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"><path d="M12 5v14M5 12h14"/></svg>`,
  close: `<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"><path d="M18 6 6 18M6 6l12 12"/></svg>`,
};

Object.assign(T, {
  MAX_MS,
  PRESETS,
  WARNING_LEADS,
  WARNING_DURATIONS,
  CLOCK_TABS,
  SOUND_GROUPS,
  SOUND_LIBRARY,
  INK_ICONS,
  createTimer,
  sampleTimer,
  transitionTimer,
  createAlarmTracker,
  alarmPlan,
  formatTime,
  sandFraction,
  parseQuickDuration,
  pointAt,
  sectorPath,
  arcPath,
  pointerAngle,
  advanceAngle,
  sandHeights,
  createStudioSound,
});
})();
