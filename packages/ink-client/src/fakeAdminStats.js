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

/** 결정적 가짜 난수(0~1) */
function wobble(/** @type {number} */ i) {
  const x = Math.sin(i * 12.9898) * 43758.5453;
  return x - Math.floor(x);
}

function kstDay(/** @type {number} */ offsetDays) {
  return new Date(Date.now() + 9 * 3600_000 - offsetDays * 86400_000).toISOString().slice(0, 10);
}

/** 조회문에서 기간(일)을 읽는다(`timestamp < 끝` · `timestamp >= 시작` 사이). */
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

function dailyRows(/** @type {number} */ days) {
  /** @type {unknown[][]} */
  const out = [];
  for (let i = days - 1; i >= 0; i--) {
    const date = kstDay(i);
    const dow = new Date(`${date}T00:00:00Z`).getUTCDay();
    if ((dow === 0 || dow === 6) && wobble(i) < 0.6) continue;
    const dau = Math.round(9 + wobble(i + 3) * 28);
    const minutes = Math.round(dau * (6 + wobble(i + 7) * 5));
    out.push([date, dau, minutes, Math.round(dau * 1.7), Math.round(dau * 2.1), wobble(i) > 0.85 ? 1 : 0, minutes * 7]);
  }
  return out;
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
  if (sql.includes("'ev_cov' AS kind")) {
    results = EVENTS.map((name, i) => [
      'ev_cov',
      name,
      Math.round(minutes / (i + 1)),
      Math.max(1, Math.round(installDays / (i + 1))),
      `${kstDay(i % 3)} 0${i % 9}:15:00`,
    ]);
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
  } else if (sql.includes('LIMIT 24')) {
    results = Array.from({ length: 24 }, (_, h) => {
      const school = h >= 8 && h <= 16 ? 1 : h >= 17 && h <= 21 ? 0.35 : 0.05;
      const m = Math.round(minutes * school * (0.08 + wobble(h) * 0.05));
      return [h, Math.round(m / 7), m, Math.round(m / 5)];
    });
  } else if (sql.includes('LIMIT 90')) {
    results = daily;
  } else {
    results = [];
  }
  return { results, is_cached: false, last_refresh: new Date(Date.now() - 90_000).toISOString() };
}
