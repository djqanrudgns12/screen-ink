// 캡처 주석(4.9, R-CAP-28 · B §2.1) 순수 모델 — 판서 엔진(ink/inkEngine.js)을 고치지 않고 캡처 범위 위에서 쓰는 얇은 층.
//
// 좌표(B §2.1): 문서 원점 (0, 0) = 주석을 시작한 순간 범위의 왼쪽 위(anchor, 가상 화면 물리 px),
// 문서 단위 = 그 모니터 논리 px(= 오버레이 창 CSS px), 확대 없음(s = 1). 범위를 나중에 옮기거나 늘려도
// 주석은 화면 같은 자리에 남고 지금 범위로만 잘라 보인다(B §5 위험 1).
// 결과(B §2.1 "합성 결과 전달 계약"): 펜·도형·글자 = 투명 RGBA 층(물리 px, 범위 크기), 모자이크 = 사각형 목록 → Rust가 원본에 합성.

import { drawItem, resolveInkColor } from '../ink/canvasRender.js';
import { defaultElementAssetCache } from '../ink/elementAssetCache.js';
import { TEXT_LINE_HEIGHT } from '../ink/inkEngine.js';
import { measureTextItemInkX, paintTextItem } from '../ink/textStyle.js';
import { itemBBox, withBBox } from '../ink/hitTest.js';
import { CAPTURE_WHEEL_DIRECTION, createWheelStepper } from '../ink/wheelStepper.js';
import {
  CAPTURE_SHARED_TOOL_KEYS,
  DRAW_COLOR_KEYS,
  buildDrawKeymap,
  isComposingEvent,
  matchDrawKey,
  matchDrawSizeBracketKey,
  normalizeCombo,
} from '../ink/drawKeys.js';
import { eventToCombo } from './keyCombo.js';
import { physicalToClient } from './captureOverlay.js';
import { defaultSlotCombo } from './shortcutDisplay.js';
import {
  DEFAULT_FONT_FAMILY,
  DEFAULT_FONT_WEIGHT,
  formatCanvasFont,
  normalizeFontWeight,
  sanitizeFontName,
} from './fontPicker.js';

/** 모자이크 칸(논리 px): 기본 10, 범위 4~48(R2-ANN-2). */
export const MOSAIC_BLOCK_DEFAULT = 10;
export const MOSAIC_BLOCK_MIN = 4;
export const MOSAIC_BLOCK_MAX = 48;

/** F1 캡처 주석에서 쓰는 도구 id(통합 `d-*` 슬롯 · 안 1-B · 요소/선택 포함). */
export const ANNOT_TOOL_IDS = Object.freeze(['line', 'rect', 'ellipse', 'arrow', 'pen', 'marker', 'mosaic', 'text', 'select', 'element', 'eraser']);

/** 확정 상태(Confirmed)에서 범위 이동용으로 쓰는 `c-*` 슬롯(주석 도구/패널이 열리지 않았을 때만 캡처로 양보). */
export const CAPTURE_RANGE_ONLY_IDS = Object.freeze(['c-last', 'c-prev', 'c-next']);

/** 주석 중에도 항상 캡처 명령이 우선되는 `c-*` 슬롯(`c-detect` Tab · `c-color` 제외). */
export const CAPTURE_ANNOT_ACTIVE_IDS = Object.freeze(['c-cancel', 'c-copy', 'c-save', 'c-saveAs', 'c-quick', 'c-pin', 'c-full', 'c-cursor']);

/** 확정 상태(Confirmed)에서 캡처 명령을 가로채지 않도록 보호하는 `c-*` 슬롯(`c-detect` Tab 제외). */
export const CAPTURE_CONFIRMED_KEY_IDS = Object.freeze([...CAPTURE_ANNOT_ACTIVE_IDS, ...CAPTURE_RANGE_ONLY_IDS]);

const CAPTURE_RANGE_ONLY_SET = new Set(CAPTURE_RANGE_ONLY_IDS);

/** @type {Record<'windows' | 'macos', Map<string, string>>} */
const DEFAULT_DRAW_KEYMAPS = {
  windows: buildDrawKeymap(null, 'windows'),
  macos: buildDrawKeymap(null, 'macos'),
};
/** @type {Record<'windows' | 'macos', Map<string, string>>} */
const DEFAULT_CAPTURE_KEYMAPS = {
  windows: new Map(),
  macos: new Map(),
};

/**
 * 확정 상태 캡처 단축키(`c-*`, Tab 제외) 판정표를 만든다.
 * @param {ReadonlyArray<{ id: string, combo: string }> | null | undefined} shortcuts
 * @param {'windows' | 'macos'} [platform='windows']
 * @returns {Map<string, string>}
 */
export function buildCaptureKeymap(shortcuts, platform = 'windows') {
  const byId = new Map((shortcuts ?? []).map((s) => [s.id, s]));
  /** @type {Map<string, string>} */
  const map = new Map();
  for (const id of CAPTURE_CONFIRMED_KEY_IDS) {
    const row = byId.get(id);
    const raw = row ? row.combo : defaultSlotCombo(id, platform);
    const combo = normalizeCombo(raw, platform);
    if (combo && !map.has(combo)) map.set(combo, id);
  }
  return map;
}

DEFAULT_CAPTURE_KEYMAPS.windows = buildCaptureKeymap(null, 'windows');
DEFAULT_CAPTURE_KEYMAPS.macos = buildCaptureKeymap(null, 'macos');

/**
 * 유효한 캡처 주석 도구 id만 남기고 나머지는 null로 정규화한다.
 * @param {string | null | undefined} tool
 * @returns {string | null}
 */
