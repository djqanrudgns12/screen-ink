(function () {
  'use strict';

  // ── 슉쇽 맞춤 아이콘 (packages/ink-ui/src/lib/icons/icons.js + timer) ──
  var ICONS = {
    region: [
      { tag: 'path', d: 'M4 8.5V6a2 2 0 0 1 2-2h2.5M15.5 4H18a2 2 0 0 1 2 2v2.5M20 15.5V18a2 2 0 0 1-2 2h-2.5M8.5 20H6a2 2 0 0 1-2-2v-2.5' },
      { tag: 'path', d: 'M12 9.25v5.5M9.25 12h5.5' },
      { tag: 'circle', role: 'accent', cx: 12, cy: 12, r: 1.6 }
    ],
    record: [
      { tag: 'circle', cx: 12, cy: 12, r: 8 },
      { tag: 'circle', role: 'danger', cx: 12, cy: 12, r: 3.4 }
    ],
    draw: [
      { tag: 'path', d: 'M15 4.2l4.8 4.8L10 18.8H5.2V14z' },
      { tag: 'path', d: 'M13 6.2l4.8 4.8' },
      { tag: 'path', d: 'M4.5 21c2.4 0 3.6-1.4 6-1.4s3.4 1.4 5.5 1.4c1.5 0 2.5-.5 3.5-1.2' },
      { tag: 'circle', role: 'accent', cx: 5.8, cy: 18.2, r: 1.4 }
    ],
    zoom: [
      { tag: 'circle', cx: 10.5, cy: 10.5, r: 6.5 },
      { tag: 'path', d: 'M15.5 15.5L20 20' },
      { tag: 'path', d: 'M10.5 8v5M8 10.5h5' },
      { tag: 'circle', role: 'accent', cx: 10.5, cy: 10.5, r: 1.5 }
    ],
    pin: [
      { tag: 'path', d: 'M14.5 4l5.5 5.5-2 2-1.5-.5-3.5 3.5.5 2-1.5 1.5-4.5-4.5 1.5-1.5 2 .5 3.5-3.5-.5-1.5z' },
      { tag: 'path', d: 'M8.5 15.5L4 20' }
    ],
    timer: [
      { tag: 'path', d: 'M9.5 3.5h5M12 3.5v2.2' },
      { tag: 'circle', cx: 12, cy: 13.5, r: 7.2 },
      { tag: 'path', d: 'M12 13.5V9.5M12 13.5l2.8 1.6' },
      { tag: 'circle', role: 'accent', cx: 12, cy: 13.5, r: 1.3 }
    ],
    folder: [
      { tag: 'path', d: 'M3.5 7.5a2 2 0 0 1 2-2h4l2 2h7a2 2 0 0 1 2 2v7.5a2 2 0 0 1-2 2h-13a2 2 0 0 1-2-2z' },
      { tag: 'circle', role: 'accent', cx: 16.2, cy: 13.5, r: 1.4 }
    ],
    shortcuts: [
      { tag: 'rect', x: 2.75, y: 6, width: 18.5, height: 12, rx: 2.2 },
      { tag: 'circle', role: 'dot', cx: 6.5, cy: 10, r: 0.85 },
      { tag: 'circle', role: 'dot', cx: 10.1, cy: 10, r: 0.85 },
      { tag: 'circle', role: 'dot', cx: 13.9, cy: 10, r: 0.85 },
      { tag: 'circle', role: 'dot', cx: 17.5, cy: 10, r: 0.85 },
      { tag: 'path', d: 'M7.5 14.2h9' },
      { tag: 'circle', role: 'accent', cx: 17.5, cy: 14.2, r: 1.2 }
    ],
    settings: [
      { tag: 'path', d: 'M4 7.5h8.5M16.5 7.5H20M4 16.5h3.5M11.5 16.5H20' },
      { tag: 'circle', cx: 14.5, cy: 7.5, r: 2 },
      { tag: 'circle', cx: 9.5, cy: 16.5, r: 2 },
      { tag: 'circle', role: 'accent', cx: 14.5, cy: 7.5, r: 1.1 }
    ],
    'help-circle': [
      { tag: 'circle', cx: 12, cy: 12, r: 8.25 },
      { tag: 'path', d: 'M9.7 9.5a2.4 2.4 0 0 1 4.6.8c0 1.6-2.3 2-2.3 3.4' },
      { tag: 'circle', role: 'accent-or-dot', cx: 12, cy: 16.7, r: 1.35 }
    ],
    info: [
      { tag: 'circle', cx: 12, cy: 12, r: 8.25 },
      { tag: 'path', d: 'M12 11.2v4.8' },
      { tag: 'circle', role: 'accent-or-dot', cx: 12, cy: 8.2, r: 1.35 }
    ],
    search: [
      { tag: 'circle', cx: 10.5, cy: 10.5, r: 6.5 },
      { tag: 'path', d: 'M15.5 15.5L20 20' }
    ],
    warning: [
      { tag: 'path', d: 'M10.4 4.8L3.4 17a1.8 1.8 0 0 0 1.6 2.7h14a1.8 1.8 0 0 0 1.6-2.7l-7-12.2a1.8 1.8 0 0 0-3.2 0z' },
      { tag: 'path', d: 'M12 10v3.8' },
      { tag: 'circle', role: 'dot', cx: 12, cy: 16.7, r: 0.9 }
    ],
    'arrow-left': [{ tag: 'path', d: 'M15 6l-6 6 6 6' }],
    play: [{ tag: 'path', d: 'M8 6.5l9 5.5-9 5.5z' }],
    'chevron-down': [{ tag: 'path', d: 'M6 9l6 6 6-6' }],
    'chevron-right': [{ tag: 'path', d: 'M9 6l6 6-6 6' }],
    'window-minimize': [{ tag: 'path', d: 'M6 12h12' }],
    'window-maximize': [{ tag: 'rect', x: 5.5, y: 5.5, width: 13, height: 13, rx: 1.5 }],
    close: [{ tag: 'path', d: 'M6 6l12 12M18 6L6 18' }]
  };

  function iconSvg(name, size, opts) {
    var shapes = ICONS[name] || ICONS.settings;
    var accent = opts && opts.accent;
    var sw = size <= 16 ? 1.75 : 1.6;
    var body = shapes.map(function (s) {
      if (s.role === 'accent-or-dot') {
        var fill = accent ? 'var(--ink-accent-icon)' : 'currentColor';
        return '<circle cx="' + s.cx + '" cy="' + s.cy + '" r="' + s.r + '" fill="' + fill + '" stroke="none"/>';
      }
      if (s.role === 'accent') {
        if (!accent) return '';
        return '<circle cx="' + s.cx + '" cy="' + s.cy + '" r="' + s.r + '" fill="var(--ink-accent-icon)" stroke="none"/>';
      }
      if (s.role === 'danger') {
        var dfill = accent ? 'var(--ink-danger)' : 'currentColor';
        return '<circle cx="' + s.cx + '" cy="' + s.cy + '" r="' + s.r + '" fill="' + dfill + '" stroke="none"/>';
      }
      if (s.role === 'dot') {
        return '<circle cx="' + s.cx + '" cy="' + s.cy + '" r="' + s.r + '" fill="currentColor" stroke="none"/>';
      }
      if (s.tag === 'path') return '<path d="' + s.d + '"/>';
      if (s.tag === 'rect') return '<rect x="' + s.x + '" y="' + s.y + '" width="' + s.width + '" height="' + s.height + '" rx="' + (s.rx || 0) + '"/>';
      if (s.tag === 'circle') return '<circle cx="' + s.cx + '" cy="' + s.cy + '" r="' + s.r + '"/>';
      return '';
    }).join('');
    return '<svg width="' + size + '" height="' + size + '" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="' + sw + '" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">' + body + '</svg>';
  }

  // ── 11뷰 v5 사이드바 IA (스크롤 0, 한눈에 수용) ──
  var MENUS = [
    { id: 'capture', group: 'feature', label: '화면 캡처', icon: 'region', file: '01-capture.html' },
    { id: 'recording', group: 'feature', label: '화면 녹화', icon: 'record', file: '02-recording.html' },
    { id: 'draw', group: 'feature', label: '그리기·칠판', icon: 'draw', file: '03-draw-board.html' },
    { id: 'zoom', group: 'feature', label: '화면 확대', icon: 'zoom', file: '04-zoom.html' },
    { id: 'pin', group: 'feature', label: '클립보드 붙이기', icon: 'pin', file: '05-clipboard-pin.html' },
    { id: 'timer', group: 'feature', label: '타이머', icon: 'timer', file: '06-timer.html' },
    { id: 'storage', group: 'common', label: '파일·저장', icon: 'folder', file: '07-storage.html' },
    { id: 'shortcuts', group: 'common', label: '단축키', icon: 'shortcuts', file: '08-shortcuts.html' },
    { id: 'general', group: 'common', label: '일반', icon: 'settings', file: '09-general.html' },
    { id: 'guide', group: 'footer', label: '사용 설명서', icon: 'help-circle', file: '10-guide.html' },
    { id: 'about', group: 'footer', label: '정보', icon: 'info', file: '11-about.html' }
  ];

  // ── 칠판 10종 (실물 *-thumb.webp) ──
  var BOARD_TEMPLATES = [
    { id: 'white-dot', name: '도트 화이트', tone: 'light' },
    { id: 'white-frame', name: '실버 화이트', tone: 'light' },
    { id: 'paper-dot', name: '아이보리 도트', tone: 'light' },
    { id: 'paper-grid', name: '모눈 노트', tone: 'light' },
    { id: 'paper-ruled', name: '줄 노트', tone: 'light' },
    { id: 'green-chalk', name: '초록 칠판', tone: 'dark' },
    { id: 'green-wood', name: '원목 칠판', tone: 'dark' },
    { id: 'black-slate', name: '블랙 슬레이트', tone: 'dark' },
    { id: 'black-dot', name: '다크 도트', tone: 'dark' },
    { id: 'blue-dot', name: '네이비 도트', tone: 'dark' }
  ];

  // ── 확정 7종 클립보드 붙이기 테마 (pinThemes.js 01·02·03·05·06·07·10 1:1 일치) ──
  var PIN_THEMES = [
    { id: 'frosted-tahoe', num: '01', name: '프로스티드 타호', desc: '반투명 맥 글래스', accent: '#0A84FF', surface: '#F4F8FF', border: '#D7E2F0', ink: '#10141C', hasTopBar: false, hasWindowChrome: false },
    { id: 'obsidian-glass', num: '02', name: '옵시디언 글래스', desc: '다크 HUD 글래스', accent: '#FF9F0A', surface: '#171920', border: '#2D313D', ink: '#F5F7FA', hasTopBar: false, hasWindowChrome: false },
    { id: 'butter-note', num: '03', name: '버터 노트', desc: '크림 페이퍼 · 골드 바', accent: '#E58900', surface: '#FDF7E6', border: '#E4CE9C', ink: '#2A2216', hasTopBar: true, hasWindowChrome: false },
    { id: 'mist-slate', num: '05', name: '미스트 슬레이트', desc: '알루미늄 실버 새틴', accent: '#475569', surface: '#ECEFF4', border: '#C7D0DC', ink: '#18202C', hasTopBar: false, hasWindowChrome: false },
    { id: 'studio-window', num: '06', name: '스튜디오 윈도우', desc: '25px 미니 유틸리티 창', accent: '#FF9F0A', surface: '#F7F8FA', border: '#D8DCE3', ink: '#141518', hasTopBar: false, hasWindowChrome: true },
    { id: 'sage-botanical', num: '07', name: '세이지 보태니컬', desc: '차분한 세이지 그린', accent: '#2BA36B', surface: '#ECF4EE', border: '#C6DACB', ink: '#18271E', hasTopBar: false, hasWindowChrome: false },
    { id: 'lavender-mist', num: '10', name: '라벤더 미스트', desc: '소프트 라벤더 글래스', accent: '#7C5CFF', surface: '#F0ECFA', border: '#CFC6EA', ink: '#1D1829', hasTopBar: false, hasWindowChrome: false }
  ];

  // ── 타이머 4종 페이스 + 9/5/5 음원 (soundManifest.json 일치) ──
  var TIMER_FACES = [
    { id: 'aperture', name: '어퍼처', sub: '렌즈 조리개 원형', texDark: './assets/product/timer/aperture-bezel-dark.webp', texLight: './assets/product/timer/aperture-bezel-light.webp', circle: true },
    { id: 'flip', name: '스플릿 플립', sub: '180ms 카드 전환', texDark: './assets/product/timer/flap-chassis.webp', texLight: './assets/product/timer/flap-chassis.webp', circle: false },
    { id: 'vernier', name: '버니어', sub: '정밀 자 눈금 레일', texDark: './assets/product/timer/vernier-rail-dark.webp', texLight: './assets/product/timer/vernier-rail-light.webp', circle: false },
    { id: 'swiss', name: '스위스', sub: '아날로그 정밀 초침', texDark: './assets/product/timer/swiss-bezel.webp', texLight: './assets/product/timer/swiss-bezel.webp', circle: true }
  ];

  var TICK_SOUNDS = [
    ['clock-closeup', '기계식 시계'], ['flip-clack', '플랩 착지음'], ['small-tick', '작은 초침'],
    ['wall-clock', '벽시계'], ['woodblock', '우드블록'], ['metronome', '메트로놈'],
    ['soft-tap', '부드러운 톡'], ['water-drop', '작은 물방울'], ['button-click', '버튼 클릭']
  ];
  var WARNING_SOUNDS = [
    ['double-beep', '이중 비프'], ['time-signal', '라디오 시보'], ['soft-ding', '부드러운 딩'],
    ['chime-alert', '알림 멜로디'], ['pulse-tone', '경고 버저']
  ];
  var END_SOUNDS = [
    ['winning-chimes', '성공 차임'], ['clock-gong', '고전 시계 종'], ['counter-bell', '호출 벨'],
    ['singing-bowl', '싱잉볼'], ['triangle', '트라이앵글']
  ];

  // ── 사용 설명서 9종 (실사진 9장 1:1 매핑) ──
  var GUIDES = [
    {
      id: 'capture',
      title: '화면 캡처 · 찍기 3종',
      summary: '영역·창·전체를 정확하게 찍고 알림에서 포맷까지 고릅니다',
      keys: ['F1'],
      img: './assets/guides/guide-01-capture.webp',
      icon: 'region',
      settingMenu: 'capture',
      settingLabel: '화면 캡처 설정 열기',
      photoCaption: 'F1 영역 선택과 완료 프리뷰 카드 — 이번만 PNG·JPG 화질을 바꿔 저장할 수 있어요',
      steps: [
        '영역 찍기([[F1]]), 빠른 찍기([[F2]]), 창 바로 찍기([[⇧F2]]) 중 상황에 맞는 키를 누릅니다.',
        '마우스를 움직이면 버튼·표·창 경계를 자동으로 찾고, 휠을 굴려 범위를 넓히거나 좁힙니다.',
        '드래그 후 복사([[⌘C]]) 또는 저장([[⌘S]])을 누르고, 프리뷰 카드의 [파일로 저장 ▾]으로 형식을 바꿉니다.'
      ],
      tips: [
        '[[⌥]] 키를 누르는 동안에는 자동 경계 맞춤이 잠시 꺼져 1픽셀 단위로 미세 조절할 수 있습니다.',
        '지연 찍기를 쓰면 3·5·10초 뒤에 열려 있는 팝업 메뉴까지 놓치지 않고 찍을 수 있습니다.'
      ]
    },
    {
      id: 'annotate',
      title: '찍은 뒤 표시 · 붙이기',
      summary: '도형·모자이크·번호를 바로 얹고 복사하거나 화면에 붙입니다',
      keys: ['⌘', 'C'],
      img: './assets/guides/guide-02-annotate.webp',
      icon: 'region',
      settingMenu: 'capture',
      settingLabel: '캡처 후 동작 설정',
      photoCaption: '모자이크 가림·사각형 강조·캡처 붙이기 — 저장 전에도 화면 위 참고 카드로 바로 띄워 둡니다',
      steps: [
        '[[F1]]으로 범위를 확정한 뒤 아래 도구 막대에서 사각형·화살표·글자·모자이크를 고릅니다.',
        '가릴 개인정보는 모자이크로 문지르고, 강조할 숫자는 화살표나 번호 도장을 찍습니다.',
        'Enter 또는 [복사]로 바로 붙여 넣거나, [캡처 붙이기]로 작업 화면 위에 띄워 둡니다.'
      ],
      tips: [
        '색·굵기 단축키([[1]]~[[6]], [[ [ ]] / [[ ] ]])로 마우스 이동 없이 빠르게 조절할 수 있습니다.',
        '알림 프리뷰에서 [그리기]를 누르면 방금 찍은 영역 그대로 판서 모드로 이어집니다.'
      ]
    },
    {
      id: 'record',
      title: '화면 녹화 · 화질 최적화',
      summary: '원하는 구역만 가볍고 선명한 MP4 영상으로 남깁니다',
      keys: ['F3'],
      img: './assets/guides/guide-03-record.webp',
      icon: 'record',
      settingMenu: 'recording',
      settingLabel: '화면 녹화 설정 열기',
      photoCaption: '실시간 경과 막대·마이크 표시·분당 예상 용량(MP4 H.264 + AAC)',
      steps: [
        '[[F3]]을 누른 뒤 녹화할 구역이나 창, 또는 모니터 전체를 선택합니다.',
        '상단 다크 막대에서 경과 시간과 마이크 상태를 보며 필요할 때 [일시정지]를 누릅니다.',
        '[[F3]]을 다시 누르거나 [중지]를 누르면 MP4로 저장되고 알림에서 바로 열 수 있습니다.'
      ],
      tips: [
        '녹화 중에도 판서([[⌥1]])나 실시간 확대([[⌥2]])를 그대로 겹쳐 설명할 수 있습니다.',
        '설정 › 화면 녹화에서 고화질·표준·용량 절약과 최대 해상도(원본·1080p·720p)를 정합니다.'
      ]
    },
    {
      id: 'draw',
      title: '화면에 그리기 · 도형 보정',
      summary: '화면을 멈추고 펜·형광펜·0.5초 도형 보정으로 설명해요',
      keys: ['⌥', '1'],
      img: './assets/guides/guide-04-draw.webp',
      icon: 'draw',
      settingMenu: 'draw',
      settingLabel: '그리기·칠판 설정 열기',
      photoCaption: '0.5초 멈춤 도형 자동 정돈 · 나갈 때 필기 보관(⌥⇧1)으로 이어서 설명',
      steps: [
        '[[⌥1]]을 누르면 움직이던 화면이 그대로 멈추어 설명용 도화지가 됩니다.',
        '펜([[P]])·형광펜([[M]])·글자([[T]])를 쓰고 0.5초 멈추면 반듯한 사각형·원·화살표로 바뀝니다.',
        '[[⌥⇧1]]을 눌러 직전 판서를 다시 불러와 방금 적던 흐름 그대로 이어서 필기합니다.'
      ],
      tips: [
        '직선을 그을 땐 수평·수직 ±4° 이내에서 자동으로 곧은 선으로 반듯하게 정렬됩니다.',
        '그린 화면 그대로 [[⌘C]] 복사하거나 [[⌘S]] 파일로 저장해 공유할 수 있습니다.'
      ]
    },
    {
      id: 'board',
      title: '10종 칠판 · 스마트 고대비',
      summary: '밝은 5종·어두운 5종 칠판과 배경 맞춤 자동 펜 색을 씁니다',
      keys: ['⌥', '3'],
      img: './assets/guides/guide-05-board.webp',
      icon: 'draw',
      settingMenu: 'draw',
      settingLabel: '기본 칠판 고르기',
      photoCaption: '밝은 5종·어두운 5종 실물 칠판 템플릿 — 어두운 칠판엔 밝은 펜 색을 자동 추천',
      steps: [
        '[[⌥3]]을 누르면 설정한 기본 칠판이 화면 가득 펼쳐집니다.',
        '판서 중 [[W]](밝은 칠판)나 [[K]](어두운 칠판), 또는 칠판 피커로 10종 디자인을 즉시 전환합니다.',
        '배경이 바뀌어도 글자가 묻히지 않도록 어두운 배경엔 밝은 펜이 자동으로 골라집니다.'
      ],
      tips: [
        '모눈 노트·줄 노트는 수학·도식 판서에, 원목 칠판·블랙 슬레이트는 강의에 잘 어울립니다.',
        '설정 › 그리기·칠판에서 평소 가장 자주 여는 기본 칠판을 지정해 둘 수 있습니다.'
      ]
    },
    {
      id: 'zoom',
      title: '실시간 확대 · 원클릭 판서',
      summary: '움직이는 화면을 8×까지 확대하고 좌클릭 한 번으로 그려요',
      keys: ['⌥', '2'],
      img: './assets/guides/guide-06-zoom.webp',
      icon: 'zoom',
      settingMenu: 'zoom',
      settingLabel: '화면 확대 설정 열기',
      photoCaption: '마우스 휠 1×~8× 확대 · 좌클릭 즉시 화면 고정+판서 · 우클릭 실시간 확대 복귀',
      steps: [
        '[[⌥2]]를 누르면 커서 주변이 확대되며, 마우스 휠로 1×~8× 배율을 부드럽게 바꿉니다.',
        '확대한 자리에서 설명하려면 마우스 좌클릭 한 번으로 화면을 고정하고 바로 펜으로 그립니다.',
        '우클릭하면 임시 판서를 깨끗이 정리하고 움직이는 실시간 확대로 곧바로 돌아옵니다.'
      ],
      tips: [
        '[[⇧+휠]]을 돌리면 확대 배율 대신 확대 렌즈 아래의 웹문서나 코드가 스크롤됩니다.',
        '화면 우측 하단 작은 위치 지도(미니맵)로 현재 확대 위치와 배율을 한눈에 확인합니다.'
      ]
    },
    {
      id: 'pin',
      title: '클립보드 붙이기 · 7종 노트',
      summary: '복사한 메모·사진·색상 코드를 7가지 맥 감성 카드로 띄워 둡니다',
      keys: ['⌥', '5'],
      img: './assets/guides/guide-07-pin.webp',
      icon: 'pin',
      settingMenu: 'pin',
      settingLabel: '클립보드 붙이기 설정 열기',
      photoCaption: '확정 7종 디자인(타호·옵시디언·버터·스튜디오 등)과 ⌥6 전체 숨기기·보이기',
      steps: [
        '원하는 텍스트·이미지·색상 코드를 [[⌘C]]로 복사한 뒤 [[⌥5]]를 누릅니다.',
        '커서 위치에 뜬 카드를 끌어 옮기고, 카드 위에서 마우스 휠로 크기를 조절합니다.',
        '작업 화면을 가릴 땐 [[⌥6]]으로 붙인 항목 전체를 한 번에 숨겼다가 다시 꺼냅니다.'
      ],
      tips: [
        '디자인 적용 방식(하나로·차례대로·랜덤·종류별)과 조합 풀 프리셋을 고를 수 있습니다.',
        '우클릭 메뉴의 [복사]·[저장]은 테두리 액자를 씌웠더라도 원본 픽셀 그대로 보존됩니다.'
      ]
    },
    {
      id: 'timer',
      title: '타이머 4종 · 스튜디오 시계',
      summary: '수업·발표·집중 시간을 4가지 정밀 시계와 알림음으로 관리해요',
      keys: ['⌥', '4'],
      img: './assets/guides/guide-08-timer.webp',
      icon: 'timer',
      settingMenu: 'timer',
      settingLabel: '타이머 설정 열기',
      photoCaption: '어퍼처·스플릿 플립·버니어·스위스 4종 페이스와 음원·캡처 제외 옵션',
      steps: [
        '[[⌥4]]를 눌러 타이머 창을 열고, 상단에서 4종 시계 페이스 중 원하는 디자인을 고릅니다.',
        '제목과 안내 메모를 적고 프리셋 시간을 누르면 남은 시간에 맞춰 부드럽게 카운트합니다.',
        '창 크기를 줄이면 화면 구석에 조용히 띄워 두는 미니 위젯으로 자동 전환됩니다.'
      ],
      tips: [
        '틱 소리 9종, 종료 예고음 5종(5~60초 전), 종료음 5종을 설정에서 바로 미리 듣고 고릅니다.',
        '[캡처·녹화에서 숨기기]를 켜 두면 강의 녹화·캡처에 시계가 찍히지 않습니다.'
      ]
    },
    {
      id: 'shortcuts',
      title: '단축키 · 파일·권한 한눈에',
      summary: '단축키 충돌 안내와 macOS 권한 점검, 저장 형식을 바로 잡아요',
      keys: ['⇧', '/'],
      img: './assets/guides/guide-09-shortcuts-help.webp',
      icon: 'shortcuts',
      settingMenu: 'shortcuts',
      settingLabel: '단축키·점검 설정 열기',
      photoCaption: '실시간 단축키 충돌 감지 · 권한 3항목 점검 · ⌘K 설정·설명서 통합 찾기',
      steps: [
        '작업 중 [[?]] ([[⇧/]]) 키를 누르면 지금 쓸 수 있는 단축키 한 장 요약이 뜹니다.',
        '설정 › 일반 상단에서 화면 기록·손쉬운 사용·마이크 상태와 외장 키보드 F키를 점검합니다.',
        '설정 찾기는 [[⌘K]]로 단축키·옵션·사용 설명서를 키워드 하나로 바로 엽니다.'
      ],
      tips: [
        '단축키가 다른 앱과 겹치면 주황 점 알림과 함께 비어 있는 추천 키 3개를 즉시 제안합니다.',
        '문제 보고용 진단 묶음(.zip)에는 창 제목이나 캡처 이미지가 절대 포함되지 않습니다.'
      ]
    }
  ];

  // ── 단축키 슬롯 (catalog-v1.json 100% 반영, 준비 중 뱃지 0건) ──
  var SHORTCUT_DATA = {
    global: [
      {
        id: 'capture',
        title: '찍기 · 녹화',
        items: [
          { id: 'region', label: '영역 찍기', keys: ['F1'], conflict: false },
          { id: 'window', label: '빠른 찍기', keys: ['F2'], conflict: false },
          { id: 'record', label: '화면 녹화 시작·중지', keys: ['F3'], conflict: false },
          { id: 'last', label: '방금 범위 바로 찍기', keys: ['⇧', 'F1'], conflict: false },
          { id: 'active', label: '지금 창 바로 찍기', keys: ['⇧', 'F2'], conflict: false },
          { id: 'delay', label: '지연 찍기', keys: ['⌥', 'F1'], conflict: true, suggest: [['⌥', 'F4'], ['⌥', '⇧', 'F1'], ['Ctrl', '⌥', 'F1']] }
        ]
      },
      {
        id: 'tools',
        title: '화면 도구',
        items: [
          { id: 'draw', label: '화면에 그리기', keys: ['⌥', '1'], conflict: false },
          { id: 'zoom', label: '실시간 확대', keys: ['⌥', '2'], conflict: false },
          { id: 'board', label: '칠판 열기', keys: ['⌥', '3'], conflict: false },
          { id: 'topmost', label: '창 항상 위', keys: ['⌥', 'T'], conflict: false, windowsOnly: true }
        ]
      },
      {
        id: 'quick',
        title: '빠른 동작',
        items: [
          { id: 'timer', label: '타이머 열기', keys: ['⌥', '4'], conflict: false },
          { id: 'pin', label: '클립보드 붙이기', keys: ['⌥', '5'], conflict: false },
          { id: 'pinToggle', label: '붙인 항목 숨기기·보이기', keys: ['⌥', '6'], conflict: false },
          { id: 'restore', label: '방금 그리기 열기', keys: ['⌥', '⇧', '1'], conflict: false },
          { id: 'pause', label: '단축키 켜기·끄기', keys: ['⌥', '`'], conflict: false }
        ]
      }
    ],
    inapp: [
      {
        id: 'captureMode',
        title: '찍은 뒤 (캡처 중)',
        items: [
          { id: 'cCopy', label: '복사하고 끝내기', keys: ['⌘', 'C'] },
          { id: 'cSave', label: '저장', keys: ['⌘', 'S'] },
          { id: 'cPin', label: '캡처 붙이기', keys: ['⌘', 'V'] },
          { id: 'cQuick', label: '빠른 저장(바로 저장 폴더로)', keys: ['⇧', '⌘', 'S'] },
          { id: 'cMosaic', label: '모자이크 도구', keys: ['M'] }
        ]
      },
      {
        id: 'drawMode',
        title: '그리는 중 (판서·칠판)',
        items: [
          { id: 'dPen', label: '펜', keys: ['P'] },
          { id: 'dMarker', label: '형광펜', keys: ['M'] },
          { id: 'dText', label: '글자 넣기', keys: ['T'] },
          { id: 'dWhite', label: '밝은 칠판 전환·순환', keys: ['W'] },
          { id: 'dBlack', label: '어두운 칠판 전환·순환', keys: ['K'] },
          { id: 'dClear', label: '모두 지우기', keys: ['E'] },
          { id: 'dHelp', label: '단축키 한 장 보기', keys: ['⇧', '/'] }
        ]
      },
      {
        id: 'zoomMode',
        title: '확대 중',
        items: [
          { id: 'dZin', label: '확대 배율 높이기', keys: ['휠 ↑'] },
          { id: 'dZout', label: '확대 배율 낮추기', keys: ['휠 ↓'] },
          { id: 'dCenter', label: '커서를 화면 가운데로', keys: ['C'] },
          { id: 'zExit', label: '확대 끝내기', keys: ['Esc'] }
        ]
      }
    ]
  };

  // ── 통합 검색 색인 (11뷰 전 설정 + 사용 설명서 9종 + 별칭) ──
  var SEARCH_INDEX = [
    { menu: 'capture', title: '완료 프리뷰 카드 · 복사/저장 동작', group: '화면 캡처', keys: ['capture.toastDuration', '프리뷰', 'Enter'] },
    { menu: 'capture', title: '마우스 커서도 찍기 · 찰칵 소리', group: '화면 캡처', keys: ['커서', '셔터', '소리'] },
    { menu: 'capture', title: '지연 찍기 대기 시간 (3·5·10초)', group: '화면 캡처', keys: ['capture.delay', '지연', '타이머 캡처'] },
    { menu: 'capture', title: '빠른 캡처(F2) 대상·저장 위치', group: '화면 캡처', keys: ['F2', '활성 창', '별도 폴더'] },
    { menu: 'capture', title: '자동 영역 인식 · 찾지 않을 앱 제외', group: '화면 캡처', keys: ['자석', '경계', 'capture.excluded'] },
    { menu: 'recording', title: '녹화 화질 3단계 · 예상 용량 · 최대 해상도', group: '화면 녹화', keys: ['record.quality', '1080p', '720p', '화질'] },
    { menu: 'recording', title: '화면 녹화 초당 프레임(30/60fps) · 커서 포함', group: '화면 녹화', keys: ['record.fps', 'record.cursor', '프레임'] },
    { menu: 'recording', title: '마이크 함께 녹음 · 마이크 장치 선택', group: '화면 녹화', keys: ['record.mic', '소리', '오디오'] },
    { menu: 'draw', title: '펜 처음 색 · 처음 굵기 · 떨림 보정', group: '그리기·칠판', keys: ['draw.color', 'draw.width', '보정'] },
    { menu: 'draw', title: '0.5초 멈추면 도형으로 · 나가면 필기 보관', group: '그리기·칠판', keys: ['도형 보정', 'draw.keep', 'draw.startZoom'] },
    { menu: 'draw', title: '10종 칠판 템플릿 · 자동 펜 색 추천', group: '그리기·칠판', keys: ['board.defaultTemplate', '칠판', '고대비'] },
    { menu: 'zoom', title: '처음 확대 크기 · 따라가기 · 커서 모양 · 미니맵', group: '화면 확대', keys: ['zoom.startScale', 'zoom.follow', '위치 지도'] },
    { menu: 'zoom', title: '화면 공유 앱과 호환 모드', group: '화면 확대', keys: ['zoom.shareCompat', 'Windows', 'Zoom'], windowsOnly: true },
    { menu: 'pin', title: '클립보드 붙이기 7종 테마 · 혼합·종류별·액자', group: '클립보드 붙이기', keys: ['pin.theme', 'pin.themeMode', '노트'] },
    { menu: 'pin', title: '창 항상 위 테두리 두께 · 모두 풀기', group: '클립보드 붙이기', keys: ['topmost.border', 'Alt+T'], windowsOnly: true },
    { menu: 'timer', title: '타이머 4종 페이스(어퍼처·플립·버니어·스위스)', group: '타이머', keys: ['timer.defaultFace', '시계', '⌥4'] },
    { menu: 'timer', title: '타이머 글꼴 · 제목/설명 크기 · 화면 비율', group: '타이머', keys: ['timer.fontId', 'timer.layoutFocus'] },
    { menu: 'timer', title: '타이머 음량 · 틱 9종 · 예고 5종 · 종료 5종 · 캡처 제외', group: '타이머', keys: ['timer.tickSound', 'timer.excludeFromCapture', '소리'] },
    { menu: 'storage', title: '저장 폴더 · 날짜별 하위 폴더 · 파일 이름 규칙', group: '파일·저장', keys: ['output.folder', 'output.dateSubfolder', '파일 이름'] },
    { menu: 'storage', title: '저장 형식(PNG/JPG/WebP) · 화질 3단 · 1× 표준 크기', group: '파일·저장', keys: ['output.format', 'output.quality', 'output.scaleMode'] },
    { menu: 'storage', title: '최근 캡처 기록 보관 개수 · 기록 지우기', group: '파일·저장', keys: ['capture.historyMax', '히스토리'] },
    { menu: 'shortcuts', title: '단축키 프리셋 · 전역/인앱 변경 · 충돌 안내 · PDF', group: '단축키', keys: ['F1', 'F2', 'F3', '⌥4', '⌥5', 'PDF'] },
    { menu: 'general', title: '권한·F키 점검 · 글자 크기(보통/크게) · 테마 · 언어', group: '일반', keys: ['general.textScale', '화면 기록', '테마', '다크'] },
    { menu: 'general', title: '자동 업데이트 확인 · 설정 내보내기 · 초기화', group: '일반', keys: ['update.auto', '초기화', '기록 묶기'] },
    { menu: 'about', title: '버전 정보 · 업데이트 상태 · 개인정보 · 오픈소스', group: '정보', keys: ['1.0.0', '로컬 저장', '찰떡쌤'] }
  ].concat(GUIDES.map(function (g) {
    return { menu: 'guide', guideId: g.id, title: '사용 설명서: ' + g.title, group: '사용 설명서', keys: [g.summary] };
  }));

  var urlParams = new URLSearchParams(window.location.search);
  var CAPTURE_MODE = urlParams.get('capture') === '1';

  // ── 전 설정 live 인터랙티브 상태 ──
  var cfg = {
    'capture.result': 'copy',
    'capture.toastDuration': '5s',
    'capture.cursor': false,
    'capture.sound': false,
    'capture.delay': 3,
    'capture.quickMode': 'screen',
    'capture.quickResult': 'copy',
    'capture.quickFolder': '기본 저장 폴더와 같음',
    'capture.element': true,
    'capture.magnet': true,
    'capture.excluded': ['Discord', 'Slack'],
    'capture.historyMax': 20,

    'record.quality': 'standard',
    'record.maxResolution': '1080p',
    'record.fps': 30,
    'record.cursor': true,
    'record.mic': false,
    'record.micDevice': 'MacBook Pro 마이크(기본)',

    'draw.color': 'R',
    'draw.width': 4,
    'draw.smoothing': 'light',
    'draw.straighten': true,
    'draw.shapeOnHold': true,
    'draw.shapeApply': 'suggest',
    'draw.keep': true,
    'draw.esc': 'step',
    'draw.startZoom': 1.75,
    'draw.rightClickPan': true,
    'board.defaultTemplate': 'white-dot',
    'board.autoInkColor': true,

    'zoom.startScale': 1.2,
    'zoom.follow': 'pointer',
    'zoom.cursorStyle': 'brackets',
    'zoom.minimap': true,
    'zoom.shareCompat': false,

    'pin.themeMode': 'single',
    'pin.theme': 'frosted-tahoe',
    'pin.mixPool': ['frosted-tahoe', 'butter-note', 'sage-botanical', 'lavender-mist'],
    'pin.kindThemes': { text: 'butter-note', image: 'studio-window', color: 'frosted-tahoe' },
    'pin.imageFrame': 'auto',
    'pin.previewTab': 'text',
    'pin.mixIndex': 0,
    'pin.guardNotice': false,
    'topmost.border': 4,
    'topmost.sound': false,
    'topmost.count': 2,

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

    'output.folder': '~/Pictures/Shookshok',
    'output.dateSubfolder': false,
    'output.template': 'Shookshok_{yyyy}{MM}{dd}_{HH}{mm}{ss}',
    'output.format': 'png',
    'output.quality': 'balanced',
    'output.scaleMode': 'native',

    'shortcuts.scope': 'global',
    'shortcuts.preset': 'default',
    'shortcuts.collapsed': {},
    'shortcuts.fkeyChecked': true,

    'general.theme': urlParams.get('theme') === 'dark' ? 'dark' : 'light',
    'general.lang': 'ko',
    'general.autostart': true,
    'update.auto': true,
    'update.notice': '최신 버전 v1.0.0 사용 중',
    'diag.includeShortcuts': true
  };

  var state = {
    theme: urlParams.get('theme') === 'dark' ? 'dark' : 'light',
    fontSize: urlParams.get('fontSize') === 'large' ? 'large' : 'normal',
    os: urlParams.get('os') === 'windows' ? 'windows' : 'macos',
    activeMenu: 'capture',
    guideView: urlParams.get('detail') ? 'detail' : 'grid',
    activeGuideId: urlParams.get('detail') || 'capture',
    searchOpen: urlParams.get('search') === '1',
    searchQuery: urlParams.get('search') === '1' ? '화질' : '',
    toastMsg: ''
  };

  function esc(s) {
    return String(s == null ? '' : s)
      .replace(/&/g, '&amp;')
      .replace(/</g, '&lt;')
      .replace(/>/g, '&gt;')
      .replace(/"/g, '&quot;');
  }

  function modKey(k) {
    if (state.os === 'windows') {
      if (k === '⌘') return 'Ctrl';
      if (k === '⌥') return 'Alt';
      if (k === '⇧') return 'Shift';
    }
    return k;
  }

  function renderKeycaps(keys) {
    if (!keys || !keys.length) return '';
    return '<span class="ink-keycaps">' + keys.map(function (k) {
      return '<kbd class="ink-kbd">' + esc(modKey(k)) + '</kbd>';
    }).join('') + '</span>';
  }

  function formatInlineText(str) {
    var html = esc(str);
    html = html.replace(/\[\[([^\]]+)\]\]/g, function (_, tok) {
      var label = tok
        .replace(/⌘/g, modKey('⌘'))
        .replace(/⌥/g, modKey('⌥'))
        .replace(/⇧/g, modKey('⇧'));
      return '<kbd class="ink-inline-kbd">' + label + '</kbd>';
    });
    return html;
  }

  function playPreviewTone(freq) {
    try {
      var Ctx = window.AudioContext || window.webkitAudioContext;
      if (!Ctx) return;
      var ctx = new Ctx();
      var osc = ctx.createOscillator();
      var gain = ctx.createGain();
      osc.type = 'sine';
      osc.frequency.value = freq || 660;
      gain.gain.setValueAtTime(0.08, ctx.currentTime);
      gain.gain.exponentialRampToValueAtTime(0.001, ctx.currentTime + 0.14);
      osc.connect(gain);
      gain.connect(ctx.destination);
      osc.start();
      osc.stop(ctx.currentTime + 0.15);
    } catch (_) {}
  }

  function pageHead(title, sub, rightHtml) {
    return (
      '<header class="ink-page-head">' +
      '  <div class="ink-page-head-text">' +
      '    <h1 class="ink-page-title">' + esc(title) + '</h1>' +
      (sub ? '    <p class="ink-page-sub">' + esc(sub) + '</p>' : '') +
      '  </div>' +
      (rightHtml || '') +
      '</header>'
    );
  }

  function section(title, body, opts) {
    var tag = opts && opts.tag ? '<span class="ink-section-tag">' + esc(opts.tag) + '</span>' : '';
    var act = opts && opts.action ? '<button type="button" class="ink-section-action" data-cfg-action="' + esc(opts.actionId || '') + '">' + esc(opts.action) + '</button>' : '';
    return (
      '<section class="ink-section">' +
      '  <div class="ink-section-head">' +
      '    <h2 class="ink-section-title">' + esc(title) + tag + '</h2>' + act +
      '  </div>' +
      '  <div class="ink-group">' + body + '</div>' +
      '</section>'
    );
  }

  function row(label, sub, controlHtml, opts) {
    var isDep = opts && opts.dep;
    var disabled = opts && opts.disabled;
    var danger = opts && opts.danger;
    return (
      '<div class="ink-row-wrap' + (isDep ? ' is-dep' : '') + '"' + (disabled ? ' data-disabled="true"' : '') + '>' +
      '  <div class="ink-row" data-has-sub="' + (sub ? 'true' : 'false') + '">' +
      '    <div class="ink-row-main">' +
      '      <div class="ink-row-label-line"><span class="ink-row-label"' + (danger ? ' data-danger="true"' : '') + '>' + esc(label) + '</span>' + ((opts && opts.badge) ? '<span class="ink-badge-muted">' + esc(opts.badge) + '</span>' : '') + '</div>' +
      (sub ? '      <div class="ink-row-sub">' + esc(sub) + '</div>' : '') +
      '    </div>' +
      '    <div class="ink-row-control">' + controlHtml + '</div>' +
      '  </div>' +
      '</div>'
    );
  }

  function rowStack(label, sub, contentHtml, opts) {
    return (
      '<div class="ink-row-wrap">' +
      '  <div class="ink-row-stack">' +
      '    <div class="ink-row-stack-top">' +
      '      <div class="ink-row-main">' +
      '        <div class="ink-row-label-line"><span class="ink-row-label">' + esc(label) + '</span></div>' +
      (sub ? '        <div class="ink-row-sub">' + esc(sub) + '</div>' : '') +
      '      </div>' +
      ((opts && opts.rightHtml) ? '<div class="ink-row-control">' + opts.rightHtml + '</div>' : '') +
      '    </div>' +
      contentHtml +
      '  </div>' +
      '</div>'
    );
  }

  function ctrlToggle(key, label) {
    var on = Boolean(cfg[key]);
    return '<button type="button" class="ink-switch" role="switch" aria-checked="' + on + '" aria-label="' + esc(label) + '" data-toggle="' + esc(key) + '"><span class="ink-switch-thumb"></span></button>';
  }

  function ctrlSeg(key, options, customAttr) {
    return (
      '<div class="ink-seg" role="radiogroup">' +
      options.map(function (opt) {
        var val = opt[0];
        var txt = opt[1];
        var checked = String(cfg[key]) === String(val);
        return '<button type="button" class="ink-seg-btn" role="radio" aria-checked="' + checked + '" ' + (customAttr || ('data-set="' + esc(key) + '"')) + ' data-val="' + esc(val) + '">' + esc(txt) + '</button>';
      }).join('') +
      '</div>'
    );
  }

  function ctrlSelect(key, options) {
    return (
      '<select class="ink-select" data-select="' + esc(key) + '">' +
      options.map(function (opt) {
        var sel = String(cfg[key]) === String(opt[0]) ? ' selected' : '';
        return '<option value="' + esc(opt[0]) + '"' + sel + '>' + esc(opt[1]) + '</option>';
      }).join('') +
      '</select>'
    );
  }

  function ctrlRange(key, min, max, step, unit) {
    var val = cfg[key];
    return (
      '<div class="ink-range-wrap">' +
      '  <input class="ink-range" type="range" min="' + min + '" max="' + max + '" step="' + step + '" value="' + esc(val) + '" data-range="' + esc(key) + '" data-unit="' + esc(unit || '') + '"/>' +
      '  <span class="ink-num-pill">' + esc(val) + esc(unit || '') + '</span>' +
      '</div>'
    );
  }

  // ── 01 화면 캡처 ──
  function viewCapture() {
    var s1 =
      row('Enter · 더블클릭 하면', '범위를 확정한 뒤 바로 이어질 기본 동작이에요', ctrlSeg('capture.result', [['copy', '복사'], ['save', '저장'], ['both', '둘 다']])) +
      row('완료 프리뷰 카드', '우측 하단에 미리보기와 후속 동작을 띄워요 · 마우스를 올리면 멈춰요', ctrlSeg('capture.toastDuration', [['off', '끔'], ['3s', '3초'], ['5s', '5초'], ['10s', '10초'], ['15s', '15초'], ['stay', '직접 닫기']])) +
      row('마우스 커서도 찍기', '캡처 중 C 키로도 바로 켜고 끌 수 있어요', ctrlToggle('capture.cursor', '마우스 커서도 찍기')) +
      row('찰칵 소리', '화면이 찍혔을 때 짧은 효과음을 들려줘요', '<button type="button" class="ink-play-chip" data-sound-preview="580" title="찰칵 소리 미리듣기">' + iconSvg('play', 13) + '</button>' + ctrlToggle('capture.sound', '찰칵 소리')) +
      row('지연 찍기 대기 시간', modKey('⌥') + '+F1을 누른 뒤 실제로 찍힐 때까지 기다리는 시간이에요', ctrlSeg('capture.delay', [['3', '3초'], ['5', '5초'], ['10', '10초']]));

    var s2 =
      row('F2 눌렀을 때', '메뉴 막대까지 포함해 커서 주변이나 창을 즉시 찍어요', ctrlSeg('capture.quickMode', [['screen', '화면 전체'], ['active', '활성 창'], ['pick', '창 고르기']])) +
      row('완료 후 동작', '빠른 캡처가 끝나자마자 처리할 방식이에요', ctrlSeg('capture.quickResult', [['copy', '복사만'], ['save', '저장만'], ['both', '복사+저장']])) +
      row('빠른 캡처 저장 위치', cfg['capture.quickFolder'], '<button type="button" class="ink-btn" data-toast="빠른 캡처 폴더를 엽니다">열기</button><button type="button" class="ink-btn" data-toast="폴더 선택 창을 엽니다">바꾸기</button>');

    var chips = cfg['capture.excluded'].map(function (app, idx) {
      return '<span class="ink-tag-chip">' + esc(app) + '<button type="button" data-rm-excluded="' + idx + '" aria-label="제거">×</button></span>';
    }).join('');
    var s3 =
      row('세부 영역까지 찾기', '끄면 창 전체 테두리만 깔끔하게 찾아요', ctrlToggle('capture.element', '세부 영역까지 찾기')) +
      row('자동 맞춤', modKey('⌥') + ' 키를 누르는 동안에는 잠시 꺼져 1픽셀 단위로 고릅니다', ctrlToggle('capture.magnet', '자동 맞춤')) +
      rowStack('찾지 않을 앱', '인식이 느린 앱은 창 테두리만 빠르게 찾아요', '<div class="ink-chip-list">' + (chips || '<span style="font-size:var(--fs-xs);color:var(--ink-muted)">추가된 앱이 없어요</span>') + '</div>', {
        rightHtml: '<button type="button" class="ink-btn" data-add-excluded="true">추가</button>'
      });

    return (
      pageHead('화면 캡처', '찍는 순간의 동작·빠른 캡처(F2)·자동 경계 인식을 다룹니다') +
      '<div class="ink-page-body"><div class="ink-page-inner">' +
      section('결과 · 프리뷰', s1) +
      section('빠른 캡처 (F2)', s2) +
      section('자동 영역 인식', s3) +
      '</div></div>'
    );
  }

  // ── 02 화면 녹화 ──
  function viewRecording() {
    var estMap = {
      high: { 'original': '~118 MB/분', '1080p': '~68 MB/분', '720p': '~32 MB/분' },
      standard: { 'original': '~78 MB/분', '1080p': '~42 MB/분', '720p': '~21 MB/분' },
      compact: { 'original': '~46 MB/분', '1080p': '~26 MB/분', '720p': '~13 MB/분' }
    };
    var baseEst = (estMap[cfg['record.quality']] || estMap.standard)[cfg['record.maxResolution']] || '~42 MB/분';
    var fpsNote = Number(cfg['record.fps']) === 60 ? '60fps 기준 약 1.4배 용량' : '30fps MP4(H.264 + AAC)';

    var s1 =
      row('녹화 화질', '선명함과 파일 용량 사이의 균형을 골라요', ctrlSeg('record.quality', [['high', '선명하게'], ['standard', '표준'], ['compact', '가볍게']])) +
      row('최대 녹화 해상도', '4K 모니터에서도 1080p·720p로 알맞게 줄여 가볍게 저장해요', ctrlSeg('record.maxResolution', [['original', '원본 크기'], ['1080p', '1080p'], ['720p', '720p']])) +
      row('초당 프레임', '화면 움직임이 많은 영상에는 60fps가 부드러워요', ctrlSeg('record.fps', [['30', '30 fps'], ['60', '60 fps']])) +
      row('커서도 녹화', '영상 안에 마우스 화살표 움직임을 함께 담아요', ctrlToggle('record.cursor', '커서도 녹화')) +
      '<div class="ink-row-wrap"><div style="padding:10px 16px"><div class="ink-info-note"><span>현재 예상 용량 (' + esc(fpsNote) + ')</span><strong class="ink-mono" style="color:var(--ink-accent-text)">' + esc(baseEst) + '</strong></div></div></div>';

    var s2 =
      row('내 목소리 함께 녹음', '녹화 시작 시 선택한 마이크를 자동으로 함께 켭니다', ctrlToggle('record.mic', '내 목소리 함께 녹음')) +
      row('사용할 마이크', '장치가 연결되지 않았을 때는 기본 장치로 대체돼요', ctrlSelect('record.micDevice', [
        ['MacBook Pro 마이크(기본)', 'MacBook Pro 마이크(기본)'],
        ['USB 콘덴서 마이크', 'USB 콘덴서 마이크'],
        ['AirPods 핸즈프리', 'AirPods 핸즈프리']
      ]), { dep: true, disabled: !cfg['record.mic'] });

    return (
      pageHead('화면 녹화', '영상 화질·최대 해상도·프레임·마이크 입력을 설정합니다') +
      '<div class="ink-page-body"><div class="ink-page-inner">' +
      section('영상 · 화질', s1) +
      section('소리 · 마이크', s2) +
      '</div></div>'
    );
  }

  // ── 03 그리기·칠판 ──
  function viewDraw() {
    var swatches = [
      ['R', '#E5484D', '빨강'], ['Y', '#F2B705', '노랑'], ['G', '#2BA36B', '초록'],
      ['O', '#F97316', '주황'], ['B', '#2F6FED', '파랑'], ['L', '#84CC16', '연두'],
      ['W', '#FFFFFF', '흰색'], ['K', '#18181B', '검정']
    ].map(function (c) {
      var darkText = c[0] === 'W' || c[0] === 'Y' || c[0] === 'L';
      return '<button type="button" class="ink-swatch" data-set="draw.color" data-val="' + c[0] + '" data-selected="' + (cfg['draw.color'] === c[0]) + '" style="background:' + c[1] + ';color:' + (darkText ? '#141416' : '#FFFFFF') + '" title="' + c[2] + '">' + c[0] + '</button>';
    }).join('');

    var s1 =
      row('처음 색', '그리기나 주석을 처음 열었을 때 선택되는 펜 색이에요', '<div class="ink-color-swatches">' + swatches + '</div>') +
      row('처음 굵기', modKey('⌘') + '+휠로도 그리는 중 바로 키우고 줄여요', ctrlRange('draw.width', 1, 30, 1, ' px'));

    var s2 =
      row('떨림 보정', '마우스로 그릴 때 손 떨림을 부드럽게 다듬어 줘요', ctrlSeg('draw.smoothing', [['off', '끔'], ['light', '약'], ['strong', '강']])) +
      row('거의 곧은 선은 곧게', '수평·수직 ±4° 이내로 그으면 반듯하게 정렬해요', ctrlToggle('draw.straighten', '거의 곧은 선은 곧게')) +
      row('멈추면 도형으로', '사각형·원·화살표를 그린 뒤 0.5초 멈추면 정돈해요', ctrlToggle('draw.shapeOnHold', '멈추면 도형으로')) +
      row('도형 바꾸는 방식', '바로 바꿀지, 작은 버튼으로 확인한 뒤 바꿀지 골라요', ctrlSeg('draw.shapeApply', [['suggest', '묻고 바꾸기'], ['auto', '바로 바꾸기']]), { dep: true, disabled: !cfg['draw.shapeOnHold'] }) +
      row('나갈 때 필기 보관', modKey('⌥') + modKey('⇧') + '1로 방금 판서를 그대로 이어서 열 수 있어요', ctrlToggle('draw.keep', '나갈 때 필기 보관')) +
      row('Esc 키 동작', '한 단계씩(도구 해제→닫기) 또는 즉시 닫기 중 골라요', ctrlSeg('draw.esc', [['step', '한 단계씩'], ['exit', '바로 나가기']])) +
      row('처음 확대 배율', '그리기 중 처음 확대를 눌렀을 때 들어가는 기본 배율이에요', ctrlSelect('draw.startZoom', [['1.25', '1.25×'], ['1.5', '1.5×'], ['1.75', '1.75× (추천)'], ['2', '2.0×'], ['3', '3.0×'], ['4', '4.0×']])) +
      row('확대 중 오른쪽 클릭', '확대한 화면 위를 이동하거나 원클릭 확대로 부드럽게 돌아가요', ctrlToggle('draw.rightClickPan', '확대 중 오른쪽 클릭'));

    var boardCards = BOARD_TEMPLATES.map(function (b) {
      var sel = cfg['board.defaultTemplate'] === b.id;
      return (
        '<button type="button" class="ink-board-item" data-set="board.defaultTemplate" data-val="' + b.id + '" data-selected="' + sel + '">' +
        '  <div class="ink-board-thumb"><img src="./assets/product/boards/' + b.id + '-thumb.webp" alt="' + esc(b.name) + '"/></div>' +
        '  <span class="ink-board-name">' + esc(b.name) + '</span>' +
        '</button>'
      );
    }).join('');

    var s3 =
      rowStack('기본 칠판 템플릿 (10종)', '밝은 보드 5종과 어두운 칠판 5종 중 ' + modKey('⌥') + '3으로 펼칠 기본 배경이에요', '<div class="ink-board-grid">' + boardCards + '</div>') +
      row('배경에 맞춰 펜 색 자동 추천', '어두운 칠판엔 밝은 펜을, 밝은 칠판엔 짙은 펜을 자동으로 맞춥니다', ctrlToggle('board.autoInkColor', '배경에 맞춰 펜 색 자동 추천'));

    return (
      pageHead('그리기·칠판', '펜 스타일·손글씨 도형 보정·10종 칠판 배경을 맞춥니다') +
      '<div class="ink-page-body"><div class="ink-page-inner">' +
      section('펜 기본', s1) +
      section('보정 · 그리기 동작', s2) +
      section('칠판 (' + modKey('⌥') + '3)', s3) +
      '</div></div>'
    );
  }

  // ── 04 화면 확대 ──
  function viewZoom() {
    var cursorTiles = [
      ['brackets', '모서리 괄호'], ['ring', '동그라미 링'], ['drop', '물방울'], ['pill', '캡슐 알약'], ['pulse', '부드러운 파동']
    ].map(function (c) {
      var sel = cfg['zoom.cursorStyle'] === c[0];
      var glyph = {
        brackets: '<svg width="26" height="26" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8"><path d="M5 9V5h4M15 5h4v4M19 15v4h-4M9 19H5v-4"/><circle cx="12" cy="12" r="2" fill="var(--ink-accent-icon)" stroke="none"/></svg>',
        ring: '<svg width="26" height="26" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8"><circle cx="12" cy="12" r="7"/><circle cx="12" cy="12" r="1.8" fill="var(--ink-accent-icon)" stroke="none"/></svg>',
        drop: '<svg width="26" height="26" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8"><path d="M6 5l5.5 14 2.2-5.3L19 11.5z"/></svg>',
        pill: '<svg width="26" height="26" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8"><rect x="4" y="8.5" width="16" height="7" rx="3.5"/><circle cx="8" cy="12" r="1.5" fill="var(--ink-accent-icon)" stroke="none"/></svg>',
        pulse: '<svg width="26" height="26" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.6"><circle cx="12" cy="12" r="8.5" opacity=".45"/><circle cx="12" cy="12" r="4.5"/><circle cx="12" cy="12" r="1.6" fill="var(--ink-accent-icon)" stroke="none"/></svg>'
      }[c[0]];
      return '<button type="button" class="ink-tile" data-set="zoom.cursorStyle" data-val="' + c[0] + '" data-selected="' + sel + '">' + glyph + '<span style="font-size:11px;font-weight:500">' + c[1] + '</span></button>';
    }).join('');

    var s1 =
      row('처음 확대 크기', modKey('⌥') + '2를 눌렀을 때 시작하는 배율이에요 · 휠로 1×~8× 조절', ctrlSeg('zoom.startScale', [['1.2', '1.2×'], ['1.5', '1.5×'], ['1.8', '1.8×'], ['2', '2×'], ['2.5', '2.5×'], ['3', '3×']])) +
      row('화면 따라가기', '커서를 움직일 때 확대 화면이 따라오는 방식이에요', ctrlSeg('zoom.follow', [['pointer', '마우스 따라'], ['smooth', '부드럽게'], ['instant', '바로 이동']])) +
      rowStack('커서 강조 모양', '확대 중에 내 마우스 위치를 또렷이 보여 줘요', '<div class="ink-picker-grid-5">' + cursorTiles + '</div>') +
      row('위치 지도(미니맵)', '우측 하단에 전체 화면 중 보고 있는 위치를 작게 띄워요', ctrlToggle('zoom.minimap', '위치 지도 표시'));

    var s2 =
      '<div class="ink-row-wrap"><div style="padding:12px 16px;display:grid;gap:6px;font-size:var(--fs-sm);color:var(--ink-text-2)">' +
      '<div><strong>좌클릭</strong> · 화면을 고정한 채 즉시 펜 판서로 들어갑니다</div>' +
      '<div><strong>오른쪽 클릭</strong> · 판서를 정리하고 다시 움직이는 실시간 확대로 돌아옵니다</div>' +
      '<div><strong>' + formatInlineText('[[⇧+휠]]') + '</strong> · 배율 변경 대신 확대 창 아래 문서를 스크롤합니다</div>' +
      '</div></div>';

    var winBlock = state.os === 'windows'
      ? section('화면 공유 호환', row('화상 회의 앱과 호환 모드', 'Zoom·Teams 화면 공유에서 확대 화면이 어둡게 보이면 켜세요', ctrlToggle('zoom.shareCompat', '화면 공유 호환 모드')), { tag: 'WINDOWS' })
      : '';

    return (
      pageHead('화면 확대', '실시간 확대(' + modKey('⌥') + '2) · 원클릭 판서 전환·커서 강조를 다룹니다') +
      '<div class="ink-page-body"><div class="ink-page-inner">' +
      section('확대 화면 · 조작', s1) +
      section('원클릭 확대 판서 동작', s2) +
      winBlock +
      '</div></div>'
    );
  }

  // ── 05 클립보드 붙이기 (확정 7종 + 5키 + Windows 조건부 topmost) ──
  function viewPin() {
    var mode = cfg['pin.themeMode'];
    var pool = cfg['pin.mixPool'];
    var kindThemes = cfg['pin.kindThemes'];

    function findTheme(id) {
      return PIN_THEMES.filter(function (t) { return t.id === id; })[0] || PIN_THEMES[0];
    }

    var activeId = cfg['pin.theme'];
    if (mode === 'by-kind') activeId = kindThemes[cfg['pin.previewTab'] === 'alpha' ? 'image' : cfg['pin.previewTab']];
    else if (mode === 'mix-sequential' || mode === 'mix-random') activeId = pool[cfg['pin.mixIndex'] % pool.length] || cfg['pin.theme'];
    var previewTheme = findTheme(activeId);

    var themeTiles = PIN_THEMES.map(function (t) {
      var isSelected = (mode === 'single' && cfg['pin.theme'] === t.id) ||
        ((mode === 'mix-sequential' || mode === 'mix-random') && pool.indexOf(t.id) >= 0) ||
        (mode === 'by-kind' && activeId === t.id);
      return (
        '<button type="button" class="ink-pin-card" data-pin-card="' + t.id + '" data-selected="' + isSelected + '">' +
        '  <div class="ink-pin-swatch-bar" style="background:' + t.surface + ';border-color:' + t.border + ';color:' + t.ink + '">' +
        '    <span style="font:600 10px var(--ink-font-mono)">' + t.num + '</span>' +
        '    <span style="width:7px;height:7px;border-radius:99px;background:' + t.accent + '"></span>' +
        '  </div>' +
        '  <div style="font-size:12px;font-weight:600">' + esc(t.name) + '</div>' +
        '  <div style="font-size:11px;color:var(--ink-sub)">' + esc(t.desc) + '</div>' +
        '</button>'
      );
    }).join('');

    var extraPanel = '';
    if (mode === 'mix-sequential' || mode === 'mix-random') {
      extraPanel =
        '<div class="ink-pin-presets">' +
        '  <span style="font-size:var(--fs-xs);color:' + (cfg['pin.guardNotice'] ? 'var(--ink-accent-text)' : 'var(--ink-sub)') + '">' + (cfg['pin.guardNotice'] ? '혼합 모드에서는 최소 1개 이상의 디자인을 남겨야 해요' : '선택한 ' + pool.length + '종을 번갈아 띄워요 · 카드를 눌러 넣거나 뺍니다') + '</span>' +
        '  <div style="display:flex;gap:6px">' +
        '    <button type="button" class="ink-token-chip" data-pin-preset="all">전체 7종</button>' +
        '    <button type="button" class="ink-token-chip" data-pin-preset="light">라이트 6종</button>' +
        '    <button type="button" class="ink-token-chip" data-pin-preset="pastel">파스텔 4종</button>' +
        '  </div>' +
        '</div>';
    } else if (mode === 'by-kind') {
      var opts = PIN_THEMES.map(function (t) { return [t.id, t.num + ' ' + t.name]; });
      extraPanel =
        '<div class="ink-pin-kind-grid">' +
        '  <div style="display:flex;flex-direction:column;gap:4px"><span style="font-size:11px;color:var(--ink-sub)">텍스트 노트</span>' + ctrlSelect('pin.kindThemes.text', opts) + '</div>' +
        '  <div style="display:flex;flex-direction:column;gap:4px"><span style="font-size:11px;color:var(--ink-sub)">이미지·캡처</span>' + ctrlSelect('pin.kindThemes.image', opts) + '</div>' +
        '  <div style="display:flex;flex-direction:column;gap:4px"><span style="font-size:11px;color:var(--ink-sub)">색상 스워치</span>' + ctrlSelect('pin.kindThemes.color', opts) + '</div>' +
        '</div>';
    }

    var pTab = cfg['pin.previewTab'];
    var mockInner = '';
    if (pTab === 'text') {
      mockInner = '<div style="font-size:12.5px;line-height:1.5">' + modKey('⌥') + '5로 복사한 메모·색상·캡처를 화면 위에 바로 붙일 수 있어요.</div>';
    } else if (pTab === 'image' || pTab === 'alpha') {
      var noFrame = cfg['pin.imageFrame'] === 'none' && previewTheme.id !== 'studio-window';
      mockInner = '<div style="height:54px;border-radius:6px;background:' + (noFrame ? 'transparent' : 'rgba(128,128,128,0.16)') + ';display:grid;place-items:center;font-size:11.5px">' + (pTab === 'alpha' ? '투명 PNG (' + (noFrame ? '액자 없음' : '노트 액자') + ')' : '캡처 이미지 미리보기') + '</div>';
    } else {
      mockInner = '<div style="display:flex;align-items:center;gap:10px"><span style="width:28px;height:28px;border-radius:7px;background:#FF9F0A;border:1px solid rgba(0,0,0,0.12)"></span><div><div style="font:600 12px var(--ink-font-mono)">#FF9F0A</div><div style="font-size:11px;opacity:.75">rgb(255, 159, 10)</div></div></div>';
    }

    var chromeBar = previewTheme.hasWindowChrome
      ? '<div style="margin:-12px -14px 8px;padding:0 10px;height:22px;border-bottom:1px solid ' + previewTheme.border + ';background:rgba(128,128,128,0.08);display:flex;align-items:center;gap:5px"><span style="width:7px;height:7px;border-radius:99px;background:#FF5F57"></span><span style="width:7px;height:7px;border-radius:99px;background:#FEBC2E"></span><span style="width:7px;height:7px;border-radius:99px;background:#28C840"></span><span style="font:600 10px var(--ink-font-mono);margin-left:4px;opacity:.7">' + esc(previewTheme.name) + '</span></div>'
      : '<div style="display:flex;justify-content:space-between;align-items:center;margin-bottom:6px"><span style="font:600 10.5px var(--ink-font-mono);opacity:.78">' + esc(previewTheme.num + ' · ' + previewTheme.name) + '</span><span style="width:7px;height:7px;border-radius:99px;background:' + previewTheme.accent + '"></span></div>';

    var previewHtml =
      '<div class="ink-pin-stage">' +
      '  <div style="display:flex;justify-content:space-between;align-items:center;gap:8px;flex-wrap:wrap">' +
      ctrlSeg('pin.previewTab', [['text', '텍스트'], ['image', '이미지'], ['alpha', '투명 PNG'], ['color', '색상']]) +
      ((mode === 'mix-sequential' || mode === 'mix-random') ? '<button type="button" class="ink-btn" data-pin-next="true">다음 조합 보기 →</button>' : '<span class="ink-badge-muted">실시간 미리보기</span>') +
      '  </div>' +
      '  <div class="ink-pin-mock" style="background:' + previewTheme.surface + ';border:1px solid ' + previewTheme.border + ';color:' + previewTheme.ink + (previewTheme.hasTopBar ? ';border-top:3px solid ' + previewTheme.accent : '') + '">' +
      chromeBar + mockInner +
      '  </div>' +
      '</div>';

    var s1 =
      row('디자인 적용 방식', '단일 노트, 순서·랜덤 혼합, 또는 항목 종류별로 다르게 띄워요', ctrlSeg('pin.themeMode', [['single', '단일'], ['mix-sequential', '순차 혼합'], ['mix-random', '랜덤 혼합'], ['by-kind', '종류별']])) +
      rowStack('7종 맥 감성 노트 디자인', '원하는 디자인을 고르거나 혼합 목록을 구성하세요', '<div class="ink-pin-grid">' + themeTiles + '</div>' + extraPanel) +
      row('이미지 프레임', '스튜디오 윈도우 외 디자인에 캡처 이미지를 띄울 때 테두리를 둘지 정합니다', ctrlSeg('pin.imageFrame', [['auto', '자동'], ['theme', '노트 프레임'], ['none', '프레임 없음']])) +
      rowStack('붙인 카드 미리보기', '텍스트·이미지·투명 PNG·색상 카드가 실제 화면에 어떻게 뜨는지 확인하세요', previewHtml);

    var winTopmost = state.os === 'windows'
      ? section('창 항상 위 (Alt+T)', (
        row('고정한 창 테두리', '맨 위에 고정된 창 둘레를 색 선으로 구분해요', ctrlSeg('topmost.border', [['0', '끔'], ['2', '2px'], ['4', '4px'], ['6', '6px']])) +
        row('고정할 때 소리', '창을 맨 위에 고정하거나 풀 때 짧은 효과음을 냅니다', ctrlToggle('topmost.sound', '고정할 때 소리')) +
        row('지금 고정한 창', '현재 ' + cfg['topmost.count'] + '개 창이 위에 떠 있어요', '<button type="button" class="ink-btn" data-toast="고정한 창을 모두 풀었습니다">모두 풀기</button>')
      ), { tag: 'WINDOWS' })
      : '';

    return (
      pageHead('클립보드 붙이기', '복사한 메모·캡처·색상을 ' + modKey('⌥') + '5로 띄우고 ' + modKey('⌥') + '6으로 숨기고 끕니다') +
      '<div class="ink-page-body"><div class="ink-page-inner">' +
      section('노트 디자인 · 프레임 (7종)', s1) +
      winTopmost +
      '</div></div>'
    );
  }

  // ── 06 타이머 (세션 1 19키 누락 0%, 3섹션 묶음) ──
  function viewTimer() {
    var faceCards = TIMER_FACES.map(function (f) {
      var sel = cfg['timer.defaultFace'] === f.id;
      var tex = state.theme === 'dark' ? f.texDark : f.texLight;
      var overlay = f.id === 'swiss'
        ? '<svg viewBox="0 0 56 56" style="position:relative;z-index:1;width:56px;height:56px"><line x1="28" y1="28" x2="28" y2="14" stroke="#18181B" stroke-width="2.2" stroke-linecap="round"/><line x1="28" y1="28" x2="39" y2="22" stroke="#D9383E" stroke-width="1.6" stroke-linecap="round"/><circle cx="28" cy="28" r="2.5" fill="#D9383E"/></svg>'
        : '<span style="position:relative;z-index:1;font:600 11px var(--ink-font-mono);color:#FFF;background:rgba(16,17,20,0.68);padding:1px 5px;border-radius:4px">05:00</span>';
      return (
        '<button type="button" class="ink-tile" data-set="timer.defaultFace" data-val="' + f.id + '" data-selected="' + sel + '">' +
        '  <div class="ink-timer-face-thumb" style="border-radius:' + (f.circle ? '50%' : '10px') + '"><img src="' + tex + '" alt="' + esc(f.name) + '"/>' + overlay + '</div>' +
        '  <div style="font-size:12px;font-weight:600">' + esc(f.name) + '</div>' +
        '  <div style="font-size:11px;color:var(--ink-sub);text-align:center">' + esc(f.sub) + '</div>' +
        '</button>'
      );
    }).join('');

    var durChips = [['60', '1분'], ['180', '3분'], ['300', '5분'], ['600', '10분'], ['900', '15분'], ['1800', '30분']].map(function (d) {
      return '<button type="button" class="ink-seg-btn" role="radio" aria-checked="' + (Number(cfg['timer.defaultDurationSec']) === Number(d[0])) + '" data-set="timer.defaultDurationSec" data-val="' + d[0] + '">' + d[1] + '</button>';
    }).join('');

    var s1 =
      rowStack('기본 시계 모양', modKey('⌥') + '4를 눌렀을 때 열리는 4종 시계 페이스예요', '<div class="ink-timer-faces">' + faceCards + '</div>') +
      row('기본 제한 시간', '새 타이머 창을 열면 자동으로 채워지는 시간이에요', '<div class="ink-seg" role="radiogroup">' + durChips + '</div><span class="ink-num-pill">' + Math.round(cfg['timer.defaultDurationSec'] / 60) + '분</span>') +
      row('스위스 초침 움직임', '스위스 시계 초침을 매초 끊어 움직일지 부드럽게 흐를지 고릅니다', ctrlToggle('timer.swissStepMode', '스위스 초침 1초 스텝')) +
      row('캡처 · 녹화에서 숨기기', state.os === 'macos' ? '자체 캡처·녹화 제외 적용(외부 화면공유 앱은 제외되지 않을 수 있음)' : 'Windows 화면 캡처 및 녹화 보호를 타이머 창에 적용합니다', ctrlToggle('timer.excludeFromCapture', '캡처 · 녹화에서 숨기기'));

    var s2 =
      row('숫자 글꼴', '큰 화면에서도 가독성이 또렷한 시계 숫자 글꼴을 골라요', ctrlSelect('timer.fontId', [['mono', 'IBM Plex Mono'], ['paperlogy', 'Paperlogy'], ['freesentation', 'Freesentation'], ['system', '시스템 글꼴']])) +
      row('제목 크기', '타이머 위에 표시되는 활동 제목 배율 (80~160%)', ctrlRange('timer.titleScale', 80, 160, 5, '%')) +
      row('설명 크기', '시계 아래 안내 문구 배율 (80~180%)', ctrlRange('timer.noteScale', 80, 180, 5, '%')) +
      row('설명 정렬', '큰 화면이나 줄바꿈 문구에 맞춘 텍스트 정렬 방식이에요', ctrlSeg('timer.noteAlign', [['auto', '자동'], ['center', '가운데'], ['left', '왼쪽']])) +
      row('화면 비율', '타이머 창에서 시계와 안내 메모가 차지하는 비중이에요', ctrlSeg('timer.layoutFocus', [['balanced', '균형'], ['note', '설명 강조'], ['timer', '시계 강조']]));

    var s3 =
      row('음량 · 전체 음소거', '틱 소리·예고음·종료음 전체에 공통 적용되는 음량이에요', ctrlRange('timer.volume', 0, 100, 5, '%') + ctrlToggle('timer.muted', '음소거')) +
      row('초당 틱 소리', '매초 간격으로 정밀하게 울리는 초침 효과음이에요', '<div class="ink-sound-combo">' + ctrlSelect('timer.tickSound', TICK_SOUNDS) + '<button type="button" class="ink-play-chip" data-sound-preview="880" title="틱 음원 미리듣기">' + iconSvg('play', 13) + '</button>' + ctrlToggle('timer.tickEnabled', '초당 틱 소리') + '</div>', { dep: false, disabled: cfg['timer.muted'] }) +
      row('종료 예고 알림', '끝나기 몇 초 전부터 미리 알림음을 들려줄지 설정해요', '<div class="ink-sound-combo">' + ctrlSelect('timer.warningSound', WARNING_SOUNDS) + '<button type="button" class="ink-play-chip" data-sound-preview="740" title="예고 음원 미리듣기">' + iconSvg('play', 13) + '</button>' + ctrlToggle('timer.warningEnabled', '종료 예고 알림') + '</div>', { disabled: cfg['timer.muted'] }) +
      row('예고 시점 · 길이', '알림을 시작할 남은 시간과 울리는 길이예요', ctrlSelect('timer.warningLeadSec', [['5', '5초 전'], ['10', '10초 전'], ['20', '20초 전'], ['30', '30초 전'], ['60', '60초 전']]) + ctrlSelect('timer.warningDurationSec', [['0', '종료 시까지'], ['2', '2초간'], ['5', '5초간'], ['10', '10초간'], ['20', '20초간']]), { dep: true, disabled: cfg['timer.muted'] || !cfg['timer.warningEnabled'] }) +
      row('종료 알림', '시간이 00:00에 닿았을 때 울리는 마무리 종소리예요', '<div class="ink-sound-combo">' + ctrlSelect('timer.endSound', END_SOUNDS) + '<button type="button" class="ink-play-chip" data-sound-preview="523" title="종료 음원 미리듣기">' + iconSvg('play', 13) + '</button>' + ctrlToggle('timer.endEnabled', '종료 알림') + '</div>', { disabled: cfg['timer.muted'] });

    return (
      pageHead('타이머', '4종 스튜디오 시계(' + modKey('⌥') + '4)·글꼴·배치·정밀 오디오 알림을 설정합니다') +
      '<div class="ink-page-body"><div class="ink-page-inner">' +
      section('기본 시계 · 모양', s1) +
      section('화면 글꼴 · 배치', s2) +
      section('소리 · 알림', s3) +
      '</div></div>'
    );
  }

  // ── 07 파일·저장 ──
  function viewStorage() {
    var isPng = cfg['output.format'] === 'png';
    var ext = cfg['output.format'] === 'jpg' ? 'jpg' : 'png';
    var sampleName = cfg['output.template']
      .replace('{yyyy}', '2026')
      .replace('{MM}', '12')
      .replace('{dd}', '01')
      .replace('{HH}', '06')
      .replace('{mm}', '48')
      .replace('{ss}', '12')
      .replace('{n}', '1') + '.' + ext;

    var s1 =
      row('기본 저장 폴더', cfg['output.folder'], '<button type="button" class="ink-btn" data-toast="저장 폴더를 엽니다">열기</button><button type="button" class="ink-btn" data-toast="기본 저장 폴더 선택">바꾸기</button>') +
      row('날짜별 폴더에 정리', '저장할 때 YYYY-MM-DD 날짜 하위 폴더를 자동으로 만들어요', ctrlToggle('output.dateSubfolder', '날짜별 폴더에 정리')) +
      row('파일 이름 형식', '칩을 누르면 날짜·시각·순번 규칙이 바로 추가돼요',
        '<div class="ink-template-box">' +
        '  <input class="ink-input" type="text" value="' + esc(cfg['output.template']) + '" data-input="output.template"/>' +
        '  <div class="ink-token-chips">' +
        '    <button type="button" class="ink-token-chip" data-append-token="_{yyyy}{MM}{dd}">+날짜</button>' +
        '    <button type="button" class="ink-token-chip" data-append-token="_{HH}{mm}{ss}">+시각</button>' +
        '    <button type="button" class="ink-token-chip" data-append-token="_{n}">+순번</button>' +
        '  </div>' +
        '  <div class="ink-preview-path">→ ' + esc(sampleName) + '</div>' +
        '</div>');

    var s2 =
      row('이미지 저장 형식', '선명한 문서·화면에는 PNG, 사진·공유에는 가벼운 JPG를 추천해요', ctrlSeg('output.format', [['png', 'PNG'], ['jpg', 'JPG'], ['webp', 'WebP (예정)']])) +
      row('이미지 화질', isPng ? 'PNG는 항상 손실 없는 원본 화질로 저장돼요' : '저장 용량과 선명도 균형을 3단계로 골라요', ctrlSeg('output.quality', [['sharp', '선명하게'], ['balanced', '균형'], ['compact', '가볍게']]), { dep: true, disabled: isPng }) +
      row('고해상도 화면 크기', 'Retina(2×)·4K 모니터 캡처를 보기 크기(1×)로 줄여 용량을 아낄 수 있어요', ctrlSeg('output.scaleMode', [['native', '원본 해상도'], ['logical1x', '표준 크기 (1×)']])) +
      '<div class="ink-row-wrap"><div style="padding:10px 16px"><div class="ink-info-note"><span>클립보드 복사는 형식·크기 설정과 무관하게 언제나 100% 원본 화질로 복사돼요</span></div></div></div>';

    var s3 =
      row('최근 캡처 기록 보관', '툴바에서 이전 범위를 다시 불러올 최대 개수예요 (0은 기록 안 함)', ctrlSelect('capture.historyMax', [['0', '보관 안 함'], ['10', '최근 10개'], ['20', '최근 20개 (기본)'], ['50', '최근 50개']])) +
      row('지금 쌓인 최근 기록 비우기', '지금까지 보관된 영역 기록 목록만 비웁니다 (저장 파일은 유지)', '<button type="button" class="ink-btn" data-toast="최근 캡처 범위 기록을 비웠습니다">기록 지우기</button>');

    return (
      pageHead('파일·저장', '저장 위치·파일 이름·이미지 형식·화질·최근 기록을 관리합니다') +
      '<div class="ink-page-body"><div class="ink-page-inner">' +
      section('저장 위치 · 파일 이름', s1) +
      section('이미지 형식 · 화질', s2) +
      section('최근 캡처 보관', s3) +
      '</div></div>'
    );
  }

  // ── 08 단축키 ──
  function viewShortcuts() {
    var scope = cfg['shortcuts.scope'];
    var groups = SHORTCUT_DATA[scope] || SHORTCUT_DATA.global;

    var globalCount = state.os === 'windows' ? 15 : 14;
    var headerCtrl =
      '<div style="display:flex;align-items:center;gap:8px">' +
      '  <button type="button" class="ink-btn" data-toast="현재 OS 맞춤 단축키 한 장 PDF를 저장합니다">PDF로 받기</button>' +
      '  <div class="ink-seg" role="radiogroup">' +
      '    <button type="button" class="ink-seg-btn" role="radio" aria-checked="' + (scope === 'global') + '" data-set="shortcuts.scope" data-val="global">어디서나 ' + globalCount + '</button>' +
      '    <button type="button" class="ink-seg-btn" role="radio" aria-checked="' + (scope === 'inapp') + '" data-set="shortcuts.scope" data-val="inapp">화면 안 52</button>' +
      '  </div>' +
      '</div>';

    var toolbar =
      '<div class="ink-shortcut-toolbar">' +
      '  <div style="display:flex;align-items:center;gap:8px">' +
      '    <span style="font-size:var(--fs-sm);color:var(--ink-sub)">빠른 맞춤</span>' +
      ctrlSeg('shortcuts.preset', [['default', '슉쇽 기본'], ['macos', state.os === 'macos' ? '맥 표준 친화' : '한손 왼쪽 기준']]) +
      '  </div>' +
      '  <button type="button" class="ink-btn" data-toggle-all-groups="true">모두 접기·펼치기</button>' +
      '</div>';

    var conflictHtml = scope === 'global'
      ? '<div class="ink-conflict-banner">' +
        '  <div style="display:flex;align-items:center;gap:8px"><span class="ink-shortcut-dot"></span><span style="font-size:var(--fs-sm)"><strong>지연 찍기 (' + esc(modKey('⌥')) + ' F1)</strong> 키가 시스템 키와 겹쳐 추천 키 3개를 준비했어요</span></div>' +
        '  <div style="display:flex;align-items:center;gap:6px"><button type="button" class="ink-token-chip" data-toast="⌥F4로 바꿨습니다">⌥ F4</button><button type="button" class="ink-token-chip" data-toast="⌥⇧F1로 바꿨습니다">⌥ ⇧ F1</button><button type="button" class="ink-token-chip" data-toast="Ctrl+⌥+F1로 바꿨습니다">Ctrl ⌥ F1</button></div>' +
        '</div>'
      : '';

    var fkeyHtml = (state.os === 'macos' && scope === 'global')
      ? '<div class="ink-fkey-banner">' +
        '  <div><div style="font-size:var(--fs-sm);font-weight:600">기능 키(F1~F3) 바로 눌림 확인</div><div style="font-size:var(--fs-xs);color:var(--ink-sub);margin-top:2px">macOS 시스템 설정의 표준 기능 키가 켜져 있어 Fn 없이 바로 찍혀요</div></div>' +
        '  <span class="ink-status-pill" data-tone="ok">● 확인됨</span>' +
        '</div>'
      : '';

    var groupsHtml = groups.map(function (grp) {
      var collapsed = Boolean(cfg['shortcuts.collapsed'][grp.id]);
      var visibleItems = grp.items.filter(function (it) { return !(it.windowsOnly && state.os === 'macos'); });
      var rows = collapsed ? '' : visibleItems.map(function (it) {
        var dot = it.conflict ? '<span class="ink-shortcut-dot" title="키 겹침"></span>' : '';
        return (
          '<div class="ink-row-wrap">' +
          '  <div class="ink-row" style="min-height:44px;padding:8px 16px">' +
          '    <div class="ink-row-main"><div class="ink-row-label-line">' + dot + '<span class="ink-row-label">' + esc(it.label) + '</span></div></div>' +
          '    <div class="ink-row-control">' + renderKeycaps(it.keys) + '</div>' +
          '  </div>' +
          '</div>'
        );
      }).join('');
      return (
        '<section class="ink-section">' +
        '  <div class="ink-section-head">' +
        '    <button type="button" class="ink-section-title" style="border:0;background:none;padding:0;cursor:pointer" data-collapse-grp="' + grp.id + '">' + iconSvg(collapsed ? 'chevron-right' : 'chevron-down', 14) + ' ' + esc(grp.title) + ' <span class="ink-section-tag">' + visibleItems.length + '</span></button>' +
        '    <button type="button" class="ink-section-action" data-toast="' + esc(grp.title) + ' 단축키를 기본값으로 되돌렸습니다">기본값</button>' +
        '  </div>' +
        (collapsed ? '' : '<div class="ink-group">' + rows + '</div>') +
        '</section>'
      );
    }).join('');

    return (
      pageHead('단축키', '원하는 행을 누른 뒤 새 키를 입력하면 바뀌어요 · Esc 취소 · ⌫ 비우기', headerCtrl) +
      '<div class="ink-page-body"><div class="ink-page-inner">' +
      toolbar + conflictHtml + fkeyHtml + groupsHtml +
      '</div></div>'
    );
  }

  // ── 09 일반 ──
  function viewGeneral() {
    var checkRows = state.os === 'macos'
      ? (
        row('화면 기록', '켜짐 · 화면과 창을 선명하게 찍을 수 있어요', '<span class="ink-status-pill" data-tone="ok">● 준비됨</span><button type="button" class="ink-btn" data-toast="macOS 화면 기록 설정을 엽니다">열기</button>') +
        row('손쉬운 사용', '켜짐 · 창 경계 찾기와 전역 단축키가 동작해요', '<span class="ink-status-pill" data-tone="ok">● 준비됨</span><button type="button" class="ink-btn" data-toast="macOS 손쉬운 사용 설정을 엽니다">열기</button>') +
        row('마이크', '켜짐 · 화면 녹화에 내 목소리를 담을 수 있어요', '<span class="ink-status-pill" data-tone="ok">● 준비됨</span><button type="button" class="ink-btn" data-toast="macOS 마이크 권한 설정을 엽니다">열기</button>')
      )
      : (
        row('단축키·시작 점검', '등록 실패나 다른 앱과 겹친 전역 키가 없어요', '<span class="ink-status-pill" data-tone="ok">● 모두 정상</span><button type="button" class="ink-btn" data-menu-jump="shortcuts">확인</button>') +
        row('마이크 장치', '기본 녹음 장치가 정상 연결되어 있어요', '<span class="ink-status-pill" data-tone="ok">● 준비됨</span>')
      );

    var s1 = checkRows;
    var s2 =
      row('테마', '기기 설정에 맞추거나 밝게·어둡게로 고정할 수 있어요', ctrlSeg('general.theme', [['system', '기기 설정'], ['light', '밝게'], ['dark', '어둡게']])) +
      row('글자 크기', '고해상도·고배율 모니터에서 설정창과 설명서 글자를 키웁니다', ctrlSeg('general.textScale', [['normal', '보통 (14px)'], ['large', '크게 (16px)']])) +
      row('언어', '설정창·도구 막대·단축키 안내에 적용되는 언어예요', ctrlSeg('general.lang', [['ko', '한국어'], ['en', 'English']]));

    var s3 =
      row('로그인하면 실행', state.os === 'macos' ? '메뉴 막대에 조용히 켜져 언제든 단축키로 부릅니다' : '작업 표시줄 트레이에 조용히 켜져 있어요', ctrlToggle('general.autostart', '로그인하면 실행')) +
      row('첫 실행 안내', '핵심 기능 5장을 짧게 훑는 시작 카드를 다시 띄웁니다', '<button type="button" class="ink-btn" data-toast="첫 실행 안내 카드를 엽니다">다시 보기</button>') +
      row('자동 업데이트 확인', '시작 시와 1시간마다 조용히 새 버전만 확인합니다 (끄면 통신 0)', '<button type="button" class="ink-btn" data-check-update="true">지금 확인</button>' + ctrlToggle('update.auto', '자동 업데이트 확인'), { badge: cfg['update.notice'] });

    var s4 =
      row('설정 위치', '이 컴퓨터에만 안전하게 보관돼요 · settings.json', '<button type="button" class="ink-btn" data-toast="설정 폴더를 엽니다">열기</button>') +
      row('설정 옮기기', '내부 임시 상태와 기기 글꼴은 빼고 내 설정만 깔끔히 백업해요', '<button type="button" class="ink-btn" data-toast="설정을 JSON으로 내보냈습니다">내보내기</button><button type="button" class="ink-btn" data-toast="설정 JSON을 불러옵니다">가져오기</button>') +
      row('문제 보고용 기록 묶기', '7일 보관 기록·환경을 zip으로 묶어요 · 창 제목과 화면 그림은 절대 넣지 않아요', '<label style="display:inline-flex;align-items:center;gap:5px;font-size:var(--fs-xs);color:var(--ink-sub);cursor:pointer"><input type="checkbox" ' + (cfg['diag.includeShortcuts'] ? 'checked' : '') + ' data-toggle-chk="diag.includeShortcuts"/>단축키 포함</label><button type="button" class="ink-btn" data-toast="진단 기록 zip 파일을 만들었습니다">기록 묶기</button>') +
      row('모두 처음으로', '바꾼 단축키와 모든 설정이 기본값으로 돌아가요', '<button type="button" class="ink-btn ink-btn-danger" data-toast="초기화 확인 창을 엽니다">모두 처음으로</button>', { danger: true });

    return (
      pageHead('일반', '권한 상태 점검·화면 글자 크기·자동 실행·업데이트·데이터를 관리합니다') +
      '<div class="ink-page-body"><div class="ink-page-inner">' +
      section(state.os === 'macos' ? '권한 점검' : '상태 점검', s1, { action: '모두 준비됨' }) +
      section('모양 · 글자 크기', s2) +
      section('시작 · 업데이트', s3) +
      section('데이터 관리', s4) +
      '</div></div>'
    );
  }

  // ── 10 사용 설명서 (실사진 9장 카드 + 인페이지 상세 뷰) ──
  function viewGuide() {
    var guide = GUIDES.filter(function (g) { return g.id === state.activeGuideId; })[0] || GUIDES[0];

    var headHtml = pageHead(
      state.guideView === 'detail' ? guide.title : '사용 설명서',
      state.guideView === 'detail' ? guide.summary : (state.os === 'macos' ? 'macOS' : 'Windows') + ' 기준 핵심 순서와 실제 화면 이미지예요 · 카드를 눌러 자세히 보세요',
      state.guideView === 'detail'
        ? '<button type="button" class="ink-btn" id="v5-guide-back">' + iconSvg('arrow-left', 14) + ' 전체 목록</button>'
        : '<button type="button" class="ink-btn" data-toast="첫 실행 안내 카드를 엽니다">첫 실행 안내 다시 보기</button>'
    );

    var bodyHtml = '';
    if (state.guideView === 'detail') {
      bodyHtml =
        '<div class="ink-guide-detail">' +
        '  <div style="display:flex;align-items:center;justify-content:space-between;gap:12px;flex-wrap:wrap">' +
        '    <div style="display:inline-flex;align-items:center;gap:8px"><span class="ink-guide-icon-box">' + iconSvg(guide.icon, 17, { accent: true }) + '</span><span style="font:600 var(--fs-md) var(--ink-font-display)">실제 동작 한눈에 보기</span></div>' +
        renderKeycaps(guide.keys) +
        '  </div>' +
        '  <div class="ink-guide-photo-frame">' +
        '    <div class="ink-guide-photo-stage"><img src="' + guide.img + '" alt="' + esc(guide.title) + '"/></div>' +
        '    <div class="ink-guide-photo-caption"><span>' + esc(guide.photoCaption) + '</span><span class="ink-badge-muted">Retina 실기능 안내</span></div>' +
        '  </div>' +
        '  <div>' +
        '    <div style="font-size:var(--fs-xs);font-weight:600;color:var(--ink-sub);margin-bottom:8px">사용 순서</div>' +
        '    <ol class="ink-guide-steps">' +
        guide.steps.map(function (st, idx) {
          return '<li class="ink-guide-step"><span class="ink-guide-step-num">' + (idx + 1) + '</span><span>' + formatInlineText(st) + '</span></li>';
        }).join('') +
        '    </ol>' +
        '  </div>' +
        '  <div class="ink-guide-tips">' +
        '    <div style="font-size:var(--fs-xs);font-weight:600;color:var(--ink-text)">알아 두면 좋은 팁</div>' +
        guide.tips.map(function (tip) {
          return '<div>· ' + formatInlineText(tip) + '</div>';
        }).join('') +
        '  </div>' +
        '  <div style="display:flex;justify-content:space-between;align-items:center;gap:10px;padding-top:4px;border-top:1px solid var(--ink-hair);flex-wrap:wrap">' +
        '    <span style="font-size:var(--fs-xs);color:var(--ink-sub)">관련 설정을 바로 열어 세부 옵션을 바꿀 수 있어요</span>' +
        '    <div style="display:flex;gap:8px">' +
        '      <button type="button" class="ink-btn" data-menu-jump="' + esc(guide.settingMenu) + '">' + esc(guide.settingLabel) + '</button>' +
        '      <button type="button" class="ink-btn ink-btn-primary" data-toast="' + esc(guide.title) + ' 기능을 바로 실행합니다">' + iconSvg('play', 14) + ' 기능 바로 실행</button>' +
        '    </div>' +
        '  </div>' +
        '</div>';
    } else {
      bodyHtml =
        '<div class="ink-guide-grid">' +
        GUIDES.map(function (g) {
          return (
            '<button type="button" class="ink-guide-card" data-guide-id="' + g.id + '">' +
            '  <div class="ink-guide-card-thumb"><img src="' + g.img + '" alt="' + esc(g.title) + '"/></div>' +
            '  <div class="ink-guide-card-body">' +
            '    <div class="ink-guide-card-top"><h2 class="ink-guide-title">' + esc(g.title) + '</h2>' + renderKeycaps(g.keys) + '</div>' +
            '    <p class="ink-guide-desc">' + esc(g.summary) + '</p>' +
            '  </div>' +
            '</button>'
          );
        }).join('') +
        '</div>';
    }

    return headHtml + '<div class="ink-page-body"><div class="ink-page-inner">' + bodyHtml + '</div></div>';
  }

  // ── 11 정보 ──
  function viewAbout() {
    var hero =
      '<div class="ink-about-hero">' +
      '  <div style="display:flex;align-items:center;gap:14px">' +
      '    <img style="width:48px;height:48px;border-radius:11px" src="../../brand/official/Shookshok-icon-256.png" alt="슉쇽"/>' +
      '    <div>' +
      '      <div style="font:600 17px var(--ink-font-display)">슉쇽 (ShookShok)</div>' +
      '      <div style="font-size:var(--fs-sm);color:var(--ink-sub)">화면 찍기·녹화·그리기·칠판·확대·붙이기·타이머 · 제작 찰떡쌤</div>' +
      '    </div>' +
      '  </div>' +
      '  <span class="ink-badge-muted ink-mono">v1.0.0</span>' +
      '</div>';

    var s1 =
      row('업데이트 상태', cfg['update.notice'], '<button type="button" class="ink-btn" data-check-update="true">지금 확인</button>') +
      row('개인정보 · 로컬 우선', '설정과 캡처 기록은 이 컴퓨터에만 보관하며 외부 서버로 그림·제목을 보내지 않아요', '<span class="ink-status-pill" data-tone="ok">외부 전송 0</span>');

    var s2 =
      row('글꼴 (SIL OFL 1.1)', 'Freesentation · Paperlogy · IBM Plex Mono · Pretendard', '<span class="ink-badge-muted">SIL OFL 1.1</span>') +
      row('아이콘 · 그래픽', '슉쇽 스튜디오 맞춤 라인 아이콘 + 실물 칠판·타이머 텍스처', '<span class="ink-badge-muted">내장</span>') +
      row('핵심 오픈소스', 'Tauri · Svelte 5 · Rust · pdf-lib (MIT) · bits-ui', '<button type="button" class="ink-btn" data-toast="오픈소스 라이선스 전문을 엽니다">라이선스 보기</button>');

    return (
      pageHead('정보', '앱 버전·개인정보 원칙·글꼴 및 오픈소스 라이선스를 확인합니다', '<button type="button" class="ink-btn" data-menu-jump="guide">사용 설명서 보기</button>') +
      '<div class="ink-page-body"><div class="ink-page-inner">' +
      hero +
      section('업데이트 · 개인정보', s1) +
      section('글꼴 · 오픈소스 크레딧', s2) +
      '</div></div>'
    );
  }

  function renderActiveView() {
    switch (state.activeMenu) {
      case 'capture': return viewCapture();
      case 'recording': return viewRecording();
      case 'draw': return viewDraw();
      case 'zoom': return viewZoom();
      case 'pin': return viewPin();
      case 'timer': return viewTimer();
      case 'storage': return viewStorage();
      case 'shortcuts': return viewShortcuts();
      case 'general': return viewGeneral();
      case 'guide': return viewGuide();
      case 'about': return viewAbout();
      default: return viewCapture();
    }
  }

  function renderSidebar() {
    function navGroup(groupKey, title) {
      var items = MENUS.filter(function (m) { return m.group === groupKey; });
      return (
        '<div class="ink-nav-group">' +
        (title ? '<div class="ink-nav-group-label">' + esc(title) + '</div>' : '') +
        items.map(function (m) {
          var active = m.id === state.activeMenu;
          return (
            '<button type="button" class="ink-nav-item" data-menu="' + m.id + '" data-active="' + active + '">' +
            iconSvg(m.icon, 18, { accent: active }) +
            '<span class="ink-nav-label">' + esc(m.label) + '</span>' +
            '</button>'
          );
        }).join('') +
        '</div>'
      );
    }

    return (
      '<aside class="ink-sidebar">' +
      '  <div class="ink-brand">' +
      '    <img class="ink-brand-icon" src="../../brand/official/Shookshok-icon-256.png" alt="슉쇽"/>' +
      '    <div class="ink-brand-meta"><p class="ink-brand-name">슉쇽</p><p class="ink-brand-ver ink-mono">1.0.0</p></div>' +
      '  </div>' +
      '  <button type="button" class="ink-search-btn" id="v5-search-trigger">' +
      '    <span class="ink-search-btn-left">' + iconSvg('search', 15) + '<span class="ink-search-btn-text">설정 찾기</span></span>' +
      '    <span class="ink-search-kbd ink-mono">' + (state.os === 'macos' ? '⌘K' : 'Ctrl+K') + '</span>' +
      '  </button>' +
      '  <div class="ink-nav-scroll">' +
      navGroup('feature', '기능') +
      navGroup('common', '공통') +
      '  </div>' +
      '  <div class="ink-nav-footer">' +
      navGroup('footer', '') +
      '  </div>' +
      '</aside>'
    );
  }

  function renderSearchModal() {
    var q = state.searchQuery.trim().toLowerCase();
    var hits = SEARCH_INDEX.filter(function (it) {
      if (it.windowsOnly && state.os === 'macos') return false;
      if (!q) return true;
      var hay = (it.title + ' ' + it.group + ' ' + it.keys.join(' ')).toLowerCase();
      return hay.indexOf(q) >= 0;
    }).slice(0, 8);

    return (
      '<div class="ink-search-overlay" id="v5-search-overlay"' + (state.searchOpen ? '' : ' hidden') + '>' +
      '  <div class="ink-search-modal" role="dialog" aria-label="설정 및 사용 설명서 찾기">' +
      '    <div class="ink-search-input-row">' +
      iconSvg('search', 16) +
      '      <input type="text" class="ink-search-input" id="v5-search-input" placeholder="설정 이름, 화질, 타이머, 단축키 검색…" value="' + esc(state.searchQuery) + '"/>' +
      '      <kbd class="ink-kbd">Esc</kbd>' +
      '    </div>' +
      '    <div class="ink-search-results">' +
      (hits.length
        ? hits.map(function (h, i) {
          return (
            '<button type="button" class="ink-search-item" data-search-pick="' + esc(h.menu) + '" data-search-guide="' + esc(h.guideId || '') + '" data-active="' + (i === 0) + '">' +
            '  <span style="font-size:var(--fs-sm);font-weight:500">' + esc(h.title) + '</span>' +
            '  <span class="ink-badge-muted">' + esc(h.group) + '</span>' +
            '</button>'
          );
        }).join('')
        : '<div style="padding:18px;text-align:center;font-size:var(--fs-sm);color:var(--ink-sub)">일치하는 설정이나 설명서가 없어요</div>') +
      '    </div>' +
      '  </div>' +
      '</div>'
    );
  }

  function mount(pageId) {
    state.activeMenu = urlParams.get('menu') || pageId || 'capture';
    cfg['general.theme'] = state.theme;
    cfg['general.textScale'] = state.fontSize;
    document.documentElement.setAttribute('data-theme', state.theme);
    document.documentElement.setAttribute('data-font-size', state.fontSize);
    if (CAPTURE_MODE) document.body.classList.add('is-capture-mode');

    var root = document.getElementById('app');
    if (!root) return;

    function draw() {
      var bar =
        '<div class="ink-proto-bar">' +
        '  <div class="ink-proto-left">' +
        '    <strong>슉쇽 v5 · Studio</strong>' +
        '    <button type="button" class="ink-proto-pill" data-act="theme-light" data-active="' + (state.theme === 'light') + '">라이트</button>' +
        '    <button type="button" class="ink-proto-pill" data-act="theme-dark" data-active="' + (state.theme === 'dark') + '">다크</button>' +
        '    <button type="button" class="ink-proto-pill" data-act="font-normal" data-active="' + (state.fontSize === 'normal') + '">보통 14</button>' +
        '    <button type="button" class="ink-proto-pill" data-act="font-large" data-active="' + (state.fontSize === 'large') + '">크게 16</button>' +
        '    <button type="button" class="ink-proto-pill" data-act="os-macos" data-active="' + (state.os === 'macos') + '">macOS</button>' +
        '    <button type="button" class="ink-proto-pill" data-act="os-windows" data-active="' + (state.os === 'windows') + '">Windows</button>' +
        '  </div>' +
        '  <div class="ink-proto-right">' +
        (state.toastMsg ? '<span style="font-size:11px;color:#3DD68C;margin-right:6px">' + esc(state.toastMsg) + '</span>' : '') +
        '    <button type="button" class="ink-proto-pill" data-act="open-search">' + (state.os === 'macos' ? '⌘K' : 'Ctrl+K') + ' 찾기</button>' +
        '  </div>' +
        '</div>';

      var win =
        '<div class="ink-settings-win">' +
        renderSidebar() +
        '  <main class="ink-main">' +
        '    <div class="ink-win-controls">' +
        '      <button type="button" class="ink-win-btn" aria-label="최소화">' + iconSvg('window-minimize', 14) + '</button>' +
        '      <button type="button" class="ink-win-btn" aria-label="최대화">' + iconSvg('window-maximize', 13) + '</button>' +
        '      <button type="button" class="ink-win-btn" aria-label="닫기">' + iconSvg('close', 14) + '</button>' +
        '    </div>' +
        renderActiveView() +
        '  </main>' +
        renderSearchModal() +
        '</div>';

      root.innerHTML = '<div class="ink-stage">' + bar + win + '</div>';
      bindEvents();
    }

    function bindEvents() {
      root.querySelectorAll('[data-menu]').forEach(function (el) {
        el.addEventListener('click', function () {
          state.activeMenu = el.getAttribute('data-menu');
          if (state.activeMenu !== 'guide') state.guideView = 'grid';
          draw();
        });
      });

      root.querySelectorAll('[data-menu-jump]').forEach(function (el) {
        el.addEventListener('click', function () {
          state.activeMenu = el.getAttribute('data-menu-jump');
          if (state.activeMenu === 'guide') state.guideView = 'grid';
          draw();
        });
      });

      root.querySelectorAll('[data-act]').forEach(function (el) {
        el.addEventListener('click', function () {
          var a = el.getAttribute('data-act');
          if (a === 'theme-light') { state.theme = 'light'; cfg['general.theme'] = 'light'; }
          if (a === 'theme-dark') { state.theme = 'dark'; cfg['general.theme'] = 'dark'; }
          if (a === 'font-normal') { state.fontSize = 'normal'; cfg['general.textScale'] = 'normal'; }
          if (a === 'font-large') { state.fontSize = 'large'; cfg['general.textScale'] = 'large'; }
          if (a === 'os-macos') state.os = 'macos';
          if (a === 'os-windows') state.os = 'windows';
          if (a === 'open-search') { state.searchOpen = true; }
          document.documentElement.setAttribute('data-theme', state.theme);
          document.documentElement.setAttribute('data-font-size', state.fontSize);
          draw();
        });
      });

      root.querySelectorAll('[data-toggle]').forEach(function (el) {
        el.addEventListener('click', function () {
          var k = el.getAttribute('data-toggle');
          cfg[k] = !cfg[k];
          draw();
        });
      });

      root.querySelectorAll('[data-toggle-chk]').forEach(function (el) {
        el.addEventListener('change', function () {
          var k = el.getAttribute('data-toggle-chk');
          cfg[k] = el.checked;
        });
      });

      root.querySelectorAll('[data-set]').forEach(function (el) {
        el.addEventListener('click', function () {
          var k = el.getAttribute('data-set');
          var v = el.getAttribute('data-val');
          if (k === 'record.fps' || k === 'capture.delay' || k === 'timer.defaultDurationSec' || k === 'topmost.border') {
            cfg[k] = Number(v);
          } else if (k === 'zoom.startScale' || k === 'draw.startZoom') {
            cfg[k] = Number(v);
          } else {
            cfg[k] = v;
          }
          if (k === 'general.theme' && (v === 'light' || v === 'dark')) {
            state.theme = v;
            document.documentElement.setAttribute('data-theme', state.theme);
          }
          if (k === 'general.textScale') {
            state.fontSize = v;
            document.documentElement.setAttribute('data-font-size', state.fontSize);
          }
          draw();
        });
      });

      root.querySelectorAll('[data-select]').forEach(function (el) {
        el.addEventListener('change', function () {
          var k = el.getAttribute('data-select');
          var v = el.value;
          if (k === 'pin.kindThemes.text') cfg['pin.kindThemes'].text = v;
          else if (k === 'pin.kindThemes.image') cfg['pin.kindThemes'].image = v;
          else if (k === 'pin.kindThemes.color') cfg['pin.kindThemes'].color = v;
          else if (k === 'capture.historyMax' || k === 'timer.warningLeadSec' || k === 'timer.warningDurationSec') cfg[k] = Number(v);
          else if (k === 'draw.startZoom') cfg[k] = Number(v);
          else cfg[k] = v;
          draw();
        });
      });

      root.querySelectorAll('[data-range]').forEach(function (el) {
        el.addEventListener('input', function () {
          var k = el.getAttribute('data-range');
          cfg[k] = Number(el.value);
          var pill = el.parentElement.querySelector('.ink-num-pill');
          if (pill) pill.textContent = el.value + (el.getAttribute('data-unit') || '');
        });
      });

      root.querySelectorAll('[data-pin-card]').forEach(function (el) {
        el.addEventListener('click', function () {
          var id = el.getAttribute('data-pin-card');
          var mode = cfg['pin.themeMode'];
          cfg['pin.guardNotice'] = false;
          if (mode === 'single') {
            cfg['pin.theme'] = id;
          } else if (mode === 'mix-sequential' || mode === 'mix-random') {
            var pool = cfg['pin.mixPool'].slice();
            var idx = pool.indexOf(id);
            if (idx >= 0) {
              if (pool.length <= 1) {
                cfg['pin.guardNotice'] = true;
              } else {
                pool.splice(idx, 1);
                cfg['pin.mixPool'] = pool;
              }
            } else {
              pool.push(id);
              cfg['pin.mixPool'] = pool;
            }
          } else if (mode === 'by-kind') {
            var pk = cfg['pin.previewTab'] === 'alpha' ? 'image' : cfg['pin.previewTab'];
            cfg['pin.kindThemes'][pk] = id;
          }
          draw();
        });
      });

      root.querySelectorAll('[data-pin-preset]').forEach(function (el) {
        el.addEventListener('click', function () {
          var p = el.getAttribute('data-pin-preset');
          cfg['pin.guardNotice'] = false;
          if (p === 'all') cfg['pin.mixPool'] = PIN_THEMES.map(function (t) { return t.id; });
          if (p === 'light') cfg['pin.mixPool'] = PIN_THEMES.filter(function (t) { return t.id !== 'obsidian-glass'; }).map(function (t) { return t.id; });
          if (p === 'pastel') cfg['pin.mixPool'] = ['frosted-tahoe', 'butter-note', 'sage-botanical', 'lavender-mist'];
          draw();
        });
      });

      root.querySelectorAll('[data-pin-next]').forEach(function (el) {
        el.addEventListener('click', function () {
          cfg['pin.mixIndex'] = cfg['pin.mixIndex'] + 1;
          draw();
        });
      });

      root.querySelectorAll('[data-append-token]').forEach(function (el) {
        el.addEventListener('click', function () {
          cfg['output.template'] = cfg['output.template'] + el.getAttribute('data-append-token');
          draw();
        });
      });

      root.querySelectorAll('[data-input]').forEach(function (el) {
        el.addEventListener('change', function () {
          cfg[el.getAttribute('data-input')] = el.value;
          draw();
        });
      });

      root.querySelectorAll('[data-rm-excluded]').forEach(function (el) {
        el.addEventListener('click', function () {
          var idx = Number(el.getAttribute('data-rm-excluded'));
          cfg['capture.excluded'].splice(idx, 1);
          draw();
        });
      });

      root.querySelectorAll('[data-add-excluded]').forEach(function (el) {
        el.addEventListener('click', function () {
          var candidates = ['Discord', 'Slack', 'KakaoTalk', 'Zoom', 'Notion'];
          for (var i = 0; i < candidates.length; i++) {
            if (cfg['capture.excluded'].indexOf(candidates[i]) < 0) {
              cfg['capture.excluded'].push(candidates[i]);
              break;
            }
          }
          draw();
        });
      });

      root.querySelectorAll('[data-collapse-grp]').forEach(function (el) {
        el.addEventListener('click', function () {
          var gid = el.getAttribute('data-collapse-grp');
          cfg['shortcuts.collapsed'][gid] = !cfg['shortcuts.collapsed'][gid];
          draw();
        });
      });

      root.querySelectorAll('[data-toggle-all-groups]').forEach(function (el) {
        el.addEventListener('click', function () {
          var list = SHORTCUT_DATA[cfg['shortcuts.scope']] || [];
          var anyOpen = list.some(function (g) { return !cfg['shortcuts.collapsed'][g.id]; });
          list.forEach(function (g) { cfg['shortcuts.collapsed'][g.id] = anyOpen; });
          draw();
        });
      });

      root.querySelectorAll('[data-sound-preview]').forEach(function (el) {
        el.addEventListener('click', function () {
          playPreviewTone(Number(el.getAttribute('data-sound-preview')));
          state.toastMsg = '미리듣기 재생됨';
          draw();
        });
      });

      root.querySelectorAll('[data-check-update]').forEach(function (el) {
        el.addEventListener('click', function () {
          cfg['update.notice'] = '방금 확인 · 최신 v1.0.0 사용 중';
          state.toastMsg = '업데이트 확인 완료';
          draw();
        });
      });

      root.querySelectorAll('[data-toast]').forEach(function (el) {
        el.addEventListener('click', function () {
          state.toastMsg = el.getAttribute('data-toast');
          draw();
        });
      });

      root.querySelectorAll('[data-guide-id]').forEach(function (el) {
        el.addEventListener('click', function () {
          state.activeGuideId = el.getAttribute('data-guide-id');
          state.guideView = 'detail';
          draw();
        });
      });

      var backBtn = root.querySelector('#v5-guide-back');
      if (backBtn) {
        backBtn.addEventListener('click', function () {
          state.guideView = 'grid';
          draw();
        });
      }

      var searchBtn = root.querySelector('#v5-search-trigger');
      if (searchBtn) {
        searchBtn.addEventListener('click', function () {
          state.searchOpen = true;
          draw();
        });
      }

      var searchOverlay = root.querySelector('#v5-search-overlay');
      if (searchOverlay) {
        searchOverlay.addEventListener('click', function (ev) {
          if (ev.target === searchOverlay) {
            state.searchOpen = false;
            draw();
          }
        });
      }

      var searchInput = root.querySelector('#v5-search-input');
      if (searchInput) {
        if (state.searchOpen) {
          setTimeout(function () {
            searchInput.focus();
            var len = searchInput.value.length;
            searchInput.setSelectionRange(len, len);
          }, 0);
        }
        searchInput.addEventListener('input', function () {
          state.searchQuery = searchInput.value;
          var listEl = root.querySelector('.ink-search-results');
          if (listEl) {
            var tmp = document.createElement('div');
            tmp.innerHTML = renderSearchModal();
            var nextResults = tmp.querySelector('.ink-search-results');
            if (nextResults) {
              listEl.innerHTML = nextResults.innerHTML;
              listEl.querySelectorAll('[data-search-pick]').forEach(function (el) {
                el.addEventListener('click', function () {
                  state.activeMenu = el.getAttribute('data-search-pick');
                  var gid = el.getAttribute('data-search-guide');
                  if (gid) {
                    state.guideView = 'detail';
                    state.activeGuideId = gid;
                  } else {
                    state.guideView = 'grid';
                  }
                  state.searchOpen = false;
                  draw();
                });
              });
            }
          }
        });
      }

      root.querySelectorAll('[data-search-pick]').forEach(function (el) {
        el.addEventListener('click', function () {
          state.activeMenu = el.getAttribute('data-search-pick');
          var gid = el.getAttribute('data-search-guide');
          if (gid) {
            state.guideView = 'detail';
            state.activeGuideId = gid;
          } else {
            state.guideView = 'grid';
          }
          state.searchOpen = false;
          draw();
        });
      });
    }

    if (!window.__SHOOKSHOK_V5_KEYBOUND) {
      window.__SHOOKSHOK_V5_KEYBOUND = true;
      window.addEventListener('keydown', function (ev) {
        if ((ev.metaKey || ev.ctrlKey) && ev.key.toLowerCase() === 'k') {
          ev.preventDefault();
          state.searchOpen = !state.searchOpen;
          draw();
        } else if (ev.key === 'Escape' && state.searchOpen) {
          state.searchOpen = false;
          draw();
        }
      });
    }

    draw();
  }

  window.SHOOKSHOK_V5 = { mount: mount, ICONS: ICONS, iconSvg: iconSvg, MENUS: MENUS, GUIDES: GUIDES };
})();
