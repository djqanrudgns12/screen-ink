// IslandHost.svelte 런타임 시험(L2):
// A-05: 판서 중에는 섬 본체가 아니라 실제 <button> 사각형만 입력 허용(그 외는 null로 클릭 통과 유지),
// 일반 Idle 결과 섬에서는 기존처럼 섬 전체 본체 사각형을 보고한다.
import { flushSync } from 'svelte';
import { fireEvent } from '@testing-library/svelte';
import { afterEach, expect, test, vi } from 'vitest';
import { createFakeClient } from '@screen-ink/client/fake';
import IslandHost from '../lib/screens/IslandHost.svelte';
import { flushClientState, renderWithClient } from './helpers.js';

/** @type {Array<() => void>} */
const cleanups = [];
afterEach(() => {
  while (cleanups.length) cleanups.pop()?.();
});

function installRectMock() {
  const orig = Element.prototype.getBoundingClientRect;
  Element.prototype.getBoundingClientRect = function mockRect() {
    if (this.tagName === 'BUTTON') {
      return /** @type {DOMRect} */ ({
        x: 310,
        y: 22,
        left: 310,
        top: 22,
        right: 386,
        bottom: 54,
        width: 76,
        height: 32,
        toJSON() {
          return this;
        },
      });
    }
    if (this.classList?.contains('ink-island-morph') || this.classList?.contains('ink-island-measure')) {
      return /** @type {DOMRect} */ ({
        x: 100,
        y: 14,
        left: 100,
        top: 14,
        right: 420,
        bottom: 80,
        width: 320,
        height: 66,
        toJSON() {
          return this;
        },
      });
    }
    return orig.call(this);
  };
  cleanups.push(() => {
    Element.prototype.getBoundingClientRect = orig;
  });
}

function makeTestClient() {
  const base = createFakeClient();
  /** @type {Array<(ev: any) => void>} */
  const listeners = [];
  /** @type {any[]} */
  const reported = [];
  /** @type {Array<{kind: string, arg: string}>} */
  const actions = [];
  let mode = { mode: 'idle' };

  const client = {
    ...base,
    async getState() {
      const s = await base.getState();
      return { ...s, mode };
    },
    subscribe(fn) {
      listeners.push(fn);
      return () => {
        const idx = listeners.indexOf(fn);
        if (idx >= 0) listeners.splice(idx, 1);
      };
    },
    async run(action, id, opts) {
      actions.push({ kind: 'run', arg: String(action) });
      return base.run(action, id, opts);
    },
    async undo() {
      actions.push({ kind: 'undo', arg: 'undo' });
      return base.undo();
    },
    async reportIslandBounds(bounds) {
      reported.push(bounds);
    },
    emitTest(ev) {
      if (ev.type === 'state' && ev.state?.mode) {
        mode = ev.state.mode;
      }
      for (const fn of [...listeners]) fn(ev);
    },
  };
  return { client, reported, actions };
}

test('판서 중 일반 도구 섬은 본체 사각형을 보고하지 않고(null) 클릭 통과를 유지한다', async () => {
  installRectMock();
  const { client, reported } = makeTestClient();
  renderWithClient(IslandHost, { client });
  await flushClientState();

  client.emitTest({
    type: 'state',
    state: { mode: { mode: 'draw', session: 1, board: false }, settings: { 'general.lang': 'ko' } },
  });
  client.emitTest({
    type: 'island',
    island: {
      kind: 'mode',
      variant: 'draw',
      text: '펜으로 그리는 중',
      penColor: 'R',
      penWidth: '4px',
    },
  });
  await flushClientState();

  const nonNull = reported.filter((r) => r !== null);
  expect(nonNull).toEqual([]);
});

