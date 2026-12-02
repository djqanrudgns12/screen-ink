// 텍스트 스타일·치수·렌더링·플로팅 액션바 배치 순수 모델. DOM·Tauri 의존 0.
// 화면(DrawCanvas), 칠판(Board), 캡처 주석(AnnotateLayer), PNG/클립보드 내보내기가
// 단 하나의 진실 원천(Single Source of Truth)을 공유해 픽셀 단위 일치를 보장한다.

import { clamp } from './coords.js';
import { DEFAULT_FONT_FAMILY, DEFAULT_FONT_WEIGHT, formatCanvasFont, normalizeFontWeight, sanitizeFontName } from '../models/fontPicker.js';
import { isLightColor, resolvePaletteHex } from '../models/palette.js';
import { normalizeRect } from '../models/popoverPlacement.js';

/** @typedef {'left' | 'center' | 'right'} TextAlign */
/** @typedef {'none' | 'outline' | 'badge'} TextBgStyle */

export const TEXT_LINE_HEIGHT_RATIO = 1.3;
export const TEXT_MIN_FONT_SIZE = 12;
export const TEXT_MAX_FONT_SIZE = 120;

/** @type {readonly TextAlign[]} */
export const TEXT_ALIGNS = Object.freeze(['left', 'center', 'right']);

/** @type {readonly TextBgStyle[]} */
export const TEXT_BG_STYLES = Object.freeze(['none', 'outline', 'badge']);

/**
 * @param {unknown} value
 * @returns {TextAlign}
 */
export function normalizeTextAlign(value) {
  return value === 'center' || value === 'right' ? value : 'left';
}

/**
 * @param {unknown} value
 * @returns {TextBgStyle}
 */
export function normalizeTextBgStyle(value) {
  return value === 'outline' || value === 'badge' ? value : 'none';
}

/**
 * 다음 배경 스타일 순환 ('none' → 'outline' → 'badge' → 'none').
 * @param {unknown} current
 * @returns {TextBgStyle}
 */
export function nextTextBgStyle(current) {
  const cur = normalizeTextBgStyle(current);
  const idx = TEXT_BG_STYLES.indexOf(cur);
  return TEXT_BG_STYLES[(idx + 1) % TEXT_BG_STYLES.length];
}

/**
 * 다음 정렬 순환 ('left' → 'center' → 'right' → 'left').
 * @param {unknown} current
 * @returns {TextAlign}
 */
export function nextTextAlign(current) {
  const cur = normalizeTextAlign(current);
  const idx = TEXT_ALIGNS.indexOf(cur);
  return TEXT_ALIGNS[(idx + 1) % TEXT_ALIGNS.length];
}

/**
 * HEX 배경/글자 색에 대한 고대비 보색(#141416 또는 #FFFFFF)을 계산한다.
 * @param {string} hexColor
 * @returns {'#141416' | '#FFFFFF'}
 */
export function contrastInkForHex(hexColor) {
  return isLightColor(hexColor) ? '#141416' : '#FFFFFF';
}

/**
 * 텍스트 순수 크기(textW, textH)와 스타일(bgStyle)을 합쳐 최종 박스 치수·패딩·모서리 반경을 구한다.
 * - 'none' / 'outline'은 패딩 0 → 기존 저장 문서·히트박스·테스트와 100% 동일.
 * - 'badge'는 글자 크기에 비례한 넉넉한 여백과 둥근 알약 모서리를 부여한다.
 * @param {number} textW
 * @param {number} textH
 * @param {number} fontSize
 * @param {unknown} [bgStyle='none']
 * @returns {{ padX: number, padY: number, radius: number, w: number, h: number }}
 */
