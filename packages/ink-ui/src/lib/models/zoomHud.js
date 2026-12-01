// 실시간 확대 HUD(04 S13 · R-ZOOM-6) 순수 모델 — 커서 표시기(5종)·위치 지도 보임·이벤트 → 상태.
// 좌표 계산(원본 사각형·배율·커서 CSS px)은 Rust(ink-domain::zoom)가 하고, 여기서는 그리기 값만 만든다.

export const ZOOM_CURSOR_STYLES = Object.freeze(['brackets', 'ring', 'drop', 'pill', 'pulse']);
export const DEFAULT_ZOOM_CURSOR_STYLE = 'brackets';

/** 파인더 꺾쇠 크기(CSS px). */
export const BRACKETS_SIZE = 20;
/** 프리시전 링 지름(CSS px). */
export const RING_SIZE = 22;
/** 펄스 링 지름(CSS px). */
export const PULSE_SIZE = 24;
/** 기본 커서 표시기 크기(하위 호환 export). */
export const HALO_SIZE = BRACKETS_SIZE;
/** 위치 지도 여백(오른쪽 아래, CSS px — F14). */
export const MINIMAP_MARGIN = 20;

/**
 * @typedef {import('@screen-ink/client').LiveZoomState} LiveZoomState
 */

/**
 * 지금 모드가 실시간 확대인지(`InkState.mode`).
 * @param {{mode?: string} | null | undefined} mode
 */
export function isLiveZoomMode(mode) {
  return mode?.mode === 'liveZoom';
}

/**
 * 설정값을 유효한 확대 커서 스타일 5종으로 정규화한다.
 * @param {string | null | undefined} style
 * @returns {'brackets' | 'ring' | 'drop' | 'pill' | 'pulse'}
 */
export function normalizeCursorStyle(style) {
  return ZOOM_CURSOR_STYLES.includes(style) ? /** @type {any} */ (style) : DEFAULT_ZOOM_CURSOR_STYLE;
}

/**
 * 클라이언트 이벤트 하나 → 다음 HUD 상태. `zoom` 이벤트가 값(끝 = null)을 정하고,
 * 상태 이벤트에서 모드가 확대가 아니면 거둔다(이벤트 순서가 뒤바뀌어도 남지 않게).
 * @param {LiveZoomState | null} current
 * @param {{type: string, zoom?: LiveZoomState | null, state?: {mode?: {mode?: string}}}} event
 * @returns {LiveZoomState | null}
 */
export function applyZoomEvent(current, event) {
  if (!event) return current;
  if (event.type === 'zoom') return event.zoom ?? null;
  if (event.type === 'state' && event.state && !isLiveZoomMode(event.state.mode)) return null;
  return current;
}

/**
 * 커서 표시기 기준점(핫스폿 CSS px). 커서가 확대 화면 밖이면 null.
 * @param {{x: number, y: number} | null | undefined} cursorCss
 * @returns {{x: number, y: number} | null}
 */
export function cursorAnchor(cursorCss) {
  if (!cursorCss || !Number.isFinite(cursorCss.x) || !Number.isFinite(cursorCss.y)) return null;
  return { x: cursorCss.x, y: cursorCss.y };
}

/**
 * 중심 기준 표시기 박스 왼쪽 위(CSS px) — 커서가 확대 화면 밖이면 null.
 * @param {{x: number, y: number} | null | undefined} cursorCss
 * @param {number} [size]
 * @returns {{x: number, y: number, size: number} | null}
 */
export function haloBox(cursorCss, size = HALO_SIZE) {
  const anchor = cursorAnchor(cursorCss);
  if (!anchor) return null;
  return { x: anchor.x - size / 2, y: anchor.y - size / 2, size };
}

/**
 * 5안(pulse)에서 진입·세션 변경·고정 상태 전환·배율 변경·스타일 전환 순간에만 1회 펄스를 켠다.
 * 단순 커서 이동에서는 false.
 * @param {LiveZoomState | null | undefined} prev
 * @param {LiveZoomState | null | undefined} next
 * @returns {boolean}
 */
