<script>
  import { onDestroy, tick } from 'svelte';
  import Banner from '../components/Banner.svelte';
  import Group from '../components/Group.svelte';
  import PageHeader from '../components/PageHeader.svelte';
  import Row from '../components/Row.svelte';
  import SectionLabel from '../components/SectionLabel.svelte';
  import Segmented from '../components/Segmented.svelte';
  import Switch from '../components/Switch.svelte';
  import PinStyleSection from '../components/PinStyleSection.svelte';
  import { t } from '../i18n/index.svelte.js';
  import { formatComboReadable } from '../models/shortcutDisplay.js';
  import { createOptimisticSettingUpdater, fireAndLog, logUiError } from '../models/safeCall.js';

  /**
   * 클립보드 붙이기 설정 페이지 (v6 — Studio Craft 헤더·중복 콜아웃 제거·Windows 창 항상 위 통합).
   * @type {{ client: any }}
   */
  let { client } = $props();

  let settings = $state(/** @type {Record<string, any>} */ ({}));
  let shortcuts = $state(/** @type {Array<{ id: string, combo?: string }>} */ ([]));
  let platform = $state('windows');
  let pinnedCount = $state(0);
  let readonly = $state(false);
  let scrolled = $state(false);
  let actionError = $state('');

  const settingUpdater = createOptimisticSettingUpdater({
    getClient: () => client,
    labelPrefix: 'pin',
    getSettings: () => settings,
    setSettings: (next) => {
      settings = next;
    },
    isReadonly: () => readonly,
    getFallbackMessage: () => t('error.store.saveFailed'),
    onError: (msg) => {
      actionError = msg;
    },
    onClearError: () => {
      actionError = '';
    },
    beforeRollback: () => tick(),
  });

  onDestroy(() => settingUpdater.dispose());

  $effect(() => {
    const c = client;
    let alive = true;
    c.getState()
      .then((s) => {
        if (!alive) return;
        settingUpdater.markSynced();
        settings = s.settings ?? {};
        shortcuts = s.shortcuts ?? [];
        platform = s.platform ?? 'windows';
        pinnedCount = Number(s.pinnedCount ?? 0);
        readonly = Boolean(s.readonly);
      })
      .catch((err) => logUiError(c, 'pin.getState', err));
    const unsub = c.subscribe((e) => {
      if (!alive) return;
      if (e.type === 'state' && e.state) {
        settingUpdater.markSynced();
        settings = e.state.settings ?? settings;
        shortcuts = e.state.shortcuts ?? shortcuts;
        platform = e.state.platform ?? platform;
        pinnedCount = Number(e.state.pinnedCount ?? pinnedCount);
        readonly = Boolean(e.state.readonly);
      }
    });
    return () => {
      alive = false;
      unsub?.();
    };
  });

  function setSetting(path, value) {
    void settingUpdater.set(path, value);
  }

  let pinKey = $derived(formatComboReadable(shortcuts.find((s) => s.id === 'pin')?.combo || '', platform));
  let pinToggleKey = $derived(formatComboReadable(shortcuts.find((s) => s.id === 'pinToggle')?.combo || '', platform));
  let topmostBorder = $derived(Number(settings['topmost.border'] ?? 4));
  let topmostSound = $derived(Boolean(settings['topmost.sound'] ?? true));
</script>

<div class="ink-page">
  <PageHeader
    icon="pin"
    title={t('page.pin.title')}
    subtitle={t('page.pin.subtitle')}
    keys={[pinKey, pinToggleKey].filter(Boolean)}
    {scrolled}
  />

  <div class="ink-page-body ink-scroll" onscroll={(e) => { scrolled = e.currentTarget.scrollTop > 4; }}>
    <div class="ink-page-inner">
  {#if actionError}
    <Banner
      kind="problem"
      message={actionError}
      secondaryLabel={t('settings.close')}
      onSecondary={() => (actionError = '')}
    />
  {/if}
  <div data-setting-id="general.pin">
    <PinStyleSection {settings} {setSetting} {platform} {readonly} />
  </div>

  {#if platform === 'windows'}
    <SectionLabel icon="sliders-horizontal" title={t('general.topmost.title')} tag={t('general.topmost.tag')} />
    <Group>
      <Row
        settingId="general.topmost"
        label={t('general.topmost.border')}
        stackOnNarrow={true}
      >
        <Segmented
          label={t('general.topmost.borderAria')}
          value={topmostBorder}
          disabled={readonly}
          options={[
            { value: 0, label: t('general.topmost.borderOff') },
            { value: 2, label: '2px' },
            { value: 4, label: '4px' },
            { value: 6, label: '6px' },
          ]}
          onChange={(v) => setSetting('topmost.border', Number(v))}
        />
      </Row>

      <Row settingId="topmost.sound" label={t('general.topmost.sound')}>
        <Switch
          checked={topmostSound}
          label={t('general.topmost.sound')}
          disabled={readonly}
          onCheckedChange={(v) => setSetting('topmost.sound', v)}
        />
      </Row>

      <Row
        settingId="topmost.releaseAll"
        label={t('general.topmost.pinned')}
        sub={t('general.topmost.pinnedCount', { n: pinnedCount })}
      >
        <button
          type="button"
          class="ink-btn ink-focus"
          disabled={pinnedCount === 0}
          onclick={() => fireAndLog(client, 'pin.releaseAll', () => client.run('pin.releaseAll'))}
        >
          {t('general.topmost.releaseAll')}
        </button>
      </Row>
    </Group>
  {/if}
    </div>
  </div>
</div>