export function textBoxMetrics(textW, textH, fontSize, bgStyle = 'none') {
  const style = normalizeTextBgStyle(bgStyle);
  const fs = Number.isFinite(fontSize) && fontSize > 0 ? fontSize : 24;
  const tw = Math.max(fs * 0.5, Number.isFinite(textW) ? textW : 0);
  const th = Math.max(fs * TEXT_LINE_HEIGHT_RATIO, Number.isFinite(textH) ? textH : 0);
  if (style === 'badge') {
    const padX = Math.max(6, Math.round(fs * 0.42 * 10) / 10);
    const padY = Math.max(3, Math.round(fs * 0.2 * 10) / 10);
    const radius = Math.max(6, Math.round(fs * 0.3 * 10) / 10);
    return { padX, padY, radius, w: tw + padX * 2, h: th + padY * 2 };
  }
  return { padX: 0, padY: 0, radius: 0, w: tw, h: th };
}

/**
 * 둥근 사각형 경로(구형 Canvas 2D 호환 포함).
 * @param {any} ctx
 * @param {number} x
 * @param {number} y
 * @param {number} w
 * @param {number} h
 * @param {number} r
 */
function traceRoundedRect(ctx, x, y, w, h, r) {
  const cr = Math.max(0, Math.min(r, w / 2, h / 2));
  ctx.beginPath();
  if (typeof ctx.roundRect === 'function') {
    ctx.roundRect(x, y, w, h, cr);
    return;
  }
  ctx.moveTo(x + cr, y);
  ctx.lineTo(x + w - cr, y);
  ctx.quadraticCurveTo(x + w, y, x + w, y + cr);
  ctx.lineTo(x + w, y + h - cr);
  ctx.quadraticCurveTo(x + w, y + h, x + w - cr, y + h);
  ctx.lineTo(x + cr, y + h);
  ctx.quadraticCurveTo(x, y + h, x, y + h - cr);
  ctx.lineTo(x, y + cr);
  ctx.quadraticCurveTo(x, y, x + cr, y);
  ctx.closePath();
}

/**
 * 글꼴 문자열 — canvasRender.fontOf와 동일한 하위 호환 규약 유지.
 * @param {number} fontSize
 * @param {string} fontFamily
 * @param {number | null | undefined} [fontWeight]
 */
export function resolveTextCanvasFont(fontSize, fontFamily, fontWeight = undefined) {
  const family = sanitizeFontName(fontFamily) || DEFAULT_FONT_FAMILY;
  if (fontWeight != null) {
    return formatCanvasFont(fontSize, family, normalizeFontWeight(fontWeight));
  }
  return `${fontSize}px "${family}", sans-serif`;
}

/**
 * 캔버스에 TextItem을 그리는 단일 공통 렌더러.
 * - bgStyle='none' & align='left' 일 때는 기존 drawText와 완전히 동일한 호출 순서를 유지한다.
 * @param {any} ctx
 * @param {{
 *   x: number,
 *   y: number,
 *   w: number,
 *   h: number,
 *   text: string,
 *   color: string,
 *   fontSize: number,
 *   fontFamily?: string,
 *   fontWeight?: number,
 *   align?: TextAlign,
 *   bgStyle?: TextBgStyle,
 * }} item
 * @param {{
 *   resolvedColor: string,
 *   fallbackFamily?: string,
 *   alwaysFormatFont?: boolean,
 * }} opts
 */
