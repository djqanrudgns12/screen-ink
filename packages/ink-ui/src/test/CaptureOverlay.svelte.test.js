// C2-22: CaptureOverlay 주석 확정(captureCommitAnnotated) await 누락 시
// 실패 복구(sendFailed) 미실행 및 미처리 거부 방지 검증(L2)
import { expect, test, vi } from 'vitest';
import { render } from '@testing-library/svelte';
import { tick } from 'svelte';
import CaptureOverlay from '../lib/screens/CaptureOverlay.svelte';
import { flushClientState } from './helpers.js';

test('C2-22: captureCommitAnnotated 실패 시 sendFailed 폴백이 호출되고 미처리 거부를 남기지 않는다', async () => {
  /** @type {Array<(e: any) => void>} */
  const subs = [];
  /** @type {any[]} */
  const commitCalls = [];
  let rejectCount = 0;

  const client = {
    getState: async () => ({
      theme: 'light',
      lang: 'ko',
      platform: 'windows',
      mode: { mode: 'capture', session: 1 },
      settings: {},
      shortcuts: [],
    }),
    subscribe(fn) {
      subs.push(fn);
      return () => {};
    },
    overlayReady: async () => {},
    captureAnnotations: async () => {},
    captureCommitAnnotated: vi.fn(async (meta) => {
      commitCalls.push(meta);
      rejectCount += 1;
      throw new Error(`commit fail ${rejectCount}`);
    }),
    run: async () => {},
    uiLog: async () => {},
    analyticsTrack: async () => {},
    updateSetting: async () => ({ ok: true }),
    reportCaptureToastBounds: async () => {},
  };

  // exportAnnotationAsync가 2D 캔버스를 그릴 수 있도록 최소 2D mock 제공
  const origGetContext = HTMLCanvasElement.prototype.getContext;
  const ctxSpy = vi.spyOn(HTMLCanvasElement.prototype, 'getContext').mockImplementation(function (type, opts) {
    if (type !== '2d') return origGetContext.call(this, type, opts);
    const noop = () => {};
    /** @type {HTMLCanvasElement} */
    const self = this;
    return /** @type {any} */ ({
      canvas: self,
      fillStyle: '#000',
      strokeStyle: '#000',
      lineWidth: 1,
      lineCap: 'round',
      lineJoin: 'round',
      globalAlpha: 1,
      globalCompositeOperation: 'source-over',
      font: '16px sans-serif',
      textAlign: 'left',
      textBaseline: 'top',
      save: noop,
      restore: noop,
      setTransform: noop,
      scale: noop,
      clearRect: noop,
      fillRect: noop,
      strokeRect: noop,
      beginPath: noop,
      closePath: noop,
      moveTo: noop,
      lineTo: noop,
      quadraticCurveTo: noop,
      bezierCurveTo: noop,
      arc: noop,
      ellipse: noop,
      fill: noop,
      stroke: noop,
      setLineDash: noop,
      fillText: noop,
      strokeText: noop,
      measureText: () => ({ width: 10 }),
      drawImage: noop,
      getImageData: (_x, _y, w, h) => ({ data: new Uint8ClampedArray(Math.max(1, w * h * 4)), width: w, height: h }),
    });
  });

  const unhandled = [];
  const onUnhandled = (/** @type {any} */ reason) => unhandled.push(reason);
  process.on('unhandledRejection', onUnhandled);

  try {
    render(CaptureOverlay, { props: { client: /** @type {any} */ (client), monitorId: 0 } });
    await flushClientState();

    const mon = { id: 0, bounds: { x: 0, y: 0, w: 1280, h: 720 }, scale: 1 };
    const restoredDoc = {
      schemaVersion: 1,
      id: 'cap-1',
      mode: 'capture',
      monitorId: 0,
      layoutFingerprint: '',
      docSize: { w: 200, h: 120 },
      physSize: { w: 200, h: 120 },
      scale: 1,
      frameId: null,
      background: 'frame',
      pages: [
        {
          id: 'p1',
          background: 'frame',
          items: [
            {
              id: 's1',
              kind: 'stroke',
              tool: 'pen',
              color: 'R',
              width: 4,
              opacity: 1,
              dashed: false,
              points: [
                { x: 10, y: 10, p: 0.5, t: 0 },
                { x: 40, y: 40, p: 0.5, t: 10 },
              ],
            },
          ],
        },
      ],
      activePage: 0,
      view: { s: 1, tx: 0, ty: 0 },
    };

    for (const fn of subs) {
      fn({
        type: 'overlay',
        overlay: {
          session: 1,
          kind: 'region',
          monitors: [mon],
          highlight: { x: 10, y: 10, w: 200, h: 120 },
          restoredAnnotations: [{ monitorId: 0, anchor: { x: 10, y: 10 }, document: restoredDoc }],
        },
      });
    }
    await tick();

    for (const fn of subs) {
      fn({
        type: 'captureCommit',
        request: { session: 1, seq: 7, action: 'copy', rect: { x: 10, y: 10, w: 200, h: 120 } },
      });
    }

    await new Promise((r) => setTimeout(r, 30));
    await tick();

    expect(commitCalls.length).toBe(2);
    expect(Boolean(commitCalls[0]?.failed)).toBe(false);
    expect(commitCalls[1]?.failed).toBe(true);
    expect(unhandled.length).toBe(0);
  } finally {
    process.off('unhandledRejection', onUnhandled);
    ctxSpy.mockRestore();
  }
});

