#!/usr/bin/env node
/**
 * 슉쇽 설정창 v4 시안 2x Retina PNG 렌더링 + 글꼴/레이아웃 자동 검증 스크립트.
 */

import { chromium } from '@playwright/test';
import http from 'node:http';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const ROOT = path.resolve(__dirname, '../../..');
const OUT_DIR = path.join(__dirname, 'png');
fs.mkdirSync(OUT_DIR, { recursive: true });

const MIME = {
  '.html': 'text/html; charset=utf-8',
  '.css': 'text/css; charset=utf-8',
  '.js': 'text/javascript; charset=utf-8',
  '.woff2': 'font/woff2',
  '.png': 'image/png',
  '.webp': 'image/webp',
  '.svg': 'image/svg+xml',
  '.json': 'application/json',
};

function startStaticServer() {
  return new Promise((resolve) => {
    const server = http.createServer((req, res) => {
      const cleanUrl = (req.url || '/').split('?')[0];
      const filePath = path.join(ROOT, decodeURIComponent(cleanUrl));
      if (!filePath.startsWith(ROOT) || !fs.existsSync(filePath) || fs.statSync(filePath).isDirectory()) {
        res.writeHead(404);
        res.end('Not found');
        return;
      }
      const ext = path.extname(filePath);
      res.writeHead(200, { 'Content-Type': MIME[ext] || 'application/octet-stream' });
      fs.createReadStream(filePath).pipe(res);
    });
    server.listen(0, '127.0.0.1', () => {
      const addr = server.address();
      resolve({ server, baseUrl: `http://127.0.0.1:${addr.port}` });
    });
  });
}

const MENU_SHOTS = [
  { file: '01-capture.html', out: '01-capture.png', query: '?capture=1' },
  { file: '02-recording.html', out: '02-recording.png', query: '?capture=1' },
  { file: '03-draw-board.html', out: '03-draw-board.png', query: '?capture=1' },
  { file: '04-zoom.html', out: '04-zoom.png', query: '?capture=1' },
  { file: '05-storage.html', out: '05-storage.png', query: '?capture=1' },
  { file: '06-shortcuts.html', out: '06-shortcuts.png', query: '?capture=1' },
  { file: '07-general.html', out: '07-general.png', query: '?capture=1' },
  { file: '08-guide.html', out: '08-guide.png', query: '?capture=1' },
  { file: '09-about.html', out: '09-about.png', query: '?capture=1' },
  // 다크 & 크게 모드 조합
  { file: '02-recording.html', out: 'dark-02-recording.png', query: '?capture=1&theme=dark' },
  { file: '02-recording.html', out: 'large-02-recording.png', query: '?capture=1&fontSize=large' },
  { file: '02-recording.html', out: 'dark-large-02-recording.png', query: '?capture=1&theme=dark&fontSize=large' },
  { file: '03-draw-board.html', out: 'dark-03-draw-board.png', query: '?capture=1&theme=dark' },
  { file: '05-storage.html', out: 'dark-05-storage.png', query: '?capture=1&theme=dark' },
  { file: '07-general.html', out: 'dark-07-general.png', query: '?capture=1&theme=dark' },
  { file: '02-recording.html', out: 'search-overlay.png', query: '?capture=1&search=1' },
];

const FULL_HEIGHT_SHOTS = [
  { file: '01-capture.html', out: 'full-01-capture.png' },
  { file: '02-recording.html', out: 'full-02-recording.png' },
  { file: '03-draw-board.html', out: 'full-03-draw-board.png' },
  { file: '07-general.html', out: 'full-07-general.png' },
];

const RESPONSIVE_CASES = [
  { w: 1060, h: 700, name: '1060x700' },
  { w: 900, h: 600, name: '900x600' },
  { w: 1280, h: 672, name: '1280x672' },
  { w: 560, h: 440, name: '560x440' },
];

