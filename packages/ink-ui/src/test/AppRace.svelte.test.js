// C2-22: App.svelte 초기 getState() 지연 응답이 subscribe로 먼저 도착한 최신 mode를 덮어쓰지 않는지 검증(L2)
import { expect, test, vi } from 'vitest';
import { render } from '@testing-library/svelte';
import { tick } from 'svelte';
import { createFakeClient } from '@screen-ink/client/fake';
import { createTauriClient } from '@screen-ink/client/tauri';
import { flushClientState } from './helpers.js';

const getCurrentWindowSpy = vi.fn(() => ({
  label: 'ink-pin-7',
  isMaximized: async () => false,
  onResized: async () => () => {},
  minimize: async () => {},
  toggleMaximize: async () => {},
  setSize: async () => {},
}));

vi.mock('@tauri-apps/api/window', async (importOriginal) => ({
  ...await importOriginal(),
  getCurrentWindow: () => getCurrentWindowSpy(),
}));

const listenSpy = vi.fn(async () => () => {});

vi.mock('@tauri-apps/api/event', () => ({
  listen: (...args) => listenSpy(...args),
}));

const prewarmBoardSpy = vi.fn(async () => {});
const releaseBoardSpy = vi.fn(() => {});
const prewarmWebglSpy = vi.fn(() => true);

vi.mock('@screen-ink/ui/ink/boardSurface.js', async (importOriginal) => {
  const actual = await importOriginal();
  return {
    .../** @type {any} */ (actual),
    prewarmBoardAssets: (...args) => prewarmBoardSpy(...args),
    releaseDecodedBoardAssets: (...args) => releaseBoardSpy(...args),
  };
});

vi.mock('@screen-ink/ui/ink/webglBg.js', async (importOriginal) => {
  const actual = await importOriginal();
  return {
    .../** @type {any} */ (actual),
    prewarmWebglBg: (...args) => prewarmWebglSpy(...args),
  };
});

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
  await vi.waitFor(
    () => {
      expect(container.querySelector('.ink-draw-overlay')).toBeTruthy();
    },
    { timeout: 15000 },
  );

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

test('주 모니터 오버레이는 5초 뒤 WebGL만 예열하고 부팅 시 칠판 대형 비트맵 유휴 디코딩을 하지 않는다', async () => {
  prewarmBoardSpy.mockClear();
  releaseBoardSpy.mockClear();
  prewarmWebglSpy.mockClear();
  vi.useFakeTimers();
  const origRic = globalThis.requestIdleCallback;
  const origCancelRic = globalThis.cancelIdleCallback;
  globalThis.requestIdleCallback = (cb) => setTimeout(() => cb({ didTimeout: false, timeRemaining: () => 50 }), 0);
  globalThis.cancelIdleCallback = (id) => clearTimeout(id);

  try {
    const client = createFakeClient();

    // 1) 작은 창 (recframe)에서는 6초가 지나도 예열 실행 0
    const recRes = render(App, {
      props: { client: /** @type {any} */ (client), view: 'recframe' },
    });
    await vi.advanceTimersByTimeAsync(6000);
    expect(prewarmBoardSpy).toHaveBeenCalledTimes(0);
    expect(prewarmWebglSpy).toHaveBeenCalledTimes(0);
    recRes.unmount();

    // 2) 보조 모니터 오버레이(monitorId = 1, primary = false): 10초가 지나도 칠판 비트맵 디코딩 0, WebGL 0
    const auxRes = render(App, {
      props: { client: /** @type {any} */ (client), view: 'overlay', monitorId: 1, primary: false },
    });
    await vi.advanceTimersByTimeAsync(11000);
    expect(prewarmBoardSpy).toHaveBeenCalledTimes(0);
    expect(prewarmWebglSpy).toHaveBeenCalledTimes(0);
    auxRes.unmount();

    // 3) 주 모니터 오버레이(monitorId = 0): 1초 시점에는 0회, 5초 유휴 뒤 WebGL만 1회 예열(칠판 비트맵 0회)
    const priRes = render(App, {
      props: { client: /** @type {any} */ (client), view: 'overlay', monitorId: 0, primary: true },
    });
    await vi.advanceTimersByTimeAsync(1000);
    expect(prewarmBoardSpy).toHaveBeenCalledTimes(0);
    expect(prewarmWebglSpy).toHaveBeenCalledTimes(0);

    await vi.advanceTimersByTimeAsync(4500);
    expect(prewarmBoardSpy).toHaveBeenCalledTimes(0);
    expect(prewarmWebglSpy).toHaveBeenCalledTimes(1);
    priRes.unmount();
  } finally {
    vi.useRealTimers();
    if (origRic) globalThis.requestIdleCallback = origRic;
    else delete /** @type {any} */ (globalThis).requestIdleCallback;
    if (origCancelRic) globalThis.cancelIdleCallback = origCancelRic;
    else delete /** @type {any} */ (globalThis).cancelIdleCallback;
  }
});

