// 10종 칠판 WCAG 2.1 상대 휘도 대비 · 자동 잉크 선택 · 비파괴 렌더 타임 보정 순수 모델.

import { INK_COLORS, normalizeHex, resolvePaletteHex } from '../models/palette.js';
import { getBoardTemplate } from './boardTemplates.js';

export const MIN_PEN_CONTRAST = 3.0;
export const MIN_TEXT_CONTRAST = 4.5;
export const MIN_MARKER_INK_CONTRAST = 4.5;
export const MIN_MARKER_VISIBILITY = 1.25;
export const MIN_MARKER_COLOR_DISTANCE = 65;
export const DEFAULT_SELECTION_COLOR = '#FF9F0A';

/** 다크 보드에서 CR < 3.0 인 저대비 암색을 밝게 리프트하는 비파괴 렌더 맵. */
const LIGHT_LIFT_ON_DARK = Object.freeze({
  K: '#FFFFFF',
  NV: '#93C5FD',
  BR: '#FDBA74',
  GR: '#D1D5DB',
  B: '#93C5FD',
  PU: '#C4B5FD',
  R: '#FCA5A5',
  G: '#6EE7B7',
});

/** 라이트 보드에서 CR < 3.0 인 저대비 명색(펜/도형/텍스트 전용, 형광펜 제외)을 어둡게 보정하는 맵. */
const DARK_SINK_ON_LIGHT = Object.freeze({
  W: '#1A1A1A',
  LY: '#B45309',
  Y: '#B45309',
  SB: '#0369A1',
  L: '#4D7C0F',
  O: '#C2410C',
  TL: '#0E7490',
});

/** @param {string} hex */
function hexToRgb(hex) {
  const norm = normalizeHex(hex) ?? '#1A1A1A';
  return [
    parseInt(norm.slice(1, 3), 16),
    parseInt(norm.slice(3, 5), 16),
    parseInt(norm.slice(5, 7), 16),
  ];
}

/** @param {number} v */
function srgbToLinear(v) {
  const c = v / 255;
  return c <= 0.03928 ? c / 12.92 : Math.pow((c + 0.055) / 1.055, 2.4);
}

/** @param {string} hex1 @param {string} hex2 */
export function srgbColorDistance(hex1, hex2) {
  const [r1, g1, b1] = hexToRgb(hex1);
  const [r2, g2, b2] = hexToRgb(hex2);
  return Math.hypot(r1 - r2, g1 - g2, b1 - b2);
}

/** @param {string} hex */
export function relativeLuminance(hex) {
  const [r, g, b] = hexToRgb(hex);
  return 0.2126 * srgbToLinear(r) + 0.7152 * srgbToLinear(g) + 0.0722 * srgbToLinear(b);
}

/**
 * WCAG 2.1 상대 휘도 대비율 (1.0 ~ 21.0).
 * @param {string} fgHex
 * @param {string} bgHex
 * @returns {number}
 */
export function contrastRatio(fgHex, bgHex) {
  const l1 = relativeLuminance(fgHex);
  const l2 = relativeLuminance(bgHex);
  const hi = Math.max(l1, l2);
  const lo = Math.min(l1, l2);
  return (hi + 0.05) / (lo + 0.05);
}

/**
 * @param {string} fgHex
 * @param {string} bgHex
 * @param {number} alpha
 */
export function blendSourceOver(fgHex, bgHex, alpha) {
  const [fr, fg, fb] = hexToRgb(fgHex);
  const [br, bg, bb] = hexToRgb(bgHex);
  const r = Math.round(fr * alpha + br * (1 - alpha));
  const g = Math.round(fg * alpha + bg * (1 - alpha));
  const b = Math.round(fb * alpha + bb * (1 - alpha));
  return `#${r.toString(16).padStart(2, '0')}${g.toString(16).padStart(2, '0')}${b.toString(16).padStart(2, '0')}`.toUpperCase();
}

/**
 * @param {string} fgHex
 * @param {string} bgHex
 * @param {number} alpha
 */
export function blendMultiply(fgHex, bgHex, alpha) {
  const [fr, fg, fb] = hexToRgb(fgHex);
  const [br, bg, bb] = hexToRgb(bgHex);
  const mr = (fr * br) / 255;
  const mg = (fg * bg) / 255;
  const mb = (fb * bb) / 255;
  const r = Math.round(mr * alpha + br * (1 - alpha));
  const g = Math.round(mg * alpha + bg * (1 - alpha));
  const b = Math.round(mb * alpha + bb * (1 - alpha));
  return `#${r.toString(16).padStart(2, '0')}${g.toString(16).padStart(2, '0')}${b.toString(16).padStart(2, '0')}`.toUpperCase();
}

/** @type {Map<string, string>} */
const resolveBoardInkCache = new Map();
const MAX_BOARD_INK_CACHE = 512;

