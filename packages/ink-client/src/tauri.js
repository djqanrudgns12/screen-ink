// TauriInkClient — 실제 앱. 명령 이름은 tauri-plugin-screen-ink의 `plugin:screen-ink|…`와 1:1.
import { Channel, invoke } from '@tauri-apps/api/core';
import { emitTo, listen } from '@tauri-apps/api/event';
import { getCurrentWindow } from '@tauri-apps/api/window';
import { encodeAnnotatedCommit, encodeDrawCaptureReply } from './index.js';
import { primeDrawFrameListener, readDrawFrame } from './drawFrame.js';
import { createEventHub } from './hub.js';

/**
 * 판서 내보내기: 원본 바이트를 그대로 본문으로(base64 없음), 크기·동작은 머리글로(draw_export).
 * Uint8ClampedArray(getImageData)도 복사 없이 Uint8Array로 본다.
 * @param {'copy'|'save'|'saveAs'} action
 * @param {ArrayBuffer|ArrayBufferView} bytes
 * @param {import('./index.js').DrawExportMeta} meta
 */
function exportRequest(action, bytes, meta) {
  const body = bytes instanceof ArrayBuffer ? new Uint8Array(bytes) : new Uint8Array(bytes.buffer, bytes.byteOffset, bytes.byteLength);
  /** @type {Record<string, string>} */
  const headers = { 'x-ink-action': action, 'x-ink-w': String(meta.w), 'x-ink-h': String(meta.h) };
  if (meta.session != null) headers['x-ink-session'] = String(meta.session);
  if (meta.format) headers['x-ink-format'] = meta.format;
  if (meta.ticket != null) headers['x-ink-ticket'] = String(meta.ticket);
  if (meta.attribution) headers['x-ink-attribution'] = encodeURIComponent(String(meta.attribution));
  return { body, headers };
}

const VIEW_EVENTS = Object.freeze({
  popover: ['screen-ink://state', 'screen-ink://update', 'screen-ink://vault'],
  settings: ['screen-ink://state', 'screen-ink://update', 'screen-ink://update-check-finished', 'screen-ink://vault', 'screen-ink://settings-tab'],
  clipboard: ['screen-ink://state', 'screen-ink://vault'],
  wizard: ['screen-ink://state', 'screen-ink://afterimage', 'screen-ink://island', 'screen-ink://capture-toast'],
  island: ['screen-ink://state', 'screen-ink://island', 'screen-ink://capture'],
  'capture-toast': ['screen-ink://state', 'screen-ink://capture-toast', 'screen-ink://capture-toast-dialog', 'screen-ink://capture-toast-hover', 'screen-ink://island'],
  overlay: [
    'screen-ink://state',
    'screen-ink://overlay',
    'screen-ink://capture',
    'screen-ink://capture-gesture',
    'screen-ink://capture-command',
    'screen-ink://draw',
    'screen-ink://draw-command',
    'screen-ink://draw-capture-request',
    'screen-ink://afterimage',
    'screen-ink://capture-commit',
  ],
  pin: ['screen-ink://state', 'screen-ink://pin-style', 'screen-ink://pin-image-ready', 'screen-ink://pin-edit', 'screen-ink://pin-toolbar-cmd', 'screen-ink://pin-toolbar-state'],
  'pin-toolbar': ['screen-ink://state', 'screen-ink://pin-toolbar-open', 'screen-ink://pin-toolbar-sync', 'screen-ink://pin-toolbar-hide'],
  'zoom-hud': ['screen-ink://state', 'screen-ink://zoom'],
  recframe: ['screen-ink://state'],
  update: ['screen-ink://state', 'screen-ink://update', 'screen-ink://update-check-finished'],
  timer: [
    'screen-ink://state',
    'screen-ink://system-power',
    'screen-ink://timer-audio-owner',
    'screen-ink://timer-close-all',
    'screen-ink://timer-drag-end',
    'screen-ink://timer-resize-end',
    'screen-ink://timer-mode-changed',
  ],
});

/** @template T
 * @param {string} name
 * @param {import('@tauri-apps/api/event').EventCallback<T>} handler
 */
export function listenOnCurrentWindow(name, handler) {
  return listen(name, handler, { target: getCurrentWindow().label });
}

