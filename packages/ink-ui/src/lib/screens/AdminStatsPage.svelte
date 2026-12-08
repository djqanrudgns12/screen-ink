<script>
  import { untrack } from 'svelte';
  import Banner from '../components/Banner.svelte';
  import PageHeader from '../components/PageHeader.svelte';
  import Segmented from '../components/Segmented.svelte';
  import StatsChart from '../components/adminStats/StatsChart.svelte';
  import Icon from '../icons/Icon.svelte';
  import { t, locale } from '../i18n/index.svelte.js';
  import {
    ARCH_FILTERS,
    CHANNELS,
    ENV_FILTERS,
    OS_FILTERS,
    PERIODS,
    TOOL_IDS,
    isValidVersion,
    parseAdminStatsInput,
  } from '../models/adminStats.js';
  import { errorMessageKey, fetchAdminStats, normalizeFailure } from '../models/adminStatsFetch.js';

  /**
   * 설정 › 사용 통계(관리자 전용). 이 PC에 관리자 키 파일이 있을 때만 설정창에 나타난다.
   * 숫자는 Rust가 PostHog에 물어 온 결과를 조립해 그린다(키는 화면으로 오지 않는다).
   * @type {{
   *   client: import('@screen-ink/client').InkClient,
   *   status: import('@screen-ink/client').AdminStatsStatus | null,
   * }}
   */
  let { client, status } = $props();

  const AUTO_MS = 5 * 60_000;
  const TOOL_ICONS = /** @type {Record<string, string>} */ ({
    capture_region: 'region',
    capture_quick: 'window',
    capture_annotate: 'pen',
    capture_toast: 'image',
    draw: 'draw',
    board: 'board',
    live_zoom: 'zoom',
    pin: 'pin',
    topmost: 'window-top',
    timer: 'timer',
    record: 'record',
    system_ui: 'settings',
  });
  const VERSION_COLORS = ['var(--ink-accent)', 'var(--ink-accent-icon)', 'var(--ink-ok)', 'var(--ink-guide)', 'var(--ink-sub)', 'var(--ink-line-2)'];

  // 조회 조건
  let days = $state(7);
  let version = $state('all');
  let channel = $state('all');
  let os = $state('all');
  let arch = $state('all');
  let environment = $state('production');

  /** @type {import('../models/adminStats.js').AdminStatsData | null} */
  let data = $state.raw(null);
  /** @type {import('../models/adminStatsFetch.js').AdminStatsFailure | null} */
  let failure = $state.raw(null);
  let loading = $state(false);
  let scrolled = $state(false);
  let autoOn = $state(true);
  let nextAt = $state(Date.now() + AUTO_MS);
  let nowMs = $state(Date.now());

  let chartView = $state(/** @type {'daily' | 'hourly'} */ ('daily'));
  let chartMetric = $state(/** @type {'dau' | 'minutes' | 'sessions'} */ ('dau'));
  let hourlyMetric = $state(/** @type {'minutes' | 'sessions' | 'installDays'} */ ('minutes'));

  let ready = $derived(status?.ready === true);
  let seq = 0;

  /** @param {boolean} force */
  async function load(force) {
    if (!ready) return;
    const my = ++seq;
    loading = true;
    try {
      const input = parseAdminStatsInput({ days, version, channel, os, arch, environment });
      const next = await fetchAdminStats(client, input, { force });
      if (my !== seq) return;
      data = next;
      failure = null;
    } catch (err) {
      if (my !== seq) return;
      failure = err && typeof err === 'object' && 'fatal' in err ? /** @type {any} */ (err) : normalizeFailure(err);
    } finally {
      if (my === seq) {
        loading = false;
        const wait = failure?.retryAfterMs ?? 0;
        nextAt = Date.now() + Math.max(AUTO_MS, wait);
      }
    }
  }

  // 조건이 바뀌면 다시 조회한다.
  $effect(() => {
    void [days, version, channel, os, arch, environment, ready];
    untrack(() => load(false));
  });

  // 5분마다 자동 갱신(창이 보이고, 설정 오류가 아닐 때만).
  $effect(() => {
    const id = setInterval(() => {
      nowMs = Date.now();
      if (!autoOn || loading || !ready || failure?.fatal) return;
      if (typeof document !== 'undefined' && document.visibilityState !== 'visible') return;
      if (nowMs >= nextAt) load(false);
    }, 1000);
    return () => clearInterval(id);
  });

  // ── 표시 도우미 ──
  let nf = $derived(new Intl.NumberFormat(locale.lang === 'en' ? 'en-US' : 'ko-KR'));
  /** @param {number | null | undefined} v */
  const num = (v) => (v === null || v === undefined || !Number.isFinite(v) ? '—' : nf.format(v));
  /** @param {string} s */
  const camel = (s) => s.replace(/[-_]+([a-zA-Z0-9])/g, (_, c) => c.toUpperCase());
  /** YYYY-MM-DD(한국 날짜) → 12월 8일 / Dec 8 */
  function day(/** @type {string} */ ymd) {
    const d = new Date(`${ymd.slice(0, 10)}T00:00:00Z`);
    if (Number.isNaN(d.getTime())) return ymd;
    return new Intl.DateTimeFormat(locale.lang === 'en' ? 'en-US' : 'ko-KR', { timeZone: 'UTC', month: 'short', day: 'numeric' }).format(d);
  }
  /** ISO 시각 → 한국 날짜 YYYY-MM-DD */
  function kstDate(/** @type {string} */ iso) {
    const ms = Date.parse(iso);
    return Number.isFinite(ms) ? new Date(ms + 9 * 3600_000).toISOString().slice(0, 10) : iso.slice(0, 10);
  }
  function shortDay(/** @type {string} */ ymd) {
    return `${Number(ymd.slice(5, 7))}/${Number(ymd.slice(8, 10))}`;
  }
  function time(/** @type {string | null | undefined} */ iso) {
    const d = new Date(String(iso ?? '').replace(' ', 'T'));
    if (!iso || Number.isNaN(d.getTime())) return t('adminStats.health.none');
    return new Intl.DateTimeFormat(locale.lang === 'en' ? 'en-US' : 'ko-KR', {
      timeZone: 'Asia/Seoul',
      month: 'short',
      day: 'numeric',
      hour: 'numeric',
      minute: '2-digit',
    }).format(d);
  }
  function toolName(/** @type {string} */ id) {
    return TOOL_IDS.includes(id) ? t(`adminStats.tool.${camel(id)}`) : id;
  }
  function channelLabel(/** @type {string} */ c) {
    return t(`adminStats.channel.${camel(c)}`);
  }
  function archLabel(/** @type {string} */ a) {
    return a === 'x86_64' ? t('adminStats.arch.x64') : t('adminStats.arch.arm64');
  }

  // ── 파생 값 ──
  let s = $derived(data?.summary ?? null);
  let observed = $derived((s?.events ?? 0) > 0);
  let today = $derived(data?.daily.at(-1) ?? null);
  let missingDays = $derived(data ? data.daily.filter((d) => !d.events).length : 0);
  let change = $derived(s && s.prevAvgDau > 0 ? Math.round(((s.avgDau - s.prevAvgDau) / s.prevAvgDau) * 100) : null);
  let autostartPct = $derived(s && s.appStarted > 0 ? Math.round((s.appAutostart / s.appStarted) * 100) : null);
  let activeConvPct = $derived(s && s.appStarted > 0 ? Math.min(100, Math.round((s.appActiveDays / s.appStarted) * 100)) : null);
  let observedEvents = $derived(data ? data.eventCoverage.filter((e) => e.observed).length : 0);
  let failedSections = $derived(
    data ? /** @type {const} */ (['hourly', 'workflowDetails', 'uxAndRelease']).filter((k) => data?.sections[k] === 'error') : [],
  );
  let versionOptions = $derived([
    ...new Set([...(data?.versions.map((v) => v.key).filter(isValidVersion) ?? []), ...(version !== 'all' ? [version] : [])]),
  ]);
  let isHourly = $derived(days === 1 || chartView === 'hourly');

  let dailyItems = $derived(
    (data?.daily ?? []).map((d) => ({
      key: d.date,
      axisLabel: shortDay(d.date),
      tipLabel: day(d.date),
      value: d[chartMetric],
    })),
  );
  let hourlyItems = $derived(
    (data?.hourly ?? []).map((h) => ({
      key: String(h.hour),
      axisLabel: String(h.hour),
      tipLabel: t('adminStats.chart.hour', { h: h.hour }),
      value: h[hourlyMetric],
    })),
  );
  let peakHour = $derived(
    (data?.hourly ?? []).reduce((best, h) => (h[hourlyMetric] > (best?.[hourlyMetric] ?? -1) ? h : best), /** @type {any} */ (null)),
  );
  let metricUnit = $derived(
    chartMetric === 'dau' ? t('adminStats.unit.devices') : chartMetric === 'minutes' ? t('adminStats.unit.minutes') : t('adminStats.unit.times'),
  );
  let hourlyUnit = $derived(
    hourlyMetric === 'minutes' ? t('adminStats.unit.minutes') : hourlyMetric === 'sessions' ? t('adminStats.unit.times') : t('adminStats.unit.installDays'),
  );

  let tools = $derived((data?.tools ?? []).filter((x) => TOOL_IDS.includes(x.key)));
  let maxToolMinutes = $derived(Math.max(1, ...tools.map((x) => x.minutes)));

  let versionShares = $derived.by(() => {
    const list = data?.versions ?? [];
    const total = list.reduce((sum, v) => sum + v.minutes, 0);
    if (!total) return [];
    const head = list.slice(0, 5);
    const rest = list.slice(5).reduce((sum, v) => sum + v.minutes, 0);
    const rows = head.map((v) => ({ key: v.key, label: isValidVersion(v.key) ? v.key : t('adminStats.versions.unknown'), minutes: v.minutes }));
    if (rest > 0) rows.push({ key: '__other', label: t('adminStats.versions.other'), minutes: rest });
    return rows.map((r, i) => ({ ...r, pct: Math.round((r.minutes / total) * 100), color: VERSION_COLORS[i % VERSION_COLORS.length] }));
  });

  let autoLeft = $derived.by(() => {
    const sec = Math.max(0, Math.ceil((nextAt - nowMs) / 1000));
    return `${Math.floor(sec / 60)}:${String(sec % 60).padStart(2, '0')}`;
  });

  let periodOptions = $derived(PERIODS.map((p) => ({ value: p, label: t(`adminStats.period.${p}`) })));
  let viewOptions = $derived([
    { value: 'daily', label: t('adminStats.chart.view.daily') },
    { value: 'hourly', label: t('adminStats.chart.view.hourly') },
  ]);
  let dailyMetricOptions = $derived([
    { value: 'dau', label: t('adminStats.metric.dau') },
    { value: 'minutes', label: t('adminStats.metric.minutes') },
    { value: 'sessions', label: t('adminStats.metric.sessions') },
  ]);
  let hourlyMetricOptions = $derived([
    { value: 'minutes', label: t('adminStats.metric.minutes') },
    { value: 'sessions', label: t('adminStats.metric.sessions') },
    { value: 'installDays', label: t('adminStats.metric.installDays') },
  ]);
