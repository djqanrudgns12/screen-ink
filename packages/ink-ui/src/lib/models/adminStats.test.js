import { test } from 'node:test';
import assert from 'node:assert/strict';
import {
  ALL_TIME_START_KST,
  BREAKDOWN_LIMIT,
  CORE_SECTIONS,
  DAILY_MAX_DAYS,
  DETAIL_LIMIT,
  EVENT_NAMES,
  EVENT_SPECS,
  FRESH_MS,
  OPTIONAL_SECTIONS,
  PERIODS,
  SITE_EVENTS,
  SITE_LIMIT,
  TOOL_IDS,
  UX_RELEASE_LIMIT,
  assembleAdminStats,
  buildAdminStatsQueries,
  fillDays,
  fillHours,
  hogqlBool,
  hogqlNum,
  hogqlSortedArrayCsv,
  hogqlStr,
  isCompleteQueryResult,
  isValidVersion,
  missingDayCount,
  numeric,
  parseAdminStatsInput,
  periodBounds,
  periodDayCount,
  splitBreakdown,
  splitSite,
  splitToolDetails,
  timeBuckets,
} from './adminStats.js';

const META = Object.freeze({
  queriedAt: '2026-12-01T05:00:00.000Z',
  calculatedAt: '2026-12-01T05:00:00.000Z',
  ageMs: 0,
  cached: false,
  stale: false,
  revalidating: false,
});

/** @param {(number | null)[]} xs */
const sum = (xs) => xs.reduce((a, b) => /** @type {number} */ (a) + (b ?? 0), 0);

test('상수: 섹션·기간·신선도', () => {
  assert.deepEqual([...OPTIONAL_SECTIONS], ['hourly', 'workflowDetails', 'uxAndRelease', 'site', 'audience']);
  assert.deepEqual([...SITE_EVENTS], ['site_pageview', 'site_download_click']);
  assert.equal(SITE_LIMIT, 400);
  assert.deepEqual([...CORE_SECTIONS], ['summary', 'daily', 'breakdown']);
  assert.equal(FRESH_MS, 5 * 60 * 1000);
  assert.equal(BREAKDOWN_LIMIT, 500);
  assert.equal(DETAIL_LIMIT, 600);
  assert.equal(UX_RELEASE_LIMIT, 800);
});

test('KST 자정 경계와 연도 경계가 일치한다', () => {
  assert.equal(periodBounds(1, new Date('2026-09-27T14:59:59Z')).through, '2026-09-27');
  assert.equal(periodBounds(1, new Date('2026-09-27T15:00:00Z')).through, '2026-09-28');
  assert.equal(periodBounds(1, new Date('2026-09-27T15:00:00Z')).from, '2026-09-27T15:00:00.000Z');
  assert.equal(periodBounds(7, new Date('2026-01-01T01:00:00Z')).from, '2025-12-25T15:00:00.000Z');
  const b = periodBounds(7, new Date('2026-12-01T05:00:00Z'));
  assert.deepEqual(b, {
    from: '2026-11-24T15:00:00.000Z',
    through: '2026-12-01',
    previousFrom: '2026-11-17T15:00:00.000Z',
    until: '2026-12-01T15:00:00.000Z',
  });
});

test('버전 형식 검사', () => {
  assert.equal(isValidVersion('1.9.9'), true);
  assert.equal(isValidVersion('2.0.0-beta.1'), true);
  assert.equal(isValidVersion('1.9'), false);
  assert.equal(isValidVersion("1.7.0' OR 1=1 --"), false);
  assert.equal(isValidVersion('1.2.3-' + 'x'.repeat(21)), false);
});

test('SQL 삽입·미허용 채널/OS/Arch/환경·알 수 없는 필드를 거부한다', () => {
  for (const bad of [
    null,
    'days=7',
    [],
    { days: 365 },
    { days: '7' },
    { version: "1.7.0' OR 1=1 --" },
    { version: 199 },
    { channel: 'unknown' },
    { channel: 'win-exe' },
    { os: 'linux' },
    { arch: 'mips' },
    { arch: 'x64' },
    { environment: 'staging' },
    { mode: 'fresh' },
    { retrySections: ['hourly'] },
    { extra: true },
  ]) {
    assert.throws(() => parseAdminStatsInput(bad), undefined, JSON.stringify(bad));
  }
  assert.deepEqual(
    parseAdminStatsInput({
      days: 30,
      version: '1.8.4',
      channel: 'win-store',
      os: 'windows',
      arch: 'x86_64',
      environment: 'test',
    }),
    { days: 30, version: '1.8.4', channel: 'win-store', os: 'windows', arch: 'x86_64', environment: 'test' },
  );
  assert.deepEqual(parseAdminStatsInput({}), {
    days: 7,
    version: 'all',
    channel: 'all',
    os: 'all',
    arch: 'all',
    environment: 'production',
  });
});

