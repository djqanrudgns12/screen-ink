// 고화질 Alt+1 판서 배경 렌더러(WebGL2 Shader v3: 1× 양끝 격자 패스스루 + 4×4 위상압축·대각선 이방성·Luma RCAS + 축별 면적 축소 + Packed BGRA8).
// 순수 계산(`computeBgShaderParams`, `cpuReferenceRenderRgba8`, `computeV3LumaGain`)은 Node 단위 테스트에서도 검증 가능하도록 DOM 의존성 없이 분리한다.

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
  vec3 p[16];
  float y[16];
  for (int r = 0; r < 4; r++) {
    for (int c = 0; c < 4; c++) {
      int idx = r * 4 + c;
      vec3 rgb = loadPx(baseI + ivec2(c - 1, r - 1), maxP);
      p[idx] = rgb;
      y[idx] = luma709(rgb);
    }
  }
  vec3 lo = min(min(p[5], p[6]), min(p[9], p[10]));
  vec3 hi = max(max(p[5], p[6]), max(p[9], p[10]));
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

  float yLo = min(min(y[5], y[6]), min(y[9], y[10]));
  float yHi = max(max(y[5], y[6]), max(y[9], y[10]));
  float contrast = yHi - yLo;
  float edgeW = smoothstep01((contrast - 0.08) / 0.27);
  float photoW = smoothstep01((contrast - 0.05) / 0.25);

  float wx = max(1e-5, d.x * (1.0 - 0.52 * edgeW));
  float wy = max(1e-5, d.y * (1.0 - 0.52 * edgeW));
  float ux0 = clamp((f.x - 0.5) / wx + 0.5, 0.0, 1.0);
  float uy0 = clamp((f.y - 0.5) / wy + 0.5, 0.0, 1.0);
  float ux = mix(ux0, smoothstep01(ux0), edgeW);
  float uy = mix(uy0, smoothstep01(uy0), edgeW);
  vec3 bSharp = mix(mix(p[5], p[6], ux), mix(p[9], p[10], ux), uy);
  vec3 bAxis = mix(bCubic, bSharp, photoW);

  float gx11 = 0.5 * (y[6] - y[4]);
  float gy11 = 0.5 * (y[9] - y[1]);
  float gx12 = 0.5 * (y[7] - y[5]);
  float gy12 = 0.5 * (y[10] - y[2]);
  float gx21 = 0.5 * (y[10] - y[8]);
  float gy21 = 0.5 * (y[13] - y[5]);
  float gx22 = 0.5 * (y[11] - y[9]);
  float gy22 = 0.5 * (y[14] - y[6]);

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
  float saddle = clamp(1.0 - 1.5 * min(abs(y[5] - y[10]), abs(y[6] - y[9])) / (contrast + 1e-4), 0.0, 1.0);
  float gradGate = smoothstep01((lenG - 0.02) / 0.10);
  float wDiag = clamp(coh * diagSin2 * saddle * edgeW * gradGate, 0.0, 0.85);

  float tx = -gy / lenG;
  float ty = gx / lenG;
  float qx0 = 1.0 + f.x;
  float qy0 = 1.0 + f.y;
  vec3 pc = samplePatch(p, qx0, qy0);
  vec3 pp = samplePatch(p, qx0 + 0.45 * tx, qy0 + 0.45 * ty);
  vec3 pm = samplePatch(p, qx0 - 0.45 * tx, qy0 - 0.45 * ty);
  vec3 bTan = 0.5 * pc + 0.25 * pp + 0.25 * pm;
  vec3 bDiag = clamp(mix(bCubic, bTan, 0.65), lo, hi);
  vec3 baseRgb = clamp(mix(bAxis, bDiag, wDiag), lo, hi);

  if (uCasStrength <= 0.0) {
    return baseRgb;
  }
  float yB = luma709(baseRgb);
  float yRing = 0.125 * (y[1] + y[2] + y[4] + y[7] + y[8] + y[11] + y[13] + y[14]);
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
 * @param {{ crispText?: boolean, swizzleBgra?: boolean, casStrength?: number }} [opts]
 * @returns {Uint8Array}
 */
