<script>
  import Panel from './Panel.svelte';
  import SectionError from './SectionError.svelte';
  import StatsChart from './StatsChart.svelte';
  import Segmented from '../Segmented.svelte';
  import Icon from '../../icons/Icon.svelte';
  import { t } from '../../i18n/index.svelte.js';
  import { day, num, pct1, shortDay } from './format.js';
  import {
    SITE_URL,
    siteDeviceLabel,
    sitePathLabel,
    sitePlacementLabel,
    siteReferrerLabel,
    siteTargetLabel,
  } from './labels/site.js';

  /**
   * 설정 › 사용 통계 › 사이트 유입 탭. 안내 사이트 방문 지표라 앱 필터(버전·채널·OS·Arch)는 적용되지 않는다.
   * 링크는 직접 열지 않고 onOpenLink로 넘긴다(앱 웹뷰는 바깥 주소로 못 나간다).
   * @type {{
   *   data: import('../../models/adminStats.js').AdminStatsData,
   *   retrying?: boolean,
   *   onRetrySection?: (section: string) => void,
   *   onOpenLink?: (url: string) => void,
   * }}
   */
  let { data, retrying = false, onRetrySection = () => {}, onOpenLink = () => {} } = $props();

  /** @typedef {'pageviews' | 'visits' | 'downloadClicks'} SiteMetric */
  /** @type {SiteMetric[]} */
  const METRICS = ['pageviews', 'visits', 'downloadClicks'];
  const SITE_HOST = SITE_URL.replace(/^https?:\/\//, '');
  const PRIVACY_URL = `${SITE_URL}/privacy/`;

  let metric = $state(/** @type {SiteMetric} */ ('pageviews'));

  /** 소수 첫째 자리 비율(전체가 0이면 null) */
  function ratio(/** @type {number} */ part, /** @type {number} */ whole) {
    return whole > 0 ? Math.round((part / whole) * 1000) / 10 : null;
  }

  let site = $derived(data.site);
  /** 92일을 넘는 기간은 일별 그래프·표가 주(월요일 시작) 단위다 */
  let weekly = $derived(data.granularity === 'week');
  let observed = $derived(!!site && (site.pageviews > 0 || site.downloadClicks > 0));
  let change = $derived(
    // 전체 기간은 이전 기간이 없다(prevPageviews null) → 증감 대신 관측 일수를 보인다
    site && site.prevPageviews !== null && site.prevPageviews > 0
      ? Math.round(((site.pageviews - site.prevPageviews) / site.prevPageviews) * 100)
      : null,
  );
  let conversion = $derived(site ? ratio(site.downloadVisits, site.visits) : null);
  let today = $derived(site?.daily.at(-1) ?? null);
  let todayValue = $derived(today ? today[metric] : null);
  let metricLabel = $derived(t(`adminStats.siteTab.metric.${metric}`));
  let metricUnit = $derived(t(`adminStats.siteTab.unit.${metric}`));
  let metricOptions = $derived(METRICS.map((m) => ({ value: m, label: t(`adminStats.siteTab.metric.${m}`) })));
  let chartItems = $derived(
    (site?.daily ?? []).map((d) => ({
      key: d.date,
      axisLabel: shortDay(d.date),
      tipLabel: t(weekly ? 'adminStats.siteTab.chart.tipWeekly' : 'adminStats.siteTab.chart.tip', { day: day(d.date), metric: metricLabel }),
      value: d[metric],
    })),
  );
  // 안내 첫 줄: '{site}' 자리에 사이트 링크를 끼운다
  let noteParts = $derived(t('adminStats.siteTab.note').split('{site}'));

  /** @param {MouseEvent} e @param {string} url */
  function open(e, url) {
    e.preventDefault();
    onOpenLink(url);
  }
</script>

{#snippet kpi(
  /** @type {string} */ label,
  /** @type {number | null} */ value,
  /** @type {string} */ unit,
  /** @type {string} */ foot,
  /** @type {boolean} */ accent,
)}
  <section class="ink-stats-card" class:is-accent={accent}>
    <h3>{label}</h3>
    <p class="ink-stats-value">
      <strong>{num(value)}</strong>
      {#if value !== null}<small>{unit}</small>{/if}
    </p>
    <p class="ink-stats-foot">{foot}</p>
  </section>
{/snippet}

{#snippet rowsTable(
  /** @type {Array<{ key: string, count: number, visits: number }>} */ rows,
  /** @type {string} */ head,
  /** @type {(key: string) => string} */ format,
  /** @type {string} */ countLabel,
  /** @type {string} */ empty,
)}
  {#if rows.length === 0}
    <p class="ink-stats-empty">{empty}</p>
  {:else}
    {@const total = rows.reduce((sum, r) => sum + r.count, 0)}
    <div class="ink-stats-tbl-wrap">
      <table class="ink-stats-tbl">
        <thead>
          <tr>
            <th class="is-text">{head}</th>
            <th>{countLabel}</th>
            <th>{t('adminStats.siteTab.col.visits')}</th>
            <th>{t('adminStats.siteTab.col.share')}</th>
          </tr>
        </thead>
        <tbody>
          {#each rows as r}
            {@const name = format(r.key)}
            <tr>
              <td class="is-text">
                <strong title={r.key}>{name}</strong>
                {#if name !== r.key}<div class="ink-stats-muted site-raw">{r.key}</div>{/if}
              </td>
              <td>{num(r.count)}</td>
              <td>{num(r.visits)}</td>
              <td>{pct1(r.count, total)}</td>
            </tr>
          {/each}
        </tbody>
      </table>
    </div>
  {/if}
{/snippet}

<div class="site-tab">
  {#if !site || data.sections.site === 'error'}
    <Panel title={t('adminStats.siteTab.title')} subtitle={SITE_URL}>
      <SectionError section="site" message={data.sectionErrors?.site?.message} {retrying} onRetry={onRetrySection} />
    </Panel>
  {:else}
    <div class="ink-stats-alert" role="note">
      <Icon name="info" size={16} />
      <div class="ink-stats-alert-body">
        <strong>
          {noteParts[0]}<a class="site-link ink-focus" href={SITE_URL} onclick={(e) => open(e, SITE_URL)}>{SITE_HOST}</a
          >{noteParts[1] ?? ''}
        </strong>
        <span>
          {site.firstObservedDay
            ? t(weekly ? 'adminStats.siteTab.firstObservedWeek' : 'adminStats.siteTab.firstObserved', { day: day(site.firstObservedDay) })
            : t('adminStats.siteTab.notObserved')}
        </span>
      </div>
    </div>

    <div class="ink-stats-kpis">
      {@render kpi(
        t('adminStats.siteTab.metric.pageviews'),
        observed ? site.pageviews : null,
        t('adminStats.siteTab.unit.pageviews'),
        change === null
          ? t('adminStats.siteTab.kpi.observedDays', { n: site.observedDays })
          : t('adminStats.siteTab.kpi.change', { pct: `${change > 0 ? '+' : ''}${change}%` }),
        true,
      )}
      {@render kpi(
        t('adminStats.siteTab.metric.visits'),
        observed ? site.visits : null,
        t('adminStats.siteTab.unit.visits'),
        site.visits > 0
          ? t('adminStats.siteTab.kpi.perVisit', { n: num(Math.round((site.pageviews / site.visits) * 10) / 10) })
          : t('adminStats.siteTab.kpi.perTab'),
        false,
      )}
      {@render kpi(
        t('adminStats.siteTab.metric.downloadClicks'),
        observed ? site.downloadClicks : null,
        t('adminStats.siteTab.unit.downloadClicks'),
        t('adminStats.siteTab.kpi.clickVisits', { n: num(site.downloadVisits) }),
        false,
      )}
      {@render kpi(
        t('adminStats.siteTab.kpi.conversion'),
        observed ? conversion : null,
        '%',
        t('adminStats.siteTab.kpi.conversionFoot'),
        false,
      )}
    </div>

    <div class="ink-stats-grid">
      <Panel
        title={t(weekly ? 'adminStats.siteTab.chart.titleWeekly' : 'adminStats.siteTab.chart.title')}
        subtitle={t(weekly ? 'adminStats.siteTab.chart.subWeekly' : 'adminStats.siteTab.chart.sub')}
      >
        {#snippet right()}
          <Segmented
            options={metricOptions}
            value={metric}
            label={t('adminStats.siteTab.chart.metricAria')}
            compact
            onChange={(v) => (metric = v)}
          />
        {/snippet}
        <div class="ink-stats-chart-summary">
          <strong>{num(todayValue)}<small>{metricUnit}</small></strong>
          <span class="ink-stats-chip">{t(weekly ? 'adminStats.siteTab.chart.liveWeekly' : 'adminStats.siteTab.chart.live')}</span>
        </div>
        <StatsChart
          kind="line"
          items={chartItems}
          ariaLabel={t(weekly ? 'adminStats.siteTab.chart.ariaWeekly' : 'adminStats.siteTab.chart.aria', { metric: metricLabel })}
          formatValue={(v) => num(v)}
        />
      </Panel>

      <Panel title={t('adminStats.siteTab.pages.title')} subtitle={t('adminStats.siteTab.pages.sub')}>
        {@render rowsTable(
          site.pages,
          t('adminStats.siteTab.pages.head'),
          sitePathLabel,
          t('adminStats.siteTab.col.views'),
          t('adminStats.siteTab.pages.empty'),
        )}
      </Panel>
    </div>

    <div class="ink-stats-grid is-even">
      <Panel title={t('adminStats.siteTab.refs.title')} subtitle={t('adminStats.siteTab.refs.sub')}>
        {@render rowsTable(
          site.referrers,
          t('adminStats.siteTab.refs.head'),
          siteReferrerLabel,
          t('adminStats.siteTab.col.views'),
          t('adminStats.siteTab.refs.empty'),
        )}
      </Panel>

      <Panel title={t('adminStats.siteTab.downloads.title')} subtitle={t('adminStats.siteTab.downloads.sub')}>
        {@render rowsTable(
          site.downloadTargets,
          t('adminStats.siteTab.downloads.head'),
          siteTargetLabel,
          t('adminStats.siteTab.col.clicks'),
          t('adminStats.siteTab.downloads.empty'),
        )}
        {#if site.downloadPlacements.length > 0}
          {@render rowsTable(
            site.downloadPlacements,
            t('adminStats.siteTab.downloads.placementHead'),
            sitePlacementLabel,
            t('adminStats.siteTab.col.clicks'),
            '',
          )}
        {/if}
      </Panel>

      <Panel title={t('adminStats.siteTab.devices.title')} subtitle={t('adminStats.siteTab.devices.sub')}>
        {@render rowsTable(
          site.devices,
          t('adminStats.siteTab.devices.head'),
          siteDeviceLabel,
          t('adminStats.siteTab.col.views'),
          t('adminStats.siteTab.devices.empty'),
        )}
      </Panel>

      <Panel title={t('adminStats.siteTab.campaigns.title')} subtitle={t('adminStats.siteTab.campaigns.sub')}>
        {#if site.campaigns.length > 0}
          <div class="ink-stats-tbl-wrap">
            <table class="ink-stats-tbl">
              <thead>
                <tr>
                  <th class="is-text">{t('adminStats.siteTab.campaigns.source')}</th>
                  <th class="is-text">{t('adminStats.siteTab.campaigns.medium')}</th>
                  <th class="is-text">{t('adminStats.siteTab.campaigns.campaign')}</th>
                  <th>{t('adminStats.siteTab.col.views')}</th>
                  <th>{t('adminStats.siteTab.col.visits')}</th>
                </tr>
              </thead>
              <tbody>
                {#each site.campaigns as c}
                  <tr>
                    <td class="is-text"><strong>{c.source}</strong></td>
                    <td class="is-text">{c.medium || '—'}</td>
                    <td class="is-text">{c.campaign || '—'}</td>
                    <td>{num(c.count)}</td>
                    <td>{num(c.visits)}</td>
                  </tr>
                {/each}
              </tbody>
            </table>
          </div>
        {:else}
          <p class="ink-stats-empty">{t('adminStats.siteTab.campaigns.empty')}</p>
        {/if}
      </Panel>
    </div>

    <details class="site-def">
      <summary class="ink-focus">
        <span class="site-chevron"><Icon name="chevron-down" size={16} /></span>
        {t(weekly ? 'adminStats.siteTab.daily.toggleWeekly' : 'adminStats.siteTab.daily.toggle')}
      </summary>
      <div class="ink-stats-tbl-wrap">
        <table class="ink-stats-tbl">
          <thead>
            <tr>
              <th class="is-text">{t(weekly ? 'adminStats.siteTab.daily.weekStart' : 'adminStats.siteTab.daily.date')}</th>
              <th>{t('adminStats.siteTab.metric.pageviews')}</th>
              <th>{t('adminStats.siteTab.metric.visits')}</th>
              <th>{t('adminStats.siteTab.metric.downloadClicks')}</th>
              <th>{t('adminStats.siteTab.daily.clickVisits')}</th>
            </tr>
          </thead>
          <tbody>
            {#each site.daily as d (d.date)}
              <tr>
                <td class="is-text">{day(d.date)}</td>
                <td>
                  {#if d.pageviews === null}
                    <span class="ink-stats-muted">{t('adminStats.siteTab.daily.noRecord')}</span>
                  {:else}
                    {num(d.pageviews)}
                  {/if}
                </td>
                <td>{num(d.visits)}</td>
                <td>{num(d.downloadClicks)}</td>
                <td>{num(d.downloadVisits)}</td>
              </tr>
            {/each}
          </tbody>
        </table>
      </div>
    </details>

    <details class="site-def">
      <summary class="ink-focus">
        <Icon name="compass" size={16} />
        {t('adminStats.siteTab.def.title')}
      </summary>
      <p>{t('adminStats.siteTab.def.p1')}</p>
      <p>
        {t('adminStats.siteTab.def.p2')}
        <a class="site-link site-privacy ink-focus" href={PRIVACY_URL} onclick={(e) => open(e, PRIVACY_URL)}>
          {t('adminStats.siteTab.def.privacy')}
          <Icon name="external-link" size={14} />
        </a>
      </p>
    </details>
  {/if}
</div>

<style>
  .site-tab {
    display: flex;
    flex-direction: column;
    gap: 14px;
    min-width: 0;
  }

  /* 숫자 카드(전체 요약 화면과 같은 모양) */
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

  /* 표 첫 칸 아래 원래 값(이름표와 다를 때만) */
  .site-raw {
    font-size: var(--ink-fs-xs);
    word-break: break-all;
  }

  .site-link {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    color: var(--ink-accent-text);
    font-weight: 600;
    text-decoration: none;
    border-radius: 4px;
  }
  .site-link:hover {
    text-decoration: underline;
  }
  .site-privacy {
    margin-left: 6px;
  }

  /* 접어 두는 표·집계 기준 */
  .site-def {
    border-top: 1px solid var(--ink-row-divider);
    padding-top: 12px;
    color: var(--ink-sub);
    font-size: var(--ink-fs-xs);
    line-height: 1.75;
  }
  .site-def summary {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    cursor: pointer;
    list-style: none;
    border-radius: 4px;
    font-size: var(--ink-fs-sm);
    font-weight: 600;
    color: var(--ink-text-2);
  }
  .site-def summary::-webkit-details-marker {
    display: none;
  }
  .site-def summary:hover {
    color: var(--ink-text);
  }
  .site-def p {
    margin: 8px 0 0;
    max-width: 860px;
  }
  .site-def .ink-stats-tbl-wrap {
    margin-top: 8px;
  }
  .site-chevron {
    display: inline-flex;
    transition: transform var(--ink-t-base) var(--ink-ease);
  }
  .site-def:global([open]) > summary > .site-chevron {
    transform: rotate(180deg);
  }
  @media (prefers-reduced-motion: reduce) {
    .site-chevron {
      transition: none;
    }
  }
</style>
