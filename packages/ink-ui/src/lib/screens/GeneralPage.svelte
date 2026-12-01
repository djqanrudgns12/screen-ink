<script>
  import SectionLabel from '../components/SectionLabel.svelte';
  import Group from '../components/Group.svelte';
  import Row from '../components/Row.svelte';
  import Switch from '../components/Switch.svelte';
  import Segmented from '../components/Segmented.svelte';
  import Sheet from '../components/Sheet.svelte';
  import Keycap from '../components/Keycap.svelte';
  import FKeyVerifyCard from '../components/FKeyVerifyCard.svelte';
  import Icon from '../icons/Icon.svelte';
  import ConflictHowtoModal from './onboarding/ConflictHowtoModal.svelte';
  import { describeSettingChange } from '../models/settingsMeta.js';
  import { shortenPath } from '../models/template.js';
  import { summarizeCheckup } from '../models/onboarding.js';
  import { extractUpdateEnvelope } from '../models/updatePopup.js';
  import { t } from '../i18n/index.svelte.js';

  /**
   * S05 설정 · 일반 화면(F07 · R2-ONB-6 · R2-FIX-1, 13).
   * @type {{
   *   client: import('@screen-ink/client').InkClient,
   *   onTestingChange?: (testing: boolean) => void,
   *   onNavigateTab?: (tab: 'shortcuts' | 'capture' | 'draw' | 'general' | 'help' | 'info') => void,
   *   onOpenFirstRun?: () => void,
   * }}
   */
  let {
    client,
    onTestingChange = undefined,
    onNavigateTab = undefined,
    onOpenFirstRun = undefined,
  } = $props();

  let state = $state(null);
  let updateState = $state(/** @type {Record<string, any> | null} */ (null));
  let resetSheetOpen = $state(false);
  let importSheetOpen = $state(false);
  let importPreview = $state(null);
  let importError = $state('');
  let screenAsked = $state(false);
  let howtoOpen = $state(false);
  let checkingUpdate = $state(false);
  let checkNotice = $state('');
  let checkSeq = 0;
  let pendingCheckRequestId = '';
  /** @type {ReturnType<typeof setTimeout> | null} */
  let checkSafetyTimer = null;
  let includeShortcutsInDiag = $state(true);
  let bundlingDiag = $state(false);
  let fkeyPanelOpen = $state(false);
  let fkeyStartNonce = $state(0);
  let fkeyCancelNonce = $state(0);
  let telemetrySheetOpen = $state(false);
  /** @type {import('@screen-ink/client').TelemetryPreviewSnapshot | null} */
  let telemetryPreview = $state(null);
  let loadingTelemetryPreview = $state(false);

  async function openTelemetryPreview() {
    telemetrySheetOpen = true;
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

  async function handleExportDiagnostics() {
    if (bundlingDiag || typeof client?.exportDiagnostics !== 'function') return;
    bundlingDiag = true;
    try {
      await client.exportDiagnostics({ includeShortcuts: includeShortcutsInDiag });
    } catch {
      // 실패 안내는 Rust 섬에서 처리
    } finally {
      bundlingDiag = false;
    }
  }

  function runAction(action) {
    return client.run(/** @type {any} */ (action));
  }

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
    if (checkingUpdate) return;
    clearCheckSafetyTimer();
    const requestId = `check-${Date.now()}-${++checkSeq}`;
    pendingCheckRequestId = requestId;
    checkingUpdate = true;
    checkNotice = '';

    checkSafetyTimer = setTimeout(() => {
      if (pendingCheckRequestId !== requestId) return;
      if (typeof client.getUpdateCheckResult === 'function') {
        void client
          .getUpdateCheckResult(requestId)
          .then((found) => {
            if (pendingCheckRequestId !== requestId) return;
            if (found) {
              applyCheckOutcome(found);
            } else {
              // P2 #19: 늦게 도착하는 종결 이벤트를 받을 수 있도록 pendingCheckRequestId는 유지한다.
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
      await client.whenUpdateReady?.();
      await client.run('update.check', undefined, { requestId });
    } catch {
      if (pendingCheckRequestId === requestId) {
        clearCheckSafetyTimer();
        pendingCheckRequestId = '';
        checkingUpdate = false;
        checkNotice = t('updateUi.checkResult.failed');
      }
    }
  }

  function refreshPermsIfMac() {
    // 이름은 그대로 두되 두 OS 모두 — 마이크 권한은 Windows에도 있다
    void runAction('perm.refresh');
  }

  /** @type {ReturnType<typeof setInterval> | null} */
  let micWatch = null;
  /** 마이크 [허용 요청]·[열기] 뒤 30초 동안 1.5초마다 다시 읽어 OS 허용 창·설정에서 켠 순간 줄이 바뀌게 한다. */
  function watchMicPermission() {
    if (micWatch) clearInterval(micWatch);
    let left = 20;
    micWatch = setInterval(() => {
      void runAction('perm.refresh');
      left -= 1;
      if (left <= 0 || state?.microphone === 'granted') {
        if (micWatch) clearInterval(micWatch);
        micWatch = null;
      }
    }, 1500);
  }

  $effect(() => {
    let alive = true;
    client.getState().then((s) => {
      if (!alive) return;
      state = s;
      void runAction('perm.refresh');
    });
    if (typeof client.getUpdateState === 'function') {
      Promise.resolve(client.whenUpdateReady?.())
        .then(() => client.getUpdateState?.())
        .then((env) => {
          if (alive) updateState = extractUpdateEnvelope(env).snapshot;
        })
        .catch(() => {});
    }
    const off = client.subscribe((e) => {
      if (e.type === 'state') state = e.state;
      else if (e.type === 'update') {
        updateState = extractUpdateEnvelope(e.update).snapshot;
      } else if (e.type === 'updateCheckFinished' && e.result && e.result.requestId === pendingCheckRequestId) {
        applyCheckOutcome(e.result);
      }
    });
    return () => {
      alive = false;
      off();
      clearCheckSafetyTimer();
      if (micWatch) clearInterval(micWatch);
    };
  });

  function handleWindowFocus() {
    refreshPermsIfMac();
  }

  function handleVisibilityChange() {
    if (typeof document !== 'undefined' && document.visibilityState === 'visible') {
      refreshPermsIfMac();
    }
  }

  let settings = $derived(state?.settings ?? {});
  let platform = $derived(state?.platform ?? 'windows');
  let autostartNotice = $derived(state?.autostartNotice ?? '');
  let hasPendingUpdate = $derived(
    Boolean(
      updateState &&
        ['available', 'downloading', 'verifying', 'ready', 'applying'].includes(updateState?.status ?? ''),
    ),
  );
  let checkup = $derived(summarizeCheckup(state, { screenAsked }));
  let conflicts = $derived(state?.conflicts ?? { count: 0, app: undefined, combos: [] });

  let locationText = $derived.by(() => {
    const loc = state?.location;
    if (!loc) return '';
    const isMsix =
      Boolean(loc.packaged) ||
      state?.channel === 'msix-store' ||
      state?.channel === 'msix-direct';
    const kind = isMsix
      ? t('general.data.locationKindMsix')
      : loc.portable
        ? t('general.data.locationKindPortable')
        : t('general.data.locationKindInstalled');
    const short = shortenPath(loc.path ?? '', 32);
    return short ? `${kind} · ${short}` : kind;
  });

  let importChanges = $derived(
    (importPreview?.changes ?? []).map((c) => describeSettingChange(c, state?.shortcuts ?? [])),
  );
  let importWarnings = $derived(importPreview?.warnings ?? []);

  function setSetting(path, value) {
    client.updateSetting(path, value);
  }

  async function handleResetAll() {
    await client.resetAll();
  }

  async function handleImportClick() {
    importError = '';
    const res = await client.previewImport();
    if (!res || res.cancelled) return;
    if (!res.ok) {
      importError = res.error || t('general.data.importInvalid');
      return;
    }
    importPreview = res;
    importSheetOpen = true;
  }

  async function handleImportConfirm() {
    if (!importPreview?.path) return;
    const path = importPreview.path;
    importPreview = null;
    const res = await client.applyImport(path);
    if (res && !res.ok) {
      importError = res.error || t('general.data.importFailed');
    }
  }

  function handleImportCancel() {
    importPreview = null;
  }

  function handleFirstRunClick() {
    if (onOpenFirstRun) {
      onOpenFirstRun();
    } else {
      client.run('firstRun.open');
    }
  }
</script>

<svelte:window onfocus={handleWindowFocus} onvisibilitychange={handleVisibilityChange} />

<div class="ink-page">
  <header class="ink-page-head" data-tauri-drag-region>
    <h1 class="ink-page-title" data-tauri-drag-region>{t('general.title')}</h1>
  </header>

  <div class="ink-page-body ink-scroll">
    <div class="ink-page-inner">
    <section class="ink-section" data-setting-id="general.checkup">
      <div class="ink-checkup-head">
        <SectionLabel title={t('general.checkup.title')} />
        <span class="ink-checkup-summary" data-ok={checkup.allOk ? 'true' : undefined}>
          <Icon name={checkup.allOk ? 'check-circle' : 'warning-triangle'} size={13} />
          <span>
            {checkup.allOk
              ? t('general.checkup.summaryAllOk')
              : t('general.checkup.summaryIssues', { n: checkup.issueCount })}
          </span>
        </span>
      </div>
      <Group>
        {#if checkup.platform === 'macos'}
          {@const screenItem = checkup.items[0]}
          {@const axItem = checkup.items[1]}
          <Row
            label={t('general.checkup.screenLabel')}
            sub={screenItem.status === 'ok'
              ? t('general.checkup.screenOk')
              : screenItem.status === 'revoked'
                ? t('general.checkup.screenRevoked')
                : screenItem.status === 'relaunch'
                  ? t('general.checkup.screenRelaunch')
                  : t('general.checkup.screenOff')}
            status={screenItem.status === 'ok' ? 'ok' : 'attn'}
          >
            <div class="ink-inline-actions">
              {#if screenItem.status !== 'ok'}
                <button
                  type="button"
                  class="ink-sec-btn ink-focus"
                  onclick={() => {
                    screenAsked = true;
                    runAction('perm.screen');
                  }}
                >
                  {t('general.checkup.openBtn')}
                </button>
                <button
                  type="button"
                  class="ink-sec-btn ink-focus"
                  onclick={() => runAction('app.relaunch')}
                >
                  {t('general.checkup.relaunchBtn')}
                </button>
              {:else}
                <button
                  type="button"
                  class="ink-sec-btn ink-focus"
                  onclick={() => runAction('perm.screen')}
                >
                  {t('general.checkup.openBtn')}
                </button>
              {/if}
            </div>
          </Row>

          <Row
            label={t('general.checkup.axLabel')}
            sub={axItem.status === 'ok'
              ? t('general.checkup.axOk')
              : axItem.status === 'revoked'
                ? t('general.checkup.axRevoked')
                : t('general.checkup.axOff')}
            status={axItem.status === 'ok' ? 'ok' : 'attn'}
          >
            <button
              type="button"
              class="ink-sec-btn ink-focus"
              onclick={() => runAction('perm.accessibility')}
            >
              {t('general.checkup.openBtn')}
            </button>
          </Row>
        {:else}
          {@const conflictItem = checkup.items[0]}
          {@const autoItem = checkup.items[1]}
          <Row
            label={t('general.checkup.conflictsLabel')}
            sub={conflictItem.status === 'ok'
              ? t('general.checkup.conflictsOk')
              : conflictItem.app
                ? t('general.checkup.conflictsApp', { app: conflictItem.app, n: conflictItem.count })
                : t('general.checkup.conflictsGeneric', { n: conflictItem.count })}
            status={conflictItem.status === 'ok' ? 'ok' : 'attn'}
          >
            <div class="ink-inline-actions">
              {#if conflictItem.status !== 'ok' && conflictItem.app}
                <button
                  type="button"
                  class="ink-sec-btn ink-focus"
                  onclick={() => (howtoOpen = true)}
                >
                  {t('general.checkup.howtoBtn')}
                </button>
              {/if}
              <button
                type="button"
                class="ink-sec-btn ink-focus"
                onclick={() => onNavigateTab?.('shortcuts')}
              >
                {t('general.checkup.shortcutsBtn')}
              </button>
            </div>
          </Row>

          <Row
            label={t('general.checkup.autostartLabel')}
            sub={autoItem.notice
              ? autoItem.notice
              : autoItem.enabled
                ? t('general.checkup.autostartOn')
                : t('general.checkup.autostartOff')}
            status={autoItem.status === 'ok' ? 'ok' : autoItem.status === 'warn' ? 'attn' : ''}
          >
            {#if !autoItem.enabled}
              <button
                type="button"
                class="ink-sec-btn ink-focus"
                onclick={() => setSetting('general.autostart', true)}
              >
                {t('general.checkup.enableBtn')}
              </button>
            {/if}
          </Row>
        {/if}

        {#if checkup.mic && checkup.mic.status !== 'unsupported'}
          {@const micItem = checkup.mic}
          <div data-setting-id="general.checkup.mic">
            <Row
              label={t('general.checkup.micLabel')}
              sub={micItem.status === 'ok'
                ? t('general.checkup.micOk')
                : micItem.status === 'ask'
                  ? t('general.checkup.micAsk')
                  : t('general.checkup.micOff')}
              status={micItem.status === 'ok' ? 'ok' : micItem.isIssue ? 'attn' : ''}
            >
              <button
                type="button"
                class="ink-sec-btn ink-focus"
                onclick={() => {
                  void runAction('perm.microphone');
                  watchMicPermission();
                }}
              >
                {micItem.status === 'ask' ? t('general.checkup.micRequestBtn') : t('general.checkup.openBtn')}
              </button>
            </Row>
          </div>
        {/if}

        {#if checkup.fkey?.visible}
          {@const fkeyItem = checkup.fkey}
          <div data-setting-id="general.checkup.fkey">
            <Row
              label={t('general.checkup.fkeyLabel')}
              sub={fkeyItem.status === 'ok'
                ? t('general.checkup.fkeyOk')
                : fkeyItem.fkeyStatus === 'macMediaDefault'
                  ? t('general.checkup.fkeyMacMedia')
                  : fkeyItem.fkeyStatus === 'macThirdPartyUnverified'
                    ? fkeyItem.isLogitech
                      ? t('general.checkup.fkeyLogitech')
                      : t('general.checkup.fkeyThirdParty')
                    : t('general.checkup.fkeyUnknown')}
              status={fkeyItem.status === 'ok' ? 'ok' : fkeyItem.status === 'attn' ? 'attn' : ''}
            >
              <button
                type="button"
                class="ink-sec-btn ink-focus"
                onclick={() => {
                  if (!fkeyPanelOpen) {
                    fkeyPanelOpen = true;
                    fkeyStartNonce += 1;
                  } else {
                    fkeyCancelNonce += 1;
                    fkeyPanelOpen = false;
                  }
                }}
              >
                {t('general.checkup.fkeyTestBtn')}
              </button>
            </Row>
            {#if fkeyPanelOpen}
              <div class="ink-checkup-fkey-panel">
                <FKeyVerifyCard
                  {client}
                  keyboard={state?.keyboard}
                  shortcuts={state?.shortcuts ?? []}
                  {platform}
                  compact={true}
                  dismissible={true}
                  delegateCapture={Boolean(onTestingChange)}
                  cancelNonce={fkeyCancelNonce}
                  startNonce={fkeyStartNonce}
                  onDismiss={() => {
                    fkeyCancelNonce += 1;
                    fkeyPanelOpen = false;
                  }}
                  onTestingChange={(v) => onTestingChange?.(v)}
                />
              </div>
            {/if}
          </div>
        {/if}
      </Group>
    </section>

    <section class="ink-section">
      <SectionLabel title={t('general.appearance.title')} />
      <Group>
        <div data-setting-id="general.theme">
          <Row label={t('general.appearance.theme')} stackOnNarrow={true}>
            <Segmented
              label={t('general.appearance.theme')}
              value={settings['general.theme'] ?? 'system'}
              options={[
                { value: 'system', label: t('general.appearance.themeSystem') },
                { value: 'light', label: t('general.appearance.themeLight') },
                { value: 'dark', label: t('general.appearance.themeDark') },
              ]}
              onChange={(v) => setSetting('general.theme', v)}
            />
          </Row>
        </div>
        <div data-setting-id="general.textScale">
          <Row
            label={t('general.appearance.textScale')}
            sub={t('general.appearance.textScaleSub')}
            stackOnNarrow={true}
          >
            <Segmented
              label={t('general.appearance.textScale')}
              value={settings['general.textScale'] ?? 'normal'}
              options={[
                { value: 'normal', label: t('general.appearance.textScaleNormal') },
                { value: 'large', label: t('general.appearance.textScaleLarge') },
              ]}
              onChange={(v) => setSetting('general.textScale', String(v))}
            />
          </Row>
        </div>
        <div data-setting-id="general.lang">
          <Row label={t('general.appearance.lang')} stackOnNarrow={true}>
            <Segmented
              label={t('general.appearance.lang')}
              value={settings['general.lang'] ?? 'ko'}
              options={[
                { value: 'ko', label: t('general.appearance.langKo') },
                { value: 'en', label: t('general.appearance.langEn') },
              ]}
              onChange={(v) => setSetting('general.lang', v)}
            />
          </Row>
        </div>
      </Group>
    </section>

    <section class="ink-section">
      <SectionLabel title={t('general.startup.title')} />
      <Group>
        <div data-setting-id="general.autostart">
          <Row
            label={t('general.startup.autostart')}
            sub={t('general.startup.autostartSub')}
            warning={autostartNotice}
          >
            <Switch
              checked={Boolean(settings['general.autostart'])}
              label={t('general.startup.autostart')}
              onCheckedChange={(v) => setSetting('general.autostart', v)}
            />
          </Row>
        </div>
        <div data-setting-id="general.firstRun">
          <Row label={t('general.startup.firstRun')}>
            <button
              type="button"
              class="ink-sec-btn ink-focus"
              onclick={handleFirstRunClick}
            >
              {t('general.startup.reviewBtn')}
            </button>
          </Row>
        </div>
      </Group>
    </section>

    <section class="ink-section">
      <SectionLabel title={t('general.data.title')} />
      <Group>
        <div data-setting-id="general.location">
          <Row label={t('general.data.location')} sub={locationText} subMono={true} stackOnNarrow={true}>
            <button
              type="button"
              class="ink-sec-btn ink-focus"
              aria-label={t('general.data.openLocationAria')}
              onclick={() => runAction('settings.reveal')}
            >
              {t('general.data.openBtn')}
            </button>
          </Row>
        </div>
        <div data-setting-id="general.transfer">
          <Row label={t('general.data.transfer')} error={importError} stackOnNarrow={true}>
            <div class="ink-inline-actions">
              <button
                type="button"
                class="ink-sec-btn ink-focus"
                onclick={() => client.run('settings.export')}
              >
                {t('general.data.export')}
              </button>
              <button
                type="button"
                class="ink-sec-btn ink-focus"
                onclick={handleImportClick}
              >
                {t('general.data.import')}
              </button>
            </div>
          </Row>
        </div>
        <div data-setting-id="general.logs">
          <Row label={t('general.data.logs')} sub={t('general.data.logsSub')} stackOnNarrow={true}>
            <button
              type="button"
              class="ink-sec-btn ink-focus"
              onclick={() => client.run('logs.open')}
            >
              {t('general.data.logsOpen')}
            </button>
          </Row>
        </div>
        <div data-setting-id="about.diag">
          <Row label={t('about.diag.label')} sub={t('about.diag.sub')} stackOnNarrow={true}>
            <div class="ink-inline-actions">
              <label class="ink-diag-check">
                <input
                  type="checkbox"
                  class="ink-diag-checkbox ink-focus"
                  bind:checked={includeShortcutsInDiag}
                />
                <span>{t('about.diag.includeShortcuts')}</span>
              </label>
              <button
                type="button"
                class="ink-sec-btn ink-focus"
                disabled={bundlingDiag || typeof client?.exportDiagnostics !== 'function'}
                onclick={handleExportDiagnostics}
              >
                {bundlingDiag ? t('about.diag.bundlingBtn') : t('about.diag.bundleBtn')}
              </button>
            </div>
          </Row>
        </div>
        <div data-setting-id="general.reset">
          <Row
            label={t('general.data.reset')}
            sub={t('general.data.resetSub')}
            danger={true}
            stackOnNarrow={true}
          >
            <button
              type="button"
              class="ink-danger-btn ink-focus"
              onclick={() => (resetSheetOpen = true)}
            >
              {t('general.data.resetBtn')}
            </button>
          </Row>
        </div>
      </Group>
    </section>

    <section class="ink-section" data-setting-id="general.telemetry">
      <SectionLabel title={t('general.telemetry.title')} />
      <Group>
        <div data-setting-id="telemetry.enabled">
          <Row label={t('general.telemetry.label')} sub={t('general.telemetry.sub')} stackOnNarrow={true}>
            <div class="ink-inline-actions">
              <button
                type="button"
                class="ink-sec-btn ink-focus"
                disabled={typeof client?.getTelemetryPreview !== 'function'}
                onclick={openTelemetryPreview}
              >
                {t('general.telemetry.previewBtn')}
              </button>
              <Switch
                checked={settings['telemetry.enabled'] ?? true}
                label={t('general.telemetry.label')}
                onCheckedChange={(v) => setSetting('telemetry.enabled', v)}
              />
            </div>
          </Row>
        </div>
      </Group>
    </section>

    <section class="ink-section" data-setting-id="general.update">
      <SectionLabel title={t('updateUi.sectionTitle')} />
      <Group>
        {#if state?.channel === 'msix-store'}
          <div data-setting-id="update.storeManaged">
            <Row
              label={t('updateUi.versionLabel')}
              sub={`v${state?.version ?? '1.6.0'} · ${t('update.storeManaged')}`}
              subMono={true}
              stackOnNarrow={true}
            />
          </div>
        {:else}
          <div data-setting-id="update.auto">
            <Row label={t('updateUi.autoLabel')} sub={t('updateUi.autoSub')}>
              <Switch
                checked={settings['update.auto'] ?? true}
                label={t('updateUi.autoLabel')}
                onCheckedChange={(v) => setSetting('update.auto', v)}
              />
            </Row>
          </div>
          <div data-setting-id="update.check">
            <Row
              label={t('updateUi.versionLabel')}
              sub={hasPendingUpdate
                ? t('update.available', { v: updateState?.nextVersion || state?.version || '1.6.0' })
                : checkNotice
                  ? `v${state?.version ?? '1.6.0'} · ${checkNotice}`
                  : `v${state?.version ?? '1.6.0'}`}
              subMono={!checkNotice && !hasPendingUpdate}
              stackOnNarrow={true}
            >
              <div class="ink-upd-actions">
                {#if hasPendingUpdate}
                  <button
                    type="button"
                    class="ink-sec-btn ink-focus"
                    onclick={() => void runAction('update.open')}
                  >
                    {t('updateUi.openBtn')}
                  </button>
                {/if}
                <button
                  type="button"
                  class="ink-sec-btn ink-focus"
                  disabled={checkingUpdate}
                  onclick={handleCheckUpdate}
                >
                  {checkingUpdate ? t('updateUi.checkingBtn') : t('updateUi.checkBtn')}
                </button>
              </div>
            </Row>
          </div>
        {/if}
      </Group>
    </section>
    </div>
  </div>
</div>

<Sheet
  bind:open={importSheetOpen}
  width="md"
  title={importChanges.length > 0
    ? t('general.importSheet.titleCount', { n: importChanges.length })
    : t('general.importSheet.titleEmpty')}
  description={importChanges.length > 0
    ? t('general.importSheet.descCount')
    : t('general.importSheet.descEmpty')}
  confirmLabel={t('general.importSheet.confirm')}
  cancelLabel={t('general.importSheet.cancel')}
  confirmDisabled={importChanges.length === 0}
  onConfirm={handleImportConfirm}
  onCancel={handleImportCancel}
>
  {#if importChanges.length > 0}
    <div class="ink-import-list ink-scroll">
      {#each importChanges as item (item.path)}
        <div class="ink-import-row">
          <span class="ink-import-label">{item.label}</span>
          <span class="ink-import-diff">
            {#if item.isShortcut}
              {#if item.beforeCombo}
                <Keycap combo={item.beforeCombo} {platform} variant="dim" />
              {:else}
                <span class="ink-import-before">{t('general.importSheet.emptyKey')}</span>
              {/if}
              <span class="ink-import-arrow" aria-hidden="true">→</span>
              {#if item.afterCombo}
                <Keycap combo={item.afterCombo} {platform} />
              {:else}
                <span class="ink-import-after">{t('general.importSheet.emptyKey')}</span>
              {/if}
            {:else}
              <span class="ink-import-before">{item.beforeText}</span>
              <span class="ink-import-arrow" aria-hidden="true">→</span>
              <span class="ink-import-after">{item.afterText}</span>
            {/if}
          </span>
        </div>
      {/each}
    </div>
  {/if}
  {#if importWarnings.length > 0}
    <div class="ink-import-warns">
      {#each importWarnings as warn, i (i)}
        <p class="ink-import-warn">{warn}</p>
      {/each}
    </div>
  {/if}
</Sheet>

<Sheet
  bind:open={resetSheetOpen}
  title={t('general.resetSheet.title')}
  description={t('general.resetSheet.desc')}
  confirmLabel={t('general.resetSheet.confirm')}
  cancelLabel={t('general.resetSheet.cancel')}
  danger={true}
  dangerDelaySeconds={3}
  onConfirm={handleResetAll}
/>

<Sheet
  bind:open={telemetrySheetOpen}
  width="md"
  title={t('general.telemetry.sheetTitle')}
  description={t('general.telemetry.sheetDesc')}
  confirmLabel=""
  cancelLabel={t('general.telemetry.sheetClose')}
>
  {#if telemetryPreview}
    <p class="ink-tel-meta ink-mono">
      {t('general.telemetry.sheetMeta', {
        channel: telemetryPreview.channel,
        env: telemetryPreview.environment,
        endpoint: telemetryPreview.endpoint,
      })}
    </p>
    {#if !telemetryPreview.enabled}
      <p class="ink-tel-empty">{t('general.telemetry.sheetOff')}</p>
    {:else if telemetryPreview.items.length === 0}
      <p class="ink-tel-empty">{t('general.telemetry.sheetEmpty')}</p>
    {:else}
      <div class="ink-tel-list ink-scroll">
        {#each telemetryPreview.items as item, idx (`${item.timestamp}-${item.event}-${idx}`)}
          <div class="ink-tel-card">
            <div class="ink-tel-card-head">
              <span class="ink-tel-ev ink-mono">{item.event}</span>
              <span class="ink-tel-ts ink-mono">{item.timestamp}</span>
            </div>
            <pre class="ink-tel-json ink-mono">{JSON.stringify(item.properties)}</pre>
          </div>
        {/each}
      </div>
    {/if}
  {:else if !loadingTelemetryPreview}
    <p class="ink-tel-empty">
      {(settings['telemetry.enabled'] ?? true) ? t('general.telemetry.sheetEmpty') : t('general.telemetry.sheetOff')}
    </p>
  {/if}
</Sheet>

<ConflictHowtoModal
  bind:open={howtoOpen}
  appName={conflicts.app ?? ''}
  onOpenShortcuts={() => onNavigateTab?.('shortcuts')}
/>

<style>
  .ink-section {
    display: flex;
    flex-direction: column;
  }

  .ink-checkup-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    flex-wrap: wrap;
    gap: 4px 10px;
  }

  .ink-checkup-summary {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    font-size: 11px;
    font-weight: 500;
    color: var(--ink-attn);
    margin-bottom: 6px;
  }

  .ink-checkup-summary[data-ok='true'] {
    color: var(--ink-ok);
  }

  .ink-checkup-fkey-panel {
    padding: 0 12px 10px;
  }

  .ink-inline-actions {
    display: inline-flex;
    align-items: center;
    flex-wrap: wrap;
    justify-content: flex-end;
    gap: 6px;
  }

  .ink-diag-check {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    font-size: 12px;
    color: var(--ink-text-2);
    white-space: nowrap;
    cursor: pointer;
    user-select: none;
  }

  .ink-diag-checkbox {
    width: 14px;
    height: 14px;
    margin: 0;
    accent-color: var(--ink-accent);
    cursor: pointer;
  }

  .ink-sec-btn {
    height: 24px;
    padding: 0 10px;
    border: 0;
    border-radius: var(--ink-r-btn);
    background: var(--ink-btn-sec-bg);
    box-shadow: var(--ink-btn-sec-shadow);
    color: var(--ink-text);
    font-family: inherit;
    font-size: 12px;
    white-space: nowrap;
    cursor: pointer;
    flex: none;
  }

  .ink-sec-btn:hover:not(:disabled) {
    background: var(--ink-hover);
  }

  .ink-sec-btn:active:not(:disabled) {
    opacity: 0.85;
  }

  .ink-sec-btn:disabled {
    opacity: 0.45;
    cursor: not-allowed;
  }

  .ink-danger-btn {
    height: 26px;
    padding: 0 11px;
    border: 0;
    border-radius: var(--ink-r-btn);
    background: color-mix(in srgb, var(--ink-danger) 14%, transparent);
    box-shadow: inset 0 0 0 1px color-mix(in srgb, var(--ink-danger) 35%, transparent);
    color: var(--ink-danger-text);
    font-family: inherit;
    font-size: 12px;
    font-weight: 500;
    white-space: nowrap;
    cursor: pointer;
    flex: none;
  }

  .ink-danger-btn:hover {
    background: var(--ink-danger);
    color: var(--ink-island-text);
  }

  .ink-import-list {
    max-height: 220px;
    overflow-y: auto;
    border-top: 1px solid var(--ink-hair);
    border-bottom: 1px solid var(--ink-hair);
  }

  .ink-import-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    flex-wrap: wrap;
    gap: 8px 10px;
    min-height: 30px;
    padding: 4px 2px;
    border-top: 1px solid var(--ink-hair);
    font-size: 12.5px;
  }

  .ink-import-row:first-child {
    border-top: 0;
  }

  .ink-import-label {
    color: var(--ink-text);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
    min-width: 0;
  }

  .ink-import-diff {
    display: inline-flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 6px;
    flex: none;
    max-width: 100%;
    white-space: nowrap;
  }

  .ink-import-before {
    font-size: 11.5px;
    color: var(--ink-sub);
    white-space: normal;
    overflow-wrap: anywhere;
  }

  .ink-import-arrow {
    font-size: 11px;
    color: var(--ink-sub);
  }

  .ink-import-after {
    font-size: 12px;
    font-weight: 500;
    color: var(--ink-text);
    white-space: normal;
    overflow-wrap: anywhere;
  }

  .ink-import-warns {
    margin-top: 8px;
    display: flex;
    flex-direction: column;
    gap: 4px;
  }

  .ink-import-warn {
    margin: 0;
    font-size: 11.5px;
    color: var(--ink-accent-text);
  }

  [data-setting-id='about.diag'] :global(.ink-row) {
    padding-top: 6px;
    padding-bottom: 6px;
  }

  [data-setting-id='about.diag'] :global(.ink-row-sub) {
    white-space: normal;
    overflow: visible;
    text-overflow: clip;
    text-align: right;
    line-height: 1.35;
  }

  @container ink-row (max-width: 470px) {
    [data-setting-id='about.diag'] :global(.ink-row-sub) {
      text-align: left;
    }
  }

  .ink-upd-actions {
    display: flex;
    align-items: center;
    gap: 8px;
    flex-wrap: wrap;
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
    max-height: 280px;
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
</style>
