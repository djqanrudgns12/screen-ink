import test from 'node:test';
import { createFakeClient } from '@screen-ink/client/fake';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import {
  DRAG_SLOP,
  GRAB_LOGICAL,
  RELEASE_LOGICAL,
  GRIP_LOGICAL,
  SPAN_PAD_LOGICAL,
  FAST_STEP_LOGICAL,
  dragSlopPx,
  snapPoint,
  snapPointSpatial,
  rectBetweenClamped,
  gripAt,
  adjustRect,
  adjustRectExt,
  visualSignatureOf,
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
  assert.equal(SPAN_PAD_LOGICAL, golden.constants.SPAN_PAD_LOGICAL);
  assert.equal(FAST_STEP_LOGICAL, golden.constants.FAST_STEP_LOGICAL);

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

  for (const seq of golden.spatialSnapSequences) {
    const state = { x: null, y: null };
    for (let i = 0; i < seq.steps.length; i += 1) {
      const step = seq.steps[i];
      const out = snapPointSpatial(step.p, step.spanX, step.spanY, seq.edges, step.scale, step.allowNewGrab, state);
      assert.deepEqual(out, step.out, `${seq.name} step ${i} out`);
      assert.deepEqual(state, step.snap, `${seq.name} step ${i} snap`);
    }
  }

  for (let i = 0; i < golden.adjustRectShift.length; i += 1) {
    const c = golden.adjustRectShift[i];
    assert.deepEqual(adjustRectExt(c.base, c.grip, c.from, c.to, c.bounds, true), c.expected, `adjustRectShift #${i}`);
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
  const { order, ...cancel } = sent.at(-1);
  assert.deepEqual(cancel, { type: 'cancelGesture', gestureId: 1 });
  assert.equal(order.pressId, sent[0].order.pressId);
  assert.deepEqual(order, { session: 3, monitorId: 0, serial: 3, pressId: 2 ** 32 + 1 });
});

test('듀얼 모니터 gestureSeq 동기화·승격 재전송·정상 pointerup 후 lostpointercapture 무시를 검증한다', async () => {
  const sentA = [];
  const sentB = [];
  const monA = { id: 0, bounds: { x: 0, y: 0, w: 1920, h: 1080 }, scale: 1 };
  const monB = { id: 1, bounds: { x: 1920, y: 0, w: 1920, h: 1080 }, scale: 1 };
  const monitors = [monA, monB];

  const ctrlA = createCaptureSyncController({ sendInput: (x) => sentA.push(x) });
  const ctrlB = createCaptureSyncController({ sendInput: (x) => sentB.push(x) });
  ctrlA.resetSession({ session: 12, monitors, ownerMonitor: monA });
  ctrlB.resetSession({ session: 12, monitors, ownerMonitor: monB });

  // A에서 제스처 3회 완료 → 서버가 gestureSeq: 3 방송
  for (let g = 1; g <= 3; g++) {
    ctrlA.onPointerDown({ x: 100, y: 100 }, 0, false);
    ctrlA.onPointerUp({ x: 300, y: 300 }, 0, false);
  }
  const viewFromServer = {
    session: 12,
    seq: 6,
    gestureSeq: 3,
    phase: 'hover',
    rect: { x: 1920, y: 0, w: 1920, h: 1080 },
    guides: [],
    magnet: true,
    path: ['Screen'],
    level: 0,
    cursorIncluded: false,
    help: false,
  };
  ctrlB.onServerView(viewFromServer);

  // B에서 비제스처 hover moveBatch는 gestureId 필드를 생략한다
  ctrlB.onPointerMoveSamples([{ x: 2100, y: 200 }], false);
  await ctrlB.flush();
  const hoverBatch = sentB.find((m) => m.type === 'moveBatch');
  assert.equal('gestureId' in hoverBatch, false);

  // B에서 pointerdown 시 gestureSeq=3 이후이므로 gestureId=4를 발급한다
  ctrlB.onPointerDown({ x: 2100, y: 200 }, 0, false);
  assert.equal(ctrlB.activeGestureId, 4);

  // 정상 pointerup 이후 active=null 상태에서 onPointerCancelOrLost가 와도 cancelGesture를 보내지 않는다
  ctrlB.onPointerMoveSamples([{ x: 2400, y: 400 }], false);
  ctrlB.onPointerUp({ x: 2400, y: 400 }, 0, false);
  ctrlB.onServerView({ ...viewFromServer, seq: 9, gestureId: 4, gestureSeq: 4, phase: 'confirmed', rect: { x: 2100, y: 200, w: 300, h: 200 } });
  await ctrlB.flush();
  const beforeLostCount = sentB.length;
  ctrlB.onPointerCancelOrLost();
  await ctrlB.flush();
  assert.equal(sentB.length, beforeLostCount, '정상 pointerup 뒤 lostpointercapture는 cancelGesture 0건');

  // 레이스 시나리오: stale gestureId=1로 누르고 이동한 상태에서 서버가 gestureId=5 승격 + baseSeq=1 전달
  const sentRace = [];
  let blockMove = true;
  let releaseMove = null;
  const ctrlRace = createCaptureSyncController({
    sendInput(input) {
      sentRace.push(input);
      if (input.type === 'moveBatch' && blockMove) {
        return new Promise((r) => {
          releaseMove = r;
        });
      }
      return Promise.resolve();
    },
  });
  ctrlRace.resetSession({ session: 13, monitors, ownerMonitor: monB });
  ctrlRace.onPointerDown({ x: 2000, y: 200 }, 0, false); // seq=1, gid=1
  ctrlRace.onPointerMoveSamples([{ x: 2200, y: 350 }], false); // seq=2 (queued/acked)
  ctrlRace.onPointerMoveSamples([{ x: 2300, y: 450 }], false); // seq=3 (in-flight tail)
  ctrlRace.onServerGesture({
    session: 13,
    gestureId: 5,
    baseSeq: 2,
    mode: 'drag',
    down: { x: 2000, y: 200 },
    anchor: { x: 2000, y: 200 },
    edges: { xs: [1920, 3840], ys: [0, 1080], rects: [] },
    snapState: { x: null, y: null },
    virtualBounds: { x: 0, y: 0, w: 3840, h: 1080 },
  });
  blockMove = false;
  releaseMove?.();
  await new Promise((r) => setTimeout(r, 0));
  await ctrlRace.flush();
  assert.equal(ctrlRace.activeGestureId, 5);
  const reFlushed = sentRace.filter((m) => m.type === 'moveBatch' && m.gestureId === 5);
  assert.ok(reFlushed.length >= 1, '승격 후 미응답 꼬리(seq > baseSeq=2)가 새 gestureId로 재전송된다');
  assert.equal(reFlushed.every((b) => b.samples.every((s) => s.seq > 2)), true, '이미 서버가 처리한 seq<=2 표본은 재전송하지 않는다');
});

