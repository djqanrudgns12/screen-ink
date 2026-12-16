import { expect, test, vi } from 'vitest';
import { render } from '@testing-library/svelte';
import { tick } from 'svelte';
import DrawOverlay from '../lib/screens/DrawOverlay.svelte';
import { createFakeClient } from '@screen-ink/client/fake';
import { createPointerEvent, flushClientState } from './helpers.js';

test('초기 platform prop이 macos이면 getState 응답 전 첫 맥 줄 단위 휠 입력에서도 배율이 1.1로 확대된다', async () => {
  const base = createFakeClient({ platform: 'macos' });
  const client = {
    ...base,
    // getState가 아직 도착하지 않은 초기 마운트 구간 재현
    getState: () => new Promise(() => {}),
  };
  const session = {
    session: 101,
    board: true,
    zoomLinked: false,
    monitor: { id: 0, bounds: { x: 0, y: 0, w: 1280, h: 720 }, scale: 1 },
    initialView: { s: 1, tx: 0, ty: 0 },
  };
  const islandPatches = [];
  client.drawIsland = async (patch) => {
    islandPatches.push(patch);
  };

  const { container, unmount } = render(DrawOverlay, {
    props: { client: /** @type {any} */ (client), session, monitorId: 0, platform: 'macos' },
  });
  await tick();

  const root = /** @type {HTMLElement} */ (container.querySelector('[role="application"]'));
  expect(root).toBeTruthy();
  vi.spyOn(root, 'getBoundingClientRect').mockReturnValue(new DOMRect(0, 0, 1280, 720));

  const ev = new WheelEvent('wheel', {
    deltaY: -4.000244140625,
    deltaMode: 0,
    clientX: 640,
    clientY: 360,
    bubbles: true,
    cancelable: true,
  });
  Object.defineProperties(ev, { clientX: { value: 640 }, clientY: { value: 360 } });
  root.dispatchEvent(ev);
  await tick();

  // 우클릭이 아닌 휠 목표 배율 검증을 위해 확대 연동 세션에서도 동일 확인
  unmount();

  const zoomSession = {
    session: 102,
    board: false,
    zoomLinked: true,
    monitor: { id: 0, bounds: { x: 0, y: 0, w: 1280, h: 720 }, scale: 1 },
    initialView: { s: 1, tx: 0, ty: 0 },
  };
  /** @type {any} */
  let finishedOpts = null;
  const zoomClient = {
    ...client,
    async drawFinish(opts) {
      finishedOpts = opts;
    },
  };
  const r2 = render(DrawOverlay, {
    props: { client: /** @type {any} */ (zoomClient), session: zoomSession, monitorId: 0, platform: 'macos' },
  });
  await tick();
  const root2 = /** @type {HTMLElement} */ (r2.container.querySelector('[role="application"]'));
  vi.spyOn(root2, 'getBoundingClientRect').mockReturnValue(new DOMRect(0, 0, 1280, 720));
  const ev2 = new WheelEvent('wheel', {
    deltaY: -4.000244140625,
    deltaMode: 0,
    clientX: 640,
    clientY: 360,
    bubbles: true,
    cancelable: true,
  });
  Object.defineProperties(ev2, { clientX: { value: 640 }, clientY: { value: 360 } });
  root2.dispatchEvent(ev2);
  // 우클릭(returnToZoom)은 finishZoomMotion()으로 zoomTarget을 즉시 확정해 view로 넘긴다
  root2.dispatchEvent(createPointerEvent('pointerdown', { pointerId: 1, button: 2, buttons: 2, clientX: 640, clientY: 360 }));
  await tick();
  await flushClientState();
  expect(finishedOpts?.action).toBe('returnToZoom');
  expect(finishedOpts?.view?.s).toBe(1.1);
  r2.unmount();
});

test('확대 연동(zoomLinked) 세션에서 배경 프레임 지연 중에도 첫 획이 기록되고 1.2초 감시견이 조기에 drawReady를 보내지 않는다', async () => {
  vi.useFakeTimers();
  try {
    const base = createFakeClient();
    /** @type {((v: any) => void) | null} */
    let resolveFrame = null;
    let readyCalls = 0;
    /** @type {any} */
    let lastFinished = null;

    const client = {
      ...base,
      drawFrame: () =>
        new Promise((res) => {
          resolveFrame = res;
        }),
      async drawReady() {
        readyCalls += 1;
      },
      async drawFinish(opts) {
        lastFinished = opts;
      },
    };

    const session = {
      session: 201,
      board: false,
      zoomLinked: true,
      monitor: {
        id: 0,
        bounds: { x: 0, y: 0, w: 1280, h: 720 },
        scale: 1,
        frameUrl: 'http://ink.localhost/frame/201/0',
      },
      initialView: { s: 2, tx: -320, ty: -180 },
    };

    const { container, unmount } = render(DrawOverlay, {
      props: { client: /** @type {any} */ (client), session, monitorId: 0 },
    });
    await tick();

    const wrap = /** @type {HTMLElement} */ (container.querySelector('.ink-draw-canvas-wrap'));
    expect(wrap?.dataset.ready).toBe('true');

    // 배경 프레임이 아직 도착하지 않은 상태에서 첫 획 입력 -> 유실 없이 1개 기록되어야 함
    const root = /** @type {HTMLElement} */ (container.querySelector('[role="application"]'));
    root.dispatchEvent(createPointerEvent('pointerdown', { pointerId: 1, button: 0, buttons: 1, clientX: 200, clientY: 200 }));
    root.dispatchEvent(createPointerEvent('pointermove', { pointerId: 1, button: -1, buttons: 1, clientX: 340, clientY: 260 }));
    root.dispatchEvent(createPointerEvent('pointerup', { pointerId: 1, button: 0, buttons: 0, clientX: 340, clientY: 260 }));
    await tick();

    // 1.2초 감시견 시한이 지나도 배경 도착 전에는 drawReady를 성급히 보내 정지 확대 배경을 내리지 않아야 함
    await vi.advanceTimersByTimeAsync(1500);
    expect(readyCalls).toBe(0);

    // 배경 프레임 도착 후에는 drawReady가 정상 발송되어야 함
    resolveFrame?.({ width: 1280, height: 720, close() {} });
    await vi.advanceTimersByTimeAsync(500);
    expect(readyCalls).toBe(1);

    // 종료(Esc) 시 kept 문서에 방금 그린 첫 획 1개가 보존되어 있어야 함
    window.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', code: 'Escape', bubbles: true, cancelable: true }));
    await vi.advanceTimersByTimeAsync(50);
    const items = lastFinished?.kept?.document?.pages?.[0]?.items ?? [];
    expect(items.length).toBe(1);
    unmount();
  } finally {
    vi.useRealTimers();
  }
});

