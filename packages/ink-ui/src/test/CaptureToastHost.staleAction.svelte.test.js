// 이전 토스트에서 보낸 명령의 응답이 늦게 와도, 그사이 새로 뜬 캡처 토스트를 닫으면 안 된다.
import { expect, test, vi } from 'vitest';
import { render } from '@testing-library/svelte';
import { tick } from 'svelte';
import CaptureToastHost from '../lib/screens/CaptureToastHost.svelte';
import { flushClientState } from './helpers.js';

test('토스트 A의 [탐색기에서 열기] 응답이 새 토스트 B가 뜬 뒤 도착해도 B를 닫지 않는다', async () => {
  /** @type {Array<(e: any) => void>} */
  const subs = [];
  /** @type {(v?: any) => void} */
  let resolveRun = () => {};
  const run = vi.fn((/** @type {string} */ action) => {
    if (action !== 'capture.openLastSaved') return Promise.resolve();
    return new Promise((r) => { resolveRun = r; });
  });
  const client = {
    getState: async () => ({ theme: 'light', lang: 'ko', platform: 'windows', settings: {}, shortcuts: [] }),
    subscribe(/** @type {any} */ fn) {
      subs.push(fn);
      return () => {};
    },
    run,
    uiLog: async () => {},
    reportCaptureToastBounds: async () => {},
    captureToastPause: async () => {},
    captureToastHidden: async () => {},
    captureToastFocusable: async () => {},
  };
  const emit = (/** @type {any} */ e) => subs.forEach((fn) => fn(e));
  const toast = (/** @type {number} */ id, /** @type {string} */ name) => ({
    type: 'captureToast',
    toast: { id, kind: 'both', duration: 'stay', savedName: name, targetFolder: 'C:/pics' },
  });

  const { container } = render(CaptureToastHost, { props: { client: /** @type {any} */ (client), position: 'inline' } });
  await flushClientState();

  emit(toast(1, 'a.png'));
  await tick();
  const reveal = [...container.querySelectorAll('button')].find((b) => b.textContent?.includes('탐색기에서 열기'));
  expect(reveal).toBeTruthy();
  /** @type {HTMLButtonElement} */ (reveal).click();
  await tick();
  expect(run).toHaveBeenCalledWith('capture.openLastSaved', 1);

  // A의 응답이 오기 전에 새 캡처 B가 뜬다
  emit(toast(2, 'b.png'));
  await tick();
  expect(container.textContent).toContain('b.png');

  resolveRun(undefined);
  await new Promise((r) => setTimeout(r, 400));
  await tick();
  expect(container.textContent).toContain('b.png');
});
