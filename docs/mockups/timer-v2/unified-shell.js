(() => {
const T = (window.ShookTimerV2 = window.ShookTimerV2 || {});
/**
 * 슉쇽(ShookShok) 타이머 v2 통합 UI/UX 셸 컨트롤러
 * - 7종 시계 페이스 탭이 100% 동일한 제목/설명/스마트 타이포/폰트 메트릭/설정/위젯/반응형 셸을 공유
 * - file:// 직접 열기 100% 호환 (비모듈 전역 네임스페이스)
 */

const {
  CLOCK_TABS,
  PRESETS,
  WARNING_LEADS,
  WARNING_DURATIONS,
  SOUND_GROUPS,
  SOUND_LIBRARY,
  INK_ICONS,
  createTimer,
  sampleTimer,
  transitionTimer,
  createAlarmTracker,
  alarmPlan,
  parseQuickDuration,
  formatTime,
  createStudioSound,
  FONT_PRESETS,
  findFontPreset,
  applyNumeralMetrics,
  TITLE_SCALE_PRESETS,
  NOTE_SCALE_PRESETS,
  DISPLAY_PRESET_RESET,
  stepDisplayScale,
  classifyTimerSurface,
  computeSmartTypography,
  FACE_FACTORIES,
} = T;

const SIM_SIZES = {
  standard: { label: '일반 (1240×760)', w: 'min(1240px, 100%)', h: '760px', widget: false, full: false },
  narrow: { label: '좁은 창 · 드로어 (760×560)', w: '760px', h: '560px', widget: false, full: false },
  card: { label: '위젯 카드 (390×330)', w: '390px', h: '330px', widget: true, full: false },
  strip: { label: '위젯 스트립 (430×146)', w: '430px', h: '146px', widget: true, full: false },
  tall: { label: '위젯 톨 (268×440)', w: '268px', h: '440px', widget: true, full: false },
  fullscreen: { label: '전체화면', w: '100vw', h: '100vh', widget: false, full: true },
};

const NUDGES = [
  { ms: -600000, label: '-10분', wideOnly: true },
  { ms: -300000, label: '-5분', wideOnly: false },
  { ms: -60000, label: '-1분', wideOnly: false },
  { ms: -30000, label: '-30초', wideOnly: true },
  { ms: -10000, label: '-10초', wideOnly: false },
  { sep: true },
  { ms: 10000, label: '+10초', wideOnly: false, pos: true },
  { ms: 30000, label: '+30초', wideOnly: true, pos: true },
  { ms: 60000, label: '+1분', wideOnly: false, pos: true },
  { ms: 300000, label: '+5분', wideOnly: false, pos: true },
  { ms: 600000, label: '+10분', wideOnly: true, pos: true },
];

function mountUnifiedTimerShell({ defaultTab = 'aperture', defaultTheme = 'light' } = {}) {
  const params = new URLSearchParams(location.search);
  const initialTab = CLOCK_TABS.some((t) => t.id === params.get('tab'))
    ? params.get('tab')
    : defaultTab;

  const sound = createStudioSound();
  const alarmTracker = createAlarmTracker();

  const app = {
    tabId: initialTab,
    theme: params.get('theme') === 'dark' ? 'dark' : defaultTheme,
    simMode: 'standard',
    pinned: false,
    captureHidden: false,
    inspectorOpen: true,
    lapsOpen: false,
    popoverOpen: false,
    quickOpen: false,
    confirmResetOpen: false,
    quickError: '',
    title: '모둠 토의 및 핵심 정리',
    note: '자료를 읽고 핵심 키워드 3가지를 모둠 보드에 정리하세요.',
    noteFocused: false,
    prevForm: null,
    prevNotePx: 0,
    fontId: 'mono',
    fontMetrics: null,
    displayPrefs: {
      titleScale: 100,
      noteScale: 100,
      noteAlign: 'auto',
      layoutFocus: 'balanced',
    },
    soundPrefs: {
      tickEnabled: false,
      tickSound: 'clock-closeup',
      warningEnabled: true,
      warningSound: 'double-beep',
      warningLeadSeconds: 10,
      warningDurationSeconds: 5,
      endEnabled: true,
      endSound: 'winning-chimes',
    },
    timer: createTimer(initialTab === 'chrono' ? 'stopwatch' : 'digital', 300000),
    lastTickSec: -1,
    warningPlayedRun: -1,
    endPlayedRun: -1,
    latestTypography: null,
    latestSurface: null,
  };

  document.documentElement.setAttribute('data-theme', app.theme);

  const root = document.getElementById('app');
  root.innerHTML = buildShellHtml();

  /* --- DOM 참조 --- */
  const el = {
    win: root.querySelector('[data-role="timerWindow"]'),
    surfaceBadge: root.querySelector('[data-role="surfaceBadge"]'),
    phasePill: root.querySelector('[data-role="phasePill"]'),
    phaseText: root.querySelector('[data-role="phaseText"]'),
    tabBar: root.querySelector('[data-role="clockTabs"]'),
    themeBtn: root.querySelector('[data-role="themeBtn"]'),
    pinBtn: root.querySelector('[data-role="pinBtn"]'),
    captureBtn: root.querySelector('[data-role="captureBtn"]'),
    widgetBtn: root.querySelector('[data-role="widgetBtn"]'),
    fullBtn: root.querySelector('[data-role="fullBtn"]'),
    inspBtn: root.querySelector('[data-role="inspBtn"]'),
    main: root.querySelector('[data-role="timerMain"]'),
    titleInput: root.querySelector('[data-role="titleInput"]'),
    wrapPill: root.querySelector('[data-role="wrapPill"]'),
    noteAddBtn: root.querySelector('[data-role="noteAddBtn"]'),
    noteEditor: root.querySelector('[data-role="noteEditor"]'),
    clockStage: root.querySelector('[data-role="clockStage"]'),
    quickPop: root.querySelector('[data-role="quickPop"]'),
    quickInput: root.querySelector('[data-role="quickInput"]'),
    quickErr: root.querySelector('[data-role="quickErr"]'),
    primaryBtn: root.querySelector('[data-role="primaryBtn"]'),
    resetBtn: root.querySelector('[data-role="resetBtn"]'),
    lapBtn: root.querySelector('[data-role="lapBtn"]'),
    lapDrawerBtn: root.querySelector('[data-role="lapDrawerBtn"]'),
    nudgeDock: root.querySelector('[data-role="nudgeDock"]'),
    backdrop: root.querySelector('[data-role="drawerBackdrop"]'),
    inspector: root.querySelector('[data-role="inspector"]'),
    lapPanel: root.querySelector('[data-role="lapPanel"]'),
    lapList: root.querySelector('[data-role="lapList"]'),
    widgetPopover: root.querySelector('[data-role="widgetPopover"]'),
    microPopoverBtn: root.querySelector('[data-role="microPopoverBtn"]'),
    microPinBtn: root.querySelector('[data-role="microPinBtn"]'),
    microExpandBtn: root.querySelector('[data-role="microExpandBtn"]'),
    confirmOverlay: root.querySelector('[data-role="confirmOverlay"]'),
    minInput: root.querySelector('[data-role="minInput"]'),
    secInput: root.querySelector('[data-role="secInput"]'),
    metricsReadout: root.querySelector('[data-role="metricsReadout"]'),
  };

  /* --- 7종 탭 버튼 렌더링 --- */
  function renderTabs() {
    el.tabBar.innerHTML = CLOCK_TABS.map((t) => {
      const active = t.id === app.tabId ? 'active' : '';
      return `<button type="button" class="clock-tab ${active}" data-tab="${t.id}" title="${t.subtitle}">
        <span>${t.name}</span>
        <span class="clock-tab-tag ${t.badgeTone}">${t.badge}</span>
      </button>`;
    }).join('');
  }
  renderTabs();

  /* --- 5단계 증감 도크 렌더링 --- */
  el.nudgeDock.innerHTML = NUDGES.map((n) =>
    n.sep
      ? `<span class="nudge-sep" aria-hidden="true"></span>`
      : `<button type="button" class="nudge-btn ${n.pos ? 'pos' : ''} ${n.wideOnly ? 'nudge-wide-only' : ''}" data-nudge="${n.ms}">${n.label}</button>`,
  ).join('');

  /* --- 페이스 마운트 & 전환 (상태 보존) --- */
  let activeFace = null;
  function mountFace(tabId) {
    app.tabId = tabId;
    if (tabId === 'chrono' && app.timer.kind !== 'stopwatch' && app.timer.phase === 'ready') {
      app.timer = createTimer('stopwatch', app.timer.initialMs || 300000);
    } else if (tabId !== 'chrono' && app.timer.kind === 'stopwatch') {
      app.timer = createTimer('digital', app.timer.initialMs || 300000);
    }

    const factory = FACE_FACTORIES[tabId] || FACE_FACTORIES.aperture;
    activeFace = factory(el.clockStage, {
      getState: () => sampleTimer(app.timer),
      canDragDial: () => app.timer.kind !== 'stopwatch' && app.timer.phase !== 'running',
      setDurationMs: (ms) => {
        app.timer = transitionTimer(app.timer, { type: 'set', ms });
        renderAll();
      },
      adjustMs: (ms) => {
        app.timer = transitionTimer(app.timer, { type: 'adjust', ms });
        renderAll();
      },
      toggleRunPause: () => toggleRunPause(),
      toggleChronoKind: () => {
        const nextKind = app.timer.kind === 'stopwatch' ? 'digital' : 'stopwatch';
        app.timer = transitionTimer(app.timer, { type: 'toggleMode', kind: nextKind });
        renderAll();
      },
      leftPusher: () => {
        if (app.timer.kind === 'stopwatch' && app.timer.phase === 'running') {
          app.timer = transitionTimer(app.timer, { type: 'record' });
          app.lapsOpen = true;
          renderAll();
        } else {
          requestReset();
        }
      },
      openQuickInput: () => openQuickInput(),
    });
    renderTabs();
    const meta = CLOCK_TABS.find((t) => t.id === tabId);
    if (meta) document.title = `슉쇽 타이머 v2 — ${meta.name}`;
    try {
      if (location.protocol !== 'file:') {
        const nextUrl = new URL(location.href);
        nextUrl.searchParams.set('tab', tabId);
        history.replaceState(null, '', nextUrl);
      }
    } catch {}
    renderAll();
  }

  /* --- 타이머 제어 --- */
  function toggleRunPause() {
    const s = sampleTimer(app.timer);
    if (s.phase === 'running') {
      app.timer = transitionTimer(s, { type: 'pause' });
    } else if (s.phase === 'completed') {
      app.timer = transitionTimer(s, { type: 'restart' });
    } else {
      app.timer = transitionTimer(s, { type: 'start' });
    }
    renderAll();
  }

  function requestReset() {
    const s = sampleTimer(app.timer);
    if (s.phase === 'running' || (s.phase === 'paused' && s.elapsedMs > 500)) {
      app.confirmResetOpen = true;
      renderAll();
    } else {
      app.timer = transitionTimer(s, { type: 'reset' });
      renderAll();
    }
  }

  function openQuickInput() {
    if (app.timer.kind === 'stopwatch') return;
    app.quickOpen = true;
    app.quickError = '';
    el.quickErr.hidden = true;
    el.quickPop.hidden = false;
    el.quickInput.value = '';
    el.quickInput.focus();
  }

  function closeQuickInput() {
    app.quickOpen = false;
    el.quickPop.hidden = true;
  }

  /* --- 레이아웃 & 스마트 타이포 재계산 (winW/H와 mainW/H 엄격 분리) --- */
  function recomputeLayout() {
    const winRect = el.win.getBoundingClientRect();
    const mainRect = el.main.getBoundingClientRect();
    const sim = SIM_SIZES[app.simMode] || SIM_SIZES.standard;
    const hasNote = Boolean((app.note || '').trim() || app.noteFocused);

    const surface = classifyTimerSurface({
      width: winRect.width || 1240,
      height: winRect.height || 760,
      widgetMode: sim.widget,
      fullscreen: sim.full,
      hasVisibleNote: hasNote,
      prevForm: app.prevForm,
    });
    app.prevForm = surface.form;
    app.latestSurface = surface;

    const meta = CLOCK_TABS.find((t) => t.id === app.tabId);
    const typo = computeSmartTypography({
      width: mainRect.width || 880,
      height: mainRect.height || 640,
      form: surface.form,
      title: app.title,
      note: app.note,
      placeholderTitle: meta ? meta.name : '타이머',
      noteFocused: app.noteFocused,
      displayPrefs: app.displayPrefs,
      prevNotePx: app.prevNotePx,
    });
    app.prevNotePx = typo.notePx;
    app.latestTypography = typo;

    el.win.dataset.surface = surface.form;
    el.win.dataset.snug = String(surface.snugWidget);
    el.win.dataset.compactRow = String(surface.compactRowStage);
    el.win.dataset.compactControls = String(surface.compactControls);
    const needsOverlay = surface.overlayPanels || (app.inspectorOpen && app.lapsOpen);
    el.win.dataset.overlayPanels = String(needsOverlay);
    el.win.dataset.compactPopover = String(
      (winRect.width || 390) < 320 || (winRect.height || 330) < 280,
    );
    el.win.dataset.popoverOpen = String(app.popoverOpen);
    el.win.dataset.captureHidden = String(app.captureHidden);

    el.main.style.setProperty('--title-px', `${typo.titlePx}px`);
    el.main.style.setProperty('--note-px', `${typo.notePx}px`);
    el.main.style.setProperty('--note-max-h', `${typo.noteMaxHeightPx}px`);
    el.main.style.setProperty('--note-avail-w', `${typo.availNoteWidth}px`);
    el.noteEditor.dataset.align = typo.resolvedAlign;

    el.surfaceBadge.textContent =
      `형태: ${surface.form}` +
      (needsOverlay ? ' · 오버레이 드로어' : '') +
      ` · 제목 ${typo.titlePx}px / 설명 ${typo.notePx}px (${typo.estimatedLines}줄)`;
    el.wrapPill.innerHTML = typo.antiWrapActive
      ? `줄바꿈 방지 <strong>1줄</strong>`
      : `${typo.estimatedLines}줄 · <strong>${typo.resolvedAlign === 'left' ? '왼쪽' : '가운데'}</strong>`;
  }

  /* --- 글꼴 메트릭 실시간 측정 --- */
  async function updateFontMetrics(fontId) {
    app.fontId = fontId;
    const preset = findFontPreset(fontId);
    const metrics = await applyNumeralMetrics(el.win, preset.stack);
    app.fontMetrics = metrics;
    el.metricsReadout.textContent =
      `캔버스 200px 실측 (${preset.label}) · 잉크높이 ${metrics.ink}em · 숫자폭 ${metrics.advance}em · 보정 ${metrics.shift}em`;
    syncInspectorControls();
  }

  /* --- UI 동기화 --- */
  function syncInspectorControls() {
    const d = app.displayPrefs;
    root.querySelectorAll('[data-pref-val]').forEach((node) => {
      const k = node.dataset.prefVal;
      node.textContent = `${d[k]}%`;
    });
    root.querySelectorAll('[data-scale-preset]').forEach((btn) => {
      const key = btn.dataset.scaleKey;
      const val = Number(btn.dataset.scalePreset);
      btn.classList.toggle('active', d[key] === val);
    });
    root.querySelectorAll('[data-align]').forEach((btn) => {
      btn.classList.toggle('active', d.noteAlign === btn.dataset.align);
    });
    root.querySelectorAll('[data-focus]').forEach((btn) => {
      btn.classList.toggle('active', d.layoutFocus === btn.dataset.focus);
    });
    root.querySelectorAll('[data-font-id]').forEach((btn) => {
      btn.classList.toggle('active', app.fontId === btn.dataset.fontId);
    });
    root.querySelectorAll('[data-preset-min]').forEach((btn) => {
      const ms = Number(btn.dataset.presetMin) * 60000;
      btn.classList.toggle('active', app.timer.kind !== 'stopwatch' && app.timer.initialMs === ms);
    });
    root.querySelectorAll('[data-kind-btn]').forEach((btn) => {
      const isSw = app.timer.kind === 'stopwatch';
      btn.classList.toggle('active', (btn.dataset.kindBtn === 'stopwatch') === isSw);
    });
    root.querySelectorAll('[data-warn-lead]').forEach((btn) => {
      btn.classList.toggle(
        'active',
        app.soundPrefs.warningLeadSeconds === Number(btn.dataset.warnLead),
      );
    });
    root.querySelectorAll('[data-warn-dur]').forEach((btn) => {
      const raw = btn.dataset.warnDur;
      const target = raw === 'always' ? null : Number(raw);
      btn.classList.toggle('active', app.soundPrefs.warningDurationSeconds === target);
    });
  }

  function renderLaps(state) {
    if (!state.laps.length) {
      el.lapList.innerHTML = `<div style="font-size:12px;color:var(--ink-muted);padding:12px 4px;text-align:center;">실행 중 <b>구간 기록</b>을 누르면 여기에 랩 타임이 쌓입니다.</div>`;
      return;
    }
    const splits = state.laps.map((l) => l.splitMs);
    const minSplit = splits.length > 1 ? Math.min(...splits) : -1;
    const maxSplit = splits.length > 1 ? Math.max(...splits) : -1;
    el.lapList.innerHTML = [...state.laps]
      .reverse()
      .map((l) => {
        const cls =
          l.splitMs === minSplit ? 'best' : l.splitMs === maxSplit ? 'worst' : '';
        return `<div class="lap-item ${cls}">
          <span class="lap-seq">#${l.sequence}</span>
          <span class="lap-split">+${formatTime(l.splitMs, true)}</span>
          <span class="lap-total">${formatTime(l.elapsedMs, true)}</span>
        </div>`;
      })
      .join('');
  }

  function renderAll() {
    const s = sampleTimer(app.timer);
    const isSw = s.kind === 'stopwatch';
    const isWarn =
      !isSw &&
      s.phase === 'running' &&
      s.remainingMs > 0 &&
      s.remainingMs <= app.soundPrefs.warningLeadSeconds * 1000;
    const phaseAttr = s.phase === 'completed' ? 'completed' : isWarn ? 'warning' : s.phase;

    el.win.dataset.phase = phaseAttr;
    const phaseLabels = {
      ready: '준비됨',
      running: isSw ? '계측 중' : '진행 중',
      warning: '마감 예고',
      paused: '일시정지',
      completed: '완료',
    };
    el.phaseText.textContent = phaseLabels[phaseAttr] || '준비됨';

    /* 제목 바로 아래 설명 노출 제어 (HTML hidden 일관 사용) */
    const hasNoteContent = Boolean((app.note || '').trim());
    const showEditor = hasNoteContent || app.noteFocused;
    el.noteAddBtn.hidden = showEditor;
    el.noteEditor.hidden = !showEditor;

    /* 주 제어 버튼 */
    el.primaryBtn.dataset.state = s.phase;
    el.primaryBtn.innerHTML =
      s.phase === 'running'
        ? `${INK_ICONS.pause}<span>일시정지</span>`
        : s.phase === 'completed'
          ? `${INK_ICONS.reset}<span>다시 시작</span>`
          : `${INK_ICONS.play}<span>${s.phase === 'paused' ? '계속' : '시작'}</span>`;

    el.lapBtn.hidden = !isSw;
    el.lapBtn.disabled = s.phase !== 'running';
    el.lapDrawerBtn.hidden = !isSw;
    el.nudgeDock.hidden = isSw;

    const surface = app.latestSurface || classifyTimerSurface({ width: 1240, height: 760 });
    const needsOverlay = surface.overlayPanels || (app.inspectorOpen && app.lapsOpen);

    el.inspector.hidden = !app.inspectorOpen || surface.snugWidget;
    el.lapPanel.hidden = !app.lapsOpen || !isSw || surface.snugWidget;
    el.backdrop.hidden =
      !needsOverlay || (!el.inspector.hidden || !el.lapPanel.hidden ? false : true);
    if (needsOverlay) {
      el.backdrop.hidden = el.inspector.hidden && el.lapPanel.hidden;
    } else {
      el.backdrop.hidden = true;
    }

    el.widgetPopover.hidden = !app.popoverOpen || !surface.snugWidget;
    el.confirmOverlay.hidden = !app.confirmResetOpen;

    el.pinBtn.classList.toggle('active', app.pinned);
    el.microPinBtn.classList.toggle('active', app.pinned);
    el.captureBtn.classList.toggle('active', app.captureHidden);
    el.widgetBtn.classList.toggle('active', surface.snugWidget);
    el.fullBtn.classList.toggle('active', surface.form === 'fullscreen');
    el.inspBtn.classList.toggle('active', app.inspectorOpen);
    el.microPopoverBtn.classList.toggle('active', app.popoverOpen);
    el.themeBtn.innerHTML = app.theme === 'dark' ? INK_ICONS.sun : INK_ICONS.moon;

    if (!isSw && document.activeElement !== el.minInput && document.activeElement !== el.secInput) {
      const sec = Math.ceil(s.remainingMs / 1000);
      el.minInput.value = String(Math.floor(sec / 60));
      el.secInput.value = String(sec % 60).padStart(2, '0');
    }

    recomputeLayout();
    syncInspectorControls();
    if (isSw) renderLaps(s);

    if (activeFace) {
      activeFace.update(s, {
        theme: app.theme,
        surface: app.latestSurface,
        typography: app.latestTypography,
      });
    }
  }

  /* --- 시뮬레이터 / 상단 도크 이벤트 --- */
  function setSimMode(mode) {
    app.simMode = mode;
    const cfg = SIM_SIZES[mode] || SIM_SIZES.standard;
    el.win.style.setProperty('--sim-w', cfg.w);
    el.win.style.setProperty('--sim-h', cfg.h);
    root.querySelectorAll('[data-sim]').forEach((b) => {
      b.classList.toggle('active', b.dataset.sim === mode);
    });
    if (mode !== 'card' && mode !== 'strip' && mode !== 'tall') {
      app.popoverOpen = false;
    }
    requestAnimationFrame(() => renderAll());
  }

  /* --- 이벤트 바인딩 --- */
  el.tabBar.addEventListener('click', (e) => {
    const btn = e.target.closest('[data-tab]');
    if (btn) mountFace(btn.dataset.tab);
  });

  root.querySelectorAll('[data-sim]').forEach((btn) => {
    btn.addEventListener('click', () => setSimMode(btn.dataset.sim));
  });

  root.querySelectorAll('[data-demo-phase]').forEach((btn) => {
    btn.addEventListener('click', () => {
      const m = btn.dataset.demoPhase;
      if (m === 'ready') app.timer = createTimer(app.timer.kind, 300000);
      else if (m === 'warning') {
        app.timer = { ...createTimer('digital', 300000), remainingMs: 8000, phase: 'running', anchorMs: performance.now(), runId: app.timer.runId + 1 };
      } else if (m === 'completed') {
        app.timer = { ...createTimer('digital', 300000), remainingMs: 0, elapsedMs: 300000, phase: 'completed', runId: app.timer.runId + 1 };
      }
      renderAll();
    });
  });

  el.themeBtn.addEventListener('click', () => {
    app.theme = app.theme === 'dark' ? 'light' : 'dark';
    document.documentElement.setAttribute('data-theme', app.theme);
    renderAll();
  });

  el.pinBtn.addEventListener('click', () => {
    app.pinned = !app.pinned;
    renderAll();
  });
  el.microPinBtn.addEventListener('click', () => {
    app.pinned = !app.pinned;
    renderAll();
  });
  el.captureBtn.addEventListener('click', () => {
    app.captureHidden = !app.captureHidden;
    renderAll();
  });
  el.widgetBtn.addEventListener('click', () => {
    setSimMode(app.simMode === 'card' || app.simMode === 'strip' || app.simMode === 'tall' ? 'standard' : 'card');
  });
  el.microExpandBtn.addEventListener('click', () => setSimMode('standard'));
  el.fullBtn.addEventListener('click', () => {
    setSimMode(app.simMode === 'fullscreen' ? 'standard' : 'fullscreen');
  });
  el.inspBtn.addEventListener('click', () => {
    app.inspectorOpen = !app.inspectorOpen;
    if (app.inspectorOpen && app.latestSurface?.overlayPanels) app.lapsOpen = false;
    renderAll();
  });
  el.microPopoverBtn.addEventListener('click', () => {
    app.popoverOpen = !app.popoverOpen;
    renderAll();
  });
  el.backdrop.addEventListener('click', () => {
    app.inspectorOpen = false;
    app.lapsOpen = false;
    renderAll();
  });
  root.querySelector('[data-role="inspCloseBtn"]').addEventListener('click', () => {
    app.inspectorOpen = false;
    renderAll();
  });
  root.querySelector('[data-role="popoverCloseBtn"]').addEventListener('click', () => {
    app.popoverOpen = false;
    renderAll();
  });

  /* 제목 / 설명 편집 */
  el.titleInput.addEventListener('input', () => {
    app.title = el.titleInput.value;
    renderAll();
  });
  el.noteAddBtn.addEventListener('click', () => {
    app.noteFocused = true;
    renderAll();
    el.noteEditor.focus();
  });
  el.noteEditor.addEventListener('focus', () => {
    app.noteFocused = true;
    renderAll();
  });
  el.noteEditor.addEventListener('blur', () => {
    app.noteFocused = false;
    renderAll();
  });
  el.noteEditor.addEventListener('input', () => {
    app.note = el.noteEditor.value;
    renderAll();
  });

  /* 제어 & 증감 도크 */
  el.primaryBtn.addEventListener('click', toggleRunPause);
  el.resetBtn.addEventListener('click', requestReset);
  el.lapBtn.addEventListener('click', () => {
    app.timer = transitionTimer(app.timer, { type: 'record' });
    app.lapsOpen = true;
    renderAll();
  });
  el.lapDrawerBtn.addEventListener('click', () => {
    app.lapsOpen = !app.lapsOpen;
    if (app.lapsOpen && app.latestSurface?.overlayPanels) app.inspectorOpen = false;
    renderAll();
  });
  el.nudgeDock.addEventListener('click', (e) => {
    const btn = e.target.closest('[data-nudge]');
    if (!btn) return;
    app.timer = transitionTimer(app.timer, { type: 'adjust', ms: Number(btn.dataset.nudge) });
    renderAll();
  });

  /* 초기화 확인 다이얼로그 */
  root.querySelector('[data-role="confirmCancel"]').addEventListener('click', () => {
    app.confirmResetOpen = false;
    renderAll();
  });
  root.querySelector('[data-role="confirmOk"]').addEventListener('click', () => {
    app.confirmResetOpen = false;
    app.timer = transitionTimer(sampleTimer(app.timer), { type: 'reset' });
    renderAll();
  });

  /* 빠른 시간 입력 */
  root.querySelector('[data-role="quickApply"]').addEventListener('click', () => {
    const res = parseQuickDuration(el.quickInput.value);
    if (!res.ok) {
      el.quickErr.textContent = res.error;
      el.quickErr.hidden = false;
      return;
    }
    app.timer = transitionTimer(app.timer, { type: 'set', ms: res.ms });
    closeQuickInput();
    renderAll();
  });
  root.querySelector('[data-role="quickCancel"]').addEventListener('click', closeQuickInput);
  el.quickInput.addEventListener('keydown', (e) => {
    if (e.key === 'Enter') root.querySelector('[data-role="quickApply"]').click();
    else if (e.key === 'Escape') closeQuickInput();
  });

  /* 인스펙터 & 팝오버 공통 위임 이벤트 */
  function handlePrefsClick(e) {
    const stepBtn = e.target.closest('[data-scale-step]');
    if (stepBtn) {
      const key = stepBtn.dataset.scaleKey;
      const delta = Number(stepBtn.dataset.scaleStep);
      app.displayPrefs[key] = stepDisplayScale(key, app.displayPrefs[key], delta);
      renderAll();
      return;
    }
    const presetBtn = e.target.closest('[data-scale-preset]');
    if (presetBtn) {
      app.displayPrefs[presetBtn.dataset.scaleKey] = Number(presetBtn.dataset.scalePreset);
      renderAll();
      return;
    }
    const alignBtn = e.target.closest('[data-align]');
    if (alignBtn) {
      app.displayPrefs.noteAlign = alignBtn.dataset.align;
      renderAll();
      return;
    }
    const focusBtn = e.target.closest('[data-focus]');
    if (focusBtn) {
      app.displayPrefs.layoutFocus = focusBtn.dataset.focus;
      renderAll();
      return;
    }
    if (e.target.closest('[data-display-reset]')) {
      app.displayPrefs = { ...DISPLAY_PRESET_RESET };
      renderAll();
      return;
    }
    const fontBtn = e.target.closest('[data-font-id]');
    if (fontBtn) {
      updateFontMetrics(fontBtn.dataset.fontId);
      return;
    }
    const pBtn = e.target.closest('[data-preset-min]');
    if (pBtn) {
      const ms = Number(pBtn.dataset.presetMin) * 60000;
      app.timer = transitionTimer(app.timer, { type: 'toggleMode', kind: 'digital' });
      app.timer = transitionTimer(app.timer, { type: 'set', ms });
      renderAll();
      return;
    }
    const kindBtn = e.target.closest('[data-kind-btn]');
    if (kindBtn) {
      app.timer = transitionTimer(app.timer, { type: 'toggleMode', kind: kindBtn.dataset.kindBtn });
      renderAll();
      return;
    }
    const leadBtn = e.target.closest('[data-warn-lead]');
    if (leadBtn) {
      app.soundPrefs.warningLeadSeconds = Number(leadBtn.dataset.warnLead);
      renderAll();
      return;
    }
    const durBtn = e.target.closest('[data-warn-dur]');
    if (durBtn) {
      const raw = durBtn.dataset.warnDur;
      app.soundPrefs.warningDurationSeconds = raw === 'always' ? null : Number(raw);
      renderAll();
      return;
    }
    const previewBtn = e.target.closest('[data-preview-sound]');
    if (previewBtn) {
      const role = previewBtn.dataset.previewSound;
      if (role === 'tick') sound.tick(app.soundPrefs.tickSound);
      else if (role === 'warning') sound.warning(app.soundPrefs.warningSound);
      else sound.end(app.soundPrefs.endSound);
    }
  }
  el.inspector.addEventListener('click', handlePrefsClick);
  el.widgetPopover.addEventListener('click', handlePrefsClick);

  const commitMinSec = () => {
    const m = Math.max(0, Math.min(60, Number(el.minInput.value) || 0));
    const s = Math.max(0, Math.min(59, Number(el.secInput.value) || 0));
    const ms = Math.max(1000, Math.min(3600000, (m * 60 + s) * 1000));
    app.timer = transitionTimer(app.timer, { type: 'set', ms });
    renderAll();
  };
  el.minInput.addEventListener('change', commitMinSec);
  el.secInput.addEventListener('change', commitMinSec);

  el.inspector.addEventListener('change', (e) => {
    const t = e.target;
    if (t.dataset.soundToggle) app.soundPrefs[t.dataset.soundToggle] = t.checked;
    if (t.dataset.soundSelect) app.soundPrefs[t.dataset.soundSelect] = t.value;
  });

  /* 키보드 단축키 & 전체화면 3초 유휴 숨김 */
  let idleTimer = null;
  const resetIdle = () => {
    el.win.dataset.idle = 'false';
    clearTimeout(idleTimer);
    if (app.simMode === 'fullscreen') {
      idleTimer = setTimeout(() => {
        el.win.dataset.idle = 'true';
      }, 3000);
    }
  };
  el.win.addEventListener('pointermove', resetIdle);

  window.addEventListener('keydown', (e) => {
    resetIdle();
    const tag = document.activeElement?.tagName;
    const editing = tag === 'INPUT' || tag === 'TEXTAREA' || tag === 'SELECT';
    if (e.key === 'Escape') {
      if (app.confirmResetOpen) {
        app.confirmResetOpen = false;
        renderAll();
      } else if (app.quickOpen) closeQuickInput();
      else if (app.popoverOpen) {
        app.popoverOpen = false;
        renderAll();
      } else if (app.simMode === 'fullscreen') setSimMode('standard');
      else if (app.latestSurface?.overlayPanels && (app.inspectorOpen || app.lapsOpen)) {
        app.inspectorOpen = false;
        app.lapsOpen = false;
        renderAll();
      }
      return;
    }
    if (editing) return;
    if (e.code === 'Space') {
      e.preventDefault();
      toggleRunPause();
    } else if (e.key === '/') {
      e.preventDefault();
      openQuickInput();
    } else if ((e.key === 'l' || e.key === 'L') && app.timer.kind === 'stopwatch') {
      app.timer = transitionTimer(app.timer, { type: 'record' });
      renderAll();
    }
  });

  /* ResizeObserver 2중 분리 관찰 */
  const ro = new ResizeObserver(() => renderAll());
  ro.observe(el.win);
  ro.observe(el.main);

  /* 메인 틱 루프 (alarmPlan 통합) */
  function tickLoop() {
    const s = sampleTimer(app.timer);
    if (s.phase === 'running') {
      const sec = Math.ceil(s.remainingMs / 1000);
      if (sec !== app.lastTickSec) {
        app.lastTickSec = sec;
        const plan = alarmPlan(s, app.soundPrefs, alarmTracker);
        if (plan?.tick) sound.tick(app.soundPrefs.tickSound);
        if (plan && plan.warningIn !== null && plan.warningIn <= 0.05 && app.warningPlayedRun !== s.runId) {
          app.warningPlayedRun = s.runId;
          sound.warning(app.soundPrefs.warningSound);
        }
      }
      renderAll();
    } else if (s.phase === 'completed' && app.timer.phase === 'running') {
      app.timer = s;
      if (app.soundPrefs.endEnabled && app.endPlayedRun !== s.runId) {
        app.endPlayedRun = s.runId;
        sound.end(app.soundPrefs.endSound);
      }
      renderAll();
    }
    requestAnimationFrame(tickLoop);
  }
  requestAnimationFrame(tickLoop);

  /* 초기 진입 */
  el.titleInput.value = app.title;
  el.noteEditor.value = app.note;
  mountFace(initialTab);
  updateFontMetrics('mono');

  /* Playwright / 검증용 디버그 브리지 */
  window.__timerV2 = {
    getSnapshot: () => ({
      tabId: app.tabId,
      theme: app.theme,
      simMode: app.simMode,
      displayPrefs: { ...app.displayPrefs },
      fontId: app.fontId,
      fontMetrics: app.fontMetrics,
      surface: app.latestSurface,
      typography: app.latestTypography,
      timer: sampleTimer(app.timer),
    }),
    setSimMode,
    setTheme: (t) => {
      app.theme = t;
      document.documentElement.setAttribute('data-theme', t);
      renderAll();
    },
    setTab: (id) => mountFace(id),
    setFont: (id) => updateFontMetrics(id),
    setText: (title, note) => {
      if (title !== undefined) {
        app.title = title;
        el.titleInput.value = title;
      }
      if (note !== undefined) {
        app.note = note;
        el.noteEditor.value = note;
      }
      renderAll();
    },
    setDisplayPrefs: (patch) => {
      Object.assign(app.displayPrefs, patch);
      renderAll();
    },
    setPopoverOpen: (v) => {
      app.popoverOpen = !!v;
      renderAll();
    },
    setInspectorOpen: (v) => {
      app.inspectorOpen = !!v;
      renderAll();
    },
  };
}

function buildDisplayControlsHtml() {
  const titlePresets = TITLE_SCALE_PRESETS.map(
    (v) => `<button type="button" class="chip-btn" data-scale-key="titleScale" data-scale-preset="${v}">${v === 100 ? '자동' : v < 100 ? '작게' : v === 115 ? '크게' : '더 크게'}</button>`,
  ).join('');
  const notePresets = NOTE_SCALE_PRESETS.map(
    (v) => `<button type="button" class="chip-btn" data-scale-key="noteScale" data-scale-preset="${v}">${v === 100 ? '자동' : v < 100 ? '작게' : v === 120 ? '크게' : '더 크게'}</button>`,
  ).join('');
  return `
    <div class="scale-group">
      <div class="scale-top">
        <span class="scale-name">제목 글자 크기</span>
        <div class="scale-stepper">
          <button type="button" class="step-btn" data-scale-key="titleScale" data-scale-step="-5" aria-label="제목 줄이기">−</button>
          <span class="scale-val" data-pref-val="titleScale">100%</span>
          <button type="button" class="step-btn" data-scale-key="titleScale" data-scale-step="5" aria-label="제목 키우기">+</button>
        </div>
      </div>
      <div class="scale-presets">${titlePresets}</div>
    </div>

    <div class="scale-group">
      <div class="scale-top">
        <span class="scale-name">설명 글자 크기</span>
        <div class="scale-stepper">
          <button type="button" class="step-btn" data-scale-key="noteScale" data-scale-step="-5" aria-label="설명 줄이기">−</button>
          <span class="scale-val" data-pref-val="noteScale">100%</span>
          <button type="button" class="step-btn" data-scale-key="noteScale" data-scale-step="5" aria-label="설명 키우기">+</button>
        </div>
      </div>
      <div class="scale-presets">${notePresets}</div>
    </div>

    <div class="insp-label"><span>설명 정렬</span></div>
    <div class="seg-row">
      <button type="button" class="chip-btn" data-align="auto">자동</button>
      <button type="button" class="chip-btn" data-align="center">가운데</button>
      <button type="button" class="chip-btn" data-align="left">왼쪽</button>
    </div>

    <div class="insp-label"><span>화면 비중</span></div>
    <div class="seg-row">
      <button type="button" class="chip-btn" data-focus="balanced">균형</button>
      <button type="button" class="chip-btn" data-focus="note">설명 강조</button>
      <button type="button" class="chip-btn" data-focus="timer">시계 강조</button>
    </div>

    <button type="button" class="btn sm" data-display-reset style="width:100%;">표시 기본값 되돌리기</button>
  `;
}

function buildSoundSelectOptions(role, selectedId) {
  const groups = SOUND_GROUPS[role] || {};
  const list = SOUND_LIBRARY[role] || [];
  const byGroup = {};
  for (const item of list) {
    if (!byGroup[item.group]) byGroup[item.group] = [];
    byGroup[item.group].push(item);
  }
  return Object.entries(byGroup)
    .map(([gKey, opts]) => {
      const label = groups[gKey] || gKey;
      const items = opts
        .map((o) => `<option value="${o.id}" ${o.id === selectedId ? 'selected' : ''}>${o.label}</option>`)
        .join('');
      return `<optgroup label="${label}">${items}</optgroup>`;
    })
    .join('');
}

function buildShellHtml() {
  const displayHtml = buildDisplayControlsHtml();
  const presetHtml = PRESETS.map(
    (m) => `<button type="button" class="chip-btn" data-preset-min="${m}">${m === 0.5 ? '30초' : `${m}분`}</button>`,
  ).join('');
  const fontHtml = FONT_PRESETS.map(
    (f) => `<button type="button" class="font-card-btn" data-font-id="${f.id}">
      <span class="font-card-sample" style="font-family:${f.stack.replace(/"/g, "'")}">05:00 · ${f.label}</span>
      <span class="font-card-sub">${f.desc}</span>
    </button>`,
  ).join('');
  const warnLeadHtml = WARNING_LEADS.map(
    (s) => `<button type="button" class="chip-btn" data-warn-lead="${s}">${s}초</button>`,
  ).join('');
  const warnDurHtml = WARNING_DURATIONS.map(
    (s) => `<button type="button" class="chip-btn" data-warn-dur="${s === null ? 'always' : s}">${s === null ? '계속' : `${s}초`}</button>`,
  ).join('');

  return `
    <header class="proto-dock">
      <div class="proto-dock-left">
        <a class="proto-brand" href="./index.html"><span class="proto-dot"></span>슉쇽 타이머 v2 · 전체 비교</a>
        <div class="proto-group">
          <button type="button" class="proto-btn active" data-sim="standard">일반 창</button>
          <button type="button" class="proto-btn" data-sim="narrow">좁은 창 · 드로어</button>
          <button type="button" class="proto-btn" data-sim="card">위젯 카드</button>
          <button type="button" class="proto-btn" data-sim="strip">스트립</button>
          <button type="button" class="proto-btn" data-sim="tall">톨</button>
          <button type="button" class="proto-btn" data-sim="fullscreen">전체화면</button>
        </div>
      </div>
      <div class="proto-dock-center">
        <span class="proto-badge" data-role="surfaceBadge">형태: standard</span>
      </div>
      <div class="proto-dock-right">
        <div class="proto-group">
          <button type="button" class="proto-btn" data-demo-phase="ready">준비</button>
          <button type="button" class="proto-btn warn" data-demo-phase="warning">예고</button>
          <button type="button" class="proto-btn done" data-demo-phase="completed">완료</button>
        </div>
      </div>
    </header>

    <main class="stage-canvas">
      <section class="timer-window" data-role="timerWindow">
        <!-- 상단 통합 타이틀바 + 7종 시계 탭 -->
        <header class="titlebar">
          <div class="titlebar-left">
            <div class="traffic-lights" aria-hidden="true">
              <span class="traffic-dot tl-close"></span>
              <span class="traffic-dot tl-min"></span>
              <span class="traffic-dot tl-full"></span>
            </div>
            <span class="phase-pill" data-role="phasePill">
              <span class="phase-dot"></span>
              <span data-role="phaseText">준비됨</span>
            </span>
          </div>

          <nav class="clock-tabs" data-role="clockTabs" aria-label="시계 디자인 선택"></nav>

          <div class="titlebar-actions">
            <button type="button" class="icon-btn" data-role="themeBtn" title="라이트/다크 전환">${INK_ICONS.moon}</button>
            <button type="button" class="icon-btn" data-role="pinBtn" title="항상 위에 고정">${INK_ICONS.pin}</button>
            <button type="button" class="icon-btn" data-role="captureBtn" title="화면 캡처·녹화 시 숨기기">${INK_ICONS.eyeOff}</button>
            <button type="button" class="icon-btn" data-role="widgetBtn" title="위젯 모드 전환">${INK_ICONS.pip}</button>
            <button type="button" class="icon-btn" data-role="fullBtn" title="전체화면 전환">${INK_ICONS.expand}</button>
            <button type="button" class="icon-btn active" data-role="inspBtn" title="설정 패널 열기/닫기">${INK_ICONS.sliders}</button>
          </div>
        </header>

        <div class="workspace">
          <div class="drawer-backdrop" data-role="drawerBackdrop" hidden></div>

          <div class="timer-main" data-role="timerMain">
            <!-- 위젯 전용 플로팅 액션 필 -->
            <div class="widget-micro-actions">
              <button type="button" class="widget-micro-btn" data-role="microPopoverBtn" title="글자 크기·비중">Aa</button>
              <button type="button" class="widget-micro-btn" data-role="microPinBtn" title="항상 위">${INK_ICONS.pin}</button>
              <button type="button" class="widget-micro-btn" data-role="microExpandBtn" title="일반 창으로 복귀">${INK_ICONS.expand}</button>
            </div>

            <!-- 1. 활동 제목 + 바로 밑 활동 설명 (모든 7종 시계 100% 통일) -->
            <div class="timer-header-block">
              <div class="timer-title-row">
                <span class="timer-title-spacer"></span>
                <input type="text" class="timer-title-input" data-role="titleInput" placeholder="활동 제목 입력" aria-label="타이머 제목" />
                <div class="timer-title-tools">
                  <span class="anti-wrap-pill" data-role="wrapPill">줄바꿈 방지 <strong>1줄</strong></span>
                </div>
              </div>

              <div class="timer-note-wrap">
                <button type="button" class="note-add-pill" data-role="noteAddBtn" hidden>${INK_ICONS.plus}<span>설명 추가</span></button>
                <textarea class="timer-note-editor" data-role="noteEditor" rows="1" placeholder="제목 아래에 학생·업무 안내 설명을 적어 주세요." aria-label="타이머 설명"></textarea>
              </div>
            </div>

            <!-- 2. 중앙 시계 무대 (이 영역만 선택된 탭 디자인으로 교체됨) -->
            <div class="clock-stage" data-role="clockStage"></div>

            <!-- 3. 하단 통합 컨트롤 독 -->
            <footer class="timer-controls">
              <div class="control-primary-row">
                <button type="button" class="btn primary" data-role="primaryBtn">${INK_ICONS.play}<span>시작</span></button>
                <button type="button" class="btn" data-role="lapBtn" hidden>${INK_ICONS.flag}<span>구간 기록</span></button>
                <button type="button" class="btn" data-role="lapDrawerBtn" hidden>${INK_ICONS.list}<span>기록 목록</span></button>
                <button type="button" class="btn" data-role="resetBtn">${INK_ICONS.reset}<span>초기화</span></button>
              </div>
              <div class="nudge-dock" data-role="nudgeDock"></div>
            </footer>

            <!-- 빠른 시간 입력 팝오버 -->
            <div class="quick-input-pop" data-role="quickPop" hidden>
              <div class="insp-label"><span>빠른 시간 입력 (/)</span></div>
              <div class="quick-input-row">
                <input type="text" data-role="quickInput" placeholder="예: 5, 2:30, 90s, 15분" />
                <button type="button" class="btn primary sm" data-role="quickApply">적용</button>
                <button type="button" class="btn sm" data-role="quickCancel">취소</button>
              </div>
              <div class="quick-input-help">숫자만 입력하면 분 단위(예: 12 → 12분), 90s·2:30·1m 30s도 가능합니다.</div>
              <div class="quick-input-err" data-role="quickErr" hidden></div>
            </div>
          </div>

          <!-- 크로노/스톱워치 구간 기록 패널 -->
          <aside class="lap-panel" data-role="lapPanel" hidden>
            <div class="insp-head">
              <h3>구간 기록</h3>
            </div>
            <div data-role="lapList" style="display:flex;flex-direction:column;gap:6px;"></div>
          </aside>

          <!-- 우측 통합 설정 인스펙터 (폭 <820px 시 자동 오버레이 드로어 전환) -->
          <aside class="timer-inspector" data-role="inspector">
            <div class="insp-head">
              <h3>타이머 설정</h3>
              <button type="button" class="icon-btn" data-role="inspCloseBtn" aria-label="설정 닫기">${INK_ICONS.close}</button>
            </div>

            <div class="insp-section">
              <div class="insp-label">
                <span>동작 모드 · 시간 설정</span>
              </div>
              <div class="seg-row" style="grid-template-columns:1fr 1fr;">
                <button type="button" class="chip-btn active" data-kind-btn="digital">카운트다운</button>
                <button type="button" class="chip-btn" data-kind-btn="stopwatch">스톱워치</button>
              </div>
              <div class="time-input-row">
                <label class="time-num-field">
                  <input type="number" min="0" max="60" data-role="minInput" value="5" />
                  <span>분</span>
                </label>
                <label class="time-num-field">
                  <input type="number" min="0" max="59" data-role="secInput" value="00" />
                  <span>초</span>
                </label>
              </div>
              <div class="preset-grid">${presetHtml}</div>
            </div>

            <div class="insp-section">
              <div class="insp-label"><span>숫자 글꼴 (캔버스 메트릭 자동 보정)</span></div>
              <div class="font-grid">${fontHtml}</div>
              <div class="metrics-readout" data-role="metricsReadout">실측 중…</div>
            </div>

            <div class="insp-section">
              <div class="insp-label"><span>제목 · 설명 크기 및 화면 비중</span></div>
              ${displayHtml}
            </div>

            <div class="insp-section">
              <div class="insp-label"><span>소리 및 종료 예고 알림</span></div>
              <div class="sound-row">
                <label class="toggle"><input type="checkbox" data-sound-toggle="tickEnabled" /> 시계음</label>
                <select data-sound-select="tickSound">${buildSoundSelectOptions('tick', 'clock-closeup')}</select>
                <button type="button" class="btn sm" data-preview-sound="tick">재생</button>
              </div>
              <div class="sound-row">
                <label class="toggle"><input type="checkbox" data-sound-toggle="warningEnabled" checked /> 예고음</label>
                <select data-sound-select="warningSound">${buildSoundSelectOptions('warning', 'double-beep')}</select>
                <button type="button" class="btn sm" data-preview-sound="warning">재생</button>
              </div>
              <div class="insp-label"><span>예고 시점 (남은 시간)</span></div>
              <div class="preset-grid">${warnLeadHtml}</div>
              <div class="insp-label"><span>예고음 지속</span></div>
              <div class="preset-grid">${warnDurHtml}</div>
              <div class="sound-row">
                <label class="toggle"><input type="checkbox" data-sound-toggle="endEnabled" checked /> 종료음</label>
                <select data-sound-select="endSound">${buildSoundSelectOptions('end', 'winning-chimes')}</select>
                <button type="button" class="btn sm" data-preview-sound="end">재생</button>
              </div>
            </div>
          </aside>

          <!-- 위젯 전용 표시 설정 팝오버 -->
          <div class="widget-popover" data-role="widgetPopover" hidden>
            <div class="insp-head">
              <h3>위젯 표시 설정</h3>
              <button type="button" class="icon-btn" data-role="popoverCloseBtn" aria-label="닫기">${INK_ICONS.close}</button>
            </div>
            ${displayHtml}
          </div>

          <!-- 초기화 확인 다이얼로그 -->
          <div class="confirm-overlay" data-role="confirmOverlay" hidden>
            <div class="confirm-card">
              <h4>타이머를 초기화할까요?</h4>
              <p>진행 중이던 경과 시간과 랩 기록이 초기 설정으로 돌아갑니다.</p>
              <div class="confirm-actions">
                <button type="button" class="btn sm" data-role="confirmCancel">계속 진행</button>
                <button type="button" class="btn primary sm" data-role="confirmOk">초기화</button>
              </div>
            </div>
          </div>
        </div>
      </section>
    </main>
  `;
}

Object.assign(T, { mountUnifiedTimerShell });
})();
