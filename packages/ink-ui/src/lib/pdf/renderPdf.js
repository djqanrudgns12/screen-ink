// 시안 B+(Swiss Editorial Pro) 벡터 PDF 생성기 — pdf-lib + @pdf-lib/fontkit, 네트워크 요청 0
import { PDFDocument, concatTransformationMatrix, rgb } from 'pdf-lib';
import fontkit from '@pdf-lib/fontkit';
import { loadPdfAppIcon, loadPdfFonts } from './fonts.js';
import { buildShortcutSheetModel } from './layoutModel.js';

const SYMBOL_CHARS = new Set([
  '⌥', '⌘', '⇧', '⌃', '⌫', '⏎', '↩', '⇥', '⎋',
  '←', '↑', '→', '↓', '↔', '↕', '↖', '↗', '↘', '↙',
  '●', '○', '✓', '▾', '▸',
]);

const MAC_MODIFIERS = new Set(['⌃', '⌥', '⇧', '⌘']);

const MONO_EXTRA = new Set(['↑', '↓', '·', '×', '÷', '–', '—']);

const COLORS = {
  paper: hex('#FAF9F5'),
  railBg: hex('#F2EFE7'),
  white: hex('#FFFFFF'),
  ink: hex('#161618'),
  inkStrong: hex('#111111'),
  ink2: hex('#20201D'),
  sub: hex('#56544D'),
  minorText: hex('#63625A'),
  hair: hex('#CCC8BE'),
  rowHair: hex('#E2DFD6'),
  railDivider: hex('#C8C3B8'),
  // 공식 브랜드 버밀리온 (아이콘 중앙 포인트)
  vermilion: hex('#E65A00'),
  vermilionDeep: hex('#C44900'),
  // ★ 핵심 하이라이트 (버터 옐로우 + 골드)
  starRailBg: hex('#FDF0BC'),
  starCellBg: hex('#FEF6D2'),
  starBar: hex('#E09600'),
  starFill: hex('#E59300'),
  starStroke: hex('#B87000'),
  // 키캡 (3단계)
  darkCapBg: hex('#1B1C20'),
  stdCapBorder: hex('#2E2E2B'),
  minorCapBg: hex('#FBFBF8'),
  minorCapBorder: hex('#ABA79C'),
  minorCapText: hex('#4D4C45'),
  muteCapBg: hex('#ECE9E0'),
  muteCapBorder: hex('#B4B0A4'),
  muteCapText: hex('#3E3D37'),
  macBarBg: hex('#EAE5DA'),
};

function hex(code) {
  const s = code.replace('#', '');
  const n = parseInt(s, 16);
  return rgb(((n >> 16) & 255) / 255, ((n >> 8) & 255) / 255, (n & 255) / 255);
}

/** @type {WeakMap<object, Map<number, boolean>>} */
const glyphSupportCache = new WeakMap();

function hasGlyph(pdfFont, ch) {
  const cp = ch.codePointAt(0);
  if (cp == null) return false;
  let cache = glyphSupportCache.get(pdfFont);
  if (!cache) {
    cache = new Map();
    glyphSupportCache.set(pdfFont, cache);
  }
  if (cache.has(cp)) return cache.get(cp);

  let ok = false;
  const fkFont = pdfFont?.embedder?.font;
  if (fkFont && typeof fkFont.hasGlyphForCodePoint === 'function') {
    ok = Boolean(fkFont.hasGlyphForCodePoint(cp));
  } else {
    try {
      pdfFont.encodeText(ch);
      ok = true;
    } catch {
      ok = false;
    }
  }
  cache.set(cp, ok);
  return ok;
}

function pickFontForChar(ch, role, fonts) {
  if (SYMBOL_CHARS.has(ch) && hasGlyph(fonts.symbols, ch)) {
    return fonts.symbols;
  }
  if (role === 'mono') {
    const cp = ch.codePointAt(0) ?? 0;
    if (((cp >= 0x20 && cp <= 0x7e) || cp === 0xa0 || MONO_EXTRA.has(ch)) && hasGlyph(fonts.mono, ch)) {
      return fonts.mono;
    }
    return hasGlyph(fonts.bodyBold, ch) ? fonts.bodyBold : fonts.body;
  }
  if (role === 'display') {
    if (hasGlyph(fonts.display, ch)) return fonts.display;
    if (hasGlyph(fonts.bodyBold, ch)) return fonts.bodyBold;
  }
  if (role === 'bodyBold') {
    if (hasGlyph(fonts.bodyBold, ch)) return fonts.bodyBold;
  }
  if (hasGlyph(fonts.body, ch)) return fonts.body;
  if (hasGlyph(fonts.symbols, ch)) return fonts.symbols;
  return fonts.body;
}

function splitRuns(text, role, fonts) {
  const runs = [];
  for (const ch of String(text ?? '')) {
    const font = pickFontForChar(ch, role, fonts);
    const prev = runs.at(-1);
    if (prev && prev.font === font) {
      prev.text += ch;
    } else {
      runs.push({ font, text: ch });
    }
  }
  return runs;
}

function measureMixedText(text, size, role, fonts) {
  let width = 0;
  for (const run of splitRuns(text, role, fonts)) {
    const runSize = run.font === fonts.symbols ? size * 1.04 : size;
    width += run.font.widthOfTextAtSize(run.text, runSize);
  }
  return width;
}

function truncateMixedText(text, maxWidth, size, role, fonts) {
  const s = String(text ?? '');
  if (maxWidth <= 0) return '';
  if (measureMixedText(s, size, role, fonts) <= maxWidth) return s;
  const ell = '…';
  const ellW = measureMixedText(ell, size, role, fonts);
  let acc = '';
  for (const ch of Array.from(s)) {
    const next = acc + ch;
    if (measureMixedText(next, size, role, fonts) + ellW > maxWidth) break;
    acc = next;
  }
  return acc ? `${acc}${ell}` : ell;
}

function drawMixedText(page, text, { x, baselineTopY, size, role, color, fonts, pageH }) {
  let cx = x;
  for (const run of splitRuns(text, role, fonts)) {
    const isSymbol = run.font === fonts.symbols;
    const runSize = isSymbol ? size * 1.04 : size;
    const yOffset = isSymbol ? size * 0.04 : 0;
    page.drawText(run.text, {
      x: cx,
      y: pageH - (baselineTopY + yOffset),
      size: runSize,
      font: run.font,
      color,
    });
    cx += run.font.widthOfTextAtSize(run.text, runSize);
  }
  return cx - x;
}

/** `firstIndent`는 첫 줄 앞에 이미 놓인 글(이름표)의 폭이다. */
function wrapText(text, maxWidth, size, role, fonts, firstIndent = 0) {
  const words = String(text ?? '').split(/\s+/).filter(Boolean);
  const lines = [];
  let line = '';
  for (const word of words) {
    const test = line ? `${line} ${word}` : word;
    const limit = lines.length === 0 ? maxWidth - firstIndent : maxWidth;
    if (measureMixedText(test, size, role, fonts) <= limit) {
      line = test;
    } else {
      if (line) lines.push(line);
      line = word;
    }
  }
  if (line) lines.push(line);
  return lines;
}

/** 폭에 맞을 때까지 글자를 줄인다(`min`보다 작게는 줄이지 않는다). */
function fitTextSize(text, maxWidth, size, min, role, fonts) {
  let s = size;
  while (s > min && measureMixedText(text, s, role, fonts) > maxWidth) s -= 0.2;
  return Math.max(min, s);
}

function roundedRectPath(w, h, r) {
  const cr = Math.min(r, w / 2, h / 2);
  if (cr <= 0) return `M 0 0 H ${w} V ${h} H 0 Z`;
  return [
    `M ${cr} 0`,
    `H ${w - cr}`,
    `A ${cr} ${cr} 0 0 1 ${w} ${cr}`,
    `V ${h - cr}`,
    `A ${cr} ${cr} 0 0 1 ${w - cr} ${h}`,
    `H ${cr}`,
    `A ${cr} ${cr} 0 0 1 0 ${h - cr}`,
    `V ${cr}`,
    `A ${cr} ${cr} 0 0 1 ${cr} 0`,
    'Z',
  ].join(' ');
}

