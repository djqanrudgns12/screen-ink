import test from 'node:test';
import assert from 'node:assert/strict';
import {
  BOARD_COLORS,
  MARKER_OPACITY_ON_BLACK,
  bakeItem,
  createCanvasTextMeasurer,
  drawBackground,
  drawItem,
  renderActive,
  renderDocument,
  renderItems,
  resolveInkColor,
  toCanvasRect,
} from './canvasRender.js';
import { BOARD_TEMPLATE_IDS, BOARD_TEMPLATE_MAP } from './boardTemplates.js';
import { INK_COLORS, createInkDocument } from './inkEngine.js';
import { withBBox } from './hitTest.js';

/** 호출·속성 설정을 기록하는 가짜 2D 컨텍스트. 그리기 호출에는 그 순간 상태를 붙인다. */
function recorder() {
  /** @type {any[]} */
  const log = [];
  /** @type {Record<string, any>} */
  const t = { measureText: (/** @type {string} */ s) => ({ width: s.length * 10 }) };
  const snap = () => ({
    strokeStyle: t.strokeStyle,
    fillStyle: t.fillStyle,
    lineWidth: t.lineWidth,
    globalAlpha: t.globalAlpha,
    globalCompositeOperation: t.globalCompositeOperation,
    lineCap: t.lineCap,
    font: t.font,
  });
  for (const m of ['setTransform', 'clearRect', 'strokeRect', 'beginPath', 'closePath', 'moveTo', 'lineTo', 'quadraticCurveTo', 'ellipse', 'setLineDash', 'drawImage', 'save', 'restore', 'rect', 'clip']) {
    t[m] = (/** @type {any[]} */ ...a) => log.push([m, ...a]);
  }
  for (const m of ['stroke', 'fill']) t[m] = () => log.push([m, snap()]);
  t.fillRect = (/** @type {any[]} */ ...a) => log.push(['fillRect', ...a, snap()]);
  t.fillText = (/** @type {any[]} */ ...a) => log.push(['fillText', ...a, snap()]);
  const ctx = new Proxy(t, {
    set(target, k, v) {
      log.push(['set', k, v]);
      target[/** @type {string} */ (k)] = v;
      return true;
    },
  });
  return {
    ctx: /** @type {any} */ (ctx),
    log,
    /** @param {string} name */
    calls: (name) => log.filter((e) => e[0] === name),
  };
}

/**
 * @param {Partial<import('./inkEngine.js').StrokeItem>} [o]
 * @returns {import('./inkEngine.js').StrokeItem}
 */
function stroke(o = {}) {
  return withBBox({
    id: 's',
    kind: 'stroke',
    tool: 'pen',
    color: 'R',
    width: 4,
    opacity: 1,
    dashed: false,
    points: [
      { x: 10, y: 10, p: 0.5, t: 0 },
      { x: 20, y: 12, p: 0.5, t: 8 },
      { x: 30, y: 10, p: 0.5, t: 16 },
    ],
    ...o,
  });
}

const VIEW = { s: 2, tx: -10, ty: -20 };
const BASE = { view: VIEW, dpr: 1.5, canvasW: 300, canvasH: 200, background: /** @type {const} */ ('frame') };

test('검은칠판에서_K는_흰색으로_치환', () => {
  assert.equal(resolveInkColor('K', 'black'), INK_COLORS.W);
  assert.equal(resolveInkColor('K', 'white'), INK_COLORS.K);
  assert.equal(resolveInkColor('K', 'frame'), INK_COLORS.K);
  assert.equal(resolveInkColor('B', 'black'), INK_COLORS.B);
  const r = recorder();
  drawItem(r.ctx, stroke({ color: 'K' }), { background: 'black' });
  assert.equal(r.calls('stroke')[0][1].strokeStyle, '#FFFFFF');
  const t = recorder();
  drawItem(t.ctx, withBBox({ id: 't', kind: 'text', color: 'K', fontFamily: 'IBM Plex Sans KR', fontSize: 20, x: 0, y: 0, w: 10, h: 26, text: '가' }), { background: 'black' });
  assert.equal(t.calls('fillText')[0][4].fillStyle, '#FFFFFF');
});

test('형광펜은_alpha_0_48_butt_검은칠판_0_45_내보내기만_multiply', () => {
  const m = stroke({ tool: 'marker', opacity: 0.38, color: 'Y' });
  const light = recorder();
  drawItem(light.ctx, m, { background: 'white' });
  const s1 = light.calls('stroke')[0][1];
  assert.equal(s1.globalAlpha, 0.48);
  assert.equal(s1.lineCap, 'butt');
  assert.equal(s1.globalCompositeOperation, 'source-over', '층이 나뉜 화면에서는 alpha만');
  const black = recorder();
  drawItem(black.ctx, m, { background: 'black' });
  assert.equal(black.calls('stroke')[0][1].globalAlpha, MARKER_OPACITY_ON_BLACK);
  const exp = recorder();
  drawItem(exp.ctx, m, { background: 'frame', composite: true });
  assert.equal(exp.calls('stroke')[0][1].globalCompositeOperation, 'multiply');
  assert.equal(exp.calls('stroke').length, 1, '한 경로 → 겹친 곳이 진해지지 않음');
});

test('굳힌층_전체그리기는_숨긴항목_빼고_보기변환', () => {
  const r = recorder();
  const items = [stroke({ id: 'a' }), stroke({ id: 'b' }), stroke({ id: 'c' })];
  const drawn = renderItems(r.ctx, items, { ...BASE, hidden: new Set(['b']) });
  assert.equal(drawn, 2);
  assert.deepEqual(r.log[0], ['setTransform', 1, 0, 0, 1, 0, 0]);
  assert.deepEqual(r.log[1], ['clearRect', 0, 0, 300, 200]);
  assert.deepEqual(r.log[2], ['setTransform', 3, 0, 0, 3, -15, -30], 'dpr × 보기');
  assert.equal(r.calls('stroke').length, 2);
  assert.equal(r.calls('quadraticCurveTo').length, 2, '3점 획 = 중점 베지어 1개씩');

  const inc = recorder();
  bakeItem(inc.ctx, stroke(), BASE);
  assert.equal(inc.calls('clearRect').length, 0, '증분은 지우지 않음');
  assert.equal(inc.calls('stroke').length, 1);
});

test('지금획_dirty_rect_이전영역만_지우고_새영역_반환', () => {
  const r = recorder();
  const first = renderActive(r.ctx, { items: [stroke()] }, BASE, null);
  assert.equal(r.calls('clearRect').length, 0);
  // bbox(문서) = x 7.2~32.8, y 7.2~14.8 → 화면(×2 −10, ×2 −20) x 4.4~55.6, y −5.6~9.6 → 여유 8 → 백버퍼 ×1.5(0 아래는 자름)
  assert.deepEqual(first, { x: 0, y: 0, w: 96, h: 27 });
  const second = renderActive(r.ctx, { items: [] }, BASE, first);
  assert.deepEqual(r.calls('clearRect'), [['clearRect', 0, 0, 96, 27]]);
  assert.equal(second, null);
  assert.deepEqual(toCanvasRect({ x: -50, y: -50, w: 10, h: 10 }, 2, 100, 100), null, '화면 밖');
  assert.deepEqual(toCanvasRect({ x: 10.2, y: 5, w: 10, h: 10 }, 2, 100, 100), { x: 20, y: 10, w: 21, h: 20 });

  const sel = recorder();
  renderActive(sel.ctx, { items: [], selectionBox: { x: 0, y: 0, w: 100, h: 50 }, handles: true }, { ...BASE, view: { s: 1, tx: 0, ty: 0 } }, null);
  assert.equal(sel.calls('strokeRect').length, 5, '테두리 1 + 핸들 4');
});

