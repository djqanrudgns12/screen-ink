import { test } from 'node:test';
import assert from 'node:assert/strict';
import { createTauriClient } from './tauri.js';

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
