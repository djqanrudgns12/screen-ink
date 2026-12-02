// 구조 감시: 같은 실수가 코드에 다시 들어오는 것을 막는다(정규식·블록 스캔, Node 표준 모듈만).
//   node scripts/audit-patterns.mjs --mode warn     건수·위치를 보여 주기만 한다
//   node scripts/audit-patterns.mjs --mode ratchet  기준(scripts/audit-baseline.json)보다 늘면 실패, 줄면 통과하고 기준 갱신을 안내
//   node scripts/audit-patterns.mjs --mode strict   하나라도 있으면 실패
//   node scripts/audit-patterns.mjs --update-baseline  지금 건수를 기준 파일에 쓴다
// 정당한 예외는 해당 줄 끝(또는 바로 윗줄)에 `// audit-ok(P-XX): 이유`로 표시한다.
import { readFileSync, readdirSync, writeFileSync, existsSync } from 'node:fs';
import { join, dirname, relative, resolve, sep } from 'node:path';
import { fileURLToPath } from 'node:url';

const REPO = join(dirname(fileURLToPath(import.meta.url)), '..');
const BASELINE = join(REPO, 'scripts', 'audit-baseline.json');
const SKIP_DIRS = new Set(['node_modules', 'target', 'target-store', 'dist', '.git', '.wiki', 'patches', 'bench', 'docs']);

const lineOf = (text, index) => text.slice(0, index).split('\n').length;

/** 정규식 모든 일치를 {line} 목록으로 */
function matches(text, re) {
  const out = [];
  const g = new RegExp(re.source, re.flags.includes('g') ? re.flags : `${re.flags}g`);
  for (let m; (m = g.exec(text)); ) {
    out.push({ line: lineOf(text, m.index), text: m[0].split('\n')[0].trim() });
    if (m[0] === '') g.lastIndex += 1;
  }
  return out;
}

const isTestPath = (rel) => /(^|\/)(tests?|__tests__)\//.test(rel) || /\.(test|spec)\.[cm]?js$/.test(rel) || /\.svelte\.test\.js$/.test(rel);

/**
 * 규칙 정의. files: 대상 파일 판정, scan: (text, rel) => [{line, text}]
 * 오탐이 적은 것부터 넣었고, 나머지(P-01·P-02·P-03·P-09·P-10·P-12)는 블록 해석이 필요해 뒤로 미뤘다.
 */