export function normalizeAnnotTool(tool) {
  return typeof tool === 'string' && ANNOT_TOOL_IDS.includes(tool) ? tool : null;
}

/**
 * Rust CaptureView가 알려 준 세션 단위 도구 상태를 이 창 도구 상태에 반영할 값을 돌려준다.
 * - phase가 'hover'면 주석 도구는 항상 꺼진다(null).
 * - view.annotTool 필드가 생략된 구형 view면 현재 상태를 유지한다.
 * @param {string | null} currentTool
 * @param {{ phase?: string, annotTool?: string | null } | null | undefined} view
 * @returns {string | null}
 */
export function syncAnnotToolFromView(currentTool, view) {
  if (!view) return currentTool;
  if (view.phase === 'hover') return null;
  if (!Object.prototype.hasOwnProperty.call(view, 'annotTool')) return currentTool;
  return view.phase === 'confirmed' ? normalizeAnnotTool(view.annotTool) : null;
}

/**
 * 오버레이 창에서 포인터/휠 입력을 Rust 범위 고르기(CaptureInput)로 보내면 안 되는지 판정한다.
 * 한 창에서 도구를 고른 직후 다른 모니터 창으로 넘어가도 view.annotTool로 차단한다.
 * @param {string | null | undefined} annotTool
 * @param {{ phase?: string, annotTool?: string | null } | null | undefined} view
 * @returns {boolean}
 */
export function shouldBlockCapturePointer(annotTool, view) {
  if (normalizeAnnotTool(annotTool)) return true;
  return Boolean(view && view.phase === 'confirmed' && normalizeAnnotTool(view.annotTool));
}
/** 이보다 작게 끈 모자이크·도형은 만들지 않는다(CSS px). */
export const MIN_DRAG_PX = 2;
/** 트랙패드·고해상도 휠(연속 스크롤)에서 크기 한 단계로 볼 누적 deltaY(px) — 예전 감도 그대로. */
export const ANNOT_WHEEL_STEP = 40;

/**
 * @typedef {{ x: number, y: number, w: number, h: number }} PhysRect
 * @typedef {{ id: number, bounds: PhysRect, scale?: number }} MonitorLike
 * @typedef {{ x: number, y: number }} Point
 * @typedef {{ x: number, y: number, w: number, h: number, block: number }} MosaicRect
 */

/**
 * 도구 → 엔진에 줄 것. 도형은 엔진 손그림(`pen`) + 고정 도형(`shapeTool`: `line`·`rect`·`ellipse`·`arrow`),
 * 모자이크는 엔진 입력을 쓰지 않고 이 층이 mosaic 항목을 더한다.
 * @param {string | null} toolId
 * @returns {{ engineTool: 'pen' | 'marker' | 'text' | 'select' | 'eraser' | null, shape: 'line' | 'rect' | 'ellipse' | 'arrow' | null, mosaic: boolean, elementPanel?: boolean }}
 */
export function annotTarget(toolId) {
  switch (toolId) {
    case 'line':
    case 'rect':
    case 'ellipse':
    case 'arrow':
      return { engineTool: 'pen', shape: toolId, mosaic: false };
    case 'pen':
    case 'marker':
    case 'text':
    case 'select':
    case 'eraser':
      return { engineTool: toolId, shape: null, mosaic: false };
    case 'element':
      return { engineTool: 'select', shape: null, mosaic: false, elementPanel: true };
    case 'mosaic':
      return { engineTool: null, shape: null, mosaic: true };
    default:
      return { engineTool: null, shape: null, mosaic: false };
  }
}

/**
 * 엔진 문서 옵션: 범위 왼쪽 위 = 원점, 크기 = 범위 / 배율(논리 px).
 * @param {number} session
 * @param {PhysRect} rect
 * @param {MonitorLike} monitor
 */
export function annotDocOptions(session, rect, monitor) {
  const scale = monitor.scale && monitor.scale > 0 ? monitor.scale : 1;
  return {
    id: `capture-${session}`,
    mode: /** @type {'capture'} */ ('capture'),
    monitorId: monitor.id,
    docSize: { w: Math.max(1, rect.w / scale), h: Math.max(1, rect.h / scale) },
    physSize: { w: Math.max(1, rect.w), h: Math.max(1, rect.h) },
    scale,
    frameId: session,
  };
}

/**
 * 판서 설정(state.settings)에 캡처 주석만의 값을 덮는다: 0.5초 멈춤 도형 제안은 끈다
 * (제안 수락 Enter가 캡처 복사 키와 겹침 — 도형은 도구로 고른다).
 * @param {Record<string, any> | null | undefined} settings
 */
export function annotEngineSettings(settings) {
  return { ...(settings ?? {}), 'draw.shapeOnHold': false };
}

/**
 * 문서 원점(anchor, 물리 px)이 이 창 CSS 좌표 어디인지.
 * @param {Point} anchor
 * @param {MonitorLike} monitor
 */
export function anchorToCss(anchor, monitor) {
  return physicalToClient(anchor.x, anchor.y, monitor);
}

/**
 * 범위 캔버스(왼쪽 위 = frame)에 문서를 그릴 보기 — s = 1, 원점은 anchor 자리.
 * @param {Point} anchorCss
 * @param {{ x: number, y: number }} frame  지금 범위(이 창 CSS)
 */
export function layerView(anchorCss, frame) {
  return { s: 1, tx: anchorCss.x - frame.x, ty: anchorCss.y - frame.y };
}

/**
 * 이 창 CSS 좌표 → 문서 좌표.
 * @param {number} cssX
 * @param {number} cssY
 * @param {Point} anchorCss
 * @returns {Point}
 */