test('회귀: 주 모니터 판정은 monitorId 0이 아니라 Rust가 넘긴 ?primary=를 따른다(Windows id는 x좌표 순)', async () => {
  prewarmBoardSpy.mockClear();
  prewarmWebglSpy.mockClear();
  vi.useFakeTimers();
  const origRic = globalThis.requestIdleCallback;
  const origCancelRic = globalThis.cancelIdleCallback;
  globalThis.requestIdleCallback = (cb) => setTimeout(() => cb({ didTimeout: false, timeRemaining: () => 50 }), 0);
  globalThis.cancelIdleCallback = (id) => clearTimeout(id);
  const origUrl = window.location.href;
  try {
    const client = createFakeClient();

    // 가장 왼쪽(0번)이 보조 모니터: WebGL 예열 0
    window.history.replaceState(null, '', '/?view=overlay&monitor=0&primary=0');
    const left = render(App, { props: { client: /** @type {any} */ (client), view: 'overlay', monitorId: 0 } });
    await vi.advanceTimersByTimeAsync(5500);
    expect(prewarmWebglSpy).toHaveBeenCalledTimes(0);
    left.unmount();

    // 오른쪽(1번)이 주 모니터: 5초 뒤 WebGL 예열
    window.history.replaceState(null, '', '/?view=overlay&monitor=1&primary=1');
    const right = render(App, { props: { client: /** @type {any} */ (client), view: 'overlay', monitorId: 1 } });
    await vi.advanceTimersByTimeAsync(5500);
    expect(prewarmWebglSpy).toHaveBeenCalledTimes(1);
    right.unmount();
  } finally {
    window.history.replaceState(null, '', origUrl);
    vi.useRealTimers();
    if (origRic) globalThis.requestIdleCallback = origRic;
    else delete /** @type {any} */ (globalThis).requestIdleCallback;
    if (origCancelRic) globalThis.cancelIdleCallback = origCancelRic;
    else delete /** @type {any} */ (globalThis).cancelIdleCallback;
  }
});

test('대기 핀은 자기 창의 pin-activate로 열리고 활성화 직후 구독을 해제한다', async () => {
  /** @type {((ev: any) => void) | null} */
  let activateCb = null;
  const offActivate = vi.fn();
  listenSpy.mockImplementation(async (eventName, cb) => {
    if (eventName === 'screen-ink://pin-activate') {
      activateCb = cb;
      return offActivate;
    }
    return () => {};
  });

  let pinInfoCalls = 0;
  let pinCloseCalls = 0;
  let pinReadyData = /** @type {any} */ (null);
  const base = createFakeClient();
  const client = {
    ...base,
    async pinInfo(id) {
      pinInfoCalls += 1;
      return pinReadyData ? { ...pinReadyData, id } : null;
    },
    async pinAction(_id, action) {
      if (action === 'close') pinCloseCalls += 1;
    },
  };

  vi.stubGlobal('__TAURI_INTERNALS__', {});
  try {
    const { container, unmount } = render(App, {
      props: { client: /** @type {any} */ (client), view: 'pin', pinId: 7, standby: true },
    });
    await flushClientState();
    await new Promise((r) => setTimeout(r, 30));

    // 대기 상태에서는 pinInfo=null 이어도 창이 스스로 닫히지 않고 PinView가 마운트되지 않는다
    expect(pinCloseCalls).toBe(0);
    expect(container.querySelector('[data-pin-kind]')).toBeNull();

    // Rust가 PinStore 데이터를 채운 뒤 screen-ink://pin-activate 발송 -> 즉시 PinView 마운트
    pinReadyData = { kind: 'color', hex: '#FF9F0A', rgb: [255, 159, 10], w: 220, h: 120 };
    const callsBeforeActivate = pinInfoCalls;
    activateCb?.({ payload: 7 });
    await vi.waitFor(() => {
      expect(pinInfoCalls).toBeGreaterThan(callsBeforeActivate);
    });
    expect(pinCloseCalls).toBe(0);
    expect(offActivate).toHaveBeenCalledTimes(1);
    expect(listenSpy).toHaveBeenCalledWith('screen-ink://pin-activate', expect.any(Function), { target: 'ink-pin-7' });
    unmount();
    await tick();
    expect(offActivate).toHaveBeenCalledTimes(1);
  } finally {
    vi.unstubAllGlobals();
    listenSpy.mockImplementation(async () => () => {});
  }
}, 20000);

