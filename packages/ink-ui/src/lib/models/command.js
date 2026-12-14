// 통일 비동기 명령 계층:
// - fireAndLog / safeCall: 단발 비동기 호출 오류 포착 및 진단 로그 기록
// - createSyncSignal: 키별 최신값 합치기 + 재시도 + dispose (백엔드 상태 동기 신호용)
// - runAction: 사용자 명령 실행 시 실패하면 화면 닫기 보류 + 롤백 + getState() 1회 재동기
// - createOptimisticSettingUpdater: 낙관적 설정 반영 + 실패 시 직전 확인값 롤백
import {
  createOptimisticSettingUpdater as createBaseOptimisticSettingUpdater,
  fireAndLog,
  formatErrorMessage,
  logUiError,
  safeCall,
} from './safeCall.js';

export { fireAndLog, formatErrorMessage, logUiError, safeCall };

/**
 * 응답값이 논리 실패(`{ ok: false }`)인지 판별한다.
 * @param {unknown} value
 * @returns {value is { ok: false, error?: unknown, message?: unknown }}
 */
function isLogicalFailure(value) {
  return Boolean(value && typeof value === 'object' && /** @type {{ ok?: unknown }} */ (value).ok === false);
}

/**
 * 사용자 명령을 안전하게 실행한다.
 * 거부(reject)되거나 `{ ok: false }`가 반환되면 `onSuccess`(예: 창·토스트 닫기)를 호출하지 않고 보류하며,
 * `onRollback`·`onError` 실행 후 `client.getState()`로 1회 상태를 재동기한다.
 *
 * @template T
 * @param {{ getState?: () => Promise<any>, uiLog?: (level: string, message: string) => unknown } | null | undefined} client
 * @param {string} label
 * @param {(() => T | Promise<T>) | Promise<T>} fnOrPromise
 * @param {{
 *   level?: 'warn' | 'error' | 'info' | 'debug',
 *   fallbackMessage?: string,
 *   silent?: boolean,
 *   resyncOnFailure?: boolean,
 *   onSuccess?: (value: T) => void | Promise<void>,
 *   onRollback?: () => void | Promise<void>,
 *   onError?: (message: string, err: unknown) => void,
 *   onResync?: (state: any) => void,
 * }} [opts]
 * @returns {Promise<{ ok: true, value: T, message: '' } | { ok: false, value: T | undefined, message: string }>}
 */
export async function runAction(client, label, fnOrPromise, opts = {}) {
  const {
    level = 'warn',
    fallbackMessage = '',
    silent = false,
    resyncOnFailure = true,
    onSuccess = undefined,
    onRollback = undefined,
    onError = undefined,
    onResync = undefined,
  } = opts;

  let capturedMessage = '';
  const r = await safeCall(client, label, fnOrPromise, {
    level,
    fallbackMessage,
    silent,
    onError: (_err, msg) => {
      capturedMessage = msg;
    },
  });

  const logicalFail = r.ok && isLogicalFailure(r.value);
  if (r.ok && !logicalFail) {
    await onSuccess?.(r.value);
    return { ok: true, value: r.value, message: '' };
  }

  let errorObj = r.ok ? (r.value?.error ?? r.value?.message ?? 'command returned ok:false') : r.error;
  let message = capturedMessage;
  if (logicalFail) {
    message = formatErrorMessage(errorObj, fallbackMessage);
    if (!silent) {
      logUiError(client, label, errorObj, level);
    }
  }

  try {
    await onRollback?.();
  } catch {
    // 롤백 콜백 예외로 흐름이 끊기지 않도록 방어
  }

  try {
    onError?.(message || fallbackMessage, errorObj);
  } catch {
    // 오류 알림 콜백 예외 방어
  }

  if (resyncOnFailure && typeof client?.getState === 'function') {
    const synced = await safeCall(client, `${label}.resync`, () => client.getState(), { silent: true });
    if (synced.ok && synced.value !== undefined) {
      try {
        onResync?.(synced.value);
      } catch {
        // 재동기 반영 중 예외 방어
      }
    }
  }

  return { ok: false, value: r.value, message: message || fallbackMessage };
}

/**
 * 백엔드 상태 동기 신호 제어기:
 * 같은 키로 연속 발송되는 신호는 전송 중 최신값 1건으로 합치고,
 * 일시 실패 시 재시도하며 언마운트(`dispose()`) 시 대기 타이머와 큐를 즉시 정리한다.
 *
 * @template T
 * @param {{
 *   getClient: () => { uiLog?: (level: string, message: string) => unknown } | null | undefined,
 *   label: string,
 *   send: (payload: T, key: string) => unknown | Promise<unknown>,
 *   maxRetries?: number,
 *   retryDelayMs?: number,
 *   level?: 'warn' | 'error' | 'info' | 'debug',
 * }} opts
 */
