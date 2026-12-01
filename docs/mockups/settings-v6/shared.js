/* 슉쇽(ShookShok) 설정창 v6 — Studio Craft 계획 시안 렌더러 (9개 전 탭 · Lucide 정밀 아이콘 · 100% 함/음체) */
(function () {
  const ICONS = {
    // 슉쇽 커스텀 모드 6종 (24×24 격자, 주황 한 방울 포함)
    region: [
      { tag: 'path', d: 'M4 8.5V6a2 2 0 0 1 2-2h2.5M15.5 4H18a2 2 0 0 1 2 2v2.5M20 15.5V18a2 2 0 0 1-2 2h-2.5M8.5 20H6a2 2 0 0 1-2-2v-2.5' },
      { tag: 'path', d: 'M12 9.25v5.5M9.25 12h5.5' },
      { tag: 'circle', cx: 12, cy: 12, r: 1.35, role: 'accent' },
    ],
    record: [
      { tag: 'circle', cx: 12, cy: 12, r: 8 },
      { tag: 'circle', cx: 12, cy: 12, r: 3.4, role: 'danger' },
    ],
    draw: [
      { tag: 'path', d: 'M15 4.2l4.8 4.8L10 18.8H5.2V14z' },
      { tag: 'path', d: 'M13 6.2l4.8 4.8' },
      { tag: 'path', d: 'M4.5 21c2.4 0 3.6-1.4 6-1.4s3.4 1.4 5.5 1.4c1.5 0 2.5-.5 3.5-1.2' },
    ],
    zoom: [
      { tag: 'circle', cx: 10.5, cy: 10.5, r: 6.5 },
      { tag: 'path', d: 'M15.5 15.5L20 20' },
      { tag: 'path', d: 'M10.5 8v5M8 10.5h5' },
    ],
    pin: [
      { tag: 'path', d: 'M12 17v5' },
      { tag: 'path', d: 'M9 10.76a2 2 0 0 1-1.11 1.79l-1.78.9A2 2 0 0 0 5 15.24V16a1 1 0 0 0 1 1h12a1 1 0 0 0 1-1v-.76a2 2 0 0 0-1.11-1.79l-1.78-.9A2 2 0 0 1 15 10.76V7a1 1 0 0 1 1-1 2 2 0 0 0 0-4H8a2 2 0 0 0 0 4 1 1 0 0 1 1 1z' },
    ],
    timer: [
      { tag: 'path', d: 'M9.5 3.5h5M12 3.5v2.2' },
      { tag: 'circle', cx: 12, cy: 13.5, r: 7.2 },
      { tag: 'path', d: 'M12 13.5V9.5M12 13.5l2.8 1.6' },
    ],
    folder: [
      { tag: 'path', d: 'M3.5 7.5a2 2 0 0 1 2-2h4l2 2h7a2 2 0 0 1 2 2v7.5a2 2 0 0 1-2 2h-13a2 2 0 0 1-2-2z' },
    ],
    shortcuts: [
      { tag: 'rect', x: 2.75, y: 6, width: 18.5, height: 12, rx: 2.2 },
      { tag: 'circle', cx: 6.5, cy: 10, r: 0.85, role: 'fill' },
      { tag: 'circle', cx: 10.1, cy: 10, r: 0.85, role: 'fill' },
      { tag: 'circle', cx: 13.9, cy: 10, r: 0.85, role: 'fill' },
      { tag: 'circle', cx: 17.5, cy: 10, r: 0.85, role: 'fill' },
      { tag: 'path', d: 'M7.5 14.2h9' },
    ],
    settings: [
      { tag: 'path', d: 'M4 7.5h8.5M16.5 7.5H20M4 16.5h3.5M11.5 16.5H20' },
      { tag: 'circle', cx: 14.5, cy: 7.5, r: 2 },
      { tag: 'circle', cx: 9.5, cy: 16.5, r: 2 },
    ],
    'help-circle': [
      { tag: 'circle', cx: 12, cy: 12, r: 8.5 },
      { tag: 'path', d: 'M9.6 9.5a2.4 2.4 0 0 1 4.6.8c0 1.5-2.2 1.9-2.2 3.3' },
      { tag: 'circle', cx: 12, cy: 16.6, r: 0.9, role: 'fill' },
    ],
    info: [
      { tag: 'circle', cx: 12, cy: 12, r: 8.5 },
      { tag: 'path', d: 'M12 11.2v4.8' },
      { tag: 'circle', cx: 12, cy: 8.2, r: 0.9, role: 'fill' },
    ],

    // Lucide 정밀 섹션/UI 아이콘 (MIT · 24×24 격자)
    image: [
      { tag: 'rect', x: 3, y: 3, width: 18, height: 18, rx: 2 },
      { tag: 'circle', cx: 9, cy: 9, r: 2 },
      { tag: 'path', d: 'm21 15-3.086-3.086a2 2 0 0 0-2.828 0L6 21' },
    ],
    zap: [
      { tag: 'path', d: 'M4 14a1 1 0 0 1-.78-1.63l9.9-10.2a.5.5 0 0 1 .86.46l-1.92 6.02A1 1 0 0 0 13 10h7a1 1 0 0 1 .78 1.63l-9.9 10.2a.5.5 0 0 1-.86-.46l1.92-6.02A1 1 0 0 0 11 14z' },
    ],
    'scan-search': [
      { tag: 'path', d: 'M3 7V5a2 2 0 0 1 2-2h2M17 3h2a2 2 0 0 1 2 2v2M21 17v2a2 2 0 0 1-2 2h-2M7 21H5a2 2 0 0 1-2-2v-2' },
      { tag: 'circle', cx: 12, cy: 12, r: 3 },
      { tag: 'path', d: 'm16 16-1.9-1.9' },
    ],
    film: [
      { tag: 'rect', x: 2, y: 2, width: 20, height: 20, rx: 2.18 },
      { tag: 'path', d: 'M7 2v20M17 2v20M2 12h20M2 7h5M2 17h5M17 17h5M17 7h5' },
    ],
    mic: [
      { tag: 'path', d: 'M12 2a3 3 0 0 0-3 3v7a3 3 0 0 0 6 0V5a3 3 0 0 0-3-3Z' },
      { tag: 'path', d: 'M19 10v2a7 7 0 0 1-14 0v-2M12 19v3' },
    ],
    'pen-tool': [
      { tag: 'path', d: 'M15.707 21.293a1 1 0 0 1-1.414 0l-1.586-1.586a1 1 0 0 1 0-1.414l5.586-5.586a1 1 0 0 1 1.414 0l1.586 1.586a1 1 0 0 1 0 1.414z' },
      { tag: 'path', d: 'm18 13-1.375-6.874a1 1 0 0 0-.746-.776L3.235 2.028a1 1 0 0 0-1.207 1.207L5.35 15.879a1 1 0 0 0 .776.746L13 18' },
      { tag: 'path', d: 'm2.3 2.3 7.286 7.286' },
      { tag: 'circle', cx: 11, cy: 11, r: 2 },
    ],
    'sliders-horizontal': [
      { tag: 'path', d: 'M21 4h-7M10 4H3M21 12h-9M8 12H3M21 20h-5M12 20H3M14 2v4M8 10v4M16 18v4' },
    ],
    presentation: [
      { tag: 'path', d: 'M2 3h20M21 3v11a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V3M7 21l5-5 5 5' },
    ],
    'zoom-in': [
      { tag: 'circle', cx: 11, cy: 11, r: 8 },
      { tag: 'path', d: 'm21 21-4.35-4.35M11 8v6M8 11h6' },
    ],
    'mouse-pointer-2': [
      { tag: 'path', d: 'M4.037 4.688a.495.495 0 0 1 .651-.651l16 6.5a.5.5 0 0 1-.063.947l-6.124 1.58a2 2 0 0 0-1.438 1.435l-1.579 6.126a.5.5 0 0 1-.947.063z' },
    ],
    compass: [
      { tag: 'circle', cx: 12, cy: 12, r: 10 },
      { tag: 'path', d: 'm16.24 7.76-1.804 5.411a2 2 0 0 1-1.265 1.265L7.76 16.24l1.804-5.411a2 2 0 0 1 1.265-1.265z' },
    ],
    palette: [
      { tag: 'circle', cx: 13.5, cy: 6.5, r: 0.7, role: 'fill' },
      { tag: 'circle', cx: 17.5, cy: 10.5, r: 0.7, role: 'fill' },
      { tag: 'circle', cx: 8.5, cy: 7.5, r: 0.7, role: 'fill' },
      { tag: 'circle', cx: 6.5, cy: 12.5, r: 0.7, role: 'fill' },
      { tag: 'path', d: 'M12 2C6.5 2 2 6.5 2 12s4.5 10 10 10c.926 0 1.648-.746 1.648-1.688 0-.437-.18-.835-.437-1.125-.29-.289-.438-.652-.438-1.125a1.64 1.64 0 0 1 1.668-1.668h1.996c3.051 0 5.555-2.503 5.555-5.554C21.965 6.012 17.461 2 12 2z' },
    ],
    clock: [
      { tag: 'circle', cx: 12, cy: 12, r: 10 },
      { tag: 'path', d: 'M12 6v6l4 2' },
    ],
    type: [
      { tag: 'path', d: 'M4 7V4h16v3M9 20h6M12 4v16' },
    ],
    'volume-2': [
      { tag: 'path', d: 'M11 4.702a.705.705 0 0 0-1.203-.498L6.413 7.587A1.4 1.4 0 0 1 5.416 8H3a1 1 0 0 0-1 1v6a1 1 0 0 0 1 1h2.416a1.4 1.4 0 0 1 .997.413l3.383 3.384A.705.705 0 0 0 11 19.298z' },
      { tag: 'path', d: 'M15.54 8.46a5 5 0 0 1 0 7.07M19.07 4.93a10 10 0 0 1 0 14.14' },
    ],
    'folder-open': [
      { tag: 'path', d: 'm6 14 1.5-2.9A2 2 0 0 1 9.24 10H20a2 2 0 0 1 1.94 2.5l-1.54 6a2 2 0 0 1-1.95 1.5H4a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h3.9a2 2 0 0 1 1.69.9l.81 1.2a2 2 0 0 0 1.67.9H18a2 2 0 0 1 2 2v2' },
    ],
    'file-image': [
      { tag: 'path', d: 'M15 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V7Z' },
      { tag: 'path', d: 'M14 2v4a2 2 0 0 0 2 2h4' },
      { tag: 'circle', cx: 10, cy: 12, r: 2 },
      { tag: 'path', d: 'm20 17-1.296-1.296a2.41 2.41 0 0 0-3.408 0L9 22' },
    ],
    history: [
      { tag: 'path', d: 'M3 12a9 9 0 1 0 9-9 9.75 9.75 0 0 0-6.74 2.74L3 8' },
      { tag: 'path', d: 'M3 3v5h5M12 7v5l4 2' },
    ],
    'layout-grid': [
      { tag: 'rect', x: 3, y: 3, width: 7, height: 7, rx: 1 },
      { tag: 'rect', x: 14, y: 3, width: 7, height: 7, rx: 1 },
      { tag: 'rect', x: 14, y: 14, width: 7, height: 7, rx: 1 },
      { tag: 'rect', x: 3, y: 14, width: 7, height: 7, rx: 1 },
    ],
    camera: [
      { tag: 'path', d: 'M14.5 4h-5L7 7H4a2 2 0 0 0-2 2v9a2 2 0 0 0 2 2h16a2 2 0 0 0 2-2V9a2 2 0 0 0-2-2h-3l-2.5-3z' },
      { tag: 'circle', cx: 12, cy: 13, r: 3 },
    ],
    crop: [
      { tag: 'path', d: 'M6 2v14a2 2 0 0 0 2 2h14M18 22V8a2 2 0 0 0-2-2H2' },
    ],
    pencil: [
      { tag: 'path', d: 'M21.174 6.812a1 1 0 0 0-3.986-3.987L3.842 16.174a2 2 0 0 0-.5.83l-1.321 4.352a.5.5 0 0 0 .623.622l4.353-1.32a2 2 0 0 0 .83-.497z' },
      { tag: 'path', d: 'm15 5 4 4' },
    ],
    'shield-check': [
      { tag: 'path', d: 'M20 13c0 5-3.5 7.5-7.66 8.95a1 1 0 0 1-.67-.01C7.5 20.5 4 18 4 13V6a1 1 0 0 1 1-1c2 0 4.5-1.2 6.24-2.72a1.17 1.17 0 0 1 1.52 0C14.51 3.81 17 5 19 5a1 1 0 0 1 1 1z' },
      { tag: 'path', d: 'm9 12 2 2 4-4' },
    ],
    'sun-moon': [
      { tag: 'path', d: 'M12 8a2.83 2.83 0 0 0 4 4 4 4 0 1 1-4-4' },
      { tag: 'path', d: 'M12 2v2M12 20v2M4.9 4.9l1.4 1.4M17.7 17.7l1.4 1.4M2 12h2M20 12h2M6.3 17.7l-1.4 1.4M19.1 4.9l-1.4 1.4' },
    ],
    power: [
      { tag: 'path', d: 'M12 2v10M18.4 6.6a9 9 0 1 1-12.77.04' },
    ],
    database: [
      { tag: 'ellipse', cx: 12, cy: 5, rx: 9, ry: 3 },
      { tag: 'path', d: 'M3 5v14a9 3 0 0 0 18 0V5' },
      { tag: 'path', d: 'M3 12a9 3 0 0 0 18 0' },
    ],
    'refresh-cw': [
      { tag: 'path', d: 'M3 12a9 9 0 0 1 9-9 9.75 9.75 0 0 1 6.74 2.74L21 8' },
      { tag: 'path', d: 'M21 3v5h-5M21 12a9 9 0 0 1-9 9 9.75 9.75 0 0 1-6.74-2.74L3 16' },
      { tag: 'path', d: 'M8 16H3v5' },
    ],
    play: [{ tag: 'path', d: 'M8 5.5v13l10.5-6.5z' }],
    save: [
      { tag: 'path', d: 'M12 4v10.5M8 10.5l4 4 4-4M4.5 15.5v2.5a2 2 0 0 0 2 2h11a2 2 0 0 0 2-2v-2.5' },
    ],
    check: [{ tag: 'path', d: 'M5 12.5l4.5 4.5L19 7' }],
    'check-circle': [
      { tag: 'circle', cx: 12, cy: 12, r: 9 },
      { tag: 'path', d: 'm9 12 2 2 4-4' },
    ],
    'win-min': [{ tag: 'path', d: 'M5 12h14' }],
    'win-max': [{ tag: 'rect', x: 5, y: 5, width: 14, height: 14, rx: 2 }],
    'win-close': [{ tag: 'path', d: 'M6 6l12 12M18 6L6 18' }],
    'chevron-down': [{ tag: 'path', d: 'm6 9 6 6 6-6' }],
  };

  function svgIcon(name, size = 16, opts = {}) {
    const shapes = ICONS[name];
    if (!shapes) return '';
    const sw = size <= 14 ? 1.85 : size <= 16 ? 1.75 : 1.65;
    const accent = opts.accent !== false;
    const accentColor = opts.inverted ? 'var(--ink-accent)' : 'var(--ink-accent-icon)';
    const body = shapes
      .map((s) => {
        const attrs = Object.entries(s)
          .filter(([k]) => k !== 'tag' && k !== 'role')
          .map(([k, v]) => `${k}="${v}"`)
          .join(' ');
        if (s.role === 'accent') {
          return accent ? `<${s.tag} ${attrs} fill="${accentColor}" stroke="none" />` : '';
        }
        if (s.role === 'danger') {
          return `<${s.tag} ${attrs} fill="${accent ? 'var(--ink-danger)' : 'currentColor'}" stroke="none" />`;
        }
        if (s.role === 'fill') {
          return `<${s.tag} ${attrs} fill="currentColor" stroke="none" />`;
        }
        return `<${s.tag} ${attrs} />`;
      })
      .join('');
    return `<svg width="${size}" height="${size}" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="${sw}" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">${body}</svg>`;
  }

  const NAV_FEATURES = [
    { id: 'capture', label: '화면 캡처', icon: 'region', file: '01-capture.html' },
    { id: 'recording', label: '화면 녹화', icon: 'record', file: '02-recording.html' },
    { id: 'draw', label: '그리기·칠판', icon: 'draw', file: '03-draw-board.html' },
    { id: 'zoom', label: '화면 확대', icon: 'zoom', file: '04-zoom.html' },
    { id: 'pin', label: '클립보드 붙이기', icon: 'pin', file: '05-clipboard-pin.html' },
    { id: 'timer', label: '타이머', icon: 'timer', file: '06-timer.html' },
  ];

  const NAV_COMMON = [
    { id: 'storage', label: '파일·저장', icon: 'folder', file: '07-storage.html' },
    { id: 'shortcuts', label: '단축키', icon: 'shortcuts', file: '08-shortcuts.html' },
    { id: 'general', label: '일반', icon: 'settings', file: '09-general.html' },
  ];

  const NAV_FOOTER = [
    { id: 'help', label: '사용 설명서', icon: 'help-circle' },
    { id: 'info', label: '정보', icon: 'info' },
  ];

  function pageHeader(icon, title, subtitle, actionsHtml = '', headPad = 0) {
    return `
      <header class="ink-page-head" style="--head-actions-pad:${headPad}px">
        <div class="ink-page-head-main">
          <div class="ink-page-head-left">
            <span class="ink-page-tile">${svgIcon(icon, 19, { accent: true })}</span>
            <div class="ink-page-title-stack">
              <h1 class="ink-page-title">${title}</h1>
              <p class="ink-page-subtitle">${subtitle}</p>
            </div>
          </div>
          ${actionsHtml ? `<div class="ink-page-head-actions">${actionsHtml}</div>` : ''}
        </div>
      </header>`;
  }

  function sectionLabel(icon, title, opts = {}) {
    const tagHtml = opts.tag ? `<span class="ink-section-tag">${opts.tag}</span>` : '';
    const rightHtml = opts.rightHtml ? `<div class="ink-section-right">${opts.rightHtml}</div>` : '';
    return `
      <div class="ink-section-label ${opts.first ? 'is-first' : ''}">
        <span class="ink-section-title">
          <span class="ink-section-icon">${svgIcon(icon, 14, { accent: false })}</span>
          <span>${title}</span>
          ${tagHtml}
        </span>
        ${rightHtml}
      </div>`;
  }

  function row(label, sub, controlHtml, opts = {}) {
    const badgeHtml = opts.badge ? `<span class="ink-row-badge ink-mono">${opts.badge}</span>` : '';
    let subHtml = '';
    if (opts.subLead || opts.subCode) {
      const lead = opts.subLead ? `<span>${opts.subLead}</span>` : '';
      const code = opts.subCode ? `<span class="ink-sub-code">${opts.subCode}</span>` : '';
      subHtml = `<span class="ink-row-sub">${lead}${code}</span>`;
    } else if (sub) {
      subHtml = `<span class="ink-row-sub ${opts.subMono ? 'ink-mono' : ''}">${sub}</span>`;
    }
    return `
      <div class="ink-row-wrap ${opts.off ? 'is-off' : ''} ${opts.subItem ? 'is-sub-item' : ''} ${opts.compact ? 'is-compact' : ''}">
        <div class="ink-row">
          <div class="ink-row-body">
            <div class="ink-row-title-line">
              <span class="ink-row-label ${opts.danger ? 'is-danger' : ''}">${label}</span>
              ${badgeHtml}
            </div>
            ${subHtml}
          </div>
          <div class="ink-row-control">${controlHtml}</div>
        </div>
      </div>`;
  }

  function ikbd(text) {
    return `<kbd class="ink-inline-kbd">${text}</kbd>`;
  }

  function statusPill(label, kind = 'ok') {
    return `<span class="ink-status-pill is-${kind}"><span class="ink-status-dot ${kind}"></span><span>${label}</span></span>`;
  }

  function selectBox(label) {
    return `<div class="ink-select-wrap"><select class="ink-select"><option>${label}</option></select><span class="ink-select-chevron">${svgIcon('chevron-down', 13, { accent: false })}</span></div>`;
  }

  function seg(options, activeIdx = 0) {
    return `<div class="ink-seg">${options
      .map((lbl, i) => `<button type="button" class="ink-seg-item ${i === activeIdx ? 'is-active' : ''}">${lbl}</button>`)
      .join('')}</div>`;
  }

  function sw(on = true) {
    return `<span class="ink-switch ${on ? 'is-on' : ''}"><span class="ink-switch-thumb"></span></span>`;
  }

  function btn(label, cls = '', iconHtml = '') {
    return `<button type="button" class="ink-btn ${cls}">${iconHtml}<span>${label}</span></button>`;
  }

  function keycap(text, dim = false) {
    return `<span class="ink-keycap ${dim ? 'is-dim' : ''}">${text}</span>`;
  }

  function group(rowsHtml) {
    return `<div class="ink-group">${rowsHtml}</div>`;
  }

  /* ────────── 9개 탭 본문 생성기 (100% 함/음체 정제) ────────── */
  const PAGES = {
    capture(os) {
      const kDelay = os === 'mac' ? '⌥F1' : 'Alt F1';
      const kAlt = os === 'mac' ? '⌥' : 'Alt';
      const screenSub =
        os === 'mac'
          ? '메뉴 막대 포함 커서 화면 전체를 즉시 캡처함'
          : '작업 표시줄 포함 커서 화면 전체를 즉시 캡처함';
      return (
        pageHeader('region', '화면 캡처', '영역·빠른 캡처 동작과 자동 경계 인식을 설정함', keycap('F1') + keycap('F2')) +
        `<div class="ink-page-body"><div class="ink-page-inner">` +
        sectionLabel('image', '캡처 결과 · 알림', { first: true }) +
        group(
          row('확정 시 기본 동작', '영역 확정 후 Enter·더블클릭 시 실행할 동작', seg(['복사', '저장', '둘 다'], 0)) +
          row('완료 프리뷰 카드', '우측 하단에 미리보기 표시 · 커서를 올리면 유지됨', seg(['끔', '3초', '5초', '10초', '15초', '직접 닫기'], 2)) +
          row('마우스 커서 포함', `캡처 화면에 커서 포함 · 촬영 중 ${ikbd('`')} 키로 전환함`, sw(false)) +
          row('셔터 효과음', '복사·저장 시 짧은 찰칵음 재생함', btn('미리듣기', '', svgIcon('play', 11, { accent: false })) + sw(true)) +
          row('지연 촬영 대기', `지연 촬영(${ikbd(kDelay)}) 실행 후 지정 시간 뒤 캡처함`, seg(['3초', '5초', '10초'], 0))
        ) +
        sectionLabel('zap', '빠른 캡처', { tag: 'F2' }) +
        group(
          row('캡처 대상', screenSub, seg(['화면 전체', '활성 창', '창 고르기'], 0)) +
          row('완료 후 동작', '빠른 캡처 직후 클립보드 복사 또는 파일 저장함', seg(['복사만', '저장만', '복사+저장'], 0)) +
          row('저장 위치', '기본 저장 폴더와 동일함', btn('열기') + btn('바꾸기'))
        ) +
        sectionLabel('scan-search', '자동 영역 인식') +
        group(
          row('세부 요소 인식', '창 내부 버튼·영역까지 인식 · 끄면 창 전체만 찾음', sw(true)) +
          row('경계 자동 맞춤', `화면·창 경계에 자동 흡착 · ${ikbd(kAlt)} 누르는 동안 해제함`, sw(true)) +
          row(
            '인식 제외 앱',
            '반응이 느린 앱은 자동으로 창 단위만 인식함',
            `<div class="ink-excl-wrap"><span class="ink-tag">chrome.exe ×</span>${btn('추가')}</div>`
          )
        ) +
        `</div></div>`
      );
    },

    recording(os) {
      const kRec = os === 'mac' ? 'F3' : 'F3';
      return (
        pageHeader('record', '화면 녹화', '영상 화질·해상도·프레임과 마이크 입력을 설정함', keycap(kRec)) +
        `<div class="ink-page-body"><div class="ink-page-inner">` +
        sectionLabel('film', '영상 · 화질', { first: true }) +
        group(
          row('녹화 화질', '원본 · 30fps 기준 분당 약 48 MB 예상됨', seg(['선명하게', '표준', '가볍게'], 1)) +
          row('최대 해상도', '고해상도 화면도 지정 크기 이하로 자동 축소함', seg(['원본', '1080p', '720p'], 1)) +
          row('프레임 속도', '움직임이 많은 화면은 60fps가 부드럽게 녹화됨', seg(['30 fps', '60 fps'], 0)) +
          row('마우스 커서 녹화', '설명·강의 영상에 마우스 움직임을 함께 기록함', sw(true))
        ) +
        sectionLabel('mic', '오디오 · 마이크') +
        group(
          row('마이크 녹음', '화면 녹화 시 내 목소리를 함께 녹음함', btn('변경') + sw(true))
        ) +
        `</div></div>`
      );
    },

    draw(os) {
      const kMod = os === 'mac' ? '⌘' : 'Ctrl';
      const kDraw = os === 'mac' ? '⌥1' : 'Alt 1';
      const kRestore = os === 'mac' ? '⌥⇧1' : 'Alt Shift 1';
      const colors = [
        { c: 'R', bg: 'var(--ink-pen-R)', light: true },
        { c: 'Y', bg: 'var(--ink-pen-Y)' },
        { c: 'G', bg: 'var(--ink-pen-G)', light: true },
        { c: 'O', bg: 'var(--ink-pen-O)' },
        { c: 'B', bg: 'var(--ink-pen-B)', light: true },
        { c: 'L', bg: 'var(--ink-pen-L)' },
      ];
      const lightBoards = [
        { id: 'white-dot', name: '화이트 도트', dot: '#1A1A1A' },
        { id: 'paper-dot', name: '미색 도트', dot: '#1A1A1A' },
        { id: 'paper-grid', name: '모눈 노트', dot: '#2F6FED' },
        { id: 'paper-ruled', name: '줄노트', dot: '#1A1A1A' },
        { id: 'white-frame', name: '화이트 프레임', dot: '#E5484D' },
      ];
      const darkBoards = [
        { id: 'black-dot', name: '블랙 도트', dot: '#F2B705' },
        { id: 'black-slate', name: '슬레이트 보드', dot: '#FFFFFF' },
        { id: 'green-chalk', name: '그린 칠판', dot: '#FFFFFF' },
        { id: 'green-wood', name: '우드 프레임', dot: '#F2B705' },
        { id: 'blue-dot', name: '딥 블루 보드', dot: '#FFFFFF' },
      ];
      const renderBoardTile = (b, sel) => `
        <div class="ink-board-tile ${sel ? 'is-selected' : ''}">
          <div class="ink-board-thumb-box">
            <img src="../../../packages/ink-ui/src/lib/assets/boards/${b.id}-thumb.webp" alt="${b.name}" />
            <span class="ink-board-ink-dot" style="background:${b.dot}"></span>
          </div>
          <span class="ink-board-tile-label">${b.name}</span>
        </div>`;
      return (
        pageHeader('draw', '그리기·칠판', '화면 판서 펜 설정·보정 방식과 기본 칠판을 관리함', keycap(kDraw)) +
        `<div class="ink-page-body"><div class="ink-page-inner">` +
        sectionLabel('pen-tool', '펜 기본', { first: true }) +
        group(
          row(
            '기본 색상',
            '판서 시작 시 선택되는 기본 펜 색',
            `<div class="ink-color-group">${colors
              .map((x, i) => `<span class="ink-swatch ${x.light ? 'is-light-fg' : ''} ${i === 0 ? 'is-selected' : ''}" style="background:${x.bg}">${x.c}</span>`)
              .join('')}<span class="ink-swatch-sep"></span><span class="ink-swatch" style="background:var(--ink-pen-W)">W</span><span class="ink-swatch is-light-fg" style="background:var(--ink-pen-K)">K</span></div>`
          ) +
          row(
            '기본 굵기',
            `판서 중 ${ikbd(`${kMod}+휠`)}로 실시간 조절함`,
            `<div class="ink-range-wrap"><input type="range" class="ink-range" min="1" max="30" value="4" /><span class="ink-range-val">4px</span></div>`
          )
        ) +
        sectionLabel('sliders-horizontal', '보정 · 동작') +
        group(
          row('손떨림 보정', '필기선의 미세한 흔들림을 부드럽게 보정함', seg(['끔', '약', '강'], 1)) +
          row('직선 자동 보정', '수평·수직에 가까운 선을 반듯하게 정렬함', sw(true)) +
          row('정지 시 도형 변환', '선을 그린 뒤 0.5초 멈추면 도형 변환 제안함', sw(true)) +
          row('변환 방식', '', seg(['묻고 변환', '바로 변환'], 0), { subItem: true }) +
          row('판서 시작 배율', '그리기 중 휠을 올릴 때 처음 적용되는 배율', seg(['1.25×', '1.5×', '1.75×', '2×', '3×', '4×'], 2)) +
          row('종료 시 필기 유지', `마지막 필기를 보관하고 ${ikbd(kRestore)}로 다시 불러옴`, sw(true)) +
          row('Esc 키 동작', '열린 패널부터 닫거나 그리기 모드를 즉시 종료함', seg(['단계별 닫기', '바로 종료'], 0)) +
          row('확대 중 우클릭 이동', '우클릭 드래그로 화면 이동 · 재클릭 시 판서 복귀함', sw(true))
        ) +
        sectionLabel('presentation', '칠판 템플릿') +
        group(
          row('기본 칠판', `칠판 시작 바탕 지정 · 화면에서 ${ikbd('B')}로 즉시 전환함`, `<span class="ink-row-badge">화이트 도트</span>`) +
          `<div class="ink-board-picker-wrap">
            <div class="ink-board-group-head">밝은 칠판 5종 (W)</div>
            <div class="ink-board-grid">${lightBoards.map((b, i) => renderBoardTile(b, i === 0)).join('')}</div>
            <div class="ink-board-group-head">어두운 칠판 5종 (K)</div>
            <div class="ink-board-grid">${darkBoards.map((b) => renderBoardTile(b, false)).join('')}</div>
          </div>` +
          row('칠판 맞춤 펜 색 추천', '배경 밝기에 맞춰 잘 보이는 펜 색을 자동 선택함', sw(true))
        ) +
        `</div></div>`
      );
    },

    zoom(os) {
      const kZoom = os === 'mac' ? '⌥2' : 'Alt 2';
      const tiles = [
        { id: 'brackets', name: '꺾쇠', sub: '네 모서리 프레임', svg: `<path d="M18 13h5M18 13v5M46 13h-5M46 13v5M18 27h5M18 27v-5M46 27h-5M46 27v-5" fill="none" stroke="var(--ink-accent)" stroke-width="2" stroke-linecap="round"/>` },
        { id: 'ring', name: '링', sub: '22px 투명 링', svg: `<circle cx="32" cy="20" r="10" fill="none" stroke="var(--ink-accent)" stroke-width="1.8"/>` },
        { id: 'drop', name: '잉크 점', sub: '우하단 주황 점', svg: `<circle cx="39" cy="26" r="4" fill="var(--ink-accent)"/>` },
        { id: 'pill', name: '배율 칩', sub: '우하단 배율 배지', svg: `<rect x="33" y="21" width="20" height="12" rx="6" fill="var(--ink-invert)"/><text x="43" y="29.5" text-anchor="middle" font-size="7" font-weight="700" fill="var(--ink-on-invert)">2×+</text>` },
        { id: 'pulse', name: '펄스', sub: '전환 시 펄스 표시', svg: `<circle cx="32" cy="20" r="12" fill="none" stroke="var(--ink-accent)" stroke-width="1.4" stroke-dasharray="3 2"/>` },
      ];
      return (
        pageHeader('zoom', '화면 확대', '실시간 확대 배율·추적 방식과 커서 강조를 설정함', keycap(kZoom)) +
        `<div class="ink-page-body"><div class="ink-page-inner">` +
        sectionLabel('zoom-in', '확대 배율 · 이동', { first: true }) +
        group(
          row('시작 확대 배율', `실시간 확대(${ikbd(kZoom)}) 시작 시 적용되는 초기 배율`, seg(['1.2×', '1.5×', '1.8×', '2×', '2.5×', '3×'], 1)) +
          row('화면 추적 방식', '커서 이동 방향을 따라 화면을 자연스럽게 이동함', seg(['마우스 따라', '중앙 추적', '즉시 이동'], 0)) +
          row('텍스트 선명도 보정', '선명 · 작은 글자와 대각선 획까지 또렷하게 보정함', sw(true))
        ) +
        sectionLabel('mouse-pointer-2', '커서 강조 · 표시') +
        group(
          row('커서 강조 모양', '확대 화면에서 포인터 위치를 돋보이게 표시함', `<span class="ink-row-badge">꺾쇠</span>`) +
          `<div class="ink-zoom-cursor-grid">${tiles
            .map(
              (t, i) => `
            <div class="ink-cursor-tile ${i === 0 ? 'is-selected' : ''}">
              <div class="ink-cursor-stage">
                <svg viewBox="0 0 64 40" width="64" height="40">${t.svg}<path d="M29 13l7 8.5-3.2.5 1.8 4.2-1.7.7-1.8-4.2-2.1 2.2z" fill="var(--ink-text)"/></svg>
              </div>
              <span class="ink-cursor-title">${t.name}</span>
              <span class="ink-cursor-sub">${t.sub}</span>
            </div>`
            )
            .join('')}</div>` +
          row('위치 지도(미니맵)', '화면 모서리에 현재 확대 영역 위치를 표시함', sw(true)) +
          (os === 'win'
            ? row('화면 공유 호환 모드', '화상 회의 공유 화면에 확대가 안 보일 때 활성화함', sw(false), { badge: 'WINDOWS' })
            : '')
        ) +
        `<div class="ink-callout">
          <div class="ink-callout-icon">${svgIcon('compass', 16, { accent: false })}</div>
          <div>
            <div class="ink-callout-title">확대 중 원클릭 판서 · 복귀</div>
            <div class="ink-callout-sub">좌클릭으로 화면을 고정해 바로 판서하고, 우클릭으로 지운 뒤 확대 화면으로 복귀함 · ${ikbd('Shift+휠')}로 아래 창 스크롤 가능함</div>
          </div>
        </div>` +
        `</div></div>`
      );
    },

    pin(os) {
      const kPin = os === 'mac' ? '⌥5' : 'Alt 5';
      const kToggle = os === 'mac' ? '⌥6' : 'Alt 6';
      const themes = [
        { name: '프로스티드 타호', desc: '반투명 맥 글래스', bg: 'linear-gradient(150deg, #FFFFFF, #EBF3FF)' },
        { name: '옵시디언 글래스', desc: '다크 HUD 글래스', bg: 'linear-gradient(150deg, #272932, #14151A)' },
        { name: '버터 노트', desc: '크림 페이퍼 · 골드 바', bg: 'linear-gradient(160deg, #FFFDF5, #F9EFC9)' },
        { name: '미스트 슬레이트', desc: '알루미늄 실버 새틴', bg: 'linear-gradient(160deg, #F5F7FA, #DCE3EC)' },
        { name: '스튜디오 윈도우', desc: '25px 미니 유틸리티 창', bg: '#F7F8FA' },
        { name: '세이지 보태니컬', desc: '차분한 세이지 그린', bg: 'linear-gradient(160deg, #F3F8F5, #DCE9E0)' },
        { name: '라벤더 미스트', desc: '소프트 라벤더 글래스', bg: 'linear-gradient(160deg, #F8F5FF, #E3DEFC)' },
      ];
      return (
        pageHeader('pin', '클립보드 붙이기', '복사한 텍스트·이미지·색상을 화면 위에 띄우는 노트를 설정함', keycap(kPin) + keycap(kToggle)) +
        `<div class="ink-page-body"><div class="ink-page-inner">` +
        sectionLabel('palette', '노트 디자인', { first: true }) +
        group(
          `<div class="ink-pin-stage-wrap"><div class="ink-pin-stage-box">
            <div class="ink-pin-stage-top">
              <span class="ink-pin-stage-badge"><span class="ink-pin-badge-dot"></span><span>실시간 미리보기</span></span>
              <div class="ink-pin-preview-tabs">
                <span class="ink-pin-preview-tab is-active">텍스트</span>
                <span class="ink-pin-preview-tab">이미지</span>
                <span class="ink-pin-preview-tab">투명 PNG</span>
                <span class="ink-pin-preview-tab">색상</span>
              </div>
            </div>
            <div class="ink-pin-stage-canvas">
              <div class="ink-pin-preview-card">
                <div class="ink-pv-head"><span class="ink-pv-dot"></span><span class="ink-pv-tag">NOTE</span></div>
                <p class="ink-pv-body">${kPin}로 복사한 메모·색상·캡처를 화면 위에 고정함.</p>
              </div>
            </div>
            <div class="ink-pin-stage-foot">프로스티드 타호 · 반투명 맥 글래스</div>
          </div></div>` +
          row('디자인 적용 방식', '화면에 고정할 노트의 테마 적용 규칙을 선택함', seg(['단일', '순차 혼합', '랜덤 혼합', '종류별'], 0)) +
          `<div class="ink-pin-theme-grid">${themes
            .map(
              (th, i) => `
            <div class="ink-pin-theme-card ${i === 0 ? 'is-selected' : ''}">
              <div class="ink-pin-swatch-mini" style="background:${th.bg}"></div>
              <span class="ink-pin-theme-name">${th.name}</span>
              <span class="ink-pin-theme-desc">${th.desc}</span>
            </div>`
            )
            .join('')}</div>` +
          row('이미지 프레임', '스튜디오 윈도우를 제외한 캡처 이미지 테두리 스타일', seg(['자동', '노트 프레임', '프레임 없음'], 0))
        ) +
        (os === 'win'
          ? sectionLabel('pin', '창 항상 위', { tag: 'WINDOWS' }) +
            group(
              row('고정 창 테두리', '맨 위에 고정된 창 둘레에 강조 테두리 표시함', seg(['끔', '2px', '4px', '6px'], 2)) +
              row('고정 시 효과음', '창 고정·해제 시 짧은 확인음 재생함', sw(true)) +
              row('현재 고정된 창', '현재 0개 고정됨', btn('모두 풀기'))
            )
          : '') +
        `</div></div>`
      );
    },

    timer(os, theme) {
      const faces = [
        { id: 'aperture', name: '어퍼처', desc: '조리개 링 · 원형 게이지', sample: '05:00', file: theme === 'dark' ? 'aperture-bezel-dark.webp' : 'aperture-bezel-light.webp' },
        { id: 'flip', name: '스플릿 플립', desc: '매트 아날로그 플립 카드', sample: '10:00', file: 'flap-chassis.webp' },
        { id: 'vernier', name: '버니어', desc: '정밀 눈금 버니어 레일', sample: '03:00', file: theme === 'dark' ? 'vernier-rail-dark.webp' : 'vernier-rail-light.webp' },
        { id: 'swiss', name: '스위스', desc: '스위스 초침 클락', sample: '15:00', file: 'swiss-bezel.webp' },
      ];
      const excludeSub =
        os === 'mac'
          ? '자체 캡처·녹화에서 제외함 (외부 화면 공유 제외 가능)'
          : 'Windows 캡처·녹화 화면에서 타이머 창을 제외함';
      return (
        pageHeader('timer', '타이머', '시계 디자인·기본 시간·글꼴 비율과 알림음을 설정함', btn('타이머 열기', 'is-primary', svgIcon('timer', 13, { accent: false }))) +
        `<div class="ink-page-body"><div class="ink-page-inner">` +
        sectionLabel('clock', '시계 디자인 · 기본 시간', { first: true }) +
        group(
          row('기본 시계 디자인', '타이머를 열 때 기본 표시할 페이스 선택함', `<span class="ink-row-badge">어퍼처</span>`) +
          `<div class="ink-timer-face-grid">${faces
            .map(
              (f, i) => `
            <div class="ink-face-card ${i === 0 ? 'is-selected' : ''}">
              <div class="ink-face-visual">
                <img src="../settings-v5/assets/product/timer/${f.file}" alt="${f.name}" />
                <span class="ink-face-sample">${f.sample}</span>
              </div>
              <div class="ink-face-meta">
                <span class="ink-face-name">${f.name}</span>
                <span class="ink-face-desc">${f.desc}</span>
              </div>
            </div>`
            )
            .join('')}</div>` +
          row('기본 제한 시간', '프리셋 선택 또는 초 단위(1~3600초) 직접 입력함', seg(['1분', '3분', '5분', '10분', '15분', '30분'], 2)) +
          row('스위스 초침 1초 스텝', '스위스 페이스 초침을 1초 단위로 끊어 이동함', sw(false)) +
          row('캡처 · 녹화에서 숨기기', excludeSub, sw(false))
        ) +
        sectionLabel('type', '글꼴 · 화면 배치') +
        group(
          row('숫자 글꼴', '타이머 숫자 표시에 사용할 서체 선택함', seg(['IBM Plex Mono', 'Paperlogy', 'Freesentation', '시스템 글꼴'], 0)) +
          row('제목 크기', '활동 제목 텍스트의 표시 배율 조절함', `<div class="ink-range-wrap"><input type="range" class="ink-range" value="100" /><span class="ink-range-val">100%</span></div>`) +
          row('설명 정렬', '창 너비에 따른 안내 문구 정렬 방식 지정함', seg(['자동', '가운데', '왼쪽'], 0)) +
          row('화면 비율', '시계와 설명 영역의 공간 배분 비율 선택함', seg(['균형', '설명 강조', '시계 강조'], 0))
        ) +
        sectionLabel('volume-2', '소리 · 알림') +
        group(
          row('전체 음소거', '틱·예고·종료 알림 소리를 한 번에 끔', sw(false)) +
          row('알림 음량', '타이머 효과음의 재생 볼륨 조절함', `<div class="ink-range-wrap"><input type="range" class="ink-range" value="80" /><span class="ink-range-val">80%</span></div>`) +
          row('초당 틱 소리', '타이머 진행 중 매초 틱 효과음 재생함', sw(false)) +
          row('종료 예고 알림', '종료 전 지정 시점에 예고 알림음 재생함', sw(true)) +
          row('예고 음원', '', `${selectBox('두 번 알림')}${btn('미리듣기', '', svgIcon('play', 11, { accent: false }))}`, { subItem: true }) +
          row('종료 알림', '제한 시간 완료 시 종료 알림음 재생함', sw(true))
        ) +
        `</div></div>`
      );
    },

    storage() {
      return (
        pageHeader('folder', '파일·저장', '저장 경로·파일 이름 규칙·이미지 형식과 영역 기록을 관리함') +
        `<div class="ink-page-body"><div class="ink-page-inner">` +
        sectionLabel('folder-open', '저장 위치 · 파일 이름', { first: true }) +
        group(
          row('기본 저장 폴더', 'C:\\Users\\User\\Pictures\\Shookshok', btn('열기') + btn('바꾸기'), { subMono: true, badge: '사진 24장' }) +
          row('날짜별 폴더 정리', '오늘 날짜(YYYY-MM-DD) 하위 폴더에 자동 분류함', sw(false)) +
          row(
            '파일 이름 규칙',
            '',
            `<div class="ink-tpl-col">${seg(['날짜 + 번호', '간단 번호', '날짜 + 시간'], 0)}<div class="ink-prefix-row"><span class="ink-prefix-label">앞말</span><input type="text" class="ink-input" value="Shookshok" style="width:160px"/></div><button type="button" class="ink-custom-toggle">직접 규칙 쓰기 ${svgIcon('chevron-down', 12, { accent: false })}</button></div>`,
            { subLead: '저장 예시: ', subCode: 'Shookshok_20261201_001.png' }
          )
        ) +
        sectionLabel('file-image', '이미지 형식 · 화질') +
        group(
          row('이미지 파일 형식', '파일 저장에만 적용됨 · 클립보드 복사는 항상 원본 유지함', seg(['PNG', 'JPG', 'WebP'], 0)) +
          row('이미지 저장 화질', 'PNG는 항상 무손실 원본 화질로 저장됨', seg(['선명하게', '균형 (권장)', '가볍게'], 1), { off: true }) +
          row('고해상도 저장 크기', '1× 선택 시 고DPI 배율을 줄여 일반 문서 크기에 맞춤', seg(['원본 크기', '화면 크기 (1×)'], 0))
        ) +
        sectionLabel('history', '최근 영역 기록') +
        group(
          row('영역 기록 보관 개수', '현재 6개 / 최대 20개 · 재캡처용 영역 좌표만 저장함', seg(['끄기', '10개', '20개', '50개'], 2) + btn('기록 지우기'), { badge: '6/20' })
        ) +
        `</div></div>`
      );
    },

    shortcuts(os) {
      const mod = os === 'mac' ? '⌥' : 'Alt ';
      const scopeTabs = `<div class="ink-seg"><button type="button" class="ink-seg-item is-active">어디서나 <span class="ink-mono" style="color:var(--ink-accent-text);font-size:11px">15</span></button><button type="button" class="ink-seg-item">화면 안 <span class="ink-mono" style="font-size:11px">52</span></button></div>`;
      const scGroupHead = (iconName, title, count) => `
        <div class="ink-shortcut-group-head">
          <button type="button" class="ink-group-collapse-btn">
            <span class="ink-group-chevron">${svgIcon('chevron-down', 13, { accent: false })}</span>
            <span class="ink-section-icon">${svgIcon(iconName, 14, { accent: false })}</span>
            <span>${title}</span>
            <span class="ink-group-count">${count}</span>
          </button>
          <button type="button" class="ink-group-reset-btn">기본값</button>
        </div>`;
      return (
        pageHeader('shortcuts', '단축키', '전역 단축키와 모드별 화면 안 조작 키를 확인·변경함', btn('PDF로 받기', '', svgIcon('save', 12, { accent: false })) + scopeTabs) +
        `<div class="ink-page-body"><div class="ink-page-inner">` +
        sectionLabel('layout-grid', '추천 묶음', {
          first: true,
          rightHtml: `<span style="color:var(--ink-sub);font-weight:400">작업 스타일에 맞는 단축키 구성을 한 번에 적용함</span>`,
        }) +
        `<div class="ink-presets-grid">
          <div class="ink-preset-card is-current">
            <div class="ink-preset-top"><span class="ink-preset-name">발표용 기본</span><span class="ink-preset-badge">사용 중</span></div>
            <span class="ink-preset-desc">기능 키와 숫자 키로 캡처·그리기·확대를 바로 실행함</span>
          </div>
          <div class="ink-preset-card">
            <div class="ink-preset-top"><span class="ink-preset-name">캡처 중심</span></div>
            <span class="ink-preset-desc">F1으로 캡처하고 F3으로 화면에 바로 고정함</span>
          </div>
          <div class="ink-preset-card">
            <div class="ink-preset-top"><span class="ink-preset-name">한 손으로(왼손)</span></div>
            <span class="ink-preset-desc">오른손은 마우스에 둔 채 왼손만으로 조작함</span>
          </div>
        </div>` +
        scGroupHead('camera', '찍기·녹화', 3) +
        group(
          row('영역 찍기', '', keycap('F1'), { compact: true }) +
          row('빠른 찍기', '', keycap('F2'), { compact: true }) +
          row('화면 녹화', '', keycap('F3'), { compact: true })
        ) +
        scGroupHead('pen-tool', '화면 도구', 6) +
        group(
          row('그리기', '', keycap(`${mod}1`), { compact: true }) +
          row('확대', '', keycap(`${mod}2`), { compact: true }) +
          row('칠판', '', keycap(`${mod}3`), { compact: true }) +
          row('타이머', '', keycap(`${mod}4`), { compact: true }) +
          row('클립보드 붙이기', '', keycap(`${mod}5`), { compact: true }) +
          row('붙인 항목 숨기기·보이기', '', keycap(`${mod}6`), { compact: true })
        ) +
        scGroupHead('zap', '빠른 동작', 6) +
        group(
          row('방금 범위 바로 찍기', '', keycap(os === 'mac' ? '⌥F1' : 'Alt Shift A'), { compact: true }) +
          row('지금 창 바로 찍기', '', keycap(os === 'mac' ? '⌥⇧F1' : 'Alt F2'), { compact: true })
        ) +
        `</div></div>`
      );
    },

    general(os) {
      const checkOk = `<span class="ink-checkup-summary">${svgIcon('check-circle', 12, { accent: false })}<span>모든 항목 준비됨</span></span>`;
      const autoSub = os === 'mac' ? '로그인 시 메뉴 막대에서 조용히 시작함' : '로그인 시 작업 표시줄 트레이에서 조용히 시작함';
      const locCode = os === 'mac' ? '~/Library/Application Support/com.shookshok.app' : 'C:\\Users\\User\\AppData\\Roaming\\shookshok';
      const checkRows =
        os === 'mac'
          ? row('화면 기록', '허용됨 · 화면과 창 캡처 가능함', statusPill('준비됨', 'ok') + btn('열기')) +
            row('손쉬운 사용', '허용됨 · 창 인식과 전역 단축키 동작함', statusPill('준비됨', 'ok') + btn('열기')) +
            row('마이크', '허용됨 · 녹화에 목소리 포함 가능함', statusPill('준비됨', 'ok') + btn('열기'))
          : row('단축키 충돌', '충돌 없음 · 모든 단축키 사용 가능함', statusPill('정상', 'ok') + btn('단축키 보기')) +
            row('로그인 시 자동 실행', '켜짐 · 로그인 시 백그라운드 자동 시작함', statusPill('활성됨', 'ok')) +
            row('마이크', '허용됨 · 녹화에 목소리 포함 가능함', statusPill('준비됨', 'ok') + btn('열기'));

      return (
        pageHeader('settings', '일반', '권한 점검·화면 모양·자동 실행·데이터 및 업데이트를 관리함') +
        `<div class="ink-page-body"><div class="ink-page-inner">` +
        sectionLabel('shield-check', '권한 · 상태 점검', { first: true, rightHtml: checkOk }) +
        group(checkRows) +
        sectionLabel('sun-moon', '화면 · 언어') +
        group(
          row('테마', '시스템 설정을 따르거나 라이트·다크로 고정함', seg(['기기 설정', '밝게', '어둡게'], 1)) +
          row('글자 크기', '설정창과 안내 문구 크기를 +2px 확대함', seg(['보통 (14px)', '크게 (+2px)'], 0)) +
          row('언어', '앱 메뉴와 안내 문구에 표시할 언어 선택함', seg(['한국어', 'English'], 0))
        ) +
        sectionLabel('power', '시작 · 안내') +
        group(
          row('로그인 시 자동 실행', autoSub, sw(true)) +
          row('첫 실행 안내', '기본 단축키와 핵심 기능 온보딩 카드를 다시 표시함', btn('다시 보기'))
        ) +
        sectionLabel('database', '데이터 · 기록') +
        group(
          row('설정 위치', '', btn('열기'), { subLead: '설치 · ', subCode: locCode }) +
          row('설정 백업 · 복원', '현재 설정과 단축키를 JSON 파일로 내보내거나 불러옴', btn('내보내기') + btn('가져오기')) +
          row('실행 로그', '최근 7일 보관 · 창 제목과 개인정보는 기록하지 않음', btn('폴더 열기')) +
          row('진단 기록 묶기', '로그·환경·설정을 ZIP으로 묶음 · 화면 이미지 미포함', `<label class="ink-diag-check"><input type="checkbox" class="ink-diag-checkbox" checked /><span>단축키 포함</span></label>` + btn('기록 묶기')) +
          row('모든 설정 초기화', '변경한 단축키와 설정을 기본값으로 되돌림', btn('모두 처음으로', 'is-danger'), { danger: true })
        ) +
        sectionLabel('refresh-cw', '업데이트') +
        group(
          row('자동 업데이트 확인', '실행 시와 1시간마다 확인함 · 꺼도 수동 확인 가능함', sw(true)) +
          row('현재 버전', '', btn('지금 확인'), { subLead: '최신 버전 사용 중임 · ', subCode: 'v1.5.0' })
        ) +
        `</div></div>`
      );
    },
  };

  function renderApp(tabId, opts) {
    const theme = opts.theme || 'light';
    const os = opts.os || 'win';
    const fontSize = opts.fontSize || 'normal';
    const capture = opts.capture === true;

    document.documentElement.setAttribute('data-theme', theme);
    document.body.classList.toggle('is-capture-mode', capture);

    const kSearch = os === 'mac' ? '⌘K' : 'Ctrl+K';

    const renderNavItem = (item) => {
      const on = item.id === tabId;
      return `<button type="button" class="ink-nav" data-tab="${item.id}" data-active="${on ? 'true' : 'false'}">
        ${svgIcon(item.icon, 16, { accent: on, inverted: on })}
        <span class="ink-nav-label">${item.label}</span>
      </button>`;
    };

    const winControls =
      os === 'win'
        ? `<div class="ink-win-controls">
            <span class="ink-win-btn">${svgIcon('win-min', 14, { accent: false })}</span>
            <span class="ink-win-btn">${svgIcon('win-max', 14, { accent: false })}</span>
            <span class="ink-win-btn">${svgIcon('win-close', 15, { accent: false })}</span>
          </div>`
        : '';

    const macLights =
      os === 'mac'
        ? `<div class="ink-mac-lights">
            <span class="ink-mac-dot is-close"></span>
            <span class="ink-mac-dot is-min"></span>
            <span class="ink-mac-dot is-max"></span>
          </div>`
        : '';

    const pageHtml = (PAGES[tabId] || PAGES.capture)(os, theme);

    const barHtml = capture
      ? ''
      : `<div class="mockup-bar">
          <span class="mockup-bar-title">슉쇽 설정창 v6.1 · Studio Craft 계획 시안</span>
          <div class="mockup-bar-controls">
            <button type="button" class="ink-btn" data-toggle-theme>${theme === 'dark' ? '라이트 모드' : '다크 모드'}</button>
            <button type="button" class="ink-btn" data-toggle-os>${os === 'mac' ? 'Windows 프레임' : 'macOS 프레임'}</button>
            <button type="button" class="ink-btn" data-toggle-scale>${fontSize === 'large' ? '보통 글씨' : '큰 글씨 (+2px)'}</button>
          </div>
        </div>`;

    const root = document.getElementById('app');
    root.innerHTML = `
      ${barHtml}
      <div class="mockup-stage">
        <div class="ink-settings-win" data-os="${os}" data-text-scale="${fontSize}">
          <nav class="ink-sidebar">
            ${macLights}
            <div class="ink-brand">
              <span class="ink-brand-icon"><img src="../../../packages/ink-ui/src/lib/icons/app-icon-64.png" alt="슉쇽" /></span>
              <div class="ink-brand-meta">
                <div class="ink-brand-title-row">
                  <p class="ink-brand-name">슉쇽</p>
                  <span class="ink-brand-ver ink-mono">1.5.0</span>
                </div>
              </div>
            </div>
            <div class="ink-search-box">
              <div class="ink-search-field">
                ${svgIcon('zoom', 13, { accent: false })}
                <span class="ink-search-placeholder">설정 찾기…</span>
                <span class="ink-search-kbd ink-mono">${kSearch}</span>
              </div>
            </div>
            <div class="ink-nav-section-label">기능</div>
            ${NAV_FEATURES.map(renderNavItem).join('')}
            <div class="ink-nav-section-label">공통</div>
            ${NAV_COMMON.map(renderNavItem).join('')}
            <div class="ink-nav-spacer"></div>
            <div class="ink-nav-divider"></div>
            ${NAV_FOOTER.map(renderNavItem).join('')}
          </nav>
          <main class="ink-main">
            ${winControls}
            <div class="ink-page">${pageHtml}</div>
          </main>
        </div>
      </div>`;

    if (!capture) {
      root.querySelectorAll('[data-tab]').forEach((el) => {
        el.addEventListener('click', () => {
          const next = el.getAttribute('data-tab');
          if (PAGES[next]) renderApp(next, opts);
        });
      });
      root.querySelector('[data-toggle-theme]')?.addEventListener('click', () => {
        opts.theme = opts.theme === 'dark' ? 'light' : 'dark';
        renderApp(tabId, opts);
      });
      root.querySelector('[data-toggle-os]')?.addEventListener('click', () => {
        opts.os = opts.os === 'mac' ? 'win' : 'mac';
        renderApp(tabId, opts);
      });
      root.querySelector('[data-toggle-scale]')?.addEventListener('click', () => {
        opts.fontSize = opts.fontSize === 'large' ? 'normal' : 'large';
        renderApp(tabId, opts);
      });
    }
  }

  window.SHOOKSHOK_V6 = {
    mount(defaultTab = 'capture') {
      const sp = new URLSearchParams(window.location.search);
      const opts = {
        theme: sp.get('theme') === 'dark' ? 'dark' : 'light',
        os: sp.get('os') === 'mac' ? 'mac' : 'win',
        fontSize: sp.get('fontSize') === 'large' ? 'large' : 'normal',
        capture: sp.get('capture') === '1',
      };
      const tab = sp.get('tab') || defaultTab;
      renderApp(tab, opts);
    },
  };
})();
