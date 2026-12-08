<script>
  import Icon from '../../icons/Icon.svelte';
  import { t } from '../../i18n/index.svelte.js';
  import { isValidVersion } from '../../models/adminStats.js';
  import Panel from './Panel.svelte';
  import SectionError from './SectionError.svelte';
  import ShareStrip from './ShareStrip.svelte';
  import { archLabel, channelLabel, label, num, osLabel } from './format.js';

  /**
   * 사용 통계 › 배포·업데이트 탭: 버전별 활동, 채널×OS×Arch 분포, 버전 전환 경로, 자동 업데이트 퍼널.
   * 버전의 '필터' 단추는 onSelectVersion만 부른다(필터 변경·탭 이동은 페이지가 한다).
   * @type {{
   *   data: import('../../models/adminStats.js').AdminStatsData,
   *   onSelectVersion?: (version: string) => void,
   *   retrying?: boolean,
   *   onRetrySection?: (section: string) => void,
   * }}
   */
  let { data, onSelectVersion = () => {}, retrying = false, onRetrySection = () => {} } = $props();

  // 퍼널 단계 순서. 앞의 세 단계는 0회여도 보여 준다.
  const STEPS = ['popup_shown', 'install_started', 'install_succeeded', 'install_failed', 'snoozed', 'release_notes'];
  const ALWAYS = new Set(STEPS.slice(0, 3));

  // 채널·Arch를 모르는 값('unknown')은 '미확인'으로
  const channelText = (/** @type {string} */ c) => (c === 'unknown' ? t('adminStats.releaseTab.unknown') : channelLabel(c));
  const archText = (/** @type {string} */ a) => (a === 'unknown' ? t('adminStats.releaseTab.unknown') : archLabel(a));
  const stepText = (/** @type {string} */ action) => label('releaseTab.step', action);

  let versionItems = $derived(data.versions.map((v) => ({ key: v.key, label: v.key, value: v.minutes })));

  // 동작별 합계(채널·오류 코드를 합친 값)
  let byAction = $derived.by(() => {
    /** @type {Map<string, number>} */
    const m = new Map();
    for (const row of data.updateActions) m.set(row.action, (m.get(row.action) ?? 0) + row.count);
    return m;
  });
  let maxUpdate = $derived(Math.max(1, ...byAction.values()));
  let funnel = $derived(
    STEPS.map((step) => {
      const count = byAction.get(step) ?? 0;
      const pct = Math.round((count / maxUpdate) * 100);
      return { step, count, width: count > 0 ? Math.max(3, pct) : 0 };
    }).filter((r) => r.count > 0 || ALWAYS.has(r.step)),
  );

  let uxError = $derived(data.sections?.uxAndRelease === 'error');
  let uxMessage = $derived(data.sectionErrors?.uxAndRelease?.message ?? '');
</script>

