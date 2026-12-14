<script module>
  /**
   * 섬 창 히트 페이로드를 계산한다(A-05).
   * - 판서/칠판 모드 중에는 섬 본체가 아니라 실제 `<button>` 사각형만 `{ rects, draw_buttons: true }`로 보낸다.
   * - 일반 모드에서는 기존과 동일하게 본체 단일 사각형을 보낸다.
   * @param {{ el: HTMLElement | null, inDrawMode: boolean, hasAction: boolean, isAvoid: boolean }} opts
   */
  export function collectIslandHitPayload({ el, inDrawMode, hasAction, isAvoid }) {
    if (!el || isAvoid) return null;
    if (inDrawMode) {
      if (!hasAction) return null;
      const hostRect = el.getBoundingClientRect();
      const hasHostClip = hostRect.width > 0 && hostRect.height > 0;
      /** @type {Array<{x: number, y: number, width: number, height: number}>} */
      const rects = [];
      for (const btn of el.querySelectorAll('button')) {
        const r = btn.getBoundingClientRect();
        const left = hasHostClip ? Math.max(r.left, hostRect.left) : r.left;
        const top = hasHostClip ? Math.max(r.top, hostRect.top) : r.top;
        const right = hasHostClip ? Math.min(r.right, hostRect.right) : r.right;
        const bottom = hasHostClip ? Math.min(r.bottom, hostRect.bottom) : r.bottom;
        const x = Math.round(left);
        const y = Math.round(top);
        const width = Math.round(right - left);
        const height = Math.round(bottom - top);
        if (width > 0 && height > 0) {
          rects.push({ x, y, width, height });
        }
      }
      return rects.length > 0 ? { rects, draw_buttons: true } : null;
    }
    const r = el.getBoundingClientRect();
    const width = Math.round(r.width);
    const height = Math.round(r.height);
    if (width <= 0 || height <= 0) return null;
    return {
      x: Math.round(r.left),
      y: Math.round(r.top),
      width,
      height,
    };
  }

  /**
   * @param {any} a
   * @param {any} b
   */
  export function sameHitPayload(a, b) {
    if (a === b) return true;
    if (!a || !b) return false;
    if ('draw_buttons' in a || 'draw_buttons' in b) {
      if (Boolean(a.draw_buttons) !== Boolean(b.draw_buttons)) return false;
      const ar = Array.isArray(a.rects) ? a.rects : [];
      const br = Array.isArray(b.rects) ? b.rects : [];
      if (ar.length !== br.length) return false;
      for (let i = 0; i < ar.length; i += 1) {
        if (
          ar[i].x !== br[i].x ||
          ar[i].y !== br[i].y ||
          ar[i].width !== br[i].width ||
          ar[i].height !== br[i].height
        ) {
          return false;
        }
      }
      return true;
    }
    return a.x === b.x && a.y === b.y && a.width === b.width && a.height === b.height;
  }
</script>

