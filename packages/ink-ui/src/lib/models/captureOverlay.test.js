import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import {
  MAGNIFIER_LENS,
  WINDOW_CORNER_RADIUS,
  findMonitorForOverlay,
  clientToPhysicalPixel,
  clientToPhysical,
  physicalToClient,
  isPhysicalPointInMonitor,
  isPhysicalRectOverlappingMonitor,
  physicalRectToClient,
  resolveMonitorHighlight,
  computeA1SelectionGeometry,
  resolveCaptureFrame,
  resolveCaptureStageHint,
  selectionFrameVariant,
  formatRectSize,
  windowCornerRadius,
  clipGuideToMonitor,
  resolveMonitorGuides,
  toCapturePointerInput,
  toCaptureWheelInput,
  createWheelAccumulator,
  shouldPreventCaptureKey,
  toCaptureKeyInput,
  clientToImagePixel,
  magnifierImagePixel,
  overlayGripCursor,
  computeSampleRect,
  buildMagnifierPatch,
  computeMagnifierPosition,
  computeFixedCaptureRect,
  computeCustomBadgePosition,
  resolveCustomSelectionKey,
  formatHex,
  formatRgb,
  formatColor,
  toggleColorFormat,
} from './captureOverlay.js';

test('converts logical CSS coordinates to physical pixels and back across DPI scales and negative monitor bounds', () => {
  const primary = { bounds: { x: 0, y: 0, w: 2560, h: 1440 }, scale: 1.25 };
  assert.deepEqual(clientToPhysical(100, 200, primary), { x: 125, y: 250 });
  assert.deepEqual(physicalToClient(125, 250, primary), { x: 100, y: 200 });

  const leftSecondary = { bounds: { x: -1920, y: 120, w: 1920, h: 1080 }, scale: 1.5 };
  assert.deepEqual(clientToPhysical(400, 300, leftSecondary), { x: -1320, y: 570 });
  assert.deepEqual(physicalToClient(-1320, 570, leftSecondary), { x: 400, y: 300 });
});

test('checks whether a physical point belongs to a monitor bounds rect', () => {
  const mon = { bounds: { x: 1920, y: 0, w: 1920, h: 1080 } };
  assert.equal(isPhysicalPointInMonitor(1920, 0, mon), true);
  assert.equal(isPhysicalPointInMonitor(3839, 1079, mon), true);
  assert.equal(isPhysicalPointInMonitor(3840, 0, mon), false);
  assert.equal(isPhysicalPointInMonitor(1919, 500, mon), false);
});

test('maps client coordinates to clamped image pixels identically to 1:1 physical coords when viewport matches monitor', () => {
  // 150% DPI monitor: physical 1920x1080, CSS viewport 1280x720
  assert.deepEqual(clientToImagePixel(400, 300, 1280, 720, 1920, 1080), { x: 600, y: 450 });
  // Out-of-range coordinates clamp safely
  assert.deepEqual(clientToImagePixel(-10, 9999, 1280, 720, 1920, 1080), { x: 0, y: 1079 });
});

test('computes safe sample rect and builds 13x11 magnifier patch including monitor edges', () => {
  // Top-left corner (0, 0) on a 10x10 image
  const edgeRect = computeSampleRect(0, 0, 10, 10);
  assert.deepEqual(edgeRect, { sx: 0, sy: 0, sw: 7, sh: 6, dstCol: 6, dstRow: 5 });

  // Fill 7x6 source patch with distinct pixel at (0,0) = orange #FF9F0A
  const src = new Uint8ClampedArray(edgeRect.sw * edgeRect.sh * 4);
  src[0] = 255;
  src[1] = 159;
  src[2] = 10;
  src[3] = 255;

  const patch = buildMagnifierPatch(src, edgeRect);
  assert.equal(patch.width, MAGNIFIER_LENS.cols);
  assert.equal(patch.height, MAGNIFIER_LENS.rows);
  assert.deepEqual(patch.centerRgb, [255, 159, 10]);

  // Top-left of patch (out-of-bounds) stays transparent
  assert.equal(patch.data[3], 0);

  // Bottom-right corner (9, 9) on a 10x10 image
  const brRect = computeSampleRect(9, 9, 10, 10);
  assert.deepEqual(brRect, { sx: 3, sy: 4, sw: 7, sh: 6, dstCol: 0, dstRow: 0 });
});

