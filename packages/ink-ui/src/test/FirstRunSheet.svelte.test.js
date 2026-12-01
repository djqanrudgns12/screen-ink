// FirstRunSheet.svelte 런타임 시험(L2):
// (a) 마운트·초기 상태 반영 스모크
// (b) 열고 닫기 5회 반복 시 닫힘 $effect의 fkeyCancelNonce += 1 자기 의존 루프 재현 검증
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

// 현재 FirstRunSheet.svelte 닫힘 $effect(open === false 분기)의 `fkeyCancelNonce += 1` 자기 의존으로
// `effect_update_depth_exceeded`가 발생한다. Phase 1에서 해당 루프를 수정한 뒤 일반 `test`로 전환한다.
test.fails('FirstRunSheet를 열고 닫기 5회 반복해도 반응성 루프(effect_update_depth_exceeded)가 발생하지 않는다', async () => {
  const { client, rerender } = renderWithClient(FirstRunSheet, {
    props: { open: true },
  });
  await flushClientState();

  // Svelte 5에서 effect_update_depth_exceeded 예외 이후 예약된 마이크로태스크가
  // 테스트 종료 직후 uncaughtException으로 남지 않도록 이 테스트 범위 안에서만 격리해 비운다.
  /** @type {unknown[]} */
  const unexpectedErrors = [];
  /** @param {unknown} err */
  const onUncaught = (err) => {
    if (err instanceof Error && err.message.includes('effect_update_depth_exceeded')) {
      return;
    }
    unexpectedErrors.push(err);
  };
  process.on('uncaughtException', onUncaught);

  try {
    for (let i = 0; i < 5; i += 1) {
      await rerender({ client, open: false });
      await flushClientState();
      await rerender({ client, open: true });
      await flushClientState();
    }
  } finally {
    await new Promise((resolve) => setTimeout(resolve, 0));
    process.off('uncaughtException', onUncaught);
  }

  expect(unexpectedErrors).toEqual([]);
});
