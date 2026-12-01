#!/usr/bin/env node
/**
 * 슉쇽(ShookShok) Microsoft Store 홍보 그래픽 생성기 (`docs/store/art/`).
 *
 * 브랜드 규약(`docs/brand/README.md` + `docs/prd/10-design-system.md`):
 * - 공식 원형 조리개 아이콘(`docs/brand/official/Shookshok-icon-1024.png`)을 회전·왜곡·색 변경 없이 그대로 사용
 * - 다크 아일랜드(`#111214`~`#1E2028`) 바탕 + 은은한 주황 한 점(`#FF9F0A`) 글로우 + 미세한 광학 링
 * - 가짜 앱 UI·텍스트·타사 요소 금지 (Store 그래픽 정책 준수)
 * - 핵심 심볼을 상단 2/3 안전 영역에 배치 (하단 1/3 Store 오버레이 회피)
 *
 * 생성 파일:
 * - docs/store/art/store-box-2160x2160.png     (1:1 상자 그림)
 * - docs/store/art/store-poster-1440x2160.png  (2:3 포스터 9:16 요청 대응 규격 확인용; 문서에 비율 병기)
 * - docs/store/art/store-hero-3840x2160.png    (16:9 슈퍼 히어로)
 */

import { execFileSync } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const __filename = fileURLToPath(import.meta.url);
const __dirname = path.dirname(__filename);
const ROOT = path.resolve(__dirname, '../../..');

const SRC_ICON = path.join(ROOT, 'docs/brand/official/Shookshok-icon-1024.png');
const OUT_DIR = __dirname;
const MAX_STORE_BYTES = 50 * 1024 * 1024;
const PNG_SIG = Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]);

function inspectPng(filePath) {
  const buf = fs.readFileSync(filePath);
  if (buf.length < 24 || !buf.subarray(0, 8).equals(PNG_SIG)) {
    throw new Error(`유효한 PNG가 아닙니다: ${filePath}`);
  }
  const width = buf.readUInt32BE(16);
  const height = buf.readUInt32BE(20);
  return { width, height, bytes: buf.length };
}

function runMagick(args) {
  execFileSync('magick', args, { stdio: 'pipe' });
}

function buildArt({ filename, width, height, iconSize, centerOffsetY }) {
  const outPath = path.join(OUT_DIR, filename);
  const cx = Math.round(width / 2);
  const cy = Math.round(height / 2 + centerOffsetY);
  const rOuter = Math.round(iconSize * 0.68);
  const rMid = Math.round(iconSize * 0.58);
  const glowSize = Math.round(iconSize * 1.9);

  // 1) 다크 아일랜드 그라데이션 바탕 + 중앙 상단 미세 주황 글로우 + 정밀 조리개 링 + 공식 원형 아이콘
  runMagick([
    '-size',
    `${width}x${height}`,
    'radial-gradient:#1d1f26-#111214',
    // 은은한 주황빛 방사형 글로우 (펜촉 숨구멍 주황 점과 호응)
    '(',
    '-size',
    `${glowSize}x${glowSize}`,
    'radial-gradient:rgba(255,159,10,0.20)-rgba(255,159,10,0.00)',
    ')',
    '-gravity',
    'Center',
    '-geometry',
    `+0${centerOffsetY >= 0 ? `+${centerOffsetY}` : centerOffsetY}`,
    '-composite',
    // 정밀 조리개 링 2겹 (가짜 UI 없이 기하학적 프레임만)
    '-fill',
    'none',
    '-stroke',
    'rgba(255,255,255,0.07)',
    '-strokewidth',
    `${Math.max(2, Math.round(width / 960))}`,
    '-draw',
    `circle ${cx},${cy} ${cx + rOuter},${cy}`,
    '-stroke',
    'rgba(255,159,10,0.22)',
    '-strokewidth',
    `${Math.max(2, Math.round(width / 960))}`,
    '-draw',
    `circle ${cx},${cy} ${cx + rMid},${cy}`,
    // 공식 아이콘 1024 원본 무왜곡 합성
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
    `+0${centerOffsetY >= 0 ? `+${centerOffsetY}` : centerOffsetY}`,
    '-composite',
    '-colorspace',
    'sRGB',
    '-strip',
    `PNG24:${outPath}`,
  ]);

  const info = inspectPng(outPath);
  if (info.width !== width || info.height !== height) {
    throw new Error(`해상도 불일치(${filename}): 기대 ${width}x${height}, 실제 ${info.width}x${info.height}`);
  }
  if (info.bytes >= MAX_STORE_BYTES) {
    throw new Error(`용량 초과(${filename}): ${info.bytes} bytes`);
  }
  console.log(`생성 완료: ${path.relative(ROOT, outPath)} | ${info.width}x${info.height} | ${info.bytes} bytes`);
}

function main() {
  if (!fs.existsSync(SRC_ICON)) {
    throw new Error(`공식 아이콘 원본이 없습니다: ${SRC_ICON}`);
  }
  buildArt({
    filename: 'store-box-2160x2160.png',
    width: 2160,
    height: 2160,
    iconSize: 1024,
    centerOffsetY: -180,
  });
  buildArt({
    filename: 'store-poster-1440x2160.png',
    width: 1440,
    height: 2160,
    iconSize: 820,
    centerOffsetY: -210,
  });
  buildArt({
    filename: 'store-hero-3840x2160.png',
    width: 3840,
    height: 2160,
    iconSize: 960,
    centerOffsetY: -220,
  });
}

main();
