// 판서 2D Canvas 그리기(A §3.5) — 2D 컨텍스트를 인자로 받는 순수 함수. DOM 조회·전역 상태 없음.
// 0층 배경 · 1층 굳힌 판서(전체/1획 증분) · 2층 지금 획(dirty rect만 지우고 다시) · 내보내기 합성(물리 해상도).
// 검은 칠판에서 검정(K) 펜은 흰색으로 치환해 보인다(04 S14). 형광펜은 alpha 0.38(검은 칠판 0.45),
// 배경과 같은 캔버스에 합성할 때만(내보내기) multiply.

import { INK_COLORS, TEXT_LINE_HEIGHT } from './inkEngine.js';
import { arrowHeadPoints, itemBBox, unionRect, ARROW_HEAD_DEG } from './hitTest.js';
import { docRectToView, viewToDoc } from './coords.js';
import { BOARD_TEMPLATE_MAP, getBoardTemplate, isDarkBoard } from './boardTemplates.js';
import { resolveBoardInkColor, selectionColorForBoard } from './boardContrast.js';
import { drawBoardSurface } from './boardSurface.js';
import { measureTextItemInkX, paintTextItem } from './textStyle.js';
import { formatCanvasFont, normalizeFontWeight } from '../models/fontPicker.js';
import { drawParametricElement } from './elementParametric.js';
import { defaultElementAssetCache } from './elementAssetCache.js';

/**
 * @typedef {import('./inkEngine.js').Item} Item
 * @typedef {import('./inkEngine.js').StrokeItem} StrokeItem
 * @typedef {import('./inkEngine.js').ShapeItem} ShapeItem
 * @typedef {import('./inkEngine.js').TextItem} TextItem
 * @typedef {import('./inkEngine.js').MosaicItem} MosaicItem
 * @typedef {import('./inkEngine.js').ElementItem} ElementItem
 * @typedef {import('./inkEngine.js').InkBackground} InkBackground
 * @typedef {import('./inkEngine.js').InkDocument} InkDocument
 * @typedef {import('./coords.js').ViewTransform} ViewTransform
 * @typedef {{ x: number, y: number, w: number, h: number }} Rect
 *
 * 쓰는 2D 컨텍스트 부분(CanvasRenderingContext2D·OffscreenCanvasRenderingContext2D·시험용 기록기 모두).
 * @typedef {Object} Ctx2D
 * @property {(a: number, b: number, c: number, d: number, e: number, f: number) => void} setTransform
 * @property {(x: number, y: number, w: number, h: number) => void} clearRect
 * @property {(x: number, y: number, w: number, h: number) => void} fillRect
 * @property {(x: number, y: number, w: number, h: number) => void} strokeRect
 * @property {() => void} beginPath
 * @property {() => void} closePath
 * @property {(x: number, y: number) => void} moveTo
 * @property {(x: number, y: number) => void} lineTo
 * @property {(cx: number, cy: number, x: number, y: number) => void} quadraticCurveTo
 * @property {(x: number, y: number, rx: number, ry: number, rot: number, a0: number, a1: number) => void} ellipse
 * @property {(path?: any) => void} stroke
 * @property {() => void} fill
 * @property {(text: string, x: number, y: number) => void} fillText
 * @property {(text: string) => { width: number }} measureText
 * @property {(segments: number[]) => void} setLineDash
 * @property {(...args: any[]) => void} drawImage
 * @property {() => void} save
 * @property {() => void} restore
 * @property {any} strokeStyle
 * @property {any} fillStyle
 * @property {number} lineWidth
 * @property {string} lineCap
 * @property {string} lineJoin
 * @property {number} globalAlpha
 * @property {string} globalCompositeOperation
 * @property {string} font
 * @property {string} textBaseline
 * @property {boolean} imageSmoothingEnabled
 *
 * @typedef {Object} DrawOptions
 * @property {InkBackground} background
 * @property {boolean} [composite]   배경과 같은 캔버스(내보내기) — 밝은 바탕 형광펜 multiply
 * @property {any} [image]  모자이크 원본(배경 정지 이미지 또는 RawBgraImage)
 * @property {number} [imageScale]   배경 이미지 px / 문서 px
 * @property {number} [imageScaleX]  배경 이미지 X px / 문서 px
 * @property {number} [imageScaleY]  배경 이미지 Y px / 문서 px
 * @property {number} [imageOriginX] 배경 이미지 왼쪽 위의 문서 X 좌표(px, 기본 0)
 * @property {number} [imageOriginY] 배경 이미지 왼쪽 위의 문서 Y 좌표(px, 기본 0)
 * @property {(w: number, h: number) => any} [createCanvas]  모자이크/RawBgra 지연 변환 버퍼
 * @property {boolean} [minimalSafeOnly]  자동 고대비 보정 끔(흑/백 최소 안전 치환만)
 * @property {boolean} [cachePath]  확정 획 Path2D 캐시 사용 여부
 * @property {ViewTransform} [view]
 * @property {number} [dpr]
 * @property {number} [dprX]
 * @property {number} [dprY]
 * @property {boolean} [interacting]  조작 중 저해상도/빠른 경로 허용
 * @property {boolean} [exporting]    내보내기 렌더링(디코딩 실패 점선 자리 표시자 생략)
 * @property {ReturnType<typeof import('./elementAssetCache.js').createElementAssetCache>} [assetCache]
 */

/** 칠판 바탕 대표 색(하위 호환 white/black 별칭 포함). */
export const BOARD_COLORS = Object.freeze({
  ...Object.fromEntries(Object.entries(BOARD_TEMPLATE_MAP).map(([id, tpl]) => [id, tpl.fallbackHex])),
  white: BOARD_TEMPLATE_MAP['white-dot'].fallbackHex,
  black: BOARD_TEMPLATE_MAP['black-slate'].fallbackHex,
});
export const MARKER_OPACITY_ON_BLACK = 0.45;
/** 고르기 테두리·핸들(--ink-accent). */
export const SELECTION_COLOR = '#FF9F0A';
export const HANDLE_SIZE_PX = 8;
/** 빈 정지 이미지 자리(이미지가 아직 없을 때). */
export const FRAME_PLACEHOLDER = '#2A2B2E';

/** 확정 손획 Path2D 캐시 (실제 브라우저 2D 컨텍스트에서만 사용). */
const strokePathCache = typeof WeakMap === 'function' ? new WeakMap() : null;

/**
 * RawBgraImage(`kind === 'raw-bgra'`) 또는 일반 CanvasImageSource를 2D 그리기 가능 소스로 변환한다.
 * @param {any} img
 * @param {(w: number, h: number) => any} [createCanvas]
 */
export function resolveDrawableImage(img, createCanvas) {
  if (!img) return null;
  if (img.kind === 'raw-bgra') {
    return typeof img.toCanvasSource === 'function' ? img.toCanvasSource(createCanvas) : null;
  }
  return img;
}

/**
 * 두 사각형이 겹치는지 확인한다.
 * @param {Rect} a
 * @param {Rect} b
 */
function rectsIntersect(a, b) {
  return a.x < b.x + b.w && a.x + a.w > b.x && a.y < b.y + b.h && a.y + a.h > b.y;
}

/**
 * 표시 색: 보드 톤·배경 대비에 맞춰 비파괴 보정(어두운 보드 K→W, 밝은 보드 W→K, 저대비 리프트/싱크).
 * @param {string} code
 * @param {InkBackground} background
 * @param {{ tool?: string, minimalSafeOnly?: boolean }} [opts]
 */
export function resolveInkColor(code, background, opts = {}) {
  return resolveBoardInkColor(code, background, opts);
}

/**
 * 문서 좌표로 그리게 변환(dprX/dprY × 보기).
 * @param {Ctx2D} ctx
 * @param {ViewTransform} view
 * @param {number} dprX
 * @param {number} [dprY]
 */
export function setViewTransform(ctx, view, dprX, dprY = dprX) {
  const effY = Number.isFinite(dprY) && dprY > 0 ? dprY : dprX;
  ctx.setTransform(dprX * view.s, 0, 0, effY * view.s, dprX * view.tx, effY * view.ty);
}

/**
 * 캔버스 전체 지우기.
 * @param {Ctx2D} ctx
 * @param {number} w  백버퍼 px
 * @param {number} h
 */
export function clearCanvas(ctx, w, h) {
  ctx.setTransform(1, 0, 0, 1, 0, 0);
  ctx.clearRect(0, 0, w, h);
}

/**
 * 0층 배경: 정지 화면(frame) 또는 흰·검은 칠판.
 * WebGL2 층이 이미 정지 화면을 그렸으면(`o.skipFrameImage`) 투명하게 비워 아래 WebGL 캔버스가 보이게 한다.
 * @param {Ctx2D} ctx
 * @param {{ background: InkBackground, image?: any, createCanvas?: (w: number, h: number) => any, skipFrameImage?: boolean, zoomLinked?: boolean, bgFailed?: boolean, transparentWhenLoading?: boolean, view: ViewTransform, dpr: number, dprX?: number, dprY?: number, docSize: { w: number, h: number }, canvasW: number, canvasH: number }} o
 */
