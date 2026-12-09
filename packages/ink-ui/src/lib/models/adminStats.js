// 관리자 통계 탭 순수 모델 — 조회 조건 검사, HogQL 쿼리 문장 생성, 응답 행 → 화면 데이터 조립.
// 네트워크 I/O는 하지 않는다(요청·캐시는 호출하는 쪽이 맡는다). 표시 글자는 UI가 i18n으로 붙인다.

/**
 * 조회 기간: 오늘을 끝으로 하는 일수(1·7·30·90) 또는 전체 기간 'all'(숫자 0이 아니다 — 거짓 값으로 읽히지 않게).
 * @type {readonly PeriodId[]}
 */
export const PERIODS = Object.freeze(/** @type {PeriodId[]} */ ([1, 7, 30, 90, 'all']));
/** 전체 기간('all')의 시작일 — 운영 앱 이벤트가 처음 들어온 한국 날짜. 사이트 방문 이벤트도 같은 날부터 센다. */
export const ALL_TIME_START_KST = '2026-12-01';
/** 기간이 이 일수 이하면 일별 그래프·표를 하루 단위로, 넘으면 KST 월요일 시작 주 단위로 묶는다. */
export const DAILY_MAX_DAYS = 92;
/** 배포 채널 필터 */
export const CHANNELS = Object.freeze(['all', 'win-store', 'win-nsis', 'win-portable', 'mac-app']);
/** OS 필터 */
export const OS_FILTERS = Object.freeze(['all', 'windows', 'macos']);
/** CPU 아키텍처 필터 */
export const ARCH_FILTERS = Object.freeze(['all', 'x86_64', 'aarch64']);
/** 수집 환경 필터 */
export const ENV_FILTERS = Object.freeze(['production', 'test']);

/** 실패해도 화면 전체를 막지 않는 선택 섹션 */
export const OPTIONAL_SECTIONS = Object.freeze(['hourly', 'workflowDetails', 'uxAndRelease', 'site', 'audience']);
/** 실패하면 통계 전체를 보여 줄 수 없는 핵심 섹션 */
export const CORE_SECTIONS = Object.freeze(['summary', 'daily', 'breakdown']);

export const BREAKDOWN_LIMIT = 500;
export const DETAIL_LIMIT = 600;
export const UX_RELEASE_LIMIT = 800;
export const SITE_LIMIT = 400;
export const AUDIENCE_LIMIT = 100;

/** 안내 사이트(shookshok.link) 방문 이벤트. 앱 지표에서는 빼고 site 섹션에서만 센다. */
export const SITE_EVENTS = Object.freeze(['site_pageview', 'site_download_click']);

/** 사이트 조회의 일별 묶음을 뺀 항목 행 상한 합(sum 1 + page 60 + ref 40 + utm 40 + dev 10 + dl 20 + dlp 20) */
const SITE_ITEM_ROWS = 191;
/**
 * 사이트 조회 전체 행 상한: 기본 SITE_LIMIT, 일별(주별) 칸이 많아 넘칠 수 있으면 그만큼 늘린다.
 * @param {number} bucketCount
 */
export const siteRowLimit = (bucketCount) => Math.max(SITE_LIMIT, SITE_ITEM_ROWS + bucketCount);

/** 전체 기간처럼 이전 기간이 없을 때 비교 조건 자리에 두는 항상 거짓 조건 */
const NO_PREVIOUS = '1 = 0';

/** 이 시간 안의 집계는 새로 받지 않고 그대로 쓴다(5분). */
export const FRESH_MS = 5 * 60_000;

/** 12대 도구 id(카탈로그 순서) */
export const TOOL_IDS = Object.freeze([
  'capture_region',
  'capture_quick',
  'capture_annotate',
  'capture_toast',
  'draw',
  'board',
  'live_zoom',
  'pin',
  'topmost',
  'timer',
  'record',
  'system_ui',
]);

/**
 * @typedef {'lifecycle' | 'capture' | 'draw' | 'board' | 'live_zoom' | 'pin' | 'topmost' | 'timer' | 'record' | 'system_ui' | 'quality'} EventCategory
 */

/**
 * @typedef {object} EventSpec
 * @property {string} name
 * @property {EventCategory} category
 * @property {string | null} toolId
 * @property {boolean} activity
 */

/**
 * 앱 원격 수집 스키마·수집 서버 허용 목록과 1:1로 맞춘 36종 이벤트.
 * @type {readonly EventSpec[]}
 */
export const EVENT_SPECS = Object.freeze(
  /** @type {EventSpec[]} */ ([
    // lifecycle
    { name: 'app_version_seen', category: 'lifecycle', toolId: null, activity: false },
    { name: 'app_started', category: 'lifecycle', toolId: null, activity: false },
    { name: 'session_started', category: 'lifecycle', toolId: null, activity: false },
    { name: 'app_active', category: 'lifecycle', toolId: null, activity: false },
    { name: 'active_minute', category: 'lifecycle', toolId: null, activity: false },
    { name: 'tool_active_minute', category: 'lifecycle', toolId: null, activity: false },
    { name: 'app_error', category: 'quality', toolId: null, activity: false },

    // capture (8종)
    { name: 'capture_started', category: 'capture', toolId: 'capture_region', activity: true },
    { name: 'capture_completed', category: 'capture', toolId: 'capture_region', activity: true },
    { name: 'capture_cancelled', category: 'capture', toolId: 'capture_region', activity: true },
    { name: 'capture_restored', category: 'capture', toolId: 'capture_region', activity: true },
    { name: 'capture_color_picked', category: 'capture', toolId: 'capture_region', activity: true },
    { name: 'capture_quick_completed', category: 'capture', toolId: 'capture_quick', activity: true },
    { name: 'capture_annot_used', category: 'capture', toolId: 'capture_annotate', activity: true },
    { name: 'capture_toast_action', category: 'capture', toolId: 'capture_toast', activity: true },

    // record (4종)
    { name: 'record_started', category: 'record', toolId: 'record', activity: true },
    { name: 'record_finished', category: 'record', toolId: 'record', activity: true },
    { name: 'record_discarded', category: 'record', toolId: 'record', activity: true },
    { name: 'record_recovered', category: 'record', toolId: 'record', activity: true },

    // draw (3종)
    { name: 'draw_session_finished', category: 'draw', toolId: 'draw', activity: true },
    { name: 'draw_exported', category: 'draw', toolId: 'draw', activity: true },
    { name: 'draw_restored', category: 'draw', toolId: 'draw', activity: true },

    // board (1종)
    { name: 'board_session_finished', category: 'board', toolId: 'board', activity: true },

    // live_zoom (1종)
    { name: 'live_zoom_finished', category: 'live_zoom', toolId: 'live_zoom', activity: true },

    // pin (2종)
    { name: 'pin_created', category: 'pin', toolId: 'pin', activity: true },
    { name: 'pin_action', category: 'pin', toolId: 'pin', activity: true },

    // topmost (1종)
    { name: 'topmost_action', category: 'topmost', toolId: 'topmost', activity: true },

    // timer (2종)
    { name: 'timer_window_action', category: 'timer', toolId: 'timer', activity: true },
    { name: 'timer_run_action', category: 'timer', toolId: 'timer', activity: true },

    // system_ui (7종)
    { name: 'hotkeys_paused_toggled', category: 'system_ui', toolId: 'system_ui', activity: true },
    { name: 'shortcut_changed', category: 'system_ui', toolId: 'system_ui', activity: true },
    { name: 'shortcut_pdf_exported', category: 'system_ui', toolId: 'system_ui', activity: true },
    { name: 'settings_action', category: 'system_ui', toolId: 'system_ui', activity: true },
    { name: 'onboarding_step', category: 'system_ui', toolId: 'system_ui', activity: true },
    { name: 'ui_surface_opened', category: 'system_ui', toolId: 'system_ui', activity: true },
    { name: 'update_action', category: 'system_ui', toolId: 'system_ui', activity: true },
  ]).map((spec) => Object.freeze(spec)),
);

/** 36종 이벤트 이름(EVENT_SPECS 순서) */
export const EVENT_NAMES = Object.freeze(EVENT_SPECS.map((spec) => spec.name));

// ───────────────────────── 타입 ─────────────────────────

/** 조회 기간 식별자. @typedef {1 | 7 | 30 | 90 | 'all'} PeriodId */

/**
 * @typedef {object} AdminStatsInput
 * @property {PeriodId} days
 * @property {string} version 'all' 또는 '1.9.9' 같은 버전
 * @property {'all' | 'win-store' | 'win-nsis' | 'win-portable' | 'mac-app'} channel
 * @property {'all' | 'windows' | 'macos'} os
 * @property {'all' | 'x86_64' | 'aarch64'} arch
 * @property {'production' | 'test'} environment
 */

/**
 * @typedef {object} PeriodBounds
 * @property {string} from 기간 시작(KST 자정, ISO)
 * @property {string} through 기간 마지막 날(KST 날짜 YYYY-MM-DD)
 * @property {string | null} previousFrom 직전 같은 길이 기간의 시작(ISO). 전체 기간에는 이전 기간이 없어 null
 * @property {string} until 기간 끝(다음 날 KST 자정, ISO)
 */

/**
 * 일별 그래프·표의 시간 칸.
 * @typedef {object} TimeBuckets
 * @property {'day' | 'week'} unit
 * @property {number} dayCount 기간의 날짜 수(시작일 ~ 오늘 KST)
 * @property {string[]} keys 칸의 시작 날짜(KST YYYY-MM-DD). 주 단위면 그 주의 월요일
 */

/**
 * @typedef {object} AdminStatsQueries
 * @property {string} summary
 * @property {string} daily
 * @property {string} breakdown
 * @property {string} hourly
 * @property {string} workflowDetails
 * @property {string} uxAndRelease
 * @property {string} site
 * @property {string} audience
 */

/**
 * @typedef {object} SectionErrorInfo
 * @property {string} code
 * @property {string} message
 * @property {boolean} retryable
 * @property {boolean} [staleServed] 오류였지만 예전 결과를 대신 보여 줌
 */

/**
 * @typedef {object} SnapshotMeta
 * @property {string} queriedAt
 * @property {string} calculatedAt
 * @property {number} ageMs
 * @property {boolean} cached
 * @property {boolean} stale
 * @property {boolean} revalidating
 * @property {boolean} [degraded]
 * @property {Record<string, SectionErrorInfo>} [sectionErrors]
 * @property {Record<string, number>} [queryTimings]
 */

/**
 * 섹션별 쿼리 결과 행. 선택 섹션이 실패했으면 null.
 * @typedef {object} AdminStatsResults
 * @property {unknown[][]} summary
 * @property {unknown[][]} daily
 * @property {unknown[][]} breakdown
 * @property {unknown[][] | null} hourly
 * @property {unknown[][] | null} workflowDetails
 * @property {unknown[][] | null} uxAndRelease
 * @property {unknown[][] | null} [site]
 * @property {unknown[][] | null} [audience]
 */

/**
 * 일별(또는 주별) 행. 주 단위일 때 date는 그 주의 월요일, dau는 그 주에 활동이 있었던 날의 평균(일평균 DAU와 같은 정의)이고
 * installDays·peakDau·activeDays·eventDays·days가 더 붙는다.
 * @typedef {{ date: string, dau: number | null, minutes: number | null, sessions: number | null, appStarted: number, errors: number, events: number,
 *   alive?: number | null, installDays?: number, peakDau?: number | null, activeDays?: number, eventDays?: number, days?: number }} DailyRow
 */
/** @typedef {{ hour: number, installDays: number, minutes: number, sessions: number }} HourlyRow */
/** @typedef {{ key: string, minutes: number, installDays: number }} BreakdownRow */
/** @typedef {{ key: string, channel: string, os: string, arch: string, minutes: number, installDays: number }} ChannelRow */
/** @typedef {{ code: string, count: number, installDays: number }} ErrorRow */
/** @typedef {{ category: string, metric: string, count: number, installDays: number }} ToolDetailRow */
/** @typedef {{ started: number, completed: number, cancelled: number, restored: number, cancelBuckets: { bucket: string, hadAnnot: boolean, count: number }[] }} CaptureFunnel */
/** @typedef {{ step: string, count: number, installDays: number }} OnboardingStepRow */
/** @typedef {{ surface: string, key: string, count: number, installDays: number }} SurfaceRow */
/** @typedef {{ action: string, settingKey: string, count: number, installDays: number }} SettingRow */
/** @typedef {{ event: string, detail: string, count: number, installDays: number }} ShortcutRow */
/** @typedef {{ action: string, updateChannel: string, errorCode: string, count: number, installDays: number }} UpdateRow */
/** prevVersion이 빈 문자열이면 새로 설치한 경우다. @typedef {{ prevVersion: string, appVersion: string, count: number, installDays: number }} UpgradeRow */
/**
 * @typedef {object} FeatureAdoptions
 * @property {number} captureAnnotated
 * @property {number} captureMosaic
 * @property {number} captureScale1x
 * @property {number} captureMagnetOff
 * @property {number} drawKept
 * @property {number} drawShapeAuto
 * @property {number} drawSuggestAccepted
 * @property {number} drawSuggestRejected
 * @property {number} zoomToDraw
 * @property {number} zoomLocked
 * @property {number} zoomMinimapOn
 * @property {number} boardSwitchedTemplates
 * @property {number} boardReturnedToScreen
 * @property {number} boardAvgPages
 */
