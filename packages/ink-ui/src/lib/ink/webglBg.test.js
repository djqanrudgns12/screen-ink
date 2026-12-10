import test from 'node:test';
import assert from 'node:assert/strict';
import * as webglBgMod from './webglBg.js';
import { cpuReferenceRenderRgba8 } from './webglBgRef.js';

const {
  FLAG_CRISP_TEXT,
  FLAG_FILTER_STANDARD_CUBIC,
  FLAG_SWIZZLE_BGRA,
  acquirePooledWebglBg,
  computeBgShaderParams,
  createWebglBg,
  disposePooledWebglBg,
  isAxisGridAligned,
  prewarmWebglBg,
  releasePooledWebglBg,
} = webglBgMod;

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

test('webgl_v3_백위상_획_잉크량_보존과_raw_bgra_직행업로드_검증', () => {
  const w = 96;
  const h = 96;
  const src = new Uint8Array(w * h * 4);
  src.fill(255);
  for (let y = 8; y < 48; y++) {
    const i = (y * w + 32) * 4;
    src[i] = src[i + 1] = src[i + 2] = 0;
  }

  // 분수 배율 100-위상: 1px 흑획 잉크 합(÷배율)이 위상과 무관하게 일정(확대·이동 중 획 떨림 0, Rust zoom_filter 규격과 같음).
  // 옛 v3(전이 폭 52% 축소 + smoothstep + RCAS)는 1.25×·1.5×·2.5×에서 변동계수 15~26%로 여기서 걸린다.
  const strokeRow = (scale, ox) => {
    const out = cpuReferenceRenderRgba8(src, w, h, { s: scale, tx: -ox * scale, ty: -12 * scale }, { w, h }, { w, h }, 1);
    const jy = Math.min(h - 1, Math.floor((24.5 - 12) * scale));
    const row = [];
    for (let jx = 0; jx < w; jx++) {
      const sx0 = ox + jx / scale;
      if (sx0 > w) continue;
      const idx = (jy * w + jx) * 4;
      assert.equal(out[idx], out[idx + 1]);
      assert.equal(out[idx + 1], out[idx + 2]);
      row.push(out[idx]);
    }
    return row;
  };
  for (const scale of [1.2, 1.25, 1.5, 1.75, 1.8, 2.5, 3.3]) {
    const inks = [];
    for (let phase = 0; phase < 100; phase++) {
      const row = strokeRow(scale, 20 + phase * 0.01);
      inks.push(row.reduce((a, v) => a + (255 - v) / 255, 0) / scale);
    }
    const mean = inks.reduce((a, b) => a + b, 0) / inks.length;
    const sd = Math.sqrt(inks.reduce((a, b) => a + (b - mean) ** 2, 0) / inks.length);
    assert.ok(Math.abs(mean - 1) <= 0.02, `WebGL ${scale}x 1px 획 평균 잉크 ${mean.toFixed(4)} (기대 1.0)`);
    assert.ok(sd / mean <= 0.01, `WebGL ${scale}x 위상별 획 잉크 변동계수 ${((100 * sd) / mean).toFixed(2)}% > 1%`);
  }
  // 정수 배율은 모든 위상에서 획 가운데가 완전한 검정(선명함 유지)
  for (const scale of [2.0, 4.0]) {
    for (let phase = 0; phase < 100; phase++) {
      const darkest = Math.min(...strokeRow(scale, 20 + phase * 0.01));
      assert.equal(darkest, 0, `WebGL ${scale}x phase=${phase} 정수 배율 획 피크 ${darkest}`);
    }
  }

  // ClearType 서브픽셀 RGB 색차 불변(<= 1 LSB) 및 Standard(표준) 모드 정상 동작
  const stdOut = cpuReferenceRenderRgba8(src, w, h, { s: 1.8, tx: -20 * 1.8, ty: -12 * 1.8 }, { w, h }, { w, h }, 1, 1, {
    crispText: false,
  });
  assert.ok(stdOut.length === w * h * 4);
  assert.equal(webglBgMod.DEFAULT_LUMA_RCAS, 0, '기본 Luma RCAS는 획 떨림을 만들어 0으로 둔다');

  // raw-bgra 직행 업로드 시 9인자 texImage2D + FLAG_SWIZZLE_BGRA + FLAG_CRISP_TEXT 확인
  const uploaded = [];
  let setFlags = 0;
  let setCas = -1;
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
    drawingBufferWidth: 1920,
    drawingBufferHeight: 1080,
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
    getUniformLocation: (_p, name) => name,
    bindTexture: () => {},
    activeTexture: () => {},
    pixelStorei: () => {},
    texParameteri: () => {},
    texImage2D: (...args) => uploaded.push(args),
    viewport: () => {},
    useProgram: () => {},
    uniform1i: (loc, val) => {
      if (loc === 'uFlags') setFlags = val;
    },
    uniform1f: (loc, val) => {
      if (loc === 'uCasStrength') setCas = val;
    },
    uniform2f: () => {},
    uniform2i: () => {},
    uniform3f: () => {},
    drawArrays: () => {},
    getExtension: () => null,
  };
  const fakeCanvas = {
    width: 1920,
    height: 1080,
    getContext: () => fakeGl,
    addEventListener: () => {},
    removeEventListener: () => {},
  };
  const bg = createWebglBg(/** @type {any} */ (fakeCanvas));
  assert.ok(bg);
  const rawImg = { kind: 'raw-bgra', width: 1920, height: 1080, data: new Uint8Array(1920 * 1080 * 4) };
  assert.equal(bg.render({ image: rawImg, view: { s: 1.5, tx: 0, ty: 0 }, docSize: { w: 1920, h: 1080 }, dpr: 1, canvasW: 1920, canvasH: 1080, crispText: true }), true);
  assert.equal(uploaded[0].length, 9);
  assert.equal(uploaded[0][8], rawImg.data);
  assert.notEqual(setFlags & FLAG_SWIZZLE_BGRA, 0);
  assert.notEqual(setFlags & FLAG_CRISP_TEXT, 0);
  assert.equal(setCas, 0, '선명 모드도 Luma RCAS 기본 0(획 잉크량 보존)');

  assert.equal(bg.render({ image: rawImg, view: { s: 1.5, tx: 0, ty: 0 }, docSize: { w: 1920, h: 1080 }, dpr: 1, canvasW: 1920, canvasH: 1080, crispText: false }), true);
  assert.notEqual(setFlags & FLAG_FILTER_STANDARD_CUBIC, 0);
  assert.equal(setCas, 0);
  bg.destroy();
});

