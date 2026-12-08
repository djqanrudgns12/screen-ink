import test from 'node:test';
import assert from 'node:assert/strict';
import {
  distPointToSegment,
  hitHandle,
  hitItemAtPoint,
  hitItemBySegment,
  itemBBox,
  itemsInRect,
  segmentToSegment,
  topItemAt,
  unionRect,
  withBBox,
} from './hitTest.js';

/** @returns {import('./inkEngine.js').StrokeItem} */
function stroke(id = 's1', width = 4) {
  return withBBox({
    id,
    kind: 'stroke',
    tool: 'pen',
    color: 'R',
    width,
    opacity: 1,
    dashed: false,
    points: [
      { x: 100, y: 100, p: 0.5, t: 0 },
      { x: 200, y: 100, p: 0.5, t: 8 },
    ],
  });
}

/**
 * @param {'line'|'rect'|'ellipse'|'arrow'} shape
 * @returns {import('./inkEngine.js').ShapeItem}
 */
function shape(shape, id = 'h1') {
  return withBBox({ id, kind: 'shape', shape, color: 'B', width: 2, opacity: 1, dashed: false, x1: 100, y1: 100, x2: 300, y2: 200, headLen: 14 });
}

test('점_선분_거리와_선분_교차', () => {
  assert.equal(distPointToSegment(5, 5, 0, 0, 10, 0), 5);
  assert.equal(distPointToSegment(-3, 4, 0, 0, 10, 0), 5, '끝점 밖이면 끝점 거리');
  assert.equal(distPointToSegment(3, 4, 0, 0, 0, 0), 5, '한 점 선분');
  assert.equal(segmentToSegment(0, 0, 10, 10, 0, 10, 10, 0), 0, 'X자 교차');
  assert.equal(segmentToSegment(0, 0, 10, 0, 0, 3, 10, 3), 3, '평행');
});

test('획_점판정은_굵기_반을_포함한다', () => {
  const s = stroke('s1', 4);
  assert.equal(hitItemAtPoint(s, 150, 102.5, 0), true, '반굵기 2 × 필압 최대 1.4 = 2.8 안');
  assert.equal(hitItemAtPoint(s, 150, 103, 0), false);
  assert.equal(hitItemAtPoint(s, 150, 110, 2), false);
  assert.equal(hitItemAtPoint(s, 150, 110, 8), true);
  const dot = withBBox({ ...s, points: [{ x: 50, y: 50, p: 0.5, t: 0 }] });
  assert.equal(hitItemAtPoint(dot, 52, 50, 1), true, '점 하나짜리 획');
});

test('지우개_두_표본_사이로_획을_가로질러도_닿는다', () => {
  const s = stroke();
  // 두 표본 (150,60) → (150,140)은 어느 쪽도 획 근처가 아니지만 선분은 획을 가로지른다
  assert.equal(hitItemBySegment(s, 150, 60, 150, 140, 8), true);
  assert.equal(hitItemBySegment(s, 250, 60, 250, 140, 8), false);
  const text = withBBox({ id: 't1', kind: 'text', color: 'R', fontFamily: 'x', fontSize: 24, x: 400, y: 400, w: 100, h: 30, text: '가' });
  assert.equal(hitItemBySegment(text, 380, 415, 520, 415, 4), true, '글자 상자를 가로지름');
  assert.equal(hitItemBySegment(text, 380, 380, 390, 390, 4), false);
});

test('사각형은_윤곽만_글자는_상자_안_전체', () => {
  const r = shape('rect');
  assert.equal(hitItemAtPoint(r, 200, 100, 3), true, '위 변');
  assert.equal(hitItemAtPoint(r, 200, 150, 3), false, '안쪽 빈 곳');
  const e = shape('ellipse');
  assert.equal(hitItemAtPoint(e, 300, 150, 3), true, '타원 오른쪽 끝');
  assert.equal(hitItemAtPoint(e, 200, 150, 3), false, '타원 가운데');
  const text = withBBox({ id: 't1', kind: 'text', color: 'R', fontFamily: 'x', fontSize: 24, x: 400, y: 400, w: 100, h: 30, text: '가' });
  assert.equal(hitItemAtPoint(text, 450, 415, 0), true);
  assert.equal(topItemAt([stroke('a'), stroke('b')], 150, 100, 2), 1, '맨 위 항목');
  assert.equal(topItemAt([stroke('a')], 900, 900, 2), -1);
});

