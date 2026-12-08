import test from 'node:test';
import assert from 'node:assert/strict';
import {
  MAX_DIRECT_TIME_SEC,
  MIN_DIRECT_TIME_SEC,
  formatTimeParts,
  isEditableTarget,
  parseQuickTimeString,
  partsToClampedSeconds,
  secondsToParts,
} from './timeInput.js';

test('timeInput은 00:01~60:00 범위 파싱·클램프·포맷을 정확히 처리한다', () => {
  assert.deepEqual(secondsToParts(300), { minutes: 5, seconds: 0 });
  assert.deepEqual(secondsToParts(0), { minutes: 0, seconds: 1 });
  assert.deepEqual(secondsToParts(9999), { minutes: 60, seconds: 0 });

  assert.equal(partsToClampedSeconds(0, 0), MIN_DIRECT_TIME_SEC);
  assert.equal(partsToClampedSeconds(0, 90), 90);
  assert.equal(partsToClampedSeconds(2, 30), 150);
  assert.equal(partsToClampedSeconds(60, 30), MAX_DIRECT_TIME_SEC);
  assert.equal(partsToClampedSeconds('', ''), MIN_DIRECT_TIME_SEC);
  assert.equal(partsToClampedSeconds('abc', '12'), 12);

  assert.equal(parseQuickTimeString('02:30'), 150);
  assert.equal(parseQuickTimeString('5:00'), 300);
  assert.equal(parseQuickTimeString('90'), 90);
  assert.equal(parseQuickTimeString('65:00'), MAX_DIRECT_TIME_SEC);
  assert.equal(parseQuickTimeString('invalid'), null);
  assert.equal(parseQuickTimeString(''), null);

  assert.deepEqual(formatTimeParts(150), { mm: '02', ss: '30', label: '02:30' });
  assert.deepEqual(formatTimeParts(3600), { mm: '60', ss: '00', label: '60:00' });
});

test('isEditableTarget은 입력 요소와 직접 시간 입력 팝오버 내부를 정확히 구분한다', () => {
  assert.equal(isEditableTarget(null), false);
  assert.equal(isEditableTarget({ tagName: 'DIV', isContentEditable: false }), false);
  assert.equal(isEditableTarget({ tagName: 'INPUT', isContentEditable: false }), true);
  assert.equal(isEditableTarget({ tagName: 'TEXTAREA', isContentEditable: false }), true);
  assert.equal(
    isEditableTarget({
      tagName: 'BUTTON',
      isContentEditable: false,
      closest: (sel) => (sel === '[data-time-input-popover]' ? {} : null),
    }),
    true,
  );
});
