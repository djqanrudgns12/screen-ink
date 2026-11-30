import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import {
  DRAG_SLOP,
  GRAB_LOGICAL,
  RELEASE_LOGICAL,
  GRIP_LOGICAL,
  snapPoint,
  rectBetweenClamped,
  gripAt,
  adjustRect,
  createCaptureSyncController,
  createSyncMetricsCollector,
} from './captureSync.js';

const THIS_DIR = dirname(fileURLToPath(import.meta.url));
const GOLDEN_PATH = resolve(THIS_DIR, '../../../../../crates/ink-domain/tests/fixtures/capture_sync_golden.json');

test('JS 순수 자석·클램프·조정 모델이 Rust 공유 Golden Fixture와 100% 일치한다', () => {
  const golden = JSON.parse(readFileSync(GOLDEN_PATH, 'utf8'));

  assert.equal(DRAG_SLOP, golden.constants.DRAG_SLOP);
  assert.equal(GRAB_LOGICAL, golden.constants.GRAB_LOGICAL);
  assert.equal(RELEASE_LOGICAL, golden.constants.RELEASE_LOGICAL);
  assert.equal(GRIP_LOGICAL, golden.constants.GRIP_LOGICAL);

  for (const seq of golden.snapSequences) {
    const state = { x: null, y: null };
    for (let i = 0; i < seq.steps.length; i += 1) {
      const step = seq.steps[i];
      const out = snapPoint(step.p, seq.edges, step.scale, state);
      assert.deepEqual(out, step.out, `${seq.name} step ${i} out`);
      assert.deepEqual(state, step.snap, `${seq.name} step ${i} snap`);
    }
  }

  for (let i = 0; i < golden.rectBetweenClamped.length; i += 1) {
    const c = golden.rectBetweenClamped[i];
    assert.deepEqual(rectBetweenClamped(c.a, c.b, c.bounds), c.expected, `rectBetweenClamped #${i}`);
  }

  for (let i = 0; i < golden.gripAt.length; i += 1) {
    const c = golden.gripAt[i];
    assert.deepEqual(gripAt(c.rect, c.p, c.tol), c.expected, `gripAt #${i}`);
  }

  for (let i = 0; i < golden.adjustRect.length; i += 1) {
    const c = golden.adjustRect[i];
    assert.deepEqual(adjustRect(c.base, c.grip, c.from, c.to, c.bounds), c.expected, `adjustRect #${i}`);
  }
});

test('고속 coalesced 드래그·역방향 축소·모서리 반전·Alt 전환·구 seq 폐기 시뮬레이션', async () => {
  const sent = [];
  let resolveSlow = null;
  let fakeNow = 100;
  const monitors = [
    { id: 0, bounds: { x: 0, y: 0, w: 1920, h: 1080 }, scale: 1 },
    { id: 1, bounds: { x: 1920, y: 0, w: 2560, h: 1440 }, scale: 1.5 },
  ];
  const ctrl = createCaptureSyncController({
    nowMs: () => fakeNow,
    sendInput(input) {
      sent.push(input);
      if (input.type === 'moveBatch' && sent.filter((x) => x.type === 'moveBatch').length === 1) {
        return new Promise((r) => {
          resolveSlow = r;
        });
      }
      return Promise.resolve();
    },
  });

  ctrl.resetSession({ session: 7, monitors, ownerMonitor: monitors[0] });
  ctrl.onPointerDown({ x: 200, y: 200 }, 0, false);

  // 제스처 문맥 도착(창 경계 x=100, x=500)
  ctrl.onServerGesture({
    session: 7,
    gestureId: 1,
    baseSeq: 1,
    mode: 'armed',
    down: { x: 200, y: 200 },
    anchor: { x: 200, y: 200 },
    edges: { xs: [0, 100, 500, 1920], ys: [0, 100, 400, 1080] },
    snapState: { x: null, y: null },
    virtualBounds: { x: 0, y: 0, w: 4480, h: 1440 },
  });

  // coalesced 표본에 이탈(513) → 재진입(510: 미흡착) → 재흡착(508) → 모서리 반전(120, 120)을 순서 보존 전송
  ctrl.onPointerMoveSamples(
    [
      { x: 506, y: 396 },
      { x: 513, y: 400 },
      { x: 510, y: 400 },
    ],
    false,
  );
  // in-flight 중에 추가 이동(대기 묶음에 순서대로 누적)
  ctrl.onPointerMoveSamples([{ x: 120, y: 120 }], false);

  // 반전 후 사각형이 (120, 120, 80, 80)으로 즉시 낙관적 반영(70ms 지연 0)
  assert.deepEqual(ctrl.currentView.rect, { x: 120, y: 120, w: 80, h: 80 });

  // Alt 누름 시 자석 해제 즉시 반영
  ctrl.onAltChange(true);
  assert.equal(ctrl.currentView.magnet, false);
  ctrl.onAltChange(false);

  // 다른 세션·구 seq 응답은 폐기되어야 한다
  ctrl.onServerView({ session: 6, seq: 99, phase: 'drag', rect: { x: 0, y: 0, w: 10, h: 10 } });
  ctrl.onServerView({
    session: 7,
    gestureId: 1,
    seq: 3,
    phase: 'drag',
    rect: { x: 200, y: 200, w: 300, h: 200 },
    guides: [],
    magnet: true,
    path: [],
    level: -1,
    cursorIncluded: false,
    help: false,
    snapState: { x: null, y: null },
  });
  ctrl.onServerView({
    session: 7,
    gestureId: 1,
    seq: 2, // 구 seq!
    phase: 'drag',
    rect: { x: 200, y: 200, w: 999, h: 999 },
    guides: [],
    magnet: true,
    path: [],
    level: -1,
    cursorIncluded: false,
    help: false,
  });
  assert.equal(ctrl.currentView.rect.w, 80, '구 seq 회귀 없이 최신 tail replay가 유지된다');
  assert.equal(ctrl.metrics.summary().staleSeqDiscarded, 1);

  // 소유 모니터 밖으로 나가면 소유 창 DPI 외삽 중단
  ctrl.onPointerMoveSamples([{ x: 2100, y: 500, inside: false }], false);
  assert.equal(ctrl.currentView.session, 7);

  // 첫 in-flight 배치가 끝나면 대기 중이던 배치도 순서대로 플러시
  await new Promise((r) => setTimeout(r, 0));
  assert.ok(resolveSlow, 'first batch must be in-flight');
  resolveSlow();
  await new Promise((r) => setTimeout(r, 0));

  ctrl.onPointerUp({ x: 1920, y: 500 }, 0, false);
  await ctrl.flush();
  assert.ok(sent.find((i) => i.type === 'gestureDown'));
  const upInput = sent.find((i) => i.type === 'gestureUp');
  assert.ok(upInput);
  assert.equal(ctrl.metrics.summary().batchesSent >= 1, true);
  // M-CAP-SYNC 메트릭에는 좌표/제목/이미지가 전혀 없다
  const jsonStr = JSON.stringify(ctrl.metrics.summary());
  assert.equal(jsonStr.includes('bounds'), false);
  assert.equal(jsonStr.includes('title'), false);
});

