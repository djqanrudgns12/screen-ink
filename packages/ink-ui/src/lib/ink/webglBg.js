// 고화질 Alt+1 판서 배경 렌더러(WebGL2 Shader v3: 1× 양끝 격자 패스스루 + 4×4 위상압축·대각선 이방성·Luma RCAS + 축별 면적 축소 + Packed BGRA8).
// 순수 계산(`computeBgShaderParams`, `computeV3LumaGain`)만 포함하고, 시험용 CPU 참조 렌더러(`cpuReferenceRenderRgba8`)는 `webglBgRef.js`로 분리한다.

export const PASSTHROUGH_EPS = 1e-3;
export const AREA_GAMMA_BLEND_HI = 1.25;
export const FLAG_SWIZZLE_BGRA = 1 << 1;
export const FLAG_CRISP_TEXT = 1 << 4;
export const FLAG_FILTER_STANDARD_CUBIC = 1 << 5;

/**
 * Shader v3 1패스 Luma-Only 대비 복원 강도(`zoom.crispText` 켜짐 시 `0.26 * smoothstep(1.0, 1.5, scale)`).
 * @param {number} scale
 * @param {boolean} crispText
 */
export function computeV3LumaGain(scale, crispText = true) {
  if (!crispText || !Number.isFinite(scale) || scale <= 1) return 0;
  const t = Math.max(0, Math.min(1, (scale - 1) / 0.5));
  return 0.26 * (t * t * (3 - 2 * t));
}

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

float luma709(vec3 c) {
  return dot(c, vec3(0.2126, 0.7152, 0.0722));
}

float smoothstep01(float x) {
  float t = clamp(x, 0.0, 1.0);
  return t * t * (3.0 - 2.0 * t);
}

vec4 crWeights(float f) {
  float f2 = f * f;
  float f3 = f2 * f;
  return vec4(
    -0.5 * f + f2 - 0.5 * f3,
    1.0 - 2.5 * f2 + 1.5 * f3,
    0.5 * f + 2.0 * f2 - 1.5 * f3,
    -0.5 * f2 + 0.5 * f3
  );
}

vec3 samplePatch(vec3 p[16], float qx, float qy) {
  float sx = clamp(qx, 0.0, 2.9999);
  float sy = clamp(qy, 0.0, 2.9999);
  int ix0 = int(floor(sx));
  int iy0 = int(floor(sy));
  float fxp = sx - float(ix0);
  float fyp = sy - float(iy0);
  int r0 = iy0 * 4 + ix0;
  int r1 = (iy0 + 1) * 4 + ix0;
  vec3 top = mix(p[r0], p[r0 + 1], fxp);
  vec3 bot = mix(p[r1], p[r1 + 1], fxp);
  return mix(top, bot, fyp);
}