export function cpuReferenceRenderRgba8(src, texW, texH, view, docSize, outSize, dprX, dprY = dprX, opts = {}) {
  const p = computeBgShaderParams(view, docSize, { w: texW, h: texH }, outSize, dprX, dprY);
  const outW = Math.max(1, outSize.w);
  const outH = Math.max(1, outSize.h);
  const maxX = texW - 1;
  const maxY = texH - 1;
  const out = new Uint8Array(outW * outH * 4);
  const crispText = opts?.crispText !== false;
  const swizzle = Boolean(opts?.swizzleBgra);
  const effScale = Math.max(1, Math.min(1 / Math.max(p.stepX, 1e-4), 1 / Math.max(p.stepY, 1e-4)));
  const casStrength = typeof opts?.casStrength === 'number' ? opts.casStrength : computeV3LumaGain(effScale, crispText);
  const clampI = (v, lo, hi) => (v < lo ? lo : v > hi ? hi : v);
  const load = (px, py) => {
    const cx = clampI(px, 0, maxX);
    const cy = clampI(py, 0, maxY);
    const i = (cy * texW + cx) * 4;
    return swizzle ? [src[i + 2] / 255, src[i + 1] / 255, src[i] / 255] : [src[i] / 255, src[i + 1] / 255, src[i + 2] / 255];
  };
  const srgbToLin = (c) => (c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4);
  const linToSrgb = (c) => (c <= 0.0031308 ? c * 12.92 : 1.055 * Math.max(0, Math.min(1, c)) ** (1 / 2.4) - 0.055);
  const luma709 = (c) => 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2];
  const smoothstep01 = (x) => {
    const t = Math.max(0, Math.min(1, x));
    return t * t * (3 - 2 * t);
  };
  const crWeights = (f) => {
    const f2 = f * f;
    const f3 = f2 * f;
    return [-0.5 * f + f2 - 0.5 * f3, 1 - 2.5 * f2 + 1.5 * f3, 0.5 * f + 2 * f2 - 1.5 * f3, -0.5 * f2 + 0.5 * f3];
  };
  const mix3 = (a, b, t) => [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t];
  const clamp3 = (c, lo, hi) => [
    Math.max(lo[0], Math.min(hi[0], c[0])),
    Math.max(lo[1], Math.min(hi[1], c[1])),
    Math.max(lo[2], Math.min(hi[2], c[2])),
  ];
  const samplePatch = (patch, qx, qy) => {
    const sx = Math.max(0, Math.min(2.9999, qx));
    const sy = Math.max(0, Math.min(2.9999, qy));
    const ix0 = Math.floor(sx);
    const iy0 = Math.floor(sy);
    const fxp = sx - ix0;
    const fyp = sy - iy0;
    const r0 = iy0 * 4 + ix0;
    const r1 = (iy0 + 1) * 4 + ix0;
    return mix3(mix3(patch[r0], patch[r0 + 1], fxp), mix3(patch[r1], patch[r1 + 1], fxp), fyp);
  };
  const upscaleV3 = (ix, iy, fx, fy) => {
    /** @type {number[][]} */
    const patch = [];
    const y = new Array(16);
    for (let r = 0; r < 4; r++) {
      for (let c = 0; c < 4; c++) {
        const rgb = load(ix + c - 1, iy + r - 1);
        patch.push(rgb);
        y[r * 4 + c] = luma709(rgb);
      }
    }
    const lo = [
      Math.min(patch[5][0], patch[6][0], patch[9][0], patch[10][0]),
      Math.min(patch[5][1], patch[6][1], patch[9][1], patch[10][1]),
      Math.min(patch[5][2], patch[6][2], patch[9][2], patch[10][2]),
    ];
    const hi = [
      Math.max(patch[5][0], patch[6][0], patch[9][0], patch[10][0]),
      Math.max(patch[5][1], patch[6][1], patch[9][1], patch[10][1]),
      Math.max(patch[5][2], patch[6][2], patch[9][2], patch[10][2]),
    ];
    const rx = crWeights(fx);
    const ry = crWeights(fy);
    const bCubic = [0, 0, 0];
    for (let ch = 0; ch < 3; ch++) {
      let accY = 0;
      for (let r = 0; r < 4; r++) {
        const b = r * 4;
        accY += (patch[b][ch] * rx[0] + patch[b + 1][ch] * rx[1] + patch[b + 2][ch] * rx[2] + patch[b + 3][ch] * rx[3]) * ry[r];
      }
      bCubic[ch] = Math.max(lo[ch], Math.min(hi[ch], accY));
    }
    if (!crispText) return bCubic;

    const yLo = Math.min(y[5], y[6], y[9], y[10]);
    const yHi = Math.max(y[5], y[6], y[9], y[10]);
    const contrast = yHi - yLo;
    const edgeW = smoothstep01((contrast - 0.08) / 0.27);
    const photoW = smoothstep01((contrast - 0.05) / 0.25);

    const wx = Math.max(1e-5, p.stepX * (1 - 0.52 * edgeW));
    const wy = Math.max(1e-5, p.stepY * (1 - 0.52 * edgeW));
    const ux0 = Math.max(0, Math.min(1, (fx - 0.5) / wx + 0.5));
    const uy0 = Math.max(0, Math.min(1, (fy - 0.5) / wy + 0.5));
    const ux = ux0 + (smoothstep01(ux0) - ux0) * edgeW;
    const uy = uy0 + (smoothstep01(uy0) - uy0) * edgeW;
    const bSharp = mix3(mix3(patch[5], patch[6], ux), mix3(patch[9], patch[10], ux), uy);
    const bAxis = mix3(bCubic, bSharp, photoW);

    const gx11 = 0.5 * (y[6] - y[4]);
    const gy11 = 0.5 * (y[9] - y[1]);
    const gx12 = 0.5 * (y[7] - y[5]);
    const gy12 = 0.5 * (y[10] - y[2]);
    const gx21 = 0.5 * (y[10] - y[8]);
    const gy21 = 0.5 * (y[13] - y[5]);
    const gx22 = 0.5 * (y[11] - y[9]);
    const gy22 = 0.5 * (y[14] - y[6]);

    const jxx = gx11 * gx11 + gx12 * gx12 + gx21 * gx21 + gx22 * gx22;
    const jyy = gy11 * gy11 + gy12 * gy12 + gy21 * gy21 + gy22 * gy22;
    const jxy = gx11 * gy11 + gx12 * gy12 + gx21 * gy21 + gx22 * gy22;
    const gx = 0.25 * (gx11 + gx12 + gx21 + gx22);
    const gy = 0.25 * (gy11 + gy12 + gy21 + gy22);
    const g2 = gx * gx + gy * gy;
    const lenG = Math.sqrt(g2 + 1e-8);
    const coh = Math.sqrt((jxx - jyy) ** 2 + 4 * jxy * jxy) / (jxx + jyy + 1e-5);
    const denomDiag = g2 + 1e-5;
    const diagSin2 = (4 * gx * gx * gy * gy) / (denomDiag * denomDiag);
    const saddle = Math.max(0, Math.min(1, 1 - (1.5 * Math.min(Math.abs(y[5] - y[10]), Math.abs(y[6] - y[9]))) / (contrast + 1e-4)));
    const gradGate = smoothstep01((lenG - 0.02) / 0.1);
    const wDiag = Math.max(0, Math.min(0.85, coh * diagSin2 * saddle * edgeW * gradGate));

    const tx = -gy / lenG;
    const ty = gx / lenG;
    const qx0 = 1 + fx;
    const qy0 = 1 + fy;
    const pc = samplePatch(patch, qx0, qy0);
    const pp = samplePatch(patch, qx0 + 0.45 * tx, qy0 + 0.45 * ty);
    const pm = samplePatch(patch, qx0 - 0.45 * tx, qy0 - 0.45 * ty);
    const bTan = [0.5 * pc[0] + 0.25 * pp[0] + 0.25 * pm[0], 0.5 * pc[1] + 0.25 * pp[1] + 0.25 * pm[1], 0.5 * pc[2] + 0.25 * pp[2] + 0.25 * pm[2]];
    const bDiag = clamp3(mix3(bCubic, bTan, 0.65), lo, hi);
    const baseRgb = clamp3(mix3(bAxis, bDiag, wDiag), lo, hi);

    if (!(casStrength > 0)) return baseRgb;
    const yB = luma709(baseRgb);
    const yRing = 0.125 * (y[1] + y[2] + y[4] + y[7] + y[8] + y[11] + y[13] + y[14]);
    const yMid = 0.5 * (yLo + yHi);
    const yExtr = yB < yMid ? yLo : yHi;
    const yHp = Math.max(yLo, Math.min(yHi, yB + (yB - yRing)));
    const ySharp = 0.5 * yHp + 0.5 * yExtr;
    const rawDelta = casStrength * (ySharp - yB);
    const dMin = Math.min(0, Math.max(lo[0] - baseRgb[0], lo[1] - baseRgb[1], lo[2] - baseRgb[2]));
    const dMax = Math.max(0, Math.min(hi[0] - baseRgb[0], hi[1] - baseRgb[1], hi[2] - baseRgb[2]));
    const delta = Math.max(dMin, Math.min(dMax, rawDelta));
    return clamp3([baseRgb[0] + delta, baseRgb[1] + delta, baseRgb[2] + delta], lo, hi);
  };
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
      if (p.stepX <= 1 && p.stepY <= 1) {
        const tx = p.originX + (jx + 0.5) * p.stepX - 0.5;
        const ty = p.originY + (jy + 0.5) * p.stepY - 0.5;
        const ix = Math.floor(tx);
        const iy = Math.floor(ty);
        const rgb = upscaleV3(ix, iy, tx - ix, ty - iy);
        out[dst] = Math.max(0, Math.min(255, Math.round(rgb[0] * 255)));
        out[dst + 1] = Math.max(0, Math.min(255, Math.round(rgb[1] * 255)));
        out[dst + 2] = Math.max(0, Math.min(255, Math.round(rgb[2] * 255)));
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
