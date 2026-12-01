import { expect, test } from '@playwright/test';
import { attachErrorGuard } from '../helpers.mjs';
import { GOLDEN_OPTS, freezeDeterminism, waitForGoldenReady } from './goldenHelpers.mjs';

const CURSOR_STYLES = ['brackets', 'ring', 'drop', 'pill', 'pulse'];

test.describe('확대 커서 이펙트 5종 골든 기준선', () => {
  test.use({
    viewport: { width: 320, height: 220 },
    deviceScaleFactor: 1,
    reducedMotion: 'reduce',
    locale: 'ko-KR',
    timezoneId: 'Asia/Seoul',
  });

  for (const style of CURSOR_STYLES) {
    for (const theme of ['light', 'dark']) {
      // pulse는 잠금(locked=1) 상태에서 4px 잠금 점을 표시하므로 locked=1로 고정해 시각 요소를 검증한다.
      const locked = style === 'pulse' ? '1' : '0';
      test(`zoom-cursor-${style}-${theme}`, async ({ page }) => {
        const guard = attachErrorGuard(page);
        await freezeDeterminism(page);
        await page.goto(`/?golden=zoom-cursor&style=${style}&locked=${locked}&theme=${theme}&pointer=1`);
        await waitForGoldenReady(page, { hasGoldenMarker: true });
        await expect(page).toHaveScreenshot(`zoom-cursor-${style}-${theme}.png`, GOLDEN_OPTS);
        guard.assertNoErrors();
      });
    }
  }
});
