#!/usr/bin/env node
/**
 * R-CAP-31 Playwright G2 픽셀 무결성(4-quad 분수 DPI 이음새 0 px · forced-colors) + IslandHost ResizeObserver 검증.
 *
 * - Vite 미리보기(`?qa=capture-sync`)를 자체 포트로 띄우고, 종료 시 Vite·Playwright 브라우저를 반드시 정리한다.
 * - deviceScaleFactor ∈ {1, 1.25, 1.5, 1.75, 2} × forcedColors ∈ {'none', 'active'} 매트릭스 전체를 검사한다.
 */

import { chromium } from '@playwright/test';
import { spawn } from 'node:child_process';
import { createServer } from 'node:net';
import { existsSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { inflateSync } from 'node:zlib';

const __dirname = dirname(fileURLToPath(import.meta.url));
const ROOT = resolve(__dirname, '..');
const UI_PKG_DIR = join(ROOT, 'packages', 'ink-ui');
const VITE_BIN = join(ROOT, 'node_modules', 'vite', 'bin', 'vite.js');

const DPRS = [1, 1.25, 1.5, 1.75, 2];
const FORCED_COLORS = ['none', 'active'];
const VIEWPORT = { width: 960, height: 640 };

async function findFreePort() {
  return new Promise((res, rej) => {
    const srv = createServer();
    srv.unref();
    srv.on('error', rej);
    srv.listen(0, '127.0.0.1', () => {
      const addr = srv.address();
      const port = typeof addr === 'object' && addr ? addr.port : 5193;
      srv.close(() => res(port));
    });
  });
}

async function waitForHttp(url, timeoutMs = 25000) {
  const start = Date.now();
  while (Date.now() - start < timeoutMs) {
    try {
      const r = await fetch(url);
      if (r.ok) return;
    } catch {
      // 기동 대기
    }
    await new Promise((r) => setTimeout(r, 120));
  }
  throw new Error(`Vite 서버 응답 시간 초과: ${url}`);
}

function startViteServer(port) {
  const child = spawn(process.execPath, [VITE_BIN, '--host', '127.0.0.1', '--port', String(port), '--strictPort'], {
    cwd: UI_PKG_DIR,
    stdio: ['ignore', 'pipe', 'pipe'],
    env: { ...process.env, BROWSER: 'none' },
  });
  let logs = '';
  child.stdout?.on('data', (d) => {
    logs += d.toString();
  });
  child.stderr?.on('data', (d) => {
    logs += d.toString();
  });
  return {
    getLogs: () => logs,
    stop: async () => {
      if (child.exitCode !== null || child.killed) return;
      child.kill('SIGTERM');
      await new Promise((r) => {
        const t = setTimeout(() => {
          try {
            child.kill('SIGKILL');
          } catch {
            // 무시
          }
          r();
        }, 3000);
        child.once('exit', () => {
          clearTimeout(t);
          r();
        });
      });
    },
  };
}

/**
 * 순수 Node PNG RGBA 디코더 (8-bit RGB/RGBA, 필터 0~4).
 * @param {Buffer} buf
 * @returns {{ width: number, height: number, data: Uint8Array }}
 */
function decodePngRgba(buf) {
  const sig = [137, 80, 78, 71, 13, 10, 26, 10];
  for (let i = 0; i < 8; i++) {
    if (buf[i] !== sig[i]) throw new Error('유효한 PNG 시그니처가 아님');
  }
  let offset = 8;
  let width = 0;
  let height = 0;
  let bitDepth = 0;
  let colorType = 0;
  const idatChunks = [];
  while (offset + 8 <= buf.length) {
    const len = buf.readUInt32BE(offset);
    const type = buf.subarray(offset + 4, offset + 8).toString('ascii');
    const dataStart = offset + 8;
    const dataEnd = dataStart + len;
    if (type === 'IHDR') {
      width = buf.readUInt32BE(dataStart);
      height = buf.readUInt32BE(dataStart + 4);
      bitDepth = buf[dataStart + 8];
      colorType = buf[dataStart + 9];
    } else if (type === 'IDAT') {
      idatChunks.push(buf.subarray(dataStart, dataEnd));
    } else if (type === 'IEND') {
      break;
    }
    offset = dataEnd + 4;
  }
  if (bitDepth !== 8 || (colorType !== 2 && colorType !== 6)) {
    throw new Error(`지원하지 않는 PNG 형식: bitDepth=${bitDepth}, colorType=${colorType}`);
  }
  const bpp = colorType === 6 ? 4 : 3;
  const stride = width * bpp;
  const raw = inflateSync(Buffer.concat(idatChunks));
  const out = new Uint8Array(width * height * 4);
  const paeth = (a, b, c) => {
    const p = a + b - c;
    const pa = Math.abs(p - a);
    const pb = Math.abs(p - b);
    const pc = Math.abs(p - c);
    if (pa <= pb && pa <= pc) return a;
    return pb <= pc ? b : c;
  };
  let prev = new Uint8Array(stride);
  let rowBuf = new Uint8Array(stride);
  for (let y = 0; y < height; y++) {
    const inStart = y * (stride + 1);
    const filter = raw[inStart];
    for (let i = 0; i < stride; i++) {
      const xVal = raw[inStart + 1 + i];
      const a = i >= bpp ? rowBuf[i - bpp] : 0;
      const b = prev[i];
      const c = i >= bpp ? prev[i - bpp] : 0;
      if (filter === 0) rowBuf[i] = xVal;
      else if (filter === 1) rowBuf[i] = (xVal + a) & 0xff;
      else if (filter === 2) rowBuf[i] = (xVal + b) & 0xff;
      else if (filter === 3) rowBuf[i] = (xVal + ((a + b) >> 1)) & 0xff;
      else if (filter === 4) rowBuf[i] = (xVal + paeth(a, b, c)) & 0xff;
      else throw new Error(`알 수 없는 PNG 필터: ${filter}`);
    }
    for (let x = 0; x < width; x++) {
      const src = x * bpp;
      const dst = (y * width + x) * 4;
      out[dst] = rowBuf[src];
      out[dst + 1] = rowBuf[src + 1];
      out[dst + 2] = rowBuf[src + 2];
      out[dst + 3] = bpp === 4 ? rowBuf[src + 3] : 255;
    }
    const tmp = prev;
    prev = rowBuf;
    rowBuf = tmp;
  }
  return { width, height, data: out };
}

function getPx(img, px, py) {
  const x = Math.max(0, Math.min(img.width - 1, px | 0));
  const y = Math.max(0, Math.min(img.height - 1, py | 0));
  const i = (y * img.width + x) * 4;
  return [img.data[i], img.data[i + 1], img.data[i + 2]];
}

function rgbDist(a, b) {
  return Math.max(Math.abs(a[0] - b[0]), Math.abs(a[1] - b[1]), Math.abs(a[2] - b[2]));
}

function buildCases(dpr) {
  return [
    {
      name: 'f1-region-picking-int',
      props: { x: 160, y: 120, width: 320, height: 200, state: 'picking', variant: 'region', scrim: true },
    },
    {
      name: 'f1-region-confirmed-fractional',
      props: { x: 123 / dpr, y: 77 / dpr, width: 333 / dpr, height: 221 / dpr, state: 'confirmed', variant: 'region', scrim: true },
    },
    {
      name: 'f2-window-picking',
      props: { x: 180, y: 110, width: 360, height: 240, state: 'picking', variant: 'window', scrim: true },
    },
    {
      name: 'f3-recording-aligned',
      props: { x: 150, y: 100, width: 340, height: 210, state: 'recording', variant: 'region', aligned: true, scrim: true },
    },
    {
      name: 'afterimage-no-scrim',
      props: { x: 200, y: 140, width: 280, height: 180, state: 'afterimage', variant: 'region', scrim: false },
    },
    {
      name: 'multi-monitor-clipped-left',
      props: {
        x: 0,
        y: 90,
        width: 260,
        height: 180,
        state: 'confirmed',
        variant: 'region',
        scrim: true,
        edges: { top: true, right: true, bottom: true, left: false },
        corners: { tl: false, tr: true, bl: false, br: true },
      },
    },
  ];
}

function assertCasePixels({ img, dpr, forcedColors, c }) {
  const p = c.props;
  const qL = Math.max(0, p.x);
  const qT = Math.max(0, p.y);
  const qR = Math.max(qL, p.x + p.width);
  const qB = Math.max(qT, p.y + p.height);

  // 선택 영역 안쪽(테두리·핸들 안쪽 16 CSS px 이상) 순수 배경 확인
  const holeCx = Math.round(((qL + qR) / 2) * dpr);
  const holeCy = Math.round(((qT + qB) / 2) * dpr);
  const holeRgb = getPx(img, holeCx, holeCy);

  if (!p.scrim) {
    // afterimage(scrim=false): 바깥 영역도 holeRgb와 같아야 한다
    const outRgb = getPx(img, Math.round(20 * dpr), Math.round(20 * dpr));
    if (rgbDist(outRgb, holeRgb) > 2) {
      throw new Error(`[G2 FAIL] ${c.name} dpr=${dpr} forced=${forcedColors}: scrim=false인데 바깥(${outRgb}) != 안쪽(${holeRgb})`);
    }
    return { holeRgb, refScrim: holeRgb, seamsChecked: 0 };
  }

  // 기준 스크림 색 (모든 테두리·꺾쇠에서 충분히 떨어진 상단 왼쪽 모서리)
  const refScrim = getPx(img, Math.round(12 * dpr), Math.round(12 * dpr));
  if (rgbDist(refScrim, holeRgb) < 10) {
    throw new Error(`[G2 FAIL] ${c.name} dpr=${dpr} forced=${forcedColors}: 스크림(${refScrim})과 구멍(${holeRgb}) 구분 불가`);
  }

  // 가로 이음새(qT, qB) 검사: 선택 영역±28 CSS px 바깥쪽 X 대역에서 ±3 물리 px 수직 스캔
  const marginPx = Math.round(28 * dpr);
  const qTPx = Math.round(qT * dpr);
  const qBPx = Math.round(qB * dpr);
  const qLPx = Math.round(qL * dpr);
  const qRPx = Math.round(qR * dpr);

  const scanXs = [];
  if (qLPx - marginPx >= 16) {
    scanXs.push(Math.max(8, Math.floor((qLPx - marginPx) / 2)), qLPx - marginPx);
  }
  if (qRPx + marginPx <= img.width - 16) {
    scanXs.push(qRPx + marginPx, Math.min(img.width - 8, Math.floor((qRPx + marginPx + img.width) / 2)));
  }

  let seamsChecked = 0;
  for (const [seamName, seamY] of [
    ['top-seam(qT)', qTPx],
    ['bottom-seam(qB)', qBPx],
  ]) {
    if (seamY <= 4 || seamY >= img.height - 4) continue;
    for (const sx of scanXs) {
      for (let dy = -3; dy <= 3; dy++) {
        const py = seamY + dy;
        const actual = getPx(img, sx, py);
        if (rgbDist(actual, refScrim) > 2) {
          throw new Error(
            `[G2 FAIL] dpr=${dpr} forced=${forcedColors} case=${c.name} seam=${seamName} px=(${sx},${py}) actual=[${actual}] expected=[${refScrim}] hole=[${holeRgb}]`,
          );
        }
        seamsChecked++;
      }
    }
  }

  // 4개 사분면 안쪽 대표 점 일관성 검사
  const quadSamples = [];
  if (qTPx > 20) quadSamples.push(['top-quad', Math.floor(img.width / 2), Math.floor(qTPx / 2)]);
  if (img.height - qBPx > 20) quadSamples.push(['bottom-quad', Math.floor(img.width / 2), qBPx + Math.floor((img.height - qBPx) / 2)]);
  if (qLPx > 20) quadSamples.push(['left-quad', Math.floor(qLPx / 2), Math.floor(((qTPx + qBPx) / 2))]);
  if (img.width - qRPx > 20) quadSamples.push(['right-quad', qRPx + Math.floor((img.width - qRPx) / 2), Math.floor(((qTPx + qBPx) / 2))]);

  for (const [qName, qx, qy] of quadSamples) {
    const actual = getPx(img, qx, qy);
    if (rgbDist(actual, refScrim) > 2) {
      throw new Error(
        `[G2 FAIL] dpr=${dpr} forced=${forcedColors} case=${c.name} quad=${qName} px=(${qx},${qy}) actual=[${actual}] expected=[${refScrim}]`,
      );
    }
    seamsChecked++;
  }

  return { holeRgb, refScrim, seamsChecked };
}

async function runFrameMatrix(browser, baseUrl) {
  let totalChecks = 0;
  for (const forcedColors of FORCED_COLORS) {
    for (const dpr of DPRS) {
      const bgParam = forcedColors === 'active' ? '&bg=3a6ea5' : '';
      const context = await browser.newContext({
        viewport: VIEWPORT,
        deviceScaleFactor: dpr,
        forcedColors,
        colorScheme: 'light',
      });
      try {
        const page = await context.newPage();
        const errors = [];
        page.on('pageerror', (err) => errors.push(`pageerror: ${err.message}`));
        page.on('console', (msg) => {
          if (msg.type() === 'error') errors.push(`console.error: ${msg.text()}`);
        });

        await page.goto(`${baseUrl}/preview/index.html?qa=capture-sync&mode=frame${bgParam}`, { waitUntil: 'networkidle' });
        await page.waitForFunction(() => typeof window.__setFrameProps === 'function');

        for (const c of buildCases(dpr)) {
          await page.evaluate((props) => {
            window.__setFrameProps(props);
          }, c.props);
          await page.evaluate(() => new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r))));
          const png = await page.screenshot({ type: 'png' });
          const img = decodePngRgba(png);
          const res = assertCasePixels({ img, dpr, forcedColors, c });
          totalChecks += res.seamsChecked;
        }
        if (errors.length > 0) {
          throw new Error(`브라우저 오류(dpr=${dpr}, forced=${forcedColors}): ${errors.join(' | ')}`);
        }
      } finally {
        await context.close();
      }
    }
  }
  return totalChecks;
}

