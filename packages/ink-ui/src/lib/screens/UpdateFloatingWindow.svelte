<script>
  import { onMount } from 'svelte';
  import AppIcon from '../icons/AppIcon.svelte';
  import Icon from '../icons/Icon.svelte';
  import UpdateStoreActions from '../components/update/UpdateStoreActions.svelte';
  import { locale, syncLang, t } from '../i18n/index.svelte.js';
  import {
    RETRY_COOLDOWN_MS,
    canOfferManualDownload,
    formatBytes,
    formatEta,
    formatSpeed,
    normalizeUpdateState,
    resolveChannelProfile,
    resolveIncomingUpdate,
    resolveUpdateErrorText,
    shouldAutoSwitchToStatus,
    shouldEmphasizeManualDownload,
    trackDownloadFailureCount,
  } from '../models/updatePopup.js';
  import { attachSelfLayoutReporter } from '../models/selfLayoutReporter.js';

  /**
   * 이동형 업데이트 플로팅 팝업(Editorial Glass · 344×516 단일 연속 표면).
   * - 자동 업데이트 ON/OFF 토글은 팝업에 두지 않는다(설정 › 일반 › 업데이트에 분리 유지).
   * - [지금 업데이트] 클릭 시 릴리스 노트 → 진행 상태 탭으로 자동 전환한다.
   *
   * @type {{
   *   client?: import('@screen-ink/client').InkClient,
   *   update?: import('@screen-ink/client').UpdateState | null,
   *   platform?: 'windows' | 'macos',
   *   onClose?: () => void,
   * }}
   */
  let {
    client = undefined,
    update = null,
    platform: platformProp = undefined,
    onClose = undefined,
  } = $props();

  /** @type {'notes' | 'status'} */
  let activeTab = $state('notes');
  /** @type {any} */
  let rawState = $state.raw(null);
  /** @type {'windows' | 'macos'} */
  let platform = $state('windows');
  /** @type {string | null} */
  let lastStatus = null;
  let lastRevision = 0;
  let downloadFailTracker = $state({ offerId: '', lastRevision: 0, count: 0 });
  let retryCoolingDown = $state(false);
  /** @type {ReturnType<typeof setTimeout> | null} */
  let retryCooldownTimer = null;
  /** @type {HTMLElement | null} */
  let panelEl = $state(null);

  function clearRetryCooldown() {
    if (retryCooldownTimer !== null) {
      clearTimeout(retryCooldownTimer);
      retryCooldownTimer = null;
    }
    retryCoolingDown = false;
  }

  function startRetryCooldown() {
    clearRetryCooldown();
    retryCoolingDown = true;
    retryCooldownTimer = setTimeout(() => {
      retryCooldownTimer = null;
      retryCoolingDown = false;
    }, RETRY_COOLDOWN_MS);
  }

  $effect(() => attachSelfLayoutReporter(panelEl, client, 'ink-update'));

  onMount(() => {
    let alive = true;
    if (client) {
      // B-15 · P1 #12: 네이티브 listen('screen-ink://update') 등록 완료 뒤 getUpdateState()를 호출한다.
      const off = client.subscribe((e) => {
        if (!alive) return;
        if (e.type === 'state') {
          syncLang(e.state);
          if (!platformProp && (e.state.platform === 'windows' || e.state.platform === 'macos')) {
            platform = e.state.platform;
          }
        } else if (e.type === 'update') {
          applyIncomingUpdate(e.update);
        }
      });
      if (typeof client.getState === 'function') {
        void client.getState().then((s) => {
          if (!alive || !s) return;
          syncLang(s);
          if (!platformProp && (s.platform === 'windows' || s.platform === 'macos')) {
            platform = s.platform;
          }
        });
      }
      if (typeof client.getUpdateState === 'function') {
        void Promise.resolve(client.whenUpdateReady?.()).then(() => {
          if (!alive) return null;
          return client.getUpdateState?.();
        }).then((u) => {
          if (!alive || u === undefined) return;
          applyIncomingUpdate(u);
        });
      }
      return () => {
        alive = false;
        clearRetryCooldown();
        off?.();
      };
    }
    return () => {
      alive = false;
      clearRetryCooldown();
    };
  });

  /**
   * @param {any} nextRaw
   */
  function applyIncomingUpdate(nextRaw) {
    const prevRevision = lastRevision;
    const decision = resolveIncomingUpdate(lastRevision, nextRaw);
    if (!decision.accept) {
      return;
    }
    lastRevision = decision.revision;
    const snap = decision.snapshot;
    if (!snap) {
      rawState = null;
      lastStatus = null;
      downloadFailTracker = { offerId: '', lastRevision: 0, count: 0 };
      clearRetryCooldown();
      return;
    }
    rawState = snap;
    const nextNorm = normalizeUpdateState(snap);
    downloadFailTracker = trackDownloadFailureCount(downloadFailTracker, nextNorm);
    if (nextNorm.status === 'error') {
      if (lastStatus !== 'error' || decision.revision > prevRevision) {
        startRetryCooldown();
      }
    } else {
      clearRetryCooldown();
    }
    if (shouldAutoSwitchToStatus(lastStatus, nextNorm.status)) {
      activeTab = 'status';
    } else if (lastStatus && lastStatus !== 'available' && nextNorm.status === 'available') {
      activeTab = 'notes';
    }
    lastStatus = nextNorm.status;
  }

  $effect(() => {
    if (platformProp) platform = platformProp;
  });

  $effect(() => {
    if (update) applyIncomingUpdate(update);
  });

  let ui = $derived.by(() => {
    void locale.lang;
    return normalizeUpdateState(update ?? rawState ?? {});
  });

  let profile = $derived(resolveChannelProfile(ui.channel));
  let sizeLabel = $derived(formatBytes(ui.sizeBytes));
  let downloadedLabel = $derived(formatBytes(ui.progress.downloadedBytes));
  let totalLabel = $derived(formatBytes(ui.progress.totalBytes || ui.sizeBytes));
  let speedLabel = $derived(formatSpeed(ui.progress.speedBytesPerSec));
  let etaLabel = $derived(formatEta(ui.progress.etaSeconds, t));

  let trustKind = $derived(
    ui.status === 'error' || ui.signatureState === 'failed'
      ? 'error'
      : ui.status === 'ready' || ui.status === 'applying' || ui.signatureState === 'verified'
        ? 'verified'
        : 'signed',
  );

  let trustText = $derived(
    trustKind === 'error'
      ? t('updateUi.popup.trustFailed')
      : trustKind === 'verified'
        ? t('updateUi.popup.trustVerified')
        : t('updateUi.popup.trustSigned'),
  );

  let statusDotKind = $derived(
    ui.status === 'downloading' || ui.status === 'verifying'
      ? 'active'
      : ui.status === 'ready' || ui.status === 'applying'
        ? 'ok'
        : ui.status === 'error'
          ? 'error'
          : '',
  );

  let isBusy = $derived(ui.status === 'downloading' || ui.status === 'verifying');
  let isIndeterminate = $derived(
    ui.status === 'verifying' ||
      ui.status === 'applying' ||
      (ui.status === 'downloading' && ui.progress.totalBytes === 0 && ui.progress.percent === 0),
  );

  let telemetry = $derived.by(() => {
    void locale.lang;
    const verifyStepLabel = t(profile.verifyKey);
    if (ui.status === 'downloading') {
      const pct = ui.progress.percent;
      const transfer = totalLabel
        ? `${downloadedLabel || '0 B'} / ${totalLabel}`
        : downloadedLabel || sizeLabel;
      const tailParts = [speedLabel, etaLabel].filter(Boolean);
      return {
        phase: t('updateUi.popup.phaseDownloading'),
        readout: ui.progress.totalBytes > 0 || pct > 0 ? `${pct}%` : t('updateUi.popup.badgeChecking'),
        tone: 'amber',
        percent: Math.max(4, pct),
        transfer,
        detail: tailParts.join(' · '),
        errorText: '',
        neutralText: '',
      };
    }
    if (ui.status === 'verifying') {
      return {
        phase: t('updateUi.popup.phaseVerifying'),
        readout: t('updateUi.popup.badgeChecking'),
        tone: 'amber',
        percent: 96,
        transfer: '',
        detail: '',
        errorText: '',
        neutralText: t('updateUi.popup.subVerifying'),
      };
    }
    if (ui.status === 'ready') {
      return {
        phase: t('updateUi.popup.phaseReady'),
        readout: '100%',
        tone: 'ok',
        percent: 100,
        transfer: sizeLabel,
        detail: t('updateUi.popup.subReady', { verify: verifyStepLabel }),
        errorText: '',
        neutralText: '',
      };
    }
    if (ui.status === 'applying') {
      return {
        phase: t('updateUi.popup.phaseApplying'),
        readout: '100%',
        tone: 'ok',
        percent: 100,
        transfer: '',
        detail: '',
        errorText: '',
        neutralText: t('updateUi.popup.subApplying'),
      };
    }
    if (ui.status === 'error') {
      return {
        phase: t('updateUi.popup.phaseError'),
        readout: t('updateUi.popup.badgeError'),
        tone: 'error',
        percent: ui.progress.percent,
        transfer: '',
        detail: '',
        errorText: resolveUpdateErrorText(ui.error, t),
        neutralText: '',
      };
    }
    return {
      phase: t('updateUi.popup.phaseAvailable'),
      readout: t('updateUi.popup.badgeWait'),
      tone: 'muted',
      percent: 0,
      transfer: '',
      detail: '',
      errorText: '',
      neutralText: sizeLabel
        ? t('updateUi.popup.subAvailable', { size: sizeLabel, verify: verifyStepLabel })
        : t('updateUi.popup.subAvailableNoSize', { verify: verifyStepLabel }),
    };
  });

  let pipelineSteps = $derived.by(() => {
    void locale.lang;
    const waitLabel = t('updateUi.popup.badgeWait');
    const st = ui.steps;
    return [
      {
        id: 'feed',
        label: t('updateUi.popup.stepFeed'),
        state: st.feed,
        value: st.feed === 'wait' ? waitLabel : `v${ui.nextVersion}`,
      },
      {
        id: 'download',
        label: t('updateUi.popup.stepDownload'),
        state: st.download,
        value:
          st.download === 'done'
            ? totalLabel || t('icon.checkCircle')
            : st.download === 'active'
              ? totalLabel
                ? `${downloadedLabel || '0 B'} / ${totalLabel}`
                : `${ui.progress.percent}%`
              : st.download === 'error'
                ? t('updateUi.popup.badgeStopped')
                : waitLabel,
      },
      {
        id: 'verify',
        label: t(profile.verifyKey),
        state: st.verify,
        value:
          st.verify === 'done'
            ? t(profile.verifyMetaKey)
            : st.verify === 'active'
              ? t('updateUi.popup.badgeChecking')
              : st.verify === 'error'
                ? t('updateUi.popup.badgeError')
                : waitLabel,
      },
      {
        id: 'apply',
        label: t(profile.applyStepKey),
        state: st.apply,
        value:
          st.apply === 'active'
            ? t('updateUi.popup.badgeApplying')
            : ui.status === 'ready'
              ? t('updateUi.popup.badgeReady')
              : waitLabel,
      },
    ];
  });

  let hasLiveOffer = $derived(Boolean(update ?? rawState));
  let isStoreChannel = $derived((update ?? rawState)?.channel === 'win-store');
  let emphasizeManualDownload = $derived(shouldEmphasizeManualDownload(ui, downloadFailTracker.count));
  let showManualDownload = $derived(ui.status === 'error' && canOfferManualDownload(ui, hasLiveOffer));
  let retryDisabled = $derived(!hasLiveOffer || retryCoolingDown);

  /**
   * @param {import('@screen-ink/client').InkAction} action
   * @param {{ offerId?: string, requestId?: string }} [opts]
   */
  function dispatch(action, opts = undefined) {
    if (!client) return;
    void client.run(action, undefined, opts);
  }

  function handleClose() {
    if (onClose) {
      onClose();
    } else {
      dispatch('update.hide');
    }
  }

  function handleInstall() {
    if (!hasLiveOffer) return;
    if (ui.actionKind === 'openRelease') {
      dispatch('update.openReleaseNotes');
      return;
    }
    activeTab = 'status';
    dispatch('update.install', ui.offerId ? { offerId: ui.offerId } : undefined);
  }

  function handleRetry() {
    if (retryDisabled) return;
    startRetryCooldown();
    activeTab = 'status';
    dispatch('update.retry', ui.offerId ? { offerId: ui.offerId } : undefined);
  }

  function handleCancel() {
    if (!hasLiveOffer) return;
    dispatch('update.cancel', ui.offerId ? { offerId: ui.offerId } : undefined);
  }

  function handleSnooze() {
    dispatch('update.snooze');
  }

  function handleRelaunch() {
    if (!hasLiveOffer) return;
    dispatch('update.relaunch', ui.offerId ? { offerId: ui.offerId } : undefined);
  }

  function handleOpenReleaseNotes() {
    dispatch('update.openReleaseNotes');
  }

  /** @param {KeyboardEvent} e */
  function handleKeydown(e) {
    if (e.key === 'Escape') {
      e.preventDefault();
      handleClose();
    }
  }

  /** @param {KeyboardEvent} e */
  function handleTabKeydown(e) {
    if (e.key === 'ArrowLeft' || e.key === 'Home') {
      e.preventDefault();
      activeTab = 'notes';
    } else if (e.key === 'ArrowRight' || e.key === 'End') {
      e.preventDefault();
      activeTab = 'status';
    }
  }
