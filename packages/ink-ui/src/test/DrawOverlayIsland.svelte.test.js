// 판서 섬 갱신 회귀(L2): 손(팬) 모드에서도 엔진 변화가 섬(drawIsland)에 반영되는지 본다.
import { expect, test, vi } from 'vitest';
import { render } from '@testing-library/svelte';
import { tick } from 'svelte';
import DrawOverlay from '../lib/screens/DrawOverlay.svelte';
import { createFakeClient } from '@screen-ink/client/fake';
import { createPointerEvent, flushClientState } from './helpers.js';

test('회귀: 확대 중 우클릭으로 손(팬) 모드에 들어가면 섬의 도구 표시를 갱신하고, 팬 이동만으로는 같은 패치를 다시 보내지 않는다', async () => {
  const client = createFakeClient();
  const islandSpy = vi.spyOn(client, 'drawIsland');
  const session = {
    session: 1,
    board: true,
    zoomLinked: false,
    monitor: { id: 0, bounds: { x: 0, y: 0, w: 1280, h: 720 }, scale: 1 },
    initialView: { s: 2, tx: 0, ty: 0 },
  };
  const { container } = render(DrawOverlay, { props: { client, session, monitorId: 0 } });
  await tick();
  const root = /** @type {HTMLElement} */ (container.querySelector('[role="application"]'));
  expect(root).toBeTruthy();
  islandSpy.mockClear();

  // 확대(2배) 중 우클릭 = 손 모드 켜기
  root.dispatchEvent(createPointerEvent('pointerdown', { pointerId: 1, button: 2, buttons: 2, clientX: 300, clientY: 200 }));
  root.dispatchEvent(createPointerEvent('pointerup', { pointerId: 1, button: 2, buttons: 0, clientX: 300, clientY: 200 }));
  await tick();
  const panPatches = islandSpy.mock.calls.filter(([p]) => /** @type {any} */ (p)?.tool === 'pan');
  expect(panPatches.length).toBe(1);

  // 손 모드에서 끌기(팬) — 도구·배율이 그대로면 섬 IPC를 더 보내지 않는다
  const before = islandSpy.mock.calls.length;
  for (const x of [320, 360, 400]) {
    root.dispatchEvent(createPointerEvent('pointermove', { pointerId: 2, button: -1, buttons: 0, clientX: x, clientY: 220 }));
  }
  await tick();
  expect(islandSpy.mock.calls.length).toBe(before);
});

test('판서 내보내기 캔버스 읽기 실패 및 IPC 거부 시 console.warn을 직접 부르지 않고 uiLog로 기록하며 unhandledrejection이 0건이다', async () => {
  const warnSpy = vi.spyOn(console, 'warn').mockImplementation(() => {});
  const unhandled = [];
  const onUnhandled = (e) => unhandled.push(e.reason);
  window.addEventListener('unhandledrejection', onUnhandled);
  const origOffscreen = globalThis.OffscreenCanvas;
  globalThis.OffscreenCanvas = /** @type {any} */ (
    class BrokenOffscreenCanvas {
      getContext() {
        throw new Error('canvas pixel read blocked');
      }
    }
  );

  try {
    const logs = [];
    const base = createFakeClient();
    const client = {
      ...base,
      async uiLog(level, message) {
        logs.push({ level, message });
      },
      async drawExportReserve() {
        return { ok: true, ticket: 1 };
      },
    };
    const session = {
      session: 7,
      board: true,
      zoomLinked: false,
      monitor: { id: 0, bounds: { x: 0, y: 0, w: 640, h: 480 }, scale: 1 },
      initialView: { s: 1, tx: 0, ty: 0 },
    };

    const { container, unmount } = render(DrawOverlay, { props: { client, session, monitorId: 0 } });
    await flushClientState();
    const root = /** @type {HTMLElement} */ (container.querySelector('[role="application"]'));
    expect(root).toBeTruthy();

    // Ctrl+C 복사 내보내기 트리거 → OffscreenCanvas.getContext 예외 발생
    window.dispatchEvent(new KeyboardEvent('keydown', { key: 'c', ctrlKey: true, bubbles: true, cancelable: true }));
    await flushClientState();
    // 내보내기는 여러 비동기 단계를 거치므로 고정 시간 대신 기록이 도착할 때까지 기다린다(느린 CI 실행기 대비).
    await vi.waitFor(() => expect(logs.some((l) => l.level === 'warn')).toBe(true), { timeout: 2000 });

    expect(warnSpy).not.toHaveBeenCalled();

    // drawExportReserve가 reject되는 경우에도 unhandledrejection 0건
    client.drawExportReserve = async () => {
      throw new Error('reserve ipc failed');
    };
    window.dispatchEvent(new KeyboardEvent('keydown', { key: 's', ctrlKey: true, bubbles: true, cancelable: true }));
    await flushClientState();
    await vi.waitFor(
      () => expect(logs.some((l) => l.level === 'warn' && l.message.includes('reserve ipc failed'))).toBe(true),
      { timeout: 2000 },
    );
    // 거부가 처리되지 않았다면 unhandledrejection은 다음 틱 뒤에 온다 — 한 번 더 쉬고 0건을 본다.
    await new Promise((r) => setTimeout(r, 30));

    expect(unhandled).toEqual([]);
    unmount();
  } finally {
    globalThis.OffscreenCanvas = origOffscreen;
    window.removeEventListener('unhandledrejection', onUnhandled);
    warnSpy.mockRestore();
  }
});

