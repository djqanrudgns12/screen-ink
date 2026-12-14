// DrawCanvas.svelte 런타임 시험(L2):
// (a) 정상 pointerdown -> pointermove -> pointerup 제스처 완주 스모크
// (b) pointerdown -> lostpointercapture(pointerup 없음) -> 새 pointerdown 시 제스처 고착 재현 검증
import { expect, test, vi } from 'vitest';
import DrawCanvas from '../lib/components/DrawCanvas.svelte';
import { createInkEngine } from '../lib/ink/inkEngine.js';
import { render } from '@testing-library/svelte';
import { tick } from 'svelte';
import { createPointerEvent, dispatchLostPointerCapture } from './helpers.js';

test('DrawCanvas 정상 pointerdown → pointermove → pointerup 시 획이 생성되고 제스처가 해제된다', async () => {
  const engine = createInkEngine({ viewport: { w: 1280, h: 720 } });
  const { getByRole } = render(DrawCanvas, {
    props: { engine, toolbar: false },
  });
  await tick();

  const canvasRoot = getByRole('application');
  canvasRoot.dispatchEvent(createPointerEvent('pointerdown', { pointerId: 1, button: 0, buttons: 1, clientX: 100, clientY: 100 }));
  canvasRoot.dispatchEvent(createPointerEvent('pointermove', { pointerId: 1, button: 0, buttons: 1, clientX: 140, clientY: 140 }));
  expect(engine.gesture?.kind).toBe('draw');

  canvasRoot.dispatchEvent(createPointerEvent('pointerup', { pointerId: 1, button: 0, buttons: 0, clientX: 140, clientY: 140 }));
  await tick();

  expect(engine.gesture).toBeNull();
  expect(engine.items.length).toBe(1);
});

// A-01: `pointerup`을 놓치고 캡처를 잃어도 제스처가 고착되지 않고 후속 우클릭이 처리된다.
test('DrawCanvas에서 pointerdown 후 pointerup 없이 lostpointercapture가 오면 제스처가 고착되지 않고 새 우클릭 pointerdown이 처리된다', async () => {
  const engine = createInkEngine({ viewport: { w: 1280, h: 720 } });
  /** @type {any[]} */
  const effects = [];
  const { getByRole } = render(DrawCanvas, {
    props: {
      engine,
      toolbar: false,
      onEffect: (fx) => effects.push(fx),
    },
  });
  await tick();

  const canvasRoot = getByRole('application');
  canvasRoot.dispatchEvent(createPointerEvent('pointerdown', { pointerId: 1, button: 0, buttons: 1, clientX: 100, clientY: 100 }));
  canvasRoot.dispatchEvent(createPointerEvent('pointermove', { pointerId: 1, button: 0, buttons: 1, clientX: 160, clientY: 140 }));
  expect(engine.gesture?.kind).toBe('draw');

  // pointerup 없이 포인터 캡처 상실
  dispatchLostPointerCapture(canvasRoot, { pointerId: 1 });
  await tick();

  // 기대 동작(수정 후): 진행 중 제스처가 정리되어 고착되지 않아야 한다.
  expect(engine.gesture).toBeNull();

  // 이어지는 새 우클릭 pointerdown(닫기/확대 복귀)이 무시되지 않고 exit 효과를 내야 한다.
  canvasRoot.dispatchEvent(createPointerEvent('pointerdown', { pointerId: 2, button: 2, buttons: 2, clientX: 160, clientY: 140 }));
  await tick();

  expect(effects).toContainEqual({ type: 'exit', reason: 'rightClick' });
});

