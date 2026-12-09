import test from 'node:test';
import assert from 'node:assert/strict';
import {
  ANNOT_TOOL_IDS,
  MOSAIC_BLOCK_DEFAULT,
  annotDocOptions,
  annotEngineSettings,
  annotKeyRoute,
  annotTarget,
  anchorToCss,
  buildCaptureKeymap,
  clampMosaicBlock,
  collectTextFonts,
  cssToDoc,
  ensureAnnotationFontsLoaded,
  exportAnnotation,
  exportAnnotationAsync,
  exportTransform,
  layerView,
  matchCaptureAnnotKey,
  mosaicItem,
  mosaicSourcePlan,
  mosaicToPhys,
  normalizeAnnotTool,
  renderAnnotationLayer,
  shouldBlockCapturePointer,
  syncAnnotToolFromView,
  createAnnotSizeWheel,
  ANNOT_WHEEL_STEP,
  computeContentBakedRect,
  computeLiveClipInset,
} from './captureAnnotate.js';
import { createInkEngine, itemCount } from '../ink/inkEngine.js';
import { buildDrawKeymap } from '../ink/drawKeys.js';
import { withBBox } from '../ink/hitTest.js';

const MON150 = { id: 1, bounds: { x: 1920, y: 0, w: 2880, h: 1800 }, scale: 1.5 };
const MON100 = { id: 0, bounds: { x: 0, y: 0, w: 1920, h: 1080 }, scale: 1 };

/** 호출을 기록하는 가짜 2D 컨텍스트(필요한 것만). */
function recorder() {
  /** @type {any[]} */
  const log = [];
  /** @type {Record<string, any>} */
  const t = { measureText: (/** @type {string} */ s) => ({ width: s.length * 10 }) };
  for (const m of ['setTransform', 'clearRect', 'strokeRect', 'beginPath', 'closePath', 'moveTo', 'lineTo', 'quadraticCurveTo', 'ellipse', 'setLineDash', 'drawImage', 'save', 'restore', 'stroke', 'fill', 'fillRect', 'fillText', 'strokeText']) {
    t[m] = (/** @type {any[]} */ ...a) => log.push([m, ...a, { alpha: t.globalAlpha, op: t.globalCompositeOperation }]);
  }
  t.getImageData = (/** @type {number} */ x, /** @type {number} */ y, /** @type {number} */ w, /** @type {number} */ h) => ({ data: new Uint8ClampedArray(w * h * 4) });
  return { ctx: /** @type {any} */ (t), log, names: () => log.map((e) => e[0]) };
}

test('도구 → 엔진: 직선·사각형·타원·화살표는 shapeTool로, 모자이크는 이 층이', () => {
  assert.deepEqual(annotTarget('line'), { engineTool: 'pen', shape: 'line', mosaic: false });
  assert.deepEqual(annotTarget('rect'), { engineTool: 'pen', shape: 'rect', mosaic: false });
  assert.deepEqual(annotTarget('ellipse'), { engineTool: 'pen', shape: 'ellipse', mosaic: false });
  assert.deepEqual(annotTarget('arrow'), { engineTool: 'pen', shape: 'arrow', mosaic: false });
  assert.deepEqual(annotTarget('marker'), { engineTool: 'marker', shape: null, mosaic: false });
  assert.deepEqual(annotTarget('mosaic'), { engineTool: null, shape: null, mosaic: true });
  assert.deepEqual(annotTarget(null), { engineTool: null, shape: null, mosaic: false });
});

test('도형 도구는 shapeTool로 엔진에서 정말 그 도형이 되고 수정 키 드래그도 동일하게 동작한다', () => {
  for (const [tool, shape] of [['line', 'line'], ['rect', 'rect'], ['arrow', 'arrow'], ['ellipse', 'ellipse']]) {
    const e = createInkEngine({ docOptions: annotDocOptions(1, { x: 300, y: 200, w: 400, h: 300 }, MON100), settings: annotEngineSettings({}) });
    e.setShapeTool(/** @type {any} */ (shape));
    e.pointerDown({ x: 10, y: 10, t: 0, button: 0 });
    e.pointerMove({ x: 80, y: 50, t: 16 });
    e.pointerMove({ x: 160, y: 90, t: 32 });
    e.pointerUp({ x: 160, y: 90, t: 48, button: 0 });
    assert.equal(e.items.length, 1, tool);
    const it = /** @type {any} */ (e.items[0]);
    assert.equal(it.kind, 'shape', tool);
    assert.equal(it.shape, shape, tool);
  }
  // 자유 펜 상태에서도 Tab+드래그 타원, Shift+드래그 직선, Ctrl+드래그 사각형, Ctrl+Shift+드래그 화살표 동일
  const e2 = createInkEngine({ docOptions: annotDocOptions(2, { x: 0, y: 0, w: 400, h: 300 }, MON100), settings: annotEngineSettings({}) });
  e2.setTool('pen');
  e2.updateModsFromKey({ code: 'Tab' }, true);
  e2.pointerDown({ x: 20, y: 20, t: 0, button: 0 });
  e2.pointerMove({ x: 140, y: 100, t: 16 });
  e2.pointerUp({ x: 140, y: 100, t: 32, button: 0 });
  e2.updateModsFromKey({ code: 'Tab' }, false);
  assert.equal(/** @type {any} */ (e2.items[0]).shape, 'ellipse');
});

test('0.5초 멈춤 제안은 끈다(Enter = 캡처 복사와 겹침)', () => {
  assert.equal(annotEngineSettings({ 'draw.shapeOnHold': true, 'draw.color': 'B' })['draw.shapeOnHold'], false);
  const e = createInkEngine({ settings: annotEngineSettings({ 'draw.color': 'B', 'draw.width': 8 }) });
  assert.equal(e.config.shapeOnHold, false);
  assert.equal(e.color, 'B', '색·굵기는 판서와 같은 값');
  assert.equal(e.widthPx, 8);
});

