import test from 'node:test';
import assert from 'node:assert/strict';
import {
  BoardSurfaceCache,
  computeDotGridGeometry,
  computeGridGeometry,
  computeNineSliceGeometry,
  computeRuledGeometry,
  drawBoardSurface,
  releaseDecodedBoardAssets,
  requestBoardAssets,
  requiredAssetKeysForBoard,
  selectAspectBucket,
  snapDeviceLine,
} from './boardSurface.js';
import { BOARD_TEMPLATES } from './boardTemplates.js';

const MONITORS = [
  { name: '4:3', w: 1024, h: 768, dpr: 1.0 },
  { name: '5:4', w: 1280, h: 1024, dpr: 1.0 },
  { name: '16:9 125%', w: 1920, h: 1080, dpr: 1.25 },
  { name: '16:10 Retina', w: 3024, h: 1964, dpr: 2.0 },
  { name: '21:9', w: 3440, h: 1440, dpr: 1.0 },
  { name: '32:9', w: 5120, h: 1440, dpr: 1.0 },
  { name: '9:16 150%', w: 1080, h: 1920, dpr: 1.5 },
  { name: '5K', w: 5120, h: 2880, dpr: 2.0 },
];

test('8개 모니터 프로파일에서 도트·모눈·줄·9-Slice·버킷 기하 규격이 완벽히 맞는다', () => {
  for (const m of MONITORS) {
    const docW = m.w / m.dpr;
    const docH = m.h / m.dpr;

    const dot = computeDotGridGeometry(docW, docH, 28, 20);
    assert.ok(Math.abs(dot.xs[0] - (docW - dot.xs.at(-1))) < 1e-6, `${m.name} X 대칭`);
    assert.ok(Math.abs(dot.ys[0] - (docH - dot.ys.at(-1))) < 1e-6, `${m.name} Y 대칭`);
    const minEdge = Math.min(dot.xs[0], docW - dot.xs.at(-1), dot.ys[0], docH - dot.ys.at(-1));
    assert.ok(minEdge - dot.borderInset >= 6, `${m.name} blue-dot 보더-도트 이격`);

    const grid = computeGridGeometry(docW, docH, 24, 120);
    assert.ok(grid.xs.some((x) => x.major) && grid.ys.some((y) => y.major), `${m.name} 대격자 존재`);

    const ruled = computeRuledGeometry(docW, docH, 36);
    for (const y of ruled.lineYs) {
      assert.ok(y >= ruled.marginY - 1e-6 && y <= docH - ruled.marginY + 1e-6, `${m.name} 잘린 줄 없음`);
    }

    const ns = computeNineSliceGeometry(docW, docH);
    assert.ok(ns.thickness >= 12 && ns.thickness <= 24, `${m.name} 9-slice 두께`);

    const bucket = selectAspectBucket(m.w, m.h);
    if (m.name === '9:16 150%') assert.equal(bucket, 'portrait');
    else if (m.name === '21:9') assert.equal(bucket, 'wide');
    else if (m.name === '32:9') assert.equal(bucket, 'superwide');
    else assert.equal(bucket, 'standard');
  }
});

test('분수 DPI 스냅 좌표는 항상 n + 0.5 물리 픽셀 중심에 놓인다', () => {
  for (const dpr of [1.25, 1.5, 1.75]) {
    const snapped = snapDeviceLine(120, dpr * 1.4, 33.7);
    assert.equal(Math.abs((snapped % 1) - 0.5) < 1e-9, true);
  }
});

test('BoardSurfaceCache는 96 MiB 상한과 LRU 퇴출·명시적 캔버스 해제를 지킨다', () => {
  const created = [];
  const cache = new BoardSurfaceCache({
    createCanvas(w, h) {
      const c = { width: w, height: h, getContext: () => ({ setTransform() {}, fillRect() {}, fillStyle: '' }) };
      created.push(c);
      return c;
    },
  });
  // 5K (5120x2880) = 56.25 MiB -> 1장만 캐시 가능, 2번째 5K 추가 시 앞 1장 퇴출
  assert.ok(cache.getOrBuild('k1', 5120, 2880, () => {}));
  assert.ok(cache.totalBytes <= 96 * 1024 * 1024);
  assert.ok(cache.getOrBuild('k2', 5120, 2880, () => {}));
  assert.equal(cache.map.size, 1);
  assert.equal(created[0].width, 0);
  assert.equal(created[0].height, 0);
  cache.dispose();
  assert.equal(cache.totalBytes, 0);
  assert.equal(created[1].width, 0);

  // clear() 메서드도 dispose()와 동일하게 캐시를 비워 비동기 에셋 재도장을 유발함
  assert.ok(cache.getOrBuild('k3', 1920, 1080, () => {}));
  assert.ok(cache.totalBytes > 0);
  cache.clear();
  assert.equal(cache.totalBytes, 0);
  assert.equal(cache.map.size, 0);
});