test('HogQL 빌더: 명시적 변환·기본값·따옴표 이스케이프·속성 이름 검사', () => {
  assert.equal(hogqlStr('channel', 'unknown'), "coalesce(nullIf(toString(properties.channel), ''), 'unknown')");
  assert.equal(hogqlStr('x', "it's\\"), "coalesce(nullIf(toString(properties.x), ''), 'it\\'s\\\\')");
  assert.equal(hogqlBool('kept'), "coalesce(lower(toString(properties.kept)), '') = 'true'");
  assert.equal(hogqlNum('pages_count', 1), 'coalesce(toFloat64OrNull(toString(properties.pages_count)), 1)');
  assert.equal(hogqlNum('n', Number.NaN), 'coalesce(toFloat64OrNull(toString(properties.n)), 0)');
  assert.match(hogqlSortedArrayCsv('tools'), /arraySort\(JSONExtract\(.*'Array\(String\)'\)\), ','\), ''\), 'none'\)$/);
  for (const bad of ['a.b', "x') OR 1=1 --", '1abc', '', 'a b']) {
    assert.throws(() => hogqlStr(bad), /Invalid HogQL property name/);
    assert.throws(() => hogqlBool(bad), /Invalid HogQL property name/);
  }
});

test('36종 이벤트와 12대 도구 목록이 누락 없이 정의되어 있고 표시 글자는 없다', () => {
  assert.equal(EVENT_SPECS.length, 36);
  assert.equal(EVENT_NAMES.length, 36);
  assert.equal(new Set(EVENT_NAMES).size, 36);
  assert.deepEqual([...EVENT_NAMES], EVENT_SPECS.map((e) => e.name));
  assert.equal(TOOL_IDS.length, 12);
  assert.equal(TOOL_IDS[0], 'capture_region');
  assert.equal(TOOL_IDS[11], 'system_ui');
  for (const spec of EVENT_SPECS) {
    assert.deepEqual(Object.keys(spec).sort(), ['activity', 'category', 'name', 'toolId']);
    assert.ok(spec.toolId === null || TOOL_IDS.includes(spec.toolId), spec.name);
  }
  // 12대 도구 모두가 적어도 한 이벤트의 toolId
  const used = new Set(EVENT_SPECS.map((e) => e.toolId).filter(Boolean));
  for (const id of TOOL_IDS) assert.ok(used.has(id), id);
});

test('buildAdminStatsQueries는 8개 타입 안전 HogQL 쿼리를 만들고 raw boolean 비교를 쓰지 않는다', () => {
  const input = parseAdminStatsInput({
    days: 30,
    version: '1.8.4',
    channel: 'win-nsis',
    os: 'windows',
    arch: 'x86_64',
    environment: 'production',
  });
  const { bounds, queries } = buildAdminStatsQueries(input, new Date('2026-12-01T05:00:00Z'));
  assert.deepEqual(bounds, periodBounds(30, new Date('2026-12-01T05:00:00Z')));
  assert.deepEqual(Object.keys(queries), ['summary', 'daily', 'breakdown', 'hourly', 'workflowDetails', 'uxAndRelease', 'site', 'audience']);
  const { site, ...appQueries } = queries;

  for (const sql of Object.values(appQueries)) {
    // 안내 사이트 방문은 앱 지표에서 뺀다
    assert.match(sql, /event NOT IN \('site_pageview', 'site_download_click'\)/);
    assert.match(sql, /toString\(properties\.environment\).*production/);
    assert.match(sql, /toDateTime\(now\(\)\)/);
    assert.match(sql, /Asia\/Seoul/);
    // NO_COMMON_TYPE을 부르는 raw boolean 비교 금지
    assert.doesNotMatch(sql, /properties\.[a-zA-Z0-9_]+\s*=\s*(true|false)/);
    // win-nsis를 고르면 예전 태그 win-exe도 포함
    assert.match(sql, /IN \('win-nsis', 'win-exe'\)/);
    // production에서는 win_exe 스모크 제외
    assert.match(sql, /!= 'win_exe'/);
    assert.match(sql, /toDateTime\('2026-12-01 15:00:00', 'UTC'\)/);
  }
  assert.match(queries.summary, /properties\.app_version\), ''\), ''\) = '1\.8\.4'/);
  assert.match(queries.summary, /IN \('x86_64', 'x64'\)/);
  assert.match(queries.summary, /properties\.os\), ''\), 'unknown'\) = 'windows'/);
  assert.match(queries.summary, /INTERVAL 30 DAY/);
  assert.match(queries.summary, /= '2026-12-01'\)/);
  // 일별 행 상한은 기간 길이(30일)와 같다 — 고정 90은 90일을 넘는 기간에서 잘린다
  assert.match(queries.daily, /LIMIT 30$/);
  assert.match(queries.hourly, /LIMIT 24$/);
  assert.match(queries.breakdown, new RegExp(`LIMIT ${BREAKDOWN_LIMIT}$`));
  assert.match(queries.workflowDetails, new RegExp(`LIMIT ${DETAIL_LIMIT}$`));
  assert.match(queries.uxAndRelease, new RegExp(`LIMIT ${UX_RELEASE_LIMIT}$`));
  assert.match(queries.workflowDetails, /arraySort\(JSONExtract/);
  assert.match(queries.workflowDetails, /capture_toast_action/);
  assert.match(queries.workflowDetails, /topmost_action/);
  assert.match(queries.workflowDetails, /'win-exe', 'win-nsis'/);
  assert.match(queries.breakdown, /'win-exe', 'win-nsis'/);
  assert.match(queries.breakdown, /'x64', 'x86_64'/);
  assert.match(queries.uxAndRelease, /'win-exe', 'win-nsis'/);
  assert.match(queries.uxAndRelease, /countIf\(event = 'board_session_finished'\) > 0/);
  assert.match(queries.uxAndRelease, /onboarding_step/);
  assert.match(queries.uxAndRelease, /settings_action/);

  // 사이트: 앱 필터(버전·채널·OS·Arch)는 적용하지 않고 환경·기간만 맞춘다
  assert.match(site, /event IN \('site_pageview', 'site_download_click'\)/);
  assert.match(site, /'unknown'\) = 'production'/);
  assert.doesNotMatch(site, /app_version/);
  assert.doesNotMatch(site, /'win-nsis', 'win-exe'/);
  assert.doesNotMatch(site, /!= 'win_exe'/);
  assert.match(site, /INTERVAL 30 DAY/);
  assert.match(site, new RegExp(`LIMIT ${SITE_LIMIT}$`));
  for (const kind of ['sum', 'day', 'page', 'ref', 'utm', 'dev', 'dl', 'dlp']) assert.match(site, new RegExp(`'${kind}' AS kind`));
});