/** @typedef {{ event: string, category: EventCategory, toolId: string | null, count: number, installDays: number, lastSeenAt: string | null, observed: boolean }} EventCoverageRow */
/** @typedef {'ok' | 'stale' | 'error'} SectionStatus */
/** 그날(주 단위면 그 주) 사이트 이벤트가 하나도 없으면 값이 null(미관측). @typedef {{ date: string, pageviews: number | null, visits: number | null, downloadClicks: number | null, downloadVisits: number | null }} SiteDailyRow */
/** @typedef {{ key: string, count: number, visits: number }} SiteRow */
/** @typedef {{ source: string, medium: string, campaign: string, count: number, visits: number }} SiteCampaignRow */
/**
 * 안내 사이트 방문 지표. 앱 필터(버전·채널·OS·Arch)는 적용하지 않는다.
 * @typedef {object} SiteStats
 * @property {number} pageviews 페이지 조회 수
 * @property {number} visits 방문 수(브라우저 탭마다 새로 만드는 임시 ID의 고유 수)
 * @property {number} downloadClicks 내려받기 단추 클릭 수
 * @property {number} downloadVisits 내려받기 단추를 한 번 이상 누른 방문 수
 * @property {number | null} prevPageviews 이전 같은 길이 기간(같은 경과 시점까지)의 조회 수. 전체 기간은 비교 없음(null)
 * @property {number | null} prevVisits
 * @property {number} observedDays
 * @property {string | null} firstObservedDay
 * @property {SiteDailyRow[]} daily
 * @property {SiteRow[]} pages
 * @property {SiteRow[]} referrers
 * @property {SiteCampaignRow[]} campaigns
 * @property {SiteRow[]} devices
 * @property {SiteRow[]} downloadTargets
 * @property {SiteRow[]} downloadPlacements
 * @property {boolean} truncated
 */

/**
 * @typedef {object} AdminStatsSummary
 * @property {number} todayDau
 * @property {number} avgDau
 * @property {number} peakDau
 * @property {number} activeInstallDays
 * @property {number | null} prevAvgDau 전체 기간은 이전 기간이 없어 null(비교 없음)
 * @property {number} minutes
 * @property {number} sessions
 * @property {number} versionSeen
 * @property {number} errors
 * @property {number} events
 * @property {string | null} lastEvent
 * @property {number} appStarted
 * @property {number} appAutostart
 * @property {number} appActiveDays
 */

/** @typedef {{ key: string, count: number, installDays: number }} UpdateReasonRow */
/**
 * 업데이트 관측 집계(설치 실행·검증·실패 비율, 보류 사유, 재개 대기 시간, 미리 받기, Store 행동).
 * @typedef {object} UpdateMetrics
 * @property {number} launched
 * @property {number} launchedV2
 * @property {number} launchedLegacy
 * @property {number} verified
 * @property {number} failed
 * @property {number | null} verifiedRate
 * @property {number | null} failedRate
 * @property {number} prefetchReady
 * @property {{ reason: string, count: number, installDays: number }[]} deferReasons
 * @property {{ bucket: string, count: number, installDays: number }[]} resumeWaits
 * @property {{ action: string, count: number, installDays: number }[]} storeActions
 */
/**
 * @typedef {object} CoverageStats
 * @property {number} totalEvents
 * @property {number} v2Events
 * @property {number | null} pct
 * @property {number | null} legacyPct
 * @property {boolean} partial
 */
/** @typedef {{ key: 'fresh' | 'consecutive' | 'weekly' | 'monthly' | 'dormant' | 'long_dormant' | 'upgrade' | 'reset', count: number }} ReturnBreakdownRow */
/** @typedef {{ day: number, cohortSize: number | null, retained: number | null, rate: number | null }} RetentionRow */
/** @typedef {{ days: number, count: number }} FrequencyBucketRow */
/**
 * 집계 계약 v2 기반 고유 이용자·설치 기반·재방문·유지율·사용 빈도 지표.
 * @typedef {object} AudienceStats
 * @property {boolean} hasV2Data
 * @property {number | null} uniqueActive
 * @property {CoverageStats} coverage
 * @property {{ fresh: number, upgrade: number, reset: number }} origins
 * @property {number} clockSkewExcluded
 * @property {{ weekStart: string, uniqueActive: number | null, coverage: CoverageStats }} calendarWeek
 * @property {{ monthStart: string, uniqueActive: number | null, coverage: CoverageStats }} calendarMonth
 * @property {number | null} rolling7Unique
 * @property {{ todayActive: number, todayTotal: number, rolling28Unique: number | null, pct: number | null, coverage28: CoverageStats }} stickiness
 * @property {{ hasData: boolean, uniqueDevices: number | null, totalEvents: number, v2Events: number, coverage: CoverageStats, origins: { fresh: number, upgrade: number, reset: number }, calendarWeekUnique: number | null, calendarMonthUnique: number | null, rolling28Unique: number | null, todayAlive: number }} alive
 * @property {ReturnBreakdownRow[]} returnBreakdown
 * @property {RetentionRow[]} retention
 * @property {{ l7: FrequencyBucketRow[], l28: FrequencyBucketRow[], matureSampleCount: number, warmingSampleCount: number }} frequency
 */
/**
 * @typedef {object} AdminStatsCore
 * @property {AdminStatsInput['days']} days
 * @property {string} version
 * @property {AdminStatsInput['channel']} channel
 * @property {AdminStatsInput['os']} os
 * @property {AdminStatsInput['arch']} arch
 * @property {AdminStatsInput['environment']} environment
 * @property {string} from
 * @property {string} through
 * @property {number} dayCount 기간의 날짜 수(시작일 ~ 오늘 KST)
 * @property {'day' | 'week'} granularity 일별 그래프·표의 칸(92일을 넘으면 주)
 * @property {{ breakdown?: boolean, workflowDetails?: boolean, uxAndRelease?: boolean, site?: boolean, audience?: boolean }} [truncated]
 * @property {{ hourly: SectionStatus, workflowDetails: SectionStatus, uxAndRelease: SectionStatus, site: SectionStatus, audience: SectionStatus }} sections
 * @property {AdminStatsSummary} summary
 * @property {DailyRow[]} daily
 * @property {HourlyRow[]} hourly
 * @property {BreakdownRow[]} versions
 * @property {ChannelRow[]} channels
 * @property {BreakdownRow[]} tools
 * @property {number} observedToolsCount
 * @property {ErrorRow[]} errors
 * @property {ToolDetailRow[]} toolDetails
 * @property {CaptureFunnel} captureFunnel
 * @property {OnboardingStepRow[]} onboardingSteps
 * @property {SurfaceRow[]} uiSurfaces
 * @property {SettingRow[]} settingsActions
 * @property {ShortcutRow[]} shortcutActions
 * @property {UpdateRow[]} updateActions
 * @property {UpdateMetrics} updateMetrics
 * @property {UpgradeRow[]} versionUpgrades
 * @property {FeatureAdoptions | null} featureAdoptions
 * @property {EventCoverageRow[]} eventCoverage
 * @property {SiteStats | null} site 섹션 조회에 실패하면 null(0으로 바꾸지 않는다)
 * @property {AudienceStats | null} audience 섹션 조회에 실패하면 null(0으로 바꾸지 않는다)
 */

/** @typedef {SnapshotMeta & AdminStatsCore} AdminStatsData */

// ───────────────────────── 조회 조건 ─────────────────────────

/**
 * @param {string} version
 * @returns {boolean}
 */
export const isValidVersion = (version) =>
  /^\d{1,3}\.\d{1,3}\.\d{1,3}(?:-[a-zA-Z0-9.-]{1,20})?$/.test(version);

const ALLOWED_KEYS = new Set(['days', 'version', 'channel', 'os', 'arch', 'environment']);

/**
 * 조회 조건을 검사한다. 쿼리 문장에 그대로 들어가므로 허용 목록 밖의 값·키는 모두 거부한다.
 * @param {unknown} value
 * @returns {AdminStatsInput}
 */
export function parseAdminStatsInput(value) {
  if (!value || typeof value !== 'object' || Array.isArray(value)) {
    throw new Error('조회 조건을 확인해 주세요.');
  }
  const v = /** @type {Record<string, unknown>} */ (value);
  if (Object.keys(v).some((k) => !ALLOWED_KEYS.has(k))) {
    throw new Error('지원하지 않는 조회 조건입니다.');
  }
  const days = v.days ?? 7;
  const version = v.version ?? 'all';
  const channel = v.channel ?? 'all';
  const os = v.os ?? 'all';
  const arch = v.arch ?? 'all';
  const environment = v.environment ?? 'production';

  if (
    !PERIODS.includes(/** @type {any} */ (days)) ||
    typeof version !== 'string' ||
    (version !== 'all' && !isValidVersion(version)) ||
    !CHANNELS.includes(/** @type {any} */ (channel)) ||
    !OS_FILTERS.includes(/** @type {any} */ (os)) ||
    !ARCH_FILTERS.includes(/** @type {any} */ (arch)) ||
    !ENV_FILTERS.includes(/** @type {any} */ (environment))
  ) {
    throw new Error('지원하지 않는 조회 조건입니다.');
  }

  return {
    days: /** @type {AdminStatsInput['days']} */ (days),
    version,
    channel: /** @type {AdminStatsInput['channel']} */ (channel),
    os: /** @type {AdminStatsInput['os']} */ (os),
    arch: /** @type {AdminStatsInput['arch']} */ (arch),
    environment: /** @type {AdminStatsInput['environment']} */ (environment),
  };
}

const DAY_MS = 86400_000;

/** ISO 시각(ms) → 한국 날짜 YYYY-MM-DD @param {number} ms */
const kstDateOf = (ms) => new Date(ms + 9 * 3600_000).toISOString().slice(0, 10);
/** 한국 날짜 → 그날 KST 자정(ms) @param {string} ymd */
const kstMidnight = (ymd) => Date.parse(`${ymd}T00:00:00+09:00`);
/** 날짜 더하기(달력 날짜끼리 계산) @param {string} ymd @param {number} n */
const addDays = (ymd, n) => new Date(Date.parse(`${ymd}T00:00:00Z`) + n * DAY_MS).toISOString().slice(0, 10);
/** 그 날짜가 든 주의 월요일 @param {string} ymd */
const mondayOf = (ymd) => addDays(ymd, -((new Date(`${ymd}T00:00:00Z`).getUTCDay() + 6) % 7));

/**
 * KST 기준 기간 경계. 오늘(KST)을 마지막 날로 days일, 'all'이면 ALL_TIME_START_KST부터 오늘까지.
 * 전체 기간에는 '이전 기간'이 없어 previousFrom이 null이다.
 * @param {PeriodId} period
 * @param {Date} [now]
 * @returns {PeriodBounds}
 */
export function periodBounds(period, now = new Date()) {
  const kst = kstDateOf(now.getTime());
  const midnight = kstMidnight(kst);
  const until = new Date(midnight + DAY_MS).toISOString();
  if (period === 'all') {
    // 시계가 시작일보다 앞서 있어도 기간이 비거나 거꾸로 되지 않게 오늘 하루로 줄인다.
    const start = Math.min(kstMidnight(ALL_TIME_START_KST), midnight);
    return { from: new Date(start).toISOString(), through: kst, previousFrom: null, until };
  }
  const start = midnight - (period - 1) * DAY_MS;
  return {
    from: new Date(start).toISOString(),
    through: kst,
    previousFrom: new Date(start - period * DAY_MS).toISOString(),
    until,
  };
}

/**
 * 기간의 날짜 수(시작일 ~ 마지막 날, KST). 평균의 기간 길이·일별 칸 수에 쓴다.
 * @param {PeriodBounds} bounds
 * @returns {number}
 */
export function periodDayCount(bounds) {
  return Math.max(1, Math.round((Date.parse(bounds.until) - Date.parse(bounds.from)) / DAY_MS));
}

/**
 * 일별 그래프·표의 칸. DAILY_MAX_DAYS일 이하면 하루, 넘으면 KST 월요일 시작 주(ISO 주).
 * @param {PeriodBounds} bounds
 * @returns {TimeBuckets}
 */
export function timeBuckets(bounds) {
  const dayCount = periodDayCount(bounds);
  const firstDay = kstDateOf(Date.parse(bounds.from));
  if (dayCount <= DAILY_MAX_DAYS) {
    return { unit: 'day', dayCount, keys: Array.from({ length: dayCount }, (_, i) => addDays(firstDay, i)) };
  }
  /** @type {string[]} */
  const keys = [];
  for (let week = mondayOf(firstDay); week <= bounds.through; week = addDays(week, 7)) keys.push(week);
  return { unit: 'week', dayCount, keys };
}

