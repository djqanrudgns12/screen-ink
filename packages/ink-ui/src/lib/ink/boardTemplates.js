// 10종 칠판 템플릿 단일 SSOT (라이트 5종 : 다크 5종 대칭) — DOM 의존 0.

/**
 * @typedef {'white-dot' | 'white-frame' | 'paper-dot' | 'paper-grid' | 'paper-ruled'
 *   | 'green-chalk' | 'green-wood' | 'black-slate' | 'black-dot' | 'blue-dot'} BoardTemplateId
 * @typedef {'frame' | BoardTemplateId} InkBackground
 * @typedef {'light' | 'dark'} BoardTone
 * @typedef {'vector-over-material' | 'nine-slice-frame' | 'aspect-bucket-master'} BoardRenderStrategy
 *
 * @typedef {Object} BoardPatternSpec
 * @property {'dot' | 'dot-border' | 'grid' | 'ruled' | 'none'} kind
 * @property {number} [step]
 * @property {number} [radius]
 * @property {string} [color]
 * @property {number} [minor]
 * @property {number} [major]
 * @property {string} [minorColor]
 * @property {string} [majorColor]
 * @property {string} [borderColor]
 * @property {number} [baseStep]
 *
 * @typedef {Object} BoardTemplateMeta
 * @property {BoardTemplateId} id
 * @property {'whiteboard' | 'chalkboard' | 'blackboard' | 'paper' | 'blueprint'} group
 * @property {string} groupI18nKey
 * @property {string} labelI18nKey
 * @property {string} shortLabelI18nKey
 * @property {BoardTone} tone
 * @property {BoardRenderStrategy} strategy
 * @property {string} fallbackHex
 * @property {number} markerAlpha
 * @property {'source-over' | 'multiply'} markerBlend
 * @property {string} recommendedColor
 * @property {string} recommendedMarkerColor
 * @property {readonly string[]} recommendedPalette
 * @property {string} selectionColor
 * @property {string} eraserRingColor
 * @property {string} textOutlineColor
 * @property {number} [slicePx]
 * @property {BoardPatternSpec} pattern
 */

export const DEFAULT_LIGHT_BOARD_ID = 'white-dot';
export const DEFAULT_DARK_BOARD_ID = 'black-slate';
export const DEFAULT_BOARD_ID = DEFAULT_LIGHT_BOARD_ID;

/** @type {readonly BoardTemplateId[]} */
export const LIGHT_BOARD_IDS = Object.freeze([
  'white-dot',
  'white-frame',
  'paper-dot',
  'paper-grid',
  'paper-ruled',
]);

/** @type {readonly BoardTemplateId[]} */
export const DARK_BOARD_IDS = Object.freeze([
  'green-chalk',
  'green-wood',
  'black-slate',
  'black-dot',
  'blue-dot',
]);

/** @type {readonly BoardTemplateId[]} */
export const BOARD_TEMPLATE_IDS = Object.freeze([...LIGHT_BOARD_IDS, ...DARK_BOARD_IDS]);

/** 레거시 2종 ID 매핑. @type {Readonly<Record<string, BoardTemplateId>>} */
export const LEGACY_BOARD_ALIASES = Object.freeze({
  white: 'white-dot',
  black: 'black-slate',
});

const LIGHT_PALETTE = Object.freeze(['K', 'NV', 'BR', 'B', 'R']);
const DARK_PALETTE = Object.freeze(['W', 'LY', 'SB', 'Y', 'O']);

