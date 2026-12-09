// 트레이 팝오버 순수 모델(R2-UI-TRAY · §6.5, D3)
// 상태 요약(녹화·권한·단축키 꺼짐·겹침·준비됨), 4칸 동작 타일, 키보드 이동(↑↓·Home·End·Enter·Esc·첫 글자/초성).

export const TRAY_POPOVER_WIDTH_PX = 236;
export const TRAY_POPOVER_WIDTH_LARGE_PX = 256;
export const TRAY_POPOVER_HEIGHT_PX = 294;
export const TRAY_ROW_HEIGHT_PX = 28;

const HANGUL_CHOSEONG = [
  'ㄱ', 'ㄲ', 'ㄴ', 'ㄷ', 'ㄸ', 'ㄹ', 'ㅁ', 'ㅂ', 'ㅃ', 'ㅅ',
  'ㅆ', 'ㅇ', 'ㅈ', 'ㅉ', 'ㅊ', 'ㅋ', 'ㅌ', 'ㅍ', 'ㅎ',
];

/**
 * F2 빠른 캡처 설정(`capture.quickMode`)에 맞는 2×2 동작 타일 4칸을 돌려준다.
 * 아이콘 이름은 icons.js 기준('region'·'window'·'monitor'·'record').
 * @param {'screen' | 'active' | 'pick' | string} [quickMode='screen']
 */
export function resolveTrayTiles(quickMode = 'screen') {
  const { id, icon, labelKey, action, slotId } = resolveQuickTile(quickMode);
  return [
    { id: 'region', icon: 'region', labelKey: 'tray.tile.region', action: 'capture.region', slotId: 'region' },
    { id, icon, labelKey, action, slotId },
    { id: 'active', icon: 'window', labelKey: 'tray.tile.active', action: 'capture.active', slotId: 'active' },
    { id: 'record', icon: 'record', labelKey: 'tray.tile.record', action: 'record.toggle', slotId: 'record' },
  ];
}

/**
 * F2 빠른 캡처 설정(`capture.quickMode`)에 맞는 빠른 캡처 1칸을 돌려준다(C02-A 4열 타일 1번 칸용).
 * @param {'screen' | 'active' | 'pick' | string} [quickMode='screen']
 */
export function resolveQuickTile(quickMode = 'screen') {
  if (quickMode === 'pick') {
    return {
      id: 'quick',
      icon: 'window',
      labelKey: 'tray.tile.windowPick',
      shortLabelKey: 'tray.tile.windowPickShort',
      action: 'capture.window',
      slotId: 'window',
    };
  }
  if (quickMode === 'active') {
    return {
      id: 'quick',
      icon: 'window',
      labelKey: 'tray.tile.active',
      shortLabelKey: 'tray.tile.activeShort',
      action: 'capture.window',
      slotId: 'window',
    };
  }
  return {
    id: 'quick',
    icon: 'monitor',
    labelKey: 'tray.tile.full',
    shortLabelKey: 'tray.tile.fullShort',
    action: 'capture.window',
    slotId: 'window',
  };
}

/**
 * 좁은 4열·3열 타일 안에서 사용자 지정 3키 이상 단축키가 넘치지 않게 간결 표기한다.
 * 기본 키(`F1`, `Ctrl+F1`, `Alt+2`, `⌥2` 등)는 그대로 유지한다.
 * @param {string} combo
 * @param {'windows' | 'macos'} [platform='windows']
 * @param {number} [maxChars=8]
 */
export function compactTrayShortcut(combo, platform = 'windows', maxChars = 8) {
  const raw = String(combo ?? '').trim();
  if (!raw || raw.length <= maxChars || platform === 'macos') return raw;
  const parts = raw.split('+').map((p) => p.trim()).filter(Boolean);
  if (parts.length <= 2) return raw;
  const shortMod = { Ctrl: 'C', Control: 'C', Alt: 'A', Shift: 'S', Meta: 'W', Win: 'W', Super: 'W' };
  return parts
    .map((p, idx) => (idx < parts.length - 1 ? (shortMod[p] ?? p.slice(0, 1)) : p))
    .join('+');
}

/** 트레이 [캡처 더 보기] 펼침 목록 — id = 전역 단축키 칸 = `capture.<id>` 액션. */
export const EXTRA_CAPTURE_ACTIONS = [
  { id: 'desktop', icon: 'monitor' },
  { id: 'pickWindow', icon: 'window' },
  { id: 'fixed', icon: 'crop' },
  { id: 'freehand', icon: 'pen-tool' },
  { id: 'scroll', icon: 'chevron-down' },
  { id: 'repeat', icon: 'refresh-cw' },
  { id: 'delay', icon: 'delay' },
];

