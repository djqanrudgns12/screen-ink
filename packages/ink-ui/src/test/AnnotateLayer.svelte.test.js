// AnnotateLayer.svelte 런타임 커서 시험:
// `cursor: none`을 제거하고 ≤128px 펜·형광펜·지우개에서 0-지연 OS 하드웨어 SVG 커서를 유지한다.
import { expect, test } from 'vitest';
import { render } from '@testing-library/svelte';
import { tick } from 'svelte';
import AnnotateLayer from '../lib/components/AnnotateLayer.svelte';
import { createInkEngine } from '../lib/ink/inkEngine.js';

test('AnnotateLayer는 cursor:none 없이 SVG 하드웨어 커서를 유지하고 text/null 도구에서는 비운다', async () => {
  const engine = createInkEngine({ viewport: { w: 800, h: 600 } });
  const frame = { x: 0, y: 0, width: 800, height: 600 };
  const anchorCss = { x: 0, y: 0 };

  const { container, getByRole, rerender } = render(AnnotateLayer, {
    props: { engine, tool: 'pen', frame, anchorCss },
  });
  await tick();

  const root = getByRole('application');
  expect(root.hasAttribute('data-ring')).toBe(false);
  expect(root.style.cursor).not.toBe('none');
  expect(root.style.cursor).toContain('data:image/svg+xml');
  expect(container.querySelector('.ink-annot-ring')).toBeNull();

  await rerender({ engine, tool: 'marker', frame, anchorCss });
  await tick();
  expect(root.style.cursor).toContain('data:image/svg+xml');
  expect(root.style.cursor).not.toBe('none');

  await rerender({ engine, tool: 'eraser', frame, anchorCss });
  await tick();
  expect(root.style.cursor).toContain('data:image/svg+xml');
  expect(root.style.cursor).not.toBe('none');

  await rerender({ engine, tool: 'text', frame, anchorCss });
  await tick();
  expect(root.style.cursor).toBe('');

  await rerender({ engine, tool: null, frame, anchorCss });
  await tick();
  expect(root.style.cursor).toBe('');
});
