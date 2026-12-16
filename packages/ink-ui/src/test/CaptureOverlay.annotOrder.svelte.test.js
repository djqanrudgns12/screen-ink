// 주석 개수 알림은 앞선 알림의 응답을 기다리지 않고 부른 순서대로 바로 나가야 한다.
// 기다리게 되면 뒤따르는 결과 명령(고정·복사·저장)이 먼저 Rust에 닿아 모자이크가 빠진 원본이 나갈 수 있다.
import { expect, test, vi } from 'vitest';
import { render } from '@testing-library/svelte';
import { tick } from 'svelte';
import CaptureOverlay from '../lib/screens/CaptureOverlay.svelte';
import { flushClientState } from './helpers.js';

test('앞선 주석 알림이 응답 전이어도 다음 주석 알림을 바로 보낸다', async () => {
  /** @type {Array<(e: any) => void>} */
  const subs = [];
  /** @type {number[]} */
  const annotCounts = [];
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
    // 응답이 오지 않는(느린) IPC를 흉내 낸다
    captureAnnotations: vi.fn((_session, _monitorId, count) => {
      annotCounts.push(count);
      return new Promise(() => {});
    }),
    captureInput: async () => {},
    run: async () => {},
    uiLog: async () => {},
    analyticsTrack: async () => {},
    updateSetting: async () => ({ ok: true }),
    reportCaptureToastBounds: async () => {},
  };

  const origGetContext = HTMLCanvasElement.prototype.getContext;
  const ctxSpy = vi.spyOn(HTMLCanvasElement.prototype, 'getContext').mockImplementation(function (type, opts) {
    if (type !== '2d') return origGetContext.call(this, type, opts);
    const noop = () => {};
    return /** @type {any} */ (new Proxy({ canvas: this }, {
      get(target, key) {
        if (key in target) return target[/** @type {any} */ (key)];
        if (key === 'measureText') return () => ({ width: 10 });
        if (key === 'getImageData') return (_x, _y, w, h) => ({ data: new Uint8ClampedArray(Math.max(1, w * h * 4)), width: w, height: h });
        return noop;
      },
      set(target, key, value) {
        target[/** @type {any} */ (key)] = value;
        return true;
      },
    }));
  });

  try {
    render(CaptureOverlay, { props: { client: /** @type {any} */ (client), monitorId: 0 } });
    await flushClientState();

    const mon = { id: 0, bounds: { x: 0, y: 0, w: 1280, h: 720 }, scale: 1 };
    const stroke = (/** @type {string} */ id, /** @type {number} */ o) => ({
      id,
      kind: 'stroke',
      tool: 'pen',
      color: 'R',
      width: 4,
      opacity: 1,
      dashed: false,
      points: [
        { x: 10 + o, y: 10, p: 0.5, t: 0 },
        { x: 40 + o, y: 40, p: 0.5, t: 10 },
      ],
    });
    const doc = (/** @type {any[]} */ items) => ({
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
      pages: [{ id: 'p1', background: 'frame', items }],
      activePage: 0,
      view: { s: 1, tx: 0, ty: 0 },
    });
    const overlay = (/** @type {any[]} */ items) => ({
      type: 'overlay',
      overlay: {
        session: 1,
        kind: 'region',
        monitors: [mon],
        highlight: { x: 10, y: 10, w: 200, h: 120 },
        restoredAnnotations: [{ monitorId: 0, anchor: { x: 10, y: 10 }, document: doc(items) }],
      },
    });

    const emit = (/** @type {any} */ e) => subs.forEach((fn) => fn(e));
    const view = (/** @type {number} */ viewSeq, /** @type {string} */ phase) => ({
      type: 'capture',
      view: { session: 1, seq: 0, viewSeq, phase, rect: { x: 10, y: 10, w: 200, h: 120 }, path: [], guides: [] },
    });

    // 1) 주석이 되살아난 범위를 우클릭으로 버린다 → "0개" 알림(응답이 오지 않음)
    emit(overlay([stroke('s1', 0)]));
    emit(view(1, 'confirmed'));
    await tick();
    emit(view(2, 'hover'));
    await tick();
    expect(annotCounts).toEqual([0]);

    // 2) 첫 알림이 응답 전인데 다시 주석이 생기고 버려진다 → 두 번째 알림도 곧바로 나가야 한다
    emit(overlay([stroke('s1', 0), stroke('s2', 30)]));
    emit(view(3, 'confirmed'));
    await tick();
    emit(view(4, 'hover'));
    await tick();
    await tick();
    expect(annotCounts).toEqual([0, 0]);
  } finally {
    ctxSpy.mockRestore();
  }
});