// ───────────────────────── HogQL 빌더 ─────────────────────────
// 미수신 속성이나 String/Array/Bool이 섞인 속성을 그대로 비교(`properties.x = true`)하면
// NO_COMMON_TYPE 400 오류가 난다. 모든 표현식은 명시적 변환 + 널이 아닌 기본값을 쓴다.

const PROP_NAME_RE = /^[a-zA-Z_$][a-zA-Z0-9_]*$/;

/**
 * @param {string} prop
 * @returns {string}
 */
function assertProp(prop) {
  if (!PROP_NAME_RE.test(prop)) {
    throw new Error(`Invalid HogQL property name: ${prop}`);
  }
  return `properties.${prop}`;
}

/**
 * @param {string} value
 * @returns {string}
 */
function sqlString(value) {
  return `'${value.replaceAll('\\', '\\\\').replaceAll("'", "\\'")}'`;
}

/**
 * 문자열 속성(빈 문자열/NULL → fallback, 항상 널이 아닌 String).
 * @param {string} prop
 * @param {string} [fallback]
 * @returns {string}
 */
export function hogqlStr(prop, fallback = '') {
  const ref = assertProp(prop);
  return `coalesce(nullIf(toString(${ref}), ''), ${sqlString(fallback)})`;
}

/**
 * 불리언 속성(String 'true'/'false'와 Bool이 섞여도 안전하게 비교).
 * @param {string} prop
 * @returns {string}
 */
export function hogqlBool(prop) {
  const ref = assertProp(prop);
  return `coalesce(lower(toString(${ref})), '') = 'true'`;
}

/**
 * 수치 속성(파싱 실패/NULL → fallback).
 * @param {string} prop
 * @param {number} [fallback]
 * @returns {string}
 */
export function hogqlNum(prop, fallback = 0) {
  const ref = assertProp(prop);
  return `coalesce(toFloat64OrNull(toString(${ref})), ${Number.isFinite(fallback) ? fallback : 0})`;
}

/**
 * 정수 속성(없거나 정수 파싱 불가 → NULL). 옛 판(v1)과 새 판(v2)을 구분할 때 쓴다.
 * @param {string} prop
 * @returns {string}
 */
export function hogqlIntOrNull(prop) {
  const ref = assertProp(prop);
  return `toInt64OrNull(toString(${ref}))`;
}

/**
 * 배열 속성을 정렬한 CSV(['arrow','pen']과 ['pen','arrow']를 같게, 빈 배열/NULL → fallback).
 * @param {string} prop
 * @param {string} [fallback]
 * @returns {string}
 */
export function hogqlSortedArrayCsv(prop, fallback = 'none') {
  const ref = assertProp(prop);
  return `coalesce(nullIf(arrayStringConcat(arraySort(JSONExtract(coalesce(nullIf(toString(${ref}), ''), '[]'), 'Array(String)')), ','), ''), ${sqlString(fallback)})`;
}

// ───────────────────────── 쿼리 ─────────────────────────

const WORKFLOW_EVENTS = Object.freeze([
  'capture_completed',
  'capture_quick_completed',
  'capture_annot_used',
  'capture_color_picked',
  'capture_restored',
  'capture_toast_action',
  'draw_session_finished',
  'draw_exported',
  'draw_restored',
  'board_session_finished',
  'live_zoom_finished',
  'pin_created',
  'pin_action',
  'topmost_action',
  'timer_window_action',
  'timer_run_action',
  'record_started',
  'record_finished',
  'record_discarded',
  'record_recovered',
  'update_action',
]);

/**
 * 7개 섹션 HogQL 쿼리 문장을 만든다. input은 parseAdminStatsInput을 거친 값이어야 한다.
 * @param {AdminStatsInput} input
 * @param {Date} [now]
 * @returns {{ bounds: PeriodBounds, queries: AdminStatsQueries }}
 */
