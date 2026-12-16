// 설정 키 메타데이터(이름·표시값)와 가져오기 변경 목록·겹침 문구 도우미 (순수 JS)
import { shortenPath } from './template.js';
import { defaultSlotCombo, formatComboReadable, subjectParticle } from './shortcutDisplay.js';
import { compactFontLabel, parseFontSetting } from './fontPicker.js';
import { normalizeOs, translate } from '../i18n/core.js';

/** @type {Record<string, string>} 설정 키 → 카탈로그 키 */
export const SETTING_LABEL_KEYS = {
  'capture.result': 'meta.setting.capture.result',
  'capture.quickMode': 'meta.setting.capture.quickMode',
  'capture.fixedWidth': 'meta.setting.capture.fixedWidth',
  'capture.fixedHeight': 'meta.setting.capture.fixedHeight',
  'capture.quickResult': 'meta.setting.capture.quickResult',
  'capture.quickFolder': 'meta.setting.capture.quickFolder',
  'capture.outputCustom': 'meta.setting.capture.outputCustom',
  'capture.format': 'meta.setting.capture.format',
  'capture.quality': 'meta.setting.capture.quality',
  'capture.scaleMode': 'meta.setting.capture.scaleMode',
  'capture.quickOutputCustom': 'meta.setting.capture.quickOutputCustom',
  'capture.quickFormat': 'meta.setting.capture.quickFormat',
  'capture.quickQuality': 'meta.setting.capture.quickQuality',
  'capture.quickScaleMode': 'meta.setting.capture.quickScaleMode',
  'capture.toastDuration': 'meta.setting.capture.toastDuration',
  'capture.cursor': 'meta.setting.capture.cursor',
  'capture.sound': 'meta.setting.capture.sound',
  'capture.element': 'meta.setting.capture.element',
  'capture.magnet': 'meta.setting.capture.magnet',
  'capture.historyMax': 'meta.setting.capture.historyMax',
  'capture.excluded': 'meta.setting.capture.excluded',
  'capture.delay': 'integ.setting.capture.delay',
  'output.folder': 'meta.setting.output.folder',
  'output.template': 'meta.setting.output.template',
  'output.format': 'meta.setting.output.format',
  'output.quality': 'meta.setting.output.quality',
  'output.scaleMode': 'meta.setting.output.scaleMode',
  'output.dateSubfolder': 'meta.setting.output.dateSubfolder',
  'record.fps': 'meta.setting.record.fps',
  'record.quality': 'meta.setting.record.quality',
  'record.maxResolution': 'meta.setting.record.maxResolution',
  'record.mic': 'meta.setting.record.mic',
  'record.micDevice': 'meta.setting.record.micDevice',
  'record.cursor': 'integ.setting.record.cursor',
  'draw.color': 'meta.setting.draw.color',
  'draw.width': 'meta.setting.draw.width',
  'draw.smoothing': 'meta.setting.draw.smoothing',
  'draw.straighten': 'meta.setting.draw.straighten',
  'draw.shapeOnHold': 'meta.setting.draw.shapeOnHold',
  'draw.shapeApply': 'meta.setting.draw.shapeApply',
  'draw.startZoom': 'meta.setting.draw.startZoom',
  'draw.keep': 'meta.setting.draw.keep',
  'draw.esc': 'meta.setting.draw.esc',
  'draw.rightClickPan': 'meta.setting.draw.rightClickPan',
  'board.defaultTemplate': 'meta.setting.board.defaultTemplate',
  'board.autoInkColor': 'meta.setting.board.autoInkColor',
  'board.recentTemplates': 'meta.setting.board.recentTemplates',
  'board.lastLightTemplate': 'meta.setting.board.lastLightTemplate',
  'board.lastDarkTemplate': 'meta.setting.board.lastDarkTemplate',
  'annotate.font': 'integ.setting.annotate.font',
  'annotate.style': 'integ.setting.annotate.style',
  'zoom.startScale': 'meta.setting.zoom.startScale',
  'zoom.crispText': 'meta.setting.zoom.crispText',
  'zoom.cursorStyle': 'meta.setting.zoom.cursorStyle',
  'zoom.minimap': 'meta.setting.zoom.minimap',
  'zoom.shareCompat': 'meta.setting.zoom.shareCompat',
  'general.theme': 'meta.setting.general.theme',
  'general.textScale': 'meta.setting.general.textScale',
  'general.lang': 'meta.setting.general.lang',
  'general.autostart': 'meta.setting.general.autostart',
  'telemetry.enabled': 'meta.setting.telemetry.enabled',
  'pin.themeMode': 'meta.setting.pin.themeMode',
  'pin.theme': 'meta.setting.pin.theme',
  'pin.mixPool': 'meta.setting.pin.mixPool',
  'pin.kindThemes': 'meta.setting.pin.kindThemes',
  'pin.imageFrame': 'meta.setting.pin.imageFrame',
  'clipboard.enabled': 'meta.setting.clipboard.enabled',
  'clipboard.maxItems': 'meta.setting.clipboard.maxItems',
  'clipboard.retention': 'meta.setting.clipboard.retention',
  'clipboard.autoPaste': 'meta.setting.clipboard.autoPaste',
  'clipboard.ignoreConcealed': 'meta.setting.clipboard.ignoreConcealed',
  'clipboard.excludedApps': 'meta.setting.clipboard.excludedApps',
  'clipboard.clearOsOnPurge': 'meta.setting.clipboard.clearOsOnPurge',
  'keyboard.fkeyVerified': 'meta.setting.keyboard.fkeyVerified',
  'update.auto': 'updateUi.autoLabel',
  'update.snooze': 'integ.setting.update.snooze',
  'topmost.border': 'meta.setting.topmost.border',
  'topmost.sound': 'meta.setting.topmost.sound',
  'timer.defaultFace': 'meta.setting.timer.defaultFace',
  'timer.defaultDurationSec': 'meta.setting.timer.defaultDurationSec',
  'timer.fontId': 'meta.setting.timer.fontId',
  'timer.titleScale': 'meta.setting.timer.titleScale',
  'timer.noteScale': 'meta.setting.timer.noteScale',
  'timer.noteAlign': 'meta.setting.timer.noteAlign',
  'timer.layoutFocus': 'meta.setting.timer.layoutFocus',
  'timer.volume': 'meta.setting.timer.volume',
  'timer.muted': 'meta.setting.timer.muted',
  'timer.tickEnabled': 'meta.setting.timer.tickEnabled',
  'timer.tickSound': 'meta.setting.timer.tickSound',
  'timer.warningEnabled': 'meta.setting.timer.warningEnabled',
  'timer.warningSound': 'meta.setting.timer.warningSound',
  'timer.warningLeadSec': 'meta.setting.timer.warningLeadSec',
  'timer.warningDurationSec': 'meta.setting.timer.warningDurationSec',
  'timer.endEnabled': 'meta.setting.timer.endEnabled',
  'timer.endSound': 'meta.setting.timer.endSound',
  'timer.swissStepMode': 'meta.setting.timer.swissStepMode',
  'timer.excludeFromCapture': 'meta.setting.timer.excludeFromCapture',
};

