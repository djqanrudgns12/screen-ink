#!/usr/bin/env node
/**
 * 설정창 리사이즈·반응형 레이아웃 Playwright 자동 검증 스크립트.
 *
 * 검증 범위:
 * 1) 9개 뷰포트 × 6개 탭 (ko/light) + 경계 뷰포트 3종 × 6개 탭 (en/dark) + macOS 최소 뷰포트
 *    - 가로 넘침 없음 (scrollWidth <= clientWidth + 1)
 *    - 우상단 .ink-win-controls와 본문 헤더/버튼/컨트롤 겹침 0건
 *    - 4단계 사이드바 폭 티어(Compact/Medium/Standard/Wide) + Short(H<520) 정보 탭 도달성
 * 2) Compact(560×440, 699×519) 검색 포커스 & 중첩 Esc 복귀 시나리오
 * 3) 560×440 극한 소형 창에서 5종 포털 모달(FirstRun, SkipConfirm, ConflictHowto, HelpGuide, Sheet) 적합성
 *
 * 사용: node scripts/qa-settings-responsive.mjs
 */

import { chromium } from '@playwright/test';
import { spawn } from 'node:child_process';
import { createServer } from 'node:net';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const __dirname = dirname(fileURLToPath(import.meta.url));
const ROOT = resolve(__dirname, '..');
const UI_PKG_DIR = join(ROOT, 'packages', 'ink-ui');

const VIEWPORTS = [
  { width: 560, height: 440, tier: 'compact' },
  { width: 699, height: 519, tier: 'compact' },
  { width: 700, height: 520, tier: 'medium' },
  { width: 879, height: 600, tier: 'medium' },
  { width: 880, height: 600, tier: 'standard' },
  { width: 980, height: 680, tier: 'standard' },
  { width: 1119, height: 700, tier: 'standard' },
  { width: 1120, height: 700, tier: 'wide' },
  { width: 1440, height: 900, tier: 'wide' },
];

const BOUNDARY_DARK_EN = [
  { width: 560, height: 440, tier: 'compact' },
  { width: 700, height: 520, tier: 'medium' },
  { width: 1440, height: 900, tier: 'wide' },
];

const TABS = [
  'capture',
  'recording',
  'draw',
  'zoom',
  'pin',
  'timer',
  'storage',
  'shortcuts',
  'general',
  'help',
  'info',
];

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
    await new Promise((r) => setTimeout(r, 150));
  }
  throw new Error(`Vite 미리보기 서버 응답 시간 초과: ${url}`);
}

function startViteServer(port) {
  const viteJs = join(ROOT, 'node_modules', 'vite', 'bin', 'vite.js');
  const child = spawn(process.execPath, [viteJs, '--host', '127.0.0.1', '--port', String(port), '--strictPort'], {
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
    child,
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

async function settle(page, ms = 60) {
  await page.evaluate(async () => {
    await document.fonts.ready;
    await new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r)));
  });
  if (ms > 0) await page.waitForTimeout(ms);
}

function assert(cond, msg, errors) {
  if (!cond) errors.push(msg);
}

