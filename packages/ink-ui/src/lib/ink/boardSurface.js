// 10종 칠판 멀티규격 · 무열화 3-전략 하이브리드 렌더러(BoardSurfaceEngine) 및 96 MiB LRU 캐시.
// 순수 기하 함수(compute*)는 DOM 의존 0으로 Node 단위 테스트에서 직접 검증한다.

import { clamp } from './coords.js';
import { getBoardTemplate, normalizeBoardTemplateId } from './boardTemplates.js';

export const DEFAULT_CACHE_MAX_BYTES = 96 * 1024 * 1024; // 96 MiB (5K 5120x2880 1장 = 56.25 MiB)

// Vite 동적 에셋 맵 — 일반 캡처/판서/부팅 시 번들에 포함되지만 런타임 디코딩은 칠판 사용 시에만 수행.
const ASSET_LOADERS = Object.freeze({
  'white-dot-tile': () => import('../assets/boards/white-dot-tile.webp'),
  'white-frame-tile': () => import('../assets/boards/white-frame-tile.webp'),
  'white-frame-frame': () => import('../assets/boards/white-frame-frame.webp'),
  'paper-dot-tile': () => import('../assets/boards/paper-dot-tile.webp'),
  'paper-grid-tile': () => import('../assets/boards/paper-grid-tile.webp'),
  'paper-ruled-tile': () => import('../assets/boards/paper-ruled-tile.webp'),
  'green-wood-tile': () => import('../assets/boards/green-wood-tile.webp'),
  'green-wood-frame': () => import('../assets/boards/green-wood-frame.webp'),
  'black-dot-tile': () => import('../assets/boards/black-dot-tile.webp'),
  'blue-dot-tile': () => import('../assets/boards/blue-dot-tile.webp'),
  'green-chalk-standard': () => import('../assets/boards/green-chalk-standard.webp'),
  'green-chalk-wide': () => import('../assets/boards/green-chalk-wide.webp'),
  'green-chalk-superwide': () => import('../assets/boards/green-chalk-superwide.webp'),
  'green-chalk-portrait': () => import('../assets/boards/green-chalk-portrait.webp'),
  'black-slate-standard': () => import('../assets/boards/black-slate-standard.webp'),
  'black-slate-wide': () => import('../assets/boards/black-slate-wide.webp'),
  'black-slate-superwide': () => import('../assets/boards/black-slate-superwide.webp'),
  'black-slate-portrait': () => import('../assets/boards/black-slate-portrait.webp'),
  'slate-grain': () => import('../assets/boards/slate-grain.webp'),
});

// ─────────────── 순수 기하 계산 (DOM 0) ───────────────

/**
 * 물리 해상도 종횡비에 맞는 전략 C 마스터 버킷을 고른다.
 * @param {number} physW
 * @param {number} physH
 * @returns {'portrait' | 'standard' | 'wide' | 'superwide'}
 */
export function selectAspectBucket(physW, physH) {
  const w = Math.max(1, physW || 1920);
  const h = Math.max(1, physH || 1080);
  const aspect = w / h;
  if (aspect < 1.1) return 'portrait';
  if (aspect < 2.0) return 'standard';
  if (aspect < 2.9) return 'wide';
  return 'superwide';
}

/**
 * 문서 좌표를 장치 물리 픽셀 중심(`n + 0.5`)에 스냅한다(분수 DPI 1px 선명도 보장).
 * @param {number} docPos
 * @param {number} scale  dpr * view.s
 * @param {number} trans  dpr * view.t
 */
export function snapDeviceLine(docPos, scale, trans) {
  return Math.round(scale * docPos + trans) + 0.5;
}

/**
 * 도트 격자 문서 좌표(화면 중앙 대칭 + 외곽 안전 여백).
 * @param {number} docW
 * @param {number} docH
 * @param {number} [step=28]
 * @param {number} [margin=20]
 */
export function computeDotGridGeometry(docW, docH, step = 28, margin = 20) {
  const cx = docW / 2;
  const cy = docH / 2;
  const maxNegX = cx - step >= margin ? Math.floor((cx - margin) / step) : 0;
  const maxNegY = cy - step >= margin ? Math.floor((cy - margin) / step) : 0;
  /** @type {number[]} */
  const xs = [];
  for (let k = maxNegX; k >= 1; k--) {
    const x = cx - k * step;
    if (x >= margin) xs.push(x);
  }
  for (let x = cx; x <= docW - margin; x += step) xs.push(x);
  /** @type {number[]} */
  const ys = [];
  for (let k = maxNegY; k >= 1; k--) {
    const y = cy - k * step;
    if (y >= margin) ys.push(y);
  }
  for (let y = cy; y <= docH - margin; y += step) ys.push(y);
  const borderInset = clamp(Math.round(Math.min(docW, docH) * 0.014), 10, 14);
  return { xs, ys, borderInset };
}

/**
 * 모눈(2단계 강약) 격자 문서 좌표(화면 중앙 대칭).
 * @param {number} docW
 * @param {number} docH
 * @param {number} [minor=24]
 * @param {number} [major=120]
 */