export function cssToDoc(cssX, cssY, anchorCss) {
  return { x: cssX - anchorCss.x, y: cssY - anchorCss.y };
}

/** @param {number} n */
export function clampMosaicBlock(n) {
  if (!Number.isFinite(n)) return MOSAIC_BLOCK_DEFAULT;
  return Math.min(MOSAIC_BLOCK_MAX, Math.max(MOSAIC_BLOCK_MIN, Math.round(n)));
}

/**
 * Ctrl(맥 Cmd)+휠 도구 크기 한 단계 판정. 범위 고르기 휠과 같은 변환기(`ink/wheelStepper.js`)를 쓴다 —
 * 마우스 휠 칸(맥 천천히 한 칸 4.000244 px·줄·쪽 단위 포함)은 사건마다 한 단계, 트랙패드는 예전처럼 deltaY
 * `ANNOT_WHEEL_STEP`(40 px)을 모아 한 단계, Windows 고해상도 휠은 120 단위를 모아 한 단계. 제스처마다 처음 두 단계는 바로,
 * 그 뒤로는 100 ms에 한 단계까지, 관성 꼬리는 버린다. 방향이 바뀌거나 180 ms 쉬면 처음부터.
 * @param {{ platform?: 'windows' | 'macos' | (() => 'windows' | 'macos'), direction?: import('../ink/wheelStepper.js').WheelDirection }} [opts]
 */
export function createAnnotSizeWheel(opts = {}) {
  const stepper = createWheelStepper({
    platform: opts.platform ?? 'windows',
    stepPx: ANNOT_WHEEL_STEP,
    direction: opts.direction ?? CAPTURE_WHEEL_DIRECTION,
  });
  return {
    /**
     * @param {import('../ink/wheelStepper.js').WheelLike | null | undefined} event
     * @returns {-1 | 0 | 1}  위로 굴림 = +1(키우기)
     */
    push(event) {
      const d = stepper.push(event);
      return d === 0 ? 0 : d < 0 ? 1 : -1;
    },
    reset() {
      stepper.reset();
    },
  };
}

/**
 * 두 점(문서)으로 모자이크 항목. 너무 작으면 null.
 * @param {Point} a
 * @param {Point} b
 * @param {number} blockSize  논리 px
 * @param {string} id
 * @returns {import('../ink/inkEngine.js').MosaicItem | null}
 */
export function mosaicItem(a, b, blockSize, id) {
  const x = Math.min(a.x, b.x);
  const y = Math.min(a.y, b.y);
  const w = Math.abs(b.x - a.x);
  const h = Math.abs(b.y - a.y);
  if (w < MIN_DRAG_PX || h < MIN_DRAG_PX) return null;
  return /** @type {import('../ink/inkEngine.js').MosaicItem} */ (withBBox({ id, kind: 'mosaic', x, y, w, h, blockSize: clampMosaicBlock(blockSize) }));
}

/**
 * 모자이크 항목(문서) → 결과 그림 기준 물리 px 사각형(왼쪽 위 = 범위 왼쪽 위). 그림 밖은 Rust가 버린다.
 * @param {{ x: number, y: number, w: number, h: number, blockSize: number }} item
 * @param {Point} anchor
 * @param {PhysRect} rect
 * @param {number} scale
 * @returns {MosaicRect}
 */
export function mosaicToPhys(item, anchor, rect, scale) {
  const ox = anchor.x - rect.x;
  const oy = anchor.y - rect.y;
  const x0 = Math.round(ox + item.x * scale);
  const y0 = Math.round(oy + item.y * scale);
  const x1 = Math.round(ox + (item.x + item.w) * scale);
  const y1 = Math.round(oy + (item.y + item.h) * scale);
  return { x: x0, y: y0, w: Math.max(0, x1 - x0), h: Math.max(0, y1 - y0), block: Math.max(1, Math.round(item.blockSize * scale)) };
}

/**
 * 결과 층 변환(문서 → 범위 물리 px): [a, b, c, d, e, f].
 * @param {Point} anchor
 * @param {PhysRect} rect
 * @param {number} scale
 */
export function exportTransform(anchor, rect, scale) {
  return [scale, 0, 0, scale, anchor.x - rect.x, anchor.y - rect.y];
}

/**
 * 글자 항목에서 굵기·폴백 스택까지 포함해 캔버스에 그린다.
 * @param {import('../ink/canvasRender.js').Ctx2D} ctx
 * @param {any} item
 * @param {string} fallbackFamily
 */
function drawBakedTextItem(ctx, item, fallbackFamily) {
  ctx.save();
  paintTextItem(ctx, item, {
    resolvedColor: resolveInkColor(item.color, 'frame'),
    fallbackFamily,
    alwaysFormatFont: true,
  });
  ctx.restore();
}

/**
 * 주석 층에 들어 있는 글자 항목들의 고유 글꼴 목록을 뽑는다.
 * @param {ReadonlyArray<import('../ink/inkEngine.js').Item>} items
 * @param {string} [fallbackFamily]
 * @returns {Array<{ fontFamily: string, fontWeight: number, fontSize: number, sampleText: string }>}
 */
export function collectTextFonts(items, fallbackFamily = DEFAULT_FONT_FAMILY) {
  /** @type {Map<string, { fontFamily: string, fontWeight: number, fontSize: number, sampleText: string }>} */
  const map = new Map();
  for (const it of items) {
    if (!it || it.kind !== 'text') continue;
    const anyIt = /** @type {any} */ (it);
    const fontFamily = sanitizeFontName(anyIt.fontFamily) || fallbackFamily;
    const fontWeight = normalizeFontWeight(anyIt.fontWeight ?? DEFAULT_FONT_WEIGHT);
    const fontSize = Number.isFinite(anyIt.fontSize) && anyIt.fontSize > 0 ? anyIt.fontSize : 24;
    const key = `${fontFamily.toLowerCase()}|${fontWeight}`;
    if (!map.has(key)) {
      map.set(key, {
        fontFamily,
        fontWeight,
        fontSize,
        sampleText: String(anyIt.text || '가A1').slice(0, 16) || '가A1',
      });
    }
  }
  return [...map.values()];
}

