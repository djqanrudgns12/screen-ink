import { expect, test } from '@playwright/test';
import { attachErrorGuard } from '../helpers.mjs';
import { GOLDEN_OPTS, freezeDeterminism, waitForGoldenReady } from './goldenHelpers.mjs';

const LANGS = ['ko', 'en'];
const THEMES = ['light', 'dark'];
const SETTINGS_TABS = [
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

test.describe('핵심 UI 골든 기준선 (ko/en × light/dark)', () => {
  test.use({
    viewport: { width: 1280, height: 800 },
    deviceScaleFactor: 1,
    reducedMotion: 'reduce',
    timezoneId: 'Asia/Seoul',
  });

  for (const lang of LANGS) {
    test(`tray-${lang}-light-dark`, async ({ page }) => {
      const guard = attachErrorGuard(page);
      await freezeDeterminism(page);
      await page.goto(`/?screen=tray&lang=${lang}&chrome=0&platform=windows`);
      await waitForGoldenReady(page);
      for (const theme of THEMES) {
        const pane = page.locator(`section.pv-tray-pane[data-theme="${theme}"]`);
        await expect(pane).toBeVisible();
        await expect(pane).toHaveScreenshot(`tray-${lang}-${theme}.png`, GOLDEN_OPTS);
      }
      guard.assertNoErrors();
    });

    for (const theme of THEMES) {
      test(`capture-toolbar-${lang}-${theme}`, async ({ page }) => {
        const guard = attachErrorGuard(page);
        await freezeDeterminism(page);
        await page.goto(`/?golden=capture-toolbar&lang=${lang}&theme=${theme}`);
        await waitForGoldenReady(page, { hasGoldenMarker: true });
        const stage = page.locator('.golden-toolbar-stage');
        await expect(stage).toHaveScreenshot(`capture-toolbar-${lang}-${theme}.png`, GOLDEN_OPTS);
        guard.assertNoErrors();
      });

      test(`island-${lang}-${theme}`, async ({ page }) => {
        const guard = attachErrorGuard(page);
        await freezeDeterminism(page);
        await page.goto(`/?golden=island&lang=${lang}&theme=${theme}`);
        await waitForGoldenReady(page, { hasGoldenMarker: true });
        const stage = page.locator('.golden-island-stage');
        await expect(stage).toHaveScreenshot(`island-${lang}-${theme}.png`, GOLDEN_OPTS);
        guard.assertNoErrors();
      });

      test(`wizard-${lang}-${theme}`, async ({ page }) => {
        const guard = attachErrorGuard(page);
        await freezeDeterminism(page);
        await page.goto(`/?golden=wizard&lang=${lang}&theme=${theme}&platform=windows`);
        await waitForGoldenReady(page, { hasGoldenMarker: true });
        const stage = page.locator('.golden-wizard-stage');
        await expect(stage).toHaveScreenshot(`wizard-${lang}-${theme}.png`, GOLDEN_OPTS);
        guard.assertNoErrors();
      });

      for (const tab of SETTINGS_TABS) {
        test(`settings-${tab}-${lang}-${theme}`, async ({ page }) => {
          const guard = attachErrorGuard(page);
          await freezeDeterminism(page);
          await page.goto(`/?screen=settings&tab=${tab}&lang=${lang}&theme=${theme}&chrome=0&platform=windows`);
          await waitForGoldenReady(page);
          const frame = page.locator('.ink-settings-win');
          await expect(frame).toBeVisible();
          await expect(frame).toHaveScreenshot(`settings-${tab}-${lang}-${theme}.png`, GOLDEN_OPTS);
          guard.assertNoErrors();
        });
      }
    }
  }
});
