import test from 'node:test';
import assert from 'node:assert/strict';
import {
  DEADBAND_HIGH_PX_S,
  DEADBAND_LOW_PX_S,
  DEFAULT_FRAME_MS,
  FRAME_MS_MAX,
  FRAME_MS_MIN,
  PREDICT_MAX_MS,
  PRESENT_LEAD_FRAMES,
  SAMPLE_AGE_MAX_MS,
  STALE_AFTER_MS,
  VELOCITY_MAX_GAP_MS,
  clampPredicted,
  createCursorMotion,
  cursorMotionActive,
  nextFrameMs,
  predictCursor,
  predictLeadFrames,
  pushCursorSample,
  resetCursorMotion,
  sameViewport,
  snapToDevicePixel,
} from './zoomHudMotion.js';
import { zoomHudStructureEqual } from './zoomHud.js';

const WALL0 = 1_765_000_000_000; // epoch ms(임의)
const close = (a, b, eps = 1e-6) => Math.abs(a - b) <= eps;

/**
 * 표본을 차례로 넣는다. 각 표본은 Rust 시각 t(WALL0 기준 ms)에 읽혀 `delay` ms 뒤 도착한다.
 * 단조 시계는 벽시계와 같은 속도로 흐르고 원점만 다르다(MONO0).
 */
const MONO0 = 5000;
function feed(m, samples, delay = 6) {
  for (const s of samples) {
    const wall = WALL0 + s.t + delay;
    pushCursorSample(m, s.x, s.y, WALL0 + s.t, MONO0 + s.t + delay, wall);
  }
  return m;
}

test('시각 없는 표본(가짜 클라이언트·골든)은 외삽하지 않고 받은 자리 그대로다', () => {
  const m = createCursorMotion();
  assert.equal(predictCursor(m, 0, 16), null, '표본 전에는 그릴 자리 없음');
  pushCursorSample(m, 140, 100, undefined, 10, Date.now());
  pushCursorSample(m, 180, 100, null, 26, Date.now());
  assert.deepEqual(predictCursor(m, 40, 16), { x: 180, y: 100 });
  assert.equal(cursorMotionActive(m, 40), false, 'rAF를 돌리지 않는다');
  pushCursorSample(m, 200, 120, 0, 42, Date.now());
  assert.deepEqual(predictCursor(m, 60, 16), { x: 200, y: 120 }, 'sampleT=0 = 모름');
});

test('등속 이동은 표본 나이 + 표시 지연만큼 앞으로 외삽해 실제 커서 자리와 맞춘다', () => {
  const m = createCursorMotion();
  // 1000 px/s 로 오른쪽(16 ms마다 16 px), 6 ms 늦게 도착
  feed(m, [
    { x: 100, y: 50, t: 0 },
    { x: 116, y: 50, t: 16 },
    { x: 132, y: 50, t: 32 },
  ]);
  assert.ok(close(m.vx, 1000) && m.vy === 0, `${m.vx}, ${m.vy}`);
  // rAF 시각 = 마지막 도착 + 4 ms, 표시까지 16 ms → 표본에서 6 + 4 + 16 = 26 ms 앞 = 26 px
  const now = MONO0 + 32 + 6 + 4;
  const p = predictCursor(m, now, 16);
  assert.ok(close(p.x, 132 + 26) && close(p.y, 50), JSON.stringify(p));
  // 그때 실제 커서 = 1000 px/s × (32 + 26) ms 지점
  assert.ok(close(p.x, 100 + (32 + 26)), '실제 커서와 0 px 차');
  assert.equal(cursorMotionActive(m, now), true);
});

for (const [hz, speed] of [[60, 2000], [144, 4000]]) {
  test(`등속 ${speed} px/s, ${hz} Hz에서 표시 위치 오차 p95는 3 px 이하다`, () => {
    const frame = 1000 / hz;
    const errors = [];
    // rAF 위상을 한 틱에 고르게 분포시킨다. 표본은 읽은 뒤 4 ms에 도착한다.
    for (let phase = 0; phase < 64; phase++) {
      const m = createCursorMotion();
      for (let tick = 0; tick < 5; tick++) {
        const t = tick * frame;
        feed(m, [{ x: Math.round(speed * t / 1000), y: 100, t }], 4);
      }
      const raf = 4 * frame + 4 + frame * phase / 64;
      const display = predictCursor(m, MONO0 + raf, frame, frame);
      errors.push(Math.abs(display.x - speed * (raf + frame) / 1000));
    }
    errors.sort((a, b) => a - b);
    const p95 = errors[Math.ceil(errors.length * 0.95) - 1];
    assert.ok(p95 <= 3, `p95 = ${p95.toFixed(2)} px`);
  });
}

