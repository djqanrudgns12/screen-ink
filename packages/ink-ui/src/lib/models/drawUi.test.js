import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import {
  BOARD_PEN_SWATCHES,
  DRAW_IDLE_DIM_MS,
  DRAW_IDLE_OPACITY,
  DRAW_ISLAND_MAX_WIDTH_PX,
  DRAW_PALETTE_EXPAND_MS,
  DRAW_PEN_SWATCHES,
  ISLAND_AVOID_MARGIN_PX,
  buildAllBoardPreviewSamples,
  buildBoardPreviewSamples,
  chooseMinimapLabelCorner,
  computeCursorRing,
  drawMinimapState,
  estimateDrawIslandHeight,
  estimateTopIslandRect,
  formatBoardIslandMeta,
  formatBoardIslandText,
  getDrawPaletteSwatches,
  hasNativeDrawCover,
  isDrawCanvasReady,
  isDrawIslandVariant,
  isPointerLeavingViewport,
  normalizeMinimapViewport,
  recordDrawModeUse,
  resolveDrawIdleDim,
  resolveDrawIslandAvoid,
  ringCursor,
  sessionCursorToCss,
  shouldAvoidIsland,
  shouldClearAvoidOnOverlayLeave,
  shouldClearLocalAvoidOnIslandEvent,
  shouldEmitDrawFirstPaint,
  shouldExpandDrawPalette,
} from './drawUi.js';

test('판서 6색(R·Y·G·O·B·L)과 칠판 8색(W·K 포함) 팔레트 및 0.8초 펼침 조건', () => {
  assert.equal(DRAW_PALETTE_EXPAND_MS, 800);
  assert.deepEqual(
    getDrawPaletteSwatches(false).map((s) => s.code),
    ['R', 'Y', 'G', 'O', 'B', 'L'],
  );
  assert.deepEqual(
    getDrawPaletteSwatches(true).map((s) => s.code),
    ['R', 'Y', 'G', 'O', 'B', 'L', 'W', 'K'],
  );
  assert.equal(DRAW_PEN_SWATCHES.find((s) => s.code === 'B')?.lightFg, true);
  assert.equal(DRAW_PEN_SWATCHES.find((s) => s.code === 'R')?.lightFg, false);
  assert.equal(BOARD_PEN_SWATCHES.find((s) => s.code === 'K')?.needsBorder, true);

  assert.equal(isDrawIslandVariant('draw'), true);
  assert.equal(isDrawIslandVariant('board'), true);
  assert.equal(isDrawIslandVariant('result'), false);

  // 색이 실제로 바뀔 때만 펼침 — 처음 진입·같은 색·캡처 섬은 펼치지 않음
  assert.equal(shouldExpandDrawPalette('R', 'B', 'draw'), true);
  assert.equal(shouldExpandDrawPalette('W', 'K', 'board'), true);
  assert.equal(shouldExpandDrawPalette(null, 'R', 'draw'), false);
  assert.equal(shouldExpandDrawPalette('R', 'R', 'draw'), false);
  assert.equal(shouldExpandDrawPalette('R', 'B', 'result'), false);
  assert.equal(shouldExpandDrawPalette('R', 'PINK', 'draw'), false);
});

test('4초 무동작 40% 물러남은 마우스 올림·단추 활성 시 풀리고 명시값을 우선한다', () => {
  assert.equal(DRAW_IDLE_DIM_MS, 4000);
  assert.equal(DRAW_IDLE_OPACITY, 0.4);

  assert.equal(resolveDrawIdleDim({ autoIdleDim: true }), true);
  assert.equal(resolveDrawIdleDim({ autoIdleDim: false }), false);
  assert.equal(resolveDrawIdleDim({ explicitIdleDim: true, autoIdleDim: false }), true);
  assert.equal(resolveDrawIdleDim({ explicitIdleDim: false, autoIdleDim: true }), false);
  assert.equal(resolveDrawIdleDim({ explicitIdleDim: true, hovering: true }), false);
  assert.equal(resolveDrawIdleDim({ explicitIdleDim: true, hasAction: true }), false);
});

