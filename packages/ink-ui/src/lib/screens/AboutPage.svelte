<script>
  import Group from '../components/Group.svelte';
  import Row from '../components/Row.svelte';
  import SectionLabel from '../components/SectionLabel.svelte';
  import MakerCredit from '../components/MakerCredit.svelte';
  import AppIcon from '../icons/AppIcon.svelte';
  import { t } from '../i18n/index.svelte.js';

  /**
   * 앱 정보 페이지 (v5 전용 화면 — 버전·업데이트·로컬 우선 개인정보·오픈소스 고지).
   * @type {{ client: any }}
   */
  let { client } = $props();

  let version = $state('1.1.0');
  let updateState = $state(/** @type {Record<string, any> | null} */ (null));

  $effect(() => {
    const c = client;
    let alive = true;
    c.getState().then((s) => {
      if (!alive) return;
      version = s.version ?? '1.1.0';
      updateState = s.update ?? null;
    });
    const unsub = c.subscribe((e) => {
      if (!alive) return;
      if (e.type === 'state' && e.state) {
        version = e.state.version ?? version;
        updateState = e.state.update ?? updateState;
      } else if (e.type === 'update' && e.update) {
        updateState = e.update;
      }
    });
    return () => {
      alive = false;
      unsub?.();
    };
  });

  let updateStatus = $derived(updateState?.status ?? 'idle');
  let updateAvailableVersion = $derived(updateState?.availableVersion ?? '');
  let updateSub = $derived.by(() => {
    if (updateStatus === 'checking') return t('updateUi.checkingBtn');
    if (updateStatus === 'available' || updateStatus === 'ready') {
      return t('update.available', { v: updateAvailableVersion || version });
    }
    if (updateStatus === 'upToDate') return t('update.latest');
    return t('about.headerSub');
  });
</script>

<div class="ink-page">
  <header class="ink-page-head" data-tauri-drag-region>
    <h1 class="ink-page-title" data-tauri-drag-region>{t('settings.info.title')}</h1>
  </header>

  <div class="ink-page-body ink-scroll">
    <div class="ink-page-inner" data-setting-id="info.about">
      <div class="ink-about-hero">
        <span class="ink-about-icon">
          <AppIcon size={48} />
        </span>
        <div class="ink-about-meta">
      <div class="ink-about-name-row">
        <span class="ink-about-name">{t('settings.brand')}</span>
        <span class="ink-about-ver-pill ink-mono">v{version}</span>
      </div>
      <p class="ink-about-sub">{t('about.headerSub')}</p>
    </div>
  </div>

  <SectionLabel title={t('settings.info.appSection')} />
  <Group>
    <Row label={t('settings.info.version')}>
      <span class="ink-info-val ink-mono">{version}</span>
    </Row>
    <Row label={t('settings.info.maker')}>
      <MakerCredit variant="maker" />
    </Row>
    <Row label={t('updateUi.checkBtn')} sub={updateSub} stackOnNarrow={true}>
      <button
        type="button"
        class="ink-btn ink-focus"
        disabled={updateStatus === 'checking'}
        onclick={() => client.run('update.check')}
      >
        {updateStatus === 'checking' ? t('updateUi.checkingBtn') : t('updateUi.checkBtn')}
      </button>
    </Row>
  </Group>

  <SectionLabel title={t('about.privacy.section')} />
  <Group>
    <Row label={t('about.privacy.label')} sub={t('about.privacy.sub')}>
      <span class="ink-privacy-badge">{t('settings.info.connectTag')}</span>
    </Row>
  </Group>

  <SectionLabel title={t('about.ossHeading')} />
  <Group>
    <Row label={t('settings.info.opensource')} sub={t('about.ossSub')} stackOnNarrow={true}>
      <div class="ink-oss-list">
        <span class="ink-oss-line ink-mono">{t('about.ossFonts')}</span>
        <span class="ink-oss-line ink-mono">{t('about.ossLibs')}</span>
      </div>
    </Row>
  </Group>
    </div>
  </div>
</div>

<style>
  .ink-about-hero {
    display: flex;
    align-items: center;
    gap: 14px;
    padding: 16px 18px;
    border-radius: var(--ink-r-card);
    border: 1px solid var(--ink-card-border);
    background: var(--ink-surface);
    box-shadow: var(--ink-card-shadow);
    margin-bottom: 10px;
  }

  .ink-about-icon {
    flex: none;
    display: inline-flex;
    border-radius: 12px;
  }

  .ink-about-meta {
    flex: 1 1 auto;
    min-width: 0;
  }

  .ink-about-name-row {
    display: flex;
    align-items: center;
    gap: 8px;
  }

  .ink-about-name {
    font-family: var(--ink-font-heading, inherit);
    font-size: var(--ink-fs-md);
    font-weight: 600;
    color: var(--ink-text);
  }

  .ink-about-ver-pill {
    padding: 2px 7px;
    border-radius: 999px;
    background: var(--ink-chip-bg);
    border: 1px solid var(--ink-line);
    font-size: 11px;
    color: var(--ink-text-2);
  }

  .ink-about-sub {
    margin: 4px 0 0;
    font-size: var(--ink-fs-xs);
    color: var(--ink-sub);
  }

  .ink-info-val {
    font-size: var(--ink-fs-sm);
    color: var(--ink-text-2);
  }

  .ink-privacy-badge {
    padding: 2px 8px;
    border-radius: 999px;
    background: var(--ink-ok-soft);
    color: var(--ink-ok);
    font-size: 11px;
    font-weight: 600;
  }

  .ink-oss-list {
    display: flex;
    flex-direction: column;
    align-items: flex-end;
    gap: 3px;
    text-align: right;
  }

  .ink-oss-line {
    font-size: 11px;
    color: var(--ink-muted);
  }
</style>
