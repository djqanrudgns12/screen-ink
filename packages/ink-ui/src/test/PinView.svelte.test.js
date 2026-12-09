// PinView.svelte 런타임 시험(L2):
// C2-07: 초기화 $effect의 historyTick += 1 자기 의존으로 서식 변경마다 styleHistory가 초기화되던 회귀 검증
import { expect, test } from 'vitest';
import userEvent from '@testing-library/user-event';
import { createFakeClient } from '@screen-ink/client/fake';
import PinView from '../lib/screens/PinView.svelte';
import { createPointerEvent, dispatchLostPointerCapture, flushClientState, renderWithClient } from './helpers.js';

function createPinTestClient() {
  const base = createFakeClient();
  /** @type {Set<(ev: any) => void>} */
  const listeners = new Set();
  /** @type {any[]} */
  const syncPayloads = [];
  let subscribeCalls = 0;

  const client = {
    ...base,
    subscribe(fn) {
      subscribeCalls += 1;
      listeners.add(fn);
      const off = base.subscribe(fn);
      return () => {
        listeners.delete(fn);
        off();
      };
    },
    async pinInfo(id) {
      return {
        id,
        kind: 'text',
        text: '서식 이력 테스트',
        baseW: 260,
        baseH: 120,
        naturalW: 260,
        naturalH: 120,
        zoom: 100,
        opacity: 100,
        themeId: 'glass-card',
        imageFrame: 'theme',
        awaitFit: false,
        layoutRev: 1,
      };
    },
    async pinToolbarSync(_pinId, payload) {
      syncPayloads.push(structuredClone(payload));
    },
  };

  /** @param {any} ev */
  function emit(ev) {
    for (const fn of [...listeners]) {
      fn(ev);
    }
  }

  return {
    client,
    emit,
    syncPayloads,
    getSubscribeCalls: () => subscribeCalls,
  };
}

test('PinView 텍스트 서식 3회 변경 후 실행 취소 3회로 원래 서식이 복원되고 초기화 $effect가 재실행되지 않는다', async () => {
  const harness = createPinTestClient();
  renderWithClient(PinView, {
    client: harness.client,
    props: { pinId: 1 },
  });
  await flushClientState();

  expect(harness.getSubscribeCalls()).toBe(1);

  harness.emit({
    type: 'pinToolbarState',
    pinId: 1,
    open: true,
    mode: 'card',
    subOpen: false,
    focusBorrowed: false,
  });
  await flushClientState();

  // 서식 3회 변경: 굵게 -> 글자 크기 20 -> 기울임
  harness.emit({ type: 'pinToolbarCmd', pinId: 1, cmd: { type: 'toggle', flag: 'bold' } });
  await flushClientState();
  harness.emit({ type: 'pinToolbarCmd', pinId: 1, cmd: { type: 'fontSize', value: 20 } });
  await flushClientState();
  harness.emit({ type: 'pinToolbarCmd', pinId: 1, cmd: { type: 'toggle', flag: 'italic' } });
  await flushClientState();

  // 초기화 $effect가 재실행되지 않아야 함
  expect(harness.getSubscribeCalls()).toBe(1);

  const after3 = harness.syncPayloads.at(-1);
  expect(after3?.canUndo).toBe(true);
  expect(after3?.format.bold).toBe(true);
  expect(after3?.format.fontSize).toBe(20);
  expect(after3?.format.italic).toBe(true);

  // 실행 취소 3회 연속 -> 단계별 복원 확인
  const countBeforeUndo = harness.syncPayloads.length;
  harness.emit({ type: 'pinToolbarCmd', pinId: 1, cmd: { type: 'undo' } });
  await flushClientState();
  expect(harness.syncPayloads.length).toBeGreaterThan(countBeforeUndo);
  const undo1 = harness.syncPayloads.at(-1);
  expect(undo1?.format.italic).toBe(false);
  expect(undo1?.format.fontSize).toBe(20);
  expect(undo1?.format.bold).toBe(true);
  expect(undo1?.canUndo).toBe(true);

  harness.emit({ type: 'pinToolbarCmd', pinId: 1, cmd: { type: 'undo' } });
  await flushClientState();
  const undo2 = harness.syncPayloads.at(-1);
  expect(undo2?.format.italic).toBe(false);
  expect(undo2?.format.fontSize).toBe(13);
  expect(undo2?.format.bold).toBe(true);
  expect(undo2?.canUndo).toBe(true);

  harness.emit({ type: 'pinToolbarCmd', pinId: 1, cmd: { type: 'undo' } });
  await flushClientState();
  const undo3 = harness.syncPayloads.at(-1);
  expect(undo3?.format.italic).toBe(false);
  expect(undo3?.format.fontSize).toBe(13);
  expect(undo3?.format.bold).toBe(false);
  expect(undo3?.canUndo).toBe(false);
  expect(undo3?.canRedo).toBe(true);
});

// ⌥5 클립보드 핀 끌기·크기 조절·렉(2026-12-02 실기): 끌기 끝 알림, 큰 그림 축소본 대기, 단계 직렬화
function deferred() {
  /** @type {(v?: any) => void} */
  let resolve = () => {};
  const promise = new Promise((r) => {
    resolve = r;
  });
  return { promise, resolve };
}

function createImagePinClient(extra = {}) {
  const base = createFakeClient();
  /** @type {Set<(ev: any) => void>} */
  const listeners = new Set();
  /** @type {Array<[number, string]>} */
  const actions = [];
  /** @type {any} */
  const client = {
    ...base,
    subscribe(fn) {
      listeners.add(fn);
      const off = base.subscribe(fn);
      return () => {
        listeners.delete(fn);
        off();
      };
    },
    async pinInfo(id) {
      return {
        id,
        kind: 'image',
        w: 1528,
        h: 13232,
        url: 'ink://localhost/pin/1',
        zoom: 10,
        baseW: 764,
        baseH: 6616,
        naturalW: 764,
        naturalH: 6616,
        hasAlpha: false,
        themeId: 'frosted-tahoe',
        imageFrame: 'none',
        layoutRev: 1,
        ...extra,
      };
    },
    async pinAction(id, action) {
      actions.push([id, action]);
    },
  };
  /** @param {any} ev */
  const emit = (ev) => {
    for (const fn of [...listeners]) fn(ev);
  };
  return { client, emit, actions };
}

test('그림 핀을 3px 넘게 끌면 끌기를 한 번 시작하고, 놓으면 끝을 알리며 놓은 직후 더블클릭으로 닫히지 않는다', async () => {
  const { client, actions } = createImagePinClient();
  const { container } = renderWithClient(PinView, { client, props: { pinId: 1 } });
  await flushClientState();
  const root = /** @type {HTMLElement} */ (container.querySelector('.ink-pin-root'));
  expect(root).toBeTruthy();

  root.dispatchEvent(createPointerEvent('pointerdown', { clientX: 10, clientY: 10 }));
  root.dispatchEvent(createPointerEvent('pointermove', { clientX: 11, clientY: 11 }));
  expect(actions.filter(([, a]) => a === 'drag')).toHaveLength(0);
  root.dispatchEvent(createPointerEvent('pointermove', { clientX: 16, clientY: 10 }));
  root.dispatchEvent(createPointerEvent('pointermove', { clientX: 40, clientY: 30 }));
  expect(actions.filter(([, a]) => a === 'drag')).toEqual([[1, 'drag']]);

  root.dispatchEvent(createPointerEvent('pointerup', { clientX: 40, clientY: 30 }));
  root.dispatchEvent(createPointerEvent('lostpointercapture', { clientX: 40, clientY: 30 }));
  expect(actions.filter(([, a]) => a === 'dragEnd')).toEqual([[1, 'dragEnd']]);

  root.dispatchEvent(new MouseEvent('dblclick', { bubbles: true, cancelable: true }));
  expect(actions.some(([, a]) => a === 'close')).toBe(false);
});

