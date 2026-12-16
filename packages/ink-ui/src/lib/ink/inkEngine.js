// 판서 엔진(A §2.2·§2.3·§2.6·§3, R-DRAW-0~10, R-BOARD-1·2) — 순수 JS 상태 기계. DOM·Canvas·Tauri 의존 0.
// 문서(InkDocument v1) 변경은 applyCommand / invertCommand 리듀서로만 일어난다(05 §6). 실행 취소 200단계.
// 입력은 DOM 사건을 흉내 낸 평범한 객체(화면 CSS 좌표 + 시각 ms)로 받고, 바깥에 알릴 일은 InkEffect 배열로 돌려준다.

import {
  IDENTITY_VIEW,
  centerOn,
  clamp,
  clampView,
  docSizeOf,
  edgePushDelta,
  nextZoomStep,
  panBy,
  sameView,
  screenWidthToDoc,
  viewToDoc,
  zoomAt,
  DEFAULT_START_ZOOM,
} from './coords.js';
import { createPointSmoother } from './oneEuro.js';
import { pathLength, simplifyStroke, SHORT_STROKE_LEN } from './rdp.js';
import { fitShape, pointsBounds, shapeFromDrag, HOLD_MIN_PATH, HOLD_MOVE_PX, HOLD_MS } from './shapeFit.js';
import {
  SPATIAL_GRID_THRESHOLD,
  createSpatialGrid,
  hitHandle,
  hitItemBySegment,
  inflateRect,
  itemBBox,
  itemsInRect,
  pointInRect,
  rectFromPoints,
  topItemAt,
  topTextItemAt,
  unionRect,
  withBBox,
} from './hitTest.js';
import {
  TEXT_MAX_FONT_SIZE,
  TEXT_MIN_FONT_SIZE,
  normalizeTextAlign,
  normalizeTextBgStyle,
  textBoxMetrics,
} from './textStyle.js';
import { formatStampText, CHECK_STAMP_SYMBOLS } from './elementParametric.js';
import {
  DRAW_COLOR_KEYS,
  DRAW_SHAPE_KEYS,
  DRAW_TOOL_KEYS,
  LATER_DRAW_KEYS,
  buildDrawKeymap,
  createImeGuard,
  defaultDrawCombo,
  matchBoardPageKey,
  matchDrawKey,
  normalizeCombo,
} from './drawKeys.js';
import { advanceScale, createWheelReader, viewportScaleSnap, wheelTargetScale } from './zoomMotion.js';

import { INK_COLORS, INK_COLOR_CODES, MARKER_OPACITY } from './inkPalette.js';
import { translate } from '../i18n/core.js';
import {
  DEFAULT_BOARD_ID,
  DEFAULT_DARK_BOARD_ID,
  DEFAULT_LIGHT_BOARD_ID,
  cycleBoardByTone,
  isBoardBackground,
  isKnownBackground,
  isLightBoard,
  normalizeBackgroundId,
} from './boardTemplates.js';
import { pickSmartInkColor, resolveBoardInkColor } from './boardContrast.js';

/**
 * @typedef {'R' | 'Y' | 'G' | 'O' | 'B' | 'L' | 'W' | 'K' | 'NV' | 'PU' | 'PK' | 'TL' | 'BR' | 'GR' | 'LY' | 'SB' | (string & {})} InkColor
 * @typedef {import('./boardTemplates.js').InkBackground} InkBackground
 * @typedef {'pen' | 'marker' | 'text' | 'select' | 'eraser' | 'pan'} InkTool
 * @typedef {'draw' | 'board' | 'capture'} InkMode
 * @typedef {{ x: number, y: number, w: number, h: number }} Rect
 * @typedef {import('./coords.js').ViewTransform} ViewTransform
 * @typedef {import('./coords.js').Size} Size
 * @typedef {{ x: number, y: number, p: number, t: number }} StrokePoint  t = 획 시작부터 ms
 *
 * @typedef {Object} StrokeItem
 * @property {string} id
 * @property {'stroke'} kind
 * @property {'pen' | 'marker'} tool
 * @property {InkColor} color
 * @property {number} width   문서 px(획을 만든 순간 화면 굵기 / 배율)
 * @property {number} opacity pen = 1, marker = 0.38
 * @property {boolean} dashed
 * @property {StrokePoint[]} points
 * @property {Rect} [bbox]
 *
 * @typedef {Object} ShapeItem
 * @property {string} id
 * @property {'shape'} kind
 * @property {'line' | 'rect' | 'ellipse' | 'arrow'} shape
 * @property {InkColor} color
 * @property {number} width
 * @property {number} opacity
 * @property {boolean} dashed
 * @property {number} x1
 * @property {number} y1
 * @property {number} x2
 * @property {number} y2
 * @property {number} [headLen]
 * @property {Rect} [bbox]
 *
 * @typedef {Object} TextItem
 * @property {string} id
 * @property {'text'} kind
 * @property {InkColor} color
 * @property {string} fontFamily
 * @property {number} [fontWeight]
 * @property {number} fontSize  문서 px(= 화면 굵기 × 6 / 배율)
 * @property {number} x
 * @property {number} y
 * @property {number} w
 * @property {number} h
 * @property {string} text
 * @property {'left' | 'center' | 'right'} [align]
 * @property {'none' | 'outline' | 'badge'} [bgStyle]
 * @property {Rect} [bbox]
 *
 * @typedef {Object} MosaicItem  묶음 B(캡처 주석) 전용 — 타입만 예약
 * @property {string} id
 * @property {'mosaic'} kind
 * @property {number} x
 * @property {number} y
 * @property {number} w
 * @property {number} h
 * @property {number} blockSize
 * @property {Rect} [bbox]
 *
 * @typedef {Object} ElementItem
 * @property {string} id
 * @property {'element'} kind
 * @property {string} elementId
 * @property {'svg' | 'webp' | 'parametric'} assetKind
 * @property {string} [assetRef]
 * @property {Record<string, any>} [params]
 * @property {number} x
 * @property {number} y
 * @property {number} w
 * @property {number} h
 * @property {number} aspectRatio
 * @property {boolean} recolorable
 * @property {InkColor} [color]
 * @property {boolean} [requiresAttribution]
 * @property {string} [attributionText]
 * @property {number} opacity
 * @property {Rect} [bbox]
 *
 * @typedef {StrokeItem | ShapeItem | TextItem | MosaicItem | ElementItem} Item
 * @typedef {{ id: string, background: InkBackground, items: Item[] }} BoardPage
 *
 * @typedef {Object} InkDocument  스키마 v1(A §2.2) — Rust keptInk와 같은 JSON
 * @property {1} schemaVersion
 * @property {string} id
 * @property {InkMode} mode
 * @property {number} monitorId
 * @property {string} layoutFingerprint
 * @property {Size} docSize
 * @property {Size} physSize
 * @property {number} scale
 * @property {number | null} frameId
 * @property {InkBackground} background   기본 바탕(판서 = frame, 칠판 = white) — 새 장·W/K 되돌림 기준
 * @property {BoardPage[]} pages
 * @property {number} activePage
 * @property {ViewTransform} view
 *
 * @typedef {{ type: 'add', page: number, item: Item, index?: number }
 *   | { type: 'remove', page: number, entries: Array<{ index: number, item: Item }> }
 *   | { type: 'move', page: number, ids: string[], dx: number, dy: number }
 *   | { type: 'resize', page: number, id: string, before: Rect, after: Rect, fontBefore?: number, fontAfter?: number }
 *   | { type: 'setAttr', page: number, ids: string[], patch: Record<string, any>, prev: Record<string, Record<string, any>>, next?: Record<string, Record<string, any>> }
 *   | { type: 'correct', page: number, before: Item, after: Item }
 *   | { type: 'clear', page: number, items: Item[] }
 *   | { type: 'setBg', page: number, before: InkBackground, after: InkBackground }
 *   | { type: 'addPage', index: number, page: BoardPage }
 *   | { type: 'replaceDoc', before: { pages: BoardPage[], activePage: number }, after: { pages: BoardPage[], activePage: number } }} InkCommand
 *   replaceDoc = 보관 판서 복원(Ctrl+Shift+R) — 장 전체를 바꾸고, Ctrl+Z 1번이면 복원 전 장으로.
 *   setAttr.next = 항목마다 다른 값(고른 획들의 굵기 ±1 등). 없으면 patch를 모두에.
 *
 * @typedef {{ type: 'exit', reason: 'esc' | 'rightClick' }
 *   | { type: 'returnToZoom', view: ViewTransform }
 *   | { type: 'copy' }
 *   | { type: 'save' }
 *   | { type: 'saveAs' }
 *   | { type: 'restore' }
 *   | { type: 'help', open: boolean }
 *   | { type: 'centerCursor' }
 *   | { type: 'notice', text: string, action?: 'undo' }
 *   | { type: 'suggest', text: string, shape: 'line' | 'circle' | 'ellipse' | 'rect' | 'arrow' }
 *   | { type: 'suggestEnd', accepted: boolean }
 *   | { type: 'toggleBoardPicker' }
 *   | { type: 'toggleElements' }
 *   | { type: 'boardChanged', templateId: import('./boardTemplates.js').BoardTemplateId }} InkEffect
 *   suggest = 0.5초 멈춤 도형 제안(draw.shapeApply 'suggest') — 섬에 "원으로 바꿀까요? · Enter", 섬 클릭 = acceptSuggestion()
 *   suggestEnd = 제안이 끝남(수락 또는 버림) — 섬 제안을 걷는다
 *
 * @typedef {Object} PointerSample  화면 CSS 좌표 + 사건 시각(event.timeStamp, ms)
 * @property {number} x
 * @property {number} y
 * @property {number} t
 * @property {number} [button]   0 왼쪽 · 1 가운데 · 2 오른쪽 · 5 펜 지우개
 * @property {number} [buttons]  지금 눌려 있는 버튼 비트마스크
 * @property {number} [pressure]
 * @property {string} [pointerType] 'mouse' | 'pen' | 'touch'
 * @property {boolean} [shiftKey]
 * @property {boolean} [ctrlKey]
 * @property {boolean} [altKey]
 * @property {boolean} [metaKey]
 *
 * @typedef {import('./drawKeys.js').KeyEventLike & { t?: number }} KeyInput
 *
 * @typedef {Object} EngineSettings  state.settings의 판서 키(05 §1)
 * @property {InkColor} [draw.color]
 * @property {number} [draw.width]
 * @property {'off' | 'light' | 'strong'} [draw.smoothing]
 * @property {boolean} [draw.straighten]
 * @property {boolean} [draw.shapeOnHold]
 * @property {'suggest' | 'auto'} [draw.shapeApply]  멈춤 도형: 제안(기본) / 바로 바꾸기
 * @property {number} [draw.startZoom]
 * @property {'step' | 'exit'} [draw.esc]
 * @property {boolean} [draw.rightClickPan]
 */

export const INK_SCHEMA_VERSION = 1;
export const MAX_UNDO = 200;
export const MAX_UNDO_BYTES = 64 * 1024 * 1024;

/** 판서 펜 색(10 §2 · R2-ANN-1)·형광펜 투명도 — 공용 팔레트(inkPalette.js)를 그대로 내보낸다. */
export { INK_COLORS, INK_COLOR_CODES, MARKER_OPACITY };
export const DEFAULT_FONT_FAMILY = 'IBM Plex Sans KR';
/** 글자 크기 = 화면 굵기 × 6 (02 §3.7). */
export const TEXT_SIZE_MUL = 6;
export const TEXT_LINE_HEIGHT = 1.3;
export const MIN_WIDTH_PX = 1;
/** 굵기 상한 — 도구별 범위(R2-ANN-2: 지우개 8~64 px가 가장 넓다)를 덮는다. 판서 설정 `draw.width`(1~30)는 따로 가둔다. */
export const MAX_WIDTH_PX = 64;
/** 판서 설정 `draw.width` 범위(Rust 설정 1~30) — 판서 키 조절·설정 읽기는 이 안에서. */
export const DRAW_SETTING_MAX_PX = 30;
/** 지우개 반경(CSS px) = max(8, 굵기 × 1.5). */
export const ERASER_MIN_PX = 8;
export const ERASER_WIDTH_MUL = 1.5;
/** 고르기 판정 여유·핸들 반경(CSS px). */
export const SELECT_TOLERANCE_PX = 6;
export const HANDLE_RADIUS_PX = 8;
/** 휠 확대/축소 및 손 모드 복귀 직후 가장자리 자동 밀기를 잠시 막는 보호 시간(ms). */
export const EDGE_PUSH_SUPPRESS_MS = 250;
/** 화살표 머리 길이 = 굵기 × 3.5(최소 6). */
export const ARROW_HEAD_MUL = 3.5;
/** 멈춤 도형 제안이 저절로 사라지는 시간(ms). */
export const SUGGEST_TIMEOUT_MS = 4000;
/** 모자이크(묶음 B) 기본 칸 크기(화면 px, Ctrl+휠로 조절 — 사용자 결정). */
export const DEFAULT_MOSAIC_BLOCK = 10;

/** 도형 이름 + 조사(섬 문구). */
const SHAPE_TO = Object.freeze({
  line: '직선으로',
  circle: '원으로',
  ellipse: '타원으로',
  rect: '사각형으로',
  arrow: '화살표로',
});

/** 섬 문구(04 S12·S14, A §2.6). */
export const INK_NOTICES = Object.freeze({
  horizontal: '수평으로 맞췄어요',
  vertical: '수직으로 맞췄어요',
  line: '직선으로 바꿨어요',
  circle: '원으로 바꿨어요',
  ellipse: '타원으로 바꿨어요',
  rect: '사각형으로 바꿨어요',
  arrow: '화살표로 바꿨어요',
  cleared: '그린 내용을 모두 지웠어요',
  restored: '이전 그리기를 불러왔어요',
  rescaled: '배율이 바뀌어 크기를 맞췄어요',
  differentMonitor: '다른 모니터라 불러올 수 없어요',
});

const EPS = 1e-9;
/** 같은 키를 누르고 있어도 한 번만 처리하는 칸. */
const NO_REPEAT = new Set([
  'd-line',
  'd-rect',
  'd-ellipse',
  'd-arrow',
  'd-mosaic',
  'd-style',
  'd-toolbar',
  'd-clear',
  'd-white',
  'd-black',
  'd-board-picker',
  'd-copy',
  'd-save',
  'd-restore',
  'd-center',
  'd-help',
  'd-exit',
  'd-element',
  'd-check',
  'd-number',
]);
const MOD_CODES = new Set(['ShiftLeft', 'ShiftRight', 'ControlLeft', 'ControlRight', 'AltLeft', 'AltRight', 'MetaLeft', 'MetaRight']);

// ─────────────── 문서 · 항목 순수 함수 ───────────────

/**
 * 새 판서 문서.
 * @param {Partial<Omit<InkDocument, 'pages' | 'schemaVersion'>> & { pages?: BoardPage[] }} [opts]
 * @returns {InkDocument}
 */
export function createInkDocument(opts = {}) {
  const mode = opts.mode ?? 'draw';
  const docSize = { ...(opts.docSize ?? { w: 1920, h: 1080 }) };
  const scale = opts.scale ?? 1;
  const defaultBg = mode === 'board' ? DEFAULT_BOARD_ID : 'frame';
  const background = normalizeBackgroundId(opts.background ?? defaultBg, DEFAULT_BOARD_ID);
  const resolvedRootBg = mode === 'board' && background === 'frame' ? DEFAULT_BOARD_ID : background;
  const rawPages = Array.isArray(opts.pages) && opts.pages.length > 0 ? opts.pages : null;
  const pages = rawPages
    ? rawPages.map((p, idx) => ({
        ...p,
        id: typeof p?.id === 'string' && p.id ? p.id : `page-${idx + 1}`,
        background: normalizeBackgroundId(p?.background, DEFAULT_BOARD_ID),
        items: Array.isArray(p?.items) ? p.items.slice() : [],
      }))
    : [{ id: 'page-1', background: resolvedRootBg, items: [] }];
  return {
    schemaVersion: INK_SCHEMA_VERSION,
    id: opts.id ?? `${mode}-0`,
    mode,
    monitorId: opts.monitorId ?? 0,
    layoutFingerprint: opts.layoutFingerprint ?? '',
    docSize,
    physSize: { ...(opts.physSize ?? { w: Math.round(docSize.w * scale), h: Math.round(docSize.h * scale) }) },
    scale,
    frameId: opts.frameId ?? null,
    background: resolvedRootBg,
    pages,
    activePage: clamp(opts.activePage ?? 0, 0, pages.length - 1),
    view: { ...(opts.view ?? IDENTITY_VIEW) },
  };
}

/**
 * DrawSession(Rust `screen-ink://draw`)에서 문서 만들기 옵션.
 * @param {{ session: number, board?: boolean, boardTemplate?: string, monitor: { id: number, bounds: Rect, scale: number }, layoutFingerprint?: string }} session
 * @param {Record<string, any>} [settings]
 */
export function documentOptionsFromSession(session, settings = {}) {
  const mode = session.board ? 'board' : 'draw';
  const tpl = normalizeBackgroundId(session.boardTemplate ?? settings?.['board.defaultTemplate'] ?? DEFAULT_BOARD_ID, DEFAULT_BOARD_ID);
  const boardBg = tpl === 'frame' ? DEFAULT_BOARD_ID : tpl;
  return {
    id: `${mode}-${session.session}`,
    mode: /** @type {InkMode} */ (mode),
    monitorId: session.monitor.id,
    layoutFingerprint: session.layoutFingerprint ?? '',
    docSize: docSizeOf(session.monitor),
    physSize: { w: session.monitor.bounds.w, h: session.monitor.bounds.h },
    scale: session.monitor.scale,
    frameId: session.board ? null : session.session,
    ...(session.board ? { background: boardBg } : {}),
  };
}

/**
 * 문서의 모든 항목 수.
 * @param {InkDocument} doc
 */
export function itemCount(doc) {
  return doc.pages.reduce((n, p) => n + p.items.length, 0);
}

/**
 * 항목의 모양 사각형(굵기 없이): 획 = 점 범위, 도형 = 두 끝점, 글자·모자이크 = 상자.
 * @param {Item} item
 * @returns {Rect}
 */
export function itemGeomRect(item) {
  if (item.kind === 'stroke') return pointsBounds(item.points);
  if (item.kind === 'shape') return rectFromPoints(item.x1, item.y1, item.x2, item.y2);
  return { x: item.x, y: item.y, w: item.w, h: item.h };
}

/**
 * `InkDocument`를 `JSON.parse(JSON.stringify)` 없이 구조적으로 깊은 복사한다.
 * @param {Item} item
 * @returns {Item}
 */
function cloneItemDeep(item) {
  const bbox = item.bbox ? { ...item.bbox } : undefined;
  if (item.kind === 'stroke') {
    const out = { ...item, points: item.points.map((p) => ({ ...p })) };
    if (bbox) out.bbox = bbox;
    return out;
  }
  if (item.kind === 'element') {
    const out = { ...item, ...(item.params ? { params: cloneJsonValue(item.params) } : {}) };
    if (bbox) out.bbox = bbox;
    return out;
  }
  const out = { ...item };
  if (bbox) out.bbox = bbox;
  return out;
}

/**
 * `InkDocument` + 현재 `view` 스냅샷 깊은 복사.
 * @param {InkDocument} doc
 * @param {ViewTransform} view
 * @returns {InkDocument}
 */
export function cloneInkDocument(doc, view) {
  return {
    ...doc,
    docSize: { ...doc.docSize },
    physSize: { ...doc.physSize },
    pages: doc.pages.map((p) => ({
      ...p,
      items: p.items.map(cloneItemDeep),
    })),
    view: { ...view },
  };
}

/**
 * 항목 평행 이동.
 * @template {Item} T
 * @param {T} item
 * @param {number} dx
 * @param {number} dy
 * @returns {T}
 */
