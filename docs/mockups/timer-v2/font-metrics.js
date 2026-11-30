(() => {
const T = (window.ShookTimerV2 = window.ShookTimerV2 || {});
/**
 * 슉쇽(ShookShok) 숫자 글꼴 실측 메트릭 엔진 — Tidy Task Toolkit fontMetrics.js 정밀 이식
 * 글꼴마다 숫자의 실제 잉크 높이(ink), 기준선 치우침(shift), 폭(advance), 콜론 폭(colon),
 * 자간 하한(trackMin)이 달라 200px 오프스크린 <canvas>로 실측한 뒤 CSS custom properties로 주입합니다.
 */

const MEASURE_SIZE = 200;
const NUMERAL_WEIGHT = 600;
const NUMERAL_GAP = 0.02;
const DIGITS = '0123456789';

const NUMERAL_DEFAULTS = Object.freeze({
  ink: 0.72,
  shift: -0.025,
  advance: 0.60,
  colon: 0.60,
  trackMin: 0.01,
});

const FONT_PRESETS = [
  {
    id: 'mono',
    label: 'IBM Plex Mono',
    desc: '정밀 모노스페이스',
    stack: "'IBM Plex Mono', 'Freesentation', ui-monospace, monospace",
  },
  {
    id: 'paperlogy',
    label: 'Paperlogy',
    desc: '지오메트릭 디스플레이',
    stack: "'Paperlogy', 'Freesentation', sans-serif",
  },
  {
    id: 'freesentation',
    label: 'Freesentation',
    desc: '깔끔한 UI 산세리프',
    stack: "'Freesentation', -apple-system, BlinkMacSystemFont, 'Apple SD Gothic Neo', sans-serif",
  },
  {
    id: 'system',
    label: 'SF Pro · 시스템',
    desc: 'macOS 네이티브',
    stack: "-apple-system, BlinkMacSystemFont, 'Apple SD Gothic Neo', system-ui, sans-serif",
  },
];

function findFontPreset(id) {
  return FONT_PRESETS.find((f) => f.id === id) || FONT_PRESETS[0];
}

const round4 = (v) => Math.round(v * 10000) / 10000;

function numeralMetrics(measure) {
  const glyphs = [...`${DIGITS}:`].map((ch) => {
    const m = measure(ch);
    return {
      ch,
      m,
      left: -m.actualBoundingBoxLeft,
      right: m.width - m.actualBoundingBoxRight,
    };
  });
  const digits = glyphs.filter((g) => g.ch !== ':');
  const colon = glyphs[glyphs.length - 1];
  const inkAscent = Math.max(...digits.map((g) => g.m.actualBoundingBoxAscent));
  const inkDescent = Math.max(...digits.map((g) => g.m.actualBoundingBoxDescent));
  const fontAscent = digits[0].m.fontBoundingBoxAscent;
  const fontDescent = digits[0].m.fontBoundingBoxDescent;
  const advance = Math.max(...digits.map((g) => g.m.width));
  const ink = inkAscent + inkDescent;

  if (
    !(ink > MEASURE_SIZE * 0.2) ||
    !(advance > 0) ||
    !Number.isFinite(fontAscent) ||
    !Number.isFinite(fontDescent)
  ) {
    return { ...NUMERAL_DEFAULTS };
  }

  let gap = Infinity;
  for (const a of glyphs) {
    for (const b of glyphs) {
      if (a.ch !== ':' || b.ch !== ':') {
        gap = Math.min(gap, a.right + b.left);
      }
    }
  }
  const em = (v) => v / MEASURE_SIZE;
  return {
    ink: round4(em(ink)),
    shift: round4(em((fontAscent - fontDescent) / 2 - (inkAscent - inkDescent) / 2)),
    advance: round4(em(advance)),
    colon: round4(em(colon.m.width)),
    trackMin: round4(NUMERAL_GAP - em(gap)),
  };
}

function measureNumerals(fontStack) {
  const ctx = typeof document === 'undefined' ? null : document.createElement('canvas').getContext('2d');
  if (!ctx) return { ...NUMERAL_DEFAULTS };
  ctx.font = `${NUMERAL_WEIGHT} ${MEASURE_SIZE}px ${fontStack}`;
  return numeralMetrics((text) => ctx.measureText(text));
}

async function applyNumeralMetrics(targetEl, fontStack) {
  if (typeof document === 'undefined') return { ...NUMERAL_DEFAULTS };
  try {
    await document.fonts.load(`${NUMERAL_WEIGHT} ${MEASURE_SIZE}px ${fontStack}`, `${DIGITS}:`);
  } catch {}
  const metrics = measureNumerals(fontStack);
  if (targetEl) {
    targetEl.style.setProperty('--timer-num-font', fontStack);
    targetEl.style.setProperty('--tk-num-ink', String(metrics.ink));
    targetEl.style.setProperty('--tk-num-shift', String(metrics.shift));
    targetEl.style.setProperty('--tk-num-advance', String(metrics.advance));
    targetEl.style.setProperty('--tk-num-colon', String(metrics.colon));
    targetEl.style.setProperty('--tk-num-track-min', String(metrics.trackMin));
  }
  return metrics;
}

Object.assign(T, {
  MEASURE_SIZE,
  NUMERAL_WEIGHT,
  NUMERAL_GAP,
  NUMERAL_DEFAULTS,
  FONT_PRESETS,
  findFontPreset,
  numeralMetrics,
  measureNumerals,
  applyNumeralMetrics,
});
})();
