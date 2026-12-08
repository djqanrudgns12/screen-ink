<script>
  import { t } from '../../i18n/index.svelte.js';
  import { SHARE_COLORS, num } from './format.js';

  /**
   * 비중 막대 한 줄과 범례(버전별 활동 분 비중 등). value 합이 0이면 emptyText를 보여 준다.
   * @type {{
   *   items: Array<{ key: string, label: string, value: number }>,
   *   ariaLabel: string,
   *   unit?: string,
   *   emptyText?: string,
   * }}
   */
  let { items, ariaLabel, unit = '', emptyText = '' } = $props();

  let total = $derived(items.reduce((sum, it) => sum + (Number.isFinite(it.value) ? it.value : 0), 0));
  let rows = $derived(
    items.map((it, i) => ({
      ...it,
      pct: total > 0 ? Math.round((it.value / total) * 100) : 0,
      width: total > 0 ? (it.value / total) * 100 : 0,
      color: SHARE_COLORS[i % SHARE_COLORS.length],
    })),
  );
</script>

{#if total <= 0}
  <p class="ink-stats-empty">{emptyText || t('adminStats.versions.empty')}</p>
{:else}
  <div class="ink-stats-vstrip" role="img" aria-label={ariaLabel}>
    {#each rows as r (r.key)}
      <span style:width={`${r.width}%`} style:background={r.color} title={`${r.label}: ${r.pct}% · ${num(r.value)}${unit}`}></span>
    {/each}
  </div>
  <ul class="ink-stats-vlegend">
    {#each rows as r (r.key)}
      <li><i style:background={r.color}></i>{r.label} <strong>{r.pct}%</strong></li>
    {/each}
  </ul>
{/if}