function drawRoundedRect(page, { x, topY, w, h, r = 0, color, borderColor, borderWidth = 0, pageH }) {
  page.drawSvgPath(roundedRectPath(w, h, r), {
    x,
    y: pageH - topY,
    color,
    borderColor,
    borderWidth,
  });
}

function drawStarIcon(page, { x, topY, size = 8.4, pageH }) {
  const s = size / 16;
  page.drawSvgPath(
    'M 8 1.2 L 10.06 5.38 L 14.67 6.05 L 11.33 9.3 L 12.12 13.89 L 8 11.72 L 3.88 13.89 L 4.67 9.3 L 1.33 6.05 L 5.94 5.38 Z',
    {
      x,
      y: pageH - topY,
      scale: s,
      color: COLORS.starFill,
      borderColor: COLORS.starStroke,
      borderWidth: 0.65 * s,
    },
  );
}

function drawFallbackAppIcon(page, { x, topY, size, pageH }) {
  const r = size / 2;
  const cx = x + r;
  const cy = pageH - (topY + r);
  page.drawCircle({
    x: cx,
    y: cy,
    size: r,
    color: hex('#2C2D30'),
    borderColor: COLORS.ink,
    borderWidth: 0.8,
  });
  page.drawCircle({
    x: cx,
    y: cy,
    size: r * 0.44,
    color: hex('#3A3B3F'),
    borderColor: hex('#5A5B62'),
    borderWidth: 0.6,
  });
  const s = size / 24;
  page.drawSvgPath('M 12 6.8 L 15.6 13 L 14 17.5 H 10 L 8.4 13 Z', {
    x,
    y: pageH - topY,
    scale: s,
    color: COLORS.white,
  });
  page.drawCircle({
    x: cx,
    y: cy - 0.6,
    size: r * 0.14,
    color: COLORS.vermilion,
  });
}

function drawSectionIcon(page, kind, { x, topY, size = 10.5, pageH }) {
  const s = size / 16;
  const stroke = (d, col = COLORS.ink, bw = 1.45 * s) =>
    page.drawSvgPath(d, { x, y: pageH - topY, scale: s, borderColor: col, borderWidth: bw });
  const dot = (cx, cy, r, col) =>
    page.drawCircle({ x: x + cx * s, y: pageH - (topY + cy * s), size: r * s, color: col });

  if (kind === 'capture') {
    stroke('M 2.5 5.5 V 3.5 A 1 1 0 0 1 3.5 2.5 H 5.5 M 10.5 2.5 H 12.5 A 1 1 0 0 1 13.5 3.5 V 5.5 M 13.5 10.5 V 12.5 A 1 1 0 0 1 12.5 13.5 H 10.5 M 5.5 13.5 H 3.5 A 1 1 0 0 1 2.5 12.5 V 10.5');
    dot(8, 8, 1.8, COLORS.vermilion);
  } else if (kind === 'tools') {
    stroke('M 2.2 2.2 H 7 V 7 H 2.2 Z M 9 2.2 H 13.8 V 7 H 9 Z M 2.2 9 H 7 V 13.8 H 2.2 Z');
    stroke('M 9 9 H 13.8 V 13.8 H 9 Z', COLORS.vermilion);
  } else if (kind === 'window') {
    stroke('M 2.2 3 H 13.8 V 13 H 2.2 Z M 2.2 6 H 13.8');
    dot(4.5, 4.5, 0.85, COLORS.vermilion);
  } else if (kind === 'frame') {
    stroke('M 3 3 H 13 V 13 H 3 Z', COLORS.sub, 1.15 * s);
    stroke('M 6.5 8 H 9.5 M 8 6.5 V 9.5', COLORS.ink, 1.45 * s);
  } else if (kind === 'pen') {
    stroke('M 10.8 2.4 L 13.6 5.2 L 6.2 12.6 H 3.4 V 9.8 Z');
    stroke('M 9.2 4 L 12 6.8');
  } else if (kind === 'palette') {
    page.drawCircle({ x: x + 8 * s, y: pageH - (topY + 8 * s), size: 5.5 * s, borderColor: COLORS.ink, borderWidth: 1.4 * s });
    dot(6.2, 6.4, 1.0, hex('#E5484D'));
    dot(9.8, 6.4, 1.0, hex('#2F6FED'));
    dot(6.6, 9.9, 1.0, hex('#2BA36B'));
  } else if (kind === 'zoom') {
    page.drawCircle({ x: x + 7 * s, y: pageH - (topY + 7 * s), size: 4.3 * s, borderColor: COLORS.ink, borderWidth: 1.4 * s });
    stroke('M 10.3 10.3 L 13.5 13.5');
    dot(7, 7, 1.2, COLORS.vermilion);
  } else if (kind === 'timer') {
    page.drawCircle({ x: x + 8 * s, y: pageH - (topY + 9 * s), size: 4.7 * s, borderColor: COLORS.ink, borderWidth: 1.4 * s });
    stroke('M 6.3 2.3 H 9.7 M 8 9 V 6.5 M 8 9 L 9.8 10.2');
  } else if (kind === 'pin') {
    stroke('M 9.8 2.6 L 13.4 6.2 L 11.4 8.2 L 11 10.7 L 9.6 12.1 L 6.8 9.3 L 3.9 12.2 M 6.8 9.3 L 4 6.5 L 5.4 5.1 L 7.9 4.7 Z');
  }
}

function drawShapeIcon(page, shapeIcon, { x, topY, size = 8.6, pageH }) {
  const s = size / 14;
  const stroke = (d, col = COLORS.ink2, bw = 1.45 * s) =>
    page.drawSvgPath(d, { x, y: pageH - topY, scale: s, borderColor: col, borderWidth: bw });

  if (shapeIcon === 'line') {
    stroke('M 2.5 11.5 L 11.5 2.5');
  } else if (shapeIcon === 'rect') {
    stroke('M 2.3 3 H 11.7 V 11 H 2.3 Z');
  } else if (shapeIcon === 'circle') {
    page.drawCircle({
      x: x + 7 * s,
      y: pageH - (topY + 7 * s),
      size: 4.5 * s,
      borderColor: COLORS.ink2,
      borderWidth: 1.4 * s,
    });
  } else if (shapeIcon === 'arrow') {
    stroke('M 2.5 11.5 L 11 3 M 6.2 3 H 11 V 7.8');
  } else if (shapeIcon === 'mosaic') {
    const rects = [
      [2, 2, 0.85], [5.5, 2, 0.3], [9, 2, 0.85],
      [2, 5.5, 0.35], [5.5, 5.5, 0.9], [9, 5.5, 0.3],
      [2, 9, 0.85], [5.5, 9, 0.35], [9, 9, 0.9],
    ];
    for (const [rx, ry, op] of rects) {
      page.drawRectangle({
        x: x + rx * s,
        y: pageH - (topY + (ry + 3) * s),
        width: 3 * s,
        height: 3 * s,
        color: op > 0.5 ? COLORS.ink2 : COLORS.hair,
      });
    }
  } else if (shapeIcon === 'element') {
    stroke('M 7 1.8 L 8.3 5 L 11.7 5.3 L 9.1 7.5 L 9.9 10.9 L 7 9.1 L 4.1 10.9 L 4.9 7.5 L 2.3 5.3 L 5.7 5 Z', COLORS.vermilion, 1.35 * s);
  }
}

function resolveKeycapStyle({ tier, mute, inRail }) {
  if (inRail && tier === 'star') {
    return {
      bg: COLORS.darkCapBg,
      border: COLORS.darkCapBg,
      borderWidth: 0.75,
      fg: COLORS.white,
    };
  }
  if (mute) {
    if (tier === 'star') {
      return {
        bg: hex('#FFFDF5'),
        border: hex('#3A3832'),
        borderWidth: 0.8,
        fg: COLORS.ink,
      };
    }
    return {
      bg: COLORS.muteCapBg,
      border: COLORS.muteCapBorder,
      borderWidth: 0.55,
      fg: COLORS.muteCapText,
    };
  }
  if (tier === 'star') {
    return {
      bg: COLORS.white,
      border: COLORS.ink,
      borderWidth: 0.9,
      fg: COLORS.inkStrong,
    };
  }
  if (tier === 'minor') {
    return {
      bg: COLORS.minorCapBg,
      border: COLORS.minorCapBorder,
      borderWidth: 0.55,
      fg: COLORS.minorCapText,
    };
  }
  return {
    bg: COLORS.white,
    border: COLORS.stdCapBorder,
    borderWidth: 0.65,
    fg: COLORS.ink,
  };
}

