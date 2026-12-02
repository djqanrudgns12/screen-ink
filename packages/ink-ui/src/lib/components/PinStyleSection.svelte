<script>
  import SectionLabel from './SectionLabel.svelte';
  import Group from './Group.svelte';
  import Row from './Row.svelte';
  import Segmented from './Segmented.svelte';
  import Icon from '../icons/Icon.svelte';
  import {
    PIN_MIX_PRESETS,
    PIN_SAMPLE_COLOR,
    PIN_THEMES,
    normalizeImageFrame,
    normalizeKindThemes,
    normalizeMixPool,
    normalizePinTheme,
    normalizeThemeMode,
    resolveEffectiveImageFrame,
    themeI18nKey,
    toggleMixPoolItem,
  } from '../models/pinThemes.js';
  import { t } from '../i18n/index.svelte.js';

  /**
   * 설정 > 일반 > 클립보드 붙이기 7종 디자인·혼합·이미지 프레임 설정 + 실시간 미리보기.
   * @type {{
   *   settings: Record<string, any>,
   *   setSetting: (path: string, value: any) => void,
   *   platform?: 'windows' | 'macos',
   *   readonly?: boolean,
   * }}
   */
  let { settings, setSetting, platform: _platform = 'macos', readonly = false } = $props();

  /** @type {'text' | 'image' | 'alpha' | 'color'} */
  let previewTab = $state('text');
  let mixIndex = $state(0);
  let guardMsg = $state(false);
  /** @type {ReturnType<typeof setTimeout> | undefined} */
  let guardTimer;

  let themeMode = $derived(normalizeThemeMode(settings['pin.themeMode']));
  let selectedTheme = $derived(normalizePinTheme(settings['pin.theme']));
  let mixPool = $derived(normalizeMixPool(settings['pin.mixPool'], selectedTheme));
  let kindThemes = $derived(normalizeKindThemes(settings['pin.kindThemes']));
  let imageFrame = $derived(normalizeImageFrame(settings['pin.imageFrame']));
  let isMixMode = $derived(themeMode === 'mix-sequential' || themeMode === 'mix-random');

  let previewKind = $derived(
    previewTab === 'alpha' ? 'image' : /** @type {'text'|'image'|'color'} */ (previewTab),
  );

  let activePreviewTheme = $derived.by(() => {
    if (themeMode === 'by-kind') {
      return kindThemes[previewKind];
    }
    if (isMixMode) {
      return mixPool[mixIndex % mixPool.length] ?? selectedTheme;
    }
    return selectedTheme;
  });

  let activeThemeKey = $derived(themeI18nKey(activePreviewTheme));

  let fanBackThemes = $derived.by(() => {
    if (!isMixMode || mixPool.length <= 1) return [];
    const others = [];
    for (let offset = 1; offset <= Math.min(2, mixPool.length - 1); offset += 1) {
      others.push(mixPool[(mixIndex + offset) % mixPool.length]);
    }
    return others;
  });

  let previewEffectiveFrame = $derived(
    previewKind === 'image' ? resolveEffectiveImageFrame(activePreviewTheme, imageFrame) : 'theme',
  );
  let previewIsFramedImage = $derived(previewKind === 'image' && previewEffectiveFrame === 'theme');
  let previewStudioBar = $derived(
    activePreviewTheme === 'studio-window' && (previewKind !== 'image' || previewIsFramedImage),
  );

  let modeOptions = $derived([
    { value: 'single', label: t('general.pin.modeSingle') },
    { value: 'mix-sequential', label: t('general.pin.modeMixSeq') },
    { value: 'mix-random', label: t('general.pin.modeMixRand') },
    { value: 'by-kind', label: t('general.pin.modeByKind') },
  ]);

  let frameOptions = $derived([
    { value: 'auto', label: t('general.pin.imageFrameAuto') },
    { value: 'theme', label: t('general.pin.imageFrameTheme') },
    { value: 'none', label: t('general.pin.imageFrameNone') },
  ]);

  let previewTabs = $derived([
    { id: /** @type {const} */ ('text'), label: t('general.pin.previewTabText') },
    { id: /** @type {const} */ ('image'), label: t('general.pin.previewTabImage') },
    { id: /** @type {const} */ ('alpha'), label: t('general.pin.previewTabAlpha') },
    { id: /** @type {const} */ ('color'), label: t('general.pin.previewTabColor') },
  ]);

  let kindRows = $derived([
    { key: /** @type {const} */ ('text'), label: t('general.pin.kindText') },
    { key: /** @type {const} */ ('image'), label: t('general.pin.kindImage') },
    { key: /** @type {const} */ ('color'), label: t('general.pin.kindColor') },
  ]);

  let sampleNoteBody = $derived(t('general.pin.sampleNote'));
  let sampleStudioLabel = $derived(t(`pin.view.studioKind.${previewKind}`));

  function handleToggleMix(id) {
    if (readonly) return;
    const res = toggleMixPoolItem(mixPool, id);
    if (res.blocked) {
      guardMsg = true;
      clearTimeout(guardTimer);
      guardTimer = setTimeout(() => {
        guardMsg = false;
      }, 2800);
      return;
    }
    guardMsg = false;
    setSetting('pin.mixPool', res.pool);
  }

  function applyPreset(presetIds) {
    if (readonly) return;
    guardMsg = false;
    mixIndex = 0;
    setSetting('pin.mixPool', [...presetIds]);
  }

  function presetActive(presetIds) {
    if (mixPool.length !== presetIds.length) return false;
    return presetIds.every((id) => mixPool.includes(id));
  }

  function setKindTheme(kindKey, themeId) {
    if (readonly) return;
    setSetting('pin.kindThemes', {
      ...kindThemes,
      [kindKey]: themeId,
    });
  }

  function nextMixSample() {
    if (mixPool.length <= 1) return;
    mixIndex = (mixIndex + 1) % mixPool.length;
  }

  $effect(() => {
    return () => clearTimeout(guardTimer);
  });