</script>

<div class="ink-page">
  <PageHeader class="ink-stats-head" icon="bar-chart" title={t('adminStats.title')} subtitle={t('adminStats.subtitle')} {scrolled}>
    {#snippet actions()}
      <button
        type="button"
        class="ink-btn is-sm is-primary ink-focus"
        disabled={!ready || loading}
        onclick={() => load(true)}
      >
        <Icon name="refresh-cw" size={14} />
        {loading ? t('adminStats.refreshing') : t('adminStats.refresh')}
      </button>
    {/snippet}
  </PageHeader>

  <div class="ink-page-body ink-scroll" onscroll={(e) => { scrolled = e.currentTarget.scrollTop > 4; }}>
    <div class="ink-page-inner ink-stats" aria-busy={loading}>
      <div class="ink-stats-progress" data-active={loading} aria-hidden="true"></div>

      {#if status && !ready}
        <Banner kind="problem" message={t(errorMessageKey(status.problem ?? 'UNKNOWN'))} />
      {/if}

      <div class="ink-stats-filters">
        <Segmented options={periodOptions} value={days} label={t('adminStats.aria.period')} compact onChange={(v) => (days = Number(v))} />
        <div class="ink-select-wrap">
          <select class="ink-select ink-focus" aria-label={t('adminStats.aria.version')} bind:value={version}>
            <option value="all">{t('adminStats.filter.versionAll')}</option>
            {#each versionOptions as v (v)}
              <option value={v}>{v}</option>
            {/each}
          </select>
          <span class="ink-select-chevron"><Icon name="chevron-down" size={12} /></span>
        </div>
        <div class="ink-select-wrap">
          <select class="ink-select ink-focus" aria-label={t('adminStats.aria.channel')} bind:value={channel}>
            {#each CHANNELS as c (c)}
              <option value={c}>{c === 'all' ? t('adminStats.filter.channelAll') : channelLabel(c)}</option>
            {/each}
          </select>
          <span class="ink-select-chevron"><Icon name="chevron-down" size={12} /></span>
        </div>
        <div class="ink-select-wrap">
          <select class="ink-select ink-focus" aria-label={t('adminStats.aria.os')} bind:value={os}>
            {#each OS_FILTERS as o (o)}
              <option value={o}>{o === 'all' ? t('adminStats.filter.osAll') : t(`adminStats.os.${o}`)}</option>
            {/each}
          </select>
          <span class="ink-select-chevron"><Icon name="chevron-down" size={12} /></span>
        </div>
        <div class="ink-select-wrap">
          <select class="ink-select ink-focus" aria-label={t('adminStats.aria.arch')} bind:value={arch}>
            {#each ARCH_FILTERS as a (a)}
              <option value={a}>{a === 'all' ? t('adminStats.filter.archAll') : archLabel(a)}</option>
            {/each}
          </select>
          <span class="ink-select-chevron"><Icon name="chevron-down" size={12} /></span>
        </div>
        <div class="ink-select-wrap">
          <select class="ink-select ink-focus" aria-label={t('adminStats.aria.env')} bind:value={environment}>
            {#each ENV_FILTERS as e (e)}
              <option value={e}>{t(`adminStats.env.${e}`)}</option>
            {/each}
          </select>
          <span class="ink-select-chevron"><Icon name="chevron-down" size={12} /></span>
        </div>
      </div>

      <div class="ink-stats-meta" aria-live="polite">
        <span>
          {#if data}
            {data.days === 1
              ? t('adminStats.meta.day', { day: day(data.through) })
              : t('adminStats.meta.range', { from: day(kstDate(data.from)), through: day(data.through) })}
          {:else}
            {t('adminStats.meta.recent', { n: days })}
          {/if}
        </span>
        {#if data}
          <span>
            {t('adminStats.meta.calculated', { time: time(data.calculatedAt) })}{#if data.cached} · {t('adminStats.meta.cached')}{/if}
          </span>
        {/if}
        <button
          type="button"
          class="ink-stats-auto ink-focus"
          aria-pressed={autoOn}
          title={t('adminStats.auto.toggle')}
          onclick={() => {
            autoOn = !autoOn;
            nextAt = Date.now() + AUTO_MS;
          }}
        >
          <span class="ink-stats-auto-dot" data-on={autoOn} aria-hidden="true"></span>
          {autoOn ? t('adminStats.auto.on', { left: autoLeft }) : t('adminStats.auto.off')}
        </button>
      </div>

      {#if environment === 'test'}
        <Banner
          kind="info"
          message={t('adminStats.testBanner')}
          primaryLabel={t('adminStats.backToProd')}
          onPrimary={() => (environment = 'production')}
        />
      {/if}

      {#if failure}
        <div class="ink-stats-alert" role="alert">
          <Icon name="warning" size={16} />
          <div class="ink-stats-alert-body">
            <strong>{data ? t('adminStats.error.staleTitle') : t('adminStats.error.title')}</strong>
            <span>{t(errorMessageKey(failure.code))}</span>
            {#if failure.hint || failure.status}
              <details>
                <summary>{t('adminStats.error.detail', { code: failure.code })}</summary>
                <code>{failure.section ?? ''} {failure.status ?? ''} {failure.hint ?? ''}</code>
              </details>
            {/if}
          </div>
          <button type="button" class="ink-btn is-sm ink-focus" disabled={loading || !ready} onclick={() => load(true)}>
            {t('adminStats.error.retry')}
          </button>
        </div>
      {/if}

      {#if data && failedSections.length > 0}
        <div class="ink-stats-alert" role="status">
          <Icon name="info" size={16} />
          <div class="ink-stats-alert-body">
            <strong>{t('adminStats.partial.title')}</strong>
            <span>{t('adminStats.partial.desc')}</span>
          </div>
          <button type="button" class="ink-btn is-sm ink-focus" disabled={loading} onclick={() => load(false)}>
            {t('adminStats.partial.retry')}
          </button>
        </div>
      {/if}

      {#if !data && loading}
        <p class="ink-stats-loading">{t('adminStats.loading')}</p>
      {/if}

      {#if data && s}
        <div class="ink-stats-content" data-dimmed={loading}>
          <div class="ink-stats-kpis">
            <section class="ink-stats-card is-accent" title={t('adminStats.kpi.dauHelp')}>
              <h3>{days === 1 ? t('adminStats.kpi.todayDau') : t('adminStats.kpi.avgDau')}</h3>
              <p class="ink-stats-value">
                <strong>{observed ? num(days === 1 ? s.todayDau : s.avgDau) : '—'}</strong>
                <small>{t('adminStats.unit.devices')}</small>
              </p>
              <p class="ink-stats-foot">
                {#if days === 1}
                  {t('adminStats.kpi.todayFoot', { n: num(today?.dau ?? 0) })}
                {:else if change === null}
                  {t('adminStats.kpi.dauFoot', { peak: num(s.peakDau), today: num(s.todayDau) })}
                {:else}
                  <span class="ink-stats-delta" data-dir={change > 0 ? 'up' : change < 0 ? 'down' : 'flat'}>
                    {t('adminStats.kpi.dauChange', { pct: `${change > 0 ? '+' : ''}${change}%`, peak: num(s.peakDau) })}
                  </span>
                {/if}
              </p>
            </section>
            <section class="ink-stats-card" title={t('adminStats.kpi.installDaysHelp')}>
              <h3>{t('adminStats.kpi.installDays')}</h3>
              <p class="ink-stats-value">
                <strong>{observed ? num(s.activeInstallDays) : '—'}</strong>
                <small>{t('adminStats.unit.installDays')}</small>
              </p>
              <p class="ink-stats-foot">{t('adminStats.kpi.installDaysFoot', { v: num(s.versionSeen), e: num(s.events) })}</p>
            </section>
            <section class="ink-stats-card" title={t('adminStats.kpi.minutesHelp')}>
              <h3>{t('adminStats.kpi.minutes')}</h3>
              <p class="ink-stats-value">
                <strong>{observed ? num(s.minutes) : '—'}</strong>
                <small>{t('adminStats.unit.minutes')}</small>
              </p>
              <p class="ink-stats-foot">
                {s.activeInstallDays
                  ? t('adminStats.kpi.minutesFoot', { n: num(Math.round(s.minutes / s.activeInstallDays)) })
                  : t('adminStats.kpi.minutesFootEmpty')}
              </p>
            </section>
            <section class="ink-stats-card" title={t('adminStats.kpi.sessionsHelp')}>
              <h3>{t('adminStats.kpi.sessions')}</h3>
              <p class="ink-stats-value">
                <strong>{observed ? num(s.sessions) : '—'}</strong>
                <small>{t('adminStats.unit.times')}</small>
              </p>
              <p class="ink-stats-foot">
                {s.sessions > 0
                  ? t('adminStats.kpi.sessionsFoot', { n: num(Math.max(1, Math.round(s.minutes / s.sessions))) })
                  : t('adminStats.kpi.sessionsFootEmpty')}
              </p>
            </section>
          </div>

          <div class="ink-stats-strip">
            <span>{t('adminStats.strip.appStarted')} <strong>{t('adminStats.strip.timesValue', { n: num(s.appStarted) })}</strong></span>
            <span>{t('adminStats.strip.autostart')} <strong>{autostartPct === null ? '—' : `${autostartPct}%`}</strong></span>
            <span>{t('adminStats.strip.activeConv')} <strong>{activeConvPct === null ? '—' : `${activeConvPct}%`}</strong></span>
            <span>{t('adminStats.strip.tools')} <strong>{t('adminStats.strip.ofValue', { n: data.observedToolsCount, total: 12 })}</strong></span>
            <span>{t('adminStats.strip.events')} <strong>{t('adminStats.strip.ofValue', { n: observedEvents, total: data.eventCoverage.length })}</strong></span>
          </div>

          {#if !observed}
            <Banner kind="info" lead={t('adminStats.empty.title')} message={` ${t('adminStats.empty.desc')}`} />
          {/if}

          <div class="ink-stats-grid">
            <section class="ink-stats-panel">
              <header class="ink-stats-panel-head">
                <div>
                  <h2>{isHourly ? t('adminStats.chart.hourlyTitle') : t('adminStats.chart.dailyTitle')}</h2>
                  <p>{isHourly ? t('adminStats.chart.sub.hourly') : t(`adminStats.chart.sub.${chartMetric}`)}</p>
                </div>
                <div class="ink-stats-panel-tools">
                  {#if days !== 1}
                    <Segmented options={viewOptions} value={chartView} label={t('adminStats.chart.viewAria')} compact onChange={(v) => (chartView = v)} />
                  {/if}
                  {#if isHourly}
                    <Segmented options={hourlyMetricOptions} value={hourlyMetric} label={t('adminStats.chart.metricAria')} compact onChange={(v) => (hourlyMetric = v)} />
                  {:else}
                    <Segmented options={dailyMetricOptions} value={chartMetric} label={t('adminStats.chart.metricAria')} compact onChange={(v) => (chartMetric = v)} />
                  {/if}
                </div>
              </header>

              {#if isHourly && data.sections.hourly === 'error'}
                <p class="ink-stats-empty">{t('adminStats.section.error')}</p>
              {:else if isHourly}
                <div class="ink-stats-chart-summary">
                  <strong>{num(peakHour?.[hourlyMetric] ?? 0)}<small>{hourlyUnit}</small></strong>
                  {#if peakHour}<span class="ink-stats-chip">{t('adminStats.chart.peakHour', { h: peakHour.hour })}</span>{/if}
                </div>
                <StatsChart
                  kind="bar"
                  items={hourlyItems}
                  labelEvery={3}
                  ariaLabel={t('adminStats.chart.hourlyAria', { metric: hourlyUnit })}
                  formatValue={(v) => num(v)}
                />
                <p class="ink-stats-chart-foot">
                  {days === 1 ? t('adminStats.chart.footHourlyToday') : t('adminStats.chart.footHourlyRange', { n: days })}
                </p>
              {:else}
                <div class="ink-stats-chart-summary">
                  <strong>{num(today?.[chartMetric] ?? null)}<small>{metricUnit}</small></strong>
                  <span class="ink-stats-chip">{t('adminStats.chart.todayChip')}</span>
                </div>
                <StatsChart
                  kind="line"
                  items={dailyItems}
                  ariaLabel={t('adminStats.chart.dailyAria', { metric: metricUnit })}
                  formatValue={(v) => num(v)}
                />
                <p class="ink-stats-chart-foot">
                  {t('adminStats.chart.footDaily')}
                  {#if missingDays > 0}<span class="ink-stats-muted"> · {t('adminStats.chart.missingDays', { n: missingDays })}</span>{/if}
                </p>
              {/if}
            </section>

            <section class="ink-stats-panel">
              <header class="ink-stats-panel-head">
                <div>
                  <h2>{t('adminStats.tools.title')}</h2>
                  <p>{t('adminStats.tools.sub')}</p>
                </div>
              </header>
              <p class="ink-stats-coverage">
                <Icon name="layout-grid" size={14} />
                {t('adminStats.tools.coverage', { n: data.observedToolsCount })}
              </p>
              <ol class="ink-stats-rank">
                {#each tools as tool, i (tool.key)}
                  <li>
                    <span class="ink-stats-rank-index">{i + 1}</span>
                    <span class="ink-stats-rank-icon"><Icon name={TOOL_ICONS[tool.key] ?? 'settings'} size={15} /></span>
                    <div class="ink-stats-rank-main">
                      <span class="ink-stats-rank-name">{toolName(tool.key)}</span>
                      <span class="ink-stats-track">
                        <span class="ink-stats-fill" style:width={`${tool.minutes > 0 ? Math.max(3, (tool.minutes / maxToolMinutes) * 100) : 0}%`}></span>
                      </span>
                    </div>
                    <span class="ink-stats-rank-value">
                      <strong>{t('adminStats.tools.minutesValue', { n: num(tool.minutes) })}</strong>
                      <small>{tool.minutes > 0 ? t('adminStats.tools.installDaysValue', { n: num(tool.installDays) }) : t('adminStats.tools.unobserved')}</small>
                    </span>
                  </li>
                {/each}
              </ol>
            </section>
          </div>

          <div class="ink-stats-grid is-bottom">
            <section class="ink-stats-panel">
              <header class="ink-stats-panel-head">
                <div>
                  <h2>{t('adminStats.versions.title')}</h2>
                  <p>{t('adminStats.versions.sub')}</p>
                </div>
              </header>
              {#if versionShares.length === 0}
                <p class="ink-stats-empty">{t('adminStats.versions.empty')}</p>
              {:else}
                <div class="ink-stats-vstrip" role="img" aria-label={t('adminStats.versions.aria')}>
                  {#each versionShares as v (v.key)}
                    <span
                      style:width={`${Math.max(1, v.pct)}%`}
                      style:background={v.color}
                      title={t('adminStats.versions.share', { version: v.label, pct: v.pct, minutes: num(v.minutes) })}
                    ></span>
                  {/each}
                </div>
                <ul class="ink-stats-vlegend">
                  {#each versionShares as v (v.key)}
                    <li><i style:background={v.color}></i>{v.label} <strong>{v.pct}%</strong></li>
                  {/each}
                </ul>
              {/if}
            </section>

            <section class="ink-stats-panel">
              <header class="ink-stats-panel-head">
                <div>
                  <h2>{t('adminStats.health.title')}</h2>
                  <p>{t('adminStats.health.sub', { n: data.eventCoverage.length })}</p>
                </div>
              </header>
              <div class="ink-stats-health">
                <div class="ink-stats-health-item">
                  <span class="ink-stats-health-icon" data-warn={observed && s.errors > 0}>
                    <Icon name={observed && s.errors > 0 ? 'warning-triangle' : 'shield-check'} size={16} />
                  </span>
                  <div>
                    <strong>{observed ? t('adminStats.health.errors', { n: num(s.errors) }) : t('adminStats.health.errorsUnknown')}</strong>
                    <small>{t('adminStats.health.coverage', { n: observedEvents, total: data.eventCoverage.length })}</small>
                  </div>
                </div>
                <div class="ink-stats-health-item">
                  <span class="ink-stats-health-icon"><Icon name="clock" size={16} /></span>
                  <div>
                    <strong>{time(s.lastEvent)}</strong>
                    <small>{t('adminStats.health.lastEvent')}</small>
                  </div>
                </div>
              </div>
            </section>
          </div>

          <details class="ink-stats-table">
            <summary>{t('adminStats.table.toggle')}</summary>
            <div class="ink-stats-table-wrap">
              <table>
                <thead>
                  <tr>
                    <th>{t('adminStats.table.date')}</th>
                    <th>{t('adminStats.table.dau')}</th>
                    <th>{t('adminStats.table.minutes')}</th>
                    <th>{t('adminStats.table.sessions')}</th>
                    <th>{t('adminStats.table.appStarted')}</th>
                    <th>{t('adminStats.table.errors')}</th>
                  </tr>
                </thead>
                <tbody>
                  {#each data.daily as d (d.date)}
                    <tr>
                      <td>{day(d.date)}</td>
                      <td>{num(d.dau)}</td>
                      <td>{#if d.events}{num(d.minutes)}{:else}<span class="ink-stats-muted">{t('adminStats.table.noRecord')}</span>{/if}</td>
                      <td>{num(d.sessions)}</td>
                      <td>{num(d.appStarted)}</td>
                      <td>{num(d.errors)}</td>
                    </tr>
                  {/each}
                </tbody>
              </table>
            </div>
          </details>
        </div>
      {/if}

      {#if status?.keyPath}
        <p class="ink-stats-keyfile">{t('adminStats.keyFile', { path: status.keyPath, id: status.projectId ?? '—' })}</p>
      {/if}
    </div>
  </div>
</div>

<style>
  /* 통계는 표·그래프가 많아 다른 설정 페이지(660px)보다 넓게 쓴다 */
  :global(.ink-page-head.ink-stats-head) {
    max-width: calc(1080px + 56px);
  }
  .ink-stats {
    max-width: 1080px;
    position: relative;
    container-type: inline-size;
    display: flex;
    flex-direction: column;
    gap: 14px;
  }
  .ink-stats-progress {
    position: absolute;
    inset: 0 0 auto 0;
    height: 2px;
    border-radius: 2px;
    background: var(--ink-accent);
    transform: scaleX(0);
    transform-origin: left;
    opacity: 0;
    transition: opacity var(--ink-t-base) var(--ink-ease);
  }
  .ink-stats-progress[data-active='true'] {
    opacity: 1;
    animation: ink-stats-progress 1.4s var(--ink-ease) infinite;
  }
  @keyframes ink-stats-progress {
    0% { transform: scaleX(0.05); }
    60% { transform: scaleX(0.75); }
    100% { transform: scaleX(1); opacity: 0.2; }
  }
  @media (prefers-reduced-motion: reduce) {
    .ink-stats-progress[data-active='true'] { animation: none; transform: scaleX(1); }
  }
  .ink-stats-filters {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px;
  }
  .ink-stats-meta {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 6px 16px;
    font-size: var(--ink-fs-xs);
    color: var(--ink-sub);
  }
  .ink-stats-auto {
    margin-left: auto;
    display: inline-flex;
    align-items: center;
    gap: 6px;
    height: 26px;
    padding: 0 10px;
    border-radius: 999px;
    border: 1px solid var(--ink-btn-border);
    background: var(--ink-btn-sec-bg);
    color: var(--ink-text-2);
    font: inherit;
    font-variant-numeric: tabular-nums;
    cursor: pointer;
  }
  .ink-stats-auto-dot {
    width: 7px;
    height: 7px;
    border-radius: 50%;
    background: var(--ink-line-2);
  }
  .ink-stats-auto-dot[data-on='true'] {
    background: var(--ink-ok);
  }
  .ink-stats-alert {
    display: flex;
    align-items: flex-start;
    gap: 10px;
    padding: 12px 14px;
    border-radius: var(--ink-r-card);
    border: 1px solid var(--ink-banner-problem-border);
    background: var(--ink-group-bg);
    color: var(--ink-text);
    font-size: var(--ink-fs-sm);
  }
  .ink-stats-alert-body {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  .ink-stats-alert-body span {
    color: var(--ink-sub);
  }
  .ink-stats-alert details {
    margin-top: 4px;
    color: var(--ink-sub);
    font-size: var(--ink-fs-xs);
  }
  .ink-stats-alert code {
    display: block;
    margin-top: 4px;
    white-space: pre-wrap;
    word-break: break-all;
  }
  .ink-stats-loading,
  .ink-stats-empty {
    margin: 0;
    padding: 18px 0;
    color: var(--ink-sub);
    font-size: var(--ink-fs-sm);
    text-align: center;
  }
  .ink-stats-content {
    display: flex;
    flex-direction: column;
    gap: 14px;
    transition: opacity var(--ink-t-base) var(--ink-ease);
  }
  .ink-stats-content[data-dimmed='true'] {
    opacity: 0.6;
  }
  .ink-stats-kpis {
    display: grid;
    grid-template-columns: repeat(4, minmax(0, 1fr));
    gap: 10px;
  }
  @container (max-width: 760px) {
    .ink-stats-kpis {
      grid-template-columns: repeat(2, minmax(0, 1fr));
    }
  }
  .ink-stats-card,
  .ink-stats-panel {
    min-width: 0;
    border-radius: var(--ink-r-card);
    border: 1px solid var(--ink-card-border);
    background: var(--ink-group-bg);
    box-shadow: var(--ink-card-shadow);
  }
  .ink-stats-card {
    padding: 14px 16px;
  }
  .ink-stats-card h3 {
    margin: 0;
    font-size: var(--ink-fs-xs);
    font-weight: 600;
    color: var(--ink-sub);
  }
  .ink-stats-value {
    margin: 8px 0 6px;
    display: flex;
    align-items: baseline;
    gap: 4px;
  }
  .ink-stats-value strong {
    font-size: 28px;
    line-height: 1.1;
    font-weight: 700;
    color: var(--ink-text);
    font-variant-numeric: tabular-nums;
  }
  .ink-stats-card.is-accent .ink-stats-value strong {
    color: var(--ink-accent-text);
  }
  .ink-stats-value small {
    font-size: var(--ink-fs-sm);
    color: var(--ink-sub);
  }
  .ink-stats-foot {
    margin: 0;
    font-size: var(--ink-fs-xs);
    color: var(--ink-muted);
  }
  .ink-stats-delta[data-dir='up'] {
    color: var(--ink-ok);
  }
  .ink-stats-delta[data-dir='down'] {
    color: var(--ink-danger-text);
  }
  .ink-stats-strip {
    display: flex;
    flex-wrap: wrap;
    gap: 6px 18px;
    padding: 10px 14px;
    border-radius: var(--ink-r-card);
    border: 1px solid var(--ink-card-border);
    background: var(--ink-raised);
    font-size: var(--ink-fs-xs);
    color: var(--ink-sub);
  }
  .ink-stats-strip strong {
    margin-left: 4px;
    color: var(--ink-text);
    font-variant-numeric: tabular-nums;
  }
  .ink-stats-grid {
    display: grid;
    grid-template-columns: minmax(0, 1.6fr) minmax(0, 1fr);
    gap: 10px;
  }
  .ink-stats-grid.is-bottom {
    grid-template-columns: minmax(0, 1fr) minmax(0, 1fr);
  }
  @container (max-width: 760px) {
    .ink-stats-grid,
    .ink-stats-grid.is-bottom {
      grid-template-columns: minmax(0, 1fr);
    }
  }
  .ink-stats-panel {
    padding: 14px 16px;
    display: flex;
    flex-direction: column;
    gap: 10px;
  }
  .ink-stats-panel-head {
    display: flex;
    flex-wrap: wrap;
    align-items: flex-start;
    justify-content: space-between;
    gap: 8px;
  }
  .ink-stats-panel-head h2 {
    margin: 0;
    font-size: var(--ink-fs-md);
    font-weight: 650;
    color: var(--ink-text);
  }
  .ink-stats-panel-head p {
    margin: 2px 0 0;
    font-size: var(--ink-fs-xs);
    color: var(--ink-sub);
  }
  .ink-stats-panel-tools {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }
  .ink-stats-chart-summary {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .ink-stats-chart-summary strong {
    font-size: 22px;
    font-weight: 700;
    color: var(--ink-text);
    font-variant-numeric: tabular-nums;
  }
  .ink-stats-chart-summary small {
    margin-left: 2px;
    font-size: var(--ink-fs-xs);
    font-weight: 500;
    color: var(--ink-sub);
  }
  .ink-stats-chip {
    padding: 2px 8px;
    border-radius: 999px;
    background: var(--ink-accent-soft);
    color: var(--ink-accent-text);
    font-size: var(--ink-fs-xs);
    font-weight: 600;
  }
  .ink-stats-chart-foot {
    margin: 0;
    font-size: var(--ink-fs-xs);
    color: var(--ink-muted);
  }
  .ink-stats-muted {
    color: var(--ink-muted);
  }
  .ink-stats-coverage {
    margin: 0;
    display: inline-flex;
    align-items: center;
    gap: 6px;
    font-size: var(--ink-fs-xs);
    color: var(--ink-sub);
  }
  .ink-stats-rank {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  .ink-stats-rank li {
    display: grid;
    grid-template-columns: 18px 26px minmax(0, 1fr) auto;
    align-items: center;
    gap: 8px;
    padding: 6px 2px;
    border-bottom: 1px solid var(--ink-row-divider);
  }
  .ink-stats-rank li:last-child {
    border-bottom: none;
  }
  .ink-stats-rank-index {
    font-size: var(--ink-fs-xs);
    color: var(--ink-muted);
    text-align: center;
    font-variant-numeric: tabular-nums;
  }
  .ink-stats-rank-icon {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 26px;
    height: 26px;
    border-radius: 8px;
    background: var(--ink-tile-solid);
    border: 1px solid var(--ink-tile-border);
    color: var(--ink-text-2);
  }
  .ink-stats-rank-main {
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 5px;
  }
  .ink-stats-rank-name {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font-size: var(--ink-fs-sm);
    font-weight: 600;
    color: var(--ink-text);
  }
  .ink-stats-track {
    display: block;
    height: 5px;
    border-radius: 3px;
    background: var(--ink-hair);
    overflow: hidden;
  }
  .ink-stats-fill {
    display: block;
    height: 100%;
    border-radius: 3px;
    background: var(--ink-accent);
  }
  .ink-stats-rank-value {
    display: flex;
    flex-direction: column;
    align-items: flex-end;
    font-variant-numeric: tabular-nums;
  }
  .ink-stats-rank-value strong {
    font-size: var(--ink-fs-sm);
    color: var(--ink-text);
  }
  .ink-stats-rank-value small {
    font-size: var(--ink-fs-xs);
    color: var(--ink-muted);
  }
  .ink-stats-vstrip {
    display: flex;
    height: 12px;
    border-radius: 6px;
    overflow: hidden;
    gap: 2px;
  }
  .ink-stats-vstrip span {
    display: block;
    height: 100%;
  }
  .ink-stats-vlegend {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-wrap: wrap;
    gap: 6px 14px;
    font-size: var(--ink-fs-xs);
    color: var(--ink-sub);
  }
  .ink-stats-vlegend li {
    display: inline-flex;
    align-items: center;
    gap: 5px;
  }
  .ink-stats-vlegend i {
    width: 9px;
    height: 9px;
    border-radius: 3px;
  }
  .ink-stats-vlegend strong {
    color: var(--ink-text);
  }
  .ink-stats-health {
    display: flex;
    flex-direction: column;
    gap: 12px;
  }
  .ink-stats-health-item {
    display: flex;
    align-items: center;
    gap: 10px;
  }
  .ink-stats-health-item div {
    display: flex;
    flex-direction: column;
    gap: 1px;
    min-width: 0;
  }
  .ink-stats-health-item strong {
    font-size: var(--ink-fs-sm);
    color: var(--ink-text);
  }
  .ink-stats-health-item small {
    font-size: var(--ink-fs-xs);
    color: var(--ink-muted);
  }
  .ink-stats-health-icon {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 32px;
    height: 32px;
    border-radius: 10px;
    background: var(--ink-ok-soft);
    color: var(--ink-ok);
    flex: none;
  }
  .ink-stats-health-icon[data-warn='true'] {
    background: var(--ink-accent-soft);
    color: var(--ink-attn);
  }
  .ink-stats-table summary {
    cursor: pointer;
    font-size: var(--ink-fs-sm);
    color: var(--ink-text-2);
  }
  .ink-stats-table-wrap {
    margin-top: 8px;
    overflow-x: auto;
    border-radius: var(--ink-r-card);
    border: 1px solid var(--ink-card-border);
    background: var(--ink-group-bg);
  }
  .ink-stats-table table {
    width: 100%;
    border-collapse: collapse;
    font-size: var(--ink-fs-xs);
    font-variant-numeric: tabular-nums;
  }
  .ink-stats-table th,
  .ink-stats-table td {
    padding: 7px 12px;
    text-align: right;
    border-bottom: 1px solid var(--ink-row-divider);
    white-space: nowrap;
  }
  .ink-stats-table th:first-child,
  .ink-stats-table td:first-child {
    text-align: left;
  }
  .ink-stats-table th {
    color: var(--ink-sub);
    font-weight: 600;
  }
  .ink-stats-keyfile {
    margin: 4px 0 0;
    font-size: var(--ink-fs-xs);
    color: var(--ink-muted);
    word-break: break-all;
  }
</style>
