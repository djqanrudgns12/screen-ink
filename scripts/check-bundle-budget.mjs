#!/usr/bin/env node
// 상주 섬(IslandHost)·설정 창(SettingsWindow) 진입 청크의 정적 ES import 그래프를 순회해
// 1) 무거운 판서 엔진(inkEngine)·판서/캡처 청크가 유입되지 않았는지(격리),
// 2) 번역 사전(i18n-*)을 뺀 코드 크기와 진입 청크 크기가 예산 안인지 검증한다.
// 번역 사전은 키가 늘 때마다 자연히 커지므로 예산에서 빼고 크기만 보고한다.
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
export const DEFAULT_DIST_DIR = path.resolve(ROOT, 'apps/screen-ink/dist');

/** 판서 엔진(InkEngine) 클래스의 축소 불가 공개 메서드·속성 식별자 */
export const INK_ENGINE_SIGNATURES = [
  'hydrateResumeState',
  'restoreKept',
  'boardUserPenColor',
  'syncActiveInkColor',
];

/** 상주 섬의 정적 import 체인에 절대 들어오면 안 되는 판서·캡처 전용 청크 접두사 */
export const FORBIDDEN_CHUNK_PREFIXES = [
  'inkEngine-',
  'DrawOverlay-',
  'DrawBoardPage-',
  'CaptureOverlay-',
  'captureToolbar-',
];

/** 번역 사전 청크(`i18n-ko-*.js`·`i18n-en-*.js`) — 코드 예산에서 뺀다. */
export const I18N_CHUNK_PATTERN = /^i18n-[a-z]+(?:-[a-z]+)?-[^/]+\.js$/i;

const KIB = 1024;

/**
 * 진입점별 정적 체인 예산. 기준(2026-12-15, 번역 제외): 섬 코드 190.3 KiB·진입 24.5 KiB,
 * 설정 창 코드 316.9 KiB·진입 79.5 KiB. 정상 성장 여유 약 15%를 두고, 넘으면 지연 로드를 먼저 검토한다.
 * @type {ReadonlyArray<{ name: string, pattern: RegExp, isolateEngine: boolean, maxCodeBytes: number, maxEntryBytes: number }>}
 */
export const ENTRY_BUDGETS = Object.freeze([
  { name: 'IslandHost', pattern: /^IslandHost-[^/]+\.js$/, isolateEngine: true, maxCodeBytes: 220 * KIB, maxEntryBytes: 32 * KIB },
  { name: 'SettingsWindow', pattern: /^SettingsWindow-[^/]+\.js$/, isolateEngine: true, maxCodeBytes: 360 * KIB, maxEntryBytes: 96 * KIB },
]);

/** 이 토큰 뒤의 `/`는 나눗셈이 아니라 정규식 리터럴의 시작이다. */
const REGEX_PREV_CHARS = new Set(['', '(', ',', '=', ':', '[', '!', '&', '|', '?', '{', '}', ';', '+', '-', '*', '%', '<', '>', '~', '^']);
const REGEX_PREV_WORDS = new Set(['return', 'typeof', 'instanceof', 'in', 'of', 'new', 'delete', 'void', 'throw', 'case', 'do', 'else', 'yield', 'await']);

/**
 * JS 코드의 주석을 같은 길이의 공백(줄바꿈 유지)으로 지우고, 문자열·템플릿·정규식 리터럴 범위를 함께 돌려준다.
 * 리터럴 안의 `//`·`/*`는 주석으로 보지 않는다(축소된 번들의 정규식·URL 문자열 보존).
 * @param {string} code
 * @returns {{ text: string, literals: Array<[number, number]> }}
 */
