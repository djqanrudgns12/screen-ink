#!/usr/bin/env node
import { execFileSync } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const DIR = path.join(ROOT, 'packages/ink-ui/src/lib/assets/timer');

const EXPECTED = [
  'aperture-bezel-light.webp',
  'aperture-bezel-dark.webp',
  'flap-chassis.webp',
  'vernier-rail-light.webp',
  'vernier-rail-dark.webp',
  'swiss-bezel.webp',
];

let totalBytes = 0;
const failures = [];

for (const fn of EXPECTED) {
  const full = path.join(DIR, fn);
  if (!fs.existsSync(full)) {
    failures.push(`Missing asset: ${fn}`);
    continue;
  }
  totalBytes += fs.statSync(full).size;
}

if (totalBytes > 650 * 1024) {
  failures.push(`Total bundle size ${(totalBytes / 1024).toFixed(1)}KB exceeds 650KB budget`);
}

function measureCircleSpan(file) {
  const buf = execFileSync('magick', [file, '-depth', '8', 'rgba:-'], { maxBuffer: 16 * 1024 * 1024 });
  const y = 420;
  let minX = -1;
  let maxX = -1;
  for (let x = 0; x < 840; x++) {
    const a = buf[(y * 840 + x) * 4 + 3];
    if (a >= 128) {
      if (minX === -1) minX = x;
      maxX = x;
    }
  }
  return { minX, maxX, width: minX === -1 ? 0 : maxX - minX + 1 };
}

function checkOutsideCircleAlpha(file, cx = 419.5, cy = 420.0, rMax = 405.5) {
  // Check raw RGBA pixel buffer via magick stream
  const buf = execFileSync('magick', [file, '-depth', '8', 'rgba:-'], { maxBuffer: 16 * 1024 * 1024 });
  let maxA = 0;
  let strayPixels = 0;
  for (let y = 0; y < 840; y++) {
    for (let x = 0; x < 840; x++) {
      const dist = Math.hypot(x - cx, y - cy);
      if (dist > rMax) {
        const a = buf[(y * 840 + x) * 4 + 3];
        if (a > maxA) maxA = a;
        if (a > 4) strayPixels++;
      }
    }
  }
  return { maxA, strayPixels };
}

if (failures.length === 0) {
  const magickAvailable = (() => {
    try {
      execFileSync('magick', ['--version'], { stdio: 'ignore' });
      return true;
    } catch {
      return false;
    }
  })();

  if (magickAvailable) {
    const apL = measureCircleSpan(path.join(DIR, 'aperture-bezel-light.webp'));
    const apD = measureCircleSpan(path.join(DIR, 'aperture-bezel-dark.webp'));
    if (Math.abs(apL.width - apD.width) > 4) {
      failures.push(`Aperture bezel outer span mismatch: light=${apL.width} dark=${apD.width}`);
    }
    console.log('Aperture span check:', { apL, apD });

    for (const circleFile of ['aperture-bezel-light.webp', 'aperture-bezel-dark.webp', 'swiss-bezel.webp']) {
      const out = checkOutsideCircleAlpha(path.join(DIR, circleFile));
      console.log(`Outside circle alpha (${circleFile}):`, out);
      if (out.strayPixels > 0 || out.maxA > 3) {
        failures.push(`${circleFile} has stray opaque shadow/pixels outside circle: ${JSON.stringify(out)}`);
      }
    }

    const verL = execFileSync('magick', ['identify', '-format', '%wx%h', path.join(DIR, 'vernier-rail-light.webp')], { encoding: 'utf8' }).trim();
    const verD = execFileSync('magick', ['identify', '-format', '%wx%h', path.join(DIR, 'vernier-rail-dark.webp')], { encoding: 'utf8' }).trim();
    if (verL !== '1200x180' || verD !== '1200x180') {
      failures.push(`Vernier dimensions mismatch: light=${verL} dark=${verD}`);
    }
  } else {
    console.log('Note: magick 미설치 환경 — 파일 존재·예산 검사만 수행합니다.');
  }
}

console.log(`Total WebP size: ${(totalBytes / 1024).toFixed(1)}KB`);
if (failures.length) {
  console.error('ASSET CHECK FAILED:\n' + failures.join('\n'));
  process.exit(1);
}
console.log('ALL TIMER ASSET CHECKS PASSED');
