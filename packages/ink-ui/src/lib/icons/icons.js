// 슉쇽 맞춤 아이콘 세트(R2-ICON, D1) — 24×24 격자, 둥근 끝·이음, 획 20px 1.60 / 16px 1.75 광학 보정.
// 원본 35종(10-custom-shookshok) + 누락 7종(eyedropper·font·slider·check-circle·warning-triangle·external-link·help-circle) + 채움 변형 8종(*-fill).

/**
 * @typedef {{
 *   tag: 'path' | 'rect' | 'circle' | 'ellipse',
 *   attrs: Record<string, string | number>,
 *   role?: 'stroke' | 'dot' | 'fill' | 'accent' | 'danger',
 * }} IconShape
 * @typedef {{ label: string, labelKey: string, mode?: boolean, shapes: IconShape[] }} IconDef
 */

/** @type {readonly string[]} 기존 F01 24종 순서 유지 + 신규 아이콘 추가 */
export const ICON_NAMES = [
  'region',
  'window',
  'record',
  'draw',
  'zoom',
  'board',
  'pin',
  'restore',
  'folder',
  'shortcuts',
  'settings',
  'info',
  'copy',
  'save',
  'monitor',
  'mic',
  'magnet',
  'dark',
  'delay',
  'eraser',
  'undo',
  'check',
  'warning',
  'quit',
  // 보조 · 주석 · UI 확장 아이콘
  'lock',
  'mic-off',
  'close',
  'rect',
  'ellipse',
  'arrow',
  'pen',
  'marker',
  'mosaic',
  'text',
  'redo',
  'eyedropper',
  'font',
  'slider',
  'check-circle',
  'warning-triangle',
  'external-link',
  'help-circle',
  'window-top',
  'line',
  'trash',
  'window-minimize',
  'window-maximize',
  'window-restore',
  'shield-check',
  'arrow-right',
  'timer',
  'play',
  'chevron-left',
  'image',
  'zap',
  'scan-search',
  'film',
  'pen-tool',
  'sliders-horizontal',
  'presentation',
  'zoom-in',
  'mouse-pointer-2',
  'compass',
  'palette',
  'clock',
  'type',
  'volume-2',
  'folder-open',
  'file-image',
  'history',
  'layout-grid',
  'camera',
  'crop',
  'pencil',
  'sun-moon',
  'power',
  'database',
  'refresh-cw',
  'chevron-down',
  'book-open',
  'file-text',
  'bar-chart',
  'clipboard',
  'select',
  'element',
  'eye',
];

/** "지금 고른 도구"용 채움 변형 11종 */
export const FILL_ICON_NAMES = [
  'rect-fill',
  'ellipse-fill',
  'arrow-fill',
  'line-fill',
  'pen-fill',
  'marker-fill',
  'mosaic-fill',
  'text-fill',
  'eraser-fill',
  'select-fill',
  'element-fill',
];

