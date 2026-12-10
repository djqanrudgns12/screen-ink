<script>
  import { Dialog } from 'bits-ui';
  import { onDestroy } from 'svelte';
  import Icon from '../icons/Icon.svelte';
  import { t } from '../i18n/index.svelte.js';
  import { buildColorFormats, entryMetaLabel, formatVaultBytes, formatVaultClock, highlightTokens } from '../models/vault.js';

  /**
   * 클립보드 보관함 대형 프리뷰 모달 (이미지 · 텍스트/URL · 색상 겸용).
   * - 560×440 ~ 980×680 창 크기 양립 (`min()` 치수 + 내부 스크롤 스테이지)
   * - 150ms 디바운스 + `loadSeq` 세대 카운터 기반 원본 `blobUrl` 디코딩 교체
   * - 100% 배율 가로 스크롤 시 방향키 패닝 양보
   * - 닫힐 때 `onCloseAutoFocus` 무효화 후 인접 카드 `.vault-cell-main` 초점 복원
   * @type {{
   *   entry: any | null,
   *   entriesCount?: number,
   *   currentIndex?: number,
   *   canPrev?: boolean,
   *   canNext?: boolean,
   *   searchQuery?: string,
   *   onClose?: () => void,
   *   onAfterClose?: () => void,
   *   onPrev?: () => void,
   *   onNext?: () => void,
   *   onCopy?: (entry: any) => void,
   *   onCopyText?: (text: string, label: string, entry: any) => Promise<void> | void,
   *   onTogglePin?: (entry: any) => void,
   *   onDelete?: (entry: any) => void,
   *   onAction?: (entry: any, action: string) => void,
   * }}
   */
  let {
    entry = null,
    entriesCount = 0,
    currentIndex = 0,
    canPrev = false,
    canNext = false,
    searchQuery = '',
    onClose = undefined,
    onAfterClose = undefined,
    onPrev = undefined,
    onNext = undefined,
    onCopy = undefined,
    onCopyText = undefined,
    onTogglePin = undefined,
    onDelete = undefined,
    onAction = undefined,
  } = $props();

  let zoomMode = $state(/** @type {'fit' | 'actual'} */ ('fit'));
  let stageBg = $state(/** @type {'checker' | 'light' | 'dark'} */ ('checker'));
  let fullSrc = $state('');
  let fullLoading = $state(false);
  let fullError = $state(false);
  let retryNonce = $state(0);
  let copiedFormatLabel = $state('');

  /** @type {HTMLDivElement | null} */
  let stageEl = $state(null);
  let loadSeq = 0;
  /** @type {ReturnType<typeof setTimeout> | null} */
  let copiedTimer = null;

  onDestroy(() => {
    loadSeq += 1;
    if (copiedTimer) {
      clearTimeout(copiedTimer);
      copiedTimer = null;
    }
  });

  $effect(() => {
    const id = entry?.id ?? '';
    const kind = entry?.kind ?? '';
    const blobUrl = entry?.image?.blobUrl ?? '';
    const _retry = retryNonce;

    zoomMode = 'fit';
    stageBg = 'checker';
    fullSrc = '';
    fullLoading = false;
    fullError = false;
    loadSeq += 1;
    const seq = loadSeq;

    if (!id || kind !== 'image' || !blobUrl) {
      return;
    }

    fullLoading = true;
    const timer = setTimeout(() => {
      if (seq !== loadSeq) return;
      const img = new Image();
      img.src = blobUrl;
      const readyPromise = typeof img.decode === 'function'
        ? img.decode()
        : new Promise((resolve, reject) => {
            img.onload = () => resolve(undefined);
            img.onerror = () => reject(new Error('image load failed'));
          });

      void readyPromise.then(
        () => {
          if (seq !== loadSeq) return;
          fullSrc = blobUrl;
          fullLoading = false;
          fullError = false;
        },
        () => {
          if (seq !== loadSeq) return;
          fullLoading = false;
          fullError = true;
        },
      );
    }, 150);

    return () => {
      clearTimeout(timer);
      loadSeq += 1;
    };
  });

  let activeImageSrc = $derived(fullSrc || entry?.image?.thumbUrl || '');
  let colorFormats = $derived(entry?.kind === 'color' ? buildColorFormats(entry.color) : null);
  let kindIcon = $derived(
    entry?.kind === 'image'
      ? 'image'
      : entry?.kind === 'url'
        ? 'external-link'
        : entry?.kind === 'color'
          ? 'palette'
          : 'clipboard',
  );

  let dialogSizeClass = $derived(
    entry?.kind === 'image'
      ? 'is-image'
      : entry?.kind === 'color'
        ? 'is-color'
        : 'is-text',
  );

  async function copyColorVariant(value, label) {
    if (!value || !entry) return;
    await onCopyText?.(value, label, entry);
    copiedFormatLabel = t('clipboard.preview.copiedFormat', { label });
    if (copiedTimer) clearTimeout(copiedTimer);
    copiedTimer = setTimeout(() => {
      copiedFormatLabel = '';
      copiedTimer = null;
    }, 1200);
  }

  function handleDialogKeydown(/** @type {KeyboardEvent} */ e) {
    if (e.isComposing || e.keyCode === 229 || e.ctrlKey || e.metaKey || e.altKey) return;
    if (e.key !== 'ArrowLeft' && e.key !== 'ArrowRight') return;

    if (
      entry?.kind === 'image'
      && zoomMode === 'actual'
      && stageEl
      && stageEl.scrollWidth > stageEl.clientWidth
    ) {
      return;
    }

    if (e.key === 'ArrowLeft' && canPrev) {
      e.preventDefault();
      onPrev?.();
    } else if (e.key === 'ArrowRight' && canNext) {
      e.preventDefault();
      onNext?.();
    }
  }