test('splitSite: 종합·일별·항목 행을 조립하고, 실패·종합 누락은 null', () => {
  const from = '2026-11-30T15:00:00.000Z';
  const rows = [
    ['sum', '', 8, 8, '1,1,3,2'],
    ['day', '2026-12-02', 8, 8, '1,1'],
    ['page', '/', 5, 5, ''],
    ['page', '/en/', 1, 1, ''],
    ['ref', 'direct', 8, 8, ''],
    ['utm', 'band', 2, 2, 'social|winter'],
    ['dev', 'desktop', 7, 7, ''],
    ['dl', 'win-store', 1, 1, ''],
    ['dlp', 'nav', 1, 1, ''],
  ];
  const site = splitSite(from, 3, rows);
  assert.ok(site);
  assert.equal(site.pageviews, 8);
  assert.equal(site.visits, 8);
  assert.equal(site.downloadClicks, 1);
  assert.equal(site.downloadVisits, 1);
  assert.equal(site.prevPageviews, 3);
  assert.equal(site.prevVisits, 2);
  assert.deepEqual(site.daily.map((d) => d.date), ['2026-12-01', '2026-12-02', '2026-12-03']);
  assert.equal(site.daily[0].pageviews, null);
  assert.equal(site.daily[1].pageviews, 8);
  assert.equal(site.daily[1].downloadClicks, 1);
  assert.equal(site.observedDays, 1);
  assert.equal(site.firstObservedDay, '2026-12-02');
  assert.deepEqual(site.pages.map((p) => p.key), ['/', '/en/']);
  assert.deepEqual(site.campaigns, [{ source: 'band', medium: 'social', campaign: 'winter', count: 2, visits: 2 }]);
  assert.equal(site.truncated, false);
  assert.equal(splitSite(from, 3, null), null);
  assert.equal(splitSite(from, 3, [['page', '/', 1, 1, '']]), null);
  assert.throws(() => splitSite(from, 3, [['sum', '', 1]]));
});

test('필터 없음·test 환경·단일 채널 쿼리', () => {
  const all = buildAdminStatsQueries(parseAdminStatsInput({ environment: 'test' }), new Date('2026-12-01T05:00:00Z'));
  for (const sql of Object.values(all.queries)) {
    assert.match(sql, /'unknown'\) = 'test'/);
    assert.doesNotMatch(sql, /!= 'win_exe'/);
    assert.doesNotMatch(sql, /IN \('win-nsis', 'win-exe'\)/);
    assert.doesNotMatch(sql, /IN \('x86_64', 'x64'\)/);
    assert.doesNotMatch(sql, /properties\.app_version\), ''\), ''\) =/);
  }
  assert.match(all.queries.summary, /INTERVAL 7 DAY/);

  const mac = buildAdminStatsQueries(
    parseAdminStatsInput({ channel: 'mac-app', arch: 'aarch64', os: 'macos' }),
    new Date('2026-12-01T05:00:00Z'),
  );
  assert.match(mac.queries.summary, /properties\.channel\), ''\), 'unknown'\) = 'mac-app'/);
  assert.match(mac.queries.summary, /properties\.arch\), ''\), 'unknown'\) = 'aarch64'/);
  // breakdown의 ch 분해는 플랫폼 필터를 빼고 버전 필터만 쓴다
  const chPart = mac.queries.breakdown.split("SELECT 'ch' AS kind")[1].split('UNION ALL')[0];
  assert.doesNotMatch(chPart, /= 'mac-app'/);
});

