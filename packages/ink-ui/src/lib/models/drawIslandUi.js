// 판서·칠판 섬 UI 순수 모델 — 섬 6/8색 펼침 · 4초 40% 물러남 · 커서 회피(bbox+24px) · 섬 높이·자리 추정.
// 상주 섬 창(ink-island)이 판서 엔진·렌더러 묶음 없이 가볍게 뜨도록 엔진 의존 없는 심볼만 둔다. DOM 의존 0.
// 판서 화면 쪽 모델(drawUi.js)은 이 파일의 심볼을 모두 그대로 다시 내보낸다.

import { translate } from '../i18n/core.js';
import { ISLAND_MAX_WIDTH } from './islandQueue.js';
import { INK_COLORS } from './palette.js';

/** 색 키를 누르거나 색 점에 마우스를 올렸을 때 6/8색 팔레트가 펼쳐지는 시간(ms, 04 S12). */
export const DRAW_PALETTE_EXPAND_MS = 800;

/** 판서 중 무동작 뒤 섬이 40%로 물러나는 시간(ms, 04 S12 · 10 §6). */
export const DRAW_IDLE_DIM_MS = 4000;

/** 물러난 판서 섬 투명도(10 §6). */
export const DRAW_IDLE_OPACITY = 0.4;

/** 커서가 섬 bbox 바깥 몇 px 안에 들어오면 비켜 가는지(A §5). */
export const ISLAND_AVOID_MARGIN_PX = 24;

/** 상단 섬 본체 위 여백 · 최대 폭 SSOT(`ISLAND_MAX_WIDTH`) 및 1줄·2줄 기본 높이(논리 CSS px). */
export const DRAW_ISLAND_TOP_INSET_PX = 14;
export const DRAW_ISLAND_MAX_WIDTH_PX = ISLAND_MAX_WIDTH;
export const DRAW_ISLAND_SINGLE_HEIGHT_PX = 40;
export const DRAW_ISLAND_TWO_LINE_HEIGHT_PX = 66;
const DRAW_HINT_MAX_AUTO_SHOW = 3;

/**
 * @typedef {'R' | 'Y' | 'G' | 'O' | 'B' | 'L' | 'W' | 'K'} DrawColorCode
 * @typedef {{ code: DrawColorCode, label: string, hex: string, lightFg: boolean, needsBorder?: boolean }} PenSwatch
 */

/** 판서 기본 6색(R·Y·G·O·B·L, 10 §2 — B만 흰 글자, 나머지는 어두운 글자). @type {ReadonlyArray<PenSwatch>} */
export const DRAW_PEN_SWATCHES = Object.freeze([
  Object.freeze({ code: 'R', label: '빨강', hex: INK_COLORS.R, lightFg: false }),
  Object.freeze({ code: 'Y', label: '노랑', hex: INK_COLORS.Y, lightFg: false }),
  Object.freeze({ code: 'G', label: '초록', hex: INK_COLORS.G, lightFg: false }),
  Object.freeze({ code: 'O', label: '주황', hex: INK_COLORS.O, lightFg: false }),
  Object.freeze({ code: 'B', label: '파랑', hex: INK_COLORS.B, lightFg: true }),
  Object.freeze({ code: 'L', label: '연두', hex: INK_COLORS.L, lightFg: false }),
]);

/** 칠판 추가 2색(W·K). K는 검은 섬 위에서 보이도록 옅은 테두리를 두른다. @type {ReadonlyArray<PenSwatch>} */
export const BOARD_EXTRA_SWATCHES = Object.freeze([
  Object.freeze({ code: 'W', label: '흰색', hex: INK_COLORS.W, lightFg: false }),
  Object.freeze({ code: 'K', label: '검정', hex: INK_COLORS.K, lightFg: true, needsBorder: true }),
]);

/** 칠판 8색(R·Y·G·O·B·L·W·K). @type {ReadonlyArray<PenSwatch>} */
export const BOARD_PEN_SWATCHES = Object.freeze([...DRAW_PEN_SWATCHES, ...BOARD_EXTRA_SWATCHES]);

const VALID_COLORS = new Set(BOARD_PEN_SWATCHES.map((s) => s.code));

/**
 * 판서·칠판 모드 섬인지.
 * @param {string | null | undefined} variant
 */
export function isDrawIslandVariant(variant) {
  return variant === 'draw' || variant === 'board';
}

/**
 * 그리기(6색) 또는 칠판(W·K 포함 8색) 팔레트 목록.
 * @param {boolean} [includeBoard=false]
 * @param {string} [lang='ko']
 * @returns {ReadonlyArray<PenSwatch>}
 */
export function getDrawPaletteSwatches(includeBoard = false, lang = 'ko') {
  const base = includeBoard ? BOARD_PEN_SWATCHES : DRAW_PEN_SWATCHES;
  if (lang === 'ko') return base;
  return base.map((s) => ({ ...s, label: translate(lang, `capture.color.${s.code}`) }));
}

