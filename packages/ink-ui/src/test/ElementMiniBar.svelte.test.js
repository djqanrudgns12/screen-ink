// ElementMiniBar.svelte 런타임 시험:
// - 선택한 요소의 색 변경 · 투명도 순환 · 앞뒤 정렬 · 복제 · 삭제 · CC-BY 출처 복사 검증
// - 파라메트릭 텍스트 입력칸 focus/blur 시 단축키 격리 콜백 검증
import { fireEvent } from '@testing-library/svelte';
import { describe, expect, test, vi } from 'vitest';
import { InkEngine } from '../lib/ink/inkEngine.js';
import ElementMiniBar from '../lib/components/ElementMiniBar.svelte';
import { flushClientState, renderWithClient } from './helpers.js';

describe('ElementMiniBar.svelte', () => {
  test('색·투명도·정렬·복제·삭제·텍스트 포커스·CC-BY 출처 복사가 동작한다', async () => {
    const engine = new InkEngine({ docOptions: { docSize: { w: 1280, h: 720 } } });
    const bgItem = engine.placeElement(
      {
        elementId: 'parametric:bubble-sw',
        assetKind: 'parametric',
        defaultSizePx: 140,
        aspectRatio: 1.45,
        recolorable: true,
        params: { tpl: 'speech-bubble', tail: 'sw', text: '핵심!' },
      },
      { x: 200, y: 200 },
    );
    const item = engine.placeElement(
      {
        elementId: 'lets-icons:star-duotone',
        assetKind: 'parametric',
        defaultSizePx: 100,
        aspectRatio: 1,
        recolorable: true,
        requiresUserAttribution: true,
        attribution: {
          spdx: 'CC-BY-4.0',
          author: 'Leonid Tsvetkov',
          sourceUrl: 'https://example.com/lets',
          requiresUserAttribution: true,
          modifiedNote: 'Sanitized SVG',
        },
        params: { tpl: 'badge-num', text: '1', style: 'filled' },
      },
      { x: 350, y: 260 },
    );

    const onCopyAttribution = vi.fn();
    const onTextFocusChange = vi.fn();

    const { getByRole, container, rerender } = renderWithClient(ElementMiniBar, {
      props: {
        engine,
        item,
        selectionBox: engine.selectionBox(),
        view: engine.view,
        viewport: { w: 1280, h: 720 },
        attribution: item.attribution,
        onCopyAttribution,
        onTextFocusChange,
      },
    });
    await flushClientState();

    // 1. 색 변경 ('B')
    const blueBtn = container.querySelector('.ink-el-dot[data-color="B"]');
    expect(blueBtn).not.toBeNull();
    await fireEvent.click(/** @type {Element} */ (blueBtn));
    expect(/** @type {any} */ (engine.items.find((x) => x.id === item.id)).color).toBe('B');

    // 2. 투명도 순환 (100% -> 72%)
    await fireEvent.click(getByRole('button', { name: '투명도' }));
    expect(/** @type {any} */ (engine.items.find((x) => x.id === item.id)).opacity).toBeCloseTo(0.72, 2);

    // 3. 텍스트 input focus/blur 단축키 격리 + 값 수정
    const txtInput = /** @type {HTMLInputElement} */ (getByRole('textbox', { name: '표시 글자' }));
    await fireEvent.focus(txtInput);
    expect(onTextFocusChange).toHaveBeenCalledWith(true);
    await fireEvent.input(txtInput, { target: { value: '9' } });
    expect(/** @type {any} */ (engine.items.find((x) => x.id === item.id)).params.text).toBe('9');
    await fireEvent.blur(txtInput);
    expect(onTextFocusChange).toHaveBeenCalledWith(false);

    // 4. 맨 뒤로 -> 맨 앞으로
    await fireEvent.click(getByRole('button', { name: '맨 뒤로' }));
    expect(engine.items[0].id).toBe(item.id);
    expect(engine.items[1].id).toBe(bgItem.id);
    await fireEvent.click(getByRole('button', { name: '맨 앞으로' }));
    expect(engine.items[engine.items.length - 1].id).toBe(item.id);

    // 5. CC-BY 출처 복사
    const ccBtn = container.querySelector('.ink-el-btn.ccby');
    expect(ccBtn).not.toBeNull();
    await fireEvent.click(/** @type {Element} */ (ccBtn));
    expect(onCopyAttribution).toHaveBeenCalledTimes(1);
    expect(onCopyAttribution.mock.calls[0][0]).toContain('Leonid Tsvetkov');

    // 5.5. 스타일 순환 (filled -> double -> paren-badge ...)
    await fireEvent.click(getByRole('button', { name: '모양' }));
    expect(/** @type {any} */ (engine.items.find((x) => x.id === item.id)).params.style).toBe('double');

    // 6. 복제 -> 항목 3개
    await fireEvent.click(getByRole('button', { name: '복제' }));
    expect(engine.items.length).toBe(3);

    // 7. 삭제 -> 현재 선택 항목(복제본) 제거되어 2개
    const curSel = engine.selectedElementItem();
    await rerender({
      engine,
      item: curSel,
      selectionBox: engine.selectionBox(),
      view: engine.view,
      viewport: { w: 1280, h: 720 },
      attribution: curSel?.attribution ?? null,
      onCopyAttribution,
      onTextFocusChange,
    });
    await fireEvent.click(getByRole('button', { name: '삭제' }));
    expect(engine.items.length).toBe(2);

    // 8. 선택 해제로 미니바가 숨겨지면 포커스 잠금도 해제되어야 함
    onTextFocusChange.mockClear();
    await fireEvent.focus(txtInput);
    expect(onTextFocusChange).toHaveBeenCalledWith(true);
    await rerender({
      engine,
      item: null,
      selectionBox: null,
      view: engine.view,
      viewport: { w: 1280, h: 720 },
      attribution: null,
      onCopyAttribution,
      onTextFocusChange,
    });
    await flushClientState();
    expect(onTextFocusChange).toHaveBeenLastCalledWith(false);
  });

  test('막대 위에 커서를 둔 채 막대가 사라지거나 언마운트되면 호버 상태를 거둔다', async () => {
    const engine = new InkEngine({ docOptions: { docSize: { w: 1280, h: 720 } } });
    const item = engine.placeElement(
      {
        elementId: 'parametric:badge',
        assetKind: 'parametric',
        defaultSizePx: 100,
        aspectRatio: 1,
        recolorable: true,
        params: { tpl: 'badge-num', text: '1', style: 'filled' },
      },
      { x: 300, y: 260 },
    );
    const onHover = vi.fn();
    const props = {
      engine,
      item,
      selectionBox: engine.selectionBox(),
      view: engine.view,
      viewport: { w: 1280, h: 720 },
      onHover,
    };

    // 1) 선택이 풀려 막대가 사라지는 경우(✕ 삭제·Del·Esc) — pointerleave 없이도 false로 돌아온다
    const first = renderWithClient(ElementMiniBar, { props });
    await flushClientState();
    const bar = /** @type {HTMLElement} */ (first.container.querySelector('.ink-el-minibar'));
    expect(bar).not.toBeNull();
    await fireEvent.pointerEnter(bar);
    expect(onHover).toHaveBeenLastCalledWith(true);
    await first.rerender({ ...props, item: null, selectionBox: null });
    await flushClientState();
    expect(first.container.querySelector('.ink-el-minibar')).toBeNull();
    expect(onHover).toHaveBeenLastCalledWith(false);
    first.unmount();

    // 2) 부모의 표시 조건이 거짓이 되어 컴포넌트째 언마운트되는 경우
    onHover.mockClear();
    const second = renderWithClient(ElementMiniBar, { props });
    await flushClientState();
    await fireEvent.pointerEnter(/** @type {HTMLElement} */ (second.container.querySelector('.ink-el-minibar')));
    expect(onHover).toHaveBeenLastCalledWith(true);
    second.unmount();
    expect(onHover).toHaveBeenLastCalledWith(false);
  });
});