/**
 * 저장·복사 이미지 굽기 전 `document.fonts.load()` 완료를 기다린다(최대 timeoutMs).
 * 불러오지 못한 글꼴은 기본 글꼴로 대체한 항목 목록과 실패 목록을 돌려준다.
 * @param {ReadonlyArray<import('../ink/inkEngine.js').Item>} items
 * @param {{
 *   fonts?: { load?: (font: string, text?: string) => Promise<unknown>, ready?: Promise<unknown> } | null,
 *   timeoutMs?: number,
 *   fallbackFamily?: string,
 * }} [opts]
 */
export async function ensureAnnotationFontsLoaded(items, opts = {}) {
  const fallbackFamily = opts.fallbackFamily ?? DEFAULT_FONT_FAMILY;
  const timeoutMs = typeof opts.timeoutMs === 'number' && opts.timeoutMs > 0 ? opts.timeoutMs : 500;
  const fonts = opts.fonts !== undefined ? opts.fonts : typeof document !== 'undefined' ? document.fonts : null;
  const specs = collectTextFonts(items, fallbackFamily);
  if (!specs.length || !fonts || typeof fonts.load !== 'function') {
    return { ok: true, loaded: /** @type {string[]} */ ([]), failed: /** @type {string[]} */ ([]), items: items.slice() };
  }

  /** @type {string[]} */
  const loaded = [];
  /** @type {string[]} */
  const failed = [];
  const failedKeys = new Set();

  const waitTimeout = (/** @type {Promise<unknown>} */ p) =>
    Promise.race([
      p.then(() => ({ timedOut: false })),
      new Promise((resolve) => setTimeout(() => resolve({ timedOut: true }), timeoutMs)),
    ]);

  await Promise.all(
    specs.map(async (spec) => {
      const desc = formatCanvasFont(spec.fontSize, spec.fontFamily, spec.fontWeight);
      const key = `${spec.fontFamily.toLowerCase()}|${spec.fontWeight}`;
      try {
        const res = /** @type {{ timedOut?: boolean }} */ (await waitTimeout(Promise.resolve(fonts.load(desc, spec.sampleText))));
        if (res?.timedOut) {
          failed.push(spec.fontFamily);
          failedKeys.add(key);
        } else {
          loaded.push(spec.fontFamily);
        }
      } catch {
        failed.push(spec.fontFamily);
        failedKeys.add(key);
      }
    }),
  );

  if (fonts.ready) {
    try {
      await waitTimeout(Promise.resolve(fonts.ready));
    } catch {
      // ignore
    }
  }

  if (failedKeys.size === 0) {
    return { ok: true, loaded, failed, items: items.slice() };
  }

  const normalizedItems = items.map((it) => {
    if (!it || it.kind !== 'text') return it;
    const anyIt = /** @type {any} */ (it);
    const fam = sanitizeFontName(anyIt.fontFamily) || fallbackFamily;
    const w = normalizeFontWeight(anyIt.fontWeight ?? DEFAULT_FONT_WEIGHT);
    if (!failedKeys.has(`${fam.toLowerCase()}|${w}`)) return it;
    return /** @type {import('../ink/inkEngine.js').Item} */ ({
      ...anyIt,
      fontFamily: fallbackFamily,
      fontWeight: DEFAULT_FONT_WEIGHT,
    });
  });

  return { ok: false, loaded, failed: [...new Set(failed)], items: normalizedItems };
}

/**
 * 물리 클립 영역을 출력 rect 로컬 좌표([cx0, cy0, cx1, cy1])로 바꾼다.
 * @param {PhysRect | null | undefined} clipRect
 * @param {PhysRect} rect
 * @returns {{ cx0: number, cy0: number, cx1: number, cy1: number } | null}
 */
function localClipBounds(clipRect, rect) {
  if (!clipRect) return null;
  const w = Math.max(0, Math.round(rect.w));
  const h = Math.max(0, Math.round(rect.h));
  const cx0 = Math.max(0, Math.round(clipRect.x - rect.x));
  const cy0 = Math.max(0, Math.round(clipRect.y - rect.y));
  const cx1 = Math.min(w, Math.round(clipRect.x + clipRect.w - rect.x));
  const cy1 = Math.min(h, Math.round(clipRect.y + clipRect.h - rect.y));
  return { cx0, cy0, cx1, cy1 };
}

/**
 * @param {MosaicRect} m
 * @param {{ cx0: number, cy0: number, cx1: number, cy1: number } | null} clip
 * @returns {MosaicRect | null}
 */
function clipMosaicRect(m, clip) {
  if (!clip) return m;
  const mx0 = Math.max(clip.cx0, m.x);
  const my0 = Math.max(clip.cy0, m.y);
  const mx1 = Math.min(clip.cx1, m.x + m.w);
  const my1 = Math.min(clip.cy1, m.y + m.h);
  if (mx1 <= mx0 || my1 <= my0) return null;
  return { x: mx0, y: my0, w: mx1 - mx0, h: my1 - my0, block: m.block };
}

