// 고화질 Alt+1 판서 배경 렌더러(WebGL2 Shader v2: 1× 양끝 격자 패스스루 + 1패스 Sharp-Bilinear + 축별 면적 축소).
// 순수 계산(`computeBgShaderParams`, `cpuReferenceSampleRgba8`)은 Node 단위 테스트에서도 검증 가능하도록 DOM 의존성 없이 분리한다.

export const PASSTHROUGH_EPS = 1e-3;
export const AREA_GAMMA_BLEND_HI = 1.25;
export const FLAG_SWIZZLE_BGRA = 1 << 1;

/**
 * 한 축에서 출력 픽셀 격자가 정수 오프셋 `k`의 원본 픽셀 격자와 0-LSB로 일치하는지 검사한다.
 * 양 끝 출력 인덱스 j ∈ {0, outLen - 1} 모두에서 |(origin - k) + (j + 0.5)*(step - 1)| <= eps 여야 한다.
 * @param {number} origin
 * @param {number} step
 * @param {number} outLen
 * @param {number} texLen
 * @param {number} [eps]
 * @returns {number | null}
 */
export function isAxisGridAligned(origin, step, outLen, texLen, eps = PASSTHROUGH_EPS) {
  if (!(outLen > 0 && texLen > 0 && Number.isFinite(origin) && Number.isFinite(step) && step > 0)) return null;
  const k = Math.round(origin);
  if (k < 0 || k + outLen > texLen) return null;
  const e0 = Math.abs((origin - k) + 0.5 * (step - 1));
  const lastJ = outLen - 1 + 0.5;
  const e1 = Math.abs((origin - k) + lastJ * (step - 1));
  return e0 <= eps && e1 <= eps ? k : null;
}

/**
 * 현재 뷰·문서·텍스처·출력 크기에서 배경 셰이더 파라미터를 계산한다.
 * @param {{ s: number, tx: number, ty: number }} view
 * @param {{ w: number, h: number }} docSize
 * @param {{ w: number, h: number }} texSize
 * @param {{ w: number, h: number }} outSize
 * @param {number} dprX
 * @param {number} [dprY]
 */
export function computeBgShaderParams(view, docSize, texSize, outSize, dprX, dprY = dprX) {
  const s = Number.isFinite(view?.s) && view.s > 0 ? view.s : 1;
  const tx = Number.isFinite(view?.tx) ? view.tx : 0;
  const ty = Number.isFinite(view?.ty) ? view.ty : 0;
  const docW = Math.max(1, docSize?.w || 1);
  const docH = Math.max(1, docSize?.h || 1);
  const texW = Math.max(1, texSize?.w || 1);
  const texH = Math.max(1, texSize?.h || 1);
  const outW = Math.max(1, outSize?.w || 1);
  const outH = Math.max(1, outSize?.h || 1);
  const effDprX = Number.isFinite(dprX) && dprX > 0 ? dprX : 1;
  const effDprY = Number.isFinite(dprY) && dprY > 0 ? dprY : effDprX;

  const scaleX = texW / docW;
  const scaleY = texH / docH;
  const stepX = scaleX / (effDprX * s);
  const stepY = scaleY / (effDprY * s);
  const originX = (-tx / s) * scaleX;
  const originY = (-ty / s) * scaleY;

  const kx = isAxisGridAligned(originX, stepX, outW, texW, PASSTHROUGH_EPS);
  const ky = isAxisGridAligned(originY, stepY, outH, texH, PASSTHROUGH_EPS);
  const passthrough = kx !== null && ky !== null;

  return {
    originX,
    originY,
    stepX,
    stepY,
    passthrough,
    passthroughKx: kx ?? 0,
    passthroughKy: ky ?? 0,
  };
}

const FRAME_PLACEHOLDER_RGB = [0x2a / 255, 0x2b / 255, 0x2e / 255];

const VERT_SRC = `#version 300 es
precision highp float;
const vec2 POS[3] = vec2[3](vec2(-1.0, -1.0), vec2(3.0, -1.0), vec2(-1.0, 3.0));
void main() {
  gl_Position = vec4(POS[gl_VertexID], 0.0, 1.0);
}
`;