export function scanJsSource(code) {
  const out = code.split('');
  /** @type {Array<[number, number]>} */
  const literals = [];
  /** 템플릿 `${…}` 안에서 다시 템플릿으로 돌아갈 중괄호 깊이 */
  const templateDepth = [];
  let braceDepth = 0;
  let prevChar = '';
  let prevWord = '';
  let i = 0;

  const blank = (from, to) => {
    for (let k = from; k < to; k += 1) if (out[k] !== '\n') out[k] = ' ';
  };
  /** 여는 '`' 또는 템플릿을 다시 읽기 시작할 위치부터 닫는 '`'나 `${`까지 */
  const readTemplate = (start) => {
    let k = start;
    while (k < code.length) {
      if (code[k] === '\\') k += 2;
      else if (code[k] === '`') return { end: k + 1, interp: false };
      else if (code[k] === '$' && code[k + 1] === '{') return { end: k + 2, interp: true };
      else k += 1;
    }
    return { end: code.length, interp: false };
  };
  const afterTemplatePart = (start, { end, interp }) => {
    literals.push([start, end]);
    if (interp) {
      templateDepth.push(braceDepth);
      braceDepth += 1;
      prevChar = '{';
    } else {
      prevChar = '`';
    }
    prevWord = '';
    return end;
  };

  while (i < code.length) {
    const ch = code[i];
    const next = code[i + 1];
    if (ch === '/' && next === '/') {
      const end = code.indexOf('\n', i);
      const stop = end < 0 ? code.length : end;
      blank(i, stop);
      i = stop;
      continue;
    }
    if (ch === '/' && next === '*') {
      const end = code.indexOf('*/', i + 2);
      const stop = end < 0 ? code.length : end + 2;
      blank(i, stop);
      i = stop;
      continue;
    }
    if (ch === '"' || ch === "'") {
      let k = i + 1;
      while (k < code.length && code[k] !== ch && code[k] !== '\n') k += code[k] === '\\' ? 2 : 1;
      const end = Math.min(code.length, k + 1);
      literals.push([i, end]);
      prevChar = ch;
      prevWord = '';
      i = end;
      continue;
    }
    if (ch === '`') {
      i = afterTemplatePart(i, readTemplate(i + 1));
      continue;
    }
    if (ch === '}' && templateDepth.length && templateDepth[templateDepth.length - 1] === braceDepth - 1) {
      templateDepth.pop();
      braceDepth -= 1;
      i = afterTemplatePart(i, readTemplate(i + 1));
      continue;
    }
    if (ch === '/' && (REGEX_PREV_CHARS.has(prevChar) || REGEX_PREV_WORDS.has(prevWord))) {
      let k = i + 1;
      let inClass = false;
      while (k < code.length && code[k] !== '\n') {
        if (code[k] === '\\') k += 2;
        else {
          if (code[k] === '[') inClass = true;
          else if (code[k] === ']') inClass = false;
          else if (code[k] === '/' && !inClass) break;
          k += 1;
        }
      }
      k += 1;
      while (k < code.length && /[a-z]/i.test(code[k])) k += 1;
      literals.push([i, k]);
      prevChar = '/';
      prevWord = '';
      i = k;
      continue;
    }
    if (ch === '{') braceDepth += 1;
    else if (ch === '}') braceDepth -= 1;
    if (/[A-Za-z0-9_$]/.test(ch)) {
      let k = i;
      while (k < code.length && /[A-Za-z0-9_$]/.test(code[k])) k += 1;
      prevWord = code.slice(i, k);
      prevChar = 'a';
      i = k;
      continue;
    }
    if (!/\s/.test(ch)) {
      prevChar = ch;
      prevWord = '';
    }
    i += 1;
  }
  return { text: out.join(''), literals };
}

/**
 * JS 번들 텍스트에서 동적 `import(...)`는 제외하고 정적 `import ... from "..."` /
 * `import "..."` / `export ... from "..."` 상대 경로만 추출한다.
 * 주석 안의 가짜 import, 문자열·템플릿·정규식 리터럴 안의 import 글자는 무시하고,
 * `import /* … *\/ { a } from "./b.js"`처럼 주석이 끼어도 읽는다.
 * @param {string} code
 * @returns {string[]}
 */