export function shouldTriggerZoomPulse(prev, next) {
  if (!next || !cursorAnchor(next.cursorCss)) return false;
  if (normalizeCursorStyle(next.cursorStyle) !== 'pulse') return false;
  if (!prev) return true;
  if (prev.session !== next.session) return true;
  if (Boolean(prev.locked) !== Boolean(next.locked)) return true;
  if (prev.scaleLabel !== next.scaleLabel) return true;
  if (normalizeCursorStyle(prev.cursorStyle) !== 'pulse') return true;
  return false;
}

const BADGE_CLEARANCE = {
  brackets: { right: 0, bottom: 0 },
  ring: { right: 0, bottom: 0 },
  drop: { right: 26, bottom: 28 },
  pill: { right: 60, bottom: 40 },
  pulse: { right: 20, bottom: 24 },
};

/**
 * 화면 오른쪽·아래 가장자리 근처에서 배지/잠금점이 화면 밖으로 잘리지 않도록 반대 방향으로 뒤집는다.
 * @param {{x: number, y: number} | null | undefined} anchor
 * @param {{width: number, height: number} | null | undefined} viewport
 * @param {string | null | undefined} style
 * @param {boolean} [locked]
 * @returns {{ flipX: boolean, flipY: boolean }}
 */
export function cursorBadgeFlip(anchor, viewport, style, locked = false) {
  const pos = cursorAnchor(anchor);
  if (!pos || !viewport || !Number.isFinite(viewport.width) || !Number.isFinite(viewport.height)) {
    return { flipX: false, flipY: false };
  }
  const normalized = normalizeCursorStyle(style);
  const base = BADGE_CLEARANCE[normalized] ?? BADGE_CLEARANCE.brackets;
  const rightNeeded = normalized === 'pill' && locked ? 72 : base.right;
  const bottomNeeded = base.bottom;
  if (rightNeeded <= 0 && bottomNeeded <= 0) {
    return { flipX: false, flipY: false };
  }
  const flipX = pos.x + rightNeeded > viewport.width && pos.x - rightNeeded >= 0;
  const flipY = pos.y + bottomNeeded > viewport.height && pos.y - bottomNeeded >= 0;
  return { flipX, flipY };
}

/**
 * HUD 구조(그리는 요소·모양·글자)가 같은지. 커서 자리·위치 지도 사각형·배율 실수·표본 시각처럼 틱마다
 * 바뀌는 값은 보지 않는다 — 그런 값만 바뀐 표본은 Svelte 반응성을 거치지 않고 rAF에서 바로 그린다.
 * 커서가 확대 화면 안/밖을 오가는 것(표시기 보임)은 구조다.
 * @param {LiveZoomState | null | undefined} a
 * @param {LiveZoomState | null | undefined} b
 */
export function zoomHudStructureEqual(a, b) {
  if (a === b) return true;
  if (!a || !b) return false;
  return (
    a.session === b.session &&
    a.monitorId === b.monitorId &&
    a.monitorLabel === b.monitorLabel &&
    a.scaleLabel === b.scaleLabel &&
    normalizeCursorStyle(a.cursorStyle) === normalizeCursorStyle(b.cursorStyle) &&
    Boolean(a.renderPointer) === Boolean(b.renderPointer) &&
    Boolean(a.showMinimap) === Boolean(b.showMinimap) &&
    Boolean(a.locked) === Boolean(b.locked) &&
    (a.follow ?? null) === (b.follow ?? null) &&
    Boolean(cursorAnchor(a.cursorCss)) === Boolean(cursorAnchor(b.cursorCss))
  );
}

/**
 * 위치 지도를 그릴지(설정 `zoom.minimap`).
 * @param {LiveZoomState | null | undefined} zoom
 */
export function showMinimap(zoom) {
  return Boolean(zoom && zoom.showMinimap);
}
