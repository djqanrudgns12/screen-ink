/**
 * WebView 텔레메트리 요약·쓰로틀링 헬퍼(PRD 15 Phase 3B).
 *
 * - 자유 입력 텍스트(text item 내용, 창 제목 등)는 절대 읽거나 전송하지 않는다.
 * - 모든 이벤트·속성 키는 `schema.rs` 및 Cloudflare Worker 화이트리스트와 일치시킨다.
 */

const MAX_ARRAY_LEN = 16;

/**
 * 안전하게 WebView 이벤트를 기록한다(실패/미구현 시 무해).
 * @param {import('@screen-ink/client').InkClient | null | undefined} client
 * @param {string} event
 * @param {Record<string, any>} [payload]
 */
export function trackUi(client, event, payload = {}) {
  if (!client || typeof client.analyticsTrack !== 'function') return;
  try {
    Promise.resolve(client.analyticsTrack(event, payload)).catch(() => {});
  } catch {
    // 텔레메트리 실패는 본 기능을 막지 않는다.
  }
}

/**
 * 키별 최소 전송 간격을 보장하는 쓰로틀러.
 * @param {number} windowMs
 * @param {() => number} [nowFn]
 */
export function createKeyThrottle(windowMs, nowFn = () => Date.now()) {
  /** @type {Map<string, number>} */
  const lastAt = new Map();
  return {
    /** @param {string} key */
    shouldTrack(key) {
      const k = String(key || 'default');
      const now = nowFn();
      const prev = lastAt.get(k);
      if (prev !== undefined && now - prev < windowMs) {
        return false;
      }
      lastAt.set(k, now);
      return true;
    },
    reset() {
      lastAt.clear();
    },
  };
}

/**
 * 획/항목 수를 5단계 버킷 문자열로 변환한다.
 * @param {number} count
 * @returns {'0' | '1-5' | '6-20' | '21-50' | '51+'}
 */
export function strokesBucket(count) {
  const n = Math.max(0, Math.trunc(Number(count) || 0));
  if (n <= 0) return '0';
  if (n <= 5) return '1-5';
  if (n <= 20) return '6-20';
  if (n <= 50) return '21-50';
  return '51+';
}

/**
 * 항목 하나에서 도구 id와 도형 id를 추출한다(내용/텍스트는 절대 읽지 않음).
 * @param {any} item
 * @returns {{ tool: string | null, shape: string | null, dashed: boolean }}
 */
function inspectItem(item) {
  if (!item || typeof item !== 'object') {
    return { tool: null, shape: null, dashed: false };
  }
  const dashed = Boolean(item.dashed);
  if (item.kind === 'stroke') {
    const tool = typeof item.tool === 'string' ? item.tool : 'pen';
    return { tool, shape: null, dashed };
  }
  if (item.kind === 'shape') {
    const shape = typeof item.shape === 'string' ? item.shape : null;
    return { tool: shape, shape, dashed };
  }
  if (item.kind === 'text') {
    return { tool: 'text', shape: null, dashed: false };
  }
  if (item.kind === 'mosaic') {
    return { tool: 'mosaic', shape: null, dashed: false };
  }
  return { tool: null, shape: null, dashed };
}

/**
 * @param {Set<string>} set
 * @returns {string[]}
 */
function orderedLimited(set) {
  return Array.from(set).filter((s) => s.length > 0 && s.length <= 32).slice(0, MAX_ARRAY_LEN);
}

/**
 * 판서 세션 종료(`draw_session_finished`) 요약을 만든다.
 * @param {any} doc
 * @param {{
 *   eraserUsed?: boolean,
 *   modifierShapeUsed?: boolean,
 *   dashedUsed?: boolean,
 *   shapeCorrectedAuto?: boolean,
 *   shapeSuggestAccepted?: boolean,
 *   shapeSuggestRejected?: boolean,
 *   eyedropperUsed?: boolean,
 *   stylePanelUsed?: boolean,
 *   zoomUsed?: boolean,
 *   clearUsed?: boolean,
 *   undoRedoUsed?: boolean,
 *   toolbarToggled?: boolean,
 *   cheatsheetOpened?: boolean,
 * }} [flags]
 */
