// C2-22: CaptureOverlay 주석 확정(captureCommitAnnotated) await 누락 시
// 실패 복구(sendFailed) 미실행 및 미처리 거부 방지 검증(L2)
import { expect, test, vi } from 'vitest';
import { render } from '@testing-library/svelte';
import { tick } from 'svelte';
import CaptureOverlay from '../lib/screens/CaptureOverlay.svelte';
import { createPointerEvent, flushClientState } from './helpers.js';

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

test('확정 후 비활성 클릭 확장·커서 즉시 동기화·유휴 IPC 0·팝오버 닫기 격리·포인터 유실 자가 복구', async () => {
  /** @type {Array<(e: any) => void>} */
  const subs = [];
  /** @type {any[]} */
  const inputs = [];
  let seq = 1;
  let rectState = { x: 200, y: 150, w: 300, h: 200 }; // [200..500) x [150..350)
  const client = {
    getState: async () => ({
      theme: 'light',
      lang: 'ko',
      platform: 'windows',
      mode: { mode: 'capture', session: 4 },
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
      if (input?.type === 'gestureUp' && input.button === 0) {
        // 비활성 우측 바깥 클릭(x=700, y=250) -> 가로만 단조 확장(200..701)
        const nextRight = Math.max(rectState.x + rectState.w, input.x + 1);
        rectState = { x: rectState.x, y: rectState.y, w: nextRight - rectState.x, h: rectState.h };
        for (const fn of subs) {
          fn({
            type: 'capture',
            view: {
              session: 4,
              seq: input.seq,
              viewSeq: ++seq,
              phase: 'confirmed',
              rect: rectState,
              guides: [],
              magnet: true,
              path: [],
              level: -1,
              cursorIncluded: false,
              help: false,
            },
          });
        }
      }
    }),
    run: async () => {},
    uiLog: async () => {},
    analyticsTrack: async () => {},
    updateSetting: async () => ({ ok: true }),
    reportCaptureToastBounds: async () => {},
  };

  const { container } = render(CaptureOverlay, { props: { client: /** @type {any} */ (client), monitorId: 0 } });
  await flushClientState();

  const mon0 = { id: 0, bounds: { x: 0, y: 0, w: 1280, h: 720 }, scale: 1 };
  const mon1 = { id: 1, bounds: { x: 1280, y: 0, w: 1280, h: 720 }, scale: 1 };
  for (const fn of subs) {
    fn({ type: 'overlay', overlay: { session: 4, kind: 'region', monitors: [mon0, mon1], highlight: rectState } });
    fn({
      type: 'capture',
      view: {
        session: 4,
        seq: 1,
        viewSeq: 1,
        phase: 'confirmed',
        rect: rectState,
        guides: [],
        magnet: true,
        path: [],
        level: -1,
        cursorIncluded: false,
        help: false,
      },
    });
  }
  await tick();

  const root = /** @type {HTMLElement} */ (container.querySelector('.ink-overlay'));
  root.getBoundingClientRect = () =>
    /** @type {DOMRect} */ ({ left: 0, top: 0, width: 1280, height: 720, right: 1280, bottom: 720, x: 0, y: 0, toJSON: () => ({}) });

  // 1) 비활성 영역 호버 시 인라인 resize/move 커서 미지정 -> CSS 고대비 십자 커서 적용
  root.dispatchEvent(createPointerEvent('pointermove', { pointerId: 1, buttons: 0, clientX: 700, clientY: 250 }));
  await tick();
  expect(root.style.cursor).toBe('');

  // 2) 비활성 영역 클릭(x=700, y=250) -> 확정 확장 직후 마우스 이동 없이도 경계 커서(ew-resize) 즉시 동기화
  root.dispatchEvent(createPointerEvent('pointerdown', { pointerId: 1, button: 0, buttons: 1, clientX: 700, clientY: 250 }));
  root.dispatchEvent(createPointerEvent('pointerup', { pointerId: 1, button: 0, buttons: 0, clientX: 700, clientY: 250 }));
  await new Promise((r) => setTimeout(r, 10));
  await tick();
  expect(root.style.cursor).toBe('ew-resize');

  // 3) 확장 뒤 마우스를 계속 움직여도 좀비 드래그 0건 & 유휴 Confirmed moveBatch IPC 0건
  const countBeforeIdleMoves = inputs.length;
  for (const [cx, cy] of [
    [820, 260],
    [900, 300],
    [1000, 400],
  ]) {
    root.dispatchEvent(createPointerEvent('pointermove', { pointerId: 1, buttons: 0, clientX: cx, clientY: cy }));
  }
  await new Promise((r) => setTimeout(r, 30));
  await tick();
  expect(root.dataset.phase).toBe('confirmed');
  expect(inputs.slice(countBeforeIdleMoves).filter((i) => i?.type === 'moveBatch').length).toBe(0);

  // 4) [저장 ▾] 팝오버가 열린 상태에서 바깥 비활성 영역 클릭 -> 팝오버만 닫히고 captureInput 추가 호출 0회
  const saveMenuBtn = /** @type {HTMLButtonElement} */ (container.querySelector('.ink-toolbar-caret'));
  expect(saveMenuBtn).toBeTruthy();
  saveMenuBtn.click();
  await tick();
  expect(container.querySelector('.ink-save-popover')).toBeTruthy();
  const countBeforeCloseSave = inputs.length;
  root.dispatchEvent(createPointerEvent('pointerdown', { pointerId: 2, button: 0, buttons: 1, clientX: 1100, clientY: 600 }));
  root.dispatchEvent(createPointerEvent('pointerup', { pointerId: 2, button: 0, buttons: 0, clientX: 1100, clientY: 600 }));
  await tick();
  expect(container.querySelector('.ink-save-popover')).toBeNull();
  expect(inputs.length).toBe(countBeforeCloseSave);

  // 5) pointerup 유실 후 mouse buttons=0 이동 시 활성 제스처 자가 복구
  root.dispatchEvent(createPointerEvent('pointerdown', { pointerId: 3, button: 0, buttons: 1, clientX: 50, clientY: 50 }));
  root.dispatchEvent(createPointerEvent('pointermove', { pointerId: 3, buttons: 1, clientX: 140, clientY: 140 }));
  await new Promise((r) => setTimeout(r, 30));
  await tick();
  expect(root.dataset.phase).toBe('drag');
  root.dispatchEvent(createPointerEvent('pointermove', { pointerId: 3, pointerType: 'mouse', buttons: 0, clientX: 160, clientY: 160 }));
  await new Promise((r) => setTimeout(r, 10));
  await tick();
  expect(root.dataset.phase).toBe('confirmed');
  expect(inputs.some((i) => i?.type === 'cancelGesture')).toBe(true);
});

