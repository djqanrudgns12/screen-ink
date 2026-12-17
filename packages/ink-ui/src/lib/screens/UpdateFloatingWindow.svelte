<script>
  import { onMount, untrack } from 'svelte';
  import studioDarkUrl from '../assets/update-studio-dark.webp';
  import studioLightUrl from '../assets/update-studio-light.webp';
  import UpdateCategoryIcon from '../icons/UpdateCategoryIcon.svelte';
  import { locale, setOs, syncLang, t } from '../i18n/index.svelte.js';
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
    shouldEmphasizeManualDownload,
    trackDownloadFailureCount,
    updatePanelFitScale,
  } from '../models/updatePopup.js';
  import { runAction } from '../models/command.js';
  import { attachSelfLayoutReporter } from '../models/selfLayoutReporter.js';
  import { knownVersion, storeDockView } from '../models/updateStore.js';

  /**
   * 이동형 업데이트 플로팅 도크 (Tahoe Floating Studio Dock · 548×304 가로 2단).
   * - 좌측 스튜디오 스테이지(194px): 공식 아이콘 3D 스튜디오 WebP + 버전·검증 메타.
   * - 우측 에디토리얼 페인(354px): 핵심 3건(1줄 요약) 또는 4분절 진행·검증·완료·오류 뷰.
   * - Microsoft Store 판(`win-store`)은 같은 칸을 Store 안내·설치 진행·두 단추([지금 업데이트]·[Store 열기])로 채운다.
   * - OS 네이티브 단일 클리핑(macOS continuous 20pt + 1px 림 / Windows DWM 세라믹 림)과
   *   블러 0% 불투명 표면으로 테두리 잔상·셰이더 할로를 원천 차단한다.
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
  /** 앱 상태(Store 판 설치 전에 핀·녹화·판서가 열려 있는지 본다). 읽기 전에는 null. @type {any} */
  let appState = $state.raw(null);
  /** Store 판: 설치 요청이 거절된 제안 ID(이 제안은 Store 열기로 안내한다). */
  let storeRejectedOffer = $state('');
  let storeOpenFailed = $state(false);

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

  // 창이 설계 크기(548×304)보다 작게 보이면 패널 전체를 같은 비율로 줄여 잘리는 곳이 없게 한다.
  let fitScale = $state(1);
  function refit() {
    if (typeof window === 'undefined') return;
    fitScale = updatePanelFitScale(window.innerWidth, window.innerHeight);
  }
  onMount(refit);

  onMount(() => {
    let alive = true;
    if (client) {
      // B-15 · P1 #12: 네이티브 listen('screen-ink://update') 등록 완료 뒤 getUpdateState()를 호출한다.
      const off = client.subscribe((e) => {
        if (!alive) return;
        if (e.type === 'state') {
          appState = e.state;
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
          if (!appState) appState = s;
          syncLang(s);
          if (!platformProp && (s.platform === 'windows' || s.platform === 'macos')) {
            platform = s.platform;
          }
        });
      }
      if (typeof client.getUpdateState === 'function') {
        void Promise.resolve(client.whenUpdateReady?.())
          .then(() => {
            if (!alive) return null;
            return client.getUpdateState?.();
          })
          .then((u) => {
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
    lastStatus = nextNorm.status;
  }

  $effect(() => {
    if (platformProp) {
      platform = platformProp;
      setOs(platformProp);
    }
  });

  // 속성으로 받은 스냅숏에만 반응한다. 적용 중에 읽고 쓰는 상태(실패 횟수 등)까지 의존하면
  // 같은 판 번호를 다시 받아들이는 규칙 때문에 효과가 끝없이 다시 돈다.
  $effect(() => {
    const incoming = update;
    if (incoming) untrack(() => applyIncomingUpdate(incoming));
  });

  let ui = $derived.by(() => {
    void locale.lang;
    void locale.os;
    return normalizeUpdateState(update ?? rawState ?? {});
  });

  let profile = $derived(resolveChannelProfile(ui.channel));
  let sizeLabel = $derived(formatBytes(ui.sizeBytes));
  let downloadedLabel = $derived(formatBytes(ui.progress.downloadedBytes));
  let totalLabel = $derived(formatBytes(ui.progress.totalBytes || ui.sizeBytes));
  let speedLabel = $derived(formatSpeed(ui.progress.speedBytesPerSec));
  let etaLabel = $derived(formatEta(ui.progress.etaSeconds, t));

  let trustKind = $derived(
    isStore
      ? 'signed'
      : ui.status === 'error' || ui.signatureState === 'failed'
      ? 'error'
      : ui.status === 'verifying'
        ? 'verifying'
        : ui.status === 'ready' || ui.status === 'applying' || ui.signatureState === 'verified'
          ? 'verified'
          : 'signed',
  );

  let trustText = $derived.by(() => {
    void locale.lang;
    if (isStore) return t('updateUi.store.trust');
    if (trustKind === 'error') return t('updateUi.popup.trustFailed');
    if (trustKind === 'verifying') return t('updateUi.popup.trustVerifying');
    if (trustKind === 'verified') return t('updateUi.popup.trustVerified');
    return t('updateUi.popup.trustSigned');
  });

  let headTitle = $derived.by(() => {
    void locale.lang;
    if (isStore) {
      if (store.phase === 'installing') return t('updateUi.store.installingTitle');
      if (store.phase === 'done') return t('updateUi.store.doneTitle');
      if (store.phase === 'failed') return t('updateUi.store.failedTitle');
      return t('updateUi.popup.headlineAvailable');
    }
    switch (ui.status) {
      case 'downloading':
        return t('updateUi.popup.phaseDownloading');
      case 'verifying':
        return t('updateUi.popup.phaseVerifying');
      case 'ready':
        return t('updateUi.popup.phaseReady');
      case 'applying':
        return t('updateUi.popup.phaseApplying');
      case 'error':
        return t('updateUi.popup.phaseError');
      case 'available':
      default:
        return t('updateUi.popup.headlineAvailable');
    }
  });

  let isBusy = $derived(ui.status === 'downloading' || ui.status === 'verifying');
  let isIndeterminate = $derived(
    ui.status === 'verifying' ||
      ui.status === 'applying' ||
      (ui.status === 'downloading' && ui.progress.totalBytes === 0 && ui.progress.percent === 0),
  );

  let telemetry = $derived.by(() => {
    void locale.lang;
    void locale.os;
    const verifyStepLabel = t(profile.verifyKey);
    if (ui.status === 'downloading') {
      const pct = ui.progress.percent;
      const transfer = totalLabel
        ? `${downloadedLabel || '0 B'} / ${totalLabel}`
        : downloadedLabel || sizeLabel;
      const metrics = [transfer, speedLabel].filter(Boolean).join(' · ') || verifyStepLabel;
      const footnote = [etaLabel, t('updateUi.popup.bgRunning')].filter(Boolean).join(' · ');
      return {
        metrics,
        readout: ui.progress.totalBytes > 0 || pct > 0 ? `${pct}%` : t('updateUi.popup.badgeChecking'),
        tone: 'active',
        percent: Math.max(6, pct),
        footnote,
        errorText: '',
      };
    }
    if (ui.status === 'verifying') {
      return {
        metrics: verifyStepLabel,
        readout: t('updateUi.popup.badgeChecking'),
        tone: 'verify',
        percent: 72,
        footnote: ui.channel === 'mac-app' ? t('updateUi.popup.subVerifying') : t('updateUi.popup.subVerifyingWin'),
        errorText: '',
      };
    }
    if (ui.status === 'ready') {
      return {
        metrics: t('updateUi.popup.subReady', { verify: verifyStepLabel }),
        readout: '100%',
        tone: 'ok',
        percent: 100,
        footnote: t('updateUi.popup.readyApplyHint', { v: ui.nextVersion }),
        errorText: '',
      };
    }
    if (ui.status === 'applying') {
      return {
        // 제목이 이미 '적용 중'이므로 윗줄은 통과한 검증을 적어 같은 말을 되풀이하지 않는다.
        metrics: t('updateUi.popup.subReady', { verify: verifyStepLabel }),
        readout: '100%',
        tone: 'ok',
        percent: 100,
        footnote: t('updateUi.popup.subApplying'),
        errorText: '',
      };
    }
    // 오류: 맨 위 줄은 받은 양(없으면 검증 방식)만 적고, 무엇이 잘못됐는지는 아래 안내 카드가 맡는다.
    // 긴 안내문을 고정폭 글꼴 한 줄에 넣으면 영어에서 잘려 뜻이 사라진다.
    const errTransfer = ui.progress.downloadedBytes > 0 && totalLabel ? `${downloadedLabel} / ${totalLabel}` : '';
    return {
      metrics: errTransfer || verifyStepLabel,
      readout: t('updateUi.popup.badgeError'),
      tone: 'error',
      percent: ui.progress.percent > 0 ? ui.progress.percent : 38,
      footnote: '',
      errorText: resolveUpdateErrorText(ui.error, t),
    };
  });

  let segmentBars = $derived.by(() => {
    void locale.lang;
    const st = ui.steps;
    const labels = [
      { id: 'feed', label: t('updateUi.popup.stepFeedShort'), state: st.feed },
      { id: 'download', label: t('updateUi.popup.stepDownloadShort'), state: st.download },
      { id: 'verify', label: t('updateUi.popup.stepVerifyShort'), state: st.verify },
      { id: 'apply', label: t('updateUi.popup.stepApplyShort'), state: st.apply },
    ];
    return labels.map((s) => {
      let width = 0;
      let fillKind = 'wait';
      if (s.state === 'done') {
        width = 100;
        fillKind = 'ok';
      } else if (s.state === 'error') {
        width = s.id === 'download' ? Math.max(24, Math.min(90, ui.progress.percent || 38)) : 65;
        fillKind = 'error';
      } else if (s.state === 'active') {
        if (s.id === 'download') {
          width = Math.max(8, Math.min(100, ui.progress.percent || 12));
          fillKind = 'orange';
        } else if (s.id === 'verify') {
          width = 72;
          fillKind = 'verify';
        } else {
          width = 85;
          fillKind = 'ok';
        }
      }
      const isReadyApplyWait = ui.status === 'ready' && s.id === 'apply';
      return { ...s, width, fillKind, isReadyApplyWait };
    });
  });

  let hasLiveOffer = $derived(Boolean(update ?? rawState));
  // Store 채널은 화면 정규화에서 다른 채널로 바뀌므로 원본 스냅숏으로 판별한다.
  let isStore = $derived((update ?? rawState)?.channel === 'win-store');
  let store = $derived(
    storeDockView({
      status: ui.status,
      offerId: ui.offerId,
      percent: ui.progress.percent,
      appState,
      rejected: Boolean(ui.offerId) && storeRejectedOffer === ui.offerId,
    }),
  );
  /** 새 판 번호(Store가 모르면 빈 문자열). */
  let nextVersionLabel = $derived(knownVersion(ui.nextVersion));
  let emphasizeManualDownload = $derived(shouldEmphasizeManualDownload(ui, downloadFailTracker.count));
  let showManualDownload = $derived(ui.status === 'error' && canOfferManualDownload(ui, hasLiveOffer));
  let retryDisabled = $derived(!hasLiveOffer || retryCoolingDown);

  let historyButtonLabel = $derived.by(() => {
    void locale.lang;
    if (ui.notes.totalCount > 0) {
      return t('updateUi.popup.openHistoryCount', { n: ui.notes.totalCount });
    }
    return t('updateUi.popup.openHistory');
  });

  /**
   * @param {import('@screen-ink/client').InkAction} action
   * @param {{ offerId?: string, requestId?: string }} [opts]
   */
  function dispatch(action, opts = undefined) {
    if (!client) return;
    void runAction(
      client,
      `update.${action}`,
      () => {
        return client.run(action, undefined, opts);
      },
      {
        onResync: (s) => {
          appState = s;
        },
      },
    );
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
    dispatch('update.install', ui.offerId ? { offerId: ui.offerId } : undefined);
  }

  function handleRetry() {
    if (retryDisabled) return;
    startRetryCooldown();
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

  function storeInstall() {
    if (!client || !store.canInstall) return;
    const requested = ui.offerId;
    storeRejectedOffer = '';
    void Promise.resolve(client.run('update.install', undefined, requested ? { offerId: requested } : undefined)).catch(() => {
      storeRejectedOffer = requested;
    });
  }

  function storeOpen() {
    if (!client) return;
    storeOpenFailed = false;
    void Promise.resolve(client.run('update.openStore')).catch(() => {
      storeOpenFailed = true;
    });
  }

  /** @param {import('../models/updateStore.js').StoreActionId} id */
  function runStoreAction(id) {
    if (id === 'install' || id === 'retry') storeInstall();
    else if (id === 'openStore') storeOpen();
    else if (id === 'confirm' || id === 'close') handleClose();
  }

  /** @param {import('../models/updateStore.js').StoreActionId} id */
  function storeActionLabel(id) {
    switch (id) {
      case 'install':
        return t('updateUi.store.installNow');
      case 'retry':
        return t('updateUi.popup.retry');
      case 'openStore':
        return t('updateUi.store.openStore');
      case 'installing':
        return t('updateUi.store.installingBtn', { pct: store.percent });
      case 'confirm':
        return t('common.confirm');
      default:
        return t('updateUi.popup.close');
    }
  }

  /** @param {KeyboardEvent} e */
  function handleKeydown(e) {
    if (e.key === 'Escape') {
      e.preventDefault();
      handleClose();
      return;
    }
    if (e.key === 'Enter' && e.target instanceof HTMLElement && e.target.tagName !== 'BUTTON') {
      if (isStore) {
        const enter = store.actions.find((a) => a.enter && !a.disabled);
        if (enter) {
          e.preventDefault();
          runStoreAction(enter.id);
        }
        return;
      }
      if (ui.status === 'available' && hasLiveOffer) {
        e.preventDefault();
        handleInstall();
      } else if (ui.status === 'ready' && hasLiveOffer) {
        e.preventDefault();
        handleRelaunch();
      }
    }
  }
</script>

<svelte:window onkeydown={handleKeydown} onresize={refit} />

{#snippet noteRow(category, uid, title, desc)}
  <div class="ink-upd-note-row">
    <UpdateCategoryIcon {category} {uid} size={28} />
    <div class="ink-upd-note-copy">
      <div class="ink-upd-note-title">{title}</div>
      {#if desc}
        <div class="ink-upd-note-desc">{desc}</div>
      {/if}
    </div>
  </div>
{/snippet}

{#snippet notesList()}
  <div class="ink-upd-notes-list">
    {#each ui.notes.displayItems as item, idx (`${idx}-${item.title}`)}
      {#if idx > 0}
        <div class="ink-upd-note-divider" aria-hidden="true"></div>
      {/if}
      {@render noteRow(item.category, `row-${idx}`, item.title, item.summary)}
    {/each}
  </div>
{/snippet}

{#snippet notice(kind, text, live, sub = '')}
  <div class="ink-upd-notice-card is-{kind}" role={live}>
    <svg width="13" height="13" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
      {#if kind === 'ok'}
        <circle cx="8" cy="8" r="6.2" />
        <path d="M5.4 8.2l1.8 1.8 3.5-3.7" />
      {:else if kind === 'verify'}
        <path d="M8 1.8l5 2v4c0 3.2-2.1 5.6-5 6.5-2.9-.9-5-3.3-5-6.5v-4l5-2z" />
        <path d="M5.7 8.1l1.6 1.6 3.1-3.2" />
      {:else}
        <path d="M8 2.2L1.9 13.1h12.2L8 2.2z" />
        <path d="M8 6.3v3.2M8 11.3h.01" />
      {/if}
    </svg>
    <span class="ink-upd-notice-text">
      {#if sub}
        <b>{text}</b>
        <span>{sub}</span>
      {:else}
        {text}
      {/if}
    </span>
  </div>
{/snippet}

<!-- Microsoft Store 판 본문: 안내(대기) · 설치 진행 · 완료 · 실패 -->
{#snippet storeBody()}
  {#if store.phase === 'available'}
    {#if ui.notes.displayItems.length > 0}
      {@render notesList()}
    {:else}
      <div class="ink-upd-notes-list">
        {@render noteRow('fix', 'store-0', t('updateUi.store.rowStoreTitle'), t('updateUi.store.rowStoreDesc'))}
        {#if !store.busy}
          <div class="ink-upd-note-divider" aria-hidden="true"></div>
          {@render noteRow('speed', 'store-1', t('updateUi.store.rowRestartTitle'), t('updateUi.store.rowRestartDesc'))}
        {/if}
      </div>
    {/if}
    {#if store.busy || storeOpenFailed}
      <div class="ink-upd-store-notes">
        {#if store.busy}
          {@render notice('warn', t('updateUi.store.busyTitle'), 'status', t('updateUi.store.rowRestartTitle'))}
        {/if}
        {#if storeOpenFailed}
          {@render notice('error', t('updateUi.store.openFailed'), 'alert')}
        {/if}
      </div>
    {/if}
  {:else if store.phase === 'failed'}
    <div class="ink-upd-store-notes">
      {@render notice('error', t('updateUi.store.failedHint'), 'alert')}
      {#if store.busy}
        {@render notice('warn', t('updateUi.store.busyTitle'), 'status', t('updateUi.store.rowRestartTitle'))}
      {/if}
      {#if storeOpenFailed}
        {@render notice('error', t('updateUi.store.openFailed'), 'alert')}
      {/if}
    </div>
  {:else}
    <div class="ink-upd-progress-wrap">
      <div class="ink-upd-prog-top">
        <span class="ink-upd-prog-metrics">{t('updateUi.store.metric')}</span>
        <span
          class="ink-upd-prog-pct"
          class:is-ok={store.phase === 'done'}
          class:is-verify={store.indeterminate}
        >
          {store.indeterminate ? t('updateUi.popup.badgeChecking') : `${store.percent}%`}
        </span>
      </div>
      <div
        class="ink-upd-store-track"
        role="progressbar"
        aria-valuemin={0}
        aria-valuemax={100}
        aria-valuenow={store.indeterminate ? undefined : store.percent}
        aria-label={headTitle}
      >
        <div
          class="ink-upd-store-fill"
          class:is-ok={store.phase === 'done'}
          class:is-indeterminate={store.indeterminate}
          style:width="{store.indeterminate ? 34 : Math.max(4, store.percent)}%"
        ></div>
      </div>
      {#if store.phase === 'done'}
        {@render notice('ok', t('updateUi.store.doneHint'), 'status')}
      {:else}
        <div class="ink-upd-footnote">{t('updateUi.store.installingHint')}</div>
      {/if}
      {#if storeOpenFailed}
        {@render notice('error', t('updateUi.store.openFailed'), 'alert')}
      {/if}
    </div>
  {/if}
{/snippet}

{#snippet storeActions()}
  {#each store.actions as action (action.id)}
    <button
      type="button"
      class="ink-focus"
      class:ink-upd-btn-ghost={action.tone === 'ghost'}
      class:ink-upd-btn-primary={action.tone === 'primary'}
      class:ink-upd-btn-ok={action.tone === 'ok'}
      disabled={action.disabled}
      aria-busy={action.id === 'installing' ? 'true' : undefined}
      onclick={() => runStoreAction(action.id)}
    >
      <span>{storeActionLabel(action.id)}</span>
      {#if action.enter && !action.disabled && action.tone !== 'ghost'}
        <span class="ink-upd-kbd" class:is-ok={action.tone === 'ok'} aria-hidden="true">
          <svg width="10" height="10" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
                <path d="M12.5 3.8v4.6a2 2 0 0 1-2 2H4" />
                <path d="M6.5 7.9L3.9 10.4 6.5 12.9" />
              </svg>
        </span>
      {/if}
    </button>
  {/each}
{/snippet}

<article
  bind:this={panelEl}
  class="ink-update-panel"
  class:is-fit={fitScale < 1}
  style:--ink-upd-fit={fitScale < 1 ? String(fitScale) : null}
  data-platform={platform}
  data-status={ui.status}
  aria-label={t('plugin.window.update')}
>
  <!-- 좌측 스튜디오 스테이지 (194×304) -->
  <aside class="ink-upd-left" data-tauri-drag-region>
    <img class="ink-upd-stage-img is-light" src={studioLightUrl} alt="" draggable="false" />
    <img class="ink-upd-stage-img is-dark" src={studioDarkUrl} alt="" draggable="false" />
    <div class="ink-upd-stage-scrim" aria-hidden="true"></div>

    <div class="ink-upd-left-meta" data-tauri-drag-region="deep">
      <div class="ink-upd-brand-row" data-tauri-drag-region="deep">
        <span class="ink-upd-brand-name">{t('updateUi.popup.title')}</span>
        {#if nextVersionLabel}
          <span class="ink-upd-ver-tag ink-mono">v{nextVersionLabel}</span>
        {/if}
      </div>
      <div class="ink-upd-transit ink-mono" data-tauri-drag-region="deep">
        <span>{ui.currentVersion}</span>
        <svg width="9" height="9" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
          <path d="M2.8 8h9.8M8.9 4.3L12.8 8l-3.9 3.7" />
        </svg>
        {#if nextVersionLabel}
          <span>{nextVersionLabel}</span>
        {:else}
          <span class="ink-upd-transit-word">{t('updateUi.store.nextUnknown')}</span>
        {/if}
        {#if sizeLabel && !isStore}
          <span aria-hidden="true">·</span>
          <span>{sizeLabel}</span>
        {/if}
      </div>
      <div class="ink-upd-trust-row">
        <span
          class="ink-upd-trust-pill"
          class:is-verify={trustKind === 'verifying'}
          class:is-err={trustKind === 'error'}
        >
          {#if trustKind === 'error'}
            <svg width="11" height="11" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.55" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
              <path d="M8 2.2L1.9 13.1h12.2L8 2.2z" />
              <path d="M8 6.3v3.2M8 11.3h.01" />
            </svg>
          {:else}
            <svg width="11" height="11" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.55" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
              <path d="M8 1.8l5 2v4c0 3.2-2.1 5.6-5 6.5-2.9-.9-5-3.3-5-6.5v-4l5-2z" />
              <path d="M5.7 8.1l1.6 1.6 3.1-3.2" />
            </svg>
          {/if}
          <span>{trustText}</span>
        </span>
      </div>
    </div>
  </aside>

  <!-- 우측 에디토리얼 페인 (354×304) -->
  <section class="ink-upd-right">
    <header class="ink-upd-head" data-tauri-drag-region>
      <h1 class="ink-upd-head-title" data-tauri-drag-region="deep">{headTitle}</h1>
      <button
        type="button"
        class="ink-upd-close ink-focus"
        aria-label={t('updateUi.popup.closeAria')}
        onclick={handleClose}
      >
        <svg width="12" height="12" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" aria-hidden="true">
          <path d="M4.5 4.5l7 7M11.5 4.5l-7 7" />
        </svg>
      </button>
    </header>

    <div class="ink-upd-body">
      {#if isStore}
        {@render storeBody()}
      {:else if ui.status === 'available'}
        {#if ui.notes.displayItems.length === 0}
          <p class="ink-upd-empty">{t('updateUi.popup.emptyNotes')}</p>
        {:else}
          {@render notesList()}
        {/if}
      {:else}
        <div class="ink-upd-progress-wrap">
          <div class="ink-upd-prog-top">
            <span class="ink-upd-prog-metrics ink-mono">{telemetry.metrics}</span>
            <span
              class="ink-upd-prog-pct"
              class:is-ok={telemetry.tone === 'ok'}
              class:is-verify={telemetry.tone === 'verify'}
              class:is-err={telemetry.tone === 'error'}
            >
              {telemetry.readout}
            </span>
          </div>

          <div
            class="ink-upd-seg4-grid"
            role="progressbar"
            aria-valuemin={0}
            aria-valuemax={100}
            aria-valuenow={isIndeterminate ? undefined : ui.progress.percent}
            aria-label={headTitle}
          >
            {#each segmentBars as seg (seg.id)}
              <div class="ink-upd-seg4-col">
                <div class="ink-upd-seg4-track">
                  <div
                    class="ink-upd-seg4-fill"
                    class:is-orange={seg.fillKind === 'orange'}
                    class:is-ok={seg.fillKind === 'ok'}
                    class:is-verify={seg.fillKind === 'verify'}
                    class:is-err={seg.fillKind === 'error'}
                    class:is-indeterminate={isIndeterminate && seg.state === 'active'}
                    style:width="{seg.width}%"
                  ></div>
                </div>
                <span
                  class="ink-upd-seg4-label"
                  class:is-done={seg.state === 'done'}
                  class:is-active={seg.state === 'active' || seg.isReadyApplyWait}
                  class:is-verify-step={seg.state === 'active' && seg.id === 'verify'}
                  class:is-ok-step={seg.isReadyApplyWait || (seg.state === 'active' && seg.id === 'apply')}
                  class:is-err-step={seg.state === 'error'}
                >
                  {#if seg.state === 'done'}
                    <span class="ink-upd-step-check" aria-hidden="true">
                      <svg width="9" height="9" viewBox="0 0 10 10" fill="none" stroke="currentColor" stroke-width="1.65" stroke-linecap="round" stroke-linejoin="round">
                        <path d="M2 5.2L4.1 7.3L8.2 2.9" />
                      </svg>
                    </span>
                  {:else}
                    <span class="ink-upd-step-dot" aria-hidden="true"></span>
                  {/if}
                  <span>{seg.label}</span>
                </span>
              </div>
            {/each}
          </div>

          {#if ui.status === 'error'}
            {@render notice('error', emphasizeManualDownload ? t('updateUi.popup.downloadBlockedHint') : telemetry.errorText, 'alert')}
          {:else if ui.status === 'verifying'}
            {@render notice('verify', telemetry.footnote, undefined)}
          {:else if telemetry.footnote}
            <div class="ink-upd-footnote">{telemetry.footnote}</div>
          {/if}
        </div>
      {/if}
    </div>

    <footer class="ink-upd-footer">
      <div class="ink-upd-foot-left">
        {#if !isStore && ui.releaseUrl}
          <button type="button" class="ink-upd-link-quiet ink-focus" onclick={handleOpenReleaseNotes}>
            <span>{historyButtonLabel}</span>
            <svg width="10" height="10" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.55" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
              <path d="M4.8 11.2L11.2 4.8M6.2 4.8h5v5" />
            </svg>
          </button>
        {/if}
      </div>

      <div class="ink-upd-foot-actions">
        {#if isStore}
          {@render storeActions()}
        {:else if ui.status === 'available'}
          <button type="button" class="ink-upd-btn-ghost ink-focus" disabled={!hasLiveOffer} onclick={handleSnooze}>
            {t('updateUi.popup.snooze')}
          </button>
          <button type="button" class="ink-upd-btn-primary ink-focus" disabled={!hasLiveOffer} onclick={handleInstall}>
            <span>{ui.actionKind === 'openRelease' ? t('updateUi.popup.openReleaseBtn') : t('updateUi.popup.install')}</span>
            <span class="ink-upd-kbd" aria-hidden="true">
              <svg width="10" height="10" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
                <path d="M12.5 3.8v4.6a2 2 0 0 1-2 2H4" />
                <path d="M6.5 7.9L3.9 10.4 6.5 12.9" />
              </svg>
            </span>
          </button>
        {:else if isBusy}
          <button type="button" class="ink-upd-btn-ghost ink-focus" disabled={!hasLiveOffer} onclick={handleCancel}>
            {t('updateUi.popup.cancel')}
          </button>
          <button type="button" class="ink-upd-btn-soft ink-focus" onclick={handleClose}>
            {t('updateUi.popup.hide')}
          </button>
        {:else if ui.status === 'ready'}
          <button type="button" class="ink-upd-btn-ghost ink-focus" disabled={!hasLiveOffer} onclick={handleSnooze}>
            {t('updateUi.popup.laterShort')}
          </button>
          <button type="button" class="ink-upd-btn-ok ink-focus" disabled={!hasLiveOffer} onclick={handleRelaunch}>
            <span>{t(profile.relaunchKey)}</span>
            <span class="ink-upd-kbd is-ok" aria-hidden="true">
              <svg width="10" height="10" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
                <path d="M12.5 3.8v4.6a2 2 0 0 1-2 2H4" />
                <path d="M6.5 7.9L3.9 10.4 6.5 12.9" />
              </svg>
            </span>
          </button>
        {:else if ui.status === 'applying'}
          <button type="button" class="ink-upd-btn-ok ink-focus" disabled aria-busy="true">
            <span>{t('updateUi.popup.applyingBtn')}</span>
          </button>
        {:else if emphasizeManualDownload}
          <button type="button" class="ink-upd-btn-ghost ink-focus" disabled={retryDisabled} onclick={handleRetry}>
            {t('updateUi.popup.retry')}
          </button>
          <button type="button" class="ink-upd-btn-primary ink-focus" disabled={!hasLiveOffer} onclick={handleOpenReleaseNotes}>
            <span>{t('updateUi.popup.manualDownloadBtn')}</span>
          </button>
        {:else}
          {#if showManualDownload}
            <button type="button" class="ink-upd-btn-soft ink-focus" onclick={handleOpenReleaseNotes}>
              <span>{t('updateUi.popup.manualDownloadBtn')}</span>
            </button>
          {:else}
            <button type="button" class="ink-upd-btn-ghost ink-focus" onclick={handleClose}>
              {t('updateUi.popup.close')}
            </button>
          {/if}
          <button type="button" class="ink-upd-btn-err ink-focus" disabled={retryDisabled} onclick={handleRetry}>
            {t('updateUi.popup.retry')}
          </button>
        {/if}
      </div>
    </footer>
  </section>
</article>

<style>
  .ink-update-panel {
    width: min(548px, 100%);
    height: 304px;
    display: grid;
    grid-template-columns: 194px minmax(0, 1fr);
    background: var(--ink-upd-bg-solid);
    color: var(--ink-upd-text);
    font-family: var(--ink-font-body);
    font-synthesis: none;
    overflow: hidden;
    position: relative;
    user-select: none;
    border-radius: 20px;
    border: 1px solid var(--ink-upd-hair);
    box-shadow: var(--ink-upd-shadow);
    backdrop-filter: none;
    -webkit-backdrop-filter: none;
  }

  .ink-update-panel[data-platform='windows'] {
    border-radius: 9px;
  }

  /* 창이 설계 크기보다 작을 때: 설계 크기 그대로 그린 뒤 통째로 줄인다(글자·단추가 잘리거나 겹치지 않게). */
  .ink-update-panel.is-fit {
    width: 548px;
    zoom: var(--ink-upd-fit, 1);
  }

  /* ── 좌측 스튜디오 스테이지 (194px) ── */
  .ink-upd-left {
    position: relative;
    background: var(--ink-upd-stage-bg);
    border-right: 1px solid var(--ink-upd-hair);
    overflow: hidden;
    display: flex;
    flex-direction: column;
    justify-content: flex-end;
    padding: 15px 16px;
  }

  .ink-upd-stage-img {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    object-fit: cover;
    object-position: center center;
    pointer-events: none;
  }

  .ink-upd-stage-img.is-light {
    opacity: var(--ink-upd-stage-light-opacity, 1);
  }

  .ink-upd-stage-img.is-dark {
    opacity: var(--ink-upd-stage-dark-opacity, 0);
  }

  .ink-upd-stage-scrim {
    position: absolute;
    left: 0;
    right: 0;
    bottom: 0;
    height: 108px;
    background: var(--ink-upd-stage-scrim);
    pointer-events: none;
  }

  .ink-upd-left-meta {
    position: relative;
    z-index: 2;
    display: flex;
    flex-direction: column;
    gap: 4px;
  }

  .ink-upd-brand-row {
    display: flex;
    align-items: center;
    gap: 6px;
  }

  .ink-upd-brand-name {
    font-family: var(--ink-font-display);
    font-weight: 600;
    font-size: 15.5px;
    line-height: 1.1;
    letter-spacing: -0.025em;
    color: var(--ink-upd-text);
  }

  .ink-upd-ver-tag {
    font-weight: 500;
    font-size: 10px;
    line-height: 1;
    padding: 3px 6px 2.5px;
    border-radius: 999px;
    background: var(--ink-upd-ver-bg);
    color: var(--ink-upd-ver-fg);
    border: 1px solid var(--ink-upd-ver-border);
  }

  .ink-upd-transit {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    font-size: 10.4px;
    line-height: 1.3;
    color: var(--ink-upd-sub);
  }

  .ink-upd-trust-row {
    padding-top: 3px;
    display: flex;
    align-items: center;
  }

  .ink-upd-trust-pill {
    display: inline-flex;
    align-items: center;
    gap: 4.5px;
    font-weight: 500;
    font-size: 11px;
    line-height: 1.15;
    color: var(--ink-upd-ok-text);
  }

  .ink-upd-trust-pill.is-verify {
    color: var(--ink-upd-blue-text);
  }

  .ink-upd-trust-pill.is-err {
    color: var(--ink-upd-err-text);
  }

  /* ── 우측 에디토리얼 페인 (354px) ── */
  .ink-upd-right {
    display: grid;
    grid-template-rows: auto minmax(0, 1fr) auto;
    min-width: 0;
    height: 100%;
    background: var(--ink-upd-bg-solid);
  }

  .ink-upd-head {
    padding: 18px 18px 0 22px;
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
  }

  .ink-upd-head-title {
    margin: 0;
    font-family: var(--ink-font-display);
    font-weight: 600;
    font-size: 16.5px;
    line-height: 1.2;
    letter-spacing: -0.025em;
    color: var(--ink-upd-text);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .ink-upd-close {
    width: 24px;
    height: 24px;
    border-radius: 999px;
    border: 1px solid var(--ink-upd-close-border);
    background: var(--ink-upd-close-bg);
    color: var(--ink-upd-muted);
    display: inline-flex;
    align-items: center;
    justify-content: center;
    flex: none;
    cursor: pointer;
    transition: background var(--ink-t-fast) var(--ink-ease), color var(--ink-t-fast) var(--ink-ease);
  }

  .ink-upd-close:hover {
    background: var(--ink-upd-close-hover);
    color: var(--ink-upd-text);
  }

  /* ── 본문 (Core Top 3 / 4분절 상태 뷰) ── */
  .ink-upd-body {
    padding: 0 22px;
    display: flex;
    flex-direction: column;
    justify-content: center;
    min-width: 0;
  }

  .ink-upd-empty {
    margin: 0;
    font-size: 12.5px;
    color: var(--ink-upd-sub);
  }

  .ink-upd-notes-list {
    display: flex;
    flex-direction: column;
  }

  .ink-upd-note-row {
    display: grid;
    grid-template-columns: 28px minmax(0, 1fr);
    gap: 11px;
    align-items: center;
    padding: 7.5px 0;
  }

  .ink-upd-note-divider {
    height: 1px;
    margin-left: 39px;
    background: var(--ink-upd-hair-soft);
  }

  .ink-upd-note-copy {
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  .ink-upd-note-title {
    font-size: 12.6px;
    font-weight: 600;
    line-height: 1.25;
    letter-spacing: -0.012em;
    color: var(--ink-upd-text);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .ink-upd-note-desc {
    font-size: 11.4px;
    font-weight: 400;
    line-height: 1.34;
    letter-spacing: -0.008em;
    color: var(--ink-upd-sub);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  /* ── 4분절 진행 상태 뷰 ── */
  .ink-upd-progress-wrap {
    display: flex;
    flex-direction: column;
    gap: 11px;
    width: 100%;
  }

  .ink-upd-prog-top {
    display: flex;
    align-items: baseline;
    justify-content: space-between;
    gap: 8px;
  }

  .ink-upd-prog-metrics {
    font-size: 11.2px;
    color: var(--ink-upd-sub);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .ink-upd-prog-pct {
    font-family: var(--ink-font-display);
    font-weight: 600;
    font-size: 15.5px;
    line-height: 1;
    color: var(--ink-upd-text);
    font-variant-numeric: tabular-nums;
    flex: none;
  }

  .ink-upd-prog-pct.is-ok {
    color: var(--ink-upd-ok-text);
  }

  .ink-upd-prog-pct.is-verify {
    font-family: var(--ink-font-body);
    font-size: 12px;
    color: var(--ink-upd-blue-text);
  }

  .ink-upd-prog-pct.is-err {
    font-family: var(--ink-font-body);
    font-size: 12px;
    color: var(--ink-upd-err-text);
  }

  .ink-upd-seg4-grid {
    display: grid;
    grid-template-columns: repeat(4, minmax(0, 1fr));
    gap: 5px;
  }

  .ink-upd-seg4-col {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  .ink-upd-seg4-track {
    height: 4.5px;
    border-radius: 999px;
    background: var(--ink-upd-track);
    overflow: hidden;
  }

  .ink-upd-seg4-fill {
    height: 100%;
    border-radius: 999px;
    transition: width 220ms var(--ink-ease);
  }

  .ink-upd-seg4-fill.is-orange {
    background: var(--ink-upd-orange);
  }

  .ink-upd-seg4-fill.is-ok {
    background: var(--ink-upd-ok-text);
  }

  .ink-upd-seg4-fill.is-verify {
    background: var(--ink-upd-indigo);
  }

  .ink-upd-seg4-fill.is-err {
    background: var(--ink-upd-err-text);
  }

  .ink-upd-seg4-fill.is-indeterminate {
    animation: ink-upd-pulse 1.3s ease-in-out infinite;
  }

  @keyframes ink-upd-pulse {
    0%,
    100% {
      opacity: 0.72;
    }
    50% {
      opacity: 1;
    }
  }

  .ink-upd-seg4-label {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    font-size: 10.6px;
    font-weight: 500;
    line-height: 1.1;
    color: var(--ink-upd-muted);
  }

  .ink-upd-seg4-label.is-done {
    color: var(--ink-upd-text-2);
  }

  .ink-upd-seg4-label.is-active {
    color: var(--ink-upd-text);
    font-weight: 600;
  }

  .ink-upd-step-check {
    color: var(--ink-upd-ok-text);
    display: inline-flex;
  }

  .ink-upd-step-dot {
    width: 4.5px;
    height: 4.5px;
    border-radius: 999px;
    background: currentColor;
    opacity: 0.45;
  }

  .ink-upd-seg4-label.is-active .ink-upd-step-dot {
    background: var(--ink-upd-orange);
    opacity: 1;
  }

  .ink-upd-seg4-label.is-active.is-verify-step .ink-upd-step-dot {
    background: var(--ink-upd-indigo);
  }

  .ink-upd-seg4-label.is-active.is-ok-step .ink-upd-step-dot {
    background: var(--ink-upd-ok-text);
  }

  .ink-upd-seg4-label.is-err-step {
    color: var(--ink-upd-err-text);
    font-weight: 600;
  }

  .ink-upd-seg4-label.is-err-step .ink-upd-step-dot {
    background: var(--ink-upd-err-text);
    opacity: 1;
  }

  .ink-upd-footnote {
    font-size: 11.4px;
    line-height: 1.42;
    color: var(--ink-upd-sub);
  }

  .ink-upd-notice-card {
    display: flex;
    align-items: flex-start;
    gap: 8px;
    padding: 9px 11px;
    border-radius: 10px;
    font-size: 11.2px;
    line-height: 1.42;
  }

  .ink-upd-notice-card svg {
    flex: none;
    margin-top: 2px;
  }

  /* 두 줄로 넘칠 때 마지막 낱말 하나만 아래로 떨어지지 않게 줄 길이를 고른다. */
  .ink-upd-notice-text {
    display: flex;
    flex-direction: column;
    gap: 1px;
    min-width: 0;
    text-wrap: balance;
  }

  .ink-upd-notice-text b {
    font-weight: 600;
  }

  .ink-upd-notice-card.is-verify {
    background: var(--ink-upd-verify-bg);
    border: 1px solid var(--ink-upd-verify-border);
    color: var(--ink-upd-verify-fg);
  }

  .ink-upd-notice-card.is-error {
    background: var(--ink-upd-err-bg);
    border: 1px solid var(--ink-upd-err-border);
    color: var(--ink-upd-err-fg);
  }

  .ink-upd-notice-card.is-warn {
    background: var(--ink-upd-warn-bg);
    border: 1px solid var(--ink-upd-warn-border);
    color: var(--ink-upd-warn-fg);
  }

  .ink-upd-notice-card.is-ok {
    background: var(--ink-upd-okcard-bg);
    border: 1px solid var(--ink-upd-okcard-border);
    color: var(--ink-upd-okcard-fg);
  }

  /* ── Microsoft Store 판 ── */
  .ink-upd-store-notes {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }

  .ink-upd-notes-list + .ink-upd-store-notes {
    margin-top: 10px;
  }

  .ink-upd-store-track {
    position: relative;
    height: 6px;
    border-radius: 999px;
    background: var(--ink-upd-track);
    overflow: hidden;
  }

  .ink-upd-store-fill {
    height: 100%;
    border-radius: 999px;
    background: var(--ink-upd-orange);
    transition: width 220ms var(--ink-ease);
  }

  .ink-upd-store-fill.is-ok {
    background: var(--ink-upd-ok-text);
  }

  .ink-upd-store-fill.is-indeterminate {
    background: var(--ink-upd-indigo);
    animation: ink-upd-slide 1.4s cubic-bezier(0.45, 0, 0.55, 1) infinite;
  }

  @keyframes ink-upd-slide {
    0% {
      transform: translateX(-105%);
    }
    100% {
      transform: translateX(300%);
    }
  }

  .ink-upd-transit-word {
    font-family: var(--ink-font-body);
  }

  /* ── 하단 푸터 (52px 고정) ── */
  .ink-upd-footer {
    height: 52px;
    padding: 0 20px 0 22px;
    border-top: 1px solid var(--ink-upd-hair-soft);
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
  }

  .ink-upd-foot-left {
    display: flex;
    align-items: center;
    min-width: 0;
  }

  .ink-upd-link-quiet {
    display: inline-flex;
    align-items: center;
    gap: 3px;
    font-size: 11.2px;
    font-weight: 500;
    color: var(--ink-upd-muted);
    background: none;
    border: 0;
    padding: 3px 4px;
    margin-left: -4px;
    border-radius: 6px;
    cursor: pointer;
    white-space: nowrap;
    transition: color var(--ink-t-fast) var(--ink-ease);
  }

  .ink-upd-link-quiet:hover {
    color: var(--ink-upd-text);
  }

  .ink-upd-foot-actions {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    flex: none;
  }

  .ink-upd-btn-ghost,
  .ink-upd-btn-soft,
  .ink-upd-btn-primary,
  .ink-upd-btn-ok,
  .ink-upd-btn-err {
    height: 30px;
    padding: 0 11px;
    border-radius: 8.5px;
    font-size: 11.6px;
    font-weight: 500;
    white-space: nowrap;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: 5px;
    cursor: pointer;
    border: 1px solid transparent;
    transition: opacity var(--ink-t-fast) var(--ink-ease), background var(--ink-t-fast) var(--ink-ease);
  }

  .ink-upd-btn-ghost:disabled,
  .ink-upd-btn-soft:disabled,
  .ink-upd-btn-primary:disabled,
  .ink-upd-btn-ok:disabled,
  .ink-upd-btn-err:disabled {
    opacity: 0.45;
    cursor: default;
  }

  .ink-upd-btn-ghost {
    background: transparent;
    color: var(--ink-upd-sub);
  }

  .ink-upd-btn-ghost:hover:not(:disabled) {
    background: var(--ink-upd-hover);
    color: var(--ink-upd-text);
  }

  .ink-upd-btn-soft {
    background: var(--ink-upd-soft-bg);
    border-color: var(--ink-upd-soft-border);
    color: var(--ink-upd-text-2);
  }

  .ink-upd-btn-primary {
    height: 31px;
    padding: 0 11px 0 13px;
    font-weight: 600;
    background: var(--ink-upd-btn-primary-bg);
    color: var(--ink-upd-btn-primary-fg);
    border-color: var(--ink-upd-btn-primary-border);
    box-shadow: var(--ink-upd-btn-primary-sheen);
  }

  .ink-upd-btn-ok {
    height: 31px;
    padding: 0 12px 0 13px;
    font-weight: 600;
    background: var(--ink-upd-ok-btn);
    color: var(--ink-upd-ok-fg);
    border-color: var(--ink-upd-ok-border);
    box-shadow: var(--ink-upd-ok-sheen);
  }

  .ink-upd-btn-err {
    height: 31px;
    padding: 0 13px;
    font-weight: 600;
    background: var(--ink-upd-err-btn);
    color: var(--ink-upd-err-btn-fg);
    box-shadow: var(--ink-upd-err-sheen);
  }

  .ink-upd-kbd {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 15px;
    height: 15px;
    border-radius: 4px;
    background: var(--ink-upd-kbd-bg);
    color: var(--ink-upd-kbd-fg);
  }

  .ink-upd-kbd.is-ok {
    background: var(--ink-upd-ok-kbd-bg);
    color: var(--ink-upd-ok-kbd-fg);
  }

  @media (prefers-reduced-motion: reduce) {
    .ink-upd-seg4-fill.is-indeterminate,
    .ink-upd-store-fill.is-indeterminate {
      animation: none;
    }
  }
</style>