test('멈춤 통지 8 ms 뒤 재개하면 마지막 이동 기준 속도 오차가 10% 이하다', () => {
  const m = createCursorMotion();
  feed(m, [
    { x: 0, y: 0, t: 0 }, { x: 32, y: 0, t: 16 }, { x: 64, y: 0, t: 32 },
    { x: 64, y: 0, t: 40 }, { x: 96, y: 0, t: 48 },
  ]);
  assert.ok(Math.abs(m.vx - 2000) <= 200, `재개 속도 ${m.vx}`);
});

test('정지 표본의 ±1 px 노이즈에 표시 보정이 장치 픽셀을 더하지 않는다', () => {
  for (const hz of [60, 144, 240]) {
    const frame = 1000 / hz;
    const m = createCursorMotion();
    for (let i = 0; i < 12; i++) {
      const t = i * frame;
      const x = i % 2 ? 101 : 99;
      feed(m, [{ x, y: 50, t }], 4);
      const p = predictCursor(m, MONO0 + t + 4, frame, frame);
      for (const dpr of [1, 1.25, 1.5, 2]) {
        assert.equal(snapToDevicePixel(p.x, dpr), snapToDevicePixel(x, dpr), `${hz} Hz, DPR ${dpr}`);
      }
    }
  }
});

test('빠른 방향 전환은 최근 이동 구간을 따라간다', () => {
  const m = feed(createCursorMotion(), [
    { x: 0, y: 0, t: 0 }, { x: 48, y: 0, t: 16 }, { x: 48, y: 48, t: 32 },
  ]);
  assert.ok(m.vx < 1000 && m.vy > 2000, `방향 전환 직후 ${m.vx}, ${m.vy}`);
});

test('표본이 프레임과 어긋나게(틱 ≠ VSync) 와도 그린 자리는 시간에 대해 연속이다(버벅임 없음)', () => {
  const m = createCursorMotion();
  feed(m, [
    { x: 0, y: 0, t: 0 },
    { x: 16, y: 0, t: 16 },
  ]);
  // 다음 표본 없이 두 프레임(16.7 ms 간격)이 지나도 자리는 계속 앞으로 간다
  const f1 = predictCursor(m, MONO0 + 16 + 6 + 1, 0);
  const f2 = predictCursor(m, MONO0 + 16 + 6 + 1 + 16.7, 0);
  assert.ok(f2.x > f1.x, `${f1.x} → ${f2.x}`);
  assert.ok(close(f2.x - f1.x, 16.7, 1e-6), '프레임 간 이동 = 속도 × 프레임 간격');
  // 늦게 도착한 다음 표본(32 ms 시점)도 같은 직선 위면 자리가 튀지 않는다
  feed(m, [{ x: 32, y: 0, t: 32 }], 14);
  const f3 = predictCursor(m, MONO0 + 32 + 14 + 1, 0);
  assert.ok(close(f3.x, 32 + 15, 1e-6), JSON.stringify(f3));
});

test('멈춤 표본(같은 자리·새 시각)이 오면 넘침 없이 그 자리에 선다', () => {
  const m = createCursorMotion();
  feed(m, [
    { x: 0, y: 0, t: 0 },
    { x: 20, y: 10, t: 16 },
    { x: 40, y: 20, t: 32 },
    { x: 40, y: 20, t: 48 },
  ]);
  assert.equal(m.vx, 0);
  assert.equal(m.vy, 0);
  assert.deepEqual(predictCursor(m, MONO0 + 60, 16), { x: 40, y: 20 });
  assert.equal(cursorMotionActive(m, MONO0 + 60), false, '멈추면 rAF도 멈춘다');
});

test('새 표본이 오래 없으면(멈춤 표본이 늦거나 빠짐) 마지막 표본 자리로 돌아가고 rAF를 멈춘다', () => {
  const m = createCursorMotion();
  feed(m, [
    { x: 0, y: 0, t: 0 },
    { x: 16, y: 0, t: 16 },
  ]);
  const arrived = MONO0 + 16 + 6;
  assert.equal(cursorMotionActive(m, arrived + STALE_AFTER_MS), true);
  assert.deepEqual(predictCursor(m, arrived + STALE_AFTER_MS + 1, 16), { x: 16, y: 0 });
  assert.equal(cursorMotionActive(m, arrived + STALE_AFTER_MS + 1), false);
});

