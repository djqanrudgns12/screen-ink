import { test } from 'node:test';
import assert from 'node:assert/strict';
import { buildAdminStatsQueries, parseAdminStatsInput } from './adminStats.js';
import { errorMessageKey, fetchAdminStats, normalizeFailure, retryAdminStatsSections, runLimited } from './adminStatsFetch.js';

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
  site: [
    ['sum', '', 8, 8, '1,1,0,0'],
    ['day', '2026-12-08', 8, 8, '1,1'],
    ['page', '/', 8, 8, ''],
  ],
  audience: [
    ['act_sum', '', 9, '9,6,2,1,0,0,4,4,4,6,9,9,6,9,9,3,3,5'],
    ['dn_ret', '', 0, '1:0:0|2:0:0|3:0:0|7:0:0|14:0:0|30:0:0'],
    ['l_meta', '', 5, '4'],
  ],
};

/**
 * @param {{ fail?: Record<string, unknown>, incomplete?: string[], cached?: boolean }} [opts]
 * opts.fail은 시험 중에 바꿔도 다음 호출부터 반영된다.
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

test('8개 조회를 3개씩 보내고 결과를 조립한다', async () => {
  const c = fakeClient();
  const data = await fetchAdminStats(c, input, { now: () => NOW });
  assert.equal(c.state.calls.length, 8);
  assert.ok(c.state.maxRunning <= 3, `동시 실행 ${c.state.maxRunning}`);
  assert.deepEqual(c.state.calls.slice(0, 3).map((x) => x.section), ['summary', 'daily', 'breakdown']);
  assert.equal(data.summary.minutes, 120);
  assert.equal(data.daily.length, 7);
  assert.equal(data.tools.length, 12);
  assert.equal(data.sections.hourly, 'ok');
  assert.equal(data.sections.audience, 'ok');
  assert.equal(data.degraded, undefined);
  assert.equal(data.calculatedAt, '2026-12-08T02:55:00.000Z');
  assert.equal(data.cached, false);
  assert.equal(data.sections.site, 'ok');
  assert.equal(data.site?.pageviews, 8);
  assert.equal(data.audience?.uniqueActive, 6);
  // 조회별 걸린 시간을 남긴다
  assert.deepEqual(Object.keys(data.queryTimings ?? {}).sort(), ['audience', 'breakdown', 'daily', 'hourly', 'site', 'summary', 'uxAndRelease', 'workflowDetails']);
  assert.ok(Object.values(data.queryTimings ?? {}).every((ms) => Number.isFinite(ms) && ms >= 0));
});

test('실패한 보조 항목만 같은 조건으로 다시 불러와 합친다', async () => {
  /** @type {{ fail: Record<string, unknown> }} */
  const opts = { fail: { site: { code: 'TIMEOUT', retryable: true }, hourly: { code: 'TIMEOUT', retryable: true } } };
  const c = fakeClient(opts);
  const first = await fetchAdminStats(c, input, { now: () => NOW });
  assert.equal(first.sections.site, 'error');
  assert.equal(first.site, null);
  assert.equal(first.degraded, true);

  opts.fail = {};
  c.state.calls.length = 0;
  const later = new Date(NOW.getTime() + 3 * 86400_000);
  const next = await retryAdminStatsSections(c, first, ['site', 'hourly', 'summary'], { now: () => later });
  // 핵심 항목은 다시 보내지 않고, 보조 항목은 force로 보낸다
  assert.deepEqual(c.state.calls.map((x) => x.section).sort(), ['hourly', 'site']);
  assert.ok(c.state.calls.every((x) => x.force === true));
  assert.equal(next.sections.site, 'ok');
  assert.equal(next.sections.hourly, 'ok');
  assert.equal(next.site?.pageviews, 8);
  assert.equal(next.degraded, undefined);
  // 기간은 처음 조회와 같다
  assert.equal(next.through, first.through);
  assert.equal(next.summary.minutes, first.summary.minutes);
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