export const TRAY_TILES = resolveTrayTiles('screen');

/**
 * 녹화 경과 시간(ms)을 MM:SS 문자열로 바꾼다.
 * @param {number | undefined | null} ms
 * @returns {string}
 */
export function formatElapsed(ms) {
  const totalSec = Math.max(0, Math.floor((ms || 0) / 1000));
  const m = String(Math.floor(totalSec / 60)).padStart(2, '0');
  const s = String(totalSec % 60).padStart(2, '0');
  return `${m}:${s}`;
}

/**
 * 트레이 팝오버 상단 한 줄 상태를 우선순위에 따라 결정한다.
 * 우선순위: 녹화 중 > 권한 빠짐(macOS) > 단축키 꺼짐 > 키 겹침 > 준비됨.
 * @param {any} state
 * @returns {{
 *   kind: 'recording' | 'permission' | 'paused' | 'conflict' | 'ready',
 *   tone: 'danger' | 'attn' | 'off' | 'ok',
 *   clickable: boolean,
 *   action?: 'firstRun.open' | 'settings.open',
 *   elapsedMs?: number,
 *   count?: number,
 * }}
 */
export function resolveTrayStatus(state) {
  if (state?.recording?.active) {
    return {
      kind: 'recording',
      tone: 'danger',
      clickable: false,
      elapsedMs: state.recording.elapsedMs ?? 0,
    };
  }
  const perms = state?.permissions;
  if (state?.platform === 'macos' && perms && (!perms.screen || !perms.accessibility)) {
    return {
      kind: 'permission',
      tone: 'attn',
      clickable: true,
      action: 'firstRun.open',
    };
  }
  if (state?.hotkeysEnabled === false) {
    return {
      kind: 'paused',
      tone: 'off',
      clickable: false,
    };
  }
  const count = state?.conflicts?.count ?? 0;
  if (count > 0) {
    return {
      kind: 'conflict',
      tone: 'attn',
      clickable: true,
      action: 'settings.open',
      count,
    };
  }
  return {
    kind: 'ready',
    tone: 'ok',
    clickable: false,
  };
}

const TRAY_UPDATE_LINE_STATUSES = new Set(['available', 'downloading', 'verifying', 'ready', 'applying', 'error']);

/**
 * 트레이 팝오버 맨 위 "새 버전" 줄을 결정한다.
 * 업데이트 스냅샷만 본다 — 자동 팝업이 억제·보류·미루기 중이어도 후보가 있으면 늘 보인다.
 * @param {any} snapshot 업데이트 상태 봉투에서 꺼낸 스냅샷(`extractUpdateEnvelope(...).snapshot`)
 * @returns {{ version: string, status: string } | null}  version이 빈 문자열이면 판을 모르는 Store 후보
 */
export function resolveTrayUpdateLine(snapshot) {
  if (!snapshot || typeof snapshot !== 'object') return null;
  const status = typeof snapshot.status === 'string' ? snapshot.status : '';
  if (!TRAY_UPDATE_LINE_STATUSES.has(status)) return null;
  const raw = typeof snapshot.nextVersion === 'string' ? snapshot.nextVersion.trim() : '';
  const version = raw.replace(/^[vV]/, '').trim();
  if (/\d/.test(version)) return { version, status };
  // Store는 대상 판을 알려 주지 않을 수 있다(`—`). 후보는 있으니 판 없이 보인다.
  if (snapshot.channel === 'win-store') return { version: '', status };
  return null;
}

/**
 * 한글 완성형 음절의 초성을 반환한다. 완성형 음절이 아니면 null.
 * @param {string} ch
 * @returns {string | null}
 */
export function getHangulChoseong(ch) {
  if (!ch) return null;
  const code = ch.codePointAt(0) ?? 0;
  if (code < 0xac00 || code > 0xd7a3) return null;
  const idx = Math.floor((code - 0xac00) / (21 * 28));
  return HANGUL_CHOSEONG[idx] ?? null;
}

/**
 * 레이블에서 첫 글자(선행 공백 제거)를 소문자로 꺼낸다.
 * @param {string} text
 * @returns {string}
 */
export function getInitialChar(text) {
  const trimmed = String(text ?? '').trimStart();
  if (!trimmed) return '';
  return Array.from(trimmed)[0].toLowerCase();
}

/**
 * 첫 글자(영어 대소문자 무시 · 한글 음절 또는 초성 자모) 일치 항목을 현재 위치 다음부터 순환 탐색한다.
 * @param {{ label: string, disabled?: boolean }[]} items
 * @param {number} currentIndex
 * @param {string} key
 * @returns {number}
 */
