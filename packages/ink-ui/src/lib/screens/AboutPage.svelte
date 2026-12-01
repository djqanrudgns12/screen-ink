<script>
  import Group from '../components/Group.svelte';
  import PageHeader from '../components/PageHeader.svelte';
  import Row from '../components/Row.svelte';
  import SectionLabel from '../components/SectionLabel.svelte';
  import MakerCredit from '../components/MakerCredit.svelte';
  import AppIcon from '../icons/AppIcon.svelte';
  import { extractUpdateEnvelope } from '../models/updatePopup.js';
  import { t } from '../i18n/index.svelte.js';

  /**
   * 앱 정보 페이지 (v6 — Studio Craft 헤더·Lucide 섹션·Display 폰트 통일·개인정보 상태·Lucide 고지).
   * @type {{ client: any, onNavigateTab?: (tab: string) => void }}
   */
  let { client, onNavigateTab = undefined } = $props();

  let version = $state('1.6.0');
  let appChannel = $state('');
  let telemetryEnabled = $state(true);
  let updateState = $state(/** @type {Record<string, any> | null} */ (null));
  let checkingUpdate = $state(false);
  let checkNotice = $state('');
  let scrolled = $state(false);
  let checkSeq = 0;
  let pendingCheckRequestId = '';
  /** @type {ReturnType<typeof setTimeout> | null} */
  let checkSafetyTimer = null;

  function clearCheckSafetyTimer() {
    if (checkSafetyTimer) {
      clearTimeout(checkSafetyTimer);
      checkSafetyTimer = null;
    }
  }

  /** @param {import('@screen-ink/client').UpdateCheckFinished} result */
  function applyCheckOutcome(result) {
    clearCheckSafetyTimer();
    checkingUpdate = false;
    pendingCheckRequestId = '';
    switch (result.outcome) {
      case 'latest':
        checkNotice = t('updateUi.checkResult.latest');
        break;
      case 'available':
        checkNotice = '';
        break;
      case 'active':
        checkNotice = t('updateUi.checkResult.active');
        break;
      case 'deferred':
        checkNotice = t('updateUi.checkResult.deferred');
        break;
      case 'rateLimited':
        checkNotice = t('updateUi.checkResult.rateLimited', {
          s: Math.max(1, Number(result.retryAfterSecs ?? 60)),
        });
        break;
      case 'storeManaged':
        checkNotice = t('update.storeManaged');
        break;
      case 'failed':
      case 'cancelled':
      default:
        checkNotice = t('updateUi.checkResult.failed');
        break;
    }
  }

  async function handleCheckUpdate() {
    if (checkingUpdate || appChannel === 'msix-store') return;
    clearCheckSafetyTimer();
    const requestId = `about-check-${Date.now()}-${++checkSeq}`;
    pendingCheckRequestId = requestId;
    checkingUpdate = true;
    checkNotice = '';

    checkSafetyTimer = setTimeout(() => {
      if (pendingCheckRequestId !== requestId) return;
      if (typeof client?.getUpdateCheckResult === 'function') {
        void client
          .getUpdateCheckResult(requestId)
          .then((found) => {
            if (pendingCheckRequestId !== requestId) return;
            if (found) {
              applyCheckOutcome(found);
            } else {
              checkingUpdate = false;
              checkNotice = t('updateUi.checkResult.timeout');
            }
          })
          .catch(() => {
            if (pendingCheckRequestId !== requestId) return;
            checkingUpdate = false;
            checkNotice = t('updateUi.checkResult.timeout');
          });
      } else {
        checkingUpdate = false;
        checkNotice = t('updateUi.checkResult.timeout');
      }
    }, 40_000);

    try {
      await client?.whenUpdateReady?.();
      await client?.run?.('update.check', undefined, { requestId });
    } catch {
      if (pendingCheckRequestId === requestId) {
        clearCheckSafetyTimer();
        pendingCheckRequestId = '';
        checkingUpdate = false;
        checkNotice = t('updateUi.checkResult.failed');
      }
    }
  }

  $effect(() => {
    const c = client;
    let alive = true;
    c.getState().then((s) => {
      if (!alive) return;
      version = s.version ?? '1.6.0';
      appChannel = s.channel ?? '';
      telemetryEnabled = s.settings?.['telemetry.enabled'] ?? true;
    });
    if (typeof c.getUpdateState === 'function') {
      Promise.resolve(c.whenUpdateReady?.())
        .then(() => c.getUpdateState?.())
        .then((env) => {
          if (alive) updateState = extractUpdateEnvelope(env).snapshot;
        })
        .catch(() => {});
    }
    const unsub = c.subscribe((e) => {
      if (!alive) return;
      if (e.type === 'state' && e.state) {
        version = e.state.version ?? version;
        appChannel = e.state.channel ?? appChannel;
        telemetryEnabled = e.state.settings?.['telemetry.enabled'] ?? telemetryEnabled;
      } else if (e.type === 'update') {
        updateState = extractUpdateEnvelope(e.update).snapshot;
      } else if (e.type === 'updateCheckFinished' && e.result && e.result.requestId === pendingCheckRequestId) {
        applyCheckOutcome(e.result);
      }
    });
    return () => {
      alive = false;
      unsub?.();
      clearCheckSafetyTimer();
    };
  });

  let isStoreManaged = $derived(appChannel === 'msix-store');
  let updateStatus = $derived(updateState?.status ?? 'idle');
  let hasPendingUpdate = $derived(
    Boolean(updateState && ['available', 'downloading', 'verifying', 'ready', 'applying'].includes(updateStatus)),
  );
  let updateAvailableVersion = $derived(updateState?.nextVersion ?? updateState?.availableVersion ?? '');
  let updateSub = $derived.by(() => {
    if (isStoreManaged) return t('update.storeManaged');
    if (checkingUpdate || updateStatus === 'checking') return t('updateUi.checkingBtn');
    if (hasPendingUpdate) {
      return t('update.available', { v: updateAvailableVersion || version });
    }
    if (checkNotice) return checkNotice;
    if (updateStatus === 'upToDate') return t('update.latest');
    return t('about.headerSub');
  });
