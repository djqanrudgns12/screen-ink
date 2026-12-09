import { fireEvent } from '@testing-library/svelte';
import { expect, test } from 'vitest';
import { createFakeClient } from '@screen-ink/client/fake';
import ClipboardPage from '../lib/screens/ClipboardPage.svelte';
import { flushClientState, renderWithClient } from './helpers.js';

function createSpiedVaultClient(opts = {}) {
  const base = createFakeClient(opts);
  const calls = {
    vaultCopy: [],
    vaultTogglePin: [],
    vaultDelete: [],
    vaultClear: [],
    vaultAction: [],
    updateSetting: [],
  };

  const client = {
    ...base,
    async vaultCopy(id, autoClose) {
      calls.vaultCopy.push({ id, autoClose });
      return base.vaultCopy(id, autoClose);
    },
    async vaultTogglePin(id) {
      calls.vaultTogglePin.push(id);
      return base.vaultTogglePin(id);
    },
    async vaultDelete(id) {
      calls.vaultDelete.push(id);
      return base.vaultDelete(id);
    },
    async vaultClear(includePinned) {
      calls.vaultClear.push(includePinned);
      return base.vaultClear(includePinned);
    },
    async vaultAction(id, action) {
      calls.vaultAction.push({ id, action });
      return base.vaultAction(id, action);
    },
    async updateSetting(path, value) {
      calls.updateSetting.push({ path, value });
      return base.updateSetting(path, value);
    },
  };

  return { client, calls };
}

test('ClipboardPage는 3×3 콘택트 시트에서 좌클릭 시 즉시 OS 클립보드에 복사하고 배지를 띄운다', async () => {
  const { client, calls } = createSpiedVaultClient();
  const { container } = renderWithClient(ClipboardPage, { client });
  await flushClientState();

  const cells = container.querySelectorAll('.vault-grid-3x3 .vault-cell:not(.is-placeholder)');
  expect(cells.length).toBe(9);

  await fireEvent.click(cells[0]);
  await flushClientState();

  expect(calls.vaultCopy.length).toBe(1);
  expect(calls.vaultCopy[0].autoClose).toBe(false);
  const copiedPill = cells[0].querySelector('.vault-copied-pill');
  expect(copiedPill).toBeTruthy();
  expect(copiedPill?.textContent).toContain('복사됨');
});

test('ClipboardPage는 페이지 슬라이드(‹/›)와 전체 보기 시트 모달을 지원한다', async () => {
  const { client, calls } = createSpiedVaultClient();
  const { container } = renderWithClient(ClipboardPage, { client });
  await flushClientState();

  const range = container.querySelector('.vault-pager-range');
  expect(range?.textContent).toContain('1–9 / 14건');

  const nextBtn = container.querySelector('button[aria-label="다음 페이지"]');
  expect(nextBtn).toBeTruthy();
  await fireEvent.click(/** @type {HTMLButtonElement} */ (nextBtn));
  await flushClientState();

  expect(container.querySelector('.vault-pager-range')?.textContent).toContain('10–14 / 14건');
  expect(container.querySelectorAll('.vault-grid-3x3 .vault-cell:not(.is-placeholder)').length).toBe(5);

  const viewAllBtn = Array.from(container.querySelectorAll('.vault-pager-actions button')).find((b) =>
    b.textContent?.includes('전체 보기'),
  );
  expect(viewAllBtn).toBeTruthy();
  await fireEvent.click(/** @type {HTMLButtonElement} */ (viewAllBtn));
  await flushClientState();

  const sheetCells = document.body.querySelectorAll('.vault-all-sheet .vault-all-cell:not(.is-placeholder)');
  expect(sheetCells.length).toBe(14);
  expect(document.body.querySelectorAll('.vault-all-sheet .vault-all-cell').length).toBe(15);

  await fireEvent.click(sheetCells[0]);
  await flushClientState();
  expect(calls.vaultCopy.length).toBe(1);
  expect(calls.vaultCopy[0].autoClose).toBe(false);
});

test('ClipboardPage는 우클릭 메뉴에서 상단 고정 잠금 토글을 호출한다', async () => {
  const { client, calls } = createSpiedVaultClient();
  const { container } = renderWithClient(ClipboardPage, { client });
  await flushClientState();

  const cells = container.querySelectorAll('.vault-grid-3x3 .vault-cell:not(.is-placeholder)');
  const unpinnedCell = Array.from(cells).find((el) => !el.classList.contains('is-pinned')) ?? cells[0];
  await fireEvent.contextMenu(unpinnedCell, { clientX: 120, clientY: 160 });
  await flushClientState();

  const menu = document.body.querySelector('.vault-ctx-menu');
  expect(menu).toBeTruthy();

  const lockItem = Array.from(menu?.querySelectorAll('.vault-ctx-item') ?? []).find(
    (b) => b.textContent?.includes('상단 고정'),
  );
  expect(lockItem).toBeTruthy();
  await fireEvent.click(/** @type {HTMLButtonElement} */ (lockItem));
  await flushClientState();

  expect(calls.vaultTogglePin.length).toBe(1);
  expect(document.body.querySelector('.vault-ctx-menu')).toBeNull();
});

