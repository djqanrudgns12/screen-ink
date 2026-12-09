import test from 'node:test';
import assert from 'node:assert/strict';
import { MAC_LINE_TICK_PX } from './zoomMotion.js';
import { CAPTURE_WHEEL_DIRECTION, createWheelStepper } from './wheelStepper.js';

/**
 * 사건 목록을 차례로 넣고 칸 출력(0 제외)만 모은다.
 * @param {ReturnType<typeof createWheelStepper>} st
 * @param {Array<Record<string, any>>} events
 */
function stepsOf(st, events) {
  /** @type {number[]} */
  const out = [];
  for (const e of events) {
    const d = st.push(/** @type {any} */ (e));
    if (d) out.push(d);
  }
  return out;
}

/**
 * 일정 간격(ms) 사건을 만든다.
 * @param {number[]} deltas  deltaY 목록
 * @param {number} t0
 * @param {number} dt
 * @param {Record<string, any>} [extra]
 */
function seq(deltas, t0, dt, extra = {}) {
  return deltas.map((deltaY, i) => ({ deltaY, deltaMode: 0, timeStamp: t0 + i * dt, ...extra }));
}

test('맥 가속 휠: 10 ms 간격으로 열 번 와도 두 칸까지(예전에는 사건마다 한 칸이라 사슬 끝까지 튐)', () => {
  const st = createWheelStepper({ platform: 'macos' });
  const ticks = [1, 1, 2, 2, 3, 3, 4, 4, 5, 5].map((k) => -k * MAC_LINE_TICK_PX);
  const out = stepsOf(st, seq(ticks, 1000, 10));
  assert.ok(out.length >= 1 && out.length <= 2, `칸 수 ${out.length}`);
  assert.ok(out.every((d) => d === -1), '위로 굴림 = 넓히기');
});

test('트랙패드 쓸기 + 관성 꼬리: 한 번 쓸면 두 칸까지, 손을 뗀 뒤 꼬리는 칸을 넘기지 않는다', () => {
  const st = createWheelStepper({ platform: 'macos' });
  const swipe = [8, 20, 45, 60, 55, 40, 30, 22, 16, 12, 9, 7, 5, 4, 3, 2, 1].map((v) => -v);
  const out = stepsOf(st, seq(swipe, 1000, 16));
  assert.ok(out.length >= 1 && out.length <= 2, `칸 수 ${out.length}`);
});

test('Windows 고해상도 휠: wheelDeltaY 30 × 4(= 휠 한 칸 120)는 한 칸, 다음 한 칸도 한 칸', () => {
  const st = createWheelStepper({ platform: 'windows' });
  const notch = (/** @type {number} */ t0) => seq([-25, -25, -25, -25], t0, 8, { wheelDeltaY: 30 });
  assert.deepEqual(stepsOf(st, notch(1000)), [-1], '첫 칸');
  assert.deepEqual(stepsOf(st, notch(1032)), [-1], '이어서 굴린 다음 칸');
});

test("방향 정책: 'physical'은 맥 자연스러운 스크롤 반전을 되돌리고, 기본('system')은 설정을 따른다", () => {
  const inverted = { deltaY: MAC_LINE_TICK_PX, deltaMode: 0, webkitDirectionInvertedFromDevice: true, timeStamp: 1000 };
  assert.equal(createWheelStepper({ platform: 'macos', direction: 'physical' }).push(inverted), -1, '손가락은 위로 = 넓히기');
  assert.equal(
    createWheelStepper({ platform: 'macos', direction: 'physical' }).push({ ...inverted, webkitDirectionInvertedFromDevice: false }),
    1,
    '반전이 없으면 그대로',
  );
  assert.equal(CAPTURE_WHEEL_DIRECTION, 'system', '2026-12-10 결정: 맥 설정을 따른다');
  assert.equal(createWheelStepper({ platform: 'macos' }).push(inverted), 1, '기본은 DOM 방향 그대로');
});

test('관성 중 다시 밀면 다시 반응하고, 180 ms 쉬면 새 제스처로 바로 반응한다', () => {
  const st = createWheelStepper({ platform: 'macos' });
  // 쓸기(10~50) 뒤 줄어드는 꼬리 — 줄어들기 시작한 뒤의 꼬리는 칸을 넘기지 않는다
  const swipe = seq([-10, -30, -50], 1000, 16);
  const tail = seq([-40, -30, -20, -15, -12, -10], 1048, 16);
  const swiped = stepsOf(st, swipe);
  assert.ok(swiped.length >= 1 && swiped.length <= 2, `쓸기 칸 수 ${swiped.length}`);
  assert.deepEqual(stepsOf(st, tail), [], '관성 꼬리');
  // 꼬리가 끝나기 전에 다시 세게 민다(직전의 1.5배 이상) → 다시 모아 한 칸
  assert.deepEqual(stepsOf(st, seq([-25, -45], 1144, 16)), [-1], '다시 밀기');
  // 180 ms 넘게 쉰 뒤에는 새 제스처: 36 px이 모이면 바로 한 칸
  assert.deepEqual(stepsOf(st, seq([-40], 1400, 16)), [-1], '쉰 뒤');
});
