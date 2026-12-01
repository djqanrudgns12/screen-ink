import test from 'node:test';
import assert from 'node:assert/strict';
import {
  DEFAULT_CARD_STYLE,
  applyRunStyle,
  createStyleHistory,
  inspectSelectionFormat,
  normalizeRuns,
  scaleRunsFontSize,
  sliceSegments,
  toggleRunFlag,
} from './pinRichText.js';

test('normalizeRuns merges adjacent equal runs and trims out-of-bounds', () => {
  const runs = normalizeRuns(10, [
    { start: -3, end: 4, bold: true },
    { start: 4, end: 8, bold: true },
    { start: 8, end: 20, color: '#EF4444' },
  ]);
  assert.deepEqual(runs, [
    { start: 0, end: 8, bold: true },
    { start: 8, end: 10, color: '#EF4444' },
  ]);
});

test('applyRunStyle, toggleRunFlag, and mixed inspection work cleanly', () => {
  let runs = applyRunStyle(12, [], 2, 7, { bold: true, fontSize: 18 });
  const mixed = inspectSelectionFormat(12, runs, 0, 12, DEFAULT_CARD_STYLE);
  assert.equal(mixed.bold, 'mixed');
  assert.equal(mixed.fontSize, 'mixed');

  const uniform = inspectSelectionFormat(12, runs, 2, 7, DEFAULT_CARD_STYLE);
  assert.equal(uniform.bold, true);
  assert.equal(uniform.fontSize, 18);

  // Mixed selection toggles ALL ON
  runs = toggleRunFlag(12, runs, 0, 12, 'bold', DEFAULT_CARD_STYLE);
  assert.equal(inspectSelectionFormat(12, runs, 0, 12, DEFAULT_CARD_STYLE).bold, true);

  // Uniform ON selection toggles ALL OFF
  runs = toggleRunFlag(12, runs, 0, 12, 'bold', DEFAULT_CARD_STYLE);
  assert.equal(inspectSelectionFormat(12, runs, 0, 12, DEFAULT_CARD_STYLE).bold, false);
});

test('scaleRunsFontSize & sliceSegments preserve borrowedSelected split', () => {
  const scaled = scaleRunsFontSize([{ start: 0, end: 4, fontSize: 20, bold: true }], 1.5);
  assert.equal(scaled[0].fontSize, 30);

  const segs = sliceSegments('HelloWorld', scaled, { start: 2, end: 7 });
  assert.deepEqual(
    segs.map((s) => [s.start, s.end, s.text, s.borrowedSelected, Boolean(s.style.bold)]),
    [
      [0, 2, 'He', false, true],
      [2, 4, 'll', true, true],
      [4, 7, 'oWo', true, false],
      [7, 10, 'rld', false, false],
    ],
  );
});

test('createStyleHistory tracks up to 50 steps undo/redo', () => {
  const h = createStyleHistory({ cardStyle: { fontSize: 13 }, runs: [] }, 3);
  h.push({ cardStyle: { fontSize: 15 }, runs: [] });
  h.push({ cardStyle: { fontSize: 18 }, runs: [] });
  assert.equal(h.canUndo, true);
  assert.equal(h.undo().cardStyle.fontSize, 15);
  assert.equal(h.canRedo, true);
  assert.equal(h.redo().cardStyle.fontSize, 18);
});
