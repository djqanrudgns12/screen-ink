// ColorWidthPanel.svelte 런타임 시험:
// - 글자 도구에서 systemFonts()가 진행 중일 때 다른 도구로 전환했다 돌아와도 글꼴 목록이 비지 않음 검증
// - systemFonts() 1회 실패 후 글자 도구 재진입 시 다시 시도해 목록을 채움 검증
import { fireEvent } from '@testing-library/svelte';
import { expect, test } from 'vitest';
import { createFakeClient } from '@screen-ink/client/fake';
import ColorWidthPanel from '../lib/components/ColorWidthPanel.svelte';
import { flushClientState, renderWithClient } from './helpers.js';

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
