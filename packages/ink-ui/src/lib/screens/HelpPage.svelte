<script>
  import Group from '../components/Group.svelte';
  import PageHeader from '../components/PageHeader.svelte';
  import Row from '../components/Row.svelte';
  import SectionLabel from '../components/SectionLabel.svelte';
  import Keycap from '../components/Keycap.svelte';
  import Icon from '../icons/Icon.svelte';
  import { HELP_GUIDES, TROUBLESHOOT_ITEMS, resolveGuideId } from '../components/help/guides.js';
  import { runAction } from '../models/command.js';
  import { createKeyThrottle, trackUi } from '../models/telemetryUi.js';
  import { t } from '../i18n/index.svelte.js';

  const helpSurfaceThrottle = createKeyThrottle(60_000);

  /**
   * 사용 설명서 페이지 (v5 — 실사진 9종 3×3 그리드 + 인페이지 마스터-상세 전환, HelpGuideModal 대체).
   * @type {{
   *   client: any,
   *   initialGuideId?: string | null,
   *   onNavigateTab?: (tabId: string) => void,
   *   onOpenCheckup?: (target?: 'checkup' | 'reset') => void,
   *   onOpenFirstRun?: () => void,
   *   onDetailChange?: (inDetail: boolean) => void,
   * }}
   */
  let {
    client,
    initialGuideId = null,
    onNavigateTab = () => {},
    onOpenCheckup = () => {},
    onOpenFirstRun = undefined,
    onDetailChange = undefined,
  } = $props();

  let state = $state(/** @type {any} */ (null));
  let activeGuideId = $state(/** @type {string | null} */ (null));
  let scrolled = $state(false);

  $effect(() => {
    void activeGuideId;
    scrolled = false;
  });

  $effect(() => {
    const resolved = resolveGuideId(initialGuideId);
    if (resolved) {
      activeGuideId = resolved;
    }
  });

  $effect(() => {
    const c = client;
    let alive = true;
    c.getState().then((s) => {
      if (alive) state = s;
    });
    const unsub = c.subscribe((e) => {
      if (alive && e.type === 'state' && e.state) {
        state = e.state;
      }
    });
    return () => {
      alive = false;
      unsub?.();
    };
  });

  let platform = $derived(state?.platform ?? 'windows');
  let shortcuts = $derived(state?.shortcuts ?? []);

  let activeGuide = $derived(HELP_GUIDES.find((g) => g.id === activeGuideId) ?? null);
  let activeIndex = $derived(activeGuide ? HELP_GUIDES.findIndex((g) => g.id === activeGuide.id) : -1);
  let prevGuide = $derived(activeIndex > 0 ? HELP_GUIDES[activeIndex - 1] : null);
  let nextGuide = $derived(activeIndex >= 0 && activeIndex < HELP_GUIDES.length - 1 ? HELP_GUIDES[activeIndex + 1] : null);

  $effect(() => {
    onDetailChange?.(Boolean(activeGuide));
  });

  function guideCombo(guide) {
    if (guide.shortcutId) {
      return shortcuts.find((s) => s.id === guide.shortcutId)?.combo || '';
    }
    return guide.staticKey || '';
  }

  function openGuide(id) {
    const resolved = resolveGuideId(id);
    activeGuideId = resolved;
    if (resolved && helpSurfaceThrottle.shouldTrack(`help_guide:${resolved}`)) {
      trackUi(client, 'ui_surface_opened', { surface: 'help_guide', key: resolved });
    }
  }

  function handleWindowKeydown(e) {
    if (e.key === 'Escape' && activeGuide) {
      e.preventDefault();
      e.stopPropagation();
      activeGuideId = null;
    }
  }

  function handleTry(guide) {
    if (guide?.tryAction) {
      void runAction(
        client,
        `help.try:${guide.tryAction}`,
        () => {
          return client.run(guide.tryAction);
        },
        {
          onResync: (s) => {
            state = s;
          },
        },
      );
    }
  }

  function handleTroubleshootJump(item) {
    if (item.id === 'perm' || item.id === 'reset') {
      onOpenCheckup(item.id === 'reset' ? 'reset' : 'checkup');
      return;
    }
    onNavigateTab(item.targetTab);
  }
</script>