test('A-04a: bgEl은 willReadFrequently 없이 생성되고 2D 폴백 스포이트도 eye1xCanvas로 1픽셀만 읽는다', async () => {
  /** @type {Array<{ cls: string, width: number, height: number, type: string, opts: any }>} */
  const ctxRequests = [];
  let bgGetImageDataCalls = 0;
  let eye1xDrawImageCalls = 0;
  let eye1xGetImageDataCalls = 0;

  const origGetContext = HTMLCanvasElement.prototype.getContext;
  const spy = vi.spyOn(HTMLCanvasElement.prototype, 'getContext').mockImplementation(function (type, opts) {
    /** @type {HTMLCanvasElement} */
    const self = this;
    ctxRequests.push({
      cls: self.className || '',
      width: self.width,
      height: self.height,
      type,
      opts,
    });
    if (type === 'webgl2' || type === 'webgl') return null;
    if (type !== '2d') return origGetContext.call(self, type, opts);

    const isBg = self.className.includes('ink-draw-bg');
    const isEye1x = !self.className && self.width === 1 && self.height === 1;
    const noop = () => {};
    /** @type {any} */
    const mock2d = {
      canvas: self,
      fillStyle: '#000000',
      strokeStyle: '#000000',
      lineWidth: 1,
      lineCap: 'round',
      lineJoin: 'round',
      globalAlpha: 1,
      globalCompositeOperation: 'source-over',
      font: '16px sans-serif',
      textAlign: 'left',
      textBaseline: 'top',
      save: noop,
      restore: noop,
      setTransform: noop,
      scale: noop,
      clearRect: noop,
      fillRect: noop,
      strokeRect: noop,
      beginPath: noop,
      closePath: noop,
      moveTo: noop,
      lineTo: noop,
      quadraticCurveTo: noop,
      bezierCurveTo: noop,
      arc: noop,
      ellipse: noop,
      fill: noop,
      stroke: noop,
      setLineDash: noop,
      fillText: noop,
      strokeText: noop,
      measureText: () => ({ width: 10 }),
      createPattern: () => ({ setTransform: noop }),
      drawImage() {
        if (isEye1x) eye1xDrawImageCalls += 1;
      },
      getImageData() {
        if (isBg) bgGetImageDataCalls += 1;
        if (isEye1x) eye1xGetImageDataCalls += 1;
        return { data: new Uint8ClampedArray([18, 52, 86, 255]), width: 1, height: 1 };
      },
    };
    return mock2d;
  });

  try {
    const engine = createInkEngine({ viewport: { w: 1280, h: 720 } });
    // width/naturalWidth가 없는 합성 CanvasImageSource(2D 폴백 경로)로 스포이트 검증
    const fallbackImg = /** @type {any} */ ({});
    const { container, getByRole } = render(DrawCanvas, {
      props: { engine, backgroundImage: fallbackImg, toolbar: true },
    });
    await tick();

    // 1) bgEl getContext('2d', ...)에 willReadFrequently: true가 없어야 한다
    const bgReq = ctxRequests.find((r) => r.cls.includes('ink-draw-bg') && r.type === '2d');
    expect(bgReq).toBeTruthy();
    expect(bgReq?.opts?.willReadFrequently).not.toBe(true);

    // 2) 스타일 패널 → 스포이트 활성화 → 캔버스 클릭으로 색 추출
    const styleBtn = /** @type {HTMLButtonElement} */ (container.querySelector('[data-action="style"]'));
    styleBtn.click();
    await tick();
    const eyeBtn = /** @type {HTMLButtonElement} */ (container.querySelector('[data-action="eyedropper"]'));
    expect(eyeBtn).toBeTruthy();
    eyeBtn.click();
    await tick();

    const canvasRoot = getByRole('application');
    canvasRoot.dispatchEvent(createPointerEvent('pointerdown', { pointerId: 1, button: 0, buttons: 1, clientX: 200, clientY: 160 }));
    await tick();

    expect(bgGetImageDataCalls).toBe(0);
    expect(eye1xDrawImageCalls).toBeGreaterThanOrEqual(2); // verify + pick
    expect(eye1xGetImageDataCalls).toBeGreaterThanOrEqual(2);
    expect(engine.color).toBe('#123456');
  } finally {
    spy.mockRestore();
  }
});