export function computeGridGeometry(docW, docH, minor = 24, major = 120) {
  const cx = docW / 2;
  const cy = docH / 2;
  const majorStep = Math.max(1, Math.round(major / minor));
  const maxNegX = Math.floor(cx / minor);
  const maxNegY = Math.floor(cy / minor);
  /** @type {Array<{ pos: number, major: boolean }>} */
  const xs = [];
  for (let k = maxNegX; k >= 1; k--) {
    const pos = cx - k * minor;
    if (pos >= 0) xs.push({ pos, major: k % majorStep === 0 });
  }
  for (let k = 0; cx + k * minor <= docW; k++) {
    xs.push({ pos: cx + k * minor, major: k % majorStep === 0 });
  }
  /** @type {Array<{ pos: number, major: boolean }>} */
  const ys = [];
  for (let k = maxNegY; k >= 1; k--) {
    const pos = cy - k * minor;
    if (pos >= 0) ys.push({ pos, major: k % majorStep === 0 });
  }
  for (let k = 0; cy + k * minor <= docH; k++) {
    ys.push({ pos: cy + k * minor, major: k % majorStep === 0 });
  }
  return { xs, ys };
}

/**
 * 줄 노트(paper-ruled) 적응형 여백 + 정수 줄 좌표(반쪽 잘린 줄 0개).
 * @param {number} docW
 * @param {number} docH
 * @param {number} [baseStep=36]
 */
export function computeRuledGeometry(docW, docH, baseStep = 36) {
  const marginX = clamp(Math.round(docW * 0.045), 36, 96);
  const marginY = clamp(Math.round(docH * 0.065), 48, 96);
  const usableH = Math.max(baseStep, docH - marginY * 2);
  const lineCount = Math.max(4, Math.floor(usableH / baseStep));
  const step = usableH / lineCount;
  /** @type {number[]} */
  const lineYs = [];
  for (let i = 0; i <= lineCount; i++) lineYs.push(marginY + i * step);
  return { marginX, marginY, lineCount, step, lineYs };
}

/**
 * 9-Slice 논리 프레임 두께(CSS px, 12~24px 클램핑).
 * @param {number} docW
 * @param {number} docH
 */
export function computeNineSliceGeometry(docW, docH) {
  const thickness = clamp(Math.round(Math.min(docW, docH) * 0.016), 12, 24);
  return { thickness };
}

// ─────────────── 에셋 비동기 디코더 & 캐시 (CSP img-src 호환) ───────────────

const MAX_DECODED_ASSETS = 8;
/** @type {Map<string, Promise<CanvasImageSource | null>>} */
const assetPromises = new Map();
/** @type {Map<string, CanvasImageSource>} */
const decodedAssets = new Map();
/** 실패한 에셋 키 → 실패 시각(ms). 무한 재요청은 막고, 일시 실패는 일정 시간 뒤 다시 받는다. @type {Map<string, number>} */
const failedAssets = new Map();
const FAILED_ASSET_RETRY_MS = 5000;

/** @param {string} key */
function isAssetFailedRecently(key) {
  const at = failedAssets.get(key);
  if (at === undefined) return false;
  if (Date.now() - at < FAILED_ASSET_RETRY_MS) return true;
  failedAssets.delete(key);
  return false;
}
/** @type {WeakMap<object, number>} */
const scopedLoadSeq = new WeakMap();
let bgLoadSeq = 0;

/** @param {CanvasImageSource | null | undefined} asset */
function closeAssetIfBitmap(asset) {
  if (asset && typeof /** @type {any} */ (asset).close === 'function') {
    try {
      /** @type {any} */ (asset).close();
    } catch {
      // ignore
    }
  }
}

/** @param {string} key @param {CanvasImageSource} asset */
function rememberDecodedAsset(key, asset) {
  if (decodedAssets.has(key)) {
    const prev = decodedAssets.get(key);
    decodedAssets.delete(key);
    if (prev !== asset) closeAssetIfBitmap(prev);
  }
  decodedAssets.set(key, asset);
  while (decodedAssets.size > MAX_DECODED_ASSETS) {
    const oldestKey = decodedAssets.keys().next().value;
    if (oldestKey === undefined) break;
    const oldest = decodedAssets.get(oldestKey);
    decodedAssets.delete(oldestKey);
    closeAssetIfBitmap(oldest);
  }
}