test('인접 모니터 경계(6px 이음새)에서도 confirmedClientRect 기준으로 리사이즈 커서를 일치시킨다', async () => {
  /** @type {Array<(e: any) => void>} */
  const subs = [];
  const client = {
    getState: async () => ({
      theme: 'light',
      lang: 'ko',
      platform: 'windows',
      mode: { mode: 'capture', session: 5 },
      settings: {},
      shortcuts: [],
    }),
    subscribe(fn) {
      subs.push(fn);
      return () => {};
    },
    overlayReady: async () => {},
    captureInput: async () => {},
    run: async () => {},
    uiLog: async () => {},
    analyticsTrack: async () => {},
    updateSetting: async () => ({ ok: true }),
    reportCaptureToastBounds: async () => {},
  };

  // 모니터 1(x=1920..3840)에서, 모니터 0(x=0..1920)에만 들어 있는 확정 영역(x=1000..1920)을 관찰
  const { container } = render(CaptureOverlay, { props: { client: /** @type {any} */ (client), monitorId: 1 } });
  await flushClientState();
  const mon0 = { id: 0, bounds: { x: 0, y: 0, w: 1920, h: 1080 }, scale: 1 };
  const mon1 = { id: 1, bounds: { x: 1920, y: 0, w: 1920, h: 1080 }, scale: 1 };
  for (const fn of subs) {
    fn({ type: 'overlay', overlay: { session: 5, kind: 'region', monitors: [mon0, mon1] } });
    fn({
      type: 'capture',
      view: {
        session: 5,
        seq: 1,
        viewSeq: 1,
        phase: 'confirmed',
        rect: { x: 1000, y: 200, w: 920, h: 300 },
        guides: [],
        magnet: true,
        path: [],
        level: -1,
        cursorIncluded: false,
        help: false,
      },
    });
  }
  await tick();

  const root = /** @type {HTMLElement} */ (container.querySelector('.ink-overlay'));
  root.getBoundingClientRect = () =>
    /** @type {DOMRect} */ ({ left: 0, top: 0, width: 1920, height: 1080, right: 1920, bottom: 1080, x: 0, y: 0, toJSON: () => ({}) });

  // 모니터 1의 왼쪽 3px 지점(전역 x=1923)은 rect.right()=1920에서 3px 거리 -> ew-resize 커서 표시
  root.dispatchEvent(createPointerEvent('pointermove', { pointerId: 1, buttons: 0, clientX: 3, clientY: 350 }));
  await tick();
  expect(root.style.cursor).toBe('ew-resize');

  // 10px 떨어진 곳은 비활성 영역 -> 인라인 커서 없음(고대비 십자)
  root.dispatchEvent(createPointerEvent('pointermove', { pointerId: 1, buttons: 0, clientX: 10, clientY: 350 }));
  await tick();
  expect(root.style.cursor).toBe('');
});

