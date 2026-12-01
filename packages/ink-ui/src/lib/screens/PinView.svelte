<script>
  import { tick } from 'svelte';
  import { DRAG_START_PX, anchorOf, nextOpacity } from '../models/pin.js';
  import { normalizeImageFrame, normalizePinTheme, resolveEffectiveImageFrame } from '../models/pinThemes.js';
  import { createKeyThrottle, trackUi } from '../models/telemetryUi.js';
  import { syncLang, t } from '../i18n/index.svelte.js';

  const pinTelemetryThrottle = createKeyThrottle(10_000);

  /**
   * 클립보드 붙이기 / 화면 고정 창(이미지 · 색상 카드 · 텍스트 카드 · 7종 맥 감성 테마).
   * R-CAP-29 및 전역 `pin`/`pinToggle` 공통 뷰(2계층 DOM: `.ink-pin-stage` + `.ink-pin-chrome`).
   * @type {{
   *   client: import('@screen-ink/client').InkClient,
   *   pinId?: number,
   * }}
   */
  let { client, pinId = 0 } = $props();

  /** @type {import('@screen-ink/client').PinView | null} */
  let info = $state(null);
  let platform = $state('windows');
  let opacity = $state(100);
  let tip = $state('');
  let hover = $state(false);
  let copiedField = $state('');
  let fitSent = false;
  let textReady = $state(false);
  let reflowTargetRev = $state(0);
  let lastReflowRev = 0;
  /** @type {{themeId: import('@screen-ink/client').PinThemeId, imageFrame: import('@screen-ink/client').PinImageFrame, layoutRev: number} | null} */
  let pendingStyle = null;
  /** @type {HTMLDivElement | null} */
  let measureEl = $state(null);
  /** @type {HTMLDivElement | null} */
  let reflowMeasureEl = $state(null);
  /** @type {number | undefined} */
  let tipTimer;
  /** @type {number | undefined} */
  let copiedTimer;
  /** @type {{ x: number, y: number } | null} */
  let down = null;

  let isMac = $derived(platform === 'macos');
  let themeId = $derived(normalizePinTheme(info?.themeId));
  let imageFrame = $derived(normalizeImageFrame(info?.imageFrame));
  let effectiveImageFrame = $derived(
    info?.kind === 'image' ? resolveEffectiveImageFrame(themeId, imageFrame) : 'theme',
  );
  let isFramedImage = $derived(info?.kind === 'image' && effectiveImageFrame === 'theme');
  let showStudioBar = $derived(
    Boolean(info) && themeId === 'studio-window' && (info.kind !== 'image' || isFramedImage),
  );
  let studioKindLabel = $derived(info ? t(`pin.view.studioKind.${info.kind}`) : '');
  let logicalW = $derived(info ? (info.baseW * info.zoom) / 100 : 0);
  let logicalH = $derived(info ? (info.baseH * info.zoom) / 100 : 0);
  let tinyImage = $derived(info?.kind === 'image' && !isFramedImage && (logicalW < 36 || logicalH < 36));
  let showHint = $derived(
    hover &&
      info?.kind === 'image' &&
      !tinyImage &&
      Math.max(logicalW, 0) >= 180 &&
      Math.max(logicalH, 0) >= 72,
  );
  let ariaLabel = $derived(
    info?.kind === 'color'
      ? t('pin.view.colorAria', { hex: info.hex })
      : info?.kind === 'text'
        ? t('pin.view.textAria')
        : t('pin.view.aria'),
  );

  function flash(msg) {
    tip = msg;
    clearTimeout(tipTimer);
    tipTimer = setTimeout(() => {
      tip = '';
    }, 1100);
  }

  function flashCopied(field, msg) {
    copiedField = field;
    flash(msg);
    clearTimeout(copiedTimer);
    copiedTimer = setTimeout(() => {
      copiedField = '';
    }, 1200);
  }

  /** @param {{themeId: import('@screen-ink/client').PinThemeId, imageFrame: import('@screen-ink/client').PinImageFrame, layoutRev: number}} ev */
  function applyStyleEvent(ev) {
    if (!info) {
      if (!pendingStyle || ev.layoutRev >= pendingStyle.layoutRev) {
        pendingStyle = ev;
      }
      return;
    }
    const curRev = info.layoutRev ?? 0;
    if (ev.layoutRev < curRev) return;
    const prevTheme = normalizePinTheme(info.themeId);
    info = {
      ...info,
      themeId: ev.themeId,
      imageFrame: ev.imageFrame,
      layoutRev: ev.layoutRev,
    };
    if (info.kind === 'text' && !info.awaitFit && prevTheme !== ev.themeId && ev.layoutRev > lastReflowRev) {
      lastReflowRev = ev.layoutRev;
      reflowTargetRev = ev.layoutRev;
    }
  }

  function clampedTextSize(el) {
    const rect = el.getBoundingClientRect();
    return {
      w: Math.min(480, Math.max(120, Math.ceil(rect.width))),
      h: Math.min(420, Math.max(44, Math.ceil(rect.height))),
    };
  }

  $effect(() => {
    let alive = true;
    fitSent = false;
    textReady = false;
    reflowTargetRev = 0;
    lastReflowRev = 0;
    pendingStyle = null;

    const unsub = client.subscribe((ev) => {
      if (!alive || ev?.type !== 'pinStyle' || Number(ev.id) !== Number(pinId)) return;
      applyStyleEvent({
        themeId: normalizePinTheme(ev.themeId),
        imageFrame: normalizeImageFrame(ev.imageFrame),
        layoutRev: Number(ev.layoutRev ?? 0),
      });
    });

    client.getState().then((s) => {
      if (!alive) return;
      platform = s.platform ?? 'windows';
      syncLang(s);
    });

    client.pinInfo(pinId).then((v) => {
      if (!alive) return;
      if (!v) {
        client.pinAction(pinId, 'close').catch(() => {});
        return;
      }
      let initial = {
        ...v,
        themeId: normalizePinTheme(v.themeId),
        imageFrame: normalizeImageFrame(v.imageFrame),
        layoutRev: Number(v.layoutRev ?? 1),
      };
      if (pendingStyle && pendingStyle.layoutRev >= initial.layoutRev) {
        initial = {
          ...initial,
          themeId: pendingStyle.themeId,
          imageFrame: pendingStyle.imageFrame,
          layoutRev: pendingStyle.layoutRev,
        };
      }
      pendingStyle = null;
      info = initial;
      textReady = initial.kind !== 'text' || !initial.awaitFit;
    });

    return () => {
      alive = false;
      unsub?.();
      clearTimeout(tipTimer);
      clearTimeout(copiedTimer);
    };
  });

  // 초기 텍스트 핀 1회 DOM 실측(`pinFit`)
  $effect(() => {
    if (!info || info.kind !== 'text' || !info.awaitFit || fitSent || !measureEl) return;
    let alive = true;
    /** @type {ReturnType<typeof setTimeout> | undefined} */
    let fitTimer;
    const fontsReady =
      typeof document !== 'undefined' && document.fonts?.ready
        ? document.fonts.ready.catch(() => {})
        : Promise.resolve();
    (async () => {
      await tick();
      await Promise.race([fontsReady, new Promise((r) => setTimeout(r, 150))]);
      if (!alive || fitSent || !measureEl) return;
      // 숨긴 창(WKWebView/WebView2)은 rAF가 정지할 수 있으므로 setTimeout으로 다음 레이아웃 턴에 실측한다.
      fitTimer = setTimeout(() => {
        if (!alive || fitSent || !measureEl) return;
        const { w, h } = clampedTextSize(measureEl);
        fitSent = true;
        Promise.resolve(client.pinFit?.(pinId, w, h))
          .then(() => client.pinInfo(pinId))
          .then((fresh) => {
            if (!alive) return;
            if (fresh) {
              const latest = {
                ...fresh,
                themeId: normalizePinTheme(fresh.themeId),
                imageFrame: normalizeImageFrame(fresh.imageFrame),
                layoutRev: Number(fresh.layoutRev ?? 1),
              };
              const curRev = info?.layoutRev ?? 0;
              if (latest.layoutRev < curRev && info) {
                info = {
                  ...latest,
                  themeId: normalizePinTheme(info.themeId),
                  imageFrame: normalizeImageFrame(info.imageFrame),
                  layoutRev: curRev,
                };
              } else {
                info = latest;
              }
            } else if (info && info.kind === 'text') {
              info = { ...info, baseW: w, baseH: h, awaitFit: false };
            }
            textReady = true;
          })
          .catch((err) => {
            console.error('pinFit failed:', err);
            if (!alive) return;
            if (info && info.kind === 'text') {
              info = { ...info, baseW: w, baseH: h, awaitFit: false };
            }
            textReady = true;
          });
      }, 0);
    })();
    return () => {
      alive = false;
      clearTimeout(fitTimer);
    };
  });

  // 설정 변경으로 텍스트 카드 테마가 바뀔 때 기존 화면을 가리지 않고 별도 hidden DOM으로 재측정(`pinReflow`)
  $effect(() => {
    const rev = reflowTargetRev;
    if (!rev || !info || info.kind !== 'text' || info.awaitFit || !reflowMeasureEl) return;
    let alive = true;
    /** @type {ReturnType<typeof setTimeout> | undefined} */
    let reflowTimer;
    const fontsReady =
      typeof document !== 'undefined' && document.fonts?.ready
        ? document.fonts.ready.catch(() => {})
        : Promise.resolve();
    (async () => {
      await tick();
      await Promise.race([fontsReady, new Promise((r) => setTimeout(r, 120))]);
      if (!alive || !reflowMeasureEl || reflowTargetRev !== rev) return;
      reflowTimer = setTimeout(async () => {
        if (!alive || !reflowMeasureEl || reflowTargetRev !== rev) return;
        const { w, h } = clampedTextSize(reflowMeasureEl);
        try {
          await client.pinReflow?.(pinId, rev, w, h);
        } catch (err) {
          console.error('pinReflow failed:', err);
        }
        if (!alive || reflowTargetRev !== rev) return;
        if (info && info.kind === 'text' && (info.layoutRev ?? 0) === rev) {
          info = { ...info, baseW: w, baseH: h };
        }
        reflowTargetRev = 0;
      }, 0);
    })();
    return () => {
      alive = false;
      clearTimeout(reflowTimer);
    };
  });

  function onPointerDown(e) {
    if (e.button === 0) down = { x: e.clientX, y: e.clientY };
  }

  function onPointerMove(e) {
    if (!hover) hover = true;
    if (!down) return;
    if (Math.hypot(e.clientX - down.x, e.clientY - down.y) >= DRAG_START_PX) {
      down = null;
      client.pinAction(pinId, 'drag').catch(() => {});
    }
  }

  function onPointerUp() {
    down = null;
  }

  function onContextMenu(e) {
    e.preventDefault();
    client.pinAction(pinId, 'menu').catch(() => {});
  }

  async function onWheel(e) {
    if (!info) return;
    e.preventDefault();
    const dy = e.deltaY < 0 ? -1 : e.deltaY > 0 ? 1 : 0;
    if (!dy) return;
    const mod = isMac ? e.metaKey || e.ctrlKey : e.ctrlKey;
    if (mod) {
      opacity = nextOpacity(opacity, dy);
      flash(t('pin.view.opacity', { pct: opacity }));
      if (pinTelemetryThrottle.shouldTrack('opacity')) {
        trackUi(client, 'pin_action', { action: 'opacity' });
      }
      return;
    }
    const rect = e.currentTarget.getBoundingClientRect();
    const { fx, fy } = anchorOf(e.clientX - rect.left, e.clientY - rect.top, rect.width, rect.height);
    const next = await client.pinZoom(pinId, dy, fx, fy);
    if (typeof next === 'number') {
      info = { ...info, zoom: next };
      flash(`${next}%`);
      if (pinTelemetryThrottle.shouldTrack('zoom')) {
        trackUi(client, 'pin_action', { action: 'zoom' });
      }
    }
  }

  async function onKeyDown(e) {
    if (!info) return;
    if (e.key === 'Escape') {
      e.preventDefault();
      client.pinAction(pinId, 'close').catch(() => {});
      return;
    }
    const mod = isMac ? e.metaKey : e.ctrlKey;
    if (!mod) return;
    if (e.code === 'KeyW') {
      e.preventDefault();
      client.pinAction(pinId, 'close').catch(() => {});
    } else if (e.code === 'KeyC') {
      e.preventDefault();
      try {
        await client.pinAction(pinId, 'copy');
        flashCopied('copy', t('pin.view.copied'));
      } catch {
        flash(t('pin.view.copyFailed'));
      }
    } else if (e.code === 'KeyS' && info.kind === 'image') {
      e.preventDefault();
      client.pinAction(pinId, 'save').catch(() => {});
    }
  }

  async function copyAction(action, field, e) {
    e?.stopPropagation();
    try {
      await client.pinAction(pinId, action);
      flashCopied(field, t('pin.view.copied'));
    } catch {
      flash(t('pin.view.copyFailed'));
    }
  }

  function closePin(e) {
    e?.stopPropagation();
    client.pinAction(pinId, 'close').catch(() => {});
  }
