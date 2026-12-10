// perfect-freehand 기반 결정적 필압 손그림·형광펜·화살표·밑줄·강조 기호 56종 SVG 생성기.
import { createRequire } from 'node:module';
import os from 'node:os';
import path from 'node:path';

const DEFAULT_TOOLS_DIR = process.env.ELEMENTS_TOOLS_DIR || path.join(os.tmpdir(), 'shookshok-elements-tools');
const require = createRequire(path.join(DEFAULT_TOOLS_DIR, 'package.json'));
const pfMod = require('perfect-freehand');
const getStroke = pfMod.getStroke || pfMod.default;

const avg = (a, b) => (a + b) / 2;
const round1 = (n) => Math.round(n * 10) / 10;

function toSvgPath(points, closed = true) {
  if (!points || points.length < 3) return '';
  const len = points.length;
  let d = `M${round1(points[0][0])} ${round1(points[0][1])}`;
  let a = points[1];
  let b = points[2];
  d += `Q${round1(a[0])} ${round1(a[1])} ${round1(avg(a[0], b[0]))} ${round1(avg(a[1], b[1]))}`;
  for (let i = 2; i < len - 1; i++) {
    a = points[i];
    b = points[i + 1];
    d += `T${round1(avg(a[0], b[0]))} ${round1(avg(a[1], b[1]))}`;
  }
  if (closed) d += 'Z';
  return d;
}

function strokePath(pts, opts) {
  return toSvgPath(getStroke(pts, { simulatePressure: true, last: true, ...opts }), true);
}

function wrapSvg(w, h, paths) {
  return `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 ${w} ${h}" width="${w}" height="${h}">${paths.join('')}</svg>`;
}

function sampleWave(x0, x1, yMid, amp, cycles, n = 44, phase = 0) {
  const out = [];
  for (let i = 0; i <= n; i++) {
    const t = i / n;
    const x = x0 + (x1 - x0) * t;
    const y = yMid + Math.sin(t * Math.PI * 2 * cycles + phase) * amp;
    const p = 0.35 + 0.5 * Math.sin(t * Math.PI);
    out.push([x, y, p]);
  }
  return out;
}

function sampleLine(x0, y0, x1, y1, bend = 0, n = 22) {
  const out = [];
  const dx = x1 - x0;
  const dy = y1 - y0;
  const dist = Math.hypot(dx, dy) || 1;
  const nx = -dy / dist;
  const ny = dx / dist;
  for (let i = 0; i <= n; i++) {
    const t = i / n;
    const arch = Math.sin(t * Math.PI) * bend;
    const x = x0 + dx * t + nx * arch;
    const y = y0 + dy * t + ny * arch;
    const p = 0.32 + 0.55 * Math.sin(t * Math.PI * 0.85 + 0.15);
    out.push([x, y, p]);
  }
  return out;
}

function sampleQuad(p0, p1, p2, n = 28) {
  const out = [];
  for (let i = 0; i <= n; i++) {
    const t = i / n;
    const u = 1 - t;
    const x = u * u * p0[0] + 2 * u * t * p1[0] + t * t * p2[0];
    const y = u * u * p0[1] + 2 * u * t * p1[1] + t * t * p2[1];
    out.push([x, y, 0.3 + 0.55 * Math.sin(t * Math.PI)]);
  }
  return out;
}

function sampleEllipseLoop(cx, cy, rx, ry, turns = 1.06, startDeg = -110, n = 52) {
  const out = [];
  const start = (startDeg * Math.PI) / 180;
  const total = Math.PI * 2 * turns;
  for (let i = 0; i <= n; i++) {
    const t = i / n;
    const ang = start + t * total;
    const wobble = 1 + 0.04 * Math.sin(t * 7.5);
    const x = cx + Math.cos(ang) * rx * wobble + t * 3;
    const y = cy + Math.sin(ang) * ry * (2 - wobble) + Math.sin(t * 5) * 2;
    out.push([x, y, 0.35 + 0.48 * Math.sin(t * Math.PI)]);
  }
  return out;
}