export function translateItem(item, dx, dy) {
  /** @type {any} */
  const it = item;
  /** @type {any} */
  let out;
  if (it.kind === 'stroke') out = { ...it, points: it.points.map((/** @type {StrokePoint} */ p) => ({ ...p, x: p.x + dx, y: p.y + dy })) };
  else if (it.kind === 'shape') out = { ...it, x1: it.x1 + dx, y1: it.y1 + dy, x2: it.x2 + dx, y2: it.y2 + dy };
  else out = { ...it, x: it.x + dx, y: it.y + dy };
  if (it.bbox) out.bbox = { ...it.bbox, x: it.bbox.x + dx, y: it.bbox.y + dy };
  return out;
}

/**
 * 모양 사각형 from → to로 늘리기(글자는 fontSize 함께).
 * @template {Item} T
 * @param {T} item
 * @param {Rect} from
 * @param {Rect} to
 * @param {number} [fontSize]
 * @returns {T}
 */
export function resizeItem(item, from, to, fontSize) {
  const kx = from.w > EPS ? to.w / from.w : 1;
  const ky = from.h > EPS ? to.h / from.h : 1;
  const mx = (/** @type {number} */ x) => to.x + (x - from.x) * kx;
  const my = (/** @type {number} */ y) => to.y + (y - from.y) * ky;
  /** @type {any} */
  const it = item;
  /** @type {any} */
  let out;
  if (it.kind === 'stroke') out = { ...it, points: it.points.map((/** @type {StrokePoint} */ p) => ({ ...p, x: mx(p.x), y: my(p.y) })) };
  else if (it.kind === 'shape') out = { ...it, x1: mx(it.x1), y1: my(it.y1), x2: mx(it.x2), y2: my(it.y2) };
  else if (it.kind === 'text') out = { ...it, x: to.x, y: to.y, w: to.w, h: to.h, fontSize: fontSize ?? it.fontSize };
  else out = { ...it, x: to.x, y: to.y, w: to.w, h: to.h };
  return withBBox(out);
}

/**
 * 항목 크기 비율 바꾸기(배율이 바뀐 보관 판서 복원, 02 §3.6).
 * @template {Item} T
 * @param {T} item
 * @param {number} k
 * @returns {T}
 */
export function scaleItem(item, k) {
  /** @type {any} */
  const it = item;
  /** @type {any} */
  let out;
  if (it.kind === 'stroke') {
    out = { ...it, width: it.width * k, points: it.points.map((/** @type {StrokePoint} */ p) => ({ ...p, x: p.x * k, y: p.y * k })) };
  } else if (it.kind === 'shape') {
    out = { ...it, width: it.width * k, x1: it.x1 * k, y1: it.y1 * k, x2: it.x2 * k, y2: it.y2 * k };
    if (it.headLen != null) out.headLen = it.headLen * k;
  } else if (it.kind === 'text') {
    out = { ...it, x: it.x * k, y: it.y * k, w: it.w * k, h: it.h * k, fontSize: it.fontSize * k };
  } else if (it.kind === 'element') {
    out = { ...it, x: it.x * k, y: it.y * k, w: it.w * k, h: it.h * k };
  } else {
    out = { ...it, x: it.x * k, y: it.y * k, w: it.w * k, h: it.h * k, blockSize: it.blockSize * k };
  }
  return withBBox(out);
}

/**
 * 문서 전체를 k배(새 문서 크기·배율 정보는 target으로).
 * @param {InkDocument} doc
 * @param {number} k
 * @param {Partial<InkDocument>} [target]
 * @returns {InkDocument}
 */
export function rescaleDocument(doc, k, target = {}) {
  return {
    ...doc,
    ...target,
    pages: doc.pages.map((p) => ({ ...p, items: p.items.map((it) => scaleItem(it, k)) })),
  };
}

/**
 * @param {InkDocument} doc
 * @param {number} index
 * @param {(page: BoardPage) => BoardPage} fn
 * @returns {InkDocument}
 */
function mapPage(doc, index, fn) {
  const pages = doc.pages.slice();
  pages[index] = fn(pages[index]);
  return { ...doc, pages };
}

/**
 * @param {InkDocument} doc
 * @param {number} index
 * @param {(items: Item[]) => Item[]} fn
 */
function mapItems(doc, index, fn) {
  return mapPage(doc, index, (p) => ({ ...p, items: fn(p.items) }));
}

/**
 * @param {Item} item
 * @param {Record<string, any>} patch
 * @returns {Item}
 */
function patchItem(item, patch) {
  return withBBox(/** @type {Item} */ ({ ...item, ...patch }));
}

/**
 * 명령 적용(순수 리듀서) — 새 문서를 돌려준다.
 * @param {InkDocument} doc
 * @param {InkCommand} cmd
 * @returns {InkDocument}
 */
export function applyCommand(doc, cmd) {
  switch (cmd.type) {
    case 'add':
      return mapItems(doc, cmd.page, (items) => {
        const out = items.slice();
        out.splice(cmd.index ?? out.length, 0, cmd.item);
        return out;
      });
    case 'remove': {
      const ids = new Set(cmd.entries.map((e) => e.item.id));
      return mapItems(doc, cmd.page, (items) => items.filter((it) => !ids.has(it.id)));
    }
    case 'move': {
      const ids = new Set(cmd.ids);
      return mapItems(doc, cmd.page, (items) => items.map((it) => (ids.has(it.id) ? translateItem(it, cmd.dx, cmd.dy) : it)));
    }
    case 'resize':
      return mapItems(doc, cmd.page, (items) =>
        items.map((it) => (it.id === cmd.id ? resizeItem(it, cmd.before, cmd.after, cmd.fontAfter) : it)),
      );
    case 'setAttr': {
      const ids = new Set(cmd.ids);
      return mapItems(doc, cmd.page, (items) =>
        items.map((it) => (ids.has(it.id) ? patchItem(it, cmd.next?.[it.id] ?? cmd.patch) : it)),
      );
    }
    case 'correct':
      return mapItems(doc, cmd.page, (items) => items.map((it) => (it.id === cmd.before.id ? cmd.after : it)));
    case 'clear':
      return mapItems(doc, cmd.page, () => []);
    case 'setBg':
      return mapPage(doc, cmd.page, (p) => ({ ...p, background: cmd.after }));
    case 'addPage': {
      const pages = doc.pages.slice();
      pages.splice(cmd.index, 0, { ...cmd.page, items: cmd.page.items.slice() });
      return { ...doc, pages, activePage: cmd.index };
    }
    case 'replaceDoc':
      return { ...doc, pages: cmd.after.pages, activePage: cmd.after.activePage };
    default:
      return doc;
  }
}

/**
 * 명령 되돌리기(순수 리듀서) — cmd를 적용하기 전 모양의 새 문서를 돌려준다.
 * @param {InkDocument} doc
 * @param {InkCommand} cmd
 * @returns {InkDocument}
 */
export function invertCommand(doc, cmd) {
  switch (cmd.type) {
    case 'add':
      return mapItems(doc, cmd.page, (items) => items.filter((it) => it.id !== cmd.item.id));
    case 'remove':
      return mapItems(doc, cmd.page, (items) => {
        const out = items.slice();
        for (const e of cmd.entries.slice().sort((a, b) => a.index - b.index)) out.splice(Math.min(e.index, out.length), 0, e.item);
        return out;
      });
    case 'move': {
      const ids = new Set(cmd.ids);
      return mapItems(doc, cmd.page, (items) => items.map((it) => (ids.has(it.id) ? translateItem(it, -cmd.dx, -cmd.dy) : it)));
    }
    case 'resize':
      return mapItems(doc, cmd.page, (items) =>
        items.map((it) => (it.id === cmd.id ? resizeItem(it, cmd.after, cmd.before, cmd.fontBefore) : it)),
      );
    case 'setAttr': {
      const ids = new Set(cmd.ids);
      return mapItems(doc, cmd.page, (items) => items.map((it) => (ids.has(it.id) ? patchItem(it, cmd.prev[it.id] ?? {}) : it)));
    }
    case 'correct':
      return mapItems(doc, cmd.page, (items) => items.map((it) => (it.id === cmd.after.id ? cmd.before : it)));
    case 'clear':
      return mapItems(doc, cmd.page, (items) => cmd.items.concat(items));
    case 'setBg':
      return mapPage(doc, cmd.page, (p) => ({ ...p, background: cmd.before }));
    case 'addPage': {
      const pages = doc.pages.slice();
      pages.splice(cmd.index, 1);
      const activePage = clamp(doc.activePage >= cmd.index ? doc.activePage - 1 : doc.activePage, 0, pages.length - 1);
      return { ...doc, pages, activePage };
    }
    case 'replaceDoc':
      return { ...doc, pages: cmd.before.pages, activePage: cmd.before.activePage };
    default:
      return doc;
  }
}

/**
 * 측정 도구가 없을 때 글자 상자 크기 어림(한글·전각 1em, 나머지 0.6em).
 * @param {string} text
 * @param {number} fontSize
 */
export function estimateTextSize(text, fontSize) {
  const lines = String(text).split('\n');
  let maxEm = 0;
  for (const line of lines) {
    let em = 0;
    for (const ch of line) em += (ch.codePointAt(0) ?? 0) >= 0x2e80 ? 1 : 0.6;
    if (em > maxEm) maxEm = em;
  }
  return { w: Math.max(fontSize * 0.5, maxEm * fontSize), h: lines.length * fontSize * TEXT_LINE_HEIGHT };
}

/**
 * 제안 도형 윤곽(점선 · 옅게) — 2층 미리보기 전용.
 * @param {ShapeItem} shaped
 * @returns {ShapeItem}
 */
function ghostOf(shaped) {
  return { ...shaped, id: 'ghost', dashed: true, opacity: 0.55 };
}

/**
 * Z-06: 항목·명령 메모리 점유 바이트 추정(V8 객체·점 배열·텍스트 기준 보수적 추산).
 * @param {Item | null | undefined} item
 * @returns {number}
 */
function estimateItemBytes(item) {
  if (!item) return 0;
  if (item.kind === 'stroke') return 160 + (item.points?.length ?? 0) * 40;
  if (item.kind === 'text') return 160 + (item.text?.length ?? 0) * 2;
  if (item.kind === 'element') return 320 + (item.params ? JSON.stringify(item.params).length * 2 : 0);
  return 128;
}

/**
 * @param {InkCommand} cmd
 * @returns {number}
 */
export function estimateCommandBytes(cmd) {
  if (!cmd) return 64;
  switch (cmd.type) {
    case 'add':
      return 64 + estimateItemBytes(cmd.item);
    case 'remove': {
      let sum = 64;
      for (const e of cmd.entries) sum += 32 + estimateItemBytes(e.item);
      return sum;
    }
    case 'correct':
      return 64 + estimateItemBytes(cmd.before) + estimateItemBytes(cmd.after);
    case 'clear': {
      let sum = 64;
      for (const it of cmd.items) sum += estimateItemBytes(it);
      return sum;
    }
    case 'move':
      return 96 + cmd.ids.length * 16;
    case 'resize':
      return 192;
    case 'setAttr':
      return 128 + cmd.ids.length * 48;
    case 'addPage': {
      let sum = 96;
      for (const it of cmd.page.items) sum += estimateItemBytes(it);
      return sum;
    }
    case 'replaceDoc': {
      let sum = 128;
      for (const p of cmd.before.pages) for (const it of p.items) sum += estimateItemBytes(it);
      for (const p of cmd.after.pages) for (const it of p.items) sum += estimateItemBytes(it);
      return sum;
    }
    default:
      return 64;
  }
}

/**
 * id 'it-17' → 17.
 * @param {string} id
 */
function idNumber(id) {
  const m = /-(\d+)$/.exec(id);
  return m ? Number(m[1]) : 0;
}

/**
 * 순수 JSON 데이터 깊은 복사(판서 재개 상태 스냅숏용).
 * @template T
 * @param {T} val
 * @returns {T}
 */
function cloneJsonValue(val) {
  return JSON.parse(JSON.stringify(val));
}

// ─────────────── 엔진 ───────────────

/**
 * @typedef {Object} InkEngineOptions
 * @property {InkDocument} [doc]
 * @property {Parameters<typeof createInkDocument>[0]} [docOptions]
 * @property {Size} [viewport]   화면 CSS 크기(기본 = 문서 크기)
 * @property {ViewTransform} [view]  시작 보기(실시간 확대 → 판서 이어받기)
 * @property {'windows' | 'macos'} [platform]
 * @property {boolean} [zoomLinked]
 * @property {ReadonlyArray<{ id: string, combo: string }>} [shortcuts]  state.shortcuts
 * @property {EngineSettings | Record<string, any>} [settings]  state.settings
 * @property {number} [maxUndoBytes]  실행 취소 기록 바이트 예산(기본 64 MiB)
 * @property {(text: string, fontSize: number, fontFamily: string) => { w: number, h: number }} [measureText]
 */

export class InkEngine {
  /** @param {InkEngineOptions} [opts] */
  constructor(opts = {}) {
    /** @type {InkDocument} */
    this.doc = opts.doc ? createInkDocument(opts.doc) : createInkDocument(opts.docOptions);
    /** @type {Size} */
    this.viewport = { ...(opts.viewport ?? this.doc.docSize) };
    /** @type {ViewTransform} */
    this.view = clampView(opts.view ?? this.doc.view ?? IDENTITY_VIEW, this.viewport, this.doc.docSize);
    /** @type {'windows' | 'macos'} */
    this.platform = opts.platform ?? 'windows';
    this.measureText = opts.measureText ?? ((/** @type {string} */ t, /** @type {number} */ fs) => estimateTextSize(t, fs));
    /** @type {InkTool} */
    this.tool = 'pen';
    /** @type {InkTool} */
    this.prevTool = 'pen';
    /** 도구 막대에서 고른 도형 도구(null = 자유 손그림/수정키 도형). @type {'line' | 'rect' | 'ellipse' | 'arrow' | null} */
    this.shapeTool = null;
    /** @type {InkColor} */
    this.color = 'R';
    /** @type {InkColor} */
    this.userPenColor = 'R';
    /** @type {InkColor} */
    this.userMarkerColor = 'Y';
    /** @type {InkColor | null} */
    this.boardUserPenColor = null;
    /** @type {InkColor | null} */
    this.boardUserMarkerColor = null;
    /** @type {InkColor | null} */
    this.preBoardPenColor = null;
    /** @type {InkColor | null} */
    this.preBoardMarkerColor = null;
    /** 사용자가 직접 색을 바꾼 적이 있는지(늦은 getState 덮어쓰기 방지). */
    this.hasUserColorInput = false;
    this.widthPx = 4;
    /** @type {'ko' | 'en'} */
    this.lang = 'ko';
    this.config = {
      smoothing: /** @type {'off' | 'light' | 'strong'} */ ('light'),
      straighten: true,
      shapeOnHold: true,
      shapeApply: /** @type {'suggest' | 'auto'} */ ('suggest'),
      startZoom: DEFAULT_START_ZOOM,
      esc: /** @type {'step' | 'exit'} */ ('step'),
      rightClickPan: true,
      crispText: true,
      zoomLinked: Boolean(opts.zoomLinked),
      autoInkColor: opts.autoInkColor !== undefined ? Boolean(opts.autoInkColor) : true,
      lastLightTemplate: DEFAULT_LIGHT_BOARD_ID,
      lastDarkTemplate: DEFAULT_DARK_BOARD_ID,
    };
    this.setSettings(opts.settings ?? {}, { initial: true });
    /** @type {Map<string, string>} */
    this.keymap = buildDrawKeymap(opts.shortcuts, this.platform);
    this.shortcuts = opts.shortcuts ?? null;
    this.ime = createImeGuard();
    /** @type {InkCommand[]} */
    this.undoStack = [];
    /** @type {InkCommand[]} */
    this.redoStack = [];
    /** @type {number} */
    this.maxUndoBytes =
      typeof opts.maxUndoBytes === 'number' && opts.maxUndoBytes > 0 ? opts.maxUndoBytes : MAX_UNDO_BYTES;
    /** @type {number[]} */
    this._undoSizes = [];
    /** @type {number[]} */
    this._redoSizes = [];
    /** @type {number} */
    this._undoBytes = 0;
    /** @type {string[]} */
    this.selection = [];
    /** @type {{ id: string | null, x: number, y: number, text: string, color: InkColor, fontSize: number, fontFamily: string, fontWeight?: number, align?: 'left' | 'center' | 'right', bgStyle?: 'none' | 'outline' | 'badge' } | null} */
    this.editing = null;
    /** @type {'left' | 'center' | 'right'} */
    this.textAlign = 'left';
    /** @type {'none' | 'outline' | 'badge'} */
    this.textBgStyle = 'none';
    /** @type {string | null} */
    this.hoveredTextId = null;
    /** @type {import('./hitTest.js').Handle | null} */
    this.hoveredHandle = null;
    /** @type {'none' | 'number' | 'check'} */
    this.stampMode = 'none';
    this.stampCounter = 1;
    this.stampFormat = 'arabic';
    this.stampStyle = 'filled';
    this.checkVariant = 'check';
    this.helpOpen = false;
    /** @type {{ x: number, y: number } | null} */
    this.cursor = null;
    this.mods = { shift: false, ctrl: false, alt: false, tab: false };
    /** @type {any} */
    this.gesture = null;
    /** @type {Set<string>} */
    this.hidden = new Set();
    /**
     * 멈춤 도형 제안(제안형) — 원래 손획 id·바꿀 도형·사라질 시각.
     * @type {{ strokeId: string, page: number, shaped: ShapeItem, name: 'line' | 'circle' | 'ellipse' | 'rect' | 'arrow', text: string, expiresAt: number } | null}
     */
    this.suggestion = null;
    /** 안쪽에서 생긴 알림(제안 버림 등) — 다음 입력 결과에 붙여 내보낸다. @type {InkEffect[]} */
    this.outbox = [];
    /** 화면이 다시 그릴 곳을 알 수 있게 바뀔 때마다 올린다. */
    this.revs = { doc: 0, view: 0, active: 0, hidden: 0 };
    if (typeof opts.initialDrawColor === 'string' && opts.initialDrawColor) {
      this.userPenColor = opts.initialDrawColor;
    }
    this.syncActiveInkColor('frame');
    /** @type {{ kind: 'append', page: number, item: Item } | { kind: 'full' }} */
    this.lastChange = { kind: 'full' };
    /** 휠 사건 → 칸(마우스 휠 칸 / 트랙패드 소수 칸, Alt+2와 같은 단위). */
    this.wheelReader = createWheelReader(() => this.platform);
    /** Ctrl(맥 Cmd)+휠 굵기: 트랙패드처럼 칸의 소수배로 오는 휠의 누적 칸 수(방향이 바뀌면 버림). */
    this.widthWheelAcc = 0;
    /** 휠이 정한 목표 배율 — 화면 배율이 다가가는 동안만 숫자(Alt+2 `LiveZoomView.target`), 닿으면 null. @type {number | null} */
    this.zoomTarget = null;
    /** 유휴 뒤 첫 확대 프레임에 이전 rAF 공백을 몰아 쓰지 않는다. */
    this.zoomFirstTick = false;
    /** 마지막 휠 자리(화면 CSS) — 커서를 모를 때(창 밖) 확대 고정점. @type {{ x: number, y: number } | null} */
    this.zoomAnchor = null;
    this.edgePushCooldownMs = this.config.zoomLinked ? EDGE_PUSH_SUPPRESS_MS : 0;
    /** @type {number | null} */
    this.cooldownLastTick = null;
    /** @type {number | null} */
    this.lastTick = null;
    this.seq = 0;
    this.pageSeq = this.doc.pages.length;
    this.syncIdCounters();
    this._gestureSeq = 0;
    /** @type {Array<{ addedRev: number, rev: number, item: Item }>} */
    this._appendQueue = [];
    this._appendQueueBaseRev = 0;
    /** @type {{ docRev: number, dirtyRect: Rect | null, ids: Set<string> } | null} */
    this.lastErase = null;
    /** @type {{ page: number, docRev: number, grid: ReturnType<typeof createSpatialGrid> } | null} */
    this._spatialGridCache = null;
    /** @type {Set<(engine: InkEngine) => void>} */
    this.listeners = new Set();
    /** F1 복귀 재개로 복원된 경우 늦은 getState({ initial: true })가 색·굵기를 덮어쓰지 않도록 보호한다. */
    this._resumeHydrated = false;
    /** @type {string | null} */
    this._shortcutsSig = null;
  }