test('positions magnifier at bottom-right by default and flips near viewport edges', () => {
  // Middle of 1920x1080
  const mid = computeMagnifierPosition(500, 400, 1920, 1080, 196, 111);
  assert.deepEqual(mid, { x: 518, y: 418, flipX: false, flipY: false });

  // Near right edge -> flips horizontally to left of cursor
  const right = computeMagnifierPosition(1850, 400, 1920, 1080, 196, 111);
  assert.equal(right.flipX, true);
  assert.equal(right.flipY, false);
  assert.equal(right.x, 1850 - 18 - 196);

  // Near bottom edge -> flips vertically above cursor
  const bottom = computeMagnifierPosition(500, 1020, 1920, 1080, 196, 111);
  assert.equal(bottom.flipX, false);
  assert.equal(bottom.flipY, true);
  assert.equal(bottom.y, 1020 - 18 - 111);

  // Bottom-right corner -> flips both axes
  const corner = computeMagnifierPosition(1900, 1060, 1920, 1080, 196, 111);
  assert.equal(corner.flipX, true);
  assert.equal(corner.flipY, true);
  assert.ok(corner.x + 196 <= 1920 - 8);
  assert.ok(corner.y + 111 <= 1080 - 8);
});

test('formats HEX and RGB color strings with clamping and Shift format toggle', () => {
  assert.equal(formatHex([255, 159, 10]), '#FF9F0A');
  assert.equal(formatHex([0, 260, -5]), '#00FF00');
  assert.equal(formatRgb([255, 159, 10]), '255, 159, 10');
  assert.equal(formatColor([18, 18, 18], 'hex'), '#121212');
  assert.equal(formatColor([18, 18, 18], 'rgb'), '18, 18, 18');
  assert.equal(toggleColorFormat('hex'), 'rgb');
  assert.equal(toggleColorFormat('rgb'), 'hex');
});

test('finds only matching monitor from overlay session', () => {
  const overlay = {
    session: 1,
    kind: 'region',
    cursor: { x: 100, y: 100 },
    monitors: [
      { id: 0, bounds: { x: 0, y: 0, w: 1920, h: 1080 }, work: { x: 0, y: 0, w: 1920, h: 1040 }, scale: 1, primary: true },
      { id: 1, bounds: { x: 1920, y: 0, w: 1920, h: 1080 }, work: { x: 1920, y: 0, w: 1920, h: 1040 }, scale: 1.5, primary: false },
    ],
  };
  assert.equal(findMonitorForOverlay(overlay, 1)?.scale, 1.5);
  assert.equal(findMonitorForOverlay(overlay, 2), null);
});

test('detects overlap between a physical rect and monitor bounds including edge-touching and zero-size rects', () => {
  const mon0 = { bounds: { x: 0, y: 0, w: 1920, h: 1080 }, scale: 1 };
  const mon1 = { bounds: { x: 1920, y: 0, w: 2560, h: 1440 }, scale: 1.5 };

  // Inside monitor 0
  assert.equal(isPhysicalRectOverlappingMonitor({ x: 200, y: 150, w: 600, h: 400 }, mon0), true);
  assert.equal(isPhysicalRectOverlappingMonitor({ x: 200, y: 150, w: 600, h: 400 }, mon1), false);

  // Spanning across monitor 0 and monitor 1
  const spanning = { x: 1620, y: 150, w: 600, h: 450 };
  assert.equal(isPhysicalRectOverlappingMonitor(spanning, mon0), true);
  assert.equal(isPhysicalRectOverlappingMonitor(spanning, mon1), true);

  // Touching boundary only -> not overlapping
  assert.equal(isPhysicalRectOverlappingMonitor({ x: 1920, y: 100, w: 400, h: 300 }, mon0), false);
  assert.equal(isPhysicalRectOverlappingMonitor({ x: 0, y: 1080, w: 400, h: 300 }, mon0), false);

  // Zero/negative size or missing rect
  assert.equal(isPhysicalRectOverlappingMonitor({ x: 100, y: 100, w: 0, h: 200 }, mon0), false);
  assert.equal(isPhysicalRectOverlappingMonitor({ x: 100, y: 100, w: 200, h: -10 }, mon0), false);
  assert.equal(isPhysicalRectOverlappingMonitor(null, mon0), false);
});

