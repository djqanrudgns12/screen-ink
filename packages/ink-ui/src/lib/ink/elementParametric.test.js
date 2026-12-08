import test from 'node:test';
import assert from 'node:assert/strict';
import {
  CHECK_STAMP_SYMBOLS,
  PARAMETRIC_CATALOG,
  drawParametricElement,
  formatStampText,
} from './elementParametric.js';

function createMockCtx() {
  const ops = [];
  const noop = (name) => (...args) => ops.push([name, ...args]);
  const ctx = {
    fillStyle: '',
    strokeStyle: '',
    lineWidth: 1,
    lineCap: 'butt',
    lineJoin: 'miter',
    font: '',
    textAlign: 'left',
    textBaseline: 'alphabetic',
    beginPath: noop('beginPath'),
    closePath: noop('closePath'),
    moveTo: noop('moveTo'),
    lineTo: noop('lineTo'),
    quadraticCurveTo: noop('quadraticCurveTo'),
    bezierCurveTo: noop('bezierCurveTo'),
    ellipse: noop('ellipse'),
    arc: noop('arc'),
    fillRect: noop('fillRect'),
    strokeRect: noop('strokeRect'),
    fill: noop('fill'),
    stroke: noop('stroke'),
    fillText: noop('fillText'),
    measureText: (txt) => ({ width: String(txt).length * 10 }),
  };
  return { ctx, ops };
}

test('formatStampText가 모든 번호 형식을 정확히 변환한다', () => {
  assert.equal(formatStampText(1, 'arabic'), '1');
  assert.equal(formatStampText(3, 'paren'), '(3)');
  assert.equal(formatStampText(7, 'bracket'), '[7]');
  assert.equal(formatStampText(1, 'circled'), '①');
  assert.equal(formatStampText(20, 'circled'), '⑳');
  assert.equal(formatStampText(21, 'circled'), '(21)');
  assert.equal(formatStampText(1, 'circled-filled'), '❶');
  assert.equal(formatStampText(2, 'step'), 'Step 2');
  assert.equal(formatStampText(4, 'zero2'), '04');
  assert.equal(formatStampText(1, 'alpha'), 'A');
  assert.equal(formatStampText(26, 'alpha'), 'Z');
  assert.equal(formatStampText(1, 'hangul'), '가');
  assert.equal(formatStampText(3, 'hangul'), '다');
});

test('PARAMETRIC_CATALOG 모든 프리셋과 말풍선·RoughJS 도형이 2D 캔버스에 오류 없이 그려진다', () => {
  assert.ok(PARAMETRIC_CATALOG.length >= 20);
  assert.equal(CHECK_STAMP_SYMBOLS.check, '✔');

  for (const preset of PARAMETRIC_CATALOG) {
    const { ctx, ops } = createMockCtx();
    drawParametricElement(
      ctx,
      { x: 10, y: 20, w: 120, h: 80, params: preset.params },
      '#E5484D',
      false,
    );
    assert.ok(ops.length > 0, `${preset.id} 렌더링 명령 비어 있지 않음`);
  }

  // Rough.js 고정 시드 결정성 확인 (같은 시드 → 같은 패스 연산)
  const a = createMockCtx();
  const b = createMockCtx();
  drawParametricElement(a.ctx, { x: 0, y: 0, w: 100, h: 40, params: { tpl: 'rough-shape', shape: 'underline', seed: 777 } }, '#2F6FED', true);
  drawParametricElement(b.ctx, { x: 0, y: 0, w: 100, h: 40, params: { tpl: 'rough-shape', shape: 'underline', seed: 777 } }, '#2F6FED', true);
  assert.deepEqual(a.ops, b.ops, '고정 시드 Rough 도형은 100% 결정적이다');
});