test('무효 에코 스킵 · Shift 코너 비율 고정 · 배치 경계 fastStreak 일관성 · M-CAP-SYNC v2 지표', () => {
  const sent = [];
  const mon = { id: 0, bounds: { x: 0, y: 0, w: 1920, h: 1080 }, scale: 1 };
  const ctrl = createCaptureSyncController({ sendInput: (x) => sent.push(x) });
  ctrl.resetSession({ session: 21, monitors: [mon], ownerMonitor: mon });

  const baseView = {
    session: 21,
    seq: 1,
    phase: 'confirmed',
    rect: { x: 200, y: 100, w: 400, h: 200 },
    guides: [],
    magnet: true,
    path: [],
    level: -1,
    cursorIncluded: false,
    help: false,
    annotTool: null,
    evidence: [],
  };
  assert.equal(ctrl.onServerView(baseView).visualChanged, true);
  assert.equal(ctrl.onServerView({ ...baseView, seq: 2 }).visualChanged, false, '동일 시각 상태 에코는 visualChanged=false');
  assert.notEqual(
    visualSignatureOf({ ...baseView, rect: { x: 201, y: 100, w: 400, h: 200 } }),
    visualSignatureOf(baseView),
  );

  // Confirmed 남동(BR) 모서리 잡고 Shift 비율 고정 드래그
  ctrl.onPointerDown({ x: 600, y: 300 }, 0, false, false);
  ctrl.onPointerMoveSamples([{ x: 800, y: 360 }], false, true);
  assert.deepEqual(ctrl.currentView.rect, { x: 200, y: 100, w: 600, h: 300 });
  ctrl.onShiftChange(false);
  assert.deepEqual(ctrl.currentView.rect, { x: 200, y: 100, w: 600, h: 260 });
  ctrl.onShiftChange(true);
  assert.deepEqual(ctrl.currentView.rect, { x: 200, y: 100, w: 600, h: 300 });

  // 빠른 이동 배치 경계 reconcile 시 fastStreak 유지 확인
  ctrl.onPointerUp({ x: 800, y: 400 }, 0, false, true);
  ctrl.onServerView({ ...baseView, seq: 5, phase: 'hover', rect: { x: 0, y: 0, w: 1920, h: 1080 } });
  ctrl.onPointerDown({ x: 100, y: 100 }, 0, false, false); // downSeq = 6
  ctrl.onServerGesture({
    session: 21,
    gestureId: 2,
    baseSeq: 6,
    mode: 'armed',
    down: { x: 100, y: 100 },
    anchor: { x: 100, y: 100 },
    edges: { xs: [0, 500, 1920], ys: [0, 1080], rects: [] },
    snapState: { x: null, y: null },
    virtualBounds: { x: 0, y: 0, w: 1920, h: 1080 },
  });
  // seq 7 (진입, w=100), seq 8 (fast=1, w=300), seq 9 (fast=2 → x=504 미흡착, w=404)
  ctrl.onPointerMoveSamples([{ x: 200, y: 200 }, { x: 400, y: 200 }], false, false);
  ctrl.onPointerMoveSamples([{ x: 504, y: 200 }], false, false);
  assert.equal(ctrl.currentView.rect.w, 404);
  // 서버가 seq=8까지 확인한 drag view를 내려보내도 serverFastStreak=1이 이어져 tail seq=9가 여전히 스냅 억제(404)를 유지한다
  ctrl.onServerView({
    session: 21,
    gestureId: 2,
    seq: 8,
    phase: 'drag',
    rect: { x: 100, y: 100, w: 300, h: 100 },
    guides: [],
    magnet: true,
    path: [],
    level: -1,
    cursorIncluded: false,
    help: false,
    snapState: { x: null, y: null },
  });
  assert.equal(ctrl.currentView.rect.w, 404);

  // M-CAP-SYNC v2 지표 + PII 0 검증
  const m = createSyncMetricsCollector();
  m.recordInputToPaint(2.0);
  m.recordEventToNextRaf(4.0);
  m.recordEventToNextRaf(8.0);
  m.recordDragFrameDelta(16.0);
  m.recordDragFrameDelta(30.0);
  m.recordRenderTask(1.5);
  const sum = m.summary();
  assert.equal(sum.eventToNextRafP50Ms, 4.0);
  assert.equal(sum.eventToNextRafP95Ms, 8.0);
  assert.equal(sum.jankRatio, 0.5);
  assert.equal(sum.renderTaskP95Ms, 1.5);
  const dump = JSON.stringify(sum);
  for (const forbidden of ['bounds', 'title', 'window', 'exe', 'path']) {
    assert.equal(dump.includes(forbidden), false);
  }
});

