<script>
  /**
   * 통계 카드 한 칸(제목·설명·오른쪽 도구·내용).
   * @type {{
   *   title: string,
   *   subtitle?: string,
   *   class?: string,
   *   right?: import('svelte').Snippet,
   *   children?: import('svelte').Snippet,
   * }}
   */
  let { title, subtitle = '', class: klass = '', right, children } = $props();
</script>

<section class="ink-stats-panel {klass}">
  <header class="ink-stats-panel-head">
    <div>
      <h2>{title}</h2>
      {#if subtitle}<p>{subtitle}</p>{/if}
    </div>
    {#if right}<div class="ink-stats-panel-tools">{@render right()}</div>{/if}
  </header>
  {@render children?.()}
</section>
