import { test } from 'node:test';
import assert from 'node:assert/strict';
import {
  createOptimisticSettingUpdater,
  createSyncSignal,
  fireAndLog,
  runAction,
} from './command.js';

test('runAction은 성공 시 onSuccess를 실행하고 getState 재동기를 부르지 않는다', async () => {
  let getStateCalls = 0;
  /** @type {any} */
  let succeededWith = null;
  const client = {
    async getState() {
      getStateCalls += 1;
      return {};
    },
    uiLog() {},
  };

  const res = await runAction(client, 'test.ok', async () => ({ ok: true, id: 7 }), {
    onSuccess: (v) => {
      succeededWith = v;
    },
  });

  assert.equal(res.ok, true);
  assert.deepEqual(succeededWith, { ok: true, id: 7 });
  assert.equal(getStateCalls, 0);
});

test('runAction은 reject 및 논리 실패 시 화면 닫기(onSuccess)를 보류하고 롤백·getState 재동기를 1회 수행한다', async () => {
  const freshState = { mode: { mode: 'idle' }, settingsRevision: 3 };
  let getStateCalls = 0;
  const logs = [];
  const client = {
    async getState() {
      getStateCalls += 1;
      return freshState;
    },
    uiLog(level, message) {
      logs.push({ level, message });
    },
  };

  let closed = false;
  let rolledBack = 0;
  /** @type {any} */
  let syncedState = null;
  const errors = [];

  const rejected = await runAction(
    client,
    'toast.toDraw',
    async () => {
      throw new Error('bridge unavailable');
    },
    {
      fallbackMessage: '요청 실패',
      onSuccess: () => {
        closed = true;
      },
      onRollback: () => {
        rolledBack += 1;
      },
      onError: (msg) => {
        errors.push(msg);
      },
      onResync: (s) => {
        syncedState = s;
      },
    },
  );

  assert.equal(rejected.ok, false);
  assert.equal(closed, false);
  assert.equal(rolledBack, 1);
  assert.deepEqual(errors, ['bridge unavailable']);
  assert.equal(getStateCalls, 1);
  assert.deepEqual(syncedState, freshState);

  const logical = await runAction(
    client,
    'wizard.step',
    async () => ({ ok: false, error: '잘못된 단계' }),
    {
      onSuccess: () => {
        closed = true;
      },
      onError: (msg) => {
        errors.push(msg);
      },
    },
  );

  assert.equal(logical.ok, false);
  assert.equal(closed, false);
  assert.deepEqual(errors, ['bridge unavailable', '잘못된 단계']);
  assert.equal(getStateCalls, 2);
  assert.equal(logs.length, 2);
});

test('createSyncSignal은 키별로 전송 중 중간값을 최신값 1건으로 합치고 서로 다른 키는 독립 전송한다', async () => {
  /** @type {Array<{ key: string, payload: number, resolve: () => void }>} */
  const inFlight = [];
  /** @type {Array<[string, number]>} */
  const delivered = [];
  const client = { uiLog() {} };

  const sig = createSyncSignal({
    getClient: () => client,
    label: 'capture.annotations',
    send: (payload, key) =>
      new Promise((resolve) => {
        delivered.push([key, payload]);
        inFlight.push({ key, payload, resolve });
      }),
  });

  const p1 = sig.send('mon-0', 1);
  const p2 = sig.send('mon-0', 2);
  const p3 = sig.send('mon-0', 3);
  const p4 = sig.send('mon-0', 4);
  const other = sig.send('mon-1', 10);

  assert.deepEqual(delivered, [
    ['mon-0', 1],
    ['mon-1', 10],
  ]);

  inFlight.shift()?.resolve(); // mon-0: 1 완료 -> 최신값 4 즉시 전송
  inFlight.shift()?.resolve(); // mon-1: 10 완료
  await Promise.resolve();
  await Promise.resolve();

  assert.deepEqual(delivered, [
    ['mon-0', 1],
    ['mon-1', 10],
    ['mon-0', 4],
  ]);

  inFlight.shift()?.resolve(); // mon-0: 4 완료
  const results = await Promise.all([p1, p2, p3, p4, other]);
  assert.deepEqual(results, [true, true, true, true, true]);
});

test('createSyncSignal은 일시 실패를 재시도하되 dispose 시 남은 재시도를 즉시 중단한다', async () => {
  /** @type {string[]} */
  const attempts = [];
  let failFirst = true;
  const logs = [];
  const client = {
    uiLog(level, message) {
      logs.push({ level, message });
    },
  };

  const sig = createSyncSignal({
    getClient: () => client,
    label: 'toast.pause',
    maxRetries: 2,
    retryDelayMs: 10,
    send: async (/** @type {string} */ state) => {
      attempts.push(state);
      if (failFirst) {
        failFirst = false;
        throw new Error('transient');
      }
    },
  });

  assert.equal(await sig.send('toast-1', 'pause'), true);
  assert.deepEqual(attempts, ['pause', 'pause']);
  assert.equal(logs.length, 0);

  // 재시도 대기 중 dispose()가 호출되면 남은 재시도가 발송되지 않는다
  const sig2 = createSyncSignal({
    getClient: () => client,
    label: 'toast.hidden',
    maxRetries: 2,
    retryDelayMs: 60,
    send: async (/** @type {string} */ v) => {
      attempts.push(v);
      throw new Error('always fail');
    },
  });

  const pDispose = sig2.send('toast-2', 'hidden');
  await Promise.resolve();
  sig2.dispose();
  assert.equal(await pDispose, false);
  await new Promise((r) => setTimeout(r, 80));
  assert.deepEqual(attempts, ['pause', 'pause', 'hidden']);
});

test('createOptimisticSettingUpdater 기본 옵션 래퍼가 낙관적 갱신 후 실패 시 직전 값으로 롤백하고 fireAndLog가 오류를 삼킨다', async () => {
  let settings = { 'general.autostart': false };
  const logs = [];
  const client = {
    uiLog(level, message) {
      logs.push({ level, message });
    },
    async updateSetting() {
      return { ok: false, error: 'denied' };
    },
  };

  const updater = createOptimisticSettingUpdater({
    getClient: () => client,
    labelPrefix: 'firstRun',
    getSettings: () => settings,
    setSettings: (next) => {
      settings = next;
    },
  });

  const promise = updater.set('general.autostart', true);
  assert.equal(settings['general.autostart'], true);
  assert.equal(await promise, false);
  assert.equal(settings['general.autostart'], false);

  fireAndLog(client, 'test.fire', async () => {
    throw new Error('ignored');
  });
  await new Promise((r) => setTimeout(r, 10));
  assert.equal(logs.length, 2);
});
