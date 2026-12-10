/**
 * 슉쇽 릴리스 업데이트 내역 규격 v1 (Zero AI-Slop Standard) 파서 · 자동 린터.
 */

export const VALID_NOTE_CATEGORIES = Object.freeze(['feature', 'polish', 'speed', 'fix']);
const CATEGORY_SET = new Set(VALID_NOTE_CATEGORIES);

export const NOTE_LIMITS = Object.freeze({
  minItems: 1,
  maxItems: 5,
  modalItems: 3,
  koTitleMin: 2,
  koTitleMax: 12,
  koSummaryMin: 4,
  koSummaryMax: 32,
  enTitleMin: 2,
  enTitleMax: 32,
  enSummaryMin: 4,
  enSummaryMax: 56,
});

const BANNED_SLOP_RULES = Object.freeze([
  { label: '과장 형용사(혁신적)', re: /혁신적|압도적|완벽한|강력한|놀라운/i },
  { label: '추상 홍보문(향상/사용자 경험)', re: /더욱\s*향상된|최적의\s*사용자\s*경험|전반적인\s*성능|다양한\s*버그|매끄러운\s*워크플로우/i },
  { label: 'AI-Slop(영문)', re: /\b(?:revolutionary|blazing[- ]fast|game[- ]changing|seamless|elevated experience|various bug fixes|under-the-hood improvements)\b/i },
  { label: '느낌표', re: /!/ },
  { label: 'OS 전용 키 기호(폰트 폴백 방지)', re: /[⌥⌘⇧⌃⌫⏎⇥⎋]/ },
  { label: '이모지', re: /[\u{1F300}-\u{1FAFF}\u{2600}-\u{27BF}]/u },
]);