<svelte:window onkeydown={handleWindowKeydown} />

<div class="ink-page">
  {#if activeGuide}
    <header
      class="ink-page-head ink-page-head-row ink-help-detail-head"
      class:is-scrolled={scrolled}
      data-tauri-drag-region
    >
      <div class="ink-help-detail-nav">
        <button
          type="button"
          class="ink-btn ink-help-back ink-focus"
          onclick={() => (activeGuideId = null)}
        >
          <Icon name="chevron-left" size={14} />
          <span>{t('help.backToList')}</span>
        </button>
        <h1 class="ink-page-title" data-tauri-drag-region>{t(`${activeGuide.i18nPrefix}.title`)}</h1>
      </div>
      {#if guideCombo(activeGuide)}
        <Keycap combo={guideCombo(activeGuide)} {platform} />
      {/if}
    </header>

    <div class="ink-page-body ink-scroll" onscroll={(e) => { scrolled = e.currentTarget.scrollTop > 4; }}>
      <div class="ink-page-inner">
        <div class="ink-guide-hero">
          <img
            class="ink-guide-hero-img"
            src={activeGuide.photo}
            alt={t(`${activeGuide.i18nPrefix}.title`)}
          />
        </div>

        <p class="ink-guide-summary">{t(`${activeGuide.i18nPrefix}.summary`)}</p>

        <div class="ink-guide-flow" aria-label={t('help.modal.diagramAria')}>
          {#each activeGuide.diagram as node, idx (node.labelKey)}
            <div class="ink-flow-step">
              <div class="ink-flow-icon">
                <Icon name={node.icon} size={15} />
              </div>
              <span class="ink-flow-label">{t(node.labelKey)}</span>
            </div>
            {#if idx < activeGuide.diagram.length - 1}
              <span class="ink-flow-arrow" aria-hidden="true">›</span>
            {/if}
          {/each}
        </div>

        <SectionLabel icon="book-open" title={t('help.stepsTitle')} />
        <Group>
          <ol class="ink-guide-steps">
            {#each activeGuide.stepKeys as sKey, idx (sKey)}
              <li class="ink-guide-step-row">
                <span class="ink-step-num ink-mono">{idx + 1}</span>
                <span class="ink-step-text">{t(`${activeGuide.i18nPrefix}.${sKey}`)}</span>
              </li>
            {/each}
          </ol>
        </Group>

        <SectionLabel icon="zap" title={t('help.tipsTitle')} />
        <Group>
          <ul class="ink-guide-tips">
            {#each activeGuide.tipKeys as tKey (tKey)}
              <li class="ink-guide-tip-row">
                <span class="ink-tip-dot" aria-hidden="true"></span>
                <span>{t(`${activeGuide.i18nPrefix}.${tKey}`)}</span>
              </li>
            {/each}
          </ul>
        </Group>

        <div class="ink-guide-actions">
          {#if activeGuide.tryAction}
            <button
              type="button"
              class="ink-btn is-primary ink-focus"
              onclick={() => handleTry(activeGuide)}
            >
              <Icon name="play" size={13} />
              <span>{t('help.tryNow')}</span>
            </button>
          {/if}
          {#if activeGuide.settingsTab}
            <button
              type="button"
              class="ink-btn ink-focus"
              onclick={() => onNavigateTab(activeGuide.settingsTab)}
            >
              <Icon name="settings" size={13} />
              <span>{t('help.openSettings')}</span>
            </button>
          {/if}
        </div>

        {#if activeGuide.id === 'shortcuts'}
          <SectionLabel icon="shield-check" title={t('help.troubleshoot.title')} />
          <Group>
            {#each TROUBLESHOOT_ITEMS as item (item.id)}
              <Row
                label={t(item.titleKey)}
                sub={t(item.descKey)}
                clickable={true}
                onclick={() => handleTroubleshootJump(item)}
              >
                <Icon name="arrow-right" size={14} />
              </Row>
            {/each}
          </Group>
        {/if}

        <div class="ink-guide-pager">
          {#if prevGuide}
            <button
              type="button"
              class="ink-btn ink-focus"
              onclick={() => openGuide(prevGuide.id)}
            >
              <Icon name="chevron-left" size={13} />
              <span>{t('help.prevGuide')}: {t(`${prevGuide.i18nPrefix}.title`)}</span>
            </button>
          {:else}
            <span></span>
          {/if}
          {#if nextGuide}
            <button
              type="button"
              class="ink-btn ink-focus"
              onclick={() => openGuide(nextGuide.id)}
            >
              <span>{t('help.nextGuide')}: {t(`${nextGuide.i18nPrefix}.title`)}</span>
              <Icon name="arrow-right" size={13} />
            </button>
          {/if}
        </div>
      </div>
    </div>
  {:else}
    <PageHeader
      icon="help-circle"
      title={t('help.title')}
      subtitle={t('help.subtitle')}
      {scrolled}
    >
      {#snippet actions()}
        <button
          type="button"
          class="ink-btn ink-focus"
          data-setting-id="general.firstRun"
          onclick={() => (onOpenFirstRun ? onOpenFirstRun() : client.run('wizard.open'))}
        >
          <span>{t('help.wizardBtn')}</span>
        </button>
      {/snippet}
    </PageHeader>

    <div class="ink-page-body ink-scroll" onscroll={(e) => { scrolled = e.currentTarget.scrollTop > 4; }}>
      <div class="ink-page-inner">
        <div class="ink-guide-grid">
          {#each HELP_GUIDES as guide (guide.id)}
            {@const combo = guideCombo(guide)}
            <button
              type="button"
              class="ink-guide-card ink-focus"
              data-guide-id={guide.id}
              onclick={() => openGuide(guide.id)}
            >
              <div class="ink-guide-card-thumb">
                <img
                  class="ink-guide-card-img"
                  src={guide.photo}
                  alt={t(`${guide.i18nPrefix}.title`)}
                />
                {#if combo}
                  <span class="ink-guide-card-kbd">
                    <Keycap {combo} {platform} size="sm" />
                  </span>
                {/if}
              </div>
              <div class="ink-guide-card-body">
                <div class="ink-guide-card-top">
                  <span class="ink-guide-card-cat">{t(`help.category.${guide.category}`)}</span>
                </div>
                <div class="ink-guide-card-title">{t(`${guide.i18nPrefix}.title`)}</div>
                <p class="ink-guide-card-summary">{t(`${guide.i18nPrefix}.summary`)}</p>
              </div>
            </button>
          {/each}
        </div>

        <SectionLabel icon="shield-check" title={t('help.troubleshoot.title')} />
        <Group>
          {#each TROUBLESHOOT_ITEMS as item (item.id)}
            <Row
              label={t(item.titleKey)}
              sub={t(item.descKey)}
              clickable={true}
              onclick={() => handleTroubleshootJump(item)}
            >
              <Icon name="arrow-right" size={14} />
            </Row>
          {/each}
        </Group>
      </div>
    </div>
  {/if}
</div>

<style>
  .ink-help-detail-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    flex-wrap: wrap;
    gap: 10px 12px;
    border-bottom: 1px solid transparent;
    transition:
      border-color var(--ink-t-fast) var(--ink-ease),
      box-shadow var(--ink-t-fast) var(--ink-ease);
  }

  .ink-help-detail-head.is-scrolled {
    border-bottom-color: var(--ink-header-hair);
    box-shadow: var(--ink-header-scroll-shadow);
  }

  .ink-help-detail-nav {
    display: inline-flex;
    align-items: center;
    gap: 10px;
    min-width: 0;
  }

  .ink-help-back {
    gap: 4px;
    padding-left: 8px;
  }

  .ink-guide-grid {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: 12px;
  }

  .ink-guide-card {
    display: flex;
    flex-direction: column;
    padding: 0;
    overflow: hidden;
    border-radius: var(--ink-r-card);
    border: 1px solid var(--ink-card-border);
    background: var(--ink-surface);
    box-shadow: var(--ink-card-shadow);
    color: var(--ink-text);
    text-align: left;
    cursor: pointer;
    transition:
      transform var(--ink-t-fast) var(--ink-ease),
      border-color var(--ink-t-fast) var(--ink-ease),
      background var(--ink-t-fast) var(--ink-ease);
  }

  .ink-guide-card:hover {
    transform: translateY(-2px);
    border-color: var(--ink-card-border-hover);
  }

  .ink-guide-card-thumb {
    position: relative;
    aspect-ratio: 16 / 10;
    width: 100%;
    overflow: hidden;
    background: var(--ink-raised);
    border-bottom: 1px solid var(--ink-line);
  }

  .ink-guide-card-img {
    width: 100%;
    height: 100%;
    object-fit: cover;
    display: block;
  }

  .ink-guide-card-kbd {
    position: absolute;
    right: 7px;
    bottom: 7px;
  }

  .ink-guide-card-body {
    padding: 10px 12px 12px;
    display: flex;
    flex-direction: column;
    gap: 4px;
  }

  .ink-guide-card-cat {
    font-size: 10.5px;
    font-weight: 600;
    color: var(--ink-accent-text);
  }

  .ink-guide-card-title {
    font-size: var(--ink-fs-base);
    font-weight: 600;
    color: var(--ink-text);
    line-height: 1.3;
  }

  .ink-guide-card-summary {
    margin: 0;
    font-size: var(--ink-fs-xs);
    line-height: 1.4;
    color: var(--ink-sub);
    display: -webkit-box;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    -webkit-box-orient: vertical;
    overflow: hidden;
  }

  .ink-guide-hero {
    border-radius: var(--ink-r-card);
    overflow: hidden;
    border: 1px solid var(--ink-card-border);
    background: var(--ink-raised);
    aspect-ratio: 16 / 9;
  }

  .ink-guide-hero-img {
    width: 100%;
    height: 100%;
    object-fit: cover;
    display: block;
  }

  .ink-guide-summary {
    margin: 0;
    font-size: var(--ink-fs-base);
    line-height: 1.5;
    color: var(--ink-text-2);
  }

  .ink-guide-flow {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    padding: 10px 14px;
    border-radius: var(--ink-r-card);
    border: 1px solid var(--ink-card-border);
    background: var(--ink-surface);
  }

  .ink-flow-step {
    flex: 1 1 0;
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 7px;
    min-width: 0;
  }

  .ink-flow-icon {
    flex: none;
    width: 26px;
    height: 26px;
    border-radius: 7px;
    background: var(--ink-accent-soft);
    color: var(--ink-accent-icon);
    display: grid;
    place-items: center;
  }

  .ink-flow-label {
    font-size: var(--ink-fs-xs);
    font-weight: 600;
    color: var(--ink-text);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .ink-flow-arrow {
    color: var(--ink-muted);
    font-size: 16px;
  }

  .ink-guide-steps,
  .ink-guide-tips {
    margin: 0;
    padding: 0;
    list-style: none;
  }

  .ink-guide-step-row,
  .ink-guide-tip-row {
    display: flex;
    align-items: flex-start;
    gap: 10px;
    padding: 11px 16px;
    font-size: var(--ink-fs-sm);
    line-height: 1.5;
    color: var(--ink-text);
  }

  .ink-guide-step-row + .ink-guide-step-row,
  .ink-guide-tip-row + .ink-guide-tip-row {
    border-top: 1px solid var(--ink-line);
  }

  .ink-step-num {
    flex: none;
    width: 20px;
    height: 20px;
    border-radius: 50%;
    background: var(--ink-invert);
    color: var(--ink-on-invert);
    font-size: 11px;
    font-weight: 700;
    display: grid;
    place-items: center;
    margin-top: 1px;
  }

  .ink-tip-dot {
    flex: none;
    width: 6px;
    height: 6px;
    border-radius: 50%;
    background: var(--ink-accent);
    margin-top: 7px;
  }

  .ink-guide-actions {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 8px;
  }

  .ink-guide-pager {
    display: flex;
    align-items: center;
    justify-content: space-between;
    flex-wrap: wrap;
    gap: 8px;
    margin-top: 6px;
    padding-top: 12px;
    border-top: 1px solid var(--ink-line);
  }

  @container settings-win (width < 660px) {
    .ink-guide-grid {
      grid-template-columns: repeat(2, minmax(0, 1fr));
    }
  }

  @container settings-win (width < 460px) {
    .ink-guide-grid {
      grid-template-columns: 1fr;
    }

    .ink-guide-flow {
      flex-direction: column;
      align-items: flex-start;
    }

    .ink-flow-arrow {
      display: none;
    }
  }
</style>
