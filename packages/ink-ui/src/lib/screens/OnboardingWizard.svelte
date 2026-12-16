<script>
  import { onDestroy } from 'svelte';
  import AppIcon from '../icons/AppIcon.svelte';
  import Icon from '../icons/Icon.svelte';
  import Keycap from '../components/Keycap.svelte';
  import MakerCredit from '../components/MakerCredit.svelte';
  import Segmented from '../components/Segmented.svelte';
  import Switch from '../components/Switch.svelte';
  import FKeyVerifyCard from '../components/FKeyVerifyCard.svelte';
  import ConflictHowtoModal from './onboarding/ConflictHowtoModal.svelte';
  import { PIN_THEMES } from '../models/pinThemes.js';
  import { slotLabel } from '../models/shortcutLabels.js';
  import { getFKeyGuidance } from '../models/fkeyVerify.js';
  import { formatFirstRunConflict } from '../models/settingsMeta.js';
  import { defaultSlotCombo, formatComboReadable } from '../models/shortcutDisplay.js';
  import { eventToCombo, isClearOnly, isEscapeOnly } from '../models/keyCombo.js';
  import {
    SHORTCUT_PRESETS,
    applyPreset,
    detectActivePreset,
    undoPresetApply,
  } from '../shortcuts/presets.js';
  import {
    WIZARD_KEY_SLOTS,
    WIZARD_PIN_THEMES,
    WIZARD_STEP_COUNT,
    WIZARD_STEPS,
    buildWizardRecap,
    createPracticeTracker,
    resolveWizardInitialStep,
    stepPracticeTracker,
  } from '../models/onboarding.js';
  import {
    WIZARD_BOARD_THUMBS,
    getWizardPhotos,
    getWizardTimerThumbs,
  } from '../models/wizardAssets.js';
  import { createKeyThrottle, trackUi } from '../models/telemetryUi.js';
  import {
    createOptimisticSettingUpdater,
    createSyncSignal,
    runAction,
  } from '../models/command.js';
  import { attachSelfLayoutReporter } from '../models/selfLayoutReporter.js';
  import { locale, syncLang, t } from '../i18n/index.svelte.js';

  const wizardTelemetryThrottle = createKeyThrottle(60_000);

  /**
   * 슉쇽 시작 마법사(Studio Craft Editorial v2 · 6장 카드 · 1000×640 독립 창).
   * @type {{
   *   client: import('@screen-ink/client').InkClient,
   *   initialStep?: number | null,
   *   replay?: boolean,
   *   replayNonce?: number,
   *   onClose?: () => void,
   *   onOpenSettings?: () => void,
   *   class?: string,
   * }}
   */
  let {
    client,
    initialStep = null,
    replay = false,
    replayNonce = 0,
    onClose = undefined,
    onOpenSettings = undefined,
    class: className = '',
  } = $props();

  let state = $state(null);
  let step = $state(0);
  let slideDir = $state(/** @type {'next' | 'prev'} */ ('next'));
  let stepInitialized = $state(false);
  let externalStepSynced = $state(/** @type {number | null} */ (null));
  let lastReplayNonce = $state(0);

  // 사진 스테이지 탭(카드 2·3·4)
  let capTab = $state(/** @type {'capture' | 'record'} */ ('capture'));
  let teachTab = $state(/** @type {'draw' | 'zoom' | 'board'} */ ('draw'));
  let toolTab = $state(/** @type {'pin' | 'timer'} */ ('pin'));

  // 카드 5: 단축키 프리셋 적용 + 8슬롯 인라인 녹화
  let applyingPreset = $state(false);
  let lastPresetUndo = $state(
    /** @type {{ undoSteps: number, failedCount: number, previous: Array<{ id: string, combo: string }> } | null} */ (null),
  );
  let recordingId = $state(/** @type {string | null} */ (null));
  let savingById = $state(/** @type {Record<string, boolean>} */ ({}));
  let shakingId = $state(/** @type {string | null} */ (null));
  let feedbackById = $state(/** @type {Record<string, { error: string, suggestions: string[] }>} */ ({}));
  let howtoOpen = $state(false);
  let fkeyTesting = $state(false);
  let captureOwned = false;

  // 카드 6: 5초 첫 캡처 체험
  let practiceDone = $state(false);
  let practiceTracker = createPracticeTracker(0);
  /** @type {HTMLElement | null} */
  let wizardEl = $state(null);

  $effect(() => attachSelfLayoutReporter(wizardEl, client, 'ink-wizard'));

  let platform = $derived(state?.platform ?? 'windows');
  let settings = $derived(state?.settings ?? {});
  let shortcuts = $derived(state?.shortcuts ?? []);
  let permissions = $derived(state?.permissions ?? null);
  let readonly = $derived(Boolean(state?.readonly));
  let lang = $derived(settings['general.lang'] ?? locale.lang ?? 'ko');
  let themePref = $derived(settings['general.theme'] ?? 'system');
  let textScale = $derived(settings['general.textScale'] ?? 'normal');
  // MSIX판에서만 실린다(앱이 바탕화면 바로가기를 만든다). 없으면 줄을 숨긴다.
  let desktopShortcut = $derived(state?.desktopShortcut ?? null);
  // 새 설치면 첫 장에서 기본 켜짐으로 제안하고, 첫 장을 떠날 때('다음'·닫기) 고른 값을 적용한다.
  let desktopShortcutOffer = $derived(Boolean(state?.desktopShortcutOffer));
  let shortcutChoice = $state(true);
  let systemDark = $state(
    typeof window !== 'undefined' && Boolean(window.matchMedia?.('(prefers-color-scheme: dark)').matches),
  );
  let isDark = $derived(themePref === 'dark' || (themePref === 'system' && systemDark));

  let photos = $derived(getWizardPhotos(lang));
  let timerThumbs = $derived(getWizardTimerThumbs(isDark));
  let currentStepId = $derived(WIZARD_STEPS[step] ?? 'welcome');
  let activePresetId = $derived(detectActivePreset(shortcuts, platform));
  let conflicts = $derived(state?.conflicts ?? { count: 0, app: undefined, combos: [] });
  let conflictInfo = $derived(formatFirstRunConflict(conflicts, platform, lang));
  let fkeyGuidance = $derived(getFKeyGuidance(state?.keyboard, platform, shortcuts));
  let recapItems = $derived(buildWizardRecap(state));

  const BOARD_OPTIONS = [
    { id: 'white-dot', labelKey: 'onboarding.wiz.s3.boardWhite' },
    { id: 'green-chalk', labelKey: 'onboarding.wiz.s3.boardGreen' },
    { id: 'black-slate', labelKey: 'onboarding.wiz.s3.boardBlack' },
    { id: 'paper-grid', labelKey: 'onboarding.wiz.s3.boardGrid' },
    { id: 'blue-dot', labelKey: 'onboarding.wiz.s3.boardBlue' },
  ];

  const TIMER_FACES = [
    { id: 'aperture', labelKey: 'onboarding.wiz.s4.timerFaceAperture' },
    { id: 'flip', labelKey: 'onboarding.wiz.s4.timerFaceFlip' },
    { id: 'vernier', labelKey: 'onboarding.wiz.s4.timerFaceVernier' },
    { id: 'swiss', labelKey: 'onboarding.wiz.s4.timerFaceSwiss' },
  ];

  const TIMER_DURATIONS = [60, 180, 300, 600];

  const PIN_THEME_LIST = WIZARD_PIN_THEMES
    .map((id) => PIN_THEMES.find((p) => p.id === id))
    .filter((p) => Boolean(p));

  const STEP_TITLE_KEYS = {
    welcome: 'onboarding.wiz.step.welcome',
    capture: 'onboarding.wiz.step.capture',
    teach: 'onboarding.wiz.step.teach',
    tools: 'onboarding.wiz.step.tools',
    shortcuts: 'onboarding.wiz.step.shortcuts',
    ready: 'onboarding.wiz.step.ready',
  };

  const settingUpdater = createOptimisticSettingUpdater({
    getClient: () => client,
    labelPrefix: 'wizard',
    getSettings: () => state?.settings ?? {},
    setSettings: (next) => {
      if (state) {
        state = { ...state, settings: next };
        syncLang(state);
      }
    },
    isReadonly: () => readonly,
  });

  const permRefreshSync = createSyncSignal({
    getClient: () => client,
    label: 'wizard.permRefresh',
    send: () => {
      return client.run('perm.refresh');
    },
  });

  function applySyncedState(s) {
    if (!s) return;
    state = s;
    syncLang(s);
    settingUpdater.markSynced();
  }

  /**
   * @param {import('@screen-ink/client').InkAction} action
   * @param {number | string | undefined} [arg]
   * @param {Parameters<typeof runAction>[3]} [opts]
   */
  function dispatchWizardAction(action, arg = undefined, opts = undefined) {
    return runAction(
      client,
      `wizard.${action}`,
      () => {
        return arg !== undefined ? client.run(action, arg) : client.run(action);
      },
      {
        ...opts,
        onResync: applySyncedState,
      },
    );
  }

  function setShortcutCaptureOwned(active) {
    if (active === captureOwned) return;
    captureOwned = active;
    void client?.shortcutCapture?.(active)?.catch?.(() => {});
  }

  function cancelRecording() {
    recordingId = null;
    setShortcutCaptureOwned(false);
  }

  $effect(() => {
    if (typeof window === 'undefined' || typeof window.matchMedia !== 'function') return;
    const mq = window.matchMedia('(prefers-color-scheme: dark)');
    const onChange = (e) => {
      systemDark = e.matches;
    };
    mq.addEventListener?.('change', onChange);
    return () => mq.removeEventListener?.('change', onChange);
  });

  $effect(() => {
    if (!stepInitialized || replay) return;
    const acknowledge = () => {
      void client.run('wizard.rendered').catch((error) => console.warn('wizard.rendered', error));
    };
    if (typeof requestAnimationFrame === 'function') {
      const frame = requestAnimationFrame(acknowledge);
      return () => cancelAnimationFrame(frame);
    }
    const timer = setTimeout(acknowledge, 0);
    return () => clearTimeout(timer);
  });

  $effect(() => {
    let alive = true;

    const applyState = (s) => {
      if (!alive || !s) return;
      state = s;
      syncLang(s);
      settingUpdater.markSynced();
      if (!stepInitialized) {
        step = resolveWizardInitialStep(s, { initialStep, replay });
        externalStepSynced = initialStep;
        lastReplayNonce = replayNonce;
        stepInitialized = true;
        const initStepId = String(WIZARD_STEPS[step] ?? step);
        if (!replay && wizardTelemetryThrottle.shouldTrack(`wizard:${initStepId}`)) {
          trackUi(client, 'onboarding_step', { step: initStepId });
        }
      }
    };

    const loadInitialState = async () => {
      for (let attempt = 0; attempt < 3 && alive; attempt += 1) {
        try {
          const s = await client.getState();
          applyState(s);
          return;
        } catch {
          if (!alive || attempt === 2) return;
          await new Promise((resolve) => setTimeout(resolve, (attempt + 1) * 150));
        }
      }
    };

    void loadInitialState();
    const off = client.subscribe((e) => {
      if (!alive) return;
      if (e.type === 'state') applyState(e.state);
      if (WIZARD_STEPS[step] === 'ready') {
        practiceTracker = stepPracticeTracker(practiceTracker, e);
        if (practiceTracker.completed) {
          practiceDone = true;
        }
      }
    });
    return () => {
      alive = false;
      off?.();
    };
  });

  $effect(() => {
    if (!stepInitialized) return;
    const nonceChanged = replayNonce !== lastReplayNonce;
    if (!nonceChanged && (initialStep == null || initialStep === externalStepSynced)) return;
    lastReplayNonce = replayNonce;
    externalStepSynced = initialStep;
    const target = initialStep == null ? 0 : initialStep;
    const clamped = Math.max(0, Math.min(WIZARD_STEP_COUNT - 1, Math.trunc(target)));
    if (clamped !== step || nonceChanged) {
      cancelRecording();
      slideDir = clamped >= step ? 'next' : 'prev';
      step = clamped;
    }
  });

  $effect(() => {
    if (currentStepId !== 'shortcuts' && captureOwned) {
      cancelRecording();
    }
  });

  $effect(() => {
    if (currentStepId !== 'ready') {
      practiceDone = false;
      practiceTracker = createPracticeTracker(state?.pins ?? 0);
    }
  });

  $effect(() => {
    if (platform !== 'macos') return;
    if (permissions != null && permissions.screen && permissions.accessibility) return;
    void permRefreshSync.send('perm');
    const timer = setInterval(() => {
      if (typeof document !== 'undefined' && document.visibilityState !== 'visible') return;
      void permRefreshSync.send('perm');
    }, 1000);
    return () => clearInterval(timer);
  });

  onDestroy(() => {
    settingUpdater.dispose();
    permRefreshSync.dispose();
    setShortcutCaptureOwned(false);
  });

  function setSetting(path, value) {
    if (readonly || !state) return;
    void settingUpdater.set(path, value);
  }

  function setDesktopShortcut(enabled) {
    if (!state) return;
    // 첫 장 제안 중 켜기는 첫 장을 떠날 때 적용한다. 끄기는 바로 적용해 창을 어떻게 닫아도 다시 켜지지 않게 한다.
    if (desktopShortcutOffer && enabled) {
      shortcutChoice = true;
      return;
    }
    const prevOffer = state.desktopShortcutOffer;
    const prevShortcut = state.desktopShortcut;
    const prevChoice = shortcutChoice;
    shortcutChoice = enabled;
    state = { ...state, desktopShortcutOffer: false, desktopShortcut: enabled };
    void dispatchWizardAction('desktopShortcut.set', enabled ? 1 : 0, {
      onRollback: () => {
        shortcutChoice = prevChoice;
        if (state) {
          state = { ...state, desktopShortcutOffer: prevOffer, desktopShortcut: prevShortcut };
        }
      },
    });
  }

  /** 첫 장 제안을 적용한다(첫 장을 떠날 때 한 번). 첫 장에서 실제로 보여 준 제안만 — 늦게 도착한 제안은 적용하지 않는다. */
  function applyShortcutChoice() {
    if (!state || !desktopShortcutOffer || step !== 0) return;
    const enabled = shortcutChoice;
    const prevOffer = state.desktopShortcutOffer;
    const prevShortcut = state.desktopShortcut;
    state = { ...state, desktopShortcutOffer: false, desktopShortcut: enabled };
    void dispatchWizardAction('desktopShortcut.set', enabled ? 1 : 0, {
      onRollback: () => {
        if (state) {
          state = { ...state, desktopShortcutOffer: prevOffer, desktopShortcut: prevShortcut };
        }
      },
    });
  }

  function updatePinTheme(themeId) {
    setSetting('pin.themeMode', 'single');
    setSetting('pin.theme', themeId);
  }

  function comboFor(slotId) {
    const row = shortcuts.find((r) => r.id === slotId);
    if (row) return row.combo || '';
    return defaultSlotCombo(slotId, platform);
  }

  function rowFor(slotId) {
    return (
      shortcuts.find((r) => r.id === slotId) ?? {
        id: slotId,
        label: slotId,
        combo: defaultSlotCombo(slotId, platform),
        status: 'ok',
      }
    );
  }

  function goToStep(next) {
    const clamped = Math.max(0, Math.min(WIZARD_STEP_COUNT - 1, Math.trunc(next)));
    if (clamped === step) return;
    cancelRecording();
    if (step === 0 && clamped > 0) applyShortcutChoice();
    slideDir = clamped > step ? 'next' : 'prev';
    step = clamped;
    if (!replay) {
      const stepId = String(WIZARD_STEPS[clamped] ?? clamped);
      if (wizardTelemetryThrottle.shouldTrack(`wizard:${stepId}`)) {
        trackUi(client, 'onboarding_step', { step: stepId });
      }
      void dispatchWizardAction('wizard.step', clamped);
    }
  }

  function handlePrev() {
    if (step > 0) goToStep(step - 1);
  }

  function handleNext() {
    if (step < WIZARD_STEP_COUNT - 1) {
      goToStep(step + 1);
    } else {
      handleFinish();
    }
  }

  function handleFinish() {
    cancelRecording();
    if (!replay) {
      trackUi(client, 'onboarding_step', { step: 'completed' });
    }
    const action = replay ? 'wizard.close' : 'wizard.complete';
    void dispatchWizardAction(action, undefined, {
      onSuccess: () => {
        onClose?.();
      },
    });
  }

  function handleClose() {
    cancelRecording();
    applyShortcutChoice();
    void dispatchWizardAction('wizard.close', undefined, {
      onSuccess: () => {
        onClose?.();
      },
    });
  }

  function handleOpenSettings() {
    cancelRecording();
    if (onOpenSettings) {
      onOpenSettings();
    } else {
      void dispatchWizardAction('wizard.openSettings');
    }
  }

  async function handleSelectPreset(presetId) {
    if (applyingPreset || readonly) return;
    cancelRecording();
    applyingPreset = true;
    try {
      const res = await applyPreset(client, presetId, shortcuts, platform);
      if (res.undoSteps > 0) {
        lastPresetUndo = {
          undoSteps: res.undoSteps,
          failedCount: res.failed.length,
          previous: res.previous,
        };
      }
    } finally {
      applyingPreset = false;
    }
  }

  async function handleUndoPreset() {
    if (!lastPresetUndo || applyingPreset) return;
    applyingPreset = true;
    const saved = lastPresetUndo;
    try {
      await undoPresetApply(client, saved.undoSteps, saved.previous);
      lastPresetUndo = null;
    } finally {
      applyingPreset = false;
    }
  }

  function toggleRecordSlot(slotId) {
    if (readonly || savingById[slotId]) return;
    if (recordingId === slotId) {
      cancelRecording();
      return;
    }
    recordingId = slotId;
    const next = { ...feedbackById };
    delete next[slotId];
    feedbackById = next;
    setShortcutCaptureOwned(true);
  }

  function triggerShake(slotId) {
    shakingId = slotId;
    setTimeout(() => {
      if (shakingId === slotId) shakingId = null;
    }, 240);
  }

  async function commitCombo(slotId, combo) {
    if (readonly || savingById[slotId]) return;
    savingById[slotId] = true;
    try {
      const res = await client.setShortcut(slotId, combo);
      if (res?.ok) {
        delete feedbackById[slotId];
      } else {
        feedbackById[slotId] = {
          error: res?.reason || t('shortcuts.error.cannotRegister'),
          suggestions: res?.suggestions || [],
        };
        triggerShake(slotId);
      }
    } catch {
      feedbackById[slotId] = { error: t('error.store.saveFailed'), suggestions: [] };
      triggerShake(slotId);
    } finally {
      delete savingById[slotId];
      if (recordingId === slotId) cancelRecording();
    }
  }

  function handleWindowKeydown(e) {
    if (howtoOpen || fkeyTesting) return;

    if (recordingId) {
      e.preventDefault();
      e.stopPropagation();
      if (isEscapeOnly(e)) {
        cancelRecording();
        return;
      }
      if (isClearOnly(e)) {
        void commitCombo(recordingId, '');
        return;
      }
      const combo = eventToCombo(e, platform);
      if (combo) {
        void commitCombo(recordingId, combo);
      }
      return;
    }

    const tag = /** @type {HTMLElement | null} */ (e.target)?.tagName;
    if (tag === 'INPUT' || tag === 'TEXTAREA' || tag === 'SELECT') return;

    if (e.key === 'Escape' && !e.ctrlKey && !e.altKey && !e.shiftKey && !e.metaKey) {
      e.preventDefault();
      handleClose();
    } else if (e.key === 'ArrowRight' && !e.ctrlKey && !e.altKey && !e.shiftKey && !e.metaKey) {
      if (step < WIZARD_STEP_COUNT - 1) {
        e.preventDefault();
        goToStep(step + 1);
      }
    } else if (e.key === 'ArrowLeft' && !e.ctrlKey && !e.altKey && !e.shiftKey && !e.metaKey) {
      if (step > 0) {
        e.preventDefault();
        goToStep(step - 1);
      }
    }
  }

  function recapSummary(item) {
    const m = item.meta ?? {};
    if (item.id === 'welcome') {
      const langTxt = String(m.lang).startsWith('en') ? 'English' : '한국어';
      const themeTxt =
        m.theme === 'dark'
          ? t('onboarding.wiz.s6.recapThemeDark')
          : m.theme === 'light'
            ? t('onboarding.wiz.s6.recapThemeLight')
            : t('onboarding.wiz.s6.recapThemeSystem');
      const autoTxt = m.autostart ? t('onboarding.wiz.s6.recapAutostartOn') : t('onboarding.wiz.s6.recapAutostartOff');
      return `${langTxt} · ${themeTxt} · ${autoTxt}`;
    }
    if (item.id === 'capture') {
      const resTxt =
        m.result === 'save'
          ? t('onboarding.wiz.s2.resultSave')
          : m.result === 'both'
            ? t('onboarding.wiz.s2.resultBoth')
            : t('onboarding.wiz.s2.resultCopy');
      const recTxt =
        m.recQuality === 'high'
          ? t('onboarding.wiz.s2.recHigh')
          : m.recQuality === 'compact'
            ? t('onboarding.wiz.s2.recCompact')
            : t('onboarding.wiz.s2.recStandard');
      return `${resTxt} · ${recTxt}`;
    }
    if (item.id === 'teach') {
      const b = BOARD_OPTIONS.find((x) => x.id === m.board);
      const boardLabel = b ? t(b.labelKey) : t('onboarding.wiz.s3.boardWhite');
      return `${boardLabel} · ${m.crispText ? t('onboarding.wiz.s3.crispLabel') : t('onboarding.wiz.s3.tabZoom')}`;
    }
    if (item.id === 'tools') {
      const p = PIN_THEME_LIST.find((x) => x.id === m.pinTheme);
      const pinName = p ? t(`general.pin.themeName.${p.i18nKey}`) : '';
      const faceObj = TIMER_FACES.find((x) => x.id === m.timerFace);
      const faceLabel = faceObj ? t(faceObj.labelKey) : '';
      const mins = Math.max(1, Math.round((m.timerDuration || 300) / 60));
      return `${pinName} · ${faceLabel} ${t('onboarding.wiz.s4.minUnit', { n: mins })}`;
    }
    if (m.conflicts > 0) {
      return t('onboarding.wiz.s6.recapShortcutsWarn', { n: m.conflicts });
    }
    return t('onboarding.wiz.s6.recapShortcutsOk');
  }
