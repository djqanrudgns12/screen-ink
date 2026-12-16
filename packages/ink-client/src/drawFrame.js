const IS_LITTLE_ENDIAN = new Uint8Array(new Uint32Array([1]).buffer)[0] === 1;

/**
 * BGRA8 바이트 버퍼를 RGBA8(alpha=255 고정)로 고속 변환한다.
 * 4바이트 정렬·little-endian 환경에서는 `Uint32Array` 비트 스왑으로 1픽셀당 1연산 처리한다.
 * @param {Uint8Array} src
 * @param {Uint8Array | Uint8ClampedArray} dst
 * @param {number} pixelCount
 * @param {number} [srcByteOffset]
 * @param {number} [dstByteOffset]
 */
export function swapBgraToRgba32(src, dst, pixelCount, srcByteOffset = 0, dstByteOffset = 0) {
  if (pixelCount <= 0) return;
  const srcAbs = src.byteOffset + srcByteOffset;
  const dstAbs = dst.byteOffset + dstByteOffset;
  if (IS_LITTLE_ENDIAN && (srcAbs & 3) === 0 && (dstAbs & 3) === 0) {
    const s32 = new Uint32Array(src.buffer, srcAbs, pixelCount);
    const d32 = new Uint32Array(dst.buffer, dstAbs, pixelCount);
    for (let i = 0; i < pixelCount; i++) {
      const v = s32[i];
      // BGRA 메모리 [B, G, R, A] -> LE u32 0xAABBGGRR? No: [b0, b1, b2, b3] => v = B | (G<<8) | (R<<16) | (A<<24)
      // RGBA 메모리 [R, G, B, 255] => R | (G<<8) | (B<<16) | (0xff<<24)
      d32[i] = ((v & 0xff) << 16) | (v & 0x0000ff00) | ((v >>> 16) & 0xff) | 0xff000000;
    }
    return;
  }
  const n = pixelCount * 4;
  for (let i = 0; i < n; i += 4) {
    const si = srcByteOffset + i;
    const di = dstByteOffset + i;
    dst[di] = src[si + 2];
    dst[di + 1] = src[si + 1];
    dst[di + 2] = src[si];
    dst[di + 3] = 255;
  }
}

/**
 * `raw-bgra` 프레임에서 확대경 패치(`cols × rows` RGBA)와 중심 RGB를 직접 샘플링한다(4K 전체 변환 0).
 * @param {{ width: number, height: number, data: Uint8Array | null } | null | undefined} rawImage
 * @param {number} px
 * @param {number} py
 * @param {{ sx: number, sy: number, sw: number, sh: number, dstCol: number, dstRow: number }} rect
 * @param {number} [cols=13]
 * @param {number} [rows=11]
 * @param {Uint8ClampedArray | null} [outBuf]
 * @returns {{ rgb: [number, number, number], patch: { width: number, height: number, data: Uint8ClampedArray } } | null}
 */
export function sampleBgraMagnifierPatch(rawImage, px, py, rect, cols = 13, rows = 11, outBuf = null) {
  const src = rawImage?.data;
  const w = Number(rawImage?.width ?? 0);
  const h = Number(rawImage?.height ?? 0);
  if (!src || !Number.isSafeInteger(w) || w <= 0 || !Number.isSafeInteger(h) || h <= 0) return null;
  if (px < 0 || py < 0 || px >= w || py >= h) return null;
  const needBytes = w * h * 4;
  if (src.byteLength < needBytes) return null;

  const bufLen = cols * rows * 4;
  const buf = outBuf && outBuf.length >= bufLen ? outBuf : new Uint8ClampedArray(bufLen);
  buf.fill(0);

  const sx0 = Math.max(0, Math.floor(rect.sx));
  const sy0 = Math.max(0, Math.floor(rect.sy));
  const sw = Math.max(0, Math.min(w - sx0, Math.floor(rect.sw)));
  const sh = Math.max(0, Math.min(h - sy0, Math.floor(rect.sh)));
  const dstCol0 = Math.max(0, Math.floor(rect.dstCol));
  const dstRow0 = Math.max(0, Math.floor(rect.dstRow));

  for (let row = 0; row < sh; row++) {
    const dy = dstRow0 + row;
    if (dy >= rows) break;
    const srcRowOff = (sy0 + row) * w * 4;
    const dstRowOff = dy * cols * 4;
    for (let col = 0; col < sw; col++) {
      const dx = dstCol0 + col;
      if (dx >= cols) break;
      const si = srcRowOff + (sx0 + col) * 4;
      const di = dstRowOff + dx * 4;
      buf[di] = src[si + 2];
      buf[di + 1] = src[si + 1];
      buf[di + 2] = src[si];
      buf[di + 3] = 255;
    }
  }

  const ci = (py * w + px) * 4;
  return {
    rgb: [src[ci + 2], src[ci + 1], src[ci]],
    patch: { width: cols, height: rows, data: buf },
  };
}