export function buildAdminStatsQueries(input, now = new Date()) {
  const bounds = periodBounds(input.days, now);
  const buckets = timeBuckets(bounds);
  const weekly = buckets.unit === 'week';
  /** @param {string} s */
  const date = (s) => `toDateTime('${s.slice(0, 19).replace('T', ' ')}', 'UTC')`;
  const queryNow = 'toDateTime(now())';
  const prodNoiseGuard =
    input.environment === 'production' ? ` AND ${hogqlStr('channel', 'unknown')} != 'win_exe'` : '';
  const timeBound = `timestamp < ${date(bounds.until)} AND timestamp <= ${queryNow}`;
  const envClause = `${hogqlStr('environment', 'unknown')} = '${input.environment}'`;
  const siteEventList = SITE_EVENTS.map((e) => `'${e}'`).join(', ');
  // 앱 지표: 안내 사이트 방문 이벤트는 전체 이벤트 수·최근 이벤트·커버리지에 섞이지 않도록 뺀다.
  const base = `${envClause}${prodNoiseGuard} AND event NOT IN (${siteEventList}) AND ${timeBound}`;

  const versionClause = input.version === 'all' ? '' : ` AND ${hogqlStr('app_version', '')} = '${input.version}'`;
  const channelClause =
    input.channel === 'all'
      ? ''
      : input.channel === 'win-nsis'
        ? ` AND ${hogqlStr('channel', 'unknown')} IN ('win-nsis', 'win-exe')`
        : ` AND ${hogqlStr('channel', 'unknown')} = '${input.channel}'`;
  const osClause = input.os === 'all' ? '' : ` AND ${hogqlStr('os', 'unknown')} = '${input.os}'`;
  const archClause =
    input.arch === 'all'
      ? ''
      : input.arch === 'x86_64'
        ? ` AND ${hogqlStr('arch', 'unknown')} IN ('x86_64', 'x64')`
        : ` AND ${hogqlStr('arch', 'unknown')} = '${input.arch}'`;

  const allFilterClause = `${versionClause}${channelClause}${osClause}${archClause}`;
  const withoutVersionClause = `${channelClause}${osClause}${archClause}`;
  const withoutPlatformClause = versionClause;

  const current = `timestamp >= ${date(bounds.from)}`;
  // 전체 기간에는 이전 기간이 없다: 비교 열은 자리만 지키고 조건을 항상 거짓으로 둔다(조립에서 null로 읽는다).
  const previous =
    bounds.previousFrom === null
      ? NO_PREVIOUS
      : `timestamp < ${date(bounds.from)} AND timestamp <= ${queryNow} - INTERVAL ${input.days} DAY`;
  /** 이전 기간 비교를 위해 기간 앞쪽까지 읽어야 하면 그 시작 조건 */
  const previousWindow = bounds.previousFrom === null ? null : `timestamp >= ${date(bounds.previousFrom)}`;
  const kstDate = `toDate(toTimeZone(timestamp, 'Asia/Seoul'))`;
  const kstDay = `toString(${kstDate})`;
  const kstHour = `toHour(toTimeZone(timestamp, 'Asia/Seoul'))`;
  const where = `${base} AND ${current}${allFilterClause}`;
  const workflowEventList = WORKFLOW_EVENTS.map((e) => `'${e}'`).join(', ');
  const normChannelExpr = `if(${hogqlStr('channel', 'unknown')} = 'win-exe', 'win-nsis', ${hogqlStr('channel', 'unknown')})`;
  const normArchExpr = `if(${hogqlStr('arch', 'unknown')} = 'x64', 'x86_64', ${hogqlStr('arch', 'unknown')})`;
  const rawUpdateChannelExpr = `coalesce(nullIf(toString(properties.update_channel), ''), ${hogqlStr('channel', 'unknown')})`;
  const normUpdateChannelExpr = `if(${rawUpdateChannelExpr} = 'win-exe', 'win-nsis', ${rawUpdateChannelExpr})`;

  const summary = `SELECT
    uniqExactIf(distinct_id, event = 'active_minute' AND ${current} AND ${kstDay} = '${bounds.through}'),
    uniqExactIf(tuple(${kstDay}, distinct_id), event = 'active_minute' AND ${current}),
    uniqExactIf(tuple(${kstDay}, distinct_id), event = 'active_minute' AND ${previous}),
    uniqExactIf(${kstDay}, event = 'active_minute' AND ${previous}),
    countIf(event = 'active_minute' AND ${current}),
    countIf(event = 'session_started' AND ${current}),
    countIf(event = 'app_version_seen' AND ${current}),
    countIf(event = 'app_error' AND ${current}),
    countIf(${current}),
    maxIf(timestamp, ${current}),
    countIf(event = 'app_started' AND ${current}),
    countIf(event = 'app_started' AND ${hogqlBool('autostart')} AND ${current}),
    uniqExactIf(tuple(${kstDay}, distinct_id), event = 'app_active' AND ${current})
    FROM events
    WHERE ${base}${allFilterClause} AND ${previousWindow ? `${previousWindow} AND (${current} OR event = 'active_minute')` : current}`;

  // 일별 행은 기간의 날짜 수만큼(주 단위면 주 수만큼) 나온다. 상한도 칸 수에 맞춰 잘리지 않게 한다.
  const daily = weekly
    ? `SELECT toString(toStartOfWeek(day_date, 1)) AS week_key,
    sum(day_dau),
    sum(day_minutes),
    sum(day_sessions),
    sum(day_started),
    sum(day_errors),
    sum(day_events),
    max(day_dau),
    countIf(day_dau > 0),
    count(),
    sum(day_alive)
    FROM (
      SELECT ${kstDate} AS day_date,
        uniqExactIf(distinct_id, event = 'active_minute') AS day_dau,
        countIf(event = 'active_minute') AS day_minutes,
        countIf(event = 'session_started') AS day_sessions,
        countIf(event = 'app_started') AS day_started,
        countIf(event = 'app_error') AS day_errors,
        count() AS day_events,
        uniqExactIf(distinct_id, event = 'app_alive') AS day_alive
        FROM events
        WHERE ${where}
        GROUP BY 1
    )
    GROUP BY 1
    ORDER BY 1
    LIMIT ${buckets.keys.length}`
    : `SELECT ${kstDay} AS day_key,
    uniqExactIf(distinct_id, event = 'active_minute'),
    countIf(event = 'active_minute'),
    countIf(event = 'session_started'),
    countIf(event = 'app_started'),
    countIf(event = 'app_error'),
    count(),
    uniqExactIf(distinct_id, event = 'app_alive')
    FROM events
    WHERE ${where}
    GROUP BY 1
    ORDER BY 1
    LIMIT ${buckets.keys.length}`;

  const breakdown = `SELECT kind, item_key, cnt, idays FROM (
    SELECT kind, item_key, cnt, idays FROM (
      SELECT 'ver' AS kind,
        ${hogqlStr('app_version', '미확인')} AS item_key,
        count() AS cnt,
        uniqExact(tuple(${kstDay}, distinct_id)) AS idays
        FROM events
        WHERE ${base} AND ${current}${withoutVersionClause} AND event = 'active_minute'
        GROUP BY 2
        ORDER BY cnt DESC
        LIMIT 100
    )
    UNION ALL
    SELECT kind, item_key, cnt, idays FROM (
      SELECT 'ch' AS kind,
        concat(${normChannelExpr}, ':', ${hogqlStr('os', 'unknown')}, ':', ${normArchExpr}) AS item_key,
        count() AS cnt,
        uniqExact(tuple(${kstDay}, distinct_id)) AS idays
        FROM events
        WHERE ${base} AND ${current}${withoutPlatformClause} AND event = 'active_minute'
        GROUP BY 2
        ORDER BY cnt DESC
        LIMIT 100
    )
    UNION ALL
    SELECT kind, item_key, cnt, idays FROM (
      SELECT 'tool' AS kind,
        ${hogqlStr('tool_id', 'unknown')} AS item_key,
        count() AS cnt,
        uniqExact(tuple(${kstDay}, distinct_id)) AS idays
        FROM events
        WHERE ${where} AND event = 'tool_active_minute'
        GROUP BY 2
        ORDER BY cnt DESC
        LIMIT 100
    )
    UNION ALL
    SELECT kind, item_key, cnt, idays FROM (
      SELECT 'err' AS kind,
        concat(${hogqlStr('area', 'general')}, ':', ${hogqlStr('code', 'unknown')}) AS item_key,
        count() AS cnt,
        uniqExact(tuple(${kstDay}, distinct_id)) AS idays
        FROM events
        WHERE ${where} AND event = 'app_error'
        GROUP BY 2
        ORDER BY cnt DESC
        LIMIT 100
    )
  ) LIMIT ${BREAKDOWN_LIMIT}`;

  const hourly = `SELECT ${kstHour},
    uniqExactIf(tuple(${kstDay}, distinct_id), event = 'active_minute'),
    countIf(event = 'active_minute'),
    countIf(event = 'session_started')
    FROM events
    WHERE ${where}
    GROUP BY 1
    ORDER BY 1
    LIMIT 24`;

  const workflowDetails = `SELECT
    multiIf(
      event IN ('capture_completed', 'capture_quick_completed', 'capture_annot_used', 'capture_color_picked', 'capture_restored'), 'capture',
      event = 'capture_toast_action', 'capture_toast',
      event IN ('draw_session_finished', 'draw_exported', 'draw_restored'), 'draw',
      event = 'board_session_finished', 'board',
      event = 'live_zoom_finished', 'live_zoom',
      event IN ('pin_created', 'pin_action'), 'pin',
      event = 'topmost_action', 'topmost',
      event IN ('timer_window_action', 'timer_run_action'), 'timer',
      event IN ('record_started', 'record_finished', 'record_discarded', 'record_recovered'), 'record',
      event = 'update_action', 'update',
      'other'
    ),
    multiIf(
      event = 'capture_completed', concat(
        ${hogqlStr('kind', 'region')}, ':',
        ${hogqlStr('output', 'unknown')}, ':',
        ${hogqlStr('format', 'png')},
        if(${hogqlBool('annotated')}, ':annot', ''),
        if(${hogqlBool('mosaic_used')}, ':mosaic', '')
      ),
      event = 'capture_quick_completed', concat(
        'quick:',
        ${hogqlStr('mode', 'smart')},
        if(${hogqlStr('fallback', 'none')} != 'none', concat(':', ${hogqlStr('fallback', 'none')}), ''),
        if(${hogqlBool('blocked')}, ':blocked', '')
      ),
      event = 'capture_annot_used', concat('annot:', ${hogqlSortedArrayCsv('tools', 'none')}),
      event = 'capture_color_picked', concat('color:', ${hogqlStr('action', 'copy_pixel')}, ':', ${hogqlStr('format', 'hex')}),
      event = 'capture_restored', 'restored',
      event = 'capture_toast_action', concat(
        ${hogqlStr('action', 'copy_last')},
        if(${hogqlBool('override_used')}, ':override', '')
      ),
      event = 'draw_session_finished', concat(
        ${hogqlStr('source', 'draw')},
        ':strokes=', ${hogqlStr('strokes_bucket', '0')},
        if(${hogqlBool('shape_corrected_auto')}, ':auto_shape', ''),
        if(${hogqlBool('shape_suggest_accepted')}, ':suggest_ok', ''),
        if(${hogqlBool('kept')}, ':kept', '')
      ),
      event = 'draw_exported', concat('export:', ${hogqlStr('action', 'copy')}),
      event = 'draw_restored', concat('restore:', ${hogqlStr('kind', 'hotkey')}),
      event = 'board_session_finished', concat(
        'tpl:', ${hogqlStr('template', 'white')},
        if(${hogqlBool('switched_templates')}, ':switched', '')
      ),
      event = 'live_zoom_finished', concat(
        'scale:', ${hogqlStr('max_scale_bucket', '1x')},
        if(${hogqlBool('zoom_draw_used')}, ':to_draw', ''),
        if(${hogqlBool('lock_used')}, ':locked', '')
      ),
      event = 'pin_created', concat(${hogqlStr('kind', 'image')}, ':', ${hogqlStr('theme', 'default')}),
      event = 'pin_action', concat('act:', ${hogqlStr('action', 'close')}),
      event = 'topmost_action', concat(${hogqlStr('action', 'pin')}, ':', ${hogqlStr('source', 'hotkey')}),
      event = 'timer_window_action', concat('win:', ${hogqlStr('action', 'open')}),
      event = 'timer_run_action', concat(${hogqlStr('mode', 'countdown')}, ':', ${hogqlStr('face', 'aperture')}, ':', ${hogqlStr('action', 'start')}),
      event = 'record_started', concat('started:', ${hogqlStr('target', 'region')}, ':', ${hogqlStr('quality', 'standard')}),
      event = 'record_finished', concat(${hogqlStr('duration_bucket', '0s')}, ':', ${hogqlStr('stop_reason', 'user')}),
      event = 'record_discarded', 'discarded',
      event = 'record_recovered', concat('recovered:', ${hogqlStr('action', 'restore')}),
      event = 'update_action', concat(
        ${hogqlStr('action', 'check')}, ':',
        ${normUpdateChannelExpr},
        if(${hogqlStr('error_code', '')} != '', concat(':', ${hogqlStr('error_code', '')}), '')
      ),
      'other'
    ),
    count(),
    uniqExact(tuple(${kstDay}, distinct_id))
    FROM events
    WHERE ${where} AND event IN (${workflowEventList})
    GROUP BY 1, 2
    ORDER BY 3 DESC
    LIMIT ${DETAIL_LIMIT}`;

  const uxAndRelease = `SELECT kind, item_key, cnt, idays, extra FROM (
    SELECT kind, item_key, cnt, idays, extra FROM (
      SELECT 'ev_cov' AS kind,
        event AS item_key,
        count() AS cnt,
        uniqExact(tuple(${kstDay}, distinct_id)) AS idays,
        toString(max(timestamp)) AS extra
        FROM events
        WHERE ${where}
        GROUP BY event
        ORDER BY cnt DESC
        LIMIT 80
    )
    UNION ALL
    SELECT kind, item_key, cnt, idays, extra FROM (
      SELECT 'onb' AS kind,
        ${hogqlStr('step', 'unknown')} AS item_key,
        count() AS cnt,
        uniqExact(tuple(${kstDay}, distinct_id)) AS idays,
        '' AS extra
        FROM events
        WHERE ${where} AND event = 'onboarding_step'
        GROUP BY 2
        ORDER BY cnt DESC
        LIMIT 30
    )
    UNION ALL
    SELECT kind, item_key, cnt, idays, extra FROM (
      SELECT 'surf' AS kind,
        ${hogqlStr('key', 'default')} AS item_key,
        count() AS cnt,
        uniqExact(tuple(${kstDay}, distinct_id)) AS idays,
        ${hogqlStr('surface', 'unknown')} AS extra
        FROM events
        WHERE ${where} AND event = 'ui_surface_opened'
        GROUP BY 2, 5
        ORDER BY cnt DESC
        LIMIT 60
    )
    UNION ALL
    SELECT kind, item_key, cnt, idays, extra FROM (
      SELECT 'set' AS kind,
        ${hogqlStr('setting_key', 'all')} AS item_key,
        count() AS cnt,
        uniqExact(tuple(${kstDay}, distinct_id)) AS idays,
        ${hogqlStr('action', 'updated')} AS extra
        FROM events
        WHERE ${where} AND event = 'settings_action'
        GROUP BY 2, 5
        ORDER BY cnt DESC
        LIMIT 80
    )
    UNION ALL
    SELECT kind, item_key, cnt, idays, extra FROM (
      SELECT 'key' AS kind,
        multiIf(
          event = 'shortcut_changed', concat('changed:', ${hogqlStr('kind', 'custom')}),
          event = 'hotkeys_paused_toggled', concat('paused:', if(${hogqlBool('enabled')}, 'on', 'off')),
          'pdf_exported'
        ) AS item_key,
        count() AS cnt,
        uniqExact(tuple(${kstDay}, distinct_id)) AS idays,
        event AS extra
        FROM events
        WHERE ${where} AND event IN ('shortcut_changed', 'hotkeys_paused_toggled', 'shortcut_pdf_exported')
        GROUP BY 2, 5
        ORDER BY cnt DESC
        LIMIT 30
    )
    UNION ALL
    SELECT kind, item_key, cnt, idays, extra FROM (
      SELECT 'upd' AS kind,
        ${hogqlStr('action', 'unknown')} AS item_key,
        count() AS cnt,
        uniqExact(tuple(${kstDay}, distinct_id)) AS idays,
        concat(
          ${normUpdateChannelExpr},
          ':',
          ${hogqlStr('error_code', '')}
        ) AS extra
        FROM events
        WHERE ${where} AND event = 'update_action'
        GROUP BY 2, 5
        ORDER BY cnt DESC
        LIMIT 80
    )
    UNION ALL
    SELECT kind, item_key, cnt, idays, extra FROM (
      SELECT 'upd_def' AS kind,
        ${hogqlStr('reason', 'unknown')} AS item_key,
        count() AS cnt,
        uniqExact(tuple(${kstDay}, distinct_id)) AS idays,
        ${normUpdateChannelExpr} AS extra
        FROM events
        WHERE ${where} AND event = 'update_action' AND ${hogqlStr('action', '')} = 'popup_deferred'
        GROUP BY 2, 5
        ORDER BY cnt DESC
        LIMIT 30
    )
    UNION ALL
    SELECT kind, item_key, cnt, idays, extra FROM (
      SELECT 'upd_res' AS kind,
        ${hogqlStr('waited_bucket', 'unknown')} AS item_key,
        count() AS cnt,
        uniqExact(tuple(${kstDay}, distinct_id)) AS idays,
        ${normUpdateChannelExpr} AS extra
        FROM events
        WHERE ${where} AND event = 'update_action' AND ${hogqlStr('action', '')} = 'popup_resumed'
        GROUP BY 2, 5
        ORDER BY cnt DESC
        LIMIT 30
    )
    UNION ALL
    SELECT kind, item_key, cnt, idays, extra FROM (
      SELECT 'upg' AS kind,
        ${hogqlStr('app_version', '미확인')} AS item_key,
        count() AS cnt,
        uniqExact(tuple(${kstDay}, distinct_id)) AS idays,
        ${hogqlStr('prev_version', '')} AS extra
        FROM events
        WHERE ${where} AND event = 'app_version_seen'
        GROUP BY 2, 5
        ORDER BY cnt DESC
        LIMIT 60
    )
    UNION ALL
    SELECT kind, item_key, cnt, idays, extra FROM (
      SELECT 'cap_f' AS kind,
        event AS item_key,
        count() AS cnt,
        uniqExact(tuple(${kstDay}, distinct_id)) AS idays,
        concat(
          ${hogqlStr('after_ms_bucket', '')},
          ':',
          if(${hogqlBool('had_annot')}, 'annot', 'plain')
        ) AS extra
        FROM events
        WHERE ${where} AND event IN ('capture_started', 'capture_completed', 'capture_cancelled', 'capture_restored')
        GROUP BY 2, 5
        ORDER BY cnt DESC
        LIMIT 40
    )
    UNION ALL
    SELECT kind, item_key, cnt, idays, extra FROM (
      SELECT 'attr' AS kind,
        'summary_flags' AS item_key,
        countIf(event = 'capture_completed' AND ${hogqlBool('annotated')}) AS cnt,
        countIf(event = 'capture_completed' AND ${hogqlBool('mosaic_used')}) AS idays,
        concat(
          toString(countIf(event = 'capture_completed' AND ${hogqlBool('scale_1x')})), ',',
          toString(countIf(event = 'capture_completed' AND ${hogqlBool('magnet_off')})), ',',
          toString(countIf(event = 'draw_session_finished' AND ${hogqlBool('kept')})), ',',
          toString(countIf(event = 'draw_session_finished' AND ${hogqlBool('shape_corrected_auto')})), ',',
          toString(countIf(event = 'draw_session_finished' AND ${hogqlBool('shape_suggest_accepted')})), ',',
          toString(countIf(event = 'draw_session_finished' AND ${hogqlBool('shape_suggest_rejected')})), ',',
          toString(countIf(event = 'live_zoom_finished' AND ${hogqlBool('zoom_draw_used')})), ',',
          toString(countIf(event = 'live_zoom_finished' AND ${hogqlBool('lock_used')})), ',',
          toString(countIf(event = 'live_zoom_finished' AND ${hogqlBool('minimap_on')})), ',',
          toString(countIf(event = 'board_session_finished' AND ${hogqlBool('switched_templates')})), ',',
          toString(countIf(event = 'board_session_finished' AND ${hogqlBool('returned_to_screen')})), ',',
          toString(if(countIf(event = 'board_session_finished') > 0, round(avgIf(${hogqlNum('pages_count', 1)}, event = 'board_session_finished'), 1), 0))
        ) AS extra
        FROM events
        WHERE ${where} AND event IN ('capture_completed', 'draw_session_finished', 'live_zoom_finished', 'board_session_finished')
    )
  ) LIMIT ${UX_RELEASE_LIMIT}`;

  // 안내 사이트 방문 — 앱 필터(버전·채널·OS·Arch)는 의미가 없어 적용하지 않고 환경·기간·KST만 맞춘다.
  // 방문(visits)은 브라우저 탭마다 새로 만드는 임시 ID(distinct_id)의 고유 수다.
  const siteBase = `event IN (${siteEventList}) AND ${envClause} AND ${timeBound}`;
  const siteWhere = `${siteBase} AND ${current}`;
  const isView = `event = 'site_pageview'`;
  const isClick = `event = 'site_download_click'`;
  /** @param {string} kind @param {string} keyExpr @param {string} filter @param {number} limit @param {string} [extraExpr] */
  const siteRows = (kind, keyExpr, filter, limit, extraExpr = `''`) => `
    SELECT kind, item_key, cnt, visits, extra FROM (
      SELECT '${kind}' AS kind,
        ${keyExpr} AS item_key,
        count() AS cnt,
        uniqExact(distinct_id) AS visits,
        ${extraExpr} AS extra
        FROM events
        WHERE ${siteWhere} AND ${filter}
        GROUP BY 2, 5
        ORDER BY cnt DESC
        LIMIT ${limit}
    )`;

  const site = `SELECT kind, item_key, cnt, visits, extra FROM (
    SELECT kind, item_key, cnt, visits, extra FROM (
      SELECT 'sum' AS kind,
        '' AS item_key,
        countIf(${isView} AND ${current}) AS cnt,
        uniqExactIf(distinct_id, ${isView} AND ${current}) AS visits,
        concat(
          toString(countIf(${isClick} AND ${current})), ',',
          toString(uniqExactIf(distinct_id, ${isClick} AND ${current})), ',',
          toString(countIf(${isView} AND ${previous})), ',',
          toString(uniqExactIf(distinct_id, ${isView} AND ${previous}))
        ) AS extra
        FROM events
        WHERE ${siteBase} AND ${previousWindow ?? current}
    )
    UNION ALL
    SELECT kind, item_key, cnt, visits, extra FROM (
      SELECT 'day' AS kind,
        ${weekly ? `toString(toStartOfWeek(${kstDate}, 1))` : kstDay} AS item_key,
        countIf(${isView}) AS cnt,
        uniqExactIf(distinct_id, ${isView}) AS visits,
        concat(toString(countIf(${isClick})), ',', toString(uniqExactIf(distinct_id, ${isClick}))${
          // 주 단위면 그 주에 기록이 있던 날 수와 첫 기록일을 덧붙인다(관측 일수·첫 수집일을 날짜로 맞추려고)
          weekly ? `, ',', toString(uniqExact(${kstDate})), ',', toString(min(${kstDate}))` : ''
        }) AS extra
        FROM events
        WHERE ${siteWhere}
        GROUP BY 2
        ORDER BY 2
        LIMIT ${buckets.keys.length}
    )
    UNION ALL${siteRows('page', hogqlStr('path', '/'), isView, 60)}
    UNION ALL${siteRows('ref', hogqlStr('referrer_host', 'direct'), isView, 40)}
    UNION ALL${siteRows(
      'utm',
      hogqlStr('utm_source', ''),
      `${isView} AND ${hogqlStr('utm_source', '')} != ''`,
      40,
      `concat(${hogqlStr('utm_medium', '')}, '|', ${hogqlStr('utm_campaign', '')})`,
    )}
    UNION ALL${siteRows('dev', hogqlStr('device', 'unknown'), isView, 10)}
    UNION ALL${siteRows('dl', hogqlStr('target', 'unknown'), isClick, 20)}
    UNION ALL${siteRows('dlp', hogqlStr('placement', 'other'), isClick, 20)}
  ) LIMIT ${siteRowLimit(buckets.keys.length)}`;

  // 고유 이용자·설치 기반·재방문·유지율·L7/L28 분포(집계 계약 v2)
  const fromYmd = kstDateOf(Date.parse(bounds.from));
  const throughYmd = bounds.through;
  const weekStartYmd = mondayOf(throughYmd);
  const monthStartYmd = `${throughYmd.slice(0, 8)}01`;
  const rolling28StartYmd = addDays(throughYmd, -27);
  const rolling7StartYmd = addDays(throughYmd, -6);
  const scanStartYmd = [fromYmd, weekStartYmd, monthStartYmd, rolling28StartYmd].reduce((min, d) => (d < min ? d : min));
  const scanStartIso = new Date(kstMidnight(scanStartYmd)).toISOString();
  const audienceWhere = `${base}${allFilterClause} AND timestamp >= ${date(scanStartIso)} AND event IN ('app_active', 'app_alive')`;

  const gActive = hogqlIntOrNull('prev_active_gap');
  const gAlive = hogqlIntOrNull('prev_alive_gap');
  const originActive = hogqlStr('history_origin', 'unknown');
  const originAlive = hogqlStr('alive_origin', 'unknown');
  const ad7Expr = hogqlIntOrNull('active_days_7');
  const ad28Expr = hogqlIntOrNull('active_days_28');
  const hdExpr = hogqlIntOrNull('history_days');
  const milestoneExpr = hogqlIntOrNull('age_milestone');

  /** @param {'app_active' | 'app_alive'} ev @param {string} gapExpr @param {string} startYmd @param {string} endYmd */
  const uniqueWindowExpr = (ev, gapExpr, startYmd, endYmd) =>
    `countIf(event = '${ev}' AND ${gapExpr} IS NOT NULL AND ${gapExpr} >= 0 AND ${kstDate} BETWEEN toDate('${startYmd}') AND toDate('${endYmd}') AND (${gapExpr} = 0 OR ${gapExpr} > dateDiff('day', toDate('${startYmd}'), ${kstDate})))`;
  /** @param {'app_active' | 'app_alive'} ev @param {string} gapExpr */
  const uniqueAllExpr = (ev, gapExpr) =>
    `countIf(event = '${ev}' AND ${gapExpr} = 0 AND ${kstDate} BETWEEN toDate('${fromYmd}') AND toDate('${throughYmd}'))`;

  const periodUniqueActiveExpr =
    input.days === 'all'
      ? uniqueAllExpr('app_active', gActive)
      : uniqueWindowExpr('app_active', gActive, fromYmd, throughYmd);
  const periodUniqueAliveExpr =
    input.days === 'all'
      ? uniqueAllExpr('app_alive', gAlive)
      : uniqueWindowExpr('app_alive', gAlive, fromYmd, throughYmd);

  const inPeriodActive = `event = 'app_active' AND ${kstDate} BETWEEN toDate('${fromYmd}') AND toDate('${throughYmd}')`;
  const inPeriodAlive = `event = 'app_alive' AND ${kstDate} BETWEEN toDate('${fromYmd}') AND toDate('${throughYmd}')`;

  const dnParts = [1, 2, 3, 7, 14, 30].map((n) => {
    const cohortEnd = addDays(throughYmd, -n);
    const retStart = addDays(fromYmd, n);
    if (fromYmd > cohortEnd) return `'${n}:0:0'`;
    const cohortSql = `toString(countIf(event = 'app_active' AND ${gActive} = 0 AND ${originActive} = 'fresh' AND ${kstDate} BETWEEN toDate('${fromYmd}') AND toDate('${cohortEnd}')))`;
    const retSql = `toString(countIf(event = 'app_active' AND ${milestoneExpr} = ${n} AND ${kstDate} BETWEEN toDate('${retStart}') AND toDate('${throughYmd}')))`;
    return `'${n}:', ${cohortSql}, ':', ${retSql}`;
  });

  const audience = `SELECT kind, item_key, cnt, extra FROM (
    SELECT kind, item_key, cnt, extra FROM (
      SELECT 'act_sum' AS kind,
        '' AS item_key,
        countIf(${inPeriodActive}) AS cnt,
        concat(
          toString(countIf(${inPeriodActive} AND ${gActive} IS NOT NULL)), ',',
          toString(${periodUniqueActiveExpr}), ',',
          toString(countIf(${inPeriodActive} AND ${gActive} = 0 AND ${originActive} = 'fresh')), ',',
          toString(countIf(${inPeriodActive} AND ${gActive} = 0 AND ${originActive} = 'upgrade')), ',',
          toString(countIf(${inPeriodActive} AND ${gActive} = 0 AND ${originActive} = 'reset')), ',',
          toString(countIf(${inPeriodActive} AND ${gActive} = -1)), ',',
          toString(${uniqueWindowExpr('app_active', gActive, weekStartYmd, throughYmd)}), ',',
          toString(countIf(event = 'app_active' AND ${kstDate} BETWEEN toDate('${weekStartYmd}') AND toDate('${throughYmd}'))), ',',
          toString(countIf(event = 'app_active' AND ${kstDate} BETWEEN toDate('${weekStartYmd}') AND toDate('${throughYmd}') AND ${gActive} IS NOT NULL)), ',',
          toString(${uniqueWindowExpr('app_active', gActive, monthStartYmd, throughYmd)}), ',',
          toString(countIf(event = 'app_active' AND ${kstDate} BETWEEN toDate('${monthStartYmd}') AND toDate('${throughYmd}'))), ',',
          toString(countIf(event = 'app_active' AND ${kstDate} BETWEEN toDate('${monthStartYmd}') AND toDate('${throughYmd}') AND ${gActive} IS NOT NULL)), ',',
          toString(${uniqueWindowExpr('app_active', gActive, rolling28StartYmd, throughYmd)}), ',',
          toString(countIf(event = 'app_active' AND ${kstDate} BETWEEN toDate('${rolling28StartYmd}') AND toDate('${throughYmd}'))), ',',
          toString(countIf(event = 'app_active' AND ${kstDate} BETWEEN toDate('${rolling28StartYmd}') AND toDate('${throughYmd}') AND ${gActive} IS NOT NULL)), ',',
          toString(countIf(event = 'app_active' AND ${kstDate} = toDate('${throughYmd}') AND ${gActive} IS NOT NULL AND ${gActive} >= 0)), ',',
          toString(countIf(event = 'app_active' AND ${kstDate} = toDate('${throughYmd}'))), ',',
          toString(${uniqueWindowExpr('app_active', gActive, rolling7StartYmd, throughYmd)})
        ) AS extra
        FROM events
        WHERE ${audienceWhere}
    )
    UNION ALL
    SELECT kind, item_key, cnt, extra FROM (
      SELECT 'ret_gap' AS kind,
        multiIf(
          ${gActive} = 0 AND ${originActive} = 'fresh', 'fresh',
          ${gActive} = 0 AND ${originActive} = 'upgrade', 'upgrade',
          ${gActive} = 0 AND ${originActive} = 'reset', 'reset',
          ${gActive} = 1, 'consecutive',
          ${gActive} BETWEEN 2 AND 7, 'weekly',
          ${gActive} BETWEEN 8 AND 30, 'monthly',
          ${gActive} BETWEEN 31 AND 90, 'dormant',
          'long_dormant'
        ) AS item_key,
        count() AS cnt,
        '' AS extra
        FROM events
        WHERE ${audienceWhere} AND ${inPeriodActive} AND ${gActive} IS NOT NULL AND ${gActive} >= 0
        GROUP BY 2
        LIMIT 10
    )
    UNION ALL
    SELECT kind, item_key, cnt, extra FROM (
      SELECT 'alive_sum' AS kind,
        '' AS item_key,
        countIf(${inPeriodAlive}) AS cnt,
        concat(
          toString(countIf(${inPeriodAlive} AND ${gAlive} IS NOT NULL)), ',',
          toString(${periodUniqueAliveExpr}), ',',
          toString(countIf(${inPeriodAlive} AND ${gAlive} = 0 AND ${originAlive} = 'fresh')), ',',
          toString(countIf(${inPeriodAlive} AND ${gAlive} = 0 AND ${originAlive} = 'upgrade')), ',',
          toString(countIf(${inPeriodAlive} AND ${gAlive} = 0 AND ${originAlive} = 'reset')), ',',
          toString(${uniqueWindowExpr('app_alive', gAlive, weekStartYmd, throughYmd)}), ',',
          toString(${uniqueWindowExpr('app_alive', gAlive, monthStartYmd, throughYmd)}), ',',
          toString(${uniqueWindowExpr('app_alive', gAlive, rolling28StartYmd, throughYmd)}), ',',
          toString(countIf(event = 'app_alive' AND ${kstDate} = toDate('${throughYmd}') AND ${gAlive} IS NOT NULL AND ${gAlive} >= 0))
        ) AS extra
        FROM events
        WHERE ${audienceWhere}
    )
    UNION ALL
    SELECT kind, item_key, cnt, extra FROM (
      SELECT 'dn_ret' AS kind,
        '' AS item_key,
        toUInt64(0) AS cnt,
        concat(${dnParts.join(", '|', ")}) AS extra
        FROM events
        WHERE ${audienceWhere} AND ${inPeriodActive}
    )
    UNION ALL
    SELECT kind, item_key, cnt, extra FROM (
      SELECT 'l7' AS kind,
        toString(${ad7Expr}) AS item_key,
        count() AS cnt,
        '' AS extra
        FROM events
        WHERE ${audienceWhere} AND ${inPeriodActive} AND ${hdExpr} = 28 AND ${ad7Expr} BETWEEN 1 AND 7
        GROUP BY 2
        LIMIT 7
    )
    UNION ALL
    SELECT kind, item_key, cnt, extra FROM (
      SELECT 'l28' AS kind,
        toString(${ad28Expr}) AS item_key,
        count() AS cnt,
        '' AS extra
        FROM events
        WHERE ${audienceWhere} AND ${inPeriodActive} AND ${hdExpr} = 28 AND ${ad28Expr} BETWEEN 1 AND 28
        GROUP BY 2
        LIMIT 28
    )
    UNION ALL
    SELECT kind, item_key, cnt, extra FROM (
      SELECT 'l_meta' AS kind,
        '' AS item_key,
        countIf(${hdExpr} = 28) AS cnt,
        toString(countIf(${hdExpr} IS NOT NULL AND ${hdExpr} < 28)) AS extra
        FROM events
        WHERE ${audienceWhere} AND ${inPeriodActive}
    )
  ) LIMIT ${AUDIENCE_LIMIT}`;

  return {
    bounds,
    queries: {
      summary,
      daily,
      breakdown,
      hourly,
      workflowDetails,
      uxAndRelease,
      site,
      audience,
    },
  };
}

