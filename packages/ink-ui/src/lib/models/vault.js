// 클립보드 보관함 순수 뷰 모델(필터 · 페이지네이션 · 안전한 하이라이트 조각 · 그리드 이동)

export const ALLOWED_MAX_ITEMS = [5, 10, 20, 30, 50];
export const ALLOWED_MAX_BYTES = [104_857_600, 262_144_000, 524_288_000];
export const DEFAULT_MAX_BYTES = 262_144_000;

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