/** 설정 키 → 기본 한국어 쉬운 말 이름 (하위 호환용 export) */
export const SETTING_LABELS = Object.fromEntries(
  Object.entries(SETTING_LABEL_KEYS).map(([path, key]) => [path, translate('ko', key)]),
);

/** 캡처별 「이미지 파일 저장 시」 키 → 같은 값을 쓰는 파일·저장 탭 키 */
const FILE_SAVE_VALUE_ALIAS = {
  'capture.format': 'output.format',
  'capture.quickFormat': 'output.format',
  'capture.quality': 'output.quality',
  'capture.quickQuality': 'output.quality',
  'capture.scaleMode': 'output.scaleMode',
  'capture.quickScaleMode': 'output.scaleMode',
};

const VALUE_KEY_MAPS = {
  'capture.result': {
    copy: 'page.capture.result.copy',
    save: 'page.capture.result.save',
    both: 'page.capture.result.both',
  },
  'capture.quickMode': {
    screen: 'page.capture.quickMode.screen',
    active: 'page.capture.quickMode.active',
    pick: 'page.capture.quickMode.pick',
  },
  'capture.quickResult': {
    copy: 'page.capture.quickResult.copy',
    save: 'page.capture.quickResult.save',
    both: 'page.capture.quickResult.both',
  },
  'capture.toastDuration': {
    off: 'page.capture.toastDuration.off',
    '3s': 'page.capture.toastDuration.3s',
    '5s': 'page.capture.toastDuration.5s',
    '10s': 'page.capture.toastDuration.10s',
    '15s': 'page.capture.toastDuration.15s',
    stay: 'page.capture.toastDuration.stay',
  },
  'draw.color': {
    R: 'capture.color.R',
    Y: 'capture.color.Y',
    G: 'capture.color.G',
    O: 'capture.color.O',
    B: 'capture.color.B',
    L: 'capture.color.L',
    W: 'capture.color.W',
    K: 'capture.color.K',
  },
  'draw.smoothing': {
    off: 'page.draw.smoothing.off',
    light: 'page.draw.smoothing.light',
    strong: 'page.draw.smoothing.strong',
  },
  'draw.shapeApply': {
    suggest: 'page.draw.shapeApply.suggest',
    auto: 'page.draw.shapeApply.auto',
  },
  'draw.esc': {
    step: 'page.draw.esc.step',
    exit: 'page.draw.esc.exit',
  },
  'zoom.cursorStyle': {
    brackets: 'page.draw.zoomCursorStyle.brackets',
    ring: 'page.draw.zoomCursorStyle.ring',
    drop: 'page.draw.zoomCursorStyle.drop',
    pill: 'page.draw.zoomCursorStyle.pill',
    pulse: 'page.draw.zoomCursorStyle.pulse',
  },
  'general.theme': {
    system: 'general.appearance.themeSystem',
    light: 'general.appearance.themeLight',
    dark: 'general.appearance.themeDark',
  },
  'general.textScale': {
    normal: 'general.appearance.textScaleNormal',
    large: 'general.appearance.textScaleLarge',
  },
  'general.lang': {
    ko: 'general.appearance.langKo',
    en: 'general.appearance.langEn',
  },
  'board.defaultTemplate': {
    'white-dot': 'board.template.whiteDot',
    'white-frame': 'board.template.whiteFrame',
    'paper-dot': 'board.template.paperDot',
    'paper-grid': 'board.template.paperGrid',
    'paper-ruled': 'board.template.paperRuled',
    'green-chalk': 'board.template.greenChalk',
    'green-wood': 'board.template.greenWood',
    'black-slate': 'board.template.blackSlate',
    'black-dot': 'board.template.blackDot',
    'blue-dot': 'board.template.blueDot',
  },
  'board.lastLightTemplate': {
    'white-dot': 'board.template.whiteDot',
    'white-frame': 'board.template.whiteFrame',
    'paper-dot': 'board.template.paperDot',
    'paper-grid': 'board.template.paperGrid',
    'paper-ruled': 'board.template.paperRuled',
  },
  'board.lastDarkTemplate': {
    'green-chalk': 'board.template.greenChalk',
    'green-wood': 'board.template.greenWood',
    'black-slate': 'board.template.blackSlate',
    'black-dot': 'board.template.blackDot',
    'blue-dot': 'board.template.blueDot',
  },
  'pin.themeMode': {
    single: 'general.pin.modeSingle',
    'mix-sequential': 'general.pin.modeMixSeq',
    'mix-random': 'general.pin.modeMixRand',
    'by-kind': 'general.pin.modeByKind',
  },
  'pin.theme': {
    'frosted-tahoe': 'general.pin.themeName.frostedTahoe',
    'obsidian-glass': 'general.pin.themeName.obsidianGlass',
    'butter-note': 'general.pin.themeName.butterNote',
    'mist-slate': 'general.pin.themeName.mistSlate',
    'studio-window': 'general.pin.themeName.studioWindow',
    'sage-botanical': 'general.pin.themeName.sageBotanical',
    'lavender-mist': 'general.pin.themeName.lavenderMist',
  },
  'pin.imageFrame': {
    auto: 'general.pin.imageFrameAuto',
    theme: 'general.pin.imageFrameTheme',
    none: 'general.pin.imageFrameNone',
  },
  'output.format': {
    png: 'page.capture.format.png',
    jpg: 'page.capture.format.jpg',
    webp: 'page.capture.format.webp',
  },
  'output.quality': {
    sharp: 'page.capture.quality.sharp',
    balanced: 'page.capture.quality.balanced',
    compact: 'page.capture.quality.compact',
  },
  'output.scaleMode': {
    native: 'page.capture.scaleMode.native',
    logical1x: 'page.capture.scaleMode.logical1x',
    half: 'capture.saveOpts.scale.half',
    max1920: 'capture.saveOpts.scale.max1920',
  },
  'record.quality': {
    high: 'page.capture.recordQuality.high',
    standard: 'page.capture.recordQuality.standard',
    compact: 'page.capture.recordQuality.compact',
  },
  'record.maxResolution': {
    original: 'page.capture.recordRes.original',
    '1080p': 'page.capture.recordRes.1080p',
    '720p': 'page.capture.recordRes.720p',
  },
  'timer.defaultFace': {
    aperture: 'timer.face.aperture',
    flip: 'timer.face.flip',
    vernier: 'timer.face.vernier',
    swiss: 'timer.face.swiss',
  },
  'timer.noteAlign': {
    auto: 'timer.settings.alignAuto',
    center: 'timer.settings.alignCenter',
    left: 'timer.settings.alignLeft',
  },
  'timer.layoutFocus': {
    balanced: 'timer.settings.focusBalanced',
    note: 'timer.settings.focusNote',
    timer: 'timer.settings.focusTimer',
  },
  'clipboard.retention': {
    session: 'clipboard.retention.session',
    '24h': 'clipboard.retention.24h',
    '7d': 'clipboard.retention.7d',
    manual: 'clipboard.retention.manual',
  },
};

