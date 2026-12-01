import test from 'node:test';
import assert from 'node:assert/strict';
import {
  contrastInkForHex,
  nextTextAlign,
  nextTextBgStyle,
  normalizeTextAlign,
  normalizeTextBgStyle,
  paintTextItem,
  placeTextActionBar,
  resolveTextEditorAppearance,
  textBoxMetrics,
} from './textStyle.js';
import { topTextItemAt, withBBox } from './hitTest.js';

function fakeCtx() {
  /** @type {Array<any[]>} */
  const calls = [];
  const state = {
    font: '',
    fillStyle: '',
    strokeStyle: '',
    lineWidth: 1,
    textAlign: 'left',
    textBaseline: 'alphabetic',
    globalAlpha: 1,
    globalCompositeOperation: 'source-over',
  };
  const ctx = new Proxy(state, {
    get(target, prop) {
      if (prop === 'fillText') return (...args) => calls.push(['fillText', ...args, { ...target }]);
      if (prop === 'strokeText') return (...args) => calls.push(['strokeText', ...args, { ...target }]);
      if (prop === 'fill') return (...args) => calls.push(['fill', ...args, { ...target }]);
      if (prop === 'beginPath') return () => calls.push(['beginPath']);
      if (prop === 'roundRect') return (...args) => calls.push(['roundRect', ...args]);
      if (prop === 'closePath') return () => calls.push(['closePath']);
      return Reflect.get(target, prop);
    },
  });
  return { ctx, calls };
}

test('정렬·배경 스타일 정규화 및 순환', () => {
  assert.equal(normalizeTextAlign('center'), 'center');
  assert.equal(normalizeTextAlign('right'), 'right');
  assert.equal(normalizeTextAlign('invalid'), 'left');
  assert.equal(nextTextAlign('left'), 'center');
  assert.equal(nextTextAlign('center'), 'right');
  assert.equal(nextTextAlign('right'), 'left');

  assert.equal(normalizeTextBgStyle('outline'), 'outline');
  assert.equal(normalizeTextBgStyle('badge'), 'badge');
  assert.equal(normalizeTextBgStyle(undefined), 'none');
  assert.equal(nextTextBgStyle('none'), 'outline');
  assert.equal(nextTextBgStyle('outline'), 'badge');
  assert.equal(nextTextBgStyle('badge'), 'none');
});

test('치수 계산: 일반·외곽선은 패딩 0, 배지는 비례 여백과 반경', () => {
  const lh = 24 * 1.3;
  const plain = textBoxMetrics(100, lh, 24, 'none');
  assert.deepEqual(plain, { padX: 0, padY: 0, radius: 0, w: 100, h: lh });

  const outline = textBoxMetrics(100, lh, 24, 'outline');
  assert.deepEqual(outline, { padX: 0, padY: 0, radius: 0, w: 100, h: lh });

  const badge = textBoxMetrics(100, lh, 24, 'badge');
  assert.ok(badge.padX > 6 && badge.padY > 3 && badge.radius >= 6);
  assert.equal(badge.w, 100 + badge.padX * 2);
  assert.equal(badge.h, lh + badge.padY * 2);
});

test('배지·외곽선·정렬 공통 캔버스 렌더링과 고대비 보색', () => {
  assert.equal(contrastInkForHex('#FFD60A'), '#141416');
  assert.equal(contrastInkForHex('#1D4ED8'), '#FFFFFF');

  // 배지 + 가운데 정렬
  const b = fakeCtx();
  const m = textBoxMetrics(100, 31.2, 24, 'badge');
  paintTextItem(
    b.ctx,
    { x: 10, y: 20, w: m.w, h: m.h, text: '안내\n둘째줄', color: 'Y', fontSize: 24, fontFamily: 'IBM Plex Sans KR', align: 'center', bgStyle: 'badge' },
    { resolvedColor: '#FFD60A' },
  );
  const fillCalls = b.calls.filter((c) => c[0] === 'fill');
  assert.equal(fillCalls.length, 1, '배지 배경 채우기 1회');
  assert.equal(fillCalls[0][1].fillStyle, '#FFD60A');
  const ft = b.calls.filter((c) => c[0] === 'fillText');
  assert.equal(ft.length, 2);
  assert.equal(ft[0][4].fillStyle, '#141416', '밝은 노랑 배지 위에는 어두운 글자');
  assert.equal(ft[0][4].textAlign, 'center');
  assert.equal(ft[0][2], 10 + m.w / 2);

  // 외곽선 + 오른쪽 정렬
  const o = fakeCtx();
  paintTextItem(
    o.ctx,
    { x: 10, y: 20, w: 100, h: 31.2, text: '강조', color: 'W', fontSize: 24, fontFamily: 'IBM Plex Sans KR', align: 'right', bgStyle: 'outline' },
    { resolvedColor: '#FFFFFF' },
  );
  const st = o.calls.filter((c) => c[0] === 'strokeText');
  assert.equal(st.length, 1);
  assert.equal(st[0][2], 110);
  assert.ok(st[0][4].strokeStyle.includes('18, 18, 22'), '흰 글자 외곽선은 어두운 헤일로');
});

