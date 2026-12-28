// 앱 사건 나눔(창마다 하나) — TauriInkClient.subscribe가 쓴다. Tauri에 기대지 않게 `listen`을 받는다(시험용).
//
// 구독할 때마다 `listen`을 새로 걸면 등록(IPC 왕복)이 끝나기 전에 온 사건을 놓친다. 판서 → 캡처 전환에서
// 그 모니터 창의 캡처 화면은 새로 붙는데, 캡처 세션 사건(`overlay`)이 그 사이에 와서 빈 화면이 되었다
// (2026-11-26 맥 실측: 판서 중 F1 → 커서 모니터 캡처 화면이 입력을 못 받음). 그래서
// ① 사건 듣기는 창마다 한 번만 걸고 구독자에게 나눠 주고,
// ② 마지막 캡처 세션은 기억했다가 늦게 붙은 구독자에게 한 번 다시 준다(캡처가 아닌 상태가 오면 지운다).

/** @typedef {(name: string, cb: (e: { payload: any }) => void) => Promise<() => void>} ListenFn */

/** 앱 사건 이름 → 구독자에게 줄 모양. */
export const EVENT_MAP = Object.freeze([
  ['screen-ink://state', (p) => ({ type: 'state', state: p })],
  ['screen-ink://island', (p) => ({ type: 'island', island: p })],
  ['screen-ink://capture-toast', (p) => ({ type: 'captureToast', toast: p ?? null })],
  ['screen-ink://capture-toast-dialog', (p) => ({ type: 'captureToastDialog', open: Boolean(p?.open) })],
  ['screen-ink://capture-toast-hover', (p) => ({ type: 'captureToastHover', inside: Boolean(p?.inside) })],
  ['screen-ink://overlay', (p) => ({ type: 'overlay', overlay: p })],
  ['screen-ink://capture', (p) => ({ type: 'capture', view: p })],
  ['screen-ink://capture-gesture', (p) => ({ type: 'captureGesture', gesture: p })],
  ['screen-ink://capture-command', (p) => ({ type: 'captureCommand', ...p })],
  ['screen-ink://draw', (p) => ({ type: 'draw', draw: p })],
  ['screen-ink://draw-command', (p) => ({ type: 'drawCommand', ...p })],
  ['screen-ink://draw-capture-request', (p) => ({ type: 'drawCaptureRequest', ...(p ?? {}) })],
  ['screen-ink://afterimage', (p) => ({ type: 'afterimage', afterimage: p })],
  ['screen-ink://zoom', (p) => ({ type: 'zoom', zoom: p ?? null })],
  ['screen-ink://capture-commit', (p) => ({ type: 'captureCommit', request: p })],
  ['screen-ink://update', (p) => ({ type: 'update', update: p ?? null })],
  ['screen-ink://system-power', (p) => ({ type: 'systemPower', ...(p ?? {}) })],
  ['screen-ink://timer-audio-owner', (p) => ({ type: 'timerAudioOwner', owner: p?.owner ?? null })],
  ['screen-ink://timer-close-all', (p) => ({ type: 'timerCloseAll', promptOwner: p?.promptOwner ?? null, force: Boolean(p?.force) })],
  ['screen-ink://timer-drag-end', (p) => ({ type: 'timerDragEnd', bounds: p ?? null })],
  ['screen-ink://timer-resize-end', (p) => ({ type: 'timerResizeEnd', bounds: p ?? null })],
  ['screen-ink://timer-mode-changed', (p) => ({ type: 'timerModeChanged', payload: p ?? null })],
  ['screen-ink://pin-style', (p) => ({ type: 'pinStyle', id: p?.id, themeId: p?.themeId, imageFrame: p?.imageFrame, layoutRev: p?.layoutRev })],
  ['screen-ink://pin-image-ready', (p) => ({ type: 'pinImageReady', id: p?.id, url: p?.url, rev: p?.rev })],
  ['screen-ink://pin-edit', (p) => ({ type: 'pinEdit', id: p?.id })],
  ['screen-ink://pin-toolbar-open', (p) => ({ type: 'pinToolbarOpen', payload: p })],
  ['screen-ink://pin-toolbar-sync', (p) => ({ type: 'pinToolbarSync', payload: p })],
  ['screen-ink://pin-toolbar-hide', (p) => ({ type: 'pinToolbarHide', sessionSeq: p?.sessionSeq })],
  ['screen-ink://pin-toolbar-cmd', (p) => ({ type: 'pinToolbarCmd', sessionSeq: p?.sessionSeq, pinId: p?.pinId, cmd: p?.cmd })],
  ['screen-ink://pin-toolbar-state', (p) => ({
    type: 'pinToolbarState',
    sessionSeq: p?.sessionSeq,
    pinId: p?.pinId,
    open: Boolean(p?.open),
    mode: p?.mode ?? 'selection',
    focusBorrowed: Boolean(p?.focusBorrowed),
    subOpen: Boolean(p?.subOpen),
  })],
  ['screen-ink://update-check-finished', (p) => ({ type: 'updateCheckFinished', result: p ?? null })],
  ['screen-ink://vault', (p) => ({ type: 'vault', vault: p ?? null })],
  ['screen-ink://settings-tab', (p) => ({ type: 'settingsTab', tab: typeof p === 'string' ? p : (p?.tab ?? null) })],
]);

