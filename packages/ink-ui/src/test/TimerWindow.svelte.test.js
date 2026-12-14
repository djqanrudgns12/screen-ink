// TimerWindow.svelte 런타임 시험(L2):
// C2-19: 창 최소화 등으로 requestAnimationFrame이 중단되어도 runAudioTick에서 카운트다운 완료·종료음이 발화되고
// 완료 직후 리셋 시 유령 종료음이 재생되지 않음을 검증
import { afterEach, expect, test, vi } from 'vitest';
import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { createFakeClient } from '@screen-ink/client/fake';
import { createTauriClient } from '@screen-ink/client/tauri';
import { mockIPC, mockWindows } from '@tauri-apps/api/mocks';
import TimerWindow from '../lib/screens/TimerWindow.svelte';
import { flushClientState, renderWithClient, setupFakeTimers } from './helpers.js';

/** @type {ReturnType<typeof setupFakeTimers> | null} */
let timers = null;
const origRaf = globalThis.requestAnimationFrame;
const origCancelRaf = globalThis.cancelAnimationFrame;
const origAudioCtx = globalThis.window?.AudioContext;
const origFetch = globalThis.fetch;

afterEach(() => {
  timers?.restore();
  timers = null;
  globalThis.requestAnimationFrame = origRaf;
  globalThis.cancelAnimationFrame = origCancelRaf;
  if (globalThis.window) {
    globalThis.window.AudioContext = origAudioCtx;
  }
  globalThis.fetch = origFetch;
});

function installTimerAudioEnv() {
  /** @type {number} */
  let startCount = 0;

  class MockAudioContext {
    constructor() {
      this.state = 'running';
      this.currentTime = 1.0;
      this.destination = {};
    }
    async resume() { this.state = 'running'; }
    async close() { this.state = 'closed'; }
    async decodeAudioData() { return { duration: 1.0 }; }
    createGain() {
      return {
        gain: { value: 1, setTargetAtTime() {} },
        connect() {},
        disconnect() {},
      };
    }
    createBufferSource() {
      return {
        buffer: null,
        onended: null,
        connect() {},
        stop() {},
        disconnect() {},
        start() {
          startCount += 1;
        },
      };
    }
  }

  globalThis.window.AudioContext = /** @type {any} */ (MockAudioContext);
  globalThis.fetch = /** @type {any} */ (async () => ({
    ok: true,
    arrayBuffer: async () => new ArrayBuffer(8),
  }));
  // 창 최소화 상태 모의: rAF 콜백이 전혀 호출되지 않도록 고정
  globalThis.requestAnimationFrame = () => 1;
  globalThis.cancelAnimationFrame = () => {};

  return {
    getStartCount: () => startCount,
  };
}

function createTimerClient(claimImpl) {
  const state = {
    platform: 'macos',
    settingsRevision: 1,
    readonly: false,
    settings: {
      'timer.defaultFace': 'aperture',
      'timer.defaultDurationSec': 5,
      'timer.tickEnabled': false,
      'timer.warningEnabled': false,
      'timer.endEnabled': true,
      'timer.volume': 80,
      'timer.muted': false,
    },
  };
  const base = createFakeClient({ state });
  const timerClaimAudio = vi.fn(claimImpl);
  return {
    client: {
      ...base,
      async getState() {
        return state;
      },
      timerClaimAudio,
      async timerSetActive() {},
    },
    timerClaimAudio,
  };
}

