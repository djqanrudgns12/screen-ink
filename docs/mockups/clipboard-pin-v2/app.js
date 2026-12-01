(function () {
  'use strict';

  // ==================== 1. 테마·팔레트·폰트·샘플 정의 ====================
  const THEMES = [
    { id: 'frosted-tahoe', label: '타호 글래스', dot: '#E8F1FF', tone: 'light' },
    { id: 'obsidian-glass', label: '옵시디언', dot: '#1D202A', tone: 'dark' },
    { id: 'butter-note', label: '버터 노트', dot: '#FAF2DC', tone: 'light' },
    { id: 'mist-slate', label: '미스트 슬레이트', dot: '#E7ECF2', tone: 'light' },
    { id: 'studio-window', label: '스튜디오 창', dot: '#F4F5F8', tone: 'light' },
    { id: 'sage-botanical', label: '세이지', dot: '#E8F0EA', tone: 'light' },
    { id: 'lavender-mist', label: '라벤더', dot: '#EBE8FE', tone: 'light' },
  ];

  const FONTS = [
    { name: 'Freesentation', short: '고딕', stack: '"Freesentation", -apple-system, BlinkMacSystemFont, sans-serif' },
    { name: 'Paperlogy', short: '제목', stack: '"Paperlogy", "Freesentation", -apple-system, sans-serif' },
    { name: 'IBM Plex Mono', short: '코드', stack: '"IBM Plex Mono", ui-monospace, Menlo, monospace' },
    { name: 'Malgun Gothic', short: '맑은', stack: '"Malgun Gothic", "Apple SD Gothic Neo", sans-serif' },
  ];

  const FONT_PRESETS = [10, 11, 12, 13, 14, 16, 18, 20, 24, 28, 32, 40, 48, 64, 72, 96];

  const REC_TEXT_COLORS_LIGHT = ['#141518', '#E5484D', '#D97706', '#15803D', '#2563EB', '#7C3AED', '#DB2777', '#64748B'];
  const REC_TEXT_COLORS_DARK = ['#F8FAFC', '#FF6B6B', '#FFB020', '#34D399', '#60A5FA', '#A78BFA', '#F472B6', '#94A3B8'];
  const REC_BG_COLORS = [
    'rgba(254, 240, 138, 0.72)',
    'rgba(254, 215, 170, 0.72)',
    'rgba(187, 247, 208, 0.68)',
    'rgba(186, 230, 253, 0.72)',
    'rgba(221, 214, 254, 0.72)',
    'rgba(251, 207, 232, 0.72)',
    'rgba(226, 232, 240, 0.70)',
    'rgba(255, 159, 10, 0.36)',
  ];

  // Tidy Task editorConstants.js 60색 팔레트
  const PALETTE_60 = [
    '#000000', '#434343', '#666666', '#999999', '#b7b7b7', '#cccccc', '#d9d9d9', '#efefef', '#f3f3f3', '#ffffff',
    '#980000', '#ff0000', '#ff9900', '#ffff00', '#00ff00', '#00ffff', '#4a86e8', '#0000ff', '#9900ff', '#ff00ff',
    '#e6b8af', '#f4cccc', '#fce5cd', '#fff2cc', '#d9ead3', '#d0e0e3', '#c9daf8', '#cfe2f3', '#d9d2e9', '#ead1dc',
    '#cc4125', '#e06666', '#f6b26b', '#ffd966', '#93c47d', '#76a5af', '#6d9eeb', '#6fa8dc', '#8e7cc3', '#c27ba0',
    '#a61c00', '#cc0000', '#e69138', '#f1c232', '#6aa84f', '#45818e', '#3c78d8', '#3d85c6', '#674ea7', '#a64d79',
    '#85200c', '#990000', '#b45f06', '#bf9000', '#38761d', '#134f5c', '#1155cc', '#0b5394', '#351c75', '#741b47',
  ];

  const TEXT_SAMPLES = {
    notice: {
      tag: 'NOTE',
      fontFamily: 'Freesentation',
      text:
        '오늘 4교시 모둠 발표 안내\n' +
        '• 발표 시간은 모둠당 3분, 질의응답 1분입니다.\n' +
        '• 핵심 키워드와 근거 자료는 노란 형광펜으로 강조해 두세요.\n' +
        '• 변(가로/세로)을 끌면 박스 크기, 모서리를 끌면 글자 크기가 커집니다!',
      runs: [
        { start: 0, end: 13, bold: true, sizeRatio: 1.15 },
        { start: 42, end: 52, bold: true, color: '#2563EB' },
        { start: 67, end: 73, bold: true, bg: 'rgba(254, 240, 138, 0.72)' },
      ],
    },
    long: {
      tag: 'LONG NOTE',
      fontFamily: 'Freesentation',
      text: Array.from({ length: 40 }, (_, i) => {
        const n = i + 1;
        return `${String(n).padStart(2, '0')}. 긴 노트 열람 테스트 — 외부 하단 비모달 팝업이 노트를 전혀 가리지 않습니다.`;
      }).join('\n'),
      runs: [{ start: 0, end: 17, bold: true, color: '#D97706' }],
    },
    code: {
      tag: 'SNIPPET',
      fontFamily: 'IBM Plex Mono',
      text:
        'pub fn place_pin_toolbar(pin_rect: PhysRect, bar: (f64, f64), work: PhysRect) -> ToolbarPlacement {\n' +
        '    // 1순위: 노트 하단 외부(Below) → Above → Right/Left → BottomDocked\n' +
        '    place_below_or_flip(pin_rect, bar, work)\n' +
        '}',
      runs: [
        { start: 0, end: 6, bold: true, color: '#7C3AED' },
        { start: 102, end: 158, italic: true, color: '#64748B' },
      ],
    },
  };

  // ==================== 2. 순수 문자 오프셋 리치텍스트 엔진 ====================
  const STYLE_KEYS = ['bold', 'italic', 'underline', 'color', 'bg', 'fontFamily', 'sizeRatio'];

  function cloneRun(r) {
    const out = { start: r.start, end: r.end };
    for (const k of STYLE_KEYS) {
      if (r[k] !== undefined && r[k] !== false && r[k] !== '') out[k] = r[k];
    }
    return out;
  }

  function sameStyle(a, b) {
    for (const k of STYLE_KEYS) {
      if ((a[k] ?? undefined) !== (b[k] ?? undefined)) return false;
    }
    return true;
  }

  function hasAnyStyle(r) {
    return STYLE_KEYS.some((k) => r[k] !== undefined && r[k] !== false && r[k] !== '');
  }

  function normalizeRuns(runs, textLen) {
    const pts = new Set([0, textLen]);
    const valid = [];
    for (const raw of runs) {
      const s = Math.max(0, Math.min(textLen, Math.floor(raw.start)));
      const e = Math.max(0, Math.min(textLen, Math.floor(raw.end)));
      if (e > s && hasAnyStyle(raw)) {
        pts.add(s);
        pts.add(e);
        valid.push({ ...cloneRun(raw), start: s, end: e });
      }
    }
    const sortedPts = [...pts].sort((a, b) => a - b);
    const merged = [];
    for (let i = 0; i < sortedPts.length - 1; i++) {
      const a = sortedPts[i];
      const b = sortedPts[i + 1];
      if (b <= a) continue;
      const combined = { start: a, end: b };
      for (const r of valid) {
        if (r.start <= a && r.end >= b) {
          for (const k of STYLE_KEYS) {
            if (r[k] !== undefined) combined[k] = r[k];
          }
        }
      }
      if (!hasAnyStyle(combined)) continue;
      const prev = merged[merged.length - 1];
      if (prev && prev.end === combined.start && sameStyle(prev, combined)) {
        prev.end = combined.end;
      } else {
        merged.push(combined);
      }
    }
    return merged;
  }

  function splitTextToSegments(text, runs) {
    const norm = normalizeRuns(runs, text.length);
    const out = [];
    let cursor = 0;
    for (const r of norm) {
      if (r.start > cursor) {
        out.push({ start: cursor, end: r.start, text: text.slice(cursor, r.start), style: {} });
      }
      out.push({ start: r.start, end: r.end, text: text.slice(r.start, r.end), style: r });
      cursor = r.end;
    }
    if (cursor < text.length) {
      out.push({ start: cursor, end: text.length, text: text.slice(cursor), style: {} });
    }
    return out;
  }

  function applyRunPatch(runs, textLen, selStart, selEnd, patch) {
    if (selEnd <= selStart) return runs;
    const segs = [];
    const pts = new Set([0, textLen, selStart, selEnd]);
    for (const r of runs) {
      pts.add(Math.max(0, Math.min(textLen, r.start)));
      pts.add(Math.max(0, Math.min(textLen, r.end)));
    }
    const sorted = [...pts].sort((a, b) => a - b);
    for (let i = 0; i < sorted.length - 1; i++) {
      const a = sorted[i];
      const b = sorted[i + 1];
      if (b <= a) continue;
      const cur = { start: a, end: b };
      for (const r of runs) {
        if (r.start <= a && r.end >= b) {
          for (const k of STYLE_KEYS) {
            if (r[k] !== undefined) cur[k] = r[k];
          }
        }
      }
      if (a >= selStart && b <= selEnd) {
        for (const [k, v] of Object.entries(patch)) {
          if (v === undefined || v === null || v === false || v === '') delete cur[k];
          else cur[k] = v;
        }
      }
      if (hasAnyStyle(cur)) segs.push(cur);
    }
    return normalizeRuns(segs, textLen);
  }

  function clearRunRange(runs, textLen, selStart, selEnd) {
    return applyRunPatch(runs, textLen, selStart, selEnd, {
      bold: false, italic: false, underline: false,
      color: '', bg: '', fontFamily: '', sizeRatio: undefined,
    });
  }

  function readSelectionStyle(text, runs, cardStyle, selStart, selEnd) {
    const segs = splitTextToSegments(text, runs).filter((s) => s.end > selStart && s.start < selEnd);
    if (segs.length === 0) {
      return {
        fontFamily: cardStyle.fontFamily,
        fontSizePx: cardStyle.fontSizePx,
        allBold: cardStyle.bold,
        allItalic: false,
        allUnderline: false,
        color: cardStyle.color,
        bg: '',
        isMixedFont: false,
        isMixedSize: false,
        isMixedColor: false,
      };
    }
    const fonts = new Set();
    const sizes = new Set();
    const colors = new Set();
    let allBold = true;
    let allItalic = true;
    let allUnderline = true;
    let firstBg = '';

    for (const seg of segs) {
      const st = seg.style;
      const f = st.fontFamily || cardStyle.fontFamily;
      const sz = Math.round((cardStyle.fontSizePx * (st.sizeRatio || 1)) * 2) / 2;
      const col = st.color || cardStyle.color || '';
      const bold = st.bold !== undefined ? Boolean(st.bold) : Boolean(cardStyle.bold);
      fonts.add(f);
      sizes.add(sz);
      colors.add(col);
      if (!bold) allBold = false;
      if (!st.italic) allItalic = false;
      if (!st.underline) allUnderline = false;
      if (!firstBg && st.bg) firstBg = st.bg;
    }

    return {
      fontFamily: fonts.size > 1 ? '' : [...fonts][0],
      fontSizePx: sizes.size > 1 ? null : [...sizes][0],
      allBold,
      allItalic,
      allUnderline,
      color: colors.size > 1 ? '' : [...colors][0],
      bg: firstBg,
      isMixedFont: fonts.size > 1,
      isMixedSize: sizes.size > 1,
      isMixedColor: colors.size > 1,
    };
  }

  // ==================== 3. DOM ↔ 문자 오프셋 양방향 매핑 ====================
  function domSelectionToOffsets(bodyEl) {
    const sel = window.getSelection();
    if (!sel || sel.rangeCount === 0 || sel.isCollapsed) return null;
    const range = sel.getRangeAt(0);
    if (!bodyEl.contains(range.startContainer) || !bodyEl.contains(range.endContainer)) return null;

    function nodeOffsetToChar(container, offset) {
      if (container === bodyEl) {
        const child = bodyEl.childNodes[offset];
        if (child && child instanceof HTMLElement && child.dataset.runStart != null) {
          return Number(child.dataset.runStart);
        }
        return Number(bodyEl.dataset.textLen || 0);
      }
      let span = container instanceof HTMLElement ? container : container.parentElement;
      while (span && span.parentElement !== bodyEl) span = span.parentElement;
      if (!span || span.dataset.runStart == null) return 0;
      return Number(span.dataset.runStart) + offset;
    }

    const a = nodeOffsetToChar(range.startContainer, range.startOffset);
    const b = nodeOffsetToChar(range.endContainer, range.endOffset);
    const start = Math.min(a, b);
    const end = Math.max(a, b);
    return end > start ? { start, end } : null;
  }

  function offsetsToDomSelection(bodyEl, start, end) {
    const spans = bodyEl.querySelectorAll('[data-run-start]');
    let startNode = null;
    let startOff = 0;
    let endNode = null;
    let endOff = 0;

    for (const span of spans) {
      const rs = Number(span.dataset.runStart);
      const re = Number(span.dataset.runEnd);
      const textNode = span.firstChild;
      if (!textNode || textNode.nodeType !== Node.TEXT_NODE) continue;
      if (!startNode && start >= rs && start <= re) {
        startNode = textNode;
        startOff = Math.min(textNode.length, Math.max(0, start - rs));
      }
      if (!endNode && end >= rs && end <= re) {
        endNode = textNode;
        endOff = Math.min(textNode.length, Math.max(0, end - rs));
      }
    }
    if (!startNode || !endNode) return null;
    const range = document.createRange();
    range.setStart(startNode, startOff);
    range.setEnd(endNode, endOff);
    const sel = window.getSelection();
    sel.removeAllRanges();
    sel.addRange(range);
    return range;
  }

  // ==================== 4. 고화질 캔버스 이미지 소스 & 2단계 다운샘플 ====================
  function buildSourceCanvas(kind) {
    const c = document.createElement('canvas');
    if (kind === 'ui') {
      c.width = 960;
      c.height = 580;
      const ctx = c.getContext('2d');
      const bg = ctx.createLinearGradient(0, 0, 960, 580);
      bg.addColorStop(0, '#141720');
      bg.addColorStop(1, '#1E2433');
      ctx.fillStyle = bg;
      ctx.fillRect(0, 0, 960, 580);

      ctx.fillStyle = 'rgba(255,255,255,0.035)';
      ctx.fillRect(0, 0, 210, 580);
      ctx.fillStyle = 'rgba(255,255,255,0.08)';
      ctx.fillRect(210, 0, 1, 580);

      [['#FF5F57', 36], ['#FEBC2E', 60], ['#28C840', 84]].forEach(([col, cx]) => {
        ctx.fillStyle = col;
        ctx.beginPath();
        ctx.arc(cx, 34, 7, 0, Math.PI * 2);
        ctx.fill();
      });

      ctx.fillStyle = 'rgba(255,159,10,0.22)';
      ctx.fillRect(26, 76, 158, 34);
      ctx.fillStyle = '#FFB020';
      ctx.font = '600 16px Freesentation, sans-serif';
      ctx.fillText('화면 화질 점검', 40, 98);

      ['캡처 파이프라인', '다운샘플링 2단계', '8방향 리사이즈', '원본 픽셀 보존'].forEach((label, idx) => {
        ctx.fillStyle = 'rgba(255,255,255,0.68)';
        ctx.font = '400 15px Freesentation, sans-serif';
        ctx.fillText(label, 38, 148 + idx * 38);
      });

      ctx.fillStyle = '#F8FAFC';
      ctx.font = '600 28px Paperlogy, Freesentation, sans-serif';
      ctx.fillText('고해상도 텍스트 · 차트 화질 보전 테스트 (960×580)', 250, 58);

      ctx.fillStyle = 'rgba(43, 163, 107, 0.2)';
      ctx.fillRect(250, 74, 218, 28);
      ctx.fillStyle = '#4ADE80';
      ctx.font = '600 13px "IBM Plex Mono", monospace';
      ctx.fillText('LOSSLESS SOURCE · 1:1 READY', 262, 93);

      [
        ['1-PASS 대비', 'Lanczos3', '#38BDF8'],
        ['원본 보존', '100% BGRA', '#FF9F0A'],
        ['스냅 허용오차', '±5 pt', '#4ADE80'],
      ].forEach(([k, v, col], idx) => {
        const x = 250 + idx * 230;
        ctx.fillStyle = 'rgba(255,255,255,0.05)';
        ctx.fillRect(x, 124, 212, 114);
        ctx.strokeStyle = 'rgba(255,255,255,0.12)';
        ctx.lineWidth = 1.5;
        ctx.strokeRect(x, 124, 212, 114);

        ctx.fillStyle = '#94A3B8';
        ctx.font = '500 14px Freesentation, sans-serif';
        ctx.fillText(k, x + 18, 156);
        ctx.fillStyle = col;
        ctx.font = '600 26px "IBM Plex Mono", monospace';
        ctx.fillText(v, x + 18, 198);
        ctx.fillStyle = 'rgba(255,255,255,0.52)';
        ctx.font = '400 12px Freesentation, sans-serif';
        ctx.fillText('50% 이하 축소 시 글자 선명도 유지', x + 18, 224);
      });

      ctx.fillStyle = 'rgba(255,255,255,0.04)';
      ctx.fillRect(250, 264, 672, 278);
      ctx.strokeStyle = 'rgba(255,255,255,0.10)';
      ctx.strokeRect(250, 264, 672, 278);

      ctx.strokeStyle = 'rgba(255,255,255,0.06)';
      ctx.lineWidth = 1;
      for (let gy = 304; gy < 520; gy += 42) {
        ctx.beginPath();
        ctx.moveTo(270, gy);
        ctx.lineTo(902, gy);
        ctx.stroke();
      }

      const lineGrad = ctx.createLinearGradient(270, 0, 902, 0);
      lineGrad.addColorStop(0, '#38BDF8');
      lineGrad.addColorStop(0.55, '#FF9F0A');
      lineGrad.addColorStop(1, '#4ADE80');
      ctx.strokeStyle = lineGrad;
      ctx.lineWidth = 4;
      ctx.beginPath();
      ctx.moveTo(280, 470);
      ctx.bezierCurveTo(390, 460, 420, 355, 530, 378);
      ctx.bezierCurveTo(640, 400, 720, 305, 892, 326);
      ctx.stroke();

      ctx.fillStyle = '#CBD5E1';
      ctx.font = '400 13px Freesentation, sans-serif';
      ctx.fillText('※ 50% 이하로 축소하고 120ms 기다리면 2단계 고품질 다운샘플링이 적용됩니다.', 272, 520);
    } else {
      c.width = 640;
      c.height = 420;
      const ctx = c.getContext('2d');
      ctx.clearRect(0, 0, 640, 420);

      ctx.fillStyle = '#181A22';
      ctx.beginPath();
      ctx.roundRect(38, 44, 260, 260, 56);
      ctx.fill();
      ctx.strokeStyle = 'rgba(255,255,255,0.28)';
      ctx.lineWidth = 3;
      ctx.stroke();

      const dropGrad = ctx.createLinearGradient(110, 90, 220, 260);
      dropGrad.addColorStop(0, '#FFAE2B');
      dropGrad.addColorStop(1, '#FF5E3A');
      ctx.fillStyle = dropGrad;
      ctx.beginPath();
      ctx.moveTo(168, 92);
      ctx.bezierCurveTo(168, 92, 232, 162, 232, 206);
      ctx.arc(168, 206, 64, 0, Math.PI, false);
      ctx.bezierCurveTo(104, 162, 168, 92, 168, 92);
      ctx.fill();

      ctx.fillStyle = 'rgba(255,255,255,0.96)';
      ctx.beginPath();
      ctx.roundRect(262, 86, 332, 98, 24);
      ctx.fill();
      ctx.strokeStyle = 'rgba(15,23,42,0.16)';
      ctx.lineWidth = 2;
      ctx.stroke();

      ctx.fillStyle = '#16A34A';
      ctx.beginPath();
      ctx.arc(302, 135, 11, 0, Math.PI * 2);
      ctx.fill();
      ctx.fillStyle = '#10141C';
      ctx.font = '600 28px Freesentation, sans-serif';
      ctx.fillText('Alpha PNG 32-bit', 328, 145);

      ctx.fillStyle = '#0A84FF';
      ctx.beginPath();
      ctx.roundRect(284, 212, 290, 74, 37);
      ctx.fill();
      ctx.fillStyle = '#FFFFFF';
      ctx.font = '600 22px "IBM Plex Mono", monospace';
      ctx.fillText('PREMULTIPLIED LANCZOS', 308, 257);
    }
    return c;
  }

  function buildDownsampledCanvas(srcCanvas, targetW, targetH) {
    const w = Math.max(1, Math.round(targetW));
    const h = Math.max(1, Math.round(targetH));
    let cur = srcCanvas;
    while (cur.width * 0.5 > w && cur.height * 0.5 > h) {
      const next = document.createElement('canvas');
      next.width = Math.max(w, Math.round(cur.width * 0.5));
      next.height = Math.max(h, Math.round(cur.height * 0.5));
      const nctx = next.getContext('2d');
      nctx.imageSmoothingEnabled = true;
      nctx.imageSmoothingQuality = 'high';
      nctx.drawImage(cur, 0, 0, next.width, next.height);
      cur = next;
    }
    const out = document.createElement('canvas');
    out.width = w;
    out.height = h;
    const octx = out.getContext('2d');
    octx.imageSmoothingEnabled = true;
    octx.imageSmoothingQuality = 'high';
    octx.drawImage(cur, 0, 0, w, h);
    return out;
  }

  // ==================== 5. 전역 시안 상태 ====================
  const el = (id) => document.getElementById(id);

  const stage = el('desktopStage');
  const pinImgEl = el('pinImage');
  const pinTxtEl = el('pinText');
  const pinClrEl = el('pinColor');
  const popupEl = el('pinToolbarPopup');

  const sourceCanvases = {
    ui: buildSourceCanvas('ui'),
    alpha: buildSourceCanvas('alpha'),
  };

  const state = {
    themeId: 'frosted-tahoe',
    textThemeId: 'butter-note',
    imageFrame: 'auto',
    imageSample: 'ui',
    textSample: 'notice',
    wallpaper: 'sequoia',
    img: {
      x: 34, y: 36, natW: 480, natH: 290, w: 440, h: 266,
      zoom: 92, freeAspect: false, opacity: 100,
      downsampledKey: '', downsampledCanvas: null, downsampleTimer: null, flashTimer: null,
    },
    txt: {
      x: 540, y: 44, w: 420, h: 276, opacity: 100,
      text: TEXT_SAMPLES.notice.text,
      cardStyle: { fontFamily: 'Freesentation', fontSizePx: 13, bold: false, color: '' },
      runs: TEXT_SAMPLES.notice.runs.map(cloneRun),
      undo: [], redo: [],
      sel: null,                 // { start, end }
      fontPreviewName: '',       // 글꼴 호버 미리보기
      flashTimer: null,
    },
    toolbar: {
      open: false,
      mode: 'selection',         // 'selection' | 'card'
      sessionSeq: 0,
      side: 'below',             // 'below' | 'above' | 'right' | 'left' | 'docked'
      userDragged: false,
      focusBorrowed: false,
      reattachPending: false,
      reattachTimer: null,
      pos: { left: 540, top: 328 },
      subPopup: null,            // null | 'font' | 'size' | 'color' | 'bg'
      fontQuery: '',
      expandedPalette60: false,
      freezeUntil: 0,
    },
    clr: {
      visible: false, x: 560, y: 386, w: 240, h: 124,
      natW: 240, natH: 124, freeAspect: false, flashTimer: null,
    },
    dragMove: null,
    resize: null,
    toolbarDrag: null,
  };

  // ==================== 6. 공통 토스트 & 플래시 ====================
  let stageToastTimer = null;
  function showStageToast(msg) {
    const t = el('stageToast');
    t.textContent = msg;
    t.classList.add('is-visible');
    clearTimeout(stageToastTimer);
    stageToastTimer = setTimeout(() => t.classList.remove('is-visible'), 1800);
  }

  function flashPin(pinKey, msg) {
    const target = el(pinKey === 'image' ? 'pinImageFlash' : pinKey === 'text' ? 'pinTextFlash' : 'pinColorFlash');
    const holder = state[pinKey === 'image' ? 'img' : pinKey === 'text' ? 'txt' : 'clr'];
    target.textContent = msg;
    target.classList.add('is-visible');
    clearTimeout(holder.flashTimer);
    holder.flashTimer = setTimeout(() => target.classList.remove('is-visible'), 1150);
  }

  function imageInsets() {
    if (state.imageFrame === 'theme') {
      return state.themeId === 'studio-window'
        ? { top: 30, right: 5, bottom: 5, left: 5 }
        : { top: 5, right: 5, bottom: 5, left: 5 };
    }
    if (state.imageFrame === 'auto' && state.themeId === 'studio-window') {
      return { top: 30, right: 5, bottom: 5, left: 5 };
    }
    return { top: 0, right: 0, bottom: 0, left: 0 };
  }

  // ==================== 7. 이미지 핀 렌더 & 2단계 다운샘플 ====================
  function renderImagePin(isDraggingNow) {
    const img = state.img;
    const isAlpha = state.imageSample === 'alpha';
    const isFramed =
      state.imageFrame === 'theme' ||
      (state.imageFrame === 'auto' && state.themeId === 'studio-window');

    pinImgEl.dataset.pinTheme = state.themeId;
    pinImgEl.dataset.pinImageFrame = state.imageFrame;
    pinImgEl.classList.toggle('is-alpha-unframed', isAlpha && !isFramed);
    pinImgEl.classList.toggle('is-free-stretch', img.freeAspect);
    el('pinImageSlot').classList.toggle('is-alpha-checker', isAlpha && isFramed);

    pinImgEl.style.left = `${Math.round(img.x)}px`;
    pinImgEl.style.top = `${Math.round(img.y)}px`;
    pinImgEl.style.width = `${Math.round(img.w)}px`;
    pinImgEl.style.height = `${Math.round(img.h)}px`;
    pinImgEl.style.opacity = String(img.opacity / 100);

    const ins = imageInsets();
    const slotW = Math.max(1, Math.round(img.w - ins.left - ins.right));
    const slotH = Math.max(1, Math.round(img.h - ins.top - ins.bottom));
    const src = sourceCanvases[state.imageSample];
    const ratioW = slotW / src.width;
    const ratioH = slotH / src.height;
    const needsDownsample = ratioW < 0.65 || ratioH < 0.65;

    const canvas = el('pinImageCanvas');
    canvas.width = slotW;
    canvas.height = slotH;
    const ctx = canvas.getContext('2d');
    ctx.clearRect(0, 0, slotW, slotH);

    const cacheKey = `${state.imageSample}:${slotW}x${slotH}`;
    if (!isDraggingNow && needsDownsample) {
      if (img.downsampledKey === cacheKey && img.downsampledCanvas) {
        ctx.drawImage(img.downsampledCanvas, 0, 0, slotW, slotH);
      } else {
        ctx.imageSmoothingEnabled = true;
        ctx.imageSmoothingQuality = 'high';
        ctx.drawImage(src, 0, 0, slotW, slotH);
        clearTimeout(img.downsampleTimer);
        img.downsampleTimer = setTimeout(() => {
          img.downsampledCanvas = buildDownsampledCanvas(src, slotW, slotH);
          img.downsampledKey = cacheKey;
          renderImagePin(false);
          renderInspector();
        }, 120);
      }
    } else {
      ctx.imageSmoothingEnabled = true;
      ctx.imageSmoothingQuality = 'high';
      ctx.drawImage(src, 0, 0, slotW, slotH);
    }
  }

  // ==================== 8. 텍스트 핀 렌더 & Undo/Redo ====================
  function pushTextHistory() {
    const t = state.txt;
    t.undo.push({
      cardStyle: { ...t.cardStyle },
      runs: t.runs.map(cloneRun),
      w: t.w,
      h: t.h,
    });
    if (t.undo.length > 50) t.undo.shift();
    t.redo = [];
  }

  function applyHistoryEntry(entry) {
    const t = state.txt;
    t.cardStyle = { ...entry.cardStyle };
    t.runs = entry.runs.map(cloneRun);
    t.w = entry.w;
    t.h = entry.h;
    renderTextPin(true);
  }

  function fontStackOf(name) {
    const found = FONTS.find((f) => f.name === name);
    return found ? found.stack : FONTS[0].stack;
  }

  function renderTextPin(restoreSel) {
    const t = state.txt;
    pinTxtEl.dataset.pinTheme = state.textThemeId;
    pinTxtEl.style.left = `${Math.round(t.x)}px`;
    pinTxtEl.style.top = `${Math.round(t.y)}px`;
    pinTxtEl.style.width = `${Math.round(t.w)}px`;
    pinTxtEl.style.height = `${Math.round(t.h)}px`;
    pinTxtEl.style.opacity = String(t.opacity / 100);

    el('pinTextTag').textContent = TEXT_SAMPLES[state.textSample].tag;
    el('pinTextFootMeta').textContent = `${t.cardStyle.fontFamily} · ${Math.round(t.cardStyle.fontSizePx * 10) / 10}px · 변=박스 / 모서리=글자크기`;
    el('pinTextFootSel').textContent = t.sel ? `선택 ${t.sel.start}..${t.sel.end}` : '';
    el('btnToggleStyleBar').classList.toggle('is-active', state.toolbar.open && state.toolbar.mode === 'card');
    el('btnToggleStyleBar').setAttribute('aria-expanded', String(state.toolbar.open && state.toolbar.mode === 'card'));

    const bodyEl = el('pinTextBody');
    bodyEl.dataset.textLen = String(t.text.length);
    const activeCardFont = t.fontPreviewName && state.toolbar.mode === 'card'
      ? t.fontPreviewName
      : t.cardStyle.fontFamily;
    bodyEl.style.fontFamily = fontStackOf(activeCardFont);
    bodyEl.style.fontSize = `${t.cardStyle.fontSizePx}px`;
    bodyEl.style.fontWeight = t.cardStyle.bold ? '700' : '400';
    bodyEl.style.color = t.cardStyle.color || '';

    // 영구 선택 하이라이트(포커스 대여 중) 처리를 위해 선택 경계도 분할 포인트에 포함
    let segs = splitTextToSegments(t.text, t.runs);
    if (state.toolbar.focusBorrowed && t.sel) {
      const splitPts = new Set([0, t.text.length, t.sel.start, t.sel.end]);
      for (const s of segs) { splitPts.add(s.start); splitPts.add(s.end); }
      const sorted = [...splitPts].sort((a, b) => a - b);
      const nextSegs = [];
      for (let i = 0; i < sorted.length - 1; i++) {
        const a = sorted[i], b = sorted[i + 1];
        if (b <= a) continue;
        const base = segs.find((s) => s.start <= a && s.end >= b);
        nextSegs.push({
          start: a, end: b, text: t.text.slice(a, b),
          style: base ? base.style : {},
          borrowedSel: a >= t.sel.start && b <= t.sel.end,
        });
      }
      segs = nextSegs;
    }

    const frag = document.createDocumentFragment();
    for (const seg of segs) {
      const span = document.createElement('span');
      span.dataset.runStart = String(seg.start);
      span.dataset.runEnd = String(seg.end);
      span.textContent = seg.text;
      if (seg.borrowedSel) span.className = 'is-borrowed-sel';
      const st = seg.style;
      if (st.bold !== undefined) span.style.fontWeight = st.bold ? '700' : '400';
      if (st.italic) span.style.fontStyle = 'italic';
      if (st.underline) span.style.textDecoration = 'underline';
      if (st.color) span.style.color = st.color;
      if (st.bg) {
        span.style.backgroundColor = st.bg;
        span.style.borderRadius = '3px';
        span.style.padding = '0 1px';
      }
      const inSel = t.sel && seg.end > t.sel.start && seg.start < t.sel.end;
      const effectiveFont = inSel && t.fontPreviewName && state.toolbar.mode === 'selection'
        ? t.fontPreviewName
        : st.fontFamily;
      if (effectiveFont) span.style.fontFamily = fontStackOf(effectiveFont);
      if (st.sizeRatio) span.style.fontSize = `${Math.round(t.cardStyle.fontSizePx * st.sizeRatio * 10) / 10}px`;
      frag.appendChild(span);
    }
    bodyEl.replaceChildren(frag);

    if (restoreSel && t.sel && !state.toolbar.focusBorrowed) {
      offsetsToDomSelection(bodyEl, t.sel.start, t.sel.end);
    }
    renderExternalPopup();
    renderInspector();
  }

  function renderColorPin() {
    const c = state.clr;
    pinClrEl.hidden = !c.visible;
    if (!c.visible) return;
    pinClrEl.dataset.pinTheme = state.themeId;
    pinClrEl.classList.toggle('is-free-stretch', c.freeAspect);
    pinClrEl.style.left = `${Math.round(c.x)}px`;
    pinClrEl.style.top = `${Math.round(c.y)}px`;
    pinClrEl.style.width = `${Math.round(c.w)}px`;
    pinClrEl.style.height = `${Math.round(c.h)}px`;
  }

  // ==================== 9. 노트 외부 하단 비모달 팝업(ink-pinbar) 엔진 ====================
  function openExternalToolbar(mode) {
    const tb = state.toolbar;
    tb.sessionSeq += 1;
    tb.open = true;
    tb.mode = mode;
    tb.reattachPending = false;
    renderExternalPopup();
    renderInspector();
  }

  function hideExternalToolbar({ clearSelection = false } = {}) {
    const tb = state.toolbar;
    tb.open = false;
    tb.subPopup = null;
    tb.focusBorrowed = false;
    tb.userDragged = false;
    state.txt.fontPreviewName = '';
    el('pinSubPopover').hidden = true;
    popupEl.hidden = true;
    if (clearSelection) {
      state.txt.sel = null;
      window.getSelection()?.removeAllRanges();
    }
    renderTextPin(false);
  }

  // 4단계 하단 우선 외부 배치 (노트 가림 0%)
  function placeExternalToolbar(pinRect, barW, barH, subH) {
    const gap = 8;
    const edge = 8;
    const workW = stage.clientWidth;
    const workH = stage.clientHeight;
    const totalH = barH + (subH > 0 ? 6 + subH : 0);

    const clampX = (x, w) => Math.max(edge, Math.min(x, workW - w - edge));
    const clampY = (y, h) => Math.max(edge, Math.min(y, workH - h - edge));
    const centerX = pinRect.x + pinRect.w / 2 - barW / 2;

    // 1순위: Below (노트 하단 외부)
    if (pinRect.y + pinRect.h + gap + totalH <= workH - edge) {
      return {
        side: 'below',
        left: clampX(centerX, barW),
        top: pinRect.y + pinRect.h + gap,
        compactSide: false,
      };
    }

    // 2순위: Above (노트 상단 외부)
    if (pinRect.y - gap - totalH >= edge) {
      return {
        side: 'above',
        left: clampX(centerX, barW),
        top: pinRect.y - gap - totalH,
        compactSide: false,
      };
    }

    // 서브 팝오버 없이 메인 바만이라도 하단/상단에 들어가면 배치 후 서브 높이를 자동 압축
    if (pinRect.y + pinRect.h + gap + barH <= workH - edge) {
      return { side: 'below', left: clampX(centerX, barW), top: pinRect.y + pinRect.h + gap, compactSide: false };
    }
    if (pinRect.y - gap - barH >= edge) {
      return { side: 'above', left: clampX(centerX, barW), top: pinRect.y - gap - barH, compactSide: false };
    }

    // 3순위: Right -> Left (노트가 세로로 꽉 찬 경우 컴팩트 폭으로 옆 배치)
    const sideW = Math.min(barW, 214);
    if (pinRect.x + pinRect.w + gap + sideW <= workW - edge) {
      return {
        side: 'right',
        left: pinRect.x + pinRect.w + gap,
        top: clampY(pinRect.y + 12, barH + (subH > 0 ? 6 + subH : 0)),
        compactSide: true,
      };
    }
    if (pinRect.x - gap - sideW >= edge) {
      return {
        side: 'left',
        left: pinRect.x - gap - sideW,
        top: clampY(pinRect.y + 12, barH + (subH > 0 ? 6 + subH : 0)),
        compactSide: true,
      };
    }

    // 4순위: BottomEdgeDocked (화면 전체를 덮은 극단 상황)
    return {
      side: 'docked',
      left: clampX(centerX, barW),
      top: workH - totalH - edge,
      compactSide: false,
    };
  }

  function renderExternalPopup() {
    const tb = state.toolbar;
    const t = state.txt;
    if (!tb.open || tb.reattachPending || (tb.mode === 'selection' && !t.sel)) {
      popupEl.hidden = true;
      return;
    }

    popupEl.hidden = false;
    popupEl.dataset.pinTheme = state.textThemeId;
    popupEl.classList.toggle('is-card-mode', tb.mode === 'card');
    el('frteModeBadge').textContent = tb.mode === 'card' ? '전체' : '선택';

    const fmt = tb.mode === 'card'
      ? {
          fontFamily: t.cardStyle.fontFamily,
          fontSizePx: t.cardStyle.fontSizePx,
          allBold: t.cardStyle.bold,
          allItalic: false,
          allUnderline: false,
          color: t.cardStyle.color,
          bg: '',
          isMixedFont: false,
          isMixedSize: false,
          isMixedColor: false,
        }
      : readSelectionStyle(t.text, t.runs, t.cardStyle, t.sel.start, t.sel.end);

    el('frteFontName').textContent = fmt.isMixedFont ? '혼합' : fmt.fontFamily;

    const sizeInput = el('frteSizeInput');
    if (document.activeElement !== sizeInput) {
      sizeInput.value = fmt.isMixedSize ? '—' : String(fmt.fontSizePx);
    }

    el('frteBoldBtn').classList.toggle('is-active', fmt.allBold);
    el('frteItalicBtn').classList.toggle('is-active', fmt.allItalic);
    el('frteUnderlineBtn').classList.toggle('is-active', fmt.allUnderline);

    el('frteColorLine').style.background = fmt.isMixedColor
      ? 'linear-gradient(90deg,#E5484D,#2563EB,#15803D)'
      : (fmt.color || 'var(--ink-pt-ink)');
    el('frteBgLine').style.background = fmt.bg || '#E2E8F0';

    // 1차 측정 후 배치
    const barEl = el('floatingToolbar');
    const subEl = el('pinSubPopover');
    const barW = barEl.offsetWidth || (tb.mode === 'card' ? 260 : 350);
    const barH = barEl.offsetHeight || 34;
    const subH = subEl.hidden ? 0 : (subEl.offsetHeight || 150);

    if (!tb.userDragged && performance.now() >= tb.freezeUntil) {
      const placed = placeExternalToolbar(
        { x: t.x, y: t.y, w: t.w, h: t.h },
        barW, barH, subH
      );
      tb.side = placed.side;
      tb.pos = { left: placed.left, top: placed.top };
      popupEl.dataset.side = placed.side === 'above' ? 'above' : 'below';
      popupEl.classList.toggle('is-compact-side', placed.compactSide);
    }
    popupEl.style.left = `${Math.round(tb.pos.left)}px`;
    popupEl.style.top = `${Math.round(tb.pos.top)}px`;
  }

  function closeSubPopover() {
    state.toolbar.subPopup = null;
    state.txt.fontPreviewName = '';
    el('pinSubPopover').hidden = true;
    releaseBorrowedFocus();
    renderTextPin(Boolean(state.txt.sel));
  }

  function borrowFocusToInput() {
    if (state.toolbar.focusBorrowed) return;
    state.toolbar.focusBorrowed = true;
    renderTextPin(false);
  }

  function releaseBorrowedFocus() {
    if (!state.toolbar.focusBorrowed) return;
    state.toolbar.focusBorrowed = false;
    renderTextPin(Boolean(state.txt.sel));
  }

  function openSubPopover(kind) {
    const tb = state.toolbar;
    if (tb.subPopup === kind) {
      closeSubPopover();
      return;
    }
    tb.subPopup = kind;
    tb.fontQuery = '';
    renderSubPopoverContents();
    renderExternalPopup();
  }

  function renderSubPopoverContents() {
    const tb = state.toolbar;
    const t = state.txt;
    const kind = tb.subPopup;
    const pop = el('pinSubPopover');
    if (!kind) {
      pop.hidden = true;
      return;
    }
    pop.hidden = false;
    pop.replaceChildren();

    const isCard = tb.mode === 'card';
    const isDark = state.textThemeId === 'obsidian-glass';

    if (kind === 'font') {
      const currentFont = isCard
        ? t.cardStyle.fontFamily
        : (readSelectionStyle(t.text, t.runs, t.cardStyle, t.sel.start, t.sel.end).fontFamily || t.cardStyle.fontFamily);

      const search = document.createElement('input');
      search.type = 'text';
      search.className = 'pop-search';
      search.placeholder = '글꼴 검색 (포커스 대여 테스트)…';
      search.value = tb.fontQuery;
      search.onpointerdown = (e) => {
        e.stopPropagation();
        borrowFocusToInput();
      };
      search.oninput = (e) => {
        tb.fontQuery = e.target.value;
        rebuildFontRows();
      };
      search.onkeydown = (e) => {
        if (e.key === 'Escape') {
          e.preventDefault();
          closeSubPopover();
        }
      };
      pop.appendChild(search);

      const list = document.createElement('div');
      list.className = 'pop-list';
      list.onmouseleave = () => {
        if (t.fontPreviewName) {
          t.fontPreviewName = '';
          renderTextPin(Boolean(t.sel) && !tb.focusBorrowed);
        }
      };

      const rebuildFontRows = () => {
        list.replaceChildren();
        const q = tb.fontQuery.trim().toLowerCase();
        const items = FONTS.filter((f) => !q || f.name.toLowerCase().includes(q) || f.short.includes(q));
        for (const f of items) {
          const btn = document.createElement('button');
          btn.type = 'button';
          btn.className = 'pop-item' + (f.name === currentFont ? ' is-active' : '');
          btn.style.fontFamily = f.stack;
          btn.innerHTML = `<span>${f.name}</span><span class="mono" style="font-size:10px;opacity:.6">${f.short}</span>`;
          btn.onmousedown = (e) => { e.preventDefault(); e.stopPropagation(); };
          btn.onmouseenter = () => {
            t.fontPreviewName = f.name;
            renderTextPin(Boolean(t.sel) && !tb.focusBorrowed);
          };
          btn.onclick = () => {
            t.fontPreviewName = '';
            if (isCard) applyCardPatch({ fontFamily: f.name });
            else applySelectionPatch({ fontFamily: f.name === t.cardStyle.fontFamily ? '' : f.name });
            closeSubPopover();
          };
          list.appendChild(btn);
        }
      };
      rebuildFontRows();
      pop.appendChild(list);
    } else if (kind === 'size') {
      const list = document.createElement('div');
      list.className = 'pop-list';
      list.style.minWidth = '92px';
      const curPx = isCard
        ? t.cardStyle.fontSizePx
        : readSelectionStyle(t.text, t.runs, t.cardStyle, t.sel.start, t.sel.end).fontSizePx;

      for (const px of FONT_PRESETS) {
        const btn = document.createElement('button');
        btn.type = 'button';
        btn.className = 'pop-item' + (curPx === px ? ' is-active' : '');
        btn.innerHTML = `<span class="mono">${px} px</span>`;
        btn.onmousedown = (e) => { e.preventDefault(); e.stopPropagation(); };
        btn.onclick = () => {
          if (isCard) applyCardPatch({ fontSizePx: px });
          else applySelectionSizePx(px);
          closeSubPopover();
        };
        list.appendChild(btn);
      }
      pop.appendChild(list);
    } else {
      const isBg = kind === 'bg';
      const head = document.createElement('div');
      head.className = 'pop-palette-head';

      const resetBtn = document.createElement('button');
      resetBtn.type = 'button';
      resetBtn.className = 'pop-mini-btn';
      resetBtn.textContent = isBg ? '형광펜 없음' : '기본색 복원';
      resetBtn.onmousedown = (e) => { e.preventDefault(); e.stopPropagation(); };
      resetBtn.onclick = () => {
        if (isCard) applyCardPatch({ color: '' });
        else if (isBg) applySelectionPatch({ bg: '' });
        else applySelectionPatch({ color: '' });
        closeSubPopover();
      };
      head.appendChild(resetBtn);

      const expandBtn = document.createElement('button');
      expandBtn.type = 'button';
      expandBtn.className = 'pop-mini-btn';
      expandBtn.textContent = tb.expandedPalette60 ? '추천 8색' : '+60색';
      expandBtn.onmousedown = (e) => { e.preventDefault(); e.stopPropagation(); };
      expandBtn.onclick = () => {
        tb.expandedPalette60 = !tb.expandedPalette60;
        renderSubPopoverContents();
        renderExternalPopup();
      };
      head.appendChild(expandBtn);
      pop.appendChild(head);

      const recColors = isBg ? REC_BG_COLORS : (isDark ? REC_TEXT_COLORS_DARK : REC_TEXT_COLORS_LIGHT);
      const grid8 = document.createElement('div');
      grid8.className = 'pop-swatches-8';
      for (const hex of recColors) {
        const sw = document.createElement('button');
        sw.type = 'button';
        sw.className = 'pop-swatch';
        sw.style.background = hex;
        sw.title = hex;
        sw.onmousedown = (e) => { e.preventDefault(); e.stopPropagation(); };
        sw.onclick = () => {
          if (isCard) applyCardPatch({ color: hex });
          else if (isBg) applySelectionPatch({ bg: hex });
          else applySelectionPatch({ color: hex });
          closeSubPopover();
        };
        grid8.appendChild(sw);
      }
      pop.appendChild(grid8);

      if (tb.expandedPalette60) {
        const grid60 = document.createElement('div');
        grid60.className = 'pop-swatches-60';
        for (const hex of PALETTE_60) {
          const sw = document.createElement('button');
          sw.type = 'button';
          sw.className = 'pop-swatch';
          sw.style.background = hex;
          sw.title = hex;
          sw.onmousedown = (e) => { e.preventDefault(); e.stopPropagation(); };
          sw.onclick = () => {
            if (isCard) applyCardPatch({ color: hex });
            else if (isBg) applySelectionPatch({ bg: hex });
            else applySelectionPatch({ color: hex });
            closeSubPopover();
          };
          grid60.appendChild(sw);
        }
        pop.appendChild(grid60);
      }
    }
  }

  // ==================== 10. 텍스트 서식 적용 핸들러 ====================
  function applySelectionPatch(patch) {
    const t = state.txt;
    if (!t.sel) return;
    state.toolbar.freezeUntil = performance.now() + 300;
    pushTextHistory();
    t.runs = applyRunPatch(t.runs, t.text.length, t.sel.start, t.sel.end, patch);
    renderTextPin(true);
  }

  function applySelectionSizePx(px) {
    const clamped = Math.max(8, Math.min(96, Math.round(px * 2) / 2));
    const ratio = clamped / state.txt.cardStyle.fontSizePx;
    applySelectionPatch({ sizeRatio: Math.abs(ratio - 1) < 0.01 ? undefined : ratio });
  }

  function applyCardPatch(patch) {
    const t = state.txt;
    state.toolbar.freezeUntil = performance.now() + 300;
    pushTextHistory();
    t.cardStyle = { ...t.cardStyle, ...patch };
    renderTextPin(Boolean(t.sel));
  }

  function toggleFlag(flag) {
    if (state.toolbar.mode === 'card') {
      if (flag === 'bold') applyCardPatch({ bold: !state.txt.cardStyle.bold });
      return;
    }
    const t = state.txt;
    if (!t.sel) return;
    const fmt = readSelectionStyle(t.text, t.runs, t.cardStyle, t.sel.start, t.sel.end);
    const next = flag === 'bold' ? !fmt.allBold : flag === 'italic' ? !fmt.allItalic : !fmt.allUnderline;
    if (flag === 'bold') applySelectionPatch({ bold: next === t.cardStyle.bold ? undefined : next });
    else applySelectionPatch({ [flag]: next });
  }

  // ==================== 11. 8방향 리사이즈 & Shift 실시간 전환 ====================
  function computeImageResize(session, dx, dy, shiftFree) {
    const { dir, startX, startY, startW, startH, natSlotW, natSlotH, ins } = session;
    const chromeW = ins.left + ins.right;
    const chromeH = ins.top + ins.bottom;
    const sSlotW = startW - chromeW;
    const sSlotH = startH - chromeH;
    const ratio = natSlotW / natSlotH;
    const maxW = stage.clientWidth * 0.90;
    const maxH = stage.clientHeight * 0.90;

    if (!shiftFree) {
      const signX = dir.includes('W') ? -1 : dir.includes('E') ? 1 : 0;
      const signY = dir.includes('N') ? -1 : dir.includes('S') ? 1 : 0;
      let newSlotW = sSlotW;
      let newSlotH = sSlotH;
      if (signX !== 0 && signY === 0) {
        newSlotW = sSlotW + signX * dx;
        newSlotH = newSlotW / ratio;
      } else if (signY !== 0 && signX === 0) {
        newSlotH = sSlotH + signY * dy;
        newSlotW = newSlotH * ratio;
      } else {
        const scale = Math.max((sSlotW + signX * dx) / natSlotW, (sSlotH + signY * dy) / natSlotH);
        newSlotW = natSlotW * scale;
        newSlotH = natSlotH * scale;
      }
      let snapped100 = false;
      if (Math.abs(newSlotW - natSlotW) <= 6) {
        newSlotW = natSlotW;
        newSlotH = natSlotH;
        snapped100 = true;
      }
      const minSlotW = Math.max(36 - chromeW, natSlotW * 0.10);
      const maxSlotW = Math.min(maxW - chromeW, (maxH - chromeH) * ratio, natSlotW * 4.0);
      newSlotW = Math.max(minSlotW, Math.min(maxSlotW, newSlotW));
      newSlotH = newSlotW / ratio;

      const newW = newSlotW + chromeW;
      const newH = newSlotH + chromeH;
      const x = dir.includes('W') ? startX + startW - newW : dir.includes('E') ? startX : startX + (startW - newW) / 2;
      const y = dir.includes('N') ? startY + startH - newH : dir.includes('S') ? startY : startY + (startH - newH) / 2;

      return {
        x: Math.max(4, Math.min(stage.clientWidth - newW - 4, x)),
        y: Math.max(4, Math.min(stage.clientHeight - newH - 4, y)),
        w: newW, h: newH,
        zoom: Math.round((newSlotW / natSlotW) * 100),
        snapped100, freeAspect: false,
      };
    }

    const minW = Math.max(36, natSlotW * 0.15 + chromeW);
    const minH = Math.max(36, natSlotH * 0.15 + chromeH);
    let candW = Math.max(minW, Math.min(maxW, startW + (dir.includes('W') ? -dx : dir.includes('E') ? dx : 0)));
    let candH = Math.max(minH, Math.min(maxH, startH + (dir.includes('N') ? -dy : dir.includes('S') ? dy : 0)));
    const curRatio = (candW - chromeW) / Math.max(1, candH - chromeH);
    if (curRatio / ratio > 5.0) candW = (candH - chromeH) * ratio * 5.0 + chromeW;
    if (curRatio / ratio < 0.2) candH = (candW - chromeW) / (ratio * 0.2) + chromeH;

    const x = dir.includes('W') ? startX + startW - candW : startX;
    const y = dir.includes('N') ? startY + startH - candH : startY;
    return {
      x: Math.max(4, Math.min(stage.clientWidth - candW - 4, x)),
      y: Math.max(4, Math.min(stage.clientHeight - candH - 4, y)),
      w: candW, h: candH,
      zoom: Math.round(((candW - chromeW) / natSlotW) * 100),
      snapped100: false, freeAspect: true,
    };
  }

  function applyResizeStep(clientX, clientY, shiftKey) {
    const r = state.resize;
    if (!r) return;
    const dx = clientX - r.startClientX;
    const dy = clientY - r.startClientY;

    if (r.pinKey === 'image') {
      const res = computeImageResize(r, dx, dy, shiftKey);
      Object.assign(state.img, { x: res.x, y: res.y, w: res.w, h: res.h, zoom: res.zoom, freeAspect: res.freeAspect });
      renderImagePin(true);
      const hintEl = el('pinImageHint');
      hintEl.classList.add('is-visible');
      hintEl.classList.toggle('is-accent', res.freeAspect || res.snapped100);
      hintEl.textContent = res.freeAspect
        ? `자유 비율 · ${Math.round(res.w)} × ${Math.round(res.h)}`
        : res.snapped100 ? '● 100% 원본' : `${res.zoom}% · Shift 자유 비율`;
    } else if (r.pinKey === 'text') {
      const maxW = stage.clientWidth * 0.90;
      const maxH = stage.clientHeight * 0.92;
      const newW = Math.max(180, Math.min(maxW, r.startW + (r.dir.includes('W') ? -dx : r.dir.includes('E') ? dx : 0)));
      const newH = Math.max(88, Math.min(maxH, r.startH + (r.dir.includes('N') ? -dy : r.dir.includes('S') ? dy : 0)));
      const x = r.dir.includes('W') ? r.startX + r.startW - newW : r.startX;
      const y = r.dir.includes('N') ? r.startY + r.startH - newH : r.startY;

      state.txt.x = Math.max(4, Math.min(stage.clientWidth - newW - 4, x));
      state.txt.y = Math.max(4, Math.min(stage.clientHeight - newH - 4, y));
      state.txt.w = newW;
      state.txt.h = newH;

      const isCorner = r.dir.length === 2;
      const hintEl = el('pinTextHint');
      hintEl.classList.add('is-visible');
      if (isCorner && !shiftKey) {
        const scale = Math.hypot(newW, newH) / Math.max(1, Math.hypot(r.startW, r.startH));
        state.txt.cardStyle.fontSizePx = Math.max(10, Math.min(96, Math.round(r.startFontPx * scale * 2) / 2));
        hintEl.classList.add('is-accent');
        hintEl.textContent = `글자 크기 ${state.txt.cardStyle.fontSizePx}px · Shift 박스만`;
      } else {
        state.txt.cardStyle.fontSizePx = r.startFontPx;
        hintEl.classList.remove('is-accent');
        hintEl.textContent = `노트 크기 ${Math.round(newW)} × ${Math.round(newH)}`;
      }
      renderTextPin(false);
    } else if (r.pinKey === 'color') {
      const res = computeImageResize(r, dx, dy, shiftKey);
      Object.assign(state.clr, { x: res.x, y: res.y, w: res.w, h: res.h, freeAspect: res.freeAspect });
      renderColorPin();
    }
    renderInspector();
  }

  function resetPinSize(pinKey) {
    if (pinKey === 'image') {
      const ins = imageInsets();
      const targetW = state.img.natW + ins.left + ins.right;
      const targetH = state.img.natH + ins.top + ins.bottom;
      const cx = state.img.x + state.img.w / 2;
      const cy = state.img.y + state.img.h / 2;
      state.img.w = Math.min(stage.clientWidth * 0.88, targetW);
      state.img.h = state.img.w * (targetH / targetW);
      state.img.x = Math.max(8, Math.min(stage.clientWidth - state.img.w - 8, cx - state.img.w / 2));
      state.img.y = Math.max(8, Math.min(stage.clientHeight - state.img.h - 8, cy - state.img.h / 2));
      state.img.zoom = Math.round(((state.img.w - ins.left - ins.right) / state.img.natW) * 100);
      state.img.freeAspect = false;
      state.img.downsampledKey = '';
      renderImagePin(false);
      flashPin('image', '● 100% 원본');
    } else if (pinKey === 'text') {
      pushTextHistory();
      state.txt.w = 420;
      state.txt.h = 276;
      state.txt.cardStyle.fontSizePx = 13;
      state.toolbar.userDragged = false;
      renderTextPin(Boolean(state.txt.sel));
      flashPin('text', '기본 크기 복원 (13px)');
    } else if (pinKey === 'color') {
      state.clr.w = 240;
      state.clr.h = 124;
      state.clr.freeAspect = false;
      renderColorPin();
    }
    renderInspector();
  }

  // ==================== 12. 호버 은은한 안내 & 리사이즈 이벤트 ====================
  function setupHoverAndResizeHandles() {
    document.querySelectorAll('.resize-layer').forEach((layer) => {
      const pinKey = layer.dataset.pin;
      const hintEl = el(pinKey === 'image' ? 'pinImageHint' : pinKey === 'text' ? 'pinTextHint' : 'pinColorHint');
      let lastTap = { dir: '', at: 0 };

      layer.querySelectorAll('.rh').forEach((rh) => {
        const dir = rh.dataset.dir;
        rh.addEventListener('pointerenter', () => {
          if (state.resize) return;
          const w = pinKey === 'image' ? state.img.w : pinKey === 'text' ? state.txt.w : state.clr.w;
          if (w < 120) return;
          if (pinKey === 'image' || pinKey === 'color') {
            hintEl.textContent = w >= 210 ? '비율 고정 · Shift 자유 비율' : 'Shift: 자유 비율';
          } else {
            const isCorner = dir.length === 2;
            hintEl.textContent = isCorner
              ? (w >= 240 ? '모서리: 글자 크기 연동 · Shift: 박스만' : '모서리: 글자 크기')
              : (w >= 210 ? '변 드래그: 노트 크기 조절' : '노트 크기 조절');
          }
          hintEl.classList.remove('is-accent');
          hintEl.classList.add('is-visible');
        });

        rh.addEventListener('pointerleave', () => {
          if (!state.resize) hintEl.classList.remove('is-visible');
        });

        rh.addEventListener('pointerdown', (e) => {
          if (e.button !== 0) return;
          e.preventDefault();
          e.stopPropagation();

          const now = performance.now();
          if (lastTap.dir === dir && now - lastTap.at < 340) {
            lastTap = { dir: '', at: 0 };
            resetPinSize(pinKey);
            return;
          }
          lastTap = { dir, at: now };

          if (pinKey === 'image') {
            pinImgEl.classList.add('is-resizing');
            state.resize = {
              pinKey: 'image', dir,
              startClientX: e.clientX, startClientY: e.clientY,
              startX: state.img.x, startY: state.img.y, startW: state.img.w, startH: state.img.h,
              natSlotW: state.img.natW, natSlotH: state.img.natH, ins: imageInsets(),
            };
          } else if (pinKey === 'text') {
            pushTextHistory();
            pinTxtEl.classList.add('is-resizing');
            if (state.toolbar.open) {
              state.toolbar.reattachPending = true;
              renderExternalPopup();
            }
            state.resize = {
              pinKey: 'text', dir,
              startClientX: e.clientX, startClientY: e.clientY,
              startX: state.txt.x, startY: state.txt.y, startW: state.txt.w, startH: state.txt.h,
              startFontPx: state.txt.cardStyle.fontSizePx,
            };
          } else {
            state.resize = {
              pinKey: 'color', dir,
              startClientX: e.clientX, startClientY: e.clientY,
              startX: state.clr.x, startY: state.clr.y, startW: state.clr.w, startH: state.clr.h,
              natSlotW: 240, natSlotH: 124, ins: { top: 0, right: 0, bottom: 0, left: 0 },
            };
          }
        });
      });
    });

    window.addEventListener('pointermove', (e) => {
      if (state.resize) {
        state.resize.lastClientX = e.clientX;
        state.resize.lastClientY = e.clientY;
        applyResizeStep(e.clientX, e.clientY, e.shiftKey);
        return;
      }
      if (state.dragMove) {
        const d = state.dragMove;
        const holder = d.pinKey === 'image' ? state.img : d.pinKey === 'text' ? state.txt : state.clr;
        holder.x = Math.max(4, Math.min(stage.clientWidth - holder.w - 4, d.startX + (e.clientX - d.cx)));
        holder.y = Math.max(4, Math.min(stage.clientHeight - holder.h - 4, d.startY + (e.clientY - d.cy)));
        if (d.pinKey === 'image') renderImagePin(false);
        else if (d.pinKey === 'text') renderTextPin(false);
        else renderColorPin();
      }
      if (state.toolbarDrag) {
        const td = state.toolbarDrag;
        const maxL = Math.max(8, stage.clientWidth - popupEl.offsetWidth - 8);
        const maxT = Math.max(8, stage.clientHeight - popupEl.offsetHeight - 8);
        state.toolbar.pos.left = Math.max(8, Math.min(maxL, td.startLeft + (e.clientX - td.cx)));
        state.toolbar.pos.top = Math.max(8, Math.min(maxT, td.startTop + (e.clientY - td.cy)));
        renderExternalPopup();
      }
    });

    window.addEventListener('pointerup', () => {
      if (state.resize) {
        const key = state.resize.pinKey;
        state.resize = null;
        pinImgEl.classList.remove('is-resizing');
        pinTxtEl.classList.remove('is-resizing');
        el(key === 'image' ? 'pinImageHint' : key === 'text' ? 'pinTextHint' : 'pinColorHint').classList.remove('is-visible');
        if (key === 'image') renderImagePin(false);
        if (key === 'text' && state.toolbar.reattachPending) {
          state.toolbar.reattachPending = false;
          state.toolbar.userDragged = false;
          renderExternalPopup();
        }
        renderInspector();
      }
      if (state.dragMove) {
        const wasTextMove = state.dragMove.pinKey === 'text';
        state.dragMove = null;
        if (wasTextMove && state.toolbar.reattachPending) {
          const seq = state.toolbar.sessionSeq;
          clearTimeout(state.toolbar.reattachTimer);
          state.toolbar.reattachTimer = setTimeout(() => {
            if (state.toolbar.sessionSeq !== seq) return;
            state.toolbar.reattachPending = false;
            state.toolbar.userDragged = false;
            renderExternalPopup();
            renderInspector();
          }, 80);
        }
      }
      state.toolbarDrag = null;
    });

    const onShiftToggle = (e) => {
      if (!state.resize || e.key !== 'Shift') return;
      const cx = state.resize.lastClientX ?? state.resize.startClientX;
      const cy = state.resize.lastClientY ?? state.resize.startClientY;
      applyResizeStep(cx, cy, e.type === 'keydown');
    };
    window.addEventListener('keydown', onShiftToggle);
    window.addEventListener('keyup', onShiftToggle);
  }

  // ==================== 13. 창 이동 · 휠 · 텍스트 선택 & 외부 비모달 팝업 이벤트 ====================
  function setupPinInteractions() {
    ['pinImageSlotOuter', 'pinImageStudioBar'].forEach((id) => {
      el(id).addEventListener('pointerdown', (e) => {
        if (e.button !== 0 || e.target.closest('button')) return;
        state.dragMove = { pinKey: 'image', cx: e.clientX, cy: e.clientY, startX: state.img.x, startY: state.img.y };
      });
    });

    pinImgEl.addEventListener('wheel', (e) => {
      e.preventDefault();
      const dy = e.deltaY < 0 ? 1 : -1;
      if (e.ctrlKey || e.metaKey) {
        state.img.opacity = Math.max(20, Math.min(100, state.img.opacity + dy * 10));
        renderImagePin(false);
        flashPin('image', `투명도 ${state.img.opacity}%`);
        return;
      }
      const nextZoom = Math.max(15, Math.min(350, state.img.zoom + dy * 10));
      const ins = imageInsets();
      const ratio = nextZoom / Math.max(10, state.img.zoom);
      const oldSlotW = state.img.w - ins.left - ins.right;
      const oldSlotH = state.img.h - ins.top - ins.bottom;
      state.img.w = oldSlotW * ratio + ins.left + ins.right;
      state.img.h = oldSlotH * ratio + ins.top + ins.bottom;
      state.img.zoom = nextZoom;
      renderImagePin(false);
      flashPin('image', `${nextZoom}%`);
      renderInspector();
    }, { passive: false });

    pinImgEl.addEventListener('keydown', (e) => {
      if (e.key === '0' || e.key === '1') {
        e.preventDefault();
        resetPinSize('image');
      }
    });

    document.querySelectorAll('[data-img-action]').forEach((btn) => {
      btn.addEventListener('pointerdown', (e) => e.stopPropagation());
      btn.addEventListener('click', (e) => {
        e.stopPropagation();
        const act = btn.dataset.imgAction;
        if (act === 'reset') resetPinSize('image');
        else if (act === 'copy') {
          flashPin('image', '✓ 원본 이미지 복사됨');
          showStageToast('원본 해상도(960×580) 무손실 PNG로 클립보드에 복사했습니다.');
        } else if (act === 'close') {
          showStageToast('실제 앱에서는 핀이 닫힙니다. [시안 초기화]로 다시 열 수 있습니다.');
        }
      });
    });

    // 텍스트 핀 헤더: 이동(80ms 재부착) · 더블클릭 닫기 · [Aa] 외부 팝업 토글
    el('pinTextHeader').addEventListener('pointerdown', (e) => {
      if (e.button !== 0 || e.target.closest('button')) return;
      if (state.toolbar.open) {
        state.toolbar.reattachPending = true;
        renderExternalPopup();
      }
      state.dragMove = { pinKey: 'text', cx: e.clientX, cy: e.clientY, startX: state.txt.x, startY: state.txt.y };
    });
    el('pinTextHeader').addEventListener('dblclick', (e) => {
      if (e.target.closest('button')) return;
      showStageToast('헤더 더블클릭 → 핀 닫기 (본문 더블클릭은 단어 선택으로 분리됨)');
    });

    el('btnToggleStyleBar').addEventListener('pointerdown', (e) => { e.preventDefault(); e.stopPropagation(); });
    el('btnToggleStyleBar').addEventListener('click', () => {
      if (state.toolbar.open && state.toolbar.mode === 'card') {
        hideExternalToolbar();
      } else {
        openExternalToolbar('card');
      }
      renderTextPin(Boolean(state.txt.sel));
    });

    el('btnTextCopy').addEventListener('click', () => {
      const t = state.txt;
      const copied = t.sel ? t.text.slice(t.sel.start, t.sel.end) : t.text;
      navigator.clipboard?.writeText?.(copied).catch(() => {});
      flashPin('text', t.sel ? '✓ 선택 복사됨' : '✓ 전체 복사됨');
    });

    el('btnTextClose').addEventListener('click', () => {
      hideExternalToolbar({ clearSelection: true });
      showStageToast('핀이 닫히면 외부 팝업(ink-pinbar)도 같은 틱에 즉시 숨겨집니다(고아 팝업 0건).');
    });

    // selectionchange rAF + 50ms 디바운스
    let selRaf = 0;
    let selTimer = null;
    document.addEventListener('selectionchange', () => {
      if (selRaf) return;
      selRaf = requestAnimationFrame(() => {
        selRaf = 0;
        if (state.toolbar.focusBorrowed || popupEl.contains(document.activeElement)) return;

        const offsets = domSelectionToOffsets(el('pinTextBody'));
        clearTimeout(selTimer);
        if (!offsets) {
          if (state.toolbar.mode === 'selection' && !state.toolbar.subPopup) {
            state.txt.sel = null;
            hideExternalToolbar();
          } else {
            state.txt.sel = null;
            el('pinTextFootSel').textContent = '';
            renderInspector();
          }
          return;
        }
        selTimer = setTimeout(() => {
          state.txt.sel = offsets;
          el('pinTextFootSel').textContent = `선택 ${offsets.start}..${offsets.end}`;
          openExternalToolbar('selection');
        }, 50);
      });
    });

    // 외부 비모달 팝업 이벤트 (mousedown preventDefault로 호스트 선택 유지)
    popupEl.addEventListener('mousedown', (e) => {
      e.stopPropagation();
      if (e.target.tagName === 'INPUT') return;
      e.preventDefault();
    });

    el('frteGrip').addEventListener('pointerdown', (e) => {
      e.preventDefault();
      e.stopPropagation();
      state.toolbar.userDragged = true;
      state.toolbarDrag = {
        cx: e.clientX,
        cy: e.clientY,
        startLeft: state.toolbar.pos.left,
        startTop: state.toolbar.pos.top,
      };
    });

    el('frteFontBtn').addEventListener('click', () => openSubPopover('font'));
    el('frteSizeDropBtn').addEventListener('click', () => openSubPopover('size'));
    el('frteSizeDown').addEventListener('click', () => {
      if (state.toolbar.mode === 'card') {
        applyCardPatch({ fontSizePx: Math.max(10, state.txt.cardStyle.fontSizePx - 1) });
      } else {
        const cur = readSelectionStyle(state.txt.text, state.txt.runs, state.txt.cardStyle, state.txt.sel.start, state.txt.sel.end).fontSizePx || state.txt.cardStyle.fontSizePx;
        applySelectionSizePx(cur - 1);
      }
    });
    el('frteSizeUp').addEventListener('click', () => {
      if (state.toolbar.mode === 'card') {
        applyCardPatch({ fontSizePx: Math.min(96, state.txt.cardStyle.fontSizePx + 1) });
      } else {
        const cur = readSelectionStyle(state.txt.text, state.txt.runs, state.txt.cardStyle, state.txt.sel.start, state.txt.sel.end).fontSizePx || state.txt.cardStyle.fontSizePx;
        applySelectionSizePx(cur + 1);
      }
    });

    const sizeInput = el('frteSizeInput');
    sizeInput.addEventListener('pointerdown', (e) => {
      e.stopPropagation();
      borrowFocusToInput();
    });
    sizeInput.addEventListener('keydown', (e) => {
      if (e.key === 'Enter') {
        e.preventDefault();
        const v = parseFloat(sizeInput.value);
        if (Number.isFinite(v)) {
          if (state.toolbar.mode === 'card') applyCardPatch({ fontSizePx: Math.max(10, Math.min(96, v)) });
          else applySelectionSizePx(v);
        }
        sizeInput.blur();
      } else if (e.key === 'Escape') {
        e.preventDefault();
        sizeInput.blur();
      } else if (e.key === 'ArrowUp' || e.key === 'ArrowDown') {
        e.preventDefault();
        const delta = e.key === 'ArrowUp' ? 1 : -1;
        const base = parseFloat(sizeInput.value) || state.txt.cardStyle.fontSizePx;
        const next = Math.max(10, Math.min(96, base + delta));
        sizeInput.value = String(next);
        if (state.toolbar.mode === 'card') applyCardPatch({ fontSizePx: next });
        else applySelectionSizePx(next);
      }
    });
    sizeInput.addEventListener('blur', () => {
      const v = parseFloat(sizeInput.value);
      if (Number.isFinite(v)) {
        if (state.toolbar.mode === 'card') applyCardPatch({ fontSizePx: Math.max(10, Math.min(96, v)) });
        else applySelectionSizePx(v);
      }
      releaseBorrowedFocus();
    });

    el('frteBoldBtn').addEventListener('click', () => toggleFlag('bold'));
    el('frteItalicBtn').addEventListener('click', () => toggleFlag('italic'));
    el('frteUnderlineBtn').addEventListener('click', () => toggleFlag('underline'));
    el('frteColorBtn').addEventListener('click', () => openSubPopover('color'));
    el('frteBgBtn').addEventListener('click', () => openSubPopover('bg'));
    el('frteCopySelBtn').addEventListener('click', () => {
      if (!state.txt.sel) return;
      const slice = state.txt.text.slice(state.txt.sel.start, state.txt.sel.end);
      navigator.clipboard?.writeText?.(slice).catch(() => {});
      flashPin('text', `✓ 선택 ${slice.length}자 복사됨`);
    });
    el('frteClearBtn').addEventListener('click', () => {
      pushTextHistory();
      if (state.toolbar.mode === 'card') {
        state.txt.cardStyle = { fontFamily: TEXT_SAMPLES[state.textSample].fontFamily, fontSizePx: 13, bold: false, color: '' };
        state.txt.runs = [];
        renderTextPin(Boolean(state.txt.sel));
        flashPin('text', '전체 서식 초기화');
      } else if (state.txt.sel) {
        state.txt.runs = clearRunRange(state.txt.runs, state.txt.text.length, state.txt.sel.start, state.txt.sel.end);
        renderTextPin(true);
      }
    });
    el('frteCloseBtn').addEventListener('click', () => {
      hideExternalToolbar({ clearSelection: true });
    });

    // 3단계 Esc & 단축키
    window.addEventListener('keydown', (e) => {
      if (e.key === 'Escape') {
        if (state.toolbar.subPopup) {
          e.preventDefault();
          closeSubPopover();
          return;
        }
        if (state.toolbar.open) {
          e.preventDefault();
          hideExternalToolbar({ clearSelection: true });
          showStageToast('Esc 2단계: 외부 팝업 닫기 & 선택 해제 (노트는 닫히지 않음)');
          return;
        }
      }
    });

    pinTxtEl.addEventListener('keydown', (e) => {
      const mod = e.ctrlKey || e.metaKey;
      if (!mod) return;
      const key = e.key.toLowerCase();
      if (key === 'z' && !e.shiftKey && state.txt.undo.length > 0) {
        e.preventDefault();
        state.txt.redo.push({ cardStyle: { ...state.txt.cardStyle }, runs: state.txt.runs.map(cloneRun), w: state.txt.w, h: state.txt.h });
        applyHistoryEntry(state.txt.undo.pop());
        flashPin('text', '실행 취소');
      } else if (((key === 'z' && e.shiftKey) || key === 'y') && state.txt.redo.length > 0) {
        e.preventDefault();
        state.txt.undo.push({ cardStyle: { ...state.txt.cardStyle }, runs: state.txt.runs.map(cloneRun), w: state.txt.w, h: state.txt.h });
        applyHistoryEntry(state.txt.redo.pop());
        flashPin('text', '다시 실행');
      } else if (state.txt.sel && key === 'b') {
        e.preventDefault(); toggleFlag('bold');
      } else if (state.txt.sel && key === 'i') {
        e.preventDefault(); toggleFlag('italic');
      } else if (state.txt.sel && key === 'u') {
        e.preventDefault(); toggleFlag('underline');
      } else if (key === 'c' && state.txt.sel) {
        const slice = state.txt.text.slice(state.txt.sel.start, state.txt.sel.end);
        navigator.clipboard?.writeText?.(slice).catch(() => {});
        flashPin('text', `✓ 선택 ${slice.length}자 복사됨`);
      }
    });

    el('pinTextBodyWrap').addEventListener('wheel', (e) => {
      const wrap = e.currentTarget;
      const scrollable = wrap.scrollHeight > wrap.clientHeight + 2;
      if (scrollable && !e.shiftKey && !e.ctrlKey && !e.metaKey) return;
      e.preventDefault();
      const dy = e.deltaY < 0 ? 1 : -1;
      if (e.ctrlKey || e.metaKey) {
        state.txt.opacity = Math.max(20, Math.min(100, state.txt.opacity + dy * 10));
        renderTextPin(Boolean(state.txt.sel));
        flashPin('text', `투명도 ${state.txt.opacity}%`);
        return;
      }
      const prevPx = state.txt.cardStyle.fontSizePx;
      const nextPx = Math.max(10, Math.min(96, Math.round((prevPx + dy * 1.5) * 2) / 2));
      const scale = nextPx / prevPx;
      state.txt.cardStyle.fontSizePx = nextPx;
      state.txt.w = Math.max(180, Math.min(stage.clientWidth * 0.90, state.txt.w * scale));
      state.txt.h = Math.max(88, Math.min(stage.clientHeight * 0.90, state.txt.h * scale));
      renderTextPin(Boolean(state.txt.sel));
      flashPin('text', `${nextPx}px`);
    }, { passive: false });

    // 바탕화면 클릭 시 비모달 팝업 자동 닫기 (60ms 포커스 유예 대칭)
    stage.addEventListener('pointerdown', (e) => {
      if (!state.toolbar.open) return;
      if (pinTxtEl.contains(e.target) || popupEl.contains(e.target)) return;
      hideExternalToolbar({ clearSelection: true });
    });

    el('pinColorHeader').addEventListener('pointerdown', (e) => {
      if (e.button !== 0 || e.target.closest('button')) return;
      state.dragMove = { pinKey: 'color', cx: e.clientX, cy: e.clientY, startX: state.clr.x, startY: state.clr.y };
    });
    el('btnColorClose').addEventListener('click', () => {
      state.clr.visible = false;
      el('btnShowColorPin').classList.remove('is-active');
      renderColorPin();
    });
  }

  // ==================== 14. 상단 컨트롤 & 인스펙터 ====================
  function renderThemeChips() {
    const row = el('ctrlTheme');
    row.replaceChildren();
    for (const th of THEMES) {
      const btn = document.createElement('button');
      btn.type = 'button';
      btn.className = 'theme-chip' + (state.themeId === th.id ? ' is-active' : '');
      btn.innerHTML = `<span class="theme-dot" style="background:${th.dot}"></span><span>${th.label}</span>`;
      btn.onclick = () => {
        state.themeId = th.id;
        state.textThemeId = th.id;
        renderThemeChips();
        renderImagePin(false);
        renderTextPin(Boolean(state.txt.sel));
        renderColorPin();
      };
      row.appendChild(btn);
    }
  }

  function setupTopControls() {
    renderThemeChips();

    const bindSeg = (id, onPick) => {
      el(id).querySelectorAll('.seg-btn, .wall-btn').forEach((btn) => {
        btn.addEventListener('click', () => {
          el(id).querySelectorAll('.seg-btn, .wall-btn').forEach((b) => b.classList.remove('is-active'));
          btn.classList.add('is-active');
          onPick(btn.dataset.val);
        });
      });
    };

    bindSeg('ctrlImageFrame', (val) => {
      state.imageFrame = val;
      state.img.downsampledKey = '';
      renderImagePin(false);
      renderInspector();
    });

    bindSeg('ctrlImageSample', (val) => {
      state.imageSample = val;
      const src = sourceCanvases[val];
      state.img.natW = val === 'ui' ? 480 : 320;
      state.img.natH = Math.round(state.img.natW * (src.height / src.width));
      state.img.downsampledKey = '';
      resetPinSize('image');
    });

    bindSeg('ctrlTextSample', (val) => {
      state.textSample = val;
      const s = TEXT_SAMPLES[val];
      state.txt.text = s.text;
      state.txt.cardStyle = { fontFamily: s.fontFamily, fontSizePx: 13, bold: false, color: '' };
      state.txt.runs = s.runs.map(cloneRun);
      state.txt.undo = [];
      state.txt.redo = [];
      hideExternalToolbar({ clearSelection: true });
      renderTextPin(false);
    });

    bindSeg('ctrlWallpaper', (val) => {
      state.wallpaper = val;
      stage.dataset.wallpaper = val;
    });

    el('btnNarrowTest').addEventListener('click', (e) => {
      const btn = e.currentTarget;
      const active = btn.classList.toggle('is-active');
      if (active) {
        state.txt.w = 220;
        state.txt.h = 180;
        state.txt.y = 44;
        showStageToast('220px 좁은 노트여도 외부 팝업(ink-pinbar)이 노트 밖 하단에 풀 크기로 뜹니다!');
      } else {
        state.txt.w = 420;
        state.txt.h = 276;
      }
      state.toolbar.userDragged = false;
      renderTextPin(Boolean(state.txt.sel));
    });

    el('btnBottomFlipTest').addEventListener('click', (e) => {
      const btn = e.currentTarget;
      const active = btn.classList.toggle('is-active');
      if (active) {
        state.txt.y = stage.clientHeight - state.txt.h - 14;
        openExternalToolbar('card');
        showStageToast('하단 공간 부족 → 외부 팝업이 자동으로 노트 상단 외부(Above)로 플립되었습니다.');
      } else {
        state.txt.y = 44;
        state.toolbar.userDragged = false;
      }
      renderTextPin(Boolean(state.txt.sel));
    });

    el('btnShowColorPin').addEventListener('click', (e) => {
      state.clr.visible = !state.clr.visible;
      e.currentTarget.classList.toggle('is-active', state.clr.visible);
      renderColorPin();
    });

    el('btnResetAll').addEventListener('click', () => {
      state.themeId = 'frosted-tahoe';
      state.textThemeId = 'butter-note';
      state.imageFrame = 'auto';
      state.img = { ...state.img, x: 34, y: 36, w: 440, h: 266, zoom: 92, freeAspect: false, opacity: 100, downsampledKey: '' };
      const s = TEXT_SAMPLES[state.textSample];
      state.txt = {
        ...state.txt,
        x: 540, y: 44, w: 420, h: 276, opacity: 100,
        text: s.text,
        cardStyle: { fontFamily: s.fontFamily, fontSizePx: 13, bold: false, color: '' },
        runs: s.runs.map(cloneRun),
        undo: [], redo: [], sel: null, fontPreviewName: '',
      };
      el('btnNarrowTest').classList.remove('is-active');
      el('btnBottomFlipTest').classList.remove('is-active');
      hideExternalToolbar({ clearSelection: true });
      renderThemeChips();
      renderImagePin(false);
      renderTextPin(false);
      renderColorPin();
      renderInspector();
    });
  }

  function renderInspector() {
    const img = state.img;
    const src = sourceCanvases[state.imageSample];
    const ins = imageInsets();
    const slotW = Math.round(img.w - ins.left - ins.right);
    const slotH = Math.round(img.h - ins.top - ins.bottom);
    const cacheKey = `${state.imageSample}:${slotW}x${slotH}`;
    const isDown = (slotW / src.width < 0.65 || slotH / src.height < 0.65) && img.downsampledKey === cacheKey;

    let qualityLabel = 'GPU 고품질 보간';
    let qualityCls = 'm-pill';
    if (img.zoom === 100 && !img.freeAspect) {
      qualityLabel = '1:1 픽셀 퍼펙트';
      qualityCls = 'm-pill is-good';
    } else if (isDown) {
      qualityLabel = '2단계 고화질 다운샘플 활성';
      qualityCls = 'm-pill is-good';
    }

    el('imgMetrics').innerHTML =
      `<span class="m-pill">원본 ${src.width}×${src.height}px</span>` +
      `<span class="m-pill">슬롯 ${slotW}×${slotH}pt</span>` +
      `<span class="m-pill">배율 ${img.zoom}%</span>` +
      `<span class="m-pill ${img.freeAspect ? 'is-warn' : ''}">${img.freeAspect ? 'Shift 자유 비율' : '원본 비율 고정'}</span>` +
      `<span class="${qualityCls}">${qualityLabel}</span>`;

    const t = state.txt;
    const tb = state.toolbar;
    const sideLabel = {
      below: 'Below(하단 외부)',
      above: 'Above(상단 외부)',
      right: 'Right(우측 외부)',
      left: 'Left(좌측 외부)',
      docked: 'BottomDocked',
    }[tb.side] || tb.side;

    el('txtMetrics').innerHTML =
      `<span class="m-pill">창 ${Math.round(t.w)}×${Math.round(t.h)}pt</span>` +
      `<span class="m-pill">기준 ${t.cardStyle.fontSizePx}px</span>` +
      `<span class="m-pill">Run ${t.runs.length}개</span>` +
      `<span class="m-pill">${t.sel ? `선택 [${t.sel.start}..${t.sel.end}]` : '선택 없음'}</span>` +
      `<span class="m-pill is-good">노트 가림 0%</span>` +
      `<span class="m-pill">${tb.open ? `외부 팝업 #${tb.sessionSeq} · ${sideLabel} · ${tb.mode === 'card' ? '전체' : '선택'}` : '외부 팝업 숨김'}</span>` +
      `<span class="m-pill ${tb.focusBorrowed ? 'is-warn' : ''}">${tb.focusBorrowed ? '포커스 대여(입력 중)' : '비활성(포커스 0탈취)'}</span>`;
  }

  // ==================== 15. 초기화 ====================
  setupTopControls();
  setupHoverAndResizeHandles();
  setupPinInteractions();
  renderImagePin(false);
  renderTextPin(false);
  renderColorPin();
  renderInspector();
})();