</script>

<svelte:window onkeydown={handleKeydown} />

<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
<article
  bind:this={panelEl}
  class="ink-update-panel"
  data-platform={platform}
  data-status={ui.status}
  aria-label={t('plugin.window.update')}
>
  <!-- 상단 드래그 크롬(그립 막대 없음) -->
  <header class="ink-upd-chrome" data-tauri-drag-region>
    <span class="ink-upd-kicker ink-mono" data-tauri-drag-region>{t('updateUi.popup.kicker')}</span>
    <button
      type="button"
      class="ink-upd-close ink-focus"
      aria-label={t('updateUi.popup.closeAria')}
      onclick={handleClose}
    >
      <Icon name="close" size={13} accent={false} />
    </button>
  </header>

  <!-- 히어로 + 알약 없는 순수 컬러 타이포그래피 메타 라인 -->
  <section class="ink-upd-hero" data-tauri-drag-region>
    <div class="ink-upd-icon-wrap" data-tauri-drag-region="deep">
      <AppIcon size={44} label={t('updateUi.popup.brandAria')} />
    </div>
    <div class="ink-upd-hero-copy" data-tauri-drag-region="deep">
      <h1 class="ink-upd-title" data-tauri-drag-region="deep">
        <span>{t('updateUi.popup.title')}</span>
        <span class="ink-upd-ver-hero">{ui.nextVersion}</span>
      </h1>
      <div class="ink-upd-meta ink-mono" data-tauri-drag-region="deep">
        <span class="ink-upd-ver-cur">{ui.currentVersion}</span>
        <span class="ink-upd-arrow" aria-hidden="true">
          <Icon name="arrow-right" size={11} accent={false} />
        </span>
        <span class="ink-upd-ver-next">{ui.nextVersion}</span>
        {#if sizeLabel}
          <span class="ink-upd-dot" aria-hidden="true">·</span>
          <span class="ink-upd-size">{sizeLabel}</span>
        {/if}
        <span class="ink-upd-dot" aria-hidden="true">·</span>
        <span
          class="ink-upd-trust"
          class:is-ok={trustKind !== 'error'}
          class:is-error={trustKind === 'error'}
        >
          <Icon name={trustKind === 'error' ? 'warning-triangle' : 'shield-check'} size={12} accent={false} />
          <span>{trustText}</span>
        </span>
      </div>
    </div>
  </section>

  {#if isStoreChannel}
    <UpdateStoreActions {client} update={update ?? rawState} />
  {:else}
  <!-- 미니멀 언더라인 탭 바 + 릴리스 날짜 -->
  <div class="ink-upd-tabbar">
    <div
      class="ink-upd-tabs"
      role="tablist"
      aria-label={t('updateUi.popup.tabsAria')}
      tabindex="-1"
      onkeydown={handleTabKeydown}
    >
      <button
        type="button"
        role="tab"
        id="ink-upd-tab-notes"
        aria-selected={activeTab === 'notes'}
        aria-controls="ink-upd-panel-notes"
        class="ink-upd-tab ink-focus"
        class:is-active={activeTab === 'notes'}
        onclick={() => (activeTab = 'notes')}
      >
        <span>{t('updateUi.popup.tabNotes')}</span>
        {#if activeTab === 'notes'}
          <span class="ink-upd-tab-line" aria-hidden="true"></span>
        {/if}
      </button>

      <button
        type="button"
        role="tab"
        id="ink-upd-tab-status"
        aria-selected={activeTab === 'status'}
        aria-controls="ink-upd-panel-status"
        class="ink-upd-tab ink-focus"
        class:is-active={activeTab === 'status'}
        onclick={() => (activeTab = 'status')}
      >
        <span>{t('updateUi.popup.tabStatus')}</span>
        {#if statusDotKind}
          <span
            class="ink-upd-status-dot"
            class:is-active={statusDotKind === 'active'}
            class:is-ok={statusDotKind === 'ok'}
            class:is-error={statusDotKind === 'error'}
            aria-hidden="true"
          ></span>
        {/if}
        {#if activeTab === 'status'}
          <span class="ink-upd-tab-line" aria-hidden="true"></span>
        {/if}
      </button>
    </div>

    {#if ui.releaseDate}
      <span class="ink-upd-date ink-mono">{ui.releaseDate}</span>
    {/if}
  </div>

  <!-- 본문 영역 -->
  <div class="ink-upd-body ink-scroll">
    {#if activeTab === 'notes'}
      <div
        id="ink-upd-panel-notes"
        role="tabpanel"
        aria-labelledby="ink-upd-tab-notes"
        class="ink-upd-notes"
      >
        {#if ui.notes.total === 0}
          <p class="ink-upd-empty">{t('updateUi.popup.emptyNotes')}</p>
        {:else}
          {#if ui.notes.highlights.length > 0}
            <section class="ink-upd-note-group is-highlight">
              <div class="ink-upd-group-head">
                <span class="ink-upd-amber-dot" aria-hidden="true"></span>
                <span class="ink-upd-group-label is-highlight">{t('updateUi.popup.groupHighlights')}</span>
              </div>
              <div class="ink-upd-note-list">
                {#each ui.notes.highlights as item, idx (item.num)}
                  <div class="ink-upd-note-row" class:has-border={idx > 0}>
                    <span class="ink-upd-note-num ink-mono is-highlight">{item.num}</span>
                    <p class="ink-upd-note-text">{item.text}</p>
                  </div>
                {/each}
              </div>
            </section>
          {/if}

          {#if ui.notes.changes.length > 0}
            <section class="ink-upd-note-group" class:is-second={ui.notes.highlights.length > 0}>
              <div class="ink-upd-group-head">
                <span class="ink-upd-group-label">{t('updateUi.popup.groupChanges')}</span>
              </div>
              <div class="ink-upd-note-list">
                {#each ui.notes.changes as item, idx (item.num)}
                  <div class="ink-upd-note-row" class:has-border={idx > 0}>
                    <span class="ink-upd-note-num ink-mono">{item.num}</span>
                    <p class="ink-upd-note-text">{item.text}</p>
                  </div>
                {/each}
              </div>
            </section>
          {/if}
        {/if}

        {#if ui.releaseUrl}
          <div class="ink-upd-history-wrap">
            <button
              type="button"
              class="ink-upd-history-link ink-focus"
              onclick={handleOpenReleaseNotes}
            >
              <span>{t('updateUi.popup.openHistory')}</span>
              <Icon name="arrow" size={12} accent={false} />
            </button>
          </div>
        {/if}
      </div>
    {:else}
      <div
        id="ink-upd-panel-status"
        role="tabpanel"
        aria-labelledby="ink-upd-tab-status"
        class="ink-upd-telemetry"
      >
        <div class="ink-upd-meter">
          <div class="ink-upd-meter-head">
            <span class="ink-upd-phase">{telemetry.phase}</span>
            <span
              class="ink-upd-readout ink-mono"
              class:is-amber={telemetry.tone === 'amber'}
              class:is-ok={telemetry.tone === 'ok'}
              class:is-error={telemetry.tone === 'error'}
              class:is-muted={telemetry.tone === 'muted'}
            >
              {telemetry.readout}
            </span>
          </div>

          <div
            class="ink-upd-track"
            role="progressbar"
            aria-valuemin={0}
            aria-valuemax={100}
            aria-valuenow={isIndeterminate ? undefined : ui.progress.percent}
            aria-label={telemetry.phase}
          >
            <div
              class="ink-upd-track-fill"
              class:is-amber={telemetry.tone === 'amber' || telemetry.tone === 'muted'}
              class:is-ok={telemetry.tone === 'ok'}
              class:is-error={telemetry.tone === 'error'}
              class:is-indeterminate={isIndeterminate}
              style:width={isIndeterminate ? '38%' : `${telemetry.percent}%`}
            ></div>
          </div>

          <div class="ink-upd-subline ink-mono">
            {#if telemetry.errorText}
              <span class="is-error">{telemetry.errorText}</span>
            {:else if telemetry.transfer}
              <span class="is-blue">{telemetry.transfer}</span>
              {#if telemetry.detail}
                <span class:is-ok={telemetry.tone === 'ok'} class:is-muted={telemetry.tone !== 'ok'}>
                  {' '}· {telemetry.detail}
                </span>
              {/if}
            {:else}
              <span class="is-muted">{telemetry.neutralText}</span>
            {/if}
          </div>
          {#if emphasizeManualDownload}
            <p class="ink-upd-download-hint">{t('updateUi.popup.downloadBlockedHint')}</p>
          {/if}
        </div>

        <div class="ink-upd-pipeline" role="list">
          {#each pipelineSteps as step, idx (step.id)}
            <div class="ink-upd-step" role="listitem">
              {#if idx < pipelineSteps.length - 1}
                <span class="ink-upd-step-rail" aria-hidden="true"></span>
              {/if}
              <span class="ink-upd-step-glyph" aria-hidden="true">
                {#if step.state === 'done'}
                  <span class="ink-upd-glyph-ok">
                    <Icon name="check" size={13} accent={false} />
                  </span>
                {:else if step.state === 'active'}
                  <span class="ink-upd-glyph-active"></span>
                {:else if step.state === 'error'}
                  <span class="ink-upd-glyph-err">
                    <Icon name="warning-triangle" size={13} accent={false} />
                  </span>
                {:else}
                  <span class="ink-upd-glyph-wait"></span>
                {/if}
              </span>
              <span
                class="ink-upd-step-label"
                class:is-bright={step.state === 'done' || step.state === 'active'}
                class:is-error={step.state === 'error'}
              >
                {step.label}
              </span>
              <span
                class="ink-upd-step-val ink-mono"
                class:is-ok={step.state === 'done'}
                class:is-amber={step.state === 'active'}
                class:is-error={step.state === 'error'}
              >
                {step.value}
              </span>
            </div>
          {/each}
        </div>
      </div>
    {/if}
  </div>

  <!-- 하단 액션 영역 (단일 연속 유리 표면 위 · 토글 없음) -->
  <footer class="ink-upd-footer">
    {#if ui.status === 'available'}
      <div class="ink-upd-action-row">
        <button type="button" class="ink-upd-btn-ghost ink-focus" disabled={!hasLiveOffer} onclick={handleSnooze}>
          {t('updateUi.popup.snooze')}
        </button>
        <button type="button" class="ink-upd-btn-primary ink-focus" disabled={!hasLiveOffer} onclick={handleInstall}>
          {ui.actionKind === 'openRelease' ? t('updateUi.popup.openReleaseBtn') : t('updateUi.popup.install')}
        </button>
      </div>
    {:else if isBusy}
      <div class="ink-upd-busy-row">
        <span class="ink-upd-bg-note">{t('updateUi.popup.bgRunning')}</span>
        <div class="ink-upd-busy-actions">
          <button type="button" class="ink-upd-btn-ghost-sm ink-focus" disabled={!hasLiveOffer} onclick={handleCancel}>
            {t('updateUi.popup.cancel')}
          </button>
          <button type="button" class="ink-upd-btn-soft ink-focus" onclick={handleClose}>
            {t('updateUi.popup.hide')}
          </button>
        </div>
      </div>
    {:else if ui.status === 'ready'}
      <div class="ink-upd-ready-stack">
        <button type="button" class="ink-upd-btn-ok ink-focus" disabled={!hasLiveOffer} onclick={handleRelaunch}>
          {t(profile.relaunchKey)}
        </button>
        <button type="button" class="ink-upd-btn-quiet ink-focus" disabled={!hasLiveOffer} onclick={handleSnooze}>
          {t('updateUi.popup.laterRelaunch')}
        </button>
      </div>
    {:else if ui.status === 'applying'}
      <div class="ink-upd-ready-stack">
        <button type="button" class="ink-upd-btn-ok ink-focus" disabled aria-busy="true">
          {t('updateUi.popup.applyingBtn')}
        </button>
      </div>
    {:else}
      <div class="ink-upd-ready-stack">
        {#if emphasizeManualDownload}
          <div class="ink-upd-action-row ink-upd-action-row-full">
            <button type="button" class="ink-upd-btn-ghost ink-focus" disabled={retryDisabled} onclick={handleRetry}>
              {t('updateUi.popup.retry')}
            </button>
            <button type="button" class="ink-upd-btn-primary ink-focus" disabled={!hasLiveOffer} onclick={handleOpenReleaseNotes}>
              {t('updateUi.popup.manualDownloadBtn')}
            </button>
          </div>
          <button type="button" class="ink-upd-btn-quiet ink-focus" onclick={handleClose}>
            {t('updateUi.popup.close')}
          </button>
        {:else}
          <div class="ink-upd-action-row ink-upd-action-row-full">
            <button type="button" class="ink-upd-btn-ghost ink-focus" onclick={handleClose}>
              {t('updateUi.popup.close')}
            </button>
            <button type="button" class="ink-upd-btn-err ink-focus" disabled={retryDisabled} onclick={handleRetry}>
              {t('updateUi.popup.retry')}
            </button>
          </div>
          {#if showManualDownload}
            <button type="button" class="ink-upd-btn-quiet ink-focus" onclick={handleOpenReleaseNotes}>
              {t('updateUi.popup.manualDownloadBtn')}
            </button>
          {/if}
        {/if}
      </div>
    {/if}
  </footer>
  {/if}
</article>

<style>
  .ink-update-panel {
    width: min(344px, 100vw);
    height: min(516px, 100vh);
    max-height: 100vh;
    display: flex;
    flex-direction: column;
    overflow: hidden;
    border-radius: 20px;
    background: var(--ink-upd-bg);
    backdrop-filter: blur(48px) saturate(190%);
    -webkit-backdrop-filter: blur(48px) saturate(190%);
    box-shadow: inset 0 1px 0 var(--ink-upd-specular), var(--ink-upd-shadow);
    color: var(--ink-upd-text);
    font-family: var(--ink-font-body);
    word-break: keep-all;
    user-select: none;
    -webkit-font-smoothing: antialiased;
  }

  /* ── 상단 드래그 크롬 ── */
  .ink-upd-chrome {
    height: 32px;
    padding: 4px 22px 0;
    display: flex;
    align-items: center;
    justify-content: space-between;
    flex: none;
    cursor: grab;
  }

  .ink-upd-chrome:active {
    cursor: grabbing;
  }

  .ink-upd-kicker {
    font-size: 10px;
    line-height: 1;
    letter-spacing: 0.14em;
    color: var(--ink-upd-muted);
    pointer-events: none;
  }

  .ink-upd-close {
    width: 24px;
    height: 24px;
    margin-right: -4px;
    border: 0;
    border-radius: 999px;
    background: transparent;
    color: var(--ink-upd-muted);
    display: inline-flex;
    align-items: center;
    justify-content: center;
    cursor: pointer;
    transition: background-color 120ms ease, color 120ms ease;
  }

  .ink-upd-close:hover {
    background: var(--ink-upd-hover);
    color: var(--ink-upd-text);
  }

  /* ── 히어로 & 순수 컬러 타이포그래피 메타 라인 ── */
  .ink-upd-hero {
    padding: 4px 22px 14px;
    display: flex;
    align-items: center;
    gap: 14px;
    flex: none;
    cursor: grab;
  }

  .ink-upd-hero:active {
    cursor: grabbing;
  }

  .ink-upd-icon-wrap {
    width: 44px;
    height: 44px;
    border-radius: 999px;
    box-shadow: var(--ink-upd-icon-shadow);
    flex: none;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    pointer-events: none;
  }

  .ink-upd-hero-copy {
    min-width: 0;
    flex: 1;
    pointer-events: none;
  }

  .ink-upd-title {
    margin: 0;
    font-family: var(--ink-font-display);
    font-size: 17.5px;
    font-weight: 600;
    line-height: 1.22;
    letter-spacing: -0.025em;
    color: var(--ink-upd-text);
  }

  .ink-upd-ver-hero {
    color: var(--ink-upd-amber-hero);
  }

  .ink-upd-meta {
    margin-top: 4px;
    display: flex;
    align-items: center;
    gap: 6px;
    font-size: 11.5px;
    line-height: 1.25;
    white-space: nowrap;
  }

  .ink-upd-ver-cur {
    color: var(--ink-upd-muted);
  }

  .ink-upd-arrow {
    display: inline-flex;
    align-items: center;
    color: var(--ink-upd-muted);
    opacity: 0.72;
  }

  .ink-upd-ver-next {
    font-weight: 500;
    color: var(--ink-upd-amber-text);
  }

  .ink-upd-dot {
    color: var(--ink-upd-muted);
    opacity: 0.55;
  }

  .ink-upd-size {
    font-weight: 500;
    color: var(--ink-upd-blue-text);
  }

  .ink-upd-trust {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    font-weight: 500;
  }

  .ink-upd-trust.is-ok {
    color: var(--ink-upd-ok-text);
  }

  .ink-upd-trust.is-error {
    color: var(--ink-upd-err-text);
  }

  /* ── 미니멀 언더라인 탭 바 ── */
  .ink-upd-tabbar {
    height: 34px;
    padding: 0 22px;
    display: flex;
    align-items: center;
    justify-content: space-between;
    border-bottom: 1px solid var(--ink-upd-hair);
    flex: none;
  }

  .ink-upd-tabs {
    height: 100%;
    display: flex;
    align-items: center;
    gap: 20px;
  }

  .ink-upd-tab {
    position: relative;
    height: 100%;
    padding: 0;
    border: 0;
    background: transparent;
    display: inline-flex;
    align-items: center;
    gap: 6px;
    font-size: 12.5px;
    font-weight: 500;
    color: var(--ink-upd-muted);
    cursor: pointer;
    transition: color 120ms ease;
  }

  .ink-upd-tab:hover {
    color: var(--ink-upd-text-2);
  }

  .ink-upd-tab.is-active {
    color: var(--ink-upd-text);
    font-weight: 600;
  }

  .ink-upd-tab-line {
    position: absolute;
    left: 0;
    right: 0;
    bottom: -1px;
    height: 1.5px;
    border-radius: 999px;
    background: var(--ink-upd-text);
  }

  .ink-upd-status-dot {
    width: 5px;
    height: 5px;
    border-radius: 999px;
  }

  .ink-upd-status-dot.is-active {
    background: var(--ink-upd-amber-dot);
    animation: ink-breathe 1.6s ease-in-out infinite;
  }

  .ink-upd-status-dot.is-ok {
    background: var(--ink-upd-ok-text);
  }

  .ink-upd-status-dot.is-error {
    background: var(--ink-upd-err-text);
  }

  .ink-upd-date {
    font-size: 11px;
    color: var(--ink-upd-muted);
  }

  /* ── 본문 영역 ── */
  .ink-upd-body {
    flex: 1 1 auto;
    min-height: 0;
    padding: 0 22px;
    overflow-y: auto;
  }

  .ink-upd-notes {
    padding-bottom: 6px;
  }

  .ink-upd-empty {
    margin: 24px 0 12px;
    font-size: 12.5px;
    line-height: 1.5;
    color: var(--ink-upd-sub);
  }

  .ink-upd-note-group.is-highlight {
    padding-top: 14px;
  }

  .ink-upd-note-group.is-second {
    padding-top: 14px;
  }

  .ink-upd-note-group:not(.is-highlight):not(.is-second) {
    padding-top: 14px;
  }

  .ink-upd-group-head {
    display: flex;
    align-items: center;
    gap: 6px;
    padding-bottom: 4px;
  }

  .ink-upd-amber-dot {
    width: 6px;
    height: 6px;
    border-radius: 999px;
    background: var(--ink-upd-amber-dot);
  }

  .ink-upd-group-label {
    font-family: var(--ink-font-display);
    font-size: 10.5px;
    font-weight: 500;
    letter-spacing: 0.04em;
    color: var(--ink-upd-muted);
  }

  .ink-upd-group-label.is-highlight {
    color: var(--ink-upd-text-2);
  }

  .ink-upd-note-row {
    display: grid;
    grid-template-columns: 20px 1fr;
    gap: 10px;
    padding: 8px 0;
  }

  .ink-upd-note-row.has-border {
    border-top: 1px solid var(--ink-upd-hair-soft);
  }

  .ink-upd-note-num {
    font-size: 11px;
    line-height: 1.45;
    color: var(--ink-upd-muted);
  }

  .ink-upd-note-num.is-highlight {
    color: var(--ink-upd-amber-text);
  }

  .ink-upd-note-text {
    margin: 0;
    font-size: 12.5px;
    font-weight: 500;
    line-height: 1.42;
    letter-spacing: -0.008em;
    color: var(--ink-upd-text);
  }

  .ink-upd-history-wrap {
    padding-top: 8px;
  }

  .ink-upd-history-link {
    border: 0;
    padding: 2px 0;
    background: transparent;
    display: inline-flex;
    align-items: center;
    gap: 4px;
    font-size: 11.5px;
    color: var(--ink-upd-muted);
    cursor: pointer;
    transition: color 120ms ease;
  }

  .ink-upd-history-link:hover {
    color: var(--ink-upd-text-2);
  }

  /* ── 탭 2: 개방형 텔레메트리 + 4단계 파이프라인 ── */
  .ink-upd-telemetry {
    padding-top: 16px;
    display: flex;
    flex-direction: column;
    gap: 16px;
  }

  .ink-upd-meter {
    display: flex;
    flex-direction: column;
    gap: 10px;
  }

  .ink-upd-meter-head {
    display: flex;
    align-items: baseline;
    justify-content: space-between;
    gap: 8px;
  }

  .ink-upd-phase {
    font-family: var(--ink-font-display);
    font-size: 14px;
    font-weight: 600;
    line-height: 1.3;
    letter-spacing: -0.015em;
    color: var(--ink-upd-text);
  }

  .ink-upd-readout {
    font-size: 17px;
    font-weight: 500;
    line-height: 1;
    flex: none;
  }

  .ink-upd-readout.is-amber {
    color: var(--ink-upd-amber-text);
  }

  .ink-upd-readout.is-ok {
    color: var(--ink-upd-ok-text);
  }

  .ink-upd-readout.is-error {
    color: var(--ink-upd-err-text);
  }

  .ink-upd-readout.is-muted {
    color: var(--ink-upd-sub);
  }

  .ink-upd-track {
    position: relative;
    height: 3px;
    width: 100%;
    border-radius: 999px;
    background: var(--ink-upd-track);
    overflow: hidden;
  }

  .ink-upd-track-fill {
    height: 100%;
    border-radius: 999px;
    transition: width 200ms cubic-bezier(0.2, 0, 0, 1);
  }

  .ink-upd-track-fill.is-amber {
    background: var(--ink-upd-amber-dot);
  }

  .ink-upd-track-fill.is-ok {
    background: var(--ink-upd-ok-btn);
  }

  .ink-upd-track-fill.is-error {
    background: var(--ink-upd-err-btn);
  }

  .ink-upd-track-fill.is-indeterminate {
    position: absolute;
    top: 0;
    left: 0;
    animation: ink-upd-sweep 1.25s ease-in-out infinite;
  }

  @keyframes ink-upd-sweep {
    0% {
      transform: translateX(-100%);
    }
    100% {
      transform: translateX(300%);
    }
  }

  .ink-upd-subline {
    font-size: 11px;
    line-height: 1.35;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .ink-upd-subline .is-blue {
    color: var(--ink-upd-blue-text);
  }

  .ink-upd-subline .is-ok {
    color: var(--ink-upd-ok-text);
  }

  .ink-upd-subline .is-error {
    color: var(--ink-upd-err-text);
  }

  .ink-upd-subline .is-muted {
    color: var(--ink-upd-muted);
  }

  .ink-upd-pipeline {
    border-top: 1px solid var(--ink-upd-hair-soft);
    padding-top: 10px;
  }

  .ink-upd-step {
    position: relative;
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 10px 0 10px 24px;
  }

  .ink-upd-step-rail {
    position: absolute;
    left: 7px;
    top: 24px;
    bottom: -6px;
    width: 1px;
    background: var(--ink-upd-hair);
  }

  .ink-upd-step-glyph {
    position: absolute;
    left: 0;
    top: 50%;
    transform: translateY(-50%);
    width: 16px;
    height: 16px;
    display: inline-flex;
    align-items: center;
    justify-content: center;
  }

  .ink-upd-glyph-ok {
    color: var(--ink-upd-ok-text);
    display: inline-flex;
  }

  .ink-upd-glyph-err {
    color: var(--ink-upd-err-text);
    display: inline-flex;
  }

  .ink-upd-glyph-active {
    width: 8px;
    height: 8px;
    border-radius: 999px;
    background: var(--ink-upd-amber-dot);
    box-shadow: 0 0 0 3px var(--ink-upd-amber-ring);
  }

  .ink-upd-glyph-wait {
    width: 6px;
    height: 6px;
    border-radius: 999px;
    background: var(--ink-upd-muted);
    opacity: 0.45;
  }

  .ink-upd-step-label {
    font-size: 12.5px;
    font-weight: 500;
    padding-right: 8px;
    color: var(--ink-upd-muted);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .ink-upd-step-label.is-bright {
    color: var(--ink-upd-text);
  }

  .ink-upd-step-label.is-error {
    color: var(--ink-upd-err-text);
  }

  .ink-upd-step-val {
    font-size: 11px;
    flex: none;
    color: var(--ink-upd-muted);
  }

  .ink-upd-step-val.is-ok {
    color: var(--ink-upd-ok-text);
  }

  .ink-upd-step-val.is-amber {
    color: var(--ink-upd-amber-text);
  }

  .ink-upd-step-val.is-error {
    color: var(--ink-upd-err-text);
  }

  /* ── 하단 액션 영역 ── */
  .ink-upd-footer {
    padding: 14px 22px 18px;
    border-top: 1px solid var(--ink-upd-hair-soft);
    flex: none;
  }

  .ink-upd-action-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
  }

  .ink-upd-action-row-full {
    width: 100%;
  }

  .ink-upd-download-hint {
    margin: 6px 0 0;
    font-size: 11.5px;
    line-height: 1.45;
    color: var(--ink-upd-sub);
  }

  .ink-upd-busy-row {
    height: 38px;
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
  }

  .ink-upd-busy-actions {
    display: flex;
    align-items: center;
    gap: 6px;
    flex: none;
  }

  .ink-upd-btn-ghost-sm {
    height: 32px;
    padding: 0 10px;
    border: 0;
    border-radius: 9px;
    background: transparent;
    font-family: inherit;
    font-size: 12px;
    font-weight: 500;
    color: var(--ink-upd-sub);
    cursor: pointer;
    transition: opacity 80ms ease, background-color 120ms ease, color 120ms ease;
  }

  .ink-upd-btn-ghost-sm:hover {
    background: var(--ink-upd-hover);
    color: var(--ink-upd-text);
  }

  .ink-upd-bg-note {
    font-size: 12px;
    color: var(--ink-upd-sub);
  }

  .ink-upd-ready-stack {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 6px;
  }

  .ink-upd-btn-ghost,
  .ink-upd-btn-soft,
  .ink-upd-btn-primary,
  .ink-upd-btn-ok,
  .ink-upd-btn-err,
  .ink-upd-btn-quiet {
    border: 0;
    font-family: inherit;
    cursor: pointer;
    transition: opacity 80ms ease, transform 120ms cubic-bezier(0.2, 0, 0, 1), background-color 120ms ease;
  }

  .ink-upd-btn-ghost:active,
  .ink-upd-btn-soft:active,
  .ink-upd-btn-primary:active,
  .ink-upd-btn-ok:active:not(:disabled),
  .ink-upd-btn-err:active {
    opacity: 0.84;
    transform: scale(0.985);
  }

  .ink-upd-btn-ghost {
    height: 38px;
    padding: 0 12px;
    border-radius: 10px;
    background: transparent;
    font-size: 12.5px;
    font-weight: 500;
    color: var(--ink-upd-sub);
    flex: none;
  }

  .ink-upd-btn-ghost:hover {
    background: var(--ink-upd-hover);
    color: var(--ink-upd-text);
  }

  .ink-upd-btn-soft {
    height: 32px;
    padding: 0 12px;
    border-radius: 9px;
    background: var(--ink-upd-hover);
    font-size: 12px;
    font-weight: 500;
    color: var(--ink-upd-text-2);
    flex: none;
  }

  .ink-upd-btn-soft:hover {
    opacity: 0.86;
  }

  .ink-upd-btn-primary {
    flex: 1;
    height: 38px;
    border-radius: 10px;
    background: var(--ink-upd-btn-primary-bg);
    color: var(--ink-upd-btn-primary-fg);
    box-shadow: var(--ink-upd-btn-primary-sheen);
    font-size: 13px;
    font-weight: 600;
  }

  .ink-upd-btn-primary:hover,
  .ink-upd-btn-ok:hover:not(:disabled),
  .ink-upd-btn-err:hover {
    opacity: 0.92;
  }

  .ink-upd-btn-ok {
    width: 100%;
    height: 38px;
    border-radius: 10px;
    background: var(--ink-upd-ok-btn);
    color: var(--ink-upd-btn-on-status);
    font-size: 13px;
    font-weight: 600;
  }

  .ink-upd-btn-ok:disabled {
    opacity: 0.72;
    cursor: default;
  }

  .ink-upd-btn-err {
    flex: 1;
    height: 38px;
    border-radius: 10px;
    background: var(--ink-upd-err-btn);
    color: var(--ink-upd-btn-on-status);
    font-size: 13px;
    font-weight: 600;
  }

  .ink-upd-btn-err:disabled,
  .ink-upd-btn-ghost:disabled {
    opacity: 0.56;
    cursor: default;
  }

  .ink-upd-btn-quiet {
    padding: 2px 6px;
    border-radius: 6px;
    background: transparent;
    font-size: 11px;
    color: var(--ink-upd-muted);
  }

  .ink-upd-btn-quiet:hover {
    color: var(--ink-upd-text-2);
  }

  @media (prefers-reduced-motion: reduce) {
    .ink-upd-status-dot.is-active,
    .ink-upd-track-fill.is-indeterminate {
      animation: none;
    }
    .ink-upd-track-fill.is-indeterminate {
      width: 100%;
    }
  }

  /* 작은 화면(1280×720@150% · 1280×800@200%)에서 본문을 스크롤하고 하단 액션 버튼을 항상 표시한다. */
  @media (max-height: 440px) {
    .ink-upd-chrome {
      height: 28px;
      padding: 2px 18px 0;
    }

    .ink-upd-hero {
      padding: 2px 18px 8px;
      gap: 10px;
    }

    .ink-upd-tabbar {
      height: 30px;
      padding: 0 18px;
    }

    .ink-upd-body {
      padding: 0 18px;
    }

    .ink-upd-footer {
      padding: 10px 18px 12px;
    }
  }
</style>
