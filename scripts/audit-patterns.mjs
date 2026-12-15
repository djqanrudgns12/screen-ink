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

const RUST_IDENT = /[A-Za-z0-9_]/;
/** Rust 문자·바이트 문자 리터럴(`'a'`, `'\n'`, `'\u{1F600}'`, `b'x'`). 닫는 따옴표가 없으면 수명·루프 레이블이다. */
const RUST_CHAR_LITERAL = /^'(?:\\(?:u\{[0-9A-Fa-f_]{1,6}\}|x[0-9A-Fa-f]{2}|[^\r\n])|[^'\\\r\n])'/u;

/** 줄바꿈은 남기고 나머지는 공백으로 */
const blankKeepLines = (s) => s.replace(/[^\n]/g, ' ');

/**
 * 주석·문자열 리터럴의 줄바꿈은 유지한 채 내부 문자를 공백으로 지워 괄호·토큰 분석 오탐을 막는다.
 * `rust: true`면 Rust 문법으로 읽는다: 원시 문자열(`r"…"`, `br#"…"#`, `cr"…"`), 문자 리터럴(`'x'`)만 문자열로 지우고
 * 닫는 따옴표가 없는 수명(`'a`, `'static`, `'_`)·루프 레이블(`'outer:`)은 그대로 두며, 블록 주석의 중첩을 따른다.
 * @param {string} text
 * @param {{ rust?: boolean }} [opts]
 */