/** @param {string} key */
function loadSingleAsset(key) {
  if (decodedAssets.has(key)) {
    const hit = /** @type {CanvasImageSource} */ (decodedAssets.get(key));
    decodedAssets.delete(key);
    decodedAssets.set(key, hit);
    return Promise.resolve(hit);
  }
  if (isAssetFailedRecently(key)) return Promise.resolve(null);
  const existing = assetPromises.get(key);
  if (existing) return existing;
  const loader = /** @type {Record<string, () => Promise<{ default: string }>>} */ (ASSET_LOADERS)[key];
  if (!loader || typeof Image === 'undefined') return Promise.resolve(null);

  const p = (async () => {
    try {
      const mod = await loader();
      const url = mod?.default;
      if (!url) {
        failedAssets.set(key, Date.now());
        return null;
      }
      const img = new Image();
      img.decoding = 'async';
      img.src = url;
      if (typeof img.decode === 'function') await img.decode();
      /** @type {CanvasImageSource} */
      let out = img;
      if (typeof createImageBitmap === 'function') {
        try {
          out = await createImageBitmap(img);
        } catch {
          out = img;
        }
      }
      rememberDecodedAsset(key, out);
      return out;
    } catch {
      failedAssets.set(key, Date.now());
      return null;
    } finally {
      assetPromises.delete(key);
    }
  })();
  assetPromises.set(key, p);
  return p;
}

/**
 * 보드 템플릿에 필요한 에셋 키 목록.
 * @param {string} background
 * @param {number} physW
 * @param {number} physH
 * @returns {string[]}
 */
export function requiredAssetKeysForBoard(background, physW = 1920, physH = 1080) {
  if (!background || background === 'frame') return [];
  const id = normalizeBoardTemplateId(background);
  const tpl = getBoardTemplate(id);
  if (!tpl) return [];
  if (tpl.strategy === 'vector-over-material') return [`${id}-tile`];
  if (tpl.strategy === 'nine-slice-frame') return [`${id}-tile`, `${id}-frame`];
  const bucket = selectAspectBucket(physW, physH);
  return [`${id}-${bucket}`, 'slate-grain'];
}

/**
 * 필요한 에셋이 디코딩 완료될 때까지 기다린다(Ctrl+C/S 내보내기 및 캔버스 재도장용).
 * @param {string} background
 * @param {{ physW?: number, physH?: number }} [opts]
 */
export async function ensureBoardAssetsLoaded(background, opts = {}) {
  const keys = requiredAssetKeysForBoard(background, opts.physW, opts.physH);
  if (!keys.length) return [];
  return Promise.all(keys.map((k) => loadSingleAsset(k)));
}

/**
 * 비동기 에셋 요청을 시작하고, 최신 시퀀스일 때만 `onReady`를 부른다(레이스·실패 무한 재요청 방지).
 * @param {string} background
 * @param {{ physW?: number, physH?: number, scope?: object, onReady?: () => void }} [opts]
 */
export function requestBoardAssets(background, opts = {}) {
  const keys = requiredAssetKeysForBoard(background, opts.physW, opts.physH);
  if (!keys.length || keys.every((k) => decodedAssets.has(k) || isAssetFailedRecently(k))) return;
  const scope = opts.scope && typeof opts.scope === 'object' ? opts.scope : null;
  const token = scope ? (scopedLoadSeq.get(scope) ?? 0) + 1 : ++bgLoadSeq;
  if (scope) scopedLoadSeq.set(scope, token);
  Promise.all(keys.map((k) => loadSingleAsset(k))).then((loaded) => {
    const isLatest = scope ? scopedLoadSeq.get(scope) === token : token === bgLoadSeq;
    if (isLatest && loaded.some(Boolean)) opts.onReady?.();
  });
}

/**
 * 앱 유휴 시 기본 칠판 텍스처를 미리 받아 디코딩한다(활성 `bgLoadSeq`를 건드리지 않아 보드 전환과 경합하지 않는다, CORE-07-B).
 * @param {string} background
 * @param {{ physW?: number, physH?: number }} [opts]
 */
export function prewarmBoardAssets(background, opts = {}) {
  const keys = requiredAssetKeysForBoard(background, opts.physW, opts.physH);
  if (!keys.length || keys.every((k) => decodedAssets.has(k) || isAssetFailedRecently(k))) return;
  for (const k of keys) void loadSingleAsset(k);
}

/** 테스트·정리용: 디코딩된 ImageBitmap을 모두 해제한다. */
export function releaseDecodedBoardAssets() {
  bgLoadSeq++;
  for (const src of decodedAssets.values()) {
    if (typeof ImageBitmap !== 'undefined' && src instanceof ImageBitmap) {
      try {
        src.close();
      } catch {
        // ignore
      }
    }
  }
  decodedAssets.clear();
  failedAssets.clear();
  assetPromises.clear();
}

// ─────────────── 96 MiB LRU 오프스크린 서피스 캐시 ───────────────

export class BoardSurfaceCache {
  /** @param {{ maxBytes?: number, createCanvas?: (w: number, h: number) => any }} [opts] */
  constructor(opts = {}) {
    this.maxBytes = opts.maxBytes ?? DEFAULT_CACHE_MAX_BYTES;
    this.createCanvas = opts.createCanvas ?? defaultCreateCanvas;
    /** @type {Map<string, { canvas: any, bytes: number }>} */
    this.map = new Map();
    this.totalBytes = 0;
  }

  /** @param {string} key */
  get(key) {
    const hit = this.map.get(key);
    if (!hit) return null;
    this.map.delete(key);
    this.map.set(key, hit);
    return hit.canvas;
  }