function keycapSpec(tier, inRail, compact = false) {
  if (inRail && tier === 'star') {
    return { size: compact ? 7.4 : 7.8, h: 14.8, minW: 15.5, padX: compact ? 3.5 : 4.2, r: 2.5, gap: 2 };
  }
  if (inRail && tier === 'std') {
    return { size: compact ? 7.2 : 7.6, h: 14.0, minW: 14.5, padX: compact ? 3.2 : 3.8, r: 2.2, gap: 1.8 };
  }
  if (tier === 'star') {
    return { size: compact ? 7.2 : 7.6, h: 13.8, minW: 14.2, padX: compact ? 3.0 : 3.6, r: 2.0, gap: 1.8 };
  }
  if (tier === 'minor') {
    return { size: compact ? 6.5 : 6.9, h: 12.2, minW: 12.8, padX: compact ? 2.4 : 3.0, r: 1.8, gap: 1.6 };
  }
  return { size: compact ? 6.9 : 7.3, h: 13.2, minW: 13.6, padX: compact ? 2.8 : 3.4, r: 2.0, gap: 1.8 };
}

function measureKeycap(tok, spec, mute, fonts) {
  const role = mute && !/^[⌃⌥⇧⌘↩⇥⌫↑↓←→+\-0-9A-Z]+$/.test(tok) ? 'bodyBold' : 'mono';
  const tw = measureMixedText(tok, spec.size, role, fonts);
  const minW = tok.length === 1 ? spec.minW : spec.minW;
  return {
    tok,
    role,
    w: Math.max(minW, tw + spec.padX * 2),
  };
}

function drawKeycap(page, { tok, role, x, topY, w, h, size, r, style, fonts, pageH }) {
  drawRoundedRect(page, {
    x,
    topY,
    w,
    h,
    r,
    color: style.bg,
    borderColor: style.border,
    borderWidth: style.borderWidth,
    pageH,
  });
  const tw = measureMixedText(tok, size, role, fonts);
  const extraY = tok === '`' ? size * 0.14 : 0;
  const drawSize = tok === '`' ? size * 1.18 : size;
  drawMixedText(page, tok, {
    x: x + (w - tw) / 2,
    baselineTopY: topY + h * 0.5 + size * 0.34 + extraY,
    size: drawSize,
    role,
    color: style.fg,
    fonts,
    pageH,
  });
}

/** 직접 바꾼 키 표시. 키캡 모양은 그대로 두고 오른쪽 위 모서리에 작은 점만 얹는다. */
function drawModifiedBadge(page, { rightX, topY, pageH }) {
  page.drawCircle({
    x: rightX - 0.7,
    y: pageH - (topY + 0.7),
    size: 2,
    color: COLORS.vermilion,
    borderColor: COLORS.white,
    borderWidth: 0.6,
  });
}

// ── 키 배치 계획: 먼저 재고(plan) 남는 높이를 나눈 뒤 그린다(draw) ──
// 긴 조합은 보통 키캡 → 작은 키캡 → 여러 줄·한 키캡으로 합치기 순으로 맞춰, 이름을 가리거나 칸을 넘지 않게 한다.

/** 조합을 키캡 하나에 담을 표기로 합친다(Windows `Ctrl+Alt+F1`, macOS `⌃⌥F1`). */
function joinTokens(tokens) {
  return tokens.join(tokens.some((t) => MAC_MODIFIERS.has(t)) ? '' : '+');
}

function measureGroup(group, spec, merged, fonts) {
  const mute = Boolean(group.mute);
  const tokens = group.tokens ?? [];
  const toks = merged && tokens.length > 1 ? [joinTokens(tokens)] : tokens;
  const caps = toks.map((tok) => measureKeycap(tok, spec, mute, fonts));
  const w = caps.reduce((sum, c) => sum + c.w, 0) + Math.max(0, caps.length - 1) * spec.gap;
  return { caps, mute, modified: Boolean(group.modified), w };
}

/** 묶음들을 폭 안에 줄로 나눈다. 묶음 하나가 폭보다 넓으면 null(`overflow`면 그 묶음만 한 줄에 넘친 채 둔다). */
function packGroups(groups, avail, sepW, overflow = false) {
  const lines = [];
  for (const g of groups) {
    if (g.w > avail && !overflow) return null;
    const cur = lines.at(-1);
    if (cur && cur.w + sepW + g.w <= avail) {
      cur.groups.push(g);
      cur.w += sepW + g.w;
    } else {
      lines.push({ groups: [g], w: g.w });
    }
  }
  return lines;
}

/** 키캡 글자의 최소 크기(pt). 안전망에서도 이보다 줄이지 않는다. */
const KEY_MIN_SIZE = 3;

/**
 * 키 묶음이 들어갈 줄·키캡 크기를 정한다.
 * @param {{ groups?: any[], separator?: string }} row
 * @param {{ specOf: (compact: boolean) => any, sepSize: number, avail: number, full: number, fonts: any, oneLine?: boolean }} opt
 *   `avail`은 이름 옆 남는 폭, `full`은 이름 아래 줄을 통째로 쓸 때의 폭.
 *   `oneLine`이면 높이가 고정된 자리(보조 칩)라 줄을 나누거나 이름 아래로 내리지 않고 한 줄 안에서만 줄인다.
 */
function planKeys(row, { specOf, sepSize, avail, full, fonts, oneLine = false }) {
  const src = (row.groups ?? []).filter((g) => (g.tokens ?? []).length > 0);
  const sep = row.separator || '/';
  const sepW = src.length > 1 ? measureMixedText(sep, sepSize, 'body', fonts) + (sep.length > 1 ? 4 : 5) : 0;
  const attempt = (spec, merged, width, maxLines, above) => {
    const lines = packGroups(src.map((g) => measureGroup(g, spec, merged, fonts)), width, sepW);
    return lines && lines.length <= maxLines ? { lines, spec, sep, sepSize, sepW, above } : null;
  };
  const normal = specOf(false);
  const compact = specOf(true);
  // 합치기 전에 한 단계 더 촘촘한 키캡을 써 본다 — 한 묶음 안에서 나뉜 키캡과 합친 키캡이 섞이지 않게
  const dense = { ...compact, size: compact.size * 0.92, padX: Math.max(2, compact.padX - 0.8), gap: 1.2 };
  const sizes = [
    [normal, false],
    [compact, false],
    [dense, false],
    [compact, true],
  ];
  for (const [spec, merged] of src.length === 1 || oneLine ? sizes : sizes.slice(0, 3)) {
    const hit = attempt(spec, merged, avail, 1, false);
    if (hit) return hit;
  }
  if (!oneLine) {
    for (const above of [false, true]) {
      for (const [spec, merged] of sizes) {
        const hit = attempt(spec, merged, above ? full : avail, Infinity, above);
        if (hit) return hit;
      }
    }
  }
  // 마지막 안전망: 그래도 넓으면 글자를 줄여서라도 칸 안에 둔다
  const lastWidth = oneLine ? avail : full;
  const lastLines = oneLine ? 1 : Infinity;
  let spec = { ...compact };
  while (spec.size > KEY_MIN_SIZE) {
    spec = { ...spec, size: Math.max(KEY_MIN_SIZE, spec.size - 0.2), padX: 2 };
    const hit = attempt(spec, true, lastWidth, lastLines, !oneLine);
    if (hit) return hit;
  }
  // 최소 크기로도 넓으면 넘치더라도 그린다 — 키가 조용히 사라지는 것보다 낫다
  const groups = src.map((g) => measureGroup(g, spec, true, fonts));
  const lines = packGroups(groups, oneLine ? Infinity : full, sepW, true) ?? [];
  return { lines, spec, sep, sepSize, sepW, above: !oneLine };
}

