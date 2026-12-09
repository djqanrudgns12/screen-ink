import { test } from 'node:test';
import assert from 'node:assert/strict';
import { mockIPC, mockWindows } from '@tauri-apps/api/mocks';
import { createTauriClient } from './tauri.js';

test('창 지정 사건은 해당 창에 한 번만 도착하고 전역 방송은 모든 구독 창에 도착한다', (t) => {
  globalThis.window = { crypto: globalThis.crypto };
  t.after(() => { delete globalThis.window; });
  const listeners = [];
  mockIPC((_cmd, registration) => {
    listeners.push(registration);
    return registration.handler;
  });
  function open(label, view) {
    mockWindows(label);
    const received = [];
    createTauriClient({ view }).subscribe((ev) => received.push(ev.type));
    return received;
  }
  function emit(event, label) {
    for (const entry of listeners) {
      if (entry.event !== event) continue;
      if (label && entry.target.kind !== 'Any' && entry.target.label !== label) continue;
      window.__TAURI_INTERNALS__.runCallback(entry.handler, { payload: {} });
    }
  }
  const first = open('ink-timer-1', 'timer');
  const second = open('ink-timer-2', 'timer');
  emit('screen-ink://timer-close-all', 'ink-timer-2');
  emit('screen-ink://state');
  assert.deepEqual(first, ['state']);
  assert.deepEqual(second, ['timerCloseAll', 'state']);

  const settings = open('ink-settings', 'settings');
  const popup = open('ink-update', 'update');
  emit('screen-ink://update', 'ink-update');
  emit('screen-ink://update');
  emit('screen-ink://update-check-finished');
  assert.deepEqual(settings, ['update', 'updateCheckFinished']);
  assert.deepEqual(popup, ['update', 'update', 'updateCheckFinished']);
});

test('C2-22: subscribe 전 run("island.ready") 호출 시에도 ensureHub().islandReady를 기다린 뒤 전송한다', async () => {
  /** @type {Array<{ cmd: string, args: any }>} */
  const invoked = [];
  let resolveIslandListen;
  const islandListenGate = new Promise((r) => {
    resolveIslandListen = r;
  });

  const client = createTauriClient({
    _invoke: async (cmd, args) => {
      invoked.push({ cmd, args });
      return undefined;
    },
    _listen: (name) => {
      if (name === 'screen-ink://island') {
        return islandListenGate.then(() => () => {});
      }
      return Promise.resolve(() => {});
    },
    _emitTo: async () => {},
  });

  let finished = false;
  const p = client.run('island.ready').then(() => {
    finished = true;
  });
  await Promise.resolve();
  assert.equal(finished, false, 'island listen 완료 전에는 run("island.ready")가 끝나지 않아야 한다');

  resolveIslandListen?.(undefined);
  await p;
  assert.equal(finished, true);
  assert.equal(invoked.length, 1);
  assert.equal(invoked[0].cmd, 'plugin:screen-ink|run');
  assert.equal(invoked[0].args.action, 'island.ready');
});

test('C2-22: reportIslandBounds 첫 emitTo 실패 시에도 대기 중이던 최신 bounds를 유실하지 않고 전송한다', async () => {
  /** @type {any[]} */
  const delivered = [];
  let rejectFirst;
  let callCount = 0;

  const client = createTauriClient({
    _invoke: async () => undefined,
    _listen: async () => () => {},
    _emitTo: (_target, _event, payload) => {
      callCount += 1;
      if (callCount === 1) {
        return new Promise((_res, rej) => {
          rejectFirst = rej;
        });
      }
      delivered.push(payload);
      return Promise.resolve();
    },
  });

  const p1 = client.reportIslandBounds({ x: 1, y: 1, w: 100, h: 40 });
  const p2 = client.reportIslandBounds({ x: 2, y: 2, w: 120, h: 40 });
  rejectFirst?.(new Error('emit failed'));
  await Promise.allSettled([p1, p2]);

  assert.deepEqual(delivered, [{ x: 2, y: 2, w: 120, h: 40 }]);
});