  /**
   * @param {string} key
   * @param {number} w
   * @param {number} h
   * @param {(ctx: any) => void} painter
   */
  getOrBuild(key, w, h, painter) {
    const existing = this.get(key);
    if (existing) return existing;
    const cw = Math.max(1, Math.round(w));
    const ch = Math.max(1, Math.round(h));
    const bytes = cw * ch * 4;
    if (bytes > this.maxBytes || typeof this.createCanvas !== 'function') return null;

    while (this.totalBytes + bytes > this.maxBytes && this.map.size > 0) {
      const oldestKey = this.map.keys().next().value;
      this.evict(oldestKey);
    }

    const canvas = this.createCanvas(cw, ch);
    const cctx = canvas?.getContext?.('2d');
    if (!cctx) return null;
    painter(cctx);
    this.map.set(key, { canvas, bytes });
    this.totalBytes += bytes;
    return canvas;
  }

  /** @param {string} key */
  evict(key) {
    const entry = this.map.get(key);
    if (!entry) return;
    this.map.delete(key);
    this.totalBytes = Math.max(0, this.totalBytes - entry.bytes);
    if (entry.canvas) {
      try {
        entry.canvas.width = 0;
        entry.canvas.height = 0;
      } catch {
        // ignore
      }
    }
  }

  /** @param {string} prefix */
  evictByPrefix(prefix) {
    for (const key of [...this.map.keys()]) {
      if (key.startsWith(prefix)) this.evict(key);
    }
  }

  dispose() {
    for (const key of [...this.map.keys()]) this.evict(key);
  }

  clear() {
    this.dispose();
  }
}

/** @param {number} w @param {number} h */
function defaultCreateCanvas(w, h) {
  if (typeof OffscreenCanvas === 'function') return new OffscreenCanvas(w, h);
  if (typeof document !== 'undefined') {
    const c = document.createElement('canvas');
    c.width = w;
    c.height = h;
    return c;
  }
  return null;
}

// ─────────────── 3-전략 합성 그리기 ───────────────

/**
 * 재질 타일 1:1 반복 + 종횡비 적응형 타원 비네팅.
 * @param {any} ctx
 * @param {number} w
 * @param {number} h
 * @param {import('./boardTemplates.js').BoardTemplateMeta} tpl
 * @param {CanvasImageSource | null} tileImg
 */
function paintMaterialBase(ctx, w, h, tpl, tileImg) {
  ctx.setTransform(1, 0, 0, 1, 0, 0);
  ctx.globalAlpha = 1;
  ctx.globalCompositeOperation = 'source-over';
  ctx.fillStyle = tpl.fallbackHex;
  ctx.fillRect(0, 0, w, h);

  if (tileImg && typeof ctx.createPattern === 'function') {
    const pat = ctx.createPattern(tileImg, 'repeat');
    if (pat) {
      ctx.fillStyle = pat;
      ctx.fillRect(0, 0, w, h);
    }
  }

  // 부드러운 중앙 스튜디오 광원 비네팅
  if (typeof ctx.createRadialGradient === 'function') {
    const cx = w / 2;
    const cy = h / 2;
    const r = Math.max(w, h) * 0.72;
    const grad = ctx.createRadialGradient(cx, cy, r * 0.12, cx, cy, r);
    if (tpl.tone === 'light') {
      grad.addColorStop(0, 'rgba(255, 255, 255, 0.14)');
      grad.addColorStop(1, 'rgba(0, 0, 0, 0.045)');
    } else {
      grad.addColorStop(0, 'rgba(255, 255, 255, 0.05)');
      grad.addColorStop(1, 'rgba(0, 0, 0, 0.22)');
    }
    ctx.fillStyle = grad;
    ctx.fillRect(0, 0, w, h);
  }
}

/** @type {Map<string, any>} */
const dotTileCache = new Map();
const MAX_DOT_TILES = 16;
/** @type {WeakMap<object, { img: any, pat: any }>} */
const grainPatternCache = new WeakMap();

/**
 * @param {string} key
 * @param {number} w
 * @param {number} h
 * @param {((w: number, h: number) => any) | undefined} createCanvasFn
 * @param {(ctx: any) => void} painter
 */
function getOrCreateDotTile(key, w, h, createCanvasFn, painter) {
  const hit = dotTileCache.get(key);
  if (hit) {
    dotTileCache.delete(key);
    dotTileCache.set(key, hit);
    return hit;
  }
  const factory = typeof createCanvasFn === 'function' ? createCanvasFn : defaultCreateCanvas;
  const c = factory(w, h);
  const cctx = c?.getContext?.('2d');
  if (!c || !cctx) return null;
  painter(cctx);
  while (dotTileCache.size >= MAX_DOT_TILES) {
    const oldestKey = dotTileCache.keys().next().value;
    if (oldestKey === undefined) break;
    const old = dotTileCache.get(oldestKey);
    dotTileCache.delete(oldestKey);
    if (old) {
      try {
        old.width = 0;
        old.height = 0;
      } catch {
        // ignore
      }
    }
  }
  dotTileCache.set(key, c);
  return c;
}