export function drawBackground(ctx, o) {
  ctx.setTransform(1, 0, 0, 1, 0, 0);
  if (o.background !== 'frame') {
    drawBoardSurface(ctx, {
      background: o.background,
      view: o.view,
      dpr: o.dpr,
      dprX: o.dprX,
      dprY: o.dprY,
      docSize: o.docSize,
      canvasW: o.canvasW,
      canvasH: o.canvasH,
      cache: /** @type {any} */ (o).surfaceCache ?? null,
      onAssetReady: /** @type {any} */ (o).onAssetReady,
    });
    return;
  }
  if (o.skipFrameImage && o.image) {
    ctx.clearRect(0, 0, o.canvasW, o.canvasH);
    return;
  }
  const drawable = resolveDrawableImage(o.image, o.createCanvas);
  if (!drawable) {
    if ((o.zoomLinked && o.bgFailed) || (o.transparentWhenLoading && !o.bgFailed)) {
      // 확대 연동 실패 또는 네이티브 정지 덮개 위에서 배경 이미지를 기다리는 동안은 불투명 회색을 깔지 않고 투명 유지
      ctx.clearRect(0, 0, o.canvasW, o.canvasH);
      return;
    }
    ctx.fillStyle = FRAME_PLACEHOLDER;
    ctx.fillRect(0, 0, o.canvasW, o.canvasH);
    return;
  }
  ctx.fillStyle = FRAME_PLACEHOLDER;
  ctx.fillRect(0, 0, o.canvasW, o.canvasH);
  const effDprX = Number.isFinite(o.dprX) && o.dprX > 0 ? o.dprX : o.dpr;
  const effDprY = Number.isFinite(o.dprY) && o.dprY > 0 ? o.dprY : effDprX;
  const imgW = /** @type {any} */ (drawable).naturalWidth || /** @type {any} */ (drawable).width || 0;
  const imgH = /** @type {any} */ (drawable).naturalHeight || /** @type {any} */ (drawable).height || 0;
  const docW = Math.max(1, o.docSize.w);
  const docH = Math.max(1, o.docSize.h);
  const stepX1 = Math.abs(imgW / (docW * effDprX) - 1) < 1e-4;
  const stepY1 = Math.abs(imgH / (docH * effDprY) - 1) < 1e-4;
  const oneToOne =
    Math.abs(o.view.s - 1) < 1e-4 &&
    Math.abs(o.view.tx) < 1e-3 &&
    Math.abs(o.view.ty) < 1e-3 &&
    imgW === o.canvasW &&
    imgH === o.canvasH &&
    stepX1 &&
    stepY1;
  if (oneToOne) {
    ctx.imageSmoothingEnabled = false;
    ctx.drawImage(drawable, 0, 0, o.canvasW, o.canvasH);
    return;
  }
  ctx.setTransform(effDprX * o.view.s, 0, 0, effDprY * o.view.s, effDprX * o.view.tx, effDprY * o.view.ty);
  ctx.imageSmoothingEnabled = true;
  if ('imageSmoothingQuality' in ctx) ctx.imageSmoothingQuality = 'high';
  ctx.drawImage(drawable, 0, 0, o.docSize.w, o.docSize.h);
}

/**
 * 필압 → 굵기 배수(0.6 ~ 1.4, 마우스 0.5 → 1).
 * @param {number} p
 */
export function pressureMul(p) {
  return 0.6 + 0.8 * (p < 0 ? 0 : p > 1 ? 1 : p);
}

/**
 * 2차 베지어 중점 연결 경로.
 * @param {Ctx2D} ctx
 * @param {ReadonlyArray<{ x: number, y: number }>} pts
 */
function tracePath(ctx, pts) {
  const n = pts.length;
  ctx.moveTo(pts[0].x, pts[0].y);
  if (n === 1) {
    ctx.lineTo(pts[0].x + 0.01, pts[0].y); // 둥근 끝으로 점
    return;
  }
  if (n === 2) {
    ctx.lineTo(pts[1].x, pts[1].y);
    return;
  }
  for (let i = 1; i < n - 1; i++) {
    const mx = (pts[i].x + pts[i + 1].x) / 2;
    const my = (pts[i].y + pts[i + 1].y) / 2;
    ctx.quadraticCurveTo(pts[i].x, pts[i].y, mx, my);
  }
  ctx.lineTo(pts[n - 1].x, pts[n - 1].y);
}

/**
 * 투명도·합성 방식.
 * @param {Ctx2D} ctx
 * @param {{ opacity: number, tool?: string }} item
 * @param {DrawOptions} o
 */
function applyAlpha(ctx, item, o) {
  const isGhost = /** @type {any} */ (item).id === 'ghost' || Boolean(/** @type {any} */ (item).isGhost);
  const marker = !isGhost && (item.tool === 'marker' || item.opacity < 1);
  if (!marker) {
    ctx.globalAlpha = isGhost ? item.opacity : 1;
    ctx.globalCompositeOperation = 'source-over';
    return;
  }
  const tpl = getBoardTemplate(o.background);
  if (tpl && tpl.tone === 'dark') {
    ctx.globalAlpha = tpl.markerAlpha ?? MARKER_OPACITY_ON_BLACK;
    ctx.globalCompositeOperation = 'source-over';
  } else if (tpl) {
    // 라이트 보드는 1× 화면과 내보내기가 완전히 일치하도록 source-over 통일(명도 대비 >= 1.25 보정 alpha 적용)
    ctx.globalAlpha = tpl.markerAlpha ?? item.opacity;
    ctx.globalCompositeOperation = 'source-over';
  } else {
    // 정지 화면(frame) 및 캡처 주석: 내보내기 시에만 multiply 유지
    ctx.globalAlpha = item.opacity;
    ctx.globalCompositeOperation = o.composite ? 'multiply' : 'source-over';
  }
}

/**
 * @param {Ctx2D} ctx
 * @param {number} width
 * @param {boolean} dashed
 */
function applyDash(ctx, width, dashed) {
  ctx.setLineDash(dashed ? [width * 2.5, width * 2] : []);
}

/**
 * 손획.
 * @param {Ctx2D} ctx
 * @param {StrokeItem} item
 * @param {DrawOptions} o
 */
export function drawStroke(ctx, item, o) {
  const pts = item.points;
  if (!pts.length) return;
  const isGhost = /** @type {any} */ (item).id === 'ghost' || Boolean(/** @type {any} */ (item).isGhost);
  const marker = !isGhost && (item.tool === 'marker' || item.opacity < 1);
  const color = resolveInkColor(item.color, o.background, { tool: marker ? 'marker' : 'pen', minimalSafeOnly: o.minimalSafeOnly });
  applyAlpha(ctx, item, o);
  ctx.strokeStyle = color;
  ctx.lineJoin = 'round';
  ctx.lineCap = marker ? (pts.length === 1 ? 'square' : 'butt') : 'round';
  applyDash(ctx, item.width, item.dashed);
  const p0 = pts[0].p ?? 0.5;
  const varying = !marker && !item.dashed && pts.some((p) => Math.abs((p.p ?? 0.5) - p0) > 0.02);
  const canPath2D =
    o.cachePath === true &&
    strokePathCache &&
    typeof Path2D === 'function' &&
    typeof CanvasRenderingContext2D === 'function' &&
    ctx instanceof CanvasRenderingContext2D;
  if (!varying) {
    ctx.lineWidth = item.width * (marker ? 1 : pressureMul(p0));
    if (canPath2D) {
      let cached = strokePathCache.get(item);
      if (!cached || cached.kind !== 'uniform' || cached.len !== pts.length) {
        const p2d = new Path2D();
        tracePath(/** @type {any} */ (p2d), pts);
        cached = { kind: 'uniform', len: pts.length, path: p2d };
        strokePathCache.set(item, cached);
      }
      ctx.stroke(cached.path);
      return;
    }
    ctx.beginPath();
    tracePath(ctx, pts);
    ctx.stroke();
    return;
  }
  // 필압이 바뀌는 확정 펜 획: 두께 5%(최소 0.2px, 최대 16구간) 단위로 양자화한 Path2D 묶음을 WeakMap에 캐시해
  // N번의 beginPath/stroke 드로우콜을 상수 개수로 줄이면서도 둥근 캡·이음새 모양을 그대로 지킨다(P1-2).
  if (canPath2D && !isGhost) {
    let cached = strokePathCache.get(item);
    if (!cached || cached.kind !== 'varying' || cached.len !== pts.length || cached.baseWidth !== item.width) {
      const step = Math.max(0.2, item.width * 0.05);
      /** @type {Map<number, { width: number, path: Path2D }>} */
      const bucketMap = new Map();
      for (let i = 1; i < pts.length; i++) {
        const a = pts[i - 1];
        const b = pts[i];
        const rawW = item.width * pressureMul(((a.p ?? 0.5) + (b.p ?? 0.5)) / 2);
        const qKey = Math.round(rawW / step);
        let bucket = bucketMap.get(qKey);
        if (!bucket) {
          bucket = { width: qKey * step, path: new Path2D() };
          bucketMap.set(qKey, bucket);
        }
        bucket.path.moveTo(a.x, a.y);
        bucket.path.lineTo(b.x, b.y);
      }
      cached = { kind: 'varying', len: pts.length, baseWidth: item.width, buckets: [...bucketMap.values()] };
      strokePathCache.set(item, cached);
    }
    for (let i = 0; i < cached.buckets.length; i++) {
      const b = cached.buckets[i];
      ctx.lineWidth = b.width;
      ctx.stroke(b.path);
    }
    return;
  }
  // 필압이 바뀌는 펜(진행 중 획·비캐시 경로): 구간마다 굵기(둥근 끝이 이음새를 메움)
  for (let i = 1; i < pts.length; i++) {
    const a = pts[i - 1];
    const b = pts[i];
    ctx.lineWidth = item.width * pressureMul(((a.p ?? 0.5) + (b.p ?? 0.5)) / 2);
    ctx.beginPath();
    ctx.moveTo(a.x, a.y);
    ctx.lineTo(b.x, b.y);
    ctx.stroke();
  }
}