  /** Z-06: 현재 undoStack이 차지하는 추정 바이트 수. */
  get undoBytes() {
    return this._undoBytes;
  }

  /** 개수 상한(`MAX_UNDO`)과 바이트 예산(`maxUndoBytes`)을 넘으면 오래된 명령부터 버린다(최신 1건 유지). */
  trimUndoStack() {
    while (this.undoStack.length > MAX_UNDO || (this.undoStack.length > 1 && this._undoBytes > this.maxUndoBytes)) {
      this.undoStack.shift();
      const dropped = this._undoSizes.shift() ?? 0;
      this._undoBytes = Math.max(0, this._undoBytes - dropped);
    }
  }

  // ── 설정 · 구독 ──

  /**
   * state.settings 반영. 처음 한 번은 펜 색·굵기도 설정값으로.
   * @param {Record<string, any>} settings
   * @param {{ initial?: boolean }} [opts]
   */
  setSettings(settings, opts = {}) {
    const s = settings ?? {};
    let langChanged = false;
    if ((s['general.lang'] === 'ko' || s['general.lang'] === 'en') && s['general.lang'] !== this.lang) {
      this.lang = s['general.lang'];
      langChanged = true;
    }
    if (s['draw.smoothing'] === 'off' || s['draw.smoothing'] === 'light' || s['draw.smoothing'] === 'strong') {
      this.config.smoothing = s['draw.smoothing'];
    }
    if (typeof s['draw.straighten'] === 'boolean') this.config.straighten = s['draw.straighten'];
    if (typeof s['draw.shapeOnHold'] === 'boolean') this.config.shapeOnHold = s['draw.shapeOnHold'];
    if (s['draw.shapeApply'] === 'suggest' || s['draw.shapeApply'] === 'auto') this.config.shapeApply = s['draw.shapeApply'];
    if (typeof s['draw.startZoom'] === 'number') this.config.startZoom = s['draw.startZoom'];
    if (s['draw.esc'] === 'step' || s['draw.esc'] === 'exit') this.config.esc = s['draw.esc'];
    if (typeof s['draw.rightClickPan'] === 'boolean') this.config.rightClickPan = s['draw.rightClickPan'];
    let crispChanged = false;
    if (typeof s['zoom.crispText'] === 'boolean' && s['zoom.crispText'] !== this.config.crispText) {
      this.config.crispText = s['zoom.crispText'];
      crispChanged = true;
    }
    if (typeof s['board.autoInkColor'] === 'boolean') this.config.autoInkColor = s['board.autoInkColor'];
    if (typeof s['board.lastLightTemplate'] === 'string' && isKnownBackground(s['board.lastLightTemplate'])) {
      const id = normalizeBackgroundId(s['board.lastLightTemplate'], DEFAULT_LIGHT_BOARD_ID);
      if (isLightBoard(id)) this.config.lastLightTemplate = /** @type {import('./boardTemplates.js').BoardTemplateId} */ (id);
    }
    if (typeof s['board.lastDarkTemplate'] === 'string' && isKnownBackground(s['board.lastDarkTemplate'])) {
      const id = normalizeBackgroundId(s['board.lastDarkTemplate'], DEFAULT_DARK_BOARD_ID);
      if (id !== 'frame' && !isLightBoard(id)) this.config.lastDarkTemplate = /** @type {import('./boardTemplates.js').BoardTemplateId} */ (id);
    }
    if (opts.initial && !this._resumeHydrated) {
      if (!this.hasUserColorInput && INK_COLOR_CODES.includes(s['draw.color'])) {
        this.userPenColor = s['draw.color'];
        if (this.background === 'frame') {
          this.color = s['draw.color'];
        }
      }
      if (typeof s['draw.width'] === 'number') this.widthPx = clamp(Math.round(s['draw.width']), MIN_WIDTH_PX, DRAW_SETTING_MAX_PX);
      if (this.revs && this.background !== 'frame' && !this.hasUserColorInput) {
        this.syncActiveInkColor(this.background);
        if (this.listeners?.size) this.notify();
      }
    } else if (typeof s['board.autoInkColor'] === 'boolean' && this.background !== 'frame') {
      this.syncActiveInkColor(this.background);
      if (this.listeners?.size) this.notify();
    }
    if (crispChanged && this.revs) {
      this.revs.view += 1;
      if (!opts.initial && this.listeners?.size) this.notify();
    }
    if (!opts.initial && langChanged && this.listeners?.size) this.notify();
  }

  /**
   * 설정 단축키 표가 바뀌면 판정표를 다시 만든다.
   * @param {ReadonlyArray<{ id: string, combo: string }> | null} shortcuts
   */
  setShortcuts(shortcuts) {
    const nextSig = `${this.platform}|${Array.isArray(shortcuts) ? shortcuts.map((s) => `${s?.id ?? ''}:${s?.combo ?? ''}`).join('\0') : 'null'}`;
    const nextMap = buildDrawKeymap(shortcuts, this.platform);
    const prevMap = this.keymap;
    let mapSame = Boolean(prevMap) && prevMap.size === nextMap.size;
    if (mapSame && prevMap) {
      for (const [k, v] of nextMap) {
        if (prevMap.get(k) !== v) {
          mapSame = false;
          break;
        }
      }
    }
    if (mapSame && this._shortcutsSig === nextSig) {
      return;
    }
    const hadShortcuts = this._shortcutsSig !== null;
    this._shortcutsSig = nextSig;
    this.shortcuts = shortcuts;
    this.keymap = nextMap;
    if ((!mapSame || !hadShortcuts) && this.listeners?.size) {
      this.notify();
    }
  }

  /**
   * @param {(engine: InkEngine) => void} fn
   * @returns {() => void}
   */
  subscribe(fn) {
    this.listeners.add(fn);
    return () => this.listeners.delete(fn);
  }

  notify() {
    for (const fn of this.listeners) fn(this);
  }

  // ── 읽기 ──

  get page() {
    return this.doc.pages[this.doc.activePage];
  }

  get items() {
    return this.page.items;
  }

  get background() {
    return this.page.background;
  }

  get canUndo() {
    return this.undoStack.length > 0;
  }

  get canRedo() {
    return this.redoStack.length > 0;
  }

  /** 지금 배율에서 새 획의 문서 굵기. */
  get docWidth() {
    return screenWidthToDoc(this.widthPx, this.view.s);
  }

  /** 지우개 반경(문서 px). */
  get eraserRadius() {
    return Math.max(ERASER_MIN_PX, this.widthPx * ERASER_WIDTH_MUL) / this.view.s;
  }

  /** 실행 취소 키 표시(섬 문구 "되돌리기 키로 원래 획"). */
  get undoLabel() {
    const row = this.shortcuts?.find((s) => s.id === 'd-undo');
    const fallback = defaultDrawCombo('d-undo', this.platform);
    const combo = row ? normalizeCombo(row.combo, this.platform) : fallback;
    return combo || fallback;
  }

  /** 섬(drawIsland)에 줄 한 줄 상태. */
  get islandPatch() {
    return {
      color: this.color,
      penHex: resolveBoardInkColor(this.color, this.background, {
        tool: this.tool === 'marker' ? 'marker' : 'pen',
        minimalSafeOnly: !this.config.autoInkColor,
      }),
      tool: this.tool,
      widthPx: this.widthPx,
      // 휠 확대가 움직이는 동안 섬은 목표 배율을 바로 보인다(Alt+2와 같음 — 프레임마다 글자·IPC가 바뀌지 않게)
      zoom: this.zoomTarget ?? this.view.s,
      background: this.background,
      board: this.doc.mode === 'board',
      pageIndex: this.doc.activePage,
      pageCount: this.doc.pages.length,
      suggestion: this.suggestion ? this.suggestion.text : null,
    };
  }

  /** 화면이 쓰는 읽기 전용 모양(구독자에게). */
  getState() {
    return {
      doc: this.doc,
      items: this.items,
      background: this.background,
      view: this.view,
      viewport: this.viewport,
      tool: this.tool,
      shapeTool: this.shapeTool,
      color: this.color,
      widthPx: this.widthPx,
      lang: this.lang,
      docWidth: this.docWidth,
      eraserRadius: this.eraserRadius,
      helpOpen: this.helpOpen,
      selection: this.selection.slice(),
      selectionBox: this.selectionBox(),
      selectionHandlesEightWay: this.isSingleElementSelected(),
      selectedElement: this.selectedElementItem(),
      selectedText: this.selectedTextItem(),
      stampMode: this.stampMode,
      stampCounter: this.stampCounter,
      stampFormat: this.stampFormat,
      stampStyle: this.stampStyle,
      checkVariant: this.checkVariant,
      hoverBox: this.hoverBox(),
      hoverCursor: this.hoverCursor(),
      textAlign: this.textAlign,
      textBgStyle: this.textBgStyle,
      gestureKind: this.gesture?.kind ?? null,
      resizingFontPx:
        this.gesture?.kind === 'resize' && this.gesture.fontAfter != null
          ? Math.max(1, Math.round(this.gesture.fontAfter * this.view.s))
          : null,
      editing: this.editing ? { ...this.editing } : null,
      panning: this.tool === 'pan',
      canUndo: this.canUndo,
      canRedo: this.canRedo,
      undoDepth: this.undoStack.length,
      redoDepth: this.redoStack.length,
      pageIndex: this.doc.activePage,
      pageCount: this.doc.pages.length,
      suggestion: this.suggestion ? { text: this.suggestion.text, shape: this.suggestion.name } : null,
      revs: { ...this.revs },
    };
  }

  /** @returns {ReturnType<typeof createSpatialGrid> | null} */
  _getSpatialGrid() {
    const items = this.items;
    if (items.length < SPATIAL_GRID_THRESHOLD) return null;
    const page = this.doc.activePage;
    const docRev = this.revs.doc;
    if (this._spatialGridCache && this._spatialGridCache.page === page && this._spatialGridCache.docRev === docRev) {
      return this._spatialGridCache.grid;
    }
    const grid = createSpatialGrid(items);
    this._spatialGridCache = { page, docRev, grid };
    return grid;
  }

  /**
   * 지금 그리는 중인 것(2층): 미리보기 항목들 + 끌어 고르기 사각형 + 제안 도형 윤곽(점선·옅게). 문서 좌표.
   * ghosts는 items 안에도 들어 있다(그리기 순서 = items).
   * @param {{ zeroCopyMove?: boolean }} [opts]
   */
  getPreview(opts = {}) {
    /** @type {Item[]} */
    const items = [];
    /** @type {Item[]} */
    const movedItems = [];
    /** @type {{ dx: number, dy: number } | null} */
    let moveOffset = null;
    /** @type {Item[]} */
    const ghosts = [];
    /** @type {Rect | null} */
    let marquee = null;
    const zeroCopyMove = Boolean(opts?.zeroCopyMove);
    const g = this.gesture;
    if (g?.kind === 'draw') {
      const it = this.previewDrawItem();
      if (it) items.push(it);
      if (g.held && this.config.shapeApply === 'suggest' && !this.activeShapeKind()) {
        ghosts.push(ghostOf(this.makeShape(g, g.held, 'ghost', this.mods.alt)));
      }
    } else if (g?.kind === 'move' && g.moved) {
      const idSet = g.idSet ?? (g.idSet = new Set(g.ids));
      // 모자이크는 옮긴 자리의 바탕을 다시 떠야 해서 translate(0-복사)로 그릴 수 없다. 모자이크만 따로 빼면
      // 0-복사 항목 뒤에 그려져 겹침 순서가 바뀌므로, 고른 것에 모자이크가 하나라도 있으면 전부 복제 경로로 그린다.
      if (zeroCopyMove && g.hasMosaic === undefined) {
        g.hasMosaic = false;
        for (const it of this.items) {
          if (it.kind === 'mosaic' && idSet.has(it.id)) {
            g.hasMosaic = true;
            break;
          }
        }
      }
      if (zeroCopyMove && !g.hasMosaic) {
        for (const it of this.items) if (idSet.has(it.id)) movedItems.push(it);
        if (movedItems.length) moveOffset = { dx: g.dx, dy: g.dy };
      } else {
        for (const it of this.items) if (idSet.has(it.id)) items.push(translateItem(it, g.dx, g.dy));
      }
    } else if (g?.kind === 'resize' && g.after) {
      let res = g._resizedRev === this.revs.active ? g._resizedItem : null;
      if (!res) {
        const it = this.items.find((i) => i.id === g.id);
        res = it ? resizeItem(it, g.before, g.after, g.fontAfter) : null;
        g._resizedItem = res;
        g._resizedRev = this.revs.active;
      }
      if (res) items.push(res);
    } else if (g?.kind === 'marquee') {
      marquee = rectFromPoints(g.start.x, g.start.y, g.end.x, g.end.y);
    }
    if (this.suggestion && this.suggestion.page === this.doc.activePage) ghosts.push(ghostOf(this.suggestion.shaped));
    items.push(...ghosts);
    return { items, movedItems, moveOffset, ghosts, marquee };
  }

  /** 고른 항목을 감싸는 상자(문서 px, 끌어 옮기는 중이면 옮긴 자리). */
  selectionBox() {
    if (!this.selection.length) return null;
    const g = this.gesture;
    const selSet = new Set(this.selection);
    /** @type {Array<Rect | null>} */
    const boxes = [];
    for (const it of this.items) {
      if (!selSet.has(it.id)) continue;
      if (g?.kind === 'move' && g.moved) {
        const bb = it.bbox ?? itemBBox(it);
        boxes.push({ x: bb.x + g.dx, y: bb.y + g.dy, w: bb.w, h: bb.h });
      } else if (g?.kind === 'resize' && g.after && g.id === it.id) {
        let res = g._resizedRev === this.revs.active ? g._resizedItem : null;
        if (!res) {
          res = resizeItem(it, g.before, g.after, g.fontAfter);
          g._resizedItem = res;
          g._resizedRev = this.revs.active;
        }
        boxes.push(res.bbox ?? null);
      } else {
        boxes.push(it.bbox ?? itemBBox(it));
      }
    }
    return unionRect(boxes);
  }

  /**
   * 단일 선택된 TextItem(없거나 복수 선택/다른 종류면 null).
   * @returns {TextItem | null}
   */
  selectedTextItem() {
    if (this.selection.length !== 1) return null;
    const it = this.items.find((i) => i.id === this.selection[0]);
    return it && it.kind === 'text' ? it : null;
  }

  /**
   * 글자 도구 호버 외곽선 사각형(선택 중·편집 중·드래그 중에는 숨김).
   * @returns {Rect | null}
   */
  hoverBox() {
    if (this.editing || this.gesture || this.tool !== 'text' || !this.hoveredTextId) return null;
    if (this.selection.includes(this.hoveredTextId)) return null;
    const it = this.items.find((i) => i.id === this.hoveredTextId);
    if (!it || it.kind !== 'text') return null;
    return it.bbox ?? { x: it.x, y: it.y, w: it.w, h: it.h };
  }

  /** 단일 선택된 ElementItem(없거나 복수 선택/다른 종류면 null). */
  selectedElementItem() {
    if (this.selection.length !== 1) return null;
    const it = this.items.find((i) => i.id === this.selection[0]);
    return it && it.kind === 'element' ? it : null;
  }

  /** 단일 선택이 element인지 여부 (8방향 핸들 표시/판정 기준). */
  isSingleElementSelected() {
    return this.selectedElementItem() != null;
  }

  /** @param {string} h */
  _cursorForHandle(h) {
    if (h === 'nw' || h === 'se') return 'nwse-resize';
    if (h === 'ne' || h === 'sw') return 'nesw-resize';
    if (h === 'n' || h === 's') return 'ns-resize';
    if (h === 'w' || h === 'e') return 'ew-resize';
    return null;
  }

  /**
   * 글자·고르기 도구에서의 문맥 커서.
   * @returns {'nwse-resize' | 'nesw-resize' | 'ns-resize' | 'ew-resize' | 'move' | 'grabbing' | null}
   */
  hoverCursor() {
    if (this.editing) return null;
    const g = this.gesture;
    if (g?.kind === 'move') return 'grabbing';
    if (g?.kind === 'resize') return this._cursorForHandle(g.handle);
    if (this.tool !== 'text' && this.tool !== 'select') return null;
    if (this.hoveredHandle) {
      return this._cursorForHandle(this.hoveredHandle);
    }
    if (this.hoveredTextId) return 'move';
    return null;
  }

  /**
   * 글자 본문 측정 + 배경 스타일(badge 패딩 등) 반영 최종 상자 치수.
   * @param {string} text
   * @param {number} fontSize
   * @param {string} fontFamily
   * @param {number | undefined} [fontWeight]
   * @param {'none' | 'outline' | 'badge'} [bgStyle='none']
   */
  measureTextBox(text, fontSize, fontFamily, fontWeight = undefined, bgStyle = 'none') {
    const raw = this.measureText(text, fontSize, fontFamily, fontWeight);
    const m = textBoxMetrics(raw.w, raw.h, fontSize, bgStyle);
    return { w: m.w, h: m.h, padX: m.padX, padY: m.padY, radius: m.radius };
  }

  /**
   * 커서 아래 텍스트/핸들 호버 상태 갱신. 바뀔 때만 active rev를 올린다.
   * @param {{ x: number, y: number }} d
   */
  updateTextHover(d) {
    let nextId = null;
    /** @type {import('./hitTest.js').Handle | null} */
    let nextHandle = null;
    if (!this.editing && !this.gesture && (this.tool === 'text' || this.tool === 'select')) {
      const s = this.view.s;
      const box = this.selectionBox();
      if (box && this.selection.length === 1) {
        nextHandle = hitHandle(box, d.x, d.y, HANDLE_RADIUS_PX / s, { includeEdges: this.isSingleElementSelected() });
      }
      if (!nextHandle) {
        const grid = this._getSpatialGrid();
        const tol = SELECT_TOLERANCE_PX / s;
        const idx = grid
          ? this.tool === 'text'
            ? grid.topTextItemAt(this.items, d.x, d.y, tol)
            : grid.topItemAt(this.items, d.x, d.y, tol)
          : this.tool === 'text'
            ? topTextItemAt(this.items, d.x, d.y, tol)
            : topItemAt(this.items, d.x, d.y, tol);
        if (idx >= 0) nextId = this.items[idx].id;
      }
    }
    if (nextId !== this.hoveredTextId || nextHandle !== this.hoveredHandle) {
      this.hoveredTextId = nextId;
      this.hoveredHandle = nextHandle;
      this.revs.active++;
      return true;
    }
    return false;
  }

  clearHover() {
    if (this.hoveredTextId !== null || this.hoveredHandle !== null) {
      this.hoveredTextId = null;
      this.hoveredHandle = null;
      this.revs.active++;
      return true;
    }
    return false;
  }

  /** 문서가 비었는지(보관 판단). */
  hasItems() {
    return itemCount(this.doc) > 0;
  }

  /** 보관·내보내기용 문서 JSON(보기 포함). */
  exportDocument() {
    // 구조 복사(Phase 3) + 휠 확대가 움직이는 중이면 목표 배율로 저장(그리기 휠 확대)
    return cloneInkDocument(this.doc, this.settledView());
  }