test('미관측 날짜는 null, 관측된 0은 숫자로 유지한다', () => {
  const rows = fillDays('2026-09-26T15:00:00Z', 7, [['2026-09-28', 0, 0, 0, 1, 0, 2]]);
  assert.equal(rows.length, 7);
  assert.equal(rows[0].date, '2026-09-27');
  assert.equal(rows[0].dau, null);
  assert.equal(rows[0].appStarted, 0);
  assert.equal(rows[1].dau, 0);
  assert.equal(rows[1].appStarted, 1);
  assert.equal(rows[6].date, '2026-10-03');
});

test('시간대는 0~23시로 채우고 범위 밖 시는 버린다', () => {
  const hours = fillHours([[9, 4, 25, 6], ['23', 1, 2, 1], [24, 9, 9, 9], [-1, 9, 9, 9]]);
  assert.equal(hours.length, 24);
  assert.equal(hours[9].minutes, 25);
  assert.equal(hours[23].installDays, 1);
  assert.equal(sum(hours.map((h) => h.minutes)), 27);
  assert.deepEqual(fillHours(null)[0], { hour: 0, installDays: 0, minutes: 0, sessions: 0 });
});

test('numeric은 음수·NaN·null을 응답 형식 오류로 막는다', () => {
  assert.equal(numeric('12'), 12);
  assert.equal(numeric(0), 0);
  for (const bad of [null, undefined, -1, 'abc', Infinity]) {
    assert.throws(() => numeric(bad));
  }
});

function fixtureResults() {
  return {
    summary: [[5, 16, 8, 2, 80, 22, 14, 2, 160, '2026-12-01T04:55:00Z', 12, 10, 11]],
    daily: [
      ['2026-11-28', 4, 20, 6, 3, 0, 40],
      ['2026-11-30', 7, 35, 9, 5, 1, 70],
      ['2026-12-01', 5, 25, 7, 4, 1, 50],
    ],
    breakdown: [
      ['ver', '1.8.4', 60, 12],
      ['ver', '1.8.1', 20, 4],
      ['ch', 'win-store:windows:x86_64', 45, 9],
      ['ch', 'win-nsis:windows:x86_64', 20, 4],
      ['ch', 'win-exe:windows:x64', 5, 1],
      ['ch', 'mac-app:macos:aarch64', 10, 2],
      ['tool', 'capture_region', 32, 11],
      ['tool', 'draw', 28, 8],
      ['err', 'updater:sha256_mismatch', 2, 2],
    ],
    hourly: [[9, 4, 25, 6]],
    workflowDetails: [
      ['capture', 'region:copy:png', 19, 9],
      ['draw', 'draw:strokes=6-20:suggest_ok', 12, 7],
      ['update', 'popup_shown:win-nsis', 5, 4],
    ],
    site: [['sum', '', 4, 3, '1,1,0,0'], ['day', '2026-11-30', 4, 3, '1,1'], ['page', '/', 4, 3, '']],
    audience: [
      ['act_sum', '', 16, '16,12,4,2,1,0,8,8,8,12,16,16,12,16,16,5,5,8'],
      ['alive_sum', '', 20, '20,14,4,2,1,9,13,14,7'],
      ['dn_ret', '', 0, '1:0:0|2:0:0|3:0:0|7:0:0|14:0:0|30:0:0'],
      ['l_meta', '', 10, '6'],
    ],
    uxAndRelease: [
      ['ev_cov', 'active_minute', 80, 16, '2026-12-01T04:55:00Z'],
      ['ev_cov', 'capture_completed', 19, 9, '2026-12-01T04:50:00Z'],
      ['onb', 'completed', 2, 2, ''],
      ['onb', 'welcome', 3, 3, ''],
      ['set', 'board.defaultTemplate', 4, 2, 'updated'],
      ['upd', 'popup_shown', 3, 2, 'win-nsis:'],
      ['upd', 'popup_shown', 2, 2, 'win-exe:'],
      ['upg', '1.8.4', 5, 4, '1.8.1'],
      ['upg', '1.8.4', 2, 2, ''],
      ['cap_f', 'capture_started', 25, 9, ':plain'],
      ['cap_f', 'capture_completed', 19, 9, ':plain'],
      ['cap_f', 'capture_cancelled', 4, 2, '1-3s:annot'],
      ['attr', 'summary_flags', 3, 1, '1,2,3,4,5,6,7,8,9,10,11,2.5'],
    ],
  };
}

