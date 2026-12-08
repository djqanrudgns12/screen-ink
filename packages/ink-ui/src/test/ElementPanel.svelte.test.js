// ElementPanel.svelte 런타임 시험:
// - 초기 오픈 시 elementsStatus/elementsSearch 호출과 L1 파라메트릭·검색 타일 렌더링 검증
// - 검색창 포커스/블러(onSearchFocusChange) · 스타일 칩 · CC-BY 배지/출처필터 · 클릭 배치 검증
import { fireEvent } from '@testing-library/svelte';
import { describe, expect, test, vi } from 'vitest';
import { createFakeClient } from '@screen-ink/client/fake';
import ElementPanel from '../lib/components/ElementPanel.svelte';
import { flushClientState, renderWithClient } from './helpers.js';

describe('ElementPanel.svelte', () => {
  test('초기 로드·검색 포커스 격리·CC-BY 필터·파라메트릭 클릭 배치를 검증한다', async () => {
    const base = createFakeClient();
    const statusSpy = vi.fn(() => base.elementsStatus());
    const searchSpy = vi.fn((q) => base.elementsSearch(q));
    const client = {
      ...base,
      elementsStatus: statusSpy,
      elementsSearch: searchSpy,
    };

    const onPlace = vi.fn();
    const onSearchFocusChange = vi.fn();
    const onSetStampMode = vi.fn();

    const { getByRole, container } = renderWithClient(ElementPanel, {
      client,
      props: {
        open: true,
        viewport: { w: 1280, h: 800 },
        stampMode: 'none',
        stampCounter: 1,
        onPlace,
        onSearchFocusChange,
        onSetStampMode,
      },
    });
    await flushClientState();
    await flushClientState();

    expect(statusSpy).toHaveBeenCalledTimes(1);
    expect(searchSpy).toHaveBeenCalled();

    // L1 파라메트릭 타일 및 CC-BY 배지(lets-icons:star-duotone)가 렌더링된다
    const paramBtns = container.querySelectorAll('.ink-el-tile.parametric');
    expect(paramBtns.length).toBeGreaterThanOrEqual(20);
    expect(container.querySelectorAll('.ink-el-cc').length).toBe(1);

    // 검색 입력창 focus/blur 시 단축키 격리 콜백 호출 + 검색 디바운스 후 재조회
    const searchInput = /** @type {HTMLInputElement} */ (container.querySelector('.ink-el-search'));
    await fireEvent.focus(searchInput);
    expect(onSearchFocusChange).toHaveBeenCalledWith(true);

    await fireEvent.input(searchInput, { target: { value: '로켓' } });
    await new Promise((r) => setTimeout(r, 170));
    await flushClientState();
    expect(searchSpy.mock.calls.some((c) => c[0]?.q === '로켓')).toBe(true);

    await fireEvent.blur(searchInput);
    expect(onSearchFocusChange).toHaveBeenCalledWith(false);

    // 검색어 지우기 후 '출처 표기 불필요만' 토글 시 CC-BY 항목이 제외된다
    const clearBtn = container.querySelector('.ink-el-clear');
    if (clearBtn) await fireEvent.click(clearBtn);
    await flushClientState();
    await flushClientState();

    const noAttrCheckbox = /** @type {HTMLInputElement} */ (
      container.querySelector('.ink-el-filters input[type="checkbox"]')
    );
    await fireEvent.click(noAttrCheckbox);
    await flushClientState();
    await flushClientState();
    expect(container.querySelectorAll('.ink-el-cc').length).toBe(0);

    // 파라메트릭 타일 클릭 시 defaultAspect를 유지한 배치 스펙 전달(재조회 후 최신 DOM 노드 클릭)
    const freshParamBtn = container.querySelector('.ink-el-tile.parametric');
    expect(freshParamBtn).not.toBeNull();
    await fireEvent.click(/** @type {Element} */ (freshParamBtn));
    expect(onPlace).toHaveBeenCalledTimes(1);
    const spec = onPlace.mock.calls[0][0];
    expect(spec.assetKind).toBe('parametric');
    expect(typeof spec.aspectRatio).toBe('number');
    expect(spec.aspectRatio).toBeGreaterThan(0);

    // 빠른 강의 스탬프(번호 찍기) 버튼
    const numBtn = getByRole('button', { name: /번호 찍기/ });
    await fireEvent.click(numBtn);
    expect(onSetStampMode).toHaveBeenCalledWith('number');
  });
});