test('converts physical highlight rect to logical CSS rect across DPI scales and negative bounds', () => {
  const scaled = { bounds: { x: 1920, y: 0, w: 2560, h: 1440 }, scale: 1.5 };
  assert.deepEqual(physicalRectToClient({ x: 2220, y: 150, w: 900, h: 600 }, scaled), {
    x: 200,
    y: 100,
    width: 600,
    height: 400,
  });

  const leftNeg = { bounds: { x: -1920, y: 120, w: 1920, h: 1080 }, scale: 1.25 };
  assert.deepEqual(physicalRectToClient({ x: -1420, y: 370, w: 500, h: 250 }, leftNeg), {
    x: 400,
    y: 200,
    width: 400,
    height: 200,
  });

  // Spanning window on monitor 1 keeps negative x so border aligns seamlessly across seam
  assert.deepEqual(resolveMonitorHighlight({ x: 1620, y: 150, w: 600, h: 450 }, scaled), {
    x: -200,
    y: 100,
    width: 400,
    height: 300,
  });

  // Non-overlapping highlight resolves to null
  assert.equal(resolveMonitorHighlight({ x: 100, y: 100, w: 400, h: 300 }, scaled), null);
});

test('converts pointer, wheel, and keyboard events into CaptureInput contracts across DPI and IME', () => {
  const scaled = { bounds: { x: -1920, y: 120, w: 1920, h: 1080 }, scale: 1.5 };
  const rootRect = { left: 10, top: 20 };

  assert.deepEqual(
    toCapturePointerInput('move', { clientX: 410, clientY: 320 }, scaled, rootRect),
    { type: 'move', x: -1320, y: 570 },
  );
  assert.deepEqual(
    toCapturePointerInput('down', { clientX: 110, clientY: 220, button: 0 }, scaled, rootRect),
    { type: 'down', x: -1770, y: 420, button: 0 },
  );
  assert.deepEqual(
    toCapturePointerInput('up', { clientX: 110, clientY: 220, button: 2 }, scaled, rootRect),
    { type: 'up', x: -1770, y: 420, button: 2 },
  );
  assert.deepEqual(
    toCapturePointerInput('dblclick', { clientX: 110, clientY: 220, button: 0 }, scaled, rootRect),
    { type: 'dblclick', x: -1770, y: 420, button: 0 },
  );
  // Middle / auxiliary mouse buttons are ignored
  assert.equal(toCapturePointerInput('down', { clientX: 110, clientY: 220, button: 1 }, scaled, rootRect), null);
  assert.equal(toCapturePointerInput('up', { clientX: 110, clientY: 220, button: 3 }, scaled, rootRect), null);

  // Wheel: up = -1 (widen), down = 1 (narrow), zero = null
  assert.deepEqual(toCaptureWheelInput({ deltaY: -120 }), { type: 'wheel', dy: -1 });
  assert.deepEqual(toCaptureWheelInput({ deltaY: 100 }), { type: 'wheel', dy: 1 });
  assert.equal(toCaptureWheelInput({ deltaY: 0 }), null);

  // Keyboard: passes key + physical code + modifier flags (works under Korean IME too)
  assert.deepEqual(
    toCaptureKeyInput({ key: 'Process', code: 'KeyR', ctrlKey: false, shiftKey: false, altKey: false }),
    { type: 'key', key: 'Process', code: 'KeyR', ctrl: false, shift: false, alt: false, meta: false },
  );
  assert.deepEqual(
    toCaptureKeyInput({ key: 's', code: 'KeyS', ctrlKey: true, shiftKey: true, altKey: false }),
    { type: 'key', key: 's', code: 'KeyS', ctrl: true, shift: true, alt: false, meta: false },
  );

  // Default prevention covers all capture keys while leaving F12 / Ctrl+R alone
  for (const ev of [
    { key: 'Escape', code: 'Escape' },
    { key: 'Tab', code: 'Tab' },
    { key: 'Enter', code: 'Enter' },
    { key: 'ArrowUp', code: 'ArrowUp', ctrlKey: true },
    { key: 'Process', code: 'KeyW' },
    { key: 'r', code: 'KeyR' },
    { key: ',', code: 'Comma' },
    { key: '.', code: 'Period' },
    { key: '`', code: 'Backquote' },
    { key: '?', code: 'Slash', shiftKey: true },
    { key: 'a', code: 'KeyA', ctrlKey: true },
    { key: 'c', code: 'KeyC', ctrlKey: true },
    { key: 's', code: 'KeyS', ctrlKey: true },
    { key: 'Alt', code: 'AltLeft', altKey: true },
  ]) {
    assert.equal(shouldPreventCaptureKey(ev), true, `should prevent ${ev.code}`);
  }
  assert.equal(shouldPreventCaptureKey({ key: 'v', code: 'KeyV', ctrlKey: true }, { combos: { 'c-pin': 'Ctrl+V' }, platform: 'windows' }), true);
  assert.equal(shouldPreventCaptureKey({ key: 'b', code: 'KeyB', ctrlKey: true }, { combos: { 'c-pin': 'Ctrl+B' }, platform: 'windows' }), true);
  assert.equal(shouldPreventCaptureKey({ key: 'v', code: 'KeyV', ctrlKey: true }, { combos: { 'c-pin': 'Ctrl+B' }, platform: 'windows' }), false);
  assert.equal(shouldPreventCaptureKey({ key: 'F12', code: 'F12' }), false);
  assert.equal(shouldPreventCaptureKey({ key: 'r', code: 'KeyR', ctrlKey: true }), false);
});

