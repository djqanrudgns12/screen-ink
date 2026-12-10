// 기능 설정 화면 머리의 단축키 칩(PageShortcuts) 런타임 시험:
// - 여섯 기능 화면이 모두 제목 옆에 자기 단축키를 같은 모양으로 보여 준다
// - 칩을 눌러 새 키를 넣으면 단축키 탭과 같은 setShortcut으로 저장되고, 반대로 다른 곳에서 바뀐 값도 따라 바뀐다
// - Esc 취소·겹침 오류와 추천 키·읽기 전용·설정 창의 전역 키 일시 해제를 검증
import { fireEvent } from '@testing-library/svelte';
import { expect, test } from 'vitest';
import { createFakeClient } from '@screen-ink/client/fake';
import CapturePage from '../lib/screens/CapturePage.svelte';
import RecordingPage from '../lib/screens/RecordingPage.svelte';
import DrawBoardPage from '../lib/screens/DrawBoardPage.svelte';
import ZoomPage from '../lib/screens/ZoomPage.svelte';
import PinPage from '../lib/screens/PinPage.svelte';
import TimerPage from '../lib/screens/TimerPage.svelte';
import ShortcutsPage from '../lib/screens/ShortcutsPage.svelte';
import SettingsWindow from '../lib/screens/SettingsWindow.svelte';
import { flushClientState, renderWithClient } from './helpers.js';

/** @param {ParentNode} root @param {string} id */
function chip(root, id) {
  const el = root.querySelector(`.ink-page-head [data-shortcut-id="${id}"]`);
  expect(el, `머리 단축키 칩 ${id}`).toBeTruthy();
  return /** @type {HTMLButtonElement} */ (el);
}

/** @param {KeyboardEventInit} init */
function pressKey(init) {
  window.dispatchEvent(new KeyboardEvent('keydown', { bubbles: true, cancelable: true, ...init }));
}

async function settle() {
  await flushClientState();
  await new Promise((r) => setTimeout(r, 0));
  await flushClientState();
}

/** @param {any} client @param {string} id */
async function comboOf(client, id) {
  const s = await client.getState();
  return s.shortcuts.find((/** @type {any} */ r) => r.id === id)?.combo ?? '';
}

test('여섯 기능 화면 모두 제목 옆에 자기 단축키 칩을 보여 준다', async () => {
  const pages = [
    [CapturePage, ['region', 'window']],
    [RecordingPage, ['record']],
    [DrawBoardPage, ['draw', 'board']],
    [ZoomPage, ['zoom']],
    [PinPage, ['pin', 'pinToggle']],
    [TimerPage, ['timer']],
  ];
  for (const [Page, ids] of pages) {
    const client = createFakeClient({ platform: 'windows' });
    const { container, unmount } = renderWithClient(/** @type {any} */ (Page), { client });
    await settle();
    const group = container.querySelector('.ink-page-head .ink-page-title-row .ink-page-sc');
    expect(group, '제목 줄 안의 단축키 묶음').toBeTruthy();
    const shown = [...container.querySelectorAll('.ink-page-head [data-shortcut-id]')].map((el) =>
      el.getAttribute('data-shortcut-id'),
    );
    expect(shown).toEqual(ids);
    for (const id of /** @type {string[]} */ (ids)) {
      const combo = await comboOf(client, id);
      expect(combo).not.toBe('');
      expect(chip(container, id).querySelector('.ink-keycaps')).toBeTruthy();
    }
    // 둘 이상이면 칩마다 이름을 붙여 구분한다.
    expect(container.querySelectorAll('.ink-page-head .ink-page-sc-name').length).toBe(ids.length > 1 ? ids.length : 0);
    unmount();
  }
});

test('타이머 화면에서 칩을 눌러 바꾼 키가 단축키 탭과 같은 값으로 저장되고, 다른 곳에서 바꾼 값도 따라온다', async () => {
  const client = createFakeClient({ platform: 'windows' });
  /** @type {Array<[string, string]>} */
  const calls = [];
  const spy = {
    ...client,
    async setShortcut(/** @type {string} */ id, /** @type {string} */ combo) {
      calls.push([id, combo]);
      return client.setShortcut(id, combo);
    },
  };
  /** @type {boolean[]} */
  const recording = [];
  const { container } = renderWithClient(TimerPage, {
    client: /** @type {any} */ (spy),
    props: { onShortcutRecordingChange: (/** @type {boolean} */ v) => recording.push(v) },
  });
  await settle();

  expect(await comboOf(client, 'timer')).toBe('Ctrl+3');
  expect(chip(container, 'timer').getAttribute('aria-label')).toContain('Ctrl 3');

  await fireEvent.click(chip(container, 'timer'));
  await settle();
  expect(recording.at(-1)).toBe(true);
  expect(chip(container, 'timer').getAttribute('aria-pressed')).toBe('true');
  expect(container.querySelector('.ink-page-sc-pop')).toBeTruthy();

  pressKey({ key: '9', code: 'Digit9', altKey: true, shiftKey: true });
  await settle();

  expect(calls).toEqual([['timer', 'Alt+Shift+9']]);
  expect(await comboOf(client, 'timer')).toBe('Alt+Shift+9');
  expect(chip(container, 'timer').getAttribute('aria-label')).toContain('Alt Shift 9');
  expect(chip(container, 'timer').getAttribute('aria-pressed')).toBe('false');
  expect(recording.at(-1)).toBe(false);
  expect(container.querySelector('.ink-page-sc-pop')).toBeNull();

  // 단축키 탭도 같은 값을 보여 준다.
  const tab = renderWithClient(ShortcutsPage, { client });
  await settle();
  const row = tab.container.querySelector('[data-setting-id="shortcut:timer"]');
  expect(row?.textContent).toContain('Shift');
  expect(row?.textContent).toContain('9');

  // 반대로 다른 곳(단축키 탭)에서 바꾸면 타이머 화면 머리도 바뀐다.
  await client.setShortcut('timer', 'Ctrl+Alt+T');
  await settle();
  expect(chip(container, 'timer').getAttribute('aria-label')).toContain('Ctrl Alt T');
});