/**
 * 보드 배경 위에서 항목/커서/미리보기 색을 비파괴 렌더 타임 보정한다.
 * - `frame`: 무변환
 * - `marker`: 다크 K→W, 라이트 W→K만 치환하고 형광펜 색상 원색 유지
 * - 그 외(펜·도형·글자·커서): CR < 3.0이면 고대비 보정 색으로 안전 리프트/싱크
 * @param {string} codeOrHex
 * @param {string} background
 * @param {{ tool?: string, minimalSafeOnly?: boolean }} [opts]
 * @returns {string}
 */
export function resolveBoardInkColor(codeOrHex, background, opts = {}) {
  if (!background || background === 'frame') return resolvePaletteHex(codeOrHex);
  const isMarker = opts.tool === 'marker';
  const minimalSafeOnly = Boolean(opts.minimalSafeOnly);
  const cacheKey = `${codeOrHex}|${background}|${isMarker ? 1 : 0}|${minimalSafeOnly ? 1 : 0}`;
  const cached = resolveBoardInkCache.get(cacheKey);
  if (cached !== undefined) return cached;

  const rawHex = resolvePaletteHex(codeOrHex);
  const tpl = getBoardTemplate(background);
  let out = rawHex;
  if (tpl) {
    if (tpl.tone === 'dark') {
      if (codeOrHex === 'K') out = INK_COLORS.W;
      else if (!isMarker && !minimalSafeOnly && contrastRatio(rawHex, tpl.fallbackHex) < MIN_PEN_CONTRAST) {
        out = LIGHT_LIFT_ON_DARK[codeOrHex] ?? INK_COLORS.W;
      }
    } else {
      if (codeOrHex === 'W') out = INK_COLORS.K;
      else if (!isMarker && !minimalSafeOnly && contrastRatio(rawHex, tpl.fallbackHex) < MIN_PEN_CONTRAST) {
        out = DARK_SINK_ON_LIGHT[codeOrHex] ?? INK_COLORS.K;
      }
    }
  }
  if (resolveBoardInkCache.size >= MAX_BOARD_INK_CACHE) {
    const oldest = resolveBoardInkCache.keys().next().value;
    if (oldest !== undefined) resolveBoardInkCache.delete(oldest);
  }
  resolveBoardInkCache.set(cacheKey, out);
  return out;
}

/**
 * 칠판 진입·전환·도구 전환 시 다음 획에 쓸 스마트 자동 색 코드를 고른다.
 * @param {{
 *   background: string,
 *   tool: string,
 *   userPenColor?: string | null,
 *   userMarkerColor?: string | null,
 *   drawColor?: string,
 *   autoInkColor?: boolean,
 * }} opts
 * @returns {{ color: string, adjustedFrom: string | null }}
 */
export function pickSmartInkColor({
  background,
  tool,
  userPenColor = null,
  userMarkerColor = null,
  drawColor = 'R',
  autoInkColor = true,
}) {
  const isMarker = tool === 'marker';
  if (!background || background === 'frame') {
    const base = isMarker ? (userMarkerColor ?? drawColor) : (userPenColor ?? drawColor);
    return { color: base, adjustedFrom: null };
  }
  const tpl = getBoardTemplate(background);
  if (!tpl) return { color: drawColor, adjustedFrom: null };

  if (!autoInkColor) {
    const base = isMarker ? (userMarkerColor ?? drawColor) : (userPenColor ?? drawColor);
    return { color: base, adjustedFrom: null };
  }

  if (isMarker) {
    if (!userMarkerColor) return { color: tpl.recommendedMarkerColor, adjustedFrom: null };
    if (userMarkerColor === 'K' || userMarkerColor === 'W') {
      return { color: tpl.recommendedMarkerColor, adjustedFrom: userMarkerColor };
    }
    const uHex = resolvePaletteHex(userMarkerColor);
    const blended = blendSourceOver(uHex, tpl.fallbackHex, tpl.markerAlpha);
    const inkHex = resolvePaletteHex(tpl.recommendedColor);
    const inkCr = contrastRatio(inkHex, blended);
    const visCr = contrastRatio(blended, tpl.fallbackHex);
    const dist = srgbColorDistance(blended, tpl.fallbackHex);
    if (inkCr >= MIN_MARKER_INK_CONTRAST && visCr >= MIN_MARKER_VISIBILITY && dist >= MIN_MARKER_COLOR_DISTANCE) {
      return { color: userMarkerColor, adjustedFrom: null };
    }
    return { color: tpl.recommendedMarkerColor, adjustedFrom: userMarkerColor };
  }

  if (!userPenColor) return { color: tpl.recommendedColor, adjustedFrom: null };
  const uHex = resolvePaletteHex(userPenColor);
  if (contrastRatio(uHex, tpl.fallbackHex) >= MIN_PEN_CONTRAST) {
    return { color: userPenColor, adjustedFrom: null };
  }
  return { color: tpl.recommendedColor, adjustedFrom: userPenColor };
}

/**
 * 보드 배경에 맞는 선택 테두리·핸들 강조색을 돌려준다.
 * @param {string} background
 * @returns {string}
 */
export function selectionColorForBoard(background) {
  const tpl = getBoardTemplate(background);
  return tpl ? tpl.selectionColor : DEFAULT_SELECTION_COLOR;
}