async function run() {
  const { server, baseUrl } = await startStaticServer();
  let browser;
  try {
    browser = await chromium.launch();
    const context = await browser.newContext({
      viewport: { width: 1120, height: 760 },
      deviceScaleFactor: 2,
    });
    const page = await context.newPage();
    const errors = [];
    page.on('pageerror', (e) => errors.push(`pageerror: ${e.message}`));

    for (const shot of MENU_SHOTS) {
      const url = `${baseUrl}/docs/mockups/settings-v4/${shot.file}${shot.query}`;
      await page.goto(url, { waitUntil: 'networkidle' });
      const fontReport = await page.evaluate(async () => {
        await document.fonts.ready;
        const loaded = new Set();
        for (const f of document.fonts) {
          if (f.status === 'loaded') loaded.add(f.family.replace(/['"]/g, ''));
        }
        const win = document.querySelector('.ink-settings-win');
        const body = document.querySelector('.ink-page-body');
        return {
          families: [...loaded],
          winOverflow: win ? win.scrollWidth > win.clientWidth + 1 : true,
          bodyOverflowX: body ? body.scrollWidth > body.clientWidth + 1 : true,
          bodyScrollH: body ? body.scrollHeight : 0,
          bodyClientH: body ? body.clientHeight : 0,
        };
      });

      for (const reqFont of ['Freesentation', 'Paperlogy', 'IBM Plex Mono']) {
        if (!fontReport.families.includes(reqFont)) {
          throw new Error(`[${shot.out}] 필수 글꼴 미로드: ${reqFont} (로드됨: ${fontReport.families.join(', ')})`);
        }
      }
      if (fontReport.winOverflow || fontReport.bodyOverflowX) {
        throw new Error(`[${shot.out}] 가로 넘침 감지: winOverflow=${fontReport.winOverflow}, bodyOverflowX=${fontReport.bodyOverflowX}`);
      }

      const winLoc = page.locator('.ink-settings-win');
      await winLoc.screenshot({ path: path.join(OUT_DIR, shot.out) });
      console.log(`✔ ${shot.out} (scrollH=${fontReport.bodyScrollH}/${fontReport.bodyClientH})`);
    }

    // 스크롤이 생기는 4개 페이지의 전체 높이 확장 캡처
    for (const full of FULL_HEIGHT_SHOTS) {
      await page.setViewportSize({ width: 1120, height: 1400 });
      await page.goto(`${baseUrl}/docs/mockups/settings-v4/${full.file}?capture=1`, {
        waitUntil: 'networkidle',
      });
      const fullH = await page.evaluate(async () => {
        await document.fonts.ready;
        const win = document.querySelector('.ink-settings-win');
        const head = document.querySelector('.ink-page-head');
        const body = document.querySelector('.ink-page-body');
        const targetH = Math.ceil((head?.offsetHeight || 64) + (body?.scrollHeight || 700) + 12);
        if (win) win.style.height = `${targetH}px`;
        return targetH;
      });
      await page.setViewportSize({ width: 1120, height: fullH + 40 });
      await page.locator('.ink-settings-win').screenshot({ path: path.join(OUT_DIR, full.out) });
      console.log(`✔ ${full.out} (fullH=${fullH})`);
    }
    await page.setViewportSize({ width: 1120, height: 760 });

    // 4종 창 규격 반응형 검증 (02-recording & 05-storage)
    for (const vp of RESPONSIVE_CASES) {
      await page.setViewportSize({ width: Math.max(vp.w + 40, 600), height: Math.max(vp.h + 40, 480) });
      for (const f of ['02-recording.html', '05-storage.html', '07-general.html']) {
        await page.goto(`${baseUrl}/docs/mockups/settings-v4/${f}?capture=1&winW=${vp.w}&winH=${vp.h}`, {
          waitUntil: 'networkidle',
        });
        const res = await page.evaluate(() => {
          const win = document.querySelector('.ink-settings-win');
          const body = document.querySelector('.ink-page-body');
          return {
            w: win?.clientWidth,
            h: win?.clientHeight,
            overflowX: (body?.scrollWidth || 0) > (body?.clientWidth || 0) + 1,
          };
        });
        if (res.overflowX) {
          throw new Error(`[responsive ${vp.name} ${f}] 가로 넘침 발생`);
        }
      }
      console.log(`✔ 반응형 검증 통과 (${vp.name})`);
    }

    // file:// 직접 열기 호환성 검증
    const fileUrl = `file://${path.join(__dirname, '01-capture.html')}?capture=1`;
    await page.setViewportSize({ width: 1120, height: 760 });
    await page.goto(fileUrl, { waitUntil: 'load' });
    const fileFontOk = await page.evaluate(async () => {
      await document.fonts.ready;
      const loaded = [...document.fonts].filter((f) => f.status === 'loaded').map((f) => f.family.replace(/['"]/g, ''));
      return loaded.includes('Freesentation') && loaded.includes('Paperlogy') && loaded.includes('IBM Plex Mono');
    });
    if (!fileFontOk) {
      throw new Error('file:// 직접 열기에서 로컬 글꼴 로드 실패');
    }
    console.log('✔ file:// 직접 열기 및 로컬 글꼴 로드 검증 통과');

    // Contact Sheet 생성 (9개 기본 메뉴 3x3 그리드)
    const sheetHtml = `<!doctype html><html lang="ko"><head><meta charset="utf-8"><style>
      body { margin: 0; padding: 28px; background: #E5E4DF; font-family: sans-serif; }
      .grid { display: grid; grid-template-columns: repeat(3, 1fr); gap: 20px; width: 1620px; }
      .card { background: #fff; border-radius: 12px; padding: 10px; box-shadow: 0 2px 10px rgba(0,0,0,.08); }
      .card img { width: 100%; display: block; border-radius: 8px; border: 1px solid #e0dfd9; }
      .cap { margin: 8px 4px 2px; font-size: 13px; font-weight: 600; color: #121212; }
    </style></head><body><div class="grid">
      ${[
        ['01-capture.png', '01. 화면 캡처'],
        ['02-recording.png', '02. 화면 녹화'],
        ['03-draw-board.png', '03. 그리기·칠판'],
        ['04-zoom.png', '04. 화면 확대'],
        ['05-storage.png', '05. 저장·파일'],
        ['06-shortcuts.png', '06. 단축키'],
        ['07-general.png', '07. 일반'],
        ['08-guide.png', '08. 사용 가이드'],
        ['09-about.png', '09. 앱 정보'],
      ]
        .map(
          ([img, title]) =>
            `<div class="card"><img src="${baseUrl}/docs/mockups/settings-v4/png/${img}"><div class="cap">${title}</div></div>`,
        )
        .join('')}
    </div></body></html>`;
    await page.setViewportSize({ width: 1676, height: 1200 });
    await page.setContent(sheetHtml, { waitUntil: 'networkidle' });
    await page.locator('.grid').screenshot({ path: path.join(OUT_DIR, 'contact-sheet.png') });
    console.log('✔ contact-sheet.png 생성 완료');

    if (errors.length > 0) {
      throw new Error(`콘솔/페이지 오류 발생:\n${errors.join('\n')}`);
    }
  } finally {
    if (browser) await browser.close();
    server.close();
  }
}

run().catch((err) => {
  console.error(err);
  process.exit(1);
});