test('drawFinish가 거부되면 closing·finished 래치를 해제하고 getState()를 1회 재동기화해 화면 먹통을 막는다', async () => {
  const base = createFakeClient();
  let shouldReject = true;
  let finishCalls = 0;
  let getStateCalls = 0;

  const client = {
    ...base,
    async getState() {
      getStateCalls += 1;
      return base.getState();
    },
    async drawFinish() {
      finishCalls += 1;
      if (shouldReject) {
        throw new Error('draw_finish rejected');
      }
    },
  };

  const session = {
    session: 301,
    board: true,
    zoomLinked: false,
    monitor: { id: 0, bounds: { x: 0, y: 0, w: 1280, h: 720 }, scale: 1 },
    initialView: { s: 1, tx: 0, ty: 0 },
  };

  const { container, unmount } = render(DrawOverlay, {
    props: { client: /** @type {any} */ (client), session, monitorId: 0 },
  });
  await flushClientState();
  const initialGetStateCalls = getStateCalls;

  const overlay = /** @type {HTMLElement} */ (container.querySelector('.ink-draw-overlay'));
  expect(overlay).toBeTruthy();

  // 첫 종료 시도 -> drawFinish 거부
  window.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', code: 'Escape', bubbles: true, cancelable: true }));
  await flushClientState();

  await vi.waitFor(() => {
    expect(finishCalls).toBe(1);
    expect(getStateCalls).toBe(initialGetStateCalls + 1);
  });
  // closing 래치가 풀려 pointer-events: none 고착이 해제되어야 함
  expect(overlay.style.pointerEvents).not.toBe('none');

  // 재시도 시 정상적으로 drawFinish가 다시 호출되어야 함(finished 래치도 해제됨)
  shouldReject = false;
  window.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', code: 'Escape', bubbles: true, cancelable: true }));
  await flushClientState();
  expect(finishCalls).toBe(2);
  unmount();
});

test('동일한 settingsRevision과 단축키 구성을 가진 state 방송이 연속 도착해도 섬 4초 유휴 흐림 타이머가 초기화되지 않는다', async () => {
  vi.useFakeTimers();
  try {
    const base = createFakeClient();
    const initialState = await base.getState();
    /** @type {Array<(ev: any) => void>} */
    const listeners = [];
    /** @type {any[]} */
    const islandPatches = [];

    const client = {
      ...base,
      subscribe(fn) {
        listeners.push(fn);
        return () => {
          const idx = listeners.indexOf(fn);
          if (idx >= 0) listeners.splice(idx, 1);
        };
      },
      async drawIsland(patch) {
        islandPatches.push(patch);
      },
    };

    const session = {
      session: 401,
      board: true,
      zoomLinked: false,
      monitor: { id: 0, bounds: { x: 0, y: 0, w: 1280, h: 720 }, scale: 1 },
      initialView: { s: 1, tx: 0, ty: 0 },
    };

    const { unmount } = render(DrawOverlay, {
      props: { client: /** @type {any} */ (client), session, monitorId: 0 },
    });
    await vi.advanceTimersByTimeAsync(50);

    // 3초 경과 시점(4초 흐림 직전)에 동일 settingsRevision·단축키를 가진 state 방송 2회 수신
    await vi.advanceTimersByTimeAsync(3000);
    const sameState = {
      ...initialState,
      shortcuts: initialState.shortcuts.map((s) => ({ ...s })),
    };
    for (const fn of [...listeners]) fn({ type: 'state', state: sameState });
    await vi.advanceTimersByTimeAsync(200);
    for (const fn of [...listeners]) fn({ type: 'state', state: sameState });

    // 총 4.3초 경과 시점에 4초 유휴 흐림(idleDim: true)이 이미 발송되어 있어야 함(타이머가 리셋되지 않음)
    await vi.advanceTimersByTimeAsync(1100);
    expect(islandPatches.some((p) => p?.idleDim === true)).toBe(true);
    unmount();
  } finally {
    vi.useRealTimers();
  }
});
