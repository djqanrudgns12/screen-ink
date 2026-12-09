import { expect, test, vi } from 'vitest';
import { createFakeClient } from '@screen-ink/client/fake';
import TrayPopoverScreen from '../lib/screens/TrayPopoverScreen.svelte';
import { fireEvent } from '@testing-library/svelte';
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

const AVAILABLE_SNAPSHOT = Object.freeze({
  revision: 3,
  offerId: 'test:3:2.0.6:win-exe',
  actionKind: 'install',
  status: 'available',
  channel: 'win-exe',
  currentVersion: '2.0.5',
  nextVersion: '2.0.6',
});

/**
 * 업데이트 스냅샷 조회·사건을 시험이 정하도록 가짜 클라이언트를 감싼다.
 * @param {{revision: number, snapshot: any}} initial
 */
function createUpdateClient(initial) {
  const base = createFakeClient({ platform: 'windows', lang: 'ko' });
  /** @type {Set<(e: any) => void>} */
  const handlers = new Set();
  /** @type {string[]} */
  const runs = [];
  const client = {
    ...base,
    async getUpdateState() {
      return structuredClone(initial);
    },
    async whenUpdateReady() {
      return true;
    },
    subscribe(handler) {
      const off = base.subscribe(handler);
      handlers.add(handler);
      return () => {
        handlers.delete(handler);
        off();
      };
    },
    run(action, ...rest) {
      runs.push(action);
      if (String(action).startsWith('update.')) return Promise.resolve({ ok: true });
      return base.run(action, ...rest);
    },
  };
  /** @param {any} update */
  const emitUpdate = (update) => {
    for (const h of handlers) h({ type: 'update', update });
  };
  return { client, runs, emitUpdate };
}

test('available 스냅샷이면 메인 뷰 맨 위에 새 버전 줄이 보이고 누르면 업데이트 창을 연다', async () => {
  const { client, runs } = createUpdateClient({ revision: 3, snapshot: AVAILABLE_SNAPSHOT });
  const { container, findByText, getByRole } = renderWithClient(TrayPopoverScreen, { client });
  await flushClientState();

  const label = await findByText('새 버전 2.0.6');
  const row = label.closest('[data-update-line]');
  expect(row).toBeTruthy();
  const main = container.querySelector('.ink-tray-main');
  expect(main?.firstElementChild).toBe(row);
  expect(row?.getAttribute('data-self-role')).toBe('rowItem');

  const mainBtn = getByRole('menuitem', { name: /새 버전 2\.0\.6/ });
  await fireEvent.click(mainBtn);
  expect(runs.filter((a) => a === 'update.open')).toHaveLength(1);

  const chip = getByRole('button', { name: '업데이트' });
  await fireEvent.click(chip);
  expect(runs.filter((a) => a === 'update.open')).toHaveLength(2);
});

test('업데이트 스냅샷이 없으면 새 버전 줄을 그리지 않는다', async () => {
  const { client } = createUpdateClient({ revision: 0, snapshot: null });
  const { container, findByRole, queryByText } = renderWithClient(TrayPopoverScreen, { client });
  await flushClientState();
  await findByRole('menu');
  await flushClientState();
  expect(queryByText(/새 버전/)).toBeNull();
  expect(container.querySelector('[data-update-line]')).toBeNull();
});

test('update 사건으로 null 철회가 오면 새 버전 줄이 사라지고 늦게 온 옛 리비전은 무시한다', async () => {
  const { client, emitUpdate } = createUpdateClient({ revision: 3, snapshot: AVAILABLE_SNAPSHOT });
  const { container, findByText } = renderWithClient(TrayPopoverScreen, { client });
  await flushClientState();
  await findByText('새 버전 2.0.6');

  emitUpdate({ revision: 4, snapshot: null });
  await vi.waitFor(() => {
    expect(container.querySelector('[data-update-line]')).toBeNull();
  });

  // 철회 뒤에 도착한 옛 리비전 스냅샷은 줄을 되살리지 않는다.
  emitUpdate({ revision: 3, snapshot: AVAILABLE_SNAPSHOT });
  await flushClientState();
  expect(container.querySelector('[data-update-line]')).toBeNull();

  // 더 새 리비전의 후보는 다시 보인다(보류·미루기와 무관하게 늘 보임).
  emitUpdate({ revision: 5, snapshot: { ...AVAILABLE_SNAPSHOT, revision: 5, nextVersion: '2.0.7', status: 'ready' } });
  await findByText('새 버전 2.0.7');
});
