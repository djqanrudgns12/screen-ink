<script>
  import Icon from '../../icons/Icon.svelte';
  import { t } from '../../i18n/index.svelte.js';

  /**
   * 보조 조회 하나가 실패했을 때 그 자리에 보여 주는 안내와 '이 부분만 다시 불러오기' 단추.
   * @type {{
   *   section: string,
   *   message?: string,
   *   retrying?: boolean,
   *   onRetry?: (section: string) => void,
   * }}
   */
  let { section, message = '', retrying = false, onRetry = () => {} } = $props();
</script>

<div class="ink-stats-alert" role="status">
  <Icon name="warning" size={16} />
  <div class="ink-stats-alert-body">
    <strong>{t('adminStats.section.errorTitle')}</strong>
    <span>{message || t('adminStats.section.errorDesc')}</span>
  </div>
  <button type="button" class="ink-btn is-sm ink-focus" disabled={retrying} onclick={() => onRetry(section)}>
    <Icon name="refresh-cw" size={14} />
    {t('adminStats.section.retryOne')}
  </button>
</div>