test('외삽은 시간·거리 상한을 넘지 않는다', () => {
  const m = createCursorMotion();
  // 매우 빠른 이동(5000 px/s)
  feed(m, [
    { x: 0, y: 0, t: 0 },
    { x: 80, y: 0, t: 16 },
  ]);
  const p = predictCursor(m, MONO0 + 16 + 6 + 30, 40);
  assert.ok(close(p.x - 80, 40), `거리 상한 ${p.x - 80}`);
  const n = createCursorMotion();
  feed(n, [
    { x: 0, y: 0, t: 0 },
    { x: 16, y: 12, t: 16 }, // 1250 px/s -> gain = 1
  ]);
  // explicit large frameMs=40 so maxMs = PREDICT_MAX_MS(50)
  const q = predictCursor(n, MONO0 + 16 + 6 + 40, 40, 40);
  const moved = Math.hypot(q.x - 16, q.y - 12);
  assert.ok(close(moved, (1250 * PREDICT_MAX_MS) / 1000, 1e-6), `거리 상한 ${moved}`);

  const n2 = createCursorMotion();
  feed(n2, [
    { x: 0, y: 0, t: 0 },
    { x: 8, y: 6, t: 16 }, // 625 px/s (>= 600 -> gain = 1)
  ]);
  const q2 = predictCursor(n2, MONO0 + 16 + 6 + 40, 40, 40);
  const moved2 = Math.hypot(q2.x - 8, q2.y - 6);
  assert.ok(close(moved2, (625 * PREDICT_MAX_MS) / 1000, 1e-6), `시간 상한 ${moved2}`);
});

test('표본 사이가 너무 길면(멈췄다 다시 움직임) 첫 표본에서는 속도를 추정하지 않는다', () => {
  const m = createCursorMotion();
  feed(m, [
    { x: 0, y: 0, t: 0 },
    { x: 50, y: 0, t: VELOCITY_MAX_GAP_MS + 30 },
  ]);
  assert.equal(m.vx, 0);
  assert.deepEqual(predictCursor(m, MONO0 + VELOCITY_MAX_GAP_MS + 40, 16), { x: 50, y: 0 });
  feed(m, [{ x: 66, y: 0, t: VELOCITY_MAX_GAP_MS + 46 }]);
  assert.ok(close(m.vx, 1000), '두 번째 표본부터 속도');
});

test('속도는 최소제곱으로 추종하고 방향 반전 때는 블렌드를 생략한다', () => {
  const m = createCursorMotion();
  feed(m, [
    { x: 0, y: 0, t: 0 },
    { x: 16, y: 0, t: 16 }, // +1000
    { x: 16, y: 16, t: 32 }, // 아래로 +1000 (90도 꺾임)
  ]);
  assert.ok(close(m.vx, 2000 / 9) && close(m.vy, 7000 / 9), `${m.vx}, ${m.vy}`);

  // 180도 방향 반전: 이전 x 관성 없이 즉시 반대 속도로 전환
  feed(m, [{ x: 0, y: 16, t: 48 }]);
  assert.ok(close(m.vx, -1000) && close(m.vy, 0), `반전 바이패스 ${m.vx}, ${m.vy}`);
});

test('C2: 저속 계단 입력에서 출력이 단조 증가한다(역방향 0.25 px 초과 0회)', () => {
  const m = createCursorMotion();
  let t = 0;
  let x = 100;
  let lastPredX = 100;
  let backwardViolations = 0;
  // 144 Hz(≈ 6.94 ms)마다 간헐 1 px 이동 (~144 px/s 이하 및 ~200 px/s 저속 혼합)
  for (let tick = 0; tick < 60; tick++) {
    t += 7;
    if (tick % 2 === 1) x += 1;
    // Rust 디바운스 후 이동 시점이나 저속 구간의 표본 입력
    if (tick === 0 || tick % 2 === 1) {
      pushCursorSample(m, x, 200, WALL0 + t, MONO0 + t + 4, WALL0 + t + 4);
    }
    const p1 = predictCursor(m, MONO0 + t + 6, 7, 7);
    assert.ok(p1);
    if (p1.x < lastPredX - 0.25) backwardViolations += 1;
    lastPredX = p1.x;
    // 멈춤 표본 직후에도 큰 역행이 없어야 함
    if (tick === 20) {
      pushCursorSample(m, x, 200, WALL0 + t + 28, MONO0 + t + 32, WALL0 + t + 32);
      const pStop = predictCursor(m, MONO0 + t + 34, 7, 7);
      if (pStop.x < x - 0.25) backwardViolations += 1;
    }
  }
  assert.equal(backwardViolations, 0, '저속 계단 입력 역방향 튐 0회');
  assert.ok(DEADBAND_LOW_PX_S === 150 && DEADBAND_HIGH_PX_S === 600);
});

