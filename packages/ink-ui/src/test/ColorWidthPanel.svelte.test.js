// ColorWidthPanel.svelte 런타임 시험:
// - 글자 도구에서 systemFonts()가 진행 중일 때 다른 도구로 전환했다 돌아와도 글꼴 목록이 비지 않음 검증
// - [-] [+] 크기 단추: 1단위·⇧ 큰 단계·범위 끝·길게 누르기
// - systemFonts() 1회 실패 후 글자 도구 재진입 시 다시 시도해 목록을 채움 검증
import { fireEvent } from '@testing-library/svelte';
import { expect, test, vi } from 'vitest';
import { createFakeClient } from '@screen-ink/client/fake';
import ColorWidthPanel from '../lib/components/ColorWidthPanel.svelte';
import { createPointerEvent, flushClientState, renderWithClient } from './helpers.js';

test('ColorWidthPanel은 systemFonts 요청 중 도구를 바꾸어도 응답을 잃지 않고, 실패 시 재진입하면 다시 불러온다', async () => {
  let resolveFonts;
  let callCount = 0;
  const base = createFakeClient();
  const client = {
    ...base,
    systemFonts() {
      callCount += 1;
      if (callCount === 1) {
        return new Promise((resolve) => {
          resolveFonts = resolve;
        });
      }
      return Promise.resolve(['CustomSansTest']);
    },
  };

  const { rerender, getByRole } = renderWithClient(ColorWidthPanel, {
    client,
    props: { toolId: 'text', color: 'R', size: 24 },
  });
  await flushClientState();
  expect(callCount).toBe(1);

  // 요청 완료 전 pen으로 전환
  await rerender({ client, toolId: 'pen', color: 'R', size: 4 });
  await flushClientState();

  // 도구 전환 중 뒤늦게 응답 도착
  resolveFonts?.(['CustomSansTest']);
  await flushClientState();

  // 다시 text 도구로 돌아와 글꼴 피커 열기
  await rerender({ client, toolId: 'text', color: 'R', size: 24 });
  await flushClientState();

  const fontTrigger = getByRole('combobox', { name: /글꼴/ });
  await fireEvent.click(fontTrigger);
  await flushClientState();
  expect(document.body.textContent).toContain('CustomSansTest');
});

test('ColorWidthPanel은 systemFonts 요청이 한 번 실패하면 다음 글자 도구 진입 시 다시 시도한다', async () => {
  let callCount = 0;
  const base = createFakeClient();
  const client = {
    ...base,
    async systemFonts() {
      callCount += 1;
      if (callCount === 1) {
        throw new Error('font scan failed');
      }
      return ['RetryFontTest'];
    },
  };

  const { rerender, getByRole } = renderWithClient(ColorWidthPanel, {
    client,
    props: { toolId: 'text', color: 'R', size: 24 },
  });
  await flushClientState();
  expect(callCount).toBe(1);

  await rerender({ client, toolId: 'pen', color: 'R', size: 4 });
  await flushClientState();

  await rerender({ client, toolId: 'text', color: 'R', size: 24 });
  await flushClientState();
  expect(callCount).toBe(2);

  const fontTrigger = getByRole('combobox', { name: /글꼴/ });
  await fireEvent.click(fontTrigger);
  await flushClientState();
  expect(document.body.textContent).toContain('RetryFontTest');
});

/** 부모처럼 onSize 값을 size prop으로 되돌려 주는 패널. @param {Record<string, any>} props */
function renderSizePanel(props) {
  /** @type {number[]} */
  const sizes = [];
  const view = renderWithClient(ColorWidthPanel, {
    props: {
      ...props,
      onSize: (/** @type {number} */ v) => {
        sizes.push(v);
        void view.rerender({ size: v });
      },
    },
  });
  return { ...view, sizes };
}

