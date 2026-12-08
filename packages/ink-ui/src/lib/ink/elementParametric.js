// L1 파라미터 요소 생성기 & 2D Canvas 순수 벡터 렌더러 (DOM/외부 폰트 의존 0, 크기 무관 무손실).
import rough from 'roughjs/bundled/rough.esm.js';

const HANGUL_SEQ = ['가', '나', '다', '라', '마', '바', '사', '아', '자', '차', '카', '타', '파', '하'];
const roughGen = rough.generator();

/** @type {Record<string, string>} */
export const CHECK_STAMP_SYMBOLS = Object.freeze({
  check: '✔',
  cross: '✘',
  star: '★',
  question: '?',
  exclaim: '!',
  'circle-ok': '◎',
});

/** @param {number} n */
export function formatStampText(n, format = 'arabic') {
  const num = Math.max(1, Math.min(999, Math.round(Number.isFinite(n) ? n : 1)));
  switch (format) {
    case 'paren':
      return `(${num})`;
    case 'bracket':
      return `[${num}]`;
    case 'circled':
      return num <= 20 ? String.fromCodePoint(0x2460 + num - 1) : `(${num})`;
    case 'circled-filled':
      if (num <= 10) return String.fromCodePoint(0x2776 + num - 1);
      if (num <= 20) return String.fromCodePoint(0x24eb + num - 11);
      return `[${num}]`;
    case 'step':
      return `Step ${num}`;
    case 'zero2':
      return String(num).padStart(2, '0');
    case 'alpha': {
      const idx = (num - 1) % 26;
      const rep = Math.floor((num - 1) / 26);
      const ch = String.fromCharCode(65 + idx);
      return rep > 0 ? `${ch}${rep}` : ch;
    }
    case 'hangul': {
      const idx = (num - 1) % HANGUL_SEQ.length;
      const rep = Math.floor((num - 1) / HANGUL_SEQ.length);
      return rep > 0 ? `${HANGUL_SEQ[idx]}${rep}` : HANGUL_SEQ[idx];
    }
    case 'arabic':
    default:
      return String(num);
  }
}

/** @param {string} hex */
function hexToRgb(hex) {
  const m = /^#?([0-9a-fA-F]{6})$/.exec(String(hex ?? '').trim());
  if (!m) return { r: 229, g: 72, b: 77 };
  const v = parseInt(m[1], 16);
  return { r: (v >> 16) & 255, g: (v >> 8) & 255, b: v & 255 };
}

/** @param {string} hex @param {number} alpha */
function rgba(hex, alpha) {
  const { r, g, b } = hexToRgb(hex);
  return `rgba(${r}, ${g}, ${b}, ${alpha})`;
}

/** @param {string} hex @param {number} factor */
function tintHex(hex, factor = 0.85) {
  const { r, g, b } = hexToRgb(hex);
  const mix = (c) => Math.min(255, Math.max(0, Math.round(c + (255 - c) * factor)));
  return `rgb(${mix(r)}, ${mix(g)}, ${mix(b)})`;
}

/** @param {string} hex @param {number} factor */
function shadeHex(hex, factor = 0.28) {
  const { r, g, b } = hexToRgb(hex);
  const mix = (c) => Math.max(0, Math.round(c * (1 - factor)));
  return `rgb(${mix(r)}, ${mix(g)}, ${mix(b)})`;
}

/** @param {string} hex */
function contrastInk(hex) {
  const { r, g, b } = hexToRgb(hex);
  const lum = (0.299 * r + 0.587 * g + 0.114 * b) / 255;
  return lum > 0.62 ? '#141416' : '#FFFFFF';
}

/**
 * Offscreen/Node mock 컨텍스트 호환 둥근 사각형 패스.
 * @param {any} ctx
 * @param {number} x @param {number} y @param {number} w @param {number} h @param {number} r
 */
function traceRoundRect(ctx, x, y, w, h, r) {
  const rad = Math.max(0, Math.min(r, Math.abs(w) / 2, Math.abs(h) / 2));
  ctx.beginPath();
  ctx.moveTo(x + rad, y);
  ctx.lineTo(x + w - rad, y);
  ctx.quadraticCurveTo(x + w, y, x + w, y + rad);
  ctx.lineTo(x + w, y + h - rad);
  ctx.quadraticCurveTo(x + w, y + h, x + w - rad, y + h);
  ctx.lineTo(x + rad, y + h);
  ctx.quadraticCurveTo(x, y + h, x, y + h - rad);
  ctx.lineTo(x, y + rad);
  ctx.quadraticCurveTo(x, y, x + rad, y);
  ctx.closePath();
}

/** @param {any} ctx @param {number} cx @param {number} cy @param {number} rx @param {number} ry */
function traceEllipse(ctx, cx, cy, rx, ry) {
  ctx.beginPath();
  if (typeof ctx.ellipse === 'function') {
    ctx.ellipse(cx, cy, Math.max(0.5, rx), Math.max(0.5, ry), 0, 0, Math.PI * 2);
  } else if (typeof ctx.arc === 'function') {
    ctx.arc(cx, cy, Math.max(0.5, Math.min(rx, ry)), 0, Math.PI * 2);
  } else {
    traceRoundRect(ctx, cx - rx, cy - ry, rx * 2, ry * 2, Math.min(rx, ry));
  }
}

