// FakeInkClient — 브라우저 미리보기·UI 시험용. 확정본 v1과 단축키 카탈로그를 그대로 쓰고,
// "이 PC에 Snipaste가 켜져 있다"는 장면(F04 시안)을 흉내 낸다. 판정은 단순화본(진짜는 Rust ink-domain).
import { DEMO_ADMIN_STATUS, demoAdminStatsQuery } from './fakeAdminStats.js';
import defaults from '../../../docs/shortcuts/defaults-v1.json' with { type: 'json' };
import catalog from '../../../docs/shortcuts/catalog-v1.json' with { type: 'json' };

const CAPTURE_INPUT_GRACE_MS = 200;
const MAX_PENDING_INPUTS = 128;
const CAPTURE_TAKEOVER_INPUTS = new Set(['gestureDown', 'key', 'command', 'dblclick', 'wheel']);

const SNIPASTE = new Set(['F1', 'F3', 'Shift+F1']);
const SUGGEST_WIN = ['Ctrl+Alt+1', 'Ctrl+Alt+2', 'Ctrl+Alt+3', 'Alt+Shift+2', 'Alt+Shift+3', 'Ctrl+Shift+F1', 'Alt+Shift+F1', 'Ctrl+Alt+Q'];
const SUGGEST_MAC = ['Cmd+Option+1', 'Cmd+Option+2', 'Cmd+Option+3', 'Option+Shift+2', 'Option+Shift+3', 'Cmd+Shift+F1', 'Option+Shift+F1', 'Cmd+Option+Q'];

const FAKE_ELEMENTS = [
  { id: 'shookshok-signature:sig-cloud-sky', pak: 'shookshok-signature', assetKind: 'svg', w: 160, h: 110, recolorable: false, classroomSafe: true, quality: 92, category: 'watercolor', style: 'watercolor', conceptId: null, koName: '수채화 하늘 구름', enName: 'watercolor sky cloud', tags: ['수채화', '구름', '하늘'], sourceId: 'shookshok-signature', attribution: { spdx: 'MIT', author: 'ShookShok Contributors', sourceUrl: 'https://github.com/djqanrudgns12/screen-ink', requiresUserAttribution: false, modifiedNote: 'Original' }, variants: [] },
  { id: 'shookshok-signature:sig-stamp-goodjob', pak: 'shookshok-signature', assetKind: 'webp', w: 256, h: 256, recolorable: false, classroomSafe: true, quality: 95, category: 'stamps', style: 'stamp', conceptId: null, koName: '참 잘했어요 도장', enName: 'good job stamp', tags: ['도장', '스탬프', '칭찬'], sourceId: 'shookshok-signature', attribution: { spdx: 'MIT', author: 'ShookShok Contributors', sourceUrl: 'https://github.com/djqanrudgns12/screen-ink', requiresUserAttribution: false, modifiedNote: 'Original' }, variants: [] },
  { id: 'fluent-emoji-3d:star', pak: 'fluent-emoji-3d', assetKind: 'webp', w: 192, h: 192, recolorable: false, classroomSafe: true, quality: 94, category: 'emoji', style: '3d', conceptId: 'emoji:2b50', koName: '별', enName: 'star', tags: ['별', '중요', '핵심', 'star'], sourceId: 'fluent-emoji-3d', attribution: { spdx: 'MIT', author: 'Microsoft Corporation', sourceUrl: 'https://github.com/microsoft/fluentui-emoji', requiresUserAttribution: false, modifiedNote: 'Resized WebP' }, variants: [{ id: 'fluent-emoji-3d:star', style: '3d', assetKind: 'webp' }, { id: 'fluent-emoji-color:star', style: 'color', assetKind: 'svg' }, { id: 'fluent-emoji-flat:star', style: 'flat', assetKind: 'svg' }] },
  { id: 'fluent-emoji-3d:rocket', pak: 'fluent-emoji-3d', assetKind: 'webp', w: 192, h: 192, recolorable: false, classroomSafe: true, quality: 94, category: 'emoji', style: '3d', conceptId: 'emoji:1f680', koName: '로켓', enName: 'rocket', tags: ['로켓', '우주', 'rocket'], sourceId: 'fluent-emoji-3d', attribution: { spdx: 'MIT', author: 'Microsoft Corporation', sourceUrl: 'https://github.com/microsoft/fluentui-emoji', requiresUserAttribution: false, modifiedNote: 'Resized WebP' }, variants: [] },
  { id: 'shookshok-signature:sig-brush-arrow-curve', pak: 'shookshok-signature', assetKind: 'svg', w: 128, h: 128, recolorable: true, classroomSafe: true, quality: 90, category: 'arrows', style: 'hand-drawn', conceptId: null, koName: '곡선 손그림 화살표', enName: 'curved hand arrow', tags: ['화살표', '손그림', 'arrow'], sourceId: 'shookshok-signature', attribution: { spdx: 'MIT', author: 'ShookShok Contributors', sourceUrl: 'https://github.com/djqanrudgns12/screen-ink', requiresUserAttribution: false, modifiedNote: 'Original' }, variants: [] },
  { id: 'dicebear-open-peeps:open-peeps-mina', pak: 'dicebear-open-peeps', assetKind: 'svg', w: 128, h: 128, recolorable: false, classroomSafe: true, quality: 88, category: 'characters', style: 'open-peeps', conceptId: 'char:mina', koName: '캐릭터 미나', enName: 'open peeps character mina', tags: ['캐릭터', '사람', 'character'], sourceId: 'dicebear-open-peeps', attribution: { spdx: 'CC0-1.0', author: 'Pablo Stanley', sourceUrl: 'https://github.com/dicebear/dicebear', requiresUserAttribution: false, modifiedNote: 'Pre-generated SVG' }, variants: [] },
  { id: 'lets-icons:star-duotone', pak: 'lets-icons', assetKind: 'svg', w: 24, h: 24, recolorable: false, classroomSafe: true, quality: 82, category: 'icons', style: 'duotone', conceptId: null, koName: '별 배지', enName: 'star duotone', tags: ['별', '배지', 'star'], sourceId: 'lets-icons', attribution: { spdx: 'CC-BY-4.0', author: 'Leonid Tsvetkov', sourceUrl: 'https://www.figma.com/community/file/886554014393250663', requiresUserAttribution: true, modifiedNote: 'Sanitized SVG' }, variants: [] },
  { id: 'lucide:sparkles', pak: 'lucide', assetKind: 'svg', w: 24, h: 24, recolorable: true, classroomSafe: true, quality: 86, category: 'icons', style: 'line', conceptId: null, koName: '반짝이', enName: 'sparkles', tags: ['반짝', '별', 'sparkles'], sourceId: 'lucide', attribution: { spdx: 'ISC', author: 'Lucide Contributors', sourceUrl: 'https://github.com/lucide-icons/lucide', requiresUserAttribution: false, modifiedNote: 'Sanitized SVG' }, variants: [] },
];

function defaultSettingsFor(platform, lang = 'ko') {
  const isMac = platform === 'macos';
  return {
    'capture.fixedWidth': 640, 'capture.fixedHeight': 480,
    'capture.result': 'copy', 'capture.quickMode': 'screen', 'capture.quickResult': 'copy', 'capture.quickFolder': '', 'capture.outputCustom': false, 'capture.format': '', 'capture.quality': '', 'capture.scaleMode': '', 'capture.quickOutputCustom': false, 'capture.quickFormat': '', 'capture.quickQuality': '', 'capture.quickScaleMode': '', 'capture.toastDuration': '5s',
    'capture.evidence': false, 'capture.cursor': false, 'capture.sound': false, 'capture.element': true, 'capture.magnet': true, 'capture.singleSurface': true, 'capture.predictPreview': false,
    'capture.historyMax': 20, 'capture.excluded': [{ exe: isMac ? 'Example Recorder' : 'example-recorder.exe', mode: 'exclude', auto: false }],
    'output.folder': isMac ? '~/Pictures/Shookshok' : 'C:\\Users\\…\\Pictures\\Shookshok', 'output.template': 'Shookshok_{yyyy}-{MM}-{dd}_{n}',
    'output.format': 'png', 'output.quality': 'balanced', 'output.scaleMode': 'native', 'output.dateSubfolder': false,
    'record.fps': 30, 'record.quality': 'standard', 'record.maxResolution': 'original', 'record.mic': false, 'record.micDevice': '', 'record.cursor': true, 'record.firstHintDone': false, 'capture.delay': 3,
    'draw.color': 'R', 'draw.width': 4, 'annotate.style': '', 'annotate.font': '', 'update.auto': true, 'update.snooze': '', 'update.lastCheckAt': '', 'update.lastReleaseSeq': 0, 'update.inflight': '', 'update.coexistenceNotified': false, 'draw.smoothing': 'light', 'draw.straighten': true, 'draw.shapeOnHold': true, 'draw.shapeApply': 'suggest',
    'draw.startZoom': 1.75, 'draw.keep': true, 'draw.esc': 'step', 'draw.rightClickPan': true,
    'board.defaultTemplate': 'white-dot', 'board.autoInkColor': true, 'board.recentTemplates': [], 'board.lastLightTemplate': 'white-dot', 'board.lastDarkTemplate': 'black-slate',
    'zoom.startScale': 1.2, 'zoom.crispText': true, 'zoom.cursorStyle': 'brackets', 'zoom.minimap': true, 'zoom.shareCompat': true,
    'general.theme': 'system', 'general.textScale': 'normal', 'general.lang': lang, 'general.autostart': true,
    'telemetry.enabled': true,
    'onboarding.state': 'pending', 'onboarding.attempts': 0,
    'onboarding.done': false, 'onboarding.step': 0, 'onboarding.completedAtVersion': '', 'onboarding.resumeOnceStep': -1,
    'keyboard.fkeyVerified': '',
    'topmost.border': 4, 'topmost.sound': false,
    'pin.themeMode': 'single',
    'pin.theme': 'frosted-tahoe',
    'pin.mixPool': ['frosted-tahoe', 'butter-note', 'sage-botanical', 'lavender-mist'],
    'pin.kindThemes': { text: 'butter-note', image: 'studio-window', color: 'frosted-tahoe' },
    'pin.imageFrame': 'auto',
    'timer.defaultFace': 'aperture',
    'timer.defaultDurationSec': 300,
    'timer.fontId': 'mono',
    'timer.titleScale': 100,
    'timer.noteScale': 100,
    'timer.noteAlign': 'auto',
    'timer.layoutFocus': 'balanced',
    'timer.volume': 80,
    'timer.muted': false,
    'timer.tickEnabled': false,
    'timer.tickSound': 'clock-closeup',
    'timer.warningEnabled': true,
    'timer.warningSound': 'double-beep',
    'timer.warningLeadSec': 10,
    'timer.warningDurationSec': 5,
    'timer.endEnabled': true,
    'timer.endSound': 'winning-chimes',
    'timer.swissStepMode': false,
    'timer.excludeFromCapture': false,
    'clipboard.enabled': true,
    'clipboard.maxItems': 20,
    'clipboard.retention': 'session',
    'clipboard.autoPaste': false,
    'clipboard.ignoreConcealed': true,
    'clipboard.excludedApps': [],
    'clipboard.clearOsOnPurge': false,
  };
}

function makeFakeThumbSvg(bgA, bgB, title, subtitle) {
  const svg = `<svg xmlns="http://www.w3.org/2000/svg" width="320" height="200" viewBox="0 0 320 200"><defs><linearGradient id="g" x1="0" y1="0" x2="1" y2="1"><stop offset="0%" stop-color="${bgA}"/><stop offset="100%" stop-color="${bgB}"/></linearGradient></defs><rect width="320" height="200" rx="14" fill="url(#g)"/><rect x="20" y="22" width="280" height="156" rx="10" fill="rgba(255,255,255,0.16)" stroke="rgba(255,255,255,0.28)"/><rect x="36" y="42" width="84" height="10" rx="5" fill="rgba(255,255,255,0.85)"/><rect x="36" y="64" width="210" height="8" rx="4" fill="rgba(255,255,255,0.52)"/><rect x="36" y="80" width="160" height="8" rx="4" fill="rgba(255,255,255,0.42)"/><text x="36" y="132" fill="#FFFFFF" font-family="system-ui, sans-serif" font-size="16" font-weight="600">${title}</text><text x="36" y="156" fill="rgba(255,255,255,0.82)" font-family="monospace" font-size="11">${subtitle}</text></svg>`;
  return `data:image/svg+xml;utf8,${encodeURIComponent(svg)}`;
}

function makeFakeVaultEntries(nowMs) {
  const m = (mins) => nowMs - mins * 60_000;
  const img1 = makeFakeThumbSvg('#1E293B', '#334155', 'Studio Deck Overview', '1920 x 1080 · WebP');
  const img2 = makeFakeThumbSvg('#7C2D12', '#EA580C', 'Annotation Architecture', '1280 x 800 · PNG');
  const img3 = makeFakeThumbSvg('#0F766E', '#14B8A6', 'Layout Grid Guidelines', '1440 x 900 · WebP');
  return [
    {
      id: 'v_demo_1',
      kind: 'text',
      createdAt: m(3),
      updatedAt: m(2),
      pinned: true,
      bytes: 112,
      preview: '2교시 과학 실험: 물체의 상태 변화 관찰 보고서 핵심 요약 3줄 정리',
      text: '2교시 과학 실험: 물체의 상태 변화 관찰 보고서 핵심 요약 3줄 정리\n1. 가열 전후 질량 변화 없음\n2. 온도가 일정하게 유지되는 구간 확인\n3. 결과 표는 4모둠과 교차 비교',
      truncated: false,
      color: null,
      image: null,
    },
    {
      id: 'v_demo_2',
      kind: 'image',
      createdAt: m(7),
      updatedAt: m(5),
      pinned: true,
      bytes: 1_840_000,
      preview: '1920×1080',
      truncated: false,
      color: null,
      image: { width: 1920, height: 1080, format: 'webp', hasAlpha: false, thumbUrl: img1, blobUrl: img1 },
    },
    {
      id: 'v_demo_3',
      kind: 'url',
      createdAt: m(12),
      updatedAt: m(9),
      pinned: false,
      bytes: 46,
      preview: 'https://shookshok.kr/docs/shortcuts-guide',
      text: 'https://shookshok.kr/docs/shortcuts-guide',
      truncated: false,
      color: null,
      image: null,
    },
    {
      id: 'v_demo_4',
      kind: 'color',
      createdAt: m(18),
      updatedAt: m(14),
      pinned: false,
      bytes: 7,
      preview: '#FF6B2B',
      text: '#FF6B2B',
      truncated: false,
      color: { hex: '#FF6B2B', rgb: 'rgb(255, 107, 43)', r: 255, g: 107, b: 43, a: 255 },
      image: null,
    },
    {
      id: 'v_demo_5',
      kind: 'text',
      createdAt: m(24),
      updatedAt: m(20),
      pinned: false,
      bytes: 164,
      preview: '수업 자료 업로드 체크리스트: PDF 내보내기 → 화질 Balanced 확인 → 공유 폴더 백업',
      text: '수업 자료 업로드 체크리스트: PDF 내보내기 → 화질 Balanced 확인 → 공유 폴더 백업\n발표 시작 5분 전 타이머 어퍼처 모드 실행',
      truncated: false,
      color: null,
      image: null,
    },
    {
      id: 'v_demo_6',
      kind: 'image',
      createdAt: m(31),
      updatedAt: m(26),
      pinned: false,
      bytes: 940_000,
      preview: '1280×800',
      truncated: false,
      color: null,
      image: { width: 1280, height: 800, format: 'png', hasAlpha: true, thumbUrl: img2, blobUrl: img2 },
    },
    {
      id: 'v_demo_7',
      kind: 'color',
      createdAt: m(39),
      updatedAt: m(33),
      pinned: false,
      bytes: 7,
      preview: '#1F6FEB',
      text: '#1F6FEB',
      truncated: false,
      color: { hex: '#1F6FEB', rgb: 'rgb(31, 111, 235)', r: 31, g: 111, b: 235, a: 255 },
      image: null,
    },
    {
      id: 'v_demo_8',
      kind: 'text',
      createdAt: m(47),
      updatedAt: m(42),
      pinned: false,
      bytes: 78,
      preview: 'npm run shortcuts:check && node scripts/check-contrast.mjs',
      text: 'npm run shortcuts:check && node scripts/check-contrast.mjs',
      truncated: false,
      color: null,
      image: null,
    },
    {
      id: 'v_demo_9',
      kind: 'url',
      createdAt: m(58),
      updatedAt: m(50),
      pinned: false,
      bytes: 34,
      preview: 'https://developer.mozilla.org/',
      text: 'https://developer.mozilla.org/',
      truncated: false,
      color: null,
      image: null,
    },
    {
      id: 'v_demo_10',
      kind: 'image',
      createdAt: m(72),
      updatedAt: m(64),
      pinned: false,
      bytes: 1_220_000,
      preview: '1440×900',
      truncated: false,
      color: null,
      image: { width: 1440, height: 900, format: 'webp', hasAlpha: false, thumbUrl: img3, blobUrl: img3 },
    },
    {
      id: 'v_demo_11',
      kind: 'color',
      createdAt: m(85),
      updatedAt: m(78),
      pinned: false,
      bytes: 7,
      preview: '#188038',
      text: '#188038',
      truncated: false,
      color: { hex: '#188038', rgb: 'rgb(24, 128, 56)', r: 24, g: 128, b: 56, a: 255 },
      image: null,
    },
    {
      id: 'v_demo_12',
      kind: 'text',
      createdAt: m(98),
      updatedAt: m(91),
      pinned: false,
      bytes: 94,
      preview: '다음 주 학급 회의 안건: 모둠 배치 개편, 도서 반납함 위치 이동, 교실 타이머 알림음 통일',
      text: '다음 주 학급 회의 안건: 모둠 배치 개편, 도서 반납함 위치 이동, 교실 타이머 알림음 통일',
      truncated: false,
      color: null,
      image: null,
    },
    {
      id: 'v_demo_13',
      kind: 'text',
      createdAt: m(120),
      updatedAt: m(110),
      pinned: false,
      bytes: 66,
      preview: 'tabular-nums font-variant-numeric monospace alignment sample 2026-12',
      text: 'tabular-nums font-variant-numeric monospace alignment sample 2026-12',
      truncated: false,
      color: null,
      image: null,
    },
    {
      id: 'v_demo_14',
      kind: 'color',
      createdAt: m(145),
      updatedAt: m(130),
      pinned: false,
      bytes: 7,
      preview: '#B45309',
      text: '#B45309',
      truncated: false,
      color: { hex: '#B45309', rgb: 'rgb(180, 83, 9)', r: 180, g: 83, b: 9, a: 255 },
      image: null,
    },
  ];
}

const CAPTURE_ISLAND = {
  region: { text: '범위 캡처', variant: 'region', hints: [{ key: '휠', label: '넓히기·좁히기' }, { key: 'Tab', label: '창' }, { key: 'Enter', label: '복사' }, { key: 'Esc', label: '취소' }] },
  record: { text: '녹화 범위', variant: 'region', hints: [{ key: '드래그', label: '범위' }, { key: '클릭', label: '모니터' }, { key: 'Esc', label: '취소' }] },
};
const CAPTURE_ACTION = {
  'capture.region': 'region',
  'capture.window': 'window',
  'capture.pickWindow': 'window',
  'capture.fixed': 'fixed',
  'capture.freehand': 'freehand',
  'capture.scroll': 'scroll',
  'record.toggle': 'record',
};
const DRAW_ACTION = { draw: 'draw', board: 'board', 'draw.restore': 'restore' };
const DRAW_TOOLS = { pen: '펜', marker: '형광펜', text: '글자', select: '고르기', eraser: '지우개', pan: '손' };
const BOARD_SHORT_KO = {
  'white-dot': '도트 화이트', 'white-frame': '실버 화이트', 'paper-dot': '아이보리 도트', 'paper-grid': '모눈 노트', 'paper-ruled': '줄 노트',
  'green-chalk': '초록 칠판', 'green-wood': '원목 칠판', 'black-slate': '블랙 슬레이트', 'black-dot': '다크 도트', 'blue-dot': '네이비 도트',
};
const BOARD_SHORT_EN = {
  'white-dot': 'Dot White', 'white-frame': 'Silver White', 'paper-dot': 'Ivory Dot', 'paper-grid': 'Grid Paper', 'paper-ruled': 'Ruled Paper',
  'green-chalk': 'Green Chalk', 'green-wood': 'Wood Chalk', 'black-slate': 'Black Slate', 'black-dot': 'Dark Dot', 'blue-dot': 'Navy Dot',
};
const LIGHT_BOARDS = new Set(['white-dot', 'white-frame', 'paper-dot', 'paper-grid', 'paper-ruled']);
const normalizeBoardBg = (bg) => {
  if (bg === 'white') return 'white-dot';
  if (bg === 'black') return 'black-slate';
  if (bg === 'frame' || bg in BOARD_SHORT_KO) return bg;
  return 'white-dot';
};
const fallbackBoardPenHex = (code, bg) => {
  if (LIGHT_BOARDS.has(bg)) {
    return ({ R: '#E5484D', Y: '#B45309', G: '#15803D', O: '#C2410C', B: '#2563EB', L: '#15803D', W: '#1A1A1A', K: '#1A1A1A' })[code] || '#1A1A1A';
  }
  return ({ R: '#FCA5A5', Y: '#FDE047', G: '#6EE7B7', O: '#FB923C', B: '#93C5FD', L: '#86EFAC', W: '#FFFFFF', K: '#FFFFFF' })[code] || '#FFFFFF';
};
const RESTORE_TEXT = { same: '이전 판서를 불러왔어요', rescaled: '배율이 바뀌어 크기를 맞췄어요', differentMonitor: '다른 모니터라 불러올 수 없어요', none: '불러올 판서가 없어요' };

/** InkDocument 항목 수(쪽마다 items) — Rust ink_items와 같은 규칙. */
const inkItems = (doc) => {
  const count = (v) => (Array.isArray(v?.items) ? v.items.length : 0);
  return Array.isArray(doc?.pages) ? doc.pages.reduce((n, p) => n + count(p), 0) : count(doc);
};

