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

test('B-04: updateSetting 연타 시 역전된 이전 revision 응답은 최신 UI 상태를 덮지 않는다', async () => {
  /** @type {Array<(res: any) => void>} */
  const resolvers = [];
  const client = createTauriClient({
    _invoke: (cmd) => {
      if (cmd === 'plugin:screen-ink|update_setting') {
        return new Promise((resolve) => {
          resolvers.push(resolve);
        });
      }
      return Promise.resolve(undefined);
    },
    _listen: async () => () => {},
    _emitTo: async () => {},
  });

  const pA = client.updateSetting('draw.width', 4);
  const pB = client.updateSetting('draw.width', 8);

  // B(rev 11)가 먼저 도착하고, A(rev 10)가 나중에 도착
  resolvers[1]({ ok: true, error: null, state: { settingsRevision: 11, settings: { 'draw.width': 8 } } });
  const resB = await pB;
  assert.equal(resB.ok, true);
  assert.equal(resB.stale, undefined);
  assert.equal(resB.state.settings['draw.width'], 8);

  resolvers[0]({ ok: true, error: null, state: { settingsRevision: 10, settings: { 'draw.width': 4 } } });
  const resA = await pA;
  assert.equal(resA.stale, true);
  assert.equal(resA.state.settingsRevision, 11);
  assert.equal(resA.state.settings['draw.width'], 8);

  // 실패 롤백 응답(rev 12)은 최신 revision이므로 무시되지 않고 그대로 전달된다
  const pC = client.updateSetting('draw.width', 12);
  resolvers[2]({ ok: false, error: '저장 실패', state: { settingsRevision: 12, settings: { 'draw.width': 8 } } });
  const resC = await pC;
  assert.equal(resC.ok, false);
  assert.equal(resC.stale, undefined);
  assert.equal(resC.state.settingsRevision, 12);
});

test('B-04: subscribe state 이벤트로 최신 revision을 본 뒤 도착한 구 revision updateSetting 응답도 stale로 표시한다', async () => {
  /** @type {Record<string, (e: { payload: any }) => void>} */
  const listeners = {};
  let resolveReq;
  const client = createTauriClient({
    _invoke: (cmd) => {
      if (cmd === 'plugin:screen-ink|update_setting') {
        return new Promise((resolve) => {
          resolveReq = resolve;
        });
      }
      return Promise.resolve(undefined);
    },
    _listen: async (name, cb) => {
      listeners[name] = cb;
      return () => {};
    },
    _emitTo: async () => {},
  });

  const unsub = client.subscribe(() => {});
  const pOld = client.updateSetting('draw.width', 4);
  listeners['screen-ink://state']({ payload: { settingsRevision: 20, settings: { 'draw.width': 10 } } });
  resolveReq({ ok: true, error: null, state: { settingsRevision: 19, settings: { 'draw.width': 4 } } });
  const resOld = await pOld;
  assert.equal(resOld.stale, true);
  assert.equal(resOld.state.settingsRevision, 20);
  assert.equal(resOld.state.settings['draw.width'], 10);
  unsub();
});
