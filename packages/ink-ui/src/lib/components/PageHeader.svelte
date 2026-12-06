<script>
  import Icon from '../icons/Icon.svelte';
  import PageShortcuts from './PageShortcuts.svelte';

  /**
   * 설정 화면 머리. `shortcutIds`를 주면 제목 옆에 지금 단축키 칩을 띄우고 눌러서 바로 바꾼다
   * (단축키 탭과 같은 상태·같은 저장 경로).
   * @type {{
   *   icon?: string,
   *   title: string,
   *   subtitle?: string,
   *   client?: import('@screen-ink/client').InkClient,
   *   shortcutIds?: string[],
   *   onShortcutRecordingChange?: (recording: boolean) => void,
   *   scrolled?: boolean,
   *   actions?: import('svelte').Snippet,
   *   footer?: import('svelte').Snippet,
   *   class?: string,
   * }}
   */
  let {
    icon = '',
    title,
    subtitle = '',
    client = undefined,
    shortcutIds = [],
    onShortcutRecordingChange = undefined,
    scrolled = false,
    actions = undefined,
    footer = undefined,
    class: className = '',
  } = $props();
</script>

<header class="ink-page-head {className}" class:is-scrolled={scrolled} data-tauri-drag-region>
  <div class="ink-page-head-row" data-tauri-drag-region>
    <div class="ink-page-head-main" data-tauri-drag-region>
      {#if icon}
        <span class="ink-page-tile" aria-hidden="true" data-tauri-drag-region>
          <Icon name={icon} size={19} />
        </span>
      {/if}
      <div class="ink-page-head-copy" data-tauri-drag-region>
        <div class="ink-page-title-row" data-tauri-drag-region>
          <h1 class="ink-page-title" data-tauri-drag-region>{title}</h1>
          {#if client && shortcutIds.length > 0}
            <PageShortcuts {client} ids={shortcutIds} onRecordingChange={onShortcutRecordingChange} />
          {/if}
        </div>
        {#if subtitle}
          <p class="ink-page-subtitle" data-tauri-drag-region>{subtitle}</p>
        {/if}
      </div>
    </div>

    {#if actions}
      <div class="ink-page-head-side">
        {@render actions()}
      </div>
    {/if}
  </div>

  {#if footer}
    <div class="ink-page-head-foot">
      {@render footer()}
    </div>
  {/if}
</header>

<style>
  .ink-page-head {
    flex: none;
    position: relative;
    z-index: 2;
    width: 100%;
    max-width: calc(660px + 56px);
    margin: 0 auto;
    box-sizing: border-box;
    padding: 42px 24px 16px 32px;
    border-bottom: 1px solid transparent;
    transition:
      border-color var(--ink-t-fast) var(--ink-ease),
      box-shadow var(--ink-t-fast) var(--ink-ease);
  }

  .ink-page-head.is-scrolled {
    border-bottom-color: var(--ink-header-scroll-line);
    box-shadow: var(--ink-header-scroll-shadow);
  }

  .ink-page-head-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 16px;
    min-width: 0;
  }

  .ink-page-head-main {
    display: flex;
    align-items: center;
    gap: 14px;
    min-width: 0;
    flex: 1 1 auto;
  }

  .ink-page-tile {
    width: 38px;
    height: 38px;
    border-radius: var(--ink-r-tile);
    background: var(--ink-tile-bg);
    border: 1px solid var(--ink-tile-border);
    box-shadow: var(--ink-tile-shadow);
    color: var(--ink-tile-ink);
    display: inline-flex;
    align-items: center;
    justify-content: center;
    flex: none;
  }

  .ink-page-head-copy {
    display: flex;
    flex-direction: column;
    gap: 3px;
    min-width: 0;
  }

  .ink-page-title-row {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 4px 14px;
    min-width: 0;
  }

  .ink-page-title {
    min-width: 0;
    margin: 0;
    font-family: var(--ink-font-display);
    font-size: var(--ink-fs-lg);
    font-weight: 700;
    letter-spacing: -0.025em;
    line-height: 1.25;
    color: var(--ink-text);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
    user-select: none;
  }

  .ink-page-subtitle {
    margin: 0;
    font-size: var(--ink-fs-sm);
    line-height: 1.4;
    color: var(--ink-text-2);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    user-select: none;
  }

  .ink-page-head-side {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    flex: none;
    flex-wrap: wrap;
    justify-content: flex-end;
  }

  .ink-page-head-foot {
    margin-top: 12px;
  }


  @media (max-width: 620px) {
    .ink-page-head {
      padding: 42px 16px 12px 18px;
    }

    .ink-page-subtitle {
      white-space: normal;
    }
  }
</style>
