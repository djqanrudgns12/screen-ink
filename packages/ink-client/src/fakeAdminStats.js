// 미리보기 전용: 관리자 통계 탭을 실제 키 없이 그려 보기 위한 데모 응답.
// 브라우저 미리보기에서 `?adminStats=demo`로 켠다. 조회문 모양만 보고 항목을 고르며, 숫자는 매번 같다.

/** @type {import('./index.js').AdminStatsStatus} */
export const DEMO_ADMIN_STATUS = Object.freeze({
  supported: true,
  present: true,
  ready: true,
  projectId: '0',
  keyPath: '(demo)',
});

const VERSIONS = [
  ['1.9.9', 0.52],
  ['1.9.8', 0.27],
  ['1.9.7', 0.12],
  ['1.9.5', 0.06],
  ['1.8.7', 0.03],
];
const TOOLS = [
  ['capture_region', 0.3],
  ['system_ui', 0.27],
  ['draw', 0.16],
  ['live_zoom', 0.09],
  ['board', 0.07],
  ['timer', 0.05],
  ['pin', 0.03],
  ['capture_quick', 0.02],
  ['record', 0.01],
];
const EVENTS = [
  'active_minute', 'tool_active_minute', 'app_started', 'session_started', 'app_active', 'app_version_seen',
  'capture_started', 'capture_completed', 'capture_cancelled', 'capture_quick_completed', 'capture_annot_used',
  'capture_toast_action', 'draw_session_finished', 'draw_exported', 'board_session_finished', 'live_zoom_finished',
  'pin_created', 'pin_action', 'timer_window_action', 'timer_run_action', 'record_started', 'record_finished',
  'onboarding_step', 'ui_surface_opened', 'settings_action', 'update_action', 'app_error',
];

/** 도구 세부 데모 행(분류, 지표, 횟수, 설치·일) */
const WORKFLOW_ROWS = [
  ['capture', 'region:copy:png', 120, 40],
  ['capture', 'region:save:png', 60, 22],
  ['capture', 'quick:screen', 45, 18],
  ['capture', 'quick:active', 20, 9],
  ['capture', 'annot:arrow,text', 30, 12],
  ['capture', 'annot:mosaic', 12, 6],
  ['capture', 'delay:copy:png', 5, 3],
  ['capture', 'color:copy_pixel:hex', 4, 2],
  ['capture', 'restored', 3, 2],
  ['capture_toast', 'save_last', 18, 9],
  ['capture_toast', 'copy_last', 10, 6],
  ['draw', 'hotkey', 40, 20],
  ['draw', 'zoom', 12, 7],
  ['draw', 'export:save', 6, 4],
  ['board', 'tpl:white_grid', 14, 8],
  ['board', 'black', 6, 3],
  ['live_zoom', 'scale:2_3', 20, 11],
  ['pin', 'image:frosted_tahoe', 10, 5],
  ['pin', 'act:copy', 6, 4],
  ['topmost', 'pin:hotkey', 7, 4],
  ['timer', 'countdown:digital:start', 9, 6],
  ['timer', 'win:open', 6, 5],
  ['record', 'started:screen:high', 4, 2],
  ['update', 'popup_shown:win-nsis', 12, 10],
  ['update', 'install_succeeded:win-nsis', 7, 6],
];

