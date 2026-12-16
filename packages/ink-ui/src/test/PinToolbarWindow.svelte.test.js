// PinToolbarWindow.svelte 런타임 시험(L2):
// 서식 막대 탭 전환·숨김·소멸 시 포커스 대여(borrowFocus(false)) 해제 검증
import { expect, test } from 'vitest';
import { createFakeClient } from '@screen-ink/client/fake';
import PinToolbarWindow from '../lib/screens/PinToolbarWindow.svelte';
import { createPointerEvent, flushClientState, renderWithClient } from './helpers.js';

function createToolbarTestClient() {
  const base = createFakeClient();
  /** @type {Set<(ev: any) => void>} */
  const listeners = new Set();
  /** @type {Array<[number, boolean]>} */
  const focusCalls = [];

  const client = {
    ...base,
    subscribe(fn) {
      listeners.add(fn);
      const off = base.subscribe(fn);
      return () => {
        listeners.delete(fn);
        off();
      };
    },
    async pinToolbarSetFocusable(seq, focused) {
      focusCalls.push([seq, focused]);
    },
    async systemFonts() {
      return ['Inter'];
    },
  };

  /** @param {any} ev */
  function emit(ev) {
    for (const fn of [...listeners]) fn(ev);
  }

  return { client, emit, focusCalls };
}

function openToolbar(emit, sessionSeq = 7) {
  emit({
    type: 'pinToolbarOpen',
    payload: {
      sessionSeq,
      pinId: 1,
      mode: 'selection',
      themeId: 'frosted-tahoe',
      format: {
        fontSize: 13,
        fontFamily: '',
        color: '',
        bg: '',
        align: 'left',
        lineHeight: 1.52,
        bold: false,
        italic: false,
        underline: false,
        strike: false,
      },
      canUndo: false,
      canRedo: false,
      hasSelection: true,
      side: 'below',
      subDir: 'down',
      barOffset: { x: 24, y: 24 },
      subOffset: null,
    },
  });
}

test('서브 팝오버에서 글꼴 검색창 포커스 후 다른 탭으로 전환하면 포커스 대여를 해제한다', async () => {
  const { client, emit, focusCalls } = createToolbarTestClient();
  const { container } = renderWithClient(PinToolbarWindow, { client });
  await flushClientState();

  openToolbar(emit, 7);
  await flushClientState();

  const fontBtn = /** @type {HTMLButtonElement} */ (container.querySelector('.ink-pb-font-btn'));
  expect(fontBtn).toBeTruthy();
  fontBtn.click();
  await flushClientState();

  const searchInput = /** @type {HTMLInputElement} */ (container.querySelector('.ink-pinfont-search'));
  expect(searchInput).toBeTruthy();
  searchInput.dispatchEvent(new FocusEvent('focus', { bubbles: false }));
  await flushClientState();
  expect(focusCalls).toContainEqual([7, true]);

  const colorBtn = /** @type {HTMLButtonElement} */ (container.querySelector('.ink-pb-color-btn'));
  expect(colorBtn).toBeTruthy();
  colorBtn.click();
  await flushClientState();

  expect(focusCalls.at(-1)).toEqual([7, false]);
});

test('서식 막대가 숨겨질 때 포커스 대여를 해제한다', async () => {
  const { client, emit, focusCalls } = createToolbarTestClient();
  renderWithClient(PinToolbarWindow, { client });
  await flushClientState();

  openToolbar(emit, 7);
  await flushClientState();
  focusCalls.length = 0;

  emit({ type: 'pinToolbarHide', sessionSeq: 7 });
  await flushClientState();

  expect(focusCalls).toContainEqual([7, false]);
});

test('서식 막대가 파괴될 때 포커스 대여를 해제한다', async () => {
  const { client, emit, focusCalls } = createToolbarTestClient();
  const { unmount } = renderWithClient(PinToolbarWindow, { client });
  await flushClientState();

  openToolbar(emit, 7);
  await flushClientState();
  focusCalls.length = 0;

  unmount();
  await flushClientState();

  expect(focusCalls).toContainEqual([7, false]);
});

test('핀 툴바는 마운트 전에 놓친 열기와 최신 서식을 구독 완료 후 복구한다', async () => {
  const client = createFakeClient();
  const registered = Promise.withResolvers();
  client.whenEventsReady = () => registered.promise;
  await client.pinToolbarOpen(7, { mode: 'selection', format: { fontSize: 13 } });
  await client.pinToolbarSync(7, { format: { fontSize: 27 } });
  const { container } = renderWithClient(PinToolbarWindow, { client });
  await flushClientState();
  expect(container.querySelector('.ink-pb-font-btn')).toBeNull();
  registered.resolve(true);
  await flushClientState();
  expect(container.querySelector('.ink-pb-font-btn')).not.toBeNull();
  expect(container.querySelector('input[type="text"]')?.value).toBe('27');
});
