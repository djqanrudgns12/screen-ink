// ElementPanel.svelte 런타임 시험:
// - 강의도구 범주 제거 + 빠른 찍기 줄(번호·체크·말풍선·메모지) 유지 검증
// - 패널 확대(520×min(680, vh-96)) · 좁은 화면 축소 · 6열 격자 · 결과 수("결과 1,234개") · 이름 말줄임/title 검증
// - 96개 단위 요청 · IntersectionObserver 자동 불러오기 · 중복/경합 방지 · 실패 시 대체 단추 검증
// - 150ms 디바운스 · Esc 지우기/블러 · 필터 토글 제거(전체 표시) · 즐겨찾기 · 최근 항목 · 끌어 놓기 검증
import { fireEvent } from '@testing-library/svelte';
import { afterEach, describe, expect, test, vi } from 'vitest';
import { createFakeClient } from '@screen-ink/client/fake';
import ElementPanel from '../lib/components/ElementPanel.svelte';
import { createPointerEvent, flushClientState, renderWithClient, setupFakeTimers } from './helpers.js';

/**
 * 테스트용 요소 항목 생성기.
 * @param {number} index
 * @param {Partial<Record<string, any>>} [extra]
 */
function makeItem(index, extra = {}) {
  return {
    id: `pack:item-${index}`,
    pak: 'pack',
    assetKind: 'svg',
    w: 64,
    h: 64,
    recolorable: true,
    classroomSafe: true,
    quality: 90,
    category: 'icons',
    style: 'flat',
    conceptId: null,
    koName: `요소 이름 ${index} 길어서 말줄임 확인용`,
    enName: `element item ${index}`,
    tags: ['테스트'],
    sourceId: 'pack',
    attribution: {
      spdx: 'MIT',
      author: 'Tester',
      sourceUrl: 'https://example.invalid',
      requiresUserAttribution: false,
      modifiedNote: '',
    },
    variants: [],
    ...extra,
  };
}

/**
 * IntersectionObserver 모의 설치기.
 */
function installMockIntersectionObserver() {
  const original = globalThis.IntersectionObserver;
  /** @type {Array<{ callback: IntersectionObserverCallback, options?: IntersectionObserverInit, observed: Element[], disconnected: boolean }>} */
  const instances = [];

  class MockIntersectionObserver {
    /**
     * @param {IntersectionObserverCallback} callback
     * @param {IntersectionObserverInit} [options]
     */
    constructor(callback, options) {
      this._record = { callback, options, observed: [], disconnected: false };
      instances.push(this._record);
    }
    /** @param {Element} el */
    observe(el) {
      this._record.observed.push(el);
    }
    /** @param {Element} el */
    unobserve(el) {
      this._record.observed = this._record.observed.filter((x) => x !== el);
    }
    disconnect() {
      this._record.disconnected = true;
      this._record.observed = [];
    }
    takeRecords() {
      return [];
    }
  }

  globalThis.IntersectionObserver = /** @type {any} */ (MockIntersectionObserver);

  return {
    instances,
    /** 최신 활성 옵저버에 교차 이벤트를 전달한다. */
    trigger(isIntersecting = true) {
      const active = [...instances].reverse().find((inst) => !inst.disconnected && inst.observed.length > 0);
      if (!active) throw new Error('활성 IntersectionObserver가 없습니다');
      const target = active.observed[active.observed.length - 1];
      active.callback(
        [/** @type {IntersectionObserverEntry} */ ({ isIntersecting, target, intersectionRatio: isIntersecting ? 1 : 0 })],
        /** @type {any} */ (active),
      );
    },
    restore() {
      globalThis.IntersectionObserver = original;
    },
  };
}

/** @type {ReturnType<typeof setupFakeTimers> | null} */
let timers = null;
/** @type {ReturnType<typeof installMockIntersectionObserver> | null} */
let ioMock = null;

afterEach(() => {
  timers?.restore();
  timers = null;
  ioMock?.restore();
  ioMock = null;
  globalThis.localStorage?.clear?.();
});