test('점선과_화살표_채운머리_사각형_타원', () => {
  const a = recorder();
  drawItem(a.ctx, withBBox({ id: 'a', kind: 'shape', shape: 'arrow', color: 'O', width: 4, opacity: 1, dashed: true, x1: 0, y1: 0, x2: 100, y2: 0, headLen: 14 }), { background: 'frame' });
  assert.deepEqual(a.calls('setLineDash')[0], ['setLineDash', [10, 8]], '점선 = 굵기 × 2.5 / × 2');
  assert.deepEqual(a.calls('setLineDash')[1], ['setLineDash', []], '머리는 실선');
  assert.equal(a.calls('fill').length, 1);
  const shaftEnd = a.calls('lineTo')[0];
  assert.ok(shaftEnd[1] < 100 && shaftEnd[1] > 85, '몸통은 머리 밑에서 멈춤');
  const r = recorder();
  drawItem(r.ctx, withBBox({ id: 'r', kind: 'shape', shape: 'rect', color: 'B', width: 2, opacity: 1, dashed: false, x1: 50, y1: 60, x2: 10, y2: 20 }), { background: 'frame' });
  assert.deepEqual(r.calls('strokeRect')[0], ['strokeRect', 10, 20, 40, 40], '거꾸로 끈 사각형도 정규화');
  const e = recorder();
  drawItem(e.ctx, withBBox({ id: 'e', kind: 'shape', shape: 'ellipse', color: 'G', width: 2, opacity: 1, dashed: false, x1: 0, y1: 0, x2: 100, y2: 40 }), { background: 'frame' });
  assert.deepEqual(e.calls('ellipse')[0], ['ellipse', 50, 20, 50, 20, 0, 0, Math.PI * 2]);
});

test('필압이_바뀌는_펜은_구간별_굵기_한점은_둥근점', () => {
  const r = recorder();
  drawItem(
    r.ctx,
    stroke({
      points: [
        { x: 0, y: 0, p: 0.2, t: 0 },
        { x: 10, y: 0, p: 0.6, t: 8 },
        { x: 20, y: 0, p: 1, t: 16 },
      ],
    }),
    { background: 'frame' },
  );
  const widths = r.calls('stroke').map((s) => Math.round(s[1].lineWidth * 1000) / 1000);
  assert.deepEqual(widths, [3.68, 4.96], '4 × (0.6 + 0.8 × 구간 평균 필압 0.4 · 0.8)');
  const dot = recorder();
  drawItem(dot.ctx, stroke({ points: [{ x: 5, y: 5, p: 0.5, t: 0 }] }), { background: 'frame' });
  assert.equal(dot.calls('stroke')[0][1].lineCap, 'round');
  assert.equal(dot.calls('lineTo').length, 1);
});

test('배경은_정지화면_이미지_흰_검은_칠판_채움', () => {
  const img = { width: 3840, height: 2160 };
  const f = recorder();
  drawBackground(f.ctx, { background: 'frame', image: /** @type {any} */ (img), view: VIEW, dpr: 1.5, docSize: { w: 1920, h: 1080 }, canvasW: 300, canvasH: 200 });
  assert.deepEqual(f.calls('drawImage')[0], ['drawImage', img, 0, 0, 1920, 1080]);
  assert.deepEqual(f.calls('setTransform').at(-1), ['setTransform', 3, 0, 0, 3, -15, -30], '배경도 같은 변환(판서와 프레임 동기)');
  const b = recorder();
  drawBackground(b.ctx, { background: 'black', view: VIEW, dpr: 1, docSize: { w: 10, h: 10 }, canvasW: 300, canvasH: 200 });
  assert.equal(b.calls('fillRect')[0][5].fillStyle, BOARD_COLORS.black);
  assert.equal(b.calls('drawImage').length, 0);
});

test('글자는_줄마다_fillText_줄높이_1_3_측정기', () => {
  const r = recorder();
  drawItem(r.ctx, withBBox({ id: 't', kind: 'text', color: 'R', fontFamily: 'IBM Plex Sans KR', fontSize: 20, x: 100, y: 50, w: 10, h: 52, text: '핵심\n공식' }), { background: 'frame' });
  const ft = r.calls('fillText');
  assert.equal(ft.length, 2);
  assert.deepEqual(ft.map((c) => [c[1], c[2], Math.round(c[3] * 100) / 100]), [
    ['핵심', 100, 53],
    ['공식', 100, 79],
  ]);
  assert.equal(ft[0][4].font, '20px "IBM Plex Sans KR", sans-serif');
  const measure = createCanvasTextMeasurer(recorder().ctx);
  assert.deepEqual(measure('가나다\n가', 20, 'x'), { w: 30, h: 52 });

  // DZ-06 · CAP-06: fontWeight가 주어지면 그리기와 측정기 모두 굵기를 반영
  const bold = recorder();
  drawItem(
    bold.ctx,
    withBBox({ id: 'tb', kind: 'text', color: 'R', fontFamily: 'Paperlogy', fontWeight: 700, fontSize: 24, x: 0, y: 0, w: 20, h: 31, text: '굵게' }),
    { background: 'frame' },
  );
  assert.equal(bold.calls('fillText')[0][4].font.startsWith('700 24px "Paperlogy"'), true);
  const mr = recorder();
  const measureW = createCanvasTextMeasurer(mr.ctx);
  measureW('가', 24, 'Paperlogy', 600);
  assert.equal(mr.calls('set').find((c) => c[1] === 'font')?.[2].startsWith('600 24px "Paperlogy"'), true);
});

test('내보내기는_물리해상도로_배경과_항목_합성', () => {
  const doc = createInkDocument({ docSize: { w: 1280, h: 720 }, physSize: { w: 1920, h: 1080 }, scale: 1.5 });
  doc.pages[0].items.push(stroke(), stroke({ id: 'm', tool: 'marker', opacity: 0.38 }));
  const img = { width: 1920, height: 1080 };
  const r = recorder();
  renderDocument(r.ctx, doc, { image: /** @type {any} */ (img) });
  assert.deepEqual(r.calls('drawImage')[0], ['drawImage', img, 0, 0, 1920, 1080]);
  assert.ok(r.calls('setTransform').some((c) => c[1] === 1.5 && c[4] === 1.5), '문서 → 물리 ×1.5');
  assert.equal(r.calls('stroke').length, 2);
  assert.equal(r.calls('stroke')[1][1].globalCompositeOperation, 'multiply');
  assert.deepEqual(r.calls('fillRect')[0].slice(1, 5), [0, 0, 1920, 1080], '모니터 전체');
  const board = createInkDocument({ mode: 'board', docSize: { w: 10, h: 10 } });
  board.pages[0].background = 'black';
  const b = recorder();
  renderDocument(b.ctx, board);
  assert.equal(b.calls('fillRect')[0][5].fillStyle, BOARD_COLORS.black);
});

test('확대중_CtrlC_CtrlS도_늘_모니터_전체_view는_쓰지_않는다', () => {
  const doc = createInkDocument({ docSize: { w: 1280, h: 720 }, physSize: { w: 1920, h: 1080 }, scale: 1.5 });
  doc.pages[0].items.push(stroke(), stroke({ id: 'far', points: [{ x: 1200, y: 700, p: 0.5, t: 0 }] }));
  const img = { width: 1920, height: 1080 };
  const plain = recorder();
  renderDocument(plain.ctx, doc, { image: /** @type {any} */ (img) });
  const zoomedDoc = { ...doc, view: { s: 4, tx: -2000, ty: -1500 } };
  const zoomed = recorder();
  renderDocument(zoomed.ctx, zoomedDoc, { image: /** @type {any} */ (img) });
  assert.deepEqual(zoomed.log, plain.log, '확대·이동과 상관없이 같은 합성');
  assert.equal(zoomed.calls('stroke').length, 2, '화면 밖(확대로 안 보이던) 항목도 포함');
  assert.deepEqual(zoomed.calls('drawImage')[0], ['drawImage', img, 0, 0, 1920, 1080]);
});