const KEY_LINE_GAP = 2;

function keyLineStep(keys) {
  return keys.spec.h + KEY_LINE_GAP;
}

function drawKeyLines(page, keys, { rightX, centerY, tier, inRail, fonts, pageH }) {
  const { lines, spec, sep, sepSize, sepW } = keys;
  const step = keyLineStep(keys);
  let capTopY = centerY - (lines.length * step - KEY_LINE_GAP) / 2;

  for (const line of lines) {
    let cx = rightX - line.w;
    line.groups.forEach((grp, gIdx) => {
      if (gIdx > 0) {
        const sw = measureMixedText(sep, sepSize, 'body', fonts);
        drawMixedText(page, sep, {
          x: cx + (sepW - sw) / 2,
          baselineTopY: capTopY + spec.h / 2 + sepSize * 0.34,
          size: sepSize,
          role: 'body',
          color: COLORS.sub,
          fonts,
          pageH,
        });
        cx += sepW;
      }
      const style = resolveKeycapStyle({ tier, mute: grp.mute, inRail });
      grp.caps.forEach((cap, cIdx) => {
        drawKeycap(page, {
          tok: cap.tok,
          role: cap.role,
          x: cx,
          topY: capTopY,
          w: cap.w,
          h: spec.h,
          size: spec.size,
          r: spec.r,
          style,
          fonts,
          pageH,
        });
        cx += cap.w + (cIdx < grp.caps.length - 1 ? spec.gap : 0);
      });
      if (grp.modified) drawModifiedBadge(page, { rightX: cx, topY: capTopY, pageH });
    });
    capTopY += step;
  }
}

/**
 * 세로로 쌓는 조각. `n`은 보통 높이, `m`은 줄일 수 있는 최소 높이(같으면 고정)이다.
 * @typedef {{ n: number, m: number, tier?: string, draw: (page: any, box: { x: number, topY: number, h: number, divider: boolean, pageH: number }) => void }} Block
 */

function blockHeight(block, scale) {
  return block.m === block.n ? block.n : Math.max(block.m, block.n * scale);
}

function blocksHeight(blocks, scale) {
  return blocks.reduce((sum, b) => sum + blockHeight(b, scale), 0);
}

/** 조각들을 위에서부터 그리고 끝난 y를 돌려준다. 가름선은 이름 있는 행끼리만, 별표 행 앞뒤에는 넣지 않는다. */
function drawBlocks(page, blocks, scale, { x, topY, pageH }) {
  let y = topY;
  blocks.forEach((b, idx) => {
    const h = blockHeight(b, scale);
    const next = blocks[idx + 1];
    const divider = Boolean(b.tier && next?.tier) && b.tier !== 'star' && next.tier !== 'star';
    b.draw(page, { x, topY: y, h, divider, pageH });
    y += h;
  });
  return y;
}

/** `fits(배율)`이 참인 가장 큰 배율. 없으면 null. */
function largestScale(max, min, fits) {
  for (let s = max; s >= min - 1e-6; s -= 0.01) {
    if (fits(s)) return s;
  }
  return null;
}

function rowTheme(tier, inRail) {
  const isStar = tier === 'star';
  if (inRail) {
    return {
      padL: 5,
      padR: 4,
      bleed: 0,
      barW: 2.4,
      starSize: 8.6,
      starW: 11.5,
      starBg: COLORS.starRailBg,
      starGap: 2.6,
      labelSize: isStar ? 9.1 : 8.4,
      labelRole: 'bodyBold',
      labelColor: isStar ? COLORS.inkStrong : COLORS.ink2,
      rowH: isStar ? 22.5 : 18,
      dividerInset: 4,
      dividerColor: COLORS.railDivider,
    };
  }
  return {
    padL: isStar ? 3 : 1,
    padR: isStar ? 1 : 0,
    bleed: 2,
    barW: 2,
    starSize: 8.2,
    starW: 10.5,
    starBg: COLORS.starCellBg,
    starGap: 1.8,
    labelSize: isStar ? 8.3 : tier === 'minor' ? 7.5 : 8.0,
    labelRole: tier === 'minor' ? 'body' : 'bodyBold',
    labelColor: isStar ? COLORS.inkStrong : tier === 'minor' ? COLORS.minorText : COLORS.ink2,
    rowH: isStar ? 20 : tier === 'minor' ? 17.2 : 18,
    dividerInset: 0,
    dividerColor: COLORS.rowHair,
  };
}

/** 이름 + 키 한 행. 키가 이름 옆에 안 들어가면 키를 여러 줄로, 그래도 안 되면 이름 아래로 내린다. */
function planRow(row, { w, inRail = false, fonts }) {
  const tier = row.tier || 'std';
  const isStar = tier === 'star';
  const th = rowTheme(tier, inRail);
  const labelOff = th.padL + (isStar ? th.starW : 0);
  const labelMax = w - labelOff - th.padR;
  const label = truncateMixedText(row.label, labelMax, th.labelSize, th.labelRole, fonts);
  const labelW = measureMixedText(label, th.labelSize, th.labelRole, fonts);
  const keys = planKeys(row, {
    specOf: (compact) => keycapSpec(tier, inRail, compact),
    sepSize: tier === 'minor' ? 6.6 : 7.0,
    avail: labelMax - labelW - 6,
    full: w - th.padL - th.padR,
    fonts,
  });
  const extraLines = keys.above ? keys.lines.length : Math.max(0, keys.lines.length - 1);
  const extra = extraLines * keyLineStep(keys);
  const starGap = isStar ? th.starGap : 0;

  return {
    tier,
    n: th.rowH + extra,
    m: keys.spec.h + extra + (isStar ? starGap + 3 : 2.6),
    draw(page, { x, topY, h, divider, pageH }) {
      const boxH = h - starGap;
      if (isStar) {
        drawRoundedRect(page, { x: x - th.bleed, topY, w: w + th.bleed * 2, h: boxH, r: 2.4, color: th.starBg, pageH });
        page.drawRectangle({ x: x - th.bleed, y: pageH - (topY + boxH), width: th.barW, height: boxH, color: COLORS.starBar });
      }
      const keysH = keys.lines.length * keyLineStep(keys);
      const labelCY = keys.above ? topY + (boxH - keysH) / 2 + 0.6 : topY + boxH / 2;
      if (isStar) {
        drawStarIcon(page, { x: x + th.padL, topY: labelCY - th.starSize / 2, size: th.starSize, pageH });
      }
      drawMixedText(page, label, {
        x: x + labelOff,
        baselineTopY: labelCY + th.labelSize * 0.34,
        size: th.labelSize,
        role: th.labelRole,
        color: th.labelColor,
        fonts,
        pageH,
      });
      drawKeyLines(page, keys, {
        rightX: x + w - th.padR,
        centerY: keys.above ? topY + boxH - keysH / 2 - 0.6 : topY + boxH / 2,
        tier,
        inRail,
        fonts,
        pageH,
      });
      if (divider) {
        page.drawLine({
          start: { x: x + th.dividerInset, y: pageH - (topY + h) },
          end: { x: x + w - th.dividerInset, y: pageH - (topY + h) },
          thickness: 0.45,
          color: th.dividerColor,
        });
      }
    },
  };
}

