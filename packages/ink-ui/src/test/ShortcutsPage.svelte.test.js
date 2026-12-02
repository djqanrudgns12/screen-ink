// ShortcutsPage.svelte 런타임 시험:
// - setShortcut / resetShortcutGroup / savePdf 거부 시 unhandledrejection 0건, 녹화 해제, 오류 표시 및 uiLog 기록 검증
// - 키보드 fingerprint 변경 시 무한 루프 없이 fkeyDismissed 초기화 검증
import { fireEvent } from '@testing-library/svelte';
import { afterEach, expect, test, vi } from 'vitest';
import { createFakeClient } from '@screen-ink/client/fake';
import { flushClientState, renderWithClient } from './helpers.js';

vi.mock('../lib/pdf/download.js', () => ({
  exportShortcutSheetPdf: async (client) => {
    await client.savePdf(new Uint8Array([1, 2, 3]), 'shortcuts.pdf');
    return { ok: true, name: 'shortcuts.pdf' };
  },
}));

import ShortcutsPage from '../lib/screens/ShortcutsPage.svelte';

/** @type {Array<() => void>} */
const cleanups = [];
afterEach(() => {
  while (cleanups.length) cleanups.pop()?.();
});

function trackUnhandled() {
  const unhandled = [];
  const onUnhandled = (e) => unhandled.push(e.reason);
  window.addEventListener('unhandledrejection', onUnhandled);
  cleanups.push(() => window.removeEventListener('unhandledrejection', onUnhandled));
  return unhandled;
}

test('ShortcutsPage는 setShortcut 거부 시 unhandledrejection 없이 녹화를 해제하고 오류와 uiLog를 남긴다', async () => {
  const unhandled = trackUnhandled();
  const base = createFakeClient();
  const logs = [];
  const recordingEvents = [];
  const client = {
    ...base,
    async setShortcut() {
      throw new Error('ipc channel closed');
    },
    async uiLog(level, message) {
      logs.push({ level, message });
    },
  };

  const { container } = renderWithClient(ShortcutsPage, {
    client,
    props: { onRecordingChange: (v) => recordingEvents.push(v) },
  });
  await flushClientState();

  const row = container.querySelector('[data-setting-id="shortcut:region"] .ink-row-clickable');
  expect(row).toBeTruthy();
  await fireEvent.click(/** @type {HTMLElement} */ (row));
  await flushClientState();
  expect(recordingEvents.at(-1)).toBe(true);

  window.dispatchEvent(new KeyboardEvent('keydown', { key: 'F9', bubbles: true, cancelable: true }));
  await flushClientState();
  await new Promise((r) => setTimeout(r, 20));

  expect(unhandled).toEqual([]);
  expect(recordingEvents.at(-1)).toBe(false);
  expect(container.textContent).toContain('ipc channel closed');
  expect(logs.some((l) => l.level === 'warn' && l.message.includes('ipc channel closed'))).toBe(true);
});

test('ShortcutsPage는 resetShortcutGroup 및 PDF 내보내기 거부 시 unhandledrejection 없이 오류 배너를 표시한다', async () => {
  const unhandled = trackUnhandled();
  const base = createFakeClient();
  const logs = [];
  const client = {
    ...base,
    async resetShortcutGroup() {
      throw new Error('reset group rejected');
    },
    async savePdf() {
      throw new Error('pdf write denied');
    },
    async uiLog(level, message) {
      logs.push({ level, message });
    },
  };

  const { container, getAllByRole, getByRole } = renderWithClient(ShortcutsPage, { client });
  await flushClientState();

  const resetBtns = getAllByRole('button', { name: '기본값' });
  await fireEvent.click(resetBtns[0]);
  await flushClientState();
  expect(container.textContent).toContain('reset group rejected');

  const pdfBtn = getByRole('button', { name: /PDF로 받기/ });
  await fireEvent.click(pdfBtn);
  await vi.waitFor(
    () => {
      expect(container.textContent).toContain('pdf write denied');
    },
    { timeout: 10000 },
  );

  expect(unhandled).toEqual([]);
  expect(logs.filter((l) => l.level === 'warn').length).toBeGreaterThanOrEqual(2);
});

test('ShortcutsPage는 keyboard fingerprint 변경 시 오류 없이 상태를 갱신한다', async () => {
  const base = createFakeClient({
    platform: 'macos',
    state: {
      keyboard: { fingerprint: 'fp-1', fkeyStatus: 'macMediaDefault', isLogitech: false },
    },
  });
  /** @type {Array<(e: any) => void>} */
  const subs = [];
  const client = {
    ...base,
    subscribe(fn) {
      subs.push(fn);
      return () => {};
    },
  };

  const { container, getByRole } = renderWithClient(ShortcutsPage, { client });
  await flushClientState();
  expect(container.querySelector('.ink-fkey-card')).toBeTruthy();

  const dismissBtn = getByRole('button', { name: '닫기' });
  await fireEvent.click(dismissBtn);
  await flushClientState();
  expect(container.querySelector('.ink-fkey-card')).toBeNull();

  const cur = await base.getState();
  for (const fn of subs) {
    fn({
      type: 'state',
      state: {
        ...cur,
        keyboard: { fingerprint: 'fp-2', fkeyStatus: 'macMediaDefault', isLogitech: false },
      },
    });
  }
  await flushClientState();
  expect(container.querySelector('.ink-fkey-card')).toBeTruthy();
});
