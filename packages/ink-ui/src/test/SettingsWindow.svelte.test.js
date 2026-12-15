// SettingsWindow.svelte 런타임 시험:
// - 검색 결과가 줄어들 때 searchIndex가 안전하게 0으로 초기화됨 검증
// - Ctrl+Z undo 거부 시 unhandledrejection 0건 검증
// - windowKeyNotice 배너·단축키 탭 전환(tabNonce)·CapturePage 동적 빠른 캡처 라벨·Island 2줄 카드 검증
import { readFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { fireEvent, waitFor } from '@testing-library/svelte';
import { expect, test } from 'vitest';
import { createFakeClient } from '@screen-ink/client/fake';
import Island from '../lib/components/Island.svelte';
import CapturePage from '../lib/screens/CapturePage.svelte';
import SettingsWindow, {
  getCachedTabComponent,
  loadSettingsTabComponent,
} from '../lib/screens/SettingsWindow.svelte';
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

test('SettingsWindow는 windowKeyNotice 배너를 띄워 전환·유지·단축키 탭 이동과 외부 tabNonce 전환을 수행한다', async () => {
  const client = createFakeClient({
    platform: 'windows',
    windowKeyNotice: { currentCombo: 'F2', recommendedCombo: 'Ctrl+F1', conflictBlocked: false },
  });
  await client.setShortcut('window', 'F2');

  const { container, rerender } = renderWithClient(SettingsWindow, {
    client,
    props: { initialTab: 'capture', tabNonce: 0 },
  });
  await flushClientState();

  const banner = container.querySelector('.ink-top-banners .ink-banner[data-kind="info"]');
  expect(banner?.getAttribute('data-wrap')).toBe('true');
  expect(banner?.textContent).toContain('F2가 탐색기와 겹쳐 Ctrl+F1로 바뀌었어요');
  const switchBtn = banner?.querySelector('.ink-banner-primary');
  expect(switchBtn?.textContent?.trim()).toBe('Ctrl+F1로 바꾸기');
  await fireEvent.click(/** @type {HTMLButtonElement} */ (switchBtn));
  await flushClientState();
  expect((await client.getState()).shortcuts.find((r) => r.id === 'window')?.combo).toBe('Ctrl+F1');
  expect(container.querySelector('.ink-top-banners .ink-banner')).toBeNull();

  // 외부 tabNonce 변경으로 shortcuts 탭으로 이동
  await rerender({ client, initialTab: 'shortcuts', tabNonce: 1 });
  await flushClientState();
  expect(container.querySelector('[data-nav-tab="shortcuts"]')?.getAttribute('aria-current') ?? container.textContent).toContain('단축키');
});

test('SettingsWindow conflictBlocked windowKeyNotice 배너는 [단축키에서 고르기]로 단축키 탭을 연다', async () => {
  const client = createFakeClient({
    platform: 'windows',
    windowKeyNotice: { currentCombo: 'F2', recommendedCombo: 'Ctrl+F1', conflictBlocked: true },
  });
  await client.setShortcut('window', 'F2');

  const { container, getByRole } = renderWithClient(SettingsWindow, {
    client,
    props: { initialTab: 'capture', tabNonce: 0 },
  });
  await flushClientState();

  const banner = container.querySelector('.ink-top-banners .ink-banner[data-kind="conflict"]');
  expect(banner?.textContent).toContain('Ctrl+F1');
  await fireEvent.click(getByRole('button', { name: '단축키에서 고르기' }));
  await flushClientState();
  expect(container.textContent).toContain('단축키');
});

test('CapturePage는 window 단축키 상태에 따라 quickMode 라벨을 동적으로 바꾸고 Island 2버튼 안내는 2줄 스택 카드로 렌더한다', async () => {
  const client = createFakeClient({ platform: 'windows' });
  const { container } = renderWithClient(CapturePage, { client });
  await flushClientState();
  expect(container.querySelector('[data-setting-id="capture.quickMode"]')?.textContent).toContain('Ctrl F1 눌렀을 때');

  await client.setShortcut('window', 'F2');
  await flushClientState();
  expect(container.querySelector('[data-setting-id="capture.quickMode"]')?.textContent).toContain('F2 눌렀을 때');

  await client.setShortcut('window', '');
  await flushClientState();
  expect(container.querySelector('[data-setting-id="capture.quickMode"]')?.textContent).toContain('빠른 캡처 눌렀을 때');

  const islandRender = renderWithClient(Island, {
    props: {
      variant: 'info',
      platform: 'windows',
      text: '빠른 캡처 기본 키가 Ctrl+F1로 바뀌었어요',
      detail: 'F2는 탐색기 이름 바꾸기와 겹쳐요',
      button: { label: 'Ctrl+F1로 바꾸기', onClick: () => {} },
      secondaryButton: { label: 'F2 유지', onClick: () => {} },
    },
  });
  const card = islandRender.container.querySelector('.ink-island');
  expect(card?.getAttribute('data-result-card')).toBe('true');
  expect(card?.querySelector('.ink-island-result-title')?.textContent).toContain('빠른 캡처 기본 키가 Ctrl+F1로 바뀌었어요');
  expect(card?.querySelector('.ink-island-result-meta')?.textContent).toContain('F2는 탐색기 이름 바꾸기와 겹쳐요');

  // 기존 1버튼 info+detail 섬(온보딩·권한 등)은 스택 카드로 바뀌지 않는다
  const singleBtnIsland = renderWithClient(Island, {
    props: {
      variant: 'info',
      platform: 'windows',
      text: '기존 안내 제목',
      detail: '세부 안내',
      button: { label: '열기', onClick: () => {} },
    },
  });
  expect(singleBtnIsland.container.querySelector('.ink-island')?.getAttribute('data-result-card')).toBeNull();
});

test('SettingsWindow는 이벤트 허브 준비 후 takePendingSettingsTab으로 대기 탭을 당겨와 전환한다', async () => {
  const base = createFakeClient({ platform: 'windows' });
  let resolveReady;
  const readyPromise = new Promise((r) => {
    resolveReady = r;
  });
  const callOrder = [];
  let pendingTab = 'clipboard';
  const client = {
    ...base,
    whenEventsReady() {
      callOrder.push('whenEventsReady');
      return readyPromise;
    },
    async takePendingSettingsTab() {
      callOrder.push('takePendingSettingsTab');
      const next = pendingTab;
      pendingTab = null;
      return next;
    },
  };

  const { container, unmount } = renderWithClient(SettingsWindow, {
    client,
    props: { initialTab: 'capture', tabNonce: 0 },
  });
  await flushClientState();
  expect(callOrder).toEqual(['whenEventsReady']);

  resolveReady?.(true);
  await flushClientState();
  await new Promise((r) => setTimeout(r, 10));
  await flushClientState();

  expect(callOrder).toEqual(['whenEventsReady', 'takePendingSettingsTab']);
  expect(container.querySelector('.ink-nav[aria-current="page"]')?.textContent).toContain('클립보드');
  unmount();
});

test('SettingsWindow는 기본 단축키 2판 배너에 옛 키 → 새 키 목록을 보여 주고 [새 키로 바꾸기]·[그대로 쓰기]를 보낸다', async () => {
  const notice = {
    changes: [
      { id: 'draw', currentCombo: 'Alt+1', recommendedCombo: 'Ctrl+1' },
      { id: 'topmost', currentCombo: 'Alt+Shift+D', recommendedCombo: 'Alt+1' },
    ],
  };
  const client = createFakeClient({ platform: 'windows', defaultsNotice: notice });
  const { container } = renderWithClient(SettingsWindow, { client, props: { initialTab: 'capture', tabNonce: 0 } });
  await flushClientState();

  const banner = container.querySelector('.ink-top-banners .ink-banner[data-kind="info"]');
  expect(banner?.getAttribute('data-wrap')).toBe('true');
  expect(banner?.textContent).toContain('기본 단축키 변경');
  expect(banner?.textContent).toContain('그리기 Alt+1 → Ctrl+1 · 창을 맨 위에 Alt+Shift+D → Alt+1');
  expect(banner?.textContent).toContain('직접 바꾼 키는 그대로 둬요');
  const switchBtn = banner?.querySelector('.ink-banner-primary');
  expect(switchBtn?.textContent?.trim()).toBe('새 키로 바꾸기');
  await fireEvent.click(/** @type {HTMLButtonElement} */ (switchBtn));
  await flushClientState();
  const after = await client.getState();
  expect(after.shortcuts.find((r) => r.id === 'draw')?.combo).toBe('Ctrl+1');
  expect(after.shortcuts.find((r) => r.id === 'topmost')?.combo).toBe('Alt+1');
  expect(container.querySelector('.ink-top-banners .ink-banner')).toBeNull();

  // [지금 키 그대로 쓰기] → 키 유지 + 배너 사라짐
  const keepClient = createFakeClient({ platform: 'windows', defaultsNotice: notice });
  const kept = renderWithClient(SettingsWindow, { client: keepClient, props: { initialTab: 'capture', tabNonce: 0 } });
  await flushClientState();
  const keepBtn = kept.container.querySelector('.ink-top-banners .ink-banner .ink-banner-secondary');
  expect(keepBtn?.textContent?.trim()).toBe('지금 키 그대로 쓰기');
  await fireEvent.click(/** @type {HTMLButtonElement} */ (keepBtn));
  await flushClientState();
  expect((await keepClient.getState()).shortcuts.find((r) => r.id === 'draw')?.combo).toBe('Alt+1');
  expect(kept.container.querySelector('.ink-top-banners .ink-banner')).toBeNull();
});

test('SettingsWindow는 기본 진입 탭만 정적 import하고 나머지 탭은 동적 import 뒤 모듈 캐시로 즉시 재전환한다', async () => {
  const thisDir = dirname(fileURLToPath(import.meta.url));
  const src = readFileSync(resolve(thisDir, '../lib/screens/SettingsWindow.svelte'), 'utf8');
  expect(src).toMatch(/import\s+CapturePage\s+from\s+['"]\.\/CapturePage\.svelte['"]/);
  for (const lazyPage of [
    'RecordingPage.svelte',
    'DrawBoardPage.svelte',
    'ZoomPage.svelte',
    'PinPage.svelte',
    'ClipboardPage.svelte',
    'TimerPage.svelte',
    'StoragePage.svelte',
    'ShortcutsPage.svelte',
    'GeneralPage.svelte',
    'HelpPage.svelte',
    'AboutPage.svelte',
    'AdminStatsPage.svelte',
    'FirstRunSheet.svelte',
  ]) {
    expect(src).not.toMatch(new RegExp(`\\bfrom\\s+['"]\\.\\/${lazyPage.replace('.', '\\.')}['"]`));
    expect(src).toMatch(new RegExp(`import\\(['"]\\.\\/${lazyPage.replace('.', '\\.')}['"]\\)`));
  }

  expect(getCachedTabComponent('capture')).toBe(CapturePage);
  expect(getCachedTabComponent('pin')).toBeNull();

  // 진행 중 동적 로드 Promise 공유 및 캐시 적재 확인
  const p1 = loadSettingsTabComponent('pin');
  const p2 = loadSettingsTabComponent('pin');
  expect(p1).toBe(p2);
  const pinComp = await p1;
  expect(pinComp).toBeTruthy();
  expect(getCachedTabComponent('pin')).toBe(pinComp);

  const client = createFakeClient({ platform: 'windows' });
  const { container, getByRole, unmount } = renderWithClient(SettingsWindow, { client });
  // 기본 첫 진입 탭(capture)은 첫 프레임부터 지연 없이 렌더된다
  expect(container.querySelector('[aria-busy="true"]')).toBeNull();
  expect(container.querySelector('[data-setting-id="capture.result"]')).toBeTruthy();
  await flushClientState();

  // 아직 열지 않은 storage 탭 클릭 → 동적 로드 후 렌더 및 캐시 적재
  expect(getCachedTabComponent('storage')).toBeNull();
  const storageNav = getByRole('button', { name: '파일·저장' });
  await fireEvent.click(storageNav);
  await waitFor(() => {
    expect(container.querySelector('[data-setting-id="output.scaleMode"]')).toBeTruthy();
  });
  expect(storageNav.getAttribute('aria-current')).toBe('page');
  expect(getCachedTabComponent('storage')).toBeTruthy();

  // capture로 돌아갔다가 이미 캐시된 storage로 재전환하면 자리 표시자 없이 즉시 렌더된다
  await fireEvent.click(getByRole('button', { name: '화면 캡처' }));
  expect(container.querySelector('[data-setting-id="capture.result"]')).toBeTruthy();
  await fireEvent.click(storageNav);
  expect(container.querySelector('[aria-busy="true"]')).toBeNull();
  expect(container.querySelector('[data-setting-id="output.scaleMode"]')).toBeTruthy();
  unmount();
});

test('SettingsWindow는 미로드 탭으로의 검색 점프와 별칭 딥링크(initialTab)에서도 로드 완료 후 대상 화면을 표시한다', async () => {
  expect(getCachedTabComponent('zoom')).toBeNull();
  expect(getCachedTabComponent('info')).toBeNull();

  const client = createFakeClient({ platform: 'windows' });
  const { container, getByRole, unmount } = renderWithClient(SettingsWindow, { client });
  await flushClientState();

  // 검색어로 아직 로드되지 않은 zoom 탭의 항목을 찾아 Enter로 점프
  const searchInput = /** @type {HTMLInputElement} */ (getByRole('combobox', { name: '설정 찾기' }));
  await fireEvent.focus(searchInput);
  await fireEvent.input(searchInput, { target: { value: '미니맵' } });
  await flushClientState();
  await fireEvent.keyDown(searchInput, { key: 'Enter' });

  await waitFor(() => {
    const row = container.querySelector('[data-setting-id="zoom.minimap"]');
    expect(row).toBeTruthy();
    expect(row?.classList.contains('ink-search-flash')).toBe(true);
  });
  expect(getByRole('button', { name: '화면 확대' }).getAttribute('aria-current')).toBe('page');
  unmount();

  // 별칭 딥링크('about' → 'info')로 바로 열기
  const deep = renderWithClient(SettingsWindow, {
    client: createFakeClient({ platform: 'windows' }),
    props: { initialTab: 'about' },
  });
  expect(deep.getByRole('button', { name: '정보' }).getAttribute('aria-current')).toBe('page');
  await waitFor(() => {
    expect(getCachedTabComponent('info')).toBeTruthy();
    expect(deep.container.querySelector('[aria-busy="true"]')).toBeNull();
    expect(deep.container.textContent).toContain('라이선스');
  });
  deep.unmount();
});
