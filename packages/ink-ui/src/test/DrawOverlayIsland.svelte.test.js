// 판서 섬 갱신 회귀(L2): 손(팬) 모드에서도 엔진 변화가 섬(drawIsland)에 반영되는지 본다.
import { expect, test, vi } from 'vitest';
import { render } from '@testing-library/svelte';
import { tick } from 'svelte';
import DrawOverlay from '../lib/screens/DrawOverlay.svelte';
import { createFakeClient } from '@screen-ink/client/fake';
import { createPointerEvent } from './helpers.js';

test('회귀: 확대 중 우클릭으로 손(팬) 모드에 들어가면 섬의 도구 표시를 갱신하고, 팬 이동만으로는 같은 패치를 다시 보내지 않는다', async () => {
  const client = createFakeClient();
  const islandSpy = vi.spyOn(client, 'drawIsland');
  const session = {
    session: 1,
    board: true,
    zoomLinked: false,
    monitor: { id: 0, bounds: { x: 0, y: 0, w: 1280, h: 720 }, scale: 1 },
    initialView: { s: 2, tx: 0, ty: 0 },
  };
  const { container } = render(DrawOverlay, { props: { client, session, monitorId: 0 } });
  await tick();
  const root = /** @type {HTMLElement} */ (container.querySelector('[role="application"]'));
  expect(root).toBeTruthy();
  islandSpy.mockClear();

  // 확대(2배) 중 우클릭 = 손 모드 켜기
  root.dispatchEvent(createPointerEvent('pointerdown', { pointerId: 1, button: 2, buttons: 2, clientX: 300, clientY: 200 }));
  root.dispatchEvent(createPointerEvent('pointerup', { pointerId: 1, button: 2, buttons: 0, clientX: 300, clientY: 200 }));
  await tick();
  const panPatches = islandSpy.mock.calls.filter(([p]) => /** @type {any} */ (p)?.tool === 'pan');
  expect(panPatches.length).toBe(1);

  // 손 모드에서 끌기(팬) — 도구·배율이 그대로면 섬 IPC를 더 보내지 않는다
  const before = islandSpy.mock.calls.length;
  for (const x of [320, 360, 400]) {
    root.dispatchEvent(createPointerEvent('pointermove', { pointerId: 2, button: -1, buttons: 0, clientX: x, clientY: 220 }));
  }
  await tick();
  expect(islandSpy.mock.calls.length).toBe(before);
});
