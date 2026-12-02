// 설정 페이지 7곳(Capture/DrawBoard/Pin/Recording/Storage/Timer/Zoom) + FKeyVerifyCard 오류·롤백 및 i18n 검증
import { fireEvent } from '@testing-library/svelte';
import { afterEach, expect, test } from 'vitest';
import { createFakeClient } from '@screen-ink/client/fake';
import CapturePage from '../lib/screens/CapturePage.svelte';
import DrawBoardPage from '../lib/screens/DrawBoardPage.svelte';
import PinPage from '../lib/screens/PinPage.svelte';
import RecordingPage from '../lib/screens/RecordingPage.svelte';
import StoragePage from '../lib/screens/StoragePage.svelte';
import TimerPage from '../lib/screens/TimerPage.svelte';
import ZoomPage from '../lib/screens/ZoomPage.svelte';
import FKeyVerifyCard from '../lib/components/FKeyVerifyCard.svelte';
import koDict from '../lib/i18n/ko.json' with { type: 'json' };
import enDict from '../lib/i18n/en.json' with { type: 'json' };
import { flushClientState, renderWithClient } from './helpers.js';

/** @type {Array<() => void>} */
const cleanups = [];
afterEach(() => {
  while (cleanups.length) cleanups.pop()?.();
});

function trackUnhandled() {
  const unhandled = [];
  const onUnhandled = (e) => unhandled.push(e.reason);
  window.addEventListener('unhandledrejection', onUnhandled);
  cleanups.push(() => window.removeEventListener('unhandledrejection', onUnhandled));
  return unhandled;
}

/**
 * updateSetting이 reject되거나 { ok: false, error }를 반환하는 가짜 클라이언트를 만든다.
 * @param {Parameters<typeof createFakeClient>[0]} [clientOptions]
 * @param {{ mode?: 'reject' | 'logicalFalse', message?: string }} [failOpts]
 */
function makeFailingClient(clientOptions = {}, failOpts = {}) {
  const mode = failOpts.mode ?? 'reject';
  const message = failOpts.message ?? '설정 저장 거부';
  const base = createFakeClient(clientOptions);
  const logs = [];
  const client = {
    ...base,
    async updateSetting() {
      if (mode === 'logicalFalse') return { ok: false, error: message };
      throw new Error(message);
    },
    async uiLog(level, msg) {
      logs.push({ level, msg });
    },
  };
  return { client, logs, message };
}

test('CapturePage는 updateSetting 거부 시 오류 배너를 띄우고 Segmented·고정 크기 입력을 이전 값으로 되돌린다', async () => {
  const unhandled = trackUnhandled();
  const { client, logs, message } = makeFailingClient(
    { state: { settings: { 'capture.result': 'copy', 'capture.fixedWidth': 640 } } },
    { mode: 'reject', message: 'capture save boom' },
  );

  const { container } = renderWithClient(CapturePage, { client });
  await flushClientState();

  const resultRow = container.querySelector('[data-setting-id="capture.result"]');
  const radios = /** @type {NodeListOf<HTMLElement>} */ (resultRow?.querySelectorAll('.ink-seg-item'));
  expect(radios[0].getAttribute('data-state')).toBe('checked');

  await fireEvent.click(radios[1]); // 'save' 선택 시도
  await flushClientState();

  expect(unhandled).toEqual([]);
  const banner = container.querySelector('.ink-banner[data-kind="problem"]');
  expect(banner).toBeTruthy();
  expect(banner?.textContent).toContain(message);
  expect(radios[0].getAttribute('data-state')).toBe('checked');
  expect(radios[1].getAttribute('data-state')).not.toBe('checked');

  const widthInput = /** @type {HTMLInputElement} */ (container.querySelector('input[name="capture.fixedWidth"]'));
  widthInput.value = '800';
  await fireEvent.change(widthInput);
  await flushClientState();
  expect(widthInput.value).toBe('640');
  expect(logs.some((l) => l.level === 'warn' && l.msg.includes(message))).toBe(true);
});

test('DrawBoardPage는 updateSetting 논리 실패 시 오류 배너를 띄우고 펜 색상을 이전 값으로 되돌린다', async () => {
  const unhandled = trackUnhandled();
  const { client, logs, message } = makeFailingClient(
    { state: { settings: { 'draw.color': 'R' } } },
    { mode: 'logicalFalse', message: 'draw save denied' },
  );

  const { container } = renderWithClient(DrawBoardPage, { client });
  await flushClientState();

  const colorRow = container.querySelector('[data-setting-id="draw.color"]');
  const swatches = /** @type {NodeListOf<HTMLButtonElement>} */ (colorRow?.querySelectorAll('.ink-swatch'));
  const rBtn = swatches[0];
  const bBtn = Array.from(swatches).find((btn) => btn.textContent?.trim() === 'B');
  expect(rBtn.getAttribute('aria-checked')).toBe('true');
  expect(bBtn).toBeTruthy();

  await fireEvent.click(/** @type {HTMLElement} */ (bBtn));
  await flushClientState();

  expect(unhandled).toEqual([]);
  const banner = container.querySelector('.ink-banner[data-kind="problem"]');
  expect(banner?.textContent).toContain(message);
  expect(rBtn.getAttribute('aria-checked')).toBe('true');
  expect(bBtn?.getAttribute('aria-checked')).toBe('false');
  expect(logs.some((l) => l.level === 'warn' && l.msg.includes(message))).toBe(true);
});

