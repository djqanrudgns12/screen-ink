// 판서 색 팔레트 — 펜 색 코드표 · 형광펜 투명도 · 칠판 바탕 대표 색 · 표시 색 해석.
// 판서 엔진(inkEngine)·캔버스 렌더러(canvasRender)가 함께 쓰는 순수 잎 모듈. DOM·캔버스·엔진 의존 0이라
// 설정 미리 보기 같은 가벼운 화면도 엔진 묶음 없이 가져다 쓴다(두 모듈은 기존 호출자를 위해 그대로 다시 내보낸다).

import { INK_COLORS, INK_COLOR_CODES } from '../models/palette.js';
import { resolveBoardInkColor } from './boardContrast.js';
import { BOARD_TEMPLATE_MAP } from './boardTemplates.js';

export { INK_COLORS, INK_COLOR_CODES };

/** 형광펜 기본 투명도. */
export const MARKER_OPACITY = 0.38;

/** 칠판 바탕 대표 색(하위 호환 white/black 별칭 포함). */
export const BOARD_COLORS = Object.freeze({
  ...Object.fromEntries(Object.entries(BOARD_TEMPLATE_MAP).map(([id, tpl]) => [id, tpl.fallbackHex])),
  white: BOARD_TEMPLATE_MAP['white-dot'].fallbackHex,
  black: BOARD_TEMPLATE_MAP['black-slate'].fallbackHex,
});

/**
 * 표시 색: 보드 톤·배경 대비에 맞춰 비파괴 보정(어두운 보드 K→W, 밝은 보드 W→K, 저대비 리프트/싱크).
 * @param {string} code
 * @param {import('./boardTemplates.js').InkBackground} background
 * @param {{ tool?: string, minimalSafeOnly?: boolean }} [opts]
 */
export function resolveInkColor(code, background, opts = {}) {
  return resolveBoardInkColor(code, background, opts);
}
