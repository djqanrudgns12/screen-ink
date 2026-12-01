// TauriInkClient — 실제 앱. 명령 이름은 tauri-plugin-screen-ink의 `plugin:screen-ink|…`와 1:1.
import { Channel, invoke } from '@tauri-apps/api/core';
import { emitTo, listen } from '@tauri-apps/api/event';
import { encodeAnnotatedCommit } from './index.js';
import { readDrawFrame } from './drawFrame.js';
import { createEventHub } from './hub.js';

const cmd = (name, args, options) => invoke(`plugin:screen-ink|${name}`, args, options);

/**
 * 판서 내보내기: 원본 바이트를 그대로 본문으로(base64 없음), 크기·동작은 머리글로(draw_export).
 * Uint8ClampedArray(getImageData)도 복사 없이 Uint8Array로 본다.
 * @param {'copy'|'save'} action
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
  return { body, headers };
}

/** @returns {import('./index.js').InkClient} */
export function createTauriClient() {
  /** @type {ReturnType<typeof createEventHub> | null} */
  let hub = null;
  let boundsDelivery = Promise.resolve();
  let toastBoundsDelivery = Promise.resolve();
  let pinToolbarBoundsDelivery = Promise.resolve();
  return {
    getState: () => cmd('get_state'),
    getStorageStats: () => cmd('get_storage_stats'),
    updateSetting: (path, value) => cmd('update_setting', { path, value }),
    previewShortcut: (id, combo) => cmd('preview_shortcut', { id, combo }),
    setShortcut: (id, combo) => cmd('set_shortcut', { id, combo }),
    resetShortcutGroup: (group) => cmd('reset_shortcut_group', { group }),
    undo: () => cmd('undo'),
    setHotkeysEnabled: (enabled) => cmd('set_hotkeys_enabled', { enabled }),
    shortcutCapture: (active) => cmd('shortcut_capture', { active }),
    savePdf: (bytes, name) => cmd('save_pdf', { bytes: Array.from(bytes), name }),
    systemFonts: () => cmd('system_fonts'),
    audioInputs: () => cmd('audio_inputs'),
    async run(action, id, opts) {
      if (action === 'island.ready' && !(await hub?.islandReady)) return;
      return cmd('run', {
        action,
        id,
        offerId: opts?.offerId ?? null,
        requestId: opts?.requestId ?? null,
      });
    },
    saveLastWith: (toastId, opts, saveAs = false) =>
      cmd('save_last_with', { toastId: toastId ?? null, opts: opts ?? null, saveAs: Boolean(saveAs) }),
    setCaptureToastFocusable: (focusable) => cmd('set_capture_toast_focusable', { focusable: Boolean(focusable) }),
    reportIslandBounds(bounds) {
      // 스프링이 넓어지는 중에 숨더라도 앞선 보고가 뒤늦게 본체를 되살리지 않도록 순서를 지킨다.
      const sent = boundsDelivery.then(() => emitTo('ink-island', 'screen-ink://island-bounds', bounds));
      boundsDelivery = sent.catch(() => {});
      return sent;
    },
    reportCaptureToastBounds(bounds) {
      const sent = toastBoundsDelivery.then(() => emitTo('ink-capture-toast', 'screen-ink://capture-toast-bounds', bounds));
      toastBoundsDelivery = sent.catch(() => {});
      return sent;
    },
    reportPinToolbarBounds(rects) {
      const sent = pinToolbarBoundsDelivery.then(() => emitTo('ink-pinbar', 'screen-ink://pin-toolbar-bounds', rects));
      pinToolbarBoundsDelivery = sent.catch(() => {});
      return sent;
    },
    previewImport: () => cmd('preview_import'),
    applyImport: (path) => cmd('apply_import', { path }),
    resetAll: () => cmd('reset_all'),
    overlayReady: (session, ui) => cmd('overlay_ready', {
      session,
      monitorId: ui?.monitorId,
      epoch: ui?.epoch,
      loadMs: ui?.loadMs,
      paintMs: ui?.paintMs,
    }),
    captureInput: (input) => cmd('capture_input', { input }),
    async subscribeCaptureChannel(monitorId, handler) {
      const channel = new Channel();
      channel.onmessage = (ev) => handler(ev);
      await cmd('capture_channel', { monitorId, onEvent: channel });
      return () => {
        channel.onmessage = () => {};
      };
    },
    pinInfo: (id) => cmd('pin_info', { id }),
    pinAction: (id, action) => cmd('pin_action', { id, action }),
    pinZoom: (id, dy, fx, fy) => cmd('pin_zoom', { id, dy, fx, fy }),
    pinFit: (id, width, height) => cmd('pin_fit', { id, width, height }),
    pinReflow: (id, layoutRev, width, height) => cmd('pin_reflow', { id, layoutRev, width, height }),
    pinResizeStart: (id, dir, insets) => cmd('pin_resize_start', { id, dir, insets: insets ?? null }),
    pinResizeStep: (id, shiftFree) => cmd('pin_resize_step', { id, shiftFree: Boolean(shiftFree) }),
    pinResizeEnd: (id) => cmd('pin_resize_end', { id }),
    pinResetSize: (id) => cmd('pin_reset_size', { id }),
    pinCopyText: (id, text) => cmd('pin_copy_text', { id, text }),
    pinToolbarOpen: (pinId, payload) => cmd('pin_toolbar_open', { pinId, payload }),
    pinToolbarSync: (pinId, payload) => cmd('pin_toolbar_sync', { pinId, payload }),
    pinToolbarClose: (pinId) => cmd('pin_toolbar_close', { pinId: pinId ?? null }),
    pinToolbarCommand: (sessionSeq, command) => cmd('pin_toolbar_command', { sessionSeq, cmd: command }),
    pinToolbarLayout: (sessionSeq, barW, barH, subOpen, subW, subH) =>
      cmd('pin_toolbar_layout', { sessionSeq, barW, barH, subOpen: Boolean(subOpen), subW: subW ?? null, subH: subH ?? null }),
    pinToolbarSetFocusable: (sessionSeq, focusable) => cmd('pin_toolbar_set_focusable', { sessionSeq, focusable: Boolean(focusable) }),
    pinToolbarDragStart: (sessionSeq, resetToAuto = false) => cmd('pin_toolbar_drag_start', { sessionSeq, resetToAuto: Boolean(resetToAuto) }),
    pinToolbarDragStep: (sessionSeq) => cmd('pin_toolbar_drag_step', { sessionSeq }),
    pinToolbarDragEnd: (sessionSeq) => cmd('pin_toolbar_drag_end', { sessionSeq }),
    drawFrame: (session, signal) => readDrawFrame(session, signal, () => cmd('draw_frame', { session })),
    drawReady: (session, paintMs, loadMs, renderMs) => cmd('draw_ready', { session, paintMs, loadMs, renderMs }),
    drawFinish: (payload, summary) => cmd('draw_finish', summary ? { payload, summary } : { payload }),
    analyticsTrack: (event, payload) => cmd('analytics_track', payload ? { event, payload } : { event }),
    getTelemetryPreview: () => cmd('get_telemetry_preview'),
    drawRestore: (session) => cmd('draw_restore', { session }),
    drawExportReserve: (action, w, h, session) => cmd('draw_export_reserve', { action, w, h, session }),
    drawExport: (action, bytes, meta) => {
      const { body, headers } = exportRequest(action, bytes, meta);
      return cmd('draw_export', body, { headers });
    },
    drawIsland: (patch) => cmd('draw_island', { patch }),
    drawPenMetrics: (sample) => cmd('draw_pen_metrics', { sample }),
    zoomInput: (input) => cmd('zoom_input', { input }),
    captureAnnotations: (session, monitorId, items, data) => cmd('capture_annotations', data !== undefined ? { session, monitorId, items, data } : { session, monitorId, items }),
    // 원본 바이트 IPC(tauri::ipc::Request body) — base64 없음
    captureCommitAnnotated: (meta, rgba) => invoke('plugin:screen-ink|capture_commit_annotated', encodeAnnotatedCommit(meta, rgba)),
    exportDiagnostics: (opts) => cmd('export_diagnostics', { includeShortcuts: opts?.includeShortcuts ?? true }),
    getUpdateState: () => cmd('get_update_state'),
    timerReady: () => cmd('timer_ready'),
    timerSetCaptureExclude: (exclude) => cmd('timer_set_capture_exclude', { exclude: Boolean(exclude) }),
    timerOtherRects: () => cmd('timer_other_rects'),
    timerClaimAudio: (kind) => cmd('timer_claim_audio', { kind }),
    reportSelfLayout: (payload) => cmd('report_self_layout', payload),
    getUpdateCheckResult: (requestId) => cmd('get_update_check_result', { requestId }),
    whenUpdateReady() {
      hub ??= createEventHub(listen);
      return hub.updateReady;
    },
    subscribe(handler) {
      // 창마다 듣기는 한 번만(hub.js — 구독마다 listen을 걸면 등록 전에 온 사건을 놓친다)
      hub ??= createEventHub(listen);
      return hub.add(handler);
    },
  };
}