test('resolves CaptureView phase and rect into SelectionFrame state without falling back to stale highlight', () => {
  const mon = { bounds: { x: 0, y: 0, w: 1920, h: 1080 }, scale: 2 };
  const initialHl = { x: 0, y: 0, w: 1920, h: 1080 };

  // Before first capture view: uses initial session highlight with 0ms transition (instant: true)
  const f0 = resolveCaptureFrame(null, initialHl, mon);
  assert.deepEqual(
    { x: f0.x, y: f0.y, width: f0.width, height: f0.height, state: f0.state, instant: f0.instant },
    { x: 0, y: 0, width: 960, height: 540, state: 'picking', instant: true },
  );

  // Drag phase disables transition lag (instant: true)
  const f1 = resolveCaptureFrame(
    { session: 1, phase: 'drag', rect: { x: 200, y: 100, w: 400, h: 200 }, path: [], level: -1, guides: [], magnet: true, cursorIncluded: false, help: false },
    initialHl,
    mon,
  );
  assert.deepEqual(
    { x: f1.x, y: f1.y, width: f1.width, height: f1.height, state: f1.state, instant: f1.instant },
    { x: 100, y: 50, width: 200, height: 100, state: 'picking', instant: true },
  );

  // Confirmed phase also uses 0ms instant transition (R-CAP-30) and renders corner handles (state: 'confirmed')
  const f2 = resolveCaptureFrame(
    { session: 1, phase: 'confirmed', rect: { x: 200, y: 100, w: 400, h: 200 }, path: [], level: -1, guides: [], magnet: true, cursorIncluded: false, help: false },
    initialHl,
    mon,
  );
  assert.deepEqual(
    { x: f2.x, y: f2.y, width: f2.width, height: f2.height, state: f2.state, instant: f2.instant },
    { x: 100, y: 50, width: 200, height: 100, state: 'confirmed', instant: true },
  );

  // Explicit null rect in CaptureView clears highlight instead of reverting to sessionHighlight
  assert.equal(
    resolveCaptureFrame(
      { session: 1, phase: 'hover', rect: null, path: [], level: -1, guides: [], magnet: true, cursorIncluded: false, help: false },
      initialHl,
      mon,
    ),
    null,
  );
});

test('분수 DPI(125/150/175/200%)에서 A-1 4-quad 공유 경계 이음새 오차가 0px이고 모니터 접합부에 가짜 선이 없다', () => {
  for (const scale of [1.0, 1.25, 1.5, 1.75, 2.0]) {
    const mon = { bounds: { x: 0, y: 0, w: 1920, h: 1080 }, scale };
    const viewW = mon.bounds.w / scale;
    const viewH = mon.bounds.h / scale;
    for (let dx = 0; dx < 8; dx += 1) {
      for (let dw = 1; dw <= 8; dw += 1) {
        const rect = { x: 100 + dx, y: 80 + (dx % 5), w: 300 + dw, h: 200 + (dx % 4) };
        const g = computeA1SelectionGeometry(rect, mon);
        assert.ok(g);
        // xL + width === xR, yT + height === yB (공유 경계)
        assert.ok(Math.abs(g.xL + g.width - g.xR) < 1e-9);
        assert.ok(Math.abs(g.yT + g.height - g.yB) < 1e-9);
        // 4개 스크림 사각형 + 선택 영역 = 전체 모니터 면적, 겹침 0
        const topArea = viewW * g.yT;
        const bottomArea = viewW * (viewH - g.yB);
        const leftArea = g.xL * g.height;
        const rightArea = (viewW - g.xR) * g.height;
        const holeArea = g.width * g.height;
        assert.ok(Math.abs(topArea + bottomArea + leftArea + rightArea + holeArea - viewW * viewH) < 1e-6);
        assert.deepEqual(g.edges, { top: true, right: true, bottom: true, left: true });
        assert.deepEqual(g.corners, { tl: true, tr: true, bl: true, br: true });
      }
    }
  }

  // 멀티 모니터 경계 횡단(왼쪽 125%, 오른쪽 150%): 접합부 변은 false
  const leftMon = { bounds: { x: -1920, y: 0, w: 1920, h: 1080 }, scale: 1.25 };
  const rightMon = { bounds: { x: 0, y: 0, w: 2560, h: 1440 }, scale: 1.5 };
  const spanning = { x: -400, y: 120, w: 900, h: 500 };

  const gl = computeA1SelectionGeometry(spanning, leftMon);
  const gr = computeA1SelectionGeometry(spanning, rightMon);
  assert.deepEqual(gl.edges, { top: true, right: false, bottom: true, left: true });
  assert.deepEqual(gl.corners, { tl: true, tr: false, bl: true, br: false });
  assert.deepEqual(gr.edges, { top: true, right: true, bottom: true, left: false });
  assert.deepEqual(gr.corners, { tl: false, tr: true, bl: false, br: true });
});

