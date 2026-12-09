// UpdateFloatingWindow.svelte 런타임 시험(Microsoft Store 판 업데이트 도크):
// - 기본은 [Store 열기] · [지금 업데이트](강조) 두 단추, 누르면 update.openStore · update.install(offerId)
// - 핀·녹화·판서 중에는 [지금 업데이트]를 막고 이유를 보인다
// - 지금 업데이트가 실패하면(오류 스냅숏·요청 거절) 안내가 바뀌고 [Store 열기]가 강조된다
// - 설치 중에는 진행률 단추를 막아 두고, 마치면 [확인]으로 닫는다
// - 판 번호를 모르면(—) 판 꼬리표를 숨기고 "새 판"으로 적는다
// - Store 채널 스냅숏일 때만 Store 화면을 쓴다
import { fireEvent } from '@testing-library/svelte';
import { expect, test } from 'vitest';
import { createFakeClient } from '@screen-ink/client/fake';
import UpdateFloatingWindow from '../lib/screens/UpdateFloatingWindow.svelte';
import { flushClientState, renderWithClient } from './helpers.js';

/** @param {Record<string, any>} [state] */
function makeClient(state = {}) {
  const base = createFakeClient({ state: { channel: 'msix-store', version: '2.0.5', platform: 'windows' } });
  /** @type {Array<(e: any) => void>} */
  const subs = [];
  /** @type {Array<{ action: string, opts: any }>} */
  const runs = [];
  let current = { pins: 0, recording: { active: false, elapsedMs: 0 }, mode: { mode: 'idle' }, ...state };
  const client = {
    ...base,
    subscribe(fn) {
      subs.push(fn);
      return () => {
        const idx = subs.indexOf(fn);
        if (idx >= 0) subs.splice(idx, 1);
      };
    },
    async getState() {
      return { ...(await base.getState()), ...current };
    },
    async getUpdateState() {
      return null;
    },
    async run(action, _id, opts) {
      runs.push({ action: String(action), opts });
      return undefined;
    },
    /** @param {Record<string, any>} patch */
    emitState(patch) {
      current = { ...current, ...patch };
      for (const fn of [...subs]) fn({ type: 'state', state: current });
    },
    emitUpdate(update) {
      for (const fn of [...subs]) fn({ type: 'update', update });
    },
  };
  return { client, runs };
}

/** @param {string} status @param {Record<string, any>} [extra] */
function storeSnapshot(status, extra = {}) {
  return {
    revision: 1,
    offerId: 'store:2.0.6',
    actionKind: 'install',
    status,
    channel: 'win-store',
    currentVersion: '2.0.5',
    nextVersion: '2.0.6',
    signatureState: 'trusted',
    notes: { highlights: [], changes: [] },
    progress: { percent: 0, downloadedBytes: 0, totalBytes: 0, speedBytesPerSec: 0, etaSeconds: null },
    steps: { feed: 'done', download: 'wait', verify: 'wait', apply: 'wait' },
    error: status === 'error' ? { step: 'store', message: '앱 안에서 업데이트하지 못했어요' } : null,
    ...extra,
  };
}

/** @param {Record<string, any>} snapshot @param {Record<string, any>} [state] */
async function renderStore(snapshot, state = {}) {
  const made = makeClient(state);
  const view = renderWithClient(UpdateFloatingWindow, { client: made.client, props: { update: snapshot } });
  await flushClientState();
  return { ...made, ...view };
}

const isPrimary = (/** @type {HTMLElement} */ el) => el.classList.contains('ink-upd-btn-primary');