/**
 * @param {{ view?: string, _invoke?: typeof invoke, _listen?: typeof listen, _emitTo?: typeof emitTo }} [opts]
 * @returns {import('./index.js').InkClient}
 */
export function createTauriClient(opts = {}) {
  const invokeFn = opts._invoke ?? invoke;
  const listenFn = opts._listen ?? listenOnCurrentWindow;
  const emitToFn = opts._emitTo ?? emitTo;
  const callCmd = (name, args, options) => invokeFn(`plugin:screen-ink|${name}`, args, options);
  /** @type {ReturnType<typeof createEventHub> | null} */
  let hub = null;
  const allowedEvents = opts?.view && VIEW_EVENTS[opts.view] ? new Set(VIEW_EVENTS[opts.view]) : null;
  if (opts?.view === 'overlay') {
    primeDrawFrameListener();
  }
  /** @type {Promise<import('./index.js').InkState> | null} */
  let inflightState = null;
  let latestSettingsRevision = 0;
  /** @type {import('./index.js').InkState | null} */
  let latestState = null;
  let islandBoundsInFlight = false;
  let hasPendingIslandBounds = false;
  /** @type {any} */
  let pendingIslandBounds = null;
  let toastBoundsDelivery = Promise.resolve();
  let pinToolbarBoundsDelivery = Promise.resolve();

  /** @param {import('./index.js').InkState | null | undefined} state */
  function observeState(state) {
    if (!state || typeof state !== 'object') return;
    const rev = Number(state.settingsRevision ?? 0);
    if (rev >= latestSettingsRevision) {
      latestSettingsRevision = rev;
      latestState = state;
    }
  }

  function ensureHub() {
    if (!hub) {
      hub = createEventHub(listenFn, allowedEvents);
      hub.add((ev) => {
        if (ev?.type === 'state') observeState(ev.state);
      });
    }
    return hub;
  }

  async function flushIslandBounds() {
    if (islandBoundsInFlight || !hasPendingIslandBounds) return;
    islandBoundsInFlight = true;
    try {
      while (hasPendingIslandBounds) {
        hasPendingIslandBounds = false;
        const next = pendingIslandBounds;
        try {
          await emitToFn('ink-island', 'screen-ink://island-bounds', next);
        } catch {
          // 전송 실패 시에도 대기 중이던 최신 bounds가 있으면 계속 전달
        }
      }
    } finally {
      islandBoundsInFlight = false;
    }
  }

  return {
    getState: () => {
      if (!inflightState) {
        inflightState = callCmd('get_state')
          .then((state) => {
            observeState(state);
            return state;
          })
          .finally(() => {
            inflightState = null;
          });
      }
      return inflightState;
    },
    takePendingSettingsTab: () => callCmd('take_pending_settings_tab'),
    getStorageStats: () => callCmd('get_storage_stats'),
    updateSetting: async (path, value) => {
      const res = await callCmd('update_setting', { path, value });
      if (res?.state) {
        const rev = Number(res.state.settingsRevision ?? 0);
        if (rev > 0 && rev < latestSettingsRevision) {
          return { ...res, stale: true, state: latestState ?? res.state };
        }
        observeState(res.state);
      }
      return res;
    },
    previewShortcut: (id, combo) => callCmd('preview_shortcut', { id, combo }),
    setShortcut: (id, combo) => callCmd('set_shortcut', { id, combo }),
    resetShortcutGroup: (group) => callCmd('reset_shortcut_group', { group }),
    undo: () => callCmd('undo'),
    setHotkeysEnabled: (enabled) => callCmd('set_hotkeys_enabled', { enabled }),
    shortcutCapture: (active) => callCmd('shortcut_capture', { active }),
    savePdf: (bytes, name) => {
      const body = bytes instanceof ArrayBuffer ? new Uint8Array(bytes) : new Uint8Array(bytes.buffer, bytes.byteOffset, bytes.byteLength);
      return callCmd('save_pdf', body, {
        headers: { 'x-ink-name': encodeURIComponent(String(name ?? 'shortcuts.pdf')) },
      });
    },
    systemFonts: () => callCmd('system_fonts'),
    audioInputs: () => callCmd('audio_inputs'),
    textFocus: (place) => callCmd('text_focus', { place: String(place ?? '') }),
    async observeWindowBounds(handlers = {}) {
      if (typeof window === 'undefined' || !window.__TAURI_INTERNALS__) return null;
      if (handlers?.signal?.aborted) return null;
      const win = getCurrentWindow();
      let disposed = false;
      const isAborted = () => disposed || Boolean(handlers?.signal?.aborted);
      /** @type {(() => void) | null} */
      let offResize = null;
      /** @type {(() => void) | null} */
      let offMove = null;
      if (typeof handlers?.onResized === 'function') {
        offResize = await win.onResized(() => {
          if (!isAborted()) handlers.onResized();
        });
        if (isAborted()) {
          offResize?.();
          return null;
        }
      }
      if (typeof handlers?.onMoved === 'function') {
        offMove = await win.onMoved(() => {
          if (!isAborted()) handlers.onMoved();
        });
        if (isAborted()) {
          offResize?.();
          offMove?.();
          return null;
        }
      }
      return {
        label: win.label,
        async readBounds() {
          const [rawScale, pos, size] = await Promise.all([
            win.scaleFactor(),
            win.outerPosition(),
            win.outerSize(),
          ]);
          const scale = Math.max(0.5, rawScale);
          return {
            x: pos.x / scale,
            y: pos.y / scale,
            width: size.width / scale,
            height: size.height / scale,
            physX: pos.x,
            physY: pos.y,
          };
        },
        async minimize() {
          await win.minimize();
        },
        async close() {
          await win.close();
        },
        dispose() {
          if (disposed) return;
          disposed = true;
          offResize?.();
          offMove?.();
          offResize = null;
          offMove = null;
        },
      };
    },
    async run(action, id, opts) {
      if (action === 'island.ready' && !(await ensureHub().islandReady)) return;
      return callCmd('run', {
        action,
        id,
        offerId: opts?.offerId ?? null,
        requestId: opts?.requestId ?? null,
      });
    },
    saveLastWith: (toastId, opts, saveAs = false) =>
      callCmd('save_last_with', { toastId: toastId ?? null, opts: opts ?? null, saveAs: Boolean(saveAs) }),
    setCaptureToastFocusable: (focusable) => callCmd('set_capture_toast_focusable', { focusable: Boolean(focusable) }),
    reportIslandBounds(bounds) {
      // 스프링이 넓어지는 중에 숨더라도 중간 프레임은 건너뛰고 최신 본체 좌표(또는 숨김 null)만 직렬 전송한다.
      pendingIslandBounds = bounds;
      hasPendingIslandBounds = true;
      return flushIslandBounds();
    },
    reportCaptureToastBounds(bounds) {
      const sent = toastBoundsDelivery.then(() => emitToFn('ink-capture-toast', 'screen-ink://capture-toast-bounds', bounds));
      toastBoundsDelivery = sent.catch(() => {});
      return sent;
    },
    reportPinToolbarBounds(rects) {
      const sent = pinToolbarBoundsDelivery.then(() => emitToFn('ink-pinbar', 'screen-ink://pin-toolbar-bounds', rects));
      pinToolbarBoundsDelivery = sent.catch(() => {});
      return sent;
    },
    previewImport: () => callCmd('preview_import'),
    applyImport: (path) => callCmd('apply_import', { path }),
    resetAll: () => callCmd('reset_all'),
    overlayReady: (session, ui) => callCmd('overlay_ready', {
      session,
      monitorId: ui?.monitorId,
      epoch: ui?.epoch,
      loadMs: ui?.loadMs,
      paintMs: ui?.paintMs,
    }),
    captureInput: ({ order, ...input }) => callCmd('capture_input', { input, order }),
    async subscribeCaptureChannel(monitorId, handler) {
      const channel = new Channel();
      channel.onmessage = (ev) => {
        try {
          handler(ev);
        } catch (err) {
          console.error('[ink-client] capture channel handler error:', err);
        }
      };
      await callCmd('capture_channel', { monitorId, onEvent: channel });
      return () => {
        channel.onmessage = () => {};
      };
    },
    pinInfo: (id) => callCmd('pin_info', { id }),
    pinAction: (id, action) => callCmd('pin_action', { id, action }),
    pinZoom: (id, dy, fx, fy) => callCmd('pin_zoom', { id, dy, fx, fy }),
    pinFit: (id, width, height) => callCmd('pin_fit', { id, width, height }),
    pinReflow: (id, layoutRev, width, height) => callCmd('pin_reflow', { id, layoutRev, width, height }),
    pinResizeStart: (id, dir, insets, direct = true) => callCmd('pin_resize_start', { id, dir, insets: insets ?? null, direct: Boolean(direct) }),
    pinResizeStep: (id, shiftFree) => callCmd('pin_resize_step', { id, shiftFree: Boolean(shiftFree) }),
    pinResizeEnd: (id) => callCmd('pin_resize_end', { id }),
    pinResetSize: (id) => callCmd('pin_reset_size', { id }),
    pinCopyText: (id, text) => callCmd('pin_copy_text', { id, text }),
    pinFullText: (id) => callCmd('pin_full_text', { id }),
    pinUpdateText: (id, text) => callCmd('pin_update_text', { id, text }),
    pinToolbarOpen: (pinId, payload) => callCmd('pin_toolbar_open', { pinId, payload }),
    pinToolbarSync: (pinId, payload) => callCmd('pin_toolbar_sync', { pinId, payload }),
    pinToolbarClose: (pinId) => callCmd('pin_toolbar_close', { pinId: pinId ?? null }),
    pinToolbarCommand: (sessionSeq, command) => callCmd('pin_toolbar_command', { sessionSeq, cmd: command }),
    pinToolbarLayout: (sessionSeq, barW, barH, subOpen, subW, subH) =>
      callCmd('pin_toolbar_layout', { sessionSeq, barW, barH, subOpen: Boolean(subOpen), subW: subW ?? null, subH: subH ?? null }),
    pinToolbarSetFocusable: (sessionSeq, focusable) => callCmd('pin_toolbar_set_focusable', { sessionSeq, focusable: Boolean(focusable) }),
    pinToolbarDragStart: (sessionSeq, resetToAuto = false) => callCmd('pin_toolbar_drag_start', { sessionSeq, resetToAuto: Boolean(resetToAuto) }),
    pinToolbarDragStep: (sessionSeq) => callCmd('pin_toolbar_drag_step', { sessionSeq }),
    pinToolbarDragEnd: (sessionSeq) => callCmd('pin_toolbar_drag_end', { sessionSeq }),
    drawFrame: (session, signal) => readDrawFrame(session, signal, () => callCmd('draw_frame', { session })),
    drawReady: (session, paintMs, loadMs, renderMs) => callCmd('draw_ready', { session, paintMs, loadMs, renderMs }),
    drawFinish: (payload, summary) => callCmd('draw_finish', summary ? { payload, summary } : { payload }),
    analyticsTrack: (event, payload) => callCmd('analytics_track', payload ? { event, payload } : { event }),
    getTelemetryPreview: () => callCmd('get_telemetry_preview'),
    adminStatsStatus: () => callCmd('admin_stats_status'),
    adminStatsQuery: (sql, force = false) => callCmd('admin_stats_query', { sql, force: Boolean(force) }),
    adminStatsSaveReport: (fileName, data) => {
      if (typeof data === 'string') return callCmd('admin_stats_save_report', { fileName: String(fileName), base64: data });
      const body = data instanceof ArrayBuffer ? new Uint8Array(data) : new Uint8Array(data.buffer, data.byteOffset, data.byteLength);
      return callCmd('admin_stats_save_report', body, { headers: { 'x-ink-name': encodeURIComponent(String(fileName)) } });
    },
    adminStatsOpenLink: (url) => callCmd('admin_stats_open_link', { url: String(url) }),
    drawRestore: (session) => callCmd('draw_restore', { session }),
    drawExportReserve: (action, w, h, session) => callCmd('draw_export_reserve', { action, w, h, session }),
    drawExport: (action, bytes, meta) => {
      const { body, headers } = exportRequest(action, bytes, meta);
      return callCmd('draw_export', body, { headers });
    },
    drawCaptureReady: (header, rgba) => invokeFn('plugin:screen-ink|draw_capture_ready', encodeDrawCaptureReply(header, rgba)),
    drawIsland: (patch) => callCmd('draw_island', { patch }),
    drawPenMetrics: (sample) => callCmd('draw_pen_metrics', { sample }),
    zoomInput: (input) => callCmd('zoom_input', { input }),
    captureAnnotations: (session, monitorId, items, data) => callCmd('capture_annotations', data !== undefined ? { session, monitorId, items, data } : { session, monitorId, items }),
    // 원본 바이트 IPC(tauri::ipc::Request body) — base64 없음
    captureCommitAnnotated: (meta, rgba) => {
      const headers = meta?.attribution ? { 'x-ink-attribution': encodeURIComponent(String(meta.attribution)) } : undefined;
      return invokeFn('plugin:screen-ink|capture_commit_annotated', encodeAnnotatedCommit(meta, rgba), headers ? { headers } : undefined);
    },
    exportDiagnostics: (opts) => callCmd('export_diagnostics', { includeShortcuts: opts?.includeShortcuts ?? true }),
    getUpdateState: () => callCmd('get_update_state'),
    timerReady: () => callCmd('timer_ready'),
    whenEventsReady: () => ensureHub().ready,
    windowContentReady: () => callCmd('window_content_ready'),
    timerSetCaptureExclude: (exclude) => callCmd('timer_set_capture_exclude', { exclude: Boolean(exclude) }),
    timerOtherRects: () => callCmd('timer_other_rects'),
    timerClaimAudio: (kind) => callCmd('timer_claim_audio', { kind }),
    timerSetActive: (active) => callCmd('timer_set_active', { active: Boolean(active) }),
    timerForceCloseAll: () => callCmd('timer_force_close_all'),
    vaultList: () => callCmd('vault_list'),
    vaultCopy: (id, fromWidget = false) => callCmd('vault_copy', { id: String(id), fromWidget: Boolean(fromWidget) }),
    vaultTogglePin: (id) => callCmd('vault_toggle_pin', { id: String(id) }),
    vaultDelete: (id) => callCmd('vault_delete', { id: String(id) }),
    vaultClear: (includePinned = false) => callCmd('vault_clear', { includePinned: Boolean(includePinned) }),
    vaultPause: (mode) => callCmd('vault_pause', { mode: String(mode) }),
    vaultAction: (id, action) => callCmd('vault_action', { id: String(id), action: String(action) }),
    vaultOpenSettings: () => callCmd('vault_open_settings'),
    vaultClose: () => callCmd('vault_close'),
    vaultSetBlurGuard: (active) => callCmd('vault_set_blur_guard', { active: Boolean(active) }),
    timerSetWindowMode: (mode, opts) =>
      callCmd('timer_set_window_mode', {
        mode,
        targetBounds: opts?.targetBounds ?? null,
        alwaysOnTop: opts?.alwaysOnTop ?? null,
      }),
    timerSetAlwaysOnTop: (alwaysOnTop) => callCmd('timer_set_always_on_top', { alwaysOnTop: Boolean(alwaysOnTop) }),
    timerDragStart: (opts) =>
      callCmd('timer_drag_start', {
        unmaximizeRatioX: opts?.unmaximizeRatioX ?? null,
        unmaximizeRatioY: opts?.unmaximizeRatioY ?? null,
      }),
    timerDragEnd: () => callCmd('timer_drag_end'),
    timerResizeStart: (dir) => callCmd('timer_resize_start', { dir }),
    timerResizeEnd: () => callCmd('timer_resize_end'),
    reportSelfLayout: (payload) => callCmd('report_self_layout', payload),
    elementsStatus: () => callCmd('elements_status'),
    elementsSearch: (query = {}) => callCmd('elements_search', { query }),
    elementsMeta: (id) => callCmd('elements_meta', { id: String(id) }),
    elementsBlobPut: (bytes, mime = 'image/png') => {
      const body = bytes instanceof ArrayBuffer ? new Uint8Array(bytes) : new Uint8Array(bytes.buffer, bytes.byteOffset, bytes.byteLength);
      return callCmd('elements_blob_put', body, { headers: { 'x-ink-mime': String(mime) } });
    },
    elementsNotices: () => callCmd('elements_notices'),
    elementsTouchIdle: (open) => callCmd('elements_touch_idle', { open: Boolean(open) }),
    getUpdateCheckResult: (requestId) => callCmd('get_update_check_result', { requestId }),
    uiLog: (level, message) => callCmd('ui_log', { level, message: String(message ?? '').slice(0, 400) }).catch(() => {}),
    whenUpdateReady() {
      return ensureHub().updateReady;
    },
    subscribe(handler) {
      // 창마다 듣기는 한 번만(hub.js — 구독마다 listen을 걸면 등록 전에 온 사건을 놓친다)
      return ensureHub().add(handler);
    },
  };
}
