// 관리자 통계 내보내기(Excel·CSV·JSON). 새 의존성 없이 만든다.
// - CSV: BOM + CRLF, 모든 칸을 큰따옴표로 감싼다(엑셀에서 한글이 깨지지 않게).
// - XLSX: 압축 없는(STORED) ZIP + 최소 OOXML(인라인 문자열 칸·숫자 칸).
// 열·시트·파일 이름은 i18n 키(adminStats.export.*), 값 이름표(도구·채널·세부 지표 등)는 labels로 받는다.
// 화면에서는 labels를 생략하면 앱 이름표(adminStatsExportLabels.js)를 불러 쓴다.
import { translate } from '../i18n/core.js';
import { EVENT_SPECS, TOOL_IDS } from './adminStats.js';

/** @typedef {import('./adminStats.js').AdminStatsData} AdminStatsData */
/** @typedef {string | number | null | undefined} Cell */
/** @typedef {{ name: string, rows: Cell[][] }} Sheet */
/** @typedef {'xlsx' | 'csv' | 'json'} ExportFormat */

/**
 * 내보내기에 쓰는 이름표 묶음.
 * @typedef {object} ExportLabels
 * @property {(key: string, params?: Record<string, string | number>) => string} t 열·시트·파일 이름 번역
 * @property {(id: string) => string} toolName
 * @property {(category: string, metric: string) => string} detailLabel
 * @property {(channel: string) => string} channelLabel
 * @property {(arch: string) => string} archLabel
 * @property {(surface: string, key: string) => string} surfaceLabel
 * @property {(action: string, key: string) => string} settingKeyLabel
 * @property {(event: string) => string} eventLabel
 * @property {(path: string) => string} sitePathLabel
 * @property {(host: string) => string} siteReferrerLabel
 * @property {(device: string) => string} siteDeviceLabel
 * @property {(target: string) => string} siteTargetLabel
 * @property {(placement: string) => string} sitePlacementLabel
 * @property {(action: string) => string} updateActionLabel
 * @property {(reason: string) => string} deferReasonLabel
 * @property {(bucket: string) => string} waitedBucketLabel
 */

export const XLSX_MIME = 'application/vnd.openxmlformats-officedocument.spreadsheetml.sheet';

const same = (/** @type {string} */ v) => String(v);

/**
 * 화면 밖(시험·도구)에서 쓰는 기본 이름표: 열·시트 이름만 번역하고 값은 원래 값 그대로.
 * @param {'ko' | 'en'} [lang]
 * @returns {ExportLabels}
 */
export function plainExportLabels(lang = 'ko') {
  return {
    t: (key, params) => translate(lang, key, params),
    toolName: same,
    detailLabel: (_category, metric) => String(metric),
    channelLabel: same,
    archLabel: same,
    surfaceLabel: (surface, key) => (key && key !== 'default' ? `${surface} · ${key}` : String(surface)),
    settingKeyLabel: (action, key) => String(key || action),
    eventLabel: same,
    sitePathLabel: same,
    siteReferrerLabel: same,
    siteDeviceLabel: same,
    siteTargetLabel: same,
    sitePlacementLabel: same,
    updateActionLabel: same,
    deferReasonLabel: same,
    waitedBucketLabel: same,
  };
}

/** ISO 시각 → 한국 날짜 YYYY-MM-DD */
function kstDay(/** @type {string} */ iso) {
  const ms = Date.parse(iso);
  return Number.isFinite(ms) ? new Date(ms + 9 * 3600_000).toISOString().slice(0, 10) : String(iso).slice(0, 10);
}

/** 기간의 날짜 수(예전 자료에 dayCount가 없으면 일수 기간을 그대로) @param {AdminStatsData} data */
const dayCountOf = (data) => (typeof data.dayCount === 'number' ? data.dayCount : typeof data.days === 'number' ? data.days : 0);

/**
 * 파일 이름(원본 규칙: Shookshok-<종류>-<마지막 날>-<기간>-<환경>.<확장자>, 기간은 '7일' 또는 '전체')
 * @param {AdminStatsData} data
 * @param {ExportFormat} format
 * @param {ExportLabels} [labels]
 */
