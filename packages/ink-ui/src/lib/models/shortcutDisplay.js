// S02 단축키 목록·겹침 배너 표시 규칙 (순수 JS)
import { keycaps } from '@screen-ink/client';
import defaults from '../../../../../docs/shortcuts/defaults-v1.json' with { type: 'json' };
import { normalizeOs, translate } from '../i18n/core.js';

const F_KEY_RE = /^F([1-9]|1[0-9]|2[0-4])$/i;
const TRAILING_PUNCT_RE = /[\s'"’”)\]]+$/;

/** @type {Record<string, { win?: string | null, mac?: string | null }>} */
const DEFAULT_SLOTS = /** @type {any} */ (defaults).slots;

/**
 * 확정본 v1 기본 단축키 조합(설정을 아직 받기 전 대체값).
 * @param {string} id
 * @param {'windows' | 'macos' | string} [platform='windows']
 * @returns {string}
 */
export function defaultSlotCombo(id, platform = 'windows') {
  const slot = DEFAULT_SLOTS[id];
  if (!slot) return '';
  return (normalizeOs(platform) === 'mac' ? slot.mac : slot.win) ?? '';
}

/**
 * 수식키 한 개를 OS 관습 표기로 바꾼다(macOS 기호 / Windows 이름).
 * @param {'primary' | 'alt' | 'shift' | 'ctrl' | string} kind
 * @param {'windows' | 'macos' | string} [platform='windows']
 * @returns {string}
 */
export function modifierKeyLabel(kind, platform = 'windows') {
  const isMac = normalizeOs(platform) === 'mac';
  const target = isMac ? 'macos' : 'windows';
  const k = String(kind ?? '').toLowerCase();
  if (k === 'primary') return keycaps(isMac ? 'Cmd' : 'Ctrl', target)[0] ?? '';
  if (k === 'primaryshift') {
    const shift = modifierKeyLabel('shift', target);
    const primary = modifierKeyLabel('primary', target);
    return isMac ? `${shift}${primary}` : `${primary} ${shift}`;
  }
  if (k === 'alt') return keycaps(isMac ? 'Option' : 'Alt', target)[0] ?? '';
  if (k === 'shift') return keycaps('Shift', target)[0] ?? '';
  if (k === 'ctrl') return keycaps('Ctrl', target)[0] ?? '';
  return String(kind ?? '');
}

/**
 * 주 수식키(맥 Cmd / Windows Ctrl) + 단일 키 조합 문자열을 만든다(예: 설정 열기 `,`).
 * @param {string} key
 * @param {'windows' | 'macos' | string} [platform='windows']
 * @returns {string}
 */
export function primaryShortcut(key, platform = 'windows') {
  if (!key) return '';
  const mod = normalizeOs(platform) === 'mac' ? 'Cmd' : 'Ctrl';
  return `${mod}+${key}`;
}

/**
 * 주격 조사('이'/'가')를 고른다.
 * 한글 음절로 끝나면 받침 유무로 '이'/'가'를 판정하고,
 * 영문·숫자 등 비한글 끝은 기존 표기("Snipaste가")처럼 '가'를 쓴다.
 * @param {string} word
 * @returns {'이' | '가'}
 */
export function subjectParticle(word) {
  const cleaned = String(word ?? '').replace(TRAILING_PUNCT_RE, '');
  if (!cleaned) return '가';
  const code = cleaned.charCodeAt(cleaned.length - 1);
  if (code >= 0xac00 && code <= 0xd7a3) {
    return (code - 0xac00) % 28 !== 0 ? '이' : '가';
  }
  return '가';
}

/**
 * 키 조합을 문장 안 읽기 표기로 바꾼다.
 * Windows: "Alt Shift D", macOS: "⌥⇧D" (10-design-system.md §8).
 * @param {string} combo
 * @param {'windows' | 'macos'} [platform='windows']
 * @returns {string}
 */
export function formatComboReadable(combo, platform = 'windows') {
  const caps = keycaps(combo, platform);
  if (caps.length === 0) return '';
  return platform === 'macos' ? caps.join('') : caps.join(' ');
}

/**
 * 기본 단축키 2판 질문 배너의 바뀌는 키 목록("그리기 Alt+1 → Ctrl+1 · …").
 * Windows는 저장 표기(`Ctrl+1`), macOS는 기호 표기(`⌃1`)를 쓴다.
 * @param {{ changes?: { id: string, currentCombo: string, recommendedCombo: string }[] } | null | undefined} notice
 * @param {'windows' | 'macos' | string} [platform='windows']
 * @param {string} [lang='ko']
 * @returns {string}
 */
export function formatDefaultsNoticeList(notice, platform = 'windows', lang = 'ko') {
  const isMac = normalizeOs(platform) === 'mac';
  const show = (combo) => (isMac ? formatComboReadable(combo, 'macos') : String(combo ?? ''));
  return (notice?.changes ?? [])
    .filter((c) => c && c.id && c.recommendedCombo)
    .map((c) => `${translate(lang, `shortcuts.slot.${c.id}`)} ${show(c.currentCombo)} → ${show(c.recommendedCombo)}`)
    .join(' · ');
}

/**
 * 겹침 배너(S02)의 강조 앱 이름(lead)과 본문(message)을 만든다.
 * @param {{ count: number, app?: string, combos?: string[] } | null | undefined} conflicts
 * @param {'windows' | 'macos'} [platform='windows']
 * @param {string} [lang='ko']
 * @returns {{ lead: string, message: string } | null}
 */
export function formatConflictBanner(conflicts, platform = 'windows', lang = 'ko') {
  if (!conflicts || conflicts.count <= 0) return null;

  const count = conflicts.count;
  const app = conflicts.app || '';
  if (!app) {
    return {
      lead: '',
      message: translate(lang, 'meta.conflict.generic', { n: count }),
    };
  }

  const combos = (conflicts.combos ?? []).filter(Boolean);
  const mainKeys = combos.map((c) => c.split('+').at(-1) || '').filter(Boolean);
  // F키 묶음 요약('F1·F3 등 4개')은 F키를 단독으로 잡는 앱용이다. 수식키 조합만 겹치면(Ctrl+F1 하나 등)
  // 마지막 키만 보이면 'F1 사용 중'처럼 틀리게 읽히므로 조합 그대로 보인다.
  const allFKeys =
    mainKeys.length > 0 && mainKeys.every((k) => F_KEY_RE.test(k)) && combos.some((c) => F_KEY_RE.test(c));

  if (allFKeys) {
    const uniqF = [...new Set(mainKeys)];
    const shown = (uniqF.length <= 3 ? uniqF : uniqF.slice(0, 2)).join('·');
    const message =
      count > 1
        ? translate(lang, 'meta.conflict.appMulti', { keys: shown, n: count })
        : translate(lang, 'meta.conflict.appSingle', { key: shown });
    return { lead: app, message };
  }

  if (combos.length > 0) {
    const uniqCombos = [...new Set(combos)];
    const readable = uniqCombos.map((c) => formatComboReadable(c, platform)).filter(Boolean);
    const shown = readable.slice(0, 2).join(' · ');
    const total = Math.max(count, readable.length);
    const shownCount = Math.min(2, readable.length);
    const extra = total - shownCount;
    const message =
      extra > 0
        ? translate(lang, 'meta.conflict.appOverflow', { keys: shown, extra })
        : translate(lang, 'meta.conflict.appSingle', { key: shown });
    return { lead: app, message };
  }

  return {
    lead: app,
    message: translate(lang, 'meta.conflict.appCountOnly', { n: count }),
  };
}

/**
 * S02 단축키 한 줄의 점·보조 문구·오류·주의 표시 상태를 계산한다.
 * @param {{ status?: string, reason?: string, owner?: string }} row
 * @param {{
 *   isRecording?: boolean,
 *   feedback?: { error?: string, suggestions?: string[] } | null,
 *   bannerApp?: string,
 *   lang?: string,
 * }} [ctx]
 */
export function getShortcutRowDisplay(row, ctx = {}) {
  const isRecording = Boolean(ctx.isRecording);
  const feedback = ctx.feedback ?? null;
  const bannerApp = ctx.bannerApp ?? '';
  const lang = ctx.lang ?? 'ko';
  const hasError = Boolean(feedback?.error);

  const dotStatus = !isRecording && row?.status === 'conflict' ? 'attn' : '';
  const sub = isRecording ? translate(lang, 'shortcuts.recording.hint') : '';
  const hoverSub = !isRecording && !hasError && row?.status === 'warn' ? row?.reason || '' : '';
  const note = isRecording && !hasError && row?.status === 'warn' ? row?.reason || '' : '';

  const coveredByBanner = Boolean(bannerApp && row?.owner && row.owner === bannerApp);
  const warning =
    !isRecording && !hasError && row?.status === 'conflict' && !coveredByBanner
      ? row?.reason || ''
      : '';

  return {
    dotStatus,
    sub,
    hoverSub,
    note,
    error: feedback?.error || '',
    warning,
    suggestions: feedback?.suggestions || [],
  };
}
