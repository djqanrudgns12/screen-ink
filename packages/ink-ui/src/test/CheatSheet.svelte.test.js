// CheatSheet.svelte 런타임 시험:
// - PDF 내보내기 옵션에 fkeyStandardConfirmed가 전달됨 검증
// - exportShortcutSheetPdf 거부 시 unhandledrejection 0건, 버튼 복구, 오류 표시 및 uiLog 기록 검증
import { fireEvent } from '@testing-library/svelte';
import { afterEach, expect, test, vi } from 'vitest';
import { createFakeClient } from '@screen-ink/client/fake';
import { flushClientState, renderWithClient } from './helpers.js';

const exportPdfSpy = vi.fn(async () => ({ ok: true, name: 'test.pdf' }));

vi.mock('../lib/pdf/download.js', () => ({
  exportShortcutSheetPdf: (...args) => exportPdfSpy(...args),
}));

import CheatSheet from '../lib/screens/CheatSheet.svelte';

afterEach(() => {
  exportPdfSpy.mockReset();
  exportPdfSpy.mockImplementation(async () => ({ ok: true, name: 'test.pdf' }));
});

test('CheatSheet는 PDF 내보내기 시 keyboard.fkeyStatus에 따라 fkeyStandardConfirmed를 넘긴다', async () => {
  const client = createFakeClient({
    platform: 'macos',
    keyboard: { fingerprint: 'fp-mac', fkeyStatus: 'standardConfirmed', isLogitech: false },
  });

  const { getByRole } = renderWithClient(CheatSheet, { client, props: { open: true } });
  await flushClientState();

  await fireEvent.click(getByRole('button', { name: /PDF로 받기/ }));
  await flushClientState();

  expect(exportPdfSpy).toHaveBeenCalledTimes(1);
  expect(/** @type {any} */ (exportPdfSpy.mock.calls[0])[1]).toMatchObject({
    fkeyStandardConfirmed: true,
    os: 'macos',
  });
});

test('CheatSheet는 PDF 내보내기 실패 시 unhandledrejection 없이 오류를 표시하고 uiLog를 기록한다', async () => {
  const unhandled = [];
  const onUnhandled = (e) => unhandled.push(e.reason);
  window.addEventListener('unhandledrejection', onUnhandled);
  try {
    exportPdfSpy.mockImplementationOnce(async () => {
      throw new Error('pdf export failed');
    });
    const logs = [];
    const base = createFakeClient();
    const client = {
      ...base,
      async uiLog(level, message) {
        logs.push({ level, message });
      },
    };

    const { container, getByRole } = renderWithClient(CheatSheet, { client, props: { open: true } });
    await flushClientState();

    const btn = /** @type {HTMLButtonElement} */ (getByRole('button', { name: /PDF로 받기/ }));
    await fireEvent.click(btn);
    await flushClientState();

    expect(unhandled).toEqual([]);
    expect(btn.disabled).toBe(false);
    expect(container.textContent).toContain('pdf export failed');
    expect(logs.some((l) => l.level === 'warn' && l.message.includes('pdf export failed'))).toBe(true);
  } finally {
    window.removeEventListener('unhandledrejection', onUnhandled);
  }
});