/**
 * 색이 바뀌어 0.8초 팔레트 펼침을 시작해야 하는지.
 * 처음 진입(prevColor 없음)이나 같은 색이면 펼치지 않는다.
 * @param {string | null | undefined} prevColor
 * @param {string | null | undefined} nextColor
 * @param {string | null | undefined} variant
 */
export function shouldExpandDrawPalette(prevColor, nextColor, variant) {
  if (!isDrawIslandVariant(variant)) return false;
  if (!prevColor || !nextColor || prevColor === nextColor) return false;
  return VALID_COLORS.has(/** @type {DrawColorCode} */ (nextColor));
}

/**
 * 판서 섬의 40% 물러남 여부.
 * 마우스를 올렸거나 단추([바꾸기]·[되돌리기])가 있으면 물러나지 않는다.
 * @param {{ explicitIdleDim?: boolean, autoIdleDim?: boolean, hovering?: boolean, hasAction?: boolean }} opts
 */
export function resolveDrawIdleDim({
  explicitIdleDim = undefined,
  autoIdleDim = false,
  hovering = false,
  hasAction = false,
} = {}) {
  if (hovering || hasAction) return false;
  if (typeof explicitIdleDim === 'boolean') return explicitIdleDim;
  return Boolean(autoIdleDim);
}

/**
 * 커서가 섬 bbox + margin(기본 24px) 안에 들어왔는지(A §5).
 * bbox는 DOMRect({ left, top, right, bottom }) 또는 { x, y, w, h } 모두 받는다.
 * @param {{ x: number, y: number } | null | undefined} cursor
 * @param {{ left?: number, top?: number, right?: number, bottom?: number, x?: number, y?: number, w?: number, h?: number, width?: number, height?: number } | null | undefined} bbox
 * @param {number} [margin=ISLAND_AVOID_MARGIN_PX]
 */
export function shouldAvoidIsland(cursor, bbox, margin = ISLAND_AVOID_MARGIN_PX) {
  if (!cursor || !bbox) return false;
  if (!Number.isFinite(cursor.x) || !Number.isFinite(cursor.y)) return false;
  const left = typeof bbox.left === 'number' ? bbox.left : bbox.x;
  const top = typeof bbox.top === 'number' ? bbox.top : bbox.y;
  const right =
    typeof bbox.right === 'number'
      ? bbox.right
      : typeof left === 'number' && typeof (bbox.width ?? bbox.w) === 'number'
        ? left + /** @type {number} */ (bbox.width ?? bbox.w)
        : Number.NaN;
  const bottom =
    typeof bbox.bottom === 'number'
      ? bbox.bottom
      : typeof top === 'number' && typeof (bbox.height ?? bbox.h) === 'number'
        ? top + /** @type {number} */ (bbox.height ?? bbox.h)
        : Number.NaN;
  if (!Number.isFinite(left) || !Number.isFinite(top) || !Number.isFinite(right) || !Number.isFinite(bottom)) {
    return false;
  }
  if (right <= left || bottom <= top) return false;
  const m = Number.isFinite(margin) ? Math.max(0, margin) : ISLAND_AVOID_MARGIN_PX;
  return cursor.x >= left - m && cursor.x <= right + m && cursor.y >= top - m && cursor.y <= bottom + m;
}

/**
 * 판서·칠판 섬의 예상 본체 높이(논리 CSS px).
 * 처음 3번 진입 또는 `?` 도움말이 열린 상태는 2줄(66px), 이후에는 1줄(40px).
 * @param {{ modeUseCount?: number, helpOpen?: boolean }} [opts]
 */
export function estimateDrawIslandHeight({ modeUseCount = 1, helpOpen = false } = {}) {
  return helpOpen || modeUseCount <= DRAW_HINT_MAX_AUTO_SHOW
    ? DRAW_ISLAND_TWO_LINE_HEIGHT_PX
    : DRAW_ISLAND_SINGLE_HEIGHT_PX;
}

/**
 * 판서/칠판 모드별 세션 사용 횟수를 중복 없이 누적한다(2줄→1줄 전환 판정용).
 * @param {Map<string, Set<number>>} seenByMode
 * @param {string} modeKey
 * @param {number} sessionId
 */
export function recordDrawModeUse(seenByMode, modeKey, sessionId) {
  let set = seenByMode.get(modeKey);
  if (!set) {
    set = new Set();
    seenByMode.set(modeKey, set);
  }
  set.add(sessionId);
  return set.size;
}

/**
 * 별도 창(Tauri ink-island)에 떠 있는 위 가운데 판서 섬의 기준 bbox(오버레이 CSS px).
 * `monitor`가 주어지면 `work` 영역(맥 메뉴 막대·Dock 반영)을 기준으로 좌표를 계산한다.
 * @param {number} viewportW
 * @param {{
 *   width?: number,
 *   height?: number,
 *   top?: number,
 *   monitor?: { bounds?: { x: number, y: number, w: number, h: number }, work?: { x: number, y: number, w: number, h: number }, scale?: number } | null,
 * }} [opts]
 */
