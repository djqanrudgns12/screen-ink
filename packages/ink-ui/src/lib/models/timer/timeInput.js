// 타이머 직접 시간 입력 파서·클램프·편집 대상 가드 (00:01 ~ 60:00)

export const MIN_DIRECT_TIME_SEC = 1;
export const MAX_DIRECT_TIME_SEC = 3600;

/**
 * 전체 초(1..3600)를 입력용 `{ minutes, seconds }` 분/초 쌍으로 분해한다.
 * @param {number} totalSec
 */
export function secondsToParts(totalSec) {
  const n = Math.round(Number(totalSec));
  const clamped = Number.isFinite(n)
    ? Math.max(MIN_DIRECT_TIME_SEC, Math.min(MAX_DIRECT_TIME_SEC, n))
    : 300;
  return {
    minutes: Math.floor(clamped / 60),
    seconds: clamped % 60,
  };
}

/**
 * 분/초 입력값을 1..3600초 정수로 변환·클램프한다.
 * 예: `(0, 90) -> 90`, `(60, 30) -> 3600`, `(0, 0) -> 1`.
 * @param {number | string} minutesRaw
 * @param {number | string} secondsRaw
 * @returns {number}
 */
export function partsToClampedSeconds(minutesRaw, secondsRaw) {
  const mClean = String(minutesRaw ?? '').trim();
  const sClean = String(secondsRaw ?? '').trim();
  const m = mClean === '' ? 0 : Math.floor(Number(mClean));
  const s = sClean === '' ? 0 : Math.floor(Number(sClean));
  const safeM = Number.isFinite(m) && m >= 0 ? m : 0;
  const safeS = Number.isFinite(s) && s >= 0 ? s : 0;
  const total = safeM * 60 + safeS;
  if (!Number.isFinite(total)) return MIN_DIRECT_TIME_SEC;
  return Math.max(MIN_DIRECT_TIME_SEC, Math.min(MAX_DIRECT_TIME_SEC, total));
}

/**
 * `"05:00"`, `"2:30"`, `"90"`, `"60:00"` 같은 빠른 문자열 입력을 1..3600초로 파싱한다.
 * 해석할 수 없으면 `null`을 반환한다.
 * @param {string} raw
 * @returns {number | null}
 */
export function parseQuickTimeString(raw) {
  const src = String(raw ?? '').trim();
  if (!src) return null;
  const colon = /^(\d{1,3})\s*:\s*(\d{1,3})$/.exec(src);
  if (colon) {
    return partsToClampedSeconds(Number(colon[1]), Number(colon[2]));
  }
  if (/^\d{1,5}$/.test(src)) {
    const n = Number(src);
    if (!Number.isFinite(n)) return null;
    return Math.max(MIN_DIRECT_TIME_SEC, Math.min(MAX_DIRECT_TIME_SEC, n));
  }
  return null;
}

/**
 * 초 값을 `{ mm, ss, label }` 표시 문자열로 변환한다.
 * @param {number} totalSec
 */
export function formatTimeParts(totalSec) {
  const { minutes, seconds } = secondsToParts(totalSec);
  const mm = String(minutes).padStart(2, '0');
  const ss = String(seconds).padStart(2, '0');
  return { mm, ss, label: `${mm}:${ss}` };
}

/**
 * 키보드 단축키(`Space`, `R`, `W`, `T` 등)가 편집 중인 입력 요소를 방해하지 않도록 판별한다.
 * @param {EventTarget | null} target
 * @returns {boolean}
 */
export function isEditableTarget(target) {
  if (!target || typeof target !== 'object') return false;
  const el = /** @type {HTMLElement} */ (target);
  const tag = el.tagName?.toLowerCase?.();
  if (tag === 'input' || tag === 'textarea' || tag === 'select' || el.isContentEditable) {
    return true;
  }
  if (typeof el.closest === 'function' && el.closest('[data-time-input-popover]')) {
    return true;
  }
  return false;
}