</script>

<SectionLabel icon="palette" title={t('general.pin.title')} />

<Group>
  <div class="ink-pin-stage-wrap">
    <div class="ink-pin-stage-box">
      <div class="ink-pin-stage-top">
        <span class="ink-pin-stage-badge">
          <span class="ink-pin-badge-dot" aria-hidden="true"></span>
          <span>{t('general.pin.previewBadge')}</span>
        </span>
        <div class="ink-pin-preview-tabs" role="tablist" aria-label={t('general.pin.previewBadge')}>
          {#each previewTabs as tab (tab.id)}
            <button
              type="button"
              role="tab"
              aria-selected={previewTab === tab.id}
              class="ink-pin-preview-tab ink-focus"
              class:is-active={previewTab === tab.id}
              onclick={() => { previewTab = tab.id; }}
            >
              {tab.label}
            </button>
          {/each}
        </div>
      </div>

      <div class="ink-pin-stage-canvas">
        {#each fanBackThemes as backTheme, i (`${backTheme}-${i}`)}
          <div
            class="ink-pin-fan-card"
            class:is-back-2={i === 1}
            data-preview-theme={backTheme}
            aria-hidden="true"
          ></div>
        {/each}

        <div
          class="ink-pin-preview-card"
          class:is-alpha={previewTab === 'alpha' && !previewIsFramedImage}
          class:is-borderless={previewKind === 'image' && previewEffectiveFrame === 'none'}
          class:is-auto-image={previewKind === 'image' && previewEffectiveFrame === 'auto'}
          class:is-studio={previewStudioBar}
          data-preview-theme={activePreviewTheme}
          data-testid="pin-style-preview-card"
        >
          {#if previewStudioBar}
            <div class="ink-pv-studio-bar">
              <span class="ink-pv-dots" aria-hidden="true">
                <span class="ink-pv-dot is-pin"></span>
                <span class="ink-pv-dot"></span>
                <span class="ink-pv-dot"></span>
              </span>
              <span class="ink-pv-studio-title">{sampleStudioLabel}</span>
              <span class="ink-pv-studio-x" aria-hidden="true">×</span>
            </div>
          {/if}

          {#if previewKind === 'text'}
            <div class="ink-pv-text-inner" class:in-studio={previewStudioBar}>
              {#if !previewStudioBar}
                <div class="ink-pv-head">
                  <span class="ink-pv-accent-dot" aria-hidden="true"></span>
                  <span class="ink-pv-tag">NOTE</span>
                </div>
              {/if}
              <p class="ink-pv-body">{sampleNoteBody}</p>
            </div>
          {:else if previewTab === 'image'}
            <div class="ink-pv-img-wrap" class:is-framed={previewIsFramedImage}>
              <div class="ink-pv-mock-shot">
                <div class="ink-pv-shot-bar">
                  <span></span><span></span><span></span>
                </div>
                <div class="ink-pv-shot-lines">
                  <div class="ink-pv-shot-pill"></div>
                  <div class="ink-pv-shot-grid">
                    <span></span><span></span>
                  </div>
                </div>
              </div>
            </div>
          {:else if previewTab === 'alpha'}
            <div class="ink-pv-alpha-wrap" class:is-framed={previewIsFramedImage} class:is-checker={previewIsFramedImage}>
              <svg class="ink-pv-sticker" viewBox="0 0 64 64" width="54" height="54" aria-hidden="true">
                <defs>
                  <linearGradient id="ink-pin-sticker-grad" x1="0" y1="0" x2="1" y2="1">
                    <stop offset="0%" stop-color="var(--ink-pt-sticker-a)" />
                    <stop offset="100%" stop-color="var(--ink-pt-sticker-b)" />
                  </linearGradient>
                </defs>
                <rect x="6" y="6" width="52" height="52" rx="14" fill="url(#ink-pin-sticker-grad)" />
                <path d="M22 24h20M22 33h13M22 42h17" stroke="var(--ink-pt-sticker-ink)" stroke-width="4" stroke-linecap="round" />
                <circle cx="44" cy="39" r="5.5" fill="var(--ink-pt-sticker-dot)" />
              </svg>
            </div>
          {:else}
            <div class="ink-pv-color-card">
              <div class="ink-pv-swatch"></div>
              <div class="ink-pv-color-meta">
                <div class="ink-pv-hex-row">
                  <span class="ink-pv-hex">{PIN_SAMPLE_COLOR.hex}</span>
                  <span class="ink-pv-chip">HEX</span>
                </div>
                <span class="ink-pv-rgb">{PIN_SAMPLE_COLOR.rgb}</span>
              </div>
            </div>
          {/if}
        </div>
      </div>

      <div class="ink-pin-stage-foot">
        <span class="ink-pin-stage-meta">
          {t(`general.pin.themeName.${activeThemeKey}`)} · {t(`general.pin.themeDesc.${activeThemeKey}`)}
        </span>
        {#if isMixMode && mixPool.length > 1}
          <button
            type="button"
            class="ink-btn is-sm ink-focus"
            data-testid="pin-preview-next"
            onclick={nextMixSample}
          >
            {t('general.pin.previewNext')} ({(mixIndex % mixPool.length) + 1}/{mixPool.length})
          </button>
        {/if}
      </div>
    </div>
  </div>

  <Row label={t('general.pin.modeLabel')} sub={t('general.pin.desc')} stackOnNarrow={true}>
    <Segmented
      label={t('general.pin.modeLabel')}
      value={themeMode}
      disabled={readonly}
      options={modeOptions}
      onChange={(v) => {
        guardMsg = false;
        setSetting('pin.themeMode', v);
      }}
    />
  </Row>

  <div class="ink-pin-picker-area">
    {#if isMixMode}
      <div class="ink-pin-picker-head">
        <span class="ink-pin-picker-label">
          {t('general.pin.mixPoolHint', { n: mixPool.length })}
        </span>
        <div class="ink-pin-preset-row">
          <button
            type="button"
            class="ink-pin-preset ink-focus"
            class:is-active={presetActive(PIN_MIX_PRESETS.pastel4)}
            disabled={readonly}
            onclick={() => applyPreset(PIN_MIX_PRESETS.pastel4)}
          >
            {t('general.pin.presetPastel')}
          </button>
          <button
            type="button"
            class="ink-pin-preset ink-focus"
            class:is-active={presetActive(PIN_MIX_PRESETS.light6)}
            disabled={readonly}
            onclick={() => applyPreset(PIN_MIX_PRESETS.light6)}
          >
            {t('general.pin.presetLight')}
          </button>
          <button
            type="button"
            class="ink-pin-preset ink-focus"
            class:is-active={presetActive(PIN_MIX_PRESETS.all7)}
            disabled={readonly}
            onclick={() => applyPreset(PIN_MIX_PRESETS.all7)}
          >
            {t('general.pin.presetAll')}
          </button>
        </div>
      </div>

      {#if guardMsg}
        <p class="ink-pin-guard" role="status">{t('general.pin.minOneGuard')}</p>
      {/if}

      <div class="ink-pin-theme-grid" role="group" aria-label={t('general.pin.themesLabel')}>
        {#each PIN_THEMES as theme (theme.id)}
          {@const idx = mixPool.indexOf(theme.id)}
          {@const active = idx >= 0}
          <button
            type="button"
            class="ink-pin-theme-card ink-focus"
            class:is-selected={active}
            aria-pressed={active}
            data-theme-id={theme.id}
            disabled={readonly}
            onclick={() => handleToggleMix(theme.id)}
          >
            <div class="ink-pin-swatch-thumb" data-preview-theme={theme.id} aria-hidden="true">
              {#if theme.hasWindowChrome}
                <span class="ink-thumb-bar"><i></i></span>
              {:else if theme.hasTopBar}
                <span class="ink-thumb-gold"></span>
              {/if}
              <span class="ink-thumb-lines">
                <span class="ink-thumb-dot"></span>
                <span class="ink-thumb-l1"></span>
                <span class="ink-thumb-l2"></span>
              </span>
            </div>
            <div class="ink-pin-theme-meta">
              <span class="ink-pin-theme-title-row">
                <span class="ink-pin-num">{theme.num}</span>
                <span class="ink-pin-name">{t(`general.pin.themeName.${theme.i18nKey}`)}</span>
              </span>
              <span class="ink-pin-desc">{t(`general.pin.themeDesc.${theme.i18nKey}`)}</span>
            </div>
            {#if active}
              <span class="ink-pin-order-badge" aria-hidden="true">
                {#if themeMode === 'mix-sequential'}
                  {idx + 1}
                {:else}
                  <Icon name="check" size={11} />
                {/if}
              </span>
            {/if}
          </button>
        {/each}
      </div>
    {:else if themeMode === 'by-kind'}
      <div class="ink-pin-by-kind">
        {#each kindRows as row (row.key)}
          <div class="ink-pin-kind-row">
            <span class="ink-pin-kind-label">{row.label}</span>
            <div class="ink-pin-chip-list" role="radiogroup" aria-label={row.label}>
              {#each PIN_THEMES as theme (theme.id)}
                {@const selected = kindThemes[row.key] === theme.id}
                <button
                  type="button"
                  role="radio"
                  aria-checked={selected}
                  class="ink-pin-kind-chip ink-focus"
                  class:is-selected={selected}
                  data-kind={row.key}
                  data-theme-id={theme.id}
                  disabled={readonly}
                  onclick={() => setKindTheme(row.key, theme.id)}
                >
                  <span class="ink-pin-kind-swatch" data-preview-theme={theme.id}>
                    <span></span>
                  </span>
                  <span>{t(`general.pin.themeName.${theme.i18nKey}`)}</span>
                </button>
              {/each}
            </div>
          </div>
        {/each}
      </div>
    {:else}
      <div class="ink-pin-picker-head">
        <span class="ink-pin-picker-label">{t('general.pin.themesLabel')}</span>
      </div>
      <div class="ink-pin-theme-grid" role="radiogroup" aria-label={t('general.pin.themesLabel')}>
        {#each PIN_THEMES as theme (theme.id)}
          {@const selected = selectedTheme === theme.id}
          <button
            type="button"
            role="radio"
            aria-checked={selected}
            class="ink-pin-theme-card ink-focus"
            class:is-selected={selected}
            data-theme-id={theme.id}
            disabled={readonly}
            onclick={() => setSetting('pin.theme', theme.id)}
          >
            <div class="ink-pin-swatch-thumb" data-preview-theme={theme.id} aria-hidden="true">
              {#if theme.hasWindowChrome}
                <span class="ink-thumb-bar"><i></i></span>
              {:else if theme.hasTopBar}
                <span class="ink-thumb-gold"></span>
              {/if}
              <span class="ink-thumb-lines">
                <span class="ink-thumb-dot"></span>
                <span class="ink-thumb-l1"></span>
                <span class="ink-thumb-l2"></span>
              </span>
            </div>
            <div class="ink-pin-theme-meta">
              <span class="ink-pin-theme-title-row">
                <span class="ink-pin-num">{theme.num}</span>
                <span class="ink-pin-name">{t(`general.pin.themeName.${theme.i18nKey}`)}</span>
              </span>
              <span class="ink-pin-desc">{t(`general.pin.themeDesc.${theme.i18nKey}`)}</span>
            </div>
            {#if selected}
              <span class="ink-pin-order-badge" aria-hidden="true">
                <Icon name="check" size={11} />
              </span>
            {/if}
          </button>
        {/each}
      </div>
    {/if}
  </div>

  <Row label={t('general.pin.imageFrameLabel')} sub={t('general.pin.imageFrameSub')} stackOnNarrow={true}>
    <Segmented
      label={t('general.pin.imageFrameLabel')}
      value={imageFrame}
      disabled={readonly}
      options={frameOptions}
      onChange={(v) => setSetting('pin.imageFrame', v)}
    />
  </Row>
</Group>

<style>
  .ink-pin-stage-wrap {
    padding: 12px 14px 10px;
    border-bottom: 1px solid var(--ink-hair);
  }

  .ink-pin-stage-box {
    position: relative;
    border-radius: 10px;
    overflow: hidden;
    border: 1px solid var(--ink-line);
    background: var(--ink-pt-stage-bg);
  }

  .ink-pin-stage-top {
    display: flex;
    align-items: center;
    justify-content: space-between;
    flex-wrap: wrap;
    gap: 8px;
    padding: 9px 11px 0;
  }

  .ink-pin-stage-badge {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    padding: 2px 8px;
    border-radius: 999px;
    background: var(--ink-pt-stage-badge-bg);
    color: var(--ink-pt-stage-badge-fg);
    font-size: 10.5px;
    font-weight: 500;
    backdrop-filter: blur(8px);
  }

  .ink-pin-badge-dot {
    width: 6px;
    height: 6px;
    border-radius: 50%;
    background: var(--ink-pt-studio-dot-pin);
  }

  .ink-pin-preview-tabs {
    display: inline-flex;
    align-items: center;
    gap: 2px;
    padding: 2px;
    border-radius: 999px;
    background: var(--ink-pt-stage-tabs-bg);
    backdrop-filter: blur(8px);
  }

  .ink-pin-preview-tab {
    border: 0;
    border-radius: 999px;
    padding: 3px 8px;
    background: transparent;
    color: var(--ink-pt-stage-tab-fg);
    font-family: inherit;
    font-size: 11px;
    font-weight: 500;
    cursor: pointer;
    transition: background var(--ink-t-fast) var(--ink-ease), color var(--ink-t-fast) var(--ink-ease);
  }

  .ink-pin-preview-tab.is-active {
    background: var(--ink-pt-stage-tab-active-bg);
    color: var(--ink-pt-stage-tab-active-fg);
  }

  .ink-pin-stage-canvas {
    position: relative;
    min-height: 152px;
    display: flex;
    align-items: center;
    justify-content: center;
    padding: 18px 20px 16px;
  }

  .ink-pin-fan-card {
    position: absolute;
    width: 244px;
    height: 92px;
    border-radius: 11px;
    background: var(--ink-pt-surface);
    border: 1px solid var(--ink-pt-border);
    box-shadow: var(--ink-pt-shadow);
    transform: translate(-18px, 6px) rotate(-4deg);
    opacity: 0.78;
    pointer-events: none;
  }

  .ink-pin-fan-card.is-back-2 {
    transform: translate(18px, 8px) rotate(4deg);
    opacity: 0.64;
  }

  .ink-pin-preview-card {
    position: relative;
    z-index: 2;
    width: 268px;
    max-width: 100%;
    border-radius: 12px;
    overflow: hidden;
    background: var(--ink-pt-surface);
    border: 1px solid var(--ink-pt-border);
    box-shadow: var(--ink-pt-shadow);
    backdrop-filter: blur(16px);
    -webkit-backdrop-filter: blur(16px);
    color: var(--ink-pt-ink);
    box-sizing: border-box;
    transition: transform var(--ink-t-fast) var(--ink-ease), box-shadow var(--ink-t-fast) var(--ink-ease);
  }

  .ink-pin-preview-card[data-preview-theme='butter-note']:not(.is-borderless):not(.is-auto-image):not(.is-alpha)::before {
    content: '';
    position: absolute;
    top: 0;
    left: 0;
    right: 0;
    height: 3px;
    background: var(--ink-pt-gold-bar);
    z-index: 3;
  }

  .ink-pin-preview-card.is-borderless {
    border: 0;
    border-radius: 0;
    background: transparent;
    box-shadow: var(--ink-pt-borderless-shadow);
    backdrop-filter: none;
  }

  .ink-pin-preview-card.is-auto-image {
    border: 1px solid var(--ink-pt-border);
    border-radius: 8px;
    background: transparent;
    box-shadow: var(--ink-pt-auto-shadow);
    backdrop-filter: none;
  }

  .ink-pin-preview-card.is-alpha {
    border: 1px dashed var(--ink-pt-alpha-border);
    border-radius: 8px;
    background: transparent;
    box-shadow: none;
    backdrop-filter: none;
  }

  .ink-pv-studio-bar {
    height: 24px;
    padding: 0 8px;
    display: flex;
    align-items: center;
    justify-content: space-between;
    background: var(--ink-pt-studio-bg);
    border-bottom: 1px solid var(--ink-pt-studio-border);
  }

  .ink-pv-dots {
    display: inline-flex;
    gap: 4px;
  }

  .ink-pv-dot {
    width: 6px;
    height: 6px;
    border-radius: 50%;
    background: var(--ink-pt-studio-dot);
  }

  .ink-pv-dot.is-pin {
    background: var(--ink-pt-studio-dot-pin);
  }

  .ink-pv-studio-title {
    font-family: var(--ink-font-mono);
    font-size: 9.5px;
    font-weight: 600;
    letter-spacing: 0.05em;
    color: var(--ink-pt-studio-title);
  }

  .ink-pv-studio-x {
    font-size: 12px;
    color: var(--ink-pt-studio-x);
    line-height: 1;
  }

  .ink-pv-text-inner {
    padding: 11px 13px 12px;
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  .ink-pv-text-inner.in-studio {
    padding: 9px 13px 11px;
  }

  .ink-pv-head {
    display: flex;
    align-items: center;
    gap: 6px;
  }

  .ink-pv-accent-dot {
    width: 6.5px;
    height: 6.5px;
    border-radius: 50%;
    background: var(--ink-pt-accent);
  }

  .ink-pv-tag {
    font-family: var(--ink-font-mono);
    font-size: 9.5px;
    font-weight: 600;
    letter-spacing: 0.08em;
    color: var(--ink-pt-ink-muted);
  }

  .ink-pv-body {
    margin: 0;
    font-size: 12.5px;
    line-height: 1.5;
    color: var(--ink-pt-ink);
  }

  .ink-pv-img-wrap {
    padding: 0;
  }

  .ink-pv-img-wrap.is-framed {
    padding: 5px;
  }

  .ink-pv-mock-shot {
    border-radius: 6px;
    overflow: hidden;
    background: var(--ink-pt-shot-bg);
    border: 1px solid var(--ink-pt-shot-border);
    padding: 8px 10px 10px;
  }

  .ink-pv-shot-bar {
    display: flex;
    gap: 4px;
    margin-bottom: 8px;
  }

  .ink-pv-shot-bar span {
    width: 6px;
    height: 6px;
    border-radius: 50%;
    background: var(--ink-pt-shot-dot);
  }

  .ink-pv-shot-lines {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  .ink-pv-shot-pill {
    width: 58%;
    height: 8px;
    border-radius: 4px;
    background: var(--ink-pt-shot-pill);
  }

  .ink-pv-shot-grid {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 6px;
  }

  .ink-pv-shot-grid span {
    height: 28px;
    border-radius: 5px;
    background: var(--ink-pt-shot-block);
  }

  .ink-pv-alpha-wrap {
    display: flex;
    align-items: center;
    justify-content: center;
    padding: 16px;
  }

  .ink-pv-alpha-wrap.is-framed {
    margin: 5px;
    padding: 13px;
    border-radius: 7px;
    border: 1px solid var(--ink-pt-hair);
  }

  .ink-pv-alpha-wrap.is-checker {
    background-color: var(--ink-pt-checker-bg);
    background-image:
      linear-gradient(45deg, var(--ink-pt-checker-cell) 25%, transparent 25%),
      linear-gradient(-45deg, var(--ink-pt-checker-cell) 25%, transparent 25%),
      linear-gradient(45deg, transparent 75%, var(--ink-pt-checker-cell) 75%),
      linear-gradient(-45deg, transparent 75%, var(--ink-pt-checker-cell) 75%);
    background-size: 12px 12px;
    background-position: 0 0, 0 6px, 6px -6px, -6px 0;
  }

  .ink-pv-sticker {
    filter: var(--ink-pt-sticker-shadow);
  }

  .ink-pv-color-card {
    display: flex;
    flex-direction: column;
  }

  .ink-pv-swatch {
    height: 46px;
    background-color: var(--ink-pt-sample-swatch);
  }

  .ink-pv-color-meta {
    padding: 7px 10px 8px;
    background: var(--ink-pt-meta-bg);
    border-top: 1px solid var(--ink-pt-hair);
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  .ink-pv-hex-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
  }

  .ink-pv-hex {
    font-family: var(--ink-font-mono);
    font-size: 13px;
    font-weight: 700;
    color: var(--ink-pt-ink);
  }

  .ink-pv-chip {
    font-family: var(--ink-font-mono);
    font-size: 9px;
    font-weight: 600;
    padding: 1px 5px;
    border-radius: 4px;
    background: var(--ink-pt-chip-bg);
    color: var(--ink-pt-chip-fg);
  }

  .ink-pv-rgb {
    font-family: var(--ink-font-mono);
    font-size: 10.5px;
    color: var(--ink-pt-ink-sub);
  }

  .ink-pin-stage-foot {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    padding: 7px 11px;
    background: var(--ink-pt-stage-foot-bg);
    border-top: 1px solid var(--ink-pt-stage-foot-border);
  }

  .ink-pin-stage-meta {
    font-size: 11px;
    font-weight: 500;
    color: var(--ink-text-2);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  /* 모드별 테마 선택 영역 */
  .ink-pin-picker-area {
    padding: 10px 14px 12px;
    border-top: 1px solid var(--ink-hair);
    border-bottom: 1px solid var(--ink-hair);
    display: flex;
    flex-direction: column;
    gap: 9px;
  }

  .ink-pin-picker-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    flex-wrap: wrap;
    gap: 8px;
  }

  .ink-pin-picker-label {
    font-size: var(--ink-fs-xs);
    color: var(--ink-sub);
  }

  .ink-pin-preset-row {
    display: inline-flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 5px;
  }

  .ink-pin-preset {
    height: 24px;
    padding: 0 9px;
    border-radius: var(--ink-r-btn);
    border: 1px solid var(--ink-line);
    background: var(--ink-raised);
    color: var(--ink-text-2);
    font-family: inherit;
    font-size: 11px;
    font-weight: 500;
    cursor: pointer;
    transition: background var(--ink-t-fast) var(--ink-ease), border-color var(--ink-t-fast) var(--ink-ease);
  }

  .ink-pin-preset:hover {
    background: var(--ink-hover);
  }

  .ink-pin-preset.is-active {
    background: var(--ink-accent-soft);
    border-color: var(--ink-accent);
    color: var(--ink-accent-text);
  }

  .ink-pin-guard {
    margin: 0;
    padding: 6px 9px;
    border-radius: 6px;
    background: var(--ink-attn-bg);
    box-shadow: var(--ink-attn-ring);
    color: var(--ink-accent-text);
    font-size: 11.5px;
    font-weight: 500;
  }

  .ink-pin-theme-grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(142px, 1fr));
    gap: 8px;
  }

  .ink-pin-theme-card {
    position: relative;
    display: flex;
    flex-direction: column;
    gap: 7px;
    padding: 8px;
    border-radius: 9px;
    border: 1px solid var(--ink-line);
    background: var(--ink-raised);
    color: var(--ink-text);
    text-align: left;
    cursor: pointer;
    transition:
      border-color var(--ink-t-fast) var(--ink-ease),
      background var(--ink-t-fast) var(--ink-ease),
      box-shadow var(--ink-t-fast) var(--ink-ease);
  }

  .ink-pin-theme-card:hover {
    background: var(--ink-hover);
  }

  .ink-pin-theme-card.is-selected {
    border-color: var(--ink-accent);
    background: var(--ink-surface);
    box-shadow: 0 0 0 1px var(--ink-accent);
  }

  .ink-pin-swatch-thumb {
    position: relative;
    height: 44px;
    border-radius: 6px;
    overflow: hidden;
    background: var(--ink-pt-surface);
    border: 1px solid var(--ink-pt-border);
    display: flex;
    flex-direction: column;
    justify-content: flex-end;
  }

  .ink-thumb-gold {
    position: absolute;
    top: 0;
    left: 0;
    right: 0;
    height: 3px;
    background: var(--ink-pt-gold-bar);
  }

  .ink-thumb-bar {
    position: absolute;
    top: 0;
    left: 0;
    right: 0;
    height: 11px;
    background: var(--ink-pt-studio-bg);
    border-bottom: 1px solid var(--ink-pt-studio-border);
    display: flex;
    align-items: center;
    padding: 0 5px;
  }

  .ink-thumb-bar i {
    display: block;
    width: 4px;
    height: 4px;
    border-radius: 50%;
    background: var(--ink-pt-studio-dot-pin);
  }

  .ink-thumb-lines {
    padding: 6px 8px;
    display: flex;
    flex-direction: column;
    gap: 3px;
  }

  .ink-thumb-dot {
    width: 5px;
    height: 5px;
    border-radius: 50%;
    background: var(--ink-pt-accent);
  }

  .ink-thumb-l1 {
    width: 72%;
    height: 4px;
    border-radius: 2px;
    background: var(--ink-pt-ink);
    opacity: 0.72;
  }

  .ink-thumb-l2 {
    width: 48%;
    height: 3.5px;
    border-radius: 2px;
    background: var(--ink-pt-ink-muted);
    opacity: 0.65;
  }

  .ink-pin-theme-meta {
    display: flex;
    flex-direction: column;
    gap: 2px;
    min-width: 0;
  }

  .ink-pin-theme-title-row {
    display: flex;
    align-items: center;
    gap: 5px;
    min-width: 0;
  }

  .ink-pin-num {
    font-family: var(--ink-font-mono);
    font-size: 9.5px;
    font-weight: 600;
    padding: 1px 4px;
    border-radius: 4px;
    background: var(--ink-chip-bg);
    color: var(--ink-sub);
    flex: none;
  }

  .ink-pin-name {
    font-size: 12px;
    font-weight: 600;
    color: var(--ink-text);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .ink-pin-desc {
    font-size: 11px;
    color: var(--ink-sub);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .ink-pin-order-badge {
    position: absolute;
    top: 12px;
    right: 12px;
    min-width: 18px;
    height: 18px;
    padding: 0 4px;
    border-radius: 999px;
    background: var(--ink-accent);
    color: var(--ink-island-btn-text);
    font-family: var(--ink-font-mono);
    font-size: 10px;
    font-weight: 700;
    display: grid;
    place-items: center;
    box-shadow: var(--ink-pt-badge-shadow);
  }

  /* 종류별 칩 피커 */
  .ink-pin-by-kind {
    display: flex;
    flex-direction: column;
    gap: 10px;
  }

  .ink-pin-kind-row {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  .ink-pin-kind-label {
    font-size: var(--ink-fs-xs);
    font-weight: 500;
    color: var(--ink-text);
  }

  .ink-pin-chip-list {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }

  .ink-pin-kind-chip {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    height: 28px;
    padding: 0 9px 0 7px;
    border-radius: 7px;
    border: 1px solid var(--ink-line);
    background: var(--ink-raised);
    color: var(--ink-text-2);
    font-family: inherit;
    font-size: 11.5px;
    cursor: pointer;
    transition: border-color var(--ink-t-fast) var(--ink-ease), background var(--ink-t-fast) var(--ink-ease);
  }

  .ink-pin-kind-chip:hover {
    background: var(--ink-hover);
  }

  .ink-pin-kind-chip.is-selected {
    border-color: var(--ink-accent);
    background: var(--ink-surface);
    color: var(--ink-text);
    box-shadow: 0 0 0 1px var(--ink-accent);
    font-weight: 600;
  }

  .ink-pin-kind-swatch {
    width: 12px;
    height: 12px;
    border-radius: 50%;
    background: var(--ink-pt-swatch-dot-surface);
    border: 1px solid var(--ink-pt-swatch-dot-ring);
    display: grid;
    place-items: center;
    flex: none;
  }

  .ink-pin-kind-swatch span {
    width: 5px;
    height: 5px;
    border-radius: 50%;
    background: var(--ink-pt-accent);
  }

  @container settings-win (width < 520px) {
    .ink-pin-theme-grid {
      grid-template-columns: repeat(2, minmax(0, 1fr));
    }
  }
</style>