test('N-01·N-02: raw-bgra 캡처 진입 시 4K 오프스크린 캔버스를 생성하지 않고 13×11 확대 패치와 중심 RGB를 직접 샘플링한다', async () => {
  /** @type {Array<(e: any) => void>} */
  const subs = [];
  const w = 1280;
  const h = 720;
  const bgra = new Uint8Array(w * h * 4);
  const cx = 300;
  const cy = 200;
  const idx = (cy * w + cx) * 4;
  bgra[idx] = 11; // B
  bgra[idx + 1] = 22; // G
  bgra[idx + 2] = 233; // R
  bgra[idx + 3] = 0;

  let toCanvasCalled = 0;
  let samplePatchCalls = 0;
  const fakeRawBgra = {
    kind: 'raw-bgra',
    width: w,
    height: h,
    data: bgra,
    toCanvasSource() {
      toCanvasCalled++;
      throw new Error('should not convert full 4K raw-bgra frame');
    },
    samplePatch(px, py, rect, cols, rows, outBuf) {
      samplePatchCalls++;
      outBuf.fill(0);
      const off = (py * w + px) * 4;
      const centerOff = ((rect.dstRow + (py - rect.sy)) * cols + (rect.dstCol + (px - rect.sx))) * 4;
      outBuf[centerOff] = bgra[off + 2];
      outBuf[centerOff + 1] = bgra[off + 1];
      outBuf[centerOff + 2] = bgra[off];
      outBuf[centerOff + 3] = 255;
      return { rgb: [bgra[off + 2], bgra[off + 1], bgra[off]], patch: { width: cols, height: rows, data: outBuf } };
    },
    close() {},
  };

  const client = {
    getState: async () => ({
      theme: 'light',
      lang: 'ko',
      platform: 'windows',
      mode: { mode: 'capture', session: 2 },
      settings: {},
      shortcuts: [],
    }),
    subscribe(fn) {
      subs.push(fn);
      return () => {};
    },
    drawFrame: vi.fn(async () => fakeRawBgra),
    overlayReady: async () => {},
    captureInput: async () => {},
    captureAnnotations: async () => {},
    run: async () => {},
    uiLog: async () => {},
    analyticsTrack: async () => {},
    updateSetting: async () => ({ ok: true }),
    reportCaptureToastBounds: async () => {},
  };

  const origCreateElement = document.createElement.bind(document);
  /** @type {Array<{ w: number, h: number }>} */
  const largeCanvases = [];
  const createElSpy = vi.spyOn(document, 'createElement').mockImplementation((tag, opts) => {
    const el = origCreateElement(tag, opts);
    if (tag === 'canvas') {
      const desc = Object.getOwnPropertyDescriptor(HTMLCanvasElement.prototype, 'width');
      Object.defineProperty(el, 'width', {
        set(v) {
          if (v >= 1280) largeCanvases.push({ w: v, h: el.height });
          desc?.set?.call(el, v);
        },
        get() {
          return desc?.get?.call(el) ?? 0;
        },
        configurable: true,
      });
    }
    return el;
  });

  const origGetContext = HTMLCanvasElement.prototype.getContext;
  const ctxSpy = vi.spyOn(HTMLCanvasElement.prototype, 'getContext').mockImplementation(function (type, opts) {
    if (type !== '2d') return origGetContext.call(this, type, opts);
    const noop = () => {};
    return /** @type {any} */ ({
      canvas: this,
      imageSmoothingEnabled: true,
      clearRect: noop,
      fillRect: noop,
      drawImage: noop,
      createImageData: (cw, ch) => ({ data: new Uint8ClampedArray(cw * ch * 4), width: cw, height: ch }),
      putImageData: noop,
    });
  });

  try {
    const { container, unmount } = render(CaptureOverlay, { props: { client: /** @type {any} */ (client), monitorId: 0 } });
    await flushClientState();

    const mon = { id: 0, bounds: { x: 0, y: 0, w: 1280, h: 720 }, scale: 1, frameUrl: 'http://ink.localhost/frame/2' };
    for (const fn of subs) {
      fn({
        type: 'overlay',
        overlay: {
          session: 2,
          kind: 'region',
          nativeFrame: true,
          cursor: { x: cx, y: cy },
          monitors: [mon],
        },
      });
    }
    await vi.waitFor(() => {
      expect(samplePatchCalls).toBeGreaterThanOrEqual(1);
    });
    await tick();

    expect(toCanvasCalled).toBe(0);
    expect(largeCanvases.length).toBe(0);
    expect(container.textContent).toContain('#E9160B');
    unmount();
  } finally {
    createElSpy.mockRestore();
    ctxSpy.mockRestore();
  }
});

