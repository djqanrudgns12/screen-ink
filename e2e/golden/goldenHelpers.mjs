import { expect } from '@playwright/test';

export const GOLDEN_OPTS = {
  maxDiffPixelRatio: 0.0005,
  threshold: 0.1,
  animations: /** @type {const} */ ('disabled'),
};

/**
 * 시각·난수 결정성 고정: Date.now() 및 new Date() 를 고정 시각으로 묶는다(performance.now / rAF 유지).
 * @param {import('@playwright/test').Page} page
 */
export async function freezeDeterminism(page) {
  await page.addInitScript(() => {
    const FIXED_MS = 1768437000000; // 2026-01-15T00:30:00Z (KST 09:30)
    const OrigDate = Date;
    // @ts-ignore
    function FixedDate(...args) {
      if (args.length === 0) return new OrigDate(FIXED_MS);
      // @ts-ignore
      return new OrigDate(...args);
    }
    FixedDate.now = () => FIXED_MS;
    FixedDate.parse = OrigDate.parse;
    FixedDate.UTC = OrigDate.UTC;
    FixedDate.prototype = OrigDate.prototype;
    // @ts-ignore
    window.Date = FixedDate;

    // 결정적 PRNG (일부 애니메이션/샘플 방지용)
    let seed = 0x13572468;
    Math.random = () => {
      seed = (seed * 1664525 + 1013904223) >>> 0;
      return seed / 4294967296;
    };
  });
}

/**
 * 글꼴 로드 완료 + rAF 2프레임 + (골든 씬이면) data-golden-ready="true" 대기.
 * @param {import('@playwright/test').Page} page
 * @param {{ hasGoldenMarker?: boolean }} [opts]
 */
export async function waitForGoldenReady(page, opts = {}) {
  if (opts.hasGoldenMarker) {
    await expect(page.locator('.golden-root')).toHaveAttribute('data-golden-ready', 'true', { timeout: 15000 });
  }
  await page.evaluate(async () => {
    if (document.fonts?.ready) await document.fonts.ready;
    await new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r)));
  });
}