test('assembleAdminStats: 불변식·12대 도구·예전 태그 정규화·36종 커버리지', () => {
  const input = parseAdminStatsInput({ days: 7, environment: 'production' });
  const bounds = periodBounds(7, new Date('2026-12-01T05:00:00Z'));
  const data = assembleAdminStats(input, bounds, fixtureResults(), META);

  // 행들이 서로 맞으면 합계가 요약과 같다
  assert.equal(sum(data.daily.map((d) => d.minutes)), data.summary.minutes);
  assert.equal(sum(data.daily.map((d) => d.dau)), data.summary.activeInstallDays);
  assert.equal(Math.max(0, ...data.daily.map((d) => d.dau ?? 0)), data.summary.peakDau);
  assert.equal(sum(data.versions.map((v) => v.minutes)), data.summary.minutes);
  assert.equal(sum(data.channels.map((c) => c.minutes)), data.summary.minutes);

  assert.equal(data.summary.avgDau, 5.3); // 16 / 3일
  assert.equal(data.summary.prevAvgDau, 4); // 8 / 2일
  assert.equal(data.summary.lastEvent, '2026-12-01T04:55:00Z');
  assert.equal(data.daily.length, 7);
  assert.equal(data.daily[0].dau, null);

  assert.equal(data.tools.length, 12);
  assert.deepEqual(new Set(data.tools.map((t) => t.key)), new Set(TOOL_IDS));
  assert.equal(data.tools[0].key, 'capture_region');
  assert.equal(data.observedToolsCount, 2);
  assert.ok(data.tools.every((t) => !('label' in t) && !('name' in t)));

  // win-exe·x64 예전 태그가 win-nsis·x86_64로 합쳐진다
  const winNsis = data.channels.filter((c) => c.channel === 'win-nsis');
  assert.equal(winNsis.length, 1);
  assert.equal(winNsis[0].minutes, 25);
  assert.equal(winNsis[0].key, 'win-nsis:windows:x86_64');
  assert.equal(data.updateActions.length, 1);
  assert.equal(data.updateActions[0].updateChannel, 'win-nsis');
  assert.equal(data.updateActions[0].count, 5);
  assert.equal(data.audience?.uniqueActive, 12);

  assert.deepEqual(data.captureFunnel, {
    started: 25,
    completed: 19,
    cancelled: 4,
    restored: 0,
    cancelBuckets: [{ bucket: '1-3s', hadAnnot: true, count: 4 }],
  });
  assert.deepEqual(data.onboardingSteps.map((s) => s.step), ['welcome', 'completed']);
  assert.deepEqual(data.versionUpgrades.map((u) => u.prevVersion), ['1.8.1', '']);
  assert.equal(data.featureAdoptions?.captureAnnotated, 3);
  assert.equal(data.featureAdoptions?.boardAvgPages, 2.5);
  assert.equal(data.toolDetails[0].metric, 'region:copy:png');

  assert.equal(data.eventCoverage.length, 36);
  assert.equal(data.eventCoverage.filter((e) => e.observed).length, 2);
  for (const row of data.eventCoverage) {
    assert.ok(!('label' in row) && !('description' in row));
  }
  const am = data.eventCoverage.find((e) => e.event === 'active_minute');
  assert.equal(am?.lastSeenAt, '2026-12-01T04:55:00Z');

  assert.equal(data.hourly.length, 24);
  assert.equal(data.hourly[9].minutes, 25);
  assert.deepEqual(data.sections, { hourly: 'ok', workflowDetails: 'ok', uxAndRelease: 'ok', site: 'ok', audience: 'ok' });
  assert.equal(data.site?.pageviews, 4);
  assert.equal(data.truncated, undefined);
  assert.equal('truncated' in data, false);

  // 조건·기간·메타가 그대로 실린다
  assert.equal(data.days, 7);
  assert.equal(data.environment, 'production');
  assert.equal(data.from, bounds.from);
  assert.equal(data.through, '2026-12-01');
  assert.equal(data.queriedAt, META.queriedAt);
  assert.equal(data.cached, false);
});

test('선택 섹션이 null이면 그 섹션만 error, 관련 목록은 비운다', () => {
  const input = parseAdminStatsInput({});
  const bounds = periodBounds(7, new Date('2026-12-01T05:00:00Z'));
  const data = assembleAdminStats(
    input,
    bounds,
    { ...fixtureResults(), hourly: null, workflowDetails: null, uxAndRelease: null, site: null, audience: null },
    META,
  );
  assert.deepEqual(data.sections, { hourly: 'error', workflowDetails: 'error', uxAndRelease: 'error', site: 'error', audience: 'error' });
  assert.equal(data.site, null);
  assert.equal(data.audience, null);
  assert.equal(data.hourly.length, 24);
  assert.equal(sum(data.hourly.map((h) => h.minutes)), 0);
  assert.deepEqual(data.toolDetails, []);
  assert.deepEqual(data.onboardingSteps, []);
  assert.deepEqual(data.uiSurfaces, []);
  assert.deepEqual(data.settingsActions, []);
  assert.deepEqual(data.shortcutActions, []);
  assert.deepEqual(data.updateActions, []);
  assert.deepEqual(data.versionUpgrades, []);
  assert.equal(data.featureAdoptions, null);
  assert.equal(data.captureFunnel.started, 0);
  assert.equal(data.eventCoverage.length, 36);
  assert.equal(data.eventCoverage.filter((e) => e.observed).length, 0);
  // 핵심 섹션은 그대로
  assert.equal(data.summary.minutes, 80);
  assert.equal(data.tools.length, 12);
});