/**
 * 전략 A 벡터 패턴을 현재 뷰·배율에 맞춰 장치 물리 픽셀 스냅으로 그린다.
 * @param {any} ctx
 * @param {import('./boardTemplates.js').BoardTemplateMeta} tpl
 * @param {{ w: number, h: number }} docSize
 * @param {{ s: number, tx: number, ty: number }} view
 * @param {number} dprX
 * @param {number} dprY
 * @param {number} canvasW
 * @param {number} canvasH
 * @param {(w: number, h: number) => any} [createCanvasFn]
 */
function paintVectorPattern(ctx, tpl, docSize, view, dprX, dprY, canvasW, canvasH, createCanvasFn) {
  const p = tpl.pattern;
  if (!p || p.kind === 'none') return;

  const sx = dprX * view.s;
  const sy = dprY * view.s;
  const ox = dprX * view.tx;
  const oy = dprY * view.ty;

  ctx.save();
  ctx.setTransform(1, 0, 0, 1, 0, 0);
  ctx.globalAlpha = 1;
  ctx.globalCompositeOperation = 'source-over';

  if (p.kind === 'dot' || p.kind === 'dot-border') {
    const step = p.step ?? 28;
    const { xs, ys, borderInset } = computeDotGridGeometry(docSize.w, docSize.h, step, 20);
    const r = Math.max(0.85, (p.radius ?? 1.1) * Math.min(dprX, dprY) * Math.min(1.6, Math.max(1, Math.sqrt(view.s))));
    const dotColor = p.color ?? 'rgba(130, 145, 165, 0.35)';
    let paintedWithPattern = false;
    if (xs.length > 0 && ys.length > 0 && typeof ctx.createPattern === 'function' && typeof DOMMatrix === 'function') {
      const cellW = step * sx;
      const cellH = step * sy;
      const tileW = Math.max(8, Math.round(cellW));
      const tileH = Math.max(8, Math.round(cellH));
      const firstX = sx * xs[0] + ox;
      const lastX = sx * xs[xs.length - 1] + ox;
      const firstY = sy * ys[0] + oy;
      const lastY = sy * ys[ys.length - 1] + oy;
      const intGrid = Math.abs(cellW - tileW) < 1e-3 && Math.abs(cellH - tileH) < 1e-3;
      const fracX = intGrid ? firstX - Math.floor(firstX) : 0.5;
      const fracY = intGrid ? firstY - Math.floor(firstY) : 0.5;
      const cx = intGrid ? Math.floor(tileW / 2) + fracX : tileW / 2;
      const cy = intGrid ? Math.floor(tileH / 2) + fracY : tileH / 2;
      const rx = intGrid ? r : r * (tileW / cellW);
      const ry = intGrid ? r : r * (tileH / cellH);
      const tileKey = intGrid
        ? `${dotColor}|${tileW}x${tileH}|${rx.toFixed(3)}x${ry.toFixed(3)}|${fracX.toFixed(3)},${fracY.toFixed(3)}`
        : `${dotColor}|${tileW}x${tileH}|${rx.toFixed(3)}x${ry.toFixed(3)}`;
      const tile = getOrCreateDotTile(tileKey, tileW, tileH, createCanvasFn, (tctx) => {
        tctx.clearRect(0, 0, tileW, tileH);
        tctx.fillStyle = dotColor;
        tctx.beginPath();
        tctx.ellipse(cx, cy, rx, ry, 0, 0, Math.PI * 2);
        tctx.fill();
      });
      if (tile) {
        const pat = ctx.createPattern(tile, 'repeat');
        if (pat && typeof pat.setTransform === 'function') {
          if (intGrid) {
            pat.setTransform(
              new DOMMatrix().translate(
                Math.floor(firstX) - Math.floor(tileW / 2),
                Math.floor(firstY) - Math.floor(tileH / 2),
              ),
            );
          } else {
            pat.setTransform(
              new DOMMatrix().translate(firstX - cellW / 2, firstY - cellH / 2).scale(cellW / tileW, cellH / tileH),
            );
          }
          const rx0 = Math.max(0, firstX - r - 1);
          const ry0 = Math.max(0, firstY - r - 1);
          const rx1 = Math.min(canvasW, lastX + r + 1);
          const ry1 = Math.min(canvasH, lastY + r + 1);
          if (rx1 > rx0 && ry1 > ry0) {
            ctx.fillStyle = pat;
            ctx.fillRect(rx0, ry0, rx1 - rx0, ry1 - ry0);
          }
          paintedWithPattern = true;
        }
      }
    }
    if (!paintedWithPattern) {
      ctx.fillStyle = dotColor;
      ctx.beginPath();
      for (const y of ys) {
        const py = sy * y + oy;
        if (py < -r || py > canvasH + r) continue;
        for (const x of xs) {
          const px = sx * x + ox;
          if (px < -r || px > canvasW + r) continue;
          ctx.moveTo(px + r, py);
          ctx.ellipse(px, py, r, r, 0, 0, Math.PI * 2);
        }
      }
      ctx.fill();
    }

    if (p.kind === 'dot-border' && p.borderColor) {
      const x1 = snapDeviceLine(borderInset, sx, ox);
      const y1 = snapDeviceLine(borderInset, sy, oy);
      const x2 = snapDeviceLine(docSize.w - borderInset, sx, ox);
      const y2 = snapDeviceLine(docSize.h - borderInset, sy, oy);
      ctx.strokeStyle = p.borderColor;
      ctx.lineWidth = 1;
      ctx.strokeRect(x1, y1, Math.max(0, x2 - x1), Math.max(0, y2 - y1));
    }
  } else if (p.kind === 'grid') {
    const { xs, ys } = computeGridGeometry(docSize.w, docSize.h, p.minor ?? 24, p.major ?? 120);
    ctx.lineWidth = 1;
    // 소격자
    ctx.strokeStyle = p.minorColor ?? 'rgba(160, 150, 130, 0.24)';
    ctx.beginPath();
    for (const col of xs) {
      if (col.major) continue;
      const px = snapDeviceLine(col.pos, sx, ox);
      if (px >= 0 && px <= canvasW) { ctx.moveTo(px, 0); ctx.lineTo(px, canvasH); }
    }
    for (const row of ys) {
      if (row.major) continue;
      const py = snapDeviceLine(row.pos, sy, oy);
      if (py >= 0 && py <= canvasH) { ctx.moveTo(0, py); ctx.lineTo(canvasW, py); }
    }
    ctx.stroke();

    // 대격자
    ctx.strokeStyle = p.majorColor ?? 'rgba(140, 130, 110, 0.42)';
    ctx.beginPath();
    for (const col of xs) {
      if (!col.major) continue;
      const px = snapDeviceLine(col.pos, sx, ox);
      if (px >= 0 && px <= canvasW) { ctx.moveTo(px, 0); ctx.lineTo(px, canvasH); }
    }
    for (const row of ys) {
      if (!row.major) continue;
      const py = snapDeviceLine(row.pos, sy, oy);
      if (py >= 0 && py <= canvasH) { ctx.moveTo(0, py); ctx.lineTo(canvasW, py); }
    }
    ctx.stroke();
  } else if (p.kind === 'ruled') {
    const { marginX, lineYs } = computeRuledGeometry(docSize.w, docSize.h, p.baseStep ?? 36);
    const lx1 = Math.max(0, sx * marginX + ox);
    const lx2 = Math.min(canvasW, sx * (docSize.w - marginX) + ox);
    ctx.strokeStyle = p.color ?? 'rgba(150, 140, 124, 0.34)';
    ctx.lineWidth = 1;
    ctx.beginPath();
    for (const y of lineYs) {
      const py = snapDeviceLine(y, sy, oy);
      if (py >= 0 && py <= canvasH && lx2 > lx1) {
        ctx.moveTo(lx1, py);
        ctx.lineTo(lx2, py);
      }
    }
    ctx.stroke();
  }
  ctx.restore();
}