test('문서 좌표: 범위 왼쪽 위 = 원점, 논리 px, 확대 없음', () => {
  const rect = { x: 2220, y: 300, w: 600, h: 450 };
  const o = annotDocOptions(7, rect, MON150);
  assert.deepEqual(o.docSize, { w: 400, h: 300 });
  assert.deepEqual(o.physSize, { w: 600, h: 450 });
  assert.equal(o.mode, 'capture');
  const anchor = { x: rect.x, y: rect.y };
  const a = anchorToCss(anchor, MON150);
  assert.deepEqual(a, { x: 200, y: 200 });
  assert.deepEqual(cssToDoc(250, 210, a), { x: 50, y: 10 });
  // 범위를 오른쪽 아래로 30 CSS px 옮겨도 주석은 같은 화면 자리(보기 원점이 그만큼 왼쪽 위로)
  assert.deepEqual(layerView(a, { x: 200, y: 200 }), { s: 1, tx: 0, ty: 0 });
  assert.deepEqual(layerView(a, { x: 230, y: 230 }), { s: 1, tx: -30, ty: -30 });
});

test('모자이크 항목·칸 크기(4~48)·물리 px 바꾸기', () => {
  assert.equal(mosaicItem({ x: 5, y: 5 }, { x: 6, y: 40 }, 10, 'm'), null, '너무 좁으면 없음');
  const m = /** @type {any} */ (mosaicItem({ x: 40, y: 30 }, { x: 10, y: 10 }, 10, 'm1'));
  assert.deepEqual([m.x, m.y, m.w, m.h, m.blockSize, m.kind], [10, 10, 30, 20, 10, 'mosaic']);
  assert.ok(m.bbox, '판정 상자(지우개)');
  assert.equal(clampMosaicBlock(2), 4);
  assert.equal(clampMosaicBlock(60), 48);
  assert.equal(clampMosaicBlock(NaN), MOSAIC_BLOCK_DEFAULT);
  // 150%: 논리 10 px 칸 = 물리 15 px, 결과 그림 기준(범위가 anchor보다 오른쪽 아래로 옮겨졌어도)
  const anchor = { x: 2220, y: 300 };
  assert.deepEqual(mosaicToPhys(m, anchor, { x: 2220, y: 300, w: 600, h: 450 }, 1.5), { x: 15, y: 15, w: 45, h: 30, block: 15 });
  assert.deepEqual(mosaicToPhys(m, anchor, { x: 2250, y: 330, w: 600, h: 450 }, 1.5), { x: -15, y: -15, w: 45, h: 30, block: 15 });
  assert.deepEqual(exportTransform(anchor, { x: 2250, y: 330, w: 1, h: 1 }, 1.5), [1.5, 0, 0, 1.5, -30, -30]);
});

test('주석 크기 휠: 마우스 휠 칸은 사건마다 한 단계, 트랙패드는 예전처럼 40 px을 모아 한 단계, 방향이 바뀌면 처음부터', () => {
  assert.equal(ANNOT_WHEEL_STEP, 40, '트랙패드 감도는 예전 그대로');
  const mac = createAnnotSizeWheel({ platform: 'macos' });
  assert.equal(mac.push({ deltaY: -4.000244140625, timeStamp: 1000 }), 1, '맥 마우스 휠 천천히 한 칸(4.000244 px) = 한 단계(예전 40 px 누적은 열 칸)');
  assert.equal(mac.push({ deltaY: 4.000244140625, timeStamp: 2000 }), -1, '아래로 = 줄이기');
  assert.equal(mac.push({ deltaY: -4.000244140625 * 30, timeStamp: 3000 }), 1, '빠른 칸도 사건 하나에 한 단계');
  // 트랙패드: 40 px 누적(예전과 같음)
  assert.equal(mac.push({ deltaY: -30, timeStamp: 5000 }), 0);
  assert.equal(mac.push({ deltaY: -10, timeStamp: 5016 }), 1, '30 + 10 = 40 px = 한 단계, 위로 = 키우기');
  assert.equal(mac.push({ deltaY: -30, timeStamp: 6000 }), 0);
  assert.equal(mac.push({ deltaY: 40, timeStamp: 6016 }), -1, '반대 방향 40 px = 한 단계 아래(모은 것은 버림)');
  // Windows: 휠 한 칸(100 px)·줄 단위 = 한 단계, 정밀 터치패드는 40 px 누적
  const win = createAnnotSizeWheel({ platform: 'windows' });
  assert.equal(win.push({ deltaY: -100, timeStamp: 100 }), 1);
  assert.equal(win.push({ deltaY: 3, deltaMode: 1, timeStamp: 500 }), -1);
  assert.equal(win.push({ deltaY: -25, timeStamp: 900 }), 0);
  assert.equal(win.push({ deltaY: -15, timeStamp: 910 }), 1, '25 + 15 = 40 px');
  assert.equal(win.push(null), 0);
  // 같은 변환기: 트랙패드 쓸기 뒤 관성 꼬리는 크기를 더 바꾸지 않는다
  const tp = createAnnotSizeWheel({ platform: 'macos' });
  const swipe = [10, 30, 50, 40, 30, 20, 15, 12, 10, 8, 6, 4, 2].map((v, i) => tp.push({ deltaY: -v, deltaMode: 0, timeStamp: 8000 + i * 16 }));
  const n = swipe.filter((d) => d !== 0).length;
  assert.ok(n >= 1 && n <= 2, `쓸기 한 번 단계 수 ${n}`);
});