  /** rAF로 tick을 계속 불러야 하는지(휠 확대 움직임·멈춤 판정·가장자리 밀기). */
  needsTick() {
    if (this.zoomTarget != null) return true;
    const g = this.gesture;
    if (g?.kind === 'draw' && !g.held && this.freehandHoldEligible(g)) return true;
    if (this.suggestion) return true; // 4초 뒤 저절로 버림
    return this.edgePushInZone();
  }

  /** 안쪽 알림을 꺼내 비운다(화면이 직접 부른 setTool 등 뒤에 써도 된다). @returns {InkEffect[]} */
  takeEffects() {
    if (!this.outbox.length) return [];
    const out = this.outbox;
    this.outbox = [];
    return out;
  }

  // ── 멈춤 도형 제안(draw.shapeApply 'suggest') ──

  /** 제안 버림(문서 변화 없음). */
  dropSuggestion() {
    if (!this.suggestion) return false;
    this.suggestion = null;
    this.revs.active++;
    this.outbox.push({ type: 'suggestEnd', accepted: false });
    return true;
  }

  /** 현재 언어의 안내 문구(한국어는 INK_NOTICES 그대로 유지). @param {keyof typeof INK_NOTICES} key */
  noticeOf(key) {
    return this.lang === 'en' ? translate('en', `draw.notice.${key}`) : INK_NOTICES[key];
  }

  /** @param {'line' | 'circle' | 'ellipse' | 'rect' | 'arrow'} shape */
  suggestOf(shape) {
    return this.lang === 'en' ? translate('en', `draw.suggest.${shape}`) : `${SHAPE_TO[shape]} 바꿀까요? · Enter`;
  }

  /** @param {'line' | 'circle' | 'ellipse' | 'rect' | 'arrow'} name */
  undoNoticeOf(name) {
    const notice = this.noticeOf(name);
    if (this.lang === 'en') return translate('en', 'draw.notice.undoOriginal', { notice, undo: this.undoLabel });
    return `${notice} · ${this.undoLabel}로 원래 획`;
  }

  /**
   * 제안 수락(Enter·섬 클릭) → correct(원래 손획, 도형) 명령. 그 뒤 Ctrl+Z 1번 = 원래 손획.
   * @returns {InkEffect[]}
   */
  acceptSuggestion() {
    const sg = this.suggestion;
    if (!sg) return this.takeEffects();
    this.suggestion = null;
    this.revs.active++;
    const before = this.doc.pages[sg.page]?.items.find((i) => i.id === sg.strokeId);
    if (!before) {
      this.outbox.push({ type: 'suggestEnd', accepted: false });
      this.notify();
      return this.takeEffects();
    }
    this.push({ type: 'correct', page: sg.page, before, after: sg.shaped });
    this.outbox.push(
      { type: 'suggestEnd', accepted: true },
      { type: 'notice', text: this.undoNoticeOf(sg.name) },
    );
    this.notify();
    return this.takeEffects();
  }

  // ── 문서 변경(명령) ──

  /**
   * @param {InkCommand} cmd
   */
  push(cmd) {
    this.dropSuggestion();
    const before = this.doc;
    this.doc = applyCommand(this.doc, cmd);
    const bytes = estimateCommandBytes(cmd);
    this.undoStack.push(cmd);
    this._undoSizes.push(bytes);
    this._undoBytes += bytes;
    this.trimUndoStack();
    this.redoStack = [];
    this._redoSizes = [];
    const appended = cmd.type === 'add' && cmd.page === before.activePage && (cmd.index == null || cmd.index >= before.pages[cmd.page].items.length);
    const prevQueued = this._appendQueue.length > 0 ? this._appendQueue[this._appendQueue.length - 1] : null;
    const correctedLast =
      cmd.type === 'correct' &&
      cmd.page === before.activePage &&
      prevQueued !== null &&
      prevQueued.item.id === cmd.before.id;
    if (appended) {
      if (this._appendQueue.length === 0) this._appendQueueBaseRev = this.revs.doc;
      const nextRev = this.revs.doc + 1;
      this._appendQueue.push({ addedRev: nextRev, rev: nextRev, item: cmd.item });
      this.markDoc({ kind: 'append', page: cmd.page, item: cmd.item });
    } else if (correctedLast && prevQueued) {
      const nextRev = this.revs.doc + 1;
      this._appendQueue[this._appendQueue.length - 1] = {
        addedRev: prevQueued.addedRev,
        rev: nextRev,
        item: cmd.after,
      };
      this.markDoc({ kind: 'append', page: cmd.page, item: cmd.after });
    } else {
      this.markDoc({ kind: 'full' });
    }
  }

  /**
   * @param {{ kind: 'append', page: number, item: Item } | { kind: 'full' }} change
   */
  markDoc(change) {
    this.revs.doc++;
    this.lastChange = change;
    if (change.kind !== 'append') {
      this._appendQueue = [];
      this._appendQueueBaseRev = this.revs.doc;
    }
  }

  /**
   * 직전 그린 `drawnDocRev` 이후 연속 append(및 미도장 상태 스냅 보정) 항목 목록을 돌려준다.
   * 중간에 `full` 변경이나 이미 도장된 항목 교체가 있으면 `null`(전체 재그리기 필요).
   * @param {number} drawnDocRev
   * @returns {Item[] | null}
   */
  getPendingAppendsSince(drawnDocRev) {
    if (drawnDocRev < this._appendQueueBaseRev) return null;
    /** @type {Item[]} */
    const out = [];
    for (const entry of this._appendQueue) {
      if (entry.rev <= drawnDocRev) continue;
      if (entry.addedRev <= drawnDocRev) return null;
      out.push(entry.item);
    }
    return out;
  }

  undo() {
    // 진행 중인 획·편집 제스처는 그것만 버린다. 놓친 놓기로 남은 보이지 않는 swallow는 치우고 직전 명령을 되돌린다.
    if (this.gesture?.kind === 'swallow') this.cancelGesture();
    else if (this.cancelGesture()) return true;
    if (this.editing) this.commitText();
    this.dropSuggestion();
    const cmd = this.undoStack.pop();
    if (!cmd) return false;
    const bytes = this._undoSizes.pop() ?? estimateCommandBytes(cmd);
    this._undoBytes = Math.max(0, this._undoBytes - bytes);
    const prevBg = this.background;
    this.doc = invertCommand(this.doc, cmd);
    this.redoStack.push(cmd);
    this._redoSizes.push(bytes);
    this.afterHistory(cmd, prevBg);
    return true;
  }

  redo() {
    if (this.gesture) this.cancelGesture();
    if (this.editing) this.commitText();
    this.dropSuggestion();
    const cmd = this.redoStack.pop();
    if (!cmd) return false;
    const bytes = this._redoSizes.pop() ?? estimateCommandBytes(cmd);
    const prevBg = this.background;
    this.doc = applyCommand(this.doc, cmd);
    this.undoStack.push(cmd);
    this._undoSizes.push(bytes);
    this._undoBytes += bytes;
    this.trimUndoStack();
    this.afterHistory(cmd, prevBg);
    return true;
  }

  /**
   * @param {InkCommand} cmd
   * @param {InkBackground} [prevBg]
   */
  afterHistory(cmd, prevBg = this.background) {
    if (cmd.type !== 'addPage' && cmd.type !== 'replaceDoc' && cmd.page !== this.doc.activePage && cmd.page < this.doc.pages.length) {
      this.doc = { ...this.doc, activePage: cmd.page };
    }
    const ids = new Set(this.items.map((i) => i.id));
    this.selection = this.selection.filter((id) => ids.has(id));
    this.syncActiveInkColor(prevBg);
    this.markDoc({ kind: 'full' });
  }

  /**
   * 고른 항목 속성 바꾸기(색 키·Ctrl+휠). 바뀌는 항목이 없으면 명령을 쌓지 않는다.
   * @param {(item: Item) => Record<string, any> | null} fn  항목마다 바꿀 값(null = 건너뜀)
   */
  setAttrSelected(fn) {
    /** @type {Record<string, Record<string, any>>} */
    const prev = {};
    /** @type {Record<string, Record<string, any>>} */
    const next = {};
    /** @type {string[]} */
    const ids = [];
    const selSet = new Set(this.selection);
    for (const it of this.items) {
      if (!selSet.has(it.id)) continue;
      const patch = fn(it);
      if (!patch) continue;
      /** @type {Record<string, any>} */
      const before = {};
      for (const k of Object.keys(patch)) before[k] = /** @type {any} */ (it)[k];
      ids.push(it.id);
      prev[it.id] = before;
      next[it.id] = patch;
    }
    if (!ids.length) return false;
    const uniform = ids.every((id) => JSON.stringify(next[id]) === JSON.stringify(next[ids[0]]));
    this.push({ type: 'setAttr', page: this.doc.activePage, ids, patch: next[ids[0]], prev, ...(uniform ? {} : { next }) });
    return true;
  }

  nextId() {
    this.seq += 1;
    return `it-${this.seq}`;
  }

  syncIdCounters() {
    let max = 0;
    for (const p of this.doc.pages) for (const it of p.items) max = Math.max(max, idNumber(it.id));
    this.seq = Math.max(this.seq, max);
    this.pageSeq = Math.max(this.pageSeq, ...this.doc.pages.map((p) => idNumber(p.id)));
  }

  // ── 보기 ──

  /**
   * @param {ViewTransform} next
   */
  setView(next) {
    const v = clampView(next, this.viewport, this.doc.docSize);
    if (sameView(v, this.view)) return false;
    this.view = v;
    this.revs.view++;
    if (v.s <= 1 + EPS && this.tool === 'pan') this.tool = this.prevTool;
    return true;
  }

  /**
   * 화면 크기가 바뀌면 보기를 다시 가둔다.
   * @param {Size} size
   */
  setViewport(size) {
    if (size.w === this.viewport.w && size.h === this.viewport.h) return;
    this.viewport = { w: size.w, h: size.h };
    this.view = clampView(this.view, this.viewport, this.doc.docSize);
    this.revs.view++;
    this.notify();
  }

  /**
   * 확대 단계 한 칸(커서 고정점, 키 입력 — 바로 바뀐다). 휠 확대가 움직이는 중이면 그 목표에서 한 칸.
   * @param {1 | -1} dir
   * @param {{ x: number, y: number } | null} [at]
   */
  zoomStep(dir, at) {
    const base = this.zoomTarget ?? this.view.s;
    this.cancelZoomMotion();
    const next = nextZoomStep(base, dir, this.config.startZoom);
    if (Math.abs(next - this.view.s) < EPS) return false;
    const c = at ?? this.cursor ?? { x: this.viewport.w / 2, y: this.viewport.h / 2 };
    return this.setView(zoomAt(this.view, next, c, this.viewport, this.doc.docSize));
  }

  /**
   * 휠 확대 고정점: 마지막 휠 자리 → 커서 → 화면 가운데. 움직이는 동안 커서를 옮겨도 휠을 굴린 자리 아래 점이 제자리에 남는다
   * (Alt+2는 따라가기가 화면을 커서에 붙여 두므로 지금 커서가 곧 휠 자리 — 판서에는 따라가기가 없어 휠 자리를 쓴다).
   */
  zoomPivot() {
    return this.zoomAnchor ?? this.cursor ?? { x: this.viewport.w / 2, y: this.viewport.h / 2 };
  }

  /** 휠 확대 움직임을 그 자리에서 멈춘다(목표를 버린다). */
  cancelZoomMotion() {
    this.zoomTarget = null;
    this.zoomFirstTick = false;
    this.zoomAnchor = null;
  }

  /** 휠 확대 움직임이 닿을 보기(움직이는 중이 아니면 지금 보기). 상태는 바꾸지 않는다. */
  settledView() {
    if (this.zoomTarget == null) return this.view;
    return zoomAt(this.view, this.zoomTarget, this.zoomPivot(), this.viewport, this.doc.docSize);
  }

  /** 휠 확대 움직임을 목표 배율로 바로 끝낸다(Alt+2 복귀처럼 보기를 넘겨주기 전). */
  finishZoomMotion() {
    if (this.zoomTarget == null) return false;
    const v = this.settledView();
    this.cancelZoomMotion();
    return this.setView(v);
  }

  /**
   * 휠 확대 한 프레임(Alt+2 `step_view`의 배율 부분): 목표 배율로 로그 공간 지수 감쇠 + 커서 고정점.
   * @param {number} dtSec
   * @returns {boolean} 보기가 바뀌었는지
   */
  stepZoomMotion(dtSec) {
    const target = this.zoomTarget;
    if (target == null) return false;
    // 직전 rAF 이후 쉬었던 시간은 새 휠 모션의 진행 시간이 아니다.
    const dt = this.zoomFirstTick ? Math.min(dtSec, 1 / 60) : dtSec;
    this.zoomFirstTick = false;
    const pivot = this.zoomPivot();
    const snap = viewportScaleSnap(this.viewport, pivot, this.doc.scale);
    const next = advanceScale(this.view.s, target, dt, snap);
    const changed =
      Math.abs(next - this.view.s) >= EPS && this.setView(zoomAt(this.view, next, pivot, this.viewport, this.doc.docSize));
    if (next === target) {
      this.cancelZoomMotion();
      // 큰 화면에서는 서브픽셀까지 감쇠하는 동안 기존 쿨다운이 끝날 수 있다.
      // 확대 마지막 프레임에서 가장자리 자동 이동이 끼어들지 않도록 종료 시점부터 보호한다.
      this.edgePushCooldownMs = EDGE_PUSH_SUPPRESS_MS;
      this.cooldownLastTick = this.lastTick;
    }
    return changed;
  }

  /** @param {number} dir */
  changeWidth(dir) {
    if (this.selection.length) {
      const k = 1 / this.view.s;
      return this.setAttrSelected((it) => {
        if (it.kind === 'stroke' || it.kind === 'shape') {
          const width = Math.max(0.25, it.width + dir * k);
          if (Math.abs(width - it.width) < EPS) return null;
          /** @type {Record<string, any>} */
          const patch = { width };
          if (it.kind === 'shape' && it.shape === 'arrow') patch.headLen = Math.max(6 * k, width * ARROW_HEAD_MUL);
          return patch;
        }
        if (it.kind === 'text') {
          const fontSize = Math.max(4 * k, it.fontSize + dir * TEXT_SIZE_MUL * k);
          if (Math.abs(fontSize - it.fontSize) < EPS) return null;
          const sz = this.measureTextBox(it.text, fontSize, it.fontFamily, /** @type {any} */ (it).fontWeight, it.bgStyle);
          return { fontSize, w: sz.w, h: sz.h };
        }
        return null;
      });
    }
    const w = clamp(this.widthPx + dir, MIN_WIDTH_PX, DRAW_SETTING_MAX_PX);
    if (w === this.widthPx) return false;
    this.widthPx = w;
    this.revs.active++;
    return true;
  }

  edgePushInZone() {
    if (this.view.s <= 1 + EPS || this.tool === 'pan' || !this.cursor || this.editing) return false;
    const d = edgePushDelta(this.cursor, this.viewport, 16);
    return d.dx !== 0 || d.dy !== 0;
  }

  edgePushActive() {
    // 휠 확대가 움직이는 동안은 밀지 않는다(커서 고정점과 다투지 않게).
    return this.zoomTarget == null && this.edgePushCooldownMs <= 0 && this.edgePushInZone();
  }

  /**
   * 손 모드를 직전 쓰기/선택 도구로 되돌린다(shapeTool·selection 보존).
   * @param {{ swallow?: boolean }} [opts]
   */
  exitPanMode(opts = {}) {
    this.tool = this.prevTool === 'pan' ? 'pen' : this.prevTool;
    this.edgePushCooldownMs = EDGE_PUSH_SUPPRESS_MS;
    this.cooldownLastTick = null;
    if (opts.swallow) this.gesture = { kind: 'swallow' };
    this.revs.active++;
    this.notify();
  }

  // ── 도구 · 색 · 바탕 ──

  /** @param {InkTool} tool */
  setTool(tool) {
    this.finishStrokeBeforeSwitch();
    if (tool !== 'pan') {
      this.dropSuggestion();
      this.shapeTool = null;
    }
    if (tool !== 'select') this.stampMode = 'none';
    if (this.editing) this.commitText();
    if (tool !== 'select' && tool !== 'pan' && this.selection.length) this.selection = [];
    this.clearHover();
    if (tool === 'pan') {
      if (this.tool !== 'pan') this.prevTool = this.tool;
    } else {
      this.prevTool = tool;
    }
    this.tool = tool;
    if (tool === 'pen' || tool === 'marker' || tool === 'text') {
      this.syncActiveInkColor(this.background);
    } else {
      this.revs.active++;
    }
  }

  /**
   * 도구 막대 도형 도구('line' · 'rect' · 'ellipse' · 'arrow') 고르기(null이면 일반 펜).
   * @param {'line' | 'rect' | 'ellipse' | 'arrow' | null} shape
   */
  setShapeTool(shape) {
    this.setTool('pen');
    this.shapeTool = shape;
    this.revs.active++;
  }

  /** 지금 획에 적용할 도형 종류(수정 키가 도구 막대 선택보다 우선). */
  activeShapeKind() {
    return this.shapeKindFromMods() ?? (this.tool === 'pen' ? this.shapeTool : null);
  }

  /**
   * 굵기 직접 설정(1~MAX_WIDTH_PX 64 — 패널 도구별 범위 지원).
   * 판서 설정 `draw.width` 저장은 바깥(DrawOverlay)에서 DRAW_SETTING_MAX_PX(30)로 가둔다.
   * @param {number} px
   */
  setWidth(px) {
    if (!Number.isFinite(px)) return false;
    const w = clamp(px, MIN_WIDTH_PX, MAX_WIDTH_PX);
    const nextFontSize = (w * TEXT_SIZE_MUL) / this.view.s;
    let changed = Math.abs(w - this.widthPx) >= EPS;
    this.widthPx = w;
    if (this.editing) {
      if (Math.abs(this.editing.fontSize - nextFontSize) >= EPS) {
        this.editing = { ...this.editing, fontSize: nextFontSize };
        changed = true;
      }
    } else if (this.tool === 'text' && this.selection.length) {
      const updated = this.setAttrSelected((it) => {
        if (it.kind !== 'text' || Math.abs(it.fontSize - nextFontSize) < EPS) return null;
        const sz = this.measureTextBox(it.text, nextFontSize, it.fontFamily, /** @type {any} */ (it).fontWeight, it.bgStyle);
        return { fontSize: nextFontSize, w: sz.w, h: sz.h };
      });
      if (updated) changed = true;
    }
    if (!changed) return false;
    this.revs.active++;
    return true;
  }

  /**
   * 배경·도구 전환 시 사용자 원래 색을 오염시키지 않고 활성 잉크 색(`this.color`)을 동기화한다.
   * - 자동 전환 중 절대 `this.setColor()`를 호출하지 않으며 `editing.color` 원본도 건드리지 않는다.
   * @param {InkBackground} [prevBg]
   */
  syncActiveInkColor(prevBg = this.background) {
    const bg = this.background;
    if (prevBg === 'frame' && bg !== 'frame') {
      if (this.preBoardPenColor == null) this.preBoardPenColor = this.userPenColor;
      if (this.preBoardMarkerColor == null) this.preBoardMarkerColor = this.userMarkerColor;
      this.boardUserPenColor = null;
      this.boardUserMarkerColor = null;
    } else if (prevBg !== 'frame' && bg === 'frame') {
      if (this.preBoardPenColor != null) this.userPenColor = this.preBoardPenColor;
      if (this.preBoardMarkerColor != null) this.userMarkerColor = this.preBoardMarkerColor;
      this.preBoardPenColor = null;
      this.preBoardMarkerColor = null;
      this.boardUserPenColor = null;
      this.boardUserMarkerColor = null;
    }

    if (bg === 'frame') {
      this.color = this.tool === 'marker' ? this.userMarkerColor : this.userPenColor;
    } else {
      const picked = pickSmartInkColor({
        background: bg,
        tool: this.tool,
        userPenColor: this.config.autoInkColor ? this.boardUserPenColor : (this.boardUserPenColor ?? this.userPenColor),
        userMarkerColor: this.config.autoInkColor ? this.boardUserMarkerColor : (this.boardUserMarkerColor ?? this.userMarkerColor),
        drawColor: this.userPenColor,
        autoInkColor: this.config.autoInkColor,
      });
      this.color = picked.color;
    }
    this.revs.active++;
  }