<div class="ink-stats-grid is-even">
  <Panel title={t('adminStats.releaseTab.versions.title')} subtitle={t('adminStats.releaseTab.versions.sub')}>
    <div class="ink-rel-stack">
      <ShareStrip
        items={versionItems}
        ariaLabel={t('adminStats.releaseTab.versions.stripAria')}
        unit={t('adminStats.releaseTab.minutesUnit')}
        emptyText={t('adminStats.releaseTab.versions.stripEmpty')}
      />
      {#if data.versions.length}
        <div class="ink-stats-tbl-wrap">
          <table class="ink-stats-tbl">
            <thead>
              <tr>
                <th class="is-text">{t('adminStats.releaseTab.col.version')}</th>
                <th>{t('adminStats.releaseTab.col.installDays')}</th>
                <th>{t('adminStats.releaseTab.col.minutes')}</th>
                <th>{t('adminStats.releaseTab.col.filter')}</th>
              </tr>
            </thead>
            <tbody>
              {#each data.versions as v (v.key)}
                <tr>
                  <td class="is-text"><strong>{v.key}</strong></td>
                  <td>{num(v.installDays)}</td>
                  <td>{t('adminStats.releaseTab.minutesValue', { n: num(v.minutes) })}</td>
                  <td>
                    {#if isValidVersion(v.key)}
                      <button
                        type="button"
                        class="ink-btn is-sm ink-focus ink-rel-filter"
                        aria-label={t('adminStats.releaseTab.versions.filterAria', { version: v.key })}
                        onclick={() => onSelectVersion(v.key)}
                      >
                        {t('adminStats.releaseTab.versions.filter')}
                        <Icon name="arrow-right" size={13} />
                      </button>
                    {/if}
                  </td>
                </tr>
              {/each}
            </tbody>
          </table>
        </div>
      {:else}
        <p class="ink-stats-empty">{t('adminStats.releaseTab.versions.empty')}</p>
      {/if}
    </div>
  </Panel>

  <Panel title={t('adminStats.releaseTab.channels.title')} subtitle={t('adminStats.releaseTab.channels.sub')}>
    {#if data.channels.length}
      <div class="ink-stats-tbl-wrap">
        <table class="ink-stats-tbl">
          <thead>
            <tr>
              <th class="is-text">{t('adminStats.releaseTab.col.channel')}</th>
              <th class="is-text">{t('adminStats.releaseTab.col.os')}</th>
              <th class="is-text">{t('adminStats.releaseTab.col.arch')}</th>
              <th>{t('adminStats.releaseTab.col.installDays')}</th>
              <th>{t('adminStats.releaseTab.col.minutes')}</th>
            </tr>
          </thead>
          <tbody>
            {#each data.channels as ch (ch.key)}
              <tr>
                <td class="is-text"><strong>{channelText(ch.channel)}</strong></td>
                <td class="is-text">{osLabel(ch.os)}</td>
                <td class="is-text">{archText(ch.arch)}</td>
                <td>{num(ch.installDays)}</td>
                <td>{t('adminStats.releaseTab.minutesValue', { n: num(ch.minutes) })}</td>
              </tr>
            {/each}
          </tbody>
        </table>
      </div>
    {:else}
      <p class="ink-stats-empty">{t('adminStats.releaseTab.channels.empty')}</p>
    {/if}
  </Panel>

  <Panel title={t('adminStats.releaseTab.upgrades.title')} subtitle={t('adminStats.releaseTab.upgrades.sub')}>
    {#if uxError}
      <SectionError section="uxAndRelease" message={uxMessage} {retrying} onRetry={onRetrySection} />
    {:else if data.versionUpgrades.length}
      <div class="ink-stats-tbl-wrap">
        <table class="ink-stats-tbl">
          <thead>
            <tr>
              <th class="is-text">{t('adminStats.releaseTab.col.transition')}</th>
              <th>{t('adminStats.releaseTab.col.installDays')}</th>
              <th>{t('adminStats.releaseTab.col.recognized')}</th>
            </tr>
          </thead>
          <tbody>
            {#each data.versionUpgrades as u, i (`${u.prevVersion}->${u.appVersion}-${i}`)}
              <tr>
                <td class="is-text">
                  <span class="ink-stats-muted">{u.prevVersion || t('adminStats.releaseTab.upgrades.newInstall')}</span>
                  → <strong>{u.appVersion}</strong>
                </td>
                <td>{num(u.installDays)}</td>
                <td>{t('adminStats.releaseTab.upgrades.countValue', { n: num(u.count) })}</td>
              </tr>
            {/each}
          </tbody>
        </table>
      </div>
    {:else}
      <p class="ink-stats-empty">{t('adminStats.releaseTab.upgrades.empty')}</p>
    {/if}
  </Panel>

  <Panel title={t('adminStats.releaseTab.update.title')} subtitle={t('adminStats.releaseTab.update.sub')}>
    {#if uxError}
      <SectionError section="uxAndRelease" message={uxMessage} {retrying} onRetry={onRetrySection} />
    {:else if data.updateActions.length}
      <div class="ink-rel-stack">
        <ul class="ink-rel-funnel">
          {#each funnel as r (r.step)}
            <li>
              <div class="ink-rel-funnel-head">
                <span>{stepText(r.step)}</span>
                <strong>{t('adminStats.releaseTab.update.timesValue', { n: num(r.count) })}</strong>
              </div>
              <span class="ink-stats-track">
                <span class="ink-stats-fill" style:width={`${r.width}%`}></span>
              </span>
            </li>
          {/each}
        </ul>

        <div class="ink-stats-tbl-wrap">
          <table class="ink-stats-tbl">
            <thead>
              <tr>
                <th class="is-text">{t('adminStats.releaseTab.col.step')}</th>
                <th class="is-text">{t('adminStats.releaseTab.col.updateChannel')}</th>
                <th class="is-text">{t('adminStats.releaseTab.col.errorCode')}</th>
                <th>{t('adminStats.releaseTab.col.times')}</th>
              </tr>
            </thead>
            <tbody>
              {#each data.updateActions as u, idx (`${u.action}-${u.updateChannel}-${u.errorCode}-${idx}`)}
                <tr>
                  <td class="is-text">{stepText(u.action)}</td>
                  <td class="is-text">{channelText(u.updateChannel)}</td>
                  <td class="is-text">{#if u.errorCode}{u.errorCode}{:else}<span class="ink-stats-muted">—</span>{/if}</td>
                  <td>{t('adminStats.releaseTab.update.timesValue', { n: num(u.count) })}</td>
                </tr>
              {/each}
            </tbody>
          </table>
        </div>
      </div>
    {:else}
      <p class="ink-stats-empty">{t('adminStats.releaseTab.update.empty')}</p>
    {/if}
  </Panel>
</div>

<style>
  .ink-rel-stack {
    display: flex;
    flex-direction: column;
    gap: 14px;
    min-width: 0;
  }
  .ink-rel-filter {
    gap: 4px;
    white-space: nowrap;
  }
  .ink-rel-funnel {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: 10px;
  }
  .ink-rel-funnel li {
    display: flex;
    flex-direction: column;
    gap: 5px;
  }
  .ink-rel-funnel-head {
    display: flex;
    justify-content: space-between;
    align-items: baseline;
    gap: 8px;
    font-size: var(--ink-fs-xs);
    color: var(--ink-text-2);
  }
  .ink-rel-funnel-head strong {
    color: var(--ink-text);
    font-variant-numeric: tabular-nums;
    white-space: nowrap;
  }
</style>