/**
 * 쿼리 응답이 완결됐는지(오류·미완료·다음 쪽 없음, results가 행 배열인지).
 * @param {unknown} result
 * @returns {boolean}
 */
export function isCompleteQueryResult(result) {
  if (!result || typeof result !== 'object') return false;
  const r = /** @type {{ error?: unknown, query_status?: { error?: unknown, complete?: boolean } | null, hasMore?: boolean, results?: unknown }} */ (result);
  return (
    !r.error &&
    !r.query_status?.error &&
    r.query_status?.complete !== false &&
    r.hasMore !== true &&
    Array.isArray(r.results) &&
    r.results.every((row) => Array.isArray(row))
  );
}

// ───────────────────────── 조립 ─────────────────────────

/**
 * 집계 값 하나를 0 이상의 유한한 수로. 아니면 응답 형식 오류.
 * @param {unknown} value
 * @returns {number}
 */
export function numeric(value) {
  const n = Number(value);
  if (value === null || value === undefined || !Number.isFinite(n) || n < 0) {
    throw new Error('집계 응답 형식이 올바르지 않습니다.');
  }
  return n;
}

/**
 * 일별 행을 기간의 모든 날짜로 채운다. 관측 안 된 날의 dau·minutes·sessions는 null.
 * @param {string} from
 * @param {number} days
 * @param {unknown[][]} rows
 * @returns {DailyRow[]}
 */
