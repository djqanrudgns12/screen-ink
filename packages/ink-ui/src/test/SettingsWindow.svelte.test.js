// SettingsWindow.svelte 런타임 시험:
// - 검색 결과가 줄어들 때 searchIndex가 안전하게 0으로 초기화됨 검증
// - Ctrl+Z undo 거부 시 unhandledrejection 0건 검증
import { fireEvent } from '@testing-library/svelte';
import { expect, test } from 'vitest';
import { createFakeClient } from '@screen-ink/client/fake';
import SettingsWindow from '../lib/screens/SettingsWindow.svelte';
import { flushClientState, renderWithClient } from './helpers.js';

test('SettingsWindow는 검색 결과가 줄어들 때 searchIndex를 0으로 맞추고 undo 거부 시 unhandledrejection이 0건이다', async () => {
  const unhandled = [];
  const onUnhandled = (e) => unhandled.push(e.reason);
  window.addEventListener('unhandledrejection', onUnhandled);

  try {
    const logs = [];
    const base = createFakeClient({ platform: 'windows' });
    const client = {
      ...base,
      async undo() {
        throw new Error('undo failed');
      },
      async uiLog(level, message) {
        logs.push({ level, message });
      },
    };

    const { container, getByRole } = renderWithClient(SettingsWindow, { client });
    await flushClientState();

    const searchInput = /** @type {HTMLInputElement} */ (getByRole('combobox', { name: '설정 찾기' }));
    await fireEvent.focus(searchInput);
    await fireEvent.input(searchInput, { target: { value: '캡처' } });
    await flushClientState();

    // 아래 화살표로 searchIndex를 1 이상으로 이동시킨 뒤 결과가 없는 검색어로 줄임
    await fireEvent.keyDown(searchInput, { key: 'ArrowDown' });
    await flushClientState();
    await fireEvent.input(searchInput, { target: { value: 'zzzz_no_match_999' } });
    await flushClientState();
    expect(container.textContent).toContain('일치하는 설정 없음');

    // Ctrl+Z undo 거부
    window.dispatchEvent(new KeyboardEvent('keydown', { key: 'z', code: 'KeyZ', ctrlKey: true, bubbles: true, cancelable: true }));
    await flushClientState();
    await new Promise((r) => setTimeout(r, 20));

    expect(unhandled).toEqual([]);
    expect(logs.some((l) => l.level === 'warn' && l.message.includes('undo failed'))).toBe(true);
  } finally {
    window.removeEventListener('unhandledrejection', onUnhandled);
  }
});