export function paintTextItem(ctx, item, opts) {
  const align = normalizeTextAlign(item.align);
  const bgStyle = normalizeTextBgStyle(item.bgStyle);
  const resolved = opts.resolvedColor || resolvePaletteHex(item.color);
  const { fs, font } = textItemFont(item, opts);
  const lh = fs * TEXT_LINE_HEIGHT_RATIO;
  const lead = (lh - fs) / 2;
  const lines = String(item.text ?? '').split('\n');

  ctx.globalAlpha = 1;
  ctx.globalCompositeOperation = 'source-over';
  ctx.font = font;
  ctx.textBaseline = 'top';

  const metrics = textBoxMetrics(Math.max(0, (item.w ?? 0) - (bgStyle === 'badge' ? 0 : 0)), lines.length * lh, fs, bgStyle);
  const padX = bgStyle === 'badge' ? metrics.padX : 0;
  const padY = bgStyle === 'badge' ? metrics.padY : 0;
  const boxW = Number.isFinite(item.w) && item.w > 0 ? item.w : metrics.w;
  const boxH = Number.isFinite(item.h) && item.h > 0 ? item.h : metrics.h;

  if (bgStyle === 'badge') {
    traceRoundedRect(ctx, item.x, item.y, boxW, boxH, metrics.radius);
    ctx.fillStyle = resolved;
    ctx.fill();
  }

  let drawX = item.x + padX;
  if (align === 'center') {
    ctx.textAlign = 'center';
    drawX = item.x + boxW / 2;
  } else if (align === 'right') {
    ctx.textAlign = 'right';
    drawX = item.x + boxW - padX;
  } else if (ctx.textAlign && ctx.textAlign !== 'left') {
    ctx.textAlign = 'left';
  }

  if (bgStyle === 'outline') {
    const halo = contrastInkForHex(resolved);
    ctx.strokeStyle = halo === '#FFFFFF' ? 'rgba(255, 255, 255, 0.94)' : 'rgba(18, 18, 22, 0.9)';
    ctx.lineWidth = Math.max(2.5, Math.round(fs * 0.16 * 10) / 10);
    ctx.lineJoin = 'round';
    ctx.miterLimit = 2;
    for (let i = 0; i < lines.length; i++) {
      if (typeof ctx.strokeText === 'function') {
        ctx.strokeText(lines[i], drawX, item.y + padY + i * lh + lead);
      }
    }
  }

  ctx.fillStyle = bgStyle === 'badge' ? contrastInkForHex(resolved) : resolved;
  for (let i = 0; i < lines.length; i++) {
    ctx.fillText(lines[i], drawX, item.y + padY + i * lh + lead);
  }
}

/**
 * paintTextItem이 쓰는 글자 크기와 캔버스 font 문자열.
 * @param {{ fontSize: number, fontFamily?: string, fontWeight?: number }} item
 * @param {{ fallbackFamily?: string, alwaysFormatFont?: boolean }} opts
 */
function textItemFont(item, opts) {
  const fs = Number.isFinite(item.fontSize) && item.fontSize > 0 ? item.fontSize : 24;
  const family = sanitizeFontName(item.fontFamily) || opts.fallbackFamily || DEFAULT_FONT_FAMILY;
  const weight = item.fontWeight != null ? normalizeFontWeight(item.fontWeight) : opts.alwaysFormatFont ? DEFAULT_FONT_WEIGHT : undefined;
  return { fs, font: weight != null ? formatCanvasFont(fs, family, weight) : `${fs}px "${family}", sans-serif` };
}

/**
 * paintTextItem이 실제로 칠할 가로 범위(문서 좌표)를 지금 글꼴로 다시 잰다. 글꼴이 폴백되면 처음 잰 item.w보다
 * 글자가 넓어질 수 있어, 내보내기 dirty 영역을 이 범위로 넓힌다. measureText가 없으면 null(잴 수 없음).
 * @param {any} ctx  measureText가 있는 2D 컨텍스트(font·textAlign·textBaseline을 바꾼다)
 * @param {Parameters<typeof paintTextItem>[1]} item
 * @param {{ fallbackFamily?: string, alwaysFormatFont?: boolean }} [opts]
 * @returns {{ x0: number, x1: number } | null}
 */