test('[-] [+] 단추는 1단위씩(⇧ = 큰 단계) 바꾸고 범위 끝에서 꺼진다', async () => {
  const { getByRole, sizes } = renderSizePanel({ toolId: 'text', color: 'R', size: 24 });
  const up = /** @type {HTMLButtonElement} */ (getByRole('button', { name: '크기 키우기' }));
  const down = /** @type {HTMLButtonElement} */ (getByRole('button', { name: '크기 줄이기' }));
  await fireEvent.click(up);
  await fireEvent.click(up);
  await fireEvent.click(down);
  await fireEvent.click(up, { shiftKey: true });
  expect(sizes).toEqual([25, 26, 25, 33]);

  for (let i = 0; i < 4; i++) await fireEvent.click(down, { shiftKey: true });
  expect(sizes.at(-1)).toBe(12);
  expect(down.disabled).toBe(true);
  expect(up.disabled).toBe(false);
});

test('[+]를 누르고 있으면 이어서 커지고, 떼면 멈추며 뒤따르는 click을 한 번 더 세지 않는다', async () => {
  vi.useFakeTimers();
  try {
    const { getByRole, sizes } = renderSizePanel({ toolId: 'pen', color: 'R', size: 4 });
    const up = getByRole('button', { name: '크기 키우기' });
    up.dispatchEvent(createPointerEvent('pointerdown', { button: 0, buttons: 1 }));
    await vi.advanceTimersByTimeAsync(300);
    expect(sizes).toEqual([]);
    await vi.advanceTimersByTimeAsync(300);
    expect(sizes.length).toBeGreaterThan(1);
    expect(sizes).toEqual(sizes.map((_, i) => 5 + i));

    const held = sizes.length;
    up.dispatchEvent(createPointerEvent('pointerup', { button: 0, buttons: 0 }));
    up.dispatchEvent(new MouseEvent('click', { bubbles: true, detail: 1 }));
    await vi.advanceTimersByTimeAsync(1000);
    expect(sizes.length).toBe(held);

    // 다음 짧은 누름은 정상으로 한 번
    up.dispatchEvent(createPointerEvent('pointerdown', { button: 0, buttons: 1 }));
    up.dispatchEvent(createPointerEvent('pointerup', { button: 0, buttons: 0 }));
    up.dispatchEvent(new MouseEvent('click', { bubbles: true, detail: 1 }));
    await vi.advanceTimersByTimeAsync(1000);
    expect(sizes.length).toBe(held + 1);
  } finally {
    vi.useRealTimers();
  }
});

test('[+]를 누르고 있는 사이 창이 포커스를 잃거나 가려지면 이어서 바꾸기를 멈춘다', async () => {
  vi.useFakeTimers();
  try {
    const { getByRole, sizes } = renderSizePanel({ toolId: 'pen', color: 'R', size: 4 });
    const up = getByRole('button', { name: '크기 키우기' });

    // pointerup 없이 창 포커스를 잃음(다른 창으로 전환)
    up.dispatchEvent(createPointerEvent('pointerdown', { button: 0, buttons: 1 }));
    await vi.advanceTimersByTimeAsync(600);
    const beforeBlur = sizes.length;
    expect(beforeBlur).toBeGreaterThan(0);
    window.dispatchEvent(new Event('blur'));
    await vi.advanceTimersByTimeAsync(1000);
    expect(sizes.length).toBe(beforeBlur);

    // pointerup 없이 창이 가려짐
    up.dispatchEvent(createPointerEvent('pointerdown', { button: 0, buttons: 1 }));
    await vi.advanceTimersByTimeAsync(600);
    const beforeHide = sizes.length;
    expect(beforeHide).toBeGreaterThan(beforeBlur);
    Object.defineProperty(document, 'visibilityState', { configurable: true, get: () => 'hidden' });
    document.dispatchEvent(new Event('visibilitychange'));
    await vi.advanceTimersByTimeAsync(1000);
    expect(sizes.length).toBe(beforeHide);
  } finally {
    // 문서 자체에 덮어 둔 값만 지워 원래(프로토타입) 값으로 돌린다
    delete (/** @type {any} */ (document)).visibilityState;
    vi.useRealTimers();
  }
});
