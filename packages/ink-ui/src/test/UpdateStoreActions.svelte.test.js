// UpdateStoreActions.svelte 런타임 시험(Microsoft Store 판 업데이트 단추):
// - 기본은 [지금 업데이트](강조)·[Store 열기] 두 단추, 누르면 update.install(offerId)·update.openStore
// - 핀·녹화·판서 중에는 [지금 업데이트]를 막고 이유를 보인다
// - 지금 업데이트가 실패하면(오류 스냅숏) "Store에서 받기" 안내로 바뀌고 [Store 열기]가 강조된다
// - 업데이트 창은 Store 채널 스냅숏에서만 이 단추를 쓴다
import { fireEvent } from '@testing-library/svelte';
import { expect, test } from 'vitest';
import { createFakeClient } from '@screen-ink/client/fake';
import UpdateStoreActions from '../lib/components/update/UpdateStoreActions.svelte';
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

/** @param {string} status @param {number} [revision] */
function storeSnapshot(status, revision = 1) {
  return {
    revision,
    offerId: 'store:2.0.6',
    actionKind: 'install',
    status,
    channel: 'win-store',
    currentVersion: '2.0.5',
    nextVersion: '2.0.6',
    signatureState: status === 'error' ? 'failed' : 'trusted',
    notes: { highlights: [], changes: [] },
    progress: { percent: 0, downloadedBytes: 0, totalBytes: 0, speedBytesPerSec: 0, etaSeconds: null },
    steps: { feed: 'done', download: 'wait', verify: 'wait', apply: 'wait' },
    error: status === 'error' ? { step: 'store', message: '앱 안에서 업데이트하지 못했어요' } : null,
  };
}

test('기본은 지금 업데이트가 강조된 두 단추이고 각각 설치·Store 열기를 보낸다', async () => {
  const { client, runs } = makeClient();
  const { getByRole } = renderWithClient(UpdateStoreActions, { client, props: { update: storeSnapshot('available') } });
  await flushClientState();

  const install = getByRole('button', { name: '지금 업데이트' });
  const open = getByRole('button', { name: 'Store 열기' });
  expect(install.classList.contains('is-primary')).toBe(true);
  expect(open.classList.contains('is-primary')).toBe(false);
  expect(install.hasAttribute('disabled')).toBe(false);

  await fireEvent.click(install);
  await fireEvent.click(open);
  expect(runs).toEqual([
    { action: 'update.install', opts: { offerId: 'store:2.0.6' } },
    { action: 'update.openStore', opts: undefined },
  ]);
});

test('핀·녹화·판서 중에는 지금 업데이트를 막고 이유를 보인다', async () => {
  for (const busy of [
    { pins: 2 },
    { recording: { active: true, elapsedMs: 1200 } },
    { recording: { active: false, phase: 'finalizing' } },
    { mode: { mode: 'draw', session: 3, board: false, monitorId: 1, startedMs: 0 } },
  ]) {
    const { client, runs } = makeClient(busy);
    const { getByRole, getByText, unmount } = renderWithClient(UpdateStoreActions, {
      client,
      props: { update: storeSnapshot('available') },
    });
    await flushClientState();
    const install = getByRole('button', { name: '지금 업데이트' });
    expect(install.hasAttribute('disabled')).toBe(true);
    expect(getByText(/설치 중 앱이 다시 시작/)).toBeTruthy();
    await fireEvent.click(install);
    expect(runs.filter((r) => r.action === 'update.install')).toHaveLength(0);
    unmount();
  }

  // 작업이 끝나면(상태 사건) 다시 누를 수 있다.
  const { client } = makeClient({ pins: 1 });
  const { getByRole } = renderWithClient(UpdateStoreActions, { client, props: { update: storeSnapshot('available') } });
  await flushClientState();
  client.emitState({ pins: 0 });
  await flushClientState();
  expect(getByRole('button', { name: '지금 업데이트' }).hasAttribute('disabled')).toBe(false);
});

test('지금 업데이트가 실패하면 Store에서 받기 안내로 바뀌고 Store 열기가 강조된다', async () => {
  const { client, runs } = makeClient();
  const { getByRole, getByText } = renderWithClient(UpdateStoreActions, { client, props: { update: storeSnapshot('error') } });
  await flushClientState();

  expect(getByText(/Store에서 받/)).toBeTruthy();
  const open = getByRole('button', { name: 'Store 열기' });
  const retry = getByRole('button', { name: '지금 업데이트' });
  expect(open.classList.contains('is-primary')).toBe(true);
  expect(retry.classList.contains('is-primary')).toBe(false);
  await fireEvent.click(open);
  expect(runs.map((r) => r.action)).toEqual(['update.openStore']);
});

test('설치 중에는 지금 업데이트 대신 진행 중 표시를 둔다', async () => {
  const { client, runs } = makeClient();
  const { getByRole, queryByRole } = renderWithClient(UpdateStoreActions, {
    client,
    props: { update: { ...storeSnapshot('applying'), progress: { percent: 47 } } },
  });
  await flushClientState();
  expect(queryByRole('button', { name: '지금 업데이트' })).toBeNull();
  const busyBtn = getByRole('button', { name: /설치하는 중/ });
  expect(busyBtn.textContent).toContain('47%');
  expect(busyBtn.hasAttribute('disabled')).toBe(true);
  await fireEvent.click(busyBtn);
  expect(runs).toHaveLength(0);
});

test('업데이트 창은 Store 채널 스냅숏일 때만 Store 단추를 쓴다', async () => {
  const { client } = makeClient();
  const { getByRole, queryByRole } = renderWithClient(UpdateFloatingWindow, { client });
  await flushClientState();

  client.emitUpdate({ revision: 1, snapshot: storeSnapshot('available', 1) });
  await flushClientState();
  expect(getByRole('button', { name: 'Store 열기' })).toBeTruthy();
  expect(queryByRole('button', { name: '오늘은 그만' })).toBeNull();

  client.emitUpdate({ revision: 2, snapshot: { ...storeSnapshot('available', 2), channel: 'win-exe', offerId: 'win:1:2.0.6:nsis' } });
  await flushClientState();
  expect(queryByRole('button', { name: 'Store 열기' })).toBeNull();
  expect(getByRole('button', { name: '오늘은 그만' })).toBeTruthy();
});

test('앱 상태를 읽기 전에는 설치할 수 없다', async () => {
  const { client } = makeClient();
  client.getState = () => new Promise(() => {});
  const { getByRole } = renderWithClient(UpdateStoreActions, { client, props: { update: storeSnapshot('available') } });
  await flushClientState();
  expect(getByRole('button', { name: '지금 업데이트' }).hasAttribute('disabled')).toBe(true);
});

test('설치 요청을 보낼 수 없으면 Store 열기로 안내하고, Store 실행 오류도 표시한다', async () => {
  const { client } = makeClient();
  client.run = async () => { throw new Error('unavailable'); };
  const { getByRole, getByText } = renderWithClient(UpdateStoreActions, { client, props: { update: storeSnapshot('available') } });
  await flushClientState();
  await fireEvent.click(getByRole('button', { name: '지금 업데이트' }));
  await flushClientState();
  const open = getByRole('button', { name: 'Store 열기' });
  expect(open.classList.contains('is-primary')).toBe(true);
  expect(getByText(/Store에서 받/)).toBeTruthy();
  await fireEvent.click(open);
  await flushClientState();
  expect(getByText('Microsoft Store를 열 수 없어요.')).toBeTruthy();
});
