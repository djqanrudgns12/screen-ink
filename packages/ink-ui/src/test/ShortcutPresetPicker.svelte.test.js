// ShortcutPresetPicker.svelte 런타임 시험:
// - 첫 클릭 시 로딩 문구가 즉시 표시됨 검증
// - 다른 추천 묶음 전환 시 이전 변경 수·충돌 배지가 남지 않고 새 묶음 결과만 표시됨 검증
// - apply / undo 거부 시 unhandledrejection 0건, applying 해제, 오류 표시 검증
import { fireEvent } from '@testing-library/svelte';
import { afterEach, expect, test, vi } from 'vitest';
import { createFakeClient } from '@screen-ink/client/fake';
import ShortcutPresetPicker from '../lib/components/ShortcutPresetPicker.svelte';
import { flushClientState, renderWithClient } from './helpers.js';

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

test('ShortcutPresetPicker는 첫 클릭에 로딩 문구를 보여주고 다른 묶음으로 바꿀 때 이전 배지·개수를 지운다', async () => {
  const base = createFakeClient({ platform: 'windows' });
  const initialState = await base.getState();
  /** @type {Array<() => void>} */
  const resolvers = [];
  let previewMode = 'deferred';
  const client = {
    ...base,
    async previewShortcut(_id, _combo) {
      if (previewMode === 'deferred') {
        await new Promise((resolve) => {
          resolvers.push(resolve);
        });
      }
      return { status: 'conflict', owner: 'OtherApp', reason: 'taken' };
    },
  };

  const { container } = renderWithClient(ShortcutPresetPicker, {
    client,
    props: { shortcuts: initialState.shortcuts, platform: 'windows' },
  });
  await flushClientState();

  const snipBtn = /** @type {HTMLButtonElement} */ (container.querySelector('[data-preset="snipaste"]'));
  const leftBtn = /** @type {HTMLButtonElement} */ (container.querySelector('[data-preset="lefthand"]'));
  expect(snipBtn).toBeTruthy();
  expect(leftBtn).toBeTruthy();

  // 1) 첫 클릭: previewShortcut 대기 중에도 로딩 문구가 즉시 보여야 한다
  await fireEvent.click(snipBtn);
  await flushClientState();
  expect(container.querySelector('.ink-preset-preview')).toBeTruthy();
  expect(container.textContent).toContain('충돌하는 키 확인 중...');

  // 대기 중이던 1번째 묶음 요청 모두 완료
  previewMode = 'immediate';
  while (resolvers.length) resolvers.shift()?.();
  await vi.waitFor(() => {
    expect(container.querySelector('.ink-preset-preview-count')).toBeTruthy();
    expect(container.querySelector('.ink-preset-conflict-pill')).toBeTruthy();
  });

  // 2) 두 번째 묶음 클릭 시 previewShortcut이 다시 대기 중이라면 이전 개수와 충돌 배지가 즉시 사라져야 한다
  previewMode = 'deferred';
  await fireEvent.click(leftBtn);
  await flushClientState();
  expect(container.textContent).toContain('충돌하는 키 확인 중...');
  expect(container.querySelector('.ink-preset-preview-count')).toBeNull();
  expect(container.querySelector('.ink-preset-conflict-pill')).toBeNull();

  while (resolvers.length) resolvers.shift()?.();
  await flushClientState();
});

test('ShortcutPresetPicker는 적용·되돌리기 중 setShortcut/undo가 거부돼도 unhandledrejection 없이 오류를 표시한다', async () => {
  const unhandled = trackUnhandled();
  const base = createFakeClient({ platform: 'windows' });
  const initialState = await base.getState();
  const logs = [];
  let failSet = true;
  const client = {
    ...base,
    async previewShortcut() {
      return { status: 'ok', reason: '' };
    },
    async setShortcut(id, combo) {
      if (failSet) throw new Error('apply rejected');
      return base.setShortcut(id, combo);
    },
    async undo() {
      throw new Error('undo rejected');
    },
    async uiLog(level, message) {
      logs.push({ level, message });
    },
  };

  const { container, getByRole } = renderWithClient(ShortcutPresetPicker, {
    client,
    props: { shortcuts: initialState.shortcuts, platform: 'windows' },
  });
  await flushClientState();

  await fireEvent.click(/** @type {HTMLButtonElement} */ (container.querySelector('[data-preset="lefthand"]')));
  await flushClientState();

  const applyBtn = getByRole('button', { name: '적용' });
  await fireEvent.click(applyBtn);
  await flushClientState();
  expect(container.textContent).toContain('apply rejected');
  expect(/** @type {HTMLButtonElement} */ (getByRole('button', { name: '적용' })).disabled).toBe(false);

  // 이번에는 적용 성공 후 되돌리기 실패 검증
  failSet = false;
  await fireEvent.click(getByRole('button', { name: '적용' }));
  await vi.waitFor(() => {
    expect(getByRole('button', { name: '되돌리기' })).toBeTruthy();
  });

  const undoBtn = getByRole('button', { name: '되돌리기' });
  await fireEvent.click(undoBtn);
  await flushClientState();

  expect(unhandled).toEqual([]);
  expect(logs.filter((l) => l.level === 'warn').length).toBeGreaterThanOrEqual(2);
});

test('ShortcutPresetPicker는 readonly일 때 적용·되돌리기 단추를 비활성화하고 저장 요청을 보내지 않는다', async () => {
  const base = createFakeClient({ platform: 'windows' });
  const initialState = await base.getState();
  let setCalls = 0;
  let undoCalls = 0;
  const client = {
    ...base,
    async previewShortcut() {
      return { status: 'ok', reason: '' };
    },
    async setShortcut(id, combo) {
      setCalls += 1;
      return base.setShortcut(id, combo);
    },
    async undo(steps) {
      undoCalls += 1;
      return base.undo(steps);
    },
  };

  const { container, getByRole, rerender } = renderWithClient(ShortcutPresetPicker, {
    client,
    props: { shortcuts: initialState.shortcuts, platform: 'windows', readonly: true },
  });
  await flushClientState();

  await fireEvent.click(/** @type {HTMLButtonElement} */ (container.querySelector('[data-preset="lefthand"]')));
  await flushClientState();

  const applyBtn = /** @type {HTMLButtonElement} */ (getByRole('button', { name: '적용' }));
  expect(applyBtn.disabled).toBe(true);
  applyBtn.click();
  await flushClientState();
  expect(setCalls).toBe(0);

  // 쓰기 가능 상태에서 적용한 뒤 readonly로 바뀌면 되돌리기도 막혀야 한다
  await rerender({ client, shortcuts: initialState.shortcuts, platform: 'windows', readonly: false });
  await flushClientState();
  const applyEnabled = /** @type {HTMLButtonElement} */ (getByRole('button', { name: '적용' }));
  expect(applyEnabled.disabled).toBe(false);
  await fireEvent.click(applyEnabled);
  await vi.waitFor(() => {
    expect(getByRole('button', { name: '되돌리기' })).toBeTruthy();
  });

  await rerender({ client, shortcuts: initialState.shortcuts, platform: 'windows', readonly: true });
  await flushClientState();
  const undoBtn = /** @type {HTMLButtonElement} */ (getByRole('button', { name: '되돌리기' }));
  expect(undoBtn.disabled).toBe(true);
  undoBtn.click();
  await flushClientState();
  expect(undoCalls).toBe(0);
});