export const RULES = [
  {
    id: 'P-04',
    desc: 'Svelte·JS에서 client.*() 약속 결과를 버리는 처리기(await·catch·then·return 없음)',
    files: (rel) => /\.(svelte|js)$/.test(rel) && /^(apps|packages)\//.test(rel) && !isTestPath(rel) && !rel.includes('/preview/'),
    scan(text) {
      const found = [];
      text.split('\n').forEach((raw, i) => {
        const ln = raw.replace(/\/\/.*$/, '');
        if (!/(?:^\s*|=>\s*|[;{]\s*)(?:void\s+)?client\.(?!subscribe\w*\(|getState\b|platform\b)\w+\(/.test(ln)) return;
        if (/\bawait\b|\.catch\??\.?\(|\.then\(|\breturn\b|=\s*client\./.test(ln)) return;
        // 오류 처리 래퍼(models/safeCall.js)가 약속을 받아 처리하는 호출은 버린 것이 아니다.
        if (/\b(?:fireAndLog|safeCall)\s*\(/.test(ln)) return;
        found.push({ line: i + 1, text: raw.trim() });
      });
      return found;
    },
  },
  {
    id: 'P-05',
    desc: 'setPointerCapture를 쓰는 컴포넌트에 lostpointercapture 처리기가 없음',
    files: (rel) => /\.svelte$/.test(rel) && !isTestPath(rel),
    scan(text) {
      if (!/setPointerCapture\(/.test(text) || /lostpointercapture/i.test(text)) return [];
      return matches(text, /setPointerCapture\(/).slice(0, 1);
    },
  },
  {
    id: 'P-06',
    desc: 'FFI 반환값을 `let _ = unsafe { ... }`로 무시',
    files: (rel) => rel.endsWith('.rs') && !isTestPath(rel),
    scan: (text) => matches(text, /let\s+_\s*=\s*unsafe\s*\{/),
  },
  {
    id: 'P-07',
    desc: '일시 오류가 영구 캐시되는 OnceLock<Result<..>>·OnceLock<bool>',
    files: (rel) => rel.endsWith('.rs') && !isTestPath(rel),
    scan: (text) => matches(text, /OnceLock<\s*(?:Result<|bool\b)/),
  },
  {
    id: 'P-08',
    desc: 'sleep만 하는 일회성 스레드 (thread::spawn 첫 문장이 sleep)',
    files: (rel) => rel.endsWith('.rs') && !isTestPath(rel),
    scan: (text) => matches(text, /thread::spawn\(\s*(?:move\s*)?\|\|\s*\{\s*(?:std::)?thread::sleep\(/),
  },
  {
    id: 'P-11',
    desc: '전 창 방송 app.emit( · 특정 창 핸들 .emit( (emit_to 전환 대상 목록)',
    files: (rel) => /^crates\/tauri-plugin-screen-ink\/src\/.*\.rs$/.test(rel) && !isTestPath(rel),
    scan: (text) => matches(text, /\b(?:self\.)?(?:app|app_handle|handle|win|window|w)\.emit\(/),
  },
  {
    id: 'LAYER-CFG',
    desc: '공통 계층(ink-domain·ink-app)의 cfg(windows|target_os) 분기',
    files: (rel) => /^crates\/(ink-domain|ink-app)\/src\/.*\.rs$/.test(rel),
    scan: (text) => matches(text, /#!?\[cfg(?:_attr)?\([^\]]*\b(?:windows|target_os)\b/),
  },
  {
    id: 'LAYER-DEP',
    desc: 'ink-domain·ink-app의 Cargo.toml이 tauri·ink-platform-*에 의존',
    files: (rel) => /^crates\/(ink-domain|ink-app)\/Cargo\.toml$/.test(rel),
    scan(text) {
      const found = [];
      let section = '';
      text.split('\n').forEach((raw, i) => {
        const s = raw.trim();
        const head = s.match(/^\[(.+)\]$/);
        if (head) section = head[1];
        else if (/(^|\.)(build-)?dependencies$/.test(section) && /^(tauri[\w-]*|ink-platform-[\w-]+)\s*(=|\.)/.test(s)) found.push({ line: i + 1, text: s });
      });
      return found;
    },
  },
];

function walk(dir, out = []) {
  for (const e of readdirSync(dir, { withFileTypes: true })) {
    if (e.isDirectory()) {
      if (!SKIP_DIRS.has(e.name) && !e.name.startsWith('target')) walk(join(dir, e.name), out);
    } else out.push(join(dir, e.name));
  }
  return out;
}

/** 예외 표시(audit-ok) 처리까지 마친 위반 목록: { [규칙]: [{file,line,text}] } */
export function collect(root = REPO, rules = RULES) {
  const files = walk(root).map((p) => ({ abs: p, rel: relative(root, p).split(sep).join('/') }));
  const result = Object.fromEntries(rules.map((r) => [r.id, []]));
  for (const f of files) {
    const applicable = rules.filter((r) => r.files(f.rel));
    if (!applicable.length) continue;
    const text = readFileSync(f.abs, 'utf8');
    const lines = text.split('\n');
    for (const r of applicable) {
      for (const hit of r.scan(text, f.rel)) {
        const ok = new RegExp(`audit-ok\\(${r.id}\\)`);
        if (ok.test(lines[hit.line - 1] ?? '') || ok.test(lines[hit.line - 2] ?? '')) continue;
        result[r.id].push({ file: f.rel, line: hit.line, text: hit.text });
      }
    }
  }
  return result;
}

/** 기준 대비 판정. mode: warn|ratchet|strict → { failed, lines } */
export function judge(counts, baseline, mode) {
  const lines = [];
  let failed = false;
  for (const r of RULES) {
    const now = counts[r.id] ?? 0;
    const base = baseline[r.id];
    if (mode === 'strict') {
      if (now > 0) failed = true;
      lines.push(`${now > 0 ? '실패' : '통과'} ${r.id} ${now}건 — ${r.desc}`);
    } else if (mode === 'ratchet') {
      if (base === undefined) {
        failed = true;
        lines.push(`실패 ${r.id} 기준 없음(${now}건) — node scripts/audit-patterns.mjs --update-baseline`);
      } else if (now > base) {
        failed = true;
        lines.push(`실패 ${r.id} ${base}건 → ${now}건으로 늘었어요 — ${r.desc}`);
      } else if (now < base) {
        lines.push(`통과 ${r.id} ${base}건 → ${now}건으로 줄었어요(기준 갱신: node scripts/audit-patterns.mjs --update-baseline)`);
      } else lines.push(`통과 ${r.id} ${now}건(기준과 같음)`);
    } else lines.push(`경고 ${r.id} ${now}건${base !== undefined ? `(기준 ${base})` : ''} — ${r.desc}`);
  }
  return { failed, lines };
}

export function readBaseline(path = BASELINE) {
  return existsSync(path) ? JSON.parse(readFileSync(path, 'utf8')) : {};
}

if (process.argv[1] && fileURLToPath(import.meta.url) === resolve(process.argv[1])) {
  const argv = process.argv.slice(2);
  const modeIdx = argv.indexOf('--mode');
  const mode = modeIdx >= 0 ? argv[modeIdx + 1] : 'warn';
  if (!['warn', 'ratchet', 'strict'].includes(mode)) {
    console.error('--mode는 warn·ratchet·strict 중 하나예요');
    process.exit(2);
  }
  const found = collect();
  const counts = Object.fromEntries(Object.entries(found).map(([k, v]) => [k, v.length]));
  if (argv.includes('--update-baseline')) {
    writeFileSync(BASELINE, `${JSON.stringify(counts, null, 2)}\n`);
    console.log(`기준 갱신: ${JSON.stringify(counts)}`);
    process.exit(0);
  }
  if (argv.includes('--verbose') || mode !== 'ratchet') {
    for (const [id, hits] of Object.entries(found)) for (const h of hits) console.log(`  ${id} ${h.file}:${h.line} ${h.text.slice(0, 100)}`);
  }
  const { failed, lines } = judge(counts, readBaseline(), mode);
  console.log(lines.join('\n'));
  if (failed) {
    console.error('구조 감시 실패 — 새 위반을 없애거나, 정당하면 줄 끝에 `// audit-ok(P-XX): 이유`를 다세요.');
    process.exit(1);
  }
}