test('그림 핀 더블클릭(끌기 없음)은 닫는다', async () => {
  const { client, actions } = createImagePinClient();
  const { container } = renderWithClient(PinView, { client, props: { pinId: 1 } });
  await flushClientState();
  const root = /** @type {HTMLElement} */ (container.querySelector('.ink-pin-root'));
  root.dispatchEvent(createPointerEvent('pointerdown', { clientX: 10, clientY: 10 }));
  root.dispatchEvent(createPointerEvent('pointerup', { clientX: 10, clientY: 10 }));
  root.dispatchEvent(new MouseEvent('dblclick', { bubbles: true, cancelable: true }));
  expect(actions).toContainEqual([1, 'close']);
  expect(actions.some(([, a]) => a === 'drag' || a === 'dragEnd')).toBe(false);
});

test('큰 그림의 축소본을 만드는 동안 원본을 먼저 불러오지 않고, 같은 주소 알림은 다시 불러오지 않는다', async () => {
  const OrigImage = globalThis.Image;
  /** @type {string[]} */
  const loads = [];
  globalThis.Image = /** @type {any} */ (
    class {
      /** @type {null | (() => void)} */
      onload = null;
      /** @type {null | (() => void)} */
      onerror = null;
      set src(v) {
        loads.push(v);
        queueMicrotask(() => this.onload?.());
      }
    }
  );
  try {
    const { client, emit } = createImagePinClient({ displayPending: true });
    const { container } = renderWithClient(PinView, { client, props: { pinId: 1 } });
    await flushClientState();
    expect(container.querySelector('img')).toBeNull();
    expect(container.querySelector('.ink-pin-placeholder')).toBeTruthy();

    const small = 'ink://localhost/pin/1?dw=153&dh=1325&rev=1';
    emit({ type: 'pinImageReady', id: 1, url: small, rev: 1 });
    await flushClientState();
    await flushClientState();
    expect(container.querySelector('img')?.getAttribute('src')).toBe(small);
    expect(loads).toEqual([small]);

    // 같은 주소·오래된 세대 알림은 다시 받지 않는다
    emit({ type: 'pinImageReady', id: 1, url: small, rev: 2 });
    emit({ type: 'pinImageReady', id: 1, url: 'ink://localhost/pin/1?rev=0', rev: 0 });
    await flushClientState();
    expect(loads).toEqual([small]);
  } finally {
    globalThis.Image = OrigImage;
  }
});

test('축소본이 이미 준비된 그림은 그 주소를 바로 그리고 이전 세대 알림을 버린다', async () => {
  const small = 'ink://localhost/pin/1?dw=153&dh=1325&rev=3';
  const { client, emit } = createImagePinClient({ url: small, displayPending: false, displayRev: 3 });
  const { container } = renderWithClient(PinView, { client, props: { pinId: 1 } });
  await flushClientState();
  expect(container.querySelector('img')?.getAttribute('src')).toBe(small);
  emit({ type: 'pinImageReady', id: 1, url: 'ink://localhost/pin/1', rev: 2 });
  await flushClientState();
  expect(container.querySelector('img')?.getAttribute('src')).toBe(small);
});

test('휠 확대는 응답 전 휠을 하나로 합쳐 한 번에 하나만 보낸다', async () => {
  /** @type {Array<{ dy: number, d: ReturnType<typeof deferred> }>} */
  const calls = [];
  const { client } = createImagePinClient();
  client.pinZoom = (/** @type {number} */ _id, /** @type {number} */ dy) => {
    const d = deferred();
    calls.push({ dy, d });
    return d.promise;
  };
  const { container } = renderWithClient(PinView, { client, props: { pinId: 1 } });
  await flushClientState();
  const root = /** @type {HTMLElement} */ (container.querySelector('.ink-pin-root'));
  for (let i = 0; i < 6; i += 1) {
    root.dispatchEvent(new WheelEvent('wheel', { deltaY: -4, bubbles: true, cancelable: true }));
  }
  root.dispatchEvent(new WheelEvent('wheel', { deltaY: 4, bubbles: true, cancelable: true }));
  await flushClientState();
  expect(calls).toHaveLength(1);
  calls[0].d.resolve(20);
  await flushClientState();
  await flushClientState();
  // 쌓인 휠은 마지막 방향(축소) 한 번으로
  expect(calls).toHaveLength(2);
  expect(calls[1].dy).toBe(1);
  calls[1].d.resolve(10);
  await flushClientState();
  expect(calls).toHaveLength(2);
});

test('크기 조절 단계는 응답 전 프레임을 하나로 합쳐 한 번에 하나만 보낸다', async () => {
  /** @type {Array<ReturnType<typeof deferred>>} */
  const steps = [];
  const { client } = createImagePinClient({ zoom: 100, baseW: 300, baseH: 200, w: 300, h: 200 });
  client.pinResizeStart = async () => ({ ok: true, direct: false });
  client.pinResizeStep = () => {
    const d = deferred();
    steps.push(d);
    return d.promise;
  };
  client.pinResizeEnd = async () => ({ w: 330, h: 220, zoom: 100 });
  const { container } = renderWithClient(PinView, { client, props: { pinId: 1, directResize: false } });
  await flushClientState();
  const handle = /** @type {HTMLElement} */ (container.querySelector('.ink-pin-handle-se'));
  expect(handle).toBeTruthy();
  handle.dispatchEvent(createPointerEvent('pointerdown', { clientX: 300, clientY: 200 }));
  await flushClientState();
  await flushClientState();
  expect(steps).toHaveLength(1);

  // 응답이 오기 전 여러 프레임의 움직임
  for (let i = 0; i < 5; i += 1) {
    handle.dispatchEvent(createPointerEvent('pointermove', { clientX: 300 + i * 5, clientY: 200 + i * 3 }));
    await new Promise((r) => setTimeout(r, 20));
  }
  expect(steps).toHaveLength(1);
  steps[0].resolve({ w: 320, h: 213, scalePct: 107, snapped100: false, aspectFree: false });
  await flushClientState();
  await flushClientState();
  expect(steps).toHaveLength(2);
  steps[1].resolve({ w: 330, h: 220, scalePct: 110, snapped100: false, aspectFree: false });
  await flushClientState();
  expect(steps).toHaveLength(2);
  handle.dispatchEvent(createPointerEvent('pointerup', { clientX: 330, clientY: 220 }));
  await flushClientState();
});

