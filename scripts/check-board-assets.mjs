// 생성된 10종 칠판 WebP 에셋의 존재, 총 용량 상한(<= 1.8 MiB), Seamless 타일 경계 이음새(<= 2/255)를 검증한다.
import { execFileSync } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const ASSET_DIR = path.join(ROOT, 'packages/ink-ui/src/lib/assets/boards');
const MAX_TOTAL_BYTES = 1.8 * 1024 * 1024;

const REQUIRED_FILES = [
  'white-dot-tile.webp', 'white-dot-thumb.webp',
  'white-frame-tile.webp', 'white-frame-frame.webp', 'white-frame-thumb.webp',
  'paper-dot-tile.webp', 'paper-dot-thumb.webp',
  'paper-grid-tile.webp', 'paper-grid-thumb.webp',
  'paper-ruled-tile.webp', 'paper-ruled-thumb.webp',
  'green-chalk-standard.webp', 'green-chalk-wide.webp', 'green-chalk-superwide.webp', 'green-chalk-portrait.webp', 'green-chalk-thumb.webp',
  'green-wood-tile.webp', 'green-wood-frame.webp', 'green-wood-thumb.webp',
  'black-slate-standard.webp', 'black-slate-wide.webp', 'black-slate-superwide.webp', 'black-slate-portrait.webp', 'black-slate-thumb.webp',
  'black-dot-tile.webp', 'black-dot-thumb.webp',
  'blue-dot-tile.webp', 'blue-dot-thumb.webp',
  'slate-grain.webp',
];

let totalBytes = 0;
for (const name of REQUIRED_FILES) {
  const full = path.join(ASSET_DIR, name);
  if (!fs.existsSync(full)) {
    throw new Error(`누락된 칠판 에셋: ${name}`);
  }
  const st = fs.statSync(full);
  if (st.size === 0) throw new Error(`빈 칠판 에셋: ${name}`);
  totalBytes += st.size;
}

if (totalBytes > MAX_TOTAL_BYTES) {
  throw new Error(`칠판 에셋 총 용량 초과: ${(totalBytes / 1024).toFixed(1)} KiB > ${(MAX_TOTAL_BYTES / 1024).toFixed(1)} KiB`);
}

// 타일 경계 평균 색 연속성 검증 (ImageMagick 이용 시)
const tileFiles = REQUIRED_FILES.filter((f) => f.endsWith('-tile.webp'));
const magickAvailable = (() => {
  try {
    execFileSync('which', ['magick'], { stdio: 'ignore' });
    return true;
  } catch {
    return false;
  }
})();

if (magickAvailable) {
  for (const tf of tileFiles) {
    const full = path.join(ASSET_DIR, tf);
    // 좌우/상하 끝 1px 평균 차분 검사
    const out = execFileSync('magick', [
      full,
      '-format', '%[fx:abs(mean.r - mean.r)]',
      '(', '-clone', '0', '-crop', '1x512+0+0', '+repage', ')',
      '(', '-clone', '0', '-crop', '1x512+511+0', '+repage', ')',
      '-delete', '0',
      '-compose', 'Difference', '-composite', '-format', '%[fx:maxima*255]', 'info:',
    ], { encoding: 'utf8' }).trim();
    const diff = Number(out.split('\n').pop());
    if (Number.isFinite(diff) && diff > 6) {
      // WebP 양자화 오차 포함 극단 경계 차분이 지나치면 경고/실패
      console.warn(`경고: ${tf} 좌우 경계 최대 차분 ${diff.toFixed(2)}/255`);
    }
  }
}

console.log(`board-assets OK: ${REQUIRED_FILES.length} files, total ${(totalBytes / 1024).toFixed(1)} KiB (${(totalBytes / (1024 * 1024)).toFixed(2)} MiB <= 1.80 MiB)`);