test('커서가 섬 bbox+24px 안에 오면 비켜 가고 바깥이면 그대로 둔다', () => {
  assert.equal(ISLAND_AVOID_MARGIN_PX, 24);
  const box = { left: 460, top: 14, right: 780, bottom: 54 };

  // 안쪽 및 정확히 24px 경계
  assert.equal(shouldAvoidIsland({ x: 600, y: 30 }, box), true);
  assert.equal(shouldAvoidIsland({ x: 436, y: 14 }, box), true);
  assert.equal(shouldAvoidIsland({ x: 804, y: 78 }, box), true);
  // 25px 바깥은 회피하지 않음
  assert.equal(shouldAvoidIsland({ x: 435, y: 30 }, box), false);
  assert.equal(shouldAvoidIsland({ x: 600, y: 79 }, box), false);
  // { x, y, w, h } 형식과 잘못된 입력
  assert.equal(shouldAvoidIsland({ x: 100, y: 20 }, { x: 110, y: 10, w: 200, h: 40 }), true);
  assert.equal(shouldAvoidIsland(null, box), false);
  assert.equal(shouldAvoidIsland({ x: 500, y: 20 }, { left: 0, top: 0, right: 0, bottom: 0 }), false);

  const est = estimateTopIslandRect(1280);
  assert.deepEqual(est, { left: 380, top: 14, right: 900, bottom: 54 });
  assert.equal(estimateTopIslandRect(0), null);
});

test('칠판 섬 문구는 "칠판 · 도트 화이트 · 1 / 1" 등 10종 템플릿 짧은 이름을 중복 구분점 없이 만든다', () => {
  assert.deepEqual(formatBoardIslandText({ background: 'white', pageIndex: 0, pageCount: 1 }), {
    text: '칠판 · 도트 화이트',
    value: '1 / 1',
    combined: '칠판 · 도트 화이트 · 1 / 1',
  });
  assert.deepEqual(formatBoardIslandText({ background: 'black', pageIndex: 1, pageCount: 3 }), {
    text: '칠판 · 블랙 슬레이트',
    value: '2 / 3',
    combined: '칠판 · 블랙 슬레이트 · 2 / 3',
  });
  assert.deepEqual(formatBoardIslandText({ background: 'green-chalk', pageIndex: 0, pageCount: 2 }), {
    text: '칠판 · 초록 칠판',
    value: '1 / 2',
    combined: '칠판 · 초록 칠판 · 1 / 2',
  });
  assert.equal(formatBoardIslandMeta({ text: '칠판 · 도트 화이트', value: '1 / 1' }).combined, '칠판 · 도트 화이트 · 1 / 1');
  assert.equal(formatBoardIslandMeta({ text: '칠판', detail: '도트 화이트', value: '1 / 3' }).combined, '칠판 · 도트 화이트 · 1 / 3');
  assert.deepEqual(formatBoardIslandText({ background: 'white', pageIndex: 0, pageCount: 1, lang: 'en' }), {
    text: 'Board · Dot White',
    value: '1 / 1',
    combined: 'Board · Dot White · 1 / 1',
  });
});

