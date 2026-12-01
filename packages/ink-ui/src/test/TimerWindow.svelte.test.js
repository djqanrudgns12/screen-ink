// TimerWindow.svelte 런타임 시험(L2):
// C2-19: 창 최소화 등으로 requestAnimationFrame이 중단되어도 runAudioTick에서 카운트다운 완료·종료음이 발화되고
// 완료 직후 리셋 시 유령 종료음이 재생되지 않음을 검증
import { afterEach, expect, test, vi } from 'vitest';
import { createFakeClient } from '@screen-ink/client/fake';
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
