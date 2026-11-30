<script>
  import { Slider } from 'bits-ui';
  import SectionLabel from '../components/SectionLabel.svelte';
  import Group from '../components/Group.svelte';
  import Row from '../components/Row.svelte';
  import Switch from '../components/Switch.svelte';
  import Segmented from '../components/Segmented.svelte';
  import { locale, syncLang, t } from '../i18n/index.svelte.js';
  import { defaultSlotCombo, formatComboReadable } from '../models/shortcutDisplay.js';
  import { formatShapeOnHoldSub } from '../models/settingsMeta.js';
  import { buildAllBoardPreviewSamples, buildBoardPreviewSamples } from '../models/drawUi.js';
  import { BOARD_TEMPLATE_MAP, DEFAULT_BOARD_ID, DARK_BOARD_IDS, LIGHT_BOARD_IDS, normalizeBoardTemplateId } from '../ink/boardTemplates.js';
  import { BOARD_THUMB_URLS } from '../ink/boardThumbs.js';
  import { resolveBoardInkColor } from '../ink/boardContrast.js';
  import { normalizeCursorStyle } from '../models/zoomHud.js';

  /**
   * S04 설정 · 그리기·확대 화면(F06 · R2-FIX-12).
   * @type {{ client: import('@screen-ink/client').InkClient }}
   */
  let { client } = $props();

  const PEN_COLOR_META = [
    { key: 'R', lightFg: false },
    { key: 'Y', lightFg: false },
    { key: 'G', lightFg: false },
    { key: 'O', lightFg: false },
    { key: 'B', lightFg: true },
    { key: 'L', lightFg: false },
  ];

  let state = $state(null);

  $effect(() => {
    let alive = true;
    client.getState().then((s) => {
      if (!alive) return;
      state = s;
      syncLang(s);
    });
    const off = client.subscribe((e) => {
      if (e.type === 'state') {
        state = e.state;
        syncLang(e.state);
      }
    });
    return () => {
      alive = false;
      off();
    };
  });

  let settings = $derived(state?.settings ?? {});
  let platform = $derived(state?.platform ?? 'windows');
  let penColor = $derived(settings['draw.color'] ?? 'R');
  let penWidth = $derived(Number(settings['draw.width'] ?? 4));
  let shapeApply = $derived(settings['draw.shapeApply'] ?? 'suggest');
  let dUndoCombo = $derived(state?.shortcuts?.find((s) => s.id === 'd-undo')?.combo ?? '');
  let restoreCombo = $derived(
    state?.shortcuts?.find((s) => s.id === 'restore')?.combo ?? defaultSlotCombo('restore', platform),
  );
  let restoreKeyLabel = $derived(
    formatComboReadable(restoreCombo || defaultSlotCombo('restore', platform), platform),
  );
  let boardCombo = $derived(
    state?.shortcuts?.find((s) => s.id === 'board')?.combo ?? defaultSlotCombo('board', platform),
  );
  let boardShortcut = $derived(
    formatComboReadable(boardCombo || defaultSlotCombo('board', platform), platform),
  );
  let boardPickerCombo = $derived(
    state?.shortcuts?.find((s) => s.id === 'd-board-picker')?.combo ?? defaultSlotCombo('d-board-picker', platform),
  );
  let boardPickerShortcut = $derived(
    formatComboReadable(boardPickerCombo || defaultSlotCombo('d-board-picker', platform), platform),
  );
  let defaultBoardId = $derived(normalizeBoardTemplateId(settings['board.defaultTemplate'], DEFAULT_BOARD_ID));
  let autoInkColor = $derived(settings['board.autoInkColor'] !== false);
  let selectedBoardMeta = $derived(BOARD_TEMPLATE_MAP[defaultBoardId]);
  let selectedPenHex = $derived(
    resolveBoardInkColor(autoInkColor ? selectedBoardMeta.recommendedColor : penColor, defaultBoardId, { tool: 'pen' }),
  );
  let selectedMarkerHex = $derived(
    resolveBoardInkColor(autoInkColor ? selectedBoardMeta.recommendedMarkerColor : penColor, defaultBoardId, { tool: 'marker' }),
  );
  let shapeOnHoldSub = $derived(formatShapeOnHoldSub(shapeApply, platform, locale.lang, dUndoCombo));
  // "멈추면 도형으로"가 꺼져 있으면 도형 바꾸는 방식은 쓸 일이 없다 — 들여쓰기+흐리게
  let shapeOff = $derived(!settings['draw.shapeOnHold']);
  let allBoardSamples = $derived(buildAllBoardPreviewSamples({ penColor, penWidth, autoInkColor, lang: locale.lang }));
  let allBoardSampleMap = $derived(Object.fromEntries(allBoardSamples.map((s) => [s.id, s])));
  let zoomCursorStyle = $derived(normalizeCursorStyle(settings['zoom.cursorStyle']));

  function setSetting(path, value) {
    client.updateSetting(path, value);
  }
