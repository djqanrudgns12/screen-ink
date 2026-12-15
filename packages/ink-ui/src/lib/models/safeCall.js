// 비동기 UI 호출 안전 래퍼: 부동 약속 거부 방지, 진단 로그 기록, 사용자 오류 메시지 포맷.

/**
 * 오류 객체·문자열에서 사용자에게 보여 줄 수 있는 짧은 메시지를 꺼낸다.
 * @param {unknown} err
 * @param {string} [fallback='']
 * @returns {string}
 */
export function formatErrorMessage(err, fallback = '') {
  if (typeof err === 'string') {
    const trimmed = err.trim();
    return trimmed || fallback;
  }
  if (err && typeof err === 'object') {
    const raw = /** @type {{ message?: unknown, error?: unknown }} */ (err).message ??
      /** @type {{ error?: unknown }} */ (err).error;
    if (typeof raw === 'string' && raw.trim()) {
      return raw.trim();
    }
  }
  return fallback;
}

/**
 * 진단 로그(`client.uiLog`)에 오류를 안전하게 남긴다(uiLog 자체가 실패해도 예외를 던지지 않음).
 * @param {{ uiLog?: (level: string, message: string) => unknown } | null | undefined} client
 * @param {string} label
 * @param {unknown} err
 * @param {'warn' | 'error' | 'info' | 'debug'} [level='warn']
 */
export function logUiError(client, label, err, level = 'warn') {
  const detail = formatErrorMessage(err, 'unknown error');
  const line = `${label}: ${detail}`.slice(0, 400);
  if (typeof client?.uiLog === 'function') {
    try {
      void Promise.resolve(client.uiLog(level, line)).catch(() => {});
    } catch {
      // 진단 로그 호출 자체가 동기 예외를 던져도 화면 흐름을 깨지 않는다.
    }
  }
}

/**
 * 비동기 작업(또는 Promise)을 안전하게 실행해 미처리 거부를 막고 진단 로그·오류 콜백을 처리한다.
 * @template T
 * @param {{ uiLog?: (level: string, message: string) => unknown } | null | undefined} client
 * @param {string} label
 * @param {(() => T | Promise<T>) | Promise<T> | null | undefined} fnOrPromise
 * @param {{
 *   level?: 'warn' | 'error' | 'info' | 'debug',
 *   fallbackValue?: T,
 *   fallbackMessage?: string,
 *   silent?: boolean,
 *   onError?: (err: unknown, message: string) => void,
 * }} [opts]
 * @returns {Promise<{ ok: true, value: T, error: null, message: '' } | { ok: false, value: T | undefined, error: unknown, message: string }>}
 */
export async function safeCall(client, label, fnOrPromise, opts = {}) {
  const {
    level = 'warn',
    fallbackValue = undefined,
    fallbackMessage = '',
    silent = false,
    onError = undefined,
  } = opts;
  try {
    const raw = typeof fnOrPromise === 'function' ? fnOrPromise() : fnOrPromise;
    const value = await raw;
    return { ok: true, value, error: null, message: '' };
  } catch (err) {
    const message = formatErrorMessage(err, fallbackMessage);
    if (!silent) {
      logUiError(client, label, err, level);
    }
    try {
      onError?.(err, message);
    } catch {
      // 콜백 오류로 Promise가 다시 reject되지 않도록 방어
    }
    return { ok: false, value: fallbackValue, error: err, message };
  }
}

/**
 * 반환값을 쓰지 않는 비동기 호출(부동 약속)을 안전하게 실행하고 실패 시 진단 로그를 남긴다.
 * @param {{ uiLog?: (level: string, message: string) => unknown } | null | undefined} client
 * @param {string} label
 * @param {(() => unknown) | Promise<unknown> | null | undefined} fnOrPromise
 * @param {Parameters<typeof safeCall>[3]} [opts]
 */
export function fireAndLog(client, label, fnOrPromise, opts = {}) {
  void safeCall(client, label, fnOrPromise, opts);
}

/**
 * 낙관적 UI 갱신 후 `client.updateSetting`이 거부되거나 `{ ok: false }`를 반환하면
 * 직전 확인값으로 되돌리고 사용자 오류를 알리는 설정 갱신 제어기.
 *
 * @param {{
 *   getClient: () => { updateSetting: (path: string, value: any) => Promise<any>, uiLog?: (level: string, message: string) => unknown } | null | undefined,
 *   labelPrefix: string,
 *   getSettings: () => Record<string, any>,
 *   setSettings: (next: Record<string, any>) => void,
 *   isReadonly: () => boolean,
 *   getFallbackMessage: () => string,
 *   onError: (message: string) => void,
 *   onClearError?: () => void,
 *   beforeRollback?: () => Promise<void> | void,
 *   onRollback?: (path: string, restored: Record<string, any>) => void,
 * }} opts
 */