test('magnetEnabled=false이면 드래그·조정 중 자동 맞춤과 가이드가 꺼진다', () => {
  const sent = [];
  const mon = { id: 0, bounds: { x: 0, y: 0, w: 1920, h: 1080 }, work: { x: 0, y: 0, w: 1920, h: 1040 }, scale: 1 };
  const ctrl = createCaptureSyncController({
    sendInput(input) {
      sent.push(input);
    },
  });
  ctrl.resetSession({ session: 31, monitors: [mon], ownerMonitor: mon, magnetEnabled: false });
  ctrl.onPointerDown({ x: 200, y: 200 }, 0, false, false);
  ctrl.onServerGesture({
    session: 31,
    gestureId: 1,
    baseSeq: 1,
    mode: 'armed',
    down: { x: 200, y: 200 },
    edges: { xs: [500], ys: [400], rects: [{ x: 500, y: 100, w: 200, h: 300 }] },
    snapState: { x: null, y: null },
    virtualBounds: { x: 0, y: 0, w: 1920, h: 1080 },
    layoutVersion: 1,
  });
  ctrl.onPointerMoveSamples([{ x: 497, y: 397 }], false, false);
  assert.equal(ctrl.currentView.magnet, false);
  assert.deepEqual(ctrl.currentView.guides, []);
  assert.equal(ctrl.currentView.rect.x + ctrl.currentView.rect.w, 497);
});

test('viewSeq 역전 방어(0 호환) 및 onServerGesture의 active.mode 동기화', () => {
  const sent = [];
  const mon = { id: 0, bounds: { x: 0, y: 0, w: 1920, h: 1080 }, work: { x: 0, y: 0, w: 1920, h: 1040 }, scale: 1 };
  const ctrl = createCaptureSyncController({
    sendInput(input) {
      sent.push(input);
    },
  });
  const baseView = {
    session: 41,
    seq: 1,
    phase: 'confirmed',
    rect: { x: 100, y: 100, w: 300, h: 200 },
    guides: [],
    magnet: true,
    path: [],
    level: -1,
    cursorIncluded: false,
    help: false,
    snapState: { x: null, y: null },
  };
  ctrl.resetSession({ session: 41, monitors: [mon], ownerMonitor: mon });
  assert.equal(ctrl.onServerView({ ...baseView, viewSeq: 0 }).applied, true);
  assert.equal(ctrl.onServerView({ ...baseView, viewSeq: 0 }).applied, true);
  assert.equal(ctrl.onServerView({ ...baseView, viewSeq: 10 }).applied, true);
  assert.equal(ctrl.onServerView({ ...baseView, viewSeq: 9 }).applied, false);
  assert.equal(ctrl.onServerView({ ...baseView, viewSeq: 11 }).applied, true);

  // onServerGesture else 분기에서 unackedSamples=0이어도 active.mode가 armed -> drag로 동기화되어야 미소 이동·Alt 토글 시 로컬 예측이 동작한다
  ctrl.onPointerDown({ x: 200, y: 200 }, 0, false, false); // downSeq = 2
  ctrl.onServerGesture({
    session: 41,
    gestureId: 5,
    baseSeq: 2,
    mode: 'armed',
    down: { x: 200, y: 200 },
    anchor: { x: 200, y: 200 },
    edges: { xs: [204], ys: [], rects: [] },
    snapState: { x: null, y: null },
    virtualBounds: { x: 0, y: 0, w: 1920, h: 1080 },
  });
  // unackedSamples=0 상태에서 mode:'drag' 제스처 컨텍스트 수신
  ctrl.onServerGesture({
    session: 41,
    gestureId: 5,
    baseSeq: 2,
    mode: 'drag',
    down: { x: 200, y: 200 },
    anchor: { x: 200, y: 200 },
    edges: { xs: [204], ys: [], rects: [] },
    snapState: { x: null, y: null },
    virtualBounds: { x: 0, y: 0, w: 1920, h: 1080 },
  });
  ctrl.onPointerMoveSamples([{ x: 201, y: 200 }], false, false); // DRAG_SLOP 이내 이동도 이미 drag 모드라 즉시 자석 흡착(204) 예측
  assert.equal(ctrl.currentView.phase, 'drag');
  const wSnapped = ctrl.currentView.rect.w;
  ctrl.onAltChange(true);
  assert.notEqual(ctrl.currentView.rect.w, wSnapped, 'mode가 drag로 동기화되어 Alt 자석 해제가 즉시 반영되어야 함');
});

