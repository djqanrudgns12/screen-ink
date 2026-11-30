import test from 'node:test';
import assert from 'node:assert/strict';
import {
  BRACKETS_SIZE,
  DEFAULT_ZOOM_CURSOR_STYLE,
  HALO_SIZE,
  PULSE_SIZE,
  RING_SIZE,
  ZOOM_CURSOR_STYLES,
  applyZoomEvent,
  cursorAnchor,
  cursorBadgeFlip,
  haloBox,
  isLiveZoomMode,
  normalizeCursorStyle,
  shouldTriggerZoomPulse,
  showMinimap,
} from './zoomHud.js';

const zoom = {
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
};

test('커서 스타일 기본값은 brackets이고 5종 외에는 brackets로 정규화한다', () => {
  assert.equal(DEFAULT_ZOOM_CURSOR_STYLE, 'brackets');
  assert.deepEqual(ZOOM_CURSOR_STYLES, ['brackets', 'ring', 'drop', 'pill', 'pulse']);
  for (const s of ZOOM_CURSOR_STYLES) assert.equal(normalizeCursorStyle(s), s);
  assert.equal(normalizeCursorStyle(undefined), 'brackets');
  assert.equal(normalizeCursorStyle('halo'), 'brackets');
  assert.equal(BRACKETS_SIZE, 20);
  assert.equal(RING_SIZE, 22);
  assert.equal(PULSE_SIZE, 24);
  assert.equal(HALO_SIZE, 20);
});

test('커서 기준점과 박스 계산: 커서가 확대 화면 밖이면 null', () => {
  assert.deepEqual(cursorAnchor({ x: 801, y: 541 }), { x: 801, y: 541 });
  assert.equal(cursorAnchor(undefined), null);
  assert.equal(cursorAnchor({ x: Number.NaN, y: 1 }), null);
  assert.deepEqual(haloBox({ x: 801, y: 541 }), { x: 791, y: 531, size: 20 });
  assert.deepEqual(haloBox({ x: 801, y: 541 }, RING_SIZE), { x: 790, y: 530, size: 22 });
  assert.equal(haloBox(undefined), null);
});

test('zoom 이벤트가 값을 정하고 null이면 거두며, 모드가 확대가 아니면 상태 이벤트로도 거둔다', () => {
  let s = applyZoomEvent(null, { type: 'zoom', zoom });
  assert.equal(s, zoom);
  s = applyZoomEvent(s, { type: 'state', state: { mode: { mode: 'liveZoom' } } });
  assert.equal(s, zoom, '확대 중 상태 이벤트는 그대로');
  s = applyZoomEvent(s, { type: 'island', island: {} });
  assert.equal(s, zoom);
  assert.equal(applyZoomEvent(s, { type: 'zoom', zoom: null }), null);
  assert.equal(applyZoomEvent(s, { type: 'state', state: { mode: { mode: 'idle' } } }), null);
  assert.equal(applyZoomEvent(s, undefined), zoom);
});

test('pulse 스타일 트리거: 진입·배율·고정·스타일 전환에서만 true, 단순 이동은 false', () => {
  const pulseZoom = { ...zoom, cursorStyle: 'pulse' };
  assert.equal(shouldTriggerZoomPulse(null, pulseZoom), true, '첫 진입');
  assert.equal(shouldTriggerZoomPulse(pulseZoom, { ...pulseZoom, cursorCss: { x: 850, y: 560 } }), false, '단순 이동');
  assert.equal(shouldTriggerZoomPulse(pulseZoom, { ...pulseZoom, scaleLabel: '×2.1' }), true, '배율 변경');
  assert.equal(shouldTriggerZoomPulse(pulseZoom, { ...pulseZoom, locked: true }), true, '고정 전환');
  assert.equal(shouldTriggerZoomPulse(zoom, pulseZoom), true, 'pulse 스타일 전환');
  assert.equal(shouldTriggerZoomPulse(null, zoom), false, '다른 스타일은 false');
  assert.equal(shouldTriggerZoomPulse(pulseZoom, null), false);
});

test('모드 판정과 위치 지도 설정', () => {
  assert.equal(isLiveZoomMode({ mode: 'liveZoom' }), true);
  assert.equal(isLiveZoomMode({ mode: 'capture' }), false);
  assert.equal(isLiveZoomMode(undefined), false);
  assert.equal(showMinimap(zoom), true);
  assert.equal(showMinimap({ ...zoom, showMinimap: false }), false);
  assert.equal(showMinimap(null), false);
});

test('화면 오른쪽·아래 가장자리에서 배지/잠금점이 화면 밖으로 나가지 않게 뒤집힌다', () => {
  const vp = { width: 1200, height: 800 };
  assert.deepEqual(cursorBadgeFlip({ x: 400, y: 300 }, vp, 'pill', false), { flipX: false, flipY: false });
  assert.deepEqual(cursorBadgeFlip({ x: 1180, y: 300 }, vp, 'pill', false), { flipX: true, flipY: false });
  assert.deepEqual(cursorBadgeFlip({ x: 1135, y: 300 }, vp, 'pill', true), { flipX: true, flipY: false }, '고정 상태 배지는 폭이 더 넓어 더 일찍 반전');
  assert.deepEqual(cursorBadgeFlip({ x: 1135, y: 300 }, vp, 'pill', false), { flipX: false, flipY: false });
  assert.deepEqual(cursorBadgeFlip({ x: 400, y: 780 }, vp, 'pill', false), { flipX: false, flipY: true });
  assert.deepEqual(cursorBadgeFlip({ x: 1190, y: 790 }, vp, 'drop', false), { flipX: true, flipY: true });
  assert.deepEqual(cursorBadgeFlip({ x: 1190, y: 790 }, vp, 'pulse', false), { flipX: true, flipY: true });
  assert.deepEqual(cursorBadgeFlip({ x: 1190, y: 790 }, vp, 'brackets', false), { flipX: false, flipY: false });
  assert.deepEqual(cursorBadgeFlip({ x: 1190, y: 790 }, vp, 'ring', false), { flipX: false, flipY: false });
  assert.deepEqual(cursorBadgeFlip(null, vp, 'pill', false), { flipX: false, flipY: false });
});