test('주석 층: 물리 px 변환으로 그리고 모자이크는 자리를 비운 뒤 목록으로', () => {
  const stroke = withBBox({ id: 'it-1', kind: 'stroke', tool: 'pen', color: 'R', width: 4, opacity: 1, dashed: false, points: [{ x: 1, y: 1, p: 0.5, t: 0 }, { x: 20, y: 5, p: 0.5, t: 8 }] });
  const mosaic = withBBox({ id: 'it-2', kind: 'mosaic', x: 0, y: 0, w: 10, h: 10, blockSize: 10 });
  const marker = withBBox({ ...stroke, id: 'it-3', tool: 'marker', opacity: 0.38 });
  const r = recorder();
  const out = renderAnnotationLayer(r.ctx, /** @type {any} */ ([stroke, mosaic, marker]), { anchor: { x: 100, y: 50 }, rect: { x: 100, y: 50, w: 60, h: 30 }, scale: 2 });
  assert.equal(out.painted, 2);
  assert.deepEqual(out.mosaics, [{ x: 0, y: 0, w: 20, h: 20, block: 20 }]);
  const tf = r.log.filter((e) => e[0] === 'setTransform');
  assert.deepEqual(tf[1].slice(1, 7), [2, 0, 0, 2, 0, 0], '문서 → 물리 px');
  const clears = r.log.filter((e) => e[0] === 'clearRect').map((e) => e.slice(1, 5));
  assert.deepEqual(clears, [[0, 0, 60, 30], [0, 0, 10, 10]], '처음 전체 비움 + 모자이크 자리');
  // 순서: 펜 → 모자이크 자리 비움 → 형광펜(모자이크 위 획은 남는다)
  const order = r.names().filter((n) => n === 'stroke' || n === 'clearRect');
  assert.deepEqual(order, ['clearRect', 'stroke', 'clearRect', 'stroke']);
  // 형광펜은 multiply 없이 source-over(화면 미리보기와 같은 알파)
  const strokes = r.log.filter((e) => e[0] === 'stroke');
  assert.equal(strokes[1].at(-1).op, 'source-over');
});

test('결과 내보내기: 획이 없으면 층 없이 모자이크만, 있으면 범위 크기 RGBA', () => {
  const mosaic = withBBox({ id: 'm', kind: 'mosaic', x: 0, y: 0, w: 10, h: 10, blockSize: 10 });
  const made = [];
  const createCanvas = (/** @type {number} */ w, /** @type {number} */ h) => {
    const r = recorder();
    const c = { width: w, height: h, getContext: () => r.ctx };
    made.push(c);
    return c;
  };
  const opts = { anchor: { x: 0, y: 0 }, rect: { x: 0, y: 0, w: 40, h: 20 }, scale: 1, createCanvas };
  const only = exportAnnotation(/** @type {any} */ ([mosaic]), opts);
  assert.equal(only.rgba, null);
  assert.equal(made.length, 0, '캔버스를 만들지 않는다');
  assert.deepEqual(only.mosaics, [{ x: 0, y: 0, w: 10, h: 10, block: 10 }]);
  const text = withBBox({ id: 't', kind: 'text', color: 'B', fontFamily: 'IBM Plex Sans KR', fontSize: 24, x: 2, y: 2, w: 30, h: 31, text: '핵심' });
  const both = exportAnnotation(/** @type {any} */ ([text, mosaic]), opts);
  assert.equal(both.rgba?.length, 40 * 20 * 4);
  assert.equal(both.w, 40);
  assert.equal(made[0].width, 0, '다 쓴 캔버스는 비운다');
});

test('모자이크 미리보기 원본: 정지 이미지를 문서 원점에서 시작하게', () => {
  assert.deepEqual(mosaicSourcePlan({ x: 2220, y: 300 }, MON150), { w: 2580, h: 1500, dx: -300, dy: -300, dw: 2880, dh: 1800 });
  // 범위가 왼쪽 모니터에서 시작(원점이 이 모니터 왼쪽 밖) → 이미지를 오른쪽으로
  assert.deepEqual(mosaicSourcePlan({ x: 1800, y: 100 }, MON150), { w: 3000, h: 1700, dx: 120, dy: -100, dw: 2880, dh: 1800 });
  assert.equal(mosaicSourcePlan({ x: 5000, y: 0 }, MON150), null);
});

test('키: 글자 입력 중은 상자, 실행 취소·다시 실행은 설정 키로, 도구 중 방향키는 삼킴', () => {
  const keymap = buildDrawKeymap([{ id: 'd-undo', combo: 'Ctrl+Z' }, { id: 'd-redo', combo: 'Ctrl+Y' }]);
  const k = (/** @type {string} */ code, mods = {}) => ({ code, key: code.replace('Key', '').toLowerCase(), ctrlKey: false, altKey: false, shiftKey: false, metaKey: false, ...mods });
  const base = { editing: false, toolActive: true, keymap };
  assert.equal(annotKeyRoute(k('Enter'), { ...base, editing: true }), 'text');
  assert.equal(annotKeyRoute(k('KeyZ', { ctrlKey: true }), base), 'undo');
  assert.equal(annotKeyRoute(k('KeyY', { ctrlKey: true }), base), 'redo');
  assert.equal(annotKeyRoute(k('ArrowLeft'), base), 'swallow');
  assert.equal(annotKeyRoute(k('ArrowLeft'), { ...base, toolActive: false }), 'capture', '도구 해제 = 범위 조정');
  assert.equal(annotKeyRoute(k('Enter'), base), 'capture', 'Enter·Ctrl+S 판정은 Rust');
  // 도구를 고른 동안 첫 Esc = 도구만 해제(주석 유지), 도구가 없으면 Esc = 캡처 취소(Rust)
  assert.equal(annotKeyRoute({ ...k('Escape'), key: 'Escape' }, base), 'release');
  assert.equal(annotKeyRoute({ ...k('Escape'), key: 'Escape' }, { ...base, toolActive: false }), 'capture');
  assert.equal(annotKeyRoute({ ...k('Escape'), key: 'Escape' }, { ...base, editing: true }), 'text', '글자 입력 중 Esc = 글자 확정');
  assert.equal(annotKeyRoute(k('KeyS', { ctrlKey: true }), base), 'capture');
  assert.equal(annotKeyRoute({ ...k('KeyZ', { ctrlKey: true }), isComposing: true }, base), 'capture', '한글 조합 중은 엔진 키 아님');
  // 키를 바꾸면 바로 반영(R-KEY-6)
  const mine = buildDrawKeymap([{ id: 'd-undo', combo: 'Ctrl+Shift+U' }]);
  assert.equal(annotKeyRoute(k('KeyZ', { ctrlKey: true }), { ...base, keymap: mine }), 'capture');
  assert.equal(annotKeyRoute(k('KeyU', { ctrlKey: true, shiftKey: true }), { ...base, keymap: mine }), 'undo');
});