/**
 * 도형: 직선 · 화살표(채운 머리) · 사각형 · 타원.
 * @param {Ctx2D} ctx
 * @param {ShapeItem} item
 * @param {DrawOptions} o
 */
export function drawShape(ctx, item, o) {
  const isGhost = /** @type {any} */ (item).id === 'ghost' || Boolean(/** @type {any} */ (item).isGhost);
  const marker = !isGhost && item.opacity < 1;
  const color = resolveInkColor(item.color, o.background, { tool: marker ? 'marker' : 'shape', minimalSafeOnly: o.minimalSafeOnly });
  applyAlpha(ctx, item, o);
  ctx.strokeStyle = color;
  ctx.fillStyle = color;
  ctx.lineWidth = item.width;
  ctx.lineCap = 'round';
  ctx.lineJoin = item.shape === 'rect' ? 'miter' : 'round';
  applyDash(ctx, item.width, item.dashed);
  const { x1, y1, x2, y2 } = item;
  ctx.beginPath();
  if (item.shape === 'line') {
    ctx.moveTo(x1, y1);
    ctx.lineTo(x2, y2);
    ctx.stroke();
  } else if (item.shape === 'arrow') {
    const head = item.headLen ?? item.width * 3.5;
    const len = Math.hypot(x2 - x1, y2 - y1);
    const back = Math.min(len, head * Math.cos((ARROW_HEAD_DEG * Math.PI) / 180));
    const k = len > 0 ? (len - back) / len : 0;
    ctx.moveTo(x1, y1);
    ctx.lineTo(x1 + (x2 - x1) * k, y1 + (y2 - y1) * k);
    ctx.stroke();
    const [l, r] = arrowHeadPoints(x1, y1, x2, y2, head);
    ctx.setLineDash([]);
    ctx.beginPath();
    ctx.moveTo(x2, y2);
    ctx.lineTo(l.x, l.y);
    ctx.lineTo(r.x, r.y);
    ctx.closePath();
    ctx.fill();
  } else if (item.shape === 'rect') {
    ctx.strokeRect(Math.min(x1, x2), Math.min(y1, y2), Math.abs(x2 - x1), Math.abs(y2 - y1));
  } else {
    ctx.ellipse((x1 + x2) / 2, (y1 + y2) / 2, Math.abs(x2 - x1) / 2, Math.abs(y2 - y1) / 2, 0, 0, Math.PI * 2);
    ctx.stroke();
  }
}

/**
 * 글꼴 문자열. `fontWeight`가 주어지면 `formatCanvasFont`로 굵기·폴백 스택까지 맞추고,
 * 생략되면 기존 단순 형식을 유지해 하위 호환성을 지킨다.
 * @param {number} fontSize
 * @param {string} fontFamily
 * @param {number | null} [fontWeight]
 */
export function fontOf(fontSize, fontFamily, fontWeight = undefined) {
  if (fontWeight != null) {
    return formatCanvasFont(fontSize, fontFamily, normalizeFontWeight(fontWeight));
  }
  return `${fontSize}px "${fontFamily}", sans-serif`;
}

/**
 * 글자 상자. 줄 높이 1.3, 위쪽 반 행간은 DOM textarea와 맞춘다.
 * @param {Ctx2D} ctx
 * @param {TextItem} item
 * @param {DrawOptions} o
 */
export function drawText(ctx, item, o) {
  paintTextItem(ctx, item, {
    resolvedColor: resolveInkColor(item.color, o.background, { tool: 'text', minimalSafeOnly: o.minimalSafeOnly }),
  });
}

/**
 * 모자이크(묶음 B): 배경 원본을 blockSize로 줄였다가 계단 그대로 키운다. 원본이 없으면 회색 칸.
 * @param {Ctx2D} ctx
 * @param {MosaicItem} item
 * @param {DrawOptions} o
 */
export function drawMosaic(ctx, item, o) {
  ctx.globalAlpha = 1;
  ctx.globalCompositeOperation = 'source-over';
  const block = Math.max(1, item.blockSize);
  const imgObj = /** @type {any} */ (o.image);
  const isRaw = imgObj?.kind === 'raw-bgra' && typeof imgObj.toRegionCanvas === 'function';
  const drawable = !isRaw ? resolveDrawableImage(o.image, o.createCanvas) : null;
  if ((isRaw || drawable) && o.createCanvas) {
    const kx = o.imageScaleX ?? o.imageScale ?? 1;
    const ky = o.imageScaleY ?? o.imageScale ?? kx;
    const ox = o.imageOriginX ?? 0;
    const oy = o.imageOriginY ?? 0;
    const dw = Number((isRaw ? imgObj.width : drawable.width ?? drawable.naturalWidth) ?? 0);
    const dh = Number((isRaw ? imgObj.height : drawable.height ?? drawable.naturalHeight) ?? 0);
    let sx = (item.x - ox) * kx;
    let sy = (item.y - oy) * ky;
    let sw = item.w * kx;
    let sh = item.h * ky;
    let dx = item.x;
    let dy = item.y;
    let dW = item.w;
    let dH = item.h;
    if (dw > 0 && dh > 0) {
      const cx0 = Math.max(0, sx);
      const cy0 = Math.max(0, sy);
      const cx1 = Math.min(dw, sx + sw);
      const cy1 = Math.min(dh, sy + sh);
      if (cx1 <= cx0 || cy1 <= cy0) return;
      sx = cx0;
      sy = cy0;
      sw = cx1 - cx0;
      sh = cy1 - cy0;
      dx = ox + sx / kx;
      dy = oy + sy / ky;
      dW = sw / kx;
      dH = sh / ky;
    }
    let srcCanvas = drawable;
    let srcX = sx;
    let srcY = sy;
    if (isRaw) {
      const rx0 = Math.max(0, Math.floor(sx) - 1);
      const ry0 = Math.max(0, Math.floor(sy) - 1);
      const rx1 = dw > 0 ? Math.min(dw, Math.ceil(sx + sw) + 1) : Math.ceil(sx + sw) + 1;
      const ry1 = dh > 0 ? Math.min(dh, Math.ceil(sy + sh) + 1) : Math.ceil(sy + sh) + 1;
      // 영역 변환 캔버스는 기본 팩토리로 따로 만든다. o.createCanvas가 재사용 버퍼(createMosaicScratch)면 아래 축소 캔버스와
      // 같은 캔버스가 돌아와, 크기를 바꾸는 순간 방금 옮긴 영역 픽셀이 지워진다(전체 변환 캔버스는 이미지가 캐시하므로 더더욱).
      const reg = imgObj.toRegionCanvas(rx0, ry0, rx1 - rx0, ry1 - ry0);
      if (!reg?.canvas) {
        srcCanvas = resolveDrawableImage(o.image);
      } else {
        srcCanvas = reg.canvas;
        srcX = sx - reg.x;
        srcY = sy - reg.y;
      }
    }
    if (srcCanvas) {
      const cw = Math.max(1, Math.ceil(dW / block));
      const ch = Math.max(1, Math.ceil(dH / block));
      const small = o.createCanvas(cw, ch);
      const sctx = small.getContext('2d');
      sctx.imageSmoothingEnabled = true;
      sctx.drawImage(srcCanvas, srcX, srcY, sw, sh, 0, 0, cw, ch);
      ctx.imageSmoothingEnabled = false;
      ctx.drawImage(small, 0, 0, cw, ch, dx, dy, dW, dH);
      ctx.imageSmoothingEnabled = true;
      return;
    }
  }
  ctx.fillStyle = '#8A8F98';
  ctx.fillRect(item.x, item.y, item.w, item.h);
}