test('10종 모두 에셋 키 매핑이 완전하며 mock 컨텍스트에서 0ms 폴백으로 그린다', () => {
  for (const tpl of BOARD_TEMPLATES) {
    const keys = requiredAssetKeysForBoard(tpl.id, 1920, 1080);
    assert.ok(keys.length >= 1, tpl.id);
    const rects = [];
    const mockCtx = {
      setTransform() {},
      fillRect(x, y, w, h) { rects.push({ fill: this.fillStyle, x, y, w, h }); },
      strokeRect() {},
      beginPath() {},
      moveTo() {},
      lineTo() {},
      ellipse() {},
      fill() {},
      stroke() {},
      save() {},
      restore() {},
      fillStyle: '',
      strokeStyle: '',
      lineWidth: 1,
      globalAlpha: 1,
      globalCompositeOperation: 'source-over',
    };
    drawBoardSurface(mockCtx, { background: tpl.id, canvasW: 1920, canvasH: 1080, dpr: 1, docSize: { w: 1920, h: 1080 } });
    assert.equal(rects[0].fill, tpl.fallbackHex);
  }
});

test('A-13: 디코드 실패 자산은 실패 캐시에 기록되어 무한 재요청과 불필요한 onReady 호출을 막는다', async () => {
  releaseDecodedBoardAssets();
  const prevImage = globalThis.Image;
  let imageCreated = 0;
  let readyCalls = 0;
  // @ts-ignore
  globalThis.Image = class FakeBrokenImage {
    constructor() {
      imageCreated += 1;
    }
    decode() {
      return Promise.reject(new Error('decode fail'));
    }
  };
  try {
    const scope = {};
    requestBoardAssets('white-dot', { physW: 1920, physH: 1080, scope, onReady: () => (readyCalls += 1) });
    await new Promise((r) => setTimeout(r, 20));
    const afterFirst = imageCreated;
    requestBoardAssets('white-dot', { physW: 1920, physH: 1080, scope, onReady: () => (readyCalls += 1) });
    await new Promise((r) => setTimeout(r, 20));
    assert.equal(readyCalls, 0, '모두 실패한 자산은 onReady를 부르지 않음');
    assert.equal(imageCreated, afterFirst, '실패한 키는 재요청하지 않음');
  } finally {
    globalThis.Image = prevImage;
    releaseDecodedBoardAssets();
  }
});

