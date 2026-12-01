// FirstRunSheet.svelte 런타임 시험(L2):
// (a) 마운트·초기 상태 반영 스모크
// (b) 열고 닫기 5회 반복 및 open={false} 초기 마운트 시 반응성 루프(effect_update_depth_exceeded) 0건 검증
import { expect, test } from 'vitest';
import FirstRunSheet from '../lib/screens/FirstRunSheet.svelte';
import { flushClientState, renderWithClient } from './helpers.js';

test('FirstRunSheet가 가짜 클라이언트로 마운트되어 첫 실행 다이얼로그를 렌더링한다', async () => {
  const { getByRole } = renderWithClient(FirstRunSheet, {
    props: { open: true },
  });
  await flushClientState();

  const dialog = getByRole('dialog');
  expect(dialog).toBeTruthy();
});

test('FirstRunSheet를 열고 닫기 5회 반복해도 반응성 루프(effect_update_depth_exceeded)가 발생하지 않는다', async () => {
  const { client, rerender } = renderWithClient(FirstRunSheet, {
    props: { open: true },
  });
  await flushClientState();

  for (let i = 0; i < 5; i += 1) {
    await rerender({ client, open: false });
    await flushClientState();
    await rerender({ client, open: true });
    await flushClientState();
  }
});

test('FirstRunSheet를 open={false}로 초기 마운트해도 반응성 루프 없이 정상 동작한다', async () => {
  const { client, rerender, queryByRole } = renderWithClient(FirstRunSheet, {
    props: { open: false },
  });
  await flushClientState();
  expect(queryByRole('dialog')).toBeNull();

  await rerender({ client, open: true });
  await flushClientState();
  expect(queryByRole('dialog')?.getAttribute('data-state')).toBe('open');

  await rerender({ client, open: false });
  await flushClientState();
  expect(queryByRole('dialog')?.getAttribute('data-state') ?? 'closed').toBe('closed');
});
