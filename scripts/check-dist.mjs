#!/usr/bin/env node
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');

export const DEFAULT_DIST_DIR = path.resolve(ROOT, 'apps/screen-ink/dist');
export const FORBIDDEN_TOKENS = ['createFakeClient'];
export const MODULEPRELOAD_BUDGET_BYTES = 120 * 1024;
export const DIST_TOTAL_BUDGET_BYTES = Math.round(6.5 * 1024 * 1024);

const TEXT_EXTENSIONS = new Set(['.js', '.mjs', '.cjs', '.html', '.css', '.json', '.txt', '.map']);

/**
 * 디렉터리 아래의 모든 파일을 재귀적으로 수집해 상대 경로 기준 정렬해 반환한다.
 * @param {string} dir
 * @returns {string[]}
 */
export function walkFiles(dir) {
  if (!fs.existsSync(dir)) {
    throw new Error(`dist 디렉터리가 존재하지 않습니다: ${dir}`);
  }
  const st = fs.statSync(dir);
  if (!st.isDirectory()) {
    throw new Error(`dist 경로가 디렉터리가 아닙니다: ${dir}`);
  }
  const out = [];
  const visit = (current) => {
    const entries = fs.readdirSync(current, { withFileTypes: true });
    for (const entry of entries) {
      const full = path.join(current, entry.name);
      if (entry.isDirectory()) {
        visit(full);
      } else if (entry.isFile()) {
        out.push(full);
      }
    }
  };
  visit(dir);
  out.sort((a, b) => a.localeCompare(b));
  return out;
}

/**
 * HTML 문자열에서 rel="modulepreload" 링크의 href 목록을 정규화해 중복 없이 추출한다.
 * @param {string} html
 * @returns {string[]}
 */
export function extractModulePreloads(html) {
  const linkTags = html.match(/<link\b[^>]*>/gi) ?? [];
  const seen = new Set();
  const hrefs = [];

  for (const tag of linkTags) {
    const relMatch = tag.match(/\brel\s*=\s*(?:"([^"]*)"|'([^']*)'|([^\s>]+))/i);
    const relVal = (relMatch?.[1] ?? relMatch?.[2] ?? relMatch?.[3] ?? '').trim().toLowerCase();
    const relTokens = relVal.split(/\s+/).filter(Boolean);
    if (!relTokens.includes('modulepreload')) continue;

    const hrefMatch = tag.match(/\bhref\s*=\s*(?:"([^"]*)"|'([^']*)'|([^\s>]+))/i);
    const rawHref = (hrefMatch?.[1] ?? hrefMatch?.[2] ?? hrefMatch?.[3] ?? '').trim();
    if (!rawHref) continue;

    const cleanHref = rawHref.split('#')[0].split('?')[0].replace(/^(?:\.\/|\/)+/, '');
    if (!cleanHref || seen.has(cleanHref)) continue;
    seen.add(cleanHref);
    hrefs.push(cleanHref);
  }

  return hrefs;
}

/**
 * 문자열 내 특정 토큰의 출현 횟수를 센다.
 * @param {string} content
 * @param {string} token
 * @returns {number}
 */
function countOccurrences(content, token) {
  if (!token) return 0;
  let count = 0;
  let idx = 0;
  while ((idx = content.indexOf(token, idx)) !== -1) {
    count += 1;
    idx += token.length;
  }
  return count;
}

/**
 * 빌드된 dist 디렉터리를 검사해 금지 문자열, modulepreload 합계, 전체 크기를 반환한다.
 * @param {string} [distDir]
 * @param {{
 *   forbiddenTokens?: string[],
 *   modulepreloadBudgetBytes?: number,
 *   totalBudgetBytes?: number,
 * }} [opts]
 */