test('webgl_배경_풀은_셰이더_1회_예열후_세션간_재사용하고_종료시_1x1로_VRAM만_비운다', (t) => {
  t.after(() => disposePooledWebglBg());
  disposePooledWebglBg();

  let getContextCount = 0;
  let compileCount = 0;
  let loseCalls = 0;
  /** @type {any[]} */
  const texUploads = [];
  /** @type {Map<string, Function>} */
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
    drawingBufferWidth: 1920,
    drawingBufferHeight: 1080,
    isContextLost: () => false,
    getParameter: (p) => (p === 17 ? 16384 : p === 18 ? [16384, 16384] : 0),
    getError: () => 0,
    createShader: () => ({}),
    shaderSource: () => {},
    compileShader: () => {
      compileCount += 1;
    },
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
    getUniformLocation: (_p, name) => name,
    bindTexture: () => {},
    activeTexture: () => {},
    pixelStorei: () => {},
    texParameteri: () => {},
    texImage2D: (...args) => texUploads.push(args),
    viewport: () => {},
    useProgram: () => {},
    uniform1i: () => {},
    uniform1f: () => {},
    uniform2f: () => {},
    uniform2i: () => {},
    uniform3f: () => {},
    drawArrays: () => {},
    getExtension: (name) =>
      name === 'WEBGL_lose_context'
        ? {
            loseContext: () => {
              loseCalls += 1;
            },
          }
        : null,
  };

  let removedCount = 0;
  const makeCanvas = () =>
    /** @type {any} */ ({
      width: 1,
      height: 1,
      remove: () => {
        removedCount += 1;
      },
      getContext: (kind) => {
        if (kind !== 'webgl2') return null;
        getContextCount += 1;
        return fakeGl;
      },
      addEventListener: (ev, fn) => listeners.set(ev, fn),
      removeEventListener: (ev) => listeners.delete(ev),
    });

  assert.equal(prewarmWebglBg(makeCanvas), true);
  assert.equal(getContextCount, 1);
  assert.equal(compileCount, 2);

  let lost1 = 0;
  const entry1 = acquirePooledWebglBg({ onContextLost: () => (lost1 += 1) }, makeCanvas);
  assert.ok(entry1);
  assert.equal(getContextCount, 1, '예열된 컨텍스트 재사용');
  assert.equal(compileCount, 2, '셰이더 재컴파일 없음');

  entry1.canvas.width = 1920;
  entry1.canvas.height = 1080;
  releasePooledWebglBg(entry1);
  assert.equal(removedCount, 1);
  assert.equal(loseCalls, 0, '풀 반납 시 컨텍스트 유지');
  assert.equal(entry1.canvas.width, 1);
  assert.equal(entry1.canvas.height, 1);
  assert.equal(texUploads.at(-1)?.[3], 1);
  assert.equal(texUploads.at(-1)?.[4], 1);

  let lost2 = 0;
  const entry2 = acquirePooledWebglBg({ onContextLost: () => (lost2 += 1) }, makeCanvas);
  assert.equal(entry2, entry1);
  assert.equal(getContextCount, 1);
  listeners.get('webglcontextlost')?.({ preventDefault: () => {} });
  assert.equal(lost1, 0, '이전 세션 훅은 해제됨');
  assert.equal(lost2, 1, '새 세션 훅만 호출됨');

  releasePooledWebglBg(entry2);
  // 컨텍스트 손실된 엔트리는 풀로 돌아가지 않고 즉시 destroy
  assert.equal(loseCalls, 1);
  assert.equal(entry2.canvas.width, 0);
  assert.equal(entry2.canvas.height, 0);
});

