// 비오염(Taint-free) 요소 에셋 디코더 + macOS WKWebView 양자화(1024px 상한·1.25x) LRU 캐시.
// - WebP: fetch → Blob → createImageBitmap(blob)
// - SVG:  fetch → text → 재채색 & 타깃 물리 px width/height + preserveAspectRatio="none" → Blob → ObjectURL → Image.decode()

const MAX_RASTER_DIM = 1024;
const MAX_CACHE_ENTRIES = 128;
const MAX_CACHE_BYTES = 64 * 1024 * 1024;
const QUANT_BASE = 1.25;

/** @param {number} rawPx */
export function quantizeRasterDim(rawPx) {
  const n = Number.isFinite(rawPx) ? rawPx : 72;
  if (n <= 16) return 16;
  const clamped = Math.min(MAX_RASTER_DIM, n);
  const exp = Math.ceil(Math.log(clamped / 16) / Math.log(QUANT_BASE));
  return Math.min(MAX_RASTER_DIM, Math.max(16, Math.round(16 * Math.pow(QUANT_BASE, exp))));
}

/**
 * SVG 원문을 재채색 + 비균등 신축(preserveAspectRatio="none") + 타깃 물리 px 크기로 가공한다.
 * @param {string} svgText
 * @param {{ recolorHex?: string | null, qW: number, qH: number }} opts
 */
