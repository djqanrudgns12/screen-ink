/**
 * 설명 문구 내 인라인 키캡 토큰 파서.
 *
 * `[[키]]` 또는 `` `키` `` 구문을 일반 텍스트와 `<kbd>` 키캡 세그먼트로 분리한다.
 * OS 전용 키 명칭은 i18n 카탈로그·호출부에서 치환해 넘기며 이 모듈에는 두지 않는다.
 */

/**
 * @typedef {{ kind: 'text' | 'kbd', text: string }} InlineKbdPart
 */

const KBD_TOKEN_RE = /\[\[([^\]]+)\]\]|`([^`]+)`/g;

/**
 * 문자열에서 `[[...]]` / `` `...` `` 키캡 조각을 순서대로 추출한다.
 *
 * @param {string | null | undefined} text
 * @returns {InlineKbdPart[]}
 */
export function parseInlineKbd(text) {
  if (!text) return [];
  const source = String(text);
  const parts = [];
  let cursor = 0;

  KBD_TOKEN_RE.lastIndex = 0;
  let match;
  while ((match = KBD_TOKEN_RE.exec(source)) !== null) {
    if (match.index > cursor) {
      parts.push({ kind: 'text', text: source.slice(cursor, match.index) });
    }
    parts.push({ kind: 'kbd', text: match[1] ?? match[2] ?? '' });
    cursor = KBD_TOKEN_RE.lastIndex;
  }

  if (cursor < source.length) {
    parts.push({ kind: 'text', text: source.slice(cursor) });
  }
  return parts;
}