export function adminStatsFileName(data, format, labels = plainExportLabels()) {
  const period =
    data.days === 'all' ? labels.t('adminStats.export.file.periodAll') : labels.t('adminStats.export.file.periodDays', { days: data.days });
  return labels.t(`adminStats.export.file.${format}`, {
    through: data.through,
    period,
    environment: data.environment,
  });
}

// ───────────────────────── CSV · JSON ─────────────────────────

const csvCell = (/** @type {Cell} */ v) => `"${String(v ?? '').replace(/"/g, '""')}"`;

/**
 * 일별 추이 CSV(BOM + CRLF). 92일을 넘는 기간은 주별(월요일 시작) 행이다.
 * @param {AdminStatsData} data
 * @param {ExportLabels} [labels]
 * @returns {string}
 */
export function buildAdminStatsCsv(data, labels = plainExportLabels()) {
  const { t } = labels;
  const status = (/** @type {number} */ events) =>
    events ? t('adminStats.export.value.observed') : t('adminStats.export.value.noRecord');
  /** @type {Cell[][]} */
  const rows = data.granularity === 'week'
    ? [
        ['weekStart', 'dauAvg', 'peakDau', 'installDays', 'alive', 'minutes', 'sessions', 'appStarted', 'errors', 'status'].map((k) =>
          t(`adminStats.export.csvCol.${k}`),
        ),
        ...data.daily.map((d) => [
          d.date,
          d.dau ?? '',
          d.peakDau ?? '',
          d.installDays ?? 0,
          d.alive ?? '',
          d.minutes ?? '',
          d.sessions ?? '',
          d.appStarted,
          d.errors,
          status(d.events),
        ]),
      ]
    : [
    ['date', 'dau', 'alive', 'minutes', 'sessions', 'appStarted', 'errors', 'status'].map((k) => t(`adminStats.export.csvCol.${k}`)),
    ...data.daily.map((d) => [
      d.date,
      d.dau ?? '',
      d.alive ?? '',
      d.minutes ?? '',
      d.sessions ?? '',
      d.appStarted,
      d.errors,
      status(d.events),
    ]),
  ];
  return '﻿' + rows.map((r) => r.map(csvCell).join(',')).join('\r\n');
}

/**
 * 화면 자료 전체 스냅샷 JSON.
 * @param {AdminStatsData} data
 * @returns {string}
 */
export function buildAdminStatsJson(data) {
  return JSON.stringify(data, null, 2);
}

// ───────────────────────── 시트 구성 ─────────────────────────

/**
 * Excel 시트 9장(요약·일별·시간대·도구·세부·버전/채널·UX/설정·이벤트 커버리지·사이트 유입).
 * @param {AdminStatsData} data
 * @param {ExportLabels} [labels]
 * @returns {Sheet[]}
 */
