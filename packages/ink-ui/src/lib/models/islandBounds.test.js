import test from 'node:test';
import assert from 'node:assert/strict';
import { createIslandBoundsReporter } from './islandBounds.js';

test('보이는 본체의 위치와 크기 변화, 숨김을 한 번씩만 보낸다', () => {
  const sent = [];
  const report = createIslandBoundsReporter((bounds) => sent.push(bounds));
  const pill = { x: 152.5, y: 14, width: 319, height: 66 };
  const card = { x: 99, y: 14, width: 426, height: 53 };
  const moved = { ...card, x: 101 };
  report(null);
  report({ ...pill, width: 0 });
  report(pill);
  report({ ...pill });
  report(card);
  report(moved);
  report(null);
  report(null);
  report(card);
  assert.deepEqual(sent, [null, pill, card, moved, null, card]);
});