test('판서 중 도형 제안 [바꾸기] 및 모두 지우기 [되돌리기] 버튼이 뜰 때만 버튼 사각형을 보고하고 클릭을 전달한다', async () => {
  installRectMock();
  const { client, reported, actions } = makeTestClient();
  const { getByRole } = renderWithClient(IslandHost, { client });
  await flushClientState();

  client.emitTest({
    type: 'state',
    state: { mode: { mode: 'draw', session: 1, board: false }, settings: { 'general.lang': 'ko' } },
  });
  client.emitTest({
    type: 'island',
    island: {
      kind: 'mode',
      variant: 'draw',
      text: '원으로 바꿀까요?',
      penColor: 'R',
      button: { label: '바꾸기', action: 'draw.acceptSuggestion' },
    },
  });
  await flushClientState();

  expect(reported.at(-1)).toEqual({
    rects: [{ x: 310, y: 22, width: 76, height: 32 }],
    draw_buttons: true,
  });

  await fireEvent.click(getByRole('button', { name: /바꾸기/ }));
  await flushClientState();
  expect(actions).toContainEqual({ kind: 'run', arg: 'draw.acceptSuggestion' });

  // 판서 중 모두 지우기 Info 알림([되돌리기])도 draw_buttons: true로 버튼 사각형만 보고
  client.emitTest({
    type: 'island',
    island: {
      kind: 'info',
      text: '판서를 모두 지웠어요',
      button: { label: '되돌리기', action: 'draw.undo' },
    },
  });
  await flushClientState();

  expect(reported.at(-1)).toEqual({
    rects: [{ x: 310, y: 22, width: 76, height: 32 }],
    draw_buttons: true,
  });

  await fireEvent.click(getByRole('button', { name: /되돌리기/ }));
  await flushClientState();
  expect(actions).toContainEqual({ kind: 'run', arg: 'draw.undo' });

  // 버튼이 사라진 일반 판서 섬으로 돌아가면 null을 보고해 클릭 통과로 복귀
  client.emitTest({
    type: 'island',
    island: {
      kind: 'mode',
      variant: 'draw',
      text: '펜으로 그리는 중',
      penColor: 'R',
    },
  });
  await flushClientState();
  expect(reported.at(-1)).toBeNull();
});

test('Idle 상태 결과 섬에서는 기존처럼 섬 전체 본체 사각형을 보고한다', async () => {
  installRectMock();
  const { client, reported } = makeTestClient();
  renderWithClient(IslandHost, { client });
  await flushClientState();

  client.emitTest({
    type: 'island',
    island: {
      kind: 'result',
      text: '복사했어요',
      button: { label: '저장', action: 'capture.save' },
    },
  });
  await flushClientState();

  expect(reported.at(-1)).toEqual({ x: 100, y: 14, width: 320, height: 66 });
});

test('C1: 첫 표시에는 data-reveal이 없고 측정 뒤에도 붙지 않으며, 다른 내용으로 모프할 때만 붙는다', async () => {
  installRectMock();
  const origRaf = globalThis.requestAnimationFrame;
  const origCancelRaf = globalThis.cancelAnimationFrame;
  /** @type {Map<number, FrameRequestCallback>} */
  const rafQueue = new Map();
  let nextRafId = 1;
  globalThis.requestAnimationFrame = (cb) => {
    const id = nextRafId++;
    rafQueue.set(id, cb);
    return id;
  };
  globalThis.cancelAnimationFrame = (id) => {
    rafQueue.delete(id);
  };
  cleanups.push(() => {
    globalThis.requestAnimationFrame = origRaf;
    globalThis.cancelAnimationFrame = origCancelRaf;
  });
  const drainRaf = (ts = 16) => {
    while (rafQueue.size > 0) {
      const cbs = [...rafQueue.values()];
      rafQueue.clear();
      for (const cb of cbs) cb(ts);
      flushSync();
    }
  };

  const { client } = makeTestClient();
  const { container } = renderWithClient(IslandHost, { client });
  await flushClientState();

  client.emitTest({
    type: 'island',
    island: {
      kind: 'mode',
      variant: 'zoom',
      mode: 'zoom',
      text: '화면 확대',
      value: '×1.2',
      detail: '휠 배율 · 좌클릭 판서 · Esc 종료',
    },
  });
  flushSync();
  const firstNode = /** @type {HTMLElement} */ (container.querySelector('.ink-island-content'));
  expect(firstNode).toBeTruthy();
  expect(firstNode.getAttribute('data-reveal')).toBeNull();

  // rAF 측정(`hasMeasured = true`) 후에도 기존 노드에 data-reveal이 뒤늦게 붙지 않는다
  drainRaf(16);
  expect(container.querySelector('.ink-island-content')).toBe(firstNode);
  expect(firstNode.getAttribute('data-reveal')).toBeNull();

  // 같은 morphKey(배율 value만 변경) 재전송 시 DOM 노드를 유지한다
  client.emitTest({
    type: 'island',
    island: {
      kind: 'mode',
      variant: 'zoom',
      mode: 'zoom',
      text: '화면 확대',
      value: '×1.5',
      detail: '휠 배율 · 좌클릭 판서 · Esc 종료',
    },
  });
  flushSync();
  drainRaf(32);
  expect(container.querySelector('.ink-island-content')).toBe(firstNode);
  expect(firstNode.getAttribute('data-reveal')).toBeNull();

  // 이미 측정된 섬이 떠 있는 상태에서 다른 내용(morphKey 변경)으로 모프하면 새 노드에 data-reveal="true"가 붙는다
  client.emitTest({
    type: 'island',
    island: {
      kind: 'result',
      text: '저장했어요',
      button: { label: '열기', action: 'capture.openLastSaved' },
    },
  });
  flushSync();
  const morphedNode = /** @type {HTMLElement} */ (container.querySelector('.ink-island-content'));
  expect(morphedNode).not.toBe(firstNode);
  expect(morphedNode.getAttribute('data-reveal')).toBe('true');
  drainRaf(48);

  // End 직후 동기/비동기 Problem: 결과 섬이 떠 있을 때 End는 결과 섬을 유지하므로(모프 reveal),
  // 모드 섬(`zoom`) 상태에서 End -> Problem 일 때만 새로 마운트되어 reveal이 없어야 한다.
  client.emitTest({
    type: 'island',
    island: {
      kind: 'mode',
      variant: 'zoom',
      mode: 'zoom',
      text: '화면 확대',
      value: '×1.2',
    },
  });
  flushSync();
  drainRaf(64);
  client.emitTest({ type: 'island', island: { kind: 'end', text: '' } });
  client.emitTest({ type: 'island', island: { kind: 'problem', text: '확대를 시작하지 못했어요' } });
  flushSync();
  const problemNode = /** @type {HTMLElement} */ (container.querySelector('.ink-island-content'));
  expect(problemNode).toBeTruthy();
  expect(problemNode.getAttribute('data-reveal')).toBeNull();
  drainRaf(80);
  expect(problemNode.getAttribute('data-reveal')).toBeNull();

  // 비동기 End(완전 숨김) 뒤 Problem도 reveal 없음
  client.emitTest({
    type: 'island',
    island: {
      kind: 'mode',
      variant: 'zoom',
      mode: 'zoom',
      text: '화면 확대',
      value: '×1.2',
    },
  });
  flushSync();
  drainRaf(96);
  client.emitTest({ type: 'island', island: { kind: 'end', text: '' } });
  flushSync();
  client.emitTest({ type: 'island', island: { kind: 'problem', text: '화면을 찾지 못했어요' } });
  flushSync();
  const problemNode2 = /** @type {HTMLElement} */ (container.querySelector('.ink-island-content'));
  expect(problemNode2).toBeTruthy();
  expect(problemNode2.getAttribute('data-reveal')).toBeNull();
  drainRaf(112);
  expect(problemNode2.getAttribute('data-reveal')).toBeNull();
});