/**
 * 설정 키의 표시 이름을 돌려준다.
 * @param {string} path
 * @param {string} [lang='ko']
 * @returns {string}
 */
export function getSettingLabel(path, lang = 'ko') {
  const key = SETTING_LABEL_KEYS[path];
  return key ? translate(lang, key) : path;
}

/**
 * 설정 값을 사용자가 읽을 짧은 문자열로 바꾼다.
 * @param {string} path
 * @param {any} value
 * @param {string} [lang='ko']
 * @returns {string}
 */
export function formatSettingValue(path, value, lang = 'ko') {
  if (path === 'capture.outputCustom' || path === 'capture.quickOutputCustom') {
    return translate(lang, value === true ? 'page.capture.fileSave.custom' : 'page.capture.fileSave.default');
  }
  const alias = FILE_SAVE_VALUE_ALIAS[/** @type {keyof typeof FILE_SAVE_VALUE_ALIAS} */ (path)];
  if (alias) return value ? formatSettingValue(alias, value, lang) : translate(lang, 'meta.value.sameAsDefault');
  if (typeof value === 'boolean') return translate(lang, value ? 'common.on' : 'common.off');
  if (path === 'record.micDevice') return value ? String(value) : translate(lang, 'page.capture.micDefault');
  if (path === 'output.folder') return shortenPath(String(value ?? ''), 22);
  if (path === 'capture.quickFolder') {
    const raw = String(value ?? '').trim();
    return raw ? shortenPath(raw, 22) : translate(lang, 'page.capture.quickFolderDefault');
  }
  if (path === 'record.fps') return `${value}fps`;
  if (path === 'draw.width') return `${value}px`;
  if (path === 'capture.fixedWidth' || path === 'capture.fixedHeight') return `${value}px`;
  if (path === 'draw.startZoom' || path === 'zoom.startScale') return `×${value}`;
  if (path === 'capture.historyMax') return translate(lang, 'meta.value.countItems', { n: value });
  if (path === 'capture.delay') return `${value}s`;
  if (path === 'timer.defaultDurationSec') return translate(lang, 'timer.secUnit', { n: value });
  if (path === 'timer.warningLeadSec') return translate(lang, 'timer.secUnit', { n: value });
  if (path === 'timer.warningDurationSec') {
    return Number(value) === 0 ? translate(lang, 'timer.settings.warningUntilEnd') : translate(lang, 'timer.secUnit', { n: value });
  }
  if (path === 'timer.titleScale' || path === 'timer.noteScale' || path === 'timer.volume') return `${value}%`;
  if (path === 'timer.tickSound' || path === 'timer.warningSound' || path === 'timer.endSound') {
    const camel = String(value ?? '').replace(/-([a-z])/g, (_, ch) => ch.toUpperCase());
    const key = `timer.soundName.${camel}`;
    const res = translate(lang, key);
    return res === key ? String(value) : res;
  }
  if (path === 'annotate.font') {
    if (!value) return translate(lang, 'common.empty');
    const parsed = parseFontSetting(value);
    return compactFontLabel(parsed.family, parsed.weight);
  }
  if (path === 'topmost.border') return Number(value) === 0 ? translate(lang, 'common.off') : `${value}px`;
  if (path === 'capture.excluded' || path === 'clipboard.excludedApps') {
    return translate(lang, 'meta.value.countItems', { n: Array.isArray(value) ? value.length : 0 });
  }
  if (path === 'clipboard.maxItems') return translate(lang, 'meta.value.countItems', { n: value });
  if (path === 'board.recentTemplates' || path === 'pin.mixPool') {
    return translate(lang, 'meta.value.countItems', { n: Array.isArray(value) ? value.length : 0 });
  }
  if (path === 'pin.kindThemes' && value && typeof value === 'object') {
    const t = formatSettingValue('pin.theme', value.text ?? '', lang);
    const i = formatSettingValue('pin.theme', value.image ?? '', lang);
    const c = formatSettingValue('pin.theme', value.color ?? '', lang);
    return `${t} / ${i} / ${c}`;
  }
  if (path === 'keyboard.fkeyVerified') {
    return value ? translate(lang, 'common.on') : translate(lang, 'common.off');
  }
  const key = VALUE_KEY_MAPS[path]?.[String(value)];
  if (key) return translate(lang, key);
  return value === '' || value === null || value === undefined ? translate(lang, 'common.empty') : String(value);
}

