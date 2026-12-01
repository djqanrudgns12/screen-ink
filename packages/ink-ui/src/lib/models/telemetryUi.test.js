import test from 'node:test';
import assert from 'node:assert/strict';
import {
  createKeyThrottle,
  strokesBucket,
  summarizeBoardSession,
  summarizeCaptureAnnotations,
  summarizeDrawSession,
  trackUi,
} from './telemetryUi.js';

test('strokesBucket classifies item counts accurately', () => {
  assert.equal(strokesBucket(0), '0');
  assert.equal(strokesBucket(-3), '0');
  assert.equal(strokesBucket(1), '1-5');
  assert.equal(strokesBucket(5), '1-5');
  assert.equal(strokesBucket(6), '6-20');
  assert.equal(strokesBucket(20), '6-20');
  assert.equal(strokesBucket(21), '21-50');
  assert.equal(strokesBucket(50), '21-50');
  assert.equal(strokesBucket(51), '51+');
});

test('createKeyThrottle enforces per-key cooldown window', () => {
  let now = 1_000;
  const th = createKeyThrottle(10_000, () => now);
  assert.equal(th.shouldTrack('pin:zoom'), true);
  assert.equal(th.shouldTrack('pin:zoom'), false);
  assert.equal(th.shouldTrack('pin:opacity'), true);
  now += 9_999;
  assert.equal(th.shouldTrack('pin:zoom'), false);
  now += 1;
  assert.equal(th.shouldTrack('pin:zoom'), true);
});

test('summarizeDrawSession aggregates without reading text content', () => {
  const doc = {
    pages: [
      {
        background: 'frame',
        items: [
          { kind: 'stroke', tool: 'pen', dashed: false },
          { kind: 'stroke', tool: 'marker', dashed: true },
          { kind: 'shape', shape: 'arrow', dashed: false },
          { kind: 'text', text: 'CONFIDENTIAL SECRET TEXT' },
        ],
      },
      {
        background: 'frame',
        items: [{ kind: 'shape', shape: 'rect', dashed: false }],
      },
    ],
  };

  const summary = summarizeDrawSession(doc, {
    modifierShapeUsed: true,
    shapeSuggestAccepted: true,
    zoomUsed: true,
    undoRedoUsed: true,
  });

  assert.equal(summary.strokes_bucket, '1-5');
  assert.deepEqual(summary.tools_used, ['pen', 'marker', 'arrow', 'text', 'rect']);
  assert.deepEqual(summary.shapes_used, ['arrow', 'rect']);
  assert.equal(summary.dashed_used, true);
  assert.equal(summary.modifier_shape_used, true);
  assert.equal(summary.shape_suggest_accepted, true);
  assert.equal(summary.zoom_used, true);
  assert.equal(summary.undo_redo_used, true);
  assert.equal(summary.clear_used, false);
  assert.equal(JSON.stringify(summary).includes('CONFIDENTIAL'), false);
});

test('summarizeBoardSession reports active template and page count', () => {
  const summary = summarizeBoardSession(
    {
      background: 'white',
      activePage: 1,
      pages: [{ background: 'white', items: [] }, { background: 'frame', items: [] }],
    },
    { template: 'white', pickerOpened: true, switchedTemplates: true, pinnedDefault: true },
  );
  assert.equal(summary.template, 'white');
  assert.equal(summary.pages_count, 2);
  assert.equal(summary.picker_opened, true);
  assert.equal(summary.switched_templates, true);
  assert.equal(summary.pinned_default, true);
  assert.equal(summary.returned_to_screen, true);
});

test('summarizeCaptureAnnotations reports tools and counts', () => {
  const summary = summarizeCaptureAnnotations(
    [
      { kind: 'shape', shape: 'rect' },
      { kind: 'mosaic' },
      { kind: 'text', text: 'PRIVATE' },
    ],
    { eraserUsed: true, undoCount: 2, styleChanged: true, eyedropperUsed: true },
  );
  assert.deepEqual(summary, {
    tools: ['rect', 'mosaic', 'text', 'eraser'],
    undo_count: 2,
    style_changed: true,
    eyedropper_used: true,
  });
  assert.equal(JSON.stringify(summary).includes('PRIVATE'), false);
});

test('trackUi safely calls analyticsTrack and swallows rejections', async () => {
  const seen = [];
  trackUi(
    {
      analyticsTrack: (event, payload) => {
        seen.push({ event, payload });
        return Promise.reject(new Error('ignore'));
      },
    },
    'pin_action',
    { action: 'zoom' },
  );
  await Promise.resolve();
  assert.deepEqual(seen, [{ event: 'pin_action', payload: { action: 'zoom' } }]);
  trackUi(null, 'pin_action', { action: 'zoom' });
});
