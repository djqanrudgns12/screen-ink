// 판서 장시간 벤치 — 실제 InkEngine + canvasRender 경로의 비용(시간·호출 수·복제 수)을 계측한다.
// 모의한 대상(브라우저 DOM·OffscreenCanvas 미사용):
//   1. 1층(bakedCtx) · 2층(activeCtx) 2D 컨텍스트 → createCountingCtx2D() (mockCanvas.js)
//   2. 글자 폭 측정(measureText) → 문자열 길이 × 10 px 고정 추정
//   3. 모자이크 보조 캔버스(createCanvas) → createMockCanvas()
//   4. 프레임/입력 시각 → performance.now() 기반 결정적 가상 타임스탬프 (8ms/16.67ms 스텝)
// 실행: npm run bench -w @screen-ink/ui

import { pathToFileURL } from 'node:url';
import { InkEngine, MAX_UNDO, MAX_UNDO_BYTES, createInkDocument, estimateCommandBytes } from './inkEngine.js';
import {
  bakeItem,
  createCanvasTextMeasurer,
  hiddenDiffBBox,
  renderActiveIncremental,
  renderItems,
  renderItemsDirty,
  sameIdSet,
} from './canvasRender.js';
import { withBBox } from './hitTest.js';
import { createCountingCtx2D, createMockCanvas } from './mockCanvas.js';

const DOC_W = 1920;
const DOC_H = 1080;
const DPR = 1;
const BASE_STROKES = 500;
const POINTS_PER_STROKE = 150;
const ACTIVE_STROKE_SAMPLE_LENGTHS = [10, 50, 100, 150];

