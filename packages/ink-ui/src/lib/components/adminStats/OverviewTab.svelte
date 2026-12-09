<script>
  import Segmented from '../Segmented.svelte';
  import Icon from '../../icons/Icon.svelte';
  import { t } from '../../i18n/index.svelte.js';
  import Panel from './Panel.svelte';
  import SectionError from './SectionError.svelte';
  import ShareStrip from './ShareStrip.svelte';
  import StatsChart from './StatsChart.svelte';
  import AudienceSection from './AudienceSection.svelte';
  import { TOOL_ICONS, day, num, shortDay, time, toolName } from './format.js';

  /**
   * 사용 통계 › 전체 요약: 일별·시간대별 그래프, 도구 순위(상위 7), 버전 비중, 수집 상태, 일별 표.
   * @type {{
   *   data: import('../../models/adminStats.js').AdminStatsData,
   *   missingDays: number,
   *   retrying?: boolean,
   *   onRetrySection?: (section: string) => void,
   *   onNavigateTab?: (tab: 'tools' | 'ux' | 'release' | 'quality') => void,
   *   onSelectTool?: (id: string) => void,
   * }}
   */
  let { data, missingDays, retrying = false, onRetrySection = () => {}, onNavigateTab = () => {}, onSelectTool = () => {} } = $props();

  let chartView = $state(/** @type {'auto' | 'hourly'} */ ('auto'));
  let chartMetric = $state(/** @type {'dau' | 'minutes' | 'sessions'} */ ('dau'));
  let hourlyMetric = $state(/** @type {'minutes' | 'sessions' | 'installDays'} */ ('minutes'));

  let isHourly = $derived(data.days === 1 || chartView === 'hourly');
  /** 92일을 넘는 기간은 일별 그래프·표를 주(월요일 시작) 단위로 묶는다 */
  let weekly = $derived(data.granularity === 'week');
  let today = $derived(data.daily.at(-1) ?? null);
  let s = $derived(data.summary);
  let observed = $derived(s.events > 0);
  let maxToolMinutes = $derived(Math.max(1, ...data.tools.map((x) => x.minutes)));
  let observedEvents = $derived(data.eventCoverage.filter((e) => e.observed).length);
  let peakHour = $derived(
    data.hourly.reduce((best, h) => (h[hourlyMetric] > best[hourlyMetric] ? h : best), data.hourly[0] ?? { hour: 0, minutes: 0, sessions: 0, installDays: 0 }),
  );

  /** @param {'dau' | 'minutes' | 'sessions'} m */
  const dailyUnit = (m) => (m === 'dau' ? t('adminStats.unit.devices') : m === 'minutes' ? t('adminStats.unit.minutes') : t('adminStats.unit.times'));
  /** @param {'minutes' | 'sessions' | 'installDays'} m */
  const hourlyUnit = (m) => (m === 'minutes' ? t('adminStats.unit.minutes') : m === 'sessions' ? t('adminStats.unit.times') : t('adminStats.unit.installDays'));
  const pad = (/** @type {number} */ h) => String(h).padStart(2, '0');

  let dailyItems = $derived(
    data.daily.map((d) => ({
      key: d.date,
      axisLabel: shortDay(d.date),
      tipLabel: t(weekly ? 'adminStats.chart.weekTip' : 'adminStats.chart.dayTip', { day: day(d.date) }),
      value: d[chartMetric],
    })),
  );
  let hourlyItems = $derived(
    data.hourly.map((h) => ({
      key: String(h.hour),
      axisLabel: t('adminStats.chart.hourAxis', { h: h.hour }),
      tipLabel: t('adminStats.chart.hour', { from: `${pad(h.hour)}:00`, to: `${pad(h.hour)}:59` }),
      value: h[hourlyMetric],
    })),
  );
  let versionItems = $derived(data.versions.map((v) => ({ key: v.key, label: v.key, value: v.minutes })));

  let viewOptions = $derived([
    { value: 'auto', label: t(weekly ? 'adminStats.chart.view.weekly' : 'adminStats.chart.view.daily') },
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

<div class="ink-stats-grid">
  <Panel
    title={isHourly ? t('adminStats.chart.hourlyTitle') : weekly ? t('adminStats.chart.weeklyTitle') : t('adminStats.chart.dailyTitle')}
    subtitle={isHourly
      ? t('adminStats.chart.sub.hourly')
      : weekly && chartMetric === 'dau'
        ? t('adminStats.chart.sub.dauWeekly')
        : t(`adminStats.chart.sub.${chartMetric}`)}
  >
    {#snippet right()}
      {#if data.days !== 1}
        <Segmented options={viewOptions} value={chartView} label={t('adminStats.chart.viewAria')} compact onChange={(v) => (chartView = v)} />
      {/if}
      {#if isHourly}
        <Segmented options={hourlyMetricOptions} value={hourlyMetric} label={t('adminStats.chart.metricAria')} compact onChange={(v) => (hourlyMetric = v)} />
      {:else}
        <Segmented options={dailyMetricOptions} value={chartMetric} label={t('adminStats.chart.metricAria')} compact onChange={(v) => (chartMetric = v)} />
      {/if}
    {/snippet}

    {#if isHourly && data.sections.hourly === 'error'}
      <SectionError section="hourly" message={data.sectionErrors?.hourly?.message} {retrying} onRetry={onRetrySection} />
    {:else if isHourly}
      <div class="ink-stats-chart-summary">
        <strong>{num(peakHour[hourlyMetric])}<small>{hourlyUnit(hourlyMetric)} {t('adminStats.chart.peakHour', { h: peakHour.hour })}</small></strong>
        <span class="ink-stats-chip">{t('adminStats.chart.hourlyChip')}</span>
      </div>
      <StatsChart
        kind="bar"
        items={hourlyItems}
        labelEvery={3}
        ariaLabel={t('adminStats.chart.hourlyAria', { metric: t(`adminStats.metric.${hourlyMetric}`) })}
        formatValue={(v) => num(v)}
      />
      <div class="ink-stats-chart-foot">
        <span>{data.days === 1 ? t('adminStats.chart.footHourlyToday') : t('adminStats.chart.footHourlyRange', { n: data.dayCount })}</span>
      </div>
    {:else}
      <div class="ink-stats-chart-summary">
        <strong>{num(today?.[chartMetric] ?? null)}<small>{dailyUnit(chartMetric)}</small></strong>
        <span class="ink-stats-chip">{t(weekly ? 'adminStats.chart.thisWeekChip' : 'adminStats.chart.todayChip')}</span>
      </div>
      <StatsChart
        kind="line"
        items={dailyItems}
        ariaLabel={t(weekly ? 'adminStats.chart.weeklyAria' : 'adminStats.chart.dailyAria', { metric: t(`adminStats.metric.${chartMetric}`) })}
        formatValue={(v) => num(v)}
      />
      <div class="ink-stats-chart-foot">
        <span>{t(weekly ? 'adminStats.chart.footWeekly' : 'adminStats.chart.footDaily')}</span>
        {#if missingDays > 0}
          <button type="button" class="ink-stats-link ink-focus" onclick={() => onNavigateTab('quality')}>
            {t('adminStats.chart.missingDays', { n: missingDays })}
            <Icon name="arrow-right" size={13} />
          </button>
        {/if}
      </div>
    {/if}
  </Panel>

  <Panel title={t('adminStats.tools.title')} subtitle={t('adminStats.tools.sub')}>
    <p class="ink-stats-coverage">
      <Icon name="layout-grid" size={14} />
      <span>{t('adminStats.tools.coverage')} <strong>{t('adminStats.tools.coverageValue', { n: data.observedToolsCount })}</strong></span>
    </p>
    <ol class="ink-stats-rank">
      {#each data.tools.slice(0, 7) as tool, i (tool.key)}
        <li>
          <button
            type="button"
            class="ink-stats-rank-btn ink-focus"
            onclick={() => {
              onSelectTool(tool.key);
              onNavigateTab('tools');
            }}
          >
            <span class="ink-stats-rank-index">{i + 1}</span>
            <span class="ink-stats-rank-icon"><Icon name={TOOL_ICONS[tool.key] ?? 'settings'} size={15} /></span>
            <span class="ink-stats-rank-main">
              <span class="ink-stats-rank-name" title={toolName(tool.key)}>{toolName(tool.key)}</span>
              <span class="ink-stats-track">
                <span class="ink-stats-fill" style:width={`${tool.minutes > 0 ? Math.max(3, (tool.minutes / maxToolMinutes) * 100) : 0}%`}></span>
              </span>
            </span>
            <span class="ink-stats-rank-value">
              <strong>{t('adminStats.tools.minutesValue', { n: tool.minutes > 0 ? num(tool.minutes) : '0' })}</strong>
              <small>{tool.minutes > 0 ? t('adminStats.tools.installDaysValue', { n: num(tool.installDays) }) : t('adminStats.tools.unobserved')}</small>
            </span>
          </button>
        </li>
      {/each}
    </ol>
    <button type="button" class="ink-stats-panel-link ink-focus" onclick={() => onNavigateTab('tools')}>
      {t('adminStats.tools.more')}
      <Icon name="arrow-right" size={14} />
    </button>
  </Panel>
</div>

<div class="ink-stats-grid is-even">
  <Panel title={t('adminStats.versions.title')} subtitle={t('adminStats.versions.sub')}>
    {#snippet right()}
      <button type="button" class="ink-stats-link ink-focus" onclick={() => onNavigateTab('release')}>
        {t('adminStats.versions.more')}
        <Icon name="arrow-right" size={13} />
      </button>
    {/snippet}
    <ShareStrip items={versionItems} ariaLabel={t('adminStats.versions.aria')} unit={t('adminStats.unit.minutes')} emptyText={t('adminStats.versions.empty')} />
  </Panel>

  <Panel title={t('adminStats.health.title')} subtitle={t('adminStats.health.sub', { n: data.eventCoverage.length })}>
    {#snippet right()}
      <button type="button" class="ink-stats-link ink-focus" onclick={() => onNavigateTab('quality')}>
        {t('adminStats.health.more')}
        <Icon name="arrow-right" size={13} />
      </button>
    {/snippet}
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
  </Panel>
</div>

<AudienceSection {data} {retrying} {onRetrySection} />

<details class="ink-stats-table">
  <summary>{t(weekly ? 'adminStats.table.toggleWeekly' : 'adminStats.table.toggle')}</summary>
  <div class="ink-stats-tbl-wrap">
    <table class="ink-stats-tbl">
      <thead>
        <tr>
          <th class="is-text">{t(weekly ? 'adminStats.table.weekStart' : 'adminStats.table.date')}</th>
          <th>{t(weekly ? 'adminStats.table.dauAvg' : 'adminStats.table.dau')}</th>
          <th>{t('adminStats.table.alive')}</th>
          <th>{t('adminStats.table.minutes')}</th>
          <th>{t('adminStats.table.sessions')}</th>
          <th>{t('adminStats.table.appStarted')}</th>
          <th>{t('adminStats.table.errors')}</th>
        </tr>
      </thead>
      <tbody>
        {#each data.daily as d (d.date)}
          <tr>
            <td class="is-text">{day(d.date)}</td>
            <td>{num(d.dau)}</td>
            <td>{num(d.alive ?? null)}</td>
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