/**
 * 전략 B 9-Slice 아틀라스를 문서 경계(0..docW, 0..docH)에 그린다.
 * 아틀라스 좌표(560x128, slice=20):
 *   TL(0,0) TR(24,0) BL(48,0) BR(72,0) · Top(0,32,512,20) Bottom(0,60,512,20) · Left(516,0,20,128) Right(540,0,20,128)
 * @param {any} ctx
 * @param {CanvasImageSource | null} atlasImg
 * @param {{ w: number, h: number }} docSize
 * @param {{ s: number, tx: number, ty: number }} view
 * @param {number} dprX
 * @param {number} dprY
 * @param {number} slicePx
 */
function paintNineSliceFrame(ctx, atlasImg, docSize, view, dprX, dprY, slicePx = 20) {
  const { thickness } = computeNineSliceGeometry(docSize.w, docSize.h);
  ctx.save();
  ctx.setTransform(dprX * view.s, 0, 0, dprY * view.s, dprX * view.tx, dprY * view.ty);

  // 내측 미세 그림자 (필기면 깊이감)
  const iw = Math.max(0, docSize.w - thickness * 2);
  const ih = Math.max(0, docSize.h - thickness * 2);
  if (iw > 0 && ih > 0) {
    ctx.strokeStyle = 'rgba(0, 0, 0, 0.14)';
    ctx.lineWidth = 3;
    ctx.strokeRect(thickness - 1, thickness - 1, iw + 2, ih + 2);
  }

  if (atlasImg) {
    const s = slicePx;
    const t = thickness;
    const W = docSize.w;
    const H = docSize.h;
    ctx.imageSmoothingEnabled = true;
    if ('imageSmoothingQuality' in ctx) ctx.imageSmoothingQuality = 'high';
    // 4변 에지 (코너 사이 구간 — 단일 직선 스트립으로 이음새 0)
    if (W > 2 * t) {
      ctx.drawImage(atlasImg, 0, 32, 512, s, t - 0.5, 0, W - 2 * t + 1, t); // Top
      ctx.drawImage(atlasImg, 0, 60, 512, s, t - 0.5, H - t, W - 2 * t + 1, t); // Bottom
    }
    if (H > 2 * t) {
      ctx.drawImage(atlasImg, 516, 0, s, 128, 0, t - 0.5, t, H - 2 * t + 1); // Left
      ctx.drawImage(atlasImg, 540, 0, s, 128, W - t, t - 0.5, t, H - 2 * t + 1); // Right
    }
    // 4개 45° 마이터 코너
    ctx.drawImage(atlasImg, 0, 0, s, s, 0, 0, t, t); // TL
    ctx.drawImage(atlasImg, 24, 0, s, s, W - t, 0, t, t); // TR
    ctx.drawImage(atlasImg, 48, 0, s, s, 0, H - t, t, t); // BL
    ctx.drawImage(atlasImg, 72, 0, s, s, W - t, H - t, t, t); // BR
  }
  ctx.restore();
}