  /** @param {InkColor} color */
  setColor(color) {
    this.hasUserColorInput = true;
    if (this.background === 'frame') {
      if (this.tool === 'marker') this.userMarkerColor = color;
      else this.userPenColor = color;
    } else {
      if (this.tool === 'marker') this.boardUserMarkerColor = color;
      else this.boardUserPenColor = color;
    }
    this.color = color;
    if (this.editing) this.editing = { ...this.editing, color };
    if (this.selection.length) this.setAttrSelected((it) => (it.kind !== 'mosaic' && it.color !== color ? { color } : null));
    this.revs.active++;
  }

  /**
   * 바탕 전환 공통 내부 처리 — Undo 스택엔 `setBg` 1건만 쌓고 색 상태 기계를 동기화한다.
   * @param {InkBackground} next
   * @param {boolean} notify
   */
  _applyBackground(next, notify) {
    if (this.doc.mode === 'board' && next === 'frame') return false;
    const cur = this.background;
    if (next === cur) return false;
    if (next !== 'frame') {
      if (isLightBoard(next)) this.config.lastLightTemplate = /** @type {import('./boardTemplates.js').BoardTemplateId} */ (next);
      else this.config.lastDarkTemplate = /** @type {import('./boardTemplates.js').BoardTemplateId} */ (next);
    }
    this.push({ type: 'setBg', page: this.doc.activePage, before: cur, after: next });
    this.syncActiveInkColor(cur);
    if (next !== 'frame') {
      this.outbox.push({ type: 'boardChanged', templateId: /** @type {import('./boardTemplates.js').BoardTemplateId} */ (next) });
    }
    if (notify) this.notify();
    return true;
  }

  /**
   * 바탕 직접 전환('frame' · 10종 템플릿 · 레거시 'white'/'black').
   * @param {InkBackground | string} target
   */
  setBackground(target) {
    if (!isKnownBackground(target)) return false;
    const next = normalizeBackgroundId(target);
    return this._applyBackground(next, true);
  }

  /**
   * W/K: 판서 중엔 밝은/어두운 칠판 ↔ 원래 화면 토글, 칠판(Alt+3)에선 같은 톤 5종 순환 또는 반대 톤 전환.
   * @param {'white' | 'black' | 'light' | 'dark'} target
   */
  toggleBackground(target) {
    const tone = target === 'black' || target === 'dark' ? 'dark' : 'light';
    const cur = this.background;
    /** @type {InkBackground} */
    let next;
    if (this.doc.mode === 'board') {
      const sameTone = cur !== 'frame' && (tone === 'light') === isLightBoard(cur);
      next = sameTone
        ? cycleBoardByTone(cur, tone).id
        : tone === 'light'
          ? this.config.lastLightTemplate
          : this.config.lastDarkTemplate;
    } else {
      const onTargetTone = isBoardBackground(cur) && (tone === 'light') === isLightBoard(cur);
      next = onTargetTone ? 'frame' : tone === 'light' ? this.config.lastLightTemplate : this.config.lastDarkTemplate;
    }
    return this._applyBackground(next, false);
  }

  /** 칠판 새 장(R-BOARD-2 · #18) — 현재 페이지 템플릿을 물려받는다. */
  addPage() {
    this.finishStrokeBeforeSwitch();
    const prevBg = this.background;
    if (this.editing) this.commitText();
    this.pageSeq += 1;
    const index = this.doc.activePage + 1;
    const page = { id: `page-${this.pageSeq}`, background: this.background, items: [] };
    this.selection = [];
    if (this.hidden.size) {
      this.hidden = new Set();
      this.revs.hidden++;
    }
    this.push({ type: 'addPage', index, page });
    this.syncActiveInkColor(prevBg);
  }

  /** @param {number} index */
  gotoPage(index) {
    if (index < 0 || index >= this.doc.pages.length || index === this.doc.activePage) return false;
    this.finishStrokeBeforeSwitch();
    const prevBg = this.background;
    if (this.editing) this.commitText();
    this.dropSuggestion();
    this.doc = { ...this.doc, activePage: index };
    this.selection = [];
    if (this.hidden.size) {
      this.hidden = new Set();
      this.revs.hidden++;
    }
    this.syncActiveInkColor(prevBg);
    this.markDoc({ kind: 'full' });
    return true;
  }

  /** 칠판 다음 쪽(마지막 쪽이면 빈 칠판 새 쪽). */
  nextBoardPage() {
    if (this.doc.mode !== 'board') return false;
    if (this.doc.activePage < this.doc.pages.length - 1) {
      return this.gotoPage(this.doc.activePage + 1);
    }
    this.addPage();
    return true;
  }

  /** 칠판 이전 쪽. */
  prevBoardPage() {
    if (this.doc.mode !== 'board') return false;
    return this.gotoPage(this.doc.activePage - 1);
  }

  // ── 글자(T) ──

  /**
   * @param {number} dx
   * @param {number} dy
   */
  openText(dx, dy) {
    this.clearHover();
    this.editing = {
      id: null,
      x: dx,
      y: dy,
      text: '',
      color: this.color,
      fontSize: (this.widthPx * TEXT_SIZE_MUL) / this.view.s,
      fontFamily: DEFAULT_FONT_FAMILY,
      align: this.textAlign,
      bgStyle: this.textBgStyle,
    };
    this.revs.active++;
  }

  /**
   * 글자 다시 고치기(고르기·글자 도구 더블클릭 / Enter / 편집 버튼).
   * @param {string} id
   */
  editTextItem(id) {
    const it = this.items.find((i) => i.id === id);
    if (!it || it.kind !== 'text') return false;
    this.clearHover();
    const fontWeight = /** @type {any} */ (it).fontWeight;
    const align = normalizeTextAlign(it.align);
    const bgStyle = normalizeTextBgStyle(it.bgStyle);
    this.editing = {
      id,
      x: it.x,
      y: it.y,
      text: it.text,
      color: it.color,
      fontSize: it.fontSize,
      fontFamily: it.fontFamily,
      ...(fontWeight != null ? { fontWeight } : {}),
      align,
      bgStyle,
    };
    this.hidden = new Set([id]);
    this.revs.hidden++;
    this.revs.active++;
    return true;
  }

  /** @param {string} value */
  textInput(value) {
    if (!this.editing) return;
    this.editing = { ...this.editing, text: value };
    this.revs.active++;
    this.notify();
  }

  /**
   * 편집 중인 글상자 위치 이동(문서 좌표 Δ). 입력·IME 조합을 깨지 않는다.
   * @param {number} dx
   * @param {number} dy
   */
  moveEditing(dx, dy) {
    if (!this.editing || (!Number.isFinite(dx) && !Number.isFinite(dy))) return false;
    const nx = this.editing.x + (Number.isFinite(dx) ? dx : 0);
    const ny = this.editing.y + (Number.isFinite(dy) ? dy : 0);
    if (Math.abs(nx - this.editing.x) < EPS && Math.abs(ny - this.editing.y) < EPS) return false;
    this.editing = { ...this.editing, x: nx, y: ny };
    this.revs.active++;
    return true;
  }

  /**
   * 편집 중인 글상자 좌표를 직접 지정(문서 좌표).
   * @param {number} x
   * @param {number} y
   */
  setEditingPosition(x, y) {
    if (!this.editing || !Number.isFinite(x) || !Number.isFinite(y)) return false;
    if (Math.abs(x - this.editing.x) < EPS && Math.abs(y - this.editing.y) < EPS) return false;
    this.editing = { ...this.editing, x, y };
    this.revs.active++;
    return true;
  }

  /**
   * 글자 정렬 변경 — 편집 중이면 editing에, 선택 중이면 선택된 텍스트 항목에(Undo 가능) 반영하고 기본값으로 기억한다.
   * @param {'left' | 'center' | 'right'} align
   */
  setTextAlign(align) {
    const next = normalizeTextAlign(align);
    this.textAlign = next;
    if (this.editing) {
      if (normalizeTextAlign(this.editing.align) === next) return false;
      this.editing = { ...this.editing, align: next };
      this.revs.active++;
      return true;
    }
    if (this.selection.length) {
      const updated = this.setAttrSelected((it) => {
        if (it.kind !== 'text' || normalizeTextAlign(it.align) === next) return null;
        return { align: next };
      });
      if (updated) this.revs.active++;
      return updated;
    }
    return false;
  }

  /**
   * 글자 배경 스타일('none' | 'outline' | 'badge') 변경 — 배지 토글 시 패딩 차이만큼 좌표를 보정해 글자 본문이 튀지 않게 한다.
   * @param {'none' | 'outline' | 'badge'} bgStyle
   */
  setTextBgStyle(bgStyle) {
    const next = normalizeTextBgStyle(bgStyle);
    this.textBgStyle = next;
    if (this.editing) {
      const prev = normalizeTextBgStyle(this.editing.bgStyle);
      if (prev === next) return false;
      const fs = this.editing.fontSize;
      const prevPad = textBoxMetrics(fs, fs * TEXT_LINE_HEIGHT, fs, prev);
      const nextPad = textBoxMetrics(fs, fs * TEXT_LINE_HEIGHT, fs, next);
      this.editing = {
        ...this.editing,
        bgStyle: next,
        x: this.editing.x + (prevPad.padX - nextPad.padX),
        y: this.editing.y + (prevPad.padY - nextPad.padY),
      };
      this.revs.active++;
      return true;
    }
    if (this.selection.length) {
      const updated = this.setAttrSelected((it) => {
        if (it.kind !== 'text') return null;
        const prev = normalizeTextBgStyle(it.bgStyle);
        if (prev === next) return null;
        const prevSz = this.measureTextBox(it.text, it.fontSize, it.fontFamily, /** @type {any} */ (it).fontWeight, prev);
        const nextSz = this.measureTextBox(it.text, it.fontSize, it.fontFamily, /** @type {any} */ (it).fontWeight, next);
        return {
          bgStyle: next,
          x: it.x + (prevSz.padX - nextSz.padX),
          y: it.y + (prevSz.padY - nextSz.padY),
          w: nextSz.w,
          h: nextSz.h,
        };
      });
      if (updated) this.revs.active++;
      return updated;
    }
    return false;
  }

  /**
   * 글꼴·굵기 변경 — 편집 중이면 editing에, 선택 중이면 선택된 텍스트 항목에(Undo 가능) 반영한다.
   * @param {string} fontFamily
   * @param {number} [fontWeight]
   */
  setTextFont(fontFamily, fontWeight = undefined) {
    if (!fontFamily) return false;
    if (this.editing) {
      const curW = /** @type {any} */ (this.editing).fontWeight;
      const nextW = fontWeight !== undefined ? fontWeight : curW;
      if (this.editing.fontFamily === fontFamily && curW === nextW) return false;
      this.editing = {
        ...this.editing,
        fontFamily,
        ...(nextW !== undefined ? { fontWeight: nextW } : {}),
      };
      this.revs.active++;
      return true;
    }
    if (this.selection.length) {
      const updated = this.setAttrSelected((it) => {
        if (it.kind !== 'text') return null;
        const prevW = /** @type {any} */ (it).fontWeight;
        const nextW = fontWeight !== undefined ? fontWeight : prevW;
        if (it.fontFamily === fontFamily && prevW === nextW) return null;
        const sz = this.measureTextBox(it.text, it.fontSize, fontFamily, nextW, it.bgStyle);
        /** @type {Record<string, any>} */
        const patch = { fontFamily, w: sz.w, h: sz.h };
        if (nextW !== undefined) patch.fontWeight = nextW;
        return patch;
      });
      if (updated) this.revs.active++;
      return updated;
    }
    return false;
  }

  /** 선택된 항목 삭제(Undo 가능한 단일 remove 명령). */
  deleteSelected() {
    if (!this.selection.length) return false;
    const ids = new Set(this.selection);
    const entries = this.items.map((item, index) => ({ index, item })).filter((e) => ids.has(e.item.id));
    if (!entries.length) {
      this.selection = [];
      this.revs.active++;
      return false;
    }
    this.selection = [];
    this.clearHover();
    this.push({ type: 'remove', page: this.doc.activePage, entries });
    this.revs.active++;
    return true;
  }

  /**
   * 선택된 항목 복제(살짝 비켜서 배치하고 복제본을 선택).
   * @param {number} [offsetCssX=20]
   * @param {number} [offsetCssY=20]
   */
  duplicateSelected(offsetCssX = 20, offsetCssY = 20) {
    if (!this.selection.length) return false;
    const ids = new Set(this.selection);
    const dx = offsetCssX / this.view.s;
    const dy = offsetCssY / this.view.s;
    const page = this.doc.activePage;
    /** @type {string[]} */
    const nextSel = [];
    for (const it of this.items) {
      if (!ids.has(it.id)) continue;
      const cloned = translateItem({ ...it, id: this.nextId() }, dx, dy);
      this.push({ type: 'add', page, item: cloned });
      nextSel.push(cloned.id);
    }
    if (!nextSel.length) return false;
    this.selection = nextSel;
    this.clearHover();
    this.revs.active++;
    return true;
  }

  /**
   * 선택된 항목 미세 이동(문서 좌표 Δ, Undo 가능한 move 명령).
   * @param {number} dx
   * @param {number} dy
   */
  nudgeSelected(dx, dy) {
    if (!this.selection.length || (Math.abs(dx) < EPS && Math.abs(dy) < EPS)) return false;
    const ids = this.selection.slice();
    this.push({ type: 'move', page: this.doc.activePage, ids, dx, dy });
    this.revs.active++;
    return true;
  }

  /** 글자 입력 끝(Esc·Ctrl+Enter·바깥 클릭). 빈 글자는 만들지 않는다. */
  commitText() {
    const e = this.editing;
    if (!e) return false;
    this.editing = null;
    if (this.hidden.size) {
      this.hidden = new Set();
      this.revs.hidden++;
    }
    this.revs.active++;
    const blank = e.text.trim() === '';
    const page = this.doc.activePage;
    if (e.id) {
      const index = this.items.findIndex((i) => i.id === e.id);
      const it = this.items[index];
      if (!it || it.kind !== 'text') return false;
      if (blank) {
        this.selection = this.selection.filter((id) => id !== it.id);
        this.push({ type: 'remove', page, entries: [{ index, item: it }] });
        return true;
      }
      const prevFamily = it.fontFamily;
      const nextFamily = e.fontFamily || prevFamily;
      const prevSize = it.fontSize;
      const nextSize = Number.isFinite(e.fontSize) && e.fontSize > 0 ? e.fontSize : prevSize;
      const prevWeight = /** @type {any} */ (it).fontWeight;
      const rawNextWeight = /** @type {any} */ (e).fontWeight;
      const nextWeight = rawNextWeight !== undefined ? rawNextWeight : prevWeight;
      const prevAlign = normalizeTextAlign(it.align);
      const nextAlign = e.align !== undefined ? normalizeTextAlign(e.align) : prevAlign;
      const prevBgStyle = normalizeTextBgStyle(it.bgStyle);
      const nextBgStyle = e.bgStyle !== undefined ? normalizeTextBgStyle(e.bgStyle) : prevBgStyle;
      const nextX = Number.isFinite(e.x) ? e.x : it.x;
      const nextY = Number.isFinite(e.y) ? e.y : it.y;
      if (
        it.text === e.text &&
        it.color === e.color &&
        prevFamily === nextFamily &&
        prevSize === nextSize &&
        prevWeight === nextWeight &&
        prevAlign === nextAlign &&
        prevBgStyle === nextBgStyle &&
        Math.abs(it.x - nextX) < EPS &&
        Math.abs(it.y - nextY) < EPS
      ) {
        return false;
      }
      const sz = this.measureTextBox(e.text, nextSize, nextFamily, nextWeight, nextBgStyle);
      /** @type {Record<string, any>} */
      const patch = { text: e.text, color: e.color, fontFamily: nextFamily, fontSize: nextSize, x: nextX, y: nextY, w: sz.w, h: sz.h };
      /** @type {Record<string, any>} */
      const prev = { text: it.text, color: it.color, fontFamily: prevFamily, fontSize: prevSize, x: it.x, y: it.y, w: it.w, h: it.h };
      if (nextWeight !== undefined || prevWeight !== undefined) {
        patch.fontWeight = nextWeight;
        prev.fontWeight = prevWeight;
      }
      if (nextAlign !== prevAlign || it.align !== undefined) {
        patch.align = nextAlign;
        prev.align = it.align;
      }
      if (nextBgStyle !== prevBgStyle || it.bgStyle !== undefined) {
        patch.bgStyle = nextBgStyle;
        prev.bgStyle = it.bgStyle;
      }
      this.push({
        type: 'setAttr',
        page,
        ids: [it.id],
        patch,
        prev: { [it.id]: prev },
      });
      return true;
    }
    if (blank) return false;
    const fontWeight = /** @type {any} */ (e).fontWeight;
    const align = normalizeTextAlign(e.align);
    const bgStyle = normalizeTextBgStyle(e.bgStyle);
    const sz = this.measureTextBox(e.text, e.fontSize, e.fontFamily, fontWeight, bgStyle);
    /** @type {TextItem} */
    const item = withBBox({
      id: this.nextId(),
      kind: 'text',
      color: e.color,
      fontFamily: e.fontFamily,
      ...(fontWeight != null ? { fontWeight } : {}),
      ...(align !== 'left' ? { align } : {}),
      ...(bgStyle !== 'none' ? { bgStyle } : {}),
      fontSize: e.fontSize,
      x: e.x,
      y: e.y,
      w: sz.w,
      h: sz.h,
      text: e.text,
    });
    this.push({ type: 'add', page, item });
    return true;
  }

  compositionStart() {
    this.ime.start();
  }

  /** @param {number} t */
  compositionEnd(t) {
    this.ime.end(t);
  }

  // ── 포인터 ──

  /**
   * @param {PointerSample} e
   */
  updateMods(e) {
    const primary = this.platform === 'macos' ? Boolean(e.metaKey) : Boolean(e.ctrlKey);
    const changed = this.mods.shift !== Boolean(e.shiftKey) || this.mods.ctrl !== primary || this.mods.alt !== Boolean(e.altKey);
    this.mods.shift = Boolean(e.shiftKey);
    this.mods.ctrl = primary;
    this.mods.alt = Boolean(e.altKey);
    return changed;
  }

  /** 지금 수정 키로 정한 임시 도형(없으면 손그림). */
  shapeKindFromMods() {
    const { shift, ctrl, tab } = this.mods;
    if (tab) return 'ellipse';
    if (ctrl && shift) return 'arrow';
    if (ctrl) return 'rect';
    if (shift) return 'line';
    return null;
  }

  /**
   * @param {PointerSample} e
   */
  docPoint(e) {
    const d = viewToDoc(e.x, e.y, this.view);
    return { x: d.dx, y: d.dy };
  }

  /**
   * @param {PointerSample} e
   */
  pressureOf(e) {
    if (e.pointerType === 'pen' && typeof e.pressure === 'number' && e.pressure > 0) return clamp(e.pressure, 0, 1);
    return 0.5;
  }