export function adminStatsSheets(data, labels = plainExportLabels()) {
  const L = labels;
  const t = L.t;
  const col = (/** @type {string[]} */ ...keys) => keys.map((k) => t(`adminStats.export.col.${k}`));
  const item = (/** @type {string} */ k) => t(`adminStats.export.item.${k}`);
  const val = (/** @type {string} */ k, /** @type {Record<string, string | number>} */ params = {}) =>
    t(`adminStats.export.value.${k}`, params);
  const s = data.summary;

  const weekly = data.granularity === 'week';
  const aud = data.audience;
  const noV2 = t('adminStats.audience.noRecord');
  const formatUniqueVal = (/** @type {number | null | undefined} */ n, /** @type {{ partial: boolean, legacyPct: number | null } | undefined} */ cov) => {
    if (n === null || n === undefined) return noV2;
    return cov?.partial && cov.legacyPct !== null ? `${n} (${t('adminStats.audience.partialBadge', { n: cov.legacyPct })})` : n;
  };
  /** @type {Cell[][]} */
  const summary = [
    col('item', 'value'),
    [item('period'), val(data.days === 'all' ? 'periodAll' : 'period', { from: kstDay(data.from), through: data.through, days: dayCountOf(data) })],
    [item('environment'), data.environment],
    [item('filters'), `${data.version} / ${data.channel} / ${data.os} / ${data.arch}`],
    [item('todayDau'), s.todayDau],
    [item('avgDau'), s.avgDau],
    [item('peakDau'), s.peakDau],
    [item('activeInstallDays'), s.activeInstallDays],
    [item('minutes'), s.minutes],
    [item('sessions'), s.sessions],
    [item('appStarted'), s.appStarted],
    [item('appAutostart'), s.appAutostart],
    [item('appActiveDays'), s.appActiveDays],
    [item('errors'), s.errors],
    [item('events'), s.events],
    [item('uniqueActive'), aud ? (aud.hasV2Data ? formatUniqueVal(aud.uniqueActive, aud.coverage) : noV2) : val('audienceFailed')],
    [item('aliveUnique'), aud ? (aud.alive.hasData ? formatUniqueVal(aud.alive.uniqueDevices, aud.alive.coverage) : noV2) : val('audienceFailed')],
    [item('calWeekUnique'), aud ? (aud.hasV2Data ? formatUniqueVal(aud.calendarWeek.uniqueActive, aud.calendarWeek.coverage) : noV2) : val('audienceFailed')],
    [item('calMonthUnique'), aud ? (aud.hasV2Data ? formatUniqueVal(aud.calendarMonth.uniqueActive, aud.calendarMonth.coverage) : noV2) : val('audienceFailed')],
    [item('stickiness'), aud?.stickiness.pct !== null && aud?.stickiness.pct !== undefined ? `${aud.stickiness.pct}%` : noV2],
  ];

  /** @type {Cell[][]} */
  const daily = weekly
    ? [
        col('weekStartKst', 'dauAvg', 'peakDau', 'activeInstallDays', 'alive', 'minutes', 'sessions', 'appStarted', 'errors', 'events'),
        ...data.daily.map((d) => [
          d.date,
          d.dau ?? 0,
          d.peakDau ?? 0,
          d.installDays ?? 0,
          d.alive ?? '',
          d.minutes ?? 0,
          d.sessions ?? 0,
          d.appStarted,
          d.errors,
          d.events,
        ]),
      ]
    : [
        col('dateKst', 'dau', 'alive', 'minutes', 'sessions', 'appStarted', 'errors', 'events'),
        ...data.daily.map((d) => [d.date, d.dau ?? 0, d.alive ?? '', d.minutes ?? 0, d.sessions ?? 0, d.appStarted, d.errors, d.events]),
      ];

  /** @type {Cell[][]} */
  const hourly = [
    col('hourKst', 'activeInstallDays', 'minutes', 'sessions'),
    ...data.hourly.map((h) => [val('hour', { hour: String(h.hour).padStart(2, '0') }), h.installDays, h.minutes, h.sessions]),
  ];

  /** @type {Cell[][]} */
  const tools = [
    col('toolId', 'toolName', 'minutes', 'installDays'),
    ...data.tools.map((x) => [x.key, L.toolName(x.key), x.minutes, x.installDays]),
  ];

  /** @type {Cell[][]} */
  const details = [
    col('area', 'label', 'rawKey', 'count', 'installDays'),
    ...data.toolDetails.map((d) => [d.category, L.detailLabel(d.category, d.metric), d.metric, d.count, d.installDays]),
  ];

  /** @type {Cell[][]} */
  const release = [
    col('kind', 'channelVersion', 'os', 'arch', 'minutes', 'installDays'),
    ...data.versions.map((v) => [val('version'), v.key, '-', '-', v.minutes, v.installDays]),
    ...data.channels.map((c) => [val('channel'), L.channelLabel(c.channel), c.os, L.archLabel(c.arch), c.minutes, c.installDays]),
  ];

  /** @type {Cell[][]} */
  const ux = [
    col('group', 'item', 'count', 'installDays'),
    ...data.uiSurfaces.map((u) => [val('uiSurface'), L.surfaceLabel(u.surface, u.key), u.count, u.installDays]),
    ...data.settingsActions.map((a) => [val('settingChange'), L.settingKeyLabel(a.action, a.settingKey), a.count, a.installDays]),
  ];

  /** @type {Cell[][]} */
  const coverage = [
    col('event', 'category', 'eventLabel', 'received', 'count', 'installDays', 'lastSeen'),
    ...data.eventCoverage.map((e) => [
      e.event,
      e.category,
      L.eventLabel(e.event),
      e.observed ? val('received') : val('notReceived'),
      e.count,
      e.installDays,
      e.lastSeenAt ?? '',
    ]),
  ];

  // 사이트 섹션 조회에 실패했으면 0으로 채우지 않고 실패를 적는다.
  const site = data.site;
  /** @type {Cell[][]} */
  const siteRows = site
    ? [
        col('kind', 'item', 'count', 'visits', 'note'),
        [
          val('siteSummary'),
          val('sitePageviews'),
          site.pageviews,
          site.visits,
          // 전체 기간은 이전 기간이 없다 — 0이나 빈 숫자 대신 '비교 없음'
          site.prevPageviews === null || site.prevVisits === null
            ? val('siteNoPrevious')
            : val('sitePrevious', { pageviews: site.prevPageviews, visits: site.prevVisits }),
        ],
        [val('siteSummary'), val('siteDownloadClicks'), site.downloadClicks, site.downloadVisits, val('siteDownloadVisits')],
        ...site.daily.map((d) => [
          val(weekly ? 'siteWeekly' : 'siteDaily'),
          d.date,
          d.pageviews ?? val('noRecord'),
          d.visits ?? '',
          d.downloadClicks === null ? '' : val('siteDayDownloads', { count: d.downloadClicks }),
        ]),
        ...site.pages.map((r) => [val('sitePage'), `${L.sitePathLabel(r.key)} (${r.key})`, r.count, r.visits, '']),
        ...site.referrers.map((r) => [val('siteReferrer'), `${L.siteReferrerLabel(r.key)} (${r.key})`, r.count, r.visits, '']),
        ...site.campaigns.map((c) => [val('siteCampaign'), c.source, c.count, c.visits, `${c.medium} / ${c.campaign}`]),
        ...site.devices.map((r) => [val('siteDevice'), L.siteDeviceLabel(r.key), r.count, r.visits, '']),
        ...site.downloadTargets.map((r) => [val('siteTarget'), L.siteTargetLabel(r.key), r.count, r.visits, '']),
        ...site.downloadPlacements.map((r) => [val('sitePlacement'), L.sitePlacementLabel(r.key), r.count, r.visits, '']),
      ]
    : [[val('siteFailed')]];

  const audienceRows = !aud
    ? [[val('audienceFailed')]]
    : !aud.hasV2Data
      ? [col('kind', 'item', 'value', 'note'), [val('audienceSummary'), item('uniqueActive'), noV2, '']]
      : [
          col('kind', 'item', 'value', 'note'),
          [val('audienceSummary'), item('uniqueActive'), aud.uniqueActive ?? noV2, aud.coverage.partial ? t('adminStats.audience.partialBadge', { n: aud.coverage.legacyPct ?? 0 }) : `${aud.coverage.pct ?? 100}%`],
          [val('audienceSummary'), item('aliveUnique'), aud.alive.uniqueDevices ?? noV2, aud.alive.coverage.partial ? t('adminStats.audience.partialBadge', { n: aud.alive.coverage.legacyPct ?? 0 }) : ''],
          [val('audienceSummary'), item('calWeekUnique'), aud.calendarWeek.uniqueActive ?? noV2, aud.calendarWeek.weekStart],
          [val('audienceSummary'), item('calMonthUnique'), aud.calendarMonth.uniqueActive ?? noV2, aud.calendarMonth.monthStart],
          [val('audienceSummary'), item('stickiness'), aud.stickiness.pct !== null ? `${aud.stickiness.pct}%` : noV2, `${aud.stickiness.todayActive} / ${aud.stickiness.rolling28Unique ?? 0}`],
          [val('audienceOrigin'), t('adminStats.audience.origin.fresh'), aud.origins.fresh, ''],
          [val('audienceOrigin'), t('adminStats.audience.origin.upgrade'), aud.origins.upgrade, ''],
          [val('audienceOrigin'), t('adminStats.audience.origin.reset'), aud.origins.reset, ''],
          ...aud.returnBreakdown.map((r) => [val('audienceReturn'), t(`adminStats.audience.return.${r.key === 'long_dormant' ? 'longDormant' : r.key}`), r.count, '']),
          ...aud.retention.map((r) => [
            val('audienceRetention'),
            `D${r.day}`,
            r.rate !== null ? `${r.rate}%` : noV2,
            r.cohortSize !== null ? `${r.retained ?? 0} / ${r.cohortSize}` : '',
          ]),
          ...aud.frequency.l7.map((b) => [val('audienceL7'), `${b.days}d`, b.count, '']),
          ...aud.frequency.l28.map((b) => [val('audienceL28'), `${b.days}d`, b.count, '']),
        ];

  const um = data.updateMetrics;
  const updateObsRows = um
    ? [
        col('kind', 'item', 'count', 'installDays', 'note'),
        [val('updSummary'), t('adminStats.releaseTab.metrics.launched'), um.launched, 0, `${um.launchedV2} v2 / ${um.launchedLegacy} legacy`],
        [val('updSummary'), t('adminStats.releaseTab.metrics.verified'), um.verified, 0, um.verifiedRate !== null ? `${um.verifiedRate}%` : noV2],
        [val('updSummary'), t('adminStats.releaseTab.metrics.failed'), um.failed, 0, um.failedRate !== null ? `${um.failedRate}%` : noV2],
        [val('updSummary'), t('adminStats.releaseTab.metrics.prefetch'), um.prefetchReady, 0, ''],
        ...um.deferReasons.map((d) => [val('updDefer'), L.deferReasonLabel(d.reason), d.count, d.installDays, d.reason]),
        ...um.resumeWaits.map((w) => [val('updWait'), L.waitedBucketLabel(w.bucket), w.count, w.installDays, w.bucket]),
        ...um.storeActions.map((st) => [val('updStore'), L.updateActionLabel(st.action), st.count, st.installDays, st.action]),
      ]
    : [[noV2]];

  const sheet = (/** @type {string} */ k, /** @type {Record<string, string | number>} */ params = {}) =>
    t(`adminStats.export.sheet.${k}`, params);
  return [
    { name: sheet('summary'), rows: summary },
    { name: sheet(weekly ? 'weekly' : 'daily'), rows: daily },
    { name: sheet('audience'), rows: audienceRows },
    { name: sheet('hourly'), rows: hourly },
    { name: sheet('tools', { count: TOOL_IDS.length }), rows: tools },
    { name: sheet('details'), rows: details },
    { name: sheet('release'), rows: release },
    { name: sheet('updateObs'), rows: updateObsRows },
    { name: sheet('ux'), rows: ux },
    { name: sheet('coverage', { count: EVENT_SPECS.length }), rows: coverage },
    { name: sheet('site'), rows: siteRows },
  ];
}

