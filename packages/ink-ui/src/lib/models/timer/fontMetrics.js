// Canvas 200px 폰트 실측 메트릭 — fonts.css rendering weight(600)와 1:1 일치 (PRD §6.2)

export const NUMERAL_WEIGHT = 600;
const MEASURE_PX = 200;

export const TIMER_FONT_CATALOG = Object.freeze({
  mono: {
    id: 'mono',
    label: 'IBM Plex Mono',
    cssFamily: "'IBM Plex Mono', 'Freesentation', ui-monospace, SFMono-Regular, monospace",
    defaultAdvance: 0.6,
    colonAdvance: 0.42,
    dotAdvance: 0.34,
  },
  paperlogy: {
    id: 'paperlogy',
    label: 'Paperlogy',
    cssFamily: "'Paperlogy', 'Freesentation', sans-serif",
    defaultAdvance: 0.62,
    colonAdvance: 0.3,
    dotAdvance: 0.26,
  },
  freesentation: {
    id: 'freesentation',
    label: 'Freesentation',
    cssFamily: "'Freesentation', sans-serif",
    defaultAdvance: 0.58,
    colonAdvance: 0.28,
    dotAdvance: 0.25,
  },
  system: {
    id: 'system',
    label: '시스템 글꼴',
    labelKey: 'timer.font.system',
    cssFamily: "-apple-system, BlinkMacSystemFont, 'SF Pro Display', 'Segoe UI Variable', 'Segoe UI', sans-serif",
    defaultAdvance: 0.59,
    colonAdvance: 0.29,
    dotAdvance: 0.26,
  },
});

/**
 * 글꼴 카탈로그 항목의 현지화 라벨을 반환한다(`system` -> `timer.font.system`).
 * @param {{ id: string, label: string, labelKey?: string }} font
 * @param {(key: string) => string} [tr]
 */
export function localizedFontLabel(font, tr) {
  if (font?.labelKey && typeof tr === 'function') {
    const out = tr(font.labelKey);
    return out === font.labelKey ? font.label : out;
  }
  return font?.label ?? '';
}

/** @type {CanvasRenderingContext2D | null} */
let cachedCtx = null;
const advanceCache = new Map();

function getMeasureCtx() {
  if (cachedCtx) return cachedCtx;
  if (typeof document === 'undefined') return null;
  try {
    const canvas = document.createElement('canvas');
    cachedCtx = canvas.getContext('2d');
    return cachedCtx;
  } catch {
    return null;
  }
}

export function getFontEntry(fontId) {
  return TIMER_FONT_CATALOG[fontId] ?? TIMER_FONT_CATALOG.mono;
}

/**
 * 글꼴의 단일 문자 폭 비율(advance / fontSize)을 Canvas 200px(weight=600)로 실측하거나 폴백한다.
 * @param {string} ch
 * @param {string} fontId
 * @returns {number}
 */
export function measureCharAdvanceUnit(ch, fontId = 'mono') {
  const entry = getFontEntry(fontId);
  const key = `${entry.id}|${ch}`;
  const hit = advanceCache.get(key);
  if (hit !== undefined) return hit;

  const ctx = getMeasureCtx();
  if (ctx) {
    ctx.font = `${NUMERAL_WEIGHT} ${MEASURE_PX}px ${entry.cssFamily}`;
    const w = ctx.measureText(ch).width;
    if (Number.isFinite(w) && w > 0) {
      const unit = w / MEASURE_PX;
      advanceCache.set(key, unit);
      return unit;
    }
  }

  let fallback = entry.defaultAdvance;
  if (ch === ':') fallback = entry.colonAdvance;
  else if (ch === '.') fallback = entry.dotAdvance;
  advanceCache.set(key, fallback);
  return fallback;
}

/**
 * 스톱워치 자릿수 확장(`59:59.99` -> `1:00:00.00` -> `10:00:00.00`)과
 * `.cc` 영역을 포함한 실시간 필요 em 폭(`--num-run-dynamic`)을 계산한다.
 * @param {string} mainText
 * @param {string | null} centisText
 * @param {string} [fontId='mono']
 */
export function computeNumeralMetrics(mainText, centisText = null, fontId = 'mono') {
  const main = String(mainText || '00:00');
  // 0~9 중 가장 넓은 숫자 폭을 기준 등폭으로 사용해 시간 흐름 시 흔들림(jitter) 방지
  let maxDigitAdvance = 0;
  for (let d = 0; d <= 9; d += 1) {
    const u = measureCharAdvanceUnit(String(d), fontId);
    if (u > maxDigitAdvance) maxDigitAdvance = u;
  }

  let mainRunUnits = 0;
  for (const ch of main) {
    mainRunUnits += ch >= '0' && ch <= '9' ? maxDigitAdvance : measureCharAdvanceUnit(ch, fontId);
  }

  // 스톱워치 .cc 서브디지트는 본문 크기의 약 48% 스케일로 계산 + 숨통 여유 0.16em
  let centisUnits = 0;
  if (centisText) {
    for (const ch of centisText) {
      centisUnits += (ch >= '0' && ch <= '9' ? maxDigitAdvance : measureCharAdvanceUnit(ch, fontId)) * 0.5;
    }
    centisUnits += 0.18;
  }

  const totalRunUnits = Number((mainRunUnits + centisUnits + 0.12).toFixed(3));
  return {
    weight: NUMERAL_WEIGHT,
    maxDigitAdvance: Number(maxDigitAdvance.toFixed(3)),
    mainRunUnits: Number(mainRunUnits.toFixed(3)),
    centisUnits: Number(centisUnits.toFixed(3)),
    totalRunUnits,
    cssFamily: getFontEntry(fontId).cssFamily,
  };
}