test('ClipboardPage는 Group 안 설정 Row(enabled, maxItems, maxBytes, retention, excludedApps)를 갱신한다', async () => {
  const { client, calls } = createSpiedVaultClient();
  const { container } = renderWithClient(ClipboardPage, { client });
  await flushClientState();

  const enabledSwitch = container.querySelector('[data-setting-id="clipboard.enabled"] [role="switch"]');
  expect(enabledSwitch).toBeTruthy();
  await fireEvent.click(/** @type {HTMLElement} */ (enabledSwitch));
  await flushClientState();

  const max10Btn = Array.from(
    container.querySelectorAll('[data-setting-id="clipboard.maxItems"] .ink-seg-item'),
  ).find((b) => b.textContent?.trim() === '10개');
  expect(max10Btn).toBeTruthy();
  await fireEvent.click(/** @type {HTMLButtonElement} */ (max10Btn));
  await flushClientState();

  const max100MbBtn = Array.from(
    container.querySelectorAll('[data-setting-id="clipboard.maxBytes"] .ink-seg-item'),
  ).find((b) => b.textContent?.includes('100 MB'));
  expect(max100MbBtn).toBeTruthy();
  await fireEvent.click(/** @type {HTMLButtonElement} */ (max100MbBtn));
  await flushClientState();

  const retention24hBtn = Array.from(
    container.querySelectorAll('[data-setting-id="clipboard.retention"] .ink-seg-item'),
  ).find((b) => b.textContent?.includes('24시간'));
  expect(retention24hBtn).toBeTruthy();
  await fireEvent.click(/** @type {HTMLButtonElement} */ (retention24hBtn));
  await flushClientState();

  const addAppBtn = container.querySelector('[data-setting-id="clipboard.excludedApps"] button.ink-btn');
  expect(addAppBtn).toBeTruthy();
  await fireEvent.click(/** @type {HTMLButtonElement} */ (addAppBtn));
  await flushClientState();

  const appInput = container.querySelector('[data-setting-id="clipboard.excludedApps"] .ink-tag-input');
  expect(appInput).toBeTruthy();
  await fireEvent.input(/** @type {HTMLInputElement} */ (appInput), { target: { value: '1Password' } });
  await fireEvent.keyDown(/** @type {HTMLInputElement} */ (appInput), { key: 'Enter' });
  await flushClientState();

  expect(calls.updateSetting).toContainEqual({ path: 'clipboard.enabled', value: false });
  expect(calls.updateSetting).toContainEqual({ path: 'clipboard.maxItems', value: 10 });
  expect(calls.updateSetting).toContainEqual({ path: 'clipboard.maxBytes', value: 104_857_600 });
  expect(calls.updateSetting).toContainEqual({ path: 'clipboard.retention', value: '24h' });
  expect(calls.updateSetting).toContainEqual({ path: 'clipboard.excludedApps', value: ['1Password'] });
});

test('ClipboardPage는 제외 앱 입력창에서 한글 IME 조합 중 Enter로 조기 등록하지 않는다', async () => {
  const { client, calls } = createSpiedVaultClient();
  const { container } = renderWithClient(ClipboardPage, { client });
  await flushClientState();

  const addAppBtn = container.querySelector('[data-setting-id="clipboard.excludedApps"] button.ink-btn');
  expect(addAppBtn).toBeTruthy();
  await fireEvent.click(/** @type {HTMLButtonElement} */ (addAppBtn));
  await flushClientState();

  const appInput = /** @type {HTMLInputElement} */ (
    container.querySelector('[data-setting-id="clipboard.excludedApps"] .ink-tag-input')
  );
  expect(appInput).toBeTruthy();
  await fireEvent.input(appInput, { target: { value: '비밀번호앱' } });

  // IME 조합 중 Enter는 등록하지 않고 입력창을 유지해야 한다
  await fireEvent.keyDown(appInput, { key: 'Enter', isComposing: true });
  await fireEvent.keyDown(appInput, { key: 'Enter', keyCode: 229 });
  await flushClientState();

  expect(calls.updateSetting.filter((c) => c.path === 'clipboard.excludedApps')).toEqual([]);
  expect(container.querySelector('[data-setting-id="clipboard.excludedApps"] .ink-tag-input')).toBeTruthy();

  // 조합 완료 후 일반 Enter에서는 정상 등록된다
  await fireEvent.keyDown(appInput, { key: 'Enter' });
  await flushClientState();
  expect(calls.updateSetting).toContainEqual({
    path: 'clipboard.excludedApps',
    value: ['비밀번호앱'],
  });
});