/**
 * `previewImport()`의 `SettingChange` 한 건을 시트 표시용으로 변환한다.
 * @param {{ path: string, before: any, after: any }} change
 * @param {Array<{ id: string, label: string }>} [shortcuts=[]]
 * @param {string} [lang='ko']
 */
export function describeSettingChange(change, shortcuts = [], lang = 'ko') {
  const emptyText = translate(lang, 'common.empty');
  if (change.path.startsWith('shortcuts.')) {
    const id = change.path.slice('shortcuts.'.length);
    const row = shortcuts.find((s) => s.id === id);
    return {
      path: change.path,
      label: row?.label ?? id,
      isShortcut: true,
      beforeCombo: String(change.before ?? ''),
      afterCombo: String(change.after ?? ''),
      beforeText: change.before ? String(change.before) : emptyText,
      afterText: change.after ? String(change.after) : emptyText,
    };
  }
  return {
    path: change.path,
    label: getSettingLabel(change.path, lang),
    isShortcut: false,
    beforeCombo: '',
    afterCombo: '',
    beforeText: formatSettingValue(change.path, change.before, lang),
    afterText: formatSettingValue(change.path, change.after, lang),
  };
}

/**
 * "멈추면 도형으로" 줄의 보조 문구 — 고른 도형 보정 방식(draw.shapeApply)과 OS 되돌리기 키에 맞춘다.
 * @param {'suggest' | 'auto' | string | null | undefined} shapeApply
 * @param {'windows' | 'macos' | string} [platform='windows']
 * @param {string} [lang='ko']
 * @param {string} [undoCombo='']
 * @returns {string}
 */
