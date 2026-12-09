import { expect, test } from '@playwright/test';
import {
  assertNoClippedItems,
  attachErrorGuard,
  getPreviewEvents,
  resetPreviewEvents,
} from './helpers.mjs';

test.describe('트레이 C02-A 더 보기 · 보관함 · 단축키 PDF 흐름', () => {
  test('시나리오 1: 고정 높이 더 보기 하위 뷰 전환, 7개 항목·단축키, 보관함·단축키 PDF, 키보드·블러 초기화', async ({ page }) => {
    const guard = attachErrorGuard(page);

    await page.goto('/?screen=tray&chrome=0');

    const menu = page.locator('section.pv-tray-pane[data-theme="light"] [role="menu"]');
    await expect(menu).toBeVisible();
    await assertNoClippedItems(menu);

    const beforeBox = await menu.boundingBox();
    expect(beforeBox).toBeTruthy();
    expect(Math.round(beforeBox.width)).toBe(236);
    expect(beforeBox.height).toBeLessThanOrEqual(330);

    // 신규 기능 2종(클립보드 보관함 · 단축키 PDF) 클릭 이벤트 확인
    await resetPreviewEvents(page);
    await menu.getByRole('menuitem', { name: /클립보드 보관함/ }).click();
    await expect
      .poll(async () => {
        const events = await getPreviewEvents(page);
        return events.some((e) => e.kind === 'call' && e.method === 'run' && e.action === 'vault.toggle');
      })
      .toBe(true);

    const moreBtn = menu.getByRole('menuitem', { name: '더 보기' });
    await expect(moreBtn).toHaveAttribute('aria-expanded', 'false');
    await expect(menu.locator('.ink-extra-capture')).toHaveCount(0);

    // 더 보기 클릭 → 고정 높이 내부 하위 뷰로 전환(팝오버 높이 점프 없음)
    await moreBtn.click();
    const afterMoreBox = await menu.boundingBox();
    expect(afterMoreBox).toBeTruthy();
    expect(Math.abs(afterMoreBox.height - beforeBox.height)).toBeLessThanOrEqual(6);

    const extraGroup = menu.locator('.ink-extra-capture');
    await expect(extraGroup).toBeVisible();

    const items = extraGroup.locator('[role="menuitem"]');
    await expect(items).toHaveCount(7);

    const count = await items.count();
    for (let i = 0; i < count; i++) {
      await expect(items.nth(i).locator('svg').first()).toBeVisible();
    }

    // 지연 캡처는 단축키 표시가 있고, 고정 영역 캡처 등 빈 단축키는 배지가 없어야 한다.
    const delayRow = extraGroup.getByRole('menuitem', { name: /지연 캡처/ });
    await expect(delayRow.locator('.ink-kbd').first()).toBeVisible();
    const fixedRow = extraGroup.getByRole('menuitem', { name: /고정 영역 캡처/ });
    await expect(fixedRow.locator('.ink-kbd')).toHaveCount(0);

    // 뒤로 버튼으로 메인 뷰 복귀
    const backBtn = menu.getByRole('menuitem', { name: /캡처 · 도구 더 보기/ });
    await backBtn.click();
    await expect(menu.locator('.ink-extra-capture')).toHaveCount(0);
    await expect(moreBtn).toHaveAttribute('aria-expanded', 'false');

    // 키보드로 더 보기 진입 → 하위 항목으로 이동 → Enter 실행 → 메인 복귀
    await resetPreviewEvents(page);
    await moreBtn.focus();
    await page.keyboard.press('Enter');
    await expect(menu.locator('.ink-extra-capture')).toBeVisible();
    await page.keyboard.press('ArrowDown');
    await expect(items.first()).toBeFocused();
    await page.keyboard.press('Enter');

    await expect(menu.locator('.ink-extra-capture')).toHaveCount(0);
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
    await expect(menu.locator('.ink-extra-capture')).toHaveCount(0);
    await expect
      .poll(async () => {
        const events = await getPreviewEvents(page);
        return events.some((e) => e.kind === 'call' && e.method === 'run' && e.action === 'capture.fixed');
      })
      .toBe(true);

    // 하위 뷰에서 Esc → 창 닫힘이 아니라 메인 뷰로 복귀
    await moreBtn.click();
    await expect(menu.locator('.ink-extra-capture')).toBeVisible();
    await page.keyboard.press('Escape');
    await expect(menu.locator('.ink-extra-capture')).toHaveCount(0);

    // 팝오버 blur(다시 여는 흐름) 시 하위 뷰 상태가 초기화된다.
    await moreBtn.click();
    await expect(menu.locator('.ink-extra-capture')).toBeVisible();
    await page.evaluate(() => window.dispatchEvent(new Event('blur')));
    await expect(menu.locator('.ink-extra-capture')).toHaveCount(0);

    // 단축키 PDF 버튼 존재 확인
    await expect(menu.getByRole('menuitem', { name: '단축키 PDF' })).toBeVisible();

    guard.assertNoErrors();
  });

  test('트레이 영어 다크 모드에서 메인 및 더 보기 7개 항목 문구 잘림 없음', async ({ page }) => {
    const guard = attachErrorGuard(page);

    await page.goto('/?screen=tray&lang=en&chrome=0');
    const darkMenu = page.locator('section.pv-tray-pane[data-theme="dark"] [role="menu"]');
    await expect(darkMenu).toBeVisible();
    await assertNoClippedItems(darkMenu);

    const moreBtn = darkMenu.getByRole('menuitem', { name: 'More' });
    await moreBtn.click();

    const extraGroup = darkMenu.locator('.ink-extra-capture');
    await expect(extraGroup.locator('[role="menuitem"]')).toHaveCount(7);
    await assertNoClippedItems(darkMenu);

    guard.assertNoErrors();
  });
});
