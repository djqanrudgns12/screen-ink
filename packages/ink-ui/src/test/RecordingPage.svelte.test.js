// RecordingPage.svelte 런타임 시험(L2):
// C2-18: 없는 필드 s.perms?.microphone 대신 실제 s.microphone 필드로 권한 배너 표시 검증
import { expect, test } from 'vitest';
import { createFakeClient } from '@screen-ink/client/fake';
import RecordingPage from '../lib/screens/RecordingPage.svelte';
import { flushClientState, renderWithClient } from './helpers.js';

function createRecordingClient(initialMic) {
  let state = {
    platform: 'macos',
    settings: {},
    shortcuts: [],
    microphone: initialMic,
    readonly: false,
  };
  /** @type {Set<(ev: any) => void>} */
  const listeners = new Set();
  /** @type {string[]} */
  const runCalls = [];
  const base = createFakeClient({ state });

  const client = {
    ...base,
    async getState() {
      return state;
    },
    subscribe(fn) {
      listeners.add(fn);
      return () => {
        listeners.delete(fn);
      };
    },
    async run(action) {
      runCalls.push(action);
      return null;
    },
    async audioInputs() {
      return [];
    },
  };

  function emitMic(nextMic) {
    state = { ...state, microphone: nextMic };
    for (const fn of [...listeners]) {
      fn({ type: 'state', state });
    }
  }

  return { client, runCalls, emitMic };
}

test('RecordingPage는 microphone이 denied일 때 권한 배너를 표시하고 버튼 클릭 시 perm.microphone을 호출하며 granted 전환 시 숨긴다', async () => {
  const { client, runCalls, emitMic } = createRecordingClient('denied');
  const { container } = renderWithClient(RecordingPage, { client });
  await flushClientState();

  const banner = container.querySelector('.ink-mic-perm-note');
  expect(banner).not.toBeNull();
  const btn = banner?.querySelector('button');
  expect(btn).not.toBeNull();
  btn?.click();
  expect(runCalls).toContain('perm.microphone');

  emitMic('granted');
  await flushClientState();
  expect(container.querySelector('.ink-mic-perm-note')).toBeNull();
});

test('RecordingPage는 microphone이 notDetermined일 때 배너를 표시하고 unsupported일 때는 표시하지 않는다', async () => {
  const askHarness = createRecordingClient('notDetermined');
  const askView = renderWithClient(RecordingPage, { client: askHarness.client });
  await flushClientState();
  expect(askView.container.querySelector('.ink-mic-perm-note')).not.toBeNull();

  const unsupHarness = createRecordingClient('unsupported');
  const unsupView = renderWithClient(RecordingPage, { client: unsupHarness.client });
  await flushClientState();
  expect(unsupView.container.querySelector('.ink-mic-perm-note')).toBeNull();
});
