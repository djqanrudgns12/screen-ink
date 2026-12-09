<script>
  import { onMount } from 'svelte';
  import { t } from '../../i18n/index.svelte.js';

  /**
   * Microsoft Store 판 업데이트 단추 묶음(업데이트 창 하단).
   * - 기본: [Store 열기] · [지금 업데이트](강조). 지금 업데이트는 Store가 OS 확인 대화상자를 거쳐 받고 설치한다.
   * - 지금 업데이트가 실패하면(오류 스냅숏) "Store에서 받기" 안내로 바뀌고 [Store 열기]가 강조된다.
   * - 핀·녹화·판서가 켜져 있으면 설치 중 앱이 다시 시작되므로 [지금 업데이트]를 막고 이유를 보인다.
   *
   * @type {{
   *   client?: import('@screen-ink/client').InkClient,
   *   update?: { status?: string, offerId?: string, progress?: { percent?: number } } | null,
   * }}
   */
  let { client = undefined, update = null } = $props();

  /** @type {any} */
  let appState = $state.raw(null);

  onMount(() => {
    let alive = true;
    const off = client?.subscribe?.((e) => {
      if (alive && e.type === 'state') appState = e.state;
    });
    void Promise.resolve(client?.getState?.()).then((s) => {
      if (alive && s && !appState) appState = s;
    }).catch(() => {});
    return () => {
      alive = false;
      off?.();
    };
  });

  let status = $derived(typeof update?.status === 'string' ? update.status : 'available');
  let offerId = $derived(typeof update?.offerId === 'string' ? update.offerId : '');
  let rejectedOffer = $state('');
  let openFailed = $state(false);
  let failed = $derived(status === 'error' || (!!offerId && rejectedOffer === offerId));
  let installing = $derived(status === 'applying');
  let done = $derived(status === 'ready');
  let busy = $derived(
    Number(appState?.pins ?? 0) > 0 || Boolean(appState?.recording?.active) ||
      ['starting', 'recording', 'finalizing'].includes(appState?.recording?.phase) || appState?.mode?.mode === 'draw',
  );
  let hint = $derived(
    failed
      ? t('updateUi.store.failedBody')
      : done
        ? t('updateUi.store.doneHint')
        : busy && !installing
          ? t('updateUi.store.busyReason')
          : t('updateUi.store.availableHint'),
  );

  function install() {
    if (!appState || busy || installing || done || offerId === 'store:unavailable' || !client) return;
    const requested = offerId;
    rejectedOffer = '';
    void client.run('update.install', undefined, requested ? { offerId: requested } : undefined)
      .catch(() => { rejectedOffer = requested; });
  }

  function openStore() {
    if (!client) return;
    openFailed = false;
    void client.run('update.openStore').catch(() => { openFailed = true; });
  }
</script>

<div class="ink-upd-store" data-store-status={status}>
  <p class="ink-upd-store-hint" class:is-warn={failed || (busy && !installing && !done)} role={failed ? 'alert' : undefined}>
    {hint}
  </p>
  {#if busy && failed}
    <p class="ink-upd-store-hint">{t('updateUi.store.busyReason')}</p>
  {/if}
  {#if installing}
    <progress aria-label={t('updateUi.store.installing')} max="100" value={update?.progress?.percent ?? 0}></progress>
  {/if}
  {#if openFailed}
    <p class="ink-upd-store-hint" role="alert">{t('updateUi.store.openFailed')}</p>
  {/if}
  <div class="ink-upd-store-row">
    <button type="button" class="ink-upd-store-btn ink-focus" class:is-primary={failed || done} onclick={openStore}>
      {t('updateUi.store.openStore')}
    </button>
    {#if installing}
      <button type="button" class="ink-upd-store-btn is-primary ink-focus" disabled aria-busy="true">
        {t('updateUi.store.installing')} {update?.progress?.percent ?? 0}%
      </button>
    {:else if !done}
      <button
        type="button"
        class="ink-upd-store-btn ink-focus"
        class:is-primary={!failed}
        disabled={!appState || busy || offerId === 'store:unavailable'}
        onclick={install}
      >
        {t('updateUi.store.installNow')}
      </button>
    {/if}
  </div>
</div>

<style>
  .ink-upd-store {
    display: flex;
    flex-direction: column;
    flex: 1;
    min-height: 0;
    overflow: auto;
    gap: 12px;
    padding: 18px 22px;
  }

  .ink-upd-store-hint {
    margin: 0;
    font-size: 13px;
    line-height: 1.45;
    color: var(--ink-upd-sub);
  }

  .ink-upd-store-hint.is-warn {
    color: var(--ink-upd-text);
  }

  .ink-upd-store-row {
    margin-top: auto;
    display: flex;
    align-items: center;
    gap: 8px;
    width: 100%;
  }

  .ink-upd-store-btn {
    flex: 1;
    height: 38px;
    padding: 0 12px;
    border: 0;
    border-radius: 10px;
    background: var(--ink-upd-hover);
    color: var(--ink-upd-text);
    font-family: inherit;
    font-size: 12.5px;
    font-weight: 500;
    cursor: pointer;
    transition: opacity 80ms ease, transform 120ms cubic-bezier(0.2, 0, 0, 1);
  }

  .ink-upd-store-btn.is-primary {
    background: var(--ink-upd-btn-primary-bg);
    color: var(--ink-upd-btn-primary-fg);
    box-shadow: var(--ink-upd-btn-primary-sheen);
    font-size: 13px;
    font-weight: 600;
  }

  .ink-upd-store-btn:hover:not(:disabled) {
    opacity: 0.9;
  }

  .ink-upd-store-btn:active:not(:disabled) {
    opacity: 0.84;
    transform: scale(0.985);
  }

  .ink-upd-store-btn:disabled {
    cursor: default;
    opacity: 0.5;
  }
</style>
