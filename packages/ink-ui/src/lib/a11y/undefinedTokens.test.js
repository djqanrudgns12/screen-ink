// 미정의 CSS 디자인 토큰 정적 검사:
// packages/ink-ui/src/lib/**/*.{svelte,css,js} 에서 정의되지 않은 var(--...) 참조를 차단한다.
//
// 제외 범위(정의 수집 및 사용 검사 모두 제외):
// - preview/ 하위 디렉터리
// - *.test.js 파일
//
// 한계: 전역 정의 집합 기반 검사라 문맥 한정([data-pin-theme], forced-colors, 지역 style:--*) 간 교차 오사용은 구별하지 않는다.
import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync, readdirSync, statSync } from 'node:fs';
import { dirname, join, relative, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { stripCommentsAndSvgRefs } from './hardcodedColors.test.js';

const THIS_DIR = dirname(fileURLToPath(import.meta.url));
const UI_LIB_DIR = resolve(THIS_DIR, '..');

/**
 * 검사·정의 수집에서 제외할 경로인지 판정한다.
 * @param {string} relPath UI_LIB_DIR 기준 POSIX 상대 경로
 */
export function isExcludedTokenFile(relPath) {
  if (relPath === 'preview' || relPath.startsWith('preview/') || relPath.includes('/preview/')) {
    return true;
  }
  if (relPath.endsWith('.test.js')) return true;
  return false;
}

/**
 * 주석(HTML/CSS/JS)과 SVG 참조를 제거하되 줄 번호를 보존한다.
 * @param {string} src
 * @param {string} filePath
 */
function stripCommentsForTokens(src, filePath) {
  let cleaned = stripCommentsAndSvgRefs(src);
  if (filePath.endsWith('.js')) {
    cleaned = cleaned.replace(
      /(^|[^:\\])\/\/[^\n]*/g,
      (m, prefix) => prefix + ' '.repeat(m.length - prefix.length),
    );
  }
  return cleaned;
}

/**
 * 소스 문자열에서 CSS 커스텀 프로퍼티 정의 이름을 수집한다.
 * @param {string} src
 * @param {string} filePath
 * @returns {Set<string>}
 */
export function collectDefinedTokens(src, filePath = 'sample.css') {
  const cleaned = stripCommentsForTokens(src, filePath);
  /** @type {Set<string>} */
  const defs = new Set();

  // CSS 선언: `--token: value` (URL/문자열 오탐을 줄이기 위해 문두/공백/세미콜론/중괄호/쉼표 뒤만 매칭)
  const cssDeclRe = /(?:^|[\s;{,])(--[a-zA-Z0-9_-]+)\s*:/gm;
  for (const m of cleaned.matchAll(cssDeclRe)) {
    defs.add(m[1]);
  }

  // Svelte `style:--token={...}` 또는 `style:--token="..."`
  const svelteStyleRe = /\bstyle:(--[a-zA-Z0-9_-]+)\s*=/g;
  for (const m of cleaned.matchAll(svelteStyleRe)) {
    defs.add(m[1]);
  }

  // JS `style.setProperty('--token', ...)`
  const jsSetPropRe = /\.setProperty\(\s*['"](--[a-zA-Z0-9_-]+)['"]/g;
  for (const m of cleaned.matchAll(jsSetPropRe)) {
    defs.add(m[1]);
  }

  // CSS `@property --token` (JSDoc `@property {type}` 제외)
  const atPropRe = /@property\s+(--[a-zA-Z0-9_-]+)(?![a-zA-Z0-9_-])/g;
  for (const m of cleaned.matchAll(atPropRe)) {
    defs.add(m[1]);
  }

  return defs;
}

/**
 * 단일 소스에서 fallback 없는 미정의 `var(--...)` 참조를 찾는다.
 * 동적 보간(`var(--ink-pen-{code})`, `var(--ink-pen-${x})`)은 건너뛴다.
 * @param {string} src
 * @param {Set<string>} definedTokens
 * @param {string} filePath
 * @returns {Array<{ line: number, token: string, snippet: string }>}
 */
export function findUndefinedTokenRefs(src, definedTokens, filePath = 'sample.svelte') {
  const cleaned = stripCommentsForTokens(src, filePath);
  const lines = cleaned.split('\n');
  /** @type {Array<{ line: number, token: string, snippet: string }>} */
  const hits = [];
  const varStartRe = /\bvar\(\s*(--[a-zA-Z0-9_-]+)/g;

  for (let idx = 0; idx < lines.length; idx += 1) {
    const lineText = lines[idx];
    varStartRe.lastIndex = 0;
    let match;
    while ((match = varStartRe.exec(lineText)) !== null) {
      const token = match[1];
      const afterIdx = match.index + match[0].length;
      const nextChar = lineText[afterIdx] ?? '';
      // 동적 템플릿 보간 제외: `--prefix-{code}` 또는 `--prefix-${expr}`
      if (nextChar === '{' || nextChar === '$') continue;

      const rest = lineText.slice(afterIdx).trimStart();
      // fallback이 있으면 제외
      if (rest.startsWith(',')) continue;
      // 유효한 var(--name) 닫힘이 아니더라도 기본 구문이 아니면 스킵, 닫히면 검사
      if (!rest.startsWith(')')) continue;

      if (!definedTokens.has(token)) {
        hits.push({
          line: idx + 1,
          token,
          snippet: lineText.trim().slice(0, 90),
        });
      }
    }
  }
  return hits;
}

/**
 * @param {string} dir
 * @param {string[]} [acc]
 */
function collectLibSourceFiles(dir, acc = []) {
  for (const name of readdirSync(dir)) {
    const full = join(dir, name);
    const st = statSync(full);
    if (st.isDirectory()) {
      collectLibSourceFiles(full, acc);
    } else if (name.endsWith('.svelte') || name.endsWith('.css') || name.endsWith('.js')) {
      const rel = relative(UI_LIB_DIR, full).replace(/\\/g, '/');
      if (!isExcludedTokenFile(rel)) {
        acc.push(full);
      }
    }
  }
  return acc.sort();
}

test('자기 시험 1: 정상 토큰·주석·fallback·동적 보간({code}, ${x})은 통과한다', () => {
  const defs = collectDefinedTokens(':root { --ink-ok: #1f8456; --ink-surface: #fff; }', 'tokens.css');
  const sample = `
    <script>
      const colorVar = \`var(--ink-pen-\${code})\`;
    </script>
    <!-- var(--ink-only-in-html-comment) -->
    <div style="color: var(--ink-ok); border-color: var(--ink-pen-{code});"></div>
    <style>
      /* color: var(--ink-only-in-css-comment); */
      .ok {
        color: var(--ink-ok);
        background: var(--ink-missing-with-fallback, var(--ink-surface));
      }
    </style>
  `;
  assert.deepEqual(findUndefinedTokenRefs(sample, defs, 'Sample.svelte'), []);
});

test('자기 시험 2: preview/ 정의는 격리되어 실제 코드에서 참조 시 적발된다', () => {
  assert.equal(isExcludedTokenFile('preview/PreviewStage.svelte'), true);
  assert.equal(isExcludedTokenFile('components/preview/Mock.svelte'), true);
  assert.equal(isExcludedTokenFile('models/vault.test.js'), true);

  const defs = collectDefinedTokens(':root { --ink-real: #111; }', 'tokens.css');
  const hits = findUndefinedTokenRefs('.x { color: var(--ink-preview-only); }', defs, 'Real.svelte');
  assert.equal(hits.length, 1);
  assert.equal(hits[0].token, '--ink-preview-only');
});

test('자기 시험 3: .js 파일 문자열 내 미정의 var(--...) 참조도 적발한다', () => {
  const defs = collectDefinedTokens(':root { --ink-text: #111; }', 'tokens.css');
  const jsSrc = `
    // var(--ink-commented-out)
    export const BAD = 'var(--ink-undefined-in-js)';
    export const GOOD = 'var(--ink-text)';
  `;
  const hits = findUndefinedTokenRefs(jsSrc, defs, 'models/format.js');
  assert.equal(hits.length, 1);
  assert.equal(hits[0].token, '--ink-undefined-in-js');
});

test('자기 시험 4: JSDoc @property 태그는 CSS @property 정의로 오인하지 않는다', () => {
  const jsSrc = `
    /**
     * @typedef {Object} Theme
     * @property {string} --ink-fake-jsdoc
     * @property {string} color
     */
    export const css = '@property --ink-real-registered { syntax: "*"; }';
  `;
  const defs = collectDefinedTokens(jsSrc, 'models/theme.js');
  assert.equal(defs.has('--ink-fake-jsdoc'), false);
  assert.equal(defs.has('--ink-real-registered'), true);
});

test('packages/ink-ui/src/lib/**/*.{svelte,css,js} 에 미정의 var(--...) 참조가 0건이다', () => {
  const files = collectLibSourceFiles(UI_LIB_DIR);
  assert.ok(files.length > 0, '검사 대상 파일이 없습니다');

  /** @type {Set<string>} */
  const definedTokens = new Set();
  const sources = files.map((full) => {
    const rel = relative(UI_LIB_DIR, full).replace(/\\/g, '/');
    const src = readFileSync(full, 'utf8');
    for (const tok of collectDefinedTokens(src, rel)) {
      definedTokens.add(tok);
    }
    return { rel, src };
  });

  /** @type {string[]} */
  const violations = [];
  for (const { rel, src } of sources) {
    for (const h of findUndefinedTokenRefs(src, definedTokens, rel)) {
      violations.push(`${rel}:${h.line} [${h.token}] ${h.snippet}`);
    }
  }

  assert.deepEqual(violations, [], `미정의 디자인 토큰 참조 발견 (${violations.length}건)`);
});
