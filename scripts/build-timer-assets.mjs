#!/usr/bin/env node
import { execFileSync } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const srcArg = process.argv.find((a) => a.startsWith('--src='))?.slice(6);
const SRC = srcArg || process.env.TIMER_ASSETS_SRC || '';
if (!SRC || !fs.existsSync(SRC)) {
  console.error('원본 타이머 자산 폴더가 필요합니다: TIMER_ASSETS_SRC=<dir> 또는 --src=<dir>');
  process.exit(2);
}
const OUT = path.join(ROOT, 'packages/ink-ui/src/lib/assets/timer');
fs.mkdirSync(OUT, { recursive: true });

function magick(args) {
  return execFileSync('magick', args, { encoding: 'utf8' });
}

// 정원 페더 알파 마스크 생성 (r = 403, 바깥 반경 404.5에서 알파 0)
const tmpDir = fs.mkdtempSync(path.join(os.tmpdir(), 'shookshok-timer-assets-'));
const maskPath = path.join(tmpDir, 'circle-mask-840.png');
try {
  magick([
    '-size', '840x840', 'xc:black',
    '-fill', 'white',
    '-draw', 'circle 419.5,420 419.5,17',
    '-blur', '0x0.6',
    '-alpha', 'copy',
    maskPath,
  ]);

  // 1) aperture-bezel-dark: 중심정렬 808px 외경 + 원형 DstIn 마스크
  magick([
    path.join(SRC, '01-aperture-bezel-dark.png'),
    '-alpha', 'set', '-gravity', 'center', '-background', 'none', '-extent', '840x840',
    maskPath, '-compose', 'DstIn', '-composite',
    '-define', 'webp:lossless=false', '-quality', '92', '-define', 'webp:alpha-quality=98',
    path.join(OUT, 'aperture-bezel-dark.webp'),
  ]);

  // 2) aperture-bezel-light: 다크 외경(799px)과 1px 이내로 일치하도록 확대·크롭
  magick([
    path.join(SRC, '01-aperture-bezel-light.png'),
    '-alpha', 'set', '-resize', '1098x1098',
    '-gravity', 'center', '-background', 'none', '-crop', '840x840+0+0', '+repage',
    maskPath, '-compose', 'DstIn', '-composite',
    '-define', 'webp:lossless=false', '-quality', '92', '-define', 'webp:alpha-quality=98',
    path.join(OUT, 'aperture-bezel-light.webp'),
  ]);

  // 3) swiss-bezel: 원형 DstIn 마스크로 (700, 804) 등 원 밖 바닥 그림자 100% 절삭
  magick([
    path.join(SRC, '04-swiss-bezel.png'),
    '-alpha', 'set', '-gravity', 'center', '-background', 'none', '-extent', '840x840',
    maskPath, '-compose', 'DstIn', '-composite',
    '-define', 'webp:lossless=false', '-quality', '92', '-define', 'webp:alpha-quality=98',
    path.join(OUT, 'swiss-bezel.webp'),
  ]);
} finally {
  fs.rmSync(tmpDir, { recursive: true, force: true });
}

// 4) flap-chassis: 외곽 1px 디헤일로 & WebP 저장
magick([
  path.join(SRC, '02-flap-chassis.png'),
  '-define', 'webp:lossless=false', '-quality', '92', '-define', 'webp:alpha-quality=98',
  path.join(OUT, 'flap-chassis.webp'),
]);

// 5) vernier-rail-light & dark: 동일 1200x180 (6.67:1) + 동일 슬롯 범위 정렬
// light 원본 슬롯 x≈5.4%..93.75%, dark 원본 슬롯 x≈7.1%..92.5% -> 1200x180으로 정밀 리마스터
magick([
  path.join(SRC, '03-vernier-rail-light.png'),
  '-resize', '1200x180!',
  '-define', 'webp:lossless=false', '-quality', '92', '-define', 'webp:alpha-quality=98',
  path.join(OUT, 'vernier-rail-light.webp'),
]);

magick([
  path.join(SRC, '03-vernier-rail-dark.png'),
  '-resize', '1200x180!',
  '-define', 'webp:lossless=false', '-quality', '92', '-define', 'webp:alpha-quality=98',
  path.join(OUT, 'vernier-rail-dark.webp'),
]);

const manifest = {
  version: 2,
  aperture: {
    size: 840,
    outerDiameterPx: 806,
    viewBox: 300,
    arcRadius: 109,
    tickOuterRadius: 126,
  },
  flip: {
    width: 960,
    height: 418,
    minBay: { leftPct: 10.3, widthPct: 34.7, topPct: 23.4, heightPct: 51.7 },
    secBay: { leftPct: 49.8, widthPct: 34.7, topPct: 23.4, heightPct: 51.7 },
    knobHit: { leftPct: 92.6, topPct: 33.5, widthPct: 7.4, heightPct: 33.0 },
  },
  vernier: {
    width: 1200,
    height: 180,
    xStartPct: 7.4,
    xEndPct: 90.8,
    centerYPct: 50.0,
  },
  swiss: {
    size: 840,
    outerDiameterPx: 806,
    viewBox: 300,
    sectorRadius: 114,
    handRadius: 86,
  },
};

fs.writeFileSync(path.join(OUT, 'manifest.json'), JSON.stringify(manifest, null, 2) + '\n');
console.log('Built timer WebP assets into', OUT);