test('A-01: DrawCanvas 합성 포인터 시퀀스(정상·buttons=0·펜 호버·멀티 pointerId·펜 지우개)', async () => {
  const engine = createInkEngine({ viewport: { w: 1280, h: 720 } });
  const cancelSpy = vi.spyOn(engine, 'pointerCancel');
  /** @type {any[]} */
  const effects = [];
  const { getByRole } = render(DrawCanvas, {
    props: { engine, toolbar: false, onEffect: (fx) => effects.push(fx) },
  });
  await tick();

  const root = getByRole('application');

  // 1) 정상 down -> move -> up -> lostpointercapture 시 취소 0회
  root.dispatchEvent(createPointerEvent('pointerdown', { pointerId: 1, button: 0, buttons: 1, clientX: 50, clientY: 50 }));
  root.dispatchEvent(createPointerEvent('pointermove', { pointerId: 1, button: -1, buttons: 1, clientX: 150, clientY: 50 }));
  root.dispatchEvent(createPointerEvent('pointerup', { pointerId: 1, button: 0, buttons: 0, clientX: 150, clientY: 50 }));
  dispatchLostPointerCapture(root, { pointerId: 1 });
  await tick();
  expect(cancelSpy).toHaveBeenCalledTimes(0);
  expect(engine.items.length).toBe(1);
  expect(engine.gesture).toBeNull();

  // 2) pointerup 유실 후 마우스 pointermove(buttons: 0) 시 자동 pointerUp으로 확정 + 우클릭 동작
  root.dispatchEvent(createPointerEvent('pointerdown', { pointerId: 2, button: 0, buttons: 1, clientX: 60, clientY: 90 }));
  root.dispatchEvent(createPointerEvent('pointermove', { pointerId: 2, button: -1, buttons: 1, clientX: 160, clientY: 90 }));
  root.dispatchEvent(createPointerEvent('pointermove', { pointerId: 2, pointerType: 'mouse', button: -1, buttons: 0, clientX: 170, clientY: 90 }));
  await tick();
  expect(engine.gesture).toBeNull();
  expect(engine.items.length).toBe(2);

  root.dispatchEvent(createPointerEvent('pointerdown', { pointerId: 3, button: 2, buttons: 2, clientX: 170, clientY: 90 }));
  await tick();
  expect(effects).toContainEqual({ type: 'exit', reason: 'rightClick' });

  // 3) 펜 호버(pointerType: 'pen', buttons: 0)는 활성 제스처를 오인 종료하지 않음 + 다른 pointerId 무시
  root.dispatchEvent(createPointerEvent('pointerdown', { pointerId: 4, pointerType: 'pen', button: 0, buttons: 1, clientX: 40, clientY: 130 }));
  root.dispatchEvent(createPointerEvent('pointermove', { pointerId: 99, pointerType: 'touch', button: -1, buttons: 1, clientX: 400, clientY: 400 }));
  dispatchLostPointerCapture(root, { pointerId: 99 });
  root.dispatchEvent(createPointerEvent('pointermove', { pointerId: 4, pointerType: 'pen', button: -1, buttons: 0, clientX: 120, clientY: 130 }));
  expect(engine.gesture?.kind).toBe('draw');
  root.dispatchEvent(createPointerEvent('pointerup', { pointerId: 4, pointerType: 'pen', button: 0, buttons: 0, clientX: 120, clientY: 130 }));
  expect(engine.gesture).toBeNull();
  expect(engine.items.length).toBe(3);

  // 4) 펜 지우개(buttons & 32)로 기존 획 지우기 후 도구 유지
  root.dispatchEvent(createPointerEvent('pointerdown', { pointerId: 5, pointerType: 'pen', button: 0, buttons: 32, clientX: 50, clientY: 50 }));
  expect(engine.gesture?.kind).toBe('erase');
  root.dispatchEvent(createPointerEvent('pointermove', { pointerId: 5, pointerType: 'pen', button: -1, buttons: 32, clientX: 150, clientY: 50 }));
  root.dispatchEvent(createPointerEvent('pointerup', { pointerId: 5, pointerType: 'pen', button: 0, buttons: 0, clientX: 150, clientY: 50 }));
  expect(engine.items.length).toBe(2);
  expect(engine.tool).toBe('pen');
});