export function findTypeaheadIndex(items, currentIndex, key) {
  if (!Array.isArray(items) || items.length === 0) return -1;
  const q = String(key ?? '').trim().toLowerCase();
  if (!q || Array.from(q).length !== 1) return -1;

  const isChoseongQuery = HANGUL_CHOSEONG.includes(q);
  const start = currentIndex >= 0 && currentIndex < items.length ? currentIndex + 1 : 0;

  for (let offset = 0; offset < items.length; offset += 1) {
    const idx = (start + offset) % items.length;
    const item = items[idx];
    if (!item || item.disabled) continue;
    const first = getInitialChar(item.label);
    if (!first) continue;
    if (first === q) return idx;
    if (isChoseongQuery && getHangulChoseong(first) === q) return idx;
  }
  return -1;
}

/**
 * 활성 항목 인덱스를 주어진 방향으로 순환 이동한다.
 * @param {{ label: string, disabled?: boolean }[]} items
 * @param {number} currentIndex
 * @param {1 | -1} delta
 * @returns {number}
 */
function stepEnabledIndex(items, currentIndex, delta) {
  if (!Array.isArray(items) || items.length === 0) return -1;
  const start = currentIndex < 0
    ? (delta > 0 ? 0 : items.length - 1)
    : (currentIndex + delta + items.length) % items.length;

  for (let offset = 0; offset < items.length; offset += 1) {
    const idx = (start + offset * delta + items.length * 2) % items.length;
    if (items[idx] && !items[idx].disabled) return idx;
  }
  return -1;
}

/** 두벌식 자판: 물리 키(`KeyboardEvent.code`) → 초성 자모(Shift면 된소리). */
const DUBEOLSIK_CHOSEONG = {
  KeyR: ['ㄱ', 'ㄲ'], KeyS: ['ㄴ', 'ㄴ'], KeyE: ['ㄷ', 'ㄸ'], KeyF: ['ㄹ', 'ㄹ'], KeyA: ['ㅁ', 'ㅁ'],
  KeyQ: ['ㅂ', 'ㅃ'], KeyT: ['ㅅ', 'ㅆ'], KeyD: ['ㅇ', 'ㅇ'], KeyW: ['ㅈ', 'ㅉ'], KeyC: ['ㅊ', 'ㅊ'],
  KeyZ: ['ㅋ', 'ㅋ'], KeyX: ['ㅌ', 'ㅌ'], KeyV: ['ㅍ', 'ㅍ'], KeyG: ['ㅎ', 'ㅎ'],
};

/** @param {{ code?: string, shiftKey?: boolean }} event */
function physicalChoseongOf(event) {
  const pair = /** @type {Record<string, string[]>} */ (DUBEOLSIK_CHOSEONG)[event.code ?? ''];
  return pair ? pair[event.shiftKey ? 1 : 0] : null;
}

/** @param {{ key?: string, isComposing?: boolean }} event */
function isImeKey(event) {
  return event?.isComposing || event?.key === 'Process' || event?.key === 'Unidentified';
}

/**
 * 입력기가 자음의 글자 값을 주지 않아도 물리 키로 두벌식 초성을 찾는다.
 * @param {{ key?: string, code?: string, isComposing?: boolean, shiftKey?: boolean }} event
 * @returns {string | null}
 */
export function imeChoseongOf(event) {
  return isImeKey(event) ? physicalChoseongOf(event) : null;
}

/**
 * 메뉴 키보드 이벤트에 대한 동작(↑↓·←→·Home·End·Enter·Esc·첫 글자 이동·하위 뷰 뒤로)을 계산한다.
 * @param {{ key?: string, code?: string, isComposing?: boolean, shiftKey?: boolean, ctrlKey?: boolean, metaKey?: boolean, altKey?: boolean }} event
 * @param {{ label: string, disabled?: boolean }[]} items
 * @param {number} currentIndex
 * @param {{ inSubView?: boolean }} [opts]
 * @returns {{ type: 'close' } | { type: 'back' } | { type: 'settings' } | { type: 'focus', index: number } | { type: 'activate', index: number } | { type: 'noop' }}
 */
