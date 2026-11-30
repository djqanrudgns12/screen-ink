import test from 'node:test';
import assert from 'node:assert/strict';
import { computeBgShaderParams, cpuReferenceRenderRgba8, createWebglBg, isAxisGridAligned } from './webglBg.js';

test('webgl_배경_파라미터_1배율_패스스루_및_배율변경_좌표매핑', () => {
  const doc = { w: 1920, h: 1080 };
  const tex = { w: 2880, h: 1620 };
  const out = { w: 2880, h: 1620 };

  const id = computeBgShaderParams({ s: 1, tx: 0, ty: 0 }, doc, tex, out, 1.5);
  assert.equal(id.passthrough, true, '1× 원점0 동일해상도면 무손실 패스스루');
  assert.ok(Math.abs(id.stepX - 1) < 1e-6 && Math.abs(id.stepY - 1) < 1e-6);

  // 해상도 불일치면 passthrough off
  const mismatch = computeBgShaderParams({ s: 1, tx: 0, ty: 0 }, doc, tex, { w: 1920, h: 1080 }, 1.0);
  assert.equal(mismatch.passthrough, false);

  // 3840 -> 3839: 우측 오차 약 0.99987 px -> passthrough off
  assert.equal(isAxisGridAligned(0, 3840 / 3839, 3839, 3840), null);
  assert.equal(isAxisGridAligned(0.5, 1, 100, 100), null);
  assert.equal(isAxisGridAligned(12.0001, 1, 100, 200), 12);

  // 2× 확대 + (-300, -150) 이동: step은 절반(0.5), 원점은 (150 * 1.5, 75 * 1.5)
  const zoomed = computeBgShaderParams({ s: 2, tx: -300, ty: -150 }, doc, tex, out, 1.5);
  assert.equal(zoomed.passthrough, false);
  assert.ok(Math.abs(zoomed.stepX - 0.5) < 1e-6);
  assert.ok(Math.abs(zoomed.stepY - 0.5) < 1e-6);
  assert.ok(Math.abs(zoomed.originX - 225) < 1e-6);
  assert.ok(Math.abs(zoomed.originY - 112.5) < 1e-6);

  // 비균일 축별 dprX / dprY(devicePixelContentBoxSize 반영)
  const nonUniform = computeBgShaderParams({ s: 1, tx: 0, ty: 0 }, doc, tex, { w: 2881, h: 1620 }, 2881 / 1920, 1620 / 1080);
  assert.equal(nonUniform.passthrough, false);
  assert.ok(Math.abs(nonUniform.stepX - 2880 / 2881) < 1e-6);
  assert.ok(Math.abs(nonUniform.stepY - 1) < 1e-6);
});

test('webgl_v2_CPU참조_1배율_0LSB_및_고배율_1px획_보존_및_4대3_축소', () => {
  const w = 64;
  const h = 64;
  const src = new Uint8Array(w * h * 4);
  for (let y = 0; y < h; y++) {
    for (let x = 0; x < w; x++) {
      const i = (y * w + x) * 4;
      let r = 210;
      let g = 210;
      let b = 210;
      if ((x + y) % 2 === 0 && x < 16 && y < 16) r = g = b = 20;
      if (x === 20 && y >= 4 && y < 28) r = g = b = 10;
      if (x === 0 && y === 0) [r, g, b] = [255, 0, 0];
      src[i] = r;
      src[i + 1] = g;
      src[i + 2] = b;
      src[i + 3] = 255;
    }
  }
  // 1× 동일 해상도 0-LSB
  const idOut = cpuReferenceRenderRgba8(src, w, h, { s: 1, tx: 0, ty: 0 }, { w, h }, { w, h }, 1);
  assert.deepEqual(idOut, src);

  // 4× Sharp-Bilinear: 무채색 1px 획 중심 원색(10) 보존 및 오버슈트 0
  const zOut = cpuReferenceRenderRgba8(src, w, h, { s: 4, tx: -16 * 4, ty: -6 * 4 }, { w, h }, { w, h }, 1);
  const jy = Math.min(h - 1, Math.floor((10.5 - 6) * 4));
  let minV = 255;
  for (let jx = 0; jx < w; jx++) {
    const idx = (jy * w + jx) * 4;
    const sx0 = 16 + jx * 0.25;
    if (sx0 > w) continue;
    assert.equal(zOut[idx], zOut[idx + 1]);
    assert.equal(zOut[idx + 1], zOut[idx + 2]);
    assert.ok(zOut[idx] >= 10 && zOut[idx] <= 210);
    minV = Math.min(minV, zOut[idx]);
  }
  assert.equal(minV, 10);

  // 4/3 다운스케일(16 -> 12): 면적 평균 안정화
  const downOut = cpuReferenceRenderRgba8(src, w, h, { s: 1, tx: 0, ty: 0 }, { w: 48, h: 48 }, { w: 48, h: 48 }, 0.75);
  const mid = (6 * 48 + 6) * 4;
  assert.ok(downOut[mid] > 40 && downOut[mid] < 190);
});

