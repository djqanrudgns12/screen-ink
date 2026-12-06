// ZoomHud.svelte 런타임 시험(L2): 커서 표시기·위치 지도는 반응성 재렌더 없이 rAF에서 직접 옮기고,
// 시각이 붙은 표본은 화면에 보일 순간까지 외삽한다(지연 보상). 시각 없는 표본(골든·가짜)은 받은 자리 그대로.
import { flushSync } from 'svelte';
import { render } from '@testing-library/svelte';
import { afterEach, beforeEach, expect, test, vi } from 'vitest';
import ZoomHud from '../lib/screens/ZoomHud.svelte';
import { DEFAULT_FRAME_MS } from '../lib/models/zoomHudMotion.js';

const origRaf = globalThis.requestAnimationFrame;
const origCancelRaf = globalThis.cancelAnimationFrame;
/** @type {Map<number, FrameRequestCallback>} */
let frames = new Map();
let nextId = 1;

beforeEach(() => {
  frames = new Map();
  nextId = 1;
  globalThis.requestAnimationFrame = (cb) => {
    const id = nextId++;
    frames.set(id, cb);
    return id;
  };
  globalThis.cancelAnimationFrame = (id) => {
    frames.delete(id);
  };
});

afterEach(() => {
  globalThis.requestAnimationFrame = origRaf;
  globalThis.cancelAnimationFrame = origCancelRaf;
});

/** @param {number} ts */
function runFrame(ts) {
  const cbs = [...frames.values()];
  frames.clear();
  for (const cb of cbs) cb(ts);
  flushSync();
}

function mockClient() {
  /** @type {((e: any) => void) | null} */
  let handler = null;
  return {
    client: /** @type {any} */ ({
      subscribe(fn) {
        handler = fn;
        return () => {
          handler = null;
        };
      },
      uiLog() {},
    }),
    /** @param {any} e */
    emit(e) {
      handler?.(e);
      flushSync();
    },
  };
}

const base = {
  session: 1,
  monitorId: 0,
  monitorLabel: '모니터 1',
  scale: 2,
  scaleLabel: '×2.0',
  viewport: { x: 0.25, y: 0.25, w: 0.5, h: 0.5 },
  cursorCss: { x: 140, y: 100 },
  cursorStyle: 'brackets',
  showMinimap: true,
  locked: false,
};