test('끌어_고르기와_모서리_핸들', () => {
  const items = [stroke('a'), shape('rect', 'b'), withBBox({ ...stroke('c'), points: [{ x: 900, y: 900, p: 0.5, t: 0 }] })];
  assert.deepEqual(itemsInRect(items, { x: 90, y: 90, w: 50, h: 50 }), ['a', 'b']);
  const box = { x: 100, y: 100, w: 200, h: 100 };
  assert.equal(hitHandle(box, 103, 98, 8), 'nw');
  assert.equal(hitHandle(box, 300, 200, 8), 'se');
  assert.equal(hitHandle(box, 200, 150, 8), null);
  assert.deepEqual(unionRect([null, { x: 0, y: 0, w: 1, h: 1 }, { x: 5, y: 5, w: 5, h: 5 }]), { x: 0, y: 0, w: 10, h: 10 });
  assert.equal(unionRect([]), null);
});

test('화살표_bbox는_머리를_포함한다', () => {
  const a = withBBox({ id: 'a', kind: 'shape', shape: 'arrow', color: 'O', width: 4, opacity: 1, dashed: false, x1: 0, y1: 100, x2: 200, y2: 100, headLen: 14 });
  const bb = itemBBox(a);
  assert.ok(bb.y < 100 - 6, '머리 날개가 위로 벌어짐');
  assert.ok(bb.y + bb.h > 100 + 6);
  assert.equal(bb.x, -2);
  assert.equal(bb.x + bb.w, 202);
  assert.equal(hitItemAtPoint(a, 190, 96, 1), true, '날개 위');
});

test('A-13: headLen 생략 화살표 머리와 굵은 사각형 miter 모서리가 bbox에 포함된다', () => {
  const arrowNoHead = withBBox({
    id: 'a-default',
    kind: 'shape',
    shape: 'arrow',
    color: 'O',
    width: 10,
    opacity: 1,
    dashed: false,
    x1: 0,
    y1: 100,
    x2: 200,
    y2: 100,
  });
  const headLen = 10 * 3.5;
  const wingDy = headLen * Math.sin((28 * Math.PI) / 180) + 5;
  assert.ok(arrowNoHead.bbox.y <= 100 - wingDy + 0.01);
  assert.ok(arrowNoHead.bbox.y + arrowNoHead.bbox.h >= 100 + wingDy - 0.01);
  assert.equal(hitItemAtPoint(arrowNoHead, 175, 100 - headLen * Math.sin((28 * Math.PI) / 180) * 0.7, 1), true);

  const thickRect = withBBox({
    id: 'r-thick',
    kind: 'shape',
    shape: 'rect',
    color: 'B',
    width: 60,
    opacity: 1,
    dashed: false,
    x1: 100,
    y1: 100,
    x2: 200,
    y2: 180,
  });
  const pad = 30 * Math.SQRT2;
  assert.ok(Math.abs(thickRect.bbox.x - (100 - pad)) < 1e-6);
  assert.ok(Math.abs(thickRect.bbox.y - (100 - pad)) < 1e-6);
  assert.ok(Math.abs(thickRect.bbox.w - (100 + pad * 2)) < 1e-6);
  assert.ok(Math.abs(thickRect.bbox.h - (80 + pad * 2)) < 1e-6);
});

