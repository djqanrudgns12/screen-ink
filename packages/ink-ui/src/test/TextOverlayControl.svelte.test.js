// TextOverlayControl.svelte 런타임 시험(L2):
// A-08: 편집기 외관(색상·배지·fontSizeView)·액션 바 좌표 키 계약·avoidRects 회피 검증
import { expect, test, vi } from 'vitest';
import { render } from '@testing-library/svelte';
import { tick } from 'svelte';
import TextOverlayControl from '../lib/components/TextOverlayControl.svelte';
import { createInkEngine } from '../lib/ink/inkEngine.js';

test('A-08: TextOverlayControl이 배지·일반 색상과 액션 바 좌표(NaN/undefined 0)를 계약대로 반영한다', async () => {
  const engine = createInkEngine({ viewport: { w: 1280, h: 720 } });
  engine.setTool('text');
  engine.setColor('#2563EB');
  engine.setWidth(18);
  engine.openText(400, 300);
  engine.setTextBgStyle('badge');
  engine.textInput('파란 배지');

  const { container, rerender } = render(TextOverlayControl, {
    props: {
      engine,
      editing: engine.editing,
      selectedText: null,
      selectionBox: null,
      view: engine.view,
      viewport: { w: 1280, h: 720 },
      background: 'frame',
      autoInkColor: true,
    },
  });
  await tick();

  const wrap = /** @type {HTMLElement} */ (container.querySelector('.ink-text-editor-wrap'));
  const textarea = /** @type {HTMLTextAreaElement} */ (container.querySelector('.ink-text-editor-input'));
  const bar = /** @type {HTMLElement} */ (container.querySelector('.ink-text-bar'));
  expect(wrap).toBeTruthy();
  expect(textarea).toBeTruthy();
  expect(bar).toBeTruthy();

  // 배지 배경은 선택한 #2563EB(rgb(37, 99, 235))여야 하고 기본 빨강(#E5484D)이 아니어야 한다
  expect(wrap.style.background).not.toContain('229, 72, 77');
  expect(wrap.style.background.toLowerCase()).toMatch(/#2563eb|rgb\(37,\s*99,\s*235\)/);
  // 배지 위 텍스트 색상은 고대비 흰색(#FFFFFF / rgb(255, 255, 255))이어야 한다
  expect(textarea.style.color.toLowerCase()).toMatch(/#ffffff|rgb\(255,\s*255,\s*255\)/);

  // 액션 바 좌표는 유한 px이며 undefined/NaN이 없어야 한다
  expect(bar.style.left).toMatch(/^\d+(\.\d+)?px$/);
  expect(bar.style.top).toMatch(/^\d+(\.\d+)?px$/);
  expect(bar.style.left).not.toContain('undefined');
  expect(bar.style.top).not.toContain('NaN');

  // 일반 배경('none') 전환 시 글자 색상이 직접 #2563EB로 반영되어야 한다
  engine.setTextBgStyle('none');
  await rerender({
    engine,
    editing: engine.editing,
    selectedText: null,
    selectionBox: null,
    view: engine.view,
    viewport: { w: 1280, h: 720 },
    background: 'frame',
    autoInkColor: true,
  });
  await tick();
  expect(textarea.style.color.toLowerCase()).toMatch(/#2563eb|rgb\(37,\s*99,\s*235\)/);
});

test('A-08: 상단 경계 및 avoidRects 충돌 시 액션 바가 아래(below)로 반전된다', async () => {
  const engine = createInkEngine({ viewport: { w: 1280, h: 720 } });
  engine.setTool('text');
  engine.openText(500, 120);
  engine.textInput('상단 회피');

  const { container } = render(TextOverlayControl, {
    props: {
      engine,
      editing: engine.editing,
      selectedText: null,
      selectionBox: null,
      view: engine.view,
      viewport: { w: 1280, h: 720 },
      avoidRects: [{ left: 360, top: 12, width: 560, height: 88 }],
    },
  });
  await tick();

  const bar = /** @type {HTMLElement} */ (container.querySelector('.ink-text-bar'));
  expect(bar).toBeTruthy();
  expect(bar.dataset.side).toBe('below');
  expect(Number.parseFloat(bar.style.top)).toBeGreaterThan(120);
});

test('A-09: stopKeyPropagation 환경에서도 Tab keyup이 상위로 전파되어 Tab 고착을 막는다', async () => {
  const engine = createInkEngine({ viewport: { w: 1280, h: 720 } });
  engine.keyDown({ code: 'Tab' });
  expect(engine.mods.tab).toBe(true);
  engine.setTool('text');
  engine.openText(200, 200);

  let bubbledTabUp = 0;
  const onWinKeyUp = (/** @type {KeyboardEvent} */ ev) => {
    if (ev.code === 'Tab' || ev.key === 'Tab') bubbledTabUp += 1;
  };
  window.addEventListener('keyup', onWinKeyUp);
  try {
    const { container } = render(TextOverlayControl, {
      props: {
        engine,
        editing: engine.editing,
        selectedText: null,
        selectionBox: null,
        view: engine.view,
        viewport: { w: 1280, h: 720 },
        stopKeyPropagation: true,
      },
    });
    await tick();
    const textarea = /** @type {HTMLTextAreaElement} */ (container.querySelector('.ink-text-editor-input'));
    textarea.dispatchEvent(new KeyboardEvent('keyup', { key: 'Tab', code: 'Tab', bubbles: true, cancelable: true }));
    expect(bubbledTabUp).toBe(1);
  } finally {
    window.removeEventListener('keyup', onWinKeyUp);
  }
});

test('액션 바 위에 커서를 둔 채 완료·삭제로 바가 사라지거나 언마운트되면 상호작용 상태를 거둔다', async () => {
  const engine = createInkEngine({ viewport: { w: 1280, h: 720 } });
  engine.setTool('text');
  engine.openText(400, 300);
  engine.textInput('바 호버');
  const onInteracting = vi.fn();
  const props = {
    engine,
    editing: engine.editing,
    selectedText: null,
    selectionBox: null,
    view: engine.view,
    viewport: { w: 1280, h: 720 },
    background: 'frame',
    autoInkColor: true,
    onInteracting,
  };

  // 1) ✓ 완료로 편집이 닫혀 바가 사라지는 경우 — pointerleave 없이도 false로 돌아온다
  const first = render(TextOverlayControl, { props });
  await tick();
  const bar = /** @type {HTMLElement} */ (first.container.querySelector('.ink-text-bar'));
  expect(bar).toBeTruthy();
  bar.dispatchEvent(new PointerEvent('pointerenter', { bubbles: false }));
  expect(onInteracting).toHaveBeenLastCalledWith(true);
  await first.rerender({ ...props, editing: null });
  await tick();
  expect(first.container.querySelector('.ink-text-bar')).toBeNull();
  expect(onInteracting).toHaveBeenLastCalledWith(false);
  first.unmount();

  // 2) 컴포넌트째 언마운트되는 경우
  onInteracting.mockClear();
  const second = render(TextOverlayControl, { props: { ...props, editing: engine.editing } });
  await tick();
  /** @type {HTMLElement} */ (second.container.querySelector('.ink-text-bar')).dispatchEvent(new PointerEvent('pointerenter', { bubbles: false }));
  expect(onInteracting).toHaveBeenLastCalledWith(true);
  second.unmount();
  expect(onInteracting).toHaveBeenLastCalledWith(false);
});
