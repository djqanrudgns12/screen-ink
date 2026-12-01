import { chromium } from '../../../node_modules/playwright/index.mjs';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const PNG_DIR = path.join(__dirname, 'png');
fs.mkdirSync(PNG_DIR, { recursive: true });

const SHOTS = [
  { out: '01-capture.png', file: '01-capture.html', query: '?capture=1&os=win', label: '01 화면 캡처' },
  { out: '02-recording.png', file: '02-recording.html', query: '?capture=1&os=win', label: '02 화면 녹화' },
  { out: '03-draw-board.png', file: '03-draw-board.html', query: '?capture=1&os=win', label: '03 그리기·칠판' },
  { out: '03-draw-board-templates.png', file: '03-draw-board.html', query: '?capture=1&os=win', label: '03 그리기·칠판 (칠판 10종)', scrollY: 580 },
  { out: '04-zoom.png', file: '04-zoom.html', query: '?capture=1&os=win', label: '04 화면 확대' },
  { out: '05-clipboard-pin.png', file: '05-clipboard-pin.html', query: '?capture=1&os=win', label: '05 클립보드 붙이기' },
  { out: '06-timer.png', file: '06-timer.html', query: '?capture=1&os=win', label: '06 타이머' },
  { out: '07-storage.png', file: '07-storage.html', query: '?capture=1&os=win', label: '07 파일·저장' },
  { out: '08-shortcuts.png', file: '08-shortcuts.html', query: '?capture=1&os=win', label: '08 단축키' },
  { out: '09-general.png', file: '09-general.html', query: '?capture=1&os=win', label: '09 일반' },
  { out: 'dark-01-capture.png', file: '01-capture.html', query: '?capture=1&theme=dark&os=mac', label: '다크 · 화면 캡처 (macOS)' },
  { out: 'dark-09-general.png', file: '09-general.html', query: '?capture=1&theme=dark&os=mac', label: '다크 · 일반 (macOS)' },
];

const FORBIDDEN_TONE_RE = /(해요|돼요|아요|어요|예요|합니다|습니다|세요)(?=[.,·\s)]|$)/g;

const browser = await chromium.launch({ headless: true });
const context = await browser.newContext({ viewport: { width: 980, height: 680 }, deviceScaleFactor: 2 });
const page = await context.newPage();

const consoleErrors = [];
const pageErrors = [];
const brokenImages = [];
const overflowFailures = [];
const sidebarOverflowFailures = [];
const toneViolations = [];
const fontRecords = new Set();
const amberCounts = [];
const regressionFailures = [];

page.on('console', (msg) => {
  if (msg.type() === 'error') consoleErrors.push(msg.text());
});
page.on('pageerror', (err) => pageErrors.push(String(err)));