test('A-06: 타원 폴리라인 캐시와 공간 격자(>=64)가 선형 스캔과 동일하게 동작한다', async () => {
  const mod = await import('./hitTest.js');
  assert.equal(typeof mod.createSpatialGrid, 'function', 'createSpatialGrid 함수가 있어야 한다');

  // 1) 80개 항목 + 대형 배경 획(256셀 초과) 포함 문서에서 공간 격자 vs 선형 스캔 일치
  /** @type {import('./inkEngine.js').Item[]} */
  const items = [];
  for (let i = 0; i < 80; i++) {
    const col = i % 10;
    const row = Math.floor(i / 10);
    items.push(
      withBBox({
        id: `g-${i}`,
        kind: i % 5 === 0 ? 'shape' : 'stroke',
        ...(i % 5 === 0
          ? { shape: 'ellipse', color: 'B', width: 4, opacity: 1, dashed: false, x1: 60 + col * 150, y1: 60 + row * 110, x2: 140 + col * 150, y2: 120 + row * 110 }
          : { tool: 'pen', color: 'R', width: 4, opacity: 1, dashed: false, points: [{ x: 60 + col * 150, y: 60 + row * 110, p: 0.5, t: 0 }, { x: 130 + col * 150, y: 110 + row * 110, p: 0.5, t: 8 }] }),
      }),
    );
  }
  // 대형 교차 항목(수많은 셀을 덮음) + 텍스트
  items.push(
    withBBox({ id: 'large-line', kind: 'shape', shape: 'line', color: 'K', width: 4, opacity: 1, dashed: false, x1: 0, y1: 0, x2: 2400, y2: 1600 }),
    withBBox({ id: 'txt-top', kind: 'text', color: 'K', fontFamily: 'sans', fontSize: 20, x: 500, y: 500, w: 120, h: 40, text: 'hello' }),
  );
  const grid = mod.createSpatialGrid(items);
  for (const [qx, qy] of [[100, 90], [540, 520], [1200, 800], [1400, 860], [2390, 1590]]) {
    const wantIdx = topItemAt(items, qx, qy, 8);
    const gotIdx = grid.topItemAt(items, qx, qy, 8);
    assert.equal(gotIdx, wantIdx, `topItemAt(${qx}, ${qy})`);
  }
  assert.equal(grid.topTextItemAt(items, 550, 520, 6), items.length - 1);
});

test('element_8방향_핸들_작은_요소_보호_및_적중_판정', () => {
  const el = withBBox({
    id: 'el-1',
    kind: 'element',
    elementId: 'fluent-emoji-3d:1f680',
    assetKind: 'webp',
    x: 100,
    y: 100,
    w: 200,
    h: 100,
    aspectRatio: 2,
    recolorable: false,
    opacity: 1,
  });
  assert.deepEqual(itemBBox(el), { x: 100, y: 100, w: 200, h: 100 });
  assert.equal(hitItemAtPoint(el, 200, 150, 0), true);
  assert.equal(hitItemAtPoint(el, 90, 90, 0), false);

  const box = { x: 100, y: 100, w: 200, h: 100 };
  // includeEdges: true일 때 4변 중앙 핸들 판정
  assert.equal(hitHandle(box, 200, 100, 8, { includeEdges: true, viewScale: 1 }), 'n');
  assert.equal(hitHandle(box, 200, 200, 8, { includeEdges: true, viewScale: 1 }), 's');
  assert.equal(hitHandle(box, 100, 150, 8, { includeEdges: true, viewScale: 1 }), 'w');
  assert.equal(hitHandle(box, 300, 150, 8, { includeEdges: true, viewScale: 1 }), 'e');
  // includeEdges 생략(기존 호환) 시 변 핸들 미판정
  assert.equal(hitHandle(box, 200, 100, 8), null);

  // 작은 요소 보호: 화면상 너비 < 24px이면 상하(n/s) 변 핸들 숨김
  const narrow = { x: 100, y: 100, w: 18, h: 60 };
  assert.equal(hitHandle(narrow, 109, 100, 8, { includeEdges: true, viewScale: 1 }), null);
  assert.equal(hitHandle(narrow, 100, 130, 8, { includeEdges: true, viewScale: 1 }), 'w');
});
