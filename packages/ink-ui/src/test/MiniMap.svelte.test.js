// MiniMap.svelte 런타임 시험(L2): 시야 사각형 위치·크기가 정확하고, 고정 크기 상자가 레이아웃을 가두는지(contain: strict) 확인
// transform 전환은 1.5px 강조 테두리·3px 모서리의 픽셀 동등성을 보장할 수 없어 쓰지 않는다(디자인 불변 조건).
import { readFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { render } from '@testing-library/svelte';
import { expect, test } from 'vitest';
import MiniMap from '../lib/components/MiniMap.svelte';

const THIS_DIR = dirname(fileURLToPath(import.meta.url));
const MINIMAP_SOURCE = readFileSync(resolve(THIS_DIR, '../lib/components/MiniMap.svelte'), 'utf8');

test('MiniMap 시야 사각형은 viewport 비율대로 놓이고 상자는 contain: strict로 레이아웃을 가둔다', async () => {
  const { container, rerender } = render(MiniMap, {
    props: { size: 'md', viewport: { x: 0.25, y: 0.25, w: 0.5, h: 0.5 }, label: '모니터 1' },
  });
  const view = /** @type {HTMLElement | null} */ (container.querySelector('.ink-minimap-view'));
  expect(view).toBeTruthy();
  expect(MINIMAP_SOURCE).toMatch(/contain:\s*strict;/);
  expect(view?.style.left).toBe('25%');
  expect(view?.style.top).toBe('25%');
  expect(view?.style.width).toBe('50%');
  expect(view?.style.height).toBe('50%');
  await rerender({ size: 'md', viewport: { x: 0.1, y: 0.2, w: 0.25, h: 0.25 }, label: '모니터 1' });
  expect(view?.style.left).toBe('10%');
  expect(view?.style.top).toBe('20%');
  expect(view?.style.width).toBe('25%');
});
