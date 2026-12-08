import { test } from 'node:test';
import assert from 'node:assert/strict';
import { buildAdminStatsQueries, parseAdminStatsInput } from './adminStats.js';
import { errorMessageKey, fetchAdminStats, normalizeFailure, runLimited } from './adminStatsFetch.js';

const NOW = new Date('2026-12-08T03:00:00Z'); // 한국 시간 12:00
const input = parseAdminStatsInput({ days: 7 });
const { queries } = buildAdminStatsQueries(input, NOW);
/** @type {Map<string, string>} */
const sectionOf = new Map(Object.entries(queries).map(([k, sql]) => [sql, k]));

/** @type {Record<string, unknown[][]>} */
const ROWS = {
  summary: [[3, 10, 8, 4, 120, 15, 2, 1, 500, '2026-12-08T02:00:00Z', 20, 5, 9]],
  daily: [
    ['2026-12-07', 4, 50, 6, 8, 0, 200],
    ['2026-12-08', 3, 70, 9, 12, 1, 300],
  ],
  breakdown: [
    ['ver', '1.9.9', 100, 6],
    ['ver', '1.9.8', 20, 2],
    ['tool', 'draw', 60, 4],
    ['err', 'store:write', 1, 1],
  ],
  hourly: [[9, 3, 40, 5]],
  workflowDetails: [],
  uxAndRelease: [['ev_cov', 'active_minute', 120, 10, '2026-12-08 02:00:00']],
};

/**
 * @param {{ fail?: Record<string, unknown>, incomplete?: string[], cached?: boolean }} [opts]
 */
function fakeClient(opts = {}) {
  let running = 0;
  const state = { maxRunning: 0, calls: /** @type {Array<{ section: string, force: boolean }>} */ ([]) };
  return {
    state,
    async adminStatsQuery(/** @type {string} */ sql, /** @type {boolean} */ force) {
      const section = sectionOf.get(sql) ?? 'unknown';
      state.calls.push({ section, force });
      running++;
      state.maxRunning = Math.max(state.maxRunning, running);
      await new Promise((r) => setTimeout(r, 2));
      running--;
      if (opts.fail?.[section]) throw opts.fail[section];
      if (opts.incomplete?.includes(section)) return { results: null };
      return { results: ROWS[section], is_cached: opts.cached ?? false, last_refresh: '2026-12-08T02:55:00Z' };
    },
  };
}

test('6개 조회를 3개씩 보내고 결과를 조립한다', async () => {
  const c = fakeClient();
  const data = await fetchAdminStats(c, input, { now: () => NOW });
  assert.equal(c.state.calls.length, 6);
  assert.ok(c.state.maxRunning <= 3, `동시 실행 ${c.state.maxRunning}`);
  assert.deepEqual(c.state.calls.slice(0, 3).map((x) => x.section), ['summary', 'daily', 'breakdown']);
  assert.equal(data.summary.minutes, 120);
  assert.equal(data.daily.length, 7);
  assert.equal(data.tools.length, 12);
  assert.equal(data.sections.hourly, 'ok');
  assert.equal(data.degraded, undefined);
  assert.equal(data.calculatedAt, '2026-12-08T02:55:00.000Z');
  assert.equal(data.cached, false);
});

test('force가 모든 조회에 전달되고, 모두 캐시면 cached=true', async () => {
  const c = fakeClient({ cached: true });
  const data = await fetchAdminStats(c, input, { force: true, now: () => NOW });
  assert.ok(c.state.calls.every((x) => x.force === true));
  assert.equal(data.cached, true);
});

test('보조 조회가 실패하면 그 항목만 error로 두고 나머지는 보여 준다', async () => {
  const c = fakeClient({ fail: { hourly: { code: 'TIMEOUT', retryable: true } } });
  const data = await fetchAdminStats(c, input, { now: () => NOW });
  assert.equal(data.sections.hourly, 'error');
  assert.equal(data.sections.uxAndRelease, 'ok');
  assert.equal(data.degraded, true);
  assert.equal(data.sectionErrors?.hourly?.code, 'TIMEOUT');
  assert.equal(data.summary.minutes, 120);
});

test('핵심 조회가 실패하면 정리된 오류로 거부한다(설정 오류는 fatal)', async () => {
  const c = fakeClient({ fail: { daily: { code: 'POSTHOG_ACCESS', retryable: false, status: 403 } } });
  await assert.rejects(fetchAdminStats(c, input, { now: () => NOW }), (e) => {
    assert.deepEqual(e, { code: 'POSTHOG_ACCESS', retryable: false, fatal: true, status: 403, section: 'daily' });
    return true;
  });
});

test('결과가 불완전하면 INCOMPLETE로 본다', async () => {
  const c = fakeClient({ incomplete: ['summary'] });
  await assert.rejects(fetchAdminStats(c, input, { now: () => NOW }), (e) => e.code === 'INCOMPLETE' && e.fatal === false);
});

test('normalizeFailure·errorMessageKey', () => {
  assert.equal(normalizeFailure('boom').code, 'UNKNOWN');
  assert.equal(normalizeFailure(new Error('x')).code, 'UNKNOWN');
  assert.equal(normalizeFailure({ code: 'WHATEVER' }).code, 'UNKNOWN');
  const rl = normalizeFailure({ code: 'RATE_LIMIT', retryable: true, retryAfterMs: 30000, hint: 'h'.repeat(500) });
  assert.equal(rl.retryAfterMs, 30000);
  assert.equal(rl.hint?.length, 240);
  assert.equal(rl.fatal, false);
  assert.equal(errorMessageKey('POSTHOG_PROJECT_NOT_FOUND'), 'adminStats.error.posthogProjectNotFound');
  assert.equal(errorMessageKey('NOT_CONFIGURED'), 'adminStats.error.notConfigured');
  assert.equal(errorMessageKey('???'), 'adminStats.error.unknown');
});

test('runLimited는 순서를 지키고 실패를 결과로 담는다', async () => {
  const out = await runLimited(
    [async () => 1, async () => { throw new Error('x'); }, async () => 3],
    2,
  );
  assert.deepEqual(out.map((r) => r.ok), [true, false, true]);
  assert.equal(/** @type {any} */ (out[2]).value, 3);
});
