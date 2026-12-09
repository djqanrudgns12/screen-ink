import { TRAY_POPOVER_WIDTH_PX } from './trayMenu.js';

/**
 * CSS px로 측정한 트레이 카드를 웹뷰 배율에 맞는 물리 픽셀 창 크기로 환산한다.
 * 작업 영역이 좁거나 짧을 때는 상한을 두고, 상한 경계(1~4px)에서의 진동을 막기 위해 히스테리시스를 둔다.
 *
 * @param {{
 *   cardWidth: number,
 *   cardHeight: number,
 *   baseWidth?: number,
 *   bodyScrollHeight?: number,
 *   bodyClientHeight?: number,
 *   dpr?: number,
 *   availWidth?: number,
 *   availHeight?: number,
 *   margin?: number,
 *   minWidth?: number,
 *   minHeight?: number,
 *   wasCapped?: boolean,
 *   unCapHysteresis?: number,
 * }} input
 * @returns {{ width: number, height: number, capped: boolean } | null}
 */
export function computePopoverFit(input) {
  if (!input) return null;
  const {
    cardWidth,
    cardHeight,
    baseWidth = TRAY_POPOVER_WIDTH_PX,
    bodyScrollHeight = 0,
    bodyClientHeight = 0,
    dpr = 1,
    availWidth = 0,
    availHeight = 0,
    margin = 16,
    minWidth = 120,
    minHeight = 200,
    wasCapped = false,
    unCapHysteresis = 4,
  } = input;
  if (!Number.isFinite(cardWidth) || !Number.isFinite(cardHeight) || cardWidth <= 0 || cardHeight <= 0) {
    return null;
  }
  const extraBody = Math.max(0, (bodyScrollHeight || 0) - (bodyClientHeight || 0));
  // 100vw에 잘린 offsetWidth를 창 너비로 되먹이면 다시 열어도 좁은 폭에 고정된다.
  const floorW = Number.isFinite(baseWidth) && baseWidth > 0 ? baseWidth : TRAY_POPOVER_WIDTH_PX;
  const naturalW = Math.max(floorW, Math.ceil(cardWidth));
  const naturalH = Math.ceil(cardHeight + extraBody);
  const clampLimit = (avail, minFloor) => {
    if (!Number.isFinite(avail) || avail <= 0) return Infinity;
    const usable = Math.floor(avail);
    return Math.max(Math.min(minFloor, usable), Math.floor(avail - margin));
  };
  const maxW = clampLimit(availWidth, minWidth);
  const maxH = clampLimit(availHeight, minHeight);
  const width = Math.min(naturalW, maxW);
  const capped = naturalH > maxH || (wasCapped && naturalH > maxH - unCapHysteresis);
  const height = capped ? Math.min(naturalH, maxH) : naturalH;
  return {
    width: Math.ceil(width * dpr),
    height: Math.ceil(height * dpr),
    capped,
  };
}