test('Confirmed 클릭 후 좀비 드래그·지연 gesture 부활·해제 직후 프레임 역행 차단 및 DPI 슬롭 정합', async () => {
  assert.equal(dragSlopPx(1), 4);
  assert.equal(dragSlopPx(1.25), 5);
  assert.equal(dragSlopPx(1.5), 6);
  assert.equal(dragSlopPx(2), 8);

  const sent = [];
  const mon = { id: 0, bounds: { x: 0, y: 0, w: 3840, h: 2160 }, scale: 2 };
  const ctrl = createCaptureSyncController({
    sendInput(input) {
      sent.push(input);
      return Promise.resolve();
    },
  });
  ctrl.resetSession({ session: 55, monitors: [mon], ownerMonitor: mon });
  const confirmedView = {
    session: 55,
    seq: 1,
    viewSeq: 1,
    phase: 'confirmed',
    rect: { x: 400, y: 300, w: 400, h: 300 },
    guides: [],
    magnet: true,
    path: [],
    level: -1,
    cursorIncluded: false,
    help: false,
    snapState: { x: null, y: null },
  };
  ctrl.onServerView(confirmedView);

  // 1) Confirmed 바깥 클릭 -> onPointerUp 즉시 active 종료 (Rust가 Effect::None 반환해도 좀비 드래그 없음)
  ctrl.onPointerDown({ x: 1200, y: 450 }, 0, false, false); // seq 2, gid 1
  assert.equal(ctrl.activeGestureId, 1);
  ctrl.onPointerUp({ x: 1200, y: 450 }, 0, false, false); // seq 3
  assert.equal(ctrl.activeGestureId, 0);
  assert.equal(ctrl.activeGrip, null);
  assert.equal(ctrl.isPendingRelease, false);

  // 버튼 뗀 뒤 크게 움직여도 새 드래그로 전환되지 않아야 함 + 뒤늦은 onServerGesture(gid=1)도 부활 차단
  ctrl.onServerGesture({
    session: 55,
    gestureId: 1,
    baseSeq: 2,
    mode: 'armed',
    down: { x: 1200, y: 450 },
    anchor: { x: 1200, y: 450 },
    edges: { xs: [0, 3840], ys: [0, 2160], rects: [] },
    snapState: { x: null, y: null },
    virtualBounds: { x: 0, y: 0, w: 3840, h: 2160 },
  });
  ctrl.onPointerMoveSamples([{ x: 1600, y: 700 }], false, false);
  assert.equal(ctrl.activeGestureId, 0);
  assert.equal(ctrl.currentView.phase, 'confirmed');
  assert.deepEqual(ctrl.currentView.rect, confirmedView.rect);

  // 2) Confirmed 내부 클릭 -> onPointerUp 후 마우스 이동 시 좀비 Move 없음
  ctrl.onPointerDown({ x: 600, y: 450 }, 0, false, false); // seq 5, gid 2
  assert.equal(ctrl.activeGrip?.kind, 'move');
  ctrl.onPointerUp({ x: 600, y: 450 }, 0, false, false); // seq 6
  assert.equal(ctrl.activeGestureId, 0);
  assert.equal(ctrl.activeGrip, null);
  ctrl.onPointerMoveSamples([{ x: 900, y: 650 }], false, false);
  assert.equal(ctrl.currentView.phase, 'confirmed');
  assert.deepEqual(ctrl.currentView.rect, confirmedView.rect);

  // 3) HiDPI(scale=2)에서 6px 흔들림은 drag로 승격되지 않음(dragSlopPx(2)=8)
  ctrl.onPointerDown({ x: 1000, y: 400 }, 0, false, false);
  ctrl.onPointerMoveSamples([{ x: 1006, y: 406 }], false, false);
  assert.equal(ctrl.currentView.phase, 'confirmed');
  ctrl.onPointerUp({ x: 1006, y: 406 }, 0, false, false);
  assert.equal(ctrl.activeGestureId, 0);

  // 4) 실제 드래그(>8px) 해제 직후 지연 도착한 중간 drag 뷰(seq < upSeq)가 최종 사각형을 되돌리지 않아야 함
  ctrl.onPointerDown({ x: 100, y: 100 }, 0, false, false); // downSeq=10, gid=4
  ctrl.onPointerMoveSamples([{ x: 150, y: 150 }], false, false); // seq=11
  ctrl.onPointerMoveSamples([{ x: 350, y: 300 }], false, false); // seq=12
  assert.equal(ctrl.currentView.phase, 'drag');
  assert.deepEqual(ctrl.currentView.rect, { x: 100, y: 100, w: 250, h: 200 });
  ctrl.onPointerUp({ x: 350, y: 300 }, 0, false, false); // upSeq=13
  assert.equal(ctrl.activeGestureId, 0);
  assert.equal(ctrl.isPendingRelease, true);

  // 해제 후 이미 취소된 상태처럼 lostpointercapture가 와도 cancelGesture를 보내지 않고 localView 동결을 유지한다
  await ctrl.flush();
  const sentBeforeLost = sent.length;
  ctrl.onPointerCancelOrLost();
  await ctrl.flush();
  assert.equal(sent.length, sentBeforeLost);

  // 지연 도착한 같은 제스처의 중간 drag 뷰(seq=11 < upSeq=13) -> applied=false, 최종 사각형(250x200) 유지 및 serverView 미오염
  const staleRes = ctrl.onServerView({
    session: 55,
    gestureId: 4,
    seq: 11,
    viewSeq: 10,
    phase: 'drag',
    rect: { x: 100, y: 100, w: 50, h: 50 },
    guides: [],
    magnet: true,
    path: [],
    level: -1,
    cursorIncluded: false,
    help: false,
    snapState: { x: null, y: null },
  });
  assert.deepEqual(staleRes, { applied: false, visualChanged: false });
  assert.deepEqual(ctrl.currentView.rect, { x: 100, y: 100, w: 250, h: 200 });

  // 최종 confirmed 뷰 도착 시 정상 정리
  ctrl.onServerView({
    session: 55,
    seq: 13,
    viewSeq: 11,
    phase: 'confirmed',
    rect: { x: 100, y: 100, w: 250, h: 200 },
    guides: [],
    magnet: true,
    path: [],
    level: -1,
    cursorIncluded: false,
    help: false,
    snapState: { x: null, y: null },
  });
  assert.equal(ctrl.isPendingRelease, false);
  assert.equal(ctrl.currentView.phase, 'confirmed');
  assert.deepEqual(ctrl.currentView.rect, { x: 100, y: 100, w: 250, h: 200 });

  // 5) 해제 직후(isPendingRelease=true) 다른 모니터의 더 새로운 제스처(gestureId=6, seq < upSeq)가 오면 차단하지 않고 정상 반영
  ctrl.onPointerDown({ x: 200, y: 200 }, 0, false, false); // downSeq=14, gid=5
  ctrl.onPointerMoveSamples([{ x: 300, y: 300 }], false, false); // seq=15
  ctrl.onPointerUp({ x: 300, y: 300 }, 0, false, false); // upSeq=16, gid=5
  assert.equal(ctrl.isPendingRelease, true);
  const crossMonRes = ctrl.onServerView({
    session: 55,
    gestureId: 6,
    seq: 15,
    viewSeq: 12,
    phase: 'drag',
    rect: { x: 2000, y: 100, w: 180, h: 120 },
    guides: [],
    magnet: true,
    path: [],
    level: -1,
    cursorIncluded: false,
    help: false,
    snapState: { x: null, y: null },
  });
  assert.equal(crossMonRes.applied, true);
  assert.equal(crossMonRes.visualChanged, true);
  assert.equal(ctrl.isPendingRelease, false);
  assert.deepEqual(ctrl.currentView.rect, { x: 2000, y: 100, w: 180, h: 120 });
});