</script>

<div class="ink-page">
  <header class="ink-page-head" data-tauri-drag-region>
    <h1 class="ink-page-title" data-tauri-drag-region>{t('page.draw.title')}</h1>
  </header>

  <div class="ink-page-body ink-scroll">
    <div class="ink-page-inner">
  <section class="ink-section">
    <SectionLabel title={t('page.draw.section.pen')} />
    <Group>
      <Row label={t('page.draw.color')} stackOnNarrow={true}>
        <div role="radiogroup" aria-label={t('page.draw.colorAria')} class="ink-pen-colors">
          {#each PEN_COLOR_META as c (c.key)}
            {@const colorName = t(`capture.color.${c.key}`)}
            <button
              type="button"
              role="radio"
              aria-checked={penColor === c.key}
              aria-label={t('page.draw.colorItemAria', { color: colorName, key: c.key })}
              class="ink-pen-swatch ink-mono ink-focus"
              data-selected={penColor === c.key ? 'true' : undefined}
              style:background={`var(--ink-pen-${c.key})`}
              style:color={c.lightFg ? 'var(--ink-pen-fg-light)' : 'var(--ink-pen-fg-dark)'}
              onclick={() => setSetting('draw.color', c.key)}
            >
              {c.key}
            </button>
          {/each}
        </div>
      </Row>
      <Row label={t('page.draw.width')} sub={t('page.draw.widthSub')} stackOnNarrow={true}>
        <div class="ink-slider-wrap">
          <Slider.Root
            type="single"
            min={1}
            max={30}
            step={1}
            value={penWidth}
            onValueChange={(v) => setSetting('draw.width', v)}
            aria-label={t('page.draw.widthAria')}
            class="ink-slider"
          >
            <span class="ink-slider-track">
              <Slider.Range class="ink-slider-range" />
            </span>
            <Slider.Thumb index={0} class="ink-slider-thumb ink-focus" />
          </Slider.Root>
          <span class="ink-slider-val ink-mono">{penWidth}px</span>
        </div>
      </Row>
    </Group>
  </section>

  <section class="ink-section">
    <SectionLabel title={t('page.draw.section.assist')} />
    <Group>
      <Row label={t('page.draw.smoothing')} stackOnNarrow={true}>
        <Segmented
          label={t('page.draw.smoothing')}
          value={settings['draw.smoothing'] ?? 'light'}
          options={[
            { value: 'off', label: t('page.draw.smoothing.off') },
            { value: 'light', label: t('page.draw.smoothing.light') },
            { value: 'strong', label: t('page.draw.smoothing.strong') },
          ]}
          onChange={(v) => setSetting('draw.smoothing', v)}
        />
      </Row>
      <Row label={t('page.draw.straighten')} sub="±4°" subMono={true}>
        <Switch
          checked={Boolean(settings['draw.straighten'])}
          label={t('page.draw.straighten')}
          onCheckedChange={(v) => setSetting('draw.straighten', v)}
        />
      </Row>
      <Row label={t('page.draw.shapeOnHold')} sub={shapeOnHoldSub}>
        <Switch
          checked={Boolean(settings['draw.shapeOnHold'])}
          label={t('page.draw.shapeOnHold')}
          onCheckedChange={(v) => setSetting('draw.shapeOnHold', v)}
        />
      </Row>
      <Row
        label={t('page.draw.shapeApply')}
        stackOnNarrow={true}
        class={shapeOff ? 'ink-row-sub-item ink-row-off' : 'ink-row-sub-item'}
      >
        <Segmented
          label={t('page.draw.shapeApply')}
          value={settings['draw.shapeApply'] ?? 'suggest'}
          disabled={shapeOff}
          options={[
            { value: 'suggest', label: t('page.draw.shapeApply.suggest') },
            { value: 'auto', label: t('page.draw.shapeApply.auto') },
          ]}
          onChange={(v) => setSetting('draw.shapeApply', v)}
        />
      </Row>
    </Group>
  </section>

  <section class="ink-section">
    <SectionLabel title={t('page.draw.section.draw')} />
    <Group>
      <Row label={t('page.draw.keep')} sub={t('page.draw.keepSub', { key: restoreKeyLabel })}>
        <Switch
          checked={Boolean(settings['draw.keep'])}
          label={t('page.draw.keep')}
          onCheckedChange={(v) => setSetting('draw.keep', v)}
        />
      </Row>
      <Row label={t('page.draw.esc')} stackOnNarrow={true}>
        <Segmented
          label={t('page.draw.escAria')}
          value={settings['draw.esc'] ?? 'step'}
          options={[
            { value: 'step', label: t('page.draw.esc.step') },
            { value: 'exit', label: t('page.draw.esc.exit') },
          ]}
          onChange={(v) => setSetting('draw.esc', v)}
        />
      </Row>
      <Row label={t('page.draw.rightClickPan')} sub={t('page.draw.rightClickPanSub')}>
        <Switch
          checked={Boolean(settings['draw.rightClickPan'])}
          label={t('page.draw.rightClickPan')}
          onCheckedChange={(v) => setSetting('draw.rightClickPan', v)}
        />
      </Row>
    </Group>
  </section>

  <section class="ink-section" data-setting-anchor="board.defaultTemplate">
    <SectionLabel title={t('page.draw.boardSection')} />
    <Group>
      <div class="ink-board-settings-card" role="region" aria-label={t('page.draw.boardPreviewAria')}>
        <div class="ink-board-stage" style:background={selectedBoardMeta.fallbackHex}>
          <img src={BOARD_THUMB_URLS[defaultBoardId]} alt="" class="ink-board-stage-bg" />
          <svg viewBox="0 0 320 72" class="ink-board-stage-svg" aria-hidden="true">
            <path
              d="M 18 46 C 58 18, 98 54, 146 28 S 224 44, 294 22"
              fill="none"
              stroke={selectedMarkerHex}
              stroke-opacity={selectedBoardMeta.markerAlpha}
              stroke-width={Math.min(18, Math.max(8, penWidth * 1.4))}
              stroke-linecap="butt"
            />
            <path
              d="M 18 46 C 58 18, 98 54, 146 28 S 224 44, 294 22"
              fill="none"
              stroke={selectedPenHex}
              stroke-width={Math.min(7, Math.max(2, penWidth * 0.65))}
              stroke-linecap="round"
            />
          </svg>
          <div class="ink-board-stage-overlay">
            <span class="ink-board-stage-name">{t(selectedBoardMeta.labelI18nKey)}</span>
            <span class="ink-board-stage-chips">
              <span class="ink-board-stage-chip">
                <span class="ink-board-stage-dot" style:background={selectedPenHex}></span>
                {t('page.draw.boardPreviewPen')}
              </span>
              <span class="ink-board-stage-chip">
                <span class="ink-board-stage-dot" style:background={selectedMarkerHex}></span>
                {t('page.draw.boardPreviewMarker')}
              </span>
            </span>
          </div>
        </div>

        <div class="ink-board-picker-header">
          <div class="ink-board-picker-label">{t('page.draw.boardDefaultLabel')}</div>
          <div class="ink-board-picker-sub">{t('page.draw.boardDefaultDesc', { shortcut: boardPickerShortcut })} · {boardShortcut}</div>
        </div>

        {#each [
          { key: 'light', heading: t('page.draw.boardLightHeading'), ids: LIGHT_BOARD_IDS },
          { key: 'dark', heading: t('page.draw.boardDarkHeading'), ids: DARK_BOARD_IDS },
        ] as grp (grp.key)}
          <div class="ink-board-group">
            <div class="ink-board-group-title">{grp.heading}</div>
            <div class="ink-board-grid" role="radiogroup" aria-label={grp.heading}>
              {#each grp.ids as bid (bid)}
                {@const sample = allBoardSampleMap[bid]}
                {@const tpl = BOARD_TEMPLATE_MAP[bid]}
                {@const active = defaultBoardId === bid}
                <button
                  type="button"
                  role="radio"
                  aria-checked={active}
                  aria-label={t(tpl.labelI18nKey)}
                  class="ink-board-card ink-focus"
                  class:active
                  onclick={() => setSetting('board.defaultTemplate', bid)}
                >
                  <div class="ink-board-card-thumb" style:background={tpl.fallbackHex}>
                    <img src={BOARD_THUMB_URLS[bid]} alt="" loading="lazy" decoding="async" />
                    <svg viewBox="0 0 84 40" class="ink-board-card-stroke" aria-hidden="true">
                      <path
                        d="M 12 24 C 24 12, 36 28, 50 16 S 66 24, 72 14"
                        fill="none"
                        stroke={sample?.strokeColor ?? selectedPenHex}
                        stroke-width={sample?.strokeWidth ?? 2.5}
                        stroke-linecap="round"
                      />
                    </svg>
                    {#if active}
                      <span class="ink-board-card-check" aria-hidden="true">✓</span>
                    {/if}
                  </div>
                  <div class="ink-board-card-meta">
                    <span class="ink-board-card-name">{t(tpl.shortLabelI18nKey)}</span>
                  </div>
                </button>
              {/each}
            </div>
          </div>
        {/each}
      </div>

      <Row label={t('page.draw.boardAutoInkLabel')} sub={t('page.draw.boardAutoInkDesc')}>
        <Switch
          checked={autoInkColor}
          label={t('page.draw.boardAutoInkLabel')}
          onCheckedChange={(v) => setSetting('board.autoInkColor', v)}
        />
      </Row>
    </Group>
  </section>

  <section class="ink-section">
    <SectionLabel title={t('page.draw.section.zoom')} />
    <Group>
      <Row label={t('page.draw.zoomStartScale')} stackOnNarrow={true}>
        <Segmented
          label={t('page.draw.zoomStartScale')}
          mono={true}
          value={Number(settings['zoom.startScale'] ?? 1.2)}
          options={[
            { value: 1.2, label: '1.2' },
            { value: 1.5, label: '1.5' },
            { value: 1.8, label: '1.8' },
            { value: 2, label: '2' },
            { value: 2.5, label: '2.5' },
            { value: 3, label: '3' },
          ]}
          onChange={(v) => setSetting('zoom.startScale', Number(v))}
        />
      </Row>
      <Row label={t('page.draw.zoomFollow')} stackOnNarrow={true}>
        <Segmented
          label={t('page.draw.zoomFollow')}
          value={settings['zoom.follow'] ?? 'pointer'}
          options={[
            { value: 'pointer', label: t('page.draw.zoomFollow.pointer') },
            { value: 'smooth', label: t('page.draw.zoomFollow.smooth') },
            { value: 'instant', label: t('page.draw.zoomFollow.instant') },
          ]}
          onChange={(v) => setSetting('zoom.follow', v)}
        />
      </Row>
      <Row
        label={t('page.draw.zoomCursorStyle')}
        sub={t(`page.draw.zoomCursorStyleSub.${zoomCursorStyle}`)}
        stackOnNarrow={true}
      >
        <div class="ink-zoom-cursor-picker">
          <span
            class="ink-zoom-cursor-preview"
            role="img"
            aria-label={t('page.draw.zoomCursorPreviewAria')}
            data-style={zoomCursorStyle}
          >
            <svg class="ink-zoom-mini-arrow" viewBox="0 0 14 21" fill="none" aria-hidden="true">
              <path
                d="M1 1.2L1 17.6L4.9 13.7L7.6 19.5L9.9 18.4L7.2 12.6L12.6 12.6L1 1.2Z"
                fill="currentColor"
                stroke="var(--ink-surface)"
                stroke-width="1.35"
                stroke-linejoin="round"
              />
            </svg>
            {#if zoomCursorStyle === 'brackets'}
              <svg class="ink-zoom-mini-brackets" viewBox="0 0 20 20" fill="none" aria-hidden="true">
                <g stroke="var(--ink-accent-icon)" stroke-width="1.75" stroke-linecap="round">
                  <path d="M2.2 6.4V2.2H6.4" />
                  <path d="M13.6 2.2H17.8V6.4" />
                  <path d="M2.2 13.6V17.8H6.4" />
                  <path d="M13.6 17.8H17.8V13.6" />
                </g>
              </svg>
            {:else if zoomCursorStyle === 'ring'}
              <span class="ink-zoom-mini-ring" aria-hidden="true"></span>
            {:else if zoomCursorStyle === 'drop'}
              <span class="ink-zoom-mini-drop" aria-hidden="true"></span>
            {:else if zoomCursorStyle === 'pill'}
              <span class="ink-zoom-mini-pill ink-mono" aria-hidden="true">×1.8</span>
            {:else if zoomCursorStyle === 'pulse'}
              <span class="ink-zoom-mini-pulse" aria-hidden="true"></span>
            {/if}
          </span>
          <Segmented
            label={t('page.draw.zoomCursorStyle')}
            value={zoomCursorStyle}
            options={[
              { value: 'brackets', label: t('page.draw.zoomCursorStyle.brackets') },
              { value: 'ring', label: t('page.draw.zoomCursorStyle.ring') },
              { value: 'drop', label: t('page.draw.zoomCursorStyle.drop') },
              { value: 'pill', label: t('page.draw.zoomCursorStyle.pill') },
              { value: 'pulse', label: t('page.draw.zoomCursorStyle.pulse') },
            ]}
            onChange={(v) => setSetting('zoom.cursorStyle', v)}
          />
        </div>
      </Row>
      <Row label={t('page.draw.zoomMinimap')} sub={t('page.draw.zoomMinimapSub')}>
        <Switch
          checked={Boolean(settings['zoom.minimap'])}
          label={t('page.draw.zoomMinimap')}
          onCheckedChange={(v) => setSetting('zoom.minimap', v)}
        />
      </Row>
      {#if platform === 'windows'}
        <Row label={t('page.draw.zoomShareCompat')} sub={t('page.draw.zoomShareCompatSub')}>
          <Switch
            checked={Boolean(settings['zoom.shareCompat'])}
            label={t('page.draw.zoomShareCompat')}
            onCheckedChange={(v) => setSetting('zoom.shareCompat', v)}
          />
        </Row>
      {/if}
    </Group>
  </section>
    </div>
  </div>
</div>

<style>
  /* R2-FIX-12: "도형 바꾸는 방식"을 "멈추면 도형으로" 하위 행으로 들여쓰기·연결 표시 */
  :global(.ink-row-wrap.ink-row-sub-item .ink-row) {
    padding-left: 28px;
    position: relative;
  }

  :global(.ink-row-wrap.ink-row-sub-item .ink-row::before) {
    content: '';
    position: absolute;
    left: 14px;
    top: 8px;
    height: 14px;
    width: 7px;
    border-left: 1.5px solid var(--ink-line-strong);
    border-bottom: 1.5px solid var(--ink-line-strong);
    border-bottom-left-radius: 3px;
  }

  :global(.ink-row-wrap.ink-row-off) {
    opacity: 0.45;
    pointer-events: none;
  }

  .ink-page {
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
    overflow: hidden;
  }

  .ink-page-head {
    flex: none;
    padding: 18px var(--ink-win-controls-reserve, 60px) 10px 26px;
  }

  .ink-page-title {
    margin: 0;
    font-family: var(--ink-font-display);
    font-size: 19px;
    font-weight: 600;
    color: var(--ink-text);
    white-space: nowrap;
    user-select: none;
  }

  .ink-page-body {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    overscroll-behavior: contain;
    scrollbar-gutter: stable;
    padding: 2px 20px 22px 26px;
  }

  .ink-page-inner {
    width: 100%;
    max-width: 880px;
    display: flex;
    flex-direction: column;
    gap: 10px;
  }

  .ink-section {
    display: flex;
    flex-direction: column;
  }

  .ink-pen-colors {
    display: inline-flex;
    align-items: center;
    flex-wrap: wrap;
    justify-content: flex-end;
    gap: 6px;
  }

  .ink-pen-swatch {
    width: 20px;
    height: 20px;
    border: 0;
    border-radius: 50%;
    padding: 0;
    display: grid;
    place-items: center;
    font-size: 9.5px;
    font-weight: 500;
    cursor: pointer;
  }

  .ink-pen-swatch[data-selected='true'] {
    box-shadow: 0 0 0 2px var(--ink-group-bg), 0 0 0 3.5px var(--ink-text);
  }

  .ink-slider-wrap {
    display: inline-flex;
    align-items: center;
    gap: 10px;
    max-width: 100%;
  }

  :global(.ink-slider) {
    position: relative;
    display: flex;
    align-items: center;
    width: clamp(104px, 28cqi, 150px);
    height: 18px;
    touch-action: none;
    user-select: none;
    cursor: pointer;
  }

  .ink-slider-track {
    position: relative;
    display: block;
    width: 100%;
    height: 4px;
    border-radius: 2px;
    background: var(--ink-line);
    overflow: hidden;
  }

  :global(.ink-slider-range) {
    position: absolute;
    height: 100%;
    background: var(--ink-invert);
  }

  :global(.ink-slider-thumb) {
    display: block;
    width: 14px;
    height: 14px;
    border-radius: 50%;
    background: var(--ink-surface);
    box-shadow: var(--ink-shadow-slider-thumb);
    cursor: grab;
  }

  .ink-slider-val {
    font-size: 11.5px;
    min-width: 28px;
    text-align: right;
    color: var(--ink-text);
  }

  /* R2-FIX-12: 단추가 아닌 비대화형 미리보기 프레임으로 구분 */
  .ink-board-settings-card {
    display: flex;
    flex-direction: column;
    gap: 12px;
    padding: 12px 14px;
    min-width: 0;
  }

  .ink-board-stage {
    position: relative;
    height: 76px;
    border-radius: var(--ink-r-row, 8px);
    overflow: hidden;
    border: 1px solid var(--ink-line);
    box-shadow: var(--ink-board-stage-shadow);
  }

  .ink-board-stage-bg {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    object-fit: cover;
    display: block;
    opacity: 0.92;
  }

  .ink-board-stage-svg {
    position: relative;
    display: block;
    width: 100%;
    height: 100%;
    z-index: 1;
  }

  .ink-board-stage-overlay {
    position: absolute;
    inset: auto 8px 6px 8px;
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    z-index: 2;
    pointer-events: none;
  }

  .ink-board-stage-name {
    font-size: 11px;
    font-weight: 600;
    padding: 2px 7px;
    border-radius: 999px;
    background: var(--ink-hud-bg-soft);
    color: var(--ink-pen-fg-light);
  }

  .ink-board-stage-chips {
    display: inline-flex;
    align-items: center;
    gap: 6px;
  }

  .ink-board-stage-chip {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    font-size: 10.5px;
    padding: 2px 7px;
    border-radius: 999px;
    background: var(--ink-hud-bg-soft);
    color: var(--ink-pen-fg-light);
  }

  .ink-board-stage-dot {
    width: 7px;
    height: 7px;
    border-radius: 999px;
    box-shadow: var(--ink-draw-dot-ring);
  }

  .ink-board-picker-header {
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  .ink-board-picker-label {
    font-size: 13px;
    font-weight: 600;
    color: var(--ink-text);
  }

  .ink-board-picker-sub {
    font-size: 11.5px;
    color: var(--ink-text-sub);
  }

  .ink-board-group {
    display: flex;
    flex-direction: column;
    gap: 6px;
    min-width: 0;
  }

  .ink-board-group-title {
    font-size: 11px;
    font-weight: 600;
    color: var(--ink-text-sub);
  }

  .ink-board-grid {
    display: grid;
    grid-template-columns: repeat(5, minmax(0, 1fr));
    gap: 8px;
    min-width: 0;
  }

  @container settings-win (width < 620px) {
    .ink-board-grid {
      grid-template-columns: repeat(2, minmax(0, 1fr));
    }
  }

  .ink-board-card {
    padding: 4px;
    border-radius: var(--ink-r-row, 8px);
    border: 1px solid var(--ink-line);
    background: var(--ink-raised);
    color: var(--ink-text);
    display: flex;
    flex-direction: column;
    gap: 4px;
    min-width: 0;
    cursor: pointer;
    text-align: left;
  }

  .ink-board-card:hover {
    border-color: var(--ink-line-strong);
  }

  .ink-board-card.active {
    border-color: var(--ink-accent);
    box-shadow: inset 0 0 0 1px var(--ink-accent);
  }

  .ink-board-card-thumb {
    position: relative;
    width: 100%;
    aspect-ratio: 16 / 9;
    border-radius: 5px;
    overflow: hidden;
    border: 1px solid var(--ink-line-soft);
  }

  .ink-board-card-thumb img {
    width: 100%;
    height: 100%;
    object-fit: cover;
    display: block;
  }

  .ink-board-card-stroke {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    pointer-events: none;
  }

  .ink-board-card-check {
    position: absolute;
    top: 3px;
    right: 3px;
    width: 15px;
    height: 15px;
    border-radius: 999px;
    background: var(--ink-accent);
    color: var(--ink-pen-fg-light);
    font-size: 9.5px;
    font-weight: 700;
    display: inline-flex;
    align-items: center;
    justify-content: center;
  }

  .ink-board-card-meta {
    display: flex;
    align-items: center;
    min-width: 0;
    padding: 0 2px;
  }

  .ink-board-card-name {
    font-size: 11px;
    line-height: 1.25;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .ink-zoom-cursor-picker {
    display: inline-flex;
    align-items: center;
    flex-wrap: wrap;
    justify-content: flex-end;
    gap: 8px;
    max-width: 100%;
  }

  .ink-zoom-cursor-preview {
    position: relative;
    width: 34px;
    height: 24px;
    border-radius: var(--ink-r-key);
    border: 1px solid var(--ink-line);
    background: var(--ink-raised);
    color: var(--ink-text);
    flex: none;
    overflow: hidden;
    user-select: none;
  }

  .ink-zoom-mini-arrow {
    position: absolute;
    left: 12px;
    top: 6px;
    width: 9px;
    height: 13px;
  }

  .ink-zoom-mini-brackets {
    position: absolute;
    left: 5px;
    top: -1px;
    width: 14px;
    height: 14px;
  }

  .ink-zoom-mini-ring {
    position: absolute;
    left: 5px;
    top: -1px;
    width: 14px;
    height: 14px;
    border-radius: 50%;
    box-sizing: border-box;
    border: 1.5px solid var(--ink-accent-icon);
  }

  .ink-zoom-mini-drop {
    position: absolute;
    left: 20px;
    top: 14px;
    width: 5px;
    height: 5px;
    border-radius: 50%;
    background: var(--ink-accent-icon);
    box-shadow: 0 0 0 1px var(--ink-surface);
  }

  .ink-zoom-mini-pill {
    position: absolute;
    right: 2px;
    bottom: 2px;
    padding: 0 3px;
    border-radius: 999px;
    background: var(--ink-island);
    color: var(--ink-island-accent-text);
    font-size: 8px;
    line-height: 1.3;
    font-weight: 600;
  }

  .ink-zoom-mini-pulse {
    position: absolute;
    left: 5px;
    top: -1px;
    width: 14px;
    height: 14px;
    border-radius: 50%;
    box-sizing: border-box;
    border: 1.25px dashed var(--ink-accent-icon);
    opacity: 0.7;
  }

  @container settings-win (width < 700px) {
    .ink-page-head {
      padding: 14px var(--ink-win-controls-reserve, 60px) 8px 16px;
    }

    .ink-page-body {
      padding: 2px 12px 18px 16px;
    }
  }

  @container settings-win (height < 520px) {
    .ink-page-head {
      padding-top: 12px;
      padding-bottom: 6px;
    }
  }
</style>