export function measureTextItemInkX(ctx, item, opts = {}) {
  if (!ctx || typeof ctx.measureText !== 'function') return null;
  const align = normalizeTextAlign(item.align);
  const bgStyle = normalizeTextBgStyle(item.bgStyle);
  const { fs, font } = textItemFont(item, opts);
  const lines = String(item.text ?? '').split('\n');
  ctx.font = font;
  ctx.textBaseline = 'top';
  ctx.textAlign = 'left';
  const metrics = textBoxMetrics(Math.max(0, item.w ?? 0), lines.length * fs * TEXT_LINE_HEIGHT_RATIO, fs, bgStyle);
  const padX = bgStyle === 'badge' ? metrics.padX : 0;
  const boxW = Number.isFinite(item.w) && item.w > 0 ? item.w : metrics.w;
  let x0 = item.x;
  let x1 = item.x + boxW;
  for (const line of lines) {
    const m = ctx.measureText(line);
    const width = Number(m?.width) || 0;
    // 기울임·꼬리 글리프는 advance 폭 밖으로 나갈 수 있다(왼쪽 정렬 기준 실제 외곽).
    const left = Number.isFinite(m?.actualBoundingBoxLeft) ? Math.max(0, m.actualBoundingBoxLeft) : 0;
    const right = Number.isFinite(m?.actualBoundingBoxRight) ? Math.max(width, m.actualBoundingBoxRight) : width;
    const start = align === 'center' ? item.x + boxW / 2 - width / 2 : align === 'right' ? item.x + boxW - padX - width : item.x + padX;
    x0 = Math.min(x0, start - left);
    x1 = Math.max(x1, start + right);
  }
  return { x0, x1 };
}

/**
 * 실시간 <textarea> 편집 상자가 캔버스 렌더와 동일하게 보이도록 스타일 토큰을 계산한다.
 * @param {{
 *   resolvedColor: string,
 *   fontSizeView: number,
 *   align?: TextAlign,
 *   bgStyle?: TextBgStyle,
 * }} opts
 * @returns {{
 *   textColor: string,
 *   background: string,
 *   borderRadius: number,
 *   padX: number,
 *   padY: number,
 *   textShadow: string,
 *   textAlign: TextAlign,
 *   caretColor: string,
 * }}
 */
export function resolveTextEditorAppearance({ resolvedColor, fontSizeView, align = 'left', bgStyle = 'none' }) {
  const normAlign = normalizeTextAlign(align);
  const normBg = normalizeTextBgStyle(bgStyle);
  const fs = Number.isFinite(fontSizeView) && fontSizeView > 0 ? fontSizeView : 24;
  const resolved = resolvedColor || '#E5484D';

  if (normBg === 'badge') {
    const m = textBoxMetrics(fs, fs * TEXT_LINE_HEIGHT_RATIO, fs, 'badge');
    const fg = contrastInkForHex(resolved);
    return {
      textColor: fg,
      background: resolved,
      borderRadius: m.radius,
      padX: m.padX,
      padY: m.padY,
      textShadow: 'none',
      textAlign: normAlign,
      caretColor: fg,
    };
  }

  if (normBg === 'outline') {
    const halo = contrastInkForHex(resolved);
    const c = halo === '#FFFFFF' ? 'rgba(255, 255, 255, 0.94)' : 'rgba(18, 18, 22, 0.9)';
    const d = Math.max(1.2, Math.round(fs * 0.065 * 10) / 10);
    const diag = Math.round(d * 0.72 * 10) / 10;
    const textShadow = [
      `${d}px 0 0 ${c}`,
      `${-d}px 0 0 ${c}`,
      `0 ${d}px 0 ${c}`,
      `0 ${-d}px 0 ${c}`,
      `${diag}px ${diag}px 0 ${c}`,
      `${-diag}px ${diag}px 0 ${c}`,
      `${diag}px ${-diag}px 0 ${c}`,
      `${-diag}px ${-diag}px 0 ${c}`,
    ].join(', ');
    return {
      textColor: resolved,
      background: 'transparent',
      borderRadius: 4,
      padX: 0,
      padY: 0,
      textShadow,
      textAlign: normAlign,
      caretColor: resolved,
    };
  }

  return {
    textColor: resolved,
    background: 'transparent',
    borderRadius: 4,
    padX: 0,
    padY: 0,
    textShadow: 'none',
    textAlign: normAlign,
    caretColor: resolved,
  };
}