/** @param {any} stroke */
function strokeMaxX(stroke) {
  const xs = (stroke?.points ?? []).map((/** @type {any} */ p) => (Array.isArray(p) ? p[0] : p.x));
  return xs.length ? Math.max(...xs) : NaN;
}

test('A-01 회귀: 터치 pointerup을 놓쳐도 새 primary pointerId 입력은 받고 둘째 손가락은 무시한다', async () => {
  const engine = createInkEngine({ viewport: { w: 1280, h: 720 } });
  const { getByRole } = render(DrawCanvas, { props: { engine, toolbar: false } });
  await tick();
  const root = getByRole('application');
  const touch = { pointerType: 'touch' };

  root.dispatchEvent(createPointerEvent('pointerdown', { ...touch, pointerId: 10, button: 0, buttons: 1, clientX: 50, clientY: 50 }));
  root.dispatchEvent(createPointerEvent('pointermove', { ...touch, pointerId: 10, button: -1, buttons: 1, clientX: 150, clientY: 50 }));
  // pointerup 유실 → 다음 터치는 새 id(primary)
  root.dispatchEvent(createPointerEvent('pointerdown', { ...touch, pointerId: 11, button: 0, buttons: 1, clientX: 50, clientY: 200 }));
  // 둘째 손가락(isPrimary=false)은 무시
  root.dispatchEvent(createPointerEvent('pointerdown', { ...touch, pointerId: 12, isPrimary: false, button: 0, buttons: 1, clientX: 600, clientY: 600 }));
  root.dispatchEvent(createPointerEvent('pointermove', { ...touch, pointerId: 11, button: -1, buttons: 1, clientX: 150, clientY: 200 }));
  expect(engine.gesture?.kind).toBe('draw');
  root.dispatchEvent(createPointerEvent('pointerup', { ...touch, pointerId: 11, button: 0, buttons: 0, clientX: 150, clientY: 200 }));
  await tick();
  expect(engine.gesture).toBeNull();
  expect(engine.items.length).toBe(2);
});

test('A-01 회귀: 왼·오른 버튼을 함께 누르고 오른쪽을 나중에 떼도 획이 확정된다', async () => {
  const engine = createInkEngine({ viewport: { w: 1280, h: 720 } });
  const cancelSpy = vi.spyOn(engine, 'pointerCancel');
  const { getByRole } = render(DrawCanvas, { props: { engine, toolbar: false } });
  await tick();
  const root = getByRole('application');

  root.dispatchEvent(createPointerEvent('pointerdown', { pointerId: 1, button: 0, buttons: 1, clientX: 50, clientY: 50 }));
  root.dispatchEvent(createPointerEvent('pointermove', { pointerId: 1, button: -1, buttons: 1, clientX: 150, clientY: 50 }));
  // 마지막으로 떼진 버튼이 오른쪽(button 2, buttons 0)
  root.dispatchEvent(createPointerEvent('pointerup', { pointerId: 1, button: 2, buttons: 0, clientX: 150, clientY: 50 }));
  dispatchLostPointerCapture(root, { pointerId: 1 });
  await tick();
  expect(cancelSpy).toHaveBeenCalledTimes(0);
  expect(engine.gesture).toBeNull();
  expect(engine.items.length).toBe(1);
});