test('Tauri 밖에서는 섬·녹화·대기 핀을 구독하지 않고 맥 핀의 초기 platform을 유지한다', async () => {
  listenSpy.mockClear();
  const prevInternals = /** @type {any} */ (window).__TAURI_INTERNALS__;
  delete /** @type {any} */ (window).__TAURI_INTERNALS__;
  const origPlatform = navigator.platform;
  Object.defineProperty(navigator, 'platform', { value: 'MacIntel', configurable: true });
  const unhandled = [];
  const onUnhandled = (e) => unhandled.push(e.reason);
  window.addEventListener('unhandledrejection', onUnhandled);

  try {
    const client = createFakeClient({ platform: 'macos' });

    const islandRes = render(App, { props: { client: /** @type {any} */ (client), view: 'island' } });
    const recRes = render(App, { props: { client: /** @type {any} */ (client), view: 'recframe' } });
    const standbyRes = render(App, { props: { client, view: 'pin', pinId: 7, standby: true } });
    await flushClientState();
    expect(listenSpy).toHaveBeenCalledTimes(0);
    islandRes.unmount();
    recRes.unmount();
    standbyRes.unmount();

    // getState가 아직 응답하지 않은 상태에서 macOS 핀 창 첫 틱의 platform은 macos여야 한다 (Meta+Wheel 불투명도 동작)
    let resolveState;
    const delayedClient = {
      ...createFakeClient({ platform: 'macos' }),
      getState: () =>
        new Promise((res) => {
          resolveState = res;
        }),
      pinInfo: async () => ({
        id: 1,
        kind: 'color',
        hex: '#FF9F0A',
        rgb: [255, 159, 10],
        w: 220,
        h: 120,
      }),
    };
    const pinRes = render(App, {
      props: { client: /** @type {any} */ (delayedClient), view: 'pin', pinId: 1, standby: false },
    });
    await vi.waitFor(
      () => {
        expect(pinRes.container.querySelector('.ink-pin-color-card')).toBeTruthy();
      },
      { timeout: 15000 },
    );
    const card = /** @type {HTMLElement} */ (pinRes.container.querySelector('[role="region"]'));
    expect(card).toBeTruthy();
    card.dispatchEvent(new WheelEvent('wheel', { deltaY: 100, metaKey: true, bubbles: true, cancelable: true }));
    await tick();
    // macOS에서는 Meta+Wheel로 불투명도 조절이 즉시 동작한다 (windows 초기값이면 동작하지 않음)
    expect(pinRes.container.textContent).toContain('%');

    resolveState?.({
      theme: 'light',
      lang: 'ko',
      platform: 'macos',
      settings: {},
    });
    await flushClientState();
    pinRes.unmount();
    expect(unhandled).toEqual([]);
  } finally {
    window.removeEventListener('unhandledrejection', onUnhandled);
    Object.defineProperty(navigator, 'platform', { value: origPlatform, configurable: true });
    if (prevInternals !== undefined) {
      /** @type {any} */ (window).__TAURI_INTERNALS__ = prevInternals;
    }
  }
}, 20000);