vec3 upscaleV3(ivec2 baseI, vec2 f, vec2 d, ivec2 maxP) {
  // 중심 2x2 4텍셀을 먼저 읽어 균일 영역(데스크톱 ~80%)은 0-LSB 동일값으로 즉시 반환한다.
  vec3 p5  = loadPx(baseI, maxP);
  vec3 p6  = loadPx(baseI + ivec2(1, 0), maxP);
  vec3 p9  = loadPx(baseI + ivec2(0, 1), maxP);
  vec3 p10 = loadPx(baseI + ivec2(1, 1), maxP);
  vec3 lo = min(min(p5, p6), min(p9, p10));
  vec3 hi = max(max(p5, p6), max(p9, p10));
  vec3 span = hi - lo;
  if (max(span.r, max(span.g, span.b)) <= 1e-6) {
    return p5;
  }

  vec3 p[16];
  p[0]  = loadPx(baseI + ivec2(-1, -1), maxP);
  p[1]  = loadPx(baseI + ivec2( 0, -1), maxP);
  p[2]  = loadPx(baseI + ivec2( 1, -1), maxP);
  p[3]  = loadPx(baseI + ivec2( 2, -1), maxP);
  p[4]  = loadPx(baseI + ivec2(-1,  0), maxP);
  p[5]  = p5;
  p[6]  = p6;
  p[7]  = loadPx(baseI + ivec2( 2,  0), maxP);
  p[8]  = loadPx(baseI + ivec2(-1,  1), maxP);
  p[9]  = p9;
  p[10] = p10;
  p[11] = loadPx(baseI + ivec2( 2,  1), maxP);
  p[12] = loadPx(baseI + ivec2(-1,  2), maxP);
  p[13] = loadPx(baseI + ivec2( 0,  2), maxP);
  p[14] = loadPx(baseI + ivec2( 1,  2), maxP);
  p[15] = loadPx(baseI + ivec2( 2,  2), maxP);

  vec4 rx = crWeights(f.x);
  vec4 ry = crWeights(f.y);
  vec3 row0 = p[0] * rx.x + p[1] * rx.y + p[2] * rx.z + p[3] * rx.w;
  vec3 row1 = p[4] * rx.x + p[5] * rx.y + p[6] * rx.z + p[7] * rx.w;
  vec3 row2 = p[8] * rx.x + p[9] * rx.y + p[10] * rx.z + p[11] * rx.w;
  vec3 row3 = p[12] * rx.x + p[13] * rx.y + p[14] * rx.z + p[15] * rx.w;
  vec3 bCubic = clamp(row0 * ry.x + row1 * ry.y + row2 * ry.z + row3 * ry.w, lo, hi);
  if ((uFlags & 16) == 0) {
    return bCubic;
  }

  float y5  = luma709(p5);
  float y6  = luma709(p6);
  float y9  = luma709(p9);
  float y10 = luma709(p10);
  float yLo = min(min(y5, y6), min(y9, y10));
  float yHi = max(max(y5, y6), max(y9, y10));
  float contrast = yHi - yLo;
  float edgeW = smoothstep01((contrast - 0.08) / 0.27);
  float photoW = smoothstep01((contrast - 0.05) / 0.25);

  float wx = max(1e-5, d.x * (1.0 - 0.52 * edgeW));
  float wy = max(1e-5, d.y * (1.0 - 0.52 * edgeW));
  float ux0 = clamp((f.x - 0.5) / wx + 0.5, 0.0, 1.0);
  float uy0 = clamp((f.y - 0.5) / wy + 0.5, 0.0, 1.0);
  float ux = mix(ux0, smoothstep01(ux0), edgeW);
  float uy = mix(uy0, smoothstep01(uy0), edgeW);
  vec3 bSharp = mix(mix(p5, p6, ux), mix(p9, p10, ux), uy);
  vec3 bAxis = mix(bCubic, bSharp, photoW);

  vec3 baseRgb = clamp(bAxis, lo, hi);
  float y1 = 0.0, y2 = 0.0, y4 = 0.0, y7 = 0.0, y8 = 0.0, y11 = 0.0, y13 = 0.0, y14 = 0.0;
  bool ringLoaded = false;
  if (edgeW > 0.0) {
    y1  = luma709(p[1]);
    y2  = luma709(p[2]);
    y4  = luma709(p[4]);
    y7  = luma709(p[7]);
    y8  = luma709(p[8]);
    y11 = luma709(p[11]);
    y13 = luma709(p[13]);
    y14 = luma709(p[14]);
    ringLoaded = true;

    float gx11 = 0.5 * (y6 - y4);
    float gy11 = 0.5 * (y9 - y1);
    float gx12 = 0.5 * (y7 - y5);
    float gy12 = 0.5 * (y10 - y2);
    float gx21 = 0.5 * (y10 - y8);
    float gy21 = 0.5 * (y13 - y5);
    float gx22 = 0.5 * (y11 - y9);
    float gy22 = 0.5 * (y14 - y6);

    float jxx = gx11 * gx11 + gx12 * gx12 + gx21 * gx21 + gx22 * gx22;
    float jyy = gy11 * gy11 + gy12 * gy12 + gy21 * gy21 + gy22 * gy22;
    float jxy = gx11 * gy11 + gx12 * gy12 + gx21 * gy21 + gx22 * gy22;
    float gx = 0.25 * (gx11 + gx12 + gx21 + gx22);
    float gy = 0.25 * (gy11 + gy12 + gy21 + gy22);
    float g2 = gx * gx + gy * gy;
    float lenG = sqrt(g2 + 1e-8);
    float coh = sqrt((jxx - jyy) * (jxx - jyy) + 4.0 * jxy * jxy) / (jxx + jyy + 1e-5);
    float denomDiag = g2 + 1e-5;
    float diagSin2 = (4.0 * gx * gx * gy * gy) / (denomDiag * denomDiag);
    float saddle = clamp(1.0 - 1.5 * min(abs(y5 - y10), abs(y6 - y9)) / (contrast + 1e-4), 0.0, 1.0);
    float gradGate = smoothstep01((lenG - 0.02) / 0.10);
    float wDiag = clamp(coh * diagSin2 * saddle * edgeW * gradGate, 0.0, 0.85);

    if (wDiag > 1e-5) {
      float tx = -gy / lenG;
      float ty = gx / lenG;
      float qx0 = 1.0 + f.x;
      float qy0 = 1.0 + f.y;
      vec3 pc = mix(mix(p5, p6, f.x), mix(p9, p10, f.x), f.y);
      vec3 pp = samplePatch(p, qx0 + 0.45 * tx, qy0 + 0.45 * ty);
      vec3 pm = samplePatch(p, qx0 - 0.45 * tx, qy0 - 0.45 * ty);
      vec3 bTan = 0.5 * pc + 0.25 * pp + 0.25 * pm;
      vec3 bDiag = clamp(mix(bCubic, bTan, 0.65), lo, hi);
      baseRgb = clamp(mix(bAxis, bDiag, wDiag), lo, hi);
    }
  }

  if (uCasStrength <= 0.0) {
    return baseRgb;
  }
  if (!ringLoaded) {
    y1  = luma709(p[1]);
    y2  = luma709(p[2]);
    y4  = luma709(p[4]);
    y7  = luma709(p[7]);
    y8  = luma709(p[8]);
    y11 = luma709(p[11]);
    y13 = luma709(p[13]);
    y14 = luma709(p[14]);
  }
  float yB = luma709(baseRgb);
  float yRing = 0.125 * (y1 + y2 + y4 + y7 + y8 + y11 + y13 + y14);
  float yMid = 0.5 * (yLo + yHi);
  float yExtr = yB < yMid ? yLo : yHi;
  float yHp = clamp(yB + (yB - yRing), yLo, yHi);
  float ySharp = 0.5 * yHp + 0.5 * yExtr;
  float rawDelta = uCasStrength * (ySharp - yB);
  float dMin = min(0.0, max(lo.r - baseRgb.r, max(lo.g - baseRgb.g, lo.b - baseRgb.b)));
  float dMax = max(0.0, min(hi.r - baseRgb.r, min(hi.g - baseRgb.g, hi.b - baseRgb.b)));
  float delta = clamp(rawDelta, dMin, dMax);
  return clamp(baseRgb + vec3(delta), lo, hi);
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
    if ((uFlags & 48) != 0) {
      fragColor = vec4(upscaleV3(b, f, uStep, maxP), 1.0);
      return;
    }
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
  /** @type {Int32Array | number[] | null} */
  let cachedMaxVp = null;
  let cachedMaxTexSize = 0;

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
    if (typeof gl.getParameter === 'function') {
      cachedMaxVp = gl.getParameter(gl.MAX_VIEWPORT_DIMS);
      cachedMaxTexSize = Number(gl.getParameter(gl.MAX_TEXTURE_SIZE)) || 0;
    } else {
      cachedMaxVp = null;
      cachedMaxTexSize = 0;
    }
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

  let activeHooks = hooks ?? {};

  /** @param {Event} e */
  function handleContextLost(e) {
    e.preventDefault();
    lost = true;
    uploadedImage = null;
    failedImages = new WeakSet();
    activeHooks.onContextLost?.();
  }

  function handleContextRestored() {
    lost = !initResources();
    if (!lost) activeHooks.onContextRestored?.();
  }

  canvas.addEventListener('webglcontextlost', handleContextLost);
  canvas.addEventListener('webglcontextrestored', handleContextRestored);

  /** @param {{ onContextLost?: () => void, onContextRestored?: () => void }} [nextHooks] */
  function setHooks(nextHooks = {}) {
    activeHooks = nextHooks ?? {};
  }

  function isLost() {
    return lost || !gl || gl.isContextLost();
  }

  /**
   * 셰이더 프로그램·WebGL2 컨텍스트는 유지하면서 직전 세션의 대형 텍스처와 드로잉 버퍼 VRAM만 1×1로 비운다.
   */
  function releaseFrame() {
    uploadedImage = null;
    failedImages = new WeakSet();
    texSize = { w: 0, h: 0 };
    if (gl && !lost && !gl.isContextLost() && tex) {
      try {
        gl.bindTexture(gl.TEXTURE_2D, tex);
        gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, 1, 1, 0, gl.RGBA, gl.UNSIGNED_BYTE, new Uint8Array(4));
      } catch {
        // 컨텍스트가 막 손실된 경우 무시
      }
    }
    canvas.width = 1;
    canvas.height = 1;
  }

  /**
   * @param {{ image: any, view: { s: number, tx: number, ty: number }, docSize: { w: number, h: number }, dpr: number, dprX?: number, dprY?: number, canvasW: number, canvasH: number, swizzleBgra?: boolean, crispText?: boolean }} o
   * @returns {boolean}  WebGL로 정상 렌더링했는지(false면 2D 폴백)
   */
  function render(o) {
    if (!gl || lost || gl.isContextLost() || !prog || !tex || !vao || !o.image) return false;
    if (typeof o.image === 'object' && failedImages.has(o.image)) return false;
    const sz = imageSizeOf(o.image);
    if (sz.w <= 0 || sz.h <= 0 || o.canvasW <= 0 || o.canvasH <= 0) return false;

    const dbW = Number(gl.drawingBufferWidth) || o.canvasW;
    const dbH = Number(gl.drawingBufferHeight) || o.canvasH;
    const maxVp =
      cachedMaxVp ??
      (typeof gl.getParameter === 'function' ? (cachedMaxVp = gl.getParameter(gl.MAX_VIEWPORT_DIMS)) : null);
    const vpMaxW = maxVp?.[0] > 0 ? maxVp[0] : dbW;
    const vpMaxH = maxVp?.[1] > 0 ? maxVp[1] : dbH;
    const effOutW = Math.max(1, Math.min(dbW, vpMaxW));
    const effOutH = Math.max(1, Math.min(dbH, vpMaxH));
    const isRawBgra = o.image?.kind === 'raw-bgra' && o.image.data instanceof Uint8Array;

    if (uploadedImage !== o.image || texSize.w !== sz.w || texSize.h !== sz.h) {
      const maxTex =
        cachedMaxTexSize ||
        (typeof gl.getParameter === 'function' ? (cachedMaxTexSize = Number(gl.getParameter(gl.MAX_TEXTURE_SIZE)) || 0) : 0);
      if (
        (maxTex > 0 && (sz.w > maxTex || sz.h > maxTex)) ||
        (isRawBgra && o.image.data.byteLength < sz.w * sz.h * 4)
      ) {
        if (typeof o.image === 'object') failedImages.add(o.image);
        uploadedImage = null;
        texSize = { w: 0, h: 0 };
        return false;
      }
      gl.bindTexture(gl.TEXTURE_2D, tex);
      gl.pixelStorei(gl.UNPACK_FLIP_Y_WEBGL, false);
      // 입력 버퍼 길이·최대 텍스처 크기는 미리 검증한다. 업로드는 이미지가 바뀔 때 1회뿐이라 동기 getError 비용을
      // 감수한다(프레임마다 부르지 않음): texImage2D의 GL_OUT_OF_MEMORY는 예외가 아니라 오류 플래그로만 오므로
      // 이것을 봐야 검은 텍스처 대신 2D 폴백으로 넘어간다(1.8.4 A-11). 앞서 쌓인 오류는 횟수 제한으로 비운다.
      for (let i = 0; i < 8 && gl.getError() !== gl.NO_ERROR; i++);
      try {
        if (isRawBgra) {
          gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, sz.w, sz.h, 0, gl.RGBA, gl.UNSIGNED_BYTE, o.image.data);
        } else {
          gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, gl.RGBA, gl.UNSIGNED_BYTE, o.image);
        }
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
    const crispText = o.crispText !== false;
    const needSwizzle = Boolean(o.swizzleBgra) || isRawBgra;
    const effScale = Math.max(1, Math.min(1 / Math.max(params.stepX, 1e-4), 1 / Math.max(params.stepY, 1e-4)));
    const shaderFlags = (needSwizzle ? FLAG_SWIZZLE_BGRA : 0) | (crispText ? FLAG_CRISP_TEXT : FLAG_FILTER_STANDARD_CUBIC);
    const casStrength = computeV3LumaGain(effScale, crispText);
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
    if (loc.uFlags) gl.uniform1i(loc.uFlags, shaderFlags);
    if (loc.uCasStrength) gl.uniform1f(loc.uCasStrength, casStrength);
    gl.uniform3f(loc.uPlaceholder, FRAME_PLACEHOLDER_RGB[0], FRAME_PLACEHOLDER_RGB[1], FRAME_PLACEHOLDER_RGB[2]);
    gl.drawArrays(gl.TRIANGLES, 0, 3);
    return true;
  }

  function destroy() {
    activeHooks = {};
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
    setHooks,
    releaseFrame,
    isLost,
    destroy,
  };
}