export function analyzeDist(distDir = DEFAULT_DIST_DIR, opts = {}) {
  const forbiddenTokens = opts.forbiddenTokens ?? FORBIDDEN_TOKENS;
  const modulepreloadBudgetBytes = opts.modulepreloadBudgetBytes ?? MODULEPRELOAD_BUDGET_BYTES;
  const totalBudgetBytes = opts.totalBudgetBytes ?? DIST_TOTAL_BUDGET_BYTES;

  const files = walkFiles(distDir);
  let totalBytes = 0;
  const forbiddenHits = [];

  for (const fullPath of files) {
    const size = fs.statSync(fullPath).size;
    totalBytes += size;
    const ext = path.extname(fullPath).toLowerCase();
    if (!TEXT_EXTENSIONS.has(ext)) continue;

    const text = fs.readFileSync(fullPath, 'utf8');
    const relPath = path.relative(distDir, fullPath).replace(/\\/g, '/');
    for (const token of forbiddenTokens) {
      const count = countOccurrences(text, token);
      if (count > 0) {
        forbiddenHits.push({ file: relPath, token, count });
      }
    }
  }

  const indexPath = path.join(distDir, 'index.html');
  if (!fs.existsSync(indexPath)) {
    throw new Error(`index.html을 찾을 수 없습니다: ${indexPath}`);
  }
  const html = fs.readFileSync(indexPath, 'utf8');
  const preloadHrefs = extractModulePreloads(html);
  const modulepreloadFiles = [];
  let modulepreloadBytes = 0;

  for (const href of preloadHrefs) {
    const targetPath = path.resolve(distDir, href);
    if (!fs.existsSync(targetPath) || !fs.statSync(targetPath).isFile()) {
      throw new Error(`modulepreload 대상 파일이 존재하지 않습니다: ${href}`);
    }
    const bytes = fs.statSync(targetPath).size;
    modulepreloadBytes += bytes;
    modulepreloadFiles.push({ href, bytes });
  }

  const warnings = [];
  if (modulepreloadBytes > modulepreloadBudgetBytes) {
    warnings.push(
      `modulepreload 합계 초과(경고): ${(modulepreloadBytes / 1024).toFixed(1)} KiB > ${(modulepreloadBudgetBytes / 1024).toFixed(1)} KiB (Phase 5 목표)`,
    );
  }
  if (totalBytes > totalBudgetBytes) {
    warnings.push(
      `dist 전체 크기 초과(경고): ${(totalBytes / (1024 * 1024)).toFixed(2)} MiB > ${(totalBudgetBytes / (1024 * 1024)).toFixed(2)} MiB (Phase 5 목표)`,
    );
  }

  return {
    distDir,
    ok: forbiddenHits.length === 0,
    fileCount: files.length,
    totalBytes,
    modulepreloadBytes,
    modulepreloadFiles,
    forbiddenHits,
    warnings,
  };
}

/**
 * 검사 결과를 사람이 읽기 좋은 한국어 보고 문자열로 포맷한다.
 * @param {ReturnType<typeof analyzeDist>} result
 * @returns {string}
 */
export function formatDistReport(result) {
  const lines = [];
  lines.push(`[check-dist] 대상: ${result.distDir}`);
  lines.push(
    `[check-dist] 금지 문자열: ${
      result.forbiddenHits.length === 0
        ? '0건 (통과)'
        : `${result.forbiddenHits.reduce((sum, h) => sum + h.count, 0)}건 검출 (실패)`
    }`,
  );
  for (const hit of result.forbiddenHits) {
    lines.push(`  - ${hit.file}: ${hit.token} (${hit.count}회)`);
  }
  lines.push(
    `[check-dist] index.html modulepreload 합계: ${result.modulepreloadBytes} B (${(result.modulepreloadBytes / 1024).toFixed(2)} KiB, ${result.modulepreloadFiles.length}개)`,
  );
  for (const item of result.modulepreloadFiles) {
    lines.push(`  - ${item.href}: ${item.bytes} B (${(item.bytes / 1024).toFixed(2)} KiB)`);
  }
  lines.push(
    `[check-dist] dist 전체 크기: ${result.totalBytes} B (${(result.totalBytes / (1024 * 1024)).toFixed(2)} MiB, ${result.fileCount}개 파일)`,
  );
  for (const warn of result.warnings) {
    lines.push(`[check-dist][경고] ${warn}`);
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
  const result = analyzeDist(distDir);
  console.log(formatDistReport(result));
  if (!result.ok) {
    console.error('[check-dist] 운영 번들에 금지 문자열이 포함되어 실패했습니다.');
    process.exit(1);
  }
}