test('트레이를 다른 배율의 화면에서 열면 줄어든 카드 폭을 물리 픽셀로 복구한다', async () => {
  const setSize = vi.fn(async () => {});
  const win = getCurrentWindowSpy();
  getCurrentWindowSpy.mockReturnValue({ ...win, setSize });
  vi.stubGlobal('__TAURI_INTERNALS__', {});
  vi.stubGlobal('devicePixelRatio', 1);
  vi.stubGlobal('innerWidth', 60);
  vi.spyOn(HTMLElement.prototype, 'offsetWidth', 'get').mockReturnValue(60);
  vi.spyOn(HTMLElement.prototype, 'offsetHeight', 'get').mockReturnValue(438);
  try {
    const { findByRole } = render(App, { props: { client: createFakeClient(), view: 'popover' } });
    await findByRole('menu', {}, { timeout: 15000 });
    await vi.waitFor(() => expect(setSize).toHaveBeenCalledWith(
      expect.objectContaining({ type: 'Physical', width: 236, height: 438 }),
    ));

    vi.stubGlobal('devicePixelRatio', 1.5);
    window.dispatchEvent(new Event('resize'));
    await vi.waitFor(() => expect(setSize).toHaveBeenLastCalledWith(
      expect.objectContaining({ type: 'Physical', width: 354, height: 657 }),
    ));

    // 같은 모니터에서 창이 다시 줄어든 채 포커스를 받아도 이전 요청 캐시로 건너뛰지 않는다.
    setSize.mockClear();
    window.dispatchEvent(new Event('focus'));
    await vi.waitFor(() => expect(setSize).toHaveBeenCalledWith(
      expect.objectContaining({ type: 'Physical', width: 354, height: 657 }),
    ));
  } finally {
    getCurrentWindowSpy.mockReturnValue(win);
    vi.unstubAllGlobals();
  }
}, 20000);

test.each(['island', 'capture-toast'])('%s의 첫 접촉은 호버 없이 같은 단추에서 뗄 때 한 번 실행된다', async (view) => {
  window.__TAURI_INTERNALS__ = {};
  const button = document.createElement('button');
  const click = vi.fn();
  button.addEventListener('click', click);
  const originalHit = document.elementFromPoint;
  document.elementFromPoint = (x) => x === 48 ? button : null;
  listenSpy.mockClear();
  const { unmount } = render(App, { props: { client: createFakeClient(), view } });
  try {
    await tick();
    const listener = listenSpy.mock.calls.find(([name]) => name === 'screen-ink://contact')?.[1];
    expect(listener).toBeTypeOf('function');
    const contact = (phase, x) => listener({ payload: { phase, x, y: 12 } });
    contact('down', 48);
    expect(click).toHaveBeenCalledTimes(0);
    contact('up', 48);
    contact('up', 48);
    contact('down', 48);
    contact('up', 92);
    contact('down', 48);
    contact('cancel', 48);
    contact('up', 48);
    expect(click).toHaveBeenCalledTimes(1);
  } finally {
    unmount();
    document.elementFromPoint = originalHit;
    delete window.__TAURI_INTERNALS__;
  }
});

test('설정 창은 screen-ink://settings-tab을 hub 한 경로로만 구독해 탭 전환이 1회만 일어난다', async () => {
  vi.stubGlobal('__TAURI_INTERNALS__', {});
  listenSpy.mockClear();
  const base = createFakeClient({ platform: 'windows' });
  /** @type {Record<string, (e: { payload: any }) => void>} */
  const hubListeners = {};
  /** @type {Array<{ surface?: string, key?: string }>} */
  const trackedSurfaces = [];

  const client = createTauriClient({
    view: 'settings',
    _listen: async (name, cb) => {
      hubListeners[name] = cb;
      return () => {};
    },
    _invoke: async (cmd, args) => {
      if (cmd === 'plugin:screen-ink|get_state') return base.getState();
      if (cmd === 'plugin:screen-ink|get_update_state') return null;
      if (cmd === 'plugin:screen-ink|vault_list') return base.vaultList();
      if (cmd === 'plugin:screen-ink|admin_stats_status') return { present: false };
      if (cmd === 'plugin:screen-ink|analytics_track' && args?.event === 'ui_surface_opened') {
        trackedSurfaces.push(args.payload ?? {});
        return undefined;
      }
      return undefined;
    },
    _emitTo: async () => {},
  });

  const { container, unmount } = render(App, {
    props: { client: /** @type {any} */ (client), view: 'settings', initialTab: 'capture' },
  });
  try {
    await vi.waitFor(
      () => {
        expect(container.querySelector('.ink-settings-win')).toBeTruthy();
      },
      { timeout: 15000 },
    );
    await flushClientState();

    // App.svelte가 window listen('screen-ink://settings-tab')이나 죽은 'screen-ink://first-run'을 구독하지 않아야 한다
    const directTabListeners = listenSpy.mock.calls.filter(([name]) => name === 'screen-ink://settings-tab');
    expect(directTabListeners).toHaveLength(0);
    const firstRunListeners = listenSpy.mock.calls.filter(([name]) => name === 'screen-ink://first-run');
    expect(firstRunListeners).toHaveLength(0);

    // hub 경로로 한 번 수신 시 탭 전환과 ui_surface_opened 기록이 한 번만 일어난다
    trackedSurfaces.length = 0;
    expect(typeof hubListeners['screen-ink://settings-tab']).toBe('function');
    hubListeners['screen-ink://settings-tab']({ payload: 'clipboard' });
    await flushClientState();

    expect(container.querySelector('.ink-nav[aria-current="page"]')?.textContent).toContain('클립보드');
    expect(trackedSurfaces.filter((p) => p.surface === 'settings_tab' && p.key === 'clipboard')).toHaveLength(1);
  } finally {
    unmount();
    vi.unstubAllGlobals();
    listenSpy.mockImplementation(async () => () => {});
  }
}, 20000);