test('A-01 회귀: 마우스 buttons=0 자동 복구는 다시 들어온 지점까지 선을 잇지 않는다', async () => {
  const engine = createInkEngine({ viewport: { w: 1280, h: 720 } });
  const { getByRole } = render(DrawCanvas, { props: { engine, toolbar: false } });
  await tick();
  const root = getByRole('application');

  root.dispatchEvent(createPointerEvent('pointerdown', { pointerId: 1, button: 0, buttons: 1, clientX: 60, clientY: 90 }));
  root.dispatchEvent(createPointerEvent('pointermove', { pointerId: 1, button: -1, buttons: 1, clientX: 160, clientY: 90 }));
  root.dispatchEvent(createPointerEvent('pointermove', { pointerId: 1, button: -1, buttons: 0, clientX: 900, clientY: 600 }));
  await tick();
  expect(engine.gesture).toBeNull();
  expect(engine.items.length).toBe(1);
  expect(strokeMaxX(engine.items[0])).toBeLessThan(400);
});

/** rAF를 손으로 돌린다(프레임 시각을 시험이 정한다). */
function manualRaf() {
  let id = 0;
  /** @type {Map<number, FrameRequestCallback>} */
  const pending = new Map();
  vi.stubGlobal('requestAnimationFrame', (/** @type {FrameRequestCallback} */ cb) => {
    id += 1;
    pending.set(id, cb);
    return id;
  });
  vi.stubGlobal('cancelAnimationFrame', (/** @type {number} */ h) => {
    pending.delete(h);
  });
  return {
    get size() {
      return pending.size;
    },
    /** @param {number} t */
    flush(t) {
      const cbs = [...pending.values()];
      pending.clear();
      for (const cb of cbs) cb(t);
    },
  };
}

// 판서 휠 확대(Alt+1) = 실시간 확대(Alt+2)와 같은 움직임: 휠은 목표만, 화면은 프레임마다 감쇠로 다가가고 닿으면 멈춘다.
test('휠 확대: 사건에서는 목표만 옮기고 rAF마다 부드럽게 다가가 닿으면 프레임을 멈춘다', async () => {
  const raf = manualRaf();
  try {
    const engine = createInkEngine({ viewport: { w: 1280, h: 720 }, platform: 'macos' });
    const { getByRole } = render(DrawCanvas, { props: { engine, toolbar: false } });
    await tick();
    let t = 1000;
    for (let i = 0; i < 5 && raf.size; i++) raf.flush((t += 16));
    expect(raf.size).toBe(0);

    const root = getByRole('application');
    vi.spyOn(root, 'getBoundingClientRect').mockReturnValue(new DOMRect(0, 0, 1280, 720));
    // 맥 마우스 휠을 천천히 한 칸(0.1줄 × 40 px)
    const ev = new WheelEvent('wheel', { deltaY: -4.000244140625, deltaMode: 0, clientX: 640, clientY: 360, bubbles: true, cancelable: true });
    // happy-dom의 WheelEvent가 MouseEvent 좌표를 전달하지 않는 버전도 실제 브라우저와 같은 고정점을 쓴다.
    Object.defineProperties(ev, { clientX: { value: 640 }, clientY: { value: 360 } });
    root.dispatchEvent(ev);
    expect(ev.defaultPrevented).toBe(true);
    expect(engine.view.s).toBe(1);
    expect(engine.zoomTarget).toBe(1.1);
    expect(raf.size).toBe(1);

    /** @type {number[]} */
    const seen = [];
    for (let i = 0; i < 60 && raf.size; i++) {
      raf.flush((t += 1000 / 60));
      seen.push(engine.view.s);
    }
    expect(engine.view.s).toBe(1.1);
    expect(engine.zoomTarget).toBeNull();
    expect(raf.size).toBe(0);
    // 보기 알림이 건 마지막 한 프레임은 그릴 것 없이 끝난다(가장자리 밀기와 같은 흐름)
    const moving = seen.filter((s, i) => i === 0 || s !== seen[i - 1]);
    expect(moving.length).toBeGreaterThanOrEqual(8);
    expect(seen.length - moving.length).toBeLessThanOrEqual(1);
    expect(seen[0]).toBeGreaterThan(1);
    expect(seen[0]).toBeLessThan(1.1);
    for (let i = 1; i < moving.length; i++) expect(moving[i]).toBeGreaterThan(moving[i - 1]);
  } finally {
    vi.unstubAllGlobals();
  }
});