test('칠판_여러쪽_내보내기는_지금_쪽만_합성한다', () => {
  const board = createInkDocument({
    mode: 'board',
    docSize: { w: 1280, h: 720 },
    physSize: { w: 1280, h: 720 },
    pages: [
      { id: 'page-1', background: 'white', items: [stroke({ id: 'p1-s1' })] },
      { id: 'page-2', background: 'black', items: [stroke({ id: 'p2-s1' }), stroke({ id: 'p2-s2' })] },
    ],
    activePage: 1,
  });
  const r = recorder();
  renderDocument(r.ctx, board);
  assert.equal(r.calls('fillRect')[0][5].fillStyle, BOARD_COLORS.black);
  assert.equal(r.calls('stroke').length, 2, '지금 쪽(2쪽)의 획 2개만 그림');
});

test('비균일_dprX_dprY는_잉크층과_dirty_rect에_축별_적용된다', () => {
  const r = recorder();
  const drawn = renderItems(r.ctx, [stroke()], { ...BASE, dpr: 1.5, dprX: 1.501, dprY: 1.499 });
  assert.equal(drawn, 1);
  const tr = r.calls('setTransform').at(-1);
  assert.ok(tr);
  assert.ok(Math.abs(tr[1] - 3.002) < 1e-9);
  assert.ok(Math.abs(tr[4] - 2.998) < 1e-9);
  assert.ok(Math.abs(tr[5] - -15.01) < 1e-9);
  assert.ok(Math.abs(tr[6] - -29.98) < 1e-9);
  assert.deepEqual(toCanvasRect({ x: 10, y: 10, w: 10, h: 10 }, 1.501, 500, 500, 1.499), { x: 15, y: 14, w: 16, h: 16 });
});

test('모자이크_내보내기_createCanvas_전달시_비회색_샘플링', () => {
  const doc = createInkDocument({ docSize: { w: 100, h: 100 }, physSize: { w: 200, h: 200 }, scale: 2 });
  doc.pages[0].items.push({ id: 'mz', kind: 'mosaic', blockSize: 10, x: 10, y: 10, w: 40, h: 20 });
  const r = recorder();
  const smalls = [];
  const createCanvas = (w, h) => {
    const c = recorder();
    smalls.push([w, h, c]);
    return { width: w, height: h, getContext: () => c.ctx };
  };
  renderDocument(r.ctx, doc, { image: /** @type {any} */ ({ width: 200, height: 200 }), createCanvas });
  assert.equal(smalls.length, 1);
  assert.equal(smalls[0][0], 4);
  assert.equal(smalls[0][1], 2);
  assert.equal(r.calls('drawImage').length, 2, '배경 + 모자이크 축소본 확대');
});

test('칠판_마커_합성규칙_구형마커_고스트_10종템플릿_렌더링', () => {
  // 1) 화면(frame) 내보내기 마커는 multiply, 라이트·다크 칠판 마커는 source-over 통일
  const frameDoc = createInkDocument({ docSize: { w: 100, h: 100 }, physSize: { w: 100, h: 100 }, scale: 1 });
  frameDoc.pages[0].items.push(stroke({ id: 'm-frame', tool: 'marker', opacity: 0.38 }));
  const frameOut = recorder();
  renderDocument(frameOut.ctx, frameDoc, { image: /** @type {any} */ ({ width: 100, height: 100 }) });
  assert.equal(frameOut.calls('stroke')[0][1].globalCompositeOperation, 'multiply');

  for (const bg of ['white-dot', 'black-slate']) {
    const boardDoc = createInkDocument({ mode: 'board', docSize: { w: 100, h: 100 }, physSize: { w: 100, h: 100 }, scale: 1 });
    boardDoc.pages[0].background = bg;
    boardDoc.pages[0].items.push(stroke({ id: `m-${bg}`, tool: 'marker', opacity: 0.38 }));
    const boardOut = recorder();
    renderDocument(boardOut.ctx, boardDoc);
    assert.equal(boardOut.calls('stroke')[0][1].globalCompositeOperation, 'source-over', `${bg} 마커는 source-over`);
  }

  // 2) 구형 ShapeItem 마커(tool 없음, opacity 0.38)는 마커 합성 적용, 고스트 미리보기(id: 'ghost')는 multiply 미적용
  const legacyMarkerShape = withBBox({
    id: 'legacy-shape',
    kind: 'shape',
    shape: 'rect',
    color: 'Y',
    width: 6,
    opacity: 0.38,
    dashed: false,
    x1: 10,
    y1: 10,
    x2: 50,
    y2: 40,
  });
  const legacyRec = recorder();
  drawItem(legacyRec.ctx, legacyMarkerShape, { background: 'frame', composite: true });
  assert.deepEqual(
    legacyRec.calls('set').find((c) => c[1] === 'globalCompositeOperation'),
    ['set', 'globalCompositeOperation', 'multiply'],
  );

  const ghostShape = withBBox({
    id: 'ghost',
    kind: 'shape',
    shape: 'rect',
    color: 'O',
    width: 2,
    opacity: 0.38,
    dashed: false,
    x1: 10,
    y1: 10,
    x2: 50,
    y2: 40,
  });
  const ghostRec = recorder();
  drawItem(ghostRec.ctx, ghostShape, { background: 'frame', composite: true });
  assert.deepEqual(
    ghostRec.calls('set').find((c) => c[1] === 'globalCompositeOperation'),
    ['set', 'globalCompositeOperation', 'source-over'],
  );
  assert.deepEqual(
    ghostRec.calls('set').find((c) => c[1] === 'globalAlpha'),
    ['set', 'globalAlpha', 0.38],
  );

  // 3) 10종 템플릿 전체 renderDocument 실행 및 fallbackHex 채움 검증
  assert.equal(BOARD_TEMPLATE_IDS.length, 10);
  for (const id of BOARD_TEMPLATE_IDS) {
    const doc = createInkDocument({ mode: 'board', docSize: { w: 160, h: 90 }, physSize: { w: 320, h: 180 }, scale: 2 });
    doc.pages[0].background = id;
    doc.pages[0].items.push(stroke({ id: `s-${id}`, color: BOARD_TEMPLATE_MAP[id].recommendedColor }));
    const rec = recorder();
    renderDocument(rec.ctx, doc);
    assert.equal(rec.calls('fillRect')[0][5].fillStyle, BOARD_TEMPLATE_MAP[id].fallbackHex, `${id} 배경 채움`);
    assert.ok(rec.calls('stroke').length >= 1, `${id} 획 렌더링`);
    assert.equal(
      rec.calls('stroke').at(-1)[1].strokeStyle,
      resolveInkColor(BOARD_TEMPLATE_MAP[id].recommendedColor, id),
      `${id} 추천 펜 색상 적용`,
    );
  }

  // 4) minimalSafeOnly: autoInkColor=false 시 일반 색(Y 등)은 원본 유지, W/K만 최소 안전 치환
  const autoY = resolveInkColor('Y', 'white-dot', { tool: 'pen', minimalSafeOnly: false });
  const manualY = resolveInkColor('Y', 'white-dot', { tool: 'pen', minimalSafeOnly: true });
  const manualW = resolveInkColor('W', 'white-dot', { tool: 'pen', minimalSafeOnly: true });
  assert.equal(autoY, '#B45309');
  assert.equal(manualY, INK_COLORS.Y);
  assert.equal(manualW, INK_COLORS.K);
});