test.each(['성공', '등록 실패', '창 닫힘'])('타이머는 닫기 구독이 준비된 열린 창만 준비 완료로 알린다 (%s)', async (result) => {
  vi.stubGlobal('__TAURI_INTERNALS__', {});
  vi.stubGlobal('__TAURI_EVENT_PLUGIN_INTERNALS__', {});
  const closeListen = Promise.withResolvers();
  const nativeListeners = [];
  mockWindows('ink-timer-1');
  mockIPC((_cmd, args) => {
    nativeListeners.push(args.event);
    return args.handler;
  });
  const timerReady = vi.fn();
  const base = createFakeClient();
  const client = createTauriClient({
    view: 'timer',
    _listen: async (name) => {
      if (name === 'screen-ink://timer-close-all') await closeListen.promise;
      return () => {};
    },
    _invoke: async (cmd) => {
      if (cmd.endsWith('|timer_ready')) return timerReady();
      if (cmd.endsWith('|get_state')) return base.getState();
    },
  });
  const mounted = renderWithClient(TimerWindow, { client, props: { timerId: 1 } });
  try {
    await vi.waitFor(() => expect(nativeListeners).toContain('tauri://move'));
    expect(timerReady).toHaveBeenCalledTimes(0);
    if (result === '창 닫힘') mounted.unmount();
    if (result === '등록 실패') closeListen.reject(new Error('등록 실패'));
    else closeListen.resolve();
    await flushClientState();
    await new Promise((resolve) => setTimeout(resolve, 0));
    expect(timerReady).toHaveBeenCalledTimes(result === '성공' ? 1 : 0);
  } finally {
    closeListen.resolve();
    mounted.unmount();
    vi.unstubAllGlobals();
  }
});

test('TimerWindow는 rAF가 중단(최소화)되어도 5초 카운트다운 완료 시 종료음 1회와 00:00 상태를 반영한다', async () => {
  timers = setupFakeTimers();
  const audioEnv = installTimerAudioEnv();
  const { client, timerClaimAudio } = createTimerClient(async () => ({ allowed: true }));

  const { container } = renderWithClient(TimerWindow, {
    client,
    props: { timerId: 1 },
  });
  await flushClientState();

  window.dispatchEvent(new KeyboardEvent('keydown', { code: 'Space' }));
  await flushClientState();

  await timers.advance(5200);
  await flushClientState();

  expect(timerClaimAudio.mock.calls.filter(([kind]) => kind === 'end')).toHaveLength(1);
  expect(audioEnv.getStartCount()).toBe(1);
  expect(container.textContent).toContain('00:00');

  // 추가 시간 경과에도 이중 발화 없음
  await timers.advance(1000);
  await flushClientState();
  expect(timerClaimAudio.mock.calls.filter(([kind]) => kind === 'end')).toHaveLength(1);
  expect(audioEnv.getStartCount()).toBe(1);
});

test('TimerWindow 완료 직후 timerClaimAudio 응답 전에 리셋하면 뒤늦은 종료음이 울리지 않는다', async () => {
  timers = setupFakeTimers();
  const audioEnv = installTimerAudioEnv();
  /** @type {(v: { allowed: boolean }) => void} */
  let resolveEndClaim = () => {};
  const { client, timerClaimAudio } = createTimerClient(
    (kind) => {
      if (kind !== 'end') return Promise.resolve({ allowed: true });
      return new Promise((resolve) => {
        resolveEndClaim = resolve;
      });
    },
  );

  const { container } = renderWithClient(TimerWindow, {
    client,
    props: { timerId: 2 },
  });
  await flushClientState();

  window.dispatchEvent(new KeyboardEvent('keydown', { code: 'Space' }));
  await flushClientState();

  await timers.advance(5200);
  await flushClientState();
  expect(timerClaimAudio.mock.calls.filter(([kind]) => kind === 'end')).toHaveLength(1);

  const resetBtn = container.querySelector('button.btn-secondary');
  expect(resetBtn).not.toBeNull();
  /** @type {HTMLButtonElement} */ (resetBtn).click();
  await flushClientState();

  resolveEndClaim({ allowed: true });
  await flushClientState();

  expect(audioEnv.getStartCount()).toBe(0);
});