test('가상 시계에서 두 창의 누름·종료·확정 방송을 교차해도 선택한 영역을 복사한다', async (t) => {
  t.mock.timers.enable({ apis: ['setTimeout'] });
  let seed = 1459;
  const random = (n) => {
    seed = (Math.imul(seed, 1664525) + 1013904223) >>> 0;
    return Math.floor(seed / 2 ** 32 * n);
  };
  const delays = [0, 100, 260, 400];
  for (let i = 0; i < 512; i++) {
    let now = 0;
    const client = createFakeClient({ fakeMonitors: 2, nowMs: () => now });
    const events = [];
    client.subscribe((event) => events.push(event));
    await client.run('capture.region');
    const { session, monitors } = events.find((e) => e.type === 'overlay').overlay;
    const first = i % 2;
    const second = 1 - first;
    const delay = delays[Math.floor(i / 2) % delays.length];
    const cancel = i % 5 === 0;
    const points = [{ x: 150 + random(40), y: 430 }, { x: 2170 + random(60), y: 450 }];
    if (first === 0 && i % 7 === 0) points[first] = { x: 600, y: 450 };
    const end = { x: points[second].x + 60, y: 500 };
    // 초기 사각형은 실제 가짜 클라이언트의 끌기 경로로 확정한다.
    await client.captureInput({ type: 'down', x: 400, y: 300, button: 0 });
    await client.captureInput({ type: 'move', x: 800, y: 600 });
    await client.captureInput({ type: 'up', x: 800, y: 600, button: 0 });
    const latest = () => events.findLast((e) => e.type === 'capture').view;
    const original = latest();
    const sends = [];
    const downAcks = [];
    const transit = random(2) ? 1 : 12; // 앞 창의 놓기가 다음 창 누름의 앞 또는 뒤에 도착
    const jobs = [];
    const at = (time, run) => jobs.push({ time, run });
    const controls = monitors.map((ownerMonitor, win) => {
      const ctrl = createCaptureSyncController({
        nowMs: () => now,
        sendInput(input) {
          sends.push({ win, type: input.type, time: now, pressId: input.order?.pressId });
          return new Promise((resolve) => at(now + (win === first && input.type === 'gestureUp' ? transit : random(4)), () => {
            void client.captureInput(input).then((ack) => {
              at(now + (input.type === 'gestureDown' ? delay : 0), () => {
                if (input.type === 'gestureDown') downAcks.push([win, ack?.gestureId]);
                resolve(ack);
              });
            });
          }));
        },
      });
      ctrl.resetSession({ session, monitors, ownerMonitor });
      ctrl.onServerView(original);
      return ctrl;
    });
    const frames = [];
    client.subscribe((e) => {
      if (e.type !== 'capture') return;
      frames.push(e.view);
      for (const ctrl of controls) {
        // 첫 창의 확정은 두 번째 창을 누른 뒤에, 중간 방송은 서로 다른 순서로 배달한다.
        at(now + (frames.length === 1 ? 12 : random(8)), () => ctrl.onServerView(e.view));
      }
    });
    at(0, () => controls[first].onPointerDown(points[first], 0));
    at(4, () => controls[first].onPointerUp(points[first], 0));
    at(8, () => controls[second].onPointerDown(points[second], 0));
    at(32, () => {
      assert.ok(controls[second].activeGestureId, `늦은 확정이 다른 창의 누름을 해제함 (순열 ${i})`);
      if (i % 3 === 0 && !cancel) controls[second].onPointerMoveSamples([end]);
    });
    at(40, () => {
      if (cancel) controls[second].onPointerCancelOrLost();
      else controls[second].onPointerUp(i % 3 === 0 ? end : points[second], 0);
    });
    at(64, () => controls[second].onPointerMoveSamples([{ x: end.x + 90, y: 650 }]));
    at(500, () => controls[second].onBarrierInput({ type: 'key', key: 'Enter', code: 'Enter' }));
    while (jobs.length) {
      jobs.sort((a, b) => a.time - b.time);
      const { time, run } = jobs.shift();
      t.mock.timers.tick(time - now);
      now = time;
      await run();
      await new Promise(setImmediate); // 같은 가상 시각의 모든 Promise 후속 작업을 비운다.
    }
    const outside = cancel ? [points[first]] : points;
    const left = Math.min(400, ...outside.map((p) => p.x));
    const right = Math.max(801, ...outside.map((p) => p.x + 1));
    const expected = i % 3 === 0 && !cancel
      ? { ...points[second], w: 61, h: end.y - points[second].y + 1 }
      : { x: left, y: 300, w: right - left, h: 301 };
    assert.equal(latest().phase, 'confirmed', `놓은 뒤 호버가 끌기로 바뀜 (순열 ${i})`);
    assert.deepEqual(latest().rect, expected);
    assert.deepEqual(events.findLast((e) => e.type === 'afterimage').afterimage.rect, expected);
    for (const ctrl of controls) {
      assert.equal(ctrl.isPendingRelease, false);
      assert.equal(ctrl.currentView.phase, 'confirmed');
      assert.deepEqual(ctrl.currentView.rect, expected);
    }
    assert.deepEqual(downAcks, [[first, 2], [second, 3]]);
    const drag = i % 3 === 0 && !cancel;
    assert.deepEqual(frames.map((v) => v.phase), drag
      ? ['confirmed', 'drag', 'confirmed', 'confirmed']
      : ['confirmed', 'confirmed', 'confirmed'], '각 놓기·취소·이동·호버를 한 번씩 처리');
    const terminals = sends.filter((s) => ['gestureUp', 'cancelGesture'].includes(s.type));
    assert.deepEqual(terminals.map((s) => s.time), [4, 40], '누름 응답과 독립적으로 놓기·취소를 전송');
    for (const terminal of terminals) {
      assert.ok(terminal.pressId && frames.some((v) => v.gestureId === terminal.pressId && v.phase === 'confirmed'),
        `버려진 종료 입력 (순열 ${i}, 창 ${terminal.win})`);
    }
  }
});