test('clips magnetic snap guides to monitor bounds (including monitor edges) and converts to logical CSS', () => {
  const mon1 = { bounds: { x: 1920, y: 0, w: 2560, h: 1440 }, scale: 1.5 };

  // Horizontal guide spanning across monitor 0 and monitor 1 -> clipped to monitor 1
  assert.deepEqual(
    clipGuideToMonitor({ x1: 1000, y1: 300, x2: 3420, y2: 300 }, mon1),
    { x1: 0, y1: 200, x2: 1000, y2: 200 },
  );

  // Vertical guide right on monitor 1's left boundary -> kept
  assert.deepEqual(
    clipGuideToMonitor({ x1: 1920, y1: 150, x2: 1920, y2: 750 }, mon1),
    { x1: 0, y1: 100, x2: 0, y2: 500 },
  );

  // Guide completely on monitor 0 -> filtered out
  assert.equal(clipGuideToMonitor({ x1: 500, y1: 0, x2: 500, y2: 1080 }, mon1), null);

  // Batch resolution filters and clips
  const resolved = resolveMonitorGuides(
    [
      { x1: 500, y1: 0, x2: 500, y2: 1080 },
      { x1: 2220, y1: -100, x2: 2220, y2: 600 },
    ],
    mon1,
  );
  assert.deepEqual(resolved, [{ x1: 200, y1: 0, x2: 200, y2: 400 }]);

  // Rect size badge formatting
  assert.equal(formatRectSize({ w: 718, h: 40 }), '718×40');
  assert.equal(formatRectSize({ w: 0, h: 40 }), '');
  assert.equal(formatRectSize(null), '');
});

test('F2 창 캡처 강조 변형과 OS별 둥글기 상수를 계산한다', () => {
  assert.deepEqual(WINDOW_CORNER_RADIUS, { macos: 10, windows: 8 });
  assert.equal(windowCornerRadius('macos'), 10);
  assert.equal(windowCornerRadius('windows'), 8);
  assert.equal(windowCornerRadius('macos', { width: 12, height: 40 }), 6);
  assert.equal(selectionFrameVariant('window'), 'window');
  assert.equal(selectionFrameVariant('region'), 'region');
  assert.equal(selectionFrameVariant('record'), 'region');
});

test('혼합 배율에서 확대경 가운데는 입력이 가리키는 정지 화면의 반열린 물리 화소다', () => {
  const monitor = { bounds: { x: -1920, y: 100, w: 1920, h: 1080 }, scale: 1.5 };
  const cursor = clientToPhysical(400.5, 200.5, monitor);
  assert.deepEqual(cursor, { x: -1320, y: 400 });
  assert.deepEqual(magnifierImagePixel(cursor, monitor), { x: 600, y: 300 });
  assert.equal(magnifierImagePixel({ x: 0, y: 100 }, monitor), null);
  // 뷰포트 우하단 끝(1280, 720)에서도 반열린 경계 [bx, bx+bw-1] 안에 머문다
  assert.deepEqual(clientToPhysicalPixel(1280, 720, monitor), { x: -1, y: 1179 });
  // 다중 모니터 드래그로 모니터 밖까지 나간 포인터는 연속 좌표를 보존한다
  assert.deepEqual(clientToPhysicalPixel(1400, 200, monitor), { x: 180, y: 400 });
});