  /**
   * 요소(ElementItem) 배치: 현재 확대 배율에 맞춰 화면 목표 크기(defaultSizePx / view.s)로 배치하고 select 상태 전환.
   * @param {Record<string, any>} spec
   * @param {{ x?: number, y?: number, docPoint?: { x: number, y: number }, keepStampMode?: boolean }} [pos]
   */
  placeElement(spec, pos = {}) {
    if (this.editing) this.commitText();
    this.cancelGesture();
    const s = Math.max(0.25, this.view.s);
    const c = pos?.docPoint
      ? pos.docPoint
      : typeof pos?.x === 'number' && typeof pos?.y === 'number'
        ? this.docPoint({ x: pos.x, y: pos.y })
        : this.docPoint({ x: this.viewport.w / 2, y: this.viewport.h / 2 });
    const rawAspect = spec.aspectRatio ?? spec.defaultAspect ?? 1;
    const aspectRatio = Number.isFinite(rawAspect) && rawAspect > EPS ? rawAspect : 1;
    const targetPx = Number.isFinite(spec.defaultSizePx) && spec.defaultSizePx > 0 ? spec.defaultSizePx : 72;
    const docW = Math.max(12 / s, targetPx / s);
    const docH = Math.max(12 / s, docW / aspectRatio);
    const item = /** @type {ElementItem} */ (
      withBBox({
        id: this.nextId(),
        kind: 'element',
        elementId: String(spec.elementId ?? spec.id ?? 'parametric:num-circled'),
        assetKind: spec.assetKind ?? 'parametric',
        ...(spec.assetRef ? { assetRef: String(spec.assetRef) } : {}),
        ...(spec.params ? { params: cloneJsonValue(spec.params) } : {}),
        x: c.x - docW / 2,
        y: c.y - docH / 2,
        w: docW,
        h: docH,
        aspectRatio,
        recolorable: Boolean(spec.recolorable),
        ...(spec.recolorable ? { color: spec.color ?? this.color } : {}),
        ...(spec.attribution?.requiresUserAttribution || spec.requiresUserAttribution || spec.requiresAttribution
          ? {
              requiresAttribution: true,
              attributionText: String(
                spec.attributionText
                  || (spec.attribution
                    ? `${spec.attribution.author} (${spec.attribution.spdx}, ${spec.attribution.sourceUrl})`
                    : ''),
              ),
              ...(spec.attribution ? { attribution: cloneJsonValue(spec.attribution) } : {}),
            }
          : {}),
        opacity: Number.isFinite(spec.opacity) ? clamp(spec.opacity, 0.1, 1) : 1,
      })
    );
    this.push({ type: 'add', page: this.doc.activePage, item });
    this.tool = 'select';
    this.shapeTool = null;
    if (!pos?.keepStampMode) this.stampMode = 'none';
    this.selection = [item.id];
    this.clearHover();
    this.revs.active++;
    this.notify();
    return item;
  }

  /** @param {number} [startNum] */
  resetStampCounter(startNum = 1) {
    this.stampCounter = Math.max(1, Math.min(999, Math.round(Number(startNum) || 1)));
    this.revs.active++;
    this.notify();
  }

  /** @param {{ mode?: 'none' | 'number' | 'check', format?: string, style?: string, checkVariant?: string }} patch */
  setStampConfig(patch) {
    if (patch.mode) {
      this.stampMode = patch.mode;
      if (patch.mode !== 'none') {
        this.tool = 'select';
        this.selection = [];
      }
    }
    if (patch.format) this.stampFormat = patch.format;
    if (patch.style) this.stampStyle = patch.style;
    if (patch.checkVariant) this.checkVariant = patch.checkVariant;
    this.revs.active++;
    this.notify();
  }

  /** @param {{ x?: number, y?: number, docPoint?: { x: number, y: number } }} [pos] */
  stampNextNumber(pos = {}) {
    const n = this.stampCounter;
    const text = formatStampText(n, this.stampFormat);
    const wide = text.length >= 4 || this.stampFormat === 'step' || this.stampStyle === 'ribbon';
    const item = this.placeElement(
      {
        elementId: 'parametric:badge-num',
        assetKind: 'parametric',
        defaultSizePx: wide ? 104 : 52,
        defaultAspect: wide ? 2.1 : 1,
        recolorable: true,
        params: { tpl: 'badge-num', number: n, text, format: this.stampFormat, style: this.stampStyle },
      },
      { ...pos, keepStampMode: true },
    );
    this.stampCounter = n + 1;
    this.stampMode = 'number';
    this.revs.active++;
    this.notify();
    return item;
  }

  /** @param {{ x?: number, y?: number, docPoint?: { x: number, y: number } }} [pos] */
  stampCheck(pos = {}) {
    const variant = this.checkVariant || 'check';
    const symbol = CHECK_STAMP_SYMBOLS[variant] ?? '✔';
    const item = this.placeElement(
      {
        elementId: `parametric:stamp-${variant}`,
        assetKind: 'parametric',
        defaultSizePx: 54,
        defaultAspect: 1,
        recolorable: true,
        params: { tpl: 'stamp-mark', variant, symbol, filled: true },
      },
      { ...pos, keepStampMode: true },
    );
    this.stampMode = 'check';
    this.revs.active++;
    this.notify();
    return item;
  }

  /** @param {'front' | 'back'} dir */
  reorderSelected(dir) {
    if (!this.selection.length) return false;
    const selSet = new Set(this.selection);
    const items = this.items;
    const selected = items.filter((it) => selSet.has(it.id));
    const others = items.filter((it) => !selSet.has(it.id));
    if (!selected.length) return false;
    const nextItems = dir === 'front' ? [...others, ...selected] : [...selected, ...others];
    const unchanged = nextItems.every((it, idx) => it.id === items[idx]?.id);
    if (unchanged) return false;
    const before = { pages: this.doc.pages.map((p) => ({ ...p, items: p.items.slice() })), activePage: this.doc.activePage };
    const afterPages = this.doc.pages.map((p, idx) => (idx === this.doc.activePage ? { ...p, items: nextItems } : { ...p, items: p.items.slice() }));
    this.push({ type: 'replaceDoc', before, after: { pages: afterPages, activePage: this.doc.activePage } });
    this.notify();
    return true;
  }

  /**
   * 단일 요소(ElementItem)의 색상·투명도·L1 파라메트릭 속성을 Undo/Redo 가능하게 갱신한다.
   * @param {string} id
   * @param {{ color?: string, opacity?: number, params?: Record<string, any> }} patch
   */
  updateElementProps(id, patch) {
    const it = this.items.find((x) => x.id === id && x.kind === 'element');
    if (!it || !patch || typeof patch !== 'object') return false;
    /** @type {Record<string, any>} */
    const prev = {};
    /** @type {Record<string, any>} */
    const next = {};
    if (patch.color !== undefined) {
      prev.color = it.color;
      next.color = patch.color;
    }
    if (patch.opacity !== undefined) {
      prev.opacity = it.opacity ?? 1;
      const rawOp = Number(patch.opacity);
      next.opacity = Number.isFinite(rawOp) ? clamp(rawOp, 0.1, 1) : 1;
    }
    if (patch.params !== undefined) {
      prev.params = cloneJsonValue(it.params ?? {});
      next.params = cloneJsonValue(patch.params ?? {});
    }
    if (!Object.keys(next).length) return false;
    this.push({
      type: 'setAttr',
      page: this.doc.activePage,
      ids: [id],
      prev: { [id]: prev },
      next: { [id]: next },
      patch: next,
    });
    this.revs.active++;
    this.notify();
    return true;
  }

  /**
   * @param {PointerSample} e
   * @returns {InkEffect[]}
   */
  pointerDown(e) {
    this.cursor = { x: e.x, y: e.y };
    this.updateMods(e);
    /** @type {InkEffect[]} */
    const fx = [];
    const button = e.button ?? 0;
    const isPenEraser = button === 5 || (e.pointerType === 'pen' && ((e.buttons ?? 0) & 32) !== 0 && (button === 0 || button === 5));
    if (this.gesture) {
      if (this.gesture.kind === 'swallow') {
        this.gesture = null;
      } else if (button === 2) {
        if (e.buttons != null && (e.buttons & 1) === 0) {
          // 놓친 pointerup: 그린 획은 버리지 않고 마지막으로 그린 점에서 확정한다
          fx.push(...this.finishGesture(e, { appendLast: false }));
        } else {
          return fx;
        }
      } else if (button === 0 || isPenEraser) {
        // 놓친 pointerup: 새로 누른 지점까지 선을 잇지 않고 마지막으로 그린 점에서 확정한다
        fx.push(...this.finishGesture(e, { appendLast: false }));
      } else {
        return fx;
      }
    }
    if (button === 2) {
      fx.push(...this.rightClick());
      this.notify();
      return [...fx, ...this.takeEffects()];
    }
    if (button !== 0 && !isPenEraser) return fx;
    this.dropSuggestion(); // 새 획 시작 = 제안 버림
    if (this.editing) {
      this.commitText();
      this.gesture = { kind: 'swallow' };
      this.notify();
      return [...fx, ...this.takeEffects()];
    }
    if (this.tool === 'pan') {
      this.exitPanMode({ swallow: true });
      return [...fx, ...this.takeEffects()];
    }
    const d = this.docPoint(e);
    if (isPenEraser) this.startErase(d);
    else if (this.tool === 'select' && this.stampMode === 'number') {
      this.stampNextNumber({ docPoint: d });
      this.gesture = { kind: 'swallow', button };
      this.notify();
      return [...fx, ...this.takeEffects()];
    } else if (this.tool === 'select' && this.stampMode === 'check') {
      this.stampCheck({ docPoint: d });
      this.gesture = { kind: 'swallow', button };
      this.notify();
      return [...fx, ...this.takeEffects()];
    } else if (this.tool === 'pen' || this.tool === 'marker') this.startDraw(e, d);
    else if (this.tool === 'eraser') this.startErase(d);
    else if (this.tool === 'select') this.startSelect(e, d);
    else if (this.tool === 'text') this.startTextToolPointerDown(e, d);
    if (this.gesture) this.gesture.button = button;
    this.notify();
    return [...fx, ...this.takeEffects()];
  }

  /**
   * 글자 도구 포인터 다운 — 모서리 핸들 리사이즈 · 기존 글자 선택/이동(Alt=복제) · 빈 공간 해제/새 글자.
   * @param {PointerSample} e
   * @param {{ x: number, y: number }} d
   */
  startTextToolPointerDown(e, d) {
    const s = this.view.s;
    const box = this.selectionBox();
    if (box && this.selection.length === 1) {
      const handle = hitHandle(box, d.x, d.y, HANDLE_RADIUS_PX / s);
      const it = this.items.find((i) => i.id === this.selection[0]);
      if (handle && it?.kind === 'text') {
        const before = itemGeomRect(it);
        const fixed = {
          x: handle === 'nw' || handle === 'sw' ? before.x + before.w : before.x,
          y: handle === 'nw' || handle === 'ne' ? before.y + before.h : before.y,
        };
        this.hoveredHandle = handle;
        this.gesture = { kind: 'resize', id: it.id, handle, before, fixed, after: null, fontBefore: it.fontSize };
        this.revs.active++;
        return;
      }
    }
    const idx = topTextItemAt(this.items, d.x, d.y, SELECT_TOLERANCE_PX / s);
    if (idx >= 0) {
      const it = this.items[idx];
      this.selection = [it.id];
      this.hoveredTextId = it.id;
      this.hoveredHandle = null;
      this.gesture = { kind: 'move', start: d, dx: 0, dy: 0, ids: [it.id], moved: false, duplicate: Boolean(e.altKey) };
      this.revs.active++;
      return;
    }
    if (this.selection.length > 0) {
      this.selection = [];
      this.clearHover();
      this.gesture = { kind: 'swallow' };
      this.revs.active++;
      return;
    }
    this.openText(d.x, d.y);
    this.gesture = { kind: 'swallow' };
  }

  /** @returns {InkEffect[]} */
  rightClick() {
    if (this.config.zoomLinked) {
      if (this.editing) {
        this.editing = null;
        if (this.hidden.size) {
          this.hidden = new Set();
          this.revs.hidden++;
        }
        this.revs.active++;
      }
      // 휠 확대가 움직이는 중이면 목표 배율로 끝내고 넘긴다(Alt+2가 마지막 휠 배율에서 이어받게).
      this.finishZoomMotion();
      return [{ type: 'returnToZoom', view: { ...this.view } }];
    }
    if (this.editing) this.commitText();
    if (this.view.s > 1 + EPS && this.config.rightClickPan) {
      if (this.tool === 'pan') this.exitPanMode({ swallow: false });
      else this.setTool('pan');
      return [];
    }
    return [{ type: 'exit', reason: 'rightClick' }];
  }

  /**
   * @param {PointerSample} e
   * @param {boolean} [emitNotify=true]
   * @returns {InkEffect[]}
   */
  pointerMove(e, emitNotify = true) {
    const prev = this.cursor;
    this.cursor = { x: e.x, y: e.y };
    const modsChanged = this.updateMods(e);
    if (this.tool === 'pan' && prev) {
      if (this.setView(panBy(this.view, e.x - prev.x, e.y - prev.y, this.viewport, this.doc.docSize)) && emitNotify) this.notify();
      return [];
    }
    const g = this.gesture;
    if (!g) {
      if (this.updateTextHover(this.docPoint(e)) && emitNotify) this.notify();
      return [];
    }
    const d = this.docPoint(e);
    if (g.kind === 'draw') this.addDrawSample(e, d);
    else if (g.kind === 'erase') this.eraseTo(d);
    else if (g.kind === 'move') {
      g.dx = d.x - g.start.x;
      g.dy = d.y - g.start.y;
      if (!g.moved && Math.hypot(g.dx, g.dy) * this.view.s >= 1) {
        g.moved = true;
        if (!g.duplicate) {
          this.hidden = new Set(g.ids);
          this.revs.hidden++;
        }
      }
      this.revs.active++;
    } else if (g.kind === 'resize') this.updateResize(d);
    else if (g.kind === 'marquee') {
      g.end = d;
      this.revs.active++;
    } else if (modsChanged) this.revs.active++;
    if (emitNotify) this.notify();
    return [];
  }

  /**
   * coalesced 포인터 샘플 배치를 한 번에 적용하고 마지막에 notify()를 1회만 호출한다.
   * @param {ReadonlyArray<PointerSample>} samples
   * @returns {InkEffect[]}
   */
  pointerMoveBatch(samples) {
    if (!samples || samples.length === 0) return [];
    const prevViewRev = this.revs.view;
    const prevActiveRev = this.revs.active;
    const prevDocRev = this.revs.doc;
    const prevHiddenRev = this.revs.hidden;
    if (!this.gesture && this.tool !== 'pan') {
      this.pointerMove(samples[samples.length - 1], false);
    } else {
      for (let i = 0; i < samples.length; i++) {
        this.pointerMove(samples[i], false);
      }
    }
    if (
      this.gesture ||
      this.revs.view !== prevViewRev ||
      this.revs.active !== prevActiveRev ||
      this.revs.doc !== prevDocRev ||
      this.revs.hidden !== prevHiddenRev
    ) {
      this.notify();
    }
    return [];
  }

  /**
   * @param {PointerSample} e
   * @param {{ appendLast?: boolean }} [opts]  appendLast=false면 e 위치를 획에 더하지 않는다(놓친 pointerup 자동 복구)
   * @returns {InkEffect[]}
   */
  pointerUp(e, opts = {}) {
    this.cursor = { x: e.x, y: e.y };
    this.updateMods(e);
    if (!this.gesture) return this.takeEffects();
    const startBtn = this.gesture.button ?? 0;
    if (e.button != null && e.button !== startBtn && this.gesture.kind !== 'swallow') {
      return this.takeEffects();
    }
    const fx = this.finishGesture(e, opts);
    this.notify();
    return [...this.takeEffects(), ...fx];
  }

  /** 포인터가 창을 떠남 — 가장자리 밀기 멈춤 · 호버 해제. */
  pointerLeave() {
    this.cursor = null;
    if (this.clearHover()) this.notify();
  }

  /** 포인터 취소 — 그리던 것을 버린다. */
  pointerCancel() {
    this.cancelGesture();
    this.notify();
    return this.takeEffects();
  }

  /**
   * 포인터 캡처 상실 — 그리기·지우개 제스처는 마지막 표본까지 확정하고,
   * 선택 이동·크기 조절·범위 선택 제스처는 취소한다.
   * @returns {InkEffect[]}
   */
  pointerCaptureLost() {
    const g = this.gesture;
    if (!g) return this.takeEffects();
    if (g.kind === 'draw' || g.kind === 'erase') {
      const live = this.mods;
      if (g.kind === 'draw' && g.sampleMods) this.mods = { ...g.sampleMods };
      /** @type {InkEffect[]} */
      let fx = [];
      try {
        fx = this.finishGesture(undefined, { appendLast: false });
      } finally {
        this.mods = live;
      }
      this.notify();
      return [...this.takeEffects(), ...fx];
    }
    this.cancelGesture();
    this.notify();
    return this.takeEffects();
  }

  /**
   * 더블클릭: 고르기·글자 도구에서 글자 위면 다시 고치기.
   * @param {PointerSample} e
   */
  doubleClick(e) {
    if ((this.tool !== 'select' && this.tool !== 'text') || this.editing) return [];
    const d = this.docPoint(e);
    const tol = SELECT_TOLERANCE_PX / this.view.s;
    const grid = this._getSpatialGrid();
    const idx = grid
      ? this.tool === 'text'
        ? grid.topTextItemAt(this.items, d.x, d.y, tol)
        : grid.topItemAt(this.items, d.x, d.y, tol)
      : this.tool === 'text'
        ? topTextItemAt(this.items, d.x, d.y, tol)
        : topItemAt(this.items, d.x, d.y, tol);
    const it = idx >= 0 ? this.items[idx] : null;
    if (it?.kind === 'text') {
      this.selection = [it.id];
      this.editTextItem(it.id);
      this.notify();
    }
    return [];
  }

  /**
   * @param {PointerSample} [e] 전환으로 끝낼 때는 새 포인터 샘플이 없다.
   * @param {{ appendLast?: boolean }} [opts]  appendLast=false면 e 위치를 획에 더하지 않는다(놓친 pointerup 복구)
   * @returns {InkEffect[]}
   */
  finishGesture(e, opts = {}) {
    const g = this.gesture;
    /** @type {InkEffect[]} */
    let fx = [];
    if (g?.kind === 'draw') fx = this.finishDraw(e, opts);
    else if (g?.kind === 'erase') this.finishErase();
    else if (g?.kind === 'move') this.finishMove();
    else if (g?.kind === 'resize') this.finishResize();
    else if (g?.kind === 'marquee') this.finishMarquee();
    this.gesture = null;
    this.revs.active++;
    return fx;
  }

  /** 도구나 쪽을 바꾸기 전에 현재 획을 마지막 샘플까지 확정한다. */
  finishStrokeBeforeSwitch() {
    if (this.gesture?.kind === 'draw' && this.doc.mode !== 'capture') {
      // 전환 단축키에 붙은 수정 키(Shift·Ctrl·Alt)가 확정되는 모양(직선·도형·점선)을 바꾸지 않게,
      // 마지막 포인터 표본 때의 수정 키로 확정한다.
      const live = this.mods;
      if (this.gesture.sampleMods) this.mods = { ...this.gesture.sampleMods };
      try {
        this.outbox.push(...this.finishGesture());
      } finally {
        this.mods = live;
      }
    } else {
      this.cancelGesture();
    }
  }

  cancelGesture() {
    if (!this.gesture) return false;
    this.gesture = null;
    if (this.hidden.size && !this.editing) {
      this.hidden = new Set();
      this.revs.hidden++;
    }
    this.revs.active++;
    return true;
  }

  // ── 그리기 ──

