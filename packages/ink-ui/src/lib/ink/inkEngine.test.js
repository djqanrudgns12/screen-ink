import test from 'node:test';
import assert from 'node:assert/strict';
import {
  EDGE_PUSH_SUPPRESS_MS,
  INK_NOTICES,
  InkEngine,
  MAX_UNDO,
  applyCommand,
  createInkDocument,
  documentOptionsFromSession,
  invertCommand,
} from './inkEngine.js';
import { withBBox } from './hitTest.js';
import { DRAW_KEY_IDS, defaultDrawCombo } from './drawKeys.js';
import { collectDocumentAttributions } from './elementParametric.js';

const DOC = { w: 1920, h: 1080 };

/** @param {ConstructorParameters<typeof InkEngine>[0]} [opts] */
function engine(opts = {}) {
  return new InkEngine({ docOptions: { docSize: DOC, ...(opts.docOptions ?? {}) }, ...opts });
}

/**
 * 누르고 끌고 떼기. 점마다 8ms.
 * @param {InkEngine} e
 * @param {Array<[number, number]>} pts
 * @param {{ t0?: number, button?: number, mods?: Record<string, boolean>, holdMs?: number }} [o]
 */
function drag(e, pts, o = {}) {
  const mods = o.mods ?? {};
  let t = o.t0 ?? 0;
  const fx = [];
  const [x0, y0] = pts[0];
  fx.push(...e.pointerDown({ x: x0, y: y0, t, button: o.button ?? 0, ...mods }));
  for (const [x, y] of pts.slice(1)) {
    t += 8;
    fx.push(...e.pointerMove({ x, y, t, ...mods }));
  }
  if (o.holdMs) {
    t += o.holdMs;
    e.tick(t);
  }
  const [xl, yl] = pts[pts.length - 1];
  fx.push(...e.pointerUp({ x: xl, y: yl, t, button: o.button ?? 0, ...mods }));
  return { fx, t };
}

/**
 * @param {number} x1 @param {number} y1 @param {number} x2 @param {number} y2
 * @param {number} [n]
 * @returns {Array<[number, number]>}
 */
function line(x1, y1, x2, y2, n = 30) {
  return Array.from({ length: n + 1 }, (_, i) => [x1 + ((x2 - x1) * i) / n, y1 + ((y2 - y1) * i) / n]);
}

/**
 * @param {InkEngine} e
 * @param {string} code
 * @param {Record<string, any>} [extra]
 */
function key(e, code, extra = {}) {
  return e.keyDown({ code, key: '', ctrlKey: false, altKey: false, shiftKey: false, metaKey: false, t: 10_000, ...extra });
}

/** @param {InkEngine} e @param {number} x @param {number} y @param {number} [button] */
function click(e, x, y, button = 0) {
  const fx = e.pointerDown({ x, y, t: 0, button });
  fx.push(...e.pointerUp({ x, y, t: 0, button }));
  return fx;
}

/**
 * 휠 확대 움직임이 목표에 닿을 때까지 60 Hz로 tick한다. 돌려주는 것 = 마지막 시각.
 * @param {InkEngine} e
 * @param {number} [t0]
 */
function settleZoom(e, t0 = 50_000) {
  let t = t0;
  for (let i = 0; i < 120 && e.zoomTarget != null; i++) {
    t += 1000 / 60;
    e.tick(t);
  }
  assert.equal(e.zoomTarget, null, '2초 안에 목표에 닿는다');
  return t;
}

/** 휠 한 번 + 움직임 끝까지. @param {InkEngine} e @param {Parameters<InkEngine['wheel']>[0]} w */
function wheelSettled(e, w) {
  const fx = e.wheel(w);
  settleZoom(e);
  return fx;
}

test('보정_후_CtrlZ는_원래_손획으로_복귀', () => {
  // draw.shapeApply 'auto'(바로 바꾸기) — A §2.3 그대로
  const e = engine({ settings: { 'draw.shapeApply': 'auto' } });
  const { fx } = drag(e, line(100, 300, 400, 305), { holdMs: 560 });
  assert.equal(e.undoStack.length, 2, 'add + correct');
  assert.deepEqual(
    e.undoStack.map((c) => c.type),
    ['add', 'correct'],
  );
  assert.equal(e.items.length, 1);
  const shaped = e.items[0];
  assert.equal(shaped.kind, 'shape');
  assert.ok(shaped.kind === 'shape' && shaped.shape === 'line' && shaped.y2 === shaped.y1, '직선 + ±4° 수평 맞춤');
  assert.deepEqual(fx, [{ type: 'notice', text: `${INK_NOTICES.line} · Ctrl+Z로 원래 획` }]);

  key(e, 'KeyZ', { ctrlKey: true });
  assert.equal(e.items.length, 1);
  assert.equal(e.items[0].kind, 'stroke', 'Ctrl+Z 1번 = 원래 손획');
  key(e, 'KeyZ', { ctrlKey: true });
  assert.equal(e.items.length, 0, 'Ctrl+Z 2번 = 획 삭제');
  key(e, 'KeyY', { ctrlKey: true });
  key(e, 'KeyY', { ctrlKey: true });
  assert.equal(e.items[0].kind, 'shape', '다시 실행 2번 = 보정까지');
});

test('멈춤도형_제안형_Enter_수락하면_correct_CtrlZ는_원래_손획', () => {
  const e = engine(); // 기본 draw.shapeApply = 'suggest'
  assert.equal(e.config.shapeApply, 'suggest');
  const pts = line(100, 300, 400, 305);
  // 누른 채 0.5초 멈추면 손획 위에 제안 도형 윤곽(점선·옅게)
  e.pointerDown({ x: 100, y: 300, t: 0, button: 0 });
  let t = 0;
  for (const [x, y] of pts.slice(1)) e.pointerMove({ x, y, t: (t += 8) });
  e.tick(t + 560);
  const during = e.getPreview();
  assert.equal(during.items[0].kind, 'stroke', '손획은 그대로');
  assert.equal(during.ghosts.length, 1);
  assert.ok(during.ghosts[0].kind === 'shape' && during.ghosts[0].dashed && during.ghosts[0].opacity < 1);
  const fx = e.pointerUp({ x: 400, y: 305, t: t + 560, button: 0 });
  assert.deepEqual(fx, [{ type: 'suggest', text: '직선으로 바꿀까요? · Enter', shape: 'line' }]);
  assert.equal(e.items[0].kind, 'stroke');
  assert.equal(e.undoStack.length, 1, '제안만으로는 문서 변화 없음');
  assert.equal(e.islandPatch.suggestion, '직선으로 바꿀까요? · Enter');
  assert.equal(e.getPreview().ghosts.length, 1);
  assert.equal(e.needsTick(), true, '4초 시간 재기');

  const r = key(e, 'Enter');
  assert.equal(r.handled, true);
  assert.deepEqual(r.effects, [
    { type: 'suggestEnd', accepted: true },
    { type: 'notice', text: `${INK_NOTICES.line} · Ctrl+Z로 원래 획` },
  ]);
  assert.equal(e.items[0].kind, 'shape');
  assert.deepEqual(
    e.undoStack.map((c) => c.type),
    ['add', 'correct'],
  );
  assert.equal(e.suggestion, null);
  key(e, 'KeyZ', { ctrlKey: true });
  assert.equal(e.items[0].kind, 'stroke', 'Ctrl+Z 1번 = 원래 손획');
  key(e, 'KeyZ', { ctrlKey: true });
  assert.equal(e.items.length, 0);

  // 섬 제안 클릭 = acceptSuggestion()
  const c = engine();
  drag(c, line(100, 300, 400, 305), { holdMs: 560 });
  assert.deepEqual(c.acceptSuggestion()[0], { type: 'suggestEnd', accepted: true });
  assert.equal(c.items[0].kind, 'shape');
  assert.deepEqual(c.acceptSuggestion(), [], '제안이 없으면 아무 일 없음');
});

test('멈춤도형_제안은_새획_Esc_도구바꾸기_4초면_버림', () => {
  const END = { type: 'suggestEnd', accepted: false };
  /** @param {InkEngine} e */
  const suggestOn = (e) => {
    const { t } = drag(e, line(100, 300, 400, 305), { holdMs: 560 });
    assert.ok(e.suggestion);
    return t;
  };
  /** @param {InkEngine} e */
  const unchanged = (e) => {
    assert.equal(e.suggestion, null);
    assert.equal(e.items[0].kind, 'stroke');
    assert.equal(e.undoStack[0].type, 'add');
    assert.ok(!e.undoStack.some((c) => c.type === 'correct'), 'correct 명령 없음');
  };

  const a = engine();
  suggestOn(a);
  assert.deepEqual(a.pointerDown({ x: 600, y: 600, t: 5000, button: 0 }), [END], '새 획 시작');
  a.pointerUp({ x: 600, y: 600, t: 5000, button: 0 });
  unchanged(a);

  const b = engine();
  suggestOn(b);
  assert.deepEqual(key(b, 'Escape').effects, [END], 'Esc = 제안 버림(나가지 않음)');
  unchanged(b);

  const c = engine();
  suggestOn(c);
  assert.deepEqual(key(c, 'KeyM').effects, [END, { type: 'toolChanged' }], '도구 바꾸기');
  assert.equal(c.tool, 'marker');
  unchanged(c);

  const d = engine();
  const t = suggestOn(d);
  assert.deepEqual(d.tick(t + 3999), []);
  assert.ok(d.suggestion, '4초 전에는 남음');
  assert.deepEqual(d.tick(t + 4000), [END], '4초 지남');
  unchanged(d);
  assert.equal(d.needsTick(), false);

  const u = engine();
  suggestOn(u);
  key(u, 'KeyZ', { ctrlKey: true });
  assert.equal(u.suggestion, null, '되돌리기도 제안을 버림');
  assert.equal(u.items.length, 0);
  assert.deepEqual(key(u, 'Enter').effects, [], '버린 뒤 Enter는 아무 일 없음');

  // 수정 키 도형·끔이면 제안 없음
  const off = engine({ settings: { 'draw.shapeOnHold': false } });
  drag(off, line(100, 300, 400, 305), { holdMs: 560 });
  assert.equal(off.suggestion, null);
});

test('확대_2배에서_4px는_문서_2px로_저장', () => {
  const e = engine({ settings: { 'draw.width': 4 } });
  drag(e, line(100, 100, 300, 100, 10));
  assert.equal(e.items[0].kind === 'stroke' && e.items[0].width, 4);
  e.setView({ s: 2, tx: 0, ty: 0 });
  assert.equal(e.docWidth, 2);
  drag(e, line(100, 200, 300, 200, 10));
  const s = e.items[1];
  assert.equal(s.kind === 'stroke' && s.width, 2);
  assert.ok(s.kind === 'stroke' && s.points[0].x === 50 && s.points[0].y === 100, '화면 → 문서 좌표');
  // 글자 크기 = 굵기 × 6 / 배율
  key(e, 'KeyT');
  click(e, 400, 400);
  assert.equal(e.editing?.fontSize, 12);
});

test('스마트_우클릭_1배는_종료_확대중은_손모드_좌클릭_및_재우클릭_복귀', () => {
  const e = engine();
  assert.deepEqual(click(e, 500, 500, 2), [{ type: 'exit', reason: 'rightClick' }]);

  e.setView({ s: 2, tx: -500, ty: -300 });
  assert.deepEqual(click(e, 500, 500, 2), []);
  assert.equal(e.tool, 'pan');
  e.pointerMove({ x: 520, y: 510, t: 8 }); // 버튼 없이 움직여도 따라감
  assert.deepEqual(e.view, { s: 2, tx: -480, ty: -290 });
  click(e, 520, 510, 2);
  assert.equal(e.tool, 'pen', '손 모드에서 다시 우클릭 = 쓰기 모드로 토글 복귀');
  assert.equal(e.view.s, 2, '1×로 풀지 않음');

  // 도형 도구·선택 상태도 pan 왕복 시 유지
  e.setShapeTool('rect');
  click(e, 520, 510, 2);
  assert.equal(e.tool, 'pan');
  click(e, 520, 510, 2);
  assert.equal(e.tool, 'pen');
  assert.equal(e.shapeTool, 'rect', 'shapeTool 유지');
  e.setShapeTool(null);

  // pan → 좌클릭으로 고정 복귀 시 클릭 삼킴
  click(e, 520, 510, 2);
  assert.equal(e.tool, 'pan');
  click(e, 600, 600, 0);
  assert.equal(e.tool, 'pen', '좌클릭 = 직전 도구');
  assert.equal(e.items.length, 0, '복귀 클릭에서는 획을 시작하지 않음');

  // selection 유지 확인
  drag(e, line(600, 600, 700, 600, 8));
  e.setTool('select');
  click(e, 650, 600, 0);
  assert.equal(e.selection.length, 1);
  click(e, 650, 600, 2);
  assert.equal(e.tool, 'pan');
  click(e, 650, 600, 2);
  assert.equal(e.tool, 'select');
  assert.equal(e.selection.length, 1, '선택 상태 유지');

  const off = engine({ settings: { 'draw.rightClickPan': false } });
  off.setView({ s: 2, tx: 0, ty: 0 });
  assert.deepEqual(click(off, 10, 10, 2), [{ type: 'exit', reason: 'rightClick' }]);

  // 손 모드 중 휠로 1×가 되면 손 모드도 풀린다
  e.setTool('marker');
  click(e, 500, 500, 2);
  e.setView({ s: 1, tx: 0, ty: 0 });
  assert.equal(e.tool, 'marker');
});

test('글자_IME_조합중_도구키_무시_및_빈글자_미생성', () => {
  const e = engine();
  key(e, 'KeyT');
  assert.equal(e.tool, 'text');
  click(e, 300, 300);
  assert.ok(e.editing);
  assert.deepEqual(key(e, 'KeyP', { isComposing: true }), { handled: false, effects: [] });
  e.compositionStart();
  key(e, 'KeyM', { t: 1000 });
  e.compositionEnd(1000);
  key(e, 'KeyE', { t: 1020 }); // 조합 끝 40ms 안
  assert.equal(e.tool, 'text');
  assert.deepEqual(key(e, 'KeyP', { t: 2000 }), { handled: false, effects: [] }, '입력 중 글자 키는 입력 상자로');
  assert.equal(e.tool, 'text');

  e.textInput('   ');
  key(e, 'Escape', { t: 2000 });
  assert.equal(e.editing, null);
  assert.equal(e.items.length, 0, '공백만이면 만들지 않음');

  // 입력 상자 밖에서도 조합 중 키는 무시
  key(e, 'KeyP', { keyCode: 229 });
  assert.equal(e.tool, 'text');

  click(e, 300, 300);
  e.textInput('핵심 공식');
  key(e, 'Escape');
  assert.equal(e.items.length, 1);
  const t = e.items[0];
  assert.ok(t.kind === 'text' && t.text === '핵심 공식' && t.fontSize === 24 && t.color === 'R');
});

test('실행취소_200단계_상한_및_지우개_한번끌기_단일명령', () => {
  const e = engine();
  for (let i = 0; i < 205; i++) click(e, 10 + (i % 100) * 10, 100 + Math.floor(i / 100) * 20);
  assert.equal(e.items.length, 205);
  assert.equal(e.undoStack.length, MAX_UNDO);
  while (e.undo());
  assert.equal(e.items.length, 5, '가장 오래된 5개는 굳어서 남는다');

  const er = engine();
  for (const x of [100, 150, 200]) drag(er, line(x, 100, x, 300, 10));
  key(er, 'KeyD');
  assert.equal(er.tool, 'eraser');
  drag(er, line(50, 200, 250, 200, 4)); // 표본 간격 50px — 표본 사이로 지나가도 닿음
  assert.equal(er.items.length, 0);
  assert.equal(er.undoStack.length, 4, '3 add + remove 1개');
  assert.equal(er.undoStack[3].type, 'remove');
  key(er, 'KeyZ', { ctrlKey: true });
  assert.equal(er.items.length, 3, 'Ctrl+Z 1번에 3획 복구');
  assert.deepEqual(
    er.items.map((i) => i.kind === 'stroke' && i.points[0].x),
    [100, 150, 200],
    '원래 순서',
  );
});