/**
 * 전략 C 대형 유기 질감 버킷 마스터 + 업스케일/확대 시 고주파 그레인 오버레이.
 * @param {any} ctx
 * @param {import('./boardTemplates.js').BoardTemplateMeta} tpl
 * @param {CanvasImageSource | null} masterImg
 * @param {CanvasImageSource | null} grainImg
 * @param {{ w: number, h: number }} docSize
 * @param {{ s: number, tx: number, ty: number }} view
 * @param {number} dprX
 * @param {number} dprY
 * @param {number} canvasW
 * @param {number} canvasH
 */
function paintAspectMaster(ctx, tpl, masterImg, grainImg, docSize, view, dprX, dprY, canvasW, canvasH, cache = null, bucket = 'standard') {
  ctx.setTransform(1, 0, 0, 1, 0, 0);
  ctx.globalAlpha = 1;
  ctx.globalCompositeOperation = 'source-over';
  ctx.fillStyle = tpl.fallbackHex;
  ctx.fillRect(0, 0, canvasW, canvasH);

  if (masterImg) {
    const mw = /** @type {any} */ (masterImg).naturalWidth || /** @type {any} */ (masterImg).width || 2560;
    const mh = /** @type {any} */ (masterImg).naturalHeight || /** @type {any} */ (masterImg).height || 1440;
    const dstW = docSize.w * dprX * view.s;
    const dstH = docSize.h * dprY * view.s;
    const dstX = view.tx * dprX;
    const dstY = view.ty * dprY;

    // cover 비율 계산 (왜곡 0%)
    const scale = Math.max(dstW / mw, dstH / mh);
    const sw = dstW / scale;
    const sh = dstH / scale;
    const sx = (mw - sw) / 2;
    const sy = (mh - sh) / 2;
    const needGrain = Boolean(grainImg && (scale > 1.05 || view.s > 1.05));

    if (needGrain && cache && typeof ctx.createPattern === 'function') {
      const gmKey = `${tpl.id}|${bucket}|grain-master|${mw}x${mh}`;
      const grainMaster = cache.getOrBuild(gmKey, mw, mh, (gctx) => {
        gctx.setTransform(1, 0, 0, 1, 0, 0);
        gctx.globalAlpha = 1;
        gctx.globalCompositeOperation = 'source-over';
        gctx.drawImage(masterImg, 0, 0, mw, mh);
        const pat = gctx.createPattern?.(grainImg, 'repeat');
        if (pat) {
          gctx.save();
          gctx.globalCompositeOperation = 'soft-light';
          gctx.globalAlpha = 0.14;
          gctx.fillStyle = pat;
          gctx.fillRect(0, 0, mw, mh);
          gctx.restore();
        }
      });
      if (grainMaster) {
        ctx.imageSmoothingEnabled = true;
        if ('imageSmoothingQuality' in ctx) ctx.imageSmoothingQuality = 'high';
        ctx.drawImage(grainMaster, sx, sy, sw, sh, dstX, dstY, dstW, dstH);
        return;
      }
    }

    ctx.imageSmoothingEnabled = true;
    if ('imageSmoothingQuality' in ctx) ctx.imageSmoothingQuality = 'high';
    ctx.drawImage(masterImg, sx, sy, sw, sh, dstX, dstY, dstW, dstH);

    // 캐시 없는 폴백 경로: WeakMap 패턴 캐시 사용
    if (needGrain && typeof ctx.createPattern === 'function') {
      let cachedPat = grainPatternCache.get(ctx);
      if (!cachedPat || cachedPat.img !== grainImg) {
        const pat = ctx.createPattern(grainImg, 'repeat');
        if (pat) {
          cachedPat = { img: grainImg, pat };
          grainPatternCache.set(ctx, cachedPat);
        }
      }
      if (cachedPat?.pat) {
        ctx.save();
        ctx.globalCompositeOperation = 'soft-light';
        ctx.globalAlpha = 0.14;
        ctx.translate(dstX, dstY);
        ctx.fillStyle = cachedPat.pat;
        ctx.fillRect(-dstX, -dstY, canvasW, canvasH);
        ctx.restore();
      }
    }
  }
}

