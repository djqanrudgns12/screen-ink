import test from 'node:test';
import assert from 'node:assert/strict';

import { playTimerSoundPreview, stopTimerSoundPreview } from './soundPreview.js';

function createSoundTestEnv() {
  const createdAudios = [];
  let oscillatorCount = 0;
  let resumeCalls = 0;
  let ctxState = 'running';

  class MockAudio {
    constructor(url) {
      this.url = url;
      this.volume = 1;
      this.currentTime = 0;
      this.paused = false;
      this._rejectPlay = null;
      this._resolvePlay = null;
      createdAudios.push(this);
    }
    pause() {
      this.paused = true;
      if (this._rejectPlay) {
        const err = new Error('The play() request was interrupted by a call to pause().');
        err.name = 'AbortError';
        const reject = this._rejectPlay;
        this._rejectPlay = null;
        this._resolvePlay = null;
        reject(err);
      }
    }
    play() {
      return new Promise((resolve, reject) => {
        this._resolvePlay = resolve;
        this._rejectPlay = reject;
      });
    }
    resolvePlay() {
      this._rejectPlay = null;
      this._resolvePlay?.();
    }
    failPlay(err) {
      this._resolvePlay = null;
      this._rejectPlay?.(err);
    }
  }

  class MockAudioContext {
    get state() { return ctxState; }
    get currentTime() { return 0; }
    get destination() { return {}; }
    async resume() {
      resumeCalls += 1;
      ctxState = 'running';
    }
    createOscillator() {
      oscillatorCount += 1;
      return {
        type: 'sine',
        frequency: { setValueAtTime() {}, exponentialRampToValueAtTime() {} },
        onended: null,
        connect() {},
        disconnect() {},
        start() {},
        stop() {},
      };
    }
    createGain() {
      return {
        gain: { setValueAtTime() {}, linearRampToValueAtTime() {}, exponentialRampToValueAtTime() {} },
        connect() {},
        disconnect() {},
      };
    }
  }

  return {
    createdAudios,
    getOscillatorCount: () => oscillatorCount,
    getResumeCalls: () => resumeCalls,
    setCtxState: (s) => { ctxState = s; },
    install() {
      const prevAudio = globalThis.Audio;
      const prevWindow = globalThis.window;
      globalThis.Audio = /** @type {any} */ (MockAudio);
      globalThis.window = /** @type {any} */ ({ AudioContext: MockAudioContext });
      return () => {
        stopTimerSoundPreview();
        globalThis.Audio = prevAudio;
        globalThis.window = prevWindow;
      };
    },
  };
}

test('C2-20: 볼륨 0%는 75%로 덮이지 않고 0으로 재생되며 Audio 미지원 시에도 합성음을 내지 않는다', async () => {
  const env = createSoundTestEnv();
  const restore = env.install();
  try {
    const p1 = playTimerSoundPreview('end', 'soft-bell', 0);
    assert.equal(env.createdAudios.at(-1)?.volume, 0);
    env.createdAudios.at(-1)?.resolvePlay();
    await p1;

    // 2인자 하위호환 호출(id, volume)
    const p2 = playTimerSoundPreview('soft-bell', 0);
    assert.equal(env.createdAudios.at(-1)?.volume, 0);
    env.createdAudios.at(-1)?.resolvePlay();
    await p2;

    // NaN / undefined -> 0.75, 범위 밖 clamp
    const p3 = playTimerSoundPreview('end', 'soft-bell', Number.NaN);
    assert.equal(env.createdAudios.at(-1)?.volume, 0.75);
    env.createdAudios.at(-1)?.resolvePlay();
    await p3;

    const p4 = playTimerSoundPreview('end', 'soft-bell', 150);
    assert.equal(env.createdAudios.at(-1)?.volume, 1);
    env.createdAudios.at(-1)?.resolvePlay();
    await p4;

    const p5 = playTimerSoundPreview('end', 'soft-bell', -25);
    assert.equal(env.createdAudios.at(-1)?.volume, 0);
    env.createdAudios.at(-1)?.resolvePlay();
    await p5;

    assert.equal(env.getOscillatorCount(), 0);

    // Audio 미지원 환경에서도 volume=0이면 무음
    globalThis.Audio = /** @type {any} */ (undefined);
    await playTimerSoundPreview('end', 'soft-bell', 0);
    assert.equal(env.getOscillatorCount(), 0);
  } finally {
    restore();
  }
});

test('C2-20: 미리듣기 연타 시 이전 오디오 정지에 의한 AbortError는 무시되어 합성음이 중첩되지 않는다', async () => {
  const env = createSoundTestEnv();
  const restore = env.install();
  try {
    const first = playTimerSoundPreview('end', 'soft-bell', 60);
    const firstAudio = env.createdAudios.at(-1);
    assert.ok(firstAudio);

    // 연타 -> pause()가 첫 play()를 AbortError로 reject
    const second = playTimerSoundPreview('end', 'chime-rise', 60);
    const secondAudio = env.createdAudios.at(-1);
    assert.equal(firstAudio.paused, true);
    secondAudio?.resolvePlay();

    await Promise.all([first, second]);
    assert.equal(env.getOscillatorCount(), 0);
  } finally {
    restore();
  }
});

test('C2-20: 실제 재생 실패 시 suspended AudioContext를 resume await한 뒤 합성음 폴백을 1회 재생한다', async () => {
  const env = createSoundTestEnv();
  const restore = env.install();
  try {
    env.setCtxState('suspended');
    const p = playTimerSoundPreview('end', 'soft-bell', 50);
    const a = env.createdAudios.at(-1);
    const err = new Error('NotSupportedError');
    err.name = 'NotSupportedError';
    a?.failPlay(err);
    await p;
    assert.equal(env.getResumeCalls(), 1);
    assert.equal(env.getOscillatorCount(), 1);
  } finally {
    restore();
  }
});