test('범위 휠(맥): 트랙패드는 예전처럼 36 CSS px 한 칸씩 모으고 180ms·반전 시 버리며, 마우스 휠 천천히 한 칸은 바로 한 칸', () => {
  const acc = createWheelAccumulator({ platform: 'macos', notchPx: 36, idleResetMs: 180 });
  assert.equal(acc.push({ deltaY: -12, deltaMode: 0, timeStamp: 100 }), null);
  assert.equal(acc.push({ deltaY: -14, deltaMode: 0, timeStamp: 120 }), null);
  assert.deepEqual(acc.push({ deltaY: -15, deltaMode: 0, timeStamp: 140 }), { type: 'wheel', dy: -1 }, '41 px ≥ 36 px');
  // 방향 반전 시 기존 잔여(-5)를 버리고 새로 모은다
  assert.equal(acc.push({ deltaY: 20, deltaMode: 0, timeStamp: 160 }), null);
  assert.deepEqual(acc.push({ deltaY: 20, deltaMode: 0, timeStamp: 170 }), { type: 'wheel', dy: 1 });
  // 180ms 넘게 쉬면 모은 것을 버린다
  assert.equal(acc.push({ deltaY: -30, deltaMode: 0, timeStamp: 200 }), null);
  assert.equal(acc.push({ deltaY: -10, deltaMode: 0, timeStamp: 450 }), null);
  assert.deepEqual(acc.push({ deltaY: -26, deltaMode: 0, timeStamp: 460 }), { type: 'wheel', dy: -1 }, '10 + 26 = 36 px');
  // 빠른 트랙패드(80 px 이상)는 바로 한 칸, 사건 하나에 한 칸까지
  assert.deepEqual(acc.push({ deltaY: -80, deltaMode: 0, timeStamp: 470 }), { type: 'wheel', dy: -1 });
  // 마우스 휠을 천천히(사건 간격 > 180ms) 한 칸씩 — 예전 36 px 누적은 한 번도 반응하지 않았다
  for (const ts of [1000, 1400, 1800]) {
    assert.deepEqual(acc.push({ deltaY: -4.000244140625, deltaMode: 0, timeStamp: ts }), { type: 'wheel', dy: -1 }, `${ts}`);
  }
  assert.deepEqual(acc.push({ deltaY: 4.000244140625, deltaMode: 0, timeStamp: 2200 }), { type: 'wheel', dy: 1 }, '아래로 = 좁히기');
  // 가속돼 정수배에서 어긋난 칸도 직전 휠 칸에 이어지면 한 칸
  assert.deepEqual(acc.push({ deltaY: 40 * (13107 / 65536), deltaMode: 0, timeStamp: 2230 }), { type: 'wheel', dy: 1 });
  // 줄 단위 사건은 바로 한 칸
  assert.deepEqual(acc.push({ deltaY: -1, deltaMode: 1, timeStamp: 3000 }), { type: 'wheel', dy: -1 });
});

test('범위 휠(Windows): 마우스 휠 칸(120 단위·100 px)은 바로 한 칸, 정밀 터치패드는 예전처럼 36 px 한 칸씩 모은다', () => {
  const acc = createWheelAccumulator({ notchPx: 36, idleResetMs: 180 });
  assert.deepEqual(acc.push({ deltaY: -120, deltaMode: 0, timeStamp: 500 }), { type: 'wheel', dy: -1 });
  assert.deepEqual(acc.push({ deltaY: 100, deltaMode: 0, timeStamp: 900 }), { type: 'wheel', dy: 1 });
  assert.deepEqual(
    acc.push(/** @type {any} */ ({ deltaY: -33.3, wheelDeltaY: 120, deltaMode: 0, timeStamp: 1300 })),
    { type: 'wheel', dy: -1 },
    '스크롤 줄 수 1줄이어도 한 칸',
  );
  assert.equal(acc.push({ deltaY: -20, deltaMode: 0, timeStamp: 2000 }), null);
  assert.deepEqual(acc.push({ deltaY: -20, deltaMode: 0, timeStamp: 2010 }), { type: 'wheel', dy: -1 }, '20 + 20 ≥ 36 px');
  assert.deepEqual(acc.push({ deltaY: -32, deltaMode: 0, timeStamp: 2020 }), { type: 'wheel', dy: -1 }, '남은 4 + 32 = 36 px');
  // 플랫폼은 읽을 때마다 물을 수 있다(화면이 상태를 받은 뒤 정해짐)
  let platform = /** @type {'windows' | 'macos'} */ ('windows');
  const late = createWheelAccumulator({ platform: () => platform, notchPx: 36, idleResetMs: 180 });
  assert.equal(late.push({ deltaY: -4.000244140625, deltaMode: 0, timeStamp: 100 }), null, 'Windows로 읽으면 작은 터치패드 값');
  platform = 'macos';
  assert.deepEqual(late.push({ deltaY: -4.000244140625, deltaMode: 0, timeStamp: 500 }), { type: 'wheel', dy: -1 });
});

