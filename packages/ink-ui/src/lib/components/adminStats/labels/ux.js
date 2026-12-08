// 온보딩·설정·화면 열람·단축키 이름표. 언어(locale.lang)는 부를 때마다 읽으므로 템플릿에서 쓰면 언어 전환을 따라간다.
import { t } from '../../../i18n/index.svelte.js';
import { TOOL_IDS } from '../../../models/adminStats.js';
import { camel, keyPart, label, toolName } from '../format.js';

/** 이름표가 있는 설정 키(원래 값 그대로). 여기 없는 키는 isUnknown */
export const SETTING_KEYS = Object.freeze([
  'board.defaultTemplate',
  'board.recentTemplates',
  'board.lastLightTemplate',
  'board.lastDarkTemplate',
  'zoom.cursorStyle',
  'zoom.minimap',
  'record.maxResolution',
  'record.quality',
  'record.fps',
  'general.theme',
  'general.language',
  'general.autostart',
  'telemetry.enabled',
  'capture.magnet',
  'capture.format',
  'draw.keep',
  'output.folder',
]);

/** 특정 키 없이 한 번에 일어나는 설정 동작 */
const SETTING_ACTIONS = Object.freeze(['reset_all', 'clear_recent', 'diag_zip']);

/** 단축키 변경 종류(`changed:<종류>`) */
const SHORTCUT_KINDS = Object.freeze(['custom', 'reset', 'fkey_verify', 'conflict']);

/** 온보딩 단계 → 이름(모르는 단계는 그대로) */
export function onboardingStepLabel(/** @type {string} */ step) {
  return label('onboardingStep', step);
}

/**
 * 설정 변경 행 → 이름표. 키 없는 동작(전체 초기화 등)은 동작 이름, 모르는 키는 키(없으면 동작) 그대로.
 * @param {string} action
 * @param {string} key
 * @returns {{ label: string, isUnknown: boolean }}
 */
export function settingKeyLabel(action, key) {
  if (SETTING_ACTIONS.includes(action)) {
    return { label: t(`adminStats.uxTab.settingAction.${camel(action)}`), isUnknown: false };
  }
  if (SETTING_KEYS.includes(key)) {
    return { label: t(`adminStats.settingKey.${keyPart(key)}`), isUnknown: false };
  }
  return { label: key || action, isUnknown: true };
}

/**
 * 열린 화면 → 이름. 설정 탭·도움말 가이드는 탭·도구 이름을 붙인다.
 * @param {string} surface
 * @param {string} key
 */
export function surfaceLabel(surface, key) {
  const s = label('surface', surface);
  if (!key || key === 'default') return s;
  if (surface === 'settings_tab') return `${s} · ${label('settingsTab', key)}`;
  if (surface === 'help_guide') return `${s} · ${TOOL_IDS.includes(key) ? toolName(key) : label('settingsTab', key)}`;
  return `${s} · ${key}`;
}

/**
 * 단축키 관련 행 → 이름(치트시트 PDF·전역 일시정지·변경 종류).
 * @param {string} event
 * @param {string} detail
 */
export function shortcutActionLabel(event, detail) {
  if (event === 'shortcut_pdf_exported') return t('adminStats.uxTab.shortcut.pdfExported');
  if (event === 'hotkeys_paused_toggled') {
    return t(detail === 'paused:on' ? 'adminStats.uxTab.shortcut.pausedOn' : 'adminStats.uxTab.shortcut.pausedOff');
  }
  const kind = String(detail).replace('changed:', '');
  return SHORTCUT_KINDS.includes(kind)
    ? t(`adminStats.uxTab.shortcut.${camel(kind)}`)
    : t('adminStats.uxTab.shortcut.changed', { kind });
}