test('TimerWindow는 prefers-reduced-motion: reduce에서도 플립 애니메이션과 CSS 예외를 유지한다', async () => {
  timers = setupFakeTimers();
  const origMatchMedia = window.matchMedia;
  window.matchMedia = vi.fn().mockImplementation((query) => ({
    matches: String(query).includes('prefers-reduced-motion'),
    media: query,
    onchange: null,
    addEventListener: vi.fn(),
    removeEventListener: vi.fn(),
    addListener: vi.fn(),
    removeListener: vi.fn(),
    dispatchEvent: vi.fn(),
  }));

  try {
    const base = createFakeClient();
    const state = await base.getState();
    state.settings['timer.defaultFace'] = 'flip';
    state.settings['timer.defaultDurationSec'] = 65;
    const client = {
      ...base,
      async getState() {
        return state;
      },
      async timerSetActive() {},
    };

    const { container } = renderWithClient(TimerWindow, { client, props: { timerId: 11 } });
    await flushClientState();

    // 스플릿 플립 1분 추가(+1분) 시 즉시 전환(immediate)이 아닌 실제 플립 애니메이션 슬롯 활성 확인
    const plusBtn = Array.from(container.querySelectorAll('button.nudge-btn')).find((b) =>
      b.textContent?.includes('+1'),
    );
    expect(plusBtn).toBeTruthy();
    /** @type {HTMLButtonElement} */ (plusBtn).click();
    await flushClientState();
    const flippingSlots = container.querySelectorAll('.flap-card[data-flipping="true"]');
    expect(flippingSlots.length).toBeGreaterThan(0);

    // tokens.css가 타이머 창과 .timer-shell을 reduced-motion에서 제외하는지 정적 확인
    const tokensCss = readFileSync(resolve(import.meta.dirname, '../lib/tokens.css'), 'utf8');
    expect(tokensCss).toContain("html:not([data-view='timer'])");
    expect(tokensCss).toContain(':not(.timer-shell)');
  } finally {
    window.matchMedia = origMatchMedia;
  }
});

test('TimerWindow 직접 시간 입력(02:30 적용·적용 후 시작·Space 가드·Esc 취소)을 검증한다', async () => {
  timers = setupFakeTimers();
  installTimerAudioEnv();
  const { client } = createTimerClient(async () => ({ allowed: true }));

  const { container } = renderWithClient(TimerWindow, { client, props: { timerId: 12 } });
  await flushClientState();

  // 실행 중일 때 팝오버를 열어도 자동 일시정지되지 않는다
  window.dispatchEvent(new KeyboardEvent('keydown', { code: 'Space' }));
  await vi.waitFor(() => {
    expect(container.querySelector('.btn-primary')?.getAttribute('data-running')).toBe('true');
  });

  const editBtn = /** @type {HTMLButtonElement | null} */ (container.querySelector('[data-edit-time-btn="true"]'));
  expect(editBtn).not.toBeNull();
  editBtn?.click();
  await flushClientState();

  const popover = /** @type {HTMLElement | null} */ (container.querySelector('[data-time-input-popover="true"]'));
  expect(popover).not.toBeNull();
  expect(container.querySelector('.btn-primary')?.getAttribute('data-running')).toBe('true');

  const numInputs = /** @type {NodeListOf<HTMLInputElement>} */ (popover?.querySelectorAll('input.td-num-input'));
  expect(numInputs.length).toBe(2);

  // 입력란 안에서는 Space 키가 타이머 일시정지를 일으키지 않는다
  numInputs[0].dispatchEvent(new KeyboardEvent('keydown', { code: 'Space', bubbles: true }));
  await flushClientState();
  expect(container.querySelector('.btn-primary')?.getAttribute('data-running')).toBe('true');

  numInputs[0].value = '2';
  numInputs[0].dispatchEvent(new Event('input', { bubbles: true }));
  numInputs[1].value = '30';
  numInputs[1].dispatchEvent(new Event('input', { bubbles: true }));
  await flushClientState();

  // [적용 후 시작]으로 02:30 즉시 반영 및 실행
  const applyStartBtn = /** @type {HTMLButtonElement | null} */ (container.querySelector('[data-time-apply-start="true"]'));
  applyStartBtn?.click();
  await flushClientState();

  expect(container.querySelector('[data-time-input-popover="true"]')).toBeNull();
  expect(container.textContent).toContain('02:30');
  expect(container.querySelector('.btn-primary')?.getAttribute('data-running')).toBe('true');

  // Esc로 취소 시 기존 진행 유지
  /** @type {HTMLButtonElement | null} */ (container.querySelector('[data-edit-time-btn="true"]'))?.click();
  await flushClientState();
  expect(container.querySelector('[data-time-input-popover="true"]')).not.toBeNull();
  window.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape' }));
  await flushClientState();
  expect(container.querySelector('[data-time-input-popover="true"]')).toBeNull();
});

