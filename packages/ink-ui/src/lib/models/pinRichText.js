// 텍스트 핀 순수 문자 오프셋 리치 서식 엔진 — contenteditable / innerHTML / execCommand 0건.
// 모든 서식은 불변 plain text 문자열 + 비겹침 runs[{start, end, ...}] 배열로 관리하며 선언적 SVG/DOM으로 렌더한다.

export const DEFAULT_CARD_STYLE = Object.freeze({
  fontSize: 13,
  fontFamily: '',
  color: '',
  bg: '',
  align: 'left',
  lineHeight: 1.52,
  bold: false,
  italic: false,
  underline: false,
  strike: false,
});

export const MIN_PIN_FONT_PX = 10;
export const MAX_PIN_FONT_PX = 96;
export const MAX_PIN_TEXT_BYTES = 64 * 1024;

/**
 * UTF-8 바이트 상한(`maxBytes`)을 넘지 않도록 코드포인트 경계를 지켜 잘라낸다(Rust `truncate_utf8_bytes` 대칭).
 * @param {string} text
 * @param {number} [maxBytes]
 */
export function truncateUtf8Bytes(text, maxBytes = MAX_PIN_TEXT_BYTES) {
  const s = String(text ?? '');
  if (maxBytes <= 0 || s.length === 0) return '';
  let bytes = 0;
  let i = 0;
  while (i < s.length) {
    const cp = s.codePointAt(i) ?? 0;
    const step = cp > 0xffff ? 2 : 1;
    const byteLen = cp <= 0x7f ? 1 : cp <= 0x7ff ? 2 : cp <= 0xffff ? 3 : 4;
    if (bytes + byteLen > maxBytes) break;
    bytes += byteLen;
    i += step;
  }
  return i === s.length ? s : s.slice(0, i);
}

const STYLE_KEYS = ['fontSize', 'fontFamily', 'color', 'bg', 'bold', 'italic', 'underline', 'strike'];

/**
 * 글자 크기(px)를 안전한 벡터 범위(10~96)로 고정한다.
 * @param {number} px
 */
export function clampFontSize(px) {
  const n = Number(px);
  if (!Number.isFinite(n)) return DEFAULT_CARD_STYLE.fontSize;
  return Math.min(MAX_PIN_FONT_PX, Math.max(MIN_PIN_FONT_PX, Math.round(n * 10) / 10));
}

/**
 * @param {Record<string, any>} style
 */
function pickRunProps(style) {
  /** @type {Record<string, any>} */
  const out = {};
  for (const k of STYLE_KEYS) {
    if (style[k] !== undefined && style[k] !== null && style[k] !== '') {
      out[k] = style[k];
    }
  }
  return out;
}

/**
 * @param {Record<string, any>} a
 * @param {Record<string, any>} b
 */
function sameStyle(a, b) {
  for (const k of STYLE_KEYS) {
    if ((a[k] ?? undefined) !== (b[k] ?? undefined)) return false;
  }
  return true;
}

/**
 * 비겹침·정렬·빈 구간 제거·동일 서식 인접 병합 정규화.
 * @param {number} textLen
 * @param {Array<Record<string, any>>} runs
 * @returns {Array<Record<string, any>>}
 */
export function normalizeRuns(textLen, runs) {
  if (!Number.isFinite(textLen) || textLen <= 0 || !Array.isArray(runs) || runs.length === 0) {
    return [];
  }
  // 1. 경계점 수집 후 원자 구간 분할
  const points = new Set([0, textLen]);
  for (const r of runs) {
    if (!r) continue;
    const s = Math.max(0, Math.min(textLen, Math.floor(r.start ?? 0)));
    const e = Math.max(0, Math.min(textLen, Math.floor(r.end ?? 0)));
    if (e > s) {
      points.add(s);
      points.add(e);
    }
  }
  const sorted = [...points].sort((a, b) => a - b);
  /** @type {Array<Record<string, any>>} */
  const merged = [];
  for (let i = 0; i < sorted.length - 1; i += 1) {
    const segStart = sorted[i];
    const segEnd = sorted[i + 1];
    if (segEnd <= segStart) continue;
    /** @type {Record<string, any>} */
    let style = {};
    for (const r of runs) {
      if (!r) continue;
      if ((r.start ?? 0) <= segStart && (r.end ?? 0) >= segEnd) {
        style = { ...style, ...pickRunProps(r) };
      }
    }
    if (Object.keys(style).length === 0) continue;
    const prev = merged.at(-1);
    if (prev && prev.end === segStart && sameStyle(prev, style)) {
      prev.end = segEnd;
    } else {
      merged.push({ start: segStart, end: segEnd, ...style });
    }
  }
  return merged;
}