/** @type {Record<string, IconDef>} */
export const ICONS = {
  // ─────────────── 모드 · 동작 · 트레이 24종 ───────────────
  region: {
    label: '범위 캡처',
    labelKey: 'icon.region',
    mode: true,
    shapes: [
      { tag: 'path', attrs: { d: 'M4 8.5V6a2 2 0 0 1 2-2h2.5M15.5 4H18a2 2 0 0 1 2 2v2.5M20 15.5V18a2 2 0 0 1-2 2h-2.5M8.5 20H6a2 2 0 0 1-2-2v-2.5' } },
      { tag: 'path', attrs: { d: 'M12 9.25v5.5M9.25 12h5.5' } },
    ],
  },
  window: {
    label: '창 캡처',
    labelKey: 'icon.window',
    mode: true,
    shapes: [
      { tag: 'rect', attrs: { x: 3.5, y: 5, width: 17, height: 14, rx: 2.2 } },
      { tag: 'path', attrs: { d: 'M3.5 9.25h17' } },
      { tag: 'circle', role: 'dot', attrs: { cx: 6.3, cy: 7.1, r: 0.85 } },
      { tag: 'circle', role: 'dot', attrs: { cx: 9.1, cy: 7.1, r: 0.85 } },
    ],
  },
  record: {
    label: '화면 녹화',
    labelKey: 'icon.record',
    mode: true,
    shapes: [
      { tag: 'circle', attrs: { cx: 12, cy: 12, r: 8 } },
      { tag: 'circle', role: 'danger', attrs: { cx: 12, cy: 12, r: 3.4 } },
    ],
  },
  draw: {
    label: '그리기',
    labelKey: 'icon.draw',
    mode: true,
    shapes: [
      { tag: 'path', attrs: { d: 'M15 4.2l4.8 4.8L10 18.8H5.2V14z' } },
      { tag: 'path', attrs: { d: 'M13 6.2l4.8 4.8' } },
      { tag: 'path', attrs: { d: 'M4.5 21c2.4 0 3.6-1.4 6-1.4s3.4 1.4 5.5 1.4c1.5 0 2.5-.5 3.5-1.2' } },
    ],
  },
  zoom: {
    label: '확대',
    labelKey: 'icon.zoom',
    mode: true,
    shapes: [
      { tag: 'circle', attrs: { cx: 10.5, cy: 10.5, r: 6.5 } },
      { tag: 'path', attrs: { d: 'M15.5 15.5L20 20' } },
      { tag: 'path', attrs: { d: 'M10.5 8v5M8 10.5h5' } },
    ],
  },
  board: {
    label: '칠판',
    labelKey: 'icon.board',
    mode: true,
    shapes: [
      { tag: 'rect', attrs: { x: 3.5, y: 4.5, width: 17, height: 11, rx: 1.8 } },
      { tag: 'path', attrs: { d: 'M8 20l2-4.5M16 20l-2-4.5M12 15.5V20' } },
    ],
  },
  pin: {
    label: '붙이기',
    labelKey: 'icon.pin',
    shapes: [
      { tag: 'path', attrs: { d: 'M14.5 4l5.5 5.5-2 2-1.5-.5-3.5 3.5.5 2-1.5 1.5-4.5-4.5 1.5-1.5 2 .5 3.5-3.5-.5-1.5z' } },
      { tag: 'path', attrs: { d: 'M8.5 15.5L4 20' } },
    ],
  },
  restore: {
    label: '방금 그리기',
    labelKey: 'icon.restore',
    shapes: [
      { tag: 'path', attrs: { d: 'M4 12a8 8 0 1 0 2.4-5.7L4 8.5' } },
      { tag: 'path', attrs: { d: 'M4 4.2v4.3h4.3' } },
      { tag: 'path', attrs: { d: 'M12 8v4l2.8 1.6' } },
    ],
  },
  folder: {
    label: '저장 폴더',
    labelKey: 'icon.folder',
    shapes: [
      { tag: 'path', attrs: { d: 'M3.5 7.5a2 2 0 0 1 2-2h4l2 2h7a2 2 0 0 1 2 2v7.5a2 2 0 0 1-2 2h-13a2 2 0 0 1-2-2z' } },
    ],
  },
  shortcuts: {
    label: '단축키',
    labelKey: 'icon.shortcuts',
    shapes: [
      { tag: 'rect', attrs: { x: 2.75, y: 6, width: 18.5, height: 12, rx: 2.2 } },
      { tag: 'circle', role: 'dot', attrs: { cx: 6.5, cy: 10, r: 0.85 } },
      { tag: 'circle', role: 'dot', attrs: { cx: 10.1, cy: 10, r: 0.85 } },
      { tag: 'circle', role: 'dot', attrs: { cx: 13.9, cy: 10, r: 0.85 } },
      { tag: 'circle', role: 'dot', attrs: { cx: 17.5, cy: 10, r: 0.85 } },
      { tag: 'path', attrs: { d: 'M7.5 14.2h9' } },
    ],
  },
  settings: {
    label: '설정',
    labelKey: 'icon.settings',
    shapes: [
      { tag: 'path', attrs: { d: 'M4 7.5h8.5M16.5 7.5H20M4 16.5h3.5M11.5 16.5H20' } },
      { tag: 'circle', attrs: { cx: 14.5, cy: 7.5, r: 2 } },
      { tag: 'circle', attrs: { cx: 9.5, cy: 16.5, r: 2 } },
    ],
  },
  info: {
    label: '정보',
    labelKey: 'icon.info',
    shapes: [
      { tag: 'circle', attrs: { cx: 12, cy: 12, r: 8.25 } },
      { tag: 'path', attrs: { d: 'M12 11.2v4.8' } },
      { tag: 'circle', role: 'dot', attrs: { cx: 12, cy: 8.2, r: 0.9 } },
    ],
  },
  copy: {
    label: '복사',
    labelKey: 'icon.copy',
    shapes: [
      { tag: 'rect', attrs: { x: 8.5, y: 8.5, width: 11.5, height: 11.5, rx: 2 } },
      { tag: 'path', attrs: { d: 'M15.5 8.5V6a2 2 0 0 0-2-2H6a2 2 0 0 0-2 2v7.5a2 2 0 0 0 2 2h2.5' } },
    ],
  },
  save: {
    label: '저장',
    labelKey: 'icon.save',
    shapes: [
      { tag: 'path', attrs: { d: 'M12 4v10.5' } },
      { tag: 'path', attrs: { d: 'M8 10.5l4 4 4-4' } },
      { tag: 'path', attrs: { d: 'M4.5 15.5v2.5a2 2 0 0 0 2 2h11a2 2 0 0 0 2-2v-2.5' } },
    ],
  },
  monitor: {
    label: '모니터',
    labelKey: 'icon.monitor',
    shapes: [
      { tag: 'rect', attrs: { x: 3, y: 4.25, width: 18, height: 12, rx: 2 } },
      { tag: 'path', attrs: { d: 'M8.5 19.75h7M12 16.25v3.5' } },
    ],
  },
  mic: {
    label: '마이크',
    labelKey: 'icon.mic',
    shapes: [
      { tag: 'rect', attrs: { x: 9, y: 3.5, width: 6, height: 10, rx: 3 } },
      { tag: 'path', attrs: { d: 'M6.25 10.75a5.75 5.75 0 0 0 11.5 0M12 16.5v4M9 20.5h6' } },
    ],
  },
  magnet: {
    label: '자동 맞춤',
    labelKey: 'icon.magnet',
    shapes: [
      { tag: 'path', attrs: { d: 'M6 4.5h3.8v6.75a2.2 2.2 0 0 0 4.4 0V4.5H18v6.75a6 6 0 0 1-12 0z' } },
      { tag: 'path', attrs: { d: 'M6 8h3.8M14.2 8H18' } },
    ],
  },
  dark: {
    label: '어둡게',
    labelKey: 'icon.dark',
    shapes: [
      { tag: 'path', attrs: { d: 'M19.5 14.2A7.75 7.75 0 1 1 9.8 4.5a6.25 6.25 0 0 0 9.7 9.7z' } },
    ],
  },
  delay: {
    label: '지연 캡처',
    labelKey: 'icon.delay',
    shapes: [
      { tag: 'circle', attrs: { cx: 12, cy: 13, r: 7.25 } },
      { tag: 'path', attrs: { d: 'M12 9.5v3.5l2.5 1.5M9.5 3.5h5M12 3.5v2.2' } },
    ],
  },
  eraser: {
    label: '지우개',
    labelKey: 'icon.eraser',
    shapes: [
      { tag: 'path', attrs: { d: 'M8 19.5l-4-4a1.5 1.5 0 0 1 0-2.1l9.4-9.4a1.5 1.5 0 0 1 2.1 0l4.5 4.5a1.5 1.5 0 0 1 0 2.1L12 19.5z' } },
      { tag: 'path', attrs: { d: 'M9.5 8.5l6 6' } },
      { tag: 'path', attrs: { d: 'M11.5 19.5h8.5' } },
    ],
  },
  undo: {
    label: '되돌리기',
    labelKey: 'icon.undo',
    shapes: [
      { tag: 'path', attrs: { d: 'M8.5 6L4 10.5 8.5 15' } },
      { tag: 'path', attrs: { d: 'M4.5 10.5H14a5.25 5.25 0 0 1 0 10.5h-2.5' } },
    ],
  },
  check: {
    label: '확인',
    labelKey: 'icon.check',
    shapes: [
      { tag: 'path', attrs: { d: 'M5 12.5l4.5 4.5L19 7' } },
    ],
  },
  warning: {
    label: '주의',
    labelKey: 'icon.warning',
    shapes: [
      { tag: 'path', attrs: { d: 'M10.4 4.8L3.4 17a1.8 1.8 0 0 0 1.6 2.7h14a1.8 1.8 0 0 0 1.6-2.7l-7-12.2a1.8 1.8 0 0 0-3.2 0z' } },
      { tag: 'path', attrs: { d: 'M12 10v3.8' } },
      { tag: 'circle', role: 'dot', attrs: { cx: 12, cy: 16.7, r: 0.9 } },
    ],
  },
  quit: {
    label: '끝내기',
    labelKey: 'icon.quit',
    shapes: [
      { tag: 'path', attrs: { d: 'M12 3.75v7.25' } },
      { tag: 'path', attrs: { d: 'M17.5 6.75a7.75 7.75 0 1 1-11 0' } },
    ],
  },

  // ─────────────── 화면 보조 3종 ───────────────
  lock: {
    label: '보호된 화면',
    labelKey: 'icon.lock',
    shapes: [
      { tag: 'rect', attrs: { x: 5, y: 10.5, width: 14, height: 9.25, rx: 2 } },
      { tag: 'path', attrs: { d: 'M8.5 10.5V8a3.5 3.5 0 0 1 7 0v2.5' } },
      { tag: 'circle', role: 'dot', attrs: { cx: 12, cy: 15, r: 0.95 } },
    ],
  },
  'mic-off': {
    label: '마이크 꺼짐',
    labelKey: 'icon.micOff',
    shapes: [
      { tag: 'path', attrs: { d: 'M9 9.5v1a3 3 0 0 0 5.1 2.1M15 10.5V6.5a3 3 0 0 0-5.4-1.8' } },
      { tag: 'path', attrs: { d: 'M6.25 10.75a5.75 5.75 0 0 0 9.6 4.2M17.5 12.2c.16-.47.25-.96.25-1.45M12 16.5v4M9 20.5h6' } },
      { tag: 'path', attrs: { d: 'M4 4l16 16' } },
    ],
  },
  close: {
    label: '닫기',
    labelKey: 'icon.close',
    shapes: [
      { tag: 'path', attrs: { d: 'M6 6l12 12M18 6L6 18' } },
    ],
  },

  // ─────────────── 그리기 도구 8종(35종 포함분) ───────────────
  rect: {
    label: '사각형',
    labelKey: 'icon.rect',
    shapes: [
      { tag: 'rect', attrs: { x: 3.75, y: 5.75, width: 16.5, height: 12.5, rx: 2.2 } },
    ],
  },
  ellipse: {
    label: '타원',
    labelKey: 'icon.ellipse',
    shapes: [
      { tag: 'ellipse', attrs: { cx: 12, cy: 12, rx: 8.25, ry: 6.25 } },
    ],
  },
  arrow: {
    label: '화살표',
    labelKey: 'icon.arrow',
    shapes: [
      { tag: 'path', attrs: { d: 'M5.5 18.5L18.5 5.5' } },
      { tag: 'path', attrs: { d: 'M10.5 5.5h8v8' } },
    ],
  },
  pen: {
    label: '펜',
    labelKey: 'icon.pen',
    shapes: [
      { tag: 'path', attrs: { d: 'M14.5 4.5l5 5L8.5 20.5H3.5v-5z' } },
      { tag: 'path', attrs: { d: 'M12.5 6.5l5 5' } },
    ],
  },
  marker: {
    label: '형광펜',
    labelKey: 'icon.marker',
    shapes: [
      { tag: 'path', attrs: { d: 'M14.5 4l5.5 5.5-7 7-3.5 1.5-2-2 1.5-3.5z' } },
      { tag: 'path', attrs: { d: 'M5 17.5L4 20h3.5l1-1' } },
      { tag: 'path', attrs: { d: 'M12.5 20h7.5' } },
    ],
  },
  mosaic: {
    label: '모자이크',
    labelKey: 'icon.mosaic',
    shapes: [
      { tag: 'rect', attrs: { x: 4, y: 4, width: 16, height: 16, rx: 2 } },
      { tag: 'path', attrs: { d: 'M4 9.33h16M4 14.67h16M9.33 4v16M14.67 4v16' } },
      { tag: 'rect', role: 'fill', attrs: { x: 4.5, y: 4.5, width: 4.6, height: 4.6, opacity: 0.55 } },
      { tag: 'rect', role: 'fill', attrs: { x: 14.9, y: 9.7, width: 4.6, height: 4.6, opacity: 0.55 } },
      { tag: 'rect', role: 'fill', attrs: { x: 9.7, y: 14.9, width: 4.6, height: 4.6, opacity: 0.55 } },
    ],
  },
  text: {
    label: '글자',
    labelKey: 'icon.text',
    shapes: [
      { tag: 'path', attrs: { d: 'M5.5 6.5h13' } },
      { tag: 'path', attrs: { d: 'M5.5 6.5v1.8M18.5 6.5v1.8' } },
      { tag: 'path', attrs: { d: 'M12 6.5v11.5' } },
      { tag: 'path', attrs: { d: 'M9.5 18h5' } },
    ],
  },
  redo: {
    label: '다시 하기',
    labelKey: 'icon.redo',
    shapes: [
      { tag: 'path', attrs: { d: 'M15.5 6L20 10.5 15.5 15' } },
      { tag: 'path', attrs: { d: 'M19.5 10.5H10a5.25 5.25 0 0 0 0 10.5h2.5' } },
    ],
  },

  // ─────────────── 추가 7종(같은 24 격자 규칙) ───────────────
  eyedropper: {
    label: '스포이트',
    labelKey: 'icon.eyedropper',
    shapes: [
      { tag: 'path', attrs: { d: 'M14.2 5.3l4.5 4.5a1.5 1.5 0 0 1 0 2.1l-1.3 1.3-6.6-6.6 1.3-1.3a1.5 1.5 0 0 1 2.1 0z' } },
      { tag: 'path', attrs: { d: 'M9.6 7.8l6.6 6.6' } },
      { tag: 'path', attrs: { d: 'M11.6 9.8L5.2 16.2a1.4 1.4 0 0 0-.4.9v2.4h2.4c.35 0 .7-.14.95-.4l6.4-6.4' } },
      { tag: 'circle', role: 'dot', attrs: { cx: 4.5, cy: 20.5, r: 0.9 } },
    ],
  },
  font: {
    label: '글꼴',
    labelKey: 'icon.font',
    shapes: [
      { tag: 'path', attrs: { d: 'M4 18L8 6.5L12 18' } },
      { tag: 'path', attrs: { d: 'M5.5 14h5' } },
      { tag: 'path', attrs: { d: 'M14.5 12.2a2.6 2.6 0 0 1 5.2.3v5.5' } },
      { tag: 'path', attrs: { d: 'M19.7 14.5h-2.9a2.1 2.1 0 0 0 0 3.5c1.2 0 2.9-.8 2.9-2' } },
    ],
  },
  slider: {
    label: '조절',
    labelKey: 'icon.slider',
    shapes: [
      { tag: 'path', attrs: { d: 'M4 12h6.5M15.5 12H20' } },
      { tag: 'circle', attrs: { cx: 13, cy: 12, r: 2.5 } },
      { tag: 'path', attrs: { d: 'M6 6.5v2M12 6.5v2M18 6.5v2' } },
      { tag: 'path', attrs: { d: 'M6 16.5v1M18 16.5v1' } },
    ],
  },
  'check-circle': {
    label: '완료',
    labelKey: 'icon.checkCircle',
    shapes: [
      { tag: 'circle', attrs: { cx: 12, cy: 12, r: 8.25 } },
      { tag: 'path', attrs: { d: 'M8.5 12.2l2.3 2.3 4.7-4.8' } },
    ],
  },
  'warning-triangle': {
    label: '경고',
    labelKey: 'icon.warningTriangle',
    shapes: [
      { tag: 'path', attrs: { d: 'M10.4 4.8L3.4 17a1.8 1.8 0 0 0 1.6 2.7h14a1.8 1.8 0 0 0 1.6-2.7l-7-12.2a1.8 1.8 0 0 0-3.2 0z' } },
      { tag: 'path', attrs: { d: 'M12 10v3.8' } },
      { tag: 'circle', role: 'dot', attrs: { cx: 12, cy: 16.7, r: 0.9 } },
    ],
  },
  'external-link': {
    label: '외부 링크',
    labelKey: 'icon.externalLink',
    shapes: [
      { tag: 'path', attrs: { d: 'M14 4.5h5.5V10' } },
      { tag: 'path', attrs: { d: 'M19.5 4.5L11 13' } },
      { tag: 'path', attrs: { d: 'M18.5 13.5v4a2 2 0 0 1-2 2h-10a2 2 0 0 1-2-2v-10a2 2 0 0 1 2-2h4' } },
    ],
  },
  'help-circle': {
    label: '도움말',
    labelKey: 'icon.helpCircle',
    shapes: [
      { tag: 'circle', attrs: { cx: 12, cy: 12, r: 8.25 } },
      { tag: 'path', attrs: { d: 'M9.6 9.5a2.4 2.4 0 0 1 4.6.8c0 1.5-2.2 1.9-2.2 3.3' } },
      { tag: 'circle', role: 'dot', attrs: { cx: 12, cy: 16.6, r: 0.9 } },
    ],
  },
  'window-top': {
    label: '창을 맨 위에',
    labelKey: 'integ.icon.windowTop',
    shapes: [
      { tag: 'path', attrs: { d: 'M12.5 7.25H5.7a2.2 2.2 0 0 0-2.2 2.2v9.35a2.2 2.2 0 0 0 2.2 2.2h12.6a2.2 2.2 0 0 0 2.2-2.2v-5.3' } },
      { tag: 'path', attrs: { d: 'M3.5 11.25h9.5' } },
      { tag: 'circle', role: 'dot', attrs: { cx: 6.1, cy: 9.25, r: 0.8 } },
      { tag: 'circle', role: 'dot', attrs: { cx: 8.6, cy: 9.25, r: 0.8 } },
      { tag: 'path', attrs: { d: 'M16.5 3.25l4.25 4.25-1.5 1.5-1.1-.35-2.15 2.15.3 1.4-1.1 1.1-3.4-3.4 1.1-1.1 1.4.3 2.15-2.15-.35-1.1z' } },
      { tag: 'path', attrs: { d: 'M13.5 10.5L10.75 13.25' } },
    ],
  },
  line: {
    label: '직선',
    labelKey: 'integ.icon.line',
    shapes: [
      { tag: 'path', attrs: { d: 'M5.5 18.5L18.5 5.5' } },
    ],
  },
  trash: {
    label: '모두 지우기',
    labelKey: 'integ.icon.trash',
    shapes: [
      { tag: 'path', attrs: { d: 'M4.5 7.25h15' } },
      { tag: 'path', attrs: { d: 'M9.5 7.25V5.4a1.4 1.4 0 0 1 1.4-1.4h2.2a1.4 1.4 0 0 1 1.4 1.4v1.85' } },
      { tag: 'path', attrs: { d: 'M6.75 7.25l.85 11.1a1.75 1.75 0 0 0 1.74 1.65h5.32a1.75 1.75 0 0 0 1.74-1.65l.85-11.1' } },
      { tag: 'path', attrs: { d: 'M10.25 11.2v5.3M13.75 11.2v5.3' } },
    ],
  },

  // ─────────────── 고른 도구용 채움 변형(*-fill 9종) ───────────────
  'line-fill': {
    label: '직선',
    labelKey: 'integ.icon.line',
    shapes: [
      { tag: 'path', attrs: { d: 'M5.5 18.5L18.5 5.5' } },
      { tag: 'circle', role: 'dot', attrs: { cx: 5.5, cy: 18.5, r: 2 } },
      { tag: 'circle', role: 'dot', attrs: { cx: 18.5, cy: 5.5, r: 2 } },
    ],
  },
  'rect-fill': {
    label: '사각형',
    labelKey: 'icon.rect',
    shapes: [
      { tag: 'rect', role: 'fill', attrs: { x: 3.75, y: 5.75, width: 16.5, height: 12.5, rx: 2.2, opacity: 0.34 } },
      { tag: 'rect', attrs: { x: 3.75, y: 5.75, width: 16.5, height: 12.5, rx: 2.2 } },
    ],
  },
  'ellipse-fill': {
    label: '타원',
    labelKey: 'icon.ellipse',
    shapes: [
      { tag: 'ellipse', role: 'fill', attrs: { cx: 12, cy: 12, rx: 8.25, ry: 6.25, opacity: 0.34 } },
      { tag: 'ellipse', attrs: { cx: 12, cy: 12, rx: 8.25, ry: 6.25 } },
    ],
  },
  'arrow-fill': {
    label: '화살표',
    labelKey: 'icon.arrow',
    shapes: [
      { tag: 'path', attrs: { d: 'M5.5 18.5L15.2 8.8' } },
      { tag: 'path', role: 'fill', attrs: { d: 'M18.8 5.2l-7.2 1.9 5.3 5.3z' } },
      { tag: 'path', attrs: { d: 'M18.8 5.2l-7.2 1.9 5.3 5.3z' } },
    ],
  },
  'pen-fill': {
    label: '펜',
    labelKey: 'icon.pen',
    shapes: [
      { tag: 'path', role: 'fill', attrs: { d: 'M14.5 4.5l5 5-9.5 9.5H5v-5z', opacity: 0.34 } },
      { tag: 'path', attrs: { d: 'M14.5 4.5l5 5L8.5 20.5H3.5v-5z' } },
      { tag: 'path', attrs: { d: 'M12.5 6.5l5 5' } },
    ],
  },
  'marker-fill': {
    label: '형광펜',
    labelKey: 'icon.marker',
    shapes: [
      { tag: 'path', role: 'fill', attrs: { d: 'M14.5 4l5.5 5.5-7 7-3.5 1.5-2-2 1.5-3.5z', opacity: 0.34 } },
      { tag: 'path', attrs: { d: 'M14.5 4l5.5 5.5-7 7-3.5 1.5-2-2 1.5-3.5z' } },
      { tag: 'path', attrs: { d: 'M5 17.5L4 20h3.5l1-1' } },
      { tag: 'path', attrs: { d: 'M12.5 20h7.5' } },
    ],
  },
  'mosaic-fill': {
    label: '모자이크',
    labelKey: 'icon.mosaic',
    shapes: [
      { tag: 'rect', role: 'fill', attrs: { x: 4.5, y: 4.5, width: 4.6, height: 4.6 } },
      { tag: 'rect', role: 'fill', attrs: { x: 14.9, y: 4.5, width: 4.6, height: 4.6, opacity: 0.5 } },
      { tag: 'rect', role: 'fill', attrs: { x: 9.7, y: 9.7, width: 4.6, height: 4.6 } },
      { tag: 'rect', role: 'fill', attrs: { x: 14.9, y: 9.7, width: 4.6, height: 4.6 } },
      { tag: 'rect', role: 'fill', attrs: { x: 4.5, y: 14.9, width: 4.6, height: 4.6, opacity: 0.5 } },
      { tag: 'rect', role: 'fill', attrs: { x: 9.7, y: 14.9, width: 4.6, height: 4.6 } },
      { tag: 'rect', attrs: { x: 4, y: 4, width: 16, height: 16, rx: 2 } },
      { tag: 'path', attrs: { d: 'M4 9.33h16M4 14.67h16M9.33 4v16M14.67 4v16' } },
    ],
  },
  'text-fill': {
    label: '글자',
    labelKey: 'icon.text',
    shapes: [
      { tag: 'rect', role: 'fill', attrs: { x: 4, y: 4.5, width: 16, height: 15, rx: 2, opacity: 0.25 } },
      { tag: 'path', attrs: { d: 'M5.5 6.5h13' } },
      { tag: 'path', attrs: { d: 'M5.5 6.5v1.8M18.5 6.5v1.8' } },
      { tag: 'path', attrs: { d: 'M12 6.5v11.5' } },
      { tag: 'path', attrs: { d: 'M9.5 18h5' } },
    ],
  },
  'eraser-fill': {
    label: '지우개',
    labelKey: 'icon.eraser',
    shapes: [
      { tag: 'path', role: 'fill', attrs: { d: 'M8 19.5l-4-4a1.5 1.5 0 0 1 0-2.1l9.4-9.4a1.5 1.5 0 0 1 2.1 0l4.5 4.5a1.5 1.5 0 0 1 0 2.1L12 19.5z', opacity: 0.34 } },
      { tag: 'path', attrs: { d: 'M8 19.5l-4-4a1.5 1.5 0 0 1 0-2.1l9.4-9.4a1.5 1.5 0 0 1 2.1 0l4.5 4.5a1.5 1.5 0 0 1 0 2.1L12 19.5z' } },
      { tag: 'path', attrs: { d: 'M9.5 8.5l6 6' } },
      { tag: 'path', attrs: { d: 'M11.5 19.5h8.5' } },
    ],
  },
  'window-minimize': {
    label: '최소화',
    labelKey: 'icon.windowMinimize',
    shapes: [
      { tag: 'path', attrs: { d: 'M5 12h14' } },
    ],
  },
  'window-maximize': {
    label: '창 크게',
    labelKey: 'icon.windowMaximize',
    shapes: [
      { tag: 'rect', attrs: { x: 5, y: 5, width: 14, height: 14, rx: 2 } },
    ],
  },
  'window-restore': {
    label: '원래 크기로',
    labelKey: 'icon.windowRestore',
    shapes: [
      { tag: 'rect', attrs: { x: 5, y: 8, width: 11, height: 11, rx: 1.8 } },
      { tag: 'path', attrs: { d: 'M8.5 8V6.5A1.5 1.5 0 0 1 10 5h7.5A1.5 1.5 0 0 1 19 6.5V14a1.5 1.5 0 0 1-1.5 1.5H16' } },
    ],
  },
  'shield-check': {
    label: '서명 확인',
    labelKey: 'icon.shieldCheck',
    shapes: [
      { tag: 'path', attrs: { d: 'M12 3.5l7 3v5.2c0 4.5-3 7.8-7 9.1-4-1.3-7-4.6-7-9.1V6.5z' } },
      { tag: 'path', attrs: { d: 'M9.3 12.2l1.9 1.9 3.6-3.7' } },
    ],
  },
  'arrow-right': {
    label: '다음',
    labelKey: 'icon.arrowRight',
    shapes: [
      { tag: 'path', attrs: { d: 'M5 12h14M13 6l6 6-6 6' } },
    ],
  },
  timer: {
    label: '타이머',
    labelKey: 'icon.timer',
    mode: true,
    shapes: [
      { tag: 'path', attrs: { d: 'M9.5 3.5h5M12 3.5v2.2' } },
      { tag: 'circle', attrs: { cx: 12, cy: 13.5, r: 7.2 } },
      { tag: 'path', attrs: { d: 'M12 13.5V9.5M12 13.5l2.8 1.6' } },
    ],
  },
  play: {
    label: '재생',
    labelKey: 'icon.play',
    shapes: [
      { tag: 'path', attrs: { d: 'M8 5.5v13l10.5-6.5z' } },
    ],
  },
  'chevron-left': {
    label: '뒤로',
    labelKey: 'icon.chevronLeft',
    shapes: [
      { tag: 'path', attrs: { d: 'M14.5 6l-6 6 6 6' } },
    ],
  },
  image: {
    label: '이미지',
    labelKey: 'icon.image',
    shapes: [
      { tag: 'rect', attrs: { x: 3, y: 3, width: 18, height: 18, rx: 2 } },
      { tag: 'circle', attrs: { cx: 9, cy: 9, r: 2 } },
      { tag: 'path', attrs: { d: 'm21 15-3.086-3.086a2 2 0 0 0-2.828 0L6 21' } },
    ],
  },
  zap: {
    label: '번개',
    labelKey: 'icon.zap',
    shapes: [
      { tag: 'path', attrs: { d: 'M4 14a1 1 0 0 1-.78-1.63l9.9-10.2a.5.5 0 0 1 .86.46l-1.92 6.02A1 1 0 0 0 13 10h7a1 1 0 0 1 .78 1.63l-9.9 10.2a.5.5 0 0 1-.86-.46l1.92-6.02A1 1 0 0 0 11 14z' } },
    ],
  },
  'scan-search': {
    label: '영역 스캔',
    labelKey: 'icon.scanSearch',
    shapes: [
      { tag: 'path', attrs: { d: 'M3 7V5a2 2 0 0 1 2-2h2M17 3h2a2 2 0 0 1 2 2v2M21 17v2a2 2 0 0 1-2 2h-2M7 21H5a2 2 0 0 1-2-2v-2' } },
      { tag: 'circle', attrs: { cx: 12, cy: 12, r: 3 } },
      { tag: 'path', attrs: { d: 'm16 16-1.9-1.9' } },
    ],
  },
  film: {
    label: '영상 필름',
    labelKey: 'icon.film',
    shapes: [
      { tag: 'rect', attrs: { x: 2, y: 2, width: 20, height: 20, rx: 2.18 } },
      { tag: 'path', attrs: { d: 'M7 2v20M17 2v20M2 12h20M2 7h5M2 17h5M17 17h5M17 7h5' } },
    ],
  },
  'pen-tool': {
    label: '펜 도구',
    labelKey: 'icon.penTool',
    shapes: [
      { tag: 'path', attrs: { d: 'M15.707 21.293a1 1 0 0 1-1.414 0l-1.586-1.586a1 1 0 0 1 0-1.414l5.586-5.586a1 1 0 0 1 1.414 0l1.586 1.586a1 1 0 0 1 0 1.414z' } },
      { tag: 'path', attrs: { d: 'm18 13-1.375-6.874a1 1 0 0 0-.746-.776L3.235 2.028a1 1 0 0 0-1.207 1.207L5.35 15.879a1 1 0 0 0 .776.746L13 18' } },
      { tag: 'path', attrs: { d: 'm2.3 2.3 7.286 7.286' } },
      { tag: 'circle', attrs: { cx: 11, cy: 11, r: 2 } },
    ],
  },
  'sliders-horizontal': {
    label: '조절 슬라이더',
    labelKey: 'icon.slidersHorizontal',
    shapes: [
      { tag: 'path', attrs: { d: 'M21 4h-7M10 4H3M21 12h-9M8 12H3M21 20h-5M12 20H3M14 2v4M8 10v4M16 18v4' } },
    ],
  },
  presentation: {
    label: '칠판 보드',
    labelKey: 'icon.presentation',
    shapes: [
      { tag: 'path', attrs: { d: 'M2 3h20M21 3v11a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V3M7 21l5-5 5 5' } },
    ],
  },
  'zoom-in': {
    label: '확대',
    labelKey: 'icon.zoomIn',
    shapes: [
      { tag: 'circle', attrs: { cx: 11, cy: 11, r: 8 } },
      { tag: 'path', attrs: { d: 'm21 21-4.35-4.35M11 8v6M8 11h6' } },
    ],
  },
  'mouse-pointer-2': {
    label: '마우스 커서',
    labelKey: 'icon.mousePointer2',
    shapes: [
      { tag: 'path', attrs: { d: 'M4.037 4.688a.495.495 0 0 1 .651-.651l16 6.5a.5.5 0 0 1-.063.947l-6.124 1.58a2 2 0 0 0-1.438 1.435l-1.579 6.126a.5.5 0 0 1-.947.063z' } },
    ],
  },
  compass: {
    label: '나침반',
    labelKey: 'icon.compass',
    shapes: [
      { tag: 'circle', attrs: { cx: 12, cy: 12, r: 10 } },
      { tag: 'path', attrs: { d: 'm16.24 7.76-1.804 5.411a2 2 0 0 1-1.265 1.265L7.76 16.24l1.804-5.411a2 2 0 0 1 1.265-1.265z' } },
    ],
  },
  palette: {
    label: '팔레트',
    labelKey: 'icon.palette',
    shapes: [
      { tag: 'circle', attrs: { cx: 13.5, cy: 6.5, r: 0.7 }, role: 'fill' },
      { tag: 'circle', attrs: { cx: 17.5, cy: 10.5, r: 0.7 }, role: 'fill' },
      { tag: 'circle', attrs: { cx: 8.5, cy: 7.5, r: 0.7 }, role: 'fill' },
      { tag: 'circle', attrs: { cx: 6.5, cy: 12.5, r: 0.7 }, role: 'fill' },
      { tag: 'path', attrs: { d: 'M12 2C6.5 2 2 6.5 2 12s4.5 10 10 10c.926 0 1.648-.746 1.648-1.688 0-.437-.18-.835-.437-1.125-.29-.289-.438-.652-.438-1.125a1.64 1.64 0 0 1 1.668-1.668h1.996c3.051 0 5.555-2.503 5.555-5.554C21.965 6.012 17.461 2 12 2z' } },
    ],
  },
  clock: {
    label: '시계',
    labelKey: 'icon.clock',
    shapes: [
      { tag: 'circle', attrs: { cx: 12, cy: 12, r: 10 } },
      { tag: 'path', attrs: { d: 'M12 6v6l4 2' } },
    ],
  },
  type: {
    label: '글꼴 크기',
    labelKey: 'icon.type',
    shapes: [
      { tag: 'path', attrs: { d: 'M4 7V4h16v3M9 20h6M12 4v16' } },
    ],
  },
  'volume-2': {
    label: '소리',
    labelKey: 'icon.volume2',
    shapes: [
      { tag: 'path', attrs: { d: 'M11 4.702a.705.705 0 0 0-1.203-.498L6.413 7.587A1.4 1.4 0 0 1 5.416 8H3a1 1 0 0 0-1 1v6a1 1 0 0 0 1 1h2.416a1.4 1.4 0 0 1 .997.413l3.383 3.384A.705.705 0 0 0 11 19.298z' } },
      { tag: 'path', attrs: { d: 'M15.54 8.46a5 5 0 0 1 0 7.07M19.07 4.93a10 10 0 0 1 0 14.14' } },
    ],
  },
  'folder-open': {
    label: '열린 폴더',
    labelKey: 'icon.folderOpen',
    shapes: [
      { tag: 'path', attrs: { d: 'm6 14 1.5-2.9A2 2 0 0 1 9.24 10H20a2 2 0 0 1 1.94 2.5l-1.54 6a2 2 0 0 1-1.95 1.5H4a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h3.9a2 2 0 0 1 1.69.9l.81 1.2a2 2 0 0 0 1.67.9H18a2 2 0 0 1 2 2v2' } },
    ],
  },
  'file-image': {
    label: '이미지 파일',
    labelKey: 'icon.fileImage',
    shapes: [
      { tag: 'path', attrs: { d: 'M15 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V7Z' } },
      { tag: 'path', attrs: { d: 'M14 2v4a2 2 0 0 0 2 2h4' } },
      { tag: 'circle', attrs: { cx: 10, cy: 12, r: 2 } },
      { tag: 'path', attrs: { d: 'm20 17-1.296-1.296a2.41 2.41 0 0 0-3.408 0L9 22' } },
    ],
  },
  history: {
    label: '보관 기록',
    labelKey: 'icon.history',
    shapes: [
      { tag: 'path', attrs: { d: 'M3 12a9 9 0 1 0 9-9 9.75 9.75 0 0 0-6.74 2.74L3 8' } },
      { tag: 'path', attrs: { d: 'M3 3v5h5M12 7v5l4 2' } },
    ],
  },
  'layout-grid': {
    label: '프리셋 묶음',
    labelKey: 'icon.layoutGrid',
    shapes: [
      { tag: 'rect', attrs: { x: 3, y: 3, width: 7, height: 7, rx: 1 } },
      { tag: 'rect', attrs: { x: 14, y: 3, width: 7, height: 7, rx: 1 } },
      { tag: 'rect', attrs: { x: 14, y: 14, width: 7, height: 7, rx: 1 } },
      { tag: 'rect', attrs: { x: 3, y: 14, width: 7, height: 7, rx: 1 } },
    ],
  },
  camera: {
    label: '카메라',
    labelKey: 'icon.camera',
    shapes: [
      { tag: 'path', attrs: { d: 'M14.5 4h-5L7 7H4a2 2 0 0 0-2 2v9a2 2 0 0 0 2 2h16a2 2 0 0 0 2-2V9a2 2 0 0 0-2-2h-3l-2.5-3z' } },
      { tag: 'circle', attrs: { cx: 12, cy: 13, r: 3 } },
    ],
  },
  crop: {
    label: '화면 비율',
    labelKey: 'icon.crop',
    shapes: [
      { tag: 'path', attrs: { d: 'M6 2v14a2 2 0 0 0 2 2h14M18 22V8a2 2 0 0 0-2-2H2' } },
    ],
  },
  pencil: {
    label: '그리기 도구',
    labelKey: 'icon.pencil',
    shapes: [
      { tag: 'path', attrs: { d: 'M21.174 6.812a1 1 0 0 0-3.986-3.987L3.842 16.174a2 2 0 0 0-.5.83l-1.321 4.352a.5.5 0 0 0 .623.622l4.353-1.32a2 2 0 0 0 .83-.497z' } },
      { tag: 'path', attrs: { d: 'm15 5 4 4' } },
    ],
  },
  'sun-moon': {
    label: '테마',
    labelKey: 'icon.sunMoon',
    shapes: [
      { tag: 'path', attrs: { d: 'M12 8a2.83 2.83 0 0 0 4 4 4 4 0 1 1-4-4' } },
      { tag: 'path', attrs: { d: 'M12 2v2M12 20v2M4.9 4.9l1.4 1.4M17.7 17.7l1.4 1.4M2 12h2M20 12h2M6.3 17.7l-1.4 1.4M19.1 4.9l-1.4 1.4' } },
    ],
  },
  power: {
    label: '실행',
    labelKey: 'icon.power',
    shapes: [
      { tag: 'path', attrs: { d: 'M12 2v10M18.4 6.6a9 9 0 1 1-12.77.04' } },
    ],
  },
  database: {
    label: '저장 데이터',
    labelKey: 'icon.database',
    shapes: [
      { tag: 'ellipse', attrs: { cx: 12, cy: 5, rx: 9, ry: 3 } },
      { tag: 'path', attrs: { d: 'M3 5v14a9 3 0 0 0 18 0V5' } },
      { tag: 'path', attrs: { d: 'M3 12a9 3 0 0 0 18 0' } },
    ],
  },
  'refresh-cw': {
    label: '업데이트 확인',
    labelKey: 'icon.refreshCw',
    shapes: [
      { tag: 'path', attrs: { d: 'M3 12a9 9 0 0 1 9-9 9.75 9.75 0 0 1 6.74 2.74L21 8' } },
      { tag: 'path', attrs: { d: 'M21 3v5h-5M21 12a9 9 0 0 1-9 9 9.75 9.75 0 0 1-6.74-2.74L3 16' } },
      { tag: 'path', attrs: { d: 'M8 16H3v5' } },
    ],
  },
  'chevron-down': {
    label: '펼치기',
    labelKey: 'icon.chevronDown',
    shapes: [
      { tag: 'path', attrs: { d: 'm6 9 6 6 6-6' } },
    ],
  },
  'book-open': {
    label: '사용 안내서',
    labelKey: 'icon.bookOpen',
    shapes: [
      { tag: 'path', attrs: { d: 'M12 7v14' } },
      { tag: 'path', attrs: { d: 'M3 18a1 1 0 0 1-1-1V4a1 1 0 0 1 1-1h5a4 4 0 0 1 4 4 4 4 0 0 1 4-4h5a1 1 0 0 1 1 1v13a1 1 0 0 1-1 1h-6a3 3 0 0 0-3 3 3 3 0 0 0-3-3z' } },
    ],
  },
  'file-text': {
    label: '문서 및 약관',
    labelKey: 'icon.fileText',
    shapes: [
      { tag: 'path', attrs: { d: 'M15 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V7Z' } },
      { tag: 'path', attrs: { d: 'M14 2v4a2 2 0 0 0 2 2h4' } },
      { tag: 'path', attrs: { d: 'M10 9H8M16 13H8M16 17H8' } },
    ],
  },
  'bar-chart': {
    label: '통계',
    labelKey: 'icon.barChart',
    shapes: [
      { tag: 'path', attrs: { d: 'M4 19.5h16' } },
      { tag: 'rect', attrs: { x: 5.5, y: 12, width: 3, height: 5, rx: 1 } },
      { tag: 'rect', attrs: { x: 10.5, y: 7.5, width: 3, height: 9.5, rx: 1 } },
      { tag: 'rect', attrs: { x: 15.5, y: 4.5, width: 3, height: 12.5, rx: 1 } },
    ],
  },
  clipboard: {
    label: '클립보드 보관함',
    labelKey: 'icon.clipboard',
    mode: true,
    shapes: [
      { tag: 'rect', attrs: { x: 8.5, y: 3.25, width: 7, height: 3.5, rx: 1.2 } },
      { tag: 'path', attrs: { d: 'M8.5 5H6.8A2.3 2.3 0 0 0 4.5 7.3v11.4A2.3 2.3 0 0 0 6.8 21h10.4a2.3 2.3 0 0 0 2.3-2.3V7.3A2.3 2.3 0 0 0 17.2 5h-1.7' } },
      { tag: 'path', attrs: { d: 'M8.25 11.25h7.5M8.25 15h4.25' } },
      { tag: 'circle', role: 'accent', attrs: { cx: 16.2, cy: 15.6, r: 1.65 } },
    ],
  },
  select: {
    label: '선택',
    labelKey: 'icon.select',
    shapes: [
      { tag: 'path', attrs: { d: 'M5 4l13 6-5.5 2L10 18z' } },
      { tag: 'path', attrs: { d: 'M12.5 12l4.5 4.5' } },
    ],
  },
  'select-fill': {
    label: '선택',
    labelKey: 'icon.select',
    shapes: [
      { tag: 'path', attrs: { d: 'M5 4l13 6-5.5 2L10 18z' }, role: 'fill' },
      { tag: 'path', attrs: { d: 'M12.5 12l4.5 4.5' } },
    ],
  },
  element: {
    label: '요소·스티커',
    labelKey: 'icon.element',
    shapes: [
      { tag: 'rect', attrs: { x: 4, y: 11.5, width: 8, height: 8, rx: 2 } },
      { tag: 'circle', attrs: { cx: 15.5, cy: 15.5, r: 4 } },
      { tag: 'path', attrs: { d: 'M9 4.5l1.6 3.1 3.4.5-2.5 2.4.6 3.4L9 12.3l-3.1 1.6.6-3.4L4 8.1l3.4-.5z' } },
    ],
  },
  'element-fill': {
    label: '요소·스티커',
    labelKey: 'icon.element',
    shapes: [
      { tag: 'rect', attrs: { x: 4, y: 11.5, width: 8, height: 8, rx: 2 }, role: 'fill' },
      { tag: 'circle', attrs: { cx: 15.5, cy: 15.5, r: 4 }, role: 'fill' },
      { tag: 'path', attrs: { d: 'M9 4.5l1.6 3.1 3.4.5-2.5 2.4.6 3.4L9 12.3l-3.1 1.6.6-3.4L4 8.1l3.4-.5z' }, role: 'fill' },
    ],
  },
  eye: {
    label: '미리보기',
    labelKey: 'icon.eye',
    shapes: [
      { tag: 'path', attrs: { d: 'M2.5 12s3.6-6.25 9.5-6.25S21.5 12 21.5 12s-3.6 6.25-9.5 6.25S2.5 12 2.5 12z' } },
      { tag: 'circle', attrs: { cx: 12, cy: 12, r: 2.75 } },
    ],
  },
};