test('섹션 오류 메타: 예전 결과를 보여 주면 stale, 아니면 데이터가 있어도 error', () => {
  const bounds = periodBounds(7, new Date('2026-12-01T05:00:00Z'));
  const data = assembleAdminStats(parseAdminStatsInput({}), bounds, fixtureResults(), {
    ...META,
    degraded: true,
    sectionErrors: {
      hourly: { code: 'TIMEOUT', message: 'x', retryable: true, staleServed: true },
      workflowDetails: { code: 'POSTHOG_QUERY_INVALID', message: 'x', retryable: false },
    },
  });
  assert.deepEqual(data.sections, { hourly: 'stale', workflowDetails: 'error', uxAndRelease: 'ok', site: 'ok', audience: 'ok' });
  assert.equal(data.degraded, true);
  assert.equal(data.sectionErrors?.workflowDetails?.code, 'POSTHOG_QUERY_INVALID');
});

test('행 상한에 닿으면 truncated로 표시한다', () => {
  const bd = splitBreakdown(Array.from({ length: BREAKDOWN_LIMIT }, (_, i) => ['tool', `t_${i}`, 1, 1]));
  assert.equal(bd.truncated, true);
  assert.equal(bd.tools.length, 50);
  assert.equal(bd.observedToolsCount, 0);
  const wf = splitToolDetails(Array.from({ length: DETAIL_LIMIT }, (_, i) => ['draw', `m_${i}`, 1, 1]));
  assert.equal(wf.truncated, true);
  assert.deepEqual(splitToolDetails(null), { truncated: false, rows: [] });

  const bounds = periodBounds(7, new Date('2026-12-01T05:00:00Z'));
  const data = assembleAdminStats(
    parseAdminStatsInput({}),
    bounds,
    {
      ...fixtureResults(),
      breakdown: Array.from({ length: BREAKDOWN_LIMIT }, (_, i) => ['err', `a:${i}`, 1, 1]),
      uxAndRelease: Array.from({ length: UX_RELEASE_LIMIT }, (_, i) => ['onb', `s_${i}`, 1, 1, '']),
    },
    META,
  );
  assert.deepEqual(data.truncated, { breakdown: true, uxAndRelease: true });
  assert.equal(data.tools.length, 12);
  assert.equal(data.errors.length, 50);
});

test('형식이 깨진 응답은 오류로 막는다', () => {
  const bounds = periodBounds(7, new Date('2026-12-01T05:00:00Z'));
  const input = parseAdminStatsInput({});
  assert.throws(() => assembleAdminStats(input, bounds, { ...fixtureResults(), summary: [] }, META));
  assert.throws(() => assembleAdminStats(input, bounds, { ...fixtureResults(), summary: [[1, 2, 3]] }, META));
  assert.throws(() => assembleAdminStats(input, bounds, { ...fixtureResults(), breakdown: [['ver', '1.0.0', -1, 1]] }, META));
  assert.throws(() => assembleAdminStats(input, bounds, { ...fixtureResults(), breakdown: [['ver', '1.0.0']] }, META));
  assert.throws(() => splitToolDetails([['draw', 'x', 1]]));
});

test('isCompleteQueryResult', () => {
  assert.equal(isCompleteQueryResult({ results: [[1, 2], []] }), true);
  assert.equal(isCompleteQueryResult({ results: [], query_status: { complete: true } }), true);
  assert.equal(isCompleteQueryResult({ results: [], query_status: null }), true);
  assert.equal(isCompleteQueryResult(null), false);
  assert.equal(isCompleteQueryResult('ok'), false);
  assert.equal(isCompleteQueryResult({}), false);
  assert.equal(isCompleteQueryResult({ results: 'x' }), false);
  assert.equal(isCompleteQueryResult({ results: [1, 2] }), false);
  assert.equal(isCompleteQueryResult({ results: [], error: 'boom' }), false);
  assert.equal(isCompleteQueryResult({ results: [], query_status: { error: true } }), false);
  assert.equal(isCompleteQueryResult({ results: [], query_status: { complete: false } }), false);
  assert.equal(isCompleteQueryResult({ results: [], hasMore: true }), false);
});

// ───────────────────────── 전체 기간('all') ─────────────────────────

test('전체 기간: 식별자는 문자열 all(숫자 0 아님)이고 단추 순서 끝에 온다', () => {
  assert.deepEqual([...PERIODS], [1, 7, 30, 90, 'all']);
  assert.equal(ALL_TIME_START_KST, '2026-12-01');
  assert.equal(DAILY_MAX_DAYS, 92);
  assert.equal(parseAdminStatsInput({ days: 'all' }).days, 'all');
  for (const bad of [0, 'ALL', 'All', '', 365, -1, '90']) {
    assert.throws(() => parseAdminStatsInput({ days: bad }), undefined, JSON.stringify(bad));
  }
});

