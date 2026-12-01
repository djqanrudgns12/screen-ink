import test from 'node:test';
import assert from 'node:assert/strict';
import { placePinToolbar } from './pinToolbarPlacement.js';

test('placePinToolbar cascades below -> above -> right -> left -> bottomEdgeDocked without overlapping card', () => {
  const workRect = { x: 0, y: 0, w: 1280, h: 800 };
  const below = placePinToolbar({
    cardRect: { x: 400, y: 200, w: 300, h: 160 },
    workRect,
    barSize: { w: 440, h: 38 },
  });
  assert.equal(below.side, 'below');
  assert.equal(below.subDir, 'down');

  const above = placePinToolbar({
    cardRect: { x: 400, y: 600, w: 300, h: 160 },
    workRect,
    barSize: { w: 440, h: 38 },
    subSize: { w: 220, h: 150 },
  });
  assert.equal(above.side, 'above');
  assert.equal(above.subDir, 'up');

  const right = placePinToolbar({
    cardRect: { x: 30, y: 12, w: 300, h: 770 },
    workRect,
    barSize: { w: 440, h: 38 },
  });
  assert.equal(right.side, 'right');

  const docked = placePinToolbar({
    cardRect: { x: 20, y: 12, w: 1240, h: 770 },
    workRect,
    barSize: { w: 440, h: 38 },
  });
  assert.equal(docked.side, 'bottomEdgeDocked');
});