// 캡처 범위 휠도 판서와 같은 휠 칸 판정: 맥 마우스 휠을 천천히(사건 간격 > 180ms) 한 칸씩 굴려도 칸마다 한 번 보낸다.
test('맥 범위 휠: 천천히 한 칸(4.000244 px)씩 굴려도 칸마다 wheel 입력을 보낸다', async () => {
  /** @type {Array<(e: any) => void>} */
  const subs = [];
  /** @type {any[]} */
  const inputs = [];
  const client = {
    getState: async () => ({
      theme: 'light',
      lang: 'ko',
      platform: 'macos',
      mode: { mode: 'capture', session: 3 },
      settings: {},
      shortcuts: [],
    }),
    subscribe(fn) {
      subs.push(fn);
      return () => {};
    },
    overlayReady: async () => {},
    captureInput: vi.fn(async (input) => {
      inputs.push(input);
    }),
    run: async () => {},
    uiLog: async () => {},
    analyticsTrack: async () => {},
    updateSetting: async () => ({ ok: true }),
    reportCaptureToastBounds: async () => {},
  };
  const { getByRole } = render(CaptureOverlay, { props: { client: /** @type {any} */ (client), monitorId: 0 } });
  await flushClientState();
  const mon = { id: 0, bounds: { x: 0, y: 0, w: 1280, h: 720 }, scale: 1 };
  for (const fn of subs) {
    fn({ type: 'overlay', overlay: { session: 3, kind: 'region', monitors: [mon], highlight: { x: 10, y: 10, w: 200, h: 120 } } });
  }
  await tick();

  const root = getByRole('application');
  for (const timeStamp of [1000, 1400, 1800]) {
    const ev = new WheelEvent('wheel', { deltaY: -4.000244140625, deltaMode: 0, clientX: 100, clientY: 100, bubbles: true, cancelable: true });
    Object.defineProperty(ev, 'timeStamp', { value: timeStamp });
    root.dispatchEvent(ev);
    expect(ev.defaultPrevented).toBe(true);
  }
  await new Promise((r) => setTimeout(r, 0));
  await tick();
  const wheels = inputs.filter((i) => i?.type === 'wheel');
  expect(wheels).toEqual([
    { type: 'wheel', dy: -1 },
    { type: 'wheel', dy: -1 },
    { type: 'wheel', dy: -1 },
  ]);
});
