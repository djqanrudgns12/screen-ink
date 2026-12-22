// 내 단축키 PDF(Swiss Editorial Pro) 순수 레이아웃 모델 — 두 OS·두 언어 동일 구조, 묶음 비분할 2쪽 넘침 지원
import defaults from '../../../../../docs/shortcuts/defaults-v1.json' with { type: 'json' };
import { normalizeLang, normalizeOs, translate } from '../i18n/core.js';
import { hasGlobalFKeys } from '../models/fkeyVerify.js';
import { SLOT_I18N_KEYS } from '../models/shortcutLabels.js';
import { localDateStamp } from './dateStamp.js';

export { localDateStamp };

export const PAGE_SIZES = {
  A4: { name: 'A4', width: 841.89, height: 595.28 },
  LETTER: { name: 'LETTER', width: 792, height: 612 },
};

/** PDF 전용 단순·통일 라벨 매핑(없으면 앱 공용 SLOT_I18N_KEYS로 폴백). */
const PDF_SLOT_I18N_KEYS = {
  region: 'pdf.slot.region',
  window: 'pdf.slot.window',
  record: 'pdf.slot.record',
  draw: 'pdf.slot.draw',
  zoom: 'pdf.slot.zoom',
  timer: 'pdf.slot.timer',
  board: 'pdf.slot.board',
  last: 'pdf.slot.last',
  active: 'pdf.slot.active',
  delay: 'pdf.slot.delay',
  restore: 'pdf.slot.restore',
  pause: 'pdf.slot.pause',
  clipboardVault: 'pdf.slot.clipboardVault',
  pin: 'pdf.slot.pin',
  topmost: 'pdf.slot.topmost',
  pinToggle: 'pdf.slot.pinToggle',
  'c-copy': 'pdf.slot.cCopy',
  'c-pin': 'pdf.slot.cPin',
  'c-save': 'pdf.slot.cSave',
  'c-saveAs': 'pdf.slot.cSaveAs',
  'c-quick': 'pdf.slot.cQuick',
  'c-full': 'pdf.slot.cFull',
  'c-cancel': 'pdf.slot.cCancel',
  'c-detect': 'pdf.slot.cDetect',
  'd-line': 'pdf.slot.dLine',
  'd-rect': 'pdf.slot.dRect',
  'd-ellipse': 'pdf.slot.dEllipse',
  'd-arrow': 'pdf.slot.dArrow',
  'd-mosaic': 'pdf.slot.dMosaic',
  'd-element': 'pdf.slot.dElement',
  'd-text': 'pdf.slot.dText',
  'd-select': 'pdf.slot.dSelect',
  'd-board-picker': 'pdf.slot.dBoardPicker',
  'd-spot': 'pdf.slot.dSpot',
  'd-exit': 'pdf.slot.dExit',
  'd-restore': 'pdf.slot.dRestore',
  'z-exit': 'pdf.slot.zExit',
};

const DRAW_COLOR_DEFS = [
  { id: 'd-red', key: 'pdf.color.red', hex: '#E5484D' },
  { id: 'd-yellow', key: 'pdf.color.yellow', hex: '#F2B705' },
  { id: 'd-green', key: 'pdf.color.green', hex: '#2BA36B' },
  { id: 'd-orange', key: 'pdf.color.orange', hex: '#F97316' },
  { id: 'd-blue', key: 'pdf.color.blue', hex: '#2F6FED' },
  { id: 'd-lime', key: 'pdf.color.lime', hex: '#84CC16' },
  { id: 'd-color-white', key: 'pdf.color.white', hex: '#FFFFFF', hasBorder: true },
  { id: 'd-color-black', key: 'pdf.color.black', hex: '#18181B' },
];

const DRAW_SHAPE_DEFS = [
  { id: 'd-line', shapeIcon: 'line' },
  { id: 'd-rect', shapeIcon: 'rect' },
  { id: 'd-ellipse', shapeIcon: 'circle' },
  { id: 'd-arrow', shapeIcon: 'arrow' },
  { id: 'd-mosaic', shapeIcon: 'mosaic' },
  { id: 'd-element', shapeIcon: 'element' },
];

const STANDARD_RAIL_IDS = [
  'region',
  'window',
  'record',
  'last',
  'active',
  'delay',
  'draw',
  'zoom',
  'timer',
  'board',
  'restore',
  'clipboardVault',
  'pin',
  'topmost',
  'pinToggle',
  'pause',
];

const STANDARD_CAPTURE_IDS = [
  'c-copy',
  'c-pin',
  'c-save',
  'c-saveAs',
  'c-quick',
  'c-full',
  'c-cancel',
  'c-detect',
  'c-last',
  'c-prev',
  'c-next',
  'c-cursor',
  'c-color',
];