/**
 * 전체 시트 Excel 파일(.xlsx) 바이트.
 * @param {AdminStatsData} data
 * @param {ExportLabels} [labels]
 * @returns {Uint8Array}
 */
export function buildAdminStatsXlsx(data, labels = plainExportLabels()) {
  return buildXlsxWorkbook(adminStatsSheets(data, labels));
}

// ───────────────────────── XLSX(OOXML) ─────────────────────────

const XML_HEAD = '<?xml version="1.0" encoding="UTF-8" standalone="yes"?>\n';
const NS_MAIN = 'http://schemas.openxmlformats.org/spreadsheetml/2006/main';
const NS_REL = 'http://schemas.openxmlformats.org/officeDocument/2006/relationships';
const NS_PKG_REL = 'http://schemas.openxmlformats.org/package/2006/relationships';
const CT_PREFIX = 'application/vnd.openxmlformats-officedocument.spreadsheetml';
const MAX_CELL_CHARS = 32767;
const MAX_SHEET_NAME = 31;

/** XML 1.0에 쓸 수 없는 글자(제어 문자·짝 없는 서로게이트·U+FFFE/FFFF)를 지운다. */
function xmlSafe(/** @type {string} */ s) {
  return s.replace(
    /[\u0000-\u0008\u000B\u000C\u000E-\u001F￾￿]|[\uD800-\uDBFF](?![\uDC00-\uDFFF])|(?<![\uD800-\uDBFF])[\uDC00-\uDFFF]/g,
    '',
  );
}

