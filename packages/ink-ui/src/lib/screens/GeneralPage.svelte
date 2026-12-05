<script>
  import { onDestroy } from 'svelte';
  import Banner from '../components/Banner.svelte';
  import PageHeader from '../components/PageHeader.svelte';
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
  import { createUpdateCheckController } from '../models/updateCheckController.js';
  import { fireAndLog, formatErrorMessage, logUiError, safeCall } from '../models/safeCall.js';
  import { t } from '../i18n/index.svelte.js';

  /**
   * S05 설정 · 일반 화면(F07 · R2-ONB-6 · R2-FIX-1, 13).
   * @type {{
   *   client: import('@screen-ink/client').InkClient,
   *   onTestingChange?: (testing: boolean) => void,
   *   onNavigateTab?: (tab: 'shortcuts' | 'capture' | 'draw' | 'general' | 'help' | 'info') => void,
   * }}
   */
  let {
    client,
    onTestingChange = undefined,
    onNavigateTab = undefined,
  } = $props();

  let state = $state.raw(null);
  let updateState = $state.raw(/** @type {Record<string, any> | null} */ (null));
  let resetSheetOpen = $state(false);
  let importSheetOpen = $state(false);
  let importPreview = $state(null);
  let importError = $state('');
  let actionError = $state('');
  let screenAsked = $state(false);
  let howtoOpen = $state(false);
  let scrolled = $state(false);
  let checkingUpdate = $state(false);
  let checkNotice = $state('');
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
    actionError = '';
    return fireAndLog(client, `general.run:${action}`, () => client.run(/** @type {any} */ (action)), {
      fallbackMessage: t('error.ui.requestFailed'),
      onError: (_err, msg) => {
        actionError = msg;
      },
    });
  }

  function refreshPermsInBackground(targetClient = client) {
    fireAndLog(targetClient, 'general.permRefresh', () => targetClient.run('perm.refresh'));
  }

  const checkCtrl = createUpdateCheckController({
    getClient: () => client,
    prefix: 'check',
    onChange: (patch) => {
      if (patch.checkingUpdate !== undefined) checkingUpdate = patch.checkingUpdate;
      if (patch.checkNotice !== undefined) checkNotice = patch.checkNotice;
    },
  });

  function handleCheckUpdate() {
    return checkCtrl.startCheck();
  }

  function refreshPermsIfMac() {
    // 이름은 그대로 두되 두 OS 모두 — 마이크 권한은 Windows에도 있다
    refreshPermsInBackground();
  }

  /** @type {ReturnType<typeof setInterval> | null} */
  let micWatch = null;
  /** 마이크 [허용 요청]·[열기] 뒤 30초 동안 1.5초마다 다시 읽어 OS 허용 창·설정에서 켠 순간 줄이 바뀌게 한다. */
  function watchMicPermission() {
    if (micWatch) clearInterval(micWatch);
    let left = 20;
    micWatch = setInterval(() => {
      refreshPermsInBackground();
      left -= 1;
      if (left <= 0 || state?.microphone === 'granted') {
        if (micWatch) clearInterval(micWatch);
        micWatch = null;
      }
    }, 1500);
  }

  $effect(() => {
    const c = client;
    let alive = true;
    c.getState()
      .then((s) => {
        if (!alive) return;
        state = s;
        refreshPermsInBackground(c);
      })
      .catch((err) => logUiError(c, 'general.getState', err));
    if (typeof c.getUpdateState === 'function') {
      Promise.resolve(c.whenUpdateReady?.())
        .then(() => c.getUpdateState?.())
        .then((env) => {
          if (alive) updateState = extractUpdateEnvelope(env).snapshot;
        })
        .catch(() => {});
    }
    const off = c.subscribe((e) => {
      if (e.type === 'state') state = e.state;
      else if (e.type === 'update') {
        updateState = extractUpdateEnvelope(e.update).snapshot;
      } else {
        checkCtrl.handleCheckEvent(e);
      }
    });
    return () => {
      alive = false;
      off();
    };
  });

  onDestroy(() => {
    checkCtrl.dispose();
    if (micWatch) {
      clearInterval(micWatch);
      micWatch = null;
    }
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
  let readonly = $derived(Boolean(state?.readonly));
  let autostartNotice = $derived(state?.autostartNotice ?? '');
  // MSIX판에서만 실린다(앱이 바탕화면 바로가기를 만든다). 없으면 줄을 숨긴다.
  let desktopShortcut = $derived(state?.desktopShortcut ?? null);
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

  /** 저장이 받아들여졌는지를 돌려준다(나눔 단추가 실패 때 원래 선택으로 되돌리는 데 쓴다). */
  function setSetting(path, value) {
    if (readonly) return Promise.resolve(false);
    actionError = '';
    return safeCall(client, `general.updateSetting:${path}`, () => client.updateSetting(path, value), {
      fallbackMessage: t('error.store.saveFailed'),
      onError: (_err, msg) => {
        actionError = msg;
      },
    }).then((r) => {
      if (r.ok && r.value && r.value.ok === false) {
        actionError = r.value.error || t('error.store.saveFailed');
        return false;
      }
      return r.ok;
    });
  }

  function setDesktopShortcut(enabled) {
    if (!state) return;
    state = { ...state, desktopShortcut: enabled };
    fireAndLog(client, 'general.desktopShortcut', () => client.run('desktopShortcut.set', enabled ? 1 : 0));
  }

  async function handleResetAll() {
    if (readonly) return;
    actionError = '';
    const r = await safeCall(client, 'general.resetAll', () => client.resetAll(), {
      fallbackMessage: t('error.ui.resetFailed'),
      onError: (_err, msg) => {
        actionError = msg;
      },
    });
    if (r.ok && r.value && r.value.ok === false) {
      actionError = r.value.error || t('error.ui.resetFailed');
    }
  }

  async function handleImportClick() {
    if (readonly) return;
    importError = '';
    const r = await safeCall(client, 'general.previewImport', () => client.previewImport(), {
      fallbackMessage: t('general.data.importFailed'),
      onError: (_err, msg) => {
        importError = msg;
      },
    });
    if (!r.ok) return;
    const res = r.value;
    if (!res || res.cancelled) return;
    if (!res.ok) {
      importError = res.error || t('general.data.importInvalid');
      return;
    }
    importPreview = res;
    importSheetOpen = true;
  }

  async function handleImportConfirm() {
    if (readonly || !importPreview?.path) return;
    const path = importPreview.path;
    importPreview = null;
    importError = '';
    const r = await safeCall(client, 'general.applyImport', () => client.applyImport(path), {
      fallbackMessage: t('general.data.importFailed'),
      onError: (_err, msg) => {
        importError = msg;
      },
    });
    if (r.ok && r.value && !r.value.ok) {
      importError = r.value.error || t('general.data.importFailed');
    }
  }

  function handleImportCancel() {
    importPreview = null;
  }
</script>

<svelte:window onfocus={handleWindowFocus} onvisibilitychange={handleVisibilityChange} />

<div class="ink-page">
  <PageHeader
    icon="settings"
    title={t('general.title')}
    subtitle={t('general.subtitle')}
    {scrolled}
  />

  <div class="ink-page-body ink-scroll" onscroll={(e) => { scrolled = e.currentTarget.scrollTop > 4; }}>
    <div class="ink-page-inner">
    {#if actionError}
      <Banner
        kind="problem"
        message={actionError}
        secondaryLabel={t('settings.close')}
        onSecondary={() => (actionError = '')}
      />
    {/if}
    <section class="ink-section" data-setting-id="general.checkup">
      <SectionLabel icon="shield-check" title={t('general.checkup.title')}>
        {#snippet right()}
          <span class="ink-status-pill" data-tone={checkup.allOk ? 'ok' : 'attn'}>
            <span class="ink-status-pill-dot" aria-hidden="true"></span>
            <span>
              {checkup.allOk
                ? t('general.checkup.summaryAllOk')
                : checkup.issueCount > 0
                  ? t('general.checkup.summaryIssues', { n: checkup.issueCount })
                  : t('general.checkup.summaryChecking')}
            </span>
          </span>
        {/snippet}
      </SectionLabel>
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
          >
            <div class="ink-inline-actions">
              <span class="ink-status-pill" data-tone={screenItem.status === 'ok' ? 'ok' : 'attn'}>
                <span class="ink-status-pill-dot" aria-hidden="true"></span>
                <span>{screenItem.status === 'ok' ? t('general.checkup.badgeOk') : t('general.checkup.badgeAttn')}</span>
              </span>
              {#if screenItem.status !== 'ok'}
                <button
                  type="button"
                  class="ink-btn is-sm ink-focus"
                  onclick={() => {
                    screenAsked = true;
                    runAction('perm.screen');
                  }}
                >
                  {t('general.checkup.openBtn')}
                </button>
                <button
                  type="button"
                  class="ink-btn is-sm ink-focus"
                  onclick={() => runAction('app.relaunch')}
                >
                  {t('general.checkup.relaunchBtn')}
                </button>
              {:else}
                <button
                  type="button"
                  class="ink-btn is-sm ink-focus"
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
          >
            <div class="ink-inline-actions">
              <span class="ink-status-pill" data-tone={axItem.status === 'ok' ? 'ok' : 'attn'}>
                <span class="ink-status-pill-dot" aria-hidden="true"></span>
                <span>{axItem.status === 'ok' ? t('general.checkup.badgeOk') : t('general.checkup.badgeAttn')}</span>
              </span>
              <button
                type="button"
                class="ink-btn is-sm ink-focus"
                onclick={() => runAction('perm.accessibility')}
              >
                {t('general.checkup.openBtn')}
              </button>
            </div>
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
          >
            <div class="ink-inline-actions">
              <span class="ink-status-pill" data-tone={conflictItem.status === 'ok' ? 'ok' : 'attn'}>
                <span class="ink-status-pill-dot" aria-hidden="true"></span>
                <span>{conflictItem.status === 'ok' ? t('general.checkup.badgeOk') : t('general.checkup.badgeAttn')}</span>
              </span>
              {#if conflictItem.status !== 'ok' && conflictItem.app}
                <button
                  type="button"
                  class="ink-btn is-sm ink-focus"
                  onclick={() => (howtoOpen = true)}
                >
                  {t('general.checkup.howtoBtn')}
                </button>
              {/if}
              <button
                type="button"
                class="ink-btn is-sm ink-focus"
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
          >
            <div class="ink-inline-actions">
              <span class="ink-status-pill" data-tone={autoItem.status === 'ok' ? 'ok' : 'attn'}>
                <span class="ink-status-pill-dot" aria-hidden="true"></span>
                <span>{autoItem.status === 'ok' ? t('general.checkup.badgeOk') : t('general.checkup.badgeAttn')}</span>
              </span>
              {#if !autoItem.enabled}
                <button
                  type="button"
                  class="ink-btn is-sm ink-focus"
                  disabled={readonly}
                  onclick={() => setSetting('general.autostart', true)}
                >
                  {t('general.checkup.enableBtn')}
                </button>
              {/if}
            </div>
          </Row>
        {/if}

        {#if checkup.mic && checkup.mic.status !== 'unsupported'}
          {@const micItem = checkup.mic}
          <Row
            settingId="general.checkup.mic"
            label={t('general.checkup.micLabel')}
            sub={micItem.status === 'ok'
              ? t('general.checkup.micOk')
              : micItem.status === 'ask'
                ? t('general.checkup.micAsk')
                : micItem.status === 'checking'
                  ? t('general.checkup.micChecking')
                  : t('general.checkup.micOff')}
          >
            <div class="ink-inline-actions">
              <span class="ink-status-pill" data-tone={micItem.status === 'ok' ? 'ok' : 'attn'}>
                <span class="ink-status-pill-dot" aria-hidden="true"></span>
                <span>
                  {micItem.status === 'ok'
                    ? t('general.checkup.badgeOk')
                    : micItem.status === 'checking'
                      ? t('general.checkup.badgeChecking')
                      : t('general.checkup.badgeAttn')}
                </span>
              </span>
              {#if micItem.status !== 'checking'}
                <button
                  type="button"
                  class="ink-btn is-sm ink-focus"
                  onclick={() => {
                    void runAction('perm.microphone');
                    watchMicPermission();
                  }}
                >
                  {micItem.status === 'ask' ? t('general.checkup.micRequestBtn') : t('general.checkup.openBtn')}
                </button>
              {/if}
            </div>
          </Row>
        {/if}

        {#if checkup.fkey?.visible}
          {@const fkeyItem = checkup.fkey}
          <Row
            settingId="general.checkup.fkey"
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
          >
            <div class="ink-inline-actions">
              <span class="ink-status-pill" data-tone={fkeyItem.status === 'ok' ? 'ok' : 'attn'}>
                <span class="ink-status-pill-dot" aria-hidden="true"></span>
                <span>{fkeyItem.status === 'ok' ? t('general.checkup.badgeOk') : t('general.checkup.badgeAttn')}</span>
              </span>
              <button
                type="button"
                class="ink-btn is-sm ink-focus"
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
            </div>
          </Row>
          {#if fkeyPanelOpen}
            <div class="ink-checkup-fkey-panel">
              <FKeyVerifyCard
                {client}
                keyboard={state?.keyboard}
                shortcuts={state?.shortcuts ?? []}
                {platform}
                {readonly}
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
        {/if}
      </Group>
    </section>

    <section class="ink-section">
      <SectionLabel icon="sun-moon" title={t('general.appearance.title')} />
      <Group>
        <Row
          settingId="general.theme"
          label={t('general.appearance.theme')}
          sub={t('general.appearance.themeSub')}
          stackOnNarrow={true}
        >
          <Segmented
            label={t('general.appearance.theme')}
            value={settings['general.theme'] ?? 'system'}
            disabled={readonly}
            options={[
              { value: 'system', label: t('general.appearance.themeSystem') },
              { value: 'light', label: t('general.appearance.themeLight') },
              { value: 'dark', label: t('general.appearance.themeDark') },
            ]}
            onChange={(v) => setSetting('general.theme', v)}
          />
        </Row>
        <Row
          settingId="general.textScale"
          label={t('general.appearance.textScale')}
          sub={t('general.appearance.textScaleSub')}
          stackOnNarrow={true}
        >
          <Segmented
            label={t('general.appearance.textScale')}
            value={settings['general.textScale'] ?? 'normal'}
            disabled={readonly}
            options={[
              { value: 'normal', label: t('general.appearance.textScaleNormal') },
              { value: 'large', label: t('general.appearance.textScaleLarge') },
            ]}
            onChange={(v) => setSetting('general.textScale', String(v))}
          />
        </Row>
        <Row
          settingId="general.lang"
          label={t('general.appearance.lang')}
          sub={t('general.appearance.langSub')}
          stackOnNarrow={true}
        >
          <Segmented
            label={t('general.appearance.lang')}
            value={settings['general.lang'] ?? 'ko'}
            disabled={readonly}
            options={[
              { value: 'ko', label: t('general.appearance.langKo') },
              { value: 'en', label: t('general.appearance.langEn') },
            ]}
            onChange={(v) => setSetting('general.lang', v)}
          />
        </Row>
      </Group>
    </section>

    <section class="ink-section">
      <SectionLabel icon="power" title={t('general.startup.title')} />
      <Group>
        <Row
          settingId="general.autostart"
          label={t('general.startup.autostart')}
          sub={t('general.startup.autostartSub')}
          warning={autostartNotice}
        >
          <Switch
            checked={Boolean(settings['general.autostart'])}
            label={t('general.startup.autostart')}
            disabled={readonly}
            onCheckedChange={(v) => setSetting('general.autostart', v)}
          />
        </Row>
        {#if desktopShortcut != null}
          <Row label={t('general.startup.desktopShortcut')} sub={t('general.startup.desktopShortcutSub')}>
            <Switch
              checked={desktopShortcut}
              label={t('general.startup.desktopShortcut')}
              onCheckedChange={setDesktopShortcut}
            />
          </Row>
        {/if}
      </Group>
    </section>

    <section class="ink-section">
      <SectionLabel icon="database" title={t('general.data.title')} />
      <Group>
        <Row
          settingId="general.location"
          label={t('general.data.location')}
          subLead={t('general.data.locationLead')}
          subCode={locationText}
          stackOnNarrow={true}
        >
          <button
            type="button"
            class="ink-btn is-sm ink-focus"
            aria-label={t('general.data.openLocationAria')}
            onclick={() => runAction('settings.reveal')}
          >
            {t('general.data.openBtn')}
          </button>
        </Row>
        <Row
          settingId="general.transfer"
          label={t('general.data.transfer')}
          sub={t('general.data.transferSub')}
          error={importError}
          stackOnNarrow={true}
        >
          <div class="ink-inline-actions">
            <button
              type="button"
              class="ink-btn is-sm ink-focus"
              onclick={() => runAction('settings.export')}
            >
              {t('general.data.export')}
            </button>
            <button
              type="button"
              class="ink-btn is-sm ink-focus"
              disabled={readonly}
              onclick={handleImportClick}
            >
              {t('general.data.import')}
            </button>
          </div>
        </Row>
        <Row
          settingId="general.logs"
          label={t('general.data.logs')}
          sub={t('general.data.logsSub')}
          stackOnNarrow={true}
        >
          <button
            type="button"
            class="ink-btn is-sm ink-focus"
            onclick={() => runAction('logs.open')}
          >
            {t('general.data.logsOpen')}
          </button>
        </Row>
        <Row
          settingId="about.diag"
          label={t('about.diag.label')}
          sub={t('about.diag.sub')}
          stackOnNarrow={true}
        >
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
              class="ink-btn is-sm ink-focus"
              disabled={bundlingDiag || typeof client?.exportDiagnostics !== 'function'}
              onclick={handleExportDiagnostics}
            >
              {bundlingDiag ? t('about.diag.bundlingBtn') : t('about.diag.bundleBtn')}
            </button>
          </div>
        </Row>
        <Row
          settingId="general.reset"
          label={t('general.data.reset')}
          sub={t('general.data.resetSub')}
          danger={true}
          stackOnNarrow={true}
        >
          <button
            type="button"
            class="ink-btn is-danger is-sm ink-focus"
            disabled={readonly}
            onclick={() => (resetSheetOpen = true)}
          >
            {t('general.data.resetBtn')}
          </button>
        </Row>
      </Group>
    </section>

    <section class="ink-section" data-setting-id="general.telemetry">
      <SectionLabel icon="shield-check" title={t('general.telemetry.title')} />
      <Group>
        <Row
          settingId="telemetry.enabled"
          label={t('general.telemetry.label')}
          sub={t('general.telemetry.sub')}
          stackOnNarrow={true}
        >
          <div class="ink-inline-actions">
            <button
              type="button"
              class="ink-btn is-sm ink-focus"
              disabled={typeof client?.getTelemetryPreview !== 'function'}
              onclick={openTelemetryPreview}
            >
              {t('general.telemetry.previewBtn')}
            </button>
            <Switch
              checked={settings['telemetry.enabled'] ?? true}
              label={t('general.telemetry.label')}
              disabled={readonly}
              onCheckedChange={(v) => setSetting('telemetry.enabled', v)}
            />
          </div>
        </Row>
      </Group>
    </section>

    <section class="ink-section" data-setting-id="general.update">
      <SectionLabel icon="refresh-cw" title={t('updateUi.sectionTitle')} />
      <Group>
        {#if state?.channel === 'msix-store'}
          <Row
            settingId="update.storeManaged"
            label={t('updateUi.versionLabel')}
            subLead={t('update.storeManaged')}
            subCode={`v${state?.version ?? '1.8.10'}`}
            stackOnNarrow={true}
          />
        {:else}
          <Row
            settingId="update.auto"
            label={t('updateUi.autoLabel')}
            sub={t('updateUi.autoSub')}
          >
            <Switch
              checked={settings['update.auto'] ?? true}
              label={t('updateUi.autoLabel')}
              disabled={readonly}
              onCheckedChange={(v) => setSetting('update.auto', v)}
            />
          </Row>
          <Row
            settingId="update.check"
            label={t('updateUi.versionLabel')}
            subLead={hasPendingUpdate
              ? t('update.available', { v: updateState?.nextVersion || state?.version || '1.8.10' })
              : (checkNotice || t('updateUi.checkSub'))}
            subCode={`v${state?.version ?? '1.8.10'}`}
            stackOnNarrow={true}
          >
            <div class="ink-upd-actions">
              {#if hasPendingUpdate}
                <button
                  type="button"
                  class="ink-btn is-sm is-accent ink-focus"
                  onclick={() => void runAction('update.open')}
                >
                  {t('updateUi.openBtn')}
                </button>
              {/if}
              <button
                type="button"
                class="ink-btn is-sm ink-focus"
                disabled={checkingUpdate}
                onclick={handleCheckUpdate}
              >
                {checkingUpdate ? t('updateUi.checkingBtn') : t('updateUi.checkBtn')}
              </button>
            </div>
          </Row>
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
    gap: 12px;
  }

  .ink-checkup-fkey-panel {
    padding: 0 16px 12px;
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