/** @type {{ canvas: HTMLCanvasElement, renderer: NonNullable<ReturnType<typeof createWebglBg>> } | null} */
let pooledWebglBg = null;

/**
 * 오버레이 유휴 시점에 WebGL2 컨텍스트와 셰이더 프로그램을 1회 미리 컴파일해 풀에 담아 둔다.
 * @param {() => HTMLCanvasElement} [createCanvasEl]
 * @returns {boolean}
 */
export function prewarmWebglBg(createCanvasEl) {
  if (pooledWebglBg) {
    if (!pooledWebglBg.renderer.isLost()) return true;
    pooledWebglBg.renderer.destroy();
    pooledWebglBg = null;
  }
  const canvas =
    createCanvasEl?.() ??
    (typeof document !== 'undefined' ? Object.assign(document.createElement('canvas'), { width: 1, height: 1 }) : null);
  if (!canvas) return false;
  const renderer = createWebglBg(canvas);
  if (!renderer) {
    canvas.width = 0;
    canvas.height = 0;
    return false;
  }
  pooledWebglBg = { canvas, renderer };
  return true;
}

/**
 * 풀에 예열된 WebGL2 캔버스·렌더러가 있으면 즉시 꺼내고, 없으면 새로 만든다.
 * @param {{ onContextLost?: () => void, onContextRestored?: () => void }} [hooks]
 * @param {() => HTMLCanvasElement} [createCanvasEl]
 */
