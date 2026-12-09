// 클립보드 보관함 순수 뷰 모델(필터 · 페이지네이션 · 안전한 하이라이트 조각 · 그리드 이동)

export const ALLOWED_MAX_ITEMS = [5, 10, 20, 30, 50];

/**
 * 유형 필터 및 검색어로 보관함 항목을 거른다.
 * @param {Array<any>} entries
 * @param {{ kind?: 'all'|'pinned'|'text'|'image'|'color', query?: string }} [opts]
 */
export function filterVaultEntries(entries, opts = {}) {
  const list = Array.isArray(entries) ? entries : [];
  const kind = opts.kind ?? 'all';
  const rawQuery = String(opts.query ?? '').trim().toLowerCase();

  return list.filter((item) => {
    if (!item || typeof item !== 'object') return false;
    if (kind === 'pinned' && !item.pinned) return false;
    if (kind === 'text' && item.kind !== 'text' && item.kind !== 'url') return false;
    if (kind === 'image' && item.kind !== 'image') return false;
    if (kind === 'color' && item.kind !== 'color') return false;

    if (!rawQuery) return true;
    const haystack = [
      item.preview,
      item.text,
      item.color?.hex,
      item.color?.rgb,
      item.image ? `${item.image.width}x${item.image.height} ${item.image.width}×${item.image.height} ${item.image.format}` : '',
    ]
      .filter(Boolean)
      .join('\n')
      .toLowerCase();
    return haystack.includes(rawQuery);
  });
}

/**
 * 목록을 페이지 단위로 자르고 0-base 페이지 번호를 안전하게 보정한다.
 * @template T
 * @param {Array<T>} entries
 * @param {number} page
 * @param {number} pageSize
 */
export function paginateEntries(entries, page, pageSize) {
  const list = Array.isArray(entries) ? entries : [];
  const size = Math.max(1, Number(pageSize) || 1);
  const total = list.length;
  const totalPages = Math.max(1, Math.ceil(total / size));
  const safePage = Math.max(0, Math.min(Math.trunc(Number(page) || 0), totalPages - 1));
  const offset = safePage * size;
  const items = list.slice(offset, offset + size);
  const start = total === 0 ? 0 : offset + 1;
  const end = offset + items.length;
  return {
    items,
    page: safePage,
    totalPages,
    start,
    end,
    total,
  };
}

/**
 * XSS 없이 안전한 렌더링을 위해 `{ text, hit }[]` 토큰 배열로 분할한다(`{@html}` 금지).
 * @param {string} text
 * @param {string} query
 * @returns {Array<{ text: string, hit: boolean }>}
 */
export function highlightTokens(text, query) {
  const src = String(text ?? '');
  const q = String(query ?? '').trim();
  if (!src) return [];
  if (!q) return [{ text: src, hit: false }];

  const lowerSrc = src.toLowerCase();
  const lowerQ = q.toLowerCase();
  /** @type {Array<{ text: string, hit: boolean }>} */
  const out = [];
  let cursor = 0;
  while (cursor < src.length) {
    const idx = lowerSrc.indexOf(lowerQ, cursor);
    if (idx < 0) {
      out.push({ text: src.slice(cursor), hit: false });
      break;
    }
    if (idx > cursor) {
      out.push({ text: src.slice(cursor, idx), hit: false });
    }
    const end = idx + q.length;
    out.push({ text: src.slice(idx, end), hit: true });
    cursor = end;
  }
  return out;
}

/**
 * 바이트 크기를 읽기 쉬운 tabular 문자열로 바꾼다.
 * @param {number} bytes
 */
export function formatVaultBytes(bytes) {
  const n = Math.max(0, Number(bytes) || 0);
  if (n < 1024) return `${n} B`;
  if (n < 1024 * 1024) return `${(n / 1024).toFixed(n >= 100 * 1024 ? 0 : 1)} KB`;
  const mb = n / (1024 * 1024);
  if (mb >= 100 || Math.abs(mb - Math.round(mb)) < 0.05) {
    return `${Math.round(mb)} MB`;
  }
  return `${mb.toFixed(1)} MB`;
}

