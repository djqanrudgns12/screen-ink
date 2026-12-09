import { expect, test } from 'vitest';
import { render } from '@testing-library/svelte';
import SelectionFrame from '../lib/components/SelectionFrame.svelte';

const base = { x: 10, y: 20, width: 300, height: 200, state: 'picking', scrim: false };

test('휠이 사슬 끝에 닿은 횟수가 바뀔 때만 튕김 고리를 그리고 방향을 표시한다', async () => {
  const view = render(SelectionFrame, { props: { ...base, bump: 4, bumpDir: -1 } });
  const ring = () => view.container.querySelector('.ink-sel-bump');
  // 처음 붙을 때 이미 있던 횟수는 지난 일이다.
  expect(ring()).toBeNull();

  await view.rerender({ ...base, bump: 5, bumpDir: -1 });
  expect(ring()?.getAttribute('data-dir')).toBe('out');
  expect(/** @type {HTMLElement} */ (ring()).style.width).toBe('300px');

  const first = ring();
  await view.rerender({ ...base, bump: 6, bumpDir: 1 });
  // 횟수가 바뀌면 새 요소로 다시 붙어 애니메이션이 처음부터 돈다.
  expect(ring()).not.toBe(first);
  expect(ring()?.getAttribute('data-dir')).toBe('in');

  // 창 변형(F2)이나 잔상에는 그리지 않는다.
  await view.rerender({ ...base, bump: 7, bumpDir: 1, variant: 'window' });
  expect(ring()).toBeNull();
  view.unmount();
});