test('Esc_단계별_나가기_순서와_바로_나가기', () => {
  const e = engine();
  e.setView({ s: 2, tx: 0, ty: 0 });
  drag(e, line(100, 100, 300, 100, 10));
  key(e, 'KeyS');
  click(e, 200, 100);
  assert.equal(e.selection.length, 1);
  click(e, 200, 100, 2);
  assert.equal(e.tool, 'pan');
  assert.deepEqual(key(e, 'Slash', { shiftKey: true }).effects, [{ type: 'help', open: true }]);

  assert.deepEqual(key(e, 'Escape').effects, [{ type: 'help', open: false }], '① 도움말');
  key(e, 'Escape');
  assert.equal(e.selection.length, 0, '③ 고르기 해제');
  assert.equal(e.tool, 'pan');
  key(e, 'Escape');
  assert.equal(e.tool, 'select', '④ 손 모드 해제');
  assert.equal(e.view.s, 2);
  key(e, 'Escape');
  assert.equal(e.view.s, 1, '⑤ 1×');
  assert.deepEqual(key(e, 'Escape').effects, [{ type: 'exit', reason: 'esc' }], '⑥ 끝내기');

  key(e, 'KeyT');
  click(e, 50, 50);
  e.textInput('가');
  assert.deepEqual(key(e, 'Escape').effects, [], '② 글자 확정만');
  assert.equal(e.items.at(-1)?.kind, 'text');
  assert.deepEqual(key(e, 'Escape').effects, [{ type: 'exit', reason: 'esc' }]);

  const x = engine({ settings: { 'draw.esc': 'exit' } });
  x.setView({ s: 3, tx: 0, ty: 0 });
  key(x, 'KeyT');
  click(x, 50, 50);
  x.textInput('나');
  assert.deepEqual(key(x, 'Escape').effects, [{ type: 'exit', reason: 'esc' }], 'exit: 바로 나가기');
  assert.equal(x.items[0].kind === 'text' && x.items[0].text, '나', '입력 중 글자는 확정하고 나감');
});

test('수정키_도형_Shift직선_Ctrl사각_CtrlShift화살표_Tab타원_Alt점선', () => {
  const e = engine();
  drag(e, line(100, 100, 300, 250, 5), { mods: { ctrlKey: true } });
  drag(e, line(100, 400, 300, 600, 5), { mods: { ctrlKey: true, shiftKey: true } });
  key(e, 'Tab');
  drag(e, line(500, 100, 700, 250, 5));
  e.keyUp({ code: 'Tab' });
  drag(e, line(500, 400, 700, 600, 5), { mods: { shiftKey: true, altKey: true } });
  drag(e, line(800, 100, 900, 200, 5), { mods: { altKey: true } });
  const kinds = e.items.map((i) => (i.kind === 'shape' ? `${i.shape}${i.dashed ? '-dashed' : ''}` : `${i.kind}${i.kind === 'stroke' && i.dashed ? '-dashed' : ''}`));
  assert.deepEqual(kinds, ['rect', 'arrow', 'ellipse', 'line-dashed', 'stroke-dashed']);
  const arrow = e.items[1];
  assert.ok(arrow.kind === 'shape' && arrow.headLen === 14, '화살표 머리 = 굵기 4 × 3.5');
  const rect = e.items[0];
  assert.ok(rect.kind === 'shape' && rect.x1 === 100 && rect.y2 === 250);

  // 드래그 중 수정 키를 누르거나 떼면 미리보기가 바로 바뀐다
  e.pointerDown({ x: 100, y: 800, t: 0, button: 0 });
  e.pointerMove({ x: 200, y: 850, t: 8 });
  assert.equal(e.getPreview().items[0].kind, 'stroke');
  e.keyDown({ code: 'ShiftLeft', shiftKey: true, ctrlKey: false, altKey: false, metaKey: false });
  assert.equal(/** @type {any} */ (e.getPreview().items[0]).shape, 'line');
  e.keyDown({ code: 'ControlLeft', shiftKey: true, ctrlKey: true, altKey: false, metaKey: false });
  assert.equal(/** @type {any} */ (e.getPreview().items[0]).shape, 'arrow');
  e.keyUp({ code: 'ShiftLeft', shiftKey: false, ctrlKey: true, altKey: false, metaKey: false });
  e.pointerUp({ x: 200, y: 850, t: 16, button: 0, ctrlKey: true });
  assert.equal(/** @type {any} */ (e.items.at(-1)).shape, 'rect');

  // 맥: Cmd = 사각형, Ctrl은 아님
  const mac = engine({ platform: 'macos' });
  drag(mac, line(100, 100, 300, 250, 5), { mods: { metaKey: true } });
  drag(mac, line(100, 400, 300, 600, 5), { mods: { ctrlKey: true } });
  assert.deepEqual(
    mac.items.map((i) => i.kind),
    ['shape', 'stroke'],
  );
});

test('Shift직선_3도는_add와_correct_2명령_수평으로_맞췄어요', () => {
  const e = engine();
  const y2 = 100 + 200 * Math.tan((3 * Math.PI) / 180);
  const { fx } = drag(e, line(100, 100, 300, y2, 5), { mods: { shiftKey: true } });
  assert.deepEqual(fx, [{ type: 'notice', text: INK_NOTICES.horizontal }]);
  assert.deepEqual(
    e.undoStack.map((c) => c.type),
    ['add', 'correct'],
  );
  assert.equal(/** @type {any} */ (e.items[0]).y2, 100);
  e.undo();
  assert.ok(Math.abs(/** @type {any} */ (e.items[0]).y2 - y2) < 1e-9, '되돌리면 3° 원래 선');

  const v = engine();
  drag(v, line(100, 100, 100 + 200 * Math.tan((2 * Math.PI) / 180), 300, 5), { mods: { shiftKey: true } });
  assert.equal(/** @type {any} */ (v.items[0]).x2, 100, '수직 맞춤');

  const off = engine({ settings: { 'draw.straighten': false } });
  assert.deepEqual(drag(off, line(100, 100, 300, y2, 5), { mods: { shiftKey: true } }).fx, []);
  assert.equal(off.undoStack.length, 1);
});

test('짧은_한글점은_원본점_유지_긴획은_보정과_점줄이기', () => {
  const e = engine({ settings: { 'draw.smoothing': 'strong' } });
  const dotPts = /** @type {Array<[number, number]>} */ ([
    [500, 500],
    [502.1, 501.3],
    [503, 503.4],
  ]);
  drag(e, dotPts);
  const dot = e.items[0];
  assert.ok(dot.kind === 'stroke');
  assert.deepEqual(
    dot.points.map((p) => [p.x, p.y]),
    dotPts,
    '길이 < 6px: 떨림 보정·점 줄이기 건너뜀',
  );
  drag(e, line(100, 100, 700, 400, 60));
  const long = e.items[1];
  assert.ok(long.kind === 'stroke' && long.points.length < 10, `RDP로 줄임: ${long.kind === 'stroke' && long.points.length}`);
  assert.deepEqual(long.kind === 'stroke' && [long.points[0].x, long.points[0].y], [100, 100]);
  assert.equal(long.kind === 'stroke' && long.points[0].p, 0.5, '마우스 필압 0.5');

  // 펜 필압
  const pen = engine();
  pen.pointerDown({ x: 10, y: 10, t: 0, button: 0, pointerType: 'pen', pressure: 0.9 });
  pen.pointerUp({ x: 10, y: 10, t: 0, button: 0, pointerType: 'pen', pressure: 0 });
  assert.equal(/** @type {any} */ (pen.items[0]).points[0].p, 0.9);
});

test('칠판_W_K_전환과_5종_순환_및_판서중_토글', () => {
  const d = engine();
  assert.equal(d.background, 'frame');
  key(d, 'KeyK');
  assert.equal(d.background, 'black-slate');
  assert.equal(d.color, 'W', '어두운 칠판 자동 고대비 펜 색 W');
  key(d, 'KeyK');
  assert.equal(d.background, 'frame', '같은 키 = 원래 화면');
  assert.equal(d.color, 'R', '원래 화면 복귀 시 기존 펜 색 R 복구');
  key(d, 'KeyW');
  assert.equal(d.background, 'white-dot');
  assert.equal(d.color, 'K', '밝은 칠판 자동 고대비 펜 색 K');
  key(d, 'KeyK');
  assert.equal(d.background, 'black-slate');
  d.undo();
  assert.equal(d.background, 'white-dot', 'setBg도 되돌리기');
  d.undo();
  assert.equal(d.background, 'frame');
  assert.equal(d.color, 'R', 'Undo로 frame 복귀 시 펜 색도 R로 복구');

  const b = engine({ docOptions: { mode: 'board' } });
  assert.equal(b.background, 'white-dot');
  assert.equal(b.color, 'K');
  key(b, 'KeyK');
  assert.equal(b.background, 'black-slate');
  assert.equal(b.color, 'W');
  key(b, 'KeyW');
  assert.equal(b.background, 'white-dot');
  // 칠판 모드에서 같은 톤 키(W)를 다시 누르면 밝은 칠판 5종 순환
  key(b, 'KeyW');
  assert.equal(b.background, 'white-frame');
  key(b, 'KeyW');
  assert.equal(b.background, 'paper-dot');
  key(b, 'KeyW');
  assert.equal(b.background, 'paper-grid');
  key(b, 'KeyW');
  assert.equal(b.background, 'paper-ruled');
  key(b, 'KeyW');
  assert.equal(b.background, 'white-dot');
  assert.deepEqual(b.islandPatch, {
    color: 'K',
    penHex: '#1A1A1A',
    tool: 'pen',
    widthPx: 4,
    zoom: 1,
    background: 'white-dot',
    board: true,
    pageIndex: 0,
    pageCount: 1,
    suggestion: null,
  });
});

test('색키와_Ctrl휠은_고른항목_setAttr_되돌리기', () => {
  const e = engine();
  drag(e, line(100, 100, 300, 100, 10));
  drag(e, line(100, 200, 300, 200, 10));
  key(e, 'KeyS');
  drag(e, line(50, 50, 400, 300, 4)); // 끌어 고르기
  assert.equal(e.selection.length, 2);
  key(e, 'KeyB');
  assert.equal(e.color, 'B');
  assert.deepEqual(
    e.items.map((i) => /** @type {any} */ (i).color),
    ['B', 'B'],
  );
  assert.equal(e.undoStack.at(-1)?.type, 'setAttr');
  e.undo();
  assert.deepEqual(
    e.items.map((i) => /** @type {any} */ (i).color),
    ['R', 'R'],
  );

  e.setView({ s: 2, tx: 0, ty: 0 });
  e.wheel({ x: 10, y: 10, deltaY: -100, ctrlKey: true });
  assert.deepEqual(
    e.items.map((i) => /** @type {any} */ (i).width),
    [4.5, 4.5],
    '화면 1px = 문서 0.5px',
  );
  assert.equal(e.widthPx, 4, '고른 항목이 있으면 펜 굵기는 그대로');
  e.undo();
  assert.deepEqual(
    e.items.map((i) => /** @type {any} */ (i).width),
    [4, 4],
  );
});

test('고르기_끌어_이동은_move_모서리는_resize', () => {
  const e = engine();
  drag(e, line(100, 100, 200, 100, 10));
  key(e, 'KeyS');
  e.pointerDown({ x: 150, y: 100, t: 0, button: 0 });
  e.pointerMove({ x: 200, y: 150, t: 8 });
  assert.ok(e.hidden.has(e.items[0].id), '끄는 동안 아래층에서 숨김');
  assert.equal(/** @type {any} */ (e.getPreview().items[0]).points[0].x, 150);
  e.pointerUp({ x: 200, y: 150, t: 16, button: 0 });
  assert.equal(e.hidden.size, 0);
  assert.deepEqual(e.undoStack.at(-1), { type: 'move', page: 0, ids: [e.items[0].id], dx: 50, dy: 50 });
  assert.equal(/** @type {any} */ (e.items[0]).points[0].x, 150);
  e.undo();
  assert.equal(/** @type {any} */ (e.items[0]).points[0].x, 100);

  const r = engine();
  drag(r, line(100, 100, 300, 200, 4), { mods: { ctrlKey: true } });
  key(r, 'KeyS');
  click(r, 200, 100);
  assert.equal(r.selection.length, 1);
  const box = r.selectionBox();
  assert.ok(box);
  drag(r, line(box.x + box.w, box.y + box.h, 402, 302, 3));
  const cmd = r.undoStack.at(-1);
  assert.equal(cmd?.type, 'resize');
  assert.ok(cmd?.type === 'resize');
  assert.deepEqual(cmd.before, { x: 100, y: 100, w: 200, h: 100 });
  const it = /** @type {any} */ (r.items[0]);
  assert.ok(Math.abs(it.x2 - 402) < 1e-6 && Math.abs(it.y2 - 302) < 1e-6, '오른쪽 아래 핸들 = 맞은편 고정');
  r.undo();
  assert.deepEqual([/** @type {any} */ (r.items[0]).x2, /** @type {any} */ (r.items[0]).y2], [300, 200]);
});

test('휠_0_1배율_연속누적_Ctrl휠_굵기_Space_1배_방향키', () => {
  const e = engine();
  wheelSettled(e, { x: 960, y: 540, deltaY: -100 }); // Win 100px = +0.1×
  assert.equal(e.view.s, 1.1);
  for (let i = 0; i < 4; i++) e.wheel({ x: 960, y: 540, deltaY: -25 }); // 작은 터치패드 = 칸의 소수배(버리지 않음)
  settleZoom(e);
  assert.ok(Math.abs(e.view.s - 1.2) < 1e-9, `${e.view.s}`);
  wheelSettled(e, { x: 960, y: 540, deltaY: -130 }); // 마우스 휠 칸(≥ 반 칸) = 다음 0.1 격자
  assert.equal(e.view.s, 1.3);
  wheelSettled(e, { x: 960, y: 540, deltaY: -70 });
  assert.equal(e.view.s, 1.4);
  wheelSettled(e, { x: 960, y: 540, deltaY: 3, deltaMode: 1 }); // DOM_DELTA_LINE 3줄 = Win 1칸
  assert.equal(e.view.s, 1.3);

  const mac = engine({ platform: 'macos' });
  wheelSettled(mac, { x: 960, y: 540, deltaY: -4.000244140625 }); // 맥 WebKit 마우스 휠 천천히 한 칸(0.1줄)
  assert.equal(mac.view.s, 1.1, '맥 휠 천천히 한 칸 = 0.1×(예전엔 열 칸을 굴려야 했다)');
  wheelSettled(mac, { x: 960, y: 540, deltaY: -40 }); // 트랙패드 40 pt = 한 칸(연속)
  assert.ok(Math.abs(mac.view.s - 1.2) < 1e-9, `${mac.view.s}`);

  // 1.0에서 더 줄이면 그대로, 반대 휠은 즉시 한 칸
  wheelSettled(e, { x: 960, y: 540, deltaY: 450 });
  assert.equal(e.view.s, 1);
  assert.deepEqual(e.wheel({ x: 960, y: 540, deltaY: 100 }), []);
  assert.equal(e.zoomTarget, null, '1×에서 축소 휠은 움직임 없음');
  wheelSettled(e, { x: 960, y: 540, deltaY: -100 });
  assert.equal(e.view.s, 1.1, '클램프 후 반대 휠 즉시 1칸 반응');

  e.wheel({ x: 10, y: 10, deltaY: -100, ctrlKey: true });
  assert.equal(e.widthPx, 5);
  for (let i = 0; i < 40; i++) e.wheel({ x: 10, y: 10, deltaY: 100, ctrlKey: true });
  assert.equal(e.widthPx, 1, '굵기 1~30');
  key(e, 'ArrowUp', { ctrlKey: true });
  assert.equal(e.widthPx, 2, 'Ctrl+Up');
  key(e, 'ArrowUp');
  assert.equal(e.view.s, 1.2, 'Up = 확대');
  key(e, 'ArrowDown');
  assert.equal(e.view.s, 1.1);
  assert.deepEqual(key(e, 'Space').effects, [{ type: 'centerCursor' }]);
  assert.deepEqual(e.view, { s: 1, tx: 0, ty: 0 }, 'Space = 1× 복귀');
});

