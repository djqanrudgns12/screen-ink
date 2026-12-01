import { expect, test } from '@playwright/test';
import { attachErrorGuard } from '../helpers.mjs';
import { GOLDEN_OPTS, freezeDeterminism, waitForGoldenReady } from './goldenHelpers.mjs';

const BOARDS = [
  'frame',
  'white-dot',
  'white-frame',
  'paper-dot',
  'paper-grid',
  'paper-ruled',
  'green-chalk',
  'green-wood',
  'black-slate',
  'black-dot',
  'blue-dot',
];

for (const dpr of [1, 2]) {
  test.describe(`판서 골든 기준선 (1280×720 @ DPR ${dpr})`, () => {
    test.use({
      viewport: { width: 1280, height: 720 },
      deviceScaleFactor: dpr,
      reducedMotion: 'reduce',
      locale: 'ko-KR',
      timezoneId: 'Asia/Seoul',
    });

    for (const board of BOARDS) {
      test(`draw-board-${board}-dpr${dpr}`, async ({ page }) => {
        const guard = attachErrorGuard(page);
        await freezeDeterminism(page);
        await page.goto(`/?golden=draw&board=${board}`);
        await waitForGoldenReady(page, { hasGoldenMarker: true });
        await expect(page).toHaveScreenshot(`draw-board-${board}-dpr${dpr}.png`, GOLDEN_OPTS);
        guard.assertNoErrors();
      });
    }
  });
}