const STANDARD_DRAW_IDS = [
  ...DRAW_COLOR_DEFS.map((c) => c.id),
  ...DRAW_SHAPE_DEFS.map((s) => s.id),
  'd-pen',
  'd-marker',
  'd-eraser',
  'd-clear',
  'd-undo',
  'd-redo',
  'd-white',
  'd-black',
  'd-text',
  'd-select',
  'd-copy',
  'd-save',
  'd-board-picker',
  'd-spot',
  'd-check',
  'd-number',
  'd-exit',
  'd-style',
  'd-toolbar',
  'd-zin',
  'd-zout',
  'd-wup',
  'd-wdown',
  'd-restore',
  'd-center',
  'd-help',
];

const STANDARD_USED_IDS = new Set([
  ...STANDARD_RAIL_IDS,
  ...STANDARD_CAPTURE_IDS,
  ...STANDARD_DRAW_IDS,
  'z-exit',
]);

/** 기본 키는 비어 있지만 사용자가 키를 줄 수 있는 캡처 방식 — 2쪽 대신 01 캡처·녹화 칸에 바로 이어 붙인다. */
const OPTIONAL_CAPTURE_IDS = ['desktop', 'pickWindow', 'fixed', 'freehand', 'scroll', 'repeat'];

const MAC_KEY_MAP = {
  ctrl: '⌃',
  control: '⌃',
  option: '⌥',
  alt: '⌥',
  shift: '⇧',
  cmd: '⌘',
  command: '⌘',
  meta: '⌘',
  up: '↑',
  arrowup: '↑',
  down: '↓',
  arrowdown: '↓',
  left: '←',
  arrowleft: '←',
  right: '→',
  arrowright: '→',
  enter: '↩',
  return: '↩',
  tab: '⇥',
  backspace: '⌫',
  delete: '⌫',
  esc: 'Esc',
  escape: 'Esc',
  space: 'Space',
};

const WIN_KEY_MAP = {
  ctrl: 'Ctrl',
  control: 'Ctrl',
  alt: 'Alt',
  option: 'Alt',
  shift: 'Shift',
  win: 'Win',
  meta: 'Win',
  super: 'Win',
  cmd: 'Ctrl',
  command: 'Ctrl',
  up: '↑',
  arrowup: '↑',
  down: '↓',
  arrowdown: '↓',
  left: '←',
  arrowleft: '←',
  right: '→',
  arrowright: '→',
  enter: 'Enter',
  return: 'Enter',
  tab: 'Tab',
  backspace: 'Backspace',
  delete: 'Del',
  esc: 'Esc',
  escape: 'Esc',
  space: 'Space',
};

/**
 * 미국 지역 여부 판별 (영어 + 미국 지역이면 Letter 용지 사용).
 * @param {string | undefined} region
 */
export function isUsRegion(region) {
  if (!region) return false;
  const s = String(region).trim().toUpperCase();
  return s === 'US' || s === 'USA' || s.endsWith('-US') || s.endsWith('_US');
}

function normalizeComboForCompare(combo, osKey) {
  if (!combo) return '';
  return String(combo)
    .split('+')
    .map((part) => {
      const low = part.trim().toLowerCase();
      if (low === 'control' || low === 'ctrl') return 'ctrl';
      if (low === 'option' || low === 'alt') return osKey === 'mac' ? 'option' : 'alt';
      if (low === 'command' || low === 'cmd' || low === 'meta') return osKey === 'mac' ? 'cmd' : 'win';
      if (low === 'escape' || low === 'esc') return 'esc';
      if (low === 'return' || low === 'enter') return 'enter';
      if (low === 'spacebar' || low === 'space') return 'space';
      return low;
    })
    .filter(Boolean)
    .sort()
    .join('+');
}

/**
 * 슬롯 값이 defaults-v1.json과 다른지 판별한다.
 * @param {{ id?: string, combo?: string, modified?: boolean }} row
 * @param {'mac' | 'win'} osKey
 */
export function isShortcutModified(row, osKey) {
  if (typeof row?.modified === 'boolean') return row.modified;
  const def = defaults.slots?.[row?.id]?.[osKey];
  if (typeof def !== 'string' || !row?.combo) return false;
  return normalizeComboForCompare(row.combo, osKey) !== normalizeComboForCompare(def, osKey);
}

/**
 * 단축키 문자열을 OS별 키캡 토큰 배열로 변환한다.
 * @param {string} combo
 * @param {'mac' | 'win'} osKey
 * @returns {string[]}
 */
export function comboToTokens(combo, osKey) {
  if (!combo) return [];
  const table = osKey === 'mac' ? MAC_KEY_MAP : WIN_KEY_MAP;
  return String(combo)
    .split('+')
    .map((raw) => {
      const trimmed = raw.trim();
      if (!trimmed) return '';
      const mapped = table[trimmed.toLowerCase()];
      if (mapped) return mapped;
      return trimmed.length === 1 ? trimmed.toUpperCase() : trimmed;
    })
    .filter(Boolean);
}

