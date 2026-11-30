<script>
  import { tick } from 'svelte';
  import { DRAG_START_PX, OPACITY_MAX, OPACITY_MIN, anchorOf, nextOpacity } from '../models/pin.js';
  import { syncLang, t } from '../i18n/index.svelte.js';

  /**
   * 화면 고정 창(이미지 · 색상 카드 · 텍스트 카드).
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
  /** @type {HTMLDivElement | null} */
  let measureEl = $state(null);
  /** @type {number | undefined} */
  let tipTimer;
  /** @type {number | undefined} */
  let copiedTimer;
  /** @type {{ x: number, y: number } | null} */
  let down = null;

  let isMac = $derived(platform === 'macos');
  let logicalW = $derived(info ? (info.baseW * info.zoom) / 100 : 0);
  let logicalH = $derived(info ? (info.baseH * info.zoom) / 100 : 0);
  let tinyImage = $derived(info?.kind === 'image' && (logicalW < 36 || logicalH < 36));
  let showHint = $derived(
    hover && info?.kind === 'image' && Math.max(logicalW, 0) >= 180 && Math.max(logicalH, 0) >= 72
  );
  let ariaLabel = $derived(
    info?.kind === 'color'
      ? t('pin.view.colorAria', { hex: info.hex })
      : info?.kind === 'text'
        ? t('pin.view.textAria')
        : t('pin.view.aria')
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

  $effect(() => {
    let alive = true;
    fitSent = false;
    textReady = false;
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
      info = v;
      textReady = v.kind !== 'text' || !v.awaitFit;
    });
    return () => {
      alive = false;
      clearTimeout(tipTimer);
      clearTimeout(copiedTimer);
    };
  });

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
        const rect = measureEl.getBoundingClientRect();
        const w = Math.max(120, Math.ceil(rect.width));
        const h = Math.max(44, Math.ceil(rect.height));
        fitSent = true;
        Promise.resolve(client.pinFit?.(pinId, w, h))
          .then(() => client.pinInfo(pinId))
          .then((fresh) => {
            if (!alive) return;
            if (fresh) {
              info = fresh;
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

  function onPointerDown(e) {
    if (e.button === 0) down = { x: e.clientX, y: e.clientY };
  }

  function onPointerMove(e) {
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
      return;
    }
    const { fx, fy } = anchorOf(e.currentTarget.getBoundingClientRect(), { x: e.clientX, y: e.clientY });
    const next = await client.pinZoom(pinId, dy, fx, fy);
    if (typeof next === 'number') {
      info = { ...info, zoom: next };
      flash(`${next}%`);
    }
  }

  function onKeyDown(e) {
    if (!info) return;
    if (e.key === 'Escape') {
      e.preventDefault();
      client.pinAction(pinId, 'close').catch(() => {});
      return;
    }
    const mod = isMac ? e.metaKey : e.ctrlKey;
    if (!mod) return;
    if (e.code === 'KeyC') {
      e.preventDefault();
      client.pinAction(pinId, 'copy').catch(() => {});
      flashCopied('copy', t('pin.view.copied'));
    } else if (e.code === 'KeyS' && info.kind === 'image') {
      e.preventDefault();
      client.pinAction(pinId, 'save').catch(() => {});
    }
  }

  function copyAction(action, field, e) {
    e?.stopPropagation();
    client.pinAction(pinId, action).catch(() => {});
    flashCopied(field, t('pin.view.copied'));
  }

  function closePin(e) {
    e?.stopPropagation();
    client.pinAction(pinId, 'close').catch(() => {});
  }
</script>

<svelte:window onkeydown={onKeyDown} />

{#if info}
  <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
  <div
    class="ink-pin-root"
    class:ink-pin-alpha={info.kind === 'image' && info.hasAlpha}
    class:ink-pin-card-kind={info.kind !== 'image'}
    style:opacity={opacity / 100}
    role="region"
    aria-label={ariaLabel}
    onpointerenter={() => { hover = true; }}
    onpointerleave={() => { hover = false; down = null; }}
    onpointerdown={onPointerDown}
    onpointermove={onPointerMove}
    onpointerup={onPointerUp}
    ondblclick={() => client.pinAction(pinId, 'close')}
    oncontextmenu={onContextMenu}
    onwheel={onWheel}
  >
    {#if info.kind === 'text' && info.awaitFit && !textReady}
      <div class="ink-pin-text-card ink-pin-text-measure" bind:this={measureEl} aria-hidden="true">
        <div class="ink-pin-text-head">
          <span class="ink-pin-accent-dot"></span>
          <span class="ink-pin-card-tag">NOTE</span>
        </div>
        <div class="ink-pin-text-body">{info.text}</div>
        {#if info.truncatedLines > 0 || info.truncatedChars}
          <div class="ink-pin-text-foot">
            {info.truncatedLines > 0
              ? t('pin.view.moreLines', { n: info.truncatedLines })
              : t('pin.view.truncatedChars')}
          </div>
        {/if}
      </div>
    {:else}
      <div class="ink-pin-stage">
        {#if info.kind === 'image'}
          {#if tinyImage}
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
            <div class="ink-pin-color-card">
              <div class="ink-pin-swatch-checker">
                <div
                  class="ink-pin-swatch-fill"
                  style:background-color={info.hex}
                >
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
            <div class="ink-pin-text-card">
              <div class="ink-pin-text-head">
                <span class="ink-pin-accent-dot"></span>
                <span class="ink-pin-card-tag">NOTE</span>
              </div>
              <div class="ink-pin-text-body">{info.text}</div>
              {#if info.truncatedLines > 0 || info.truncatedChars}
                <div class="ink-pin-text-foot">
                  {info.truncatedLines > 0
                    ? t('pin.view.moreLines', { n: info.truncatedLines })
                    : t('pin.view.truncatedChars')}
                </div>
              {/if}
            </div>
          </div>
        {/if}
      </div>

      <div class="ink-pin-chrome" class:ink-pin-chrome-visible={hover || Boolean(tip)}>
        {#if tip}
          <span class="ink-pin-tip">{tip}</span>
        {/if}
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

  .ink-pin-root:not(.ink-pin-alpha):not(.ink-pin-card-kind) {
    box-shadow: var(--ink-pin-frame-shadow);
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
    border-color: var(--ink-pin-alpha-border);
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
    background: var(--ink-pin-placeholder-bg);
  }

  /* Obsidian Glass Color Card (240×124) */
  .ink-pin-color-card {
    width: 100%;
    height: 100%;
    display: flex;
    flex-direction: column;
    border-radius: 10px;
    overflow: hidden;
    background: var(--ink-pin-card-bg);
    border: 1px solid var(--ink-pin-card-border);
    box-sizing: border-box;
  }

  .ink-pin-swatch-checker {
    position: relative;
    height: 60px;
    flex: none;
    background-color: var(--ink-pin-checker-bg);
    background-image:
      linear-gradient(45deg, var(--ink-pin-checker-cell) 25%, transparent 25%),
      linear-gradient(-45deg, var(--ink-pin-checker-cell) 25%, transparent 25%),
      linear-gradient(45deg, transparent 75%, var(--ink-pin-checker-cell) 75%),
      linear-gradient(-45deg, transparent 75%, var(--ink-pin-checker-cell) 75%);
    background-size: 12px 12px;
    background-position: 0 0, 0 6px, 6px -6px, -6px 0;
  }

  .ink-pin-swatch-fill {
    position: relative;
    width: 100%;
    height: 100%;
    box-shadow: var(--ink-pin-swatch-sheen);
  }

  .ink-pin-alpha-chip {
    position: absolute;
    left: 8px;
    bottom: 6px;
    padding: 1px 6px;
    border-radius: 999px;
    background: var(--ink-pin-pill-bg);
    color: var(--ink-pin-pill-fg);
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
    border-top: 1px solid var(--ink-pin-meta-border);
    background: var(--ink-pin-meta-bg);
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
    background: var(--ink-pin-hover-bg);
  }

  .ink-pin-hex {
    font-family: var(--ink-font-mono);
    font-size: 14px;
    font-weight: 700;
    letter-spacing: 0.02em;
    color: var(--ink-pin-text);
    line-height: 1.2;
  }

  .ink-pin-rgb {
    font-family: var(--ink-font-mono);
    font-size: 11px;
    color: var(--ink-pin-text-sub);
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
    color: var(--ink-pin-chip-fg);
    padding: 1px 5px;
    border-radius: 4px;
    background: var(--ink-pin-chip-bg);
  }

  /* Obsidian Glass Text Note Card */
  .ink-pin-text-card {
    width: 100%;
    height: 100%;
    display: flex;
    flex-direction: column;
    gap: 6px;
    padding: 10px 13px 11px;
    border-radius: 10px;
    background: var(--ink-pin-card-grad);
    border: 1px solid var(--ink-pin-card-border);
    box-shadow: var(--ink-pin-card-sheen);
    color: var(--ink-pin-text-body);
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
    max-height: 360px;
    visibility: hidden;
    pointer-events: none;
  }

  .ink-pin-text-measure .ink-pin-text-body {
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
    width: 6px;
    height: 6px;
    border-radius: 50%;
    background: var(--ink-accent, var(--ink-pin-accent-dot));
    box-shadow: var(--ink-pin-accent-glow);
  }

  .ink-pin-card-tag {
    font-family: var(--ink-font-mono);
    font-size: 9.5px;
    font-weight: 600;
    letter-spacing: 0.08em;
    color: var(--ink-pin-text-muted);
  }

  .ink-pin-text-body {
    font-family: var(--ink-font-body);
    font-size: 13px;
    line-height: 1.5;
    color: var(--ink-pin-text-body);
    white-space: pre-wrap;
    word-break: break-word;
    overflow: hidden;
    flex: 1;
    min-height: 0;
  }

  .ink-pin-text-foot {
    flex: none;
    padding-top: 5px;
    border-top: 1px solid var(--ink-pin-meta-border);
    font-size: 10.5px;
    color: var(--ink-pin-text-muted);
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
    z-index: 2;
  }

  .ink-pin-chrome-visible {
    opacity: 1;
    pointer-events: auto;
  }

  .ink-pin-close {
    width: 22px;
    height: 22px;
    padding: 0;
    border: 1px solid var(--ink-pin-pill-border);
    border-radius: 50%;
    background: var(--ink-pin-pill-bg);
    color: var(--ink-pin-pill-fg);
    font-size: 14px;
    line-height: 1;
    cursor: pointer;
    display: grid;
    place-items: center;
    backdrop-filter: blur(8px);
    transition: background var(--ink-t-fast) var(--ink-ease), transform var(--ink-t-fast) var(--ink-ease);
  }

  .ink-pin-close:hover {
    background: var(--ink-pin-close-hover-bg);
    transform: scale(1.06);
  }

  .ink-pin-tip {
    padding: 3px 8px;
    border-radius: 999px;
    background: var(--ink-pin-pill-bg);
    border: 1px solid var(--ink-pin-pill-border);
    color: var(--ink-pin-pill-fg);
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
    background: var(--ink-pin-pill-bg);
    border: 1px solid var(--ink-pin-meta-border);
    color: var(--ink-pin-pill-fg);
    font-size: 10.5px;
    white-space: nowrap;
    pointer-events: none;
    backdrop-filter: blur(8px);
  }
</style>
