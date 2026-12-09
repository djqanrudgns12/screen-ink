<script>
  import { t } from '../../i18n/index.svelte.js';
  import Panel from './Panel.svelte';
  import SectionError from './SectionError.svelte';
  import { day, num } from './format.js';

  /**
   * 사용 통계 › 고유 이용자·설치 기반·재방문·유지율·L7/L28(집계 계약 v2).
   * @type {{
   *   data: import('../../models/adminStats.js').AdminStatsData,
   *   retrying?: boolean,
   *   onRetrySection?: (section: string) => void,
   * }}
   */
  let { data, retrying = false, onRetrySection = () => {} } = $props();

  let aud = $derived(data.audience);
  let audError = $derived(data.sections?.audience === 'error');
  let audMessage = $derived(data.sectionErrors?.audience?.message ?? '');
  let maxReturn = $derived(Math.max(1, ...(aud?.returnBreakdown.map((r) => r.count) ?? [1])));
  let maxL7 = $derived(Math.max(1, ...(aud?.frequency.l7.map((b) => b.count) ?? [1])));
  let maxL28 = $derived(Math.max(1, ...(aud?.frequency.l28.map((b) => b.count) ?? [1])));
</script>

<Panel title={t('adminStats.audience.title')} subtitle={t('adminStats.audience.sub')}>
  {#if audError}
    <SectionError section="audience" message={audMessage} {retrying} onRetry={onRetrySection} />
  {:else if !aud || !aud.hasV2Data}
    <p class="ink-stats-empty">{t('adminStats.audience.noRecord')}</p>
  {:else}
    <div class="ink-aud-wrap">
      <div class="ink-aud-cards">
        <div class="ink-aud-card">
          <div class="ink-aud-card-head">
            <span>{t('adminStats.audience.uniqueActive')}</span>
            {#if aud.coverage.partial && aud.coverage.legacyPct !== null}
              <span class="ink-aud-partial">{t('adminStats.audience.partialBadge', { n: aud.coverage.legacyPct })}</span>
            {/if}
          </div>
          <strong>
            {aud.uniqueActive === null ? t('adminStats.audience.noRecord') : `${num(aud.uniqueActive)}${t('adminStats.audience.unitDevices')}`}
          </strong>
          <small>
            {data.days === 'all'
              ? t('adminStats.audience.uniqueActiveAllSub')
              : t('adminStats.audience.uniqueActiveWindowSub', { days: data.dayCount })}
            {#if aud.coverage.pct !== null}
              · {t('adminStats.audience.coverageLine', { pct: aud.coverage.pct, v2: num(aud.coverage.v2Events), total: num(aud.coverage.totalEvents) })}
            {/if}
          </small>
        </div>

        <div class="ink-aud-card">
          <div class="ink-aud-card-head">
            <span>{t('adminStats.audience.aliveUnique')}</span>
            {#if aud.alive.coverage.partial && aud.alive.coverage.legacyPct !== null}
              <span class="ink-aud-partial">{t('adminStats.audience.partialBadge', { n: aud.alive.coverage.legacyPct })}</span>
            {/if}
          </div>
          <strong>
            {aud.alive.hasData && aud.alive.uniqueDevices !== null
              ? `${num(aud.alive.uniqueDevices)}${t('adminStats.audience.unitDevices')}`
              : t('adminStats.audience.noRecord')}
          </strong>
          <small>{t('adminStats.audience.aliveSub', { today: num(aud.alive.todayAlive) })}</small>
        </div>

        <div class="ink-aud-card">
          <div class="ink-aud-card-head">
            <span>{t('adminStats.audience.calWeek')}</span>
            {#if aud.calendarWeek.coverage.partial && aud.calendarWeek.coverage.legacyPct !== null}
              <span class="ink-aud-partial">{t('adminStats.audience.partialBadge', { n: aud.calendarWeek.coverage.legacyPct })}</span>
            {/if}
          </div>
          <strong>
            {aud.calendarWeek.uniqueActive !== null
              ? `${num(aud.calendarWeek.uniqueActive)}${t('adminStats.audience.unitDevices')}`
              : t('adminStats.audience.noRecord')}
          </strong>
          <small>{t('adminStats.audience.calWeekSub', { start: day(aud.calendarWeek.weekStart) })}</small>
        </div>

        <div class="ink-aud-card">
          <div class="ink-aud-card-head">
            <span>{t('adminStats.audience.calMonth')}</span>
            {#if aud.calendarMonth.coverage.partial && aud.calendarMonth.coverage.legacyPct !== null}
              <span class="ink-aud-partial">{t('adminStats.audience.partialBadge', { n: aud.calendarMonth.coverage.legacyPct })}</span>
            {/if}
          </div>
          <strong>
            {aud.calendarMonth.uniqueActive !== null
              ? `${num(aud.calendarMonth.uniqueActive)}${t('adminStats.audience.unitDevices')}`
              : t('adminStats.audience.noRecord')}
          </strong>
          <small>{t('adminStats.audience.calMonthSub', { start: day(aud.calendarMonth.monthStart) })}</small>
        </div>

        <div class="ink-aud-card">
          <div class="ink-aud-card-head">
            <span>{t('adminStats.audience.stickiness')}</span>
            {#if aud.stickiness.coverage28.partial && aud.stickiness.coverage28.legacyPct !== null}
              <span class="ink-aud-partial">{t('adminStats.audience.partialBadge', { n: aud.stickiness.coverage28.legacyPct })}</span>
            {/if}
          </div>
          <strong>
            {aud.stickiness.pct !== null ? `${aud.stickiness.pct}%` : t('adminStats.audience.noRecord')}
          </strong>
          <small>{t('adminStats.audience.stickinessSub', { today: num(aud.stickiness.todayActive), r28: num(aud.stickiness.rolling28Unique) })}</small>
        </div>
      </div>

      {#if data.days === 'all'}
        <div class="ink-aud-origins">
          <span class="ink-aud-origins-label">{t('adminStats.audience.originTitle')}</span>
          <span>{t('adminStats.audience.origin.fresh')}: <strong>{num(aud.origins.fresh)}</strong></span>
          <span>{t('adminStats.audience.origin.upgrade')}: <strong>{num(aud.origins.upgrade)}</strong></span>
          <span>{t('adminStats.audience.origin.reset')}: <strong>{num(aud.origins.reset)}</strong></span>
        </div>
      {/if}

      <div class="ink-stats-grid is-even">
        <div class="ink-aud-block">
          <div class="ink-aud-block-head">
            <h3>{t('adminStats.audience.returnTitle')}</h3>
            <small>{t('adminStats.audience.returnSub')}</small>
          </div>
          <ul class="ink-aud-bars">
            {#each aud.returnBreakdown as row (row.key)}
              <li>
                <div class="ink-aud-bar-head">
                  <span>{t(`adminStats.audience.return.${row.key === 'long_dormant' ? 'longDormant' : row.key}`)}</span>
                  <strong>{num(row.count)}</strong>
                </div>
                <span class="ink-stats-track">
                  <span class="ink-stats-fill" style:width={`${row.count > 0 ? Math.max(3, Math.round((row.count / maxReturn) * 100)) : 0}%`}></span>
                </span>
              </li>
            {/each}
          </ul>
        </div>

        <div class="ink-aud-block">
          <div class="ink-aud-block-head">
            <h3>{t('adminStats.audience.retentionTitle')}</h3>
            <small>{t('adminStats.audience.retentionSub')}</small>
          </div>
          <div class="ink-stats-tbl-wrap">
            <table class="ink-stats-tbl">
              <thead>
                <tr>
                  <th class="is-text">{t('adminStats.audience.retentionColDay')}</th>
                  <th>{t('adminStats.audience.retentionColCohort')}</th>
                  <th>{t('adminStats.audience.retentionColRetained')}</th>
                  <th>{t('adminStats.audience.retentionColRate')}</th>
                </tr>
              </thead>
              <tbody>
                {#each aud.retention as r (r.day)}
                  <tr>
                    <td class="is-text"><strong>D{r.day}</strong></td>
                    <td>{r.cohortSize === null ? t('adminStats.audience.retentionImmature') : num(r.cohortSize)}</td>
                    <td>{r.retained === null ? '—' : num(r.retained)}</td>
                    <td>{r.rate === null ? '—' : `${r.rate}%`}</td>
                  </tr>
                {/each}
              </tbody>
            </table>
          </div>
        </div>
      </div>

      <div class="ink-stats-grid is-even">
        <div class="ink-aud-block">
          <div class="ink-aud-block-head">
            <h3>{t('adminStats.audience.freqL7')}</h3>
            <small>{t('adminStats.audience.freqSub', { mature: num(aud.frequency.matureSampleCount), warming: num(aud.frequency.warmingSampleCount) })}</small>
          </div>
          <ul class="ink-aud-hist is-l7" aria-label={t('adminStats.audience.freqL7')}>
            {#each aud.frequency.l7 as b (b.days)}
              <li title={`${t('adminStats.audience.freqDay', { n: b.days })}: ${t('adminStats.audience.freqCount', { n: num(b.count) })}`}>
                <span class="ink-aud-hist-val">{b.count > 0 ? num(b.count) : ''}</span>
                <span class="ink-aud-hist-bar" style:height={`${b.count > 0 ? Math.max(8, Math.round((b.count / maxL7) * 100)) : 2}%`} data-empty={b.count === 0}></span>
                <span class="ink-aud-hist-day">{b.days}</span>
              </li>
            {/each}
          </ul>
        </div>

        <div class="ink-aud-block">
          <div class="ink-aud-block-head">
            <h3>{t('adminStats.audience.freqL28')}</h3>
            <small>{t('adminStats.audience.freqTitle')}</small>
          </div>
          <ul class="ink-aud-hist is-l28" aria-label={t('adminStats.audience.freqL28')}>
            {#each aud.frequency.l28 as b (b.days)}
              <li title={`${t('adminStats.audience.freqDay', { n: b.days })}: ${t('adminStats.audience.freqCount', { n: num(b.count) })}`}>
                <span class="ink-aud-hist-bar" style:height={`${b.count > 0 ? Math.max(8, Math.round((b.count / maxL28) * 100)) : 2}%`} data-empty={b.count === 0}></span>
                <span class="ink-aud-hist-day">{b.days % 7 === 0 || b.days === 1 ? b.days : ''}</span>
              </li>
            {/each}
          </ul>
        </div>
      </div>

      <p class="ink-stats-chart-foot">{t('adminStats.audience.note', { skew: num(aud.clockSkewExcluded) })}</p>
    </div>
  {/if}
</Panel>

<style>
  .ink-aud-wrap {
    display: flex;
    flex-direction: column;
    gap: 14px;
  }
  .ink-aud-cards {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(175px, 1fr));
    gap: 10px;
  }
  .ink-aud-card {
    display: flex;
    flex-direction: column;
    gap: 4px;
    padding: 10px 12px;
    border-radius: var(--ink-r-card);
    border: 1px solid var(--ink-card-border);
    background: var(--ink-raised);
  }
  .ink-aud-card-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 6px;
    font-size: var(--ink-fs-xs);
    color: var(--ink-sub);
  }
  .ink-aud-card strong {
    font-size: 18px;
    font-weight: 700;
    color: var(--ink-text);
    font-variant-numeric: tabular-nums;
  }
  .ink-aud-card small {
    font-size: var(--ink-fs-xs);
    color: var(--ink-muted);
  }
  .ink-aud-partial {
    padding: 1px 6px;
    border-radius: 999px;
    background: var(--ink-accent-soft);
    color: var(--ink-accent-text);
    font-size: 11px;
    font-weight: 600;
    white-space: nowrap;
  }
  .ink-aud-origins {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px 16px;
    padding: 8px 12px;
    border-radius: var(--ink-r-ctrl);
    border: 1px solid var(--ink-card-border);
    background: var(--ink-raised);
    font-size: var(--ink-fs-xs);
    color: var(--ink-sub);
  }
  .ink-aud-origins-label {
    font-weight: 600;
    color: var(--ink-text-2);
  }
  .ink-aud-origins strong {
    color: var(--ink-text);
    font-variant-numeric: tabular-nums;
  }
  .ink-aud-block {
    display: flex;
    flex-direction: column;
    gap: 8px;
    min-width: 0;
  }
  .ink-aud-block-head h3 {
    margin: 0;
    font-size: var(--ink-fs-sm);
    font-weight: 650;
    color: var(--ink-text);
  }
  .ink-aud-block-head small {
    font-size: var(--ink-fs-xs);
    color: var(--ink-muted);
  }
  .ink-aud-bars {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: 7px;
  }
  .ink-aud-bars li {
    display: flex;
    flex-direction: column;
    gap: 3px;
  }
  .ink-aud-bar-head {
    display: flex;
    justify-content: space-between;
    font-size: var(--ink-fs-xs);
    color: var(--ink-text-2);
  }
  .ink-aud-bar-head strong {
    color: var(--ink-text);
    font-variant-numeric: tabular-nums;
  }
  .ink-aud-hist {
    list-style: none;
    margin: 0;
    padding: 8px 8px 4px;
    border-radius: var(--ink-r-card);
    border: 1px solid var(--ink-card-border);
    background: var(--ink-raised);
    display: grid;
    align-items: end;
    gap: 4px;
    height: 112px;
  }
  .ink-aud-hist.is-l7 {
    grid-template-columns: repeat(7, minmax(0, 1fr));
  }
  .ink-aud-hist.is-l28 {
    grid-template-columns: repeat(28, minmax(0, 1fr));
    gap: 2px;
  }
  .ink-aud-hist li {
    height: 100%;
    display: flex;
    flex-direction: column;
    justify-content: flex-end;
    align-items: center;
    gap: 2px;
    min-width: 0;
  }
  .ink-aud-hist-val {
    font-size: 10px;
    color: var(--ink-muted);
    font-variant-numeric: tabular-nums;
  }
  .ink-aud-hist-bar {
    width: 100%;
    border-radius: 3px 3px 0 0;
    background: var(--ink-accent);
  }
  .ink-aud-hist-bar[data-empty='true'] {
    background: var(--ink-hair);
  }
  .ink-aud-hist-day {
    font-size: 10px;
    color: var(--ink-sub);
    font-variant-numeric: tabular-nums;
    height: 13px;
  }
</style>