/** 01~03 아래 작은 보조 키들. 폭을 넘으면 다음 줄로 넘긴다. */
function planMinorChips(chips, { w, fonts }) {
  const lineH = 15.5;
  const labelSize = 7.2;
  const gapX = 6;
  const baseSpec = { ...keycapSpec('minor', true, false), h: 12.0, size: 6.7, padX: 2.6 };
  const placed = [];
  let cx = 3;
  let line = 0;
  for (const chip of chips) {
    const labelW = measureMixedText(chip.label, labelSize, 'body', fonts);
    const keys = planKeys(chip, {
      specOf: (compact) => (compact ? { ...baseSpec, size: 6.4, padX: 2.4 } : baseSpec),
      sepSize: 6.6,
      avail: w - 5 - 3.5 - labelW,
      full: w - 5 - 3.5 - labelW,
      fonts,
      oneLine: true,
    });
    const keysW = keys.lines[0]?.w ?? 0;
    const chipW = keysW + 3.5 + labelW;
    if (cx > 3 && cx + chipW > w - 2) {
      cx = 3;
      line += 1;
    }
    placed.push({ chip, keys, keysW, dx: cx, dy: 4 + line * lineH });
    cx += chipW + gapX;
  }
  const height = 4 + (line + 1) * lineH;

  return {
    n: height,
    m: height,
    draw(page, { x, topY, pageH }) {
      for (const p of placed) {
        const centerY = topY + p.dy + baseSpec.h / 2;
        const rightX = x + p.dx + p.keysW;
        drawKeyLines(page, p.keys, { rightX, centerY, tier: 'minor', inRail: true, fonts, pageH });
        drawMixedText(page, p.chip.label, {
          x: rightX + 3.5,
          baselineTopY: centerY + labelSize * 0.34,
          size: labelSize,
          role: 'body',
          color: COLORS.minorText,
          fonts,
          pageH,
        });
      }
    },
  };
}

function planSubTitle(text, { w, fonts }) {
  const size = fitTextSize(text, w, 7.2, 5.4, 'bodyBold', fonts);
  return {
    n: 13,
    m: 13,
    draw(page, { x, topY, pageH }) {
      drawMixedText(page, text, { x, baselineTopY: topY + 8.2, size, role: 'bodyBold', color: COLORS.vermilion, fonts, pageH });
    },
  };
}

function planRule(w) {
  return {
    n: 9,
    m: 7,
    draw(page, { x, topY, h, pageH }) {
      const y = pageH - (topY + h * 0.5);
      page.drawLine({ start: { x, y }, end: { x: x + w, y }, thickness: 0.65, color: COLORS.hair });
    },
  };
}

/**
 * 색·도형 2열 표. 키가 길어 반 칸에 안 들어가는 항목은 아래에서 한 줄을 통째로 쓴다(이름을 가리지 않게).
 * @returns {Block[]}
 */
function planGrid(items, { w, rowH, iconW, drawIcon, fonts }) {
  const labelSize = 7.8;
  const colGap = 10;
  const colW = (w - colGap) / 2;
  const specOf = (compact) => ({ size: compact ? 6.6 : 7.0, h: 12.6, minW: 13.0, padX: compact ? 2.5 : 3.0, r: 1.8, gap: 1.5 });

  const planItem = (item, width) => {
    const labelMax = width - iconW;
    const label = truncateMixedText(item.label, labelMax, labelSize, 'bodyBold', fonts);
    const avail = labelMax - measureMixedText(label, labelSize, 'bodyBold', fonts) - 4;
    const keys = planKeys({ groups: [item] }, { specOf, sepSize: 7, avail, full: avail, fonts });
    return { item, label, keys, width };
  };
  // 키캡이 따로따로 온전히 들어간 항목만 반 칸에 둔다
  const fitsHalf = (p) => !p.keys.above && p.keys.lines[0]?.groups[0].caps.length === p.item.tokens.length;

  const rows = [];
  let pair = [];
  let waiting = [];
  const flush = () => {
    if (pair.length > 0) rows.push(pair);
    rows.push(...waiting);
    pair = [];
    waiting = [];
  };
  for (const item of items) {
    const half = planItem(item, colW);
    if (fitsHalf(half)) pair.push(half);
    else waiting.push([planItem(item, w)]);
    if (pair.length !== 1) flush();
  }
  flush();

  return rows.map((cells) => ({
    n: rowH,
    m: 13.8,
    draw(page, { x, topY, h, pageH }) {
      cells.forEach((p, idx) => {
        const cx = x + idx * (colW + colGap);
        const centerY = topY + h / 2;
        drawIcon(page, p.item, { x: cx, centerY, pageH });
        drawMixedText(page, p.label, {
          x: cx + iconW,
          baselineTopY: centerY + labelSize * 0.34,
          size: labelSize,
          role: 'bodyBold',
          color: COLORS.ink,
          fonts,
          pageH,
        });
        drawKeyLines(page, p.keys, { rightX: cx + p.width, centerY, tier: 'std', inRail: false, fonts, pageH });
      });
    },
  }));
}

function drawColorDot(page, item, { x, centerY, pageH }) {
  page.drawCircle({
    x: x + 3.2,
    y: pageH - centerY,
    size: 2.9,
    color: hex(item.hex),
    borderColor: item.hasBorder ? hex('#8E8C84') : undefined,
    borderWidth: item.hasBorder ? 0.55 : 0,
  });
}

function drawShapeMark(page, item, { x, centerY, pageH }) {
  drawShapeIcon(page, item.shapeIcon, { x, topY: centerY - 4.25, size: 8.5, pageH });
}

/** 칸 맨 아래에 붙는 안내 상자(07 안내·09 TIP). 앞 이름표가 첫 줄에서 차지하는 폭까지 빼고 줄을 나눈다. */
function planFootBox(cell, { w, fonts }) {
  const text = cell.tip || cell.note;
  if (!text) return null;
  const isTip = Boolean(cell.tip);
  const size = 7.3;
  const lineH = 10.2;
  const padX = 7;
  const padY = 5.5;
  const prefixW = isTip ? measureMixedText(cell.tipLabel, 7.2, 'mono', fonts) + 6 : 0;
  const lines = wrapText(text, w - padX * 2, size, 'body', fonts, prefixW);
  const boxH = lines.length * lineH + padY * 2;

  return {
    h: boxH,
    draw(page, { x, topY, pageH }) {
      page.drawRectangle({ x, y: pageH - (topY + boxH), width: w, height: boxH, color: COLORS.railBg });
      if (isTip) {
        page.drawLine({ start: { x, y: pageH - topY }, end: { x: x + w, y: pageH - topY }, thickness: 1.1, color: COLORS.ink });
      } else {
        page.drawRectangle({ x, y: pageH - (topY + boxH), width: 1.8, height: boxH, color: hex('#8C887E') });
      }
      const baseline = (idx) => topY + padY + lineH * (idx + 0.5) + size * 0.34;
      if (isTip) {
        drawMixedText(page, cell.tipLabel, { x: x + padX, baselineTopY: baseline(0), size: 7.2, role: 'mono', color: COLORS.vermilion, fonts, pageH });
      }
      lines.forEach((line, idx) => {
        drawMixedText(page, line, {
          x: x + padX + (idx === 0 ? prefixW : 0),
          baselineTopY: baseline(idx),
          size,
          role: 'body',
          color: isTip ? COLORS.ink2 : COLORS.sub,
          fonts,
          pageH,
        });
      });
    },
  };
}

const CELL_PAD_X = 10;
const CELL_PAD_TOP = 11;
const CELL_PAD_BOTTOM = 10;
const CELL_HEAD_H = 18.5;

