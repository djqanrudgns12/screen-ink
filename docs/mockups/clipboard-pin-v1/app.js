(function () {
  'use strict';

  var THEMES = [
    {
      id: 'frosted-tahoe',
      num: '01',
      name: '프로스티드 타호',
      en: 'Frosted Tahoe',
      desc: 'macOS Liquid Glass 반투명 라이트 유리 + 상단 1.5px 스페큘러 림 + 사파이어 글로우 도트',
      tags: ['Glass · 라이트', '블러 26px', '맥 기본 추천'],
      swatch: 'linear-gradient(135deg, #FFFFFF 0%, #E3EEFF 100%)',
      fg: '#10141C',
      accent: '#0A84FF'
    },
    {
      id: 'obsidian-glass',
      num: '02',
      name: '옵시디언 글래스',
      en: 'Obsidian Glass',
      desc: '슉쇽 아일랜드 다크 글래스 정제판 — 딥 차콜 유리 + 이중 림으로 검은 화면 위에서도 선명',
      tags: ['Glass · 다크', '이중 림', '야간/다크 앱'],
      swatch: 'linear-gradient(135deg, #252833 0%, #111218 100%)',
      fg: '#F5F7FA',
      accent: '#FF9F0A'
    },
    {
      id: 'butter-note',
      num: '03',
      name: '버터 노트',
      en: 'Butter Note',
      desc: 'Apple Notes × 미색지 감성 — 따뜻한 버터 크림 바탕에 상단 3px 허니 골드 헤어라인',
      tags: ['Paper · 웜', '상단 골드 바', '메모/프롬프트'],
      swatch: 'linear-gradient(180deg, #FF9F0A 0%, #FF9F0A 16%, #FFFDF5 17%, #FAF2DC 100%)',
      fg: '#2A2216',
      accent: '#E58900'
    },
    {
      id: 'graphite-paper',
      num: '04',
      name: '그래파이트 페이퍼',
      en: 'Graphite Paper',
      desc: '슉쇽 라이트 UI 정통 시그니처 — 순백/그래파이트 종이 + 좌측 3px 앰버 수직 캡슐 레일',
      tags: ['Paper · 시그니처', '앰버 레일', '문서/캡처'],
      swatch: 'linear-gradient(90deg, #FF9F0A 0%, #FF9F0A 14%, #FFFFFF 15%, #F7F7F5 100%)',
      fg: '#141414',
      accent: '#FF9F0A'
    },
    {
      id: 'mist-slate',
      num: '05',
      name: '미스트 슬레이트',
      en: 'Mist Slate',
      desc: 'MacBook 아노다이징 알루미늄 쿨 실버-슬레이트 + 미세 상하 베벨 하이라이트',
      tags: ['Metal · 실버', '베벨 엣지', '중립 액자'],
      swatch: 'linear-gradient(160deg, #F5F7FA 0%, #E2E8F0 100%)',
      fg: '#18202C',
      accent: '#475569'
    },
    {
      id: 'studio-window',
      num: '06',
      name: '스튜디오 윈도우',
      en: 'Studio Window',
      desc: '초슬림 25px 맥 미니 유틸리티 창 헤더 — 어떤 캡처본·텍스트도 정돈된 맥 창처럼 커버',
      tags: ['Chrome · 창형', '25px 헤더', '캡처 정리에 최적'],
      swatch: 'linear-gradient(180deg, #E7E9EE 0%, #E7E9EE 28%, #FFFFFF 29%, #FAFAFC 100%)',
      fg: '#141518',
      accent: '#FF9F0A'
    },
    {
      id: 'sage-botanical',
      num: '07',
      name: '세이지 보태니컬',
      en: 'Sage Botanical',
      desc: '초저채도 뮤트 세이지 그린 — 장시간 띄워 두고 보는 참고 글·번역문에서 눈 피로 최소화',
      tags: ['Calm · 세이지', '저채도 눈보호', '혼합 조화'],
      swatch: 'linear-gradient(155deg, #F5F9F6 0%, #E4EFE7 100%)',
      fg: '#18271E',
      accent: '#2BA36B'
    },
    {
      id: 'ink-editorial',
      num: '08',
      name: '잉크 에디토리얼',
      en: 'Ink Editorial',
      desc: '순백 × 먹색 스위스 타이포 + 인덱스 배지 + 깊은 다층 에어 섀도 (색상/UI 레퍼런스 특화)',
      tags: ['Editorial · 스위스', '먹색 인덱스', '색상/디자인'],
      swatch: 'linear-gradient(135deg, #FFFFFF 0%, #F4F4F2 100%)',
      fg: '#0F1012',
      accent: '#0F1012'
    },
    {
      id: 'mono-terminal',
      num: '09',
      name: '모노 터미널',
      en: 'Mono Terminal',
      desc: '개발자·코드·프롬프트 특화 다크 슬레이트 — 시안-실버 포인트 + 코드 블록 자동 정돈',
      tags: ['Dev · 다크', '시안 포인트', '코드/로그'],
      swatch: 'linear-gradient(160deg, #181D27 0%, #0E1015 100%)',
      fg: '#E6EDF6',
      accent: '#38BDF8'
    },
    {
      id: 'lavender-mist',
      num: '10',
      name: '라벤더 미스트',
      en: 'Lavender Mist',
      desc: 'Apple Intelligence 감성 페리윙클·라벤더 프로스티드 글래스 + 아이리스 스페큘러 림',
      tags: ['Glass · 파스텔', '페리윙클 림', '혼합 포인트'],
      swatch: 'linear-gradient(150deg, #F9F6FF 0%, #E9E5FE 100%)',
      fg: '#1B172B',
      accent: '#7C5CFF'
    }
  ];

  var PRESETS = {
    pastel: ['frosted-tahoe', 'butter-note', 'sage-botanical', 'lavender-mist'],
    mono: ['frosted-tahoe', 'graphite-paper', 'mist-slate', 'studio-window'],
    proDark: ['obsidian-glass', 'mono-terminal'],
    all: THEMES.map(function (t) { return t.id; })
  };

  var WALLPAPERS = ['sequoia', 'sand', 'midnight', 'editor', 'keynote'];

  var TEXT_SAMPLES = {
    prompt: {
      tag: 'NOTE',
      badge: '6줄',
      isCode: false,
      text: 'PRD를 참조하여 KVO 충돌 없는 태생 NSPanel 구조로 보강하라.\n• 모든 Role 창에서 object_setClass를 완전히 제거\n• 숨기기(⌥6) 중 새 항목 생성 및 부분 숨김 상태 동기화\n• 어떤 캡처본과 텍스트든 맥 감성 규격으로 선명하게 마감',
      footLeft: '클립보드 텍스트 · 142자',
      footRight: '⌥6 숨김'
    },
    memo: {
      tag: 'NOTE',
      badge: '할 일',
      isCode: false,
      text: '1. 디자인 10종 중 마음에 드는 번호 고르기\n2. 단일 적용 vs 혼합 풀 선택 결정\n3. 맥 실기 앱 50회 닫기 무크래시 검증',
      footLeft: '오늘 02:35 복사됨',
      footRight: '⌘C 복사'
    },
    code: {
      tag: 'SNIPPET',
      badge: 'RUST',
      isCode: true,
      text: 'pub fn destroy_panel(win: &WebviewWindow) {\n  cancel_active_menus(win);\n  order_out(win);\n  let _ = win.destroy();\n}',
      footLeft: 'Monospace · 5 lines',
      footRight: '⌘C 복사'
    }
  };

  var COLOR_SAMPLES = [
    { hex: '#FF9F0A', rgb: 'rgb(255, 159, 10)', alpha: 100 },
    { hex: '#38BDF8B8', rgb: 'rgba(56, 189, 248, 0.72)', alpha: 72 }
  ];

  var state = {
    activeTab: 'gallery',
    content: 'trio',      // 'trio' | 'text' | 'image' | 'color'
    textKind: 'prompt',   // 'prompt' | 'memo' | 'code'
    imageKind: 'ui',      // 'ui' | 'alpha'
    imageFrame: 'theme',  // 'theme' | 'auto' | 'none'
    zoom: 100,
    opacity: 100,
    wallpaper: 'sequoia',
    settingsTheme: 'light',
    picked: ['frosted-tahoe', 'butter-note', 'sage-botanical', 'obsidian-glass'],
    config: {
      themeMode: 'mixSequential', // 'single' | 'mixSequential' | 'mixRandom' | 'byKind'
      theme: 'frosted-tahoe',
      mixPool: ['frosted-tahoe', 'butter-note', 'sage-botanical', 'lavender-mist'],
      kindThemes: {
        text: 'butter-note',
        image: 'studio-window',
        color: 'ink-editorial'
      }
    },
    sim: {
      items: [],
      nextId: 1,
      seq: 0,
      sampleCursor: 0,
      lastTheme: null,
      allHidden: false,
      islandTimer: null
    }
  };

  function byId(id) {
    return document.getElementById(id);
  }

  function themeOf(id) {
    for (var i = 0; i < THEMES.length; i++) {
      if (THEMES[i].id === id) return THEMES[i];
    }
    return THEMES[0];
  }

  function escHtml(s) {
    return String(s)
      .replace(/&/g, '&amp;')
      .replace(/</g, '&lt;')
      .replace(/>/g, '&gt;')
      .replace(/"/g, '&quot;');
  }

  var svgSeq = 0;

  function uiCaptureSvg() {
    var uid = ++svgSeq;
    return (
      '<svg viewBox="0 0 320 186" xmlns="http://www.w3.org/2000/svg">' +
      '<defs>' +
      '<linearGradient id="capBg_' + uid + '" x1="0" y1="0" x2="1" y2="1">' +
      '<stop offset="0%" stop-color="#171922"/>' +
      '<stop offset="100%" stop-color="#222736"/>' +
      '</linearGradient>' +
      '<linearGradient id="capLine_' + uid + '" x1="0" y1="0" x2="1" y2="0">' +
      '<stop offset="0%" stop-color="#38BDF8"/>' +
      '<stop offset="100%" stop-color="#FF9F0A"/>' +
      '</linearGradient>' +
      '</defs>' +
      '<rect width="320" height="186" fill="url(#capBg_' + uid + ')"/>' +
      '<rect x="0" y="0" width="76" height="186" fill="rgba(255,255,255,0.03)"/>' +
      '<line x1="76" y1="0" x2="76" y2="186" stroke="rgba(255,255,255,0.08)" stroke-width="1"/>' +
      '<circle cx="16" cy="18" r="3.5" fill="#FF5F57"/>' +
      '<circle cx="28" cy="18" r="3.5" fill="#FEBC2E"/>' +
      '<circle cx="40" cy="18" r="3.5" fill="#28C840"/>' +
      '<rect x="14" y="38" width="48" height="10" rx="4" fill="rgba(255,159,10,0.22)"/>' +
      '<rect x="14" y="56" width="40" height="7" rx="3" fill="rgba(255,255,255,0.16)"/>' +
      '<rect x="14" y="70" width="44" height="7" rx="3" fill="rgba(255,255,255,0.11)"/>' +
      '<rect x="14" y="84" width="34" height="7" rx="3" fill="rgba(255,255,255,0.11)"/>' +
      '<text x="94" y="29" fill="#F8FAFC" font-family="sans-serif" font-size="11" font-weight="700">응답 지연 &amp; 프레임 예산 리포트</text>' +
      '<rect x="242" y="17" width="62" height="18" rx="9" fill="rgba(61,214,140,0.16)"/>' +
      '<text x="255" y="29" fill="#3DD68C" font-family="monospace" font-size="9.5" font-weight="700">PASS 0.0%</text>' +
      '<rect x="94" y="42" width="66" height="44" rx="8" fill="rgba(255,255,255,0.05)" stroke="rgba(255,255,255,0.08)"/>' +
      '<text x="103" y="57" fill="#94A3B8" font-family="sans-serif" font-size="8.5">오버레이 진입</text>' +
      '<text x="103" y="76" fill="#F8FAFC" font-family="monospace" font-size="14" font-weight="700">14 ms</text>' +
      '<rect x="168" y="42" width="66" height="44" rx="8" fill="rgba(255,255,255,0.05)" stroke="rgba(255,255,255,0.08)"/>' +
      '<text x="177" y="57" fill="#94A3B8" font-family="sans-serif" font-size="8.5">메모리 대기</text>' +
      '<text x="177" y="76" fill="#FF9F0A" font-family="monospace" font-size="14" font-weight="700">74 MB</text>' +
      '<rect x="242" y="42" width="62" height="44" rx="8" fill="rgba(255,255,255,0.05)" stroke="rgba(255,255,255,0.08)"/>' +
      '<text x="251" y="57" fill="#94A3B8" font-family="sans-serif" font-size="8.5">크래시</text>' +
      '<text x="251" y="76" fill="#38BDF8" font-family="monospace" font-size="14" font-weight="700">0건</text>' +
      '<rect x="94" y="96" width="210" height="74" rx="9" fill="rgba(255,255,255,0.04)" stroke="rgba(255,255,255,0.08)"/>' +
      '<path d="M106 150 C134 148, 148 118, 178 124 C205 130, 224 106, 256 112 C272 115, 282 108, 292 104" fill="none" stroke="url(#capLine_' + uid + ')" stroke-width="2.6" stroke-linecap="round"/>' +
      '<circle cx="178" cy="124" r="3.5" fill="#38BDF8"/>' +
      '<circle cx="256" cy="112" r="3.5" fill="#FF9F0A"/>' +
      '</svg>'
    );
  }

  function alphaCaptureSvg() {
    var uid = ++svgSeq;
    return (
      '<svg viewBox="0 0 264 156" xmlns="http://www.w3.org/2000/svg">' +
      '<defs>' +
      '<linearGradient id="badgeGrad_' + uid + '" x1="0" y1="0" x2="1" y2="1">' +
      '<stop offset="0%" stop-color="#FF9F0A"/>' +
      '<stop offset="100%" stop-color="#FF5E3A"/>' +
      '</linearGradient>' +
      '</defs>' +
      '<rect x="20" y="22" width="110" height="110" rx="26" fill="#181920" stroke="rgba(255,255,255,0.22)" stroke-width="1.5"/>' +
      '<path d="M75 43C75 43 104 75 104 94C104 110 91 122 75 122C59 122 46 110 46 94C46 75 75 43 75 43Z" fill="url(#badgeGrad_' + uid + ')"/>' +
      '<path d="M63 93C63 100 68.5 105.5 76 105.5" stroke="#181920" stroke-width="4.8" stroke-linecap="round" fill="none"/>' +
      '<rect x="114" y="34" width="130" height="42" rx="13" fill="rgba(255,255,255,0.94)" stroke="rgba(15,23,42,0.14)"/>' +
      '<circle cx="131" cy="55" r="5.5" fill="#2BA36B"/>' +
      '<text x="144" y="59" fill="#121212" font-family="sans-serif" font-size="12.5" font-weight="700">Alpha PNG</text>' +
      '<rect x="122" y="88" width="118" height="32" rx="16" fill="#0A84FF"/>' +
      '<text x="181" y="108" text-anchor="middle" fill="#FFFFFF" font-family="monospace" font-size="11.5" font-weight="700">32-bit ARGB</text>' +
      '</svg>'
    );
  }

  function effectiveFramed(frameMode) {
    return frameMode === 'theme';
  }

  function studioHeaderHtml(themeId, label, showClose) {
    if (themeId !== 'studio-window') return '';
    return (
      '<div class="studio-chrome-bar">' +
      '<div class="studio-dots">' +
      '<span class="studio-dot is-pin"></span>' +
      '<span class="studio-dot"></span>' +
      '<span class="studio-dot"></span>' +
      '</div>' +
      '<span class="studio-title">' + escHtml(label) + '</span>' +
      (showClose ? '<button type="button" class="studio-close" data-action="close" aria-label="닫기">×</button>' : '<span style="width:16px;"></span>') +
      '</div>'
    );
  }

  function floatChromeHtml(copyAction) {
    return (
      '<div class="pin-floating-chrome">' +
      (copyAction ? '<button type="button" class="pin-float-btn" data-action="' + escHtml(copyAction) + '" title="복사">복사</button>' : '') +
      '<button type="button" class="pin-float-btn pin-float-close" data-action="close" title="닫기">×</button>' +
      '</div>'
    );
  }

  function renderPinCardHtml(opts) {
    var themeId = opts.themeId;
    var kind = opts.kind; // 'text' | 'image' | 'color'
    var textKey = opts.textKey || state.textKind;
    var imgKind = opts.imgKind || state.imageKind;
    var frameMode = opts.frameMode || state.imageFrame;
    var colorSample = opts.colorSample || COLOR_SAMPLES[0];
    var compact = Boolean(opts.compact);

    if (kind === 'text') {
      var sample = TEXT_SAMPLES[textKey] || TEXT_SAMPLES.prompt;
      return (
        '<div class="pin-card pin-kind-text" data-theme="' + escHtml(themeId) + '">' +
        studioHeaderHtml(themeId, sample.tag + ' · ' + sample.badge, true) +
        floatChromeHtml('copy') +
        '<div class="pin-body-wrap">' +
        (themeId !== 'studio-window'
          ? '<div class="pin-head">' +
            '<span class="pin-head-left"><span class="pin-dot"></span><span class="pin-tag">' + escHtml(sample.tag) + '</span></span>' +
            '<span class="pin-head-badge">' + escHtml(sample.badge) + '</span>' +
            '</div>'
          : '') +
        '<div class="pin-text-body' + (sample.isCode ? ' is-code' : '') + '">' + escHtml(sample.text) + '</div>' +
        '<div class="pin-text-foot"><span>' + escHtml(sample.footLeft) + '</span><span class="mono">' + escHtml(sample.footRight) + '</span></div>' +
        '</div></div>'
      );
    }

    if (kind === 'image') {
      var isAlpha = imgKind === 'alpha';
      var framed = effectiveFramed(frameMode);
      var isAutoMode = frameMode === 'auto';
      var svg = isAlpha ? alphaCaptureSvg() : uiCaptureSvg();
      var dimLabel = isAlpha ? 'ALPHA 260×156' : 'CAPTURE 640×372';
      return (
        '<div class="pin-card pin-kind-image ' +
        (framed ? 'is-framed' : isAutoMode ? 'is-borderless is-auto' : 'is-borderless') +
        (isAlpha ? ' is-alpha' : '') +
        '" data-theme="' + escHtml(themeId) + '">' +
        (framed ? studioHeaderHtml(themeId, dimLabel, true) : '') +
        floatChromeHtml('copy') +
        '<div class="pin-image-viewport-wrap">' +
        '<div class="pin-image-viewport' + (isAlpha ? ' is-alpha' : '') + '">' + svg + '</div>' +
        (framed && themeId !== 'studio-window' && !compact
          ? '<div class="pin-image-capbar"><span>' + escHtml(dimLabel) + '</span><span>' + escHtml(themeOf(themeId).num) + '</span></div>'
          : '') +
        '</div></div>'
      );
    }

    // kind === 'color'
    return (
      '<div class="pin-card pin-kind-color" data-theme="' + escHtml(themeId) + '">' +
      studioHeaderHtml(themeId, colorSample.hex, true) +
      floatChromeHtml(null) +
      '<div class="pin-color-swatch-box">' +
      '<div class="pin-color-fill" style="background:' + escHtml(colorSample.rgb) + ';">' +
      (colorSample.alpha < 100 ? '<span class="pin-alpha-chip">' + colorSample.alpha + '%</span>' : '') +
      '</div></div>' +
      '<div class="pin-color-meta">' +
      '<button type="button" class="pin-color-row" data-action="copy">' +
      '<span class="pin-hex">' + escHtml(colorSample.hex) + '</span>' +
      '<span class="pin-copy-badge">HEX</span>' +
      '</button>' +
      '<button type="button" class="pin-color-row" data-action="copy">' +
      '<span class="pin-rgb">' + escHtml(colorSample.rgb) + '</span>' +
      '<span class="pin-copy-badge">RGB</span>' +
      '</button>' +
      '</div></div>'
    );
  }

  function renderGallery() {
    var grid = byId('galleryGrid');
    var zoomRatio = state.zoom / 100;
    var opRatio = state.opacity / 100;

    byId('ctrlTextGroup').style.display = (state.content === 'text' || state.content === 'trio') ? 'flex' : 'none';
    byId('ctrlImageGroup').style.display = (state.content === 'image' || state.content === 'trio') ? 'flex' : 'none';

    grid.innerHTML = THEMES.map(function (t, idx) {
      var picked = state.picked.indexOf(t.id) !== -1;
      var bodyHtml = '';
      if (state.content === 'trio') {
        bodyHtml =
          '<div class="trio-layout">' +
          '<div class="trio-slot-text">' + renderPinCardHtml({ themeId: t.id, kind: 'text', compact: true }) + '</div>' +
          '<div class="trio-slot-img">' + renderPinCardHtml({ themeId: t.id, kind: 'image', compact: true }) + '</div>' +
          '<div class="trio-slot-color">' + renderPinCardHtml({ themeId: t.id, kind: 'color', colorSample: COLOR_SAMPLES[idx % 2], compact: true }) + '</div>' +
          '</div>';
      } else {
        bodyHtml = renderPinCardHtml({
          themeId: t.id,
          kind: state.content,
          colorSample: COLOR_SAMPLES[idx % 2]
        });
      }

      return (
        '<article class="design-card' + (picked ? ' is-picked' : '') + '" data-theme-card="' + escHtml(t.id) + '">' +
        '<div class="design-stage stage-surface' + (state.content === 'trio' ? ' is-trio' : '') + '" data-wallpaper="' + escHtml(state.wallpaper) + '">' +
        '<div class="design-stage-inner">' +
        '<div class="pin-scale-holder" style="width:100%;display:flex;justify-content:center;transform:scale(' + zoomRatio + ');opacity:' + opRatio + ';">' +
        bodyHtml +
        '</div></div></div>' +
        '<div class="design-meta">' +
        '<div class="design-meta-top">' +
        '<div>' +
        '<h3 class="design-name"><span class="design-num">' + t.num + '</span><span>' + escHtml(t.name) + '</span><span class="design-en">' + escHtml(t.en) + '</span></h3>' +
        '</div>' +
        '<button type="button" class="pick-btn' + (picked ? ' is-picked' : '') + '" data-pick-id="' + escHtml(t.id) + '">' +
        '<span class="pick-star">' + (picked ? '★' : '☆') + '</span>' +
        '<span>' + (picked ? '선택됨' : '선택') + '</span>' +
        '</button>' +
        '</div>' +
        '<p class="design-desc">' + escHtml(t.desc) + '</p>' +
        '<div class="design-tags">' +
        t.tags.map(function (tag) { return '<span class="spec-tag">' + escHtml(tag) + '</span>'; }).join('') +
        '</div></div></article>'
      );
    }).join('');
  }

  function renderPickDock() {
    var list = byId('pickDockList');
    var label = '<span class="pick-dock-label">선택한 디자인 (' + state.picked.length + '개)</span>';
    if (state.picked.length === 0) {
      list.innerHTML = label + '<span style="font-size:12px;color:#969BA6;">마음에 드는 시안 카드에서 [☆ 선택]을 눌러 모아보세요</span>';
      return;
    }
    var pills = state.picked.map(function (id) {
      var t = themeOf(id);
      return (
        '<span class="picked-pill">' +
        '<span class="mono" style="color:#FF9F0A;font-size:10.5px;">' + t.num + '</span>' +
        '<span>' + escHtml(t.name) + '</span>' +
        '<button type="button" data-unpick-id="' + escHtml(id) + '" aria-label="' + escHtml(t.name) + ' 제외">×</button>' +
        '</span>'
      );
    }).join('');
    list.innerHTML = label + pills;
  }

  /* ==================== 탭 2: 맥 데스크톱 혼합 시뮬레이터 ==================== */

  function assignThemeForKind(kind) {
    var cfg = state.config;
    if (cfg.themeMode === 'single') {
      state.sim.lastTheme = cfg.theme;
      return cfg.theme;
    }
    if (cfg.themeMode === 'byKind') {
      var chosen = cfg.kindThemes[kind] || cfg.theme;
      state.sim.lastTheme = chosen;
      return chosen;
    }
    var pool = cfg.mixPool.length ? cfg.mixPool : [cfg.theme];
    if (pool.length === 1) {
      state.sim.lastTheme = pool[0];
      return pool[0];
    }
    if (cfg.themeMode === 'mixSequential') {
      var picked = pool[state.sim.seq % pool.length];
      state.sim.seq += 1;
      state.sim.lastTheme = picked;
      return picked;
    }
    // mixRandom: 직전 테마 제외 추첨
    var candidates = pool.filter(function (id) { return id !== state.sim.lastTheme; });
    var next = candidates[Math.floor(Math.random() * candidates.length)];
    state.sim.lastTheme = next;
    return next;
  }

  function showSimIsland(msg) {
    var el = byId('simIsland');
    el.innerHTML = '<span style="width:7px;height:7px;border-radius:50%;background:#FF9F0A;"></span><span>' + escHtml(msg) + '</span>';
    el.classList.add('is-shown');
    clearTimeout(state.sim.islandTimer);
    state.sim.islandTimer = setTimeout(function () {
      el.classList.remove('is-shown');
    }, 1500);
  }

  var SAMPLE_QUEUE = [
    { kind: 'text', textKey: 'prompt', x: 30, y: 46, w: 330 },
    { kind: 'image', imgKind: 'ui', x: 404, y: 46, w: 320 },
    { kind: 'color', colorIdx: 0, x: 446, y: 312, w: 244 },
    { kind: 'text', textKey: 'code', x: 44, y: 304, w: 330 },
    { kind: 'image', imgKind: 'alpha', x: 320, y: 184, w: 290 },
    { kind: 'text', textKey: 'memo', x: 180, y: 120, w: 310 }
  ];

  function addSimPin(presetIdx) {
    var tpl = SAMPLE_QUEUE[presetIdx !== undefined ? presetIdx : (state.sim.sampleCursor % SAMPLE_QUEUE.length)];
    state.sim.sampleCursor += 1;
    var offset = (state.sim.items.length % 5) * 18;
    var themeId = assignThemeForKind(tpl.kind);
    state.sim.items.push({
      id: state.sim.nextId++,
      kind: tpl.kind,
      textKey: tpl.textKey || 'prompt',
      imgKind: tpl.imgKind || 'ui',
      colorIdx: tpl.colorIdx || 0,
      themeId: themeId,
      x: tpl.x + (presetIdx !== undefined ? 0 : offset),
      y: tpl.y + (presetIdx !== undefined ? 0 : offset),
      visible: true
    });
    // 숨김 중 새 핀을 붙일 때는 새 핀만 보인다 (PRD D4 정책 동일 시연)
    renderSim();
    return themeId;
  }

  function seedSimSamples() {
    state.sim.items = [];
    state.sim.nextId = 1;
    state.sim.seq = 0;
    state.sim.lastTheme = null;
    state.sim.allHidden = false;
    addSimPin(0);
    addSimPin(1);
    addSimPin(2);
    renderSim();
  }

  function renderSimControls() {
    var modeBtns = byId('simModeGrid').querySelectorAll('.sim-mode-btn');
    for (var i = 0; i < modeBtns.length; i++) {
      modeBtns[i].classList.toggle('is-active', modeBtns[i].getAttribute('data-mode') === state.config.themeMode);
    }

    var pool = state.config.mixPool;
    byId('poolCountLabel').textContent = state.config.themeMode === 'single'
      ? themeOf(state.config.theme).name
      : pool.length + '개 활성';

    byId('simPoolChips').innerHTML = THEMES.map(function (t) {
      var isOn = state.config.themeMode === 'single'
        ? state.config.theme === t.id
        : pool.indexOf(t.id) !== -1;
      return (
        '<button type="button" class="pool-chip' + (isOn ? ' is-on' : '') + '" data-pool-id="' + escHtml(t.id) + '">' +
        '<span class="pool-dot" style="background:' + escHtml(t.accent) + ';"></span>' +
        '<span>' + t.num + ' ' + escHtml(t.name) + '</span>' +
        '</button>'
      );
    }).join('');
  }

  function renderSim() {
    renderSimControls();
    var ws = byId('simWorkspace');
    var existing = ws.querySelectorAll('.sim-pin-item');
    for (var i = 0; i < existing.length; i++) existing[i].remove();

    var items = state.sim.items;
    var visibleCount = 0;
    items.forEach(function (item) {
      if (item.visible) visibleCount += 1;
      var wrap = document.createElement('div');
      wrap.className = 'sim-pin-item' + (item.visible ? '' : ' is-hidden-pin');
      wrap.setAttribute('data-sim-id', String(item.id));
      wrap.style.left = item.x + 'px';
      wrap.style.top = item.y + 'px';
      if (item.kind === 'text') wrap.style.width = '335px';
      if (item.kind === 'image') wrap.style.width = item.imgKind === 'alpha' ? '275px' : '318px';
      wrap.innerHTML = renderPinCardHtml({
        themeId: item.themeId,
        kind: item.kind,
        textKey: item.textKey,
        imgKind: item.imgKind,
        frameMode: state.imageFrame,
        colorSample: COLOR_SAMPLES[item.colorIdx % 2],
        compact: true
      });
      ws.appendChild(wrap);
    });

    var anyVisible = visibleCount > 0;
    byId('simCountBadge').textContent = String(items.length);
    if (items.length === 0) {
      byId('simTrayText').textContent = '붙인 항목 없음';
      byId('btnSimToggleText').textContent = '숨기기·보이기';
    } else if (!anyVisible) {
      byId('simTrayText').textContent = '붙인 항목 ' + items.length + '개 · 숨겨짐';
      byId('btnSimToggleText').textContent = '모두 다시 보이기';
    } else {
      byId('simTrayText').textContent = anyVisible && visibleCount < items.length
        ? '붙인 항목 ' + items.length + '개 (일부 숨김)'
        : '붙인 항목 ' + items.length + '개';
      byId('btnSimToggleText').textContent = '모두 숨기기';
    }
    byId('simDesktop').setAttribute('data-wallpaper', state.wallpaper);
  }

  /* ==================== 탭 3: 설정창 UI 미리보기 ==================== */

  function renderSettingsPreview() {
    byId('settingsWin').setAttribute('data-win-theme', state.settingsTheme);

    var modeLabels = {
      single: '단일 디자인 · ' + themeOf(state.config.theme).name,
      mixSequential: '순차 혼합 · ' + state.config.mixPool.length + '종',
      mixRandom: '랜덤 혼합 · ' + state.config.mixPool.length + '종',
      byKind: '종류별 맞춤 · 글/캡처/색'
    };
    byId('swModeSummary').textContent = modeLabels[state.config.themeMode] || '';

    var swModeBtns = byId('swModeSeg').querySelectorAll('.seg-btn');
    for (var i = 0; i < swModeBtns.length; i++) {
      swModeBtns[i].classList.toggle('is-active', swModeBtns[i].getAttribute('data-val') === state.config.themeMode);
    }

    var swFrameBtns = byId('swFrameSeg').querySelectorAll('.seg-btn');
    for (var j = 0; j < swFrameBtns.length; j++) {
      swFrameBtns[j].classList.toggle('is-active', swFrameBtns[j].getAttribute('data-val') === state.imageFrame);
    }

    var isMix = state.config.themeMode === 'mixSequential' || state.config.themeMode === 'mixRandom';
    var isByKind = state.config.themeMode === 'byKind';
    byId('swGridTitle').textContent = isMix
      ? '혼합에 사용할 디자인 선택 (최소 1개 · 현재 ' + state.config.mixPool.length + '개)'
      : '기본 디자인 선택';
    byId('swGridSub').textContent = isMix
      ? '클릭해서 혼합 풀에 담거나 뺍니다. 마지막 1개는 비울 수 없습니다.'
      : '붙인 항목에 적용할 맥 감성 디자인 하나를 고릅니다.';

    byId('swThemeGrid').innerHTML = THEMES.map(function (t) {
      var active = isMix ? state.config.mixPool.indexOf(t.id) !== -1 : state.config.theme === t.id;
      return (
        '<button type="button" class="sw-mini-card' + (active ? ' is-active' : '') + '" data-sw-theme="' + escHtml(t.id) + '">' +
        '<div class="sw-mini-preview" style="background:' + escHtml(t.swatch) + ';color:' + escHtml(t.fg) + ';border:1px solid rgba(128,128,128,0.22);">' +
        '<span style="width:6px;height:6px;border-radius:50%;background:' + escHtml(t.accent) + ';"></span>' +
        '<span>NOTE</span>' +
        '</div>' +
        '<div class="sw-mini-name">' + escHtml(t.name) + '</div>' +
        '<div class="sw-mini-sub">' + t.num + '</div>' +
        '</button>'
      );
    }).join('');

    var kindRow = byId('swKindRow');
    kindRow.style.display = isByKind ? 'flex' : 'none';
    if (isByKind) {
      var kinds = [
        { key: 'text', label: '텍스트' },
        { key: 'image', label: '캡처 이미지' },
        { key: 'color', label: '색상 카드' }
      ];
      byId('swKindSelects').innerHTML = kinds.map(function (k) {
        var cur = state.config.kindThemes[k.key] || state.config.theme;
        var opts = THEMES.map(function (t) {
          return '<option value="' + escHtml(t.id) + '"' + (t.id === cur ? ' selected' : '') + '>' + t.num + ' ' + escHtml(t.name) + '</option>';
        }).join('');
        return (
          '<label style="display:flex;align-items:center;gap:5px;font-size:11.5px;color:var(--sw-sub);">' +
          '<span>' + k.label + '</span>' +
          '<select data-kind-select="' + k.key + '" style="padding:4px 7px;border-radius:6px;border:1px solid var(--sw-line);background:var(--sw-raised);color:var(--sw-text);font-size:11.5px;">' +
          opts + '</select></label>'
        );
      }).join('');
    }

    // 실시간 미리보기 2~3개 렌더
    var tText = state.config.themeMode === 'byKind'
      ? state.config.kindThemes.text
      : isMix ? (state.config.mixPool[0] || state.config.theme) : state.config.theme;
    var tImg = state.config.themeMode === 'byKind'
      ? state.config.kindThemes.image
      : isMix ? (state.config.mixPool[1 % state.config.mixPool.length] || state.config.theme) : state.config.theme;
    var tCol = state.config.themeMode === 'byKind'
      ? state.config.kindThemes.color
      : isMix ? (state.config.mixPool[2 % state.config.mixPool.length] || state.config.theme) : state.config.theme;

    var swStage = byId('swLiveStage');
    swStage.setAttribute('data-wallpaper', state.wallpaper);
    swStage.innerHTML =
      '<div style="width:240px;flex:none;">' + renderPinCardHtml({ themeId: tText, kind: 'text', textKey: 'memo', compact: true }) + '</div>' +
      '<div style="width:214px;flex:none;">' + renderPinCardHtml({ themeId: tImg, kind: 'image', imgKind: 'ui', compact: true }) + '</div>' +
      '<div style="flex:none;transform:scale(0.88);transform-origin:center;">' + renderPinCardHtml({ themeId: tCol, kind: 'color', colorSample: COLOR_SAMPLES[0], compact: true }) + '</div>';
  }

  /* ==================== 이벤트 바인딩 ==================== */

  function bindSeg(containerId, onPick) {
    var el = byId(containerId);
    el.addEventListener('click', function (e) {
      var btn = e.target.closest('button');
      if (!btn) return;
      var val = btn.getAttribute('data-val');
      if (!val) return;
      var btns = el.querySelectorAll('button');
      for (var i = 0; i < btns.length; i++) btns[i].classList.remove('is-active');
      btn.classList.add('is-active');
      onPick(val);
    });
  }

  function syncTab(tabName) {
    state.activeTab = tabName;
    var tabs = document.querySelectorAll('.main-tab');
    for (var i = 0; i < tabs.length; i++) {
      var active = tabs[i].getAttribute('data-tab') === tabName;
      tabs[i].classList.toggle('is-active', active);
      tabs[i].setAttribute('aria-selected', active ? 'true' : 'false');
    }
    byId('tabGallery').classList.toggle('panel-hidden', tabName !== 'gallery');
    byId('tabSim').classList.toggle('panel-hidden', tabName !== 'sim');
    byId('tabSettings').classList.toggle('panel-hidden', tabName !== 'settings');
    if (tabName === 'sim') renderSim();
    if (tabName === 'settings') renderSettingsPreview();
  }

  function togglePick(id) {
    var idx = state.picked.indexOf(id);
    if (idx === -1) {
      state.picked.push(id);
    } else {
      state.picked.splice(idx, 1);
    }
    renderGallery();
    renderPickDock();
  }

  function initEvents() {
    document.querySelector('.main-tabs').addEventListener('click', function (e) {
      var btn = e.target.closest('.main-tab');
      if (!btn) return;
      syncTab(btn.getAttribute('data-tab'));
    });

    bindSeg('ctrlContent', function (v) { state.content = v; renderGallery(); });
    bindSeg('ctrlTextKind', function (v) { state.textKind = v; renderGallery(); });
    bindSeg('ctrlImageKind', function (v) { state.imageKind = v; renderGallery(); });
    bindSeg('ctrlFrame', function (v) {
      state.imageFrame = v;
      renderGallery();
      if (state.activeTab === 'sim') renderSim();
      if (state.activeTab === 'settings') renderSettingsPreview();
    });
    bindSeg('ctrlZoom', function (v) { state.zoom = Number(v); renderGallery(); });
    bindSeg('ctrlOpacity', function (v) { state.opacity = Number(v); renderGallery(); });
    bindSeg('ctrlWallpaper', function (v) { state.wallpaper = v; renderGallery(); });
    bindSeg('ctrlSettingsTheme', function (v) { state.settingsTheme = v; renderSettingsPreview(); });

    byId('galleryGrid').addEventListener('click', function (e) {
      var pickBtn = e.target.closest('[data-pick-id]');
      if (pickBtn) {
        togglePick(pickBtn.getAttribute('data-pick-id'));
        return;
      }
      var actBtn = e.target.closest('[data-action]');
      if (actBtn) {
        var action = actBtn.getAttribute('data-action');
        if (action === 'copy') {
          var prev = actBtn.textContent;
          actBtn.textContent = '✓';
          setTimeout(function () { actBtn.textContent = prev; }, 900);
        }
      }
    });

    byId('pickDockList').addEventListener('click', function (e) {
      var btn = e.target.closest('[data-unpick-id]');
      if (btn) togglePick(btn.getAttribute('data-unpick-id'));
    });

    byId('btnPickClear').addEventListener('click', function () {
      state.picked = [];
      renderGallery();
      renderPickDock();
    });

    byId('btnOpenSimWithPicked').addEventListener('click', function () {
      if (state.picked.length > 0) {
        state.config.mixPool = state.picked.slice();
        state.config.theme = state.picked[0];
        state.config.themeMode = state.picked.length === 1 ? 'single' : 'mixSequential';
      }
      syncTab('sim');
    });

    byId('btnCopyPicked').addEventListener('click', function () {
      var btn = byId('btnCopyPicked');
      var text = state.picked.length
        ? state.picked.map(function (id) {
            var t = themeOf(id);
            return t.num + ' ' + t.name + ' (' + t.id + ')';
          }).join(', ')
        : '선택한 디자인 없음';
      if (navigator.clipboard && navigator.clipboard.writeText) {
        navigator.clipboard.writeText(text).catch(function () {});
      }
      btn.textContent = state.picked.length ? '복사됨 ✓ (' + state.picked.length + '개)' : '선택 후 복사하세요';
      setTimeout(function () { btn.textContent = '선택 목록 복사'; }, 1400);
    });

    // 시뮬레이터 컨트롤
    byId('simModeGrid').addEventListener('click', function (e) {
      var btn = e.target.closest('[data-mode]');
      if (!btn) return;
      state.config.themeMode = btn.getAttribute('data-mode');
      renderSimControls();
      renderSettingsPreview();
    });

    document.querySelector('.preset-row').addEventListener('click', function (e) {
      var btn = e.target.closest('[data-preset]');
      if (!btn) return;
      var key = btn.getAttribute('data-preset');
      state.config.mixPool = PRESETS[key].slice();
      state.config.themeMode = 'mixSequential';
      seedSimSamples();
      showSimIsland('프리셋 적용: ' + btn.textContent);
    });

    byId('simPoolChips').addEventListener('click', function (e) {
      var btn = e.target.closest('[data-pool-id]');
      if (!btn) return;
      var id = btn.getAttribute('data-pool-id');
      if (state.config.themeMode === 'single') {
        state.config.theme = id;
      } else {
        var idx = state.config.mixPool.indexOf(id);
        if (idx === -1) {
          state.config.mixPool.push(id);
        } else if (state.config.mixPool.length > 1) {
          state.config.mixPool.splice(idx, 1);
        } else {
          showSimIsland('혼합 풀에는 최소 1개의 디자인이 필요해요');
          return;
        }
      }
      renderSimControls();
      renderSettingsPreview();
    });

    function handleSimPaste() {
      var tid = addSimPin();
      showSimIsland('클립보드 붙이기 완료 · ' + themeOf(tid).num + ' ' + themeOf(tid).name);
    }

    function handleSimToggle() {
      var items = state.sim.items;
      if (items.length === 0) {
        showSimIsland('화면에 붙인 항목이 없어요');
        return;
      }
      var anyVisible = items.some(function (x) { return x.visible; });
      if (anyVisible) {
        items.forEach(function (x) { x.visible = false; });
        showSimIsland('붙인 항목 ' + items.length + '개를 숨겼어요');
      } else {
        items.forEach(function (x) { x.visible = true; });
        showSimIsland('붙인 항목 ' + items.length + '개를 다시 보여요');
      }
      renderSim();
    }

    byId('btnSimPaste').addEventListener('click', handleSimPaste);
    byId('btnSimToggle').addEventListener('click', handleSimToggle);
    byId('btnSimClear').addEventListener('click', function () {
      state.sim.items = [];
      renderSim();
      showSimIsland('모든 붙인 항목을 닫았어요 (크래시 0건)');
    });
    byId('btnSimWallCycle').addEventListener('click', function () {
      var idx = WALLPAPERS.indexOf(state.wallpaper);
      state.wallpaper = WALLPAPERS[(idx + 1) % WALLPAPERS.length];
      renderSim();
      renderGallery();
    });
    byId('btnSimReset').addEventListener('click', function () {
      seedSimSamples();
      showSimIsland('샘플 3종을 다시 배치했어요');
    });

    // 시뮬레이터 핀 드래그 / 닫기 / 복사
    var dragState = null;
    byId('simWorkspace').addEventListener('pointerdown', function (e) {
      var actBtn = e.target.closest('[data-action]');
      if (actBtn) return;
      var cardEl = e.target.closest('.sim-pin-item');
      if (!cardEl) return;
      var id = Number(cardEl.getAttribute('data-sim-id'));
      var item = state.sim.items.find(function (x) { return x.id === id; });
      if (!item) return;
      dragState = { id: id, startX: e.clientX, startY: e.clientY, origX: item.x, origY: item.y, el: cardEl };
      cardEl.setPointerCapture(e.pointerId);
    });

    byId('simWorkspace').addEventListener('pointermove', function (e) {
      if (!dragState) return;
      var dx = e.clientX - dragState.startX;
      var dy = e.clientY - dragState.startY;
      var item = state.sim.items.find(function (x) { return x.id === dragState.id; });
      if (!item) return;
      item.x = Math.max(8, Math.min(680, dragState.origX + dx));
      item.y = Math.max(8, Math.min(460, dragState.origY + dy));
      dragState.el.style.left = item.x + 'px';
      dragState.el.style.top = item.y + 'px';
    });

    byId('simWorkspace').addEventListener('pointerup', function () {
      dragState = null;
    });

    byId('simWorkspace').addEventListener('click', function (e) {
      var actBtn = e.target.closest('[data-action]');
      var cardEl = e.target.closest('.sim-pin-item');
      if (!actBtn || !cardEl) return;
      var id = Number(cardEl.getAttribute('data-sim-id'));
      var act = actBtn.getAttribute('data-action');
      if (act === 'close') {
        state.sim.items = state.sim.items.filter(function (x) { return x.id !== id; });
        renderSim();
        showSimIsland('붙인 항목 #' + id + ' 닫힘 (NSPanel 안전 해제)');
      } else if (act === 'copy') {
        showSimIsland('원본 내용을 클립보드에 복사했어요');
      }
    });

    byId('simWorkspace').addEventListener('dblclick', function (e) {
      var cardEl = e.target.closest('.sim-pin-item');
      if (!cardEl) return;
      var id = Number(cardEl.getAttribute('data-sim-id'));
      state.sim.items = state.sim.items.filter(function (x) { return x.id !== id; });
      renderSim();
      showSimIsland('더블클릭 닫기 #' + id + ' 완료');
    });

    // 설정창 미리보기 이벤트
    bindSeg('swModeSeg', function (v) {
      state.config.themeMode = v;
      renderSettingsPreview();
      if (state.activeTab === 'sim') renderSim();
    });
    bindSeg('swFrameSeg', function (v) {
      state.imageFrame = v;
      renderSettingsPreview();
      renderGallery();
      if (state.activeTab === 'sim') renderSim();
    });
    byId('swThemeGrid').addEventListener('click', function (e) {
      var card = e.target.closest('[data-sw-theme]');
      if (!card) return;
      var id = card.getAttribute('data-sw-theme');
      var isMix = state.config.themeMode === 'mixSequential' || state.config.themeMode === 'mixRandom';
      if (isMix) {
        var idx = state.config.mixPool.indexOf(id);
        if (idx === -1) state.config.mixPool.push(id);
        else if (state.config.mixPool.length > 1) state.config.mixPool.splice(idx, 1);
      } else {
        state.config.theme = id;
      }
      renderSettingsPreview();
    });
    byId('swKindSelects').addEventListener('change', function (e) {
      var sel = e.target.closest('[data-kind-select]');
      if (!sel) return;
      state.config.kindThemes[sel.getAttribute('data-kind-select')] = sel.value;
      renderSettingsPreview();
    });

    // 시뮬레이터 탭 키보드 단축키 (Alt+5 / Alt+6)
    window.addEventListener('keydown', function (e) {
      if (state.activeTab !== 'sim' || !e.altKey) return;
      if (e.code === 'Digit5') {
        e.preventDefault();
        handleSimPaste();
      } else if (e.code === 'Digit6') {
        e.preventDefault();
        handleSimToggle();
      }
    });
  }

  initEvents();
  renderGallery();
  renderPickDock();
  seedSimSamples();
  renderSettingsPreview();
})();