<script>
  import { onDestroy, untrack } from 'svelte';
  import { Spring } from 'svelte/motion';
  import Island from '../components/Island.svelte';
  import { locale, syncLang } from '../i18n/index.svelte.js';
  import { fireAndLog, logUiError, safeCall } from '../models/safeCall.js';
  import {
    DRAW_IDLE_DIM_MS,
    DRAW_PALETTE_EXPAND_MS,
    ISLAND_AVOID_MARGIN_PX,
    isDrawIslandVariant,
    isPointerLeavingViewport,
    resolveDrawIdleDim,
    resolveDrawIslandAvoid,
    shouldAvoidIsland,
    shouldClearLocalAvoidOnIslandEvent,
    shouldExpandDrawPalette,
  } from '../models/drawIslandUi.js';
  import {
    ISLAND_SPRING,
    applyCaptureView,
    clearModeIsland,
    createIslandState,
    dismissIsland,
    getAutoDismissMs,
    pushIsland,
    resolveIslandChip,
    setHelpOpen,
    setIslandHover,
    shouldShowHintLine,
  } from '../models/islandQueue.js';

  /**
   * S17 섬 호스트 — 한 번에 하나, 1.2초 자동 닫힘(올리면 멈춤), 안내 줄은 처음 3번 또는 '?' 때만.
   * 한 줄 ↔ 두 줄 ↔ 결과 전환은 스프링(단단함 .22 · 감쇠 .78)으로 폭·높이를 잇는다(10 §6).
   * @type {{
   *   client: import('@screen-ink/client').InkClient,
   *   position?: 'fixed' | 'inline',
   *   dock?: 'top' | 'bottom',
   *   class?: string,
   * }}
   */
  let { client, position = 'fixed', dock = 'top', class: className = '' } = $props();

  let queue = $state.raw(createIslandState());
  /** @type {number | null} */
  let captureSession = $state(null);
  let captureDragging = $state(false);
  let platform = $state('windows');
  /** @type {'R' | 'Y' | 'G' | 'O' | 'B' | 'L' | 'W' | 'K'} */
  let defaultPenColor = $state('R');
  let reducedMotion = $state(false);
  /** @type {HTMLDivElement | null} */
  let anchorEl = $state(null);
  /** @type {HTMLDivElement | null} */
  let measureEl = $state(null);
  /** @type {HTMLDivElement | null} */
  let bodyEl = $state(null);
  /** @type {any} */
  let lastHitPayload;
  /** @param {any} next */
  function reportHitPayload(next) {
    if (sameHitPayload(lastHitPayload, next)) return;
    lastHitPayload = next;
    fireAndLog(client, 'island.reportBounds', () => client.reportIslandBounds?.(next));
  }
  onDestroy(() => reportHitPayload(null));
  let hasMeasured = $state(false);
  let revealCurrentMorph = $state(false);
  /** @type {{ rxAt: number, measuredAt: number | null, logged: boolean } | null} */
  let zoomEnterTiming = null;
  let islandHover = $state(false);
  let inDrawSession = $state(false);
  let drawPaletteExpanded = $state(false);
  let autoIdleDim = $state(false);
  let localAvoid = $state(false);
  let drawActivityNonce = $state(0);

  const DRAW_ACTIVITY_THROTTLE_MS = 250;
  let lastDrawActivityAt = 0;
  /** @type {DOMRect | null} */
  let cachedAnchorRect = null;
  /** @type {string | null} */
  let lastDrawColor = null;
  let lastDrawSig = '';
  /** @type {ReturnType<typeof setTimeout> | null} */
  let paletteTimer = null;

  function clearDrawTimers() {
    if (paletteTimer !== null) {
      clearTimeout(paletteTimer);
      paletteTimer = null;
    }
  }

  function resetDrawUi() {
    clearDrawTimers();
    lastDrawActivityAt = 0;
    lastDrawColor = null;
    lastDrawSig = '';
    drawPaletteExpanded = false;
    autoIdleDim = false;
    localAvoid = false;
    islandHover = false;
  }

  function bumpDrawActivity(force = false) {
    const now = typeof performance !== 'undefined' ? performance.now() : Date.now();
    if (autoIdleDim) {
      autoIdleDim = false;
      lastDrawActivityAt = now;
      drawActivityNonce += 1;
      return;
    }
    if (!force && now - lastDrawActivityAt < DRAW_ACTIVITY_THROTTLE_MS) return;
    lastDrawActivityAt = now;
    drawActivityNonce += 1;
  }

  const springW = new Spring(0, {
    stiffness: ISLAND_SPRING.stiffness,
    damping: ISLAND_SPRING.damping,
  });
  const springH = new Spring(0, {
    stiffness: ISLAND_SPRING.stiffness,
    damping: ISLAND_SPRING.damping,
  });

  $effect(() => {
    if (typeof window === 'undefined' || typeof window.matchMedia !== 'function') return;
    const mq = window.matchMedia('(prefers-reduced-motion: reduce)');
    reducedMotion = mq.matches;
    const onChange = (e) => {
      reducedMotion = e.matches;
    };
    mq.addEventListener('change', onChange);
    return () => mq.removeEventListener('change', onChange);
  });

  $effect(() => {
    let alive = true;
    client
      .getState()
      .then((s) => {
        if (!alive || !s) return;
        syncLang(s);
        if (s.platform) platform = s.platform;
        if (s.platform === 'windows') fireAndLog(client, 'island.ready', () => client.run('island.ready'));
        if (s.settings?.['draw.color']) defaultPenColor = s.settings['draw.color'];
        inDrawSession = s.mode?.mode === 'draw';
      })
      .catch((err) => logUiError(client, 'island.getState', err));
    const off = client.subscribe((e) => {
      if (e.type === 'state') {
        syncLang(e.state);
        if (e.state?.platform) platform = e.state.platform;
        if (e.state?.settings?.['draw.color']) defaultPenColor = e.state.settings['draw.color'];
        inDrawSession = e.state?.mode?.mode === 'draw';
        if (e.state?.mode?.mode !== 'capture') {
          captureSession = null;
          captureDragging = false;
        }
      } else if (e.type === 'island') {
        if (e.island?.kind === 'end') {
          captureSession = null;
          captureDragging = false;
          resetDrawUi();
        } else if (e.island?.kind === 'mode') {
          const nextVariant = e.island.variant || e.island.mode || 'region';
          if (isDrawIslandVariant(nextVariant)) {
            if (shouldClearLocalAvoidOnIslandEvent(e.island)) {
              localAvoid = false;
            }
            const nextColor = e.island.penColor || defaultPenColor;
            if (shouldExpandDrawPalette(lastDrawColor, nextColor, nextVariant)) {
              drawPaletteExpanded = true;
              clearDrawTimers();
              paletteTimer = setTimeout(() => {
                paletteTimer = null;
                drawPaletteExpanded = false;
              }, DRAW_PALETTE_EXPAND_MS);
            }
            lastDrawColor = nextColor;
            const sig = `${nextVariant}|${e.island.text}|${e.island.detail ?? ''}|${e.island.value ?? ''}|${nextColor}|${e.island.penHex ?? ''}|${e.island.penWidth ?? ''}|${e.island.button?.action ?? ''}`;
            if (sig !== lastDrawSig || e.island.idleDim === false) {
              lastDrawSig = sig;
              bumpDrawActivity(true);
            }
          } else {
            resetDrawUi();
          }
        }
        const nowMono = typeof performance !== 'undefined' ? performance.now() : Date.now();
        if (e.island?.kind === 'mode' && (e.island.variant === 'zoom' || e.island.mode === 'zoom')) {
          if (!queue.current) {
            zoomEnterTiming = { rxAt: nowMono, measuredAt: null, logged: false };
          }
        } else if (e.island?.kind === 'end') {
          zoomEnterTiming = null;
        }
        queue =
          e.island?.kind === 'end'
            ? clearModeIsland(queue)
            : pushIsland(queue, e.island, { now: Date.now(), reducedMotion });
        if (!queue.current) {
          hasMeasured = false;
        }
      } else if (e.type === 'capture') {
        captureSession = e.view?.session ?? null;
        captureDragging = e.view?.phase === 'drag';
        queue = applyCaptureView(queue, e.view, locale.lang);
      }
    });
    return () => {
      alive = false;
      clearDrawTimers();
      off();
    };
  });

  $effect(() => {
    const exp = queue.expiresAt;
    if (exp === null || queue.hovering) return;
    const delay = Math.max(0, exp - Date.now());
    const timer = setTimeout(() => {
      queue = dismissIsland(queue);
    }, delay);
    return () => clearTimeout(timer);
  });

  $effect(() => {
    const el = measureEl;
    if (!el) {
      hasMeasured = false;
      return;
    }
    if (captureDragging) return;

    let sizeRaf = 0;
    const applyMeasuredSize = () => {
      sizeRaf = 0;
      if (captureDragging) return;
      const rect = el.getBoundingClientRect();
      const w = Math.ceil(rect.width);
      const h = Math.ceil(rect.height);
      if (w <= 0 || h <= 0) return;

      const firstMeasure = !hasMeasured;
      if (!hasMeasured || reducedMotion) {
        springW.set(w, { instant: true });
        springH.set(h, { instant: true });
        hasMeasured = true;
      } else {
        springW.target = w;
        springH.target = h;
      }
      if (firstMeasure && zoomEnterTiming && !zoomEnterTiming.logged) {
        const timing = zoomEnterTiming;
        timing.measuredAt = typeof performance !== 'undefined' ? performance.now() : Date.now();
        const measureMs = timing.measuredAt - timing.rxAt;
        const done = (rafAt) => {
          if (timing.logged) return;
          timing.logged = true;
          const totalMs = rafAt - timing.rxAt;
          client.uiLog?.(
            'debug',
            `perf: zoom-island first measure=${measureMs.toFixed(2)}ms raf=${totalMs.toFixed(2)}ms size=${w}x${h}`,
          );
        };
        if (typeof requestAnimationFrame === 'function') {
          requestAnimationFrame((ts) => done(ts));
        } else {
          done(timing.measuredAt);
        }
      }
    };

    // ResizeObserver 콜백 안에서는 rAF로 쓰기를 지연해 ResizeObserver loop 경고를 없앤다.
    const scheduleSync = () => {
      if (captureDragging) return;
      if (typeof requestAnimationFrame !== 'function') {
        applyMeasuredSize();
        return;
      }
      if (!sizeRaf) sizeRaf = requestAnimationFrame(applyMeasuredSize);
    };

    scheduleSync();
    if (typeof ResizeObserver === 'undefined') return;
    const ro = new ResizeObserver(scheduleSync);
    ro.observe(el);
    return () => {
      if (sizeRaf && typeof cancelAnimationFrame === 'function') cancelAnimationFrame(sizeRaf);
      ro.disconnect();
    };
  });

  function handleKeydown(e) {
    if (isDrawMode && current?.idleDim === undefined) {
      bumpDrawActivity();
    }
    if (e.defaultPrevented || captureSession !== null) return;
    const tag = e.target?.tagName;
    if (tag === 'INPUT' || tag === 'TEXTAREA' || e.target?.isContentEditable) return;
    if (e.key === '?' && queue.current?.hints?.length) {
      queue = setHelpOpen(queue, !queue.helpOpen);
    }
  }

  $effect(() => {
    const el = anchorEl;
    void dock;
    void morphKey;
    if (!el) {
      cachedAnchorRect = null;
      return;
    }
    let anchorRaf = 0;
    const syncAnchorRect = () => {
      anchorRaf = 0;
      cachedAnchorRect = el.getBoundingClientRect();
    };
    const scheduleAnchorRect = () => {
      if (typeof requestAnimationFrame !== 'function') {
        syncAnchorRect();
        return;
      }
      if (!anchorRaf) anchorRaf = requestAnimationFrame(syncAnchorRect);
    };
    syncAnchorRect();
    const ro = typeof ResizeObserver !== 'undefined' ? new ResizeObserver(scheduleAnchorRect) : null;
    ro?.observe(el);
    if (measureEl) ro?.observe(measureEl);
    window.addEventListener('resize', scheduleAnchorRect);
    return () => {
      if (anchorRaf && typeof cancelAnimationFrame === 'function') cancelAnimationFrame(anchorRaf);
      ro?.disconnect();
      window.removeEventListener('resize', scheduleAnchorRect);
    };
  });

  /** @param {PointerEvent} e */
  function handleWindowPointerMove(e) {
    if (!isDrawMode) {
      if (localAvoid) localAvoid = false;
      return;
    }
    if (current?.idleDim === undefined) {
      bumpDrawActivity();
    }
    if (hasAction || drawPaletteExpanded || !anchorEl) {
      if (localAvoid) localAvoid = false;
      return;
    }
    const rect = cachedAnchorRect ?? (cachedAnchorRect = anchorEl.getBoundingClientRect());
    localAvoid = shouldAvoidIsland(
      { x: e.clientX, y: e.clientY },
      rect,
      ISLAND_AVOID_MARGIN_PX,
    );
  }

  function handleWindowPointerLeave() {
    if (localAvoid) localAvoid = false;
  }

  /** @param {PointerEvent} e */
  function handleWindowPointerOut(e) {
    if (isPointerLeavingViewport(e)) handleWindowPointerLeave();
  }

  $effect(() => {
    if (typeof document === 'undefined' || !document.documentElement) return;
    const el = document.documentElement;
    el.addEventListener('pointerleave', handleWindowPointerLeave);
    el.addEventListener('mouseleave', handleWindowPointerLeave);
    return () => {
      el.removeEventListener('pointerleave', handleWindowPointerLeave);
      el.removeEventListener('mouseleave', handleWindowPointerLeave);
    };
  });

  let current = $derived(queue.current);
  let variant = $derived.by(() => {
    if (!current) return 'info';
    if (current.variant) return current.variant;
    if (current.kind === 'result') return 'result';
    if (current.kind === 'problem') return 'problem';
    if (current.kind === 'off') return 'off';
    if (current.kind === 'mode') return current.mode || 'region';
    return 'info';
  });

  let mutedSurface = $derived(variant === 'off' || variant === 'security');
  let isDrawMode = $derived(Boolean(current && current.kind === 'mode' && isDrawIslandVariant(variant)));
  let resolvedPenColor = $derived(
    current?.penColor ?? (isDrawIslandVariant(variant) ? defaultPenColor : undefined),
  );
  let showHints = $derived(shouldShowHintLine(queue));
  let morphKey = $derived(
    current
      ? `${current.kind}:${variant}:${current.text}:${current.chip?.label ?? ''}:${showHints ? 1 : 0}`
      : '',
  );
  $effect.pre(() => {
    const key = morphKey;
    if (!key) {
      revealCurrentMorph = false;
      return;
    }
    // `{#key morphKey}` 블록 생성 순간에만 모프 reveal 여부를 스냅샷으로 고정한다.
    // 첫 표시 시 `hasMeasured`가 false→true로 바뀌며 기존 노드에 `data-reveal`이 뒤늦게 붙는 버그를 차단한다.
    revealCurrentMorph = untrack(() => hasMeasured && !reducedMotion);
  });
  let contentResetKey = $derived(current?.kind === 'mode' ? 'mode' : queue.seq);
  let durationMs = $derived(
    current && current.kind !== 'mode'
      ? getAutoDismissMs(current, { hasActiveMode: Boolean(queue.activeMode), reducedMotion })
      : null,
  );

  let actionButton = $derived(
    current?.button
      ? {
          label: current.button.label,
          key: current.buttonKey || current.button.key,
          stop: current.button.stop,
          onClick: async () => {
            const seq = queue.seq;
            const act = current.button.action;
            if (act === 'undo') {
              await safeCall(client, 'island.undo', () => client.undo());
            } else if (act) {
              await safeCall(client, `island.action:${act}`, () => client.run(act));
            }
            if (queue.seq === seq && current?.kind !== 'mode') {
              queue = dismissIsland(queue);
            }
          },
        }
      : null,
  );

  // 결과 섬 보조 단추([판서로] → capture.toDraw 등) — 누르면 InkClient.run(action)
  let secondaryActionButton = $derived(
    current?.secondaryButton
      ? {
          label: current.secondaryButton.label,
          key: current.secondaryButtonKey || undefined,
          onClick: async () => {
            const seq = queue.seq;
            const act = current.secondaryButton?.action;
            if (act) {
              await safeCall(client, `island.secondaryAction:${act}`, () => {
                return client.run(/** @type {import('@screen-ink/client').InkAction} */ (act));
              });
            }
            if (queue.seq === seq && current?.kind !== 'mode') {
              queue = dismissIsland(queue);
            }
          },
        }
      : null,
  );

  let chipButton = $derived.by(() => {
    const parsed = resolveIslandChip(current?.chip);
    if (!parsed) return null;
    return {
      label: parsed.label,
      hex: parsed.hex ?? undefined,
      onClick: async () => {
        const seq = queue.seq;
        if (parsed.action) {
          await safeCall(client, `island.chipAction:${parsed.action}`, () => {
            return client.run(/** @type {import('@screen-ink/client').InkAction} */ (parsed.action));
          });
        }
        if (queue.seq === seq && current?.kind !== 'mode') {
          queue = dismissIsland(queue);
        }
      },
    };
  });
  let hasAction = $derived(Boolean(actionButton || secondaryActionButton || chipButton));
  let inDrawMode = $derived(inDrawSession || isDrawMode);
  let isIdleDim = $derived(
    isDrawMode &&
      resolveDrawIdleDim({
        explicitIdleDim: current?.idleDim,
        autoIdleDim,
        hovering: islandHover,
        hasAction,
      }),
  );
  let isAvoid = $derived(
    isDrawMode &&
      resolveDrawIslandAvoid({
        explicitAvoid: current?.avoid,
        localAvoid,
        hasAction,
        paletteExpanded: drawPaletteExpanded,
      }),
  );

  $effect(() => {
    void dock;
    void inDrawMode;
    void hasAction;
    void morphKey;
    void contentResetKey;
    // 캡처 모드 중에는 Rust island_hit가 항상 클릭 통과이므로 위치 IPC를 생략하고 종료 즉시 복원한다.
    if (!client.reportIslandBounds || captureSession !== null) return;
    const el = bodyEl;
    if (!el || isAvoid || (inDrawMode && !hasAction)) {
      reportHitPayload(null);
      return;
    }
    const measure = () => {
      reportHitPayload(
        collectIslandHitPayload({
          el,
          inDrawMode,
          hasAction,
          isAvoid,
        }),
      );
    };
    measure();
    const dockRaf = requestAnimationFrame(measure);
    const observer = new ResizeObserver(measure);
    observer.observe(el);
    if (measureEl) observer.observe(measureEl);
    window.addEventListener('resize', measure);

    // 비켜 갔던 본체가 돌아오는 동안에는 크기가 같아도 위치가 변한다.
    let frame = 0;
    function trackMove() {
      measure();
      if (el.getAnimations().some((a) => a.transitionProperty === 'transform' && a.playState === 'running')) {
        frame = requestAnimationFrame(trackMove);
      }
    }
    function startMove(event) {
      if (event.target !== el || event.propertyName !== 'transform') return;
      cancelAnimationFrame(frame);
      trackMove();
    }
    el.addEventListener('transitionrun', startMove);
    return () => {
      cancelAnimationFrame(dockRaf);
      observer.disconnect();
      window.removeEventListener('resize', measure);
      el.removeEventListener('transitionrun', startMove);
      cancelAnimationFrame(frame);
    };
  });

  // 4초 무동작 40% 물러남(Rust가 idleDim을 명시하지 않을 때 섬 호스트가 자체 계시)
  $effect(() => {
    void drawActivityNonce;
    if (!isDrawMode || typeof current?.idleDim === 'boolean' || islandHover || hasAction) {
      autoIdleDim = false;
      return;
    }
    const t = setTimeout(() => {
      autoIdleDim = true;
    }, DRAW_IDLE_DIM_MS);
    return () => clearTimeout(t);
  });
