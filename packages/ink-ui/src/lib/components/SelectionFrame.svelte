<script>
  import { untrack } from 'svelte';
  import { t } from '../i18n/index.svelte.js';
  import { windowCornerRadius } from '../models/captureOverlay.js';

  /**
   * 캡처·녹화 선택 틀(F09 · F10 · F11 · F12 · 10 §5 · R-CAP-30 A-1 단일 표면).
   * 상태: picking(고르는 중) | confirmed(확정·손잡이) | recording(녹화·빨강) | afterimage(잔상)
   * 변형: region(F1 네 귀 꺾쇠) | window(F2 둥근 창 테두리 2px 주황)
   * - 겹치지 않는 4-quad 스크림 + 4변 테두리 + 고정 크기 꺾쇠·손잡이(전 구간 0 ms)
   * - 멀티 모니터 횡단 시 실제 외곽 변(edges)·귀(corners)만 그려 접합부 가짜 선을 없앤다.
   * @type {{
   *   x?: number,
   *   y?: number,
   *   width: number,
   *   height: number,
   *   state?: 'picking' | 'confirmed' | 'recording' | 'afterimage',
   *   variant?: 'region' | 'window',
   *   radius?: number,
   *   scrim?: boolean,
   *   instant?: boolean,
   *   aligned?: boolean,
   *   edges?: { top: boolean, right: boolean, bottom: boolean, left: boolean },
   *   corners?: { tl: boolean, tr: boolean, bl: boolean, br: boolean },
   *   globalWidth?: number,
   *   globalHeight?: number,
   *   midX?: number | null,
   *   midY?: number | null,
   *   viewportWidth?: number,
   *   viewportHeight?: number,
   *   label?: string,
   *   class?: string,
   *   bump?: number,
   *   bumpDir?: number,
   * }}
   */
  let {
    x = 0,
    y = 0,
    width = 240,
    height = 100,
    state: frameState = 'picking',
    variant = 'region',
    radius = undefined,
    scrim = true,
    instant = true,
    aligned = false,
    edges = { top: true, right: true, bottom: true, left: true },
    corners = { tl: true, tr: true, bl: true, br: true },
    globalWidth = undefined,
    globalHeight = undefined,
    midX = undefined,
    midY = undefined,
    viewportWidth = undefined,
    viewportHeight = undefined,
    label = undefined,
    class: className = '',
    bump = 0,
    bumpDir = 0,
  } = $props();

  // 휠이 인식 사슬 끝에 닿을 때마다 고리를 한 번 퍼뜨린다(PRD §6 D4). 처음 붙을 때 이미 있던 횟수는 지난 일이라 무시한다.
  const bumpAtMount = untrack(() => bump);
  let showBump = $derived(bump > 0 && bump !== bumpAtMount);

  let resolvedLabel = $derived(label === undefined ? t('islandUi.selection.aria') : label);

  let safeW = $derived(Math.max(0, width));
  let safeH = $derived(Math.max(0, height));
  let effW = $derived(typeof globalWidth === 'number' && Number.isFinite(globalWidth) ? Math.max(0, globalWidth) : safeW);
  let effH = $derived(typeof globalHeight === 'number' && Number.isFinite(globalHeight) ? Math.max(0, globalHeight) : safeH);
  let isWindow = $derived(variant === 'window');
  let windowRadius = $derived(
    isWindow
      ? typeof radius === 'number' && Number.isFinite(radius)
        ? Math.max(0, Math.min(radius, Math.floor(Math.min(effW, effH) / 2)))
        : windowCornerRadius('windows', { width: effW, height: effH })
      : 0,
  );
  let arm = $derived(Math.min(14, Math.floor(Math.min(effW, effH) / 3)));
  // 기본(aligned=false)일 때는 선택 경계 바깥 7 CSS px, 창 추적 녹화(aligned=true)는 경계 중심(0 px).
  let offset = $derived(aligned ? 0 : 7);
  let showScrim = $derived(scrim && frameState !== 'afterimage');
  let showBorder = $derived((frameState === 'picking' || frameState === 'confirmed') && !isWindow && safeW > 0 && safeH > 0);
  let scrimFill = $derived(frameState === 'recording' ? 'var(--ink-scrim-rec)' : 'var(--ink-scrim-capture)');
  let bracketStroke = $derived(frameState === 'recording' ? 'var(--ink-danger)' : 'var(--ink-accent)');

  // 4-quad 비겹침 스크림 좌표(물리 픽셀 경계로 맞춰 분수 DPR 1px 이음새 방지)
  let dpr = $state(typeof window !== 'undefined' && window.devicePixelRatio > 0 ? window.devicePixelRatio : 1);
  let vpW = $state(typeof window !== 'undefined' && window.innerWidth > 0 ? window.innerWidth : 0);
  let vpH = $state(typeof window !== 'undefined' && window.innerHeight > 0 ? window.innerHeight : 0);
  $effect(() => {
    if (typeof window === 'undefined') return;
    const syncDpr = () => {
      const next = window.devicePixelRatio > 0 ? window.devicePixelRatio : 1;
      if (next !== dpr) dpr = next;
      const w = window.innerWidth > 0 ? window.innerWidth : 0;
      const h = window.innerHeight > 0 ? window.innerHeight : 0;
      if (w !== vpW) vpW = w;
      if (h !== vpH) vpH = h;
    };
    syncDpr();
    window.addEventListener('resize', syncDpr);
    return () => window.removeEventListener('resize', syncDpr);
  });
  let effVw = $derived(typeof viewportWidth === 'number' && Number.isFinite(viewportWidth) && viewportWidth > 0 ? viewportWidth : vpW);
  let effVh = $derived(typeof viewportHeight === 'number' && Number.isFinite(viewportHeight) && viewportHeight > 0 ? viewportHeight : vpH);
  let offL = $derived(aligned ? 0 : Math.min(offset, Math.max(0, x)));
  let offT = $derived(aligned ? 0 : Math.min(offset, Math.max(0, y)));
  let offR = $derived(aligned ? 0 : (effVw > 0 ? Math.min(offset, Math.max(0, effVw - (x + safeW))) : offset));
  let offB = $derived(aligned ? 0 : (effVh > 0 ? Math.min(offset, Math.max(0, effVh - (y + safeH))) : offset));
  const snapPx = (/** @type {number} */ v) => Math.round(v * dpr) / dpr;
  let qL = $derived(snapPx(Math.max(0, x)));
  let qT = $derived(snapPx(Math.max(0, y)));
  let qR = $derived(Math.max(qL, snapPx(Math.max(0, x + safeW))));
  let qB = $derived(Math.max(qT, snapPx(Math.max(0, y + safeH))));
  let qH = $derived(qB - qT);

  // 변 가운데 손잡이(이 모니터 클립 영역 안에 중앙점이 들어올 때만 표시)
  let resolvedMidX = $derived(
    midX === undefined ? (effW >= 48 ? safeW / 2 : null) : midX === null ? null : midX - x,
  );
  let resolvedMidY = $derived(
    midY === undefined ? (effH >= 48 ? safeH / 2 : null) : midY === null ? null : midY - y,
  );
  // F1 고르기/확정 · F3 녹화 실시간 틀: 레이아웃(width/height) 변이 없이 GPU transform만 갱신
  let isRegionLive = $derived(!isWindow && frameState !== 'afterimage');
  let safeMidX = $derived(resolvedMidX ?? safeW / 2);
  let safeMidY = $derived(resolvedMidY ?? safeH / 2);

  // F2 창 캡처 실제 외곽 변·둥글기 스타일 (style directives로 transform/width와 충돌 방지)
  let bTopW = $derived(isWindow ? `${edges.top ? 2 : 0}px` : undefined);
  let bRightW = $derived(isWindow ? `${edges.right ? 2 : 0}px` : undefined);
  let bBottomW = $derived(isWindow ? `${edges.bottom ? 2 : 0}px` : undefined);
  let bLeftW = $derived(isWindow ? `${edges.left ? 2 : 0}px` : undefined);
  let rTL = $derived(isWindow ? `${corners.tl ? windowRadius : 0}px` : undefined);
  let rTR = $derived(isWindow ? `${corners.tr ? windowRadius : 0}px` : undefined);
  let rBR = $derived(isWindow ? `${corners.br ? windowRadius : 0}px` : undefined);
  let rBL = $derived(isWindow ? `${corners.bl ? windowRadius : 0}px` : undefined);