test('PinPage는 updateSetting 거부 시 오류 배너를 띄우고 테두리 Segmented를 이전 값으로 되돌린다', async () => {
  const unhandled = trackUnhandled();
  const { client, logs, message } = makeFailingClient(
    { platform: 'windows', state: { settings: { 'topmost.border': 4 } } },
    { mode: 'reject', message: 'pin border failed' },
  );

  const { container } = renderWithClient(PinPage, { client });
  await flushClientState();

  const borderRow = container.querySelector('[data-setting-id="general.topmost"]');
  const items = /** @type {NodeListOf<HTMLElement>} */ (borderRow?.querySelectorAll('.ink-seg-item'));
  // [0]=끔, [1]=2px, [2]=4px, [3]=6px
  expect(items[2].getAttribute('data-state')).toBe('checked');

  await fireEvent.click(items[1]);
  await flushClientState();

  expect(unhandled).toEqual([]);
  expect(container.querySelector('.ink-banner[data-kind="problem"]')?.textContent).toContain(message);
  expect(items[2].getAttribute('data-state')).toBe('checked');
  expect(items[1].getAttribute('data-state')).not.toBe('checked');
  expect(logs.some((l) => l.level === 'warn' && l.msg.includes(message))).toBe(true);
});

test('RecordingPage는 updateSetting 거부 시 오류 배너를 띄우고 화질 Segmented를 이전 값으로 되돌린다', async () => {
  const unhandled = trackUnhandled();
  const { client, logs, message } = makeFailingClient(
    { platform: 'macos', state: { settings: { 'record.quality': 'standard' } } },
    { mode: 'reject', message: 'recording quality failed' },
  );

  const { container } = renderWithClient(RecordingPage, { client });
  await flushClientState();

  const qualityRow = container.querySelector('[data-setting-id="record.quality"]');
  const items = /** @type {NodeListOf<HTMLElement>} */ (qualityRow?.querySelectorAll('.ink-seg-item'));
  // [0]=high, [1]=standard, [2]=compact
  expect(items[1].getAttribute('data-state')).toBe('checked');

  await fireEvent.click(items[0]);
  await flushClientState();

  expect(unhandled).toEqual([]);
  expect(container.querySelector('.ink-banner[data-kind="problem"]')?.textContent).toContain(message);
  expect(items[1].getAttribute('data-state')).toBe('checked');
  expect(items[0].getAttribute('data-state')).not.toBe('checked');
  expect(logs.some((l) => l.level === 'warn' && l.msg.includes(message))).toBe(true);
});

test('StoragePage는 updateSetting 논리 실패 시 오류 배너를 띄우고 포맷과 파일명 규칙을 되돌린다', async () => {
  const unhandled = trackUnhandled();
  const { client, logs, message } = makeFailingClient(
    { state: { settings: { 'output.format': 'png', 'output.template': 'Shookshok_{yyyy}-{MM}-{dd}_{n}' } } },
    { mode: 'logicalFalse', message: 'storage update denied' },
  );

  const { container } = renderWithClient(StoragePage, { client });
  await flushClientState();

  const formatRow = container.querySelector('[data-setting-id="output.format"]');
  const formatItems = /** @type {NodeListOf<HTMLElement>} */ (formatRow?.querySelectorAll('.ink-seg-item'));
  expect(formatItems[0].getAttribute('data-state')).toBe('checked');

  await fireEvent.click(formatItems[1]); // jpg
  await flushClientState();
  expect(formatItems[0].getAttribute('data-state')).toBe('checked');
  expect(formatItems[1].getAttribute('data-state')).not.toBe('checked');

  const tplRow = container.querySelector('[data-setting-id="output.template"]');
  const tplItems = /** @type {NodeListOf<HTMLElement>} */ (tplRow?.querySelectorAll('.ink-seg-item'));
  expect(tplItems[0].getAttribute('data-state')).toBe('checked');
  await fireEvent.click(tplItems[1]); // seq
  await flushClientState();
  expect(tplItems[0].getAttribute('data-state')).toBe('checked');
  expect(tplItems[1].getAttribute('data-state')).not.toBe('checked');

  expect(unhandled).toEqual([]);
  expect(container.querySelector('.ink-banner[data-kind="problem"]')?.textContent).toContain(message);
  expect(logs.some((l) => l.level === 'warn' && l.msg.includes(message))).toBe(true);
});

