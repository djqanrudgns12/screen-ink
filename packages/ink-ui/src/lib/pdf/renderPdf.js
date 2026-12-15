// 시안 B+(Swiss Editorial Pro) 벡터 PDF 생성기 — pdf-lib + @pdf-lib/fontkit, 네트워크 요청 0
import { PDFDocument, rgb } from 'pdf-lib';
import fontkit from '@pdf-lib/fontkit';
import { loadPdfAppIcon, loadPdfFonts } from './fonts.js';
import { buildShortcutSheetModel } from './layoutModel.js';

const SYMBOL_CHARS = new Set([
  '⌥', '⌘', '⇧', '⌃', '⌫', '⏎', '↩', '⇥', '⎋',
  '←', '↑', '→', '↓', '↔', '↕', '↖', '↗', '↘', '↙',
  '●', '○', '✓', '▾', '▸',
]);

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
  // 키캡 (3단계 + 커스텀)
  darkCapBg: hex('#1B1C20'),
  stdCapBorder: hex('#2E2E2B'),
  minorCapBg: hex('#FBFBF8'),
  minorCapBorder: hex('#ABA79C'),
  minorCapText: hex('#4D4C45'),
  muteCapBg: hex('#ECE9E0'),
  muteCapBorder: hex('#B4B0A4'),
  muteCapText: hex('#3E3D37'),
  customBg: hex('#FFF2E6'),
  customBorder: hex('#C84B00'),
  customText: hex('#B84200'),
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