test('Alt+1 판서 커서 링은 cursor:none 없이 SVG 하드웨어 커서를 유지하고 도구/휠 전환에도 스피너·소실이 없다', async () => {
  const engine = createInkEngine({ viewport: { w: 1280, h: 720 } });
  const { container, getByRole } = render(DrawCanvas, {
    props: { engine, toolbar: false },
  });
  await tick();

  const root = getByRole('application');
  expect(root.hasAttribute('data-ring')).toBe(false);
  expect(root.style.cursor).not.toBe('none');
  const penCursor = root.style.cursor;
  expect(penCursor).toContain('data:image/svg+xml');
  expect(container.querySelector('.ink-draw-ring')).toBeNull();

  // 형광펜·지우개 전환 시에도 hardware SVG cursor 유지 (`syncDom`은 rAF에서 실행됨)
  engine.setTool('marker');
  engine.notify();
  await vi.waitFor(() => {
    expect(root.style.cursor).toContain('data:image/svg+xml');
    expect(root.style.cursor).not.toBe(penCursor);
  });
  expect(root.style.cursor).not.toBe('none');

  engine.setTool('eraser');
  engine.notify();
  await vi.waitFor(() => {
    expect(root.style.cursor).toContain('data:image/svg+xml');
    expect(root.style.cursor).not.toBe(penCursor);
  });
  expect(root.style.cursor).not.toBe('none');

  // 휠 확대 이벤트 후에도 SVG 하드웨어 커서 유지
  root.dispatchEvent(new WheelEvent('wheel', { deltaY: -120, clientX: 400, clientY: 300, bubbles: true, cancelable: true }));
  await tick();
  expect(root.style.cursor).toContain('data:image/svg+xml');

  // 텍스트 도구에서는 인라인 cursor 스타일을 비워 CSS cursor: text가 적용되게 한다
  engine.setTool('text');
  engine.notify();
  await vi.waitFor(() => {
    expect(root.style.cursor).toBe('');
  });
});

test('DrawCanvas 도구 막대 저장 단추 클릭 시 SaveMenu가 밀착 열리고 지정 폴더/다른 이름으로 저장을 호출한다', async () => {
  const engine = createInkEngine({ viewport: { w: 1280, h: 720 } });
  /** @type {any[]} */
  const effects = [];
  const { container, getByRole } = render(DrawCanvas, {
    props: {
      engine,
      toolbar: true,
      saveHints: { designated: '내 캡처', designatedTitle: 'C:\\Shots', recent: '수업자료', recentTitle: 'D:\\수업자료' },
      onEffect: (fx) => effects.push(fx),
    },
  });
  await tick();

  const saveBtn = /** @type {HTMLButtonElement | null} */ (container.querySelector('[data-action="save"]'));
  expect(saveBtn).not.toBeNull();
  saveBtn?.click();
  await tick();

  const menu = getByRole('menu');
  expect(menu.textContent).toContain('내 캡처');
  expect(menu.textContent).toContain('수업자료');

  // Esc 누르면 메뉴만 닫히고 판서 종료(exit)는 발생하지 않는다
  window.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', code: 'Escape', bubbles: true, cancelable: true }));
  await tick();
  expect(container.querySelector('[role="menu"]')).toBeNull();
  expect(effects.some((fx) => fx.type === 'exit')).toBe(false);

  // 색 패널 열기 후 저장 단추 클릭 시 색 패널이 닫히고 저장 메뉴가 열린다(상호 배타)
  const styleBtn = /** @type {HTMLButtonElement | null} */ (container.querySelector('[data-action="style"]'));
  styleBtn?.click();
  await tick();
  expect(container.querySelector('.ink-cw-panel')).not.toBeNull();

  saveBtn?.click();
  await tick();
  expect(container.querySelector('.ink-cw-panel')).toBeNull();
  expect(container.querySelector('[role="menu"]')).not.toBeNull();

  // 지정 폴더 저장
  const designatedBtn = /** @type {HTMLButtonElement | null} */ (container.querySelector('[data-action="save-designated"]'));
  designatedBtn?.click();
  await tick();
  expect(effects).toContainEqual({ type: 'save' });
  expect(container.querySelector('[role="menu"]')).toBeNull();

  // 다시 열어 다른 이름으로 저장
  saveBtn?.click();
  await tick();
  const saveAsBtn = /** @type {HTMLButtonElement | null} */ (container.querySelector('[data-action="save-as"]'));
  saveAsBtn?.click();
  await tick();
  expect(effects).toContainEqual({ type: 'saveAs' });
  expect(container.querySelector('[role="menu"]')).toBeNull();
});

