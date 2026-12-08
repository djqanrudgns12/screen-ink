<script>
  import Panel from './Panel.svelte';
  import SectionError from './SectionError.svelte';
  import Icon from '../../icons/Icon.svelte';
  import { t } from '../../i18n/index.svelte.js';
  import { TOOL_IDS } from '../../models/adminStats.js';
  import { TOOL_ICONS, num, toolName } from './format.js';
  import { detailCategoryLabel, detailLabel, toolMeta } from './labels/detail.js';

  /**
   * 설정 › 사용 통계 › 도구 심층 탭. 12대 도구 순위에서 도구를 고르면 그 도구의 퍼널·활용 요약·세부 실행 내역을 보여 준다.
   * 넓은 폭은 목록 | 세부 두 칸, 좁은 폭은 목록 → 세부 → 전체 세부 워크플로 순서로 쌓는다.
   * @type {{
   *   data: import('../../models/adminStats.js').AdminStatsData,
   *   selectedTool: string,
   *   onSelectTool?: (id: string) => void,
   *   retrying?: boolean,
   *   onRetrySection?: (section: string) => void,
   * }}
   */
  let { data, selectedTool, onSelectTool = () => {}, retrying = false, onRetrySection = () => {} } = $props();

  /** @typedef {import('../../models/adminStats.js').ToolDetailRow} ToolDetailRow */

  let tools = $derived(data.tools ?? []);
  let toolMap = $derived(new Map(tools.map((x) => [x.key, x])));
  let maxMinutes = $derived(Math.max(1, ...tools.map((x) => x.minutes)));
  // 모르는 id면 카탈로그 첫 도구
  let active = $derived(
    /** @type {import('./labels/detail.js').ToolMeta} */ (toolMeta(selectedTool) ?? toolMeta(TOOL_IDS[0])),
  );
  let activeStats = $derived(toolMap.get(active.id));

  // 고른 도구의 세부 지표: 캡처 3종은 같은 분류를 지표 앞머리(quick:·annot:)로 나눈다
  let selectedDetails = $derived(
    (data.toolDetails ?? []).filter((row) => {
      if (row.category !== active.detailCategory) return false;
      if (active.id === 'capture_quick') return row.metric.startsWith('quick:');
      if (active.id === 'capture_annotate') return row.metric.startsWith('annot:');
      if (active.id === 'capture_region') return !row.metric.startsWith('quick:') && !row.metric.startsWith('annot:');
      return true;
    }),
  );

  // 전체 세부 지표를 분류별로(처음 나온 순서)
  let groups = $derived.by(() => {
    /** @type {Map<string, ToolDetailRow[]>} */
    const m = new Map();
    for (const row of data.toolDetails ?? []) {
      const list = m.get(row.category) ?? [];
      list.push(row);
      m.set(row.category, list);
    }
    return [...m.entries()];
  });

  let cf = $derived(data.captureFunnel);
  let fa = $derived(data.featureAdoptions);
  let captureRate = $derived(cf.started > 0 ? Math.round((cf.completed / cf.started) * 100) : null);
  let cancelRate = $derived(cf.started > 0 ? Math.round((cf.cancelled / cf.started) * 100) : null);
  let funnel = $derived([
    { key: 'started', label: t('adminStats.toolsTab.funnelStarted'), count: cf.started },
    { key: 'completed', label: t('adminStats.toolsTab.funnelCompleted', { pct: captureRate ?? 0 }), count: cf.completed },
    { key: 'cancelled', label: t('adminStats.toolsTab.funnelCancelled', { pct: cancelRate ?? 0 }), count: cf.cancelled },
    ...(cf.restored > 0 ? [{ key: 'restored', label: t('adminStats.toolsTab.funnelRestored'), count: cf.restored }] : []),
  ]);

  /** 퍼널 막대 폭(%) — 캡처 시작 대비, 0보다 크면 최소 3% */
  function funnelWidth(/** @type {number} */ count) {
    const p = Math.min(100, Math.round((count / Math.max(1, cf.started)) * 100));
    return count > 0 ? Math.max(3, p) : 0;
  }

  /** @type {HTMLElement | undefined} */
  let listEl = $state();
  /** @type {HTMLElement | undefined} */
  let inspectorEl = $state();

  function select(/** @type {string} */ id) {
    onSelectTool(id);
    // 좁은 폭에서는 세부가 목록 아래에 있으니 고른 뒤 그쪽으로 옮겨 준다
    if (!listEl || !inspectorEl) return;
    if (inspectorEl.getBoundingClientRect().top < listEl.getBoundingClientRect().bottom) return;
    const reduce = typeof window !== 'undefined' && window.matchMedia?.('(prefers-reduced-motion: reduce)').matches;
    inspectorEl.scrollIntoView?.({ block: 'start', behavior: reduce ? 'auto' : 'smooth' });
  }
