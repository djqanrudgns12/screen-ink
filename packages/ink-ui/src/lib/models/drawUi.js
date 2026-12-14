// 판서·칠판 화면 UI(4.8) 순수 모델 — 펜 색 고리 커서 · 확대 MiniMap 정규화 · 설정 칠판 미리 보기 · 판서 캔버스 준비 판정.
// 섬 쪽 모델(6/8색 펼침 · 40% 물러남 · 커서 회피)은 drawIslandUi.js에 있고, 기존 호출자를 위해 여기서 그대로 다시 내보낸다. DOM 의존 0.

import { BOARD_COLORS, MARKER_OPACITY, resolveInkColor } from '../ink/inkPalette.js';
import { BOARD_TEMPLATES, getBoardTemplate, isLightBoard, normalizeBoardTemplateId } from '../ink/boardTemplates.js';
import { clamp, visibleDocFraction } from '../ink/coords.js';
import { translate } from '../i18n/core.js';

export {
  BOARD_EXTRA_SWATCHES,
  BOARD_PEN_SWATCHES,
  DRAW_IDLE_DIM_MS,
  DRAW_IDLE_OPACITY,
  DRAW_ISLAND_MAX_WIDTH_PX,
  DRAW_ISLAND_SINGLE_HEIGHT_PX,
  DRAW_ISLAND_TOP_INSET_PX,
  DRAW_ISLAND_TWO_LINE_HEIGHT_PX,
  DRAW_PALETTE_EXPAND_MS,
  DRAW_PEN_SWATCHES,
  estimateDrawIslandHeight,
  estimateTopIslandRect,
  formatBoardIslandMeta,
  getDrawPaletteSwatches,
  isDrawIslandVariant,
  ISLAND_AVOID_MARGIN_PX,
  isPointerLeavingViewport,
  recordDrawModeUse,
  resolveDrawIdleDim,
  resolveDrawIslandAvoid,
  shouldAvoidIsland,
  shouldClearAvoidOnOverlayLeave,
  shouldClearLocalAvoidOnIslandEvent,
  shouldExpandDrawPalette,
} from './drawIslandUi.js';

/** 판서 확대 MiniMap 오른쪽·아래 여백(CSS px). */
export const DRAW_MINIMAP_MARGIN_PX = 20;

/** 위치 지도(sm 96×60 · md 112×70) 치수와 라벨 배치 기준. */
const MINIMAP_DIMS = Object.freeze({
  sm: Object.freeze({ w: 96, h: 60 }),
  md: Object.freeze({ w: 112, h: 70 }),
});
const MINIMAP_LABEL_BOX = Object.freeze({ w: 46, h: 9, insetX: 7, insetY: 4 });
const MINIMAP_VIEW_STROKE_PX = 1.5;
const MINIMAP_LABEL_GAP_PX = 2;

const EPS = 1e-6;

/**
 * 칠판 배경·쪽 번호로 표준 섬 문구("칠판 · 흰색" + "1 / 1")를 만든다.
 * @param {{ background?: 'frame' | 'white' | 'black', pageIndex?: number, pageCount?: number, lang?: string }} opts
 */
export function formatBoardIslandText({ background = 'white-dot', pageIndex = 0, pageCount = 1, lang = 'ko' } = {}) {
  const tpl = getBoardTemplate(background) ?? getBoardTemplate('white-dot');
  const translated = tpl ? translate(lang, tpl.shortLabelI18nKey) : '';
  const bgLabel =
    translated && tpl && translated !== tpl.shortLabelI18nKey
      ? translated
      : translate(lang, tpl?.tone === 'dark' ? 'island.draw.board.black' : 'island.draw.board.white');
  const total = Math.max(1, Math.floor(Number(pageCount) || 1));
  const current = clamp(Math.floor(Number(pageIndex) || 0) + 1, 1, total);
  const text = translate(lang, 'island.draw.boardTitle', { bg: bgLabel });
  const value = `${current} / ${total}`;
  return { text, value, combined: `${text} · ${value}` };
}

