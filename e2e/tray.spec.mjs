import { expect, test } from '@playwright/test';
import {
  assertNoClippedItems,
  attachErrorGuard,
  getPreviewEvents,
  resetPreviewEvents,
} from './helpers.mjs';

test.describe('트레이 캡처 더 보기 흐름', () => {
  test('시나리오 1: 캡처 더 보기 펼침·접힘, 7개 항목·아이콘·단축키, 키보드 조작 및 재열기 초기화', async ({ page }) => {
    const guard = attachErrorGuard(page);

    await page.goto('/?screen=tray&chrome=0');

    const menu = page.locator('section.pv-tray-pane[data-theme="light"] [role="menu"]');
    await expect(menu).toBeVisible();

    const moreBtn = menu.getByRole('menuitem', { name: '캡처 더 보기' });
    await expect(moreBtn).toHaveAttribute('aria-expanded', 'false');
    await expect(menu.locator('.ink-extra-capture')).toHaveCount(0);

    // 펼침 → 7개 항목, 아이콘, 단축키(지연 캡처만 표시)
    await moreBtn.click();
    await expect(moreBtn).toHaveAttribute('aria-expanded', 'true');
    const extraGroup = menu.locator('.ink-extra-capture');
    await expect(extraGroup).toBeVisible();

    const items = extraGroup.locator('[role="menuitem"]');
    await expect(items).toHaveCount(7);

    const count = await items.count();
    for (let i = 0; i < count; i++) {
      await expect(items.nth(i).locator('svg').first()).toBeVisible();
    }

    // 지연 캡처는 기본 단축키 배지가 있고, 고정 영역 캡처 등 빈 단축키는 배지가 없어야 한다.
    const delayRow = extraGroup.getByRole('menuitem', { name: /지연 캡처/ });
    await expect(delayRow.locator('.ink-kbd').first()).toBeVisible();
    const fixedRow = extraGroup.getByRole('menuitem', { name: /고정 영역 캡처/ });
    await expect(fixedRow.locator('.ink-kbd')).toHaveCount(0);

    // 다시 클릭해 접힘
    await moreBtn.click();
    await expect(moreBtn).toHaveAttribute('aria-expanded', 'false');
    await expect(menu.locator('.ink-extra-capture')).toHaveCount(0);

    // 키보드로 펼침 → 항목으로 포커스 이동 → Enter 실행
    await resetPreviewEvents(page);
    await moreBtn.focus();
    await page.keyboard.press('Enter');
    await expect(moreBtn).toHaveAttribute('aria-expanded', 'true');
    await page.keyboard.press('Tab');
    await expect(items.first()).toBeFocused();
    await page.keyboard.press('Enter');

    await expect(moreBtn).toHaveAttribute('aria-expanded', 'false');
    await expect
      .poll(async () => {
        const events = await getPreviewEvents(page);
        return events.some((e) => e.kind === 'call' && e.method === 'run' && e.action === 'capture.desktop');
      })
      .toBe(true);

    // 클릭으로 고정 영역 캡처 실행
    await resetPreviewEvents(page);
    await moreBtn.click();
    await extraGroup.getByRole('menuitem', { name: /고정 영역 캡처/ }).click();
    await expect(moreBtn).toHaveAttribute('aria-expanded', 'false');
    await expect
      .poll(async () => {
        const events = await getPreviewEvents(page);
        return events.some((e) => e.kind === 'call' && e.method === 'run' && e.action === 'capture.fixed');
      })
      .toBe(true);

    // 팝오버 blur(다시 여는 흐름) 시 펼침 상태가 초기화된다.
    await moreBtn.click();
    await expect(moreBtn).toHaveAttribute('aria-expanded', 'true');
    await page.evaluate(() => window.dispatchEvent(new Event('blur')));
    await expect(moreBtn).toHaveAttribute('aria-expanded', 'false');

    guard.assertNoErrors();
  });

  test('트레이 영어 다크 모드에서 캡처 더 보기 7개 항목 문구 잘림 없음', async ({ page }) => {
    const guard = attachErrorGuard(page);

    await page.goto('/?screen=tray&lang=en&chrome=0');
    const darkMenu = page.locator('section.pv-tray-pane[data-theme="dark"] [role="menu"]');
    await expect(darkMenu).toBeVisible();

    const moreBtn = darkMenu.getByRole('menuitem', { name: 'More capture options' });
    await moreBtn.click();
    await expect(moreBtn).toHaveAttribute('aria-expanded', 'true');

    const extraGroup = darkMenu.locator('.ink-extra-capture');
    await expect(extraGroup.locator('[role="menuitem"]')).toHaveCount(7);
    await assertNoClippedItems(darkMenu);

    guard.assertNoErrors();
  });
});