test('손잡이 커서는 확정 범위에서 주석 도구와 스포이트가 모두 꺼졌을 때만 남는다', () => {
  assert.equal(overlayGripCursor('confirmed', null, false, 'ew-resize'), 'ew-resize');
  assert.equal(overlayGripCursor('confirmed', 'pen', false, 'ew-resize'), undefined);
  assert.equal(overlayGripCursor('confirmed', null, true, 'ew-resize'), undefined);
  assert.equal(overlayGripCursor('picking', null, false, 'ew-resize'), undefined);
  assert.equal(overlayGripCursor('confirmed', null, false, ''), undefined);
});

const CAPTURE_OVERLAY_SVELTE = readFileSync(
  resolve(dirname(fileURLToPath(import.meta.url)), '../screens/CaptureOverlay.svelte'),
  'utf8',
);
const TOKENS_CSS = readFileSync(
  resolve(dirname(fileURLToPath(import.meta.url)), '../tokens.css'),
  'utf8',
);

test('결함 A: 범위 고르기 중에는 중복 하단 안내 알약을 띄우지 않고 확정 뒤에만 섬·툴바를 피해 배치한다', () => {
  // 고르기(hover/drag) 단계는 섬 자체가 안내이므로 아래쪽 알약이 뜨면 안 됨(모니터 전체 강조로 섬이 아래로 내려와도 겹침 0)
  assert.equal(resolveCaptureStageHint({ phase: 'hover', islandAtBottom: false }), null);
  assert.equal(resolveCaptureStageHint({ phase: 'hover', islandAtBottom: true }), null);
  assert.equal(resolveCaptureStageHint({ phase: 'drag', islandAtBottom: true }), null);

  // 확정·주석·스포이트 단계에서는 안내 알약을 표시하되 섬·툴바와 겹치지 않게 배치한다
  assert.deepEqual(resolveCaptureStageHint({ phase: 'confirmed' }), {
    key: 'capture.hint.confirmed',
    placement: 'bottom',
    topPx: null,
  });
  assert.deepEqual(resolveCaptureStageHint({ phase: 'confirmed', islandAtBottom: true, workTopPx: 31 }), {
    key: 'capture.hint.confirmed',
    placement: 'top',
    topPx: 47,
  });
  assert.equal(
    resolveCaptureStageHint({ phase: 'confirmed', islandAtBottom: false, toolbarAtBottom: true }),
    null,
  );
  assert.deepEqual(resolveCaptureStageHint({ phase: 'confirmed', annotTool: 'pen', islandAtBottom: true }), {
    key: 'capture.hint.annotating',
    placement: 'top',
    topPx: 16,
  });
  assert.deepEqual(resolveCaptureStageHint({ phase: 'confirmed', eyedropperActive: true }), {
    key: 'capture.hint.eyedropper',
    placement: 'bottom',
    topPx: null,
  });

  // CaptureOverlay.svelte가 고르기 안내('capture.hint.picking')를 직접 띄우지 않고 모델을 쓰는지 검증
  assert.match(CAPTURE_OVERLAY_SVELTE, /resolveCaptureStageHint/);
  assert.doesNotMatch(CAPTURE_OVERLAY_SVELTE, /capture\.hint\.picking/);

  // CAP-26: 확정 영역 핸들 드래그(phase === 'drag') 중에도 리사이즈 커서가 유지된다
  assert.equal(overlayGripCursor('picking', null, false, 'nwse-resize', true), 'nwse-resize');
  assert.equal(overlayGripCursor('picking', null, false, 'nwse-resize', false), undefined);
  assert.equal(overlayGripCursor('confirmed', 'pen', false, 'nwse-resize', true), undefined);
});