/**
 * `bgra8` SharedBuffer 사본을 WebGL2 직행 업로드 및 지연 2D 폴백/내보내기 겸용 객체로 감싼다.
 * @param {Uint8Array} data
 * @param {number} width
 * @param {number} height
 */
export function createRawBgraImage(data, width, height) {
  /** @type {Uint8Array | null} */
  let rawData = data;
  /** @type {any} */
  let canvasCache = null;
  const defaultCreateCanvas = (/** @type {number} */ w, /** @type {number} */ h) => {
    if (typeof OffscreenCanvas === 'function') return new OffscreenCanvas(w, h);
    if (typeof document !== 'undefined') return Object.assign(document.createElement('canvas'), { width: w, height: h });
    return null;
  };
  return {
    kind: /** @type {const} */ ('raw-bgra'),
    width,
    height,
    get data() {
      return rawData;
    },
    /**
     * 2D 폴백 · 모자이크 · PNG 내보내기가 필요할 때만 1회 BGRA -> RGBA(불투명 alpha=255) 변환 캔버스를 만든다.
     * @param {(w: number, h: number) => any} [createCanvas]
     */
    toCanvasSource(createCanvas) {
      if (canvasCache) return canvasCache;
      if (!rawData || !Number.isSafeInteger(width) || width <= 0 || !Number.isSafeInteger(height) || height <= 0) return null;
      const n = width * height * 4;
      if (!Number.isSafeInteger(n) || rawData.byteLength < n) return null;
      const factory = createCanvas ?? defaultCreateCanvas;
      const canvas = factory(width, height);
      const ctx = canvas?.getContext?.('2d');
      if (!canvas || !ctx) return null;
      const rgba = new Uint8ClampedArray(n);
      swapBgraToRgba32(rawData, rgba, width * height);
      if (typeof ImageData === 'function') {
        ctx.putImageData(new ImageData(rgba, width, height), 0, 0);
      } else if (typeof ctx.createImageData === 'function') {
        const imgData = ctx.createImageData(width, height);
        imgData.data.set(rgba);
        ctx.putImageData(imgData, 0, 0);
      } else {
        return null;
      }
      canvasCache = canvas;
      return canvas;
    },
    /**
     * 전체 4K 캔버스를 변환하지 않고 지정 물리 사각 영역만 BGRA -> RGBA로 변환한 소형 캔버스를 만든다.
     * @param {number} sx
     * @param {number} sy
     * @param {number} sw
     * @param {number} sh
     * @param {(w: number, h: number) => any} [createCanvas]
     */
    toRegionCanvas(sx, sy, sw, sh, createCanvas) {
      if (!rawData || !Number.isSafeInteger(width) || width <= 0 || !Number.isSafeInteger(height) || height <= 0) return null;
      const n = width * height * 4;
      if (!Number.isSafeInteger(n) || rawData.byteLength < n) return null;
      const x0 = Math.max(0, Math.floor(sx));
      const y0 = Math.max(0, Math.floor(sy));
      const x1 = Math.min(width, Math.ceil(sx + sw));
      const y1 = Math.min(height, Math.ceil(sy + sh));
      const rw = x1 - x0;
      const rh = y1 - y0;
      if (rw <= 0 || rh <= 0) return null;
      const factory = createCanvas ?? defaultCreateCanvas;
      const canvas = factory(rw, rh);
      const ctx = canvas?.getContext?.('2d');
      if (!canvas || !ctx) return null;
      const rgba = new Uint8ClampedArray(rw * rh * 4);
      const stride = width * 4;
      const rowBytes = rw * 4;
      for (let r = 0; r < rh; r++) {
        swapBgraToRgba32(rawData, rgba, rw, (y0 + r) * stride + x0 * 4, r * rowBytes);
      }
      if (typeof ImageData === 'function') {
        ctx.putImageData(new ImageData(rgba, rw, rh), 0, 0);
      } else if (typeof ctx.createImageData === 'function') {
        const imgData = ctx.createImageData(rw, rh);
        imgData.data.set(rgba);
        ctx.putImageData(imgData, 0, 0);
      } else {
        return null;
      }
      return { canvas, x: x0, y: y0, w: rw, h: rh };
    },
    /**
     * 중심 픽셀 RGB 및 확대경 패치(`cols × rows`)를 `rawData`에서 직접 샘플링한다.
     * @param {number} px
     * @param {number} py
     * @param {{ sx: number, sy: number, sw: number, sh: number, dstCol: number, dstRow: number }} rect
     * @param {number} [cols=13]
     * @param {number} [rows=11]
     * @param {Uint8ClampedArray | null} [outBuf]
     */
    samplePatch(px, py, rect, cols = 13, rows = 11, outBuf = null) {
      return sampleBgraMagnifierPatch({ width, height, data: rawData }, px, py, rect, cols, rows, outBuf);
    },
    /**
     * 전체 BGRA 원시 버퍼를 대상 RGBA 버퍼로 직접 스왑 기록한다.
     * @param {Uint8Array | Uint8ClampedArray} dst
     */
    writeRgba(dst) {
      if (!rawData || !Number.isSafeInteger(width) || width <= 0 || !Number.isSafeInteger(height) || height <= 0) return false;
      const n = width * height * 4;
      if (rawData.byteLength < n || dst.byteLength < n) return false;
      swapBgraToRgba32(rawData, dst, width * height);
      return true;
    },
    close() {
      if (canvasCache) {
        try {
          canvasCache.width = 0;
          canvasCache.height = 0;
        } catch {
          // 무시
        }
        canvasCache = null;
      }
      rawData = null;
    },
  };
}