/**
 * 요소(ElementItem) 그리기: 파라미터 벡터 또는 비오염 디코딩 캐시 이미지.
 * @param {Ctx2D} ctx
 * @param {ElementItem} item
 * @param {DrawOptions & { view?: ViewTransform, dpr?: number, dprX?: number, dprY?: number, interacting?: boolean, assetCache?: ReturnType<typeof import('./elementAssetCache.js').createElementAssetCache> }} o
 */
export function drawElement(ctx, item, o) {
  if (!(item.w > 0) || !(item.h > 0)) return;
  const alpha = Number.isFinite(item.opacity) ? Math.min(1, Math.max(0, item.opacity)) : 1;
  ctx.globalAlpha = alpha;
  const mainHex = resolveInkColor(item.color ?? 'R', o.background, { minimalSafeOnly: o.minimalSafeOnly });
  if (item.assetKind === 'parametric') {
    drawParametricElement(ctx, item, mainHex, isDarkBoard(o.background));
    return;
  }
  const viewS = o.view?.s ?? o.imageScale ?? 1;
  const dprX = Number.isFinite(o.dprX) && o.dprX > 0 ? o.dprX : o.dpr ?? 1;
  const dprY = Number.isFinite(o.dprY) && o.dprY > 0 ? o.dprY : dprX;
  const cache = o.assetCache ?? defaultElementAssetCache;
  const res = cache.getOrSchedule({
    elementId: item.elementId,
    assetKind: item.assetKind,
    assetRef: item.assetRef,
    recolorHex: item.recolorable ? mainHex : null,
    targetW: item.w * viewS * dprX,
    targetH: item.h * viewS * dprY,
    interacting: Boolean(o.interacting),
  });
  if (res.source) {
    ctx.imageSmoothingEnabled = true;
    ctx.drawImage(res.source, item.x, item.y, item.w, item.h);
    return;
  }
  if (o.exporting) return;
  ctx.strokeStyle = res.failed ? 'rgba(217, 56, 62, 0.7)' : 'rgba(128, 128, 128, 0.45)';
  ctx.lineWidth = Math.max(1, 1.5 / Math.max(0.25, viewS));
  ctx.setLineDash([4, 3]);
  ctx.strokeRect(item.x, item.y, item.w, item.h);
}

/**
 * 항목 하나(상태 저장·복원으로 감쌈).
 * @param {Ctx2D} ctx
 * @param {Item} item
 * @param {DrawOptions} o
 */
export function drawItem(ctx, item, o) {
  ctx.save();
  if (item.kind === 'stroke') drawStroke(ctx, item, o);
  else if (item.kind === 'shape') drawShape(ctx, item, o);
  else if (item.kind === 'text') drawText(ctx, item, o);
  else if (item.kind === 'mosaic') drawMosaic(ctx, item, o);
  else if (item.kind === 'element') drawElement(ctx, item, o);
  ctx.restore();
}

/**
 * 1층 전체 다시 그리기(Undo·이동·확대·바탕 바뀜). 숨긴 항목(지우는 중·옮기는 중·고치는 글자)은 뺀다.
 * @param {Ctx2D} ctx
 * @param {ReadonlyArray<Item>} items
 * @param {DrawOptions & { view: ViewTransform, dpr: number, dprX?: number, dprY?: number, canvasW: number, canvasH: number, hidden?: ReadonlySet<string>, viewBounds?: Rect }} o
 */
export function renderItems(ctx, items, o) {
  const effX = Number.isFinite(o.dprX) && o.dprX > 0 ? o.dprX : o.dpr;
  const effY = Number.isFinite(o.dprY) && o.dprY > 0 ? o.dprY : effX;
  clearCanvas(ctx, o.canvasW, o.canvasH);
  setViewTransform(ctx, o.view, effX, effY);
  const drawOpts = o.cachePath === false ? o : { ...o, cachePath: true };
  let drawn = 0;
  for (const it of items) {
    if (o.hidden?.has(it.id)) continue;
    if (o.viewBounds && !rectsIntersect(it.bbox ?? itemBBox(it), o.viewBounds)) continue;
    drawItem(ctx, it, drawOpts);
    drawn++;
  }
  return drawn;
}

/**
 * 1층 부분 재그리기(지우개·이동 시작 등): dirtyDocRect에 패딩(`ceil(4 × dpr) + 4 px`)을 둔 클립 영역 안에서
 * 겹치는 비중복 항목만 원래 z-order대로 다시 그린다.
 * @param {Ctx2D} ctx
 * @param {ReadonlyArray<Item>} items
 * @param {Rect | null | undefined} dirtyDocRect
 * @param {DrawOptions & { view: ViewTransform, dpr: number, dprX?: number, dprY?: number, canvasW: number, canvasH: number, hidden?: ReadonlySet<string> }} o
 */
export function renderItemsDirty(ctx, items, dirtyDocRect, o) {
  if (!dirtyDocRect) return 0;
  const effX = Number.isFinite(o.dprX) && o.dprX > 0 ? o.dprX : o.dpr;
  const effY = Number.isFinite(o.dprY) && o.dprY > 0 ? o.dprY : effX;
  const padX = Math.ceil(4 * effX) + 4;
  const padY = Math.ceil(4 * effY) + 4;
  const vr = docRectToView(dirtyDocRect, o.view);
  const x = Math.max(0, Math.floor(vr.x * effX) - padX);
  const y = Math.max(0, Math.floor(vr.y * effY) - padY);
  const x2 = Math.min(o.canvasW, Math.ceil((vr.x + vr.w) * effX) + padX);
  const y2 = Math.min(o.canvasH, Math.ceil((vr.y + vr.h) * effY) + padY);
  if (x2 <= x || y2 <= y) return 0;

  const cw = x2 - x;
  const ch = y2 - y;
  const tl = viewToDoc(x / effX, y / effY, o.view);
  const br = viewToDoc(x2 / effX, y2 / effY, o.view);
  const docClip = {
    x: Math.min(tl.dx, br.dx),
    y: Math.min(tl.dy, br.dy),
    w: Math.abs(br.dx - tl.dx),
    h: Math.abs(br.dy - tl.dy),
  };

  ctx.save();
  ctx.setTransform(1, 0, 0, 1, 0, 0);
  ctx.beginPath();
  /** @type {any} */ (ctx).rect(x, y, cw, ch);
  /** @type {any} */ (ctx).clip();
  ctx.clearRect(x, y, cw, ch);
  setViewTransform(ctx, o.view, effX, effY);
  const drawOpts = o.cachePath === false ? o : { ...o, cachePath: true };
  let drawn = 0;
  for (const it of items) {
    if (o.hidden?.has(it.id)) continue;
    if (!rectsIntersect(it.bbox ?? itemBBox(it), docClip)) continue;
    drawItem(ctx, it, drawOpts);
    drawn++;
  }
  ctx.restore();
  return drawn;
}

/**
 * 1층 증분: 새로 굳힌 1획만 더 그린다.
 * @param {Ctx2D} ctx
 * @param {Item} item
 * @param {DrawOptions & { view: ViewTransform, dpr: number, dprX?: number, dprY?: number }} o
 */
export function bakeItem(ctx, item, o) {
  const effX = Number.isFinite(o.dprX) && o.dprX > 0 ? o.dprX : o.dpr;
  const effY = Number.isFinite(o.dprY) && o.dprY > 0 ? o.dprY : effX;
  setViewTransform(ctx, o.view, effX, effY);
  const drawOpts = o.cachePath === false ? o : { ...o, cachePath: true };
  drawItem(ctx, item, drawOpts);
}

/**
 * 화면 CSS 사각형 → 덮는 백버퍼 정수 사각형.
 * @param {Rect} r
 * @param {number} dprX
 * @param {number} canvasW
 * @param {number} canvasH
 * @param {number} [dprY]
 * @returns {Rect | null}
 */
export function toCanvasRect(r, dprX, canvasW, canvasH, dprY = dprX) {
  const effY = Number.isFinite(dprY) && dprY > 0 ? dprY : dprX;
  const x = Math.max(0, Math.floor(r.x * dprX));
  const y = Math.max(0, Math.floor(r.y * effY));
  const x2 = Math.min(canvasW, Math.ceil((r.x + r.w) * dprX));
  const y2 = Math.min(canvasH, Math.ceil((r.y + r.h) * effY));
  if (x2 <= x || y2 <= y) return null;
  return { x, y, w: x2 - x, h: y2 - y };
}

/**
 * 2층(지금 획·고르기·호버)이 차지하는 화면 CSS 영역.
 * @param {{ items: ReadonlyArray<Item>, movedItems?: ReadonlyArray<Item>, moveOffset?: { dx: number, dy: number } | null, marquee?: Rect | null, selectionBox?: Rect | null, hoverBox?: Rect | null }} layer
 * @param {ViewTransform} view
 * @param {number} [pad]  CSS px 여유(핸들·안티에일리어싱)
 * @returns {Rect | null}
 */