test('끌기 중 우클릭은 한 번만 범위를 버리고 다음 창에서 다시 고를 수 있다', async () => {
  const client = createFakeClient({ fakeMonitors: 2 });
  const events = [];
  client.subscribe((e) => events.push(e));
  await client.run('capture.region');
  const { session, monitors } = events.find((e) => e.type === 'overlay').overlay;
  const controllers = monitors.map((ownerMonitor) => {
    const ctrl = createCaptureSyncController({ sendInput: (input) => client.captureInput(input) });
    ctrl.resetSession({ session, monitors, ownerMonitor });
    return ctrl;
  });
  const [a, b] = controllers;
  a.onPointerDown({ x: 100, y: 100 }, 0);
  a.onPointerMoveSamples([{ x: 500, y: 400 }]);
  a.onPointerDown({ x: 500, y: 400 }, 2);
  await a.flush();
  assert.equal((await client.getState()).mode.mode, 'capture');
  b.onPointerDown({ x: 2000, y: 100 }, 0);
  b.onPointerMoveSamples([{ x: 2200, y: 250 }]);
  b.onPointerUp({ x: 2200, y: 250 }, 0);
  await b.flush();
  const latest = events.findLast((e) => e.type === 'capture').view;
  assert.equal(latest.phase, 'confirmed');
  assert.deepEqual(latest.rect, { x: 2000, y: 100, w: 201, h: 151 });
});

test('자기 놓기의 확정이 다음 창의 확정보다 늦게 도착해도 최신 범위에서 대기를 끝낸다', async () => {
  const mon = { id: 7, scale: 1, bounds: { x: 0, y: 0, w: 1920, h: 1080 } };
  let pressId;
  const ctrl = createCaptureSyncController({ sendInput(input) {
    if (input.type === 'gestureDown') pressId = input.order.pressId;
  } });
  ctrl.resetSession({ session: 1, monitors: [mon], ownerMonitor: mon });
  ctrl.onPointerDown({ x: 100, y: 100 }, 0);
  ctrl.onPointerMoveSamples([{ x: 220, y: 190 }]);
  ctrl.onPointerUp({ x: 220, y: 190 }, 0);
  await ctrl.flush();
  const latest = { session: 1, viewSeq: 9, gestureId: pressId + 2 ** 32, seq: 2, phase: 'confirmed', rect: { x: 10, y: 20, w: 990, h: 580 } };
  ctrl.onServerView(latest);
  ctrl.onServerView({ ...latest, viewSeq: 8, gestureId: pressId, seq: 3, rect: { x: 100, y: 100, w: 120, h: 90 } });
  assert.equal(ctrl.isPendingRelease, false);
  assert.deepEqual(ctrl.currentView, latest);
});

test('누름 응답이 오지 않아도 250ms 뒤 놓기를 보낸다', async (t) => {
  t.mock.timers.enable({ apis: ['setTimeout'] });
  const sent = [];
  const ctrl = createCaptureSyncController({ sendInput(input) {
    sent.push(input);
    if (input.type === 'gestureDown') return new Promise(() => {});
  } });
  ctrl.resetSession({ session: 2, monitors: [], ownerMonitor: null });
  const p = { x: 20, y: 10 };
  ctrl.onPointerDown(p, 0);
  ctrl.onPointerUp(p, 0);
  await Promise.resolve();
  t.mock.timers.tick(249);
  await Promise.resolve();
  assert.deepEqual(sent.map((v) => v.type), ['gestureDown']);
  t.mock.timers.tick(1);
  await ctrl.flush();
  assert.deepEqual(sent.map((v) => [v.type, v.gestureId]), [['gestureDown', 1], ['gestureUp', 1]]);
});

test('가짜 두 모니터에서도 낡은 놓기는 무시하고 바깥 더블클릭은 원래 범위를 복사한다', async () => {
  const client = createFakeClient({ fakeMonitors: 2 });
  const events = [];
  client.subscribe((event) => events.push(event));
  await client.run('capture.region');
  const layout = events.find((event) => event.type === 'overlay').overlay.monitors;
  assert.equal(layout.length, 2);
  const send = (input) => client.captureInput(input);
  const down = (p, gestureId) => send({ type: 'gestureDown', ...p, button: 0, gestureId });
  const up = (p, gestureId) => send({ type: 'gestureUp', ...p, button: 0, gestureId });
  const view = () => events.findLast((event) => event.type === 'capture').view;
  const end = { x: 800, y: 600 };
  const first = await down({ x: 400, y: 300 }, 1);
  await send({ type: 'moveBatch', gestureId: first.gestureId, samples: [end] });
  await up(end, first.gestureId);
  const original = view().rect;
  const outside = { x: layout[1].bounds.x + 80, y: 450 };
  const second = await down(outside, 1);
  assert.equal(second.gestureId, first.gestureId + 1);
  await up(outside, first.gestureId);
  assert.deepEqual(view().rect, original);
  await up(outside, second.gestureId);
  assert.equal(view().rect.x + view().rect.w, outside.x + 1);
  const third = await down(outside, second.gestureId);
  await up(outside, third.gestureId);
  await send({ type: 'dblclick', ...outside });
  assert.deepEqual(events.findLast((e) => e.type === 'afterimage').afterimage.rect, original);
});

