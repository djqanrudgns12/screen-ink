// 외부 서식 팝업(ink-pinbar) 4단계 배치 모델(Below -> Above -> Right -> Left -> BottomEdgeDocked).
// Rust `ink_domain::pin::place_pin_toolbar`와 동일한 계약을 따른다.

/**
 * @param {{
 *   cardRect: {x:number, y:number, w:number, h:number},
 *   anchorRect?: {x:number, y:number, w:number, h:number} | null,
 *   workRect: {x:number, y:number, w:number, h:number},
 *   barSize: {w:number, h:number},
 *   subSize?: {w:number, h:number} | null,
 *   gap?: number,
 *   pad?: number,
 *   subGap?: number,
 *   preferredSide?: string | null,
 * }} input
 */
export function placePinToolbar(input) {
  const EDGE = 8;
  const gap = input.gap ?? 10;
  const pad = input.pad ?? 24;
  const subGap = input.subGap ?? 6;
  const card = input.cardRect;
  const work = input.workRect;
  const barW = Math.max(120, input.barSize.w);
  const barH = Math.max(32, input.barSize.h);
  const sub = input.subSize ? { w: Math.max(80, input.subSize.w), h: Math.max(40, input.subSize.h) } : null;

  const usableLeft = work.x + EDGE;
  const usableTop = work.y + EDGE;
  const usableRight = Math.max(usableLeft + barW, work.x + work.w - EDGE);
  const usableBottom = Math.max(usableTop + barH, work.y + work.h - EDGE);
  const clampX = (x, w) => Math.min(Math.max(x, usableLeft), Math.max(usableLeft, usableRight - w));
  const clampY = (y, h) => Math.min(Math.max(y, usableTop), Math.max(usableTop, usableBottom - h));

  const anchorCx = input.anchorRect ? input.anchorRect.x + input.anchorRect.w / 2 : card.x + card.w / 2;
  const anchorCy = input.anchorRect ? input.anchorRect.y + input.anchorRect.h / 2 : card.y + card.h / 2;
  const extraH = sub ? sub.h + subGap : 0;
  const maxW = sub ? Math.max(barW, sub.w) : barW;

  const fitsBelow = card.y + card.h + gap + barH + extraH <= usableBottom + 0.5;
  const fitsAbove = card.y - gap - barH - extraH >= usableTop - 0.5;
  const fitsRight = card.x + card.w + gap + maxW <= usableRight + 0.5;
  const fitsLeft = card.x - gap - maxW >= usableLeft - 0.5;

  let side = 'bottomEdgeDocked';
  if (input.preferredSide === 'below' && fitsBelow) side = 'below';
  else if (input.preferredSide === 'above' && fitsAbove) side = 'above';
  else if (input.preferredSide === 'right' && fitsRight) side = 'right';
  else if (input.preferredSide === 'left' && fitsLeft) side = 'left';
  else if (fitsBelow) side = 'below';
  else if (fitsAbove) side = 'above';
  else if (fitsRight) side = 'right';
  else if (fitsLeft) side = 'left';

  let subDir = 'down';
  let barX = 0;
  let barY = 0;
  if (side === 'below') {
    barX = clampX(anchorCx - barW / 2, barW);
    barY = card.y + card.h + gap;
    subDir = 'down';
  } else if (side === 'above') {
    barX = clampX(anchorCx - barW / 2, barW);
    barY = card.y - gap - barH;
    subDir = 'up';
  } else if (side === 'right') {
    barX = card.x + card.w + gap;
    barY = clampY(anchorCy - barH / 2, barH);
    subDir = barY + barH + extraH <= usableBottom + 0.5 || barY - extraH < usableTop ? 'down' : 'up';
  } else if (side === 'left') {
    barX = card.x - gap - barW;
    barY = clampY(anchorCy - barH / 2, barH);
    subDir = barY + barH + extraH <= usableBottom + 0.5 || barY - extraH < usableTop ? 'down' : 'up';
  } else {
    barX = clampX(anchorCx - barW / 2, barW);
    barY = Math.max(usableTop, usableBottom - barH);
    subDir = 'up';
  }

  let subRect = null;
  if (sub) {
    let sx = clampX(barX + barW / 2 - sub.w / 2, sub.w);
    if (side === 'right') sx = Math.max(card.x + card.w + gap, Math.min(usableRight - sub.w, sx));
    if (side === 'left') sx = Math.max(usableLeft, Math.min(card.x - gap - sub.w, sx));
    const sy = subDir === 'down' ? barY + barH + subGap : barY - subGap - sub.h;
    subRect = { x: sx, y: sy, w: sub.w, h: sub.h };
  }

  const vx = subRect ? Math.min(barX, subRect.x) : barX;
  const vy = subRect ? Math.min(barY, subRect.y) : barY;
  const vr = subRect ? Math.max(barX + barW, subRect.x + subRect.w) : barX + barW;
  const vb = subRect ? Math.max(barY + barH, subRect.y + subRect.h) : barY + barH;

  const windowRect = {
    x: Math.round(vx - pad),
    y: Math.round(vy - pad),
    w: Math.ceil(vr - vx + pad * 2),
    h: Math.ceil(vb - vy + pad * 2),
  };

  return {
    windowRect,
    barOffset: { x: barX - windowRect.x, y: barY - windowRect.y },
    subOffset: subRect ? { x: subRect.x - windowRect.x, y: subRect.y - windowRect.y } : null,
    side,
    subDir,
  };
}