test('칠판·판서 오버레이 종료 후 60초 유휴 경과 시 releaseDecodedBoardAssets를 호출하고 재진입 시 타이머를 취소한다', async () => {
  releaseBoardSpy.mockClear();
  vi.useFakeTimers();
  try {
    const client = createFakeClient();
    const { unmount } = render(App, {
      props: { client: /** @type {any} */ (client), view: 'overlay', monitorId: 0, primary: false },
    });
    await flushClientState();

    // 1) 칠판 진입 후 종료
    await client.run('board');
    await flushClientState();
    await client.drawFinish({ session: (await client.getState()).mode.session ?? 1, keep: false });
    await flushClientState();

    // 2) 30초 시점에 재진입하면 유휴 해제 타이머가 취소된다
    await vi.advanceTimersByTimeAsync(30_000);
    expect(releaseBoardSpy).toHaveBeenCalledTimes(0);

    await client.run('board');
    await flushClientState();
    await vi.advanceTimersByTimeAsync(40_000);
    expect(releaseBoardSpy).toHaveBeenCalledTimes(0);

    // 3) 다시 닫은 뒤 60초 유휴가 지나면 비트맵 해제 1회 호출
    const st = await client.getState();
    await client.drawFinish({ session: /** @type {any} */ (st.mode).session, keep: false });
    await flushClientState();
    await vi.advanceTimersByTimeAsync(59_000);
    expect(releaseBoardSpy).toHaveBeenCalledTimes(0);

    await vi.advanceTimersByTimeAsync(1500);
    await flushClientState();
    expect(releaseBoardSpy).toHaveBeenCalledTimes(1);
    unmount();
  } finally {
    vi.useRealTimers();
  }
});

test('유휴 해제 타이머가 발화한 직후 칠판 모듈을 불러오는 사이 판서가 다시 열리면 쓰고 있는 자산을 풀지 않는다', async () => {
  releaseBoardSpy.mockClear();
  vi.useFakeTimers();
  const base = createFakeClient();
  /** @type {Array<(e: any) => void>} */
  const subs = [];
  /** @type {any} */
  let lastDraw = null;
  const client = {
    ...base,
    /** @param {(e: any) => void} fn */
    subscribe(fn) {
      subs.push(fn);
      return base.subscribe((e) => {
        if (e.type === 'draw' && e.draw) lastDraw = e.draw;
        fn(e);
      });
    },
  };
  const { unmount } = render(App, {
    props: { client: /** @type {any} */ (client), view: 'overlay', monitorId: 0, primary: false },
  });
  try {
    await flushClientState();
    await client.run('board');
    await flushClientState();
    expect(lastDraw).toBeTruthy();
    await client.drawFinish({ session: lastDraw.session, keep: false });
    await flushClientState();

    // 60초가 지나 타이머 콜백이 돌고 모듈 import()가 아직 끝나지 않은 그 사이에 새 판서 세션이 열린다
    vi.advanceTimersByTime(60_000);
    const reopened = { ...lastDraw, session: lastDraw.session + 100 };
    for (const fn of subs) fn({ type: 'draw', draw: reopened });

    await vi.advanceTimersByTimeAsync(0);
    await flushClientState();
    expect(releaseBoardSpy).toHaveBeenCalledTimes(0);
  } finally {
    unmount();
    vi.useRealTimers();
  }
});