test('시작_실패면_resizing_복구', async () => {
  for (const directResize of [true, false]) {
    for (const mode of ['false', 'reject']) {
      let stepCalls = 0;
      let endCalls = 0;
      const { client } = createImagePinClient({ zoom: 100, baseW: 300, baseH: 200, w: 300, h: 200 });
      client.pinResizeStart = async () => {
        if (mode === 'reject') throw new Error('closed');
        return { ok: false, direct: false };
      };
      client.pinResizeStep = async () => {
        stepCalls += 1;
        return { w: 320, h: 213, scalePct: 107, snapped100: false, aspectFree: false };
      };
      client.pinResizeEnd = async () => {
        endCalls += 1;
        return { w: 300, h: 200, zoom: 100 };
      };

      const { container, unmount } = renderWithClient(PinView, { client, props: { pinId: 1, directResize } });
      await flushClientState();
      const root = /** @type {HTMLElement} */ (container.querySelector('.ink-pin-root'));
      const handle = /** @type {HTMLElement} */ (container.querySelector('.ink-pin-handle-se'));
      expect(root).toBeTruthy();
      expect(handle).toBeTruthy();

      root.dispatchEvent(createPointerEvent('pointerenter', { clientX: 150, clientY: 100 }));
      await flushClientState();
      expect(container.querySelector('.ink-pin-hint')).toBeTruthy();

      handle.dispatchEvent(createPointerEvent('pointerdown', { clientX: 300, clientY: 200 }));
      await flushClientState();
      await flushClientState();

      // 실패 후 resizing이 false로 복구되어 호버 힌트가 다시 보여야 함
      expect(container.querySelector('.ink-pin-hint')).toBeTruthy();

      // 이후 move/up이 와도 resize step/end 요청이 나가지 않아야 함
      handle.dispatchEvent(createPointerEvent('pointermove', { clientX: 320, clientY: 220 }));
      await new Promise((r) => setTimeout(r, 25));
      expect(stepCalls).toBe(0);

      handle.dispatchEvent(createPointerEvent('pointerup', { clientX: 320, clientY: 220 }));
      await flushClientState();
      expect(endCalls).toBe(0);
      unmount();
    }
  }
});

test('끄는중_buttons0이면_dragEnd', async () => {
  const { client, actions } = createImagePinClient();
  const { container, unmount } = renderWithClient(PinView, { client, props: { pinId: 1 } });
  await flushClientState();
  const root = /** @type {HTMLElement} */ (container.querySelector('.ink-pin-root'));
  expect(root).toBeTruthy();

  // 1) pointermove 중 buttons === 0 감지
  root.dispatchEvent(createPointerEvent('pointerdown', { clientX: 10, clientY: 10, buttons: 1 }));
  root.dispatchEvent(createPointerEvent('pointermove', { clientX: 18, clientY: 10, buttons: 1 }));
  expect(actions.filter(([, a]) => a === 'drag')).toHaveLength(1);

  root.dispatchEvent(createPointerEvent('pointermove', { clientX: 22, clientY: 12, buttons: 0 }));
  expect(actions.filter(([, a]) => a === 'dragEnd')).toHaveLength(1);

  root.dispatchEvent(createPointerEvent('pointermove', { clientX: 26, clientY: 14, buttons: 0 }));
  expect(actions.filter(([, a]) => a === 'dragEnd')).toHaveLength(1);

  // 2) lostpointercapture 시 dragEnd
  root.dispatchEvent(createPointerEvent('pointerdown', { clientX: 10, clientY: 10, buttons: 1 }));
  root.dispatchEvent(createPointerEvent('pointermove', { clientX: 18, clientY: 10, buttons: 1 }));
  expect(actions.filter(([, a]) => a === 'drag')).toHaveLength(2);
  dispatchLostPointerCapture(root);
  expect(actions.filter(([, a]) => a === 'dragEnd')).toHaveLength(2);

  unmount();
});

test('끌기중_window_blur는_끌기를_끊지않고_Rust_종료신호로_dragging을_해제한다', async () => {
  const { client, actions } = createImagePinClient();
  const { container, unmount } = renderWithClient(PinView, { client, props: { pinId: 1 } });
  await flushClientState();
  const root = /** @type {HTMLElement} */ (container.querySelector('.ink-pin-root'));
  expect(root).toBeTruthy();

  root.dispatchEvent(createPointerEvent('pointerdown', { clientX: 10, clientY: 10, buttons: 1 }));
  root.dispatchEvent(createPointerEvent('pointermove', { clientX: 18, clientY: 10, buttons: 1 }));
  expect(actions.filter(([, a]) => a === 'drag')).toHaveLength(1);

  // 끌기 도중 창 blur가 발생해도 조기 dragEnd를 보내지 않는다
  window.dispatchEvent(new Event('blur'));
  expect(actions.filter(([, a]) => a === 'dragEnd')).toHaveLength(0);

  // 다른 핀 id의 종료 신호는 무시한다
  window.dispatchEvent(new CustomEvent('ink-pin-drag-end', { detail: { id: 99 } }));

  // 자기 핀 id의 Rust 종료 신호가 오면 dragging이 해제되고 중복 dragEnd를 보내지 않는다
  window.dispatchEvent(new CustomEvent('ink-pin-drag-end', { detail: { id: 1 } }));
  expect(actions.filter(([, a]) => a === 'dragEnd')).toHaveLength(0);

  // dragging 해제 뒤 다시 끌기가 정상 시작되어야 한다
  root.dispatchEvent(createPointerEvent('pointerdown', { clientX: 20, clientY: 20, buttons: 1 }));
  root.dispatchEvent(createPointerEvent('pointermove', { clientX: 28, clientY: 20, buttons: 1 }));
  expect(actions.filter(([, a]) => a === 'drag')).toHaveLength(2);

  unmount();
});

test('drag_시작_IPC_실패시_dragging이_해제되어_다음_끌기가_가능하다', async () => {
  const { client, actions } = createImagePinClient();
  let failNextDrag = true;
  const origPinAction = client.pinAction;
  client.pinAction = async (id, action) => {
    actions.push([id, action]);
    if (action === 'drag' && failNextDrag) {
      failNextDrag = false;
      throw new Error('drag rejected');
    }
    if (action !== 'drag') {
      return origPinAction(id, action);
    }
  };
  const { container, unmount } = renderWithClient(PinView, { client, props: { pinId: 1 } });
  await flushClientState();
  const root = /** @type {HTMLElement} */ (container.querySelector('.ink-pin-root'));
  expect(root).toBeTruthy();

  root.dispatchEvent(createPointerEvent('pointerdown', { clientX: 10, clientY: 10, buttons: 1 }));
  root.dispatchEvent(createPointerEvent('pointermove', { clientX: 18, clientY: 10, buttons: 1 }));
  await flushClientState();
  expect(actions.filter(([, a]) => a === 'drag')).toHaveLength(1);

  root.dispatchEvent(createPointerEvent('pointerdown', { clientX: 20, clientY: 20, buttons: 1 }));
  root.dispatchEvent(createPointerEvent('pointermove', { clientX: 28, clientY: 20, buttons: 1 }));
  await flushClientState();
  expect(actions.filter(([, a]) => a === 'drag')).toHaveLength(2);

  unmount();
});

