import { expect, test } from '@playwright/test';
import {
  assertNoClippedItems,
  assertWithinViewport,
  attachErrorGuard,
  getPreviewEvents,
  resetPreviewEvents,
} from './helpers.mjs';

test.describe('설정 화면·결과 카드·다국어/다크 테마', () => {
  test('시나리오 5: 저장 해상도 4칸 선택 반영 및 좁은 창(560×440) 줄바꿈·잘림 없음', async ({ page }) => {
    const guard = attachErrorGuard(page);
    await page.setViewportSize({ width: 560, height: 440 });
    await page.goto('/?screen=settings&tab=storage&chrome=0&fluid=1');

    const row = page.locator('[data-setting-id="output.scaleMode"]');
    await row.scrollIntoViewIfNeeded();
    await expect(row).toBeVisible();

    const radios = row.locator('[role="radiogroup"] [role="radio"]');
    await expect(radios).toHaveCount(4);

    // 4칸이 560px 창 안에서 잘리지 않고 flex-wrap이 켜져 있는지 확인한다.
    const radiogroup = row.locator('[role="radiogroup"]');
    await expect(radiogroup).toHaveCSS('flex-wrap', 'wrap');
    await assertNoClippedItems(radiogroup, '[role="radio"]');
    for (let i = 0; i < 4; i++) {
      await assertWithinViewport(page, radios.nth(i), 2);
    }

    // 더 좁은 폭(380px)에서는 2줄 이상으로 줄바꿈되고 여전히 잘림이 없어야 한다.
    await page.setViewportSize({ width: 380, height: 440 });
    await expect
      .poll(async () => {
        const boxes = [];
        for (let i = 0; i < 4; i++) {
          const b = await radios.nth(i).boundingBox();
          if (b) boxes.push(Math.round(b.y));
        }
        return new Set(boxes).size;
      })
      .toBeGreaterThanOrEqual(2);
    await assertNoClippedItems(radiogroup, '[role="radio"]');
    await page.setViewportSize({ width: 560, height: 440 });

    // 4개 옵션 각각 선택 시 updateSetting('output.scaleMode', ...)와 aria-checked가 반영된다.
    const expectedModes = ['native', 'logical1x', 'half', 'max1920'];
    for (let i = expectedModes.length - 1; i >= 0; i--) {
      await resetPreviewEvents(page);
      await radios.nth(i).click();
      await expect(radios.nth(i)).toHaveAttribute('aria-checked', 'true');
      await expect
        .poll(async () => {
          const events = await getPreviewEvents(page);
          return events.some(
            (e) =>
              e.kind === 'call' &&
              e.method === 'updateSetting' &&
              e.path === 'output.scaleMode' &&
              e.value === expectedModes[i],
          );
        })
        .toBe(true);
    }

    guard.assertNoErrors();
  });

  test('시나리오 6: 설정 고정 영역 입력(정상 반영, 범위 밖·소수·빈 값 되돌림)', async ({ page }) => {
    const guard = attachErrorGuard(page);
    await page.setViewportSize({ width: 1020, height: 760 });
    await page.goto('/?screen=settings&tab=capture&chrome=0');

    const widthInput = page.locator('input[name="capture.fixedWidth"]');
    const heightInput = page.locator('input[name="capture.fixedHeight"]');
    await widthInput.scrollIntoViewIfNeeded();
    await expect(widthInput).toHaveValue('640');
    await expect(heightInput).toHaveValue('480');

    // 정상 값(800, 600) 입력 → Enter/blur 반영
    await resetPreviewEvents(page);
    await widthInput.fill('800');
    await widthInput.press('Enter');
    await expect(widthInput).toHaveValue('800');

    await heightInput.fill('600');
    await heightInput.blur();
    await expect(heightInput).toHaveValue('600');

    await expect
      .poll(async () => {
        const events = await getPreviewEvents(page);
        return (
          events.some((e) => e.method === 'updateSetting' && e.path === 'capture.fixedWidth' && e.value === 800) &&
          events.some((e) => e.method === 'updateSetting' && e.path === 'capture.fixedHeight' && e.value === 600)
        );
      })
      .toBe(true);

    // 범위 밖(0, 9000), 소수(640.5), 빈 값은 모두 마지막 정상 값으로 되돌아간다.
    for (const badValue of ['0', '9000', '640.5', '']) {
      await resetPreviewEvents(page);
      await widthInput.fill(badValue);
      await widthInput.blur();
      await expect(widthInput).toHaveValue('800');

      const events = await getPreviewEvents(page);
      expect(events.some((e) => e.method === 'updateSetting' && e.path === 'capture.fixedWidth')).toBe(false);
    }

    guard.assertNoErrors();
  });

  test('시나리오 7: 설정 검색("1920"·"고정") 결과 선택 시 해당 줄로 스크롤·강조', async ({ page }) => {
    const guard = attachErrorGuard(page);
    await page.setViewportSize({ width: 1080, height: 760 });
    await page.goto('/?screen=settings&tab=capture&chrome=0');

    const searchInput = page.locator('.ink-search-input');
    await expect(searchInput).toBeVisible();

    // "1920" 검색 → 저장 해상도 행으로 이동·강조
    await searchInput.fill('1920');
    const listbox = page.locator('#ink-search-listbox');
    await expect(listbox).toBeVisible();
    await listbox.locator('[role="option"]').first().click();

    const scaleRow = page.locator('[data-setting-id="output.scaleMode"]');
    await expect(scaleRow).toBeVisible();
    await expect(scaleRow).toHaveClass(/ink-search-flash/);
    await expect(scaleRow).toBeInViewport();

    // "고정" 검색 → 고정 영역 크기 행으로 이동·강조
    await searchInput.fill('고정');
    await expect(listbox).toBeVisible();
    await listbox.locator('[role="option"]', { hasText: '고정 영역 크기' }).first().click();

    const fixedRow = page.locator('[data-setting-id="capture.fixedWidth"]');
    await expect(fixedRow).toBeVisible();
    await expect(fixedRow).toHaveClass(/ink-search-flash/);
    await expect(fixedRow).toBeInViewport();

    guard.assertNoErrors();
  });

  test('시나리오 8: 결과 카드 해상도 선택 펼침·포커스 중 자동 닫힘 차단 및 선택값 저장', async ({ page }) => {
    const guard = attachErrorGuard(page);
    await page.clock.install();
    await page.setViewportSize({ width: 1280, height: 800 });
    await page.goto('/?screen=overlay&chrome=0');

    // 고정 영역 캡처를 확정해 결과 카드를 띄운다.
    await page.getByRole('button', { name: '고정 영역 캡처' }).click();
    const overlay = page.locator('.ink-overlay[data-kind="fixed"]');
    await expect(overlay).toBeVisible();
    await page.mouse.move(480, 340);
    await page.keyboard.press('Enter');
    await expect(overlay).toHaveCount(0);

    const card = page.locator('.ink-toast-card');
    await expect(card).toBeVisible();
    await expect(card.locator('.ink-toast-size-pill')).toHaveText('640×480');

    // 옵션 팝오버 펼침 + 해상도 50%(half) 선택
    await card.locator('.ink-toast-split-caret').click();
    const options = card.locator('.ink-toast-options');
    await expect(options).toBeVisible();

    const sizeSelect = options.locator('select.ink-image-size');
    await sizeSelect.focus();
    await sizeSelect.selectOption('half');

    // 마우스가 카드 밖으로 벗어나고 기본 자동 닫힘 시간(5s)을 넘겨도 펼침/포커스 중에는 닫히지 않는다.
    await page.mouse.move(10, 10);
    await page.clock.runFor(8000);
    await expect(card).toBeVisible();
    await expect(options).toBeVisible();

    // "이 설정으로 저장" 클릭 → half 모드로 저장되고 카드 해상도 라벨이 320×240으로 갱신된다.
    await resetPreviewEvents(page);
    await options.getByRole('button', { name: '이 설정으로 저장' }).click();

    await expect
      .poll(async () => {
        const events = await getPreviewEvents(page);
        return events.find((e) => e.kind === 'call' && e.method === 'saveLastWith')?.opts ?? null;
      })
      .toMatchObject({ scaleMode: 'half' });

    await expect(card.locator('.ink-toast-size-pill')).toHaveText('320×240');

    guard.assertNoErrors();
  });

  test('시나리오 9: 영어·다크 테마에서 고정 영역 오버레이 및 좁은 저장 해상도 설정 문구 잘림 없음', async ({ page }) => {
    const guard = attachErrorGuard(page);

    // 1) 영어 + 다크 오버레이 고정 영역
    await page.setViewportSize({ width: 1280, height: 800 });
    await page.goto('/?screen=overlay&lang=en&theme=dark&chrome=0');
    await page.getByRole('button', { name: 'Fixed region' }).click();

    const overlay = page.locator('.ink-overlay[data-kind="fixed"]');
    await expect(overlay).toBeVisible();
    await page.mouse.move(460, 320);

    const badge = overlay.locator('.ink-size-badge');
    await expect(badge).toContainText('640 × 480');
    await assertWithinViewport(page, badge, 2);

    await resetPreviewEvents(page);
    await page.keyboard.press('Enter');
    await expect(overlay).toHaveCount(0);
    await expect
      .poll(async () => {
        const events = await getPreviewEvents(page);
        return events.find((e) => e.kind === 'event' && e.type === 'captureToast')?.toast ?? null;
      })
      .toMatchObject({ source: 'fixed', width: 640, height: 480 });

    // 2) 영어 + 다크 560×440 저장 해상도 4칸
    await page.setViewportSize({ width: 560, height: 440 });
    await page.goto('/?screen=settings&tab=storage&lang=en&theme=dark&chrome=0&fluid=1');
    const row = page.locator('[data-setting-id="output.scaleMode"]');
    await row.scrollIntoViewIfNeeded();
    await expect(row).toBeVisible();

    const radios = row.locator('[role="radiogroup"] [role="radio"]');
    await expect(radios).toHaveCount(4);
    await assertNoClippedItems(row.locator('[role="radiogroup"]'), '[role="radio"]');
    for (let i = 0; i < 4; i++) {
      await assertWithinViewport(page, radios.nth(i), 2);
    }

    guard.assertNoErrors();
  });
});