export function activeViewBounds(layer, view, pad = HANDLE_SIZE_PX) {
  /** @type {Array<Rect>} */
  const rects = [];
  for (const it of layer.items) rects.push(docRectToView(it.bbox ?? itemBBox(it), view));
  if (layer.movedItems?.length && layer.moveOffset) {
    const { dx, dy } = layer.moveOffset;
    for (const it of layer.movedItems) {
      const bb = it.bbox ?? itemBBox(it);
      rects.push(docRectToView({ x: bb.x + dx, y: bb.y + dy, w: bb.w, h: bb.h }, view));
    }
  }
  if (layer.marquee) rects.push(docRectToView(layer.marquee, view));
  if (layer.selectionBox) rects.push(docRectToView(layer.selectionBox, view));
  if (layer.hoverBox) rects.push(docRectToView(layer.hoverBox, view));
  const u = unionRect(rects);
  return u ? { x: u.x - pad, y: u.y - pad, w: u.w + pad * 2, h: u.h + pad * 2 } : null;
}

/**
 * 글자 도구 호버 외곽선(선택 전 이동·편집 가능 암시).
 * @param {Ctx2D} ctx
 * @param {Rect} box  문서
 * @param {ViewTransform} view
 * @param {number} dprX
 * @param {number} [dprY]
 * @param {InkBackground} [background]
 */
export function drawHoverBox(ctx, box, view, dprX, dprY = dprX, background = 'frame') {
  const effY = Number.isFinite(dprY) && dprY > 0 ? dprY : dprX;
  const r = docRectToView(box, view);
  const selColor = selectionColorForBoard(background);
  ctx.save();
  ctx.setTransform(dprX, 0, 0, effY, 0, 0);
  ctx.globalAlpha = 0.72;
  ctx.setLineDash([4, 3]);
  ctx.strokeStyle = selColor;
  ctx.lineWidth = 1.25;
  ctx.strokeRect(r.x - 3, r.y - 3, r.w + 6, r.h + 6);
  ctx.restore();
}

/**
 * 고르기 상자·핸들(화면 CSS 단위로 그린다).
 * @param {Ctx2D} ctx
 * @param {Rect} box  문서
 * @param {ViewTransform} view
 * @param {number} dprX
 * @param {boolean} handles
 * @param {number} [dprY]
 */
export function drawSelection(ctx, box, view, dprX, handles, dprY = dprX, background = 'frame', opts = {}) {
  const effY = Number.isFinite(dprY) && dprY > 0 ? dprY : dprX;
  const r = docRectToView(box, view);
  const selColor = selectionColorForBoard(background);
  ctx.save();
  ctx.setTransform(dprX, 0, 0, effY, 0, 0);
  ctx.globalAlpha = 1;
  ctx.setLineDash([]);
  ctx.strokeStyle = selColor;
  ctx.lineWidth = 1.5;
  ctx.strokeRect(r.x - 3, r.y - 3, r.w + 6, r.h + 6);
  if (handles) {
    const hs = HANDLE_SIZE_PX;
    ctx.fillStyle = '#FFFFFF';
    for (const [cx, cy] of [
      [r.x, r.y],
      [r.x + r.w, r.y],
      [r.x, r.y + r.h],
      [r.x + r.w, r.y + r.h],
    ]) {
      ctx.fillRect(cx - hs / 2, cy - hs / 2, hs, hs);
      ctx.strokeRect(cx - hs / 2, cy - hs / 2, hs, hs);
    }
    if (opts?.eightWay) {
      const minSpan = hs * 3;
      if (r.w >= minSpan) {
        const ew = 12;
        const eh = 6;
        for (const [cx, cy] of [
          [r.x + r.w / 2, r.y],
          [r.x + r.w / 2, r.y + r.h],
        ]) {
          ctx.fillRect(cx - ew / 2, cy - eh / 2, ew, eh);
          ctx.strokeRect(cx - ew / 2, cy - eh / 2, ew, eh);
        }
      }
      if (r.h >= minSpan) {
        const ew = 6;
        const eh = 12;
        for (const [cx, cy] of [
          [r.x, r.y + r.h / 2],
          [r.x + r.w, r.y + r.h / 2],
        ]) {
          ctx.fillRect(cx - ew / 2, cy - eh / 2, ew, eh);
          ctx.strokeRect(cx - ew / 2, cy - eh / 2, ew, eh);
        }
      }
    }
  }
  ctx.restore();
}

/**
 * 끌어 고르기 사각형.
 * @param {Ctx2D} ctx
 * @param {Rect} rect  문서
 * @param {ViewTransform} view
 * @param {number} dprX
 * @param {number} [dprY]
 */
export function drawMarquee(ctx, rect, view, dprX, dprY = dprX, background = 'frame') {
  const effY = Number.isFinite(dprY) && dprY > 0 ? dprY : dprX;
  const r = docRectToView(rect, view);
  const selColor = selectionColorForBoard(background);
  ctx.save();
  ctx.setTransform(dprX, 0, 0, effY, 0, 0);
  ctx.globalAlpha = 1;
  ctx.fillStyle = selColor === '#C26204' ? 'rgba(194, 98, 4, 0.09)' : 'rgba(255, 159, 10, 0.08)';
  ctx.fillRect(r.x, r.y, r.w, r.h);
  ctx.setLineDash([4, 3]);
  ctx.strokeStyle = selColor;
  ctx.lineWidth = 1;
  ctx.strokeRect(r.x, r.y, r.w, r.h);
  ctx.restore();
}

/**
 * 2층 다시 그리기: 이전 dirty rect만 지우고 지금 획·미리보기·고르기·호버를 그린 뒤 새 dirty rect(백버퍼 px)를 돌려준다.
 * @param {Ctx2D} ctx
 * @param {{ items: ReadonlyArray<Item>, movedItems?: ReadonlyArray<Item>, moveOffset?: { dx: number, dy: number } | null, marquee?: Rect | null, selectionBox?: Rect | null, hoverBox?: Rect | null, handles?: boolean, eightWay?: boolean }} layer
 * @param {DrawOptions & { view: ViewTransform, dpr: number, dprX?: number, dprY?: number, canvasW: number, canvasH: number }} o
 * @param {Rect | null} prevDirty
 * @returns {Rect | null}
 */
export function renderActive(ctx, layer, o, prevDirty) {
  const effX = Number.isFinite(o.dprX) && o.dprX > 0 ? o.dprX : o.dpr;
  const effY = Number.isFinite(o.dprY) && o.dprY > 0 ? o.dprY : effX;
  if (prevDirty) {
    ctx.setTransform(1, 0, 0, 1, 0, 0);
    ctx.clearRect(prevDirty.x, prevDirty.y, prevDirty.w, prevDirty.h);
  }
  const bounds = activeViewBounds(layer, o.view);
  const dirty = bounds ? toCanvasRect(bounds, effX, o.canvasW, o.canvasH, effY) : null;
  if (!dirty) return null;
  const hasMoved = Boolean(layer.movedItems?.length && layer.moveOffset);
  if (layer.items.length || hasMoved) {
    setViewTransform(ctx, o.view, effX, effY);
    if (hasMoved && layer.moveOffset) {
      const moveOpts = o.cachePath === false ? o : { ...o, cachePath: true };
      ctx.save();
      /** @type {any} */ (ctx).translate?.(layer.moveOffset.dx, layer.moveOffset.dy);
      for (const it of /** @type {ReadonlyArray<Item>} */ (layer.movedItems)) {
        drawItem(ctx, it, moveOpts);
      }
      ctx.restore();
    }
    for (const it of layer.items) drawItem(ctx, it, o);
  }
  if (layer.marquee) drawMarquee(ctx, layer.marquee, o.view, effX, effY, o.background);
  if (layer.hoverBox) drawHoverBox(ctx, layer.hoverBox, o.view, effX, effY, o.background);
  if (layer.selectionBox) drawSelection(ctx, layer.selectionBox, o.view, effX, layer.handles ?? false, effY, o.background, { eightWay: Boolean(layer.eightWay) });
  return dirty;
}

/**
 * 두 백버퍼 정수 사각형의 합집합.
 * @param {Rect | null} a
 * @param {Rect | null} b
 * @returns {Rect | null}
 */
function unionCanvasRects(a, b) {
  if (!a) return b;
  if (!b) return a;
  const x = Math.min(a.x, b.x);
  const y = Math.min(a.y, b.y);
  const x2 = Math.max(a.x + a.w, b.x + b.w);
  const y2 = Math.max(a.y + a.h, b.y + b.h);
  return { x, y, w: x2 - x, h: y2 - y };
}

/**
 * 꼬리 선분(a→b)의 백버퍼 정수 bbox.
 * @param {{ x: number, y: number }} a
 * @param {{ x: number, y: number }} b
 * @param {number} docHalfW
 * @param {ViewTransform} view
 * @param {number} effX
 * @param {number} effY
 * @param {number} canvasW
 * @param {number} canvasH
 * @returns {Rect | null}
 */