/**
 * 주석 층 그리기(투명 캔버스 ctx, 범위 물리 크기). 항목 순서대로 그리되 모자이크는 **그 자리를 비운다** —
 * 먼저 그린 획 위에 모자이크를 덮으면 결과에서도 획이 모자이크 아래로 사라지게(Rust: 원본 모자이크 → 이 층 합성).
 * 화면 미리보기(canvasRender)와 같은 source-over·같은 알파(밝은 바탕 multiply 없음).
 * @param {import('../ink/canvasRender.js').Ctx2D} ctx
 * @param {ReadonlyArray<import('../ink/inkEngine.js').Item>} items
 * @param {{ anchor: Point, rect: PhysRect, scale: number, clipRect?: PhysRect | null, defaultFontFamily?: string, assetCache?: ReturnType<typeof import('../ink/elementAssetCache.js').createElementAssetCache> }} o
 * @returns {{ mosaics: MosaicRect[], painted: number }}
 */
export function renderAnnotationLayer(ctx, items, o) {
  const w = Math.max(0, Math.round(o.rect.w));
  const h = Math.max(0, Math.round(o.rect.h));
  const clip = localClipBounds(o.clipRect, o.rect);
  if (clip && (clip.cx1 <= clip.cx0 || clip.cy1 <= clip.cy0)) {
    ctx.setTransform(1, 0, 0, 1, 0, 0);
    ctx.clearRect(0, 0, o.rect.w, o.rect.h);
    return { mosaics: [], painted: 0 };
  }
  const [a, b, c, d, e, f] = exportTransform(o.anchor, o.rect, o.scale);
  ctx.setTransform(1, 0, 0, 1, 0, 0);
  ctx.clearRect(0, 0, o.rect.w, o.rect.h);
  ctx.setTransform(a, b, c, d, e, f);
  /** @type {MosaicRect[]} */
  const mosaics = [];
  let painted = 0;
  const fallback = o.defaultFontFamily || DEFAULT_FONT_FAMILY;
  for (const it of items) {
    if (it.kind === 'mosaic') {
      const clipped = clipMosaicRect(mosaicToPhys(it, o.anchor, o.rect, o.scale), clip);
      if (clipped) mosaics.push(clipped);
      ctx.clearRect(it.x, it.y, it.w, it.h);
      continue;
    }
    if (it.kind === 'text') {
      drawBakedTextItem(ctx, it, fallback);
    } else {
      drawItem(ctx, it, { background: 'frame', cachePath: true, imageScale: o.scale ?? 1, dpr: 1, assetCache: o.assetCache, exporting: true });
    }
    painted++;
  }
  if (clip) {
    ctx.setTransform(1, 0, 0, 1, 0, 0);
    if (clip.cy0 > 0) ctx.clearRect(0, 0, w, clip.cy0);
    if (clip.cy1 < h) ctx.clearRect(0, clip.cy1, w, h - clip.cy1);
    if (clip.cx0 > 0) ctx.clearRect(0, clip.cy0, clip.cx0, clip.cy1 - clip.cy0);
    if (clip.cx1 < w) ctx.clearRect(clip.cx1, clip.cy0, w - clip.cx1, clip.cy1 - clip.cy0);
  }
  return { mosaics, painted };
}

/**
 * 결과로 보낼 주석: 모자이크 목록 + (획·도형·글자가 있으면) 투명 RGBA 층.
 * 대형 캡처에서 주석이 일부 영역에만 있으면 dirty bbox 소형 캔버스만 렌더링해 4K 동기 `getImageData`를 피한다.
 * @param {ReadonlyArray<import('../ink/inkEngine.js').Item>} items
 * @param {{ anchor: Point, rect: PhysRect, scale: number, clipRect?: PhysRect | null, defaultFontFamily?: string, createCanvas: (w: number, h: number) => any, assetCache?: ReturnType<typeof import('../ink/elementAssetCache.js').createElementAssetCache> }} o
 * @returns {{ w: number, h: number, rgba: Uint8ClampedArray | null, mosaics: MosaicRect[] }}
 */
