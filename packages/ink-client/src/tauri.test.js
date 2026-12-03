import { test } from 'node:test';
import assert from 'node:assert/strict';
import { mockIPC, mockWindows } from '@tauri-apps/api/mocks';
import { createTauriClient } from './tauri.js';

test('창 지정 사건은 해당 창에 한 번만 도착하고 전역 방송은 모든 구독 창에 도착한다', (t) => {
  globalThis.window = { crypto: globalThis.crypto };
  t.after(() => { delete globalThis.window; });
  const listeners = [];
  mockIPC((_cmd, registration) => {
    listeners.push(registration);
    return registration.handler;
  });
  function open(label, view) {
    mockWindows(label);
    const received = [];
    createTauriClient({ view }).subscribe((ev) => received.push(ev.type));
    return received;
  }
  function emit(event, label) {
    for (const entry of listeners) {
      if (entry.event !== event) continue;
      if (label && entry.target.kind !== 'Any' && entry.target.label !== label) continue;
      window.__TAURI_INTERNALS__.runCallback(entry.handler, { payload: {} });
    }
  }
  const first = open('ink-timer-1', 'timer');
  const second = open('ink-timer-2', 'timer');
  emit('screen-ink://timer-close-all', 'ink-timer-2');
  emit('screen-ink://state');
  assert.deepEqual(first, ['state']);
  assert.deepEqual(second, ['timerCloseAll', 'state']);

  const settings = open('ink-settings', 'settings');
  const popup = open('ink-update', 'update');
  emit('screen-ink://update', 'ink-update');
  emit('screen-ink://update');
  emit('screen-ink://update-check-finished');
  assert.deepEqual(settings, ['update', 'updateCheckFinished']);
  assert.deepEqual(popup, ['update', 'update', 'updateCheckFinished']);
});

test('C2-22: subscribe 전 run("island.ready") 호출 시에도 ensureHub().islandReady를 기다린 뒤 전송한다', async () => {
  /** @type {Array<{ cmd: string, args: any }>} */
  const invoked = [];
  let resolveIslandListen;
  const islandListenGate = new Promise((r) => {
    resolveIslandListen = r;
  });

  const client = createTauriClient({
    _invoke: async (cmd, args) => {
      invoked.push({ cmd, args });
      return undefined;
    },
    _listen: (name) => {
      if (name === 'screen-ink://island') {
        return islandListenGate.then(() => () => {});
      }
      return Promise.resolve(() => {});
    },
    _emitTo: async () => {},
  });

  let finished = false;
  const p = client.run('island.ready').then(() => {
    finished = true;
  });
  await Promise.resolve();
  assert.equal(finished, false, 'island listen 완료 전에는 run("island.ready")가 끝나지 않아야 한다');

  resolveIslandListen?.(undefined);
  await p;
  assert.equal(finished, true);
  assert.equal(invoked.length, 1);
  assert.equal(invoked[0].cmd, 'plugin:screen-ink|run');
  assert.equal(invoked[0].args.action, 'island.ready');
});

test('C2-22: reportIslandBounds 첫 emitTo 실패 시에도 대기 중이던 최신 bounds를 유실하지 않고 전송한다', async () => {
  /** @type {any[]} */
  const delivered = [];
  let rejectFirst;
  let callCount = 0;

  const client = createTauriClient({
    _invoke: async () => undefined,
    _listen: async () => () => {},
    _emitTo: (_target, _event, payload) => {
      callCount += 1;
      if (callCount === 1) {
        return new Promise((_res, rej) => {
          rejectFirst = rej;
        });
      }
      delivered.push(payload);
      return Promise.resolve();
    },
  });

  const p1 = client.reportIslandBounds({ x: 1, y: 1, w: 100, h: 40 });
  const p2 = client.reportIslandBounds({ x: 2, y: 2, w: 120, h: 40 });
  rejectFirst?.(new Error('emit failed'));
  await Promise.allSettled([p1, p2]);

  assert.deepEqual(delivered, [{ x: 2, y: 2, w: 120, h: 40 }]);
});

test('savePdf는 JSON 숫자 배열 대신 Raw Uint8Array 본문과 인코딩된 x-ink-name 헤더로 호출한다', async () => {
  /** @type {Array<{ cmd: string, args: any, options: any }>} */
  const calls = [];
  const client = createTauriClient({
    _invoke: async (cmd, args, options) => {
      calls.push({ cmd, args, options });
      return true;
    },
    _listen: async () => () => {},
    _emitTo: async () => {},
  });

  const backing = new Uint8Array([99, 0x25, 0x50, 0x44, 0x46, 88]);
  const sub = backing.subarray(1, 5);
  const ok = await client.savePdf(sub, '단축키 안내.pdf');
  assert.equal(ok, true);
  assert.equal(calls.length, 1);
  assert.equal(calls[0].cmd, 'plugin:screen-ink|save_pdf');
  assert.ok(calls[0].args instanceof Uint8Array);
  assert.deepEqual([...calls[0].args], [0x25, 0x50, 0x44, 0x46]);
  assert.equal(calls[0].options?.headers?.['x-ink-name'], encodeURIComponent('단축키 안내.pdf'));
});

test('pinResizeStart는_direct_요청_플래그를_명령_인자로_전달한다', async () => {
  /** @type {Array<{ cmd: string, args: any }>} */
  const calls = [];
  const client = createTauriClient({
    _invoke: async (cmd, args) => {
      calls.push({ cmd, args });
      return { ok: true, direct: Boolean(args.direct) };
    },
    _listen: async () => () => {},
    _emitTo: async () => {},
  });

  await client.pinResizeStart(1, 'se', { left: 6, right: 6, top: 6, bottom: 6 }, false);
  await client.pinResizeStart(1, 'se');

  assert.equal(calls.length, 2);
  assert.equal(calls[0].cmd, 'plugin:screen-ink|pin_resize_start');
  assert.equal(calls[0].args.direct, false);
  assert.equal(calls[1].cmd, 'plugin:screen-ink|pin_resize_start');
  assert.equal(calls[1].args.direct, true);
});

