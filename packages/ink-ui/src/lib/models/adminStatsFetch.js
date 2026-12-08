// 관리자 통계 조회 순서: 조회문 7개를 만들고, Rust 명령(adminStatsQuery)으로 3개씩 보내 결과를 조립한다.
// - 핵심 3개(summary·daily·breakdown) 중 하나라도 실패하면 전체 실패로 본다.
// - 보조 4개(hourly·workflowDetails·uxAndRelease·site)는 실패해도 나머지를 보여 주고, 실패 항목만 표시한다.
//   실패한 보조 항목만 다시 불러올 수 있다(retryAdminStatsSections).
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
 * 조립에 쓴 원래 행·조건(보조 항목만 다시 불러올 때 씀). 화면·내보내기 자료에는 넣지 않는다.
 * @type {WeakMap<object, { input: import('./adminStats.js').AdminStatsInput, startedAt: Date, results: Record<string, any>, meta: Record<string, any> }>}
 */
const RAW = new WeakMap();

/** @returns {number} */
const clock = () => (typeof performance !== 'undefined' && performance.now ? performance.now() : Date.now());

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
  const order = [...CORE_SECTIONS, ...OPTIONAL_SECTIONS];
  const { bounds, settled, timings } = await runSections(client, input, startedAt, order, force);

  /** @type {Record<string, any>} */
  const results = {};
  /** @type {Record<string, { code: string, message: string, retryable: boolean }>} */
  const sectionErrors = {};
  /** @type {Record<string, { cached: boolean, refreshed: number }>} */
  const freshness = {};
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
    freshness[key] = { cached: s.value.is_cached === true, refreshed: Date.parse(s.value.last_refresh ?? '') };
  }
  return finish(input, bounds, startedAt, results, sectionErrors, freshness, timings, now());
}

/**
 * 앞서 받은 통계에서 실패한 보조 항목만 다시 불러와 합친다(같은 기간·조건). 핵심 항목은 다루지 않는다.
 * 원래 자료를 모르면(다른 곳에서 만든 객체) 전체를 다시 불러온다.
 * @param {{ adminStatsQuery: (sql: string, force?: boolean) => Promise<any> }} client
 * @param {import('./adminStats.js').AdminStatsData} data
 * @param {string[]} sections
 * @param {{ now?: () => Date }} [opts]
 * @returns {Promise<import('./adminStats.js').AdminStatsData>}
 */
export async function retryAdminStatsSections(client, data, sections, opts = {}) {
  const raw = RAW.get(data);
  const keys = sections.filter((k) => OPTIONAL_SECTIONS.includes(/** @type {any} */ (k)));
  if (!raw) {
    const { days, version, channel, os, arch, environment } = data;
    return fetchAdminStats(client, { days, version, channel, os, arch, environment }, opts);
  }
  if (keys.length === 0) return data;
  const now = opts.now ?? (() => new Date());
  const { bounds, settled, timings } = await runSections(client, raw.input, raw.startedAt, keys, true);
  const results = { ...raw.results };
  const sectionErrors = { ...raw.meta.sectionErrors };
  const freshness = { ...raw.meta.freshness };
  for (let i = 0; i < keys.length; i++) {
    const key = keys[i];
    const s = settled[i];
    if (!s.ok) {
      const failure = normalizeFailure(s.error, key);
      results[key] = null;
      sectionErrors[key] = { code: failure.code, message: failure.code, retryable: failure.retryable };
      continue;
    }
    results[key] = s.value.results;
    delete sectionErrors[key];
    freshness[key] = { cached: s.value.is_cached === true, refreshed: Date.parse(s.value.last_refresh ?? '') };
  }
  return finish(raw.input, bounds, raw.startedAt, results, sectionErrors, freshness, { ...raw.meta.timings, ...timings }, now());
}

/**
 * 고른 항목만 조회문을 만들어 3개씩 보낸다(걸린 시간도 잰다).
 * @param {{ adminStatsQuery: (sql: string, force?: boolean) => Promise<any> }} client
 * @param {import('./adminStats.js').AdminStatsInput} input
 * @param {Date} startedAt 기간 계산 기준 시각
 * @param {string[]} keys
 * @param {boolean} force
 */
async function runSections(client, input, startedAt, keys, force) {
  const { bounds, queries } = buildAdminStatsQueries(input, startedAt);
  /** @type {Record<string, number>} */
  const timings = {};
  const settled = await runLimited(
    keys.map((key) => async () => {
      const t0 = clock();
      try {
        return await runOne(client, /** @type {Record<string, string>} */ (queries)[key], force);
      } finally {
        timings[key] = Math.round(clock() - t0);
      }
    }),
    MAX_PARALLEL_QUERIES,
  );
  return { bounds, settled, timings };
}

/**
 * 메타(집계 시각·캐시 여부·실패 항목·조회 시간)를 붙여 조립하고, 다시 불러오기용 원래 행을 기억한다.
 * @param {import('./adminStats.js').AdminStatsInput} input
 * @param {import('./adminStats.js').PeriodBounds} bounds
 * @param {Date} startedAt
 * @param {Record<string, any>} results
 * @param {Record<string, { code: string, message: string, retryable: boolean }>} sectionErrors
 * @param {Record<string, { cached: boolean, refreshed: number }>} freshness
 * @param {Record<string, number>} timings
 * @param {Date} finishedAt
 */
function finish(input, bounds, startedAt, results, sectionErrors, freshness, timings, finishedAt) {
  const fresh = Object.values(freshness);
  const cached = fresh.length > 0 && fresh.every((f) => f.cached);
  const oldestRefresh = fresh.reduce((min, f) => (Number.isFinite(f.refreshed) ? Math.min(min, f.refreshed) : min), Number.POSITIVE_INFINITY);
  const calculatedMs = Number.isFinite(oldestRefresh) ? Math.min(oldestRefresh, finishedAt.getTime()) : finishedAt.getTime();
  const degraded = Object.keys(sectionErrors).length > 0;
  const meta = {
    queriedAt: finishedAt.toISOString(),
    calculatedAt: new Date(calculatedMs).toISOString(),
    ageMs: Math.max(0, finishedAt.getTime() - calculatedMs),
    cached,
    stale: false,
    revalidating: false,
    queryTimings: { ...timings },
    ...(degraded ? { degraded: true, sectionErrors } : {}),
  };
  const data = assembleAdminStats(input, bounds, /** @type {any} */ (results), meta);
  RAW.set(data, { input, startedAt, results, meta: { sectionErrors, freshness, timings } });
  return data;
}