test('가짜 클라이언트에서 바깥 클릭 두 번을 각각 되돌린 범위로 복사한다', async () => {
  const client = createFakeClient({ fakeMonitors: 2 });
  const events = [];
  client.subscribe((e) => events.push(e));
  await client.run('capture.region');
  const click = async (x, y) => {
    await client.captureInput({ type: 'down', button: 0, x, y });
    await client.captureInput({ type: 'up', button: 0, x, y });
  };
  const rect = () => events.findLast((e) => e.type === 'capture').view.rect;
  await click(500, 400);
  const original = rect();
  await click(2200, 100);
  const once = rect();
  await click(100, 800);
  assert.notDeepEqual(rect(), once);
  for (const previous of [once, original]) {
    await client.captureInput({ type: 'key', key: 'z', code: 'KeyZ', ctrl: true });
    assert.deepEqual(rect(), previous);
  }
  await client.captureInput({ type: 'command', name: 'copy' });
  assert.deepEqual(events.findLast((e) => e.type === 'afterimage').afterimage.rect, original);
});

test('250ms를 넘긴 응답도 같은 누름의 남은 입력에 반영된다', async (t) => {
  t.mock.timers.enable({ apis: ['setTimeout'] });
  const sent = [];
  const { promise, resolve } = Promise.withResolvers();
  const ctrl = createCaptureSyncController({ sendInput(input) {
    sent.push(input);
    if (input.type === 'gestureDown') return promise;
  } });
  ctrl.resetSession({ session: 7, monitors: [], ownerMonitor: null });
  const p = { x: 20, y: 10 };
  ctrl.onPointerDown(p, 0);
  ctrl.onPointerMoveSamples([{ x: 80, y: 60 }]);
  await Promise.resolve();
  t.mock.timers.tick(250);
  await ctrl.flush();
  assert.equal(sent.at(-1).gestureId, 1);
  resolve({ gestureId: 8 });
  ctrl.onPointerUp(p, 0);
  await ctrl.flush();
  assert.equal(sent.at(-1).gestureId, 8);
});

test('가짜 클라이언트는 새 캡처에서 번호를 다시 시작하고 지난 세션의 이동을 버린다', async () => {
  const client = createFakeClient();
  const events = [];
  client.subscribe((event) => events.push(event));
  const down = () => client.captureInput({ type: 'gestureDown', x: 200, y: 100, button: 0, gestureId: 1 });
  await client.run('capture.region');
  const previous = events.find((event) => event.type === 'overlay').overlay.session;
  await down();
  await client.run('capture.region');
  assert.deepEqual(await down(), { gestureId: 1 });
  const count = events.length;
  await client.captureInput({ type: 'moveBatch', session: previous, gestureId: 1, samples: [{ x: 490, y: 320 }] });
  assert.equal(events.length, count);
});

test('다른 창의 Escape와 캡처 취소는 놓기와 누락 순번을 기다리지 않는다', async () => {
  for (const cancel of [{ type: 'key', key: 'Escape', code: 'Escape' }, { type: 'command', name: 'cancel' }]) {
    const client = createFakeClient({ fakeMonitors: 2 });
    await client.run('capture.region');
    const { session } = (await client.getState()).mode;
    await client.captureInput({ type: 'gestureDown', button: 0, x: 100, y: 100,
      order: { session, monitorId: 0, serial: 1, pressId: 1 } });
    const blocked = client.captureInput({ type: 'move', x: 2000, y: 120, order: { session, monitorId: 1, serial: 1 } });
    const done = client.captureInput({ ...cancel, order: { session, monitorId: 1, serial: 3 } });
    assert.equal((await client.getState()).mode.mode, 'idle');
    await Promise.all([done, blocked]);
  }
});

test('놓기 유실과 IPC 실패 순열에서도 유예 뒤 다음 창의 선택을 확정한다', async (t) => {
  t.mock.timers.enable({ apis: ['setTimeout', 'Date'] });
  for (const first of [0, 1]) {
    for (const loseUp of [true, false]) {
      for (const reverse of [true, false]) {
        const client = createFakeClient({ fakeMonitors: 2, nowMs: Date.now });
        const events = [];
        client.subscribe((event) => events.push(event));
        await client.run('capture.region');
        const { session, monitors } = events.find((e) => e.type === 'overlay').overlay;
        let failures = 0;
        const controls = monitors.map((ownerMonitor, win) => {
          const ctrl = createCaptureSyncController({ sendInput(input) {
            // 두 창의 이동 IPC 하나씩 거부한다. 앞 창의 놓기 자체도 유실되는 조합을 포함한다.
            if (input.type === 'moveBatch') {
              failures++;
              return Promise.reject(new Error('이동 전송 실패'));
            }
            return client.captureInput(input);
          } });
          ctrl.resetSession({ session, monitors, ownerMonitor });
          return ctrl;
        });
        client.subscribe((e) => { if (e.type === 'capture') controls.forEach((c) => c.onServerView(e.view)); });
        const a = controls[first];
        const b = controls[1 - first];
        const point = (win) => ({ x: monitors[win].bounds.x + 100, y: 100 });
        const from = point(1 - first);
        const to = { x: from.x + 100, y: 180 };
        a.onPointerDown(point(first), 0);
        const finishFirst = () => {
          a.onPointerMoveSamples([{ ...point(first), y: 160 }]);
          if (!loseUp) a.onPointerUp(point(first), 0);
        };
        if (!reverse) finishFirst();
        b.onPointerDown(from, 0);
        if (reverse) finishFirst();
        b.onPointerMoveSamples([{ x: from.x + 30, y: from.y }]);
        b.onPointerMoveSamples([to]); // 아직 보내지 않은 마지막 이동은 놓기의 tailMoves로 전달
        b.onPointerUp(to, 0);
        await new Promise(setImmediate);
        assert.equal(failures, 2);
        for (const step of [250, 250]) {
          t.mock.timers.tick(step);
          await new Promise(setImmediate);
        }
        const view = events.findLast((e) => e.type === 'capture')?.view;
        assert.equal(view?.phase, 'confirmed');
        assert.deepEqual(view.rect, { ...from, w: 101, h: 81 });
        assert.equal(b.isPendingRelease, false);
        assert.equal(a.activeGestureId, 0, '놓기를 잃은 원래 창의 로컬 끌기도 종료');
        await Promise.all(controls.map((ctrl) => ctrl.flush()));
      }
    }
  }
});

