// 다국어 카탈로그 합치기(R2-I18N): packages/ink-ui/src/lib/i18n/areas/<영역>.<언어>.json(원본, 사람이 고침)
// → 같은 폴더 위 ko.json·en.json(합친 결과, 손으로 고치지 않음 — Rust include_str!와 화면이 이것을 읽는다).
// 여러 사람·에이전트가 동시에 영역 파일만 고치고 이 스크립트를 돌리면 서로 덮어쓰지 않는다.
//   node scripts/i18n-build.mjs          합쳐서 쓴다
//   node scripts/i18n-build.mjs --check  합친 결과가 저장된 것과 같은지만 본다(다르면 실패)
import { readFileSync, readdirSync, writeFileSync, existsSync } from 'node:fs';
import { join, dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const ROOT = join(dirname(fileURLToPath(import.meta.url)), '..', 'packages', 'ink-ui', 'src', 'lib', 'i18n');
const LANGS = ['ko', 'en'];
const LINT_BASELINE = join(dirname(fileURLToPath(import.meta.url)), 'i18n-lint-baseline.json');

// 사용자에게 보이는 문구에 쓰지 않는 다른 제품 이름(값 기준, 대소문자 무시).
// Zoom은 영어 문구에서 기능 이름이라 한국어 값에서만 본다.
const PRODUCT_NAMES_ALL = /snipaste|zoomit|picpick|discord|\bteams\b|줌잇|줌 잇|피크픽|디스코드/i;
const PRODUCT_NAMES_KO_ONLY = /\bzoom\b/i;

/**
 * 문구 품질 검사. 반환: 위반 문자열 목록(정렬됨).
 *  - 제품 이름: `이름 <언어>:<키>`
 *  - 언어 키 대칭: `대칭 <없는 언어>:<키>`
 *  - ~mac/~win 짝: `짝 <언어>:<키>`(짝 키도 기본 키도 없을 때만)
 */
export function lintCatalogs(out) {
  const v = [];
  for (const lang of LANGS) {
    const other = LANGS.find((l) => l !== lang);
    for (const [k, val] of Object.entries(out[lang])) {
      if (!(k in out[other])) v.push(`대칭 ${other}:${k}`);
      if (PRODUCT_NAMES_ALL.test(val) || (lang === 'ko' && PRODUCT_NAMES_KO_ONLY.test(val))) v.push(`이름 ${lang}:${k}`);
      const m = k.match(/^(.*)~(mac|win)$/);
      if (m) {
        const pair = `${m[1]}~${m[2] === 'mac' ? 'win' : 'mac'}`;
        if (!(pair in out[lang]) && !(m[1] in out[lang])) v.push(`짝 ${lang}:${k}`);
      }
    }
  }
  return [...new Set(v)].sort();
}

/** 기준 목록에 없는 새 위반만 돌려준다(기준에 있으나 고쳐진 항목은 stale로 따로) */
export function newViolations(violations, allowed) {
  const allow = new Set(allowed);
  return { fresh: violations.filter((x) => !allow.has(x)), stale: [...allow].filter((x) => !violations.includes(x)) };
}

export function readLintBaseline(path = LINT_BASELINE) {
  return existsSync(path) ? JSON.parse(readFileSync(path, 'utf8')).allow ?? [] : [];
}

/** @returns {{ out: Record<string, Record<string, string>>, errors: string[] }} */
export function buildCatalogs(root = ROOT) {
  const errors = [];
  const out = Object.fromEntries(LANGS.map((l) => [l, {}]));
  const owner = Object.fromEntries(LANGS.map((l) => [l, {}]));
  const files = readdirSync(join(root, 'areas')).filter((f) => f.endsWith('.json')).sort();
  const areas = new Set(files.map((f) => f.replace(/\.(ko|en)\.json$/, '')));
  for (const area of areas) {
    for (const lang of LANGS) {
      const f = `${area}.${lang}.json`;
      if (!files.includes(f)) {
        errors.push(`${f} 없음(${area} 영역은 두 언어 다 있어야 해요)`);
        continue;
      }
      let data;
      try {
        data = JSON.parse(readFileSync(join(root, 'areas', f), 'utf8'));
      } catch (e) {
        errors.push(`${f}: JSON 형식 오류 ${e.message}`);
        continue;
      }
      for (const [k, v] of Object.entries(data)) {
        if (typeof v !== 'string') errors.push(`${f}: ${k} 값이 글이 아님`);
        if (k in out[lang]) errors.push(`${lang}: ${k}가 ${owner[lang][k]}와 ${f} 두 곳에 있음`);
        out[lang][k] = v;
        owner[lang][k] = f;
      }
    }
  }
  for (const lang of LANGS) out[lang] = Object.fromEntries(Object.entries(out[lang]).sort(([a], [b]) => (a < b ? -1 : a > b ? 1 : 0)));
  return { out, errors };
}

export function serialize(obj) {
  return `${JSON.stringify(obj, null, 2)}\n`;
}

if (process.argv[1] && fileURLToPath(import.meta.url) === resolve(process.argv[1])) {
  const check = process.argv.includes('--check');
  const { out, errors } = buildCatalogs();
  if (errors.length) {
    console.error(errors.join('\n'));
    process.exit(1);
  }
  let stale = false;
  for (const lang of LANGS) {
    const path = join(ROOT, `${lang}.json`);
    const want = serialize(out[lang]);
    const have = readFileSync(path, 'utf8');
    if (have !== want) {
      if (check) {
        console.error(`${lang}.json이 영역 파일과 달라요 — node scripts/i18n-build.mjs`);
        stale = true;
      } else writeFileSync(path, want);
    }
  }
  if (check) {
    const { fresh, stale: fixed } = newViolations(lintCatalogs(out), readLintBaseline());
    if (fresh.length) {
      console.error(`문구 검사 실패(새 위반 ${fresh.length}건):\n${fresh.map((x) => `  ${x}`).join('\n')}\n다른 제품 이름은 중립 표현으로, 언어 키는 ko·en 양쪽에, ~mac/~win은 짝(또는 기본 키)과 함께 두세요.`);
      stale = true;
    }
    if (fixed.length) console.log(`문구 검사: 기준 목록의 ${fixed.length}건이 이미 고쳐졌어요(scripts/i18n-lint-baseline.json에서 지우세요)`);
  }
  if (stale) process.exit(1);
  console.log(`i18n ${check ? '확인' : '합침'}: ${Object.keys(out.ko).length}키`);
}