test('모두지우기_E는_clear_명령과_되돌리기_알림', () => {
  const e = engine();
  assert.deepEqual(key(e, 'KeyE').effects, [], '빈 판서에서는 아무 일 없음');
  drag(e, line(100, 100, 300, 100, 10));
  drag(e, line(100, 200, 300, 200, 10));
  assert.deepEqual(key(e, 'KeyE').effects, [{ type: 'notice', text: INK_NOTICES.cleared, action: 'undo' }]);
  assert.equal(e.items.length, 0);
  key(e, 'KeyZ', { ctrlKey: true });
  assert.equal(e.items.length, 2);
  assert.deepEqual(key(e, 'KeyE', { repeat: true }).effects, [], '누르고 있어도 한 번');
});

test('명령_9종과_replaceDoc_적용과_되돌리기_왕복', () => {
  const s = withBBox({ id: 'it-1', kind: 'stroke', tool: 'pen', color: 'R', width: 4, opacity: 1, dashed: false, points: [{ x: 100, y: 100, p: 0.5, t: 0 }, { x: 200, y: 200, p: 0.5, t: 8 }] });
  const r = withBBox({ id: 'it-2', kind: 'shape', shape: 'rect', color: 'B', width: 2, opacity: 1, dashed: false, x1: 100, y1: 100, x2: 200, y2: 200 });
  const tx = withBBox({ id: 'it-3', kind: 'text', color: 'G', fontFamily: 'IBM Plex Sans KR', fontSize: 24, x: 10, y: 10, w: 48, h: 31.2, text: '가나' });
  const base = createInkDocument({ docSize: DOC, pages: [{ id: 'page-1', background: 'frame', items: [s, r, tx] }] });
  /** @type {import('./inkEngine.js').InkCommand[]} */
  const cmds = [
    { type: 'add', page: 0, item: withBBox({ ...s, id: 'it-9' }), index: 1 },
    { type: 'remove', page: 0, entries: [{ index: 0, item: s }, { index: 2, item: tx }] },
    { type: 'move', page: 0, ids: ['it-1', 'it-3'], dx: 0.5, dy: -2.25 },
    { type: 'resize', page: 0, id: 'it-2', before: { x: 100, y: 100, w: 100, h: 100 }, after: { x: 100, y: 100, w: 200, h: 400 } },
    { type: 'resize', page: 0, id: 'it-3', before: { x: 10, y: 10, w: 48, h: 31.2 }, after: { x: 10, y: 10, w: 96, h: 62.4 }, fontBefore: 24, fontAfter: 48 },
    { type: 'setAttr', page: 0, ids: ['it-1', 'it-2'], patch: { color: 'Y' }, prev: { 'it-1': { color: 'R' }, 'it-2': { color: 'B' } } },
    { type: 'correct', page: 0, before: s, after: { ...r, id: 'it-1' } },
    { type: 'clear', page: 0, items: [s, r, tx] },
    { type: 'setBg', page: 0, before: 'frame', after: 'black' },
    { type: 'addPage', index: 1, page: { id: 'page-2', background: 'frame', items: [] } },
    {
      type: 'replaceDoc',
      before: { pages: base.pages, activePage: 0 },
      after: { pages: [{ id: 'page-1', background: 'white', items: [r] }, { id: 'page-2', background: 'black', items: [] }], activePage: 1 },
    },
  ];
  for (const cmd of cmds) {
    const applied = applyCommand(base, cmd);
    assert.notDeepEqual(applied, base, `${cmd.type} 적용하면 바뀜`);
    assert.deepEqual(invertCommand(applied, cmd), base, `${cmd.type} 되돌리면 원래대로`);
  }
  const added = applyCommand(base, cmds[0]);
  assert.deepEqual(
    added.pages[0].items.map((i) => i.id),
    ['it-1', 'it-9', 'it-2', 'it-3'],
  );
  const grown = applyCommand(base, cmds[4]);
  assert.equal(/** @type {any} */ (grown.pages[0].items[2]).fontSize, 48);
  assert.equal(applyCommand(base, cmds[9]).activePage, 1);
  assert.notEqual(base.pages[0].items, applyCommand(base, cmds[2]).pages[0].items, '원본은 바꾸지 않음(불변)');
  assert.equal(base.pages[0].items[0], s);
});

test('보관_내보내기와_같은모니터_배율변경_다른모니터_복원', () => {
  const a = engine({ docOptions: { id: 'draw-17', monitorId: 1, layoutFingerprint: 'fp', frameId: 17 } });
  drag(a, line(300, 300, 600, 300, 10));
  a.setView({ s: 2, tx: -100, ty: -100 });
  const kept = a.exportDocument();
  assert.equal(kept.schemaVersion, 1);
  assert.equal(kept.id, 'draw-17');
  assert.deepEqual(kept.view, { s: 2, tx: -100, ty: -100 });
  assert.equal(kept.pages[0].items.length, 1);
  assert.deepEqual(JSON.parse(JSON.stringify(kept)), kept, 'JSON 그대로 왕복');

  const same = engine();
  assert.deepEqual(same.restoreKept({ document: kept }, 'same'), [{ type: 'notice', text: INK_NOTICES.restored }]);
  assert.equal(same.items.length, 1);
  assert.equal(same.undoStack.at(-1)?.type, 'replaceDoc', '복원 = 실행 취소할 수 있는 명령 1개');
  drag(same, line(10, 10, 50, 10, 4));
  assert.notEqual(same.items[1].id, same.items[0].id, '복원 뒤 새 id가 겹치지 않음');

  const rescaled = engine({ docOptions: { docSize: { w: 1280, h: 720 }, scale: 1.5 } });
  assert.deepEqual(rescaled.restoreKept(kept, 'rescaled'), [{ type: 'notice', text: INK_NOTICES.rescaled }]);
  const st = /** @type {any} */ (rescaled.items[0]);
  assert.ok(Math.abs(st.points[0].x - 200) < 1e-9 && Math.abs(st.width - 4 * (1280 / 1920)) < 1e-9, '비율대로 위치·굵기');
  assert.deepEqual(rescaled.doc.docSize, { w: 1280, h: 720 }, '지금 모니터 정보 유지');

  const other = engine();
  assert.deepEqual(other.restoreKept(kept, 'differentMonitor'), [{ type: 'notice', text: INK_NOTICES.differentMonitor }]);
  assert.equal(other.items.length, 0);
  assert.deepEqual(other.restoreKept(null, 'none'), []);
});

test('복원은_CtrlZ_1번이면_복원전_판서로_그전_기록은_남는다', () => {
  const src = engine();
  drag(src, line(500, 500, 700, 500, 10));
  const kept = src.exportDocument();

  const e = engine();
  drag(e, line(100, 100, 300, 100, 10));
  drag(e, line(100, 200, 300, 200, 10));
  const before = e.items.map((i) => i.id);
  key(e, 'KeyS');
  click(e, 200, 100);
  assert.equal(e.selection.length, 1);
  assert.deepEqual(e.restoreKept(kept, 'same'), [{ type: 'notice', text: INK_NOTICES.restored }]);
  assert.equal(e.items.length, 1, '보관 판서로 바뀜');
  assert.equal(/** @type {any} */ (e.items[0]).points[0].x, 500);
  assert.equal(e.selection.length, 0);
  assert.deepEqual(
    e.undoStack.map((c) => c.type),
    ['add', 'add', 'replaceDoc'],
    '그 전 기록을 지우지 않음',
  );

  key(e, 'KeyZ', { ctrlKey: true });
  assert.deepEqual(e.items.map((i) => i.id), before, 'Ctrl+Z 1번 = 복원 전 두 획');
  key(e, 'KeyZ', { ctrlKey: true });
  assert.equal(e.items.length, 1, '그 전 기록도 이어서 되돌림');
  key(e, 'KeyY', { ctrlKey: true });
  key(e, 'KeyY', { ctrlKey: true });
  assert.equal(/** @type {any} */ (e.items[0]).points[0].x, 500, '다시 실행 = 다시 복원');

  // 복원 뒤 새 획 id가 보관 판서·되돌린 판서 어느 쪽과도 겹치지 않음
  key(e, 'KeyP');
  drag(e, line(10, 10, 50, 10, 4));
  assert.equal(e.items.length, 2);
  const newId = e.items.at(-1)?.id ?? '';
  assert.ok(!before.includes(newId) && !kept.pages[0].items.some((i) => i.id === newId), `새 id ${newId}`);

  // 빈 문서에서도 같은 명령(되돌리면 빈 판서)
  const empty = engine();
  empty.restoreKept(kept, 'rescaled');
  assert.equal(empty.items.length, 1);
  empty.undo();
  assert.equal(empty.items.length, 0);
});

test('가장자리_밀기와_멈춤판정은_tick으로_돈다', () => {
  const e = engine();
  e.setView({ s: 2, tx: -500, ty: -300 });
  e.pointerMove({ x: 5, y: 500, t: 0 });
  assert.equal(e.needsTick(), true);
  e.tick(1000);
  e.tick(1000 + 1000 / 60);
  assert.ok(Math.abs(e.view.tx - -488) < 1e-6, `12px/프레임: ${e.view.tx}`);
  e.pointerMove({ x: 900, y: 500, t: 20 });
  assert.equal(e.needsTick(), false);
  e.pointerLeave();
  assert.equal(e.needsTick(), false, '창 밖이면 멈춤');

  const one = engine();
  one.pointerMove({ x: 5, y: 5, t: 0 });
  assert.equal(one.needsTick(), false, '1×에서는 밀지 않음');
  one.pointerDown({ x: 100, y: 100, t: 0, button: 0 });
  assert.equal(one.needsTick(), true, '그리는 중 = 멈춤 판정 대기');

  // 유휴 상태(tick(100)) 뒤 휠 확대 → 긴 공백 뒤 첫 틱(tick(1100))부터 움직이되 쿨다운은 즉시 소진되지 않아야 한다
  const w = engine();
  w.tick(100);
  w.wheel({ x: 1915, y: 500, deltaY: -200 });
  assert.equal(w.view.s, 1, '휠은 목표만 옮긴다');
  assert.equal(w.needsTick(), true);
  let t = 1100;
  w.tick(t);
  assert.ok(w.view.s > 1 && w.view.s < 1.2, `쉬다 온 첫 프레임부터 움직인다: ${w.view.s}`);
  while (w.zoomTarget != null) {
    t += 16;
    w.tick(t);
    assert.ok(t < 1700, '서브픽셀까지 감쇠해도 600ms 이내에 끝난다');
  }
  assert.equal(w.view.s, 1.2);
  const txBefore = w.view.tx;
  w.tick(t + 200);
  assert.equal(w.view.tx, txBefore, '확대 종료 후 250ms 이내 가장자리 밀기 억제');
  w.tick(t + 260);
  w.tick(t + 276);
  assert.ok(w.view.tx < txBefore, '확대 종료 후 250ms 경과 시 가장자리 밀기 재개');
});

test('휠_확대는_목표만_옮기고_tick이_Alt2처럼_부드럽게_따라간다', () => {
  const e = engine();
  const at = { x: 1300, y: 300 };
  const docAt = { dx: at.x, dy: at.y }; // 1×: 화면 = 문서
  assert.deepEqual(e.wheel({ ...at, deltaY: -100 }), []);
  assert.equal(e.view.s, 1, '휠 사건에서는 화면이 바로 바뀌지 않는다(계단 없음)');
  assert.equal(e.zoomTarget, 1.1);
  // 다음 프레임 전에 더 굴리면 목표에 쌓인다(Alt+2 zoom_step = view.target 기준)
  e.wheel({ ...at, deltaY: -100 });
  e.wheel({ ...at, deltaY: -100 });
  assert.equal(e.zoomTarget, 1.3);
  assert.equal(e.needsTick(), true);
  assert.equal(e.islandPatch.zoom, 1.3, '섬은 목표 배율을 바로(Alt+2와 같음)');
  let notified = 0;
  const islandZooms = new Set();
  const offIsland = e.subscribe(() => islandZooms.add(e.islandPatch.zoom));
  const off = e.subscribe(() => notified++);
  const seen = [];
  let t = 0;
  for (let i = 0; i < 120 && e.zoomTarget != null; i++) {
    t += 1000 / 60;
    e.tick(t);
    seen.push(e.view.s);
    const d = { dx: (at.x - e.view.tx) / e.view.s, dy: (at.y - e.view.ty) / e.view.s };
    assert.ok(Math.abs(d.dx - docAt.dx) < 1e-6 && Math.abs(d.dy - docAt.dy) < 1e-6, `커서 아래 점 고정: ${JSON.stringify(d)}`);
  }
  off();
  offIsland();
  assert.deepEqual([...islandZooms], [1.3], '움직이는 동안 섬 글자는 한 번도 바뀌지 않는다(프레임마다 IPC 없음)');
  assert.equal(e.view.s, 1.3, '끝에서 목표에 붙는다');
  assert.equal(e.needsTick(), false);
  assert.ok(seen.length >= 8 && seen.length <= 24, `${seen.length} 프레임(서브픽셀 수렴까지 400ms 이내)`);
  for (let i = 1; i < seen.length; i++) assert.ok(seen[i] > seen[i - 1], '단조 증가');
  // 첫 프레임 = 남은 로그 거리의 0.36(Alt+2 SCALE_ALPHA)
  assert.ok(Math.abs(Math.log(seen[0]) - Math.log(1.3) * 0.36) < 1e-9, `${seen[0]}`);
  assert.equal(notified, seen.length, '보기 알림은 프레임마다 한 번');
});

test('맥_마우스_휠_가속된_칸도_칸마다_0_1배', () => {
  const mac = engine({ platform: 'macos' });
  const accel = 40 * (13107 / 65536); // 가속 0.2줄(4.000244의 정수배가 아님)
  mac.wheel({ x: 960, y: 540, deltaY: -4.000244140625, t: 1000 });
  mac.wheel({ x: 960, y: 540, deltaY: -accel, t: 1030 });
  mac.wheel({ x: 960, y: 540, deltaY: -accel * 2, t: 1060 });
  assert.equal(mac.zoomTarget, 1.3, '세 칸 = 0.3×');
  settleZoom(mac);
  assert.equal(mac.view.s, 1.3);
});

test('확대한_뒤_휠_배율의_마지막_프레임은_반_물리픽셀_이내에서만_목표에_붙는다', () => {
  for (const w of [1920, 3840, 5120]) for (const dpr of [1, 1.25, 2]) {
    const h = w * 9 / 16;
    const at = { x: w * 0.2, y: h * 0.3 };
    for (const s of [2, 4, 7.9]) for (const dir of [-1, 1]) for (const hz of [60, 144, 240]) {
      const e = engine({
        docOptions: { docSize: { w, h }, physSize: { w: w * dpr, h: h * dpr }, scale: dpr },
        viewport: { w, h },
        view: { s, tx: (1 - s) * at.x, ty: (1 - s) * at.y },
      });
      e.wheel({ ...at, deltaY: dir * 100 });
      let prev = e.view;
      let t = 0;
      while (e.zoomTarget != null && t < 2000) {
        prev = e.view;
        e.tick(t += 1000 / hz);
        assert.ok(Math.abs((at.x - e.view.tx) / e.view.s - at.x) < 1e-6, '확대 중심의 문서 x 고정');
        assert.ok(Math.abs((at.y - e.view.ty) / e.view.s - at.y) < 1e-6, '확대 중심의 문서 y 고정');
      }
      assert.equal(e.zoomTarget, null);
      // 직전 화면의 네 모서리 아래 문서 점이 마지막 프레임에서 움직인 거리(물리 px).
      for (const x of [0, w]) for (const y of [0, h]) {
        const dx = ((x - prev.tx) / prev.s) * e.view.s + e.view.tx - x;
        const dy = ((y - prev.ty) / prev.s) * e.view.s + e.view.ty - y;
        assert.ok(Math.hypot(dx, dy) * dpr <= 0.5 + 1e-6,
          `${w}px DPR ${dpr} ${s}× dir=${dir} ${hz}Hz: last jump=${Math.hypot(dx, dy) * dpr}px`);
      }
    }
  }
});

