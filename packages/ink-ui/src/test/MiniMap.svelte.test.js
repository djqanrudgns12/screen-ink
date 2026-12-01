// MiniMap.svelte 런타임 시험(L2):
// 레이아웃 속성(left/top/width/height) 대신 GPU 합성 친화적인 transform + contain: strict 사용 검증
import { readFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { render } from '@testing-library/svelte';
import { expect, test } from 'vitest';
import MiniMap from '../lib/components/MiniMap.svelte';

const THIS_DIR = dirname(fileURLToPath(import.meta.url));
const MINIMAP_SOURCE = readFileSync(resolve(THIS_DIR, '../lib/components/MiniMap.svelte'), 'utf8');

test('MiniMap은 left/top/width/height 인라인 레이아웃 갱신 대신 transform과 contain: strict를 사용한다', async () => {
  const { container, rerender } = render(MiniMap, {
    props: {
      size: 'md',
      viewport: { x: 0.25, y: 0.25, w: 0.5, h: 0.5 },
      label: '모니터 1',
    },
  });

  const root = container.querySelector('.ink-minimap');
  const view = /** @type {HTMLElement | null} */ (container.querySelector('.ink-minimap-view'));
  expect(root).toBeTruthy();
  expect(view).toBeTruthy();

  // 스타일 블록에 contain: strict 포함
  expect(MINIMAP_SOURCE).toMatch(/contain:\s*strict;/);

  // 인라인 레이아웃 속성(left/top/width/height)을 갱신하지 않아야 한다
  expect(view?.style.left).toBe('');
  expect(view?.style.top).toBe('');
  expect(view?.style.width).toBe('');
  expect(view?.style.height).toBe('');
  expect(view?.style.transform).toContain('translate3d(25%, 25%, 0)');
  expect(view?.style.transform).toContain('scale(0.5, 0.5)');

  // viewport 변경 시 transform이 즉시 갱신된다
  await rerender({
    size: 'md',
    viewport: { x: 0.1, y: 0.2, w: 0.25, h: 0.25 },
    label: '모니터 1',
  });
  expect(view?.style.left).toBe('');
  expect(view?.style.top).toBe('');
  expect(view?.style.transform).toContain('translate3d(10%, 20%, 0)');
  expect(view?.style.transform).toContain('scale(0.25, 0.25)');
});
