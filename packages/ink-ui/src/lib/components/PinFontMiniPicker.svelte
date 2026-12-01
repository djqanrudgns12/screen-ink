<script>
  import { PIN_FONT_PRESETS } from '../models/pinPalette.js';
  import { locale, t } from '../i18n/index.svelte.js';

  /**
   * 외부 서식 팝업(`ink-pinbar`) 안의 컴팩트 글꼴 고르기 서브 팝오버.
   * 검색창 포커스 시에만 2-트랙 포커스 대여 + macOS 한글 IME(`ink-text-focus`) 활성화.
   *
   * @type {{
   *   value?: string,
   *   systemFonts?: ReadonlyArray<string>,
   *   onSelect?: (family: string) => void,
   *   onFocusInput?: (focused: boolean) => void,
   *   onClose?: () => void,
   * }}
   */
  let {
    value = '',
    systemFonts = [],
    onSelect = () => {},
    onFocusInput = () => {},
    onClose = () => {},
  } = $props();

  let query = $state('');
  let isEn = $derived(locale.lang === 'en');

  let normalizedValue = $derived(String(value ?? '').trim());
  let qLower = $derived(query.trim().toLowerCase());

  let filteredPresets = $derived(
    PIN_FONT_PRESETS.filter((p) => {
      if (!qLower) return true;
      const lbl = (isEn ? p.labelEn : p.labelKo).toLowerCase();
      return lbl.includes(qLower) || p.family.toLowerCase().includes(qLower);
    }),
  );

  let filteredSystem = $derived(
    (Array.isArray(systemFonts) ? systemFonts : [])
      .filter((name) => {
        if (!name) return false;
        if (!qLower) return true;
        return name.toLowerCase().includes(qLower);
      })
      .slice(0, 60),
  );

  function handleSearchFocus() {
    onFocusInput(true);
    if (typeof window !== 'undefined') {
      window.dispatchEvent(new CustomEvent('ink-text-focus', { detail: 'pin-toolbar' }));
    }
  }

  function handleSearchBlur() {
    onFocusInput(false);
  }

  /** @param {KeyboardEvent} e */
  function handleSearchKeyDown(e) {
    if (e.key === 'Escape') {
      e.preventDefault();
      e.stopPropagation();
      onFocusInput(false);
      onClose();
    } else if (e.key === 'Enter') {
      e.preventDefault();
      const firstPreset = filteredPresets[0];
      const firstSys = filteredSystem[0];
      if (firstPreset) {
        onSelect(firstPreset.family);
      } else if (firstSys) {
        onSelect(`"${firstSys}", sans-serif`);
      }
      onFocusInput(false);
      onClose();
    }
  }

  function pickFont(family) {
    onFocusInput(false);
    onSelect(family);
  }
</script>

<div class="ink-pinfont-panel" role="listbox" aria-label={t('pin.toolbar.font')}>
  <div class="ink-pinfont-search-row">
    <input
      type="text"
      class="ink-pinfont-search"
      bind:value={query}
      placeholder={t('pin.toolbar.fontSearch')}
      aria-label={t('pin.toolbar.fontSearch')}
      onpointerdown={() => onFocusInput(true)}
      onfocus={handleSearchFocus}
      onblur={handleSearchBlur}
      onkeydown={handleSearchKeyDown}
    />
  </div>
  <div class="ink-pinfont-list">
    {#each filteredPresets as preset (preset.id)}
      {@const active = normalizedValue === preset.family}
      <button
        type="button"
        class="ink-pinfont-row"
        class:ink-pinfont-row-active={active}
        style:font-family={preset.family || 'inherit'}
        onpointerdown={(e) => e.preventDefault()}
        onclick={() => pickFont(preset.family)}
      >
        <span class="ink-pinfont-name">{isEn ? preset.labelEn : preset.labelKo}</span>
        {#if active}<span class="ink-pinfont-check">✓</span>{/if}
      </button>
    {/each}
    {#if filteredPresets.length > 0 && filteredSystem.length > 0}
      <div class="ink-pinfont-sep"></div>
    {/if}
    {#each filteredSystem as sysName (sysName)}
      {@const fam = `"${sysName}", sans-serif`}
      {@const active = normalizedValue === fam || normalizedValue === sysName}
      <button
        type="button"
        class="ink-pinfont-row"
        class:ink-pinfont-row-active={active}
        style:font-family={fam}
        onpointerdown={(e) => e.preventDefault()}
        onclick={() => pickFont(fam)}
      >
        <span class="ink-pinfont-name">{sysName}</span>
        {#if active}<span class="ink-pinfont-check">✓</span>{/if}
      </button>
    {/each}
    {#if filteredPresets.length === 0 && filteredSystem.length === 0}
      <div class="ink-pinfont-empty">{t('pin.toolbar.fontEmpty')}</div>
    {/if}
  </div>
</div>

<style>
  .ink-pinfont-panel {
    width: 224px;
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  .ink-pinfont-search {
    width: 100%;
    height: 28px;
    padding: 0 9px;
    border-radius: 7px;
    border: 1px solid var(--ink-pt-bar-border);
    background: var(--ink-pt-meta-bg);
    color: var(--ink-pt-ink);
    font-size: 12px;
    outline: none;
    box-sizing: border-box;
  }

  .ink-pinfont-search:focus {
    border-color: var(--ink-pt-accent);
  }

  .ink-pinfont-list {
    max-height: 204px;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    gap: 2px;
    padding-right: 2px;
  }

  .ink-pinfont-row {
    width: 100%;
    border: 0;
    border-radius: 6px;
    padding: 5px 8px;
    background: transparent;
    color: var(--ink-pt-ink);
    font-size: 12.5px;
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    text-align: left;
    cursor: pointer;
    transition: background var(--ink-t-fast) var(--ink-ease);
  }

  .ink-pinfont-row:hover,
  .ink-pinfont-row-active {
    background: var(--ink-pt-hover-bg);
  }

  .ink-pinfont-row-active {
    color: var(--ink-pt-accent);
    font-weight: 600;
  }

  .ink-pinfont-name {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .ink-pinfont-check {
    flex: none;
    font-size: 11px;
  }

  .ink-pinfont-sep {
    height: 1px;
    margin: 3px 4px;
    background: var(--ink-pt-hair);
  }

  .ink-pinfont-empty {
    padding: 14px 8px;
    text-align: center;
    font-size: 11.5px;
    color: var(--ink-pt-ink-muted);
  }
</style>