export function exportAnnotation(items, o) {
  const w = Math.max(0, Math.round(o.rect.w));
  const h = Math.max(0, Math.round(o.rect.h));
  const clip = localClipBounds(o.clipRect, o.rect);
  if (clip && (clip.cx1 <= clip.cx0 || clip.cy1 <= clip.cy0)) {
    return { w: 0, h: 0, rgba: null, mosaics: [] };
  }
  const collectMosaics = () => {
    /** @type {MosaicRect[]} */
    const list = [];
    for (const it of items) {
      if (it.kind !== 'mosaic') continue;
      const clipped = clipMosaicRect(mosaicToPhys(/** @type {any} */ (it), o.anchor, o.rect, o.scale), clip);
      if (clipped) list.push(clipped);
    }
    return list;
  };
  const hasPaint = items.some((it) => it.kind !== 'mosaic');
  if (!hasPaint || w === 0 || h === 0) {
    return { w: 0, h: 0, rgba: null, mosaics: collectMosaics() };
  }

  // 비모자이크 항목의 물리 dirty bbox 합집합 계산(clipRect가 없고 256×256 이상일 때 소형 캔버스 최적화 적용)
  const fallback = o.defaultFontFamily || DEFAULT_FONT_FAMILY;
  if (!clip && w * h >= 65536) {
    let minX = Infinity;
    let minY = Infinity;
    let maxX = -Infinity;
    let maxY = -Infinity;
    const dx = o.anchor.x - o.rect.x;
    const dy = o.anchor.y - o.rect.y;
    const s = o.scale;
    /** @type {any} */
    let measureCanvas = null;
    /** @type {any} */
    let measureCtx;
    let measurable = true;
    for (const it of items) {
      if (it.kind === 'mosaic') continue;
      const bb = it.bbox ?? itemBBox(it);
      if (!bb) continue;
      const anyIt = /** @type {any} */ (it);
      let left = bb.x;
      let right = bb.x + bb.w;
      if (it.kind === 'text') {
        // 글꼴이 폴백되면 실제 글자가 item.w(입력 때 잰 너비)보다 넓어 작은 캔버스 끝에서 잘린다 → 지금 글꼴로 다시 잰다.
        if (measureCtx === undefined) {
          measureCanvas = o.createCanvas(1, 1);
          measureCtx = measureCanvas?.getContext?.('2d') ?? null;
        }
        const ink = measureTextItemInkX(measureCtx, /** @type {any} */ (it), { fallbackFamily: fallback, alwaysFormatFont: true });
        if (!ink) {
          // 잴 수 없으면 작은 캔버스를 쓰지 않는다(전체 크기로 그려 잘림 0)
          measurable = false;
          break;
        }
        left = Math.min(left, ink.x0);
        right = Math.max(right, ink.x1);
      }
      const docPad =
        it.kind === 'text'
          ? Math.max(12, (anyIt.fontSize ?? 20) * 0.6)
          : it.kind === 'element'
            ? 4
            : Math.max(8, (anyIt.width ?? 4) * (anyIt.shape === 'arrow' ? 4 : 1.5));
      const x0 = dx + (left - docPad) * s;
      const y0 = dy + (bb.y - docPad) * s;
      const x1 = dx + (right + docPad) * s;
      const y1 = dy + (bb.y + bb.h + docPad) * s;
      if (x0 < minX) minX = x0;
      if (y0 < minY) minY = y0;
      if (x1 > maxX) maxX = x1;
      if (y1 > maxY) maxY = y1;
    }
    if (measureCanvas) {
      measureCanvas.width = 0;
      measureCanvas.height = 0;
    }
    if (measurable && Number.isFinite(minX)) {
      const bx0 = Math.max(0, Math.floor(minX) - 4);
      const by0 = Math.max(0, Math.floor(minY) - 4);
      const bx1 = Math.min(w, Math.ceil(maxX) + 4);
      const by1 = Math.min(h, Math.ceil(maxY) + 4);
      const bw = bx1 - bx0;
      const bh = by1 - by0;
      if (bw <= 0 || bh <= 0) {
        return { w: 0, h: 0, rgba: null, mosaics: collectMosaics() };
      }
      if (bw * bh <= w * h * 0.75) {
        const small = o.createCanvas(bw, bh);
        const sctx = small.getContext('2d', { willReadFrequently: true });
        const [a, b, c, d, e, f] = exportTransform(o.anchor, o.rect, o.scale);
        sctx.setTransform(1, 0, 0, 1, 0, 0);
        sctx.clearRect(0, 0, bw, bh);
        sctx.setTransform(a, b, c, d, e - bx0, f - by0);
        /** @type {MosaicRect[]} */
        const mosaics = [];
        for (const it of items) {
          if (it.kind === 'mosaic') {
            mosaics.push(mosaicToPhys(/** @type {any} */ (it), o.anchor, o.rect, o.scale));
            sctx.clearRect(it.x, it.y, it.w, it.h);
            continue;
          }
          if (it.kind === 'text') drawBakedTextItem(sctx, it, fallback);
          else drawItem(sctx, it, { background: 'frame', cachePath: true, imageScale: o.scale ?? 1, dpr: 1, assetCache: o.assetCache, exporting: true });
        }
        const patch = sctx.getImageData(0, 0, bw, bh).data;
        small.width = 0;
        small.height = 0;
        const full = new Uint8ClampedArray(w * h * 4);
        const rowBytes = bw * 4;
        const dstStride = w * 4;
        for (let r = 0; r < bh; r++) {
          full.set(patch.subarray(r * rowBytes, (r + 1) * rowBytes), (by0 + r) * dstStride + bx0 * 4);
        }
        return { w, h, rgba: full, mosaics };
      }
    }
  }

  const canvas = o.createCanvas(w, h);
  const ctx = canvas.getContext('2d', { willReadFrequently: true });
  const { mosaics } = renderAnnotationLayer(ctx, items, o);
  const rgba = ctx.getImageData(0, 0, w, h).data;
  // 캔버스 메모리는 바로 돌려준다
  canvas.width = 0;
  canvas.height = 0;
  return { w, h, rgba, mosaics };
}

/**
 * 글꼴 불러오기를 기다린 뒤 주석 층을 내보낸다(R2-TXT-3).
 * @param {ReadonlyArray<import('../ink/inkEngine.js').Item>} items
 * @param {{
 *   anchor: Point,
 *   rect: PhysRect,
 *   scale: number,
 *   clipRect?: PhysRect | null,
 *   defaultFontFamily?: string,
 *   createCanvas: (w: number, h: number) => any,
 *   fonts?: { load?: (font: string, text?: string) => Promise<unknown>, ready?: Promise<unknown> } | null,
 *   timeoutMs?: number,
 *   assetCache?: ReturnType<typeof import('../ink/elementAssetCache.js').createElementAssetCache>,
 *   elementTimeoutMs?: number,
 * }} o
 */
export async function exportAnnotationAsync(items, o) {
  const [res, elemRes] = await Promise.all([
    ensureAnnotationFontsLoaded(items, {
      fonts: o.fonts,
      timeoutMs: o.timeoutMs,
      fallbackFamily: o.defaultFontFamily || DEFAULT_FONT_FAMILY,
    }),
    items?.some((it) => it?.kind === 'element' && it.assetKind !== 'parametric')
      ? (o.assetCache ?? defaultElementAssetCache).ensureElementsDecoded(items, {
          timeoutMs: o.elementTimeoutMs ?? 2500,
          scale: o.scale ?? 1,
          dpr: 1,
          resolveColor: (it) => resolveInkColor(it.color ?? 'R', 'frame'),
        })
      : Promise.resolve({ ok: true, failedIds: [] }),
  ]);
  const out = exportAnnotation(res.items, o);
  return {
    ...out,
    fontFallback: !res.ok,
    failedFonts: res.failed,
    elementFallback: !elemRes.ok,
    failedElements: elemRes.failedIds,
  };
}