</script>

<Dialog.Root
  open={Boolean(entry)}
  onOpenChange={(open) => {
    if (!open) onClose?.();
  }}
>
  <Dialog.Portal>
    <Dialog.Overlay class="ink-sheet-overlay vault-preview-overlay" />
    <Dialog.Content
      class="ink-sheet-content vault-preview-dialog {dialogSizeClass}"
      onkeydown={handleDialogKeydown}
      onCloseAutoFocus={(e) => {
        e.preventDefault();
        onAfterClose?.();
      }}
    >
      {#if entry}
        <header class="vault-pm-head">
          <div class="vault-pm-title-wrap">
            <span class="vault-pm-ico" aria-hidden="true">
              <Icon name={kindIcon} size={13} />
            </span>
            <Dialog.Title class="vault-pm-title">{t('clipboard.preview.title')}</Dialog.Title>
            <span class="vault-pm-meta ink-mono">
              {formatVaultClock(entry.updatedAt)} · {entryMetaLabel(entry, t)} · {formatVaultBytes(entry.bytes)}
            </span>
            {#if entriesCount > 1}
              <span class="vault-pm-pos ink-mono">
                {currentIndex + 1} / {entriesCount}
              </span>
            {/if}
          </div>

          <div class="vault-pm-nav">
            <button
              type="button"
              class="vault-pm-nav-btn ink-focus"
              disabled={!canPrev}
              aria-label={t('clipboard.preview.prev')}
              title={t('clipboard.preview.prev')}
              onclick={() => onPrev?.()}
            >
              ‹
            </button>
            <button
              type="button"
              class="vault-pm-nav-btn ink-focus"
              disabled={!canNext}
              aria-label={t('clipboard.preview.next')}
              title={t('clipboard.preview.next')}
              onclick={() => onNext?.()}
            >
              ›
            </button>
            <button
              type="button"
              class="vault-pm-nav-btn ink-focus"
              aria-label={t('clipboard.sheet.close')}
              title={t('clipboard.sheet.close')}
              onclick={() => onClose?.()}
            >
              <Icon name="close" size={13} />
            </button>
          </div>
        </header>

        <div class="vault-pm-body">
          {#if entry.kind === 'image' && entry.image}
            <div class="vault-pm-subbar">
              <div class="vault-pm-seg">
                <button
                  type="button"
                  class="vault-pm-seg-btn ink-focus"
                  class:is-active={zoomMode === 'fit'}
                  onclick={() => { zoomMode = 'fit'; }}
                >
                  {t('clipboard.preview.zoomFit')}
                </button>
                <button
                  type="button"
                  class="vault-pm-seg-btn ink-focus"
                  class:is-active={zoomMode === 'actual'}
                  onclick={() => { zoomMode = 'actual'; }}
                >
                  {t('clipboard.preview.zoomActual')}
                </button>
              </div>

              <div class="vault-pm-seg">
                <button
                  type="button"
                  class="vault-pm-seg-btn ink-focus"
                  class:is-active={stageBg === 'checker'}
                  onclick={() => { stageBg = 'checker'; }}
                >
                  {t('clipboard.preview.bgChecker')}
                </button>
                <button
                  type="button"
                  class="vault-pm-seg-btn ink-focus"
                  class:is-active={stageBg === 'light'}
                  onclick={() => { stageBg = 'light'; }}
                >
                  {t('clipboard.preview.bgLight')}
                </button>
                <button
                  type="button"
                  class="vault-pm-seg-btn ink-focus"
                  class:is-active={stageBg === 'dark'}
                  onclick={() => { stageBg = 'dark'; }}
                >
                  {t('clipboard.preview.bgDark')}
                </button>
              </div>
            </div>

            {#if fullLoading}
              <p class="vault-pm-status ink-mono">{t('clipboard.preview.loading')}</p>
            {:else if fullError}
              <div class="vault-pm-status-row">
                <span class="vault-pm-status">{t('clipboard.preview.loadFailed')}</span>
                <button
                  type="button"
                  class="ink-btn ink-focus vault-pm-retry-btn"
                  onclick={() => { retryNonce += 1; }}
                >
                  {t('clipboard.preview.retry')}
                </button>
              </div>
            {/if}

            <div
              bind:this={stageEl}
              class="vault-pm-stage ink-scroll"
              class:is-checker={stageBg === 'checker'}
              class:is-light={stageBg === 'light'}
              class:is-dark={stageBg === 'dark'}
              class:is-actual={zoomMode === 'actual'}
            >
              <img
                class="vault-pm-img"
                class:is-actual={zoomMode === 'actual'}
                src={activeImageSrc}
                alt={entryMetaLabel(entry, t)}
              />
            </div>
          {:else if entry.kind === 'color' && colorFormats}
            <div
              class="vault-pm-color-swatch"
              style:background={colorFormats.hex}
              style:color="var({colorFormats.textToken})"
            >
              <span class="vault-pm-color-hex ink-mono">{colorFormats.hex}</span>
              <span class="vault-pm-color-sample">
                {t('clipboard.preview.contrastSample')} · {colorFormats.textToken === '--ink-vault-swatch-fg-light' ? colorFormats.contrastLight : colorFormats.contrastDark}:1
              </span>
            </div>

            <div class="vault-pm-color-rows">
              {#each [
                { id: 'HEX', value: colorFormats.hex, key: 'clipboard.preview.copyHex' },
                { id: 'RGB', value: colorFormats.rgb, key: 'clipboard.preview.copyRgb' },
                { id: 'HSL', value: colorFormats.hsl, key: 'clipboard.preview.copyHsl' },
              ] as row (row.id)}
                <div class="vault-pm-color-row">
                  <span class="vault-pm-color-key ink-mono">{row.id}</span>
                  <span class="vault-pm-color-val ink-mono">{row.value}</span>
                  <button
                    type="button"
                    class="ink-btn ink-focus vault-pm-copy-fmt-btn"
                    onclick={() => copyColorVariant(row.value, row.id)}
                  >
                    {t(row.key)}
                  </button>
                </div>
              {/each}
            </div>

            {#if copiedFormatLabel}
              <p class="vault-pm-copied-pill">{copiedFormatLabel}</p>
            {/if}
          {:else}
            {#if entry.truncated}
              <p class="vault-pm-truncated-note">{t('clipboard.preview.truncatedNotice')}</p>
            {/if}
            <div class="vault-pm-text-scroll ink-scroll">
              <pre class="vault-pm-text-full" class:is-url={entry.kind === 'url'}>{#each highlightTokens(entry.text || entry.preview, searchQuery) as tok, ti (ti)}<span class:is-hit={tok.hit}>{tok.text}</span>{/each}</pre>
            </div>
          {/if}
        </div>

        <footer class="vault-pm-foot">
          <div class="vault-pm-foot-left">
            <button
              type="button"
              class="ink-btn is-primary ink-focus"
              onclick={() => onCopy?.(entry)}
            >
              <Icon name="copy" size={12} />
              <span>{t('clipboard.ctx.copy')}</span>
            </button>

            <button
              type="button"
              class="ink-btn ink-focus"
              onclick={() => onAction?.(entry, 'pinToScreen')}
            >
              <Icon name="pin" size={12} />
              <span>{t('clipboard.ctx.pinScreen')}</span>
            </button>

            {#if entry.kind === 'image'}
              <button
                type="button"
                class="ink-btn ink-focus"
                onclick={() => onAction?.(entry, 'openDraw')}
              >
                <Icon name="draw" size={12} />
                <span>{t('clipboard.ctx.drawEdit')}</span>
              </button>
              <button
                type="button"
                class="ink-btn ink-focus"
                onclick={() => onAction?.(entry, 'saveFile')}
              >
                <Icon name="save" size={12} />
                <span>{t('clipboard.ctx.saveFile')}</span>
              </button>
            {:else if entry.kind === 'url'}
              <button
                type="button"
                class="ink-btn ink-focus"
                onclick={() => onAction?.(entry, 'openUrl')}
              >
                <Icon name="external-link" size={12} />
                <span>{t('clipboard.ctx.openUrl')}</span>
              </button>
            {/if}
          </div>

          <div class="vault-pm-foot-right">
            <button
              type="button"
              class="ink-btn ink-focus"
              onclick={() => onTogglePin?.(entry)}
            >
              <Icon name="lock" size={12} />
              <span>{entry.pinned ? t('clipboard.ctx.unlock') : t('clipboard.ctx.lock')}</span>
            </button>

            <button
              type="button"
              class="ink-btn is-danger ink-focus"
              onclick={() => onDelete?.(entry)}
            >
              <Icon name="trash" size={12} />
              <span>{t('clipboard.ctx.delete')}</span>
            </button>
          </div>
        </footer>
      {/if}
    </Dialog.Content>
  </Dialog.Portal>
</Dialog.Root>

<style>
  :global(.vault-preview-overlay) {
    z-index: 70;
  }

  :global(.vault-preview-dialog) {
    z-index: 71;
    max-height: calc(100vh - 44px);
    max-height: calc(100dvh - 44px);
    padding: 0;
    gap: 0;
    display: flex;
    flex-direction: column;
    overflow: hidden;
    background: var(--ink-vault-menu-bg);
    border: 1px solid var(--ink-vault-menu-border);
    box-shadow: var(--ink-vault-menu-shadow);
  }

  :global(.vault-preview-dialog.is-image) {
    width: min(760px, calc(100vw - 44px));
    width: min(760px, calc(100dvw - 44px));
  }

  :global(.vault-preview-dialog.is-text) {
    width: min(680px, calc(100vw - 44px));
    width: min(680px, calc(100dvw - 44px));
  }

  :global(.vault-preview-dialog.is-color) {
    width: min(500px, calc(100vw - 44px));
    width: min(500px, calc(100dvw - 44px));
  }

  .vault-pm-head {
    flex: none;
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
    padding: 10px 14px;
    background: var(--ink-vault-menu-head-bg);
    border-bottom: 1px solid var(--ink-hair);
  }

  .vault-pm-title-wrap {
    display: flex;
    align-items: center;
    gap: 8px;
    min-width: 0;
    flex: 1;
  }

  .vault-pm-ico {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 22px;
    height: 22px;
    border-radius: 6px;
    background: var(--ink-vault-menu-icon-bg);
    color: var(--ink-sub);
    flex-shrink: 0;
  }

  :global(.vault-pm-title) {
    margin: 0;
    font-size: 13.5px;
    font-weight: 700;
    color: var(--ink-text);
    white-space: nowrap;
  }

  .vault-pm-meta {
    font-size: 11px;
    color: var(--ink-sub);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .vault-pm-pos {
    padding: 1px 6px;
    border-radius: 5px;
    background: var(--ink-chip-bg);
    border: 1px solid var(--ink-card-border);
    font-size: 10.5px;
    color: var(--ink-sub);
    flex-shrink: 0;
  }

  .vault-pm-nav {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    flex-shrink: 0;
  }

  .vault-pm-nav-btn {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 26px;
    height: 26px;
    border-radius: 7px;
    border: 1px solid var(--ink-card-border);
    background: var(--ink-card);
    color: var(--ink-text);
    font-size: 14px;
    line-height: 1;
    cursor: pointer;
  }

  .vault-pm-nav-btn:disabled {
    opacity: 0.4;
    cursor: default;
  }

  .vault-pm-body {
    flex: 1 1 auto;
    min-height: 0;
    padding: 12px 14px;
    display: flex;
    flex-direction: column;
    gap: 10px;
    overflow: hidden;
  }

  .vault-pm-subbar {
    flex: none;
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    flex-wrap: wrap;
  }

  .vault-pm-seg {
    display: inline-flex;
    align-items: center;
    gap: 2px;
    padding: 2px;
    border-radius: 8px;
    background: var(--ink-vault-menu-head-bg);
    border: 1px solid var(--ink-hair);
  }

  .vault-pm-seg-btn {
    height: 24px;
    padding: 0 9px;
    border: none;
    border-radius: 6px;
    background: transparent;
    color: var(--ink-sub);
    font-family: inherit;
    font-size: 11.5px;
    font-weight: 500;
    cursor: pointer;
  }

  .vault-pm-seg-btn.is-active {
    background: var(--ink-card);
    color: var(--ink-text);
    box-shadow: var(--ink-vault-dir-shadow);
  }

  .vault-pm-status {
    margin: 0;
    font-size: 11.5px;
    color: var(--ink-sub);
  }

  .vault-pm-status-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
  }

  .vault-pm-stage {
    flex: 1 1 auto;
    height: min(480px, calc(100vh - 176px));
    min-height: min(240px, calc(100vh - 176px));
    border-radius: 10px;
    border: 1px solid var(--ink-hair);
    overflow: auto;
    display: flex;
    align-items: center;
    justify-content: center;
    padding: 10px;
  }

  .vault-pm-stage.is-actual {
    align-items: flex-start;
    justify-content: flex-start;
  }

  .vault-pm-stage.is-checker {
    background-color: var(--ink-vault-checker-bg);
    background-image:
      linear-gradient(45deg, var(--ink-vault-checker-cell) 25%, transparent 25%),
      linear-gradient(-45deg, var(--ink-vault-checker-cell) 25%, transparent 25%),
      linear-gradient(45deg, transparent 75%, var(--ink-vault-checker-cell) 75%),
      linear-gradient(-45deg, transparent 75%, var(--ink-vault-checker-cell) 75%);
    background-size: 16px 16px;
    background-position: 0 0, 0 8px, 8px -8px, -8px 0;
  }

  .vault-pm-stage.is-light {
    background: var(--ink-vault-swatch-fg-light);
  }

  .vault-pm-stage.is-dark {
    background: var(--ink-vault-swatch-fg-dark);
  }

  .vault-pm-img {
    display: block;
    max-width: 100%;
    max-height: 100%;
    width: auto;
    height: auto;
    object-fit: contain;
    border-radius: 4px;
  }

  .vault-pm-img.is-actual {
    max-width: none;
    max-height: none;
  }

  .vault-pm-truncated-note {
    flex: none;
    margin: 0;
    padding: 6px 10px;
    border-radius: 7px;
    background: var(--ink-chip-bg);
    border: 1px solid var(--ink-card-border);
    font-size: 11.5px;
    color: var(--ink-sub);
  }

  .vault-pm-text-scroll {
    flex: 1 1 auto;
    min-height: min(220px, calc(100vh - 196px));
    max-height: calc(100vh - 196px);
    overflow-y: auto;
    border-radius: 10px;
    border: 1px solid var(--ink-hair);
    background: var(--ink-vault-drawer-bg);
    padding: 12px 14px;
  }

  .vault-pm-text-full {
    margin: 0;
    font-family: inherit;
    font-size: 12.5px;
    line-height: 1.56;
    color: var(--ink-text);
    white-space: pre-wrap;
    word-break: keep-all;
    overflow-wrap: anywhere;
    user-select: text;
    -webkit-user-select: text;
  }

  .vault-pm-text-full.is-url {
    color: var(--ink-accent);
    word-break: break-all;
  }

  .is-hit {
    background: var(--ink-vault-mark-bg);
    color: var(--ink-vault-mark-fg);
    border-radius: 3px;
    padding: 0 2px;
  }

  .vault-pm-color-swatch {
    flex: none;
    height: min(176px, calc(100vh - 280px));
    border-radius: 10px;
    border: 1px solid var(--ink-hair);
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 6px;
    padding: 12px;
  }

  .vault-pm-color-hex {
    font-size: 20px;
    font-weight: 700;
    letter-spacing: 0.02em;
  }

  .vault-pm-color-sample {
    font-size: 12px;
    font-weight: 600;
  }

  .vault-pm-color-rows {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  .vault-pm-color-row {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 6px 8px;
    border-radius: 8px;
    border: 1px solid var(--ink-hair);
    background: var(--ink-vault-drawer-bg);
  }

  .vault-pm-color-key {
    width: 34px;
    font-size: 11px;
    font-weight: 600;
    color: var(--ink-sub);
    flex-shrink: 0;
  }

  .vault-pm-color-val {
    flex: 1;
    min-width: 0;
    font-size: 12px;
    color: var(--ink-text);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    user-select: text;
    -webkit-user-select: text;
  }

  .vault-pm-copied-pill {
    margin: 0;
    align-self: flex-start;
    padding: 2px 9px;
    border-radius: 999px;
    background: var(--ink-ok-soft);
    color: var(--ink-ok);
    font-size: 11.5px;
    font-weight: 600;
  }

  .vault-pm-foot {
    flex: none;
    display: flex;
    align-items: center;
    justify-content: space-between;
    flex-wrap: wrap;
    gap: 8px;
    padding: 10px 14px;
    background: var(--ink-vault-menu-head-bg);
    border-top: 1px solid var(--ink-hair);
  }

  .vault-pm-foot-left,
  .vault-pm-foot-right {
    display: inline-flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 6px;
  }

  .vault-pm-foot :global(.ink-btn) {
    display: inline-flex;
    align-items: center;
    gap: 5px;
  }
</style>
