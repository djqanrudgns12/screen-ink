// 맥의 비활성 패널에서는 웹뷰가 옛 클릭 자리로 mouseenter를 만들어 내고 mouseleave는 보내지 않는다.
// 앱이 실제 커서 안/밖을 알려 주는 환경에서는 그 신호만 믿어야 카드가 제시간에 닫힌다.
import { afterEach, beforeEach, expect, test, vi } from 'vitest';
import { render } from '@testing-library/svelte';
import { tick } from 'svelte';
import CaptureToastHost from '../lib/screens/CaptureToastHost.svelte';

beforeEach(() => {
  vi.useFakeTimers({
    toFake: ['setTimeout', 'clearTimeout', 'requestAnimationFrame', 'cancelAnimationFrame', 'performance', 'Date'],
  });
});

afterEach(() => {
  vi.useRealTimers();
});

async function mountToast(/** @type {string} */ platform) {
  /** @type {Array<(e: any) => void>} */
  const subs = [];
  const run = vi.fn(async (/** @type {string} */ _action, /** @type {any} */ _id) => {});
  const client = {
    getState: async () => ({ theme: 'light', lang: 'ko', platform, settings: {}, shortcuts: [] }),
    subscribe(/** @type {any} */ fn) {
      subs.push(fn);
      return () => {};
    },
    run,
    uiLog: async () => {},
    reportCaptureToastBounds: async () => {},
  };
  const { container } = render(CaptureToastHost, { props: { client: /** @type {any} */ (client) } });
  await vi.advanceTimersByTimeAsync(0);
  const emit = async (/** @type {any} */ e) => {
    subs.forEach((fn) => fn(e));
    await tick();
  };
  return {
    emit,
    show: (/** @type {number} */ id) =>
      emit({ type: 'captureToast', toast: { id, kind: 'both', duration: '3s', savedName: `${id}.png`, targetFolder: '/pics' } }),
    hover: (/** @type {boolean} */ inside) => emit({ type: 'captureToastHover', inside }),
    card: () => container.querySelector('.ink-toast-card'),
    dom: async (/** @type {string} */ type) => {
      container.querySelector('.ink-toast-card')?.dispatchEvent(new MouseEvent(type));
      await tick();
    },
    wait: async (/** @type {number} */ ms) => {
      await vi.advanceTimersByTimeAsync(ms);
      await tick();
    },
    closed: (/** @type {number} */ id) => run.mock.calls.some(([a, i]) => a === 'captureToast.hidden' && i === id),
  };
}

test('앱이 커서가 밖이라고 알린 뒤 웹뷰가 만든 mouseenter는 카드를 붙잡지 못한다', async () => {
  const h = await mountToast('macos');
  await h.show(1);
  await h.hover(true);
  await h.hover(false);
  await h.wait(4000);
  expect(h.closed(1)).toBe(true);

  await h.show(2);
  await h.wait(200);
  await h.dom('mouseenter');
  await h.wait(3500);
  expect(h.closed(2)).toBe(true);
  expect(h.card()).toBeNull();
});

test('앱이 커서가 카드 위라고 알리면 멈추고, 벗어나면 다시 줄어 닫힌다', async () => {
  const h = await mountToast('macos');
  await h.show(1);
  await h.wait(500);
  await h.hover(true);
  await h.wait(10000);
  expect(h.card()).not.toBeNull();
  await h.dom('mouseleave');
  await h.wait(4000);
  expect(h.card()).not.toBeNull();
  await h.hover(false);
  await h.wait(3500);
  expect(h.closed(1)).toBe(true);
});

test('커서가 카드 자리에 머문 채 새 카드가 와도 멈춘 상태를 이어 간다', async () => {
  const h = await mountToast('macos');
  await h.show(1);
  await h.hover(true);
  await h.show(2);
  await h.wait(10000);
  expect(h.closed(2)).toBe(false);
  await h.hover(false);
  await h.wait(3500);
  expect(h.closed(2)).toBe(true);
});

test('앱이 알려 주지 않는 환경(Windows·미리보기)은 웹뷰의 마우스 올림을 그대로 쓴다', async () => {
  const h = await mountToast('windows');
  await h.show(1);
  await h.wait(500);
  await h.dom('mouseenter');
  await h.wait(10000);
  expect(h.card()).not.toBeNull();
  await h.dom('mouseleave');
  await h.wait(3500);
  expect(h.closed(1)).toBe(true);
});
