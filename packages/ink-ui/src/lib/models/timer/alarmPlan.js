// 정확한 정수초 경계·예고 알람·절전 복귀 계획 계산 (PRD §5.1~5.2, §7.3)

export const SLEEP_GRACE_MS = 30_000;

/**
 * Rust 설정 `timer.warningDurationSec` (`0, 2, 5, 10, 20`)를 프런트 계획으로 변환한다.
 * `0`은 반드시 `null` ("종료 시까지 계속")로 변환한다(PRD §5.2).
 * @param {number | null | undefined} sec
 * @returns {number | null}
 */
export function normalizeWarningDurationSec(sec) {
  if (sec === null || sec === undefined) return null;
  const n = Number(sec);
  if (!Number.isFinite(n) || n <= 0) return null;
  return n;
}

/**
 * 카운트다운에서 현재 `remainingMs` 이후 **다음 정수초 경계 남은 시간(ms)**을 계산한다.
 * 예: `1000.5ms` -> `1000ms` (0.5ms 뒤 한 박자 누락 없음), `1000.0ms` -> `0ms`, `0` 이하 -> `null`.
 * @param {number} remainingMs
 * @returns {number | null}
 */
export function nextCountdownBoundaryRemainingMs(remainingMs) {
  const rem = Number(remainingMs);
  if (!Number.isFinite(rem) || rem <= 0) return null;
  return Math.max(0, (Math.ceil(rem / 1000) - 1) * 1000);
}

/**
 * 스톱워치에서 현재 `elapsedMs` 이후 **다음 정수초 경계 경과 시간(ms)**을 계산한다.
 * 예: `999.5ms` -> `1000ms` (0.5ms 뒤), `1000.0ms` -> `2000ms`.
 * @param {number} elapsedMs
 * @returns {number}
 */
export function nextStopwatchBoundaryElapsedMs(elapsedMs) {
  const elapsed = Math.max(0, Number(elapsedMs) || 0);
  return (Math.floor(elapsed / 1000) + 1) * 1000;
}

/**
 * 카운트다운·알람 설정으로부터 예고/틱/종료 계획을 계산한다.
 * @param {{
 *   mode: 'countdown'|'stopwatch',
 *   totalMs: number,
 *   remainingMs: number,
 *   elapsedMs: number,
 *   warningEnabled?: boolean,
 *   warningLeadSec?: number,
 *   warningDurationSec?: number | null,
 *   endEnabled?: boolean,
 *   warningFired?: boolean,
 * }} params
 */
export function computeAlarmPlan(params) {
  const isCountdown = params.mode === 'countdown';
  const totalMs = Math.max(0, Number(params.totalMs) || 0);
  const remainingMs = Math.max(0, Number(params.remainingMs) || 0);
  const elapsedMs = Math.max(0, Number(params.elapsedMs) || 0);
  const warningLeadSeconds = Math.max(0, Number(params.warningLeadSec) || 10);
  const warningDurationSeconds = normalizeWarningDurationSec(params.warningDurationSec);
  const warningTriggerMs = Math.min(totalMs, warningLeadSeconds * 1000);

  // 전체 길이가 예고 시간과 같거나 더 짧으면 시작 즉시 울리지 않고, 종료 1초 전에는 중복 생략 가능
  const warningEligible = Boolean(
    isCountdown &&
    params.warningEnabled !== false &&
    warningLeadSeconds > 0 &&
    totalMs > warningLeadSeconds * 1000,
  );

  const warningWindowActive = Boolean(
    warningEligible &&
    remainingMs > 0 &&
    remainingMs <= warningTriggerMs &&
    (warningDurationSeconds === null || remainingMs >= warningTriggerMs - warningDurationSeconds * 1000),
  );

  const shouldTriggerWarningNow = Boolean(
    warningEligible &&
    !params.warningFired &&
    remainingMs > 0 &&
    remainingMs <= warningTriggerMs,
  );

  const nextTickRemainingMs = isCountdown ? nextCountdownBoundaryRemainingMs(remainingMs) : null;
  const nextTickElapsedMs = isCountdown ? null : nextStopwatchBoundaryElapsedMs(elapsedMs);
  const nextTickWaitMs = isCountdown
    ? (nextTickRemainingMs == null ? null : Math.max(0, remainingMs - nextTickRemainingMs))
    : Math.max(0, nextTickElapsedMs - elapsedMs);

  return {
    warningEligible,
    warningLeadSeconds,
    warningDurationSeconds,
    warningTriggerMs,
    warningWindowActive,
    shouldTriggerWarningNow,
    endEligible: Boolean(isCountdown && params.endEnabled !== false),
    nextTickRemainingMs,
    nextTickElapsedMs,
    nextTickWaitMs,
  };
}

/**
 * 절전 복귀(SystemEvent::Resume) 시 경과 초과 시간(`overdueMs`)에 따른 복구 정책을 결정한다.
 * - 지나간 틱 소리는 모두 폐기한다(`discardMissedTicks: true`).
 * - 완료 초과가 `<= 30s`이면 종료음 1회 허용, `> 30s`이면 무음 완료 처리(PRD §5.2).
 * @param {number} overdueMs  예정 완료 시각 대비 경과 초과(ms)
 */
export function resolveResumeRecovery(overdueMs) {
  const overdue = Math.max(0, Number(overdueMs) || 0);
  return {
    discardMissedTicks: true,
    playEndSoundOnce: overdue <= SLEEP_GRACE_MS,
    silentComplete: overdue > SLEEP_GRACE_MS,
  };
}