export function createSyncSignal(opts) {
  const maxRetries = Math.max(0, Math.trunc(opts.maxRetries ?? 1));
  const retryDelayMs = Math.max(0, Number(opts.retryDelayMs ?? 40));
  const level = opts.level ?? 'warn';

  let disposed = false;

  /**
   * @typedef {{
   *   hasPending: boolean,
   *   latestPayload: T | undefined,
   *   version: number,
   *   running: boolean,
   *   retryTimer: ReturnType<typeof setTimeout> | null,
   *   retryResolve: (() => void) | null,
   *   waiters: Array<(ok: boolean) => void>,
   * }} KeySlot
   */

  /** @type {Map<string, KeySlot>} */
  const slots = new Map();

  /** @param {KeySlot} slot */
  function cancelRetryWait(slot) {
    if (slot.retryTimer !== null) {
      clearTimeout(slot.retryTimer);
      slot.retryTimer = null;
    }
    if (slot.retryResolve) {
      const wake = slot.retryResolve;
      slot.retryResolve = null;
      wake();
    }
  }

  /**
   * @param {string} key
   * @param {KeySlot} slot
   */
  async function drainKey(key, slot) {
    if (slot.running || disposed) return;
    slot.running = true;
    let lastOk = true;
    try {
      while (!disposed && slot.hasPending) {
        const payload = /** @type {T} */ (slot.latestPayload);
        const targetVersion = slot.version;
        slot.hasPending = false;
        slot.latestPayload = undefined;

        let attempt = 0;
        let sent = false;
        while (!disposed) {
          const client = opts.getClient();
          const isFinalAttempt = attempt >= maxRetries;
          const r = await safeCall(
            client,
            `${opts.label}:${key}`,
            () => opts.send(payload, key),
            { level, silent: !isFinalAttempt },
          );
          const ok = r.ok && !isLogicalFailure(r.value);
          if (ok) {
            sent = true;
            break;
          }
          if (r.ok && isLogicalFailure(r.value) && isFinalAttempt) {
            logUiError(client, `${opts.label}:${key}`, r.value?.error ?? 'sync failed', level);
          }
          // 재시도 전에 이미 더 최신 값이 들어왔다면 옛 값 재시도를 건너뛰고 최신 값을 바로 보낸다
          if (slot.hasPending || slot.version !== targetVersion) {
            break;
          }
          if (isFinalAttempt || disposed) {
            break;
          }
          attempt += 1;
          if (retryDelayMs > 0) {
            await new Promise((resolve) => {
              slot.retryResolve = /** @type {() => void} */ (resolve);
              slot.retryTimer = setTimeout(() => {
                slot.retryTimer = null;
                slot.retryResolve = null;
                resolve(undefined);
              }, retryDelayMs);
            });
          }
          if (slot.hasPending || slot.version !== targetVersion) {
            break;
          }
        }
        lastOk = sent;
      }
    } finally {
      slot.running = false;
      const waiters = slot.waiters.splice(0, slot.waiters.length);
      if (!slot.hasPending && slot.retryTimer === null) {
        slots.delete(key);
      }
      for (const resolve of waiters) {
        resolve(!disposed && lastOk);
      }
    }
  }

  /**
   * `send(payload)`(기본 키 `'default'`) 또는 `send(key, payload)` 형태로 최신 동기 신호를 보낸다.
   * @param {string | T} keyOrPayload
   * @param {T} [maybePayload]
   * @returns {Promise<boolean>}
   */
  function send(keyOrPayload, maybePayload) {
    if (disposed) return Promise.resolve(false);
    const hasExplicitKey = arguments.length >= 2;
    const key = hasExplicitKey ? String(keyOrPayload) : 'default';
    const payload = /** @type {T} */ (hasExplicitKey ? maybePayload : keyOrPayload);

    let slot = slots.get(key);
    if (!slot) {
      slot = {
        hasPending: false,
        latestPayload: undefined,
        version: 0,
        running: false,
        retryTimer: null,
        retryResolve: null,
        waiters: [],
      };
      slots.set(key, slot);
    }

    slot.latestPayload = payload;
    slot.hasPending = true;
    slot.version += 1;
    cancelRetryWait(slot);

    return new Promise((resolve) => {
      slot.waiters.push(resolve);
      void drainKey(key, slot);
    });
  }

  /**
   * 특정 키(생략 시 전체)의 대기 중인 동기 신호를 취소한다.
   * @param {string} [key]
   */
  function clear(key) {
    if (key !== undefined) {
      const k = String(key);
      const slot = slots.get(k);
      if (!slot) return;
      slot.hasPending = false;
      slot.latestPayload = undefined;
      slot.version += 1;
      cancelRetryWait(slot);
      if (!slot.running) {
        const waiters = slot.waiters.splice(0, slot.waiters.length);
        slots.delete(k);
        for (const resolve of waiters) resolve(false);
      }
      return;
    }
    for (const k of [...slots.keys()]) {
      clear(k);
    }
  }

  function dispose() {
    if (disposed) return;
    disposed = true;
    clear();
  }

  return { send, clear, dispose };
}

/**
 * 낙관적 설정 변경 + 실패 롤백 제어기(기본 옵션 보강 래퍼).
 * @param {{
 *   getClient: () => { updateSetting: (path: string, value: any) => Promise<any>, uiLog?: (level: string, message: string) => unknown } | null | undefined,
 *   labelPrefix: string,
 *   getSettings: () => Record<string, any>,
 *   setSettings: (next: Record<string, any>) => void,
 *   isReadonly?: () => boolean,
 *   getFallbackMessage?: () => string,
 *   onError?: (message: string) => void,
 *   onClearError?: () => void,
 *   beforeRollback?: () => Promise<void> | void,
 *   onRollback?: (path: string, restored: Record<string, any>) => void,
 * }} opts
 */
export function createOptimisticSettingUpdater(opts) {
  return createBaseOptimisticSettingUpdater({
    ...opts,
    isReadonly: opts.isReadonly ?? (() => false),
    getFallbackMessage: opts.getFallbackMessage ?? (() => ''),
    onError: opts.onError ?? (() => {}),
  });
}
