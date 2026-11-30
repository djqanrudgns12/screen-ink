// 클립보드 붙이기 7종 맥 감성 노트 디자인 모델(01, 02, 03, 05, 06, 07, 10) 및 설정 정규화 순수 함수.

/** @type {readonly {id: import('@screen-ink/client').PinThemeId, i18nKey: string, num: string, tone: 'light'|'dark', accent: string, surface: string, border: string, ink: string, hasTopBar: boolean, hasWindowChrome: boolean}[]} */
export const PIN_THEMES = Object.freeze([
  Object.freeze({
    id: 'frosted-tahoe',
    i18nKey: 'frostedTahoe',
    num: '01',
    tone: 'light',
    accent: '#0A84FF',
    surface: '#F4F8FF',
    border: '#D7E2F0',
    ink: '#10141C',
    hasTopBar: false,
    hasWindowChrome: false,
  }),
  Object.freeze({
    id: 'obsidian-glass',
    i18nKey: 'obsidianGlass',
    num: '02',
    tone: 'dark',
    accent: '#FF9F0A',
    surface: '#171920',
    border: '#2D313D',
    ink: '#F5F7FA',
    hasTopBar: false,
    hasWindowChrome: false,
  }),
  Object.freeze({
    id: 'butter-note',
    i18nKey: 'butterNote',
    num: '03',
    tone: 'light',
    accent: '#E58900',
    surface: '#FDF7E6',
    border: '#E4CE9C',
    ink: '#2A2216',
    hasTopBar: true,
    hasWindowChrome: false,
  }),
  Object.freeze({
    id: 'mist-slate',
    i18nKey: 'mistSlate',
    num: '05',
    tone: 'light',
    accent: '#475569',
    surface: '#ECEFF4',
    border: '#C7D0DC',
    ink: '#18202C',
    hasTopBar: false,
    hasWindowChrome: false,
  }),
  Object.freeze({
    id: 'studio-window',
    i18nKey: 'studioWindow',
    num: '06',
    tone: 'light',
    accent: '#FF9F0A',
    surface: '#F7F8FA',
    border: '#D8DCE3',
    ink: '#141518',
    hasTopBar: false,
    hasWindowChrome: true,
  }),
  Object.freeze({
    id: 'sage-botanical',
    i18nKey: 'sageBotanical',
    num: '07',
    tone: 'light',
    accent: '#2BA36B',
    surface: '#ECF4EE',
    border: '#C6DACB',
    ink: '#18271E',
    hasTopBar: false,
    hasWindowChrome: false,
  }),
  Object.freeze({
    id: 'lavender-mist',
    i18nKey: 'lavenderMist',
    num: '10',
    tone: 'light',
    accent: '#7C5CFF',
    surface: '#F0ECFE',
    border: '#D7CEFC',
    ink: '#1B172B',
    hasTopBar: false,
    hasWindowChrome: false,
  }),
]);

export const PIN_SAMPLE_COLOR = Object.freeze({
  hex: '#FF5733',
  rgb: 'rgb(255, 87, 51)',
});

export const PIN_THEME_IDS = Object.freeze(PIN_THEMES.map((t) => t.id));
export const DEFAULT_PIN_THEME = 'frosted-tahoe';
export const DEFAULT_PIN_MIX_POOL = Object.freeze([
  'frosted-tahoe',
  'butter-note',
  'sage-botanical',
  'lavender-mist',
]);
export const DEFAULT_PIN_KIND_THEMES = Object.freeze({
  text: 'butter-note',
  image: 'studio-window',
  color: 'frosted-tahoe',
});
export const PIN_THEME_MODES = Object.freeze(['single', 'mix-sequential', 'mix-random', 'by-kind']);
export const PIN_IMAGE_FRAMES = Object.freeze(['auto', 'theme', 'none']);

export const PIN_MIX_PRESETS = Object.freeze({
  pastel4: DEFAULT_PIN_MIX_POOL,
  light6: Object.freeze(PIN_THEMES.filter((t) => t.tone === 'light').map((t) => t.id)),
  all7: PIN_THEME_IDS,
});

const THEME_SET = new Set(PIN_THEME_IDS);
const THEME_MAP = new Map(PIN_THEMES.map((t) => [t.id, t]));