</script>

<div class="tools-split">
  <div class="tools-main">
    <div class="tools-list" bind:this={listEl}>
      <Panel title={t('adminStats.toolsTab.listTitle')} subtitle={t('adminStats.toolsTab.listSub')}>
        <ol class="ink-stats-rank tools-rank">
          {#each tools as tool, i (tool.key)}
            <li>
              <button
                type="button"
                class="tools-rank-btn ink-focus"
                aria-pressed={active.id === tool.key}
                onclick={() => select(tool.key)}
              >
                <span class="ink-stats-rank-index">{i + 1}</span>
                <span class="ink-stats-rank-icon"><Icon name={TOOL_ICONS[tool.key] ?? 'window-top'} size={15} /></span>
                <span class="ink-stats-rank-main">
                  <span class="ink-stats-rank-name">{toolName(tool.key)}</span>
                  <span class="ink-stats-track">
                    <span
                      class="ink-stats-fill"
                      style:width={`${tool.minutes > 0 ? Math.max(3, (tool.minutes / maxMinutes) * 100) : 0}%`}
                    ></span>
                  </span>
                </span>
                <span class="ink-stats-rank-value">
                  <strong>{t('adminStats.toolsTab.minutesValue', { n: num(tool.minutes) })}</strong>
                  <small>
                    {tool.minutes > 0
                      ? t('adminStats.toolsTab.installDaysValue', { n: num(tool.installDays) })
                      : t('adminStats.toolsTab.unobserved')}
                  </small>
                </span>
              </button>
            </li>
          {/each}
        </ol>
      </Panel>
    </div>

    <div class="tools-all">
      <Panel title={t('adminStats.toolsTab.allTitle')} subtitle={t('adminStats.toolsTab.allSub')}>
        {#if data.sections.workflowDetails === 'error'}
          <SectionError
            section="workflowDetails"
            message={data.sectionErrors?.workflowDetails?.message}
            {retrying}
            onRetry={onRetrySection}
          />
        {:else if groups.length}
          <div class="tools-groups">
            {#each groups as [category, rows] (category)}
              <section class="tools-group">
                <h3 class="ink-stats-subhead">{detailCategoryLabel(category)}</h3>
                <div class="tools-actions">
                  {#each rows.slice(0, 12) as row}
                    {@const f = detailLabel(category, row.metric)}
                    <div class="tools-action" title={f.raw}>
                      <span>{f.label}</span>
                      <strong>{num(row.count)}</strong>
                      <small>{t('adminStats.toolsTab.installDaysValue', { n: num(row.installDays) })}</small>
                    </div>
                  {/each}
                </div>
              </section>
            {/each}
          </div>
        {:else}
          <p class="ink-stats-empty">{t('adminStats.toolsTab.allEmpty')}</p>
        {/if}
      </Panel>
    </div>
  </div>

  <aside
    class="tools-inspector"
    bind:this={inspectorEl}
    aria-label={t('adminStats.toolsTab.inspectorAria', { name: active.name })}
  >
    <Panel title={active.name} subtitle={active.description}>
      <div class="tools-chips">
        <span class="tools-stat">
          {t('adminStats.toolsTab.chipMinutes')}
          <strong>{t('adminStats.toolsTab.minutesValue', { n: num(activeStats?.minutes ?? 0) })}</strong>
        </span>
        <span class="tools-stat">
          {t('adminStats.toolsTab.chipActive')}
          <strong>{t('adminStats.toolsTab.installDaysValue', { n: num(activeStats?.installDays ?? 0) })}</strong>
        </span>
      </div>

      {#if active.id.startsWith('capture')}
        <section class="tools-block">
          <h3 class="ink-stats-subhead">{t('adminStats.toolsTab.funnelTitle')}</h3>
          {#if data.sections.uxAndRelease === 'error'}
            <SectionError
              section="uxAndRelease"
              message={data.sectionErrors?.uxAndRelease?.message}
              {retrying}
              onRetry={onRetrySection}
            />
          {:else}
            {#each funnel as row (row.key)}
              <div class="tools-funnel">
                <div class="tools-funnel-head">
                  <span>{row.label}</span>
                  <strong>{t('adminStats.toolsTab.countValue', { n: num(row.count) })}</strong>
                </div>
                <span class="ink-stats-track">
                  <span class="ink-stats-fill" style:width={`${funnelWidth(row.count)}%`}></span>
                </span>
              </div>
            {/each}
            {#if cf.cancelBuckets.length > 0}
              <div class="tools-chips">
                {#each cf.cancelBuckets as b}
                  <span class="tools-stat">
                    {t(b.hadAnnot ? 'adminStats.toolsTab.cancelBucketAnnot' : 'adminStats.toolsTab.cancelBucket', { bucket: b.bucket })}
                    <strong>{num(b.count)}</strong>
                  </span>
                {/each}
              </div>
            {/if}
            {#if fa}
              <div class="tools-chips">
                <span class="tools-stat">{t('adminStats.toolsTab.captureAnnotated')} <strong>{num(fa.captureAnnotated)}</strong></span>
                <span class="tools-stat">{t('adminStats.toolsTab.captureMosaic')} <strong>{num(fa.captureMosaic)}</strong></span>
                <span class="tools-stat">{t('adminStats.toolsTab.captureScale1x')} <strong>{num(fa.captureScale1x)}</strong></span>
                <span class="tools-stat">{t('adminStats.toolsTab.captureMagnetOff')} <strong>{num(fa.captureMagnetOff)}</strong></span>
              </div>
            {/if}
          {/if}
        </section>
      {/if}

      {#if active.id === 'draw' && fa}
        <section class="tools-block">
          <h3 class="ink-stats-subhead">{t('adminStats.toolsTab.drawTitle')}</h3>
          <div class="tools-chips">
            <span class="tools-stat">{t('adminStats.toolsTab.drawKept')} <strong>{num(fa.drawKept)}</strong></span>
            <span class="tools-stat">{t('adminStats.toolsTab.drawShapeAuto')} <strong>{num(fa.drawShapeAuto)}</strong></span>
            <span class="tools-stat">{t('adminStats.toolsTab.drawSuggestAccepted')} <strong>{num(fa.drawSuggestAccepted)}</strong></span>
            <span class="tools-stat">{t('adminStats.toolsTab.drawSuggestRejected')} <strong>{num(fa.drawSuggestRejected)}</strong></span>
          </div>
        </section>
      {/if}

      {#if active.id === 'board' && fa}
        <section class="tools-block">
          <h3 class="ink-stats-subhead">{t('adminStats.toolsTab.boardTitle')}</h3>
          <div class="tools-chips">
            <span class="tools-stat">
              {t('adminStats.toolsTab.boardAvgPages')}
              <strong>{t('adminStats.toolsTab.pagesValue', { n: fa.boardAvgPages || 1 })}</strong>
            </span>
            <span class="tools-stat">{t('adminStats.toolsTab.boardSwitched')} <strong>{num(fa.boardSwitchedTemplates)}</strong></span>
            <span class="tools-stat">{t('adminStats.toolsTab.boardReturned')} <strong>{num(fa.boardReturnedToScreen)}</strong></span>
          </div>
        </section>
      {/if}

      {#if active.id === 'live_zoom' && fa}
        <section class="tools-block">
          <h3 class="ink-stats-subhead">{t('adminStats.toolsTab.zoomTitle')}</h3>
          <div class="tools-chips">
            <span class="tools-stat">{t('adminStats.toolsTab.zoomToDraw')} <strong>{num(fa.zoomToDraw)}</strong></span>
            <span class="tools-stat">{t('adminStats.toolsTab.zoomLocked')} <strong>{num(fa.zoomLocked)}</strong></span>
            <span class="tools-stat">{t('adminStats.toolsTab.zoomMinimap')} <strong>{num(fa.zoomMinimapOn)}</strong></span>
          </div>
        </section>
      {/if}

      <h3 class="ink-stats-subhead">{t('adminStats.toolsTab.detailTitle')}</h3>
      {#if data.sections.workflowDetails === 'error'}
        <SectionError
          section="workflowDetails"
          message={data.sectionErrors?.workflowDetails?.message}
          {retrying}
          onRetry={onRetrySection}
        />
      {:else if selectedDetails.length}
        <ul class="tools-detail-list">
          {#each selectedDetails as row}
            {@const f = detailLabel(row.category, row.metric)}
            <li title={f.raw}>
              <span class="tools-detail-name">{f.label}</span>
              <span class="tools-detail-value">
                {t('adminStats.toolsTab.timesValue', { n: num(row.count) })} ·
                <small>{t('adminStats.toolsTab.installDaysValue', { n: num(row.installDays) })}</small>
              </span>
            </li>
          {/each}
        </ul>
      {:else}
        <p class="ink-stats-empty">{t('adminStats.toolsTab.detailEmpty')}</p>
      {/if}
    </Panel>
  </aside>
</div>

<style>
  .tools-split {
    display: grid;
    grid-template-columns: minmax(0, 1fr) 360px;
    align-items: start;
    gap: 10px;
  }
  .tools-main {
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 10px;
  }
  .tools-inspector {
    min-width: 0;
  }
  @container (max-width: 760px) {
    .tools-split {
      display: flex;
      flex-direction: column;
      align-items: stretch;
    }
    /* 좁은 폭: 목록 → 고른 도구 세부 → 전체 세부 워크플로 */
    .tools-main {
      display: contents;
    }
    .tools-list {
      order: 1;
    }
    .tools-inspector {
      order: 2;
    }
    .tools-all {
      order: 3;
    }
  }

  /* 순위 줄 전체를 단추로: li는 껍데기만 */
  .tools-rank li {
    display: block;
    padding: 0;
    border-bottom: none;
  }
  .tools-rank-btn {
    display: grid;
    grid-template-columns: 18px 26px minmax(0, 1fr) auto;
    align-items: center;
    gap: 8px;
    width: 100%;
    padding: 6px 8px;
    border: 1px solid transparent;
    border-radius: var(--ink-r-row);
    background: transparent;
    color: inherit;
    font: inherit;
    text-align: left;
    cursor: pointer;
    transition:
      background-color var(--ink-t-fast) var(--ink-ease),
      border-color var(--ink-t-fast) var(--ink-ease);
  }
  .tools-rank-btn:hover {
    background: var(--ink-hover);
  }
  .tools-rank-btn[aria-pressed='true'] {
    background: var(--ink-accent-soft);
    border-color: color-mix(in srgb, var(--ink-accent) 30%, transparent);
  }

  .tools-chips {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }
  .tools-stat {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    padding: 4px 9px;
    border-radius: var(--ink-r-ctrl);
    border: 1px solid var(--ink-card-border);
    background: var(--ink-raised);
    font-size: var(--ink-fs-xs);
    color: var(--ink-sub);
  }
  .tools-stat strong {
    color: var(--ink-text);
    font-variant-numeric: tabular-nums;
  }
  .tools-block {
    display: flex;
    flex-direction: column;
    gap: 8px;
    padding-bottom: 12px;
    border-bottom: 1px solid var(--ink-row-divider);
  }
  .tools-funnel {
    display: flex;
    flex-direction: column;
    gap: 5px;
  }
  .tools-funnel-head {
    display: flex;
    align-items: baseline;
    justify-content: space-between;
    gap: 8px;
    font-size: var(--ink-fs-xs);
    color: var(--ink-text-2);
  }
  .tools-funnel-head strong {
    color: var(--ink-text);
    font-variant-numeric: tabular-nums;
  }

  .tools-groups {
    display: flex;
    flex-direction: column;
    gap: 14px;
  }
  .tools-group {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .tools-actions {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(170px, 1fr));
    gap: 8px;
  }
  .tools-action {
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 3px;
    padding: 10px 12px;
    border-radius: var(--ink-r-card);
    border: 1px solid var(--ink-card-border);
    background: var(--ink-raised);
  }
  .tools-action span {
    font-size: var(--ink-fs-xs);
    font-weight: 600;
    line-height: 1.4;
    color: var(--ink-text-2);
    overflow-wrap: anywhere;
  }
  .tools-action strong {
    font-size: 18px;
    font-weight: 700;
    color: var(--ink-text);
    font-variant-numeric: tabular-nums;
  }
  .tools-action small {
    font-size: var(--ink-fs-xs);
    color: var(--ink-muted);
  }

  .tools-detail-list {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  .tools-detail-list li {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    padding: 8px 10px;
    border-radius: var(--ink-r-ctrl);
    border: 1px solid var(--ink-card-border);
    background: var(--ink-raised);
    font-size: var(--ink-fs-sm);
  }
  .tools-detail-name {
    flex: 1;
    min-width: 0;
    font-weight: 500;
    color: var(--ink-text);
    overflow-wrap: anywhere;
  }
  .tools-detail-value {
    flex: none;
    text-align: right;
    font-weight: 600;
    color: var(--ink-text);
    font-variant-numeric: tabular-nums;
  }
  .tools-detail-value small {
    font-weight: 500;
    color: var(--ink-muted);
  }
</style>