function planMatrixCell(cell, { w, fonts }) {
  const innerW = w - CELL_PAD_X * 2;
  const rowsOf = (rows) => (rows ?? []).map((r) => planRow(r, { w: innerW, fonts }));
  /** @type {Block[]} */
  let blocks;
  if (cell.kind === 'palette') {
    const grid = { w: innerW, fonts };
    const parts = [
      [cell.subColors, planGrid(cell.colors.map((c) => ({ ...c, label: c.name })), { ...grid, rowH: 15.5, iconW: 9.5, drawIcon: drawColorDot })],
      [cell.subShapes, planGrid(cell.shapes, { ...grid, rowH: 15.2, iconW: 12, drawIcon: drawShapeMark })],
      [cell.subDrag, rowsOf(cell.rows)],
    ].filter(([, body]) => body.length > 0);
    blocks = parts.flatMap(([title, body], idx) => [
      ...(idx > 0 ? [planRule(innerW)] : []),
      planSubTitle(title, { w: innerW, fonts }),
      ...body,
    ]);
  } else if (cell.kind === 'subgroups') {
    blocks = cell.subgroups.flatMap((sg, idx) => [
      ...(idx > 0 ? [{ n: 8, m: 5, draw() {} }] : []),
      planSubTitle(sg.title, { w: innerW, fonts }),
      ...rowsOf(sg.rows),
    ]);
  } else {
    blocks = rowsOf(cell.rows);
  }
  const foot = planFootBox(cell, { w: innerW, fonts });

  return {
    need: (scale) =>
      CELL_PAD_TOP + CELL_HEAD_H + blocksHeight(blocks, scale) + (foot ? foot.h + 8 : 0) + CELL_PAD_BOTTOM,
    draw(page, { x, topY, h, scale, pageH }) {
      const innerX = x + CELL_PAD_X;
      drawCellHeader(page, {
        icon: cell.icon,
        num: cell.num,
        title: cell.title,
        ctx: cell.ctx,
        x: innerX,
        topY: topY + CELL_PAD_TOP,
        w: innerW,
        isFormula: false,
        fonts,
        pageH,
      });
      drawBlocks(page, blocks, scale, { x: innerX, topY: topY + CELL_PAD_TOP + CELL_HEAD_H, pageH });
      if (foot) foot.draw(page, { x: innerX, topY: topY + h - CELL_PAD_BOTTOM - foot.h, pageH });
    },
  };
}

/** 행 높이 배율 범위. 최소로도 안 들어가면 종이 전체 배치를 줄인다(`planMainPage`). */
const ROW_SCALE_MAX = 1.12;
const ROW_SCALE_MIN = 0.86;

/** 04~09 여섯 칸의 행 높이 배율과 위·아래 줄 경계를 함께 정한다. 위 줄이 길어지면 아래 줄의 빈 공간을 가져다 쓴다. */
function planMatrix(cells, { colWidths, frameH, fonts }) {
  const plans = cells.map((cell, i) => planMatrixCell(cell, { w: colWidths[i % 3], fonts }));
  const need = (rowIdx, s) => Math.max(0, ...plans.slice(rowIdx * 3, rowIdx * 3 + 3).map((p) => p.need(s)));
  const fit = largestScale(ROW_SCALE_MAX, ROW_SCALE_MIN, (s) => need(0, s) + need(1, s) <= frameH);
  const scale = fit ?? ROW_SCALE_MIN;
  const spare = Math.max(0, frameH - need(0, scale) - need(1, scale));
  return { plans, scale, topH: need(0, scale) + spare * 0.5, fits: fit !== null };
}

const SECTION_HEAD_H = 17;

function planRailSection(sec, { w, fonts }) {
  /** @type {Block[]} */
  const blocks = sec.rows.map((r) => planRow(r, { w, inRail: true, fonts }));
  if (sec.minorChips?.length > 0) blocks.push(planMinorChips(sec.minorChips, { w, fonts }));
  return {
    need: (scale) => SECTION_HEAD_H + blocksHeight(blocks, scale),
    draw(page, { x, topY, scale, pageH }) {
      drawCellHeader(page, {
        icon: sec.icon,
        num: sec.num,
        title: sec.title,
        ctx: sec.formula,
        x,
        topY,
        w,
        isFormula: true,
        fonts,
        pageH,
      });
      return drawBlocks(page, blocks, scale, { x, topY: topY + SECTION_HEAD_H, pageH });
    },
  };
}

function drawCellHeader(page, { icon, num, title, ctx, x, topY, w, isFormula = false, fonts, pageH }) {
  drawSectionIcon(page, icon, { x, topY: topY + 0.5, size: 10, pageH });

  const numX = x + 13;
  const numW = drawMixedText(page, num, {
    x: numX,
    baselineTopY: topY + 8.6,
    size: 7.6,
    role: 'mono',
    color: COLORS.vermilion,
    fonts,
    pageH,
  });

  // 제목이 먼저다. 오른쪽 보조 글은 남는 폭에 맞춰 줄이고, 그래도 안 들어가면 뺀다(같은 키가 왼쪽 01~03에 있다).
  const titleX = numX + numW + 4;
  const safeTitle = truncateMixedText(title, x + w - titleX, 9.5, 'display', fonts);
  const ctxMaxW = x + w - titleX - measureMixedText(safeTitle, 9.5, 'display', fonts) - 8;
  const ctxRole = isFormula ? 'mono' : 'body';
  const ctxSize = fitTextSize(ctx, ctxMaxW, isFormula ? 7.5 : 7.2, 6, ctxRole, fonts);
  const ctxW = measureMixedText(ctx, ctxSize, ctxRole, fonts);
  const showCtx = Boolean(ctx) && ctxW <= ctxMaxW;

  drawMixedText(page, safeTitle, {
    x: titleX,
    baselineTopY: topY + 9.2,
    size: 9.5,
    role: 'display',
    color: COLORS.inkStrong,
    fonts,
    pageH,
  });

  if (showCtx) {
    const cx = x + w - ctxW;
    drawMixedText(page, ctx, {
      x: cx,
      baselineTopY: topY + 8.6,
      size: ctxSize,
      role: ctxRole,
      color: isFormula ? COLORS.ink : COLORS.sub,
      fonts,
      pageH,
    });
    if (isFormula) {
      const uY = pageH - (topY + 10.8);
      page.drawLine({
        start: { x: cx, y: uY },
        end: { x: x + w, y: uY },
        thickness: 1.0,
        color: COLORS.vermilion,
      });
    }
  }

  if (!isFormula) {
    const lineY = pageH - (topY + 13.5);
    page.drawLine({
      start: { x, y: lineY },
      end: { x: x + w, y: lineY },
      thickness: 1.0,
      color: COLORS.ink,
    });
  }
}

const RAIL_PAD_X = 11;
const RAIL_PAD_TOP = 14;
const RAIL_ICON = 35;
const RAIL_MAST_H = RAIL_PAD_TOP + RAIL_ICON + 11 + 13;
const RAIL_BREAK_MIN = 16;
const RAIL_BREAK_MAX = 34;

/** 01~03 세 묶음이 머리와 아래 범례 사이에 들어가도록 행 높이와 묶음 사이 간격을 정한다. */
function planRail(model, { railW, frameH, fonts }) {
  const footH = model.keyGuide.showInRail ? 49 : 30;
  const plans = (model.rail ?? []).map((sec) => planRailSection(sec, { w: railW - RAIL_PAD_X * 2, fonts }));
  const breaks = Math.max(0, plans.length - 1);
  const availH = frameH - RAIL_MAST_H - footH - 11 - 8;
  const needAt = (s) => plans.reduce((sum, p) => sum + p.need(s), 0);
  const fit = largestScale(ROW_SCALE_MAX, ROW_SCALE_MIN, (s) => needAt(s) + breaks * RAIL_BREAK_MIN <= availH);
  const scale = fit ?? ROW_SCALE_MIN;
  const gap = breaks > 0 ? Math.min(RAIL_BREAK_MAX, Math.max(RAIL_BREAK_MIN, (availH - needAt(scale)) / breaks)) : 0;
  return { plans, scale, gap, footH, fits: fit !== null };
}