function pdfSlotLabel(row, lang, osKey) {
  const pdfKey = PDF_SLOT_I18N_KEYS[row.id];
  if (pdfKey) return translate(lang, pdfKey, undefined, osKey);
  const appKey = SLOT_I18N_KEYS[row.id];
  if (appKey) return translate(lang, appKey, undefined, osKey);
  return row.label || row.id;
}

function slotPart(row, lang, osKey) {
  const tokens = comboToTokens(row.combo, osKey);
  return {
    id: row.id,
    label: pdfSlotLabel(row, lang, osKey),
    tokens,
    modified: isShortcutModified(row, osKey),
    mute: false,
  };
}

function buildSingleSlotRow(id, tier, byId, lang, osKey) {
  const s = byId.get(id);
  if (!s) return null;
  const p = slotPart(s, lang, osKey);
  return {
    id: s.id,
    tier,
    label: p.label,
    groups: [p],
    separator: '/',
    modified: p.modified,
    tokens: p.tokens,
  };
}

function compactPairParts(a, b) {
  if (
    a.tokens.length === 2 &&
    b.tokens.length === 2 &&
    a.tokens[0] === b.tokens[0] &&
    !a.mute &&
    !b.mute &&
    a.modified === b.modified
  ) {
    return [
      {
        id: `${a.id}+${b.id}`,
        tokens: [a.tokens[0], a.tokens[1], b.tokens[1]],
        modified: a.modified,
        mute: false,
      },
    ];
  }
  return [a, b];
}

function buildSlotPairRow(label, ids, tier, separator, byId, lang, osKey, compactSameMod = false) {
  const parts = [];
  for (const id of ids) {
    const s = byId.get(id);
    if (s) parts.push(slotPart(s, lang, osKey));
  }
  if (parts.length === 0) return null;
  const groups = compactSameMod && parts.length === 2 ? compactPairParts(parts[0], parts[1]) : parts;
  return {
    id: ids.join('+'),
    tier,
    label,
    groups,
    separator,
    modified: parts.some((p) => p.modified),
    tokens: groups.flatMap((g) => g.tokens),
  };
}

function buildStaticRow(id, label, groups, tier = 'std', separator = '/') {
  const normalizedGroups = groups.map((g) => ({
    tokens: g.tokens ?? [],
    modified: Boolean(g.modified),
    mute: Boolean(g.mute),
    prefix: g.prefix || '',
  }));
  return {
    id,
    tier,
    label,
    groups: normalizedGroups,
    separator,
    modified: normalizedGroups.some((g) => g.modified),
    tokens: normalizedGroups.flatMap((g) => g.tokens),
  };
}

/**
 * 묶음 머리말의 키 범위 표기(`F1 – F3`, `Ctrl + 1–4`)를 그 OS의 실제 단축키에서 만든다.
 * 보조 키가 모두 같고 끝 키가 빈틈없이 이어진 숫자(1–4)나 F키(F1–F3)일 때만 쓴다.
 * 하나라도 어긋나면(예: Windows 기본 `F1 · Ctrl+F1 · F3`) 틀린 안내가 되므로 비운다.
 * @param {string[]} ids
 */
function keyRangeFormula(ids, byId, osKey) {
  const combos = ids.filter((id) => byId.has(id)).map((id) => comboToTokens(byId.get(id).combo, osKey));
  if (combos.length < 2 || combos[0].length === 0) return '';
  const mods = combos[0].slice(0, -1);
  if (!combos.every((t) => t.length === mods.length + 1 && mods.every((m, i) => t[i] === m))) return '';
  const lasts = combos.map((t) => t.at(-1));
  const isFKey = lasts.every((k) => /^F[1-9][0-9]?$/.test(k));
  if (!isFKey && !lasts.every((k) => /^[0-9]$/.test(k))) return '';
  const nums = lasts.map((k) => Number(isFKey ? k.slice(1) : k)).sort((a, b) => a - b);
  if (!nums.every((d, i) => i === 0 || d === nums[i - 1] + 1)) return '';
  const prefix = isFKey ? 'F' : '';
  const range = `${prefix}${nums[0]}–${prefix}${nums.at(-1)}`;
  if (mods.length > 0) return `${mods.join(' + ')} + ${range}`;
  return `${prefix}${nums[0]} – ${prefix}${nums.at(-1)}`;
}

function estimateExtraSectionHeight(sec) {
  return 22 + (sec.rows?.length ?? 0) * 18 + 10;
}