export function estimateTopIslandRect(
  viewportW,
  { width = DRAW_ISLAND_MAX_WIDTH_PX, height = DRAW_ISLAND_SINGLE_HEIGHT_PX, top = DRAW_ISLAND_TOP_INSET_PX, monitor = null } = {},
) {
  if (!Number.isFinite(viewportW) || viewportW <= 0) return null;
  let workLeft = 0;
  let workTop = 0;
  let workW = viewportW;
  if (monitor?.bounds && monitor.bounds.w > 0 && monitor.bounds.h > 0) {
    const scale = Number.isFinite(monitor.scale) && /** @type {number} */ (monitor.scale) > 0
      ? /** @type {number} */ (monitor.scale)
      : 1;
    const mb = monitor.bounds;
    const mw = monitor.work && monitor.work.w > 0 && monitor.work.h > 0 ? monitor.work : mb;
    workLeft = (mw.x - mb.x) / scale;
    workTop = (mw.y - mb.y) / scale;
    workW = Math.min(viewportW - workLeft, mw.w / scale);
  }
  if (!Number.isFinite(workW) || workW <= 0) return null;
  const w = Math.min(width, workW);
  const left = workLeft + (workW - w) / 2;
  const topY = workTop + top;
  return { left, top: topY, right: left + w, bottom: topY + height };
}

/**
 * 판서 섬 커서 회피 여부.
 * 단추([바꾸기]·[되돌리기])가 있으면 피하지 않고, 명시값이나 호스트 자체 회피가 참일 때(팔레트 펼침 제외) 물러난다.
 * @param {{ explicitAvoid?: boolean, localAvoid?: boolean, hasAction?: boolean, paletteExpanded?: boolean }} [opts]
 */
export function resolveDrawIslandAvoid({
  explicitAvoid = undefined,
  localAvoid = false,
  hasAction = false,
  paletteExpanded = false,
} = {}) {
  if (hasAction) return false;
  if (explicitAvoid) return true;
  if (paletteExpanded) return false;
  return Boolean(localAvoid);
}

/**
 * 모드 섬 이벤트(`avoid: false`)를 받으면 호스트 쪽에 남았을 수 있는 `localAvoid`를 비운다.
 * @param {any} island
 */
export function shouldClearLocalAvoidOnIslandEvent(island) {
  return Boolean(island && island.kind === 'mode' && island.avoid === false);
}

/**
 * `pointerout` 이벤트가 뷰포트 밖으로 나가는 경우(`relatedTarget == null`)인지 판정한다.
 * (`window.pointerleave`는 버블링하지 않아 창 이탈 시 발화하지 않는다.)
 * @param {{ relatedTarget?: any } | null | undefined} event
 */
export function isPointerLeavingViewport(event) {
  return Boolean(event && event.relatedTarget == null);
}

/**
 * 오버레이를 떠날 때 상단 섬 영역 위에서 발생한 이탈(섬 창 진입 중 레이스)이면 회피 상태를 유지하고,
 * 그 밖의 화면 바깥·아래쪽 이탈이면 즉시 회피를 푼다.
 * @param {{ x: number, y: number } | null | undefined} cursor
 * @param {number} viewportW
 * @param {Parameters<typeof estimateTopIslandRect>[1]} [opts]
 */
export function shouldClearAvoidOnOverlayLeave(cursor, viewportW, opts = {}) {
  const topRect = estimateTopIslandRect(viewportW, opts);
  if (!topRect || !cursor || !Number.isFinite(cursor.x) || !Number.isFinite(cursor.y)) return true;
  return !shouldAvoidIsland(cursor, topRect, ISLAND_AVOID_MARGIN_PX);
}

/**
 * 칠판 섬 문구("칠판 · 흰색 · 1 / 1")용 구분점 배치 계산.
 * text가 "칠판 · 흰색"(Rust/fake)이든 text="칠판"+detail="흰색"(미리보기)이든 중복 없이 잇는다.
 * @param {{ text?: string, detail?: string, value?: string }} opts
 */
export function formatBoardIslandMeta({ text = '', detail = '', value = '' } = {}) {
  const cleanText = String(text ?? '').trim();
  const cleanDetail = String(detail ?? '').trim();
  const cleanValue = String(value ?? '').trim();
  const dotBeforeDetail = Boolean(cleanText && cleanDetail);
  const dotBeforeValue = Boolean((cleanText || cleanDetail) && cleanValue);
  const combined = [cleanText, cleanDetail, cleanValue].filter(Boolean).join(' · ');
  return { dotBeforeDetail, dotBeforeValue, combined };
}
