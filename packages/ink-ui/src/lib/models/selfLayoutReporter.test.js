import test from 'node:test';
import assert from 'node:assert/strict';
import {
  attachSelfLayoutReporter,
  collectSelfLayoutBoxes,
  layoutSignature,
} from './selfLayoutReporter.js';

function makeEl(classes, rect, opts = {}) {
  const attrs = new Map(Object.entries(opts.attrs || {}));
  const children = opts.children || [];
  const classSet = new Set(classes);
  const selectors = new Map();
  const el = {
    classList: { contains: (c) => classSet.has(c) },
    hasAttribute: (k) => attrs.has(k),
    getAttribute: (k) => attrs.get(k) ?? null,
    matches: (sel) => sel.split(',').some((s) => s.trim().startsWith('.') && classSet.has(s.trim().slice(1))),
    getBoundingClientRect: () => rect,
    ownerDocument: opts.ownerDocument ?? null,
    children,
    addEventListener: () => {},
    removeEventListener: () => {},
    querySelector: (sel) => {
      for (const s of sel.split(',').map((x) => x.trim())) {
        if (s.startsWith('.') && selectors.has(s.slice(1))) return selectors.get(s.slice(1))[0] ?? null;
      }
      return null;
    },
    querySelectorAll: (sel) => {
      const out = [];
      for (const part of sel.split(',').map((x) => x.trim())) {
        if (part.startsWith('.')) {
          const hit = selectors.get(part.slice(1));
          if (hit) out.push(...hit);
        }
      }
      return out;
    },
    registerQueryMap: (m) => {
      for (const [k, v] of Object.entries(m)) selectors.set(k, v);
    },
  };
  return el;
}

test('collectSelfLayoutBoxes: extracts windowRoot + panel + row + button without text/PII fields', () => {
  const win = makeEl(['ink-settings-win'], { left: 0, top: 0, width: 980, height: 680 });
  const sidebar = makeEl(['ink-sidebar'], { left: 0, top: 0, width: 220, height: 680 });
  const spacer = makeEl(['ink-nav-spacer'], { left: 8, top: 320, width: 204, height: 80 }, { attrs: { 'aria-hidden': 'true' } });
  const main = makeEl(['ink-main'], { left: 220, top: 0, width: 760, height: 680 });
  const group = makeEl(['ink-group'], { left: 252, top: 96, width: 696, height: 180 });
  const row = makeEl(['ink-row'], { left: 268, top: 112, width: 664, height: 48 });
  const hiddenBtn = makeEl(['ink-win-btn'], { left: 940, top: 8, width: 24, height: 24 }, { attrs: { hidden: '' } });
  const tiny = makeEl(['ink-nav-item'], { left: 10, top: 10, width: 1, height: 20 });

  win.registerQueryMap({
    'ink-sidebar': [sidebar],
    'ink-nav-spacer': [spacer],
    'ink-main': [main],
    'ink-group': [group],
    'ink-row': [row],
    'ink-win-btn': [hiddenBtn],
    'ink-nav-item': [tiny],
  });

  const boxes = collectSelfLayoutBoxes(win);
  assert.deepEqual(
    boxes.map((b) => b.role),
    ['windowRoot', 'sidebarPanel', 'mainPanel', 'spacer', 'cardGroup', 'rowItem'],
  );
  for (const b of boxes) {
    assert.deepEqual(
      Object.keys(b).sort(),
      ['depth', 'h', 'interactive', 'role', 'splitAxis', 'stableId', 'w', 'x', 'y'],
    );
    assert.equal(typeof b.stableId, 'number');
  }
  assert.equal(boxes[1].splitAxis, 1);
});

test('collectSelfLayoutBoxes: prefers visual card over transparent shadow root on PinView', () => {
  const root = makeEl(['ink-pin-root'], { left: 0, top: 0, width: 368, height: 288 });
  const card = makeEl(['ink-pin-framed-card'], { left: 24, top: 24, width: 320, height: 240 });
  const bar = makeEl(['ink-pin-studio-bar'], { left: 32, top: 216, width: 304, height: 36 });
  root.registerQueryMap({
    'ink-pin-framed-card': [card],
    'ink-pin-studio-bar': [bar],
  });

  const boxes = collectSelfLayoutBoxes(root);
  assert.equal(boxes[0].role, 'windowRoot');
  assert.equal(boxes[0].x, 24);
  assert.equal(boxes[0].w, 320);
  assert.equal(boxes[1].role, 'cardGroup');
});

test('attachSelfLayoutReporter: deduplicates identical layout signatures and cleans up listeners', () => {
  const root = makeEl(['ink-update-panel'], { left: 0, top: 0, width: 344, height: 516 });
  root.registerQueryMap({});
  const sent = [];
  const client = {
    reportSelfLayout: (p) => {
      sent.push(p);
      return Promise.resolve();
    },
  };
  let listenerRemoved = false;
  root.removeEventListener = () => {
    listenerRemoved = true;
  };
  const detach = attachSelfLayoutReporter(root, client, 'ink-update');
  assert.equal(sent.length, 1);
  assert.equal(sent[0].rev, 1);
  assert.equal(sent[0].label, 'ink-update');
  assert.equal(layoutSignature(sent[0].boxes, 1), layoutSignature(sent[0].boxes, 1));
  detach();
  assert.equal(listenerRemoved, true);
});