function paginateExtraColumns(sections, availableHeight) {
  const cols = [[], [], []];
  const heights = [0, 0, 0];
  for (const sec of sections) {
    const h = estimateExtraSectionHeight(sec);
    let minIdx = 0;
    if (heights[1] < heights[minIdx]) minIdx = 1;
    if (heights[2] < heights[minIdx]) minIdx = 2;
    cols[minIdx].push(sec);
    heights[minIdx] += h;
  }
  // 단일 페이지에 3열 균등 배치 (추가 묶음은 묶음 중간 분할 금지)
  const pages = [];
  const curCols = [[], [], []];
  let hasOverflow = false;
  for (let c = 0; c < 3; c += 1) {
    let used = 0;
    for (const sec of cols[c]) {
      const h = estimateExtraSectionHeight(sec);
      if (curCols[c].length > 0 && used + h > availableHeight) {
        hasOverflow = true;
        break;
      }
      curCols[c].push(sec);
      used += h;
    }
  }
  if (!hasOverflow) {
    pages.push(cols);
    return pages;
  }
  // 넘치면 묶음 단위로 2번째 추가 쪽으로 분배
  const overflowCols = [[], [], []];
  const baseCols = [[], [], []];
  for (let c = 0; c < 3; c += 1) {
    let used = 0;
    for (const sec of cols[c]) {
      const h = estimateExtraSectionHeight(sec);
      if (baseCols[c].length > 0 && used + h > availableHeight) {
        overflowCols[c].push(sec);
      } else {
        baseCols[c].push(sec);
        used += h;
      }
    }
  }
  pages.push(baseCols);
  if (overflowCols.some((c) => c.length > 0)) {
    pages.push(overflowCols);
  }
  return pages;
}

function formatCheatKeyText(byId, osKey) {
  const row = byId.get('d-help');
  if (row) {
    const toks = comboToTokens(row.combo, osKey);
    if (toks.length > 0) {
      return osKey === 'mac' ? toks.join('') : toks.join('+');
    }
  }
  return osKey === 'mac' ? '⇧/' : 'Shift+/';
}

/**
 * `InkState.shortcuts`에서 Swiss Editorial Pro (시안 B+) PDF 레이아웃 모델을 만든다.
 * @param {{
 *   shortcuts?: Array<{ id: string, scope?: string, group?: string, label?: string, combo?: string, modified?: boolean, windowsOnly?: boolean, later?: boolean }>,
 *   lang?: string,
 *   os?: string,
 *   date?: string,
 *   version?: string,
 *   region?: string,
 *   fkeyStandardConfirmed?: boolean,
 * }} [options]
 */
