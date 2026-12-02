// Rust timer.* 설정 <-> 프런트 환경설정 어댑터 및 다중 창 settingsRevision 동기화 제어기 (PRD §6~§7)
import { normalizeWarningDurationSec } from './alarmPlan.js';

export const DEFAULT_TIMER_PREFS = Object.freeze({
  defaultFace: 'aperture',
  defaultDurationSec: 300,
  fontId: 'mono',
  titleScale: 100,
  noteScale: 100,
  noteAlign: 'auto',
  layoutFocus: 'balanced',
  volume: 80,
  muted: false,
  tickEnabled: false,
  tickSound: 'clock-closeup',
  warningEnabled: true,
  warningSound: 'double-beep',
  warningLeadSeconds: 10,
  warningDurationSeconds: 5,
  endEnabled: true,
  endSound: 'winning-chimes',
  swissStepMode: false,
  excludeFromCapture: false,
});

export const PREF_TO_SETTING_PATH = Object.freeze({
  defaultFace: 'timer.defaultFace',
  defaultDurationSec: 'timer.defaultDurationSec',
  fontId: 'timer.fontId',
  titleScale: 'timer.titleScale',
  noteScale: 'timer.noteScale',
  noteAlign: 'timer.noteAlign',
  layoutFocus: 'timer.layoutFocus',
  volume: 'timer.volume',
  muted: 'timer.muted',
  tickEnabled: 'timer.tickEnabled',
  tickSound: 'timer.tickSound',
  warningEnabled: 'timer.warningEnabled',
  warningSound: 'timer.warningSound',
  warningLeadSeconds: 'timer.warningLeadSec',
  warningDurationSeconds: 'timer.warningDurationSec',
  endEnabled: 'timer.endEnabled',
  endSound: 'timer.endSound',
  swissStepMode: 'timer.swissStepMode',
  excludeFromCapture: 'timer.excludeFromCapture',
});

/**
 * Rust `settings` 맵을 프런트 타이머 표시·소리 환경설정 객체로 변환한다.
 * `timer.warningDurationSec === 0`은 반드시 `null`("종료 시까지 계속")로 변환한다.
 * @param {Record<string, any> | null | undefined} settings
 */
export function fromRustSettings(settings) {
  const s = settings ?? {};
  return {
    defaultFace: s['timer.defaultFace'] ?? DEFAULT_TIMER_PREFS.defaultFace,
    defaultDurationSec: Number(s['timer.defaultDurationSec'] ?? DEFAULT_TIMER_PREFS.defaultDurationSec),
    fontId: s['timer.fontId'] ?? DEFAULT_TIMER_PREFS.fontId,
    titleScale: Number(s['timer.titleScale'] ?? DEFAULT_TIMER_PREFS.titleScale),
    noteScale: Number(s['timer.noteScale'] ?? DEFAULT_TIMER_PREFS.noteScale),
    noteAlign: s['timer.noteAlign'] ?? DEFAULT_TIMER_PREFS.noteAlign,
    layoutFocus: s['timer.layoutFocus'] ?? DEFAULT_TIMER_PREFS.layoutFocus,
    volume: Number(s['timer.volume'] ?? DEFAULT_TIMER_PREFS.volume),
    muted: Boolean(s['timer.muted'] ?? DEFAULT_TIMER_PREFS.muted),
    tickEnabled: Boolean(s['timer.tickEnabled'] ?? DEFAULT_TIMER_PREFS.tickEnabled),
    tickSound: s['timer.tickSound'] ?? DEFAULT_TIMER_PREFS.tickSound,
    warningEnabled: Boolean(s['timer.warningEnabled'] ?? DEFAULT_TIMER_PREFS.warningEnabled),
    warningSound: s['timer.warningSound'] ?? DEFAULT_TIMER_PREFS.warningSound,
    warningLeadSeconds: Number(s['timer.warningLeadSec'] ?? DEFAULT_TIMER_PREFS.warningLeadSeconds),
    warningDurationSeconds: normalizeWarningDurationSec(
      s['timer.warningDurationSec'] !== undefined ? s['timer.warningDurationSec'] : DEFAULT_TIMER_PREFS.warningDurationSeconds,
    ),
    endEnabled: Boolean(s['timer.endEnabled'] ?? DEFAULT_TIMER_PREFS.endEnabled),
    endSound: s['timer.endSound'] ?? DEFAULT_TIMER_PREFS.endSound,
    swissStepMode: Boolean(s['timer.swissStepMode'] ?? DEFAULT_TIMER_PREFS.swissStepMode),
    excludeFromCapture: Boolean(s['timer.excludeFromCapture'] ?? DEFAULT_TIMER_PREFS.excludeFromCapture),
  };
}

/**
 * 프런트 키 값을 Rust `settings.rs`에 저장할 원시 값으로 바꾼다(`null` -> `0`).
 * @param {string} prefKey
 * @param {any} value
 */
export function toRustSettingValue(prefKey, value) {
  if (prefKey === 'warningDurationSeconds') {
    return value === null || value === undefined ? 0 : Number(value);
  }
  return value;
}

const SAVE_ERROR_FALLBACKS = Object.freeze({
  ko: Object.freeze({
    'timer.error.readonlyTemp': '설정이 읽기 전용이라 이 창에만 임시 적용됩니다.',
    'timer.error.saveFailed': '설정을 저장하지 못했습니다.',
    'timer.error.saveNetwork': '설정 저장 중 통신 오류가 발생했습니다.',
  }),
  en: Object.freeze({
    'timer.error.readonlyTemp': 'Settings are read-only; changes apply to this window temporarily.',
    'timer.error.saveFailed': 'Could not save settings.',
    'timer.error.saveNetwork': 'A communication error occurred while saving settings.',
  }),
});

