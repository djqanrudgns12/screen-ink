<script>
  import { untrack } from 'svelte';
  import Banner from '../components/Banner.svelte';
  import PageHeader from '../components/PageHeader.svelte';
  import Segmented from '../components/Segmented.svelte';
  import OverviewTab from '../components/adminStats/OverviewTab.svelte';
  import ToolsTab from '../components/adminStats/ToolsTab.svelte';
  import UxTab from '../components/adminStats/UxTab.svelte';
  import ReleaseTab from '../components/adminStats/ReleaseTab.svelte';
  import SiteTab from '../components/adminStats/SiteTab.svelte';
  import QualityTab from '../components/adminStats/QualityTab.svelte';
  import { archLabel, channelLabel, day, kstDate, num, time } from '../components/adminStats/format.js';
  import Icon from '../icons/Icon.svelte';
  import { t } from '../i18n/index.svelte.js';
  import { ARCH_FILTERS, CHANNELS, ENV_FILTERS, OS_FILTERS, PERIODS, isValidVersion, missingDayCount, parseAdminStatsInput } from '../models/adminStats.js';
  import { errorMessageKey, fetchAdminStats, normalizeFailure, retryAdminStatsSections } from '../models/adminStatsFetch.js';
import { exportAdminStats } from '../models/adminStatsExport.js';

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
  /** @typedef {'overview' | 'tools' | 'ux' | 'release' | 'site' | 'quality'} TabId */

  // 조회 조건(기간은 1·7·30·90일 또는 전체 'all')
  let days = $state(/** @type {import('../models/adminStats.js').PeriodId} */ (7));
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
  /** 지금 조회가 왜 시작됐나: 처음·조건 바뀜·자동·직접 새로고침·실패 항목 다시 */
  let loadingKind = $state(/** @type {'first' | 'filter' | 'auto' | 'manual' | 'retry'} */ ('first'));
  let refreshState = $state(/** @type {'idle' | 'running' | 'done' | 'unchanged' | 'failed'} */ ('idle'));
  let updatedAt = $state(0);
  let loadStartedAt = $state(0);
  let scrolled = $state(false);
  let autoOn = $state(true);
  let nextAt = $state(Date.now() + AUTO_MS);
  let nowMs = $state(Date.now());
  let online = $state(typeof navigator === 'undefined' ? true : navigator.onLine !== false);
  let visible = $state(typeof document === 'undefined' ? true : document.visibilityState !== 'hidden');

  let tab = $state(/** @type {TabId} */ ('overview'));
  let selectedTool = $state('capture_region');
  /** @type {Record<string, boolean>} */
  let helpOpen = $state({});
  let busyExport = $state(false);
  let notice = $state('');
  /** @type {ReturnType<typeof setTimeout> | undefined} */
  let noticeTimer;

  let ready = $derived(status?.ready === true);
  let seq = 0;
  /** @type {ReturnType<typeof setTimeout> | undefined} */
  let refreshResetTimer;

  /** 같은 숫자인지 볼 때 쓰는 요약(집계 시각 등 메타는 뺀다) */
  const signature = (/** @type {any} */ d) =>
    d ? JSON.stringify([d.summary, d.daily, d.hourly, d.tools, d.versions, d.channels, d.errors, d.toolDetails, d.sections, d.degraded, d.site, d.audience, d.updateMetrics]) : '';

  /** @param {'first' | 'filter' | 'auto' | 'manual'} kind */
  async function load(kind) {
    if (!ready) return;
    const my = ++seq;
    const before = signature(data);
    loading = true;
    loadingKind = data ? kind : 'first';
    loadStartedAt = Date.now();
    if (kind === 'manual') setRefresh('running');
    try {
      const input = parseAdminStatsInput({ days, version, channel, os, arch, environment });
      const next = await fetchAdminStats(client, input, { force: kind === 'manual' });
      if (my !== seq) return;
      data = next;
      failure = null;
      updatedAt = Date.now();
      if (kind === 'manual') setRefresh(signature(next) === before ? 'unchanged' : 'done');
    } catch (err) {
      if (my !== seq) return;
      failure = err && typeof err === 'object' && 'fatal' in err ? /** @type {any} */ (err) : normalizeFailure(err);
      if (kind === 'manual') setRefresh('failed');
    } finally {
      if (my === seq) {
        loading = false;
        nextAt = Date.now() + Math.max(AUTO_MS, failure?.retryAfterMs ?? 0);
      }
    }
  }

  /** 실패한 보조 항목만 다시 불러온다(같은 기간·조건). @param {string[]} sections */
  async function retrySections(sections) {
    if (!data || loading) return;
    const my = ++seq;
    const base = data;
    loading = true;
    loadingKind = 'retry';
    loadStartedAt = Date.now();
    try {
      const next = await retryAdminStatsSections(client, base, sections);
      if (my !== seq) return;
      data = next;
      updatedAt = Date.now();
    } catch (err) {
      if (my !== seq) return;
      failure = normalizeFailure(err);
    } finally {
      if (my === seq) loading = false;
    }
  }

  /** @param {'idle' | 'running' | 'done' | 'unchanged' | 'failed'} next */
  function setRefresh(next) {
    refreshState = next;
    clearTimeout(refreshResetTimer);
    if (next !== 'idle' && next !== 'running') refreshResetTimer = setTimeout(() => (refreshState = 'idle'), 2400);
  }

  function resetFilters() {
    version = 'all';
    channel = 'all';
    os = 'all';
    arch = 'all';
    environment = 'production';
  }

  /** 지금 보는 통계를 파일로 저장(저장 위치는 사용자가 고른다) @param {'xlsx' | 'csv' | 'json'} format */
  async function exportAs(format) {
    if (!data || busyExport) return;
    busyExport = true;
    try {
      const res = await exportAdminStats(client, data, format);
      if (res.saved) showNotice(t('adminStats.export.saved', { path: res.path ?? '' }));
    } catch {
      showNotice(t('adminStats.export.failed'));
    } finally {
      busyExport = false;
    }
  }

  /** @param {string} text */
  function showNotice(text) {
    notice = text;
    clearTimeout(noticeTimer);
    noticeTimer = setTimeout(() => (notice = ''), 5000);
  }

  /** 바깥 주소 열기(관리자 통계에서 허용한 주소만 Rust가 연다) @param {string} url */
  function openLink(url) {
    const open = /** @type {any} */ (client).adminStatsOpenLink;
    if (typeof open === 'function') open(url).catch(() => {});
  }

  // 조건이 바뀌면 다시 조회한다.
  let firstLoad = true;
  $effect(() => {
    void [days, version, channel, os, arch, environment, ready];
    untrack(() => {
      load(firstLoad ? 'first' : 'filter');
      firstLoad = false;
    });
  });

  // 5분마다 자동 갱신(창이 보이고, 연결돼 있고, 설정 오류가 아닐 때만).
  $effect(() => {
    const id = setInterval(() => {
      nowMs = Date.now();
      if (!autoOn || loading || !ready || failure?.fatal || !online || !visible) return;
      if (nowMs >= nextAt) load('auto');
    }, 1000);
    return () => clearInterval(id);
  });

  $effect(() => {
    if (typeof window === 'undefined') return;
    const onOnline = () => (online = true);
    const onOffline = () => (online = false);
    const onVis = () => {
      visible = document.visibilityState !== 'hidden';
      // 돌아왔을 때 집계가 5분을 넘겼으면 바로 받는다
      if (visible && autoOn && !loading && ready && !failure?.fatal && Date.now() >= nextAt) load('auto');
    };
    window.addEventListener('online', onOnline);
    window.addEventListener('offline', onOffline);
    document.addEventListener('visibilitychange', onVis);
    return () => {
      window.removeEventListener('online', onOnline);
      window.removeEventListener('offline', onOffline);
      document.removeEventListener('visibilitychange', onVis);
      clearTimeout(refreshResetTimer);
      clearTimeout(noticeTimer);
    };
  });

  // ── 파생 값 ──
  let s = $derived(data?.summary ?? null);
  let observed = $derived((s?.events ?? 0) > 0);
  let today = $derived(data?.daily.at(-1) ?? null);
  let missingDays = $derived(data ? missingDayCount(data) : 0);
  // 전체 기간은 이전 기간이 없다(prevAvgDau null) → 증감 줄을 숨긴다
  let change = $derived(
    s && s.prevAvgDau !== null && s.prevAvgDau > 0 ? Math.round(((s.avgDau - s.prevAvgDau) / s.prevAvgDau) * 100) : null,
  );
  let autostartPct = $derived(s && s.appStarted > 0 ? Math.round((s.appAutostart / s.appStarted) * 100) : null);
  let activeConvPct = $derived(s && s.appStarted > 0 ? Math.min(100, Math.round((s.appActiveDays / s.appStarted) * 100)) : null);
  let observedEvents = $derived(data ? data.eventCoverage.filter((e) => e.observed).length : 0);
  let failedSections = $derived(
    data ? /** @type {const} */ (['hourly', 'workflowDetails', 'uxAndRelease', 'site', 'audience']).filter((k) => data?.sections[k] === 'error') : [],
  );
  let versionOptions = $derived([
    ...new Set([...(data?.versions.map((v) => v.key).filter(isValidVersion) ?? []), ...(version !== 'all' ? [version] : [])]),
  ]);
  let activeFilterCount = $derived(
    (version !== 'all' ? 1 : 0) + (channel !== 'all' ? 1 : 0) + (os !== 'all' ? 1 : 0) + (arch !== 'all' ? 1 : 0) + (environment !== 'production' ? 1 : 0),
  );
  let placeholder = $derived(loading && !!data && loadingKind === 'filter');

  /** @param {number} ms */
  const clock = (ms) => {
    const sec = Math.max(0, Math.ceil(ms / 1000));
    return `${Math.floor(sec / 60)}:${String(sec % 60).padStart(2, '0')}`;
  };

  /** 자동 갱신 표시(점 색·문구) */
  let auto = $derived.by(() => {
    if (!online) return { dot: 'paused', label: t('adminStats.auto.offline') };
    if (failure?.fatal) return { dot: 'error', label: t('adminStats.auto.fatal') };
    if (loading) {
      const label =
        loadingKind === 'manual'
          ? t('adminStats.auto.manual')
          : !data
            ? t('adminStats.auto.first')
            : loadingKind === 'filter'
              ? t('adminStats.auto.newFilter')
              : loadingKind === 'auto'
                ? t('adminStats.meta.syncing')
                : t('adminStats.auto.running');
      return { dot: 'busy', label };
    }
    if (updatedAt > 0 && nowMs - updatedAt < 3_000) return { dot: 'done', label: t('adminStats.auto.justNow') };
    if (!autoOn) return { dot: 'paused', label: t('adminStats.auto.off') };
    if (failure) return { dot: 'error', label: t('adminStats.auto.retryIn', { left: clock(nextAt - nowMs) }) };
    if (!visible) return { dot: 'paused', label: t('adminStats.auto.hidden') };
    return nextAt - nowMs > 1_000
      ? { dot: 'live', label: t('adminStats.auto.on', { left: clock(nextAt - nowMs) }) }
      : { dot: 'live', label: t('adminStats.auto.soon') };
  });

  /** 처음 불러오는 동안의 단계 문구 */
  let loadingStage = $derived.by(() => {
    if (!online) return t('adminStats.loadingStage.offline');
    const elapsed = (nowMs - loadStartedAt) / 1000;
    return elapsed < 3 ? t('adminStats.loadingStage.cache') : elapsed < 15 ? t('adminStats.loadingStage.query') : t('adminStats.loadingStage.slow');
  });

  let refreshLabel = $derived(
    refreshState === 'running'
      ? t('adminStats.refreshing')
      : refreshState === 'done'
        ? t('adminStats.refreshDone')
        : refreshState === 'unchanged'
          ? t('adminStats.refreshUnchanged')
          : refreshState === 'failed'
            ? t('adminStats.refreshFailed')
            : t('adminStats.refresh'),
  );

  let periodOptions = $derived(PERIODS.map((p) => ({ value: p, label: t(`adminStats.period.${p}`) })));

  let tabs = $derived.by(() => {
    if (!data || !s) return [];
    const siteError = data.sections.site === 'error';
    const qualityWarn = s.errors > 0 || failedSections.length > 0;
    return /** @type {Array<{ id: TabId, label: string, badge?: string, warn?: boolean }>} */ ([
      { id: 'overview', label: t('adminStats.tab.overview') },
      { id: 'tools', label: t('adminStats.tab.tools'), badge: `${data.observedToolsCount}/12` },
      { id: 'ux', label: t('adminStats.tab.ux') },
      { id: 'release', label: t('adminStats.tab.release') },
      {
        id: 'site',
        label: t('adminStats.tab.site'),
        badge: data.site ? t('adminStats.tab.badgeTimes', { n: num(data.site.pageviews) }) : siteError ? t('adminStats.tab.badgeError') : undefined,
        warn: siteError,
      },
      {
        id: 'quality',
        label: t('adminStats.tab.quality'),
        badge: qualityWarn ? t('adminStats.tab.badgeCount', { n: num(s.errors) }) : undefined,
        warn: qualityWarn,
      },
    ]);
  });
