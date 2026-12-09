import { expect, test, vi } from 'vitest';
import { createFakeClient } from '@screen-ink/client/fake';
import TrayPopoverScreen from '../lib/screens/TrayPopoverScreen.svelte';
import { flushClientState, renderWithClient } from './helpers.js';

test('TrayPopoverScreen은 비식별 SelfDOM 레이아웃을 수집해 reportSelfLayout으로 보고한다', async () => {
  const reports = [];
  const base = createFakeClient({ platform: 'windows' });
  const client = {
    ...base,
    async reportSelfLayout(payload) {
      reports.push(payload);
    },
  };

  const prevInnerWidth = Object.getOwnPropertyDescriptor(window, 'innerWidth');
  const prevInnerHeight = Object.getOwnPropertyDescriptor(window, 'innerHeight');
  let idx = 0;
  const rectSpy = vi.spyOn(HTMLElement.prototype, 'getBoundingClientRect').mockImplementation(function () {
    idx += 1;
    if (this.classList?.contains('ink-popover')) {
      return /** @type {DOMRect} */ ({ left: 0, top: 0, width: 236, height: 294, right: 236, bottom: 294, x: 0, y: 0, toJSON: () => ({}) });
    }
    return /** @type {DOMRect} */ ({
      left: 8,
      top: 8 + idx * 4,
      width: 220,
      height: 28,
      right: 228,
      bottom: 36 + idx * 4,
      x: 8,
      y: 8 + idx * 4,
      toJSON: () => ({}),
    });
  });

  try {
    renderWithClient(TrayPopoverScreen, { client });
    await flushClientState();

    await vi.waitFor(() => {
      expect(reports.length).toBeGreaterThanOrEqual(1);
    });

    const latest = reports[reports.length - 1];
    expect(latest.label).toBe('ink-popover');
    const roles = new Set(latest.boxes.map((b) => b.role));
    expect(roles.has('windowRoot')).toBe(true);
    expect(roles.has('titleHeader')).toBe(true);
    expect(roles.has('cardGroup')).toBe(true);
    expect(roles.has('rowItem')).toBe(true);
    expect(roles.has('interactiveControl')).toBe(true);

    for (const box of latest.boxes) {
      expect(Object.keys(box).sort()).toEqual([
        'depth',
        'h',
        'interactive',
        'role',
        'splitAxis',
        'stableId',
        'w',
        'x',
        'y',
      ]);
    }

    const countBeforeResize = reports.length;
    const nextW = window.innerWidth === 236 ? 256 : 236;
    const nextH = window.innerHeight === 294 ? 322 : 294;
    Object.defineProperty(window, 'innerWidth', { configurable: true, writable: true, value: nextW });
    Object.defineProperty(window, 'innerHeight', { configurable: true, writable: true, value: nextH });
    window.dispatchEvent(new Event('resize'));

    await vi.waitFor(() => {
      expect(reports.length).toBeGreaterThan(countBeforeResize);
    });
  } finally {
    if (prevInnerWidth) {
      Object.defineProperty(window, 'innerWidth', prevInnerWidth);
    } else {
      delete window.innerWidth;
    }
    if (prevInnerHeight) {
      Object.defineProperty(window, 'innerHeight', prevInnerHeight);
    } else {
      delete window.innerHeight;
    }
    rectSpy.mockRestore();
  }
});