function escapeXml(/** @type {string} */ s) {
  return s.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;').replace(/"/g, '&quot;').replace(/'/g, '&apos;');
}

/** 0 → A, 25 → Z, 26 → AA */
export function columnName(/** @type {number} */ index) {
  let n = index + 1;
  let out = '';
  while (n > 0) {
    const r = (n - 1) % 26;
    out = String.fromCharCode(65 + r) + out;
    n = Math.floor((n - 1) / 26);
  }
  return out;
}

function cellXml(/** @type {string} */ ref, /** @type {Cell} */ v) {
  if (v === null || v === undefined || v === '') return '';
  if (typeof v === 'number') return Number.isFinite(v) ? `<c r="${ref}"><v>${v}</v></c>` : '';
  // 엑셀은 글 속 `_xHHHH_`를 글자 코드로 읽으므로 밑줄을 한 번 더 감싼다.
  const text = xmlSafe(String(v).slice(0, MAX_CELL_CHARS)).replace(/_x([0-9a-fA-F]{4})_/g, '_x005F_x$1_');
  return `<c r="${ref}" t="inlineStr"><is><t xml:space="preserve">${escapeXml(text)}</t></is></c>`;
}

function sheetXml(/** @type {Cell[][]} */ rows) {
  const body = rows
    .map((row, r) => `<row r="${r + 1}">${row.map((v, c) => cellXml(`${columnName(c)}${r + 1}`, v)).join('')}</row>`)
    .join('');
  return `${XML_HEAD}<worksheet xmlns="${NS_MAIN}"><sheetData>${body}</sheetData></worksheet>`;
}