function drawRail(page, model, rail, iconImg, { railX, frameTopY, frameBottomY, railW, fonts, pageH }) {
  page.drawRectangle({
    x: railX,
    y: pageH - frameBottomY,
    width: railW,
    height: frameBottomY - frameTopY,
    color: COLORS.railBg,
  });

  const innerX = railX + RAIL_PAD_X;
  const innerW = railW - RAIL_PAD_X * 2;

  // 마스트헤드 (공식 앱 아이콘 + 타이틀)
  let cy = frameTopY + RAIL_PAD_TOP;
  const iconSize = RAIL_ICON;
  if (iconImg) {
    page.drawImage(iconImg, {
      x: innerX,
      y: pageH - (cy + iconSize),
      width: iconSize,
      height: iconSize,
    });
  } else {
    drawFallbackAppIcon(page, { x: innerX, topY: cy, size: iconSize, pageH });
  }

  const tx = innerX + iconSize + 9;
  const maxTextW = innerX + innerW - tx;
  drawMixedText(page, truncateMixedText(model.header.eyebrow, maxTextW, 6.4, 'mono', fonts), {
    x: tx,
    baselineTopY: cy + 6,
    size: 6.4,
    role: 'mono',
    color: COLORS.vermilion,
    fonts,
    pageH,
  });

  let titleSize = model.pageSize.width < 810 ? 14.2 : 15.2;
  while (titleSize > 11.2 && measureMixedText(model.header.title, titleSize, 'display', fonts) > maxTextW) {
    titleSize -= 0.4;
  }
  drawMixedText(page, truncateMixedText(model.header.title, maxTextW, titleSize, 'display', fonts), {
    x: tx,
    baselineTopY: cy + 22.6,
    size: titleSize,
    role: 'display',
    color: COLORS.inkStrong,
    fonts,
    pageH,
  });

  drawMixedText(page, truncateMixedText(model.header.subtitle, maxTextW, 7.6, 'body', fonts), {
    x: tx,
    baselineTopY: cy + 34.4,
    size: 7.6,
    role: 'body',
    color: COLORS.sub,
    fonts,
    pageH,
  });

  cy += iconSize + 11;
  page.drawLine({
    start: { x: innerX, y: pageH - cy },
    end: { x: innerX + innerW, y: pageH - cy },
    thickness: 0.9,
    color: COLORS.railDivider,
  });
  cy += 13;

  const { plans, scale, gap, footH } = rail;
  const footTopY = frameBottomY - 11 - footH;
  plans.forEach((plan, idx) => {
    cy = plan.draw(page, { x: innerX, topY: cy, scale, pageH });
    if (idx < plans.length - 1) {
      const lineY = pageH - (cy + gap * 0.45);
      page.drawLine({
        start: { x: innerX, y: lineY },
        end: { x: innerX + innerW, y: lineY },
        thickness: 0.65,
        color: COLORS.railDivider,
      });
      cy += gap;
    }
  });

  // 좌측 하단 범례 & 메타
  let fy = footTopY;
  page.drawLine({
    start: { x: innerX, y: pageH - fy },
    end: { x: innerX + innerW, y: pageH - fy },
    thickness: 0.9,
    color: COLORS.railDivider,
  });
  fy += 6;

  // ★ 자주 쓰는 핵심 키 + ● 내가 바꾼 키
  const starLegW = measureMixedText(model.header.legendStar, 7.4, 'bodyBold', fonts) + 21;
  drawRoundedRect(page, {
    x: innerX,
    topY: fy,
    w: starLegW,
    h: 13.5,
    r: 2.2,
    color: COLORS.starRailBg,
    pageH,
  });
  page.drawRectangle({
    x: innerX,
    y: pageH - (fy + 13.5),
    width: 2.0,
    height: 13.5,
    color: COLORS.starBar,
  });
  drawStarIcon(page, { x: innerX + 4.5, topY: fy + 2.8, size: 7.8, pageH });
  drawMixedText(page, model.header.legendStar, {
    x: innerX + 15,
    baselineTopY: fy + 9.4,
    size: 7.4,
    role: 'bodyBold',
    color: COLORS.inkStrong,
    fonts,
    pageH,
  });

  const custW = measureMixedText(model.header.legendCustom, 7.4, 'bodyBold', fonts);
  const custTextX = innerX + innerW - custW;
  const sample = { x: custTextX - 15.5, topY: fy + 2.2, w: 10.5, h: 9.2 };
  drawRoundedRect(page, {
    ...sample,
    r: 1.8,
    color: COLORS.white,
    borderColor: COLORS.stdCapBorder,
    borderWidth: 0.65,
    pageH,
  });
  drawModifiedBadge(page, { rightX: sample.x + sample.w, topY: sample.topY, pageH });
  drawMixedText(page, model.header.legendCustom, {
    x: custTextX,
    baselineTopY: fy + 9.4,
    size: 7.4,
    role: 'bodyBold',
    color: COLORS.ink2,
    fonts,
    pageH,
  });

  fy += 17;

  if (model.keyGuide.showInRail) {
    drawRoundedRect(page, {
      x: innerX,
      topY: fy,
      w: innerW,
      h: 13,
      r: 2.2,
      color: COLORS.macBarBg,
      pageH,
    });
    const guideSize = fitTextSize(model.keyGuide.text, innerW - 8, 6.7, 5.4, 'body', fonts);
    const gw = measureMixedText(model.keyGuide.text, guideSize, 'body', fonts);
    drawMixedText(page, model.keyGuide.text, {
      x: innerX + (innerW - gw) / 2,
      baselineTopY: fy + 8.8,
      size: guideSize,
      role: 'body',
      color: COLORS.sub,
      fonts,
      pageH,
    });
    fy += 16;
  }

  const parts = model.header.meta.split(' · ');
  const leftMeta = parts[0] || '';
  const rightMeta = parts.slice(1).join(' · ');
  drawMixedText(page, leftMeta, {
    x: innerX,
    baselineTopY: frameBottomY - 12,
    size: 7.2,
    role: 'mono',
    color: COLORS.ink,
    fonts,
    pageH,
  });
  const rmW = measureMixedText(rightMeta, 7.2, 'mono', fonts);
  drawMixedText(page, rightMeta, {
    x: innerX + innerW - rmW,
    baselineTopY: frameBottomY - 12,
    size: 7.2,
    role: 'mono',
    color: COLORS.ink,
    fonts,
    pageH,
  });
}

/** 종이 네 변 여백(pt, 약 10mm) — 가정용 프린터의 인쇄 불가 영역을 피한다. */
const PAGE_MARGIN = 28;

function drawExtraPage(page, model, pageModel, iconImg, { fonts }) {
  const { width: pageW, height: pageH } = model.pageSize;
  const marginX = PAGE_MARGIN;
  const contentW = pageW - marginX * 2;
  const topY = PAGE_MARGIN;

  page.drawRectangle({ x: 0, y: 0, width: pageW, height: pageH, color: COLORS.paper });

  // 상단 스위스 헤더 바
  if (iconImg) {
    page.drawImage(iconImg, { x: marginX, y: pageH - (topY + 18), width: 18, height: 18 });
  } else {
    drawFallbackAppIcon(page, { x: marginX, topY, size: 18, pageH });
  }
  drawMixedText(page, model.header.title, {
    x: marginX + 24,
    baselineTopY: topY + 13,
    size: 13,
    role: 'display',
    color: COLORS.inkStrong,
    fonts,
    pageH,
  });
  const metaW = measureMixedText(model.header.meta, 7.6, 'mono', fonts);
  drawMixedText(page, model.header.meta, {
    x: marginX + contentW - metaW,
    baselineTopY: topY + 12.5,
    size: 7.6,
    role: 'mono',
    color: COLORS.sub,
    fonts,
    pageH,
  });

  const ruleTopY = topY + 23;
  page.drawLine({
    start: { x: marginX, y: pageH - ruleTopY },
    end: { x: marginX + contentW, y: pageH - ruleTopY },
    thickness: 1.6,
    color: COLORS.ink,
  });

  const gridTopY = ruleTopY + 10;
  const colGap = 14;
  const colW = (contentW - colGap * 2) / 3;
  const cols = pageModel.columns ?? [[], [], []];

  for (let c = 0; c < 3; c += 1) {
    let y = gridTopY;
    const cx = marginX + c * (colW + colGap);
    for (const sec of cols[c]) {
      drawCellHeader(page, {
        icon: 'tools',
        num: '+',
        title: sec.title,
        ctx: sec.tag === sec.title ? '' : sec.tag,
        x: cx,
        topY: y,
        w: colW,
        isFormula: false,
        fonts,
        pageH,
      });
      const blocks = sec.rows.map((r) => planRow(r, { w: colW, fonts }));
      y = drawBlocks(page, blocks, 1, { x: cx, topY: y + CELL_HEAD_H, pageH });
      y += 12;
    }
  }

  // 하단 푸터
  const footLineY = pageH - PAGE_MARGIN - 11;
  page.drawLine({
    start: { x: marginX, y: pageH - footLineY },
    end: { x: marginX + contentW, y: pageH - footLineY },
    thickness: 1.0,
    color: COLORS.ink,
  });
  const pageText = `${model.footer.right} · ${model.footer.pagePattern(pageModel.pageNumber, model.pages.length)}`;
  const pw = measureMixedText(pageText, 7.2, 'mono', fonts);
  drawMixedText(page, pageText, {
    x: marginX + contentW - pw,
    baselineTopY: footLineY + 11,
    size: 7.2,
    role: 'mono',
    color: COLORS.sub,
    fonts,
    pageH,
  });
}