export function summarizeDrawSession(doc, flags = {}) {
  let totalItems = 0;
  /** @type {Set<string>} */
  const tools = new Set();
  /** @type {Set<string>} */
  const shapes = new Set();
  let dashedUsed = Boolean(flags.dashedUsed);

  const pages = Array.isArray(doc?.pages) ? doc.pages : [];
  for (const page of pages) {
    const items = Array.isArray(page?.items) ? page.items : [];
    totalItems += items.length;
    for (const item of items) {
      const info = inspectItem(item);
      if (info.tool) tools.add(info.tool);
      if (info.shape) shapes.add(info.shape);
      if (info.dashed) dashedUsed = true;
    }
  }
  if (flags.eraserUsed) {
    tools.add('eraser');
  }

  return {
    strokes_bucket: strokesBucket(totalItems),
    tools_used: orderedLimited(tools),
    shapes_used: orderedLimited(shapes),
    modifier_shape_used: Boolean(flags.modifierShapeUsed),
    dashed_used: dashedUsed,
    shape_corrected_auto: Boolean(flags.shapeCorrectedAuto),
    shape_suggest_accepted: Boolean(flags.shapeSuggestAccepted),
    shape_suggest_rejected: Boolean(flags.shapeSuggestRejected),
    eyedropper_used: Boolean(flags.eyedropperUsed),
    style_panel_used: Boolean(flags.stylePanelUsed),
    zoom_used: Boolean(flags.zoomUsed),
    clear_used: Boolean(flags.clearUsed),
    undo_redo_used: Boolean(flags.undoRedoUsed),
    toolbar_toggled: Boolean(flags.toolbarToggled),
    cheatsheet_opened: Boolean(flags.cheatsheetOpened),
  };
}

/**
 * 칠판 세션 종료(`board_session_finished`) 요약을 만든다.
 * @param {any} doc
 * @param {{
 *   template?: string,
 *   pickerOpened?: boolean,
 *   switchedTemplates?: boolean,
 *   pinnedDefault?: boolean,
 *   returnedToScreen?: boolean,
 * }} [flags]
 */
export function summarizeBoardSession(doc, flags = {}) {
  const pages = Array.isArray(doc?.pages) ? doc.pages : [];
  const activeIdx = typeof doc?.activePage === 'number' ? doc.activePage : 0;
  const activeBg = pages[activeIdx]?.background;
  const rawTemplate =
    typeof activeBg === 'string' && activeBg && activeBg !== 'frame'
      ? activeBg
      : typeof flags.template === 'string' && flags.template
        ? flags.template
        : typeof doc?.background === 'string' && doc.background
          ? doc.background
          : 'white';
  const returnedToScreen = Boolean(flags.returnedToScreen || activeBg === 'frame');

  return {
    template: String(rawTemplate).slice(0, 64),
    picker_opened: Boolean(flags.pickerOpened),
    switched_templates: Boolean(flags.switchedTemplates),
    pages_count: Math.max(1, pages.length),
    pinned_default: Boolean(flags.pinnedDefault),
    returned_to_screen: returnedToScreen,
  };
}

/**
 * 캡처 주석 사용(`capture_annot_used`) 요약을 만든다.
 * @param {ReadonlyArray<any>} items
 * @param {{
 *   eraserUsed?: boolean,
 *   undoCount?: number,
 *   styleChanged?: boolean,
 *   eyedropperUsed?: boolean,
 * }} [flags]
 */
export function summarizeCaptureAnnotations(items, flags = {}) {
  /** @type {Set<string>} */
  const tools = new Set();
  if (Array.isArray(items)) {
    for (const item of items) {
      const info = inspectItem(item);
      if (info.tool) tools.add(info.tool);
    }
  }
  if (flags.eraserUsed) {
    tools.add('eraser');
  }
  return {
    tools: orderedLimited(tools),
    undo_count: Math.max(0, Math.trunc(Number(flags.undoCount) || 0)),
    style_changed: Boolean(flags.styleChanged),
    eyedropper_used: Boolean(flags.eyedropperUsed),
  };
}
