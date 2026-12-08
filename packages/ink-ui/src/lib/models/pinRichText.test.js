import test from 'node:test';
import assert from 'node:assert/strict';
import {
  DEFAULT_CARD_STYLE,
  applyRunStyle,
  createStyleHistory,
  diffSingleEdit,
  inspectSelectionFormat,
  normalizeRuns,
  rebaseRunsForTextEdit,
  scaleRunsFontSize,
  sliceSegments,
  toggleRunFlag,
  truncateUtf8Bytes,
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

test('diffSingleEdit respects UTF-16 surrogate pairs for emoji edits', () => {
  assert.equal(diffSingleEdit('same', 'same'), null);
  assert.deepEqual(diffSingleEdit('😀a', '😃a'), { start: 0, oldEnd: 2, newEnd: 2 });
  assert.deepEqual(diffSingleEdit('a😀', 'a😃'), { start: 1, oldEnd: 3, newEnd: 3 });
  assert.deepEqual(diffSingleEdit('안녕 슉쇽', '정말 안녕 슉쇽'), { start: 0, oldEnd: 0, newEnd: 3 });
});

test('rebaseRunsForTextEdit preserves and shifts formatting runs across edits', () => {
  const baseText = '안녕하세요 슉쇽노트입니다';
  // '슉쇽노트' = [6, 10)
  const baseRuns = [{ start: 6, end: 10, bold: true, bg: '#FEF08A' }];

  // 1. 앞쪽 삽입 -> 평행 이동
  assert.deepEqual(rebaseRunsForTextEdit(baseText, '정말 안녕하세요 슉쇽노트입니다', baseRuns), [
    { start: 9, end: 13, bold: true, bg: '#FEF08A' },
  ]);

  // 2. 앞쪽 삭제 -> 평행 이동
  assert.deepEqual(rebaseRunsForTextEdit(baseText, '안녕 슉쇽노트입니다', baseRuns), [
    { start: 3, end: 7, bold: true, bg: '#FEF08A' },
  ]);

  // 3. 시작 경계 순수 삽입 -> 새 글자는 서식 밖, 기존 서식 이동
  assert.deepEqual(rebaseRunsForTextEdit(baseText, '안녕하세요 새슉쇽노트입니다', baseRuns), [
    { start: 7, end: 11, bold: true, bg: '#FEF08A' },
  ]);

  // 4. 끝 경계 순수 삽입 -> 새 글자는 서식 밖, 기존 서식 유지
  assert.deepEqual(rebaseRunsForTextEdit(baseText, '안녕하세요 슉쇽노트!입니다', baseRuns), [
    { start: 6, end: 10, bold: true, bg: '#FEF08A' },
  ]);

  // 5. 서식 내부 삽입 -> 확장
  assert.deepEqual(rebaseRunsForTextEdit(baseText, '안녕하세요 슉쇽앱노트입니다', baseRuns), [
    { start: 6, end: 11, bold: true, bg: '#FEF08A' },
  ]);

  // 6. 서식 내부 삭제 -> 축소
  assert.deepEqual(rebaseRunsForTextEdit(baseText, '안녕하세요 슉트입니다', baseRuns), [
    { start: 6, end: 8, bold: true, bg: '#FEF08A' },
  ]);

  // 7. 앞부분 겹침 치환 -> 겹치지 않은 뒷부분만 유지
  assert.deepEqual(rebaseRunsForTextEdit(baseText, '안녕하세X노트입니다', baseRuns), [
    { start: 5, end: 7, bold: true, bg: '#FEF08A' },
  ]);

  // 8. 뒷부분 겹침 치환 -> 겹치지 않은 앞부분만 유지
  assert.deepEqual(rebaseRunsForTextEdit(baseText, '안녕하세요 슉쇽Y다', baseRuns), [
    { start: 6, end: 8, bold: true, bg: '#FEF08A' },
  ]);

  // 9. 서식 구간 전체 삭제 -> 제거
  assert.deepEqual(rebaseRunsForTextEdit(baseText, '안녕하세요 입니다', baseRuns), []);

  // 10. 빈 문자열 전환 -> 빈 배열
  assert.deepEqual(rebaseRunsForTextEdit(baseText, '', baseRuns), []);
});

test('truncateUtf8Bytes preserves UTF-8 codepoint boundaries for Korean and emoji', () => {
  // 한글 3바이트: 7바이트 상한 -> '가나'(6바이트)만 유지
  assert.equal(truncateUtf8Bytes('가나다', 7), '가나');
  // 이모지 4바이트: 5바이트 상한 -> '😀'(4바이트)만 유지, 3바이트 상한 -> ''
  assert.equal(truncateUtf8Bytes('😀😃', 5), '😀');
  assert.equal(truncateUtf8Bytes('😀😃', 3), '');
  assert.equal(truncateUtf8Bytes('hello', 10), 'hello');
});
