/** @typedef {{x: number, y: number, width: number, height: number}} IslandBounds */

/** 그림자를 제외한 본체의 창 안 논리 좌표를, 숨김을 포함해 달라질 때만 보낸다.
 * @param {(bounds: IslandBounds | null) => void} send
 */
export function createIslandBoundsReporter(send) {
  /** @type {IslandBounds | null | undefined} */
  let previous;
  /** @param {IslandBounds | null} rect */
  return (rect) => {
    const next = rect && rect.width > 0 && rect.height > 0
      ? { x: rect.x, y: rect.y, width: rect.width, height: rect.height }
      : null;
    if (previous === next || (previous && next && previous.x === next.x && previous.y === next.y
      && previous.width === next.width && previous.height === next.height)) return;
    previous = next;
    send(next);
  };
}