test('A-04: BoardSurfaceCache.evictByPrefix는 지정 보드 키만 퇴출하고 5K 1x↔확대 왕복에서 base 캐시가 유지된다', () => {
  const evicted = [];
  const built = [];
  const cache = new BoardSurfaceCache({
    createCanvas(w, h) {
      const c = {
        _w: w,
        _h: h,
        get width() { return this._w; },
        set width(v) { this._w = v; if (v === 0) evicted.push(c); },
        get height() { return this._h; },
        set height(v) { this._h = v; },
        getContext: () => ({
          setTransform() {},
          fillRect() {},
          strokeRect() {},
          beginPath() {},
          moveTo() {},
          lineTo() {},
          ellipse() {},
          fill() {},
          stroke() {},
          save() {},
          restore() {},
          drawImage() {},
          fillStyle: '',
          strokeStyle: '',
          lineWidth: 1,
          globalAlpha: 1,
          globalCompositeOperation: 'source-over',
        }),
      };
      built.push(c);
      return c;
    },
  });

  // 1) evictByPrefix는 해당 보드만 제거
  cache.getOrBuild('white-dot|base|1920', 1920, 1080, () => {});
  cache.getOrBuild('paper-grid|base|1920', 1920, 1080, () => {});
  assert.equal(typeof /** @type {any} */ (cache).evictByPrefix, 'function', 'evictByPrefix 메서드가 있어야 한다');
  /** @type {any} */ (cache).evictByPrefix('white-dot|');
  assert.equal(cache.map.has('white-dot|base|1920'), false);
  assert.equal(cache.map.has('paper-grid|base|1920'), true);
  cache.dispose();
  built.length = 0;
  evicted.length = 0;

  // 2) 5K(5120×2880, 56.25 MiB)에서 white-dot 1× → 2× → 1× 왕복 시 96 MiB 상한 내 퇴출 0회
  const mainCtx = {
    setTransform() {},
    fillRect() {},
    strokeRect() {},
    beginPath() {},
    moveTo() {},
    lineTo() {},
    ellipse() {},
    fill() {},
    stroke() {},
    save() {},
    restore() {},
    drawImage() {},
    fillStyle: '',
    strokeStyle: '',
    lineWidth: 1,
    globalAlpha: 1,
    globalCompositeOperation: 'source-over',
  };
  drawBoardSurface(mainCtx, { background: 'white-dot', view: { s: 1, tx: 0, ty: 0 }, dpr: 2, docSize: { w: 2560, h: 1440 }, canvasW: 5120, canvasH: 2880, cache });
  drawBoardSurface(mainCtx, { background: 'white-dot', view: { s: 2, tx: -300, ty: -200 }, dpr: 2, docSize: { w: 2560, h: 1440 }, canvasW: 5120, canvasH: 2880, cache });
  drawBoardSurface(mainCtx, { background: 'white-dot', view: { s: 1, tx: 0, ty: 0 }, dpr: 2, docSize: { w: 2560, h: 1440 }, canvasW: 5120, canvasH: 2880, cache });
  assert.equal(evicted.length, 0, '5K 1x↔확대 왕복에서 캐시 퇴출이 0이어야 한다');
  assert.equal(built.length, 1, 'base 서피스 1장만 생성되어야 한다');
});

test('A-04: 도트 칠판은 DOMMatrix·createPattern 지원 시 ellipse 반복 대신 단일 fillRect 타일 패턴으로 그린다', () => {
  const prevDomMatrix = globalThis.DOMMatrix;
  // @ts-ignore
  globalThis.DOMMatrix = class FakeDOMMatrix {
    translate() { return this; }
    scale() { return this; }
  };
  try {
    let mainEllipse = 0;
    let mainFillRect = 0;
    let tileCreatePattern = 0;
    const tileCtx = {
      clearRect() {},
      beginPath() {},
      ellipse() {},
      fill() {},
      fillStyle: '',
    };
    const fakeMainCtx = {
      setTransform() {},
      fillRect() { mainFillRect++; },
      strokeRect() {},
      beginPath() {},
      moveTo() {},
      lineTo() {},
      ellipse() { mainEllipse++; },
      fill() {},
      stroke() {},
      save() {},
      restore() {},
      drawImage() {},
      createPattern() {
        tileCreatePattern++;
        return { setTransform() {} };
      },
      fillStyle: '',
      strokeStyle: '',
      lineWidth: 1,
      globalAlpha: 1,
      globalCompositeOperation: 'source-over',
    };
    const cache = new BoardSurfaceCache({
      createCanvas(w, h) {
        return { width: w, height: h, getContext: () => (w < 200 ? tileCtx : fakeMainCtx) };
      },
    });
    drawBoardSurface(fakeMainCtx, {
      background: 'white-dot',
      view: { s: 2, tx: -100, ty: -80 },
      dpr: 1,
      docSize: { w: 1920, h: 1080 },
      canvasW: 1920,
      canvasH: 1080,
      cache,
    });
    assert.equal(mainEllipse, 0, '메인 컨텍스트에 ellipse 수천 회 호출 금지');
    assert.ok(tileCreatePattern >= 1, 'createPattern 사용');
    assert.ok(mainFillRect >= 1, '단일 fillRect로 도트 패턴 채움');
  } finally {
    globalThis.DOMMatrix = prevDomMatrix;
  }
});
