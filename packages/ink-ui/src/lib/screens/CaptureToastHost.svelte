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
  let current = $state(null);
  let entering = $state(false);
  let leaving = $state(false);
  let hovered = $state(false);
  let dialogOpen = $state(false);
  let progress = $state(1);
  let reducedMotion = $state(false);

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

  let paused = $derived(hovered || dialogOpen);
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

  function syncPauseToHost(isPaused) {
    void client.run(isPaused ? 'captureToast.pause' : 'captureToast.resume');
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
    stopFrameLoop();
    clearExitTimer();
    hovered = false;
    leaving = !immediate && !reducedMotion;
    syncPauseToHost(false);
    reportBounds(null);

    const finish = () => {
      exitTimer = null;
      current = null;
      entering = false;
      leaving = false;
      totalMs = null;
      remainingMs = null;
      progress = 1;
      void client.run('captureToast.hidden', closingId ?? undefined);
    };

    if (immediate || reducedMotion) {
      finish();
    } else {
      exitTimer = setTimeout(finish, TOAST_EXIT_MS);
    }
  }

  /** @param {import('@screen-ink/client').CaptureToastEvent | null} next */
  async function acceptToast(next) {
    clearExitTimer();
    if (!next || next.duration === 'off') {
      stopFrameLoop();
      current = null;
      leaving = false;
      entering = false;
      totalMs = null;
      remainingMs = null;
      progress = 1;
      syncPauseToHost(false);
      reportBounds(null);
      if (next?.duration === 'off' && next.id != null) {
        void client.run('captureToast.hidden', next.id);
      }
      return;
    }

    const wasOpen = Boolean(current) && !leaving;
    leaving = false;
    entering = !wasOpen && !reducedMotion;
    current = next;

    const ms = resolveToastDurationMs(next);
    totalMs = ms;
    remainingMs = ms;
    progress = 1;

    syncPauseToHost(paused);
    if (paused) stopFrameLoop();
    else startFrameLoop();

    await tick();
    syncCardBounds();
  }

  function handleMouseEnter() {
    if (!current || leaving) return;
    if (!hovered && remainingMs !== null && !dialogOpen && rafId !== null) {
      remainingMs = Math.max(0, remainingMs - Math.max(0, performance.now() - lastTickMs));
      if (totalMs && totalMs > 0) progress = remainingMs / totalMs;
    }
    hovered = true;
    stopFrameLoop();
    syncPauseToHost(true);
  }

  function handleMouseLeave() {
    if (!hovered) return;
    hovered = false;
    if (!dialogOpen && remainingMs !== null && totalMs !== null) {
      remainingMs = computeResumeMs(remainingMs, totalMs);
      progress = totalMs > 0 ? Math.min(1, remainingMs / totalMs) : 1;
      syncPauseToHost(false);
      startFrameLoop();
    }
  }

  function handleDialogState(open) {
    const prev = dialogOpen;
    dialogOpen = Boolean(open);
    if (prev === dialogOpen) return;
    if (dialogOpen) {
      if (remainingMs !== null && !hovered && rafId !== null) {
        remainingMs = Math.max(0, remainingMs - Math.max(0, performance.now() - lastTickMs));
        if (totalMs && totalMs > 0) progress = remainingMs / totalMs;
      }
      stopFrameLoop();
      syncPauseToHost(true);
    } else if (!hovered && remainingMs !== null && totalMs !== null) {
      remainingMs = computeResumeMs(remainingMs, totalMs);
      progress = totalMs > 0 ? Math.min(1, remainingMs / totalMs) : 1;
      syncPauseToHost(false);
      startFrameLoop();
    }
  }

  function handleAction(action) {
    if (action === 'capture.toDraw' || action === 'capture.openLastSaved') {
      void client.run(action);
      dismiss(false);
      return;
    }
    void client.run(action);
  }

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
    stopFrameLoop();
    clearExitTimer();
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
      onAction={handleAction}
      onDismiss={() => dismiss(false)}
      onmouseenter={handleMouseEnter}
      onmouseleave={handleMouseLeave}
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
