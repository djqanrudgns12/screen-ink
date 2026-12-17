<script>
  import { tick } from 'svelte';
  import AppIcon from '../icons/AppIcon.svelte';
  import Icon from '../icons/Icon.svelte';
  import TrayPopover from '../components/TrayPopover.svelte';
  import Switch from '../components/Switch.svelte';
  import Keycap from '../components/Keycap.svelte';
  import { locale, syncLang, t } from '../i18n/index.svelte.js';
  import { attachSelfLayoutReporter } from '../models/selfLayoutReporter.js';
  import { logUiError, runAction as runCommandAction } from '../models/command.js';
  import { primaryShortcut } from '../models/shortcutDisplay.js';
  import { trackUi } from '../models/telemetryUi.js';
  import {
    EXTRA_CAPTURE_ACTIONS,
    compactTrayShortcut,
    formatElapsed,
    resolveQuickTile,
    resolveTrayStatus,
    resolveTrayUpdateLine,
  } from '../models/trayMenu.js';
  import { resolveIncomingUpdate } from '../models/updatePopup.js';
  import { exportShortcutSheetPdf } from '../pdf/download.js';

  /**
   * S01 메뉴 막대 / 작업 표시줄 팝오버 화면(C02-A Pure Ceramic Slim / C02-E Obsidian Ceramic Dark Pair).
   * - 236×294px 초슬림 비율(글자 크게 256px) · 전 기능 단축키 완비(겹침 0%)
   * - 고정 높이 내부 하위 뷰(더 보기) · 클립보드 보관함 2칩 프리뷰 · 단축키 PDF 원클릭 저장
   * @type {{
   *   client: import('@screen-ink/client').InkClient,
   *   onClose?: () => void,
   *   class?: string,
   * }}
   */
  let { client, onClose = undefined, class: className = '' } = $props();

  let state = $state.raw(null);
  /** @type {import('@screen-ink/client').VaultSnapshot | null} */
  let vault = $state.raw(null);
  let moreOpen = $state(false);
  /** 업데이트 후보 스냅샷(`screen-ink://update`) — 팝업 억제·보류·미루기와 무관하게 늘 보여 준다 */
  let updateSnapshot = $state.raw(null);
  let updateRevision = 0;
  /** @type {number | null} */
  let moreBodyHeight = $state(null);
  let exportingPdf = $state(false);

  /** @type {HTMLElement | null} */
  let popoverEl = $state(null);
  /** @type {HTMLElement | null} */
  let mainBodyEl = $state(null);
  /** @type {HTMLButtonElement | null} */
  let moreBtnEl = $state(null);
  /** @type {HTMLButtonElement | null} */
  let backBtnEl = $state(null);
  const extraGroupId = $props.id();

  $effect(() => attachSelfLayoutReporter(popoverEl, client, 'ink-popover'));

  $effect(() => {
    if (typeof window === 'undefined' || typeof document === 'undefined') return;
    const resetExpanded = () => {
      resetMoreView();
    };
    const onVisibility = () => {
      if (document.hidden) resetMoreView();
    };
    window.addEventListener('blur', resetExpanded);
    document.addEventListener('visibilitychange', onVisibility);
    return () => {
      window.removeEventListener('blur', resetExpanded);
      document.removeEventListener('visibilitychange', onVisibility);
    };
  });

  $effect(() => {
    let acceptInitial = true;
    let alive = true;
    client.getState().then((s) => {
      if (!acceptInitial || !alive) return;
      state = s;
      syncLang(s);
    });
    if (typeof client.vaultList === 'function') {
      client
        .vaultList()
        .then((snap) => {
          if (alive && snap) vault = snap;
        })
        .catch(() => {});
    }
    /** @param {any} raw */
    const applyUpdate = (raw) => {
      // 철회(`snapshot: null`) 뒤에 늦게 온 옛 리비전이 줄을 되살리지 않게 리비전 역행을 막는다.
      const next = resolveIncomingUpdate(updateRevision, raw);
      if (!next.accept) return;
      updateRevision = next.revision;
      updateSnapshot = next.snapshot;
    };
    if (typeof client.getUpdateState === 'function') {
      Promise.resolve(client.whenUpdateReady?.())
        .then(() => client.getUpdateState?.())
        .then((env) => {
          if (alive) applyUpdate(env);
        })
        .catch(() => {});
    }
    const off = client.subscribe((e) => {
      if (!alive) return;
      if (e.type === 'state') {
        acceptInitial = false;
        state = e.state;
        syncLang(e.state);
      } else if (e.type === 'vault' && e.vault) {
        vault = e.vault;
      } else if (e.type === 'update') {
        applyUpdate(e.update);
      }
    });
    return () => {
      alive = false;
      acceptInitial = false;
      off();
    };
  });

  function comboOf(id) {
    return state?.shortcuts?.find((s) => s.id === id)?.combo ?? '';
  }

  let platform = $derived(state?.platform === 'macos' ? 'macos' : 'windows');
  let textScale = $derived(state?.settings?.['general.textScale'] === 'large' ? 'large' : 'normal');
  let hotkeysEnabled = $derived(state?.hotkeysEnabled ?? true);
  let recording = $derived(Boolean(state?.recording?.active));
  let pinnedCount = $derived(state?.pinnedCount ?? 0);
  let pinCount = $derived(state?.pins ?? 0);
  let hiddenPins = $derived(state?.hiddenPins ?? 0);
  let shownPins = $derived(Math.max(0, pinCount - hiddenPins));
  let allPinsHidden = $derived(pinCount > 0 && hiddenPins >= pinCount);
  let somePinsHidden = $derived(pinCount > 0 && hiddenPins > 0 && hiddenPins < pinCount);
  let status = $derived(resolveTrayStatus(state));
  let quickTile = $derived(resolveQuickTile(state?.settings?.['capture.quickMode']));
  let vaultPreview = $derived((vault?.entries ?? []).slice(0, 2));
  let settingsCombo = $derived(primaryShortcut(',', platform));
  let updateLine = $derived(resolveTrayUpdateLine(updateSnapshot));
  let updateLineText = $derived(
    updateLine?.version ? t('tray.update.line', { version: updateLine.version }) : t('tray.update.lineUnknown'),
  );

  function resolvedThemeName() {
    const pref = state?.settings?.['general.theme'] ?? state?.theme;
    if (pref === 'dark' || pref === 'light') return pref;
    if (typeof document !== 'undefined') {
      const attr = popoverEl?.closest('[data-theme]')?.getAttribute('data-theme') || document.documentElement.getAttribute('data-theme');
      if (attr === 'dark' || attr === 'light') return attr;
    }
    if (typeof window !== 'undefined' && typeof window.matchMedia === 'function') {
      return window.matchMedia('(prefers-color-scheme: dark)').matches ? 'dark' : 'light';
    }
    return 'light';
  }

  /** @param {string} action @param {string} [itemKey] @param {'main' | 'more'} [viewName] */
  function runAction(action, itemKey = action, viewName = moreOpen ? 'more' : 'main') {
    trackUi(client, 'tray_item_clicked', {
      item: itemKey,
      view: viewName,
      platform,
      theme: resolvedThemeName(),
      hotkeys_enabled: hotkeysEnabled,
    });
    void runCommandAction(
      client,
      `tray.run:${action}`,
      () => {
        return client.run(/** @type {any} */ (action));
      },
      {
        onResync: (s) => {
          state = s;
          syncLang(s);
        },
      },
    );
  }

  /** @param {boolean} next */
  function handleHotkeysToggle(next) {
    const prev = hotkeysEnabled;
    if (state) {
      state = { ...state, hotkeysEnabled: next };
    }
    void runCommandAction(
      client,
      'tray.setHotkeysEnabled',
      () => {
        return client.setHotkeysEnabled(next);
      },
      {
        onRollback: () => {
          if (state) {
            state = { ...state, hotkeysEnabled: prev };
          }
        },
        onResync: (s) => {
          state = s;
          syncLang(s);
        },
      },
    );
  }

  function resetMoreView() {
    moreOpen = false;
    moreBodyHeight = null;
  }

  async function openMoreView() {
    const measured = mainBodyEl ? Math.ceil(mainBodyEl.getBoundingClientRect().height) : 0;
    moreBodyHeight = measured > 0 ? measured : null;
    moreOpen = true;
    await tick();
    backBtnEl?.focus({ preventScroll: true });
  }

  async function closeMoreView() {
    resetMoreView();
    await tick();
    moreBtnEl?.focus({ preventScroll: true });
  }

  async function handleExportShortcutPdf() {
    if (exportingPdf) return;
    exportingPdf = true;
    trackUi(client, 'tray_item_clicked', {
      item: 'shortcut_pdf',
      view: moreOpen ? 'more' : 'main',
      platform,
      theme: resolvedThemeName(),
      hotkeys_enabled: hotkeysEnabled,
    });
    resetMoreView();
    try {
      await Promise.resolve(client.run('popover.close')).catch(() => {});
      await exportShortcutSheetPdf(client, {
        shortcuts: state?.shortcuts ?? [],
        lang: locale.lang,
        os: platform,
        version: state?.version,
        fkeyStandardConfirmed: state?.keyboard?.fkeyStatus === 'standardConfirmed',
      });
    } catch (err) {
      logUiError(client, 'tray.exportShortcutPdf', err);
    } finally {
      exportingPdf = false;
    }
  }

  /** @param {string} id */
  function tileCombo(id, maxChars = 7) {
    return compactTrayShortcut(comboOf(id), platform, maxChars);
  }