/** @param {any} ctx @param {any} drawable */
function drawRoughDrawable(ctx, drawable) {
  for (const set of drawable.sets || []) {
    if (set.type === 'path' || set.type === 'fillSketch' || set.type === 'fillPath') {
      ctx.beginPath();
      for (const op of set.ops || []) {
        const d = op.data;
        if (op.op === 'move') ctx.moveTo(d[0], d[1]);
        else if (op.op === 'lineTo') ctx.lineTo(d[0], d[1]);
        else if (op.op === 'bcurveTo') ctx.bezierCurveTo?.(d[0], d[1], d[2], d[3], d[4], d[5]) ?? ctx.lineTo(d[4], d[5]);
      }
      if (set.type === 'fillPath') ctx.fill();
      else ctx.stroke();
    }
  }
}

/**
 * @param {any} ctx
 * @param {{ x: number, y: number, w: number, h: number, params?: Record<string, any> }} item
 * @param {string} mainHex
 * @param {boolean} isDarkBg
 */
export function drawParametricElement(ctx, item, mainHex, isDarkBg = false) {
  const { x, y, w, h } = item;
  if (!(w > 0) || !(h > 0)) return;
  const p = item.params ?? {};
  const tpl = p.tpl ?? 'badge-num';
  const lw = Math.max(1.5, Math.min(w, h) * 0.055);
  const paperHex = isDarkBg ? '#23262E' : '#FFFFFF';
  const paperText = isDarkBg ? '#F7F8FA' : '#141416';

  if (tpl === 'badge-num') {
    const label = String(p.text ?? formatStampText(p.number ?? 1, p.format ?? 'arabic'));
    const style = p.style ?? 'filled';
    const isStep = label.length >= 4 || w / h > 1.35;
    if (style === 'filled') {
      ctx.fillStyle = mainHex;
      if (isStep) traceRoundRect(ctx, x, y, w, h, Math.min(w, h) * 0.45);
      else traceEllipse(ctx, x + w / 2, y + h / 2, w / 2, h / 2);
      ctx.fill();
      ctx.fillStyle = contrastInk(mainHex);
    } else if (style === 'double') {
      ctx.fillStyle = paperHex;
      ctx.strokeStyle = mainHex;
      ctx.lineWidth = lw;
      traceEllipse(ctx, x + w / 2, y + h / 2, w / 2 - lw / 2, h / 2 - lw / 2);
      ctx.fill();
      ctx.stroke();
      ctx.lineWidth = Math.max(1, lw * 0.45);
      traceEllipse(ctx, x + w / 2, y + h / 2, Math.max(2, w / 2 - lw * 1.6), Math.max(2, h / 2 - lw * 1.6));
      ctx.stroke();
      ctx.fillStyle = mainHex;
    } else if (style === 'paren-badge') {
      ctx.fillStyle = tintHex(mainHex, isDarkBg ? 0.12 : 0.86);
      ctx.strokeStyle = mainHex;
      ctx.lineWidth = lw;
      traceRoundRect(ctx, x + lw / 2, y + lw / 2, w - lw, h - lw, Math.min(w, h) * 0.42);
      ctx.fill();
      ctx.stroke();
      ctx.fillStyle = isDarkBg ? '#FFFFFF' : shadeHex(mainHex, 0.32);
    } else if (style === 'tag') {
      ctx.fillStyle = mainHex;
      traceRoundRect(ctx, x, y, w, h, Math.min(w, h) * 0.22);
      ctx.fill();
      ctx.fillStyle = contrastInk(mainHex);
    } else if (style === 'bubble-tag') {
      const bodyH = h * 0.82;
      ctx.fillStyle = mainHex;
      traceRoundRect(ctx, x, y, w, bodyH, Math.min(w, bodyH) * 0.28);
      ctx.fill();
      ctx.beginPath();
      ctx.moveTo(x + w * 0.38, y + bodyH - 1);
      ctx.lineTo(x + w * 0.5, y + h);
      ctx.lineTo(x + w * 0.62, y + bodyH - 1);
      ctx.closePath();
      ctx.fill();
      ctx.fillStyle = contrastInk(mainHex);
      drawCenteredFitText(ctx, label, x, y, w, bodyH, 0.56);
      return;
    } else if (style === 'ribbon') {
      const notch = Math.min(w * 0.14, h * 0.3);
      ctx.fillStyle = mainHex;
      ctx.beginPath();
      ctx.moveTo(x, y);
      ctx.lineTo(x + w, y);
      ctx.lineTo(x + w - notch, y + h / 2);
      ctx.lineTo(x + w, y + h);
      ctx.lineTo(x, y + h);
      ctx.closePath();
      ctx.fill();
      ctx.fillStyle = contrastInk(mainHex);
    } else {
      ctx.fillStyle = mainHex;
      traceEllipse(ctx, x + w / 2, y + h / 2, w / 2, h / 2);
      ctx.fill();
      ctx.fillStyle = contrastInk(mainHex);
    }
    drawCenteredFitText(ctx, label, x, y, w, h, 0.54);
    return;
  }

  if (tpl === 'stamp-mark') {
    const sym = String(p.symbol ?? CHECK_STAMP_SYMBOLS[p.variant ?? 'check'] ?? '✔');
    const filled = p.filled !== false;
    if (filled) {
      ctx.fillStyle = rgba(mainHex, isDarkBg ? 0.22 : 0.13);
      ctx.strokeStyle = mainHex;
      ctx.lineWidth = lw;
      traceEllipse(ctx, x + w / 2, y + h / 2, w / 2 - lw / 2, h / 2 - lw / 2);
      ctx.fill();
      ctx.stroke();
    }
    ctx.fillStyle = mainHex;
    drawCenteredFitText(ctx, sym, x, y, w, h, 0.58);
    return;
  }

  if (tpl === 'speech-bubble') {
    const tail = p.tail ?? 'sw';
    const padX = tail === 'w' || tail === 'e' ? w * 0.14 : 0;
    const padY = tail.startsWith('n') || tail.startsWith('s') ? h * 0.18 : 0;
    const bx = x + (tail === 'w' ? padX : 0);
    const by = y + (tail.startsWith('n') ? padY : 0);
    const bw = Math.max(8, w - padX);
    const bh = Math.max(8, h - padY);
    const rad = Math.min(bw, bh) * 0.22;

    ctx.fillStyle = paperHex;
    ctx.strokeStyle = mainHex;
    ctx.lineWidth = Math.max(2, lw * 0.85);
    traceRoundRect(ctx, bx, by, bw, bh, rad);
    ctx.fill();
    ctx.stroke();

    // 꼬리 삼각형
    ctx.beginPath();
    if (tail === 'sw' || tail === 's' || tail === 'se') {
      const cx = tail === 'sw' ? bx + bw * 0.28 : tail === 'se' ? bx + bw * 0.72 : bx + bw * 0.5;
      const tipX = tail === 'sw' ? bx + bw * 0.18 : tail === 'se' ? bx + bw * 0.82 : cx;
      ctx.moveTo(cx - bw * 0.08, by + bh - 1);
      ctx.lineTo(tipX, y + h);
      ctx.lineTo(cx + bw * 0.08, by + bh - 1);
    } else if (tail === 'nw' || tail === 'n' || tail === 'ne') {
      const cx = tail === 'nw' ? bx + bw * 0.28 : tail === 'ne' ? bx + bw * 0.72 : bx + bw * 0.5;
      const tipX = tail === 'nw' ? bx + bw * 0.18 : tail === 'ne' ? bx + bw * 0.82 : cx;
      ctx.moveTo(cx - bw * 0.08, by + 1);
      ctx.lineTo(tipX, y);
      ctx.lineTo(cx + bw * 0.08, by + 1);
    } else if (tail === 'w') {
      ctx.moveTo(bx + 1, by + bh * 0.42);
      ctx.lineTo(x, by + bh * 0.52);
      ctx.lineTo(bx + 1, by + bh * 0.62);
    } else if (tail === 'e') {
      ctx.moveTo(bx + bw - 1, by + bh * 0.42);
      ctx.lineTo(x + w, by + bh * 0.52);
      ctx.lineTo(bx + bw - 1, by + bh * 0.62);
    }
    ctx.closePath();
    ctx.fill();
    ctx.stroke();
    // 내부 이음선 덮기
    ctx.fillStyle = paperHex;
    ctx.fillRect(bx + rad * 0.4, by + 2, Math.max(1, bw - rad * 0.8), Math.max(1, bh - 4));
    if (p.text) {
      ctx.fillStyle = paperText;
      drawCenteredFitText(ctx, String(p.text), bx + 8, by + 4, Math.max(8, bw - 16), Math.max(8, bh - 8), 0.32);
    }
    return;
  }

  if (tpl === 'thought-bubble') {
    const bw = w;
    const bh = h * 0.76;
    ctx.fillStyle = paperHex;
    ctx.strokeStyle = mainHex;
    ctx.lineWidth = Math.max(2, lw * 0.85);
    const puffs = [
      [x + bw * 0.3, y + bh * 0.42, bw * 0.22, bh * 0.36],
      [x + bw * 0.52, y + bh * 0.36, bw * 0.25, bh * 0.36],
      [x + bw * 0.72, y + bh * 0.48, bw * 0.22, bh * 0.34],
      [x + bw * 0.24, y + bh * 0.62, bw * 0.21, bh * 0.32],
      [x + bw * 0.54, y + bh * 0.65, bw * 0.28, bh * 0.31],
    ];
    for (const [cx, cy, rx, ry] of puffs) {
      traceEllipse(ctx, cx, cy, rx, ry);
      ctx.fill();
      ctx.stroke();
    }
    for (const [cx, cy, rx, ry] of puffs) {
      traceEllipse(ctx, cx, cy, Math.max(1, rx - lw), Math.max(1, ry - lw));
      ctx.fill();
    }
    traceEllipse(ctx, x + w * 0.3, y + h * 0.82, w * 0.055, h * 0.055);
    ctx.fill();
    ctx.stroke();
    traceEllipse(ctx, x + w * 0.22, y + h * 0.93, w * 0.035, h * 0.035);
    ctx.fill();
    ctx.stroke();
    if (p.text) {
      ctx.fillStyle = paperText;
      drawCenteredFitText(ctx, String(p.text), x + w * 0.14, y + h * 0.14, w * 0.72, bh * 0.72, 0.32);
    }
    return;
  }

  if (tpl === 'callout-box') {
    const rad = Math.min(w, h) * 0.14;
    ctx.fillStyle = tintHex(mainHex, isDarkBg ? 0.08 : 0.9);
    ctx.strokeStyle = mainHex;
    ctx.lineWidth = Math.max(1.5, lw * 0.7);
    traceRoundRect(ctx, x, y, w, h, rad);
    ctx.fill();
    ctx.stroke();
    ctx.fillStyle = mainHex;
    const barW = Math.max(4, Math.min(10, w * 0.045));
    traceRoundRect(ctx, x + lw * 0.5, y + lw * 0.5, barW, h - lw, barW / 2);
    ctx.fill();
    if (p.text) {
      ctx.fillStyle = isDarkBg ? '#FFFFFF' : '#141416';
      drawCenteredFitText(ctx, String(p.text), x + barW + 10, y + 6, Math.max(10, w - barW - 18), Math.max(10, h - 12), 0.32);
    }
    return;
  }

  if (tpl === 'sticky-note') {
    const variant = p.variant ?? 'folded';
    const noteBg = tintHex(mainHex, isDarkBg ? 0.18 : 0.78);
    const foldBg = shadeHex(mainHex, 0.15);
    const fold = Math.min(w, h) * 0.22;
    ctx.fillStyle = noteBg;
    ctx.strokeStyle = rgba(mainHex, 0.45);
    ctx.lineWidth = 1.5;
    if (variant === 'folded') {
      ctx.beginPath();
      ctx.moveTo(x, y);
      ctx.lineTo(x + w, y);
      ctx.lineTo(x + w, y + h - fold);
      ctx.lineTo(x + w - fold, y + h);
      ctx.lineTo(x, y + h);
      ctx.closePath();
      ctx.fill();
      ctx.stroke();
      ctx.fillStyle = foldBg;
      ctx.beginPath();
      ctx.moveTo(x + w - fold, y + h - fold);
      ctx.lineTo(x + w, y + h - fold);
      ctx.lineTo(x + w - fold, y + h);
      ctx.closePath();
      ctx.fill();
    } else {
      traceRoundRect(ctx, x, y + h * 0.06, w, h * 0.94, 4);
      ctx.fill();
      ctx.stroke();
      if (variant === 'tape') {
        ctx.fillStyle = rgba('#FDE047', 0.65);
        ctx.fillRect(x + w * 0.34, y, w * 0.32, Math.max(8, h * 0.14));
      } else {
        ctx.fillStyle = mainHex;
        traceEllipse(ctx, x + w / 2, y + h * 0.09, Math.max(4, w * 0.055), Math.max(4, h * 0.055));
        ctx.fill();
      }
    }
    if (p.text) {
      ctx.fillStyle = isDarkBg ? '#FFFFFF' : '#141416';
      drawCenteredFitText(ctx, String(p.text), x + 10, y + h * 0.18, Math.max(10, w - 20), Math.max(10, h * 0.68), 0.28);
    }
    return;
  }

  if (tpl === 'ribbon-banner') {
    const sideW = Math.min(w * 0.16, 36);
    const wingY = y + h * 0.18;
    const wingH = h * 0.72;
    ctx.fillStyle = shadeHex(mainHex, 0.25);
    // 왼쪽 꼬리
    ctx.beginPath();
    ctx.moveTo(x, wingY);
    ctx.lineTo(x + sideW * 1.15, wingY);
    ctx.lineTo(x + sideW * 1.15, wingY + wingH);
    ctx.lineTo(x, wingY + wingH);
    ctx.lineTo(x + sideW * 0.38, wingY + wingH / 2);
    ctx.closePath();
    ctx.fill();
    // 오른쪽 꼬리
    ctx.beginPath();
    ctx.moveTo(x + w, wingY);
    ctx.lineTo(x + w - sideW * 1.15, wingY);
    ctx.lineTo(x + w - sideW * 1.15, wingY + wingH);
    ctx.lineTo(x + w, wingY + wingH);
    ctx.lineTo(x + w - sideW * 0.38, wingY + wingH / 2);
    ctx.closePath();
    ctx.fill();
    // 중앙 배너
    ctx.fillStyle = mainHex;
    traceRoundRect(ctx, x + sideW * 0.75, y, Math.max(12, w - sideW * 1.5), h * 0.82, 6);
    ctx.fill();
    ctx.fillStyle = contrastInk(mainHex);
    if (p.text) {
      drawCenteredFitText(ctx, String(p.text), x + sideW, y + 2, Math.max(10, w - sideW * 2), h * 0.78, 0.48);
    }
    return;
  }

  if (tpl === 'bracket') {
    const kind = p.variant === 'square' ? 'square' : 'curly';
    const side = p.side === 'right' ? 'right' : 'left';
    ctx.strokeStyle = mainHex;
    ctx.lineWidth = Math.max(2, Math.min(w, h) * 0.1);
    ctx.lineCap = 'round';
    ctx.lineJoin = 'round';
    ctx.beginPath();
    if (kind === 'square') {
      const ix = side === 'left' ? x + w * 0.82 : x + w * 0.18;
      const ox = side === 'left' ? x + w * 0.18 : x + w * 0.82;
      ctx.moveTo(ix, y + lw);
      ctx.lineTo(ox, y + lw);
      ctx.lineTo(ox, y + h - lw);
      ctx.lineTo(ix, y + h - lw);
    } else {
      const ix = side === 'left' ? x + w * 0.82 : x + w * 0.18;
      const mx = x + w * 0.5;
      const tipX = side === 'left' ? x + w * 0.12 : x + w * 0.88;
      ctx.moveTo(ix, y + lw);
      ctx.quadraticCurveTo(mx, y + lw, mx, y + h * 0.25);
      ctx.lineTo(mx, y + h * 0.42);
      ctx.quadraticCurveTo(mx, y + h * 0.5, tipX, y + h * 0.5);
      ctx.quadraticCurveTo(mx, y + h * 0.5, mx, y + h * 0.58);
      ctx.lineTo(mx, y + h * 0.75);
      ctx.quadraticCurveTo(mx, y + h - lw, ix, y + h - lw);
    }
    ctx.stroke();
    return;
  }

  if (tpl === 'simple-table') {
    const rows = Math.max(2, Math.min(5, Number(p.rows ?? 3)));
    const cols = Math.max(2, Math.min(5, Number(p.cols ?? 3)));
    const cw = w / cols;
    const ch = h / rows;
    ctx.fillStyle = paperHex;
    traceRoundRect(ctx, x, y, w, h, 8);
    ctx.fill();
    ctx.fillStyle = rgba(mainHex, isDarkBg ? 0.34 : 0.16);
    traceRoundRect(ctx, x, y, w, ch, 8);
    ctx.fill();
    ctx.strokeStyle = mainHex;
    ctx.lineWidth = Math.max(1.5, Math.min(w, h) * 0.015);
    traceRoundRect(ctx, x, y, w, h, 8);
    ctx.stroke();
    ctx.beginPath();
    for (let r = 1; r < rows; r++) {
      ctx.moveTo(x, y + r * ch);
      ctx.lineTo(x + w, y + r * ch);
    }
    for (let c = 1; c < cols; c++) {
      ctx.moveTo(x + c * cw, y);
      ctx.lineTo(x + c * cw, y + h);
    }
    ctx.stroke();
    return;
  }

  if (tpl === 'rough-shape') {
    const shape = p.shape ?? 'box';
    const seed = Number.isFinite(p.seed) ? p.seed : 42;
    const strokeW = Math.max(2, Math.min(w, h) * 0.045);
    const opts = { seed, roughness: 1.4, stroke: mainHex, strokeWidth: strokeW, bowing: 1.3 };
    ctx.strokeStyle = mainHex;
    ctx.fillStyle = rgba(mainHex, 0.2);
    ctx.lineWidth = strokeW;
    ctx.lineCap = 'round';
    ctx.lineJoin = 'round';

    if (shape === 'circle') {
      drawRoughDrawable(ctx, roughGen.ellipse(x + w / 2, y + h / 2, Math.max(6, w - strokeW * 2), Math.max(6, h - strokeW * 2), opts));
    } else if (shape === 'underline') {
      drawRoughDrawable(ctx, roughGen.line(x + 2, y + h * 0.55, x + w - 2, y + h * 0.48, opts));
      drawRoughDrawable(ctx, roughGen.line(x + w * 0.05, y + h * 0.78, x + w * 0.94, y + h * 0.72, { ...opts, seed: seed + 7 }));
    } else if (shape === 'arrow') {
      const cy = y + h * 0.5;
      drawRoughDrawable(ctx, roughGen.line(x + 4, cy, x + w - 8, cy, opts));
      drawRoughDrawable(ctx, roughGen.line(x + w - 8, cy, x + w - Math.max(12, w * 0.25), cy - Math.max(8, h * 0.34), { ...opts, seed: seed + 1 }));
      drawRoughDrawable(ctx, roughGen.line(x + w - 8, cy, x + w - Math.max(12, w * 0.25), cy + Math.max(8, h * 0.34), { ...opts, seed: seed + 2 }));
    } else if (shape === 'star') {
      const cx = x + w / 2;
      const cy = y + h / 2;
      const rx = w * 0.44;
      const ry = h * 0.44;
      /** @type {Array<[number, number]>} */
      const pts = [];
      for (let i = 0; i < 10; i++) {
        const ang = -Math.PI / 2 + (i * Math.PI) / 5;
        const k = i % 2 === 0 ? 1 : 0.44;
        pts.push([cx + Math.cos(ang) * rx * k, cy + Math.sin(ang) * ry * k]);
      }
      drawRoughDrawable(ctx, roughGen.polygon(pts, opts));
    } else {
      drawRoughDrawable(ctx, roughGen.rectangle(x + strokeW, y + strokeW, Math.max(6, w - strokeW * 2), Math.max(6, h - strokeW * 2), opts));
    }
  }
}