test('webgl_실패이미지_재업로드차단_및_drawingBufferWidth_반영', () => {
  let texImageCalls = 0;
  let lastVp = null;
  let loseCalls = 0;
  const listeners = new Map();
  const fakeGl = {
    VERTEX_SHADER: 1,
    FRAGMENT_SHADER: 2,
    COMPILE_STATUS: 3,
    LINK_STATUS: 4,
    TEXTURE_2D: 5,
    TEXTURE0: 13,
    TRIANGLES: 14,
    RGBA: 15,
    UNSIGNED_BYTE: 16,
    MAX_TEXTURE_SIZE: 17,
    MAX_VIEWPORT_DIMS: 18,
    NO_ERROR: 0,
    UNPACK_FLIP_Y_WEBGL: 6,
    TEXTURE_MIN_FILTER: 7,
    TEXTURE_MAG_FILTER: 8,
    TEXTURE_WRAP_S: 9,
    TEXTURE_WRAP_T: 10,
    NEAREST: 11,
    CLAMP_TO_EDGE: 12,
    drawingBufferWidth: 1600,
    drawingBufferHeight: 900,
    isContextLost: () => false,
    getParameter: (p) => (p === 17 ? 16384 : p === 18 ? [16384, 16384] : 0),
    getError: () => 0,
    createShader: () => ({}),
    shaderSource: () => {},
    compileShader: () => {},
    getShaderParameter: () => true,
    deleteShader: () => {},
    createProgram: () => ({}),
    attachShader: () => {},
    linkProgram: () => {},
    getProgramParameter: () => true,
    deleteProgram: () => {},
    createVertexArray: () => ({}),
    deleteVertexArray: () => {},
    bindVertexArray: () => {},
    createTexture: () => ({}),
    deleteTexture: () => {},
    getUniformLocation: () => ({}),
    bindTexture: () => {},
    activeTexture: () => {},
    pixelStorei: () => {},
    texParameteri: () => {},
    texImage2D: () => {
      texImageCalls += 1;
      if (texImageCalls === 1) throw new Error('tainted');
    },
    viewport: (...a) => {
      lastVp = a;
    },
    useProgram: () => {},
    uniform1i: () => {},
    uniform1f: () => {},
    uniform2f: () => {},
    uniform2i: () => {},
    uniform3f: () => {},
    drawArrays: () => {},
    getExtension: (name) => (name === 'WEBGL_lose_context' ? { loseContext: () => { loseCalls += 1; } } : null),
  };
  const fakeCanvas = {
    width: 1920,
    height: 1080,
    getContext: (kind) => (kind === 'webgl2' ? fakeGl : null),
    addEventListener: (ev, fn) => listeners.set(ev, fn),
    removeEventListener: (ev) => listeners.delete(ev),
  };
  const bg = createWebglBg(/** @type {any} */ (fakeCanvas));
  assert.ok(bg);
  const badImg = { width: 100, height: 100 };
  assert.equal(bg.render({ image: /** @type {any} */ (badImg), view: { s: 1, tx: 0, ty: 0 }, docSize: { w: 100, h: 100 }, dpr: 1, canvasW: 1920, canvasH: 1080 }), false);
  // 같은 실패 이미지는 재업로드 시도하지 않음
  assert.equal(bg.render({ image: /** @type {any} */ (badImg), view: { s: 2, tx: 0, ty: 0 }, docSize: { w: 100, h: 100 }, dpr: 1, canvasW: 1920, canvasH: 1080 }), false);
  assert.equal(texImageCalls, 1);

  const okImg = { width: 1600, height: 900 };
  assert.equal(bg.render({ image: /** @type {any} */ (okImg), view: { s: 1, tx: 0, ty: 0 }, docSize: { w: 1600, h: 900 }, dpr: 1, canvasW: 1920, canvasH: 1080 }), true);
  assert.deepEqual(lastVp, [0, 0, 1600, 900]);
  bg.destroy();
  assert.equal(loseCalls, 1);
});

test('webgl_배경_destroy는_WEBGL_lose_context와_캔버스_0x0을_해제한다', () => {
  let loseCalls = 0;
  let deleted = { tex: 0, vao: 0, prog: 0 };
  for (let i = 0; i < 20; i++) {
    const listeners = new Map();
    const fakeGl = {
      VERTEX_SHADER: 1,
      FRAGMENT_SHADER: 2,
      COMPILE_STATUS: 3,
      LINK_STATUS: 4,
      TEXTURE_2D: 5,
      UNPACK_FLIP_Y_WEBGL: 6,
      TEXTURE_MIN_FILTER: 7,
      TEXTURE_MAG_FILTER: 8,
      TEXTURE_WRAP_S: 9,
      TEXTURE_WRAP_T: 10,
      NEAREST: 11,
      CLAMP_TO_EDGE: 12,
      isContextLost: () => false,
      createShader: () => ({}),
      shaderSource: () => {},
      compileShader: () => {},
      getShaderParameter: () => true,
      deleteShader: () => {},
      createProgram: () => ({}),
      attachShader: () => {},
      linkProgram: () => {},
      getProgramParameter: () => true,
      deleteProgram: () => { deleted.prog += 1; },
      createVertexArray: () => ({}),
      deleteVertexArray: () => { deleted.vao += 1; },
      createTexture: () => ({}),
      deleteTexture: () => { deleted.tex += 1; },
      getUniformLocation: () => ({}),
      bindTexture: () => {},
      pixelStorei: () => {},
      texParameteri: () => {},
      getExtension: (name) => (name === 'WEBGL_lose_context' ? { loseContext: () => { loseCalls += 1; } } : null),
    };
    const fakeCanvas = {
      width: 1920,
      height: 1080,
      getContext: (kind) => (kind === 'webgl2' ? fakeGl : null),
      addEventListener: (ev, fn) => listeners.set(ev, fn),
      removeEventListener: (ev) => listeners.delete(ev),
    };
    const bg = createWebglBg(/** @type {any} */ (fakeCanvas));
    assert.ok(bg);
    bg.destroy();
    assert.equal(fakeCanvas.width, 0);
    assert.equal(fakeCanvas.height, 0);
    assert.equal(listeners.size, 0);
  }
  assert.equal(loseCalls, 20);
  assert.deepEqual(deleted, { tex: 20, vao: 20, prog: 20 });
});