async function auditLayout(page, { vp, tab, lang, theme, platform }) {
  return page.evaluate(
    ({ tier, vw, vh }) => {
      const issues = [];
      const isVisible = (el) => {
        if (!el) return false;
        const cs = getComputedStyle(el);
        if (cs.display === 'none' || cs.visibility === 'hidden' || Number(cs.opacity) === 0) return false;
        const r = el.getBoundingClientRect();
        return r.width > 0.5 && r.height > 0.5;
      };

      const settings = document.querySelector('.ink-settings-win');
      if (!settings) {
        return ['missing .ink-settings-win'];
      }
      const sRect = settings.getBoundingClientRect();
      if (Math.abs(sRect.width - vw) > 2 || Math.abs(sRect.height - vh) > 2) {
        issues.push(`.ink-settings-win size ${Math.round(sRect.width)}x${Math.round(sRect.height)} != ${vw}x${vh}`);
      }

      // 가로 넘침 검사
      for (const sel of ['.ink-settings-win', '.ink-main', '.ink-page-body', '.ink-help-body', '.ink-info-body']) {
        const el = document.querySelector(sel);
        if (el && isVisible(el)) {
          if (el.scrollWidth > el.clientWidth + 1.5) {
            issues.push(`horizontal overflow on ${sel}: scrollWidth=${el.scrollWidth} > clientWidth=${el.clientWidth}`);
          }
        }
      }

      // 사이드바 티어 폭 + 세로 넘침(980×680) 검사
      const sidebar = document.querySelector('.ink-sidebar');
      if (!sidebar || !isVisible(sidebar)) {
        issues.push('missing visible .ink-sidebar');
      } else {
        const sbWidth = sidebar.getBoundingClientRect().width;
        if (tier === 'compact') {
          if (sbWidth < 50 || sbWidth > 64) issues.push(`compact sidebar width ${sbWidth} not ~58px`);
          const trigger = sidebar.querySelector('.ink-search-trigger');
          if (!isVisible(trigger)) issues.push('compact .ink-search-trigger not visible');
        } else if (tier === 'medium') {
          if (sbWidth < 196 || sbWidth > 212) issues.push(`medium sidebar width ${sbWidth} not ~204px`);
        } else if (tier === 'standard') {
          if (sbWidth < 216 || sbWidth > 232) issues.push(`standard sidebar width ${sbWidth} not ~224px`);
        } else if (tier === 'wide') {
          if (sbWidth < 218 || sbWidth > 256) issues.push(`wide sidebar width ${sbWidth} out of [220..252]`);
        }
        if (vh >= 680 && sidebar.scrollHeight > sidebar.clientHeight + 1.5) {
          issues.push(`sidebar vertical overflow at ${vw}x${vh}: scrollHeight=${sidebar.scrollHeight} > clientHeight=${sidebar.clientHeight}`);
        }
      }

      // .ink-win-controls 와 .ink-main 내부 컨트롤/제목 비겹침 검사
      const winControls = document.querySelector('.ink-win-controls');
      const main = document.querySelector('.ink-main');
      if (winControls && isVisible(winControls) && main) {
        const wcRect = winControls.getBoundingClientRect();
        const targets = main.querySelectorAll('h1, h2, button, input, [role="tab"], .ink-scope-seg, .ink-pill, .ink-row');
        for (const t of targets) {
          if (winControls.contains(t) || !isVisible(t)) continue;
          const tr = t.getBoundingClientRect();
          // .ink-row 전체 박스 자체는 헤더 아래 스크롤 영역이므로 제목/버튼과 별도로 상단만 겹치는지 확인
          const ix = Math.max(0, Math.min(wcRect.right, tr.right) - Math.max(wcRect.left, tr.left));
          const iy = Math.max(0, Math.min(wcRect.bottom, tr.bottom) - Math.max(wcRect.top, tr.top));
          if (ix > 1 && iy > 1) {
            const label = t.textContent?.trim().slice(0, 30) || t.className;
            issues.push(`win-controls overlaps <${t.tagName.toLowerCase()} class="${t.className}"> (${label})`);
          }
        }
      }

      return issues;
    },
    { tier: vp.tier, vw: vp.width, vh: vp.height, tab, lang, theme, platform },
  );
}