/**
 * `[start, end)` 구간에 서식 patch를 덮어쓴 새 runs 배열을 반환한다(값이 `null`·`undefined`면 해당 run 속성 제거).
 * @param {number} textLen
 * @param {Array<Record<string, any>>} runs
 * @param {number} start
 * @param {number} end
 * @param {Record<string, any>} patch
 */
export function applyRunStyle(textLen, runs, start, end, patch) {
  const s = Math.max(0, Math.min(textLen, Math.min(start, end)));
  const e = Math.max(0, Math.min(textLen, Math.max(start, end)));
  if (e <= s || !patch || typeof patch !== 'object') {
    return normalizeRuns(textLen, runs);
  }
  const norm = normalizeRuns(textLen, runs);
  const points = new Set([0, textLen, s, e]);
  for (const r of norm) {
    points.add(r.start);
    points.add(r.end);
  }
  const sorted = [...points].sort((a, b) => a - b);
  /** @type {Array<Record<string, any>>} */
  const out = [];
  for (let i = 0; i < sorted.length - 1; i += 1) {
    const a = sorted[i];
    const b = sorted[i + 1];
    if (b <= a) continue;
    const base = norm.find((r) => r.start <= a && r.end >= b);
    /** @type {Record<string, any>} */
    let next = base ? pickRunProps(base) : {};
    if (a >= s && b <= e) {
      for (const [k, v] of Object.entries(patch)) {
        if (!STYLE_KEYS.includes(k)) continue;
        if (v === null || v === undefined || v === '') {
          delete next[k];
        } else if (k === 'fontSize') {
          next[k] = clampFontSize(v);
        } else {
          next[k] = v;
        }
      }
    }
    if (Object.keys(next).length > 0) {
      const prev = out.at(-1);
      if (prev && prev.end === a && sameStyle(prev, next)) {
        prev.end = b;
      } else {
        out.push({ start: a, end: b, ...next });
      }
    }
  }
  return out;
}

/**
 * 선택 구간 `[start, end)`에서 불리언 서식(bold/italic/underline/strike)을 Google Docs/Word 규칙대로 토글한다.
 * 구간 전체가 켜져 있으면 끄고, 일부/전체가 꺼져 있으면 모두 켠다.
 * @param {number} textLen
 * @param {Array<Record<string, any>>} runs
 * @param {number} start
 * @param {number} end
 * @param {'bold'|'italic'|'underline'|'strike'} flag
 * @param {Record<string, any>} [cardStyle]
 */
export function toggleRunFlag(textLen, runs, start, end, flag, cardStyle = DEFAULT_CARD_STYLE) {
  const inspected = inspectSelectionFormat(textLen, runs, start, end, cardStyle);
  const nextVal = inspected[flag] !== true;
  if (nextVal === Boolean(cardStyle[flag])) {
    return applyRunStyle(textLen, runs, start, end, { [flag]: null });
  }
  return applyRunStyle(textLen, runs, start, end, { [flag]: nextVal });
}

/**
 * 선택 구간(또는 카드 전체)의 현재 서식을 검사한다. 구간 내 값이 섞여 있으면 `'mixed'`를 반환한다.
 * @param {number} textLen
 * @param {Array<Record<string, any>>} runs
 * @param {number} start
 * @param {number} end
 * @param {Record<string, any>} [cardStyle]
 */
export function inspectSelectionFormat(textLen, runs, start, end, cardStyle = DEFAULT_CARD_STYLE) {
  const base = { ...DEFAULT_CARD_STYLE, ...(cardStyle ?? {}) };
  const s = Math.max(0, Math.min(textLen, Math.min(start ?? 0, end ?? 0)));
  const e = Math.max(0, Math.min(textLen, Math.max(start ?? 0, end ?? 0)));
  if (e <= s || textLen <= 0) {
    return { ...base };
  }
  const norm = normalizeRuns(textLen, runs);
  const bounds = new Set([s, e]);
  for (const r of norm) {
    if (r.start > s && r.start < e) bounds.add(r.start);
    if (r.end > s && r.end < e) bounds.add(r.end);
  }
  const pts = [...bounds].sort((a, b) => a - b);
  /** @type {Array<Record<string, any>>} */
  const samples = [];
  for (let i = 0; i < pts.length - 1; i += 1) {
    const a = pts[i];
    const r = norm.find((item) => item.start <= a && item.end >= pts[i + 1]);
    samples.push(r ? { ...base, ...pickRunProps(r) } : base);
  }
  if (samples.length === 0) return { ...base };
  /** @type {Record<string, any>} */
  const result = { ...base };
  for (const k of STYLE_KEYS) {
    const first = samples[0][k];
    const same = samples.every((item) => item[k] === first);
    result[k] = same ? first : 'mixed';
  }
  return result;
}