export function formatShapeOnHoldSub(shapeApply, platform = 'windows', lang = 'ko', undoCombo = '') {
  if (shapeApply !== 'auto') {
    return translate(lang, 'page.draw.shapeOnHoldSubSuggest');
  }
  const resolvedOs = normalizeOs(platform) === 'mac' ? 'macos' : 'windows';
  const fallback = defaultSlotCombo('d-undo', resolvedOs);
  const undo = formatComboReadable(undoCombo || fallback, resolvedOs) || formatComboReadable(fallback, resolvedOs);
  return translate(lang, 'page.draw.shapeOnHoldSubAuto', { undo });
}

/**
 * 설정 위치(`state.location`) 표시 문자열을 만든다.
 * @param {{ path: string, portable: boolean, readOnly?: boolean, packaged?: boolean } | null | undefined} location
 * @param {number} [maxPathLen=32]
 * @param {'unpackaged' | 'msix-store' | 'msix-direct' | string} [channel]
 * @param {'windows' | 'macos' | string} [platform='windows']
 * @param {string} [lang='ko']
 */
export function formatLocationSub(
  location,
  maxPathLen = 32,
  channel = undefined,
  platform = 'windows',
  lang = 'ko',
) {
  if (!location) return '';
  const isMsix =
    Boolean(location.packaged) ||
    channel === 'msix-store' ||
    channel === 'msix-direct';
  const kind = isMsix
    ? translate(lang, 'meta.storage.msix')
    : location.portable
      ? translate(lang, 'meta.storage.portable')
      : translate(lang, 'meta.storage.installed', undefined, platform);
  const short = shortenPath(location.path ?? '', maxPathLen);
  return short ? `${kind} · ${short}` : kind;
}