for (const shot of SHOTS) {
  const url = pathToFileURL(path.join(__dirname, shot.file)).href + shot.query;
  await page.setViewportSize({ width: 980, height: 680 });
  await page.goto(url, { waitUntil: 'load' });
  await page.evaluate(async (sy) => {
    const bodyEl = document.querySelector('.ink-page-body');
    if (bodyEl && sy) bodyEl.scrollTop = sy;
    await document.fonts.ready;
  }, shot.scrollY || 0);

  const metrics = await page.evaluate(() => {
    const fonts = [];
    for (const f of document.fonts) {
      if (f.status === 'loaded') fonts.push(`${f.family}:${f.weight}`);
    }
    const sidebar = document.querySelector('.ink-sidebar');
    const navOverflow = sidebar ? sidebar.scrollHeight - sidebar.clientHeight : 0;

    const bodyEl = document.querySelector('.ink-page-body');
    const pageInner = document.querySelector('.ink-page-inner');
    const hOverflow = bodyEl ? bodyEl.scrollWidth - bodyEl.clientWidth : 0;
    const innerOverflow = pageInner ? pageInner.scrollWidth - pageInner.clientWidth : 0;

    const imgs = Array.from(document.querySelectorAll('img')).map((img) => ({
      src: img.getAttribute('src'),
      ok: img.complete && img.naturalWidth > 0,
    }));

    const pageEl = document.querySelector('.ink-page');
    const pageText = pageEl ? pageEl.innerText : '';

    // 주황 잉크 사용 요소 수 점검 (사이드바 활성 아이콘 + 선택 타일 + 주의 상태)
    const accentCount = document.querySelectorAll(
      '.ink-nav[data-active="true"], .ink-board-tile.is-selected, .ink-cursor-tile.is-selected, .ink-pin-theme-card.is-selected, .ink-face-card.is-selected, .ink-status-dot.attn'
    ).length;

    const resetBtnCount = document.querySelectorAll('.ink-group-reset-btn').length;
    const titleDotCount = document.querySelectorAll('.ink-row-title-line .ink-status-dot').length;
    const monoKoLeak = Array.from(document.querySelectorAll('.ink-row-sub.ink-mono')).some((el) =>
      /저장 예시/.test(el.textContent || '')
    );

    return {
      fonts: Array.from(new Set(fonts)),
      navOverflow,
      hOverflow,
      innerOverflow,
      brokenImgs: imgs.filter((i) => !i.ok),
      pageText,
      accentCount,
      resetBtnCount,
      titleDotCount,
      monoKoLeak,
    };
  });

  metrics.fonts.forEach((f) => fontRecords.add(f));
  if (metrics.navOverflow > 2) sidebarOverflowFailures.push(`${shot.out}: ${metrics.navOverflow}px`);
  if (metrics.hOverflow > 1 || metrics.innerOverflow > 1) {
    overflowFailures.push(`${shot.out}@980x680: h=${metrics.hOverflow}, inner=${metrics.innerOverflow}`);
  }
  if (metrics.brokenImgs.length > 0) brokenImages.push(`${shot.out}: ${JSON.stringify(metrics.brokenImgs)}`);
  amberCounts.push(`${shot.out}:${metrics.accentCount}`);

  if (shot.out === '04-zoom.png' && !metrics.pageText.includes('텍스트 선명도 보정')) {
    regressionFailures.push('04-zoom: missing 텍스트 선명도 보정');
  }
  if (shot.out === '08-shortcuts.png' && metrics.resetBtnCount < 3) {
    regressionFailures.push(`08-shortcuts: expected >=3 .ink-group-reset-btn, got ${metrics.resetBtnCount}`);
  }
  if ((shot.out === '09-general.png' || shot.out === 'dark-09-general.png') && metrics.titleDotCount > 0) {
    regressionFailures.push(`${shot.out}: duplicate title status dots found (${metrics.titleDotCount})`);
  }
  if (shot.out === '07-storage.png' && metrics.monoKoLeak) {
    regressionFailures.push('07-storage: Korean prefix leaked into .ink-row-sub.ink-mono');
  }

  const matches = metrics.pageText.match(FORBIDDEN_TONE_RE);
  if (matches && matches.length > 0) {
    toneViolations.push(`${shot.out}: ${matches.join(', ')}`);
  }

  await page.screenshot({ path: path.join(PNG_DIR, shot.out) });
}

// 5개 뷰포트 반응형 가로 오버플로 점검
const VIEWPORTS = [
  { width: 980, height: 680 },
  { width: 900, height: 600 },
  { width: 1060, height: 700 },
  { width: 720, height: 520 },
  { width: 560, height: 440 },
];
const RESP_TARGETS = ['01-capture.html', '03-draw-board.html', '04-zoom.html', '06-timer.html', '08-shortcuts.html', '09-general.html'];
for (const file of RESP_TARGETS) {
  for (const vp of VIEWPORTS) {
    await page.setViewportSize(vp);
    await page.goto(pathToFileURL(path.join(__dirname, file)).href + '?capture=1', { waitUntil: 'load' });
    await page.evaluate(() => document.fonts.ready);
    const ov = await page.evaluate(() => {
      const bodyEl = document.querySelector('.ink-page-body');
      const inner = document.querySelector('.ink-page-inner');
      return {
        h: bodyEl ? bodyEl.scrollWidth - bodyEl.clientWidth : 0,
        inner: inner ? inner.scrollWidth - inner.clientWidth : 0,
      };
    });
    if (ov.h > 1 || ov.inner > 1) {
      overflowFailures.push(`${file}@${vp.width}x${vp.height}: h=${ov.h}, inner=${ov.inner}`);
    }
  }
}