export function fillDays(from, days, rows) {
  const map = new Map(rows.map((row) => [String(row[0]), row]));
  return Array.from({ length: days }, (_, i) => {
    const date = new Date(new Date(from).getTime() + i * 86400_000 + 9 * 3600_000).toISOString().slice(0, 10);
    const r = map.get(date);
    return {
      date,
      dau: r ? numeric(r[1]) : null,
      minutes: r ? numeric(r[2]) : null,
      sessions: r ? numeric(r[3]) : null,
      appStarted: r ? numeric(r[4]) : 0,
      errors: r ? numeric(r[5]) : 0,
      events: r ? numeric(r[6]) : 0,
      alive: r && r.length >= 8 ? numeric(r[7]) : null,
    };
  });
}

/**
 * 주 단위 행을 기간의 모든 주로 채운다.
 * 행: [주 시작(월), 설치·일, 활동 분, 세션, 앱 실행, 오류, 이벤트, 최고 DAU, 활동한 날 수, 기록 있는 날 수].
 * dau는 그 주에 활동이 있었던 날의 평균(일평균 DAU와 같은 정의), 기록이 없는 주는 null.
 * @param {string[]} keys 주 시작 날짜(KST 월요일)
 * @param {string} from 기간 시작(ISO, KST 자정)
 * @param {string} through 기간 마지막 날(KST)
 * @param {unknown[][]} rows
 * @returns {DailyRow[]}
 */
export function fillWeeks(keys, from, through, rows) {
  const map = new Map(rows.map((row) => [String(row[0]), row]));
  const firstDay = kstDateOf(Date.parse(from));
  return keys.map((date) => {
    const start = date < firstDay ? firstDay : date;
    const weekEnd = addDays(date, 6);
    const end = weekEnd > through ? through : weekEnd;
    const days = Math.round((Date.parse(`${end}T00:00:00Z`) - Date.parse(`${start}T00:00:00Z`)) / DAY_MS) + 1;
    const r = map.get(date);
    if (!r) {
      return { date, dau: null, minutes: null, sessions: null, appStarted: 0, errors: 0, events: 0, installDays: 0, peakDau: null, activeDays: 0, eventDays: 0, days };
    }
    if (r.length < 10) throw new Error('주별 집계 행 형식이 올바르지 않습니다.');
    const installDays = numeric(r[1]);
    const activeDays = numeric(r[8]);
    return {
      date,
      dau: activeDays > 0 ? Math.round((installDays / activeDays) * 10) / 10 : 0,
      minutes: numeric(r[2]),
      sessions: numeric(r[3]),
      appStarted: numeric(r[4]),
      errors: numeric(r[5]),
      events: numeric(r[6]),
      alive: r.length >= 11 ? numeric(r[10]) : null,
      installDays,
      peakDau: numeric(r[7]),
      activeDays,
      eventDays: numeric(r[9]),
      days,
    };
  });
}

/**
 * 기간 안에서 이벤트 기록이 하나도 없는 날 수(주 단위면 날짜로 환산).
 * @param {{ granularity?: 'day' | 'week', dayCount?: number, daily: DailyRow[] }} data
 * @returns {number}
 */
export function missingDayCount(data) {
  if (data.granularity === 'week') {
    const recorded = data.daily.reduce((n, w) => n + (w.eventDays ?? 0), 0);
    return Math.max(0, (data.dayCount ?? 0) - recorded);
  }
  return data.daily.filter((d) => !d.events).length;
}

/**
 * 시간대 행을 0~23시로 채운다(섹션 실패 시 모두 0).
 * @param {unknown[][] | null} rows
 * @returns {HourlyRow[]}
 */
export function fillHours(rows) {
  /** @type {Map<number, unknown[]>} */
  const map = new Map();
  if (rows) {
    for (const row of rows) {
      const h = Math.trunc(Number(row[0]));
      if (Number.isFinite(h) && h >= 0 && h <= 23) map.set(h, row);
    }
  }
  return Array.from({ length: 24 }, (_, hour) => {
    const r = map.get(hour);
    return {
      hour,
      installDays: r ? numeric(r[1]) : 0,
      minutes: r ? numeric(r[2]) : 0,
      sessions: r ? numeric(r[3]) : 0,
    };
  });
}

/**
 * @param {{ minutes: number, installDays: number, key: string }} a
 * @param {{ minutes: number, installDays: number, key: string }} b
 */
const byMinutesThenInstallDays = (a, b) =>
  b.minutes - a.minutes || b.installDays - a.installDays || (a.key < b.key ? -1 : a.key > b.key ? 1 : 0);

/**
 * breakdown 섹션(ver·ch·tool·err)을 나눈다. 12대 도구는 관측이 없어도 0분으로 채운다.
 * @param {unknown[][]} rows
 */
export function splitBreakdown(rows) {
  const truncated = rows.length >= BREAKDOWN_LIMIT;
  /** @type {BreakdownRow[]} */
  const versions = [];
  /** @type {ChannelRow[]} */
  const channels = [];
  /** @type {Map<string, BreakdownRow>} */
  const rawToolMap = new Map();
  /** @type {ErrorRow[]} */
  const errors = [];

  for (const row of rows) {
    if (!Array.isArray(row) || row.length < 4) {
      throw new Error('통합 집계 행 형식이 올바르지 않습니다.');
    }
    const kind = String(row[0]);
    const key = String(row[1]);
    const count = numeric(row[2]);
    const installDays = numeric(row[3]);

    if (kind === 'ver') {
      versions.push({ key, minutes: count, installDays });
    } else if (kind === 'ch') {
      const parts = key.split(':');
      const rawCh = parts[0] || 'unknown';
      const channel = rawCh === 'win-exe' ? 'win-nsis' : rawCh;
      const os = parts[1] || 'unknown';
      const rawArch = parts[2] || 'unknown';
      const arch = rawArch === 'x64' ? 'x86_64' : rawArch;
      const existing = channels.find((c) => c.channel === channel && c.os === os && c.arch === arch);
      if (existing) {
        existing.minutes += count;
        existing.installDays += installDays;
      } else {
        channels.push({ key: `${channel}:${os}:${arch}`, channel, os, arch, minutes: count, installDays });
      }
    } else if (kind === 'tool') {
      rawToolMap.set(key, { key, minutes: count, installDays });
    } else if (kind === 'err') {
      errors.push({ code: key, count, installDays });
    }
  }

  // 12대 도구 목록 기준으로 미관측 도구도 0분으로 보완(관측 도구 수는 따로 돌려준다)
  const observedToolsCount = TOOL_IDS.filter((id) => (rawToolMap.get(id)?.minutes ?? 0) > 0).length;
  const mergedTools = TOOL_IDS.map((id) => rawToolMap.get(id) ?? { key: id, minutes: 0, installDays: 0 });
  for (const [key, item] of rawToolMap) {
    if (!TOOL_IDS.includes(key)) {
      mergedTools.push(item);
    }
  }

  return {
    truncated,
    versions: versions.sort(byMinutesThenInstallDays).slice(0, 100),
    channels: channels.sort(byMinutesThenInstallDays).slice(0, 100),
    tools: mergedTools.sort(byMinutesThenInstallDays).slice(0, 50),
    observedToolsCount,
    errors: errors.sort((a, b) => b.count - a.count || (a.code < b.code ? -1 : a.code > b.code ? 1 : 0)).slice(0, 50),
  };
}

/**
 * workflowDetails 섹션 행을 정리한다(섹션 실패 시 빈 목록).
 * @param {unknown[][] | null} rows
 * @returns {{ truncated: boolean, rows: ToolDetailRow[] }}
 */
export function splitToolDetails(rows) {
  if (!rows) return { truncated: false, rows: [] };
  const truncated = rows.length >= DETAIL_LIMIT;
  /** @type {ToolDetailRow[]} */
  const details = [];
  for (const row of rows) {
    if (!Array.isArray(row) || row.length < 4) {
      throw new Error('도구 세부 집계 행 형식이 올바르지 않습니다.');
    }
    const category = String(row[0]);
    const metric = String(row[1]);
    if (!category || !metric) continue;
    details.push({
      category,
      metric,
      count: numeric(row[2]),
      installDays: numeric(row[3]),
    });
  }
  return {
    truncated,
    rows: details.sort((a, b) => b.count - a.count || (a.metric < b.metric ? -1 : a.metric > b.metric ? 1 : 0)),
  };
}

const ONBOARDING_ORDER = ['welcome', 'capture', 'tools', 'teach', 'shortcuts', 'ready', 'practice_capture', 'completed'];
const WAITED_BUCKET_ORDER = ['lt1m', '1_10m', '10_60m', '1_6h', '6hp'];
const STORE_UPDATE_ACTIONS = [
  'store_update_available',
  'store_install_started',
  'store_install_succeeded',
  'store_install_failed',
  'store_opened',
];

/**
 * uxAndRelease 섹션 행을 종류별로 나눈다(섹션 실패 시 빈 목록, 이벤트 커버리지는 36종 모두 미관측).
 * @param {unknown[][] | null} rows
 */