/**
 * 코너 드래그 비례 스케일 시 개별 `fontSize`가 지정된 run들도 동일 비율로 함께 스케일한다.
 * @param {Array<Record<string, any>>} runs
 * @param {number} ratio
 */
export function scaleRunsFontSize(runs, ratio) {
  if (!Array.isArray(runs) || !Number.isFinite(ratio) || ratio <= 0) return runs ?? [];
  return runs.map((r) => {
    if (r && typeof r.fontSize === 'number') {
      return { ...r, fontSize: clampFontSize(r.fontSize * ratio) };
    }
    return r ? { ...r } : r;
  });
}

/**
 * 선언적 Svelte 렌더링용 조각(`segments`)으로 평문을 분할한다.
 * `borrowedRange`가 있으면 `<input>` 포커스 대여 중에도 OS selection 대체 하이라이트(`borrowedSelected: true`)를 정확히 유지한다.
 * @param {string} text
 * @param {Array<Record<string, any>>} runs
 * @param {{start: number, end: number} | null} [borrowedRange]
 */
export function sliceSegments(text, runs, borrowedRange = null) {
  const str = String(text ?? '');
  const len = str.length;
  if (len === 0) return [];
  const norm = normalizeRuns(len, runs);
  const points = new Set([0, len]);
  for (const r of norm) {
    points.add(r.start);
    points.add(r.end);
  }
  let bStart = -1;
  let bEnd = -1;
  if (borrowedRange && Number.isFinite(borrowedRange.start) && Number.isFinite(borrowedRange.end)) {
    const s = Math.max(0, Math.min(len, Math.min(borrowedRange.start, borrowedRange.end)));
    const e = Math.max(0, Math.min(len, Math.max(borrowedRange.start, borrowedRange.end)));
    if (e > s) {
      bStart = s;
      bEnd = e;
      points.add(bStart);
      points.add(bEnd);
    }
  }
  const sorted = [...points].sort((a, b) => a - b);
  const segs = [];
  for (let i = 0; i < sorted.length - 1; i += 1) {
    const start = sorted[i];
    const end = sorted[i + 1];
    if (end <= start) continue;
    const run = norm.find((r) => r.start <= start && r.end >= end);
    segs.push({
      start,
      end,
      text: str.slice(start, end),
      style: run ? pickRunProps(run) : {},
      borrowedSelected: bStart >= 0 && start >= bStart && end <= bEnd,
    });
  }
  return segs;
}

/**
 * 두 문자열 사이의 단일 연속 편집 구간을 계산한다(UTF-16 서로게이트 페어 경계 보존).
 * @param {string} prevText
 * @param {string} nextText
 * @returns {{ start: number, oldEnd: number, newEnd: number } | null}
 */
export function diffSingleEdit(prevText, nextText) {
  const a = String(prevText ?? '');
  const b = String(nextText ?? '');
  if (a === b) return null;
  const minLen = Math.min(a.length, b.length);
  let prefix = 0;
  while (prefix < minLen && a.charCodeAt(prefix) === b.charCodeAt(prefix)) {
    prefix += 1;
  }
  if (prefix > 0) {
    const hi = a.charCodeAt(prefix - 1);
    if (hi >= 0xd800 && hi <= 0xdbff) {
      prefix -= 1;
    }
  }
  let suffix = 0;
  const maxSuffix = minLen - prefix;
  while (
    suffix < maxSuffix &&
    a.charCodeAt(a.length - 1 - suffix) === b.charCodeAt(b.length - 1 - suffix)
  ) {
    suffix += 1;
  }
  if (suffix > 0) {
    const lo = a.charCodeAt(a.length - suffix);
    if (lo >= 0xdc00 && lo <= 0xdfff) {
      suffix -= 1;
    }
  }
  return {
    start: prefix,
    oldEnd: a.length - suffix,
    newEnd: b.length - suffix,
  };
}

/**
 * 텍스트 편집(`prevText -> nextText`) 뒤 기존 부분 서식 `runs`의 문자 오프셋을 보정한다.
 * 앞/뒤 삽입·삭제·치환 시 겹치지 않는 서식은 그대로 보존하고, 내부 수정은 확장/축소, 완전 삭제된 서식은 제거한다.
 * @param {string} prevText
 * @param {string} nextText
 * @param {Array<Record<string, any>>} runs
 */