/** @type {readonly BoardTemplateMeta[]} */
export const BOARD_TEMPLATES = Object.freeze([
  Object.freeze({
    id: 'white-dot',
    group: 'whiteboard',
    groupI18nKey: 'board.group.whiteboard',
    labelI18nKey: 'board.template.whiteDot',
    shortLabelI18nKey: 'board.short.whiteDot',
    tone: 'light',
    strategy: 'vector-over-material',
    fallbackHex: '#ECF1F2',
    markerAlpha: 0.48,
    markerBlend: 'source-over',
    recommendedColor: 'K',
    recommendedMarkerColor: 'Y',
    recommendedPalette: LIGHT_PALETTE,
    selectionColor: '#C26204',
    eraserRingColor: '#1A1A1A',
    textOutlineColor: 'rgba(26, 26, 26, 0.38)',
    pattern: Object.freeze({ kind: 'dot', step: 28, radius: 1.15, color: 'rgba(130, 145, 165, 0.42)' }),
  }),
  Object.freeze({
    id: 'white-frame',
    group: 'whiteboard',
    groupI18nKey: 'board.group.whiteboard',
    labelI18nKey: 'board.template.whiteFrame',
    shortLabelI18nKey: 'board.short.whiteFrame',
    tone: 'light',
    strategy: 'nine-slice-frame',
    fallbackHex: '#F1F5F6',
    markerAlpha: 0.48,
    markerBlend: 'source-over',
    recommendedColor: 'K',
    recommendedMarkerColor: 'Y',
    recommendedPalette: LIGHT_PALETTE,
    selectionColor: '#C26204',
    eraserRingColor: '#1A1A1A',
    textOutlineColor: 'rgba(26, 26, 26, 0.38)',
    slicePx: 20,
    pattern: Object.freeze({ kind: 'none' }),
  }),
  Object.freeze({
    id: 'paper-dot',
    group: 'paper',
    groupI18nKey: 'board.group.paper',
    labelI18nKey: 'board.template.paperDot',
    shortLabelI18nKey: 'board.short.paperDot',
    tone: 'light',
    strategy: 'vector-over-material',
    fallbackHex: '#F8F4E8',
    markerAlpha: 0.48,
    markerBlend: 'source-over',
    recommendedColor: 'K',
    recommendedMarkerColor: 'Y',
    recommendedPalette: LIGHT_PALETTE,
    selectionColor: '#C26204',
    eraserRingColor: '#1A1A1A',
    textOutlineColor: 'rgba(26, 26, 26, 0.38)',
    pattern: Object.freeze({ kind: 'dot', step: 28, radius: 1.15, color: 'rgba(155, 143, 122, 0.45)' }),
  }),
  Object.freeze({
    id: 'paper-grid',
    group: 'paper',
    groupI18nKey: 'board.group.paper',
    labelI18nKey: 'board.template.paperGrid',
    shortLabelI18nKey: 'board.short.paperGrid',
    tone: 'light',
    strategy: 'vector-over-material',
    fallbackHex: '#F3EFE5',
    markerAlpha: 0.48,
    markerBlend: 'source-over',
    recommendedColor: 'K',
    recommendedMarkerColor: 'Y',
    recommendedPalette: LIGHT_PALETTE,
    selectionColor: '#C26204',
    eraserRingColor: '#1A1A1A',
    textOutlineColor: 'rgba(26, 26, 26, 0.38)',
    pattern: Object.freeze({
      kind: 'grid',
      minor: 24,
      major: 120,
      minorColor: 'rgba(162, 152, 134, 0.24)',
      majorColor: 'rgba(145, 134, 114, 0.42)',
    }),
  }),
  Object.freeze({
    id: 'paper-ruled',
    group: 'paper',
    groupI18nKey: 'board.group.paper',
    labelI18nKey: 'board.template.paperRuled',
    shortLabelI18nKey: 'board.short.paperRuled',
    tone: 'light',
    strategy: 'vector-over-material',
    fallbackHex: '#F5F1E6',
    markerAlpha: 0.48,
    markerBlend: 'source-over',
    recommendedColor: 'K',
    recommendedMarkerColor: 'Y',
    recommendedPalette: LIGHT_PALETTE,
    selectionColor: '#C26204',
    eraserRingColor: '#1A1A1A',
    textOutlineColor: 'rgba(26, 26, 26, 0.38)',
    pattern: Object.freeze({ kind: 'ruled', baseStep: 36, color: 'rgba(150, 141, 124, 0.34)' }),
  }),
  Object.freeze({
    id: 'green-chalk',
    group: 'chalkboard',
    groupI18nKey: 'board.group.chalkboard',
    labelI18nKey: 'board.template.greenChalk',
    shortLabelI18nKey: 'board.short.greenChalk',
    tone: 'dark',
    strategy: 'aspect-bucket-master',
    fallbackHex: '#214637',
    markerAlpha: 0.40,
    markerBlend: 'source-over',
    recommendedColor: 'W',
    recommendedMarkerColor: 'Y',
    recommendedPalette: DARK_PALETTE,
    selectionColor: '#FF9F0A',
    eraserRingColor: '#FFFFFF',
    textOutlineColor: 'rgba(255, 255, 255, 0.44)',
    pattern: Object.freeze({ kind: 'none' }),
  }),
  Object.freeze({
    id: 'green-wood',
    group: 'chalkboard',
    groupI18nKey: 'board.group.chalkboard',
    labelI18nKey: 'board.template.greenWood',
    shortLabelI18nKey: 'board.short.greenWood',
    tone: 'dark',
    strategy: 'nine-slice-frame',
    fallbackHex: '#243B2E',
    markerAlpha: 0.40,
    markerBlend: 'source-over',
    recommendedColor: 'W',
    recommendedMarkerColor: 'Y',
    recommendedPalette: DARK_PALETTE,
    selectionColor: '#FF9F0A',
    eraserRingColor: '#FFFFFF',
    textOutlineColor: 'rgba(255, 255, 255, 0.44)',
    slicePx: 20,
    pattern: Object.freeze({ kind: 'none' }),
  }),
  Object.freeze({
    id: 'black-slate',
    group: 'blackboard',
    groupI18nKey: 'board.group.blackboard',
    labelI18nKey: 'board.template.blackSlate',
    shortLabelI18nKey: 'board.short.blackSlate',
    tone: 'dark',
    strategy: 'aspect-bucket-master',
    fallbackHex: '#232322',
    markerAlpha: 0.45,
    markerBlend: 'source-over',
    recommendedColor: 'W',
    recommendedMarkerColor: 'Y',
    recommendedPalette: DARK_PALETTE,
    selectionColor: '#FF9F0A',
    eraserRingColor: '#FFFFFF',
    textOutlineColor: 'rgba(255, 255, 255, 0.44)',
    pattern: Object.freeze({ kind: 'none' }),
  }),
  Object.freeze({
    id: 'black-dot',
    group: 'blackboard',
    groupI18nKey: 'board.group.blackboard',
    labelI18nKey: 'board.template.blackDot',
    shortLabelI18nKey: 'board.short.blackDot',
    tone: 'dark',
    strategy: 'vector-over-material',
    fallbackHex: '#101418',
    markerAlpha: 0.45,
    markerBlend: 'source-over',
    recommendedColor: 'W',
    recommendedMarkerColor: 'Y',
    recommendedPalette: DARK_PALETTE,
    selectionColor: '#FF9F0A',
    eraserRingColor: '#FFFFFF',
    textOutlineColor: 'rgba(255, 255, 255, 0.44)',
    pattern: Object.freeze({ kind: 'dot', step: 28, radius: 1.1, color: 'rgba(155, 168, 185, 0.24)' }),
  }),
  Object.freeze({
    id: 'blue-dot',
    group: 'blueprint',
    groupI18nKey: 'board.group.blueprint',
    labelI18nKey: 'board.template.blueDot',
    shortLabelI18nKey: 'board.short.blueDot',
    tone: 'dark',
    strategy: 'vector-over-material',
    fallbackHex: '#142537',
    markerAlpha: 0.45,
    markerBlend: 'source-over',
    recommendedColor: 'W',
    recommendedMarkerColor: 'Y',
    recommendedPalette: DARK_PALETTE,
    selectionColor: '#FF9F0A',
    eraserRingColor: '#FFFFFF',
    textOutlineColor: 'rgba(255, 255, 255, 0.44)',
    pattern: Object.freeze({
      kind: 'dot-border',
      step: 28,
      radius: 1.1,
      color: 'rgba(170, 210, 245, 0.26)',
      borderColor: 'rgba(130, 185, 235, 0.34)',
    }),
  }),
]);

