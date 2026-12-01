<script>
  import { t } from '../i18n/index.svelte.js';

  /** @type {{value?: import('@screen-ink/client').ImageScaleMode, canScale1x?: boolean}} */
  let { value = $bindable('native'), canScale1x = false } = $props();
</script>

<select class="ink-image-size ink-focus" aria-label={t('capture.saveOpts.scaleLabel')} bind:value>
  <option value="native">{t('capture.saveOpts.scale.native')}</option>
  {#if canScale1x || value === 'logical1x'}
    <option value="logical1x" disabled={!canScale1x}>{t('captureToast.options.scale1x')}</option>
  {/if}
  <option value="half">{t('capture.saveOpts.scale.half')}</option>
  <option value="max1920">{t('capture.saveOpts.scale.max1920')}</option>
</select>

<style>
  /* 놓이는 표면이 색을 정한다: 결과 카드(어두운 유리)는 --ink-size-select-* 를 넘기고, 나머지는 팝오버·설정 토큰. */
  .ink-image-size {
    min-width: 0;
    max-width: 100%;
    height: var(--ink-size-select-h, 26px);
    padding-inline: 6px;
    border: 1px solid var(--ink-size-select-border, var(--sp-border, var(--ink-line)));
    border-radius: 6px;
    color: var(--ink-size-select-fg, var(--sp-fg, var(--ink-text)));
    background: var(--ink-size-select-bg, var(--ink-bg));
    font: inherit;
    font-size: 11px;
    cursor: pointer;
  }

  .ink-image-size option {
    color: var(--ink-size-select-opt-fg, var(--ink-text));
    background: var(--ink-size-select-opt-bg, var(--ink-bg));
  }
</style>
