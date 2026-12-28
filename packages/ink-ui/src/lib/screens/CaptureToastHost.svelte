<script>
  import { onDestroy, onMount, tick } from 'svelte';
  import CaptureToast from '../components/CaptureToast.svelte';
  import { locale, syncLang } from '../i18n/index.svelte.js';
  import {
    TOAST_EXIT_MS,
    buildCaptureToastView,
    computeResumeMs,
    resolveToastDurationMs,
  } from '../models/captureToast.js';
  import { createSyncSignal, runAction } from '../models/command.js';
  import { createIslandBoundsReporter } from '../models/islandBounds.js';

  /**
   * S-TOAST 호스트 — 우측 하단 캡처 완료 프리뷰 카드 전용 투명 창(`ink-capture-toast`).
   * - 호버/Save As 다이얼로그 중 카운트다운 일시정지 + Rust 안전 백업 타이머 동기화
   * - 마우스 이탈/다이얼로그 닫힘 뒤 최소 1.5초 여운 보장
   * - 퇴장 시 즉시 투명 영역 클릭 통과(`reportCaptureToastBounds(null)`)
   * @type {{
   *   client: import('@screen-ink/client').InkClient,
   *   position?: 'fixed' | 'inline',
   *   class?: string,
   * }}
   */
  let { client, position = 'fixed', class: className = '' } = $props();

  /** @type {import('@screen-ink/client').CaptureToastEvent | null} */
  let current = $state.raw(null);
  let entering = $state(false);
  let leaving = $state(false);
  let hovered = $state(false);
  /**
   * 앱이 알려 준 실제 커서 안/밖. 한 번도 오지 않았으면 `null`(Windows·미리보기 → DOM 사건을 쓴다).
   * 맥의 비활성 패널에서는 웹뷰가 옛 클릭 자리로 `mouseenter`를 만들고 `mouseleave`는 보내지 않아,
   * 신호가 오기 시작하면 이 값만 믿는다. 클릭은 신호가 `true`일 때만 카드에 닿으므로 신호가 항상 먼저다.
   * @type {boolean | null}
   */
  let hostHover = null;
  let focused = $state(false);
  let dialogOpen = $state(false);
  let optionsOpen = $state(false);
  let saving = $state(false);
  let progress = $state(1);
  let reducedMotion = $state(false);
  /** 이미 닫힌 토스트 ID가 뒤늦은 비동기 완료 알림으로 부활하지 않도록 추적(최대 16개). */
  const dismissedIds = new Set();
  /** 닫힘/퇴장 중 뒤늦게 도착한 동일 캡처의 모핑 전환이 카드를 되살리지 않게 막는다(새 id 토스트는 허용). */
  let dismissedMorphedGuard = false;
  /** @type {number | string | null} */
  let dismissedGuardToastId = null;
  /** @type {ReturnType<typeof setTimeout> | null} */
  let savingTimer = null;

  /** @type {HTMLElement | null} */
  let wrapEl = $state(null);
  /** @type {number | null} */
  let totalMs = null;
  /** @type {number | null} */
  let remainingMs = null;
  let lastTickMs = 0;
  /** @type {number | null} */
  let rafId = null;
  /** @type {ReturnType<typeof setTimeout> | null} */
  let exitTimer = null;

  let paused = $derived(hovered || dialogOpen || optionsOpen || focused);
  let view = $derived(buildCaptureToastView(current, { lang: locale.lang, os: locale.os }));

  const reportBounds = createIslandBoundsReporter((bounds) => {
    client.reportCaptureToastBounds?.(bounds).catch(() => {});
  });

  function stopFrameLoop() {
    if (rafId !== null) {
      cancelAnimationFrame(rafId);
      rafId = null;
    }
  }

  function clearExitTimer() {
    if (exitTimer !== null) {
      clearTimeout(exitTimer);
      exitTimer = null;
    }
  }

  function clearSavingState() {
    if (savingTimer !== null) {
      clearTimeout(savingTimer);
      savingTimer = null;
    }
    saving = false;
  }

  function armSavingState() {
    clearSavingState();
    saving = true;
    savingTimer = setTimeout(() => {
      savingTimer = null;
      saving = false;
    }, 10000);
  }

  const pauseSync = createSyncSignal({
    getClient: () => client,
    label: 'captureToast.pause',
    send: (/** @type {{ action: 'captureToast.pause' | 'captureToast.resume', id: number | string | undefined }} */ p) => {
      return client.run(p.action, p.id);
    },
  });

  const hiddenSync = createSyncSignal({
    getClient: () => client,
    label: 'captureToast.hidden',
    send: (/** @type {number | string | undefined} */ id) => {
      return client.run('captureToast.hidden', id);
    },
  });

  function syncPauseToHost(isPaused, id = current?.id) {
    void pauseSync.send(String(id ?? 'current'), {
      action: isPaused ? 'captureToast.pause' : 'captureToast.resume',
      id: id ?? undefined,
    });
  }

  function syncFocusableToHost(focusable) {
    void client.setCaptureToastFocusable?.(Boolean(focusable))?.catch?.(() => {});
  }

  function syncCardBounds() {
    if (position !== 'fixed') return;
    if (!current || leaving || !wrapEl) {
      reportBounds(null);
      return;
    }
    const card = wrapEl.querySelector('.ink-toast-card');
    if (!card) {
      reportBounds(null);
      return;
    }
    if (card instanceof HTMLElement && card.offsetWidth > 0 && card.offsetHeight > 0) {
      let x = 0;
      let y = 0;
      /** @type {HTMLElement | null} */
      let el = card;
      while (el) {
        x += el.offsetLeft;
        y += el.offsetTop;
        el = el.offsetParent instanceof HTMLElement ? el.offsetParent : null;
      }
      reportBounds({ x, y, width: card.offsetWidth, height: card.offsetHeight });
      return;
    }
    const r = card.getBoundingClientRect();
    reportBounds({ x: r.left, y: r.top, width: r.width, height: r.height });
  }

  /** @param {AnimationEvent} e */
  function handleAnimationEnd(e) {
    if (e.animationName === 'ink-toast-enter') {
      entering = false;
      syncCardBounds();
    }
  }

  function startFrameLoop() {
    stopFrameLoop();
    if (!current || leaving || totalMs === null || totalMs <= 0 || paused) return;
    lastTickMs = performance.now();
    const step = (now) => {
      rafId = null;
      if (!current || leaving || totalMs === null || remainingMs === null || paused) return;
      const elapsed = Math.max(0, now - lastTickMs);
      lastTickMs = now;
      remainingMs = Math.max(0, remainingMs - elapsed);
      progress = totalMs > 0 ? remainingMs / totalMs : 0;
      if (remainingMs <= 0) {
        dismiss(false);
        return;
      }
      rafId = requestAnimationFrame(step);
    };
    rafId = requestAnimationFrame(step);
  }

  function dismiss(immediate = false) {
    if (!current) return;
    const closingId = current.id;
    if (closingId != null) {
      dismissedIds.add(closingId);
      if (dismissedIds.size > 16) {
        const oldest = dismissedIds.values().next().value;
        if (oldest !== undefined) dismissedIds.delete(oldest);
      }
    }
    dismissedMorphedGuard = true;
    dismissedGuardToastId = closingId ?? null;
    stopFrameLoop();
    clearExitTimer();
    hovered = false;
    focused = false;
    optionsOpen = false;
    clearSavingState();
    syncFocusableToHost(false);
    leaving = !immediate && !reducedMotion;
    syncPauseToHost(false, closingId);
    reportBounds(null);

    const finish = () => {
      exitTimer = null;
      current = null;
      entering = false;
      leaving = false;
      totalMs = null;
      remainingMs = null;
      progress = 1;
      void hiddenSync.send(String(closingId ?? 'current'), closingId ?? undefined);
    };

    if (immediate || reducedMotion) {
      finish();
    } else {
      exitTimer = setTimeout(finish, TOAST_EXIT_MS);
    }
  }

  /** @param {import('@screen-ink/client').CaptureToastEvent | null} next */
  async function acceptToast(next) {
    if (next?.id != null && dismissedIds.has(next.id)) return;
    if (
      next?.morphed &&
      (leaving || dismissedMorphedGuard) &&
      (next.id == null || next.id === dismissedGuardToastId)
    ) {
      return;
    }
    clearExitTimer();
    if (!next || next.duration === 'off') {
      dismissedMorphedGuard = false;
      dismissedGuardToastId = null;
      stopFrameLoop();
      current = null;
      leaving = false;
      entering = false;
      optionsOpen = false;
      clearSavingState();
      totalMs = null;
      remainingMs = null;
      progress = 1;
      syncFocusableToHost(false);
      syncPauseToHost(false);
      reportBounds(null);
      if (next?.duration === 'off' && next.id != null) {
        void hiddenSync.send(String(next.id), next.id);
      }
      return;
    }

    dismissedMorphedGuard = false;
    dismissedGuardToastId = null;
    const wasOpen = Boolean(current) && !leaving;
    leaving = false;
    entering = !wasOpen && !reducedMotion;
    if (hostHover !== null) hovered = hostHover;
    focused = false;
    optionsOpen = false;
    clearSavingState();
    syncFocusableToHost(false);
    current = next;

    const ms = resolveToastDurationMs(next);
    totalMs = ms;
    remainingMs = ms;
    progress = 1;

    syncPauseToHost(paused, next.id);
    if (paused) stopFrameLoop();
    else startFrameLoop();

    await tick();
    if (toastDisposed) return;
    syncCardBounds();
  }

  function handleMouseEnter() {
    if (!current || leaving) return;
    if (!hovered && remainingMs !== null && !dialogOpen && !optionsOpen && !focused && rafId !== null) {
      remainingMs = Math.max(0, remainingMs - Math.max(0, performance.now() - lastTickMs));
      if (totalMs && totalMs > 0) progress = remainingMs / totalMs;
    }
    hovered = true;
    stopFrameLoop();
    syncPauseToHost(true, current.id);
  }

  function handleMouseLeave() {
    if (!hovered) return;
    hovered = false;
    if (!dialogOpen && !optionsOpen && !focused && remainingMs !== null && totalMs !== null) {
      remainingMs = computeResumeMs(remainingMs, totalMs);
      progress = totalMs > 0 ? Math.min(1, remainingMs / totalMs) : 1;
      syncPauseToHost(false, current?.id);
      startFrameLoop();
    }
  }

  /** @param {boolean} inside */
  function handleHostHover(inside) {
    hostHover = inside;
    if (inside) handleMouseEnter();
    else handleMouseLeave();
  }

  function handleFocusIn() {
    if (!current || leaving) return;
    if (!focused && remainingMs !== null && !hovered && !dialogOpen && !optionsOpen && rafId !== null) {
      remainingMs = Math.max(0, remainingMs - Math.max(0, performance.now() - lastTickMs));
      if (totalMs && totalMs > 0) progress = remainingMs / totalMs;
    }
    focused = true;
    stopFrameLoop();
    syncPauseToHost(true, current.id);
  }

  /** @param {FocusEvent} e */
  function handleFocusOut(e) {
    if (
      e.currentTarget instanceof HTMLElement &&
      e.relatedTarget instanceof Node &&
      e.currentTarget.contains(e.relatedTarget)
    ) {
      return;
    }
    if (!focused) return;
    focused = false;
    if (!hovered && !dialogOpen && !optionsOpen && remainingMs !== null && totalMs !== null) {
      remainingMs = computeResumeMs(remainingMs, totalMs);
      progress = totalMs > 0 ? Math.min(1, remainingMs / totalMs) : 1;
      syncPauseToHost(false, current?.id);
      startFrameLoop();
    }
  }

  function handleDialogState(open) {
    const prev = dialogOpen;
    dialogOpen = Boolean(open);
    if (prev === dialogOpen) return;
    if (dialogOpen) {
      if (remainingMs !== null && !hovered && !optionsOpen && !focused && rafId !== null) {
        remainingMs = Math.max(0, remainingMs - Math.max(0, performance.now() - lastTickMs));
        if (totalMs && totalMs > 0) progress = remainingMs / totalMs;
      }
      stopFrameLoop();
      syncPauseToHost(true, current?.id);
    } else {
      clearSavingState();
      if (!hovered && !optionsOpen && !focused && remainingMs !== null && totalMs !== null) {
        remainingMs = computeResumeMs(remainingMs, totalMs);
        progress = totalMs > 0 ? Math.min(1, remainingMs / totalMs) : 1;
        syncPauseToHost(false, current?.id);
        startFrameLoop();
      }
    }
  }

  function toggleOptions(open) {
    if (!current || leaving) return;
    const nextOpen = Boolean(open);
    if (optionsOpen === nextOpen) return;
    if (nextOpen) {
      if (remainingMs !== null && !hovered && !dialogOpen && !focused && rafId !== null) {
        remainingMs = Math.max(0, remainingMs - Math.max(0, performance.now() - lastTickMs));
        if (totalMs && totalMs > 0) progress = remainingMs / totalMs;
      }
      optionsOpen = true;
      stopFrameLoop();
      syncPauseToHost(true, current.id);
      syncFocusableToHost(true);
    } else {
      optionsOpen = false;
      syncFocusableToHost(false);
      if (!hovered && !dialogOpen && !focused && remainingMs !== null && totalMs !== null) {
        remainingMs = computeResumeMs(remainingMs, totalMs);
        progress = totalMs > 0 ? Math.min(1, remainingMs / totalMs) : 1;
        syncPauseToHost(false, current.id);
        startFrameLoop();
      }
    }
  }

  /** 응답이 늦게 와도 요청을 보낸 그 토스트가 아직 떠 있을 때만 결과를 반영한다(새 캡처 토스트 보호). */
  function isSameToast(/** @type {number | undefined} */ tid) {
    return current != null && (current.id ?? undefined) === tid;
  }

  function handleAction(action) {
    const tid = current?.id ?? undefined;
    if (action === 'capture.toDraw' || action === 'capture.openLastSaved') {
      void runAction(
        client,
        `captureToast.${action}`,
        () => {
          return client.run(action, tid);
        },
        {
          onSuccess: () => {
            if (isSameToast(tid)) dismiss(false);
          },
          onResync: (s) => {
            syncLang(s);
          },
        },
      );
      return;
    }
    if (action === 'capture.saveLast' || action === 'capture.saveLastAs') {
      if (saving) return;
      armSavingState();
      void runAction(
        client,
        `captureToast.${action}`,
        () => {
          return client.run(action, tid);
        },
        {
          onRollback: () => {
            if (isSameToast(tid)) clearSavingState();
          },
          onResync: (s) => {
            syncLang(s);
          },
        },
      );
      return;
    }
    void runAction(
      client,
      `captureToast.${action}`,
      () => {
        return client.run(action, tid);
      },
      {
        onResync: (s) => {
          syncLang(s);
        },
      },
    );
  }

  /** @param {import('@screen-ink/client').SaveImageOverride} opts */
  function handleSaveWith(opts) {
    if (!current || leaving || saving) return;
    armSavingState();
    const tid = current.id;
    if (typeof client.saveLastWith === 'function') {
      void client.saveLastWith(tid, opts, false).catch(() => {
        if (isSameToast(tid)) clearSavingState();
      });
    } else {
      void client.run('capture.saveLast', tid)?.catch?.(() => {
        if (isSameToast(tid)) clearSavingState();
      });
    }
  }

  /** @param {import('@screen-ink/client').SaveImageOverride} opts */
  function handleSaveAsWith(opts) {
    if (!current || leaving || saving) return;
    armSavingState();
    const tid = current.id;
    if (typeof client.saveLastWith === 'function') {
      void client.saveLastWith(tid, opts, true).catch(() => {
        if (isSameToast(tid)) clearSavingState();
      });
    } else {
      void client.run('capture.saveLastAs', tid)?.catch?.(() => {
        if (isSameToast(tid)) clearSavingState();
      });
    }
  }

  let toastDisposed = false;

  onMount(() => {
    let disposed = false;
    client.getState().then((s) => {
      if (!disposed) syncLang(s);
    }).catch(() => {});

    let ro = null;
    let roRafId = null;
    if (typeof ResizeObserver !== 'undefined' && wrapEl) {
      ro = new ResizeObserver(() => {
        if (roRafId !== null) return;
        roRafId = requestAnimationFrame(() => {
          roRafId = null;
          syncCardBounds();
        });
      });
      ro.observe(wrapEl);
    }

    let mq = null;
    const updateReduced = () => {
      reducedMotion = Boolean(mq?.matches);
    };
    if (typeof window !== 'undefined' && typeof window.matchMedia === 'function') {
      mq = window.matchMedia('(prefers-reduced-motion: reduce)');
      updateReduced();
      mq.addEventListener?.('change', updateReduced);
    }

    const unsub = client.subscribe((ev) => {
      if (ev.type === 'state') {
        syncLang(ev.state);
      } else if (ev.type === 'captureToast') {
        void acceptToast(ev.toast);
      } else if (ev.type === 'captureToastDialog') {
        handleDialogState(ev.open);
      } else if (ev.type === 'captureToastHover') {
        handleHostHover(ev.inside);
      } else if (ev.type === 'island' && ev.island?.kind === 'problem') {
        clearSavingState();
      }
    });

    return () => {
      disposed = true;
      unsub?.();
      ro?.disconnect();
      if (roRafId !== null) {
        cancelAnimationFrame(roRafId);
        roRafId = null;
      }
      mq?.removeEventListener?.('change', updateReduced);
    };
  });

  onDestroy(() => {
    toastDisposed = true;
    pauseSync.dispose();
    hiddenSync.dispose();
    stopFrameLoop();
    clearExitTimer();
    clearSavingState();
    syncFocusableToHost(false);
    reportBounds(null);
  });
</script>

<div
  class="ink-toast-host {className}"
  class:is-fixed={position === 'fixed'}
  bind:this={wrapEl}
  onanimationend={handleAnimationEnd}
>
  {#if view}
    <CaptureToast
      {view}
      {progress}
      {paused}
      {entering}
      {leaving}
      {optionsOpen}
      {saving}
      onAction={handleAction}
      onToggleOptions={toggleOptions}
      onSaveWith={handleSaveWith}
      onSaveAsWith={handleSaveAsWith}
      onDismiss={() => dismiss(false)}
      onmouseenter={() => {
        if (hostHover === null) handleMouseEnter();
      }}
      onmouseleave={() => {
        if (hostHover === null) handleMouseLeave();
      }}
      onfocusin={handleFocusIn}
      onfocusout={handleFocusOut}
    />
  {/if}
</div>

<style>
  .ink-toast-host {
    display: inline-flex;
    align-items: flex-end;
    justify-content: flex-end;
    pointer-events: none;
  }

  .ink-toast-host.is-fixed {
    padding: 28px 32px 48px 32px;
  }
</style>