/** @type {Readonly<Record<BoardTemplateId, BoardTemplateMeta>>} */
export const BOARD_TEMPLATE_MAP = Object.freeze(
  Object.fromEntries(BOARD_TEMPLATES.map((t) => [t.id, t])),
);

const BOARD_ID_SET = new Set(BOARD_TEMPLATE_IDS);

/**
 * 배경 ID를 정규화한다(`'white'` → `'white-dot'`, `'black'` → `'black-slate'`).
 * `'frame'`이 아닌 알 수 없는 값은 `fallback`으로 돌린다.
 * @param {unknown} id
 * @param {BoardTemplateId} [fallback='white-dot']
 * @returns {InkBackground}
 */
export function normalizeBackgroundId(id, fallback = DEFAULT_BOARD_ID) {
  if (id === 'frame') return 'frame';
  return normalizeBoardTemplateId(id, fallback);
}

/**
 * 칠판 템플릿 ID만 정규화한다(`'frame'` 포함 모르는 값은 `fallback`).
 * @param {unknown} id
 * @param {BoardTemplateId} [fallback='white-dot']
 * @returns {BoardTemplateId}
 */
export function normalizeBoardTemplateId(id, fallback = DEFAULT_BOARD_ID) {
  if (typeof id === 'string') {
    if (BOARD_ID_SET.has(/** @type {BoardTemplateId} */ (id))) return /** @type {BoardTemplateId} */ (id);
    if (Object.prototype.hasOwnProperty.call(LEGACY_BOARD_ALIASES, id)) {
      return LEGACY_BOARD_ALIASES[id];
    }
  }
  return BOARD_ID_SET.has(fallback) ? fallback : DEFAULT_BOARD_ID;
}