/**
 * DrawCanvas 펜 색 고리 커서 규격(화면 CSS px, 04 S12).
 * 펜 = 색 고리 + 굵기 점, 형광펜 = 색 고리 + 반투명 점(0.38), 지우개 = 점선 고리(점 없음), 그 밖 = null.
 * @param {{
 *   tool: string,
 *   color?: string,
 *   widthPx?: number,
 *   background?: 'frame' | 'white' | 'black',
 *   eraserCss?: number,
 * }} opts
 * @returns {{ kind: 'pen' | 'marker' | 'eraser', diameter: number, dot: number, color: string, dotOpacity: number, dashed: boolean } | null}
 */
export function computeCursorRing({
  tool,
  color = 'R',
  widthPx = 4,
  background = 'frame',
  eraserCss = 16,
  minimalSafeOnly = false,
} = /** @type {any} */ ({})) {
  const w = clamp(Number.isFinite(widthPx) ? widthPx : 4, 1, 30);
  if (tool === 'eraser') {
    const d = Math.max(16, Math.round(Number.isFinite(eraserCss) ? eraserCss : 16));
    return {
      kind: 'eraser',
      diameter: d,
      dot: 0,
      color: isLightBoard(background) ? '#1A1A1A' : '#FFFFFF',
      dotOpacity: 0,
      dashed: false,
    };
  }
  if (tool === 'pen') {
    const dot = Math.max(2, Math.round(w));
    return {
      kind: 'pen',
      diameter: Math.max(18, dot + 12),
      dot,
      color: resolveInkColor(color, background, { tool: 'pen', minimalSafeOnly }),
      dotOpacity: 1,
      dashed: false,
    };
  }
  if (tool === 'marker') {
    const dot = Math.max(4, Math.round(w));
    return {
      kind: 'marker',
      diameter: Math.max(20, dot + 12),
      dot,
      color: resolveInkColor(color, background, { tool: 'marker', minimalSafeOnly }),
      dotOpacity: MARKER_OPACITY,
      dashed: false,
    };
  }
  return null;
}

const RING_CURSOR_MAX_BOX = 128;
const RING_CURSOR_CACHE_LIMIT = 32;
/** @type {Map<string, { css: string, dom: boolean }>} */
const RING_CURSOR_CACHE = new Map();

/**
 * HEX 문자열의 상대 휘도(0..1)를 계산해 외곽 대비 헤일로 색을 고른다.
 * @param {string} raw
 */
