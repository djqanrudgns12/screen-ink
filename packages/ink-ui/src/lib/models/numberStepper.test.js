import { test } from 'node:test';
import assert from 'node:assert/strict';
import { decimalsForStep, formatStepperValue, parseStepperInput, quantizeStep, stepValue } from './numberStepper.js';

const ZOOM_OPTS = { min: 1.1, max: 3.0, step: 0.1, fallback: 1.2 };

test('0.1 단위 스텝과 1.1~3.0 경계에서 부동소수점 오차 없이 증감한다', () => {
  assert.equal(decimalsForStep(0.1), 1);
  assert.equal(decimalsForStep(1), 0);
  assert.equal(decimalsForStep(0.25), 2);

  // 1.1 → 3.0까지 +0.1씩 19회 이동해도 오차 없음
  let v = 1.1;
  for (let i = 1; i <= 19; i++) {
    v = stepValue(v, 1, ZOOM_OPTS);
    assert.equal(v, (11 + i) / 10);
  }
  assert.equal(v, 3.0);
  // 최댓값 초과 방지
  assert.equal(stepValue(3.0, 1, ZOOM_OPTS), 3.0);
  assert.equal(stepValue(2.9, 5, ZOOM_OPTS), 3.0);

  // 3.0 → 1.1까지 -0.1씩 이동
  for (let i = 18; i >= 0; i--) {
    v = stepValue(v, -1, ZOOM_OPTS);
    assert.equal(v, (11 + i) / 10);
  }
  assert.equal(v, 1.1);
  // 최솟값 미만 방지
  assert.equal(stepValue(1.1, -1, ZOOM_OPTS), 1.1);
  assert.equal(stepValue(1.2, -5, ZOOM_OPTS), 1.1);
});

test('직접 입력은 범위 밖 값을 1.1~3.0으로 클램프하고 비정상 입력은 직전 값으로 복원한다', () => {
  assert.deepEqual(parseStepperInput('1.7', ZOOM_OPTS), { valid: true, clamped: false, value: 1.7 });
  assert.deepEqual(parseStepperInput('2', ZOOM_OPTS), { valid: true, clamped: false, value: 2.0 });
  assert.deepEqual(parseStepperInput(' 2.4× ', ZOOM_OPTS), { valid: true, clamped: false, value: 2.4 });
  assert.deepEqual(parseStepperInput('×1.8', ZOOM_OPTS), { valid: true, clamped: false, value: 1.8 });
  assert.deepEqual(parseStepperInput('1,6', ZOOM_OPTS), { valid: true, clamped: false, value: 1.6 });
  // 0.1 단위 반올림
  assert.deepEqual(parseStepperInput('1.26', ZOOM_OPTS), { valid: true, clamped: false, value: 1.3 });
  assert.deepEqual(parseStepperInput('1.24', ZOOM_OPTS), { valid: true, clamped: false, value: 1.2 });

  // 터무니없는 값은 최솟값(1.1)·최댓값(3.0)으로 가둔다
  assert.deepEqual(parseStepperInput('0.5', ZOOM_OPTS), { valid: true, clamped: true, value: 1.1 });
  assert.deepEqual(parseStepperInput('1.0', ZOOM_OPTS), { valid: true, clamped: true, value: 1.1 });
  assert.deepEqual(parseStepperInput('-5', ZOOM_OPTS), { valid: true, clamped: true, value: 1.1 });
  assert.deepEqual(parseStepperInput('3.1', ZOOM_OPTS), { valid: true, clamped: true, value: 3.0 });
  assert.deepEqual(parseStepperInput('999', ZOOM_OPTS), { valid: true, clamped: true, value: 3.0 });

  // 숫자가 아닌 입력은 fallback 복원
  assert.deepEqual(parseStepperInput('', { ...ZOOM_OPTS, fallback: 1.8 }), { valid: false, clamped: false, value: 1.8 });
  assert.deepEqual(parseStepperInput('abc', { ...ZOOM_OPTS, fallback: 2.1 }), { valid: false, clamped: false, value: 2.1 });
  assert.deepEqual(parseStepperInput('1.2.3', { ...ZOOM_OPTS, fallback: 1.5 }), { valid: false, clamped: false, value: 1.5 });
});

test('표시 문자열은 0.1 소수 1자리와 접미사를 일정하게 만든다', () => {
  assert.equal(quantizeStep(NaN, ZOOM_OPTS), 1.2);
  assert.deepEqual(formatStepperValue(2, { step: 0.1, suffix: '×' }), { number: '2.0', suffix: '×', text: '2.0×' });
  assert.deepEqual(formatStepperValue(1.1, { step: 0.1, suffix: '×' }), { number: '1.1', suffix: '×', text: '1.1×' });
  assert.deepEqual(formatStepperValue(3, { step: 0.1, suffix: '×' }), { number: '3.0', suffix: '×', text: '3.0×' });
});