test('drawCaptureRequest 수신 시 현재 확대·판서 화면을 합성해 drawCaptureReady를 보내고, resumeOnOpen이면 F1 복귀 상태를 무공지 복원한다', async () => {
  const base = createFakeClient();
  /** @type {(e: any) => void} */
  let emit = () => {};
  /** @type {Array<{ header: any, bytes: number }>} */
  const readyCalls = [];
  const w = 120;
  const h = 80;
  const docW = Math.max(800, typeof window !== 'undefined' ? window.innerWidth || 0 : 1024);
  const docH = Math.max(600, typeof window !== 'undefined' ? window.innerHeight || 0 : 768);
  const resumeState = {
    document: {
      schemaVersion: 1,
      docSize: { w: docW, h: docH },
      physSize: { w, h },
      pages: [
        {
          id: 'p1',
          background: 'green-chalk',
          items: [
            {
              id: 's1',
              kind: 'stroke',
              tool: 'pen',
              color: 'Y',
              width: 6,
              opacity: 1,
              dashed: false,
              points: [{ x: 10, y: 20, p: 0.5, t: 0 }, { x: 80, y: 50, p: 0.5, t: 16 }],
            },
          ],
        },
      ],
      activePage: 0,
      view: { s: 2, tx: -30, ty: -15 },
    },
    view: { s: 2, tx: -30, ty: -15 },
    tool: 'marker',
    prevTool: 'pen',
    shapeTool: 'rect',
    color: 'G',
    userPenColor: 'B',
    userMarkerColor: 'G',
    boardUserPenColor: 'W',
    boardUserMarkerColor: 'G',
    preBoardPenColor: 'R',
    preBoardMarkerColor: 'Y',
    hasUserColorInput: true,
    widthPx: 8,
    textAlign: 'center',
    textBgStyle: 'filled',
    undoStack: [{ type: 'clear' }],
    redoStack: [],
  };

  const islandSpy = vi.fn();
  const client = {
    ...base,
    subscribe(fn) {
      const off = base.subscribe(fn);
      emit = fn;
      return off;
    },
    async drawReady() {},
    async drawIsland(p) {
      islandSpy(p);
    },
    async drawRestore() {
      return { status: 'none', resume: resumeState };
    },
    async drawCaptureReady(header, rgba) {
      readyCalls.push({ header, bytes: rgba?.byteLength ?? 0 });
    },
  };

  const session = {
    session: 11,
    board: true,
    zoomLinked: false,
    resumeOnOpen: true,
    monitor: { id: 0, bounds: { x: 0, y: 0, w, h }, scale: 1 },
    initialView: { s: 2, tx: -30, ty: -15 },
  };

  // OffscreenCanvas 2D 목업: node/jsdom 환경에서도 exportDrawDocumentRgba 픽셀 읽기 경로를 실제 검증
  const origOffscreen = globalThis.OffscreenCanvas;
  globalThis.OffscreenCanvas = /** @type {any} */ (
    class MockOffscreenCanvas {
      constructor(cw, ch) {
        this.width = cw;
        this.height = ch;
      }
      getContext() {
        const cw = this.width;
        const ch = this.height;
        const noop = () => {};
        return {
          setTransform: noop,
          fillRect: noop,
          clearRect: noop,
          strokeRect: noop,
          beginPath: noop,
          closePath: noop,
          moveTo: noop,
          lineTo: noop,
          quadraticCurveTo: noop,
          rect: noop,
          ellipse: noop,
          arc: noop,
          setLineDash: noop,
          stroke: noop,
          fill: noop,
          fillText: noop,
          save: noop,
          restore: noop,
          clip: noop,
          scale: noop,
          translate: noop,
          drawImage: noop,
          createPattern: () => null,
          measureText: (/** @type {string} */ s) => ({ width: String(s).length * 8 }),
          createImageData: (/** @type {number} */ iw, /** @type {number} */ ih) => ({
            data: new Uint8ClampedArray(iw * ih * 4),
            width: iw,
            height: ih,
          }),
          createRadialGradient: () => ({ addColorStop: noop }),
          createLinearGradient: () => ({ addColorStop: noop }),
          getImageData: () => ({ data: new Uint8ClampedArray(cw * ch * 4) }),
          putImageData: noop,
          fillStyle: '#000',
          strokeStyle: '#000',
          lineWidth: 1,
          lineCap: 'round',
          lineJoin: 'round',
          globalAlpha: 1,
          globalCompositeOperation: 'source-over',
          imageSmoothingEnabled: true,
          imageSmoothingQuality: 'high',
        };
      }
    }
  );

  try {
    const { container, unmount } = render(DrawOverlay, { props: { client, session, monitorId: 0 } });
    await flushClientState();
    // 1) resumeOnOpen 복원 시 도구(형광펜)와 확대 배율(×2.0)이 복원되고 복원 안내 문구(notice)는 없어야 함
    await vi.waitFor(
      () => expect(container.querySelector('button[data-tool="marker"]')?.getAttribute('aria-pressed')).toBe('true'),
      { timeout: 2000 },
    );
    const noticed = islandSpy.mock.calls.some(([p]) => Boolean(/** @type {any} */ (p)?.notice));
    expect(noticed).toBe(false);

    // 2) region 요청 → 확대 뷰·칠판 플래그·resume 상태 + 물리 픽셀 크기 그대로 drawCaptureReady 호출
    emit({ type: 'drawCaptureRequest', seq: 42, session: 11, monitorId: 0, kind: 'region' });
    await vi.waitFor(() => expect(readyCalls.length).toBe(1), { timeout: 2000 });
    expect(readyCalls[0].header).toMatchObject({
      seq: 42,
      session: 11,
      ok: true,
      w,
      h,
      zoomed: true,
      board: true,
      format: 'rgba',
    });
    expect(readyCalls[0].header.resume?.tool).toBe('marker');
    expect(readyCalls[0].header.resume?.view).toEqual({ s: 2, tx: -30, ty: -15 });
    expect(readyCalls[0].bytes).toBe(w * h * 4);

    // 3) quickScreen 요청 → resume 페이로드는 생략하고 픽셀만 전송
    emit({ type: 'drawCaptureRequest', seq: 43, session: 11, monitorId: 0, kind: 'quickScreen' });
    await vi.waitFor(() => expect(readyCalls.length).toBe(2), { timeout: 2000 });
    expect(readyCalls[1].header.ok).toBe(true);
    expect(readyCalls[1].header.resume).toBeUndefined();
    expect(readyCalls[1].bytes).toBe(w * h * 4);

    unmount();
  } finally {
    globalThis.OffscreenCanvas = origOffscreen;
  }
});