/**
 * 플로팅 텍스트 액션 바 위치 계산 — 대상 글상자 바로 위 중앙에 붙이고,
 * 상단 여백이 부족하거나 avoidRects와 겹치면 아래로 자동 반전하며, 뷰포트 가장자리 안으로 가둔다.
 * @param {{ x: number, y: number, w: number, h: number }} boxView  뷰포트 기준 CSS px
 * @param {{ w: number, h: number }} barSize
 * @param {{ w: number, h: number }} viewport
 * @param {{
 *   gap?: number,
 *   edge?: number,
 *   bottomReserve?: number,
 *   topReserve?: number,
 *   avoidRects?: ReadonlyArray<import('../models/popoverPlacement.js').RectLike | null | undefined>,
 * }} [opts]
 * @returns {{ x: number, y: number, side: 'above' | 'below' }}
 */
export function placeTextActionBar(boxView, barSize, viewport, opts = {}) {
  const gap = opts.gap ?? 10;
  const edge = opts.edge ?? 8;
  const topReserve = opts.topReserve ?? edge;
  const bottomReserve = opts.bottomReserve ?? edge;
  const vw = Math.max(barSize.w + edge * 2, viewport.w || 800);
  const vh = Math.max(barSize.h + edge * 2, viewport.h || 600);
  const obstacles = Array.isArray(opts.avoidRects)
    ? opts.avoidRects.map((r) => normalizeRect(r)).filter((r) => r !== null)
    : [];

  const overlapsAny = (/** @type {number} */ cx, /** @type {number} */ cy) => {
    for (const r of obstacles) {
      if (cx < r.right && cx + barSize.w > r.left && cy < r.bottom && cy + barSize.h > r.top) {
        return true;
      }
    }
    return false;
  };

  const idealX = boxView.x + boxView.w / 2 - barSize.w / 2;
  const x = Math.round(clamp(idealX, edge, Math.max(edge, vw - barSize.w - edge)));

  const aboveY = Math.round(boxView.y - barSize.h - gap);
  const belowY = Math.round(boxView.y + boxView.h + gap);
  const maxBelowY = Math.max(topReserve, vh - barSize.h - bottomReserve);

  if (aboveY >= topReserve && !overlapsAny(x, aboveY)) {
    return { x, y: aboveY, side: 'above' };
  }
  if (belowY <= maxBelowY && !overlapsAny(x, belowY)) {
    return { x, y: belowY, side: 'below' };
  }

  if (obstacles.length > 0) {
    /** @type {Array<{ y: number, side: 'above' | 'below', dist: number }>} */
    const candidates = [];
    const pushCandidate = (/** @type {number} */ cy, /** @type {'above' | 'below'} */ side) => {
      const y = Math.round(clamp(cy, topReserve, maxBelowY));
      if (!overlapsAny(x, y)) {
        const targetY = side === 'above' ? aboveY : belowY;
        candidates.push({ y, side, dist: Math.abs(y - targetY) });
      }
    };
    if (aboveY >= topReserve) pushCandidate(aboveY, 'above');
    if (belowY <= maxBelowY) pushCandidate(belowY, 'below');
    for (const r of obstacles) {
      pushCandidate(r.top - barSize.h - gap, 'above');
      pushCandidate(r.bottom + gap, 'below');
    }
    if (candidates.length > 0) {
      candidates.sort((a, b) => a.dist - b.dist);
      return { x, y: candidates[0].y, side: candidates[0].side };
    }
  }

  // 둘 다 빡빡하면 여유가 더 넓은 쪽으로 클램프
  const clampedAbove = clamp(aboveY, topReserve, maxBelowY);
  const clampedBelow = clamp(belowY, topReserve, maxBelowY);
  const spaceAbove = boxView.y - topReserve;
  const spaceBelow = vh - bottomReserve - (boxView.y + boxView.h);
  if (spaceBelow >= spaceAbove) {
    return { x, y: Math.round(clampedBelow), side: 'below' };
  }
  return { x, y: Math.round(clampedAbove), side: 'above' };
}
