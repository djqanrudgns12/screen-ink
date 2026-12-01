// 8방향 리사이즈 핸들 · 커서 · 코너 비례 폰트 크기 · HUD 문자열 순수 모델.

export const RESIZE_DIRS = Object.freeze(['n', 's', 'e', 'w', 'ne', 'nw', 'se', 'sw']);

export const HANDLE_CURSORS = Object.freeze({
  n: 'ns-resize',
  s: 'ns-resize',
  e: 'ew-resize',
  w: 'ew-resize',
  ne: 'nesw-resize',
  sw: 'nesw-resize',
  nw: 'nwse-resize',
  se: 'nwse-resize',
});

/** @param {string} dir */
export function isCornerDir(dir) {
  return dir === 'ne' || dir === 'nw' || dir === 'se' || dir === 'sw';
}

/**
 * 코너 드래그 중 창 가로 배율에 비례해 벡터 글자 크기를 계산한다(10~96px).
 * @param {number} startFontPx
 * @param {number} startW
 * @param {number} curW
 */
export function computeCornerFontScale(startFontPx, startW, curW) {
  const base = Number(startFontPx) || 13;
  const sw = Math.max(1, Number(startW) || 1);
  const cw = Math.max(1, Number(curW) || sw);
  const next = base * (cw / sw);
  return Math.min(96, Math.max(10, Math.round(next * 10) / 10));
}

/**
 * 핸들 호버 힌트 번역 키 반환.
 * @param {'image'|'color'|'text'} kind
 * @param {string} dir
 */
export function getHandleHintKey(kind, dir) {
  if (kind === 'text') {
    return isCornerDir(dir) ? 'pin.resize.hintTextCorner' : 'pin.resize.hintTextEdge';
  }
  return 'pin.resize.hintLocked';
}

/**
 * 드래그 중 HUD 문구 조립.
 * @param {{ kind: 'image'|'color'|'text', dir: string, w: number, h: number, scalePct?: number, snapped100?: boolean, aspectFree?: boolean, fontPx?: number, t: (key: string) => string }} opts
 */
export function formatResizeHud(opts) {
  const w = Math.round(opts.w ?? 0);
  const h = Math.round(opts.h ?? 0);
  const t = opts.t ?? ((k) => k);
  if (opts.kind === 'text') {
    const corner = isCornerDir(opts.dir);
    if (corner && !opts.aspectFree && opts.fontPx != null) {
      return `${Math.round(opts.fontPx)}px · ${w} × ${h}`;
    }
    return `${w} × ${h} · ${t('pin.resize.boxOnly')}`;
  }
  const pct = Math.round(opts.scalePct ?? 100);
  const base = `${w} × ${h} · ${pct}%`;
  return opts.aspectFree ? `${base} · ${t('pin.resize.freeAspect')}` : base;
}