export function rebaseRunsForTextEdit(prevText, nextText, runs) {
  const a = String(prevText ?? '');
  const b = String(nextText ?? '');
  const norm = normalizeRuns(a.length, runs);
  if (norm.length === 0 || b.length === 0) return [];
  const diff = diffSingleEdit(a, b);
  if (!diff) return normalizeRuns(b.length, norm);

  const { start, oldEnd, newEnd } = diff;
  const delta = newEnd - oldEnd;
  /** @type {Array<Record<string, any>>} */
  const mapped = [];

  for (const r of norm) {
    const props = pickRunProps(r);
    let ns = r.start;
    let ne = r.end;

    if (oldEnd <= r.start) {
      // 편집 구간이 run 완전히 앞(시작 경계 순수 삽입 포함) → 평행 이동
      ns = r.start + delta;
      ne = r.end + delta;
    } else if (start >= r.end) {
      // 편집 구간이 run 완전히 뒤(끝 경계 순수 삽입 포함) → 그대로 유지
      ns = r.start;
      ne = r.end;
    } else if (start <= r.start && oldEnd >= r.end) {
      // 편집 구간이 run 전체를 덮음 → 서식 제거
      continue;
    } else if (start >= r.start && oldEnd <= r.end) {
      // 편집 구간이 run 내부 → 길이 확장/축소
      ns = r.start;
      ne = r.end + delta;
    } else if (start <= r.start && oldEnd < r.end) {
      // 앞부분 겹침 → 겹치지 않은 뒷부분만 이동
      ns = newEnd;
      ne = r.end + delta;
    } else {
      // 뒷부분 겹침 → 겹치지 않은 앞부분만 유지
      ns = r.start;
      ne = start;
    }

    if (ne > ns) {
      mapped.push({ start: ns, end: ne, ...props });
    }
  }
  return normalizeRuns(b.length, mapped);
}

/**
 * 50단계 서식 실행 취소/다시 실행 스택 생성기(순수 상태 변환).
 * @template T
 * @param {T} initial
 * @param {number} [maxSteps]
 */
export function createStyleHistory(initial, maxSteps = 50) {
  let past = [];
  let present = structuredClone(initial);
  let future = [];

  return {
    get current() {
      return present;
    },
    get canUndo() {
      return past.length > 0;
    },
    get canRedo() {
      return future.length > 0;
    },
    /** @param {T} next */
    push(next) {
      past.push(structuredClone(present));
      if (past.length > maxSteps) past.shift();
      present = structuredClone(next);
      future = [];
      return present;
    },
    undo() {
      if (past.length === 0) return null;
      future.push(structuredClone(present));
      present = past.pop();
      return structuredClone(present);
    },
    redo() {
      if (future.length === 0) return null;
      past.push(structuredClone(present));
      present = future.pop();
      return structuredClone(present);
    },
    reset(value) {
      past = [];
      present = structuredClone(value);
      future = [];
    },
    /** @param {Partial<T>} patch */
    patchCurrent(patch) {
      if (present && typeof present === 'object' && patch && typeof patch === 'object') {
        present = { ...present, ...structuredClone(patch) };
      }
      return present;
    },
  };
}

/**
 * DOM `Selection`과 본문 컨테이너 `rootEl`로부터 문자 오프셋 `[start, end)`을 계산한다.
 * @param {HTMLElement | null} rootEl
 * @param {Selection | null} [sel]
 * @returns {{start: number, end: number, collapsed: boolean, text: string} | null}
 */
export function resolveDomSelectionOffsets(rootEl, sel = typeof window !== 'undefined' ? window.getSelection() : null) {
  if (!rootEl || !sel || sel.rangeCount === 0) return null;
  const range = sel.getRangeAt(0);
  if (!rootEl.contains(range.startContainer) || !rootEl.contains(range.endContainer)) {
    return null;
  }
  const offsetOfPoint = (node, offset) => {
    const r = document.createRange();
    r.selectNodeContents(rootEl);
    r.setEnd(node, offset);
    return r.toString().length;
  };
  const a = offsetOfPoint(range.startContainer, range.startOffset);
  const b = offsetOfPoint(range.endContainer, range.endOffset);
  const start = Math.min(a, b);
  const end = Math.max(a, b);
  return {
    start,
    end,
    collapsed: end <= start,
    text: range.toString(),
  };
}