export function acquirePooledWebglBg(hooks = {}, createCanvasEl) {
  if (pooledWebglBg) {
    const entry = pooledWebglBg;
    pooledWebglBg = null;
    if (!entry.renderer.isLost()) {
      entry.renderer.setHooks(hooks);
      return entry;
    }
    entry.renderer.destroy();
  }
  const canvas =
    createCanvasEl?.() ??
    (typeof document !== 'undefined' ? Object.assign(document.createElement('canvas'), { width: 1, height: 1 }) : null);
  if (!canvas) return null;
  const renderer = createWebglBg(canvas, hooks);
  if (!renderer) {
    canvas.width = 0;
    canvas.height = 0;
    return null;
  }
  return { canvas, renderer };
}

/**
 * 세션이 끝난 WebGL2 렌더러의 대형 텍스처·버퍼만 비우고 풀로 되돌려 다음 진입의 셰이더 재컴파일을 없앤다.
 * @param {{ canvas: HTMLCanvasElement, renderer: NonNullable<ReturnType<typeof createWebglBg>> } | null | undefined} entry
 */
export function releasePooledWebglBg(entry) {
  if (!entry) return;
  try {
    entry.canvas.remove?.();
  } catch {
    // DOM 외 테스트 캔버스
  }
  entry.renderer.setHooks({});
  if (!entry.renderer.isLost() && !pooledWebglBg) {
    entry.renderer.releaseFrame();
    pooledWebglBg = entry;
    return;
  }
  entry.renderer.destroy();
}

/** 테스트·정리용으로 풀에 남은 WebGL2 리소스를 완전히 해제한다. */
export function disposePooledWebglBg() {
  if (!pooledWebglBg) return;
  const entry = pooledWebglBg;
  pooledWebglBg = null;
  entry.renderer.destroy();
}