  /**
   * @param {PointerSample} e
   * @param {{ x: number, y: number }} d
   */
  startDraw(e, d) {
    const smoother = createPointSmoother(this.config.smoothing);
    const p = this.pressureOf(e);
    const pt = { x: d.x, y: d.y, p, t: 0 };
    const sm = smoother.push({ ...pt, t: e.t });
    this.gesture = {
      kind: 'draw',
      sampleMods: { ...this.mods },
      seq: ++this._gestureSeq,
      tool: this.tool,
      color: this.color,
      width: this.docWidth,
      t0: e.t,
      start: { x: d.x, y: d.y },
      end: { x: d.x, y: d.y },
      minX: sm.x,
      minY: sm.y,
      maxX: sm.x,
      maxY: sm.y,
      rawLen: 0,
      raw: [pt],
      smooth: [{ ...sm, t: 0 }],
      smoother,
      hold: { x: e.x, y: e.y, t: e.t },
      /** @type {import('./shapeFit.js').FittedShape | null} */
      held: null,
    };
    this.revs.active++;
  }

  /**
   * @param {any} g
   */
  freehandHoldEligible(g) {
    return g.tool === 'pen' && this.config.shapeOnHold && !this.activeShapeKind();
  }

  /**
   * @param {PointerSample} e
   * @param {{ x: number, y: number }} d
   */
  addDrawSample(e, d) {
    const g = this.gesture;
    const last = g.raw[g.raw.length - 1];
    g.end = { x: d.x, y: d.y };
    g.sampleMods = { ...this.mods };
    const segLen = Math.hypot(d.x - last.x, d.y - last.y);
    if (segLen > 1e-6) {
      g.rawLen += segLen;
      const pt = { x: d.x, y: d.y, p: this.pressureOf(e), t: Math.max(0, e.t - g.t0) };
      g.raw.push(pt);
      const sm = g.smoother.push({ ...pt, t: e.t });
      g.smooth.push({ ...sm, t: pt.t });
      if (sm.x < g.minX) g.minX = sm.x;
      if (sm.y < g.minY) g.minY = sm.y;
      if (sm.x > g.maxX) g.maxX = sm.x;
      if (sm.y > g.maxY) g.maxY = sm.y;
    }
    if (Math.hypot(e.x - g.hold.x, e.y - g.hold.y) > HOLD_MOVE_PX) {
      g.hold = { x: e.x, y: e.y, t: e.t };
      g.held = null;
    } else {
      this.checkHold(e.t);
    }
    this.revs.active++;
  }

  /** @param {number} t */
  checkHold(t) {
    const g = this.gesture;
    if (g?.kind !== 'draw' || g.held || !this.freehandHoldEligible(g)) return false;
    if (t - g.hold.t < HOLD_MS || g.rawLen < HOLD_MIN_PATH) return false;
    const fitted = fitShape(g.smooth, { straighten: this.config.straighten });
    if (!fitted) {
      g.hold = { ...g.hold, t }; // 실패하면 다음 0.5초 멈춤까지 다시 보지 않는다
      return false;
    }
    g.held = fitted;
    this.revs.active++;
    return true;
  }

  /**
   * @param {any} g
   * @param {{ shape: 'line' | 'rect' | 'ellipse' | 'arrow', x1: number, y1: number, x2: number, y2: number }} geom
   * @param {string} id
   * @param {boolean} dashed
   * @returns {ShapeItem}
   */
  makeShape(g, geom, id, dashed) {
    return withBBox({
      id,
      kind: 'shape',
      shape: geom.shape,
      color: g.color,
      width: g.width,
      opacity: g.tool === 'marker' ? MARKER_OPACITY : 1,
      dashed,
      x1: geom.x1,
      y1: geom.y1,
      x2: geom.x2,
      y2: geom.y2,
      ...(geom.shape === 'arrow' ? { headLen: Math.max(6 / this.view.s, g.width * ARROW_HEAD_MUL) } : {}),
    });
  }

  /**
   * @param {any} g
   * @param {StrokePoint[]} points
   * @param {string} id
   * @param {boolean} dashed
   * @returns {StrokeItem}
   */
  makeStroke(g, points, id, dashed) {
    return withBBox({
      id,
      kind: 'stroke',
      tool: g.tool,
      color: g.color,
      width: g.width,
      opacity: g.tool === 'marker' ? MARKER_OPACITY : 1,
      dashed,
      points,
    });
  }

  /** 지금 획의 미리보기 항목. */
  previewDrawItem() {
    const g = this.gesture;
    if (g?.kind !== 'draw') return null;
    const dashed = this.mods.alt;
    const kind = this.activeShapeKind();
    if (kind) {
      const { raw, snapped } = shapeFromDrag(kind, g.start, g.end, { straighten: this.config.straighten });
      return this.makeShape(g, snapped ?? raw, 'preview', dashed);
    }
    if (g.held && this.config.shapeApply === 'auto') return this.makeShape(g, g.held, 'preview', dashed);
    const pad = (g.width * (g.tool === 'pen' ? 1.4 : 1)) / 2;
    return /** @type {StrokeItem & { gestureSeq?: number }} */ ({
      id: 'preview',
      gestureSeq: g.seq,
      kind: 'stroke',
      tool: g.tool,
      color: g.color,
      width: g.width,
      opacity: g.tool === 'marker' ? MARKER_OPACITY : 1,
      dashed,
      points: g.smooth,
      bbox: {
        x: g.minX - pad,
        y: g.minY - pad,
        w: g.maxX - g.minX + pad * 2,
        h: g.maxY - g.minY + pad * 2,
      },
    });
  }

  /**
   * 획 끝: add(손획) → (보정이 있으면) correct(손획, 도형) 2명령(A §2.3).
   * @param {PointerSample} [e]
   * @returns {InkEffect[]}
   */
  finishDraw(e, { appendLast = true } = {}) {
    const g = this.gesture;
    if (e && appendLast) {
      const d = this.docPoint(e);
      if (Math.hypot(d.x - g.end.x, d.y - g.end.y) > 1e-6) this.addDrawSample(e, d);
    }
    const dashed = this.mods.alt;
    const page = this.doc.activePage;
    /** @type {InkEffect[]} */
    const fx = [];
    const kind = this.activeShapeKind();
    if (kind) {
      const { raw, snapped } = shapeFromDrag(kind, g.start, g.end, { straighten: this.config.straighten });
      if (Math.abs(raw.x2 - raw.x1) * this.view.s < 1 && Math.abs(raw.y2 - raw.y1) * this.view.s < 1) return fx;
      const item = this.makeShape(g, raw, this.nextId(), dashed);
      this.push({ type: 'add', page, item });
      if (snapped) {
        this.push({ type: 'correct', page, before: item, after: this.makeShape(g, snapped, item.id, dashed) });
        fx.push({ type: 'notice', text: this.noticeOf(raw.y2 !== snapped.y2 ? 'horizontal' : 'vertical') });
      }
      return fx;
    }
    const short = g.rawLen < SHORT_STROKE_LEN;
    const effZoom = Math.max(1, (this.view?.s || 1) * (this.doc?.scale || 1));
    const effEps = Math.max(0.05, Math.min(0.22, 0.45 / effZoom));
    /** @type {StrokePoint[]} */
    const points = short
      ? g.raw.map((/** @type {StrokePoint} */ p) => ({ ...p }))
      : simplifyStroke(g.smooth, effEps, { preserveFeatures: true });
    const stroke = this.makeStroke(g, points, this.nextId(), dashed);
    this.push({ type: 'add', page, item: stroke });
    if (g.held) {
      const shaped = this.makeShape(g, g.held, stroke.id, dashed);
      const name = /** @type {'line' | 'circle' | 'ellipse' | 'rect' | 'arrow'} */ (
        g.held.shape === 'ellipse' ? (g.held.circle ? 'circle' : 'ellipse') : g.held.shape
      );
      if (this.config.shapeApply === 'auto') {
        // 바로 바꾸기: add → correct 2명령(A §2.3)
        this.push({ type: 'correct', page, before: stroke, after: shaped });
        fx.push({ type: 'notice', text: this.undoNoticeOf(name) });
      } else if (e) {
        // 제안형(기본): 손획은 그대로, Enter·섬 클릭으로 수락할 때까지 제안만 띄운다
        const text = this.suggestOf(name);
        this.suggestion = { strokeId: stroke.id, page, shaped, name, text, expiresAt: e.t + SUGGEST_TIMEOUT_MS };
        this.revs.active++;
        fx.push({ type: 'suggest', text, shape: name });
      }
    }
    return fx;
  }

  // ── 지우개 ──

  /** @param {{ x: number, y: number }} d */
  startErase(d) {
    this.gesture = { kind: 'erase', last: d, radius: this.eraserRadius, hits: new Set() };
    this.eraseTo(d);
  }

  /** @param {{ x: number, y: number }} d */
  eraseTo(d) {
    const g = this.gesture;
    let hit = false;
    const grid = this._getSpatialGrid();
    if (grid) {
      const sweep = inflateRect(rectFromPoints(g.last.x, g.last.y, d.x, d.y), g.radius);
      const candidates = grid.queryRect(sweep);
      const items = this.items;
      for (let k = 0; k < candidates.length; k++) {
        const it = items[candidates[k]];
        if (g.hits.has(it.id)) continue;
        if (hitItemBySegment(it, g.last.x, g.last.y, d.x, d.y, g.radius)) {
          g.hits.add(it.id);
          hit = true;
        }
      }
    } else {
      for (const it of this.items) {
        if (g.hits.has(it.id)) continue;
        if (hitItemBySegment(it, g.last.x, g.last.y, d.x, d.y, g.radius)) {
          g.hits.add(it.id);
          hit = true;
        }
      }
    }
    g.last = d;
    if (hit) {
      this.hidden = new Set(g.hits);
      this.revs.hidden++;
    }
    this.revs.active++;
  }

  /** 한 번 끌기 = remove 명령 1개(A §2.2). */
  finishErase() {
    const g = this.gesture;
    if (this.hidden.size) {
      this.hidden = new Set();
      this.revs.hidden++;
    }
    if (!g.hits.size) return;
    const entries = this.items.map((item, index) => ({ index, item })).filter((e) => g.hits.has(e.item.id));
    const dirtyRect = unionRect(entries.map((e) => e.item.bbox ?? itemBBox(e.item)));
    this.selection = this.selection.filter((id) => !g.hits.has(id));
    this.push({ type: 'remove', page: this.doc.activePage, entries });
    this.lastErase = { docRev: this.revs.doc, dirtyRect, ids: new Set(g.hits) };
  }

  // ── 고르기 ──

  /**
   * @param {PointerSample} e
   * @param {{ x: number, y: number }} d
   */
  startSelect(e, d) {
    const s = this.view.s;
    const box = this.selectionBox();
    if (box && this.selection.length === 1) {
      const it = this.items.find((i) => i.id === this.selection[0]);
      const handle = hitHandle(box, d.x, d.y, HANDLE_RADIUS_PX / s, { includeEdges: it?.kind === 'element' });
      if (handle && it) {
        const before = itemGeomRect(it);
        const fixed = {
          x: handle === 'nw' || handle === 'sw' || handle === 'w' ? before.x + before.w : before.x,
          y: handle === 'nw' || handle === 'ne' || handle === 'n' ? before.y + before.h : before.y,
        };
        this.hoveredHandle = handle;
        this.gesture = { kind: 'resize', id: it.id, handle, before, fixed, after: null, lastDoc: d, fontBefore: it.kind === 'text' ? it.fontSize : undefined };
        return;
      }
    }
    const grid = this._getSpatialGrid();
    const tol = SELECT_TOLERANCE_PX / s;
    const idx = grid ? grid.topItemAt(this.items, d.x, d.y, tol) : topItemAt(this.items, d.x, d.y, tol);
    if (idx >= 0) {
      const id = this.items[idx].id;
      if (e.shiftKey) {
        if (!this.selection.includes(id)) this.selection = [...this.selection, id];
      } else if (!this.selection.includes(id)) this.selection = [id];
      const ids = this.selection.slice();
      this.gesture = { kind: 'move', start: d, dx: 0, dy: 0, ids, idSet: new Set(ids), moved: false, duplicate: Boolean(e.altKey) };
    } else if (box && pointInRect(box, d.x, d.y)) {
      const ids = this.selection.slice();
      this.gesture = { kind: 'move', start: d, dx: 0, dy: 0, ids, idSet: new Set(ids), moved: false, duplicate: Boolean(e.altKey) };
    } else {
      this.selection = [];
      this.gesture = { kind: 'marquee', start: d, end: d };
    }
    this.revs.active++;
  }

  /** @param {{ x: number, y: number }} d */
  updateResize(d) {
    const g = this.gesture;
    const min = 1 / this.view.s;
    const it = this.items.find((i) => i.id === g.id);
    if (!it) return;
    g.lastDoc = d;
    let after = rectFromPoints(g.fixed.x, g.fixed.y, d.x, d.y);
    if (it.kind === 'element') {
      const minDoc = 12 / this.view.s;
      const hdl = g.handle;
      if (hdl === 'n') {
        const y = Math.min(g.fixed.y - minDoc, d.y);
        after = { x: g.before.x, y, w: g.before.w, h: g.fixed.y - y };
      } else if (hdl === 's') {
        after = { x: g.before.x, y: g.fixed.y, w: g.before.w, h: Math.max(minDoc, d.y - g.fixed.y) };
      } else if (hdl === 'w') {
        const x = Math.min(g.fixed.x - minDoc, d.x);
        after = { x, y: g.before.y, w: g.fixed.x - x, h: g.before.h };
      } else if (hdl === 'e') {
        after = { x: g.fixed.x, y: g.before.y, w: Math.max(minDoc, d.x - g.fixed.x), h: g.before.h };
      } else {
        const dirX = hdl === 'nw' || hdl === 'sw' ? -1 : 1;
        const dirY = hdl === 'nw' || hdl === 'ne' ? -1 : 1;
        const rawW = (d.x - g.fixed.x) * dirX;
        const rawH = (d.y - g.fixed.y) * dirY;
        let nw;
        let nh;
        if (this.mods.shift) {
          nw = Math.max(minDoc, rawW);
          nh = Math.max(minDoc, rawH);
        } else {
          const ratio = g.before.h > EPS && g.before.w > EPS ? g.before.w / g.before.h : (it.aspectRatio > EPS ? it.aspectRatio : 1);
          const minW = ratio >= 1 ? minDoc * ratio : minDoc;
          nw = Math.max(minW, rawW, rawH * ratio);
          nh = nw / ratio;
        }
        after = {
          x: dirX < 0 ? g.fixed.x - nw : g.fixed.x,
          y: dirY < 0 ? g.fixed.y - nh : g.fixed.y,
          w: nw,
          h: nh,
        };
      }
    } else if (it.kind === 'text' && g.before.h > EPS) {
      const baseFont = g.fontBefore ?? it.fontSize;
      const minFont = Math.min(baseFont, TEXT_MIN_FONT_SIZE / this.view.s);
      const maxFont = Math.max(baseFont, TEXT_MAX_FONT_SIZE / this.view.s);
      const minK = Math.max(min / g.before.h, baseFont > EPS ? minFont / baseFont : 0);
      const maxK = baseFont > EPS ? maxFont / baseFont : Number.POSITIVE_INFINITY;
      const bw = g.before.w;
      const bh = g.before.h;
      const denom = bw * bw + bh * bh;
      const rawK = denom > EPS ? (after.w * bw + after.h * bh) / denom : after.h / bh;
      const k = clamp(rawK, minK, maxK);
      const w = bw * k;
      const h = bh * k;
      after = {
        x: d.x < g.fixed.x ? g.fixed.x - w : g.fixed.x,
        y: d.y < g.fixed.y ? g.fixed.y - h : g.fixed.y,
        w,
        h,
      };
      g.fontAfter = baseFont * k;
    } else {
      if (g.before.w > EPS) after.w = Math.max(min, after.w);
      else after = { ...after, x: g.before.x, w: 0 };
      if (g.before.h > EPS) after.h = Math.max(min, after.h);
      else after = { ...after, y: g.before.y, h: 0 };
    }
    if (!g.after) {
      this.hidden = new Set([g.id]);
      this.revs.hidden++;
    }
    g.after = after;
    this.revs.active++;
  }

  finishMove() {
    const g = this.gesture;
    if (!g.moved) return;
    if (this.hidden.size) {
      this.hidden = new Set();
      this.revs.hidden++;
    }
    if (Math.abs(g.dx) <= EPS && Math.abs(g.dy) <= EPS) return;
    if (g.duplicate) {
      const ids = new Set(g.ids);
      const page = this.doc.activePage;
      /** @type {string[]} */
      const nextSel = [];
      for (const it of this.items) {
        if (!ids.has(it.id)) continue;
        const cloned = translateItem({ ...it, id: this.nextId() }, g.dx, g.dy);
        this.push({ type: 'add', page, item: cloned });
        nextSel.push(cloned.id);
      }
      if (nextSel.length) this.selection = nextSel;
      return;
    }
    this.push({ type: 'move', page: this.doc.activePage, ids: g.ids, dx: g.dx, dy: g.dy });
  }

  finishResize() {
    const g = this.gesture;
    if (!g.after) return;
    this.hidden = new Set();
    this.revs.hidden++;
    /** @type {InkCommand} */
    const cmd = { type: 'resize', page: this.doc.activePage, id: g.id, before: g.before, after: g.after };
    if (g.fontBefore != null) {
      cmd.fontBefore = g.fontBefore;
      cmd.fontAfter = g.fontAfter;
    }
    this.push(cmd);
  }

  finishMarquee() {
    const g = this.gesture;
    const r = rectFromPoints(g.start.x, g.start.y, g.end.x, g.end.y);
    this.selection = r.w * this.view.s < 2 && r.h * this.view.s < 2 ? [] : itemsInRect(this.items, r);
  }

  // ── 휠 · tick ──

  /**
   * 휠: 그냥 = 확대(Alt+2와 같은 움직임), Ctrl(맥 Cmd)+휠 = 굵기 1~30(고른 항목이 있으면 그 굵기).
   * 확대는 목표 배율만 바로 옮기고(마우스 휠 칸 = 0.1× 격자, 트랙패드 = 칸의 소수배로 연속),
   * 화면은 tick이 목표로 부드럽게 다가간다(`stepZoomMotion`, 커서 고정점).
   * @param {{ x: number, y: number, deltaY: number, deltaMode?: number, wheelDeltaY?: number, t?: number, ctrlKey?: boolean, metaKey?: boolean }} e
   * @returns {InkEffect[]}
   */
  wheel(e) {
    this.cursor = { x: e.x, y: e.y };
    const w = this.wheelReader.read(e, e.t);
    if (!w) return [];
    const widthMode = this.platform === 'macos' ? Boolean(e.metaKey) : Boolean(e.ctrlKey);
    if (widthMode) return this.wheelWidth(w);
    const base = this.zoomTarget ?? this.view.s;
    const next = wheelTargetScale(base, w.notches, w.discrete);
    if (Math.abs(next - base) < EPS) return this.takeEffects();
    if (this.zoomTarget == null) this.zoomFirstTick = true;
    this.zoomTarget = next;
    this.zoomAnchor = { x: e.x, y: e.y };
    this.edgePushCooldownMs = EDGE_PUSH_SUPPRESS_MS;
    this.cooldownLastTick = null;
    return this.takeEffects();
  }

  /**
   * Ctrl(맥 Cmd)+휠 굵기: 마우스 휠 칸은 사건마다 적어도 한 단계, 트랙패드는 칸을 모아 한 단계.
   * @param {{ notches: number, discrete: boolean }} w
   * @returns {InkEffect[]}
   */
  wheelWidth(w) {
    let steps;
    if (w.discrete) {
      this.widthWheelAcc = 0;
      steps = Math.sign(w.notches) * Math.max(1, Math.round(Math.abs(w.notches)));
    } else {
      if (this.widthWheelAcc !== 0 && Math.sign(this.widthWheelAcc) !== Math.sign(w.notches)) this.widthWheelAcc = 0;
      this.widthWheelAcc += w.notches;
      // 0.1 열 번 = 0.9999…도 한 단계로(부동소수 오차)
      steps = Math.trunc(this.widthWheelAcc + Math.sign(this.widthWheelAcc) * 1e-9);
      this.widthWheelAcc -= steps;
    }
    if (steps === 0) return [];
    const dir = steps < 0 ? 1 : -1;
    let changed = false;
    for (let i = 0; i < Math.abs(steps); i++) {
      if (!this.changeWidth(dir)) {
        this.widthWheelAcc = 0;
        break;
      }
      changed = true;
    }
    if (changed) this.notify();
    return this.takeEffects();
  }

