<script>
  import { t } from '../i18n/index.svelte.js';

  /**
   * 개발자 표기(docs/brand/README.md 2장) — 공동 개발자(찰떡쌤 · 스파크쌤) 마스코트 + 이름.
   * `copyright` = `© 2026 [찰떡] 찰떡쌤 · [스파크] 스파크쌤 · MIT 라이선스`
   * `maker` = `만든 이: [찰떡] 찰떡쌤 · [스파크] 스파크쌤`
   * @type {{ variant?: 'copyright' | 'maker', class?: string }}
   */
  let { variant = 'copyright', class: className = '' } = $props();

  const CHALTTEOK_1X = new URL('../icons/chaltteok@1x.webp', import.meta.url).href;
  const CHALTTEOK_2X = new URL('../icons/chaltteok@2x.webp', import.meta.url).href;
  const SPARK_1X = new URL('../icons/spark@1x.webp', import.meta.url).href;
  const SPARK_2X = new URL('../icons/spark@2x.webp', import.meta.url).href;
</script>

{#snippet mascot(src1x, src2x)}
  <img
    class="ink-credit-mascot"
    src={src1x}
    srcset="{src1x} 1x, {src2x} 2x"
    width="16"
    height="16"
    alt=""
    aria-hidden="true"
    draggable="false"
  />
{/snippet}

{#snippet makers()}
  <span class="ink-credit-person">
    {@render mascot(CHALTTEOK_1X, CHALTTEOK_2X)}<span>{t('common.credit.chaltteok')}</span>
  </span>
  <span class="ink-credit-sep" aria-hidden="true">·</span>
  <span class="ink-credit-person">
    {@render mascot(SPARK_1X, SPARK_2X)}<span>{t('common.credit.spark')}</span>
  </span>
{/snippet}

<p class="ink-credit {className}" data-variant={variant}>
  {#if variant === 'maker'}
    <span>{t('common.credit.madeByPrefix')}</span>{@render makers()}
  {:else}
    <span>© 2026</span>{@render makers()}<span class="ink-credit-sep" aria-hidden="true">·</span><span>{t('common.credit.license')}</span>
  {/if}
</p>

<style>
  .ink-credit {
    margin: 0;
    display: inline-flex;
    flex-wrap: wrap;
    align-items: center;
    column-gap: 4px;
    row-gap: 2px;
    font-size: 11px;
    line-height: 16px;
    color: var(--ink-sub);
    user-select: none;
  }

  .ink-credit-person {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    white-space: nowrap;
  }

  .ink-credit-sep {
    opacity: 0.7;
  }

  .ink-credit-mascot {
    flex: none;
    width: 16px;
    height: 16px;
    object-fit: contain;
    -webkit-user-drag: none;
  }
</style>
