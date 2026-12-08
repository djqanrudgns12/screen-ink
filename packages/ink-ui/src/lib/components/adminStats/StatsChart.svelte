<script>
  /**
   * 관리자 통계용 가벼운 SVG 그래프(꺾은선·막대). 차트 라이브러리 없이 칸 너비에 맞춰 직접 그린다.
   * - 값이 null인 점은 선을 끊는다(기록 없는 날).
   * - 점·막대에 마우스를 올리면 기본 말풍선(title)으로 값을 보여 준다.
   * @typedef {{ key: string, axisLabel: string, tipLabel: string, value: number | null }} ChartItem
   * @type {{
   *   items: ChartItem[],
   *   kind?: 'line' | 'bar',
   *   ariaLabel: string,
   *   formatValue: (v: number) => string,
   *   labelEvery?: number,
   *   height?: number,
   * }}
   */
  let { items, kind = 'line', ariaLabel, formatValue, labelEvery = 0, height = 220 } = $props();

  const PAD = { top: 14, right: 12, bottom: 28, left: 44 };
  let width = $state(0);

  /** 보기 좋은 눈금 간격(1·2·5·10 계열, 정수) */
  function niceStep(raw) {
    if (!(raw > 0)) return 1;
    const exp = 10 ** Math.floor(Math.log10(raw));
    const f = raw / exp;
    const nf = f <= 1 ? 1 : f <= 2 ? 2 : f <= 5 ? 5 : 10;
    return Math.max(1, Math.round(nf * exp));
  }

  let plotW = $derived(Math.max(0, width - PAD.left - PAD.right));
  let plotH = $derived(Math.max(0, height - PAD.top - PAD.bottom));
  let maxValue = $derived(items.reduce((m, it) => Math.max(m, it.value ?? 0), 0));
  let step = $derived(niceStep(maxValue / 4));
  let top = $derived(Math.max(step, Math.ceil(maxValue / step) * step));
  let ticks = $derived(Array.from({ length: Math.round(top / step) + 1 }, (_, i) => i * step));
  let slot = $derived(items.length > 0 ? plotW / items.length : 0);

  /** @param {number} i */
  function xAt(i) {
    return kind === 'bar' || items.length <= 1
      ? PAD.left + slot * (i + 0.5)
      : PAD.left + (plotW * i) / (items.length - 1);
  }
  /** @param {number} v */
  function yAt(v) {
    return PAD.top + plotH - (top > 0 ? (v / top) * plotH : 0);
  }

  let every = $derived(
    labelEvery > 0 ? labelEvery : Math.max(1, Math.ceil((items.length * 46) / Math.max(1, plotW))),
  );

  /** 값이 있는 점끼리만 잇는 선(빈 날에서 끊김) */
  let linePath = $derived.by(() => {
    if (kind !== 'line') return '';
    let d = '';
    let pen = false;
    items.forEach((it, i) => {
      if (it.value === null) {
        pen = false;
        return;
      }
      d += `${pen ? 'L' : 'M'}${xAt(i).toFixed(1)} ${yAt(it.value).toFixed(1)} `;
      pen = true;
    });
    return d.trim();
  });

  let dotR = $derived(items.length > 45 ? 2 : 3.5);
  let barW = $derived(Math.max(2, Math.min(28, slot * 0.68)));
</script>

<div class="ink-stats-chart" bind:clientWidth={width} style:height={`${height}px`}>
  {#if width > 0}
    <svg {width} {height} role="img" aria-label={ariaLabel}>
      {#each ticks as tv (tv)}
        <line class="grid" x1={PAD.left} x2={PAD.left + plotW} y1={yAt(tv)} y2={yAt(tv)} />
        <text class="tick" x={PAD.left - 8} y={yAt(tv)} text-anchor="end" dominant-baseline="middle">{formatValue(tv)}</text>
      {/each}

      {#each items as it, i (it.key)}
        {#if i % every === 0}
          <text class="tick" x={xAt(i)} y={height - 8} text-anchor="middle">{it.axisLabel}</text>
        {/if}
      {/each}

      {#if kind === 'line'}
        {#if linePath}
          <path class="line" d={linePath} />
        {/if}
        {#each items as it, i (it.key)}
          {#if it.value !== null}
            <circle class="dot" cx={xAt(i)} cy={yAt(it.value)} r={dotR}>
              <title>{it.tipLabel} · {formatValue(it.value)}</title>
            </circle>
          {/if}
        {/each}
      {:else}
        {#each items as it, i (it.key)}
          {@const v = it.value ?? 0}
          <rect class="bar" x={xAt(i) - barW / 2} y={yAt(v)} width={barW} height={Math.max(0, PAD.top + plotH - yAt(v))} rx="3">
            <title>{it.tipLabel} · {formatValue(v)}</title>
          </rect>
        {/each}
      {/if}
    </svg>
  {/if}
</div>

<style>
  .ink-stats-chart {
    width: 100%;
    min-width: 0;
  }
  svg {
    display: block;
    overflow: visible;
  }
  .grid {
    stroke: var(--ink-line-soft);
    stroke-width: 1;
    stroke-dasharray: 3 4;
  }
  .tick {
    fill: var(--ink-muted);
    font-size: 11px;
    font-variant-numeric: tabular-nums;
  }
  .line {
    fill: none;
    stroke: var(--ink-accent-icon);
    stroke-width: 2.25;
    stroke-linejoin: round;
    stroke-linecap: round;
  }
  .dot {
    fill: var(--ink-surface);
    stroke: var(--ink-accent-icon);
    stroke-width: 2;
  }
  .dot:hover {
    fill: var(--ink-accent-icon);
  }
  .bar {
    fill: var(--ink-accent);
  }
  .bar:hover {
    fill: var(--ink-accent-icon);
  }
</style>