test('raw-bgra 지연 캔버스 변환 · zoomLinked bgFailed 투명 처리 · viewBounds 컬링', () => {
  // 1) zoomLinked + bgFailed 시 불투명 placeholder 대신 clearRect로 투명 유지
  const zoomRec = recorder();
  drawBackground(zoomRec.ctx, {
    background: 'frame',
    image: null,
    zoomLinked: true,
    bgFailed: true,
    view: { s: 1, tx: 0, ty: 0 },
    dpr: 1,
    docSize: { w: 100, h: 100 },
    canvasW: 100,
    canvasH: 100,
  });
  assert.equal(zoomRec.calls('fillRect').length, 0);
  assert.deepEqual(zoomRec.calls('clearRect')[0], ['clearRect', 0, 0, 100, 100]);

  // 2) raw-bgra 이미지는 drawBackground가 toCanvasSource로 변환해 그린다
  let converted = 0;
  const fakeCanvas = { width: 10, height: 10, naturalWidth: 10, naturalHeight: 10 };
  const rawImg = {
    kind: 'raw-bgra',
    width: 10,
    height: 10,
    toCanvasSource() {
      converted += 1;
      return fakeCanvas;
    },
  };
  const bgRec = recorder();
  drawBackground(bgRec.ctx, {
    background: 'frame',
    image: rawImg,
    view: { s: 1, tx: 0, ty: 0 },
    dpr: 1,
    docSize: { w: 10, h: 10 },
    canvasW: 10,
    canvasH: 10,
  });
  assert.equal(converted, 1);
  assert.equal(bgRec.calls('drawImage')[0][1], fakeCanvas);

  // 3) renderItems의 viewBounds 컬링은 화면 밖 항목을 건너뛴다
  const itemIn = withBBox(stroke({ id: 'in', points: [{ x: 10, y: 10, p: 0.5 }, { x: 20, y: 20, p: 0.5 }] }));
  const itemOut = withBBox(stroke({ id: 'out', points: [{ x: 500, y: 500, p: 0.5 }, { x: 520, y: 520, p: 0.5 }] }));
  const cullRec = recorder();
  const drawnCount = renderItems(cullRec.ctx, [itemIn, itemOut], {
    background: 'frame',
    view: { s: 1, tx: 0, ty: 0 },
    dpr: 1,
    canvasW: 100,
    canvasH: 100,
    viewBounds: { x: 0, y: 0, w: 100, h: 100 },
  });
  assert.equal(drawnCount, 1);
  assert.equal(cullRec.calls('stroke').length, 1);
});

test('drawMosaic은 imageOriginX/Y 오프셋으로 음수 문서 좌표와 모니터 경계 클리핑을 처리한다', () => {
  const mkSmall = () => {
    const sub = recorder();
    return () => ({ getContext: () => sub.ctx, _rec: sub });
  };
  const img = { width: 200, height: 100 };

  // 1) anchor가 모니터 안쪽(x=50, y=20 CSS)에 있어 음수 문서 좌표(-30, -10)에 그리는 경우
  const r1 = recorder();
  const small1 = mkSmall();
  drawItem(
    r1.ctx,
    withBBox({ id: 'm1', kind: 'mosaic', x: -30, y: -10, w: 40, h: 20, blockSize: 10 }),
    { background: 'frame', image: img, imageScale: 2, imageOriginX: -50, imageOriginY: -20, createCanvas: small1 },
  );
  const dst1 = r1.calls('drawImage');
  assert.equal(dst1.length, 1);
  assert.deepEqual(dst1[0].slice(6, 10), [-30, -10, 40, 20]);

  // 2) 왼쪽 모니터 경계를 넘는 모자이크(x=-60, w=30, originX=-50)는 유효 소스 [0..40]만 샘플링
  const r2 = recorder();
  const slogs = [];
  const createCanvas2 = (/** @type {number} */ w, /** @type {number} */ h) => {
    const sub = recorder();
    slogs.push([w, h, sub]);
    return { getContext: () => sub.ctx };
  };
  drawItem(
    r2.ctx,
    withBBox({ id: 'm2', kind: 'mosaic', x: -60, y: 0, w: 30, h: 10, blockSize: 10 }),
    { background: 'frame', image: img, imageScale: 2, imageOriginX: -50, imageOriginY: -20, createCanvas: createCanvas2 },
  );
  assert.equal(slogs.length, 1);
  assert.deepEqual(slogs[0][2].calls('drawImage')[0].slice(2, 6), [0, 40, 40, 20]);
  assert.deepEqual(r2.calls('drawImage')[0].slice(6, 10), [-50, 0, 20, 10]);

  // 3) 이미지 영역을 완전히 벗어나면 그리지 않는다
  const r3 = recorder();
  drawItem(
    r3.ctx,
    withBBox({ id: 'm3', kind: 'mosaic', x: -120, y: 0, w: 20, h: 10, blockSize: 10 }),
    { background: 'frame', image: img, imageScale: 2, imageOriginX: -50, imageOriginY: -20, createCanvas: mkSmall() },
  );
  assert.equal(r3.calls('drawImage').length, 0);
});

test('drawBackground transparentWhenLoading=true는 로딩 중 투명 유지, bgFailed 시 플레이스홀더 표시', () => {
  const loadingRec = recorder();
  drawBackground(loadingRec.ctx, {
    background: 'frame',
    image: null,
    bgFailed: false,
    transparentWhenLoading: true,
    view: { s: 1, tx: 0, ty: 0 },
    dpr: 1,
    docSize: { w: 100, h: 100 },
    canvasW: 100,
    canvasH: 100,
  });
  assert.equal(loadingRec.calls('fillRect').length, 0);
  assert.deepEqual(loadingRec.calls('clearRect')[0], ['clearRect', 0, 0, 100, 100]);

  const failedRec = recorder();
  drawBackground(failedRec.ctx, {
    background: 'frame',
    image: null,
    bgFailed: true,
    zoomLinked: false,
    transparentWhenLoading: true,
    view: { s: 1, tx: 0, ty: 0 },
    dpr: 1,
    docSize: { w: 100, h: 100 },
    canvasW: 100,
    canvasH: 100,
  });
  assert.equal(failedRec.calls('fillRect').length, 1);
  assert.equal(failedRec.calls('clearRect').length, 0);
});

test('A-06: renderActive는 movedItems + moveOffset을 ctx.translate로 복제 없이 그린다', () => {
  const rec = recorder();
  rec.ctx.translate = (/** @type {number} */ dx, /** @type {number} */ dy) => rec.log.push(['translate', dx, dy]);
  const s = stroke({ id: 'mv1' });
  const dirty = renderActive(
    rec.ctx,
    {
      items: [],
      movedItems: [s],
      moveOffset: { dx: 42, dy: 25 },
      selectionBox: { x: 52, y: 35, w: 20, h: 2 },
    },
    BASE,
    null,
  );
  assert.ok(dirty, 'dirty rect 반환');
  assert.deepEqual(rec.calls('translate'), [['translate', 42, 25]]);
  assert.equal(rec.calls('stroke').length, 1);
});

