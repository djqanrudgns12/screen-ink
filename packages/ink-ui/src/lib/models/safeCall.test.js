import { test } from 'node:test';
import assert from 'node:assert/strict';
import {
  createOptimisticSettingUpdater,
  fireAndLog,
  formatErrorMessage,
  logUiError,
  safeCall,
} from './safeCall.js';

test('formatErrorMessage는 문자열·Error·객체에서 메시지를 추출하고 빈 값이면 fallback을 반환한다', () => {
  assert.equal(formatErrorMessage(new Error('boom')), 'boom');
  assert.equal(formatErrorMessage('  bad input  '), 'bad input');
  assert.equal(formatErrorMessage({ error: 'denied' }), 'denied');
  assert.equal(formatErrorMessage(null, 'fallback'), 'fallback');
  assert.equal(formatErrorMessage(new Error('   '), 'fallback'), 'fallback');
});

test('safeCall은 성공·비동기 거부·동기 예외를 모두 안전하게 감싸고 uiLog와 onError를 호출한다', async () => {
  const logs = [];
  const client = {
    uiLog(level, message) {
      logs.push({ level, message });
      return Promise.reject(new Error('log sink down'));
    },
  };

  const okRes = await safeCall(client, 'test.ok', async () => 42);
  assert.deepEqual(okRes, { ok: true, value: 42, error: null, message: '' });

  let capturedMsg = '';
  const errRes = await safeCall(
    client,
    'test.reject',
    () => Promise.reject(new Error('network fail')),
    {
      fallbackValue: null,
      fallbackMessage: '기본 오류',
      onError: (_err, msg) => {
        capturedMsg = msg;
      },
    },
  );
  assert.equal(errRes.ok, false);
  assert.equal(errRes.value, null);
  assert.equal(errRes.message, 'network fail');
  assert.equal(capturedMsg, 'network fail');

  const syncRes = await safeCall(
    client,
    'test.syncThrow',
    () => {
      throw 'sync boom';
    },
    { fallbackMessage: 'fallback' },
  );
  assert.equal(syncRes.ok, false);
  assert.equal(syncRes.message, 'sync boom');
  assert.equal(logs.length, 2);
  assert.equal(logs[0].level, 'warn');
  assert.match(logs[0].message, /^test\.reject: network fail/);
});

test('fireAndLog와 logUiError는 부동 약속 거부에서도 unhandledRejection을 발생시키지 않는다', async () => {
  const logs = [];
  const client = {
    uiLog(level, message) {
      logs.push({ level, message });
      return Promise.resolve();
    },
  };
  logUiError(client, 'direct.log', new Error('oops'));
  fireAndLog(client, 'fire.fail', () => Promise.reject(new Error('floating fail')));
  await new Promise((r) => setTimeout(r, 10));
  assert.equal(logs.length, 2);
  assert.match(logs[1].message, /floating fail/);
});

test('createOptimisticSettingUpdater는 reject 및 논리 실패 시 직전 값으로 복원하고 오류를 알린다', async () => {
  const logs = [];
  const errors = [];
  const rollbacks = [];
  let settings = { 'capture.result': 'copy', 'capture.cursor': false };
  let mode = 'reject';
  const client = {
    async updateSetting() {
      if (mode === 'reject') throw new Error('ipc rejected');
      return { ok: false, error: 'write denied' };
    },
    uiLog(level, message) {
      logs.push({ level, message });
    },
  };

  const updater = createOptimisticSettingUpdater({
    getClient: () => client,
    labelPrefix: 'capture',
    getSettings: () => settings,
    setSettings: (next) => {
      settings = next;
    },
    isReadonly: () => false,
    getFallbackMessage: () => '저장 실패',
    onError: (msg) => errors.push(msg),
    onClearError: () => errors.push(''),
    onRollback: (path, restored) => rollbacks.push({ path, restored }),
  });

  const ok1 = await updater.set('capture.result', 'save');
  assert.equal(ok1, false);
  assert.equal(settings['capture.result'], 'copy');
  assert.deepEqual(errors, ['', 'ipc rejected']);
  assert.equal(rollbacks.length, 1);
  assert.equal(logs.length, 1);

  mode = 'logicalFail';
  const ok2 = await updater.set('capture.cursor', true);
  assert.equal(ok2, false);
  assert.equal(settings['capture.cursor'], false);
  assert.equal(errors.at(-1), 'write denied');
  assert.equal(rollbacks.length, 2);
  assert.equal(logs.length, 2);
});

