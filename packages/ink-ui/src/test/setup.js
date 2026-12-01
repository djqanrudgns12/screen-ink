// 컴포넌트 런타임 시험(L2) 공통 셋업 및 happy-dom 최소 폴리필
import { cleanup, setup } from '@testing-library/svelte';
import { afterEach, beforeEach } from 'vitest';

beforeEach(async () => {
  await setup();
  return () => {
    try {
      cleanup();
    } catch (err) {
      if (err instanceof Error && err.message.includes('effect_update_depth_exceeded')) {
        // 의도된 반응성 루프 재현 시험(test.fails) 직후 Svelte 5의 잔류 batch 정리에서
        // 동일 오류가 재발생할 수 있으므로 DOM만 비우고 테스트 실행 자체를 오염시키지 않는다.
        if (typeof document !== 'undefined') {
          document.body.innerHTML = '';
        }
        return;
      }
      throw err;
    }
  };
});

// 1) requestAnimationFrame / cancelAnimationFrame: 없을 때만 setTimeout 기반으로 보강(가짜 타이머 호환)
if (typeof globalThis.requestAnimationFrame !== 'function') {
  globalThis.requestAnimationFrame = (cb) =>
    setTimeout(() => cb(typeof performance !== 'undefined' ? performance.now() : Date.now()), 16);
}
if (typeof globalThis.cancelAnimationFrame !== 'function') {
  globalThis.cancelAnimationFrame = (id) => clearTimeout(id);
}

// 2) PointerEvent: 없는 환경에서만 MouseEvent 기반 최소 폴리필 제공
if (typeof globalThis.PointerEvent !== 'function' && typeof globalThis.MouseEvent === 'function') {
  class PolyfillPointerEvent extends globalThis.MouseEvent {
    /**
     * @param {string} type
     * @param {PointerEventInit} [init]
     */
    constructor(type, init = {}) {
      super(type, init);
      this.pointerId = init.pointerId ?? 0;
      this.width = init.width ?? 1;
      this.height = init.height ?? 1;
      this.pressure = init.pressure ?? (init.buttons ? 0.5 : 0);
      this.tangentialPressure = init.tangentialPressure ?? 0;
      this.tiltX = init.tiltX ?? 0;
      this.tiltY = init.tiltY ?? 0;
      this.twist = init.twist ?? 0;
      this.pointerType = init.pointerType ?? 'mouse';
      this.isPrimary = init.isPrimary ?? true;
    }

    getCoalescedEvents() {
      return [];
    }
  }
  globalThis.PointerEvent = /** @type {any} */ (PolyfillPointerEvent);
}

// 3) Element.prototype pointer capture API: 없을 때만 WeakMap 기반으로 보강
if (typeof globalThis.Element === 'function') {
  /** @type {WeakMap<Element, Set<number>>} */
  const fallbackCaptures = new WeakMap();
  const proto = globalThis.Element.prototype;
  let installedFallback = false;

  if (typeof proto.setPointerCapture !== 'function') {
    installedFallback = true;
    proto.setPointerCapture = function setPointerCapture(pointerId) {
      let set = fallbackCaptures.get(this);
      if (!set) {
        set = new Set();
        fallbackCaptures.set(this, set);
      }
      set.add(pointerId);
    };
  }

  if (typeof proto.releasePointerCapture !== 'function') {
    installedFallback = true;
    proto.releasePointerCapture = function releasePointerCapture(pointerId) {
      fallbackCaptures.get(this)?.delete(pointerId);
    };
  }

  if (typeof proto.hasPointerCapture !== 'function') {
    installedFallback = true;
    proto.hasPointerCapture = function hasPointerCapture(pointerId) {
      return Boolean(fallbackCaptures.get(this)?.has(pointerId));
    };
  }

  if (installedFallback) {
    afterEach(() => {
      // 테스트 간 캡처 상태가 남지 않도록 DOM 트리의 활성 캡처를 정리한다.
      for (const el of document.querySelectorAll('*')) {
        fallbackCaptures.delete(el);
      }
    });
  }
}