async function runIslandResizeObserverCheck(browser, baseUrl) {
  const context = await browser.newContext({ viewport: VIEWPORT, deviceScaleFactor: 1.5 });
  try {
    const page = await context.newPage();
    const roErrors = [];
    page.on('pageerror', (err) => roErrors.push(`pageerror: ${err.message}`));
    page.on('console', (msg) => {
      const txt = msg.text();
      if (txt.includes('ResizeObserver') || msg.type() === 'error') {
        roErrors.push(`${msg.type()}: ${txt}`);
      }
    });

    await page.goto(`${baseUrl}/preview/index.html?qa=capture-sync&mode=island`, { waitUntil: 'networkidle' });
    await page.waitForFunction(() => typeof window.__pushIsland === 'function' && typeof window.__pushCapture === 'function');

    await page.evaluate(async () => {
      window.__pushIsland({ kind: 'mode', mode: 'region', variant: 'region', text: '범위 캡처', detail: '1920 × 1080' });
      for (let i = 0; i < 40; i++) {
        const phase = i % 3 === 0 ? 'hover' : i % 3 === 1 ? 'drag' : 'confirmed';
        window.__pushCapture({
          session: 1,
          phase,
          rect: { x: 100 + i * 3, y: 100 + i * 2, w: 300 + (i % 7) * 41, h: 200 + (i % 5) * 33 },
          path: phase === 'hover' ? ['창', '단추'] : [],
          level: phase === 'hover' ? 1 : -1,
          guides: [],
          magnet: true,
          cursorIncluded: false,
          help: false,
        });
        window.__pushIsland({
          kind: i === 39 ? 'result' : 'mode',
          mode: 'region',
          variant: i === 39 ? 'result' : 'region',
          text: i === 39 ? '복사했어요' : `범위 조정 ${i}`,
          detail: `${300 + i * 17} × ${200 + i * 11}`,
        });
        await new Promise((r) => requestAnimationFrame(r));
      }
    });
    await page.waitForTimeout(120);

    if (roErrors.length > 0) {
      throw new Error(`IslandHost ResizeObserver/콘솔 오류 검출: ${roErrors.join(' | ')}`);
    }
  } finally {
    await context.close();
  }
}

async function main() {
  if (!existsSync(VITE_BIN)) {
    throw new Error(`Vite 실행 파일 없음: ${VITE_BIN}`);
  }
  const port = await findFreePort();
  const baseUrl = `http://127.0.0.1:${port}`;
  const vite = startViteServer(port);
  let browser = null;
  try {
    await waitForHttp(`${baseUrl}/preview/index.html?qa=capture-sync&mode=frame`);
    browser = await chromium.launch({ headless: true });
    const seamChecks = await runFrameMatrix(browser, baseUrl);
    await runIslandResizeObserverCheck(browser, baseUrl);
    console.log(`PASS qa-capture-sync: ${DPRS.length * FORCED_COLORS.length * 6} frame cases (${seamChecks} pixel seam samples, 0px gap/overlap), IslandHost 40-frame ResizeObserver loop=0`);
  } catch (err) {
    console.error(err?.stack || String(err));
    const logs = vite.getLogs();
    if (logs) console.error('--- Vite logs ---\n' + logs.slice(-1500));
    process.exitCode = 1;
  } finally {
    await browser?.close().catch(() => {});
    await vite.stop().catch(() => {});
  }
}

await main();
