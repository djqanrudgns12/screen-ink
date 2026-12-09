import { test } from 'node:test';
import { readFileSync } from 'node:fs';
import assert from 'node:assert/strict';
import {
  AUDIENCE_LIMIT,
  OPTIONAL_SECTIONS,
  assembleAdminStats,
  buildAdminStatsQueries,
  hogqlIntOrNull,
  parseAdminStatsInput,
  periodBounds,
} from './adminStats.js';

const META = Object.freeze({
  queriedAt: '2027-03-30T05:00:00.000Z',
  calculatedAt: '2027-03-30T05:00:00.000Z',
  ageMs: 0,
  cached: false,
  stale: false,
  revalidating: false,
});

const DAY_MS = 86400_000;
const dayIndex = (/** @type {string} */ ymd) => Math.floor(Date.parse(`${ymd}T00:00:00Z`) / DAY_MS);
const addDays = (/** @type {string} */ ymd, /** @type {number} */ n) =>
  new Date(Date.parse(`${ymd}T00:00:00Z`) + n * DAY_MS).toISOString().slice(0, 10);
const mondayOf = (/** @type {string} */ ymd) => addDays(ymd, -((new Date(`${ymd}T00:00:00Z`).getUTCDay() + 6) % 7));
const popcount = (/** @type {bigint} */ bits, /** @type {number} */ width) => {
  const masked = bits & ((1n << BigInt(width)) - 1n);
  let x = masked;
  let c = 0;
  while (x > 0n) {
    c += Number(x & 1n);
    x >>= 1n;
  }
  return c;
};

