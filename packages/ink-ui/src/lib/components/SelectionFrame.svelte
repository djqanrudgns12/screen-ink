<script>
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
   *   label?: string,
   *   class?: string,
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
    label = undefined,
    class: className = '',
  } = $props();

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

  // 4-quad 비겹침 스크림 좌표(공유 경계)
  let qL = $derived(Math.max(0, x));
  let qT = $derived(Math.max(0, y));
  let qR = $derived(Math.max(qL, x + safeW));
  let qB = $derived(Math.max(qT, y + safeH));
  let qW = $derived(qR - qL);
  let qH = $derived(qB - qT);

  // 변 가운데 손잡이(이 모니터 클립 영역 안에 중앙점이 들어올 때만 표시)
  let resolvedMidX = $derived(
    midX === undefined ? (effW >= 48 ? safeW / 2 : null) : midX === null ? null : midX - x,
  );
  let resolvedMidY = $derived(
    midY === undefined ? (effH >= 48 ? safeH / 2 : null) : midY === null ? null : midY - y,
  );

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
    {#if qT > 0}
      <div class="ink-sel-quad ink-sel-quad-top" style:height={`${qT}px`}></div>
    {/if}
    <div class="ink-sel-quad ink-sel-quad-bottom" style:top={`${qB}px`}></div>
    {#if qL > 0 && qH > 0}
      <div
        class="ink-sel-quad ink-sel-quad-left"
        style:top={`${qT}px`}
        style:width={`${qL}px`}
        style:height={`${qH}px`}
      ></div>
    {/if}
    {#if qH > 0}
      <div
        class="ink-sel-quad ink-sel-quad-right"
        style:top={`${qT}px`}
        style:left={`${qR}px`}
        style:height={`${qH}px`}
      ></div>
    {/if}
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
  data-scrim={showScrim ? 'true' : undefined}
  data-instant={instant ? 'true' : undefined}
  style:transform={`translate3d(${x}px, ${y}px, 0)`}
  style:width={`${safeW}px`}
  style:height={`${safeH}px`}
  style:border-top-width={bTopW}
  style:border-right-width={bRightW}
  style:border-bottom-width={bBottomW}
  style:border-left-width={bLeftW}
  style:border-top-left-radius={rTL}
  style:border-top-right-radius={rTR}
  style:border-bottom-right-radius={rBR}
  style:border-bottom-left-radius={rBL}
>
  {#if showBorder}
    {#if edges.top}<span class="ink-sel-edge ink-edge-t" aria-hidden="true"></span>{/if}
    {#if edges.bottom}<span class="ink-sel-edge ink-edge-b" aria-hidden="true"></span>{/if}
    {#if edges.left}<span class="ink-sel-edge ink-edge-l" aria-hidden="true"></span>{/if}
    {#if edges.right}<span class="ink-sel-edge ink-edge-r" aria-hidden="true"></span>{/if}
  {/if}

  {#if frameState !== 'afterimage' && !isWindow && arm > 0}
    {#if corners.tl}
      <svg
        aria-hidden="true"
        class="ink-sel-bracket"
        width="20"
        height="20"
        viewBox="-2 -2 20 20"
        style:transform={`translate3d(${-offset - 2}px, ${-offset - 2}px, 0)`}
      >
        <path d={`M0 ${arm}V0H${arm}`} fill="none" stroke={bracketStroke} stroke-width="2.5" stroke-linecap="round" stroke-linejoin="round" />
      </svg>
    {/if}
    {#if corners.tr}
      <svg
        aria-hidden="true"
        class="ink-sel-bracket"
        width="20"
        height="20"
        viewBox="-16 -2 20 20"
        style:transform={`translate3d(${safeW + offset - 16}px, ${-offset - 2}px, 0)`}
      >
        <path d={`M${-arm} 0H0V${arm}`} fill="none" stroke={bracketStroke} stroke-width="2.5" stroke-linecap="round" stroke-linejoin="round" />
      </svg>
    {/if}
    {#if corners.br}
      <svg
        aria-hidden="true"
        class="ink-sel-bracket"
        width="20"
        height="20"
        viewBox="-16 -16 20 20"
        style:transform={`translate3d(${safeW + offset - 16}px, ${safeH + offset - 16}px, 0)`}
      >
        <path d={`M0 ${-arm}V0H${-arm}`} fill="none" stroke={bracketStroke} stroke-width="2.5" stroke-linecap="round" stroke-linejoin="round" />
      </svg>
    {/if}
    {#if corners.bl}
      <svg
        aria-hidden="true"
        class="ink-sel-bracket"
        width="20"
        height="20"
        viewBox="-2 -16 20 20"
        style:transform={`translate3d(${-offset - 2}px, ${safeH + offset - 16}px, 0)`}
      >
        <path d={`M${arm} 0H0V${-arm}`} fill="none" stroke={bracketStroke} stroke-width="2.5" stroke-linecap="round" stroke-linejoin="round" />
      </svg>
    {/if}
  {/if}

  {#if frameState === 'confirmed' && !isWindow}
    {#if corners.tl}
      <span class="ink-sel-handle" style:transform="translate3d(-4px, -4px, 0)" aria-hidden="true"></span>
    {/if}
    {#if corners.tr}
      <span class="ink-sel-handle" style:transform={`translate3d(${safeW - 4}px, -4px, 0)`} aria-hidden="true"></span>
    {/if}
    {#if corners.bl}
      <span class="ink-sel-handle" style:transform={`translate3d(-4px, ${safeH - 4}px, 0)`} aria-hidden="true"></span>
    {/if}
    {#if corners.br}
      <span class="ink-sel-handle" style:transform={`translate3d(${safeW - 4}px, ${safeH - 4}px, 0)`} aria-hidden="true"></span>
    {/if}
    {#if edges.top && resolvedMidX !== null}
      <span class="ink-sel-handle" style:transform={`translate3d(${resolvedMidX - 4}px, -4px, 0)`} aria-hidden="true"></span>
    {/if}
    {#if edges.bottom && resolvedMidX !== null}
      <span class="ink-sel-handle" style:transform={`translate3d(${resolvedMidX - 4}px, ${safeH - 4}px, 0)`} aria-hidden="true"></span>
    {/if}
    {#if edges.left && resolvedMidY !== null}
      <span class="ink-sel-handle" style:transform={`translate3d(-4px, ${resolvedMidY - 4}px, 0)`} aria-hidden="true"></span>
    {/if}
    {#if edges.right && resolvedMidY !== null}
      <span class="ink-sel-handle" style:transform={`translate3d(${safeW - 4}px, ${resolvedMidY - 4}px, 0)`} aria-hidden="true"></span>
    {/if}
  {/if}
</div>

<style>
  .ink-sel-scrim-layer {
    position: absolute;
    inset: 0;
    pointer-events: none;
    overflow: hidden;
  }

  .ink-sel-quad {
    position: absolute;
    background: var(--ink-scrim-fill, var(--ink-scrim-capture));
    pointer-events: none;
  }

  .ink-sel-quad-top {
    left: 0;
    right: 0;
    top: 0;
  }

  .ink-sel-quad-bottom {
    left: 0;
    right: 0;
    bottom: 0;
  }

  .ink-sel-quad-left {
    left: 0;
  }

  .ink-sel-quad-right {
    right: 0;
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

  .ink-sel-edge {
    position: absolute;
    background: var(--ink-accent);
    pointer-events: none;
  }

  .ink-edge-t {
    left: 0;
    right: 0;
    top: 0;
    height: 1.5px;
  }

  .ink-edge-b {
    left: 0;
    right: 0;
    bottom: 0;
    height: 1.5px;
  }

  .ink-edge-l {
    left: 0;
    top: 0;
    bottom: 0;
    width: 1.5px;
  }

  .ink-edge-r {
    right: 0;
    top: 0;
    bottom: 0;
    width: 1.5px;
  }

  .ink-sel-frame[data-variant='window'][data-state='picking'],
  .ink-sel-frame[data-variant='window'][data-state='confirmed'] {
    border-style: solid;
    border-color: var(--ink-accent);
  }

  .ink-sel-frame[data-state='afterimage'] {
    outline: 2px solid var(--ink-afterimage);
    border-radius: 2px;
    animation: ink-afterimage 400ms linear forwards;
  }

  .ink-sel-bracket {
    position: absolute;
    left: 0;
    top: 0;
    pointer-events: none;
    overflow: visible;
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
  }
</style>