/**
 * 첫 실행 시트(S06) 겹침 줄 문구 생성.
 * @param {{ count: number, app?: string, combos: string[] } | null | undefined} conflicts
 * @param {'windows' | 'macos'} [platform='windows']
 * @param {string} [lang='ko']
 */
export function formatFirstRunConflict(conflicts, platform = 'windows', lang = 'ko') {
  if (!conflicts || conflicts.count <= 0) return null;
  const app = conflicts.app || '';
  const combos = (conflicts.combos ?? []).filter(Boolean);
  const mainKeys = combos.map((c) => c.split('+').at(-1) || '').filter(Boolean);
  const allFKeys = mainKeys.length > 0 && mainKeys.every((k) => /^F([1-9]|1[0-9]|2[0-4])$/i.test(k));

  if (app) {
    if (allFKeys) {
      const uniq = [...new Set(mainKeys)].slice(0, 2);
      const keys = uniq.join('·');
      const suffix =
        conflicts.count > 1
          ? translate(lang, 'meta.conflict.appMulti', { keys, n: conflicts.count })
          : translate(lang, 'meta.conflict.appSingle', { key: uniq[0] });
      return { prefix: '', app, suffix, canHowto: true };
    }
    if (combos.length > 0) {
      const uniq = [...new Set(combos)].map((c) => formatComboReadable(c, platform)).filter(Boolean);
      const shown = uniq.slice(0, 2).join(' · ');
      const extra = Math.max(conflicts.count, uniq.length) - Math.min(2, uniq.length);
      const suffix =
        extra > 0
          ? translate(lang, 'meta.conflict.appOverflow', { keys: shown, extra })
          : translate(lang, 'meta.conflict.appSingle', { key: shown });
      return { prefix: '', app, suffix, canHowto: true };
    }
    return {
      prefix: '',
      app,
      suffix: translate(lang, 'meta.conflict.appCountOnly', { n: conflicts.count }),
      canHowto: true,
    };
  }

  return {
    prefix: '',
    app: '',
    suffix: translate(lang, 'meta.conflict.generic', { n: conflicts.count }),
    canHowto: false,
  };
}

/**
 * 고정 영역 너비·높이 직접 입력 문자열을 검증한다(`1..=8192` 정수만 허용).
 * 소수·음수·빈 값·지수 표기·범위 밖 값은 `{ ok: false, value: fallback }`으로 되돌린다.
 * @param {string | number | null | undefined} raw
 * @param {number} [fallback=640]
 * @returns {{ ok: boolean, value: number }}
 */
export function parseFixedSizeInput(raw, fallback = 640) {
  const safeFallback =
    Number.isInteger(fallback) && fallback >= 1 && fallback <= 8192 ? fallback : 640;
  const trimmed = String(raw ?? '').trim();
  if (!/^\d+$/.test(trimmed)) {
    return { ok: false, value: safeFallback };
  }
  const n = Number.parseInt(trimmed, 10);
  if (!Number.isSafeInteger(n) || n < 1 || n > 8192) {
    return { ok: false, value: safeFallback };
  }
  return { ok: true, value: n };
}

export { subjectParticle };
