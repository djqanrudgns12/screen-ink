import { chromium } from '../../../node_modules/playwright/index.mjs';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const PNG_DIR = path.join(__dirname, 'png');
fs.mkdirSync(PNG_DIR, { recursive: true });

const LIGHT_VIEWS = [
  { out: '01-capture.png', file: '01-capture.html', query: '?capture=1', label: '01 화면 캡처' },
  { out: '02-recording.png', file: '02-recording.html', query: '?capture=1', label: '02 화면 녹화' },
  { out: '03-draw-board.png', file: '03-draw-board.html', query: '?capture=1', label: '03 그리기·칠판' },
  { out: '04-zoom.png', file: '04-zoom.html', query: '?capture=1', label: '04 화면 확대' },
  { out: '05-clipboard-pin.png', file: '05-clipboard-pin.html', query: '?capture=1', label: '05 클립보드 붙이기' },
  { out: '06-timer.png', file: '06-timer.html', query: '?capture=1', label: '06 타이머' },
  { out: '07-storage.png', file: '07-storage.html', query: '?capture=1', label: '07 파일·저장' },
  { out: '08-shortcuts.png', file: '08-shortcuts.html', query: '?capture=1', label: '08 단축키' },
  { out: '09-general.png', file: '09-general.html', query: '?capture=1', label: '09 일반' },
  { out: '10-guide.png', file: '10-guide.html', query: '?capture=1', label: '10 사용 설명서' },
  { out: '11-about.png', file: '11-about.html', query: '?capture=1', label: '11 정보' },
];

const EXTRA_VIEWS = [
  { out: '10-guide-detail-capture.png', file: '10-guide.html', query: '?capture=1&detail=capture', label: '10 상세 · 캡처' },
  { out: '10-guide-detail-pin.png', file: '10-guide.html', query: '?capture=1&detail=pin', label: '10 상세 · 붙이기' },
  { out: 'dark-02-recording.png', file: '02-recording.html', query: '?capture=1&theme=dark', label: '다크 · 녹화' },
  { out: 'dark-05-clipboard-pin.png', file: '05-clipboard-pin.html', query: '?capture=1&theme=dark', label: '다크 · 붙이기' },
  { out: 'dark-06-timer.png', file: '06-timer.html', query: '?capture=1&theme=dark', label: '다크 · 타이머' },
  { out: 'dark-10-guide-detail.png', file: '10-guide.html', query: '?capture=1&theme=dark&detail=timer', label: '다크 · 타이머 설명서' },
  { out: 'large-01-capture.png', file: '01-capture.html', query: '?capture=1&fontSize=large', label: '큰 글씨(+2px) · 캡처' },
  { out: 'large-07-storage.png', file: '07-storage.html', query: '?capture=1&fontSize=large', label: '큰 글씨(+2px) · 저장' },
  { out: 'win-05-clipboard-pin.png', file: '05-clipboard-pin.html', query: '?capture=1&os=windows', label: 'Windows · 붙이기+맨위', scrollY: 360 },
  { out: '03-draw-board-templates.png', file: '03-draw-board.html', query: '?capture=1', label: '03 칠판 10종 피커', scrollY: 540 },
  { out: 'search-overlay.png', file: '01-capture.html', query: '?capture=1&search=1', label: '통합 검색 ⌘K' },
];

const ALL_SHOTS = [...LIGHT_VIEWS, ...EXTRA_VIEWS];

const browser = await chromium.launch({ headless: true });
const consoleErrors = [];
const pageErrors = [];
const overflowFailures = [];
const sidebarScrollIssues = [];
const brokenImages = [];
const amberCounts = [];

const context = await browser.newContext({ viewport: { width: 980, height: 680 }, deviceScaleFactor: 2 });
const page = await context.newPage();

page.on('console', (msg) => {
  if (msg.type() === 'error') consoleErrors.push(msg.text());
});
page.on('pageerror', (err) => pageErrors.push(String(err)));

for (const shot of ALL_SHOTS) {
  const url = pathToFileURL(path.join(__dirname, shot.file)).href + shot.query;
  await page.setViewportSize({ width: 980, height: 680 });
  await page.goto(url, { waitUntil: 'load' });
  await page.evaluate((sy) => {
    const bodyEl = document.querySelector('.ink-page-body');
    if (bodyEl && sy) bodyEl.scrollTop = sy;
    return document.fonts.ready;
  }, shot.scrollY || 0);

  const metrics = await page.evaluate(() => {
    const fonts = [];
    for (const f of document.fonts) {
      if (f.status === 'loaded') fonts.push(f.family);
    }
    const navScroll = document.querySelector('.ink-nav-scroll');
    const navOverflow = navScroll ? navScroll.scrollHeight - navScroll.clientHeight : 0;

    const pageInner = document.querySelector('.ink-page-inner');
    const bodyEl = document.querySelector('.ink-page-body');
    const hOverflow = bodyEl ? bodyEl.scrollWidth - bodyEl.clientWidth : 0;

    const imgs = Array.from(document.querySelectorAll('img')).map((img) => ({
      src: img.getAttribute('src'),
      ok: img.complete && img.naturalWidth > 0,
    }));

    // 주황 잉크(#FF9F0A / #D97706 / accent) 사용 요소 점검: 사이드바 활성 아이콘 + 선택 피커 + 미리보기 경로 등 절제 여부
    const accentEls = document.querySelectorAll(
      '[data-selected="true"], .ink-preview-path, .ink-shortcut-dot, .ink-conflict-banner'
    ).length;

    return {
      fonts: Array.from(new Set(fonts)),
      navOverflow,
      hOverflow,
      brokenImgs: imgs.filter((i) => !i.ok),
      accentEls,
      innerOverflow: pageInner ? pageInner.scrollWidth - pageInner.clientWidth : 0,
    };
  });

  if (metrics.navOverflow > 2) sidebarScrollIssues.push(`${shot.out}: navOverflow=${metrics.navOverflow}px`);
  if (metrics.hOverflow > 1 || metrics.innerOverflow > 1) overflowFailures.push(`${shot.out}@980x680: h=${metrics.hOverflow}, inner=${metrics.innerOverflow}`);
  if (metrics.brokenImgs.length > 0) brokenImages.push(`${shot.out}: ${JSON.stringify(metrics.brokenImgs)}`);
  amberCounts.push(`${shot.out}:${metrics.accentEls}`);

  await page.screenshot({ path: path.join(PNG_DIR, shot.out) });
}