test('periodBounds(all): 2026-12-01 KST 자정부터 오늘(KST 포함)까지, 이전 기간은 없다', () => {
  const now = new Date('2026-12-09T03:00:00Z');
  const b = periodBounds('all', now);
  assert.deepEqual(b, {
    from: '2026-11-30T15:00:00.000Z',
    through: '2026-12-09',
    previousFrom: null,
    until: '2026-12-09T15:00:00.000Z',
  });
  assert.equal(periodDayCount(b), 9);
  // KST 자정 경계
  assert.equal(periodBounds('all', new Date('2026-12-09T14:59:59Z')).through, '2026-12-09');
  assert.equal(periodDayCount(periodBounds('all', new Date('2026-12-09T15:00:00Z'))), 10);
  // 시작일 당일은 1일, 시계가 시작일보다 앞서 있어도 기간이 비거나 거꾸로 되지 않는다
  assert.equal(periodDayCount(periodBounds('all', new Date('2026-11-30T15:00:00Z'))), 1);
  const early = periodBounds('all', new Date('2026-11-20T03:00:00Z'));
  assert.equal(early.through, '2026-11-20');
  assert.equal(periodDayCount(early), 1);
  for (const d of [1, 7, 30, 90]) assert.equal(periodDayCount(periodBounds(/** @type {any} */ (d), now)), d);
});

test('시간 칸: 92일까지는 하루 단위, 넘으면 KST 월요일 시작 주 단위', () => {
  const b92 = timeBuckets(periodBounds('all', new Date('2027-03-02T03:00:00Z')));
  assert.equal(b92.unit, 'day');
  assert.equal(b92.dayCount, 92);
  assert.equal(b92.keys.length, 92);
  assert.equal(b92.keys[0], '2026-12-01');
  assert.equal(b92.keys.at(-1), '2027-03-02');

  const b93 = timeBuckets(periodBounds('all', new Date('2027-03-03T03:00:00Z')));
  assert.equal(b93.unit, 'week');
  assert.equal(b93.dayCount, 93);
  assert.equal(b93.keys[0], '2026-11-30'); // 2026-12-01(화)이 든 주의 월요일
  assert.equal(b93.keys.at(-1), '2027-03-01');
  for (const k of b93.keys) assert.equal(new Date(`${k}T00:00:00Z`).getUTCDay(), 1, k);

  assert.equal(timeBuckets(periodBounds(90, new Date('2027-06-01T03:00:00Z'))).unit, 'day');
});

test('전체 기간 조회문: 이전 기간 조건은 항상 거짓, 시작은 전체 기간 시작일, 일별 상한은 기간 길이', () => {
  const { bounds, queries } = buildAdminStatsQueries(parseAdminStatsInput({ days: 'all' }), new Date('2026-12-09T03:00:00Z'));
  assert.equal(bounds.previousFrom, null);
  for (const sql of Object.values(queries)) assert.doesNotMatch(sql, /INTERVAL/);
  // 이전 기간 열 2개는 위치를 지키되 항상 거짓 조건
  assert.equal(queries.summary.match(/AND 1 = 0\)/g)?.length, 2);
  assert.match(queries.summary, /AND timestamp >= toDateTime\('2026-11-30 15:00:00', 'UTC'\)$/);
  assert.match(queries.daily, /AS day_key/);
  assert.match(queries.daily, /LIMIT 9$/);
  assert.equal(queries.site.match(/AND 1 = 0\)/g)?.length, 2);
  const dayPart = queries.site.split("SELECT 'day' AS kind")[1].split('UNION ALL')[0];
  assert.match(dayPart, /LIMIT 9\s*\)\s*$/);
  assert.match(queries.site, new RegExp(`LIMIT ${SITE_LIMIT}$`));
});

test('일별 조회 상한은 기간 길이(1·7·30·90일)와 같다', () => {
  const now = new Date('2026-12-09T03:00:00Z');
  for (const d of [1, 7, 30, 90]) {
    const { queries } = buildAdminStatsQueries(parseAdminStatsInput({ days: d }), now);
    assert.match(queries.daily, new RegExp(`LIMIT ${d}$`), `daily ${d}`);
    const dayPart = queries.site.split("SELECT 'day' AS kind")[1].split('UNION ALL')[0];
    assert.match(dayPart, new RegExp(`LIMIT ${d}\\s*\\)\\s*$`), `site ${d}`);
    assert.match(queries.summary, new RegExp(`INTERVAL ${d} DAY`));
  }
});

/** 전체 기간(2026-12-01 ~ 2026-12-09) 일 단위 응답 */
function allTimeResults() {
  return {
    ...fixtureResults(),
    summary: [[5, 16, 0, 0, 80, 22, 14, 2, 160, '2026-12-09T02:55:00Z', 12, 10, 11]],
    daily: [
      ['2026-12-01', 4, 20, 6, 3, 0, 40],
      ['2026-12-03', 7, 35, 9, 5, 1, 70],
      ['2026-12-09', 5, 25, 7, 4, 1, 50],
    ],
    site: [['sum', '', 4, 3, '1,1,0,0'], ['day', '2026-12-08', 4, 3, '1,1'], ['page', '/', 4, 3, '']],
  };
}

