// 10종 칠판 240×135 WebP 썸네일 정적 URL 맵 (Vite 오프라인 번들 · CSP 100% 호환).

/** @type {Readonly<Record<import('./boardTemplates.js').BoardTemplateId, string>>} */
export const BOARD_THUMB_URLS = Object.freeze({
  'white-dot': new URL('../assets/boards/white-dot-thumb.webp', import.meta.url).href,
  'white-frame': new URL('../assets/boards/white-frame-thumb.webp', import.meta.url).href,
  'paper-dot': new URL('../assets/boards/paper-dot-thumb.webp', import.meta.url).href,
  'paper-grid': new URL('../assets/boards/paper-grid-thumb.webp', import.meta.url).href,
  'paper-ruled': new URL('../assets/boards/paper-ruled-thumb.webp', import.meta.url).href,
  'green-chalk': new URL('../assets/boards/green-chalk-thumb.webp', import.meta.url).href,
  'green-wood': new URL('../assets/boards/green-wood-thumb.webp', import.meta.url).href,
  'black-slate': new URL('../assets/boards/black-slate-thumb.webp', import.meta.url).href,
  'black-dot': new URL('../assets/boards/black-dot-thumb.webp', import.meta.url).href,
  'blue-dot': new URL('../assets/boards/blue-dot-thumb.webp', import.meta.url).href,
});
