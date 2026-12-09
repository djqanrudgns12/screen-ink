<script>
  import Panel from './Panel.svelte';
  import SectionError from './SectionError.svelte';
  import Segmented from '../Segmented.svelte';
  import Icon from '../../icons/Icon.svelte';
  import { t } from '../../i18n/index.svelte.js';
  import { EVENT_SPECS } from '../../models/adminStats.js';
  import { num, time, tOr } from './format.js';
  import { eventCategoryLabel, eventLabel } from './labels/events.js';

  /**
   * 사용 통계 › 수집·오류·품질 탭: 섹션별 조회 상태, 오류 합계, 외부 대시보드 바로가기, 36종 이벤트 수신 현황.
   * @type {{
   *   data: import('../../models/adminStats.js').AdminStatsData,
   *   missingDays: number,
   *   projectId?: string | null,
   *   onOpenLink?: (url: string) => void,
   *   retrying?: boolean,
   *   onRetrySection?: (section: string) => void,
   * }}
   */
  let {
    data,
    missingDays,
    projectId = null,
    onOpenLink = () => {},
    retrying = false,
    onRetrySection = () => {},
  } = $props();

  const DASHBOARD_HOST = 'https://us.posthog.com';
  /** 분석 도구에 만들어 둔 이 앱 전용 대시보드(번호 · 문구 키) */
  const DASHBOARDS = Object.freeze([
    { id: '2442582', key: 'daily' },
    { id: '2442585', key: 'tools' },
    { id: '2442588', key: 'ux' },
    { id: '2442589', key: 'release' },
  ]);
  /** 섹션 상태 줄 순서. core는 핵심 집계(summary·daily·breakdown) 묶음이라 늘 정상이다. */
  const SECTION_ROWS = /** @type {const} */ (['core', 'hourly', 'workflowDetails', 'uxAndRelease', 'site', 'audience']);

  let covFilter = $state(/** @type {'all' | 'observed' | 'missing'} */ ('all'));

  /** app_error와 업데이트 실패 코드를 한 표로 합친다 */
  let combinedErrors = $derived.by(() => {
    const list = data.errors.map((e) => ({ source: 'app_error', code: e.code, installDays: e.installDays, count: e.count }));
    for (const u of data.updateActions) {
      if (u.errorCode) {
        list.push({ source: 'update_action', code: `update:${u.errorCode}`, installDays: u.installDays, count: u.count });
      }
    }
    return list;
  });

  let observedCount = $derived(data.eventCoverage.filter((e) => e.observed).length);
  let filteredCoverage = $derived(
    data.eventCoverage.filter((e) => (covFilter === 'all' ? true : covFilter === 'observed' ? e.observed : !e.observed)),
  );
  let timings = $derived(data.queryTimings ?? {});
  let usingFallbackKey = $derived('usingFallbackKey' in data && data.usingFallbackKey === true);

  let covOptions = $derived([
    { value: 'all', label: t('adminStats.qualityTab.coverage.all'), count: data.eventCoverage.length },
    { value: 'observed', label: t('adminStats.qualityTab.coverage.observed'), count: observedCount },
    { value: 'missing', label: t('adminStats.qualityTab.coverage.missing'), count: data.eventCoverage.length - observedCount },
  ]);

  /** @param {typeof SECTION_ROWS[number]} id */
  function sectionStatus(id) {
    return id === 'core' ? 'ok' : data.sections[id];
  }

  /** @param {typeof SECTION_ROWS[number]} id @returns {number | undefined} */
  function sectionMs(id) {
    return id === 'core' ? (timings.summary ?? timings.daily) : timings[id];
  }

  /** @param {string} status */
  function statusText(status) {
    const name = status === 'ok' ? 'ok' : status === 'stale' ? 'stale' : 'error';
    return t(`adminStats.qualityTab.status.${name}`);
  }

  /** @param {string} id */
  function dashboardUrl(id) {
    return `${DASHBOARD_HOST}/project/${encodeURIComponent(String(projectId))}/dashboard/${id}`;
  }
</script>

