// DrawCanvas.svelte 런타임 시험(L2):
// (a) 정상 pointerdown -> pointermove -> pointerup 제스처 완주 스모크
// (b) pointerdown -> lostpointercapture(pointerup 없음) -> 새 pointerdown 시 제스처 고착 재현 검증
import { expect, test } from 'vitest';
import DrawCanvas from '../lib/components/DrawCanvas.svelte';
import { createInkEngine } from '../lib/ink/inkEngine.js';
import { render } from '@testing-library/svelte';
import { tick } from 'svelte';
import { createPointerEvent, dispatchLostPointerCapture } from './helpers.js';

test('DrawCanvas 정상 pointerdown → pointermove → pointerup 시 획이 생성되고 제스처가 해제된다', async () => {
  const engine = createInkEngine({ viewport: { w: 1280, h: 720 } });
  const { getByRole } = render(DrawCanvas, {
    props: { engine, toolbar: false },
  });
  await tick();

  const canvasRoot = getByRole('application');
  canvasRoot.dispatchEvent(createPointerEvent('pointerdown', { pointerId: 1, button: 0, buttons: 1, clientX: 100, clientY: 100 }));
  canvasRoot.dispatchEvent(createPointerEvent('pointermove', { pointerId: 1, button: 0, buttons: 1, clientX: 140, clientY: 140 }));
  expect(engine.gesture?.kind).toBe('draw');

  canvasRoot.dispatchEvent(createPointerEvent('pointerup', { pointerId: 1, button: 0, buttons: 0, clientX: 140, clientY: 140 }));
  await tick();

  expect(engine.gesture).toBeNull();
  expect(engine.items.length).toBe(1);
});

// 현재 DrawCanvas.svelte에 `onlostpointercapture` 처리기가 없어 `pointerup`을 놓치고 캡처를 잃으면
// 진행 중 제스처가 고착되고 후속 우클릭 `pointerdown`이 무시된다. Phase 1에서 수정한 뒤 일반 `test`로 전환한다.
test.fails('DrawCanvas에서 pointerdown 후 pointerup 없이 lostpointercapture가 오면 제스처가 고착되지 않고 새 우클릭 pointerdown이 처리된다', async () => {
  const engine = createInkEngine({ viewport: { w: 1280, h: 720 } });
  /** @type {any[]} */
  const effects = [];
  const { getByRole } = render(DrawCanvas, {
    props: {
      engine,
      toolbar: false,
      onEffect: (fx) => effects.push(fx),
    },
  });
  await tick();

  const canvasRoot = getByRole('application');
  canvasRoot.dispatchEvent(createPointerEvent('pointerdown', { pointerId: 1, button: 0, buttons: 1, clientX: 100, clientY: 100 }));
  canvasRoot.dispatchEvent(createPointerEvent('pointermove', { pointerId: 1, button: 0, buttons: 1, clientX: 160, clientY: 140 }));
  expect(engine.gesture?.kind).toBe('draw');

  // pointerup 없이 포인터 캡처 상실
  dispatchLostPointerCapture(canvasRoot, { pointerId: 1 });
  await tick();

  // 기대 동작(수정 후): 진행 중 제스처가 정리되어 고착되지 않아야 한다.
  expect(engine.gesture).toBeNull();

  // 이어지는 새 우클릭 pointerdown(닫기/확대 복귀)이 무시되지 않고 exit 효과를 내야 한다.
  canvasRoot.dispatchEvent(createPointerEvent('pointerdown', { pointerId: 2, button: 2, buttons: 2, clientX: 160, clientY: 140 }));
  await tick();

  expect(effects).toContainEqual({ type: 'exit', reason: 'rightClick' });
});