/**
 * 모자이크 미리보기 원본: 이 모니터 정지 이미지를 문서 원점(anchor)에서 시작하게 옮긴 캔버스 계획(물리 px).
 * drawMosaic은 문서 좌표 × imageScale(= 배율)로 이 캔버스를 읽는다. anchor가 모니터 오른쪽·아래 밖이면 null.
 * @param {Point} anchor
 * @param {MonitorLike} monitor
 * @returns {{ w: number, h: number, dx: number, dy: number, dw: number, dh: number } | null}
 */
export function mosaicSourcePlan(anchor, monitor) {
  const b = monitor.bounds;
  const w = b.x + b.w - anchor.x;
  const h = b.y + b.h - anchor.y;
  if (w <= 0 || h <= 0) return null;
  return { w, h, dx: b.x - anchor.x, dy: b.y - anchor.y, dw: b.w, dh: b.h };
}

const ARROWS = new Set(['ArrowLeft', 'ArrowRight', 'ArrowUp', 'ArrowDown']);

/**
 * 주석이 있는 동안 키를 어디로: 글자/검색 입력 중 = 입력 상자 · 도구를 고른 동안 Esc = 도구만 해제(주석 유지, 메인 결정) ·
 * 실행 취소/다시 실행(d-undo·d-redo 설정 키) = 엔진 · 도구를 고른 동안 방향키 = 삼킴(범위 조정은 도구를 해제한 뒤) ·
 * 나머지 = 캡처(Rust가 Esc 취소·Enter·Ctrl+S 판정 — 도구가 없을 때 Esc는 캡처 취소).
 * @param {import('../ink/drawKeys.js').KeyEventLike} event
 * @param {{ editing: boolean, panelInputFocused?: boolean, toolActive: boolean, keymap: Map<string, string> | null, platform?: 'windows' | 'macos' }} o
 * @returns {'text' | 'release' | 'undo' | 'redo' | 'swallow' | 'capture'}
 */
export function annotKeyRoute(event, o) {
  if (o.editing || o.panelInputFocused) return 'text';
  const esc = event.code === 'Escape' || event.key === 'Escape';
  if (o.toolActive && esc && !event.ctrlKey && !event.altKey && !event.metaKey && !event.shiftKey && !event.isComposing) return 'release';
  const id = o.keymap ? matchDrawKey(event, o.keymap, o.platform ?? 'windows') : null;
  if (id === 'd-undo') return 'undo';
  if (id === 'd-redo') return 'redo';
  if (o.toolActive && event.code && ARROWS.has(event.code)) return 'swallow';
  return 'capture';
}

/**
 * 캡처 확정 후 도구·색·굵기·스타일·지우기·스포이트 단축키 판정(안 1-B 통합 키맵).
 * - 레거시 마이그레이션 충돌 등으로 `c-*` 확정 캡처 키(`c-pin`, `c-save`, `c-copy` 등) 또는 고정 `Ctrl/Cmd+C`가 매칭되면 캡처로 양보한다.
 * - `d-*` 통합 키맵(`1~5`, `P/H/T/X`, `R/Y/G/O/B/L`, `Shift+W/K`, `I`, `E`) 및 `[` `]` 크기 조절을 처리한다.
 * @param {import('../ink/drawKeys.js').KeyEventLike} event
 * @param {{
 *   editing?: boolean,
 *   panelInputFocused?: boolean,
 *   eyedropper?: boolean,
 *   confirmed?: boolean,
 *   toolActive?: boolean,
 *   panelOpen?: boolean,
 *   keymap?: Map<string, string> | null,
 *   captureKeymap?: Map<string, string> | null,
 *   platform?: 'windows' | 'macos',
 * }} o
 * @returns {
 *   | { type: 'text' | 'commitText' | 'cancelEyedropper' | 'closePanel' | 'style' | 'clear' }
 *   | { type: 'tool', id: string }
 *   | { type: 'stamp', mode: 'number' | 'check' }
 *   | { type: 'color', code: string }
 *   | { type: 'size', dir: -1 | 1, large: boolean }
 *   | null
 * }
 */