test('빠른 이동 뒤 첫 프레임은 96 px, 다음 표본이 늦으면 40 px를 넘지 않고 멈춤 표본에서 수렴한다', () => {
  const m = createCursorMotion();
  feed(m, [
    { x: 0, y: 0, t: 0 },
    { x: 64, y: 0, t: 16 },
    { x: 128, y: 0, t: 32 },
  ]);
  const p = predictCursor(m, MONO0 + 32 + 12, 16.67, 16.67);
  assert.equal(p.x - 128, 96);
  const late = predictCursor(m, MONO0 + 32 + 36, 16.67, 16.67);
  assert.equal(late.x - 128, 40);
  feed(m, [{ x: 128, y: 0, t: 60 }]);
  assert.deepEqual(predictCursor(m, MONO0 + 68, 16.67, 16.67), { x: 128, y: 0 });
});

test('C2: 같은 sampleT·좌표 재전송(미니맵·설정 패킷)은 속도를 보존하고, DPR 픽셀 스냅이 정확하다', () => {
  const m = createCursorMotion();
  feed(m, [
    { x: 0, y: 0, t: 0 },
    { x: 16, y: 0, t: 16 },
  ]);
  const vxBefore = m.vx;
  pushCursorSample(m, 16, 0, WALL0 + 16, MONO0 + 25, WALL0 + 25);
  assert.equal(m.vx, vxBefore);
  assert.equal(snapToDevicePixel(100.3, 1), 100);
  assert.equal(snapToDevicePixel(100.3, 1.5), Math.round(100.3 * 1.5) / 1.5);
  assert.equal(snapToDevicePixel(100.7, 2), 100.5);
});

test('시계가 어긋나 표본 나이가 음수·과대여도 범위 안으로 자른다', () => {
  const m = createCursorMotion();
  // 미래 시각(웹뷰 시계가 느림) → 나이 0
  pushCursorSample(m, 10, 10, WALL0 + 500, 100, WALL0);
  assert.equal(m.at, 100);
  // 아주 오래된 시각 → 나이 상한
  pushCursorSample(m, 12, 10, WALL0 - 10_000, 200, WALL0);
  assert.equal(m.at, 200 - SAMPLE_AGE_MAX_MS);
});

test('초기화하면 표본이 없다', () => {
  const m = feed(createCursorMotion(), [
    { x: 1, y: 1, t: 0 },
    { x: 9, y: 1, t: 16 },
  ]);
  resetCursorMotion(m);
  assert.equal(predictCursor(m, 0, 0), null);
  assert.equal(cursorMotionActive(m, 0), false);
  pushCursorSample(m, NaN, 3, WALL0, 0, WALL0);
  assert.equal(m.has, false, '유한하지 않은 좌표는 버린다');
});

test('보상 기준: OS 커서·HUD 포인터는 표시 지연까지, 돋보기가 그린 확대 커서는 rAF 시각까지', () => {
  assert.equal(predictLeadFrames(null), 0);
  assert.equal(predictLeadFrames({ follow: 'pointer' }), PRESENT_LEAD_FRAMES);
  assert.equal(predictLeadFrames({}), PRESENT_LEAD_FRAMES, '옛 페이로드(follow 없음) = 마우스 위치대로');
  assert.equal(predictLeadFrames({ follow: 'smooth' }), 0);
  assert.equal(predictLeadFrames({ follow: 'instant' }), 0);
  assert.equal(predictLeadFrames({ follow: 'smooth', renderPointer: true }), PRESENT_LEAD_FRAMES, 'Windows HUD 1× 포인터');
  assert.equal(predictLeadFrames({ follow: 'instant', locked: true }), PRESENT_LEAD_FRAMES, '고정 = 진짜 커서');
});