test('TimerWindow 최대화·더블클릭·드래그·8방향 리사이즈·전체화면이 네이티브 setFullscreen 없이 동작한다', async () => {
  const base = createFakeClient();
  const modeSpy = vi.spyOn(base, 'timerSetWindowMode');
  const dragSpy = vi.spyOn(base, 'timerDragStart');
  const resizeSpy = vi.spyOn(base, 'timerResizeStart');
  const client = { ...base, async timerSetActive() {} };

  const { container } = renderWithClient(TimerWindow, { client, props: { timerId: 13 } });
  await flushClientState();

  // 1) 최대화 버튼 클릭 -> timerSetWindowMode('maximized') 호출, 확장 상태에서 리사이즈 핸들 제거
  const maxBtn = /** @type {HTMLButtonElement | null} */ (container.querySelector('[data-maximize-btn="true"]'));
  expect(maxBtn).not.toBeNull();
  maxBtn?.click();
  await flushClientState();
  expect(modeSpy).toHaveBeenCalledWith('maximized', expect.anything());
  expect(container.querySelector('.timer-shell')?.getAttribute('data-expanded')).toBe('true');
  expect(container.querySelectorAll('.rh').length).toBe(0);

  // 2) 상단 헤더 더블클릭 -> 일반 모드로 복원 및 핸들 복구
  const topbar = /** @type {HTMLElement | null} */ (container.querySelector('.ts-topbar'));
  topbar?.dispatchEvent(new MouseEvent('dblclick', { bubbles: true }));
  await flushClientState();
  expect(modeSpy).toHaveBeenLastCalledWith('normal', expect.anything());
  expect(container.querySelectorAll('.rh').length).toBe(8);

  // 3) 헤더 4px 이상 드래그 -> Rust timerDragStart 호출
  topbar?.dispatchEvent(new PointerEvent('pointerdown', { button: 0, clientX: 50, clientY: 16, detail: 1, pointerId: 21, bubbles: true }));
  window.dispatchEvent(new PointerEvent('pointermove', { clientX: 64, clientY: 20, buttons: 1, pointerType: 'mouse', pointerId: 21, bubbles: true }));
  await flushClientState();
  expect(dragSpy).toHaveBeenCalledTimes(1);
  window.dispatchEvent(new PointerEvent('pointerup', { button: 0, pointerId: 21, bubbles: true }));
  await flushClientState();

  // 4) 북쪽 변 핸들(2px 문턱) 드래그 -> timerResizeStart('n') 호출
  const northHandle = /** @type {HTMLElement | null} */ (container.querySelector('.rh.h-n'));
  northHandle?.dispatchEvent(new PointerEvent('pointerdown', { button: 0, clientX: 100, clientY: 2, pointerId: 22, bubbles: true }));
  northHandle?.dispatchEvent(new PointerEvent('pointermove', { clientX: 100, clientY: 6, buttons: 1, pointerType: 'mouse', pointerId: 22, bubbles: true }));
  await flushClientState();
  expect(resizeSpy).toHaveBeenCalledWith('n');

  // 5) 우하단 모서리 더블탭 -> timerSetWindowMode('fullscreen') 호출 + Esc로 복원
  const seCorner = /** @type {HTMLElement | null} */ (container.querySelector('.rh.h-se'));
  seCorner?.dispatchEvent(new PointerEvent('pointerdown', { button: 0, clientX: 550, clientY: 370, pointerId: 23, bubbles: true }));
  seCorner?.dispatchEvent(new PointerEvent('pointerdown', { button: 0, clientX: 550, clientY: 370, pointerId: 23, bubbles: true }));
  await flushClientState();
  expect(modeSpy).toHaveBeenLastCalledWith('fullscreen', expect.anything());

  window.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape' }));
  await flushClientState();
  expect(modeSpy).toHaveBeenLastCalledWith('normal', expect.anything());
});

