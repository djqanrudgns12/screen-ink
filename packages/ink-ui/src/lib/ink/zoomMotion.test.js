import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { MAX_ZOOM, MIN_ZOOM, ZOOM_STEP, viewToDoc, zoomAt } from './coords.js';
import {
  MAC_LINE_TICK_PX,
  MAC_LINE_TICK_STICKY_MS,
  MAC_POINTS_PER_NOTCH,
  WIN_WHEEL_NOTCH,
  ZOOM_MAX_DT_SEC,
  ZOOM_SCALE_ALPHA,
  ZOOM_SCALE_SNAP,
  advanceScale,
  createWheelReader,
  isMacLineTick,
  wheelNotches,
  wheelTargetScale,
} from './zoomMotion.js';

const close = (/** @type {number} */ a, /** @type {number} */ b, eps = 1e-9) => Math.abs(a - b) < eps;

/** @param {string} rel  저장소 뿌리 기준 경로 */
function repoFile(rel) {
  return readFileSync(fileURLToPath(new URL(`../../../../../${rel}`, import.meta.url)), 'utf8');
}

/**
 * Rust 원문에서 `const NAME: 타입 = 값;`의 값을 읽는다.
 * @param {string} src
 * @param {string} name
 */
function rustConst(src, name) {
  const m = src.match(new RegExp(`const ${name}: [a-z0-9]+ = ([0-9_.]+);`));
  assert.ok(m, `${name} 상수를 찾지 못함`);
  return Number(m[1].replace(/_/g, ''));
}

test('Alt+2 Rust 원천과 상수가 같다(단일 원천 대조)', () => {
  const zoom = repoFile('crates/ink-domain/src/zoom.rs');
  assert.equal(ZOOM_SCALE_ALPHA, rustConst(zoom, 'SCALE_ALPHA'));
  assert.equal(ZOOM_SCALE_SNAP, rustConst(zoom, 'SCALE_SNAP'));
  assert.equal(ZOOM_MAX_DT_SEC, rustConst(zoom, 'MAX_DT'));
  assert.equal(ZOOM_STEP, rustConst(zoom, 'ZOOM_STEP'));
  assert.equal(MIN_ZOOM, rustConst(zoom, 'LIVE_ZOOM_MIN'));
  assert.equal(MAX_ZOOM, rustConst(zoom, 'LIVE_ZOOM_MAX'));
  assert.equal(MAC_POINTS_PER_NOTCH, rustConst(repoFile('crates/ink-platform-macos/src/wheel.rs'), 'POINTS_PER_NOTCH'));
  assert.equal(WIN_WHEEL_NOTCH, rustConst(repoFile('crates/ink-platform-windows/src/magnifier.rs'), 'WHEEL_NOTCH'));
});

test('맥 줄 단위 마우스 휠: 천천히 한 칸(4.000244 px)도 한 칸, 빠른 칸은 줄 수만큼', () => {
  assert.equal(MAC_LINE_TICK_PX, 40 * (6554 / 65536), '0.1줄(16.16 고정소수) × 40 px');
  assert.ok(isMacLineTick(4.000244140625));
  assert.ok(isMacLineTick(-12.000732421875), '3배 가속');
  assert.ok(!isMacLineTick(4) && !isMacLineTick(8) && !isMacLineTick(12.5) && !isMacLineTick(40), '트랙패드 값');
  assert.deepEqual(wheelNotches({ deltaY: -4.000244140625 }, 'macos'), { notches: -1, discrete: true }, '위 = 음수 = 더 확대');
  assert.deepEqual(wheelNotches({ deltaY: 4.000244140625 }, 'macos'), { notches: 1, discrete: true });
  assert.deepEqual(wheelNotches({ deltaY: -12.000732421875 }, 'macos'), { notches: -1, discrete: true }, '0.3줄도 적어도 한 칸');
  assert.deepEqual(wheelNotches({ deltaY: -4.000244140625 * 20 }, 'macos'), { notches: -2, discrete: true }, '2줄 = 두 칸');
});

test('맥 트랙패드: 40 pt = 한 칸의 소수배로 연속(작은 델타도 버리지 않음)', () => {
  assert.deepEqual(wheelNotches({ deltaY: -8 }, 'macos'), { notches: -0.2, discrete: false });
  assert.deepEqual(wheelNotches({ deltaY: -40 }, 'macos'), { notches: -1, discrete: false });
  assert.deepEqual(wheelNotches({ deltaY: 1.5 }, 'macos'), { notches: 1.5 / 40, discrete: false });
});