/** @param {number} seed */
function createPrng(seed) {
  let a = seed >>> 0;
  return () => {
    a |= 0;
    a = (a + 0x6d2b79f5) | 0;
    let t = Math.imul(a ^ (a >>> 15), 1 | a);
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

/**
 * 결정적 500획(획당 150점, 가변 필압) 문서 항목을 만든다.
 * @returns {import('./inkEngine.js').StrokeItem[]}
 */
function buildBaseStrokes() {
  const rand = createPrng(0x20261202);
  const colors = ['R', 'B', 'G', 'O', 'K'];
  /** @type {import('./inkEngine.js').StrokeItem[]} */
  const items = [];
  for (let s = 0; s < BASE_STROKES; s++) {
    const col = s % 25;
    const row = Math.floor(s / 25);
    const ox = 80 + col * 72 + (rand() - 0.5) * 16;
    const oy = 70 + row * 48 + (rand() - 0.5) * 12;
    const len = 120 + rand() * 160;
    const amp = 10 + rand() * 18;
    const freq = 1.5 + rand() * 2.5;
    const pts = [];
    for (let i = 0; i < POINTS_PER_STROKE; i++) {
      const u = i / (POINTS_PER_STROKE - 1);
      const x = ox + u * len;
      const y = oy + Math.sin(u * Math.PI * freq) * amp;
      const p = 0.25 + 0.65 * (0.5 + 0.5 * Math.sin(u * Math.PI * 3 + s * 0.3));
      pts.push({ x, y, p, t: i * 8 });
    }
    items.push(
      withBBox({
        id: `base-${s}`,
        kind: 'stroke',
        tool: 'pen',
        color: colors[s % colors.length],
        width: 4,
        opacity: 1,
        dashed: false,
        points: pts,
      }),
    );
  }
  return items;
}

const BASE_ITEMS = buildBaseStrokes();

/**
 * DrawCanvas.svelte 의 paint() 분기(1층 appendOnly vs 전체 renderItems + 2층 renderActive)를 재현한다.
 * @param {InkEngine} engine
 */
function createPaintDriver(engine) {
  const baked = createCountingCtx2D();
  const active = createCountingCtx2D();
  const measureHolder = createCountingCtx2D();
  engine.measureText = createCanvasTextMeasurer(measureHolder.ctx);

  let drawn = { view: -1, doc: -1, hidden: -1, active: -1, bg: '' };
  /** @type {Set<string>} */
  let drawnHiddenSet = new Set();
  /** @type {{ x: number, y: number, w: number, h: number } | null} */
  let activeDirty = null;
  /** @type {import('./canvasRender.js').ActiveIncState | null} */
  let incActiveState = null;

  const stats = {
    paints: 0,
    bakedAppends: 0,
    bakedDirtyRepaints: 0,
    bakedFullRebakes: 0,
    bakedRedrawnItems: 0,
    previewClonedItems: 0,
    previewClonedPoints: 0,
  };

  function paint() {
    const e = engine;
    const bg = e.background;
    const base = {
      view: e.view,
      dpr: DPR,
      dprX: DPR,
      dprY: DPR,
      canvasW: DOC_W * DPR,
      canvasH: DOC_H * DPR,
      background: bg,
      minimalSafeOnly: !e.config.autoInkColor,
      createCanvas: createMockCanvas,
    };
    const viewChanged = e.revs.view !== drawn.view;
    const bgChanged = bg !== drawn.bg;
    const docChanged = e.revs.doc !== drawn.doc;
    const hiddenChanged = e.revs.hidden !== drawn.hidden;

    if (viewChanged || bgChanged || docChanged || hiddenChanged) {
      const canInc = !viewChanged && !bgChanged;
      const eraseCommitted = Boolean(
        canInc &&
          docChanged &&
          e.lastErase &&
          e.lastErase.docRev === e.revs.doc &&
          e.revs.doc === drawn.doc + 1 &&
          e.hidden.size === 0 &&
          sameIdSet(drawnHiddenSet, e.lastErase.ids),
      );
      if (eraseCommitted) {
        // 이미 숨겨 그려진 항목 제거 → 재그리기 0회
      } else if (canInc && docChanged && !hiddenChanged) {
        const pending = e.getPendingAppendsSince(drawn.doc);
        if (pending) {
          for (let i = 0; i < pending.length; i++) {
            bakeItem(baked.ctx, pending[i], base);
            stats.bakedAppends++;
          }
        } else if (e.lastErase && e.lastErase.docRev === e.revs.doc && e.revs.doc === drawn.doc + 1 && e.lastErase.dirtyRect) {
          const count = renderItemsDirty(baked.ctx, e.items, e.lastErase.dirtyRect, { ...base, hidden: e.hidden });
          stats.bakedDirtyRepaints++;
          stats.bakedRedrawnItems += count;
        } else {
          const count = renderItems(baked.ctx, e.items, { ...base, hidden: e.hidden });
          stats.bakedFullRebakes++;
          stats.bakedRedrawnItems += count;
        }
      } else if (canInc && hiddenChanged && !docChanged) {
        const diffRect = hiddenDiffBBox(e.items, drawnHiddenSet, e.hidden);
        if (diffRect) {
          const count = renderItemsDirty(baked.ctx, e.items, diffRect, { ...base, hidden: e.hidden });
          stats.bakedDirtyRepaints++;
          stats.bakedRedrawnItems += count;
        }
      } else {
        const count = renderItems(baked.ctx, e.items, { ...base, hidden: e.hidden });
        stats.bakedFullRebakes++;
        stats.bakedRedrawnItems += count;
      }
    }

    if (viewChanged || bgChanged || docChanged || hiddenChanged || e.revs.active !== drawn.active) {
      if (viewChanged || bgChanged || docChanged || hiddenChanged) {
        incActiveState = null;
      }
      const pv = e.getPreview({ zeroCopyMove: true });
      // 이동·크기 바꾸기 미리보기에서 원본 items와 다른 점 배열이 몇 개 만들어졌는지 계수
      for (const it of [...pv.items, ...(pv.movedItems ?? [])]) {
        if (it.kind === 'stroke') {
          const orig = e.items.find((o) => o.id === it.id);
          if (orig && orig.kind === 'stroke' && orig.points !== it.points) {
            stats.previewClonedItems++;
            stats.previewClonedPoints += it.points.length;
          }
        }
      }
      const selBox = e.selectionBox();
      const activeRes = renderActiveIncremental(
        active.ctx,
        {
          items: pv.items,
          movedItems: pv.movedItems,
          moveOffset: pv.moveOffset,
          marquee: pv.marquee,
          selectionBox: selBox,
          hoverBox: e.hoverBox(),
          handles: e.selection.length === 1,
        },
        base,
        activeDirty,
        incActiveState,
      );
      activeDirty = activeRes.dirty;
      incActiveState = activeRes.incState;
    }

    drawnHiddenSet = new Set(e.hidden);
    drawn = {
      view: e.revs.view,
      doc: e.revs.doc,
      hidden: e.revs.hidden,
      active: e.revs.active,
      bg,
    };
    stats.paints++;
  }

  function resetCounters() {
    baked.reset();
    active.reset();
    stats.paints = 0;
    stats.bakedAppends = 0;
    stats.bakedDirtyRepaints = 0;
    stats.bakedFullRebakes = 0;
    stats.bakedRedrawnItems = 0;
    stats.previewClonedItems = 0;
    stats.previewClonedPoints = 0;
  }

  return { paint, baked, active, stats, resetCounters };
}

/** 500획 문서가 이미 1층에 구워진 깨끗한 엔진 + 페인트 드라이버를 준비한다. */
function setupEngineWith500Strokes(extraSettings = {}) {
  const engine = new InkEngine({
    docOptions: { docSize: { w: DOC_W, h: DOC_H }, physSize: { w: DOC_W, h: DOC_H }, scale: DPR },
    viewport: { w: DOC_W, h: DOC_H },
    settings: { 'draw.shapeApply': 'off', ...extraSettings },
  });
  const doc = createInkDocument({ docSize: { w: DOC_W, h: DOC_H }, physSize: { w: DOC_W, h: DOC_H }, scale: DPR });
  doc.pages[0].items = BASE_ITEMS.map((it) => ({
    ...it,
    points: it.points.map((p) => ({ ...p })),
    bbox: it.bbox ? { ...it.bbox } : undefined,
  }));
  engine.loadDocument(doc);
  const driver = createPaintDriver(engine);
  driver.paint(); // 초기 500획 1층 굽기 완료
  driver.resetCounters();
  return { engine, driver };
}

/** @param {number[]} values */
function statsOf(values) {
  if (!values.length) return { avg: 0, p95: 0, max: 0 };
  const s = [...values].sort((a, b) => a - b);
  const sum = s.reduce((acc, v) => acc + v, 0);
  const idx = Math.min(s.length - 1, Math.floor((s.length - 1) * 0.95));
  return { avg: sum / s.length, p95: s[idx], max: s[s.length - 1] };
}

// ── 시나리오 1: 500획 위 새 획 1개(150점) 그리기 ──
function benchScenario1(varyingPressure = true) {
  const { engine, driver } = setupEngineWith500Strokes();
  /** @type {number[]} */
  const frameMs = [];
  /** @type {Record<number, { stroke: number, beginPath: number, segments: number }>} */
  const atLen = {};
  const counts = driver.active.counts;

  let t = 1000;
  const totalT0 = performance.now();
  engine.pointerDown({ x: 160, y: 540, t, button: 0, pointerType: 'pen', pressure: varyingPressure ? 0.3 : 0.5 });
  driver.paint();

  for (let i = 1; i <= 150; i++) {
    t += 8;
    const x = 160 + i * 9;
    const y = 540 + Math.sin(i * 0.15) * 80;
    const pressure = varyingPressure ? 0.25 + 0.65 * (0.5 + 0.5 * Math.cos(i * 0.2)) : 0.5;
    const beforeStroke = counts.stroke;
    const beforeBegin = counts.beginPath;
    const beforeSegments = counts.lineTo + counts.quadraticCurveTo;
    const f0 = performance.now();
    engine.pointerMove({ x, y, t, pointerType: 'pen', pressure });
    driver.paint();
    frameMs.push(performance.now() - f0);
    if (ACTIVE_STROKE_SAMPLE_LENGTHS.includes(i)) {
      atLen[i] = {
        stroke: counts.stroke - beforeStroke,
        beginPath: counts.beginPath - beforeBegin,
        segments: counts.lineTo + counts.quadraticCurveTo - beforeSegments,
      };
    }
  }
  t += 8;
  engine.pointerUp({ x: 160 + 150 * 9, y: 540, t, button: 0, pointerType: 'pen', pressure: 0.5 });
  driver.paint();
  const totalMs = performance.now() - totalT0;
  const ft = statsOf(frameMs);

  return {
    name: '1. 500획 위 새 획 1개(150점·필압)',
    totalMs,
    frameAvgMs: ft.avg,
    frameP95Ms: ft.p95,
    frameMaxMs: ft.max,
    activeStroke: driver.active.counts.stroke,
    activeBeginPath: driver.active.counts.beginPath,
    activeClearRect: driver.active.counts.clearRect,
    bakedStroke: driver.baked.counts.stroke,
    bakedClearRect: driver.baked.counts.clearRect,
    bakedFullRebakes: driver.stats.bakedFullRebakes,
    bakedAppends: driver.stats.bakedAppends,
    atLen,
  };
}

// ── 시나리오 2: 지우개 20획 쓸기 ──
function benchScenario2() {
  const { engine, driver } = setupEngineWith500Strokes();
  engine.setTool('eraser');
  driver.paint();
  driver.resetCounters();

  let t = 2000;
  let maxRebakesPerRaf = 0;
  let hitFrames = 0;
  const totalT0 = performance.now();

  for (let s = 0; s < 20; s++) {
    const y = 85 + s * 46;
    t += 16;
    engine.pointerDown({ x: 70, y, t, button: 0, pointerType: 'mouse' });
    const prevHidden = engine.revs.hidden;
    const prevRebake = driver.stats.bakedFullRebakes;
    driver.paint();
    const dRebake = driver.stats.bakedFullRebakes - prevRebake;
    if (dRebake > maxRebakesPerRaf) maxRebakesPerRaf = dRebake;
    if (engine.revs.hidden !== prevHidden) hitFrames++;

    for (let step = 1; step <= 12; step++) {
      t += 16;
      const x = 70 + step * 145;
      const beforeHidden = engine.revs.hidden;
      const beforeRebake = driver.stats.bakedFullRebakes;
      engine.pointerMove({ x, y: y + (step % 2 ? 6 : -6), t, pointerType: 'mouse' });
      driver.paint();
      const rebakesThisFrame = driver.stats.bakedFullRebakes - beforeRebake;
      if (rebakesThisFrame > maxRebakesPerRaf) maxRebakesPerRaf = rebakesThisFrame;
      if (engine.revs.hidden !== beforeHidden) hitFrames++;
    }
    t += 16;
    const beforeUpRebake = driver.stats.bakedFullRebakes;
    engine.pointerUp({ x: 1810, y, t, button: 0, pointerType: 'mouse' });
    driver.paint();
    const upRebake = driver.stats.bakedFullRebakes - beforeUpRebake;
    if (upRebake > maxRebakesPerRaf) maxRebakesPerRaf = upRebake;
  }
  const totalMs = performance.now() - totalT0;

  return {
    name: '2. 지우개 20획 쓸기',
    totalMs,
    remainingItems: engine.items.length,
    erasedItems: BASE_STROKES - engine.items.length,
    hitFrames,
    bakedFullRebakes: driver.stats.bakedFullRebakes,
    bakedDirtyRepaints: driver.stats.bakedDirtyRepaints,
    maxRebakesPerRaf,
    bakedRedrawnItems: driver.stats.bakedRedrawnItems,
    bakedStroke: driver.baked.counts.stroke,
    bakedClearRect: driver.baked.counts.clearRect,
    activeStroke: driver.active.counts.stroke,
    activeClearRect: driver.active.counts.clearRect,
  };
}

// ── 시나리오 3: 전체 선택 후 3초(180프레임) 이동 ──
function benchScenario3() {
  const { engine, driver } = setupEngineWith500Strokes();
  engine.setTool('select');
  // 전체 영역 marquee 드래그로 500획 전체 선택
  engine.pointerDown({ x: 0, y: 0, t: 100, button: 0, pointerType: 'mouse' });
  engine.pointerMove({ x: DOC_W, y: DOC_H, t: 116, pointerType: 'mouse' });
  engine.pointerUp({ x: DOC_W, y: DOC_H, t: 132, pointerType: 'mouse' });
  driver.paint();
  const selectedCount = engine.selection.length;
  driver.resetCounters();

  let t = 3000;
  const box = engine.selectionBox() ?? { x: 200, y: 200, w: 400, h: 400 };
  const startX = box.x + box.w / 2;
  const startY = box.y + box.h / 2;
  /** @type {number[]} */
  const frameMs = [];

  const totalT0 = performance.now();
  engine.pointerDown({ x: startX, y: startY, t, button: 0, pointerType: 'mouse' });
  driver.paint();

  for (let f = 1; f <= 180; f++) {
    t += 16.67;
    const dx = Math.sin((f / 180) * Math.PI * 2) * 120;
    const dy = Math.cos((f / 180) * Math.PI * 2) * 80;
    const f0 = performance.now();
    engine.pointerMove({ x: startX + dx, y: startY + dy, t, pointerType: 'mouse' });
    driver.paint();
    frameMs.push(performance.now() - f0);
  }
  t += 16.67;
  engine.pointerUp({ x: startX + 10, y: startY + 10, t, button: 0, pointerType: 'mouse' });
  driver.paint();
  const totalMs = performance.now() - totalT0;
  const ft = statsOf(frameMs);

  return {
    name: '3. 전체 선택 후 3초(180프레임) 이동',
    totalMs,
    selectedCount,
    frameAvgMs: ft.avg,
    frameP95Ms: ft.p95,
    frameMaxMs: ft.max,
    activeStroke: driver.active.counts.stroke,
    activeClearRect: driver.active.counts.clearRect,
    bakedStroke: driver.baked.counts.stroke,
    bakedClearRect: driver.baked.counts.clearRect,
    bakedFullRebakes: driver.stats.bakedFullRebakes,
    previewClonedItems: driver.stats.previewClonedItems,
    previewClonedPoints: driver.stats.previewClonedPoints,
  };
}

// ── 시나리오 4: 스냅 직선 100개 ──
function benchScenario4() {
  const { engine, driver } = setupEngineWith500Strokes({ 'draw.straighten': true });
  engine.setShapeTool('line');
  driver.paint();
  driver.resetCounters();

  let t = 4000;
  const totalT0 = performance.now();
  for (let i = 0; i < 100; i++) {
    const y = 100 + (i % 20) * 44;
    const x0 = 120 + Math.floor(i / 20) * 40;
    const x1 = x0 + 300;
    t += 16;
    engine.pointerDown({ x: x0, y, t, button: 0, pointerType: 'mouse' });
    driver.paint();
    t += 16;
    // ±4도 이내(수평 스냅 유도: dy=4, dx=300 → 약 0.76도)
    engine.pointerMove({ x: x1, y: y + 4, t, pointerType: 'mouse' });
    driver.paint();
    t += 16;
    engine.pointerUp({ x: x1, y: y + 4, t, button: 0, pointerType: 'mouse' });
    driver.paint();
  }
  const totalMs = performance.now() - totalT0;

  return {
    name: '4. 스냅 직선 100개',
    totalMs,
    finalItems: engine.items.length,
    bakedFullRebakes: driver.stats.bakedFullRebakes,
    bakedAppends: driver.stats.bakedAppends,
    bakedRedrawnItems: driver.stats.bakedRedrawnItems,
    bakedStroke: driver.baked.counts.stroke,
    bakedClearRect: driver.baked.counts.clearRect,
    activeStroke: driver.active.counts.stroke,
    activeClearRect: driver.active.counts.clearRect,
  };
}

// ── 시나리오 5: exportDocument 1회 ──
function benchScenario5() {
  const { engine } = setupEngineWith500Strokes();
  /** @type {number[]} */
  const runs = [];
  let bytes = 0;
  let itemCnt = 0;
  let pointCnt = 0;
  for (let r = 0; r < 5; r++) {
    const t0 = performance.now();
    const out = engine.exportDocument();
    runs.push(performance.now() - t0);
    if (r === 0) {
      const json = JSON.stringify(out);
      bytes = json.length;
      itemCnt = out.pages[0].items.length;
      pointCnt = out.pages[0].items.reduce((acc, it) => acc + (it.kind === 'stroke' ? it.points.length : 0), 0);
    }
  }
  runs.sort((a, b) => a - b);
  return {
    name: '5. exportDocument 1회(5회 중앙값)',
    medianMs: runs[Math.floor(runs.length / 2)],
    minMs: runs[0],
    maxMs: runs[runs.length - 1],
    bytes,
    itemCnt,
    pointCnt,
  };
}

// ── 시나리오 6: 휠 확대 세 칸(Alt+2와 같은 감쇠 움직임, 프레임마다 그리기) ──
function benchScenario6() {
  const { engine, driver } = setupEngineWith500Strokes();
  /** @type {number[]} */
  const frameMs = [];
  let t = 5000;
  engine.tick(t);
  const totalT0 = performance.now();
  // 한 프레임 안에 세 칸(Windows 100 px) — 목표 1.3×에 쌓이고 화면은 프레임마다 다가간다
  for (let i = 0; i < 3; i++) engine.wheel({ x: DOC_W / 2, y: DOC_H / 2, deltaY: -100 });
  driver.paint(); // 휠 사건 자체는 보기를 바꾸지 않는다(재굽기 0)
  const rebakesOnWheel = driver.stats.bakedFullRebakes;
  let frames = 0;
  while (engine.needsTick() && frames < 240) {
    t += 16.67;
    const f0 = performance.now();
    engine.tick(t);
    driver.paint();
    frameMs.push(performance.now() - f0);
    frames++;
  }
  const totalMs = performance.now() - totalT0;
  const ft = statsOf(frameMs);
  return {
    name: '6. 휠 확대 세 칸(1×→1.3×, 프레임마다)',
    totalMs,
    frames,
    finalScale: engine.view.s,
    frameP95Ms: ft.p95,
    rebakesOnWheel,
    bakedStroke: driver.baked.counts.stroke,
    bakedClearRect: driver.baked.counts.clearRect,
    activeStroke: driver.active.counts.stroke,
    activeClearRect: driver.active.counts.clearRect,
    bakedFullRebakes: driver.stats.bakedFullRebakes,
  };
}

function fmt(n, digits = 2) {
  return Number(n).toFixed(digits);
}

/**
 * @param {number} strokeCount
 * @param {number} pointsPerStroke
 */
function runUndoBudgetCheck(strokeCount, pointsPerStroke) {
  const engine = new InkEngine({ docOptions: { docSize: { w: DOC_W, h: DOC_H }, physSize: { w: DOC_W, h: DOC_H }, scale: 1 } });
  const points = Array.from({ length: pointsPerStroke }, (_, i) => ({ x: 40 + i, y: 200 + Math.sin(i * 0.2) * 30, p: 0.5, t: i }));
  let inputBytes = 0;
  for (let i = 0; i < strokeCount; i++) {
    /** @type {Parameters<InkEngine['push']>[0]} */
    const command = {
      type: 'add',
      page: 0,
      item: withBBox({
        id: `big-${i}`,
        kind: 'stroke',
        tool: 'pen',
        color: 'R',
        width: 4,
        opacity: 1,
        dashed: false,
        points: points.map((pt) => ({ ...pt, y: pt.y + (i % 10) })),
      }),
    };
    inputBytes += estimateCommandBytes(command);
    engine.push(command);
  }
  return {
    strokeCount,
    inputBytes,
    undoStackLen: engine.undoStack.length,
    undoBytes: engine.undoBytes,
  };
}

/**
 * 연산 횟수·구조 불변식 기반 벤치 게이트를 판정한다(실행기 벽시계 시간에는 의존하지 않음).
 * @param {{ r1: any, constantPressure: any, r2: any, r3: any, r4: any, r5: any, r6: any, undoCount: any, undoBudget: any }} results
 */
export function evaluateGates({ r1, constantPressure, r2, r3, r4, r5, r6, undoCount, undoBudget }) {
  /** @type {{ gate: string, ok: boolean, detail: string }[]} */
  const checks = [];
  const check = (gate, ok, detail) => {
    checks.push({ gate, ok: Boolean(ok), detail });
  };

  for (const [pressure, scenario] of [['가변 필압', r1], ['일정 필압', constantPressure]]) {
    for (const len of ACTIVE_STROKE_SAMPLE_LENGTHS) {
      const step = scenario?.atLen?.[len];
      check(
        `게이트 1 (진행 중 획 · ${pressure} · M=${len} 증분 렌더)`,
        step && step.stroke <= 2 && step.beginPath <= 2 && step.segments >= 1 && step.segments <= 2,
        `stroke=${step?.stroke}, beginPath=${step?.beginPath} (각 최대 2), 경로 세그먼트=${step?.segments} (1~2)`,
      );
    }
  }
  check(
    '게이트 1 (진행 중 획 2층 총 stroke · 1층 재굽기 0 · 증분 1)',
    r1?.activeStroke <= 200 && r1?.bakedFullRebakes === 0 && r1?.bakedAppends === 1,
    `activeStroke=${r1?.activeStroke}, bakedFullRebakes=${r1?.bakedFullRebakes}, bakedAppends=${r1?.bakedAppends}`,
  );

  check(
    '게이트 2 (지우개 부분 재그리기 · 전체 재굽기 0)',
    r2?.erasedItems >= 400 &&
      r2?.bakedFullRebakes === 0 &&
      r2?.maxRebakesPerRaf <= 1 &&
      r2?.bakedDirtyRepaints > 0 &&
      r2?.bakedRedrawnItems <= 3000,
    `erased=${r2?.erasedItems}, fullRebakes=${r2?.bakedFullRebakes}, maxPerRaf=${r2?.maxRebakesPerRaf}, dirtyRepaints=${r2?.bakedDirtyRepaints}, redrawn=${r2?.bakedRedrawnItems}`,
  );

  check(
    '게이트 3 (전체 선택 180프레임 이동 제로카피)',
    r3?.selectedCount === BASE_STROKES &&
      r3?.previewClonedItems === 0 &&
      r3?.previewClonedPoints === 0 &&
      r3?.bakedFullRebakes <= 2,
    `selected=${r3?.selectedCount}, clonedItems=${r3?.previewClonedItems}, clonedPoints=${r3?.previewClonedPoints}, fullRebakes=${r3?.bakedFullRebakes}`,
  );

  check(
    '게이트 4 (스냅 직선 100개 증분 굽기)',
    r4?.finalItems === BASE_STROKES + 100 &&
      r4?.bakedFullRebakes === 0 &&
      r4?.bakedAppends === 100 &&
      r4?.bakedRedrawnItems === 0,
    `finalItems=${r4?.finalItems}, fullRebakes=${r4?.bakedFullRebakes}, appends=${r4?.bakedAppends}, redrawn=${r4?.bakedRedrawnItems}`,
  );

  check(
    '보조 5 (exportDocument 정합성)',
    r5?.itemCnt === BASE_STROKES && r5?.pointCnt === BASE_STROKES * POINTS_PER_STROKE && r5?.bytes > 0,
    `items=${r5?.itemCnt}, points=${r5?.pointCnt}, bytes=${r5?.bytes}`,
  );

  check(
    '보조 6 (휠 확대 비동기 재굽기)',
    r6?.rebakesOnWheel === 0 &&
      r6?.frames > 0 &&
      r6?.frames <= 60 &&
      r6?.bakedFullRebakes <= r6?.frames &&
      Math.abs((r6?.finalScale ?? 0) - 1.3) < 1e-6,
    `rebakesOnWheel=${r6?.rebakesOnWheel}, frames=${r6?.frames}, fullRebakes=${r6?.bakedFullRebakes}, finalScale=${r6?.finalScale}`,
  );

  check(
    '보조 7 (실행 취소 개수 상한)',
    undoCount?.undoStackLen === MAX_UNDO && undoCount?.undoBytes <= MAX_UNDO_BYTES,
    `입력 ${undoCount?.strokeCount}획, undoStack=${undoCount?.undoStackLen}/${MAX_UNDO}`,
  );
  check(
    '보조 8 (실행 취소 바이트 예산)',
    undoBudget?.strokeCount < MAX_UNDO &&
      undoBudget?.inputBytes > MAX_UNDO_BYTES &&
      undoBudget?.undoStackLen > 0 &&
      undoBudget?.undoStackLen < undoBudget?.strokeCount &&
      undoBudget?.undoBytes <= MAX_UNDO_BYTES,
    `입력 ${undoBudget?.strokeCount}획/${undoBudget?.inputBytes}바이트, 보관 ${undoBudget?.undoStackLen}획/${undoBudget?.undoBytes}바이트 (상한 ${MAX_UNDO_BYTES}바이트)`,
  );

  const failures = checks.filter((c) => !c.ok);
  return { ok: failures.length === 0, checks, failures };
}

function main() {
  const checkMode = process.argv.includes('--check');

  // JIT 워밍업
  setupEngineWith500Strokes();

  const r1 = benchScenario1();
  const constantPressure = benchScenario1(false);
  const r2 = benchScenario2();
  const r3 = benchScenario3();
  const r4 = benchScenario4();
  const r5 = benchScenario5();
  const r6 = benchScenario6();
  const undoCount = runUndoBudgetCheck(300, 1200);
  // 개수 상한에 닿기 전에 기본 바이트 예산을 넘긴다.
  const undoBudget = runUndoBudgetCheck(180, 10_000);

  console.log('\n=== 판서 장시간 벤치 (500획×150점 문서 바탕) ===\n');
  console.table([
    {
      시나리오: r1.name,
      '총시간(ms)': fmt(r1.totalMs),
      '프레임p95(ms)': fmt(r1.frameP95Ms),
      '1층stroke': r1.bakedStroke,
      '1층clearRect': r1.bakedClearRect,
      '2층stroke': r1.activeStroke,
      '2층clearRect': r1.activeClearRect,
      '1층전체재굽기': r1.bakedFullRebakes,
    },
    {
      시나리오: r2.name,
      '총시간(ms)': fmt(r2.totalMs),
      '프레임p95(ms)': '-',
      '1층stroke': r2.bakedStroke,
      '1층clearRect': r2.bakedClearRect,
      '2층stroke': r2.activeStroke,
      '2층clearRect': r2.activeClearRect,
      '1층전체재굽기': r2.bakedFullRebakes,
    },
    {
      시나리오: r3.name,
      '총시간(ms)': fmt(r3.totalMs),
      '프레임p95(ms)': fmt(r3.frameP95Ms),
      '1층stroke': r3.bakedStroke,
      '1층clearRect': r3.bakedClearRect,
      '2층stroke': r3.activeStroke,
      '2층clearRect': r3.activeClearRect,
      '1층전체재굽기': r3.bakedFullRebakes,
    },
    {
      시나리오: r4.name,
      '총시간(ms)': fmt(r4.totalMs),
      '프레임p95(ms)': '-',
      '1층stroke': r4.bakedStroke,
      '1층clearRect': r4.bakedClearRect,
      '2층stroke': r4.activeStroke,
      '2층clearRect': r4.activeClearRect,
      '1층전체재굽기': r4.bakedFullRebakes,
    },
    {
      시나리오: r5.name,
      '총시간(ms)': fmt(r5.medianMs),
      '프레임p95(ms)': '-',
      '1층stroke': 0,
      '1층clearRect': 0,
      '2층stroke': 0,
      '2층clearRect': 0,
      '1층전체재굽기': 0,
    },
    {
      시나리오: r6.name,
      '총시간(ms)': fmt(r6.totalMs),
      '프레임p95(ms)': fmt(r6.frameP95Ms),
      '1층stroke': r6.bakedStroke,
      '1층clearRect': r6.bakedClearRect,
      '2층stroke': r6.activeStroke,
      '2층clearRect': r6.activeClearRect,
      '1층전체재굽기': r6.bakedFullRebakes,
    },
  ]);

  console.log('--- 게이트 지표 (현재 기준선, 리팩터링 전/후 비교용) ---');
  for (const [pressure, scenario] of [['가변 필압', r1], ['일정 필압', constantPressure]]) {
    const byLength = ACTIVE_STROKE_SAMPLE_LENGTHS.map((len) => {
      const step = scenario.atLen[len];
      return `M=${len} → ${step.stroke}/${step.beginPath}/${step.segments}`;
    });
    console.log(`[게이트 1] ${pressure} 프레임당 stroke/beginPath/경로 세그먼트 · ${byLength.join(', ')}`);
  }
  console.log(
    `[게이트 2] 지우개 20획 쓸기: 지운 획=${r2.erasedItems}개(잔여 ${r2.remainingItems}), ` +
      `히트 프레임=${r2.hitFrames}, 1층 전체 재굽기=${r2.bakedFullRebakes}회, 부분(dirty) 재그리기=${r2.bakedDirtyRepaints}회, ` +
      `rAF당 최대 재굽기=${r2.maxRebakesPerRaf}회, 1층 재그리기 항목 누계=${r2.bakedRedrawnItems}개`,
  );
  console.log(
    `[게이트 3] 전체 선택(${r3.selectedCount}획) 180프레임 이동: ` +
      `점 배열 복제 항목=${r3.previewClonedItems}회, 복제된 점 총계=${r3.previewClonedPoints.toLocaleString()}개`,
  );
  console.log(
    `[게이트 4] 스냅 직선 100개: 1층 전체 재굽기=${r4.bakedFullRebakes}회, ` +
      `증분 굽기=${r4.bakedAppends}회, 1층 재그리기 항목 누계=${r4.bakedRedrawnItems}개`,
  );
  console.log(
    `[보조 5] exportDocument: 중앙값=${fmt(r5.medianMs)}ms (min=${fmt(r5.minMs)}, max=${fmt(r5.maxMs)}), ` +
      `크기=${(r5.bytes / 1024).toFixed(1)} KiB (${r5.itemCnt}획, ${r5.pointCnt}점)`,
  );
  console.log(
    `[보조 6] 휠 확대 세 칸: 휠 사건 재굽기=${r6.rebakesOnWheel}회, 움직임 프레임=${r6.frames}개, ` +
      `1층 전체 재굽기=${r6.bakedFullRebakes}회(rAF당 1회), 최종 배율=${r6.finalScale}\n`,
  );
  console.log(`[보조 7] 실행 취소 개수 상한 · 입력 ${undoCount.strokeCount}획, 보관 ${undoCount.undoStackLen}획`);
  const mib = 1024 * 1024;
  console.log(
    `[보조 8] 실행 취소 바이트 예산 · 입력 ${(undoBudget.inputBytes / mib).toFixed(2)} MiB, ` +
      `보관 ${(undoBudget.undoBytes / mib).toFixed(2)} MiB (${undoBudget.undoStackLen}획), ` +
      `heapUsed=${(process.memoryUsage().heapUsed / mib).toFixed(1)} MiB\n`,
  );

  if (checkMode) {
    const verdict = evaluateGates({ r1, constantPressure, r2, r3, r4, r5, r6, undoCount, undoBudget });
    console.log('--- 연산 횟수 게이트 검사 (--check) ---');
    for (const c of verdict.checks) {
      console.log(`${c.ok ? '[PASS]' : '[FAIL]'} ${c.gate}: ${c.detail}`);
    }
    if (!verdict.ok) {
      console.error(`판서 엔진 게이트 ${verdict.failures.length}건 실패`);
      process.exitCode = 1;
    } else {
      console.log(`모든 게이트 통과 (${verdict.checks.length}/${verdict.checks.length})`);
    }
  }
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  main();
}