test('TimerWindow 위젯 복원은 targetBounds 없이 호출해 Rust saved_normal_frame 물리 좌표를 사용한다', async () => {
  const base = createFakeClient();
  const modeSpy = vi.spyOn(base, 'timerSetWindowMode');
  const client = { ...base, async timerSetActive() {} };

  const { container } = renderWithClient(TimerWindow, { client, props: { timerId: 14 } });
  await flushClientState();

  const widgetBtn = /** @type {HTMLButtonElement | null} */ (
    container.querySelector('.ts-win-tools button[title*="위젯"], .ts-win-tools button[aria-label*="위젯"]')
  );
  expect(widgetBtn).not.toBeNull();
  widgetBtn?.click();
  await flushClientState();
  expect(modeSpy).toHaveBeenLastCalledWith('widget', {
    targetBounds: { x: null, y: null, width: 320, height: 220 },
    alwaysOnTop: true,
  });

  const restoreBtn = /** @type {HTMLButtonElement | null} */ (
    container.querySelector('.ts-win-tools button[title*="일반"], .ts-win-tools button[aria-label*="일반"]')
  );
  expect(restoreBtn).not.toBeNull();
  restoreBtn?.click();
  await flushClientState();
  expect(modeSpy).toHaveBeenLastCalledWith('normal', { alwaysOnTop: false });
});

test('TimerWindow 드래그는 blur에 끊기지 않고 Rust 종료 신호 및 buttons===0 안전망으로 끝난다', async () => {
  const base = createFakeClient();
  const dragStartSpy = vi.spyOn(base, 'timerDragStart');
  const dragEndSpy = vi.spyOn(base, 'timerDragEnd');
  /** @type {Array<(ev: any) => void>} */
  const listeners = [];
  const client = {
    ...base,
    subscribe(fn) {
      listeners.push(fn);
      const unsub = base.subscribe(fn);
      return () => {
        const i = listeners.indexOf(fn);
        if (i >= 0) listeners.splice(i, 1);
        unsub();
      };
    },
    async timerSetActive() {},
  };

  const { container } = renderWithClient(TimerWindow, { client, props: { timerId: 15 } });
  await flushClientState();
  const topbar = /** @type {HTMLElement | null} */ (container.querySelector('.ts-topbar'));
  expect(topbar).not.toBeNull();

  // 1) 드래그 중 window blur가 와도 timerDragEnd를 조기 호출하지 않는다
  topbar?.dispatchEvent(new PointerEvent('pointerdown', { button: 0, clientX: 50, clientY: 14, detail: 1, pointerId: 31, bubbles: true }));
  window.dispatchEvent(new PointerEvent('pointermove', { clientX: 70, clientY: 20, buttons: 1, pointerType: 'mouse', pointerId: 31, bubbles: true }));
  await flushClientState();
  expect(dragStartSpy).toHaveBeenCalledTimes(1);

  window.dispatchEvent(new Event('blur'));
  await flushClientState();
  expect(dragEndSpy).toHaveBeenCalledTimes(0);

  // 2) Rust timerDragEnd 신호가 오면 이후 pointerup에서 timerDragEnd를 중복 호출하지 않는다
  for (const fn of listeners) {
    fn({ type: 'timerDragEnd', bounds: { x: -1200, y: 120, width: 560, height: 380 } });
  }
  await flushClientState();
  window.dispatchEvent(new PointerEvent('pointerup', { button: 0, pointerId: 31, bubbles: true }));
  await flushClientState();
  expect(dragEndSpy).toHaveBeenCalledTimes(0);

  // 3) 드래그 중 buttons === 0 pointermove 안전망이 timerDragEnd를 1회 호출한다
  topbar?.dispatchEvent(new PointerEvent('pointerdown', { button: 0, clientX: 50, clientY: 14, detail: 1, pointerId: 32, bubbles: true }));
  window.dispatchEvent(new PointerEvent('pointermove', { clientX: 70, clientY: 20, buttons: 1, pointerType: 'mouse', pointerId: 32, bubbles: true }));
  await flushClientState();
  expect(dragStartSpy).toHaveBeenCalledTimes(2);
  window.dispatchEvent(new PointerEvent('pointermove', { clientX: 75, clientY: 22, buttons: 0, pointerType: 'mouse', pointerId: 32, bubbles: true }));
  await flushClientState();
  expect(dragEndSpy).toHaveBeenCalledTimes(1);
});