/** @param {unknown} bg */
export function isBoardBackground(bg) {
  return typeof bg === 'string' && bg !== 'frame';
}

/** @param {unknown} bg */
export function isKnownBackground(bg) {
  if (typeof bg !== 'string') return false;
  return bg === 'frame' || BOARD_ID_SET.has(/** @type {BoardTemplateId} */ (bg)) || Object.prototype.hasOwnProperty.call(LEGACY_BOARD_ALIASES, bg);
}

/**
 * @param {unknown} bg
 * @returns {BoardTemplateMeta | null}
 */
export function getBoardTemplate(bg) {
  if (bg === 'frame' || !bg) return null;
  const id = normalizeBoardTemplateId(bg);
  return BOARD_TEMPLATE_MAP[id];
}

/** @param {unknown} bg */
export function isLightBoard(bg) {
  const tpl = getBoardTemplate(bg);
  return tpl ? tpl.tone === 'light' : false;
}

/** @param {unknown} bg */
export function isDarkBoard(bg) {
  const tpl = getBoardTemplate(bg);
  return tpl ? tpl.tone === 'dark' : false;
}

/** @param {unknown} bg @returns {'frame' | 'light' | 'dark'} */
export function boardToneOf(bg) {
  const tpl = getBoardTemplate(bg);
  return tpl ? tpl.tone : 'frame';
}

/**
 * W/K 키로 같은 톤(라이트 5종 / 다크 5종)의 다음 템플릿을 순환한다.
 * 다른 톤에 있었다면 해당 톤의 기준 템플릿(또는 첫 항목)으로 들어간다.
 * @param {unknown} currentBg
 * @param {'light' | 'dark'} targetTone
 * @param {BoardTemplateId | null} [preferredId]
 * @returns {{ id: BoardTemplateId, index: number, total: number }}
 */
export function cycleBoardByTone(currentBg, targetTone, preferredId = null) {
  const list = targetTone === 'light' ? LIGHT_BOARD_IDS : DARK_BOARD_IDS;
  const curId = currentBg && currentBg !== 'frame' ? normalizeBoardTemplateId(currentBg) : null;
  const idx = curId ? list.indexOf(curId) : -1;
  if (idx >= 0) {
    const nextIdx = (idx + 1) % list.length;
    return { id: list[nextIdx], index: nextIdx, total: list.length };
  }
  const prefIdx = preferredId ? list.indexOf(normalizeBoardTemplateId(preferredId, list[0])) : -1;
  const startIdx = prefIdx >= 0 ? prefIdx : 0;
  return { id: list[startIdx], index: startIdx, total: list.length };
}

/**
 * 최근 사용 보드 목록(최대 4개, 유효 ID만, 중복 제거)을 정규화·추가한다.
 * @param {string | ReadonlyArray<string> | null | undefined} raw
 * @param {BoardTemplateId} [pushId]
 * @returns {BoardTemplateId[]}
 */
export function updateRecentBoardTemplates(raw, pushId) {
  const list = Array.isArray(raw)
    ? raw
    : typeof raw === 'string'
      ? raw.split(',').map((s) => s.trim()).filter(Boolean)
      : [];
  /** @type {BoardTemplateId[]} */
  const out = [];
  if (pushId && BOARD_ID_SET.has(pushId)) out.push(pushId);
  for (const item of list) {
    const norm = BOARD_ID_SET.has(/** @type {BoardTemplateId} */ (item))
      ? /** @type {BoardTemplateId} */ (item)
      : LEGACY_BOARD_ALIASES[item];
    if (norm && !out.includes(norm)) out.push(norm);
    if (out.length >= 4) break;
  }
  return out;
}