test('휠_확대를_다시_시작할_때_직전_유휴_시간을_첫_프레임에_몰아_진행하지_않는다', () => {
  const e = engine({ view: { s: 4, tx: -2880, ty: -1620 }, viewport: DOC });
  e.tick(100);
  e.wheel({ x: 960, y: 540, deltaY: -100, t: 179 });
  e.tick(180);
  const progress = Math.log(e.view.s / 4) / Math.log(4.1 / 4);
  assert.ok(progress <= 0.36 + 1e-9, `첫 프레임 진행률 ${progress}`);
  assert.ok(e.zoomTarget != null, '첫 프레임에 목표로 순간 이동하지 않는다');
});

test('휠_확대_움직이는_중_커서를_옮겨도_휠_자리_아래_점이_고정', () => {
  const e = engine();
  const at = { x: 400, y: 800 };
  e.wheel({ ...at, deltaY: -100 });
  e.wheel({ ...at, deltaY: -100 });
  e.tick(16);
  e.pointerMove({ x: 1500, y: 200, t: 20 });
  settleZoom(e, 16);
  assert.equal(e.view.s, 1.2);
  const d = { dx: (at.x - e.view.tx) / e.view.s, dy: (at.y - e.view.ty) / e.view.s };
  assert.ok(Math.abs(d.dx - at.x) < 1e-6 && Math.abs(d.dy - at.y) < 1e-6, JSON.stringify(d));
});

test('휠_확대_움직임_중_키_확대_Esc_내보내기_확대연동_복귀', () => {
  const e = engine({ settings: { 'draw.esc': 'step' } });
  e.wheel({ x: 960, y: 540, deltaY: -100 });
  e.wheel({ x: 960, y: 540, deltaY: -100 });
  e.tick(16);
  e.tick(33);
  assert.ok(e.view.s > 1 && e.view.s < 1.2);
  assert.equal(e.exportDocument().view.s, 1.2, '저장은 닿을 보기로');
  assert.ok(e.view.s < 1.2, '내보내기는 상태를 바꾸지 않는다');
  key(e, 'ArrowUp');
  assert.equal(e.view.s, 1.3, '키 확대는 움직이던 목표에서 한 칸, 바로');
  assert.equal(e.zoomTarget, null);

  e.wheel({ x: 960, y: 540, deltaY: -100 });
  e.tick(50);
  assert.ok(e.zoomTarget != null);
  assert.deepEqual(key(e, 'Escape').effects, []);
  assert.deepEqual(e.view, { s: 1, tx: 0, ty: 0 }, 'Esc = 1×, 움직임도 멈춤');
  assert.equal(e.zoomTarget, null);
  e.tick(66);
  assert.equal(e.view.s, 1);

  // 1×에서 막 시작한 확대(아직 화면은 1×)도 Esc가 먼저 멈춘다
  e.wheel({ x: 960, y: 540, deltaY: -100 });
  assert.deepEqual(key(e, 'Escape').effects, []);
  assert.equal(e.zoomTarget, null);
  assert.deepEqual(key(e, 'Escape').effects, [{ type: 'exit', reason: 'esc' }]);

  // 손 모드 끌기(같은 배율 이동)는 움직임을 끊지 않는다
  const p = engine({ settings: { 'draw.rightClickPan': true }, view: { s: 2, tx: -400, ty: -200 } });
  p.wheel({ x: 960, y: 540, deltaY: -100 });
  p.tick(16);
  p.setView({ s: p.view.s, tx: p.view.tx - 10, ty: p.view.ty });
  settleZoom(p, 16);
  assert.equal(p.view.s, 2.1);

  // 확대 연동(Alt+2 → 판서): 움직이는 중 우클릭 복귀는 마지막 휠 배율로 넘긴다
  const zd = new InkEngine({ zoomLinked: true, view: { s: 2, tx: -400, ty: -200 }, viewport: { w: 1920, h: 1080 } });
  zd.wheel({ x: 960, y: 540, deltaY: -100 });
  zd.tick(16);
  const fx = click(zd, 960, 540, 2);
  assert.equal(fx.length, 1);
  assert.equal(fx[0].type, 'returnToZoom');
  assert.equal(/** @type {any} */ (fx[0]).view.s, 2.1);
  assert.equal(zd.zoomTarget, null);
});

test('Ctrl휠_굵기_맥_천천히_한칸도_한단계_트랙패드는_모아서', () => {
  const mac = engine({ platform: 'macos' });
  const w0 = mac.widthPx;
  mac.wheel({ x: 10, y: 10, deltaY: -4.000244140625, metaKey: true });
  assert.equal(mac.widthPx, w0 + 1, '맥 Cmd+휠 천천히 한 칸 = 굵기 +1');
  assert.equal(mac.view.s, 1);
  assert.equal(mac.zoomTarget, null, '굵기 휠은 확대하지 않는다');
  for (let i = 0; i < 9; i++) mac.wheel({ x: 10, y: 10, deltaY: 4, metaKey: true }); // 트랙패드 36 pt
  assert.equal(mac.widthPx, w0 + 1, '한 칸(40 pt) 전에는 그대로');
  mac.wheel({ x: 10, y: 10, deltaY: 4, metaKey: true });
  assert.equal(mac.widthPx, w0, '40 pt = 한 단계');
  // 맥 Ctrl+휠(핀치)은 굵기가 아니라 확대
  mac.wheel({ x: 10, y: 10, deltaY: -20, ctrlKey: true });
  assert.ok(mac.zoomTarget != null && Math.abs(mac.zoomTarget - 1.05) < 1e-9);
});

test('글자_바깥클릭_확정과_더블클릭_다시고치기', () => {
  const e = engine();
  key(e, 'KeyT');
  click(e, 100, 100);
  e.textInput('핵심 공식');
  click(e, 900, 900);
  assert.equal(e.editing, null, '바깥 클릭 = 입력 끝');
  assert.equal(e.items.length, 1);
  key(e, 'KeyS');
  click(e, 110, 110);
  e.doubleClick({ x: 110, y: 110, t: 0 });
  assert.equal(e.editing?.text, '핵심 공식');
  assert.ok(e.hidden.has(e.items[0].id), '고치는 동안 원래 글자 숨김');
  e.textInput('수정');
  key(e, 'Escape');
  assert.equal(/** @type {any} */ (e.items[0]).text, '수정');
  assert.equal(e.undoStack.at(-1)?.type, 'setAttr');
  e.undo();
  assert.equal(/** @type {any} */ (e.items[0]).text, '핵심 공식');
  e.doubleClick({ x: 110, y: 110, t: 0 });
  e.textInput('');
  key(e, 'Escape');
  assert.equal(e.items.length, 0, '비우면 지움');
});

test('글자_commitText_글꼴과_굵기_저장_및_편집_되돌리기', () => {
  const e = engine();
  key(e, 'KeyT');
  click(e, 100, 100);
  e.editing = { .../** @type {any} */ (e.editing), fontFamily: 'Paperlogy', fontWeight: 600 };
  e.textInput('제목');
  assert.equal(e.commitText(), true);
  const created = /** @type {any} */ (e.items[0]);
  assert.equal(created.fontFamily, 'Paperlogy');
  assert.equal(created.fontWeight, 600);

  assert.equal(e.editTextItem(created.id), true);
  e.editing = { .../** @type {any} */ (e.editing), fontFamily: 'Paperlogy', fontWeight: 600 };
  assert.equal(e.commitText(), false, '변화가 없으면 명령을 쌓지 않음');

  assert.equal(e.editTextItem(created.id), true);
  e.editing = { .../** @type {any} */ (e.editing), fontFamily: 'Freesentation', fontWeight: 500 };
  assert.equal(e.commitText(), true);
  const updated = /** @type {any} */ (e.items[0]);
  assert.equal(updated.fontFamily, 'Freesentation');
  assert.equal(updated.fontWeight, 500);
  assert.equal(e.undoStack.at(-1)?.type, 'setAttr');

  e.undo();
  assert.equal(/** @type {any} */ (e.items[0]).fontFamily, 'Paperlogy');
  assert.equal(/** @type {any} */ (e.items[0]).fontWeight, 600);

  e.redo();
  assert.equal(/** @type {any} */ (e.items[0]).fontFamily, 'Freesentation');
  assert.equal(/** @type {any} */ (e.items[0]).fontWeight, 500);

  // DZ-06 · DZ-07: editTextItem은 기존 fontWeight를 유지하고, 편집 중 fontSize 변경도 commitText에 반영
  assert.equal(e.editTextItem(created.id), true);
  assert.equal(/** @type {any} */ (e.editing).fontWeight, 500);
  e.textInput('제목 추가');
  assert.equal(e.commitText(), true);
  assert.equal(/** @type {any} */ (e.items[0]).fontWeight, 500);

  assert.equal(e.editTextItem(created.id), true);
  e.editing = { ...e.editing, fontSize: 36 };
  assert.equal(e.commitText(), true);
  assert.equal(e.items[0].fontSize, 36);
  e.undo();
  assert.equal(e.items[0].fontSize, 24);
});

test('칠판_여러장_자리와_되돌리기', () => {
  const b = engine({ docOptions: { mode: 'board' } });
  drag(b, line(100, 100, 200, 100, 4));
  b.addPage();
  assert.equal(b.doc.pages.length, 2);
  assert.equal(b.doc.activePage, 1);
  assert.equal(b.items.length, 0);
  drag(b, line(100, 300, 200, 300, 4));
  b.gotoPage(0);
  assert.equal(b.items.length, 1);
  b.undo();
  assert.equal(b.doc.activePage, 1, '되돌리는 장으로 옮겨 감');
  assert.equal(b.items.length, 0);
  b.undo();
  assert.equal(b.doc.pages.length, 1);
  assert.equal(b.doc.activePage, 0);
});

/**
 * 확정본 조합 → 키 사건(시험용).
 * @param {string} combo
 * @param {'windows'|'macos'} platform
 */
function comboEvent(combo, platform) {
  const parts = combo.split('+');
  const k = parts.pop() ?? '';
  const named = /** @type {Record<string, string>} */ ({ Esc: 'Escape', Space: 'Space', Up: 'ArrowUp', Down: 'ArrowDown', '/': 'Slash' });
  return {
    code: named[k] ?? (/^[A-Z]$/.test(k) ? `Key${k}` : /^[0-9]$/.test(k) ? `Digit${k}` : k),
    key: k,
    ctrlKey: parts.includes('Ctrl'),
    altKey: parts.includes('Alt') || parts.includes('Option'),
    shiftKey: parts.includes('Shift'),
    metaKey: parts.includes(platform === 'macos' ? 'Cmd' : 'Win'),
    t: 10_000,
  };
}

test('판서_키_40칸_엔진_동작표_윈도우_맥', () => {
  /** @type {Record<string, { setup?: (e: InkEngine) => void, check: (e: InkEngine, effects: any[]) => void }>} */
  const table = {
    'd-pen': { setup: (e) => e.setTool('marker'), check: (e) => assert.equal(e.tool, 'pen') },
    'd-marker': { check: (e) => assert.equal(e.tool, 'marker') },
    'd-text': { check: (e) => assert.equal(e.tool, 'text') },
    'd-select': { check: (e) => assert.equal(e.tool, 'select') },
    'd-eraser': { check: (e) => assert.equal(e.tool, 'eraser') },
    'd-line': { check: (e) => assert.equal(e.shapeTool, 'line') },
    'd-rect': { check: (e) => assert.equal(e.shapeTool, 'rect') },
    'd-ellipse': { check: (e) => assert.equal(e.shapeTool, 'ellipse') },
    'd-arrow': { check: (e) => assert.equal(e.shapeTool, 'arrow') },
    'd-mosaic': { check: (_e, fx) => assert.deepEqual(fx, []) },
    'd-clear': {
      setup: (e) => drag(e, line(10, 10, 100, 10, 4)),
      check: (e, fx) => {
        assert.equal(e.items.length, 0);
        assert.equal(fx[0].text, INK_NOTICES.cleared);
      },
    },
    'd-red': { setup: (e) => e.setColor('B'), check: (e) => assert.equal(e.color, 'R') },
    'd-yellow': { check: (e) => assert.equal(e.color, 'Y') },
    'd-green': { check: (e) => assert.equal(e.color, 'G') },
    'd-orange': { check: (e) => assert.equal(e.color, 'O') },
    'd-blue': { check: (e) => assert.equal(e.color, 'B') },
    'd-lime': { check: (e) => assert.equal(e.color, 'L') },
    'd-color-white': { check: (e) => assert.equal(e.color, 'W') },
    'd-color-black': { check: (e) => assert.equal(e.color, 'K') },
    'd-white': { check: (e) => assert.equal(e.background, 'white-dot') },
    'd-black': { check: (e) => assert.equal(e.background, 'black-slate') },
    'd-board-picker': { check: (_e, fx) => assert.deepEqual(fx, [{ type: 'toggleBoardPicker' }]) },
    'd-style': { check: (_e, fx) => assert.deepEqual(fx, [{ type: 'toggleStyle' }]) },
    'd-toolbar': { check: (_e, fx) => assert.deepEqual(fx, [{ type: 'toggleToolbar' }]) },
    'd-undo': { setup: (e) => drag(e, line(10, 10, 100, 10, 4)), check: (e) => assert.equal(e.items.length, 0) },
    'd-redo': {
      setup: (e) => {
        drag(e, line(10, 10, 100, 10, 4));
        e.undo();
      },
      check: (e) => assert.equal(e.items.length, 1),
    },
    'd-copy': { check: (_e, fx) => assert.deepEqual(fx, [{ type: 'copy' }]) },
    'd-save': { check: (_e, fx) => assert.deepEqual(fx, [{ type: 'save' }]) },
    'd-restore': { check: (_e, fx) => assert.deepEqual(fx, [{ type: 'restore' }]) },
    'd-center': {
      setup: (e) => e.setView({ s: 3, tx: -100, ty: -100 }),
      check: (e, fx) => {
        assert.deepEqual(fx, [{ type: 'centerCursor' }]);
        assert.equal(e.view.s, 1);
      },
    },
    'd-zin': { check: (e) => assert.equal(e.view.s, 1.1) },
    'd-zout': { setup: (e) => e.setView({ s: 3, tx: 0, ty: 0 }), check: (e) => assert.equal(e.view.s, 2.9) },
    'd-wup': { check: (e) => assert.equal(e.widthPx, 5) },
    'd-wdown': { check: (e) => assert.equal(e.widthPx, 3) },
    'd-help': { check: (e, fx) => assert.deepEqual([e.helpOpen, fx], [true, [{ type: 'help', open: true }]]) },
    'd-exit': { check: (_e, fx) => assert.deepEqual(fx, [{ type: 'exit', reason: 'esc' }]) },
    'd-element': { check: (_e, fx) => assert.deepEqual(fx, [{ type: 'toggleElements' }]) },
    // 후속(R-DRAW-7): d-spot은 키는 먹지만 아무 일 없음; d-check/d-number는 스탬프 모드 활성화
    'd-spot': { check: (e, fx) => assert.deepEqual([fx, e.undoStack.length, e.tool], [[], 0, 'pen']) },
    'd-check': { check: (e, fx) => assert.deepEqual([fx, e.stampMode, e.tool], [[], 'check', 'select']) },
    'd-number': { check: (e, fx) => assert.deepEqual([fx, e.stampMode, e.tool], [[], 'number', 'select']) },
  };
  assert.deepEqual(Object.keys(table).sort(), [...DRAW_KEY_IDS].sort(), '40칸 모두');
  for (const platform of /** @type {const} */ (['windows', 'macos'])) {
    for (const id of DRAW_KEY_IDS) {
      const e = engine({ platform });
      e.pointerMove({ x: 960, y: 540, t: 0 });
      const row = table[id];
      row.setup?.(e);
      const r = e.keyDown(comboEvent(defaultDrawCombo(id, platform), platform));
      assert.equal(r.handled, true, `${platform} ${id} 처리`);
      row.check(e, r.effects);
    }
  }
});