test('A-03: renderItemsDirty는 dirty 패딩 클립 영역 내 겹치는 항목만 원래 z-order로 재그린다', async () => {
  const mod = await import('./canvasRender.js');
  assert.equal(typeof mod.renderItemsDirty, 'function', 'renderItemsDirty 함수가 있어야 한다');

  const rec = recorder();
  const sFar = stroke({ id: 'far', color: 'B', points: [{ x: 800, y: 800, p: 0.5, t: 0 }, { x: 900, y: 800, p: 0.5, t: 8 }] });
  const m1 = stroke({ id: 'm1', tool: 'marker', color: 'Y', opacity: 0.38, width: 16, points: [{ x: 10, y: 10, p: 0.5, t: 0 }, { x: 80, y: 40, p: 0.5, t: 8 }] });
  const sMid = stroke({ id: 'mid', color: 'R', points: [{ x: 30, y: 20, p: 0.5, t: 0 }, { x: 60, y: 20, p: 0.5, t: 8 }] });
  const m2 = stroke({ id: 'm2', tool: 'marker', color: 'G', opacity: 0.38, width: 16, points: [{ x: 20, y: 30, p: 0.5, t: 0 }, { x: 90, y: 10, p: 0.5, t: 8 }] });

  const drawn = mod.renderItemsDirty(
    rec.ctx,
    [sFar, m1, sMid, m2],
    sMid.bbox,
    { view: { s: 1, tx: 0, ty: 0 }, dpr: 1, canvasW: 1000, canvasH: 1000, background: 'frame', hidden: new Set(['mid']) },
  );
  assert.equal(drawn, 2, 'far와 hidden(mid)은 건너뛰고 겹치는 m1, m2만 그림');
  assert.equal(rec.calls('clip').length, 1);
  assert.equal(rec.calls('rect').length, 1);
  const clipRect = rec.calls('rect')[0].slice(1);
  assert.ok(clipRect[0] <= sMid.bbox.x - 4 && clipRect[1] <= sMid.bbox.y - 4, 'dirty 패딩 적용');
  const strokeColors = rec.calls('stroke').map((c) => c[1].strokeStyle);
  assert.deepEqual(strokeColors, [INK_COLORS.Y, INK_COLORS.G], '원래 z-order(m1 -> m2) 유지');
});

test('A-03: renderActiveIncremental은 불투명 펜만 상수 stroke()로 증분 렌더링하고 비대상 시 폴백한다', async () => {
  const mod = await import('./canvasRender.js');
  assert.equal(typeof mod.renderActiveIncremental, 'function', 'renderActiveIncremental 함수가 있어야 한다');

  const rec = recorder();
  const pts = [];
  let state = null;
  let prevDirty = null;
  /** @type {number[]} */
  const strokesPerStep = [];

  for (let i = 0; i < 60; i++) {
    pts.push({ x: 10 + i * 3, y: 20 + Math.sin(i * 0.3) * 10, p: 0.5, t: i * 8 });
    const item = withBBox({
      id: 'preview',
      gestureSeq: 1,
      kind: 'stroke',
      tool: 'pen',
      color: 'K',
      width: 4,
      opacity: 1,
      dashed: false,
      points: pts,
    });
    const before = rec.calls('stroke').length;
    const res = mod.renderActiveIncremental(
      rec.ctx,
      { items: [item] },
      { view: { s: 1, tx: 0, ty: 0 }, dpr: 1, canvasW: 400, canvasH: 300, background: 'frame' },
      prevDirty,
      state,
    );
    prevDirty = res.dirty;
    state = res.incState;
    strokesPerStep.push(rec.calls('stroke').length - before);
  }
  assert.ok(strokesPerStep[10] <= 2 && strokesPerStep[50] <= 2 && strokesPerStep[59] <= 2, `M과 무관한 상수 stroke(): ${strokesPerStep.slice(-5)}`);
  assert.ok(state !== null);

  // 형광펜/점선은 증분 상태 리셋(incState = null)
  const markerRes = mod.renderActiveIncremental(
    rec.ctx,
    {
      items: [withBBox({ id: 'preview', gestureSeq: 2, kind: 'stroke', tool: 'marker', color: 'Y', width: 12, opacity: 0.38, dashed: false, points: pts })],
    },
    { view: { s: 1, tx: 0, ty: 0 }, dpr: 1, canvasW: 400, canvasH: 300, background: 'frame' },
    prevDirty,
    state,
  );
  assert.equal(markerRes.incState, null);
});

test('P1-2: cachePath 활성 시 가변 필압 확정 펜 획을 양자화 Path2D 묶음으로 캐싱해 드로우콜을 상수 개수로 줄인다', () => {
  const prevPath2D = globalThis.Path2D;
  const prevCtx2D = globalThis.CanvasRenderingContext2D;
  let constructedPaths = 0;
  let strokeCalls = 0;

  class MockPath2D {
    constructor() {
      constructedPaths += 1;
      this.ops = 0;
    }
    moveTo() {
      this.ops += 1;
    }
    lineTo() {
      this.ops += 1;
    }
  }
  class MockCtx2D {
    save() {}
    restore() {}
    setLineDash() {}
    stroke(p) {
      assert.ok(p instanceof MockPath2D);
      strokeCalls += 1;
    }
  }

  globalThis.Path2D = /** @type {any} */ (MockPath2D);
  globalThis.CanvasRenderingContext2D = /** @type {any} */ (MockCtx2D);
  try {
    const pts = [];
    for (let i = 0; i < 120; i++) {
      pts.push({ x: i * 2, y: Math.sin(i * 0.2) * 10, p: 0.1 + (i / 119) * 0.9, t: i * 4 });
    }
    const item = stroke({ id: 'var-cached', width: 6, points: pts });
    const ctx = /** @type {any} */ (new MockCtx2D());

    drawItem(ctx, item, { background: 'frame', cachePath: true });
    const firstConstructed = constructedPaths;
    const firstStrokes = strokeCalls;
    assert.ok(firstStrokes > 1 && firstStrokes <= 16, `120점 가변 필압 획도 16회 이하 드로우콜(${firstStrokes})`);

    drawItem(ctx, item, { background: 'frame', cachePath: true });
    assert.equal(constructedPaths, firstConstructed, '재렌더 시 새 Path2D를 만들지 않고 WeakMap 캐시 재사용');
    assert.equal(strokeCalls, firstStrokes * 2);
  } finally {
    if (prevPath2D === undefined) delete /** @type {any} */ (globalThis).Path2D;
    else globalThis.Path2D = prevPath2D;
    if (prevCtx2D === undefined) delete /** @type {any} */ (globalThis).CanvasRenderingContext2D;
    else globalThis.CanvasRenderingContext2D = prevCtx2D;
  }
});


test('A-10: drawMosaic은 raw-bgra 이미지에서 전체 toCanvasSource 대신 toRegionCanvas만 사용한다', () => {
  let fullCalled = 0;
  let regionCalled = 0;
  const regionSub = recorder();
  const regCanvas = { width: 42, height: 22, getContext: () => regionSub.ctx };
  const rawImg = {
    kind: 'raw-bgra',
    width: 1920,
    height: 1080,
    toCanvasSource() {
      fullCalled++;
      throw new Error('should not decode full 4K canvas for mosaic');
    },
    toRegionCanvas(sx, sy, sw, sh) {
      regionCalled++;
      return { canvas: regCanvas, x: Math.floor(sx), y: Math.floor(sy), w: Math.ceil(sw), h: Math.ceil(sh) };
    },
  };
  const smallRec = recorder();
  const outRec = recorder();
  drawItem(
    outRec.ctx,
    withBBox({ id: 'm-raw', kind: 'mosaic', x: 100, y: 200, w: 40, h: 20, blockSize: 10 }),
    {
      background: 'frame',
      image: /** @type {any} */ (rawImg),
      imageScale: 1,
      imageOriginX: 0,
      imageOriginY: 0,
      createCanvas: () => ({ getContext: () => smallRec.ctx }),
    },
  );
  assert.equal(fullCalled, 0);
  assert.equal(regionCalled, 1);
  assert.equal(smallRec.calls('drawImage').length, 1);
  assert.equal(smallRec.calls('drawImage')[0][1], regCanvas);
  assert.equal(outRec.calls('drawImage').length, 1);
});