const FRAG_SRC = `#version 300 es
precision highp float;
uniform sampler2D uTex;
uniform vec2 uOrigin;
uniform vec2 uStep;
uniform vec2 uTexSize;
uniform vec2 uOutSize;
uniform int uPassthrough;
uniform ivec2 uPassthroughK;
uniform int uFlags;
uniform float uCasStrength;
uniform vec3 uPlaceholder;
out vec4 fragColor;

vec3 loadPx(ivec2 p, ivec2 maxP) {
  vec3 c = texelFetch(uTex, clamp(p, ivec2(0), maxP), 0).rgb;
  return (uFlags & 2) != 0 ? c.bgr : c;
}

float srgbToLin(float c) {
  float x = clamp(c, 0.0, 1.0);
  return x <= 0.04045 ? x / 12.92 : pow((x + 0.055) / 1.055, 2.4);
}

vec3 srgbToLin3(vec3 c) {
  return vec3(srgbToLin(c.r), srgbToLin(c.g), srgbToLin(c.b));
}

float linToSrgb(float c) {
  float x = clamp(c, 0.0, 1.0);
  return x <= 0.0031308 ? x * 12.92 : 1.055 * pow(x, 1.0 / 2.4) - 0.055;
}

vec3 linToSrgb3(vec3 c) {
  return vec3(linToSrgb(c.r), linToSrgb(c.g), linToSrgb(c.b));
}

void axisTaps(float origin, float d, float j, out int i0, out int count, out float w[16]) {
  for (int k = 0; k < 16; k++) w[k] = 0.0;
  if (d <= 1.0) {
    float t = origin + (j + 0.5) * d - 0.5;
    i0 = int(floor(t));
    float f = t - float(i0);
    float u = clamp((f - 0.5) / max(d, 1e-6) + 0.5, 0.0, 1.0);
    count = 2;
    w[0] = 1.0 - u;
    w[1] = u;
  } else {
    float a = origin + j * d;
    float b = origin + (j + 1.0) * d;
    i0 = int(floor(a));
    int i1 = max(i0, int(ceil(b)) - 1);
    count = min(16, i1 - i0 + 1);
    float sum = 0.0;
    for (int k = 0; k < 16; k++) {
      if (k >= count) break;
      float fi = float(i0 + k);
      float ov = max(0.0, min(b, fi + 1.0) - max(a, fi));
      w[k] = ov;
      sum += ov;
    }
    if (sum > 0.0) {
      for (int k = 0; k < 16; k++) {
        if (k >= count) break;
        w[k] /= sum;
      }
    } else {
      count = 1;
      w[0] = 1.0;
    }
  }
}

void main() {
  ivec2 maxP = ivec2(uTexSize) - ivec2(1, 1);
  vec2 outPx = vec2(floor(gl_FragCoord.x), floor(uOutSize.y - gl_FragCoord.y));
  if (uPassthrough != 0) {
    fragColor = vec4(loadPx(ivec2(outPx) + uPassthroughK, maxP), 1.0);
    return;
  }
  vec2 sx0 = uOrigin + outPx * uStep;
  vec2 sx1 = sx0 + uStep;
  if (sx1.x < 0.0 || sx1.y < 0.0 || sx0.x > uTexSize.x || sx0.y > uTexSize.y) {
    fragColor = vec4(uPlaceholder, 1.0);
    return;
  }

  if (uStep.x <= 1.0 && uStep.y <= 1.0) {
    vec2 t = uOrigin + (outPx + 0.5) * uStep - 0.5;
    ivec2 b = ivec2(floor(t));
    vec2 f = t - vec2(b);
    vec2 u = clamp((f - 0.5) / max(uStep, vec2(1e-6)) + 0.5, 0.0, 1.0);
    vec3 c00 = loadPx(b, maxP);
    vec3 c10 = loadPx(b + ivec2(1, 0), maxP);
    vec3 c01 = loadPx(b + ivec2(0, 1), maxP);
    vec3 c11 = loadPx(b + ivec2(1, 1), maxP);
    vec3 rgb = mix(mix(c00, c10, u.x), mix(c01, c11, u.x), u.y);
    fragColor = vec4(rgb, 1.0);
    return;
  }

  int ix0, nx, iy0, ny;
  float wx[16];
  float wy[16];
  axisTaps(uOrigin.x, uStep.x, outPx.x, ix0, nx, wx);
  axisTaps(uOrigin.y, uStep.y, outPx.y, iy0, ny, wy);
  float dMax = max(uStep.x, uStep.y);
  float linBlend = clamp((dMax - 1.0) / 0.25, 0.0, 1.0);
  vec3 srgbAcc = vec3(0.0);
  vec3 linAcc = vec3(0.0);
  for (int dy = 0; dy < 16; dy++) {
    if (dy >= ny) break;
    float wvy = wy[dy];
    if (wvy <= 0.0) continue;
    for (int dx = 0; dx < 16; dx++) {
      if (dx >= nx) break;
      float wv = wx[dx] * wvy;
      if (wv <= 0.0) continue;
      vec3 c = loadPx(ivec2(ix0 + dx, iy0 + dy), maxP);
      srgbAcc += c * wv;
      linAcc += srgbToLin3(c) * wv;
    }
  }
  vec3 outRgb = mix(srgbAcc, linToSrgb3(linAcc), linBlend);
  fragColor = vec4(outRgb, 1.0);
}
`;