// 추가 4개 뷰포트 반응형·가로 오버플로 검증 (대표 4개 화면 × 4 뷰포트)
const VIEWPORTS = [
  { width: 980, height: 680 },
  { width: 900, height: 600 },
  { width: 1060, height: 700 },
  { width: 560, height: 440 },
];
const RESP_TARGETS = ['03-draw-board.html', '05-clipboard-pin.html', '06-timer.html', '10-guide.html'];
for (const file of RESP_TARGETS) {
  for (const vp of VIEWPORTS) {
    await page.setViewportSize(vp);
    await page.goto(pathToFileURL(path.join(__dirname, file)).href + '?capture=1', { waitUntil: 'load' });
    await page.evaluate(() => document.fonts.ready);
    const ov = await page.evaluate(() => {
      const bodyEl = document.querySelector('.ink-page-body');
      const rootOv = document.documentElement.scrollWidth - document.documentElement.clientWidth;
      const bodyOv = bodyEl ? bodyEl.scrollWidth - bodyEl.clientWidth : 0;
      return { rootOv, bodyOv };
    });
    if (ov.rootOv > 1 || ov.bodyOv > 1) {
      overflowFailures.push(`${file}@${vp.width}x${vp.height}: root=${ov.rootOv}, body=${ov.bodyOv}`);
    }
  }
}

// Contact Sheet (11 라이트 뷰 + 주요 5 변형 = 16컷 4x4) 생성
const SHEET_SHOTS = [
  ...LIGHT_VIEWS,
  EXTRA_VIEWS[0], // guide detail capture
  EXTRA_VIEWS[4], // dark timer
  EXTRA_VIEWS[6], // large font capture
  EXTRA_VIEWS[8], // windows pin+topmost
  EXTRA_VIEWS[9], // search overlay
];

const sheetCards = SHEET_SHOTS.map((s) => {
  const b64 = fs.readFileSync(path.join(PNG_DIR, s.out)).toString('base64');
  return `<div class="cell"><div class="cap">${s.label}</div><img src="data:image/png;base64,${b64}" alt=""/></div>`;
}).join('');

await page.setViewportSize({ width: 1920, height: 1400 });
await page.setContent(`<!DOCTYPE html><html lang="ko"><head><meta charset="utf-8"><style>
  *{box-sizing:border-box;margin:0;padding:0}
  body{background:#18191D;color:#F7F8FA;font-family:-apple-system,sans-serif;padding:24px}
  h1{font-size:18px;font-weight:600;margin-bottom:14px}
  .grid{display:grid;grid-template-columns:repeat(4,1fr);gap:16px}
  .cell{background:#232429;border:1px solid rgba(255,255,255,0.1);border-radius:10px;overflow:hidden}
  .cap{padding:7px 10px;font-size:12px;font-weight:600;color:#D0D4DC;border-bottom:1px solid rgba(255,255,255,0.08)}
  img{width:100%;display:block}
</style></head><body><h1>슉쇽 설정창 &amp; 사용 설명서 v5 — 16컷 한눈에 (2× Retina)</h1><div class="grid">${sheetCards}</div></body></html>`, { waitUntil: 'load' });
await page.screenshot({ path: path.join(PNG_DIR, 'contact-sheet.png'), fullPage: true });

const loadedFonts = await page.evaluate(async () => {
  return null;
});

// 1개 페이지에서 실제 로드된 폰트 목록 최종 확인
await page.setViewportSize({ width: 980, height: 680 });
await page.goto(pathToFileURL(path.join(__dirname, '01-capture.html')).href + '?capture=1', { waitUntil: 'load' });
await page.evaluate(() => document.fonts.ready);
const fontCheck = await page.evaluate(() => {
  const set = new Set();
  for (const f of document.fonts) {
    if (f.status === 'loaded') set.add(f.family);
  }
  return Array.from(set);
});

await browser.close();

console.log(`Rendered ${ALL_SHOTS.length} PNGs + contact-sheet.png in ${PNG_DIR}`);
console.log('Loaded fonts:', fontCheck);
console.log('Console errors:', consoleErrors.length, consoleErrors);
console.log('Page errors:', pageErrors.length, pageErrors);
console.log('Sidebar scroll overflow issues:', sidebarScrollIssues.length, sidebarScrollIssues);
console.log('Horizontal overflow failures:', overflowFailures.length, overflowFailures);
console.log('Broken images:', brokenImages.length, brokenImages);
console.log('Amber budget per screen:', amberCounts.join(', '));

if (consoleErrors.length || pageErrors.length || overflowFailures.length || brokenImages.length) {
  process.exit(1);
}