test('고정 영역 미리보기 사각형이 모니터 경계와 음수 좌표에서 Rust 계산과 일치한다', () => {
  const mon1 = { x: 0, y: 0, w: 1920, h: 1080 };
  assert.deepEqual(computeFixedCaptureRect({ x: 960, y: 540 }, [640, 480], mon1), {
    x: 640,
    y: 300,
    w: 640,
    h: 480,
  });
  // 왼쪽 위 모서리 경계 클램프
  assert.deepEqual(computeFixedCaptureRect({ x: 10, y: 10 }, [640, 480], mon1), {
    x: 0,
    y: 0,
    w: 640,
    h: 480,
  });
  // 오른쪽 아래 모서리 경계 클램프
  assert.deepEqual(computeFixedCaptureRect({ x: 1919, y: 1079 }, [640, 480], mon1), {
    x: 1280,
    y: 600,
    w: 640,
    h: 480,
  });
  // 보조 모니터 음수 좌표 + 고정 크기가 모니터보다 클 때
  const monNeg = { x: -1280, y: -200, w: 1280, h: 720 };
  assert.deepEqual(computeFixedCaptureRect({ x: -600, y: 100 }, [2000, 1000], monNeg), {
    x: -1280,
    y: -200,
    w: 1280,
    h: 720,
  });
});

test('사용자 지정 선택 키 판정은 c-cancel·c-copy 재지정과 IME 물리 코드를 처리한다', () => {
  // 기본 Esc·Enter 및 IME Process 상태
  assert.equal(resolveCustomSelectionKey({ key: 'Escape', code: 'Escape' }, { sessionKind: 'fixed' }), 'cancel');
  assert.equal(resolveCustomSelectionKey({ key: 'Process', code: 'Escape' }, { sessionKind: 'freehand' }), 'cancel');
  assert.equal(resolveCustomSelectionKey({ key: 'Enter', code: 'Enter' }, { sessionKind: 'fixed' }), 'submit');
  assert.equal(resolveCustomSelectionKey({ key: 'Process', code: 'NumpadEnter' }, { sessionKind: 'fixed' }), 'submit');
  assert.equal(resolveCustomSelectionKey({ key: 'Enter', code: 'Enter' }, { sessionKind: 'freehand' }), null);

  // 수식키가 붙은 Enter는 기본 설정에서 오인식하지 않는다
  assert.equal(
    resolveCustomSelectionKey({ key: 'Enter', code: 'Enter', ctrlKey: true }, { sessionKind: 'fixed' }),
    null,
  );

  // 사용자 재지정 조합(c-cancel, c-copy) 반영
  const combos = { 'c-cancel': 'q', 'c-copy': 'ctrl+enter' };
  assert.equal(
    resolveCustomSelectionKey({ key: 'q', code: 'KeyQ' }, { sessionKind: 'scroll', combos, platform: 'windows' }),
    'cancel',
  );
  assert.equal(
    resolveCustomSelectionKey(
      { key: 'Enter', code: 'Enter', ctrlKey: true },
      { sessionKind: 'fixed', combos, platform: 'windows' },
    ),
    'submit',
  );
});

test('사용자 지정 선택 크기 배지가 뷰포트 네 모서리에서 잘리지 않는다', () => {
  const vp = { w: 1280, h: 800 };
  const normal = computeCustomBadgePosition({ x: 200, y: 200, w: 300, h: 200 }, vp, '640 × 480');
  assert.deepEqual(normal, { x: 200, y: 406 });

  // 아래쪽 여유 없으면 위로 이동
  const nearBottom = computeCustomBadgePosition({ x: 200, y: 500, w: 300, h: 280 }, vp, '640 × 480');
  assert.deepEqual(nearBottom, { x: 200, y: 470 });

  // 오른쪽 끝·전체 높이에서도 뷰포트 안쪽에 고정
  const full = computeCustomBadgePosition({ x: 1240, y: 0, w: 100, h: 800 }, vp, '1920 × 1080');
  assert.ok(full.x <= vp.w - 8 && full.x >= 8);
  assert.ok(full.y <= vp.h - 24 - 8 && full.y >= 8);
});

test('비활성 영역 커서 소실 방지: 고대비 RGBA SVG 커서 토큰(--ink-cursor-crosshair)이 유효하게 적용된다', () => {
  const tokenMatch = TOKENS_CSS.match(/--ink-cursor-crosshair:\s*url\("([^"]+)"\)\s*12\s+12,\s*crosshair;/);
  assert.ok(tokenMatch, 'tokens.css에 --ink-cursor-crosshair 12 12, crosshair 정의가 있어야 한다');
  assert.ok(tokenMatch[1].startsWith('data:image/svg+xml,'));
  assert.equal(tokenMatch[1].includes('#'), false, 'data URI 내부 #은 %23으로 이스케이프되어야 한다');
  assert.match(CAPTURE_OVERLAY_SVELTE, /--ink-cursor-crosshair/);
});