/**
 * 순수 JS CPU 참조 샘플러(WebGL2 `FRAG_SRC` 및 Rust `ink_domain::zoom_filter`와 1:1 동일 수식).
 * Node 단위 테스트에서 GPU 없이 수학 동등성을 검증하는 데 사용한다.
 * @param {Uint8Array | Uint8ClampedArray} src
 * @param {number} texW
 * @param {number} texH
 * @param {{ s: number, tx: number, ty: number }} view
 * @param {{ w: number, h: number }} docSize
 * @param {{ w: number, h: number }} outSize
 * @param {number} dprX
 * @param {number} [dprY]
 * @returns {Uint8Array}
 */
export function cpuReferenceRenderRgba8(src, texW, texH, view, docSize, outSize, dprX, dprY = dprX) {
  const p = computeBgShaderParams(view, docSize, { w: texW, h: texH }, outSize, dprX, dprY);
  const outW = Math.max(1, outSize.w);
  const outH = Math.max(1, outSize.h);
  const maxX = texW - 1;
  const maxY = texH - 1;
  const out = new Uint8Array(outW * outH * 4);
  const clampI = (v, lo, hi) => (v < lo ? lo : v > hi ? hi : v);
  const load = (px, py) => {
    const cx = clampI(px, 0, maxX);
    const cy = clampI(py, 0, maxY);
    const i = (cy * texW + cx) * 4;
    return [src[i] / 255, src[i + 1] / 255, src[i + 2] / 255];
  };
  const srgbToLin = (c) => (c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4);
  const linToSrgb = (c) => (c <= 0.0031308 ? c * 12.92 : 1.055 * Math.max(0, Math.min(1, c)) ** (1 / 2.4) - 0.055);
  const axisTaps = (origin, d, j) => {
    if (d <= 1) {
      const t = origin + (j + 0.5) * d - 0.5;
      const i0 = Math.floor(t);
      const u = Math.max(0, Math.min(1, (t - i0 - 0.5) / Math.max(d, 1e-6) + 0.5));
      return [
        [i0, 1 - u],
        [i0 + 1, u],
      ];
    }
    const a = origin + j * d;
    const b = origin + (j + 1) * d;
    const i0 = Math.floor(a);
    const i1 = Math.max(i0, Math.ceil(b) - 1);
    const count = Math.min(16, i1 - i0 + 1);
    const taps = [];
    let sum = 0;
    for (let k = 0; k < count; k++) {
      const fi = i0 + k;
      const ov = Math.max(0, Math.min(b, fi + 1) - Math.max(a, fi));
      taps.push([fi, ov]);
      sum += ov;
    }
    if (sum > 0) {
      for (const tap of taps) tap[1] /= sum;
    } else {
      taps.length = 0;
      taps.push([i0, 1]);
    }
    return taps;
  };

  for (let jy = 0; jy < outH; jy++) {
    for (let jx = 0; jx < outW; jx++) {
      const dst = (jy * outW + jx) * 4;
      if (p.passthrough) {
        const c = load(jx + p.passthroughKx, jy + p.passthroughKy);
        out[dst] = Math.round(c[0] * 255);
        out[dst + 1] = Math.round(c[1] * 255);
        out[dst + 2] = Math.round(c[2] * 255);
        out[dst + 3] = 255;
        continue;
      }
      const sx0 = p.originX + jx * p.stepX;
      const sy0 = p.originY + jy * p.stepY;
      if (sx0 + p.stepX < 0 || sy0 + p.stepY < 0 || sx0 > texW || sy0 > texH) {
        out[dst] = 0x2a;
        out[dst + 1] = 0x2b;
        out[dst + 2] = 0x2e;
        out[dst + 3] = 255;
        continue;
      }
      const xt = axisTaps(p.originX, p.stepX, jx);
      const yt = axisTaps(p.originY, p.stepY, jy);
      const linBlend = Math.max(0, Math.min(1, (Math.max(p.stepX, p.stepY) - 1) / (AREA_GAMMA_BLEND_HI - 1)));
      const srgbAcc = [0, 0, 0];
      const linAcc = [0, 0, 0];
      for (const [iy, wy] of yt) {
        if (wy <= 0) continue;
        for (const [ix, wx] of xt) {
          const w = wx * wy;
          if (w <= 0) continue;
          const c = load(ix, iy);
          for (let ch = 0; ch < 3; ch++) {
            srgbAcc[ch] += c[ch] * w;
            linAcc[ch] += srgbToLin(c[ch]) * w;
          }
        }
      }
      for (let ch = 0; ch < 3; ch++) {
        const mixed = srgbAcc[ch] * (1 - linBlend) + linToSrgb(linAcc[ch]) * linBlend;
        out[dst + ch] = Math.max(0, Math.min(255, Math.round(mixed * 255)));
      }
      out[dst + 3] = 255;
    }
  }
  return out;
}