export function resolveMenuKeyAction(event, items, currentIndex, opts = {}) {
  if (!event) {
    return { type: 'noop' };
  }
  const key = event.key ?? '';
  const code = event.code ?? '';
  if (!event.altKey && !event.shiftKey && (event.ctrlKey || event.metaKey) && (code === 'Comma' || key === ',')) {
    return { type: 'settings' };
  }
  if (event.ctrlKey || event.metaKey || event.altKey) {
    return { type: 'noop' };
  }
  if (key === 'Escape' || (code === 'Escape' && isImeKey(event))) {
    return opts?.inSubView ? { type: 'back' } : { type: 'close' };
  }
  if (opts?.inSubView && (key === 'ArrowLeft' || code === 'ArrowLeft')) {
    return { type: 'back' };
  }
  if (!Array.isArray(items) || items.length === 0) {
    return { type: 'noop' };
  }
  // 입력기가 조합을 끝내는 Enter를 Process로 보내도 현재 메뉴 항목을 실행한다.
  const physicalEnter = code === 'Enter' || code === 'NumpadEnter';
  const isEnter = key === 'Enter' || (physicalEnter && isImeKey(event));
  if (isEnter || (key === ' ' && !event.isComposing)) {
    const item = items[currentIndex];
    return item && !item.disabled ? { type: 'activate', index: currentIndex } : { type: 'noop' };
  }
  if (key === 'ArrowDown' || code === 'ArrowDown' || key === 'ArrowRight' || code === 'ArrowRight') {
    const idx = stepEnabledIndex(items, currentIndex, 1);
    return idx >= 0 ? { type: 'focus', index: idx } : { type: 'noop' };
  }
  if (key === 'ArrowUp' || code === 'ArrowUp' || key === 'ArrowLeft' || code === 'ArrowLeft') {
    const idx = stepEnabledIndex(items, currentIndex, -1);
    return idx >= 0 ? { type: 'focus', index: idx } : { type: 'noop' };
  }
  if (key === 'Home' || code === 'Home') {
    const idx = items.findIndex((it) => it && !it.disabled);
    return idx >= 0 ? { type: 'focus', index: idx } : { type: 'noop' };
  }
  if (key === 'End' || code === 'End') {
    for (let i = items.length - 1; i >= 0; i -= 1) {
      if (items[i] && !items[i].disabled) return { type: 'focus', index: i };
    }
    return { type: 'noop' };
  }
  const latin = /^[a-z]$/i.test(key);
  if (latin) {
    const idx = findTypeaheadIndex(items, currentIndex, key);
    if (idx >= 0) return { type: 'focus', index: idx };
  }
  // 영문 첫 글자가 없거나 입력기가 글자를 가렸으면 같은 물리 키의 초성으로 찾는다.
  const jamo = latin ? physicalChoseongOf(event) : imeChoseongOf(event);
  if (jamo) {
    const idx = findTypeaheadIndex(items, currentIndex, jamo);
    return idx >= 0 ? { type: 'focus', index: idx } : { type: 'noop' };
  }
  if (latin || event.isComposing) return { type: 'noop' };
  if (Array.from(key).length === 1 && !/\s/.test(key)) {
    const idx = findTypeaheadIndex(items, currentIndex, key);
    return idx >= 0 ? { type: 'focus', index: idx } : { type: 'noop' };
  }
  return { type: 'noop' };
}

/**
 * 영구 팝오버 창(`trigger` 없음)에서는 `Escape`로 창을 숨겨도 DOM을 언마운트하지 않는다.
 * @param {{ hasTrigger: boolean, open: boolean }} params
 * @returns {{ open: boolean, notifyOpenChange: boolean, shouldResetFocus: boolean }}
 */
export function resolvePopoverEscape({ hasTrigger, open }) {
  if (!hasTrigger) {
    return { open, notifyOpenChange: false, shouldResetFocus: true };
  }
  return { open: false, notifyOpenChange: true, shouldResetFocus: false };
}

/**
 * 팝오버 메뉴 바깥에 초점이 있으면 메뉴 컨테이너로 초점을 되돌린다.
 * `reset`(창이 다시 보일 때)이면 지난번에 누른 항목에 남은 초점도 컨테이너로 되돌린다 —
 * 그러지 않으면 다시 연 메뉴에서 ↓가 첫 항목이 아니라 지난 항목의 다음('끝내기')으로 간다(2026-11-29 Windows W36).
 * @param {{ contains: (node: any) => boolean, focus: (opts?: { preventScroll?: boolean }) => void } | null | undefined} menuEl
 * @param {any} activeElement
 * @param {{ reset?: boolean }} [opts]
 * @returns {boolean}
 */
export function pullPopoverMenuFocus(menuEl, activeElement, opts = {}) {
  if (!menuEl || activeElement === menuEl) return false;
  if (!opts.reset && menuEl.contains(activeElement)) return false;
  menuEl.focus({ preventScroll: true });
  return true;
}
