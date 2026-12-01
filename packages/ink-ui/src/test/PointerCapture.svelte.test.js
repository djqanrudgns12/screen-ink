// A-01: 나머지 8개 컴포넌트(AnnotateLayer·TextOverlayControl·ColorWidthPanel·DrawOverlay·타이머 4종)의
// 포인터 캡처 유실(lostpointercapture) 복구 및 정상 pointerup 직후 이중 취소 방지 검증(L2)
import { expect, test, vi } from 'vitest';
import { render } from '@testing-library/svelte';
import { tick } from 'svelte';
import AnnotateLayer from '../lib/components/AnnotateLayer.svelte';
import TextOverlayControl from '../lib/components/TextOverlayControl.svelte';
import ColorWidthPanel from '../lib/components/ColorWidthPanel.svelte';
import DrawOverlay from '../lib/screens/DrawOverlay.svelte';
import TimerResizeHandles from '../lib/components/timer/TimerResizeHandles.svelte';
import ApertureFace from '../lib/components/timer/faces/ApertureFace.svelte';
import SwissFace from '../lib/components/timer/faces/SwissFace.svelte';
import VernierFace from '../lib/components/timer/faces/VernierFace.svelte';
import { createInkEngine } from '../lib/ink/inkEngine.js';
import { createFakeClient } from '@screen-ink/client/fake';
import { createPointerEvent, dispatchLostPointerCapture } from './helpers.js';

test('A-01 AnnotateLayer: 정상 up 후 lostpointercapture 취소 0회, up 유실 시 lostpointercapture·buttons=0 복구', async () => {
  const engine = createInkEngine({ docOptions: { mode: 'capture' }, viewport: { w: 800, h: 600 } });
  const cancelSpy = vi.spyOn(engine, 'pointerCancel');
  const { getByRole } = render(AnnotateLayer, {
    props: {
      engine,
      tool: 'pen',
      frame: { x: 0, y: 0, width: 800, height: 600 },
      anchorCss: { x: 0, y: 0 },
    },
  });
  await tick();

  const root = getByRole('application');

  // 정상 down -> move -> up -> lostpointercapture
  root.dispatchEvent(createPointerEvent('pointerdown', { pointerId: 1, button: 0, buttons: 1, clientX: 20, clientY: 20 }));
  root.dispatchEvent(createPointerEvent('pointermove', { pointerId: 1, button: -1, buttons: 1, clientX: 80, clientY: 20 }));
  root.dispatchEvent(createPointerEvent('pointerup', { pointerId: 1, button: 0, buttons: 0, clientX: 80, clientY: 20 }));
  dispatchLostPointerCapture(root, { pointerId: 1 });
  expect(cancelSpy).toHaveBeenCalledTimes(0);
  expect(engine.items.length).toBe(1);

  // pointerup 유실 + lostpointercapture -> 고착 해제
  root.dispatchEvent(createPointerEvent('pointerdown', { pointerId: 2, button: 0, buttons: 1, clientX: 30, clientY: 60 }));
  root.dispatchEvent(createPointerEvent('pointermove', { pointerId: 2, button: -1, buttons: 1, clientX: 90, clientY: 60 }));
  expect(engine.gesture?.kind).toBe('draw');
  dispatchLostPointerCapture(root, { pointerId: 2 });
  expect(cancelSpy).toHaveBeenCalledTimes(1);
  expect(engine.gesture).toBeNull();

  // pointerup 유실 + mouse buttons=0 move -> 자동 확정
  root.dispatchEvent(createPointerEvent('pointerdown', { pointerId: 3, button: 0, buttons: 1, clientX: 30, clientY: 100 }));
  root.dispatchEvent(createPointerEvent('pointermove', { pointerId: 3, button: -1, buttons: 1, clientX: 90, clientY: 100 }));
  root.dispatchEvent(createPointerEvent('pointermove', { pointerId: 3, pointerType: 'mouse', button: -1, buttons: 0, clientX: 110, clientY: 100 }));
  expect(engine.gesture).toBeNull();
  expect(engine.items.length).toBe(2);
});