test('Esc는 저장 없이 입력을 끝내고, 바깥을 눌러도 입력이 풀린다', async () => {
  const client = createFakeClient({ platform: 'windows' });
  let calls = 0;
  const spy = {
    ...client,
    async setShortcut(/** @type {string} */ id, /** @type {string} */ combo) {
      calls += 1;
      return client.setShortcut(id, combo);
    },
  };
  const { container } = renderWithClient(ZoomPage, { client: /** @type {any} */ (spy) });
  await settle();

  await fireEvent.click(chip(container, 'zoom'));
  await settle();
  pressKey({ key: 'Escape', code: 'Escape' });
  await settle();
  expect(calls).toBe(0);
  expect(chip(container, 'zoom').getAttribute('aria-pressed')).toBe('false');
  expect(container.querySelector('.ink-page-sc-pop')).toBeNull();

  await fireEvent.click(chip(container, 'zoom'));
  await settle();
  expect(chip(container, 'zoom').getAttribute('aria-pressed')).toBe('true');
  await fireEvent.pointerDown(document.body);
  await settle();
  expect(chip(container, 'zoom').getAttribute('aria-pressed')).toBe('false');
  pressKey({ key: '7', code: 'Digit7', altKey: true });
  await settle();
  expect(calls).toBe(0);
  expect(await comboOf(client, 'zoom')).toBe('Ctrl+2');
});

test('다른 기능과 겹치는 키는 거절 사유와 추천 키를 보여 주고, 추천 키를 누르면 저장한다', async () => {
  const client = createFakeClient({ platform: 'windows' });
  const { container } = renderWithClient(PinPage, { client });
  await settle();

  await fireEvent.click(chip(container, 'pinToggle'));
  await settle();
  // Alt+3은 '클립보드 붙이기'가 이미 쓰는 키다.
  pressKey({ key: '3', code: 'Digit3', altKey: true });
  await settle();

  expect(await comboOf(client, 'pinToggle')).toBe('Alt+4');
  const pop = container.querySelector('.ink-page-sc-pop');
  expect(pop?.getAttribute('role')).toBe('alert');
  expect(pop?.querySelector('.ink-page-sc-error')?.textContent).toBeTruthy();
  expect(chip(container, 'pinToggle').getAttribute('aria-pressed')).toBe('true');

  const suggestion = /** @type {HTMLButtonElement | null} */ (pop?.querySelector('.ink-page-sc-suggest-chip') ?? null);
  expect(suggestion).toBeTruthy();
  await fireEvent.click(/** @type {HTMLButtonElement} */ (suggestion));
  await settle();

  const saved = await comboOf(client, 'pinToggle');
  expect(saved).not.toBe('Alt+4');
  expect(saved).not.toBe('');
  expect(container.querySelector('.ink-page-sc-pop')).toBeNull();
});

test('Backspace는 단축키를 비우고, 빈 칩은 "비움"을 보여 준다', async () => {
  const client = createFakeClient({ platform: 'windows' });
  const { container } = renderWithClient(RecordingPage, { client });
  await settle();

  await fireEvent.click(chip(container, 'record'));
  await settle();
  pressKey({ key: 'Backspace', code: 'Backspace' });
  await settle();

  expect(await comboOf(client, 'record')).toBe('');
  expect(chip(container, 'record').querySelector('.ink-keycaps')).toBeNull();
  expect(chip(container, 'record').querySelector('.ink-page-sc-empty')?.textContent).toBeTruthy();
});

test('읽기 전용이면 칩은 보이지만 눌러도 입력이 시작되지 않는다', async () => {
  const base = createFakeClient({ platform: 'windows' });
  let calls = 0;
  const client = {
    ...base,
    async getState() {
      return { ...(await base.getState()), readonly: true };
    },
    async setShortcut(/** @type {string} */ id, /** @type {string} */ combo) {
      calls += 1;
      return base.setShortcut(id, combo);
    },
  };
  const { container } = renderWithClient(TimerPage, { client: /** @type {any} */ (client) });
  await settle();

  const c = chip(container, 'timer');
  expect(c.disabled).toBe(true);
  await fireEvent.click(c);
  pressKey({ key: '9', code: 'Digit9', altKey: true });
  await settle();
  expect(calls).toBe(0);
  expect(c.getAttribute('aria-pressed')).toBe('false');
});

test('설정 창에서 기능 화면 칩으로 입력하는 동안 전역 키를 잠시 풀고, 끝나면 되돌린다', async () => {
  const client = createFakeClient({ platform: 'windows' });
  const { container } = renderWithClient(SettingsWindow, { client, props: { initialTab: 'timer' } });
  await settle();

  expect(client.isShortcutCapturing()).toBe(false);
  await fireEvent.click(chip(container, 'timer'));
  await settle();
  expect(client.isShortcutCapturing()).toBe(true);

  pressKey({ key: 'Escape', code: 'Escape' });
  await settle();
  expect(client.isShortcutCapturing()).toBe(false);

  await fireEvent.click(chip(container, 'timer'));
  await settle();
  pressKey({ key: '8', code: 'Digit8', altKey: true, shiftKey: true });
  await settle();
  expect(client.isShortcutCapturing()).toBe(false);
  expect(await comboOf(client, 'timer')).toBe('Alt+Shift+8');
});