function normalizeSyncLang(v) {
  return String(v ?? '').toLowerCase().startsWith('en') ? 'en' : 'ko';
}

/**
 * `settingsRevision` 단조 증가 비교 및 `pendingPatch` 병합을 수행하는 다중 창 동기화 제어기.
 * 저장 지연 중 도착한 이전 revision 응답이 새 로컬 조작을 덮어쓰는 역전을 차단한다.
 * @param {{
 *   initialState?: any,
 *   lang?: string,
 *   t?: (key: string) => string,
 *   updateSetting: (path: string, value: any) => Promise<{ ok: boolean, error?: string, state?: any }>,
 *   onChange: (snapshot: { prefs: any, revision: number, readonly: boolean, saveError: string | null }) => void,
 * }} opts
 */
export function createDisplaySyncController(opts) {
  let lastRevision = Number(opts.initialState?.settingsRevision ?? 0);
  let basePrefs = fromRustSettings(opts.initialState?.settings);
  let readonly = Boolean(opts.initialState?.readonly);
  let lang = normalizeSyncLang(opts.lang ?? opts.initialState?.settings?.['general.lang']);
  let saveError = null;
  let localSeq = 0;

  function resolveMessage(key) {
    if (typeof opts.t === 'function') {
      const translated = opts.t(key);
      if (translated && translated !== key) return translated;
    }
    const table = lang === 'en' ? SAVE_ERROR_FALLBACKS.en : SAVE_ERROR_FALLBACKS.ko;
    return table[key] ?? SAVE_ERROR_FALLBACKS.ko[key];
  }

  /** @type {Map<string, { value: any, seq: number }>} */
  const pendingPatch = new Map();
  /** @type {Map<string, any>} */
  const readonlyLocalOverrides = new Map();

  function buildMergedPrefs() {
    const out = { ...basePrefs };
    for (const [k, v] of readonlyLocalOverrides) out[k] = v;
    for (const [k, entry] of pendingPatch) out[k] = entry.value;
    return out;
  }

  function emitChange() {
    opts.onChange({
      prefs: buildMergedPrefs(),
      revision: lastRevision,
      readonly,
      saveError,
    });
  }

  /**
   * 외부(`state` 이벤트 또는 초기 `getState`)에서 도착한 상태를 revision 검사 후 병합한다.
   * @param {any} state
   */
  function applyRemoteState(state) {
    if (!state) return;
    readonly = Boolean(state.readonly);
    if (state.settings?.['general.lang']) {
      lang = normalizeSyncLang(state.settings['general.lang']);
    }
    const incomingRev = Number(state.settingsRevision ?? 0);
    // 오래된 revision 응답은 무시해 새 로컬 조작이 되돌아가는 현상 차단
    if (incomingRev > 0 && incomingRev < lastRevision) {
      return;
    }
    if (incomingRev >= lastRevision) {
      lastRevision = incomingRev;
      basePrefs = fromRustSettings(state.settings);
      emitChange();
    }
  }

  /**
   * 로컬 환경설정 키 하나를 즉시 반영하고 직렬 저장을 시도한다.
   * 읽기 전용/저장 실패 시 현재 창에는 임시 유지 + 비차단 오류 배너 상태를 설정한다.
   * @param {string} prefKey
   * @param {any} value
   */
  async function updatePref(prefKey, value) {
    const path = PREF_TO_SETTING_PATH[prefKey];
    if (!path) return { ok: false, error: 'unknown-pref' };

    localSeq += 1;
    const seq = localSeq;
    pendingPatch.set(prefKey, { value, seq });
    saveError = null;
    emitChange();

    try {
      const rustVal = toRustSettingValue(prefKey, value);
      const res = await opts.updateSetting(path, rustVal);
      const latestPending = pendingPatch.get(prefKey);

      if (res?.state) {
        readonly = Boolean(res.state.readonly);
        if (res.state.settings?.['general.lang']) {
          lang = normalizeSyncLang(res.state.settings['general.lang']);
        }
        const rev = Number(res.state.settingsRevision ?? lastRevision);
        if (rev >= lastRevision) {
          lastRevision = rev;
          basePrefs = fromRustSettings(res.state.settings);
        }
      }

      if (!res?.ok || readonly) {
        // 읽기 전용이거나 저장 실패면 현재 창에는 임시 값을 유지하고 배너 경고 노출
        readonlyLocalOverrides.set(prefKey, value);
        if (latestPending && latestPending.seq === seq) {
          pendingPatch.delete(prefKey);
        }
        saveError =
          res?.error ??
          (readonly ? resolveMessage('timer.error.readonlyTemp') : resolveMessage('timer.error.saveFailed'));
        emitChange();
        return { ok: false, error: saveError };
      }

      readonlyLocalOverrides.delete(prefKey);
      if (latestPending && latestPending.seq === seq) {
        pendingPatch.delete(prefKey);
      }
      saveError = null;
      emitChange();
      return { ok: true };
    } catch (err) {
      const latestPending = pendingPatch.get(prefKey);
      readonlyLocalOverrides.set(prefKey, value);
      if (latestPending && latestPending.seq === seq) {
        pendingPatch.delete(prefKey);
      }
      saveError = resolveMessage('timer.error.saveNetwork');
      emitChange();
      return { ok: false, error: err ? saveError : saveError };
    }
  }

  return {
    get snapshot() {
      return { prefs: buildMergedPrefs(), revision: lastRevision, readonly, saveError };
    },
    get pendingCount() {
      return pendingPatch.size;
    },
    applyRemoteState,
    updatePref,
  };
}
