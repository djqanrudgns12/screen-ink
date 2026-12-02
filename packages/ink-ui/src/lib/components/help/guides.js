import { GUIDE_PHOTOS } from './guideAssets.js';

/**
 * 사용 설명서 9종 카드 메타데이터 (3×3 실사진 그리드).
 * OS별 단축키 문자열은 state.shortcuts 에서 동적으로 읽으므로 여기에는 OS 키 조합을 하드코딩하지 않는다.
 */
export const HELP_GUIDES = [
  {
    id: 'capture',
    category: 'core',
    photo: GUIDE_PHOTOS.capture,
    icon: 'region',
    shortcutId: 'region',
    staticKey: null,
    tryAction: 'capture.region',
    settingsTab: 'capture',
    i18nPrefix: 'help.capture',
    stepKeys: ['s1', 's2', 's3', 's4'],
    tipKeys: ['t1', 't2', 't3'],
    diagram: [
      { icon: 'shortcuts', labelKey: 'help.capture.d1' },
      { icon: 'region', labelKey: 'help.capture.d2' },
      { icon: 'check-circle', labelKey: 'help.capture.d3' },
    ],
  },
  {
    id: 'markup',
    category: 'core',
    photo: GUIDE_PHOTOS.markup,
    icon: 'rect',
    shortcutId: null,
    staticKey: 'Enter',
    tryAction: 'capture.region',
    settingsTab: 'capture',
    i18nPrefix: 'help.markup',
    stepKeys: ['s1', 's2', 's3', 's4'],
    tipKeys: ['t1', 't2', 't3'],
    diagram: [
      { icon: 'rect', labelKey: 'help.markup.d1' },
      { icon: 'pin', labelKey: 'help.markup.d2' },
      { icon: 'copy', labelKey: 'help.markup.d3' },
    ],
  },
  {
    id: 'record',
    category: 'core',
    photo: GUIDE_PHOTOS.record,
    icon: 'record',
    shortcutId: 'record',
    staticKey: null,
    tryAction: 'record.toggle',
    settingsTab: 'recording',
    i18nPrefix: 'help.record',
    stepKeys: ['s1', 's2', 's3', 's4'],
    tipKeys: ['t1', 't2'],
    diagram: [
      { icon: 'region', labelKey: 'help.record.d1' },
      { icon: 'record', labelKey: 'help.record.d2' },
      { icon: 'folder', labelKey: 'help.record.d3' },
    ],
  },
  {
    id: 'draw',
    category: 'teach',
    photo: GUIDE_PHOTOS.draw,
    icon: 'draw',
    shortcutId: 'draw',
    staticKey: null,
    tryAction: 'draw',
    settingsTab: 'draw',
    i18nPrefix: 'help.draw',
    stepKeys: ['s1', 's2', 's3', 's4'],
    tipKeys: ['t1', 't2', 't3'],
    diagram: [
      { icon: 'draw', labelKey: 'help.draw.d1' },
      { icon: 'pen', labelKey: 'help.draw.d2' },
      { icon: 'restore', labelKey: 'help.draw.d3' },
    ],
  },
  {
    id: 'board',
    category: 'teach',
    photo: GUIDE_PHOTOS.board,
    icon: 'board',
    shortcutId: 'board',
    staticKey: null,
    tryAction: 'board',
    settingsTab: 'draw',
    i18nPrefix: 'help.board',
    stepKeys: ['s1', 's2', 's3', 's4'],
    tipKeys: ['t1', 't2'],
    diagram: [
      { icon: 'board', labelKey: 'help.board.d1' },
      { icon: 'dark', labelKey: 'help.board.d2' },
      { icon: 'save', labelKey: 'help.board.d3' },
    ],
  },
  {
    id: 'zoom',
    category: 'teach',
    photo: GUIDE_PHOTOS.zoom,
    icon: 'zoom',
    shortcutId: 'zoom',
    staticKey: null,
    tryAction: 'zoom',
    settingsTab: 'zoom',
    i18nPrefix: 'help.zoom',
    stepKeys: ['s1', 's2', 's3', 's4'],
    tipKeys: ['t1', 't2', 't3', 't4'],
    diagram: [
      { icon: 'zoom', labelKey: 'help.zoom.d1' },
      { icon: 'slider', labelKey: 'help.zoom.d2' },
      { icon: 'draw', labelKey: 'help.zoom.d3' },
    ],
  },
  {
    id: 'pin',
    category: 'tools',
    photo: GUIDE_PHOTOS.pin,
    icon: 'pin',
    shortcutId: 'pin',
    staticKey: null,
    tryAction: 'pins.fromClipboard',
    settingsTab: 'pin',
    i18nPrefix: 'help.pin',
    stepKeys: ['s1', 's2', 's3'],
    tipKeys: ['t1', 't2'],
    diagram: [
      { icon: 'copy', labelKey: 'help.pin.d1' },
      { icon: 'pin', labelKey: 'help.pin.d2' },
      { icon: 'window', labelKey: 'help.pin.d3' },
    ],
  },
  {
    id: 'timer',
    category: 'tools',
    photo: GUIDE_PHOTOS.timer,
    icon: 'timer',
    shortcutId: 'timer',
    staticKey: null,
    tryAction: 'timer.open',
    settingsTab: 'timer',
    i18nPrefix: 'help.timer',
    stepKeys: ['s1', 's2', 's3'],
    tipKeys: ['t1', 't2'],
    diagram: [
      { icon: 'timer', labelKey: 'help.timer.d1' },
      { icon: 'text', labelKey: 'help.timer.d2' },
      { icon: 'check-circle', labelKey: 'help.timer.d3' },
    ],
  },
  {
    id: 'shortcuts',
    category: 'tools',
    photo: GUIDE_PHOTOS.shortcuts,
    icon: 'shortcuts',
    shortcutId: null,
    staticKey: '?',
    tryAction: null,
    settingsTab: 'shortcuts',
    i18nPrefix: 'help.shortcuts',
    stepKeys: ['s1', 's2', 's3', 's4'],
    tipKeys: ['t1', 't2'],
    diagram: [
      { icon: 'shortcuts', labelKey: 'help.shortcuts.d1' },
      { icon: 'pen', labelKey: 'help.shortcuts.d2' },
      { icon: 'undo', labelKey: 'help.shortcuts.d3' },
    ],
  },
];

export const GUIDES = HELP_GUIDES;

/** 문제 해결 자주 묻는 항목 4종 (단축키·문제 해결 상세 및 사용 설명서 하단에서 함께 표시) */
export const TROUBLESHOOT_ITEMS = [
  { id: 'perm', titleKey: 'help.troubleshoot.item1Title', descKey: 'help.troubleshoot.item1Desc', targetTab: 'general' },
  { id: 'paused', titleKey: 'help.troubleshoot.item2Title', descKey: 'help.troubleshoot.item2Desc', targetTab: 'shortcuts' },
  { id: 'zoom', titleKey: 'help.troubleshoot.item3Title', descKey: 'help.troubleshoot.item3Desc', targetTab: 'zoom' },
  { id: 'reset', titleKey: 'help.troubleshoot.item4Title', descKey: 'help.troubleshoot.item4Desc', targetTab: 'general' },
];

/** 검색 ID(`help:troubleshoot` 등)에서 실제 9종 가이드 ID를 찾는다. */
export function resolveGuideId(rawId) {
  if (!rawId) return null;
  if (rawId === 'troubleshoot') return 'shortcuts';
  return HELP_GUIDES.some((g) => g.id === rawId) ? rawId : null;
}