test('크기_조절_중에는_단계_IPC를_호출하지_않고_앱_진행과_종료_이벤트를_반영한다', async () => {
  // 1) 이미지 핀: 기본 directResize(true) 경로에서 pointermove 중 pinResizeStep 호출 0회 + 진행/종료 이벤트 반영
  let imgStartCalls = 0;
  let imgStepCalls = 0;
  let imgEndCalls = 0;
  const { client: imgClient } = createImagePinClient({ zoom: 100, baseW: 300, baseH: 200, w: 300, h: 200 });
  imgClient.pinResizeStart = async () => {
    imgStartCalls += 1;
    return { ok: true, direct: true };
  };
  imgClient.pinResizeStep = async () => {
    imgStepCalls += 1;
    return { w: 320, h: 213, scalePct: 107, snapped100: false, aspectFree: false };
  };
  imgClient.pinResizeEnd = async () => {
    imgEndCalls += 1;
    return { w: 380, h: 253, zoom: 100 };
  };

  const imgView = renderWithClient(PinView, { client: imgClient, props: { pinId: 1 } });
  await flushClientState();
  const imgHandle = /** @type {HTMLElement} */ (imgView.container.querySelector('.ink-pin-handle-se'));
  expect(imgHandle).toBeTruthy();

  imgHandle.dispatchEvent(createPointerEvent('pointerdown', { clientX: 300, clientY: 200 }));
  await flushClientState();
  for (let i = 0; i < 5; i += 1) {
    imgHandle.dispatchEvent(createPointerEvent('pointermove', { clientX: 305 + i * 8, clientY: 204 + i * 5 }));
    await new Promise((r) => setTimeout(r, 20));
  }
  await flushClientState();
  expect(imgStartCalls).toBe(1);
  expect(imgStepCalls).toBe(0);

  window.dispatchEvent(
    new CustomEvent('ink-pin-resize-progress', {
      detail: { id: 1, w: 360, h: 240, scalePct: 120, snapped100: false, aspectFree: false },
    }),
  );
  await flushClientState();
  const hud = imgView.container.querySelector('.ink-pin-hud');
  expect(hud?.textContent?.trim()).toBe('360 × 240 · 120%');

  // 다른 핀 id의 종료 이벤트는 무시한다
  window.dispatchEvent(
    new CustomEvent('ink-pin-resize-end', {
      detail: { id: 99, w: 100, h: 100, zoom: 100 },
    }),
  );
  await flushClientState();
  expect(imgView.container.querySelector('.ink-pin-hud')).toBeTruthy();

  // 자기 핀 id의 종료 이벤트가 오면 HUD를 닫고 중복 pinResizeEnd IPC를 보내지 않는다
  window.dispatchEvent(
    new CustomEvent('ink-pin-resize-end', {
      detail: { id: 1, w: 380, h: 253, zoom: 100 },
    }),
  );
  await flushClientState();
  expect(imgView.container.querySelector('.ink-pin-hud')).toBeNull();
  expect(imgEndCalls).toBe(0);

  imgHandle.dispatchEvent(createPointerEvent('pointerup', { clientX: 380, clientY: 253 }));
  await flushClientState();
  expect(imgEndCalls).toBe(0);
  imgView.unmount();

  // 2) 텍스트 핀 모서리 크기 조절: 진행 이벤트로 글자 크기 비례 반영 + 종료 시 서식 이력 기록
  let txtStepCalls = 0;
  let txtEndCalls = 0;
  const txtHarness = createPinTestClient();
  txtHarness.client.pinResizeStart = async () => ({ ok: true, direct: true });
  txtHarness.client.pinResizeStep = async () => {
    txtStepCalls += 1;
    return { w: 400, h: 180, scalePct: 154, snapped100: false, aspectFree: false };
  };
  txtHarness.client.pinResizeEnd = async () => {
    txtEndCalls += 1;
    return { w: 520, h: 240, zoom: 100 };
  };

  const txtView = renderWithClient(PinView, { client: txtHarness.client, props: { pinId: 1 } });
  await flushClientState();
  const txtHandle = /** @type {HTMLElement} */ (txtView.container.querySelector('.ink-pin-handle-se'));
  expect(txtHandle).toBeTruthy();

  txtHandle.dispatchEvent(createPointerEvent('pointerdown', { clientX: 260, clientY: 120 }));
  await flushClientState();
  txtHandle.dispatchEvent(createPointerEvent('pointermove', { clientX: 400, clientY: 180 }));
  await new Promise((r) => setTimeout(r, 20));
  await flushClientState();
  expect(txtStepCalls).toBe(0);

  window.dispatchEvent(
    new CustomEvent('ink-pin-resize-progress', {
      detail: { id: 1, w: 520, h: 240, scalePct: 200, snapped100: false, aspectFree: false },
    }),
  );
  await flushClientState();
  const textBody = /** @type {HTMLElement} */ (txtView.container.querySelector('.ink-pin-text-body'));
  expect(textBody.style.fontSize).toBe('26px');

  window.dispatchEvent(
    new CustomEvent('ink-pin-resize-end', {
      detail: { id: 1, w: 520, h: 240, zoom: 100 },
    }),
  );
  await flushClientState();
  expect(txtEndCalls).toBe(0);

  txtHarness.emit({ type: 'pinToolbarCmd', pinId: 1, cmd: { type: 'undo' } });
  await flushClientState();
  expect(textBody.style.fontSize).toBe('13px');
  txtView.unmount();
});

test('크기_조절_중_buttons0이면_pinResizeEnd를_호출해_복구한다', async () => {
  let endCalls = 0;
  const { client } = createImagePinClient({ zoom: 100, baseW: 300, baseH: 200, w: 300, h: 200 });
  client.pinResizeStart = async () => ({ ok: true, direct: true });
  client.pinResizeEnd = async () => {
    endCalls += 1;
    return { w: 320, h: 213, zoom: 100 };
  };

  const { container, unmount } = renderWithClient(PinView, { client, props: { pinId: 1 } });
  await flushClientState();
  const handle = /** @type {HTMLElement} */ (container.querySelector('.ink-pin-handle-se'));
  handle.dispatchEvent(createPointerEvent('pointerdown', { clientX: 300, clientY: 200, buttons: 1 }));
  await flushClientState();

  handle.dispatchEvent(createPointerEvent('pointermove', { clientX: 320, clientY: 213, buttons: 0 }));
  await flushClientState();
  expect(endCalls).toBe(1);

  // 이미 끝난 뒤에는 buttons === 0 이동이 다시 end를 부르지 않는다
  handle.dispatchEvent(createPointerEvent('pointermove', { clientX: 330, clientY: 220, buttons: 0 }));
  await flushClientState();
  expect(endCalls).toBe(1);
  unmount();
});