test('화면 주사 간격 추정은 rAF 간격을 따라가고 건너뛴 프레임·이상값은 무시한다', () => {
  let f = DEFAULT_FRAME_MS;
  for (let i = 0; i < 60; i++) f = nextFrameMs(f, 1000 / 120);
  assert.ok(Math.abs(f - 1000 / 120) < 0.1, `${f}`);
  assert.equal(nextFrameMs(f, f * 2), f, '건너뛴 프레임(2배)은 무시');
  assert.equal(nextFrameMs(f, 0.5), f, '너무 짧은 간격 무시');
  assert.equal(nextFrameMs(f, NaN), f);
  assert.equal(nextFrameMs(NaN, NaN), DEFAULT_FRAME_MS);
  assert.ok(nextFrameMs(FRAME_MS_MIN, FRAME_MS_MIN * 0.8) >= FRAME_MS_MIN);
  assert.ok(nextFrameMs(FRAME_MS_MAX, FRAME_MS_MAX * 1.5) <= FRAME_MS_MAX);
});

test('외삽 자리는 창 안에 가두되, 표본이 창 밖이면 표본 자리는 바꾸지 않는다', () => {
  assert.deepEqual(clampPredicted({ x: 330, y: -5 }, { x: 315, y: 2 }, 320, 220), { x: 320, y: 0 });
  assert.deepEqual(clampPredicted({ x: 50, y: 60 }, { x: 40, y: 50 }, 320, 220), { x: 50, y: 60 });
  assert.deepEqual(clampPredicted({ x: 400, y: 10 }, { x: 400, y: 10 }, 320, 220), { x: 400, y: 10 }, '표본 자체가 밖');
  assert.deepEqual(clampPredicted({ x: 5, y: 5 }, { x: 5, y: 5 }, 0, 0), { x: 5, y: 5 }, '창 크기 모름');
});

test('위치 지도 사각형 값 비교', () => {
  assert.equal(sameViewport(null, null), true);
  assert.equal(sameViewport({ x: 0, y: 0, w: 1, h: 1 }, null), false);
  assert.equal(sameViewport({ x: 0.1, y: 0.2, w: 0.5, h: 0.5 }, { x: 0.1, y: 0.2, w: 0.5, h: 0.5 }), true);
  assert.equal(sameViewport({ x: 0.1, y: 0.2, w: 0.5, h: 0.5 }, { x: 0.1, y: 0.21, w: 0.5, h: 0.5 }), false);
});

test('HUD 구조 비교는 커서 자리·지도·배율 실수·표본 시각을 보지 않고 모양·글자·보임만 본다', () => {
  const a = {
    session: 3,
    monitorId: 0,
    monitorLabel: '모니터 1',
    scale: 2,
    scaleLabel: '×2.0',
    viewport: { x: 0, y: 0.03, w: 0.5, h: 0.5 },
    cursorCss: { x: 801, y: 541 },
    cursorStyle: 'brackets',
    renderPointer: false,
    showMinimap: true,
    locked: false,
    sampleT: WALL0,
    follow: 'pointer',
  };
  const moved = { ...a, cursorCss: { x: 900, y: 600 }, viewport: { x: 0.1, y: 0.1, w: 0.5, h: 0.5 }, scale: 2.0003, sampleT: WALL0 + 16 };
  assert.equal(zoomHudStructureEqual(a, moved), true);
  assert.equal(zoomHudStructureEqual(a, a), true);
  assert.equal(zoomHudStructureEqual(null, a), false);
  assert.equal(zoomHudStructureEqual(a, null), false);
  for (const [k, v] of [
    ['session', 4],
    ['monitorId', 1],
    ['monitorLabel', '모니터 2'],
    ['scaleLabel', '×2.1'],
    ['cursorStyle', 'pill'],
    ['renderPointer', true],
    ['showMinimap', false],
    ['locked', true],
    ['follow', 'smooth'],
    ['cursorCss', undefined],
  ]) {
    assert.equal(zoomHudStructureEqual(a, { ...a, [k]: v }), false, k);
  }
  assert.equal(zoomHudStructureEqual(a, { ...a, cursorStyle: 'halo' }), true, '정규화 뒤 같은 스타일(brackets)');
});