/**
 * @param {any} ctx
 * @param {string} text
 * @param {number} x @param {number} y @param {number} w @param {number} h @param {number} ratio
 */
function drawCenteredFitText(ctx, text, x, y, w, h, ratio = 0.52) {
  let fs = Math.max(10, Math.min(h * ratio, w * 0.78));
  ctx.font = `700 ${Math.round(fs)}px "Pretendard", "Apple SD Gothic Neo", "Malgun Gothic", sans-serif`;
  if (typeof ctx.measureText === 'function') {
    const tw = ctx.measureText(text)?.width ?? 0;
    if (tw > w * 0.82 && tw > 0) {
      fs = Math.max(9, fs * ((w * 0.82) / tw));
      ctx.font = `700 ${Math.round(fs)}px "Pretendard", "Apple SD Gothic Neo", "Malgun Gothic", sans-serif`;
    }
  }
  ctx.textAlign = 'center';
  ctx.textBaseline = 'middle';
  ctx.fillText(text, x + w / 2, y + h / 2 + fs * 0.04);
}

/** @type {ReadonlyArray<{ id: string, elementId: string, nameKo: string, nameEn: string, category: string, subCategory: string, style: string, assetKind: 'parametric', recolorable: boolean, defaultSizePx: number, defaultAspect: number, license: string, spdx: string, requiresUserAttribution: false, params: Record<string, any> }>} */
export const PARAMETRIC_CATALOG = Object.freeze([
  { id: 'parametric:num-circled', elementId: 'parametric:num-circled', nameKo: '원번호 스탬프 ①', nameEn: 'circled number stamp', category: 'stamps', subCategory: 'number', style: 'parametric', assetKind: 'parametric', recolorable: true, defaultSizePx: 54, defaultAspect: 1, license: 'MIT', spdx: 'MIT', requiresUserAttribution: false, params: { tpl: 'badge-num', number: 1, format: 'circled', style: 'filled' } },
  { id: 'parametric:num-paren', elementId: 'parametric:num-paren', nameKo: '괄호 번호 (1)', nameEn: 'parenthesis number badge', category: 'stamps', subCategory: 'number', style: 'parametric', assetKind: 'parametric', recolorable: true, defaultSizePx: 58, defaultAspect: 1, license: 'MIT', spdx: 'MIT', requiresUserAttribution: false, params: { tpl: 'badge-num', number: 1, format: 'paren', style: 'paren-badge' } },
  { id: 'parametric:num-bracket', elementId: 'parametric:num-bracket', nameKo: '대괄호 번호 [1]', nameEn: 'bracket number tag', category: 'stamps', subCategory: 'number', style: 'parametric', assetKind: 'parametric', recolorable: true, defaultSizePx: 60, defaultAspect: 1.15, license: 'MIT', spdx: 'MIT', requiresUserAttribution: false, params: { tpl: 'badge-num', number: 1, format: 'bracket', style: 'tag' } },
  { id: 'parametric:num-step', elementId: 'parametric:num-step', nameKo: '스텝 배지 Step 1', nameEn: 'step 1 pill badge', category: 'stamps', subCategory: 'number', style: 'parametric', assetKind: 'parametric', recolorable: true, defaultSizePx: 108, defaultAspect: 2.3, license: 'MIT', spdx: 'MIT', requiresUserAttribution: false, params: { tpl: 'badge-num', number: 1, format: 'step', style: 'filled' } },
  { id: 'parametric:num-double', elementId: 'parametric:num-double', nameKo: '이중 원 번호 1', nameEn: 'double ring number', category: 'stamps', subCategory: 'number', style: 'parametric', assetKind: 'parametric', recolorable: true, defaultSizePx: 56, defaultAspect: 1, license: 'MIT', spdx: 'MIT', requiresUserAttribution: false, params: { tpl: 'badge-num', number: 1, format: 'arabic', style: 'double' } },
  { id: 'parametric:num-hangul', elementId: 'parametric:num-hangul', nameKo: '한글 순서 가·나·다', nameEn: 'korean hangul sequence badge', category: 'stamps', subCategory: 'number', style: 'parametric', assetKind: 'parametric', recolorable: true, defaultSizePx: 56, defaultAspect: 1, license: 'MIT', spdx: 'MIT', requiresUserAttribution: false, params: { tpl: 'badge-num', number: 1, format: 'hangul', style: 'filled' } },
  { id: 'parametric:num-alpha', elementId: 'parametric:num-alpha', nameKo: '알파벳 순서 A·B·C', nameEn: 'alphabet sequence badge', category: 'stamps', subCategory: 'number', style: 'parametric', assetKind: 'parametric', recolorable: true, defaultSizePx: 56, defaultAspect: 1, license: 'MIT', spdx: 'MIT', requiresUserAttribution: false, params: { tpl: 'badge-num', number: 1, format: 'alpha', style: 'bubble-tag' } },
  { id: 'parametric:num-ribbon', elementId: 'parametric:num-ribbon', nameKo: '리본 플래그 번호 01', nameEn: 'ribbon flag number', category: 'stamps', subCategory: 'number', style: 'parametric', assetKind: 'parametric', recolorable: true, defaultSizePx: 72, defaultAspect: 1.5, license: 'MIT', spdx: 'MIT', requiresUserAttribution: false, params: { tpl: 'badge-num', number: 1, format: 'zero2', style: 'ribbon' } },
  { id: 'parametric:stamp-check', elementId: 'parametric:stamp-check', nameKo: '체크 도장 ✔', nameEn: 'check mark stamp', category: 'stamps', subCategory: 'check', style: 'parametric', assetKind: 'parametric', recolorable: true, defaultSizePx: 56, defaultAspect: 1, license: 'MIT', spdx: 'MIT', requiresUserAttribution: false, params: { tpl: 'stamp-mark', variant: 'check', symbol: '✔', filled: true } },
  { id: 'parametric:stamp-cross', elementId: 'parametric:stamp-cross', nameKo: '오답 X 도장 ✘', nameEn: 'cross x stamp', category: 'stamps', subCategory: 'check', style: 'parametric', assetKind: 'parametric', recolorable: true, defaultSizePx: 56, defaultAspect: 1, license: 'MIT', spdx: 'MIT', requiresUserAttribution: false, params: { tpl: 'stamp-mark', variant: 'cross', symbol: '✘', filled: true } },
  { id: 'parametric:stamp-star', elementId: 'parametric:stamp-star', nameKo: '별표 도장 ★', nameEn: 'star stamp important', category: 'stamps', subCategory: 'check', style: 'parametric', assetKind: 'parametric', recolorable: true, defaultSizePx: 58, defaultAspect: 1, license: 'MIT', spdx: 'MIT', requiresUserAttribution: false, params: { tpl: 'stamp-mark', variant: 'star', symbol: '★', filled: true } },
  { id: 'parametric:stamp-question', elementId: 'parametric:stamp-question', nameKo: '물음표 질문 ?', nameEn: 'question mark stamp', category: 'stamps', subCategory: 'check', style: 'parametric', assetKind: 'parametric', recolorable: true, defaultSizePx: 56, defaultAspect: 1, license: 'MIT', spdx: 'MIT', requiresUserAttribution: false, params: { tpl: 'stamp-mark', variant: 'question', symbol: '?', filled: true } },
  { id: 'parametric:stamp-exclaim', elementId: 'parametric:stamp-exclaim', nameKo: '느낌표 주의 !', nameEn: 'exclamation important stamp', category: 'stamps', subCategory: 'check', style: 'parametric', assetKind: 'parametric', recolorable: true, defaultSizePx: 56, defaultAspect: 1, license: 'MIT', spdx: 'MIT', requiresUserAttribution: false, params: { tpl: 'stamp-mark', variant: 'exclaim', symbol: '!', filled: true } },
  { id: 'parametric:bubble-sw', elementId: 'parametric:bubble-sw', nameKo: '말풍선 왼쪽 아래 꼬리', nameEn: 'speech bubble callout bottom left', category: 'callouts', subCategory: 'bubble', style: 'parametric', assetKind: 'parametric', recolorable: true, defaultSizePx: 140, defaultAspect: 1.45, license: 'MIT', spdx: 'MIT', requiresUserAttribution: false, params: { tpl: 'speech-bubble', tail: 'sw', text: '핵심!' } },
  { id: 'parametric:bubble-se', elementId: 'parametric:bubble-se', nameKo: '말풍선 오른쪽 아래 꼬리', nameEn: 'speech bubble callout bottom right', category: 'callouts', subCategory: 'bubble', style: 'parametric', assetKind: 'parametric', recolorable: true, defaultSizePx: 140, defaultAspect: 1.45, license: 'MIT', spdx: 'MIT', requiresUserAttribution: false, params: { tpl: 'speech-bubble', tail: 'se', text: '' } },
  { id: 'parametric:bubble-thought', elementId: 'parametric:bubble-thought', nameKo: '생각 구름 말풍선', nameEn: 'thought cloud bubble', category: 'callouts', subCategory: 'bubble', style: 'parametric', assetKind: 'parametric', recolorable: true, defaultSizePx: 150, defaultAspect: 1.35, license: 'MIT', spdx: 'MIT', requiresUserAttribution: false, params: { tpl: 'thought-bubble', text: '생각해 보기' } },
  { id: 'parametric:callout-box', elementId: 'parametric:callout-box', nameKo: '강조 콜아웃 박스', nameEn: 'callout highlight box banner', category: 'callouts', subCategory: 'callout', style: 'parametric', assetKind: 'parametric', recolorable: true, defaultSizePx: 170, defaultAspect: 2.2, license: 'MIT', spdx: 'MIT', requiresUserAttribution: false, params: { tpl: 'callout-box', text: '중요 포인트' } },
  { id: 'parametric:sticky-folded', elementId: 'parametric:sticky-folded', nameKo: '포스트잇 접힌 메모', nameEn: 'sticky note folded paper', category: 'callouts', subCategory: 'sticky', style: 'parametric', assetKind: 'parametric', recolorable: true, defaultSizePx: 120, defaultAspect: 1, license: 'MIT', spdx: 'MIT', requiresUserAttribution: false, params: { tpl: 'sticky-note', variant: 'folded', text: '메모' } },
  { id: 'parametric:sticky-tape', elementId: 'parametric:sticky-tape', nameKo: '테이프 붙은 포스트잇', nameEn: 'sticky note with tape', category: 'callouts', subCategory: 'sticky', style: 'parametric', assetKind: 'parametric', recolorable: true, defaultSizePx: 120, defaultAspect: 1, license: 'MIT', spdx: 'MIT', requiresUserAttribution: false, params: { tpl: 'sticky-note', variant: 'tape', text: '' } },
  { id: 'parametric:ribbon-banner', elementId: 'parametric:ribbon-banner', nameKo: '리본 배너 제목', nameEn: 'ribbon banner title', category: 'callouts', subCategory: 'ribbon', style: 'parametric', assetKind: 'parametric', recolorable: true, defaultSizePx: 176, defaultAspect: 3.1, license: 'MIT', spdx: 'MIT', requiresUserAttribution: false, params: { tpl: 'ribbon-banner', text: '핵심 정리' } },
  { id: 'parametric:bracket-curly', elementId: 'parametric:bracket-curly', nameKo: '중괄호 묶기 {', nameEn: 'curly brace bracket group', category: 'callouts', subCategory: 'bracket', style: 'parametric', assetKind: 'parametric', recolorable: true, defaultSizePx: 38, defaultAspect: 0.35, license: 'MIT', spdx: 'MIT', requiresUserAttribution: false, params: { tpl: 'bracket', variant: 'curly', side: 'left' } },
  { id: 'parametric:table-3x3', elementId: 'parametric:table-3x3', nameKo: '간단 비교 표 3×3', nameEn: 'simple 3x3 table grid', category: 'callouts', subCategory: 'table', style: 'parametric', assetKind: 'parametric', recolorable: true, defaultSizePx: 170, defaultAspect: 1.45, license: 'MIT', spdx: 'MIT', requiresUserAttribution: false, params: { tpl: 'simple-table', rows: 3, cols: 3 } },
  { id: 'parametric:rough-circle', elementId: 'parametric:rough-circle', nameKo: '손그림 동그라미 강조', nameEn: 'hand drawn sketchy circle highlight', category: 'handdrawn', subCategory: 'rough', style: 'handdrawn', assetKind: 'parametric', recolorable: true, defaultSizePx: 110, defaultAspect: 1.25, license: 'MIT', spdx: 'MIT', requiresUserAttribution: false, params: { tpl: 'rough-shape', shape: 'circle', seed: 101 } },
  { id: 'parametric:rough-underline', elementId: 'parametric:rough-underline', nameKo: '손그림 이중 밑줄 강조', nameEn: 'hand drawn double underline', category: 'handdrawn', subCategory: 'rough', style: 'handdrawn', assetKind: 'parametric', recolorable: true, defaultSizePx: 150, defaultAspect: 4.5, license: 'MIT', spdx: 'MIT', requiresUserAttribution: false, params: { tpl: 'rough-shape', shape: 'underline', seed: 202 } },
  { id: 'parametric:rough-arrow', elementId: 'parametric:rough-arrow', nameKo: '손그림 스케치 화살표', nameEn: 'hand drawn sketchy arrow', category: 'handdrawn', subCategory: 'rough', style: 'handdrawn', assetKind: 'parametric', recolorable: true, defaultSizePx: 130, defaultAspect: 2.8, license: 'MIT', spdx: 'MIT', requiresUserAttribution: false, params: { tpl: 'rough-shape', shape: 'arrow', seed: 303 } },
  { id: 'parametric:rough-star', elementId: 'parametric:rough-star', nameKo: '손그림 스케치 별', nameEn: 'hand drawn sketchy star', category: 'handdrawn', subCategory: 'rough', style: 'handdrawn', assetKind: 'parametric', recolorable: true, defaultSizePx: 88, defaultAspect: 1, license: 'MIT', spdx: 'MIT', requiresUserAttribution: false, params: { tpl: 'rough-shape', shape: 'star', seed: 404 } },
]);