// 3×3 컨택트 시트 생성 (contact-sheet-v6.png)
const sheetCards = SHOTS.filter((s) =>
  [
    '01-capture.png',
    '02-recording.png',
    '03-draw-board.png',
    '04-zoom.png',
    '05-clipboard-pin.png',
    '06-timer.png',
    '07-storage.png',
    '08-shortcuts.png',
    '09-general.png',
  ].includes(s.out)
);

const sheetHtml = `<!DOCTYPE html>
<html lang="ko"><head><meta charset="UTF-8"><style>
  body { margin: 0; padding: 28px; background: #E7E7E2; font-family: 'Freesentation', sans-serif; color: #141416; }
  h1 { margin: 0 0 18px; font-size: 20px; font-weight: 700; letter-spacing: -0.02em; }
  .grid { display: grid; grid-template-columns: repeat(3, 1fr); gap: 18px; }
  .card { background: #FFFFFF; border-radius: 12px; padding: 10px; border: 1px solid rgba(15,23,42,0.10); box-shadow: 0 4px 14px rgba(15,23,42,0.08); }
  .card img { width: 100%; display: block; border-radius: 8px; border: 1px solid rgba(15,23,42,0.08); }
  .cap { margin-top: 8px; font-size: 13px; font-weight: 600; color: #2A2A2E; }
</style></head><body>
  <h1>슉쇽(ShookShok) 설정창 v6.1 · Studio Craft — 9개 탭 전체 계획 시안</h1>
  <div class="grid">
    ${sheetCards
      .map((c) => {
        const b64 = fs.readFileSync(path.join(PNG_DIR, c.out)).toString('base64');
        return `<div class="card"><img src="data:image/png;base64,${b64}" alt="${c.label}"/><div class="cap">${c.label}</div></div>`;
      })
      .join('')}
  </div>
</body></html>`;

await page.setViewportSize({ width: 1680, height: 1240 });
await page.setContent(sheetHtml, { waitUntil: 'load' });
await page.evaluate(() => document.fonts.ready);
await page.screenshot({ path: path.join(PNG_DIR, 'contact-sheet-v6.png'), fullPage: true });

await browser.close();

console.log('=== v6.1 Mockup Verification Report ===');
console.log('Loaded Fonts:', Array.from(fontRecords).sort().join(', '));
console.log('Console Errors:', consoleErrors.length, consoleErrors);
console.log('Page Errors:', pageErrors.length, pageErrors);
console.log('Broken Images:', brokenImages.length, brokenImages);
console.log('Sidebar Overflow Issues:', sidebarOverflowFailures.length, sidebarOverflowFailures);
console.log('Viewport Overflow Issues (5 viewports × 6 tabs):', overflowFailures.length, overflowFailures);
console.log('Tone Violations (요/합니다/세요):', toneViolations.length, toneViolations);
console.log('v6.1 Regression Assertions:', regressionFailures.length, regressionFailures);
console.log('Accent Counts:', amberCounts.join(' | '));

if (
  consoleErrors.length > 0 ||
  pageErrors.length > 0 ||
  brokenImages.length > 0 ||
  sidebarOverflowFailures.length > 0 ||
  overflowFailures.length > 0 ||
  toneViolations.length > 0 ||
  regressionFailures.length > 0
) {
  process.exitCode = 1;
}