function tailBackbufferRect(a, b, docHalfW, view, effX, effY, canvasW, canvasH) {
  const docR = {
    x: Math.min(a.x, b.x) - docHalfW,
    y: Math.min(a.y, b.y) - docHalfW,
    w: Math.abs(b.x - a.x) + docHalfW * 2,
    h: Math.abs(b.y - a.y) + docHalfW * 2,
  };
  const vr = docRectToView(docR, view);
  return toCanvasRect({ x: vr.x - 3, y: vr.y - 3, w: vr.w + 6, h: vr.h + 6 }, effX, canvasW, canvasH, effY);
}

/**
 * @typedef {Object} ActiveIncState
 * @property {number | null} gestureSeq
 * @property {string} color
 * @property {number} width
 * @property {boolean} varying
 * @property {number} pointCount
 * @property {number} committedIdx
 * @property {number} committedMidIdx
 * @property {Rect | null} tailRect
 * @property {any} tailBackup
 * @property {boolean} hasTailBackup
 */

/**
 * 2층 증분 그리기(A-03): 불투명·비점선·비스냅 펜 획만 `tracePath`의 확정된 중점까지 커밋하고
 * 미확정 꼬리는 백업/복원으로 매 프레임 덧그린다. 그 외(형광펜·점선·스냅·선택·뷰변경)는 `renderActive`로 폴백한다.
 * @param {Ctx2D} ctx
 * @param {{ items: ReadonlyArray<Item>, movedItems?: ReadonlyArray<Item>, moveOffset?: { dx: number, dy: number } | null, marquee?: Rect | null, selectionBox?: Rect | null, hoverBox?: Rect | null, handles?: boolean, eightWay?: boolean }} layer
 * @param {DrawOptions & { view: ViewTransform, dpr: number, dprX?: number, dprY?: number, canvasW: number, canvasH: number, activeCanvas?: any, createTailCanvas?: (w: number, h: number) => any }} o
 * @param {Rect | null} prevDirty
 * @param {ActiveIncState | null} incState
 * @returns {{ dirty: Rect | null, incState: ActiveIncState | null }}
 */
export function renderActiveIncremental(ctx, layer, o, prevDirty, incState) {
  const rawItem =
    layer.items.length === 1 &&
    !layer.movedItems?.length &&
    !layer.marquee &&
    !layer.selectionBox &&
    !layer.hoverBox
      ? layer.items[0]
      : null;
  const eligible = Boolean(
    rawItem &&
      rawItem.kind === 'stroke' &&
      rawItem.tool === 'pen' &&
      rawItem.opacity >= 1 &&
      !rawItem.dashed &&
      !/** @type {any} */ (rawItem).isGhost &&
      rawItem.id === 'preview' &&
      rawItem.points.length >= 1,
  );
  if (!eligible || !rawItem || rawItem.kind !== 'stroke') {
    return { dirty: renderActive(ctx, layer, o, prevDirty), incState: null };
  }

  const pts = rawItem.points;
  const p0 = pts[0].p ?? 0.5;
  const gSeq = /** @type {any} */ (rawItem).gestureSeq ?? null;
  const sameBase =
    incState !== null &&
    incState.gestureSeq === gSeq &&
    incState.color === rawItem.color &&
    incState.width === rawItem.width &&
    pts.length >= incState.pointCount;
  let varying = false;
  if (sameBase && incState) {
    if (incState.varying) {
      varying = true;
    } else {
      for (let i = incState.pointCount; i < pts.length; i++) {
        if (Math.abs((pts[i].p ?? 0.5) - p0) > 0.02) {
          varying = true;
          break;
        }
      }
    }
  } else {
    for (let i = 1; i < pts.length; i++) {
      if (Math.abs((pts[i].p ?? 0.5) - p0) > 0.02) {
        varying = true;
        break;
      }
    }
  }
  const canContinue = sameBase && incState !== null && incState.varying === varying;

  const effX = Number.isFinite(o.dprX) && o.dprX > 0 ? o.dprX : o.dpr;
  const effY = Number.isFinite(o.dprY) && o.dprY > 0 ? o.dprY : effX;
  const bounds = activeViewBounds(layer, o.view);
  const nextDirty = bounds ? toCanvasRect(bounds, effX, o.canvasW, o.canvasH, effY) : null;

  const color = resolveInkColor(rawItem.color, o.background, {
    tool: 'pen',
    minimalSafeOnly: o.minimalSafeOnly,
  });

  /**
   * @param {Rect | null} tr
   * @param {ActiveIncState} st
   */
  const snapshotTail = (tr, st) => {
    st.tailRect = tr;
    st.hasTailBackup = false;
    if (!tr || !o.activeCanvas) return;
    if (!st.tailBackup && o.createTailCanvas) {
      st.tailBackup = o.createTailCanvas(tr.w, tr.h);
    }
    const bCanvas = st.tailBackup;
    if (!bCanvas) return;
    if (bCanvas.width < tr.w) bCanvas.width = tr.w;
    if (bCanvas.height < tr.h) bCanvas.height = tr.h;
    const bCtx = bCanvas.getContext?.('2d');
    if (!bCtx) return;
    bCtx.setTransform(1, 0, 0, 1, 0, 0);
    bCtx.clearRect(0, 0, tr.w, tr.h);
    bCtx.drawImage(o.activeCanvas, tr.x, tr.y, tr.w, tr.h, 0, 0, tr.w, tr.h);
    st.hasTailBackup = true;
  };

  if (!canContinue) {
    if (prevDirty) {
      ctx.setTransform(1, 0, 0, 1, 0, 0);
      ctx.clearRect(prevDirty.x, prevDirty.y, prevDirty.w, prevDirty.h);
    }
    const st = /** @type {ActiveIncState} */ ({
      gestureSeq: gSeq,
      color: rawItem.color,
      width: rawItem.width,
      varying,
      pointCount: pts.length,
      committedIdx: pts.length - 1,
      committedMidIdx: 0,
      tailRect: null,
      tailBackup: incState?.tailBackup ?? null,
      hasTailBackup: false,
    });
    if (!nextDirty) return { dirty: null, incState: st };

    setViewTransform(ctx, o.view, effX, effY);
    applyAlpha(ctx, rawItem, o);
    ctx.strokeStyle = color;
    ctx.lineJoin = 'round';
    ctx.lineCap = 'round';
    ctx.setLineDash([]);

    if (varying) {
      if (pts.length === 1) {
        ctx.lineWidth = rawItem.width * pressureMul(p0);
        ctx.beginPath();
        ctx.moveTo(pts[0].x, pts[0].y);
        ctx.lineTo(pts[0].x + 0.01, pts[0].y);
        ctx.stroke();
      } else {
        for (let i = 1; i < pts.length; i++) {
          const a = pts[i - 1];
          const b = pts[i];
          ctx.lineWidth = rawItem.width * pressureMul(((a.p ?? 0.5) + (b.p ?? 0.5)) / 2);
          ctx.beginPath();
          ctx.moveTo(a.x, a.y);
          ctx.lineTo(b.x, b.y);
          ctx.stroke();
        }
      }
      return { dirty: nextDirty, incState: st };
    }

    const lw = rawItem.width * pressureMul(p0);
    ctx.lineWidth = lw;
    if (pts.length <= 2) {
      const a = pts[0];
      const b = pts.length === 2 ? pts[1] : { x: a.x + 0.01, y: a.y };
      const tr = tailBackbufferRect(a, b, lw / 2, o.view, effX, effY, o.canvasW, o.canvasH);
      snapshotTail(tr, st);
      ctx.beginPath();
      ctx.moveTo(a.x, a.y);
      ctx.lineTo(b.x, b.y);
      ctx.stroke();
      return { dirty: nextDirty, incState: st };
    }

    const lastMid = pts.length - 2;
    ctx.beginPath();
    ctx.moveTo(pts[0].x, pts[0].y);
    for (let i = 1; i <= lastMid; i++) {
      const mx = (pts[i].x + pts[i + 1].x) / 2;
      const my = (pts[i].y + pts[i + 1].y) / 2;
      ctx.quadraticCurveTo(pts[i].x, pts[i].y, mx, my);
    }
    ctx.stroke();
    st.committedMidIdx = lastMid;

    const tailA = {
      x: (pts[lastMid].x + pts[lastMid + 1].x) / 2,
      y: (pts[lastMid].y + pts[lastMid + 1].y) / 2,
    };
    const tailB = pts[pts.length - 1];
    const tr = tailBackbufferRect(tailA, tailB, lw / 2, o.view, effX, effY, o.canvasW, o.canvasH);
    snapshotTail(tr, st);
    ctx.beginPath();
    ctx.moveTo(tailA.x, tailA.y);
    ctx.lineTo(tailB.x, tailB.y);
    ctx.stroke();
    return { dirty: nextDirty, incState: st };
  }

  // 증분 이어 그리기
  if (pts.length === incState.pointCount) {
    return { dirty: prevDirty, incState };
  }

  if (varying) {
    setViewTransform(ctx, o.view, effX, effY);
    applyAlpha(ctx, rawItem, o);
    ctx.strokeStyle = color;
    ctx.lineJoin = 'round';
    ctx.lineCap = 'round';
    ctx.setLineDash([]);
    for (let i = Math.max(1, incState.committedIdx + 1); i < pts.length; i++) {
      const a = pts[i - 1];
      const b = pts[i];
      ctx.lineWidth = rawItem.width * pressureMul(((a.p ?? 0.5) + (b.p ?? 0.5)) / 2);
      ctx.beginPath();
      ctx.moveTo(a.x, a.y);
      ctx.lineTo(b.x, b.y);
      ctx.stroke();
    }
    incState.committedIdx = pts.length - 1;
    incState.pointCount = pts.length;
    return { dirty: unionCanvasRects(prevDirty, nextDirty), incState };
  }

  // 일정 필압: 직전 미확정 꼬리 복원 → 새 확정 중점 커밋 → 새 꼬리 백업 및 덧그리기
  const prevTr = incState.tailRect;
  if (prevTr) {
    ctx.setTransform(1, 0, 0, 1, 0, 0);
    ctx.clearRect(prevTr.x, prevTr.y, prevTr.w, prevTr.h);
    if (incState.hasTailBackup && incState.tailBackup) {
      ctx.drawImage(incState.tailBackup, 0, 0, prevTr.w, prevTr.h, prevTr.x, prevTr.y, prevTr.w, prevTr.h);
    }
  }

  setViewTransform(ctx, o.view, effX, effY);
  applyAlpha(ctx, rawItem, o);
  ctx.strokeStyle = color;
  ctx.lineJoin = 'round';
  ctx.lineCap = 'round';
  ctx.setLineDash([]);
  const lw = rawItem.width * pressureMul(p0);
  ctx.lineWidth = lw;

  if (pts.length >= 3 && pts.length - 2 > incState.committedMidIdx) {
    const startIdx = incState.committedMidIdx;
    const sx = startIdx === 0 ? pts[0].x : (pts[startIdx].x + pts[startIdx + 1].x) / 2;
    const sy = startIdx === 0 ? pts[0].y : (pts[startIdx].y + pts[startIdx + 1].y) / 2;
    ctx.beginPath();
    ctx.moveTo(sx, sy);
    const lastMid = pts.length - 2;
    for (let i = startIdx + 1; i <= lastMid; i++) {
      const mx = (pts[i].x + pts[i + 1].x) / 2;
      const my = (pts[i].y + pts[i + 1].y) / 2;
      ctx.quadraticCurveTo(pts[i].x, pts[i].y, mx, my);
    }
    ctx.stroke();
    incState.committedMidIdx = lastMid;
  }

  const tailA =
    pts.length >= 3
      ? {
          x: (pts[pts.length - 2].x + pts[pts.length - 1].x) / 2,
          y: (pts[pts.length - 2].y + pts[pts.length - 1].y) / 2,
        }
      : pts[0];
  const tailB = pts[pts.length - 1];
  const tr = tailBackbufferRect(tailA, tailB, lw / 2, o.view, effX, effY, o.canvasW, o.canvasH);
  snapshotTail(tr, incState);
  ctx.beginPath();
  ctx.moveTo(tailA.x, tailA.y);
  ctx.lineTo(tailB.x, tailB.y);
  ctx.stroke();
  incState.pointCount = pts.length;
  return { dirty: unionCanvasRects(prevDirty, nextDirty), incState };
}

