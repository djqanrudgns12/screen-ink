// RecordingPage.svelte 런타임 시험(L2):
// C2-18: 없는 필드 s.perms?.microphone 대신 실제 s.microphone 필드로 권한 배너 표시 검증
import { expect, test, vi } from 'vitest';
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

test('RecordingPage는 느린 초기 audioInputs 응답이 나중에 도착한 최신 마이크 목록을 덮어쓰지 않는다', async () => {
  let reqCount = 0;
  /** @type {Array<(list: any) => void>} */
  const resolvers = [];
  const base = createFakeClient({ platform: 'macos' });
  const client = {
    ...base,
    async getState() {
      const s = await base.getState();
      return {
        ...s,
        settings: { ...s.settings, 'record.mic': true },
        microphone: 'granted',
        readonly: false,
      };
    },
    async audioInputs() {
      reqCount += 1;
      return new Promise((resolve) => {
        resolvers.push(resolve);
      });
    },
  };

  const { getByRole } = renderWithClient(RecordingPage, { client });
  await vi.waitFor(() => {
    expect(getByRole('button', { name: '바꾸기' })).toBeTruthy();
  });
  expect(reqCount).toBe(1);

  // [바꾸기] 단추를 눌러 2번째 요청 시작
  const changeBtn = getByRole('button', { name: '바꾸기' });
  changeBtn.click();
  await flushClientState();
  expect(reqCount).toBe(2);

  // 2번째(최신) 요청이 먼저 도착
  resolvers[1]([{ id: 'usb-new', label: '새 USB 마이크' }]);
  await flushClientState();
  expect(document.body.textContent).toContain('새 USB 마이크');

  // 1번째(구) 요청이 뒤늦게 도착해도 새 목록을 덮어쓰지 않는다
  resolvers[0]([{ id: 'old-mic', label: '오래된 마이크' }]);
  await flushClientState();
  expect(document.body.textContent).toContain('새 USB 마이크');
  expect(document.body.textContent).not.toContain('오래된 마이크');
});

test('RecordingPage는 readonly일 때 Segmented 단추가 비활성화되고 updateSetting을 호출하지 않는다', async () => {
  const base = createFakeClient({ platform: 'macos' });
  let updateCalls = 0;
  const client = {
    ...base,
    async getState() {
      const s = await base.getState();
      return {
        ...s,
        settings: { ...s.settings, 'record.quality': 'standard', 'record.maxResolution': 'original', 'record.fps': 30 },
        microphone: 'granted',
        readonly: true,
      };
    },
    async updateSetting(path, value) {
      updateCalls += 1;
      return base.updateSetting(path, value);
    },
  };

  const { container } = renderWithClient(RecordingPage, { client });
  await flushClientState();

  const segs = container.querySelectorAll('.ink-seg');
  expect(segs.length).toBe(3);
  for (const seg of segs) {
    expect(seg.hasAttribute('data-disabled')).toBe(true);
  }
  const radioItems = container.querySelectorAll('.ink-seg-item');
  for (const item of radioItems) {
    /** @type {HTMLButtonElement} */ (item).click();
  }
  await flushClientState();
  expect(updateCalls).toBe(0);
});
