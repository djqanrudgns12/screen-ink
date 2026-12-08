// 라벨 파일 검사: node scripts/elements/lint-labels.mjs [파일...] (생략 시 labels/*.jsonl 전부)
// 입력 묶음(target/relabel/input/<묶음>.jsonl)이 있으면 키 누락·중복도 확인한다.
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '../..');
const LABEL_DIR = path.join(ROOT, 'scripts/elements/labels');
const INPUT_DIR = path.join(ROOT, 'target/relabel/input');

const STYLE_WORDS = new Set([
  'bold', 'duotone', 'outline', 'outlined', 'line', 'linear', 'filled', 'solid', 'flat', '3d', 'color',
  'colored', 'icon', 'icons', 'glyph', 'twotone', 'broken', '아이콘', '스타일', '듀오톤', '아웃라인',
]);
const X_OK = new Set([null, 'text', 'unclear', 'unsafe']);
const HANGUL = /[가-힣]/;
const ENG_OK = /^[a-z0-9][a-z0-9 '&.+\-/]*$/;

export function lintRow(r) {
  const errs = [];
  if (typeof r.k !== 'string' || !r.k) errs.push('k 없음');
  if (!X_OK.has(r.x ?? null)) errs.push(`x 값 ${r.x}`);
  if (r.x) return errs; // 제외 항목은 이름 검사 생략
  if (typeof r.ko !== 'string' || !HANGUL.test(r.ko)) errs.push('ko에 한글 없음');
  else if ([...r.ko].length > 16) errs.push('ko가 16자 초과');
  if (typeof r.en !== 'string' || !ENG_OK.test(r.en)) errs.push('en 형식(영어 소문자)');
  for (const f of ['ako', 'aen', 'kko', 'ken']) {
    const v = r[f] ?? [];
    if (!Array.isArray(v)) { errs.push(`${f} 배열 아님`); continue; }
    const max = f.startsWith('a') ? 4 : 6;
    if (v.length > max) errs.push(`${f} ${v.length}개(최대 ${max})`);
    for (const t of v) {
      if (typeof t !== 'string' || !t.trim()) { errs.push(`${f} 빈 값`); continue; }
      if (f.endsWith('ko') && !HANGUL.test(t)) errs.push(`${f} 한글 아님: ${t}`);
      if (f.endsWith('en') && !ENG_OK.test(t)) errs.push(`${f} 영어 소문자 아님: ${t}`);
      if (/^\d+$/.test(t)) errs.push(`${f} 숫자만: ${t}`);
    }
  }
  const words = [r.ko, r.en, ...(r.ako ?? []), ...(r.aen ?? [])].join(' ').toLowerCase().split(/\s+/);
  for (const w of words) if (STYLE_WORDS.has(w)) errs.push(`스타일 단어: ${w}`);
  return errs;
}

function main() {
  const files = process.argv.slice(2).length
    ? process.argv.slice(2)
    : fs.readdirSync(LABEL_DIR).filter((f) => f.endsWith('.jsonl')).map((f) => path.join(LABEL_DIR, f));
  let bad = 0;
  let total = 0;
  for (const file of files) {
    const rows = fs.readFileSync(file, 'utf8').split('\n').filter(Boolean);
    const seen = new Set();
    rows.forEach((line, i) => {
      total++;
      let r;
      try { r = JSON.parse(line); } catch { console.log(`${path.basename(file)}:${i + 1} JSON 오류`); bad++; return; }
      if (seen.has(r.k)) { console.log(`${path.basename(file)}:${i + 1} 중복 키 ${r.k}`); bad++; }
      seen.add(r.k);
      const errs = lintRow(r);
      if (errs.length) { bad++; if (bad <= 200) console.log(`${path.basename(file)}:${i + 1} [${r.k}] ${errs.join(' · ')}`); }
    });
    const input = path.join(INPUT_DIR, path.basename(file));
    if (fs.existsSync(input)) {
      const keys = fs.readFileSync(input, 'utf8').split('\n').filter(Boolean).map((l) => JSON.parse(l).k);
      const missing = keys.filter((k) => !seen.has(k));
      if (missing.length) { bad += missing.length; console.log(`${path.basename(file)}: 키 누락 ${missing.length}개 (예: ${missing.slice(0, 5).join(', ')})`); }
    }
  }
  console.log(`검사 ${total}줄, 오류 ${bad}`);
  process.exit(bad ? 1 : 0);
}

if (process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)) main();