/** @type {{ session: number, image: ReturnType<typeof createRawBgraImage>, timer: ReturnType<typeof setTimeout> } | null} */
let stashedEarlyFrame = null;
/** @type {Set<number>} */
const activeFrameSessions = new Set();
let highestHandledSession = 0;
const EARLY_FRAME_TTL_MS = 2500;

function clearStashedEarlyFrame() {
  if (!stashedEarlyFrame) return;
  clearTimeout(stashedEarlyFrame.timer);
  stashedEarlyFrame.image.close();
  stashedEarlyFrame = null;
}

/**
 * Rust `show_draw`가 마운트 이전에 선제 푸시한 `bgra8` SharedBuffer를 받아 즉시 복사·해제한 뒤
 * 해당 세션의 `readDrawFrame`이 호출될 때 0-IPC 왕복으로 꺼내 쓸 수 있게 임시 보관한다.
 * 반환된 함수를 호출하면 리스너와 미소비 버퍼를 정리한다.
 * @returns {() => void}
 */
export function primeDrawFrameListener() {
  const webview = /** @type {any} */ (globalThis).chrome?.webview;
  if (!webview?.addEventListener || !webview?.releaseBuffer) return () => {};
  /** @param {any} event */
  const onEarlyBuffer = (event) => {
    const meta = event.additionalData;
    const session = meta?.session;
    if (typeof session === 'number' && activeFrameSessions.has(session)) return;
    let buffer;
    try {
      buffer = event.getBuffer?.();
      if (typeof session !== 'number' || !Number.isFinite(session) || session <= highestHandledSession) return;
      if (meta?.format !== 'bgra8') return;
      const w = meta.width;
      const h = meta.height;
      const byteLen = Number.isSafeInteger(w) && w > 0 && Number.isSafeInteger(h) && h > 0 ? w * h * 4 : 0;
      if (byteLen > 0 && Number.isSafeInteger(byteLen) && buffer?.byteLength >= byteLen) {
        if (stashedEarlyFrame && stashedEarlyFrame.session >= session) return;
        clearStashedEarlyFrame();
        const copy = new Uint8Array(buffer, 0, byteLen).slice();
        const image = createRawBgraImage(copy, w, h);
        const timer = setTimeout(() => {
          if (stashedEarlyFrame?.session === session) {
            clearStashedEarlyFrame();
          }
        }, EARLY_FRAME_TTL_MS);
        stashedEarlyFrame = { session, image, timer };
      }
    } catch {
      // 잘못된 버퍼는 무시하고 아래 finally에서 해제
    } finally {
      if (buffer !== undefined && buffer !== null) {
        webview.releaseBuffer(buffer);
      }
    }
  };
  webview.addEventListener('sharedbufferreceived', onEarlyBuffer);
  return () => {
    webview.removeEventListener('sharedbufferreceived', onEarlyBuffer);
    clearStashedEarlyFrame();
  };
}

