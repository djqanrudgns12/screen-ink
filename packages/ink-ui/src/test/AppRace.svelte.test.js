// C2-22: App.svelte 초기 getState() 지연 응답이 subscribe로 먼저 도착한 최신 mode를 덮어쓰지 않는지 검증(L2)
import { expect, test, vi } from 'vitest';
import { render } from '@testing-library/svelte';
import { tick } from 'svelte';
import { createFakeClient } from '@screen-ink/client/fake';
import { flushClientState } from './helpers.js';

const getCurrentWindowSpy = vi.fn(() => ({
  isMaximized: async () => false,
  onResized: async () => () => {},
  minimize: async () => {},
  toggleMaximize: async () => {},
  setSize: async () => {},
}));

vi.mock('@tauri-apps/api/window', () => ({
  getCurrentWindow: () => getCurrentWindowSpy(),
  LogicalSize: class LogicalSize {
    constructor(w, h) {
      this.w = w;
      this.h = h;
    }
  },
}));

vi.mock('@tauri-apps/api/event', () => ({
  listen: async () => () => {},
}));

import App from '../../../../apps/screen-ink/src/App.svelte';

test('C2-22: 느린 초기 getState() 응답이 먼저 도착한 subscribe draw 모드를 idle로 덮어쓰지 않는다', async () => {
  /** @type {((v: any) => void) | null} */
  let firstResolve = null;
  /** @type {Array<(e: any) => void>} */
  const subs = [];

  const client = {
    getState: () => {
      if (!firstResolve) {
        return new Promise((res) => {
          firstResolve = res;
        });
      }
      return Promise.resolve({
        theme: 'light',
        lang: 'ko',
        mode: { mode: 'draw', session: 42 },
        settings: {},
      });
    },
    subscribe(fn) {
      subs.push(fn);
      return () => {};
    },
    run: async () => {},
    uiLog: async () => {},
    overlayReady: async () => {},
    captureInput: async () => {},
    drawFrame: async () => null,
    drawReady: async () => {},
    drawFinish: async () => {},
    drawRestore: async () => ({ status: 'none' }),
    drawIsland: async () => {},
    drawPenMetrics: async () => {},
    analyticsTrack: async () => {},
    updateSetting: async () => ({ ok: true }),
    reportCaptureToastBounds: async () => {},
  };

  const { container } = render(App, {
    props: { client: /** @type {any} */ (client), view: 'overlay', monitorId: 0 },
  });
  await tick();

  // 1) subscribe로 먼저 draw 세션이 도착
  for (const fn of subs) {
    fn({
      type: 'draw',
      draw: {
        session: 42,
        board: false,
        monitor: { id: 0, bounds: { x: 0, y: 0, w: 1280, h: 720 }, scale: 1 },
        initialView: { s: 1, tx: 0, ty: 0 },
      },
    });
  }
  await vi.waitFor(() => {
    expect(container.querySelector('.ink-draw-overlay')).toBeTruthy();
  });

  // 2) 뒤늦게 초기 getState({ mode: { mode: 'idle' } })가 도착해도 draw 모드가 유지되어야 한다
  firstResolve?.({
    theme: 'light',
    lang: 'ko',
    mode: { mode: 'idle' },
    settings: {},
  });
  await flushClientState();
  await new Promise((r) => setTimeout(r, 20));
  await tick();
  expect(container.querySelector('.ink-draw-overlay')).toBeTruthy();
}, 20000); // CI 러너에서 App·설정 화면 동적 로드가 5초 기본 제한을 넘는다(단언은 그대로)

test('Phase 0 추가: Tauri 밖(window.__TAURI_INTERNALS__ 없음)에서 view=settings 마운트 시 getCurrentWindow()를 부르지 않는다', async () => {
  getCurrentWindowSpy.mockClear();
  const prevInternals = /** @type {any} */ (window).__TAURI_INTERNALS__;
  delete /** @type {any} */ (window).__TAURI_INTERNALS__;
  try {
    const client = createFakeClient();
    const { container } = render(App, {
      props: { client: /** @type {any} */ (client), view: 'settings' },
    });
    await flushClientState();
    await vi.waitFor(
      () => {
        expect(container.querySelector('.ink-settings-win')).toBeTruthy();
      },
      { timeout: 15000 },
    );
    expect(getCurrentWindowSpy).toHaveBeenCalledTimes(0);
  } finally {
    if (prevInternals !== undefined) {
      /** @type {any} */ (window).__TAURI_INTERNALS__ = prevInternals;
    }
  }
}, 20000); // CI 러너에서 App·설정 화면 동적 로드가 5초 기본 제한을 넘는다(단언은 그대로)