export function buildShortcutSheetModel({
  shortcuts = [],
  lang = 'ko',
  os = 'windows',
  date,
  version = '2.1.10',
  region,
  fkeyStandardConfirmed = false,
} = {}) {
  const l = normalizeLang(lang);
  const osKey = normalizeOs(os);
  const isMac = osKey === 'mac';
  const tr = (key, params) => translate(l, key, params, osKey);

  const dateStr = date || localDateStamp();
  const verRaw = String(version || '2.1.10').trim();
  const verStr = verRaw.startsWith('v') ? verRaw : `v${verRaw}`;
  const osLabel = tr(isMac ? 'pdf.os.mac' : 'pdf.os.win');
  const useLetter = l === 'en' && isUsRegion(region);
  const pageSize = useLetter ? PAGE_SIZES.LETTER : PAGE_SIZES.A4;

  const modCtrl = isMac ? '⌘' : 'Ctrl';
  const modAlt = isMac ? '⌥' : 'Alt';
  const modShift = isMac ? '⇧' : 'Shift';
  const modMode = isMac ? '⌃' : 'Ctrl';
  const modTab = isMac ? '⇥' : 'Tab';

  const dragTok = tr('pdf.key.drag');
  const wheelTok = tr('pdf.key.wheel');
  const arrowsTok = tr('pdf.key.arrows');
  const holdTimeTok = tr('pdf.key.holdTime');
  const leftClickTok = tr('pdf.key.leftClick');
  const rightClickTok = tr('pdf.key.rightClick');
  const cornerDragTok = tr('pdf.key.cornerDrag');
  const orSep = tr('pdf.or');

  // 비운 칸과 macOS 비지원(windowsOnly) 슬롯 제거
  const active = (shortcuts || []).filter((s) => {
    if (!s || !s.combo || !String(s.combo).trim()) return false;
    if (isMac && (s.windowsOnly || defaults.slots?.[s.id]?.mac === null)) return false;
    return true;
  });
  const byId = new Map(active.map((s) => [s.id, s]));
  // 절 머리말·소제목의 키도 실제 단축키를 따른다(맞춤 키를 쓰면 기본 키가 찍히던 결함). 키가 비어 있으면 뺀다.
  const slotKey = (id) => {
    const s = byId.get(id);
    return s ? comboToTokens(s.combo, osKey).join('+') : '';
  };
  const slotKeys = (...ids) => ids.map(slotKey).filter(Boolean).join(' · ');
  const withSlotKey = (title, id) => {
    const k = slotKey(id);
    return k ? `${title} (${k})` : title;
  };

  // ── 좌측 핵심 기둥 (01~03) ──
  const rail01 = {
    num: '01',
    id: 'rail-capture',
    icon: 'capture',
    title: tr('pdf.sec.01'),
    formula: keyRangeFormula(['region', 'window', 'record'], byId, osKey),
    rows: [
      buildSingleSlotRow('region', 'star', byId, l, osKey),
      buildSingleSlotRow('window', 'star', byId, l, osKey),
      buildSingleSlotRow('record', 'std', byId, l, osKey),
      ...OPTIONAL_CAPTURE_IDS.map((id) => buildSingleSlotRow(id, 'std', byId, l, osKey)),
    ].filter(Boolean),
    minorChips: ['last', 'active', 'delay']
      .map((id) => buildSingleSlotRow(id, 'minor', byId, l, osKey))
      .filter(Boolean),
  };

  const rail02 = {
    num: '02',
    id: 'rail-tools',
    icon: 'tools',
    title: tr('pdf.sec.02'),
    formula: keyRangeFormula(['draw', 'zoom', 'timer', 'board'], byId, osKey),
    rows: [
      buildSingleSlotRow('draw', 'star', byId, l, osKey),
      buildSingleSlotRow('zoom', 'star', byId, l, osKey),
      buildSingleSlotRow('timer', 'std', byId, l, osKey),
      buildSingleSlotRow('board', 'std', byId, l, osKey),
    ].filter(Boolean),
    minorChips: ['restore']
      .map((id) => buildSingleSlotRow(id, 'minor', byId, l, osKey))
      .filter(Boolean),
  };

  const rail03 = {
    num: '03',
    id: 'rail-window',
    icon: 'window',
    title: tr('pdf.sec.03'),
    formula: keyRangeFormula(['clipboardVault', 'pin', 'topmost', 'pinToggle'], byId, osKey),
    rows: [
      buildSingleSlotRow('clipboardVault', 'star', byId, l, osKey),
      buildSingleSlotRow('pin', 'star', byId, l, osKey),
      buildSingleSlotRow('topmost', 'std', byId, l, osKey),
      buildSingleSlotRow('pinToggle', 'std', byId, l, osKey),
    ].filter(Boolean),
    minorChips: ['pause']
      .map((id) => buildSingleSlotRow(id, 'minor', byId, l, osKey))
      .filter(Boolean),
  };

  const railSections = [rail01, rail02, rail03].filter(
    (s) => s.rows.length > 0 || s.minorChips.length > 0,
  );

  // 호환용 hero 리스트(핵심 6개 + 주요 전역 키)
  const hero = [...rail01.rows, ...rail02.rows, ...rail03.rows].map((r) => ({
    id: r.id,
    title: r.label,
    tokens: r.tokens,
    modified: r.modified,
    tier: r.tier,
  }));

  // ── 우측 3×2 매트릭스 (04~09) ──
  // 04 캡처 화면
  const capLastPrevRow = buildSlotPairRow(
    tr('pdf.row.lastAndPrev'),
    ['c-last', 'c-prev', 'c-next'],
    'minor',
    '·',
    byId,
    l,
    osKey,
  );
  const capCursorColorRow = buildSlotPairRow(
    tr('pdf.row.cursorColor'),
    ['c-cursor', 'c-color'],
    'minor',
    '/',
    byId,
    l,
    osKey,
  );
  const cell04Rows = [
    buildSingleSlotRow('c-copy', 'star', byId, l, osKey),
    buildSingleSlotRow('c-pin', 'star', byId, l, osKey),
    buildSingleSlotRow('c-save', 'star', byId, l, osKey),
    buildSingleSlotRow('c-saveAs', 'std', byId, l, osKey),
    buildSingleSlotRow('c-quick', 'std', byId, l, osKey),
    buildSingleSlotRow('c-full', 'std', byId, l, osKey),
    buildSingleSlotRow('c-cancel', 'std', byId, l, osKey),
    buildSingleSlotRow('c-detect', 'minor', byId, l, osKey),
    capLastPrevRow,
    buildStaticRow('c-wheel-resize', tr('pdf.row.resize'), [{ tokens: [wheelTok], mute: true }], 'minor'),
    buildStaticRow(
      'c-1px',
      tr('pdf.row.pixelMoveGrow'),
      [{ tokens: [arrowsTok], mute: true }, { tokens: [modMode, arrowsTok] }],
      'minor',
      '/',
    ),
    buildStaticRow('c-alt-snap', tr('pdf.row.pauseSnap'), [{ tokens: [modAlt] }], 'minor'),
    capCursorColorRow,
  ].filter(Boolean);

  // 05 그리기 도구 · 편집
  const zParts = ['d-zin', 'd-zout'].map((id) => byId.get(id)).filter(Boolean).map((s) => slotPart(s, l, osKey));
  const wParts = ['d-wup', 'd-wdown'].map((id) => byId.get(id)).filter(Boolean).map((s) => slotPart(s, l, osKey));
  const zwGroups = [];
  if (zParts.length === 2 && zParts[0].tokens.length === 1 && zParts[1].tokens.length === 1 && zParts[0].modified === zParts[1].modified) {
    zwGroups.push({
      tokens: [zParts[0].tokens[0], zParts[1].tokens[0]],
      modified: zParts[0].modified,
      mute: false,
    });
  } else {
    zwGroups.push(...zParts);
  }
  if (wParts.length === 2) {
    zwGroups.push(...compactPairParts(wParts[0], wParts[1]));
  } else {
    zwGroups.push(...wParts);
  }
  const zoomWidthRow =
    zwGroups.length > 0
      ? {
          id: 'd-zin+d-zout+d-wup+d-wdown',
          tier: 'minor',
          label: tr('pdf.row.zoomWidth'),
          groups: zwGroups,
          separator: '/',
          modified: zwGroups.some((g) => g.modified),
          tokens: zwGroups.flatMap((g) => g.tokens),
        }
      : null;

  const cell05Rows = [
    buildSlotPairRow(tr('pdf.row.penMarker'), ['d-pen', 'd-marker'], 'star', '/', byId, l, osKey),
    buildSlotPairRow(tr('pdf.row.eraserClear'), ['d-eraser', 'd-clear'], 'star', '/', byId, l, osKey),
    buildSlotPairRow(tr('pdf.row.undoRedo'), ['d-undo', 'd-redo'], 'star', '/', byId, l, osKey),
    buildSlotPairRow(tr('pdf.row.whiteBlackBoard'), ['d-white', 'd-black'], 'star', '/', byId, l, osKey),
    buildSlotPairRow(tr('pdf.row.textSelect'), ['d-text', 'd-select'], 'std', '/', byId, l, osKey),
    buildSlotPairRow(tr('pdf.row.copySave'), ['d-copy', 'd-save'], 'std', '/', byId, l, osKey),
    buildSingleSlotRow('d-board-picker', 'std', byId, l, osKey),
    buildSingleSlotRow('d-spot', 'std', byId, l, osKey),
    buildSlotPairRow(tr('pdf.row.checkNumber'), ['d-check', 'd-number'], 'std', '/', byId, l, osKey),
    buildSingleSlotRow('d-exit', 'std', byId, l, osKey),
    buildSlotPairRow(tr('pdf.row.styleToolbar'), ['d-style', 'd-toolbar'], 'minor', '/', byId, l, osKey),
    zoomWidthRow,
    buildSingleSlotRow('d-restore', 'minor', byId, l, osKey),
    buildSlotPairRow(tr('pdf.row.centerHelp'), ['d-center', 'd-help'], 'minor', '/', byId, l, osKey),
  ].filter(Boolean);

  // 06 색 · 도형 · 제스처
  const drawColors = DRAW_COLOR_DEFS.map((c) => {
    const s = byId.get(c.id);
    if (!s) return null;
    return {
      id: c.id,
      name: tr(c.key),
      hex: c.hex,
      hasBorder: Boolean(c.hasBorder),
      tokens: comboToTokens(s.combo, osKey),
      modified: isShortcutModified(s, osKey),
    };
  }).filter(Boolean);

  const drawShapes = DRAW_SHAPE_DEFS.map((sh) => {
    const s = byId.get(sh.id);
    if (!s) return null;
    return {
      id: sh.id,
      label: pdfSlotLabel(s, l, osKey),
      shapeIcon: sh.shapeIcon,
      tokens: comboToTokens(s.combo, osKey),
      modified: isShortcutModified(s, osKey),
    };
  }).filter(Boolean);

  const cell06Gestures = [
    buildStaticRow('g-line', tr('pdf.row.dragLine'), [{ tokens: [modShift, dragTok] }], 'star'),
    buildStaticRow('g-rect', tr('pdf.row.dragRect'), [{ tokens: [modCtrl, dragTok] }], 'star'),
    buildStaticRow('g-hold', tr('pdf.row.dragHoldShape'), [{ tokens: [holdTimeTok], mute: true }], 'star'),
    buildStaticRow('g-arrow', tr('pdf.row.dragArrow'), [{ tokens: [modCtrl, modShift, dragTok] }], 'std'),
    buildStaticRow('g-circle', tr('pdf.row.dragCircle'), [{ tokens: [modTab, dragTok] }], 'std'),
    buildStaticRow(
      'g-dash-wheel',
      tr('pdf.row.dragDashWheel'),
      [{ tokens: ['+', modAlt] }, { tokens: [wheelTok], mute: true }],
      'minor',
      '/',
    ),
  ];

  // 07 실시간 확대
  const cell07Rows = [
    buildStaticRow('z-wheel', tr('pdf.row.zoomLevel'), [{ tokens: [wheelTok], mute: true }], 'star'),
    buildStaticRow('z-lclick', tr('pdf.row.zoomClickLock'), [{ tokens: [leftClickTok], mute: true }], 'star'),
    buildStaticRow('z-rclick', tr('pdf.row.zoomRightReturn'), [{ tokens: [rightClickTok], mute: true }], 'star'),
    buildStaticRow('z-scroll', tr('pdf.row.scrollBelow'), [{ tokens: [modShift, wheelTok] }], 'std'),
    buildSingleSlotRow('z-exit', 'std', byId, l, osKey),
  ].filter(Boolean);

  // 08 타이머 · 보관함
  const cell08TimerRows = [
    buildStaticRow('t-space', tr('pdf.row.timerStartPause'), [{ tokens: ['Space'] }], 'star'),
    buildStaticRow('t-tr', tr('pdf.row.timerTimeReset'), [{ tokens: ['T'] }, { tokens: ['R'] }], 'std', '/'),
    buildStaticRow('t-wf11', tr('pdf.row.timerWidgetFull'), [{ tokens: ['W'] }, { tokens: ['F11'] }], 'minor', '/'),
  ];
  const cell08VaultRows = [
    buildStaticRow('v-copy', tr('pdf.row.vaultQuickCopy'), [{ tokens: ['1–8'] }, { tokens: [isMac ? '↩' : 'Enter'] }], 'star', ` ${orSep} `),
    buildStaticRow('v-ctx', tr('pdf.row.vaultContext'), [{ tokens: [rightClickTok], mute: true }], 'std'),
  ];

  // 09 화면 고정 (핀)
  const cell09Rows = [
    buildStaticRow(
      'p-size',
      tr('pdf.row.pinSizeOrigin'),
      [{ tokens: [cornerDragTok], mute: true }, { tokens: ['0'] }],
      'star',
      '/',
    ),
    buildStaticRow('p-opacity', tr('pdf.row.pinOpacity'), [{ tokens: [modCtrl, wheelTok] }], 'star'),
    buildStaticRow('p-edit', tr('pdf.row.pinEditText'), [{ tokens: [modCtrl, 'E'] }], 'std'),
  ].filter(Boolean);

  const cheatKeyText = formatCheatKeyText(byId, osKey);
  const tipText =
    isMac && !fkeyStandardConfirmed && hasGlobalFKeys(active)
      ? tr('pdf.tip~mac', { cheatKey: cheatKeyText })
      : tr('pdf.tipStandard', { cheatKey: cheatKeyText });

  const matrixCells = [
    {
      num: '04',
      id: 'captureScreen',
      icon: 'frame',
      title: tr('pdf.sec.04'),
      ctx: slotKey('region') ? tr('pdf.sec.04Ctx', { key: slotKey('region') }) : '',
      kind: 'rows',
      rows: cell04Rows,
    },
    {
      num: '05',
      id: 'drawTools',
      icon: 'pen',
      title: tr('pdf.sec.05'),
      ctx: slotKeys('draw', 'board'),
      kind: 'rows',
      rows: cell05Rows,
    },
    {
      num: '06',
      id: 'drawPalette',
      icon: 'palette',
      title: tr('pdf.sec.06'),
      ctx: tr('pdf.sec.06Ctx'),
      kind: 'palette',
      subColors: tr('pdf.sub.colors'),
      subShapes: tr('pdf.sub.shapes'),
      subDrag: tr('pdf.sub.drag'),
      colors: drawColors,
      shapes: drawShapes,
      rows: cell06Gestures,
    },
    {
      num: '07',
      id: 'liveZoom',
      icon: 'zoom',
      title: tr('pdf.sec.07'),
      ctx: slotKeys('zoom'),
      kind: 'rows',
      rows: cell07Rows,
      note: tr('pdf.row.zoomNote'),
    },
    {
      num: '08',
      id: 'timerVault',
      icon: 'timer',
      title: tr('pdf.sec.08'),
      ctx: slotKeys('timer', 'clipboardVault'),
      kind: 'subgroups',
      subgroups: [
        {
          title: withSlotKey(tr('pdf.sub.timer'), 'timer'),
          rows: cell08TimerRows,
        },
        {
          title: withSlotKey(tr('pdf.sub.vault'), 'clipboardVault'),
          rows: cell08VaultRows,
        },
      ],
    },
    {
      num: '09',
      id: 'screenPin',
      icon: 'pin',
      title: tr('pdf.sec.09'),
      ctx: slotKeys('pin'),
      kind: 'rows',
      rows: cell09Rows,
      tipLabel: tr('pdf.tipLabel'),
      tip: tipText,
    },
  ];

  // 추가(미지정 기본 슬롯에 키를 부여했거나 사용자 정의 묶음) 슬롯 모으기 → 2쪽 비분할 넘침
  const extraGroups = new Map();
  for (const s of active) {
    if (STANDARD_USED_IDS.has(s.id) || OPTIONAL_CAPTURE_IDS.includes(s.id)) continue;
    const gId = s.group || 'custom';
    if (!extraGroups.has(gId)) {
      extraGroups.set(gId, {
        id: `custom-${gId}`,
        title: s.groupTitle || tr('pdf.section.continued'),
        tag: tr('pdf.section.continued'),
        rows: [],
      });
    }
    const r = buildSingleSlotRow(s.id, 'std', byId, l, osKey);
    if (r) extraGroups.get(gId).rows.push(r);
  }
  const extraSections = [...extraGroups.values()].filter((g) => g.rows.length > 0);
  const extraPageColsList =
    extraSections.length > 0
      ? paginateExtraColumns(extraSections, pageSize.height - 96)
      : [];

  const metaLine = `${osLabel.toUpperCase()} · ${dateStr} · ${verStr}`;
  const pages = [
    {
      pageNumber: 1,
      kind: 'main',
      rail: railSections,
      matrix: matrixCells,
      tip: tipText,
    },
    ...extraPageColsList.map((cols, idx) => ({
      pageNumber: idx + 2,
      kind: 'extra',
      columns: cols,
      tip: tipText,
    })),
  ];

  return {
    lang: l,
    os: osKey,
    pageSize,
    header: {
      eyebrow: `${tr('pdf.eyebrow')} ${verStr}`,
      title: tr('pdf.title'),
      subtitle: tr('pdf.subtitle'),
      badge: tr('pdf.badge'),
      legendStar: tr('pdf.legend.star'),
      legendCustom: tr('pdf.legend.custom'),
      meta: metaLine,
      osDateLine: `${osLabel} · ${dateStr} · ${verStr}`,
    },
    keyGuide: {
      label: tr('pdf.legend.keysLabel'),
      text: tr('pdf.legend.keys'),
      showInRail: isMac,
    },
    hero,
    rail: railSections,
    matrix: matrixCells,
    footer: {
      left: '',
      right: `${tr('pdf.title')} · ${dateStr} · ${verStr}`,
      pagePattern: (p, total) => tr('pdf.footer.page', { page: p, total }),
    },
    pages,
  };
}