test('directResize_false와_직접_경로_폴백_응답에서는_단계_IPC로_크기를_조절한다', async () => {
  for (const directResize of [false, true]) {
    /** @type {Array<{ dir: string, direct: unknown }>} */
    const startCalls = [];
    let stepCalls = 0;
    let endCalls = 0;
    const { client } = createImagePinClient({ zoom: 100, baseW: 300, baseH: 200, w: 300, h: 200 });
    client.pinResizeStart = async (_id, dir, _insets, direct) => {
      startCalls.push({ dir, direct });
      return { ok: true, direct: false };
    };
    client.pinResizeStep = async () => {
      stepCalls += 1;
      const w = 300 + stepCalls * 20;
      const h = Math.round((w * 200) / 300);
      return { w, h, scalePct: Math.round((w / 300) * 100), snapped100: false, aspectFree: false };
    };
    client.pinResizeEnd = async () => {
      endCalls += 1;
      return { w: 340, h: 227, zoom: 100 };
    };

    const { container, unmount } = renderWithClient(PinView, {
      client,
      props: { pinId: 1, directResize },
    });
    await flushClientState();
    const handle = /** @type {HTMLElement} */ (container.querySelector('.ink-pin-handle-se'));
    expect(handle).toBeTruthy();

    handle.dispatchEvent(createPointerEvent('pointerdown', { clientX: 300, clientY: 200 }));
    await flushClientState();
    await flushClientState();
    expect(startCalls).toEqual([{ dir: 'se', direct: directResize }]);
    expect(stepCalls).toBe(1);

    handle.dispatchEvent(createPointerEvent('pointermove', { clientX: 340, clientY: 227 }));
    await new Promise((r) => setTimeout(r, 25));
    await flushClientState();
    expect(stepCalls).toBeGreaterThanOrEqual(2);
    expect(container.querySelector('.ink-pin-hud')?.textContent?.trim()).toContain('340 × 227');

    handle.dispatchEvent(createPointerEvent('pointerup', { clientX: 340, clientY: 227 }));
    await flushClientState();
    expect(endCalls).toBe(1);
    expect(container.querySelector('.ink-pin-hud')).toBeNull();
    unmount();
  }
});

test('가짜_클라이언트_미리보기에서는_기본_설정으로_크기_조절과_HUD가_동작한다', async () => {
  const client = createFakeClient();
  await client.run('capture.region');
  await client.captureInput({ type: 'move', x: 800, y: 500 });
  await client.captureInput({ type: 'command', name: 'pin' });

  const before = await client.pinInfo(1);
  expect(before).toBeTruthy();
  const initialW = before?.baseW ?? 0;

  const { container, unmount } = renderWithClient(PinView, { client, props: { pinId: 1 } });
  await flushClientState();
  const handle = /** @type {HTMLElement} */ (container.querySelector('.ink-pin-handle-se'));
  expect(handle).toBeTruthy();

  handle.dispatchEvent(createPointerEvent('pointerdown', { clientX: 300, clientY: 200 }));
  await flushClientState();
  await flushClientState();

  for (let i = 1; i <= 3; i += 1) {
    handle.dispatchEvent(createPointerEvent('pointermove', { clientX: 300 + i * 20, clientY: 200 + i * 12 }));
    await new Promise((r) => setTimeout(r, 25));
    await flushClientState();
  }

  const hud = container.querySelector('.ink-pin-hud');
  expect(hud).toBeTruthy();
  expect(hud?.textContent?.trim()).not.toBe('');

  handle.dispatchEvent(createPointerEvent('pointerup', { clientX: 360, clientY: 236 }));
  await flushClientState();
  expect(container.querySelector('.ink-pin-hud')).toBeNull();

  const after = await client.pinInfo(1);
  expect(after?.baseW ?? 0).toBeGreaterThan(initialW);
  unmount();
});

function createEditableTextPinClient(extra = {}) {
  const base = createFakeClient();
  /** @type {Set<(ev: any) => void>} */
  const listeners = new Set();
  /** @type {Array<[number, string]>} */
  const actions = [];
  /** @type {Array<[number, string]>} */
  const textUpdates = [];
  let resetCalls = 0;
  let toolbarCloseCalls = 0;
  let fullTextCalls = 0;
  let fullTextValue = extra.fullText ?? extra.text ?? '안녕하세요 슉쇽노트입니다';

  const pinInfoData = {
    id: 1,
    kind: 'text',
    text: extra.text ?? '안녕하세요 슉쇽노트입니다',
    truncatedLines: extra.truncatedLines ?? 0,
    truncatedChars: Boolean(extra.truncatedChars),
    baseW: 280,
    baseH: 120,
    naturalW: 280,
    naturalH: 120,
    zoom: 100,
    themeId: extra.themeId ?? 'frosted-tahoe',
    imageFrame: 'theme',
    awaitFit: false,
    layoutRev: 1,
  };

  /** @type {any} */
  const client = {
    ...base,
    subscribe(fn) {
      listeners.add(fn);
      const off = base.subscribe(fn);
      return () => {
        listeners.delete(fn);
        off();
      };
    },
    async pinInfo() {
      return { ...pinInfoData };
    },
    async pinAction(id, action) {
      actions.push([id, action]);
    },
    async pinResetSize() {
      resetCalls += 1;
      return { w: 280, h: 120, zoom: 100 };
    },
    async pinToolbarClose() {
      toolbarCloseCalls += 1;
    },
    async pinFullText() {
      fullTextCalls += 1;
      if (extra.fullTextError) throw new Error(extra.fullTextError);
      return fullTextValue;
    },
    async pinUpdateText(id, text) {
      textUpdates.push([id, text]);
      if (extra.onUpdateText) {
        return extra.onUpdateText(id, text);
      }
      fullTextValue = text;
      pinInfoData.text = text;
      pinInfoData.truncatedLines = 0;
      pinInfoData.truncatedChars = false;
      return { text, truncatedLines: 0, truncatedChars: false, trimmedBytes: false };
    },
  };

  return {
    client,
    actions,
    textUpdates,
    emit(ev) {
      for (const fn of [...listeners]) fn(ev);
    },
    getResetCalls: () => resetCalls,
    getToolbarCloseCalls: () => toolbarCloseCalls,
    getFullTextCalls: () => fullTextCalls,
  };
}