export function stripCommentsPreserveLines(text, { rust = false } = {}) {
  let out = '';
  let i = 0;
  while (i < text.length) {
    const ch = text[i];
    const next = text[i + 1];
    if (ch === '/' && next === '/') {
      while (i < text.length && text[i] !== '\n') {
        out += ' ';
        i += 1;
      }
      continue;
    }
    if (ch === '/' && next === '*') {
      out += '  ';
      i += 2;
      let depth = 1;
      while (i < text.length) {
        if (text[i] === '*' && text[i + 1] === '/') {
          depth -= 1;
          if (depth === 0 || !rust) break;
          out += '  ';
          i += 2;
          continue;
        }
        if (rust && text[i] === '/' && text[i + 1] === '*') {
          depth += 1;
          out += '  ';
          i += 2;
          continue;
        }
        out += text[i] === '\n' ? '\n' : ' ';
        i += 1;
      }
      if (i < text.length) {
        out += '  ';
        i += 2;
      }
      continue;
    }
    if (rust) {
      const prev = i > 0 ? text[i - 1] : '';
      if ((ch === 'r' || ((ch === 'b' || ch === 'c') && next === 'r')) && !RUST_IDENT.test(prev)) {
        const raw = /^[bc]?r(#*)"/.exec(text.slice(i, i + 260));
        if (raw) {
          const closing = `"${raw[1]}`;
          const bodyStart = i + raw[0].length;
          const close = text.indexOf(closing, bodyStart);
          const bodyEnd = close < 0 ? text.length : close;
          out += raw[0] + blankKeepLines(text.slice(bodyStart, bodyEnd));
          i = bodyEnd;
          if (close >= 0) {
            out += closing;
            i += closing.length;
          }
          continue;
        }
      }
      if (ch === "'") {
        const lit = RUST_CHAR_LITERAL.exec(text.slice(i, i + 16));
        if (lit) {
          out += `'${blankKeepLines(lit[0].slice(1, -1))}'`;
          i += lit[0].length;
          continue;
        }
        // 수명·루프 레이블: 따옴표 하나만 넘기고 뒤 코드는 그대로 읽는다
        out += ch;
        i += 1;
        continue;
      }
    }
    if (ch === '"' || (!rust && (ch === "'" || ch === '`'))) {
      const quote = ch;
      out += quote;
      i += 1;
      while (i < text.length && text[i] !== quote) {
        if (text[i] === '\\' && i + 1 < text.length) {
          out += text[i] === '\n' ? '\n' : ' ';
          i += 1;
          out += text[i] === '\n' ? '\n' : ' ';
          i += 1;
          continue;
        }
        out += text[i] === '\n' ? '\n' : ' ';
        i += 1;
      }
      if (i < text.length) {
        out += quote;
        i += 1;
      }
      continue;
    }
    out += ch;
    i += 1;
  }
  return out;
}

/** 여는 괄호 위치 openIdx('(' 또는 '{')에 대응하는 닫는 위치 다음 인덱스를 돌려준다. 없으면 -1. */
function findMatchingClose(clean, openIdx, openCh, closeCh) {
  let depth = 0;
  for (let i = openIdx; i < clean.length; i += 1) {
    if (clean[i] === openCh) depth += 1;
    else if (clean[i] === closeCh) {
      depth -= 1;
      if (depth === 0) return i + 1;
    }
  }
  return -1;
}

/**
 * Rust 파일에서 `#[cfg(test)]`가 붙은 모듈·항목 본문을 줄바꿈만 남기고 공백으로 지운다.
 * 뒤에 오는 일반 코드의 줄 번호는 그대로 유지된다.
 */
export function blankCfgTestBlocks(text) {
  const clean = stripCommentsPreserveLines(text, { rust: true });
  const chars = text.split('');
  const attrRe = /#\[\s*cfg\s*\(\s*test\s*\)\s*\]/g;
  for (let m; (m = attrRe.exec(clean)); ) {
    const start = m.index;
    let cursor = start + m[0].length;
    while (cursor < clean.length) {
      const ws = /^\s+/.exec(clean.slice(cursor));
      if (ws) {
        cursor += ws[0].length;
        continue;
      }
      const nextAttr = /^#\[[^\]]*\]/.exec(clean.slice(cursor));
      if (nextAttr) {
        cursor += nextAttr[0].length;
        continue;
      }
      break;
    }
    let end = cursor;
    while (end < clean.length && clean[end] !== '{' && clean[end] !== ';') {
      end += 1;
    }
    if (end < clean.length && clean[end] === '{') {
      const closed = findMatchingClose(clean, end, '{', '}');
      end = closed > 0 ? closed : clean.length;
    } else if (end < clean.length && clean[end] === ';') {
      end += 1;
    }
    for (let k = start; k < end; k += 1) {
      if (chars[k] !== '\n') chars[k] = ' ';
    }
    attrRe.lastIndex = end;
  }
  return chars.join('');
}

/** 호출 위치를 직접 감싸는 가장 가까운 외부 함수 호출 이름을 찾는다 (`{` 블록 경계를 넘지 않음). */
function enclosingCallName(clean, pos) {
  let parenDepth = 0;
  for (let i = pos - 1; i >= 0; i -= 1) {
    const ch = clean[i];
    if (ch === ')' || ch === ']') parenDepth += 1;
    else if (ch === '}') return '';
    else if (ch === '{') {
      if (parenDepth === 0) return '';
    } else if (ch === '[') {
      if (parenDepth > 0) parenDepth -= 1;
    } else if (ch === '(') {
      if (parenDepth > 0) {
        parenDepth -= 1;
      } else {
        const before = clean.slice(0, i).trimEnd();
        const fnMatch = /([A-Za-z_$][\w$]*)$/.exec(before);
        if (fnMatch && !['if', 'for', 'while', 'switch', 'catch'].includes(fnMatch[1])) {
          return fnMatch[1];
        }
      }
    }
  }
  return '';
}

/**
 * 규칙 정의. files: 대상 파일 판정, scan: (text, rel) => [{line, text}]
 */
export const RULES = [
  {
    id: 'P-04',
    desc: 'Svelte·JS에서 client.*() 약속 결과를 버리는 처리기(await·catch·then·return 없음)',
    files: (rel) => /\.(svelte|js)$/.test(rel) && /^(apps|packages)\//.test(rel) && !isTestPath(rel) && !rel.includes('/preview/'),
    scan(text) {
      const found = [];
      const rawLines = text.split('\n');
      const clean = stripCommentsPreserveLines(text);
      const callRe = /\bclient\s*\.\s*(?!subscribe\w*\s*\(|getState\b|platform\b)\w+\s*\(/g;
      for (let m; (m = callRe.exec(clean)); ) {
        const callStart = m.index;
        const openParen = callStart + m[0].length - 1;
        const callEnd = findMatchingClose(clean, openParen, '(', ')');
        if (callEnd < 0) continue;

        // 1) 여러 줄 호출 뒤에 이어지는 .catch(...) / .then(...) 체인 검사 (`?.catch?.(` 포함)
        let tail = clean.slice(callEnd);
        let hasCatchOrThen = false;
        while (true) {
          const chain = /^\s*(?:\?\.|\.)\s*(\w+)\s*(?:\?\.)?\s*\(/.exec(tail);
          if (!chain) break;
          const method = chain[1];
          if (method === 'catch' || method === 'then') {
            hasCatchOrThen = true;
            break;
          }
          const chainParen = tail.indexOf('(', chain[0].length - 1);
          const nextEnd = findMatchingClose(tail, chainParen, '(', ')');
          if (nextEnd < 0) break;
          tail = tail.slice(nextEnd);
        }
        if (hasCatchOrThen) continue;

        // 2) 앞쪽 컨텍스트(`void`, `await`, `return`, 대입 `=`, 화살표 `=>`, 래퍼/프로미스 체인 인자) 확인
        let before = clean.slice(0, callStart).trimEnd();
        const hasVoid = /\bvoid$/.test(before);
        if (hasVoid) {
          before = before.replace(/\bvoid$/, '').trimEnd();
        }
        if (!hasVoid) {
          if (/\b(?:await|return)$/.test(before)) continue;
          if (/(?<![=!<>])=(?![=>])$/.test(before)) continue;
        }

        const isArrowBody = !hasVoid && /=>$/.test(before);
        if (isArrowBody) {
          const wrapper = enclosingCallName(clean, before.length - 2);
          if (['fireAndLog', 'safeCall', 'runAction', 'runCommandAction', 'then', 'catch'].includes(wrapper)) continue;
        } else if (!hasVoid) {
          const wrapper = enclosingCallName(clean, callStart);
          if (['fireAndLog', 'safeCall', 'runAction', 'runCommandAction', 'resolve', 'all', 'allSettled', 'race', 'any'].includes(wrapper)) continue;
          // 함수 인자·배열 원소(`Promise.all([client.x()])` 등) 위치는 버린 호출이 아니다.
          const prevCh = before.at(-1) ?? '';
          const prevWord = /([A-Za-z_$][\w$]*)$/.exec(before)?.[1] ?? '';
          const isStmtStart =
            before.length === 0 ||
            prevCh === ';' ||
            prevCh === '{' ||
            prevCh === '}' ||
            prevWord === 'else' ||
            /\n\s*$/.test(clean.slice(0, callStart)) && !['(', '[', ',', ':', '?', '&&', '||', '??'].some((tok) => before.endsWith(tok));
          if (!isStmtStart) continue;
        }

        const line = lineOf(clean, callStart);
        found.push({ line, text: (rawLines[line - 1] ?? '').trim() });
      }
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
    desc: 'sleep만 하는 일회성 스레드 (thread::spawn 첫 문장이 sleep, #[cfg(test)] 제외)',
    files: (rel) => rel.endsWith('.rs') && !isTestPath(rel),
    scan: (text) =>
      matches(
        blankCfgTestBlocks(text),
        /thread::spawn\(\s*(?:move\s*)?\|\|\s*\{\s*(?:std::)?thread::sleep\(/,
      ),
  },
  {
    id: 'P-09',
    desc: 'spawn_blocking 블록 안에서 블로킹 풀을 점유하는 thread::sleep (#[cfg(test)] 제외)',
    files: (rel) => rel.endsWith('.rs') && !isTestPath(rel),
    scan(text) {
      const found = [];
      const rawLines = text.split('\n');
      const noTests = blankCfgTestBlocks(text);
      const clean = stripCommentsPreserveLines(noTests, { rust: true });
      const re = /\bspawn_blocking\s*\(/g;
      for (let m; (m = re.exec(clean)); ) {
        const openParen = m.index + m[0].length - 1;
        const closeIdx = findMatchingClose(clean, openParen, '(', ')');
        if (closeIdx < 0) continue;
        const body = clean.slice(openParen, closeIdx);
        const sleepMatch = /\b(?:std::)?thread::sleep\s*\(/.exec(body);
        if (sleepMatch) {
          const line = lineOf(clean, openParen + sleepMatch.index);
          found.push({ line, text: (rawLines[line - 1] ?? '').trim() });
        }
      }
      return found;
    },
  },
  {
    id: 'P-11',
    desc: '전 창 방송 app.emit( · 특정 창 핸들 .emit( (emit_to/emit_filter 전환 대상 목록)',
    files: (rel) => /^crates\/tauri-plugin-screen-ink\/src\/.*\.rs$/.test(rel) && !isTestPath(rel),
    scan: (text) => matches(text, /\b(?:self\.)?(?:app|app_handle|handle|win|window|w)\.emit\(/),
  },
  {
    id: 'LAYER-CFG',
    desc: '공통 계층(ink-domain·ink-app)의 cfg(windows|target_os) 및 cfg!(windows|target_os) 분기',
    files: (rel) => /^crates\/(ink-domain|ink-app)\/src\/.*\.rs$/.test(rel),
    scan(text) {
      const attrHits = matches(text, /#!?\[cfg(?:_attr)?\([^\]]*\b(?:windows|target_os)\b/);
      const clean = stripCommentsPreserveLines(text, { rust: true });
      const rawLines = text.split('\n');
      const macroHits = [];
      const macroRe = /\bcfg!\s*\(/g;
      for (let m; (m = macroRe.exec(clean)); ) {
        const openParen = m.index + m[0].length - 1;
        const closeIdx = findMatchingClose(clean, openParen, '(', ')');
        if (closeIdx < 0) continue;
        const inner = clean.slice(openParen, closeIdx);
        if (/\b(?:windows|target_os)\b/.test(inner)) {
          const line = lineOf(clean, m.index);
          macroHits.push({ line, text: (rawLines[line - 1] ?? '').trim() });
        }
      }
      return [...attrHits, ...macroHits].sort((a, b) => a.line - b.line);
    },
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