/**
 * 보관함 그리드에서 방향키 이동 시 다음 인덱스 또는 페이지 전환 신호를 계산한다.
 * @param {number} index
 * @param {number} cols
 * @param {number} len
 * @param {string} key
 * @returns {{ nextIndex: number, pageDelta: -1 | 0 | 1 }}
 */
export function moveGridIndex(index, cols, len, key) {
  if (len <= 0) return { nextIndex: -1, pageDelta: 0 };
  const safeCols = Math.max(1, cols);
  const cur = Math.max(0, Math.min(index, len - 1));
  if (key === 'ArrowRight') {
    if (cur + 1 < len) return { nextIndex: cur + 1, pageDelta: 0 };
    return { nextIndex: 0, pageDelta: 1 };
  }
  if (key === 'ArrowLeft') {
    if (cur - 1 >= 0) return { nextIndex: cur - 1, pageDelta: 0 };
    return { nextIndex: Math.max(0, len - 1), pageDelta: -1 };
  }
  if (key === 'ArrowDown') {
    if (cur + safeCols < len) return { nextIndex: cur + safeCols, pageDelta: 0 };
    return { nextIndex: cur, pageDelta: 0 };
  }
  if (key === 'ArrowUp') {
    if (cur - safeCols >= 0) return { nextIndex: cur - safeCols, pageDelta: 0 };
    return { nextIndex: cur, pageDelta: 0 };
  }
  return { nextIndex: cur, pageDelta: 0 };
}

/**
 * 짧은 HH:MM 시각 형식을 반환한다.
 * @param {number} epochMs
 */
export function formatVaultClock(epochMs) {
  const ts = Number(epochMs);
  if (!Number.isFinite(ts) || ts <= 0) return '--:--';
  const d = new Date(ts);
  const hh = String(d.getHours()).padStart(2, '0');
  const mm = String(d.getMinutes()).padStart(2, '0');
  return `${hh}:${mm}`;
}

/**
 * 항목의 짧은 상태 요약을 반환한다(`14:02 · 42자` 또는 `1920×1080 · WebP`).
 * @param {any} entry
 * @param {(key: string, vars?: Record<string, any>) => string} translate
 */
export function entryMetaLabel(entry, translate) {
  if (!entry) return '';
  if (entry.kind === 'image' && entry.image) {
    const fmt = String(entry.image.format ?? 'webp').toUpperCase();
    return `${entry.image.width}×${entry.image.height} · ${fmt}`;
  }
  if (entry.kind === 'color' && entry.color) {
    return `${entry.color.hex} · ${entry.color.rgb}`;
  }
  const len = String(entry.text ?? entry.preview ?? '').length;
  return translate('clipboard.widget.typeChars', { n: len });
}

/**
 * 호버 프리뷰 카드의 뷰포트 내 안전 좌표와 배치 방향(하단 우선 · 부족 시 상단 플립)을 계산한다.
 * @param {{
 *   anchorRect: { left?: number, top?: number, bottom?: number, width?: number, height?: number },
 *   cardSize: { width: number, height: number },
 *   viewport: { width: number, height: number },
 *   margin?: number,
 *   gap?: number,
 * }} opts
 * @returns {{ left: number, top: number, placement: 'bottom' | 'top' }}
 */
export function computeVaultPreviewRect({ anchorRect, cardSize, viewport, margin = 12, gap = 10 }) {
  const vw = Math.max(0, Number(viewport?.width) || 900);
  const vh = Math.max(0, Number(viewport?.height) || 640);
  const w = Math.max(0, Number(cardSize?.width) || 304);
  const h = Math.max(0, Number(cardSize?.height) || 180);

  const ax = Number(anchorRect?.left) || 0;
  const aw = Number(anchorRect?.width) || 26;
  const ay = Number(anchorRect?.top) || 0;
  const ah = Number(anchorRect?.height) || 26;
  const ab = Number.isFinite(anchorRect?.bottom) ? Number(anchorRect.bottom) : ay + ah;

  const maxLeft = Math.max(margin, vw - w - margin);
  const centeredLeft = ax + Math.round((aw - w) / 2);
  const left = Math.round(Math.max(margin, Math.min(centeredLeft, maxLeft)));

  const bottomTop = ab + gap;
  const topFlipped = ay - gap - h;
  const maxTop = Math.max(margin, vh - h - margin);

  /** @type {'bottom' | 'top'} */
  let placement = 'bottom';
  let rawTop = bottomTop;
  if (bottomTop + h + margin <= vh) {
    placement = 'bottom';
    rawTop = bottomTop;
  } else if (topFlipped >= margin) {
    placement = 'top';
    rawTop = topFlipped;
  } else if (vh - ab >= ay) {
    placement = 'bottom';
    rawTop = bottomTop;
  } else {
    placement = 'top';
    rawTop = topFlipped;
  }

  const top = Math.round(Math.max(margin, Math.min(rawTop, maxTop)));
  return { left, top, placement };
}

