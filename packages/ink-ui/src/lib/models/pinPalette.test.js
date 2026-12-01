import test from 'node:test';
import assert from 'node:assert/strict';
import { getPinTextColorPalette, isDarkPinTheme, normalizeHexColor } from './pinPalette.js';

test('theme brightness selects matching text swatches and validates hex', () => {
  assert.equal(isDarkPinTheme('obsidian-glass'), true);
  assert.equal(isDarkPinTheme('butter-note'), false);
  assert.equal(getPinTextColorPalette('obsidian-glass')[1].value, '#F8FAFC');
  assert.equal(getPinTextColorPalette('frosted-tahoe')[1].value, '#10141C');
  assert.equal(normalizeHexColor('f90'), '#FF9900');
  assert.equal(normalizeHexColor('#2f6fed'), '#2F6FED');
  assert.equal(normalizeHexColor('nope'), null);
});