</script>

{#if showScrim}
  <div class="ink-sel-scrim-layer" aria-hidden="true" style:--ink-scrim-fill={scrimFill}>
    <div
      class="ink-sel-quad ink-sel-quad-top"
      style:transform={`scale3d(1, ${qT / 100}, 1)`}
      style:visibility={qT > 0 ? undefined : 'hidden'}
    ></div>
    <div
      class="ink-sel-quad ink-sel-quad-bottom"
      style:transform={`translate3d(0, ${qB}px, 0)`}
    ></div>
    <div
      class="ink-sel-quad ink-sel-quad-left"
      style:transform={`translate3d(0, ${qT}px, 0) scale3d(${qL / 100}, ${qH / 100}, 1)`}
      style:visibility={qL > 0 && qH > 0 ? undefined : 'hidden'}
    ></div>
    <div
      class="ink-sel-quad ink-sel-quad-right"
      style:transform={`translate3d(${qR}px, ${qT}px, 0) scale3d(1, ${qH / 100}, 1)`}
      style:visibility={qH > 0 ? undefined : 'hidden'}
    ></div>
    {#if isWindow && windowRadius > 0}
      {#if corners.tl}
        <svg
          class="ink-sel-corner-mask"
          width={windowRadius}
          height={windowRadius}
          viewBox={`0 0 ${windowRadius} ${windowRadius}`}
          style:transform={`translate3d(${qL}px, ${qT}px, 0)`}
        >
          <path d={`M0 0H${windowRadius}A${windowRadius} ${windowRadius} 0 0 0 0 ${windowRadius}Z`} fill={scrimFill} />
        </svg>
      {/if}
      {#if corners.tr}
        <svg
          class="ink-sel-corner-mask ink-mask-tr"
          width={windowRadius}
          height={windowRadius}
          viewBox={`0 0 ${windowRadius} ${windowRadius}`}
          style:transform={`translate3d(${qR - windowRadius}px, ${qT}px, 0) scaleX(-1)`}
        >
          <path d={`M0 0H${windowRadius}A${windowRadius} ${windowRadius} 0 0 0 0 ${windowRadius}Z`} fill={scrimFill} />
        </svg>
      {/if}
      {#if corners.bl}
        <svg
          class="ink-sel-corner-mask ink-mask-bl"
          width={windowRadius}
          height={windowRadius}
          viewBox={`0 0 ${windowRadius} ${windowRadius}`}
          style:transform={`translate3d(${qL}px, ${qB - windowRadius}px, 0) scaleY(-1)`}
        >
          <path d={`M0 0H${windowRadius}A${windowRadius} ${windowRadius} 0 0 0 0 ${windowRadius}Z`} fill={scrimFill} />
        </svg>
      {/if}
      {#if corners.br}
        <svg
          class="ink-sel-corner-mask ink-mask-br"
          width={windowRadius}
          height={windowRadius}
          viewBox={`0 0 ${windowRadius} ${windowRadius}`}
          style:transform={`translate3d(${qR - windowRadius}px, ${qB - windowRadius}px, 0) scale(-1, -1)`}
        >
          <path d={`M0 0H${windowRadius}A${windowRadius} ${windowRadius} 0 0 0 0 ${windowRadius}Z`} fill={scrimFill} />
        </svg>
      {/if}
    {/if}
  </div>
{/if}

<div
  aria-label={resolvedLabel}
  class="ink-sel-frame {className}"
  data-state={frameState}
  data-variant={variant}
  data-live-region={isRegionLive ? 'true' : undefined}
  data-scrim={showScrim ? 'true' : undefined}
  data-instant={instant ? 'true' : undefined}
  style:transform={`translate3d(${x}px, ${y}px, 0)`}
  style:width={isRegionLive ? undefined : `${safeW}px`}
  style:height={isRegionLive ? undefined : `${safeH}px`}
  style:border-top-width={bTopW}
  style:border-right-width={bRightW}
  style:border-bottom-width={bBottomW}
  style:border-left-width={bLeftW}
  style:border-top-left-radius={rTL}
  style:border-top-right-radius={rTR}
  style:border-bottom-right-radius={rBR}
  style:border-bottom-left-radius={rBL}
>
  {#if showBump && showBorder}
    {#key bump}
      <span
        class="ink-sel-bump"
        data-dir={bumpDir < 0 ? 'out' : 'in'}
        aria-hidden="true"
        style:width={`${safeW}px`}
        style:height={`${safeH}px`}
      ></span>
    {/key}
  {/if}
  {#if isRegionLive}
    <span
      class="ink-sel-edge ink-edge-t"
      aria-hidden="true"
      style:transform={`translate3d(0, 0, 0) scale3d(${safeW / 100}, 1, 1)`}
      style:visibility={showBorder && edges.top ? undefined : 'hidden'}
    ></span>
    <span
      class="ink-sel-edge ink-edge-b"
      aria-hidden="true"
      style:transform={`translate3d(0, ${Math.max(0, safeH - 1.5)}px, 0) scale3d(${safeW / 100}, 1, 1)`}
      style:visibility={showBorder && edges.bottom ? undefined : 'hidden'}
    ></span>
    <span
      class="ink-sel-edge ink-edge-l"
      aria-hidden="true"
      style:transform={`translate3d(0, 0, 0) scale3d(1, ${safeH / 100}, 1)`}
      style:visibility={showBorder && edges.left ? undefined : 'hidden'}
    ></span>
    <span
      class="ink-sel-edge ink-edge-r"
      aria-hidden="true"
      style:transform={`translate3d(${Math.max(0, safeW - 1.5)}px, 0, 0) scale3d(1, ${safeH / 100}, 1)`}
      style:visibility={showBorder && edges.right ? undefined : 'hidden'}
    ></span>

    <svg
      aria-hidden="true"
      class="ink-sel-bracket"
      width="20"
      height="20"
      viewBox="-2 -2 20 20"
      style:transform={`translate3d(${-offL - 2}px, ${-offT - 2}px, 0)`}
      style:visibility={arm > 0 && corners.tl ? undefined : 'hidden'}
    >
      <path d={`M0 ${arm}V0H${arm}`} fill="none" stroke={bracketStroke} stroke-width="2.5" stroke-linecap="round" stroke-linejoin="round" />
    </svg>
    <svg
      aria-hidden="true"
      class="ink-sel-bracket"
      width="20"
      height="20"
      viewBox="-16 -2 20 20"
      style:transform={`translate3d(${safeW + offR - 16}px, ${-offT - 2}px, 0)`}
      style:visibility={arm > 0 && corners.tr ? undefined : 'hidden'}
    >
      <path d={`M${-arm} 0H0V${arm}`} fill="none" stroke={bracketStroke} stroke-width="2.5" stroke-linecap="round" stroke-linejoin="round" />
    </svg>
    <svg
      aria-hidden="true"
      class="ink-sel-bracket"
      width="20"
      height="20"
      viewBox="-16 -16 20 20"
      style:transform={`translate3d(${safeW + offR - 16}px, ${safeH + offB - 16}px, 0)`}
      style:visibility={arm > 0 && corners.br ? undefined : 'hidden'}
    >
      <path d={`M0 ${-arm}V0H${-arm}`} fill="none" stroke={bracketStroke} stroke-width="2.5" stroke-linecap="round" stroke-linejoin="round" />
    </svg>
    <svg
      aria-hidden="true"
      class="ink-sel-bracket"
      width="20"
      height="20"
      viewBox="-2 -16 20 20"
      style:transform={`translate3d(${-offL - 2}px, ${safeH + offB - 16}px, 0)`}
      style:visibility={arm > 0 && corners.bl ? undefined : 'hidden'}
    >
      <path d={`M${arm} 0H0V${-arm}`} fill="none" stroke={bracketStroke} stroke-width="2.5" stroke-linecap="round" stroke-linejoin="round" />
    </svg>

    <span
      class="ink-sel-handle"
      style:transform="translate3d(-4px, -4px, 0)"
      style:visibility={frameState === 'confirmed' && corners.tl ? undefined : 'hidden'}
      aria-hidden="true"
    ></span>
    <span
      class="ink-sel-handle"
      style:transform={`translate3d(${safeW - 4}px, -4px, 0)`}
      style:visibility={frameState === 'confirmed' && corners.tr ? undefined : 'hidden'}
      aria-hidden="true"
    ></span>
    <span
      class="ink-sel-handle"
      style:transform={`translate3d(-4px, ${safeH - 4}px, 0)`}
      style:visibility={frameState === 'confirmed' && corners.bl ? undefined : 'hidden'}
      aria-hidden="true"
    ></span>
    <span
      class="ink-sel-handle"
      style:transform={`translate3d(${safeW - 4}px, ${safeH - 4}px, 0)`}
      style:visibility={frameState === 'confirmed' && corners.br ? undefined : 'hidden'}
      aria-hidden="true"
    ></span>
    <span
      class="ink-sel-handle"
      style:transform={`translate3d(${safeMidX - 4}px, -4px, 0)`}
      style:visibility={frameState === 'confirmed' && edges.top && resolvedMidX !== null ? undefined : 'hidden'}
      aria-hidden="true"
    ></span>
    <span
      class="ink-sel-handle"
      style:transform={`translate3d(${safeMidX - 4}px, ${safeH - 4}px, 0)`}
      style:visibility={frameState === 'confirmed' && edges.bottom && resolvedMidX !== null ? undefined : 'hidden'}
      aria-hidden="true"
    ></span>
    <span
      class="ink-sel-handle"
      style:transform={`translate3d(-4px, ${safeMidY - 4}px, 0)`}
      style:visibility={frameState === 'confirmed' && edges.left && resolvedMidY !== null ? undefined : 'hidden'}
      aria-hidden="true"
    ></span>
    <span
      class="ink-sel-handle"
      style:transform={`translate3d(${safeW - 4}px, ${safeMidY - 4}px, 0)`}
      style:visibility={frameState === 'confirmed' && edges.right && resolvedMidY !== null ? undefined : 'hidden'}
      aria-hidden="true"
    ></span>
  {/if}
</div>

<style>
  .ink-sel-scrim-layer {
    position: absolute;
    inset: 0;
    pointer-events: none;
    overflow: hidden;
    contain: strict;
  }

  .ink-sel-quad {
    position: absolute;
    background: var(--ink-scrim-fill, var(--ink-scrim-capture));
    pointer-events: none;
    will-change: transform;
  }

  .ink-sel-quad-top {
    left: 0;
    top: 0;
    width: 100%;
    height: 100px;
    transform-origin: 0 0;
  }

  .ink-sel-quad-bottom {
    inset: 0;
  }

  .ink-sel-quad-left {
    left: 0;
    top: 0;
    width: 100px;
    height: 100px;
    transform-origin: 0 0;
  }

  .ink-sel-quad-right {
    left: 0;
    top: 0;
    width: 100%;
    height: 100px;
    transform-origin: 0 0;
  }

  .ink-sel-corner-mask {
    position: absolute;
    left: 0;
    top: 0;
    pointer-events: none;
    overflow: visible;
  }

  .ink-sel-frame {
    position: absolute;
    left: 0;
    top: 0;
    box-sizing: border-box;
    pointer-events: none;
    transition: none;
  }

  .ink-sel-frame[data-live-region='true'] {
    width: 0;
    height: 0;
    overflow: visible;
    will-change: transform;
  }

  .ink-sel-edge {
    position: absolute;
    left: 0;
    top: 0;
    background: var(--ink-accent);
    pointer-events: none;
    transform-origin: 0 0;
    will-change: transform;
  }

  .ink-edge-t,
  .ink-edge-b {
    width: 100px;
    height: 1.5px;
  }

  .ink-edge-l,
  .ink-edge-r {
    width: 1.5px;
    height: 100px;
  }

  .ink-sel-frame[data-variant='window'][data-state='picking'],
  .ink-sel-frame[data-variant='window'][data-state='confirmed'] {
    border-style: solid;
    border-color: var(--ink-accent);
  }

  .ink-sel-frame[data-state='afterimage'] {
    box-shadow: inset 0 0 0 2px var(--ink-afterimage);
    border-radius: 2px;
    animation: ink-afterimage 400ms linear forwards;
  }

  .ink-sel-bracket {
    position: absolute;
    left: 0;
    top: 0;
    pointer-events: none;
    overflow: visible;
    will-change: transform;
  }

  .ink-sel-handle {
    position: absolute;
    left: 0;
    top: 0;
    width: 8px;
    height: 8px;
    border-radius: 2px;
    background: var(--ink-surface);
    border: 1.5px solid var(--ink-accent);
    box-sizing: border-box;
    will-change: transform;
  }

  /* 사슬 끝 튕김: 넓히기 끝은 바깥으로, 좁히기 끝은 안쪽으로 고리가 한 번 퍼지고 사라진다. */
  .ink-sel-bump {
    position: absolute;
    left: 0;
    top: 0;
    border-radius: 2px;
    pointer-events: none;
    animation: ink-sel-bump-out 220ms cubic-bezier(0.2, 0.7, 0.3, 1) both;
  }

  .ink-sel-bump[data-dir='in'] {
    animation-name: ink-sel-bump-in;
  }

  @keyframes ink-sel-bump-out {
    from {
      box-shadow: 0 0 0 0 var(--ink-accent);
      opacity: 0.9;
    }
    to {
      box-shadow: 0 0 0 10px var(--ink-accent);
      opacity: 0;
    }
  }

  @keyframes ink-sel-bump-in {
    from {
      box-shadow: inset 0 0 0 0 var(--ink-accent);
      opacity: 0.9;
    }
    to {
      box-shadow: inset 0 0 0 10px var(--ink-accent);
      opacity: 0;
    }
  }

  @media (prefers-reduced-motion: reduce) {
    .ink-sel-frame[data-state='afterimage'] {
      animation: none;
    }

    /* 움직임 없이 테두리를 한 번 밝혔다 끈다. */
    .ink-sel-bump,
    .ink-sel-bump[data-dir='in'] {
      animation: ink-sel-bump-flash 220ms linear both;
    }

    @keyframes ink-sel-bump-flash {
      from {
        box-shadow: inset 0 0 0 2px var(--ink-accent);
        opacity: 1;
      }
      to {
        box-shadow: inset 0 0 0 2px var(--ink-accent);
        opacity: 0;
      }
    }
  }

  @media (forced-colors: active) {
    .ink-sel-quad,
    .ink-sel-edge,
    .ink-sel-handle {
      forced-color-adjust: none;
    }
  }
</style>