test('in-flight hover CaptureView(seq < downSeq)가 활성 낙관적 드래그를 지우지 않는다', async () => {
  const sent = [];
  const ctrl = createCaptureSyncController({
    sendInput: (x) => sent.push(x),
  });
  const mon = { id: 0, bounds: { x: 0, y: 0, w: 1920, h: 1080 }, scale: 1 };
  ctrl.resetSession({ session: 9, monitors: [mon], ownerMonitor: mon });
  ctrl.onPointerMoveSamples([{ x: 150, y: 150 }], false); // seq 1 (hover)
  ctrl.onPointerDown({ x: 200, y: 200 }, 0, false); // downSeq 2
  ctrl.onPointerMoveSamples([{ x: 320, y: 340 }], false); // seq 3 (drag)
  assert.equal(ctrl.currentView.phase, 'drag');
  assert.deepEqual(ctrl.currentView.rect, { x: 200, y: 200, w: 120, h: 140 });

  // 늦게 도착한 누름 이전 hover 응답(seq 1)
  ctrl.onServerView({
    session: 9,
    seq: 1,
    phase: 'hover',
    rect: { x: 0, y: 0, w: 1920, h: 1080 },
    guides: [],
    magnet: true,
    path: ['Screen'],
    level: 0,
    cursorIncluded: false,
    help: false,
  });

  // 활성 드래그와 미응답 꼬리가 그대로 살아있어야 한다
  assert.equal(ctrl.activeGestureId, 1);
  assert.equal(ctrl.currentView.phase, 'drag');
  assert.deepEqual(ctrl.currentView.rect, { x: 200, y: 200, w: 120, h: 140 });
});

test('pointercancel/lostpointercapture 시 제스처가 안전히 닫히고 취소 장벽이 나간다', async () => {
  const sent = [];
  const ctrl = createCaptureSyncController({
    sendInput: (x) => sent.push(x),
  });
  const mon = { id: 0, bounds: { x: 0, y: 0, w: 1920, h: 1080 }, scale: 1 };
  ctrl.resetSession({ session: 3, monitors: [mon], ownerMonitor: mon });
  ctrl.onPointerDown({ x: 100, y: 100 }, 0, false);
  ctrl.onPointerMoveSamples([{ x: 300, y: 300 }], false);
  assert.equal(ctrl.activeGestureId, 1);
  ctrl.onPointerCancelOrLost();
  assert.equal(ctrl.activeGestureId, 0);
  await ctrl.flush();
  assert.deepEqual(sent[sent.length - 1], { type: 'cancelGesture', gestureId: 1 });
});
