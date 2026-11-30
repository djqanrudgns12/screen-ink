import test from 'node:test';
import assert from 'node:assert/strict';
import { createFakeClient } from './fake.js';

/** 이벤트를 모은다 */
function record(c) {
  const events = [];
  c.subscribe((e) => events.push(e));
  return events;
}

test('실시간 확대: 시작하면 1.2× liveZoom 모드·확대 섬·HUD 상태, 좌클릭 원클릭 판서 및 우클릭 복귀, 끝내면 null', async () => {
  const c = createFakeClient();
  const ev = record(c);
  await c.run('zoom');
  const s = await c.getState();
  assert.equal(s.mode.mode, 'liveZoom');
  const island = ev.filter((e) => e.type === 'island').at(-1).island;
  assert.deepEqual([island.kind, island.variant, island.text, island.value], ['mode', 'zoom', '실시간 확대', '×1.2']);
  assert.deepEqual(island.hints.map((h) => h.key), ['휠', '좌클릭', 'Esc']);
  const zoom = ev.filter((e) => e.type === 'zoom').at(-1).zoom;
  assert.equal(zoom.monitorLabel, '모니터 1');
  assert.equal(zoom.scale, 1.2);
  assert.equal(zoom.cursorStyle, 'brackets');
  assert.equal(zoom.renderPointer, false);
  assert.equal(zoom.locked, false);
  assert.ok(zoom.cursorCss);

  await c.updateSetting('zoom.cursorStyle', 'ring');
  assert.equal(ev.filter((e) => e.type === 'zoom').at(-1).zoom.cursorStyle, 'ring');

  await c.zoomInput({ type: 'lock', session: zoom.session + 999 });
  assert.equal((await c.getState()).mode.mode, 'liveZoom', '옛 세션 lock 무시');

  // 우클릭(unlock) in LiveZoom은 no-op (모드 유지)
  await c.zoomInput({ type: 'unlock' });
  assert.equal((await c.getState()).mode.mode, 'liveZoom');

  // 좌클릭(lock) → 즉시 ZoomDraw(zoomLinked=true) 진입, IslandKind::End 미발행
  const beforeLockIdx = ev.length;
  await c.zoomInput({ type: 'lock' });
  const drawState = await c.getState();
  assert.equal(drawState.mode.mode, 'draw');
  assert.equal(drawState.mode.zoomLinked, true);
  assert.equal(ev.filter((e) => e.type === 'zoom').at(-1).zoom, null);
  const lockIslands = ev.slice(beforeLockIdx).filter((e) => e.type === 'island').map((e) => e.island);
  assert.equal(lockIslands.some((i) => i.kind === 'end'), false);
  assert.equal(lockIslands.at(-1).mode, 'zoom-draw');
  assert.deepEqual(lockIslands.at(-1).hints.map((h) => h.key), ['우클릭', 'Esc', '?']);

  // 판서 중 휠로 2.5× 확대한 뒤 우클릭(returnToZoom) → 배율 승계, keptInk 오염 없음
  const beforeReturnIdx = ev.length;
  await c.drawFinish({
    session: drawState.mode.session,
    action: 'returnToZoom',
    keep: true,
    kept: { document: { items: [{ id: 's1' }] } },
    view: { s: 2.5, tx: -100, ty: -80 },
  });
  assert.equal((await c.getState()).mode.mode, 'liveZoom');
  assert.equal(c.keptInk, null);
  assert.equal(ev.filter((e) => e.type === 'zoom').at(-1).zoom.scale, 2.5);
  assert.equal(ev.slice(beforeReturnIdx).filter((e) => e.type === 'island').some((e) => e.island.kind === 'end'), false);

  await c.zoomInput({ type: 'key', slot: 'z-exit' });
  assert.equal((await c.getState()).mode.mode, 'idle');
  assert.equal(ev.filter((e) => e.type === 'zoom').at(-1).zoom, null);
});

test('실시간 확대: 휠 한 칸 = 0.1×, 1×와 8×에서 멈추고 트랙패드는 연속', async () => {
  const c = createFakeClient();
  const ev = record(c);
  const scale = () => ev.filter((e) => e.type === 'zoom').at(-1).zoom.scale;
  const label = () => ev.filter((e) => e.type === 'island').at(-1).island.value;
  await c.run('zoom');
  await c.zoomInput({ type: 'wheel', dy: 0 });
  assert.equal(scale(), 1.2, 'dy=0 휠은 무시');
  await c.zoomInput({ type: 'wheel', dy: -1 });
  assert.equal(scale(), 1.3);
  assert.equal(label(), '×1.3');
  await c.zoomInput({ type: 'wheel', dy: 1 });
  assert.equal(scale(), 1.2, '0.1× 격자로 돌아온다');
  for (let i = 0; i < 3; i++) await c.zoomInput({ type: 'wheel', dy: 1 });
  assert.equal(scale(), 1);
  assert.equal(label(), '×1.0');
  await c.zoomInput({ type: 'wheel', dy: 1 });
  assert.equal(scale(), 1, '1×에서 멈춘다(끝내지 않음)');
  assert.equal((await c.getState()).mode.mode, 'liveZoom');
  for (let i = 0; i < 80; i++) await c.zoomInput({ type: 'wheel', dy: -1 });
  assert.equal(scale(), 8);
  await c.zoomInput({ type: 'scroll', notches: 2.5 });
  assert.ok(Math.abs(scale() - 7.75) < 1e-9, String(scale()));
  await c.zoomInput({ type: 'exit' });
  // 끝난 뒤 입력은 무시
  await c.zoomInput({ type: 'wheel', dy: -1 });
  assert.equal((await c.getState()).mode.mode, 'idle');
});

test('실시간 확대 중 캡처를 시작하면 확대를 끝내고, 위치 지도 설정을 따른다', async () => {
  const c = createFakeClient();
  const ev = record(c);
  await c.updateSetting('zoom.minimap', false);
  await c.run('zoom');
  assert.equal(ev.filter((e) => e.type === 'zoom').at(-1).zoom.showMinimap, false);
  await c.run('capture.region');
  assert.equal((await c.getState()).mode.mode, 'capture');
  assert.equal(ev.filter((e) => e.type === 'zoom').at(-1).zoom, null);
  // 캡처 중 확대 = 캡처를 끝내고 확대
  await c.run('zoom');
  assert.equal((await c.getState()).mode.mode, 'liveZoom');
});

test('확대 중 커서 스타일 변경·되돌리기·초기화가 ZoomHud 이벤트에 즉시 반영된다', async () => {
  const c = createFakeClient();
  const ev = record(c);
  await c.run('zoom');
  const lastZoom = () => ev.filter((e) => e.type === 'zoom').at(-1).zoom;
  assert.equal(lastZoom().cursorStyle, 'brackets');

  await c.updateSetting('zoom.cursorStyle', 'pill');
  assert.equal(lastZoom().cursorStyle, 'pill');

  await c.undo();
  assert.equal(lastZoom().cursorStyle, 'brackets');

  await c.updateSetting('zoom.cursorStyle', 'pulse');
  assert.equal(lastZoom().cursorStyle, 'pulse');

  await c.resetAll();
  assert.equal(lastZoom().cursorStyle, 'brackets');
});
