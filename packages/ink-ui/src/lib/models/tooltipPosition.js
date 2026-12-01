/**
 * 툴바 말풍선 위치 계산(화면 가장자리 잘림·줄바꿈 방지).
 * 툴바 루트 기준 좌표(left, top)와 실제 뷰포트 사각형을 함께 돌려준다.
 * `position: absolute; transform: none;` 기준으로 써야 backdrop-filter/transform 조상에서도 어긋나지 않는다.
 */

/**
 * @param {object} params
 * @param {{ left: number, top: number, right: number, bottom: number, width: number, height: number }} params.buttonRect
 * @param {{ left: number, top: number }} params.barRect
 * @param {{ width: number, height: number }} params.tipSize
 * @param {{ width: number, height: number }} params.viewport
 * @param {number} [params.margin]
 * @param {number} [params.gap]
 * @param {'above' | 'below'} [params.prefer]
 * @returns {{ left: number, top: number, placement: 'above' | 'below', viewportRect: { left: number, top: number, right: number, bottom: number } }}
 */
export function computeToolbarTooltipPosition({
  buttonRect,
  barRect,
  tipSize,
  viewport,
  margin = 8,
  gap = 8,
  prefer = 'above',
}) {
  const vw = Math.max(0, Number(viewport?.width) || 0);
  const vh = Math.max(0, Number(viewport?.height) || 0);
  const w = Math.max(0, Number(tipSize?.width) || 0);
  const h = Math.max(0, Number(tipSize?.height) || 0);
  const m = Math.max(0, Number(margin) || 0);
  const g = Math.max(0, Number(gap) || 0);

  const btnCenterX = buttonRect.left + (buttonRect.width ?? (buttonRect.right - buttonRect.left)) / 2;
  const maxX = Math.max(m, vw - m - w);
  const desiredX = Math.max(m, Math.min(maxX, btnCenterX - w / 2));

  const aboveY = buttonRect.top - g - h;
  const belowY = buttonRect.bottom + g;
  const fitsAbove = aboveY >= m;
  const fitsBelow = belowY + h <= vh - m;

  /** @type {'above' | 'below'} */
  let placement = prefer;
  let rawY;
  if (prefer === 'below') {
    if (fitsBelow || !fitsAbove) {
      placement = 'below';
      rawY = belowY;
    } else {
      placement = 'above';
      rawY = aboveY;
    }
  } else {
    if (fitsAbove || !fitsBelow) {
      placement = 'above';
      rawY = aboveY;
    } else {
      placement = 'below';
      rawY = belowY;
    }
  }

  const maxY = Math.max(m, vh - m - h);
  const desiredY = Math.max(m, Math.min(maxY, rawY));

  return {
    left: desiredX - barRect.left,
    top: desiredY - barRect.top,
    placement,
    viewportRect: {
      left: desiredX,
      top: desiredY,
      right: desiredX + w,
      bottom: desiredY + h,
    },
  };
}
