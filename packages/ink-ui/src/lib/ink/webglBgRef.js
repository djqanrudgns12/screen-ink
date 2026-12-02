// WebGL2 Shader v3 CPU 참조 렌더러 — Node 단위 테스트/검증 전용으로 운영 번들(webglBg.js)에서 분리.
import { AREA_GAMMA_BLEND_HI, computeBgShaderParams, computeV3LumaGain } from './webglBg.js';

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
    const p5 = load(ix, iy);
    const p6 = load(ix + 1, iy);
    const p9 = load(ix, iy + 1);
    const p10 = load(ix + 1, iy + 1);
    const lo = [
      Math.min(p5[0], p6[0], p9[0], p10[0]),
      Math.min(p5[1], p6[1], p9[1], p10[1]),
      Math.min(p5[2], p6[2], p9[2], p10[2]),
    ];
    const hi = [
      Math.max(p5[0], p6[0], p9[0], p10[0]),
      Math.max(p5[1], p6[1], p9[1], p10[1]),
      Math.max(p5[2], p6[2], p9[2], p10[2]),
    ];
    if (Math.max(hi[0] - lo[0], hi[1] - lo[1], hi[2] - lo[2]) <= 1e-6) {
      return p5;
    }

    /** @type {number[][]} */
    const patch = new Array(16);
    for (let r = 0; r < 4; r++) {
      for (let c = 0; c < 4; c++) {
        const idx = r * 4 + c;
        if (idx === 5) patch[idx] = p5;
        else if (idx === 6) patch[idx] = p6;
        else if (idx === 9) patch[idx] = p9;
        else if (idx === 10) patch[idx] = p10;
        else patch[idx] = load(ix + c - 1, iy + r - 1);
      }
    }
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

    const y5 = luma709(p5);
    const y6 = luma709(p6);
    const y9 = luma709(p9);
    const y10 = luma709(p10);
    const yLo = Math.min(y5, y6, y9, y10);
    const yHi = Math.max(y5, y6, y9, y10);
    const contrast = yHi - yLo;
    const edgeW = smoothstep01((contrast - 0.08) / 0.27);
    const photoW = smoothstep01((contrast - 0.05) / 0.25);

    const wx = Math.max(1e-5, p.stepX * (1 - 0.52 * edgeW));
    const wy = Math.max(1e-5, p.stepY * (1 - 0.52 * edgeW));
    const ux0 = Math.max(0, Math.min(1, (fx - 0.5) / wx + 0.5));
    const uy0 = Math.max(0, Math.min(1, (fy - 0.5) / wy + 0.5));
    const ux = ux0 + (smoothstep01(ux0) - ux0) * edgeW;
    const uy = uy0 + (smoothstep01(uy0) - uy0) * edgeW;
    const bSharp = mix3(mix3(p5, p6, ux), mix3(p9, p10, ux), uy);
    const bAxis = mix3(bCubic, bSharp, photoW);

    let baseRgb = clamp3(bAxis, lo, hi);
    let y1 = 0, y2 = 0, y4 = 0, y7 = 0, y8 = 0, y11 = 0, y13 = 0, y14 = 0;
    let ringLoaded = false;
    if (edgeW > 0) {
      y1 = luma709(patch[1]);
      y2 = luma709(patch[2]);
      y4 = luma709(patch[4]);
      y7 = luma709(patch[7]);
      y8 = luma709(patch[8]);
      y11 = luma709(patch[11]);
      y13 = luma709(patch[13]);
      y14 = luma709(patch[14]);
      ringLoaded = true;

      const gx11 = 0.5 * (y6 - y4);
      const gy11 = 0.5 * (y9 - y1);
      const gx12 = 0.5 * (y7 - y5);
      const gy12 = 0.5 * (y10 - y2);
      const gx21 = 0.5 * (y10 - y8);
      const gy21 = 0.5 * (y13 - y5);
      const gx22 = 0.5 * (y11 - y9);
      const gy22 = 0.5 * (y14 - y6);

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
      const saddle = Math.max(0, Math.min(1, 1 - (1.5 * Math.min(Math.abs(y5 - y10), Math.abs(y6 - y9))) / (contrast + 1e-4)));
      const gradGate = smoothstep01((lenG - 0.02) / 0.1);
      const wDiag = Math.max(0, Math.min(0.85, coh * diagSin2 * saddle * edgeW * gradGate));

      if (wDiag > 1e-5) {
        const tx = -gy / lenG;
        const ty = gx / lenG;
        const qx0 = 1 + fx;
        const qy0 = 1 + fy;
        const pc = mix3(mix3(p5, p6, fx), mix3(p9, p10, fx), fy);
        const pp = samplePatch(patch, qx0 + 0.45 * tx, qy0 + 0.45 * ty);
        const pm = samplePatch(patch, qx0 - 0.45 * tx, qy0 - 0.45 * ty);
        const bTan = [0.5 * pc[0] + 0.25 * pp[0] + 0.25 * pm[0], 0.5 * pc[1] + 0.25 * pp[1] + 0.25 * pm[1], 0.5 * pc[2] + 0.25 * pp[2] + 0.25 * pm[2]];
        const bDiag = clamp3(mix3(bCubic, bTan, 0.65), lo, hi);
        baseRgb = clamp3(mix3(bAxis, bDiag, wDiag), lo, hi);
      }
    }

    if (!(casStrength > 0)) return baseRgb;
    if (!ringLoaded) {
      y1 = luma709(patch[1]);
      y2 = luma709(patch[2]);
      y4 = luma709(patch[4]);
      y7 = luma709(patch[7]);
      y8 = luma709(patch[8]);
      y11 = luma709(patch[11]);
      y13 = luma709(patch[13]);
      y14 = luma709(patch[14]);
    }
    const yB = luma709(baseRgb);
    const yRing = 0.125 * (y1 + y2 + y4 + y7 + y8 + y11 + y13 + y14);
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
