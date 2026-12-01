// Svelte 컴포넌트 런타임 시험(L2) 공통 보조 함수
import { tick } from 'svelte';
import { render } from '@testing-library/svelte';
import { vi } from 'vitest';
import { createFakeClient } from '@screen-ink/client/fake';

/**
 * 가짜 클라이언트(`@screen-ink/client/fake`)와 함께 Svelte 컴포넌트를 마운트한다.
 *
 * @template {import('svelte').Component<any>} C
 * @param {C} Component
 * @param {{
 *   client?: ReturnType<typeof createFakeClient>,
 *   clientOptions?: Parameters<typeof createFakeClient>[0],
 *   props?: Record<string, any>,
 *   target?: HTMLElement,
 *   baseElement?: HTMLElement,
 * }} [options]
 */
export function renderWithClient(Component, options = {}) {
  const { client: givenClient, clientOptions, props = {}, ...renderOptions } = options;
  const client = givenClient ?? createFakeClient(clientOptions);
  const rendered = render(Component, {
    ...renderOptions,
    props: { client, ...props },
  });
  return { ...rendered, client };
}

/**
 * 마운트 직후의 비동기 `client.getState()` 마이크로태스크와 Svelte DOM 갱신을 한 번에 비운다.
 */
export async function flushClientState() {
  await Promise.resolve();
  await Promise.resolve();
  await tick();
}

/**
 * PointerEvent 생성 보조. happy-dom에서 일관된 기본 좌표를 채운다.
 *
 * @param {string} type
 * @param {PointerEventInit} [init]
 * @returns {PointerEvent}
 */
export function createPointerEvent(type, init = {}) {
  return new PointerEvent(type, {
    bubbles: true,
    cancelable: true,
    pointerId: 1,
    pointerType: 'mouse',
    isPrimary: true,
    button: 0,
    buttons: type === 'pointerup' || type === 'pointercancel' || type === 'lostpointercapture' ? 0 : 1,
    clientX: 0,
    clientY: 0,
    pressure: type === 'pointerup' || type === 'pointercancel' || type === 'lostpointercapture' ? 0 : 0.5,
    ...init,
  });
}

/**
 * 대상 요소의 포인터 캡처를 해제하고 `lostpointercapture` 이벤트를 디스패치한다.
 * (`pointerup`을 놓치고 포인터 캡처가 OS/브라우저에 의해 끊긴 상황을 재현할 때 사용한다.)
 *
 * @param {Element} target
 * @param {PointerEventInit} [init]
 * @returns {boolean}
 */
export function dispatchLostPointerCapture(target, init = {}) {
  const pointerId = init.pointerId ?? 1;
  if (typeof target.hasPointerCapture === 'function' && target.hasPointerCapture(pointerId)) {
    try {
      target.releasePointerCapture(pointerId);
    } catch {
      // 이미 해제된 경우 무시
    }
  }
  return target.dispatchEvent(
    createPointerEvent('lostpointercapture', {
      bubbles: true,
      cancelable: false,
      pointerId,
      buttons: 0,
      pressure: 0,
      ...init,
    }),
  );
}

/**
 * 가짜 타이머 사용 보조.
 *
 * 사용법:
 * ```js
 * import { afterEach, test } from 'vitest';
 * import { setupFakeTimers } from './helpers.js';
 *
 * let timers;
 * afterEach(() => timers?.restore());
 *
 * test('1초 polling 검증', async () => {
 *   timers = setupFakeTimers();
 *   // ... 컴포넌트 마운트 ...
 *   await timers.advance(1000);
 * });
 * ```
 */
export function setupFakeTimers() {
  vi.useFakeTimers();
  return {
    /** @param {number} ms */
    async advance(ms) {
      await vi.advanceTimersByTimeAsync(ms);
      await tick();
    },
    async runPending() {
      await vi.runOnlyPendingTimersAsync();
      await tick();
    },
    restore() {
      vi.useRealTimers();
    },
  };
}
