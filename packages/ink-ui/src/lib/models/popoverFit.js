/**
 * 트레이 팝오버 창의 자연 크기를 계산한다(바깥 0px 투명 여백, 변형/스케일 영향 제외).
 * 작업 영역이 좁거나 짧을 때는 상한을 두고, 상한 경계(1~4px)에서의 진동을 막기 위해 히스테리시스를 둔다.
 *
 * @param {{
 *   cardWidth: number,
 *   cardHeight: number,
 *   bodyScrollHeight?: number,
 *   bodyClientHeight?: number,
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
    bodyScrollHeight = 0,
    bodyClientHeight = 0,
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
  const naturalW = Math.ceil(cardWidth);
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
  return {
    width,
    height: capped ? Math.min(naturalH, maxH) : naturalH,
    capped,
  };
}