test('모자이크는 엔진 명령(add)으로 쌓여 실행 취소·지우개가 그대로 된다', () => {
  const e = createInkEngine({ docOptions: annotDocOptions(1, { x: 0, y: 0, w: 400, h: 300 }, MON100), settings: annotEngineSettings({}) });
  const m = /** @type {any} */ (mosaicItem({ x: 10, y: 10 }, { x: 60, y: 50 }, 10, e.nextId()));
  e.push({ type: 'add', page: e.doc.activePage, item: m });
  assert.equal(itemCount(e.doc), 1);
  e.runAction('d-undo');
  assert.equal(itemCount(e.doc), 0);
  e.runAction('d-redo');
  assert.equal(itemCount(e.doc), 1);
  e.setTool('eraser');
  e.pointerDown({ x: 30, y: 30, t: 0, button: 0 });
  e.pointerUp({ x: 30, y: 30, t: 10, button: 0 });
  assert.equal(itemCount(e.doc), 0, '지우개가 모자이크 상자를 지운다');
});

test('확정 뒤 통합 단축키(1~5·P/H/T/X·I·E·색·굵기) 및 활성 캡처 키 우선순위', () => {
  const k = (/** @type {string} */ code, mods = {}) => ({
    code,
    key: code.replace('Key', '').replace('Digit', '').toLowerCase(),
    ctrlKey: false,
    altKey: false,
    shiftKey: false,
    metaKey: false,
    ...mods,
  });
  // 확정 상태에서 통합 주석 도구 9종 + 스타일(I)
  assert.deepEqual(matchCaptureAnnotKey(k('Digit1'), { confirmed: true }), { type: 'tool', id: 'line' });
  assert.deepEqual(matchCaptureAnnotKey(k('Digit2'), { confirmed: true }), { type: 'tool', id: 'rect' });
  assert.deepEqual(matchCaptureAnnotKey(k('Digit3'), { confirmed: true }), { type: 'tool', id: 'ellipse' });
  assert.deepEqual(matchCaptureAnnotKey(k('Digit4'), { confirmed: true }), { type: 'tool', id: 'arrow' });
  assert.deepEqual(matchCaptureAnnotKey(k('Digit5'), { confirmed: true }), { type: 'tool', id: 'mosaic' });
  assert.deepEqual(matchCaptureAnnotKey(k('KeyP'), { confirmed: true }), { type: 'tool', id: 'pen' });
  assert.deepEqual(matchCaptureAnnotKey(k('KeyM'), { confirmed: true }), { type: 'tool', id: 'marker' });
  assert.deepEqual(matchCaptureAnnotKey(k('KeyT'), { confirmed: true }), { type: 'tool', id: 'text' });
  assert.deepEqual(matchCaptureAnnotKey(k('KeyD'), { confirmed: true }), { type: 'tool', id: 'eraser' });
  assert.deepEqual(matchCaptureAnnotKey(k('KeyI'), { confirmed: true }), { type: 'style' });
  assert.deepEqual(matchCaptureAnnotKey(k('KeyE'), { confirmed: true, toolActive: true }), { type: 'clear' });
  // 고르기(Hover/Drag) 중에는 도구 키를 가로채지 않는다
  assert.equal(matchCaptureAnnotKey(k('Digit1'), { confirmed: false }), null);
  assert.equal(matchCaptureAnnotKey(k('KeyV', { ctrlKey: true }), { confirmed: true }), null, 'Ctrl+V(c-pin)는 Rust 캡처에 양보');
  // 패널·도구 활성 중 색 키(Shift+W/K 포함) 및 크기 조절
  // 도구/패널 미활성 확정 상태에서는 R(c-last)을 캡처로 양보하고, 주석/패널 활성 중에는 R(d-red)이 우선
  assert.equal(matchCaptureAnnotKey(k('KeyR'), { confirmed: true, toolActive: false, panelOpen: false }), null);
  assert.deepEqual(matchCaptureAnnotKey(k('KeyR'), { confirmed: true, toolActive: true, panelOpen: true }), { type: 'color', code: 'R' });
  assert.deepEqual(matchCaptureAnnotKey(k('KeyW', { shiftKey: true }), { confirmed: true, toolActive: true }), { type: 'color', code: 'W' });
  assert.deepEqual(matchCaptureAnnotKey(k('KeyK', { shiftKey: true }), { confirmed: true, panelOpen: true }), { type: 'color', code: 'K' });
  assert.deepEqual(matchCaptureAnnotKey(k('KeyB'), { confirmed: true, toolActive: true, panelOpen: false }), { type: 'color', code: 'B' });
  assert.deepEqual(matchCaptureAnnotKey(k('BracketLeft'), { confirmed: true, toolActive: true }), { type: 'size', dir: -1, large: false });
  assert.deepEqual(matchCaptureAnnotKey(k('BracketRight', { shiftKey: true }), { confirmed: true, toolActive: true }), { type: 'size', dir: 1, large: true });
  // 커스텀 키맵 반영 + 레거시 충돌 시 활성 캡처 키 우선
  const customDraw = buildDrawKeymap([{ id: 'd-rect', combo: 'Alt+2' }]);
  assert.deepEqual(matchCaptureAnnotKey(k('Digit2', { altKey: true }), { confirmed: true, keymap: customDraw }), { type: 'tool', id: 'rect' });
  const conflictCapture = buildCaptureKeymap([{ id: 'c-save', combo: 'P' }]);
  assert.equal(matchCaptureAnnotKey(k('KeyP'), { confirmed: true, captureKeymap: conflictCapture }), null, 'c-save=P 충돌 시 캡처 명령 우선');
  // 스포이트 Esc 취소 · 패널만 열린 Esc 닫기 · 조합 중·글자 입력 중
  assert.deepEqual(matchCaptureAnnotKey({ ...k('Escape'), key: 'Escape' }, { eyedropper: true }), { type: 'cancelEyedropper' });
  assert.deepEqual(matchCaptureAnnotKey({ ...k('Escape'), key: 'Escape' }, { confirmed: true, panelOpen: true, toolActive: false }), { type: 'closePanel' });
  assert.equal(matchCaptureAnnotKey(k('Digit2', { ctrlKey: true }), { confirmed: true }), null);
  assert.deepEqual(matchCaptureAnnotKey(k('KeyP'), { confirmed: true, editing: true }), { type: 'text' });
});