test('TimerWindow 리사이즈는 pointerup · pointercancel · buttons===0 안전망으로 timerResizeEnd를 호출하고 active를 해제한다', async () => {
  const base = createFakeClient();
  const resizeStartSpy = vi.spyOn(base, 'timerResizeStart');
  const resizeEndSpy = vi.spyOn(base, 'timerResizeEnd');
  const client = { ...base, async timerSetActive() {} };

  const { container } = renderWithClient(TimerWindow, { client, props: { timerId: 16 } });
  await flushClientState();

  // 1) 북쪽 변 리사이즈 시작 후 window pointerup
  const north = /** @type {HTMLElement | null} */ (container.querySelector('.rh.h-n'));
  north?.dispatchEvent(new PointerEvent('pointerdown', { button: 0, clientX: 120, clientY: 2, pointerId: 41, bubbles: true }));
  north?.dispatchEvent(new PointerEvent('pointermove', { clientX: 120, clientY: 7, buttons: 1, pointerType: 'mouse', pointerId: 41, bubbles: true }));
  await flushClientState();
  expect(resizeStartSpy).toHaveBeenLastCalledWith('n');
  expect(north?.classList.contains('active')).toBe(true);

  window.dispatchEvent(new PointerEvent('pointerup', { button: 0, pointerId: 41, bubbles: true }));
  await flushClientState();
  expect(resizeEndSpy).toHaveBeenCalledTimes(1);
  expect(north?.classList.contains('active')).toBe(false);

  // 2) 남동쪽 모서리 리사이즈 시작 후 pointercancel
  const se = /** @type {HTMLElement | null} */ (container.querySelector('.rh.h-se'));
  se?.dispatchEvent(new PointerEvent('pointerdown', { button: 0, clientX: 550, clientY: 370, pointerId: 42, bubbles: true }));
  se?.dispatchEvent(new PointerEvent('pointermove', { clientX: 560, clientY: 380, buttons: 1, pointerType: 'mouse', pointerId: 42, bubbles: true }));
  await flushClientState();
  expect(resizeStartSpy).toHaveBeenLastCalledWith('se');
  expect(se?.classList.contains('active')).toBe(true);

  window.dispatchEvent(new PointerEvent('pointercancel', { pointerId: 42, bubbles: true }));
  await flushClientState();
  expect(resizeEndSpy).toHaveBeenCalledTimes(2);
  expect(se?.classList.contains('active')).toBe(false);

  // 3) 동쪽 변 리사이즈 시작 후 buttons===0 pointermove
  const east = /** @type {HTMLElement | null} */ (container.querySelector('.rh.h-e'));
  east?.dispatchEvent(new PointerEvent('pointerdown', { button: 0, clientX: 556, clientY: 160, pointerId: 43, bubbles: true }));
  east?.dispatchEvent(new PointerEvent('pointermove', { clientX: 564, clientY: 160, buttons: 1, pointerType: 'mouse', pointerId: 43, bubbles: true }));
  await flushClientState();
  expect(resizeStartSpy).toHaveBeenLastCalledWith('e');
  expect(east?.classList.contains('active')).toBe(true);

  window.dispatchEvent(new PointerEvent('pointermove', { clientX: 566, clientY: 160, buttons: 0, pointerType: 'mouse', pointerId: 43, bubbles: true }));
  await flushClientState();
  expect(resizeEndSpy).toHaveBeenCalledTimes(3);
  expect(east?.classList.contains('active')).toBe(false);
});