test('확대 중 가장자리 30px 띠에서 도구 막대나 패널 UI 위로 포인터가 이동하면 tick 10회 후에도 화면이 자동 흐르지 않는다', async () => {
  const engine = createInkEngine({
    viewport: { w: 1280, h: 720 },
    view: { s: 2, tx: -320, ty: -180 },
  });
  engine.edgePushCooldownMs = 0;
  const { container, getByRole } = render(DrawCanvas, {
    props: { engine, toolbar: true },
  });
  await tick();

  const root = getByRole('application');
  vi.spyOn(root, 'getBoundingClientRect').mockReturnValue(new DOMRect(0, 0, 1280, 720));

  // 하단 가장자리 30px 띠 안(y=710)으로 먼저 이동 -> 가장자리 밀기 영역 진입 확인
  root.dispatchEvent(createPointerEvent('pointermove', { pointerId: 1, button: -1, buttons: 0, clientX: 640, clientY: 710 }));
  expect(engine.edgePushActive()).toBe(true);

  // 이어서 하단 도구 막대 UI 요소 위로 포인터 이동
  const toolbarEl = /** @type {HTMLElement} */ (container.querySelector('.ink-draw-ui'));
  expect(toolbarEl).toBeTruthy();
  toolbarEl.dispatchEvent(createPointerEvent('pointermove', { pointerId: 1, button: -1, buttons: 0, clientX: 640, clientY: 705 }));
  await tick();

  const before = { ...engine.view };
  let t = 1000;
  for (let i = 0; i < 10; i++) {
    engine.tick((t += 16));
  }
  expect(engine.view.tx).toBe(before.tx);
  expect(engine.view.ty).toBe(before.ty);
});