test('createOptimisticSettingUpdater는 연속 변경 실패 시 최초 확인값으로 복원하고 markSynced 이후 실패는 값을 덮지 않되 최신 요청이면 알린다', async () => {
  const logs = [];
  const errors = [];
  let settings = { 'draw.color': 'R' };
  /** @type {Array<{ resolve: (v: any) => void, reject: (e: any) => void }>} */
  const pending = [];
  const client = {
    updateSetting() {
      return new Promise((resolve, reject) => {
        pending.push({ resolve, reject });
      });
    },
    uiLog(level, message) {
      logs.push({ level, message });
    },
  };

  const updater = createOptimisticSettingUpdater({
    getClient: () => client,
    labelPrefix: 'drawBoard',
    getSettings: () => settings,
    setSettings: (next) => {
      settings = next;
    },
    isReadonly: () => false,
    getFallbackMessage: () => '저장 실패',
    onError: (msg) => errors.push(msg),
    onClearError: () => {},
  });

  const p1 = updater.set('draw.color', 'B');
  const p2 = updater.set('draw.color', 'G');
  assert.equal(settings['draw.color'], 'G');

  pending[0].reject(new Error('first fail'));
  await p1;
  assert.equal(settings['draw.color'], 'G');
  assert.equal(errors.length, 0);

  pending[1].reject(new Error('second fail'));
  await p2;
  assert.equal(settings['draw.color'], 'R');
  assert.deepEqual(errors, ['second fail']);

  // 대기 중 서버 스냅샷이 도착(markSynced)하면 뒤늦은 실패가 최신 값을 덮지 않는다.
  // 백엔드는 실패를 되돌린 뒤 상태를 먼저 방송하므로, 이 요청이 그 설정의 최신 요청이면 실패 문구는 보여야 한다.
  const p3 = updater.set('draw.color', 'Y');
  settings = { 'draw.color': 'K' };
  updater.markSynced();
  pending[2].reject(new Error('stale fail'));
  await p3;
  assert.equal(settings['draw.color'], 'K');
  assert.deepEqual(errors, ['second fail', 'stale fail']);
  assert.equal(logs.length, 3);

  // 같은 설정에 더 새로운 요청이 있으면 옛 요청의 실패는 알리지도 되돌리지도 않는다
  const p4 = updater.set('draw.color', 'P');
  updater.markSynced();
  const p5 = updater.set('draw.color', 'Q');
  pending[3].reject(new Error('superseded fail'));
  await p4;
  assert.deepEqual(errors, ['second fail', 'stale fail']);
  assert.equal(settings['draw.color'], 'Q');
  pending[4].resolve({ ok: true });
  await p5;
  assert.equal(settings['draw.color'], 'Q');
  assert.deepEqual(errors, ['second fail', 'stale fail']);
});

test('createOptimisticSettingUpdater는 실패를 되돌린 상태 방송이 응답보다 먼저 와도 오류 문구를 보인다', async () => {
  const errors = [];
  let settings = { 'general.autostart': false };
  /** @type {(v: any) => void} */
  let resolveUpdate = () => {};
  const updater = createOptimisticSettingUpdater({
    getClient: () => ({
      updateSetting: () => new Promise((resolve) => { resolveUpdate = resolve; }),
      uiLog() {},
    }),
    labelPrefix: 'general',
    getSettings: () => settings,
    setSettings: (next) => {
      settings = next;
    },
    isReadonly: () => false,
    getFallbackMessage: () => '저장 실패',
    onError: (msg) => errors.push(msg),
    onClearError: () => {},
  });

  const p = updater.set('general.autostart', true);
  assert.equal(settings['general.autostart'], true);
  // 백엔드: 쓰기 실패 → 되돌린 상태 방송(설정 화면이 받아 markSynced) → 응답 { ok: false }
  settings = { 'general.autostart': false };
  updater.markSynced();
  resolveUpdate({ ok: false, error: '디스크에 쓸 수 없어요' });
  assert.equal(await p, false);
  assert.equal(settings['general.autostart'], false);
  assert.deepEqual(errors, ['디스크에 쓸 수 없어요']);
});

test('createOptimisticSettingUpdater는 readonly일 때 updateSetting을 호출하지 않는다', async () => {
  let calls = 0;
  let settings = { 'zoom.minimap': true };
  const updater = createOptimisticSettingUpdater({
    getClient: () => ({
      async updateSetting() {
        calls += 1;
        return { ok: true };
      },
    }),
    labelPrefix: 'zoom',
    getSettings: () => settings,
    setSettings: (next) => {
      settings = next;
    },
    isReadonly: () => true,
    getFallbackMessage: () => '저장 실패',
    onError: () => {},
  });

  const res = await updater.set('zoom.minimap', false);
  assert.equal(res, false);
  assert.equal(calls, 0);
  assert.equal(settings['zoom.minimap'], true);
});