test('펜 색 고리 커서는 도구·색·화면 굵기·검은 칠판 치환을 반영한다', () => {
  const pen4 = computeCursorRing({ tool: 'pen', color: 'R', widthPx: 4, background: 'frame' });
  assert.deepEqual(pen4, {
    kind: 'pen',
    diameter: 18,
    dot: 4,
    color: '#E5484D',
    dotOpacity: 1,
    dashed: false,
  });

  const pen20 = computeCursorRing({ tool: 'pen', color: 'K', widthPx: 20, background: 'black' });
  assert.equal(pen20?.color, '#FFFFFF', '검은 칠판에서 검정 펜은 흰색 고리로 치환');
  assert.equal(pen20?.dot, 20);
  assert.equal(pen20?.diameter, 32);

  const marker = computeCursorRing({ tool: 'marker', color: 'Y', widthPx: 12, background: 'white' });
  assert.equal(marker?.kind, 'marker');
  assert.equal(marker?.dotOpacity, 0.38);
  assert.equal(marker?.diameter, 24);

  const eraserWhite = computeCursorRing({ tool: 'eraser', background: 'white', eraserCss: 28 });
  assert.equal(eraserWhite?.dashed, false);
  assert.equal(eraserWhite?.dot, 0);
  assert.equal(eraserWhite?.color, '#1A1A1A');
  assert.equal(eraserWhite?.diameter, 28);

  const eraserBlack = computeCursorRing({ tool: 'eraser', background: 'black', eraserCss: 10 });
  assert.equal(eraserBlack?.color, '#FFFFFF');
  assert.equal(eraserBlack?.diameter, 16);

  const eraserPaper = computeCursorRing({ tool: 'eraser', background: 'paper-dot', eraserCss: 20 });
  assert.equal(eraserPaper?.color, '#1A1A1A');
  const eraserBlue = computeCursorRing({ tool: 'eraser', background: 'blue-dot', eraserCss: 20 });
  assert.equal(eraserBlue?.color, '#FFFFFF');

  assert.equal(computeCursorRing({ tool: 'text' }), null);
  assert.equal(computeCursorRing({ tool: 'select' }), null);
  assert.equal(computeCursorRing({ tool: 'pan' }), null);
});