export function prepareSvgForTarget(svgText, { recolorHex = null, qW, qH }) {
  let out = String(svgText ?? '').trim();
  if (recolorHex) {
    out = out.replace(/currentColor/gi, recolorHex);
    // 명시 fill/stroke 없는 단색 아이콘 대비
    out = out.replace(/<svg\b([^>]*)>/i, (all, attrs) => {
      let a = attrs;
      if (!/\bcolor\s*=/.test(a)) a += ` color="${recolorHex}"`;
      return `<svg${a}>`;
    });
  }
  out = out.replace(/<svg\b([^>]*)>/i, (_all, attrs) => {
    let a = String(attrs)
      .replace(/\s+(?:width|height|preserveAspectRatio)\s*=\s*(?:"[^"]*"|'[^']*')/gi, '')
      .trim();
    return `<svg ${a} width="${Math.max(16, qW)}" height="${Math.max(16, qH)}" preserveAspectRatio="none">`;
  });
  return out;
}

let defaultAssetBaseUrl = '';

/**
 * 현재 웹뷰 플랫폼에 맞는 `ink://` 에셋 기본 URL을 돌려준다.
 * macOS/Linux WKWebView: `ink://localhost`, Windows WebView2: `http://ink.localhost`.
 */
export function detectInkAssetBase() {
  if (defaultAssetBaseUrl) return defaultAssetBaseUrl;
  if (typeof globalThis !== 'undefined' && typeof globalThis.window !== 'undefined') {
    const href = globalThis.window.location?.href || '';
    const proto = globalThis.window.location?.protocol || '';
    const ua = globalThis.navigator?.userAgent || '';
    if (/Windows/i.test(ua) || href.includes('tauri.localhost') || (proto === 'http:' && !href.includes('localhost:1420') && !href.includes('127.0.0.1'))) {
      return 'http://ink.localhost';
    }
  }
  return 'ink://localhost';
}

/** @param {string | null | undefined} baseUrl */
export function setElementAssetBase(baseUrl) {
  defaultAssetBaseUrl = typeof baseUrl === 'string' ? baseUrl.replace(/\/+$/, '') : '';
}

/**
 * elementId / assetRef → fetch 가능 URL 변환.
 * @param {string} elementId
 * @param {string} [assetRef]
 * @param {string} [baseUrl]
 */
export function resolveElementUrl(elementId, assetRef, baseUrl) {
  const base = (baseUrl ? baseUrl.replace(/\/+$/, '') : '') || detectInkAssetBase();
  if (assetRef && assetRef.startsWith('sha256:')) {
    return `${base}/blob/${assetRef.slice(7)}`;
  }
  if (elementId.startsWith('user:') && assetRef) {
    return `${base}/blob/${assetRef.replace(/^sha256:/, '')}`;
  }
  return `${base}/el/${encodeURIComponent(elementId)}`;
}

/** @param {{ elementId: string, assetKind: string, recolorKey?: string, qW: number, qH: number }} k */
function makeCacheKey(k) {
  return k.assetKind === 'webp'
    ? `webp|${k.elementId}`
    : `svg|${k.elementId}|${k.recolorKey || 'orig'}|${k.qW}x${k.qH}`;
}

export function createElementAssetCache(deps = {}) {
  const fetchFn = deps.fetch ?? (typeof fetch === 'function' ? fetch : null);
  const createBitmapFn = deps.createImageBitmap ?? (typeof createImageBitmap === 'function' ? createImageBitmap : null);
  const decodeSvgFn = deps.decodeSvg ?? defaultDecodeSvg;
  const fixedBaseUrl = typeof deps.assetBaseUrl === 'string' ? deps.assetBaseUrl.replace(/\/+$/, '') : '';
  /** @type {Map<string, { source: any, bytes: number, lastW: number, lastH: number }>} */
  const cache = new Map();
  /** @type {Map<string, any>} */
  const fallbackSourceByElement = new Map();
  /** @type {Map<string, Promise<any>>} */
  const inflight = new Map();
  /** @type {Set<string>} */
  const failed = new Set();
  /** @type {Set<() => void>} */
  const listeners = new Set();
  let totalBytes = 0;

  async function defaultDecodeSvg(svgStr) {
    if (typeof Blob === 'undefined' || typeof URL === 'undefined' || typeof Image === 'undefined') {
      throw new Error('SVG decode environment unavailable');
    }
    const blob = new Blob([svgStr], { type: 'image/svg+xml' });
    const objUrl = URL.createObjectURL(blob);
    try {
      const img = new Image();
      img.decoding = 'async';
      img.src = objUrl;
      if (typeof img.decode === 'function') {
        await img.decode();
      } else {
        await new Promise((resolve, reject) => {
          img.onload = resolve;
          img.onerror = reject;
        });
      }
      if (createBitmapFn) {
        try {
          const bmp = await createBitmapFn(img);
          return bmp;
        } catch {
          return img;
        }
      }
      return img;
    } finally {
      // Note: WebKit/Chromium ImageBitmap 이미 디코딩됐을 때 revoke 안전; HTMLImageElement 유지 시는 지연 해제 가능
      URL.revokeObjectURL(objUrl);
    }
  }

  function evictIfNeeded() {
    while (cache.size > MAX_CACHE_ENTRIES || totalBytes > MAX_CACHE_BYTES) {
      const oldest = cache.keys().next();
      if (oldest.done) break;
      const entry = cache.get(oldest.value);
      cache.delete(oldest.value);
      if (entry) {
        totalBytes = Math.max(0, totalBytes - entry.bytes);
        for (const [fk, fv] of fallbackSourceByElement) {
          if (fv === entry.source) fallbackSourceByElement.delete(fk);
        }
        try {
          entry.source?.close?.();
        } catch {
          // ignore
        }
      }
    }
  }

  function touchLru(key, entry) {
    cache.delete(key);
    cache.set(key, entry);
  }

  /** @param {() => void} fn */
  function subscribe(fn) {
    listeners.add(fn);
    return () => listeners.delete(fn);
  }

  function emitReady() {
    for (const fn of [...listeners]) {
      try {
        fn();
      } catch {
        // ignore
      }
    }
  }

  async function loadKey(spec) {
    const { elementId, assetKind, assetRef, recolorHex, qW, qH, url } = spec;
    const recolorKey = recolorHex || '';
    const key = makeCacheKey({ elementId, assetKind, recolorKey, qW, qH });
    if (cache.has(key)) return cache.get(key).source;
    if (inflight.has(key)) return inflight.get(key);

    const p = (async () => {
      if (!fetchFn) throw new Error('fetch unavailable');
      const targetUrl = url || resolveElementUrl(elementId, assetRef, fixedBaseUrl || undefined);
      const res = await fetchFn(targetUrl);
      if (!res?.ok) throw new Error(`HTTP ${res?.status ?? 'ERR'} for ${targetUrl}`);
      let source;
      let bytes = 256 * 256 * 4;
      if (assetKind === 'webp') {
        const blob = await res.blob();
        if (createBitmapFn) {
          source = await createBitmapFn(blob);
          bytes = Math.max(4096, (source.width || 192) * (source.height || 192) * 4);
        } else {
          throw new Error('createImageBitmap unavailable');
        }
      } else {
        const rawSvg = await res.text();
        const tunedSvg = prepareSvgForTarget(rawSvg, { recolorHex, qW, qH });
        source = await decodeSvgFn(tunedSvg, qW, qH);
        bytes = Math.max(4096, qW * qH * 4);
      }
      failed.delete(key);
      cache.set(key, { source, bytes, lastW: qW, lastH: qH });
      fallbackSourceByElement.set(`${elementId}|${recolorKey}`, source);
      totalBytes += bytes;
      evictIfNeeded();
      emitReady();
      return source;
    })()
      .catch((err) => {
        failed.add(key);
        throw err;
      })
      .finally(() => {
        inflight.delete(key);
      });

    inflight.set(key, p);
    return p;
  }

  /**
   * 캔버스 그리기 중 동기 조회: 캐시 히트 시 즉시 ImageSource 반환, 미스면 (비드래그 중) 백그라운드 디코딩 예약.
   * 드래그 중에는 같은 elementId의 최근접 기존 캐시를 우선 돌려주어 깜빡임을 막는다.
   */
  function getOrSchedule(spec) {
    const qW = quantizeRasterDim(spec.targetW ?? 96);
    const qH = quantizeRasterDim(spec.targetH ?? 96);
    const recolorKey = spec.recolorHex || '';
    const key = makeCacheKey({ elementId: spec.elementId, assetKind: spec.assetKind, recolorKey, qW, qH });
    const hit = cache.get(key);
    if (hit) {
      touchLru(key, hit);
      return { source: hit.source, failed: false };
    }
    const fb = fallbackSourceByElement.get(`${spec.elementId}|${recolorKey}`) ?? null;
    if (!spec.interacting && !failed.has(key)) {
      void loadKey({ ...spec, qW, qH }).catch(() => {});
    }
    return { source: fb, failed: failed.has(key) };
  }

  /**
   * 복사/저장 전 모든 SVG/WebP 요소 디코딩 완료 대기.
   * @param {ReadonlyArray<any>} items
   * @param {{ timeoutMs?: number, scale?: number, dpr?: number, resolveColor?: (it: any) => string | null }} [opts]
   */
  async function ensureElementsDecoded(items, opts = {}) {
    const timeoutMs = Number.isFinite(opts.timeoutMs) && opts.timeoutMs > 0 ? opts.timeoutMs : 2500;
    const scale = opts.scale ?? 1;
    const dpr = opts.dpr ?? 1;
    const pending = [];
    /** @type {string[]} */
    const failedIds = [];

    for (const it of items || []) {
      if (!it || it.kind !== 'element' || it.assetKind === 'parametric') continue;
      const qW = quantizeRasterDim((it.w ?? 72) * scale * dpr);
      const qH = quantizeRasterDim((it.h ?? 72) * scale * dpr);
      const recolorHex = it.recolorable ? (opts.resolveColor?.(it) ?? null) : null;
      const p = loadKey({
        elementId: it.elementId,
        assetKind: it.assetKind,
        assetRef: it.assetRef,
        recolorHex,
        qW,
        qH,
      }).catch(() => {
        failedIds.push(it.id);
      });
      pending.push(p);
    }

    if (!pending.length) return { ok: true, failedIds: [] };

    let timedOut = false;
    await Promise.race([
      Promise.all(pending),
      new Promise((resolve) =>
        setTimeout(() => {
          timedOut = true;
          resolve(null);
        }, timeoutMs),
      ),
    ]);
    return { ok: !timedOut && failedIds.length === 0, failedIds };
  }

  function stats() {
    return { entries: cache.size, totalBytes, inflight: inflight.size };
  }

  function clear() {
    for (const entry of cache.values()) {
      try {
        entry.source?.close?.();
      } catch {
        // ignore
      }
    }
    cache.clear();
    fallbackSourceByElement.clear();
    failed.clear();
    totalBytes = 0;
  }

  return { getOrSchedule, loadKey, ensureElementsDecoded, subscribe, stats, clear };
}

export const defaultElementAssetCache = createElementAssetCache();
