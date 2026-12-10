import { fireEvent } from '@testing-library/svelte';
import { expect, test } from 'vitest';
import { createFakeClient } from '@screen-ink/client/fake';
import ClipboardVaultWindow from '../lib/screens/ClipboardVaultWindow.svelte';
import { flushClientState, renderWithClient } from './helpers.js';

function createSpiedWidgetClient(extraEntries = null) {
  const base = createFakeClient();
  const calls = {
    vaultCopy: [],
    vaultAction: [],
    vaultSetBlurGuard: [],
    vaultClose: 0,
    vaultOpenSettings: 0,
  };

  const client = {
    ...base,
    async vaultList() {
      const snap = await base.vaultList();
      if (!extraEntries) return snap;
      return {
        ...snap,
        entries: [...extraEntries, ...snap.entries],
      };
    },
    async vaultCopy(id, autoClose) {
      calls.vaultCopy.push({ id, autoClose });
      return base.vaultCopy(id, autoClose);
    },
    async vaultAction(id, action) {
      calls.vaultAction.push({ id, action });
      return base.vaultAction(id, action);
    },
    async vaultSetBlurGuard(active) {
      calls.vaultSetBlurGuard.push(active);
      return base.vaultSetBlurGuard(active);
    },
    async vaultClose() {
      calls.vaultClose += 1;
      return base.vaultClose();
    },
    async vaultOpenSettings() {
      calls.vaultOpenSettings += 1;
      return base.vaultOpenSettings();
    },
  };

  return { client, calls };
}

test('ClipboardVaultWindow는 2×4 콘택트 시트, 좌클릭 복사(autoClose=true), 필터·‹ 1 / 2 › 페이징을 제공한다', async () => {
  const { client, calls } = createSpiedWidgetClient();
  const { container } = renderWithClient(ClipboardVaultWindow, { client });
  await flushClientState();

  expect(container.querySelector('.vw-pager-num')?.textContent).toContain('1 / 2');
  const cells = container.querySelectorAll('.vw-grid-2x4 .vw-cell:not(.is-placeholder)');
  expect(cells.length).toBe(8);

  await fireEvent.click(cells[0]);
  await flushClientState();
  expect(calls.vaultCopy.length).toBe(1);
  expect(calls.vaultCopy[0].autoClose).toBe(true);

  const nextBtn = container.querySelector('button[aria-label="다음 페이지"]');
  expect(nextBtn).toBeTruthy();
  await fireEvent.click(/** @type {HTMLButtonElement} */ (nextBtn));
  await flushClientState();

  expect(container.querySelector('.vw-pager-num')?.textContent).toContain('2 / 2');
  expect(container.querySelectorAll('.vw-grid-2x4 .vw-cell:not(.is-placeholder)').length).toBe(6);

  const colorTab = Array.from(container.querySelectorAll('.vw-filter-btn')).find((b) =>
    b.textContent?.trim() === '색상',
  );
  expect(colorTab).toBeTruthy();
  await fireEvent.click(/** @type {HTMLButtonElement} */ (colorTab));
  await flushClientState();

  const colorCells = container.querySelectorAll('.vw-grid-2x4 .vw-cell:not(.is-placeholder)');
  expect(colorCells.length).toBeGreaterThan(0);
  expect(colorCells.length).toBeLessThan(8);
});

test('ClipboardVaultWindow는 검색 일치 배지, XSS 안전 토큰 강조, 인라인 전문 드로어를 렌더링한다', async () => {
  const xssEntry = {
    id: 'xss-probe-1',
    kind: 'text',
    pinned: false,
    createdAt: Date.now(),
    updatedAt: Date.now(),
    byteSize: 48,
    text: '<img src=x onerror=window.__inkXssHit=1> alpha probe full text',
    preview: '<img src=x onerror=window.__inkXssHit=1> alpha probe',
    sha256: '001122334455',
    truncated: false,
  };
  const { client, calls } = createSpiedWidgetClient([xssEntry]);
  const { container } = renderWithClient(ClipboardVaultWindow, { client });
  await flushClientState();

  const searchInput = /** @type {HTMLInputElement} */ (container.querySelector('.vw-search-input'));
  expect(searchInput).toBeTruthy();

  await fireEvent.input(searchInput, { target: { value: 'alpha' } });
  await flushClientState();

  const matchChip = container.querySelector('.vw-match-chip');
  expect(matchChip?.textContent).toContain('1건');

  const drawer = container.querySelector('.vw-preview-drawer');
  expect(drawer).toBeTruthy();
  expect(drawer?.querySelector('img')).toBeNull();
  expect(/** @type {any} */ (window).__inkXssHit).toBeUndefined();
  expect(drawer?.querySelector('.is-hit')?.textContent).toBe('alpha');

  const pinBtn = Array.from(drawer?.querySelectorAll('button') ?? []).find((b) =>
    b.textContent?.includes('화면에 고정'),
  );
  expect(pinBtn).toBeTruthy();
  await fireEvent.click(/** @type {HTMLButtonElement} */ (pinBtn));
  await flushClientState();
  expect(calls.vaultAction).toContainEqual({ id: 'xss-probe-1', action: 'pinToScreen' });

  const copyBtn = Array.from(drawer?.querySelectorAll('button') ?? []).find((b) =>
    b.textContent?.includes('복사'),
  );
  expect(copyBtn).toBeTruthy();
  await fireEvent.click(/** @type {HTMLButtonElement} */ (copyBtn));
  await flushClientState();
  expect(calls.vaultCopy).toContainEqual({ id: 'xss-probe-1', autoClose: true });
});

