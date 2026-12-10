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

  await fireEvent.click(/** @type {HTMLElement} */ (cells[0].querySelector('.vault-cell-main')));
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

  await fireEvent.click(/** @type {HTMLElement} */ (sheetCells[0].querySelector('.vault-cell-main')));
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
  await fireEvent.contextMenu(
    /** @type {HTMLElement} */ (unpinnedCell.querySelector('.vault-cell-main')),
    { clientX: 120, clientY: 160 },
  );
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

test('ClipboardPage는 Group 안 설정 Row(enabled, maxItems, retention, excludedApps)를 갱신하고 maxBytes를 제거한다', async () => {
  const { client, calls } = createSpiedVaultClient();
  const { container } = renderWithClient(ClipboardPage, { client });
  await flushClientState();

  expect(container.querySelector('[data-setting-id="clipboard.maxBytes"]')).toBeNull();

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

test('ClipboardPage는 카드 안 잠금 버튼 포커스 후 Enter 시 복사하지 않고 잠금 토글을 방해하지 않는다', async () => {
  const { client, calls } = createSpiedVaultClient();
  const { container } = renderWithClient(ClipboardPage, { client });
  await flushClientState();

  const firstCell = container.querySelector('.vault-grid-3x3 .vault-cell:not(.is-placeholder)');
  expect(firstCell).toBeTruthy();
  const lockBtn = /** @type {HTMLButtonElement} */ (
    firstCell?.querySelector('.vault-cell-actions button[aria-label*="고정"]')
  );
  expect(lockBtn).toBeTruthy();
  lockBtn.focus();

  await fireEvent.keyDown(lockBtn, { key: 'Enter' });
  await flushClientState();
  expect(calls.vaultCopy.length).toBe(0);

  await fireEvent.click(lockBtn);
  await flushClientState();
  expect(calls.vaultTogglePin.length).toBe(1);
  expect(calls.vaultCopy.length).toBe(0);
});

test('ClipboardPage는 전체 보기 모달에서 우클릭 메뉴가 열렸을 때 Esc로 메뉴만 닫고 모달은 유지한다', async () => {
  const { client } = createSpiedVaultClient();
  const { container } = renderWithClient(ClipboardPage, { client });
  await flushClientState();

  const viewAllBtn = Array.from(container.querySelectorAll('.vault-pager-actions button')).find((b) =>
    b.textContent?.includes('전체 보기'),
  );
  expect(viewAllBtn).toBeTruthy();
  await fireEvent.click(/** @type {HTMLButtonElement} */ (viewAllBtn));
  await flushClientState();

  const sheetCell = /** @type {HTMLElement} */ (
    document.body.querySelector('.vault-all-sheet .vault-all-cell:not(.is-placeholder)')
  );
  expect(sheetCell).toBeTruthy();

  const sheetCellMain = /** @type {HTMLElement} */ (sheetCell.querySelector('.vault-cell-main'));
  expect(sheetCellMain).toBeTruthy();

  await fireEvent.contextMenu(sheetCellMain, { clientX: 120, clientY: 160 });
  await flushClientState();

  const menu = document.body.querySelector('.vault-ctx-menu');
  expect(menu).toBeTruthy();

  await fireEvent.keyDown(sheetCellMain, { key: 'Escape' });
  await flushClientState();
  await flushClientState();

  expect(document.body.querySelector('.vault-ctx-menu')).toBeNull();
  expect(document.body.querySelector('.vault-all-sheet')?.getAttribute('data-state')).toBe('open');

  // 메뉴가 닫힌 뒤 한 번 더 Esc를 누르면 전체 보기 모달이 닫혀야 한다
  await fireEvent.keyDown(sheetCellMain, { key: 'Escape' });
  await flushClientState();
  const closedSheet = document.body.querySelector('.vault-all-sheet');
  expect(closedSheet === null || closedSheet.getAttribute('data-state') === 'closed').toBe(true);
});

test('ClipboardPage는 storageDegraded 상태에서 세션 임시 보관 경고 배너를 표시한다', async () => {
  const { client } = createSpiedVaultClient();
  client.setVaultState?.({ storageDegraded: true });
  const { container } = renderWithClient(ClipboardPage, { client });
  await flushClientState();

  const banners = Array.from(container.querySelectorAll('.ink-banner'));
  expect(banners.some((b) => b.textContent?.includes('보관함 파일 손상이 감지되어'))).toBe(true);
});

test('ClipboardPage는 고정 항목이 있으면 상단 헤더 카운트에 일반·고정을 분리 표시한다', async () => {
  const { client } = createSpiedVaultClient();
  const snap = await client.vaultList();
  const pinnedCount = snap.entries.filter((e) => e.pinned).length;
  expect(pinnedCount).toBeGreaterThan(0);

  const { container } = renderWithClient(ClipboardPage, { client });
  await flushClientState();

  const sectionTag = container.querySelector('.ink-section-tag');
  expect(sectionTag?.textContent).toContain(`일반 ${snap.entries.length - pinnedCount} / ${snap.maxItems}`);
  expect(sectionTag?.textContent).toContain(`고정 ${pinnedCount}`);
});

test('ClipboardPage는 eye 호버 프리뷰를 띄우고 페이지 전환·스크롤 시 즉시 닫는다', async () => {
  const { client } = createSpiedVaultClient();
  const { container } = renderWithClient(ClipboardPage, { client });
  await flushClientState();

  const eyeBtn = container.querySelector('.vault-grid-3x3 .vault-mini-act.is-preview');
  expect(eyeBtn).toBeTruthy();

  await fireEvent.pointerEnter(/** @type {HTMLElement} */ (eyeBtn));
  await new Promise((r) => setTimeout(r, 200));
  await flushClientState();

  expect(container.querySelector('.vault-hover-preview')).toBeTruthy();

  const nextBtn = container.querySelector('.vault-pager-actions button[aria-label="다음 페이지"]');
  expect(nextBtn).toBeTruthy();
  await fireEvent.click(/** @type {HTMLElement} */ (nextBtn));
  await flushClientState();

  expect(container.querySelector('.vault-hover-preview')).toBeNull();

  // 다시 호버 후 본문 스크롤 시에도 즉시 닫힌다
  const eyeBtnPage2 = container.querySelector('.vault-grid-3x3 .vault-mini-act.is-preview');
  await fireEvent.pointerEnter(/** @type {HTMLElement} */ (eyeBtnPage2));
  await new Promise((r) => setTimeout(r, 200));
  await flushClientState();
  expect(container.querySelector('.vault-hover-preview')).toBeTruthy();

  const bodyEl = container.querySelector('.ink-page-body');
  await fireEvent.scroll(/** @type {HTMLElement} */ (bodyEl));
  await flushClientState();
  expect(container.querySelector('.vault-hover-preview')).toBeNull();
});

test('ClipboardPage는 대형 프리뷰 모달에서 ID 기반 삭제 이동, 색상 copyText, 카드 초점 복원을 수행한다', async () => {
  const { client, calls } = createSpiedVaultClient();
  client.setVaultState?.({
    entries: [
      { id: 'c1', kind: 'text', createdAt: 3000, updatedAt: 3000, pinned: false, bytes: 10, preview: 'first', text: 'first', truncated: false },
      { id: 'c2', kind: 'color', createdAt: 2000, updatedAt: 2000, pinned: false, bytes: 7, preview: '#FF6B2B', text: '#FF6B2B', color: { hex: '#FF6B2B', rgb: 'rgb(255, 107, 43)' }, truncated: false },
      { id: 'c3', kind: 'text', createdAt: 1000, updatedAt: 1000, pinned: false, bytes: 10, preview: 'third', text: 'third', truncated: false },
    ],
  });
  const { container } = renderWithClient(ClipboardPage, { client });
  await flushClientState();

  // 중간 항목(c2)의 eye 버튼 클릭
  const c2Eye = container.querySelector('[data-entry-id="c2"] .vault-mini-act.is-preview');
  expect(c2Eye).toBeTruthy();
  await fireEvent.click(/** @type {HTMLElement} */ (c2Eye));
  await flushClientState();

  const modal = document.body.querySelector('.vault-preview-dialog');
  expect(modal).toBeTruthy();
  expect(modal?.textContent).toContain('#FF6B2B');

  // RGB 복사 버튼 클릭 시 자기복사 가드 경로(copyText:...) 호출
  const rgbCopyBtn = Array.from(modal?.querySelectorAll('.vault-pm-copy-fmt-btn') ?? [])
    .find((b) => b.textContent?.includes('RGB'));
  expect(rgbCopyBtn).toBeTruthy();
  await fireEvent.click(/** @type {HTMLElement} */ (rgbCopyBtn));
  await flushClientState();
  expect(calls.vaultAction).toContainEqual({ id: 'c2', action: 'copyText:rgb(255, 107, 43)' });

  // 모달 내부 삭제 클릭 시 다음 ID(c3)로 이동
  const modalDeleteBtn = Array.from(modal?.querySelectorAll('.vault-pm-foot button') ?? [])
    .find((b) => b.textContent?.includes('삭제'));
  expect(modalDeleteBtn).toBeTruthy();
  await fireEvent.click(/** @type {HTMLElement} */ (modalDeleteBtn));
  await flushClientState();

  expect(calls.vaultDelete).toContain('c2');
  const nextModal = document.body.querySelector('.vault-preview-dialog');
  expect(nextModal).toBeTruthy();
  expect(nextModal?.textContent).toContain('third');

  // 모달 닫기 시 c3 카드 주 버튼으로 초점 복원
  const closeBtn = nextModal?.querySelector('.vault-pm-nav-btn[aria-label="닫기"]');
  expect(closeBtn).toBeTruthy();
  await fireEvent.click(/** @type {HTMLElement} */ (closeBtn));
  await flushClientState();
  await new Promise((r) => setTimeout(r, 20));

  const c3Main = container.querySelector('[data-entry-id="c3"] .vault-cell-main');
  expect(document.activeElement).toBe(c3Main);
});

test('ClipboardPage는 저장 경로 열기 패널 클릭 시 openDir을 호출하고 스냅샷에 파일 경로를 노출하지 않는다', async () => {
  const { client, calls } = createSpiedVaultClient();
  const snap = await client.vaultList();
  const serialized = JSON.stringify(snap);
  expect(serialized).not.toContain('clipboard-vault');
  expect(serialized).not.toContain('AppData');

  const { container } = renderWithClient(ClipboardPage, { client });
  await flushClientState();

  const dirBtn = container.querySelector('.vault-dir-panel');
  expect(dirBtn).toBeTruthy();
  expect(dirBtn?.textContent).toContain('저장 경로 열기');

  await fireEvent.click(/** @type {HTMLElement} */ (dirBtn));
  await flushClientState();

  expect(calls.vaultAction).toContainEqual({ id: '', action: 'openDir' });
});
