// UpdateFloatingWindow.svelte 런타임 시험:
// - 다운로드 오류 시 "브라우저에서 직접 받기" 대체 액션 노출 및 update.openReleaseNotes 호출
// - 오류 직후 "다시 시도" 버튼 1.5초 쿨다운으로 연타 차단
// - 2회 연속 다운로드 실패 시 안내 문구 표시 및 "브라우저에서 직접 받기" 강조 승격
import { fireEvent } from '@testing-library/svelte';
import { afterEach, expect, test } from 'vitest';
import { createFakeClient } from '@screen-ink/client/fake';
import UpdateFloatingWindow from '../lib/screens/UpdateFloatingWindow.svelte';
import { flushClientState, renderWithClient, setupFakeTimers } from './helpers.js';

/** @type {ReturnType<typeof setupFakeTimers> | null} */
let timers = null;

afterEach(() => {
  timers?.restore();
  timers = null;
});

function makeUpdateClient() {
  const base = createFakeClient({ state: { channel: 'direct', version: '1.9.1', platform: 'windows' } });
  /** @type {Array<(e: any) => void>} */
  const subs = [];
  /** @type {Array<{ action: string, opts: any }>} */
  const runs = [];
  const client = {
    ...base,
    subscribe(fn) {
      subs.push(fn);
      return () => {
        const idx = subs.indexOf(fn);
        if (idx >= 0) subs.splice(idx, 1);
      };
    },
    async getUpdateState() {
      return null;
    },
    async run(action, _id, opts) {
      runs.push({ action: String(action), opts });
      return undefined;
    },
    emitUpdate(update) {
      for (const fn of [...subs]) fn({ type: 'update', update });
    },
  };
  return { client, runs };
}

function downloadErrorSnapshot(revision) {
  return {
    revision,
    offerId: 'win:35:1.9.9:nsis',
    actionKind: 'install',
    status: 'error',
    channel: 'win-exe',
    currentVersion: '1.9.1',
    nextVersion: '1.9.9',
    releaseDate: '2026-12-07',
    sizeBytes: 11637642,
    signatureState: 'failed',
    releaseUrl: 'https://github.com/djqanrudgns12/screen-ink/releases/tag/v1.9.9',
    notes: { highlights: ['개선'], changes: [] },
    progress: { percent: 0, downloadedBytes: 0, totalBytes: 11637642, speedBytesPerSec: 0, etaSeconds: null },
    steps: { feed: 'done', download: 'error', verify: 'wait', apply: 'wait' },
    error: { step: 'download', message: 'update.fetch.httpStatus' },
  };
}

test('다운로드 실패 시 재시도 연타를 쿨다운으로 막고 브라우저에서 직접 받기를 제공한다', async () => {
  timers = setupFakeTimers();
  const { client, runs } = makeUpdateClient();
  const { getByRole, unmount } = renderWithClient(UpdateFloatingWindow, { client });
  await flushClientState();

  client.emitUpdate(downloadErrorSnapshot(2));
  await flushClientState();

  // 1) 브라우저에서 직접 받기 버튼이 오류 상태에서도 바로 노출된다
  const manualBtn = getByRole('button', { name: '브라우저에서 직접 받기' });
  await fireEvent.click(manualBtn);
  expect(runs.map((r) => r.action)).toContain('update.openReleaseNotes');

  // 2) 오류 직후 1.5초 쿨다운 중에는 다시 시도 연타가 차단된다
  const retryBtn = getByRole('button', { name: '다시 시도' });
  expect(retryBtn.hasAttribute('disabled')).toBe(true);
  await fireEvent.click(retryBtn);
  expect(runs.filter((r) => r.action === 'update.retry').length).toBe(0);

  // 3) 쿨다운(1500ms) 경과 후에는 다시 시도 가능
  await timers.advance(1500);
  expect(retryBtn.hasAttribute('disabled')).toBe(false);
  await fireEvent.click(retryBtn);
  expect(runs.filter((r) => r.action === 'update.retry').length).toBe(1);

  unmount();
});

test('2회 연속 다운로드 실패 시 차단 안내 문구와 브라우저에서 직접 받기 주 버튼을 강조한다', async () => {
  timers = setupFakeTimers();
  const { client } = makeUpdateClient();
  const { getByRole, getByText, unmount } = renderWithClient(UpdateFloatingWindow, { client });
  await flushClientState();

  client.emitUpdate(downloadErrorSnapshot(2));
  await flushClientState();

  client.emitUpdate({
    ...downloadErrorSnapshot(3),
    status: 'downloading',
    error: null,
    steps: { feed: 'done', download: 'active', verify: 'wait', apply: 'wait' },
  });
  await flushClientState();

  client.emitUpdate(downloadErrorSnapshot(4));
  await flushClientState();

  expect(getByText(/브라우저에서 직접 받아/)).toBeTruthy();
  const manualBtn = getByRole('button', { name: '브라우저에서 직접 받기' });
  expect(manualBtn.classList.contains('ink-upd-btn-primary')).toBe(true);

  unmount();
});

test('Tahoe Floating Studio Dock는 최대 3건의 1줄 요약을 주얼 아이콘과 함께 표시한다', async () => {
  const { client } = makeUpdateClient();
  const { container, getByText, queryByText, unmount } = renderWithClient(UpdateFloatingWindow, { client });
  await flushClientState();

  client.emitUpdate({
    revision: 2,
    offerId: 'win:40:2.0.6:nsis',
    actionKind: 'install',
    status: 'available',
    channel: 'win-exe',
    currentVersion: '2.0.5',
    nextVersion: '2.0.6',
    releaseDate: '2026-12-10',
    sizeBytes: 7759462,
    signatureState: 'trusted',
    releaseUrl: 'https://github.com/djqanrudgns12/screen-ink/releases/tag/v2.0.6',
    notes: {
      highlights: ['첫째', '둘째'],
      changes: ['셋째', '넷째'],
      items: [
        { category: 'feature', title: '클립보드 보관함', summary: '최근 복사한 글과 그림을 한곳에서 바로 다시 써요' },
        { category: 'feature', title: '요소 라이브러리', summary: '캡처·판서에 도형과 아이콘을 검색해 넣어요' },
        { category: 'polish', title: '테두리 없는 타이머', summary: '크기를 자유롭게 바꾸고 화면에 띄워 둬요' },
        { category: 'fix', title: '네 번째 숨김 항목', summary: '이 줄은 전체 이력으로 넘겨져야 해요' },
      ],
      totalCount: 5,
    },
    progress: { percent: 0, downloadedBytes: 0, totalBytes: 7759462, speedBytesPerSec: 0, etaSeconds: null },
    steps: { feed: 'done', download: 'wait', verify: 'wait', apply: 'wait' },
    error: null,
  });
  await flushClientState();

  expect(getByText('클립보드 보관함')).toBeTruthy();
  expect(getByText('요소 라이브러리')).toBeTruthy();
  expect(getByText('테두리 없는 타이머')).toBeTruthy();
  expect(queryByText('네 번째 숨김 항목')).toBeNull();
  expect(container.querySelectorAll('.ink-upd-note-row').length).toBe(3);
  expect(container.querySelectorAll('.ink-upd-jewel').length).toBe(3);
  expect(getByText('전체 이력 · 5건')).toBeTruthy();

  unmount();
});