/**
 * 1쪽 전체 배치. 긴 키가 아주 많아 행을 줄여도 안 들어가면, 종이를 조금 크게 잡아 배치한 뒤 통째로 축소해
 * 글자끼리 겹치거나 틀을 넘는 일 없이 한 장에 담는다(`zoom`은 잡은 종이 크기의 배수).
 */
function planMainPage(model, fonts) {
  let plan;
  for (let zoom = 1; zoom <= 1.6; zoom += 0.04) {
    const pageW = model.pageSize.width * zoom;
    const pageH = model.pageSize.height * zoom;
    const margin = PAGE_MARGIN * zoom;
    const contentW = pageW - margin * 2;
    const frameH = pageH - margin * 2;
    const railW = contentW * 0.278;
    const colUnit = (contentW - railW) / (0.95 + 1.07 + 0.98);
    const colWidths = [colUnit * 0.95, colUnit * 1.07, colUnit * 0.98];
    const rail = planRail(model, { railW, frameH, fonts });
    const matrix = planMatrix(model.matrix, { colWidths, frameH, fonts });
    plan = { zoom, pageW, pageH, margin, contentW, frameH, railW, colWidths, rail, matrix };
    if (rail.fits && matrix.fits) break;
  }
  return plan;
}

function withTimeout(promise, ms, label) {
  let timer;
  const timeoutPromise = new Promise((_, reject) => {
    timer = setTimeout(() => {
      reject(new Error(`${label} 시간 초과 (${ms}ms)`));
    }, ms);
    timer.unref?.();
  });
  return Promise.race([promise, timeoutPromise]).finally(() => {
    if (timer !== undefined) clearTimeout(timer);
  });
}

/**
 * `InkState.shortcuts`에서 Swiss Editorial Pro (시안 B+) 벡터 PDF 바이트(`Uint8Array`)를 생성한다.
 * @param {{
 *   shortcuts?: Array<{ id: string, scope?: string, group?: string, label?: string, combo?: string, modified?: boolean, windowsOnly?: boolean, later?: boolean }>,
 *   lang?: string,
 *   os?: string,
 *   date?: string,
 *   version?: string,
 *   region?: string,
 *   fkeyStandardConfirmed?: boolean,
 * }} [options]
 * @returns {Promise<Uint8Array>}
 */
export async function buildShortcutSheetPdf(options = {}) {
  const model = buildShortcutSheetModel(options);
  const [rawFonts, rawIconBytes] = await Promise.all([
    withTimeout(loadPdfFonts(), 15000, 'loadPdfFonts'),
    withTimeout(loadPdfAppIcon(), 15000, 'loadPdfAppIcon'),
  ]);

  const pdfDoc = await withTimeout(PDFDocument.create(), 15000, 'PDFDocument.create');
  pdfDoc.registerFontkit(fontkit);
  pdfDoc.setTitle(model.header.title);
  pdfDoc.setCreator('ShookShok');
  pdfDoc.setProducer('ShookShok PDF Generator');

  const fonts = {
    display: await withTimeout(pdfDoc.embedFont(rawFonts.display, { subset: true }), 15000, 'embedFont(display)'),
    body: await withTimeout(pdfDoc.embedFont(rawFonts.body, { subset: true }), 15000, 'embedFont(body)'),
    bodyBold: await withTimeout(pdfDoc.embedFont(rawFonts.bodyBold, { subset: true }), 15000, 'embedFont(bodyBold)'),
    mono: await withTimeout(pdfDoc.embedFont(rawFonts.mono, { subset: true }), 15000, 'embedFont(mono)'),
    symbols: await withTimeout(pdfDoc.embedFont(rawFonts.symbols, { subset: true }), 15000, 'embedFont(symbols)'),
  };

  let iconImg = null;
  if (rawIconBytes) {
    try {
      iconImg = await withTimeout(pdfDoc.embedPng(rawIconBytes), 15000, 'embedPng(appIcon)');
    } catch {
      iconImg = null;
    }
  }

  const main = planMainPage(model, fonts);
  const { pageW, pageH, contentW, frameH, railW, colWidths } = main;
  const marginX = main.margin;
  const frameTopY = main.margin;
  const frameBottomY = pageH - main.margin;
  const matrixX = marginX + railW;
  const colXs = [matrixX, matrixX + colWidths[0], matrixX + colWidths[0] + colWidths[1]];

  for (const pageModel of model.pages) {
    const page = pdfDoc.addPage([model.pageSize.width, model.pageSize.height]);

    if (pageModel.kind === 'extra') {
      drawExtraPage(page, model, pageModel, iconImg, { fonts });
      continue;
    }

    if (main.zoom !== 1) page.pushOperators(concatTransformationMatrix(1 / main.zoom, 0, 0, 1 / main.zoom, 0, 0));

    // 1) 아이보리 바탕
    page.drawRectangle({ x: 0, y: 0, width: pageW, height: pageH, color: COLORS.paper });

    // 2) 좌측 핵심 기둥
    drawRail(page, model, main.rail, iconImg, {
      railX: marginX,
      frameTopY,
      frameBottomY,
      railW,
      fonts,
      pageH,
    });

    // 3) 우측 3×2 매트릭스 셀 6개
    const { plans, scale, topH } = main.matrix;
    plans.forEach((plan, i) => {
      const isTop = i < 3;
      plan.draw(page, {
        x: colXs[i % 3],
        topY: isTop ? frameTopY : frameTopY + topH,
        h: isTop ? topH : frameH - topH,
        scale,
        pageH,
      });
    });

    // 4) 스위스 헤어라인 격자 + 상하단 기준 프레임 + 좌우 분할선
    // 내부 세로 헤어라인 2개
    for (let c = 1; c < 3; c += 1) {
      page.drawLine({
        start: { x: colXs[c], y: pageH - frameTopY },
        end: { x: colXs[c], y: pageH - frameBottomY },
        thickness: 0.65,
        color: COLORS.hair,
      });
    }
    // 내부 가로 헤어라인 1개 (매트릭스 영역만)
    const midY = pageH - (frameTopY + topH);
    page.drawLine({
      start: { x: matrixX, y: midY },
      end: { x: marginX + contentW, y: midY },
      thickness: 0.65,
      color: COLORS.hair,
    });
    // 레일-매트릭스 세로 기준선
    page.drawLine({
      start: { x: matrixX, y: pageH - frameTopY },
      end: { x: matrixX, y: pageH - frameBottomY },
      thickness: 1.15,
      color: COLORS.ink,
    });
    // 상단·하단 프레임 기준선
    page.drawLine({
      start: { x: marginX, y: pageH - frameTopY },
      end: { x: marginX + contentW, y: pageH - frameTopY },
      thickness: 1.8,
      color: COLORS.ink,
    });
    page.drawLine({
      start: { x: marginX, y: pageH - frameBottomY },
      end: { x: marginX + contentW, y: pageH - frameBottomY },
      thickness: 1.15,
      color: COLORS.ink,
    });

    // 2쪽 이상일 때 하단 오른쪽 모서리에 쪽 표시
    if (model.pages.length > 1) {
      const pageLabel = model.footer.pagePattern(pageModel.pageNumber, model.pages.length);
      const pw = measureMixedText(pageLabel, 6.8, 'mono', fonts);
      drawMixedText(page, pageLabel, {
        x: marginX + contentW - pw,
        baselineTopY: frameBottomY + 9.5,
        size: 6.8,
        role: 'mono',
        color: COLORS.sub,
        fonts,
        pageH,
      });
    }
  }

  return withTimeout(pdfDoc.save(), 15000, 'pdfDoc.save');
}