</script>

<TrayPopover
  bind:rootEl={popoverEl}
  label={t('tray.menu.aria')}
  {platform}
  {textScale}
  inSubView={moreOpen}
  onBack={() => void closeMoreView()}
  onClose={() => {
    resetMoreView();
    onClose?.();
  }}
  onOpenSettings={() => runAction('settings.open', 'settings')}
  class={className}
>
  {#snippet header()}
    <AppIcon size={16} />
    <span class="ink-tray-brand">{t('tray.brand')}</span>
    {#if status.kind === 'recording'}
      <span class="ink-tray-status" data-tone="danger">
        <i class="ink-tray-dot" data-tone="danger"></i>
        <span>
          {t('tray.status.recording')}
          <span class="ink-mono">{formatElapsed(status.elapsedMs)}</span>
        </span>
      </span>
    {:else if status.kind === 'permission'}
      <button
        type="button"
        class="ink-tray-status ink-tray-status-btn ink-focus"
        data-tone="attn"
        data-self-role="interactiveControl"
        onclick={() => runAction(status.action ?? 'firstRun.open', 'permission')}
      >
        <i class="ink-tray-dot" data-tone="attn"></i>
        <span>{t('tray.status.permission')}</span>
      </button>
    {:else if status.kind === 'paused'}
      <span class="ink-tray-status" data-tone="off">
        <i class="ink-tray-dot" data-tone="off"></i>
        <span>{t('tray.status.paused')}</span>
      </span>
    {:else if status.kind === 'conflict'}
      <button
        type="button"
        class="ink-tray-status ink-tray-status-btn ink-focus"
        data-tone="attn"
        data-self-role="interactiveControl"
        onclick={() => runAction(status.action ?? 'settings.open', 'conflict')}
      >
        <i class="ink-tray-dot" data-tone="attn"></i>
        <span>{t('tray.status.conflict', { n: status.count ?? 0 })}</span>
      </button>
    {:else}
      <span class="ink-tray-status" data-tone="ok">
        <i class="ink-tray-dot" data-tone="ok"></i>
        <span>{t('tray.status.ready')}</span>
      </span>
    {/if}
  {/snippet}

  {#if !moreOpen}
    <div bind:this={mainBodyEl} class="ink-tray-main" data-view="main">
      <!-- 0. 새 버전 줄 (후보가 없으면 0px · 누르면 업데이트 창을 연다 — Store판도 창 열기까지만) -->
      {#if updateLine}
        <div class="ink-tray-cond-row" data-update-line={updateLine.status} data-self-role="rowItem">
          <button
            type="button"
            role="menuitem"
            class="ink-tray-cond-main ink-focus"
            data-self-role="interactiveControl"
            data-menu-label={updateLineText}
            onclick={() => runAction('update.open', 'update', 'main')}
          >
            <Icon name="refresh-cw" size={13} strokeWidth={1.6} accent={true} />
            <span class="ink-tray-cond-text">{updateLineText}</span>
          </button>
          <button
            type="button"
            class="ink-tray-cond-chip ink-focus"
            data-tone="accent"
            data-self-role="interactiveControl"
            onclick={() => runAction('update.open', 'update', 'main')}
          >
            {t('tray.update.action')}
          </button>
        </div>
      {/if}

      <!-- 1. 듀얼 히어로 (16:10 · 영역 캡처 F1 | 화면 그리기 ⌃1/Ctrl+1) -->
      <div class="ink-tray-heroes" role="group" aria-label={t('tray.menu.aria')} data-self-role="cardGroup">
        <button
          type="button"
          role="menuitem"
          class="ink-tray-hero ink-focus"
          data-hero="primary"
          data-menu-label={t('tray.tile.regionFull')}
          data-self-role="interactiveControl"
          onclick={() => runAction('capture.region', 'capture.region', 'main')}
        >
          <span class="ink-tray-hero-top">
            <span class="ink-tray-hero-ico">
              <Icon name="region" size={17} strokeWidth={1.6} accent={true} inverted={true} />
            </span>
            {#if comboOf('region')}
              <Keycap
                combo={comboOf('region')}
                {platform}
                variant={hotkeysEnabled ? 'ghost-hero' : 'ghost-dim'}
              />
            {/if}
          </span>
          <span class="ink-tray-hero-label">{t('tray.tile.regionFull')}</span>
        </button>

        <button
          type="button"
          role="menuitem"
          class="ink-tray-hero ink-focus"
          data-hero="secondary"
          data-menu-label={t('tray.item.drawFull')}
          data-self-role="interactiveControl"
          onclick={() => runAction('draw', 'draw', 'main')}
        >
          <span class="ink-tray-hero-top">
            <span class="ink-tray-hero-ico is-draw">
              <Icon name="draw" size={17} strokeWidth={1.6} accent={false} />
            </span>
            {#if comboOf('draw')}
              <Keycap
                combo={comboOf('draw')}
                {platform}
                variant={hotkeysEnabled ? 'ghost' : 'ghost-dim'}
              />
            {/if}
          </span>
          <span class="ink-tray-hero-label">{t('tray.item.drawFull')}</span>
        </button>
      </div>

      <!-- 2. 4열 마이크로 세라믹 타일 (전체·확대·칠판·타이머 — 모든 단축키 겹침 0%) -->
      <div class="ink-tray-grid4" role="group" aria-label={t('tray.menu.aria')} data-self-role="cardGroup">
        {#each [
          {
            id: quickTile.id,
            icon: quickTile.icon,
            label: t(quickTile.shortLabelKey ?? quickTile.labelKey),
            fullLabel: t(quickTile.labelKey),
            slotId: quickTile.slotId,
            action: quickTile.action,
          },
          {
            id: 'zoom',
            icon: 'zoom',
            label: t('tray.item.zoom'),
            fullLabel: t('tray.item.zoom'),
            slotId: 'zoom',
            action: 'zoom',
          },
          {
            id: 'board',
            icon: 'board',
            label: t('tray.item.boardShort'),
            fullLabel: t('tray.item.board'),
            slotId: 'board',
            action: 'board',
          },
          {
            id: 'timer',
            icon: 'timer',
            label: t('tray.item.timer'),
            fullLabel: t('tray.item.timer'),
            slotId: 'timer',
            action: 'timer.open',
          },
        ] as tile (tile.id)}
          {@const rawCombo = comboOf(tile.slotId)}
          {@const shortCombo = tileCombo(tile.slotId, 7)}
          <button
            type="button"
            role="menuitem"
            class="ink-tray-tile4 ink-focus"
            data-menu-label={tile.fullLabel}
            data-self-role="interactiveControl"
            title={rawCombo && shortCombo !== rawCombo ? `${tile.fullLabel} (${rawCombo})` : tile.fullLabel}
            onclick={() => runAction(tile.action, tile.action, 'main')}
          >
            <span class="ink-tray-tile4-ico">
              <Icon name={tile.icon} size={15} strokeWidth={1.55} accent={false} />
            </span>
            <span class="ink-tray-tile4-label">{tile.label}</span>
            {#if shortCombo}
              <span class="ink-tray-tile4-key">
                <Keycap
                  combo={shortCombo}
                  {platform}
                  variant={hotkeysEnabled ? 'ghost' : 'ghost-dim'}
                />
              </span>
            {/if}
          </button>
        {/each}
      </div>

      <!-- 3. 클립보드 보관함 웜 인셋 바 (⌥2 / Alt+2 + 2칩 라이브 프리뷰) -->
      <div class="ink-tray-vault-wrap" data-self-role="rowItem">
        <button
          type="button"
          role="menuitem"
          class="ink-tray-vault ink-focus"
          data-menu-label={t('clipboard.title')}
          data-self-role="interactiveControl"
          onclick={() => runAction('vault.toggle', 'vault', 'main')}
        >
          <span class="ink-tray-vault-left">
            <span class="ink-tray-vault-ico">
              <Icon name="clipboard" size={14} strokeWidth={1.55} accent={false} />
            </span>
            <span class="ink-tray-vault-label">{t('clipboard.title')}</span>
            {#if comboOf('clipboardVault')}
              <Keycap
                combo={comboOf('clipboardVault')}
                {platform}
                variant={hotkeysEnabled ? 'ghost' : 'ghost-dim'}
              />
            {/if}
          </span>
          <span class="ink-tray-vault-right" aria-hidden="true">
            {#if vault?.paused}
              <span class="ink-vault-chip is-lock">
                <Icon name="lock" size={10} strokeWidth={1.7} accent={false} />
              </span>
            {:else if vaultPreview.length > 0}
              {#each vaultPreview as entry (entry.id)}
                {#if entry.kind === 'image' && entry.image?.thumbUrl}
                  <span class="ink-vault-chip is-img">
                    <img src={entry.image.thumbUrl} alt="" />
                  </span>
                {:else if entry.kind === 'color' && entry.color?.hex}
                  <span class="ink-vault-chip is-dot">
                    <i class="ink-vault-swatch" style:background={entry.color.hex}></i>
                  </span>
                {:else}
                  <span class="ink-vault-chip is-text">
                    <Icon name="file-text" size={10} strokeWidth={1.6} accent={false} />
                  </span>
                {/if}
              {/each}
            {:else}
              <span class="ink-vault-chip is-text">
                <Icon name="image" size={10} strokeWidth={1.5} accent={false} />
              </span>
              <span class="ink-vault-chip is-dot">
                <i class="ink-vault-swatch is-amber"></i>
              </span>
            {/if}
            <span class="ink-tray-chevron">
              <Icon name="chevron-left" size={11} strokeWidth={1.7} accent={false} />
            </span>
          </span>
        </button>
      </div>

      <!-- 4. 하단 3열 정밀 유틸리티 레일 (붙이기 ⌥3 | 녹화 F3 | 더 보기 ›) -->
      <div class="ink-tray-rail3" role="group" aria-label={t('tray.menu.aria')} data-self-role="cardGroup">
        <button
          type="button"
          role="menuitem"
          class="ink-tray-rail-btn ink-focus"
          data-menu-label={t('tray.item.pinQuick')}
          data-self-role="interactiveControl"
          onclick={() => runAction('pins.fromClipboard', 'pins.fromClipboard', 'main')}
        >
          <span class="ink-tray-rail-ico">
            <Icon name="pin" size={13} strokeWidth={1.55} accent={false} />
          </span>
          <span class="ink-tray-rail-label">{t('tray.item.pinQuick')}</span>
          {#if comboOf('pin')}
            <Keycap
              combo={tileCombo('pin', 7)}
              {platform}
              variant={hotkeysEnabled ? 'ghost' : 'ghost-dim'}
            />
          {/if}
        </button>

        <button
          type="button"
          role="menuitem"
          class="ink-tray-rail-btn ink-focus"
          data-recording={recording ? 'true' : undefined}
          data-menu-label={recording ? t('tray.tile.recordStop') : t('tray.tile.record')}
          data-self-role="interactiveControl"
          onclick={() => runAction('record.toggle', 'record.toggle', 'main')}
        >
          <span class="ink-tray-rail-ico">
            <Icon name="record" size={13} strokeWidth={1.6} accent={true} />
          </span>
          <span class="ink-tray-rail-label">{recording ? t('tray.tile.recordStop') : t('tray.tile.record')}</span>
          {#if comboOf('record')}
            <Keycap
              combo={tileCombo('record', 5)}
              {platform}
              variant={hotkeysEnabled ? 'ghost' : 'ghost-dim'}
            />
          {/if}
        </button>

        <button
          bind:this={moreBtnEl}
          type="button"
          role="menuitem"
          class="ink-tray-rail-btn is-more ink-focus"
          aria-expanded={moreOpen}
          aria-controls={moreOpen ? extraGroupId : undefined}
          data-menu-label={t('tray.capture.more')}
          data-self-role="interactiveControl"
          onclick={() => void openMoreView()}
        >
          <span class="ink-tray-rail-label">{t('tray.action.moreShort')}</span>
          <span class="ink-tray-chevron">
            <Icon name="chevron-left" size={10} strokeWidth={1.7} accent={false} />
          </span>
        </button>
      </div>

      <!-- 5. 조건부 상태 띠 (idle 시 0px · 붙인 핀 / 항상 위 창 존재 시에만 표시) -->
      {#if pinCount > 0}
        <div class="ink-tray-cond-row" data-hidden={allPinsHidden ? 'true' : undefined} data-self-role="rowItem">
          <button
            type="button"
            role="menuitem"
            class="ink-tray-cond-main ink-focus"
            data-self-role="interactiveControl"
            data-menu-label={allPinsHidden
              ? t('tray.item.pinsHidden', { n: pinCount })
              : somePinsHidden
                ? t('tray.item.pinsPartial', { shown: shownPins, total: pinCount })
                : t('tray.item.pinsCount', { n: pinCount })}
            onclick={() => runAction('pins.toggleVisibility', 'pins.toggleVisibility', 'main')}
          >
            <Icon name="pin" size={13} strokeWidth={1.55} accent={false} />
            <span class="ink-tray-cond-text">
              {allPinsHidden
                ? t('tray.item.pinsHidden', { n: pinCount })
                : somePinsHidden
                  ? t('tray.item.pinsPartial', { shown: shownPins, total: pinCount })
                  : t('tray.item.pinsCount', { n: pinCount })}
            </span>
            {#if comboOf('pinToggle')}
              <Keycap combo={comboOf('pinToggle')} {platform} variant="ghost" />
            {/if}
          </button>
          <button
            type="button"
            class="ink-tray-cond-chip ink-focus"
            data-self-role="interactiveControl"
            onclick={() => runAction('pins.closeAll', 'pins.closeAll', 'main')}
          >
            {t('tray.action.closeAll')}
          </button>
        </div>
      {/if}

      {#if platform !== 'macos' && pinnedCount > 0}
        <div class="ink-tray-cond-row" data-self-role="rowItem">
          <button
            type="button"
            role="menuitem"
            class="ink-tray-cond-main ink-focus"
            data-self-role="interactiveControl"
            data-menu-label={t('tray.item.topmost')}
            onclick={() => runAction('pin.toggle', 'pin.toggle', 'main')}
          >
            <Icon name="window-top" size={13} strokeWidth={1.55} accent={false} />
            <span class="ink-tray-cond-text">{t('tray.item.topmost')}</span>
            <span class="ink-pin-count ink-mono">{pinnedCount}</span>
          </button>
          <button
            type="button"
            class="ink-tray-cond-chip ink-focus"
            data-self-role="interactiveControl"
            aria-label={t('topmost.trayRelease', { n: pinnedCount })}
            title={t('topmost.trayRelease', { n: pinnedCount })}
            onclick={() => runAction('pin.releaseAll', 'pin.releaseAll', 'main')}
          >
            {t('tray.action.releaseAll')}
          </button>
        </div>
      {/if}
    </div>
  {:else}
    <!-- 고정 높이 내부 하위 뷰 (moreOpen=true) -->
    <div
      class="ink-tray-more"
      data-view="more"
      style:height={moreBodyHeight ? `${moreBodyHeight}px` : undefined}
    >
      <div class="ink-tray-more-head" data-self-role="rowItem">
        <button
          bind:this={backBtnEl}
          type="button"
          role="menuitem"
          class="ink-tray-back ink-focus"
          data-menu-label={t('tray.more.back')}
          data-self-role="interactiveControl"
          onclick={() => void closeMoreView()}
        >
          <Icon name="chevron-left" size={13} strokeWidth={1.7} accent={false} />
          <span>{t('tray.more.title')}</span>
        </button>
      </div>

      <div class="ink-tray-more-scroll">
        <div id={extraGroupId} class="ink-extra-capture" role="group" aria-label={t('tray.capture.more')} data-self-role="cardGroup">
          {#each EXTRA_CAPTURE_ACTIONS as { id, icon } (id)}
            {@const combo = comboOf(id)}
            <button
              type="button"
              role="menuitem"
              class="ink-tray-subrow ink-focus"
              data-menu-label={t(`tray.capture.${id}`)}
              data-self-role="interactiveControl"
              onclick={() => {
                resetMoreView();
                runAction(`capture.${id}`, `capture.${id}`, 'more');
              }}
            >
              <span class="ink-tray-subrow-ico">
                <Icon name={icon} size={13} strokeWidth={1.55} accent={false} />
              </span>
              <span class="ink-tray-subrow-label">{t(`tray.capture.${id}`)}</span>
              {#if combo}
                <Keycap
                  {combo}
                  {platform}
                  variant={hotkeysEnabled ? 'ghost' : 'ghost-dim'}
                />
              {/if}
            </button>
          {/each}
        </div>

        <div class="ink-tray-more-sep" role="separator"></div>

        <div class="ink-tray-more-utils" role="group" data-self-role="cardGroup">
          <button
            type="button"
            role="menuitem"
            class="ink-tray-subrow ink-focus"
            data-menu-label={t('tray.item.reopenLast')}
            data-self-role="interactiveControl"
            onclick={() => {
              resetMoreView();
              runAction('draw.restore', 'draw.restore', 'more');
            }}
          >
            <span class="ink-tray-subrow-ico">
              <Icon name="restore" size={13} strokeWidth={1.55} accent={false} />
            </span>
            <span class="ink-tray-subrow-label">{t('tray.item.reopenLast')}</span>
            {#if comboOf('restore')}
              <Keycap
                combo={comboOf('restore')}
                {platform}
                variant={hotkeysEnabled ? 'ghost' : 'ghost-dim'}
              />
            {/if}
          </button>

          <button
            type="button"
            role="menuitem"
            class="ink-tray-subrow ink-focus"
            data-menu-label={t('tray.item.openFolder')}
            data-self-role="interactiveControl"
            onclick={() => {
              resetMoreView();
              runAction('folder.open', 'folder.open', 'more');
            }}
          >
            <span class="ink-tray-subrow-ico">
              <Icon name="folder" size={13} strokeWidth={1.55} accent={false} />
            </span>
            <span class="ink-tray-subrow-label">{t('tray.item.openFolder')}</span>
          </button>

          {#if platform !== 'macos'}
            <button
              type="button"
              role="menuitem"
              class="ink-tray-subrow ink-focus"
              data-menu-label={t('tray.item.topmost')}
              data-self-role="interactiveControl"
              onclick={() => {
                resetMoreView();
                runAction('pin.toggle', 'pin.toggle', 'more');
              }}
            >
              <span class="ink-tray-subrow-ico">
                <Icon name="window-top" size={13} strokeWidth={1.55} accent={false} />
              </span>
              <span class="ink-tray-subrow-label">{t('tray.item.topmost')}</span>
              {#if comboOf('topmost')}
                <Keycap
                  combo={comboOf('topmost')}
                  {platform}
                  variant={hotkeysEnabled ? 'ghost' : 'ghost-dim'}
                />
              {/if}
            </button>
          {/if}
        </div>
      </div>
    </div>
  {/if}

  {#snippet footer()}
    <div class="ink-tray-footer" data-self-role="rowItem">
      <button
        type="button"
        role="menuitem"
        class="ink-tray-pdf-btn ink-focus"
        disabled={exportingPdf}
        title={t('tray.footer.shortcutPdf')}
        data-menu-label={t('tray.footer.shortcutPdf')}
        data-self-role="interactiveControl"
        onclick={() => void handleExportShortcutPdf()}
      >
        <Icon name="file-text" size={11} strokeWidth={1.55} accent={false} />
        <span>{t('tray.footer.shortcutPdf')}</span>
      </button>

      <div class="ink-tray-footer-right">
        {#if comboOf('pause')}
          <Keycap
            combo={tileCombo('pause', 6)}
            {platform}
            variant={hotkeysEnabled ? 'ghost' : 'ghost-dim'}
          />
        {/if}
        <span
          class="ink-tray-hotkey-label"
          title={comboOf('pause') ? `${t('tray.footer.shortcuts')} (${comboOf('pause')})` : t('tray.footer.shortcuts')}
        >{t('tray.footer.shortcutsShort')}</span>
        <Switch
          checked={hotkeysEnabled}
          label={t('tray.footer.shortcutsToggle')}
          class="ink-tray-switch"
          onCheckedChange={handleHotkeysToggle}
        />
        <button
          type="button"
          role="menuitem"
          class="ink-tray-icon-btn ink-focus"
          aria-label={t('tray.footer.settingsAria')}
          title={settingsCombo ? `${t('tray.footer.settings')} (${settingsCombo})` : t('tray.footer.settingsAria')}
          data-menu-label={t('tray.footer.settings')}
          data-self-role="interactiveControl"
          onclick={() => runAction('settings.open', 'settings')}
        >
          <Icon name="settings" size={13} strokeWidth={1.55} accent={false} />
        </button>
        <button
          type="button"
          role="menuitem"
          class="ink-tray-icon-btn ink-focus"
          aria-label={t('tray.footer.quitAria')}
          title={t('tray.footer.quitAria')}
          data-menu-label={t('tray.footer.quit')}
          data-self-role="interactiveControl"
          onclick={() => runAction('app.quit', 'quit')}
        >
          <Icon name="power" size={13} strokeWidth={1.55} accent={false} />
        </button>
      </div>
    </div>
  {/snippet}
</TrayPopover>

<style>
  .ink-tray-brand {
    flex: 1;
    min-width: 0;
    font-family: var(--ink-tray-font-brand);
    font-size: calc(13.5px + var(--ink-font-bump));
    font-weight: 700;
    line-height: 1.2;
    letter-spacing: -0.015em;
    color: var(--ink-text);
    white-space: nowrap;
  }

  .ink-tray-status {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    font-size: calc(11px + var(--ink-font-bump) * 0.5);
    font-weight: 500;
    line-height: 1.2;
    color: var(--ink-sub);
    white-space: nowrap;
  }

  .ink-tray-status-btn {
    border: 0;
    background: transparent;
    padding: 2px 5px;
    margin: -2px -5px;
    border-radius: var(--ink-tray-r-chip);
    font-family: inherit;
    color: var(--ink-accent-text);
    cursor: pointer;
  }

  .ink-tray-status-btn:hover {
    background: var(--ink-hover);
  }

  .ink-tray-dot {
    width: 6px;
    height: 6px;
    border-radius: 50%;
    flex: none;
  }

  .ink-tray-dot[data-tone='ok'] {
    background: var(--ink-ok);
  }

  .ink-tray-dot[data-tone='attn'] {
    background: var(--ink-attn);
  }

  .ink-tray-dot[data-tone='danger'] {
    background: var(--ink-danger);
    animation: ink-pulse-rec 1.6s ease-in-out infinite;
  }

  .ink-tray-dot[data-tone='off'] {
    background: transparent;
    box-shadow: inset 0 0 0 1.5px var(--ink-sub);
  }

  .ink-tray-main {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  /* 1. 상단 16:10 듀얼 히어로 */
  .ink-tray-heroes {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 5px;
  }

  .ink-tray-hero {
    display: flex;
    flex-direction: column;
    justify-content: space-between;
    min-height: 56px;
    padding: 8px 9px;
    box-sizing: border-box;
    border-radius: var(--ink-tray-r-major);
    font-family: inherit;
    text-align: left;
    cursor: pointer;
    transition:
      background-color 110ms var(--ink-ease),
      border-color 110ms var(--ink-ease),
      transform 90ms ease-out;
  }

  .ink-tray-hero[data-hero='primary'] {
    border: 0;
    background: var(--ink-tray-hero-primary-bg);
    color: var(--ink-tray-hero-primary-fg);
    box-shadow: var(--ink-tray-hero-primary-shadow);
  }

  .ink-tray-hero[data-hero='primary']:hover {
    background: var(--ink-tray-hero-primary-hover);
  }

  .ink-tray-hero[data-hero='secondary'] {
    border: 1px solid var(--ink-tray-tile-border);
    background: var(--ink-tray-hero-secondary-bg);
    color: var(--ink-tray-hero-secondary-fg);
    box-shadow: var(--ink-tray-tile-shadow);
  }

  .ink-tray-hero[data-hero='secondary']:hover {
    background: var(--ink-tray-hero-secondary-hover);
    border-color: var(--ink-tray-tile-border-hover);
  }

  .ink-tray-hero:active {
    transform: scale(0.982);
  }

  .ink-tray-hero-top {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 4px;
    width: 100%;
  }

  .ink-tray-hero-ico {
    display: inline-flex;
    align-items: center;
    flex: none;
  }

  .ink-tray-hero-ico.is-draw {
    color: var(--ink-tray-draw-accent);
  }

  .ink-tray-hero-label {
    font-family: var(--ink-tray-font-hero);
    font-size: calc(12.5px + var(--ink-font-bump));
    font-weight: 600;
    line-height: 1.25;
    letter-spacing: -0.012em;
    white-space: nowrap;
  }

  /* 2. 4열 마이크로 세라믹 타일 */
  .ink-tray-grid4 {
    display: grid;
    grid-template-columns: repeat(4, minmax(0, 1fr));
    gap: 5px;
  }

  .ink-tray-tile4 {
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 2.5px;
    min-height: 54px;
    padding: 6px 3px 5px;
    box-sizing: border-box;
    border: 1px solid var(--ink-tray-tile-border);
    border-radius: var(--ink-tray-r-tile);
    background: var(--ink-tray-tile-bg);
    color: var(--ink-text);
    box-shadow: var(--ink-tray-tile-shadow);
    font-family: inherit;
    cursor: pointer;
    transition:
      background-color 110ms var(--ink-ease),
      border-color 110ms var(--ink-ease),
      transform 90ms ease-out;
  }

  .ink-tray-tile4:hover {
    background: var(--ink-tray-tile-hover);
    border-color: var(--ink-tray-tile-border-hover);
  }

  .ink-tray-tile4:active {
    background: var(--ink-tray-tile-press);
    transform: scale(0.982);
  }

  .ink-tray-tile4-ico {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    color: var(--ink-text);
  }

  .ink-tray-tile4-label {
    font-size: calc(11.5px + var(--ink-font-bump));
    font-weight: 600;
    line-height: 1.2;
    letter-spacing: -0.01em;
    white-space: nowrap;
  }

  .ink-tray-tile4-key {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    line-height: 1;
  }

  .ink-tray-tile4-key :global(.ink-kbd[data-variant^='ghost']) {
    font-size: calc(9.5px + var(--ink-font-bump) * 0.5);
  }

  /* 3. 클립보드 보관함 웜 인셋 바 */
  .ink-tray-vault-wrap {
    display: flex;
  }

  .ink-tray-vault {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 6px;
    width: 100%;
    height: 38px;
    padding: 0 8px;
    box-sizing: border-box;
    border: 1px solid var(--ink-tray-vault-border);
    border-radius: var(--ink-tray-r-major);
    background: var(--ink-tray-vault-bg);
    box-shadow: var(--ink-tray-vault-shadow);
    color: var(--ink-text);
    font-family: inherit;
    cursor: pointer;
    transition:
      background-color 110ms var(--ink-ease),
      border-color 110ms var(--ink-ease),
      transform 90ms ease-out;
  }

  .ink-tray-vault:hover {
    background: var(--ink-tray-vault-hover);
    border-color: var(--ink-tray-tile-border-hover);
  }

  .ink-tray-vault:active {
    transform: scale(0.988);
  }

  .ink-tray-vault-left {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    min-width: 0;
  }

  .ink-tray-vault-ico {
    display: inline-flex;
    color: var(--ink-text-2);
    flex: none;
  }

  .ink-tray-vault-label {
    font-size: calc(12px + var(--ink-font-bump));
    font-weight: 600;
    line-height: 1.2;
    letter-spacing: -0.008em;
    white-space: nowrap;
  }

  .ink-tray-vault-right {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    flex: none;
  }

  .ink-vault-chip {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 18px;
    height: 18px;
    border-radius: var(--ink-tray-r-thumb);
    border: 1px solid var(--ink-tray-vault-chip-border);
    background: var(--ink-tray-vault-chip-bg);
    color: var(--ink-sub);
    overflow: hidden;
    flex: none;
  }

  .ink-vault-chip.is-img img {
    display: block;
    width: 100%;
    height: 100%;
    object-fit: cover;
  }

  .ink-vault-swatch {
    width: 8px;
    height: 8px;
    border-radius: 50%;
  }

  .ink-vault-swatch.is-amber {
    background: var(--ink-tray-draw-accent);
  }

  .ink-tray-chevron {
    display: inline-flex;
    color: var(--ink-muted);
    transform: rotate(180deg);
    flex: none;
  }

  /* 4. 하단 3열 정밀 유틸리티 레일 */
  .ink-tray-rail3 {
    display: grid;
    /* 세 칸을 글자 폭에 맞추고 남는 폭을 고르게 나눈다. 고정 비율(1.3 : 1.12 : 0.68)은 언어·글꼴마다
       모자란 칸이 달라 Windows 한국어에서 「더 보기」 왼쪽이 테두리에 잘렸다(2.1.9 실기).
       폭이 모자라면 칸이 늘어나지 않고 줄어들어(최소 0) 팝오버 밖으로 넘치지 않는다. */
    grid-template-columns: repeat(3, minmax(0, auto));
    gap: 4px;
  }

  .ink-tray-rail-btn {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: 3px;
    height: 34px;
    padding: 0 5px;
    box-sizing: border-box;
    border: 1px solid var(--ink-tray-tile-border);
    border-radius: var(--ink-tray-r-tile);
    background: var(--ink-tray-tile-bg);
    box-shadow: var(--ink-tray-tile-shadow);
    color: var(--ink-text);
    font-family: inherit;
    font-size: calc(11.5px + var(--ink-font-bump));
    font-weight: 600;
    line-height: 1.2;
    cursor: pointer;
    transition:
      background-color 110ms var(--ink-ease),
      border-color 110ms var(--ink-ease),
      transform 90ms ease-out;
  }

  .ink-tray-rail-btn.is-more {
    gap: 2px;
    color: var(--ink-sub);
    font-weight: 500;
  }

  .ink-tray-rail-btn:hover {
    background: var(--ink-tray-tile-hover);
    border-color: var(--ink-tray-tile-border-hover);
    color: var(--ink-text);
  }

  .ink-tray-rail-btn:active {
    background: var(--ink-tray-tile-press);
    transform: scale(0.982);
  }

  .ink-tray-rail-btn[data-recording='true'] {
    background: var(--ink-tray-rec-bg);
    border-color: var(--ink-tray-rec-border);
    color: var(--ink-tray-rec-fg);
  }

  .ink-tray-rail-ico {
    display: inline-flex;
    color: var(--ink-text-2);
    flex: none;
  }

  .ink-tray-rail-btn[data-recording='true'] .ink-tray-rail-ico {
    color: var(--ink-tray-rec-fg);
  }

  .ink-tray-rail-label {
    white-space: nowrap;
  }

  .ink-tray-rail-btn :global(.ink-kbd[data-variant^='ghost']) {
    font-size: calc(9.5px + var(--ink-font-bump) * 0.5);
  }

  /* 5. 조건부 상태 띠 */
  .ink-tray-cond-row {
    display: flex;
    align-items: center;
    gap: 4px;
    height: 28px;
    padding: 0 4px 0 6px;
    border: 1px solid var(--ink-tray-tile-border);
    border-radius: var(--ink-tray-r-chip);
    background: var(--ink-tray-tile-bg);
  }

  .ink-tray-cond-row[data-hidden='true'] .ink-tray-cond-text {
    color: var(--ink-sub);
  }

  .ink-tray-cond-main {
    flex: 1;
    min-width: 0;
    display: inline-flex;
    align-items: center;
    gap: 5px;
    height: 100%;
    border: 0;
    background: transparent;
    color: var(--ink-text);
    font-family: inherit;
    font-size: calc(11.5px + var(--ink-font-bump));
    font-weight: 500;
    text-align: left;
    cursor: pointer;
    padding: 0;
  }

  .ink-tray-cond-text {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .ink-pin-count {
    font-size: 10px;
    color: var(--ink-accent-text);
    background: var(--ink-accent-soft);
    padding: 0 5px;
    height: 16px;
    border-radius: 999px;
    display: inline-flex;
    align-items: center;
    flex: none;
  }

  .ink-tray-cond-chip {
    border: 0;
    height: 20px;
    padding: 0 7px;
    border-radius: var(--ink-tray-r-chip);
    background: var(--ink-tray-pdf-bg);
    color: var(--ink-text-2);
    font-family: inherit;
    font-size: calc(10.5px + var(--ink-font-bump) * 0.5);
    font-weight: 500;
    white-space: nowrap;
    cursor: pointer;
    flex: none;
  }

  .ink-tray-cond-chip:hover {
    background: var(--ink-tray-pdf-hover);
    color: var(--ink-text);
  }

  .ink-tray-cond-chip[data-tone='accent'] {
    background: var(--ink-accent-soft);
    color: var(--ink-accent-text);
    font-weight: 600;
  }

  .ink-tray-cond-chip[data-tone='accent']:hover {
    background: var(--ink-accent-soft);
    color: var(--ink-accent-text);
    filter: brightness(0.96);
  }

  /* 6. 고정 높이 내부 하위 뷰 (더 보기) */
  .ink-tray-more {
    display: flex;
    flex-direction: column;
    height: 200px;
    min-height: 0;
  }

  .ink-tray-more-head {
    display: flex;
    align-items: center;
    flex: none;
    margin-bottom: 4px;
  }

  .ink-tray-back {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    width: 100%;
    height: 26px;
    padding: 0 6px;
    border: 0;
    border-radius: var(--ink-tray-r-chip);
    background: var(--ink-tray-vault-bg);
    color: var(--ink-text);
    font-family: inherit;
    font-size: calc(12px + var(--ink-font-bump));
    font-weight: 600;
    cursor: pointer;
  }

  .ink-tray-back:hover {
    background: var(--ink-tray-vault-hover);
  }

  .ink-tray-more-scroll {
    flex: 1 1 auto;
    min-height: 0;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    gap: 1px;
    padding-right: 1px;
  }

  .ink-extra-capture,
  .ink-tray-more-utils {
    display: flex;
    flex-direction: column;
    gap: 1px;
  }

  .ink-tray-more-sep {
    height: 1px;
    background: var(--ink-tray-sep);
    margin: 4px 4px;
    flex: none;
  }

  .ink-tray-subrow {
    display: flex;
    align-items: center;
    gap: 6px;
    width: 100%;
    height: 24px;
    padding: 0 6px;
    box-sizing: border-box;
    border: 0;
    border-radius: var(--ink-tray-r-chip);
    background: transparent;
    color: var(--ink-text);
    font-family: inherit;
    font-size: calc(11.5px + var(--ink-font-bump));
    font-weight: 500;
    text-align: left;
    cursor: pointer;
  }

  .ink-tray-subrow:hover {
    background: var(--ink-tray-tile-hover);
  }

  .ink-tray-subrow-ico {
    display: inline-flex;
    color: var(--ink-sub);
    flex: none;
  }

  .ink-tray-subrow-label {
    flex: 1;
    min-width: 0;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  /* 7. 초슬림 푸터 */
  .ink-tray-footer {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 4px;
    min-height: 26px;
  }

  .ink-tray-pdf-btn {
    display: inline-flex;
    align-items: center;
    gap: 3px;
    height: 24px;
    padding: 0 6px;
    box-sizing: border-box;
    border: 1px solid var(--ink-tray-pdf-border);
    border-radius: var(--ink-tray-r-chip);
    background: var(--ink-tray-pdf-bg);
    color: var(--ink-text-2);
    font-family: inherit;
    font-size: calc(10.5px + var(--ink-font-bump) * 0.5);
    font-weight: 600;
    white-space: nowrap;
    cursor: pointer;
    flex: none;
    transition: background-color 110ms var(--ink-ease);
  }

  .ink-tray-pdf-btn:hover:not(:disabled) {
    background: var(--ink-tray-pdf-hover);
    color: var(--ink-text);
  }

  .ink-tray-pdf-btn:disabled {
    opacity: 0.55;
    cursor: default;
  }

  .ink-tray-footer-right {
    display: inline-flex;
    align-items: center;
    gap: 3px;
    flex: none;
  }

  .ink-tray-footer-right :global(.ink-kbd[data-variant^='ghost']) {
    font-size: calc(9.5px + var(--ink-font-bump) * 0.5);
  }

  .ink-tray-hotkey-label {
    font-size: calc(10.5px + var(--ink-font-bump) * 0.5);
    font-weight: 600;
    color: var(--ink-text);
    white-space: nowrap;
  }

  :global(.ink-switch.ink-tray-switch) {
    width: 26px;
    height: 15px;
    padding: 2px;
  }

  :global(.ink-switch.ink-tray-switch[data-state='checked']) {
    background: var(--ink-tray-switch-on);
  }

  :global(.ink-switch.ink-tray-switch .ink-switch-thumb) {
    width: 11px;
    height: 11px;
  }

  :global(.ink-switch.ink-tray-switch[data-state='checked'] .ink-switch-thumb) {
    transform: translateX(11px);
    background: var(--ink-tray-switch-thumb);
  }

  .ink-tray-icon-btn {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 20px;
    height: 20px;
    padding: 0;
    border: 0;
    border-radius: var(--ink-tray-r-chip);
    background: transparent;
    color: var(--ink-sub);
    cursor: pointer;
    flex: none;
  }

  .ink-tray-icon-btn:hover {
    background: var(--ink-tray-pdf-hover);
    color: var(--ink-text);
  }

  @media (prefers-reduced-motion: reduce) {
    .ink-tray-hero:active,
    .ink-tray-tile4:active,
    .ink-tray-vault:active,
    .ink-tray-rail-btn:active {
      transform: none;
    }
  }
</style>