/** @param {WebGL2RenderingContext} gl @param {number} type @param {string} src */
function compileShader(gl, type, src) {
  const sh = gl.createShader(type);
  if (!sh) return null;
  gl.shaderSource(sh, src);
  gl.compileShader(sh);
  if (!gl.getShaderParameter(sh, gl.COMPILE_STATUS)) {
    gl.deleteShader(sh);
    return null;
  }
  return sh;
}

/** @param {any} img */
function imageSizeOf(img) {
  const w = img?.naturalWidth || img?.videoWidth || img?.width || 0;
  const h = img?.naturalHeight || img?.videoHeight || img?.height || 0;
  return { w, h };
}

/**
 * WebGL2 고화질 배경 렌더러를 만든다. 미지원이면 null을 반환한다.
 * @param {HTMLCanvasElement} canvas
 * @param {{ onContextLost?: () => void, onContextRestored?: () => void }} [hooks]
 */
export function createWebglBg(canvas, hooks = {}) {
  /** @type {WebGL2RenderingContext | null} */
  let gl = null;
  try {
    gl = canvas.getContext('webgl2', {
      alpha: false,
      antialias: false,
      depth: false,
      stencil: false,
      preserveDrawingBuffer: false,
      powerPreference: 'high-performance',
    });
  } catch {
    gl = null;
  }
  if (!gl) return null;

  /** @type {WebGLProgram | null} */
  let prog = null;
  /** @type {WebGLVertexArrayObject | null} */
  let vao = null;
  /** @type {WebGLTexture | null} */
  let tex = null;
  /** @type {Record<string, WebGLUniformLocation | null>} */
  let loc = {};
  /** @type {any} */
  let uploadedImage = null;
  let failedImages = new WeakSet();
  let texSize = { w: 0, h: 0 };
  let lost = false;

  function releaseGlObjects() {
    if (gl && !gl.isContextLost()) {
      if (tex) gl.deleteTexture(tex);
      if (vao) gl.deleteVertexArray(vao);
      if (prog) gl.deleteProgram(prog);
    }
    prog = null;
    vao = null;
    tex = null;
  }

  function initResources() {
    if (!gl || gl.isContextLost()) return false;
    const vs = compileShader(gl, gl.VERTEX_SHADER, VERT_SRC);
    const fs = compileShader(gl, gl.FRAGMENT_SHADER, FRAG_SRC);
    if (!vs || !fs) {
      if (vs) gl.deleteShader(vs);
      if (fs) gl.deleteShader(fs);
      return false;
    }
    const p = gl.createProgram();
    if (!p) {
      gl.deleteShader(vs);
      gl.deleteShader(fs);
      return false;
    }
    gl.attachShader(p, vs);
    gl.attachShader(p, fs);
    gl.linkProgram(p);
    gl.deleteShader(vs);
    gl.deleteShader(fs);
    if (!gl.getProgramParameter(p, gl.LINK_STATUS)) {
      gl.deleteProgram(p);
      return false;
    }
    prog = p;
    vao = gl.createVertexArray();
    tex = gl.createTexture();
    if (!vao || !tex) {
      releaseGlObjects();
      return false;
    }
    loc = {
      uTex: gl.getUniformLocation(p, 'uTex'),
      uOrigin: gl.getUniformLocation(p, 'uOrigin'),
      uStep: gl.getUniformLocation(p, 'uStep'),
      uTexSize: gl.getUniformLocation(p, 'uTexSize'),
      uOutSize: gl.getUniformLocation(p, 'uOutSize'),
      uPassthrough: gl.getUniformLocation(p, 'uPassthrough'),
      uPassthroughK: gl.getUniformLocation(p, 'uPassthroughK'),
      uFlags: gl.getUniformLocation(p, 'uFlags'),
      uCasStrength: gl.getUniformLocation(p, 'uCasStrength'),
      uPlaceholder: gl.getUniformLocation(p, 'uPlaceholder'),
    };
    gl.bindTexture(gl.TEXTURE_2D, tex);
    gl.pixelStorei(gl.UNPACK_FLIP_Y_WEBGL, false);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.NEAREST);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.NEAREST);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
    uploadedImage = null;
    texSize = { w: 0, h: 0 };
    return true;
  }

  if (!initResources()) {
    try {
      gl.getExtension('WEBGL_lose_context')?.loseContext();
    } catch {
      // 무시
    }
    return null;
  }

  /** @param {Event} e */
  function handleContextLost(e) {
    e.preventDefault();
    lost = true;
    uploadedImage = null;
    failedImages = new WeakSet();
    hooks.onContextLost?.();
  }

  function handleContextRestored() {
    lost = !initResources();
    if (!lost) hooks.onContextRestored?.();
  }

  canvas.addEventListener('webglcontextlost', handleContextLost);
  canvas.addEventListener('webglcontextrestored', handleContextRestored);

  /**
   * @param {{ image: CanvasImageSource | null, view: { s: number, tx: number, ty: number }, docSize: { w: number, h: number }, dpr: number, dprX?: number, dprY?: number, canvasW: number, canvasH: number, swizzleBgra?: boolean }} o
   * @returns {boolean}  WebGL로 정상 렌더링했는지(false면 2D 폴백)
   */
  function render(o) {
    if (!gl || lost || gl.isContextLost() || !prog || !tex || !vao || !o.image) return false;
    if (typeof o.image === 'object' && failedImages.has(o.image)) return false;
    const sz = imageSizeOf(o.image);
    if (sz.w <= 0 || sz.h <= 0 || o.canvasW <= 0 || o.canvasH <= 0) return false;

    const dbW = Number(gl.drawingBufferWidth) || o.canvasW;
    const dbH = Number(gl.drawingBufferHeight) || o.canvasH;
    const maxVp = gl.getParameter(gl.MAX_VIEWPORT_DIMS);
    const vpMaxW = maxVp?.[0] > 0 ? maxVp[0] : dbW;
    const vpMaxH = maxVp?.[1] > 0 ? maxVp[1] : dbH;
    const effOutW = Math.max(1, Math.min(dbW, vpMaxW));
    const effOutH = Math.max(1, Math.min(dbH, vpMaxH));

    if (uploadedImage !== o.image || texSize.w !== sz.w || texSize.h !== sz.h) {
      const maxTex = Number(gl.getParameter(gl.MAX_TEXTURE_SIZE)) || 0;
      if (maxTex > 0 && (sz.w > maxTex || sz.h > maxTex)) {
        if (typeof o.image === 'object') failedImages.add(o.image);
        uploadedImage = null;
        texSize = { w: 0, h: 0 };
        return false;
      }
      gl.bindTexture(gl.TEXTURE_2D, tex);
      gl.pixelStorei(gl.UNPACK_FLIP_Y_WEBGL, false);
      while (gl.getError() !== gl.NO_ERROR) {}
      try {
        gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, gl.RGBA, gl.UNSIGNED_BYTE, o.image);
      } catch {
        if (typeof o.image === 'object') failedImages.add(o.image);
        uploadedImage = null;
        texSize = { w: 0, h: 0 };
        return false;
      }
      if (gl.getError() !== gl.NO_ERROR) {
        if (typeof o.image === 'object') failedImages.add(o.image);
        uploadedImage = null;
        texSize = { w: 0, h: 0 };
        return false;
      }
      uploadedImage = o.image;
      texSize = sz;
    }

    const rawDprX = o.dprX ?? o.dpr;
    const rawDprY = o.dprY ?? rawDprX;
    const scaleBufX = o.canvasW > 0 ? effOutW / o.canvasW : 1;
    const scaleBufY = o.canvasH > 0 ? effOutH / o.canvasH : 1;
    const params = computeBgShaderParams(o.view, o.docSize, texSize, { w: effOutW, h: effOutH }, rawDprX * scaleBufX, rawDprY * scaleBufY);
    gl.viewport(0, 0, effOutW, effOutH);
    gl.useProgram(prog);
    gl.bindVertexArray(vao);
    gl.activeTexture(gl.TEXTURE0);
    gl.bindTexture(gl.TEXTURE_2D, tex);
    gl.uniform1i(loc.uTex, 0);
    gl.uniform2f(loc.uOrigin, params.originX, params.originY);
    gl.uniform2f(loc.uStep, params.stepX, params.stepY);
    gl.uniform2f(loc.uTexSize, texSize.w, texSize.h);
    gl.uniform2f(loc.uOutSize, effOutW, effOutH);
    gl.uniform1i(loc.uPassthrough, params.passthrough ? 1 : 0);
    if (loc.uPassthroughK) gl.uniform2i(loc.uPassthroughK, params.passthroughKx, params.passthroughKy);
    if (loc.uFlags) gl.uniform1i(loc.uFlags, o.swizzleBgra ? FLAG_SWIZZLE_BGRA : 0);
    if (loc.uCasStrength) gl.uniform1f(loc.uCasStrength, 0.0);
    gl.uniform3f(loc.uPlaceholder, FRAME_PLACEHOLDER_RGB[0], FRAME_PLACEHOLDER_RGB[1], FRAME_PLACEHOLDER_RGB[2]);
    gl.drawArrays(gl.TRIANGLES, 0, 3);
    return true;
  }

  function destroy() {
    canvas.removeEventListener('webglcontextlost', handleContextLost);
    canvas.removeEventListener('webglcontextrestored', handleContextRestored);
    releaseGlObjects();
    try {
      gl?.getExtension('WEBGL_lose_context')?.loseContext();
    } catch {
      // 일부 WebView 구현은 확장이 없거나 이미 컨텍스트가 해제됨
    }
    canvas.width = 0;
    canvas.height = 0;
    uploadedImage = null;
    failedImages = new WeakSet();
    gl = null;
  }

  return {
    render,
    destroy,
  };
}
