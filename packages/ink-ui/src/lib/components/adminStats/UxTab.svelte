<script>
  import Panel from './Panel.svelte';
  import SectionError from './SectionError.svelte';
  import { num } from './format.js';
  import { onboardingStepLabel, settingKeyLabel, shortcutActionLabel, surfaceLabel } from './labels/ux.js';
  import { t } from '../../i18n/index.svelte.js';

  /**
   * 사용 통계 › 온보딩·UX·설정 탭: 온보딩 퍼널, 많이 바뀐 설정, 화면 열람, 단축키 변경.
   * @type {{
   *   data: import('../../models/adminStats.js').AdminStatsData,
   *   retrying?: boolean,
   *   onRetrySection?: (section: string) => void,
   * }}
   */
  let { data, retrying = false, onRetrySection = () => {} } = $props();

  let failed = $derived(data.sections.uxAndRelease === 'error');
  let maxOnboarding = $derived(Math.max(1, ...data.onboardingSteps.map((s) => s.count)));
  let settings = $derived(data.settingsActions.slice(0, 15));
  let surfaces = $derived(data.uiSurfaces.slice(0, 20));
</script>

{#if failed}
  <SectionError
    section="uxAndRelease"
    message={data.sectionErrors?.uxAndRelease?.message}
    {retrying}
    onRetry={onRetrySection}
  />
{:else}
  <div class="ink-stats-grid is-even">
    <Panel title={t('adminStats.uxTab.onboarding.title')} subtitle={t('adminStats.uxTab.onboarding.sub')}>
      {#if data.onboardingSteps.length}
        <ul class="ux-funnel">
          {#each data.onboardingSteps as step}
            <li>
              <div class="ux-funnel-head">
                <span>{onboardingStepLabel(step.step)}</span>
                <strong>
                  {t('adminStats.uxTab.onboarding.count', { n: num(step.count) })} ·
                  <small class="ink-stats-muted">{t('adminStats.uxTab.onboarding.installDays', { n: num(step.installDays) })}</small>
                </strong>
              </div>
              <span class="ink-stats-track">
                <span class="ink-stats-fill" style:width={`${Math.max(4, Math.round((step.count / maxOnboarding) * 100))}%`}></span>
              </span>
            </li>
          {/each}
        </ul>
      {:else}
        <p class="ink-stats-empty">{t('adminStats.uxTab.onboarding.empty')}</p>
      {/if}
    </Panel>

    <Panel title={t('adminStats.uxTab.settings.title')} subtitle={t('adminStats.uxTab.settings.sub')}>
      {#if settings.length}
        <div class="ink-stats-tbl-wrap">
          <table class="ink-stats-tbl">
            <thead>
              <tr>
                <th class="is-text">{t('adminStats.uxTab.settings.colItem')}</th>
                <th>{t('adminStats.uxTab.colInstallDays')}</th>
                <th>{t('adminStats.uxTab.settings.colCount')}</th>
              </tr>
            </thead>
            <tbody>
              {#each settings as item}
                <tr>
                  <td class="is-text" title={item.settingKey}>
                    <strong>{settingKeyLabel(item.action, item.settingKey).label}</strong>
                    <small class="ux-raw ink-stats-muted">{item.settingKey}</small>
                  </td>
                  <td>{num(item.installDays)}</td>
                  <td>{t('adminStats.uxTab.timesValue', { n: num(item.count) })}</td>
                </tr>
              {/each}
            </tbody>
          </table>
        </div>
      {:else}
        <p class="ink-stats-empty">{t('adminStats.uxTab.settings.empty')}</p>
      {/if}
    </Panel>

    <Panel title={t('adminStats.uxTab.surfaces.title')} subtitle={t('adminStats.uxTab.surfaces.sub')}>
      {#if surfaces.length}
        <div class="ink-stats-tbl-wrap">
          <table class="ink-stats-tbl">
            <thead>
              <tr>
                <th class="is-text">{t('adminStats.uxTab.surfaces.colItem')}</th>
                <th>{t('adminStats.uxTab.colInstallDays')}</th>
                <th>{t('adminStats.uxTab.surfaces.colCount')}</th>
              </tr>
            </thead>
            <tbody>
              {#each surfaces as row}
                <tr>
                  <td class="is-text"><strong>{surfaceLabel(row.surface, row.key)}</strong></td>
                  <td>{num(row.installDays)}</td>
                  <td>{t('adminStats.uxTab.timesValue', { n: num(row.count) })}</td>
                </tr>
              {/each}
            </tbody>
          </table>
        </div>
      {:else}
        <p class="ink-stats-empty">{t('adminStats.uxTab.surfaces.empty')}</p>
      {/if}
    </Panel>

    <Panel title={t('adminStats.uxTab.shortcuts.title')} subtitle={t('adminStats.uxTab.shortcuts.sub')}>
      {#if data.shortcutActions.length}
        <div class="ink-stats-tbl-wrap">
          <table class="ink-stats-tbl">
            <thead>
              <tr>
                <th class="is-text">{t('adminStats.uxTab.shortcuts.colItem')}</th>
                <th>{t('adminStats.uxTab.colInstallDays')}</th>
                <th>{t('adminStats.uxTab.shortcuts.colCount')}</th>
              </tr>
            </thead>
            <tbody>
              {#each data.shortcutActions as row}
                <tr>
                  <td class="is-text"><strong>{shortcutActionLabel(row.event, row.detail)}</strong></td>
                  <td>{num(row.installDays)}</td>
                  <td>{t('adminStats.uxTab.timesValue', { n: num(row.count) })}</td>
                </tr>
              {/each}
            </tbody>
          </table>
        </div>
      {:else}
        <p class="ink-stats-empty">{t('adminStats.uxTab.shortcuts.empty')}</p>
      {/if}
    </Panel>
  </div>
{/if}

<style>
  /* 온보딩 퍼널: 단계 이름·횟수 한 줄 + 가장 많은 단계 대비 막대 */
  .ux-funnel {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: 10px;
  }
  .ux-funnel li {
    display: flex;
    flex-direction: column;
    gap: 5px;
  }
  .ux-funnel-head {
    display: flex;
    justify-content: space-between;
    align-items: baseline;
    gap: 8px;
    font-size: var(--ink-fs-sm);
    color: var(--ink-text);
  }
  .ux-funnel-head span {
    font-weight: 600;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .ux-funnel-head strong {
    flex-shrink: 0;
    font-weight: 600;
    font-variant-numeric: tabular-nums;
  }
  .ux-funnel-head small {
    font-size: var(--ink-fs-xs);
    font-weight: 400;
  }
  /* 설정 키 원래 값(이름표 아래 작은 글) */
  .ux-raw {
    display: block;
    margin-top: 2px;
    font-size: var(--ink-fs-xs);
    word-break: break-all;
  }
</style>