test('ClipboardVaultWindow는 우클릭 Blur Guard와 Esc 3단계 닫힘 계층을 지킨다', async () => {
  const { client, calls } = createSpiedWidgetClient();
  const { container } = renderWithClient(ClipboardVaultWindow, { client });
  await flushClientState();

  const firstCell = container.querySelector('.vw-grid-2x4 .vw-cell:not(.is-placeholder)');
  expect(firstCell).toBeTruthy();

  await fireEvent.contextMenu(/** @type {HTMLElement} */ (firstCell), { clientX: 80, clientY: 90 });
  await flushClientState();

  expect(calls.vaultSetBlurGuard).toEqual([true]);
  expect(container.querySelector('.vw-ctx-menu')).toBeTruthy();

  // 1단계 Esc: 우클릭 메뉴만 닫고 검색/창은 유지
  await fireEvent.keyDown(window, { key: 'Escape' });
  await flushClientState();
  expect(container.querySelector('.vw-ctx-menu')).toBeNull();
  expect(calls.vaultSetBlurGuard).toEqual([true, false]);
  expect(calls.vaultClose).toBe(0);

  // 검색어 입력 후 2단계 Esc: 검색어만 지우고 창은 유지
  const searchInput = /** @type {HTMLInputElement} */ (container.querySelector('.vw-search-input'));
  await fireEvent.input(searchInput, { target: { value: 'hello' } });
  await flushClientState();
  expect(searchInput.value).toBe('hello');

  await fireEvent.keyDown(window, { key: 'Escape' });
  await flushClientState();
  expect(searchInput.value).toBe('');
  expect(calls.vaultClose).toBe(0);

  // 3단계 Esc: 메뉴도 검색어도 없으면 창 닫기 요청
  await fireEvent.keyDown(window, { key: 'Escape' });
  await flushClientState();
  expect(calls.vaultClose).toBe(1);
});

test('ClipboardVaultWindow는 검색어가 비어 있으면 검색 칸 포커스 중에도 1~8을 즉시 복사하고, 검색어 입력 중에는 숫자를 검색어로 둔다', async () => {
  const { client, calls } = createSpiedWidgetClient();
  const { container } = renderWithClient(ClipboardVaultWindow, { client });
  await flushClientState();

  const searchInput = /** @type {HTMLInputElement} */ (container.querySelector('.vw-search-input'));
  searchInput.focus();
  await fireEvent.input(searchInput, { target: { value: 'a' } });
  await flushClientState();
  await fireEvent.keyDown(window, { key: '2' });
  await flushClientState();
  expect(calls.vaultCopy.length).toBe(0);

  await fireEvent.input(searchInput, { target: { value: '' } });
  await flushClientState();
  searchInput.focus();
  await fireEvent.keyDown(window, { key: '2' });
  await flushClientState();
  expect(calls.vaultCopy.length).toBe(1);
  expect(calls.vaultCopy[0].autoClose).toBe(true);
});

test('ClipboardVaultWindow는 한글 IME 조합 중 Enter·Escape로 복사하거나 닫지 않는다', async () => {
  const { client, calls } = createSpiedWidgetClient();
  const { container } = renderWithClient(ClipboardVaultWindow, { client });
  await flushClientState();

  const searchInput = /** @type {HTMLInputElement} */ (container.querySelector('.vw-search-input'));
  expect(searchInput).toBeTruthy();
  searchInput.focus();
  await fireEvent.input(searchInput, { target: { value: '한글' } });
  await flushClientState();

  // isComposing=true 상태에서 Enter·Escape는 복사·검색 초기화·창 닫기를 실행하면 안 된다
  await fireEvent.keyDown(searchInput, { key: 'Enter', isComposing: true });
  await fireEvent.keyDown(searchInput, { key: 'Escape', isComposing: true });
  // 구형 웹뷰/IME의 keyCode=229 신호에서도 동일하게 무시한다
  await fireEvent.keyDown(searchInput, { key: 'Enter', keyCode: 229 });
  await fireEvent.keyDown(searchInput, { key: 'Escape', keyCode: 229 });
  await flushClientState();

  expect(calls.vaultCopy.length).toBe(0);
  expect(calls.vaultClose).toBe(0);
  expect(searchInput.value).toBe('한글');
});

test('ClipboardVaultWindow는 .vw-cell 포커스 상태에서 Enter 시 복사를 1회만 실행한다', async () => {
  const { client, calls } = createSpiedWidgetClient();
  const { container } = renderWithClient(ClipboardVaultWindow, { client });
  await flushClientState();

  const firstCell = /** @type {HTMLElement} */ (
    container.querySelector('.vw-grid-2x4 .vw-cell:not(.is-placeholder)')
  );
  expect(firstCell).toBeTruthy();
  firstCell.focus();

  await fireEvent.keyDown(firstCell, { key: 'Enter' });
  await flushClientState();

  expect(calls.vaultCopy.length).toBe(1);
});

test('ClipboardVaultWindow는 storageDegraded 상태에서 상단 경고 띠를 표시한다', async () => {
  const { client } = createSpiedWidgetClient();
  client.setVaultState?.({ storageDegraded: true });
  const { container } = renderWithClient(ClipboardVaultWindow, { client });
  await flushClientState();

  const notice = container.querySelector('.vw-notice.is-warn');
  expect(notice?.textContent).toContain('보관함 파일 손상이 감지되어');
});