test('글꼴 전달·document.fonts.load() 대기·실패 시 기본 글꼴 폴백 굽기(R2-TXT-3)', async () => {
  const t1 = withBBox({ id: 't1', kind: 'text', color: 'R', fontFamily: 'Paperlogy', fontWeight: 600, fontSize: 28, x: 4, y: 8, w: 40, h: 36, text: '제목' });
  const t2 = withBBox({ id: 't2', kind: 'text', color: 'B', fontFamily: 'BrokenFont', fontWeight: 400, fontSize: 20, x: 4, y: 50, w: 40, h: 26, text: '본문' });

  const fontsSpec = collectTextFonts([t1, t2]);
  assert.equal(fontsSpec.length, 2);
  assert.equal(fontsSpec[0].fontFamily, 'Paperlogy');
  assert.equal(fontsSpec[0].fontWeight, 600);

  /** @type {string[]} */
  const loadedCalls = [];
  const fakeFonts = {
    load: async (/** @type {string} */ desc) => {
      loadedCalls.push(desc);
      if (desc.includes('BrokenFont')) throw new Error('font load fail');
      return [];
    },
    ready: Promise.resolve(),
  };

  const made = [];
  const createCanvas = (/** @type {number} */ w, /** @type {number} */ h) => {
    const r = recorder();
    const c = { width: w, height: h, getContext: () => r.ctx, _r: r };
    made.push(c);
    return c;
  };

  const out = await exportAnnotationAsync(/** @type {any} */ ([t1, t2]), {
    anchor: { x: 0, y: 0 },
    rect: { x: 0, y: 0, w: 100, h: 100 },
    scale: 1,
    createCanvas,
    fonts: fakeFonts,
    timeoutMs: 100,
  });

  assert.equal(loadedCalls.length, 2);
  assert.equal(out.fontFallback, true, 'BrokenFont 실패 시 폴백 플래그');
  assert.deepEqual(out.failedFonts, ['BrokenFont']);
  assert.equal(out.rgba?.length, 100 * 100 * 4);
  const fillCalls = made[0]._r.log.filter((e) => e[0] === 'fillText');
  assert.equal(fillCalls.length, 2);

  // 타임아웃 시에도 멈추지 않고 폴백으로 내보냄
  const slowFonts = {
    load: () => new Promise(() => {}),
  };
  const slowOut = await ensureAnnotationFontsLoaded(/** @type {any} */ ([t1]), { fonts: slowFonts, timeoutMs: 15 });
  assert.equal(slowOut.ok, false);
  assert.deepEqual(slowOut.failed, ['Paperlogy']);
  assert.equal(/** @type {any} */ (slowOut.items[0]).fontFamily, 'Freesentation');
});

test('글 상자 편집 중 초점이 상자 밖이어도 Esc는 글자 확정(commitText), 조합 중·수정키는 제외', () => {
  const k = (/** @type {string} */ code, mods = {}) => ({ code, key: code.replace('Key', '').toLowerCase(), ctrlKey: false, altKey: false, shiftKey: false, metaKey: false, ...mods });
  assert.deepEqual(matchCaptureAnnotKey({ ...k('Escape'), key: 'Escape' }, { confirmed: true, toolActive: true, editing: true }), { type: 'commitText' });
  assert.equal(matchCaptureAnnotKey({ ...k('Escape'), key: 'Escape', isComposing: true }, { confirmed: true, toolActive: true, editing: true }), null);
  assert.deepEqual(matchCaptureAnnotKey({ ...k('Escape'), key: 'Escape', ctrlKey: true }, { confirmed: true, toolActive: true, editing: true }), { type: 'text' });
  assert.deepEqual(matchCaptureAnnotKey(k('KeyR'), { confirmed: true, toolActive: true, editing: true }), { type: 'text' });
});

test('세션 단위 주석 도구 동기화(W5): 한쪽 창 도구 선택 시 다른 창도 동기화되고 포인터 드래그를 차단한다', () => {
  assert.equal(normalizeAnnotTool('pen'), 'pen');
  assert.equal(normalizeAnnotTool('unknown'), null);
  assert.equal(normalizeAnnotTool(null), null);

  // 오른쪽 창에서 펜을 골랐을 때 왼쪽 창은 view.annotTool === 'pen'을 받아 동기화된다
  assert.equal(syncAnnotToolFromView(null, { phase: 'confirmed', annotTool: 'pen' }), 'pen');
  assert.equal(syncAnnotToolFromView('pen', { phase: 'confirmed', annotTool: null }), null);
  // hover로 돌아가면 도구 해제
  assert.equal(syncAnnotToolFromView('pen', { phase: 'hover', annotTool: 'pen' }), null);
  // annotTool 필드가 없는 구형 view 호환
  assert.equal(syncAnnotToolFromView('pen', { phase: 'confirmed' }), 'pen');

  // 포인터 차단: 로컬 annotTool 또는 view.annotTool 둘 중 하나라도 있으면 범위 드래그 차단
  assert.equal(shouldBlockCapturePointer('pen', { phase: 'confirmed', annotTool: null }), true);
  assert.equal(shouldBlockCapturePointer(null, { phase: 'confirmed', annotTool: 'pen' }), true);
  assert.equal(shouldBlockCapturePointer(null, { phase: 'confirmed', annotTool: null }), false);
});