/**
 * 시험 검증을 위해 레이아웃 모델에서 렌더될 모든 텍스트 조각을 추출한다.
 * @param {ReturnType<typeof buildShortcutSheetModel>} model
 * @returns {string[]}
 */
export function extractTextFragments(model) {
  const out = [];
  const push = (v) => {
    if (typeof v === 'string' && v.trim()) out.push(v);
  };
  const pushRow = (r) => {
    push(r.label);
    for (const g of r.groups ?? []) {
      if (g.prefix) push(g.prefix);
      for (const tok of g.tokens ?? []) push(tok);
    }
  };

  push(model.header.eyebrow);
  push(model.header.title);
  push(model.header.subtitle);
  push(model.header.legendStar);
  push(model.header.legendCustom);
  push(model.header.meta);
  if (model.keyGuide.showInRail) push(model.keyGuide.text);

  for (const page of model.pages) {
    if (page.kind === 'main') {
      for (const sec of page.rail) {
        push(sec.num);
        push(sec.title);
        push(sec.formula);
        for (const r of sec.rows) pushRow(r);
        for (const chip of sec.minorChips ?? []) pushRow(chip);
      }
      for (const cell of page.matrix) {
        push(cell.num);
        push(cell.title);
        push(cell.ctx);
        for (const c of cell.colors ?? []) {
          push(c.name);
          for (const tok of c.tokens) push(tok);
        }
        for (const sh of cell.shapes ?? []) {
          push(sh.label);
          for (const tok of sh.tokens) push(tok);
        }
        for (const r of cell.rows ?? []) pushRow(r);
        for (const sg of cell.subgroups ?? []) {
          push(sg.title);
          for (const r of sg.rows) pushRow(r);
        }
        if (cell.note) push(cell.note);
        if (cell.tip) push(cell.tip);
      }
    } else {
      for (const col of page.columns ?? []) {
        for (const sec of col) {
          push(sec.title);
          push(sec.tag);
          for (const r of sec.rows ?? []) pushRow(r);
        }
      }
    }
    if (model.pages.length > 1) {
      push(model.footer.pagePattern(page.pageNumber, model.pages.length));
    }
  }

  push(model.footer.right);
  return out;
}
