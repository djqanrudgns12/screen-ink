// AboutPage.svelte 런타임 시험:
// - client prop 변경으로 $effect 정리가 실행돼도 업데이트 확인 컨트롤러가 dispose되지 않고 동작함 검증
// - 언마운트 뒤 도착한 updateCheckFinished 이벤트는 무시됨 검증
import { fireEvent } from '@testing-library/svelte';
import { expect, test } from 'vitest';
import { createFakeClient } from '@screen-ink/client/fake';
import AboutPage from '../lib/screens/AboutPage.svelte';
import { flushClientState, renderWithClient } from './helpers.js';

function makeClient() {
  const base = createFakeClient({ state: { channel: 'direct', version: '1.8.5' } });
  /** @type {Array<(e: any) => void>} */
  const subs = [];
  /** @type {string[]} */
  const runs = [];
  const client = {
    ...base,
    subscribe(fn) {
      subs.push(fn);
      return () => {};
    },
    async run(action, id, opts) {
      runs.push(String(action));
      return base.run(action, id, opts);
    },
    emit(ev) {
      for (const fn of [...subs]) fn(ev);
    },
  };
  return { client, runs };
}

test('AboutPage는 client prop이 바뀌어 $effect가 재실행돼도 업데이트 확인이 계속 작동한다', async () => {
  const first = makeClient();
  const second = makeClient();

  const { getByRole, rerender, unmount } = renderWithClient(AboutPage, { client: first.client });
  await flushClientState();

  await rerender({ client: second.client });
  await flushClientState();

  const checkBtn = getByRole('button', { name: '지금 확인' });
  await fireEvent.click(checkBtn);
  await flushClientState();

  expect(second.runs).toContain('update.check');
  unmount();
});

test('AboutPage는 언마운트 뒤 도착한 updateCheckFinished 이벤트를 무시한다', async () => {
  const base = createFakeClient({ state: { channel: 'direct', version: '1.8.5' } });
  /** @type {Array<(e: any) => void>} */
  const subs = [];
  let unsubCalls = 0;
  let capturedRequestId = '';
  const client = {
    ...base,
    subscribe(fn) {
      subs.push(fn);
      return () => {
        unsubCalls += 1;
        const idx = subs.indexOf(fn);
        if (idx >= 0) subs.splice(idx, 1);
      };
    },
    async run(action, id, opts) {
      if (action === 'update.check') {
        capturedRequestId = opts?.requestId ?? '';
        return undefined;
      }
      return base.run(action, id, opts);
    },
  };

  const { getByRole, unmount } = renderWithClient(AboutPage, { client });
  await flushClientState();

  await fireEvent.click(getByRole('button', { name: '지금 확인' }));
  await flushClientState();
  expect(capturedRequestId).toBeTruthy();

  unmount();
  expect(unsubCalls).toBe(1);
  expect(subs.length).toBe(0);

  // 언마운트 뒤 늦게 이벤트가 전달돼도 예외 없이 무시되어야 한다
  expect(() => {
    for (const fn of [...subs]) {
      fn({ type: 'updateCheckFinished', result: { requestId: capturedRequestId, outcome: 'latest' } });
    }
  }).not.toThrow();
});

test('AboutPage는 전체 라이선스·요소 고지 모달을 열고 닫는다', async () => {
  const base = createFakeClient({ state: { channel: 'direct', version: '1.9.9' } });
  const { getByRole, findByText, queryByRole, unmount } = renderWithClient(AboutPage, { client: base });
  await flushClientState();

  const btn = getByRole('button', { name: '전체 라이선스·요소 고지 보기' });
  await fireEvent.click(btn);
  await findByText(/Unicode CLDR/);

  expect(getByRole('dialog', { name: '오픈소스 · 글꼴 · 요소 라이선스 고지' })).toBeTruthy();
  const closeBtn = getByRole('button', { name: '닫기' });
  await fireEvent.click(closeBtn);
  expect(queryByRole('dialog')).toBeNull();
  unmount();
});
