// 파일 이름 템플릿 검사·프리셋 변환·미리보기 (S03/S07 파일·저장)
import { translate } from '../i18n/core.js';

const FORBIDDEN_RE = /[\\/:*?"<>|]/;
const FORBIDDEN_PREFIX_RE = /[\\/:*?"<>|{}]/;
const VALID_TOKENS = new Set(['yyyy', 'MM', 'dd', 'HH', 'mm', 'ss', 'n', '앱']);

export const DEFAULT_FILENAME_PREFIX = 'Shookshok';
export const DEFAULT_FILENAME_TEMPLATE = 'Shookshok_{yyyy}-{MM}-{dd}_{n}';

/** @type {Record<'date-seq'|'seq'|'date-time', string>} */
export const FILENAME_PRESETS = {
  'date-seq': '{yyyy}-{MM}-{dd}_{n}',
  seq: '{n}',
  'date-time': '{yyyy}-{MM}-{dd}_{HH}-{mm}-{ss}',
};

/**
 * 접두사(앞말) 금지 글자 검사. 비어 있는 값은 허용한다(접두사 없이 날짜/번호만 사용 가능).
 * @param {string} prefix
 * @param {string} [lang='ko']
 * @returns {string | null}
 */
export function validateFilenamePrefix(prefix, lang = 'ko') {
  if (!prefix) return null;
  if (FORBIDDEN_PREFIX_RE.test(prefix)) return translate(lang, 'page.storage.namePrefixErrForbidden');
  return null;
}

/**
 * 템플릿 문자열을 프리셋 + 앞말로 해석한다.
 * @param {string} template
 * @returns {{ preset: 'date-seq'|'seq'|'date-time'|'custom', prefix: string }}
 */
export function parseFilenameTemplate(template) {
  const trimmed = String(template ?? '').trim();
  for (const [preset, suffix] of Object.entries(FILENAME_PRESETS)) {
    if (trimmed === suffix) {
      return { preset: /** @type {'date-seq'|'seq'|'date-time'} */ (preset), prefix: '' };
    }
    const marker = `_${suffix}`;
    if (trimmed.endsWith(marker)) {
      const prefix = trimmed.slice(0, -marker.length);
      if (!prefix.includes('{') && !prefix.includes('}')) {
        return { preset: /** @type {'date-seq'|'seq'|'date-time'} */ (preset), prefix };
      }
    }
  }
  return { preset: 'custom', prefix: '' };
}

/**
 * 프리셋과 앞말로 저장 템플릿 문자열을 만든다.
 * @param {'date-seq'|'seq'|'date-time'} preset
 * @param {string} prefix
 * @returns {string}
 */
export function buildFilenameTemplate(preset, prefix) {
  const suffix = FILENAME_PRESETS[preset] ?? FILENAME_PRESETS['date-seq'];
  const clean = String(prefix ?? '').trim();
  return clean ? `${clean}_${suffix}` : suffix;
}

/**
 * 파일 이름 금지 글자 및 토큰 문법 검사.
 * @param {string} template
 * @param {string} [lang='ko']
 * @returns {string | null} 오류 문구 또는 null
 */
export function validateFilenameTemplate(template, lang = 'ko') {
  if (!template || !template.trim()) return translate(lang, 'page.capture.templateErrEmpty');
  const trimmed = template.trim();
  if (FORBIDDEN_RE.test(trimmed)) return translate(lang, 'page.capture.templateErrForbidden');
  for (let i = 0; i < trimmed.length; i += 1) {
    if (trimmed[i] !== '{') continue;
    const end = trimmed.indexOf('}', i + 1);
    if (end === -1) return translate(lang, 'page.capture.templateErrUnclosed');
    const tok = trimmed.slice(i + 1, end);
    if (!VALID_TOKENS.has(tok) && tok.toLowerCase() !== 'app') {
      return translate(lang, 'page.capture.templateErrUnknown', { token: `{${tok}}` });
    }
    i = end;
  }
  return null;
}

/**
 * 템플릿 토큰({yyyy}, {MM}, {dd}, {HH}, {mm}, {ss}, {n}, {앱})을 미리보기 파일 이름으로 바꾼다.
 * @param {string} template
 * @param {Date} [now]
 * @param {number} [seq=1]
 * @param {'png'|'jpg'|'webp'|string} [ext='png']
 * @returns {string}
 */
export function renderFilenamePreview(template, now = new Date(2026, 11, 1, 10, 31, 0), seq = 1, ext = 'png') {
  const pad2 = (n) => String(n).padStart(2, '0');
  const seqStr = String(Math.max(1, Number(seq) || 1));
  const rawExt = String(ext || 'png').toLowerCase();
  const safeExt = rawExt === 'jpg' || rawExt === 'jpeg' ? 'jpg' : rawExt === 'webp' ? 'webp' : 'png';
  const name = (template || 'Shookshok')
    .replaceAll('{yyyy}', String(now.getFullYear()))
    .replaceAll('{MM}', pad2(now.getMonth() + 1))
    .replaceAll('{dd}', pad2(now.getDate()))
    .replaceAll('{HH}', pad2(now.getHours()))
    .replaceAll('{mm}', pad2(now.getMinutes()))
    .replaceAll('{ss}', pad2(now.getSeconds()))
    .replaceAll('{n}', seqStr)
    .replaceAll('{앱}', 'chrome')
    .replace(/\{app\}/gi, 'chrome');
  return `${name}.${safeExt}`;
}

/**
 * 긴 저장 경로 앞부분을 줄여 표시한다.
 * @param {string} path
 * @param {number} [maxLen=28]
 * @returns {string}
 */
export function shortenPath(path, maxLen = 28) {
  if (!path || path.length <= maxLen) return path || '';
  const tail = path.slice(-(maxLen - 1));
  const sepIdx = tail.search(/[\\/]/);
  return sepIdx > 0 ? `…${tail.slice(sepIdx)}` : `…${tail}`;
}
