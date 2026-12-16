<script>
  import { onMount, untrack } from 'svelte';
  import { getCurrentWindow, PhysicalSize } from '@tauri-apps/api/window';
  import { listenOnCurrentWindow as listen } from '@screen-ink/client/tauri';
  import { applyTextScale, applyTheme, watchSystemTheme } from '@screen-ink/ui/models/theme.js';
  import { fireAndLog, logUiError } from '@screen-ink/ui/models/safeCall.js';
  import { locale, syncLang, t } from '@screen-ink/ui/i18n/index.svelte.js';

  /** @type {((o: any) => any) | null} */
  let computePopoverFitFn = null;
  let trayWidthNormal = 236;
  let trayWidthLarge = 256;
  /** @type {() => void} */
  let refitPopover = () => {};

  const VIEW_LOADERS = {
    popover: () => import('@screen-ink/ui/screens/TrayPopoverScreen.svelte'),
    island: () => import('@screen-ink/ui/screens/IslandHost.svelte'),
    'capture-toast': () => import('@screen-ink/ui/screens/CaptureToastHost.svelte'),
    pin: () => import('@screen-ink/ui/screens/PinView.svelte'),
    'pin-toolbar': () => import('@screen-ink/ui/screens/PinToolbarWindow.svelte'),
    'zoom-hud': () => import('@screen-ink/ui/screens/ZoomHud.svelte'),
    recframe: () => import('@screen-ink/ui/screens/RecordFrame.svelte'),
    update: () => import('@screen-ink/ui/screens/UpdateFloatingWindow.svelte'),
    wizard: () => import('@screen-ink/ui/screens/OnboardingWizard.svelte'),
    timer: () => import('@screen-ink/ui/screens/TimerWindow.svelte'),
    clipboard: () => import('@screen-ink/ui/screens/ClipboardVaultWindow.svelte'),
    settings: () => import('@screen-ink/ui/screens/SettingsWindow.svelte'),
  };
  /** 주 모니터 오버레이 WebGL2 컨텍스트 유휴 예열 지연(ms). 칠판 대형 비트맵은 실제 진입 시에만 디코딩한다. */
  const PRIMARY_PREWARM_DELAY_MS = 5000;
  /** 판서·칠판 오버레이가 닫힌 뒤 재진입이 없을 때 디코딩된 칠판 비트맵을 해제하는 유휴 시한(ms). */
  const BOARD_ASSET_IDLE_RELEASE_MS = 60_000;
  const loadCaptureOverlay = () => import('@screen-ink/ui/screens/CaptureOverlay.svelte');
  const loadDrawOverlay = () => import('@screen-ink/ui/screens/DrawOverlay.svelte');

  /** @type {{ client: import('@screen-ink/client').InkClient, view: 'popover'|'settings'|'wizard'|'island'|'capture-toast'|'overlay'|'pin'|'pin-toolbar'|'zoom-hud'|'recframe'|'update'|'timer'|'clipboard', standby?: boolean, firstRun?: boolean, initialTab?: string, wizardStep?: number|null, wizardReplay?: boolean, monitorId?: number, primary?: boolean, pinId?: number, timerId?: number }} */
  let { client, view, standby = false, firstRun = false, initialTab = undefined, wizardStep = null, wizardReplay = false, monitorId = 0, primary = undefined, pinId = 0, timerId = 1 } = $props();

  /** @returns {'windows' | 'macos' | undefined} */
  function detectInitialPlatform() {
    if (typeof window !== 'undefined') {
      const q = new URLSearchParams(window.location.search).get('platform');
      if (q === 'macos' || q === 'windows') return q;
    }
    if (typeof navigator !== 'undefined') {
      const p = `${navigator.platform ?? ''} ${navigator.userAgent ?? ''}`.toLowerCase();
      if (p.includes('mac')) return 'macos';
      if (p.includes('win')) return 'windows';
    }
    return undefined;
  }

  let pref = $state('system');
  let textScale = $state('normal');
  let platform = $state(/** @type {'windows'|'macos'|undefined} */ (detectInitialPlatform()));
  let standbyPinActivated = $state(false);
  /** @type {{ forPinId: number, id: number } | null} */
  let activatedPinOverride = $state(null);
  let pinActivated = $derived(view !== 'pin' || !standby || standbyPinActivated);
  let activePinId = $derived(activatedPinOverride && activatedPinOverride.forPinId === pinId ? activatedPinOverride.id : pinId);
  let systemDark = $state(typeof window !== 'undefined' && window.matchMedia?.('(prefers-color-scheme: dark)').matches);
  let shell = $state(null);
  let activeWizardStep = $state(untrack(() => wizardStep));
  let activeWizardReplay = $state(untrack(() => wizardReplay));
  let activeWizardReplayNonce = $state(0);
  let settingsMaximized = $state(false);
  // 오버레이 창: 지금 모드와 마지막 판서 세션 — 판서면 그 모니터 창만 DrawOverlay, 아니면 CaptureOverlay(창 재사용, A §2.5)
  /** @type {import('@screen-ink/client').Mode} */
  let mode = $state({ mode: 'idle' });
  /** @type {import('@screen-ink/client').DrawSession | null} */
  let drawSession = $state(null);
  let drawHere = $derived(
    view === 'overlay' && mode.mode === 'draw' && drawSession && drawSession.session === mode.session && drawSession.monitor.id === monitorId
      ? drawSession
      : null,
  );

  /** @type {any} */
  let ViewComponent = $state.raw(null);
  /** @type {any} */
  let CaptureOverlayComp = $state.raw(null);
  /** @type {any} */
  let DrawOverlayComp = $state.raw(null);

  function isPrimaryOverlayMonitor() {
    if (typeof primary === 'boolean') return primary;
    if (typeof window !== 'undefined') {
      const q = new URLSearchParams(window.location.search).get('primary');
      if (q === '1' || q === 'true') return true;
      if (q === '0' || q === 'false') return false;
    }
    return monitorId === 0;
  }

  /**
   * 화면 동적 청크 로드 — 첫 실패 시 진단 로그를 남기고 200ms 뒤 1회 재시도한다.
   * @template T
   * @param {() => Promise<{ default: T }>} loader
   * @param {string} label
   * @param {() => boolean} isAlive
   * @param {(mod: T) => void} onLoaded
   */
  function loadChunkWithRetry(loader, label, isAlive, onLoaded) {
    let retryTimer = /** @type {ReturnType<typeof setTimeout> | null} */ (null);
    loader()
      .then((m) => {
        if (isAlive() && m?.default) onLoaded(m.default);
      })
      .catch((err) => {
        logUiError(client, `${label}.load`, err);
        if (!isAlive()) return;
        retryTimer = setTimeout(() => {
          retryTimer = null;
          if (!isAlive()) return;
          loader()
            .then((m) => {
              if (isAlive() && m?.default) onLoaded(m.default);
            })
            .catch((retryErr) => {
              logUiError(client, `${label}.retry`, retryErr);
            });
        }, 200);
      });
    return () => {
      if (retryTimer !== null) {
        clearTimeout(retryTimer);
        retryTimer = null;
      }
    };
  }

  $effect(() => {
    const v = view;
    let alive = true;
    /** @type {Array<() => void>} */
    const cleanups = [];
    if (v === 'overlay') {
      ViewComponent = null;
      if (!CaptureOverlayComp) {
        cleanups.push(
          loadChunkWithRetry(loadCaptureOverlay, 'app.captureOverlay', () => alive, (comp) => {
            CaptureOverlayComp = comp;
          }),
        );
      }
      if (!DrawOverlayComp) {
        const prefetchDraw = () => {
          if (!alive || DrawOverlayComp) return;
          cleanups.push(
            loadChunkWithRetry(loadDrawOverlay, 'app.drawOverlayPrefetch', () => alive, (comp) => {
              DrawOverlayComp = comp;
            }),
          );
        };
        if (typeof requestIdleCallback === 'function') {
          const id = requestIdleCallback(prefetchDraw, { timeout: 400 });
          cleanups.push(() => cancelIdleCallback(id));
        } else {
          const tId = setTimeout(prefetchDraw, 120);
          cleanups.push(() => clearTimeout(tId));
        }
      }
      // 주 모니터 오버레이만 유휴 뒤 WebGL2 컨텍스트를 예열한다. 칠판 대형 비트맵은 실제 칠판 진입 시 로드하고 유휴 시 해제한다.
      // 주 모니터 여부는 Rust가 플랫폼 판정으로 ?primary=로 넘긴다(Windows id는 x좌표 순이라 0번 ≠ 주 모니터).
      if (isPrimaryOverlayMonitor()) {
        let idlePrewarmId = 0;
        const prewarm = () => {
          if (!alive) return;
          const runPrewarm = () => {
            if (!alive) return;
            void import('@screen-ink/ui/ink/webglBg.js')
              .then((webglMod) => {
                if (!alive) return;
                webglMod?.prewarmWebglBg();
              })
              .catch((err) => logUiError(client, 'app.prewarm', err));
          };
          if (typeof requestIdleCallback === 'function') {
            idlePrewarmId = requestIdleCallback(runPrewarm, { timeout: 1000 });
          } else {
            runPrewarm();
          }
        };
        const prewarmTimer = setTimeout(prewarm, PRIMARY_PREWARM_DELAY_MS);
        cleanups.push(() => {
          clearTimeout(prewarmTimer);
          if (idlePrewarmId && typeof cancelIdleCallback === 'function') cancelIdleCallback(idlePrewarmId);
        });
      }
      return () => {
        alive = false;
        for (const fn of cleanups) fn();
      };
    }
    const loader = VIEW_LOADERS[/** @type {keyof typeof VIEW_LOADERS} */ (v)] ?? VIEW_LOADERS.settings;
    cleanups.push(
      loadChunkWithRetry(loader, `app.view:${v}`, () => alive, (comp) => {
        ViewComponent = comp;
      }),
    );
    return () => {
      alive = false;
      for (const fn of cleanups) fn();
    };
  });

  let hadDrawOverlaySession = false;
  $effect(() => {
    if (view !== 'overlay') return;
    if (drawHere) {
      hadDrawOverlaySession = true;
      return;
    }
    if (!hadDrawOverlaySession) return;
    let cancelled = false;
    const timer = setTimeout(() => {
      hadDrawOverlaySession = false;
      void import('@screen-ink/ui/ink/boardSurface.js')
        .then((boardMod) => {
          // 모듈을 불러오는 사이 판서·칠판이 다시 열렸으면 쓰고 있는 자산을 풀지 않는다
          if (!cancelled && !drawHere) boardMod.releaseDecodedBoardAssets();
        })
        .catch((err) => logUiError(client, 'app.releaseBoardAssets', err));
    }, BOARD_ASSET_IDLE_RELEASE_MS);
    return () => {
      cancelled = true;
      clearTimeout(timer);
    };
  });

  $effect(() => {
    if (drawHere && !DrawOverlayComp) {
      let alive = true;
      const cancel = loadChunkWithRetry(loadDrawOverlay, 'app.drawOverlay', () => alive, (comp) => {
        DrawOverlayComp = comp;
      });
      return () => {
        alive = false;
        cancel();
      };
    }
  });

  $effect(() => {
    // 언어·OS는 모든 창(8개)이 여기서 맞춘다(R2-I18N-2 — 바꾸면 다시 시작 없이 바로)
    let alive = true;
    let stateReceived = false;
    let modeReceived = false;
    const off = client.subscribe((e) => {
      if (e.type === 'state') {
        stateReceived = true;
        modeReceived = true;
        pref = e.state.theme;
        textScale = e.state.settings?.['general.textScale'] ?? 'normal';
        if (e.state.platform) platform = e.state.platform;
        syncLang(e.state);
        if (e.state.mode) mode = e.state.mode;
      } else if (e.type === 'draw') {
        // 세션이 상태보다 먼저 온다 — 오버레이 창은 무거운 전체 state 브로드캐스트를 기다리지 않고 즉시 판서 화면으로 전환한다
        drawSession = e.draw;
        if (view === 'overlay' && e.draw) {
          modeReceived = true;
          mode = {
            mode: 'draw',
            session: e.draw.session,
            board: Boolean(e.draw.board),
            monitorId: e.draw.monitor?.id ?? 0,
            startedMs: 0,
            zoomLinked: Boolean(e.draw.zoomLinked),
          };
        }
      }
    });
    client
      .getState()
      .then((s) => {
        if (!alive || !s) return;
        if (!stateReceived) {
          pref = s.theme;
          textScale = s.settings?.['general.textScale'] ?? 'normal';
          if (s.platform) platform = s.platform;
          syncLang(s);
        }
        if (!modeReceived && s.mode) mode = s.mode;
      })
      .catch(() => {});
    const unwatch = watchSystemTheme((dark) => (systemDark = dark));
    return () => {
      alive = false;
      off();
      unwatch();
    };
  });

  $effect(() => {
    applyTheme(document.documentElement, pref, systemDark);
  });

  $effect(() => {
    if (view === 'settings' || view === 'wizard' || view === 'popover') {
      applyTextScale(document.documentElement, textScale);
      if (view === 'popover') refitPopover();
    } else {
      applyTextScale(document.documentElement, 'normal');
    }
  });

  $effect(() => {
    void locale.lang;
    if (typeof document !== 'undefined') {
      document.title =
        view === 'settings'
          ? t('settings.title')
          : view === 'wizard'
            ? t('plugin.window.wizard')
            : view === 'update'
              ? t('plugin.window.update')
              : view === 'timer'
                ? t('plugin.window.timer')
                : t('common.appTitle');
    }
  });

  onMount(() => {
    if (view !== 'wizard') return;
    if (typeof window === 'undefined' || !window.__TAURI_INTERNALS__) return;
    let alive = true;
    let generation = -1;
    let nonce = -1;
    const un = listen('screen-ink://wizard-replay', (e) => {
      const p = /** @type {{ step: number, replay: boolean, generation: number, nonce: number }} */ (e.payload);
      if (!alive || !p || p.generation < generation || (p.generation === generation && p.nonce <= nonce)) return;
      generation = p.generation;
      nonce = p.nonce;
      activeWizardStep = p.step;
      activeWizardReplay = p.replay;
      activeWizardReplayNonce = p.nonce;
    }).catch((error) => logUiError(client, 'app.wizardReplay.listen', error));
    fireAndLog(client, 'app.wizardReplay.sync', async () => {
      if (await un && alive) await getCurrentWindow().emit('screen-ink://wizard-sync');
    });
    return () => {
      alive = false;
      fireAndLog(client, 'app.wizardReplay.unlisten', async () => (await un)?.());
    };
  });

  onMount(() => {
    if (view !== 'settings') return;
    if (typeof window === 'undefined' || !window.__TAURI_INTERNALS__) return;
    let alive = true;
    const win = getCurrentWindow();
    let syncSeq = 0;
    const syncMax = () => {
      const seq = ++syncSeq;
      void win
        .isMaximized()
        .then((v) => {
          if (alive && seq === syncSeq) settingsMaximized = v;
        })
        .catch(() => {});
    };
    const unResized = win.onResized(syncMax);
    void Promise.resolve(unResized)
      .then(() => {
        if (alive) syncMax();
      })
      .catch(() => {});
    return () => {
      alive = false;
      void Promise.resolve(unResized)
        .then((f) => f?.())
        .catch(() => {});
    };
  });

  function handleMinimizeSettings() {
    if (typeof window === 'undefined' || !window.__TAURI_INTERNALS__) return;
    fireAndLog(client, 'app.minimizeSettings', () => getCurrentWindow().minimize());
  }

  function handleToggleSettingsMaximize() {
    if (typeof window === 'undefined' || !window.__TAURI_INTERNALS__) return;
    fireAndLog(client, 'app.toggleMaximizeSettings', () => getCurrentWindow().toggleMaximize());
  }

  // 팝오버: 변형(scale) 없는 카드 자연 크기에 창을 정확히 맞춘다(여백 0px, 직렬화·중복 방지).
  onMount(() => {
    if (view !== 'popover' || !shell) return;
    // 브라우저 미리보기(Tauri 밖)에는 창이 없다
    if (typeof window === 'undefined' || !window.__TAURI_INTERNALS__) return;
    let alive = true;
    const win = getCurrentWindow();
    let lastRequest = null;
    let inflight = false;
    let pending = false;

    const applyFit = async () => {
      if (!alive || !shell) return;
      if (inflight) {
        pending = true;
        return;
      }
      inflight = true;
      try {
        if (!computePopoverFitFn) {
          try {
            computePopoverFitFn = (await import('@screen-ink/ui/models/popoverFit.js')).computePopoverFit;
            const trayMod = await import('@screen-ink/ui/models/trayMenu.js');
            if (trayMod.TRAY_POPOVER_WIDTH_PX) trayWidthNormal = trayMod.TRAY_POPOVER_WIDTH_PX;
            if (trayMod.TRAY_POPOVER_WIDTH_LARGE_PX) trayWidthLarge = trayMod.TRAY_POPOVER_WIDTH_LARGE_PX;
          } catch (err) {
            logUiError(client, 'app.popoverFit.load', err);
            return;
          }
        }
        if (!alive || !shell) return;
        const card = /** @type {HTMLElement | null} */ (shell.firstElementChild);
        if (!card) return;
        const body = /** @type {HTMLElement | null} */ (card.querySelector('.ink-popover-body'));
        const dpr = window.devicePixelRatio || 1;
        const next = computePopoverFitFn({
          cardWidth: card.offsetWidth,
          cardHeight: card.offsetHeight,
          baseWidth: textScale === 'large' ? trayWidthLarge : trayWidthNormal,
          bodyScrollHeight: body?.scrollHeight ?? 0,
          bodyClientHeight: body?.clientHeight ?? 0,
          availWidth: window.screen?.availWidth ?? 0,
          availHeight: window.screen?.availHeight ?? 0,
          wasCapped: shell.dataset.capped === 'true',
          dpr,
        });
        if (!next) return;
        shell.dataset.capped = next.capped ? 'true' : 'false';
        // 배율 변경이나 숨김 해제 뒤에는 마지막 요청과 같아도 실제 뷰포트가 달라질 수 있다.
        const { innerWidth, innerHeight } = window;
        if (innerWidth === Math.round(next.width / dpr) && innerHeight === Math.round(next.height / dpr)) {
          lastRequest = null;
          return;
        }
        const request = `${innerWidth}x${innerHeight}@${dpr}:${next.width}x${next.height}`;
        if (request === lastRequest) return;
        lastRequest = request;
        await win.setSize(new PhysicalSize(next.width, next.height));
      } catch {
        lastRequest = null; // 다음 포커스·배율 변경에서 다시 맞춘다.
      } finally {
        inflight = false;
        if (pending && alive) {
          pending = false;
          void applyFit();
        }
      }
    };

    const fit = () => {
      void applyFit();
    };
    const ro = new ResizeObserver(fit);
    const observeCard = () => {
      const card = shell?.firstElementChild;
      if (card) ro.observe(card);
    };
    observeCard();
    const mo = new MutationObserver(() => {
      ro.disconnect();
      observeCard();
      fit();
    });
    mo.observe(shell, { childList: true, subtree: true });
    const refitOnOpen = () => {
      lastRequest = null;
      fit();
    };
    refitPopover = refitOnOpen;
    const onVisibility = () => {
      if (!document.hidden) refitOnOpen();
    };
    window.addEventListener('resize', fit);
    window.addEventListener('focus', refitOnOpen);
    document.addEventListener('visibilitychange', onVisibility);
    fit();
    return () => {
      alive = false;
      ro.disconnect();
      mo.disconnect();
      window.removeEventListener('resize', fit);
      window.removeEventListener('focus', refitOnOpen);
      document.removeEventListener('visibilitychange', onVisibility);
    };
  });

  // 섬 도킹 위치(top | bottom): Rust가 회피 여부에 따라 알린다
  // 호버가 없는 Windows 입력 창에서 받은 접촉을 같은 단추에서 뗐을 때만 실행한다.
  onMount(() => {
    if ((view !== 'island' && view !== 'capture-toast') || !window.__TAURI_INTERNALS__) return;
    let pressed = null;
    let alive = true;
    const off = listen('screen-ink://contact', ({ payload: { phase, x, y } }) => {
      if (!alive) return;
      const button = phase === 'cancel' ? null : document.elementFromPoint(x, y)?.closest('button');
      if (phase === 'down') {
        pressed = button;
        return;
      }
      const activate = phase === 'up' && pressed && pressed === button;
      pressed = null;
      if (activate) button.click();
    }).catch((err) => logUiError(client, 'app.contact', err));
    return () => {
      alive = false;
      void off.then((unlisten) => unlisten?.());
    };
  });

  let islandDock = $state(/** @type {'top' | 'bottom'} */ ('top'));
  onMount(() => {
    if (view !== 'island') return;
    if (typeof window === 'undefined' || !window.__TAURI_INTERNALS__) return;
    const un = listen('screen-ink://island-dock', (e) => {
      islandDock = e.payload === 'bottom' ? 'bottom' : 'top';
    });
    void Promise.resolve(un).catch((err) => logUiError(client, 'app.islandDockListen', err));
    return () => {
      void Promise.resolve(un)
        .then((f) => f?.())
        .catch(() => {});
    };
  });

  // 프리워밍 대기 핀 창(standby=1): PinView 청크는 즉시 예열하되, 활성화 신호 전까지는 마운트하지 않는다.
  $effect(() => {
    if (view !== 'pin' || !standby || standbyPinActivated) return;
    if (typeof window === 'undefined' || !window.__TAURI_INTERNALS__) return;
    const targetPinId = pinId;
    let alive = true;
    const un = listen('screen-ink://pin-activate', (e) => {
      if (!alive) return;
      const incoming = e?.payload;
      if (incoming == null || Number(incoming) === Number(targetPinId)) {
        if (incoming != null && Number.isFinite(Number(incoming))) {
          activatedPinOverride = { forPinId: targetPinId, id: Number(incoming) };
        }
        standbyPinActivated = true;
      }
    });
    void Promise.resolve(un)
      .then(() => {
        if (!alive || standbyPinActivated || typeof client.pinInfo !== 'function') return;
        return client.pinInfo(targetPinId).then((info) => {
          if (alive && info) standbyPinActivated = true;
        });
      })
      .catch((err) => logUiError(client, 'app.pinStandby', err));
    return () => {
      alive = false;
      void Promise.resolve(un)
        .then((f) => f?.())
        .catch(() => {});
    };
  });

  let overlayBoundaryReset = $state(0);

  /**
   * 오버레이(판서·캡처) 렌더 예외 발생 시 세션을 즉시 정리해 투명 먹통 창이 남지 않게 한다.
   * @param {unknown} err
   */
  function handleOverlayBoundaryError(err) {
    logUiError(client, 'app.overlayBoundary', err);
    const activeDraw = drawHere;
    if (activeDraw) {
      drawSession = null;
      if (mode.mode === 'draw') mode = { mode: 'idle' };
      fireAndLog(client, 'app.overlayBoundary.drawFinish', () => {
        return client.drawFinish({ session: activeDraw.session, keep: false });
      });
    } else {
      overlayBoundaryReset += 1;
      if (mode.mode === 'capture') mode = { mode: 'idle' };
      fireAndLog(client, 'app.overlayBoundary.captureCancel', () => client.run('capture.cancel'));
    }
    void client
      .getState()
      .then((s) => {
        if (s?.mode) mode = s.mode;
      })
      .catch(() => {});
  }

  // 녹화 범위 꺾쇠(단계 6.4): Rust가 창 안 논리 px로 범위를 알린다
  let recRect = $state(null);
  onMount(() => {
    if (view !== 'recframe') return;
    if (typeof window === 'undefined' || !window.__TAURI_INTERNALS__) return;
    let alive = true;
    const un = listen('screen-ink://recframe', (e) => {
      if (alive) recRect = e.payload;
    });
    void fireAndLog(client, 'app.recframeListen', async () => {
      await un;
      if (alive) await client.windowContentReady?.();
    });
    return () => {
      alive = false;
      void Promise.resolve(un)
        .then((f) => f?.())
        .catch(() => {});
    };
  });

  // 섬: 화면에서 섬이 사라지면 창도 숨긴다(투명 창이 클릭을 가로막지 않게).
  // 캡처 확정은 모드 끝(End) 바로 뒤에 결과 섬(Result)을 보낸다 → End로 잠깐 빈 순간에 숨김을 보내면, 늦게 닿은
  // 숨김이 Rust가 방금 띄운 결과 섬 창을 숨겼다(2026-11-26 맥 실측). 잠깐 기다려 그때도 비어 있을 때만 숨기고,
  // Rust가 발행한 세대(`screen-ink://island-gen`)를 돌려보내 CAS로 구세대 늦은 숨김을 차단한다(LC-14).
  const ISLAND_HIDE_SETTLE_MS = 120;
  onMount(() => {
    if (view !== 'island' || !shell) return;
    /** @type {ReturnType<typeof setTimeout> | null} */
    let timer = null;
    /** @type {number | null} */
    let islandGen = null;
    const unGen =
      typeof window !== 'undefined' && window.__TAURI_INTERNALS__
        ? listen('screen-ink://island-gen', (e) => {
            const g = Number(e.payload);
            if (Number.isFinite(g) && g > 0) {
              islandGen = g;
            }
          })
        : null;
    if (unGen) {
      void Promise.resolve(unGen).catch((err) => logUiError(client, 'app.islandGenListen', err));
    }
    const empty = () => !shell.querySelector('.ink-island-host');
    const mo = new MutationObserver(() => {
      if (!empty() || timer) return;
      timer = setTimeout(() => {
        timer = null;
        if (empty()) fireAndLog(client, 'app.islandHidden', () => client.run('island.hidden', islandGen ?? undefined));
      }, ISLAND_HIDE_SETTLE_MS);
    });
    mo.observe(shell, { childList: true, subtree: true });
    return () => {
      if (unGen) {
        void Promise.resolve(unGen)
          .then((f) => f?.())
          .catch(() => {});
      }
      mo.disconnect();
      if (timer) clearTimeout(timer);
    };
  });
