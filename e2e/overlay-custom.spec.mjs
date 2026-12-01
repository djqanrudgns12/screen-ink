import { expect, test } from '@playwright/test';
import {
  attachErrorGuard,
  assertWithinViewport,
  getPreviewEvents,
  resetPreviewEvents,
} from './helpers.mjs';

/**
 * 미리보기 오버레이 실행 단추를 눌러 특정 캡처 모드로 들어간다.
 * @param {import('@playwright/test').Page} page
 * @param {string} label
 * @param {'fixed' | 'freehand' | 'scroll'} kind
 */
async function enterCustomOverlay(page, label, kind) {
  const launcher = page.getByRole('button', { name: label });
  await expect(launcher).toBeVisible();
  await launcher.click();
  const overlay = page.locator(`.ink-overlay[data-kind="${kind}"]`);
  await expect(overlay).toBeVisible();
  return overlay;
}

test.describe('오버레이 사용자 지정 선택(고정 영역·자유형·스크롤)', () => {
  test('시나리오 2: 고정 영역 커서 추적·배지 경계 보정·sr 안내·Enter 확정·Esc 및 우클릭 취소', async ({ page }) => {
    const guard = attachErrorGuard(page);
    await page.setViewportSize({ width: 1280, height: 800 });
    await page.goto('/?screen=overlay&chrome=0');

    // 1) 진입 → 커서 이동 → 배지·경로·sr-only 상태 → Enter 확정
    const overlay = await enterCustomOverlay(page, '고정 영역 캡처', 'fixed');
    await page.mouse.move(480, 340);

    const badge = overlay.locator('.ink-size-badge');
    await expect(badge).toContainText('640 × 480');
    await expect(overlay.locator('.ink-custom-selection path.ink-custom-outline')).toHaveAttribute('d', /.+/);

    const liveStatus = overlay.locator('.ink-sr-only[role="status"][aria-live="polite"]');
    await expect(liveStatus).toContainText('고정 영역 640 × 480');

    // 화면 오른쪽 아래 모서리에서도 배지가 뷰포트 밖으로 잘리지 않아야 한다.
    await page.mouse.move(1276, 796);
    await expect(badge).toBeVisible();
    await assertWithinViewport(page, badge, 2);

    await page.mouse.move(480, 340);
    await resetPreviewEvents(page);
    await page.keyboard.press('Enter');
    await expect(overlay).toHaveCount(0);

    await expect
      .poll(async () => {
        const events = await getPreviewEvents(page);
        return events.find((e) => e.kind === 'event' && e.type === 'captureToast')?.toast ?? null;
      })
      .toMatchObject({ source: 'fixed', width: 640, height: 480 });

    // 2) Esc 취소
    const overlayEsc = await enterCustomOverlay(page, '고정 영역 캡처', 'fixed');
    await page.mouse.move(420, 300);
    await resetPreviewEvents(page);
    await page.keyboard.press('Escape');
    await expect(overlayEsc).toHaveCount(0);

    await expect
      .poll(async () => {
        const events = await getPreviewEvents(page);
        return {
          cancelled: events.some((e) => e.kind === 'call' && e.method === 'captureInput' && e.command === 'cancel'),
          hasToast: events.some((e) => e.kind === 'event' && e.type === 'captureToast'),
        };
      })
      .toEqual({ cancelled: true, hasToast: false });

    // 3) 오른쪽 클릭 취소
    const overlayRight = await enterCustomOverlay(page, '고정 영역 캡처', 'fixed');
    await page.mouse.move(420, 300);
    await resetPreviewEvents(page);
    await page.mouse.click(420, 300, { button: 'right' });
    await expect(overlayRight).toHaveCount(0);

    await expect
      .poll(async () => {
        const events = await getPreviewEvents(page);
        return {
          cancelled: events.some((e) => e.kind === 'call' && e.method === 'captureInput' && e.command === 'cancel'),
          hasToast: events.some((e) => e.kind === 'event' && e.type === 'captureToast'),
        };
      })
      .toEqual({ cancelled: true, hasToast: false });

    guard.assertNoErrors();
  });

  test('시나리오 3: 자유형 드래그 확정, 소수 점 클릭 안내 섬, 5,000점 이상 긴 경로 정상 확정', async ({ page }) => {
    const guard = attachErrorGuard(page);
    await page.setViewportSize({ width: 1280, height: 800 });
    await page.goto('/?screen=overlay&chrome=0');

    // 1) 정상 드래그 확정
    const overlay1 = await enterCustomOverlay(page, '자유형 캡처', 'freehand');
    await resetPreviewEvents(page);
    await page.mouse.move(220, 200);
    await page.mouse.down();
    await page.mouse.move(360, 200);
    await page.mouse.move(360, 340);
    await page.mouse.move(220, 340);
    await page.mouse.up();
    await expect(overlay1).toHaveCount(0);

    await expect
      .poll(async () => {
        const events = await getPreviewEvents(page);
        return events.find((e) => e.kind === 'event' && e.type === 'captureToast')?.toast ?? null;
      })
      .toMatchObject({ source: 'freehand' });

    // 2) 점 1~2개 클릭만 하면 안내 섬이 뜨고 오버레이가 유지된다.
    const overlay2 = await enterCustomOverlay(page, '자유형 캡처', 'freehand');
    await resetPreviewEvents(page);
    await page.mouse.click(300, 300);

    await expect(overlay2).toBeVisible();
    await expect(page.locator('.ink-island')).toBeVisible();
    await page.keyboard.press('Escape');
    await expect(overlay2).toHaveCount(0);

    // 3) 5,000점 이상(5,200회) 마우스 이동 경로도 끊기지 않고 상한 이내로 솎아 확정한다.
    const overlay3 = await enterCustomOverlay(page, '자유형 캡처', 'freehand');
    await resetPreviewEvents(page);

    await page.evaluate(async () => {
      const target = document.querySelector('.ink-overlay[data-kind="freehand"]');
      if (!target) throw new Error('자유형 오버레이 요소를 찾지 못했다');

      const cx = 520;
      const cy = 360;
      const rx = 210;
      const ry = 150;

      const fire = (type, x, y) => {
        target.dispatchEvent(
          new PointerEvent(type, {
            pointerId: 1,
            pointerType: 'mouse',
            isPrimary: true,
            button: type === 'pointermove' ? -1 : 0,
            buttons: type === 'pointerup' ? 0 : 1,
            clientX: x,
            clientY: y,
            bubbles: true,
            cancelable: true,
          }),
        );
      };

      const totalMoves = 5200;
      fire('pointerdown', cx + rx, cy);
      for (let i = 1; i <= totalMoves; i++) {
        const angle = (i / totalMoves) * Math.PI * 2;
        const x = cx + Math.cos(angle) * rx;
        const y = cy + Math.sin(angle) * ry;
        fire('pointermove', x, y);
        // 브라우저 rAF 플러시 지점도 중간에 통과시켜 실전과 동일한 솎기 경로를 탄다.
        if (i === 2600) {
          await new Promise((resolve) => requestAnimationFrame(resolve));
        }
      }
      fire('pointerup', cx + rx, cy);
    });

    await expect(overlay3).toHaveCount(0);
    await expect
      .poll(async () => {
        const events = await getPreviewEvents(page);
        const submitCall = events.find(
          (e) => e.kind === 'call' && e.method === 'captureInput' && e.inputType === 'finishCustom',
        );
        const toast = events.find((e) => e.kind === 'event' && e.type === 'captureToast')?.toast;
        return submitCall && toast
          ? { pointsCount: submitCall.pointsCount, source: toast.source }
          : null;
      })
      .toBeTruthy();

    const eventsAfterLong = await getPreviewEvents(page);
    const submitCall = eventsAfterLong.find(
      (e) => e.kind === 'call' && e.method === 'captureInput' && e.inputType === 'finishCustom',
    );
    expect(submitCall.pointsCount).toBeGreaterThanOrEqual(100);
    expect(submitCall.pointsCount).toBeLessThanOrEqual(4096);

    guard.assertNoErrors();
  });

  test('시나리오 4: 스크롤 최소 미만 드래그 안내 유지 및 정상 드래그 후 진행 섬 [완료]/[취소]', async ({ page }) => {
    const guard = attachErrorGuard(page);
    await page.setViewportSize({ width: 1280, height: 800 });
    await page.goto('/?screen=overlay&chrome=0');

    // 1) 최소 미만 드래그 → 안내 섬 표시, 오버레이 유지
    const overlay = await enterCustomOverlay(page, '스크롤 캡처', 'scroll');
    await page.mouse.move(320, 320);
    await page.mouse.down();
    await page.mouse.move(324, 324);
    await page.mouse.up();

    await expect(page.locator('.ink-island')).toBeVisible();
    await expect(overlay).toBeVisible();

    // 2) 정상 드래그 → 진행 섬([완료]·[취소]) → [완료] 확정
    await resetPreviewEvents(page);
    await page.mouse.move(260, 200);
    await page.mouse.down();
    await page.mouse.move(580, 440, { steps: 5 });
    await page.mouse.up();

    await expect(overlay).toHaveCount(0);
    const scrollIsland = page.locator('.ink-island');
    await expect(scrollIsland).toBeVisible();

    const finishBtn = scrollIsland.getByRole('button', { name: '완료' });
    const cancelBtn = scrollIsland.getByRole('button', { name: '취소' });
    await expect(finishBtn).toBeVisible();
    await expect(cancelBtn).toBeVisible();

    await finishBtn.click();
    await expect
      .poll(async () => {
        const events = await getPreviewEvents(page);
        return {
          finished: events.some((e) => e.kind === 'call' && e.method === 'run' && e.action === 'capture.scrollFinish'),
          toastSource: events.find((e) => e.kind === 'event' && e.type === 'captureToast')?.toast?.source ?? null,
        };
      })
      .toEqual({ finished: true, toastSource: 'scroll' });

    // 3) 재진입 정상 드래그 → [취소]
    const overlayCancel = await enterCustomOverlay(page, '스크롤 캡처', 'scroll');
    await resetPreviewEvents(page);
    await page.mouse.move(260, 200);
    await page.mouse.down();
    await page.mouse.move(580, 440, { steps: 5 });
    await page.mouse.up();
    await expect(overlayCancel).toHaveCount(0);

    const cancelBtn2 = page.locator('.ink-island').getByRole('button', { name: '취소' });
    await expect(cancelBtn2).toBeVisible();
    await cancelBtn2.click();

    await expect
      .poll(async () => {
        const events = await getPreviewEvents(page);
        return {
          cancelled: events.some((e) => e.kind === 'call' && e.method === 'run' && e.action === 'capture.scrollCancel'),
          hasToast: events.some((e) => e.kind === 'event' && e.type === 'captureToast'),
        };
      })
      .toEqual({ cancelled: true, hasToast: false });

    guard.assertNoErrors();
  });
});