test('오버레이 렌더 예외 발생 시 svelte:boundary가 포착해 drawFinish로 세션을 정리하고 먹통 창을 막는다', async () => {
  /** @type {Array<(e: any) => void>} */
  const subs = [];
  const finishCalls = [];
  const client = {
    ...createFakeClient(),
    subscribe(fn) {
      subs.push(fn);
      return () => {};
    },
    drawFinish: async (payload) => {
      finishCalls.push(payload);
    },
  };

  const { unmount } = render(App, {
    props: { client: /** @type {any} */ (client), view: 'overlay', monitorId: 0, primary: false },
  });
  try {
    await flushClientState();
    // DrawOverlay 청크가 미리 로드되도록 정상 세션을 잠깐 열었다 닫기 전에, 손상된 monitor.bounds(null)로 렌더 예외 유발
    const badDraw = {
      session: 77,
      board: false,
      monitor: {
        id: 0,
        get bounds() {
          throw new Error('simulated overlay render crash');
        },
        scale: 1,
      },
      initialView: { s: 1, tx: 0, ty: 0 },
    };
    for (const fn of subs) {
      fn({ type: 'draw', draw: badDraw });
    }
    await vi.waitFor(
      () => {
        expect(finishCalls).toContainEqual({ session: 77, keep: false });
      },
      { timeout: 15000 },
    );
  } finally {
    unmount();
  }
}, 20000);

test('종료한 판서의 늦은 idle 응답이 다음 판서를 지우거나 종료하지 않는다', async () => {
  const base = createFakeClient();
  const idle = await base.getState();
  const late = Promise.withResolvers();
  const listeners = new Set();
  const finishes = [];
  const getState = vi.fn(() => base.getState());
  const client = {
    ...base,
    subscribe(fn) {
      listeners.add(fn);
      return () => listeners.delete(fn);
    },
    getState,
    async drawFinish({ session }) {
      finishes.push(session);
      // 종료 방송을 놓쳐 후속 상태 조회가 진행 중인 상황
      getState.mockImplementationOnce(() => late.promise);
    },
  };
  function start(session) {
    const draw = {
      session, board: true, monitor: { id: 0, bounds: { x: 0, y: 0, w: 1280, h: 720 }, scale: 1 },
      initialView: { s: 1, tx: 0, ty: 0 },
    };
    for (const fn of [...listeners]) fn({ type: 'draw', draw });
  }

  const { container, unmount } = render(App, { props: { client, view: 'overlay', monitorId: 0 } });
  try {
    await flushClientState();
    start(101);
    const overlay = () => container.querySelector('.ink-draw-overlay');
    await vi.waitFor(() => expect(overlay()).not.toBeNull(), { timeout: 15000 });
    const first = overlay();
    window.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', code: 'Escape', bubbles: true, cancelable: true }));
    await vi.waitFor(() => expect(getState.mock.results.at(-1)?.value).toBe(late.promise));
    expect(finishes).toEqual([101]);
    start(102);
    await flushClientState();
    const second = overlay();
    expect(second).not.toBeNull();
    expect(second).not.toBe(first);
    late.resolve(idle);
    await flushClientState();
    await tick();
    expect(finishes).toEqual([101]);
    expect(overlay()).toBe(second);
  } finally {
    unmount();
  }
}, 20000);

test('녹화 테두리는 첫 위치를 놓쳐도 구독이 끝난 뒤 같은 위치를 받아 표시한다', async () => {
  vi.stubGlobal('__TAURI_INTERNALS__', {});
  const registered = Promise.withResolvers();
  let receive;
  listenSpy.mockImplementation(async (event, handler) => {
    if (event === 'screen-ink://recframe') {
      await registered.promise;
      receive = handler;
    }
    return () => {};
  });
  const base = createFakeClient();
  const place = { x: 21, y: 42, width: 300, height: 150 };
  const replay = vi.fn(() => receive?.({ payload: place }));
  const client = createTauriClient({
    view: 'recframe',
    _listen: async () => () => {},
    _emitTo: async () => {},
    _invoke: async (cmd) => {
      if (cmd === 'plugin:screen-ink|get_state') return base.getState();
      if (cmd === 'plugin:screen-ink|window_content_ready') replay();
    },
  });
  const { container, unmount } = render(App, { props: { client, view: 'recframe' } });
  try {
    await flushClientState();
    receive?.({ payload: place });
    expect(replay).not.toHaveBeenCalled();
    expect(container.querySelector('.ink-rec-frame')).toBeNull();
    registered.resolve();
    await flushClientState();
    expect(replay).toHaveBeenCalledTimes(1);
    await vi.waitFor(() => {
      expect(container.querySelector('.ink-rec-frame .ink-sel-frame')?.style.transform).toBe('translate3d(21px, 42px, 0)');
    }, { timeout: 15000 });
  } finally {
    unmount();
    vi.unstubAllGlobals();
    listenSpy.mockImplementation(async () => () => {});
  }
}, 20000);