test('기본은 지금 업데이트가 강조된 두 단추이고 각각 Store 열기·설치를 보낸다', async () => {
  const { runs, getByRole, getByText, queryByRole } = await renderStore(storeSnapshot('available'));

  const install = getByRole('button', { name: '지금 업데이트' });
  const open = getByRole('button', { name: 'Store 열기' });
  expect(isPrimary(install)).toBe(true);
  expect(isPrimary(open)).toBe(false);
  expect(install.hasAttribute('disabled')).toBe(false);
  // 노트가 없는 Store 판은 Store가 맡는 일과 다시 시작 안내를 보인다.
  expect(getByText('Microsoft Store가 설치해요')).toBeTruthy();
  expect(getByText('설치 중 잠깐 다시 시작돼요')).toBeTruthy();
  expect(getByText('Microsoft Store 서명')).toBeTruthy();
  // 직접 내려받기 판의 미루기 단추는 없다.
  expect(queryByRole('button', { name: '오늘은 그만' })).toBeNull();

  await fireEvent.click(open);
  await fireEvent.click(install);
  expect(runs).toEqual([
    { action: 'update.openStore', opts: undefined },
    { action: 'update.install', opts: { offerId: 'store:2.0.6' } },
  ]);
});

test('Enter는 강조된 단추를 누른다', async () => {
  const { runs, container } = await renderStore(storeSnapshot('available'));
  await fireEvent.keyDown(container.querySelector('article') ?? document.body, { key: 'Enter' });
  expect(runs).toEqual([{ action: 'update.install', opts: { offerId: 'store:2.0.6' } }]);
});

test('핀·녹화·판서 중에는 지금 업데이트를 막고 이유를 보인다', async () => {
  for (const busy of [
    { pins: 2 },
    { recording: { active: true, elapsedMs: 1200 } },
    { recording: { active: false, phase: 'finalizing' } },
    { mode: { mode: 'draw', session: 3, board: false, monitorId: 1, startedMs: 0 } },
  ]) {
    const { runs, getByRole, getByText, queryByText, unmount } = await renderStore(storeSnapshot('available'), busy);
    const install = getByRole('button', { name: '지금 업데이트' });
    expect(install.hasAttribute('disabled')).toBe(true);
    expect(getByText('핀·녹화·판서를 먼저 끝내 주세요')).toBeTruthy();
    // 경고 카드가 다시 시작 안내 줄을 대신한다(같은 말을 두 줄에 두 번 하지 않는다).
    expect(queryByText('설치 중 잠깐 다시 시작돼요')?.closest('.ink-upd-notice-card')).toBeTruthy();
    expect(queryByText('열어 둔 핀·녹화·판서는 먼저 끝내 주세요')).toBeNull();
    await fireEvent.click(install);
    expect(runs.filter((r) => r.action === 'update.install')).toHaveLength(0);
    unmount();
  }

  // 작업이 끝나면(상태 사건) 다시 누를 수 있다.
  const { client, getByRole } = await renderStore(storeSnapshot('available'), { pins: 1 });
  client.emitState({ pins: 0 });
  await flushClientState();
  expect(getByRole('button', { name: '지금 업데이트' }).hasAttribute('disabled')).toBe(false);
});

test('지금 업데이트가 실패하면 안내가 바뀌고 Store 열기가 강조된다', async () => {
  const { runs, getByRole, getByText } = await renderStore(storeSnapshot('error'));

  expect(getByRole('heading', { name: '앱 안에서 설치하지 못했어요' })).toBeTruthy();
  expect(getByText(/Store에서 바로 받을/)).toBeTruthy();
  const open = getByRole('button', { name: 'Store 열기' });
  const retry = getByRole('button', { name: '다시 시도' });
  expect(isPrimary(open)).toBe(true);
  expect(isPrimary(retry)).toBe(false);
  await fireEvent.click(open);
  await fireEvent.click(retry);
  expect(runs).toEqual([
    { action: 'update.openStore', opts: undefined },
    { action: 'update.install', opts: { offerId: 'store:2.0.6' } },
  ]);
});

test('Store API를 쓸 수 없으면 다시 시도 대신 닫기를 둔다', async () => {
  const { getByRole, queryByRole } = await renderStore(storeSnapshot('error', { offerId: 'store:unavailable', nextVersion: '—' }));
  expect(queryByRole('button', { name: '다시 시도' })).toBeNull();
  expect(getByRole('button', { name: '닫기' })).toBeTruthy();
  expect(isPrimary(getByRole('button', { name: 'Store 열기' }))).toBe(true);
});

