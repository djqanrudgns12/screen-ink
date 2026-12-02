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

test('ShortcutsPage는 readonly일 때 단축키 녹화·그룹 초기화·추천 묶음 적용·F키 왼손 묶음 전환 저장 요청을 모두 막는다', async () => {
  const base = createFakeClient({
    platform: 'macos',
    keyboard: { fingerprint: 'fp-ro', fkeyStatus: 'macMediaDefault', isLogitech: false },
  });
  let setCalls = 0;
  let resetGroupCalls = 0;
  let undoCalls = 0;
  const recordingEvents = [];
  const client = {
    ...base,
    async getState() {
      const s = await base.getState();
      return {
        ...s,
        readonly: true,
      };
    },
    async previewShortcut() {
      return { status: 'ok', reason: '' };
    },
    async setShortcut(id, combo) {
      setCalls += 1;
      return base.setShortcut(id, combo);
    },
    async resetShortcutGroup(groupId) {
      resetGroupCalls += 1;
      return base.resetShortcutGroup(groupId);
    },
    async undo(steps) {
      undoCalls += 1;
      return base.undo(steps);
    },
  };

  const { container, getAllByRole, getByRole } = renderWithClient(ShortcutsPage, {
    client,
    props: { onRecordingChange: (v) => recordingEvents.push(v) },
  });
  await flushClientState();

  // 1) 단축키 행이 클릭 가능한 녹화 대상으로 열리지 않는다
  expect(container.querySelectorAll('.ink-row-clickable').length).toBe(0);
  const regionRow = container.querySelector('[data-setting-id="shortcut:region"] .ink-row');
  expect(regionRow).toBeTruthy();
  await fireEvent.click(/** @type {HTMLElement} */ (regionRow));
  await flushClientState();
  expect(recordingEvents.every((v) => v === false)).toBe(true);

  // 2) 그룹 [기본값] 버튼이 모두 비활성화된다
  const resetBtns = /** @type {HTMLButtonElement[]} */ (getAllByRole('button', { name: '기본값' }));
  expect(resetBtns.length).toBeGreaterThan(0);
  for (const btn of resetBtns) {
    expect(btn.disabled).toBe(true);
    btn.click();
  }
  await flushClientState();
  expect(resetGroupCalls).toBe(0);

  // 3) 추천 묶음 적용 버튼이 비활성화된다
  const leftPreset = /** @type {HTMLButtonElement | null} */ (container.querySelector('[data-preset="lefthand"]'));
  expect(leftPreset).toBeTruthy();
  await fireEvent.click(/** @type {HTMLButtonElement} */ (leftPreset));
  await flushClientState();
  const applyBtn = /** @type {HTMLButtonElement} */ (getByRole('button', { name: '적용' }));
  expect(applyBtn.disabled).toBe(true);
  applyBtn.click();
  await flushClientState();
  expect(setCalls).toBe(0);

  // 4) FKeyVerifyCard 실패 상태에서 왼손 묶음 전환 버튼이 비활성화된다
  const fkeyTestBtn = getByRole('button', { name: /눌러 확인/ });
  await fireEvent.click(fkeyTestBtn);
  await flushClientState();
  const otherBtn = getByRole('button', { name: '다른 기능 실행됨' });
  await fireEvent.click(otherBtn);
  await flushClientState();
  const switchPresetBtn = /** @type {HTMLButtonElement} */ (getByRole('button', { name: 'Fn 없이 쓰는 키로 바꾸기' }));
  expect(switchPresetBtn.disabled).toBe(true);
  switchPresetBtn.click();
  await flushClientState();
  expect(setCalls).toBe(0);
  expect(undoCalls).toBe(0);
});

test('ShortcutsPage는 PDF 내보내기가 빈 메시지로 거부될 때 file.pdf.failed 문구를 표시한다', async () => {
  const base = createFakeClient();
  const client = {
    ...base,
    async savePdf() {
      throw new Error('');
    },
  };
  const { container, getByRole } = renderWithClient(ShortcutsPage, { client });
  await flushClientState();

  await fireEvent.click(getByRole('button', { name: /PDF로 받기/ }));
  await vi.waitFor(
    () => {
      expect(container.textContent).toContain('PDF를 저장하지 못했어요');
    },
    { timeout: 10000 },
  );
});