test('4K 200% + FHD 100% 혼합 배율 경계 캡처에서 양쪽 모니터 주석 좌표가 물리 좌표와 정확히 일치한다', () => {
  const monLeft = { id: 0, bounds: { x: 0, y: 0, w: 3840, h: 2160 }, scale: 2 };
  const monRight = { id: 1, bounds: { x: 3840, y: 0, w: 1920, h: 1080 }, scale: 1 };
  const rect = { x: 3500, y: 320, w: 600, h: 400 };
  const anchor = { x: rect.x, y: rect.y };

  // 왼쪽 모니터(200%): 물리 (3590, 430) -> CSS (1795, 215), anchor CSS (1750, 160) -> 문서 (45, 55) -> export 2배 -> (90, 110)
  const leftAnchorCss = anchorToCss(anchor, monLeft);
  assert.deepEqual(leftAnchorCss, { x: 1750, y: 160 });
  const leftDoc = cssToDoc(3590 / 2, 430 / 2, leftAnchorCss);
  assert.deepEqual(leftDoc, { x: 45, y: 55 });
  const leftTf = exportTransform(anchor, rect, monLeft.scale);
  assert.deepEqual([leftDoc.x * leftTf[0] + leftTf[4], leftDoc.y * leftTf[3] + leftTf[5]], [90, 110]);

  // 오른쪽 모니터(100%): 물리 (3900, 480) -> CSS (60, 480), anchor CSS (-340, 320) -> 문서 (400, 160) -> export 1배 -> (400, 160)
  const rightAnchorCss = anchorToCss(anchor, monRight);
  assert.deepEqual(rightAnchorCss, { x: -340, y: 320 });
  const rightDoc = cssToDoc(3900 - 3840, 480, rightAnchorCss);
  assert.deepEqual(rightDoc, { x: 400, y: 160 });
  const rightTf = exportTransform(anchor, rect, monRight.scale);
  assert.deepEqual([rightDoc.x * rightTf[0] + rightTf[4], rightDoc.y * rightTf[3] + rightTf[5]], [400, 160]);
});

test('AnnotateLayer liveClip 백버퍼 고정 사각형과 clip-path inset 계산이 정확하다', () => {
  const anchorCss = { x: 200, y: 100 };
  const initial = { x: 200, y: 100, width: 300, height: 200 };

  // 항목이 비어 있으면 현재 백버퍼 크기를 그대로 보존한다
  assert.deepEqual(computeContentBakedRect([], anchorCss, initial), initial);

  const pen = withBBox({
    id: 'p1',
    kind: 'stroke',
    tool: 'pen',
    color: 'R',
    width: 4,
    opacity: 1,
    dashed: false,
    points: [
      { x: 10, y: 10, p: 0.5, t: 0 },
      { x: 120, y: 90, p: 0.5, t: 16 },
    ],
  });
  const mosaic = withBBox({ id: 'm1', kind: 'mosaic', x: -20, y: -15, w: 60, h: 40, blockSize: 10 });
  const text = withBBox({ id: 't1', kind: 'text', color: 'B', fontFamily: 'Freesentation', fontSize: 20, x: 280, y: 180, w: 80, h: 26, text: '안내' });

  // 범위 안 항목만 있으면 initial 안에 포함되므로 크기가 늘어나지 않는다
  assert.deepEqual(computeContentBakedRect([pen], anchorCss, initial), initial);

  // 범위 밖 모자이크·글자가 있으면 pad=4 합집합으로 한 번 확장된다
  const expanded = computeContentBakedRect([pen, mosaic, text], anchorCss, initial, 4);
  assert.deepEqual(expanded, { x: 176, y: 81, width: 388, height: 229 });

  // liveClip inset: 축소·이동·확장·완전 이탈·빈 영역 계산 검증
  assert.equal(computeLiveClipInset(initial, { x: 220, y: 130, width: 200, height: 120 }), 'inset(30px 80px 50px 20px)');
  assert.equal(computeLiveClipInset(initial, { x: 150, y: 80, width: 400, height: 300 }), 'inset(0px 0px 0px 0px)');
  assert.equal(computeLiveClipInset(initial, { x: 600, y: 100, width: 100, height: 100 }), 'inset(100%)');
  assert.equal(computeLiveClipInset(initial, { x: 220, y: 120, width: 0, height: 100 }), 'inset(100%)');
});

test('clipRect가 주어지면 출력 크기는 유지하되 모니터 경계 밖 주석/모자이크는 잘라낸다', () => {
  const mosaic = withBBox({ id: 'm', kind: 'mosaic', x: 10, y: 0, w: 20, h: 10, blockSize: 5 });
  const text = withBBox({ id: 't', kind: 'text', color: 'B', fontFamily: 'IBM Plex Sans KR', fontSize: 16, x: 2, y: 2, w: 12, h: 16, text: 'A' });
  const logs = [];
  const createCanvas = (/** @type {number} */ w, /** @type {number} */ h) => {
    const r = recorder();
    logs.push(r);
    return { width: w, height: h, getContext: () => r.ctx };
  };

  // 부분 교차: 전체 40x20 출력은 유지하면서 우측 [20..40]은 clearRect, 모자이크는 [10..20]으로 클립
  const partial = exportAnnotation(/** @type {any} */ ([text, mosaic]), {
    anchor: { x: 0, y: 0 },
    rect: { x: 0, y: 0, w: 40, h: 20 },
    scale: 1,
    clipRect: { x: 0, y: 0, w: 20, h: 20 },
    createCanvas,
  });
  assert.equal(partial.w, 40);
  assert.equal(partial.h, 20);
  assert.deepEqual(partial.mosaics, [{ x: 10, y: 0, w: 10, h: 10, block: 5 }]);
  const clears = logs[0].log.filter((e) => e[0] === 'clearRect').map((e) => e.slice(1, 5));
  assert.deepEqual(clears.at(-1), [20, 0, 20, 20]);

  // 교차 없음: 캔버스 할당 없이 빈 결과 반환
  const empty = exportAnnotation(/** @type {any} */ ([text, mosaic]), {
    anchor: { x: 0, y: 0 },
    rect: { x: 0, y: 0, w: 40, h: 20 },
    scale: 1,
    clipRect: { x: 100, y: 0, w: 20, h: 20 },
    createCanvas,
  });
  assert.equal(empty.w, 0);
  assert.equal(empty.rgba, null);
  assert.deepEqual(empty.mosaics, []);
  assert.equal(logs.length, 1);
});