</script>

{#snippet kpi(/** @type {string} */ id, /** @type {string} */ label, /** @type {string} */ icon, /** @type {number | null} */ value, /** @type {string} */ unit, /** @type {string} */ help, /** @type {import('svelte').Snippet} */ footer, /** @type {boolean} */ accent)}
  <article class="ink-stats-card" class:is-accent={accent}>
    <div class="ink-stats-card-label">
      <span class="ink-stats-card-icon" class:is-accent={accent}><Icon name={icon} size={15} /></span>
      <h3>{label}</h3>
      <button
        type="button"
        class="ink-stats-help ink-focus"
        aria-label={t('adminStats.kpi.helpAria', { label })}
        aria-expanded={helpOpen[id] === true}
        onclick={() => (helpOpen = { ...helpOpen, [id]: !helpOpen[id] })}
      >
        <Icon name="info" size={14} />
      </button>
    </div>
    <p class="ink-stats-value">
      <strong>{value === null ? '—' : num(value)}</strong>
      {#if value !== null && unit}<small>{unit}</small>{/if}
    </p>
    <p class="ink-stats-foot">{@render footer()}</p>
    {#if helpOpen[id]}<p class="ink-stats-help-text">{help}</p>{/if}
  </article>
{/snippet}

<div class="ink-page">
  <PageHeader class="ink-stats-head" icon="bar-chart" title={t('adminStats.title')} subtitle={t('adminStats.subtitle')} {scrolled}>
    {#snippet actions()}
      <button
        type="button"
        class="ink-btn is-sm ink-focus"
        disabled={!data || busyExport}
        title={t('adminStats.export.excelTitle')}
        onclick={() => exportAs('xlsx')}
      >
        <Icon name="save" size={14} />
        {busyExport ? t('adminStats.export.busy') : t('adminStats.export.excel')}
      </button>
      <button type="button" class="ink-btn is-sm ink-focus" disabled={!data || busyExport} onclick={() => exportAs('csv')}>
        {t('adminStats.export.csv')}
      </button>
      <button type="button" class="ink-btn is-sm ink-focus" disabled={!data || busyExport} onclick={() => exportAs('json')}>
        {t('adminStats.export.json')}
      </button>
      <button
        type="button"
        class="ink-btn is-sm is-primary ink-focus ink-stats-refresh"
        data-state={refreshState}
        disabled={!ready || !online || refreshState === 'running'}
        title={online ? t('adminStats.refreshTitle') : t('adminStats.refreshOffline')}
        onclick={() => load('manual')}
      >
        <Icon name={refreshState === 'done' || refreshState === 'unchanged' ? 'check' : refreshState === 'failed' ? 'warning' : 'refresh-cw'} size={14} />
        {refreshLabel}
      </button>
    {/snippet}
  </PageHeader>

  <div class="ink-page-body ink-scroll" onscroll={(e) => { scrolled = e.currentTarget.scrollTop > 4; }}>
    <div class="ink-page-inner ink-stats" aria-busy={loading}>
      <div class="ink-stats-progress" data-active={loading} aria-hidden="true"></div>

      {#if status && !ready}
        <Banner kind="problem" message={t(errorMessageKey(status.problem ?? 'UNKNOWN'))} />
      {/if}

      <div class="ink-stats-toolbar">
        <div class="ink-stats-filters">
          <Segmented
            options={periodOptions}
            value={days}
            label={t('adminStats.aria.period')}
            compact
            onChange={(v) => (days = PERIODS.find((p) => String(p) === String(v)) ?? 7)}
          />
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
          {#if activeFilterCount > 0}
            <button type="button" class="ink-btn is-sm ink-focus ink-stats-reset" onclick={resetFilters}>
              <Icon name="undo" size={13} />
              {t('adminStats.filter.reset', { n: activeFilterCount })}
            </button>
          {/if}
        </div>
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
          <span class="ink-stats-dot" data-state={auto.dot} aria-hidden="true"></span>
          {auto.label}
        </button>
      </div>

      {#if environment === 'test'}
        <Banner kind="info" message={t('adminStats.testBanner')} primaryLabel={t('adminStats.backToProd')} onPrimary={() => (environment = 'production')} />
      {/if}

      <div class="ink-stats-meta" aria-live="polite">
        <span>
          <Icon name="history" size={14} />
          {#if data}
            <b>{data.days === 1 ? t('adminStats.meta.day', { day: day(data.through) }) : t('adminStats.meta.range', { from: day(kstDate(data.from)), through: day(data.through) })}</b>{t('adminStats.meta.kst')}
          {:else}
            {days === 'all' ? t('adminStats.meta.allTime') : t('adminStats.meta.recent', { n: days })}
          {/if}
        </span>
        <span>
          <Icon name="clock" size={14} />
          {#if data}
            {t('adminStats.meta.calculated', { time: time(data.calculatedAt) })}{#if data.cached} · {t('adminStats.meta.cached')}{/if}
          {:else}
            {t('adminStats.meta.checking')}
          {/if}
          {#if loading && data}
            <span class="ink-stats-sync"><span class="ink-stats-dot" data-state="busy" aria-hidden="true"></span>{placeholder ? t('adminStats.auto.newFilter') : t('adminStats.meta.syncing')}</span>
          {/if}
        </span>
      </div>

      {#if notice}
        <p class="ink-stats-notice" role="status">{notice}</p>
      {/if}

      {#if failure}
        <div class="ink-stats-alert" class:is-fatal={failure.fatal} role="alert">
          <Icon name="warning" size={16} />
          <div class="ink-stats-alert-body">
            <strong>{data ? t('adminStats.error.staleTitle') : failure.fatal ? t('adminStats.error.fatalTitle') : t('adminStats.error.title')}</strong>
            <span>{t(errorMessageKey(failure.code))}</span>
            <details>
              <summary>{t('adminStats.error.detail', { code: failure.code })}</summary>
              <pre>{JSON.stringify(failure, null, 2)}</pre>
            </details>
          </div>
          <button type="button" class="ink-btn is-sm ink-focus" disabled={loading || !ready} onclick={() => load('manual')}>
            <Icon name="refresh-cw" size={14} />
            {t('adminStats.error.retry')}
          </button>
        </div>
      {/if}

      {#if data?.degraded && failedSections.length > 0}
        <div class="ink-stats-alert" role="status">
          <Icon name="info" size={16} />
          <div class="ink-stats-alert-body">
            <strong>{t('adminStats.partial.title', { list: failedSections.join(', ') })}</strong>
            <span>{t('adminStats.partial.desc')}</span>
          </div>
          <button type="button" class="ink-btn is-sm ink-focus" disabled={loading} onclick={() => retrySections([...failedSections])}>
            <Icon name="refresh-cw" size={14} />
            {t('adminStats.partial.retry')}
          </button>
        </div>
      {/if}

      {#if !data && loading && !failure?.fatal}
        <div class="ink-stats-loading" role="status">
          <span class="ink-stats-dot" data-state={online ? 'busy' : 'paused'} aria-hidden="true"></span>
          <strong>{loadingStage}</strong>
          <span>{t('adminStats.loadingStage.elapsed', { n: Math.max(0, Math.floor((nowMs - loadStartedAt) / 1000)) })}</span>
        </div>
      {/if}

      {#if data && s}
        <div class="ink-stats-content" data-dimmed={placeholder}>
          <div class="ink-stats-kpis">
            {#snippet dauFoot()}
              {#if days === 1}
                {t('adminStats.kpi.todayFoot', { n: num(today?.dau ?? null) })}
              {:else if change === null}
                {t('adminStats.kpi.dauFoot', { peak: num(s?.peakDau), today: num(s?.todayDau) })}
              {:else}
                <span class="ink-stats-delta" data-dir={change > 0 ? 'up' : change < 0 ? 'down' : 'flat'}>
                  {change > 0 ? '▲ +' : change < 0 ? '▼ ' : ''}{change}%
                </span>
                {t('adminStats.kpi.dauChange', { peak: num(s?.peakDau) })}
              {/if}
            {/snippet}
            {#snippet installFoot()}{t('adminStats.kpi.installDaysFoot', { v: num(s?.versionSeen), e: num(s?.events) })}{/snippet}
            {#snippet minutesFoot()}
              {s?.activeInstallDays ? t('adminStats.kpi.minutesFoot', { n: num(Math.round((s?.minutes ?? 0) / s.activeInstallDays)) }) : t('adminStats.kpi.minutesFootEmpty')}
            {/snippet}
            {#snippet sessionsFoot()}
              {(s?.sessions ?? 0) > 0
                ? t('adminStats.kpi.sessionsFoot', { n: num(Math.max(1, Math.round((s?.minutes ?? 0) / (s?.sessions ?? 1)))) })
                : t('adminStats.kpi.sessionsFootEmpty')}
            {/snippet}
            {@render kpi(
              'dau',
              days === 1 ? t('adminStats.kpi.todayDau') : t('adminStats.kpi.avgDau'),
              'monitor',
              observed ? (days === 1 ? s.todayDau : s.avgDau) : null,
              t('adminStats.unit.devices'),
              t('adminStats.kpi.dauHelp'),
              dauFoot,
              true,
            )}
            {@render kpi('installDays', t('adminStats.kpi.installDays'), 'zap', observed ? s.activeInstallDays : null, t('adminStats.unit.installDays'), t('adminStats.kpi.installDaysHelp'), installFoot, false)}
            {@render kpi('minutes', t('adminStats.kpi.minutes'), 'clock', observed ? s.minutes : null, t('adminStats.unit.minutes'), t('adminStats.kpi.minutesHelp'), minutesFoot, false)}
            {@render kpi('sessions', t('adminStats.kpi.sessions'), 'mouse-pointer-2', observed ? s.sessions : null, t('adminStats.unit.times'), t('adminStats.kpi.sessionsHelp'), sessionsFoot, false)}
          </div>

          <div class="ink-stats-strip">
            <span>{t('adminStats.strip.appStarted')} <strong>{t('adminStats.strip.timesValue', { n: num(s.appStarted) })}</strong></span>
            <span>{t('adminStats.strip.autostart')} <strong>{autostartPct === null ? '—' : `${autostartPct}%`}</strong></span>
            <span>{t('adminStats.strip.activeConv')} <strong>{activeConvPct === null ? '—' : `${activeConvPct}%`}</strong></span>
            <span>{t('adminStats.strip.tools')} <strong>{t('adminStats.strip.ofValue', { n: data.observedToolsCount, total: 12 })}</strong></span>
            <span>{t('adminStats.strip.events')} <strong>{t('adminStats.strip.ofValue', { n: observedEvents, total: data.eventCoverage.length })}</strong></span>
            <span>{t('adminStats.strip.site')} <strong>{data.site ? t('adminStats.strip.timesValue', { n: num(data.site.pageviews) }) : '—'}</strong></span>
          </div>

          {#if !observed}
            <Banner kind="info" lead={t('adminStats.empty.title')} message={` ${t('adminStats.empty.desc')}`} />
          {/if}

          <div class="ink-stats-tabs" role="tablist" aria-label={t('adminStats.aria.tabs')}>
            {#each tabs as item (item.id)}
              <button
                type="button"
                role="tab"
                class="ink-focus"
                aria-selected={tab === item.id}
                onclick={() => (tab = item.id)}
              >
                <span>{item.label}</span>
                {#if item.badge}<span class="ink-stats-tab-badge" class:is-warn={item.warn}>{item.badge}</span>{/if}
              </button>
            {/each}
          </div>

          <div class="ink-stats-tabpanel" role="tabpanel">
            {#key tab}
              {#if tab === 'overview'}
                <OverviewTab
                  {data}
                  {missingDays}
                  retrying={loading}
                  onRetrySection={(sec) => retrySections([sec])}
                  onNavigateTab={(id) => (tab = id)}
                  onSelectTool={(id) => (selectedTool = id)}
                />
              {:else if tab === 'tools'}
                <ToolsTab {data} {selectedTool} onSelectTool={(id) => (selectedTool = id)} retrying={loading} onRetrySection={(sec) => retrySections([sec])} />
              {:else if tab === 'ux'}
                <UxTab {data} retrying={loading} onRetrySection={(sec) => retrySections([sec])} />
              {:else if tab === 'release'}
                <ReleaseTab
                  {data}
                  onSelectVersion={(v) => {
                    version = v;
                    tab = 'overview';
                  }}
                  retrying={loading}
                  onRetrySection={(sec) => retrySections([sec])}
                />
              {:else if tab === 'site'}
                <SiteTab {data} retrying={loading} onRetrySection={(sec) => retrySections([sec])} onOpenLink={openLink} />
              {:else if tab === 'quality'}
                <QualityTab
                  {data}
                  {missingDays}
                  projectId={status?.projectId ?? null}
                  onOpenLink={openLink}
                  retrying={loading}
                  onRetrySection={(sec) => retrySections([sec])}
                />
              {/if}
            {/key}
          </div>
        </div>
      {/if}

      <details class="ink-stats-defs">
        <summary><Icon name="info" size={14} />{t('adminStats.defs.title')}</summary>
        <p>{t('adminStats.defs.p1')}</p>
        <p>{t('adminStats.defs.p2')}</p>
      </details>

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
  .ink-stats-toolbar {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: 8px 12px;
  }
  .ink-stats-filters {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px;
  }
  .ink-stats-reset {
    gap: 4px;
  }
  .ink-stats-meta {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 6px 18px;
    font-size: var(--ink-fs-xs);
    color: var(--ink-sub);
  }
  .ink-stats-meta > span {
    display: inline-flex;
    align-items: center;
    gap: 6px;
  }
  .ink-stats-meta b {
    color: var(--ink-text);
    font-weight: 600;
  }
  .ink-stats-sync {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    margin-left: 6px;
    padding: 1px 8px;
    border-radius: 999px;
    background: var(--ink-accent-soft);
    color: var(--ink-accent-text);
  }
  .ink-stats-auto {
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
    font-size: var(--ink-fs-xs);
    font-variant-numeric: tabular-nums;
    cursor: pointer;
  }
  .ink-stats-dot {
    flex: none;
    width: 7px;
    height: 7px;
    border-radius: 50%;
    background: var(--ink-ok);
  }
  .ink-stats-dot[data-state='busy'] {
    background: var(--ink-accent);
    animation: ink-stats-pulse 1.2s ease-in-out infinite;
  }
  .ink-stats-dot[data-state='done'] {
    background: var(--ink-ok);
  }
  .ink-stats-dot[data-state='error'] {
    background: var(--ink-danger-text);
  }
  .ink-stats-dot[data-state='paused'] {
    background: var(--ink-line-2);
  }
  @keyframes ink-stats-pulse {
    50% { opacity: 0.35; }
  }
  @media (prefers-reduced-motion: reduce) {
    .ink-stats-dot[data-state='busy'] { animation: none; }
  }
  .ink-stats-notice {
    margin: 0;
    padding: 8px 12px;
    border-radius: var(--ink-r-card);
    background: var(--ink-ok-soft);
    color: var(--ink-text);
    font-size: var(--ink-fs-xs);
    word-break: break-all;
  }
  .ink-stats-loading {
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 8px;
    padding: 22px 0;
    font-size: var(--ink-fs-sm);
    color: var(--ink-sub);
  }
  .ink-stats-loading strong {
    color: var(--ink-text);
    font-weight: 600;
  }
  .ink-stats-loading span:last-child {
    font-variant-numeric: tabular-nums;
    color: var(--ink-muted);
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
  .ink-stats-card {
    min-width: 0;
    padding: 14px 16px;
    border-radius: var(--ink-r-card);
    border: 1px solid var(--ink-card-border);
    background: var(--ink-group-bg);
    box-shadow: var(--ink-card-shadow);
  }
  .ink-stats-card-label {
    display: flex;
    align-items: center;
    gap: 7px;
  }
  .ink-stats-card-label h3 {
    flex: 1;
    min-width: 0;
    margin: 0;
    font-size: var(--ink-fs-xs);
    font-weight: 600;
    color: var(--ink-sub);
  }
  .ink-stats-card-icon {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 24px;
    height: 24px;
    border-radius: 7px;
    background: var(--ink-tile-solid);
    border: 1px solid var(--ink-tile-border);
    color: var(--ink-text-2);
    flex: none;
  }
  .ink-stats-card-icon.is-accent {
    background: var(--ink-accent-soft);
    border-color: transparent;
    color: var(--ink-accent-text);
  }
  .ink-stats-help {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 22px;
    height: 22px;
    padding: 0;
    border: none;
    border-radius: 6px;
    background: transparent;
    color: var(--ink-muted);
    cursor: pointer;
  }
  .ink-stats-help[aria-expanded='true'],
  .ink-stats-help:hover {
    color: var(--ink-text);
    background: var(--ink-hover);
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
  .ink-stats-help-text {
    margin: 8px 0 0;
    padding-top: 8px;
    border-top: 1px solid var(--ink-row-divider);
    font-size: var(--ink-fs-xs);
    line-height: 1.5;
    color: var(--ink-sub);
  }
  .ink-stats-delta {
    display: inline-flex;
    align-items: center;
    gap: 2px;
    margin-right: 4px;
    font-weight: 600;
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
  .ink-stats-tabs {
    display: flex;
    gap: 2px;
    overflow-x: auto;
    border-bottom: 1px solid var(--ink-row-divider);
    scrollbar-width: none;
  }
  .ink-stats-tabs button {
    flex: none;
    display: inline-flex;
    align-items: center;
    gap: 6px;
    padding: 9px 12px;
    margin-bottom: -1px;
    border: none;
    border-bottom: 2px solid transparent;
    background: transparent;
    color: var(--ink-sub);
    font: inherit;
    font-size: var(--ink-fs-sm);
    font-weight: 600;
    white-space: nowrap;
    cursor: pointer;
  }
  .ink-stats-tabs button:hover {
    color: var(--ink-text);
  }
  .ink-stats-tabs button[aria-selected='true'] {
    color: var(--ink-accent-text);
    border-bottom-color: var(--ink-accent);
  }
  .ink-stats-tab-badge {
    padding: 0 7px;
    border-radius: 999px;
    background: var(--ink-hair);
    color: var(--ink-sub);
    font-size: var(--ink-fs-xs);
    font-variant-numeric: tabular-nums;
  }
  .ink-stats-tab-badge.is-warn {
    background: var(--ink-accent-soft);
    color: var(--ink-attn);
  }
  .ink-stats-tabpanel {
    display: flex;
    flex-direction: column;
    gap: 14px;
  }
  .ink-stats-defs {
    font-size: var(--ink-fs-xs);
    color: var(--ink-sub);
  }
  .ink-stats-defs summary {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    cursor: pointer;
    color: var(--ink-text-2);
  }
  .ink-stats-defs p {
    margin: 8px 0 0;
    line-height: 1.6;
  }
  .ink-stats-keyfile {
    margin: 0;
    font-size: var(--ink-fs-xs);
    color: var(--ink-muted);
    word-break: break-all;
  }

  /* ── 탭 화면들이 함께 쓰는 모양(전역: 하위 컴포넌트에서도 쓴다) ── */
  .ink-stats :global {
    .ink-stats-grid {
      display: grid;
      grid-template-columns: minmax(0, 1.6fr) minmax(0, 1fr);
      gap: 10px;
    }
    .ink-stats-grid.is-even {
      grid-template-columns: minmax(0, 1fr) minmax(0, 1fr);
    }
    .ink-stats-grid.is-3 {
      grid-template-columns: repeat(3, minmax(0, 1fr));
    }
    .ink-stats-panel {
      min-width: 0;
      padding: 14px 16px;
      display: flex;
      flex-direction: column;
      gap: 10px;
      border-radius: var(--ink-r-card);
      border: 1px solid var(--ink-card-border);
      background: var(--ink-group-bg);
      box-shadow: var(--ink-card-shadow);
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
      align-items: center;
      gap: 6px;
    }
    .ink-stats-subhead {
      margin: 4px 0 0;
      font-size: var(--ink-fs-sm);
      font-weight: 650;
      color: var(--ink-text);
    }
    .ink-stats-link,
    .ink-stats-panel-link {
      display: inline-flex;
      align-items: center;
      gap: 4px;
      padding: 2px 4px;
      border: none;
      border-radius: 6px;
      background: transparent;
      color: var(--ink-accent-text);
      font: inherit;
      font-size: var(--ink-fs-xs);
      font-weight: 600;
      cursor: pointer;
    }
    .ink-stats-panel-link {
      align-self: flex-start;
      margin-top: 2px;
      font-size: var(--ink-fs-sm);
    }
    .ink-stats-link:hover,
    .ink-stats-panel-link:hover {
      background: var(--ink-accent-soft);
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
    .ink-stats-alert.is-fatal {
      border-color: var(--ink-danger-text);
    }
    .ink-stats-alert > .ink-btn {
      flex: none;
      gap: 4px;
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
    .ink-stats-alert pre {
      margin: 4px 0 0;
      white-space: pre-wrap;
      word-break: break-all;
      font-size: var(--ink-fs-xs);
    }
    .ink-stats-empty {
      margin: 0;
      padding: 18px 0;
      color: var(--ink-sub);
      font-size: var(--ink-fs-sm);
      text-align: center;
    }
    .ink-stats-muted {
      color: var(--ink-muted);
    }
    .ink-stats-chip {
      padding: 2px 8px;
      border-radius: 999px;
      background: var(--ink-accent-soft);
      color: var(--ink-accent-text);
      font-size: var(--ink-fs-xs);
      font-weight: 600;
      white-space: nowrap;
    }
    .ink-stats-chart-summary {
      display: flex;
      flex-wrap: wrap;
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
      margin-left: 3px;
      font-size: var(--ink-fs-xs);
      font-weight: 500;
      color: var(--ink-sub);
    }
    .ink-stats-chart-foot {
      display: flex;
      flex-wrap: wrap;
      align-items: center;
      justify-content: space-between;
      gap: 6px;
      margin: 0;
      font-size: var(--ink-fs-xs);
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
    .ink-stats-coverage strong {
      color: var(--ink-text);
    }
    .ink-stats-rank {
      list-style: none;
      margin: 0;
      padding: 0;
      display: flex;
      flex-direction: column;
      gap: 2px;
    }
    .ink-stats-rank > li {
      display: grid;
      grid-template-columns: 18px 26px minmax(0, 1fr) auto;
      align-items: center;
      gap: 8px;
      padding: 6px 2px;
      border-bottom: 1px solid var(--ink-row-divider);
    }
    /* 줄 전체가 단추인 목록(전체 요약·도구 심층): li는 껍데기만 */
    .ink-stats-rank > li:has(> button) {
      display: block;
      padding: 0;
    }
    .ink-stats-rank > li:last-child {
      border-bottom: none;
    }
    .ink-stats-rank-btn {
      width: 100%;
      display: grid;
      grid-template-columns: 18px 26px minmax(0, 1fr) auto;
      align-items: center;
      gap: 8px;
      padding: 6px 2px;
      border: none;
      border-radius: 8px;
      background: transparent;
      color: inherit;
      font: inherit;
      text-align: left;
      cursor: pointer;
    }
    .ink-stats-rank-btn:hover,
    .ink-stats-rank-btn[aria-pressed='true'] {
      background: var(--ink-hover);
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
      min-width: 2px;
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
    .ink-stats-health-item > div {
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
    .ink-stats-table .ink-stats-tbl-wrap {
      margin-top: 8px;
    }
    .ink-stats-tbl-wrap {
      overflow-x: auto;
      border-radius: var(--ink-r-card);
      border: 1px solid var(--ink-card-border);
      background: var(--ink-group-bg);
    }
    .ink-stats-panel .ink-stats-tbl-wrap {
      border-radius: 8px;
      box-shadow: none;
    }
    table.ink-stats-tbl {
      width: 100%;
      border-collapse: collapse;
      font-size: var(--ink-fs-xs);
      font-variant-numeric: tabular-nums;
    }
    .ink-stats-tbl th,
    .ink-stats-tbl td {
      padding: 7px 12px;
      text-align: right;
      border-bottom: 1px solid var(--ink-row-divider);
      white-space: nowrap;
      color: var(--ink-text);
    }
    .ink-stats-tbl tbody tr:last-child td {
      border-bottom: none;
    }
    .ink-stats-tbl th {
      color: var(--ink-sub);
      font-weight: 600;
      background: var(--ink-raised);
    }
    .ink-stats-tbl .is-text {
      text-align: left;
      white-space: normal;
    }
    .ink-stats-states {
      margin: 0;
      display: flex;
      flex-direction: column;
    }
    .ink-stats-state-row {
      display: flex;
      align-items: baseline;
      justify-content: space-between;
      gap: 12px;
      padding: 7px 0;
      border-bottom: 1px solid var(--ink-row-divider);
      font-size: var(--ink-fs-sm);
    }
    .ink-stats-state-row:last-child {
      border-bottom: none;
    }
    .ink-stats-state-row dt {
      color: var(--ink-sub);
    }
    .ink-stats-state-row dd {
      margin: 0;
      color: var(--ink-text);
      font-weight: 600;
      text-align: right;
      font-variant-numeric: tabular-nums;
    }
  }
  @container (max-width: 760px) {
    .ink-stats :global {
      .ink-stats-grid,
      .ink-stats-grid.is-even,
      .ink-stats-grid.is-3 {
        grid-template-columns: minmax(0, 1fr);
      }
    }
  }
</style>