</script>

<svelte:window
  onkeydown={handleKeydown}
  onpointermove={handleWindowPointerMove}
  onpointerout={handleWindowPointerOut}
  onblur={handleWindowPointerLeave}
/>

{#if current}
  <div class="ink-island-host {className}" data-position={position} data-dock={dock}>
    <div class="ink-island-anchor" bind:this={anchorEl}>
      <div
        class="ink-island-morph"
        bind:this={bodyEl}
        data-muted={mutedSurface ? 'true' : undefined}
        data-idle-dim={isIdleDim ? 'true' : undefined}
        data-avoid={isAvoid ? 'true' : undefined}
        style:width={hasMeasured ? `${springW.current}px` : undefined}
        style:height={hasMeasured ? `${springH.current}px` : undefined}
      >
        <div class="ink-island-measure" bind:this={measureEl}>
          {#key morphKey}
            <div
              class="ink-island-content"
              data-reveal={revealCurrentMorph ? 'true' : undefined}
            >
              {#key contentResetKey}
                <Island
                  {variant}
                  text={current.text}
                  lead={current.lead || ''}
                  detail={current.detail || ''}
                  value={current.value || ''}
                  valueMuted={Boolean(current.valueMuted ?? current.kind === 'result')}
                  path={current.path}
                  level={current.level ?? -1}
                  tags={current.tags}
                  thumbUrl={current.thumbUrl || ''}
                  combo={current.combo || ''}
                  keys={current.keys}
                  {platform}
                  keyHint={current.keyHint || ''}
                  countdown={current.countdown ?? null}
                  penColor={resolvedPenColor}
                  penHex={current.penHex || ''}
                  penWidth={current.penWidth || ''}
                  paletteExpanded={isDrawMode && drawPaletteExpanded}
                  idleDim={isIdleDim}
                  avoid={isAvoid}
                  micOff={Boolean(current.micOff)}
                  button={actionButton}
                  secondaryButton={secondaryActionButton}
                  chip={chipButton}
                  hints={current.hints || []}
                  {showHints}
                  progressDurationMs={current.kind === 'result' ? durationMs : null}
                  paused={queue.hovering}
                  onmouseenter={() => {
                    islandHover = true;
                    queue = setIslandHover(queue, true, { now: Date.now(), reducedMotion });
                  }}
                  onmouseleave={() => {
                    islandHover = false;
                    queue = setIslandHover(queue, false, { now: Date.now(), reducedMotion });
                  }}
                />
              {/key}
            </div>
          {/key}
        </div>
      </div>
    </div>
  </div>
{/if}

<style>
  .ink-island-host {
    display: flex;
    justify-content: center;
    pointer-events: none;
    z-index: 50;
  }

  .ink-island-host[data-position='fixed'] {
    position: fixed;
    left: 0;
    right: 0;
    top: 40px;
  }

  .ink-island-anchor {
    display: inline-flex;
    justify-content: center;
    pointer-events: none;
  }

  .ink-island-morph {
    position: relative;
    display: flex;
    align-items: center;
    justify-content: center;
    max-width: 520px;
    border-radius: 22px;
    background: var(--ink-island);
    box-shadow: var(--ink-island-shadow);
    overflow: hidden;
    pointer-events: auto;
    transition:
      opacity 300ms ease,
      transform 180ms cubic-bezier(0.2, 0, 0, 1);
  }

  .ink-island-morph[data-muted='true'] {
    background: var(--ink-island-muted);
  }

  .ink-island-morph[data-idle-dim='true'] {
    opacity: 0.4;
  }

  .ink-island-morph[data-avoid='true'] {
    transform: translateY(-120%);
    opacity: 0.15;
    pointer-events: none;
  }

  .ink-island-measure {
    flex: none;
    display: inline-flex;
  }

  .ink-island-content {
    display: inline-flex;
  }

  .ink-island-content[data-reveal='true'] {
    animation: ink-island-content-in 120ms ease-out 80ms both;
  }

  .ink-island-morph :global(.ink-island) {
    background: transparent;
    box-shadow: none;
    opacity: 1;
    transform: none;
  }

  @keyframes ink-island-content-in {
    from {
      opacity: 0;
    }
    to {
      opacity: 1;
    }
  }
</style>