export function matchCaptureAnnotKey(event, o) {
  if (!event || isComposingEvent(event)) return null;
  const platform = o.platform === 'macos' ? 'macos' : 'windows';
  const hasPrimaryMod = Boolean(event.ctrlKey || event.metaKey || event.altKey);
  const esc = event.code === 'Escape' || event.key === 'Escape';
  if (o.editing) {
    if (esc && !hasPrimaryMod && !event.shiftKey) return { type: 'commitText' };
    return { type: 'text' };
  }
  if (o.panelInputFocused) {
    if (esc && !hasPrimaryMod && !event.shiftKey) return { type: 'closePanel' };
    return { type: 'text' };
  }
  if (o.eyedropper && esc && !event.shiftKey && !hasPrimaryMod) return { type: 'cancelEyedropper' };
  if (o.panelOpen && !o.toolActive && esc && !event.shiftKey && !hasPrimaryMod) {
    return { type: 'closePanel' };
  }
  if (!o.confirmed) return null;

  const drawKeymap = o.keymap ?? DEFAULT_DRAW_KEYMAPS[platform];
  const captureKeymap = o.captureKeymap ?? DEFAULT_CAPTURE_KEYMAPS[platform];

  // 고정 복사 별칭(Ctrl+C / Cmd+C)과 활성 캡처 단축키(c-pin = Ctrl+V 등)를 먼저 보호한다
  const isFixedPrimaryCopy =
    event.code === 'KeyC' &&
    !event.altKey &&
    !event.shiftKey &&
    (platform === 'macos' ? Boolean(event.metaKey && !event.ctrlKey) : Boolean(event.ctrlKey && !event.metaKey));
  if (isFixedPrimaryCopy) return null;

  const combo = eventToCombo(event, platform);
  const capId = combo ? captureKeymap?.get(combo) ?? null : null;
  if (capId) {
    if (!CAPTURE_RANGE_ONLY_SET.has(capId) || !(o.toolActive || o.panelOpen)) {
      return null;
    }
  }

  if (o.toolActive) {
    const bracket = matchDrawSizeBracketKey(event, drawKeymap, platform);
    if (bracket) return { type: 'size', dir: bracket.dir, large: bracket.large };
  }

  const drawId = matchDrawKey(event, drawKeymap, platform);
  if (!drawId) return null;

  if (drawId === 'd-number') return { type: 'stamp', mode: 'number' };
  if (drawId === 'd-check') return { type: 'stamp', mode: 'check' };

  const sharedTool = /** @type {Record<string, string>} */ (CAPTURE_SHARED_TOOL_KEYS)[drawId];
  if (sharedTool) return { type: 'tool', id: sharedTool };
  if (drawId === 'd-style') return { type: 'style' };

  if (o.panelOpen || o.toolActive) {
    const color = /** @type {Record<string, string>} */ (DRAW_COLOR_KEYS)[drawId];
    if (color) return { type: 'color', code: color };
  }

  if (o.toolActive) {
    if (drawId === 'd-clear') return { type: 'clear' };
    if (drawId === 'd-wup') return { type: 'size', dir: 1, large: false };
    if (drawId === 'd-wdown') return { type: 'size', dir: -1, large: false };
  }

  return null;
}

/**
 * 주석 항목들의 문서 bbox 합집합을 오버레이 CSS 좌표의 고정 백버퍼 사각형으로 계산한다.
 * `liveClip` 드래그(축소·확장·이동) 중 캔버스 재할당·재배이크가 일어나지 않도록 `currentBaked`를 포함한다.
 * @param {ReadonlyArray<any>} items
 * @param {{ x: number, y: number }} anchorCss
 * @param {{ x: number, y: number, width: number, height: number } | null | undefined} currentBaked
 * @param {number} [pad=4]
 * @returns {{ x: number, y: number, width: number, height: number }}
 */
export function computeContentBakedRect(items, anchorCss, currentBaked, pad = 4) {
  let x0 = Infinity;
  let y0 = Infinity;
  let x1 = -Infinity;
  let y1 = -Infinity;
  for (const it of items ?? []) {
    if (!it) continue;
    const bb = it.bbox ?? itemBBox(it);
    if (!bb || !(bb.w >= 0) || !(bb.h >= 0)) continue;
    const lx = anchorCss.x + bb.x - pad;
    const ly = anchorCss.y + bb.y - pad;
    const rx = anchorCss.x + bb.x + bb.w + pad;
    const by = anchorCss.y + bb.y + bb.h + pad;
    if (lx < x0) x0 = lx;
    if (ly < y0) y0 = ly;
    if (rx > x1) x1 = rx;
    if (by > y1) y1 = by;
  }
  if (!Number.isFinite(x0)) {
    return currentBaked
      ? { x: currentBaked.x, y: currentBaked.y, width: Math.max(1, currentBaked.width), height: Math.max(1, currentBaked.height) }
      : { x: anchorCss.x, y: anchorCss.y, width: 1, height: 1 };
  }
  if (currentBaked && currentBaked.width > 0 && currentBaked.height > 0) {
    x0 = Math.min(x0, currentBaked.x);
    y0 = Math.min(y0, currentBaked.y);
    x1 = Math.max(x1, currentBaked.x + currentBaked.width);
    y1 = Math.max(y1, currentBaked.y + currentBaked.height);
  }
  return {
    x: x0,
    y: y0,
    width: Math.max(1, x1 - x0),
    height: Math.max(1, y1 - y0),
  };
}

/**
 * 고정된 `baked` 백버퍼 위에서 현재 선택 `frame` 영역만 남기도록 CSS `clip-path: inset(...)` 값을 계산한다.
 * @param {{ x: number, y: number, width: number, height: number }} baked
 * @param {{ x: number, y: number, width: number, height: number }} frame
 * @returns {string}
 */
export function computeLiveClipInset(baked, frame) {
  const bw = Math.max(0, baked.width);
  const bh = Math.max(0, baked.height);
  const fw = Math.max(0, frame.width);
  const fh = Math.max(0, frame.height);
  if (bw <= 0 || bh <= 0 || fw <= 0 || fh <= 0) {
    return 'inset(100%)';
  }
  const bRight = baked.x + bw;
  const bBottom = baked.y + bh;
  const fRight = frame.x + fw;
  const fBottom = frame.y + fh;
  if (fRight <= baked.x || frame.x >= bRight || fBottom <= baked.y || frame.y >= bBottom) {
    return 'inset(100%)';
  }
  const top = Math.max(0, frame.y - baked.y);
  const right = Math.max(0, bRight - fRight);
  const bottom = Math.max(0, bBottom - fBottom);
  const left = Math.max(0, frame.x - baked.x);
  return `inset(${top}px ${right}px ${bottom}px ${left}px)`;
}