/**
 * @param {ListenFn} listen
 * @param {ReadonlySet<string> | ReadonlyArray<string> | null} [allowedEvents]
 * @returns {{ ready: Promise<boolean>, islandReady: Promise<boolean>, updateReady: Promise<boolean>, add: (handler: (e: any) => void) => () => void }}
 */
export function createEventHub(listen, allowedEvents = null) {
  /** @type {Set<(e: any) => void>} */
  const subs = new Set();
  const filter = allowedEvents ? (allowedEvents instanceof Set ? allowedEvents : new Set(allowedEvents)) : null;
  /** @type {any} */
  let lastOverlay = null;
  /** @param {any} ev */
  const dispatch = (ev) => {
    if (ev.type === 'overlay') lastOverlay = ev;
    else if (ev.type === 'draw') lastOverlay = null;
    else if (ev.type === 'state' && ev.state?.mode && ev.state.mode.mode !== 'capture') lastOverlay = null;
    for (const h of [...subs]) {
      try {
        h(ev);
      } catch (err) {
        console.error('[ink-client] event subscriber error:', err);
      }
    }
  };
  let islandReady = Promise.resolve(false);
  /** @type {Promise<boolean>[]} */
  const updatePromises = [];
  /** @type {Promise<boolean>[]} */
  const registrations = [];
  for (const [name, to] of EVENT_MAP) {
    if (filter && !filter.has(name)) continue;
    const ready = listen(name, (e) => dispatch(to(e.payload))).then(() => true, () => false);
    registrations.push(ready);
    if (name === 'screen-ink://island') islandReady = ready;
    if (name === 'screen-ink://update' || name === 'screen-ink://update-check-finished') {
      updatePromises.push(ready);
    }
  }
  const updateReady = updatePromises.length > 0 ? Promise.all(updatePromises).then((ok) => ok.every(Boolean)) : Promise.resolve(true);
  return {
    ready: Promise.all(registrations).then((ok) => ok.every(Boolean)),
    islandReady,
    updateReady,
    add(handler) {
      subs.add(handler);
      // 지금 캡처 중이면 마지막 세션을 한 번 다시 준다(붙기 전에 지나간 사건)
      const replay = lastOverlay;
      if (replay) {
        queueMicrotask(() => {
          if (!subs.has(handler) || lastOverlay !== replay) return;
          try {
            handler(replay);
          } catch (err) {
            console.error('[ink-client] event replay subscriber error:', err);
          }
        });
      }
      return () => {
        subs.delete(handler);
      };
    },
  };
}
