<script>
  import Group from '../components/Group.svelte';
  import Row from '../components/Row.svelte';
  import SectionLabel from '../components/SectionLabel.svelte';
  import Segmented from '../components/Segmented.svelte';
  import Switch from '../components/Switch.svelte';
  import Keycap from '../components/Keycap.svelte';
  import PinStyleSection from '../components/PinStyleSection.svelte';
  import Icon from '../icons/Icon.svelte';
  import { t } from '../i18n/index.svelte.js';

  /**
   * 클립보드 붙이기 설정 페이지 (v5 — 7종 테마·미리보기 + Windows 전용 창 항상 위 통합).
   * @type {{ client: any }}
   */
  let { client } = $props();

  let settings = $state(/** @type {Record<string, any>} */ ({}));
  let shortcuts = $state(/** @type {Array<{ id: string, combo?: string }>} */ ([]));
  let platform = $state('windows');
  let pinnedCount = $state(0);
  let readonly = $state(false);

  $effect(() => {
    const c = client;
    let alive = true;
    c.getState().then((s) => {
      if (!alive) return;
      settings = s.settings ?? {};
      shortcuts = s.shortcuts ?? [];
      platform = s.platform ?? 'windows';
      pinnedCount = Number(s.pinnedCount ?? 0);
      readonly = Boolean(s.readonly);
    });
    const unsub = c.subscribe((e) => {
      if (!alive) return;
      if (e.type === 'state' && e.state) {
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
    if (readonly) return;
    settings = { ...settings, [path]: value };
    client.updateSetting(path, value);
  }

  let pinKey = $derived(shortcuts.find((s) => s.id === 'pin')?.combo || '');
  let pinToggleKey = $derived(shortcuts.find((s) => s.id === 'pinToggle')?.combo || '');
  let topmostBorder = $derived(Number(settings['topmost.border'] ?? 4));
  let topmostSound = $derived(Boolean(settings['topmost.sound'] ?? true));
</script>

<div class="ink-page">
  <header class="ink-page-head" data-tauri-drag-region>
    <h1 class="ink-page-title" data-tauri-drag-region>{t('page.pin.title')}</h1>
  </header>

  <div class="ink-page-body ink-scroll">
    <div class="ink-page-inner">
  <div class="ink-pin-callout">
    <div class="ink-pin-callout-icon">
      <Icon name="pin" size={16} />
    </div>
    <div class="ink-pin-callout-text">
      <div class="ink-pin-callout-title">{t('page.pin.calloutTitle')}</div>
      <div class="ink-pin-callout-sub">{t('page.pin.calloutSub')}</div>
    </div>
    {#if pinKey || pinToggleKey}
      <div class="ink-pin-callout-keys">
        {#if pinKey}<Keycap combo={pinKey} {platform} size="sm" />{/if}
        {#if pinToggleKey}<Keycap combo={pinToggleKey} {platform} size="sm" />{/if}
      </div>
    {/if}
  </div>

  <div data-setting-id="general.pin">
    <PinStyleSection {settings} {setSetting} {platform} />
  </div>

  {#if platform === 'windows'}
    <SectionLabel title={t('general.topmost.title')} tag={t('general.topmost.tag')} />
    <Group>
      <Row
        settingId="general.topmost"
        label={t('general.topmost.border')}
        stackOnNarrow={true}
      >
        <Segmented
          label={t('general.topmost.borderAria')}
          value={topmostBorder}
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
          onclick={() => client.run('pin.releaseAll')}
        >
          {t('general.topmost.releaseAll')}
        </button>
      </Row>
    </Group>
  {/if}
    </div>
  </div>
</div>

<style>
  .ink-pin-callout {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 12px 14px;
    border-radius: var(--ink-r-card);
    border: 1px solid var(--ink-card-border);
    background: var(--ink-surface);
    margin-bottom: 10px;
  }

  .ink-pin-callout-icon {
    flex: none;
    width: 30px;
    height: 30px;
    border-radius: 8px;
    background: var(--ink-accent-soft);
    color: var(--ink-accent-icon);
    display: grid;
    place-items: center;
  }

  .ink-pin-callout-text {
    flex: 1 1 auto;
    min-width: 0;
  }

  .ink-pin-callout-title {
    font-size: var(--ink-fs-sm);
    font-weight: 600;
    color: var(--ink-text);
  }

  .ink-pin-callout-sub {
    margin-top: 2px;
    font-size: var(--ink-fs-xs);
    color: var(--ink-sub);
  }

  .ink-pin-callout-keys {
    flex: none;
    display: inline-flex;
    align-items: center;
    gap: 6px;
  }
</style>