/** 온보딩·UX·배포 데모 행(kind, item_key, cnt, install_days, extra) */
const UX_ROWS = [
  ['onb', 'welcome', 30, 28, ''],
  ['onb', 'capture', 26, 25, ''],
  ['onb', 'tools', 24, 23, ''],
  ['onb', 'teach', 20, 19, ''],
  ['onb', 'shortcuts', 18, 17, ''],
  ['onb', 'ready', 16, 16, ''],
  ['onb', 'practice_capture', 14, 14, ''],
  ['onb', 'completed', 13, 13, ''],
  ['surf', 'general', 40, 20, 'settings_tab'],
  ['surf', 'capture', 25, 14, 'settings_tab'],
  ['surf', 'shortcuts', 12, 9, 'settings_tab'],
  ['surf', 'open', 12, 9, 'cheatsheet'],
  ['set', 'general.theme', 14, 10, 'updated'],
  ['set', 'capture.format', 9, 7, 'updated'],
  ['set', 'zoom.minimap', 6, 5, 'updated'],
  ['key', 'draw', 5, 4, 'shortcut_changed'],
  ['upd', 'popup_shown', 12, 10, 'win-nsis:'],
  ['upd', 'install_started', 8, 7, 'win-nsis:'],
  ['upd', 'install_launched', 6, 6, 'win-nsis:'],
  ['upd', 'install_succeeded', 2, 2, 'win-nsis:'],
  ['upd', 'install_verified', 7, 6, 'win-nsis:'],
  ['upd', 'install_failed', 1, 1, 'win-nsis:restart'],
  ['upd', 'prefetch_ready', 10, 9, 'win-nsis:'],
  ['upd', 'snoozed', 2, 2, 'win-nsis:'],
  ['upd', 'store_update_available', 18, 15, 'win-store:'],
  ['upd', 'store_install_started', 11, 10, 'win-store:'],
  ['upd', 'store_install_succeeded', 9, 9, 'win-store:'],
  ['upd', 'store_opened', 4, 4, 'win-store:'],
  ['upd_def', 'fullscreen', 5, 4, 'win-nsis'],
  ['upd_def', 'busy', 3, 3, 'win-nsis'],
  ['upd_def', 'locked', 2, 2, 'mac-app'],
  ['upd_res', 'lt1m', 4, 4, 'win-nsis'],
  ['upd_res', '1_10m', 3, 3, 'win-nsis'],
  ['upd_res', '10_60m', 2, 2, 'mac-app'],
  ['upg', '1.9.9', 18, 18, '1.9.8'],
  ['upg', '1.9.9', 6, 6, ''],
  ['upg', '1.9.8', 4, 4, '1.9.7'],
  ['cap_f', 'capture_started', 260, 60, ''],
  ['cap_f', 'capture_completed', 230, 58, ''],
  ['cap_f', 'capture_cancelled', 22, 10, 'lt_2s:plain'],
  ['cap_f', 'capture_cancelled', 8, 5, '2_10s:annot'],
  ['cap_f', 'capture_restored', 3, 2, ''],
  ['attr', '', 42, 12, '20,6,30,18,9,3,11,4,7,5,2,2.4'],
];

/** 결정적 가짜 난수(0~1) */
function wobble(/** @type {number} */ i) {
  const x = Math.sin(i * 12.9898) * 43758.5453;
  return x - Math.floor(x);
}

function kstDay(/** @type {number} */ offsetDays) {
  return new Date(Date.now() + 9 * 3600_000 - offsetDays * 86400_000).toISOString().slice(0, 10);
}

/** 조회문에서 기간(일)을 읽는다(`INTERVAL n DAY`, 없으면 — 전체 기간 — `timestamp < 끝` · `timestamp >= 시작` 사이). */
function daysOf(/** @type {string} */ sql) {
  const interval = sql.match(/INTERVAL (\d+) DAY/);
  if (interval) return Number(interval[1]);
  const until = sql.match(/timestamp < toDateTime\('([^']+)'/);
  const from = sql.match(/timestamp >= toDateTime\('([^']+)'/);
  if (until && from) {
    const ms = Date.parse(`${until[1].replace(' ', 'T')}Z`) - Date.parse(`${from[1].replace(' ', 'T')}Z`);
    if (Number.isFinite(ms) && ms > 0) return Math.round(ms / 86400_000);
  }
  return 7;
}

/** 날짜가 든 주의 월요일(KST 날짜 문자열끼리 계산) */
function mondayOf(/** @type {string} */ ymd) {
  const ms = Date.parse(`${ymd}T00:00:00Z`);
  const back = (new Date(ms).getUTCDay() + 6) % 7;
  return new Date(ms - back * 86400_000).toISOString().slice(0, 10);
}