test('설정에서_판서키를_바꾸면_바로_새키로_판정', () => {
  const e = engine({ shortcuts: [{ id: 'd-pen', combo: 'P' }] });
  key(e, 'KeyM');
  e.setShortcuts([
    { id: 'd-pen', combo: 'A' },
    { id: 'd-marker', combo: '' },
  ]);
  assert.equal(key(e, 'KeyP').handled, false, '옛 키는 화면 안 키가 아님');
  assert.equal(key(e, 'KeyM').handled, false, '비운 칸');
  assert.equal(e.tool, 'marker');
  key(e, 'KeyA');
  assert.equal(e.tool, 'pen');
  e.setShortcuts([{ id: 'd-undo', combo: 'Ctrl+Shift+Z' }]);
  drag(e, line(10, 10, 100, 10, 4));
  assert.equal(key(e, 'KeyZ', { ctrlKey: true }).handled, false);
  key(e, 'KeyZ', { ctrlKey: true, shiftKey: true });
  assert.equal(e.items.length, 0);
  assert.equal(e.undoLabel, 'Ctrl+Shift+Z', '섬 문구도 바뀐 키');
});

test('세션에서_문서_만들기와_렌더_변경_표시', () => {
  const opts = documentOptionsFromSession({ session: 17, board: false, monitor: { id: 1, bounds: { x: 1920, y: 0, w: 2880, h: 1800 }, scale: 1.5 }, layoutFingerprint: 'fp' });
  assert.deepEqual(opts, { id: 'draw-17', mode: 'draw', monitorId: 1, layoutFingerprint: 'fp', docSize: { w: 1920, h: 1200 }, physSize: { w: 2880, h: 1800 }, scale: 1.5, frameId: 17 });
  const e = new InkEngine({ docOptions: opts, viewport: { w: 1920, h: 1200 } });
  let calls = 0;
  const off = e.subscribe(() => calls++);
  const rev = e.revs.doc;
  drag(e, line(100, 100, 300, 100, 4));
  assert.equal(e.revs.doc, rev + 1);
  assert.equal(e.lastChange.kind, 'append', '획 하나 추가 = 아래층 증분 그리기');
  key(e, 'KeyK');
  assert.equal(e.lastChange.kind, 'full');
  assert.ok(calls > 0);
  off();
  const n = calls;
  key(e, 'KeyK');
  assert.equal(calls, n, '구독 해제');
});

test('도구막대_도형도구_굵기64px_배경전환_영어알림', () => {
  const e = engine({ settings: { 'draw.width': 4, 'general.lang': 'en' } });
  assert.equal(e.lang, 'en');

  // 도형 도구 선택 후 드래그 → shape 생성 (수정 키 없이도)
  e.setShapeTool('rect');
  assert.equal(e.tool, 'pen');
  assert.equal(e.shapeTool, 'rect');
  drag(e, line(100, 100, 300, 220, 4));
  assert.equal(e.items[0].kind, 'shape');
  assert.equal(/** @type {any} */ (e.items[0]).shape, 'rect');

  // 다른 도구로 전환하면 shapeTool 초기화
  e.setTool('marker');
  assert.equal(e.shapeTool, null);

  // 패널에서 64px까지 설정 가능(엔진 내부), setBackground 직접 전환
  assert.equal(e.setWidth(50), true);
  assert.equal(e.widthPx, 50);
  assert.equal(e.setBackground('white'), true);
  assert.equal(e.background, 'white-dot');
  assert.equal(e.setBackground('frame'), true);
  assert.equal(e.background, 'frame');

  // 영어 알림 문구
  const fx = e.runAction('d-clear');
  assert.deepEqual(fx, [{ type: 'notice', text: 'Cleared all drawings', action: 'undo' }]);
});

test('칠판_PgDn_PgUp_쪽넘기기_독립획_지금쪽만지우기_그리기모드비간섭', () => {
  // 1) 칠판 모드(Ctrl+4 / ⌃4): PgDn = 새 빈 쪽·다음 쪽, PgUp = 이전 쪽
  const board = engine({ docOptions: { mode: 'board' } });
  key(board, 'KeyK'); // 검은 칠판
  drag(board, line(100, 100, 300, 100, 4));
  assert.equal(board.items.length, 1);
  assert.equal(board.islandPatch.pageIndex, 0);
  assert.equal(board.islandPatch.pageCount, 1);

  const r1 = key(board, 'PageDown');
  assert.equal(r1.handled, true);
  assert.equal(board.doc.activePage, 1);
  assert.equal(board.doc.pages.length, 2);
  assert.equal(board.background, 'black-slate', '새 쪽도 현재 칠판 바탕을 잇는다');
  assert.equal(board.items.length, 0, '새 쪽은 빈 칠판');
  assert.equal(board.islandPatch.pageIndex, 1);
  assert.equal(board.islandPatch.pageCount, 2);

  // 두 번째 쪽에 획 2개 추가
  drag(board, line(100, 200, 300, 200, 4));
  drag(board, line(100, 300, 300, 300, 4));
  assert.equal(board.items.length, 2);

  // repeat·제스처 중에는 중복 쪽 생성 안 함
  const rep = key(board, 'PageDown', { repeat: true });
  assert.equal(rep.handled, true);
  assert.equal(board.doc.pages.length, 2);

  // PgUp으로 0번 쪽 복귀 → 첫 쪽의 획 1개가 그대로
  const r2 = key(board, 'PageUp');
  assert.equal(r2.handled, true);
  assert.equal(board.doc.activePage, 0);
  assert.equal(board.items.length, 1);
  assert.equal(board.islandPatch.pageIndex, 0);
  assert.equal(board.islandPatch.pageCount, 2);

  // 0번 쪽에서 한 번 더 PgUp은 무시되지만 키는 먹는다
  assert.equal(key(board, 'PageUp').handled, true);
  assert.equal(board.doc.activePage, 0);

  // 중간 쪽(0번)에서 PgDn은 새 쪽을 만들지 않고 1번 쪽으로 이동
  assert.equal(key(board, 'PageDown').handled, true);
  assert.equal(board.doc.activePage, 1);
  assert.equal(board.doc.pages.length, 2);
  assert.equal(board.items.length, 2);

  // 다 지우기(E)는 지금 쪽(1번)만 비우고 0번 쪽 획은 그대로 둔다
  key(board, 'KeyE');
  assert.equal(board.items.length, 0);
  assert.equal(board.doc.pages[0].items.length, 1);
  key(board, 'KeyZ', { ctrlKey: true });
  assert.equal(board.items.length, 2, 'Ctrl+Z로 지금 쪽 획 복구');

  // 글자 입력 중에는 PgDn/PgUp을 입력 상자로 남긴다
  key(board, 'KeyT');
  click(board, 200, 200);
  assert.equal(key(board, 'PageDown').handled, false);
  key(board, 'Escape');

  // 2) 그리기(화면 위) 모드에서는 PgDn/PgUp을 가로채지 않는다(W/K 임시 칠판 전환 중 포함)
  const draw = engine({ docOptions: { mode: 'draw' } });
  assert.equal(key(draw, 'PageDown').handled, false);
  assert.equal(key(draw, 'PageUp').handled, false);
  key(draw, 'KeyK');
  assert.equal(draw.background, 'black-slate');
  assert.equal(key(draw, 'PageDown').handled, false);
  assert.equal(draw.doc.pages.length, 1);
});

test('통합_판서_단축키_도형1_4_흰검색ShiftWK_스타일I_툴바V_모자이크5_동작', () => {
  const e = engine();
  // 1~4: 도형 토글 및 해제
  const fxRect = key(e, 'Digit2');
  assert.equal(e.shapeTool, 'rect');
  assert.equal(fxRect.handled, true);
  assert.deepEqual(fxRect.effects, [{ type: 'toolChanged' }]);
  key(e, 'Digit2');
  assert.equal(e.shapeTool, null, '같은 도형 키 재입력 시 자유 펜으로 복귀');
  key(e, 'Digit4');
  assert.equal(e.shapeTool, 'arrow');

  // 도구 키도 도형 키처럼 바뀌었다고 알린다(바깥이 도구별 크기를 되살리는 신호)
  assert.deepEqual(key(e, 'KeyT').effects, [{ type: 'toolChanged' }]);
  key(e, 'Digit4');

  // repeat 억제
  const repShape = key(e, 'Digit1', { repeat: true });
  assert.equal(e.shapeTool, 'arrow', 'NO_REPEAT 칸은 repeat 무시');
  assert.equal(repShape.effects.length, 0);

  // Shift+W / Shift+K = 펜 색, W / K = 칠판 배경
  key(e, 'KeyW', { shiftKey: true });
  assert.equal(e.color, 'W');
  assert.equal(e.background, 'frame');
  key(e, 'KeyK', { shiftKey: true });
  assert.equal(e.color, 'K');
  assert.equal(e.background, 'frame');
  key(e, 'KeyW');
  assert.equal(e.background, 'white-dot');

  // 5(d-mosaic): Alt+1에서는 no-op
  const mosaic = key(e, 'Digit5');
  assert.equal(mosaic.handled, true);
  assert.deepEqual(mosaic.effects, []);

  // I(d-style), V(d-toolbar)
  assert.deepEqual(key(e, 'KeyI').effects, [{ type: 'toggleStyle' }]);
  assert.deepEqual(key(e, 'KeyV').effects, [{ type: 'toggleToolbar' }]);
});

test('확대_연동_ZoomDraw_우클릭_복귀_Esc_1배율스킵_edgePush억제', () => {
  const zd = new InkEngine({
    zoomLinked: true,
    view: { s: 2.5, tx: -300, ty: -200 },
    viewport: { w: 1920, h: 1080 },
    settings: { 'draw.rightClickPan': true, 'draw.esc': 'step' },
  });
  assert.equal(zd.edgePushCooldownMs, EDGE_PUSH_SUPPRESS_MS, '진입 직후 가장자리 밀기 억제');

  // rightClickPan: true 여도 확대 연동 모드에서는 즉시 returnToZoom 반환
  const ret1 = click(zd, 400, 300, 2);
  assert.deepEqual(ret1, [{ type: 'returnToZoom', view: { s: 2.5, tx: -300, ty: -200 } }]);

  // 1.0배율로 축소한 상태에서도 우클릭 시 exit가 아닌 returnToZoom 반환
  zd.setView({ s: 1, tx: 0, ty: 0 });
  assert.deepEqual(click(zd, 400, 300, 2), [{ type: 'returnToZoom', view: { s: 1, tx: 0, ty: 0 } }]);

  // 획 드래그(gesture != null) 도중 우클릭은 무시
  zd.setView({ s: 2.5, tx: -300, ty: -200 });
  zd.pointerDown({ x: 500, y: 500, button: 0, t: 10 });
  assert.deepEqual(zd.pointerDown({ x: 520, y: 520, button: 2, t: 20 }), []);
  zd.pointerUp({ x: 530, y: 530, button: 0, t: 30 });

  // 텍스트 편집 중 캔버스 우클릭 → 편집 취소 후 returnToZoom
  zd.setTool('text');
  click(zd, 600, 600, 0);
  zd.textInput('임시 글자');
  assert.ok(zd.editing);
  const retText = click(zd, 200, 200, 2);
  assert.equal(zd.editing, null);
  assert.deepEqual(retText, [{ type: 'returnToZoom', view: { s: 2.5, tx: -300, ty: -200 } }]);

  // Esc(step): 2.5배에서도 1× 리셋 단계를 건너뛰고 바로 전체 종료(exit)
  const escFx = key(zd, 'Escape').effects;
  assert.deepEqual(escFx, [{ type: 'exit', reason: 'esc' }]);
});

test('비오염_자동색상_상태기계_원자적Undo_형광펜복구_텍스트보호_autoInkColor꺼짐', () => {
  // 1) 화면 형광펜 G → 보드 진입(Y 자동추천) → 보드에서 파랑 B 수동 선택 → 화면 복귀/Undo 시 형광펜 G와 펜 R 완벽 복구
  const e = engine({ settings: { 'draw.color': 'R' } });
  e.setTool('marker');
  e.setColor('G');
  assert.equal(e.color, 'G');
  const prevUndo = e.undoStack.length;
  assert.equal(e.setBackground('green-chalk'), true);
  assert.equal(e.undoStack.length, prevUndo + 1, 'setBg는 원자적 1건만 스택에 쌓는다');
  assert.equal(e.color, 'Y', '초록 칠판 형광펜 자동 추천 Y');
  e.setColor('B'); // 보드 위 명시적 변경 → userMarkerColor(G)를 오염시키지 않음
  assert.equal(e.color, 'B');
  assert.equal(e.userMarkerColor, 'G');
  assert.equal(e.setBackground('frame'), true);
  assert.equal(e.color, 'G', '화면 복귀 시 형광펜 G 완벽 복구');
  e.setTool('pen');
  assert.equal(e.color, 'R', '펜 색 R도 비오염 유지');

  // Undo 1번으로 frame → green-chalk → Undo → frame 왕복 검증
  e.setBackground('white-dot');
  assert.equal(e.color, 'K');
  e.undo();
  assert.equal(e.background, 'frame');
  assert.equal(e.color, 'R');

  // 2) editing.id != null 중 배경 전환 시 editing.color 원본을 변조하지 않음
  e.setTool('text');
  e.setColor('K');
  click(e, 200, 200);
  e.textInput('안녕');
  click(e, 50, 50); // 확정 -> items[0].kind === 'text', color === 'K'
  const textId = e.items[0].id;
  e.editTextItem(textId);
  assert.equal(e.editing?.id, textId);
  e.setBackground('black-slate');
  assert.equal(e.editing?.color, 'K', '편집 중 원본 editing.color는 유지(표시 색만 resolveBoardInkColor)');

  // 3) autoInkColor: false 시 draw.color 그대로 유지
  const manual = engine({ docOptions: { mode: 'board', background: 'green-chalk' }, autoInkColor: false, initialDrawColor: 'B', settings: { 'draw.color': 'B' } });
  assert.equal(manual.color, 'B');

  // 4) restoreKept 레거시(white/black) 정규화 + board 모드에서 frame 페이지 치환
  const board = engine({ docOptions: { mode: 'board', background: 'blue-dot' } });
  board.restoreKept(
    {
      schemaVersion: 1,
      id: 'k',
      mode: 'draw',
      monitorId: 0,
      layoutFingerprint: '',
      docSize: { w: 1920, h: 1080 },
      physSize: { w: 1920, h: 1080 },
      scale: 1,
      frameId: null,
      background: 'frame',
      activePage: 0,
      view: { s: 1, tx: 0, ty: 0 },
      pages: [
        { id: 'p1', background: 'frame', items: [] },
        { id: 'p2', background: 'white', items: [] },
        { id: 'p3', background: 'black', items: [] },
      ],
    },
    'same',
  );
  assert.deepEqual(
    board.doc.pages.map((p) => p.background),
    ['blue-dot', 'white-dot', 'black-slate'],
  );

  // 5) Shift+B(d-board-picker) & NO_REPEAT 검증
  const firstPicker = key(board, 'KeyB', { shiftKey: true });
  assert.deepEqual(firstPicker.effects, [{ type: 'toggleBoardPicker' }]);
  const repeatPicker = key(board, 'KeyB', { shiftKey: true, repeat: true });
  assert.deepEqual(repeatPicker.effects, [], 'Shift+B는 repeat 무시');

  // 6) 칠판 세션 진입 후 첫 setSettings(..., { initial: true })가 자동 펜 색을 덮어쓰지 않음
  const greenAuto = engine({
    docOptions: { mode: 'board', background: 'green-chalk' },
    autoInkColor: true,
    initialDrawColor: 'R',
    settings: { 'draw.color': 'R', 'board.autoInkColor': true },
  });
  assert.equal(greenAuto.color, 'W');
  greenAuto.setSettings({ 'draw.color': 'R', 'board.autoInkColor': true }, { initial: true });
  assert.equal(greenAuto.color, 'W', '첫 setSettings에서도 green-chalk 추천 펜 W 유지');
  assert.equal(greenAuto.islandPatch.penHex, '#FFFFFF');
});