test('TimeDirectInputPopover 숫자 입력 onfocus 시 ink-text-focus 이벤트를 발행한다', async () => {
  const { client } = createTimerClient(async () => ({ allowed: true }));
  /** @type {string[]} */
  const focusPlaces = [];
  const onFocusEv = (/** @type {Event} */ e) => {
    focusPlaces.push(String(/** @type {CustomEvent} */ (e).detail ?? ''));
  };
  window.addEventListener('ink-text-focus', onFocusEv);

  try {
    const { container } = renderWithClient(TimerWindow, { client, props: { timerId: 17 } });
    await flushClientState();

    const editBtn = /** @type {HTMLButtonElement | null} */ (container.querySelector('[data-edit-time-btn="true"]'));
    editBtn?.click();
    await flushClientState();

    const inputs = /** @type {NodeListOf<HTMLInputElement>} */ (
      container.querySelectorAll('[data-time-input-popover="true"] input.td-num-input')
    );
    expect(inputs.length).toBe(2);

    inputs[0].dispatchEvent(new FocusEvent('focus', { bubbles: false }));
    inputs[1].dispatchEvent(new FocusEvent('focus', { bubbles: false }));
    expect(focusPlaces).toContain('timer-time-min');
    expect(focusPlaces).toContain('timer-time-sec');
  } finally {
    window.removeEventListener('ink-text-focus', onFocusEv);
  }
});

test('TimerWindow는 @tauri-apps 직접 import 없이 client.observeWindowBounds만으로 창 제어와 좌표를 구독한다', async () => {
  const source = readFileSync(resolve(import.meta.dirname, '../lib/screens/TimerWindow.svelte'), 'utf8');
  expect(source).not.toContain('@tauri-apps/');

  const base = createFakeClient();
  let movedHandler = null;
  let minimized = 0;
  let closed = 0;
  let disposed = 0;
  let currentX = 180;
  const observeWindowBounds = vi.fn(async (handlers) => {
    movedHandler = handlers?.onMoved ?? null;
    return {
      label: 'ink-timer-1',
      async readBounds() {
        return { x: currentX, y: 90, width: 560, height: 380, physX: currentX, physY: 90 };
      },
      async minimize() {
        minimized += 1;
      },
      async close() {
        closed += 1;
      },
      dispose() {
        disposed += 1;
      },
    };
  });
  const client = {
    ...base,
    observeWindowBounds,
    async timerSetActive() {},
  };

  const mounted = renderWithClient(TimerWindow, { client, props: { timerId: 18 } });
  await flushClientState();
  expect(observeWindowBounds).toHaveBeenCalledTimes(1);

  currentX = 260;
  movedHandler?.();
  await flushClientState();

  const minBtn = /** @type {HTMLButtonElement | null} */ (
    mounted.container.querySelector('.ts-win-tools button[aria-label*="최소화"]')
  );
  expect(minBtn).not.toBeNull();
  minBtn?.click();
  await flushClientState();
  expect(minimized).toBe(1);

  const closeBtn = /** @type {HTMLButtonElement | null} */ (
    mounted.container.querySelector('.ts-win-tools button.close-btn')
  );
  expect(closeBtn).not.toBeNull();
  closeBtn?.click();
  await flushClientState();
  expect(closed).toBe(1);

  mounted.unmount();
  expect(disposed).toBe(1);
});