test('N-06: exportDrawDocumentRgba는 frame+raw-bgra 내보내기에서 4K 전체 캔버스 getImageData 없이 RGBA 버퍼를 생성한다', async () => {
  const mod = await import('./canvasRender.js');
  assert.equal(typeof mod.exportDrawDocumentRgba, 'function');

  const w = 1000;
  const h = 600;
  const bgra = new Uint8Array(w * h * 4);
  for (let i = 0; i < w * h * 4; i += 4) {
    bgra[i] = 50; // B
    bgra[i + 1] = 100; // G
    bgra[i + 2] = 150; // R
    bgra[i + 3] = 0;
  }
  const { createRawBgraImage } = await import('../../../../ink-client/src/drawFrame.js');
  const rawImg = createRawBgraImage(bgra, w, h);

  /** @type {Array<[number, number]>} */
  const allocSizes = [];
  const createCanvas = (/** @type {number} */ cw, /** @type {number} */ ch) => {
    allocSizes.push([cw, ch]);
    const sub = recorder();
    sub.ctx.getImageData = (_x, _y, gw, gh) => ({ data: new Uint8ClampedArray(gw * gh * 4), width: gw, height: gh });
    return { width: cw, height: ch, getContext: () => sub.ctx };
  };

  // 1) 빈 문서: 캔버스 0개 할당, 배경 RGB 직접 스왑
  const emptyDoc = {
    schemaVersion: 1,
    id: 'e1',
    mode: /** @type {const} */ ('draw'),
    monitorId: 0,
    layoutFingerprint: '',
    docSize: { w, h },
    physSize: { w, h },
    scale: 1,
    frameId: null,
    background: /** @type {const} */ ('frame'),
    pages: [{ id: 'p0', background: /** @type {const} */ ('frame'), items: [] }],
    activePage: 0,
    view: { s: 1, tx: 0, ty: 0 },
  };
  const emptyRgba = mod.exportDrawDocumentRgba(emptyDoc, { image: /** @type {any} */ (rawImg), createCanvas });
  assert.equal(allocSizes.length, 0);
  assert.deepEqual(Array.from(emptyRgba?.slice(0, 4) ?? []), [150, 100, 50, 255]);

  // 2) 작은 획 1건: 전체 1000×600이 아닌 dirty bbox 캔버스만 할당
  const smallDoc = {
    ...emptyDoc,
    pages: [
      {
        id: 'p0',
        background: /** @type {const} */ ('frame'),
        items: [
          withBBox({
            id: 's1',
            kind: 'stroke',
            tool: 'pen',
            color: 'R',
            width: 4,
            opacity: 1,
            dashed: false,
            points: [
              { x: 100, y: 100, p: 0.5, t: 0 },
              { x: 160, y: 140, p: 0.5, t: 10 },
            ],
          }),
        ],
      },
    ],
  };
  const smallRgba = mod.exportDrawDocumentRgba(smallDoc, { image: /** @type {any} */ (rawImg), createCanvas });
  assert.ok(smallRgba && smallRgba.length === w * h * 4);
  assert.ok(allocSizes.every(([cw, ch]) => cw < 400 && ch < 400), `소형 dirty 캔버스만 사용: ${JSON.stringify(allocSizes)}`);
});

// ─────────────── 실제 픽셀 버퍼로 보는 회귀 시험 ───────────────

/** '#RRGGBB' → [r, g, b, 255]. 다른 형식은 null(칠하지 않음). @param {unknown} c */
function parseHex(c) {
  if (typeof c !== 'string') return null;
  const m = /^#([0-9a-f]{6})$/i.exec(c.trim());
  if (!m) return null;
  const n = parseInt(m[1], 16);
  return [(n >> 16) & 255, (n >> 8) & 255, n & 255, 255];
}

/**
 * 진짜 RGBA 버퍼를 가진 최소 캔버스. clearRect·fillRect·putImageData·getImageData·drawImage(최근접 표본)는 픽셀을 바꾸고,
 * 경로 stroke()는 지나간 꼭짓점 픽셀만 칠한다. 변환은 이동·배율만(회전 없음). 크기를 바꾸면 브라우저처럼 비워진다.
 */
class PixelCanvas {
  /** @param {number} [w] @param {number} [h] */
  constructor(w = 0, h = 0) {
    this._w = Math.max(0, Math.floor(w));
    this._h = Math.max(0, Math.floor(h));
    this.data = new Uint8ClampedArray(this._w * this._h * 4);
    /** @type {any} */
    this._ctx = null;
  }
  get width() {
    return this._w;
  }
  set width(v) {
    this._w = Math.max(0, Math.floor(v));
    this._clear();
  }
  get height() {
    return this._h;
  }
  set height(v) {
    this._h = Math.max(0, Math.floor(v));
    this._clear();
  }
  _clear() {
    this.data = new Uint8ClampedArray(this._w * this._h * 4);
    this._ctx?._reset();
  }
  getContext() {
    if (!this._ctx) this._ctx = pixelCtx(this);
    return this._ctx;
  }
}