test('텍스트 핀 편집 모드 진입·단축키/IME 차단·Esc 저장·부분 서식 보존·Undo Rust 재동기화가 동작한다', async () => {
  const h = createEditableTextPinClient({ text: '안녕하세요 슉쇽노트입니다' });
  const { container, unmount } = renderWithClient(PinView, {
    client: h.client,
    props: { pinId: 1, platform: 'macos' },
  });
  await flushClientState();

  // '슉쇽노트' [6, 10) 선택 후 굵게 서식 적용
  const bodyEl = /** @type {HTMLElement} */ (container.querySelector('.ink-pin-text-body'));
  const firstTextNode = bodyEl.querySelector('[data-seg-start]')?.firstChild;
  expect(firstTextNode).toBeTruthy();
  const selRange = document.createRange();
  selRange.setStart(/** @type {Node} */ (firstTextNode), 6);
  selRange.setEnd(/** @type {Node} */ (firstTextNode), 10);
  window.getSelection()?.removeAllRanges();
  window.getSelection()?.addRange(selRange);
  bodyEl.dispatchEvent(createPointerEvent('pointerdown', { clientX: 20, clientY: 20 }));
  document.dispatchEvent(createPointerEvent('pointerup', { clientX: 60, clientY: 20 }));
  await flushClientState();
  h.emit({ type: 'pinToolbarState', pinId: 1, open: true, mode: 'selection', subOpen: false, focusBorrowed: false });
  h.emit({ type: 'pinToolbarCmd', pinId: 1, cmd: { type: 'toggle', flag: 'bold' } });
  await flushClientState();

  // 헤더 [✎] 버튼 클릭으로 편집 모드 진입
  const editBtn = /** @type {HTMLButtonElement} */ (container.querySelector('.ink-pin-edit-btn'));
  expect(editBtn).toBeTruthy();
  editBtn.click();
  await flushClientState();

  expect(h.actions).toContainEqual([1, 'focus']);
  expect(h.getToolbarCloseCalls()).toBeGreaterThanOrEqual(1);
  const textarea = /** @type {HTMLTextAreaElement} */ (container.querySelector('.ink-pin-text-editor'));
  expect(textarea).toBeTruthy();
  expect(textarea.value).toBe('안녕하세요 슉쇽노트입니다');

  // 편집 중 0/1 입력은 크기 100% 원복을 유발하지 않아야 한다
  window.dispatchEvent(new KeyboardEvent('keydown', { key: '0', bubbles: true, cancelable: true }));
  window.dispatchEvent(new KeyboardEvent('keydown', { key: '1', bubbles: true, cancelable: true }));
  await flushClientState();
  expect(h.getResetCalls()).toBe(0);

  // 한글 IME 조합 중 Esc는 편집을 종료하거나 창을 닫지 않는다
  textarea.dispatchEvent(new Event('compositionstart', { bubbles: true }));
  window.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true, cancelable: true }));
  await flushClientState();
  expect(container.querySelector('.ink-pin-text-editor')).toBeTruthy();
  expect(h.actions.some(([, a]) => a === 'close')).toBe(false);

  // 조합 종료 후 앞쪽에 "정말 " 삽입
  textarea.value = '정말 안녕하세요 슉쇽노트입니다';
  textarea.dispatchEvent(new Event('compositionend', { bubbles: true }));
  textarea.dispatchEvent(new Event('input', { bubbles: true }));
  await flushClientState();

  // IME 가드(40ms) 경과 후 Esc -> 창 닫기 대신 저장 후 보기 모드 복귀
  await new Promise((r) => setTimeout(r, 50));
  window.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true, cancelable: true }));
  await flushClientState();

  expect(container.querySelector('.ink-pin-text-editor')).toBeNull();
  expect(h.actions.some(([, a]) => a === 'close')).toBe(false);
  expect(h.textUpdates).toEqual([[1, '정말 안녕하세요 슉쇽노트입니다']]);
  expect(container.querySelector('.ink-pin-text-body')?.textContent).toBe('정말 안녕하세요 슉쇽노트입니다');
  // 앞쪽 삽입("정말 ") 뒤에도 '슉쇽노트' 부분 굵게 서식이 [9, 13)으로 보존되어야 한다
  const boldSeg = container.querySelector('[data-seg-start="9"][data-seg-end="13"]');
  expect(boldSeg?.textContent).toBe('슉쇽노트');
  expect(/** @type {HTMLElement} */ (boldSeg)?.style.fontWeight).toBe('700');

  // 보기 모드에서 ⌘Z -> 수정 전 텍스트 복원 및 Rust 재동기화
  window.dispatchEvent(new KeyboardEvent('keydown', { key: 'z', code: 'KeyZ', metaKey: true, bubbles: true, cancelable: true }));
  await flushClientState();
  expect(container.querySelector('.ink-pin-text-body')?.textContent).toBe('안녕하세요 슉쇽노트입니다');
  const restoredBoldSeg = container.querySelector('[data-seg-start="6"][data-seg-end="10"]');
  expect(restoredBoldSeg?.textContent).toBe('슉쇽노트');
  expect(/** @type {HTMLElement} */ (restoredBoldSeg)?.style.fontWeight).toBe('700');
  expect(h.textUpdates.at(-1)).toEqual([1, '안녕하세요 슉쇽노트입니다']);
  unmount();
});

test('변경 없이 편집을 완료해도 다음 편집에서 수정한 글을 저장한다', async () => {
  const h = createEditableTextPinClient({ text: '초기 문구' });
  const { container } = renderWithClient(PinView, { client: h.client, props: { pinId: 1 } });
  await flushClientState();
  const editButton = /** @type {HTMLButtonElement} */ (container.querySelector('.ink-pin-edit-btn'));

  editButton.click();
  await flushClientState();
  expect(container.querySelector('.ink-pin-text-editor')).not.toBeNull();
  editButton.click();
  await flushClientState();
  expect(container.querySelector('.ink-pin-text-editor')).toBeNull();
  expect(h.textUpdates).toEqual([]);

  editButton.click();
  await flushClientState();
  const editor = /** @type {HTMLTextAreaElement} */ (container.querySelector('.ink-pin-text-editor'));
  editor.value = '수정한 문구';
  editor.dispatchEvent(new Event('input', { bubbles: true }));
  editButton.click();
  await flushClientState();

  expect(h.textUpdates).toEqual([[1, '수정한 문구']]);
  expect(container.querySelector('.ink-pin-text-body')?.textContent).toBe('수정한 문구');
});

test('저장 응답을 기다리는 편집기는 글자 입력과 들여쓰기를 받지 않는다', async () => {
  const gate = deferred();
  const h = createEditableTextPinClient({
    text: '초기 문구',
    onUpdateText: async (_id, text) => {
      await gate.promise;
      return { text, truncatedLines: 0, truncatedChars: false, trimmedBytes: false };
    },
  });
  const { container } = renderWithClient(PinView, { client: h.client, props: { pinId: 1 } });
  await flushClientState();
  const editButton = /** @type {HTMLButtonElement} */ (container.querySelector('.ink-pin-edit-btn'));
  editButton.click();
  await flushClientState();
  const editor = /** @type {HTMLTextAreaElement} */ (container.querySelector('.ink-pin-text-editor'));
  const user = userEvent.setup();
  await user.keyboard('!');
  editButton.click();
  await flushClientState();
  expect(h.textUpdates).toEqual([[1, '초기 문구!']]);

  await user.keyboard('?');
  editor.dispatchEvent(new KeyboardEvent('keydown', { key: 'Tab', bubbles: true, cancelable: true }));
  await flushClientState();
  const valueWhileSaving = editor.value;
  gate.resolve();

  expect(valueWhileSaving).toBe('초기 문구!');
  await expect.poll(() => container.querySelector('.ink-pin-text-selectable')?.textContent).toBe('초기 문구!');
});

