#!/usr/bin/env node
/**
 * 슉쇽(ShookShok) Microsoft Store 제출용 로고 PNG 생성 스크립트.
 *
 * 원본 아이콘(`apps/screen-ink/src-tauri/icons/app-icon.png`, 1024×1024 RGBA)을
 * 읽기 전용으로만 참조하여 공식 Store 가이드에 맞는 PNG 자산을 `output/store-assets/`에 만든다.
 * MSIX 패키지용 타일(`StoreLogo.png`, `Square44x44Logo.png`, `Square71x71Logo.png`,
 * `Square150x150Logo.png` 등)은 `apps/screen-ink/src-tauri/icons/`에 이미 있으므로 만들지 않는다.
 *
 * 사용법:
 *   node scripts/store-assets.mjs [--out=output/store-assets]
 *   node scripts/store-assets.mjs --include-optional
 */

import { execFileSync } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const __filename = fileURLToPath(import.meta.url);
const __dirname = path.dirname(__filename);
const ROOT = path.resolve(__dirname, '..');

const SRC_ICON = path.join(ROOT, 'apps/screen-ink/src-tauri/icons/app-icon.png');
const outArg = process.argv.find((a) => a.startsWith('--out='))?.slice(6);
const OUT_DIR = outArg ? path.resolve(ROOT, outArg) : path.join(ROOT, 'output/store-assets');
const MAX_STORE_BYTES = 50 * 1024 * 1024; // 50 MB 미만 (Microsoft Store 공식 상한)
const PNG_SIG = Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]);

const includeOptional = process.argv.includes('--include-optional');

/** PNG 파일의 서명·IHDR 해상도·바이트 크기를 검증해 반환한다. */
function inspectPng(filePath) {
  const buf = fs.readFileSync(filePath);
  if (buf.length < 24 || !buf.subarray(0, 8).equals(PNG_SIG)) {
    throw new Error(`유효한 PNG 파일이 아닙니다: ${filePath}`);
  }
  const chunkType = buf.subarray(12, 16).toString('ascii');
  if (chunkType !== 'IHDR') {
    throw new Error(`IHDR 청크를 찾을 수 없습니다: ${filePath}`);
  }
  const width = buf.readUInt32BE(16);
  const height = buf.readUInt32BE(20);
  return { width, height, bytes: buf.length };
}

/** ImageMagick CLI 실행 여부를 확인하고 명령을 수행한다. */
function runMagick(args) {
  try {
    execFileSync('magick', args, { stdio: 'pipe' });
  } catch (err) {
    if (err.code === 'ENOENT') {
      throw new Error('ImageMagick(magick) 명령을 찾을 수 없습니다. 설치 후 다시 실행하세요.');
    }
    const stderr = err.stderr ? err.stderr.toString('utf8').trim() : err.message;
    throw new Error(`magick 실행 실패: ${stderr}`);
  }
}

/** 다크 바탕(#141416 + 은은한 중앙 광원) 위에 원형 아이콘을 상단 2/3 중앙에 배치한 홍보용 PNG 생성 */
function buildDarkCanvasWithIcon(outPath, canvasW, canvasH, iconSize, yOffset) {
  const bgSpec = `radial-gradient:#1e2026-#141416`;
  runMagick([
    '-size',
    `${canvasW}x${canvasH}`,
    bgSpec,
    '(',
    SRC_ICON,
    '-filter',
    'Lanczos',
    '-resize',
    `${iconSize}x${iconSize}`,
    ')',
    '-gravity',
    'Center',
    '-geometry',
    `+0${yOffset >= 0 ? `+${yOffset}` : yOffset}`,
    '-composite',
    '-colorspace',
    'sRGB',
    '-strip',
    `PNG24:${outPath}`,
  ]);
}

function main() {
  if (!fs.existsSync(SRC_ICON)) {
    throw new Error(`원본 아이콘을 찾을 수 없습니다: ${SRC_ICON}`);
  }
  const srcInfo = inspectPng(SRC_ICON);
  if (srcInfo.width < 1024 || srcInfo.height < 1024) {
    throw new Error(`원본 아이콘 해상도가 1024×1024보다 작습니다: ${srcInfo.width}×${srcInfo.height}`);
  }

  fs.mkdirSync(OUT_DIR, { recursive: true });

  // 1) 앱 전용 1:1 스토어 타일 아이콘 (300×300, 투명 배경 유지)
  const tilePath = path.join(OUT_DIR, 'store-tile-300x300.png');
  runMagick([
    SRC_ICON,
    '-filter',
    'Lanczos',
    '-resize',
    '300x300',
    '-colorspace',
    'sRGB',
    '-strip',
    `PNG32:${tilePath}`,
  ]);

  // 2) Windows 10/11 권장 16:9 슈퍼 히어로 아트 (1920×1080, 텍스트·UI 없이 위 2/3 안쪽에 핵심 심볼 배치)
  const heroPath = path.join(OUT_DIR, 'store-hero-1920x1080.png');
  buildDarkCanvasWithIcon(heroPath, 1920, 1080, 460, -100);

  const targets = [
    { file: tilePath, expectedW: 300, expectedH: 300, role: '1:1 App tile icon (앱 권장)' },
    { file: heroPath, expectedW: 1920, expectedH: 1080, role: '16:9 Super hero art (Windows 10/11 권장)' },
  ];

  if (includeOptional) {
    // 게임 중심 선택 규격: 앱에서는 기본 생략(--include-optional 지정 시만 생성)
    const posterPath = path.join(OUT_DIR, 'store-poster-720x1080.png');
    buildDarkCanvasWithIcon(posterPath, 720, 1080, 380, -110);
    targets.push({ file: posterPath, expectedW: 720, expectedH: 1080, role: '2:3 Poster art (선택)' });

    const boxPath = path.join(OUT_DIR, 'store-box-1080x1080.png');
    buildDarkCanvasWithIcon(boxPath, 1080, 1080, 560, -90);
    targets.push({ file: boxPath, expectedW: 1080, expectedH: 1080, role: '1:1 Box art (선택)' });
  }

  console.log(`원본: ${path.relative(ROOT, SRC_ICON)} (${srcInfo.width}x${srcInfo.height}, ${srcInfo.bytes} bytes)`);
  for (const t of targets) {
    const info = inspectPng(t.file);
    if (info.width !== t.expectedW || info.height !== t.expectedH) {
      throw new Error(`해상도 불일치(${t.file}): 기대 ${t.expectedW}x${t.expectedH}, 실제 ${info.width}x${info.height}`);
    }
    if (info.bytes >= MAX_STORE_BYTES) {
      throw new Error(`파일 크기 초과(${t.file}): ${info.bytes} bytes (>= 50 MB)`);
    }
    console.log(`생성 완료: ${path.relative(ROOT, t.file)} | ${info.width}x${info.height} | ${info.bytes} bytes | ${t.role}`);
  }
}

main();