test('A-01 TextOverlayControl: 그립 드래그 중 lostpointercapture 시 고착 및 interacting 해제', async () => {
  const engine = createInkEngine({ viewport: { w: 1280, h: 720 } });
  engine.setTool('text');
  engine.openText(200, 200);
  const onInteracting = vi.fn();

  const { container } = render(TextOverlayControl, {
    props: {
      engine,
      editing: engine.editing,
      selectedText: null,
      selectionBox: null,
      view: engine.view,
      viewport: { w: 1280, h: 720 },
      onInteracting,
    },
  });
  await tick();

  const grip = /** @type {HTMLButtonElement} */ (container.querySelector('.ink-tb-grip'));
  const wrap = /** @type {HTMLElement} */ (container.querySelector('.ink-text-editor-wrap'));
  expect(grip).toBeTruthy();

  grip.dispatchEvent(createPointerEvent('pointerdown', { pointerId: 10, button: 0, buttons: 1, clientX: 200, clientY: 180 }));
  await tick();
  expect(wrap.dataset.dragging).toBe('true');

  dispatchLostPointerCapture(grip, { pointerId: 10 });
  await tick();
  expect(wrap.dataset.dragging).toBeUndefined();
  expect(onInteracting).toHaveBeenLastCalledWith(false);
});

test('A-01 ColorWidthPanel: 슬라이더 드래그 중 lostpointercapture 시 드래그 상태 해제', async () => {
  const onSize = vi.fn();
  const { container } = render(ColorWidthPanel, {
    props: {
      toolId: 'pen',
      color: 'R',
      size: 4,
      recentColors: [],
      x: 100,
      y: 100,
      side: 'above',
      onColor: () => {},
      onSize,
      onHover: () => {},
      onEyedropper: () => {},
    },
  });
  await tick();

  const track = /** @type {HTMLElement} */ (container.querySelector('.ink-cw-track'));
  track.getBoundingClientRect = () =>
    /** @type {DOMRect} */ ({ left: 0, top: 0, width: 200, height: 20, right: 200, bottom: 20, x: 0, y: 0, toJSON: () => ({}) });

  track.dispatchEvent(createPointerEvent('pointerdown', { pointerId: 1, button: 0, buttons: 1, clientX: 40, clientY: 10 }));
  await tick();
  const callsAfterDown = onSize.mock.calls.length;

  dispatchLostPointerCapture(track, { pointerId: 1 });
  await tick();

  track.dispatchEvent(createPointerEvent('pointermove', { pointerId: 1, button: -1, buttons: 1, clientX: 160, clientY: 10 }));
  await tick();
  expect(onSize.mock.calls.length).toBe(callsAfterDown);
});

test('A-01 DrawOverlay: deferRightClickUp 우클릭 대기 중 lostpointercapture 시 고착 해제', async () => {
  const client = createFakeClient();
  const session = {
    session: 1,
    board: false,
    zoomLinked: true,
    deferRightClickUp: true,
    monitor: { id: 0, bounds: { x: 0, y: 0, w: 1280, h: 720 }, scale: 1 },
    initialView: { s: 2, tx: 0, ty: 0 },
  };
  const { container } = render(DrawOverlay, {
    props: { client, session, monitorId: 0 },
  });
  await tick();

  const overlay = /** @type {HTMLElement} */ (container.querySelector('.ink-draw-overlay'));
  expect(overlay).toBeTruthy();

  // canvasReady=false 상태에서 우클릭 다운 -> pendingEarlyRightUp=true
  overlay.dispatchEvent(createPointerEvent('pointerdown', { pointerId: 7, button: 2, buttons: 2, clientX: 100, clientY: 100 }));
  dispatchLostPointerCapture(overlay, { pointerId: 7 });

  // 고착 해제 후 나중에 pointerup(button=2)이 들어와도 오작동 복귀(drawFinish)를 부르지 않아야 한다
  const finishSpy = vi.spyOn(client, 'drawFinish');
  overlay.dispatchEvent(createPointerEvent('pointerup', { pointerId: 7, button: 2, buttons: 0, clientX: 100, clientY: 100 }));
  await tick();
  await Promise.resolve();
  expect(finishSpy).toHaveBeenCalledTimes(0);
});