export function extractStaticImports(code) {
  const { text, literals } = scanJsSource(code);
  const inLiteral = (idx) => literals.some(([a, b]) => idx >= a && idx < b);
  const specs = new Set();
  const re = /\b(?:import|export)\s*(?:[^"'`();]*?\bfrom\s*)?["'](\.[^"']+)["']/g;
  for (let m; (m = re.exec(text)); ) {
    // `import("./foo.js")` 동적 호출은 괄호가 바로 따르므로 `[^"'`();]`에 의해 제외된다.
    if (inLiteral(m.index)) continue;
    specs.add(m[1]);
  }
  return [...specs];
}

/**
 * 진입 청크 하나의 정적 import 체인을 넓이 우선으로 순회한다.
 * @param {string} distDir
 * @param {string} assetsDir
 * @param {string[]} entryNames
 * @param {{ isolateEngine: boolean, engineSignatures: string[], forbiddenChunkPrefixes: string[] }} rules
 */
function walkStaticChain(distDir, assetsDir, entryNames, rules) {
  const visited = new Set();
  const parentOf = new Map();
  const queue = [];
  for (const entry of entryNames) {
    const abs = path.join(assetsDir, entry);
    visited.add(abs);
    queue.push(abs);
  }

  const chunkViolations = [];
  const signatureViolations = [];
  let staticBytes = 0;
  let i18nBytes = 0;
  let entryBytes = 0;

  const buildChain = (targetAbs) => {
    const chain = [];
    let cur = targetAbs;
    while (cur) {
      chain.unshift(path.relative(distDir, cur).replace(/\\/g, '/'));
      cur = parentOf.get(cur);
    }
    return chain;
  };

  while (queue.length > 0) {
    const currentAbs = queue.shift();
    if (!fs.existsSync(currentAbs)) {
      throw new Error(`정적 import 대상 청크가 존재하지 않습니다: ${currentAbs}`);
    }
    const baseName = path.basename(currentAbs);
    const code = fs.readFileSync(currentAbs, 'utf8');
    const bytes = Buffer.byteLength(code, 'utf8');
    staticBytes += bytes;
    if (I18N_CHUNK_PATTERN.test(baseName)) i18nBytes += bytes;
    if (entryNames.includes(baseName)) entryBytes = Math.max(entryBytes, bytes);

    if (rules.isolateEngine) {
      for (const prefix of rules.forbiddenChunkPrefixes) {
        if (baseName.startsWith(prefix)) {
          chunkViolations.push({ chunk: baseName, prefix, chain: buildChain(currentAbs) });
        }
      }
      for (const sig of rules.engineSignatures) {
        if (code.includes(sig)) {
          signatureViolations.push({ chunk: baseName, signature: sig, chain: buildChain(currentAbs) });
        }
      }
    }

    for (const spec of extractStaticImports(code)) {
      if (!spec.endsWith('.js') && !spec.endsWith('.mjs')) continue;
      const nextAbs = path.resolve(path.dirname(currentAbs), spec);
      if (!visited.has(nextAbs)) {
        visited.add(nextAbs);
        parentOf.set(nextAbs, currentAbs);
        queue.push(nextAbs);
      }
    }
  }

  return {
    staticChunks: [...visited].map((abs) => path.relative(distDir, abs).replace(/\\/g, '/')),
    staticBytes,
    i18nBytes,
    codeBytes: staticBytes - i18nBytes,
    entryBytes,
    chunkViolations,
    signatureViolations,
  };
}

/**
 * 빌드된 dist 디렉터리에서 진입 청크(기본: 상주 섬·설정 창)의 정적 import 체인을 순회해
 * 판서 엔진 격리와 크기 예산을 검증한다. 맨 위 필드는 상주 섬(IslandHost) 결과다.
 * @param {string} [distDir]
 * @param {{
 *   engineSignatures?: string[],
 *   forbiddenChunkPrefixes?: string[],
 *   entries?: ReadonlyArray<{ name: string, pattern: RegExp, isolateEngine: boolean, maxCodeBytes: number, maxEntryBytes: number }>,
 * }} [opts]
 */
export function analyzeBundleBudget(distDir = DEFAULT_DIST_DIR, opts = {}) {
  const engineSignatures = opts.engineSignatures ?? INK_ENGINE_SIGNATURES;
  const forbiddenChunkPrefixes = opts.forbiddenChunkPrefixes ?? FORBIDDEN_CHUNK_PREFIXES;
  const entryBudgets = opts.entries ?? ENTRY_BUDGETS;

  const assetsDir = path.join(distDir, 'assets');
  if (!fs.existsSync(assetsDir) || !fs.statSync(assetsDir).isDirectory()) {
    throw new Error(`dist/assets 디렉터리를 찾을 수 없습니다: ${assetsDir}`);
  }

  const assetNames = fs.readdirSync(assetsDir).filter((name) => name.endsWith('.js')).sort();

  // 전체 번들 중 실제로 판서 엔진이 존재함을 교차 확인해 시그니처 무력화(오탐 0건 착시)를 방지한다.
  const engineHostChunks = [];
  for (const name of assetNames) {
    const content = fs.readFileSync(path.join(assetsDir, name), 'utf8');
    if (engineSignatures.some((sig) => content.includes(sig))) {
      engineHostChunks.push(name);
    }
  }

  const entries = entryBudgets.map((budget) => {
    const entryNames = assetNames.filter((name) => budget.pattern.test(name));
    if (entryNames.length === 0) {
      throw new Error(`${budget.name}-*.js 엔트리 청크를 찾을 수 없습니다: ${assetsDir}`);
    }
    const walked = walkStaticChain(distDir, assetsDir, entryNames, {
      isolateEngine: budget.isolateEngine,
      engineSignatures,
      forbiddenChunkPrefixes,
    });
    const budgetViolations = [];
    if (walked.codeBytes > budget.maxCodeBytes) {
      budgetViolations.push({ entry: budget.name, kind: 'code', bytes: walked.codeBytes, limit: budget.maxCodeBytes });
    }
    if (walked.entryBytes > budget.maxEntryBytes) {
      budgetViolations.push({ entry: budget.name, kind: 'entry', bytes: walked.entryBytes, limit: budget.maxEntryBytes });
    }
    return { name: budget.name, entryNames, maxCodeBytes: budget.maxCodeBytes, maxEntryBytes: budget.maxEntryBytes, ...walked, budgetViolations };
  });

  const island = entries.find((e) => e.name === 'IslandHost') ?? entries[0];
  const chunkViolations = entries.flatMap((e) => e.chunkViolations);
  const signatureViolations = entries.flatMap((e) => e.signatureViolations);
  const budgetViolations = entries.flatMap((e) => e.budgetViolations);
  const ok =
    chunkViolations.length === 0 &&
    signatureViolations.length === 0 &&
    budgetViolations.length === 0 &&
    engineHostChunks.length > 0;

  return {
    distDir,
    ok,
    islandEntries: island.entryNames,
    engineHostChunks,
    staticChunks: island.staticChunks,
    staticBytes: island.staticBytes,
    chunkViolations,
    signatureViolations,
    budgetViolations,
    entries,
  };
}

/**
 * @param {ReturnType<typeof analyzeBundleBudget>} result
 */
export function formatBundleBudgetReport(result) {
  const kib = (/** @type {number} */ b) => `${(b / KIB).toFixed(1)} KiB`;
  const lines = [];
  lines.push(`[check-bundle-budget] 대상: ${result.distDir}`);
  for (const e of result.entries) {
    lines.push(
      `[check-bundle-budget] ${e.name} 정적 import 체인: ${e.staticChunks.length}개 청크 ${kib(e.staticBytes)}` +
        ` = 코드 ${kib(e.codeBytes)}/예산 ${kib(e.maxCodeBytes)} + 번역 ${kib(e.i18nBytes)}` +
        ` · 진입 청크 ${kib(e.entryBytes)}/예산 ${kib(e.maxEntryBytes)}`,
    );
    for (const chunk of e.staticChunks) {
      lines.push(`  - ${chunk}`);
    }
  }
  lines.push(
    `[check-bundle-budget] 판서 엔진 보유 청크(격리 확인): ${
      result.engineHostChunks.length > 0 ? result.engineHostChunks.join(', ') : '없음(시그니처 점검 필요!)'
    }`,
  );
  for (const v of result.chunkViolations) {
    lines.push(`[check-bundle-budget][위반] 금지 청크 유입(${v.prefix}): ${v.chain.join(' -> ')}`);
  }
  for (const v of result.signatureViolations) {
    lines.push(`[check-bundle-budget][위반] 판서 엔진 식별자 유입(${v.signature}): ${v.chain.join(' -> ')}`);
  }
  for (const v of result.budgetViolations) {
    const what = v.kind === 'code' ? '정적 체인 코드(번역 제외)' : '진입 청크';
    lines.push(`[check-bundle-budget][위반] ${v.entry} ${what} ${kib(v.bytes)} > 예산 ${kib(v.limit)} — 지연 로드(import())로 옮길 수 있는지 먼저 본다`);
  }
  return lines.join('\n');
}

function parseArgs(argv) {
  let distDir = DEFAULT_DIST_DIR;
  for (let i = 0; i < argv.length; i += 1) {
    const arg = argv[i];
    if (arg === '--dist' && argv[i + 1]) {
      distDir = path.resolve(argv[i + 1]);
      i += 1;
    } else if (!arg.startsWith('-')) {
      distDir = path.resolve(arg);
    }
  }
  return { distDir };
}

const isMain = Boolean(process.argv[1]) && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url);
if (isMain) {
  const { distDir } = parseArgs(process.argv.slice(2));
  const result = analyzeBundleBudget(distDir);
  console.log(formatBundleBudgetReport(result));
  if (!result.ok) {
    console.error('[check-bundle-budget] 진입 청크 정적 번들 예산/격리 검사에 실패했습니다.');
    process.exit(1);
  }
}