/**
 * 웹뷰가 보낸 읽기 전용 원본을 가져온 뒤 공유 메모리를 즉시 놓는다.
 * - `format === 'bgra8'`: Packed BGRA8 바이트만 복사하고 WebGL2 `FLAG_SWIZZLE_BGRA` 직행 업로드용 객체를 반환(0-디코드).
 * - 기존(`rgba8` 등): `ImageBitmap` 디코드 폴백.
 * @param {number} session
 * @param {AbortSignal} signal
 * @param {() => Promise<unknown>} request
 * @returns {Promise<ImageBitmap | ReturnType<typeof createRawBgraImage> | null>}
 */
export function readDrawFrame(session, signal, request) {
  if (typeof session === 'number' && Number.isFinite(session) && session > highestHandledSession) {
    highestHandledSession = session;
  }
  const webview = /** @type {any} */ (globalThis).chrome?.webview;
  if (!webview?.releaseBuffer || signal.aborted) {
    if (stashedEarlyFrame && stashedEarlyFrame.session <= highestHandledSession) {
      clearStashedEarlyFrame();
    }
    return Promise.resolve(null);
  }
  if (stashedEarlyFrame) {
    if (stashedEarlyFrame.session === session) {
      const { image, timer } = stashedEarlyFrame;
      clearTimeout(timer);
      stashedEarlyFrame = null;
      return Promise.resolve(image);
    }
    if (stashedEarlyFrame.session <= highestHandledSession) {
      clearStashedEarlyFrame();
    }
  }
  return new Promise((resolve) => {
    let settled = false;
    let bufferReceived = false;
    /** @type {ReturnType<typeof setTimeout> | null} */
    let timer = null;
    activeFrameSessions.add(session);
    /** @param {any} [image] */
    function finish(image = null) {
      if (settled) {
        image?.close?.();
        return;
      }
      settled = true;
      activeFrameSessions.delete(session);
      if (timer !== null) {
        clearTimeout(timer);
        timer = null;
      }
      signal.removeEventListener('abort', cancel);
      webview.removeEventListener('sharedbufferreceived', receive);
      resolve(image);
    }
    const cancel = () => finish();
    /** @param {any} event */
    async function receive(event) {
      const meta = event.additionalData;
      if (meta?.session !== session) return;
      bufferReceived = true;
      if (timer !== null) {
        clearTimeout(timer);
        timer = null;
      }
      let buffer;
      try {
        buffer = event.getBuffer?.();
        if (!buffer) {
          cancel();
          return;
        }
        if (meta.format === 'bgra8') {
          const w = meta.width;
          const h = meta.height;
          const byteLen = Number.isSafeInteger(w) && w > 0 && Number.isSafeInteger(h) && h > 0 ? w * h * 4 : 0;
          if (byteLen > 0 && Number.isSafeInteger(byteLen) && buffer?.byteLength >= byteLen) {
            const copy = new Uint8Array(buffer, 0, byteLen).slice();
            finish(createRawBgraImage(copy, w, h));
          } else {
            cancel();
          }
          return;
        }
        if (!globalThis.createImageBitmap) {
          cancel();
          return;
        }
        const pixels = new ImageData(new Uint8ClampedArray(buffer), meta.width, meta.height);
        finish(await createImageBitmap(pixels));
      } catch {
        cancel();
      } finally {
        if (buffer !== undefined && buffer !== null) {
          webview.releaseBuffer(buffer);
        }
      }
    }
    webview.addEventListener('sharedbufferreceived', receive);
    signal.addEventListener('abort', cancel, { once: true });
    Promise.resolve()
      .then(() => request())
      .then(
        () => {
          if (!settled && !bufferReceived) {
            timer = setTimeout(cancel, 1000);
          }
        },
        () => {
          cancel();
        },
      );
  });
}