function normalizeCursorHex(raw) {
  if (typeof raw !== 'string') return '#FFFFFF';
  const s = raw.trim();
  if (/^#[0-9a-fA-F]{6}$/.test(s)) return s.toUpperCase();
  if (/^#[0-9a-fA-F]{3}$/.test(s)) {
    const [, r, g, b] = s;
    return `#${r}${r}${g}${g}${b}${b}`.toUpperCase();
  }
  return '#FFFFFF';
}

/** @param {string} hex */
function hexLuminance(hex) {
  const r = Number.parseInt(hex.slice(1, 3), 16) / 255;
  const g = Number.parseInt(hex.slice(3, 5), 16) / 255;
  const b = Number.parseInt(hex.slice(5, 7), 16) / 255;
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
}

/** @param {string} svg */
function svgCursorUrl(svg, hx, hy) {
  return `url("data:image/svg+xml,${encodeURIComponent(svg)}") ${hx} ${hy}, crosshair`;
}

/**
 * 펜·형광펜·지우개 링 규격으로 `cursor: none` 없는 0-지연 OS 하드웨어 SVG 커서(≤128px)를 생성·메모이제이션한다.
 * `box > 128px`(초대형 지우개)일 때만 `dom: true`로 전환하며, 이 경우에도 소형 십자/점 하드웨어 커서를 유지한다.
 * @param {{ kind?: string, diameter: number, dot?: number, color?: string, dotOpacity?: number } | null | undefined} ring
 * @returns {{ css: string, dom: boolean } | null}
 */
export function ringCursor(ring) {
  if (!ring || !Number.isFinite(ring.diameter) || ring.diameter <= 0) return null;
  const kind = ring.kind === 'eraser' ? 'eraser' : ring.kind === 'marker' ? 'marker' : 'pen';
  const diameter = Math.max(12, Math.round(ring.diameter));
  const box = Math.max(16, Math.ceil(diameter + 8));
  const color = normalizeCursorHex(ring.color);
  const dot = Number.isFinite(ring.dot) ? Math.max(0, Math.round(/** @type {number} */ (ring.dot))) : 0;
  const dotOpacity = Number.isFinite(ring.dotOpacity) ? clamp(/** @type {number} */ (ring.dotOpacity), 0, 1) : 1;
  const key = `${kind}|${box}|${color}|${dot}|${dotOpacity}`;
  const cached = RING_CURSOR_CACHE.get(key);
  if (cached) {
    RING_CURSOR_CACHE.delete(key);
    RING_CURSOR_CACHE.set(key, cached);
    return cached;
  }

  const halo = hexLuminance(color) > 0.65 ? '#111111' : '#FFFFFF';
  let result;
  if (box <= RING_CURSOR_MAX_BOX) {
    const c = box / 2;
    const h = Math.floor(c);
    const r = Math.max(4, diameter / 2);
    const tickIn = r + 1.5;
    const tickOut = r + 3.5;
    const parts = [
      `<svg xmlns='http://www.w3.org/2000/svg' width='${box}' height='${box}' viewBox='0 0 ${box} ${box}'>`,
      `<circle cx='${c}' cy='${c}' r='${r}' fill='none' stroke='${halo}' stroke-width='3.2' stroke-opacity='0.9'/>`,
      `<circle cx='${c}' cy='${c}' r='${r}' fill='none' stroke='${color}' stroke-width='1.75'/>`,
    ];
    if (kind === 'eraser') {
      parts.push(
        `<path d='M${c - 3} ${c}H${c + 3}M${c} ${c - 3}V${c + 3}' fill='none' stroke='${halo}' stroke-width='2.6' stroke-linecap='round'/>`,
        `<path d='M${c - 3} ${c}H${c + 3}M${c} ${c - 3}V${c + 3}' fill='none' stroke='${color}' stroke-width='1.3' stroke-linecap='round'/>`,
      );
    } else {
      parts.push(
        `<path d='M${c} ${c - tickOut}V${c - tickIn}M${c} ${c + tickIn}V${c + tickOut}M${c - tickOut} ${c}H${c - tickIn}M${c + tickIn} ${c}H${c + tickOut}' fill='none' stroke='${halo}' stroke-width='2.4' stroke-linecap='round'/>`,
        `<path d='M${c} ${c - tickOut}V${c - tickIn}M${c} ${c + tickIn}V${c + tickOut}M${c - tickOut} ${c}H${c - tickIn}M${c + tickIn} ${c}H${c + tickOut}' fill='none' stroke='${color}' stroke-width='1.2' stroke-linecap='round'/>`,
      );
      if (dot > 0) {
        const dr = Math.max(1, dot / 2);
        parts.push(`<circle cx='${c}' cy='${c}' r='${dr}' fill='${color}' fill-opacity='${dotOpacity}'/>`);
      }
    }
    parts.push('</svg>');
    result = { css: svgCursorUrl(parts.join(''), h, h), dom: false };
  } else {
    const svg = `<svg xmlns='http://www.w3.org/2000/svg' width='16' height='16' viewBox='0 0 16 16'><path d='M4 8H12M8 4V12' fill='none' stroke='${halo}' stroke-width='2.8' stroke-linecap='round'/><path d='M4 8H12M8 4V12' fill='none' stroke='${color}' stroke-width='1.4' stroke-linecap='round'/></svg>`;
    result = { css: svgCursorUrl(svg, 8, 8), dom: true };
  }

  if (RING_CURSOR_CACHE.size >= RING_CURSOR_CACHE_LIMIT) {
    const oldest = RING_CURSOR_CACHE.keys().next().value;
    if (oldest !== undefined) RING_CURSOR_CACHE.delete(oldest);
  }
  RING_CURSOR_CACHE.set(key, result);
  return result;
}

/**
 * DrawSession의 진입 순간 커서(가상 화면 물리 px) → 오버레이 로컬 CSS 좌표.
 * @param {{ cursor?: { x: number, y: number }, monitor?: { bounds: { x: number, y: number, w: number, h: number }, scale: number } } | null | undefined} session
 */
export function sessionCursorToCss(session) {
  const c = session?.cursor;
  const m = session?.monitor;
  if (!c || !m?.bounds) return null;
  if (!Number.isFinite(c.x) || !Number.isFinite(c.y)) return null;
  const scale = Number.isFinite(m.scale) && m.scale > 0 ? m.scale : 1;
  const x = (c.x - m.bounds.x) / scale;
  const y = (c.y - m.bounds.y) / scale;
  const maxW = m.bounds.w / scale;
  const maxH = m.bounds.h / scale;
  if (x < 0 || y < 0 || x > maxW || y > maxH) return null;
  return { x, y };
}

/**
 * MiniMap 보이는 영역 사각형(0..1)을 테두리 밖으로 삐져나가지 않게 정규화한다.
 * @param {{ x?: number, y?: number, w?: number, h?: number } | null | undefined} rect
 * @returns {{ x: number, y: number, w: number, h: number }}
 */
export function normalizeMinimapViewport(rect) {
  const rawW = Number.isFinite(rect?.w) ? /** @type {number} */ (rect.w) : 1;
  const rawH = Number.isFinite(rect?.h) ? /** @type {number} */ (rect.h) : 1;
  const w = clamp(rawW, 0, 1);
  const h = clamp(rawH, 0, 1);
  const rawX = Number.isFinite(rect?.x) ? /** @type {number} */ (rect.x) : 0;
  const rawY = Number.isFinite(rect?.y) ? /** @type {number} */ (rect.y) : 0;
  const x = clamp(rawX, 0, Math.max(0, 1 - w));
  const y = clamp(rawY, 0, Math.max(0, 1 - h));
  return { x, y, w, h };
}

/**
 * 두 사각형의 겹침 면적을 구한다.
 * @param {{ left: number, top: number, right: number, bottom: number }} a
 * @param {{ left: number, top: number, right: number, bottom: number }} b
 */
function rectOverlapArea(a, b) {
  const iw = Math.max(0, Math.min(a.right, b.right) - Math.max(a.left, b.left));
  const ih = Math.max(0, Math.min(a.bottom, b.bottom) - Math.max(a.top, b.top));
  return iw * ih;
}

/**
 * 위치 지도 라벨(`모니터 1` 등)이 주황 뷰포트 테두리와 닿지 않도록 빈 귀퉁이를 고른다.
 * 기본은 왼쪽 아래(`bottom-left`)를 유지하고, 뷰포트가 그 영역(+여유 간격)을 침범하면
 * 겹치지 않거나 겹침이 가장 적은 귀퉁이로 옮긴다.
 * @param {{ x?: number, y?: number, w?: number, h?: number } | null | undefined} viewport
 * @param {{ size?: 'sm' | 'md', hasZoomText?: boolean }} [opts]
 * @returns {'bottom-left' | 'top-left' | 'bottom-right' | 'top-right'}
 */
export function chooseMinimapLabelCorner(viewport, { size = 'md', hasZoomText = false } = {}) {
  const dim = size === 'sm' ? MINIMAP_DIMS.sm : MINIMAP_DIMS.md;
  const norm = normalizeMinimapViewport(viewport);
  const pad = MINIMAP_VIEW_STROKE_PX + MINIMAP_LABEL_GAP_PX;
  const viewGuard = {
    left: norm.x * dim.w - pad,
    top: norm.y * dim.h - pad,
    right: (norm.x + norm.w) * dim.w + pad,
    bottom: (norm.y + norm.h) * dim.h + pad,
  };

  const { w: lw, h: lh, insetX, insetY } = MINIMAP_LABEL_BOX;
  /** @type {Record<'bottom-left' | 'top-left' | 'bottom-right' | 'top-right', { left: number, top: number, right: number, bottom: number }>} */
  const boxes = {
    'bottom-left': { left: insetX, top: dim.h - insetY - lh, right: insetX + lw, bottom: dim.h - insetY },
    'top-left': { left: insetX, top: insetY, right: insetX + lw, bottom: insetY + lh },
    'bottom-right': {
      left: dim.w - insetX - lw,
      top: dim.h - insetY - lh,
      right: dim.w - insetX,
      bottom: dim.h - insetY,
    },
    'top-right': { left: dim.w - insetX - lw, top: insetY, right: dim.w - insetX, bottom: insetY + lh },
  };
  /** @type {Array<'bottom-left' | 'top-left' | 'bottom-right' | 'top-right'>} */
  const order = hasZoomText
    ? ['bottom-left', 'top-left', 'top-right']
    : ['bottom-left', 'top-left', 'bottom-right', 'top-right'];

  let bestCorner = order[0];
  let bestArea = Infinity;
  for (const corner of order) {
    const area = rectOverlapArea(viewGuard, boxes[corner]);
    if (area <= 0) return corner;
    if (area < bestArea) {
      bestArea = area;
      bestCorner = corner;
    }
  }
  return bestCorner;
}

/**
 * 판서 확대(view.s > 1) 중 MiniMap 표시 상태와 정규화 영역(R-ZOOM-6).
 * @param {import('../ink/coords.js').ViewTransform} view
 * @param {import('../ink/coords.js').Size} viewport
 * @param {import('../ink/coords.js').Size} docSize
 */
export function drawMinimapState(view, viewport, docSize) {
  const s = Number.isFinite(view?.s) ? view.s : 1;
  const visible = s > 1 + EPS;
  if (!visible || !(docSize?.w > 0) || !(docSize?.h > 0) || !(viewport?.w > 0) || !(viewport?.h > 0)) {
    return { visible: false, viewport: { x: 0, y: 0, w: 1, h: 1 } };
  }
  return {
    visible: true,
    viewport: normalizeMinimapViewport(visibleDocFraction(view, viewport, docSize)),
  };
}

/**
 * 설정 화면(DrawZoomPage)의 흰/검은 칠판 작은 미리 보기 데이터.
 * 고른 펜 색·굵기를 그대로 비추고, 검은 칠판의 검정 펜(K)은 흰색 자동 치환을 반영한다.
 * @param {{ penColor?: string, penWidth?: number, lang?: string }} [opts]
 */
export function buildBoardPreviewSamples({ penColor = 'R', penWidth = 4, lang = 'ko', autoInkColor = false } = {}) {
  const w = clamp(Number.isFinite(penWidth) ? penWidth : 4, 1, 30);
  const strokeWidth = Math.round(clamp(w * 0.45 + 0.8, 1.5, 6.5) * 10) / 10;
  return [
    {
      id: /** @type {'white'} */ ('white'),
      key: 'W',
      label: translate(lang, 'page.draw.boardWhite'),
      bg: BOARD_COLORS.white,
      strokeColor: resolveInkColor(autoInkColor ? 'K' : penColor, 'white', { tool: 'pen' }),
      strokeWidth,
      substituted: false,
    },
    {
      id: /** @type {'black'} */ ('black'),
      key: 'K',
      label: translate(lang, 'page.draw.boardBlack'),
      bg: BOARD_COLORS.black,
      strokeColor: resolveInkColor(autoInkColor ? 'W' : penColor, 'black', { tool: 'pen' }),
      strokeWidth,
      substituted: penColor === 'K' || autoInkColor,
    },
  ];
}

/**
 * 10종 칠판 템플릿의 설정·피커 미리보기 메타데이터(현재 펜 색/자동색 반영).
 * @param {{ penColor?: string, penWidth?: number, lang?: string, autoInkColor?: boolean }} [opts]
 */
export function buildAllBoardPreviewSamples({ penColor = 'R', penWidth = 4, lang = 'ko', autoInkColor = true } = {}) {
  const w = clamp(Number.isFinite(penWidth) ? penWidth : 4, 1, 30);
  const strokeWidth = Math.round(clamp(w * 0.45 + 0.8, 1.5, 6.5) * 10) / 10;
  return BOARD_TEMPLATES.map((tpl) => {
    const code = autoInkColor ? tpl.recommendedColor : penColor;
    const strokeColor = resolveInkColor(code, tpl.id, { tool: 'pen' });
    const markerColor = resolveInkColor(tpl.recommendedMarkerColor, tpl.id, { tool: 'marker' });
    const labelRaw = translate(lang, tpl.labelI18nKey);
    return {
      id: tpl.id,
      tone: tpl.tone,
      group: tpl.group,
      key: tpl.tone === 'light' ? 'W' : 'K',
      label: labelRaw && labelRaw !== tpl.labelI18nKey ? labelRaw : tpl.id,
      bg: tpl.fallbackHex,
      strokeColor,
      markerColor,
      markerAlpha: tpl.markerAlpha,
      strokeWidth,
      substituted: !autoInkColor && ((tpl.tone === 'dark' && penColor === 'K') || (tpl.tone === 'light' && penColor === 'W')),
    };
  });
}

/**
 * 프레임 주소가 네이티브 커스텀 프로토콜(`http://ink.localhost/…`, `ink://localhost/…`)인지 판정한다.
 * @param {string | null | undefined} frameUrl
 */
export function isNativeDrawFrameUrl(frameUrl) {
  if (typeof frameUrl !== 'string' || !frameUrl) return false;
  return /^https?:\/\/ink\.localhost(?:\/|$)|^ink:\/\//.test(frameUrl);
}

/**
 * 일반 1× 화면 판서 및 네이티브 확대 연동(`zoomLinked`) 판서에서 정지 배경 덮개가 이미 화면을 덮고 있어
 * 배경 이미지가 웹뷰에 도착하기 전에도 투명 오버레이 위에서 즉시 판서를 시작할 수 있는지 판정한다.
 * @param {{ board?: boolean, zoomLinked?: boolean, restoreOnOpen?: boolean, resumeOnOpen?: boolean, monitor?: { frameUrl?: string } | null, initialView?: { s?: number, tx?: number, ty?: number } | null } | null | undefined} session
 */
export function hasNativeDrawCover(session) {
  if (!session || session.board || session.restoreOnOpen || session.resumeOnOpen) return false;
  const rawUrl = session.monitor?.frameUrl;
  if (typeof rawUrl === 'string' && rawUrl.length > 0) {
    const hasTauriRuntime =
      typeof globalThis !== 'undefined' && Boolean(/** @type {any} */ (globalThis).window?.__TAURI_INTERNALS__);
    if (!isNativeDrawFrameUrl(rawUrl) && !hasTauriRuntime) return false;
  }
  if (session.zoomLinked) return true;
  const v = session.initialView;
  if (!v) return true;
  const s = Number.isFinite(v.s) ? /** @type {number} */ (v.s) : 1;
  const tx = Number.isFinite(v.tx) ? /** @type {number} */ (v.tx) : 0;
  const ty = Number.isFinite(v.ty) ? /** @type {number} */ (v.ty) : 0;
  return Math.abs(s - 1) < 1e-4 && Math.abs(tx) < 1e-3 && Math.abs(ty) < 1e-3;
}

/**
 * 판서/칠판 오버레이 캔버스 노출 준비 여부.
 * Alt+Shift+1 복원 시작(`restorePending`) 중에는 배경 이미지가 로드되었더라도 복원이 끝날 때까지 숨김 유지.
 * 일반 1× 화면 판서(`nativeCoverReady`)에서는 네이티브 정지 덮개가 이미 1× 화면을 보여 주므로 즉시 노출·입력을 허용한다.
 * @param {{ frameUrl?: string, bgFailed?: boolean, hasBgImage?: boolean, restorePending?: boolean, nativeCoverReady?: boolean }} [opts]
 */
export function isDrawCanvasReady({
  frameUrl = '',
  bgFailed = false,
  hasBgImage = false,
  restorePending = false,
  nativeCoverReady = false,
} = {}) {
  return Boolean((!frameUrl || bgFailed || hasBgImage || nativeCoverReady) && !restorePending);
}

/**
 * DrawCanvas가 첫 페인트 완료(`onFirstPaint`)를 보고해도 되는지 판정한다.
 * 복원 대기 중에는 첫 프레임을 보고하지 않아 빈 화면 노출을 막고,
 * 배경 디코드 실패(`bgFailed`) 시에는 동결 배경 데드락을 막기 위해 즉시 통지를 허용한다.
 * @param {{ firstPainted?: boolean, readyToPaint?: boolean, background?: string, hasImage?: boolean, bgFailed?: boolean }} [opts]
 */
export function shouldEmitDrawFirstPaint({
  firstPainted = false,
  readyToPaint = true,
  background = 'frame',
  hasImage = false,
  bgFailed = false,
} = {}) {
  return Boolean(!firstPainted && readyToPaint && (background !== 'frame' || hasImage || bgFailed));
}