export function splitUxAndRelease(rows) {
  /** @type {Map<string, { count: number, installDays: number, lastSeenAt: string | null }>} */
  const observedMap = new Map();
  /** @type {OnboardingStepRow[]} */
  const onboardingSteps = [];
  /** @type {SurfaceRow[]} */
  const uiSurfaces = [];
  /** @type {SettingRow[]} */
  const settingsActions = [];
  /** @type {ShortcutRow[]} */
  const shortcutActions = [];
  /** @type {UpdateRow[]} */
  const updateActions = [];
  /** @type {UpgradeRow[]} */
  const versionUpgrades = [];
  /** @type {Map<string, { count: number, installDays: number }>} */
  const deferMap = new Map();
  /** @type {Map<string, { count: number, installDays: number }>} */
  const resumeMap = new Map();
  /** @type {Map<string, { count: number, installDays: number }>} */
  const storeActionMap = new Map();
  let launchedV2 = 0;
  let launchedLegacy = 0;
  let verified = 0;
  let failed = 0;
  let prefetchReady = 0;

  /** @type {CaptureFunnel} */
  const captureFunnel = {
    started: 0,
    completed: 0,
    cancelled: 0,
    restored: 0,
    cancelBuckets: [],
  };
  /** @type {FeatureAdoptions | null} */
  let featureAdoptions = null;

  const truncated = !!rows && rows.length >= UX_RELEASE_LIMIT;

  if (rows) {
    for (const row of rows) {
      if (!Array.isArray(row) || row.length < 5) continue;
      const kind = String(row[0]);
      const itemKey = String(row[1]);
      const cnt = numeric(row[2]);
      const idays = numeric(row[3]);
      const extra = String(row[4] ?? '');

      if (kind === 'ev_cov') {
        observedMap.set(itemKey, { count: cnt, installDays: idays, lastSeenAt: extra || null });
      } else if (kind === 'onb') {
        onboardingSteps.push({ step: itemKey, count: cnt, installDays: idays });
      } else if (kind === 'surf') {
        uiSurfaces.push({ surface: extra || 'unknown', key: itemKey, count: cnt, installDays: idays });
      } else if (kind === 'set') {
        settingsActions.push({ action: extra || 'updated', settingKey: itemKey, count: cnt, installDays: idays });
      } else if (kind === 'key') {
        shortcutActions.push({ event: extra || 'shortcut_changed', detail: itemKey, count: cnt, installDays: idays });
      } else if (kind === 'upd') {
        const idx = extra.indexOf(':');
        const rawChannel = idx >= 0 ? extra.slice(0, idx) : extra;
        const updateChannel = rawChannel === 'win-exe' ? 'win-nsis' : rawChannel || 'unknown';
        const errorCode = idx >= 0 ? extra.slice(idx + 1) : '';

        if (itemKey === 'install_launched') launchedV2 += cnt;
        else if (itemKey === 'install_succeeded') launchedLegacy += cnt;
        else if (itemKey === 'install_verified') verified += cnt;
        else if (itemKey === 'install_failed') failed += cnt;
        else if (itemKey === 'prefetch_ready') prefetchReady += cnt;
        else if (STORE_UPDATE_ACTIONS.includes(itemKey)) {
          const prev = storeActionMap.get(itemKey) ?? { count: 0, installDays: 0 };
          prev.count += cnt;
          prev.installDays += idays;
          storeActionMap.set(itemKey, prev);
        }

        // 옛 install_succeeded는 install_launched와 같은 뜻이므로 퍼널·표에서 합쳐 보여 준다.
        const normAction = itemKey === 'install_succeeded' ? 'install_launched' : itemKey;
        const existing = updateActions.find(
          (u) => u.action === normAction && u.updateChannel === updateChannel && u.errorCode === errorCode,
        );
        if (existing) {
          existing.count += cnt;
          existing.installDays += idays;
        } else {
          updateActions.push({
            action: normAction,
            updateChannel,
            errorCode,
            count: cnt,
            installDays: idays,
          });
        }
      } else if (kind === 'upd_def') {
        const prev = deferMap.get(itemKey) ?? { count: 0, installDays: 0 };
        prev.count += cnt;
        prev.installDays += idays;
        deferMap.set(itemKey, prev);
      } else if (kind === 'upd_res') {
        const prev = resumeMap.get(itemKey) ?? { count: 0, installDays: 0 };
        prev.count += cnt;
        prev.installDays += idays;
        resumeMap.set(itemKey, prev);
      } else if (kind === 'upg') {
        // 이전 버전이 비어 있으면 새로 설치한 경우 — 표시 글자는 UI가 붙인다.
        versionUpgrades.push({
          prevVersion: extra,
          appVersion: itemKey,
          count: cnt,
          installDays: idays,
        });
      } else if (kind === 'cap_f') {
        if (itemKey === 'capture_started') captureFunnel.started += cnt;
        else if (itemKey === 'capture_completed') captureFunnel.completed += cnt;
        else if (itemKey === 'capture_cancelled') {
          captureFunnel.cancelled += cnt;
          const [bucket = 'unknown', annotTag = 'plain'] = extra.split(':');
          captureFunnel.cancelBuckets.push({ bucket, hadAnnot: annotTag === 'annot', count: cnt });
        } else if (itemKey === 'capture_restored') captureFunnel.restored += cnt;
      } else if (kind === 'attr') {
        const nums = extra.split(',').map((v) => {
          const n = Number(v);
          return Number.isFinite(n) && n >= 0 ? n : 0;
        });
        featureAdoptions = {
          captureAnnotated: cnt,
          captureMosaic: idays,
          captureScale1x: nums[0] ?? 0,
          captureMagnetOff: nums[1] ?? 0,
          drawKept: nums[2] ?? 0,
          drawShapeAuto: nums[3] ?? 0,
          drawSuggestAccepted: nums[4] ?? 0,
          drawSuggestRejected: nums[5] ?? 0,
          zoomToDraw: nums[6] ?? 0,
          zoomLocked: nums[7] ?? 0,
          zoomMinimapOn: nums[8] ?? 0,
          boardSwitchedTemplates: nums[9] ?? 0,
          boardReturnedToScreen: nums[10] ?? 0,
          boardAvgPages: nums[11] ?? 0,
        };
      }
    }
  }

  onboardingSteps.sort((a, b) => {
    const ia = ONBOARDING_ORDER.indexOf(a.step);
    const ib = ONBOARDING_ORDER.indexOf(b.step);
    if (ia !== -1 || ib !== -1) {
      return (ia === -1 ? 999 : ia) - (ib === -1 ? 999 : ib);
    }
    return b.count - a.count;
  });

  const launched = launchedV2 + launchedLegacy;
  // 옛 판(install_succeeded)만 관측된 구간은 재시작 검증 사건 자체가 없으므로 0% 대신 미계측(null)로 둔다.
  const verifiedRate =
    launched > 0 && (launchedV2 > 0 || verified > 0) ? Math.min(100, Math.round((verified / launched) * 1000) / 10) : null;
  const failedRate = launched > 0 ? Math.min(100, Math.round((failed / launched) * 1000) / 10) : null;

  /** @type {UpdateMetrics} */
  const updateMetrics = {
    launched,
    launchedV2,
    launchedLegacy,
    verified,
    failed,
    verifiedRate,
    failedRate,
    prefetchReady,
    deferReasons: [...deferMap.entries()]
      .map(([reason, v]) => ({ reason, count: v.count, installDays: v.installDays }))
      .sort((a, b) => b.count - a.count || (a.reason < b.reason ? -1 : 1)),
    resumeWaits: [...resumeMap.entries()]
      .map(([bucket, v]) => ({ bucket, count: v.count, installDays: v.installDays }))
      .sort((a, b) => {
        const ia = WAITED_BUCKET_ORDER.indexOf(a.bucket);
        const ib = WAITED_BUCKET_ORDER.indexOf(b.bucket);
        return (ia === -1 ? 999 : ia) - (ib === -1 ? 999 : ib) || b.count - a.count;
      }),
    storeActions: STORE_UPDATE_ACTIONS.filter((act) => storeActionMap.has(act)).map((action) => ({
      action,
      ...(storeActionMap.get(action) ?? { count: 0, installDays: 0 }),
    })),
  };

  /** @type {EventCoverageRow[]} */
  const eventCoverage = EVENT_SPECS.map((spec) => {
    const hit = observedMap.get(spec.name);
    return {
      event: spec.name,
      category: spec.category,
      toolId: spec.toolId,
      count: hit?.count ?? 0,
      installDays: hit?.installDays ?? 0,
      lastSeenAt: hit?.lastSeenAt ?? null,
      observed: (hit?.count ?? 0) > 0,
    };
  });

  return {
    truncated,
    captureFunnel,
    onboardingSteps,
    uiSurfaces: uiSurfaces.sort((a, b) => b.count - a.count),
    settingsActions: settingsActions.sort((a, b) => b.count - a.count),
    shortcutActions: shortcutActions.sort((a, b) => b.count - a.count),
    updateActions: updateActions.sort((a, b) => b.count - a.count),
    updateMetrics,
    versionUpgrades: versionUpgrades.sort((a, b) => b.count - a.count),
    featureAdoptions,
    eventCoverage,
  };
}

/**
 * `site` 섹션 행(kind, item_key, cnt, visits, extra)을 조립한다.
 * 섹션 조회 실패(null)나 종합 행 누락은 null로 돌려 섹션 오류로 표시한다(0으로 채우지 않는다).
 * @param {string} from 기간 시작(ISO, KST 자정)
 * @param {number} days
 * @param {unknown[][] | null | undefined} rows
 * @param {{ weeks?: string[], previous?: boolean }} [options] weeks: 주 단위 칸(월요일 날짜). previous: false면 이전 기간 비교 없음
 * @returns {SiteStats | null}
 */
export function splitSite(from, days, rows, options = {}) {
  if (!rows) return null;
  /** @type {{ pageviews: number, visits: number, extra: string } | null} */
  let sum = null;
  /** @type {Map<string, { pageviews: number, visits: number, clicks: number, clickVisits: number, recordDays: number, firstDay: string }>} */
  const dayMap = new Map();
  /** @type {SiteRow[]} */ const pages = [];
  /** @type {SiteRow[]} */ const referrers = [];
  /** @type {SiteCampaignRow[]} */ const campaigns = [];
  /** @type {SiteRow[]} */ const devices = [];
  /** @type {SiteRow[]} */ const downloadTargets = [];
  /** @type {SiteRow[]} */ const downloadPlacements = [];

  for (const row of rows) {
    if (!Array.isArray(row) || row.length < 5) {
      throw new Error('사이트 집계 행 형식이 올바르지 않습니다.');
    }
    const kind = String(row[0]);
    const key = String(row[1]);
    const count = numeric(row[2]);
    const visits = numeric(row[3]);
    const extra = String(row[4] ?? '');
    if (kind === 'sum') {
      sum = { pageviews: count, visits, extra };
    } else if (kind === 'day') {
      // 주 단위면 extra 끝에 '그 주에 기록이 있던 날 수, 첫 기록일'이 더 붙는다.
      const [rawClicks = '0', rawClickVisits = '0', rawDays = '1', firstDay = key] = extra.split(',');
      dayMap.set(key, {
        pageviews: count,
        visits,
        clicks: numeric(rawClicks),
        clickVisits: numeric(rawClickVisits),
        recordDays: numeric(rawDays),
        firstDay,
      });
    } else if (kind === 'page') {
      pages.push({ key, count, visits });
    } else if (kind === 'ref') {
      referrers.push({ key, count, visits });
    } else if (kind === 'utm') {
      // 프록시가 utm 값을 [문자·숫자·/_.:+-]로만 받으므로 '|'는 값 안에 나오지 않는다.
      const [medium = '', campaign = ''] = extra.split('|');
      campaigns.push({ source: key, medium, campaign, count, visits });
    } else if (kind === 'dev') {
      devices.push({ key, count, visits });
    } else if (kind === 'dl') {
      downloadTargets.push({ key, count, visits });
    } else if (kind === 'dlp') {
      downloadPlacements.push({ key, count, visits });
    }
  }

  if (!sum) return null;
  const [downloadClicks = 0, downloadVisits = 0, prevPageviews = 0, prevVisits = 0] = sum.extra
    .split(',')
    .map((v) => numeric(v));
  const hasPrevious = options.previous !== false;

  const keys =
    options.weeks ??
    Array.from({ length: days }, (_, i) => new Date(new Date(from).getTime() + i * 86400_000 + 9 * 3600_000).toISOString().slice(0, 10));
  /** @type {SiteDailyRow[]} */
  const daily = keys.map((date) => {
    const d = dayMap.get(date);
    return {
      date,
      pageviews: d ? d.pageviews : null,
      visits: d ? d.visits : null,
      downloadClicks: d ? d.clicks : null,
      downloadVisits: d ? d.clickVisits : null,
    };
  });
  const observedKeys = keys.filter((k) => dayMap.has(k));
  const firstKey = observedKeys[0];
  const firstObservedDay = firstKey === undefined ? null : options.weeks ? (dayMap.get(firstKey)?.firstDay ?? firstKey) : firstKey;
  /** @param {{ count: number, visits: number }} a @param {{ count: number, visits: number }} b */
  const bySiteCount = (a, b) => b.count - a.count || b.visits - a.visits;

  return {
    pageviews: sum.pageviews,
    visits: sum.visits,
    downloadClicks,
    downloadVisits,
    prevPageviews: hasPrevious ? prevPageviews : null,
    prevVisits: hasPrevious ? prevVisits : null,
    observedDays: options.weeks ? observedKeys.reduce((n, k) => n + (dayMap.get(k)?.recordDays ?? 0), 0) : observedKeys.length,
    firstObservedDay,
    daily,
    pages: pages.sort(bySiteCount),
    referrers: referrers.sort(bySiteCount),
    campaigns: campaigns.sort(bySiteCount),
    devices: devices.sort(bySiteCount),
    downloadTargets: downloadTargets.sort(bySiteCount),
    downloadPlacements: downloadPlacements.sort(bySiteCount),
    truncated: rows.length >= siteRowLimit(keys.length),
  };
}

/** @param {number} totalEvents @param {number} v2Events @returns {CoverageStats} */
function calcCoverage(totalEvents, v2Events) {
  if (totalEvents <= 0) {
    return { totalEvents: 0, v2Events: 0, pct: null, legacyPct: null, partial: false };
  }
  const boundedV2 = Math.min(totalEvents, v2Events);
  const pct = Math.min(100, Math.round((boundedV2 / totalEvents) * 1000) / 10);
  const legacyPct = Math.max(0, Math.round(((totalEvents - boundedV2) / totalEvents) * 100));
  return {
    totalEvents,
    v2Events: boundedV2,
    pct,
    legacyPct,
    partial: boundedV2 < totalEvents,
  };
}

const RETURN_GAP_ORDER = /** @type {const} */ ([
  'fresh',
  'consecutive',
  'weekly',
  'monthly',
  'dormant',
  'long_dormant',
  'upgrade',
  'reset',
]);
const RETENTION_DAYS = [1, 2, 3, 7, 14, 30];

/**
 * `audience` 섹션 행(kind, item_key, cnt, extra)을 조립한다.
 * 섹션 실패(null)나 종합 행(`act_sum`) 누락은 null로 돌려 섹션 오류로 표시한다.
 * @param {string} from
 * @param {string} through
 * @param {unknown[][] | null | undefined} rows
 * @returns {{ data: AudienceStats | null, truncated: boolean }}
 */