/**
 * 캔버스 항목 목록에서 사용자 출처 표기가 필요한 CC-BY 요소 요약을 집계한다.
 * @param {ReadonlyArray<any>} items
 * @returns {{ count: number, summary: string, entries: Array<{ author: string, spdx: string, sourceUrl: string, count: number }> }}
 */
export function collectDocumentAttributions(items) {
  /** @type {Map<string, { author: string, spdx: string, sourceUrl: string, count: number }>} */
  const map = new Map();
  let totalCount = 0;
  for (const it of items || []) {
    if (!it || it.kind !== 'element') continue;
    const attr = it.attribution;
    const requires = Boolean(it.requiresAttribution || attr?.requiresUserAttribution);
    if (!requires) continue;
    totalCount += 1;
    const author = String(attr?.author || 'Unknown').trim();
    const spdx = String(attr?.spdx || 'CC-BY-4.0').trim();
    const sourceUrl = String(attr?.sourceUrl || '').trim();
    const key = `${author}|${spdx}|${sourceUrl}`;
    const prev = map.get(key);
    if (prev) {
      prev.count += 1;
    } else {
      map.set(key, { author, spdx, sourceUrl, count: 1 });
    }
  }
  const entries = [...map.values()];
  const summary = entries
    .map((e) => `${e.author} (${e.spdx}${e.sourceUrl ? `, ${e.sourceUrl}` : ''})`)
    .join(' · ');
  return { count: totalCount, summary, entries };
}