test('맥 휠 읽개: 휠 칸 뒤 400 ms 안 같은 방향은 가속으로 정수배에서 어긋나도 휠 칸', () => {
  const accel = 40 * (13107 / 65536); // 0.2줄을 고정소수로 반올림한 값 = 8.00018… (4.000244의 정수배가 아님)
  assert.ok(!isMacLineTick(accel));
  const r = createWheelReader('macos');
  assert.deepEqual(r.read({ deltaY: accel }, 0), { notches: accel / 40, discrete: false }, '앞선 휠 칸이 없으면 트랙패드');
  assert.deepEqual(r.read({ deltaY: -4.000244140625 }, 1000), { notches: -1, discrete: true });
  assert.deepEqual(r.read({ deltaY: -accel }, 1050), { notches: -1, discrete: true }, '가속 칸도 한 칸');
  assert.deepEqual(r.read({ deltaY: -accel * 10 }, 1100), { notches: -2, discrete: true }, '이어지면 계속 휠 칸(줄 수만큼)');
  assert.deepEqual(r.read({ deltaY: -accel }, 1100 + MAC_LINE_TICK_STICKY_MS + 1), { notches: -accel / 40, discrete: false }, '오래 쉬면 다시 모름');
  r.read({ deltaY: -4.000244140625 }, 2000);
  assert.equal(r.read({ deltaY: accel }, 2050)?.discrete, false, '방향이 바뀌면 이어 보지 않음');
  r.read({ deltaY: -4.000244140625 }, 3000);
  assert.equal(r.read({ deltaY: -2 }, 3020)?.discrete, false, '휠 칸보다 작은 값 = 트랙패드');
  assert.equal(r.read({ deltaY: -accel }, 3040)?.discrete, false, '트랙패드를 보면 기억을 버린다');
  assert.equal(r.read({ deltaY: -accel })?.discrete, false, '시각이 없으면 기억하지 않는다');
  const win = createWheelReader('windows');
  assert.deepEqual(win.read({ deltaY: -25 }, 0), { notches: -0.25, discrete: false });
  assert.deepEqual(win.read({ deltaY: -100 }, 10), { notches: -1, discrete: true });
});

test('Windows: wheelDeltaY 120 = 한 칸, 없으면 deltaY 100 px 기준, 작은 델타는 연속', () => {
  assert.deepEqual(wheelNotches({ deltaY: -100 }, 'windows'), { notches: -1, discrete: true });
  assert.deepEqual(wheelNotches({ deltaY: -100, wheelDeltaY: 120 }, 'windows'), { notches: -1, discrete: true });
  assert.deepEqual(
    wheelNotches({ deltaY: -33.333, wheelDeltaY: 120 }, 'windows'),
    { notches: -1, discrete: true },
    '스크롤 줄 수 1줄(33 px)이어도 한 칸',
  );
  assert.deepEqual(wheelNotches({ deltaY: 200, wheelDeltaY: -240 }, 'windows'), { notches: 2, discrete: true });
  assert.deepEqual(wheelNotches({ deltaY: -125 }, 'windows'), { notches: -1, discrete: true }, '화면 배율 125%');
  assert.deepEqual(wheelNotches({ deltaY: -66.7 }, 'windows'), { notches: -1, discrete: true }, '화면 배율로 줄어든 칸');
  assert.deepEqual(wheelNotches({ deltaY: -25, wheelDeltaY: 30 }, 'windows'), { notches: -0.25, discrete: false }, '고해상도 휠');
  assert.deepEqual(wheelNotches({ deltaY: -25 }, 'windows'), { notches: -0.25, discrete: false }, '정밀 터치패드');
  assert.deepEqual(wheelNotches({ deltaY: -25, wheelDeltaY: -120 }, 'windows'), { notches: -0.25, discrete: false }, '부호가 어긋난 wheelDeltaY는 무시');
});

test('줄·쪽 단위와 빈 사건', () => {
  assert.deepEqual(wheelNotches({ deltaY: 3, deltaMode: 1 }, 'windows'), { notches: 1, discrete: true }, 'Windows 3줄 = 한 칸');
  assert.deepEqual(wheelNotches({ deltaY: -1, deltaMode: 1 }, 'macos'), { notches: -1, discrete: true });
  assert.deepEqual(wheelNotches({ deltaY: 0.1, deltaMode: 1 }, 'macos'), { notches: 1, discrete: true }, '0.1줄도 한 칸');
  assert.deepEqual(wheelNotches({ deltaY: -1, deltaMode: 2 }, 'windows'), { notches: -1, discrete: true });
  assert.equal(wheelNotches({ deltaY: 0 }, 'windows'), null);
  assert.equal(wheelNotches({ deltaY: Number.NaN }, 'macos'), null);
});