test('글자도구_직접선택_이동_Alt복제_모서리리사이즈_더블클릭편집_호버', () => {
  const e = engine();
  // 텍스트 생성
  e.setTool('text');
  click(e, 200, 200);
  e.textInput('핵심 포인트');
  key(e, 'Escape');
  assert.equal(e.items.length, 1);
  assert.deepEqual(e.selection, [], 'Esc 확정 직후에는 선택을 비워 다음 Esc 동작을 보존');
  const t0 = /** @type {import('./inkEngine.js').TextItem} */ (e.items[0]);
  const cx = t0.x + t0.w / 2;
  const cy = t0.y + t0.h / 2;

  // 위에 겹치는 펜 획을 하나 더 그려도 글자 도구에서는 텍스트를 우선 잡는다
  e.setTool('pen');
  drag(e, line(t0.x - 10, cy, t0.x + t0.w + 10, cy, 5));
  e.setTool('text');

  // 호버: 텍스트 위 → hoverBox + move 커서, 빈 공간 → 해제
  e.pointerMove({ x: cx, y: cy, t: 10 });
  assert.ok(e.hoverBox(), '텍스트 위 호버 박스 표시');
  assert.equal(e.hoverCursor(), 'move');
  e.pointerLeave();
  assert.equal(e.hoverBox(), null);
  assert.equal(e.hoverCursor(), null);

  // 글자 도구에서 기존 텍스트 클릭 → 새 상자 생성 대신 선택
  click(e, cx, cy);
  assert.equal(e.editing, null, '기존 텍스트 클릭은 새 텍스트 상자를 열지 않음');
  assert.deepEqual(e.selection, [t0.id]);
  assert.equal(e.hoverBox(), null, '이미 선택된 텍스트는 중복 호버 박스를 그리지 않음');

  // 빈 공간 클릭: 선택 해제(새 텍스트 상자 바로 열지 않음) → 한 번 더 클릭하면 새 상자 열림
  click(e, 700, 700);
  assert.deepEqual(e.selection, []);
  assert.equal(e.editing, null);
  click(e, 700, 700);
  assert.ok(e.editing, '비선택 상태에서 빈 공간 클릭 시 새 텍스트 생성');
  key(e, 'Escape'); // 빈 텍스트라 추가되지 않음
  assert.equal(e.items.length, 2);

  // 글자 도구에서 드래그로 직접 이동 + Undo/Redo
  const origX = t0.x;
  const origY = t0.y;
  e.pointerDown({ x: cx, y: cy, button: 0, t: 20 });
  e.pointerMove({ x: cx + 60, y: cy + 40, t: 30 });
  e.pointerUp({ x: cx + 60, y: cy + 40, button: 0, t: 40 });
  const moved = /** @type {import('./inkEngine.js').TextItem} */ (e.items.find((i) => i.id === t0.id));
  assert.ok(Math.abs(moved.x - (origX + 60)) < 1e-6 && Math.abs(moved.y - (origY + 40)) < 1e-6);
  e.undo();
  const undone = /** @type {import('./inkEngine.js').TextItem} */ (e.items.find((i) => i.id === t0.id));
  assert.ok(Math.abs(undone.x - origX) < 1e-6 && Math.abs(undone.y - origY) < 1e-6);
  e.redo();

  // 모서리 핸들 호버 및 드래그로 비례 크기 조절 + Undo
  const box = e.selectionBox();
  assert.ok(box);
  const seX = box.x + box.w;
  const seY = box.y + box.h;
  e.pointerMove({ x: seX, y: seY, t: 50 });
  assert.equal(e.hoverCursor(), 'nwse-resize');
  e.pointerDown({ x: seX, y: seY, button: 0, t: 55 });
  e.pointerMove({ x: box.x + box.w * 1.5, y: box.y + box.h * 1.5, t: 65 });
  assert.equal(e.getState().resizingFontPx, 36);
  e.pointerUp({ x: box.x + box.w * 1.5, y: box.y + box.h * 1.5, button: 0, t: 70 });
  const resized = /** @type {import('./inkEngine.js').TextItem} */ (e.items.find((i) => i.id === t0.id));
  assert.ok(Math.abs(resized.fontSize - 36) < 0.5, '대각선 1.5배 리사이즈로 글자 크기 비례 확대');
  e.undo();
  assert.equal(/** @type {import('./inkEngine.js').TextItem} */ (e.items.find((i) => i.id === t0.id)).fontSize, 24);

  // Alt+드래그 복제: 원본 유지 + 복제본 생성 및 선택
  const b2 = e.selectionBox();
  assert.ok(b2);
  const m2x = b2.x + b2.w / 2;
  const m2y = b2.y + b2.h / 2;
  e.pointerDown({ x: m2x, y: m2y, button: 0, altKey: true, t: 80 });
  e.pointerMove({ x: m2x + 80, y: m2y + 20, altKey: true, t: 90 });
  assert.equal(e.hidden.size, 0, 'Alt+드래그 복제 중에는 원본을 숨기지 않음');
  e.pointerUp({ x: m2x + 80, y: m2y + 20, button: 0, altKey: true, t: 100 });
  assert.equal(e.items.filter((i) => i.kind === 'text').length, 2, 'Alt+드래그로 복제 텍스트 생성');
  assert.notEqual(e.selection[0], t0.id, '복제 직후 새 텍스트가 선택됨');

  // 글자 도구에서 더블클릭으로 다시 편집(겹친 획 무시)
  const clone = /** @type {import('./inkEngine.js').TextItem} */ (e.items.find((i) => i.id === e.selection[0]));
  e.doubleClick({ x: clone.x + clone.w / 2, y: clone.y + clone.h / 2, t: 110 });
  assert.equal(e.editing?.id, clone.id);
  e.textInput('복제 수정');
  // Ctrl+Enter 확정 (일반 Enter는 줄바꿈용으로 통과)
  assert.equal(key(e, 'Enter').handled, false);
  assert.equal(key(e, 'Enter', { ctrlKey: true }).handled, true);
  assert.equal(e.editing, null);
  assert.equal(/** @type {import('./inkEngine.js').TextItem} */ (e.items.find((i) => i.id === clone.id)).text, '복제 수정');
});

test('글자_편집중이동_정렬_배지스타일_글꼴_크기_및_키보드단축키', () => {
  const e = engine();
  e.setTool('text');
  click(e, 300, 300);
  e.textInput('제목\n부제목');
  e.setTextAlign('center');
  e.setTextBgStyle('badge');
  e.moveEditing(25, -15);
  assert.equal(e.commitText(), true);
  const created = /** @type {import('./inkEngine.js').TextItem} */ (e.items[0]);
  assert.equal(created.align, 'center');
  assert.equal(created.bgStyle, 'badge');

  // 새 텍스트 열면 마지막 정렬/배경 스타일을 기억
  click(e, 500, 500);
  assert.equal(e.editing?.align, 'center');
  assert.equal(e.editing?.bgStyle, 'badge');
  key(e, 'Escape');

  // 선택 후 스타일·정렬·글꼴·크기 변경(Undo 가능)
  e.selection = [created.id];
  const beforeX = created.x;
  assert.equal(e.setTextBgStyle('outline'), true);
  const outlined = /** @type {import('./inkEngine.js').TextItem} */ (e.items[0]);
  assert.equal(outlined.bgStyle, 'outline');
  assert.ok(outlined.x > beforeX, '배지→외곽선 전환 시 패딩 보정으로 본문 위치 유지');

  assert.equal(e.setTextFont('Freesentation', 700), true);
  assert.equal(/** @type {any} */ (e.items[0]).fontFamily, 'Freesentation');
  assert.equal(/** @type {any} */ (e.items[0]).fontWeight, 700);

  assert.equal(e.setWidth(6), true);
  assert.equal(/** @type {import('./inkEngine.js').TextItem} */ (e.items[0]).fontSize, 36);

  // 편집 중 위치 이동 + 텍스트 변경이 단일 setAttr Undo로 묶임
  e.editTextItem(created.id);
  const prevX = e.editing.x;
  const prevY = e.editing.y;
  e.setEditingPosition(prevX + 40, prevY + 30);
  e.textInput('이동된 제목');
  assert.equal(e.commitText(), true);
  const afterEdit = /** @type {import('./inkEngine.js').TextItem} */ (e.items[0]);
  assert.equal(afterEdit.text, '이동된 제목');
  assert.ok(Math.abs(afterEdit.x - (prevX + 40)) < 1e-6 && Math.abs(afterEdit.y - (prevY + 30)) < 1e-6);
  e.undo();
  const reverted = /** @type {import('./inkEngine.js').TextItem} */ (e.items[0]);
  assert.equal(reverted.text, '제목\n부제목');
  assert.ok(Math.abs(reverted.x - prevX) < 1e-6 && Math.abs(reverted.y - prevY) < 1e-6);

  // 선택 키보드 단축키: 방향키 1px / Shift+방향키 10px, Ctrl+D 복제, Enter/F2 편집, Delete 삭제
  e.selection = [created.id];
  const nx0 = /** @type {import('./inkEngine.js').TextItem} */ (e.items[0]).x;
  const ny0 = /** @type {import('./inkEngine.js').TextItem} */ (e.items[0]).y;
  assert.equal(key(e, 'ArrowRight').handled, true);
  assert.equal(key(e, 'ArrowDown', { shiftKey: true }).handled, true);
  const nudged = /** @type {import('./inkEngine.js').TextItem} */ (e.items[0]);
  assert.ok(Math.abs(nudged.x - (nx0 + 1)) < 1e-6 && Math.abs(nudged.y - (ny0 + 10)) < 1e-6);

  // Enter → 편집 진입 (capture 모드에서는 Enter를 가로채지 않고 F2만 편집)
  assert.equal(key(e, 'Enter').handled, true);
  assert.equal(e.editing?.id, created.id);
  key(e, 'Escape');
  e.selection = [created.id];
  assert.equal(key(e, 'KeyD', { ctrlKey: true }).handled, true);
  assert.equal(e.items.length, 2, 'Ctrl+D 복제');
  assert.equal(key(e, 'Delete').handled, true);
  assert.equal(e.items.length, 1, 'Delete로 선택된 복제본 삭제');
  e.undo();
  assert.equal(e.items.length, 2, 'Delete 실행 취소 복구');

  // 비선택 상태에서는 ArrowUp이 기존대로 확대 동작
  e.selection = [];
  const zoomBefore = e.view.s;
  assert.equal(key(e, 'ArrowUp').handled, true);
  assert.ok(e.view.s > zoomBefore, '비선택 상태 ArrowUp은 기존 확대 유지');

  // capture 모드에서는 선택 상태에서 Enter를 가로채지 않고(F2는 편집 진입)
  const cap = engine({ docOptions: { mode: 'capture' } });
  cap.setTool('text');
  click(cap, 100, 100);
  cap.textInput('캡처 메모');
  cap.commitText();
  cap.selection = [cap.items[0].id];
  assert.equal(key(cap, 'Enter').handled, false, 'capture 모드 Enter는 복사 등 상위 동작을 보존');
  assert.equal(key(cap, 'F2').handled, true);
  assert.equal(cap.editing?.id, cap.items[0].id);
});

test('A-13: 손상 문서(pages: []·비배열 items) 복원 시 예외 없이 빈 페이지를 보정한다', () => {
  const emptyDoc = createInkDocument({ pages: [], activePage: 0 });
  assert.equal(emptyDoc.pages.length, 1);
  assert.equal(emptyDoc.activePage, 0);

  const e = engine();
  const fx = e.restoreKept(/** @type {any} */ ({ document: { pages: [], activePage: 0 } }), 'same');
  assert.ok(Array.isArray(fx));
  assert.equal(e.doc.pages.length, 1);
  assert.equal(e.doc.activePage, 0);
  assert.ok(e.page && Array.isArray(e.items));

  const malformed = createInkDocument(/** @type {any} */ ({ pages: [{ id: 'p0', items: null }], activePage: 99 }));
  assert.equal(malformed.pages.length, 1);
  assert.deepEqual(malformed.pages[0].items, []);
  assert.equal(malformed.activePage, 0);
});

test('A-09: tab_key_and_zoom_linked_hidden_regression — Tab 해제·확대 연동 우클릭·전환 시 제스처/편집 정리', () => {
  // 1) 편집 중 Tab 해제가 누락되어 mods.tab이 고착되지 않는다
  const e = engine();
  e.keyDown({ code: 'Tab' });
  assert.equal(e.mods.tab, true);
  e.openText(100, 100);
  e.keyUp({ code: 'Tab' });
  assert.equal(e.mods.tab, false, '편집 중에도 Tab 해제는 반영되어야 한다');
  e.commitText();
  e.setTool('pen');
  drag(e, [
    [10, 10],
    [120, 40],
  ]);
  assert.equal(e.items[0].kind, 'stroke', 'Tab 해제 후 손그림은 타원이 아닌 자유 획이어야 한다');

  // 2) zoomLinked 상태에서 텍스트 편집 중 우클릭하면 editing과 hidden이 모두 비워진다
  const z = engine({ zoomLinked: true });
  z.setTool('text');
  click(z, 100, 100);
  z.textInput('확대 메모');
  z.commitText();
  const textId = z.items[0].id;
  z.editTextItem(textId);
  assert.equal(z.hidden.has(textId), true);
  const rfx = z.pointerDown({ x: 50, y: 50, t: 10, button: 2 });
  assert.equal(rfx[0].type, 'returnToZoom');
  assert.equal(z.editing, null);
  assert.equal(z.hidden.size, 0, '확대 연동 우클릭 시 편집 중 숨겼던 항목이 복원되어야 한다');

  // 3) 제스처 진행 중 도구/페이지 전환 및 편집 중 undo/redo 시 정리
  const b = engine({ docOptions: { mode: 'board' } });
  b.pointerDown({ x: 20, y: 20, t: 1, button: 0 });
  assert.equal(b.gesture?.kind, 'draw');
  b.setTool('eraser');
  assert.equal(b.gesture, null, 'setTool 시 진행 제스처 정리');

  b.setTool('pen');
  b.pointerDown({ x: 20, y: 20, t: 2, button: 0 });
  b.addPage();
  assert.equal(b.gesture, null, 'addPage 시 진행 제스처 정리');

  b.pointerDown({ x: 20, y: 20, t: 3, button: 0 });
  b.gotoPage(0);
  assert.equal(b.gesture, null, 'gotoPage 시 진행 제스처 정리');

  b.setTool('text');
  click(b, 50, 50);
  b.textInput('첫 글');
  b.commitText();
  const tid = b.items.at(-1).id;
  b.editTextItem(tid);
  b.textInput('수정된 글');
  assert.equal(b.hidden.has(tid), true);
  b.undo();
  assert.equal(b.editing, null, 'undo 시 편집 종료');
  assert.equal(b.hidden.size, 0, 'undo 시 hidden 정리');
});

test('획을 긋는 중 Ctrl+Z나 실행 취소 호출은 진행 중인 획만 버린다', () => {
  for (const undo of [
    (e) => assert.equal(key(e, 'KeyZ', { ctrlKey: true }).handled, true),
    (e) => assert.equal(e.undo(), true),
  ]) {
    const e = engine({ platform: 'windows' });
    drag(e, [[10, 10], [80, 40]]);
    const previous = e.items[0];
    const undoBytes = e.undoBytes;

    e.pointerDown({ x: 20, y: 60, t: 20, button: 0 });
    e.pointerMove({ x: 110, y: 80, t: 28 });
    undo(e);
    e.pointerUp({ x: 120, y: 90, t: 36, button: 0 });

    assert.equal(e.gesture, null);
    assert.deepEqual(e.items, [previous]);
    assert.equal(e.undoBytes, undoBytes);
    assert.equal(e.canRedo, false);
    assert.equal(e.undo(), true);
    assert.deepEqual(e.items, []);
  }
});