test('캡처 내보내기에서도 배지·외곽선·정렬 텍스트 스타일이 동일하게 합성된다', () => {
  const badgeText = withBBox({
    id: 'tb',
    kind: 'text',
    color: 'R',
    fontFamily: 'Freesentation',
    fontWeight: 700,
    fontSize: 20,
    align: 'center',
    bgStyle: 'badge',
    x: 10,
    y: 10,
    w: 80,
    h: 40,
    text: '강조',
  });
  const outlineText = withBBox({
    id: 'to',
    kind: 'text',
    color: 'W',
    fontFamily: 'Freesentation',
    fontWeight: 600,
    fontSize: 20,
    align: 'right',
    bgStyle: 'outline',
    x: 10,
    y: 60,
    w: 80,
    h: 26,
    text: '윤곽',
  });
  const logs = [];
  const createCanvas = (/** @type {number} */ w, /** @type {number} */ h) => {
    const r = recorder();
    logs.push(r);
    return { width: w, height: h, getContext: () => r.ctx };
  };
  const out = exportAnnotation(/** @type {any} */ ([badgeText, outlineText]), {
    anchor: { x: 0, y: 0 },
    rect: { x: 0, y: 0, w: 120, h: 120 },
    scale: 1,
    createCanvas,
  });
  assert.ok(out.rgba);
  const names = logs[0].names();
  assert.ok(names.includes('fill'), '배지 배경 패스 채우기');
  assert.ok(names.includes('strokeText'), '외곽선 텍스트 halo 그리기');
  const fills = logs[0].log.filter((e) => e[0] === 'fillText');
  assert.equal(fills.length, 2);
  assert.equal(fills[0][1], '강조');
  assert.equal(fills[0][2], 50, '가운데 정렬 기준 x = 10 + 80 / 2');
  assert.equal(fills[1][1], '윤곽');
  assert.equal(fills[1][2], 90, '오른쪽 정렬 기준 x = 10 + 80');
});

test('N-06: exportAnnotation은 대형 캡처의 작은 주석에서 4K 전체 대신 dirty 캔버스만 사용해 동일 RGBA를 반환한다', () => {
  const strokeItem = withBBox({
    id: 's-small',
    kind: 'stroke',
    tool: 'pen',
    color: 'R',
    width: 4,
    opacity: 1,
    dashed: false,
    points: [
      { x: 100, y: 120, p: 0.5, t: 0 },
      { x: 180, y: 160, p: 0.5, t: 10 },
    ],
  });

  /** @type {Array<[number, number]>} */
  const allocSizes = [];
  const fullW = 1000;
  const fullH = 800;
  const createCanvas = (/** @type {number} */ w, /** @type {number} */ h) => {
    allocSizes.push([w, h]);
    const r = recorder();
    // getImageData는 비어 있지 않은 마커 바이트로 채워 행 복사 정확성 검증
    r.ctx.getImageData = (_x, _y, gw, gh) => {
      const data = new Uint8ClampedArray(gw * gh * 4);
      for (let row = 0; row < gh; row++) {
        for (let col = 0; col < gw; col++) {
          const i = (row * gw + col) * 4;
          data[i] = 200;
          data[i + 3] = 255;
        }
      }
      return { data, width: gw, height: gh };
    };
    return { width: w, height: h, getContext: () => r.ctx };
  };

  // 비모자이크 항목 없음 -> createCanvas 0회
  const mosaicOnly = exportAnnotation(
    [withBBox({ id: 'm-only', kind: 'mosaic', x: 10, y: 10, w: 30, h: 30, blockSize: 10 })],
    { anchor: { x: 0, y: 0 }, rect: { x: 0, y: 0, w: fullW, h: fullH }, scale: 1, createCanvas },
  );
  assert.equal(allocSizes.length, 0);
  assert.equal(mosaicOnly.rgba, null);
  assert.equal(mosaicOnly.mosaics.length, 1);

  // 작은 주석 1건 -> 1000×800이 아닌 훨씬 작은 dirty 캔버스 할당 + 출력 크기는 1000×800×4 유지
  const out = exportAnnotation([strokeItem], {
    anchor: { x: 0, y: 0 },
    rect: { x: 0, y: 0, w: fullW, h: fullH },
    scale: 1,
    createCanvas,
  });
  assert.equal(allocSizes.length, 1);
  assert.ok(allocSizes[0][0] < 400 && allocSizes[0][1] < 400, `소형 dirty 캔버스 할당 기대, 실제=${allocSizes[0]}`);
  assert.equal(out.w, fullW);
  assert.equal(out.h, fullH);
  assert.equal(out.rgba?.length, fullW * fullH * 4);
  // 범위 밖 (0, 0)은 투명, dirty 영역 중심 (140, 140)은 불투명 복사됨
  assert.equal(out.rgba[3], 0);
  assert.equal(out.rgba[(140 * fullW + 140) * 4 + 3], 255);
});