  /**
   * 화면 프레임마다(rAF): 휠 확대 움직임 + 0.5초 멈춤 판정 + 가장자리 밀기(02 §3.4).
   * @param {number} t  performance.now()
   * @returns {InkEffect[]}
   */
  tick(t) {
    // 첫 프레임은 시각만 기록, 쉬었다 다시 돌면(> 100 ms) 한 프레임으로 본다(순간 이동 방지).
    const firstTick = this.lastTick == null;
    const gap = firstTick ? 0 : t - this.lastTick;
    const dt = gap > 100 ? 1000 / 60 : gap;
    this.lastTick = t;
    if (this.edgePushCooldownMs > 0) {
      if (this.cooldownLastTick == null) {
        this.cooldownLastTick = t;
      } else {
        const cdDt = Math.max(0, t - this.cooldownLastTick);
        this.cooldownLastTick = t;
        this.edgePushCooldownMs = Math.max(0, this.edgePushCooldownMs - cdDt);
        if (this.edgePushCooldownMs <= 0) this.cooldownLastTick = null;
      }
    }
    let changed = false;
    const g = this.gesture;
    if (g?.kind === 'draw') changed = this.checkHold(t) || changed;
    if (this.suggestion && t >= this.suggestion.expiresAt) changed = this.dropSuggestion() || changed;
    // 휠 확대는 첫 프레임부터 움직인다(쉬다 온 첫 휠도 한 프레임만큼 바로 반응 — Alt+2 틱과 같은 느낌).
    if (this.zoomTarget != null) changed = this.stepZoomMotion((firstTick ? 1000 / 60 : dt) / 1000) || changed;
    if (this.edgePushActive() && this.cursor) {
      const push = edgePushDelta(this.cursor, this.viewport, dt);
      if (this.setView(panBy(this.view, push.dx, push.dy, this.viewport, this.doc.docSize))) {
        changed = true;
        if (g?.kind === 'draw') {
          const c = this.cursor;
          const last = g.raw[g.raw.length - 1];
          this.addDrawSample({ x: c.x, y: c.y, t, pointerType: 'pen', pressure: last?.p }, this.docPoint({ x: c.x, y: c.y, t }));
        } else if (g?.kind === 'erase') this.eraseTo(this.docPoint({ x: this.cursor.x, y: this.cursor.y, t }));
      }
    }
    if (changed) this.notify();
    return this.takeEffects();
  }

  // ── 키 ──

  /**
   * @param {KeyInput} e
   * @returns {boolean} 수정 키 상태가 바뀌었는지
   */
  updateModsFromKey(e, down = true) {
    let changed = false;
    if (e.code === 'Tab' && (!down || !this.editing)) {
      changed = this.mods.tab !== down;
      this.mods.tab = down;
    }
    if (typeof e.shiftKey === 'boolean') changed = this.updateMods(/** @type {any} */ (e)) || changed;
    return changed;
  }

  /**
   * 키 누름. handled = true면 화면은 기본 동작을 막는다(preventDefault).
   * @param {KeyInput} e
   * @returns {{ handled: boolean, effects: InkEffect[] }}
   */
  keyDown(e) {
    const t = e.t ?? 0;
    /** @type {InkEffect[]} */
    const effects = [];
    const modsChanged = this.updateModsFromKey(e, true);
    if (modsChanged && this.gesture?.kind === 'draw') {
      this.revs.active++;
      this.notify();
    } else if (modsChanged && this.gesture?.kind === 'resize' && this.gesture.lastDoc) {
      this.updateResize(this.gesture.lastDoc);
      this.notify();
    }
    if (this.ime.blocks(e, t)) return { handled: false, effects };
    const primary = this.platform === 'macos' ? Boolean(e.metaKey) : Boolean(e.ctrlKey);
    const otherMod = this.platform === 'macos' ? Boolean(e.ctrlKey) : Boolean(e.metaKey);
    if (this.editing) {
      if (e.code === 'Escape' && !e.ctrlKey && !e.altKey && !e.metaKey) {
        effects.push(...this.escape());
        this.notify();
        return { handled: true, effects: [...effects, ...this.takeEffects()] };
      }
      if (primary && !otherMod && !e.altKey && !e.shiftKey && (e.code === 'Enter' || e.code === 'NumpadEnter')) {
        this.commitText();
        this.notify();
        return { handled: true, effects: [...effects, ...this.takeEffects()] };
      }
      return { handled: false, effects };
    }
    const plain = !e.ctrlKey && !e.altKey && !e.metaKey && !e.shiftKey;
    if (this.suggestion && !this.gesture && plain && (e.code === 'Enter' || e.code === 'NumpadEnter')) {
      return { handled: true, effects: [...effects, ...this.acceptSuggestion()] };
    }
    if (!this.gesture && this.selection.length > 0) {
      if (plain && (e.code === 'Delete' || e.code === 'Backspace')) {
        if (this.deleteSelected()) this.notify();
        return { handled: true, effects: [...effects, ...this.takeEffects()] };
      }
      if (
        plain &&
        !this.suggestion &&
        (e.code === 'F2' || (this.doc.mode !== 'capture' && (e.code === 'Enter' || e.code === 'NumpadEnter')))
      ) {
        const selText = this.selectedTextItem();
        if (selText) {
          this.editTextItem(selText.id);
          this.notify();
          return { handled: true, effects: [...effects, ...this.takeEffects()] };
        }
      }
      if (primary && !otherMod && !e.altKey && !e.shiftKey && e.code === 'KeyD') {
        if (!e.repeat && this.duplicateSelected()) this.notify();
        return { handled: true, effects: [...effects, ...this.takeEffects()] };
      }
      if (
        !e.ctrlKey &&
        !e.altKey &&
        !e.metaKey &&
        (e.code === 'ArrowLeft' || e.code === 'ArrowRight' || e.code === 'ArrowUp' || e.code === 'ArrowDown')
      ) {
        const step = (e.shiftKey ? 10 : 1) / this.view.s;
        const dx = e.code === 'ArrowLeft' ? -step : e.code === 'ArrowRight' ? step : 0;
        const dy = e.code === 'ArrowUp' ? -step : e.code === 'ArrowDown' ? step : 0;
        if (this.nudgeSelected(dx, dy)) this.notify();
        return { handled: true, effects: [...effects, ...this.takeEffects()] };
      }
    }
    if (e.code === 'Tab') return { handled: true, effects };
    if (e.code && MOD_CODES.has(e.code)) return { handled: e.code.startsWith('Alt'), effects };
    const id = matchDrawKey(e, this.keymap, this.platform);
    if (!id) {
      // 칠판(Ctrl+4 / ⌃4)에서만 PgDn/PgUp 쪽 넘기기를 처리한다(화면 위 그리기는 아래 앱 발표 넘기기와 겹치지 않게 그대로 통과).
      if (this.doc.mode === 'board') {
        const pageDir = matchBoardPageKey(e, this.keymap, this.platform);
        if (pageDir) {
          if (e.repeat || (this.gesture && this.gesture.kind !== 'draw')) return { handled: true, effects };
          const changed = pageDir === 'next' ? this.nextBoardPage() : this.prevBoardPage();
          if (changed) this.notify();
          return { handled: true, effects: [...effects, ...this.takeEffects()] };
        }
      }
      return { handled: false, effects };
    }
    if (e.repeat && NO_REPEAT.has(id)) return { handled: true, effects };
    const switchesDrawTool =
      !e.repeat &&
      this.gesture?.kind === 'draw' &&
      this.doc.mode !== 'capture' &&
      (Object.hasOwn(DRAW_TOOL_KEYS, id) || Object.hasOwn(DRAW_SHAPE_KEYS, id));
    if (this.gesture && !switchesDrawTool && !['d-exit', 'd-undo', 'd-redo'].includes(id)) return { handled: true, effects };
    const out = this.runAction(id);
    this.notify();
    return { handled: true, effects: [...effects, ...this.takeEffects(), ...out] };
  }

  /**
   * @param {KeyInput} e
   * @returns {{ handled: boolean, effects: InkEffect[] }}
   */
  keyUp(e) {
    const changed = this.updateModsFromKey(e, false);
    if (changed && this.gesture?.kind === 'draw') {
      this.revs.active++;
      this.notify();
    } else if (changed && this.gesture?.kind === 'resize' && this.gesture.lastDoc) {
      this.updateResize(this.gesture.lastDoc);
      this.notify();
    }
    return { handled: e.code === 'Tab' || Boolean(e.code?.startsWith('Alt')), effects: [] };
  }

  /**
   * 판서 키 칸 하나 실행(R-DRAW-3, A §2.6).
   * @param {string} id
   * @returns {InkEffect[]}
   */
  runAction(id) {
    const tool = /** @type {Record<string, InkTool>} */ (DRAW_TOOL_KEYS)[id];
    if (tool) {
      this.setTool(tool);
      return [{ type: 'toolChanged' }];
    }
    const shape = /** @type {Record<string, 'line' | 'rect' | 'ellipse' | 'arrow'>} */ (DRAW_SHAPE_KEYS)[id];
    if (shape) {
      this.setShapeTool(this.tool === 'pen' && this.shapeTool === shape ? null : shape);
      return [{ type: 'toolChanged' }];
    }
    const color = /** @type {Record<string, InkColor>} */ (DRAW_COLOR_KEYS)[id];
    if (color) {
      this.setColor(color);
      return [];
    }
    if (LATER_DRAW_KEYS.includes(id)) return [];
    switch (id) {
      case 'd-mosaic':
        return [];
      case 'd-element':
        return [{ type: 'toggleElements' }];
      case 'd-number':
        this.setStampConfig({ mode: this.stampMode === 'number' ? 'none' : 'number' });
        return [];
      case 'd-check':
        this.setStampConfig({ mode: this.stampMode === 'check' ? 'none' : 'check' });
        return [];
      case 'd-style':
        return [{ type: 'toggleStyle' }];
      case 'd-toolbar':
        return [{ type: 'toggleToolbar' }];
      case 'd-clear':
        if (!this.items.length) return [];
        this.selection = [];
        this.push({ type: 'clear', page: this.doc.activePage, items: this.items.slice() });
        return [{ type: 'notice', text: this.noticeOf('cleared'), action: 'undo' }];
      case 'd-white':
        this.toggleBackground('white');
        return [];
      case 'd-black':
        this.toggleBackground('black');
        return [];
      case 'd-board-picker':
        return [{ type: 'toggleBoardPicker' }];
      case 'd-undo':
        this.undo();
        return [];
      case 'd-redo':
        if (!this.gesture) this.redo();
        return [];
      case 'd-copy':
        return [{ type: 'copy' }];
      case 'd-save':
        return [{ type: 'save' }];
      case 'd-restore':
        return [{ type: 'restore' }];
      case 'd-center':
        // 커서 가운데 + 1× 복귀(A §2.6). 실제 커서 옮기기는 바깥(centerCursor)이 맡는다.
        this.cancelZoomMotion();
        this.setView(IDENTITY_VIEW);
        return [{ type: 'centerCursor' }];
      case 'd-zin':
        this.zoomStep(1);
        return [];
      case 'd-zout':
        this.zoomStep(-1);
        return [];
      case 'd-wup':
        this.changeWidth(1);
        return [];
      case 'd-wdown':
        this.changeWidth(-1);
        return [];
      case 'd-help':
        this.helpOpen = !this.helpOpen;
        return [{ type: 'help', open: this.helpOpen }];
      case 'd-exit':
        return this.escape();
      default:
        return [];
    }
  }

  /**
   * Esc(R-DRAW-10): step = 도움말 → 지금 획 취소 → 글자 확정 → 고르기 해제 → 손 모드 해제 → 1× → 나가기 / exit = 바로 나가기.
   * @returns {InkEffect[]}
   */
  escape() {
    if (this.config.esc === 'exit') {
      if (this.editing) this.commitText();
      this.cancelGesture();
      this.dropSuggestion();
      this.stampMode = 'none';
      return [{ type: 'exit', reason: 'esc' }];
    }
    if (this.helpOpen) {
      this.helpOpen = false;
      return [{ type: 'help', open: false }];
    }
    if (this.cancelGesture()) return [];
    if (this.dropSuggestion()) return []; // Esc = 제안 버림
    if (this.editing) {
      this.commitText();
      return [];
    }
    if (this.selection.length) {
      this.selection = [];
      this.revs.active++;
      return [];
    }
    if (this.stampMode && this.stampMode !== 'none') {
      this.stampMode = 'none';
      this.revs.active++;
      return [];
    }
    if (this.tool === 'pan') {
      this.exitPanMode({ swallow: false });
      return [];
    }
    if (!this.config.zoomLinked && (this.view.s > 1 + EPS || this.zoomTarget != null)) {
      this.cancelZoomMotion();
      this.setView(IDENTITY_VIEW);
      return [];
    }
    return [{ type: 'exit', reason: 'esc' }];
  }

  // ── 보관 · 복원 ──

  /**
   * 문서 통째로 바꾸기(실행 취소 기록은 비운다).
   * @param {InkDocument} doc
   */
  loadDocument(doc) {
    const prevBg = this.background;
    this.dropSuggestion();
    this.doc = createInkDocument(doc);
    this.undoStack = [];
    this.redoStack = [];
    this._undoSizes = [];
    this._redoSizes = [];
    this._undoBytes = 0;
    this.selection = [];
    this.clearHover();
    this.editing = null;
    this.gesture = null;
    this.hidden = new Set();
    this.syncIdCounters();
    this.view = clampView(this.view, this.viewport, this.doc.docSize);
    this.revs.view++;
    this.revs.hidden++;
    this.syncActiveInkColor(prevBg);
    this.markDoc({ kind: 'full' });
    this.notify();
  }

  /**
   * F1 캡처 일시 정지 뒤 원래 판서로 복귀하기 위한 전체 상태 스냅숏(문서·보기·도구·색·굵기·실행 취소 스택).
   */
  exportResumeState() {
    if (this.editing) this.commitText();
    const view = this.settledView();
    const document = cloneInkDocument(this.doc, view);
    return {
      document,
      view: { ...view },
      tool: this.tool,
      prevTool: this.prevTool,
      shapeTool: this.shapeTool,
      color: this.color,
      userPenColor: this.userPenColor,
      userMarkerColor: this.userMarkerColor,
      boardUserPenColor: this.boardUserPenColor,
      boardUserMarkerColor: this.boardUserMarkerColor,
      preBoardPenColor: this.preBoardPenColor,
      preBoardMarkerColor: this.preBoardMarkerColor,
      hasUserColorInput: this.hasUserColorInput,
      widthPx: this.widthPx,
      textAlign: this.textAlign,
      textBgStyle: this.textBgStyle,
      undoStack: cloneJsonValue(this.undoStack),
      redoStack: cloneJsonValue(this.redoStack),
    };
  }

  /**
   * F1 캡처 완료·취소 후 원래 판서 상태를 안내 문구 없이 그대로 복원한다.
   * @param {any} state
   * @returns {boolean}
   */
  hydrateResumeState(state) {
    if (!state || !state.document || !Array.isArray(state.document.pages)) return false;
    this.editing = null;
    this.cancelGesture();
    this.suggestion = null;
    this.cancelZoomMotion();
    this.doc = createInkDocument(state.document);
    const v = state.view ?? state.document.view ?? IDENTITY_VIEW;
    this.view = clampView(v, this.viewport, this.doc.docSize);
    if (state.tool) this.tool = state.tool;
    if (state.prevTool) this.prevTool = state.prevTool;
    this.shapeTool = state.shapeTool ?? null;
    if (state.color) this.color = state.color;
    if (state.userPenColor) this.userPenColor = state.userPenColor;
    if (state.userMarkerColor) this.userMarkerColor = state.userMarkerColor;
    this.boardUserPenColor = state.boardUserPenColor ?? null;
    this.boardUserMarkerColor = state.boardUserMarkerColor ?? null;
    this.preBoardPenColor = state.preBoardPenColor ?? null;
    this.preBoardMarkerColor = state.preBoardMarkerColor ?? null;
    this.hasUserColorInput = Boolean(state.hasUserColorInput);
    if (typeof state.widthPx === 'number' && Number.isFinite(state.widthPx)) {
      this.widthPx = clamp(state.widthPx, MIN_WIDTH_PX, MAX_WIDTH_PX);
    }
    if (state.textAlign) this.textAlign = normalizeTextAlign(state.textAlign);
    if (state.textBgStyle) this.textBgStyle = normalizeTextBgStyle(state.textBgStyle);
    this.undoStack = Array.isArray(state.undoStack) ? cloneJsonValue(state.undoStack) : [];
    this.redoStack = Array.isArray(state.redoStack) ? cloneJsonValue(state.redoStack) : [];
    this._undoSizes = this.undoStack.map((c) => estimateCommandBytes(c));
    this._undoBytes = this._undoSizes.reduce((a, b) => a + b, 0);
    this._redoSizes = this.redoStack.map((c) => estimateCommandBytes(c));
    this.selection = [];
    if (this.hidden.size) {
      this.hidden = new Set();
    }
    this.clearHover();
    this.syncIdCounters();
    this._resumeHydrated = true;
    this.markDoc({ kind: 'full' });
    this.revs.view++;
    this.revs.active++;
    this.revs.hidden++;
    this.notify();
    return true;
  }

  /**
   * 보관 판서 복원(02 §3.6, drawRestore 결과). 지금 문서의 모니터 정보는 그대로 두고 장·항목만 가져온다.
   * @param {{ document: InkDocument } | InkDocument | null | undefined} kept
   * @param {'none' | 'same' | 'rescaled' | 'differentMonitor'} status
   * @returns {InkEffect[]}
   */
  restoreKept(kept, status) {
    if (status === 'differentMonitor') return [{ type: 'notice', text: this.noticeOf('differentMonitor') }];
    const src = kept && 'document' in kept ? kept.document : /** @type {InkDocument | null | undefined} */ (kept);
    if (status === 'none' || !src || !Array.isArray(src.pages)) return [];
    const prevBg = this.background;
    let pages = createInkDocument(src).pages;
    if (status === 'rescaled' && src.docSize?.w > 0) {
      const k = this.doc.docSize.w / src.docSize.w;
      pages = rescaleDocument(createInkDocument(src), k).pages;
    }
    const boardDefaultBg = this.doc.background === 'frame' ? DEFAULT_BOARD_ID : this.doc.background;
    pages = pages.map((p) => {
      const norm = normalizeBackgroundId(p.background, DEFAULT_BOARD_ID);
      return {
        ...p,
        background: this.doc.mode === 'board' && norm === 'frame' ? boardDefaultBg : norm,
      };
    });
    // 실행 취소할 수 있는 명령 하나로(그 전 기록은 그대로) — Ctrl+Z 1번 = 복원 전 그리기
    if (this.editing) this.commitText();
    this.cancelGesture();
    this.selection = [];
    this.clearHover();
    if (this.hidden.size) {
      this.hidden = new Set();
      this.revs.hidden++;
    }
    this.push({
      type: 'replaceDoc',
      before: { pages: this.doc.pages, activePage: this.doc.activePage },
      after: { pages, activePage: clamp(src.activePage ?? 0, 0, pages.length - 1) },
    });
    this.syncIdCounters();
    this.syncActiveInkColor(prevBg);
    this.notify();
    return [...this.takeEffects(), { type: 'notice', text: this.noticeOf(status === 'rescaled' ? 'rescaled' : 'restored') }];
  }
}

/**
 * @param {InkEngineOptions} [opts]
 */
export function createInkEngine(opts) {
  return new InkEngine(opts);
}