</script>

{#if view === 'popover'}
  <div class="popover-shell" bind:this={shell}>
    {#if ViewComponent}
      <ViewComponent {client} onClose={() => fireAndLog(client, 'app.popoverClose', () => client.run('popover.close'))} />
    {/if}
  </div>
{:else if view === 'island'}
  <div bind:this={shell}>
    {#if ViewComponent}
      <ViewComponent {client} dock={islandDock} />
    {/if}
  </div>
{:else if view === 'capture-toast'}
  {#if ViewComponent}
    <ViewComponent {client} />
  {/if}
{:else if view === 'overlay'}
  {#if drawHere}
    {#key drawHere.session}
      <svelte:boundary onerror={handleOverlayBoundaryError}>
        {#if DrawOverlayComp}
          <DrawOverlayComp
            {client}
            {monitorId}
            {platform}
            session={drawHere}
            onStateSync={(s, sourceSession) => {
              if (drawHere?.session !== sourceSession) return;
              if (s?.mode) mode = s.mode;
              if (s?.mode?.mode !== 'draw') drawSession = null;
            }}
          />
        {/if}
        {#snippet failed()}
          <span hidden></span>
        {/snippet}
      </svelte:boundary>
    {/key}
  {:else if CaptureOverlayComp}
    {#key overlayBoundaryReset}
      <svelte:boundary onerror={handleOverlayBoundaryError}>
        <CaptureOverlayComp {client} {monitorId} />
        {#snippet failed()}
          <span hidden></span>
        {/snippet}
      </svelte:boundary>
    {/key}
  {/if}
{:else if view === 'pin'}
  {#if ViewComponent && pinActivated}
    <ViewComponent {client} pinId={activePinId} {platform} />
  {/if}
{:else if view === 'pin-toolbar'}
  {#if ViewComponent}
    <ViewComponent {client} />
  {/if}
{:else if view === 'zoom-hud'}
  {#if ViewComponent}
    <ViewComponent {client} />
  {/if}
{:else if view === 'recframe'}
  {#if recRect && ViewComponent}
    <ViewComponent {...recRect} />
  {/if}
{:else if view === 'update'}
  {#if ViewComponent}
    <ViewComponent {client} {platform} onClose={() => fireAndLog(client, 'app.updateHide', () => client.run('update.hide'))} />
  {/if}
{:else if view === 'wizard'}
  {#if ViewComponent}
    <ViewComponent
      {client}
      initialStep={activeWizardStep}
      replay={activeWizardReplay}
      replayNonce={activeWizardReplayNonce}
      onOpenSettings={() => fireAndLog(client, 'app.wizardOpenSettings', () => client.run('wizard.openSettings'))}
    />
  {/if}
{:else if view === 'clipboard'}
  {#if ViewComponent}
    <ViewComponent {client} />
  {/if}
{:else if view === 'timer'}
  <svelte:boundary>
    {#if ViewComponent}
      <ViewComponent {client} {timerId} />
    {/if}
    {#snippet failed(_err, reset)}
      <div class="boundary-outer" role="alert">
        <button type="button" onclick={reset}>{t('timer.boundary.retry')}</button>
      </div>
    {/snippet}
  </svelte:boundary>
{:else if ViewComponent}
  <ViewComponent
    {client}
    fluid={true}
    maximized={settingsMaximized}
    onMinimize={handleMinimizeSettings}
    onToggleMaximize={handleToggleSettingsMaximize}
    {firstRun}
    firstRunNonce={0}
    initialTab={initialTab}
    onClose={() => fireAndLog(client, 'app.settingsClose', () => client.run('settings.close'))}
  />
{/if}

<style>
  .popover-shell {
    display: block;
    width: fit-content;
    padding: 0;
  }

  /* 녹화 범위 꺾쇠 창·타이머 투명 창: 투명·넘침 숨김 */
  :global(html[data-view='recframe']),
  :global(html[data-view='recframe'] body),
  :global(html[data-view='capture-toast']),
  :global(html[data-view='capture-toast'] body),
  :global(html[data-view='pin-toolbar']),
  :global(html[data-view='pin-toolbar'] body),
  :global(html[data-view='timer']),
  :global(html[data-view='timer'] body),
  :global(html[data-view='clipboard']),
  :global(html[data-view='clipboard'] body) {
    background: transparent;
    overflow: hidden;
  }
</style>
