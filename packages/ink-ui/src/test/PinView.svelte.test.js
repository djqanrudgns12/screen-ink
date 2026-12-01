// PinView.svelte 런타임 시험(L2):
// C2-07: 초기화 $effect의 historyTick += 1 자기 의존으로 서식 변경마다 styleHistory가 초기화되던 회귀 검증
import { expect, test } from 'vitest';
import { createFakeClient } from '@screen-ink/client/fake';
import PinView from '../lib/screens/PinView.svelte';
import { flushClientState, renderWithClient } from './helpers.js';

function createPinTestClient() {
  const base = createFakeClient();
  /** @type {Set<(ev: any) => void>} */
  const listeners = new Set();
  /** @type {any[]} */
  const syncPayloads = [];
  let subscribeCalls = 0;

  const client = {
    ...base,
    subscribe(fn) {
      subscribeCalls += 1;
      listeners.add(fn);
      const off = base.subscribe(fn);
      return () => {
        listeners.delete(fn);
        off();
      };
    },
    async pinInfo(id) {
      return {
        id,
        kind: 'text',
        text: '서식 이력 테스트',
        baseW: 260,
        baseH: 120,
        naturalW: 260,
        naturalH: 120,
        zoom: 100,
        opacity: 100,
        themeId: 'glass-card',
        imageFrame: 'theme',
        awaitFit: false,
        layoutRev: 1,
      };
    },
    async pinToolbarSync(_pinId, payload) {
      syncPayloads.push(structuredClone(payload));
    },
  };

  /** @param {any} ev */
  function emit(ev) {
    for (const fn of [...listeners]) {
      fn(ev);
    }
  }

  return {
    client,
    emit,
    syncPayloads,
    getSubscribeCalls: () => subscribeCalls,
  };
}

test('PinView 텍스트 서식 3회 변경 후 실행 취소 3회로 원래 서식이 복원되고 초기화 $effect가 재실행되지 않는다', async () => {
  const harness = createPinTestClient();
  renderWithClient(PinView, {
    client: harness.client,
    props: { pinId: 1 },
  });
  await flushClientState();

  expect(harness.getSubscribeCalls()).toBe(1);

  harness.emit({
    type: 'pinToolbarState',
    pinId: 1,
    open: true,
    mode: 'card',
    subOpen: false,
    focusBorrowed: false,
  });
  await flushClientState();

  // 서식 3회 변경: 굵게 -> 글자 크기 20 -> 기울임
  harness.emit({ type: 'pinToolbarCmd', pinId: 1, cmd: { type: 'toggle', flag: 'bold' } });
  await flushClientState();
  harness.emit({ type: 'pinToolbarCmd', pinId: 1, cmd: { type: 'fontSize', value: 20 } });
  await flushClientState();
  harness.emit({ type: 'pinToolbarCmd', pinId: 1, cmd: { type: 'toggle', flag: 'italic' } });
  await flushClientState();

  // 초기화 $effect가 재실행되지 않아야 함
  expect(harness.getSubscribeCalls()).toBe(1);

  const after3 = harness.syncPayloads.at(-1);
  expect(after3?.canUndo).toBe(true);
  expect(after3?.format.bold).toBe(true);
  expect(after3?.format.fontSize).toBe(20);
  expect(after3?.format.italic).toBe(true);

  // 실행 취소 3회 연속 -> 단계별 복원 확인
  const countBeforeUndo = harness.syncPayloads.length;
  harness.emit({ type: 'pinToolbarCmd', pinId: 1, cmd: { type: 'undo' } });
  await flushClientState();
  expect(harness.syncPayloads.length).toBeGreaterThan(countBeforeUndo);
  const undo1 = harness.syncPayloads.at(-1);
  expect(undo1?.format.italic).toBe(false);
  expect(undo1?.format.fontSize).toBe(20);
  expect(undo1?.format.bold).toBe(true);
  expect(undo1?.canUndo).toBe(true);

  harness.emit({ type: 'pinToolbarCmd', pinId: 1, cmd: { type: 'undo' } });
  await flushClientState();
  const undo2 = harness.syncPayloads.at(-1);
  expect(undo2?.format.italic).toBe(false);
  expect(undo2?.format.fontSize).toBe(13);
  expect(undo2?.format.bold).toBe(true);
  expect(undo2?.canUndo).toBe(true);

  harness.emit({ type: 'pinToolbarCmd', pinId: 1, cmd: { type: 'undo' } });
  await flushClientState();
  const undo3 = harness.syncPayloads.at(-1);
  expect(undo3?.format.italic).toBe(false);
  expect(undo3?.format.fontSize).toBe(13);
  expect(undo3?.format.bold).toBe(false);
  expect(undo3?.canUndo).toBe(false);
  expect(undo3?.canRedo).toBe(true);
});