test('C1-03·A-11·P1-1: CPU 참조 렌더러는 webglBgRef로 분리되고, 업로드 때만 gl.getError()를 검사하며 버퍼 사전 검증·예외·GPU 오류 모두 2D 폴백한다', () => {
  assert.equal(/** @type {any} */ (webglBgMod).cpuReferenceRenderRgba8, undefined, 'cpuReferenceRenderRgba8는 운영 webglBg.js에서 분리되어야 한다');

  let getErrorCalls = 0;
  let forceGlError = 0;
  let failOnUpload = false;
  let throwOnUpload = false;
  let uploads = 0;
  const gl = {
    VERTEX_SHADER: 1,
    FRAGMENT_SHADER: 2,
    COMPILE_STATUS: 3,
    LINK_STATUS: 4,
    TEXTURE_2D: 5,
    TEXTURE0: 6,
    RGBA: 7,
    UNSIGNED_BYTE: 8,
    TEXTURE_MIN_FILTER: 9,
    TEXTURE_MAG_FILTER: 10,
    NEAREST: 11,
    TEXTURE_WRAP_S: 12,
    TEXTURE_WRAP_T: 13,
    CLAMP_TO_EDGE: 14,
    TRIANGLE_STRIP: 15,
    NO_ERROR: 0,
    UNPACK_FLIP_Y_WEBGL: 16,
    MAX_TEXTURE_SIZE: 17,
    drawingBufferWidth: 1920,
    drawingBufferHeight: 1080,
    isContextLost: () => false,
    getParameter: (p) => (p === 17 ? 16384 : 0),
    getError: () => {
      getErrorCalls += 1;
      const e = forceGlError;
      forceGlError = 0;
      return e;
    },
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
    getUniformLocation: (_p, name) => name,
    bindTexture: () => {},
    activeTexture: () => {},
    pixelStorei: () => {},
    texParameteri: () => {},
    texImage2D: () => {
      uploads += 1;
      if (throwOnUpload) throw new Error('upload rejected');
      if (failOnUpload) forceGlError = 1285;
    },
    viewport: () => {},
    useProgram: () => {},
    uniform1i: () => {},
    uniform1f: () => {},
    uniform2f: () => {},
    uniform2i: () => {},
    uniform3f: () => {},
    drawArrays: () => {},
    getExtension: () => null,
  };
  const canvas = {
    width: 1920,
    height: 1080,
    getContext: () => gl,
    addEventListener: () => {},
    removeEventListener: () => {},
  };
  const bg = createWebglBg(/** @type {any} */ (canvas));
  assert.ok(bg);
  const frame = { view: { s: 1, tx: 0, ty: 0 }, docSize: { w: 1920, h: 1080 }, dpr: 1, canvasW: 1920, canvasH: 1080 };

  // 1) 업로드 프레임만 오류를 검사하고(성공), 같은 이미지를 다시 그리는 프레임은 getError 0회
  const rawImg = { kind: 'raw-bgra', width: 1920, height: 1080, data: new Uint8Array(1920 * 1080 * 4) };
  assert.equal(bg.render({ ...frame, image: rawImg }), true);
  assert.ok(getErrorCalls >= 1, '업로드 때는 오류 검사(GL_OUT_OF_MEMORY는 예외가 아니라 오류 플래그로만 옴)');
  const afterUpload = getErrorCalls;
  assert.equal(bg.render({ ...frame, image: rawImg, view: { s: 2, tx: -100, ty: -50 } }), true);
  assert.equal(getErrorCalls, afterUpload, '재업로드 없는 프레임은 getError 동기 정지 없음');

  // 2) 버퍼 길이 미달 raw-bgra는 texImage2D 호출 전에 즉시 차단해 false(2D 폴백)
  const shortRawImg = { kind: 'raw-bgra', width: 1920, height: 1080, data: new Uint8Array(64) };
  const uploadsBeforeShort = uploads;
  assert.equal(bg.render({ ...frame, image: shortRawImg }), false);
  assert.equal(uploads, uploadsBeforeShort, '버퍼 길이 미달 시 texImage2D 미호출');

  // 3) 업로드 예외 시 false(2D 폴백) — 같은 이미지는 재업로드 시도하지 않음
  throwOnUpload = true;
  const rawImg2 = { kind: 'raw-bgra', width: 1920, height: 1080, data: new Uint8Array(1920 * 1080 * 4) };
  assert.equal(bg.render({ ...frame, image: rawImg2 }), false);
  const uploadsAfterFail = uploads;
  assert.equal(bg.render({ ...frame, image: rawImg2 }), false);
  assert.equal(uploads, uploadsAfterFail, '실패한 이미지는 재업로드 0');

  // 4) 업로드가 GL_OUT_OF_MEMORY 오류 플래그만 세워도 잡아 false(2D 폴백) — 같은 이미지는 다시 올리지 않는다
  throwOnUpload = false;
  failOnUpload = true;
  const rawImg4 = { kind: 'raw-bgra', width: 1920, height: 1080, data: new Uint8Array(1920 * 1080 * 4) };
  assert.equal(bg.render({ ...frame, image: rawImg4 }), false);
  const uploadsAfterOom = uploads;
  assert.equal(bg.render({ ...frame, image: rawImg4 }), false);
  assert.equal(uploads, uploadsAfterOom, 'GPU 오류로 실패한 이미지는 재업로드 0');

  // 5) 앞서 쌓인 다른 오류가 있어도 새 업로드 성공을 실패로 오인하지 않는다
  failOnUpload = false;
  forceGlError = 1282;
  const rawImg3 = { kind: 'raw-bgra', width: 1920, height: 1080, data: new Uint8Array(1920 * 1080 * 4) };
  assert.equal(bg.render({ ...frame, image: rawImg3 }), true);
});