/**
 * 엑셀 시트 이름 규칙: 31자 이하, `: \ / ? * [ ]` 금지, 앞뒤 작은따옴표 금지, 대소문자 무시 중복 금지, 'History' 금지.
 * @param {string[]} raw
 * @returns {string[]}
 */
export function sheetNames(raw) {
  /** @type {Set<string>} */
  const used = new Set();
  /** @param {string} s @param {number} max */
  const clip = (s, max) => {
    let out = '';
    for (const ch of s) {
      if (out.length + ch.length > max) break;
      out += ch;
    }
    return out.replace(/^'+|'+$/g, '');
  };
  return raw.map((name) => {
    let base = clip(xmlSafe(String(name)).replace(/[\u0000-\u001F]/g, '').replace(/[:\\/?*[\]]/g, '_').trim(), MAX_SHEET_NAME);
    if (!base || base.toLowerCase() === 'history') base = `${base || 'Sheet'}_`;
    let out = base;
    for (let i = 2; used.has(out.toLowerCase()); i += 1) {
      const suffix = ` (${i})`;
      out = clip(base, MAX_SHEET_NAME - suffix.length) + suffix;
    }
    used.add(out.toLowerCase());
    return out;
  });
}

const STYLES_XML =
  `${XML_HEAD}<styleSheet xmlns="${NS_MAIN}">` +
  '<fonts count="1"><font><sz val="11"/><name val="Calibri"/><family val="2"/></font></fonts>' +
  '<fills count="2"><fill><patternFill patternType="none"/></fill><fill><patternFill patternType="gray125"/></fill></fills>' +
  '<borders count="1"><border><left/><right/><top/><bottom/><diagonal/></border></borders>' +
  '<cellStyleXfs count="1"><xf numFmtId="0" fontId="0" fillId="0" borderId="0"/></cellStyleXfs>' +
  '<cellXfs count="1"><xf numFmtId="0" fontId="0" fillId="0" borderId="0" xfId="0"/></cellXfs>' +
  '<cellStyles count="1"><cellStyle name="Normal" xfId="0" builtinId="0"/></cellStyles>' +
  '</styleSheet>';

