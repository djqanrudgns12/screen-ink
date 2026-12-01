import test from 'node:test';
import assert from 'node:assert/strict';
import { computeToolbarTooltipPosition } from './tooltipPosition.js';

const viewport = { width: 1280, height: 720 };

test('중앙 버튼 위쪽 기본 배치 시 버튼 중앙에 맞춘다', () => {
  const res = computeToolbarTooltipPosition({
    buttonRect: { left: 600, top: 400, right: 632, bottom: 432, width: 32, height: 32 },
    barRect: { left: 400, top: 394 },
    tipSize: { width: 120, height: 28 },
    viewport,
  });
  assert.equal(res.placement, 'above');
  assert.equal(res.left, 600 + 16 - 60 - 400);
  assert.equal(res.top, 400 - 8 - 28 - 394);
  assert.ok(res.viewportRect.left >= 8);
  assert.ok(res.viewportRect.right <= 1280 - 8);
});

test('왼쪽 위·오른쪽 위 가장자리에서는 화면 여백 안으로 클램프하고 아래로 뒤집는다', () => {
  const tl = computeToolbarTooltipPosition({
    buttonRect: { left: 10, top: 6, right: 42, bottom: 38, width: 32, height: 32 },
    barRect: { left: 8, top: 4 },
    tipSize: { width: 180, height: 28 },
    viewport,
  });
  assert.equal(tl.placement, 'below');
  assert.equal(tl.viewportRect.left, 8);
  assert.equal(tl.viewportRect.top, 38 + 8);

  const tr = computeToolbarTooltipPosition({
    buttonRect: { left: 1236, top: 6, right: 1268, bottom: 38, width: 32, height: 32 },
    barRect: { left: 1000, top: 4 },
    tipSize: { width: 180, height: 28 },
    viewport,
  });
  assert.equal(tr.placement, 'below');
  assert.equal(tr.viewportRect.right, 1280 - 8);
  assert.equal(tr.viewportRect.top, 38 + 8);
});

test('왼쪽 아래·오른쪽 아래 가장자리와 좁은 480×360 뷰포트에서도 잘리지 않는다', () => {
  const bl = computeToolbarTooltipPosition({
    buttonRect: { left: 12, top: 320, right: 44, bottom: 352, width: 32, height: 32 },
    barRect: { left: 8, top: 316 },
    tipSize: { width: 200, height: 28 },
    viewport: { width: 480, height: 360 },
    prefer: 'below',
  });
  assert.equal(bl.placement, 'above');
  assert.equal(bl.viewportRect.left, 8);
  assert.ok(bl.viewportRect.bottom <= 360 - 8);

  const br = computeToolbarTooltipPosition({
    buttonRect: { left: 438, top: 320, right: 470, bottom: 352, width: 32, height: 32 },
    barRect: { left: 200, top: 316 },
    tipSize: { width: 220, height: 28 },
    viewport: { width: 480, height: 360 },
  });
  assert.equal(br.placement, 'above');
  assert.equal(br.viewportRect.right, 480 - 8);
  assert.ok(br.viewportRect.top >= 8);
});

test('긴 커스텀 단축키 라벨도 좌우 여백 [8, vw-8] 안에서 클램프된다', () => {
  const res = computeToolbarTooltipPosition({
    buttonRect: { left: 430, top: 100, right: 462, bottom: 132, width: 32, height: 32 },
    barRect: { left: 100, top: 94 },
    tipSize: { width: 310, height: 28 },
    viewport: { width: 480, height: 360 },
  });
  assert.equal(res.viewportRect.left, 480 - 8 - 310);
  assert.equal(res.viewportRect.right, 472);
});

test('분수 좌표 barRect에서도 반올림 오차로 뷰포트 오른쪽 경계를 넘지 않는다', () => {
  const barLeft = 710.28125;
  const res = computeToolbarTooltipPosition({
    buttonRect: { left: 1230.28125, top: 670, right: 1262.28125, bottom: 702, width: 32, height: 32 },
    barRect: { left: barLeft, top: 666 },
    tipSize: { width: 120, height: 28 },
    viewport,
  });
  assert.ok(barLeft + res.left + 120 <= 1280 - 8 + 1e-6);
});