async function verifyDialogFits(page, selector, vw, vh, label, errors) {
  const res = await page.evaluate(
    ({ selector, vw, vh }) => {
      const all = [...document.querySelectorAll(selector)].filter((el) => {
        const cs = getComputedStyle(el);
        const r = el.getBoundingClientRect();
        return cs.display !== 'none' && cs.visibility !== 'hidden' && r.width > 0.5 && r.height > 0.5;
      });
      const el = all.at(-1);
      if (!el) return { found: false };
      const r = el.getBoundingClientRect();
      const hasText = (el.textContent?.trim().length ?? 0) > 0;
      const buttons = [...el.querySelectorAll('button')].filter((b) => {
        const cs = getComputedStyle(b);
        const br = b.getBoundingClientRect();
        return cs.display !== 'none' && cs.visibility !== 'hidden' && br.width > 0.5 && br.height > 0.5;
      });
      const outOfBoundsBtns = buttons
        .filter((b) => {
          const br = b.getBoundingClientRect();
          return br.left < -1 || br.top < -1 || br.right > vw + 1 || br.bottom > vh + 1;
        })
        .map((b) => b.textContent?.trim() || b.getAttribute('aria-label') || 'btn');
      const occludedBtns = buttons
        .filter((b) => {
          const br = b.getBoundingClientRect();
          const cx = Math.min(vw - 1, Math.max(0, br.left + br.width / 2));
          const cy = Math.min(vh - 1, Math.max(0, br.top + br.height / 2));
          const hit = document.elementFromPoint(cx, cy);
          return hit && !b.contains(hit) && !el.contains(hit);
        })
        .map((b) => b.textContent?.trim() || b.getAttribute('aria-label') || 'btn');

      // 스크롤 가능한 본문이 있으면 맨 아래까지 도달 가능한지 점검
      const scroller = el.querySelector('.ink-first-body, .ink-skip-body, .ink-hmodal-body, .ink-howto-steps, .ink-scroll') || el;
      let scrollOk = true;
      if (scroller.scrollHeight > scroller.clientHeight + 1) {
        const prev = scroller.scrollTop;
        scroller.scrollTop = scroller.scrollHeight;
        scrollOk = scroller.scrollTop > 0;
        scroller.scrollTop = prev;
      }

      return {
        found: true,
        hasText,
        buttonCount: buttons.length,
        rect: { left: r.left, top: r.top, right: r.right, bottom: r.bottom, width: r.width, height: r.height },
        overflowX: el.scrollWidth > el.clientWidth + 2,
        outOfBoundsBtns,
        occludedBtns,
        scrollOk,
      };
    },
    { selector, vw, vh },
  );

  if (!res.found) {
    errors.push(`[${label}] dialog not found: ${selector}`);
    return;
  }
  const { hasText, buttonCount, rect, overflowX, outOfBoundsBtns, occludedBtns, scrollOk } = res;
  assert(hasText, `[${label}] dialog rendered empty without text`, errors);
  assert(buttonCount >= 1, `[${label}] dialog has no visible buttons`, errors);
  assert(
    rect.left >= -1 && rect.top >= -1 && rect.right <= vw + 1 && rect.bottom <= vh + 1,
    `[${label}] dialog exceeds ${vw}x${vh}: rect=${JSON.stringify(rect)}`,
    errors,
  );
  assert(!overflowX, `[${label}] dialog has horizontal overflow`, errors);
  assert(outOfBoundsBtns.length === 0, `[${label}] dialog buttons out of bounds: ${outOfBoundsBtns.join(', ')}`, errors);
  assert(occludedBtns.length === 0, `[${label}] dialog buttons occluded: ${occludedBtns.join(', ')}`, errors);
  assert(scrollOk, `[${label}] scrollable dialog body could not scroll`, errors);
}