/**
 * 시트 목록 → .xlsx 바이트(압축 없는 ZIP).
 * @param {Sheet[]} sheets
 * @returns {Uint8Array}
 */
export function buildXlsxWorkbook(sheets) {
  const names = sheetNames(sheets.map((s) => s.name));
  const n = sheets.length;
  const idx = Array.from({ length: n }, (_, i) => i + 1);
  const contentTypes =
    `${XML_HEAD}<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">` +
    '<Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/>' +
    '<Default Extension="xml" ContentType="application/xml"/>' +
    `<Override PartName="/xl/workbook.xml" ContentType="${CT_PREFIX}.sheet.main+xml"/>` +
    `<Override PartName="/xl/styles.xml" ContentType="${CT_PREFIX}.styles+xml"/>` +
    idx.map((i) => `<Override PartName="/xl/worksheets/sheet${i}.xml" ContentType="${CT_PREFIX}.worksheet+xml"/>`).join('') +
    '</Types>';
  const rootRels =
    `${XML_HEAD}<Relationships xmlns="${NS_PKG_REL}">` +
    `<Relationship Id="rId1" Type="${NS_REL}/officeDocument" Target="xl/workbook.xml"/>` +
    '</Relationships>';
  const workbook =
    `${XML_HEAD}<workbook xmlns="${NS_MAIN}" xmlns:r="${NS_REL}"><sheets>` +
    idx.map((i) => `<sheet name="${escapeXml(names[i - 1])}" sheetId="${i}" r:id="rId${i}"/>`).join('') +
    '</sheets></workbook>';
  const workbookRels =
    `${XML_HEAD}<Relationships xmlns="${NS_PKG_REL}">` +
    idx.map((i) => `<Relationship Id="rId${i}" Type="${NS_REL}/worksheet" Target="worksheets/sheet${i}.xml"/>`).join('') +
    `<Relationship Id="rId${n + 1}" Type="${NS_REL}/styles" Target="styles.xml"/>` +
    '</Relationships>';

  const enc = new TextEncoder();
  return zipStored([
    { name: '[Content_Types].xml', data: enc.encode(contentTypes) },
    { name: '_rels/.rels', data: enc.encode(rootRels) },
    { name: 'xl/workbook.xml', data: enc.encode(workbook) },
    { name: 'xl/_rels/workbook.xml.rels', data: enc.encode(workbookRels) },
    { name: 'xl/styles.xml', data: enc.encode(STYLES_XML) },
    ...sheets.map((s, i) => ({ name: `xl/worksheets/sheet${i + 1}.xml`, data: enc.encode(sheetXml(s.rows)) })),
  ]);
}

// ───────────────────────── ZIP(STORED) · CRC32 ─────────────────────────

/** @type {Uint32Array | null} */
let crcTable = null;

/**
 * CRC-32(ZIP·PNG와 같은 다항식 0xEDB88320).
 * @param {Uint8Array} bytes
 * @returns {number} 부호 없는 32비트 값
 */
export function crc32(bytes) {
  if (!crcTable) {
    crcTable = new Uint32Array(256);
    for (let i = 0; i < 256; i += 1) {
      let c = i;
      for (let k = 0; k < 8; k += 1) c = c & 1 ? 0xedb88320 ^ (c >>> 1) : c >>> 1;
      crcTable[i] = c >>> 0;
    }
  }
  let c = 0xffffffff;
  for (let i = 0; i < bytes.length; i += 1) c = crcTable[(c ^ bytes[i]) & 0xff] ^ (c >>> 8);
  return (c ^ 0xffffffff) >>> 0;
}

/** 1980-01-01 00:00(DOS 날짜) — 같은 입력이면 같은 파일이 나온다. */
const DOS_DATE = (1 << 5) | 1;

/**
 * 압축 없는 ZIP. 이름은 ASCII만 쓴다(UTF-8 표시는 두지 않음).
 * @param {{ name: string, data: Uint8Array }[]} entries
 * @returns {Uint8Array}
 */
