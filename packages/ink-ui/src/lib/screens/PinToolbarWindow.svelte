<script>
  import { onMount, tick } from 'svelte';
  import { fireAndLog } from '../models/safeCall.js';
  import PinFontMiniPicker from '../components/PinFontMiniPicker.svelte';
  import {
    FONT_SIZE_PRESETS,
    PIN_HIGHLIGHT_SWATCHES,
    getPinTextColorPalette,
    normalizeHexColor,
  } from '../models/pinPalette.js';
  import { PIN_FONT_PRESETS } from '../models/pinPalette.js';
  import { locale, syncLang, t } from '../i18n/index.svelte.js';

  /**
   * 외부 비모달 플로팅 서식 팝업(`ink-pinbar`) 전용 창.
   * 노트 카드 바깥(하단 1순위 캐스케이드)에 띄워 노트 본문을 0%도 가리지 않는다.
   *
   * @type {{ client: import('@screen-ink/client').InkClient }}
   */
  let { client } = $props();

  let visible = $state(false);
  let sessionSeq = $state(0);
  let pinId = $state(0);
  let mode = $state(/** @type {'selection'|'card'} */ ('selection'));
  let themeId = $state('frosted-tahoe');
  let format = $state(/** @type {Record<string, any>} */ ({
    fontSize: 13,
    fontFamily: '',
    color: '',
    bg: '',
    align: 'left',
    lineHeight: 1.52,
    bold: false,
    italic: false,
    underline: false,
    strike: false,
  }));
  let canUndo = $state(false);
  let canRedo = $state(false);
  let hasSelection = $state(false);
  let side = $state('below');
  let subDir = $state(/** @type {'down'|'up'} */ ('down'));
  let barOffset = $state({ x: 24, y: 24 });
  let subOffset = $state(/** @type {{ x: number, y: number } | null} */ (null));

  /** @type {'font'|'size'|'color'|'bg'|'more'|null} */
  let openSub = $state(null);
  let sysFonts = $state.raw(/** @type {string[]} */ ([]));
  let sysFontsLoaded = false;
  let sizeInputText = $state('13');
  let sizeInputEditing = $state(false);
  let customHex = $state('');

  /** @type {HTMLDivElement | null} */
  let barEl = $state(null);
  /** @type {HTMLDivElement | null} */
  let subEl = $state(null);

  let isEn = $derived(locale.lang === 'en');
  let textSwatches = $derived(getPinTextColorPalette(themeId));

  let activeFontLabel = $derived.by(() => {
    const fam = format.fontFamily;
    if (fam === 'mixed') return 'Aa';
    if (!fam) return t('pin.toolbar.fontDefault');
    const preset = PIN_FONT_PRESETS.find((p) => p.family === fam);
    if (preset) return isEn ? preset.labelEn : preset.labelKo;
    return String(fam).replace(/["']/g, '').split(',')[0].trim() || t('pin.toolbar.fontDefault');
  });

  let displaySizeText = $derived(
    format.fontSize === 'mixed'
      ? '—'
      : String(Math.round((Number(format.fontSize) || 13) * 10) / 10),
  );

  $effect(() => {
    if (!sizeInputEditing) {
      sizeInputText = displaySizeText;
    }
  });

  function ensureSystemFonts() {
    if (sysFontsLoaded) return;
    sysFontsLoaded = true;
    client
      .systemFonts?.()
      .then((list) => {
        if (Array.isArray(list)) sysFonts = list;
      })
      .catch(() => {});
  }

  function reportHitBounds() {
    if (!visible) {
      client.reportPinToolbarBounds?.(null);
      return;
    }
    const rects = [];
    if (barEl) {
      const r = barEl.getBoundingClientRect();
      if (r.width > 0 && r.height > 0) {
        rects.push({ x: r.left, y: r.top, width: r.width, height: r.height });
      }
    }
    if (openSub && subEl) {
      const r = subEl.getBoundingClientRect();
      if (r.width > 0 && r.height > 0) {
        rects.push({ x: r.left, y: r.top, width: r.width, height: r.height });
      }
    }
    client.reportPinToolbarBounds?.(rects.length > 0 ? rects : null);
  }

  let lastLayoutKey = '';
  async function syncLayoutToRust() {
    await tick();
    if (!visible || !barEl) return;
    const br = barEl.getBoundingClientRect();
    const sr = openSub && subEl ? subEl.getBoundingClientRect() : null;
    const barW = Math.ceil(br.width);
    const barH = Math.ceil(br.height);
    const subW = sr ? Math.ceil(sr.width) : null;
    const subH = sr ? Math.ceil(sr.height) : null;
    const key = `${sessionSeq}:${barW}:${barH}:${openSub ?? ''}:${subW ?? 0}:${subH ?? 0}`;
    if (key !== lastLayoutKey) {
      lastLayoutKey = key;
      client.pinToolbarLayout?.(sessionSeq, barW, barH, Boolean(openSub), subW, subH)?.catch(() => {});
    }
    reportHitBounds();
  }

  onMount(() => {
    client.getState().then((s) => syncLang(s)).catch(() => {});
    const unsub = client.subscribe((ev) => {
      if (ev.type === 'state') {
        syncLang(ev.state);
      } else if (ev.type === 'pinToolbarOpen' || ev.type === 'pinToolbarSync') {
        const p = ev.payload;
        if (!p) return;
        const isNewSession = p.sessionSeq !== sessionSeq;
        sessionSeq = p.sessionSeq ?? sessionSeq;
        pinId = p.pinId ?? pinId;
        mode = p.mode === 'card' ? 'card' : 'selection';
        if (p.themeId) themeId = p.themeId;
        if (p.format) format = { ...format, ...p.format };
        canUndo = Boolean(p.canUndo);
        canRedo = Boolean(p.canRedo);
        hasSelection = Boolean(p.hasSelection);
        side = p.side ?? side;
        subDir = p.subDir === 'up' ? 'up' : 'down';
        if (p.barOffset) barOffset = p.barOffset;
        subOffset = p.subOffset ?? null;
        if (ev.type === 'pinToolbarOpen' && isNewSession) {
          openSub = null;
          sizeInputEditing = false;
        } else if (p.closeSub && openSub) {
          openSub = null;
          borrowFocus(false);
        }
        visible = true;
        void syncLayoutToRust();
      } else if (ev.type === 'pinToolbarHide') {
        if (ev.sessionSeq != null && sessionSeq !== 0 && ev.sessionSeq !== sessionSeq) return;
        cancelGripDrag();
        borrowFocus(false);
        visible = false;
        openSub = null;
        sizeInputEditing = false;
        lastLayoutKey = '';
        client.reportPinToolbarBounds?.(null);
      }
    });
    let alive = true;
    void fireAndLog(client, 'pinToolbar.ready', async () => {
      if (client.whenEventsReady && !(await client.whenEventsReady())) return;
      if (alive) await client.windowContentReady?.();
    });
    return () => {
      alive = false;
      cancelGripDrag();
      borrowFocus(false);
      unsub?.();
    };
  });

  $effect(() => {
    void visible;
    void openSub;
    if (!barEl) return;
    const ro = new ResizeObserver(() => {
      void syncLayoutToRust();
    });
    ro.observe(barEl);
    if (openSub && subEl) ro.observe(subEl);
    void syncLayoutToRust();
    return () => ro.disconnect();
  });

  /** @param {Record<string, any>} cmd */
  function sendCmd(cmd) {
    if (!visible || !sessionSeq) return;
    client.pinToolbarCommand?.(sessionSeq, cmd)?.catch(() => {});
  }

  /** @param {'font'|'size'|'color'|'bg'|'more'} id */
  function toggleSub(id) {
    borrowFocus(false);
    sizeInputEditing = false;
    if (openSub === id) {
      openSub = null;
    } else {
      if (id === 'font') ensureSystemFonts();
      if (id === 'color' && typeof format.color === 'string' && format.color.startsWith('#')) {
        customHex = format.color;
      }
      openSub = id;
    }
    void syncLayoutToRust();
  }

  function stepFontSize(delta) {
    const base = format.fontSize === 'mixed' ? 13 : Number(format.fontSize) || 13;
    const next = Math.min(96, Math.max(10, Math.round(base + delta)));
    sendCmd({ type: 'fontSize', value: next });
  }

  function borrowFocus(focused) {
    if (!visible || !sessionSeq) return;
    client.pinToolbarSetFocusable?.(sessionSeq, focused)?.catch(() => {});
  }

  function commitSizeInput(blurTarget = null) {
    sizeInputEditing = false;
    const n = Number(sizeInputText);
    if (Number.isFinite(n) && n >= 6 && n <= 160) {
      sendCmd({ type: 'fontSize', value: Math.min(96, Math.max(10, Math.round(n * 10) / 10)) });
    } else {
      sizeInputText = displaySizeText;
    }
    if (blurTarget) blurTarget.blur();
    borrowFocus(false);
  }

  // 그립([⠿]) 수동 드래그
  let gripDragging = false;
  let gripRaf = 0;

  function cancelGripDrag() {
    gripDragging = false;
    if (gripRaf) {
      cancelAnimationFrame(gripRaf);
      gripRaf = 0;
    }
  }

  /** @param {PointerEvent} e */
  function onGripDown(e) {
    if (e.button !== 0 || !visible || !sessionSeq) return;
    e.preventDefault();
    e.stopPropagation();
    gripDragging = true;
    try {
      /** @type {HTMLElement} */ (e.currentTarget).setPointerCapture(e.pointerId);
    } catch {
      // ignore
    }
    client.pinToolbarDragStart?.(sessionSeq, false)?.catch(() => {});
  }

  /** @param {PointerEvent} e */
  function onGripMove(e) {
    if (!gripDragging) return;
    e.stopPropagation();
    if (gripRaf) return;
    gripRaf = requestAnimationFrame(() => {
      gripRaf = 0;
      if (gripDragging) {
        client.pinToolbarDragStep?.(sessionSeq)?.catch(() => {});
      }
    });
  }

  function finishGripDrag() {
    if (!gripDragging) return;
    gripDragging = false;
    if (gripRaf) {
      cancelAnimationFrame(gripRaf);
      gripRaf = 0;
    }
    client.pinToolbarDragEnd?.(sessionSeq)?.catch(() => {});
  }

  /** @param {KeyboardEvent} e */
  function onWinKeyDown(e) {
    if (!visible) return;
    if (e.key === 'Escape') {
      e.preventDefault();
      if (openSub) {
        openSub = null;
        borrowFocus(false);
        void syncLayoutToRust();
      } else {
        borrowFocus(false);
        client.pinToolbarClose?.(pinId)?.catch(() => {});
      }
    }
  }
</script>

<svelte:window onkeydown={onWinKeyDown} />

{#if visible}
  <div class="ink-pb-stage" data-pin-theme={themeId} data-side={side} data-sub-dir={subDir}>
    <div
      class="ink-pb-bar"
      bind:this={barEl}
      style:left="{barOffset.x}px"
      style:top="{barOffset.y}px"
      role="toolbar"
      aria-label={t('pin.toolbar.styleBtn')}
    >
      <button
        type="button"
        class="ink-pb-grip"
        title={t('pin.toolbar.dragGrip')}
        aria-label={t('pin.toolbar.dragGrip')}
        onpointerdown={onGripDown}
        onpointermove={onGripMove}
        onpointerup={finishGripDrag}
        onpointercancel={finishGripDrag}
        onlostpointercapture={finishGripDrag}
        ondblclick={(e) => {
          e.stopPropagation();
          client.pinToolbarDragStart?.(sessionSeq, true)?.catch(() => {});
        }}
      >
        <span aria-hidden="true">⋮⋮</span>
      </button>

      <span class="ink-pb-mode-chip" class:ink-pb-mode-sel={mode === 'selection'}>
        {mode === 'selection' ? t('pin.toolbar.modeSelection') : t('pin.toolbar.modeCard')}
      </span>

      <span class="ink-pb-sep"></span>

      <button
        type="button"
        class="ink-pb-btn ink-pb-font-btn"
        class:ink-pb-btn-open={openSub === 'font'}
        title={t('pin.toolbar.font')}
        onpointerdown={(e) => e.preventDefault()}
        onclick={() => toggleSub('font')}
      >
        <span class="ink-pb-font-label">{activeFontLabel}</span>
        <span class="ink-pb-caret" aria-hidden="true">▾</span>
      </button>

      <div class="ink-pb-size-group">
        <button
          type="button"
          class="ink-pb-icon-btn"
          title={t('pin.toolbar.sizeDec')}
          aria-label={t('pin.toolbar.sizeDec')}
          onpointerdown={(e) => e.preventDefault()}
          onclick={() => stepFontSize(-1)}
        >
          −
        </button>
        <input
          type="text"
          class="ink-pb-size-input"
          value={sizeInputEditing ? sizeInputText : displaySizeText}
          aria-label={t('pin.toolbar.size')}
          onpointerdown={() => borrowFocus(true)}
          onfocus={(e) => {
            sizeInputEditing = true;
            sizeInputText = format.fontSize === 'mixed' ? '' : String(Math.round(Number(format.fontSize) || 13));
            e.currentTarget.select();
            borrowFocus(true);
            if (typeof window !== 'undefined') {
              window.dispatchEvent(new CustomEvent('ink-text-focus', { detail: 'pin-toolbar' }));
            }
          }}
          oninput={(e) => {
            sizeInputText = e.currentTarget.value;
          }}
          onblur={() => {
            if (sizeInputEditing) commitSizeInput(null);
          }}
          onkeydown={(e) => {
            if (e.key === 'Enter') {
              e.preventDefault();
              commitSizeInput(e.currentTarget);
            } else if (e.key === 'Escape') {
              e.preventDefault();
              e.stopPropagation();
              sizeInputEditing = false;
              sizeInputText = displaySizeText;
              e.currentTarget.blur();
              borrowFocus(false);
            } else if (e.key === 'ArrowUp') {
              e.preventDefault();
              stepFontSize(1);
            } else if (e.key === 'ArrowDown') {
              e.preventDefault();
              stepFontSize(-1);
            }
          }}
          onwheel={(e) => {
            e.preventDefault();
            stepFontSize(e.deltaY < 0 ? 1 : -1);
          }}
        />
        <button
          type="button"
          class="ink-pb-icon-btn ink-pb-caret-only"
          class:ink-pb-btn-open={openSub === 'size'}
          title={t('pin.toolbar.size')}
          aria-label={t('pin.toolbar.size')}
          onpointerdown={(e) => e.preventDefault()}
          onclick={() => toggleSub('size')}
        >
          ▾
        </button>
        <button
          type="button"
          class="ink-pb-icon-btn"
          title={t('pin.toolbar.sizeInc')}
          aria-label={t('pin.toolbar.sizeInc')}
          onpointerdown={(e) => e.preventDefault()}
          onclick={() => stepFontSize(1)}
        >
          +
        </button>
      </div>

      <span class="ink-pb-sep"></span>

      <button
        type="button"
        class="ink-pb-fmt-btn ink-pb-b"
        class:ink-pb-active={format.bold === true}
        class:ink-pb-mixed={format.bold === 'mixed'}
        title={t('pin.toolbar.bold')}
        onpointerdown={(e) => e.preventDefault()}
        onclick={() => sendCmd({ type: 'toggle', flag: 'bold' })}
      >
        B
      </button>
      <button
        type="button"
        class="ink-pb-fmt-btn ink-pb-i"
        class:ink-pb-active={format.italic === true}
        class:ink-pb-mixed={format.italic === 'mixed'}
        title={t('pin.toolbar.italic')}
        onpointerdown={(e) => e.preventDefault()}
        onclick={() => sendCmd({ type: 'toggle', flag: 'italic' })}
      >
        I
      </button>
      <button
        type="button"
        class="ink-pb-fmt-btn ink-pb-u"
        class:ink-pb-active={format.underline === true}
        class:ink-pb-mixed={format.underline === 'mixed'}
        title={t('pin.toolbar.underline')}
        onpointerdown={(e) => e.preventDefault()}
        onclick={() => sendCmd({ type: 'toggle', flag: 'underline' })}
      >
        U
      </button>
      <button
        type="button"
        class="ink-pb-fmt-btn ink-pb-s"
        class:ink-pb-active={format.strike === true}
        class:ink-pb-mixed={format.strike === 'mixed'}
        title={t('pin.toolbar.strike')}
        onpointerdown={(e) => e.preventDefault()}
        onclick={() => sendCmd({ type: 'toggle', flag: 'strike' })}
      >
        S
      </button>

      <span class="ink-pb-sep"></span>

      <button
        type="button"
        class="ink-pb-btn ink-pb-color-btn"
        class:ink-pb-btn-open={openSub === 'color'}
        title={t('pin.toolbar.textColor')}
        onpointerdown={(e) => e.preventDefault()}
        onclick={() => toggleSub('color')}
      >
        <span class="ink-pb-color-a">A</span>
        <span
          class="ink-pb-color-bar"
          style:background={format.color && format.color !== 'mixed' ? format.color : 'var(--ink-pt-ink)'}
        ></span>
      </button>

      <button
        type="button"
        class="ink-pb-btn ink-pb-color-btn"
        class:ink-pb-btn-open={openSub === 'bg'}
        title={t('pin.toolbar.highlight')}
        onpointerdown={(e) => e.preventDefault()}
        onclick={() => toggleSub('bg')}
      >
        <span class="ink-pb-hl-badge" style:background={format.bg && format.bg !== 'mixed' ? format.bg : 'transparent'}>
          H
        </span>
      </button>

      <button
        type="button"
        class="ink-pb-btn ink-pb-more-btn"
        class:ink-pb-btn-open={openSub === 'more'}
        title={t('pin.toolbar.more')}
        onpointerdown={(e) => e.preventDefault()}
        onclick={() => toggleSub('more')}
      >
        ⋯
      </button>
    </div>

    {#if openSub}
      <div
        class="ink-pb-sub"
        bind:this={subEl}
        style:left="{(subOffset?.x ?? barOffset.x)}px"
        style:top="{(subOffset?.y ?? (barOffset.y + 44))}px"
      >
        {#if openSub === 'font'}
          <PinFontMiniPicker
            value={format.fontFamily === 'mixed' ? '' : format.fontFamily}
            systemFonts={sysFonts}
            onFocusInput={borrowFocus}
            onSelect={(family) => {
              sendCmd({ type: 'fontFamily', value: family });
              openSub = null;
            }}
            onClose={() => {
              openSub = null;
            }}
          />
        {:else if openSub === 'size'}
          <div class="ink-pb-size-grid">
            {#each FONT_SIZE_PRESETS as sz (sz)}
              <button
                type="button"
                class="ink-pb-preset-pill"
                class:ink-pb-active={Number(format.fontSize) === sz}
                onpointerdown={(e) => e.preventDefault()}
                onclick={() => {
                  sendCmd({ type: 'fontSize', value: sz });
                  openSub = null;
                }}
              >
                {sz}
              </button>
            {/each}
          </div>
        {:else if openSub === 'color'}
          <div class="ink-pb-swatch-wrap">
            <div class="ink-pb-swatch-row">
              {#each textSwatches as sw (sw.id)}
                <button
                  type="button"
                  class="ink-pb-swatch"
                  class:ink-pb-swatch-default={sw.id === 'default'}
                  class:ink-pb-swatch-selected={format.color === sw.value}
                  style:--sw={sw.swatch}
                  title={isEn ? sw.labelEn : sw.labelKo}
                  onpointerdown={(e) => e.preventDefault()}
                  onclick={() => {
                    sendCmd({ type: 'color', value: sw.value });
                    openSub = null;
                  }}
                >
                  {#if sw.id === 'default'}↺{/if}
                </button>
              {/each}
            </div>
            <div class="ink-pb-hex-row">
              <input
                type="text"
                class="ink-pb-hex-input"
                bind:value={customHex}
                maxlength="7"
                placeholder="HEX (#RRGGBB)"
                onpointerdown={() => borrowFocus(true)}
                onfocus={() => {
                  borrowFocus(true);
                  if (typeof window !== 'undefined') {
                    window.dispatchEvent(new CustomEvent('ink-text-focus', { detail: 'pin-toolbar' }));
                  }
                }}
                onblur={() => borrowFocus(false)}
                onkeydown={(e) => {
                  if (e.key === 'Enter') {
                    e.preventDefault();
                    const hex = normalizeHexColor(customHex);
                    if (hex) {
                      sendCmd({ type: 'color', value: hex });
                      openSub = null;
                    }
                    borrowFocus(false);
                  } else if (e.key === 'Escape') {
                    e.preventDefault();
                    e.stopPropagation();
                    borrowFocus(false);
                    openSub = null;
                  }
                }}
              />
              <button
                type="button"
                class="ink-pb-hex-apply"
                onpointerdown={(e) => e.preventDefault()}
                onclick={() => {
                  const hex = normalizeHexColor(customHex);
                  if (hex) {
                    sendCmd({ type: 'color', value: hex });
                    openSub = null;
                  }
                  borrowFocus(false);
                }}
              >
                {t('pin.toolbar.applyHex')}
              </button>
            </div>
          </div>
        {:else if openSub === 'bg'}
          <div class="ink-pb-swatch-row">
            {#each PIN_HIGHLIGHT_SWATCHES as sw (sw.id)}
              <button
                type="button"
                class="ink-pb-swatch"
                class:ink-pb-swatch-none={sw.id === 'none'}
                class:ink-pb-swatch-selected={format.bg === sw.value}
                style:--sw={sw.swatch}
                title={isEn ? sw.labelEn : sw.labelKo}
                onpointerdown={(e) => e.preventDefault()}
                onclick={() => {
                  sendCmd({ type: 'bg', value: sw.value });
                  openSub = null;
                }}
              >
                {#if sw.id === 'none'}∅{/if}
              </button>
            {/each}
          </div>
        {:else if openSub === 'more'}
          <div class="ink-pb-more-panel">
            <div class="ink-pb-more-row">
              <span class="ink-pb-more-lbl">{t('pin.toolbar.align')}</span>
              <div class="ink-pb-seg">
                {#each [['left', 'pin.toolbar.alignLeft', '⫷'], ['center', 'pin.toolbar.alignCenter', '☰'], ['right', 'pin.toolbar.alignRight', '⫸']] as [al, key, sym] (al)}
                  <button
                    type="button"
                    class="ink-pb-seg-btn"
                    class:ink-pb-active={format.align === al}
                    title={t(key)}
                    onpointerdown={(e) => e.preventDefault()}
                    onclick={() => sendCmd({ type: 'align', value: al })}
                  >
                    {sym}
                  </button>
                {/each}
              </div>
            </div>
            <div class="ink-pb-more-row">
              <span class="ink-pb-more-lbl">{t('pin.toolbar.lineHeight')}</span>
              <div class="ink-pb-seg">
                {#each [1.3, 1.52, 1.8] as lh (lh)}
                  <button
                    type="button"
                    class="ink-pb-seg-btn"
                    class:ink-pb-active={Math.abs(Number(format.lineHeight) - lh) < 0.05}
                    onpointerdown={(e) => e.preventDefault()}
                    onclick={() => sendCmd({ type: 'lineHeight', value: lh })}
                  >
                    {lh === 1.52 ? '1.5' : lh}
                  </button>
                {/each}
              </div>
            </div>
            <div class="ink-pb-more-actions">
              <button
                type="button"
                class="ink-pb-action-btn"
                disabled={!canUndo}
                onpointerdown={(e) => e.preventDefault()}
                onclick={() => sendCmd({ type: 'undo' })}
              >
                ↺ {t('pin.toolbar.undo')}
              </button>
              <button
                type="button"
                class="ink-pb-action-btn"
                disabled={!canRedo}
                onpointerdown={(e) => e.preventDefault()}
                onclick={() => sendCmd({ type: 'redo' })}
              >
                ↻ {t('pin.toolbar.redo')}
              </button>
            </div>
            <div class="ink-pb-more-actions">
              <button
                type="button"
                class="ink-pb-action-btn"
                onpointerdown={(e) => e.preventDefault()}
                onclick={() => {
                  sendCmd({ type: 'clearFormat' });
                  openSub = null;
                }}
              >
                {t('pin.toolbar.clearFormat')}
              </button>
              <button
                type="button"
                class="ink-pb-action-btn ink-pb-action-primary"
                onpointerdown={(e) => e.preventDefault()}
                onclick={() => {
                  sendCmd({ type: hasSelection ? 'copySelection' : 'copyAll' });
                  openSub = null;
                }}
              >
                {hasSelection ? t('pin.toolbar.copySelection') : t('pin.toolbar.copyAll')}
              </button>
            </div>
          </div>
        {/if}
      </div>
    {/if}
  </div>
{/if}

<style>
  .ink-pb-stage {
    position: relative;
    width: 100%;
    height: 100%;
    pointer-events: none;
    user-select: none;
  }

  .ink-pb-bar {
    position: absolute;
    height: 38px;
    padding: 0 7px 0 5px;
    border-radius: 12px;
    display: inline-flex;
    align-items: center;
    gap: 3px;
    background: var(--ink-pt-bar-bg);
    border: 1px solid var(--ink-pt-bar-border);
    box-shadow: var(--ink-pt-bar-shadow);
    backdrop-filter: blur(22px);
    -webkit-backdrop-filter: blur(22px);
    color: var(--ink-pt-ink);
    pointer-events: auto;
    box-sizing: border-box;
    white-space: nowrap;
  }

  .ink-pb-grip {
    width: 18px;
    height: 26px;
    padding: 0;
    border: 0;
    border-radius: 6px;
    background: transparent;
    color: var(--ink-pt-ink-muted);
    font-size: 11px;
    letter-spacing: -1px;
    cursor: grab;
    display: grid;
    place-items: center;
  }

  .ink-pb-grip:hover {
    background: var(--ink-pt-hover-bg);
    color: var(--ink-pt-ink);
  }

  .ink-pb-grip:active {
    cursor: grabbing;
  }

  .ink-pb-mode-chip {
    padding: 2px 6px;
    border-radius: 999px;
    font-size: 10.5px;
    font-weight: 600;
    background: var(--ink-pt-chip-bg);
    color: var(--ink-pt-chip-fg);
  }

  .ink-pb-mode-sel {
    background: var(--ink-pt-accent);
    color: var(--ink-pt-on-accent);
  }

  .ink-pb-sep {
    width: 1px;
    height: 18px;
    margin: 0 2px;
    background: var(--ink-pt-hair);
    flex: none;
  }

  .ink-pb-btn,
  .ink-pb-fmt-btn,
  .ink-pb-icon-btn {
    height: 26px;
    border: 0;
    border-radius: 7px;
    background: transparent;
    color: var(--ink-pt-ink);
    font-size: 12px;
    cursor: pointer;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    padding: 0 6px;
    transition: background var(--ink-t-fast) var(--ink-ease), color var(--ink-t-fast) var(--ink-ease);
  }

  .ink-pb-btn:hover,
  .ink-pb-fmt-btn:hover,
  .ink-pb-icon-btn:hover {
    background: var(--ink-pt-hover-bg);
  }

  .ink-pb-btn-open,
  .ink-pb-active {
    background: var(--ink-pt-chip-bg) !important;
    color: var(--ink-pt-accent) !important;
    font-weight: 700;
  }

  .ink-pb-mixed {
    background: var(--ink-pt-hover-bg);
    box-shadow: inset 0 -2px 0 var(--ink-pt-accent);
  }

  .ink-pb-font-btn {
    max-width: 106px;
    gap: 4px;
    font-size: 11.5px;
  }

  .ink-pb-font-label {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .ink-pb-caret {
    font-size: 9px;
    opacity: 0.7;
  }

  .ink-pb-size-group {
    display: inline-flex;
    align-items: center;
    gap: 1px;
    background: var(--ink-pt-meta-bg);
    border-radius: 7px;
    padding: 0 2px;
  }

  .ink-pb-icon-btn {
    width: 20px;
    padding: 0;
    font-size: 13px;
  }

  .ink-pb-caret-only {
    width: 14px;
    font-size: 9px;
  }

  .ink-pb-size-input {
    width: 28px;
    height: 22px;
    border: 0;
    border-radius: 5px;
    background: transparent;
    color: var(--ink-pt-ink);
    font-family: var(--ink-font-mono);
    font-size: 11.5px;
    font-weight: 600;
    text-align: center;
    outline: none;
  }

  .ink-pb-size-input:focus {
    background: var(--ink-pt-hover-bg);
  }

  .ink-pb-fmt-btn {
    width: 25px;
    padding: 0;
    font-family: Georgia, serif;
    font-size: 12.5px;
  }

  .ink-pb-b { font-weight: 800; }
  .ink-pb-i { font-style: italic; }
  .ink-pb-u { text-decoration: underline; }
  .ink-pb-s { text-decoration: line-through; }

  .ink-pb-color-btn {
    flex-direction: column;
    gap: 1px;
    width: 26px;
    padding: 0;
  }

  .ink-pb-color-a {
    font-size: 11.5px;
    font-weight: 700;
    line-height: 1;
  }

  .ink-pb-color-bar {
    width: 14px;
    height: 3px;
    border-radius: 2px;
  }

  .ink-pb-hl-badge {
    width: 18px;
    height: 18px;
    border-radius: 5px;
    border: 1px solid var(--ink-pt-hair);
    font-size: 10.5px;
    font-weight: 700;
    display: grid;
    place-items: center;
  }

  .ink-pb-more-btn {
    width: 26px;
    padding: 0;
    font-size: 14px;
  }

  .ink-pb-sub {
    position: absolute;
    padding: 8px;
    border-radius: 12px;
    background: var(--ink-pt-bar-bg);
    border: 1px solid var(--ink-pt-bar-border);
    box-shadow: var(--ink-pt-bar-shadow);
    backdrop-filter: blur(24px);
    -webkit-backdrop-filter: blur(24px);
    color: var(--ink-pt-ink);
    pointer-events: auto;
    box-sizing: border-box;
  }

  .ink-pb-size-grid {
    display: grid;
    grid-template-columns: repeat(4, 38px);
    gap: 4px;
  }

  .ink-pb-preset-pill {
    height: 26px;
    border: 1px solid var(--ink-pt-hair);
    border-radius: 6px;
    background: transparent;
    color: var(--ink-pt-ink);
    font-family: var(--ink-font-mono);
    font-size: 11.5px;
    cursor: pointer;
  }

  .ink-pb-preset-pill:hover {
    background: var(--ink-pt-hover-bg);
  }

  .ink-pb-swatch-wrap {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }

  .ink-pb-swatch-row {
    display: flex;
    align-items: center;
    gap: 5px;
  }

  .ink-pb-swatch {
    width: 22px;
    height: 22px;
    border-radius: 50%;
    border: 1px solid var(--ink-pt-border);
    background: var(--sw);
    color: var(--ink-pt-ink);
    font-size: 11px;
    cursor: pointer;
    display: grid;
    place-items: center;
    padding: 0;
  }

  .ink-pb-swatch-default,
  .ink-pb-swatch-none {
    background: var(--ink-pt-meta-bg);
  }

  .ink-pb-swatch-selected {
    outline: 2px solid var(--ink-pt-accent);
    outline-offset: 1px;
  }

  .ink-pb-hex-row {
    display: flex;
    gap: 6px;
  }

  .ink-pb-hex-input {
    width: 110px;
    height: 26px;
    padding: 0 8px;
    border-radius: 6px;
    border: 1px solid var(--ink-pt-bar-border);
    background: var(--ink-pt-meta-bg);
    color: var(--ink-pt-ink);
    font-family: var(--ink-font-mono);
    font-size: 11.5px;
    outline: none;
  }

  .ink-pb-hex-apply {
    height: 26px;
    padding: 0 10px;
    border: 0;
    border-radius: 6px;
    background: var(--ink-pt-accent);
    color: var(--ink-pt-on-accent);
    font-size: 11.5px;
    font-weight: 600;
    cursor: pointer;
  }

  .ink-pb-more-panel {
    width: 212px;
    display: flex;
    flex-direction: column;
    gap: 7px;
  }

  .ink-pb-more-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
  }

  .ink-pb-more-lbl {
    font-size: 11.5px;
    color: var(--ink-pt-ink-sub);
  }

  .ink-pb-seg {
    display: inline-flex;
    gap: 2px;
    background: var(--ink-pt-meta-bg);
    padding: 2px;
    border-radius: 7px;
  }

  .ink-pb-seg-btn {
    height: 22px;
    min-width: 28px;
    padding: 0 6px;
    border: 0;
    border-radius: 5px;
    background: transparent;
    color: var(--ink-pt-ink);
    font-size: 11px;
    cursor: pointer;
  }

  .ink-pb-more-actions {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 5px;
  }

  .ink-pb-action-btn {
    height: 26px;
    padding: 0 8px;
    border: 1px solid var(--ink-pt-hair);
    border-radius: 7px;
    background: transparent;
    color: var(--ink-pt-ink);
    font-size: 11px;
    cursor: pointer;
    white-space: nowrap;
  }

  .ink-pb-action-btn:hover:not(:disabled) {
    background: var(--ink-pt-hover-bg);
  }

  .ink-pb-action-btn:disabled {
    opacity: 0.4;
    cursor: default;
  }

  .ink-pb-action-primary {
    border-color: var(--ink-pt-accent);
    color: var(--ink-pt-accent);
    font-weight: 600;
  }
</style>
