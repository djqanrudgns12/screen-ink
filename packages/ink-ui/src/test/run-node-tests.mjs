// Node 기본 테스트 러너(node --test) 전용 실행기.
// 컴포넌트 런타임 시험(*.svelte.test.js, *.ct.test.js)은 Vitest가 맡으므로 수집에서 제외한다.
import { readdirSync, statSync } from 'node:fs';
import { spawnSync } from 'node:child_process';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const THIS_DIR = dirname(fileURLToPath(import.meta.url));
const UI_PKG_DIR = resolve(THIS_DIR, '../..');
const LIB_DIR = join(UI_PKG_DIR, 'src/lib');

/**
 * @param {string} dir
 * @param {string[]} [acc]
 * @returns {string[]}
 */
function collectNodeTests(dir, acc = []) {
  for (const name of readdirSync(dir)) {
    const full = join(dir, name);
    const st = statSync(full);
    if (st.isDirectory()) {
      collectNodeTests(full, acc);
    } else if (
      name.endsWith('.test.js') &&
      !name.endsWith('.svelte.test.js') &&
      !name.endsWith('.ct.test.js')
    ) {
      acc.push(full);
    }
  }
  return acc;
}

const testFiles = collectNodeTests(LIB_DIR).sort();
if (testFiles.length === 0) {
  console.error('[run-node-tests] 실행할 *.test.js 파일을 찾지 못했습니다.');
  process.exit(1);
}

const result = spawnSync(process.execPath, ['--test', ...testFiles], {
  cwd: UI_PKG_DIR,
  stdio: 'inherit',
});

if (result.error) {
  console.error(result.error);
  process.exit(1);
}

process.exit(result.status ?? 1);
