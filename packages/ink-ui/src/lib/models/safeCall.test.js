import { test } from 'node:test';
import assert from 'node:assert/strict';
import { fireAndLog, formatErrorMessage, logUiError, safeCall } from './safeCall.js';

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
