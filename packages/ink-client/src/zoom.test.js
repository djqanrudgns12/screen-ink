import test from 'node:test';
import assert from 'node:assert/strict';
import { createFakeClient } from './fake.js';

/** 이벤트를 모은다 */
function record(c) {
  const events = [];
  c.subscribe((e) => events.push(e));
  return events;
}

test('실시간 확대: 시작하면 1.2× liveZoom 모드·확대 섬·HUD 상태, 좌우클릭 고정/해제, 끝내면 null', async () => {
  const c = createFakeClient();
  const ev = record(c);
  await c.run('zoom');
  const s = await c.getState();
  assert.equal(s.mode.mode, 'liveZoom');
  const island = ev.filter((e) => e.type === 'island').at(-1).island;
  assert.deepEqual([island.kind, island.variant, island.text, island.value], ['mode', 'zoom', '실시간 확대', '×1.2']);
  assert.deepEqual(island.hints.map((h) => h.key), ['휠', '클릭', 'Alt 1', 'Esc']);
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
  assert.equal(ev.filter((e) => e.type === 'zoom').at(-1).zoom.locked, false, '옛 세션 lock 무시');
  await c.zoomInput({ type: 'lock' });
  assert.equal(ev.filter((e) => e.type === 'zoom').at(-1).zoom.locked, true);
  assert.deepEqual(ev.filter((e) => e.type === 'island').at(-1).island.hints.map((h) => h.key), ['휠', '우클릭', 'Alt 1', 'Esc']);
  await c.zoomInput({ type: 'unlock' });
  assert.equal(ev.filter((e) => e.type === 'zoom').at(-1).zoom.locked, false);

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
