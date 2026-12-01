// 텍스트 핀 서식 팔레트 & 추천 글꼴 프리셋 순수 모델.

export const PIN_TEXT_COLOR_LIGHT = Object.freeze([
  { id: 'default', value: '', labelKo: '기본', labelEn: 'Default', swatch: '#10141C' },
  { id: 'ink', value: '#10141C', labelKo: '잉크 블랙', labelEn: 'Ink Black', swatch: '#10141C' },
  { id: 'red', value: '#DC2626', labelKo: '레드', labelEn: 'Red', swatch: '#DC2626' },
  { id: 'orange', value: '#EA580C', labelKo: '오렌지', labelEn: 'Orange', swatch: '#EA580C' },
  { id: 'amber', value: '#D97706', labelKo: '앰버', labelEn: 'Amber', swatch: '#D97706' },
  { id: 'green', value: '#16A34A', labelKo: '그린', labelEn: 'Green', swatch: '#16A34A' },
  { id: 'blue', value: '#2563EB', labelKo: '블루', labelEn: 'Blue', swatch: '#2563EB' },
  { id: 'indigo', value: '#4F46E5', labelKo: '인디고', labelEn: 'Indigo', swatch: '#4F46E5' },
  { id: 'purple', value: '#9333EA', labelKo: '퍼플', labelEn: 'Purple', swatch: '#9333EA' },
]);

export const PIN_TEXT_COLOR_DARK = Object.freeze([
  { id: 'default', value: '', labelKo: '기본', labelEn: 'Default', swatch: '#F1F5F9' },
  { id: 'chalk', value: '#F8FAFC', labelKo: '화이트', labelEn: 'White', swatch: '#F8FAFC' },
  { id: 'red', value: '#F87171', labelKo: '코랄 레드', labelEn: 'Coral Red', swatch: '#F87171' },
  { id: 'orange', value: '#FB923C', labelKo: '오렌지', labelEn: 'Orange', swatch: '#FB923C' },
  { id: 'amber', value: '#FBBF24', labelKo: '앰버', labelEn: 'Amber', swatch: '#FBBF24' },
  { id: 'green', value: '#4ADE80', labelKo: '민트 그린', labelEn: 'Mint Green', swatch: '#4ADE80' },
  { id: 'blue', value: '#60A5FA', labelKo: '스카이 블루', labelEn: 'Sky Blue', swatch: '#60A5FA' },
  { id: 'indigo', value: '#818CF8', labelKo: '라일락', labelEn: 'Lilac', swatch: '#818CF8' },
  { id: 'purple', value: '#C084FC', labelKo: '퍼플', labelEn: 'Purple', swatch: '#C084FC' },
]);

export const PIN_HIGHLIGHT_SWATCHES = Object.freeze([
  { id: 'none', value: '', labelKo: '없음', labelEn: 'None', swatch: 'transparent' },
  { id: 'yellow', value: 'rgba(253, 224, 71, 0.50)', labelKo: '옐로', labelEn: 'Yellow', swatch: '#FDE047' },
  { id: 'mint', value: 'rgba(134, 239, 172, 0.44)', labelKo: '민트', labelEn: 'Mint', swatch: '#86EFAC' },
  { id: 'sky', value: 'rgba(125, 211, 252, 0.44)', labelKo: '스카이', labelEn: 'Sky', swatch: '#7DD3FC' },
  { id: 'peach', value: 'rgba(253, 186, 116, 0.46)', labelKo: '피치', labelEn: 'Peach', swatch: '#FDBA74' },
  { id: 'lavender', value: 'rgba(216, 180, 254, 0.44)', labelKo: '라벤더', labelEn: 'Lavender', swatch: '#D8B4FE' },
  { id: 'slate', value: 'rgba(148, 163, 184, 0.34)', labelKo: '그레이', labelEn: 'Gray', swatch: '#94A3B8' },
]);

export const PIN_FONT_PRESETS = Object.freeze([
  { id: 'default', family: '', labelKo: '시스템 기본', labelEn: 'System Default' },
  { id: 'pretendard', family: 'Pretendard, "Malgun Gothic", sans-serif', labelKo: '프리텐다드 / 고딕', labelEn: 'Pretendard / Sans' },
  { id: 'malgun', family: '"Malgun Gothic", "Apple SD Gothic Neo", sans-serif', labelKo: '맑은 고딕 / Apple SD', labelEn: 'Malgun / Apple SD' },
  { id: 'nanum-gothic', family: '"NanumGothic", "Nanum Gothic", sans-serif', labelKo: '나눔고딕', labelEn: 'Nanum Gothic' },
  { id: 'serif', family: '"NanumMyeongjo", "Batang", Georgia, serif', labelKo: '나눔명조 / 바탕', labelEn: 'Serif / Georgia' },
  { id: 'mono', family: 'ui-monospace, "Cascadia Mono", "SF Mono", Consolas, monospace', labelKo: '고정폭 코드', labelEn: 'Monospace' },
]);

export const FONT_SIZE_PRESETS = Object.freeze([11, 13, 15, 18, 22, 28, 36, 48]);

const DARK_PIN_THEMES = new Set(['obsidian-glass']);

/** @param {string} themeId */
export function isDarkPinTheme(themeId) {
  return DARK_PIN_THEMES.has(themeId);
}

/** @param {string} themeId */
export function getPinTextColorPalette(themeId) {
  return isDarkPinTheme(themeId) ? PIN_TEXT_COLOR_DARK : PIN_TEXT_COLOR_LIGHT;
}

/**
 * `#RGB` / `#RRGGBB` / `rgba(...)` 형식 검증 및 정규화.
 * @param {string} raw
 * @returns {string | null}
 */
export function normalizeHexColor(raw) {
  const t = String(raw ?? '').trim();
  if (!t) return null;
  const s = t.startsWith('#') ? t.slice(1) : t;
  if (/^[0-9a-fA-F]{3}$/.test(s)) {
    return `#${s[0]}${s[0]}${s[1]}${s[1]}${s[2]}${s[2]}`.toUpperCase();
  }
  if (/^[0-9a-fA-F]{6}$/.test(s)) {
    return `#${s}`.toUpperCase();
  }
  return null;
}