/** 일별 데모 행을 주별 조회문 모양으로 묶는다: [주 시작, 설치·일, 분, 세션, 실행, 오류, 이벤트, 최고 DAU, 활동한 날, 기록 있는 날, 설치 기반] */
function weeklyRows(/** @type {unknown[][]} */ daily) {
  /** @type {Map<string, number[]>} */
  const weeks = new Map();
  for (const [date, dau, minutes, sessions, started, errors, events, alive] of /** @type {any[][]} */ (daily)) {
    const key = mondayOf(String(date));
    const w = weeks.get(key) ?? [0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
    w[0] += dau;
    w[1] += minutes;
    w[2] += sessions;
    w[3] += started;
    w[4] += errors;
    w[5] += events;
    w[6] = Math.max(w[6], dau);
    w[7] += dau > 0 ? 1 : 0;
    w[8] += 1;
    w[9] += alive ?? 0;
    weeks.set(key, w);
  }
  return [...weeks.entries()].sort(([a], [b]) => (a < b ? -1 : 1)).map(([key, w]) => [key, ...w]);
}

function dailyRows(/** @type {number} */ days) {
  /** @type {unknown[][]} */
  const out = [];
  for (let i = days - 1; i >= 0; i--) {
    const date = kstDay(i);
    const dow = new Date(`${date}T00:00:00Z`).getUTCDay();
    if ((dow === 0 || dow === 6) && wobble(i) < 0.6) continue;
    const dau = Math.round(9 + wobble(i + 3) * 28);
    const minutes = Math.round(dau * (6 + wobble(i + 7) * 5));
    const alive = Math.round(dau * 1.35 + 4);
    out.push([date, dau, minutes, Math.round(dau * 1.7), Math.round(dau * 2.1), wobble(i) > 0.85 ? 1 : 0, minutes * 7, alive]);
  }
  return out;
}

/** 집계 계약 v2 데모 행(act_sum · alive_sum · ret_gap · dn_ret · l7 · l28 · l_meta) */
function audienceRows(/** @type {number} */ days, /** @type {number} */ installDays, /** @type {number} */ todayDau) {
  const activeTotal = Math.max(12, Math.round(installDays * 0.93));
  const v2Events = Math.round(activeTotal * 0.88);
  const periodUnique = Math.max(todayDau, Math.round(v2Events * (days <= 1 ? 1 : days <= 7 ? 0.56 : days <= 30 ? 0.34 : 0.25)));
  const fresh = Math.max(2, Math.round(periodUnique * 0.18));
  const upgrade = Math.max(1, Math.round(periodUnique * 0.14));
  const reset = Math.max(0, Math.round(periodUnique * 0.03));
  const calWeekUnique = Math.max(todayDau, Math.round(periodUnique * 0.62));
  const calMonthUnique = Math.max(calWeekUnique, Math.round(periodUnique * 0.88));
  const rolling28Unique = Math.max(calWeekUnique, Math.round(periodUnique * 0.92));
  const rolling7Unique = Math.max(todayDau, calWeekUnique);
  const todayV2 = Math.max(1, Math.round(todayDau * 0.9));

  const aliveTotal = Math.max(activeTotal, Math.round(installDays * 1.25));
  const aliveV2 = Math.round(aliveTotal * 0.88);
  const alivePeriodUnique = Math.max(periodUnique, Math.round(aliveV2 * (days <= 1 ? 1 : days <= 7 ? 0.6 : 0.4)));
  const aliveCalWeek = Math.max(calWeekUnique, Math.round(alivePeriodUnique * 0.65));
  const aliveCalMonth = Math.max(aliveCalWeek, Math.round(alivePeriodUnique * 0.9));
  const aliveRolling28 = Math.max(aliveCalWeek, Math.round(alivePeriodUnique * 0.94));
  const todayAlive = Math.max(todayV2, Math.round(todayDau * 1.2));

  const dnPairs = [1, 2, 3, 7, 14, 30].map((n) => {
    if (days <= n) return `${n}:0:0`;
    const cohort = Math.max(8, Math.round(fresh * 0.85));
    const rate = n === 1 ? 0.62 : n === 2 ? 0.54 : n === 3 ? 0.48 : n === 7 ? 0.42 : n === 14 ? 0.35 : 0.28;
    return `${n}:${cohort}:${Math.round(cohort * rate)}`;
  });

  const mature = Math.max(10, Math.round(v2Events * 0.68));
  const warming = Math.max(2, v2Events - mature);
  const l7Weights = [0.22, 0.18, 0.17, 0.15, 0.13, 0.09, 0.06];
  const l7Rows = l7Weights.map((w, i) => ['l7', String(i + 1), Math.max(1, Math.round(mature * w)), '']);
  const l28Rows = Array.from({ length: 28 }, (_, i) => {
    const k = i + 1;
    const weight = k <= 5 ? 0.075 : k <= 12 ? 0.045 : k <= 20 ? 0.024 : 0.014;
    return ['l28', String(k), Math.max(1, Math.round(mature * weight)), ''];
  });

  return [
    [
      'act_sum',
      '',
      activeTotal,
      [
        v2Events,
        periodUnique,
        fresh,
        upgrade,
        reset,
        0,
        calWeekUnique,
        Math.round(activeTotal * 0.55),
        Math.round(v2Events * 0.55),
        calMonthUnique,
        Math.round(activeTotal * 0.9),
        Math.round(v2Events * 0.9),
        rolling28Unique,
        Math.round(activeTotal * 0.92),
        Math.round(v2Events * 0.92),
        todayV2,
        todayDau,
        rolling7Unique,
      ].join(','),
    ],
    ['ret_gap', 'fresh', fresh, ''],
    ['ret_gap', 'consecutive', Math.round(v2Events * 0.32), ''],
    ['ret_gap', 'weekly', Math.round(v2Events * 0.21), ''],
    ['ret_gap', 'monthly', Math.round(v2Events * 0.09), ''],
    ['ret_gap', 'dormant', Math.round(v2Events * 0.02), ''],
    ['ret_gap', 'long_dormant', Math.max(1, Math.round(v2Events * 0.01)), ''],
    ['ret_gap', 'upgrade', upgrade, ''],
    ['ret_gap', 'reset', reset, ''],
    [
      'alive_sum',
      '',
      aliveTotal,
      [
        aliveV2,
        alivePeriodUnique,
        Math.max(2, Math.round(alivePeriodUnique * 0.16)),
        Math.max(1, Math.round(alivePeriodUnique * 0.15)),
        reset,
        aliveCalWeek,
        aliveCalMonth,
        aliveRolling28,
        todayAlive,
      ].join(','),
    ],
    ['dn_ret', '', 0, dnPairs.join('|')],
    ...l7Rows,
    ...l28Rows,
    ['l_meta', '', mature, String(warming)],
  ];
}

/**
 * 안내 사이트 방문 데모 행(kind, item_key, cnt, visits, extra). 최근 사흘만 수집된 것처럼 만든다.
 * 주 단위 조회면 일별 행을 그 주 월요일로 묶고 extra에 '기록 있는 날 수, 첫 기록일'을 붙인다.
 */
function siteRows(/** @type {number} */ days, weekly = false) {
  /** @type {unknown[][]} */
  let out = [];
  let views = 0;
  let visits = 0;
  let clicks = 0;
  let clickVisits = 0;
  for (let i = Math.min(days, 3) - 1; i >= 0; i--) {
    const v = Math.round(6 + wobble(i + 11) * 14);
    const u = Math.max(1, Math.round(v * 0.8));
    const c = Math.round(v * 0.15);
    const cu = Math.min(u, c);
    views += v;
    visits += u;
    clicks += c;
    clickVisits += cu;
    out.push(['day', kstDay(i), v, u, `${c},${cu}`]);
  }
  if (weekly) {
    /** @type {Map<string, any[]>} */
    const weeks = new Map();
    for (const [, date, v, u, extra] of /** @type {any[][]} */ (out)) {
      const [c, cu] = String(extra).split(',').map(Number);
      const key = mondayOf(String(date));
      const w = weeks.get(key) ?? ['day', key, 0, 0, 0, 0, 0, date];
      w[2] += v;
      w[3] += u;
      w[4] += c;
      w[5] += cu;
      w[6] += 1;
      weeks.set(key, w);
    }
    out = [...weeks.values()].map(([kind, key, v, u, c, cu, n, first]) => [kind, key, v, u, `${c},${cu},${n},${first}`]);
  }
  /** @param {string} kind @param {Array<[string, number]>} list @param {number} total @param {(k: string) => string} [extra] */
  const share = (kind, list, total, extra = () => '') =>
    list.map(([key, r]) => [kind, key, Math.max(1, Math.round(total * r)), Math.max(1, Math.round(total * r * 0.85)), extra(key)]);
  return [
    ['sum', '', views, visits, `${clicks},${clickVisits},0,0`],
    ...out,
    ...share('page', [['/', 0.55], ['/en/', 0.12], ['/guides/', 0.1], ['/guides/mac/', 0.08], ['/privacy/', 0.05], ['/404', 0.03]], views),
    ...share('ref', [['direct', 0.6], ['search.naver.com', 0.2], ['www.google.com', 0.12], ['internal', 0.08]], views),
    ...share('utm', [['band', 0.1]], views, () => 'social|winter'),
    ...share('dev', [['desktop', 0.78], ['mobile', 0.2], ['tablet', 0.02]], views),
    ...share('dl', [['win-store', 0.6], ['win-nsis', 0.3], ['mac-app', 0.1]], clicks),
    ...share('dlp', [['hero', 0.6], ['nav', 0.3], ['download', 0.1]], clicks),
  ];
}

/**
 * 데모 조회 응답(Rust `admin_stats_query`와 같은 모양).
 * @param {string} sql
 * @returns {Promise<import('./index.js').AdminStatsQueryResult>}
 */
export async function demoAdminStatsQuery(sql) {
  const days = daysOf(sql);
  const daily = dailyRows(days);
  const sum = (/** @type {number} */ col) => daily.reduce((s, r) => s + Number(r[col]), 0);
  const minutes = sum(2);
  const installDays = sum(1);
  /** @type {unknown[][]} */
  let results;
  if (sql.includes("'act_sum' AS kind")) {
    const today = daily.at(-1);
    const todayDau = Number(today && today[0] === kstDay(0) ? today[1] : 12);
    results = audienceRows(days, installDays, todayDau);
  } else if (sql.includes("'ev_cov' AS kind")) {
    results = [
      ...EVENTS.map((name, i) => [
        'ev_cov',
        name,
        Math.round(minutes / (i + 1)),
        Math.max(1, Math.round(installDays / (i + 1))),
        `${kstDay(i % 3)} 0${i % 9}:15:00`,
      ]),
      ...UX_ROWS,
    ];
  } else if (sql.includes("'ver' AS kind")) {
    results = [
      ...VERSIONS.map(([v, share]) => ['ver', v, Math.round(minutes * Number(share)), Math.round(installDays * Number(share))]),
      ['ch', 'win-nsis:windows:x86_64', Math.round(minutes * 0.71), Math.round(installDays * 0.7)],
      ['ch', 'win-store:windows:x86_64', Math.round(minutes * 0.22), Math.round(installDays * 0.22)],
      ['ch', 'mac-app:macos:aarch64', Math.round(minutes * 0.07), Math.round(installDays * 0.08)],
      ...TOOLS.map(([id, share]) => ['tool', id, Math.round(minutes * Number(share)), Math.max(1, Math.round(installDays * Number(share) * 2))]),
      ['err', 'store:write', 3, 2],
    ];
  } else if (sql.includes('maxIf(timestamp')) {
    const today = daily.at(-1);
    results = [[
      today && today[0] === kstDay(0) ? today[1] : 0,
      installDays,
      Math.round(installDays * 0.86),
      Math.max(1, Math.round(daily.length * 0.95)),
      minutes,
      Math.round(installDays * 1.7),
      12,
      sum(5),
      minutes * 7,
      `${kstDay(0)}T02:40:00Z`,
      sum(4),
      Math.round(sum(4) * 0.62),
      Math.round(installDays * 0.93),
    ]];
  } else if (sql.includes("'sum' AS kind")) {
    results = siteRows(days, sql.includes('toStartOfWeek('));
  } else if (sql.includes('AS week_key')) {
    results = weeklyRows(daily);
  } else if (sql.includes('AS day_key')) {
    results = daily;
  } else if (sql.includes('toHour(')) {
    results = Array.from({ length: 24 }, (_, h) => {
      const school = h >= 8 && h <= 16 ? 1 : h >= 17 && h <= 21 ? 0.35 : 0.05;
      const m = Math.round(minutes * school * (0.08 + wobble(h) * 0.05));
      return [h, Math.round(m / 7), m, Math.round(m / 5)];
    });
  } else {
    results = sql.includes('capture_toast_action') ? WORKFLOW_ROWS : [];
  }
  return { results, is_cached: false, last_refresh: new Date(Date.now() - 90_000).toISOString() };
}