function arrowHeadPaths(tipX, tipY, angleRad, wingLen = 28, spread = 0.52, size = 10) {
  const lx = tipX - Math.cos(angleRad - spread) * wingLen;
  const ly = tipY - Math.sin(angleRad - spread) * wingLen;
  const rx = tipX - Math.cos(angleRad + spread) * wingLen;
  const ry = tipY - Math.sin(angleRad + spread) * wingLen;
  const d1 = strokePath(sampleLine(lx, ly, tipX + Math.cos(angleRad) * 2, tipY + Math.sin(angleRad) * 2, 2, 12), { size, thinning: 0.45 });
  const d2 = strokePath(sampleLine(rx, ry, tipX + Math.cos(angleRad) * 2, tipY + Math.sin(angleRad) * 2, -2, 12), { size, thinning: 0.45 });
  return [
    `<path fill="currentColor" d="${d1}"/>`,
    `<path fill="currentColor" d="${d2}"/>`,
  ];
}

function markerItem(slug, w, h, color, opacity, strokes, enName, tags) {
  const paths = strokes.map(({ pts, opts }) => {
    const d = strokePath(pts, { thinning: 0.15, smoothing: 0.7, streamline: 0.65, ...opts });
    return `<path fill="${color}" fill-opacity="${opacity}" d="${d}"/>`;
  });
  return {
    id: `shookshok-handdrawn:${slug}`,
    sourceId: 'shookshok-handdrawn',
    enName,
    tags: [...tags, 'marker', 'highlight', 'brush'],
    category: 'hand-drawn',
    style: 'hand-drawn',
    quality: 94,
    wantRecolorable: false,
    rawSvg: wrapSvg(w, h, paths),
  };
}

function inkItem(slug, w, h, strokes, category, enName, tags, quality = 94) {
  const paths = strokes.map((s) => {
    if (typeof s === 'string') return s;
    const d = strokePath(s.pts, { thinning: 0.5, smoothing: 0.55, streamline: 0.5, ...(s.opts || {}) });
    return `<path fill="currentColor" d="${d}"/>`;
  });
  return {
    id: `shookshok-handdrawn:${slug}`,
    sourceId: 'shookshok-handdrawn',
    enName,
    tags: [...tags, 'hand-drawn', 'pencil', 'brush'],
    category,
    style: 'hand-drawn',
    quality,
    wantRecolorable: true,
    rawSvg: wrapSvg(w, h, paths),
  };
}