test('회귀: 큰 캡처의 작은 캔버스 내보내기는 지금 글꼴로 글자 폭을 다시 재 끝을 자르지 않는다(글꼴 폴백)', () => {
  // item.w(30)는 입력 때 다른 글꼴로 잰 값 — 지금 글꼴(시험 측정기: 글자당 10px)로는 'WWWWWWWWWW' = 100px
  const text = withBBox({ id: 't-fb', kind: 'text', color: 'B', fontFamily: 'Missing Font', fontSize: 20, x: 100, y: 100, w: 30, h: 26, text: 'WWWWWWWWWW' });
  const fullW = 1000;
  const fullH = 800;
  /** @type {Array<[number, number]>} */
  const allocSizes = [];
  /** @param {boolean} canMeasure */
  const factory = (canMeasure) => (/** @type {number} */ w, /** @type {number} */ h) => {
    allocSizes.push([w, h]);
    const r = recorder();
    if (!canMeasure) delete r.ctx.measureText;
    // 패치 전체를 불투명 표식으로 돌려줘 어디까지 복사되는지 본다
    r.ctx.getImageData = (/** @type {number} */ _x, /** @type {number} */ _y, /** @type {number} */ gw, /** @type {number} */ gh) => {
      const data = new Uint8ClampedArray(gw * gh * 4);
      for (let i = 3; i < data.length; i += 4) data[i] = 255;
      return { data, width: gw, height: gh };
    };
    return { width: w, height: h, getContext: () => r.ctx };
  };
  const opts = { anchor: { x: 0, y: 0 }, rect: { x: 0, y: 0, w: fullW, h: fullH }, scale: 1 };
  const alphaAt = (/** @type {Uint8ClampedArray | null} */ rgba, /** @type {number} */ x, /** @type {number} */ y) => rgba?.[(y * fullW + x) * 4 + 3];

  const out = exportAnnotation(/** @type {any} */ ([text]), { ...opts, createCanvas: factory(true) });
  const patch = allocSizes.find(([w, h]) => w > 1 && h > 1);
  assert.ok(patch && patch[0] < 400 && patch[1] < 400, `작은 캔버스 경로 유지: ${JSON.stringify(allocSizes)}`);
  assert.equal(alphaAt(out.rgba, 195, 110), 255, '다시 잰 글자 오른쪽 끝(x≈200)까지 패치에 들어간다(수정 전: x 146에서 잘림)');
  assert.equal(alphaAt(out.rgba, 600, 110), 0, '그 밖은 투명');

  // 잴 수 없는 컨텍스트면 작은 캔버스를 쓰지 않고 전체 크기로 그린다
  allocSizes.length = 0;
  exportAnnotation(/** @type {any} */ ([text]), { ...opts, createCanvas: factory(false) });
  assert.ok(allocSizes.some(([w, h]) => w === fullW && h === fullH), `전체 크기 폴백: ${JSON.stringify(allocSizes)}`);
});

test('select/element 도구 화이트리스트, 검색 입력 IME/키 격리 및 모자이크 위 element z-order를 유지한다', () => {
  const k = (/** @type {string} */ code, mods = {}) => ({ code, key: code.replace(/^Key|^Digit/, '').toLowerCase(), ctrlKey: false, altKey: false, shiftKey: false, metaKey: false, ...mods });
  assert.equal(ANNOT_TOOL_IDS.includes('select'), true);
  assert.equal(ANNOT_TOOL_IDS.includes('element'), true);
  assert.deepEqual(annotTarget('select'), { engineTool: 'select', shape: null, mosaic: false });

  // 패널 검색창 입력 중에는 Enter/Ctrl+S/1/R/IME 등이 캡처로 새지 않고 'text' 또는 차단
  const keymap = buildDrawKeymap(null, 'windows');
  assert.equal(annotKeyRoute(k('Enter'), { editing: false, panelInputFocused: true, toolActive: true, keymap }), 'text');
  assert.equal(annotKeyRoute(k('Digit1'), { editing: false, panelInputFocused: true, toolActive: true, keymap }), 'text');
  assert.equal(annotKeyRoute(k('KeyE', { isComposing: true }), { editing: false, panelInputFocused: true, toolActive: true, keymap }), 'text');
  assert.equal(annotKeyRoute(k('KeyE', { isComposing: true }), { editing: false, panelInputFocused: false, toolActive: true, keymap }), 'capture');
  const blocked = matchCaptureAnnotKey(k('KeyR'), { confirmed: true, toolActive: true, panelOpen: true, panelInputFocused: true });
  assert.deepEqual(blocked, { type: 'text' });

  // 모자이크 뒤에 추가된 L1 element는 모자이크 이후 z-order로 그려져야 한다
  const r = recorder();
  for (const m of ['arc', 'roundRect', 'translate', 'scale', 'rotate', 'bezierCurveTo', 'clip', 'rect']) {
    r.ctx[m] = (/** @type {any[]} */ ...a) => r.log.push([m, ...a, { alpha: r.ctx.globalAlpha }]);
  }
  const mosaic = withBBox({ id: 'm1', kind: 'mosaic', x: 10, y: 10, w: 100, h: 100, blockSize: 10 });
  const badge = withBBox({
    id: 'el-top',
    kind: 'element',
    elementId: 'parametric:badge-num',
    assetKind: 'parametric',
    x: 20,
    y: 20,
    w: 40,
    h: 40,
    aspectRatio: 1,
    recolorable: true,
    color: 'R',
    opacity: 1,
    params: { tpl: 'badge-num', text: '1', style: 'filled' },
  });
  const opts = { anchor: { x: 0, y: 0 }, rect: { x: 0, y: 0, w: 300, h: 300 }, scale: 1, createCanvas: () => ({ width: 300, height: 300, getContext: () => r.ctx }) };
  exportAnnotation(/** @type {any} */ ([mosaic, badge]), opts);
  const clearIdx = r.log.findIndex((c) => c[0] === 'clearRect');
  const drawAfterClear = r.log.slice(clearIdx + 1).some((c) => c[0] === 'arc' || c[0] === 'fillText' || c[0] === 'fill');
  assert.equal(clearIdx >= 0 && drawAfterClear, true, `모자이크 clearRect 뒤에 element가 그려짐 (log=${JSON.stringify(r.names())})`);

  // d-number / d-check 스탬프 단축키 라우팅 검증
  const numCombo = [...keymap.entries()].find(([, v]) => v === 'd-number')?.[0];
  const chkCombo = [...keymap.entries()].find(([, v]) => v === 'd-check')?.[0];
  assert.ok(numCombo && chkCombo, '기본 keymap에 d-number/d-check 포함');
  const parseComboEv = (/** @type {string} */ combo) => {
    const parts = combo.split('+');
    const code = parts[parts.length - 1];
    return k(code, {
      shiftKey: parts.includes('Shift'),
      ctrlKey: parts.includes('Ctrl'),
      altKey: parts.includes('Alt'),
      metaKey: parts.includes('Cmd'),
    });
  };
  assert.deepEqual(
    matchCaptureAnnotKey(parseComboEv(numCombo), { confirmed: true, keymap, platform: 'windows' }),
    { type: 'stamp', mode: 'number' },
  );
  assert.deepEqual(
    matchCaptureAnnotKey(parseComboEv(chkCombo), { confirmed: true, keymap, platform: 'windows' }),
    { type: 'stamp', mode: 'check' },
  );
});