/**
 * 두 ID 집합이 정확히 같은지 비교한다.
 * @param {ReadonlySet<string>} a
 * @param {ReadonlySet<string>} b
 */
export function sameIdSet(a, b) {
  if (a === b) return true;
  if (a.size !== b.size) return false;
  for (const id of a) if (!b.has(id)) return false;
  return true;
}

/**
 * 직전 숨김 집합과 새 숨김 집합의 대칭 차집합(새로 숨겨졌거나 복원된 항목)의 문서 bbox 합집합을 구한다.
 * @param {ReadonlyArray<Item>} items
 * @param {ReadonlySet<string>} prevHidden
 * @param {ReadonlySet<string>} nextHidden
 * @returns {Rect | null}
 */
export function hiddenDiffBBox(items, prevHidden, nextHidden) {
  /** @type {Rect[]} */
  const rects = [];
  for (const it of items) {
    if (prevHidden.has(it.id) !== nextHidden.has(it.id)) {
      rects.push(it.bbox ?? itemBBox(it));
    }
  }
  return unionRect(rects);
}

/**
 * 보기 변환이 기본 1× 항등 상태인지 판정한다.
 * @param {ViewTransform | null | undefined} v
 */
function isIdentityView(v) {
  return !v || (Math.abs((v.s ?? 1) - 1) < 1e-4 && Math.abs(v.tx ?? 0) < 1e-3 && Math.abs(v.ty ?? 0) < 1e-3);
}

/**
 * 내보내기 합성(4.7): 배경 + 한 장의 모든 항목을 물리 해상도로. ctx는 physSize 크기 캔버스.
 * `o.view`가 주어지면 현재 확대·이동 시야 그대로 모니터 물리 해상도에 합성하고,
 * 생략되면 1× 전체 모니터를 그린다(하위 호환).
 * @param {Ctx2D} ctx
 * @param {InkDocument} doc
 * @param {{ image?: CanvasImageSource | null, pageIndex?: number, createCanvas?: (w: number, h: number) => any, minimalSafeOnly?: boolean, view?: ViewTransform | null, assetCache?: ReturnType<typeof import('./elementAssetCache.js').createElementAssetCache> }} [o]
 */
export function renderDocument(ctx, doc, o = {}) {
  const page = doc.pages[o.pageIndex ?? doc.activePage];
  const kx = doc.physSize.w / doc.docSize.w;
  const ky = doc.physSize.h / doc.docSize.h;
  const view = o.view ?? { s: 1, tx: 0, ty: 0 };
  const background = page.background;
  ctx.setTransform(1, 0, 0, 1, 0, 0);
  ctx.globalAlpha = 1;
  ctx.globalCompositeOperation = 'source-over';
  const drawable = resolveDrawableImage(o.image, o.createCanvas);
  if (background === 'frame') {
    ctx.fillStyle = FRAME_PLACEHOLDER;
    ctx.fillRect(0, 0, doc.physSize.w, doc.physSize.h);
    if (drawable) {
      if (isIdentityView(view)) {
        ctx.drawImage(drawable, 0, 0, doc.physSize.w, doc.physSize.h);
      } else {
        setViewTransform(ctx, view, kx, ky);
        ctx.imageSmoothingEnabled = true;
        if ('imageSmoothingQuality' in ctx) ctx.imageSmoothingQuality = 'high';
        ctx.drawImage(drawable, 0, 0, doc.docSize.w, doc.docSize.h);
      }
    }
  } else {
    drawBoardSurface(ctx, {
      background,
      view,
      dpr: kx,
      dprX: kx,
      dprY: ky,
      docSize: doc.docSize,
      canvasW: doc.physSize.w,
      canvasH: doc.physSize.h,
      cache: null,
    });
  }
  setViewTransform(ctx, view, kx, ky);
  const imgW = /** @type {any} */ (drawable)?.naturalWidth || /** @type {any} */ (drawable)?.width || 0;
  const imgH = /** @type {any} */ (drawable)?.naturalHeight || /** @type {any} */ (drawable)?.height || 0;
  const imageScaleX = imgW > 0 ? imgW / doc.docSize.w : kx;
  const imageScaleY = imgH > 0 ? imgH / doc.docSize.h : ky;
  /** @type {DrawOptions} */
  const opts = {
    background,
    composite: true,
    image: drawable ?? null,
    imageScale: kx,
    imageScaleX,
    imageScaleY,
    view,
    dprX: kx,
    dprY: ky,
    assetCache: o.assetCache,
    exporting: true,
    createCanvas: o.createCanvas,
    minimalSafeOnly: o.minimalSafeOnly,
  };
  for (const it of page.items) drawItem(ctx, it, opts);
}

/**
 * N-06: 내보내기(`Ctrl+C`/`Ctrl+S`/다운로드)용 물리 RGBA 바이트 생성.
 * `background === 'frame'` + `raw-bgra` 원시 프레임이 동일 해상도이고 항등 보기일 때 배경은 `writeRgba`로 즉시 채우고,
 * 항목이 비었으면 0 캔버스, 일부 영역에만 있으면 dirty bbox 소형 캔버스만 렌더링한다.
 * @param {InkDocument} doc
 * @param {{ image?: any, pageIndex?: number, createCanvas?: (w: number, h: number) => any, minimalSafeOnly?: boolean, view?: ViewTransform | null, assetCache?: ReturnType<typeof import('./elementAssetCache.js').createElementAssetCache> }} [o]
 * @returns {Uint8ClampedArray | null}
 */