function wrapText(text, maxWidth, size, role, fonts) {
  const words = String(text ?? '').split(/\s+/).filter(Boolean);
  const lines = [];
  let line = '';
  for (const word of words) {
    const test = line ? `${line} ${word}` : word;
    if (measureMixedText(test, size, role, fonts) <= maxWidth) {
      line = test;
    } else {
      if (line) lines.push(line);
      line = word;
    }
  }
  if (line) lines.push(line);
  return lines;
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

function resolveKeycapStyle({ tier, mute, modified, inRail }) {
  if (modified) {
    return {
      bg: COLORS.customBg,
      border: COLORS.customBorder,
      borderWidth: 0.85,
      fg: COLORS.customText,
    };
  }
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

function measureGroupsRight(row, tier, inRail, compact, fonts) {
  const spec = keycapSpec(tier, inRail, compact);
  const groups = row.groups ?? [];
  const sep = row.separator || '/';
  const sepSize = tier === 'minor' ? 6.6 : 7.0;
  const sepW = groups.length > 1 ? measureMixedText(sep, sepSize, 'body', fonts) + (sep.length > 1 ? 4 : 5) : 0;

  let totalW = 0;
  const measuredGroups = groups.map((g, idx) => {
    const mute = Boolean(g.mute);
    const caps = (g.tokens ?? []).map((tok) => measureKeycap(tok, spec, mute, fonts));
    const gw = caps.reduce((sum, c) => sum + c.w, 0) + Math.max(0, caps.length - 1) * spec.gap;
    totalW += gw + (idx > 0 ? sepW : 0);
    return { caps, mute, modified: Boolean(g.modified) };
  });

  return { spec, sep, sepSize, sepW, totalW, groups: measuredGroups };
}

function drawGroupsRight(page, measured, { rightX, rowTopY, rowH, tier, inRail, fonts, pageH }) {
  const { spec, sep, sepSize, sepW, totalW, groups } = measured;
  const capTopY = rowTopY + (rowH - spec.h) / 2;
  let cx = rightX - totalW;

  groups.forEach((grp, gIdx) => {
    if (gIdx > 0) {
      const sw = measureMixedText(sep, sepSize, 'body', fonts);
      drawMixedText(page, sep, {
        x: cx + (sepW - sw) / 2,
        baselineTopY: rowTopY + rowH * 0.5 + sepSize * 0.34,
        size: sepSize,
        role: 'body',
        color: COLORS.sub,
        fonts,
        pageH,
      });
      cx += sepW;
    }

    const style = resolveKeycapStyle({
      tier,
      mute: grp.mute,
      modified: grp.modified,
      inRail,
    });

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
  });
}

function drawMatrixRow(page, row, { x, topY, w, h, showDivider, fonts, pageH }) {
  const tier = row.tier || 'std';
  const isStar = tier === 'star';
  const mod = Boolean(row.modified);

  if (isStar) {
    drawRoundedRect(page, {
      x: x - 2,
      topY: topY + 0.6,
      w: w + 4,
      h: h - 1.2,
      r: 2.2,
      color: COLORS.starCellBg,
      pageH,
    });
    page.drawRectangle({
      x: x - 2,
      y: pageH - (topY + h - 0.6),
      width: 2.0,
      height: h - 1.2,
      color: COLORS.starBar,
    });
  }

  let measured = measureGroupsRight(row, tier, false, false, fonts);
  const labelSize = isStar ? 8.3 : tier === 'minor' ? 7.5 : 8.0;
  const labelRole = isStar ? 'bodyBold' : tier === 'minor' ? 'body' : 'bodyBold';
  const labelColor = isStar ? COLORS.inkStrong : tier === 'minor' ? COLORS.minorText : COLORS.ink2;

  let labelX = x + (isStar ? 3 : 1);
  if (mod) {
    page.drawCircle({
      x: labelX + 2.1,
      y: pageH - (topY + h / 2),
      size: 2.1,
      color: COLORS.vermilion,
    });
    labelX += 6.5;
  }
  if (isStar) {
    drawStarIcon(page, {
      x: labelX,
      topY: topY + (h - 8.2) / 2,
      size: 8.2,
      pageH,
    });
    labelX += 10.5;
  }

  // 라벨 폭이 너무 좁아지면 컴팩트 키캡 규격으로 자동 축소
  const minLabelNeed = measureMixedText(row.label, labelSize, labelRole, fonts);
  if (labelX + minLabelNeed + 5 > x + w - measured.totalW) {
    measured = measureGroupsRight(row, tier, false, true, fonts);
  }

  const maxLabelW = Math.max(24, x + w - measured.totalW - 5 - labelX);
  const labelText = truncateMixedText(row.label, maxLabelW, labelSize, labelRole, fonts);
  drawMixedText(page, labelText, {
    x: labelX,
    baselineTopY: topY + h * 0.5 + labelSize * 0.34,
    size: labelSize,
    role: labelRole,
    color: labelColor,
    fonts,
    pageH,
  });

  drawGroupsRight(page, measured, {
    rightX: x + w - (isStar ? 1 : 0),
    rowTopY: topY,
    rowH: h,
    tier,
    inRail: false,
    fonts,
    pageH,
  });

  if (showDivider && !isStar) {
    const lineY = pageH - (topY + h);
    page.drawLine({
      start: { x, y: lineY },
      end: { x: x + w, y: lineY },
      thickness: 0.45,
      color: COLORS.rowHair,
    });
  }
}

function drawRailRow(page, row, { x, topY, w, h, showDivider, fonts, pageH }) {
  const tier = row.tier || 'std';
  const isStar = tier === 'star';
  const mod = Boolean(row.modified);

  if (isStar) {
    drawRoundedRect(page, {
      x,
      topY: topY + 0.8,
      w,
      h: h - 1.6,
      r: 2.8,
      color: COLORS.starRailBg,
      pageH,
    });
    page.drawRectangle({
      x,
      y: pageH - (topY + h - 0.8),
      width: 2.4,
      height: h - 1.6,
      color: COLORS.starBar,
    });
  }

  let measured = measureGroupsRight(row, tier, true, false, fonts);
  const labelSize = isStar ? 9.1 : 8.4;
  const labelRole = 'bodyBold';
  const labelColor = isStar ? COLORS.inkStrong : COLORS.ink2;

  let labelX = x + 5;
  if (mod) {
    page.drawCircle({
      x: labelX + 2.1,
      y: pageH - (topY + h / 2),
      size: 2.1,
      color: COLORS.vermilion,
    });
    labelX += 6.5;
  }
  if (isStar) {
    drawStarIcon(page, {
      x: labelX,
      topY: topY + (h - 8.6) / 2,
      size: 8.6,
      pageH,
    });
    labelX += 11.5;
  }

  const minNeed = measureMixedText(row.label, labelSize, labelRole, fonts);
  if (labelX + minNeed + 6 > x + w - measured.totalW) {
    measured = measureGroupsRight(row, tier, true, true, fonts);
  }

  const maxLabelW = Math.max(24, x + w - measured.totalW - 6 - labelX);
  const labelText = truncateMixedText(row.label, maxLabelW, labelSize, labelRole, fonts);
  drawMixedText(page, labelText, {
    x: labelX,
    baselineTopY: topY + h * 0.5 + labelSize * 0.34,
    size: labelSize,
    role: labelRole,
    color: labelColor,
    fonts,
    pageH,
  });

  drawGroupsRight(page, measured, {
    rightX: x + w - 4,
    rowTopY: topY,
    rowH: h,
    tier,
    inRail: true,
    fonts,
    pageH,
  });

  if (showDivider && !isStar) {
    const lineY = pageH - (topY + h);
    page.drawLine({
      start: { x: x + 4, y: lineY },
      end: { x: x + w - 4, y: lineY },
      thickness: 0.45,
      color: COLORS.railDivider,
    });
  }
}

function drawMinorChips(page, chips, { x, topY, w, fonts, pageH }) {
  if (!chips || chips.length === 0) return topY;
  let cx = x + 3;
  let cy = topY + 3;
  const lineH = 15.5;
  const spec = keycapSpec('minor', true, false);
  spec.h = 12.0;
  spec.size = 6.7;

  for (const chip of chips) {
    const style = resolveKeycapStyle({
      tier: 'minor',
      mute: false,
      modified: Boolean(chip.modified),
      inRail: true,
    });
    const caps = (chip.tokens ?? []).map((tok) => measureKeycap(tok, spec, false, fonts));
    const capsW = caps.reduce((s, c) => s + c.w, 0) + Math.max(0, caps.length - 1) * spec.gap;
    const lblW = measureMixedText(chip.label, 7.2, 'body', fonts);
    const modDotW = chip.modified ? 6 : 0;
    const totalChipW = modDotW + capsW + 3.5 + lblW;

    if (cx > x + 4 && cx + totalChipW > x + w - 2) {
      cx = x + 3;
      cy += lineH;
    }

    let kx = cx;
    if (chip.modified) {
      page.drawCircle({
        x: kx + 2,
        y: pageH - (cy + spec.h / 2),
        size: 1.8,
        color: COLORS.vermilion,
      });
      kx += 5.5;
    }
    caps.forEach((cap, idx) => {
      drawKeycap(page, {
        tok: cap.tok,
        role: cap.role,
        x: kx,
        topY: cy,
        w: cap.w,
        h: spec.h,
        size: spec.size,
        r: spec.r,
        style,
        fonts,
        pageH,
      });
      kx += cap.w + (idx < caps.length - 1 ? spec.gap : 0);
    });
    drawMixedText(page, chip.label, {
      x: kx + 3.5,
      baselineTopY: cy + spec.h * 0.5 + 7.2 * 0.34,
      size: 7.2,
      role: 'body',
      color: COLORS.minorText,
      fonts,
      pageH,
    });
    cx += totalChipW + 8;
  }

  return cy + lineH + 2;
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

  const ctxRole = isFormula ? 'mono' : 'body';
  const ctxSize = isFormula ? 7.5 : 7.2;
  const ctxW = ctx ? measureMixedText(ctx, ctxSize, ctxRole, fonts) : 0;
  const titleX = numX + numW + 4;
  const maxTitleW = Math.max(30, x + w - ctxW - 6 - titleX);
  const safeTitle = truncateMixedText(title, maxTitleW, 9.5, 'display', fonts);

  drawMixedText(page, safeTitle, {
    x: titleX,
    baselineTopY: topY + 9.2,
    size: 9.5,
    role: 'display',
    color: COLORS.inkStrong,
    fonts,
    pageH,
  });

  if (ctx) {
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

  return topY + (isFormula ? 15 : 17.5);
}

function drawRail(page, model, iconImg, { railX, frameTopY, frameBottomY, railW, fonts, pageH }) {
  page.drawRectangle({
    x: railX,
    y: pageH - frameBottomY,
    width: railW,
    height: frameBottomY - frameTopY,
    color: COLORS.railBg,
  });

  const padL = 10;
  const padR = 11;
  const innerX = railX + padL;
  const innerW = railW - padL - padR;

  // 마스트헤드 (공식 앱 아이콘 + 타이틀)
  let cy = frameTopY + 11;
  const iconSize = 31;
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

  const tx = innerX + iconSize + 8;
  const maxTextW = innerX + innerW - tx;
  drawMixedText(page, truncateMixedText(model.header.eyebrow, maxTextW, 6.8, 'mono', fonts), {
    x: tx,
    baselineTopY: cy + 6.8,
    size: 6.8,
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
    baselineTopY: cy + 20.4,
    size: titleSize,
    role: 'display',
    color: COLORS.inkStrong,
    fonts,
    pageH,
  });

  drawMixedText(page, truncateMixedText(model.header.subtitle, maxTextW, 7.6, 'body', fonts), {
    x: tx,
    baselineTopY: cy + 31.2,
    size: 7.6,
    role: 'body',
    color: COLORS.sub,
    fonts,
    pageH,
  });

  cy += iconSize + 8;
  page.drawLine({
    start: { x: innerX, y: pageH - cy },
    end: { x: innerX + innerW, y: pageH - cy },
    thickness: 0.9,
    color: COLORS.railDivider,
  });
  cy += 11;

  // 하단 범례/메타 예약 높이 계산 및 01~03 섹션 균등 분배
  const footH = model.keyGuide.showInRail ? 45 : 30;
  const footTopY = frameBottomY - 9 - footH;
  const sections = model.rail ?? [];

  const estimateChipsH = (chips) => {
    if (!chips || chips.length === 0) return 0;
    const spec = keycapSpec('minor', true, false);
    spec.h = 12.0;
    spec.size = 6.7;
    let cx = 3;
    let lines = 1;
    for (const chip of chips) {
      const caps = (chip.tokens ?? []).map((tok) => measureKeycap(tok, spec, false, fonts));
      const capsW = caps.reduce((s, c) => s + c.w, 0) + Math.max(0, caps.length - 1) * spec.gap;
      const lblW = measureMixedText(chip.label, 7.2, 'body', fonts);
      const wChip = (chip.modified ? 6 : 0) + capsW + 3.5 + lblW;
      if (cx > 4 && cx + wChip > innerW - 2) {
        cx = 3;
        lines += 1;
      }
      cx += wChip + 8;
    }
    return lines * 15.5 + 3;
  };

  const contentNeed = sections.reduce((sum, sec) => {
    const rowsH = sec.rows.reduce((rs, r) => rs + (r.tier === 'star' ? 22.5 : 18.0), 0);
    return sum + 15 + rowsH + estimateChipsH(sec.minorChips);
  }, 0);
  const availRailH = Math.max(contentNeed, footTopY - cy - 6);
  const gapPerBreak =
    sections.length > 1 ? Math.min(26, Math.max(12, (availRailH - contentNeed) / (sections.length - 1))) : 0;

  sections.forEach((sec, sIdx) => {
    cy = drawCellHeader(page, {
      icon: sec.icon,
      num: sec.num,
      title: sec.title,
      ctx: sec.formula,
      x: innerX,
      topY: cy,
      w: innerW,
      isFormula: true,
      fonts,
      pageH,
    });

    sec.rows.forEach((r, rIdx) => {
      const rh = r.tier === 'star' ? 20.5 : 17.5;
      drawRailRow(page, r, {
        x: innerX,
        topY: cy,
        w: innerW,
        h: rh,
        showDivider: rIdx < sec.rows.length - 1 && sec.rows[rIdx + 1]?.tier !== 'star',
        fonts,
        pageH,
      });
      cy += rh + (r.tier === 'star' ? 2 : 0.5);
    });

    if (sec.minorChips?.length > 0) {
      cy = drawMinorChips(page, sec.minorChips, { x: innerX, topY: cy + 1, w: innerW, fonts, pageH });
    }

    if (sIdx < sections.length - 1) {
      cy += gapPerBreak * 0.4;
      page.drawLine({
        start: { x: innerX, y: pageH - cy },
        end: { x: innerX + innerW, y: pageH - cy },
        thickness: 0.65,
        color: COLORS.railDivider,
      });
      cy += gapPerBreak * 0.6;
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
  page.drawCircle({
    x: custTextX - 5.5,
    y: pageH - (fy + 6.8),
    size: 2.3,
    color: COLORS.vermilion,
  });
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
    const gTxt = truncateMixedText(model.keyGuide.text, innerW - 8, 6.7, 'body', fonts);
    const gw = measureMixedText(gTxt, 6.7, 'body', fonts);
    drawMixedText(page, gTxt, {
      x: innerX + (innerW - gw) / 2,
      baselineTopY: fy + 8.8,
      size: 6.7,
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
    baselineTopY: frameBottomY - 11,
    size: 7.2,
    role: 'mono',
    color: COLORS.ink,
    fonts,
    pageH,
  });
  const rmW = measureMixedText(rightMeta, 7.2, 'mono', fonts);
  drawMixedText(page, rightMeta, {
    x: innerX + innerW - rmW,
    baselineTopY: frameBottomY - 11,
    size: 7.2,
    role: 'mono',
    color: COLORS.ink,
    fonts,
    pageH,
  });
}

function drawPaletteCellContent(page, cell, { x, topY, w, fonts, pageH }) {
  let y = topY;
  const spec = { size: 7.0, h: 12.6, minW: 13.0, padX: 3.0, r: 1.8, gap: 1.5 };

  // COLOR PALETTE (2열 × 4행)
  drawMixedText(page, cell.subColors, {
    x,
    baselineTopY: y + 7.2,
    size: 6.8,
    role: 'mono',
    color: COLORS.vermilion,
    fonts,
    pageH,
  });
  y += 11;

  const colGap2 = 10;
  const colW2 = (w - colGap2) / 2;
  const colorRowH = 15.5;
  cell.colors.forEach((c, idx) => {
    const r = Math.floor(idx / 2);
    const col = idx % 2;
    const cx = x + col * (colW2 + colGap2);
    const ry = y + r * colorRowH;

    page.drawCircle({
      x: cx + 3.2,
      y: pageH - (ry + colorRowH / 2),
      size: 2.9,
      color: hex(c.hex),
      borderColor: c.hasBorder ? hex('#8E8C84') : undefined,
      borderWidth: c.hasBorder ? 0.55 : 0,
    });
    drawMixedText(page, c.name, {
      x: cx + 9,
      baselineTopY: ry + colorRowH * 0.5 + 7.8 * 0.34,
      size: 7.8,
      role: 'bodyBold',
      color: COLORS.ink,
      fonts,
      pageH,
    });

    const style = resolveKeycapStyle({ tier: 'std', mute: false, modified: Boolean(c.modified), inRail: false });
    const caps = (c.tokens ?? []).map((tok) => measureKeycap(tok, spec, false, fonts));
    const totalW = caps.reduce((s, k) => s + k.w, 0) + Math.max(0, caps.length - 1) * spec.gap;
    let kx = cx + colW2 - totalW;
    caps.forEach((cap, kIdx) => {
      drawKeycap(page, {
        tok: cap.tok,
        role: cap.role,
        x: kx,
        topY: ry + (colorRowH - spec.h) / 2,
        w: cap.w,
        h: spec.h,
        size: spec.size,
        r: spec.r,
        style,
        fonts,
        pageH,
      });
      kx += cap.w + (kIdx < caps.length - 1 ? spec.gap : 0);
    });
  });

  y += Math.ceil(cell.colors.length / 2) * colorRowH + 4;
  page.drawLine({
    start: { x, y: pageH - y },
    end: { x: x + w, y: pageH - y },
    thickness: 0.65,
    color: COLORS.hair,
  });
  y += 6;

  // SHAPES & STICKERS (2열 × 3행 — 색상 그리드와 수직 정렬, 스티커·요소/Stickers 잘림 0)
  drawMixedText(page, cell.subShapes, {
    x,
    baselineTopY: y + 7.2,
    size: 6.8,
    role: 'mono',
    color: COLORS.vermilion,
    fonts,
    pageH,
  });
  y += 11;

  const shapeRowH = 15.2;
  cell.shapes.forEach((sh, idx) => {
    const r = Math.floor(idx / 2);
    const col = idx % 2;
    const cx = x + col * (colW2 + colGap2);
    const ry = y + r * shapeRowH;

    drawShapeIcon(page, sh.shapeIcon, { x: cx, topY: ry + (shapeRowH - 8.5) / 2, size: 8.5, pageH });

    const style = resolveKeycapStyle({ tier: 'std', mute: false, modified: Boolean(sh.modified), inRail: false });
    const caps = (sh.tokens ?? []).map((tok) => measureKeycap(tok, spec, false, fonts));
    const totalW = caps.reduce((s, k) => s + k.w, 0) + Math.max(0, caps.length - 1) * spec.gap;
    const maxLblW = Math.max(20, colW2 - 12 - totalW - 3);
    const lbl = truncateMixedText(sh.label, maxLblW, 7.8, 'bodyBold', fonts);

    drawMixedText(page, lbl, {
      x: cx + 11.5,
      baselineTopY: ry + shapeRowH * 0.5 + 7.8 * 0.34,
      size: 7.8,
      role: 'bodyBold',
      color: COLORS.ink,
      fonts,
      pageH,
    });

    let kx = cx + colW2 - totalW;
    caps.forEach((cap, kIdx) => {
      drawKeycap(page, {
        tok: cap.tok,
        role: cap.role,
        x: kx,
        topY: ry + (shapeRowH - spec.h) / 2,
        w: cap.w,
        h: spec.h,
        size: spec.size,
        r: spec.r,
        style,
        fonts,
        pageH,
      });
      kx += cap.w + (kIdx < caps.length - 1 ? spec.gap : 0);
    });
  });

  y += Math.ceil(cell.shapes.length / 2) * shapeRowH + 4;
  page.drawLine({
    start: { x, y: pageH - y },
    end: { x: x + w, y: pageH - y },
    thickness: 0.65,
    color: COLORS.hair,
  });
  y += 6;

  // INSTANT DRAG
  drawMixedText(page, cell.subDrag, {
    x,
    baselineTopY: y + 7.2,
    size: 6.8,
    role: 'bodyBold',
    color: COLORS.vermilion,
    fonts,
    pageH,
  });
  y += 11;

  cell.rows.forEach((r, idx) => {
    const rh = r.tier === 'star' ? 19.5 : 17.5;
    drawMatrixRow(page, r, {
      x,
      topY: y,
      w,
      h: rh,
      showDivider: idx < cell.rows.length - 1 && cell.rows[idx + 1]?.tier !== 'star',
      fonts,
      pageH,
    });
    y += rh + (r.tier === 'star' ? 1 : 0);
  });
}

function drawMatrixCell(page, cell, { x, topY, w, h, fonts, pageH }) {
  const padX = 9.5;
  const padTop = 8.5;
  const innerX = x + padX;
  const innerW = w - padX * 2;
  let y = topY + padTop;

  y = drawCellHeader(page, {
    icon: cell.icon,
    num: cell.num,
    title: cell.title,
    ctx: cell.ctx,
    x: innerX,
    topY: y,
    w: innerW,
    isFormula: false,
    fonts,
    pageH,
  });

  if (cell.kind === 'palette') {
    drawPaletteCellContent(page, cell, { x: innerX, topY: y, w: innerW, fonts, pageH });
    return;
  }

  if (cell.kind === 'subgroups') {
    cell.subgroups.forEach((sg, sgIdx) => {
      drawMixedText(page, sg.title, {
        x: innerX,
        baselineTopY: y + 7.4,
        size: 6.9,
        role: 'bodyBold',
        color: COLORS.vermilion,
        fonts,
        pageH,
      });
      y += 11;
      sg.rows.forEach((r, rIdx) => {
        const rh = r.tier === 'star' ? 19.5 : 17.8;
        drawMatrixRow(page, r, {
          x: innerX,
          topY: y,
          w: innerW,
          h: rh,
          showDivider: rIdx < sg.rows.length - 1 && sg.rows[rIdx + 1]?.tier !== 'star',
          fonts,
          pageH,
        });
        y += rh + (r.tier === 'star' ? 1 : 0);
      });
      if (sgIdx < cell.subgroups.length - 1) y += 7;
    });
    return;
  }

  // 일반 rows 셀 (04, 05, 07, 09)
  const rows = cell.rows ?? [];
  const bottomLimit = topY + h - 8;
  const footerBoxReserve = cell.tip ? 42 : cell.note ? 28 : 0;
  const availForRows = bottomLimit - footerBoxReserve - y;
  const baseTotal = rows.reduce((sum, r) => sum + (r.tier === 'star' ? 20 : 18), 0);
  const scaleStep = rows.length > 0 && baseTotal > availForRows ? availForRows / baseTotal : 1;

  rows.forEach((r, idx) => {
    const baseH = r.tier === 'star' ? 20 : r.tier === 'minor' ? 17.5 : 18.5;
    const rh = baseH * scaleStep;
    drawMatrixRow(page, r, {
      x: innerX,
      topY: y,
      w: innerW,
      h: rh,
      showDivider: idx < rows.length - 1 && rows[idx + 1]?.tier !== 'star',
      fonts,
      pageH,
    });
    y += rh + (r.tier === 'star' && scaleStep === 1 ? 1 : 0);
  });

  if (cell.note) {
    const lines = wrapText(cell.note, innerW - 14, 7.2, 'body', fonts);
    const boxH = Math.max(18, lines.length * 9.8 + 8);
    const noteTopY = bottomLimit - boxH;
    drawRoundedRect(page, {
      x: innerX,
      topY: noteTopY,
      w: innerW,
      h: boxH,
      r: 2.0,
      color: COLORS.railBg,
      pageH,
    });
    page.drawRectangle({
      x: innerX,
      y: pageH - (noteTopY + boxH),
      width: 1.8,
      height: boxH,
      color: hex('#8C887E'),
    });
    lines.forEach((line, lIdx) => {
      drawMixedText(page, line, {
        x: innerX + 6.5,
        baselineTopY: noteTopY + 10.8 + lIdx * 9.8,
        size: 7.2,
        role: 'body',
        color: COLORS.sub,
        fonts,
        pageH,
      });
    });
  }

  if (cell.tip) {
    const prefixW = measureMixedText(`${cell.tipLabel}  `, 7.2, 'mono', fonts);
    const lines = wrapText(cell.tip, innerW - 12, 7.3, 'body', fonts);
    const boxH = Math.max(24, lines.length * 10 + 10);
    const tipTopY = bottomLimit - boxH;
    page.drawRectangle({
      x: innerX,
      y: pageH - (tipTopY + boxH),
      width: innerW,
      height: boxH,
      color: COLORS.railBg,
    });
    page.drawLine({
      start: { x: innerX, y: pageH - tipTopY },
      end: { x: innerX + innerW, y: pageH - tipTopY },
      thickness: 1.1,
      color: COLORS.ink,
    });
    lines.forEach((line, lIdx) => {
      let lx = innerX + 6;
      if (lIdx === 0) {
        drawMixedText(page, cell.tipLabel, {
          x: lx,
          baselineTopY: tipTopY + 11.8,
          size: 7.2,
          role: 'mono',
          color: COLORS.vermilion,
          fonts,
          pageH,
        });
        lx += prefixW;
      }
      drawMixedText(page, line, {
        x: lIdx === 0 ? lx : innerX + 6,
        baselineTopY: tipTopY + 11.8 + lIdx * 10,
        size: 7.3,
        role: 'body',
        color: COLORS.ink2,
        fonts,
        pageH,
      });
    });
  }
}

function drawExtraPage(page, model, pageModel, iconImg, { fonts }) {
  const { width: pageW, height: pageH } = model.pageSize;
  const marginX = 18;
  const contentW = pageW - marginX * 2;
  const topY = 16;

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
      y = drawCellHeader(page, {
        icon: 'tools',
        num: '+',
        title: sec.title,
        ctx: sec.tag,
        x: cx,
        topY: y,
        w: colW,
        isFormula: false,
        fonts,
        pageH,
      });
      sec.rows.forEach((r, idx) => {
        drawMatrixRow(page, r, {
          x: cx,
          topY: y,
          w: colW,
          h: 18.5,
          showDivider: idx < sec.rows.length - 1,
          fonts,
          pageH,
        });
        y += 18.5;
      });
      y += 12;
    }
  }

  // 하단 푸터
  const footLineY = pageH - 28;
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

  const { width: pageW, height: pageH } = model.pageSize;
  const marginX = 18;
  const frameTopY = 14;
  const frameBottomY = pageH - 13;
  const frameH = frameBottomY - frameTopY;
  const contentW = pageW - marginX * 2;
  const railW = contentW * 0.278;
  const matrixX = marginX + railW;
  const matrixW = contentW - railW;

  const colUnit = matrixW / (0.95 + 1.07 + 0.98);
  const colWidths = [colUnit * 0.95, colUnit * 1.07, colUnit * 0.98];
  const colXs = [matrixX, matrixX + colWidths[0], matrixX + colWidths[0] + colWidths[1]];
  const topRowH = frameH * 0.605;
  const botRowH = frameH - topRowH;

  for (const pageModel of model.pages) {
    const page = pdfDoc.addPage([pageW, pageH]);

    if (pageModel.kind === 'extra') {
      drawExtraPage(page, model, pageModel, iconImg, { fonts });
      continue;
    }

    // 1) 아이보리 바탕
    page.drawRectangle({ x: 0, y: 0, width: pageW, height: pageH, color: COLORS.paper });

    // 2) 좌측 핵심 기둥
    drawRail(page, model, iconImg, {
      railX: marginX,
      frameTopY,
      frameBottomY,
      railW,
      fonts,
      pageH,
    });

    // 3) 우측 3×2 매트릭스 셀 6개
    const cells = pageModel.matrix ?? [];
    for (let i = 0; i < cells.length; i += 1) {
      const colIdx = i % 3;
      const rowIdx = Math.floor(i / 3);
      drawMatrixCell(page, cells[i], {
        x: colXs[colIdx],
        topY: rowIdx === 0 ? frameTopY : frameTopY + topRowH,
        w: colWidths[colIdx],
        h: rowIdx === 0 ? topRowH : botRowH,
        fonts,
        pageH,
      });
    }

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
    const midY = pageH - (frameTopY + topRowH);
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