/**
 * @param {{platform?: 'windows'|'macos', snipasteRunning?: boolean, frameUrl?: string, fakeMonitors?: number, scale?: number, channel?: 'unpackaged'|'msix-store'|'msix-direct', autostartNotice?: string, permissions?: {screen?: boolean, accessibility?: boolean, screenRevoked?: boolean, accessibilityRevoked?: boolean}, keyboard?: Partial<import('./index.js').KeyboardState>, windowKeyNotice?: import('./index.js').WindowKeyNotice | null, defaultsNotice?: import('./index.js').DefaultsNotice | null, lang?: 'ko'|'en', screenNeedsRelaunch?: boolean, nowMs?: () => number}} [opts]
 *   frameUrl = 미리보기에서 오버레이 바탕으로 쓸 정지 이미지(없으면 오버레이가 빈 바탕)
 */
export function createFakeClient({ platform = 'windows', snipasteRunning = true, frameUrl = undefined, fakeMonitors = Number(new URLSearchParams(globalThis.location?.search).get('fakeMonitors')), scale = 1, channel = 'unpackaged', autostartNotice = undefined, permissions = undefined, keyboard = undefined, windowKeyNotice = null, defaultsNotice = null, pendingSettingsTab = null, lang = 'ko', screenNeedsRelaunch = false, adminStatsDemo = false, nowMs = () => performance.now() } = {}) {
  let pendingTab = pendingSettingsTab;
  const primaryScale = Number.isFinite(scale) && Number(scale) > 0 ? Number(scale) : 1;
  const screenBounds = { x: 0, y: 0, w: 1920, h: 1080 };
  const primaryFingerprint = `0,0,${screenBounds.w},${screenBounds.h}@${Math.round(primaryScale * 100)}`;
  const captureMonitors = [{ id: 0, bounds: screenBounds, work: { ...screenBounds, h: 1040 }, scale: primaryScale, primary: true, frameUrl }];
  if (fakeMonitors === 2) {
    const bounds = { x: 1920, y: 0, w: 2880, h: 1800 };
    captureMonitors.push({ id: 1, bounds, work: { ...bounds, h: 1728 }, scale: 1.5, primary: false, frameUrl });
  }
  const lastBounds = captureMonitors.at(-1).bounds;
  const virtualBounds = { x: 0, y: 0, w: lastBounds.x + lastBounds.w, h: lastBounds.h };
  const monitorAt = (p) => captureMonitors[1] && p.x >= captureMonitors[1].bounds.x ? captureMonitors[1] : captureMonitors[0];
  const withinClickSlop = (a, b) => {
    const slop = Math.round(4 * monitorAt(a).scale);
    return Math.abs(a.x - b.x) <= slop && Math.abs(a.y - b.y) <= slop;
  };
  const isMac = platform === 'macos';
  const suggestPool = isMac ? SUGGEST_MAC : SUGGEST_WIN;
  const combos = Object.fromEntries(Object.entries(defaults.slots).map(([id, v]) => [id, (isMac ? v.mac : v.win) || '']));
  const settings = defaultSettingsFor(platform, lang);
  let settingsRevision = 1;
  let timerAudioOwner = 'ink-timer-1';
  let lastEndSoundAt = 0;
  /** @type {import('./index.js').TelemetryPreviewItem[]} */
  const telemetryItems = [];
  let vaultEntries = makeFakeVaultEntries(Date.now());
  let vaultPausedUntil = /** @type {number | null} */ (null);
  let vaultPauseIndefinite = false;
  let vaultAccessDenied = false;
  let vaultStorageDegraded = false;
  /** @type {Array<{ id: string, action: string }>} */
  const vaultActionsLog = [];

  function sortVaultEntries() {
    vaultEntries.sort((a, b) => {
      if (Boolean(a.pinned) !== Boolean(b.pinned)) return a.pinned ? -1 : 1;
      if (b.updatedAt !== a.updatedAt) return b.updatedAt - a.updatedAt;
      return b.createdAt - a.createdAt;
    });
  }

  function vaultSnapshot() {
    const now = Date.now();
    if (vaultPausedUntil !== null && now >= vaultPausedUntil) {
      vaultPausedUntil = null;
    }
    const maxItems = Number(settings['clipboard.maxItems'] ?? 20);
    const totalBytes = vaultEntries.reduce((acc, e) => acc + Number(e.bytes || 0), 0);
    const pinnedCount = vaultEntries.filter((e) => e.pinned).length;
    return {
      enabled: Boolean(settings['clipboard.enabled'] ?? true),
      paused: Boolean(vaultPauseIndefinite || (vaultPausedUntil !== null && now < vaultPausedUntil)),
      pausedUntil: vaultPausedUntil,
      pauseIndefinite: vaultPauseIndefinite,
      accessDenied: vaultAccessDenied,
      totalBytes,
      maxItems,
      pinnedCount,
      autoPaste: Boolean(settings['clipboard.autoPaste']),
      retention: /** @type {'session'|'24h'|'7d'|'manual'} */ (settings['clipboard.retention'] ?? 'session'),
      storageDegraded: vaultStorageDegraded,
      entries: structuredClone(vaultEntries),
    };
  }

  function emitVault() {
    emit({ type: 'vault', vault: vaultSnapshot() });
  }

  function syncVaultFromSettings() {
    const maxItems = Math.max(5, Number(settings['clipboard.maxItems'] ?? 20));
    const dropUnpinnedOldest = () => {
      const idx = [...vaultEntries]
        .map((e, i) => ({ e, i }))
        .filter((x) => !x.e.pinned)
        .sort((a, b) => a.e.updatedAt - b.e.updatedAt)[0]?.i;
      if (idx === undefined) return false;
      vaultEntries.splice(idx, 1);
      return true;
    };
    while (vaultEntries.filter((e) => !e.pinned).length > maxItems && dropUnpinnedOldest()) {}
    sortVaultEntries();
    emitVault();
  }
  /** 관리자 통계: 기본은 키 파일 없음(탭이 보이지 않음) */
  /** @type {{ status: import('./index.js').AdminStatsStatus, query: null | ((sql: string, force: boolean) => Promise<any>), saveReport?: null | ((fileName: string, data: Uint8Array | ArrayBuffer | string) => Promise<import('./index.js').AdminStatsSavedReport>) }} */
  let adminStatsFake = adminStatsDemo
    ? { status: { ...DEMO_ADMIN_STATUS }, query: demoAdminStatsQuery }
    : { status: { supported: true, present: false, ready: false, problem: 'NOT_CONFIGURED' }, query: null };
  /** 관리자 통계 내보내기·링크 기록(저장은 하지 않고 이름·크기만 남긴다) */
  /** @type {Array<{ fileName: string, bytes: number }>} */
  const adminStatsReports = [];
  /** @type {string[]} */
  const adminStatsLinks = [];
  /** @type {import('./index.js').KeyboardState} */
  const defaultKb = isMac
    ? {
        fkeyStatus: 'macMediaDefault',
        macFnState: false,
        hasApple: true,
        hasThirdParty: false,
        logiOptionsRunning: false,
        logiOptionsInstalled: false,
        karabinerRunning: false,
        verified: false,
        fingerprint: 'mac|fn=0|dev=builtin',
      }
    : {
        fkeyStatus: 'unknown',
        hasApple: false,
        hasThirdParty: false,
        logiOptionsRunning: false,
        logiOptionsInstalled: false,
        karabinerRunning: false,
        verified: false,
        fingerprint: 'win|fn=u|dev=builtin',
      };
  let kb = { ...defaultKb, ...(keyboard ?? {}) };
  let noticeState = windowKeyNotice ? { ...windowKeyNotice } : null;
  // 기본 단축키 2판 질문(옛 기본값을 쓰는 칸만). 넘겨받은 지금 키를 조합 표에 반영해 둔다.
  let defaultsNoticeState = defaultsNotice?.changes?.length ? { changes: defaultsNotice.changes.map((c) => ({ ...c })) } : null;
  for (const c of defaultsNoticeState?.changes ?? []) combos[c.id] = c.currentCombo;
  const pendingDefaultsChanges = () => (defaultsNoticeState?.changes ?? []).filter((c) => combos[c.id] === c.currentCombo);
  const captureIslandFor = (kind) =>
    kind === 'window'
      ? { text: '창 캡처', variant: 'window', hints: [{ key: '클릭', label: '찍기' }, { key: combos.window || (isMac ? 'F2' : 'Ctrl+F1'), label: '활성 창' }, { key: 'Esc', label: '취소' }] }
      : CAPTURE_ISLAND[kind];
  const initialFkeyStatus = kb.fkeyStatus;
  /** @type {{ screen: boolean, accessibility: boolean, screenRevoked: boolean, accessibilityRevoked: boolean } | undefined} */
  let perms = permissions
    ? {
        screen: Boolean(permissions.screen),
        accessibility: Boolean(permissions.accessibility),
        screenRevoked: Boolean(permissions.screenRevoked),
        accessibilityRevoked: Boolean(permissions.accessibilityRevoked),
      }
    : platform === 'macos'
      ? { screen: true, accessibility: true, screenRevoked: false, accessibilityRevoked: false }
      : undefined;
  const pendingPerms = { screen: false, accessibility: false };
  /** 캡처 핀 흉내: id → {kind, w, h, zoom, themeId, imageFrame, layoutRev, ...} */
  const pins = new Map();
  let pinSeq = 0;
  let pinMixCursor = 0;
  const PIN_THEME_LIST = ['frosted-tahoe', 'obsidian-glass', 'butter-note', 'mist-slate', 'studio-window', 'sage-botanical', 'lavender-mist'];
  const normalizePinTheme = (id) => (PIN_THEME_LIST.includes(id) ? id : 'frosted-tahoe');
  const normalizeImageFrame = (f) => (['auto', 'theme', 'none'].includes(f) ? f : 'auto');
  const effectiveMixPool = () => {
    const raw = Array.isArray(settings['pin.mixPool']) ? settings['pin.mixPool'].filter((t) => PIN_THEME_LIST.includes(t)) : [];
    return raw.length > 0 ? raw : [normalizePinTheme(settings['pin.theme'])];
  };
  const themeForKind = (kind) => {
    const kt = settings['pin.kindThemes'] ?? {};
    if (kind === 'text') return normalizePinTheme(kt.text);
    if (kind === 'color') return normalizePinTheme(kt.color);
    return normalizePinTheme(kt.image);
  };
  const pickThemeForNewPin = (kind) => {
    const mode = settings['pin.themeMode'];
    if (mode === 'mix-sequential') {
      const pool = effectiveMixPool();
      const picked = pool[pinMixCursor % pool.length];
      pinMixCursor += 1;
      return picked;
    }
    if (mode === 'mix-random') {
      const pool = effectiveMixPool();
      return pool[Math.floor(Math.random() * pool.length)];
    }
    if (mode === 'by-kind') return themeForKind(kind);
    return normalizePinTheme(settings['pin.theme']);
  };
  const reconcilePinTheme = (curTheme, kind) => {
    const mode = settings['pin.themeMode'];
    if (mode === 'mix-sequential' || mode === 'mix-random') {
      const pool = effectiveMixPool();
      return pool.includes(curTheme) ? curTheme : pool[0];
    }
    if (mode === 'by-kind') return themeForKind(kind);
    return normalizePinTheme(settings['pin.theme']);
  };
  const syncPinStyles = () => {
    const frame = normalizeImageFrame(settings['pin.imageFrame']);
    for (const [id, p] of pins) {
      const nextTheme = reconcilePinTheme(p.themeId, p.kind);
      if (nextTheme !== p.themeId || frame !== p.imageFrame) {
        p.themeId = nextTheme;
        p.imageFrame = frame;
        p.layoutRev = (p.layoutRev ?? 1) + 1;
        emit({ type: 'pinStyle', id, themeId: p.themeId, imageFrame: p.imageFrame, layoutRev: p.layoutRev });
      }
    }
  };
  const history = [];
  let historyCount = 3;
  let savedImageCount = 12;
  const defaultOutputFolder = isMac ? '~/Pictures/Shookshok' : 'C:\\Users\\…\\Pictures\\Shookshok';
  const recent = [];
  const recentTtl = 30 * 60 * 1000;
  let recentSeq = 0;

  function forgetRecent() {
    for (const entry of recent) clearTimeout(entry.timer);
    recent.length = 0;
  }

  function rememberCapture(rect) {
    const id = ++recentSeq;
    const at = Date.now();
    const thumb = `<svg xmlns="http://www.w3.org/2000/svg" viewBox="${rect.x} ${rect.y} ${rect.w} ${rect.h}"><rect width="1920" height="1080" fill="#dedad4"/><rect x="240" y="120" width="1440" height="820" fill="#faf8f4"/><path d="M350 380h680m-680 50h480" stroke="#aaa49b" stroke-width="12"/></svg>`;
    const thumbUrl = `data:image/svg+xml,${encodeURIComponent(thumb)}`;
    const centered = { ...rect, x: (1920 - rect.w) / 2, y: (1080 - rect.h) / 2 };
    const placed = thumb.replace('<svg ', `<svg x="${centered.x}" y="${centered.y}" width="${rect.w}" height="${rect.h}" `);
    const canvas = `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1920 1080"><rect width="1920" height="1080"/>${placed}</svg>`;
    const drawUrl = `data:image/svg+xml,${encodeURIComponent(canvas)}`;
    const timer = setTimeout(() => {
      const index = recent.findIndex((entry) => entry.id === id);
      if (index >= 0) {
        recent.splice(index, 1);
        changed();
      }
    }, recentTtl);
    timer.unref?.();
    recent.unshift({ id, at, rect: centered, thumbUrl, drawUrl, timer });
    if (recent.length > 5) clearTimeout(recent.pop().timer);
  }

  const subs = new Set();
  const channelSubs = new Map();
  let captureEpoch = 0;
  let hotkeysEnabled = true;
  /** 단축키 녹화 중(전역 키를 풀어 둔 흉내) — 시험이 `isShortcutCapturing()`으로 본다 */
  let shortcutCapturing = false;
  let mode = { mode: 'idle' };
  let sessionSeq = 0;
  /** @type {any} */
  let toolbarPayload = null;
  /** @type {any} 가짜 고르기 상태(세션마다 새로) */
  let capture = null;
  const clearCaptureInput = () => {
    clearTimeout(capture?.inputTimer);
    for (const entry of capture?.pendingInputs ?? []) entry.resolve(null);
    capture = null;
  };
  const pressEnded = (s, order) => order.pressId != null && order.pressId <= s.endedPress?.get(order.monitorId);
  function finishOwner(s) {
    if (s.owner != null) (s.endedPress ??= new Map()).set(s.owner, s.pressId);
    s.owner = null;
  }
  function acknowledgeDiscard(s, order) {
    if (order.serial === (s.appliedSerials.get(order.monitorId) ?? 0) + 1) {
      s.appliedSerials.set(order.monitorId, order.serial);
    }
  }
  function nextCaptureTimeout(s) {
    const heads = new Map();
    for (const entry of s.pendingInputs) {
      const head = heads.get(entry.order.monitorId);
      if (!head || entry.order.serial < head.order.serial) heads.set(entry.order.monitorId, entry);
    }
    let first;
    let deadline = Infinity;
    for (const entry of s.pendingInputs) {
      if (heads.get(entry.order.monitorId) !== entry) continue;
      let due = entry.deadline;
      if (pressEnded(s, entry.order)) due = 0;
      else if (s.owner != null && s.owner !== entry.order.monitorId && entry.takeover) {
        due = Math.max(due, s.ownerActiveMs + CAPTURE_INPUT_GRACE_MS);
      }
      if (due < deadline) { first = entry; deadline = due; }
    }
    return { first, deadline };
  }
  // 실제 수신기와 같이 빠진 순번이나 다른 창의 놓기는 잠깐만 기다린다.
  function drainCaptureInputs(s, apply) {
    const pending = s.pendingInputs;
    const applied = s.appliedSerials;
    const now = nowMs();
    while (capture === s && pending.length) {
      const i = pending.findIndex(({ order }) => (s.owner == null || s.owner === order.monitorId)
        && order.serial === (applied.get(order.monitorId) ?? 0) + 1);
      if (i < 0) {
        const { first, deadline } = nextCaptureTimeout(s);
        const delay = deadline - now;
        if (delay > 0 && pending.length < MAX_PENDING_INPUTS) {
          s.inputTimer ??= setTimeout(() => {
            s.inputTimer = null;
            drainCaptureInputs(s, apply);
          }, Math.ceil(delay));
          return;
        }
        const { order } = first;
        const monitor = s.owner ?? order.monitorId;
        const ended = pressEnded(s, order);
        const takeover = monitor !== order.monitorId && first.takeover && !ended;
        if (!ended && (pending.length >= MAX_PENDING_INPUTS || takeover || monitor === order.monitorId)) {
          const serials = pending.filter((p) => p.order.monitorId === monitor).map((p) => p.order.serial);
          if (serials.length) {
            applied.set(monitor, Math.min(...serials) - 1);
            continue;
          }
        }
        if (takeover && delay <= 0) {
          finishOwner(s);
          s.cancellingOwner = true;
          void apply({ type: 'cancelGesture' });
          s.cancellingOwner = false;
        } else {
          const index = takeover ? pending.length - 1 : pending.indexOf(first);
          const [dropped] = pending.splice(index, 1);
          acknowledgeDiscard(s, dropped.order);
          dropped.resolve(null);
        }
        continue;
      }
      const [entry] = pending.splice(i, 1);
      const { order, ...payload } = entry.input;
      applied.set(order.monitorId, order.serial);
      if (pressEnded(s, order)) {
        entry.resolve(null);
        continue;
      }
      if (order.pressId != null) {
        if (payload.type === 'gestureDown' && payload.button === 0) {
          finishOwner(s);
          s.owner = order.monitorId;
          s.pressId = order.pressId;
          s.seq = 0;
        } else if (s.owner !== order.monitorId || s.pressId !== order.pressId) {
          entry.resolve(null);
          continue;
        } else {
          payload.gestureId = s.gestureId;
        }
      }
      if (s.owner === order.monitorId) s.ownerActiveMs = now;
      apply(payload).then(entry.resolve, entry.reject);
      if (order.pressId != null && ((payload.type === 'gestureUp' && payload.button === 0)
        || payload.type === 'cancelGesture' || (payload.type === 'gestureDown' && payload.button === 2))) finishOwner(s);
    }
    clearTimeout(s.inputTimer);
    s.inputTimer = null;
  }
  /** @type {string | null} 마지막 단색 HEX 결과(칩 클릭 흉내) */
  let lastHex = null;
  const readyLog = [];
  // 판서 흉내: 지금 세션·보관 한 장·먼저 끝낸 세션(늦은 끝 대기)·섬 값·명령 기록
  /** @type {any} */
  let drawSession = null;
  /** @type {any} */
  let kept = null;
  /** @type {{session: number, board: boolean, quiet: boolean} | null} */
  let ended = null;
  /** @type {{color: string, penHex?: string | null, tool: string, widthPx: number, zoom: number, pageIndex: number, pageCount: number, background: string, idleDim?: boolean, avoid?: boolean, suggestion?: string | null}} */
  let look = { color: 'R', penHex: null, tool: 'pen', widthPx: 4, zoom: 1, pageIndex: 0, pageCount: 1, background: 'frame', idleDim: undefined, avoid: undefined, suggestion: null };
  /** @type {any[]} */
  const drawLog = [];
  let exportSeq = 0;
  let latestCopySeq = 0;
  const reservedExports = new Map();
  let saveSeq = 0;
  /** 실시간 확대 흉내(Alt+2): 배율·뷰포트 원점(물리 px)을 함께 유지한다 */
  let zoomScale = 0;
  let zoomOrigin = { ox: 0, oy: 0 };
  let zoomLocked = false;
  /** @type {{ scale: number, ox: number, oy: number } | null} */
  let suspendedZoom = null;
  let drawCaptureSeq = 0;
  /** @type {{ seq: number, session: number, monitorId: number, kind: 'region'|'quickScreen' } | null} */
  let pendingDrawCapture = null;
  /** @type {{ session: any, resume: any, view: { s: number, tx: number, ty: number }, look: any } | null} */
  let suspendedDraw = null;
  /** @type {{ session: number, resume: any } | null} */
  let pendingResume = null;
  /** @type {Set<number>} */
  const suspendedDrawSessions = new Set();
  /** 이어받기 흉내(3e-handoff): 결과 섬 [판서로]가 쓸 방금 고른 범위(다음 모드 진입이면 버림) */
  let lastRange = null;
  /** 다음 판서 진입의 시작 보기(확대 → 판서 · [판서로]) */
  let nextView = null;
  let nextFrameUrl = null;
  /**
   * 캡처 주석(4.9 · R2-UNDO-1) 흉내: 창(모니터) → 주석 개수·스냅숏, 부탁 순번·기다리는 부탁, 받은 답(시험용).
   * @type {{ session: number, tool: string | null, items: Map<number, number>, snapshots: Map<number, any>, depths: Map<number, { u: number, r: number }>, undoStack: number[], redoStack: number[], seq: number, pending: { request: any, expected: Set<number>, received: Set<number> } | null, answers: any[], bypass: boolean }}
   */
  const annot = { session: 0, tool: null, items: new Map(), snapshots: new Map(), depths: new Map(), undoStack: [], redoStack: [], seq: 0, pending: null, answers: [], bypass: false };
  /** @type {{ kind: 'region'|'window'|'record', rect: any, items: Map<number, number>, snapshots: Map<number, any>, at: number } | null} */
  let discarded = null;
  /** @type {any[]} */
  const diagLog = [];
  const annotated = () => mode.mode === 'capture' && annot.session === mode.session && [...annot.items.values()].some((n) => n > 0);
  /** 주석 없이(또는 답을 받은 뒤) 그 결과를 지금 경로로 */
  const runPlain = async (self, action) => {
    annot.bypass = true;
    try {
      await self.captureInput(action === 'saveAs' ? { type: 'saveAs' } : { type: 'command', name: action });
    } finally {
      annot.bypass = false;
    }
  };

  const ACT_CAPTURE_HOVER = 1;
  const ACT_CAPTURE_CONFIRMED = 2;
  const ACT_CAPTURE_ANNOT = 4;
  const ACT_DRAW = 8;
  const ACT_ZOOM = 16;
  const ACT_GLOBAL = 31;
  const CAPTURE_RANGE_IDS = new Set(['c-last', 'c-prev', 'c-next']);
  const F1_CONFIRMED_ANNOT_DRAW = new Set([
    'd-line', 'd-rect', 'd-ellipse', 'd-arrow', 'd-mosaic',
    'd-pen', 'd-marker', 'd-text', 'd-eraser', 'd-style', 'd-undo', 'd-redo', 'd-clear',
  ]);
  const F1_ANNOT_ONLY_DRAW = new Set([
    'd-red', 'd-yellow', 'd-green', 'd-orange', 'd-blue', 'd-lime',
    'd-color-white', 'd-color-black', 'd-wup', 'd-wdown',
  ]);
  const slotMask = (slot) => {
    if (slot.scope === 'capture') {
      if (slot.id === 'c-detect' || slot.id === 'c-color') return ACT_CAPTURE_HOVER;
      if (CAPTURE_RANGE_IDS.has(slot.id)) return ACT_CAPTURE_HOVER | ACT_CAPTURE_CONFIRMED;
      if (slot.id === 'c-pin') return ACT_CAPTURE_CONFIRMED | ACT_CAPTURE_ANNOT;
      return ACT_CAPTURE_HOVER | ACT_CAPTURE_CONFIRMED | ACT_CAPTURE_ANNOT;
    }
    if (slot.scope === 'draw') {
      if (F1_CONFIRMED_ANNOT_DRAW.has(slot.id)) return ACT_DRAW | ACT_CAPTURE_CONFIRMED | ACT_CAPTURE_ANNOT;
      if (F1_ANNOT_ONLY_DRAW.has(slot.id)) return ACT_DRAW | ACT_CAPTURE_ANNOT;
      return ACT_DRAW;
    }
    if (slot.scope === 'zoom') return ACT_ZOOM;
    return ACT_GLOBAL;
  };
  const primaryCopy = isMac ? 'Cmd+C' : 'Ctrl+C';
  const judge = (slot, combo) => {
    if (!combo) return { status: 'off' };
    const m = slotMask(slot);
    const dup = catalog.slots.find((o) => o.id !== slot.id && combos[o.id] === combo && (m & slotMask(o)) !== 0);
    if (dup) return { status: 'conflict', reason: `‘${dup.label}’과 겹쳐요`, owner: '슉쇽' };
    if (slot.scope !== 'global') {
      if (combo === primaryCopy && slot.id !== 'c-copy' && (m & (ACT_CAPTURE_HOVER | ACT_CAPTURE_CONFIRMED | ACT_CAPTURE_ANNOT)) !== 0) {
        return { status: 'conflict', reason: `${primaryCopy}는 늘 복사예요`, owner: '슉쇽' };
      }
      if (combo === 'Esc' && slot.id !== 'c-cancel' && slot.id !== 'd-exit' && slot.id !== 'z-exit') {
        return { status: 'conflict', reason: 'Esc는 늘 닫기·끝내기예요', owner: '슉쇽' };
      }
      if (combo === 'Tab' && slot.id !== 'c-detect' && (m & (ACT_CAPTURE_ANNOT | ACT_DRAW)) !== 0) {
        return { status: 'conflict', reason: 'Tab은 창·원 전환에 쓰여요', owner: '슉쇽' };
      }
    }
    if (slot.scope === 'global' && snipasteRunning && SNIPASTE.has(combo)) {
      const english = settings['general.lang'] === 'en';
      return {
        status: 'conflict',
        reason: english ? 'Another capture app is using this shortcut' : '다른 캡처 앱이 먼저 쓰고 있어요',
        owner: english ? 'Another capture app' : '다른 캡처 앱',
      };
    }
    if (slot.scope === 'global' && /^[A-Z0-9]$/.test(combo)) return { status: 'conflict', reason: '글자 하나는 전역 키로 쓸 수 없어요' };
    if (isMac && slot.scope === 'global' && /^F([1-9]|1[0-9]|2[0-4])$/i.test(combo.split('+').at(-1) || '') && kb.fkeyStatus !== 'standardConfirmed') {
      const english = settings['general.lang'] === 'en';
      return {
        status: 'warn',
        reason: kb.fkeyStatus === 'macThirdPartyUnverified' && kb.vendorHint === 'logitech'
          ? (english ? 'Logitech keyboards may need Fn+Esc or Logi Options+' : '로지텍 키보드는 Fn+Esc 또는 Logi Options+ 설정이 필요할 수 있어요')
          : (english ? 'On Mac, press fn with F keys' : '맥 키보드는 F키에 fn을 함께 눌러야 해요'),
      };
    }
    return { status: 'ok' };
  };
  const rows = () => catalog.slots
    .filter((s) => !(platform === 'macos' && s.windowsOnly))
    .map((s) => ({ id: s.id, scope: s.scope, group: s.group, label: s.label, combo: combos[s.id], later: s.later, windowsOnly: s.windowsOnly, ...judge(s, combos[s.id]) }));
  const state = () => {
    const r = rows();
    const bad = r.filter((x) => x.status === 'conflict' && x.scope === 'global');
    const owners = [...new Set(bad.map((x) => x.owner))];
    const hiddenPins = [...pins.values()].filter((p) => p.visible === false).length;
    return {
      platform, theme: settings['general.theme'], hotkeysEnabled, pinnedCount: 2, pins: pins.size, hiddenPins, recording: { active: false, elapsedMs: 0, micSupported: isMac },
      recentCaptures: recent.filter((entry) => Date.now() - entry.at < recentTtl)
        .map(({ id, at, thumbUrl }) => ({ id, capturedAt: Math.floor(at / 1000), thumbUrl })),
      settings: { ...settings }, settingsRevision, shortcuts: r, version: '2.0.10',
      conflicts: { count: bad.length, app: owners.length === 1 && owners[0] !== '슉쇽' ? owners[0] : undefined, combos: bad.map((x) => x.combo) },
      readonly: false,
      location: {
        path: platform === 'macos' ? '~/Library/Application Support/Shookshok/settings.json' : 'C:\\Users\\…\\AppData\\Roaming\\Shookshok\\settings.json',
        portable: false,
        readOnly: false,
      },
      defaultOutputFolder,
      historyCount,
      channel,
      ...(autostartNotice ? { autostartNotice } : {}),
      notices: [],
      mode,
      // 맥 권한(M10·R2-ONB) — 미리보기 ?perm=screen-off 등으로 넘긴다
      ...(perms ? { permissions: { ...perms } } : {}),
      // 녹화 마이크 권한(두 OS) — 미리보기 기본은 허용됨
      microphone: 'granted',
      keyboard: { ...kb },
      windowKeyNotice: noticeState ? { ...noticeState } : null,
      defaultsNotice: defaultsNoticeState && pendingDefaultsChanges().length > 0 ? { changes: pendingDefaultsChanges().map((c) => ({ ...c })) } : null,
    };
  };
  // 가져오기 장면: 다른 PC/Mac에서 내보낸 파일(3개가 다름)
  const IMPORT_FILE = {
    'draw.width': 8,
    'general.theme': 'dark',
    'shortcuts.active': isMac ? 'Cmd+Option+F2' : 'Ctrl+Alt+F2',
  };
  const valueOf = (path) => (path.startsWith('shortcuts.') ? combos[path.slice(10)] : settings[path]);
  const emit = (e) => subs.forEach((h) => h(e));
  const island = (island) => emit({ type: 'island', island });
  const changed = () => emit({ type: 'state', state: state() });
  let toastSeq = 0;
  /** @type {any} */
  let lastToast = null;
  /** @type {{ w: number, h: number } | null} */
  let lastRawToastSize = null;
  /** @type {string | null} */
  let lastSavedPath = null;
  /** @type {{ rect: { x: number, y: number, w: number, h: number }, resultRect: { x: number, y: number, w: number, h: number } } | null} */
  let scrollSession = null;
  /** @type {ReturnType<typeof setInterval> | null} */
  let delayTimer = null;
  const cancelScrollQuiet = () => {
    if (!scrollSession) return;
    scrollSession = null;
    island({ kind: 'end', text: '' });
  };
  const cancelDelayQuiet = () => {
    if (delayTimer === null) return;
    clearInterval(delayTimer);
    delayTimer = null;
    island({ kind: 'end', text: '' });
  };
  const resolveTargetFolder = (source) => {
    const isQuick = source === 'quickScreen' || source === 'activeWindow' || source === 'windowPick';
    if (isQuick && settings['capture.quickFolder']) return settings['capture.quickFolder'];
    return settings['output.folder'];
  };
  /**
   * Rust `OutputChoice::resolve`(`crates/ink-domain/src/output.rs`)와 같은 규칙: 빠른 캡처 출처는 빠른 캡처 묶음,
   * 핀은 파일·저장 탭 값, 그 밖(영역 캡처·지연·스크롤 등)은 영역 묶음. 직접 설정이 꺼졌거나 빈 항목은 파일·저장 탭 값.
   * @param {string} source
   */
  const outputFor = (source) => {
    const base = {
      format: String(settings['output.format'] || 'png'),
      quality: String(settings['output.quality'] || 'balanced'),
      scaleMode: String(settings['output.scaleMode'] || 'native'),
    };
    if (source === 'pin') return base;
    const quick = source === 'quickScreen' || source === 'activeWindow' || source === 'windowPick';
    const [customKey, formatKey, qualityKey, scaleKey] = quick
      ? ['capture.quickOutputCustom', 'capture.quickFormat', 'capture.quickQuality', 'capture.quickScaleMode']
      : ['capture.outputCustom', 'capture.format', 'capture.quality', 'capture.scaleMode'];
    if (settings[customKey] !== true) return base;
    return {
      format: String(settings[formatKey] || base.format),
      quality: String(settings[qualityKey] || base.quality),
      scaleMode: String(settings[scaleKey] || base.scaleMode),
    };
  };
  const joinFolder = (folder, name) => (folder.endsWith('/') || folder.endsWith('\\') ? `${folder}${name}` : `${folder}${isMac ? '/' : '\\'}${name}`);
  /**
   * Rust `SaveImageOpts::target_size`(`crates/ink-domain/src/output.rs`)와 동일한 출력 해상도 계산.
   * 4:1을 넘는 긴 띠(스크롤 캡처 등)는 `max1920`에서 짧은 변을 1920px 기준으로 맞춘다.
   */
  const computeTargetSize = (w, h, scaleMode, { canScale1x = true, sourceScale = 2 } = {}) => {
    const iw = Math.max(0, Math.round(w));
    const ih = Math.max(0, Math.round(h));
    if (iw === 0 || ih === 0) return { w: iw, h: ih };
    let factor = 1;
    if (scaleMode === 'logical1x') {
      if (canScale1x && Number.isFinite(sourceScale) && sourceScale > 1.01) {
        factor = 1 / sourceScale;
      }
    } else if (scaleMode === 'half') {
      factor = 0.5;
    } else if (scaleMode === 'max1920') {
      const longSide = Math.max(iw, ih);
      const shortSide = Math.min(iw, ih);
      const base = longSide > shortSide * 4 ? shortSide : longSide;
      factor = Math.min(1, 1920 / base);
    }
    const clampSide = (side) => Math.max(1, Math.min(side, Math.round(side * factor)));
    return { w: clampSide(iw), h: clampSide(ih) };
  };
  const estimateSavedBytes = (w, h, format, quality) => {
    const px = Math.max(1, w * h);
    const factor =
      format === 'png'
        ? 0.42
        : format === 'webp'
          ? quality === 'sharp' ? 0.14 : quality === 'compact' ? 0.05 : 0.08
          : quality === 'sharp' ? 0.18 : quality === 'compact' ? 0.06 : 0.11;
    return Math.max(512, Math.round(px * factor));
  };
  const emitCaptureToast = ({
    kind,
    source,
    rect,
    hex = null,
    morphed = false,
    canDraw = true,
    savedName = null,
    savedPath = null,
    targetFolderOverride = null,
    savedBytes = null,
    format = undefined,
    quality = undefined,
    scaleMode = undefined,
    canScale1x = true,
  }) => {
    const duration = settings['capture.toastDuration'] || '5s';
    if (duration === 'off') return;
    const out = outputFor(source);
    const fmt = format ?? out.format;
    const qual = quality ?? out.quality;
    const scale = scaleMode ?? out.scaleMode;
    const targetFolder = targetFolderOverride ?? resolveTargetFolder(source);
    lastRawToastSize = { w: rect.w, h: rect.h };
    const outSize =
      kind === 'copy'
        ? { w: rect.w, h: rect.h }
        : computeTargetSize(rect.w, rect.h, scale, { canScale1x, sourceScale: canScale1x ? 2 : 1 });
    const name = savedName ?? (kind !== 'copy' ? `수업_2026-03-04_09050${++saveSeq}.${fmt}` : null);
    if (kind !== 'copy') savedImageCount += 1;
    const fullPath = savedPath ?? (name ? joinFolder(targetFolder, name) : null);
    if (fullPath) lastSavedPath = fullPath;
    const bytes = kind !== 'copy' ? (savedBytes ?? estimateSavedBytes(outSize.w, outSize.h, fmt, qual)) : undefined;
    const toast = {
      id: ++toastSeq,
      kind,
      source,
      width: outSize.w,
      height: outSize.h,
      ...(frameUrl ? { thumbUrl: frameUrl } : {}),
      ...(hex ? { hex } : {}),
      ...(fullPath ? { savedPath: fullPath } : {}),
      ...(name ? { savedName: name } : {}),
      ...(bytes !== undefined ? { savedBytes: bytes } : {}),
      format: fmt,
      quality: qual,
      scaleMode: scale,
      canScale1x,
      targetFolder,
      fellBackPictures: false,
      occludedIncluded: false,
      morphed,
      canDraw,
      ...(canDraw && combos.draw ? { drawKey: combos.draw } : {}),
      duration,
    };
    lastToast = toast;
    emit({ type: 'captureToast', toast });
  };

  // ── 이동형 업데이트 팝업 시뮬레이션 ──
  const defaultUpdateChannel =
    platform === 'macos' ? 'mac-app' : channel === 'msix-direct' ? 'win-msix' : 'win-exe';
  const defaultTotalBytes = platform === 'macos' ? 9017754 : 7759462;
  /** @type {import('./index.js').UpdateState} */
  let updateState = {
    revision: 1,
    offerId: `fake:1:2.0.10:${defaultUpdateChannel}`,
    actionKind: defaultUpdateChannel === 'win-portable' ? 'downloadPortable' : 'install',
    status: 'available',
    channel: defaultUpdateChannel,
    currentVersion: '2.0.10',
    nextVersion: '2.0.10',
    releaseDate: '2026-12-04',
    sizeBytes: defaultTotalBytes,
    signatureState: 'trusted',
    releaseUrl: 'https://github.com/djqanrudgns12/screen-ink/releases/tag/v2.0.10',
    notes: {
      highlights: [
        '클립보드 보관함: 최근 복사한 글과 그림을 한곳에서 바로 다시 써요',
        '요소 라이브러리: 캡처·판서에 도형과 아이콘을 검색해 넣어요',
      ],
      changes: [
        '테두리 없는 타이머: 크기를 자유롭게 바꾸고 화면에 띄워 둬요',
        '텍스트 핀 바로 수정: 붙여 넣은 글자를 바로 눌러 즉시 고쳐요',
        'Windows 빠른 캡처 키: 기본 키를 F2에서 Ctrl+F1로 바꿨어요',
      ],
      items: [
        {
          category: 'feature',
          title: '클립보드 보관함',
          summary: '최근 복사한 글과 그림을 한곳에서 바로 다시 써요',
        },
        {
          category: 'feature',
          title: '요소 라이브러리',
          summary: '캡처·판서에 도형과 아이콘을 검색해 넣어요',
        },
        {
          category: 'polish',
          title: '테두리 없는 타이머',
          summary: '크기를 자유롭게 바꾸고 화면에 띄워 둬요',
        },
        {
          category: 'polish',
          title: '텍스트 핀 바로 수정',
          summary: '붙여 넣은 글자를 바로 눌러 즉시 고쳐요',
        },
        {
          category: 'fix',
          title: 'Windows 빠른 캡처 키',
          summary: '기본 키를 F2에서 Ctrl+F1로 바꿨어요',
        },
      ],
      totalCount: 5,
    },
    progress: {
      percent: 0,
      downloadedBytes: 0,
      totalBytes: defaultTotalBytes,
      speedBytesPerSec: 0,
      etaSeconds: null,
    },
    steps: {
      feed: 'done',
      download: 'wait',
      verify: 'wait',
      apply: 'wait',
    },
    error: null,
  };
  // 개발 미리보기: ?updatePreview=<채널>:<상태>[:busy][:unknown]
  // 예) win-store:available, win-store:applying, win-exe:downloading, mac-app:error:busy
  // busy는 핀 하나를 연 상태(Store 판 설치 막힘), unknown은 새 판 번호를 모르는 Store 제안.
  const updatePreview = String(new URLSearchParams(globalThis.location?.search).get('updatePreview') ?? '');
  if (updatePreview) {
    const [pvChannel, pvStatus = 'available', ...pvFlags] = updatePreview.split(':');
    const isStorePreview = pvChannel === 'win-store';
    const total = Number(updateState.sizeBytes) || defaultTotalBytes;
    const pct = { available: 0, downloading: 48, verifying: 100, ready: 100, applying: isStorePreview ? 47 : 100, error: 38 }[pvStatus] ?? 0;
    const steps = {
      available: { feed: 'done', download: 'wait', verify: 'wait', apply: 'wait' },
      downloading: { feed: 'done', download: 'active', verify: 'wait', apply: 'wait' },
      verifying: { feed: 'done', download: 'done', verify: 'active', apply: 'wait' },
      ready: { feed: 'done', download: 'done', verify: 'done', apply: 'wait' },
      applying: { feed: 'done', download: 'done', verify: 'done', apply: 'active' },
      error: { feed: 'done', download: 'error', verify: 'wait', apply: 'wait' },
    }[pvStatus];
    updateState = {
      ...updateState,
      channel: pvChannel || updateState.channel,
      offerId: isStorePreview ? (pvFlags.includes('unavailable') ? 'store:unavailable' : 'store:2.0.6') : updateState.offerId,
      status: pvStatus,
      nextVersion: isStorePreview && pvFlags.includes('unknown') ? '—' : '2.0.6',
      sizeBytes: isStorePreview ? null : total,
      releaseUrl: isStorePreview ? null : updateState.releaseUrl,
      notes: isStorePreview ? { highlights: [], changes: [] } : updateState.notes,
      progress: {
        percent: pct,
        downloadedBytes: isStorePreview ? 0 : Math.round((total * pct) / 100),
        totalBytes: isStorePreview ? 0 : total,
        speedBytesPerSec: pvStatus === 'downloading' ? 3565158 : 0,
        etaSeconds: pvStatus === 'downloading' ? 2 : null,
      },
      steps: steps ?? updateState.steps,
      error: pvStatus === 'error' ? { step: isStorePreview ? 'store' : 'download', message: '' } : null,
    };
    if (pvFlags.includes('busy')) {
      pins.set(9999, { kind: 'image', w: 320, h: 200, visible: true });
    }
  }
  const checkResults = new Map();
  /** @type {ReturnType<typeof setTimeout>[]} */
  const updateTimers = [];
  const clearUpdateTimers = () => {
    while (updateTimers.length > 0) {
      const id = updateTimers.pop();
      if (id !== undefined) clearTimeout(id);
    }
  };
  const emitUpdate = (bumpRevision = true) => {
    if (bumpRevision) {
      updateState = { ...updateState, revision: (updateState.revision ?? 0) + 1 };
    }
    emit({ type: 'update', update: structuredClone(updateState) });
  };
  const startFakeUpdateSequence = () => {
    clearUpdateTimers();
    const total = Number(updateState.sizeBytes) || defaultTotalBytes;
    updateState = {
      ...updateState,
      status: 'downloading',
      signatureState: 'trusted',
      error: null,
      progress: {
        percent: 12,
        downloadedBytes: Math.round(total * 0.12),
        totalBytes: total,
        speedBytesPerSec: 3250585,
        etaSeconds: 2,
      },
      steps: { feed: 'done', download: 'active', verify: 'wait', apply: 'wait' },
    };
    emitUpdate();

    const stages = [
      { delay: 220, percent: 48, speed: 3565158, eta: 1, status: 'downloading' },
      { delay: 440, percent: 84, speed: 3774873, eta: 1, status: 'downloading' },
      { delay: 660, percent: 100, speed: 0, eta: null, status: 'verifying' },
      { delay: 900, percent: 100, speed: 0, eta: null, status: 'ready' },
    ];
    for (const st of stages) {
      updateTimers.push(
        setTimeout(() => {
          if (st.status === 'downloading') {
            updateState = {
              ...updateState,
              status: 'downloading',
              progress: {
                percent: st.percent,
                downloadedBytes: Math.round((total * st.percent) / 100),
                totalBytes: total,
                speedBytesPerSec: st.speed,
                etaSeconds: st.eta,
              },
              steps: { feed: 'done', download: 'active', verify: 'wait', apply: 'wait' },
            };
          } else if (st.status === 'verifying') {
            updateState = {
              ...updateState,
              status: 'verifying',
              progress: { percent: 100, downloadedBytes: total, totalBytes: total, speedBytesPerSec: 0, etaSeconds: null },
              steps: { feed: 'done', download: 'done', verify: 'active', apply: 'wait' },
            };
          } else {
            updateState = {
              ...updateState,
              status: 'ready',
              signatureState: 'verified',
              progress: { percent: 100, downloadedBytes: total, totalBytes: total, speedBytesPerSec: 0, etaSeconds: null },
              steps: { feed: 'done', download: 'done', verify: 'done', apply: 'wait' },
            };
          }
          emitUpdate();
        }, st.delay),
      );
    }
  };

  const zoomText = (z) => (Math.round(z * 100) % 10 === 0 ? z.toFixed(1) : z.toFixed(2));
  const drawIslandEvent = () => {
    const zoomLinked = Boolean(drawSession?.zoomLinked);
    const base = {
      kind: 'mode',
      mode: zoomLinked ? 'zoom-draw' : drawSession?.board ? 'board' : 'draw',
      monitorId: 0,
      ...(typeof look.idleDim === 'boolean' ? { idleDim: look.idleDim } : {}),
      ...(typeof look.avoid === 'boolean' ? { avoid: look.avoid } : {}),
    };
    if (drawSession?.board || look.background !== 'frame') {
      const bgId = normalizeBoardBg(look.background);
      const isEn = settings['general.lang'] === 'en';
      const label = (isEn ? BOARD_SHORT_EN[bgId] : BOARD_SHORT_KO[bgId]) ?? (isEn ? 'Dot White' : '도트 화이트');
      return {
        ...base, variant: 'board', penColor: look.color,
        ...(look.penHex ? { penHex: look.penHex } : {}),
        text: isEn ? `Board · ${label}` : `칠판 · ${label}`, value: `${look.pageIndex + 1} / ${look.pageCount}`,
        ...(zoomLinked ? { detail: '우클릭 지우고 이동 · 휠 배율 · Esc 종료' } : {}),
        hints: zoomLinked
          ? [{ key: '우클릭', label: '지우고 이동' }, { key: 'Esc', label: '종료' }, { key: '?', label: '단축키' }]
          : [{ key: 'W·K', label: '바탕' }, { key: 'Esc', label: '보관' }, { key: '?', label: '단축키' }],
      };
    }
    if (look.suggestion) {
      return { ...base, variant: 'draw', text: look.suggestion, penColor: look.color, ...(look.penHex ? { penHex: look.penHex } : {}), penWidth: `${Math.round(look.widthPx)}px`, button: { label: '바꾸기', action: 'draw.acceptSuggestion' } };
    }
    const restoreKey = combos['d-restore'];
    const hint = zoomLinked
      ? '우클릭 지우고 이동 · 휠 배율 · Esc 종료'
      : drawSession?.hasKept && !drawSession.restoreOnOpen && restoreKey
        ? `${restoreKey} 이전 판서`
        : undefined;
    return {
      ...base, variant: 'draw', text: `판서 · ${DRAW_TOOLS[look.tool] ?? '펜'}`, penColor: look.color, ...(look.penHex ? { penHex: look.penHex } : {}), penWidth: `${Math.round(look.widthPx)}px`,
      ...(look.zoom > 1 ? { value: `×${zoomText(look.zoom)}` } : {}),
      ...(hint ? { detail: hint } : {}),
      hints: zoomLinked
        ? [{ key: '우클릭', label: '지우고 이동' }, { key: 'Esc', label: '종료' }, { key: '?', label: '단축키' }]
        : [{ key: 'Esc', label: '보관' }, { key: '?', label: '단축키' }],
    };
  };
  const keptIsland = () => ({ kind: 'result', text: combos.restore ? `판서를 보관했어요 · ${combos.restore}` : '판서를 보관했어요' });
  const keptCompatOf = (stored, mon = { id: 0, bounds: screenBounds, scale: primaryScale }) => {
    if (!stored) return 'none';
    if (stored.monitorId !== (mon?.id ?? 0)) return 'differentMonitor';
    if (
      stored.physW !== (mon?.bounds?.w ?? screenBounds.w) ||
      stored.physH !== (mon?.bounds?.h ?? screenBounds.h) ||
      Math.abs(Number(stored.scale || 1) - Number(mon?.scale || primaryScale)) > 1e-4
    ) {
      return 'rescaled';
    }
    return 'same';
  };
  /** 보관 규칙: keep && 설정 draw.keep && 항목 ≥ 1. 설정이 꺼져 있으면 있던 것도 지운다. */
  const keepInk = (session, keep, payload) => {
    if (!settings['draw.keep']) { kept = null; return false; }
    if (!keep || inkItems(payload?.document) < 1) return false;
    const mon = session?.monitor ?? { id: 0, bounds: screenBounds, scale: primaryScale };
    const fp = session?.layoutFingerprint ?? primaryFingerprint;
    kept = {
      monitorId: mon.id ?? 0,
      layoutFingerprint: fp,
      physW: mon.bounds?.w ?? screenBounds.w,
      physH: mon.bounds?.h ?? screenBounds.h,
      scale: mon.scale ?? primaryScale,
      board: Boolean(session?.board),
      document: payload.document,
    };
    return true;
  };
  const discardSuspendedDrawIfAny = () => {
    pendingDrawCapture = null;
    pendingResume = null;
    if (!suspendedDraw) return;
    const sus = suspendedDraw;
    suspendedDraw = null;
    const doc = sus.resume?.document;
    if (settings['draw.keep'] && inkItems(doc) >= 1) {
      keepInk(sus.session, true, { document: doc });
    }
  };
  const resumeSuspendedDrawIfAny = () => {
    if (!suspendedDraw) return false;
    const sus = suspendedDraw;
    suspendedDraw = null;
    if (!settings['draw.keep']) kept = null;
    sessionSeq += 1;
    const mon = {
      ...(sus.session.monitor ?? { id: 0, bounds: screenBounds, work: { ...screenBounds, h: 1040 }, primary: true }),
      scale: primaryScale,
    };
    drawSession = {
      ...sus.session,
      session: sessionSeq,
      monitor: mon,
      layoutFingerprint: primaryFingerprint,
      initialView: sus.view,
      restoreOnOpen: false,
      resumeOnOpen: sus.resume != null,
      hasKept: Boolean(kept),
      keptCompatible: keptCompatOf(kept, mon),
    };
    pendingResume = sus.resume != null ? { session: sessionSeq, resume: structuredClone(sus.resume) } : null;
    look = { ...sus.look };
    mode = {
      mode: 'draw',
      session: sessionSeq,
      board: Boolean(sus.session.board),
      ...(sus.session.zoomLinked ? { zoomLinked: true } : {}),
      monitorId: mon.id ?? 0,
      startedMs: Date.now(),
    };
    emit({ type: 'draw', draw: drawSession });
    changed();
    island(drawIslandEvent());
    return true;
  };
  /** Rust가 먼저 끝냄(같은 키·다른 모드·잠금) — 늦은 drawFinish 한 번을 받는다. */
  const endDraw = (quiet) => {
    pendingDrawCapture = null;
    pendingResume = null;
    if (mode.mode !== 'draw') return;
    ended = { session: mode.session, board: mode.board, quiet, monitor: drawSession?.monitor, layoutFingerprint: drawSession?.layoutFingerprint };
    mode = { mode: 'idle' };
    drawSession = null;
    changed();
    island({ kind: 'end', text: '' });
  };
  // ── 실시간 확대 흉내(진짜 계산은 Rust ink-domain::zoom) ──
  // 한 칸 = 0.1× 격자(1.0×~8.0×) — Rust `wheel_target`. 미리보기는 부드러운 전환 없이 목표로 바로 간다
  const normZero = (v) => (Object.is(v, -0) || v === 0 ? 0 : v);
  const clampZoomOrigin = (ox, oy, s) => {
    const sc = Math.min(8, Math.max(1, Number.isFinite(s) ? Number(s) : 1));
    const maxOx = Math.max(0, screenBounds.w - screenBounds.w / sc);
    const maxOy = Math.max(0, screenBounds.h - screenBounds.h / sc);
    const cx = Number.isFinite(ox) ? Math.min(maxOx, Math.max(0, Number(ox))) : 0;
    const cy = Number.isFinite(oy) ? Math.min(maxOy, Math.max(0, Number(oy))) : 0;
    return { ox: normZero(cx), oy: normZero(cy), scale: sc };
  };
  const centeredZoomOrigin = (s) => clampZoomOrigin(
    (screenBounds.w * (1 - 1 / s)) / 2,
    (screenBounds.h * (1 - 1 / s)) / 2,
    s,
  );
  const scaleLabel = (s) => `×${(Math.round(s * 10) / 10).toFixed(1)}`;
  const zoomView = () => ({
    session: mode.session,
    monitorId: 0,
    monitorLabel: '모니터 1',
    scale: zoomScale,
    scaleLabel: scaleLabel(zoomScale),
    monitorScale: primaryScale,
    viewport: {
      x: zoomOrigin.ox / screenBounds.w,
      y: zoomOrigin.oy / screenBounds.h,
      w: Math.min(1, 1 / zoomScale),
      h: Math.min(1, 1 / zoomScale),
    },
    cursorCss: { x: screenBounds.w / (2 * primaryScale), y: screenBounds.h / (2 * primaryScale) },
    cursorStyle: String(settings['zoom.cursorStyle'] || 'brackets'),
    showMinimap: Boolean(settings['zoom.minimap']),
    locked: zoomLocked,
  });
  const zoomIsland = () => {
    const noTap = isMac && perms?.accessibility === false;
    // 판서 키는 지금 단축키(맥 기호 표기) — Rust `island.zoom.detailNoTap`의 {drawKey}와 같다
    const drawKey = (combos.draw || '').replace('Ctrl+', '⌃').replace('Option+', '⌥').replace('Shift+', '⇧').replace('Cmd+', '⌘');
    return island({
      kind: 'mode', mode: 'zoom', variant: 'zoom', text: '실시간 확대', monitorId: 0,
      detail: noTap ? `휠 배율 · ${drawKey} 판서 · Esc 종료` : '마우스 휠 배율 · 좌클릭 판서 · Esc 종료',
      value: scaleLabel(zoomScale),
      hints: [
        { key: '휠', label: '배율' },
        noTap ? { key: drawKey, label: '판서' } : { key: '좌클릭', label: '즉시 판서' },
        { key: 'Esc', label: '종료' },
      ],
    });
  };
  const endZoom = () => {
    suspendedZoom = null;
    if (mode.mode !== 'liveZoom') return;
    mode = { mode: 'idle' };
    zoomScale = 0;
    zoomOrigin = { ox: 0, oy: 0 };
    zoomLocked = false;
    emit({ type: 'zoom', zoom: null });
    island({ kind: 'end', text: '' });
    changed();
  };
  const openZoomDraw = () => {
    if (mode.mode !== 'liveZoom') return;
    suspendedZoom = { scale: zoomScale, ox: zoomOrigin.ox, oy: zoomOrigin.oy };
    const view = zoomHandoffView();
    const drawFrameUrl = nextFrameUrl ?? frameUrl;
    nextFrameUrl = null;
    nextView = null;
    lastRange = null;
    discarded = null;
    zoomScale = 0;
    zoomOrigin = { ox: 0, oy: 0 };
    zoomLocked = false;
    emit({ type: 'zoom', zoom: null });
    if (!settings['draw.keep']) kept = null;
    sessionSeq += 1;
    const bounds = { ...screenBounds };
    const mon = { id: 0, bounds, work: { ...bounds, h: 1040 }, scale: primaryScale, primary: true, ...(drawFrameUrl ? { frameUrl: drawFrameUrl } : {}) };
    drawSession = {
      session: sessionSeq, board: false,
      monitor: mon,
      layoutFingerprint: primaryFingerprint, initialView: view,
      restoreOnOpen: false, hasKept: Boolean(kept), keptCompatible: keptCompatOf(kept, mon), cursor: { x: 960, y: 540 },
      zoomLinked: true,
      deferRightClickUp: platform === 'macos' && perms?.accessibility === false,
      boardTemplate: normalizeBoardBg(settings['board.defaultTemplate'] || 'white-dot'),
      autoInkColor: Boolean(settings['board.autoInkColor'] ?? true),
      initialDrawColor: settings['draw.color'] || 'R',
    };
    look = { color: settings['draw.color'], penHex: null, tool: 'pen', widthPx: settings['draw.width'], zoom: view.s, pageIndex: 0, pageCount: 1, background: 'frame' };
    mode = { mode: 'draw', session: sessionSeq, board: false, zoomLinked: true, monitorId: 0, startedMs: Date.now() };
    emit({ type: 'draw', draw: drawSession });
    changed();
    island(drawIslandEvent());
  };
  const endCaptureQuiet = () => {
    if (mode.mode !== 'capture') return;
    mode = { mode: 'idle' };
    clearCaptureInput();
    annot.tool = null;
    annot.pending = null;
    annot.depths.clear();
    annot.undoStack = [];
    annot.redoStack = [];
    changed();
    island({ kind: 'end', text: '' });
  };
  const startZoom = () => {
    discardSuspendedDrawIfAny();
    endZoom();
    discarded = null;
    if (mode.mode === 'capture') endCaptureQuiet();
    sessionSeq += 1;
    mode = { mode: 'liveZoom', session: sessionSeq, monitorId: 0, startedMs: Date.now() };
    zoomScale = Number(settings['zoom.startScale'] ?? 1.2);
    const centered = centeredZoomOrigin(zoomScale);
    zoomOrigin = { ox: centered.ox, oy: centered.oy };
    zoomLocked = false;
    changed();
    zoomIsland();
    emit({ type: 'zoom', zoom: zoomView() });
  };
  const stepZoom = (notches, snap) => {
    if (!Number.isFinite(notches) || notches === 0) return;
    let next;
    if (snap) {
      const tenths = zoomScale * 10;
      const n = Math.max(1, Math.round(Math.abs(notches)));
      const nextT = notches < 0 ? Math.floor(tenths + 1e-6) + n : Math.ceil(tenths - 1e-6) - n;
      next = Math.min(80, Math.max(10, Math.round(nextT))) / 10;
    } else {
      next = Math.min(8, Math.max(1, zoomScale - notches * 0.1));
    }
    if (Math.abs(next - zoomScale) < 1e-9) return;
    const prevScale = zoomScale > 0 ? zoomScale : 1;
    const centerOx = zoomOrigin.ox + screenBounds.w / (2 * prevScale);
    const centerOy = zoomOrigin.oy + screenBounds.h / (2 * prevScale);
    const nextOrigin = clampZoomOrigin(
      centerOx - screenBounds.w / (2 * next),
      centerOy - screenBounds.h / (2 * next),
      next,
    );
    zoomScale = next;
    zoomOrigin = { ox: nextOrigin.ox, oy: nextOrigin.oy };
    zoomIsland();
    emit({ type: 'zoom', zoom: zoomView() });
  };
  // ── 이어받기 흉내(진짜 계산은 Rust ink-domain::zoom::to_draw_transform · from_draw_transform · fit_rect_view) ──
  /** 확대 중 판서(5.3): 현재 뷰포트(ox, oy, scale)와 모니터 배율을 그대로 판서 변환으로 넘긴다 */
  const zoomHandoffView = () => ({
    s: zoomScale,
    tx: normZero(-(zoomOrigin.ox / primaryScale) * zoomScale),
    ty: normZero(-(zoomOrigin.oy / primaryScale) * zoomScale),
  });
  const fromDrawTransform = (view, fallback) => {
    const rawS = Number.isFinite(view?.s) ? Number(view.s) : (fallback?.scale ?? 1.2);
    const s = Math.min(8, Math.max(1, rawS));
    const rawOx = Number.isFinite(view?.tx)
      ? (-Number(view.tx) / s) * primaryScale
      : (fallback?.ox ?? (screenBounds.w * (1 - 1 / s)) / 2);
    const rawOy = Number.isFinite(view?.ty)
      ? (-Number(view.ty) / s) * primaryScale
      : (fallback?.oy ?? (screenBounds.h * (1 - 1 / s)) / 2);
    return clampZoomOrigin(rawOx, rawOy, s);
  };
  /** [판서로]: 고른 범위(물리 px)가 논리 화면 88%에 꽉 차게(0.01 내림, 1~8), 가운데로 옮긴 뒤 문서 안에 가둠 */
  const fitRectView = (r, vw = screenBounds.w / primaryScale, vh = screenBounds.h / primaryScale) => {
    const selW = r.w / primaryScale;
    const selH = r.h / primaryScale;
    const cx = (r.x - screenBounds.x) / primaryScale + selW / 2;
    const cy = (r.y - screenBounds.y) / primaryScale + selH / 2;
    const fit = Math.min((0.88 * vw) / selW, (0.88 * vh) / selH);
    const s = Math.min(8, Math.max(1, Math.floor(fit * 100 + 1e-9) / 100));
    const clampAxis = (t, view, content) => {
      const free = view - content;
      return free <= 0 ? Math.min(0, Math.max(free, t)) : Math.min(free, Math.max(0, t));
    };
    return { s, tx: normZero(clampAxis(vw / 2 - cx * s, vw, vw * s)), ty: normZero(clampAxis(vh / 2 - cy * s, vh, vh * s)) };
  };
  const toDrawButton = () => ({ secondaryButton: { label: '판서로', action: 'capture.toDraw' }, ...(combos.draw ? { secondaryButtonKey: combos.draw } : {}) });

  return {
    async getState() { return state(); },
    async getStorageStats() {
      return {
        folder: String(settings['output.folder'] || defaultOutputFolder),
        imageCount: savedImageCount,
        exists: true,
      };
    },
    async updateSetting(path, value) {
      if (!(path in settings)) return { ok: false, error: `모르는 설정: ${path}`, state: state() };
      if (path === 'onboarding.step') {
        const step = Number(value);
        if (!Number.isInteger(step) || step < 0 || step > 4) {
          return { ok: false, error: '0~4만 가능해요', state: state() };
        }
      }
      if (path === 'zoom.startScale') {
        const n = Number(value);
        const tenths = Math.round(n * 10);
        if (!Number.isFinite(n) || Math.abs(n * 10 - tenths) > 1e-6 || tenths < 11 || tenths > 30) {
          return { ok: false, error: '1.1~3.0 사이로 정해 주세요', state: state() };
        }
        value = tenths / 10;
      }
      if (path === 'capture.fixedWidth' || path === 'capture.fixedHeight') {
        const n = Number(value);
        if (!Number.isInteger(n) || n < 1 || n > 8192) {
          return { ok: false, error: '1~8192 사이 정수만 가능해요', state: state() };
        }
        value = n;
      }
      if (path === 'pin.mixPool' && (!Array.isArray(value) || value.filter((t) => PIN_THEME_LIST.includes(t)).length === 0)) {
        return { ok: false, error: '최소 1개 이상 선택해야 해요', state: state() };
      }
      history.push({ kind: 'setting', path, prev: settings[path] });
      settings[path] = value; settingsRevision += 1;
      if (path === 'capture.historyMax') {
        const max = Math.max(0, Number(value) || 0);
        historyCount = Math.min(historyCount, max);
      }
      if (path === 'telemetry.enabled' && value === false) {
        telemetryItems.length = 0;
      }
      changed();
      if (path.startsWith('pin.')) syncPinStyles();
      if (path.startsWith('clipboard.')) syncVaultFromSettings();
      if (mode.mode === 'liveZoom' && (path === 'zoom.cursorStyle' || path === 'zoom.minimap')) {
        emit({ type: 'zoom', zoom: zoomView() });
      }
      return { ok: true, state: state() };
    },
    async previewShortcut(id, combo) { const s = catalog.slots.find((x) => x.id === id); return judge(s, combo); },
    async setShortcut(id, combo) {
      const slot = catalog.slots.find((x) => x.id === id);
      const prev = combos[id];
      combos[id] = combo;
      const j = judge(slot, combo);
      if (j.status === 'conflict') {
        combos[id] = prev;
        const used = new Set(Object.values(combos));
        return { ok: false, status: 'conflict', reason: j.reason, suggestions: suggestPool.filter((c) => !used.has(c) && !SNIPASTE.has(c)).slice(0, 3) };
      }
      history.push({ kind: 'shortcut', id, prev });
      if (id === 'window' && combo !== 'F2') noticeState = null;
      changed();
      island({ kind: 'result', text: combo ? `${combo.replaceAll('+', ' ')}로 바꿨어요` : '비웠어요 · 트레이 메뉴로 시작할 수 있어요', button: { label: '되돌리기', action: 'undo' } });
      return { ok: true, status: j.status };
    },
    async resetShortcutGroup(group) {
      for (const s of catalog.slots.filter((x) => x.group === group)) combos[s.id] = (platform === 'macos' ? defaults.slots[s.id].mac : defaults.slots[s.id].win) || '';
      if (combos.window !== 'F2') noticeState = null;
      changed(); return state();
    },
    async undo() {
      const h = history.pop();
      if (!h) return { ok: false, state: state() };
      if (h.kind === 'setting') settings[h.path] = h.prev;
      else if (h.kind === 'whole') { Object.assign(settings, h.settings); Object.assign(combos, h.combos); }
      else combos[h.id] = h.prev;
      settingsRevision += 1;
      changed();
      syncPinStyles();
      syncVaultFromSettings();
      if (mode.mode === 'liveZoom') emit({ type: 'zoom', zoom: zoomView() });
      return { ok: true, state: state() };
    },
    async previewImport() {
      const changes = Object.entries(IMPORT_FILE)
        .filter(([path, after]) => valueOf(path) !== after)
        .map(([path, after]) => ({ path, before: valueOf(path), after }));
      return {
        cancelled: false,
        path: isMac ? '~/Desktop/Shookshok-settings-2026-11-25.json' : 'C:\\Users\\…\\Desktop\\Shookshok-settings-2026-11-25.json',
        ok: true,
        changes,
        warnings: [],
      };
    },
    async applyImport() {
      history.push({ kind: 'whole', settings: { ...settings }, combos: { ...combos } });
      for (const [path, after] of Object.entries(IMPORT_FILE)) {
        if (path.startsWith('shortcuts.')) combos[path.slice(10)] = after; else settings[path] = after;
      }
      if (combos.window !== 'F2') noticeState = null;
      settingsRevision += 1;
      changed();
      if (mode.mode === 'liveZoom') emit({ type: 'zoom', zoom: zoomView() });
      island({ kind: 'result', text: '설정을 가져왔어요', button: { label: '되돌리기', action: 'undo' } });
      return { ok: true, state: state() };
    },
    async resetAll() {
      discardSuspendedDrawIfAny();
      Object.assign(settings, defaultSettingsFor(platform, 'ko'));
      for (const id of Object.keys(combos)) combos[id] = (isMac ? defaults.slots[id].mac : defaults.slots[id].win) || '';
      if (combos.window !== 'F2') noticeState = null;
      kb = { ...kb, fkeyStatus: initialFkeyStatus, verified: false };
      history.length = 0;
      if (settings['telemetry.enabled'] === false) {
        telemetryItems.length = 0;
      }
      settingsRevision += 1;
      changed();
      syncPinStyles();
      syncVaultFromSettings();
      if (mode.mode === 'liveZoom') emit({ type: 'zoom', zoom: zoomView() });
      island({ kind: 'result', text: '처음 상태로 되돌렸어요' });
      return state();
    },
    async systemFonts() {
      return isMac
        ? ['Apple SD Gothic Neo', 'Nanum Gothic', 'Nanum Myeongjo', 'Pretendard', 'JetBrains Mono']
        : ['Malgun Gothic', 'NanumGothic', 'Batang', 'Pretendard', 'D2Coding'];
    },
    async audioInputs() {
      return isMac
        ? [
            { id: 'built-in', label: 'MacBook Pro 마이크' },
            { id: 'usb', label: 'USB 마이크' },
          ]
        : [];
    },
    async shortcutCapture(active) {
      shortcutCapturing = Boolean(active);
    },
    /** 시험용: 단축키 녹화 중인지 */
    isShortcutCapturing() { return shortcutCapturing; },
    async setHotkeysEnabled(enabled) {
      hotkeysEnabled = enabled; changed();
      island(enabled ? { kind: 'info', text: '단축키를 다시 켰어요' } : { kind: 'off', text: '단축키를 잠시 껐어요', detail: isMac ? '⌥`' : 'Alt+`' });
      return state();
    },
    // 고르기 흉내: 커서 주변에 큰 것 → 작은 것 사슬(화면 › 창 › 표 › 2행)을 만들고 휠로 단계를 바꾼다.
    async captureInput(input) {
      const order = input.order;
      if (mode.mode !== 'capture') return;
      const s = (capture ??= { phase: 'hover', level: 3, p: { x: 760, y: 420 }, rect: null, down: null, help: false, seq: 0, gestureId: 0, alt: false });
      if (order) {
        if (order.session !== mode.session) return;
        const applied = s.appliedSerials ??= new Map();
        const pending = s.pendingInputs ??= [];
        if (order.serial <= (applied.get(order.monitorId) ?? 0)
          || pending.some((p) => p.order.monitorId === order.monitorId && p.order.serial === order.serial)) return;
        if ((input.type === 'key' && (input.key === 'Escape' || input.code === 'Escape'))
          || (input.type === 'command' && input.name === 'cancel')) {
          applied.set(order.monitorId, order.serial);
          for (let i = pending.length - 1; i >= 0; i--) {
            if (pending[i].order.monitorId === order.monitorId && pending[i].order.serial <= order.serial) {
              pending.splice(i, 1)[0].resolve(null);
            }
          }
          const { order: _order, ...cancel } = input;
          return this.captureInput(cancel);
        }
        if (pressEnded(s, order)) {
          acknowledgeDiscard(s, order);
          drainCaptureInputs(s, (payload) => this.captureInput(payload));
          return null;
        }
        const result = new Promise((resolve, reject) => pending.push({
          order, input, resolve, reject, takeover: CAPTURE_TAKEOVER_INPUTS.has(input.type),
          deadline: nowMs() + CAPTURE_INPUT_GRACE_MS,
        }));
        drainCaptureInputs(s, (payload) => this.captureInput(payload));
        return result;
      }
      if (input.type === 'moveBatch' && input.session != null && input.session !== mode.session) return;
      if (input.type === 'finishCustom') {
        const modeKind = mode.kind;
        if (mode.session !== input.session || !['fixed', 'freehand', 'scroll'].includes(modeKind)) return;
        const isEn = settings['general.lang'] === 'en';
        // 고정 영역 Enter는 점 없이 온다 — Rust처럼 지금 커서(가짜: 화면 가운데) 기준
        const rawPoints = input.points.length || modeKind !== 'fixed' ? input.points : [{ x: 960, y: 540 }];
        if (!rawPoints.length) return;
        const points = modeKind === 'freehand' ? rawPoints.slice(0, 4096) : rawPoints;
        const clamped = points.map((p) => ({
          x: Math.max(0, Math.min(1919, Math.round(p.x))),
          y: Math.max(0, Math.min(1079, Math.round(p.y))),
        }));
        const minX = Math.min(...clamped.map((p) => p.x));
        const minY = Math.min(...clamped.map((p) => p.y));
        const maxX = Math.max(...clamped.map((p) => p.x));
        const maxY = Math.max(...clamped.map((p) => p.y));
        const rawW = maxX - minX + 1;
        const rawH = maxY - minY + 1;
        if (modeKind === 'freehand' && (clamped.length < 3 || rawW <= 2 || rawH <= 2)) {
          island({ kind: 'info', text: isEn ? 'Draw a slightly larger shape' : '모양을 조금 더 크게 그려 주세요' });
          return;
        }
        const w = modeKind === 'fixed' ? Math.min(1920, settings['capture.fixedWidth']) : rawW;
        const h = modeKind === 'fixed' ? Math.min(1080, settings['capture.fixedHeight']) : rawH;
        const x =
          modeKind === 'fixed'
            ? Math.max(0, Math.min(1920 - w, clamped[0].x - Math.floor(w / 2)))
            : minX;
        const y =
          modeKind === 'fixed'
            ? Math.max(0, Math.min(1080 - h, clamped[0].y - Math.floor(h / 2)))
            : minY;
        // Rust와 같은 최소 크기(논리 48×160 pt, 가짜 모니터는 배율 1)
        if (modeKind === 'scroll') {
          if (w < 48 || h < 160) {
            island({ kind: 'info', text: isEn ? 'Select a larger scrolling area' : '스크롤할 영역을 조금 더 크게 골라 주세요' });
            return;
          }
          endCaptureQuiet();
          const resultRect = { x, y, w, h: Math.min(16383, h * 3) };
          scrollSession = { rect: { x, y, w, h }, resultRect };
          const cancelKey = combos['c-cancel'] || 'Esc';
          const finishKey = combos.scroll || '';
          island({
            kind: 'mode',
            mode: 'scroll',
            variant: 'scroll',
            text: isEn ? 'Capturing scrolling content' : '스크롤 캡처 중',
            button: { label: isEn ? 'Finish' : '완료', action: 'capture.scrollFinish', ...(finishKey ? { key: finishKey } : {}) },
            secondaryButton: { label: isEn ? 'Cancel' : '취소', action: 'capture.scrollCancel' },
            secondaryButtonKey: cancelKey,
            hints: [{ key: cancelKey, label: isEn ? 'Cancel' : '취소' }],
          });
          return;
        }
        endCaptureQuiet();
        lastRange = { x, y, w, h };
        rememberCapture(lastRange);
        changed();
        emitCaptureToast({ kind: settings['capture.result'] || 'copy', source: modeKind, rect: lastRange, canDraw: true });
        resumeSuspendedDrawIfAny();
        return;
      }
      const chainAt = (p) => [
        { name: '화면', r: monitorAt(p).bounds },
        { name: '창', r: { x: 240, y: 120, w: 1440, h: 820 } },
        { name: '표', r: { x: Math.max(240, p.x - 360), y: Math.max(120, p.y - 120), w: 720, h: 240 } },
        { name: '2행', r: { x: Math.max(240, p.x - 360), y: p.y - 20, w: 720, h: 40 } },
      ];
      const pushChannel = (streamEv) => {
        for (const fn of channelSubs.values()) fn(streamEv);
      };
      const emitView = (alt = s.alt) => {
        const chain = chainAt(s.p);
        const rect = s.phase === 'hover' ? chain[s.level].r : s.rect;
        const activeTool = s.phase === 'confirmed' && annot.session === mode.session ? annot.tool : null;
        const hasSession = annot.session === mode.session;
        const view = {
          session: mode.session,
          phase: s.phase,
          rect,
          path: chain.map((c) => c.name),
          level: s.phase === 'hover' ? s.level : -1,
          guides: [],
          magnet: !alt,
          cursorIncluded: false,
          help: s.help,
          seq: s.cancellingOwner ? undefined : s.seq,
          gestureSeq: s.gestureId || undefined,
          gestureId: s.appliedSerials ? (s.pressId ?? 0) : (s.phase === 'drag' ? s.gestureId : undefined),
          viewSeq: (s.viewSeq = (s.viewSeq ?? 0) + 1),
          snapState: { x: null, y: null },
          cursor: { ...s.p },
          annotTool: activeTool,
          annotCanUndo: hasSession && annot.undoStack.length > 0,
          annotCanRedo: hasSession && annot.redoStack.length > 0,
          // 숨은 설정 capture.evidence: 작은 것 → 큰 것
          ...(settings['capture.evidence'] && s.phase === 'hover'
            ? { evidence: [...chain].reverse().map((c, i) => ({ rect: c.r, label: c.name, score: [0.86, 0.74, 0.61, 0.3][i], sources: ['W·A·V', 'W·V', 'W', 'W'][i], current: chain.length - 1 - i === s.level, hidden: false })) }
            : {}),
        };
        if (channelSubs.size > 0) pushChannel({ kind: 'view', view });
        emit({ type: 'capture', view });
      };
      if (input.type === 'sceneApplied' || input.type === 'syncMetrics' || input.type === 'magnifierReady') {
        return;
      }
      if (annot.session !== mode.session) {
        annot.session = mode.session;
        annot.tool = null;
        annot.depths.clear();
        annot.undoStack = [];
        annot.redoStack = [];
      }
      if (input.type === 'annotTool') {
        annot.tool = s.phase === 'confirmed' ? (input.tool ?? null) : null;
        emitView();
        return;
      }
      if (input.type === 'annotHistorySync') {
        const mid = input.monitorId;
        const u = Number(input.undoDepth) || 0;
        const r = Number(input.redoDepth) || 0;
        const prev = annot.depths.get(mid) ?? { u: 0, r: 0 };
        if (prev.u === u && prev.r === r) return;
        annot.depths.set(mid, { u, r });
        if (u > prev.u) {
          for (let i = 0; i < Math.min(200, u - prev.u); i++) {
            if (annot.undoStack.length >= 200) annot.undoStack.shift();
            annot.undoStack.push(mid);
          }
          if (r === 0) annot.redoStack = [];
        } else if (u === 0 && prev.u > 0) {
          annot.undoStack = annot.undoStack.filter((m) => m !== mid);
          if (r === 0) annot.redoStack = annot.redoStack.filter((m) => m !== mid);
        }
        emitView();
        return;
      }
      if (input.type === 'annotHistory') {
        if (input.dir === 'undo') {
          const mid = annot.undoStack.pop();
          if (mid == null) return;
          annot.redoStack.push(mid);
          const d = annot.depths.get(mid) ?? { u: 1, r: 0 };
          annot.depths.set(mid, { u: Math.max(0, d.u - 1), r: d.r + 1 });
          emit({ type: 'captureCommand', session: mode.session, monitorId: mid, command: 'undo' });
          emitView();
        } else if (input.dir === 'redo') {
          const mid = annot.redoStack.pop();
          if (mid == null) return;
          annot.undoStack.push(mid);
          const d = annot.depths.get(mid) ?? { u: 0, r: 1 };
          annot.depths.set(mid, { u: d.u + 1, r: Math.max(0, d.r - 1) });
          emit({ type: 'captureCommand', session: mode.session, monitorId: mid, command: 'redo' });
          emitView();
        }
        return;
      }
      if (s.phase === 'confirmed' && annot.tool) {
        if (
          input.type === 'move' ||
          input.type === 'moveBatch' ||
          input.type === 'down' ||
          input.type === 'gestureDown' ||
          input.type === 'up' ||
          input.type === 'gestureUp' ||
          input.type === 'alt' ||
          input.type === 'dblclick' ||
          input.type === 'wheel'
        ) {
          return;
        }
        if (input.type === 'key' && (input.code === 'Escape' || input.key === 'Escape') && !input.ctrl && !input.shift && !input.alt && !input.meta) {
          annot.tool = null;
          emitView();
          return;
        }
        if (input.type === 'key' && ['ArrowLeft', 'ArrowRight', 'ArrowUp', 'ArrowDown'].includes(input.code)) {
          return;
        }
      }
      const matchCombo = (ev, raw) => {
        if (!ev || ev.type !== 'key' || !raw) return false;
        const parts = String(raw).split('+').map((p) => p.trim()).filter(Boolean);
        const keyPart = parts.pop() || '';
        const needCtrl = parts.some((p) => /^(ctrl|control)$/i.test(p));
        const needAlt = parts.some((p) => /^(alt|option|opt)$/i.test(p));
        const needShift = parts.some((p) => /^shift$/i.test(p));
        const needMeta = parts.some((p) => /^(cmd|command|win|meta|super)$/i.test(p));
        if (Boolean(ev.ctrl) !== needCtrl || Boolean(ev.alt) !== needAlt || Boolean(ev.shift) !== needShift || Boolean(ev.meta) !== needMeta) return false;
        const code = ev.code || '';
        const k = ev.key || '';
        if (/^[A-Z]$/i.test(keyPart)) return code === `Key${keyPart.toUpperCase()}` || k.toUpperCase() === keyPart.toUpperCase();
        if (/^[0-9]$/.test(keyPart)) return code === `Digit${keyPart}` || k === keyPart;
        return code === keyPart || k.toLowerCase() === keyPart.toLowerCase();
      };
      if (['moveBatch', 'gestureUp', 'cancelGesture', 'alt', 'shift'].includes(input.type) &&
          input.gestureId > 0 && input.gestureId < s.gestureId) return;
      const leftDown = (input.type === 'down' || input.type === 'gestureDown') && input.button === 0;
      if (s.clickExpand) {
        const expand = s.clickExpand;
        if (input.type === 'dblclick' && s.rect === expand.after && withinClickSlop(expand.at, input)) {
          s.rect = expand.before;
          if (s.rectUndo?.at(-1) === expand.before) s.rectUndo.pop();
        }
        if (leftDown && !expand.secondDown && withinClickSlop(expand.at, input)) {
          expand.secondDown = true;
        } else if (leftDown || ['down', 'gestureDown', 'dblclick', 'key', 'command', 'wheel', 'alt', 'shift', 'cancelGesture'].includes(input.type)) {
          s.clickExpand = null;
        }
      }
      const isPinShortcut = s.phase === 'confirmed' && mode.kind === 'region' && matchCombo(input, combos['c-pin']);
      // 캡처 주석(4.9): 주석이 있으면 결과 전에 주석 층을 부탁한다(진짜는 Rust commit → screen-ink://capture-commit)
      const commitAction =
        (input.type === 'command' && ['copy', 'save', 'quickSave', 'pin'].includes(input.name)) || isPinShortcut || input.type === 'saveAs'
          ? (isPinShortcut ? 'pin' : input.type === 'saveAs' ? 'saveAs' : input.name)
          : (input.type === 'key' && input.key === 'Enter') || input.type === 'dblclick'
            ? 'copy'
            : null;
      if (commitAction && !annot.bypass && annotated()) {
        annot.seq += 1;
        const request = { session: mode.session, seq: annot.seq, action: commitAction, rect: s.rect ?? chainAt(s.p)[s.level].r };
        const expected = new Set([...annot.items.entries()].filter(([, n]) => n > 0).map(([m]) => m));
        annot.pending = { request, expected, received: new Set() };
        emit({ type: 'captureCommit', request: { ...request } });
        return;
      }
      const applyDragMove = (pt) => {
        if (!s.down) return;
        if (s.phase === 'confirmed' && withinClickSlop(s.down, pt)) return;
        s.clickExpand = null;
        if (s.phase !== 'drag') s.rectUndo = [];
        s.phase = 'drag';
        s.rect = { x: Math.min(s.down.x, pt.x), y: Math.min(s.down.y, pt.y), w: Math.abs(pt.x - s.down.x) + 1, h: Math.abs(pt.y - s.down.y) + 1 };
      };
      const expandFakeRect = (base, pt) => {
        const px = Math.max(0, Math.min(virtualBounds.w - 1, pt.x));
        const py = Math.max(0, Math.min(virtualBounds.h - 1, pt.y));
        const left = Math.min(base.x, px);
        const top = Math.min(base.y, py);
        const right = Math.max(base.x + base.w, px + 1);
        const bottom = Math.max(base.y + base.h, py + 1);
        return { x: left, y: top, w: right - left, h: bottom - top };
      };
      const nearOrInside = (r, pt, tol = Math.round(6 * monitorAt(pt).scale)) =>
        Boolean(r && pt.x >= r.x - tol && pt.x <= r.x + r.w + tol && pt.y >= r.y - tol && pt.y <= r.y + r.h + tol);
      if (input.type === 'move') {
        s.p = { x: input.x, y: input.y };
        applyDragMove(s.p);
      } else if (input.type === 'moveBatch') {
        for (const smp of input.samples ?? []) {
          if (typeof smp.seq === 'number') s.seq = Math.max(s.seq, smp.seq);
          if (typeof smp.alt === 'boolean') s.alt = smp.alt;
          s.p = { x: smp.x, y: smp.y };
          applyDragMove(s.p);
        }
      } else if (input.type === 'alt') {
        if (typeof input.seq === 'number') s.seq = Math.max(s.seq, input.seq);
        s.alt = Boolean(input.down);
      } else if (input.type === 'shift') {
        if (typeof input.seq === 'number') s.seq = Math.max(s.seq, input.seq);
      } else if (input.type === 'cancelGesture') {
        s.down = null;
        if (s.phase === 'drag') {
          s.phase = 'hover';
          s.rect = null;
        }
      } else if (input.type === 'wheel' && s.phase === 'hover') {
        s.level = Math.max(0, Math.min(3, s.level + input.dy));
      } else if (leftDown) {
        if (typeof input.seq === 'number') s.seq = Math.max(s.seq, input.seq);
        if (typeof input.alt === 'boolean') s.alt = input.alt;
        s.gestureId = Math.max(s.gestureId + 1, input.gestureId ?? 0);
        s.down = { x: input.x, y: input.y };
        const owner = monitorAt(s.down);
        if (s.phase !== 'confirmed' || nearOrInside(s.rect, s.down)) channelSubs.get(owner.id)?.({
          kind: 'gesture',
          gesture: {
            session: mode.session,
            gestureId: s.pressId ?? s.gestureId,
            baseSeq: s.seq,
            mode: 'armed',
            down: { ...s.down },
            anchor: { ...s.down },
            edges: { xs: [owner.bounds.x, owner.bounds.x + owner.bounds.w], ys: [0, owner.bounds.h] },
            snapState: { x: null, y: null },
            virtualBounds,
            layoutVersion: captureEpoch,
          },
        });
        return { gestureId: s.gestureId };
      } else if ((input.type === 'up' || input.type === 'gestureUp') && input.button === 0) {
        for (const tm of input.tailMoves ?? []) {
          if (typeof tm.seq === 'number') s.seq = Math.max(s.seq, tm.seq);
          if (typeof tm.alt === 'boolean') s.alt = tm.alt;
          s.p = { x: tm.x, y: tm.y };
          applyDragMove(s.p);
        }
        if (typeof input.seq === 'number') s.seq = Math.max(s.seq, input.seq);
        if (typeof input.alt === 'boolean') s.alt = input.alt;
        if (input.type === 'gestureUp' && s.down && s.phase === 'drag') {
          s.rect = { x: Math.min(s.down.x, input.x), y: Math.min(s.down.y, input.y), w: Math.abs(input.x - s.down.x) + 1, h: Math.abs(input.y - s.down.y) + 1 };
        } else if (s.phase === 'hover') {
          s.rect = chainAt(s.p)[s.level].r;
        } else if (s.phase === 'confirmed' && s.down && s.rect) {
          const clickSlop = withinClickSlop(s.down, input);
          if (clickSlop && !input.shift && !nearOrInside(s.rect, s.down)) {
            const at = { x: input.x, y: input.y };
            const after = expandFakeRect(s.rect, at);
            s.clickExpand = { at, before: s.clickExpand?.before ?? s.rect, after, secondDown: Boolean(s.clickExpand) };
            const undo = s.rectUndo ??= [];
            if (undo.at(-1) !== s.clickExpand.before) {
              if (undo.length >= 16) undo.shift();
              undo.push(s.clickExpand.before);
            }
            s.rect = after;
          }
        }
        s.phase = 'confirmed';
        s.down = null;
      } else if ((input.type === 'down' || input.type === 'gestureDown') && input.button === 2) {
        if (s.phase === 'hover') return this.run('capture.cancel');
        s.phase = 'hover'; s.rect = null; s.down = null; s.rectUndo = [];
        annot.tool = null;
        annot.depths.clear();
        annot.undoStack = [];
        annot.redoStack = [];
      } else if ((input.type === 'key' && (input.key === 'Escape' || input.code === 'Escape')) || (input.type === 'command' && input.name === 'cancel')) {
        return this.run('capture.cancel');
      } else if (input.type === 'key' && s.phase === 'confirmed' && (input.ctrl || input.meta) && !input.shift && !input.alt
        && (input.code === 'KeyZ' || input.key?.toLowerCase() === 'z') && s.rectUndo?.length) {
        s.rect = s.rectUndo.pop();
      } else if (input.type === 'key' && input.key === '?') {
        s.help = !s.help;
      }
      if ((input.type === 'command' && input.name === 'pin') || (s.phase === 'confirmed' && mode.kind === 'region' && matchCombo(input, combos['c-pin']))) {
        const r = s.rect ?? chainAt(s.p)[s.level].r;
        discarded = null;
        rememberCapture(r);
        endCaptureQuiet();
        pinSeq += 1;
        pins.set(pinSeq, {
          kind: 'image',
          w: r.w,
          h: r.h,
          baseW: r.w,
          baseH: r.h,
          hasAlpha: false,
          zoom: 100,
          visible: true,
          themeId: pickThemeForNewPin('image'),
          imageFrame: normalizeImageFrame(settings['pin.imageFrame']),
          layoutRev: 1,
        });
        changed();
        resumeSuspendedDrawIfAny();
        return;
      }
      if ((input.type === 'command' && (input.name === 'save' || input.name === 'quickSave')) || input.type === 'saveWith' || input.type === 'saveAs') {
        const r = s.rect ?? chainAt(s.p)[s.level].r;
        const finishedSession = mode.session;
        const source = mode.kind === 'window' ? 'windowPick' : 'region';
        const ov = input.type === 'saveWith' ? (input.opts ?? {}) : {};
        const out = outputFor(source);
        const fmt = ov.format ?? out.format;
        const qual = ov.quality ?? out.quality;
        const scale = ov.scaleMode ?? out.scaleMode;
        discarded = null;
        rememberCapture(r);
        endCaptureQuiet();
        emit({ type: 'afterimage', afterimage: { session: finishedSession, rect: r, durationMs: 400 } });
        lastRange = r;
        // 다른 이름으로 저장: 진짜는 OS 대화상자. 가짜는 기억 폴더(없으면 바탕화면 모음)를 골랐다고 보고 기억을 갱신한다.
        let targetFolderOverride = null;
        if (input.type === 'saveAs') {
          const picked = settings['capture.saveAsFolder'] || (isMac ? '~/Desktop/모음' : 'D:\\모음');
          settings['capture.saveAsFolder'] = picked;
          settings['capture.saveAsBase'] = settings['output.folder'];
          targetFolderOverride = picked;
          changed();
        }
        emitCaptureToast({
          kind: 'save',
          source,
          rect: r,
          format: fmt,
          quality: qual,
          scaleMode: scale,
          targetFolderOverride,
        });
        resumeSuspendedDrawIfAny();
        return;
      }
      if ((input.type === 'key' && input.key === 'Enter') || input.type === 'dblclick' || (input.type === 'command' && input.name === 'copy')) {
        const r = s.rect ?? chainAt(s.p)[s.level].r;
        const finishedSession = mode.session;
        const source = mode.kind === 'window' ? 'windowPick' : 'region';
        const kind = input.type === 'command' && input.name === 'copy' ? 'copy' : (settings['capture.result'] || 'copy');
        lastHex = '#FFFFFF';
        discarded = null;
        rememberCapture(r);
        endCaptureQuiet();
        emit({ type: 'afterimage', afterimage: { session: finishedSession, rect: r, durationMs: 400 } });
        lastRange = r;
        emitCaptureToast({
          kind,
          source,
          rect: r,
          hex: lastHex,
        });
        resumeSuspendedDrawIfAny();
        return;
      }
      emitView(input.alt);
    },
    async pinInfo(id) {
      const p = pins.get(id) ?? (id === 0
        ? {
            kind: 'image',
            w: 718,
            h: 240,
            baseW: 718,
            baseH: 240,
            hasAlpha: false,
            zoom: 100,
            visible: true,
            themeId: normalizePinTheme(settings['pin.theme']),
            imageFrame: normalizeImageFrame(settings['pin.imageFrame']),
            layoutRev: 1,
          }
        : null);
      if (!p) return null;
      const themeId = normalizePinTheme(p.themeId ?? settings['pin.theme']);
      const imageFrame = normalizeImageFrame(p.imageFrame ?? settings['pin.imageFrame']);
      const layoutRev = p.layoutRev ?? 1;
      if (p.kind === 'color') {
        return {
          kind: 'color',
          hex: p.hex,
          rgb: p.rgb,
          r: p.r,
          g: p.g,
          b: p.b,
          a: p.a ?? 255,
          zoom: p.zoom ?? 100,
          baseW: p.baseW ?? 240,
          baseH: p.baseH ?? 124,
          naturalW: p.naturalW ?? 240,
          naturalH: p.naturalH ?? 124,
          themeId,
          imageFrame,
          layoutRev,
        };
      }
      if (p.kind === 'text') {
        return {
          kind: 'text',
          text: p.text,
          truncatedLines: p.truncatedLines ?? 0,
          truncatedChars: Boolean(p.truncatedChars),
          awaitFit: Boolean(p.awaitFit),
          zoom: p.zoom ?? 100,
          baseW: p.baseW ?? 280,
          baseH: p.baseH ?? 120,
          naturalW: p.naturalW ?? p.baseW ?? 280,
          naturalH: p.naturalH ?? p.baseH ?? 120,
          themeId,
          imageFrame,
          layoutRev,
        };
      }
      return {
        kind: 'image',
        w: p.w,
        h: p.h,
        url: frameUrl,
        zoom: p.zoom ?? 100,
        baseW: p.baseW ?? p.w,
        baseH: p.baseH ?? p.h,
        naturalW: p.naturalW ?? p.w,
        naturalH: p.naturalH ?? p.h,
        hasAlpha: Boolean(p.hasAlpha),
        themeId,
        imageFrame,
        layoutRev,
      };
    },
    async pinAction(id, action) {
      const p = pins.get(id) ?? { kind: 'image', w: 718, h: 240 };
      if (action === 'close') pins.delete(id);
      else if (action === 'closeAll') pins.clear();
      else if (action === 'hideAll') {
        for (const item of pins.values()) item.visible = false;
      } else if (action === 'copy') {
        if (p.kind === 'color') island({ kind: 'result', variant: 'result', text: `${p.hex} 복사했어요` });
        else if (p.kind === 'text') island({ kind: 'result', variant: 'result', text: '텍스트를 복사했어요' });
        else emitCaptureToast({ kind: 'copy', source: 'pin', rect: { w: p.w, h: p.h }, canDraw: false });
      } else if (action === 'copyRgb') {
        if (p.kind === 'color') island({ kind: 'result', variant: 'result', text: `${p.rgb} 복사했어요` });
      } else if (action === 'save') {
        emitCaptureToast({ kind: 'save', source: 'pin', rect: { w: p.w, h: p.h }, canDraw: false });
      }
      changed();
    },
    async pinFit(id, width, height) {
      const p = pins.get(id);
      if (p && p.kind === 'text') {
        p.naturalW = width;
        p.naturalH = height;
        p.baseW = width;
        p.baseH = height;
        p.awaitFit = false;
      }
    },
    async pinReflow(id, layoutRev, width, height) {
      const p = pins.get(id);
      if (p && p.kind === 'text' && (p.layoutRev ?? 1) === layoutRev) {
        p.baseW = width;
        p.baseH = height;
      }
    },
    async pinResizeStart(id, dir, _insets, _direct) {
      const p = pins.get(id);
      if (!p) return { ok: false, direct: false };
      p.resizeDir = dir;
      return { ok: true, direct: false };
    },
    async pinResizeStep(id, shiftFree) {
      const p = pins.get(id);
      if (!p) return null;
      const natW = p.naturalW ?? p.baseW ?? p.w ?? 280;
      const natH = p.naturalH ?? p.baseH ?? p.h ?? 160;
      const w = Math.round((p.baseW ?? natW) + (shiftFree ? 24 : 16));
      const h = Math.round((p.baseH ?? natH) + (shiftFree ? 8 : 16 * (natH / Math.max(1, natW))));
      p.baseW = w;
      p.baseH = h;
      p.zoom = 100;
      return { w, h, scalePct: Math.round((w / Math.max(1, natW)) * 100), snapped100: false, aspectFree: Boolean(shiftFree) };
    },
    async pinResizeEnd(id) {
      const p = pins.get(id);
      if (!p) return null;
      delete p.resizeDir;
      return { w: p.baseW ?? p.w ?? 280, h: p.baseH ?? p.h ?? 160, zoom: 100 };
    },
    async pinResetSize(id) {
      const p = pins.get(id);
      if (!p) return null;
      p.baseW = p.naturalW ?? p.w ?? 280;
      p.baseH = p.naturalH ?? p.h ?? 160;
      p.zoom = 100;
      return { w: p.baseW, h: p.baseH, zoom: 100 };
    },
    async pinCopyText(id, text) {
      const p = pins.get(id);
      const copied = text && text.length > 0 ? text : (p?.text ?? '');
      island({ kind: 'result', variant: 'result', text: `${copied ? '텍스트' : '핀'}를 복사했어요` });
    },
    async pinFullText(id) {
      const p = pins.get(id);
      if (!p || p.kind !== 'text') return null;
      return p.fullText ?? p.text ?? '';
    },
    async pinUpdateText(id, text) {
      const p = pins.get(id);
      const normalized = String(text ?? '').replace(/\r\n/g, '\n').replace(/\r/g, '\n');
      if (p && p.kind === 'text') {
        p.fullText = normalized;
        p.text = normalized;
        p.truncatedLines = 0;
        p.truncatedChars = false;
      }
      return {
        text: normalized,
        truncatedLines: 0,
        truncatedChars: false,
        trimmedBytes: false,
      };
    },
    async pinToolbarOpen(pinId, payload) {
      sessionSeq += 1;
      const seq = sessionSeq;
      const mode = payload?.mode === 'card' ? 'card' : 'selection';
      toolbarPayload = {
        pinId,
        sessionSeq: seq,
        mode,
        themeId: payload?.themeId ?? normalizePinTheme(settings['pin.theme']),
        format: payload?.format ?? {},
        canUndo: Boolean(payload?.canUndo),
        canRedo: Boolean(payload?.canRedo),
        hasSelection: Boolean(payload?.hasSelection),
        side: 'below',
        subDir: 'down',
        barOffset: { x: 24, y: 24 },
        subOffset: null,
        pad: 24,
      };
      emit({ type: 'pinToolbarOpen', payload: toolbarPayload });
      emit({ type: 'pinToolbarState', sessionSeq: seq, pinId, open: true, mode, focusBorrowed: false, subOpen: false });
      return seq;
    },
    async pinToolbarSync(pinId, payload) {
      if (toolbarPayload?.pinId !== pinId) return;
      toolbarPayload = {
        ...toolbarPayload,
        ...payload,
        closeSub: Boolean(payload?.closeSub),
      };
      emit({ type: 'pinToolbarSync', payload: toolbarPayload });
    },
    async windowContentReady() {
      if (toolbarPayload) emit({ type: 'pinToolbarOpen', payload: toolbarPayload });
    },
    async pinToolbarClose(pinId) {
      if (pinId != null && toolbarPayload?.pinId !== pinId) return;
      toolbarPayload = null;
      emit({ type: 'pinToolbarHide', sessionSeq });
      if (pinId != null) {
        emit({ type: 'pinToolbarState', sessionSeq, pinId, open: false, mode: 'selection', focusBorrowed: false, subOpen: false });
      }
    },
    async pinToolbarCommand(seq, command) {
      emit({ type: 'pinToolbarCmd', sessionSeq: seq, pinId: [...pins.keys()][0] ?? 0, cmd: command });
    },
    async pinToolbarLayout() {},
    async pinToolbarSetFocusable(seq, focusable) {
      const pinId = [...pins.keys()][0] ?? 0;
      emit({ type: 'pinToolbarState', sessionSeq: seq, pinId, open: true, mode: 'selection', focusBorrowed: Boolean(focusable), subOpen: false });
    },
    async pinToolbarDragStart() {},
    async pinToolbarDragStep() {},
    async pinToolbarDragEnd() {},
    async reportIslandBounds() {},
    async reportPinToolbarBounds() {},
    async reportSelfLayout() {},
    async reportCaptureToastBounds() {},
    async uiLog() {},
    async setCaptureToastFocusable() {},
    async saveLastWith(toastId, opts, saveAs = false) {
      if (toastId != null && lastToast && Number(lastToast.id) !== Number(toastId)) return;
      const rect = lastRawToastSize ?? { w: lastToast?.width ?? 1920, h: lastToast?.height ?? 1080 };
      const source = lastToast?.source ?? 'quickScreen';
      const out = outputFor(source);
      const fmt = opts?.format ?? out.format;
      const qual = opts?.quality ?? out.quality;
      const scale = opts?.scaleMode ?? out.scaleMode;
      if (saveAs) {
        emit({ type: 'captureToastDialog', open: true });
        try {
          const oneOffFolder = isMac ? '~/Desktop' : 'D:\\Temp';
          const savedName = `직접지정_090507.${fmt}`;
          emitCaptureToast({
            kind: 'save',
            source,
            rect,
            hex: lastToast?.hex ?? null,
            morphed: true,
            canDraw: lastToast?.canDraw ?? Boolean(lastRange),
            savedName,
            savedPath: joinFolder(oneOffFolder, savedName),
            targetFolderOverride: oneOffFolder,
            format: fmt,
            quality: qual,
            scaleMode: scale,
            canScale1x: lastToast?.canScale1x ?? true,
          });
        } finally {
          emit({ type: 'captureToastDialog', open: false });
        }
        return;
      }
      emitCaptureToast({
        kind: 'save',
        source,
        rect,
        hex: lastToast?.hex ?? null,
        morphed: true,
        canDraw: lastToast?.canDraw ?? Boolean(lastRange),
        format: fmt,
        quality: qual,
        scaleMode: scale,
        canScale1x: lastToast?.canScale1x ?? true,
      });
    },
    async pinZoom(id, dy) {
      const p = pins.get(id) ?? { zoom: 100 };
      const levels = [10, 20, 30, 40, 50, 60, 70, 80, 90, 100, 125, 150, 175, 200, 225, 250, 275, 300, 325, 350, 375, 400];
      const i = levels.indexOf(p.zoom);
      p.zoom = levels[Math.max(0, Math.min(levels.length - 1, i - Math.sign(dy)))];
      return p.zoom;
    },
    async zoomInput(input) {
      if (mode.mode !== 'liveZoom' || !input) return;
      if (input.session != null && input.session !== mode.session) return;
      if (input.type === 'wheel') stepZoom(input.dy, true);
      else if (input.type === 'scroll') stepZoom(input.notches, false);
      else if (input.type === 'lock') {
        openZoomDraw();
      } else if (input.type === 'unlock') {
        // LiveZoom에서 우클릭(unlock)은 배경 앱 컨텍스트 메뉴만 차단하는 no-op
      } else if ((input.type === 'key' && input.slot === 'z-exit') || input.type === 'exit') endZoom();
    },
    async overlayReady(session, ui) {
      if (mode.mode === 'capture' && mode.session === session) readyLog.push(ui?.monitorId ?? session);
    },
    async subscribeCaptureChannel(monitorId, handler) {
      channelSubs.set(monitorId, handler);
      return () => {
        if (channelSubs.get(monitorId) === handler) channelSubs.delete(monitorId);
      };
    },
    async captureAnnotations(session, monitorId, items, data) {
      if (mode.mode !== 'capture' || mode.session !== session) return;
      if (annot.session !== session) {
        annot.session = session;
        annot.tool = null;
        annot.items = new Map();
        annot.snapshots = new Map();
        annot.depths = new Map();
        annot.undoStack = [];
        annot.redoStack = [];
        annot.pending = null;
      }
      if (items > 0) {
        annot.items.set(monitorId, items);
        if (data !== undefined && data !== null) annot.snapshots.set(monitorId, data);
      } else {
        annot.items.delete(monitorId);
        annot.snapshots.delete(monitorId);
        annot.pending?.expected?.delete(monitorId);
      }
      if (!annotated() && annot.pending) {
        const p = annot.pending;
        annot.pending = null;
        await runPlain(this, p.request.action);
        return;
      }
      if (annot.pending && [...annot.pending.expected].every((m) => annot.pending.received.has(m))) {
        const p = annot.pending;
        annot.pending = null;
        await runPlain(this, p.request.action);
      }
    },
    async exportDiagnostics(opts) {
      const includeShortcuts = opts?.includeShortcuts ?? true;
      const date = new Date().toISOString().slice(0, 10);
      const isEn = settings['general.lang'] === 'en';
      const name = isEn ? `Shookshok-logs-${date}.zip` : `Shookshok-기록-${date}.zip`;
      diagLog.push({ name, includeShortcuts });
      island({
        kind: 'result',
        variant: 'result',
        text: isEn ? 'Saved to Downloads' : '다운로드 폴더에 저장했어요',
        detail: name,
        button: { label: isEn ? (isMac ? 'Show in Finder' : 'Open in Explorer') : (isMac ? 'Finder에서 보기' : '탐색기에서 열기'), action: 'diag.openFolder' },
      });
      return { ok: true, name };
    },
    /** 시험용: 진단 기록 묶기 내보내기 기록 */
    get diagLog() { return diagLog.map((d) => ({ ...d })); },
    async captureCommitAnnotated(meta, rgba) {
      const p = annot.pending;
      if (!p || mode.mode !== 'capture' || meta.session !== p.request.session || meta.seq !== p.request.seq) return;
      const mid = meta.monitorId != null ? meta.monitorId : [...p.expected].find((m) => !p.received.has(m));
      if (mid == null || !p.expected.has(mid) || p.received.has(mid)) return;
      p.received.add(mid);
      annot.answers.push({ meta, bytes: rgba ? rgba.length : 0 });
      if ([...p.expected].every((m) => p.received.has(m))) {
        annot.pending = null;
        await runPlain(this, p.request.action);
      }
    },
    /** 시험용: 받은 주석 층 답(머리·바이트 수) */
    get annotatedLog() { return annot.answers.map((a) => ({ ...a })); },
    /** 시험용: overlayReady가 받아들인 세션들 */
    get readyLog() { return [...readyLog]; },
    async drawReady(session, paintMs) {
      if (mode.mode === 'draw' && mode.session === session) drawLog.push({ type: 'ready', session, paintMs });
    },
    async drawFinish(payload, _summary) {
      const { session, action = 'exit', keep = false, kept: data, view } = payload ?? {};
      if (suspendedDrawSessions.delete(session)) return;
      if (action === 'returnToZoom') {
        if (mode.mode === 'draw' && mode.session === session && drawSession?.zoomLinked) {
          const nextVp = fromDrawTransform(view, suspendedZoom);
          suspendedZoom = null;
          drawSession = null;
          zoomScale = nextVp.scale;
          zoomOrigin = { ox: nextVp.ox, oy: nextVp.oy };
          zoomLocked = false;
          sessionSeq += 1;
          mode = { mode: 'liveZoom', session: sessionSeq, monitorId: 0, startedMs: Date.now() };
          changed();
          zoomIsland();
          emit({ type: 'zoom', zoom: zoomView() });
        }
        return;
      }
      if (mode.mode === 'draw' && mode.session === session) {
        const stored = keepInk(drawSession, keep, data);
        suspendedZoom = null;
        mode = { mode: 'idle' };
        drawSession = null;
        changed();
        island({ kind: 'end', text: '' });
        if (stored) island(keptIsland());
        return;
      }
      if (ended && ended.session === session) {
        const e = ended;
        ended = null;
        if (keepInk(e, keep, data) && !e.quiet) island(keptIsland());
      }
    },
    async drawRestore(session) {
      if (mode.mode !== 'draw' || mode.session !== session) return { status: 'none' };
      if (pendingResume && pendingResume.session === session) {
        const resume = pendingResume.resume;
        pendingResume = null;
        drawSession = { ...drawSession, resumeOnOpen: false, restoreOnOpen: false };
        return { status: 'none', resume };
      }
      if (!settings['draw.keep']) kept = null;
      const status = keptCompatOf(kept, drawSession?.monitor);
      drawSession = { ...drawSession, restoreOnOpen: false };
      // 불러옴·배율·다른 모니터 문구는 엔진(restoreKept)이 drawIsland 안내로 낸다 — Rust처럼 "없음"만
      if (status === 'none') island({ kind: 'info', text: RESTORE_TEXT.none });
      return status === 'same' || status === 'rescaled' ? { status, kept: { ...kept } } : { status };
    },
    async drawExportReserve(action, w, h, session) {
      if (mode.mode !== 'draw' || (session != null && session !== mode.session)) return { ok: false, error: 'not drawing' };
      const b = drawSession?.monitor?.bounds;
      if (!b || w !== b.w || h !== b.h) return { ok: false, error: 'not monitor size' };
      exportSeq += 1;
      const ticket = exportSeq;
      if (action === 'copy') latestCopySeq = ticket;
      reservedExports.set(ticket, { session: mode.session, action, w, h, seq: ticket });
      return { ok: true, ticket };
    },
    async drawExport(action, bytes, meta) {
      if (meta?.ticket != null) {
        const rec = reservedExports.get(meta.ticket);
        if (!rec) return { ok: false, error: 'stale ticket' };
        reservedExports.delete(meta.ticket);
        if (rec.action !== action || rec.w !== meta.w || rec.h !== meta.h) return { ok: false, error: 'ticket mismatch' };
        if (meta.session != null && meta.session !== rec.session) return { ok: false, error: 'stale session' };
        if (action === 'copy' && rec.seq < latestCopySeq) return { ok: false, error: 'superseded' };
        if (bytes?.byteLength !== meta.w * meta.h * 4) return { ok: false, error: 'size mismatch' };
      } else {
        if (mode.mode !== 'draw' || (meta?.session != null && meta.session !== mode.session)) return { ok: false, error: 'not drawing' };
        if (!meta || bytes?.byteLength !== meta.w * meta.h * 4) return { ok: false, error: 'size mismatch' };
        // 확대 중이어도 늘 모니터 전체(물리 해상도 그대로) — 사용자 결정 2026-11-26
        const b = drawSession?.monitor?.bounds;
        if (!b || meta.w !== b.w || meta.h !== b.h) return { ok: false, error: 'not monitor size' };
        exportSeq += 1;
        if (action === 'copy') latestCopySeq = exportSeq;
      }
      drawLog.push({ type: 'export', action, w: meta.w, h: meta.h, bytes: bytes.byteLength });
      if (action === 'copy') {
        island({ kind: 'result', variant: 'result', text: '복사했어요', value: `${meta.w}×${meta.h}`, detail: isMac ? '한글·PPT에 ⌘V' : '한글·PPT에 Ctrl+V' });
        return { ok: true };
      }
      saveSeq += 1;
      const name = `판서_20260304_${saveSeq}.png`;
      island({ kind: 'result', variant: 'result', text: '저장했어요', detail: name, button: { label: '폴더 열기', action: 'folder.openSaved' } });
      return { ok: true, name };
    },
    /** 시험용: 판서 중 F1/F2 합성 캡처 요청 발행 */
    simulateDrawCapture(kind = 'region') {
      if (mode.mode !== 'draw' || !drawSession) return null;
      drawCaptureSeq += 1;
      const req = {
        seq: drawCaptureSeq,
        session: mode.session,
        monitorId: drawSession.monitor?.id ?? 0,
        kind: kind === 'quickScreen' ? 'quickScreen' : 'region',
      };
      pendingDrawCapture = req;
      emit({ type: 'drawCaptureRequest', ...req });
      return req;
    },
    async drawCaptureReady(header, rgba) {
      drawLog.push({ type: 'captureReady', header, bytes: rgba?.byteLength ?? 0 });
      if (!pendingDrawCapture || !header || header.seq !== pendingDrawCapture.seq || header.session !== pendingDrawCapture.session) {
        return;
      }
      const req = pendingDrawCapture;
      pendingDrawCapture = null;
      if (!header.ok || mode.mode !== 'draw' || mode.session !== req.session || !drawSession) return;
      if (req.kind === 'quickScreen') {
        const r = { ...(drawSession.monitor?.bounds ?? screenBounds) };
        lastRange = r;
        rememberCapture(r);
        changed();
        emitCaptureToast({ kind: settings['capture.quickResult'] || 'copy', source: 'quickScreen', rect: r, canDraw: false });
        return;
      }
      const resumeView = header.resume?.view;
      const view =
        resumeView && Number.isFinite(resumeView.s) && Number.isFinite(resumeView.tx) && Number.isFinite(resumeView.ty)
          ? { s: Number(resumeView.s), tx: Number(resumeView.tx), ty: Number(resumeView.ty) }
          : (drawSession.initialView ?? { s: 1, tx: 0, ty: 0 });
      suspendedDraw = {
        session: { ...drawSession },
        look: { ...look },
        view,
        resume: header.resume != null ? structuredClone(header.resume) : null,
      };
      suspendedDrawSessions.add(mode.session);
      drawSession = null;
      lastRange = null;
      discarded = null;
      clearCaptureInput();
      sessionSeq += 1;
      annot.session = sessionSeq;
      annot.tool = null;
      annot.items = new Map();
      annot.snapshots = new Map();
      annot.depths = new Map();
      annot.undoStack = [];
      annot.redoStack = [];
      annot.pending = null;
      mode = { mode: 'capture', session: sessionSeq, kind: 'region', startedMs: Date.now() };
      captureEpoch += 1;
      emit({
        type: 'overlay',
        overlay: {
          session: sessionSeq,
          kind: 'region',
          cursor: { x: 760, y: 420 },
          nativeFrame: false,
          singleSurface: Boolean(settings['capture.singleSurface']),
          epoch: captureEpoch,
          highlight: { x: 480, y: 220, w: 960, h: 560 },
          monitors: captureMonitors,
        },
      });
      changed();
      island({ kind: 'mode', mode: 'region', ...captureIslandFor('region') });
    },
    async drawIsland(patch) {
      const p = patch ?? {};
      if (mode.mode !== 'draw' || (p.session != null && p.session !== mode.session)) return;
      for (const k of ['color', 'tool', 'widthPx', 'zoom', 'pageIndex', 'pageCount', 'background', 'idleDim', 'avoid']) if (p[k] != null) look[k] = p[k];
      if (typeof p.penHex === 'string' && /^#[0-9A-Fa-f]{6}$/.test(p.penHex)) look.penHex = p.penHex.toUpperCase();
      else if (p.background != null || p.color != null) look.penHex = look.background === 'frame' ? null : fallbackBoardPenHex(look.color, normalizeBoardBg(look.background));
      look.suggestion = p.suggestion || null;
      island(drawIslandEvent());
      if (p.notice) island({ kind: 'info', text: p.notice, ...(p.noticeAction === 'undo' ? { button: { label: '되돌리기', action: 'draw.undo' } } : {}) });
    },
    async drawPenMetrics(sample) {
      if (sample?.n > 0) drawLog.push({ type: 'pen', line: `pen latency n=${sample.n} p50=${sample.p50.toFixed(1)} p95=${sample.p95.toFixed(1)} max=${sample.max.toFixed(1)} ms` });
    },
    /** 시험용: 판서 명령 기록(ready·export·pen) */
    get drawLog() { return [...drawLog]; },
    /** 시험용: 지금 보관 판서 */
    get keptInk() { return kept; },
    /** 시험용: 잠금 같은 시스템 사건 흉내 — Rust처럼 판서를 먼저 끝낸다(늦은 끝으로 보관) */
    simulateLock() {
      discardSuspendedDrawIfAny();
      cancelDelayQuiet();
      cancelScrollQuiet();
      const hadRecent = recent.length > 0;
      forgetRecent();
      if (lastToast) {
        lastToast = null;
        lastRawToastSize = null;
        emit({ type: 'captureToast', toast: null });
      }
      if (mode.mode === 'draw') endDraw(true);
      else if (hadRecent) changed();
    },
    async run(action, id, opts) {
      if (action === 'island.ready' || action === 'island.hidden') return;
      if (action === 'captureToast.hidden') {
        if (id == null || !lastToast || Number(lastToast.id) === Number(id)) {
          lastToast = null;
          lastRawToastSize = null;
        }
        return;
      }
      if (action === 'captureToast.pause' || action === 'captureToast.resume' || action === 'capture.openLastSaved' || action === 'folder.openSaved' || action === 'folder.openQuick' || action === 'pdf.open' || action === 'logs.open') return;
      if (action === 'capture.reopen') {
        const entry = recent.find((e) => e.id === id && Date.now() - e.at < recentTtl);
        if (entry) {
          nextView = fitRectView(entry.rect);
          nextFrameUrl = entry.drawUrl;
          return this.run('draw');
        }
        return;
      }
      if (action === 'capture.scrollFinish') {
        if (!scrollSession) return;
        const finished = scrollSession;
        scrollSession = null;
        island({ kind: 'end', text: '' });
        lastRange = finished.resultRect;
        rememberCapture(lastRange);
        changed();
        emitCaptureToast({ kind: settings['capture.result'] || 'copy', source: 'scroll', rect: lastRange, canDraw: false });
        return;
      }
      if (action === 'capture.scrollCancel') {
        cancelScrollQuiet();
        return;
      }
      if (action === 'capture.desktop' || action === 'capture.repeat' || action === 'capture.delay') {
        if (action === 'capture.delay') {
          const isEn = settings['general.lang'] === 'en';
          if (delayTimer !== null) {
            cancelDelayQuiet();
            island({ kind: 'info', text: isEn ? 'Delayed capture cancelled' : '지연 캡처를 취소했어요' });
            return;
          }
          cancelScrollQuiet();
          discardSuspendedDrawIfAny();
          if (mode.mode === 'draw') endDraw(true);
          endZoom();
          endCaptureQuiet();
          let left = Math.max(1, Math.min(60, Number(settings['capture.delay'] ?? 3) || 3));
          const cancelKey = combos['c-cancel'] || 'Esc';
          const emitDelay = (sec) => {
            island({
              kind: 'mode',
              mode: 'delay',
              variant: 'delay',
              countdown: sec,
              text: isEn ? 's · Area capture' : '초 뒤 범위 캡처',
              hints: [{ key: cancelKey, label: isEn ? 'Cancel' : '취소' }],
            });
          };
          emitDelay(left);
          delayTimer = setInterval(() => {
            left -= 1;
            if (left <= 0) {
              cancelDelayQuiet();
              void this.run('capture.region');
              return;
            }
            emitDelay(left);
          }, 1000);
          delayTimer.unref?.();
          return;
        }
        cancelDelayQuiet();
        cancelScrollQuiet();
        const rect = action === 'capture.desktop' ? { x: 0, y: 0, w: 1920, h: 1080 } : lastRange;
        if (!rect) {
          island({ kind: 'info', text: '이전 범위가 없어요' });
          return;
        }
        discardSuspendedDrawIfAny();
        if (mode.mode === 'draw') endDraw(true);
        endZoom();
        endCaptureQuiet();
        lastRange = rect;
        rememberCapture(rect);
        changed();
        emitCaptureToast({ kind: settings['capture.result'] || 'copy', source: action === 'capture.desktop' ? 'desktop' : 'lastRange', rect });
        return;
      }
      if (action === 'capture.active') {
        discardSuspendedDrawIfAny();
        if (mode.mode === 'draw') endDraw(true);
        endZoom();
        const r = { x: 240, y: 120, w: 1440, h: 820 };
        lastRange = r;
        rememberCapture(r);
        changed();
        emitCaptureToast({ kind: settings['capture.quickResult'] || 'copy', source: 'activeWindow', rect: r });
        return;
      }
      if (action === 'capture.window' && settings['capture.quickMode'] !== 'pick') {
        if (settings['capture.quickMode'] === 'active') return this.run('capture.active');
        discardSuspendedDrawIfAny();
        if (mode.mode === 'draw') endDraw(true);
        endZoom();
        const r = { x: 0, y: 0, w: 1920, h: 1080 };
        lastRange = r;
        rememberCapture(r);
        changed();
        emitCaptureToast({ kind: settings['capture.quickResult'] || 'copy', source: 'quickScreen', rect: r });
        return;
      }
      if (action === 'settings.reveal' || action === 'settings.open' || action === 'settings.openShortcuts' || action === 'settings.close' || action === 'popover.close' || action === 'vault.toggle' || action === 'snipaste.howto' || action === 'firstRun.open' || action === 'firstRun.closed' || action === 'wizard.open' || action === 'wizard.close' || action === 'wizard.openSettings' || action === 'wizard.relaunchForPerm') return;
      if (action === 'shortcut.windowNotice.switch') {
        if (!noticeState) return;
        const target = noticeState.recommendedCombo;
        if (combos.window !== 'F2') {
          noticeState = null;
          changed();
          return;
        }
        const res = await this.setShortcut('window', target);
        if (!res.ok) {
          island({
            kind: 'problem',
            text: res.reason || '다른 앱이 이미 쓰고 있는 키예요',
            detail: res.suggestions?.[0] ? `추천 키: ${res.suggestions[0]}` : undefined,
            button: { label: '단축키 설정', action: 'settings.openShortcuts' },
          });
        }
        return;
      }
      if (action === 'shortcut.defaultsNotice.switch') {
        const list = pendingDefaultsChanges();
        if (list.length > 0) {
          const prev = list.map((c) => ({ kind: 'shortcut', id: c.id, prev: combos[c.id] }));
          for (const c of list) combos[c.id] = c.recommendedCombo;
          history.push(...prev);
          island({ kind: 'result', text: '새 기본 단축키로 바꿨어요', button: { label: '되돌리기', action: 'undo' } });
        }
        defaultsNoticeState = null;
        changed();
        return;
      }
      if (action === 'shortcut.defaultsNotice.keep') {
        defaultsNoticeState = null;
        changed();
        island({ kind: 'result', text: '지금 단축키를 그대로 쓸게요', detail: '설정 > 단축키에서 언제든 바꿀 수 있어요' });
        return;
      }
      if (action === 'shortcut.windowNotice.keep') {
        noticeState = null;
        changed();
        island({ kind: 'result', text: '빠른 캡처는 F2로 유지할게요' });
        return;
      }
      if (action === 'pin.releaseAll') {
        if (pinnedCount > 0) {
          pinnedCount = 0;
          changed();
        }
        return;
      }
      if (action === 'perm.microphone') {
        micPerm = 'granted';
        changed();
        return;
      }
      if (action === 'wizard.rendered') {
        if (settings['onboarding.state'] === 'pending') settings['onboarding.state'] = 'shown';
        settings['onboarding.done'] = true;
        settings['onboarding.resumeOnceStep'] = -1;
        changed();
        return;
      }
      if (action === 'wizard.step') {
        if (id != null && Number.isFinite(Number(id))) {
          if (settings['onboarding.state'] === 'pending') settings['onboarding.state'] = 'shown';
          settings['onboarding.done'] = true;
          settings['onboarding.step'] = Math.max(0, Math.min(5, Math.trunc(Number(id))));
          changed();
        }
        return;
      }
      if (action === 'wizard.complete') {
        settings['onboarding.state'] = 'completed';
        settings['onboarding.done'] = true;
        settings['onboarding.step'] = 5;
        settings['onboarding.resumeOnceStep'] = -1;
        changed();
        return;
      }
      if (action === 'update.check') {
        const requestId = opts?.requestId;
        const outcome =
          updateState.status === 'downloading' || updateState.status === 'verifying' || updateState.status === 'ready' || updateState.status === 'applying'
            ? 'active'
            : updateState.status === 'available' || updateState.status === 'error'
              ? 'available'
              : 'latest';
        if (requestId) {
          const res = { requestId, outcome };
          checkResults.set(requestId, res);
          emit({ type: 'updateCheckFinished', result: res });
        }
        if (outcome === 'available' || outcome === 'active') {
          emitUpdate(false);
        }
        return;
      }
      if (action === 'update.open') {
        emitUpdate(false);
        return;
      }
      if (action === 'update.install' || action === 'update.retry') {
        if (opts?.offerId && updateState.offerId && opts.offerId !== updateState.offerId) return;
        if (updateState.channel === 'win-store') {
          clearUpdateTimers();
          const stage = (/** @type {number} */ percent, /** @type {string} */ status) => {
            updateState = { ...updateState, status, error: null, progress: { ...updateState.progress, percent } };
            emitUpdate();
          };
          stage(0, 'applying');
          for (const [delay, percent] of [[400, 32], [900, 71], [1400, 100]]) {
            updateTimers.push(setTimeout(() => stage(percent, percent === 100 ? 'ready' : 'applying'), delay));
          }
          return;
        }
        startFakeUpdateSequence();
        return;
      }
      if (action === 'update.relaunch') {
        if (opts?.offerId && updateState.offerId && opts.offerId !== updateState.offerId) return;
        clearUpdateTimers();
        updateState = {
          ...updateState,
          status: 'applying',
          steps: { feed: 'done', download: 'done', verify: 'done', apply: 'active' },
        };
        emitUpdate();
        island({ kind: 'info', text: '업데이트 중이에요 · 곧 다시 켜져요' });
        return;
      }
      if (action === 'update.cancel') {
        if (opts?.offerId && updateState.offerId && opts.offerId !== updateState.offerId) return;
        clearUpdateTimers();
        updateState = {
          ...updateState,
          status: 'available',
          progress: { percent: 0, downloadedBytes: 0, totalBytes: updateState.sizeBytes ?? 0, speedBytesPerSec: 0, etaSeconds: null },
          steps: { feed: 'done', download: 'wait', verify: 'wait', apply: 'wait' },
          error: null,
        };
        emitUpdate();
        return;
      }
      if (action === 'update.snooze') {
        const now = new Date();
        const yyyy = now.getFullYear();
        const mm = String(now.getMonth() + 1).padStart(2, '0');
        const dd = String(now.getDate()).padStart(2, '0');
        settings['update.snooze'] = `${yyyy}-${mm}-${dd}`;
        changed();
        return;
      }
      if (action === 'update.hide' || action === 'update.openReleaseNotes' || action === 'update.openStore') {
        return;
      }
      if (action === 'fkey.verify') {
        kb = { ...kb, fkeyStatus: 'standardConfirmed', verified: true };
        settings['keyboard.fkeyVerified'] = kb.fingerprint;
        changed();
        return;
      }
      if (action === 'fkey.reset') {
        kb = { ...kb, fkeyStatus: initialFkeyStatus, verified: false };
        settings['keyboard.fkeyVerified'] = '';
        changed();
        return;
      }
      if (action === 'fkey.openSettings' || action === 'fkey.openLogi') {
        return;
      }
      if (action === 'perm.screen') {
        if (perms && !screenNeedsRelaunch) pendingPerms.screen = true;
        return;
      }
      if (action === 'perm.accessibility') {
        if (perms) pendingPerms.accessibility = true;
        return;
      }
      if (action === 'perm.refresh') {
        if (!perms) return;
        let dirty = false;
        if (pendingPerms.screen && !perms.screen) {
          perms.screen = true;
          perms.screenRevoked = false;
          pendingPerms.screen = false;
          dirty = true;
        }
        if (pendingPerms.accessibility && !perms.accessibility) {
          perms.accessibility = true;
          perms.accessibilityRevoked = false;
          pendingPerms.accessibility = false;
          dirty = true;
        }
        if (dirty) changed();
        return;
      }
      if (action === 'app.relaunch') {
        if (perms && (!perms.screen || pendingPerms.screen)) {
          perms.screen = true;
          perms.screenRevoked = false;
          pendingPerms.screen = false;
          changed();
        }
        return;
      }
      if (action === 'pins.closeAll') { pins.clear(); changed(); return; }
      if (action === 'pins.toggleVisibility') {
        if (pins.size === 0) {
          island({ kind: 'info', variant: 'pin', text: '화면에 붙인 항목이 없어요' });
          return;
        }
        const anyVisible = [...pins.values()].some((p) => p.visible !== false);
        for (const p of pins.values()) p.visible = !anyVisible;
        changed();
        island({
          kind: 'info',
          variant: 'pin',
          text: anyVisible ? `붙인 항목 ${pins.size}개를 숨겼어요` : `붙인 항목 ${pins.size}개를 다시 보여요`,
        });
        return;
      }
      if (action === 'pins.fromClipboard') {
        pinSeq += 1;
        pins.set(pinSeq, {
          kind: 'color',
          hex: '#FF5733',
          rgb: 'rgb(255, 87, 51)',
          r: 255,
          g: 87,
          b: 51,
          a: 255,
          zoom: 100,
          baseW: 240,
          baseH: 124,
          visible: true,
          themeId: pickThemeForNewPin('color'),
          imageFrame: normalizeImageFrame(settings['pin.imageFrame']),
          layoutRev: 1,
        });
        changed();
        return;
      }
      if (action === 'draw.acceptSuggestion' || action === 'draw.undo') {
        if (mode.mode === 'draw') emit({ type: 'drawCommand', session: mode.session, command: action.slice('draw.'.length) });
        return;
      }
      if (action === 'zoom') {
        if (mode.mode === 'draw') {
          const wasZoomLinked = Boolean(drawSession?.zoomLinked);
          discardSuspendedDrawIfAny();
          endDraw(true);
          if (wasZoomLinked) {
            suspendedZoom = null;
            return;
          }
        }
        lastRange = null;
        startZoom();
        return;
      }
      if (action === 'capture.toDraw') {
        if (!lastRange) { island({ kind: 'info', text: '판서로 넘길 캡처가 없어요' }); return; }
        nextView = fitRectView(lastRange);
        return this.run('draw');
      }
      if (DRAW_ACTION[action]) {
        const kind = DRAW_ACTION[action];
        // 판서 중 직전 판서 열기 = 같은 세션을 복원 표시로 한 번 더
        if (kind === 'restore' && mode.mode === 'draw' && !mode.board) {
          drawSession = { ...drawSession, restoreOnOpen: true };
          emit({ type: 'draw', draw: drawSession });
          return;
        }
        if (kind === 'draw' && mode.mode === 'liveZoom' && !nextView) {
          openZoomDraw();
          return;
        }
        // 이어받기: [판서로]가 정한 보기, 확대 중 판서는 그 확대 그대로(칠판·직전 판서는 1×)
        const view = kind === 'draw' ? nextView ?? (mode.mode === 'liveZoom' ? zoomHandoffView() : null) : null;
        const drawFrameUrl = nextFrameUrl ?? frameUrl;
        nextFrameUrl = null;
        nextView = null;
        lastRange = null;
        discarded = null;
        discardSuspendedDrawIfAny();
        if (mode.mode === 'capture') endCaptureQuiet();
        if (mode.mode === 'draw') endDraw(true);
        endZoom();
        if (!settings['draw.keep']) kept = null;
        const board = kind === 'board' || (kind === 'restore' && Boolean(kept?.board));
        const boardTpl = normalizeBoardBg(settings['board.defaultTemplate'] || 'white-dot');
        const autoInk = Boolean(settings['board.autoInkColor'] ?? true);
        const initColor = settings['draw.color'] || 'R';
        sessionSeq += 1;
        const bounds = { ...screenBounds };
        const mon = {
          id: 0,
          bounds,
          work: { ...bounds, h: 1040 },
          scale: primaryScale,
          primary: true,
          ...(board || !drawFrameUrl ? {} : { frameUrl: drawFrameUrl }),
        };
        drawSession = {
          session: sessionSeq, board,
          monitor: mon,
          layoutFingerprint: primaryFingerprint, initialView: view ?? { s: 1, tx: 0, ty: 0 },
          restoreOnOpen: kind === 'restore', hasKept: Boolean(kept), keptCompatible: keptCompatOf(kept, mon), cursor: { x: 760, y: 420 },
          boardTemplate: boardTpl,
          autoInkColor: autoInk,
          initialDrawColor: initColor,
        };
        const boardColor = board && autoInk ? (LIGHT_BOARDS.has(boardTpl) ? 'K' : 'W') : initColor;
        look = {
          color: boardColor,
          penHex: board ? fallbackBoardPenHex(boardColor, boardTpl) : null,
          tool: 'pen',
          widthPx: settings['draw.width'],
          zoom: view?.s ?? 1,
          pageIndex: 0,
          pageCount: 1,
          background: board ? boardTpl : 'frame',
        };
        mode = { mode: 'draw', session: sessionSeq, board, monitorId: 0, startedMs: Date.now() };
        // 세션 먼저, 상태 나중(Rust와 같은 순서)
        emit({ type: 'draw', draw: drawSession });
        changed();
        island(drawIslandEvent());
        return;
      }
      if (CAPTURE_ACTION[action]) {
        cancelDelayQuiet();
        cancelScrollQuiet();
        discardSuspendedDrawIfAny();
        if (mode.mode === 'draw') endDraw(true);
        endZoom();
        lastRange = null;
        discarded = null;
        const kind = CAPTURE_ACTION[action];
        clearCaptureInput();
        sessionSeq += 1;
        annot.session = sessionSeq;
        annot.tool = null;
        annot.items = new Map();
        annot.snapshots = new Map();
        annot.depths = new Map();
        annot.undoStack = [];
        annot.redoStack = [];
        annot.pending = null;
        mode = { mode: 'capture', session: sessionSeq, kind, startedMs: Date.now() };
        captureEpoch += 1;
        emit({
          type: 'overlay',
          overlay: {
            session: sessionSeq,
            kind,
            cursor: { x: 760, y: 420 },
            nativeFrame: false,
            // 사용자 지정 선택은 Rust처럼 단일 표면 강제 · 첫 강조 없음
            singleSurface: ['fixed', 'freehand', 'scroll'].includes(kind) || Boolean(settings['capture.singleSurface']),
            epoch: captureEpoch,
            ...(['fixed', 'freehand', 'scroll'].includes(kind) ? {} : { highlight: { x: 480, y: 220, w: 960, h: 560 } }),
            ...(kind === 'fixed' ? { fixedSize: [settings['capture.fixedWidth'], settings['capture.fixedHeight']] } : {}),
            monitors: captureMonitors,
          },
        });
        changed();
        island({
          kind: 'mode', mode: kind,
          ...(captureIslandFor(kind) ?? { variant: 'region', text: {
            fixed: '고정 영역을 클릭하세요', freehand: '캡처할 모양을 그리세요', scroll: '스크롤할 내용만 드래그하세요',
          }[kind] }),
        });
        return;
      }
      if (action === 'capture.restore') {
        const d = discarded;
        discarded = null;
        if (!d || Date.now() - d.at >= 5000) return;
        discardSuspendedDrawIfAny();
        if (mode.mode === 'draw') endDraw(true);
        endZoom();
        lastRange = null;
        sessionSeq += 1;
        mode = { mode: 'capture', session: sessionSeq, kind: d.kind, startedMs: Date.now() };
        capture = { phase: 'confirmed', level: 3, p: { x: 760, y: 420 }, rect: d.rect, down: null, help: false, seq: 0, gestureId: 0, alt: false };
        annot.session = sessionSeq;
        annot.tool = null;
        annot.items = new Map(d.items);
        annot.snapshots = new Map(d.snapshots);
        annot.depths = new Map();
        annot.undoStack = [];
        annot.redoStack = [];
        annot.pending = null;
        captureEpoch += 1;
        emit({
          type: 'overlay',
          overlay: {
            session: sessionSeq,
            kind: d.kind,
            cursor: { x: 760, y: 420 },
            nativeFrame: false,
            singleSurface: Boolean(settings['capture.singleSurface']),
            epoch: captureEpoch,
            highlight: d.rect,
            monitors: captureMonitors,
            restoredAnnotations: [...d.snapshots.values()],
          },
        });
        changed();
        island({ kind: 'mode', mode: d.kind, ...captureIslandFor(d.kind) });
        emit({
          type: 'capture',
          view: { session: sessionSeq, phase: 'confirmed', rect: d.rect, path: [], level: -1, guides: [], magnet: true, cursorIncluded: false, help: false },
        });
        return;
      }
      if (action === 'capture.cancel') {
        if (mode.mode !== 'capture') return;
        const hasAnnot = annotated();
        const rect = capture?.rect ?? { x: 480, y: 220, w: 960, h: 560 };
        const snap = hasAnnot
          ? { kind: mode.kind, rect, items: new Map(annot.items), snapshots: new Map(annot.snapshots), at: Date.now() }
          : null;
        endCaptureQuiet();
        if (snap) {
          discarded = snap;
          const isEn = settings['general.lang'] === 'en';
          island({
            kind: 'info',
            text: isEn ? 'Markup discarded' : '주석을 지웠어요',
            button: { label: isEn ? 'Restore' : '되살리기', action: 'capture.restore' },
            durationMs: 5000,
          });
        }
        resumeSuspendedDrawIfAny();
        return;
      }
      if (action === 'diag.openFolder') return;
      if (action === 'folder.pick') {
        history.push({ kind: 'setting', path: 'output.folder', prev: settings['output.folder'] });
        settings['output.folder'] = isMac ? '~/Desktop/수업자료/캡처' : 'D:\\수업자료\\캡처'; changed(); return;
      }
      if (action === 'folder.pickQuick') {
        history.push({ kind: 'setting', path: 'capture.quickFolder', prev: settings['capture.quickFolder'] });
        settings['capture.quickFolder'] = isMac ? '~/Desktop/빠른캡처' : 'D:\\빠른캡처'; changed(); return;
      }
      if (action === 'folder.resetQuick') {
        history.push({ kind: 'setting', path: 'capture.quickFolder', prev: settings['capture.quickFolder'] });
        settings['capture.quickFolder'] = ''; changed(); return;
      }
      if (action === 'settings.export') { island({ kind: 'result', text: '설정을 내보냈어요' }); return; }
      if (action === 'capture.history.clear') {
        const cleared = historyCount;
        historyCount = 0;
        changed();
        const isEn = settings['general.lang'] === 'en';
        const text = cleared === 0
          ? (isEn ? 'No capture history to clear' : '지울 기록이 없어요')
          : cleared === 1
            ? (isEn ? 'Cleared 1 capture history entry' : '캡처 기록 1개를 지웠어요')
            : (isEn ? `Cleared ${cleared} capture history entries` : `캡처 기록 ${cleared}개를 지웠어요`);
        island({ kind: 'info', text });
        return;
      }
      if (action === 'capture.saveLast') {
        const rect = lastRawToastSize ?? { w: lastToast?.width ?? 1920, h: lastToast?.height ?? 1080 };
        const source = lastToast?.source ?? 'quickScreen';
        emitCaptureToast({
          kind: 'save',
          source,
          rect,
          hex: lastToast?.hex ?? null,
          morphed: true,
          canDraw: lastToast?.canDraw ?? Boolean(lastRange),
          canScale1x: lastToast?.canScale1x ?? true,
        });
        return;
      }
      if (action === 'capture.saveLastAs') {
        emit({ type: 'captureToastDialog', open: true });
        try {
          const rect = lastRawToastSize ?? { w: lastToast?.width ?? 1920, h: lastToast?.height ?? 1080 };
          const source = lastToast?.source ?? 'quickScreen';
          const oneOffFolder = isMac ? '~/Desktop' : 'D:\\Temp';
          const out = outputFor(source);
          const fmt = out.format;
          const savedName = `직접지정_090507.${fmt}`;
          emitCaptureToast({
            kind: 'save',
            source,
            rect,
            hex: lastToast?.hex ?? null,
            morphed: true,
            canDraw: lastToast?.canDraw ?? Boolean(lastRange),
            savedName,
            savedPath: joinFolder(oneOffFolder, savedName),
            targetFolderOverride: oneOffFolder,
            format: fmt,
            quality: out.quality,
            scaleMode: out.scaleMode,
            canScale1x: lastToast?.canScale1x ?? true,
          });
        } finally {
          emit({ type: 'captureToastDialog', open: false });
        }
        return;
      }
      if (action === 'capture.copyLast') {
        const rect = lastRawToastSize ?? { w: lastToast?.width ?? 1920, h: lastToast?.height ?? 1080 };
        const source = lastToast?.source ?? 'quickScreen';
        emitCaptureToast({
          kind: 'both',
          source,
          rect,
          hex: lastToast?.hex ?? null,
          morphed: true,
          canDraw: lastToast?.canDraw ?? Boolean(lastRange),
          savedName: lastToast?.savedName ?? null,
          savedPath: lastToast?.savedPath ?? lastSavedPath,
        });
        return;
      }
      if (action === 'capture.copyHex') {
        const hex = lastHex ?? '#FF9F0A';
        island({ kind: 'result', variant: 'result', text: `${hex} 복사했어요` });
        return;
      }
      if (action === 'timer.open' || action === 'timer.new') {
        island({ kind: 'info', text: action === 'timer.new' ? '새 타이머 창을 열었어요' : '타이머를 열었어요' });
        return;
      }
      if (action === 'timer.closeAll') {
        emit({ type: 'timerCloseAll', promptOwner: timerAudioOwner, force: false });
        return;
      }
      island({ kind: 'info', text: `미리보기: ${action}` });
    },
    async timerReady() {
      const requested = Boolean(settings['timer.excludeFromCapture']);
      return {
        windowLabel: timerAudioOwner,
        excludeRequested: requested,
        excludeEffective: true,
        audioOwner: timerAudioOwner,
        platform,
      };
    },
    async timerSetCaptureExclude(exclude) {
      return { requested: Boolean(exclude), effective: Boolean(exclude) };
    },
    async timerOtherRects() {
      return [];
    },
    async timerSetActive() {},
    async timerForceCloseAll() {
      emit({ type: 'timerCloseAll', promptOwner: null, force: true });
    },
    async timerSetWindowMode(mode, opts) {
      const tb = opts?.targetBounds;
      const width = mode === 'maximized' ? 1440 : mode === 'fullscreen' ? 1440 : Number(tb?.width) || 560;
      const height = mode === 'maximized' ? 875 : mode === 'fullscreen' ? 900 : Number(tb?.height) || 380;
      const payload = {
        mode,
        preExpandMode: mode === 'widget' ? 'widget' : 'normal',
        x: Number(tb?.x ?? 120),
        y: Number(tb?.y ?? 80),
        width,
        height,
        alwaysOnTop: Boolean(opts?.alwaysOnTop),
      };
      emit({ type: 'timerModeChanged', payload });
      return payload;
    },
    async timerSetAlwaysOnTop(alwaysOnTop) {
      return Boolean(alwaysOnTop);
    },
    async timerDragStart() {},
    async timerDragEnd() {
      emit({ type: 'timerDragEnd', bounds: { x: 120, y: 80, width: 560, height: 380 } });
    },
    async timerResizeStart() {},
    async timerResizeEnd() {
      emit({ type: 'timerResizeEnd', bounds: { x: 120, y: 80, width: 560, height: 380 } });
    },
    async timerClaimAudio(kind) {
      const myLabel = 'ink-timer-1';
      if (kind === 'tick') {
        timerAudioOwner = myLabel;
        emit({ type: 'timerAudioOwner', owner: timerAudioOwner });
        return { allowed: true, owner: timerAudioOwner };
      }
      if (kind === 'tick_check') {
        return { allowed: timerAudioOwner === myLabel, owner: timerAudioOwner };
      }
      if (kind === 'end') {
        const now = Date.now();
        if (now - lastEndSoundAt < 500) {
          return { allowed: false, owner: timerAudioOwner };
        }
        lastEndSoundAt = now;
        return { allowed: true, owner: timerAudioOwner };
      }
      return { allowed: false, owner: timerAudioOwner };
    },
    /** 시험용: 권한 상태를 직접 바꾼다 */
    setPermissions(patch) {
      if (!perms) return state();
      Object.assign(perms, patch);
      changed();
      return state();
    },
    async getUpdateState() {
      return structuredClone(updateState);
    },
    async getUpdateCheckResult(requestId) {
      return checkResults.get(requestId) ?? null;
    },
    async whenUpdateReady() {
      return true;
    },
    async analyticsTrack(event, payload = {}) {
      if (settings['telemetry.enabled'] === false) return;
      if (telemetryItems.length >= 20) telemetryItems.shift();
      telemetryItems.push({
        event: String(event),
        distinct_id: 'preview-demo',
        timestamp: new Date().toISOString(),
        properties: payload && typeof payload === 'object' ? { ...payload } : {},
      });
    },
    async getTelemetryPreview() {
      return {
        enabled: settings['telemetry.enabled'] !== false,
        channel: channel === 'msix-store' ? 'win-store' : isMac ? 'mac-app' : 'win-nsis',
        environment: 'test',
        endpoint: 'https://telemetry.ssamuniverse.com/v1/batch',
        items: [...telemetryItems].reverse(),
      };
    },
    async adminStatsStatus() {
      return { ...adminStatsFake.status };
    },
    async adminStatsQuery(sql, force = false) {
      if (!adminStatsFake.query) throw { code: 'NOT_CONFIGURED', retryable: false };
      return adminStatsFake.query(String(sql), Boolean(force));
    },
    /** 저장했다고 치고 기록만 남긴다(saveReport를 바꾸면 그 결과를 돌려준다) */
    async adminStatsSaveReport(fileName, data) {
      const name = String(fileName);
      if (adminStatsFake.saveReport) return adminStatsFake.saveReport(name, data);
      const bytes = typeof data === 'string'
        ? Math.floor((data.replace(/=+$/, '').length * 3) / 4)
        : Number(/** @type {ArrayBuffer | Uint8Array} */ (data)?.byteLength ?? 0);
      adminStatsReports.push({ fileName: name, bytes });
      return { saved: true, path: isMac ? `/Users/…/Downloads/${name}` : `C:\\Users\\…\\Downloads\\${name}` };
    },
    /** 브라우저를 열지 않고 기록만 남긴다 */
    async adminStatsOpenLink(url) {
      adminStatsLinks.push(String(url));
    },
    /** 시험용: 저장했다고 친 보고서(이름·바이트 수) */
    get adminStatsReports() { return adminStatsReports.map((r) => ({ ...r })); },
    /** 시험용: 열려고 한 바깥 주소 */
    get adminStatsLinks() { return [...adminStatsLinks]; },
    /** 시험·미리보기용: 관리자 통계 키 파일 상태와 조회 응답을 바꾼다(query: (sql, force) => 결과, saveReport: (이름, 바이트) => 결과) */
    setAdminStats(patch) {
      adminStatsFake = { ...adminStatsFake, ...patch };
    },
    /** 시험·미리보기용: 업데이트 팝업 상태를 직접 바꾼다 */
    setUpdateState(patch) {
      clearUpdateTimers();
      updateState = { ...updateState, ...patch };
      emitUpdate();
      return structuredClone(updateState);
    },
    /** 클립보드 보관함: 전체 스냅샷 조회 */
    async vaultList() {
      return vaultSnapshot();
    },
    /** 클립보드 보관함: 항목 복사 */
    async vaultCopy(id, fromWidget = false) {
      const found = vaultEntries.find((e) => e.id === id);
      if (!found) throw new Error('vault entry not found');
      if (typeof navigator !== 'undefined' && navigator.clipboard?.writeText && found.kind !== 'image') {
        void navigator.clipboard.writeText(found.text ?? found.preview ?? '').catch(() => {});
      }
      const autoPasted = Boolean(fromWidget && settings['clipboard.autoPaste']);
      if (fromWidget) {
        island({ kind: 'info', text: '복사했어요' });
      }
      return { ok: true, autoPasted };
    },
    /** 클립보드 보관함: 상단 고정(잠금) 토글 (최대 10개) */
    async vaultTogglePin(id) {
      const target = vaultEntries.find((e) => e.id === id);
      if (!target) return vaultSnapshot();
      if (!target.pinned) {
        const pinnedCount = vaultEntries.filter((e) => e.pinned).length;
        if (pinnedCount >= 10) {
          island({ kind: 'info', text: '고정 항목은 최대 10개까지 설정돼요' });
          return vaultSnapshot();
        }
      }
      target.pinned = !target.pinned;
      target.updatedAt = Date.now();
      sortVaultEntries();
      emitVault();
      return vaultSnapshot();
    },
    /** 클립보드 보관함: 항목 삭제 */
    async vaultDelete(id) {
      vaultEntries = vaultEntries.filter((e) => e.id !== id);
      emitVault();
      return vaultSnapshot();
    },
    /** 클립보드 보관함: 비우기 */
    async vaultClear(includePinned = false) {
      vaultEntries = includePinned ? [] : vaultEntries.filter((e) => e.pinned);
      emitVault();
      return vaultSnapshot();
    },
    /** 클립보드 보관함: 시크릿 일시정지 전환 */
    async vaultPause(modeArg) {
      if (modeArg === '15m') {
        vaultPauseIndefinite = false;
        vaultPausedUntil = Date.now() + 15 * 60_000;
      } else if (modeArg === 'indefinite') {
        vaultPauseIndefinite = true;
        vaultPausedUntil = null;
      } else {
        vaultPauseIndefinite = false;
        vaultPausedUntil = null;
        vaultAccessDenied = false;
      }
      emitVault();
      return vaultSnapshot();
    },
    /** 클립보드 보관함: 우클릭 슉쇽 연동 */
    async vaultAction(id, action) {
      const act = String(action);
      vaultActionsLog.push({ id: String(id), action: act });
      if (act === 'saveFile') {
        island({ kind: 'result', text: '클립보드 이미지를 저장했어요' });
      } else if (act === 'openDir' || act.startsWith('copyText:')) {
        return { ok: true };
      }
      return { ok: true };
    },
    /** 클립보드 보관함: 설정창 보관함 탭 열기 */
    async vaultOpenSettings() {
      emit({ type: 'settingsTab', tab: 'clipboard' });
    },
    async takePendingSettingsTab() {
      const next = pendingTab;
      pendingTab = null;
      return next;
    },
    /** 클립보드 보관함: 빠른 위젯 닫기 */
    async vaultClose() {
      vaultActionsLog.push({ id: '', action: 'close' });
    },
    /** 클립보드 보관함: 우클릭 메뉴 블러 가드 */
    async vaultSetBlurGuard(active) {
      vaultActionsLog.push({ id: '', action: `blurGuard:${Boolean(active)}` });
    },
    /** 시험·미리보기용: 보관함 상태 주입 */
    setVaultState(patch) {
      if (Array.isArray(patch?.entries)) {
        vaultEntries = structuredClone(patch.entries);
        sortVaultEntries();
      }
      if ('accessDenied' in (patch ?? {})) vaultAccessDenied = Boolean(patch.accessDenied);
      if ('pausedUntil' in (patch ?? {})) vaultPausedUntil = patch.pausedUntil;
      if ('pauseIndefinite' in (patch ?? {})) vaultPauseIndefinite = Boolean(patch.pauseIndefinite);
      if ('storageDegraded' in (patch ?? {})) vaultStorageDegraded = Boolean(patch.storageDegraded);
      emitVault();
      return vaultSnapshot();
    },
    get vaultActionsLog() { return [...vaultActionsLog]; },
    async elementsStatus() {
      return {
        ready: true,
        degraded: false,
        degradedReason: null,
        totalCount: FAKE_ELEMENTS.length,
        assetBaseUrl: 'ink://localhost',
        categories: ['emoji', 'watercolor', 'stamps', 'shapes', 'arrows', 'characters', 'education', 'icons'],
        styles: ['3d', 'color', 'flat', 'watercolor', 'stamp', 'hand-drawn', 'line', 'open-peeps', 'duotone'],
        packs: [
          { kind: 'emoji-3d', count: 2, sha256: 'fake', compatible: true },
          { kind: 'emoji-vec', count: 2, sha256: 'fake', compatible: true },
          { kind: 'graphics', count: 6, sha256: 'fake', compatible: true },
          { kind: 'illust', count: 4, sha256: 'fake', compatible: true },
          { kind: 'icons', count: 4, sha256: 'fake', compatible: true },
        ],
      };
    },
    async elementsSearch(query = {}) {
      const q = String(query.q ?? query.query ?? '').trim().toLowerCase();
      const cat = query.category && query.category !== 'all' ? String(query.category).toLowerCase() : null;
      const sty = query.style && query.style !== 'all' ? String(query.style).toLowerCase() : null;
      const noAttr = Boolean(query.onlyNoAttribution ?? query.attributionFreeOnly);
      const safeOnly = Boolean(query.classroomSafe ?? query.classroomSafeOnly);
      const filtered = FAKE_ELEMENTS.filter((it) => {
        if (noAttr && it.attribution?.requiresUserAttribution) return false;
        if (safeOnly && !it.classroomSafe) return false;
        if (cat && it.category !== cat) return false;
        if (sty) {
          if (sty === 'hand-drawn') {
            if (!['hand-drawn', 'doodle', 'naive', 'sketch'].includes(it.style)) return false;
          } else if (sty === 'color') {
            if (!['color', 'fluent-color', 'flat-color', 'icon-park', 'noto', 'weather', 'flag', 'gradient', 'duotone', 'bold-duotone', 'print'].includes(it.style)) return false;
          } else if (sty === 'illust') {
            if (!(it.pak === 'illust.pak' || ['illust', 'pastel', 'scene', 'flat-illust', 'isometric', 'doodle', 'naive', 'sketch', 'hand-drawn', 'bio', 'crest', 'game-ui', 'silhouette'].includes(it.style))) return false;
          } else if (sty === 'icons') {
            if (!(it.pak === 'icons.pak' || ['icons', 'line', 'outline', 'duotone', 'bold-duotone', 'map', 'pixel'].includes(it.style))) return false;
          } else if (it.style !== sty) {
            return false;
          }
        }
        if (!q) return true;
        const hay = `${it.koName} ${it.enName} ${(it.tags || []).join(' ')} ${it.category} ${it.style}`.toLowerCase();
        return hay.includes(q);
      });
      const offset = Number(query.offset || 0);
      const limit = Number(query.limit || 36);
      const items = filtered.slice(offset, offset + limit);
      return {
        total: filtered.length,
        offset,
        limit,
        hasMore: offset + items.length < filtered.length,
        degradedReason: null,
        items,
      };
    },
    async elementsMeta(id) {
      return FAKE_ELEMENTS.find((it) => it.id === id) || null;
    },
    async elementsBlobPut(_bytes, _mime) {
      return { assetRef: 'sha256:0000', url: 'ink://localhost/blob/0000' };
    },
    async elementsNotices() {
      return [
        'ShookShok (screen-ink) - Third-Party Software, Font & Asset Notices',
        '',
        '1. Fonts: Freesentation · Paperlogy · IBM Plex Mono · Pretendard (SIL OFL 1.1)',
        '2. Unicode CLDR (Unicode License v3) · Emojibase (MIT)',
        '3. Elements Library: CC0-1.0 / MIT / Apache-2.0 / ISC / CC-BY-3.0 / CC-BY-4.0',
      ].join('\n');
    },
    async elementsTouchIdle() {},
    async textFocus() {},
    async observeWindowBounds() { return null; },
    async whenEventsReady() { return true; },
    subscribe(handler) { subs.add(handler); return () => subs.delete(handler); },
  };
}
