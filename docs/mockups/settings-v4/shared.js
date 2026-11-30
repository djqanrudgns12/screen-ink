(function () {
  'use strict';

  // ── 슉쇽 맞춤 아이콘(packages/ink-ui/src/lib/icons/icons.js 실측 경로) ──
  const ICONS = {
    region: [
      { tag: 'path', d: 'M4 8.5V6a2 2 0 0 1 2-2h2.5M15.5 4H18a2 2 0 0 1 2 2v2.5M20 15.5V18a2 2 0 0 1-2 2h-2.5M8.5 20H6a2 2 0 0 1-2-2v-2.5' },
      { tag: 'path', d: 'M12 9.25v5.5M9.25 12h5.5' },
      { tag: 'circle', role: 'accent', cx: 12, cy: 12, r: 1.6 },
    ],
    window: [
      { tag: 'rect', x: 3.5, y: 5, width: 17, height: 14, rx: 2.2 },
      { tag: 'path', d: 'M3.5 9.25h17' },
      { tag: 'circle', role: 'dot', cx: 6.3, cy: 7.1, r: 0.85 },
      { tag: 'circle', role: 'dot', cx: 9.1, cy: 7.1, r: 0.85 },
    ],
    record: [
      { tag: 'circle', cx: 12, cy: 12, r: 8 },
      { tag: 'circle', role: 'danger', cx: 12, cy: 12, r: 3.4 },
    ],
    draw: [
      { tag: 'path', d: 'M15 4.2l4.8 4.8L10 18.8H5.2V14z' },
      { tag: 'path', d: 'M13 6.2l4.8 4.8' },
      { tag: 'path', d: 'M4.5 21c2.4 0 3.6-1.4 6-1.4s3.4 1.4 5.5 1.4c1.5 0 2.5-.5 3.5-1.2' },
      { tag: 'circle', role: 'accent', cx: 5.8, cy: 18.2, r: 1.4 },
    ],
    zoom: [
      { tag: 'circle', cx: 10.5, cy: 10.5, r: 6.5 },
      { tag: 'path', d: 'M15.5 15.5L20 20' },
      { tag: 'path', d: 'M10.5 8v5M8 10.5h5' },
      { tag: 'circle', role: 'accent', cx: 10.5, cy: 10.5, r: 1.5 },
    ],
    board: [
      { tag: 'rect', x: 3.5, y: 4.5, width: 17, height: 11, rx: 1.8 },
      { tag: 'path', d: 'M8 20l2-4.5M16 20l-2-4.5M12 15.5V20' },
    ],
    folder: [
      { tag: 'path', d: 'M3.5 7.5a2 2 0 0 1 2-2h4l2 2h7a2 2 0 0 1 2 2v7.5a2 2 0 0 1-2 2h-13a2 2 0 0 1-2-2z' },
      { tag: 'circle', role: 'accent', cx: 16.2, cy: 13.5, r: 1.4 },
    ],
    shortcuts: [
      { tag: 'rect', x: 2.75, y: 6, width: 18.5, height: 12, rx: 2.2 },
      { tag: 'circle', role: 'dot', cx: 6.5, cy: 10, r: 0.85 },
      { tag: 'circle', role: 'dot', cx: 10.1, cy: 10, r: 0.85 },
      { tag: 'circle', role: 'dot', cx: 13.9, cy: 10, r: 0.85 },
      { tag: 'circle', role: 'dot', cx: 17.5, cy: 10, r: 0.85 },
      { tag: 'path', d: 'M7.5 14.2h9' },
      { tag: 'circle', role: 'accent', cx: 17.5, cy: 14.2, r: 1.2 },
    ],
    settings: [
      { tag: 'path', d: 'M4 7.5h8.5M16.5 7.5H20M4 16.5h3.5M11.5 16.5H20' },
      { tag: 'circle', cx: 14.5, cy: 7.5, r: 2 },
      { tag: 'circle', cx: 9.5, cy: 16.5, r: 2 },
      { tag: 'circle', role: 'accent', cx: 14.5, cy: 7.5, r: 1.1 },
    ],
    'help-circle': [
      { tag: 'circle', cx: 12, cy: 12, r: 8.25 },
      { tag: 'path', d: 'M9.7 9.5a2.4 2.4 0 0 1 4.6.8c0 1.6-2.3 2-2.3 3.4' },
      { tag: 'circle', role: 'accent-or-dot', cx: 12, cy: 16.7, r: 1.35 },
    ],
    info: [
      { tag: 'circle', cx: 12, cy: 12, r: 8.25 },
      { tag: 'path', d: 'M12 11.2v4.8' },
      { tag: 'circle', role: 'accent-or-dot', cx: 12, cy: 8.2, r: 1.35 },
    ],
    search: [
      { tag: 'circle', cx: 10.5, cy: 10.5, r: 6.5 },
      { tag: 'path', d: 'M15.5 15.5L20 20' },
    ],
    save: [
      { tag: 'path', d: 'M12 4v10.5' },
      { tag: 'path', d: 'M8 10.5l4 4 4-4' },
      { tag: 'path', d: 'M4.5 15.5v2.5a2 2 0 0 0 2 2h11a2 2 0 0 0 2-2v-2.5' },
    ],
    pin: [
      { tag: 'path', d: 'M14.5 4l5.5 5.5-2 2-1.5-.5-3.5 3.5.5 2-1.5 1.5-4.5-4.5 1.5-1.5 2 .5 3.5-3.5-.5-1.5z' },
      { tag: 'path', d: 'M8.5 15.5L4 20' },
    ],
    warning: [
      { tag: 'path', d: 'M10.4 4.8L3.4 17a1.8 1.8 0 0 0 1.6 2.7h14a1.8 1.8 0 0 0 1.6-2.7l-7-12.2a1.8 1.8 0 0 0-3.2 0z' },
      { tag: 'path', d: 'M12 10v3.8' },
      { tag: 'circle', role: 'dot', cx: 12, cy: 16.7, r: 0.9 },
    ],
    'window-minimize': [{ tag: 'path', d: 'M6 12h12' }],
    'window-maximize': [{ tag: 'rect', x: 5.5, y: 5.5, width: 13, height: 13, rx: 1.5 }],
    close: [{ tag: 'path', d: 'M6 6l12 12M18 6L6 18' }],
  };

  function iconSvg(name, size, opts) {
    const shapes = ICONS[name] || ICONS.settings;
    const accent = opts && opts.accent;
    const sw = size <= 16 ? 1.75 : 1.6;
    const accentColor = 'var(--ink-accent-icon)';
    const body = shapes
      .map((s) => {
        if (s.role === 'accent-or-dot') {
          const fill = accent ? accentColor : 'currentColor';
          return `<circle cx="${s.cx}" cy="${s.cy}" r="${s.r}" fill="${fill}" stroke="none"/>`;
        }
        if (s.role === 'accent') {
          if (!accent) return '';
          return `<circle cx="${s.cx}" cy="${s.cy}" r="${s.r}" fill="${accentColor}" stroke="none"/>`;
        }
        if (s.role === 'danger') {
          const fill = accent ? 'var(--ink-danger)' : 'currentColor';
          return `<circle cx="${s.cx}" cy="${s.cy}" r="${s.r}" fill="${fill}" stroke="none"/>`;
        }
        if (s.role === 'dot') {
          return `<circle cx="${s.cx}" cy="${s.cy}" r="${s.r}" fill="currentColor" stroke="none"/>`;
        }
        if (s.tag === 'path') return `<path d="${s.d}"/>`;
        if (s.tag === 'rect') return `<rect x="${s.x}" y="${s.y}" width="${s.width}" height="${s.height}" rx="${s.rx || 0}"/>`;
        if (s.tag === 'circle') return `<circle cx="${s.cx}" cy="${s.cy}" r="${s.r}"/>`;
        return '';
      })
      .join('');
    return `<svg width="${size}" height="${size}" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="${sw}" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">${body}</svg>`;
  }

  // ── 메뉴 정의 (Claude 1차 검수 확정: 2그룹 + 하단 고정 = 9개 화면) ──
  const MENUS = [
    { id: 'capture', group: 'feature', label: '화면 캡처', icon: 'region', file: '01-capture.html' },
    { id: 'recording', group: 'feature', label: '화면 녹화', icon: 'record', file: '02-recording.html' },
    { id: 'draw', group: 'feature', label: '그리기·칠판', icon: 'draw', file: '03-draw-board.html' },
    { id: 'zoom', group: 'feature', label: '화면 확대', icon: 'zoom', file: '04-zoom.html' },
    { id: 'storage', group: 'common', label: '저장·파일', icon: 'folder', file: '05-storage.html' },
    { id: 'shortcuts', group: 'common', label: '단축키', icon: 'shortcuts', file: '06-shortcuts.html' },
    { id: 'general', group: 'common', label: '일반', icon: 'settings', file: '07-general.html' },
    { id: 'guide', group: 'footer', label: '사용 가이드', icon: 'help-circle', file: '08-guide.html' },
    { id: 'about', group: 'footer', label: '앱 정보', icon: 'info', file: '09-about.html' },
  ];

  // ── 시안 공용 상태 ──
  const urlParams = new URLSearchParams(window.location.search);
  const INITIAL_THEME = urlParams.get('theme') === 'dark' ? 'dark' : 'light';
  const INITIAL_FONT = urlParams.get('fontSize') === 'large' ? 'large' : 'normal';
  const INITIAL_OS = urlParams.get('os') === 'windows' ? 'windows' : 'macos';
  const CAPTURE_MODE = urlParams.get('capture') === '1';

  const state = {
    theme: INITIAL_THEME,
    fontSize: INITIAL_FONT,
    os: INITIAL_OS,
    // 01 화면 캡처
    captureResult: 'copy',
    captureToast: '5s',
    captureCursor: false,
    captureSound: false,
    quickMode: 'screen',
    quickResult: 'copy',
    quickFolder: '',
    captureDelay: 3,
    captureElement: true,
    captureMagnet: true,
    captureHistory: 20,
    excludedApps: [
      { name: 'Slack', auto: false },
      { name: 'Notion', auto: true },
    ],
    addingApp: false,
    // 02 화면 녹화
    recQuality: 'standard', // high(0.12) | standard(0.08) | compact(0.05)
    recFps: 30,
    recMaxRes: '1080p',
    recMic: true,
    recMicDevice: 'MacBook Pro 마이크',
    recSystemAudio: false,
    recCursor: true,
    recClickHighlight: false,
    recCountdown: '3s',
    recAfter: 'toast',
    recFolder: '',
    // 03 그리기·칠판
    drawColor: 'R',
    drawWidth: 5,
    drawSmoothing: 'light',
    drawStraighten: true,
    drawShapeHold: true,
    drawShapeApply: 'suggest',
    drawKeep: true,
    drawEsc: 'step',
    drawRightClickPan: true,
    boardBg: 'white',
    boardGrid: 'none',
    // 04 화면 확대
    zoomScale: 1.5,
    zoomFollow: 'pointer',
    zoomCursor: 'brackets',
    zoomMinimap: true,
    zoomShareCompat: false,
    // 05 저장·파일
    outFolder: '~/Pictures/Shookshok',
    outDateSubfolder: true,
    outTemplate: 'Shookshok_{yyyy}{MM}{dd}_{HH}{mm}{ss}',
    outFormat: 'png',
    outJpegQuality: '85',
    outMacScale: '2x',
    // 06 단축키
    shortcutScope: 'global',
    shortcutPreset: 'presentation',
    shortcutFilter: '',
    shortcutRecordingId: null,
    collapsedShortcutGroups: {},
    shortcuts: [
      { id: 'region', group: '찍기·녹화', label: '영역 찍기', keysWin: ['F1'], keysMac: ['F1'], scope: 'global' },
      { id: 'window', group: '찍기·녹화', label: '빠른 찍기', keysWin: ['F2'], keysMac: ['F2'], scope: 'global' },
      { id: 'record', group: '찍기·녹화', label: '화면 녹화', keysWin: ['F3'], keysMac: ['F3'], scope: 'global' },
      { id: 'last', group: '찍기·녹화', label: '방금 범위 다시 찍기', keysWin: ['Shift', 'F1'], keysMac: ['⇧', 'F1'], scope: 'global' },
      { id: 'active', group: '찍기·녹화', label: '지금 창 바로 찍기', keysWin: ['Shift', 'F2'], keysMac: ['⇧', 'F2'], scope: 'global' },
      { id: 'delay', group: '찍기·녹화', label: '타이머 캡처', keysWin: ['Alt', 'F1'], keysMac: ['⌥', 'F1'], scope: 'global' },
      { id: 'draw', group: '화면 도구', label: '그리기', keysWin: ['Alt', '1'], keysMac: ['⌥', '1'], scope: 'global' },
      { id: 'zoom', group: '화면 도구', label: '확대', keysWin: ['Alt', '2'], keysMac: ['⌥', '2'], scope: 'global' },
      { id: 'board', group: '화면 도구', label: '칠판', keysWin: ['Alt', '3'], keysMac: ['⌥', '3'], scope: 'global' },
      { id: 'restore', group: '빠른 동작', label: '닫은 필기 다시 열기', keysWin: ['Alt', 'Shift', '1'], keysMac: ['⌥', '⇧', '1'], scope: 'global' },
      { id: 'pause', group: '빠른 동작', label: '단축키 켜기·끄기', keysWin: ['Alt', '`'], keysMac: ['⌥', '`'], scope: 'global' },
      { id: 'pin', group: '빠른 동작', label: '화면에 고정', keysWin: ['Alt', 'Shift', 'V'], keysMac: ['⌥', '⇧', 'V'], scope: 'global', later: true },
      { id: 'pinToggle', group: '빠른 동작', label: '고정 숨기기·보이기', keysWin: ['Alt', 'Shift', 'H'], keysMac: ['⌥', '⇧', 'H'], scope: 'global', later: true },
      { id: 'timer', group: '빠른 동작', label: '타이머', keysWin: ['Alt', '4'], keysMac: ['⌥', '4'], scope: 'global', later: true },
      { id: 'c-copy', group: '찍은 뒤', label: '복사하고 끝내기', keysWin: ['Enter'], keysMac: ['Enter'], scope: 'inapp' },
      { id: 'c-save', group: '찍은 뒤', label: '파일로 저장', keysWin: ['Ctrl', 'S'], keysMac: ['⌘', 'S'], scope: 'inapp' },
      { id: 'c-quick', group: '찍은 뒤', label: '빠른 저장', keysWin: ['Ctrl', 'Shift', 'S'], keysMac: ['⌘', '⇧', 'S'], scope: 'inapp' },
      { id: 'd-pen', group: '그리는 중', label: '펜 도구', keysWin: ['P'], keysMac: ['P'], scope: 'inapp' },
      { id: 'd-marker', group: '그리는 중', label: '형광펜', keysWin: ['M'], keysMac: ['M'], scope: 'inapp' },
      { id: 'd-text', group: '그리는 중', label: '글자 도구', keysWin: ['T'], keysMac: ['T'], scope: 'inapp' },
      { id: 'd-undo', group: '그리는 중', label: '되돌리기', keysWin: ['Ctrl', 'Z'], keysMac: ['⌘', 'Z'], scope: 'inapp' },
    ],
    // 07 일반
    themeChoice: INITIAL_THEME === 'dark' ? 'dark' : 'system',
    lang: 'ko',
    autostart: true,
    topmostBorder: 4,
    topmostSound: false,
    // 08 가이드
    openGuideId: 'capture',
    // 09 앱 정보
    autoUpdate: true,
    updateMsg: '',
    // 검색
    searchOpen: urlParams.get('search') === '1',
    searchQuery: urlParams.get('search') === '1' ? '화질' : '',
  };

  const PEN_COLORS = {
    R: { hex: '#E5484D', fg: '#121212', label: '빨강' },
    Y: { hex: '#F2B705', fg: '#121212', label: '노랑' },
    G: { hex: '#2BA36B', fg: '#121212', label: '초록' },
    O: { hex: '#F97316', fg: '#121212', label: '주황' },
    B: { hex: '#2F6FED', fg: '#FFFFFF', label: '파랑' },
    L: { hex: '#84CC16', fg: '#121212', label: '연두' },
  };

  const SEARCH_INDEX = [
    { menu: 'capture', path: '화면 캡처 › 기본 동작', title: '찍은 뒤 동작 (복사·저장)', keys: [] },
    { menu: 'capture', path: '화면 캡처 › 빠른 캡처 · 타이머', title: '타이머 캡처 대기 시간', keys: ['⌥', 'F1'] },
    { menu: 'capture', path: '화면 캡처 › 자동 영역 인식 · 기억', title: '창 속 칸까지 찾기', keys: [] },
    { menu: 'capture', path: '화면 캡처 › 자동 영역 인식 · 기억', title: '최근 범위 기억', keys: [] },
    { menu: 'recording', path: '화면 녹화 › 영상 화질 · 크기', title: '영상 화질 및 예상 용량', keys: ['F3'] },
    { menu: 'recording', path: '화면 녹화 › 소리', title: '마이크 녹음 · 입력 장치', keys: [] },
    { menu: 'recording', path: '화면 녹화 › 소리', title: '시스템 소리 함께 녹음', keys: [] },
    { menu: 'recording', path: '화면 녹화 › 화면 표시 · 시작', title: '마우스 커서 표시 · 클릭 강조', keys: [] },
    { menu: 'draw', path: '그리기·칠판 › 기본 펜', title: '처음 펜 색 · 기본 굵기', keys: ['⌥', '1'] },
    { menu: 'draw', path: '그리기·칠판 › 자동 보정', title: '멈추면 도형으로 · 바꾸기 전에', keys: [] },
    { menu: 'draw', path: '그리기·칠판 › 칠판', title: '기본 칠판 배경 (흰·검은 칠판)', keys: ['⌥', '3'] },
    { menu: 'zoom', path: '화면 확대 › 커서 강조 · 안내', title: '커서 모양 (꺾쇠·동그라미·점·배율 표시·깜빡임)', keys: ['⌥', '2'] },
    { menu: 'zoom', path: '화면 확대 › 호환성', title: '화상회의에 확대 보이게', keys: [] },
    { menu: 'storage', path: '저장·파일 › 저장 위치', title: '기본 저장 폴더 · 날짜별 하위 폴더', keys: [] },
    { menu: 'storage', path: '저장·파일 › 파일 이름 규칙', title: '파일 이름 구성 요소', keys: [] },
    { menu: 'storage', path: '저장·파일 › 이미지 형식 · 화질', title: 'PNG · JPG 화질', keys: [] },
    { menu: 'shortcuts', path: '단축키 › 추천 단축키 묶음', title: '추천 묶음 · 키 변경', keys: [] },
    { menu: 'general', path: '일반 › 모양 · 글자', title: '테마 · 언어 · 글자 크기', keys: [] },
    { menu: 'general', path: '일반 › 데이터', title: '설정 내보내기 · 모든 설정 초기화', keys: [] },
    { menu: 'guide', path: '사용 가이드', title: '첫 실행 안내 다시 보기 · 기능 설명', keys: [] },
    { menu: 'about', path: '앱 정보 › 업데이트', title: '자동 업데이트 확인 · 버전 정보', keys: [] },
  ];

  function esc(str) {
    return String(str ?? '')
      .replace(/&/g, '&amp;')
      .replace(/</g, '&lt;')
      .replace(/>/g, '&gt;')
      .replace(/"/g, '&quot;');
  }

  function renderKeycaps(keys, waiting) {
    if (!keys || !keys.length) return '<span class="ink-badge-muted">비움</span>';
    return `<span class="ink-keycaps">${keys
      .map((k) => `<kbd class="ink-kbd"${waiting ? ' data-waiting="true"' : ''}>${esc(k)}</kbd>`)
      .join('')}</span>`;
  }

  function renderSwitch(id, checked, label) {
    return `<button type="button" role="switch" class="ink-switch" data-switch="${id}" aria-checked="${checked}" aria-label="${esc(label)}"><span class="ink-switch-thumb"></span></button>`;
  }

  function renderSegmented(id, value, options) {
    return `<div class="ink-seg" role="radiogroup">${options
      .map(
        (o) =>
          `<button type="button" role="radio" class="ink-seg-btn" data-seg="${id}" data-val="${esc(o.value)}" aria-checked="${String(value) === String(o.value)}">${esc(o.label)}</button>`,
      )
      .join('')}</div>`;
  }

  function renderRow(opts) {
    const depClass = opts.dep ? ' is-dep' : '';
    const disabledAttr = opts.disabled ? ' data-disabled="true"' : '';
    const subContent = opts.subHtml ? opts.subHtml : opts.sub ? esc(opts.sub) : '';
    const subHtml = subContent
      ? `<div class="ink-row-sub${opts.disabled ? ' ink-dep-hint' : ''}${opts.subMono ? ' ink-mono' : ''}">${subContent}</div>`
      : '';
    const extraBadge = opts.badge ? `<span class="ink-badge-muted${opts.badgeMono ? ' ink-mono' : ''}">${esc(opts.badge)}</span>` : '';
    return `
      <div class="ink-row-wrap${depClass}"${disabledAttr}>
        <div class="ink-row" data-has-sub="${Boolean(subContent)}">
          <div class="ink-row-main">
            <div class="ink-row-label-line">
              <span class="ink-row-label"${opts.danger ? ' data-danger="true"' : ''}>${esc(opts.label)}</span>
              ${extraBadge}
            </div>
            ${subHtml}
          </div>
          <div class="ink-row-control">${opts.control || ''}</div>
        </div>
      </div>
    `;
  }

  // ── recording.rs 공식 기반 추정 MB/분 계산 (16 Mbps 상한 반영) ──
  function estimateRecordingMbPerMin() {
    const dims = state.recMaxRes === '720p' ? [1280, 720] : state.recMaxRes === 'original' ? [2560, 1440] : [1920, 1080];
    const bpp = state.recQuality === 'high' ? 0.12 : state.recQuality === 'compact' ? 0.05 : 0.08;
    const raw = dims[0] * dims[1] * state.recFps * bpp;
    const bps = Math.max(1_000_000, Math.min(16_000_000, raw));
    const mbPerMin = Math.round((bps * 60) / 8 / 1_048_576);
    const capped = raw >= 16_000_000;
    return { mbPerMin, mbps: (bps / 1_000_000).toFixed(1), capped, resLabel: state.recMaxRes === 'original' ? '1440p' : state.recMaxRes };
  }

  function renderFilenamePreview() {
    const ext = state.outFormat === 'jpg' ? 'jpg' : 'png';
    const raw = (state.outTemplate || 'Shookshok')
      .replace(/\{yyyy\}/g, '2026')
      .replace(/\{MM\}/g, '11')
      .replace(/\{dd\}/g, '30')
      .replace(/\{HH\}/g, '23')
      .replace(/\{mm\}/g, '51')
      .replace(/\{ss\}/g, '08')
      .replace(/\{앱\}/g, 'Safari')
      .replace(/\{n\}/g, '001');
    return `${raw}.${ext}`;
  }

  // ── 9개 메뉴 페이지 렌더러 ──
  function renderCapturePage() {
    const altKey = state.os === 'macos' ? 'Option' : 'Alt';
    return {
      title: '화면 캡처',
      sub: '',
      html: `
        <section class="ink-section">
          <div class="ink-section-head"><h2 class="ink-section-title">기본 동작</h2></div>
          <div class="ink-group">
            ${renderRow({
              label: '찍은 뒤',
              sub: 'Enter 또는 더블클릭할 때 실행해요',
              control: renderSegmented('captureResult', state.captureResult, [
                { value: 'copy', label: '복사' },
                { value: 'save', label: '저장' },
                { value: 'both', label: '복사+저장' },
              ]),
            })}
            ${renderRow({
              label: '캡처 후 미리보기',
              sub: '화면 구석에 결과 카드를 띄워요 · 마우스를 올리면 멈춰요',
              control: `
                <select class="ink-select" data-select="captureToast" aria-label="캡처 후 미리보기 시간">
                  ${[
                    ['off', '끔'],
                    ['3s', '3초'],
                    ['5s', '5초'],
                    ['10s', '10초'],
                    ['15s', '15초'],
                    ['stay', '직접 닫기'],
                  ]
                    .map(([v, l]) => `<option value="${v}"${state.captureToast === v ? ' selected' : ''}>${l}</option>`)
                    .join('')}
                </select>
              `,
            })}
            ${renderRow({
              label: '마우스 커서 포함',
              subHtml: '찍는 동안 <kbd class="ink-inline-kbd ink-mono">`</kbd> 키로도 바로 켜고 끌 수 있어요',
              control: renderSwitch('captureCursor', state.captureCursor, '마우스 커서 포함'),
            })}
            ${renderRow({
              label: '찰칵 소리',
              control: renderSwitch('captureSound', state.captureSound, '찰칵 소리'),
            })}
          </div>
        </section>

        <section class="ink-section">
          <div class="ink-section-head"><h2 class="ink-section-title">빠른 캡처 · 타이머</h2></div>
          <div class="ink-group">
            ${renderRow({
              label: '빠른 캡처 대상',
              badge: 'F2',
              badgeMono: true,
              sub: state.quickMode === 'screen' ? '커서가 있는 화면 전체를 바로 찍어요' : state.quickMode === 'active' ? '지금 맨 앞에 열린 창을 바로 찍어요' : '마우스로 창을 가리켜 골라 찍어요',
              control: renderSegmented('quickMode', state.quickMode, [
                { value: 'screen', label: '화면 전체' },
                { value: 'active', label: '활성 창' },
                { value: 'pick', label: '창 고르기' },
              ]),
            })}
            ${renderRow({
              dep: true,
              label: '빠른 캡처 뒤',
              control: renderSegmented('quickResult', state.quickResult, [
                { value: 'copy', label: '복사' },
                { value: 'save', label: '저장' },
                { value: 'both', label: '복사+저장' },
              ]),
            })}
            ${renderRow({
              dep: true,
              label: '빠른 캡처 저장 위치',
              sub: state.quickFolder || '저장·파일의 기본 폴더와 같음',
              control: `
                <button type="button" class="ink-btn">열기</button>
                <button type="button" class="ink-btn" data-action="pickQuickFolder">바꾸기</button>
              `,
            })}
            ${renderRow({
              label: '타이머 캡처 대기 시간',
              badge: state.os === 'macos' ? '⌥ F1' : 'Alt+F1',
              badgeMono: true,
              sub: '메뉴나 툴팁이 열릴 때까지 기다린 뒤 찍어요',
              control: renderSegmented('captureDelay', state.captureDelay, [
                { value: 3, label: '3초' },
                { value: 5, label: '5초' },
                { value: 10, label: '10초' },
              ]),
            })}
          </div>
        </section>

        <section class="ink-section">
          <div class="ink-section-head"><h2 class="ink-section-title">자동 영역 인식 · 기억</h2></div>
          <div class="ink-group">
            ${renderRow({
              label: '창 속 칸까지 찾기',
              sub: '버튼·표·패널 단위로 골라요 · 끄면 창 단위로만',
              control: renderSwitch('captureElement', state.captureElement, '창 속 칸까지 찾기'),
            })}
            ${renderRow({
              label: '가장자리에 맞추기',
              sub: `${altKey} 누르는 동안은 꺼져요`,
              control: renderSwitch('captureMagnet', state.captureMagnet, '가장자리에 맞추기'),
            })}
            <div class="ink-row-wrap">
              <div class="ink-row" data-has-sub="true">
                <div class="ink-row-main">
                  <div class="ink-row-label-line"><span class="ink-row-label">인식 제외 앱</span></div>
                  <div class="ink-row-sub">느린 앱은 자동으로 창 단위로만 찾아요</div>
                </div>
                <div class="ink-row-control">
                  <div class="ink-chips">
                    ${state.excludedApps
                      .map(
                        (a) =>
                          `<button type="button" class="ink-chip ink-mono" data-remove-app="${esc(a.name)}">${esc(a.name)}${a.auto ? ' · 자동' : ''} ×</button>`,
                      )
                      .join('')}
                    ${
                      state.addingApp
                        ? `<input type="text" class="ink-input ink-mono" style="width:110px;height:26px" id="ink-add-app-input" placeholder="${state.os === 'macos' ? 'Safari' : 'app.exe'}">`
                        : `<button type="button" class="ink-btn" style="height:26px;padding:0 10px" data-action="startAddApp">추가</button>`
                    }
                  </div>
                </div>
              </div>
            </div>
            ${renderRow({
              label: '최근 범위 기억',
              sub: 'R·쉼표·마침표로 다시 골라요 · 그림은 남기지 않아요',
              control: `
                <select class="ink-select" data-select="captureHistory" aria-label="최근 범위 기억 개수">
                  ${[
                    [0, '끔'],
                    [10, '10개'],
                    [20, '20개'],
                    [50, '50개'],
                  ]
                    .map(([v, l]) => `<option value="${v}"${Number(state.captureHistory) === v ? ' selected' : ''}>${l}</option>`)
                    .join('')}
                </select>
                <button type="button" class="ink-btn"${state.captureHistory === 0 ? ' disabled' : ''}>지우기</button>
              `,
            })}
          </div>
        </section>
      `,
    };
  }

  function renderRecordingPage() {
    const est = estimateRecordingMbPerMin();
    return {
      title: '화면 녹화',
      sub: '강의·발표 녹화 화질과 소리를 정해요',
      html: `
        <section class="ink-section">
          <div class="ink-section-head">
            <h2 class="ink-section-title">영상 화질 · 크기</h2>
            <span class="ink-badge-muted ink-mono">약 ${est.mbPerMin} MB/분 추정 · ${est.resLabel} ${state.recFps}fps</span>
          </div>
          <div class="ink-group">
            ${renderRow({
              label: '영상 화질',
              sub: est.capped
                ? '16 Mbps 상한 때문에 이 해상도에서는 고화질과 표준이 같아요'
                : '수업·문서 녹화는 표준이면 선명하고 용량도 알맞아요',
              control: renderSegmented('recQuality', state.recQuality, [
                { value: 'compact', label: '용량 절약' },
                { value: 'standard', label: '표준' },
                { value: 'high', label: '고화질' },
              ]),
            })}
            ${renderRow({
              label: '프레임 속도',
              sub: '30 fps 표준 · 60 fps 부드러운 움직임',
              control: renderSegmented('recFps', state.recFps, [
                { value: 30, label: '30 fps' },
                { value: 60, label: '60 fps' },
              ]),
            })}
            ${renderRow({
              label: '최대 해상도',
              sub: '고해상도 모니터에서 영상 용량을 줄일 때 낮춰요',
              control: renderSegmented('recMaxRes', state.recMaxRes, [
                { value: 'original', label: '원본' },
                { value: '1080p', label: '1080p' },
                { value: '720p', label: '720p' },
              ]),
            })}
          </div>
        </section>

        <section class="ink-section">
          <div class="ink-section-head"><h2 class="ink-section-title">소리</h2></div>
          <div class="ink-group">
            ${renderRow({
              label: '마이크 녹음',
              sub: '내 목소리를 영상에 함께 담아요',
              control: renderSwitch('recMic', state.recMic, '마이크 녹음'),
            })}
            ${renderRow({
              dep: true,
              disabled: !state.recMic,
              label: '입력 장치',
              sub: state.recMic ? '' : '켜면 고를 수 있어요',
              control: `
                <select class="ink-select" data-select="recMicDevice" aria-label="마이크 입력 장치"${state.recMic ? '' : ' disabled'}>
                  ${['기본 장치', 'MacBook Pro 마이크', 'USB 콘덴서 마이크']
                    .map((d) => `<option value="${esc(d)}"${state.recMicDevice === d ? ' selected' : ''}>${esc(d)}</option>`)
                    .join('')}
                </select>
              `,
            })}
            ${renderRow({
              label: '시스템 소리 함께 녹음',
              sub: '컴퓨터에서 나는 소리도 함께 넣어요 · 메신저 알림음 주의',
              control: renderSwitch('recSystemAudio', state.recSystemAudio, '시스템 소리 함께 녹음'),
            })}
          </div>
        </section>

        <section class="ink-section">
          <div class="ink-section-head"><h2 class="ink-section-title">화면 표시 · 시작</h2></div>
          <div class="ink-group">
            ${renderRow({
              label: '마우스 커서 표시',
              control: renderSwitch('recCursor', state.recCursor, '마우스 커서 표시'),
            })}
            ${renderRow({
              dep: true,
              disabled: !state.recCursor,
              label: '클릭 강조',
              sub: state.recCursor ? '클릭할 때 커서 주변에 동그란 표시가 번져요' : '켜면 고를 수 있어요',
              control: renderSwitch('recClickHighlight', state.recClickHighlight, '클릭 강조'),
            })}
            ${renderRow({
              label: '시작 카운트다운',
              sub: '범위를 고른 뒤 화면 위 알약에서 숫자를 세고 시작해요',
              control: renderSegmented('recCountdown', state.recCountdown, [
                { value: 'off', label: '끔' },
                { value: '3s', label: '3초' },
                { value: '5s', label: '5초' },
              ]),
            })}
          </div>
        </section>

        <section class="ink-section">
          <div class="ink-section-head"><h2 class="ink-section-title">마무리</h2></div>
          <div class="ink-group">
            ${renderRow({
              label: '녹화한 뒤',
              control: renderSegmented('recAfter', state.recAfter, [
                { value: 'toast', label: '미리보기' },
                { value: 'folder', label: '폴더 열기' },
                { value: 'save', label: '저장만' },
              ]),
            })}
            ${renderRow({
              dep: true,
              label: '녹화 저장 위치',
              sub: state.recFolder || '저장·파일의 기본 폴더와 같음',
              control: `
                <button type="button" class="ink-btn">열기</button>
                <button type="button" class="ink-btn" data-action="pickRecFolder">바꾸기</button>
              `,
            })}
          </div>
        </section>
      `,
    };
  }

  function renderDrawPage() {
    const pen = PEN_COLORS[state.drawColor] || PEN_COLORS.R;
    const isBlackBoard = state.boardBg === 'black';
    const restoreKey = state.os === 'macos' ? '⌥⇧1' : 'Alt+Shift+1';
    return {
      title: '그리기·칠판',
      sub: '',
      html: `
        <section class="ink-section">
          <div class="ink-section-head"><h2 class="ink-section-title">미리 보기</h2></div>
          <div class="ink-group">
            <div class="ink-draw-stage">
              <div class="ink-draw-stage-bar">
                <span>${isBlackBoard ? '검은 칠판' : '흰 칠판'} · ${pen.label} ${state.drawWidth}px</span>
                <span class="ink-mono">${state.os === 'macos' ? '⌥1 그리기 · ⌥3 칠판' : 'Alt+1 그리기 · Alt+3 칠판'}</span>
              </div>
              <div class="ink-draw-canvas-box" data-bg="${state.boardBg}" data-grid="${state.boardGrid}">
                <svg viewBox="0 0 560 92" width="100%" height="92" aria-hidden="true">
                  <path d="M 38 56 C 95 20, 150 74, 218 36 C 266 10, 305 68, 360 44" fill="none" stroke="${pen.hex}" stroke-width="${Math.min(18, Math.max(2, state.drawWidth))}" stroke-linecap="round"/>
                  <rect x="404" y="22" width="108" height="46" rx="6" fill="none" stroke="${pen.hex}" stroke-width="${Math.min(8, Math.max(2, Math.round(state.drawWidth * 0.7)))}" opacity="0.88"/>
                </svg>
              </div>
            </div>
          </div>
        </section>

        <section class="ink-section">
          <div class="ink-section-head"><h2 class="ink-section-title">기본 펜</h2></div>
          <div class="ink-group">
            ${renderRow({
              label: '처음 펜 색',
              control: `<div class="ink-pen-swatches" role="radiogroup" aria-label="처음 펜 색">${Object.entries(PEN_COLORS)
                .map(
                  ([k, meta]) =>
                    `<button type="button" role="radio" class="ink-pen-swatch" data-pen="${k}" aria-checked="${state.drawColor === k}" data-selected="${state.drawColor === k}" style="background:${meta.hex};color:${meta.fg}">${k}</button>`,
                )
                .join('')}</div>`,
            })}
            ${renderRow({
              label: '기본 굵기',
              sub: state.os === 'macos' ? '그리는 중 ⌘+휠로도 바로 바꿔요' : '그리는 중 Ctrl+휠로도 바로 바꿔요',
              control: `
                <div class="ink-slider-row">
                  <span class="ink-width-dot-wrap" aria-hidden="true">
                    <span class="ink-width-dot" style="width:${Math.max(4, Math.min(22, state.drawWidth))}px;height:${Math.max(4, Math.min(22, state.drawWidth))}px;background:${pen.hex}"></span>
                  </span>
                  <input type="range" class="ink-range" min="1" max="30" value="${state.drawWidth}" data-range="drawWidth" aria-label="기본 굵기">
                  <span class="ink-mono" style="min-width:38px;text-align:right;font-size:var(--fs-sm)">${state.drawWidth}px</span>
                </div>
              `,
            })}
          </div>
        </section>

        <section class="ink-section">
          <div class="ink-section-head"><h2 class="ink-section-title">자동 보정</h2></div>
          <div class="ink-group">
            ${renderRow({
              label: '떨림 보정',
              control: renderSegmented('drawSmoothing', state.drawSmoothing, [
                { value: 'off', label: '끔' },
                { value: 'light', label: '약' },
                { value: 'strong', label: '강' },
              ]),
            })}
            ${renderRow({
              label: '거의 곧은 선은 곧게',
              sub: '±4° 안의 선을 수평·수직으로 맞춰요',
              control: renderSwitch('drawStraighten', state.drawStraighten, '거의 곧은 선은 곧게'),
            })}
            ${renderRow({
              label: '멈추면 도형으로',
              sub: '0.5초 멈추면 사각형·원·화살표로 다듬어요',
              control: renderSwitch('drawShapeHold', state.drawShapeHold, '멈추면 도형으로'),
            })}
            ${renderRow({
              dep: true,
              disabled: !state.drawShapeHold,
              label: '바꾸기 전에',
              sub: state.drawShapeHold ? '' : '켜면 고를 수 있어요',
              control: renderSegmented('drawShapeApply', state.drawShapeApply, [
                { value: 'suggest', label: '물어보기' },
                { value: 'auto', label: '바로 바꾸기' },
              ]),
            })}
          </div>
        </section>

        <section class="ink-section">
          <div class="ink-section-head"><h2 class="ink-section-title">그리기 동작 · 확대</h2></div>
          <div class="ink-group">
            ${renderRow({
              label: '닫을 때 필기 보관',
              sub: `${restoreKey}로 다시 열면 이어서 써요`,
              control: renderSwitch('drawKeep', state.drawKeep, '닫을 때 필기 보관'),
            })}
            ${renderRow({
              label: 'Esc 키',
              control: renderSegmented('drawEsc', state.drawEsc, [
                { value: 'step', label: '하나씩 닫기' },
                { value: 'exit', label: '바로 나가기' },
              ]),
            })}
            ${renderRow({
              label: '확대 중 오른쪽 클릭',
              sub: '화면 옮기기 · 다시 우클릭·좌클릭으로 쓰기 복귀',
              control: renderSwitch('drawRightClickPan', state.drawRightClickPan, '확대 중 오른쪽 클릭'),
            })}
          </div>
        </section>

        <section class="ink-section">
          <div class="ink-section-head"><h2 class="ink-section-title">칠판</h2></div>
          <div class="ink-group">
            <div class="ink-row-wrap">
              <div class="ink-row-stack">
                <div class="ink-row-stack-top">
                  <span class="ink-row-label">기본 칠판 배경</span>
                  <span class="ink-row-sub">칠판 안에서 W·K 키로 언제든 전환해요</span>
                </div>
                <div class="ink-board-grid">
                  <button type="button" class="ink-board-tile" data-board-bg="white" data-selected="${state.boardBg === 'white'}">
                    <span class="ink-board-thumb" style="background:#FAF9F6;border:1px solid #DDDDD8">
                      <svg width="28" height="12" viewBox="0 0 28 12"><path d="M2 8 C8 2, 16 10, 26 4" fill="none" stroke="${pen.hex}" stroke-width="2" stroke-linecap="round"/></svg>
                    </span>
                    <span>흰 칠판 <kbd class="ink-kbd" style="height:20px;min-width:20px;margin-left:4px">W</kbd></span>
                  </button>
                  <button type="button" class="ink-board-tile" data-board-bg="black" data-selected="${state.boardBg === 'black'}">
                    <span class="ink-board-thumb" style="background:#16171B;border:1px solid rgba(255,255,255,.15)">
                      <svg width="28" height="12" viewBox="0 0 28 12"><path d="M2 8 C8 2, 16 10, 26 4" fill="none" stroke="${pen.hex}" stroke-width="2" stroke-linecap="round"/></svg>
                    </span>
                    <span>검은 칠판 <kbd class="ink-kbd" style="height:20px;min-width:20px;margin-left:4px">K</kbd></span>
                  </button>
                </div>
              </div>
            </div>
            ${renderRow({
              label: '보조 눈금선',
              sub: '수업 필기용 배경 격자 (v1.2 예정)',
              control: renderSegmented('boardGrid', state.boardGrid, [
                { value: 'none', label: '없음' },
                { value: 'grid', label: '모눈' },
                { value: 'lined', label: '줄' },
              ]),
            })}
          </div>
        </section>
      `,
    };
  }

  function renderZoomPage() {
    const cursors = [
      { id: 'brackets', name: '꺾쇠', glyph: '<svg width="24" height="24" viewBox="0 0 24 24" fill="none"><path d="M5 9V5h4M15 5h4v4M5 15v4h4M15 19h4v-4" stroke="var(--ink-accent-icon)" stroke-width="1.8" stroke-linecap="round"/></svg>' },
      { id: 'ring', name: '동그라미', glyph: '<svg width="24" height="24" viewBox="0 0 24 24" fill="none"><circle cx="12" cy="12" r="7" stroke="var(--ink-accent-icon)" stroke-width="1.8"/></svg>' },
      { id: 'drop', name: '점', glyph: '<svg width="24" height="24" viewBox="0 0 24 24" fill="none"><path d="M8 5v12l3.5-3.2 2.2 4.5 1.8-.9-2.2-4.5 4.7-.1z" fill="currentColor"/><circle cx="18" cy="18" r="2.8" fill="var(--ink-accent-icon)"/></svg>' },
      { id: 'pill', name: '배율 표시', glyph: '<span class="ink-mono" style="font-size:10px;font-weight:600;padding:2px 6px;border-radius:999px;background:#111315;color:#FFB340">×1.8</span>' },
      { id: 'pulse', name: '깜빡임', glyph: '<svg width="24" height="24" viewBox="0 0 24 24" fill="none"><circle cx="12" cy="12" r="7" stroke="var(--ink-accent-icon)" stroke-width="1.6" stroke-dasharray="3 2.5"/></svg>' },
    ];
    return {
      title: '화면 확대',
      sub: '',
      html: `
        <section class="ink-section">
          <div class="ink-section-head"><h2 class="ink-section-title">확대 시작 · 이동</h2></div>
          <div class="ink-group">
            ${renderRow({
              label: '처음 확대 배율',
              sub: '확대를 켠 직후 시작할 기본 배율이에요',
              control: `
                <select class="ink-select ink-mono" data-select="zoomScale" aria-label="처음 확대 배율">
                  ${[1.2, 1.5, 1.8, 2, 2.5, 3]
                    .map((s) => `<option value="${s}"${Number(state.zoomScale) === s ? ' selected' : ''}>×${s}</option>`)
                    .join('')}
                </select>
              `,
            })}
            ${renderRow({
              label: '커서 따라가기',
              control: renderSegmented('zoomFollow', state.zoomFollow, [
                { value: 'pointer', label: '마우스 따라' },
                { value: 'smooth', label: '가운데로' },
                { value: 'instant', label: '바로 이동' },
              ]),
            })}
          </div>
        </section>

        <section class="ink-section">
          <div class="ink-section-head"><h2 class="ink-section-title">커서 강조 · 안내</h2></div>
          <div class="ink-group">
            <div class="ink-row-wrap">
              <div class="ink-row-stack">
                <div class="ink-row-stack-top">
                  <span class="ink-row-label">커서 모양</span>
                  <span class="ink-row-sub">확대 화면에서 발표자 커서를 잘 보이게 표시해요</span>
                </div>
                <div class="ink-cursor-gallery" role="radiogroup" aria-label="커서 모양">
                  ${cursors
                    .map(
                      (c) => `
                        <button type="button" role="radio" class="ink-cursor-tile" data-zoom-cursor="${c.id}" aria-checked="${state.zoomCursor === c.id}" data-selected="${state.zoomCursor === c.id}">
                          <span class="ink-cursor-stage">${c.glyph}</span>
                          <span class="ink-cursor-tile-name">${c.name}</span>
                        </button>
                      `,
                    )
                    .join('')}
                </div>
              </div>
            </div>
            ${renderRow({
              label: '위치 지도 보이기',
              sub: '화면 구석에 현재 위치를 작게 띄워요 · 커서가 오면 반대편으로 옮겨요',
              control: renderSwitch('zoomMinimap', state.zoomMinimap, '위치 지도 보이기'),
            })}
          </div>
        </section>

        <section class="ink-section">
          <div class="ink-section-head"><h2 class="ink-section-title">호환성</h2></div>
          <div class="ink-group">
            ${renderRow({
              label: '화상회의에 확대 보이게',
              sub: 'Zoom·Teams 화면 공유에서 확대 화면이 안 보일 때 켜세요',
              control: renderSwitch('zoomShareCompat', state.zoomShareCompat, '화상회의에 확대 보이게'),
            })}
          </div>
        </section>
      `,
    };
  }

  function renderStoragePage() {
    const previewName = renderFilenamePreview();
    return {
      title: '저장·파일',
      sub: '모든 캡처와 녹화가 따르는 기본 저장 규칙을 정해요',
      html: `
        <section class="ink-section">
          <div class="ink-section-head"><h2 class="ink-section-title">저장 위치</h2></div>
          <div class="ink-group">
            ${renderRow({
              label: '기본 저장 폴더',
              sub: state.outFolder,
              subMono: true,
              control: `
                <button type="button" class="ink-btn">열기</button>
                <button type="button" class="ink-btn" data-action="pickOutFolder">바꾸기</button>
              `,
            })}
            ${renderRow({
              label: '날짜별 하위 폴더 정리',
              sub: '오늘 날짜(예: 2026-11-30) 폴더를 자동으로 만들어 정리해요',
              control: renderSwitch('outDateSubfolder', state.outDateSubfolder, '날짜별 하위 폴더 정리'),
            })}
          </div>
        </section>

        <section class="ink-section">
          <div class="ink-section-head"><h2 class="ink-section-title">파일 이름 규칙</h2></div>
          <div class="ink-group">
            <div class="ink-row-wrap">
              <div class="ink-row-stack">
                <div class="ink-row-stack-top">
                  <div class="ink-row-main">
                    <span class="ink-row-label">파일 이름</span>
                    <span class="ink-row-sub ink-mono" style="color:var(--ink-accent-text)">→ ${esc(previewName)}</span>
                  </div>
                  <input type="text" class="ink-input ink-mono" id="ink-template-input" style="width:320px;max-width:100%" value="${esc(state.outTemplate)}" aria-label="파일 이름 규칙">
                </div>
                <div class="ink-row-stack-top" style="justify-content:flex-start;gap:8px;flex-wrap:wrap">
                  <span class="ink-row-sub">누르면 뒤에 붙어요:</span>
                  <div class="ink-chips">
                    <button type="button" class="ink-chip" data-token="_{yyyy}{MM}{dd}">+ 날짜</button>
                    <button type="button" class="ink-chip" data-token="_{HH}{mm}{ss}">+ 시각</button>
                    <button type="button" class="ink-chip" data-token="_{n}">+ 순번</button>
                    <button type="button" class="ink-chip" data-token="_{앱}">+ 앱 이름</button>
                  </div>
                </div>
              </div>
            </div>
          </div>
        </section>

        <section class="ink-section">
          <div class="ink-section-head"><h2 class="ink-section-title">이미지 형식 · 화질</h2></div>
          <div class="ink-group">
            ${renderRow({
              label: '이미지 파일 형식',
              sub: '형식은 파일 저장에만 적용돼요 · 복사는 항상 원본 화질',
              control: renderSegmented('outFormat', state.outFormat, [
                { value: 'png', label: 'PNG · 원본' },
                { value: 'jpg', label: 'JPG · 작은 용량' },
              ]),
            })}
            ${renderRow({
              dep: true,
              disabled: state.outFormat !== 'jpg',
              label: 'JPG 화질',
              sub:
                state.outFormat === 'jpg'
                  ? '창 캡처의 둥근 모서리 바깥은 흰색으로 채워져요'
                  : 'JPG를 고르면 조절할 수 있어요',
              control: renderSegmented('outJpegQuality', state.outJpegQuality, [
                { value: '92', label: '높음 92' },
                { value: '85', label: '보통 85' },
                { value: '75', label: '작게 75' },
              ]),
            })}
            ${
              state.os === 'macos'
                ? renderRow({
                    label: '고해상도 화면 저장 크기',
                    sub: '문서·웹 첨부용으로 크기를 반으로 줄일 수 있어요',
                    control: renderSegmented('outMacScale', state.outMacScale, [
                      { value: '2x', label: '원본 크기 2×' },
                      { value: '1x', label: '표준 크기 1×' },
                    ]),
                  })
                : ''
            }
          </div>
        </section>
      `,
    };
  }

  function renderShortcutsPage() {
    const q = state.shortcutFilter.trim().toLowerCase();
    const list = state.shortcuts.filter(
      (s) => s.scope === state.shortcutScope && (!q || s.label.toLowerCase().includes(q) || s.group.toLowerCase().includes(q)),
    );
    const groups = [...new Set(list.map((s) => s.group))];
    const globalCount = 14;
    const inappCount = 51;

    return {
      title: '단축키',
      sub: '',
      headerRight: `<button type="button" class="ink-btn">${iconSvg('save', 14)}<span>PDF로 받기</span></button>`,
      html: `
        <section class="ink-section">
          <div class="ink-section-head">
            <h2 class="ink-section-title">키보드 환경 점검</h2>
            <span class="ink-status-pill" data-tone="ok"><span class="ink-status-dot" data-tone="ok"></span>모든 키 정상</span>
          </div>
          <div class="ink-group">
            ${renderRow({
              label: state.os === 'macos' ? '기능 키(F1~F3) 작동 확인' : '다른 앱과 단축키 겹침',
              sub:
                state.os === 'macos'
                  ? '표준 기능 키가 꺼져 있거나 외장 키보드를 쓰면 1초 만에 점검해요'
                  : '다른 캡처 도구와 겹치는 키가 없어요',
              control: `<button type="button" class="ink-btn">${state.os === 'macos' ? 'F1 눌러 확인' : '다시 점검'}</button>`,
            })}
          </div>
        </section>

        <section class="ink-section">
          <div class="ink-section-head"><h2 class="ink-section-title">추천 단축키 묶음</h2></div>
          <div class="ink-preset-grid">
            ${[
              { id: 'presentation', name: '발표용 기본', desc: 'F1~F3과 숫자 키로 찍기·그리기·확대를 열어요' },
              { id: 'snipaste', name: '캡처 중심', desc: 'F1으로 찍고 F3로 화면에 바로 고정해요' },
              { id: 'lefthand', name: '한 손으로(왼손)', desc: '오른손은 마우스에 둔 채 왼손만으로 찍어요' },
            ]
              .map(
                (p) => `
                  <button type="button" class="ink-preset-card" data-preset="${p.id}" data-selected="${state.shortcutPreset === p.id}">
                    <span class="ink-preset-top">
                      <span class="ink-preset-name">${p.name}</span>
                      ${state.shortcutPreset === p.id ? '<span class="ink-badge-muted">사용 중</span>' : ''}
                    </span>
                    <span class="ink-preset-desc">${p.desc}</span>
                  </button>
                `,
              )
              .join('')}
          </div>
        </section>

        <section class="ink-section">
          <div class="ink-shortcut-toolbar">
            ${renderSegmented('shortcutScope', state.shortcutScope, [
              { value: 'global', label: `어디서나 ${globalCount}` },
              { value: 'inapp', label: `도구 안에서 ${inappCount}` },
            ])}
            <input type="text" class="ink-input" id="ink-shortcut-filter" style="width:200px" placeholder="단축키 이름 찾기…" value="${esc(state.shortcutFilter)}">
          </div>
          ${groups
            .map((g) => {
              const collapsed = Boolean(state.collapsedShortcutGroups[g]) && !q;
              const items = list.filter((r) => r.group === g);
              return `
                <div class="ink-section" style="margin-top:6px">
                  <div class="ink-section-head">
                    <button type="button" class="ink-group-toggle" data-toggle-group="${esc(g)}" aria-expanded="${!collapsed}">
                      <span class="ink-group-chevron" data-collapsed="${collapsed}" aria-hidden="true"><svg width="14" height="14" viewBox="0 0 16 16" fill="none"><path d="M4.5 6L8 9.5L11.5 6" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"/></svg></span>
                      <h3 class="ink-section-title" style="font-size:var(--fs-base)">${esc(g)}</h3>
                      <span class="ink-badge-muted ink-mono" style="height:20px;padding:0 6px">${items.length}</span>
                    </button>
                    <button type="button" class="ink-section-action">기본값</button>
                  </div>
                  ${
                    collapsed
                      ? ''
                      : `<div class="ink-group">
                    ${items
                      .map((r) => {
                        const isRec = state.shortcutRecordingId === r.id;
                        const keys = state.os === 'macos' ? r.keysMac : r.keysWin;
                        return `
                          <div class="ink-row-wrap">
                            <div class="ink-row" data-has-sub="${isRec}" style="cursor:pointer" data-shortcut-row="${r.id}">
                              <div class="ink-row-main">
                                <div class="ink-row-label-line">
                                  <span class="ink-row-label">${esc(r.label)}</span>
                                  ${r.later ? '<span class="ink-badge-muted" style="height:20px;padding:0 6px;font-size:11px">준비 중</span>' : ''}
                                </div>
                                ${isRec ? '<span class="ink-row-sub" style="color:var(--ink-accent-text)">새 키를 눌러요 · Esc 취소 · Backspace 비우기</span>' : ''}
                              </div>
                              <div class="ink-row-control">${renderKeycaps(keys, isRec)}</div>
                            </div>
                          </div>
                        `;
                      })
                      .join('')}
                  </div>`
                  }
                </div>
              `;
            })
            .join('')}
        </section>
      `,
    };
  }

  function renderGeneralPage() {
    return {
      title: '일반',
      sub: '',
      html: `
        <section class="ink-section">
          <div class="ink-section-head">
            <h2 class="ink-section-title">상태 요약</h2>
            <span class="ink-status-pill" data-tone="ok"><span class="ink-status-dot" data-tone="ok"></span>모든 항목이 준비됐어요</span>
          </div>
          <div class="ink-group">
            ${
              state.os === 'macos'
                ? renderRow({ label: '화면 기록 · 손쉬운 사용 · 마이크 권한', sub: '모두 허용됨 · 찍기·창 찾기·녹음을 바로 쓸 수 있어요', control: '<button type="button" class="ink-btn">시스템 설정</button>' })
                : renderRow({ label: '단축키 · 권한 상태', sub: '겹침 없음 · 모든 단축키가 준비됐어요', control: '<button type="button" class="ink-btn" data-nav-jump="shortcuts">단축키에서 보기</button>' })
            }
          </div>
        </section>

        <section class="ink-section">
          <div class="ink-section-head"><h2 class="ink-section-title">모양 · 글자</h2></div>
          <div class="ink-group">
            <div class="ink-row-wrap">
              <div class="ink-row-stack">
                <span class="ink-row-label">테마</span>
                <div class="ink-theme-grid" role="radiogroup" aria-label="테마">
                  <button type="button" class="ink-theme-card" data-theme-pick="system" data-selected="${state.themeChoice === 'system'}">
                    <span class="ink-theme-mini">
                      <span style="flex:1;background:#F4F4F1;display:flex;padding:6px;gap:4px"><span style="width:14px;background:#EAEAE6;border-radius:3px"></span><span style="flex:1;background:#FFFFFF;border-radius:3px;padding:5px;display:flex;flex-direction:column;gap:4px"><span style="height:4px;width:60%;background:#DDDDD8;border-radius:2px"></span><span style="height:4px;width:40%;background:#EDEDEA;border-radius:2px"></span></span></span>
                      <span style="flex:1;background:#1C1D21;display:flex;padding:6px;gap:4px"><span style="width:14px;background:#16171A;border-radius:3px"></span><span style="flex:1;background:#26272C;border-radius:3px;padding:5px;display:flex;flex-direction:column;gap:4px"><span style="height:4px;width:60%;background:#3F424D;border-radius:2px"></span><span style="height:4px;width:40%;background:#31333B;border-radius:2px"></span></span></span>
                    </span>
                    <span class="ink-theme-label">기기 설정</span>
                  </button>
                  <button type="button" class="ink-theme-card" data-theme-pick="light" data-selected="${state.themeChoice === 'light'}">
                    <span class="ink-theme-mini" style="background:#F4F4F1;padding:6px;gap:5px">
                      <span style="width:28px;background:#EAEAE6;border-radius:4px;padding:5px;display:flex;flex-direction:column;gap:4px"><span style="height:4px;background:#FFFFFF;border-radius:2px"></span><span style="height:4px;width:70%;background:#D5D5CF;border-radius:2px"></span></span>
                      <span style="flex:1;background:#FFFFFF;border-radius:4px;border:1px solid #DDDDD8;padding:6px;display:flex;flex-direction:column;gap:5px"><span style="height:5px;width:46%;background:#CFCFC9;border-radius:2px"></span><span style="height:5px;width:72%;background:#EDEDEA;border-radius:2px"></span><span style="height:5px;width:58%;background:#EDEDEA;border-radius:2px"></span></span>
                    </span>
                    <span class="ink-theme-label">밝게</span>
                  </button>
                  <button type="button" class="ink-theme-card" data-theme-pick="dark" data-selected="${state.themeChoice === 'dark'}">
                    <span class="ink-theme-mini" style="background:#1C1D21;padding:6px;gap:5px">
                      <span style="width:28px;background:#16171A;border-radius:4px;padding:5px;display:flex;flex-direction:column;gap:4px"><span style="height:4px;background:#2C2E35;border-radius:2px"></span><span style="height:4px;width:70%;background:#24252A;border-radius:2px"></span></span>
                      <span style="flex:1;background:#26272C;border-radius:4px;border:1px solid rgba(255,255,255,.08);padding:6px;display:flex;flex-direction:column;gap:5px"><span style="height:5px;width:46%;background:#434652;border-radius:2px"></span><span style="height:5px;width:72%;background:#31333B;border-radius:2px"></span><span style="height:5px;width:58%;background:#31333B;border-radius:2px"></span></span>
                    </span>
                    <span class="ink-theme-label">어둡게</span>
                  </button>
                </div>
              </div>
            </div>
            ${renderRow({
              label: '글자 크기',
              sub: '설정창 글자와 버튼 크기를 한 단계 키워서 봐요',
              control: renderSegmented('fontSize', state.fontSize, [
                { value: 'normal', label: '보통' },
                { value: 'large', label: '크게' },
              ]),
            })}
            ${renderRow({
              label: '언어',
              control: renderSegmented('lang', state.lang, [
                { value: 'ko', label: '한국어' },
                { value: 'en', label: 'English' },
              ]),
            })}
          </div>
        </section>

        <section class="ink-section">
          <div class="ink-section-head"><h2 class="ink-section-title">시작${state.os === 'windows' ? ' · 창' : ''}</h2></div>
          <div class="ink-group">
            ${renderRow({
              label: '로그인하면 실행',
              sub: state.os === 'macos' ? '메뉴 막대에 조용히 켜져요' : '작업 표시줄에 조용히 켜져요',
              control: renderSwitch('autostart', state.autostart, '로그인하면 실행'),
            })}
            ${
              state.os === 'windows'
                ? renderRow({
                    label: '고정한 창 테두리',
                    sub: '창을 맨 위에 고정했을 때 둘레 두께(px)예요',
                    control: renderSegmented('topmostBorder', state.topmostBorder, [
                      { value: 0, label: '끔' },
                      { value: 2, label: '2' },
                      { value: 4, label: '4' },
                      { value: 6, label: '6' },
                    ]),
                  })
                : ''
            }
          </div>
        </section>

        <section class="ink-section">
          <div class="ink-section-head"><h2 class="ink-section-title">데이터</h2></div>
          <div class="ink-group">
            ${renderRow({
              label: '설정 위치',
              sub: state.os === 'macos' ? '~/Library/Application Support/Shookshok/settings.json' : '%APPDATA%\\Shookshok\\settings.json',
              subMono: true,
              control: '<button type="button" class="ink-btn">열기</button>',
            })}
            ${renderRow({
              label: '설정 옮기기',
              control: '<button type="button" class="ink-btn">내보내기</button><button type="button" class="ink-btn">가져오기</button>',
            })}
            ${renderRow({
              label: '로그 · 진단 파일 만들기',
              sub: '7일 보관 · 창 제목과 화면 그림은 넣지 않아요',
              control: '<button type="button" class="ink-btn">로그 폴더</button><button type="button" class="ink-btn">진단 파일 만들기</button>',
            })}
            ${renderRow({
              label: '모든 설정 초기화',
              danger: true,
              sub: '바꾼 단축키와 설정이 기본값으로 돌아가요',
              control: '<button type="button" class="ink-btn ink-btn-danger">모두 초기화</button>',
            })}
          </div>
        </section>
      `,
    };
  }

  function renderGuidePage() {
    const guides = [
      { id: 'capture', icon: 'region', title: '화면 찍기 3종', keys: ['F1'], desc: '영역·창·전체 화면을 빠르고 정확하게 찍어요', steps: ['F1을 누른 뒤 마우스를 움직이면 버튼·표·창을 알아서 찾아요.', '마우스 휠을 굴려 작은 칸에서 큰 창까지 범위를 조절해요.', '클릭으로 확정하거나 드래그해 원하는 크기만 골라요.'] },
      { id: 'markup', icon: 'pin', title: '찍은 뒤 표시·고정·복사', keys: ['⌥', '⇧', 'V'], desc: '도형·모자이크로 표시하고 화면에 붙이거나 바로 복사해요', steps: ['범위를 확정한 뒤 아래 도구 막대에서 사각형·화살표·글자·모자이크를 골라요.', 'Enter를 누르면 바로 복사돼 문서나 메신저에 붙여 넣을 수 있어요.'] },
      { id: 'draw', icon: 'draw', title: '화면에 그리기', keys: ['⌥', '1'], desc: '움직이던 화면을 멈추고 펜·형광펜·도형으로 설명해요', steps: ['그리기 키를 누르면 지금 화면이 그대로 멈춰 도화지가 돼요.', '선을 긋고 0.5초 멈추면 사각형·원·화살표로 깔끔하게 다듬어 줘요.'] },
      { id: 'board', icon: 'board', title: '칠판 쓰기', keys: ['⌥', '3'], desc: '깨끗한 흰 칠판·검은 칠판을 열어 필기해요', steps: ['W 키는 흰 칠판, K 키는 검은 칠판으로 즉시 바뀌어요.', '필요한 판서는 복사하거나 이미지로 바로 저장해요.'] },
      { id: 'zoom', icon: 'zoom', title: '화면 확대', keys: ['⌥', '2'], desc: '화면이 움직이는 그대로 커서 주변을 부드럽게 확대해요', steps: ['확대한 상태에서도 아래 앱을 그대로 클릭하고 스크롤할 수 있어요.', '설명이 필요할 땐 그리기 키를 눌러 그 배율 그대로 멈춰 써요.'] },
      { id: 'record', icon: 'record', title: '화면 녹화', keys: ['F3'], desc: '원하는 영역이나 창만 골라 부드럽게 영상으로 남기세요', steps: ['F3을 누른 뒤 녹화할 영역·창·모니터를 골라요.', '같은 키나 상단 알약의 [중지]를 누르면 영상이 저장돼요.'] },
      { id: 'shortcuts', icon: 'shortcuts', title: '단축키 다루기', keys: ['⇧', '/'], desc: '누구나 편한 키로 바꾸고 ? 키로 언제든 확인해요', steps: ['작업 중 ? 키를 누르면 지금 쓸 수 있는 키만 한 장에 떠요.', '단축키 메뉴에서 줄을 눌러 원하는 키로 바로 바꿀 수 있어요.'] },
      { id: 'troubleshoot', icon: 'warning', title: '문제 해결', keys: [], desc: '권한·단축키 겹침·확대 문제를 빠르게 점검해요', steps: ['권한이 꺼졌거나 다른 앱과 단축키가 겹치면 단축키·일반 메뉴에서 한눈에 보여줘요.'] },
    ];
    const active = guides.find((g) => g.id === state.openGuideId) || guides[0];
    return {
      title: '사용 가이드',
      sub: '기능 카드를 누르면 아래에 순서와 팁이 펼쳐져요',
      html: `
        <section class="ink-section">
          <div class="ink-group">
            ${renderRow({
              label: '첫 실행 안내',
              sub: '처음 실행할 때 보던 기능 소개 카드를 다시 봐요',
              control: '<button type="button" class="ink-btn">다시 보기</button>',
            })}
          </div>
        </section>

        <section class="ink-section">
          <div class="ink-guide-grid">
            ${guides
              .map(
                (g) => `
                  <button type="button" class="ink-guide-card" data-guide-id="${g.id}" data-open="${state.openGuideId === g.id}">
                    <span class="ink-guide-card-top">
                      <span style="display:inline-flex;align-items:center;gap:8px;color:var(--ink-text-2)">
                        ${iconSvg(g.icon, 18, { accent: false })}
                      </span>
                      ${g.keys.length ? renderKeycaps(g.keys, false) : '<span class="ink-badge-muted">점검</span>'}
                    </span>
                    <h3 class="ink-guide-title">${g.title}</h3>
                    <p class="ink-guide-desc">${g.desc}</p>
                  </button>
                `,
              )
              .join('')}
          </div>
        </section>

        <section class="ink-section">
          <div class="ink-guide-detail">
            <div class="ink-section-head">
              <h2 class="ink-section-title">${esc(active.title)} — 이렇게 쓰세요</h2>
              ${active.keys.length ? renderKeycaps(active.keys, false) : ''}
            </div>
            ${active.steps.map((st, idx) => `<div class="ink-row-sub" style="color:var(--ink-text-2)">${idx + 1}. ${esc(st)}</div>`).join('')}
          </div>
        </section>
      `,
    };
  }

  function renderAboutPage() {
    return {
      title: '앱 정보',
      sub: '',
      html: `
        <section class="ink-section">
          <div class="ink-about-hero">
            <div class="ink-about-hero-left">
              <img class="ink-about-icon" src="../../brand/official/Shookshok-icon-256.png" alt="슉쇽 아이콘">
              <div>
                <h2 class="ink-about-title">슉쇽 · ShookShok <span class="ink-mono" style="font-size:var(--fs-sm);color:var(--ink-sub);font-weight:500">v1.0.0</span></h2>
                <p class="ink-about-sub">찍고, 그리고, 확대하는 화면 도구</p>
              </div>
            </div>
            <span class="ink-credit">
              <span>© 2026</span>
              <img src="../../../packages/ink-ui/src/lib/icons/chaltteok@2x.webp" alt="">
              <span>찰떡쌤 · MIT License</span>
            </span>
          </div>
        </section>

        <section class="ink-section">
          <div class="ink-section-head"><h2 class="ink-section-title">업데이트</h2></div>
          <div class="ink-group">
            ${renderRow({
              label: '자동으로 새 판 확인',
              sub: '하루에 한 번 새 버전이 있는지 조용히 확인해요',
              control: renderSwitch('autoUpdate', state.autoUpdate, '자동으로 새 판 확인'),
            })}
            ${renderRow({
              label: '현재 버전',
              sub: state.updateMsg || 'v1.0.0 · 최신 버전을 쓰고 있어요',
              subMono: !state.updateMsg,
              control: '<button type="button" class="ink-btn" data-action="checkUpdate">지금 확인</button>',
            })}
          </div>
        </section>

        <section class="ink-section">
          <div class="ink-section-head"><h2 class="ink-section-title">개인정보 · 로컬 보관 원칙</h2></div>
          <div class="ink-group">
            ${renderRow({
              label: '외부 전송 없음',
              sub: '설정과 캡처 기록은 이 컴퓨터에만 두고, 저장 파일에 창 제목·메타데이터를 남기지 않아요',
            })}
          </div>
        </section>

        <section class="ink-section">
          <div class="ink-section-head"><h2 class="ink-section-title">오픈소스 · 글꼴 고지</h2></div>
          <div class="ink-group">
            ${renderRow({ label: '글꼴', sub: 'Freesentation · Paperlogy · IBM Plex Mono (SIL OFL 1.1)' })}
            ${renderRow({ label: '아이콘 · 라이브러리', sub: '슉쇽 맞춤 세트 · Svelte · bits-ui · Tauri · pdf-lib (MIT)' })}
          </div>
        </section>
      `,
    };
  }

  const RENDERERS = {
    capture: renderCapturePage,
    recording: renderRecordingPage,
    draw: renderDrawPage,
    zoom: renderZoomPage,
    storage: renderStoragePage,
    shortcuts: renderShortcutsPage,
    general: renderGeneralPage,
    guide: renderGuidePage,
    about: renderAboutPage,
  };

  function applyRootAttrs() {
    document.documentElement.setAttribute('data-theme', state.theme);
    document.documentElement.setAttribute('data-font-size', state.fontSize);
    document.body.classList.toggle('is-capture-mode', CAPTURE_MODE);
  }

  function renderApp(container, activeId, mode) {
    applyRootAttrs();
    const isAllInOne = mode === 'all';
    const page = (RENDERERS[activeId] || RENDERERS.capture)();

    const navItemHtml = (m) => {
      const on = m.id === activeId;
      const iconHtml = iconSvg(m.icon, 16, { accent: on });
      if (isAllInOne) {
        return `<button type="button" class="ink-nav-item" data-nav-id="${m.id}" data-active="${on}">${iconHtml}<span class="ink-nav-label">${m.label}</span></button>`;
      }
      return `<a class="ink-nav-item" href="./${m.file}" data-active="${on}">${iconHtml}<span class="ink-nav-label">${m.label}</span></a>`;
    };

    const featureMenus = MENUS.filter((m) => m.group === 'feature');
    const commonMenus = MENUS.filter((m) => m.group === 'common');
    const footerMenus = MENUS.filter((m) => m.group === 'footer');

    const q = state.searchQuery.trim().toLowerCase();
    const searchResults = q
      ? SEARCH_INDEX.filter((item) => item.title.toLowerCase().includes(q) || item.path.toLowerCase().includes(q))
      : SEARCH_INDEX.slice(0, 8);

    const winW = urlParams.get('winW');
    const winH = urlParams.get('winH');
    const winStyle = winW || winH ? `style="${winW ? `width:${Number(winW)}px;` : ''}${winH ? `height:${Number(winH)}px;` : ''}"` : '';

    container.innerHTML = `
      <div class="ink-stage">
        <div class="ink-proto-bar">
          <div class="ink-proto-left">
            <strong style="color:var(--ink-text)">슉쇽 설정창 v4 시안</strong>
            <span>·</span>
            <span>현재 메뉴: <strong style="color:var(--ink-text)">${esc(page.title)}</strong></span>
            ${isAllInOne ? '' : '<span>·</span><a href="./00-all-in-one.html" style="color:var(--ink-accent-text);text-decoration:none;font-weight:500">전체 통합 시안 보기</a>'}
          </div>
          <div class="ink-proto-right">
            <button type="button" class="ink-proto-pill" data-proto="theme" data-active="${state.theme === 'dark'}">${state.theme === 'dark' ? '다크 모드' : '라이트 모드'}</button>
            <button type="button" class="ink-proto-pill" data-proto="fontSize" data-active="${state.fontSize === 'large'}">글자: ${state.fontSize === 'large' ? '크게' : '보통'}</button>
            <button type="button" class="ink-proto-pill" data-proto="os">${state.os === 'macos' ? 'macOS 기준' : 'Windows 기준'}</button>
          </div>
        </div>

        <div class="ink-settings-win" role="dialog" aria-label="슉쇽 설정" ${winStyle}>
          <nav class="ink-sidebar" aria-label="설정 메뉴">
            <div class="ink-brand">
              <img class="ink-brand-icon" src="../../brand/official/Shookshok-icon-256.png" alt="">
              <div class="ink-brand-meta">
                <p class="ink-brand-name">슉쇽</p>
                <p class="ink-brand-ver ink-mono">1.0.0</p>
              </div>
            </div>

            <button type="button" class="ink-search-btn" data-action="openSearch">
              <span class="ink-search-btn-left">
                <span class="ink-search-icon-only" style="display:inline-flex">${iconSvg('search', 14, { accent: false })}</span>
                <span>설정 찾기…</span>
              </span>
              <span class="ink-search-kbd ink-mono">${state.os === 'macos' ? '⌘K' : 'Ctrl+K'}</span>
            </button>

            <div class="ink-nav-scroll">
              <div class="ink-nav-group">
                <p class="ink-nav-group-label">기능</p>
                ${featureMenus.map(navItemHtml).join('')}
              </div>
              <div class="ink-nav-group">
                <p class="ink-nav-group-label">공통</p>
                ${commonMenus.map(navItemHtml).join('')}
              </div>
            </div>

            <div class="ink-nav-footer">
              ${footerMenus.map(navItemHtml).join('')}
            </div>
          </nav>

          <main class="ink-main">
            <div class="ink-win-controls">
              <button type="button" class="ink-win-btn" aria-label="최소화">${iconSvg('window-minimize', 15, { accent: false })}</button>
              <button type="button" class="ink-win-btn" aria-label="창 크게">${iconSvg('window-maximize', 15, { accent: false })}</button>
              <button type="button" class="ink-win-btn" aria-label="닫기">${iconSvg('close', 15, { accent: false })}</button>
            </div>

            <header class="ink-page-head">
              <div class="ink-page-head-text">
                <h1 class="ink-page-title">${esc(page.title)}</h1>
                ${page.sub ? `<p class="ink-page-sub">${esc(page.sub)}</p>` : ''}
              </div>
              ${page.headerRight || ''}
            </header>

            <div class="ink-page-body">
              <div class="ink-page-inner">${page.html}</div>
            </div>
          </main>

          <div class="ink-search-overlay" ${state.searchOpen ? '' : 'hidden'} data-action="closeSearchBackdrop">
            <div class="ink-search-modal" role="dialog" aria-label="설정 찾기">
              <div class="ink-search-modal-head">
                ${iconSvg('search', 16, { accent: false })}
                <input type="text" class="ink-search-modal-input" id="ink-modal-search-input" placeholder="설정 이름이나 기능을 입력하세요…" value="${esc(state.searchQuery)}">
                <kbd class="ink-kbd">Esc</kbd>
              </div>
              <div class="ink-search-modal-list">
                ${searchResults
                  .map(
                    (r) => `
                      <button type="button" class="ink-search-result" data-search-jump="${r.menu}">
                        <div>
                          <div style="font-size:var(--fs-base);font-weight:500">${esc(r.title)}</div>
                          <div class="ink-search-result-path">${esc(r.path)}</div>
                        </div>
                        ${r.keys.length ? renderKeycaps(r.keys, false) : ''}
                      </button>
                    `,
                  )
                  .join('')}
              </div>
            </div>
          </div>
        </div>
      </div>
    `;

    bindEvents(container, activeId, mode);
  }

  function bindEvents(container, activeId, mode) {
    const rerender = (nextId) => renderApp(container, nextId || activeId, mode);

    container.querySelectorAll('[data-proto]').forEach((btn) => {
      btn.addEventListener('click', () => {
        const k = btn.getAttribute('data-proto');
        if (k === 'theme') {
          state.theme = state.theme === 'dark' ? 'light' : 'dark';
          state.themeChoice = state.theme;
        } else if (k === 'fontSize') {
          state.fontSize = state.fontSize === 'large' ? 'normal' : 'large';
        } else if (k === 'os') {
          state.os = state.os === 'macos' ? 'windows' : 'macos';
        }
        rerender();
      });
    });

    container.querySelectorAll('[data-nav-id]').forEach((btn) => {
      btn.addEventListener('click', () => {
        rerender(btn.getAttribute('data-nav-id'));
      });
    });

    container.querySelectorAll('[data-nav-jump]').forEach((btn) => {
      btn.addEventListener('click', () => {
        const target = btn.getAttribute('data-nav-jump');
        if (mode === 'all') {
          rerender(target);
        } else {
          const found = MENUS.find((m) => m.id === target);
          if (found) window.location.href = `./${found.file}`;
        }
      });
    });

    container.querySelectorAll('[data-switch]').forEach((btn) => {
      btn.addEventListener('click', () => {
        const key = btn.getAttribute('data-switch');
        state[key] = !state[key];
        rerender();
      });
    });

    container.querySelectorAll('[data-seg]').forEach((btn) => {
      btn.addEventListener('click', () => {
        const key = btn.getAttribute('data-seg');
        const val = btn.getAttribute('data-val');
        state[key] = key === 'captureDelay' || key === 'recFps' || key === 'topmostBorder' ? Number(val) : val;
        rerender();
      });
    });

    container.querySelectorAll('[data-select]').forEach((sel) => {
      sel.addEventListener('change', () => {
        const key = sel.getAttribute('data-select');
        state[key] = key === 'captureHistory' || key === 'zoomScale' ? Number(sel.value) : sel.value;
        rerender();
      });
    });

    container.querySelectorAll('[data-pen]').forEach((btn) => {
      btn.addEventListener('click', () => {
        state.drawColor = btn.getAttribute('data-pen');
        rerender();
      });
    });

    const widthRange = container.querySelector('[data-range="drawWidth"]');
    if (widthRange) {
      widthRange.addEventListener('input', (e) => {
        state.drawWidth = Number(e.target.value);
        rerender();
      });
    }

    container.querySelectorAll('[data-board-bg]').forEach((btn) => {
      btn.addEventListener('click', () => {
        state.boardBg = btn.getAttribute('data-board-bg');
        rerender();
      });
    });

    container.querySelectorAll('[data-zoom-cursor]').forEach((btn) => {
      btn.addEventListener('click', () => {
        state.zoomCursor = btn.getAttribute('data-zoom-cursor');
        rerender();
      });
    });

    container.querySelectorAll('[data-theme-pick]').forEach((btn) => {
      btn.addEventListener('click', () => {
        const pick = btn.getAttribute('data-theme-pick');
        state.themeChoice = pick;
        state.theme = pick === 'dark' ? 'dark' : 'light';
        rerender();
      });
    });

    container.querySelectorAll('[data-preset]').forEach((btn) => {
      btn.addEventListener('click', () => {
        state.shortcutPreset = btn.getAttribute('data-preset');
        rerender();
      });
    });

    container.querySelectorAll('[data-shortcut-row]').forEach((row) => {
      row.addEventListener('click', () => {
        const id = row.getAttribute('data-shortcut-row');
        state.shortcutRecordingId = state.shortcutRecordingId === id ? null : id;
        rerender();
      });
    });

    container.querySelectorAll('[data-toggle-group]').forEach((btn) => {
      btn.addEventListener('click', () => {
        const g = btn.getAttribute('data-toggle-group');
        state.collapsedShortcutGroups[g] = !state.collapsedShortcutGroups[g];
        rerender();
      });
    });

    container.querySelectorAll('[data-guide-id]').forEach((btn) => {
      btn.addEventListener('click', () => {
        state.openGuideId = btn.getAttribute('data-guide-id');
        rerender();
      });
    });

    container.querySelectorAll('[data-remove-app]').forEach((btn) => {
      btn.addEventListener('click', () => {
        const name = btn.getAttribute('data-remove-app');
        state.excludedApps = state.excludedApps.filter((a) => a.name !== name);
        rerender();
      });
    });

    container.querySelectorAll('[data-token]').forEach((btn) => {
      btn.addEventListener('click', () => {
        state.outTemplate += btn.getAttribute('data-token');
        rerender();
      });
    });

    const tplInput = container.querySelector('#ink-template-input');
    if (tplInput) {
      tplInput.addEventListener('input', (e) => {
        state.outTemplate = e.target.value;
        const prev = container.querySelector('.ink-row-stack-top .ink-row-sub');
        if (prev) prev.textContent = `→ ${renderFilenamePreview()}`;
      });
    }

    const filterInput = container.querySelector('#ink-shortcut-filter');
    if (filterInput) {
      filterInput.addEventListener('input', (e) => {
        state.shortcutFilter = e.target.value;
        rerender();
        const next = container.querySelector('#ink-shortcut-filter');
        if (next) {
          next.focus();
          next.setSelectionRange(next.value.length, next.value.length);
        }
      });
    }

    container.querySelectorAll('[data-action]').forEach((btn) => {
      btn.addEventListener('click', (e) => {
        const act = btn.getAttribute('data-action');
        if (act === 'startAddApp') {
          state.addingApp = true;
          rerender();
          container.querySelector('#ink-add-app-input')?.focus();
        } else if (act === 'checkUpdate') {
          state.updateMsg = 'v1.0.0 · 최신 버전을 쓰고 있어요 (방금 확인)';
          rerender();
        } else if (act === 'openSearch') {
          state.searchOpen = true;
          rerender();
          container.querySelector('#ink-modal-search-input')?.focus();
        } else if (act === 'closeSearchBackdrop' && e.target === btn) {
          state.searchOpen = false;
          rerender();
        }
      });
    });

    const addInput = container.querySelector('#ink-add-app-input');
    if (addInput) {
      addInput.addEventListener('keydown', (e) => {
        if (e.key === 'Enter' && addInput.value.trim()) {
          state.excludedApps.push({ name: addInput.value.trim(), auto: false });
          state.addingApp = false;
          rerender();
        } else if (e.key === 'Escape') {
          state.addingApp = false;
          rerender();
        }
      });
    }

    const searchInput = container.querySelector('#ink-modal-search-input');
    if (searchInput) {
      searchInput.addEventListener('input', (e) => {
        state.searchQuery = e.target.value;
        rerender();
        const el = container.querySelector('#ink-modal-search-input');
        if (el) {
          el.focus();
          el.setSelectionRange(el.value.length, el.value.length);
        }
      });
    }

    container.querySelectorAll('[data-search-jump]').forEach((btn) => {
      btn.addEventListener('click', () => {
        const target = btn.getAttribute('data-search-jump');
        state.searchOpen = false;
        if (mode === 'all') {
          rerender(target);
        } else {
          const found = MENUS.find((m) => m.id === target);
          if (found) window.location.href = `./${found.file}`;
        }
      });
    });
  }

  window.ShookshokSettingsV4 = {
    mount(opts) {
      const root = document.getElementById('app');
      const initial = urlParams.get('tab') || opts.active || 'capture';
      const mode = opts.mode || 'single';
      renderApp(root, initial, mode);
      window.addEventListener('keydown', (e) => {
        if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === 'k') {
          e.preventDefault();
          state.searchOpen = !state.searchOpen;
          renderApp(root, initial, mode);
          if (state.searchOpen) document.getElementById('ink-modal-search-input')?.focus();
        } else if (e.key === 'Escape' && state.searchOpen) {
          state.searchOpen = false;
          renderApp(root, initial, mode);
        }
      });
    },
  };
})();
