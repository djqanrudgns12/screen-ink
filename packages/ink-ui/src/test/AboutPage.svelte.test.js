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

test('AboutPage는 개인정보·연결 관리 시트에서 익명 통계 토글과 최근 보낸 항목을 관리한다', async () => {
  const base = createFakeClient({ state: { channel: 'direct', version: '1.9.9' } });
  /** @type {Array<{ path: string, value: any }>} */
  const updates = [];
  let previewCalls = 0;
  const sentEvent = {
    event: 'capture_completed',
    distinct_id: 'eph-2026-12-08-test',
    timestamp: '2026-12-08T10:00:00Z',
    properties: { kind: 'region' },
  };
  const client = {
    ...base,
    async updateSetting(path, value) {
      updates.push({ path, value });
      return base.updateSetting(path, value);
    },
    async getTelemetryPreview() {
      previewCalls += 1;
      const cur = await base.getState();
      return {
        enabled: cur.settings?.['telemetry.enabled'] ?? true,
        channel: 'win-nsis',
        environment: 'production',
        endpoint: 'https://telemetry.ssamuniverse.com/v1/batch',
        items: [sentEvent],
      };
    },
  };

  const { container, getByRole, queryByRole, unmount } = renderWithClient(AboutPage, { client });
  await flushClientState();

  expect(container.querySelector('[data-setting-id="telemetry.enabled"]')).toBeTruthy();
  expect(queryByRole('switch')).toBeNull();

  await fireEvent.click(getByRole('button', { name: '관리' }));
  await flushClientState();

  expect(previewCalls).toBeGreaterThanOrEqual(1);
  expect(JSON.parse(document.querySelector('.ink-tel-json')?.textContent ?? 'null')).toEqual(sentEvent);

  const sw = getByRole('switch');
  expect(sw.getAttribute('aria-checked')).toBe('true');

  await fireEvent.click(sw);
  await flushClientState();

  expect(updates).toEqual([{ path: 'telemetry.enabled', value: false }]);
  unmount();
});

test('AboutPage는 readonly일 때 관리 시트의 익명 통계 토글이 비활성화된다', async () => {
  const base = createFakeClient({ state: { channel: 'direct', version: '1.9.9' } });
  let updateCalls = 0;
  const client = {
    ...base,
    async getState() {
      const s = await base.getState();
      return { ...s, readonly: true };
    },
    async updateSetting(path, value) {
      updateCalls += 1;
      return base.updateSetting(path, value);
    },
  };

  const { getByRole, unmount } = renderWithClient(AboutPage, { client });
  await flushClientState();

  await fireEvent.click(getByRole('button', { name: '관리' }));
  await flushClientState();

  const sw = getByRole('switch');
  expect(sw.hasAttribute('disabled') || sw.getAttribute('aria-disabled') === 'true').toBe(true);
  await fireEvent.click(sw);
  await flushClientState();

  expect(updateCalls).toBe(0);
  unmount();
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

test('AboutPage handleTelemetryToggle은 stale 응답이면 서버 상태로 되돌린다', async () => {
  const base = createFakeClient({ state: { channel: 'direct', version: '1.10.0' } });
  const client = {
    ...base,
    async updateSetting(path, _value) {
      const cur = await base.getState();
      return {
        ok: true,
        stale: true,
        error: null,
        state: {
          ...cur,
          settings: { ...cur.settings, [path]: true },
        },
      };
    },
  };

  const { getByRole, unmount } = renderWithClient(AboutPage, { client });
  await flushClientState();

  await fireEvent.click(getByRole('button', { name: '관리' }));
  await flushClientState();

  const sw = getByRole('switch');
  expect(sw.getAttribute('aria-checked')).toBe('true');

  await fireEvent.click(sw);
  await flushClientState();

  expect(sw.getAttribute('aria-checked')).toBe('true');
  unmount();
});