test('획을 긋는 중 도구를 바꾸면 기존 도구로 그린 부분을 확정한다', () => {
  for (const changeTool of [
    (e) => e.setTool('marker'),
    (e) => assert.equal(key(e, 'KeyH').handled, true),
  ]) {
    const e = engine({ platform: 'windows', settings: { 'draw.smoothing': 'off' } });
    e.setShortcuts([{ id: 'd-marker', combo: 'H' }]);
    e.pointerDown({ x: 20, y: 40, t: 0, button: 0 });
    e.pointerMove({ x: 120, y: 80, t: 8 });

    changeTool(e);
    e.pointerUp({ x: 300, y: 240, t: 16, button: 0 });

    assert.equal(e.tool, 'marker');
    assert.equal(e.gesture, null);
    assert.equal(e.items.length, 1);
    const stroke = e.items[0];
    assert.equal(stroke.kind, 'stroke');
    assert.equal(stroke.tool, 'pen');
    assert.equal(stroke.points.at(-1)?.x, 120);
    assert.equal(e.undo(), true);
    assert.deepEqual(e.items, []);
  }
});

test('도구 키를 누른 채 긋기 시작해도 키 자동 반복이 획을 끊지 않는다', () => {
  const e = engine({ platform: 'windows', settings: { 'draw.smoothing': 'off' } });
  e.setShortcuts([{ id: 'd-marker', combo: 'H' }]);
  assert.equal(key(e, 'KeyH').handled, true);
  assert.equal(e.tool, 'marker');
  e.pointerDown({ x: 20, y: 40, t: 0, button: 0 });
  e.pointerMove({ x: 60, y: 50, t: 8 });

  assert.equal(key(e, 'KeyH', { repeat: true }).handled, true);
  assert.equal(e.gesture?.kind, 'draw', '반복 입력은 진행 중인 획을 확정하지 않는다');
  e.pointerMove({ x: 300, y: 90, t: 16 });
  e.pointerUp({ x: 300, y: 90, t: 24, button: 0 });

  assert.equal(e.items.length, 1);
  assert.equal(e.items[0].tool, 'marker');
  assert.equal(e.items[0].points.at(-1)?.x, 300);
});

test('수정 키가 붙은 도구 단축키로 바꿔도 확정되는 손획 모양은 마지막 포인터 때 그대로다', () => {
  for (const [mods, combo] of [[{ shiftKey: true }, 'Shift+H'], [{ ctrlKey: true }, 'Ctrl+H'], [{ altKey: true }, 'Alt+H']]) {
    const e = engine({ platform: 'windows', settings: { 'draw.smoothing': 'off' } });
    e.setShortcuts([{ id: 'd-marker', combo }]);
    e.pointerDown({ x: 20, y: 40, t: 0, button: 0 });
    e.pointerMove({ x: 60, y: 90, t: 8 });
    e.pointerMove({ x: 100, y: 40, t: 16 });
    e.pointerMove({ x: 140, y: 90, t: 24 });

    assert.equal(key(e, 'KeyH', mods).handled, true, combo);
    assert.equal(e.tool, 'marker', combo);
    assert.equal(e.items.length, 1, combo);
    const item = e.items[0];
    assert.equal(item.kind, 'stroke', `${combo}: 지그재그 손획이 직선·도형으로 바뀌지 않는다`);
    assert.ok(!item.dashed, `${combo}: 점선으로 바뀌지 않는다`);
    assert.ok(item.points.length >= 4, combo);
  }
});

test('보이지 않는 swallow 제스처가 남아 있어도 실행 취소 호출은 직전 획을 되돌린다', () => {
  const e = engine({ platform: 'windows' });
  drag(e, [[10, 10], [80, 40]]);
  assert.equal(e.items.length, 1);
  e.gesture = { kind: 'swallow' };
  assert.equal(e.undo(), true);
  assert.deepEqual(e.items, []);
});

test('획을 긋는 중 칠판 쪽을 바꾸면 떠나는 쪽에 획을 확정한다', () => {
  const e = engine({ docOptions: { mode: 'board' } });
  e.pointerDown({ x: 20, y: 40, t: 0, button: 0 });
  e.pointerMove({ x: 120, y: 80, t: 8 });

  assert.equal(key(e, 'PageDown').handled, true);
  assert.equal(e.doc.activePage, 1);
  assert.equal(e.doc.pages[0].items.length, 1);
  assert.deepEqual(e.items, []);

  e.pointerDown({ x: 20, y: 60, t: 20, button: 0 });
  e.pointerMove({ x: 110, y: 80, t: 28 });
  assert.equal(e.gotoPage(0), true);
  e.pointerUp({ x: 140, y: 90, t: 36, button: 0 });

  assert.equal(e.doc.activePage, 0);
  assert.equal(e.gesture, null);
  assert.deepEqual(e.doc.pages.map((page) => page.items.map((item) => item.kind)), [['stroke'], ['stroke']]);
});

test('A-01: pointer_stuck_recovery_and_right_click — swallow·고착 제스처에서 우클릭 복구·시작 버튼만 확정·펜 지우개', () => {
  // 1) swallow 제스처가 남아 있을 때 우클릭이 무시되지 않고 exit/pan 효과를 낸다
  const e = engine();
  e.gesture = { kind: 'swallow' };
  const fx1 = e.pointerDown({ x: 100, y: 100, t: 10, button: 2, buttons: 2 });
  assert.equal(e.gesture, null);
  assert.deepEqual(fx1, [{ type: 'exit', reason: 'rightClick' }]);

  // 2) 좌클릭이 이미 풀린 고착 draw 제스처(buttons: 2) 중 단독 우클릭 시 고착 제스처 정리 후 우클릭 처리
  e.pointerDown({ x: 50, y: 50, t: 20, button: 0, buttons: 1 });
  e.pointerMove({ x: 100, y: 80, t: 28, buttons: 1 });
  assert.equal(e.gesture?.kind, 'draw');
  const fx2 = e.pointerDown({ x: 100, y: 80, t: 36, button: 2, buttons: 2 });
  assert.equal(e.gesture, null);
  assert.deepEqual(fx2, [{ type: 'exit', reason: 'rightClick' }]);
  assert.equal(e.items.length, 1, '놓친 pointerup의 획은 지우지 않고 마지막 점에서 확정');

  // 3) 좌클릭 드래그 중 우클릭 다운(buttons: 3)과 우클릭 업(button: 2)은 진행 중인 획을 끊지 않음
  e.pointerDown({ x: 20, y: 20, t: 40, button: 0, buttons: 1 });
  e.pointerMove({ x: 80, y: 20, t: 48, buttons: 1 });
  assert.deepEqual(e.pointerDown({ x: 80, y: 20, t: 52, button: 2, buttons: 3 }), []);
  assert.equal(e.gesture?.kind, 'draw');
  e.pointerUp({ x: 80, y: 20, t: 56, button: 2, buttons: 1 });
  assert.equal(e.gesture?.kind, 'draw', '우클릭 업은 좌클릭 획을 확정하지 않음');
  e.pointerUp({ x: 120, y: 20, t: 64, button: 0, buttons: 0 });
  assert.equal(e.gesture, null);
  assert.equal(e.items.length, 2);

  // 4) 스타일러스 펜 지우개(button: 5 및 pointerType='pen', buttons & 32)는 임시 지우개로 동작하고 원래 도구를 유지한다
  e.setTool('pen');
  const fxErase1 = e.pointerDown({ x: 70, y: 20, t: 70, button: 5, buttons: 32, pointerType: 'pen' });
  assert.equal(e.gesture?.kind, 'erase');
  assert.equal(e.tool, 'pen', '임시 지우개 중에도 선택 도구는 pen 유지');
  e.pointerUp({ x: 70, y: 20, t: 78, button: 5, buttons: 0, pointerType: 'pen' });
  assert.deepEqual(fxErase1, []);
  assert.equal(e.items.length, 1, 'button 5 임시 지우개로 3)의 획만 삭제');
  assert.equal(e.tool, 'pen');

  drag(e, [
    [10, 50],
    [50, 50],
    [100, 50],
  ]);
  assert.equal(e.items.length, 2, '2)에서 확정한 획 + 새 획');
  e.pointerDown({ x: 15, y: 50, t: 100, button: 0, buttons: 32, pointerType: 'pen' });
  assert.equal(e.gesture?.kind, 'erase');
  e.pointerMove({ x: 80, y: 50, t: 104, buttons: 32, pointerType: 'pen' });
  e.pointerUp({ x: 80, y: 50, t: 108, button: 0, buttons: 0, pointerType: 'pen' });
  assert.equal(e.items.length, 0, 'pen buttons&32 임시 지우개로 획 삭제');
  assert.equal(e.tool, 'pen');
});


test('놓친_pointerup_뒤_새_좌클릭_우클릭은_그린_획을_마지막_점에서_확정한다', () => {
  for (const button of [0, 2]) {
    const e = engine();
    let t = 0;
    e.pointerDown({ x: 100, y: 100, t, button: 0, buttons: 1 });
    for (const [x, y] of [[140, 110], [180, 120], [220, 130]]) e.pointerMove({ x, y, t: (t += 8), buttons: 1 });
    // pointerup을 놓친 채 멀리서 새로 누름(버튼은 이미 떼진 상태)
    e.pointerDown({ x: 900, y: 700, t: (t += 200), button, buttons: button === 2 ? 2 : 1 });
    if (button === 0) e.pointerUp({ x: 900, y: 700, t: (t += 8), button: 0 });
    const strokes = e.items.filter((it) => it.kind === 'stroke');
    assert.ok(strokes.length >= 1, `버튼 ${button}: 그린 획이 남는다`);
    const first = strokes[0];
    const xs = (first.points ?? []).map((p) => (Array.isArray(p) ? p[0] : p.x));
    assert.ok(xs.length > 0 && Math.max(...xs) < 400, `버튼 ${button}: 새로 누른 지점(900)까지 선을 잇지 않는다`);
  }
});

test('pointerUp_appendLast_false는_떼는_지점을_획에_더하지_않는다', () => {
  const e = engine();
  let t = 0;
  e.pointerDown({ x: 100, y: 100, t, button: 0, buttons: 1 });
  for (const [x, y] of [[140, 110], [180, 120], [220, 130]]) e.pointerMove({ x, y, t: (t += 8), buttons: 1 });
  e.pointerUp({ x: 900, y: 700, t: (t += 8), button: 0 }, { appendLast: false });
  assert.equal(e.gesture, null);
  const strokes = e.items.filter((it) => it.kind === 'stroke');
  assert.equal(strokes.length, 1);
  const xs = (strokes[0].points ?? []).map((p) => (Array.isArray(p) ? p[0] : p.x));
  assert.ok(xs.length > 0 && Math.max(...xs) < 400, '떼는 지점(900)까지 선을 잇지 않는다');
});

test('회귀: 고른 것에 모자이크가 섞이면 0-복사 이동을 끄고 원래 겹침 순서대로 미리보기한다', () => {
  const e = engine();
  // 모자이크(아래) → 그 위를 지나는 획(위)
  e.push({ type: 'add', page: e.doc.activePage, item: withBBox({ id: e.nextId(), kind: 'mosaic', x: 80, y: 80, w: 220, h: 120, blockSize: 10 }) });
  drag(e, line(100, 100, 260, 140, 8));
  const [mosaicIt, strokeIt] = e.items;
  assert.equal(mosaicIt.kind, 'mosaic');
  assert.equal(strokeIt.kind, 'stroke');

  key(e, 'KeyS');
  e.selection = [mosaicIt.id, strokeIt.id];
  e.pointerDown({ x: 150, y: 110, t: 0, button: 0 });
  e.pointerMove({ x: 210, y: 165, t: 16 });
  assert.equal(e.gesture?.kind, 'move');

  const pv = /** @type {any} */ (e.getPreview({ zeroCopyMove: true }));
  assert.equal(pv.movedItems.length, 0, '모자이크가 섞이면 0-복사 항목으로 나누지 않는다');
  assert.equal(pv.moveOffset, null);
  assert.deepEqual(
    pv.items.map((/** @type {any} */ it) => it.kind),
    ['mosaic', 'stroke'],
    '문서 순서(모자이크 아래, 획 위) 그대로',
  );
  assert.equal(pv.items[0].x, mosaicIt.x + 60);
  assert.equal(pv.items[0].y, mosaicIt.y + 55);
  e.pointerUp({ x: 210, y: 165, t: 32, button: 0 });

  // 모자이크가 없는 선택은 계속 0-복사
  e.selection = [strokeIt.id];
  e.pointerDown({ x: 210, y: 165, t: 40, button: 0 });
  e.pointerMove({ x: 230, y: 175, t: 56 });
  const pv2 = /** @type {any} */ (e.getPreview({ zeroCopyMove: true }));
  assert.equal(pv2.movedItems.length, 1);
  assert.equal(pv2.items.length, 0);
  e.pointerUp({ x: 230, y: 175, t: 64, button: 0 });
});

test('A-06·A-07: zeroCopyMove 미리보기·selectionBox 0-복사 및 pointerMoveBatch 배치 말단 1회 hover', () => {
  const e = engine();
  drag(e, line(100, 100, 260, 140, 8));
  const origStroke = /** @type {any} */ (e.items[0]);
  const origPtsRef = origStroke.points;
  const origPt0Ref = origPtsRef[0];

  key(e, 'KeyS');
  e.pointerDown({ x: 150, y: 110, t: 0, button: 0 });
  e.pointerMove({ x: 210, y: 165, t: 16 });

  const pv = /** @type {any} */ (e.getPreview({ zeroCopyMove: true }));
  assert.equal(pv.items.length, 0, '일반 items에는 복제된 stroke가 없어야 한다');
  assert.equal(pv.movedItems?.length, 1);
  assert.equal(pv.movedItems[0], origStroke, '원본 항목 참조 그대로');
  assert.equal(pv.movedItems[0].points, origPtsRef, '점 배열 복제 0');
  assert.equal(pv.movedItems[0].points[0], origPt0Ref, '점 객체 복제 0');
  assert.deepEqual(pv.moveOffset, { dx: 60, dy: 55 });

  const box = e.selectionBox();
  assert.ok(box && Math.abs(box.x - (origStroke.bbox.x + 60)) < 1e-6);
  assert.ok(box && Math.abs(box.y - (origStroke.bbox.y + 55)) < 1e-6);
  e.pointerUp({ x: 210, y: 165, t: 32, button: 0 });

  // 배치 말단 1회 hover: 중간 샘플이 텍스트 위를 스쳐도 마지막 샘플이 빈 곳이면 hoveredTextId는 null이고 active rev 증가 0
  e.setTool('text');
  e.pointerDown({ x: 500, y: 400, t: 40, button: 0 });
  e.commitText('HoverTarget');
  e.setTool('text');
  e.selection = [];
  e.clearHover();
  const revBefore = e.revs.active;
  let notifyCount = 0;
  const off = e.subscribe(() => {
    notifyCount++;
  });
  e.pointerMoveBatch([
    { x: 520, y: 410, t: 50 },
    { x: 525, y: 412, t: 52 },
    { x: 900, y: 650, t: 54 },
  ]);
  off();
  assert.equal(e.hoveredTextId, null);
  assert.equal(e.revs.active, revBefore);
  assert.equal(notifyCount, 0);
});