/** @param {PixelCanvas} cv */
function pixelCtx(cv) {
  let m = [1, 0, 0, 1, 0, 0];
  /** @type {number[][]} */
  const stack = [];
  /** @type {Array<[number, number]>} */
  let path = [];
  /** @returns {[number, number]} */
  const dev = (/** @type {number} */ x, /** @type {number} */ y) => [m[0] * x + m[4], m[3] * y + m[5]];
  const put = (/** @type {number} */ x, /** @type {number} */ y, /** @type {number[]} */ c, alpha = 1) => {
    if (x < 0 || y < 0 || x >= cv.width || y >= cv.height) return;
    const i = (y * cv.width + x) * 4;
    const d = cv.data;
    const a = (c[3] / 255) * alpha;
    for (let k = 0; k < 3; k++) d[i + k] = Math.round(c[k] * a + d[i + k] * (1 - a));
    d[i + 3] = Math.round(255 * (a + (d[i + 3] / 255) * (1 - a)));
  };
  /** 장치 사각형 순회. @param {number} x @param {number} y @param {number} w @param {number} h @param {(px: number, py: number) => void} fn */
  const each = (x, y, w, h, fn) => {
    const [ax, ay] = dev(x, y);
    const [bx, by] = dev(x + w, y + h);
    const x0 = Math.max(0, Math.round(Math.min(ax, bx)));
    const x1 = Math.min(cv.width, Math.round(Math.max(ax, bx)));
    const y0 = Math.max(0, Math.round(Math.min(ay, by)));
    const y1 = Math.min(cv.height, Math.round(Math.max(ay, by)));
    for (let py = y0; py < y1; py++) for (let px = x0; px < x1; px++) fn(px, py);
  };
  /** @type {Record<string, any>} */
  const t = {
    canvas: cv,
    globalAlpha: 1,
    globalCompositeOperation: 'source-over',
    fillStyle: '#000000',
    strokeStyle: '#000000',
    lineWidth: 1,
    imageSmoothingEnabled: true,
    font: '10px sans-serif',
    _reset() {
      m = [1, 0, 0, 1, 0, 0];
      stack.length = 0;
      path = [];
    },
    setTransform(/** @type {number[]} */ ...a) {
      m = a.slice(0, 6);
    },
    translate(/** @type {number} */ x, /** @type {number} */ y) {
      m[4] += m[0] * x;
      m[5] += m[3] * y;
    },
    scale(/** @type {number} */ x, /** @type {number} */ y) {
      m[0] *= x;
      m[3] *= y;
    },
    save() {
      stack.push(m.slice());
    },
    restore() {
      const s = stack.pop();
      if (s) m = s;
    },
    beginPath() {
      path = [];
    },
    moveTo(/** @type {number} */ x, /** @type {number} */ y) {
      path.push(dev(x, y));
    },
    lineTo(/** @type {number} */ x, /** @type {number} */ y) {
      path.push(dev(x, y));
    },
    quadraticCurveTo(/** @type {number} */ _cx, /** @type {number} */ _cy, /** @type {number} */ x, /** @type {number} */ y) {
      path.push(dev(x, y));
    },
    stroke() {
      const c = parseHex(t.strokeStyle);
      if (c) for (const [x, y] of path) put(Math.floor(x), Math.floor(y), c, t.globalAlpha);
    },
    clearRect(/** @type {number} */ x, /** @type {number} */ y, /** @type {number} */ w, /** @type {number} */ h) {
      each(x, y, w, h, (px, py) => cv.data.fill(0, (py * cv.width + px) * 4, (py * cv.width + px) * 4 + 4));
    },
    fillRect(/** @type {number} */ x, /** @type {number} */ y, /** @type {number} */ w, /** @type {number} */ h) {
      const c = parseHex(t.fillStyle);
      if (c) each(x, y, w, h, (px, py) => put(px, py, c, t.globalAlpha));
    },
    createImageData(/** @type {number} */ w, /** @type {number} */ h) {
      return { width: w, height: h, data: new Uint8ClampedArray(w * h * 4) };
    },
    putImageData(/** @type {any} */ img, /** @type {number} */ dx, /** @type {number} */ dy) {
      for (let r = 0; r < img.height; r++) {
        for (let c = 0; c < img.width; c++) {
          const x = dx + c;
          const y = dy + r;
          if (x < 0 || y < 0 || x >= cv.width || y >= cv.height) continue;
          const s = (r * img.width + c) * 4;
          cv.data.set(img.data.subarray(s, s + 4), (y * cv.width + x) * 4);
        }
      }
    },
    getImageData(/** @type {number} */ x, /** @type {number} */ y, /** @type {number} */ w, /** @type {number} */ h) {
      const out = new Uint8ClampedArray(w * h * 4);
      for (let r = 0; r < h; r++) {
        for (let c = 0; c < w; c++) {
          const sx = x + c;
          const sy = y + r;
          if (sx < 0 || sy < 0 || sx >= cv.width || sy >= cv.height) continue;
          const s = (sy * cv.width + sx) * 4;
          out.set(cv.data.subarray(s, s + 4), (r * w + c) * 4);
        }
      }
      return { width: w, height: h, data: out };
    },
    drawImage(/** @type {any} */ src, /** @type {number[]} */ ...a) {
      const srcW = src.width;
      const srcH = src.height;
      const sdata = src.data.slice(); // 자기 자신을 그려도 원본을 먼저 떠 둔다
      let [sx, sy, sw, sh] = [0, 0, srcW, srcH];
      let dx;
      let dy;
      let dw;
      let dh;
      if (a.length === 2) [dx, dy, dw, dh] = [a[0], a[1], srcW, srcH];
      else if (a.length === 4) [dx, dy, dw, dh] = a;
      else [sx, sy, sw, sh, dx, dy, dw, dh] = a;
      const [X0, Y0] = dev(dx, dy);
      const [X1, Y1] = dev(dx + dw, dy + dh);
      each(dx, dy, dw, dh, (px, py) => {
        const u = Math.floor(sx + ((px + 0.5 - X0) / (X1 - X0)) * sw);
        const v = Math.floor(sy + ((py + 0.5 - Y0) / (Y1 - Y0)) * sh);
        if (u < 0 || v < 0 || u >= srcW || v >= srcH) return;
        const i = (v * srcW + u) * 4;
        put(px, py, [sdata[i], sdata[i + 1], sdata[i + 2], sdata[i + 3]], t.globalAlpha);
      });
    },
    measureText(/** @type {string} */ s) {
      return { width: String(s).length * 10 };
    },
  };
  return new Proxy(t, {
    get(target, k) {
      return k in target ? target[/** @type {string} */ (k)] : () => {};
    },
  });
}

/**
 * 한 색으로 채운 BGRA 원시 프레임.
 * @param {number} w @param {number} h @param {[number, number, number]} rgb
 */
async function uniformRawFrame(w, h, [r, g, b]) {
  const { createRawBgraImage } = await import('../../../../ink-client/src/drawFrame.js');
  const bgra = new Uint8Array(w * h * 4);
  for (let i = 0; i < bgra.length; i += 4) {
    bgra[i] = b;
    bgra[i + 1] = g;
    bgra[i + 2] = r;
    bgra[i + 3] = 255;
  }
  return createRawBgraImage(bgra, w, h);
}

/** 이 시험 동안만 OffscreenCanvas를 PixelCanvas로(원시 프레임 영역 변환의 기본 팩토리). @param {() => Promise<void> | void} fn */
async function withPixelOffscreen(fn) {
  const g = /** @type {any} */ (globalThis);
  const prev = g.OffscreenCanvas;
  g.OffscreenCanvas = PixelCanvas;
  try {
    await fn();
  } finally {
    if (prev === undefined) delete g.OffscreenCanvas;
    else g.OffscreenCanvas = prev;
  }
}

test('회귀: 판서 Ctrl+C·Ctrl+S 작은 패치 경로는 배경 픽셀을 지우지 않고 그 위에 항목을 그린다', async () => {
  const { exportDrawDocumentRgba } = await import('./canvasRender.js');
  const w = 200;
  const h = 150;
  const bg = [150, 100, 50, 255];
  const raw = await uniformRawFrame(w, h, [150, 100, 50]);
  const doc = {
    ...createInkDocument({ docSize: { w, h } }),
    physSize: { w, h },
  };
  doc.pages[0].items = [
    withBBox({ id: 'm1', kind: 'mosaic', x: 20, y: 20, w: 16, h: 16, blockSize: 8 }),
    stroke({
      id: 's1',
      points: [
        { x: 100, y: 70, p: 0.5, t: 0 },
        { x: 110, y: 74, p: 0.5, t: 8 },
        { x: 120, y: 80, p: 0.5, t: 16 },
      ],
    }),
  ];
  /** @type {Array<[number, number]>} */
  const allocs = [];
  await withPixelOffscreen(() => {
    const rgba = exportDrawDocumentRgba(/** @type {any} */ (doc), {
      image: raw,
      createCanvas: (cw, ch) => {
        allocs.push([cw, ch]);
        return new PixelCanvas(cw, ch);
      },
    });
    assert.ok(rgba && rgba.length === w * h * 4);
    const px = (/** @type {number} */ x, /** @type {number} */ y) => Array.from(rgba.subarray((y * w + x) * 4, (y * w + x) * 4 + 4));
    assert.ok(allocs.some(([cw, ch]) => cw > 1 && cw < w && ch < h), `작은 패치 경로를 탔어야 한다: ${JSON.stringify(allocs)}`);
    // 패치 안이지만 항목이 없는 곳: 배경 그대로(수정 전에는 renderItems가 지워 [0, 0, 0, 0] 사각 구멍)
    assert.deepEqual(px(60, 50), bg);
    assert.deepEqual(px(18, 18), bg);
    // 패치 밖: 배경
    assert.deepEqual(px(5, 140), bg);
    // 모자이크 칸: 바탕을 떠서 다시 깐다(한 색 바탕이므로 같은 색)
    assert.deepEqual(px(25, 25), bg);
    // 획은 배경 위에
    assert.deepEqual(px(100, 70), parseHex(resolveInkColor('R', 'frame', { tool: 'pen' })));
  });
});

