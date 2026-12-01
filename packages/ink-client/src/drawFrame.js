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
      const factory =
        createCanvas ??
        ((w, h) => {
          if (typeof OffscreenCanvas === 'function') return new OffscreenCanvas(w, h);
          if (typeof document !== 'undefined') return Object.assign(document.createElement('canvas'), { width: w, height: h });
          return null;
        });
      const canvas = factory(width, height);
      const ctx = canvas?.getContext?.('2d');
      if (!canvas || !ctx) return null;
      const rgba = new Uint8ClampedArray(n);
      for (let i = 0; i < n; i += 4) {
        rgba[i] = rawData[i + 2];
        rgba[i + 1] = rawData[i + 1];
        rgba[i + 2] = rawData[i];
        rgba[i + 3] = 255;
      }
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
    if (typeof session !== 'number' || activeFrameSessions.has(session)) return;
    if (meta?.format !== 'bgra8') return;
    const buffer = event.getBuffer();
    try {
      const w = meta.width;
      const h = meta.height;
      const byteLen = Number.isSafeInteger(w) && w > 0 && Number.isSafeInteger(h) && h > 0 ? w * h * 4 : 0;
      if (byteLen > 0 && Number.isSafeInteger(byteLen) && buffer?.byteLength >= byteLen) {
        if (stashedEarlyFrame && stashedEarlyFrame.session > session) return;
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
      webview.releaseBuffer(buffer);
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
  const webview = /** @type {any} */ (globalThis).chrome?.webview;
  if (!webview?.releaseBuffer || signal.aborted) return Promise.resolve(null);
  if (stashedEarlyFrame) {
    if (stashedEarlyFrame.session === session) {
      const { image, timer } = stashedEarlyFrame;
      clearTimeout(timer);
      stashedEarlyFrame = null;
      return Promise.resolve(image);
    }
    if (stashedEarlyFrame.session < session) {
      clearStashedEarlyFrame();
    }
  }
  return new Promise((resolve) => {
    let settled = false;
    activeFrameSessions.add(session);
    /** @param {any} [image] */
    function finish(image = null) {
      if (settled) {
        image?.close?.();
        return;
      }
      settled = true;
      activeFrameSessions.delete(session);
      clearTimeout(timer);
      signal.removeEventListener('abort', cancel);
      webview.removeEventListener('sharedbufferreceived', receive);
      resolve(image);
    }
    const cancel = () => finish();
    /** @param {any} event */
    async function receive(event) {
      const meta = event.additionalData;
      if (meta?.session !== session) return;
      const buffer = event.getBuffer();
      try {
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
        webview.releaseBuffer(buffer);
      }
    }
    const timer = setTimeout(cancel, 1000);
    webview.addEventListener('sharedbufferreceived', receive);
    signal.addEventListener('abort', cancel, { once: true });
    request().catch(cancel);
  });
}