test('설치 중에는 진행률 단추를 막아 두고, 마치면 확인으로 닫는다', async () => {
  /** @type {number[]} */
  const closed = [];
  const made = makeClient();
  const view = renderWithClient(UpdateFloatingWindow, { client: made.client, props: { onClose: () => closed.push(1) } });
  await flushClientState();
  made.client.emitUpdate({ revision: 1, snapshot: storeSnapshot('applying', { progress: { percent: 47 } }) });
  await flushClientState();
  expect(view.queryByRole('button', { name: '지금 업데이트' })).toBeNull();
  const busyBtn = view.getByRole('button', { name: /설치하는 중 47%/ });
  expect(busyBtn.hasAttribute('disabled')).toBe(true);
  expect(view.getByRole('progressbar').getAttribute('aria-valuenow')).toBe('47');
  await fireEvent.click(busyBtn);
  expect(made.runs).toHaveLength(0);

  made.client.emitUpdate({ revision: 2, snapshot: storeSnapshot('ready', { revision: 2 }) });
  await flushClientState();
  expect(view.getByRole('heading', { name: '업데이트를 마쳤어요' })).toBeTruthy();
  await fireEvent.click(view.getByRole('button', { name: '확인' }));
  expect(closed).toEqual([1]);
});

test('판 번호를 모르면 판 꼬리표를 숨기고 새 판으로 적는다', async () => {
  const { container, getByText } = await renderStore(storeSnapshot('available', { nextVersion: '—' }));
  expect(container.querySelector('.ink-upd-ver-tag')).toBeNull();
  expect(getByText('새 판')).toBeTruthy();
  expect(container.textContent).not.toContain('v—');
});

test('업데이트 창은 Store 채널 스냅숏일 때만 Store 화면을 쓴다', async () => {
  const { client } = makeClient();
  const { getByRole, queryByRole } = renderWithClient(UpdateFloatingWindow, { client });
  await flushClientState();

  client.emitUpdate({ revision: 1, snapshot: storeSnapshot('available', { revision: 1 }) });
  await flushClientState();
  expect(getByRole('button', { name: 'Store 열기' })).toBeTruthy();
  expect(queryByRole('button', { name: '오늘은 그만' })).toBeNull();

  client.emitUpdate({ revision: 2, snapshot: { ...storeSnapshot('available', { revision: 2 }), channel: 'win-exe', offerId: 'win:1:2.0.6:nsis' } });
  await flushClientState();
  expect(queryByRole('button', { name: 'Store 열기' })).toBeNull();
  expect(getByRole('button', { name: '오늘은 그만' })).toBeTruthy();
});

test('앱 상태를 읽기 전에는 설치할 수 없다', async () => {
  const made = makeClient();
  made.client.getState = () => new Promise(() => {});
  const { getByRole } = renderWithClient(UpdateFloatingWindow, { client: made.client, props: { update: storeSnapshot('available') } });
  await flushClientState();
  expect(getByRole('button', { name: '지금 업데이트' }).hasAttribute('disabled')).toBe(true);
});

test('설치 요청을 보낼 수 없으면 Store 열기로 안내하고, Store 실행 오류도 표시한다', async () => {
  const made = makeClient();
  made.client.run = async () => {
    throw new Error('unavailable');
  };
  const { getByRole, getByText } = renderWithClient(UpdateFloatingWindow, { client: made.client, props: { update: storeSnapshot('available') } });
  await flushClientState();
  await fireEvent.click(getByRole('button', { name: '지금 업데이트' }));
  await flushClientState();
  const open = getByRole('button', { name: 'Store 열기' });
  expect(isPrimary(open)).toBe(true);
  expect(getByText(/Store에서 바로 받을/)).toBeTruthy();
  await fireEvent.click(open);
  await flushClientState();
  expect(getByText('Microsoft Store를 열 수 없어요.')).toBeTruthy();
});