test('A-03: pendingAppends 큐가 스냅 직선(add+correct)을 1회 굽기로 병합하고 previewDrawItem에 bbox/gestureSeq를 포함한다', () => {
  const e = engine({ settings: { 'draw.straighten': true } });
  const rev0 = e.revs.doc;
  e.setShapeTool('line');
  e.pointerDown({ x: 100, y: 100, t: 0, button: 0 });
  e.pointerMove({ x: 300, y: 103, t: 16 });
  const pv = /** @type {any} */ (e.previewDrawItem());
  assert.ok(pv?.bbox && Number.isFinite(pv.bbox.x));

  e.pointerUp({ x: 300, y: 103, t: 32, button: 0 });
  assert.equal(e.undoStack.length, 2, 'Undo 스택은 add+correct 2명령 유지');
  assert.equal(typeof /** @type {any} */ (e).getPendingAppendsSince, 'function');
  const pending = /** @type {any} */ (e).getPendingAppendsSince(rev0);
  assert.ok(Array.isArray(pending) && pending.length === 1, '스냅 직선은 최종 1개 항목만 굽기');
  assert.equal(pending[0].id, e.items[0].id);
  assert.equal(pending[0].y2, 100);

  // 진행 중 자유 펜 previewDrawItem은 bbox와 gestureSeq를 포함한다
  e.setShapeTool(null);
  e.pointerDown({ x: 50, y: 50, t: 40, button: 0 });
  e.pointerMove({ x: 120, y: 70, t: 48 });
  const drawPv = /** @type {any} */ (e.previewDrawItem());
  assert.ok(drawPv?.bbox && drawPv.bbox.w > 0);
  assert.equal(typeof drawPv.gestureSeq, 'number');
});

test('A-10: cloneInkDocument는 JSON 왕복 없이 깊은 복사하고 startDraw/addDrawSample은 rawLen을 증분 누적한다', () => {
  const e = engine();
  e.setTool('pen');
  e.pointerDown({ x: 50, y: 50, t: 0, button: 0 });
  for (let i = 1; i <= 50; i++) {
    e.pointerMove({ x: 50 + i * 2, y: 50, t: i * 8 });
  }
  const g = /** @type {any} */ (e.gesture);
  assert.equal(typeof g.rawLen, 'number');
  assert.ok(Math.abs(g.rawLen - 100) < 1e-6, `증분 rawLen=${g.rawLen}`);

  // 0.5초 정지로 hold 도형 인식 작동 확인 (hold.t = 400ms 이므로 1000ms에서 HOLD_MS 경과)
  assert.equal(e.checkHold(1000), true);
  e.pointerUp({ x: 150, y: 50, t: 1020, button: 0 });

  const exported = e.exportDocument();
  assert.notEqual(exported, e.doc);
  assert.notEqual(exported.view, e.view);
  assert.notEqual(exported.pages, e.doc.pages);
  assert.notEqual(exported.pages[0], e.doc.pages[0]);
  assert.notEqual(exported.pages[0].items[0], e.doc.pages[0].items[0]);
  // exported 수정이 내부 doc에 영향을 주지 않는다
  exported.pages[0].items[0].color = 'B';
  assert.notEqual(e.doc.pages[0].items[0].color, 'B');
});

test('Z-06: 실행 취소 기록이 바이트 예산을 초과하면 오래된 명령부터 버리고 최신 1건은 유지한다', () => {
  const e = /** @type {any} */ (engine({ maxUndoBytes: 4096 }));
  assert.equal(typeof e.undoBytes, 'number');

  // 지그재그 80점 스트로크(단순화 뒤에도 많은 점 유지) 여러 번 추가
  for (let s = 0; s < 5; s++) {
    const baseY = 100 + s * 80;
    e.pointerDown({ x: 20, y: baseY, t: s * 1000, button: 0 });
    for (let i = 1; i <= 80; i++) {
      e.pointerMove({ x: 20 + i * 6, y: baseY + ((i % 2 === 0) ? 20 : -20), t: s * 1000 + i * 4 });
    }
    e.pointerUp({ x: 506, y: baseY, t: s * 1000 + 350, button: 0 });
  }

  assert.ok(e.undoStack.length >= 1 && e.undoStack.length < 5, `예산 초과 명령 퇴출: len=${e.undoStack.length}`);
  assert.ok(e.undoBytes <= 4096, `undoBytes=${e.undoBytes} <= 4096`);

  const beforeUndoBytes = e.undoBytes;
  assert.equal(e.undo(), true);
  assert.ok(e.undoBytes < beforeUndoBytes);
  assert.equal(e.redo(), true);
  assert.equal(e.undoBytes, beforeUndoBytes);

  // loadDocument로 초기화 시 undoBytes도 0으로 리셋
  e.loadDocument(e.doc);
  assert.equal(e.undoBytes, 0);
  assert.equal(e.undoStack.length, 0);
});

test('exportResumeState와 hydrateResumeState는 확대·도구·색·굵기·실행취소 스택을 안내 없이 복원하고 늦은 초기 설정 덮어쓰기를 막는다', () => {
  const e1 = engine({ settings: { 'draw.color': 'R', 'draw.width': 4 } });
  e1.setTool('marker');
  e1.setColor('B');
  e1.setWidth(14);
  e1.setView({ s: 2.2, tx: -120, ty: -80 });
  drag(e1, line(40, 40, 140, 40, 14));
  drag(e1, line(40, 80, 140, 80, 14));
  assert.equal(e1.undo(), true);
  assert.equal(e1.items.length, 1);
  assert.equal(e1.canUndo, true);
  assert.equal(e1.canRedo, true);

  const resume = e1.exportResumeState();
  // 원본 엔진 이후 변경해도 스냅숏은 격리됨
  e1.undo();
  assert.equal(e1.items.length, 0);

  const e2 = engine();
  assert.equal(e2.hydrateResumeState(resume), true);
  assert.deepEqual(e2.takeEffects(), [], '복귀 재개는 안내 문구를 띄우지 않는다');
  assert.equal(e2.items.length, 1);
  assert.equal(e2.view.s, 2.2);
  assert.equal(e2.view.tx, -120);
  assert.equal(e2.tool, 'marker');
  assert.equal(e2.color, 'B');
  assert.equal(e2.widthPx, 14);
  assert.equal(e2.canUndo, true);
  assert.equal(e2.canRedo, true);

  // 늦은 getState({ initial: true })가 와도 복원된 색·굵기를 덮어쓰지 않는다
  e2.setSettings({ 'draw.color': 'R', 'draw.width': 4 }, { initial: true });
  assert.equal(e2.color, 'B');
  assert.equal(e2.widthPx, 14);

  // 복원된 redo/undo 스택이 정상 동작
  assert.equal(e2.redo(), true);
  assert.equal(e2.items.length, 2);
  assert.equal(e2.undo(), true);
  assert.equal(e2.items.length, 1);
});

test('ElementItem 배치(4x 줌)·8방향 리사이즈(모서리 비율고정/Shift자유·변 자유신축)·scaleItem·번호스탬프를 처리한다', async () => {
  const mod = await import('./inkEngine.js');
  const e = engine();
  e.setView({ s: 4, tx: 0, ty: 0 });
  const item = e.placeElement({
    elementId: 'fluent-emoji-3d:1f680',
    assetKind: 'webp',
    defaultSizePx: 80,
    aspectRatio: 2,
    recolorable: false,
  }, { x: 400, y: 400 });

  assert.equal(item.kind, 'element');
  // 4x 확대 중이면 문서상 크기 = 80 / 4 = 20, h = 10 (center 100,100)
  assert.ok(Math.abs(item.w - 20) < 1e-6);
  assert.ok(Math.abs(item.h - 10) < 1e-6);
  assert.equal(e.tool, 'select');
  assert.deepEqual(e.selection, [item.id]);

  // 1x 뷰에서 새로 배치해 8방향 신축 테스트
  const e2 = engine();
  const el = e2.placeElement({
    elementId: 'parametric:badge-num',
    assetKind: 'parametric',
    defaultSizePx: 100,
    aspectRatio: 1,
    recolorable: true,
    params: { tpl: 'badge-num', text: '1' },
  }, { x: 250, y: 250 });
  // (200, 200) ~ (300, 300)
  assert.equal(el.x, 200);
  assert.equal(el.y, 200);

  // 모서리 se 드래그 (shift=false): 대각은 aspectRatio(1) 고정
  drag(e2, [[300, 300], [400, 340]]);
  let updated = /** @type {any} */ (e2.items[0]);
  assert.equal(updated.w, updated.h, '모서리 기본 드래그는 원본 비율 유지');

  // 변 e(오른쪽 변 중앙) 드래그: 비율 깨며 가로만 늘리기
  const midY = updated.y + updated.h / 2;
  e2.pointerMove({ x: updated.x + updated.w, y: midY, t: 100 });
  assert.equal(e2.hoverCursor(), 'ew-resize');
  drag(e2, [[updated.x + updated.w, midY], [updated.x + updated.w + 80, midY]], { t0: 110 });
  updated = /** @type {any} */ (e2.items[0]);
  assert.ok(updated.w > updated.h + 50, '변 드래그는 가로·세로 비율 깨며 신축');

  // scaleItem: blockSize: NaN 추가 금지
  const scaled = /** @type {any} */ (mod.scaleItem(updated, 2));
  assert.equal('blockSize' in scaled, false);
  assert.equal(scaled.w, updated.w * 2);

  // 드래그 중 Shift 누르면 모서리 자유 비율
  const boxBeforeShift = { x: updated.x, y: updated.y, w: updated.w, h: updated.h };
  e2.pointerDown({ x: boxBeforeShift.x + boxBeforeShift.w, y: boxBeforeShift.y + boxBeforeShift.h, t: 200, button: 0, shiftKey: false });
  e2.keyDown({ code: 'ShiftLeft', shiftKey: true, t: 204 });
  e2.pointerMove({ x: boxBeforeShift.x + 250, y: boxBeforeShift.y + 120, t: 208, shiftKey: true });
  e2.pointerUp({ x: boxBeforeShift.x + 250, y: boxBeforeShift.y + 120, t: 212, button: 0, shiftKey: true });
  e2.keyUp({ code: 'ShiftLeft', shiftKey: false, t: 216 });
  updated = /** @type {any} */ (e2.items[0]);
  assert.ok(Math.abs(updated.w - 250) < 1e-6 && Math.abs(updated.h - 120) < 1e-6, '드래그 중 Shift 시 모서리 자유 비율');

  // 자동 증가 번호 스탬프 + d-number/d-check 키 토글 + Esc 해제
  e2.resetStampCounter(5);
  const st1 = e2.stampNextNumber({ x: 500, y: 500 });
  const st2 = e2.stampNextNumber({ x: 600, y: 500 });
  assert.equal(st1.params.text, '5');
  assert.equal(st2.params.text, '6');
  assert.equal(e2.stampMode, 'number');
  e2.setTool('pen');
  assert.equal(e2.stampMode, 'none');
  const kr = e2.keyDown({ code: 'F7', t: 300 });
  assert.equal(kr.handled, true);
  assert.equal(e2.stampMode, 'number');
  const krOff = e2.keyDown({ code: 'F7', t: 310 });
  assert.equal(krOff.handled, true);
  assert.equal(e2.stampMode, 'none');
  // 체크 스탬프 켜고 Esc 1회로 해제
  e2.keyDown({ code: 'F6', t: 320 });
  assert.equal(e2.stampMode, 'check');
  e2.escape();
  assert.equal(e2.stampMode, 'none');

  // updateElementProps Undo/Redo 및 CC-BY attribution 보존·집계 검증
  const e3 = engine();
  const ccItem = e3.placeElement({
    elementId: 'lets-icons:star-duotone',
    assetKind: 'svg',
    defaultSizePx: 96,
    aspectRatio: 1,
    recolorable: true,
    requiresUserAttribution: true,
    attribution: {
      spdx: 'CC-BY-4.0',
      author: 'Leonid Tsvetkov',
      sourceUrl: 'https://example.com/lets-icons',
      requiresUserAttribution: true,
      modifiedNote: 'svg',
    },
    params: { tpl: 'badge-num', text: '1', style: 'filled' },
  }, { x: 120, y: 120 });
  assert.equal(ccItem.requiresAttribution, true);
  assert.equal(ccItem.attribution?.author, 'Leonid Tsvetkov');

  const agg = collectDocumentAttributions(e3.items);
  assert.equal(agg.count, 1);
  assert.ok(agg.summary.includes('Leonid Tsvetkov'));
  assert.ok(agg.summary.includes('CC-BY-4.0'));

  assert.equal(e3.updateElementProps(ccItem.id, { color: 'B', opacity: 0.5 }), true);
  assert.equal(/** @type {any} */ (e3.items[0]).color, 'B');
  assert.equal(/** @type {any} */ (e3.items[0]).opacity, 0.5);
  assert.equal(e3.undo(), true);
  assert.equal(/** @type {any} */ (e3.items[0]).color, 'R');
  assert.equal(/** @type {any} */ (e3.items[0]).opacity, 1);
  assert.equal(e3.redo(), true);
  assert.equal(/** @type {any} */ (e3.items[0]).color, 'B');
  assert.equal(/** @type {any} */ (e3.items[0]).opacity, 0.5);

  assert.equal(e3.updateElementProps(ccItem.id, { opacity: 0 }), true);
  assert.equal(/** @type {any} */ (e3.items[0]).opacity, 0.1, 'opacity=0은 1이 아니라 최솟값 0.1로 보정');

  // 변 드래그 후 대각 모서리 드래그 시 변경된 종횡비(2:1) 유지 검증
  const e4 = engine();
  const rEl = e4.placeElement({
    elementId: 'parametric:badge-num',
    assetKind: 'parametric',
    defaultSizePx: 100,
    aspectRatio: 1,
    recolorable: true,
    params: { tpl: 'badge-num', text: '1' },
  }, { x: 250, y: 250 });
  const rMidY = rEl.y + rEl.h / 2;
  drag(e4, [[rEl.x + rEl.w, rMidY], [rEl.x + rEl.w + 100, rMidY]], { t0: 400 });
  const afterEdge = /** @type {any} */ (e4.items[0]);
  assert.ok(Math.abs(afterEdge.w - 200) < 1e-6 && Math.abs(afterEdge.h - 100) < 1e-6);
  drag(e4, [[afterEdge.x + afterEdge.w, afterEdge.y + afterEdge.h], [afterEdge.x + 300, afterEdge.y + 120]], { t0: 420 });
  const afterCorner = /** @type {any} */ (e4.items[0]);
  assert.ok(Math.abs(afterCorner.w / afterCorner.h - 2) < 1e-6, '변 신축 후 대각 드래그는 현재 2:1 비율 유지');
});

test('생성 후 platform이 macos로 갱신되어도 맥 줄 단위 휠 입력의 목표 배율이 1.1이 된다', () => {
  const e = new InkEngine({ viewport: { w: 1280, h: 720 } });
  assert.equal(e.platform, 'windows');
  e.platform = 'macos';
  e.wheel({ x: 640, y: 360, deltaY: -4.000244140625, deltaMode: 0, t: 100 });
  assert.equal(e.zoomTarget, 1.1);

  const eOut = new InkEngine({ viewport: { w: 1280, h: 720 }, view: { s: 2, tx: -320, ty: -180 } });
  eOut.platform = 'macos';
  eOut.wheel({ x: 640, y: 360, deltaY: 4.000244140625, deltaMode: 0, t: 100 });
  assert.equal(eOut.zoomTarget, 1.9);
});

test('동일한 단축키 구성을 다시 setShortcuts로 넘기면 불필요한 notify를 발생시키지 않는다', () => {
  const e = new InkEngine({ viewport: { w: 1280, h: 720 }, platform: 'windows' });
  const shortcuts = [
    { id: 'd-pen', combo: 'P' },
    { id: 'd-eraser', combo: 'E' },
    { id: 'd-undo', combo: 'Ctrl+Z' },
  ];
  e.setShortcuts(shortcuts);

  let notifications = 0;
  const off = e.subscribe(() => {
    notifications += 1;
  });
  e.setShortcuts(shortcuts.map((s) => ({ ...s })));
  assert.equal(notifications, 0, '매핑이 같으면 notify 생략');

  e.setShortcuts([
    { id: 'd-pen', combo: 'B' },
    { id: 'd-eraser', combo: 'E' },
    { id: 'd-undo', combo: 'Ctrl+Z' },
  ]);
  assert.equal(notifications, 1, '매핑이 달라지면 notify 1회');
  off();
});