export function splitAudience(from, through, rows) {
  if (!rows) return { data: null, truncated: false };
  const truncated = rows.length >= AUDIENCE_LIMIT;

  /** @type {{ total: number, vals: number[] } | null} */
  let actSum = null;
  /** @type {{ total: number, vals: number[] } | null} */
  let aliveSum = null;
  /** @type {Map<string, number>} */
  const retGapMap = new Map();
  /** @type {Map<number, { cohort: number, retained: number }>} */
  const dnMap = new Map();
  /** @type {Map<number, number>} */
  const l7Map = new Map();
  /** @type {Map<number, number>} */
  const l28Map = new Map();
  let matureSampleCount = 0;
  let warmingSampleCount = 0;

  for (const row of rows) {
    if (!Array.isArray(row) || row.length < 4) {
      throw new Error('고유 이용자 집계 행 형식이 올바르지 않습니다.');
    }
    const kind = String(row[0]);
    const itemKey = String(row[1]);
    const cnt = numeric(row[2]);
    const extra = String(row[3] ?? '');

    if (kind === 'act_sum') {
      const vals = extra.split(',').map((v) => numeric(v));
      if (vals.length < 18) throw new Error('고유 이용자 요약 형식이 올바르지 않습니다.');
      actSum = { total: cnt, vals };
    } else if (kind === 'alive_sum') {
      const vals = extra.split(',').map((v) => numeric(v));
      if (vals.length < 9) throw new Error('설치 기반 요약 형식이 올바르지 않습니다.');
      aliveSum = { total: cnt, vals };
    } else if (kind === 'ret_gap') {
      retGapMap.set(itemKey, (retGapMap.get(itemKey) ?? 0) + cnt);
    } else if (kind === 'dn_ret') {
      for (const seg of extra.split('|').filter(Boolean)) {
        const [dRaw, cRaw, rRaw] = seg.split(':');
        const dayN = Number(dRaw);
        if (Number.isFinite(dayN)) {
          dnMap.set(dayN, { cohort: numeric(cRaw ?? 0), retained: numeric(rRaw ?? 0) });
        }
      }
    } else if (kind === 'l7') {
      const bucket = Number(itemKey);
      if (Number.isInteger(bucket) && bucket >= 1 && bucket <= 7) {
        l7Map.set(bucket, (l7Map.get(bucket) ?? 0) + cnt);
      }
    } else if (kind === 'l28') {
      const bucket = Number(itemKey);
      if (Number.isInteger(bucket) && bucket >= 1 && bucket <= 28) {
        l28Map.set(bucket, (l28Map.get(bucket) ?? 0) + cnt);
      }
    } else if (kind === 'l_meta') {
      matureSampleCount = cnt;
      warmingSampleCount = numeric(extra || '0');
    }
  }

  if (!actSum) return { data: null, truncated };

  const [
    v2Events,
    periodUnique,
    originFresh,
    originUpgrade,
    originReset,
    clockSkewExcluded,
    calWeekUnique,
    calWeekTotal,
    calWeekV2,
    calMonthUnique,
    calMonthTotal,
    calMonthV2,
    rolling28UniqueRaw,
    rolling28Total,
    rolling28V2,
    todayActiveV2,
    todayActiveTotal,
    rolling7UniqueRaw,
  ] = actSum.vals;

  const [
    v2AliveEvents = 0,
    alivePeriodUnique = 0,
    aliveFresh = 0,
    aliveUpgrade = 0,
    aliveReset = 0,
    aliveCalWeek = 0,
    aliveCalMonth = 0,
    aliveRolling28 = 0,
    todayAlive = 0,
  ] = aliveSum?.vals ?? [];
  const aliveTotalEvents = aliveSum?.total ?? 0;

  const hasV2Data = v2Events > 0 || v2AliveEvents > 0 || calWeekV2 > 0 || calMonthV2 > 0 || rolling28V2 > 0;
  const rolling28Unique = rolling28V2 > 0 ? rolling28UniqueRaw : null;
  const stickinessPct =
    rolling28Unique !== null && rolling28Unique > 0
      ? Math.min(100, Math.round((todayActiveV2 / rolling28Unique) * 1000) / 10)
      : null;

  const fromYmd = kstDateOf(Date.parse(from));
  const retention = RETENTION_DAYS.map((dayN) => {
    const cohortEnd = addDays(through, -dayN);
    if (fromYmd > cohortEnd) {
      return { day: dayN, cohortSize: null, retained: null, rate: null };
    }
    const pair = dnMap.get(dayN) ?? { cohort: 0, retained: 0 };
    if (pair.cohort <= 0) {
      return { day: dayN, cohortSize: 0, retained: 0, rate: null };
    }
    return {
      day: dayN,
      cohortSize: pair.cohort,
      retained: pair.retained,
      rate: Math.min(100, Math.round((pair.retained / pair.cohort) * 1000) / 10),
    };
  });

  return {
    truncated,
    data: {
      hasV2Data,
      uniqueActive: v2Events > 0 ? periodUnique : null,
      coverage: calcCoverage(actSum.total, v2Events),
      origins: { fresh: originFresh, upgrade: originUpgrade, reset: originReset },
      clockSkewExcluded,
      calendarWeek: {
        weekStart: mondayOf(through),
        uniqueActive: calWeekV2 > 0 ? calWeekUnique : null,
        coverage: calcCoverage(calWeekTotal, calWeekV2),
      },
      calendarMonth: {
        monthStart: `${through.slice(0, 8)}01`,
        uniqueActive: calMonthV2 > 0 ? calMonthUnique : null,
        coverage: calcCoverage(calMonthTotal, calMonthV2),
      },
      rolling7Unique: v2Events > 0 ? rolling7UniqueRaw : null,
      stickiness: {
        todayActive: todayActiveV2,
        todayTotal: todayActiveTotal,
        rolling28Unique,
        pct: stickinessPct,
        coverage28: calcCoverage(rolling28Total, rolling28V2),
      },
      alive: {
        hasData: v2AliveEvents > 0 || aliveTotalEvents > 0,
        uniqueDevices: v2AliveEvents > 0 ? alivePeriodUnique : null,
        totalEvents: aliveTotalEvents,
        v2Events: v2AliveEvents,
        coverage: calcCoverage(aliveTotalEvents, v2AliveEvents),
        origins: { fresh: aliveFresh, upgrade: aliveUpgrade, reset: aliveReset },
        calendarWeekUnique: v2AliveEvents > 0 ? aliveCalWeek : null,
        calendarMonthUnique: v2AliveEvents > 0 ? aliveCalMonth : null,
        rolling28Unique: rolling28V2 > 0 || v2AliveEvents > 0 ? aliveRolling28 : null,
        todayAlive,
      },
      returnBreakdown: RETURN_GAP_ORDER.map((key) => ({ key, count: retGapMap.get(key) ?? 0 })),
      retention,
      frequency: {
        l7: Array.from({ length: 7 }, (_, i) => ({ days: i + 1, count: l7Map.get(i + 1) ?? 0 })),
        l28: Array.from({ length: 28 }, (_, i) => ({ days: i + 1, count: l28Map.get(i + 1) ?? 0 })),
        matureSampleCount,
        warmingSampleCount,
      },
    },
  };
}

/**
 * 8개 섹션 응답 행을 화면 데이터로 조립한다.
 * 선택 섹션 결과가 null이면 그 섹션은 'error', 관련 목록은 비운다.
 * @param {AdminStatsInput} input
 * @param {PeriodBounds} bounds
 * @param {AdminStatsResults} results
 * @param {SnapshotMeta} meta
 * @returns {AdminStatsData}
 */
export function assembleAdminStats(input, bounds, results, meta) {
  const r = results.summary[0];
  if (!r || r.length < 13) {
    throw new Error('종합 집계 응답 형식이 올바르지 않습니다.');
  }

  // 전체 기간에는 이전 기간이 없다: 비교 열(항상 0)은 읽지 않고 '비교 없음'(null)으로 둔다.
  const hasPrevious = bounds.previousFrom !== null;
  const todayDau = numeric(r[0]);
  const activeInstallDays = numeric(r[1]);
  const prevInstallDays = hasPrevious ? numeric(r[2]) : 0;
  const prevObservedDays = hasPrevious ? numeric(r[3]) : 0;
  const minutes = numeric(r[4]);
  const sessions = numeric(r[5]);
  const versionSeen = numeric(r[6]);
  const errorsCount = numeric(r[7]);
  const events = numeric(r[8]);
  const lastEvent = events > 0 && r[9] ? String(r[9]) : null;
  const appStarted = numeric(r[10]);
  const appAutostart = numeric(r[11]);
  const appActiveDays = numeric(r[12]);

  const buckets = timeBuckets(bounds);
  const weekly = buckets.unit === 'week';
  const daily = weekly
    ? fillWeeks(buckets.keys, bounds.from, bounds.through, results.daily)
    : fillDays(bounds.from, buckets.dayCount, results.daily);
  const peakDau = daily.reduce((max, d) => Math.max(max, (weekly ? d.peakDau : d.dau) ?? 0), 0);
  // 일평균 DAU = 활성 설치·일 ÷ 활동이 관측된 날 수(모든 기간 같은 정의, 주 단위여도 날짜로 센다)
  const observedDays = weekly
    ? daily.reduce((n, d) => n + (d.activeDays ?? 0), 0)
    : daily.filter((d) => (d.dau ?? 0) > 0).length;
  const avgDau = observedDays > 0 ? Math.round((activeInstallDays / observedDays) * 10) / 10 : 0;
  const prevAvgDau = !hasPrevious ? null : prevObservedDays > 0 ? Math.round((prevInstallDays / prevObservedDays) * 10) / 10 : 0;

  const bd = splitBreakdown(results.breakdown);
  const wf = splitToolDetails(results.workflowDetails);
  const ux = splitUxAndRelease(results.uxAndRelease);
  /** @type {SiteStats | null} */
  let site = null;
  try {
    site = splitSite(bounds.from, buckets.dayCount, results.site, {
      ...(weekly ? { weeks: buckets.keys } : {}),
      previous: hasPrevious,
    });
  } catch {
    // 보조 섹션의 응답 형식 오류는 핵심 지표를 막지 않고 사이트 섹션 오류로만 표시한다.
    site = null;
  }

  /** @type {AudienceStats | null} */
  let audience = null;
  let audienceTruncated = false;
  try {
    const parsedAudience = splitAudience(bounds.from, bounds.through, results.audience);
    audience = parsedAudience.data;
    audienceTruncated = parsedAudience.truncated;
  } catch {
    audience = null;
  }

  const errMap = meta.sectionErrors ?? {};
  /**
   * @param {'hourly' | 'workflowDetails' | 'uxAndRelease' | 'site' | 'audience'} name
   * @param {boolean} hasData
   * @returns {SectionStatus}
   */
  const sectionStatus = (name, hasData) => {
    const e = errMap[name];
    if (e?.staleServed) return 'stale';
    if (e || !hasData) return 'error';
    return 'ok';
  };

  const truncated =
    bd.truncated || wf.truncated || ux.truncated || site?.truncated || audienceTruncated
      ? {
          ...(bd.truncated ? { breakdown: true } : {}),
          ...(wf.truncated ? { workflowDetails: true } : {}),
          ...(ux.truncated ? { uxAndRelease: true } : {}),
          ...(site?.truncated ? { site: true } : {}),
          ...(audienceTruncated ? { audience: true } : {}),
        }
      : undefined;

  return {
    days: input.days,
    version: input.version,
    channel: input.channel,
    os: input.os,
    arch: input.arch,
    environment: input.environment,
    from: bounds.from,
    through: bounds.through,
    dayCount: buckets.dayCount,
    granularity: buckets.unit,
    ...meta,
    ...(truncated ? { truncated } : {}),
    sections: {
      hourly: sectionStatus('hourly', results.hourly !== null),
      workflowDetails: sectionStatus('workflowDetails', results.workflowDetails !== null),
      uxAndRelease: sectionStatus('uxAndRelease', results.uxAndRelease !== null),
      site: sectionStatus('site', site !== null),
      audience: sectionStatus('audience', audience !== null),
    },
    summary: {
      todayDau,
      avgDau,
      peakDau,
      activeInstallDays,
      prevAvgDau,
      minutes,
      sessions,
      versionSeen,
      errors: errorsCount,
      events,
      lastEvent,
      appStarted,
      appAutostart,
      appActiveDays,
    },
    daily,
    hourly: fillHours(results.hourly),
    versions: bd.versions,
    channels: bd.channels,
    tools: bd.tools,
    observedToolsCount: bd.observedToolsCount,
    errors: bd.errors,
    toolDetails: wf.rows,
    captureFunnel: ux.captureFunnel,
    onboardingSteps: ux.onboardingSteps,
    uiSurfaces: ux.uiSurfaces,
    settingsActions: ux.settingsActions,
    shortcutActions: ux.shortcutActions,
    updateActions: ux.updateActions,
    updateMetrics: ux.updateMetrics,
    versionUpgrades: ux.versionUpgrades,
    featureAdoptions: ux.featureAdoptions,
    eventCoverage: ux.eventCoverage,
    site,
    audience,
  };
}