test.each(['주석 도구 전환', '놓기 좌표 누락', '서버 소유 해제', '보조 버튼 놓기'])('%s 뒤 놓기에서 원래 포인터 제스처만 닫는다', async (reason) => {
  const subs = [];
  const inputs = [];
  const client = {
    getState: async () => ({ theme: 'light', lang: 'ko', platform: 'windows', mode: { mode: 'capture', session: 5 }, settings: {}, shortcuts: [] }),
    subscribe(fn) { subs.push(fn); return () => {}; },
    captureInput: async (input) => { inputs.push(input); },
    overlayReady: async () => {},
    captureAnnotations: async () => {},
  };
  const { container } = render(CaptureOverlay, { props: { client: /** @type {any} */ (client), monitorId: 0 } });
  await flushClientState();
  const mon = { id: 0, bounds: { x: 0, y: 0, w: 1280, h: 720 }, scale: 1 };
  const view = { session: 5, seq: 0, viewSeq: 1, phase: 'confirmed', rect: { x: 20, y: 20, w: 200, h: 150 }, path: [], guides: [] };
  const emit = (e) => subs.forEach((fn) => fn(e));
  emit({ type: 'overlay', overlay: { session: 5, kind: 'region', monitors: [mon] } });
  emit({ type: 'capture', view });
  await tick();
  const root = container.querySelector('.ink-overlay');
  root.dispatchEvent(createPointerEvent('pointerdown', { clientX: 100, clientY: 100 }));
  await flushClientState();
  const press = inputs.find((i) => i.type === 'gestureDown').order.pressId;

  if (reason === '보조 버튼 놓기') {
    for (const button of [1, 3, 4]) {
      root.dispatchEvent(createPointerEvent('pointerup', { button, buttons: 1 }));
    }
    await flushClientState();
    expect(inputs.filter((i) => i.type === 'cancelGesture' || i.type === 'gestureUp')).toHaveLength(0);
    root.dispatchEvent(createPointerEvent('pointerup', { button: 0, buttons: 0 }));
    await flushClientState();
    expect(inputs.filter((i) => i.type === 'gestureUp').map((i) => i.order.pressId)).toEqual([press]);
    expect(inputs.filter((i) => i.type === 'cancelGesture')).toHaveLength(0);
    return;
  }
  if (reason === '주석 도구 전환') {
    emit({ type: 'capture', view: { ...view, viewSeq: 2, gestureId: 0, annotTool: 'pen' } });
    await tick();
    expect(root.dataset.annotTool).toBe('pen');
  }
  root.dispatchEvent(createPointerEvent('pointerup', { pointerId: 2, isPrimary: false }));
  await flushClientState();
  expect(inputs.filter((i) => i.type === 'cancelGesture')).toHaveLength(0);
  if (reason === '서버 소유 해제') {
    emit({ type: 'capture', view: { ...view, seq: undefined, viewSeq: 2, gestureId: press } });
    await tick();
  }
  const up = createPointerEvent('pointerup');
  if (reason === '놓기 좌표 누락') Object.defineProperty(up, 'clientX', { value: NaN });
  root.dispatchEvent(up);
  await flushClientState();
  const cancels = inputs.filter((i) => i.type === 'cancelGesture').map((i) => i.order.pressId);
  expect(cancels).toEqual(reason === '서버 소유 해제' ? [] : [press]);
  expect(inputs.filter((i) => i.type === 'gestureUp')).toHaveLength(0);
});