/**
 * HEX 또는 RGB 문자열에서 `[r, g, b]`(0~255)를 추출한다.
 * @param {{ hex?: string, rgb?: string } | null | undefined} color
 * @returns {[number, number, number]}
 */
function parseVaultColorRgb(color) {
  const hexRaw = String(color?.hex ?? '').trim();
  const hexMatch = /^#([0-9a-f]{3}|[0-9a-f]{6})$/i.exec(hexRaw);
  if (hexMatch) {
    const h = hexMatch[1];
    if (h.length === 3) {
      return [
        parseInt(h[0] + h[0], 16),
        parseInt(h[1] + h[1], 16),
        parseInt(h[2] + h[2], 16),
      ];
    }
    return [
      parseInt(h.slice(0, 2), 16),
      parseInt(h.slice(2, 4), 16),
      parseInt(h.slice(4, 6), 16),
    ];
  }
  const rgbMatch = /^rgba?\(\s*(\d{1,3})\s*,\s*(\d{1,3})\s*,\s*(\d{1,3})/i.exec(String(color?.rgb ?? ''));
  if (rgbMatch) {
    const clampByte = (v) => Math.max(0, Math.min(255, Number(v) || 0));
    return [clampByte(rgbMatch[1]), clampByte(rgbMatch[2]), clampByte(rgbMatch[3])];
  }
  return [128, 128, 128];
}

/**
 * 색상 보관함 항목용 HEX · RGB · HSL 문자열과 WCAG 대비 토큰을 계산한다.
 * @param {{ hex?: string, rgb?: string } | null | undefined} color
 * @returns {{
 *   hex: string,
 *   rgb: string,
 *   hsl: string,
 *   textToken: '--ink-vault-swatch-fg-light' | '--ink-vault-swatch-fg-dark',
 *   contrastLight: number,
 *   contrastDark: number,
 * }}
 */
export function buildColorFormats(color) {
  const [r, g, b] = parseVaultColorRgb(color);
  const toHex = (n) => n.toString(16).padStart(2, '0').toUpperCase();
  const hex = `#${toHex(r)}${toHex(g)}${toHex(b)}`;
  const rgb = `rgb(${r}, ${g}, ${b})`;

  const rn = r / 255;
  const gn = g / 255;
  const bn = b / 255;
  const max = Math.max(rn, gn, bn);
  const min = Math.min(rn, gn, bn);
  const d = max - min;
  let h = 0;
  if (d > 0) {
    if (max === rn) h = ((gn - bn) / d + (gn < bn ? 6 : 0)) * 60;
    else if (max === gn) h = ((bn - rn) / d + 2) * 60;
    else h = ((rn - gn) / d + 4) * 60;
  }
  const l = (max + min) / 2;
  const s = d === 0 ? 0 : d / (1 - Math.abs(2 * l - 1));
  const hsl = `hsl(${Math.round(h)}, ${Math.round(s * 100)}%, ${Math.round(l * 100)}%)`;

  const toLinear = (c) => {
    const n = c / 255;
    return n <= 0.03928 ? n / 12.92 : ((n + 0.055) / 1.055) ** 2.4;
  };
  const lum = 0.2126 * toLinear(r) + 0.7152 * toLinear(g) + 0.0722 * toLinear(b);
  const contrastLight = Number((1.05 / (lum + 0.05)).toFixed(1));
  const contrastDark = Number(((lum + 0.05) / 0.05).toFixed(1));
  const textToken = contrastLight >= contrastDark ? '--ink-vault-swatch-fg-light' : '--ink-vault-swatch-fg-dark';

  return { hex, rgb, hsl, textToken, contrastLight, contrastDark };
}