async function run() {
  const port = await findFreePort();
  const baseUrl = `http://127.0.0.1:${port}`;
  const server = startViteServer(port);
  const errors = [];
  const consoleErrors = [];
  const pageErrors = [];
  let browser = null;

  try {
    await waitForHttp(baseUrl);
    browser = await chromium.launch({ headless: true });
    const context = await browser.newContext({ viewport: { width: 900, height: 600 }, deviceScaleFactor: 1 });
    const page = await context.newPage();

    page.on('console', (msg) => {
      if (msg.type() === 'error') consoleErrors.push(msg.text());
    });
    page.on('pageerror', (err) => {
      pageErrors.push(String(err));
    });

    // 1. 뷰포트 × 탭 매트릭스 (ko / light / windows)
    console.log('[QA] 1/4 뷰포트 × 탭 매트릭스 검증 (ko/light/windows)...');
    for (const vp of VIEWPORTS) {
      await page.setViewportSize({ width: vp.width, height: vp.height });
      await page.emulateMedia({ colorScheme: 'light' });
      for (const tab of TABS) {
        const url = `${baseUrl}/?screen=settings&tab=${tab}&platform=windows&lang=ko&theme=light&fluid=1&chrome=0`;
        await page.goto(url, { waitUntil: 'networkidle' });
        await settle(page, 40);
        const issues = await auditLayout(page, { vp, tab, lang: 'ko', theme: 'light', platform: 'windows' });
        for (const issue of issues) {
          errors.push(`[ko/light/windows ${vp.width}x${vp.height} tab=${tab}] ${issue}`);
        }
      }
      // Short/Compact에서 정보 탭 도달성 클릭 검증
      const infoBtn = page.locator('.ink-sidebar .ink-nav').last();
      await infoBtn.scrollIntoViewIfNeeded();
      await infoBtn.click();
      await settle(page, 40);
      const infoVisible = await page.locator('[data-setting-id="info.about"]').isVisible();
      assert(infoVisible, `[${vp.width}x${vp.height}] info tab not reachable via click`, errors);
    }

    // 1-B. 980×680 크게(+2px) 글자 크기 모드 검증
    await page.setViewportSize({ width: 980, height: 680 });
    await page.emulateMedia({ colorScheme: 'light' });
    for (const tab of ['capture', 'storage', 'timer', 'help']) {
      const url = `${baseUrl}/?screen=settings&tab=${tab}&platform=macos&lang=ko&theme=light&textScale=large&fluid=1&chrome=0`;
      await page.goto(url, { waitUntil: 'networkidle' });
      await settle(page, 40);
      const scaleAttr = await page.locator('.ink-settings-win').getAttribute('data-text-scale');
      assert(scaleAttr === 'large', `[textScale=large tab=${tab}] missing data-text-scale="large"`, errors);
      for (const issue of await auditLayout(page, {
        vp: { width: 980, height: 680, tier: 'standard' },
        tab,
        lang: 'ko',
        theme: 'light',
        platform: 'macos',
      })) {
        errors.push(`[ko/light/macos 980x680 textScale=large tab=${tab}] ${issue}`);
      }
    }

    // 2. 경계 뷰포트 en/dark + macOS 560x440 검증
    console.log('[QA] 2/4 경계 뷰포트 en/dark 및 macOS 검증...');
    for (const vp of BOUNDARY_DARK_EN) {
      await page.setViewportSize({ width: vp.width, height: vp.height });
      await page.emulateMedia({ colorScheme: 'dark' });
      for (const tab of TABS) {
        const url = `${baseUrl}/?screen=settings&tab=${tab}&platform=windows&lang=en&theme=dark&fluid=1&chrome=0`;
        await page.goto(url, { waitUntil: 'networkidle' });
        await settle(page, 40);
        const issues = await auditLayout(page, { vp, tab, lang: 'en', theme: 'dark', platform: 'windows' });
        for (const issue of issues) {
          errors.push(`[en/dark/windows ${vp.width}x${vp.height} tab=${tab}] ${issue}`);
        }
      }
    }
    await page.setViewportSize({ width: 560, height: 440 });
    await page.emulateMedia({ colorScheme: 'light' });
    await page.goto(`${baseUrl}/?screen=settings&tab=shortcuts&platform=macos&lang=ko&theme=light&fluid=1&chrome=0`, {
      waitUntil: 'networkidle',
    });
    await settle(page, 40);
    for (const issue of await auditLayout(page, {
      vp: { width: 560, height: 440, tier: 'compact' },
      tab: 'shortcuts',
      lang: 'ko',
      theme: 'light',
      platform: 'macos',
    })) {
      errors.push(`[ko/light/macos 560x440 tab=shortcuts] ${issue}`);
    }

    // 3. Compact 검색 포커스 & 중첩 Esc 복귀 시나리오
    console.log('[QA] 3/4 Compact 검색 포커스 & Esc 시나리오...');
    for (const vp of [
      { width: 560, height: 440 },
      { width: 699, height: 519 },
    ]) {
      await page.setViewportSize(vp);
      await page.goto(`${baseUrl}/?screen=settings&tab=shortcuts&platform=windows&lang=ko&theme=light&fluid=1&chrome=0`, {
        waitUntil: 'networkidle',
      });
      await settle(page, 40);
      await page.keyboard.press('Control+k');
      await settle(page, 40);

      const searchInput = page.locator('.ink-compact-search-panel .ink-search-input');
      assert(await searchInput.isVisible(), `[${vp.width}x${vp.height}] Compact search input not visible after Ctrl+K`, errors);
      const isFocused = await searchInput.evaluate((el) => document.activeElement === el);
      assert(isFocused, `[${vp.width}x${vp.height}] Compact search input did not receive focus`, errors);

      await searchInput.fill('단축');
      await settle(page, 60);
      const panel = page.locator('.ink-compact-search-panel');
      const resultsBoxEl = page.locator('.ink-compact-search-results');
      assert(await panel.isVisible(), `[${vp.width}x${vp.height}] Compact search panel not visible after typing`, errors);
      assert(await resultsBoxEl.isVisible(), `[${vp.width}x${vp.height}] Compact search results not visible after typing`, errors);
      const popBox = await panel.boundingBox();
      assert(
        popBox && popBox.x >= -1 && popBox.y >= -1 && popBox.x + popBox.width <= vp.width + 1 && popBox.y + popBox.height <= vp.height + 1,
        `[${vp.width}x${vp.height}] Compact search panel clipped outside viewport: ${JSON.stringify(popBox)}`,
        errors,
      );

      // Esc 1회 -> 검색어 비움, 패널 유지, 포커스 유지
      await page.keyboard.press('Escape');
      await settle(page, 40);
      assert((await searchInput.inputValue()) === '', `[${vp.width}x${vp.height}] First Escape did not clear search query`, errors);
      assert(await searchInput.isVisible(), `[${vp.width}x${vp.height}] First Escape closed search panel prematurely`, errors);

      // Esc 2회 -> 패널 닫힘, 설정창 유지, trigger로 포커스 복귀
      await page.keyboard.press('Escape');
      await settle(page, 40);
      assert(!(await searchInput.isVisible()), `[${vp.width}x${vp.height}] Second Escape did not close search panel`, errors);
      assert(await page.locator('.ink-settings-win').isVisible(), `[${vp.width}x${vp.height}] Second Escape closed settings`, errors);
      const triggerFocused = await page.locator('.ink-search-trigger').evaluate((el) => document.activeElement === el);
      assert(triggerFocused, `[${vp.width}x${vp.height}] Focus did not return to .ink-search-trigger`, errors);
    }

    // 3-2. 실시간 경계 왕복(740x560 <-> 640x480 <-> 740x560) 중 검색 입력값·포커스 유지 & Short(560x440) 키보드 툴팁
    console.log('[QA] 3.5/4 실시간 리사이즈 경계 전환·Short 키보드 툴팁 검증...');
    await page.setViewportSize({ width: 740, height: 560 });
    await page.goto(`${baseUrl}/?screen=settings&tab=shortcuts&platform=windows&lang=ko&theme=light&fluid=1&chrome=0`, {
      waitUntil: 'networkidle',
    });
    await settle(page, 40);
    await page.keyboard.press('Control+k');
    await settle(page, 40);
    const liveMedInput = page.locator('.ink-search-box .ink-search-input');
    await liveMedInput.fill('단축');
    await settle(page, 40);
    assert(await liveMedInput.evaluate((el) => document.activeElement === el), '[Live resize] initial search input not focused', errors);

    // 740x560 -> 640x480 (Medium -> Compact 전환, 재로드 없음)
    await page.setViewportSize({ width: 640, height: 480 });
    await settle(page, 60);
    const liveCompactInput = page.locator('.ink-compact-search-panel .ink-search-input');
    assert(await liveCompactInput.isVisible(), '[Live resize] Compact search input not visible after shrink', errors);
    assert((await liveCompactInput.inputValue()) === '단축', '[Live resize] Search query lost on Medium->Compact transition', errors);
    assert(
      await liveCompactInput.evaluate((el) => document.activeElement === el),
      '[Live resize] Focus lost on Medium->Compact transition',
      errors,
    );

    // 640x480 -> 740x560 (Compact -> Medium 복귀, 재로드 없음)
    await page.setViewportSize({ width: 740, height: 560 });
    await settle(page, 60);
    assert(await liveMedInput.isVisible(), '[Live resize] Medium search input not visible after restore', errors);
    assert((await liveMedInput.inputValue()) === '단축', '[Live resize] Search query lost on Compact->Medium transition', errors);
    assert(
      await liveMedInput.evaluate((el) => document.activeElement === el),
      '[Live resize] Focus lost on Compact->Medium transition',
      errors,
    );

    // 560x440 Short 뷰포트에서 레일 키보드 포커스 툴팁(.ink-rail-tooltip) 가시성 확인
    await page.setViewportSize({ width: 560, height: 440 });
    await settle(page, 40);
    await page.locator('.ink-sidebar .ink-nav').first().focus();
    await settle(page, 40);
    const tooltip = page.locator('.ink-rail-tooltip');
    assert(await tooltip.isVisible(), '[Short 560x440] .ink-rail-tooltip not visible on keyboard focus', errors);
    const tipBox = await tooltip.boundingBox();
    assert(
      tipBox && tipBox.x >= 0 && tipBox.y >= 0 && tipBox.x + tipBox.width <= 560 && tipBox.y + tipBox.height <= 440,
      `[Short 560x440] .ink-rail-tooltip out of viewport: ${JSON.stringify(tipBox)}`,
      errors,
    );

    // 4. 560×440 극한 소형 창에서 5종 포털 모달 적합성
    console.log('[QA] 4/4 560×440 5종 포털 모달 적합성 검증...');
    await page.setViewportSize({ width: 560, height: 440 });

    // 4-1. FirstRunSheet 전체 스텝 (welcome -> hotkeys -> conflict -> finish) + ConflictHowtoModal + SkipConfirm
    await page.goto(`${baseUrl}/?screen=first&platform=windows&lang=ko&theme=light&chrome=0`, { waitUntil: 'networkidle' });
    await settle(page, 60);
    let testedHowto = false;
    for (let step = 0; step < 3; step += 1) {
      await verifyDialogFits(page, '.ink-first-dialog', 560, 440, `FirstRunSheet step=${step}`, errors);
      const howtoBtn = page.locator('.ink-first-howto');
      if ((await howtoBtn.count()) > 0 && (await howtoBtn.first().isVisible())) {
        await howtoBtn.first().click();
        await settle(page, 50);
        await verifyDialogFits(page, '.ink-howto-dialog', 560, 440, 'ConflictHowtoModal', errors);
        testedHowto = true;
        // 모달 안 Tab 순환 및 Esc 시 부모 FirstRunSheet 유지 확인
        await page.keyboard.press('Tab');
        const focusInHowto = await page.evaluate(() => Boolean(document.activeElement?.closest('.ink-howto-dialog')));
        assert(focusInHowto, '[ConflictHowtoModal] Tab escaped dialog focus trap', errors);
        await page.keyboard.press('Escape');
        await settle(page, 40);
        assert(!(await page.locator('.ink-howto-dialog').isVisible()), '[ConflictHowtoModal] Escape did not close howto modal', errors);
        assert(await page.locator('.ink-first-dialog').isVisible(), '[ConflictHowtoModal] Nested Escape closed parent FirstRunSheet', errors);
      }
      const nextBtn = page.locator('.ink-first-actions .ink-first-btn-pri');
      if (step < 2 && (await nextBtn.isVisible())) {
        await nextBtn.click();
        await settle(page, 50);
      }
    }
    assert(testedHowto, 'ConflictHowtoModal was never opened during FirstRunSheet check', errors);

    // 4-2. SkipConfirm dialog (macOS permissions step, perm=all-off)
    await page.goto(`${baseUrl}/?screen=first&platform=macos&perm=all-off&lang=ko&theme=light&chrome=0`, { waitUntil: 'networkidle' });
    await settle(page, 60);
    await page.locator('.ink-first-actions .ink-first-btn-pri').click();
    await settle(page, 60);
    await verifyDialogFits(page, '.ink-first-dialog', 560, 440, 'FirstRunSheet macOS permissions', errors);
    const skipBtn = page.locator('.ink-skip-link');
    await skipBtn.scrollIntoViewIfNeeded({ timeout: 5000 });
    assert(await skipBtn.isVisible(), 'Skip link not visible on FirstRunSheet macOS permissions step', errors);
    if (await skipBtn.isVisible()) {
      await skipBtn.click();
      await settle(page, 50);
      await verifyDialogFits(page, '.ink-skip-dialog', 560, 440, 'FirstRunSkipDialog', errors);
      await page.keyboard.press('Escape');
      await settle(page, 40);
    }

    // 4-3. 사용 설명서 인페이지 마스터-상세 전환 (guide=draw) + 실사진 로드 + Escape 목록 복귀 검사
    await page.goto(`${baseUrl}/?screen=settings&tab=help&guide=draw&platform=windows&lang=ko&theme=light&fluid=1&chrome=0`, {
      waitUntil: 'networkidle',
    });
    await settle(page, 60);
    assert(await page.locator('.ink-guide-hero-img').isVisible(), '[HelpDetail] Hero image not visible for guide=draw', errors);
    assert(await page.locator('.ink-help-back').isVisible(), '[HelpDetail] Back button not visible in detail view', errors);
    const heroLoaded = await page.locator('.ink-guide-hero-img').evaluate((img) => img.complete && img.naturalWidth > 0);
    assert(heroLoaded, '[HelpDetail] Hero webp image failed to load', errors);
    await page.keyboard.press('Escape');
    await settle(page, 40);
    assert(await page.locator('.ink-guide-grid').isVisible(), '[HelpDetail] Escape did not return to 3x3 guide grid', errors);
    assert(await page.locator('.ink-settings-win').isVisible(), '[HelpDetail] Escape closed parent settings window', errors);

    // 4-4. Sheet (초기화 경고 다이얼로그)
    await page.goto(`${baseUrl}/?screen=settings&tab=general&platform=windows&lang=ko&theme=light&fluid=1&chrome=0`, {
      waitUntil: 'networkidle',
    });
    await settle(page, 60);
    const resetBtn = page.locator('[data-setting-id="general.reset"] button').first();
    await resetBtn.scrollIntoViewIfNeeded();
    await resetBtn.click();
    await settle(page, 50);
    await verifyDialogFits(page, '.ink-sheet-content', 560, 440, 'ResetSheet', errors);

    assert(consoleErrors.length === 0, `Console errors: ${consoleErrors.join(' | ')}`, errors);
    assert(pageErrors.length === 0, `Page errors: ${pageErrors.join(' | ')}`, errors);

    if (errors.length > 0) {
      console.error(`\n[실패] 총 ${errors.length}건의 반응형 QA 결함 발견:`);
      for (const e of errors) console.error(' -', e);
      process.exitCode = 1;
    } else {
      console.log('\n[통과] 모든 뷰포트·탭·검색·모달 반응형 검증 0건 결함!');
    }
  } finally {
    if (browser) {
      await browser.close().catch(() => {});
    }
    await server.stop().catch(() => {});
  }
}

run().catch((err) => {
  console.error(err);
  process.exit(1);
});