/**
 * 10종 칠판 배경을 3-전략 하이브리드 엔진으로 그린다(테스트용 mock ctx에서도 fallbackHex는 항상 동작).
 * @param {any} ctx
 * @param {{
 *   background: string,
 *   view?: { s: number, tx: number, ty: number },
 *   dpr?: number,
 *   dprX?: number,
 *   dprY?: number,
 *   docSize?: { w: number, h: number },
 *   canvasW: number,
 *   canvasH: number,
 *   cache?: BoardSurfaceCache | null,
 *   onAssetReady?: () => void,
 * }} o
 */
export function drawBoardSurface(ctx, o) {
  const id = normalizeBoardTemplateId(o.background);
  const tpl = getBoardTemplate(id);
  const view = o.view ?? { s: 1, tx: 0, ty: 0 };
  const dprX = Number.isFinite(o.dprX) && o.dprX > 0 ? o.dprX : Number.isFinite(o.dpr) && o.dpr > 0 ? o.dpr : 1;
  const dprY = Number.isFinite(o.dprY) && o.dprY > 0 ? o.dprY : dprX;
  const docSize = o.docSize ?? { w: o.canvasW / dprX, h: o.canvasH / dprY };
  const w = o.canvasW;
  const h = o.canvasH;

  if (!tpl) return;

  // 비동기 에셋 로드 트리거 (이미 로드되어 있으면 no-op)
  if (o.onAssetReady) requestBoardAssets(id, { physW: w, physH: h, onReady: o.onAssetReady });

  const isIdentity = Math.abs(view.s - 1) < 1e-4 && Math.abs(view.tx) < 1e-3 && Math.abs(view.ty) < 1e-3;
  const cache = o.cache ?? null;

  if (tpl.strategy === 'vector-over-material') {
    const tileImg = decodedAssets.get(`${id}-tile`) ?? null;
    if (cache) {
      const baseKey = `${id}|base|${w}x${h}|${dprX.toFixed(2)}x${dprY.toFixed(2)}|${tileImg ? 1 : 0}`;
      const baseBuf = cache.getOrBuild(baseKey, w, h, (cctx) => paintMaterialBase(cctx, w, h, tpl, tileImg));
      if (baseBuf) {
        ctx.setTransform(1, 0, 0, 1, 0, 0);
        ctx.drawImage(baseBuf, 0, 0, w, h);
        paintVectorPattern(ctx, tpl, docSize, view, dprX, dprY, w, h, cache.createCanvas);
        return;
      }
    }
    paintMaterialBase(ctx, w, h, tpl, tileImg);
    paintVectorPattern(ctx, tpl, docSize, view, dprX, dprY, w, h, cache?.createCanvas);
    return;
  }

  if (tpl.strategy === 'nine-slice-frame') {
    const tileImg = decodedAssets.get(`${id}-tile`) ?? null;
    const atlasImg = decodedAssets.get(`${id}-frame`) ?? null;
    if (cache) {
      const baseKey = `${id}|base|${w}x${h}|${dprX.toFixed(2)}x${dprY.toFixed(2)}|${tileImg ? 1 : 0}`;
      const baseBuf = cache.getOrBuild(baseKey, w, h, (cctx) => paintMaterialBase(cctx, w, h, tpl, tileImg));
      if (baseBuf) {
        ctx.setTransform(1, 0, 0, 1, 0, 0);
        ctx.drawImage(baseBuf, 0, 0, w, h);
        paintNineSliceFrame(ctx, atlasImg, docSize, view, dprX, dprY, tpl.slicePx);
        return;
      }
    }
    paintMaterialBase(ctx, w, h, tpl, tileImg);
    paintNineSliceFrame(ctx, atlasImg, docSize, view, dprX, dprY, tpl.slicePx);
    return;
  }

  // aspect-bucket-master
  const bucket = selectAspectBucket(w, h);
  const masterImg = decodedAssets.get(`${id}-${bucket}`) ?? null;
  const grainImg = decodedAssets.get('slate-grain') ?? null;
  if (isIdentity && cache && masterImg) {
    const fullKey = `${id}|${bucket}|${w}x${h}|${dprX.toFixed(2)}x${dprY.toFixed(2)}|${grainImg ? 1 : 0}`;
    const cached = cache.getOrBuild(fullKey, w, h, (cctx) => {
      paintAspectMaster(cctx, tpl, masterImg, grainImg, docSize, { s: 1, tx: 0, ty: 0 }, dprX, dprY, w, h, cache, bucket);
    });
    if (cached) {
      ctx.setTransform(1, 0, 0, 1, 0, 0);
      ctx.drawImage(cached, 0, 0, w, h);
      return;
    }
  }
  paintAspectMaster(ctx, tpl, masterImg, grainImg, docSize, view, dprX, dprY, w, h, cache, bucket);
}