export function collectHanddrawnPack() {
  const items = [];

  // 1. 형광펜 마커 스트로크 12종 (recolorable: false)
  items.push(
    markerItem('highlight-yellow-long', 240, 64, '#fde047', 0.62, [
      { pts: sampleLine(16, 33, 224, 30, -3, 26), opts: { size: 28, taperStart: 8, taperEnd: 10 } },
    ], 'yellow highlighter stroke', ['yellow', 'highlighter']),
    markerItem('highlight-pink-long', 240, 64, '#f9a8d4', 0.6, [
      { pts: sampleLine(16, 30, 224, 34, 3, 26), opts: { size: 28, taperStart: 8, taperEnd: 10 } },
    ], 'pink highlighter stroke', ['pink', 'highlighter']),
    markerItem('highlight-mint-long', 240, 64, '#6ee7b7', 0.58, [
      { pts: sampleLine(16, 32, 224, 31, -2.5, 26), opts: { size: 27, taperStart: 8, taperEnd: 10 } },
    ], 'mint highlighter stroke', ['mint', 'green', 'highlighter']),
    markerItem('highlight-blue-long', 240, 64, '#7dd3fc', 0.58, [
      { pts: sampleLine(16, 34, 224, 30, 2.5, 26), opts: { size: 27, taperStart: 8, taperEnd: 10 } },
    ], 'blue highlighter stroke', ['blue', 'highlighter']),
    markerItem('highlight-lime-short', 180, 64, '#bef264', 0.62, [
      { pts: sampleLine(16, 33, 164, 30, -2, 20), opts: { size: 26, taperStart: 7, taperEnd: 9 } },
    ], 'lime short highlighter', ['lime', 'green', 'short']),
    markerItem('highlight-peach-short', 180, 64, '#fdba74', 0.62, [
      { pts: sampleLine(16, 31, 164, 33, 2, 20), opts: { size: 26, taperStart: 7, taperEnd: 9 } },
    ], 'peach short highlighter', ['peach', 'orange', 'short']),
    markerItem('highlight-yellow-wave', 240, 72, '#fde047', 0.6, [
      { pts: sampleWave(16, 224, 36, 7, 2.2, 40), opts: { size: 18, taperStart: 6, taperEnd: 6 } },
    ], 'yellow wavy marker', ['yellow', 'wave']),
    markerItem('highlight-pink-curve', 220, 96, '#f472b6', 0.54, [
      { pts: sampleQuad([18, 66], [112, 18], [202, 62], 32), opts: { size: 22, taperStart: 8, taperEnd: 8 } },
    ], 'pink curved marker', ['pink', 'curve', 'arch']),
    markerItem('highlight-blue-double', 240, 84, '#38bdf8', 0.52, [
      { pts: sampleLine(18, 28, 220, 26, -2, 22), opts: { size: 16, taperStart: 5, taperEnd: 6 } },
      { pts: sampleLine(22, 56, 214, 54, 2, 22), opts: { size: 15, taperStart: 5, taperEnd: 6 } },
    ], 'blue double highlighter', ['blue', 'double', 'lines']),
    markerItem('highlight-yellow-circle', 220, 150, '#facc15', 0.52, [
      { pts: sampleEllipseLoop(110, 75, 86, 52, 1.07, -125, 52), opts: { size: 16, taperStart: 6, taperEnd: 6 } },
    ], 'yellow highlighter circle', ['yellow', 'circle', 'emphasis']),
    markerItem('highlight-mint-underline', 240, 64, '#34d399', 0.6, [
      { pts: sampleLine(14, 38, 226, 30, -4, 24), opts: { size: 15, taperStart: 5, taperEnd: 8 } },
    ], 'mint highlighter underline', ['mint', 'underline']),
    markerItem('highlight-pink-bracket', 120, 220, '#f472b6', 0.56, [
      { pts: [...sampleQuad([78, 24], [38, 24], [38, 60], 12), ...sampleLine(38, 60, 38, 160, 0, 12), ...sampleQuad([38, 160], [38, 196], [78, 196], 12)], opts: { size: 16 } },
    ], 'pink highlighter bracket', ['pink', 'bracket']),
  );

  // 2. 필압 손그림 화살표 16종 (recolorable: true, category: 'arrows')
  items.push(
    inkItem('arrow-brush-right', 240, 96, [
      { pts: sampleLine(20, 50, 206, 48, -5, 24), opts: { size: 10 } },
      ...arrowHeadPaths(212, 48, 0, 30, 0.54, 10),
    ], 'arrows', 'hand-drawn arrow right', ['arrow', 'right']),
    inkItem('arrow-brush-left', 240, 96, [
      { pts: sampleLine(220, 48, 34, 50, 5, 24), opts: { size: 10 } },
      ...arrowHeadPaths(28, 50, Math.PI, 30, 0.54, 10),
    ], 'arrows', 'hand-drawn arrow left', ['arrow', 'left']),
    inkItem('arrow-brush-up', 96, 240, [
      { pts: sampleLine(48, 218, 49, 34, -4, 24), opts: { size: 10 } },
      ...arrowHeadPaths(49, 28, -Math.PI / 2, 30, 0.54, 10),
    ], 'arrows', 'hand-drawn arrow up', ['arrow', 'up']),
    inkItem('arrow-brush-down', 96, 240, [
      { pts: sampleLine(48, 22, 49, 206, 4, 24), opts: { size: 10 } },
      ...arrowHeadPaths(49, 212, Math.PI / 2, 30, 0.54, 10),
    ], 'arrows', 'hand-drawn arrow down', ['arrow', 'down']),
    inkItem('arrow-curve-up', 220, 140, [
      { pts: sampleQuad([22, 114], [96, 22], [190, 50], 30), opts: { size: 10 } },
      ...arrowHeadPaths(194, 51, 0.28, 28, 0.55, 10),
    ], 'arrows', 'hand-drawn curved arrow up', ['arrow', 'curved', 'arc']),
    inkItem('arrow-curve-down', 220, 140, [
      { pts: sampleQuad([22, 30], [96, 118], [190, 90], 30), opts: { size: 10 } },
      ...arrowHeadPaths(194, 89, -0.28, 28, 0.55, 10),
    ], 'arrows', 'hand-drawn curved arrow down', ['arrow', 'curved', 'arc']),
    inkItem('arrow-diag-up-right', 200, 200, [
      { pts: sampleLine(26, 174, 166, 36, -8, 26), opts: { size: 10 } },
      ...arrowHeadPaths(170, 32, -Math.PI / 4, 30, 0.54, 10),
    ], 'arrows', 'hand-drawn diagonal arrow up', ['arrow', 'diagonal', 'up']),
    inkItem('arrow-diag-down-right', 200, 200, [
      { pts: sampleLine(26, 30, 166, 166, 8, 26), opts: { size: 10 } },
      ...arrowHeadPaths(170, 170, Math.PI / 4, 30, 0.54, 10),
    ], 'arrows', 'hand-drawn diagonal arrow down', ['arrow', 'diagonal', 'down']),
    inkItem('arrow-loop-right', 220, 180, [
      {
        pts: Array.from({ length: 46 }, (_, i) => {
          const t = i / 45;
          if (t < 0.72) {
            const a = Math.PI * 0.9 - (t / 0.72) * Math.PI * 1.95;
            return [84 + Math.cos(a) * 44 + t * 35, 92 + Math.sin(a) * 44, 0.5];
          }
          const k = (t - 0.72) / 0.28;
          return [95 + k * 95, 116 - k * 24, 0.55];
        }),
        opts: { size: 10 },
      },
      ...arrowHeadPaths(194, 91, -0.24, 28, 0.54, 10),
    ], 'arrows', 'hand-drawn loop arrow right', ['arrow', 'loop', 'curly']),
    inkItem('arrow-loop-left', 220, 180, [
      {
        pts: Array.from({ length: 46 }, (_, i) => {
          const t = i / 45;
          if (t < 0.72) {
            const a = Math.PI * 0.1 + (t / 0.72) * Math.PI * 1.95;
            return [136 + Math.cos(a) * 44 - t * 35, 92 + Math.sin(a) * 44, 0.5];
          }
          const k = (t - 0.72) / 0.28;
          return [125 - k * 95, 116 - k * 24, 0.55];
        }),
        opts: { size: 10 },
      },
      ...arrowHeadPaths(26, 91, Math.PI + 0.24, 28, 0.54, 10),
    ], 'arrows', 'hand-drawn loop arrow left', ['arrow', 'loop', 'curly']),
    inkItem('arrow-uturn-top', 200, 180, [
      { pts: [...sampleLine(48, 150, 48, 74, 0, 14), ...sampleQuad([48, 74], [100, 12], [152, 74], 20), ...sampleLine(152, 74, 152, 134, 0, 12)], opts: { size: 10 } },
      ...arrowHeadPaths(152, 140, Math.PI / 2, 26, 0.55, 10),
    ], 'arrows', 'hand-drawn u-turn arrow', ['arrow', 'return', 'uturn']),
    inkItem('arrow-uturn-bottom', 200, 180, [
      { pts: [...sampleLine(152, 34, 152, 110, 0, 14), ...sampleQuad([152, 110], [100, 168], [48, 110], 20), ...sampleLine(48, 110, 48, 46, 0, 12)], opts: { size: 10 } },
      ...arrowHeadPaths(48, 40, -Math.PI / 2, 26, 0.55, 10),
    ], 'arrows', 'hand-drawn reverse u-turn arrow', ['arrow', 'undo', 'back']),
    inkItem('arrow-double-horiz', 240, 96, [
      { pts: sampleLine(34, 48, 206, 48, -3, 24), opts: { size: 10 } },
      ...arrowHeadPaths(212, 48, 0, 26, 0.55, 10),
      ...arrowHeadPaths(28, 48, Math.PI, 26, 0.55, 10),
    ], 'arrows', 'hand-drawn bidirectional horizontal arrow', ['arrow', 'both', 'horizontal']),
    inkItem('arrow-double-vert', 96, 240, [
      { pts: sampleLine(48, 34, 48, 206, 3, 24), opts: { size: 10 } },
      ...arrowHeadPaths(48, 212, Math.PI / 2, 26, 0.55, 10),
      ...arrowHeadPaths(48, 28, -Math.PI / 2, 26, 0.55, 10),
    ], 'arrows', 'hand-drawn bidirectional vertical arrow', ['arrow', 'both', 'vertical']),
    inkItem('arrow-dashed-right', 240, 96, [
      { pts: sampleLine(18, 49, 54, 48, 0, 8), opts: { size: 10 } },
      { pts: sampleLine(74, 48, 114, 47, -1, 8), opts: { size: 10 } },
      { pts: sampleLine(134, 47, 198, 48, -1, 12), opts: { size: 10 } },
      ...arrowHeadPaths(206, 48, 0, 28, 0.54, 10),
    ], 'arrows', 'hand-drawn dashed arrow', ['arrow', 'dashed', 'right']),
    inkItem('arrow-split-branch', 220, 180, [
      { pts: sampleQuad([24, 92], [88, 92], [186, 44], 24), opts: { size: 9.5 } },
      { pts: sampleQuad([88, 92], [128, 126], [186, 138], 18), opts: { size: 9.5 } },
      ...arrowHeadPaths(192, 42, -0.35, 24, 0.52, 9.5),
      ...arrowHeadPaths(192, 139, 0.25, 24, 0.52, 9.5),
    ], 'arrows', 'hand-drawn branch arrow', ['arrow', 'branch', 'split']),
  );

  // 3. 강조 밑줄·선 10종 (recolorable: true, category: 'hand-drawn')
  items.push(
    inkItem('underline-single-bold', 240, 64, [
      { pts: sampleLine(14, 38, 226, 28, -6, 28), opts: { size: 10, taperStart: 4, taperEnd: 12 } },
    ], 'hand-drawn', 'hand-drawn bold underline', ['underline', 'line', 'emphasis']),
    inkItem('underline-double-drawn', 240, 76, [
      { pts: sampleLine(16, 28, 224, 24, -3, 24), opts: { size: 8 } },
      { pts: sampleLine(24, 48, 214, 44, -2, 24), opts: { size: 7.5 } },
    ], 'hand-drawn', 'hand-drawn double underline', ['underline', 'double']),
    inkItem('underline-wavy-smooth', 240, 72, [
      { pts: sampleWave(16, 224, 36, 9, 3.5, 48), opts: { size: 8.5 } },
    ], 'hand-drawn', 'hand-drawn wavy underline', ['underline', 'wave', 'squiggly']),
    inkItem('underline-zigzag-sharp', 240, 72, [
      {
        pts: Array.from({ length: 13 }, (_, i) => [16 + i * 17.3, i % 2 === 0 ? 48 : 22, 0.55]),
        opts: { size: 8.5, streamline: 0.2 },
      },
    ], 'hand-drawn', 'hand-drawn zigzag underline', ['underline', 'zigzag']),
    inkItem('underline-swoosh-check', 220, 96, [
      { pts: sampleQuad([18, 60], [116, 76], [202, 26], 30), opts: { size: 11, taperStart: 6, taperEnd: 18 } },
    ], 'hand-drawn', 'hand-drawn swoosh underline', ['swoosh', 'underline']),
    inkItem('line-strikethrough-slash', 240, 84, [
      { pts: sampleLine(18, 60, 222, 24, 4, 24), opts: { size: 10, taperStart: 4, taperEnd: 8 } },
    ], 'hand-drawn', 'hand-drawn strikethrough slash', ['strikethrough', 'slash', 'delete']),
    inkItem('line-divider-brush', 240, 64, [
      { pts: sampleLine(14, 32, 226, 32, 0, 24), opts: { size: 9, taperStart: 14, taperEnd: 14 } },
    ], 'hand-drawn', 'hand-drawn brush divider', ['divider', 'line']),
    inkItem('line-arc-parabola', 220, 120, [
      { pts: sampleQuad([18, 96], [110, 12], [202, 96], 32), opts: { size: 9.5 } },
    ], 'hand-drawn', 'hand-drawn arc curve', ['arc', 'curve', 'parabola']),
    inkItem('underline-taper-fast', 240, 64, [
      { pts: [...sampleLine(18, 26, 222, 24, -2, 18), ...sampleLine(222, 24, 52, 42, 1, 14)], opts: { size: 8, taperEnd: 18 } },
    ], 'hand-drawn', 'hand-drawn return underline', ['underline', 'emphasis']),
    inkItem('line-cross-mark', 180, 180, [
      { pts: sampleLine(34, 34, 146, 146, 4, 18), opts: { size: 13 } },
      { pts: sampleLine(144, 34, 36, 146, -4, 18), opts: { size: 13 } },
    ], 'hand-drawn', 'hand-drawn cross mark', ['cross', 'x', 'wrong']),
  );

  // 4. 손그림 강조 기호·프레임 18종 (recolorable: true)
  const starPts = [];
  for (let i = 0; i <= 10; i++) {
    const r = i % 2 === 0 ? 74 : 31;
    const a = -Math.PI / 2 + (i * Math.PI) / 5;
    starPts.push([100 + Math.cos(a) * r, 104 + Math.sin(a) * r, 0.55]);
  }
  const heartPts = [];
  for (let i = 0; i <= 42; i++) {
    const t = (i / 42) * Math.PI * 2;
    const hx = 16 * Math.pow(Math.sin(t), 3);
    const hy = -(13 * Math.cos(t) - 5 * Math.cos(2 * t) - 2 * Math.cos(3 * t) - Math.cos(4 * t));
    heartPts.push([100 + hx * 4.4, 102 + hy * 4.4, 0.55]);
  }

  items.push(
    inkItem('emph-circle-loop', 200, 200, [
      { pts: sampleEllipseLoop(100, 100, 74, 72, 1.08, -110, 52), opts: { size: 10.5 } },
    ], 'hand-drawn', 'hand-drawn circle loop', ['circle', 'loop', 'emphasis']),
    inkItem('emph-circle-double', 200, 200, [
      { pts: sampleEllipseLoop(100, 100, 74, 70, 2.02, -95, 76), opts: { size: 8.5 } },
    ], 'hand-drawn', 'hand-drawn double circle', ['circle', 'double', 'emphasis']),
    inkItem('emph-oval-wide', 240, 150, [
      { pts: sampleEllipseLoop(120, 75, 98, 52, 1.07, -140, 52), opts: { size: 10 } },
    ], 'hand-drawn', 'hand-drawn wide oval', ['oval', 'circle', 'highlight']),
    inkItem('doodle-star-drawn', 200, 200, [
      { pts: starPts, opts: { size: 10, streamline: 0.25 } },
    ], 'shapes', 'hand-drawn star', ['star', 'rating']),
    inkItem('doodle-heart-drawn', 200, 200, [
      { pts: heartPts, opts: { size: 10 } },
    ], 'shapes', 'hand-drawn heart', ['heart', 'love']),
    inkItem('emph-checkmark-bold', 200, 200, [
      { pts: [...sampleLine(34, 104, 82, 152, 3, 12), ...sampleLine(82, 152, 168, 44, -4, 16)], opts: { size: 15, taperStart: 5, taperEnd: 10 } },
    ], 'hand-drawn', 'hand-drawn checkmark', ['check', 'correct', 'ok']),
    inkItem('emph-exclamation', 120, 220, [
      { pts: sampleLine(60, 26, 58, 138, 2, 18), opts: { size: 15, taperEnd: 6 } },
      { pts: sampleEllipseLoop(59, 178, 8, 8, 1.0, 0, 16), opts: { size: 12 } },
    ], 'hand-drawn', 'hand-drawn exclamation mark', ['exclamation', 'important', 'alert']),
    inkItem('emph-question', 160, 220, [
      { pts: [...sampleQuad([44, 62], [80, 22], [114, 58], 16), ...sampleQuad([114, 58], [118, 96], [76, 114], 14), ...sampleLine(76, 114, 78, 144, 0, 8)], opts: { size: 14 } },
      { pts: sampleEllipseLoop(79, 178, 8, 8, 1.0, 0, 16), opts: { size: 12 } },
    ], 'hand-drawn', 'hand-drawn question mark', ['question', 'ask', 'help']),
    inkItem('emph-brace-left', 110, 220, [
      { pts: [...sampleQuad([78, 24], [46, 28], [46, 72], 14), ...sampleQuad([46, 72], [46, 106], [22, 110], 10), ...sampleQuad([22, 110], [46, 114], [46, 148], 10), ...sampleQuad([46, 148], [46, 192], [78, 196], 14)], opts: { size: 11 } },
    ], 'hand-drawn', 'hand-drawn left curly brace', ['brace', 'bracket', 'group']),
    inkItem('emph-brace-right', 110, 220, [
      { pts: [...sampleQuad([32, 24], [64, 28], [64, 72], 14), ...sampleQuad([64, 72], [64, 106], [88, 110], 10), ...sampleQuad([88, 110], [64, 114], [64, 148], 10), ...sampleQuad([64, 148], [64, 192], [32, 196], 14)], opts: { size: 11 } },
    ], 'hand-drawn', 'hand-drawn right curly brace', ['brace', 'bracket', 'group']),
    inkItem('emph-bracket-left', 110, 220, [
      { pts: [...sampleLine(80, 24, 34, 26, 0, 10), ...sampleLine(34, 26, 36, 194, -2, 20), ...sampleLine(36, 194, 82, 196, 0, 10)], opts: { size: 11, streamline: 0.3 } },
    ], 'hand-drawn', 'hand-drawn left square bracket', ['bracket', 'left']),
    inkItem('emph-bracket-right', 110, 220, [
      { pts: [...sampleLine(30, 24, 76, 26, 0, 10), ...sampleLine(76, 26, 74, 194, 2, 20), ...sampleLine(74, 194, 28, 196, 0, 10)], opts: { size: 11, streamline: 0.3 } },
    ], 'hand-drawn', 'hand-drawn right square bracket', ['bracket', 'right']),
    inkItem('doodle-speech-bubble', 240, 190, [
      {
        pts: [
          ...sampleEllipseLoop(120, 84, 96, 58, 0.86, 115, 44),
          ...sampleLine(68, 132, 42, 170, 2, 10),
          ...sampleLine(42, 170, 96, 140, -2, 10),
        ],
        opts: { size: 9.5 },
      },
    ], 'shapes', 'hand-drawn speech bubble', ['speech', 'bubble', 'talk']),
    inkItem('doodle-thought-cloud', 240, 190, [
      { pts: [...sampleQuad([58, 128], [22, 106], [48, 72], 14), ...sampleQuad([48, 72], [58, 28], [104, 36], 14), ...sampleQuad([104, 36], [142, 14], [176, 48], 14), ...sampleQuad([176, 48], [218, 62], [198, 106], 14), ...sampleQuad([198, 106], [192, 142], [144, 134], 14), ...sampleQuad([144, 134], [96, 146], [58, 128], 14)], opts: { size: 9.5 } },
      { pts: sampleEllipseLoop(66, 158, 11, 9, 1.05, 0, 16), opts: { size: 7.5 } },
      { pts: sampleEllipseLoop(42, 174, 7, 6, 1.05, 0, 14), opts: { size: 6.5 } },
    ], 'shapes', 'hand-drawn thought cloud', ['thought', 'cloud', 'idea']),
    inkItem('frame-drawn-box', 240, 180, [
      { pts: [...sampleLine(24, 24, 216, 22, -2, 16), ...sampleLine(216, 22, 214, 156, 2, 14), ...sampleLine(214, 156, 22, 158, 2, 16), ...sampleLine(22, 158, 26, 24, -2, 14)], opts: { size: 9.5, streamline: 0.35 } },
    ], 'shapes', 'hand-drawn box frame', ['frame', 'box', 'border']),
    inkItem('frame-rounded-pill', 240, 140, [
      {
        pts: [
          ...sampleLine(64, 24, 176, 24, -2, 14),
          ...sampleQuad([176, 24], [220, 70], [176, 116], 16),
          ...sampleLine(176, 116, 64, 116, 2, 14),
          ...sampleQuad([64, 116], [20, 70], [64, 24], 16),
        ],
        opts: { size: 9.5 },
      },
    ], 'shapes', 'hand-drawn pill frame', ['frame', 'pill', 'badge']),
    inkItem('frame-ribbon-banner', 240, 120, [
      { pts: [...sampleLine(44, 24, 196, 24, -2, 14), ...sampleLine(196, 24, 196, 82, 0, 10), ...sampleLine(196, 82, 44, 82, 2, 14), ...sampleLine(44, 82, 44, 24, 0, 10)], opts: { size: 8.5 } },
      { pts: [...sampleLine(44, 42, 18, 42, 0, 8), ...sampleLine(18, 42, 32, 68, 0, 8), ...sampleLine(32, 68, 18, 96, 0, 8), ...sampleLine(18, 96, 62, 96, 0, 8), ...sampleLine(62, 96, 62, 82, 0, 6)], opts: { size: 8 } },
      { pts: [...sampleLine(196, 42, 222, 42, 0, 8), ...sampleLine(222, 42, 208, 68, 0, 8), ...sampleLine(208, 68, 222, 96, 0, 8), ...sampleLine(222, 96, 178, 96, 0, 8), ...sampleLine(178, 96, 178, 82, 0, 6)], opts: { size: 8 } },
    ], 'shapes', 'hand-drawn ribbon banner', ['ribbon', 'banner', 'title']),
    inkItem('doodle-crown-drawn', 220, 160, [
      {
        pts: [
          ...sampleLine(26, 44, 42, 132, 0, 12),
          ...sampleLine(42, 132, 178, 132, 2, 16),
          ...sampleLine(178, 132, 194, 44, 0, 12),
          ...sampleLine(194, 44, 146, 86, 0, 10),
          ...sampleLine(146, 86, 110, 26, 0, 12),
          ...sampleLine(110, 26, 74, 86, 0, 12),
          ...sampleLine(74, 86, 26, 44, 0, 10),
        ],
        opts: { size: 9.5, streamline: 0.3 },
      },
    ], 'shapes', 'hand-drawn crown', ['crown', 'king', 'winner']),
  );

  return items;
}
