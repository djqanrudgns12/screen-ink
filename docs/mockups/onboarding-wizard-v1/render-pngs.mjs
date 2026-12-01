import { chromium } from '../../../node_modules/playwright/index.mjs';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const PNG_DIR = path.join(__dirname, 'png');
fs.mkdirSync(PNG_DIR, { recursive: true });

const SHOTS = [
  { out: '01-welcome.png', query: '?capture=1&step=0&theme=light&os=win', label: '01 반가워요 · 스튜디오 셋업' },
  { out: '02-capture-record.png', query: '?capture=1&step=1&theme=light&os=win', label: '02 스마트 캡처 & 화면 녹화' },
  { out: '03-teach-stage.png', query: '?capture=1&step=2&theme=light&os=win&tab=1', label: '03 그리기 · 10종 칠판 · 확대' },
  { out: '04-studio-tools.png', query: '?capture=1&step=3&theme=light&os=win', label: '04 교실 타이머 & 클립보드 붙이기' },
  { out: '05-shortcuts.png', query: '?capture=1&step=4&theme=light&os=win&conflict=1', label: '05 단축키 & 충돌 해결' },
  { out: '06-ready.png', query: '?capture=1&step=5&theme=light&os=win', label: '06 준비 끝 · 첫 캡처 체험' },
  { out: 'dark-01-welcome.png', query: '?capture=1&step=0&theme=dark&os=mac', label: '다크 · macOS 시작 카드' },
  { out: 'dark-04-studio-tools.png', query: '?capture=1&step=3&theme=dark&os=win', label: '다크 · 타이머 & 붙이기' },
  { out: 'dark-05-shortcuts.png', query: '?capture=1&step=4&theme=dark&os=win&conflict=1', label: '다크 · 단축키 충돌 배너' },
  { out: 'mac-06-ready.png', query: '?capture=1&step=5&theme=light&os=mac', label: 'macOS · 권한 점검 & 체험' },
  { out: 'large-02-capture.png', query: '?capture=1&step=1&theme=light&os=win&font=large', label: '큰 글씨(+2px) · 캡처 카드', allowPanelScroll: true },
];

const browser = await chromium.launch({ headless: true });
const context = await browser.newContext({ viewport: { width: 1040, height: 700 }, deviceScaleFactor: 2 });
const page = await context.newPage();

const consoleErrors = [];
const pageErrors = [];
const brokenImages = [];
const horizontalOverflows = [];
const verticalClips = [];

page.on('console', (msg) => {
  if (msg.type() === 'error') consoleErrors.push(msg.text());
});
page.on('pageerror', (err) => pageErrors.push(String(err)));

const baseUrl = pathToFileURL(path.join(__dirname, 'index.html')).href;

for (const shot of SHOTS) {
  await page.setViewportSize({ width: 1040, height: 700 });
  await page.goto(baseUrl + shot.query, { waitUntil: 'load' });
  await page.evaluate(() => document.fonts.ready);
  await page.waitForTimeout(120);

  const metrics = await page.evaluate(() => {
    const fonts = [];
    for (const f of document.fonts) {
      if (f.status === 'loaded') fonts.push(f.family);
    }
    const imgs = Array.from(document.querySelectorAll('img')).map((img) => ({
      src: img.getAttribute('src'),
      ok: img.complete && img.naturalWidth > 0,
    }));
    const win = document.querySelector('#wizard-window');
    const stage = document.querySelector('.wiz-stage');
    const panel = document.querySelector('.wiz-panel');
    return {
      fonts: Array.from(new Set(fonts)),
      brokenImgs: imgs.filter((i) => !i.ok),
      rootH: document.documentElement.scrollWidth - document.documentElement.clientWidth,
      winH: win ? win.scrollWidth - win.clientWidth : 0,
      stageV: stage ? stage.scrollHeight - stage.clientHeight : 0,
      panelV: panel ? panel.scrollHeight - panel.clientHeight : 0,
    };
  });

  if (metrics.brokenImgs.length > 0) {
    brokenImages.push(`${shot.out}: ${JSON.stringify(metrics.brokenImgs)}`);
  }
  if (metrics.rootH > 1 || metrics.winH > 1) {
    horizontalOverflows.push(`${shot.out}: root=${metrics.rootH}, win=${metrics.winH}`);
  }
  if (metrics.stageV > 2 || (!shot.allowPanelScroll && metrics.panelV > 2)) {
    verticalClips.push(`${shot.out}: stageV=${metrics.stageV}px, panelV=${metrics.panelV}px`);
  }

  await page.screenshot({ path: path.join(PNG_DIR, shot.out) });
}

// Contact Sheet (주요 8컷 4×2)
const SHEET_SHOTS = [
  SHOTS[0],
  SHOTS[1],
  SHOTS[2],
  SHOTS[3],
  SHOTS[4],
  SHOTS[5],
  SHOTS[7],
  SHOTS[9],
];

const sheetCards = SHEET_SHOTS.map((s) => {
  const b64 = fs.readFileSync(path.join(PNG_DIR, s.out)).toString('base64');
  return `<div class="cell"><div class="cap">${s.label}</div><img src="data:image/png;base64,${b64}" alt=""/></div>`;
}).join('');

await page.setViewportSize({ width: 1920, height: 820 });
await page.setContent(`<!DOCTYPE html><html lang="ko"><head><meta charset="utf-8"><style>
  *{box-sizing:border-box;margin:0;padding:0}
  body{background:#16171B;color:#F7F8FA;font-family:'Freesentation',-apple-system,sans-serif;padding:22px}
  h1{font-size:18px;font-weight:600;margin-bottom:14px}
  .grid{display:grid;grid-template-columns:repeat(4,1fr);gap:14px}
  .cell{background:#232429;border:1px solid rgba(255,255,255,0.1);border-radius:10px;overflow:hidden}
  .cap{padding:7px 10px;font-size:12px;font-weight:600;color:#D0D4DC;border-bottom:1px solid rgba(255,255,255,0.08)}
  img{width:100%;display:block}
</style></head><body><h1>슉쇽 시작 마법사(First-Run Wizard v1) — 960×620 스플릿 위자드 8컷 한눈에 (2× Retina)</h1><div class="grid">${sheetCards}</div></body></html>`, { waitUntil: 'load' });
await page.screenshot({ path: path.join(PNG_DIR, 'contact-sheet.png'), fullPage: true });

await page.setViewportSize({ width: 1040, height: 700 });
await page.goto(baseUrl + SHOTS[0].query, { waitUntil: 'load' });
await page.evaluate(() => document.fonts.ready);
const loadedFonts = await page.evaluate(() => {
  const set = new Set();
  for (const f of document.fonts) {
    if (f.status === 'loaded') set.add(f.family);
  }
  return Array.from(set);
});

await browser.close();

console.log(`Rendered ${SHOTS.length} PNGs + contact-sheet.png in ${PNG_DIR}`);
console.log('Loaded fonts:', loadedFonts);
console.log('Console errors:', consoleErrors.length, consoleErrors);
console.log('Page errors:', pageErrors.length, pageErrors);
console.log('Broken images:', brokenImages.length, brokenImages);
console.log('Horizontal overflow failures:', horizontalOverflows.length, horizontalOverflows);
console.log('Vertical clip failures (normal 960x620):', verticalClips.length, verticalClips);

if (consoleErrors.length || pageErrors.length || brokenImages.length || horizontalOverflows.length || verticalClips.length) {
  process.exit(1);
}
