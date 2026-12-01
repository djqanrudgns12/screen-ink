import { expect } from '@playwright/test';

/**
 * 콘솔 오류와 처리되지 않은 페이지 예외를 수집한다.
 * 각 시나리오 끝에서 0건임을 단언할 때 사용한다.
 * @param {import('@playwright/test').Page} page
 */
export function attachErrorGuard(page) {
  /** @type {string[]} */
  const errors = [];

  const onConsole = (msg) => {
    if (msg.type() === 'error') {
      errors.push(`[console.error] ${msg.text()}`);
    }
  };
  const onPageError = (err) => {
    errors.push(`[pageerror] ${err?.message ?? String(err)}`);
  };

  page.on('console', onConsole);
  page.on('pageerror', onPageError);

  return {
    errors,
    assertNoErrors() {
      expect(errors, `예상치 못한 콘솔/페이지 오류: ${errors.join(' | ')}`).toEqual([]);
    },
    dispose() {
      page.off('console', onConsole);
      page.off('pageerror', onPageError);
    },
  };
}

/**
 * 미리보기 하네스가 기록한 클라이언트 이벤트 목록을 읽는다.
 * @param {import('@playwright/test').Page} page
 */
export async function getPreviewEvents(page) {
  return page.evaluate(() => {
    const w = /** @type {any} */ (window);
    return Array.isArray(w.__inkPreviewEvents) ? w.__inkPreviewEvents : [];
  });
}

/**
 * 미리보기 이벤트 버퍼를 비운다.
 * @param {import('@playwright/test').Page} page
 */
export async function resetPreviewEvents(page) {
  await page.evaluate(() => {
    const w = /** @type {any} */ (window);
    w.__inkPreviewResetEvents?.();
  });
}

/**
 * 요소가 뷰포트 안쪽에 온전히 들어와 있는지 검증한다.
 * @param {import('@playwright/test').Page} page
 * @param {import('@playwright/test').Locator} locator
 * @param {number} [tolerance=1]
 */
export async function assertWithinViewport(page, locator, tolerance = 1) {
  const viewport = page.viewportSize();
  expect(viewport, '뷰포트 크기가 정의되어 있어야 한다').toBeTruthy();
  const box = await locator.boundingBox();
  expect(box, '요소 경계 상자를 구할 수 있어야 한다').toBeTruthy();
  expect(box.x).toBeGreaterThanOrEqual(-tolerance);
  expect(box.y).toBeGreaterThanOrEqual(-tolerance);
  expect(box.x + box.width).toBeLessThanOrEqual(viewport.width + tolerance);
  expect(box.y + box.height).toBeLessThanOrEqual(viewport.height + tolerance);
}

/**
 * 컨테이너 안의 버튼·텍스트 요소가 가로 잘림(overflow) 없이 배치됐는지 검증한다.
 * @param {import('@playwright/test').Locator} container
 * @param {string} [itemSelector='button, [role="menuitem"], [role="radio"]']
 */
export async function assertNoClippedItems(container, itemSelector = 'button, [role="menuitem"], [role="radio"]') {
  const report = await container.evaluate((el, sel) => {
    const cRect = el.getBoundingClientRect();
    const problems = [];
    if (el.scrollWidth > el.clientWidth + 2) {
      problems.push(`컨테이너 가로 넘침: scrollWidth=${el.scrollWidth}, clientWidth=${el.clientWidth}`);
    }
    const items = el.querySelectorAll(sel);
    for (const item of items) {
      const style = getComputedStyle(item);
      if (style.display === 'none' || style.visibility === 'hidden') continue;
      const r = item.getBoundingClientRect();
      if (r.width === 0 || r.height === 0) continue;
      if (item.scrollWidth > item.clientWidth + 2) {
        problems.push(`텍스트 잘림("${item.textContent?.trim()}"): scrollWidth=${item.scrollWidth} > clientWidth=${item.clientWidth}`);
      }
      if (r.left < cRect.left - 2 || r.right > cRect.right + 2) {
        problems.push(`경계 이탈("${item.textContent?.trim()}"): item=[${r.left.toFixed(1)}, ${r.right.toFixed(1)}], container=[${cRect.left.toFixed(1)}, ${cRect.right.toFixed(1)}]`);
      }
    }
    return problems;
  }, itemSelector);

  expect(report, `잘림 또는 넘침 발견: ${report.join('; ')}`).toEqual([]);
}
