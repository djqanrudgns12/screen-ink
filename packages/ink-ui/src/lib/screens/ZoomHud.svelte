<script>
  /**
   * 실시간 확대 HUD(04 S13 · F14 · R-ZOOM-6): 클릭이 통과하는 투명 창 `ink-zoom-hud` 하나에
   * 커서 표시기(5종: brackets·ring·drop·pill·pulse)와 1× 벡터 포인터(WinMagnifier Smooth/Instant),
   * 오른쪽 아래 위치 지도(MiniMap 112×70 + 모니터 이름)를 그린다.
   * 이 창은 돋보기 원본·캡처에서 빠진다(Rust가 필터 목록·WDA_EXCLUDEFROMCAPTURE로). 섬은 섬 창이 그린다.
   * 좌표는 Rust가 정한다(`screen-ink://zoom` → 'zoom' 이벤트, 끝 = null).
   *
   * 커서 자리·위치 지도 사각형은 Svelte 반응성을 거치지 않는다: 표본(Rust가 커서를 읽은 시각 `sampleT` 포함)을
   * 받아 두었다가 rAF에서 '이 프레임이 화면에 보일 순간'까지 외삽한 자리로 `style.transform`을 직접 쓴다
   * (지연 보상 — models/zoomHudMotion.js). 모양·잠금·배율 글자·스타일·보임처럼 구조가 바뀔 때만 Svelte 상태를 바꾼다.
   */
  import { untrack } from 'svelte';
  import MiniMap from '../components/MiniMap.svelte';
  import {
    MINIMAP_MARGIN,
    applyZoomEvent,
    cursorAnchor,
    cursorBadgeFlip,
    normalizeCursorStyle,
    shouldTriggerZoomPulse,
    showMinimap,
    zoomHudStructureEqual,
  } from '../models/zoomHud.js';
  import {
    DEFAULT_FRAME_MS,
    PRESENT_LEAD_FRAMES,
    clampPredicted,
    createCursorMotion,
    cursorMotionActive,
    nextFrameMs,
    predictCursor,
    predictLeadFrames,
    pushCursorSample,
    resetCursorMotion,
    sameViewport,
    snapToDevicePixel,
  } from '../models/zoomHudMotion.js';

  /** @type {{ client: import('@screen-ink/client').InkClient, class?: string }} */
  let { client, class: className = '' } = $props();

  /**
   * 구조 상태(그리는 요소·모양·글자). 커서·위치 지도만 움직인 표본에서는 바꾸지 않는다.
   * @type {import('@screen-ink/client').LiveZoomState | null}
   */
  let zoom = $state.raw(null);
  /** 위치 지도 사각형 — rAF에서만 바꾼다(첫 표시·구조 변경 순간은 그 자리에서). */
  /** @type {import('@screen-ink/client').LiveZoomState['viewport'] | null} */
  let mapViewport = $state.raw(null);
  /** 배지 뒤집기 — 그린 자리에서 잰다(바뀔 때만 상태를 바꾼다). */
  let flip = $state.raw({ flipX: false, flipY: false });
  let pulseSeq = $state(0);
  let pulseActive = $state(false);
  let vw = $state(typeof window !== 'undefined' ? window.innerWidth : 1920);
  let vh = $state(typeof window !== 'undefined' ? window.innerHeight : 1080);
  let anchorOn = $derived(Boolean(zoom && cursorAnchor(zoom.cursorCss)));
  let cursorStyle = $derived(normalizeCursorStyle(zoom?.cursorStyle));
  let mapOn = $derived(showMinimap(zoom));

  // ── 움직임(반응성 밖) ──
  const motion = createCursorMotion();
  /** @type {HTMLElement | null} */
  let cursorEl = null;
  let rafId = 0;
  let lastFrameTs = 0;
  let frameMs = DEFAULT_FRAME_MS;
  let leadFrames = PRESENT_LEAD_FRAMES;
  let drawnX = NaN;
  let drawnY = NaN;
  let wallBase = NaN;
  /** @type {import('@screen-ink/client').LiveZoomState['viewport'] | null} */
  let pendingViewport = null;
  /**
   * 직전 이벤트가 정한 원본 상태(펄스 판정·세션 비교용).
   * @type {import('@screen-ink/client').LiveZoomState | null}
   */
  let lastRaw = null;

  // ── 세션 링버퍼 계측 (최대 256표본 고정, 정상 동작 중 메모리 증가 0) ──
  const RING_CAP = 256;
  const recvAgeRing = new Float64Array(RING_CAP);
  const rafAgeRing = new Float64Array(RING_CAP);
  const predErrRing = new Float64Array(RING_CAP);
  let recvAgeIdx = 0;
  let recvAgeCount = 0;
  let rafAgeIdx = 0;
  let rafAgeCount = 0;
  let predErrIdx = 0;
  let predErrCount = 0;
  let backwardSnapCount = 0;
  let moveDirX = 0;
  let moveDirY = 0;
  let prevAnchorX = NaN;
  let prevAnchorY = NaN;
  let lastSampleTLogged = NaN;

  function resetMotionRing() {
    recvAgeIdx = 0;
    recvAgeCount = 0;
    rafAgeIdx = 0;
    rafAgeCount = 0;
    predErrIdx = 0;
    predErrCount = 0;
    backwardSnapCount = 0;
    moveDirX = 0;
    moveDirY = 0;
    prevAnchorX = NaN;
    prevAnchorY = NaN;
    lastSampleTLogged = NaN;
  }

  /** @param {Float64Array} buf @param {number} count */
  function summarizeRing(buf, count) {
    const n = Math.min(count, RING_CAP);
    if (n <= 0) return null;
    const arr = Array.from(buf.subarray(0, n)).sort((a, b) => a - b);
    const p50 = arr[Math.min(n - 1, Math.floor((n - 1) * 0.5))];
    const p95 = arr[Math.min(n - 1, Math.max(0, Math.ceil(n * 0.95) - 1))];
    return { n, p50, p95, max: arr[n - 1] };
  }

  function flushMotionRing() {
    if (recvAgeCount === 0 && rafAgeCount === 0 && predErrCount === 0) return;
    const recv = summarizeRing(recvAgeRing, recvAgeCount);
    const raf = summarizeRing(rafAgeRing, rafAgeCount);
    const err = summarizeRing(predErrRing, predErrCount);
    let msg = `perf: zoom-hud-motion backwards=${backwardSnapCount}`;
    if (recv) msg += ` recv_p50=${recv.p50.toFixed(1)}ms recv_p95=${recv.p95.toFixed(1)}ms`;
    if (raf) msg += ` raf_p50=${raf.p50.toFixed(1)}ms raf_p95=${raf.p95.toFixed(1)}ms`;
    if (err) msg += ` pred_err_p50=${err.p50.toFixed(2)}px pred_err_p95=${err.p95.toFixed(2)}px`;
    resetMotionRing();
    client.uiLog?.('debug', msg);
  }

  const nowMono = () => (typeof performance !== 'undefined' ? performance.now() : Date.now());
  const nowWall = (mono) => (Number.isFinite(wallBase) ? wallBase + mono : Date.now());

  /**
   * 커서 표시기를 `ts`(rAF 시각) 기준 외삽 자리로 옮긴다. 다음 프레임에도 그릴 것이 있으면 true.
   * @param {number} ts
   */
  function drawCursor(ts) {
    const el = cursorEl;
    if (!el) return false;
    const p = predictCursor(motion, ts, leadFrames * frameMs, frameMs);
    if (!p) return false;
    const c = clampPredicted(p, motion, vw, vh);
    const dpr = typeof window !== 'undefined' && window.devicePixelRatio > 0 ? window.devicePixelRatio : 1;
    const q = { x: snapToDevicePixel(c.x, dpr), y: snapToDevicePixel(c.y, dpr) };
    if (motion.predict && Number.isFinite(motion.at) && motion.t !== lastSampleTLogged && ts >= motion.at) {
      const rafAge = ts - motion.at;
      if (rafAge >= 0 && rafAge < 5000) {
        rafAgeRing[rafAgeIdx] = rafAge;
        rafAgeIdx = (rafAgeIdx + 1) % RING_CAP;
        rafAgeCount += 1;
      }
      lastSampleTLogged = motion.t;
    }
    if (q.x !== drawnX || q.y !== drawnY) {
      if (Number.isFinite(drawnX) && Number.isFinite(drawnY) && (moveDirX !== 0 || moveDirY !== 0)) {
        const dx = q.x - drawnX;
        const dy = q.y - drawnY;
        const revProj = -(dx * moveDirX + dy * moveDirY);
        if (revProj > 1) {
          backwardSnapCount += 1;
        }
      }
      drawnX = q.x;
      drawnY = q.y;
      el.style.transform = `translate3d(${q.x}px, ${q.y}px, 0)`;
      const f = cursorBadgeFlip(q, { width: vw, height: vh }, cursorStyle, Boolean(zoom?.locked));
      if (f.flipX !== flip.flipX || f.flipY !== flip.flipY) flip = f;
    }
    return cursorMotionActive(motion, ts);
  }

  /** @param {number} ts */
  function onFrame(ts) {
    rafId = 0;
    if (lastFrameTs > 0) frameMs = nextFrameMs(frameMs, ts - lastFrameTs);
    if (pendingViewport) {
      if (!sameViewport(mapViewport, pendingViewport)) mapViewport = pendingViewport;
      pendingViewport = null;
    }
    if (drawCursor(ts)) {
      lastFrameTs = ts;
      rafId = requestAnimationFrame(onFrame);
    } else {
      lastFrameTs = 0;
    }
  }

  function scheduleFrame() {
    if (!rafId && typeof requestAnimationFrame === 'function') rafId = requestAnimationFrame(onFrame);
  }

  /**
   * 표시기가 붙는 순간 그 자리에 바로 놓는다(첫 칠에서 (0,0)이 보이지 않게) — 이후는 rAF가 옮긴다.
   * @param {HTMLElement} el
   */
  function attachCursor(el) {
    cursorEl = el;
    drawnX = NaN;
    drawnY = NaN;
    untrack(() => drawCursor(nowMono()));
    scheduleFrame();
    return () => {
      if (cursorEl === el) cursorEl = null;
    };
  }

  /**
   * 이벤트 하나가 정한 다음 상태를 받는다.
   * @param {import('@screen-ink/client').LiveZoomState | null} prev
   * @param {import('@screen-ink/client').LiveZoomState | null} next
   */
  function acceptZoom(prev, next) {
    if (!next) {
      flushMotionRing();
      resetCursorMotion(motion);
      wallBase = NaN;
      pendingViewport = null;
      mapViewport = null;
      zoom = null;
      return;
    }
    const mono = nowMono();
    const currentWallOffset = Date.now() - mono;
    if (
      !prev ||
      prev.session !== next.session ||
      !Number.isFinite(wallBase) ||
      Math.abs(currentWallOffset - wallBase) > 50
    ) {
      if (prev && prev.session !== next.session) flushMotionRing();
      resetCursorMotion(motion);
      resetMotionRing();
      wallBase = currentWallOffset;
    }
    const wallNow = nowWall(mono);
    const anchor = cursorAnchor(next.cursorCss);
    if (anchor) {
      if (typeof next.sampleT === 'number' && Number.isFinite(next.sampleT) && next.sampleT > 0) {
        const recvAge = Math.max(0, wallNow - next.sampleT);
        if (recvAge < 5000) {
          recvAgeRing[recvAgeIdx] = recvAge;
          recvAgeIdx = (recvAgeIdx + 1) % RING_CAP;
          recvAgeCount += 1;
        }
        if (motion.has && motion.predict && next.sampleT > motion.t && (anchor.x !== motion.x || anchor.y !== motion.y)) {
          const sampleMono = mono - Math.max(0, wallNow - next.sampleT);
          const pred = predictCursor(motion, sampleMono, 0, frameMs);
          if (pred) {
            predErrRing[predErrIdx] = Math.hypot(pred.x - anchor.x, pred.y - anchor.y);
            predErrIdx = (predErrIdx + 1) % RING_CAP;
            predErrCount += 1;
          }
        }
      }
      if (Number.isFinite(prevAnchorX) && Number.isFinite(prevAnchorY)) {
        const sdx = anchor.x - prevAnchorX;
        const sdy = anchor.y - prevAnchorY;
        const dist = Math.hypot(sdx, sdy);
        if (dist >= 2) {
          moveDirX = sdx / dist;
          moveDirY = sdy / dist;
        }
      }
      prevAnchorX = anchor.x;
      prevAnchorY = anchor.y;
      pushCursorSample(motion, anchor.x, anchor.y, next.sampleT, mono, wallNow);
    } else {
      resetCursorMotion(motion);
      prevAnchorX = NaN;
      prevAnchorY = NaN;
      moveDirX = 0;
      moveDirY = 0;
    }
    leadFrames = predictLeadFrames(next);
    if (!zoomHudStructureEqual(zoom, next)) {
      // 구조가 바뀌는 순간(첫 표시 포함)은 위치 지도·배지 뒤집기도 같은 차례에 맞춘다(스타일·잠금이 바뀌면 뒤집기 폭이 다르다)
      zoom = next;
      mapViewport = next.viewport ?? null;
      pendingViewport = null;
      drawnX = NaN;
      drawnY = NaN;
      drawCursor(mono);
    } else if (!sameViewport(mapViewport, next.viewport)) {
      pendingViewport = next.viewport ?? null;
    }
    scheduleFrame();
  }

  $effect(() => {
    const syncViewport = () => {
      vw = window.innerWidth;
      vh = window.innerHeight;
      drawnX = NaN;
      scheduleFrame();
    };
    syncViewport();
    window.addEventListener('resize', syncViewport);
    let perfRafId = 0;
    /** @type {number | null} */
    let perfPendingT = null;
    /** @type {number | null} */
    let perfPendingSampleT = null;
    /** @type {number[]} */
    const perfSamples = [];
    /** 커서를 읽은 순간 → HUD rAF 까지(지연 보상이 메우는 시간) */
    /** @type {number[]} */
    const perfSampleAges = [];
    /** @type {ReturnType<typeof setInterval> | null} */
    let perfTimer = null;

    /** @param {number[]} sorted @param {number} q */
    const quantile = (sorted, q) => sorted[Math.min(sorted.length - 1, Math.max(0, Math.ceil(sorted.length * q) - 1))];

    const flushZoomPerf = () => {
      if (perfSamples.length === 0) return;
      const sorted = perfSamples.slice().sort((a, b) => a - b);
      perfSamples.length = 0;
      const n = sorted.length;
      const p50 = sorted[Math.min(n - 1, Math.floor((n - 1) * 0.5))];
      const p95 = quantile(sorted, 0.95);
      const max = sorted[n - 1];
      let msg = `perf: zoom-hud n=${n} p50_ms=${p50.toFixed(2)} p95_ms=${p95.toFixed(2)} max_ms=${max.toFixed(2)}`;
      if (perfSampleAges.length > 0) {
        const ages = perfSampleAges.slice().sort((a, b) => a - b);
        perfSampleAges.length = 0;
        msg += ` sample_p50_ms=${quantile(ages, 0.5).toFixed(2)} sample_p95_ms=${quantile(ages, 0.95).toFixed(2)}`;
      }
      client.uiLog?.('info', msg.slice(0, 400));
    };

    /** @param {unknown} perfT @param {unknown} sampleT */
    const recordZoomPerf = (perfT, sampleT) => {
      if (typeof perfT !== 'number' || !Number.isFinite(perfT)) return;
      perfPendingT = perfT;
      perfPendingSampleT = typeof sampleT === 'number' && Number.isFinite(sampleT) && sampleT > 0 ? sampleT : null;
      if (!perfTimer) {
        perfTimer = setInterval(flushZoomPerf, 10_000);
      }
      if (!perfRafId) {
        perfRafId = requestAnimationFrame(() => {
          perfRafId = 0;
          if (perfPendingT == null) return;
          const sentT = perfPendingT;
          const sampleT = perfPendingSampleT;
          perfPendingT = null;
          perfPendingSampleT = null;
          const wallNow = nowWall(nowMono());
          const dt = wallNow - sentT;
          if (Number.isFinite(dt) && dt >= 0 && dt < 60_000) {
            perfSamples.push(dt);
          }
          const age = sampleT == null ? NaN : wallNow - sampleT;
          if (Number.isFinite(age) && age >= 0 && age < 60_000) {
            perfSampleAges.push(age);
          }
        });
      }
    };

    // 처리 중 읽는 상태가 이 효과의 의존성이 되지 않게(구독을 다시 걸지 않게) untrack으로 받는다
    const off = client.subscribe((e) => untrack(() => onEvent(e)));
    /** @param {any} e */
    function onEvent(e) {
      const next = applyZoomEvent(lastRaw, e);
      if (e.type === 'zoom' && e.zoom) {
        recordZoomPerf(/** @type {any} */ (e.zoom).perfT, e.zoom.sampleT);
      }
      if (next === lastRaw) return;
      if (!next || normalizeCursorStyle(next.cursorStyle) !== 'pulse') {
        pulseActive = false;
      } else if (shouldTriggerZoomPulse(lastRaw, next)) {
        pulseSeq += 1;
        pulseActive = true;
      }
      const prev = lastRaw;
      lastRaw = next;
      acceptZoom(prev, next);
    }
    const onVisibilityChange = () => {
      if (document.visibilityState === 'visible') {
        wallBase = NaN;
      }
    };
    document.addEventListener?.('visibilitychange', onVisibilityChange);
    return () => {
      window.removeEventListener('resize', syncViewport);
      document.removeEventListener?.('visibilitychange', onVisibilityChange);
      if (perfRafId) cancelAnimationFrame(perfRafId);
      if (rafId) cancelAnimationFrame(rafId);
      rafId = 0;
      if (perfTimer) clearInterval(perfTimer);
      flushZoomPerf();
      flushMotionRing();
      off();
    };
  });

