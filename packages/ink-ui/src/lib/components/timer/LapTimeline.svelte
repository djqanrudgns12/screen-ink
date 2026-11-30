<script>
  import { t } from '../../i18n/index.svelte.js';

  /** @type {{ laps: Array<{ index: number, splitMs: number, cumulativeMs: number, text: string, splitText: string }> }} */
  let { laps = [] } = $props();

  let minSplit = $derived(laps.length >= 2 ? Math.min(...laps.map((l) => l.splitMs)) : null);
  let maxSplit = $derived(laps.length >= 2 ? Math.max(...laps.map((l) => l.splitMs)) : null);
  let ordered = $derived([...laps].reverse());
</script>

{#if laps.length > 0}
  <section class="lap-box" aria-label={t('timer.laps.title')}>
    <header class="lap-head">
      <span class="lap-col-idx">#</span>
      <span class="lap-col">{t('timer.laps.split')}</span>
      <span class="lap-col right">{t('timer.laps.cumulative')}</span>
    </header>
    <div class="lap-list">
      {#each ordered as lap (lap.index)}
        {@const isBest = minSplit !== null && minSplit !== maxSplit && lap.splitMs === minSplit}
        {@const isWorst = maxSplit !== null && minSplit !== maxSplit && lap.splitMs === maxSplit}
        <div class="lap-row" class:best={isBest} class:worst={isWorst}>
          <span class="lap-col-idx">#{String(lap.index).padStart(2, '0')}</span>
          <span class="lap-col">
            {lap.splitText}
            {#if isBest}
              <em class="lap-tag best">{t('timer.laps.fastest')}</em>
            {:else if isWorst}
              <em class="lap-tag worst">{t('timer.laps.slowest')}</em>
            {/if}
          </span>
          <span class="lap-col right">{lap.text}</span>
        </div>
      {/each}
    </div>
  </section>
{/if}

<style>
  .lap-box {
    width: min(460px, 92%);
    border-radius: 10px;
    border: 1px solid var(--ink-line);
    background: var(--ink-raised);
    overflow: hidden;
    font-variant-numeric: tabular-nums;
  }

  .lap-head,
  .lap-row {
    display: grid;
    grid-template-columns: 44px 1fr 1fr;
    align-items: center;
    padding: 6px 12px;
    font-size: 12px;
    line-height: 1.3;
  }

  .lap-head {
    color: var(--ink-sub);
    border-bottom: 1px solid var(--ink-hair);
    font-weight: 500;
  }

  .lap-list {
    max-height: 112px;
    overflow-y: auto;
  }

  .lap-row {
    color: var(--ink-text);
    border-bottom: 1px solid var(--ink-hair);
  }

  .lap-row:last-child {
    border-bottom: none;
  }

  .lap-col-idx {
    color: var(--ink-sub);
    font-family: 'IBM Plex Mono', monospace;
  }

  .lap-col {
    font-family: 'IBM Plex Mono', monospace;
    display: inline-flex;
    align-items: center;
    gap: 6px;
  }

  .lap-col.right {
    justify-content: flex-end;
    color: var(--ink-text-2);
  }

  .lap-tag {
    font-style: normal;
    font-family: 'Freesentation', sans-serif;
    font-size: 10px;
    font-weight: 600;
    padding: 1px 5px;
    border-radius: 99px;
  }

  .lap-tag.best {
    color: var(--ink-ok);
    background: var(--ink-timer-ok-bg);
  }

  .lap-tag.worst {
    color: var(--ink-accent-text);
    background: var(--ink-accent-soft);
  }
</style>
