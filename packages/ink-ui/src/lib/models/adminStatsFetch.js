// 관리자 통계 조회 순서: 조회문 6개를 만들고, Rust 명령(adminStatsQuery)으로 3개씩 보내 결과를 조립한다.
// - 핵심 3개(summary·daily·breakdown) 중 하나라도 실패하면 전체 실패로 본다.
// - 보조 3개(hourly·workflowDetails·uxAndRelease)는 실패해도 나머지를 보여 주고, 실패 항목만 표시한다.
// 통신은 하지 않는다(client가 한다). 키는 화면에 오지 않는다.
import {
  CORE_SECTIONS,
  OPTIONAL_SECTIONS,
  assembleAdminStats,
  buildAdminStatsQueries,
  isCompleteQueryResult,
} from './adminStats.js';

/** PostHog가 프로젝트당 동시에 돌리는 쿼리 수 */
export const MAX_PARALLEL_QUERIES = 3;

/** 화면이 아는 오류 코드(나머지는 UNKNOWN) */
export const KNOWN_ERROR_CODES = Object.freeze([
  'NOT_CONFIGURED',
  'KEY_FILE_INVALID',
  'UNSUPPORTED',
  'POSTHOG_ACCESS',
  'POSTHOG_PROJECT_NOT_FOUND',
  'RATE_LIMIT',
  'POSTHOG_QUERY_INVALID',
  'POSTHOG_ERROR',
  'NETWORK',
  'TIMEOUT',
  'INCOMPLETE',
]);

/** 다시 시도해도 안 되는 오류(설정을 고쳐야 함) */
const FATAL_CODES = new Set(['NOT_CONFIGURED', 'KEY_FILE_INVALID', 'UNSUPPORTED', 'POSTHOG_ACCESS', 'POSTHOG_PROJECT_NOT_FOUND', 'POSTHOG_QUERY_INVALID']);

/**
 * @typedef {{ code: string, retryable: boolean, fatal: boolean, status?: number, retryAfterMs?: number, hint?: string, section?: string }} AdminStatsFailure
 */

/**
 * 명령 거부 값(Rust 오류 객체·문자열·Error)을 한 모양으로 맞춘다.
 * @param {unknown} err
 * @param {string} [section]
 * @returns {AdminStatsFailure}
 */
export function normalizeFailure(err, section) {
  const raw = err && typeof err === 'object' ? /** @type {Record<string, any>} */ (err) : {};
  const code = typeof raw.code === 'string' && KNOWN_ERROR_CODES.includes(raw.code) ? raw.code : 'UNKNOWN';
  /** @type {AdminStatsFailure} */
  const out = { code, retryable: raw.retryable === true, fatal: FATAL_CODES.has(code) };
  if (typeof raw.status === 'number') out.status = raw.status;
  if (typeof raw.retryAfterMs === 'number') out.retryAfterMs = raw.retryAfterMs;
  if (typeof raw.hint === 'string' && raw.hint) out.hint = raw.hint.slice(0, 240);
  if (section) out.section = section;
  return out;
}

/**
 * 오류 코드 → i18n 키(`adminStats.error.<camelCase>`).
 * @param {string} code
 */
export function errorMessageKey(code) {
  const known = KNOWN_ERROR_CODES.includes(code) ? code : 'UNKNOWN';
  const camel = known.toLowerCase().replace(/_([a-z0-9])/g, (_, c) => c.toUpperCase());
  return `adminStats.error.${camel}`;
}

/**
 * 동시 실행 수를 제한해 작업들을 돌린다(결과 순서 유지, 하나가 실패해도 나머지는 끝까지).
 * @template T
 * @param {Array<() => Promise<T>>} tasks
 * @param {number} limit
 * @returns {Promise<Array<{ ok: true, value: T } | { ok: false, error: unknown }>>}
 */
export async function runLimited(tasks, limit) {
  /** @type {Array<{ ok: true, value: T } | { ok: false, error: unknown }>} */
  const results = new Array(tasks.length);
  let next = 0;
  const worker = async () => {
    while (next < tasks.length) {
      const i = next++;
      try {
        results[i] = { ok: true, value: await tasks[i]() };
      } catch (error) {
        results[i] = { ok: false, error };
      }
    }
  };
  await Promise.all(Array.from({ length: Math.max(1, Math.min(limit, tasks.length)) }, worker));
  return results;
}

/**
 * 조회 1건: 결과가 완전한지까지 확인한다.
 * @param {{ adminStatsQuery: (sql: string, force?: boolean) => Promise<any> }} client
 * @param {string} sql
 * @param {boolean} force
 */
async function runOne(client, sql, force) {
  const result = await client.adminStatsQuery(sql, force);
  if (!isCompleteQueryResult(result)) throw { code: 'INCOMPLETE', retryable: true };
  return result;
}

/**
 * 통계 한 묶음을 가져와 조립한다.
 * @param {{ adminStatsQuery: (sql: string, force?: boolean) => Promise<any> }} client
 * @param {import('./adminStats.js').AdminStatsInput} input
 * @param {{ force?: boolean, now?: () => Date }} [opts]
 * @returns {Promise<import('./adminStats.js').AdminStatsData>}  핵심 조회 실패 시 AdminStatsFailure로 거부
 */
export async function fetchAdminStats(client, input, opts = {}) {
  const force = opts.force === true;
  const now = opts.now ?? (() => new Date());
  const startedAt = now();
  const { bounds, queries } = buildAdminStatsQueries(input, startedAt);
  const order = /** @type {Array<keyof typeof queries>} */ ([...CORE_SECTIONS, ...OPTIONAL_SECTIONS]);
  const settled = await runLimited(
    order.map((key) => () => runOne(client, queries[key], force)),
    MAX_PARALLEL_QUERIES,
  );

  /** @type {Record<string, any>} */
  const results = {};
  /** @type {Record<string, { code: string, message: string, retryable: boolean }>} */
  const sectionErrors = {};
  let cached = true;
  let oldestRefresh = Number.POSITIVE_INFINITY;
  for (let i = 0; i < order.length; i++) {
    const key = order[i];
    const s = settled[i];
    if (!s.ok) {
      const failure = normalizeFailure(s.error, key);
      if (CORE_SECTIONS.includes(/** @type {any} */ (key))) throw failure;
      results[key] = null;
      sectionErrors[key] = { code: failure.code, message: failure.code, retryable: failure.retryable };
      continue;
    }
    results[key] = s.value.results;
    if (s.value.is_cached !== true) cached = false;
    const refreshed = Date.parse(s.value.last_refresh ?? '');
    if (Number.isFinite(refreshed)) oldestRefresh = Math.min(oldestRefresh, refreshed);
  }

  const finishedAt = now();
  const calculatedMs = Number.isFinite(oldestRefresh) ? Math.min(oldestRefresh, finishedAt.getTime()) : finishedAt.getTime();
  const degraded = Object.keys(sectionErrors).length > 0;
  const meta = {
    queriedAt: finishedAt.toISOString(),
    calculatedAt: new Date(calculatedMs).toISOString(),
    ageMs: Math.max(0, finishedAt.getTime() - calculatedMs),
    cached,
    stale: false,
    revalidating: false,
    ...(degraded ? { degraded: true, sectionErrors } : {}),
  };
  return assembleAdminStats(input, bounds, /** @type {any} */ (results), meta);
}