test('IslandHost는 reportIslandBounds와 버튼 run/undo 실패 시 console.warn을 직접 부르지 않고 uiLog로 기록하며 unhandledrejection이 0건이다', async () => {
  installRectMock();
  const warnSpy = vi.spyOn(console, 'warn').mockImplementation(() => {});
  cleanups.push(() => warnSpy.mockRestore());

  const unhandled = [];
  const onUnhandled = (e) => unhandled.push(e.reason);
  window.addEventListener('unhandledrejection', onUnhandled);
  cleanups.push(() => window.removeEventListener('unhandledrejection', onUnhandled));

  const logs = [];
  const base = createFakeClient();
  /** @type {Array<(ev: any) => void>} */
  const listeners = [];
  const client = {
    ...base,
    subscribe(fn) {
      listeners.push(fn);
      return () => {};
    },
    async reportIslandBounds() {
      throw new Error('bounds failed');
    },
    async run() {
      throw new Error('run failed');
    },
    async undo() {
      throw new Error('undo failed');
    },
    async uiLog(level, message) {
      logs.push({ level, message });
    },
  };

  const { getByRole } = renderWithClient(IslandHost, { client });
  await flushClientState();

  const emitResult = (extra) => {
    for (const fn of listeners) {
      fn({
        type: 'island',
        island: {
          kind: 'result',
          text: '저장했어요',
          ...extra,
        },
      });
    }
  };

  emitResult({ button: { label: '실행', action: 'capture.save' } });
  await flushClientState();
  await new Promise((r) => setTimeout(r, 20));

  expect(warnSpy).not.toHaveBeenCalled();
  expect(logs.some((l) => l.level === 'warn' && l.message.includes('bounds failed'))).toBe(true);

  await fireEvent.click(getByRole('button', { name: /실행/ }));
  await flushClientState();

  emitResult({ secondaryButton: { label: '보조', action: 'capture.toDraw' } });
  await flushClientState();
  await fireEvent.click(getByRole('button', { name: /보조/ }));
  await flushClientState();

  emitResult({ chip: { label: '칩', action: 'capture.openLastSaved' } });
  await flushClientState();
  await fireEvent.click(getByRole('button', { name: /칩/ }));
  await flushClientState();
  await new Promise((r) => setTimeout(r, 20));

  expect(unhandled).toEqual([]);
  expect(logs.some((l) => l.message.includes('run failed'))).toBe(true);
});