export function createOptimisticSettingUpdater(opts) {
  let stateEpoch = 0;
  let disposed = false;
  /** @type {Map<string, number>} */
  const seqByPath = new Map();
  /** @type {Map<string, { hadPrev: boolean, value: any, count: number }>} */
  const inFlightByPath = new Map();
  /**
   * 경로별 가장 최근 요청 번호. 서버 스냅샷(`markSynced`)이 와도 지우지 않는다.
   * 되돌리기는 세대(`stateEpoch`)로 막지만, 실패 알림은 "같은 설정에 더 새로운 요청이 없었는가"로만 판단한다.
   * 백엔드는 실패를 되돌린 뒤 상태를 먼저 방송하므로, 세대만 보면 실패 문구가 거의 늘 사라진다.
   */
  let requestSeq = 0;
  /** @type {Map<string, number>} */
  const latestRequestByPath = new Map();

  function markSynced() {
    stateEpoch += 1;
    seqByPath.clear();
    inFlightByPath.clear();
  }

  function dispose() {
    disposed = true;
    markSynced();
    latestRequestByPath.clear();
  }

  /**
   * @param {string} path
   * @param {any} value
   * @returns {Promise<boolean>}
   */
  async function set(path, value) {
    if (disposed || opts.isReadonly()) return false;
    const client = opts.getClient();
    const cur = opts.getSettings();
    const existing = inFlightByPath.get(path);
    if (!existing) {
      inFlightByPath.set(path, {
        hadPrev: Object.prototype.hasOwnProperty.call(cur, path),
        value: cur[path],
        count: 1,
      });
    } else {
      existing.count += 1;
    }

    const epoch = stateEpoch;
    const seq = (seqByPath.get(path) ?? 0) + 1;
    seqByPath.set(path, seq);
    const requestId = ++requestSeq;
    latestRequestByPath.set(path, requestId);
    opts.onClearError?.();
    opts.setSettings({ ...cur, [path]: value });

    let errorMessage = '';
    const label = `${opts.labelPrefix}.updateSetting:${path}`;
    const r = await safeCall(client, label, () => client?.updateSetting(path, value), {
      fallbackMessage: opts.getFallbackMessage(),
      onError: (_err, msg) => {
        errorMessage = msg;
      },
    });

    const logicalFail =
      r.ok &&
      Boolean(r.value) &&
      typeof r.value === 'object' &&
      /** @type {{ ok?: unknown }} */ (r.value).ok === false;

    if (r.ok && !logicalFail) {
      if (latestRequestByPath.get(path) === requestId) latestRequestByPath.delete(path);
      if (!disposed && stateEpoch === epoch) {
        const entry = inFlightByPath.get(path);
        if (entry) {
          entry.count -= 1;
          if (entry.count <= 0 || seqByPath.get(path) === seq) {
            inFlightByPath.delete(path);
          } else {
            entry.hadPrev = true;
            entry.value = value;
          }
        }
      }
      return true;
    }

    if (logicalFail) {
      const rawErr = /** @type {{ error?: unknown }} */ (r.value).error;
      errorMessage = formatErrorMessage(rawErr, opts.getFallbackMessage());
      logUiError(client, label, rawErr ?? errorMessage);
    }

    if (disposed) return false;
    if (opts.beforeRollback) {
      await opts.beforeRollback();
    }
    if (disposed) return false;

    const isLatestRequest = latestRequestByPath.get(path) === requestId;
    if (isLatestRequest) latestRequestByPath.delete(path);

    if (stateEpoch === epoch) {
      const entry = inFlightByPath.get(path);
      if (entry) entry.count -= 1;
      if (seqByPath.get(path) === seq) {
        const latest = opts.getSettings();
        const restored = { ...latest };
        if (entry?.hadPrev) {
          restored[path] = entry.value;
        } else {
          delete restored[path];
        }
        inFlightByPath.delete(path);
        opts.setSettings(restored);
        opts.onRollback?.(path, restored);
        opts.onError(errorMessage || opts.getFallbackMessage());
      } else if (entry && entry.count <= 0) {
        inFlightByPath.delete(path);
      }
    } else if (isLatestRequest) {
      // 서버 스냅샷이 이미 실제 값을 알려 줬다 → 값은 그대로 두고 실패 사실만 알린다.
      opts.onError(errorMessage || opts.getFallbackMessage());
    }
    return false;
  }

  return { set, markSynced, dispose };
}