function cleanInline(raw) {
  return String(raw ?? '')
    .replace(/\*\*/g, '')
    .replace(/`/g, '')
    .replace(/\s+/g, ' ')
    .trim();
}

function normalizeCategory(raw) {
  const c = cleanInline(raw).toLowerCase();
  return CATEGORY_SET.has(c) ? c : null;
}

/**
 * 제목/설명 문자열 쌍을 "제목: 설명" 평문으로 결합한다(구버전 앱 호환용).
 * @param {string} title
 * @param {string} summary
 * @returns {string}
 */
export function formatLegacyNoteLine(title, summary) {
  const t = cleanInline(title);
  const s = cleanInline(summary);
  if (!t) return s;
  if (!s) return t;
  return `${t}: ${s}`;
}

/**
 * 레거시 한 줄 문구(`제목: 설명` 또는 평문)를 카테고리/제목/설명 튜플로 추정 분리한다.
 * @param {string} line
 * @param {number} idx
 * @returns {{ category: 'feature'|'polish'|'speed'|'fix', title: string, summary: string }}
 */
export function splitLegacyLineToItem(line, idx = 0) {
  const clean = cleanInline(line).replace(/^\[!\]\s*|^!\s*/, '');
  const colonIdx = clean.indexOf(':');
  const dashIdx = clean.indexOf(' — ');
  let title = '';
  let summary = '';
  if (dashIdx > 0 && dashIdx < 24) {
    title = clean.slice(0, dashIdx).trim();
    summary = clean.slice(dashIdx + 3).trim();
  } else if (colonIdx > 0 && colonIdx < 24) {
    title = clean.slice(0, colonIdx).trim();
    summary = clean.slice(colonIdx + 1).trim();
  } else {
    title = clean;
    summary = '';
  }

  let category = idx < 2 ? 'feature' : 'polish';
  if (/고쳤|해결|복구|멈춤|오류|수정|fix|crash|freeze|prevent/i.test(clean)) {
    category = 'fix';
  } else if (/빨라|속도|지연|단축|가속|fast|speed|quicker|latency/i.test(clean)) {
    category = 'speed';
  } else if (/다듬|바뀌|바꿨|개선|글자|크기|ui|design|edit|resize|polish/i.test(clean)) {
    category = 'polish';
  }

  return { category, title, summary };
}

/**
 * `docs/release/notes-<ver>.md`에서 한/영 요약(구버전 배열 + 구조화 `note_items`)을 추출한다.
 * @param {string} markdown
 */
export function extractStructuredNotesFromMarkdown(markdown) {
  const md = String(markdown ?? '');

  /** @type {Array<{ category: string, title: string, summary: string }>} */
  const noteItems = [];
  /** @type {string[]} */
  const legacyKoRaw = [];

  // 1) 신규 4열 표: | **노트 N** | `category` | `제목` | `설명` | ...
  const v2Rows = [
    ...md.matchAll(
      /^\|\s*\*\*노트\s*\d+\*\*\s*\|\s*`?([a-zA-Z]+)`?\s*\|\s*`([^`]+)`\s*\|\s*`([^`]+)`\s*\|/gm,
    ),
  ];
  for (const m of v2Rows) {
    if (noteItems.length >= NOTE_LIMITS.maxItems) break;
    const category = normalizeCategory(m[1]) ?? 'polish';
    const title = cleanInline(m[2]);
    const summary = cleanInline(m[3]);
    if (title || summary) {
      noteItems.push({ category, title, summary });
      legacyKoRaw.push(formatLegacyNoteLine(title, summary));
    }
  }

  // 2) 구 3열 표 폴백: | **노트 N** | 상태 | `문구` |
  if (noteItems.length === 0) {
    const v1Rows = [...md.matchAll(/^\|\s*\*\*노트\s*\d+\*\*[^|]*\|\s*[^|]*\|\s*`([^`]+)`/gm)];
    for (const m of v1Rows) {
      if (legacyKoRaw.length >= NOTE_LIMITS.maxItems) break;
      const line = cleanInline(m[1]);
      if (line) {
        noteItems.push(splitLegacyLineToItem(line, legacyKoRaw.length));
        legacyKoRaw.push(line);
      }
    }
  }

  // 3) §2 바뀐 점 불릿 수 및 최후 폴백
  const koSectionMatch = /###\s*바뀐 점[^\n]*\n([\s\S]*?)(?:\n---|\n##\s|$)/.exec(md);
  const koBullets = koSectionMatch ? [...koSectionMatch[1].matchAll(/^-\s+\*\*([^*]+)\*\*/gm)] : [];
  if (legacyKoRaw.length === 0) {
    for (const m of koBullets) {
      if (legacyKoRaw.length >= NOTE_LIMITS.maxItems) break;
      const line = cleanInline(m[1]);
      if (line) {
        noteItems.push(splitLegacyLineToItem(line, legacyKoRaw.length));
        legacyKoRaw.push(line);
      }
    }
  }

  /** @type {Array<{ category: string, title: string, summary: string }>} */
  const noteItemsEn = [];
  /** @type {string[]} */
  const legacyEnRaw = [];

  // 영문 4열 표: | **Note N** | `category` | `Title` | `Summary` |
  const v2EnRows = [
    ...md.matchAll(
      /^\|\s*\*\*Note\s*\d+\*\*\s*\|\s*`?([a-zA-Z]+)`?\s*\|\s*`([^`]+)`\s*\|\s*`([^`]+)`\s*\|/gm,
    ),
  ];
  for (const m of v2EnRows) {
    if (noteItemsEn.length >= NOTE_LIMITS.maxItems) break;
    const category = normalizeCategory(m[1]) ?? 'polish';
    const title = cleanInline(m[2]);
    const summary = cleanInline(m[3]);
    if (title || summary) {
      noteItemsEn.push({ category, title, summary });
      legacyEnRaw.push(formatLegacyNoteLine(title, summary));
    }
  }

  const enSectionMatch = /###\s*What's Changed[^\n]*\n([\s\S]*?)(?:\n---|\n##\s|$)/.exec(md);
  if (legacyEnRaw.length === 0 && enSectionMatch) {
    for (const m of enSectionMatch[1].matchAll(/^-\s+\*\*([^*]+)\*\*[:\s]*([^\n]*)/gm)) {
      if (legacyEnRaw.length >= NOTE_LIMITS.maxItems) break;
      const title = cleanInline(m[1]).replace(/:$/, '').trim();
      const firstSentence = cleanInline(m[2]).split(/\.\s+/)[0].replace(/\.$/, '').trim();
      if (title) {
        const line = firstSentence && firstSentence.length <= NOTE_LIMITS.enSummaryMax
          ? formatLegacyNoteLine(title, firstSentence)
          : title;
        const cat = splitLegacyLineToItem(line, legacyEnRaw.length).category;
        noteItemsEn.push({
          category: noteItems[legacyEnRaw.length]?.category ?? cat,
          title: title.slice(0, NOTE_LIMITS.enTitleMax),
          summary: firstSentence.slice(0, NOTE_LIMITS.enSummaryMax),
        });
        legacyEnRaw.push(title);
      }
    }
  }

  const winNotes = legacyKoRaw.map((line, i) => (i < 2 ? `!${line}` : line));
  const macNotes = legacyKoRaw.map((line) => line.replace(/^\[!\]\s*|^!\s*/, ''));
  const notesEn = legacyEnRaw.map((line, i) => (i < 2 ? `!${line}` : line));
  const totalChanges = Math.max(noteItems.length, koBullets.length);

  return {
    winNotes,
    macNotes,
    notesEn,
    noteItems,
    noteItemsEn,
    totalChanges,
  };
}