test('savePdf는 JSON 숫자 배열 대신 Raw Uint8Array 본문과 인코딩된 x-ink-name 헤더로 호출한다', async () => {
  /** @type {Array<{ cmd: string, args: any, options: any }>} */
  const calls = [];
  const client = createTauriClient({
    _invoke: async (cmd, args, options) => {
      calls.push({ cmd, args, options });
      return true;
    },
    _listen: async () => () => {},
    _emitTo: async () => {},
  });

  const backing = new Uint8Array([99, 0x25, 0x50, 0x44, 0x46, 88]);
  const sub = backing.subarray(1, 5);
  const ok = await client.savePdf(sub, '단축키 안내.pdf');
  assert.equal(ok, true);
  assert.equal(calls.length, 1);
  assert.equal(calls[0].cmd, 'plugin:screen-ink|save_pdf');
  assert.ok(calls[0].args instanceof Uint8Array);
  assert.deepEqual([...calls[0].args], [0x25, 0x50, 0x44, 0x46]);
  assert.equal(calls[0].options?.headers?.['x-ink-name'], encodeURIComponent('단축키 안내.pdf'));
});

test('관리자 통계 보고서는 원본 바이트+이름 머리글로, base64는 JSON으로, 링크는 주소 인자로 보낸다', async () => {
  /** @type {Array<{ cmd: string, args: any, options: any }>} */
  const calls = [];
  const client = createTauriClient({
    _invoke: async (cmd, args, options) => {
      calls.push({ cmd, args, options });
      return { saved: true, path: 'x' };
    },
    _listen: async () => () => {},
    _emitTo: async () => {},
  });

  const backing = new Uint8Array([9, 0x50, 0x4b, 3, 4, 9]);
  assert.deepEqual(await client.adminStatsSaveReport('리포트.xlsx', backing.subarray(1, 5)), { saved: true, path: 'x' });
  assert.equal(calls[0].cmd, 'plugin:screen-ink|admin_stats_save_report');
  assert.ok(calls[0].args instanceof Uint8Array);
  assert.deepEqual([...calls[0].args], [0x50, 0x4b, 3, 4]);
  assert.equal(calls[0].options?.headers?.['x-ink-name'], encodeURIComponent('리포트.xlsx'));

  await client.adminStatsSaveReport('a.csv', 'TWFu');
  assert.deepEqual(calls[1].args, { fileName: 'a.csv', base64: 'TWFu' });

  await client.adminStatsOpenLink('https://shookshok.link/');
  assert.equal(calls[2].cmd, 'plugin:screen-ink|admin_stats_open_link');
  assert.deepEqual(calls[2].args, { url: 'https://shookshok.link/' });
});

test('pinResizeStart는_direct_요청_플래그를_명령_인자로_전달한다', async () => {
  /** @type {Array<{ cmd: string, args: any }>} */
  const calls = [];
  const client = createTauriClient({
    _invoke: async (cmd, args) => {
      calls.push({ cmd, args });
      return { ok: true, direct: Boolean(args.direct) };
    },
    _listen: async () => () => {},
    _emitTo: async () => {},
  });

  await client.pinResizeStart(1, 'se', { left: 6, right: 6, top: 6, bottom: 6 }, false);
  await client.pinResizeStart(1, 'se');

  assert.equal(calls.length, 2);
  assert.equal(calls[0].cmd, 'plugin:screen-ink|pin_resize_start');
  assert.equal(calls[0].args.direct, false);
  assert.equal(calls[1].cmd, 'plugin:screen-ink|pin_resize_start');
  assert.equal(calls[1].args.direct, true);
});

test('updateSetting 연타 시 역전된 이전 revision 응답은 최신 UI 상태를 덮지 않는다', async () => {
  /** @type {Array<(res: any) => void>} */
  const resolvers = [];
  const client = createTauriClient({
    _invoke: (cmd) => {
      if (cmd === 'plugin:screen-ink|update_setting') {
        return new Promise((resolve) => {
          resolvers.push(resolve);
        });
      }
      return Promise.resolve(undefined);
    },
    _listen: async () => () => {},
    _emitTo: async () => {},
  });

  const pA = client.updateSetting('draw.width', 4);
  const pB = client.updateSetting('draw.width', 8);

  // B(rev 11)가 먼저 도착하고, A(rev 10)가 나중에 도착
  resolvers[1]({ ok: true, error: null, state: { settingsRevision: 11, settings: { 'draw.width': 8 } } });
  const resB = await pB;
  assert.equal(resB.ok, true);
  assert.equal(resB.stale, undefined);
  assert.equal(resB.state.settings['draw.width'], 8);

  resolvers[0]({ ok: true, error: null, state: { settingsRevision: 10, settings: { 'draw.width': 4 } } });
  const resA = await pA;
  assert.equal(resA.stale, true);
  assert.equal(resA.state.settingsRevision, 11);
  assert.equal(resA.state.settings['draw.width'], 8);

  // 실패 롤백 응답(rev 12)은 최신 revision이므로 무시되지 않고 그대로 전달된다
  const pC = client.updateSetting('draw.width', 12);
  resolvers[2]({ ok: false, error: '저장 실패', state: { settingsRevision: 12, settings: { 'draw.width': 8 } } });
  const resC = await pC;
  assert.equal(resC.ok, false);
  assert.equal(resC.stale, undefined);
  assert.equal(resC.state.settingsRevision, 12);
});