</script>

<svelte:window onkeydown={onKeyDown} />

{#snippet studioBar()}
  <div class="ink-pin-studio-bar">
    <span class="ink-pin-studio-dots" aria-hidden="true">
      <span class="ink-pin-studio-dot ink-pin-studio-dot-pin"></span>
      <span class="ink-pin-studio-dot"></span>
      <span class="ink-pin-studio-dot"></span>
    </span>
    <span class="ink-pin-studio-title">{studioKindLabel}</span>
    <span class="ink-pin-studio-actions">
      <button
        type="button"
        class="ink-pin-studio-btn ink-focus"
        aria-label={t('pin.view.copyAria')}
        onpointerdown={(e) => e.stopPropagation()}
        ondblclick={(e) => e.stopPropagation()}
        onclick={(e) => copyAction('copy', 'studio', e)}
      >
        {#if copiedField === 'studio'}
          ✓
        {:else}
          <svg viewBox="0 0 16 16" width="10" height="10" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
            <rect x="5.5" y="5.5" width="7" height="7" rx="1.4" />
            <path d="M3.5 10.5v-6a1 1 0 0 1 1-1h6" />
          </svg>
        {/if}
      </button>
      <button
        type="button"
        class="ink-pin-studio-btn ink-pin-studio-close ink-focus"
        aria-label={t('pin.view.closeAria')}
        onpointerdown={(e) => e.stopPropagation()}
        ondblclick={(e) => e.stopPropagation()}
        onclick={closePin}
      >
        <span aria-hidden="true">×</span>
      </button>
    </span>
  </div>
{/snippet}

{#snippet textCardContent(textInfo)}
  {#if showStudioBar}
    {@render studioBar()}
    <div class="ink-pin-text-inner">
      <div class="ink-pin-text-body">{textInfo.text}</div>
      {#if textInfo.truncatedLines > 0 || textInfo.truncatedChars}
        <div class="ink-pin-text-foot">
          {textInfo.truncatedLines > 0
            ? t('pin.view.moreLines', { n: textInfo.truncatedLines })
            : t('pin.view.truncatedChars')}
        </div>
      {/if}
    </div>
  {:else}
    <div class="ink-pin-text-head">
      <span class="ink-pin-accent-dot"></span>
      <span class="ink-pin-card-tag">NOTE</span>
    </div>
    <div class="ink-pin-text-body">{textInfo.text}</div>
    {#if textInfo.truncatedLines > 0 || textInfo.truncatedChars}
      <div class="ink-pin-text-foot">
        {textInfo.truncatedLines > 0
          ? t('pin.view.moreLines', { n: textInfo.truncatedLines })
          : t('pin.view.truncatedChars')}
      </div>
    {/if}
  {/if}
{/snippet}

{#if info}
  <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
  <div
    class="ink-pin-root"
    class:ink-pin-alpha={info.kind === 'image' && info.hasAlpha && !isFramedImage}
    class:ink-pin-image-auto={info.kind === 'image' && !info.hasAlpha && effectiveImageFrame === 'auto'}
    class:ink-pin-image-none={info.kind === 'image' && effectiveImageFrame === 'none'}
    class:ink-pin-card-kind={info.kind !== 'image' || isFramedImage}
    data-pin-theme={themeId}
    data-pin-image-frame={effectiveImageFrame}
    style:opacity={opacity / 100}
    role="region"
    aria-label={ariaLabel}
    onpointerenter={() => { hover = true; }}
    onpointerleave={() => { hover = false; down = null; }}
    onpointerdown={onPointerDown}
    onpointermove={onPointerMove}
    onpointerup={onPointerUp}
    ondblclick={() => client.pinAction(pinId, 'close').catch(() => {})}
    oncontextmenu={onContextMenu}
    onwheel={onWheel}
  >
    {#if info.kind === 'text' && info.awaitFit && !textReady}
      <div
        class="ink-pin-text-card ink-pin-text-measure"
        class:ink-pin-studio-card={showStudioBar}
        bind:this={measureEl}
        aria-hidden="true"
      >
        {@render textCardContent(info)}
      </div>
    {:else}
      <div class="ink-pin-stage">
        {#if info.kind === 'image'}
          {#if isFramedImage}
            <div class="ink-pin-framed-card" class:ink-pin-studio-card={showStudioBar}>
              {#if showStudioBar}
                {@render studioBar()}
              {/if}
              <div class="ink-pin-image-frame-wrap">
                <div class="ink-pin-image-slot" class:ink-pin-slot-alpha={info.hasAlpha}>
                  {#if info.url}
                    <img class="ink-pin-img-contain" src={info.url} alt="" draggable="false" />
                  {:else}
                    <div class="ink-pin-placeholder"></div>
                  {/if}
                </div>
              </div>
            </div>
          {:else if tinyImage}
            <div class="ink-pin-tiny-wrap">
              {#if info.url}
                <img
                  class="ink-pin-tiny-img"
                  src={info.url}
                  alt=""
                  draggable="false"
                  style:width="{logicalW}px"
                  style:height="{logicalH}px"
                />
              {:else}
                <div class="ink-pin-placeholder ink-pin-tiny-img" style:width="{logicalW}px" style:height="{logicalH}px"></div>
              {/if}
            </div>
          {:else if info.url}
            <img class="ink-pin-img" src={info.url} alt="" draggable="false" />
          {:else}
            <div class="ink-pin-placeholder"></div>
          {/if}
        {:else if info.kind === 'color'}
          <div
            class="ink-pin-scale-wrap"
            style:width="{info.baseW}px"
            style:height="{info.baseH}px"
            style:transform="scale({info.zoom / 100})"
          >
            <div class="ink-pin-color-card" class:ink-pin-studio-card={showStudioBar}>
              {#if showStudioBar}
                {@render studioBar()}
              {/if}
              <div class="ink-pin-swatch-checker">
                <div class="ink-pin-swatch-fill" style:background-color={info.hex}>
                  {#if info.a < 255}
                    <span class="ink-pin-alpha-chip">{Math.round((info.a / 255) * 100)}%</span>
                  {/if}
                </div>
              </div>
              <div class="ink-pin-color-meta">
                <button
                  type="button"
                  class="ink-pin-color-btn ink-pin-hex-row"
                  aria-label={t('pin.view.copyHexAria', { hex: info.hex })}
                  onpointerdown={(e) => e.stopPropagation()}
                  ondblclick={(e) => e.stopPropagation()}
                  onclick={(e) => copyAction('copy', 'hex', e)}
                >
                  <span class="ink-pin-hex">{info.hex}</span>
                  <span class="ink-pin-copy-tag">{copiedField === 'hex' ? '✓' : 'HEX'}</span>
                </button>
                <button
                  type="button"
                  class="ink-pin-color-btn ink-pin-rgb-row"
                  aria-label={t('pin.view.copyRgbAria', { rgb: info.rgb })}
                  onpointerdown={(e) => e.stopPropagation()}
                  ondblclick={(e) => e.stopPropagation()}
                  onclick={(e) => copyAction('copyRgb', 'rgb', e)}
                >
                  <span class="ink-pin-rgb">{info.rgb}</span>
                  {#if copiedField === 'rgb'}
                    <span class="ink-pin-copy-tag">✓</span>
                  {/if}
                </button>
              </div>
            </div>
          </div>
        {:else}
          <div
            class="ink-pin-scale-wrap"
            style:width="{info.baseW}px"
            style:height="{info.baseH}px"
            style:transform="scale({info.zoom / 100})"
          >
            <div class="ink-pin-text-card" class:ink-pin-studio-card={showStudioBar}>
              {@render textCardContent(info)}
            </div>
          </div>
          {#if reflowTargetRev > 0}
            <div
              class="ink-pin-text-card ink-pin-text-measure"
              class:ink-pin-studio-card={showStudioBar}
              bind:this={reflowMeasureEl}
              aria-hidden="true"
            >
              {@render textCardContent(info)}
            </div>
          {/if}
        {/if}
      </div>

      <div class="ink-pin-chrome" class:ink-pin-chrome-visible={hover || Boolean(tip)}>
        {#if tip}
          <span class="ink-pin-tip">{tip}</span>
        {/if}
        {#if !showStudioBar}
          <button
            type="button"
            class="ink-pin-close ink-focus"
            aria-label={t('pin.view.closeAria')}
            onpointerdown={(e) => e.stopPropagation()}
            ondblclick={(e) => e.stopPropagation()}
            onclick={closePin}
          >
            <span aria-hidden="true">×</span>
          </button>
        {/if}
      </div>

      {#if showHint}
        <div class="ink-pin-hint">{t('pin.view.hint')}</div>
      {/if}
    {/if}
  </div>
{/if}

<style>
  :global(html), :global(body) {
    background: transparent !important;
    margin: 0;
    padding: 0;
    width: 100%;
    height: 100%;
    overflow: hidden;
  }

  .ink-pin-root {
    position: relative;
    width: 100%;
    height: 100%;
    user-select: none;
    cursor: grab;
    overflow: hidden;
    box-sizing: border-box;
    background: transparent;
  }

  /* 불투명 이미지 auto 프레임: 라운드 + 광학 1px 인셋 림 */
  .ink-pin-image-auto {
    border-radius: 8px;
  }

  .ink-pin-image-auto::after {
    content: '';
    position: absolute;
    inset: 0;
    border-radius: 8px;
    box-shadow: inset 0 0 0 1px var(--ink-pt-rim);
    pointer-events: none;
  }

  .ink-pin-alpha::after {
    content: '';
    position: absolute;
    inset: 0;
    border: 1px dashed transparent;
    pointer-events: none;
    transition: border-color var(--ink-t-fast) var(--ink-ease);
  }

  .ink-pin-alpha:hover::after {
    border-color: var(--ink-pt-alpha-hover);
  }

  .ink-pin-root:active {
    cursor: grabbing;
  }

  .ink-pin-stage {
    position: relative;
    width: 100%;
    height: 100%;
    overflow: hidden;
  }

  .ink-pin-scale-wrap {
    transform-origin: 0 0;
    box-sizing: border-box;
  }

  .ink-pin-img {
    display: block;
    width: 100%;
    height: 100%;
    object-fit: fill;
  }

  .ink-pin-tiny-wrap {
    width: 100%;
    height: 100%;
    display: flex;
    align-items: center;
    justify-content: center;
  }

  .ink-pin-tiny-img {
    display: block;
    flex: none;
    object-fit: fill;
  }

  .ink-pin-placeholder {
    width: 100%;
    height: 100%;
    background: var(--ink-pt-checker-bg);
  }

  /* 공통 테마 카드 표면 & Butter Note 상단 골드바 */
  .ink-pin-framed-card,
  .ink-pin-color-card,
  .ink-pin-text-card {
    position: relative;
    width: 100%;
    height: 100%;
    display: flex;
    flex-direction: column;
    border-radius: var(--ink-pt-radius);
    overflow: hidden;
    background: var(--ink-pt-surface);
    border: 1px solid var(--ink-pt-border);
    box-shadow: var(--ink-pt-inset);
    backdrop-filter: blur(var(--ink-pt-blur));
    -webkit-backdrop-filter: blur(var(--ink-pt-blur));
    box-sizing: border-box;
  }

  .ink-pin-root[data-pin-theme='butter-note'] .ink-pin-framed-card::before,
  .ink-pin-root[data-pin-theme='butter-note'] .ink-pin-color-card::before,
  .ink-pin-root[data-pin-theme='butter-note'] .ink-pin-text-card::before {
    content: '';
    position: absolute;
    top: 0;
    left: 0;
    right: 0;
    height: 3px;
    background: var(--ink-pt-gold-bar);
    z-index: 3;
    pointer-events: none;
  }

  /* Studio Window 25px 미니 유틸리티 창 헤더 */
  .ink-pin-studio-card {
    padding: 0 !important;
    gap: 0 !important;
  }

  .ink-pin-studio-bar {
    height: 25px;
    flex: none;
    padding: 0 7px 0 9px;
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 6px;
    background: var(--ink-pt-studio-bg);
    border-bottom: 1px solid var(--ink-pt-studio-border);
    box-sizing: border-box;
  }

  .ink-pin-studio-dots {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    flex: none;
  }

  .ink-pin-studio-dot {
    width: 6.5px;
    height: 6.5px;
    border-radius: 50%;
    background: var(--ink-pt-studio-dot);
  }

  .ink-pin-studio-dot-pin {
    background: var(--ink-pt-studio-dot-pin);
    box-shadow: var(--ink-pt-studio-dot-glow);
  }

  .ink-pin-studio-title {
    font-family: var(--ink-font-mono);
    font-size: 9.5px;
    font-weight: 600;
    letter-spacing: 0.06em;
    color: var(--ink-pt-studio-title);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .ink-pin-studio-actions {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    flex: none;
  }

  .ink-pin-studio-btn {
    height: 16px;
    min-width: 16px;
    padding: 0 4px;
    border: 0;
    border-radius: 999px;
    background: var(--ink-pt-studio-btn-bg);
    color: var(--ink-pt-studio-btn-fg);
    font-family: var(--ink-font-mono);
    font-size: 9px;
    font-weight: 600;
    line-height: 1;
    cursor: pointer;
    display: inline-grid;
    place-items: center;
    transition: background var(--ink-t-fast) var(--ink-ease), color var(--ink-t-fast) var(--ink-ease);
  }

  .ink-pin-studio-btn:hover {
    background: var(--ink-pt-studio-btn-hover-bg);
    color: var(--ink-pt-studio-btn-hover-fg);
  }

  .ink-pin-studio-close {
    font-family: inherit;
    font-size: 11px;
    padding: 0;
  }

  .ink-pin-studio-close:hover {
    background: var(--ink-pt-close-hover-bg);
    color: var(--ink-pt-close-hover-fg);
  }

  /* 이미지 테마 프레임 래퍼 (비율 보존 contain) */
  .ink-pin-image-frame-wrap {
    flex: 1;
    min-height: 0;
    min-width: 0;
    padding: 4px;
    display: flex;
    box-sizing: border-box;
  }

  .ink-pin-image-slot {
    flex: 1;
    min-height: 0;
    min-width: 0;
    display: flex;
    align-items: center;
    justify-content: center;
    border-radius: 7px;
    overflow: hidden;
    border: 1px solid var(--ink-pt-hair);
    background: transparent;
  }

  .ink-pin-slot-alpha {
    background-color: var(--ink-pt-checker-bg);
    background-image:
      linear-gradient(45deg, var(--ink-pt-checker-cell) 25%, transparent 25%),
      linear-gradient(-45deg, var(--ink-pt-checker-cell) 25%, transparent 25%),
      linear-gradient(45deg, transparent 75%, var(--ink-pt-checker-cell) 75%),
      linear-gradient(-45deg, transparent 75%, var(--ink-pt-checker-cell) 75%);
    background-size: 12px 12px;
    background-position: 0 0, 0 6px, 6px -6px, -6px 0;
  }

  .ink-pin-img-contain {
    display: block;
    max-width: 100%;
    max-height: 100%;
    width: auto;
    height: auto;
    object-fit: contain;
  }

  /* 색상 카드 (240×124) */
  .ink-pin-swatch-checker {
    position: relative;
    height: 60px;
    flex: none;
    background-color: var(--ink-pt-checker-bg);
    background-image:
      linear-gradient(45deg, var(--ink-pt-checker-cell) 25%, transparent 25%),
      linear-gradient(-45deg, var(--ink-pt-checker-cell) 25%, transparent 25%),
      linear-gradient(45deg, transparent 75%, var(--ink-pt-checker-cell) 75%),
      linear-gradient(-45deg, transparent 75%, var(--ink-pt-checker-cell) 75%);
    background-size: 12px 12px;
    background-position: 0 0, 0 6px, 6px -6px, -6px 0;
  }

  .ink-pin-studio-card .ink-pin-swatch-checker {
    height: 46px;
  }

  .ink-pin-swatch-fill {
    position: relative;
    width: 100%;
    height: 100%;
    box-shadow: var(--ink-pt-swatch-inset);
  }

  .ink-pin-alpha-chip {
    position: absolute;
    left: 8px;
    bottom: 6px;
    padding: 1px 6px;
    border-radius: 999px;
    background: var(--ink-pt-pill-bg);
    color: var(--ink-pt-pill-fg);
    font-family: var(--ink-font-mono);
    font-size: 10px;
    font-weight: 600;
  }

  .ink-pin-color-meta {
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
    justify-content: center;
    gap: 2px;
    padding: 8px 11px 9px;
    border-top: 1px solid var(--ink-pt-hair);
    background: var(--ink-pt-meta-bg);
  }

  .ink-pin-studio-card .ink-pin-color-meta {
    padding: 5px 10px 6px;
  }

  .ink-pin-color-btn {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    width: 100%;
    border: 0;
    padding: 2px 4px;
    margin: 0 -4px;
    border-radius: 5px;
    background: transparent;
    color: inherit;
    text-align: left;
    cursor: pointer;
    transition: background var(--ink-t-fast) var(--ink-ease);
  }

  .ink-pin-color-btn:hover {
    background: var(--ink-pt-hover-bg);
  }

  .ink-pin-hex {
    font-family: var(--ink-font-mono);
    font-size: 14px;
    font-weight: 700;
    letter-spacing: 0.02em;
    color: var(--ink-pt-ink);
    line-height: 1.2;
  }

  .ink-pin-rgb {
    font-family: var(--ink-font-mono);
    font-size: 11px;
    color: var(--ink-pt-ink-sub);
    line-height: 1.2;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .ink-pin-copy-tag {
    font-family: var(--ink-font-mono);
    font-size: 9.5px;
    font-weight: 600;
    letter-spacing: 0.04em;
    color: var(--ink-pt-chip-fg);
    padding: 1px 5px;
    border-radius: 4px;
    background: var(--ink-pt-chip-bg);
  }

  /* 텍스트 노트 카드 */
  .ink-pin-text-card {
    gap: 6px;
    padding: 11px 13px 12px;
    color: var(--ink-pt-ink);
  }

  .ink-pin-text-inner {
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
    gap: 6px;
    padding: 9px 13px 11px;
    box-sizing: border-box;
    overflow: hidden;
  }

  .ink-pin-text-measure {
    position: fixed;
    top: 0;
    left: 0;
    width: max-content;
    height: auto;
    min-width: 120px;
    max-width: 480px;
    max-height: 420px;
    visibility: hidden;
    pointer-events: none;
  }

  .ink-pin-text-measure .ink-pin-text-body,
  .ink-pin-text-measure .ink-pin-text-inner {
    flex: none;
    overflow: visible;
  }

  .ink-pin-text-head {
    display: flex;
    align-items: center;
    gap: 6px;
    flex: none;
  }

  .ink-pin-accent-dot {
    width: 6.5px;
    height: 6.5px;
    border-radius: 50%;
    background: var(--ink-pt-accent);
    box-shadow: var(--ink-pt-dot-glow);
    flex: none;
  }

  .ink-pin-card-tag {
    font-family: var(--ink-font-mono);
    font-size: 9.5px;
    font-weight: 600;
    letter-spacing: 0.08em;
    color: var(--ink-pt-ink-muted);
  }

  .ink-pin-text-body {
    font-family: var(--ink-font-body);
    font-size: 13px;
    line-height: 1.52;
    color: var(--ink-pt-ink);
    white-space: pre-wrap;
    word-break: break-word;
    overflow: hidden;
    flex: 1;
    min-height: 0;
  }

  .ink-pin-text-foot {
    flex: none;
    padding-top: 5px;
    border-top: 1px solid var(--ink-pt-hair);
    font-size: 10.5px;
    color: var(--ink-pt-ink-muted);
  }

  /* Layer 2: Floating overlay chrome (never scaled/clipped) */
  .ink-pin-chrome {
    position: absolute;
    top: 7px;
    right: 7px;
    display: flex;
    align-items: center;
    gap: 5px;
    opacity: 0;
    pointer-events: none;
    transition: opacity var(--ink-t-fast) var(--ink-ease);
    z-index: 4;
  }

  .ink-pin-chrome-visible,
  .ink-pin-root:hover .ink-pin-chrome,
  .ink-pin-root:focus-within .ink-pin-chrome {
    opacity: 1;
    pointer-events: auto;
  }

  .ink-pin-close {
    width: 22px;
    height: 22px;
    padding: 0;
    border: 1px solid var(--ink-pt-pill-border);
    border-radius: 50%;
    background: var(--ink-pt-pill-bg);
    color: var(--ink-pt-pill-fg);
    font-size: 14px;
    line-height: 1;
    cursor: pointer;
    pointer-events: auto;
    display: grid;
    place-items: center;
    backdrop-filter: blur(8px);
    transition: background var(--ink-t-fast) var(--ink-ease), transform var(--ink-t-fast) var(--ink-ease);
  }

  .ink-pin-close:hover {
    background: var(--ink-pt-close-hover-bg);
    color: var(--ink-pt-close-hover-fg);
    transform: scale(1.06);
  }

  .ink-pin-tip {
    padding: 3px 8px;
    border-radius: 999px;
    background: var(--ink-pt-pill-bg);
    border: 1px solid var(--ink-pt-pill-border);
    color: var(--ink-pt-pill-fg);
    font-family: var(--ink-font-mono);
    font-size: 11px;
    font-weight: 500;
    backdrop-filter: blur(8px);
    pointer-events: none;
  }

  .ink-pin-hint {
    position: absolute;
    left: 50%;
    bottom: 8px;
    transform: translateX(-50%);
    padding: 3px 9px;
    border-radius: 999px;
    background: var(--ink-pt-pill-bg);
    border: 1px solid var(--ink-pt-pill-border);
    color: var(--ink-pt-pill-fg);
    font-size: 10.5px;
    white-space: nowrap;
    pointer-events: none;
    backdrop-filter: blur(8px);
    z-index: 3;
  }
</style>