test('표시되지 않는 마지막 줄만 편집해도 실행 취소와 다시 실행 뒤 전체 복사에 반영된다', async () => {
  const display = Array.from({ length: 200 }, (_, i) => `줄 ${i + 1}`).join('\n');
  const original = `${display}\n편집 전`;
  const edited = `${display}\n편집 후`;
  let stored = original;
  const copied = [];
  const h = createEditableTextPinClient({
    text: display,
    fullText: original,
    truncatedLines: 1,
    onUpdateText: async (_id, text) => {
      stored = text;
      return { text: display, truncatedLines: 1, truncatedChars: false, trimmedBytes: false };
    },
  });
  const pinAction = h.client.pinAction;
  h.client.pinAction = async (id, action) => {
    if (action === 'copy') copied.push(stored);
    await pinAction(id, action);
  };
  const { container } = renderWithClient(PinView, { client: h.client, props: { pinId: 1, platform: 'windows' } });
  await flushClientState();
  const editButton = /** @type {HTMLButtonElement} */ (container.querySelector('.ink-pin-edit-btn'));
  const copyButton = /** @type {HTMLButtonElement} */ (container.querySelector('.ink-pin-copy-btn'));
  editButton.click();
  await flushClientState();
  const editor = /** @type {HTMLTextAreaElement} */ (container.querySelector('.ink-pin-text-editor'));
  editor.value = edited;
  editor.dispatchEvent(new Event('input', { bubbles: true }));
  editButton.click();
  await flushClientState();

  window.dispatchEvent(new KeyboardEvent('keydown', { code: 'KeyZ', ctrlKey: true }));
  copyButton.click();
  await expect.poll(() => copied.length).toBe(1);
  window.dispatchEvent(new KeyboardEvent('keydown', { code: 'KeyZ', ctrlKey: true, shiftKey: true }));
  copyButton.click();
  await expect.poll(() => copied.map((text) => text.split('\n').at(-1))).toEqual(['편집 전', '편집 후']);
  expect(h.textUpdates.map(([, text]) => text.split('\n').at(-1))).toEqual(['편집 후', '편집 전', '편집 후']);
});

test('편집 중 [복사] 클릭은 pinUpdateText 완료를 기다린 뒤 copy를 호출한다', async () => {
  const gate = deferred();
  /** @type {string[]} */
  const order = [];
  const h = createEditableTextPinClient({
    text: '초기 문구',
    onUpdateText: async (_id, text) => {
      order.push(`update:start:${text}`);
      await gate.promise;
      order.push(`update:done:${text}`);
      return { text, truncatedLines: 0, truncatedChars: false, trimmedBytes: false };
    },
  });
  const origPinAction = h.client.pinAction;
  h.client.pinAction = async (id, action) => {
    order.push(`action:${action}`);
    return origPinAction(id, action);
  };

  const { container, unmount } = renderWithClient(PinView, { client: h.client, props: { pinId: 1 } });
  await flushClientState();

  /** @type {HTMLButtonElement} */ (container.querySelector('.ink-pin-edit-btn')).click();
  await flushClientState();

  const textarea = /** @type {HTMLTextAreaElement} */ (container.querySelector('.ink-pin-text-editor'));
  textarea.value = '다듬은 문구';
  textarea.dispatchEvent(new Event('input', { bubbles: true }));
  await flushClientState();

  // 편집 중 헤더 [복사] 버튼 클릭 -> update 완료 전에는 copy가 호출되면 안 된다
  const copyBtn = /** @type {HTMLButtonElement} */ (container.querySelector('.ink-pin-copy-btn'));
  expect(copyBtn).toBeTruthy();
  copyBtn.click();
  await flushClientState();

  expect(order).toContain('update:start:다듬은 문구');
  expect(order).not.toContain('action:copy');

  gate.resolve();
  await flushClientState();
  await flushClientState();

  expect(order.indexOf('update:done:다듬은 문구')).toBeLessThan(order.indexOf('action:copy'));
  unmount();
});

test('잘린 대용량 텍스트 핀은 pinFullText로 전체 원문을 불러와 편집하고, 조회 실패 시 편집 진입을 차단해 원문을 보호한다', async () => {
  // 1. 정상 조회 시 전체 원문으로 편집 시작
  const okHarness = createEditableTextPinClient({
    text: '앞부분 미리보기',
    fullText: '앞부분 미리보기\n뒷부분 숨겨진 원문',
    truncatedLines: 12,
  });
  const view1 = renderWithClient(PinView, { client: okHarness.client, props: { pinId: 1 } });
  await flushClientState();

  // 우클릭 메뉴 [텍스트 수정] 이벤트(pinEdit)로 진입
  okHarness.emit({ type: 'pinEdit', id: 1 });
  await flushClientState();
  await flushClientState();

  expect(okHarness.getFullTextCalls()).toBe(1);
  const ta1 = /** @type {HTMLTextAreaElement} */ (view1.container.querySelector('.ink-pin-text-editor'));
  expect(ta1).toBeTruthy();
  expect(ta1.value).toBe('앞부분 미리보기\n뒷부분 숨겨진 원문');
  view1.unmount();

  // 2. 전체 원문 조회 실패 시 편집 모드로 들어가지 않아 뒷부분 원문 유실을 막는다
  const failHarness = createEditableTextPinClient({
    text: '앞부분 미리보기',
    truncatedLines: 12,
    fullTextError: 'ipc failed',
  });
  const view2 = renderWithClient(PinView, { client: failHarness.client, props: { pinId: 1 } });
  await flushClientState();

  /** @type {HTMLButtonElement} */ (view2.container.querySelector('.ink-pin-edit-btn')).click();
  await flushClientState();
  await flushClientState();

  expect(view2.container.querySelector('.ink-pin-text-editor')).toBeNull();
  expect(failHarness.textUpdates).toHaveLength(0);
  view2.unmount();
});

test('편집 중 textarea 내부 우클릭은 네이티브 편집 메뉴를 막지 않고, 보기 모드 우클릭은 핀 메뉴를 연다', async () => {
  const h = createEditableTextPinClient({ text: '우클릭 테스트' });
  const { container, unmount } = renderWithClient(PinView, { client: h.client, props: { pinId: 1 } });
  await flushClientState();

  // 보기 모드 본문 우클릭 -> 핀 메뉴 호출 & defaultPrevented
  const body = /** @type {HTMLElement} */ (container.querySelector('.ink-pin-text-body'));
  const viewCtx = new MouseEvent('contextmenu', { bubbles: true, cancelable: true });
  body.dispatchEvent(viewCtx);
  await flushClientState();
  expect(viewCtx.defaultPrevented).toBe(true);
  expect(h.actions).toContainEqual([1, 'menu']);

  // 편집 모드 textarea 우클릭 -> 핀 메뉴 미호출 & defaultPrevented === false
  const menuCountBefore = h.actions.filter(([, a]) => a === 'menu').length;
  /** @type {HTMLButtonElement} */ (container.querySelector('.ink-pin-edit-btn')).click();
  await flushClientState();

  const ta = /** @type {HTMLTextAreaElement} */ (container.querySelector('.ink-pin-text-editor'));
  const editCtx = new MouseEvent('contextmenu', { bubbles: true, cancelable: true });
  ta.dispatchEvent(editCtx);
  await flushClientState();
  expect(editCtx.defaultPrevented).toBe(false);
  expect(h.actions.filter(([, a]) => a === 'menu').length).toBe(menuCountBefore);
  unmount();
});