test('TimerPage는 updateSetting 거부 시 오류 배너를 띄우고 기본 시간과 직접 입력 초를 이전 값으로 되돌린다', async () => {
  const unhandled = trackUnhandled();
  const { client, logs, message } = makeFailingClient(
    { state: { settings: { 'timer.defaultDurationSec': 300 } } },
    { mode: 'reject', message: 'timer save failed' },
  );

  const { container } = renderWithClient(TimerPage, { client });
  await flushClientState();

  const durationRow = container.querySelector('[data-setting-id="timer.defaultDurationSec"]');
  const items = /** @type {NodeListOf<HTMLElement>} */ (durationRow?.querySelectorAll('.ink-seg-item'));
  // [0]=1m, [1]=3m, [2]=5m(300), [3]=10m(600)
  expect(items[2].getAttribute('data-state')).toBe('checked');

  await fireEvent.click(items[3]);
  await flushClientState();

  expect(unhandled).toEqual([]);
  expect(container.querySelector('.ink-banner[data-kind="problem"]')?.textContent).toContain(message);
  expect(items[2].getAttribute('data-state')).toBe('checked');
  expect(items[3].getAttribute('data-state')).not.toBe('checked');
  const secInput = /** @type {HTMLInputElement} */ (durationRow?.querySelector('input[type="number"]'));
  expect(secInput.value).toBe('300');
  expect(logs.some((l) => l.level === 'warn' && l.msg.includes(message))).toBe(true);
});

test('ZoomPage는 updateSetting 거부 시 오류 배너를 띄우고 커서 스타일·미니맵 스위치를 이전 값으로 되돌린다', async () => {
  const unhandled = trackUnhandled();
  const { client, logs, message } = makeFailingClient(
    { state: { settings: { 'zoom.cursorStyle': 'brackets', 'zoom.minimap': true } } },
    { mode: 'reject', message: 'zoom save failed' },
  );

  const { container } = renderWithClient(ZoomPage, { client });
  await flushClientState();

  const tiles = /** @type {NodeListOf<HTMLButtonElement>} */ (container.querySelectorAll('.ink-cursor-tile'));
  expect(tiles[0].getAttribute('aria-checked')).toBe('true');
  await fireEvent.click(tiles[1]);
  await flushClientState();
  expect(tiles[0].getAttribute('aria-checked')).toBe('true');
  expect(tiles[1].getAttribute('aria-checked')).toBe('false');

  const minimapSwitch = /** @type {HTMLElement} */ (
    container.querySelector('[data-setting-id="zoom.minimap"] .ink-switch')
  );
  expect(minimapSwitch.getAttribute('data-state')).toBe('checked');
  await fireEvent.click(minimapSwitch);
  await flushClientState();
  expect(minimapSwitch.getAttribute('data-state')).toBe('checked');

  expect(unhandled).toEqual([]);
  expect(container.querySelector('.ink-banner[data-kind="problem"]')?.textContent).toContain(message);
  expect(logs.some((l) => l.level === 'warn' && l.msg.includes(message))).toBe(true);
});

test('FKeyVerifyCard는 fkey.verify 저장 실패 시 passed 상태로 남지 않고 오류를 표시하며 uiLog를 남긴다', async () => {
  const unhandled = trackUnhandled();
  const base = createFakeClient({ platform: 'macos' });
  const logs = [];
  const client = {
    ...base,
    async run(action, id, opts) {
      if (action === 'fkey.verify') throw new Error('verify save failed');
      return base.run(action, id, opts);
    },
    async uiLog(level, msg) {
      logs.push({ level, msg });
    },
  };

  const { container, getByRole } = renderWithClient(FKeyVerifyCard, {
    client,
    props: {
      platform: 'macos',
      keyboard: { fingerprint: 'fp-1', fkeyStatus: 'macMediaDefault', isLogitech: false },
      shortcuts: [{ id: 'region', scope: 'global', combo: 'F1' }],
    },
  });
  await flushClientState();

  await fireEvent.click(getByRole('button', { name: /눌러 확인/ }));
  await flushClientState();

  window.dispatchEvent(new KeyboardEvent('keydown', { key: 'F1', bubbles: true, cancelable: true }));
  await flushClientState();

  const card = container.querySelector('.ink-fkey-card');
  expect(card?.getAttribute('data-phase')).not.toBe('passed');
  const alertEl = container.querySelector('[role="alert"]');
  expect(alertEl?.textContent).toContain('verify save failed');
  expect(unhandled).toEqual([]);
  expect(logs.some((l) => l.level === 'warn' && l.msg.includes('verify save failed'))).toBe(true);
});

test('i18n 정리: 중복 키 error.ui.pdfFailed가 제거되고 확대 따라가기 잔존 표현이 없다', () => {
  expect('error.ui.pdfFailed' in koDict).toBe(false);
  expect('error.ui.pdfFailed' in enDict).toBe(false);
  expect(koDict['file.pdf.failed']).toBeTruthy();
  expect(enDict['file.pdf.failed']).toBeTruthy();

  expect(koDict['page.zoom.subtitle']).not.toContain('시선 추적');
  expect(enDict['page.zoom.subtitle'].toLowerCase()).not.toContain('follow mode');
  expect(koDict['help.troubleshoot.item3Desc']).not.toContain('따라가기');
});