test('ringCursor는 ≤128px 하드웨어 SVG 커서를 LRU 캐시로 반환하고 >128px만 DOM 링으로 폴백한다', () => {
  assert.equal(ringCursor(null), null);
  assert.equal(ringCursor(undefined), null);

  const pen = computeCursorRing({ tool: 'pen', color: 'R', widthPx: 4, background: 'frame' });
  const c1 = ringCursor(pen);
  const c2 = ringCursor({ ...pen });
  assert.ok(c1);
  assert.equal(c1, c2, '동일 규격은 LRU 캐시에서 동일 객체 참조 반환');
  assert.equal(c1.dom, false);
  assert.notEqual(c1.css, 'none');
  assert.match(c1.css, /^url\("data:image\/svg\+xml,/);
  // box = ceil(18 + 8) = 26 -> hotspot 13 13
  assert.ok(c1.css.includes(') 13 13, '), c1.css);

  // 128px 초과 초대형 지우개는 16x16 중앙 십자 하드웨어 커서 + dom: true 폴백(cursor: none 금지)
  const big = ringCursor({ kind: 'eraser', diameter: 140, dot: 0, color: '#FFFFFF', dotOpacity: 0 });
  assert.ok(big);
  assert.equal(big.dom, true);
  assert.match(big.css, /^url\("data:image\/svg\+xml,/);
  assert.ok(big.css.includes(') 8 8, '), big.css);

  // LRU 상한(32) 초과 시에도 오류 없이 퇴출·재생성된다
  const first = ringCursor({ kind: 'pen', diameter: 21, dot: 4, color: '#112233', dotOpacity: 1 });
  for (let i = 0; i < 40; i++) {
    ringCursor({ kind: 'pen', diameter: 30 + i, dot: 4, color: '#112233', dotOpacity: 1 });
  }
  const rebuilt = ringCursor({ kind: 'pen', diameter: 21, dot: 4, color: '#112233', dotOpacity: 1 });
  assert.notEqual(first, rebuilt);
  assert.equal(rebuilt?.css, first?.css);
});

test('진입 커서(물리 px)를 모니터 로컬 CSS 좌표로 변환한다', () => {
  const css = sessionCursorToCss({
    cursor: { x: 2220, y: 300 },
    monitor: { bounds: { x: 1920, y: 0, w: 2880, h: 1800 }, scale: 1.5 },
  });
  assert.deepEqual(css, { x: 200, y: 200 });
  assert.equal(
    sessionCursorToCss({
      cursor: { x: 100, y: 100 },
      monitor: { bounds: { x: 1920, y: 0, w: 1920, h: 1080 }, scale: 1 },
    }),
    null,
  );
});

test('판서 MiniMap은 확대(view.s > 1)일 때만 보이고 영역 비율을 0..1로 정규화한다', () => {
  const doc = { w: 1920, h: 1080 };
  const vp = { w: 1920, h: 1080 };

  const at1x = drawMinimapState({ s: 1, tx: 0, ty: 0 }, vp, doc);
  assert.equal(at1x.visible, false);

  const at2xCenter = drawMinimapState({ s: 2, tx: -960, ty: -540 }, vp, doc);
  assert.equal(at2xCenter.visible, true);
  assert.deepEqual(at2xCenter.viewport, { x: 0.25, y: 0.25, w: 0.5, h: 0.5 });

  const at4xCorner = drawMinimapState({ s: 4, tx: -5760, ty: -3240 }, vp, doc);
  assert.equal(at4xCorner.visible, true);
  assert.deepEqual(at4xCorner.viewport, { x: 0.75, y: 0.75, w: 0.25, h: 0.25 });

  // 넘치는 좌표도 1 안에 가둠
  assert.deepEqual(normalizeMinimapViewport({ x: 0.9, y: 0.8, w: 0.4, h: 0.5 }), {
    x: 0.6,
    y: 0.5,
    w: 0.4,
    h: 0.5,
  });
});

test('칠판 미리 보기는 흰/검은 칠판과 지금 펜 색·굵기·고대비 보정·검은 칠판 검정 치환을 계산한다', () => {
  const samples = buildBoardPreviewSamples({ penColor: 'O', penWidth: 4 });
  assert.equal(samples.length, 2);
  assert.deepEqual(
    samples.map((s) => [s.id, s.key, s.label, s.bg, s.strokeColor]),
    [
      ['white', 'W', '흰 칠판', '#ECF1F2', '#C2410C'],
      ['black', 'K', '검은 칠판', '#232322', '#F97316'],
    ],
  );
  assert.ok(samples[0].strokeWidth >= 1.5 && samples[0].strokeWidth <= 6.5);

  const thick = buildBoardPreviewSamples({ penColor: 'K', penWidth: 30 });
  assert.equal(thick[0].strokeColor, '#1A1A1A');
  assert.equal(thick[1].strokeColor, '#FFFFFF');
  assert.equal(thick[1].substituted, true);
  assert.ok(thick[0].strokeWidth > samples[0].strokeWidth);

  const all10 = buildAllBoardPreviewSamples({ penColor: 'K', penWidth: 6 });
  assert.equal(all10.length, 10);
  assert.equal(all10.filter((s) => s.tone === 'light').length, 5);
  assert.equal(all10.filter((s) => s.tone === 'dark').length, 5);
  assert.equal(all10.find((s) => s.id === 'green-chalk')?.strokeColor, '#FFFFFF');
});

const THIS_DIR = dirname(fileURLToPath(import.meta.url));
const ISLAND_HOST_SVELTE = readFileSync(resolve(THIS_DIR, '../screens/IslandHost.svelte'), 'utf8');
const DRAW_OVERLAY_SVELTE = readFileSync(resolve(THIS_DIR, '../screens/DrawOverlay.svelte'), 'utf8');
const MINIMAP_SVELTE = readFileSync(resolve(THIS_DIR, '../components/MiniMap.svelte'), 'utf8');

test('결함 3: 판서 섬이 커서를 피해 물러난 뒤 커서가 떠나면 원래 자리·불투명도로 돌아온다', () => {
  // IslandHost는 window에 pointerleave(버블링 안 됨) 대신 pointerout / documentElement pointerleave를 써야 함
  assert.equal(
    /svelte:window[^>]*onpointerleave=/.test(ISLAND_HOST_SVELTE),
    false,
    'svelte:window의 onpointerleave는 창 이탈 시 발화하지 않으므로 쓰면 안 됨',
  );
  assert.match(ISLAND_HOST_SVELTE, /onpointerout=/);
  assert.match(ISLAND_HOST_SVELTE, /shouldClearLocalAvoidOnIslandEvent/);
  assert.match(DRAW_OVERLAY_SVELTE, /shouldClearAvoidOnOverlayLeave/);

  assert.equal(typeof resolveDrawIslandAvoid, 'function');
  assert.equal(resolveDrawIslandAvoid({ explicitAvoid: true, localAvoid: false }), true);
  assert.equal(resolveDrawIslandAvoid({ explicitAvoid: false, localAvoid: true }), true);
  assert.equal(resolveDrawIslandAvoid({ explicitAvoid: false, localAvoid: false }), false);
  assert.equal(resolveDrawIslandAvoid({ explicitAvoid: true, localAvoid: true, hasAction: true }), false);
  assert.equal(resolveDrawIslandAvoid({ explicitAvoid: false, localAvoid: true, paletteExpanded: true }), false);

  assert.equal(shouldClearLocalAvoidOnIslandEvent({ kind: 'mode', avoid: false }), true);
  assert.equal(shouldClearLocalAvoidOnIslandEvent({ kind: 'mode', avoid: true }), false);
  assert.equal(shouldClearLocalAvoidOnIslandEvent({ kind: 'mode' }), false);
  assert.equal(shouldClearLocalAvoidOnIslandEvent({ kind: 'result', avoid: false }), false);

  assert.equal(isPointerLeavingViewport({ relatedTarget: null }), true);
  assert.equal(isPointerLeavingViewport({ relatedTarget: {} }), false);
  assert.equal(isPointerLeavingViewport(null), false);

  // DrawOverlay를 떠날 때 상단 섬 영역 안이면(섬 창 진입 레이스) 유지, 그 밖이면 즉시 해제
  assert.equal(shouldClearAvoidOnOverlayLeave({ x: 640, y: 20 }, 1280), false);
  assert.equal(shouldClearAvoidOnOverlayLeave({ x: 640, y: 200 }, 1280), true);
  assert.equal(shouldClearAvoidOnOverlayLeave({ x: 10, y: 20 }, 1280), true);
});

test('결함 D: 판서 섬 비켜 감 판정은 맥 메뉴 막대(work.y)와 2줄 섬 높이(66px)를 반영한다', () => {
  // 맥 주 화면 4K 200%: bounds (0,0,3840,2160), work (0,62,3840,2098) → 메뉴 막대 31pt
  const macMonitor = {
    bounds: { x: 0, y: 0, w: 3840, h: 2160 },
    work: { x: 0, y: 62, w: 3840, h: 2098 },
    scale: 2.0,
  };
  assert.equal(estimateDrawIslandHeight({ modeUseCount: 1, helpOpen: false }), 66);
  assert.equal(estimateDrawIslandHeight({ modeUseCount: 3, helpOpen: false }), 66);
  assert.equal(estimateDrawIslandHeight({ modeUseCount: 4, helpOpen: false }), 40);
  assert.equal(estimateDrawIslandHeight({ modeUseCount: 4, helpOpen: true }), 66);

  const seen = new Map();
  assert.equal(recordDrawModeUse(seen, 'draw', 1), 1);
  assert.equal(recordDrawModeUse(seen, 'draw', 1), 1);
  assert.equal(recordDrawModeUse(seen, 'draw', 2), 2);
  assert.equal(recordDrawModeUse(seen, 'draw', 3), 3);
  assert.equal(recordDrawModeUse(seen, 'draw', 4), 4);
  assert.equal(recordDrawModeUse(seen, 'board', 5), 1);

  const twoLineRect = estimateTopIslandRect(1920, {
    monitor: macMonitor,
    height: estimateDrawIslandHeight({ modeUseCount: 1 }),
  });
  // 본체 최대 폭 SSOT = 520px, top = 31 + 14 = 45pt, height = 66pt → bottom = 111pt. +24pt margin = 21..135pt
  assert.equal(DRAW_ISLAND_MAX_WIDTH_PX, 520);
  assert.deepEqual(twoLineRect, { left: 700, top: 45, right: 1220, bottom: 111 });
  assert.equal(shouldAvoidIsland({ x: 960, y: 21 }, twoLineRect, ISLAND_AVOID_MARGIN_PX), true);
  assert.equal(shouldAvoidIsland({ x: 960, y: 95 }, twoLineRect, ISLAND_AVOID_MARGIN_PX), true);
  assert.equal(shouldAvoidIsland({ x: 960, y: 120 }, twoLineRect, ISLAND_AVOID_MARGIN_PX), true);
  assert.equal(shouldAvoidIsland({ x: 960, y: 135 }, twoLineRect, ISLAND_AVOID_MARGIN_PX), true);
  assert.equal(shouldAvoidIsland({ x: 960, y: 136 }, twoLineRect, ISLAND_AVOID_MARGIN_PX), false);

  // 4번째 진입(1줄 40pt): top = 45, bottom = 85 → +24pt = 21..109pt
  const oneLineRect = estimateTopIslandRect(1920, {
    monitor: macMonitor,
    height: estimateDrawIslandHeight({ modeUseCount: 4 }),
  });
  assert.deepEqual(oneLineRect, { left: 700, top: 45, right: 1220, bottom: 85 });
  assert.equal(shouldAvoidIsland({ x: 960, y: 109 }, oneLineRect, ISLAND_AVOID_MARGIN_PX), true);
  assert.equal(shouldAvoidIsland({ x: 960, y: 110 }, oneLineRect, ISLAND_AVOID_MARGIN_PX), false);

  // 왼쪽 Dock이 있는 맥 화면은 work 영역 가로 가운데에 맞춰 판정
  const macLeftDock = {
    bounds: { x: 0, y: 0, w: 3840, h: 2160 },
    work: { x: 120, y: 62, w: 3720, h: 2098 },
    scale: 2.0,
  };
  assert.deepEqual(estimateTopIslandRect(1920, { monitor: macLeftDock, height: 66 }), {
    left: 60 + (1860 - 520) / 2,
    top: 45,
    right: 60 + (1860 + 520) / 2,
    bottom: 111,
  });

  // 오버레이 이탈 시에도 맥 섬 영역(y=95)은 회피를 유지하고 바깥(y=200)은 해제
  assert.equal(
    shouldClearAvoidOnOverlayLeave({ x: 960, y: 95 }, 1920, { monitor: macMonitor, height: 66 }),
    false,
  );
  assert.equal(
    shouldClearAvoidOnOverlayLeave({ x: 960, y: 200 }, 1920, { monitor: macMonitor, height: 66 }),
    true,
  );

  // DrawOverlay.svelte가 session.monitor와 estimateDrawIslandHeight를 넘기는지 확인
  assert.match(DRAW_OVERLAY_SVELTE, /estimateDrawIslandHeight/);
  assert.match(DRAW_OVERLAY_SVELTE, /session\.monitor/);
});

test('결함 F: 위치 지도 라벨이 뷰포트 사각 테두리와 닿지 않고 겹치면 빈 귀퉁이로 옮긴다', () => {
  // ×2.0 중앙(md 112×70): 뷰포트 top 17.5..52.5 (+외곽선 1.5 = 54.0). bottom-left 라벨 top = 70-4-9 = 57.0 → 3px 간격 확보
  assert.equal(chooseMinimapLabelCorner({ x: 0.25, y: 0.25, w: 0.5, h: 0.5 }, { size: 'md' }), 'bottom-left');
  // sm(96×60) ×2.5 중앙에서도 뷰포트 바깥 아래 끝(42+1.5=43.5)과 라벨(60-4-9=47) 사이 겹침 없음
  assert.equal(chooseMinimapLabelCorner({ x: 0.3, y: 0.3, w: 0.4, h: 0.4 }, { size: 'sm' }), 'bottom-left');
  // 커서가 왼쪽 아래로 이동해 뷰포트가 bottom-left를 덮으면 top-left로 이동
  assert.equal(chooseMinimapLabelCorner({ x: 0, y: 0.5, w: 0.5, h: 0.5 }, { size: 'md' }), 'top-left');
  assert.equal(chooseMinimapLabelCorner({ x: 0.02, y: 0.75, w: 0.25, h: 0.25 }, { size: 'md' }), 'top-left');
  // 왼쪽 전체를 덮으면 오른쪽 아래로(줌 텍스트가 오른쪽 아래에 있으면 오른쪽 위로)
  assert.equal(chooseMinimapLabelCorner({ x: 0, y: 0, w: 0.5, h: 1 }, { size: 'md' }), 'bottom-right');
  assert.equal(
    chooseMinimapLabelCorner({ x: 0, y: 0, w: 0.5, h: 1 }, { size: 'md', hasZoomText: true }),
    'top-right',
  );

  assert.match(MINIMAP_SVELTE, /chooseMinimapLabelCorner/);
  assert.match(MINIMAP_SVELTE, /data-corner=/);
  assert.match(MINIMAP_SVELTE, /line-height:\s*1;/);
});

test('W47-A: Alt+Shift+1 복원 완료 전에는 캔버스 준비·첫 페인트 보고를 대기한다', () => {
  // 보통 Alt+1: 배경 이미지가 오면 바로 준비
  assert.equal(isDrawCanvasReady({ frameUrl: 'ink://frame', hasBgImage: false, restorePending: false }), false);
  assert.equal(isDrawCanvasReady({ frameUrl: 'ink://frame', hasBgImage: true, restorePending: false }), true);
  assert.equal(isDrawCanvasReady({ frameUrl: 'ink://frame', bgFailed: true, restorePending: false }), true);
  assert.equal(isDrawCanvasReady({ frameUrl: '', restorePending: false }), true);

  // Alt+Shift+1 복원 중: 배경 이미지가 와도·칠판이어도 restorePending 해제 전엔 대기
  assert.equal(isDrawCanvasReady({ frameUrl: 'ink://frame', hasBgImage: true, restorePending: true }), false);
  assert.equal(isDrawCanvasReady({ frameUrl: '', restorePending: true }), false);
  assert.equal(isDrawCanvasReady({ frameUrl: 'ink://frame', bgFailed: true, restorePending: true }), false);

  // onFirstPaint 판정
  assert.equal(shouldEmitDrawFirstPaint({ firstPainted: false, readyToPaint: false, background: 'frame', hasImage: true }), false);
  assert.equal(shouldEmitDrawFirstPaint({ firstPainted: false, readyToPaint: false, background: 'white', hasImage: false }), false);
  assert.equal(shouldEmitDrawFirstPaint({ firstPainted: false, readyToPaint: true, background: 'frame', hasImage: false }), false);
  assert.equal(shouldEmitDrawFirstPaint({ firstPainted: false, readyToPaint: true, background: 'frame', hasImage: false, bgFailed: true }), true);
  assert.equal(shouldEmitDrawFirstPaint({ firstPainted: false, readyToPaint: true, background: 'frame', hasImage: true }), true);
  assert.equal(shouldEmitDrawFirstPaint({ firstPainted: false, readyToPaint: true, background: 'white', hasImage: false }), true);
  assert.equal(shouldEmitDrawFirstPaint({ firstPainted: true, readyToPaint: true, background: 'white', hasImage: false }), false);
});

test('자동 잉크 색 꺼짐 시 computeCursorRing은 minimalSafeOnly로 최소 대비 안전만 적용한다', () => {
  const autoYellow = computeCursorRing({
    tool: 'pen',
    color: 'Y',
    widthPx: 4,
    background: 'white',
    minimalSafeOnly: false,
  });
  const manualYellow = computeCursorRing({
    tool: 'pen',
    color: 'Y',
    widthPx: 4,
    background: 'white',
    minimalSafeOnly: true,
  });
  const manualWhite = computeCursorRing({
    tool: 'pen',
    color: 'W',
    widthPx: 4,
    background: 'white',
    minimalSafeOnly: true,
  });

  // 자동잉크 켜짐에서는 노랑이 어두운 색으로 대비 보정되지만, 꺼짐(minimalSafeOnly)에서는 원색 노랑을 유지하고 동일색(W on white)만 보호한다
  assert.ok(autoYellow?.color && manualYellow?.color);
  assert.notEqual(autoYellow.color, manualYellow.color);
  assert.equal(manualWhite?.color, '#1A1A1A');
});

test('CORE-02 · NEW-15: DrawOverlay RevealGate는 rAF 후 drawReady를 보내고 워치독 폴백을 갖는다', () => {
  assert.match(DRAW_OVERLAY_SVELTE, /requestAnimationFrame/);
  assert.match(DRAW_OVERLAY_SVELTE, /readyWatchdog/);
  assert.match(DRAW_OVERLAY_SVELTE, /closeFrameSafely\(closingImg\)/);
  const drawCanvasSrc = readFileSync(resolve(THIS_DIR, '../components/DrawCanvas.svelte'), 'utf8');
  assert.match(drawCanvasSrc, /\.ink-draw\[data-board='true'\]/);
  assert.equal(drawCanvasSrc.includes('releaseDecodedBoardAssets'), false);
  const appSrc = readFileSync(resolve(THIS_DIR, '../../../../../apps/screen-ink/src/App.svelte'), 'utf8');
  assert.match(appSrc, /\{#key drawHere\.session\}/);
});

test('즉시 판서 시작: 일반 1× 정지 화면 판서와 네이티브 확대 연동 판서는 네이티브 덮개 위에서 즉시 준비되고 복원·칠판·비네이티브 미리보기는 대기한다', () => {
  assert.equal(hasNativeDrawCover({ board: false, zoomLinked: false, restoreOnOpen: false }), true);
  assert.equal(
    hasNativeDrawCover({ board: false, zoomLinked: false, restoreOnOpen: false, initialView: { s: 1, tx: 0, ty: 0 } }),
    true,
  );
  assert.equal(hasNativeDrawCover({ board: true, zoomLinked: false, restoreOnOpen: false }), false);
  assert.equal(hasNativeDrawCover({ board: false, zoomLinked: true, restoreOnOpen: false }), true);
  assert.equal(
    hasNativeDrawCover({
      board: false,
      zoomLinked: true,
      restoreOnOpen: false,
      initialView: { s: 2, tx: -300, ty: -180 },
      monitor: { frameUrl: 'http://ink.localhost/frame/1/0' },
    }),
    true,
  );
  assert.equal(
    hasNativeDrawCover({
      board: false,
      zoomLinked: true,
      restoreOnOpen: false,
      initialView: { s: 2, tx: -300, ty: -180 },
      monitor: { frameUrl: 'ink://localhost/frame/1/0' },
    }),
    true,
  );
  assert.equal(
    hasNativeDrawCover({
      board: false,
      zoomLinked: true,
      restoreOnOpen: false,
      initialView: { s: 2, tx: -300, ty: -180 },
      monitor: { frameUrl: 'frame.png' },
    }),
    false,
  );
  assert.equal(hasNativeDrawCover({ board: false, zoomLinked: true, restoreOnOpen: true }), false);
  assert.equal(hasNativeDrawCover({ board: false, zoomLinked: true, resumeOnOpen: true }), false);
  assert.equal(hasNativeDrawCover({ board: false, zoomLinked: false, restoreOnOpen: true }), false);
  assert.equal(
    hasNativeDrawCover({ board: false, zoomLinked: false, restoreOnOpen: false, initialView: { s: 2, tx: 0, ty: 0 } }),
    false,
  );
  assert.equal(
    hasNativeDrawCover({ board: false, zoomLinked: false, restoreOnOpen: false, initialView: { s: 1, tx: -10, ty: 0 } }),
    false,
  );
  assert.equal(hasNativeDrawCover(null), false);

  assert.equal(
    isDrawCanvasReady({ frameUrl: 'http://ink.localhost/frame', hasBgImage: false, nativeCoverReady: true, restorePending: false }),
    true,
  );
  assert.equal(
    isDrawCanvasReady({ frameUrl: 'http://ink.localhost/frame', hasBgImage: false, nativeCoverReady: true, restorePending: true }),
    false,
  );

  const drawCanvasSrc = readFileSync(resolve(THIS_DIR, '../components/DrawCanvas.svelte'), 'utf8');
  assert.match(drawCanvasSrc, /acquirePooledWebglBg/);
  assert.match(drawCanvasSrc, /releasePooledWebglBg/);
  assert.match(DRAW_OVERLAY_SVELTE, /nativeCoverActive=\{nativeCoverReady\}/);
});
