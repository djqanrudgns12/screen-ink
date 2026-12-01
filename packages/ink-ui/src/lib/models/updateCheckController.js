import { t } from '../i18n/index.svelte.js';

/**
 * 일반/앱 정보 페이지에서 공유하는 수동 업데이트 확인 상태 머신 컨트롤러.
 * 언마운트(`dispose()`) 이후 비동기 결과가 도착해도 상태를 덮어쓰지 않도록 `alive` 가드를 유지한다.
 *
 * @param {{
 *   getClient: () => any,
 *   prefix?: string,
 *   canCheck?: () => boolean,
 *   onChange: (patch: { checkingUpdate?: boolean, checkNotice?: string }) => void,
 * }} opts
 */
export function createUpdateCheckController(opts) {
  let alive = true;
  let checkSeq = 0;
  let checkingUpdate = false;
  let pendingRequestId = '';
  /** @type {ReturnType<typeof setTimeout> | null} */
  let safetyTimer = null;

  function clearSafetyTimer() {
    if (safetyTimer) {
      clearTimeout(safetyTimer);
      safetyTimer = null;
    }
  }

  /** @param {import('@screen-ink/client').UpdateCheckFinished} result */
  function applyOutcome(result) {
    if (!alive) return;
    clearSafetyTimer();
    checkingUpdate = false;
    pendingRequestId = '';
    let checkNotice = '';
    switch (result.outcome) {
      case 'latest':
        checkNotice = t('updateUi.checkResult.latest');
        break;
      case 'available':
        checkNotice = '';
        break;
      case 'active':
        checkNotice = t('updateUi.checkResult.active');
        break;
      case 'deferred':
        checkNotice = t('updateUi.checkResult.deferred');
        break;
      case 'rateLimited':
        checkNotice = t('updateUi.checkResult.rateLimited', {
          s: Math.max(1, Number(result.retryAfterSecs ?? 60)),
        });
        break;
      case 'storeManaged':
        checkNotice = t('update.storeManaged');
        break;
      case 'failed':
      case 'cancelled':
      default:
        checkNotice = t('updateUi.checkResult.failed');
        break;
    }
    opts.onChange({ checkingUpdate: false, checkNotice });
  }

  function handleCheckEvent(event) {
    if (!alive) return false;
    if (event?.type === 'updateCheckFinished' && event.result && event.result.requestId === pendingRequestId) {
      applyOutcome(event.result);
      return true;
    }
    return false;
  }

  async function startCheck() {
    if (!alive || checkingUpdate || opts.canCheck?.() === false) return;
    clearSafetyTimer();
    const requestId = `${opts.prefix ?? 'check'}-${Date.now()}-${++checkSeq}`;
    pendingRequestId = requestId;
    checkingUpdate = true;
    opts.onChange({ checkingUpdate: true, checkNotice: '' });

    safetyTimer = setTimeout(() => {
      if (!alive || pendingRequestId !== requestId) return;
      const client = opts.getClient();
      if (typeof client?.getUpdateCheckResult === 'function') {
        void client
          .getUpdateCheckResult(requestId)
          .then((found) => {
            if (!alive || pendingRequestId !== requestId) return;
            if (found) {
              applyOutcome(found);
            } else {
              checkingUpdate = false;
              opts.onChange({ checkingUpdate: false, checkNotice: t('updateUi.checkResult.timeout') });
            }
          })
          .catch(() => {
            if (!alive || pendingRequestId !== requestId) return;
            checkingUpdate = false;
            opts.onChange({ checkingUpdate: false, checkNotice: t('updateUi.checkResult.timeout') });
          });
      } else {
        checkingUpdate = false;
        opts.onChange({ checkingUpdate: false, checkNotice: t('updateUi.checkResult.timeout') });
      }
    }, 40_000);

    try {
      const client = opts.getClient();
      await client?.whenUpdateReady?.();
      await client?.run?.('update.check', undefined, { requestId });
    } catch {
      if (alive && pendingRequestId === requestId) {
        clearSafetyTimer();
        pendingRequestId = '';
        checkingUpdate = false;
        opts.onChange({ checkingUpdate: false, checkNotice: t('updateUi.checkResult.failed') });
      }
    }
  }

  function dispose() {
    alive = false;
    clearSafetyTimer();
  }

  return {
    startCheck,
    handleCheckEvent,
    dispose,
    get pendingRequestId() {
      return pendingRequestId;
    },
  };
}