</script>

<svelte:window onkeydown={handleWindowKeydown} onblur={cancelRecording} />

<div bind:this={wizardEl} class="wiz-shell {className}" data-step={currentStepId} data-platform={platform}>
  <!-- 상단 진행 헤더 (창 드래그 가능) -->
  <header class="wiz-header" data-tauri-drag-region>
    <div class="wiz-brand" data-tauri-drag-region>
      <span class="wiz-brand-icon" aria-hidden="true">
        <AppIcon size={20} />
      </span>
      <span class="wiz-brand-name" data-tauri-drag-region>{t('onboarding.wiz.brand')}</span>
      {#if replay}
        <span class="wiz-replay-pill">{t('onboarding.wiz.replayBadge')}</span>
      {/if}
    </div>

    <nav class="wiz-rail" aria-label={t('onboarding.wiz.brand')}>
      {#each WIZARD_STEPS as sId, idx (sId)}
        <button
          type="button"
          class="wiz-rail-bar ink-focus"
          data-state={idx === step ? 'active' : idx < step ? 'done' : 'pending'}
          aria-label={t('onboarding.wiz.stepAria', { current: idx + 1, title: t(STEP_TITLE_KEYS[sId]) })}
          aria-current={idx === step ? 'step' : undefined}
          onclick={() => goToStep(idx)}
        ></button>
      {/each}
    </nav>

    <div class="wiz-head-right">
      <span class="wiz-step-counter ink-mono">
        {t('onboarding.stepLabel', { current: step + 1, total: WIZARD_STEP_COUNT })}
      </span>
      <button
        type="button"
        class="wiz-close-btn ink-focus"
        aria-label={t('onboarding.wiz.closeAria')}
        onclick={handleClose}
      >
        <Icon name="close" size={14} />
      </button>
    </div>
  </header>

  <!-- 메인 슬라이드 무대 -->
  <main class="wiz-stage">
    {#key step}
      <div class="wiz-slide" data-dir={slideDir}>
        {#if currentStepId === 'welcome'}
          <!-- ── 1장: 환영 + 기본 환경(언어 · 테마 · 글자 · 자동 실행) ── -->
          <div class="wiz-grid-welcome">
            <section class="wiz-hero-col">
              <div class="wiz-hero-mark" aria-hidden="true">
                <AppIcon size={46} />
              </div>
              <h1 class="wiz-hero-title">{t('onboarding.wiz.s1.title')}</h1>
              <p class="wiz-hero-sub">{t('onboarding.wiz.s1.sub')}</p>
              <div class="wiz-maker-wrap">
                <MakerCredit />
              </div>

              <div class="wiz-pillar-list">
                <div class="wiz-pillar-row">
                  <span class="wiz-tile" aria-hidden="true"><Icon name="region" size={16} /></span>
                  <div class="wiz-pillar-copy">
                    <div class="wiz-pillar-title">{t('onboarding.wiz.s1.p1Title')}</div>
                    <div class="wiz-pillar-desc">{t('onboarding.wiz.s1.p1Desc')}</div>
                  </div>
                </div>
                <div class="wiz-pillar-row">
                  <span class="wiz-tile" aria-hidden="true"><Icon name="draw" size={16} /></span>
                  <div class="wiz-pillar-copy">
                    <div class="wiz-pillar-title">{t('onboarding.wiz.s1.p2Title')}</div>
                    <div class="wiz-pillar-desc">{t('onboarding.wiz.s1.p2Desc')}</div>
                  </div>
                </div>
                <div class="wiz-pillar-row">
                  <span class="wiz-tile" aria-hidden="true"><Icon name="timer" size={16} /></span>
                  <div class="wiz-pillar-copy">
                    <div class="wiz-pillar-title">{t('onboarding.wiz.s1.p3Title')}</div>
                    <div class="wiz-pillar-desc">{t('onboarding.wiz.s1.p3Desc')}</div>
                  </div>
                </div>
              </div>
            </section>

            <section class="wiz-panel">
              <div class="wiz-group">
                <div class="wiz-row">
                  <span class="wiz-row-label">{t('onboarding.wiz.s1.lang')}</span>
                  <Segmented
                    value={lang}
                    label={t('onboarding.wiz.s1.lang')}
                    options={[
                      { value: 'ko', label: '한국어' },
                      { value: 'en', label: 'English' },
                    ]}
                    onChange={(v) => setSetting('general.lang', v)}
                  />
                </div>
                <div class="wiz-row">
                  <span class="wiz-row-label">{t('onboarding.wiz.s1.theme')}</span>
                  <Segmented
                    value={themePref}
                    label={t('onboarding.wiz.s1.theme')}
                    options={[
                      { value: 'system', label: t('onboarding.wiz.s1.themeSystem') },
                      { value: 'light', label: t('onboarding.wiz.s1.themeLight') },
                      { value: 'dark', label: t('onboarding.wiz.s1.themeDark') },
                    ]}
                    onChange={(v) => setSetting('general.theme', v)}
                  />
                </div>
                <div class="wiz-row">
                  <span class="wiz-row-label">{t('onboarding.wiz.s1.textScale')}</span>
                  <Segmented
                    value={textScale}
                    label={t('onboarding.wiz.s1.textScale')}
                    options={[
                      { value: 'normal', label: t('onboarding.wiz.s1.scaleNormal') },
                      { value: 'large', label: t('onboarding.wiz.s1.scaleLarge') },
                    ]}
                    onChange={(v) => setSetting('general.textScale', v)}
                  />
                </div>
                <div class="wiz-row">
                  <div class="wiz-row-copy">
                    <span class="wiz-row-label">{t('onboarding.wiz.s1.autostart')}</span>
                    <span class="wiz-row-sub">{t('onboarding.wiz.s1.autostartSub')}</span>
                  </div>
                  <Switch
                    checked={Boolean(settings['general.autostart'])}
                    label={t('onboarding.wiz.s1.autostart')}
                    onCheckedChange={(v) => setSetting('general.autostart', v)}
                  />
                </div>
                {#if desktopShortcut != null}
                  <div class="wiz-row">
                    <div class="wiz-row-copy">
                      <span class="wiz-row-label">{t('onboarding.wiz.s1.desktopShortcut')}</span>
                      <span class="wiz-row-sub">{t('onboarding.wiz.s1.desktopShortcutSub')}</span>
                    </div>
                    <Switch
                      checked={desktopShortcutOffer ? shortcutChoice : desktopShortcut}
                      label={t('onboarding.wiz.s1.desktopShortcut')}
                      onCheckedChange={setDesktopShortcut}
                    />
                  </div>
                {/if}
              </div>
            </section>
          </div>
        {:else if currentStepId === 'capture'}
          <!-- ── 2장: 스마트 캡처 · 화면 녹화 ── -->
          <div class="wiz-grid-feature">
            <section class="wiz-media-col">
              <div class="wiz-media-card">
                <div class="wiz-media-head">
                  <Segmented
                    value={capTab}
                    label={t('onboarding.wiz.s2.title')}
                    options={[
                      { value: 'capture', label: t('onboarding.wiz.s2.tabCapture') },
                      { value: 'record', label: t('onboarding.wiz.s2.tabRecord') },
                    ]}
                    onChange={(v) => (capTab = v)}
                  />
                </div>
                <div class="wiz-photo-frame">
                  <img
                    class="wiz-photo"
                    data-active={capTab === 'capture'}
                    src={photos.capture}
                    alt={t('onboarding.wiz.s2.tabCapture')}
                    decoding="async"
                  />
                  <img
                    class="wiz-photo"
                    data-active={capTab === 'record'}
                    src={photos.record}
                    alt={t('onboarding.wiz.s2.tabRecord')}
                    decoding="async"
                  />
                  <div class="wiz-photo-scrim" aria-hidden="true"></div>
                  <div class="wiz-photo-caption">
                    {capTab === 'capture'
                      ? t('onboarding.wiz.s2.photoCaptureCap')
                      : t('onboarding.wiz.s2.photoRecordCap')}
                  </div>
                </div>
              </div>

              <div class="wiz-keyrail">
                <div class="wiz-keyitem">
                  <span class="wiz-keyitem-label">{t('onboarding.wiz.s2.keyRegion')}</span>
                  <Keycap combo={comboFor('region')} {platform} size="sm" />
                </div>
                <div class="wiz-keyitem">
                  <span class="wiz-keyitem-label">{t('onboarding.wiz.s2.keyWindow')}</span>
                  <Keycap combo={comboFor('window')} {platform} size="sm" />
                </div>
                <div class="wiz-keyitem">
                  <span class="wiz-keyitem-label">{t('onboarding.wiz.s2.keyRecord')}</span>
                  <Keycap combo={comboFor('record')} {platform} size="sm" />
                </div>
              </div>
            </section>

            <section class="wiz-panel">
              <header class="wiz-panel-head">
                <span class="wiz-tile-lg" aria-hidden="true"><Icon name="region" size={18} /></span>
                <div class="wiz-panel-titles">
                  <h2 class="wiz-panel-title">{t('onboarding.wiz.s2.title')}</h2>
                  <p class="wiz-panel-sub">{t('onboarding.wiz.s2.sub')}</p>
                </div>
              </header>

              <div class="wiz-group">
                <div class="wiz-row is-col">
                  <span class="wiz-row-label">{t('onboarding.wiz.s2.resultLabel')}</span>
                  <Segmented
                    value={settings['capture.result'] ?? 'copy'}
                    label={t('onboarding.wiz.s2.resultLabel')}
                    options={[
                      { value: 'copy', label: t('onboarding.wiz.s2.resultCopy') },
                      { value: 'save', label: t('onboarding.wiz.s2.resultSave') },
                      { value: 'both', label: t('onboarding.wiz.s2.resultBoth') },
                    ]}
                    onChange={(v) => setSetting('capture.result', v)}
                  />
                </div>
                <div class="wiz-row">
                  <div class="wiz-row-copy">
                    <span class="wiz-row-label">{t('onboarding.wiz.s2.elementLabel')}</span>
                    <span class="wiz-row-sub">{t('onboarding.wiz.s2.elementSub')}</span>
                  </div>
                  <Switch
                    checked={Boolean(settings['capture.element'])}
                    label={t('onboarding.wiz.s2.elementLabel')}
                    onCheckedChange={(v) => setSetting('capture.element', v)}
                  />
                </div>
                <div class="wiz-row is-col">
                  <span class="wiz-row-label">{t('onboarding.wiz.s2.recQualityLabel')}</span>
                  <Segmented
                    value={settings['record.quality'] ?? 'standard'}
                    label={t('onboarding.wiz.s2.recQualityLabel')}
                    options={[
                      { value: 'high', label: t('onboarding.wiz.s2.recHigh') },
                      { value: 'standard', label: t('onboarding.wiz.s2.recStandard') },
                      { value: 'compact', label: t('onboarding.wiz.s2.recCompact') },
                    ]}
                    onChange={(v) => setSetting('record.quality', v)}
                  />
                </div>
              </div>
            </section>
          </div>
        {:else if currentStepId === 'teach'}
          <!-- ── 3장: 화면 판서 · 칠판 10종 · 실시간 확대 ── -->
          <div class="wiz-grid-feature">
            <section class="wiz-media-col">
              <div class="wiz-media-card">
                <div class="wiz-media-head">
                  <Segmented
                    value={teachTab}
                    label={t('onboarding.wiz.s3.title')}
                    options={[
                      { value: 'draw', label: t('onboarding.wiz.s3.tabDraw') },
                      { value: 'zoom', label: t('onboarding.wiz.s3.tabZoom') },
                      { value: 'board', label: t('onboarding.wiz.s3.tabBoard') },
                    ]}
                    onChange={(v) => (teachTab = v)}
                  />
                </div>
                <div class="wiz-photo-frame">
                  <img
                    class="wiz-photo"
                    data-active={teachTab === 'draw'}
                    src={photos.draw}
                    alt={t('onboarding.wiz.s3.tabDraw')}
                    decoding="async"
                  />
                  <img
                    class="wiz-photo"
                    data-active={teachTab === 'zoom'}
                    src={photos.zoom}
                    alt={t('onboarding.wiz.s3.tabZoom')}
                    decoding="async"
                  />
                  <img
                    class="wiz-photo"
                    data-active={teachTab === 'board'}
                    src={photos.board}
                    alt={t('onboarding.wiz.s3.tabBoard')}
                    decoding="async"
                  />
                  <div class="wiz-photo-scrim" aria-hidden="true"></div>
                  <div class="wiz-photo-caption">
                    {teachTab === 'draw'
                      ? t('onboarding.wiz.s3.photoDrawCap')
                      : teachTab === 'zoom'
                        ? t('onboarding.wiz.s3.photoZoomCap')
                        : t('onboarding.wiz.s3.photoBoardCap')}
                  </div>
                </div>
              </div>

              <div class="wiz-keyrail">
                <div class="wiz-keyitem">
                  <span class="wiz-keyitem-label">{t('onboarding.wiz.s3.keyDraw')}</span>
                  <Keycap combo={comboFor('draw')} {platform} size="sm" />
                </div>
                <div class="wiz-keyitem">
                  <span class="wiz-keyitem-label">{t('onboarding.wiz.s3.keyZoom')}</span>
                  <Keycap combo={comboFor('zoom')} {platform} size="sm" />
                </div>
                <div class="wiz-keyitem">
                  <span class="wiz-keyitem-label">{t('onboarding.wiz.s3.keyBoard')}</span>
                  <Keycap combo={comboFor('board')} {platform} size="sm" />
                </div>
              </div>
            </section>

            <section class="wiz-panel">
              <header class="wiz-panel-head">
                <span class="wiz-tile-lg" aria-hidden="true"><Icon name="draw" size={18} /></span>
                <div class="wiz-panel-titles">
                  <h2 class="wiz-panel-title">{t('onboarding.wiz.s3.title')}</h2>
                  <p class="wiz-panel-sub">{t('onboarding.wiz.s3.sub')}</p>
                </div>
              </header>

              <div class="wiz-group">
                <div class="wiz-row is-col">
                  <span class="wiz-row-label">{t('onboarding.wiz.s3.boardLabel')}</span>
                  <div class="wiz-board-grid" role="radiogroup" aria-label={t('onboarding.wiz.s3.boardLabel')}>
                    {#each BOARD_OPTIONS as b (b.id)}
                      {@const selected = (settings['board.defaultTemplate'] ?? 'white-dot') === b.id}
                      <button
                        type="button"
                        role="radio"
                        aria-checked={selected}
                        class="wiz-thumb-choice ink-focus"
                        data-selected={selected}
                        onclick={() => setSetting('board.defaultTemplate', b.id)}
                      >
                        <img
                          class="wiz-board-thumb"
                          src={WIZARD_BOARD_THUMBS[b.id]}
                          alt=""
                          decoding="async"
                        />
                        <span class="wiz-thumb-name">{t(b.labelKey)}</span>
                      </button>
                    {/each}
                  </div>
                </div>
                <div class="wiz-row">
                  <div class="wiz-row-copy">
                    <span class="wiz-row-label">{t('onboarding.wiz.s3.shapeLabel')}</span>
                    <span class="wiz-row-sub">{t('onboarding.wiz.s3.shapeSub')}</span>
                  </div>
                  <Switch
                    checked={Boolean(settings['draw.shapeOnHold'])}
                    label={t('onboarding.wiz.s3.shapeLabel')}
                    onCheckedChange={(v) => setSetting('draw.shapeOnHold', v)}
                  />
                </div>
                <div class="wiz-row">
                  <div class="wiz-row-copy">
                    <span class="wiz-row-label">{t('onboarding.wiz.s3.crispLabel')}</span>
                    <span class="wiz-row-sub">{t('onboarding.wiz.s3.crispSub')}</span>
                  </div>
                  <Switch
                    checked={Boolean(settings['zoom.crispText'])}
                    label={t('onboarding.wiz.s3.crispLabel')}
                    onCheckedChange={(v) => setSetting('zoom.crispText', v)}
                  />
                </div>
              </div>
            </section>
          </div>
        {:else if currentStepId === 'tools'}
          <!-- ── 4장: 클립보드 붙이기 · 수업 타이머 4종 ── -->
          <div class="wiz-grid-feature">
            <section class="wiz-media-col">
              <div class="wiz-media-card">
                <div class="wiz-media-head">
                  <Segmented
                    value={toolTab}
                    label={t('onboarding.wiz.s4.title')}
                    options={[
                      { value: 'pin', label: t('onboarding.wiz.s4.tabPin') },
                      { value: 'timer', label: t('onboarding.wiz.s4.tabTimer') },
                    ]}
                    onChange={(v) => (toolTab = v)}
                  />
                </div>
                <div class="wiz-photo-frame">
                  <img
                    class="wiz-photo"
                    data-active={toolTab === 'pin'}
                    src={photos.pin}
                    alt={t('onboarding.wiz.s4.tabPin')}
                    decoding="async"
                  />
                  <img
                    class="wiz-photo"
                    data-active={toolTab === 'timer'}
                    src={photos.timer}
                    alt={t('onboarding.wiz.s4.tabTimer')}
                    decoding="async"
                  />
                  <div class="wiz-photo-scrim" aria-hidden="true"></div>
                  <div class="wiz-photo-caption">
                    {toolTab === 'pin'
                      ? t('onboarding.wiz.s4.photoPinCap')
                      : t('onboarding.wiz.s4.photoTimerCap')}
                  </div>
                </div>
              </div>

              <div class="wiz-keyrail">
                <div class="wiz-keyitem">
                  <span class="wiz-keyitem-label">{t('onboarding.wiz.s4.keyPin')}</span>
                  <Keycap combo={comboFor('pin')} {platform} size="sm" />
                </div>
                <div class="wiz-keyitem">
                  <span class="wiz-keyitem-label">{t('onboarding.wiz.s4.keyTimer')}</span>
                  <Keycap combo={comboFor('timer')} {platform} size="sm" />
                </div>
              </div>
            </section>

            <section class="wiz-panel">
              <header class="wiz-panel-head">
                <span class="wiz-tile-lg" aria-hidden="true"><Icon name="pin" size={18} /></span>
                <div class="wiz-panel-titles">
                  <h2 class="wiz-panel-title">{t('onboarding.wiz.s4.title')}</h2>
                  <p class="wiz-panel-sub">{t('onboarding.wiz.s4.sub')}</p>
                </div>
              </header>

              <div class="wiz-group">
                <div class="wiz-row is-col">
                  <span class="wiz-row-label">{t('onboarding.wiz.s4.pinThemeLabel')}</span>
                  <div class="wiz-pin-grid" role="radiogroup" aria-label={t('onboarding.wiz.s4.pinThemeLabel')}>
                    {#each PIN_THEME_LIST as p (p.id)}
                      {@const selected = (settings['pin.theme'] ?? 'frosted-tahoe') === p.id}
                      <button
                        type="button"
                        role="radio"
                        aria-checked={selected}
                        class="wiz-pin-chip ink-focus"
                        data-selected={selected}
                        onclick={() => updatePinTheme(p.id)}
                      >
                        <span
                          class="wiz-pin-swatch"
                          style:background={p.surface}
                          style:border-color={p.border}
                          aria-hidden="true"
                        >
                          <span class="wiz-pin-dot" style:background={p.accent}></span>
                        </span>
                        <span class="wiz-pin-name">{t(`general.pin.themeName.${p.i18nKey}`)}</span>
                      </button>
                    {/each}
                  </div>
                </div>

                <div class="wiz-row is-col">
                  <span class="wiz-row-label">{t('onboarding.wiz.s4.timerFaceLabel')}</span>
                  <div class="wiz-timer-grid" role="radiogroup" aria-label={t('onboarding.wiz.s4.timerFaceLabel')}>
                    {#each TIMER_FACES as tf (tf.id)}
                      {@const selected = (settings['timer.defaultFace'] ?? 'aperture') === tf.id}
                      <button
                        type="button"
                        role="radio"
                        aria-checked={selected}
                        class="wiz-thumb-choice is-timer ink-focus"
                        data-selected={selected}
                        onclick={() => setSetting('timer.defaultFace', tf.id)}
                      >
                        <img
                          class="wiz-timer-thumb"
                          src={timerThumbs[tf.id]}
                          alt=""
                          decoding="async"
                        />
                        <span class="wiz-thumb-name">{t(tf.labelKey)}</span>
                      </button>
                    {/each}
                  </div>
                </div>

                <div class="wiz-row">
                  <span class="wiz-row-label">{t('onboarding.wiz.s4.timerDurLabel')}</span>
                  <div class="wiz-dur-pills" role="radiogroup" aria-label={t('onboarding.wiz.s4.timerDurLabel')}>
                    {#each TIMER_DURATIONS as sec (sec)}
                      {@const selected = Number(settings['timer.defaultDurationSec'] ?? 300) === sec}
                      <button
                        type="button"
                        role="radio"
                        aria-checked={selected}
                        class="wiz-dur-pill ink-focus"
                        data-selected={selected}
                        onclick={() => setSetting('timer.defaultDurationSec', sec)}
                      >
                        {t('onboarding.wiz.s4.minUnit', { n: sec / 60 })}
                      </button>
                    {/each}
                  </div>
                </div>
              </div>
            </section>
          </div>
        {:else if currentStepId === 'shortcuts'}
          <!-- ── 5장: 추천 단축키 묶음 3종 + 핵심 8개 인라인 키 녹화 ── -->
          <div class="wiz-shortcuts-wrap">
            <header class="wiz-panel-head is-wide">
              <span class="wiz-tile-lg" aria-hidden="true"><Icon name="shortcuts" size={18} /></span>
              <div class="wiz-panel-titles">
                <h2 class="wiz-panel-title">{t('onboarding.wiz.s5.title')}</h2>
                <p class="wiz-panel-sub">{t('onboarding.wiz.s5.sub')}</p>
              </div>
              <div
                class="wiz-status-pill"
                data-tone={conflicts.count > 0 ? 'warn' : 'ok'}
              >
                <Icon name={conflicts.count > 0 ? 'warning-triangle' : 'check-circle'} size={13} />
                <span>
                  {conflicts.count > 0
                    ? t('onboarding.wiz.s5.conflictCount', { n: conflicts.count })
                    : t('onboarding.wiz.s5.conflictOk')}
                </span>
                {#if conflicts.count > 0 && conflictInfo?.canHowto}
                  <button
                    type="button"
                    class="wiz-pill-link ink-focus"
                    onclick={() => (howtoOpen = true)}
                  >
                    {t('onboarding.wiz.s5.howtoBtn')}
                  </button>
                {/if}
              </div>
            </header>

            <div class="wiz-grid-shortcuts">
              <section class="wiz-preset-col">
                <div class="wiz-sub-label">{t('onboarding.wiz.s5.presetsTitle')}</div>
                <div class="wiz-group">
                  {#each SHORTCUT_PRESETS as preset (preset.id)}
                    {@const isActive = activePresetId === preset.id}
                    <button
                      type="button"
                      class="wiz-preset-row ink-focus"
                      data-active={isActive}
                      disabled={applyingPreset || readonly}
                      onclick={() => void handleSelectPreset(preset.id)}
                    >
                      <div class="wiz-preset-copy">
                        <div class="wiz-preset-name-line">
                          <span class="wiz-preset-name">{t(preset.titleKey)}</span>
                          {#if isActive}
                            <span class="wiz-mini-badge is-ok">{t('onboarding.wiz.s5.presetsCurrent')}</span>
                          {:else if preset.badgeKey}
                            <span class="wiz-mini-badge">{t(preset.badgeKey)}</span>
                          {/if}
                        </div>
                        <span class="wiz-preset-desc">{t(preset.descKey)}</span>
                      </div>
                      <span class="wiz-radio-dot" data-checked={isActive} aria-hidden="true"></span>
                    </button>
                  {/each}
                </div>

                {#if lastPresetUndo}
                  <button
                    type="button"
                    class="wiz-btn is-sm ink-focus wiz-undo-preset"
                    disabled={applyingPreset}
                    onclick={() => void handleUndoPreset()}
                  >
                    <Icon name="undo" size={13} />
                    <span>{t('onboarding.wiz.s5.presetsUndo')}</span>
                  </button>
                {/if}

                {#if fkeyGuidance.shouldPrompt}
                  <FKeyVerifyCard
                    {client}
                    keyboard={state?.keyboard}
                    {shortcuts}
                    {platform}
                    compact={true}
                    onTestingChange={(testing) => {
                      fkeyTesting = testing;
                      if (testing) cancelRecording();
                    }}
                  />
                {/if}
              </section>

              <section class="wiz-slot-col">
                <div class="wiz-slot-head">
                  <span class="wiz-sub-label">{t('onboarding.wiz.s5.listTitle')}</span>
                  <span class="wiz-slot-hint">{t('onboarding.wiz.s5.listHint')}</span>
                </div>

                <div class="wiz-group wiz-slot-group">
                  {#each WIZARD_KEY_SLOTS as slotId (slotId)}
                    {@const row = rowFor(slotId)}
                    {@const isRec = recordingId === slotId}
                    {@const fb = feedbackById[slotId]}
                    {@const hasErr = Boolean(fb?.error) || row.status === 'conflict'}
                    <div
                      class="wiz-slot-item"
                      class:is-shake={shakingId === slotId}
                      data-recording={isRec}
                      data-conflict={hasErr}
                    >
                      <button
                        type="button"
                        class="wiz-slot-btn ink-focus"
                        disabled={readonly || savingById[slotId]}
                        onclick={() => toggleRecordSlot(slotId)}
                      >
                        <span class="wiz-slot-label">{slotLabel(row, t)}</span>
                        {#if isRec}
                          <span class="wiz-rec-pill">{t('onboarding.wiz.s5.recording')}</span>
                        {:else if row.combo}
                          <Keycap combo={row.combo} {platform} variant={hasErr ? 'conflict' : 'default'} />
                        {:else}
                          <span class="wiz-unset-pill">{t('onboarding.wiz.s5.unset')}</span>
                        {/if}
                      </button>

                      {#if fb?.error}
                        <div class="wiz-slot-fb">
                          <span class="wiz-slot-err">{fb.error}</span>
                          {#if fb.suggestions?.length}
                            <div class="wiz-suggest-chips">
                              {#each fb.suggestions.slice(0, 3) as sug (sug)}
                                <button
                                  type="button"
                                  class="wiz-suggest-btn ink-focus"
                                  disabled={readonly || savingById[slotId]}
                                  aria-label={formatComboReadable(sug, platform)}
                                  onclick={() => void commitCombo(slotId, sug)}
                                >
                                  <Keycap combo={sug} {platform} size="sm" />
                                </button>
                              {/each}
                            </div>
                          {/if}
                        </div>
                      {/if}
                    </div>
                  {/each}
                </div>
              </section>
            </div>
          </div>
        {:else}
          <!-- ── 6장: macOS 권한 점검 + 5초 첫 캡처 체험 + 설정 요약 ── -->
          <div class="wiz-grid-ready">
            <section class="wiz-practice-col">
              <header class="wiz-panel-head">
                <span class="wiz-tile-lg" aria-hidden="true"><Icon name="check-circle" size={18} /></span>
                <div class="wiz-panel-titles">
                  <h2 class="wiz-panel-title">{t('onboarding.wiz.s6.title')}</h2>
                  <p class="wiz-panel-sub">{t('onboarding.wiz.s6.sub')}</p>
                </div>
              </header>

              {#if platform === 'macos' && permissions && (!permissions.screen || !permissions.accessibility)}
                <div class="wiz-perm-box">
                  <div class="wiz-perm-title">
                    <Icon name="shield-check" size={14} />
                    <span>{t('onboarding.wiz.s6.permTitle')}</span>
                  </div>
                  <div class="wiz-perm-rows">
                    <div class="wiz-perm-row">
                      <span class="wiz-perm-name">{t('onboarding.wiz.s6.permScreen')}</span>
                      <div class="wiz-perm-actions">
                        <span class="wiz-mini-badge" class:is-ok={permissions.screen}>
                          {permissions.screen ? t('onboarding.wiz.s6.permOk') : t('onboarding.wiz.s6.permOff')}
                        </span>
                        {#if !permissions.screen}
                          <button
                            type="button"
                            class="wiz-btn is-sm ink-focus"
                            onclick={() => void dispatchWizardAction('perm.screen')}
                          >
                            {t('onboarding.wiz.s6.permOpen')}
                          </button>
                          <button
                            type="button"
                            class="wiz-btn is-sm ink-focus"
                            onclick={() => void dispatchWizardAction('wizard.relaunchForPerm', 5)}
                          >
                            {t('onboarding.wiz.s6.permRelaunch')}
                          </button>
                        {/if}
                      </div>
                    </div>
                    <div class="wiz-perm-row">
                      <span class="wiz-perm-name">{t('onboarding.wiz.s6.permAx')}</span>
                      <div class="wiz-perm-actions">
                        <span class="wiz-mini-badge" class:is-ok={permissions.accessibility}>
                          {permissions.accessibility ? t('onboarding.wiz.s6.permOk') : t('onboarding.wiz.s6.permOff')}
                        </span>
                        {#if !permissions.accessibility}
                          <button
                            type="button"
                            class="wiz-btn is-sm ink-focus"
                            onclick={() => void dispatchWizardAction('perm.accessibility')}
                          >
                            {t('onboarding.wiz.s6.permOpen')}
                          </button>
                        {/if}
                      </div>
                    </div>
                  </div>
                </div>
              {/if}

              <div class="wiz-practice-card" data-done={practiceDone}>
                {#if practiceDone}
                  <div class="wiz-done-visual" aria-hidden="true">
                    <svg class="wiz-check-svg" viewBox="0 0 36 36" fill="none">
                      <circle class="wiz-check-ring" cx="18" cy="18" r="16" stroke="currentColor" stroke-width="2" />
                      <path
                        class="wiz-check-path"
                        d="M11 18.5L15.8 23L25 13.5"
                        stroke="currentColor"
                        stroke-width="2.4"
                        stroke-linecap="round"
                        stroke-linejoin="round"
                      />
                    </svg>
                  </div>
                  <div class="wiz-practice-title">{t('onboarding.wiz.s6.practiceDone')}</div>
                  <p class="wiz-practice-desc">{t('onboarding.wiz.s6.practiceDoneSub')}</p>
                  <button
                    type="button"
                    class="wiz-btn ink-focus"
                    onclick={() => void dispatchWizardAction('capture.region')}
                  >
                    <Icon name="play" size={13} />
                    <span>{t('onboarding.wiz.s6.practiceBtn')}</span>
                  </button>
                {:else}
                  <span class="wiz-practice-badge">{t('onboarding.wiz.s6.practiceBadge')}</span>
                  <div class="wiz-practice-title">{t('onboarding.wiz.s6.practiceTitle')}</div>
                  <p class="wiz-practice-desc">
                    {comboFor('region')
                      ? t('onboarding.wiz.s6.practiceDesc', { key: formatComboReadable(comboFor('region'), platform) })
                      : t('onboarding.wiz.s6.practiceDescNoKey')}
                  </p>
                  <div class="wiz-practice-actions">
                    <button
                      type="button"
                      class="wiz-btn is-primary ink-focus"
                      onclick={() => void dispatchWizardAction('capture.region')}
                    >
                      <Icon name="region" size={14} />
                      <span>{t('onboarding.wiz.s6.practiceBtn')}</span>
                    </button>
                    {#if comboFor('region')}
                      <Keycap combo={comboFor('region')} {platform} />
                    {/if}
                  </div>
                {/if}
              </div>
            </section>

            <section class="wiz-recap-col">
              <div class="wiz-sub-label">{t('onboarding.wiz.s6.recapTitle')}</div>
              <div class="wiz-group">
                {#each recapItems as item (item.id)}
                  <button
                    type="button"
                    class="wiz-recap-row ink-focus"
                    onclick={() => goToStep(item.stepIndex)}
                  >
                    <div class="wiz-recap-copy">
                      <span class="wiz-recap-name">
                        {t(`onboarding.wiz.s6.recap${item.id.charAt(0).toUpperCase()}${item.id.slice(1)}`)}
                      </span>
                      <span class="wiz-recap-val">{recapSummary(item)}</span>
                    </div>
                    <span class="wiz-recap-edit" data-warn={!item.ok}>
                      {t('onboarding.wiz.s6.recapEdit')}
                      <Icon name="arrow-right" size={12} />
                    </span>
                  </button>
                {/each}
              </div>
              <p class="wiz-reopen-hint">{t('onboarding.wiz.s6.reopenHint')}</p>
            </section>
          </div>
        {/if}
      </div>
    {/key}
  </main>

  <!-- 하단 내비게이션 바 -->
  <footer class="wiz-footer">
    <div class="wiz-foot-left">
      {#if step > 0}
        <button type="button" class="wiz-btn ink-focus" onclick={handlePrev}>
          <Icon name="chevron-left" size={14} />
          <span>{t('onboarding.wiz.nav.prev')}</span>
        </button>
      {:else}
        <button type="button" class="wiz-btn is-ghost ink-focus" onclick={handleClose}>
          {t('onboarding.wiz.nav.later')}
        </button>
      {/if}
    </div>

    <div class="wiz-foot-right">
      {#if step < WIZARD_STEP_COUNT - 1}
        <button type="button" class="wiz-btn is-primary ink-focus" onclick={handleNext}>
          <span>{t('onboarding.wiz.nav.next')}</span>
          <Icon name="arrow-right" size={14} />
        </button>
      {:else}
        <button type="button" class="wiz-btn is-ghost ink-focus" onclick={handleOpenSettings}>
          <span>{t('onboarding.wiz.nav.openSettings')}</span>
        </button>
        <button type="button" class="wiz-btn is-primary ink-focus" onclick={handleFinish}>
          <Icon name="check" size={14} />
          <span>{replay ? t('onboarding.wiz.nav.doneReplay') : t('onboarding.wiz.nav.finish')}</span>
        </button>
      {/if}
    </div>
  </footer>
</div>

<ConflictHowtoModal
  bind:open={howtoOpen}
  appName={conflicts.app || ''}
  onOpenShortcuts={() => (howtoOpen = false)}
/>

<style>
  .wiz-shell {
    width: 100%;
    height: 100%;
    display: flex;
    flex-direction: column;
    background: var(--ink-wiz-bg);
    color: var(--ink-text);
    font-family: var(--ink-font-body);
    overflow: hidden;
    user-select: none;
  }

  /* ── 상단 진행 헤더 ── */
  .wiz-header {
    flex: none;
    height: 52px;
    padding: 0 20px;
    display: grid;
    grid-template-columns: 1fr auto 1fr;
    align-items: center;
    gap: 16px;
    border-bottom: 1px solid var(--ink-wiz-line);
    background: var(--ink-wiz-bg);
  }

  .wiz-brand {
    display: inline-flex;
    align-items: center;
    gap: 8px;
    min-width: 0;
  }

  .wiz-brand-icon {
    display: inline-flex;
    flex: none;
    pointer-events: none;
  }

  .wiz-brand-name {
    font-size: calc(13px + var(--ink-font-bump));
    font-weight: 600;
    color: var(--ink-text);
    white-space: nowrap;
    pointer-events: none;
  }

  .wiz-replay-pill {
    padding: 2px 7px;
    border-radius: 999px;
    background: var(--ink-wiz-surface-sub);
    color: var(--ink-sub);
    font-size: 11px;
    font-weight: 600;
    white-space: nowrap;
    pointer-events: none;
  }

  .wiz-rail {
    display: flex;
    align-items: center;
    gap: 6px;
  }

  .wiz-rail-bar {
    width: 30px;
    height: 4px;
    padding: 0;
    border: 0;
    border-radius: 999px;
    background: var(--ink-wiz-line-strong);
    cursor: pointer;
    transition: width 240ms cubic-bezier(0.22, 1, 0.36, 1), background-color 180ms ease;
  }

  .wiz-rail-bar[data-state='done'] {
    background: var(--ink-text-2);
  }

  .wiz-rail-bar[data-state='active'] {
    width: 44px;
    background: var(--ink-accent);
  }

  .wiz-head-right {
    justify-self: end;
    display: inline-flex;
    align-items: center;
    gap: 10px;
  }

  .wiz-step-counter {
    font-size: 12px;
    font-weight: 500;
    color: var(--ink-sub);
  }

  .wiz-close-btn {
    width: 28px;
    height: 28px;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    border: 1px solid var(--ink-wiz-line);
    border-radius: var(--ink-r-btn);
    background: var(--ink-wiz-surface);
    color: var(--ink-sub);
    cursor: pointer;
    transition: background-color 120ms ease, color 120ms ease;
  }

  .wiz-close-btn:hover {
    background: var(--ink-hover);
    color: var(--ink-text);
  }

  /* ── 중앙 스테이지 & GPU 방향 전환 ── */
  .wiz-stage {
    flex: 1 1 auto;
    min-height: 0;
    padding: 20px 26px 16px;
    overflow: hidden;
    display: flex;
  }

  .wiz-slide {
    width: 100%;
    height: 100%;
    min-height: 0;
    animation: wiz-enter-next 220ms cubic-bezier(0.22, 1, 0.36, 1) both;
  }

  .wiz-slide[data-dir='prev'] {
    animation-name: wiz-enter-prev;
  }

  @keyframes wiz-enter-next {
    from {
      opacity: 0;
      transform: translate3d(16px, 0, 0);
    }
    to {
      opacity: 1;
      transform: translate3d(0, 0, 0);
    }
  }

  @keyframes wiz-enter-prev {
    from {
      opacity: 0;
      transform: translate3d(-16px, 0, 0);
    }
    to {
      opacity: 1;
      transform: translate3d(0, 0, 0);
    }
  }

  /* ── 2컬럼 그리드 변형 ── */
  .wiz-grid-welcome {
    height: 100%;
    min-height: 0;
    display: grid;
    grid-template-columns: minmax(0, 1.08fr) minmax(0, 0.92fr);
    gap: 28px;
    align-items: center;
  }

  .wiz-grid-feature {
    height: 100%;
    min-height: 0;
    display: grid;
    grid-template-columns: minmax(0, 1.18fr) minmax(0, 0.88fr);
    gap: 24px;
    align-items: stretch;
  }

  .wiz-grid-ready {
    height: 100%;
    min-height: 0;
    display: grid;
    grid-template-columns: minmax(0, 1.06fr) minmax(0, 0.94fr);
    gap: 24px;
    align-items: stretch;
  }

  /* ── 카드 1 히어로 ── */
  .wiz-hero-col {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    padding: 4px 4px;
  }

  .wiz-hero-mark {
    margin-bottom: 12px;
  }

  .wiz-hero-title {
    margin: 0;
    font-family: var(--ink-font-display);
    font-size: calc(28px + var(--ink-font-bump));
    font-weight: 600;
    line-height: 1.2;
    letter-spacing: -0.02em;
    color: var(--ink-text);
  }

  .wiz-hero-sub {
    margin: 8px 0 0;
    font-size: calc(14px + var(--ink-font-bump));
    line-height: 1.5;
    color: var(--ink-sub);
  }

  .wiz-maker-wrap {
    margin-top: 10px;
  }

  .wiz-pillar-list {
    margin-top: 22px;
    width: 100%;
    display: flex;
    flex-direction: column;
    gap: 12px;
  }

  .wiz-pillar-row {
    display: flex;
    align-items: center;
    gap: 12px;
  }

  .wiz-tile {
    flex: none;
    width: 34px;
    height: 34px;
    border-radius: 10px;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    background: var(--ink-wiz-tile-bg);
    box-shadow: inset 0 0 0 1px var(--ink-wiz-tile-ring);
    color: var(--ink-accent-icon);
  }

  .wiz-tile-lg {
    flex: none;
    width: 36px;
    height: 36px;
    border-radius: 10px;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    background: var(--ink-wiz-tile-bg);
    box-shadow: inset 0 0 0 1px var(--ink-wiz-tile-ring);
    color: var(--ink-accent-icon);
  }

  .wiz-pillar-copy {
    min-width: 0;
  }

  .wiz-pillar-title {
    font-size: calc(13.5px + var(--ink-font-bump));
    font-weight: 600;
    color: var(--ink-text);
    line-height: 1.3;
  }

  .wiz-pillar-desc {
    margin-top: 2px;
    font-size: calc(12px + var(--ink-font-bump));
    color: var(--ink-sub);
    line-height: 1.35;
  }

  /* ── 좌측 실사진 무대 ── */
  .wiz-media-col {
    min-height: 0;
    display: flex;
    flex-direction: column;
    justify-content: center;
    gap: 12px;
  }

  .wiz-media-card {
    border-radius: 16px;
    background: var(--ink-wiz-surface);
    border: 1px solid var(--ink-wiz-line);
    box-shadow: var(--ink-wiz-stage-shadow);
    padding: 12px;
    display: flex;
    flex-direction: column;
    gap: 10px;
  }

  .wiz-media-head {
    display: flex;
    align-items: center;
    justify-content: center;
  }

  .wiz-photo-frame {
    position: relative;
    width: 100%;
    aspect-ratio: 16 / 9;
    border-radius: 10px;
    overflow: hidden;
    background: var(--ink-wiz-surface-sub);
    border: 1px solid var(--ink-wiz-line);
  }

  .wiz-photo {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    object-fit: cover;
    opacity: 0;
    transform: scale(1.015);
    transition: opacity 320ms ease, transform 360ms cubic-bezier(0.22, 1, 0.36, 1);
    pointer-events: none;
  }

  .wiz-photo[data-active='true'] {
    opacity: 1;
    transform: scale(1);
  }

  .wiz-photo-scrim {
    position: absolute;
    inset: 0;
    background: var(--ink-wiz-photo-scrim);
    pointer-events: none;
  }

  .wiz-photo-caption {
    position: absolute;
    left: 10px;
    right: 10px;
    bottom: 10px;
    padding: 6px 10px;
    border-radius: 8px;
    background: var(--ink-wiz-caption-bg);
    color: var(--ink-wiz-caption-fg);
    font-size: calc(12px + var(--ink-font-bump));
    font-weight: 500;
    line-height: 1.35;
    box-shadow: var(--ink-wiz-stage-shadow);
  }

  .wiz-keyrail {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 10px 18px;
    padding: 4px 4px;
  }

  .wiz-keyitem {
    display: inline-flex;
    align-items: center;
    gap: 7px;
  }

  .wiz-keyitem-label {
    font-size: calc(12px + var(--ink-font-bump));
    font-weight: 500;
    color: var(--ink-sub);
  }

  /* ── 우측 단일 설정 패널 (flex-shrink: 0 규약 준수) ── */
  .wiz-panel {
    min-height: 0;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    justify-content: center;
    gap: 14px;
    padding-right: 2px;
  }

  .wiz-panel > * {
    flex: none;
  }

  .wiz-panel-head {
    display: flex;
    align-items: flex-start;
    gap: 12px;
  }

  .wiz-panel-head.is-wide {
    align-items: center;
  }

  .wiz-panel-titles {
    flex: 1 1 auto;
    min-width: 0;
  }

  .wiz-panel-title {
    margin: 0;
    font-family: var(--ink-font-display);
    font-size: calc(19px + var(--ink-font-bump));
    font-weight: 600;
    line-height: 1.25;
    letter-spacing: -0.015em;
    color: var(--ink-text);
  }

  .wiz-panel-sub {
    margin: 3px 0 0;
    font-size: calc(12.5px + var(--ink-font-bump));
    line-height: 1.4;
    color: var(--ink-sub);
  }

  .wiz-group {
    border-radius: 14px;
    background: var(--ink-wiz-surface);
    border: 1px solid var(--ink-wiz-line);
    overflow: hidden;
  }

  .wiz-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    padding: 11px 14px;
    border-bottom: 1px solid var(--ink-wiz-line);
  }

  .wiz-row:last-child {
    border-bottom: 0;
  }

  .wiz-row.is-col {
    flex-direction: column;
    align-items: stretch;
    gap: 8px;
  }

  .wiz-row-copy {
    display: flex;
    flex-direction: column;
    gap: 2px;
    min-width: 0;
  }

  .wiz-row-label {
    font-size: calc(13px + var(--ink-font-bump));
    font-weight: 600;
    color: var(--ink-text);
    line-height: 1.3;
  }

  .wiz-row-sub {
    font-size: calc(11.5px + var(--ink-font-bump));
    color: var(--ink-sub);
    line-height: 1.35;
  }

  /* ── 칠판 / 타이머 / 핀 칩 그리드 ── */
  .wiz-board-grid {
    display: grid;
    grid-template-columns: repeat(5, minmax(0, 1fr));
    gap: 6px;
  }

  .wiz-timer-grid {
    display: grid;
    grid-template-columns: repeat(4, minmax(0, 1fr));
    gap: 7px;
  }

  .wiz-thumb-choice {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 4px;
    padding: 5px 4px 6px;
    border-radius: 10px;
    border: 1px solid var(--ink-wiz-line);
    background: var(--ink-wiz-bg);
    color: var(--ink-text-2);
    font-family: inherit;
    cursor: pointer;
    transition: border-color 120ms ease, background-color 120ms ease;
  }

  .wiz-thumb-choice:hover {
    border-color: var(--ink-wiz-line-strong);
  }

  .wiz-thumb-choice[data-selected='true'] {
    background: var(--ink-wiz-accent-soft);
    border-color: var(--ink-wiz-accent-ring);
    color: var(--ink-text);
  }

  .wiz-board-thumb {
    width: 100%;
    height: 30px;
    border-radius: 6px;
    object-fit: cover;
    border: 1px solid var(--ink-wiz-line);
  }

  .wiz-timer-thumb {
    width: 38px;
    height: 30px;
    object-fit: contain;
  }

  .wiz-thumb-name {
    font-size: 11px;
    font-weight: 600;
    line-height: 1.2;
    text-align: center;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
    max-width: 100%;
  }

  .wiz-pin-grid {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 6px;
  }

  .wiz-pin-chip {
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 6px 8px;
    border-radius: 9px;
    border: 1px solid var(--ink-wiz-line);
    background: var(--ink-wiz-bg);
    color: var(--ink-text-2);
    font-family: inherit;
    font-size: 11.5px;
    font-weight: 500;
    cursor: pointer;
    min-width: 0;
    transition: border-color 120ms ease, background-color 120ms ease;
  }

  .wiz-pin-chip:hover {
    border-color: var(--ink-wiz-line-strong);
  }

  .wiz-pin-chip[data-selected='true'] {
    background: var(--ink-wiz-accent-soft);
    border-color: var(--ink-wiz-accent-ring);
    color: var(--ink-text);
    font-weight: 600;
  }

  .wiz-pin-swatch {
    flex: none;
    width: 16px;
    height: 16px;
    border-radius: 5px;
    border: 1px solid var(--ink-wiz-line);
    display: inline-flex;
    align-items: center;
    justify-content: center;
  }

  .wiz-pin-dot {
    width: 6px;
    height: 6px;
    border-radius: 50%;
  }

  .wiz-pin-name {
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .wiz-dur-pills {
    display: flex;
    align-items: center;
    gap: 5px;
  }

  .wiz-dur-pill {
    height: 26px;
    padding: 0 9px;
    border-radius: 7px;
    border: 1px solid var(--ink-wiz-line);
    background: var(--ink-wiz-bg);
    color: var(--ink-text-2);
    font-family: inherit;
    font-size: 12px;
    font-weight: 600;
    cursor: pointer;
  }

  .wiz-dur-pill[data-selected='true'] {
    background: var(--ink-invert);
    border-color: var(--ink-invert);
    color: var(--ink-on-invert);
  }

  /* ── 카드 5: 단축키 ── */
  .wiz-shortcuts-wrap {
    height: 100%;
    min-height: 0;
    display: flex;
    flex-direction: column;
    gap: 14px;
  }

  .wiz-status-pill {
    flex: none;
    display: inline-flex;
    align-items: center;
    gap: 6px;
    height: 28px;
    padding: 0 11px;
    border-radius: 999px;
    background: var(--ink-wiz-ok-soft);
    border: 1px solid var(--ink-wiz-ok-ring);
    color: var(--ink-ok);
    font-size: 12px;
    font-weight: 600;
  }

  .wiz-status-pill[data-tone='warn'] {
    background: var(--ink-wiz-accent-soft);
    border-color: var(--ink-wiz-accent-ring);
    color: var(--ink-accent-text);
  }

  .wiz-pill-link {
    border: 0;
    background: transparent;
    color: inherit;
    font-family: inherit;
    font-size: 11.5px;
    font-weight: 700;
    text-decoration: underline;
    cursor: pointer;
    padding: 0 2px;
  }

  .wiz-grid-shortcuts {
    flex: 1 1 auto;
    min-height: 0;
    display: grid;
    grid-template-columns: minmax(0, 0.88fr) minmax(0, 1.12fr);
    gap: 20px;
    align-items: start;
  }

  .wiz-preset-col,
  .wiz-slot-col {
    min-height: 0;
    max-height: 100%;
    display: flex;
    flex-direction: column;
    gap: 8px;
  }

  .wiz-slot-head {
    display: flex;
    align-items: baseline;
    justify-content: space-between;
    gap: 8px;
  }

  .wiz-sub-label {
    font-size: 12px;
    font-weight: 600;
    color: var(--ink-sub);
  }

  .wiz-slot-hint {
    font-size: 11px;
    color: var(--ink-muted);
  }

  .wiz-preset-row {
    width: 100%;
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    padding: 12px 14px;
    border: 0;
    border-bottom: 1px solid var(--ink-wiz-line);
    background: transparent;
    color: var(--ink-text);
    font-family: inherit;
    text-align: left;
    cursor: pointer;
    transition: background-color 120ms ease;
  }

  .wiz-preset-row:last-child {
    border-bottom: 0;
  }

  .wiz-preset-row:hover:not(:disabled) {
    background: var(--ink-hover);
  }

  .wiz-preset-row[data-active='true'] {
    background: var(--ink-wiz-accent-soft);
  }

  .wiz-preset-copy {
    display: flex;
    flex-direction: column;
    gap: 3px;
    min-width: 0;
  }

  .wiz-preset-name-line {
    display: flex;
    align-items: center;
    gap: 6px;
  }

  .wiz-preset-name {
    font-size: calc(13.5px + var(--ink-font-bump));
    font-weight: 600;
    color: var(--ink-text);
  }

  .wiz-preset-desc {
    font-size: calc(12px + var(--ink-font-bump));
    color: var(--ink-sub);
    line-height: 1.35;
  }

  .wiz-mini-badge {
    padding: 1px 6px;
    border-radius: 999px;
    background: var(--ink-wiz-surface-sub);
    color: var(--ink-sub);
    font-size: 10.5px;
    font-weight: 600;
    white-space: nowrap;
  }

  .wiz-mini-badge.is-ok {
    background: var(--ink-wiz-ok-soft);
    color: var(--ink-ok);
  }

  .wiz-radio-dot {
    flex: none;
    width: 16px;
    height: 16px;
    border-radius: 50%;
    border: 1.5px solid var(--ink-wiz-line-strong);
    background: var(--ink-wiz-surface);
  }

  .wiz-radio-dot[data-checked='true'] {
    border-color: var(--ink-accent);
    box-shadow: inset 0 0 0 4px var(--ink-accent);
  }

  .wiz-undo-preset {
    align-self: flex-start;
  }

  .wiz-slot-group {
    overflow-y: auto;
  }

  .wiz-slot-item {
    border-bottom: 1px solid var(--ink-wiz-line);
  }

  .wiz-slot-item:last-child {
    border-bottom: 0;
  }

  .wiz-slot-btn {
    width: 100%;
    height: 41px;
    padding: 0 14px;
    border: 0;
    background: transparent;
    color: var(--ink-text);
    font-family: inherit;
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    cursor: pointer;
    transition: background-color 110ms ease;
  }

  .wiz-slot-btn:hover:not(:disabled) {
    background: var(--ink-hover);
  }

  .wiz-slot-item[data-recording='true'] .wiz-slot-btn {
    background: var(--ink-wiz-accent-soft);
  }

  .wiz-slot-label {
    font-size: calc(13px + var(--ink-font-bump));
    font-weight: 500;
  }

  .wiz-rec-pill {
    padding: 3px 9px;
    border-radius: 6px;
    background: var(--ink-accent);
    color: var(--ink-on-accent);
    font-size: 11.5px;
    font-weight: 600;
  }

  .wiz-unset-pill {
    font-size: 11.5px;
    color: var(--ink-muted);
  }

  .wiz-slot-fb {
    padding: 0 14px 9px;
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  .wiz-slot-err {
    font-size: 11.5px;
    color: var(--ink-danger-text);
  }

  .wiz-suggest-chips {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }

  .wiz-suggest-btn {
    border: 0;
    background: transparent;
    padding: 0;
    cursor: pointer;
  }

  .is-shake {
    animation: ink-shake 220ms ease;
  }

  /* ── 카드 6: 체험 · 권한 · 요약 ── */
  .wiz-practice-col,
  .wiz-recap-col {
    min-height: 0;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    justify-content: center;
    gap: 12px;
  }

  .wiz-practice-col > *,
  .wiz-recap-col > * {
    flex: none;
  }

  .wiz-perm-box {
    border-radius: 13px;
    background: var(--ink-wiz-surface);
    border: 1px solid var(--ink-wiz-accent-ring);
    padding: 11px 13px;
    display: flex;
    flex-direction: column;
    gap: 8px;
  }

  .wiz-perm-title {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    font-size: 12.5px;
    font-weight: 600;
    color: var(--ink-accent-text);
  }

  .wiz-perm-rows {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  .wiz-perm-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
  }

  .wiz-perm-name {
    font-size: 12.5px;
    font-weight: 500;
    color: var(--ink-text);
  }

  .wiz-perm-actions {
    display: inline-flex;
    align-items: center;
    gap: 6px;
  }

  .wiz-practice-card {
    border-radius: 16px;
    background: var(--ink-wiz-surface);
    border: 1px solid var(--ink-wiz-line);
    box-shadow: var(--ink-wiz-stage-shadow);
    padding: 22px 20px;
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 10px;
  }

  .wiz-practice-card[data-done='true'] {
    border-color: var(--ink-wiz-ok-ring);
    background: var(--ink-wiz-surface);
  }

  .wiz-practice-badge {
    padding: 2px 8px;
    border-radius: 999px;
    background: var(--ink-wiz-accent-soft);
    color: var(--ink-accent-text);
    font-size: 11px;
    font-weight: 700;
  }

  .wiz-practice-title {
    font-family: var(--ink-font-display);
    font-size: calc(17px + var(--ink-font-bump));
    font-weight: 600;
    color: var(--ink-text);
    line-height: 1.3;
  }

  .wiz-practice-desc {
    margin: 0;
    font-size: calc(13px + var(--ink-font-bump));
    color: var(--ink-sub);
    line-height: 1.45;
  }

  .wiz-practice-actions {
    margin-top: 4px;
    display: flex;
    align-items: center;
    gap: 10px;
  }

  .wiz-done-visual {
    color: var(--ink-ok);
    width: 36px;
    height: 36px;
  }

  .wiz-check-svg {
    width: 36px;
    height: 36px;
  }

  .wiz-check-path {
    stroke-dasharray: 24;
    stroke-dashoffset: 0;
    animation: wiz-check-draw 380ms cubic-bezier(0.22, 1, 0.36, 1) both;
  }

  @keyframes wiz-check-draw {
    from {
      stroke-dashoffset: 24;
    }
    to {
      stroke-dashoffset: 0;
    }
  }

  .wiz-recap-row {
    width: 100%;
    padding: 11px 14px;
    border: 0;
    border-bottom: 1px solid var(--ink-wiz-line);
    background: transparent;
    color: var(--ink-text);
    font-family: inherit;
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    text-align: left;
    cursor: pointer;
    transition: background-color 110ms ease;
  }

  .wiz-recap-row:last-child {
    border-bottom: 0;
  }

  .wiz-recap-row:hover {
    background: var(--ink-hover);
  }

  .wiz-recap-copy {
    display: flex;
    flex-direction: column;
    gap: 2px;
    min-width: 0;
  }

  .wiz-recap-name {
    font-size: calc(13px + var(--ink-font-bump));
    font-weight: 600;
    color: var(--ink-text);
  }

  .wiz-recap-val {
    font-size: calc(12px + var(--ink-font-bump));
    color: var(--ink-sub);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .wiz-recap-edit {
    flex: none;
    display: inline-flex;
    align-items: center;
    gap: 4px;
    font-size: 11.5px;
    font-weight: 600;
    color: var(--ink-sub);
  }

  .wiz-recap-edit[data-warn='true'] {
    color: var(--ink-accent-text);
  }

  .wiz-reopen-hint {
    margin: 2px 2px 0;
    font-size: 11.5px;
    color: var(--ink-muted);
    line-height: 1.4;
  }

  /* ── 하단 내비게이션 바 ── */
  .wiz-footer {
    flex: none;
    height: 60px;
    padding: 0 24px;
    border-top: 1px solid var(--ink-wiz-line);
    background: var(--ink-wiz-bg);
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
  }

  .wiz-foot-left,
  .wiz-foot-right {
    display: flex;
    align-items: center;
    gap: 8px;
  }

  .wiz-btn {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: 6px;
    height: 32px;
    padding: 0 14px;
    border-radius: var(--ink-r-btn);
    border: 1px solid var(--ink-btn-border);
    background: var(--ink-btn-sec-bg);
    box-shadow: var(--ink-btn-sec-shadow);
    color: var(--ink-text);
    font-family: inherit;
    font-size: var(--ink-fs-xs);
    font-weight: 600;
    white-space: nowrap;
    cursor: pointer;
    flex: none;
    transition:
      background-color 120ms ease,
      border-color 120ms ease,
      color 120ms ease,
      opacity 120ms ease;
  }

  .wiz-btn:hover:not(:disabled) {
    background: var(--ink-hover);
  }

  .wiz-btn:active:not(:disabled) {
    opacity: 0.85;
  }

  .wiz-btn:disabled {
    opacity: 0.45;
    cursor: not-allowed;
  }

  .wiz-btn.is-sm {
    height: 26px;
    padding: 0 10px;
    font-size: 11.5px;
  }

  .wiz-btn.is-primary {
    background: var(--ink-invert);
    color: var(--ink-on-invert);
    border-color: var(--ink-invert);
    box-shadow: none;
  }

  .wiz-btn.is-primary:hover:not(:disabled) {
    background: var(--ink-invert);
    opacity: 0.9;
  }

  .wiz-btn.is-ghost {
    border-color: transparent;
    background: transparent;
    box-shadow: none;
    color: var(--ink-sub);
  }

  .wiz-btn.is-ghost:hover:not(:disabled) {
    background: var(--ink-hover);
    color: var(--ink-text);
  }

  @media (prefers-reduced-motion: reduce) {
    .wiz-slide,
    .wiz-photo,
    .wiz-rail-bar,
    .wiz-check-path,
    .is-shake {
      animation: none !important;
      transition: none !important;
    }
  }

  /* 작은 화면(1366×768@125% · 1280×720@150% · 1280×800@200%)에서는 본문을 스크롤하고 하단 버튼을 항상 노출한다. */
  @media (max-height: 580px), (max-width: 820px) {
    .wiz-header {
      height: 44px;
      padding: 0 14px;
      gap: 10px;
    }

    .wiz-stage {
      padding: 12px 16px;
      overflow-y: auto;
      overflow-x: hidden;
    }

    .wiz-slide {
      height: auto;
      min-height: 100%;
    }

    .wiz-grid-welcome,
    .wiz-grid-feature,
    .wiz-grid-ready,
    .wiz-grid-shortcuts {
      height: auto;
      gap: 16px;
      align-items: start;
    }

    .wiz-shortcuts-wrap {
      height: auto;
    }

    .wiz-panel,
    .wiz-practice-col,
    .wiz-recap-col {
      justify-content: flex-start;
      overflow-y: visible;
    }

    .wiz-footer {
      height: 48px;
      padding: 0 16px;
    }
  }

  @media (max-width: 720px) {
    .wiz-grid-welcome,
    .wiz-grid-feature,
    .wiz-grid-ready,
    .wiz-grid-shortcuts {
      grid-template-columns: 1fr;
    }

    .wiz-panel-head.is-wide {
      flex-wrap: wrap;
    }
  }
</style>