test('그리기·지우개 도중 lostpointercapture 발생 시 획과 지우기를 확정하고 선택 이동은 취소하며 정상 pointerup 뒤 중복 처리하지 않는다', async () => {
  const engine = createInkEngine({ viewport: { w: 1280, h: 720 } });
  const { getByRole } = render(DrawCanvas, {
    props: { engine, toolbar: false },
  });
  await tick();
  const root = getByRole('application');

  // 1) 그리기 도중 lostpointercapture -> 획이 버려지지 않고 1개 확정
  root.dispatchEvent(createPointerEvent('pointerdown', { pointerId: 1, button: 0, buttons: 1, clientX: 80, clientY: 80 }));
  root.dispatchEvent(createPointerEvent('pointermove', { pointerId: 1, button: -1, buttons: 1, clientX: 200, clientY: 80 }));
  expect(engine.gesture?.kind).toBe('draw');
  dispatchLostPointerCapture(root, { pointerId: 1 });
  await tick();
  expect(engine.gesture).toBeNull();
  expect(engine.items.length).toBe(1);

  // 2) 선택 이동 도중 lostpointercapture -> 이동 취소(원래 좌표 유지)
  const beforeX = engine.items[0].bbox.x;
  engine.setTool('select');
  root.dispatchEvent(createPointerEvent('pointerdown', { pointerId: 2, button: 0, buttons: 1, clientX: 80, clientY: 80 }));
  root.dispatchEvent(createPointerEvent('pointermove', { pointerId: 2, button: -1, buttons: 1, clientX: 300, clientY: 220 }));
  expect(engine.gesture?.kind).toBe('move');
  dispatchLostPointerCapture(root, { pointerId: 2 });
  await tick();
  expect(engine.gesture).toBeNull();
  expect(engine.items[0].bbox.x).toBe(beforeX);

  // 3) 지우개 도중 lostpointercapture -> 지우던 대상 확정 삭제
  engine.setTool('eraser');
  root.dispatchEvent(createPointerEvent('pointerdown', { pointerId: 3, button: 0, buttons: 1, clientX: 70, clientY: 80 }));
  root.dispatchEvent(createPointerEvent('pointermove', { pointerId: 3, button: -1, buttons: 1, clientX: 210, clientY: 80 }));
  expect(engine.gesture?.kind).toBe('erase');
  dispatchLostPointerCapture(root, { pointerId: 3 });
  await tick();
  expect(engine.gesture).toBeNull();
  expect(engine.items.length).toBe(0);

  // 4) 정상 pointerup 직후 브라우저가 연이어 보내는 lostpointercapture는 중복 처리하지 않는다
  engine.setTool('pen');
  root.dispatchEvent(createPointerEvent('pointerdown', { pointerId: 4, button: 0, buttons: 1, clientX: 90, clientY: 120 }));
  root.dispatchEvent(createPointerEvent('pointermove', { pointerId: 4, button: -1, buttons: 1, clientX: 220, clientY: 120 }));
  root.dispatchEvent(createPointerEvent('pointerup', { pointerId: 4, button: 0, buttons: 0, clientX: 220, clientY: 120 }));
  dispatchLostPointerCapture(root, { pointerId: 4 });
  await tick();
  expect(engine.items.length).toBe(1);
});


test('숨긴 도구 막대의 복원 칩 위에서 칩을 눌러 되살리면 칩 호버가 풀려 커서 링이 돌아온다', async () => {
  const engine = createInkEngine({ viewport: { w: 1280, h: 720 } });
  const { container, getByRole } = render(DrawCanvas, {
    props: { engine, toolbar: true },
  });
  await tick();

  const root = getByRole('application');
  const penCursor = root.style.cursor;
  expect(penCursor).toContain('data:image/svg+xml');

  // V(d-toolbar)로 도구 막대를 숨기면 복원 칩이 뜬다
  window.dispatchEvent(new KeyboardEvent('keydown', { code: 'KeyV', key: 'v', bubbles: true, cancelable: true }));
  await tick();
  const chip = /** @type {HTMLElement} */ (container.querySelector('.ink-draw-restore-chip'));
  expect(chip).toBeTruthy();

  // 칩 위에서는 그리기 커서 링 대신 기본 커서
  chip.dispatchEvent(createPointerEvent('pointerenter', { bubbles: false, buttons: 0 }));
  await tick();
  expect(root.style.cursor).not.toContain('data:image/svg+xml');

  // 칩을 누르면 칩이 사라져 pointerleave가 오지 않는다 — 그래도 링이 돌아와야 한다
  chip.dispatchEvent(new MouseEvent('click', { bubbles: true, cancelable: true }));
  await tick();
  expect(container.querySelector('.ink-draw-restore-chip')).toBeNull();
  expect(root.style.cursor).toBe(penCursor);
});