export function exportDrawDocumentRgba(doc, o = {}) {
  const w = Math.max(0, Math.round(doc.physSize.w));
  const h = Math.max(0, Math.round(doc.physSize.h));
  if (w === 0 || h === 0) return null;
  const page = doc.pages[o.pageIndex ?? doc.activePage];
  const imgObj = /** @type {any} */ (o.image);
  const view = o.view ?? { s: 1, tx: 0, ty: 0 };
  const kx = w / doc.docSize.w;
  const ky = h / doc.docSize.h;
  const factory =
    o.createCanvas ??
    ((mw, mh) => {
      if (typeof OffscreenCanvas === 'function') return new OffscreenCanvas(mw, mh);
      if (typeof document !== 'undefined') return Object.assign(document.createElement('canvas'), { width: mw, height: mh });
      return null;
    });

  if (
    isIdentityView(view) &&
    page?.background === 'frame' &&
    imgObj?.kind === 'raw-bgra' &&
    imgObj.width === w &&
    imgObj.height === h &&
    imgObj.data instanceof Uint8Array &&
    imgObj.data.byteLength >= w * h * 4
  ) {
    const out = new Uint8ClampedArray(w * h * 4);
    if (typeof imgObj.writeRgba === 'function') {
      imgObj.writeRgba(out);
    } else {
      const src = imgObj.data;
      for (let i = 0; i < w * h * 4; i += 4) {
        out[i] = src[i + 2];
        out[i + 1] = src[i + 1];
        out[i + 2] = src[i];
        out[i + 3] = 255;
      }
    }
    if (page.items.length === 0) return out;

    let minX = Infinity;
    let minY = Infinity;
    let maxX = -Infinity;
    let maxY = -Infinity;
    /** @type {any} */
    let measureCanvas = null;
    /** @type {any} */
    let measureCtx;
    let measurable = true;
    for (const it of page.items) {
      const bb = it.bbox ?? itemBBox(it);
      if (!bb) continue;
      const anyIt = /** @type {any} */ (it);
      let left = bb.x;
      let right = bb.x + bb.w;
      if (it.kind === 'text' && measurable) {
        // 입력 때 잰 item.w와 지금 글꼴의 실제 폭이 다르면(글꼴 폴백·늦은 로드) 작은 캔버스 끝에서 글자가 잘린다 → 다시 잰다.
        if (measureCtx === undefined) {
          measureCanvas = factory(1, 1);
          measureCtx = measureCanvas?.getContext?.('2d') ?? null;
        }
        const ink = measureTextItemInkX(measureCtx, /** @type {any} */ (it));
        if (ink) {
          left = Math.min(left, ink.x0);
          right = Math.max(right, ink.x1);
        } else {
          measurable = false; // 잴 수 없으면 아래에서 전체 크기 경로로 그린다
        }
      }
      const docPad =
        it.kind === 'text'
          ? Math.max(12, (anyIt.fontSize ?? 20) * 0.6)
          : it.kind === 'mosaic' || it.kind === 'element'
            ? 4
            : Math.max(8, (anyIt.width ?? 4) * (anyIt.shape === 'arrow' ? 4 : 1.5));
      const x0 = (left - docPad) * kx;
      const y0 = (bb.y - docPad) * ky;
      const x1 = (right + docPad) * kx;
      const y1 = (bb.y + bb.h + docPad) * ky;
      if (x0 < minX) minX = x0;
      if (y0 < minY) minY = y0;
      if (x1 > maxX) maxX = x1;
      if (y1 > maxY) maxY = y1;
    }
    if (measureCanvas) {
      measureCanvas.width = 0;
      measureCanvas.height = 0;
    }
    if (!Number.isFinite(minX)) return out;
    const bx0 = Math.max(0, Math.floor(minX) - 4);
    const by0 = Math.max(0, Math.floor(minY) - 4);
    const bx1 = Math.min(w, Math.ceil(maxX) + 4);
    const by1 = Math.min(h, Math.ceil(maxY) + 4);
    const bw = bx1 - bx0;
    const bh = by1 - by0;
    if (bw <= 0 || bh <= 0) return out;

    if (measurable && bw * bh <= w * h * 0.75) {
      const small = factory(bw, bh);
      const sctx = small?.getContext?.('2d', { willReadFrequently: true });
      if (small && sctx) {
        sctx.setTransform(1, 0, 0, 1, 0, 0);
        // out에서 해당 패치 배경을 복사해 형광펜 multiply와 모자이크 주변 경계가 정확히 일치하게 함
        const rowBytes = bw * 4;
        const srcStride = w * 4;
        if (typeof sctx.createImageData === 'function' && typeof sctx.putImageData === 'function') {
          const bgPatch = sctx.createImageData(bw, bh);
          for (let r = 0; r < bh; r++) {
            const off = (by0 + r) * srcStride + bx0 * 4;
            bgPatch.data.set(out.subarray(off, off + rowBytes), r * rowBytes);
          }
          sctx.putImageData(bgPatch, 0, 0);
        } else if (typeof ImageData === 'function' && typeof sctx.putImageData === 'function') {
          const patchArr = new Uint8ClampedArray(bw * bh * 4);
          for (let r = 0; r < bh; r++) {
            const off = (by0 + r) * srcStride + bx0 * 4;
            patchArr.set(out.subarray(off, off + rowBytes), r * rowBytes);
          }
          sctx.putImageData(new ImageData(patchArr, bw, bh), 0, 0);
        }
        // renderItems는 첫 줄에서 캔버스를 지운다(clearCanvas) — 방금 깐 배경 패치가 사라져 결과에 투명 사각 구멍이 나고
        // 형광펜 multiply도 배경 없이 합성된다. 그래서 지우지 않고 변환만 맞춘 뒤 항목을 순서대로 그린다.
        setViewTransform(sctx, { s: 1, tx: -bx0 / kx, ty: -by0 / ky }, kx, ky);
        /** @type {DrawOptions} */
        const patchOpts = {
          background: 'frame',
          composite: true,
          cachePath: true,
          image: imgObj,
          imageScale: kx,
          imageScaleX: kx,
          imageScaleY: ky,
          view: { s: 1, tx: 0, ty: 0 },
          dprX: kx,
          dprY: ky,
          assetCache: o.assetCache,
          exporting: true,
          createCanvas: factory,
          minimalSafeOnly: o.minimalSafeOnly,
        };
        for (const it of page.items) drawItem(sctx, it, patchOpts);
        const patch = sctx.getImageData(0, 0, bw, bh).data;
        small.width = 0;
        small.height = 0;
        for (let r = 0; r < bh; r++) {
          out.set(patch.subarray(r * rowBytes, (r + 1) * rowBytes), (by0 + r) * srcStride + bx0 * 4);
        }
        return out;
      }
    }
  }

  const canvas = factory(w, h);
  const ctx = canvas?.getContext?.('2d', { willReadFrequently: true });
  if (!canvas || !ctx) return null;
  renderDocument(ctx, doc, { ...o, view, createCanvas: factory });
  const data = ctx.getImageData(0, 0, w, h).data;
  canvas.width = 0;
  canvas.height = 0;
  return data;
}

/**
 * 요소 이미지 디코딩 완료를 기다린 뒤 물리 RGBA 바이트 생성(taint-free · 내보내기 전용).
 * @param {InkDocument} doc
 * @param {{ image?: any, pageIndex?: number, createCanvas?: (w: number, h: number) => any, minimalSafeOnly?: boolean, view?: ViewTransform | null, assetCache?: ReturnType<typeof import('./elementAssetCache.js').createElementAssetCache>, timeoutMs?: number }} [o]
 */
export async function exportDrawDocumentRgbaAsync(doc, o = {}) {
  const page = doc.pages[o.pageIndex ?? doc.activePage];
  const cache = o.assetCache ?? defaultElementAssetCache;
  const w = Math.max(0, Math.round(doc.physSize?.w ?? 0));
  const kx = doc.docSize?.w > 0 ? w / doc.docSize.w : 1;
  let elementDecodeFallback = false;
  if (page?.items?.some((it) => it.kind === 'element' && it.assetKind !== 'parametric')) {
    const viewS = o.view?.s ?? 1;
    const res = await cache.ensureElementsDecoded(page.items, {
      timeoutMs: o.timeoutMs ?? 2500,
      scale: kx * viewS,
      dpr: 1,
      resolveColor: (it) => resolveInkColor(it.color ?? 'R', page.background ?? 'frame', { minimalSafeOnly: o.minimalSafeOnly }),
    });
    if (!res.ok) elementDecodeFallback = true;
  }
  const rgba = exportDrawDocumentRgba(doc, o);
  return { rgba, elementDecodeFallback };
}

/**
 * 캔버스로 글자 상자 크기를 재는 함수(InkEngine.measureText에 넣는다).
 * @param {Ctx2D} ctx
 * @returns {(text: string, fontSize: number, fontFamily: string, fontWeight?: number) => { w: number, h: number }}
 */
export function createCanvasTextMeasurer(ctx) {
  return (text, fontSize, fontFamily, fontWeight = undefined) => {
    ctx.font = fontOf(fontSize, fontFamily, fontWeight);
    const lines = String(text).split('\n');
    let w = 0;
    for (const line of lines) w = Math.max(w, ctx.measureText(line).width);
    return { w: Math.max(fontSize * 0.5, w), h: lines.length * fontSize * TEXT_LINE_HEIGHT };
  };
}
