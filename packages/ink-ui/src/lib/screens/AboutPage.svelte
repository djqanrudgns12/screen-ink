<script>
  import { onDestroy } from 'svelte';
  import Group from '../components/Group.svelte';
  import PageHeader from '../components/PageHeader.svelte';
  import Row from '../components/Row.svelte';
  import SectionLabel from '../components/SectionLabel.svelte';
  import Sheet from '../components/Sheet.svelte';
  import Switch from '../components/Switch.svelte';
  import MakerCredit from '../components/MakerCredit.svelte';
  import AppIcon from '../icons/AppIcon.svelte';
  import { extractUpdateEnvelope } from '../models/updatePopup.js';
  import { createUpdateCheckController } from '../models/updateCheckController.js';
  import { fireAndLog, logUiError, safeCall } from '../models/safeCall.js';
  import { t } from '../i18n/index.svelte.js';

  /**
   * 앱 정보 페이지 (v6 — Studio Craft 헤더·Lucide 섹션·Display 폰트 통일·개인정보 상태·Lucide 고지).
   * @type {{ client: any }}
   */
  let { client } = $props();

  let version = $state('2.1.10');
  let appChannel = $state('');
  let readonly = $state(false);
  let telemetryEnabled = $state(true);
  let telemetrySheetOpen = $state(false);
  /** @type {import('@screen-ink/client').TelemetryPreviewSnapshot | null} */
  let telemetryPreview = $state(null);
  let loadingTelemetryPreview = $state(false);
  let telemetryError = $state('');
  let updateState = $state(/** @type {Record<string, any> | null} */ (null));
  let checkingUpdate = $state(false);
  let checkNotice = $state('');
  let scrolled = $state(false);
  let noticesOpen = $state(false);
  let noticesLoading = $state(false);
  let noticesText = $state('');

  async function openNoticesModal() {
    noticesOpen = true;
    if (noticesText) return;
    noticesLoading = true;
    try {
      const txt = typeof client?.elementsNotices === 'function' ? await client.elementsNotices() : '';
      noticesText = txt || '';
    } catch (err) {
      logUiError(client, 'about.elementsNotices', err);
      noticesText = '';
    } finally {
      noticesLoading = false;
    }
  }

  function closeNoticesModal() {
    noticesOpen = false;
  }

  /** @param {KeyboardEvent} e */
  function handleNoticesKeydown(e) {
    if (noticesOpen && e.key === 'Escape') {
      e.preventDefault();
      e.stopPropagation();
      closeNoticesModal();
    }
  }

  const checkCtrl = createUpdateCheckController({
    getClient: () => client,
    prefix: 'about-check',
    canCheck: () => appChannel !== 'msix-store',
    onChange: (patch) => {
      if (patch.checkingUpdate !== undefined) checkingUpdate = patch.checkingUpdate;
      if (patch.checkNotice !== undefined) checkNotice = patch.checkNotice;
    },
  });

  function handleCheckUpdate() {
    return checkCtrl.startCheck();
  }

  async function refreshTelemetryPreview() {
    if (typeof client?.getTelemetryPreview !== 'function') return;
    loadingTelemetryPreview = true;
    try {
      telemetryPreview = await client.getTelemetryPreview();
    } catch {
      telemetryPreview = null;
    } finally {
      loadingTelemetryPreview = false;
    }
  }

  function openTelemetrySheet() {
    telemetryError = '';
    telemetrySheetOpen = true;
    void refreshTelemetryPreview();
  }

  async function handleTelemetryToggle(next) {
    if (readonly) return;
    const prev = telemetryEnabled;
    telemetryEnabled = next;
    telemetryError = '';
    const r = await safeCall(client, 'about.updateSetting:telemetry.enabled', () => client.updateSetting('telemetry.enabled', next), {
      fallbackMessage: t('error.store.saveFailed'),
      onError: (_err, msg) => {
        telemetryError = msg;
      },
    });
    if (!r.ok) {
      telemetryEnabled = prev;
      return;
    }
    const serverVal = r.value?.state?.settings?.['telemetry.enabled'];
    if (r.value && r.value.ok === false) {
      telemetryEnabled = typeof serverVal === 'boolean' ? serverVal : prev;
      telemetryError = r.value.error || t('error.store.saveFailed');
      return;
    }
    if (r.value?.stale) {
      telemetryEnabled = typeof serverVal === 'boolean' ? serverVal : prev;
      await refreshTelemetryPreview();
      return;
    }
    telemetryEnabled = typeof serverVal === 'boolean' ? serverVal : next;
    await refreshTelemetryPreview();
  }

  $effect(() => {
    const c = client;
    let alive = true;
    c.getState()
      .then((s) => {
        if (!alive) return;
        version = s.version ?? '2.1.10';
        appChannel = s.channel ?? '';
        readonly = Boolean(s.readonly);
        telemetryEnabled = s.settings?.['telemetry.enabled'] ?? true;
      })
      .catch((err) => logUiError(c, 'about.getState', err));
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
        readonly = Boolean(e.state.readonly);
        telemetryEnabled = e.state.settings?.['telemetry.enabled'] ?? telemetryEnabled;
      } else if (e.type === 'update') {
        updateState = extractUpdateEnvelope(e.update).snapshot;
      } else {
        checkCtrl.handleCheckEvent(e);
      }
    });
    return () => {
      alive = false;
      unsub?.();
    };
  });

  onDestroy(() => {
    checkCtrl.dispose();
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
    // 바로 위 카드의 앱 소개 문구를 되풀이하지 않는다(2.1.9 실기 검수).
    return t('updateUi.checkNowSub');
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
              onclick={() => fireAndLog(client, 'about.updateOpen', () => client?.run?.('update.open'))}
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
      settingId="telemetry.enabled"
      label={t('about.privacy.label')}
      sub={telemetryEnabled ? t('about.privacy.subTelemetryOn') : t('about.privacy.subTelemetryOff')}
      stackOnNarrow={true}
    >
      <div class="ink-privacy-actions">
        <button
          type="button"
          class="ink-btn is-sm ink-focus"
          onclick={openTelemetrySheet}
        >
          {t('about.privacy.manageBtn')}
        </button>
      </div>
    </Row>
  </Group>

  <SectionLabel icon="file-text" title={t('about.ossHeading')} />
  <Group>
    <Row label={t('settings.info.opensource')} sub={t('about.ossSub')} stackOnNarrow={true}>
      <div class="ink-oss-list">
        <span class="ink-oss-line ink-mono">{t('about.ossFonts')}</span>
        <span class="ink-oss-line ink-mono">{t('about.ossLibs')}</span>
        <button
          type="button"
          class="ink-btn is-sm ink-focus ink-oss-btn"
          onclick={openNoticesModal}
        >
          {t('about.ossNoticesBtn')}
        </button>
      </div>
    </Row>
  </Group>
    </div>
  </div>
</div>

<Sheet
  bind:open={telemetrySheetOpen}
  width="md"
  title={t('about.telemetry.sheetTitle')}
  description={t('about.telemetry.sheetDesc')}
  confirmLabel=""
  cancelLabel={t('about.telemetry.sheetClose')}
>
  <div class="ink-tel-toggle-box">
    <div class="ink-tel-toggle-copy">
      <span class="ink-tel-toggle-label">{t('about.telemetry.toggleLabel')}</span>
      <span class="ink-tel-toggle-sub">{t('about.telemetry.toggleSub')}</span>
    </div>
    <Switch
      checked={telemetryEnabled}
      label={t('about.telemetry.toggleLabel')}
      disabled={readonly}
      onCheckedChange={handleTelemetryToggle}
    />
  </div>

  {#if telemetryError}
    <p class="ink-tel-error" role="alert">{telemetryError}</p>
  {/if}

  <div class="ink-tel-section">
    <p class="ink-tel-heading">{t('about.telemetry.recentHeading')}</p>
    {#if telemetryPreview}
      <p class="ink-tel-meta ink-mono">
        {t('about.telemetry.sheetMeta', {
          channel: telemetryPreview.channel,
          env: telemetryPreview.environment,
          endpoint: telemetryPreview.endpoint,
        })}
      </p>
      {#if !telemetryEnabled || !telemetryPreview.enabled}
        <p class="ink-tel-empty">{t('about.telemetry.sheetOff')}</p>
      {:else if telemetryPreview.items.length === 0}
        <p class="ink-tel-empty">{t('about.telemetry.sheetEmpty')}</p>
      {:else}
        <div class="ink-tel-list ink-scroll">
          {#each telemetryPreview.items as item, idx (`${item.timestamp}-${item.event}-${idx}`)}
            <div class="ink-tel-card">
              <div class="ink-tel-card-head">
                <span class="ink-tel-ev ink-mono">{item.event}</span>
                <span class="ink-tel-ts ink-mono">{item.timestamp}</span>
              </div>
              <pre class="ink-tel-json ink-mono">{JSON.stringify(item)}</pre>
            </div>
          {/each}
        </div>
      {/if}
    {:else if !loadingTelemetryPreview}
      <p class="ink-tel-empty">
        {telemetryEnabled ? t('about.telemetry.sheetEmpty') : t('about.telemetry.sheetOff')}
      </p>
    {/if}
  </div>
</Sheet>

{#if noticesOpen}
  <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
  <div
    class="ink-notices-scrim"
    role="dialog"
    aria-modal="true"
    aria-label={t('about.ossModalTitle')}
    tabindex="-1"
    onkeydown={handleNoticesKeydown}
    onclick={(e) => {
      if (e.target === e.currentTarget) closeNoticesModal();
    }}
  >
    <div class="ink-notices-dialog">
      <div class="ink-notices-head">
        <h3 class="ink-notices-title">{t('about.ossModalTitle')}</h3>
        <button type="button" class="ink-btn is-sm ink-focus" onclick={closeNoticesModal}>
          {t('about.ossModalClose')}
        </button>
      </div>
      <div class="ink-notices-body ink-scroll">
        {#if noticesLoading}
          <p class="ink-notices-empty">{t('about.ossLoading')}</p>
        {:else if noticesText}
          <pre class="ink-notices-pre ink-mono">{noticesText}</pre>
        {:else}
          <p class="ink-notices-empty">{t('about.ossEmpty')}</p>
        {/if}
      </div>
    </div>
  </div>
{/if}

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

  .ink-tel-toggle-box {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    padding: 10px 12px;
    border-radius: 10px;
    border: 1px solid var(--ink-line);
    background: var(--ink-surface-2, var(--ink-surface));
  }

  .ink-tel-toggle-copy {
    display: flex;
    flex-direction: column;
    gap: 2px;
    min-width: 0;
  }

  .ink-tel-toggle-label {
    font-size: 13px;
    font-weight: 600;
    color: var(--ink-text);
  }

  .ink-tel-toggle-sub {
    font-size: 11.5px;
    line-height: 1.45;
    color: var(--ink-sub);
  }

  .ink-tel-error {
    margin: 8px 0 0;
    font-size: 12px;
    color: var(--ink-danger-text);
  }

  .ink-tel-section {
    margin-top: 12px;
    padding-top: 10px;
    border-top: 1px solid var(--ink-hair, var(--ink-line));
  }

  .ink-tel-heading {
    margin: 0 0 4px;
    font-size: 12px;
    font-weight: 600;
    color: var(--ink-text-2);
  }

  .ink-tel-meta {
    margin: 0 0 8px;
    font-size: 11px;
    color: var(--ink-muted);
    overflow-wrap: anywhere;
  }

  .ink-tel-empty {
    margin: 6px 0 0;
    font-size: 12.5px;
    color: var(--ink-sub);
  }

  .ink-tel-list {
    max-height: 220px;
    display: flex;
    flex-direction: column;
    gap: 8px;
  }

  .ink-tel-card {
    padding: 8px 10px;
    border-radius: 8px;
    border: 1px solid var(--ink-line);
    background: var(--ink-surface-2, var(--ink-surface));
  }

  .ink-tel-card-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    margin-bottom: 4px;
  }

  .ink-tel-ev {
    font-size: 12px;
    font-weight: 600;
    color: var(--ink-text);
  }

  .ink-tel-ts {
    font-size: 11px;
    color: var(--ink-muted);
  }

  .ink-tel-json {
    margin: 0;
    font-size: 11px;
    line-height: 1.4;
    color: var(--ink-text-2);
    white-space: pre-wrap;
    overflow-wrap: anywhere;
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

  .ink-oss-btn {
    margin-top: 4px;
  }

  .ink-notices-scrim {
    position: fixed;
    inset: 0;
    z-index: 80;
    display: flex;
    align-items: center;
    justify-content: center;
    padding: 20px;
    background: var(--ink-scrim);
  }

  .ink-notices-dialog {
    width: min(680px, 100%);
    max-height: 82vh;
    display: flex;
    flex-direction: column;
    border-radius: var(--ink-r-modal);
    background: var(--ink-surface);
    border: 1px solid var(--ink-card-border);
    box-shadow: var(--ink-shadow-modal);
    overflow: hidden;
  }

  .ink-notices-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    padding: 12px 16px;
    border-bottom: 1px solid var(--ink-line);
    background: var(--ink-raised);
  }

  .ink-notices-title {
    margin: 0;
    font-size: var(--ink-fs-md);
    font-weight: 700;
    color: var(--ink-text);
  }

  .ink-notices-body {
    padding: 14px 16px;
    overflow: auto;
    flex: 1 1 auto;
  }

  .ink-notices-pre {
    margin: 0;
    font-size: 11.5px;
    line-height: 1.5;
    color: var(--ink-text-2);
    white-space: pre-wrap;
    word-break: break-word;
  }

  .ink-notices-empty {
    margin: 24px 0;
    text-align: center;
    font-size: var(--ink-fs-sm);
    color: var(--ink-sub);
  }
</style>