test('목표 배율: Rust wheel_target과 같다(0.1 격자·1×/8× 멈춤·연속)', () => {
  const up = (/** @type {number} */ s) => wheelTargetScale(s, -1, true);
  const down = (/** @type {number} */ s) => wheelTargetScale(s, 1, true);
  assert.equal(up(1.2), 1.3);
  assert.equal(down(1.2), 1.1);
  let s = 1;
  for (let step = 1; step <= 70; step++) {
    s = up(s);
    assert.ok(Math.abs(s - (10 + step) / 10) < 1e-12, `up ${step}: ${s}`);
  }
  assert.equal(s, 8);
  for (let step = 69; step >= 0; step--) {
    s = down(s);
    assert.ok(Math.abs(s - (10 + step) / 10) < 1e-12, `down ${step}: ${s}`);
  }
  assert.equal(s, 1);
  assert.equal(down(1), 1, '1×에서 멈춘다');
  assert.equal(up(8), 8, '8×에서 멈춘다');
  assert.equal(wheelTargetScale(1.2, -100, true), 8);
  assert.equal(up(1.24), 1.3, '격자 밖이면 가는 방향의 첫 격자로');
  assert.equal(down(1.24), 1.2);
  assert.ok(close(wheelTargetScale(1.2, -0.5, false), 1.25), '트랙패드: 소수 칸, 격자 없이 연속');
  assert.equal(wheelTargetScale(1.2, 0, true), 1.2);
  assert.ok(close(wheelTargetScale(Number.NaN, -1, false), 1.3), '모르면 기본 1.2에서');
});

test('감쇠: 한 프레임에 남은 로그 거리의 0.36, 프레임 독립, 끝에서 목표에 붙는다', () => {
  const want = Math.exp(Math.log(2) + (Math.log(4) - Math.log(2)) * ZOOM_SCALE_ALPHA);
  assert.ok(close(advanceScale(2, 4, 1 / 60), want));
  // 30 Hz 한 번 ≈ 60 Hz 두 번 ≈ 120 Hz 네 번
  const a = advanceScale(2, 1, 1 / 30);
  const b = advanceScale(advanceScale(2, 1, 1 / 60), 1, 1 / 60);
  let c = 2;
  for (let i = 0; i < 4; i++) c = advanceScale(c, 1, 1 / 120);
  assert.ok(close(a, b) && close(b, c), `${a} ${b} ${c}`);
  // 1.0 → 1.1(휠 한 칸): 60 Hz로 몇 프레임에 닿는지 — Alt+2와 같은 ≈ 150 ms
  let s = 1;
  let frames = 0;
  while (s !== 1.1) {
    s = advanceScale(s, 1.1, 1 / 60);
    frames++;
    assert.ok(frames < 60);
  }
  assert.ok(frames >= 7 && frames <= 11, `${frames} 프레임`);
  assert.equal(advanceScale(1.1, 1.1, 1 / 60), 1.1);
  assert.equal(advanceScale(1.1, 1.1 * Math.exp(ZOOM_SCALE_SNAP / 2), 1 / 60), 1.1 * Math.exp(ZOOM_SCALE_SNAP / 2), '0.2% 안이면 붙는다');
  assert.equal(advanceScale(2, 4, 0), 2, 'dt 0 = 그대로');
  assert.ok(close(advanceScale(2, 4, 10), advanceScale(2, 4, ZOOM_MAX_DT_SEC)), '긴 멈춤 뒤에도 0.25초 몫만');
});

test('감쇠 + 커서 고정점: 움직이는 내내 커서 아래 문서 점이 제자리', () => {
  const viewport = { w: 1920, h: 1080 };
  const doc = { w: 1920, h: 1080 };
  const cursor = { x: 1300, y: 300 };
  let view = { s: 1.5, tx: -200, ty: -100 };
  const before = viewToDoc(cursor.x, cursor.y, view);
  const target = 3;
  for (let i = 0; i < 40 && view.s !== target; i++) {
    view = zoomAt(view, advanceScale(view.s, target, 1 / 60), cursor, viewport, doc);
    const at = viewToDoc(cursor.x, cursor.y, view);
    assert.ok(close(at.dx, before.dx, 1e-6) && close(at.dy, before.dy, 1e-6), `${i}: ${JSON.stringify(at)}`);
  }
  assert.equal(view.s, target);
});