/** @param {HTMLElement | null} el */
function translate(el) {
  const m = /translate3d\(([-\d.e]+)px,\s*([-\d.e]+)px/.exec(el?.style.transform ?? '');
  return m ? { x: Number(m[1]), y: Number(m[2]) } : null;
}

test('시각 없는 표본은 붙는 순간 받은 자리 그대로 놓이고, 커서만 움직인 표본은 재렌더 없이 rAF에서 옮긴다', () => {
  const { client, emit } = mockClient();
  const { container } = render(ZoomHud, { props: { client } });
  emit({ type: 'zoom', zoom: { ...base } });
  const cursor = /** @type {HTMLElement} */ (container.querySelector('.ink-zoom-cursor'));
  expect(cursor).toBeTruthy();
  expect(translate(cursor)).toEqual({ x: 140, y: 100 });
  const view = /** @type {HTMLElement} */ (container.querySelector('.ink-minimap-view'));
  expect(view.style.left).toBe('25%');

  emit({ type: 'zoom', zoom: { ...base, cursorCss: { x: 150, y: 104 }, viewport: { x: 0.3, y: 0.25, w: 0.5, h: 0.5 } } });
  expect(container.querySelector('.ink-zoom-cursor')).toBe(cursor);
  expect(translate(cursor), 'rAF 전에는 DOM을 건드리지 않는다').toEqual({ x: 140, y: 100 });
  expect(view.style.left).toBe('25%');
  runFrame(1000);
  expect(container.querySelector('.ink-zoom-cursor'), '같은 요소(구조 재렌더 없음)').toBe(cursor);
  expect(translate(cursor)).toEqual({ x: 150, y: 104 });
  expect(view.style.left).toBe('30%');
  expect(frames.size, '외삽할 것이 없으면 rAF를 멈춘다').toBe(0);
});

test('모니터 DPI와 다른 HUD 배율에서도 정지 커서의 물리 핫스팟을 유지한다', () => {
  const origDpr = window.devicePixelRatio;
  const matchMedia = vi.spyOn(window, 'matchMedia');
  const { client, emit } = mockClient();
  const { container } = render(ZoomHud, { props: { client } });
  try {
    // 150% 모니터에서 원점 기준 물리 (1200, 600)에 멈춘 커서. 이후 새 표본은 없다.
    Object.defineProperty(window, 'devicePixelRatio', { configurable: true, value: 1 });
    emit({ type: 'zoom', zoom: { ...base, monitorScale: 1.5, cursorCss: { x: 800, y: 400 } } });
    const cursor = /** @type {HTMLElement} */ (container.querySelector('.ink-zoom-cursor'));
    for (const dpr of [1, 1.25, 1.5, 1.75, 2]) {
      Object.defineProperty(window, 'devicePixelRatio', { configurable: true, value: dpr });
      const query = matchMedia.mock.results.at(-1)?.value;
      query.dispatchEvent(new Event('change'));
      runFrame(1000);
      const p = translate(cursor);
      expect(p.x * dpr).toBeCloseTo(1200, 8);
      expect(p.y * dpr).toBeCloseTo(600, 8);
    }
  } finally {
    Object.defineProperty(window, 'devicePixelRatio', { configurable: true, value: origDpr });
  }
});

test('시각이 붙은 움직임은 표본 나이 + 1프레임만큼 앞으로 외삽해 그린다(지연 보상)', () => {
  const now = vi.spyOn(performance, 'now');
  const wall = vi.spyOn(Date, 'now');
  const WALL = 1_765_000_000_000;
  const { client, emit } = mockClient();
  const { container } = render(ZoomHud, { props: { client } });

  // 1000 px/s 오른쪽 이동, 표본은 읽은 지 5 ms 뒤 도착
  now.mockReturnValue(2000);
  wall.mockReturnValue(WALL + 5);
  emit({ type: 'zoom', zoom: { ...base, cursorCss: { x: 100, y: 100 }, sampleT: WALL } });
  now.mockReturnValue(2016);
  wall.mockReturnValue(WALL + 16 + 5);
  emit({ type: 'zoom', zoom: { ...base, cursorCss: { x: 116, y: 100 }, sampleT: WALL + 16 } });

  const cursor = /** @type {HTMLElement} */ (container.querySelector('.ink-zoom-cursor'));
  runFrame(2018);
  const p = translate(cursor);
  // 표본(2011) → rAF 2018 + 표시 1프레임(16.67) = 23.67 ms 앞 = 23.67 px (장치 픽셀 스냅)
  expect(p?.y).toBe(100);
  const dpr = window.devicePixelRatio || 1;
  expect(p?.x).toBe(Math.round((116 + 7 + DEFAULT_FRAME_MS) * dpr) / dpr);
  expect(frames.size, '움직이는 동안 rAF를 이어 간다').toBe(1);

  // 멈춤 표본: 같은 자리·새 시각 → 그 자리로 서고 rAF가 멈춘다
  now.mockReturnValue(2032);
  wall.mockReturnValue(WALL + 32 + 5);
  emit({ type: 'zoom', zoom: { ...base, cursorCss: { x: 116, y: 100 }, sampleT: WALL + 32 } });
  runFrame(2034);
  expect(translate(cursor)).toEqual({ x: 116, y: 100 });
  runFrame(2050);
  expect(frames.size).toBe(0);
});

test('C2: 저속 이동(≤150 px/s)에서는 외삽하지 않고 rAF를 멈추며, DPR 픽셀 격자에 스냅된다', () => {
  const origDpr = window.devicePixelRatio;
  Object.defineProperty(window, 'devicePixelRatio', { configurable: true, value: 1.5 });
  const now = vi.spyOn(performance, 'now');
  const wall = vi.spyOn(Date, 'now');
  const WALL = 1_765_000_000_000;
  try {
    const { client, emit } = mockClient();
    const { container } = render(ZoomHud, { props: { client } });

    now.mockReturnValue(1000);
    wall.mockReturnValue(WALL + 4);
    emit({ type: 'zoom', zoom: { ...base, cursorCss: { x: 200, y: 150 }, sampleT: WALL } });
    // 16 ms 후 1 px 이동 = 62.5 px/s (저속 데드밴드 이내)
    now.mockReturnValue(1016);
    wall.mockReturnValue(WALL + 20);
    emit({ type: 'zoom', zoom: { ...base, cursorCss: { x: 201, y: 150.2 }, sampleT: WALL + 16 } });

    runFrame(1018);
    const p = translate(/** @type {HTMLElement} */ (container.querySelector('.ink-zoom-cursor')));
    expect(p).toEqual({
      x: Math.round(201 * 1.5) / 1.5,
      y: Math.round(150.2 * 1.5) / 1.5,
    });
    expect(frames.size, '저속 데드밴드 구간은 불필요한 외삽 rAF를 멈춘다').toBe(0);
  } finally {
    Object.defineProperty(window, 'devicePixelRatio', { configurable: true, value: origDpr });
  }
});

test('스타일·잠금이 바뀌면 같은 차례에 배지 뒤집기를 다시 재고, 끝(null)이면 거둔다', () => {
  const { client, emit } = mockClient();
  const { container } = render(ZoomHud, { props: { client } });
  const w = window.innerWidth;
  emit({ type: 'zoom', zoom: { ...base, cursorCss: { x: w - 30, y: 100 } } });
  const cursor = /** @type {HTMLElement} */ (container.querySelector('.ink-zoom-cursor'));
  expect(cursor.dataset.flipX, 'brackets는 배지가 없다').toBe('false');
  emit({ type: 'zoom', zoom: { ...base, cursorCss: { x: w - 30, y: 100 }, cursorStyle: 'pill' } });
  expect(container.querySelector('.ink-zoom-cursor')).toBe(cursor);
  expect(cursor.dataset.flipX, '알약은 오른쪽 가장자리에서 안쪽으로').toBe('true');
  expect(container.querySelector('.ink-zoom-pill')?.textContent).toContain('×2.0');

  emit({ type: 'zoom', zoom: null });
  expect(container.querySelector('.ink-zoom-hud')).toBeNull();
  expect(frames.size).toBeLessThanOrEqual(1);
  runFrame(3000);
  expect(container.querySelector('.ink-zoom-hud')).toBeNull();
});