</script>

<div class="ink-page">
  <PageHeader
    icon="info"
    title={t('settings.info.title')}
    subtitle={t('about.subtitle')}
    {scrolled}
  />

  <div class="ink-page-body ink-scroll" onscroll={(e) => { scrolled = e.currentTarget.scrollTop > 4; }}>
    <div class="ink-page-inner" data-setting-id="info.about">
      <div class="ink-about-hero">
        <span class="ink-about-icon">
          <AppIcon size={48} />
        </span>
        <div class="ink-about-meta">
      <div class="ink-about-name-row">
        <span class="ink-about-name">{t('settings.brand')}</span>
        <span class="ink-about-ver-pill ink-mono">v{version}</span>
      </div>
      <p class="ink-about-sub">{t('about.headerSub')}</p>
    </div>
  </div>

  <SectionLabel icon="info" title={t('settings.info.appSection')} />
  <Group>
    <Row label={t('settings.info.version')}>
      <span class="ink-info-val ink-mono">{version}</span>
    </Row>
    <Row label={t('settings.info.maker')}>
      <MakerCredit variant="maker" />
    </Row>
    {#if isStoreManaged}
      <Row label={t('updateUi.checkBtn')} sub={t('update.storeManaged')} stackOnNarrow={true} />
    {:else}
      <Row label={t('updateUi.checkBtn')} sub={updateSub} stackOnNarrow={true}>
        <div class="ink-update-actions">
          {#if hasPendingUpdate}
            <button
              type="button"
              class="ink-btn ink-focus"
              onclick={() => void client?.run?.('update.open')}
            >
              {t('updateUi.openBtn')}
            </button>
          {/if}
          <button
            type="button"
            class="ink-btn ink-focus"
            disabled={checkingUpdate || updateStatus === 'checking'}
            onclick={handleCheckUpdate}
          >
            {checkingUpdate || updateStatus === 'checking' ? t('updateUi.checkingBtn') : t('updateUi.checkBtn')}
          </button>
        </div>
      </Row>
    {/if}
  </Group>

  <SectionLabel icon="lock" title={t('about.privacy.section')} />
  <Group>
    <Row
      label={t('about.privacy.label')}
      sub={telemetryEnabled ? t('about.privacy.subTelemetryOn') : t('about.privacy.subTelemetryOff')}
      stackOnNarrow={true}
    >
      <div class="ink-privacy-actions">
        <span class="ink-privacy-badge" data-off={telemetryEnabled ? undefined : 'true'}>
          {telemetryEnabled ? t('about.privacy.badgeOn') : t('about.privacy.badgeOff')}
        </span>
        {#if onNavigateTab}
          <button
            type="button"
            class="ink-btn is-sm ink-focus"
            onclick={() => onNavigateTab('general')}
          >
            {t('about.privacy.manageBtn')}
          </button>
        {/if}
      </div>
    </Row>
  </Group>

  <SectionLabel icon="file-text" title={t('about.ossHeading')} />
  <Group>
    <Row label={t('settings.info.opensource')} sub={t('about.ossSub')} stackOnNarrow={true}>
      <div class="ink-oss-list">
        <span class="ink-oss-line ink-mono">{t('about.ossFonts')}</span>
        <span class="ink-oss-line ink-mono">{t('about.ossLibs')}</span>
      </div>
    </Row>
  </Group>
    </div>
  </div>
</div>

<style>
  .ink-about-hero {
    display: flex;
    align-items: center;
    gap: 14px;
    padding: 16px 18px;
    border-radius: var(--ink-r-card);
    border: 1px solid var(--ink-card-border);
    background: var(--ink-surface);
    box-shadow: var(--ink-card-shadow);
    margin-bottom: 10px;
  }

  .ink-about-icon {
    flex: none;
    display: inline-flex;
    border-radius: 12px;
  }

  .ink-about-meta {
    flex: 1 1 auto;
    min-width: 0;
  }

  .ink-about-name-row {
    display: flex;
    align-items: center;
    gap: 8px;
  }

  .ink-about-name {
    font-family: var(--ink-font-display);
    font-size: var(--ink-fs-md);
    font-weight: 700;
    color: var(--ink-text);
  }

  .ink-about-ver-pill {
    padding: 2px 7px;
    border-radius: 999px;
    background: var(--ink-chip-bg);
    border: 1px solid var(--ink-line);
    font-size: 11px;
    color: var(--ink-text-2);
  }

  .ink-about-sub {
    margin: 4px 0 0;
    font-size: var(--ink-fs-xs);
    color: var(--ink-sub);
  }

  .ink-info-val {
    font-size: var(--ink-fs-sm);
    color: var(--ink-text-2);
  }

  .ink-privacy-actions {
    display: inline-flex;
    align-items: center;
    gap: 8px;
    flex-wrap: wrap;
    justify-content: flex-end;
  }

  .ink-privacy-badge {
    padding: 2px 8px;
    border-radius: 999px;
    background: var(--ink-ok-soft);
    color: var(--ink-ok);
    font-size: 11px;
    font-weight: 600;
  }

  .ink-privacy-badge[data-off='true'] {
    background: var(--ink-chip-bg);
    color: var(--ink-text-2);
    border: 1px solid var(--ink-line);
  }

  .ink-oss-list {
    display: flex;
    flex-direction: column;
    align-items: flex-end;
    gap: 3px;
    text-align: right;
  }

  .ink-oss-line {
    font-size: 11px;
    color: var(--ink-muted);
  }

  .ink-update-actions {
    display: flex;
    align-items: center;
    gap: 8px;
    flex-wrap: wrap;
  }
</style>