</script>

{#if zoom}
  <div
    class="ink-zoom-hud {className}"
    aria-hidden="true"
    data-session={zoom.session}
    data-locked={zoom.locked ? 'true' : 'false'}
    data-cursor-style={cursorStyle}
    data-render-pointer={zoom.renderPointer ? 'true' : 'false'}
  >
    {#if anchorOn}
      <div
        class="ink-zoom-cursor"
        data-locked={zoom.locked ? 'true' : 'false'}
        data-flip-x={flip.flipX ? 'true' : 'false'}
        data-flip-y={flip.flipY ? 'true' : 'false'}
        {@attach attachCursor}
      >
        {#if cursorStyle === 'brackets'}
          <svg class="ink-zoom-brackets" viewBox="0 0 20 20" fill="none">
            <g class="ink-zoom-brackets-halo" stroke-width="2.6" stroke-linecap="round">
              <path d="M2.2 6.4V2.2H6.4" />
              <path d="M13.6 2.2H17.8V6.4" />
              <path d="M2.2 13.6V17.8H6.4" />
              <path d="M13.6 17.8H17.8V13.6" />
            </g>
            <g class="ink-zoom-brackets-stroke" stroke-width="1.5" stroke-linecap="round">
              <path d="M2.2 6.4V2.2H6.4" />
              <path d="M13.6 2.2H17.8V6.4" />
              <path d="M2.2 13.6V17.8H6.4" />
              <path d="M13.6 17.8H17.8V13.6" />
            </g>
          </svg>
        {:else if cursorStyle === 'ring'}
          <span class="ink-zoom-ring">
            <span class="ink-zoom-ring-dot"></span>
          </span>
        {:else if cursorStyle === 'drop'}
          <span class="ink-zoom-drop">
            <span class="ink-zoom-drop-core"></span>
          </span>
        {:else if cursorStyle === 'pill'}
          <span class="ink-zoom-pill">
            {#if zoom.locked}
              <svg class="ink-zoom-pill-lock" width="8" height="8" viewBox="0 0 12 12" fill="none">
                <rect x="2.5" y="5.5" width="7" height="5" rx="1.2" stroke="currentColor" stroke-width="1.4" />
                <path d="M4 5.5V4a2 2 0 1 1 4 0v1.5" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" />
              </svg>
            {/if}
            <span>{zoom.scaleLabel}</span>
          </span>
        {:else if cursorStyle === 'pulse'}
          {#if pulseActive}
            {#key pulseSeq}
              <span
                class="ink-zoom-pulse-ring"
                onanimationend={() => {
                  pulseActive = false;
                }}
              ></span>
            {/key}
          {/if}
          {#if zoom.locked}
            <span class="ink-zoom-pulse-lock"></span>
          {/if}
        {/if}

        {#if zoom.renderPointer}
          <svg class="ink-zoom-pointer" viewBox="0 0 14 21" fill="none" shape-rendering="geometricPrecision">
            <path
              d="M1 1.2L1 17.6L4.9 13.7L7.6 19.5L9.9 18.4L7.2 12.6L12.6 12.6L1 1.2Z"
              fill="var(--ink-zoom-pointer-fill)"
              stroke="var(--ink-zoom-pointer-stroke)"
              stroke-width="1.5"
              stroke-linejoin="round"
            />
          </svg>
        {/if}
      </div>
    {/if}

    {#if mapOn}
      <div class="ink-zoom-map" style:right={`${MINIMAP_MARGIN}px`} style:bottom={`${MINIMAP_MARGIN}px`}>
        <MiniMap size="md" viewport={mapViewport ?? zoom.viewport} label={zoom.monitorLabel} />
      </div>
    {/if}
  </div>
{/if}

<style>
  /* HUD 창은 바탕이 투명해야 한다(tokens.css가 html·body에 바탕색을 깐다) */
  :global(html[data-view='zoom-hud']),
  :global(html[data-view='zoom-hud'] body) {
    background: transparent;
    overflow: hidden;
  }

  .ink-zoom-hud {
    position: fixed;
    inset: 0;
    pointer-events: none;
    user-select: none;
  }

  /* 커서를 바로 따라가므로 위치 전환 효과 없음 */
  .ink-zoom-cursor {
    position: absolute;
    left: 0;
    top: 0;
    width: 0;
    height: 0;
    will-change: transform;
  }

  /* 1. 파인더 꺾쇠 (기본) */
  .ink-zoom-brackets {
    position: absolute;
    left: -10px;
    top: -10px;
    width: 20px;
    height: 20px;
    filter: var(--ink-zoom-brackets-filter);
    transition: transform 120ms ease;
  }

  .ink-zoom-brackets-halo {
    stroke: var(--ink-zoom-bracket-halo);
  }

  .ink-zoom-brackets-stroke {
    stroke: var(--ink-accent);
  }

  .ink-zoom-cursor[data-locked='true'] .ink-zoom-brackets {
    transform: scale(0.8);
  }

  /* 2. 프리시전 링 */
  .ink-zoom-ring {
    position: absolute;
    left: -11px;
    top: -11px;
    width: 22px;
    height: 22px;
    border-radius: 50%;
    box-sizing: border-box;
    background: transparent;
    border: 1.5px solid var(--ink-accent);
    box-shadow: var(--ink-zoom-ring-shadow);
  }

  .ink-zoom-cursor[data-locked='true'] .ink-zoom-ring {
    border-style: dashed;
  }

  .ink-zoom-ring-dot {
    display: none;
    position: absolute;
    right: -2px;
    bottom: -2px;
    width: 4px;
    height: 4px;
    border-radius: 50%;
    background: var(--ink-accent);
    box-shadow: var(--ink-zoom-dot-ring);
  }

  .ink-zoom-cursor[data-locked='true'] .ink-zoom-ring-dot {
    display: block;
  }

  /* 3. 잉크 드롭 뱃지 */
  .ink-zoom-drop {
    position: absolute;
    left: 13px;
    top: 16px;
    width: 7px;
    height: 7px;
    border-radius: 50%;
    background: var(--ink-accent);
    box-shadow: var(--ink-zoom-drop-shadow);
    transition:
      width 120ms ease,
      height 120ms ease,
      border-radius 120ms ease,
      background-color 120ms ease,
      left 120ms ease,
      top 120ms ease;
  }

  .ink-zoom-cursor[data-locked='true'] .ink-zoom-drop {
    left: 12px;
    top: 15px;
    width: 10px;
    height: 10px;
    border-radius: 3px;
    background: var(--ink-hud-bg);
    display: flex;
    align-items: center;
    justify-content: center;
  }

  .ink-zoom-drop-core {
    display: none;
    width: 4px;
    height: 4px;
    border-radius: 50%;
    background: var(--ink-accent);
  }

  .ink-zoom-cursor[data-locked='true'] .ink-zoom-drop-core {
    display: block;
  }

  /* 4. 마이크로 배율 알약 */
  .ink-zoom-pill {
    position: absolute;
    left: 14px;
    top: 17px;
    display: inline-flex;
    align-items: center;
    gap: 3px;
    padding: 1px 6px;
    border-radius: var(--ink-r-island);
    background: var(--ink-hud-bg);
    border: 1px solid var(--ink-hud-border);
    color: var(--ink-island-accent-text);
    font-family: var(--ink-font-mono);
    font-size: 10.5px;
    line-height: 1.35;
    font-weight: 600;
    font-variant-numeric: tabular-nums;
    white-space: nowrap;
    box-shadow: var(--ink-hud-shadow);
  }

  .ink-zoom-cursor[data-locked='true'] .ink-zoom-pill {
    border-color: var(--ink-zoom-pill-lock-border);
  }

  .ink-zoom-pill-lock {
    color: var(--ink-accent);
    flex: none;
  }

  /* 5. 퓨어 커서 + 순간 펄스 */
  .ink-zoom-pulse-ring {
    position: absolute;
    left: -12px;
    top: -12px;
    width: 24px;
    height: 24px;
    border-radius: 50%;
    box-sizing: border-box;
    border: 1.25px solid var(--ink-accent);
    opacity: 0;
    animation: ink-zoom-pulse 220ms cubic-bezier(0.2, 0.8, 0.2, 1) forwards;
  }

  @keyframes ink-zoom-pulse {
    0% {
      transform: scale(0.45);
      opacity: 0.95;
    }
    100% {
      transform: scale(1.25);
      opacity: 0;
    }
  }

  .ink-zoom-pulse-lock {
    position: absolute;
    left: 13px;
    top: 17px;
    width: 4px;
    height: 4px;
    border-radius: 50%;
    background: var(--ink-accent);
    box-shadow: var(--ink-zoom-dot-ring);
  }

  /* WinMagnifier Smooth/Instant 비고정 추적용 1× 벡터 커서 */
  .ink-zoom-pointer {
    position: absolute;
    left: 0;
    top: 0;
    width: 14px;
    height: 21px;
    filter: var(--ink-zoom-pointer-filter);
  }

  /* 가장자리 근처에서 배지/잠금점이 화면 밖으로 잘리지 않도록 안쪽으로 반전 */
  .ink-zoom-cursor[data-flip-x='true'] .ink-zoom-drop,
  .ink-zoom-cursor[data-flip-x='true'] .ink-zoom-pill,
  .ink-zoom-cursor[data-flip-x='true'] .ink-zoom-pulse-lock {
    left: auto;
    right: 8px;
  }

  .ink-zoom-cursor[data-flip-y='true'] .ink-zoom-drop,
  .ink-zoom-cursor[data-flip-y='true'] .ink-zoom-pill,
  .ink-zoom-cursor[data-flip-y='true'] .ink-zoom-pulse-lock {
    top: auto;
    bottom: 8px;
  }

  .ink-zoom-map {
    position: absolute;
  }

  @media (prefers-reduced-motion: reduce) {
    .ink-zoom-brackets,
    .ink-zoom-drop {
      transition: none;
    }

    .ink-zoom-pulse-ring {
      animation: none;
      display: none;
    }
  }

  @media (forced-colors: active) {
    .ink-zoom-brackets-halo {
      stroke: Canvas;
    }

    .ink-zoom-brackets-stroke,
    .ink-zoom-pill-lock {
      stroke: Highlight;
      color: Highlight;
    }

    .ink-zoom-ring,
    .ink-zoom-pulse-ring {
      border-color: Highlight;
      box-shadow: none;
    }

    .ink-zoom-drop,
    .ink-zoom-ring-dot,
    .ink-zoom-drop-core,
    .ink-zoom-pulse-lock {
      background: Highlight;
      box-shadow: 0 0 0 1px CanvasText;
    }

    .ink-zoom-pill {
      background: Canvas;
      color: CanvasText;
      border-color: Highlight;
      box-shadow: none;
    }

    .ink-zoom-pointer {
      filter: none;
    }

    .ink-zoom-pointer path {
      fill: Canvas;
      stroke: CanvasText;
    }
  }
</style>
