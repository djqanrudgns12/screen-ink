// 범용 기능 키(F1~F12) 실기 자가 진단 및 환경별 안내 모델 (순수 JS)
import { isEscapeOnly } from './keyCombo.js';

const F_KEY_RE = /^F([1-9]|1[0-9]|2[0-4])$/i;
const TEST_SLOT_PRIORITY = ['region', 'window', 'record', 'last', 'active', 'delay'];

const MOD_ONLY_CODES = new Set([
  'ShiftLeft',
  'ShiftRight',
  'ControlLeft',
  'ControlRight',
  'AltLeft',
  'AltRight',
  'MetaLeft',
  'MetaRight',
  'CapsLock',
  'Fn',
  'OSLeft',
  'OSRight',
]);

const MOD_ONLY_KEYS = new Set(['Shift', 'Control', 'Alt', 'Meta', 'OS', 'AltGraph', 'CapsLock', 'Fn', 'FnLock']);

const MEDIA_OR_SPECIAL_KEYS = new Set([
  'AudioVolumeMute',
  'AudioVolumeDown',
  'AudioVolumeUp',
  'VolumeMute',
  'VolumeDown',
  'VolumeUp',
  'BrightnessDown',
  'BrightnessUp',
  'MediaPlayPause',
  'MediaTrackNext',
  'MediaTrackPrevious',
  'MediaStop',
  'LaunchApplication1',
  'LaunchApplication2',
  'BrowserBack',
  'BrowserForward',
  'BrowserHome',
  'BrowserSearch',
  'Help',
  'Eject',
]);

/**
 * 전역 단축키 목록에 F1~F24가 주 키로 배정된 항목이 하나라도 있는지 판별한다.
 * @param {ReadonlyArray<{ scope?: string, combo?: string }> | null | undefined} shortcuts
 * @returns {boolean}
 */
export function hasGlobalFKeys(shortcuts) {
  if (!Array.isArray(shortcuts)) return false;
  return shortcuts.some((s) => {
    if (s?.scope !== 'global') return false;
    const combo = String(s.combo ?? '').trim();
    if (!combo) return false;
    const main = combo.split('+').at(-1)?.trim() ?? '';
    return F_KEY_RE.test(main);
  });
}

/**
 * 실기 검증에 사용할 대표 전역 F키(F1 우선, 없으면 배정된 첫 F키, 모두 없으면 'F1')를 고른다.
 * @param {ReadonlyArray<{ id?: string, scope?: string, combo?: string }> | null | undefined} shortcuts
 * @returns {string}
 */
export function pickTestFKey(shortcuts) {
  if (!Array.isArray(shortcuts)) return 'F1';
  const globals = shortcuts.filter((s) => s?.scope === 'global' && String(s.combo ?? '').trim());
  for (const id of TEST_SLOT_PRIORITY) {
    const row = globals.find((s) => s.id === id);
    const main = row?.combo?.split('+').at(-1)?.trim() ?? '';
    if (F_KEY_RE.test(main)) return main.toUpperCase();
  }
  for (const row of globals) {
    const main = row.combo?.split('+').at(-1)?.trim() ?? '';
    if (F_KEY_RE.test(main)) return main.toUpperCase();
  }
  return 'F1';
}

/**
 * 1초 F1 실기 검증 중 들어온 KeyboardEvent를 판정한다.
 * @param {{
 *   key?: string,
 *   code?: string,
 *   ctrlKey?: boolean,
 *   altKey?: boolean,
 *   shiftKey?: boolean,
 *   metaKey?: boolean,
 *   getModifierState?: (name: string) => boolean,
 * }} event
 * @param {string} [targetKey='F1']
 * @returns {{ kind: 'cancel' | 'ignore' | 'media' | 'fnHeld' | 'modifierHeld' | 'pass' | 'other', key?: string }}
 */
export function classifyFKeyTestEvent(event, targetKey = 'F1') {
  if (!event) return { kind: 'ignore' };
  if (isEscapeOnly(event)) return { kind: 'cancel' };

  const code = String(event.code ?? '');
  const key = String(event.key ?? '');

  if (MOD_ONLY_CODES.has(code) || (!code && MOD_ONLY_KEYS.has(key)) || MOD_ONLY_KEYS.has(key)) {
    return { kind: 'ignore' };
  }

  if (MEDIA_OR_SPECIAL_KEYS.has(code) || MEDIA_OR_SPECIAL_KEYS.has(key)) {
    return { kind: 'media', key: key || code };
  }

  const wanted = String(targetKey || 'F1').toUpperCase();
  if (code.toUpperCase() === wanted || key.toUpperCase() === wanted) {
    const fnHeld = typeof event.getModifierState === 'function' && Boolean(event.getModifierState('Fn'));
    if (fnHeld) return { kind: 'fnHeld', key: wanted };
    if (event.ctrlKey || event.altKey || event.shiftKey || event.metaKey) {
      return { kind: 'modifierHeld', key: wanted };
    }
    return { kind: 'pass', key: wanted };
  }

  return { kind: 'other', key: key || code };
}

/**
 * 현재 키보드 환경·OS·단축키 상태에 맞는 배너/해결 가이드를 계산한다.
 * @param {import('@screen-ink/client').KeyboardState | null | undefined} keyboard
 * @param {'windows' | 'macos' | string} [platform='windows']
 * @param {ReadonlyArray<{ id?: string, scope?: string, combo?: string }> | null | undefined} [shortcuts]
 */
export function getFKeyGuidance(keyboard, platform = 'windows', shortcuts = []) {
  const hasFKeys = hasGlobalFKeys(shortcuts);
  const targetKey = pickTestFKey(shortcuts);
  const status = keyboard?.fkeyStatus ?? (platform === 'macos' ? 'macMediaDefault' : 'unknown');
  const vendor = keyboard?.vendorHint ?? null;
  const isLogitech = vendor === 'logitech';
  const isMac = platform === 'macos';
  const shouldPrompt = Boolean(keyboard) && hasFKeys && status !== 'standardConfirmed';

  let bannerKey = 'fkey.banner.unknown';
  if (status === 'macMediaDefault') {
    bannerKey = isLogitech ? 'fkey.banner.macLogitech' : 'fkey.banner.macMedia';
  } else if (status === 'macThirdPartyUnverified') {
    bannerKey = isLogitech ? 'fkey.banner.macLogitech' : 'fkey.banner.macThirdParty';
  }

  /** @type {string[]} */
  const guideKeys = [];
  if (isLogitech) {
    guideKeys.push('fkey.guide.logitechFnEsc', 'fkey.guide.logitechApp', 'fkey.guide.logitechEasySwitch');
  } else if (isMac) {
    guideKeys.push('fkey.guide.macSettings');
  } else {
    guideKeys.push('fkey.guide.winFnLock');
  }
  guideKeys.push('fkey.guide.presetHint');

  return {
    hasGlobalFKeys: hasFKeys,
    targetKey,
    status,
    vendor,
    isLogitech,
    shouldPrompt,
    canOpenMacSettings: isMac,
    canOpenLogiApp: isLogitech && Boolean(keyboard?.logiOptionsInstalled),
    bannerKey,
    guideKeys,
  };
}
