(() => {
const T = (window.ShookTimerV2 = window.ShookTimerV2 || {});
/**
 * 슉쇽(ShookShok) 스마트 타이포그래피 · 한국어 줄바꿈 방지 강화 · 반응형 폼팩터 엔진
 * Tidy Task Toolkit v6.1.0의 layout.js + timerDisplayPreferences.js를 전수 이식하고,
 * 한국어 어절 단위(keep-all) 추정과 단일 문장 1줄 유지 바이어스(Anti-Orphan Guard)를 강화했습니다.
 */

const TITLE_SCALE_MIN = 80;
const TITLE_SCALE_MAX = 160;
const TITLE_SCALE_PRESETS = [85, 100, 115, 135];

const NOTE_SCALE_MIN = 80;
const NOTE_SCALE_MAX = 180;
const NOTE_SCALE_PRESETS = [85, 100, 120, 145];

const NOTE_ALIGNS = ['auto', 'center', 'left'];
const LAYOUT_FOCUSES = ['balanced', 'note', 'timer'];

const DISPLAY_PRESET_RESET = Object.freeze({
  titleScale: 100,
  noteScale: 100,
  noteAlign: 'auto',
  layoutFocus: 'balanced',
});

const LIST_LINE_PREFIX = /^\s*(?:\d+[.)]|[-•*▪▫✓✔①-⑳]|[가-하][.)])\s*/;
const NARROW_PUNCT = /[.,!?:;'"()\[\]·/|]/;
const clamp = (v, min, max) => Math.max(min, Math.min(max, v));
const roundHalf = (v) => Math.round(v * 2) / 2;

function stepDisplayScale(key, current, delta) {
  const min = key === 'titleScale' ? TITLE_SCALE_MIN : NOTE_SCALE_MIN;
  const max = key === 'titleScale' ? TITLE_SCALE_MAX : NOTE_SCALE_MAX;
  return clamp(Math.round((current + delta) / 5) * 5, min, max);
}

function displayPresetLabel(val) {
  return val === 100 ? '자동' : val < 100 ? '작게' : val <= 125 ? '크게' : '더 크게';
}

/**
 * 글꼴의 시각적 가로 비중을 정밀 계산 (한글 0.98em, 공백 0.34em, 좁은 부호 0.38em, ASCII 0.55em, CJK/이모지 1.04em)
 */
function visualUnits(text) {
  if (!text) return 0;
  let units = 0;
  for (const ch of text) {
    const code = ch.codePointAt(0) ?? 0;
    if (ch === ' ' || ch === '\t') units += 0.34;
    else if (NARROW_PUNCT.test(ch)) units += 0.38;
    else if (code <= 0x7f) units += 0.55;
    else if ((code >= 0xac00 && code <= 0xd7a3) || (code >= 0x3131 && code <= 0x318e)) units += 0.98;
    else units += 1.04;
  }
  return units;
}

/**
 * CSS `word-break: keep-all` + `overflow-wrap: break-word` 동작에 맞춘 한국어 어절 단위 줄바꿈 횟수 추정
 */
function estimateWrappedLinesKeepAll(text, availWidthPx, fontSizePx) {
  if (!text) return 1;
  const safeWidth = Math.max(48, availWidthPx - 18);
  const cap = Math.max(1.5, safeWidth / Math.max(1, fontSizePx));
  const rawLines = text.split(/\r?\n/);
  let total = 0;

  for (const raw of rawLines) {
    const line = raw.trimEnd();
    if (!line) {
      total += 1;
      continue;
    }
    const tokens = line.split(/(\s+)/).filter(Boolean);
    let currentLineUnits = 0;
    let lineCount = 1;

    for (const token of tokens) {
      const u = visualUnits(token);
      if (/^\s+$/.test(token)) {
        if (currentLineUnits + u <= cap) currentLineUnits += u;
        continue;
      }
      if (currentLineUnits === 0) {
        if (u <= cap) {
          currentLineUnits = u;
        } else {
          const extra = Math.ceil(u / cap) - 1;
          lineCount += extra;
          currentLineUnits = u - extra * cap;
        }
      } else if (currentLineUnits + u <= cap) {
        currentLineUnits += u;
      } else {
        lineCount += 1;
        if (u <= cap) {
          currentLineUnits = u;
        } else {
          const extra = Math.ceil(u / cap) - 1;
          lineCount += extra;
          currentLineUnits = u - extra * cap;
        }
      }
    }
    total += lineCount;
  }
  return Math.max(1, total);
}

/**
 * 창 전체 크기(winW, winH)만으로 표면 폼팩터 분류 (드래그 진동 방지를 위해 mainW/mainH 미사용 + ±6px/±0.05 히스테리시스)
 */
function classifyTimerSurface({
  width,
  height,
  widgetMode = false,
  fullscreen = false,
  hasVisibleNote = false,
  prevForm = null,
}) {
  const safeW = Math.max(1, Number.isFinite(width) ? width : 960);
  const safeH = Math.max(1, Number.isFinite(height) ? height : 680);
  const snugWidget = !fullscreen && (widgetMode || safeW < 480 || safeH < 350);

  let form;
  if (fullscreen) {
    form = 'fullscreen';
  } else if (!snugWidget) {
    form = 'standard';
  } else {
    const ratio = safeW / safeH;
    if (prevForm === 'strip' && safeH < 182 && ratio >= 1.5) form = 'strip';
    else if (prevForm === 'tile' && !(safeH < 170 && ratio >= 1.6) && safeW < 298 && safeH < 278) form = 'tile';
    else if (prevForm === 'tall' && !(safeW < 286 && safeH < 266) && ratio <= 0.93 && safeH >= 266) form = 'tall';
    else if (
      prevForm === 'card' &&
      !(safeH < 170 && ratio >= 1.6) &&
      !(safeW < 286 && safeH < 266) &&
      !(ratio <= 0.83 && safeH >= 278)
    ) {
      form = 'card';
    } else if (safeH < 176 && ratio >= 1.55) form = 'strip';
    else if (safeW < 292 && safeH < 272) form = 'tile';
    else if (ratio <= 0.88 && safeH >= 272) form = 'tall';
    else form = 'card';
  }

  const compactRowStage =
    snugWidget &&
    (form === 'strip' ||
      (hasVisibleNote && ((form === 'card' && safeH < 305) || (form === 'tile' && safeH < 245))));

  return {
    snugWidget,
    form,
    compactRowStage,
    overlayPanels: !snugWidget && (safeW < 820 || safeH < 480),
    compactControls: !snugWidget && (safeW <= 760 || safeH < 540),
    compactConfirm: safeH < 235 || safeW < 310,
  };
}

function resolveWidgetHeadline(title, fallbackName) {
  const cleanTitle = (title || '').trim();
  if (cleanTitle) return { text: cleanTitle, isPlaceholder: false };
  return { text: fallbackName, isPlaceholder: true };
}

function resolveNoteAlign(note, prefAlign = 'auto') {
  if (prefAlign === 'left' || prefAlign === 'center') return prefAlign;
  const nonEmptyLines = (note || '')
    .split(/\r?\n/)
    .map((line) => line.trim())
    .filter(Boolean);
  if (nonEmptyLines.length >= 3 || nonEmptyLines.some((line) => LIST_LINE_PREFIX.test(line))) {
    return 'left';
  }
  return 'center';
}

/**
 * 컨테이너(.timer-main) 크기 · 텍스트 분량 · 제목/설명 개별 배율 기반 스마트 타이포그래피 계산
 */
function computeSmartTypography({
  width,
  height,
  form,
  title,
  note,
  placeholderTitle,
  noteFocused = false,
  displayPrefs = {},
  prevNotePx = 0,
}) {
  const safeW = Math.max(160, Number.isFinite(width) ? width : 880);
  const safeH = Math.max(100, Number.isFinite(height) ? height : 600);
  const titleScale = (Number(displayPrefs?.titleScale) || 100) / 100;
  const noteScale = (Number(displayPrefs?.noteScale) || 100) / 100;
  const layoutFocus = displayPrefs?.layoutFocus || 'balanced';
  const noteAlignPref = displayPrefs?.noteAlign || 'auto';

  const isWidget = form === 'strip' || form === 'tile' || form === 'tall' || form === 'card';
  const grow = isWidget ? clamp(Math.min((safeW - 340) / 560, (safeH - 230) / 420), 0, 1) : 0;

  /* 1. 제목 한 줄 피팅 (Tidy Task보다 넉넉한 가용 폭으로 불필요한 줄바꿈 차단) */
  const availTitleWidth = isWidget ? Math.max(100, safeW - 36) : Math.max(160, safeW - 116);
  const headline = (title && title.trim()) || placeholderTitle || '';
  const titleUnits = Math.max(4.2, visualUnits(headline));

  let titleFloor = 20;
  let titleCeil = 42;
  let titleHeightCap = safeH * 0.052 + 12;
  let titleHardFactor = 1.45;
  if (form === 'fullscreen') {
    titleFloor = 26;
    titleCeil = 62;
    titleHeightCap = safeH * 0.064 + 14;
  } else if (form === 'tall' || form === 'card') {
    titleFloor = roundHalf(14 + grow * 6);
    titleCeil = roundHalf(21 + grow * 20);
    titleHeightCap = safeH * (0.056 + grow * 0.006) + (7 + grow * 5);
    titleHardFactor = 1.6;
  } else if (form === 'tile') {
    titleFloor = 13;
    titleCeil = 19;
    titleHeightCap = Math.min(safeW * 0.075, safeH * 0.082);
    titleHardFactor = 1.3;
  } else if (form === 'strip') {
    titleFloor = 13;
    titleCeil = 18;
    titleHeightCap = safeH * 0.135;
    titleHardFactor = 1.25;
  }

  const fitTitleOneLine = (availTitleWidth * 0.94) / titleUnits;
  const autoTitle = clamp(Math.min(fitTitleOneLine, titleHeightCap), titleFloor, titleCeil);
  const hardTitleMax = Math.max(
    titleFloor,
    Math.min(
      titleCeil * titleHardFactor,
      availTitleWidth / (form === 'strip' ? 4.5 : 4.2),
      isWidget ? safeH * (form === 'strip' ? 0.22 : 0.14) : titleCeil * 1.45,
    ),
  );
  const titlePx = roundHalf(clamp(autoTitle * titleScale, titleFloor * 0.85, hardTitleMax));

  /* 2. 설명 가용 폭/높이 & 화면 비중(layoutFocus) */
  const availNoteWidth =
    form === 'fullscreen'
      ? Math.min(safeW - 48, Math.max(880, safeW * 0.90))
      : isWidget
        ? Math.max(120, safeW - 24)
        : Math.min(safeW - 36, Math.max(660, safeW * 0.92));

  const minStageReserve =
    form === 'fullscreen'
      ? Math.max(220, safeH * 0.34)
      : form === 'standard'
        ? Math.max(176, safeH * 0.36)
        : form === 'strip'
          ? Math.max(48, safeH * 0.48)
          : form === 'tile'
            ? Math.max(76, safeH * 0.44)
            : Math.max(88, safeH * 0.38);

  let focusRatio = layoutFocus === 'note' ? 0.50 : layoutFocus === 'timer' ? 0.24 : 0.36;
  if (form === 'card') {
    focusRatio =
      layoutFocus === 'note' ? 0.36 + grow * 0.12 : layoutFocus === 'timer' ? 0.20 + grow * 0.06 : 0.28 + grow * 0.10;
  } else if (form === 'tall') {
    focusRatio =
      layoutFocus === 'note' ? 0.42 + grow * 0.10 : layoutFocus === 'timer' ? 0.24 + grow * 0.05 : 0.33 + grow * 0.08;
  } else if (form === 'tile' || form === 'strip') {
    focusRatio = 0.22;
  }

  const chromeReserve = isWidget ? titlePx * 1.35 + (safeH >= 380 ? 86 : 64) : titlePx * 1.35 + 110;
  const noteMaxHeightPx =
    form === 'strip'
      ? Math.round(
          clamp(safeH * 0.22, 22, Math.max(22, Math.min(34, safeH - minStageReserve - (titlePx * 1.3 + 22)))),
        )
      : Math.round(clamp(safeH * focusRatio, 28, Math.max(28, safeH - minStageReserve - chromeReserve)));

  /* 3. 한국어 어절 줄바꿈 방지 강화: minCpl 상향 + 단일 문장 1줄 유지 바이어스 */
  const minCpl =
    form === 'fullscreen'
      ? 18
      : form === 'standard'
        ? 14
        : form === 'strip'
          ? 11
          : form === 'card'
            ? 9.5 + grow * 3.5
            : 8.5;
  let widthCap = availNoteWidth / minCpl;

  const noteFloor =
    form === 'fullscreen'
      ? 17
      : form === 'strip'
        ? 11
        : form === 'tile'
          ? 11.5
          : isWidget
            ? roundHalf(12 + grow * 2.5)
            : 14;
  const noteCeil =
    form === 'fullscreen'
      ? 48
      : form === 'strip'
        ? 15
        : form === 'tile'
          ? 17
          : isWidget
            ? roundHalf(18 + grow * 16)
            : 28;

  const cleanNote = (note || '').trim();
  let antiWrapActive = false;

  if (cleanNote && !cleanNote.includes('\n')) {
    const units = visualUnits(cleanNote);
    const oneLineLimit = form === 'fullscreen' ? 36 : form === 'standard' ? 30 : form === 'card' ? 24 : 16;
    if (units > 0 && units <= oneLineLimit) {
      const singleLinePx = (availNoteWidth - 22) / (units * 1.04);
      const minReadable = form === 'strip' ? 11 : isWidget ? 12.5 : 14.5;
      if (singleLinePx >= minReadable) {
        widthCap = Math.min(widthCap, singleLinePx);
        antiWrapActive = true;
      }
    }
  }

  let autoNote;
  if (!cleanNote) {
    autoNote =
      form === 'fullscreen'
        ? clamp(safeW * 0.02 + 8, 18, 28)
        : isWidget
          ? clamp(safeW * 0.036 + 4, noteFloor, noteCeil)
          : clamp(safeW * 0.018 + 6, 15, 21);
  } else {
    const searchCeil = Math.min(noteCeil, widthCap);
    autoNote = noteFloor;
    if (searchCeil > noteFloor) {
      const padReserve = isWidget ? 8 : 10;
      let low = noteFloor;
      let high = searchCeil;
      for (let step = 0; step < 14; step++) {
        const mid = (low + high) / 2;
        const lines = form === 'strip' ? 1 : estimateWrappedLinesKeepAll(cleanNote, availNoteWidth, mid);
        if (padReserve + lines * (mid * 1.52) <= noteMaxHeightPx) {
          autoNote = mid;
          low = mid;
        } else {
          high = mid;
        }
      }
      autoNote = roundHalf(autoNote);
    } else {
      autoNote = roundHalf(Math.max(11, searchCeil));
    }
  }

  const hardNoteMax =
    form === 'strip'
      ? Math.max(11, Math.min(18, noteMaxHeightPx / 1.3))
      : Math.max(
          noteFloor,
          Math.min(noteCeil * 1.85, availNoteWidth / 5.2, isWidget ? noteMaxHeightPx / 1.35 : noteCeil * 1.85),
        );
  const scaledNote = roundHalf(clamp(autoNote * noteScale, noteFloor * 0.85, hardNoteMax));

  let notePx = scaledNote;
  if (noteFocused && prevNotePx > 0) {
    if (scaledNote >= prevNotePx && scaledNote < prevNotePx * 1.18) {
      notePx = prevNotePx;
    }
  }

  const estimatedLines = cleanNote
    ? form === 'strip'
      ? 1
      : estimateWrappedLinesKeepAll(cleanNote, availNoteWidth, notePx)
    : 1;

  return {
    titlePx,
    notePx,
    noteMaxHeightPx,
    availNoteWidth: Math.round(availNoteWidth),
    resolvedAlign: resolveNoteAlign(note, noteAlignPref),
    estimatedLines,
    antiWrapActive,
    grow,
  };
}

Object.assign(T, {
  TITLE_SCALE_MIN,
  TITLE_SCALE_MAX,
  TITLE_SCALE_PRESETS,
  NOTE_SCALE_MIN,
  NOTE_SCALE_MAX,
  NOTE_SCALE_PRESETS,
  NOTE_ALIGNS,
  LAYOUT_FOCUSES,
  DISPLAY_PRESET_RESET,
  stepDisplayScale,
  displayPresetLabel,
  visualUnits,
  estimateWrappedLinesKeepAll,
  classifyTimerSurface,
  resolveWidgetHeadline,
  resolveNoteAlign,
  computeSmartTypography,
});
})();
