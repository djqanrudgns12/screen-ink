import test from 'node:test';
import assert from 'node:assert/strict';
import { computeCornerFontScale, formatResizeHud, getHandleHintKey, isCornerDir } from './pinResize.js';

test('corner font scale clamps 10..96 and formats HUD strings', () => {
  assert.equal(isCornerDir('se'), true);
  assert.equal(isCornerDir('e'), false);
  assert.equal(computeCornerFontScale(14, 200, 300), 21);
  assert.equal(computeCornerFontScale(14, 200, 10), 10);
  assert.equal(computeCornerFontScale(48, 200, 600), 96);

  assert.equal(getHandleHintKey('image', 'e'), 'pin.resize.hintLocked');
  assert.equal(getHandleHintKey('text', 'se'), 'pin.resize.hintTextCorner');
  assert.equal(getHandleHintKey('text', 'w'), 'pin.resize.hintTextEdge');

  const t = (k) => (k === 'pin.resize.freeAspect' ? '자유 비율' : '영역');
  assert.equal(formatResizeHud({ kind: 'image', dir: 'se', w: 400, h: 200, scalePct: 100, t }), '400 × 200 · 100%');
  assert.equal(
    formatResizeHud({ kind: 'image', dir: 'se', w: 520, h: 200, scalePct: 115, aspectFree: true, t }),
    '520 × 200 · 115% · 자유 비율',
  );
  assert.equal(formatResizeHud({ kind: 'text', dir: 'se', w: 360, h: 220, fontPx: 18, aspectFree: false, t }), '18px · 360 × 220');
});