test('subscribe state 이벤트로 최신 revision을 본 뒤 도착한 구 revision updateSetting 응답도 stale로 표시한다', async () => {
  /** @type {Record<string, (e: { payload: any }) => void>} */
  const listeners = {};
  let resolveReq;
  const client = createTauriClient({
    _invoke: (cmd) => {
      if (cmd === 'plugin:screen-ink|update_setting') {
        return new Promise((resolve) => {
          resolveReq = resolve;
        });
      }
      return Promise.resolve(undefined);
    },
    _listen: async (name, cb) => {
      listeners[name] = cb;
      return () => {};
    },
    _emitTo: async () => {},
  });

  const unsub = client.subscribe(() => {});
  const pOld = client.updateSetting('draw.width', 4);
  listeners['screen-ink://state']({ payload: { settingsRevision: 20, settings: { 'draw.width': 10 } } });
  resolveReq({ ok: true, error: null, state: { settingsRevision: 19, settings: { 'draw.width': 4 } } });
  const resOld = await pOld;
  assert.equal(resOld.stale, true);
  assert.equal(resOld.state.settingsRevision, 20);
  assert.equal(resOld.state.settings['draw.width'], 10);
  unsub();
});

test('pinFullText·pinUpdateText 커맨드 전달과 pin 뷰의 pin-edit 이벤트 구독을 지원한다', async () => {
  /** @type {Array<{ cmd: string, args: any }>} */
  const calls = [];
  /** @type {Record<string, (e: { payload: any }) => void>} */
  const listeners = {};
  const client = createTauriClient({
    view: 'pin',
    _invoke: async (cmd, args) => {
      calls.push({ cmd, args });
      if (cmd === 'plugin:screen-ink|pin_full_text') return '전체 원문';
      if (cmd === 'plugin:screen-ink|pin_update_text') {
        return { text: args.text, truncatedLines: 0, truncatedChars: false, trimmedBytes: false };
      }
      return undefined;
    },
    _listen: async (name, cb) => {
      listeners[name] = cb;
      return () => {};
    },
    _emitTo: async () => {},
  });

  const received = [];
  const unsub = client.subscribe((ev) => received.push(ev));

  assert.equal(await client.pinFullText(7), '전체 원문');
  const updated = await client.pinUpdateText(7, '다듬은 문구');
  assert.equal(updated.text, '다듬은 문구');
  assert.equal(calls[0].cmd, 'plugin:screen-ink|pin_full_text');
  assert.deepEqual(calls[0].args, { id: 7 });
  assert.equal(calls[1].cmd, 'plugin:screen-ink|pin_update_text');
  assert.deepEqual(calls[1].args, { id: 7, text: '다듬은 문구' });

  assert.equal(typeof listeners['screen-ink://pin-edit'], 'function');
  listeners['screen-ink://pin-edit']({ payload: { id: 7 } });
  assert.deepEqual(received, [{ type: 'pinEdit', id: 7 }]);
  unsub();
});

test('takePendingSettingsTab은 take_pending_settings_tab 명령을 호출해 대기 탭을 반환한다', async () => {
  /** @type {Array<{ cmd: string, args: any }>} */
  const calls = [];
  const client = createTauriClient({
    view: 'settings',
    _invoke: async (cmd, args) => {
      calls.push({ cmd, args });
      return 'clipboard';
    },
    _listen: async () => () => {},
    _emitTo: async () => {},
  });

  const tab = await client.takePendingSettingsTab();
  assert.equal(tab, 'clipboard');
  assert.equal(calls.length, 1);
  assert.equal(calls[0].cmd, 'plugin:screen-ink|take_pending_settings_tab');
});