test('이동 응답 대기 중에도 다음 이동을 Enter보다 앞선 순번으로 보낸다', async () => {
  const calls = [];
  const first = Promise.withResolvers();
  const mon = { id: 0, scale: 1, bounds: { x: 0, y: 0, w: 1000, h: 1000 } };
  const ctrl = createCaptureSyncController({ sendInput(input) {
    calls.push([input.type, input.order.serial, input.samples?.[0].x]);
    if (calls.length === 1) return first.promise;
  } });
  ctrl.resetSession({ session: 7, monitors: [mon], ownerMonitor: mon });
  ctrl.onPointerMoveSamples([{ x: 100, y: 100 }]);
  ctrl.onPointerMoveSamples([{ x: 200, y: 100 }]);
  ctrl.onBarrierInput({ type: 'key', key: 'Enter', code: 'Enter' });
  await new Promise(setImmediate);
  assert.deepEqual(calls, [['moveBatch', 1, 100], ['moveBatch', 2, 200], ['key', 3, undefined]]);
  first.resolve();
  await ctrl.flush();
});

test('첫 휠의 응답이 없어도 Escape를 즉시 전송한다', async () => {
  const sent = [];
  const wheel = Promise.withResolvers();
  const mon = { id: 0, bounds: { x: 0, y: 0, w: 1200, h: 800 }, scale: 1 };
  const ctrl = createCaptureSyncController({ sendInput(input) {
    sent.push(input.type);
    if (input.type === 'wheel') return wheel.promise;
  } });
  ctrl.resetSession({ session: 2, monitors: [mon], ownerMonitor: mon });
  ctrl.onBarrierInput({ type: 'wheel', dy: 1 });
  await Promise.resolve();
  ctrl.onBarrierInput({ type: 'key', code: 'Escape', key: 'Escape' });
  await new Promise(setImmediate);
  assert.deepEqual(sent, ['wheel', 'key']);
  wheel.resolve();
  await ctrl.flush();
});

test('놓기 IPC 한 번 실패 후 같은 순번으로 확정하고 로컬 대기를 끝낸다', async () => {
  const client = createFakeClient();
  const events = [];
  client.subscribe((e) => events.push(e));
  await client.run('capture.region');
  const { session, monitors } = events.find((e) => e.type === 'overlay').overlay;
  const ups = [];
  const ctrl = createCaptureSyncController({ sendInput(input) {
    if (input.type === 'gestureUp') {
      ups.push(input.order);
      if (ups.length === 1) return Promise.reject(new Error('놓기 전송 실패'));
    }
    return client.captureInput(input);
  } });
  ctrl.resetSession({ session, monitors, ownerMonitor: monitors[0] });
  client.subscribe((e) => { if (e.type === 'capture') ctrl.onServerView(e.view); });
  ctrl.onPointerDown({ x: 100, y: 100 }, 0);
  ctrl.onPointerMoveSamples([{ x: 230, y: 250 }]);
  ctrl.onPointerUp({ x: 230, y: 250 }, 0);
  await ctrl.flush();
  assert.equal(ups.length, 2);
  assert.deepEqual(ups[1], ups[0]);
  assert.equal(ctrl.isPendingRelease, false);
  assert.deepEqual(ctrl.currentView.rect, { x: 100, y: 100, w: 131, h: 151 });
});

test('다른 창의 호버는 버리고 새 누름은 소유 창의 마지막 활동부터 기다린다', async (t) => {
  t.mock.timers.enable({ apis: ['setTimeout', 'Date'] });
  const client = createFakeClient({ fakeMonitors: 2, nowMs: Date.now });
  await client.run('capture.region');
  const { session } = (await client.getState()).mode;
  const send = (monitorId, serial, pressId, input) =>
    client.captureInput({ ...input, order: { session, monitorId, serial, pressId } });
  const down = (x) => ({ type: 'gestureDown', button: 0, x, y: 100 });
  await send(0, 1, 10, down(100));
  const hover = send(1, 1, undefined, { type: 'moveBatch', samples: [{ x: 2100, y: 100 }] });
  let next;
  const other = send(1, 2, 20, down(2100)).then((ack) => { next = ack; });
  t.mock.timers.tick(150);
  await send(0, 2, 10, { type: 'shift', down: true });
  t.mock.timers.tick(50);
  await hover;
  await new Promise(setImmediate);
  assert.equal(next, undefined);
  t.mock.timers.tick(150);
  await other;
  assert.deepEqual(next, { gestureId: 2 });
  let discarded = false;
  void send(0, 3, 10, { type: 'gestureUp', button: 0, x: 100, y: 100 }).then(() => { discarded = true; });
  await new Promise(setImmediate);
  assert.equal(discarded, true, '끝난 누름의 놓기는 유예 타이머 없이 즉시 응답한다');
});