export function zipStored(entries) {
  const enc = new TextEncoder();
  /** @type {Uint8Array[]} */
  const locals = [];
  /** @type {Uint8Array[]} */
  const centrals = [];
  let offset = 0;
  for (const { name, data } of entries) {
    const nameBytes = enc.encode(name);
    const crc = crc32(data);
    const local = new Uint8Array(30 + nameBytes.length);
    const lv = new DataView(local.buffer);
    lv.setUint32(0, 0x04034b50, true);
    lv.setUint16(4, 20, true);
    lv.setUint16(6, 0, true);
    lv.setUint16(8, 0, true);
    lv.setUint16(10, 0, true);
    lv.setUint16(12, DOS_DATE, true);
    lv.setUint32(14, crc, true);
    lv.setUint32(18, data.length, true);
    lv.setUint32(22, data.length, true);
    lv.setUint16(26, nameBytes.length, true);
    lv.setUint16(28, 0, true);
    local.set(nameBytes, 30);

    const central = new Uint8Array(46 + nameBytes.length);
    const cv = new DataView(central.buffer);
    cv.setUint32(0, 0x02014b50, true);
    cv.setUint16(4, 20, true);
    cv.setUint16(6, 20, true);
    cv.setUint16(8, 0, true);
    cv.setUint16(10, 0, true);
    cv.setUint16(12, 0, true);
    cv.setUint16(14, DOS_DATE, true);
    cv.setUint32(16, crc, true);
    cv.setUint32(20, data.length, true);
    cv.setUint32(24, data.length, true);
    cv.setUint16(28, nameBytes.length, true);
    cv.setUint16(30, 0, true);
    cv.setUint16(32, 0, true);
    cv.setUint16(34, 0, true);
    cv.setUint16(36, 0, true);
    cv.setUint32(38, 0, true);
    cv.setUint32(42, offset, true);
    central.set(nameBytes, 46);

    locals.push(local, data);
    centrals.push(central);
    offset += local.length + data.length;
  }
  const centralSize = centrals.reduce((sum, c) => sum + c.length, 0);
  const end = new Uint8Array(22);
  const ev = new DataView(end.buffer);
  ev.setUint32(0, 0x06054b50, true);
  ev.setUint16(8, entries.length, true);
  ev.setUint16(10, entries.length, true);
  ev.setUint32(12, centralSize, true);
  ev.setUint32(16, offset, true);

  const out = new Uint8Array(offset + centralSize + end.length);
  let at = 0;
  for (const part of [...locals, ...centrals, end]) {
    out.set(part, at);
    at += part.length;
  }
  return out;
}

// ───────────────────────── 저장 ─────────────────────────

/**
 * 통계를 파일로 내보낸다: 만들고 → 저장 대화상자(클라이언트 `adminStatsSaveReport`)로 저장.
 * 실패하면 `{ code, retryable }`로 거부한다(대화상자 취소는 실패가 아니라 `saved: false`).
 * @param {Pick<import('@screen-ink/client').InkClient, 'adminStatsSaveReport'>} client
 * @param {AdminStatsData} data
 * @param {ExportFormat} format
 * @param {ExportLabels} [labels] 생략하면 지금 화면 언어의 앱 이름표
 * @returns {Promise<{ saved: boolean, path?: string }>}
 */
export async function exportAdminStats(client, data, format, labels) {
  const save = client?.adminStatsSaveReport;
  if (typeof save !== 'function') throw { code: 'UNSUPPORTED', retryable: false };
  if (format !== 'xlsx' && format !== 'csv' && format !== 'json') throw { code: 'BAD_FORMAT', retryable: false };
  const l = labels ?? (await import('./adminStatsExportLabels.js')).appExportLabels();
  const bytes =
    format === 'xlsx'
      ? buildAdminStatsXlsx(data, l)
      : new TextEncoder().encode(format === 'csv' ? buildAdminStatsCsv(data, l) : buildAdminStatsJson(data));
  const res = await save.call(client, adminStatsFileName(data, format, l), bytes);
  return res?.saved ? { saved: true, ...(res.path ? { path: String(res.path) } : {}) } : { saved: false };
}