test('편집 포커스 시 ink-text-focus를 알리고, IME 조합 중 blur 후 재편집 및 Tab/Shift+Tab 들여쓰기가 정상 동작한다', async () => {
  /** @type {string[]} */
  const focusPlaces = [];
  const onTextFocus = (/** @type {Event} */ e) => {
    focusPlaces.push(String(/** @type {CustomEvent} */ (e).detail ?? ''));
  };
  window.addEventListener('ink-text-focus', onTextFocus);
  try {
    const h = createEditableTextPinClient({ text: '항목A' });
    const { container, unmount } = renderWithClient(PinView, {
      client: h.client,
      props: { pinId: 1, platform: 'macos' },
    });
    await flushClientState();

    // 1. 편집 진입 시 macOS 2벌식 IME용 ink-text-focus 이벤트 발사
    /** @type {HTMLButtonElement} */ (container.querySelector('.ink-pin-edit-btn')).click();
    await flushClientState();
    expect(focusPlaces).toContain('pin-editor');

    const ta1 = /** @type {HTMLTextAreaElement} */ (container.querySelector('.ink-pin-text-editor'));
    expect(ta1).toBeTruthy();

    // 2. Tab은 포커스 이탈 대신 2칸 공백 삽입, Shift+Tab은 앞 2칸 제거
    ta1.setSelectionRange(0, 0);
    ta1.dispatchEvent(new KeyboardEvent('keydown', { key: 'Tab', bubbles: true, cancelable: true }));
    await flushClientState();
    expect(container.querySelector('.ink-pin-text-editor')).toBeTruthy();
    expect(ta1.value).toBe('  항목A');

    ta1.setSelectionRange(2, 2);
    ta1.dispatchEvent(new KeyboardEvent('keydown', { key: 'Tab', shiftKey: true, bubbles: true, cancelable: true }));
    await flushClientState();
    expect(ta1.value).toBe('항목A');

    // 3. 한글 IME 조합 중 compositionend 없이 강제 blur 종료 -> imeGuard 고착 금지
    ta1.dispatchEvent(new Event('compositionstart', { bubbles: true }));
    ta1.value = '항목AB';
    ta1.dispatchEvent(new Event('input', { bubbles: true }));
    ta1.dispatchEvent(new FocusEvent('blur', { bubbles: false }));
    await flushClientState();
    expect(container.querySelector('.ink-pin-text-editor')).toBeNull();
    expect(h.textUpdates.at(-1)).toEqual([1, '항목AB']);

    // 4. 재편집 진입 직후 Esc로 즉시 정상 종료되어야 한다(이전 composing 고착 없음)
    /** @type {HTMLButtonElement} */ (container.querySelector('.ink-pin-edit-btn')).click();
    await flushClientState();
    expect(container.querySelector('.ink-pin-text-editor')).toBeTruthy();
    window.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true, cancelable: true }));
    await flushClientState();
    expect(container.querySelector('.ink-pin-text-editor')).toBeNull();
    unmount();
  } finally {
    window.removeEventListener('ink-text-focus', onTextFocus);
  }
});

test('편집 중 Shift+휠·창 blur 자동 저장·Undo 동기화 실패 롤백·awaitFit 진입 차단을 보장한다', async () => {
  // 1. awaitFit: true(미측정) 동안 pinEdit 이벤트는 편집 진입을 차단한다
  const unready = createEditableTextPinClient({ text: '측정 중' });
  const origInfo = unready.client.pinInfo;
  unready.client.pinInfo = async () => ({ ...(await origInfo()), awaitFit: true });
  unready.client.pinFit = () => new Promise(() => {}); // 의도적 미완료
  const viewWait = renderWithClient(PinView, { client: unready.client, props: { pinId: 1 } });
  await flushClientState();
  unready.emit({ type: 'pinEdit', id: 1 });
  await flushClientState();
  expect(viewWait.container.querySelector('.ink-pin-text-editor')).toBeNull();
  viewWait.unmount();

  // 2. 편집 중 Shift+휠 폰트 확대 + window blur 자동 저장 + Undo 실패 시 롤백
  let failNextUpdate = false;
  const h = createEditableTextPinClient({
    text: '첫 문장',
    onUpdateText: async (_id, text) => {
      if (failNextUpdate) throw new Error('disk/ipc failure');
      return { text, truncatedLines: 0, truncatedChars: false, trimmedBytes: false };
    },
  });
  h.client.pinZoom = async () => 110;

  const { container, unmount } = renderWithClient(PinView, {
    client: h.client,
    props: { pinId: 1, platform: 'macos' },
  });
  await flushClientState();

  /** @type {HTMLButtonElement} */ (container.querySelector('.ink-pin-edit-btn')).click();
  await flushClientState();
  const ta = /** @type {HTMLTextAreaElement} */ (container.querySelector('.ink-pin-text-editor'));
  ta.value = '다듬은 문장';
  ta.dispatchEvent(new Event('input', { bubbles: true }));

  // 편집 중 Shift+휠(위) -> 폰트 크기 13px -> 14px (히스토리 오염 없이 편집 완료 시 함께 반영)
  const root = /** @type {HTMLElement} */ (container.querySelector('.ink-pin-root'));
  const shiftWheel = new WheelEvent('wheel', { deltaY: -120, bubbles: true, cancelable: true });
  Object.defineProperty(shiftWheel, 'shiftKey', { value: true });
  root.dispatchEvent(shiftWheel);
  await flushClientState();
  expect(ta.style.fontSize).toBe('14px');

  // window blur(Alt+6 숨김/타 창 전환) -> 자동 커밋 및 편집 종료
  window.dispatchEvent(new Event('blur'));
  await flushClientState();
  await flushClientState();
  expect(container.querySelector('.ink-pin-text-editor')).toBeNull();
  expect(h.textUpdates.at(-1)).toEqual([1, '다듬은 문장']);
  expect(container.querySelector('.ink-pin-text-body')?.textContent).toBe('다듬은 문장');

  // Undo 시 Rust pinUpdateText가 실패하면 화면과 히스토리가 직전 상태로 롤백되어 불일치를 막는다
  failNextUpdate = true;
  window.dispatchEvent(new KeyboardEvent('keydown', { key: 'z', code: 'KeyZ', metaKey: true, bubbles: true, cancelable: true }));
  await flushClientState();
  await flushClientState();
  expect(container.querySelector('.ink-pin-text-body')?.textContent).toBe('다듬은 문장');

  // 이후 정상 상태에서는 Undo가 성공적으로 '첫 문장'으로 복원된다
  failNextUpdate = false;
  window.dispatchEvent(new KeyboardEvent('keydown', { key: 'z', code: 'KeyZ', metaKey: true, bubbles: true, cancelable: true }));
  await flushClientState();
  await flushClientState();
  expect(container.querySelector('.ink-pin-text-body')?.textContent).toBe('첫 문장');
  expect(h.textUpdates.at(-1)).toEqual([1, '첫 문장']);
  unmount();
});