test('전체 기간 조립: 이전 기간 비교는 null(0으로 바꾸지 않음), 일평균 정의는 다른 기간과 같다', () => {
  const now = new Date('2026-12-09T03:00:00Z');
  const input = parseAdminStatsInput({ days: 'all' });
  const data = assembleAdminStats(input, periodBounds('all', now), allTimeResults(), META);
  assert.equal(data.days, 'all');
  assert.equal(data.dayCount, 9);
  assert.equal(data.granularity, 'day');
  assert.equal(data.daily.length, 9);
  assert.equal(data.daily[0].date, '2026-12-01');
  assert.equal(data.daily.at(-1)?.date, '2026-12-09');
  assert.equal(data.from, '2026-11-30T15:00:00.000Z');
  assert.equal(data.summary.prevAvgDau, null);
  assert.equal(data.summary.avgDau, 5.3); // 16 설치·일 / 활동 3일
  assert.equal(data.summary.peakDau, 7);
  assert.equal(missingDayCount(data), 6);
  assert.equal(data.site?.prevPageviews, null);
  assert.equal(data.site?.prevVisits, null);
  assert.equal(data.site?.daily.length, 9);

  // 같은 응답을 30일로 조립해도 일평균은 같다(분모 정의가 같다)
  const d30 = assembleAdminStats(parseAdminStatsInput({ days: 30 }), periodBounds(30, now), allTimeResults(), META);
  assert.equal(d30.summary.avgDau, data.summary.avgDau);
  assert.equal(d30.summary.prevAvgDau, 0);
  assert.equal(d30.dayCount, 30);
  assert.equal(missingDayCount(d30), 27);
});

test('92일을 넘으면 일별 그래프·표를 KST 월요일 시작 주로 묶는다(오늘 2027-06-01)', () => {
  const now = new Date('2027-06-01T03:00:00Z');
  const input = parseAdminStatsInput({ days: 'all' });
  const { bounds, queries } = buildAdminStatsQueries(input, now);
  const buckets = timeBuckets(bounds);
  assert.equal(buckets.unit, 'week');
  assert.equal(buckets.dayCount, 183);
  assert.equal(buckets.keys.length, 27);
  assert.equal(buckets.keys[0], '2026-11-30');
  assert.equal(buckets.keys.at(-1), '2027-05-31');

  assert.match(queries.daily, /toStartOfWeek\(day_date, 1\)/);
  assert.match(queries.daily, /AS week_key/);
  assert.match(queries.daily, /LIMIT 27$/);
  const dayPart = queries.site.split("SELECT 'day' AS kind")[1].split('UNION ALL')[0];
  assert.match(dayPart, /toStartOfWeek\(toDate\(toTimeZone\(timestamp, 'Asia\/Seoul'\)\), 1\)/);
  assert.match(dayPart, /LIMIT 27\s*\)\s*$/);
  for (const sql of Object.values(queries)) assert.doesNotMatch(sql, /LIMIT 90\b/);

  const results = {
    ...fixtureResults(),
    summary: [[2, 30, 0, 0, 300, 40, 3, 1, 900, '2027-06-01T02:00:00Z', 20, 5, 9]],
    // [주 시작, 설치·일, 활동 분, 세션, 앱 실행, 오류, 이벤트, 최고 DAU, 활동한 날, 기록 있는 날]
    daily: [
      ['2026-11-30', 10, 100, 12, 8, 0, 300, 6, 2, 3],
      ['2027-05-31', 20, 200, 28, 12, 1, 600, 12, 2, 2],
    ],
    site: [
      ['sum', '', 5, 4, '2,1,0,0'],
      ['day', '2027-05-31', 5, 4, '2,1,2,2027-05-31'],
      ['page', '/', 5, 4, ''],
    ],
  };
  const data = assembleAdminStats(input, bounds, results, META);
  assert.equal(data.granularity, 'week');
  assert.equal(data.dayCount, 183);
  assert.equal(data.daily.length, 27);
  assert.equal(data.daily[0].date, '2026-11-30');
  assert.equal(data.daily[0].days, 6); // 12-01(화) ~ 12-06(일)
  assert.equal(data.daily.at(-1)?.days, 2); // 05-31(월) ~ 06-01(화)
  assert.equal(data.daily[0].dau, 5); // 10 설치·일 / 활동 2일
  assert.equal(data.daily[0].peakDau, 6);
  assert.equal(data.daily[1].dau, null); // 기록 없는 주
  assert.equal(data.daily[1].events, 0);
  assert.equal(sum(data.daily.map((d) => d.installDays ?? 0)), data.summary.activeInstallDays);
  assert.equal(sum(data.daily.map((d) => d.minutes)), data.summary.minutes);
  assert.equal(data.summary.peakDau, 12);
  assert.equal(data.summary.avgDau, 7.5); // 30 / 활동 4일
  assert.equal(data.summary.prevAvgDau, null);
  assert.equal(missingDayCount(data), 183 - 5);

  const site = data.site;
  assert.ok(site);
  assert.equal(site.daily.length, 27);
  assert.equal(site.daily.at(-1)?.pageviews, 5);
  assert.equal(site.daily[0].pageviews, null);
  assert.equal(site.observedDays, 2);
  assert.equal(site.firstObservedDay, '2027-05-31');
  assert.equal(site.prevPageviews, null);
});