/**
 * `docs/release/notes-<ver>.md` §1 표가 규격 v1 (Zero AI-Slop)을 지켰는지 검사한다.
 * @param {string} markdown
 * @returns {{ ok: boolean, errors: string[], items: Array<{ category: string, title: string, summary: string }>, totalChanges: number }}
 */
export function lintReleaseNotesMarkdown(markdown) {
  const md = String(markdown ?? '');
  const errors = [];

  const v2Matches = [
    ...md.matchAll(
      /^\|\s*\*\*노트\s*(\d+)\*\*\s*\|\s*`?([^|`\n]+)`?\s*\|\s*`([^`\n]+)`\s*\|\s*`([^`\n]+)`\s*\|/gm,
    ),
  ];

  if (v2Matches.length === 0) {
    errors.push('§1에 표준 4열 표(| **노트 N** | `category` | `제목` | `한 줄 설명` |) 항목이 없습니다.');
    return { ok: false, errors, items: [], totalChanges: 0 };
  }
  if (v2Matches.length > NOTE_LIMITS.maxItems) {
    errors.push(`알림 요약 항목이 최대 ${NOTE_LIMITS.maxItems}건을 초과했습니다(${v2Matches.length}건).`);
  }

  /** @type {Array<{ category: string, title: string, summary: string }>} */
  const items = [];
  for (const m of v2Matches) {
    const slot = m[1];
    const rawCat = cleanInline(m[2]).toLowerCase();
    const title = cleanInline(m[3]);
    const summary = cleanInline(m[4]);

    if (!CATEGORY_SET.has(rawCat)) {
      errors.push(`노트 ${slot}: 지원하지 않는 카테고리 '${rawCat}' (허용: ${VALID_NOTE_CATEGORIES.join(', ')})`);
    }
    if (title.length < NOTE_LIMITS.koTitleMin || title.length > NOTE_LIMITS.koTitleMax) {
      errors.push(`노트 ${slot}: 제목 길이 ${title.length}자 (허용 ${NOTE_LIMITS.koTitleMin}~${NOTE_LIMITS.koTitleMax}자) — "${title}"`);
    }
    if (summary.length < NOTE_LIMITS.koSummaryMin || summary.length > NOTE_LIMITS.koSummaryMax) {
      errors.push(`노트 ${slot}: 한 줄 설명 길이 ${summary.length}자 (허용 ${NOTE_LIMITS.koSummaryMin}~${NOTE_LIMITS.koSummaryMax}자) — "${summary}"`);
    }
    for (const rule of BANNED_SLOP_RULES) {
      if (rule.re.test(title) || rule.re.test(summary)) {
        errors.push(`노트 ${slot}: 금지 표현(${rule.label})이 포함되었습니다.`);
      }
    }
    if (summary.endsWith('.')) {
      errors.push(`노트 ${slot}: 한 줄 설명 끝 마침표(.)를 생략해야 합니다.`);
    }

    items.push({ category: CATEGORY_SET.has(rawCat) ? rawCat : 'polish', title, summary });
  }

  const v2EnMatches = [
    ...md.matchAll(
      /^\|\s*\*\*Note\s*(\d+)\*\*\s*\|\s*`?([^|`\n]+)`?\s*\|\s*`([^`\n]+)`\s*\|\s*`([^`\n]+)`\s*\|/gm,
    ),
  ];
  for (const m of v2EnMatches) {
    const slot = m[1];
    const rawCat = cleanInline(m[2]).toLowerCase();
    const title = cleanInline(m[3]);
    const summary = cleanInline(m[4]);
    if (!CATEGORY_SET.has(rawCat)) {
      errors.push(`Note ${slot}: invalid category '${rawCat}'`);
    }
    if (title.length < NOTE_LIMITS.enTitleMin || title.length > NOTE_LIMITS.enTitleMax) {
      errors.push(`Note ${slot}: title length ${title.length} > ${NOTE_LIMITS.enTitleMax}`);
    }
    if (summary.length < NOTE_LIMITS.enSummaryMin || summary.length > NOTE_LIMITS.enSummaryMax) {
      errors.push(`Note ${slot}: summary length ${summary.length} > ${NOTE_LIMITS.enSummaryMax}`);
    }
    for (const rule of BANNED_SLOP_RULES) {
      if (rule.re.test(title) || rule.re.test(summary)) {
        errors.push(`Note ${slot}: banned expression (${rule.label})`);
      }
    }
  }

  const parsed = extractStructuredNotesFromMarkdown(md);
  return {
    ok: errors.length === 0,
    errors,
    items,
    totalChanges: parsed.totalChanges,
  };
}