/** @param {unknown} id */
export function isValidPinTheme(id) {
  return typeof id === 'string' && THEME_SET.has(/** @type {any} */ (id));
}

/**
 * @param {unknown} id
 * @param {import('@screen-ink/client').PinThemeId} [fallback]
 * @returns {import('@screen-ink/client').PinThemeId}
 */
export function normalizePinTheme(id, fallback = DEFAULT_PIN_THEME) {
  if (isValidPinTheme(id)) return /** @type {any} */ (id);
  return isValidPinTheme(fallback) ? fallback : DEFAULT_PIN_THEME;
}

/** @param {unknown} id */
export function getPinThemeMeta(id) {
  return THEME_MAP.get(normalizePinTheme(id)) ?? PIN_THEMES[0];
}

/** @param {unknown} id */
export function themeI18nKey(id) {
  return getPinThemeMeta(id).i18nKey;
}

/**
 * @param {unknown} pool
 * @param {import('@screen-ink/client').PinThemeId} [fallback]
 * @returns {import('@screen-ink/client').PinThemeId[]}
 */
export function normalizeMixPool(pool, fallback = DEFAULT_PIN_THEME) {
  /** @type {import('@screen-ink/client').PinThemeId[]} */
  const out = [];
  if (Array.isArray(pool)) {
    for (const item of pool) {
      if (isValidPinTheme(item) && !out.includes(item)) {
        out.push(item);
      }
    }
  }
  if (out.length === 0) {
    out.push(normalizePinTheme(fallback));
  }
  return out;
}

/**
 * @param {unknown} value
 * @returns {{text: import('@screen-ink/client').PinThemeId, image: import('@screen-ink/client').PinThemeId, color: import('@screen-ink/client').PinThemeId}}
 */
export function normalizeKindThemes(value) {
  const obj = value && typeof value === 'object' ? /** @type {Record<string, unknown>} */ (value) : {};
  return {
    text: normalizePinTheme(obj.text, DEFAULT_PIN_KIND_THEMES.text),
    image: normalizePinTheme(obj.image, DEFAULT_PIN_KIND_THEMES.image),
    color: normalizePinTheme(obj.color, DEFAULT_PIN_KIND_THEMES.color),
  };
}

/** @param {unknown} mode */
export function normalizeThemeMode(mode) {
  return typeof mode === 'string' && PIN_THEME_MODES.includes(/** @type {any} */ (mode))
    ? /** @type {'single'|'mix-sequential'|'mix-random'|'by-kind'} */ (mode)
    : 'single';
}

/**
 * @param {unknown} frame
 * @returns {import('@screen-ink/client').PinImageFrame}
 */
export function normalizeImageFrame(frame) {
  return typeof frame === 'string' && PIN_IMAGE_FRAMES.includes(/** @type {any} */ (frame))
    ? /** @type {import('@screen-ink/client').PinImageFrame} */ (frame)
    : 'auto';
}

/**
 * `studio-window`는 `auto`일 때도 25px 미니 창 헤더를 포함해 테마 프레임으로 보여준다.
 * @param {unknown} themeId
 * @param {unknown} imageFrame
 * @returns {'auto'|'theme'|'none'}
 */
export function resolveEffectiveImageFrame(themeId, imageFrame) {
  const frame = normalizeImageFrame(imageFrame);
  if (frame === 'theme' || frame === 'none') return frame;
  return normalizePinTheme(themeId) === 'studio-window' ? 'theme' : 'auto';
}

/**
 * 혼합 풀에서 테마를 토글하되 마지막 1개 해제는 막는다.
 * @param {unknown} pool
 * @param {import('@screen-ink/client').PinThemeId} themeId
 * @returns {{ pool: import('@screen-ink/client').PinThemeId[], blocked: boolean }}
 */
export function toggleMixPoolItem(pool, themeId) {
  const current = normalizeMixPool(pool);
  if (!isValidPinTheme(themeId)) {
    return { pool: current, blocked: false };
  }
  if (current.includes(themeId)) {
    if (current.length <= 1) {
      return { pool: current, blocked: true };
    }
    return { pool: current.filter((x) => x !== themeId), blocked: false };
  }
  return { pool: [...current, themeId], blocked: false };
}