describe('ElementPanel.svelte', () => {
  test('강의도구 범주와 파라메트릭 격자를 제거하고 빠른 찍기·검색 필터·즐겨찾기·끌어 놓기를 유지한다', async () => {
    ioMock = installMockIntersectionObserver();
    const base = createFakeClient();
    const statusSpy = vi.fn(() => base.elementsStatus());
    const searchSpy = vi.fn(async (q) => {
      const res = await base.elementsSearch(q);
      // 백엔드가 실수로 파라메트릭 항목을 섞어 보내더라도 결과에 섞이지 않아야 한다.
      return {
        ...res,
        items: [
          ...res.items,
          {
            id: 'parametric:leaked',
            assetKind: 'parametric',
            style: 'parametric',
            koName: '유출된 강의도구',
            enName: 'leaked parametric',
            w: 64,
            h: 64,
            recolorable: true,
            attribution: { spdx: 'MIT', author: 'Test', sourceUrl: '', requiresUserAttribution: false, modifiedNote: '' },
          },
        ],
      };
    });
    const client = {
      ...base,
      elementsStatus: statusSpy,
      elementsSearch: searchSpy,
    };

    const onPlace = vi.fn();
    const onDragStartElement = vi.fn();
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
        onDragStartElement,
        onSearchFocusChange,
        onSetStampMode,
      },
    });
    await flushClientState();
    await flushClientState();

    expect(statusSpy).toHaveBeenCalledTimes(1);
    expect(searchSpy).toHaveBeenCalledWith(expect.objectContaining({ offset: 0, limit: 96 }));

    // 스타일 칩에 '강의도구'가 없고, 파라메트릭 격자·유출 항목도 렌더링되지 않는다
    const chipTexts = [...container.querySelectorAll('.ink-el-chip')].map((el) => el.textContent?.trim());
    expect(chipTexts).not.toContain('강의도구');
    expect(chipTexts).toEqual(['전체', '3D', '컬러', '플랫', '수채화', '도장', '일러스트', '아이콘']);
    expect(container.querySelectorAll('.ink-el-tile.parametric').length).toBe(0);
    expect(container.textContent).not.toContain('유출된 강의도구');

    // CC-BY 배지 및 칸 아래 이름 말줄임/title 확인
    expect(container.querySelectorAll('.ink-el-cc').length).toBe(1);
    const firstName = container.querySelector('.ink-el-name');
    expect(firstName).not.toBeNull();
    expect(firstName?.textContent?.trim().length).toBeGreaterThan(0);
    expect(firstName?.getAttribute('title')).toBe(firstName?.textContent?.trim());

    // 빠른 찍기 줄(번호·체크·말풍선·메모지)은 그대로 동작한다
    await fireEvent.click(getByRole('button', { name: /번호 찍기/ }));
    expect(onSetStampMode).toHaveBeenCalledWith('number');
    await fireEvent.click(getByRole('button', { name: /체크 찍기/ }));
    expect(onSetStampMode).toHaveBeenCalledWith('check');

    await fireEvent.click(getByRole('button', { name: /말풍선/ }));
    expect(onPlace).toHaveBeenCalledTimes(1);
    expect(onPlace.mock.calls[0][0].assetKind).toBe('parametric');
    expect(onPlace.mock.calls[0][0].params?.tpl).toBe('speech-bubble');
    expect(onPlace.mock.calls[0][0].aspectRatio).toBeGreaterThan(0);

    await fireEvent.click(getByRole('button', { name: /메모지/ }));
    expect(onPlace).toHaveBeenCalledTimes(2);
    expect(onPlace.mock.calls[1][0].params?.tpl).toBe('sticky-note');

    // '출처 표기 불필요만'·'교실 안전' 체크박스 토글이 없고, 초기 조회에서도 두 필터를 켜지 않는다
    expect(container.querySelectorAll('input[type="checkbox"]').length).toBe(0);
    expect(container.textContent).not.toContain('출처 표기 불필요만');
    expect(container.textContent).not.toContain('교실 안전');
    const firstQuery = searchSpy.mock.calls[0][0];
    expect(Boolean(firstQuery.onlyNoAttribution)).toBe(false);
    expect(Boolean(firstQuery.classroomSafe)).toBe(false);

    // 카테고리 선택 드롭다운은 메타 줄에 남아 동작한다
    const catSelect = /** @type {HTMLSelectElement} */ (container.querySelector('.ink-el-cat-select'));
    expect(catSelect).not.toBeNull();
    await fireEvent.change(catSelect, { target: { value: 'emoji' } });
    await flushClientState();
    await flushClientState();
    expect(searchSpy.mock.calls.at(-1)?.[0].category).toBe('emoji');

    // 즐겨찾기 토글 + 타일 클릭(최근 항목 기록) + 타일 끌어 놓기
    const firstFav = /** @type {HTMLButtonElement} */ (container.querySelector('.ink-el-fav'));
    expect(firstFav).not.toBeNull();
    await fireEvent.click(firstFav);
    expect(firstFav.classList.contains('active')).toBe(true);

    const firstTile = /** @type {HTMLButtonElement} */ (container.querySelector('.ink-el-tile'));
    await fireEvent.click(firstTile);
    expect(onPlace).toHaveBeenCalledTimes(3);
    expect(onPlace.mock.calls[2][0].assetKind).not.toBe('parametric');

    // 포인터 6px 이상 이동 시 끌어 놓기 콜백 호출
    firstTile.dispatchEvent(createPointerEvent('pointerdown', { clientX: 100, clientY: 100 }));
    window.dispatchEvent(createPointerEvent('pointermove', { clientX: 112, clientY: 104 }));
    window.dispatchEvent(createPointerEvent('pointerup', { clientX: 112, clientY: 104 }));
    expect(onDragStartElement).toHaveBeenCalledTimes(1);
  });

  test('패널 크기(520×680)·좁은 화면 축소·6열 격자·결과 수("결과 1,234개")를 표시한다', async () => {
    ioMock = installMockIntersectionObserver();
    const base = createFakeClient();
    const client = {
      ...base,
      elementsSearch: vi.fn(async () => ({
        total: 1234,
        offset: 0,
        limit: 96,
        hasMore: true,
        degradedReason: null,
        correctedQuery: null,
        items: [makeItem(1), makeItem(2)],
      })),
    };

    const { container, rerender } = renderWithClient(ElementPanel, {
      client,
      props: {
        open: true,
        viewport: { w: 1280, h: 800 },
      },
    });
    await flushClientState();
    await flushClientState();

    const panel = /** @type {HTMLElement} */ (container.querySelector('.ink-el-panel'));
    expect(panel.style.width).toBe('520px');
    expect(panel.style.height).toBe('680px');
    expect(panel.style.getPropertyValue('--ink-el-cols')).toBe('6');

    const left = parseFloat(panel.style.left);
    const top = parseFloat(panel.style.top);
    expect(left).toBeGreaterThanOrEqual(8);
    expect(left + 520).toBeLessThanOrEqual(1280 - 8);
    expect(top).toBeGreaterThanOrEqual(8);
    expect(top + 680).toBeLessThanOrEqual(800 - 8);

    // 결과 수가 검색창 아래 메타 영역(스크롤 영역 밖)에 천 단위 쉼표로 표시된다
    const countEl = container.querySelector('.ink-el-meta .ink-el-count');
    expect(countEl?.textContent?.trim()).toBe('결과 1,234개');
    expect(container.querySelector('.ink-el-scroll .ink-el-count')).toBeNull();

    // 좁은 화면(420×480)에서는 화면 안에 들어오도록 너비·높이·위치가 줄어든다
    await rerender({
      client,
      open: true,
      viewport: { w: 420, h: 480 },
    });
    await flushClientState();

    const narrowW = parseFloat(panel.style.width);
    const narrowH = parseFloat(panel.style.height);
    const narrowLeft = parseFloat(panel.style.left);
    const narrowTop = parseFloat(panel.style.top);
    expect(narrowW).toBeLessThanOrEqual(420 - 16);
    expect(narrowH).toBe(480 - 96);
    expect(narrowLeft).toBeGreaterThanOrEqual(8);
    expect(narrowLeft + narrowW).toBeLessThanOrEqual(420 - 8);
    expect(narrowTop).toBeGreaterThanOrEqual(8);
    expect(narrowTop + narrowH).toBeLessThanOrEqual(480 - 8);
  });

  test('가려선 안 되는 툴바가 화면 맨 위에 있으면 툴바를 덮지 않는 자리에 연다', async () => {
    ioMock = installMockIntersectionObserver();
    const client = createFakeClient();
    const toolbar = { x: 600, y: 12, w: 700, h: 44 };
    const { container } = renderWithClient(ElementPanel, {
      client,
      props: {
        open: true,
        viewport: { w: 1920, h: 1080 },
        initialX: 600,
        initialY: 12,
        avoidRects: [toolbar],
      },
    });
    await flushClientState();

    const panel = /** @type {HTMLElement} */ (container.querySelector('.ink-el-panel'));
    const left = parseFloat(panel.style.left);
    const top = parseFloat(panel.style.top);
    // 위에는 자리가 없고 툴바 바로 아래는 상단 섬과 겹치므로 툴바 옆에 연다. 어느 쪽이든 툴바를 덮지 않는다.
    const overlaps =
      left < toolbar.x + toolbar.w && left + 520 > toolbar.x && top < toolbar.y + toolbar.h && top + 680 > toolbar.y;
    expect(overlaps).toBe(false);
    expect(left + 520).toBeLessThanOrEqual(1920 - 8);
    expect(top + 680).toBeLessThanOrEqual(1080 - 8);
  });

  test('섬이 아래에 붙으면 그 안내 카드와 툴바를 모두 피해 연다', async () => {
    ioMock = installMockIntersectionObserver();
    const client = createFakeClient();
    const toolbar = { x: 641, y: 208, w: 660, h: 40 };
    const island = { x: 700, y: 896, w: 520, h: 68 };
    const { container } = renderWithClient(ElementPanel, {
      client,
      props: {
        open: true,
        viewport: { w: 1920, h: 1080 },
        initialX: 641,
        initialY: 12,
        avoidRects: [toolbar, island],
        islandDock: 'bottom',
      },
    });
    await flushClientState();

    const panel = /** @type {HTMLElement} */ (container.querySelector('.ink-el-panel'));
    const left = parseFloat(panel.style.left);
    const top = parseFloat(panel.style.top);
    /** @param {{ x: number, y: number, w: number, h: number }} r */
    const hits = (r) => left < r.x + r.w && left + 520 > r.x && top < r.y + r.h && top + 680 > r.y;
    expect(hits(toolbar)).toBe(false);
    expect(hits(island)).toBe(false);
  });

  test('출처 표기·교실 안전 토글 없이 CC-BY와 일반·비안전 항목을 모두 그대로 표시한다', async () => {
    ioMock = installMockIntersectionObserver();
    const base = createFakeClient();
    const searchSpy = vi.fn(async (q) => {
      const blocked = Boolean(q.onlyNoAttribution || q.classroomSafe);
      return {
        total: blocked ? 0 : 2,
        offset: 0,
        limit: 96,
        hasMore: false,
        degradedReason: null,
        correctedQuery: null,
        hiddenUnsafe: 3,
        items: blocked
          ? []
          : [
              makeItem(1, {
                attribution: {
                  spdx: 'CC-BY-4.0',
                  author: 'Creator',
                  sourceUrl: 'https://example.invalid',
                  requiresUserAttribution: true,
                  modifiedNote: '',
                },
              }),
              makeItem(2, { classroomSafe: false }),
            ],
      };
    });
    const { container } = renderWithClient(ElementPanel, {
      client: { ...base, elementsSearch: searchSpy },
      props: { open: true, viewport: { w: 1280, h: 800 } },
    });
    await flushClientState();
    await flushClientState();

    const lastQuery = searchSpy.mock.calls.at(-1)?.[0];
    expect(Boolean(lastQuery?.onlyNoAttribution)).toBe(false);
    expect(Boolean(lastQuery?.classroomSafe)).toBe(false);
    expect(container.querySelectorAll('.ink-el-tile').length).toBe(2);
    expect(container.querySelectorAll('.ink-el-cc').length).toBe(1);
    expect(container.querySelector('.ink-el-meta .ink-el-count')?.textContent?.trim()).toBe('결과 2개');
    expect(container.textContent).not.toContain('교실 안전 필터로');
  });

  test('96개 단위 요청·IntersectionObserver 자동 불러오기·중복 방지·실패 시 대체 단추를 검증한다', async () => {
    ioMock = installMockIntersectionObserver();
    const base = createFakeClient();
    const page1 = Array.from({ length: 96 }, (_, i) => makeItem(i + 1));
    const page2 = Array.from({ length: 24 }, (_, i) => makeItem(97 + i));

    /** @type {Array<{ query: any, resolve: (v: any) => void, reject: (e: any) => void }>} */
    const pending = [];
    const searchSpy = vi.fn(
      (query) =>
        new Promise((resolve, reject) => {
          pending.push({ query, resolve, reject });
        }),
    );

    const { container } = renderWithClient(ElementPanel, {
      client: { ...base, elementsSearch: searchSpy },
      props: {
        open: true,
        viewport: { w: 1280, h: 800 },
      },
    });
    await flushClientState();

    expect(searchSpy).toHaveBeenCalledTimes(1);
    expect(pending[0].query).toMatchObject({ offset: 0, limit: 96 });
    pending.shift()?.resolve({
      total: 120,
      offset: 0,
      limit: 96,
      hasMore: true,
      items: page1,
    });
    await flushClientState();
    await flushClientState();

    expect(container.querySelectorAll('.ink-el-tile').length).toBe(96);
    // 정상 자동 불러오기 상태에서는 '더 불러오기' 단추 대신 센티널이 붙는다
    expect(container.querySelector('.ink-el-more')).toBeNull();
    expect(container.querySelector('.ink-el-sentinel')).not.toBeNull();

    // 끝이 보이면 자동 요청하고, 진행 중 중복 교차는 무시한다
    ioMock.trigger(true);
    ioMock.trigger(true);
    await flushClientState();

    expect(searchSpy).toHaveBeenCalledTimes(2);
    expect(pending[0].query).toMatchObject({ offset: 96, limit: 96 });

    // 자동 불러오기 실패 시 대체 '더 불러오기' 단추가 나타난다
    pending.shift()?.reject(new Error('ipc timeout'));
    await flushClientState();
    await flushClientState();

    const retryBtn = /** @type {HTMLButtonElement | null} */ (container.querySelector('.ink-el-more'));
    expect(retryBtn).not.toBeNull();

    // 대체 단추를 눌러 재시도하면 이어서 붙고 끝난다
    await fireEvent.click(/** @type {HTMLButtonElement} */ (retryBtn));
    await flushClientState();
    expect(searchSpy).toHaveBeenCalledTimes(3);
    expect(pending[0].query).toMatchObject({ offset: 96, limit: 96 });
    pending.shift()?.resolve({
      total: 120,
      offset: 96,
      limit: 96,
      hasMore: false,
      items: page2,
    });
    await flushClientState();
    await flushClientState();

    expect(container.querySelectorAll('.ink-el-tile').length).toBe(120);
    expect(container.querySelector('.ink-el-more')).toBeNull();
    expect(container.querySelector('.ink-el-sentinel')).toBeNull();
  });

  test('검색어 변경 시 150ms 디바운스·늦게 도착한 이전 응답 무시·Esc 지우기/블러를 검증한다', async () => {
    ioMock = installMockIntersectionObserver();
    timers = setupFakeTimers();
    const base = createFakeClient();

    /** @type {Array<{ query: any, resolve: (v: any) => void }>} */
    const pending = [];
    const searchSpy = vi.fn(
      (query) =>
        new Promise((resolve) => {
          pending.push({ query, resolve });
        }),
    );
    const onSearchFocusChange = vi.fn();

    const { container } = renderWithClient(ElementPanel, {
      client: { ...base, elementsSearch: searchSpy },
      props: {
        open: true,
        viewport: { w: 1280, h: 800 },
        onSearchFocusChange,
      },
    });
    await flushClientState();

    // 초기 요청 해결
    pending.shift()?.resolve({ total: 1, offset: 0, limit: 96, hasMore: false, items: [makeItem(1, { koName: '초기 항목' })] });
    await flushClientState();

    const searchInput = /** @type {HTMLInputElement} */ (container.querySelector('.ink-el-search'));
    await fireEvent.focus(searchInput);
    expect(onSearchFocusChange).toHaveBeenCalledWith(true);

    // 150ms 디바운스 확인: 100ms 시점에는 요청되지 않고, 150ms 이후 요청된다
    await fireEvent.input(searchInput, { target: { value: '별' } });
    await timers.advance(100);
    expect(searchSpy).toHaveBeenCalledTimes(1);
    await timers.advance(60);
    expect(searchSpy).toHaveBeenCalledTimes(2);
    const staleReq = pending.shift();
    expect(staleReq?.query.q).toBe('별');

    // 이전 요청이 끝나기 전에 새 검색어 입력 + Enter로 즉시 요청
    await fireEvent.input(searchInput, { target: { value: '로켓' } });
    await fireEvent.keyDown(searchInput, { key: 'Enter' });
    await flushClientState();
    expect(searchSpy).toHaveBeenCalledTimes(3);
    const latestReq = pending.shift();
    expect(latestReq?.query.q).toBe('로켓');

    // 새 응답이 먼저 도착하고, 이전 응답이 늦게 도착해도 새 결과가 유지된다
    latestReq?.resolve({
      total: 1,
      offset: 0,
      limit: 96,
      hasMore: false,
      items: [makeItem(2, { koName: '로켓 결과' })],
    });
    await flushClientState();
    expect(container.textContent).toContain('로켓 결과');

    staleReq?.resolve({
      total: 99,
      offset: 0,
      limit: 96,
      hasMore: true,
      items: [makeItem(99, { koName: '늦게 온 별 결과' })],
    });
    await flushClientState();
    expect(container.textContent).toContain('로켓 결과');
    expect(container.textContent).not.toContain('늦게 온 별 결과');
    expect(container.querySelector('.ink-el-meta .ink-el-count')?.textContent?.trim()).toBe('결과 1개');

    // 대기 중인 디바운스가 있어도 Enter나 Esc가 중복 요청을 만들지 않는다
    await timers.advance(200);
    expect(searchSpy).toHaveBeenCalledTimes(3);

    // Esc 1회: 검색어 지우고 즉시 재조회
    await fireEvent.keyDown(searchInput, { key: 'Escape' });
    await flushClientState();
    expect(searchInput.value).toBe('');
    expect(searchSpy).toHaveBeenCalledTimes(4);
    expect(pending.shift()?.query.q).toBe('');

    // Esc 2회(비어 있을 때): 포커스 해제
    await fireEvent.keyDown(searchInput, { key: 'Escape' });
    await fireEvent.blur(searchInput);
    expect(onSearchFocusChange).toHaveBeenCalledWith(false);
  });

  test('추천 꾸러미가 초기 화면에 뜨고 카드 클릭·해제 및 검색어 입력 시 동작을 검증한다', async () => {
    ioMock = installMockIntersectionObserver();
    const base = createFakeClient();
    const searchSpy = vi.fn((q) => base.elementsSearch(q));
    const { container, getByRole } = renderWithClient(ElementPanel, {
      client: { ...base, elementsSearch: searchSpy },
      props: {
        open: true,
        viewport: { w: 1280, h: 800 },
      },
    });
    await flushClientState();
    await flushClientState();

    // 초기 화면에서는 추천 꾸러미 7개가 노출된다
    const cards = container.querySelectorAll('.ink-el-collections .ink-el-collection-card');
    expect(cards.length).toBe(7);

    // '진짜 손그림' 카드 클릭 시 style='hand-drawn'으로 검색되고 해제 바가 뜬다
    const handDrawnCard = getByRole('button', { name: /진짜 손그림/ });
    await fireEvent.click(handDrawnCard);
    await flushClientState();
    await flushClientState();

    expect(searchSpy.mock.calls.at(-1)?.[0]).toMatchObject({ style: 'hand-drawn' });
    expect(container.querySelector('.ink-el-collections')).toBeNull();
    const activeBar = container.querySelector('.ink-el-active-collection');
    expect(activeBar).not.toBeNull();

    // '전체로 돌아가기' 클릭 시 필터가 해제되고 꾸러미가 복귀한다
    const clearCollectionBtn = /** @type {HTMLButtonElement} */ (activeBar?.querySelector('button'));
    await fireEvent.click(clearCollectionBtn);
    await flushClientState();
    await flushClientState();

    expect(searchSpy.mock.calls.at(-1)?.[0].style).toBeUndefined();
    expect(searchSpy.mock.calls.at(-1)?.[0].category).toBeUndefined();
    expect(container.querySelectorAll('.ink-el-collection-card').length).toBe(7);

    // 검색어를 입력해 조회하면 꾸러미가 숨겨진다
    const searchInput = /** @type {HTMLInputElement} */ (container.querySelector('.ink-el-search'));
    await fireEvent.input(searchInput, { target: { value: '별' } });
    await fireEvent.keyDown(searchInput, { key: 'Enter' });
    await flushClientState();
    await flushClientState();
    expect(container.querySelector('.ink-el-collections')).toBeNull();
  });

  test('빠른 강의 바의 서식·강조 단추를 누르면 26종 드로어가 열리고 손그림 강조 배치가 동작한다', async () => {
    ioMock = installMockIntersectionObserver();
    const base = createFakeClient();
    const onPlace = vi.fn();
    const { container, getByRole } = renderWithClient(ElementPanel, {
      client: base,
      props: {
        open: true,
        viewport: { w: 1280, h: 800 },
        onPlace,
      },
    });
    await flushClientState();
    await flushClientState();

    // 초기에는 드로어가 접혀 있다
    expect(container.querySelector('.ink-el-presets-drawer')).toBeNull();
    const toggleBtn = getByRole('button', { name: /서식·강조/ });
    expect(toggleBtn.getAttribute('aria-expanded')).toBe('false');

    // 클릭 시 PARAMETRIC_CATALOG 26종이 펼쳐진다 (검색 그리드 .ink-el-tile.parametric는 0개 유지)
    await fireEvent.click(toggleBtn);
    await flushClientState();
    expect(toggleBtn.getAttribute('aria-expanded')).toBe('true');
    const drawer = container.querySelector('.ink-el-presets-drawer');
    expect(drawer).not.toBeNull();
    expect(drawer?.querySelectorAll('.ink-el-preset-btn').length).toBe(26);
    expect(container.querySelectorAll('.ink-el-tile.parametric').length).toBe(0);

    // '손그림 동그라미 강조' 클릭 시 parametric spec으로 onPlace가 호출된다
    const roughCircleBtn = getByRole('button', { name: /손그림 동그라미 강조/ });
    await fireEvent.click(roughCircleBtn);
    expect(onPlace).toHaveBeenCalledTimes(1);
    expect(onPlace.mock.calls[0][0]).toMatchObject({
      assetKind: 'parametric',
      elementId: 'parametric:rough-circle',
      params: expect.objectContaining({ tpl: 'rough-shape', shape: 'circle' }),
    });
  });
});