test('실시간 편집기 외관 토큰이 배지·외곽선·일반을 일관되게 반영한다', () => {
  const plain = resolveTextEditorAppearance({ resolvedColor: '#E5484D', fontSizeView: 24, align: 'left', bgStyle: 'none' });
  assert.equal(plain.background, 'transparent');
  assert.equal(plain.textColor, '#E5484D');
  assert.equal(plain.textShadow, 'none');

  const badge = resolveTextEditorAppearance({ resolvedColor: '#FFD60A', fontSizeView: 24, align: 'center', bgStyle: 'badge' });
  assert.equal(badge.background, '#FFD60A');
  assert.equal(badge.textColor, '#141416');
  assert.equal(badge.textAlign, 'center');
  assert.ok(badge.padX > 0 && badge.borderRadius >= 6);

  const outline = resolveTextEditorAppearance({ resolvedColor: '#FFFFFF', fontSizeView: 24, align: 'right', bgStyle: 'outline' });
  assert.equal(outline.background, 'transparent');
  assert.ok(outline.textShadow.includes('rgba(18, 18, 22'));
});

test('플로팅 텍스트 액션 바 배치는 상단 우선·자동 반전·뷰포트 가두기', () => {
  const above = placeTextActionBar({ x: 300, y: 200, w: 120, h: 36 }, { w: 220, h: 36 }, { w: 1280, h: 720 });
  assert.equal(above.side, 'above');
  assert.equal(above.y, 200 - 36 - 10);
  assert.equal(above.x, 300 + 60 - 110);

  const flipBelow = placeTextActionBar({ x: 20, y: 12, w: 80, h: 36 }, { w: 220, h: 36 }, { w: 1280, h: 720 });
  assert.equal(flipBelow.side, 'below');
  assert.equal(flipBelow.x, 8, '왼쪽 뷰포트 경계 안으로 가둠');
  assert.equal(flipBelow.y, 12 + 36 + 10);
});

test('A-08: 플로팅 텍스트 액션 바가 avoidRects(상단 섬·하단 도구 막대)를 회피한다', () => {
  // 1) 상단 공간은 충분하지만 상단 섬(avoidRects)과 겹치면 아래로 반전
  const topIsland = { left: 360, top: 12, width: 560, height: 88 };
  const avoidTop = placeTextActionBar(
    { x: 580, y: 120, w: 120, h: 36 },
    { w: 224, h: 36 },
    { w: 1280, h: 720 },
    { avoidRects: [topIsland] },
  );
  assert.equal(Number.isFinite(avoidTop.x) && Number.isFinite(avoidTop.y), true);
  assert.equal(avoidTop.side, 'below');
  assert.ok(avoidTop.y >= 120 + 36);

  // 2) 아래쪽 도구 막대와 겹치는 상황에서도 { x, y, w, h } 형식 장애물 회피
  const bottomBar = { x: 420, y: 650, w: 440, h: 48 };
  const avoidBottom = placeTextActionBar(
    { x: 580, y: 610, w: 120, h: 36 },
    { w: 224, h: 36 },
    { w: 1280, h: 720 },
    { avoidRects: [bottomBar] },
  );
  assert.equal(avoidBottom.side, 'above');
  assert.ok(avoidBottom.y + 36 <= bottomBar.y);

  // 3) 위·아래 모두 여유 있으나 위가 장애물과 겹치고 아래도 다른 장애물과 겹치면 장애물 바깥으로 배치
  const avoidAbove = { left: 500, top: 250, width: 280, height: 50 };
  const avoidBelow = { left: 500, top: 350, width: 280, height: 50 };
  const squeezed = placeTextActionBar(
    { x: 580, y: 310, w: 120, h: 32 },
    { w: 224, h: 36 },
    { w: 1280, h: 720 },
    { avoidRects: [avoidAbove, avoidBelow] },
  );
  assert.equal(Number.isFinite(squeezed.x) && Number.isFinite(squeezed.y), true);
  const noOverlapAbove = squeezed.y + 36 <= avoidAbove.top || squeezed.y >= avoidAbove.top + avoidAbove.height;
  const noOverlapBelow = squeezed.y + 36 <= avoidBelow.top || squeezed.y >= avoidBelow.top + avoidBelow.height;
  assert.ok(noOverlapAbove && noOverlapBelow, `장애물 회피 배치: y=${squeezed.y}`);
});

test('topTextItemAt은 위에 그려진 획을 무시하고 텍스트 항목만 판정한다', () => {
  const items = [
    withBBox({ id: 't1', kind: 'text', color: 'R', fontFamily: 'IBM Plex Sans KR', fontSize: 24, x: 100, y: 100, w: 80, h: 32, text: '안녕' }),
    withBBox({ id: 's1', kind: 'stroke', tool: 'pen', color: 'B', width: 6, opacity: 1, dashed: false, points: [{ x: 90, y: 115, p: 0.5, t: 0 }, { x: 190, y: 115, p: 0.5, t: 10 }] }),
  ];
  assert.equal(topTextItemAt(items, 120, 115, 6), 0);
  assert.equal(topTextItemAt(items, 300, 300, 6), -1);
});