/** 고정 시드 PRNG(Mulberry32) */
function createRng(/** @type {number} */ seed) {
  let s = seed >>> 0;
  return () => {
    s = (s + 0x6d2b79f5) >>> 0;
    let t = Math.imul(s ^ (s >>> 15), 1 | s);
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

/**
 * 기기 안 상태 머신(사용/실행 공통)으로 하루 1건의 v2/v1 사건을 만든다.
 * @param {{ deviceCount: number, days: number, startDate: string, seed: number, includeLegacy?: boolean, includeClockSkew?: boolean }} opts
 */
function simulateDevices({ deviceCount, days, startDate, seed, includeLegacy = false, includeClockSkew = false }) {
  const rng = createRng(seed);
  /** @type {Array<{ deviceId: string, event: 'app_active' | 'app_alive', date: string, isV2: boolean, prevGap: number | null, origin: string | null, activeDays7: number | null, activeDays28: number | null, historyDays: number | null, ageMilestone: number | null }>} */
  const events = [];
  const milestones = new Set([1, 2, 3, 7, 14, 30, 60, 90]);

  for (let i = 0; i < deviceCount; i++) {
    const firstOffset = Math.floor(rng() * 80);
    const upgradeOffset = includeLegacy && i % 4 === 0 ? days + 1 : firstOffset;
    const resetOffset = i % 9 === 4 ? Math.min(days - 5, firstOffset + 35) : -1;
    const baseMode = i % 7 === 0 ? 'upgrade' : 'fresh';
    const actProb = 0.25 + rng() * 0.55;
    const aliveProb = Math.min(0.95, actProb + 0.25);

    /** @type {{ start: number | null, last: number | null, bits: bigint, install: number | null, origin: string }} */
    let activeState = { start: null, last: null, bits: 0n, install: null, origin: baseMode };
    /** @type {{ start: number | null, last: number | null, bits: bigint, install: number | null, origin: string }} */
    let aliveState = { start: null, last: null, bits: 0n, install: null, origin: baseMode };
    let logicalId = `dev-${i}-0`;

    for (let d = firstOffset; d < days; d++) {
      const ymd = addDays(startDate, d);
      const t = dayIndex(ymd);

      if (resetOffset === d) {
        activeState = { start: null, last: null, bits: 0n, install: null, origin: 'reset' };
        aliveState = { start: null, last: null, bits: 0n, install: null, origin: 'reset' };
        logicalId = `dev-${i}-1`;
      }

      const isV2 = d >= upgradeOffset;
      const didAlive = rng() < aliveProb;
      const didActive = didAlive && rng() < actProb / aliveProb;

      if (didAlive) {
        if (!isV2) {
          events.push({
            deviceId: `legacy-${i}`,
            event: 'app_alive',
            date: ymd,
            isV2: false,
            prevGap: null,
            origin: null,
            activeDays7: null,
            activeDays28: null,
            historyDays: null,
            ageMilestone: null,
          });
        } else {
          let gap;
          let origin = null;
          if (aliveState.last === null) {
            gap = 0;
            origin = aliveState.origin === 'fresh' && d > upgradeOffset ? 'upgrade' : aliveState.origin;
            aliveState.start = t;
            aliveState.last = t;
            aliveState.bits = 1n;
            if (origin === 'fresh') aliveState.install = t;
          } else {
            const diff = t - aliveState.last;
            if (diff >= 1) {
              gap = diff >= 91 ? 91 : diff;
              aliveState.bits = diff >= 128 ? 1n : ((aliveState.bits << BigInt(diff)) | 1n);
              aliveState.last = t;
            } else {
              gap = -1;
            }
          }
          const hDays = aliveState.start === null ? 1 : Math.min(28, t - aliveState.start + 1);
          events.push({
            deviceId: logicalId,
            event: 'app_alive',
            date: ymd,
            isV2: true,
            prevGap: gap,
            origin,
            activeDays7: null,
            activeDays28: popcount(aliveState.bits, 28),
            historyDays: hDays,
            ageMilestone: null,
          });
        }
      }

      if (didActive) {
        if (!isV2) {
          events.push({
            deviceId: `legacy-${i}`,
            event: 'app_active',
            date: ymd,
            isV2: false,
            prevGap: null,
            origin: null,
            activeDays7: null,
            activeDays28: null,
            historyDays: null,
            ageMilestone: null,
          });
        } else {
          let gap;
          let origin = null;
          if (activeState.last === null) {
            gap = 0;
            origin = activeState.origin === 'fresh' && d > upgradeOffset ? 'upgrade' : activeState.origin;
            activeState.start = t;
            activeState.last = t;
            activeState.bits = 1n;
            if (origin === 'fresh') activeState.install = t;
          } else {
            const diff = t - activeState.last;
            if (diff >= 1) {
              gap = diff >= 91 ? 91 : diff;
              activeState.bits = diff >= 128 ? 1n : ((activeState.bits << BigInt(diff)) | 1n);
              activeState.last = t;
            } else {
              gap = -1;
            }
          }
          const hDays = activeState.start === null ? 1 : Math.min(28, t - activeState.start + 1);
          const age = activeState.install !== null ? t - activeState.install : -1;
          events.push({
            deviceId: logicalId,
            event: 'app_active',
            date: ymd,
            isV2: true,
            prevGap: gap,
            origin,
            activeDays7: popcount(activeState.bits, 7),
            activeDays28: popcount(activeState.bits, 28),
            historyDays: hDays,
            ageMilestone: activeState.install !== null && milestones.has(age) ? age : 0,
          });
        }
      }
    }

    if (includeClockSkew && i === 0) {
      events.push({
        deviceId: logicalId,
        event: 'app_active',
        date: addDays(startDate, days - 3),
        isV2: true,
        prevGap: -1,
        origin: null,
        activeDays7: 1,
        activeDays28: 1,
        historyDays: 10,
        ageMilestone: 0,
      });
    }
  }
  return events;
}

/**
 * HogQL 계산식과 같은 조건으로 모의 사건을 audience 행 배열로 집계한다.
 * @param {ReturnType<typeof simulateDevices>} events
 * @param {1 | 7 | 30 | 90 | 'all'} period
 * @param {string} through
 * @param {string} [allFrom] '전체' 기간의 시작일
 */
function buildMockAudienceRows(events, period, through, allFrom = '2026-12-01') {
  const fromYmd = period === 'all' ? allFrom : addDays(through, -(period - 1));
  const weekStart = mondayOf(through);
  const monthStart = `${through.slice(0, 8)}01`;
  const r28Start = addDays(through, -27);
  const r7Start = addDays(through, -6);

  const countWindowUnique = (/** @type {'app_active' | 'app_alive'} */ evName, /** @type {string} */ S, /** @type {string} */ E) =>
    events.filter(
      (e) =>
        e.event === evName &&
        e.prevGap !== null &&
        e.prevGap >= 0 &&
        e.date >= S &&
        e.date <= E &&
        (e.prevGap === 0 || e.prevGap > dayIndex(e.date) - dayIndex(S)),
    ).length;

  const actInPeriod = events.filter((e) => e.event === 'app_active' && e.date >= fromYmd && e.date <= through);
  const actV2InPeriod = actInPeriod.filter((e) => e.isV2);
  const actPeriodUnique =
    period === 'all'
      ? actV2InPeriod.filter((e) => e.prevGap === 0).length
      : countWindowUnique('app_active', fromYmd, through);
  const originFresh = actV2InPeriod.filter((e) => e.prevGap === 0 && e.origin === 'fresh').length;
  const originUpgrade = actV2InPeriod.filter((e) => e.prevGap === 0 && e.origin === 'upgrade').length;
  const originReset = actV2InPeriod.filter((e) => e.prevGap === 0 && e.origin === 'reset').length;
  const clockSkew = actV2InPeriod.filter((e) => e.prevGap === -1).length;

  const calWeekAct = events.filter((e) => e.event === 'app_active' && e.date >= weekStart && e.date <= through);
  const calMonthAct = events.filter((e) => e.event === 'app_active' && e.date >= monthStart && e.date <= through);
  const r28Act = events.filter((e) => e.event === 'app_active' && e.date >= r28Start && e.date <= through);
  const todayAct = events.filter((e) => e.event === 'app_active' && e.date === through);

  const aliveInPeriod = events.filter((e) => e.event === 'app_alive' && e.date >= fromYmd && e.date <= through);
  const aliveV2 = aliveInPeriod.filter((e) => e.isV2);
  const alivePeriodUnique =
    period === 'all'
      ? aliveV2.filter((e) => e.prevGap === 0).length
      : countWindowUnique('app_alive', fromYmd, through);

  /** @type {unknown[][]} */
  const rows = [
    [
      'act_sum',
      '',
      actInPeriod.length,
      [
        actV2InPeriod.length,
        actPeriodUnique,
        originFresh,
        originUpgrade,
        originReset,
        clockSkew,
        countWindowUnique('app_active', weekStart, through),
        calWeekAct.length,
        calWeekAct.filter((e) => e.isV2).length,
        countWindowUnique('app_active', monthStart, through),
        calMonthAct.length,
        calMonthAct.filter((e) => e.isV2).length,
        countWindowUnique('app_active', r28Start, through),
        r28Act.length,
        r28Act.filter((e) => e.isV2).length,
        todayAct.filter((e) => e.prevGap !== null && e.prevGap >= 0).length,
        todayAct.length,
        countWindowUnique('app_active', r7Start, through),
      ].join(','),
    ],
    [
      'alive_sum',
      '',
      aliveInPeriod.length,
      [
        aliveV2.length,
        alivePeriodUnique,
        aliveV2.filter((e) => e.prevGap === 0 && e.origin === 'fresh').length,
        aliveV2.filter((e) => e.prevGap === 0 && e.origin === 'upgrade').length,
        aliveV2.filter((e) => e.prevGap === 0 && e.origin === 'reset').length,
        countWindowUnique('app_alive', weekStart, through),
        countWindowUnique('app_alive', monthStart, through),
        countWindowUnique('app_alive', r28Start, through),
        events.filter((e) => e.event === 'app_alive' && e.date === through && e.prevGap !== null && e.prevGap >= 0).length,
      ].join(','),
    ],
  ];

  const retMap = new Map();
  for (const e of actV2InPeriod) {
    if (e.prevGap === null || e.prevGap < 0) continue;
    const key =
      e.prevGap === 0
        ? e.origin === 'fresh' || e.origin === 'upgrade' || e.origin === 'reset'
          ? e.origin
          : 'reset'
        : e.prevGap === 1
          ? 'consecutive'
          : e.prevGap <= 7
            ? 'weekly'
            : e.prevGap <= 30
              ? 'monthly'
              : e.prevGap <= 90
                ? 'dormant'
                : 'long_dormant';
    retMap.set(key, (retMap.get(key) ?? 0) + 1);
  }
  for (const [k, v] of retMap) rows.push(['ret_gap', k, v, '']);

  const dnPairs = [1, 2, 3, 7, 14, 30].map((n) => {
    const cohortEnd = addDays(through, -n);
    const retStart = addDays(fromYmd, n);
    if (fromYmd > cohortEnd) return `${n}:0:0`;
    const cohort = events.filter(
      (e) => e.event === 'app_active' && e.prevGap === 0 && e.origin === 'fresh' && e.date >= fromYmd && e.date <= cohortEnd,
    ).length;
    const retained = events.filter(
      (e) => e.event === 'app_active' && e.ageMilestone === n && e.date >= retStart && e.date <= through,
    ).length;
    return `${n}:${cohort}:${retained}`;
  });
  rows.push(['dn_ret', '', 0, dnPairs.join('|')]);

  const l7 = new Map();
  const l28 = new Map();
  let mature = 0;
  let warming = 0;
  for (const e of actV2InPeriod) {
    if (e.historyDays === 28) {
      mature += 1;
      if (e.activeDays7) l7.set(e.activeDays7, (l7.get(e.activeDays7) ?? 0) + 1);
      if (e.activeDays28) l28.set(e.activeDays28, (l28.get(e.activeDays28) ?? 0) + 1);
    } else if (e.historyDays !== null && e.historyDays < 28) {
      warming += 1;
    }
  }
  for (const [k, v] of l7) rows.push(['l7', String(k), v, '']);
  for (const [k, v] of l28) rows.push(['l28', String(k), v, '']);
  rows.push(['l_meta', '', mature, String(warming)]);

  return rows;
}

function baseFixture() {
  return {
    summary: [[5, 16, 8, 2, 80, 22, 14, 2, 160, '2027-03-30T04:55:00Z', 12, 10, 11]],
    daily: [['2027-03-30', 5, 25, 7, 4, 1, 50, 12]],
    breakdown: [['ver', '2.1.0', 80, 16]],
    hourly: [[9, 4, 25, 6]],
    workflowDetails: [],
    uxAndRelease: [],
    site: [['sum', '', 4, 3, '1,1,0,0']],
  };
}

test('모의기 검증: 기기 60대 × 120일 사건에서 창별·달력·전체·설치 기반 고유 수가 실제와 정확히 일치한다', () => {
  const startDate = '2026-12-01';
  const through = '2027-03-30'; // 120일째
  const now = new Date('2027-03-30T05:00:00Z');
  const events = simulateDevices({ deviceCount: 60, days: 120, startDate, seed: 20261210, includeClockSkew: true });

  const actualUnique = (/** @type {'app_active' | 'app_alive'} */ evName, /** @type {string} */ S, /** @type {string} */ E) =>
    new Set(
      events
        .filter((e) => e.event === evName && e.isV2 && e.prevGap !== -1 && e.date >= S && e.date <= E)
        .map((e) => e.deviceId),
    ).size;

  for (const period of /** @type {const} */ ([7, 30, 90, 'all'])) {
    const input = parseAdminStatsInput({ days: period });
    const bounds = periodBounds(period, now);
    const audienceRows = buildMockAudienceRows(events, period, through);
    const data = assembleAdminStats(input, bounds, { ...baseFixture(), audience: audienceRows }, META);

    assert.ok(data.audience);
    assert.equal(data.audience.hasV2Data, true);
    assert.equal(data.audience.coverage.partial, false);
    assert.equal(data.audience.coverage.pct, 100);

    const S = period === 'all' ? '2026-12-01' : addDays(through, -(period - 1));
    assert.equal(data.audience.uniqueActive, actualUnique('app_active', S, through), `period=${period} active`);
    assert.equal(data.audience.alive.uniqueDevices, actualUnique('app_alive', S, through), `period=${period} alive`);
    assert.equal(data.audience.calendarWeek.uniqueActive, actualUnique('app_active', mondayOf(through), through));
    assert.equal(data.audience.calendarMonth.uniqueActive, actualUnique('app_active', '2027-03-01', through));
    assert.equal(data.audience.stickiness.rolling28Unique, actualUnique('app_active', addDays(through, -27), through));
    assert.equal(data.audience.rolling7Unique, actualUnique('app_active', addDays(through, -6), through));
    assert.equal(data.audience.clockSkewExcluded, 1);

    // Dn 유지율 코호트 검증: 기간 일수 ≤ n이면 미성숙 null, 충분하면 코호트 존재
    const d30 = data.audience.retention.find((r) => r.day === 30);
    assert.ok(d30);
    if (period === 7 || period === 30) {
      assert.equal(d30.cohortSize, null);
      assert.equal(d30.rate, null);
    } else {
      assert.ok(d30.cohortSize !== null && d30.cohortSize > 0);
    }
    // L7 · L28 전체 버킷 존재
    assert.equal(data.audience.frequency.l7.length, 7);
    assert.equal(data.audience.frequency.l28.length, 28);
  }
});

test('부분 덮개율: 옛 판(v1) 사건이 섞이면 부분(옛 판 n%)으로 표시하고 옛 판 몫을 추정해 더하지 않는다', () => {
  const startDate = '2026-12-01';
  const through = '2027-03-30';
  const now = new Date('2027-03-30T05:00:00Z');
  const events = simulateDevices({ deviceCount: 50, days: 120, startDate, seed: 42, includeLegacy: true });

  const bounds = periodBounds(30, now);
  const audienceRows = buildMockAudienceRows(events, 30, through);
  const data = assembleAdminStats(parseAdminStatsInput({ days: 30 }), bounds, { ...baseFixture(), audience: audienceRows }, META);

  assert.ok(data.audience);
  assert.equal(data.audience.coverage.partial, true);
  assert.ok((data.audience.coverage.legacyPct ?? 0) > 0);
  // 고유 사용 기기는 v2 기기 수만 세며 옛 판 몫을 더하지 않는다
  const S = addDays(through, -29);
  const v2Only = new Set(events.filter((e) => e.event === 'app_active' && e.isV2 && e.date >= S && e.date <= through).map((e) => e.deviceId)).size;
  assert.equal(data.audience.uniqueActive, v2Only);
});

test('미관측(v1 데이터만 있는 기간)에는 0 대신 null / hasV2Data=false를 돌려준다', () => {
  const bounds = periodBounds(7, new Date('2026-12-08T05:00:00Z'));
  const rows = [
    ['act_sum', '', 40, '0,0,0,0,0,0,0,15,0,0,40,0,0,40,0,0,5,0'],
    ['alive_sum', '', 0, '0,0,0,0,0,0,0,0,0'],
    ['dn_ret', '', 0, '1:0:0|2:0:0|3:0:0|7:0:0|14:0:0|30:0:0'],
    ['l_meta', '', 0, '0'],
  ];
  const data = assembleAdminStats(parseAdminStatsInput({ days: 7 }), bounds, { ...baseFixture(), audience: rows }, META);
  assert.ok(data.audience);
  assert.equal(data.audience.hasV2Data, false);
  assert.equal(data.audience.uniqueActive, null);
  assert.equal(data.audience.alive.hasData, false);
  assert.equal(data.audience.alive.uniqueDevices, null);
  assert.equal(data.audience.stickiness.pct, null);
  assert.equal(data.audience.coverage.partial, true);
  assert.equal(data.audience.coverage.legacyPct, 100);
});

test('audience 섹션이 실패하면 null + sections.audience=error로 둔다(0으로 채우지 않음)', () => {
  const bounds = periodBounds(7, new Date('2027-03-30T05:00:00Z'));
  const data = assembleAdminStats(parseAdminStatsInput({ days: 7 }), bounds, { ...baseFixture(), audience: null }, META);
  assert.equal(data.audience, null);
  assert.equal(data.sections.audience, 'error');
});

test('조회문 계약: audience 쿼리의 LIMIT·KST 경계·gap 조건·all 기간 처리 및 업데이트 관측 쿼리', () => {
  assert.ok(OPTIONAL_SECTIONS.includes('audience'));
  assert.equal(hogqlIntOrNull('prev_active_gap'), 'toInt64OrNull(toString(properties.prev_active_gap))');

  const now = new Date('2027-03-30T05:00:00Z');
  const q30 = buildAdminStatsQueries(parseAdminStatsInput({ days: 30 }), now).queries;
  assert.match(q30.audience, new RegExp(`LIMIT ${AUDIENCE_LIMIT}$`));
  assert.match(q30.audience, /Asia\/Seoul/);
  assert.match(q30.audience, /toInt64OrNull\(toString\(properties\.prev_active_gap\)\)/);
  assert.match(q30.audience, /toInt64OrNull\(toString\(properties\.prev_alive_gap\)\)/);
  assert.match(q30.audience, /dateDiff\('day', toDate\('/);
  assert.match(q30.audience, /= 28/);
  assert.match(q30.audience, /age_milestone/);
  assert.doesNotMatch(q30.audience, /LIMIT 90\b/);
  assert.doesNotMatch(q30.audience, /INTERVAL/);

  const qAll = buildAdminStatsQueries(parseAdminStatsInput({ days: 'all' }), now).queries;
  assert.doesNotMatch(qAll.audience, /INTERVAL/);
  assert.doesNotMatch(qAll.audience, /LIMIT 90\b/);
  assert.match(qAll.audience, /'act_sum' AS kind/);

  assert.match(q30.uxAndRelease, /'upd_def' AS kind/);
  assert.match(q30.uxAndRelease, /'upd_res' AS kind/);
  assert.match(q30.uxAndRelease, /waited_bucket/);
  assert.match(q30.daily, /app_alive/);
});

test('업데이트 관측: install_launched와 옛 install_succeeded 합산·검증/실패 비율·보류·대기·Store 행동', () => {
  const bounds = periodBounds(7, new Date('2027-03-30T05:00:00Z'));
  const uxRows = [
    ['upd', 'popup_shown', 40, 30, 'win-nsis:'],
    ['upd', 'install_succeeded', 4, 4, 'win-nsis:'],
    ['upd', 'install_launched', 16, 15, 'win-nsis:'],
    ['upd', 'install_verified', 15, 14, 'win-nsis:'],
    ['upd', 'install_failed', 2, 2, 'win-nsis:restart'],
    ['upd', 'prefetch_ready', 22, 20, 'win-nsis:'],
    ['upd', 'store_update_available', 18, 16, 'win-store:'],
    ['upd', 'store_install_started', 9, 9, 'win-store:'],
    ['upd', 'store_install_succeeded', 7, 7, 'win-store:'],
    ['upd', 'store_opened', 5, 5, 'win-store:'],
    ['upd_def', 'fullscreen', 12, 10, 'win-nsis'],
    ['upd_def', 'busy', 5, 4, 'mac-app'],
    ['upd_res', 'lt1m', 7, 6, 'win-nsis'],
    ['upd_res', '10_60m', 4, 4, 'win-nsis'],
  ];
  const data = assembleAdminStats(parseAdminStatsInput({ days: 7 }), bounds, { ...baseFixture(), uxAndRelease: uxRows }, META);

  assert.equal(data.updateMetrics.launched, 20);
  assert.equal(data.updateMetrics.launchedLegacy, 4);
  assert.equal(data.updateMetrics.launchedV2, 16);
  assert.equal(data.updateMetrics.verified, 15);
  assert.equal(data.updateMetrics.failed, 2);
  assert.equal(data.updateMetrics.verifiedRate, 75);
  assert.equal(data.updateMetrics.failedRate, 10);
  assert.equal(data.updateMetrics.prefetchReady, 22);
  assert.deepEqual(data.updateMetrics.deferReasons, [
    { reason: 'fullscreen', count: 12, installDays: 10 },
    { reason: 'busy', count: 5, installDays: 4 },
  ]);
  assert.deepEqual(data.updateMetrics.resumeWaits, [
    { bucket: 'lt1m', count: 7, installDays: 6 },
    { bucket: '10_60m', count: 4, installDays: 4 },
  ]);
  assert.equal(data.updateMetrics.storeActions.length, 4);

  // 옛 판 install_succeeded만 있고 v2 verify/launch가 없으면 verifiedRate는 null(미계측)
  const legacyOnly = assembleAdminStats(
    parseAdminStatsInput({ days: 7 }),
    bounds,
    { ...baseFixture(), uxAndRelease: [['upd', 'install_succeeded', 5, 5, 'win-nsis:']] },
    META,
  );
  assert.equal(legacyOnly.updateMetrics.launched, 5);
  assert.equal(legacyOnly.updateMetrics.verifiedRate, null);
});

test('교차 검증: 앱이 실제로 만든 모의 사건(Rust 고정본)을 대시보드 식으로 세면 기기별 실제 고유 수와 같다', () => {
  const fixture = JSON.parse(
    readFileSync(new URL('./__fixtures__/telemetry-v2-sim.json', import.meta.url), 'utf8'),
  );
  /** @type {Record<string, any>} */
  const truth = Object.fromEntries(fixture.expected.map((/** @type {any} */ row) => [row.date, row]));
  const kstDate = (/** @type {string} */ iso) => new Date(Date.parse(iso) + 9 * 3600_000).toISOString().slice(0, 10);
  const events = fixture.events.map((/** @type {any} */ e) => {
    const p = e.properties;
    const active = e.event === 'app_active';
    return {
      deviceId: '',
      event: e.event,
      date: kstDate(e.timestamp),
      isV2: p.schema_version === 2,
      prevGap: active ? p.prev_active_gap : p.prev_alive_gap,
      origin: (active ? p.history_origin : p.alive_origin) ?? null,
      activeDays7: p.active_days_7 ?? null,
      activeDays28: (active ? p.active_days_28 : p.alive_days_28) ?? null,
      historyDays: p.history_days ?? null,
      ageMilestone: p.age_milestone ?? null,
    };
  });
  assert.equal(events.length, 1145);
  assert.ok(events.every((/** @type {any} */ e) => e.isV2 && Number.isInteger(e.prevGap)));

  const first = fixture.start;
  const checkedDates = [6, 27, 45, 59, 89, 104, 119].map((d) => addDays(first, d));
  for (const through of checkedDates) {
    const now = new Date(`${through}T05:00:00Z`);
    const want = truth[through];
    assert.ok(want, `기대값 없음: ${through}`);
    for (const period of /** @type {const} */ ([7, 30, 90, 'all'])) {
      const input = parseAdminStatsInput({ days: period });
      const bounds = periodBounds(period, now);
      const rows = buildMockAudienceRows(events, period, through, first);
      const a = assembleAdminStats(input, bounds, { ...baseFixture(), audience: rows }, META).audience;
      assert.ok(a, `${through} ${period}`);
      const tag = `${through} 기간=${period}`;
      if (period !== 'all') {
        assert.equal(a.uniqueActive, want.app_active[String(period)], `${tag} 사용`);
        assert.equal(a.alive.uniqueDevices, want.app_alive[String(period)], `${tag} 실행`);
      } else if (dayIndex(through) - dayIndex(first) < 90) {
        // 고정본 첫날부터 90일 안이면 90일 창이 곧 전체 기간이다.
        assert.equal(a.uniqueActive, want.app_active['90'], `${tag} 사용`);
        assert.equal(a.alive.uniqueDevices, want.app_alive['90'], `${tag} 실행`);
      }
      assert.equal(a.rolling7Unique, want.app_active['7'], `${tag} 7일`);
      assert.equal(a.stickiness.rolling28Unique, want.app_active['28'], `${tag} 28일`);
      assert.equal(a.calendarWeek.uniqueActive, want.app_active.week, `${tag} 달력 주`);
      assert.equal(a.calendarMonth.uniqueActive, want.app_active.month, `${tag} 달력 월`);
      assert.equal(a.alive.calendarWeekUnique, want.app_alive.week, `${tag} 실행 달력 주`);
      assert.equal(a.alive.calendarMonthUnique, want.app_alive.month, `${tag} 실행 달력 월`);
      assert.equal(a.alive.rolling28Unique, want.app_alive['28'], `${tag} 실행 28일`);
      assert.equal(a.coverage.pct, 100, `${tag} 덮개율`);
    }
  }
});