test('A-01 타이머 핸들 및 얼굴 3종: lostpointercapture 시 드래그 고착 해제', async () => {
  // 1) TimerResizeHandles
  const onResizeStart = vi.fn();
  const r1 = render(TimerResizeHandles, { props: { onResizeStart } });
  await tick();
  const handle = /** @type {HTMLElement} */ (r1.container.querySelector('.rh'));
  handle.dispatchEvent(createPointerEvent('pointerdown', { pointerId: 1, button: 0, buttons: 1, clientX: 0, clientY: 0 }));
  dispatchLostPointerCapture(handle, { pointerId: 1 });
  handle.dispatchEvent(createPointerEvent('pointermove', { pointerId: 1, button: -1, buttons: 1, clientX: 50, clientY: 50 }));
  expect(onResizeStart).toHaveBeenCalledTimes(0);

  const baseFaceProps = {
    mode: /** @type {'countdown'} */ ('countdown'),
    parts: { mainText: '05:00', centisText: '', fullText: '05:00' },
    isDark: false,
    fontId: 'mono',
  };

  // 2) ApertureFace
  const onAdj1 = vi.fn();
  const r2 = render(ApertureFace, { props: { ...baseFaceProps, ratio: 0.5, onAdjustSeconds: onAdj1 } });
  await tick();
  const apWrap = /** @type {HTMLElement} */ (r2.container.querySelector('.ap-wrap'));
  apWrap.getBoundingClientRect = () =>
    /** @type {DOMRect} */ ({ left: 0, top: 0, width: 200, height: 200, right: 200, bottom: 200, x: 0, y: 0, toJSON: () => ({}) });
  apWrap.dispatchEvent(createPointerEvent('pointerdown', { pointerId: 2, button: 0, buttons: 1, clientX: 100, clientY: 20 }));
  dispatchLostPointerCapture(apWrap, { pointerId: 2 });
  apWrap.dispatchEvent(createPointerEvent('pointermove', { pointerId: 2, button: -1, buttons: 1, clientX: 180, clientY: 100 }));
  expect(onAdj1).toHaveBeenCalledTimes(0);

  // 3) SwissFace
  const onAdj2 = vi.fn();
  const r3 = render(SwissFace, {
    props: { ...baseFaceProps, remainingMs: 60000, elapsedMs: 0, totalMs: 120000, onAdjustSeconds: onAdj2 },
  });
  await tick();
  const swWrap = /** @type {HTMLElement} */ (r3.container.querySelector('.sw-wrap'));
  swWrap.getBoundingClientRect = () =>
    /** @type {DOMRect} */ ({ left: 0, top: 0, width: 200, height: 200, right: 200, bottom: 200, x: 0, y: 0, toJSON: () => ({}) });
  swWrap.dispatchEvent(createPointerEvent('pointerdown', { pointerId: 3, button: 0, buttons: 1, clientX: 100, clientY: 20 }));
  dispatchLostPointerCapture(swWrap, { pointerId: 3 });
  swWrap.dispatchEvent(createPointerEvent('pointermove', { pointerId: 3, button: -1, buttons: 1, clientX: 180, clientY: 100 }));
  expect(onAdj2).toHaveBeenCalledTimes(0);

  // 4) VernierFace
  const onAdj3 = vi.fn();
  const r4 = render(VernierFace, {
    props: { ...baseFaceProps, remainingMs: 60000, elapsedMs: 0, onAdjustSeconds: onAdj3 },
  });
  await tick();
  const verRail = /** @type {HTMLElement} */ (r4.container.querySelector('.ver-rail-window'));
  verRail.dispatchEvent(createPointerEvent('pointerdown', { pointerId: 4, button: 0, buttons: 1, clientX: 100, clientY: 20 }));
  dispatchLostPointerCapture(verRail, { pointerId: 4 });
  verRail.dispatchEvent(createPointerEvent('pointermove', { pointerId: 4, button: -1, buttons: 1, clientX: 180, clientY: 20 }));
  expect(onAdj3).toHaveBeenCalledTimes(0);
});