test('회귀: 모자이크 raw 경로는 같은 캔버스를 돌려주는 재사용 팩토리를 받아도 영역 픽셀을 지우지 않는다', async () => {
  const raw = await uniformRawFrame(64, 48, [200, 80, 40]);
  await withPixelOffscreen(() => {
    // AnnotateLayer·DrawCanvas의 createMosaicScratch와 같은 모양: 늘 같은 캔버스, 크기가 다를 때만 바꿈(=비워짐)
    const scratch = new PixelCanvas(1, 1);
    const sameCanvas = (/** @type {number} */ cw, /** @type {number} */ ch) => {
      if (scratch.width !== cw) scratch.width = cw;
      if (scratch.height !== ch) scratch.height = ch;
      return scratch;
    };
    const out = new PixelCanvas(64, 48);
    const ctx = out.getContext();
    drawItem(ctx, withBBox({ id: 'm', kind: 'mosaic', x: 8, y: 8, w: 32, h: 24, blockSize: 8 }), {
      background: 'frame',
      image: raw,
      imageScale: 1,
      createCanvas: sameCanvas,
    });
    const px = (/** @type {number} */ x, /** @type {number} */ y) => Array.from(out.data.subarray((y * 64 + x) * 4, (y * 64 + x) * 4 + 4));
    assert.deepEqual(px(20, 20), [200, 80, 40, 255], '모자이크 칸이 원본 색으로 보여야 한다(수정 전: 투명)');
    assert.deepEqual(px(38, 30), [200, 80, 40, 255]);
    assert.deepEqual(px(2, 2), [0, 0, 0, 0], '모자이크 밖은 그대로');
  });
});

test('회귀: 판서 내보내기 작은 패치는 지금 글꼴로 글자 폭을 다시 재 범위를 잡는다(글꼴 폴백·늦은 로드)', async () => {
  const { exportDrawDocumentRgba } = await import('./canvasRender.js');
  const w = 400;
  const h = 300;
  const raw = await uniformRawFrame(w, h, [10, 20, 30]);
  const doc = { ...createInkDocument({ docSize: { w, h } }), physSize: { w, h } };
  // item.w(30)는 입력 때 잰 값 — 지금 글꼴(측정기: 글자당 10px)로는 100px
  doc.pages[0].items = [withBBox({ id: 't1', kind: 'text', color: 'B', fontFamily: 'Missing Font', fontSize: 20, x: 100, y: 100, w: 30, h: 26, text: 'WWWWWWWWWW' })];
  /** @type {Array<[number, number]>} */
  const allocs = [];
  await withPixelOffscreen(() => {
    exportDrawDocumentRgba(/** @type {any} */ (doc), {
      image: raw,
      createCanvas: (cw, ch) => {
        allocs.push([cw, ch]);
        return new PixelCanvas(cw, ch);
      },
    });
  });
  const patch = allocs.find(([cw, ch]) => cw > 1 && ch > 1);
  assert.ok(patch, JSON.stringify(allocs));
  // 패치 왼쪽 = 100 - 12 - 4 = 84 → 오른쪽 끝(200 + 여백)까지 덮으려면 폭 ≥ 116(수정 전: 62)
  assert.ok(patch[0] >= 116 && patch[0] < w, `글자 끝까지 덮는 패치 폭: ${patch[0]}`);
});

test('확대·이동 view 전달 시 renderDocument와 exportDrawDocumentRgba가 현재 시야 그대로 합성한다', async () => {
  const { exportDrawDocumentRgba } = await import('./canvasRender.js');
  const { createRawBgraImage } = await import('../../../../ink-client/src/drawFrame.js');

  const doc = createInkDocument({ docSize: { w: 200, h: 100 }, physSize: { w: 200, h: 100 }, scale: 1 });
  doc.pages[0].items.push(stroke({ id: 'zoom-s', points: [{ x: 110, y: 20, p: 0.5, t: 0 }, { x: 130, y: 20, p: 0.5, t: 8 }] }));
  const view = { s: 2, tx: -200, ty: 0 };

  const r = recorder();
  renderDocument(r.ctx, doc, { image: /** @type {any} */ ({ width: 200, height: 100 }), view });
  assert.ok(
    r.calls('setTransform').some((c) => c[1] === 2 && c[4] === 2 && c[5] === -200 && c[6] === 0),
    `view 변환이 배경과 항목에 적용되어야 한다: ${JSON.stringify(r.calls('setTransform'))}`,
  );
  assert.deepEqual(r.calls('drawImage')[0].slice(2), [0, 0, 200, 100], '확대 시 문서 논리 크기로 배경을 그린다');

  // raw-bgra: 왼쪽 절반(x<100) 빨강, 오른쪽 절반(x>=100) 파랑
  const bgra = new Uint8Array(200 * 100 * 4);
  for (let y = 0; y < 100; y++) {
    for (let x = 0; x < 200; x++) {
      const i = (y * 200 + x) * 4;
      if (x < 100) {
        bgra[i] = 0;
        bgra[i + 1] = 0;
        bgra[i + 2] = 255;
      } else {
        bgra[i] = 255;
        bgra[i + 1] = 0;
        bgra[i + 2] = 0;
      }
      bgra[i + 3] = 255;
    }
  }
  const raw = createRawBgraImage(bgra, 200, 100);
  const emptyZoomDoc = createInkDocument({ docSize: { w: 200, h: 100 }, physSize: { w: 200, h: 100 }, scale: 1 });
  emptyZoomDoc.pages[0].items.push(stroke({ id: 'zs', points: [{ x: 110, y: 25, p: 0.5, t: 0 }, { x: 120, y: 25, p: 0.5, t: 8 }] }));
  await withPixelOffscreen(() => {
    const rgba = exportDrawDocumentRgba(emptyZoomDoc, {
      image: raw,
      view,
      createCanvas: (cw, ch) => new PixelCanvas(cw, ch),
    });
    assert.ok(rgba && rgba.length === 200 * 100 * 4);
    const px = (/** @type {number} */ x, /** @type {number} */ y) => Array.from(rgba.subarray((y * 200 + x) * 4, (y * 200 + x) * 4 + 4));
    // view { s: 2, tx: -200, ty: 0 } 이므로 출력 x=10 은 원본 x=105(파랑), 출력 (20, 50) 은 문서 꼭짓점 (110, 25)의 펜 획
    assert.deepEqual(px(10, 80), [0, 0, 255, 255], '확대된 시야의 오른쪽 절반이 출력 왼쪽에 그려져야 한다');
    assert.deepEqual(px(20, 50), parseHex(resolveInkColor('R', 'frame', { tool: 'pen' })), '확대된 좌표의 판서 획도 확대 위치에 그려져야 한다');
  });

  // 칠판(board) 확대 합성도 동일하게 view가 적용된다
  const boardDoc = createInkDocument({ mode: 'board', docSize: { w: 200, h: 100 }, physSize: { w: 200, h: 100 }, scale: 1 });
  boardDoc.pages[0].background = 'white-dot';
  boardDoc.pages[0].items.push(stroke({ id: 'bs', points: [{ x: 110, y: 20, p: 0.5, t: 0 }, { x: 130, y: 20, p: 0.5, t: 8 }] }));
  const br = recorder();
  renderDocument(br.ctx, boardDoc, { view });
  assert.ok(br.calls('setTransform').some((c) => c[1] === 2 && c[4] === 2 && c[5] === -200 && c[6] === 0));
});