<div class="ink-quality">
  <div class="ink-stats-grid is-even">
    <Panel
      title={t('adminStats.qualityTab.state.title')}
      subtitle={t('adminStats.qualityTab.state.sub', { id: projectId || '—' })}
    >
      <dl class="ink-stats-states">
        <div class="ink-stats-state-row">
          <dt>{t('adminStats.qualityTab.state.env')}</dt>
          <dd>{tOr(`adminStats.env.${data.environment}`, data.environment)}</dd>
        </div>
        <div class="ink-stats-state-row">
          <dt>{t('adminStats.qualityTab.state.lastEvent')}</dt>
          <dd>{time(data.summary.lastEvent)}</dd>
        </div>
        <div class="ink-stats-state-row">
          <dt>{t('adminStats.qualityTab.state.calculatedAt')}</dt>
          <dd>{time(data.calculatedAt)}</dd>
        </div>
        <div class="ink-stats-state-row">
          <dt>{t('adminStats.qualityTab.state.queriedAt')}</dt>
          <dd>{time(data.queriedAt)}</dd>
        </div>
        <div class="ink-stats-state-row">
          <dt>{t('adminStats.qualityTab.state.missingDays')}</dt>
          <dd>{t('adminStats.qualityTab.state.missingDaysValue', { n: missingDays, days: data.dayCount ?? data.days })}</dd>
        </div>
        <div class="ink-stats-state-row">
          <dt>{t('adminStats.qualityTab.state.apiKey')}</dt>
          <dd>
            {usingFallbackKey
              ? t('adminStats.qualityTab.state.apiKeyFallback')
              : t('adminStats.qualityTab.state.apiKeyDedicated')}
          </dd>
        </div>
      </dl>

      <ul class="ink-quality-sections">
        {#each SECTION_ROWS as id (id)}
          {@const status = sectionStatus(id)}
          {@const ms = sectionMs(id)}
          <li class="ink-quality-section" data-status={status}>
            <div class="ink-quality-section-main">
              <strong>{t(`adminStats.qualityTab.section.${id}`)}</strong>
              <span>
                {typeof ms === 'number'
                  ? t('adminStats.qualityTab.status.lineMs', { status: statusText(status), ms })
                  : t('adminStats.qualityTab.status.line', { status: statusText(status) })}
              </span>
            </div>
            {#if id !== 'core' && status !== 'ok'}
              <button type="button" class="ink-btn is-sm ink-focus" disabled={retrying} onclick={() => onRetrySection(id)}>
                <Icon name="refresh-cw" size={13} />
                {t('adminStats.qualityTab.retry')}
              </button>
            {/if}
          </li>
        {/each}
      </ul>
    </Panel>

    <Panel title={t('adminStats.qualityTab.errors.title')} subtitle={t('adminStats.qualityTab.errors.sub')}>
      {#if combinedErrors.length}
        <div class="ink-stats-tbl-wrap">
          <table class="ink-stats-tbl">
            <thead>
              <tr>
                <th class="is-text">{t('adminStats.qualityTab.errors.colCode')}</th>
                <th>{t('adminStats.qualityTab.errors.colInstallDays')}</th>
                <th>{t('adminStats.qualityTab.errors.colCount')}</th>
              </tr>
            </thead>
            <tbody>
              {#each combinedErrors as e, idx (`${e.source}:${e.code}-${idx}`)}
                <tr>
                  <td class="is-text ink-quality-code">
                    <strong>{e.code}</strong>
                    <small>{e.source}</small>
                  </td>
                  <td>{num(e.installDays)}</td>
                  <td>{t('adminStats.qualityTab.errors.countValue', { n: num(e.count) })}</td>
                </tr>
              {/each}
            </tbody>
          </table>
        </div>
      {:else}
        <p class="ink-stats-empty">
          {data.summary.events > 0 ? t('adminStats.qualityTab.errors.empty') : t('adminStats.qualityTab.errors.noData')}
        </p>
      {/if}
    </Panel>
  </div>

  <Panel title={t('adminStats.qualityTab.dash.title')} subtitle={t('adminStats.qualityTab.dash.sub', { id: projectId || '—' })}>
    <div class="ink-quality-dash">
      {#each DASHBOARDS as d (d.id)}
        <button
          type="button"
          class="ink-quality-dash-item ink-focus"
          disabled={!projectId}
          onclick={() => {
            if (projectId) onOpenLink(dashboardUrl(d.id));
          }}
        >
          <span class="ink-quality-dash-head">
            <strong>{t(`adminStats.qualityTab.dash.${d.key}.title`)}</strong>
            <Icon name="external-link" size={14} />
          </span>
          <small>{t(`adminStats.qualityTab.dash.${d.key}.desc`)}</small>
        </button>
      {/each}
    </div>
    {#if !projectId}
      <p class="ink-stats-chart-foot">{t('adminStats.qualityTab.dash.noProject')}</p>
    {/if}
  </Panel>

  <Panel
    title={t('adminStats.qualityTab.coverage.title', { total: EVENT_SPECS.length })}
    subtitle={t('adminStats.qualityTab.coverage.sub', { total: EVENT_SPECS.length, n: observedCount })}
  >
    {#snippet right()}
      <Segmented
        options={covOptions}
        value={covFilter}
        label={t('adminStats.qualityTab.coverage.filterAria')}
        compact
        onChange={(v) => (covFilter = v)}
      />
    {/snippet}

    {#if data.sections.uxAndRelease === 'error'}
      <SectionError
        section="uxAndRelease"
        message={data.sectionErrors?.uxAndRelease?.message}
        {retrying}
        onRetry={onRetrySection}
      />
    {:else}
      <ul class="ink-quality-cov">
        {#each filteredCoverage as ev (ev.event)}
          <li class="ink-quality-cov-card" data-observed={ev.observed}>
            <div class="ink-quality-cov-top">
              <span class="ink-quality-cov-name">{eventLabel(ev.event)}</span>
              <span class="ink-quality-cov-badge" data-on={ev.observed}>
                {ev.observed
                  ? t('adminStats.qualityTab.coverage.countValue', { n: num(ev.count) })
                  : t('adminStats.qualityTab.coverage.missing')}
              </span>
            </div>
            <code class="ink-quality-cov-event">{ev.event}</code>
            <span class="ink-quality-cov-meta">
              {eventCategoryLabel(ev.category)}{ev.lastSeenAt ? ` · ${time(ev.lastSeenAt)}` : ''}
            </span>
          </li>
        {/each}
      </ul>
    {/if}
  </Panel>
</div>

<style>
  .ink-quality {
    display: flex;
    flex-direction: column;
    gap: 14px;
  }
  /* 섹션별 조회 상태 줄 */
  .ink-quality-sections {
    list-style: none;
    margin: 4px 0 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  .ink-quality-section {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    padding: 8px 12px;
    border-radius: var(--ink-r-ctrl);
    border: 1px solid var(--ink-card-border);
    background: var(--ink-raised);
    font-size: var(--ink-fs-xs);
  }
  .ink-quality-section[data-status='error'] {
    border-color: var(--ink-banner-problem-border);
  }
  .ink-quality-section-main {
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 1px;
  }
  .ink-quality-section-main strong {
    font-weight: 600;
    color: var(--ink-text);
  }
  .ink-quality-section-main span {
    color: var(--ink-muted);
    font-variant-numeric: tabular-nums;
  }
  .ink-quality-section .ink-btn {
    flex: none;
  }
  /* 오류 표: 코드와 구분(출처)을 두 줄로 */
  .ink-quality-code {
    word-break: break-all;
  }
  .ink-quality-code strong,
  .ink-quality-code small {
    display: block;
  }
  .ink-quality-code small {
    font-size: var(--ink-fs-xs);
    font-weight: 400;
    color: var(--ink-muted);
  }
  /* 대시보드 바로가기 */
  .ink-quality-dash {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(185px, 1fr));
    gap: 10px;
  }
  .ink-quality-dash-item {
    display: flex;
    flex-direction: column;
    gap: 4px;
    padding: 12px 13px;
    border-radius: var(--ink-r-card);
    border: 1px solid var(--ink-card-border);
    background: var(--ink-raised);
    color: var(--ink-text);
    font: inherit;
    text-align: left;
    cursor: pointer;
    transition: border-color var(--ink-t-fast) var(--ink-ease);
  }
  .ink-quality-dash-item:hover:not(:disabled) {
    border-color: var(--ink-accent);
  }
  .ink-quality-dash-item:disabled {
    cursor: default;
    opacity: 0.6;
  }
  .ink-quality-dash-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    font-size: var(--ink-fs-sm);
  }
  .ink-quality-dash-head :global(svg) {
    flex: none;
    color: var(--ink-accent-text);
  }
  .ink-quality-dash-item small {
    font-size: var(--ink-fs-xs);
    color: var(--ink-muted);
    line-height: 1.45;
  }
  /* 36종 이벤트 수신 카드 */
  .ink-quality-cov {
    list-style: none;
    margin: 0;
    padding: 0;
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(230px, 1fr));
    gap: 10px;
  }
  .ink-quality-cov-card {
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 4px;
    padding: 10px 12px;
    border-radius: var(--ink-r-card);
    border: 1px solid var(--ink-card-border);
    background: var(--ink-group-bg);
  }
  .ink-quality-cov-card[data-observed='false'] {
    background: var(--ink-raised);
    opacity: 0.82;
  }
  .ink-quality-cov-top {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    font-size: var(--ink-fs-sm);
    font-weight: 650;
    color: var(--ink-text);
  }
  .ink-quality-cov-name,
  .ink-quality-cov-event {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .ink-quality-cov-badge {
    flex: none;
    padding: 2px 7px;
    border-radius: 999px;
    background: var(--ink-chip-bg);
    color: var(--ink-muted);
    font-size: var(--ink-fs-xs);
    font-weight: 600;
    font-variant-numeric: tabular-nums;
  }
  .ink-quality-cov-badge[data-on='true'] {
    background: var(--ink-ok-soft);
    color: var(--ink-ok);
  }
  .ink-quality-cov-event {
    font-family: var(--ink-font-mono);
    font-size: var(--ink-fs-xs);
    color: var(--ink-muted);
  }
  .ink-quality-cov-meta {
    font-size: var(--ink-fs-xs);
    color: var(--ink-sub);
  }
</style>
