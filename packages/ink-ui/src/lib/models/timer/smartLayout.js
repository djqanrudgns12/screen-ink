// 스마트 레이아웃 · 강화 한국어 줄바꿈 방지 · 창 크기 폼팩터 분류

/**
 * 2D 창 크기`(winW, winH)`를 4종 위젯 형태(`strip` | `tile` | `tall` | `card`)로 분류한다.
 * 경계선 근처 떨림을 막기 위해 이전 형태(`prevForm`) 기준 `±6px` / `±0.05` 히스테리시스 데드밴드를 적용한다.
 * @param {number} winW
 * @param {number} winH
 * @param {'strip'|'tile'|'tall'|'card'} [prevForm]
 * @returns {'strip'|'tile'|'tall'|'card'}
 */
export function classifyTimerForm(winW, winH, prevForm = undefined) {
  const w = Math.max(180, Number(winW) || 560);
  const h = Math.max(100, Number(winH) || 380);
  const ratio = w / h;

  const isStripStrict = h < 209 || (ratio >= 2.0 && h < 294);
  const keepStrip = prevForm === 'strip' && (h <= 221 || (ratio >= 1.9 && h <= 306));
  if (isStripStrict || keepStrip) return 'strip';

  const isTileStrict = w < 324 && h < 269;
  const keepTile = prevForm === 'tile' && w <= 336 && h <= 281;
  if (isTileStrict || keepTile) return 'tile';

  const isTallStrict = (w < 354 && h >= 281) || ratio < 0.73;
  const keepTall = prevForm === 'tall' && ((w <= 366 && h >= 269) || ratio <= 0.83);
  if (isTallStrict || keepTall) return 'tall';

  return 'card';
}

/**
 * 2D 연속 반응형 확장 계수(`0` ~ `1`, 기준 `360×240` ~ `1200×780`).
 * @param {number} winW
 * @param {number} winH
 * @returns {number}
 */
export function computeGrowFactor(winW, winH) {
  const w = Math.max(180, Number(winW) || 560);
  const h = Math.max(100, Number(winH) || 380);
  const gx = Math.max(0, Math.min(1, (w - 360) / (1200 - 360)));
  const gy = Math.max(0, Math.min(1, (h - 240) / (780 - 240)));
  return Math.round(Math.min(gx, gy) * 1000) / 1000;
}

/**
 * 창 외부/뷰포트 크기 `(winW, winH)`만으로 폼팩터·위젯 형태·연속 배율을 결정한다(패널 내부 크기 입력 금지 -> 진동 루프 차단).
 * @param {number} winW
 * @param {number} winH
 * @param {'strip'|'tile'|'tall'|'card'} [prevForm]
 */
export function classifyTimerSurface(winW, winH, prevForm = undefined) {
  const w = Math.max(180, Number(winW) || 560);
  const h = Math.max(120, Number(winH) || 380);
  const form = classifyTimerForm(w, h, prevForm);
  const grow = computeGrowFactor(w, h);
  const showInlinePresets = w >= 420 && h >= 300 && form !== 'strip' && form !== 'tile';
  const showHeaderModes = w >= 470 && form !== 'strip' && form !== 'tile';

  if (w <= 400 || h <= 310 || form === 'strip' || form === 'tile') {
    return {
      kind: 'snugWidget',
      form,
      grow,
      snugWidget: true,
      compactControls: true,
      narrowDrawer: true,
      showInlinePresets: false,
      showHeaderModes,
      dialScale: 0.72 + grow * 0.14,
    };
  }
  if (w < 680 || h < 480) {
    return {
      kind: 'compact',
      form,
      grow,
      snugWidget: false,
      compactControls: true,
      narrowDrawer: w < 820,
      showInlinePresets,
      showHeaderModes,
      dialScale: 0.88 + grow * 0.16,
    };
  }
  if (w < 1040) {
    return {
      kind: 'standard',
      form,
      grow,
      snugWidget: false,
      compactControls: false,
      narrowDrawer: w < 820,
      showInlinePresets,
      showHeaderModes: true,
      dialScale: 1 + grow * 0.12,
    };
  }
  return {
    kind: 'wide',
    form,
    grow,
    snugWidget: false,
    compactControls: false,
    narrowDrawer: false,
    showInlinePresets: true,
    showHeaderModes: true,
    dialScale: 1.08 + grow * 0.12,
  };
}

/**
 * `compactControls` 계산식(PRD §6.3 고정).
 * @param {ReturnType<typeof classifyTimerSurface>} surface
 * @param {number} mainW
 */
export function isCompactControls(surface, mainW) {
  return Boolean(surface.compactControls || (!surface.snugWidget && (mainW || 900) < 680));
}

/**
 * 위젯 설정 팝오버가 좁은 창에서 풀시트로 전환돼야 하는지 판단(PRD §6.3 고정).
 * @param {number} mainW
 * @param {number} mainH
 * @param {number} winW
 * @param {number} winH
 */
export function isWidgetPopoverFullSheet(mainW, mainH, winW, winH) {
  return (mainW || winW || 340) < 320 || (mainH || winH || 240) < 280;
}

/**
 * 위젯 모드에서 표시할 단일 헤드라인 텍스트를 고른다.
 * @param {string} title
 * @param {string} note
 * @param {string} [fallback='집중 타이머']
 */
export function resolveWidgetHeadline(title, note, fallback = '집중 타이머') {
  const cleanTitle = String(title ?? '').trim();
  if (cleanTitle) return cleanTitle;
  const cleanNote = String(note ?? '').trim().split(/\r?\n/)[0]?.trim();
  if (cleanNote) return cleanNote;
  return fallback;
}

/**
 * 문자열의 시각 폭 단위(visualUnits)를 계산한다.
 * 한글/한자는 넓게(1.88), 대문자/기호는 중간(1.12), 소문자/숫자는 0.96, 공백은 0.52.
 * @param {string} text
 */
export function visualUnits(text) {
  let u = 0;
  for (const ch of String(text ?? '')) {
    const code = ch.codePointAt(0) ?? 0;
    if (ch === ' ' || ch === '\t') u += 0.52;
    else if ((code >= 0xac00 && code <= 0xd7a3) || (code >= 0x3131 && code <= 0x318e) || (code >= 0x4e00 && code <= 0x9fff)) u += 1.88;
    else if (code >= 65 && code <= 90) u += 1.12;
    else u += 0.96;
  }
  return u;
}

/**
 * `word-break: keep-all; overflow-wrap: break-word;` 규칙으로 예상 줄 수와 최소 줄 점유율(orphan 판단용)을 시뮬레이션한다.
 * @param {string} text
 * @param {number} maxWidthPx
 * @param {number} fontPx
 */
export function estimateWrappedLinesKeepAll(text, maxWidthPx, fontPx) {
  const src = String(text ?? '');
  if (!src.trim()) return { lineCount: 1, lastLineRatio: 1, maxTokenUnits: 0 };

  // 한 글자(1 unit = approx 0.52 * fontPx) 기준 수용 가능 visual units
  const unitPx = Math.max(4, fontPx * 0.53);
  const lineCapUnits = Math.max(4, maxWidthPx / unitPx);

  const paragraphs = src.split(/\r?\n/);
  let totalLines = 0;
  let lastLineUnits = 0;
  let maxTokenUnits = 0;

  for (const para of paragraphs) {
    const trimmed = para.trim();
    if (!trimmed) {
      totalLines += 1;
      lastLineUnits = 0;
      continue;
    }
    const tokens = trimmed.split(/(\s+)/);
    let curUnits = 0;
    let paraLines = 1;

    for (const tok of tokens) {
      const tu = visualUnits(tok);
      const isSpace = /^\s+$/.test(tok);
      if (!isSpace && tu > maxTokenUnits) maxTokenUnits = tu;

      if (curUnits === 0) {
        if (isSpace) continue;
        if (tu > lineCapUnits) {
          const extra = Math.floor((tu - 0.01) / lineCapUnits);
          paraLines += extra;
          curUnits = tu - extra * lineCapUnits;
        } else {
          curUnits = tu;
        }
      } else if (curUnits + tu <= lineCapUnits) {
        curUnits += tu;
      } else {
        if (isSpace) continue;
        paraLines += 1;
        if (tu > lineCapUnits) {
          const extra = Math.floor((tu - 0.01) / lineCapUnits);
          paraLines += extra;
          curUnits = tu - extra * lineCapUnits;
        } else {
          curUnits = tu;
        }
      }
    }
    totalLines += paraLines;
    lastLineUnits = curUnits;
  }

  return {
    lineCount: Math.max(1, totalLines),
    lastLineRatio: lineCapUnits > 0 ? Math.min(1, lastLineUnits / lineCapUnits) : 1,
    maxTokenUnits,
    lineCapUnits,
  };
}

/**
 * 전체 visual units 규모에 따른 최소 권장 줄당 폭 가드(minCpl).
 * @param {number} totalUnits
 */
export function minCpl(totalUnits) {
  if (totalUnits <= 18) return 10;
  if (totalUnits <= 42) return 16;
  return 22;
}

/**
 * `round(down, maxH, lineHeight)` 방식으로 잘림 없이 들어가는 최대 높이(px)를 내림 계산한다.
 * @param {number} maxHeightPx
 * @param {number} fontPx
 * @param {number} [lineHeightRatio=1.54]
 */
export function roundDownNoteMaxHeight(maxHeightPx, fontPx, lineHeightRatio = 1.54) {
  const linePx = Math.max(1, fontPx * lineHeightRatio);
  const fitLines = Math.max(1, Math.floor((Math.max(linePx, maxHeightPx) + 0.5) / linePx));
  return Math.floor(fitLines * linePx);
}

/**
 * 14단계 이진 탐색 + Anti-Orphan Guard로 가용 영역에 맞는 최적 글자 크기(px)를 찾는다.
 */
function solveMaxFontSize({
  text,
  availW,
  availH,
  minPx,
  maxPx,
  lineHeightRatio,
  preferSingleLine = false,
  isParagraphMode = false,
}) {
  const trimmed = String(text ?? '').trim();
  const units = visualUnits(trimmed || '타이머');
  const guardUnits = minCpl(units);

  let lo = minPx;
  let hi = maxPx;
  let best = minPx;

  for (let step = 0; step < 14; step += 1) {
    const mid = (lo + hi) / 2;
    const sim = estimateWrappedLinesKeepAll(trimmed, availW, mid);
    const fitsHeight = sim.lineCount * mid * lineHeightRatio <= availH + 1;
    const fitsSingleToken = sim.maxTokenUnits <= sim.lineCapUnits * 1.02;
    // Anti-Orphan Guard: 짧은 문구는 외톨이 2줄(1~2어절 떨어짐) 대신 한 줄 유지 바이어스
    const antiOrphanOk = !preferSingleLine || trimmed.includes('\n') || sim.lineCount === 1;
    const hasHealthyWidth = sim.lineCapUnits >= Math.min(guardUnits, units) || mid <= minPx + 1;
    // 목록/다중줄이면 마지막 줄이 너무 빈약한 1단어 고아 줄이 되지 않게 억제(여유 있을 때)
    const noShortOrphan = isParagraphMode || sim.lineCount === 1 || sim.lastLineRatio >= 0.24 || mid <= minPx + 2;

    if (fitsHeight && fitsSingleToken && antiOrphanOk && hasHealthyWidth && noShortOrphan) {
      best = mid;
      lo = mid;
    } else {
      hi = mid;
    }
  }
  return Math.round(best * 10) / 10;
}

/**
 * 18% 타이핑 히스테리시스: 이미 안전하게 들어가는 경우 작은 글자 변동으로 크기가 요동치지 않게 유지.
 */
function applyHysteresis(nextPx, prevPx, text, availW, availH, lineHeightRatio) {
  if (!Number.isFinite(prevPx) || prevPx <= 0) return nextPx;
  const simPrev = estimateWrappedLinesKeepAll(text, availW, prevPx);
  const stillFitsPrev = simPrev.lineCount * prevPx * lineHeightRatio <= availH + 1
    && simPrev.maxTokenUnits <= simPrev.lineCapUnits * 1.02;
  if (!stillFitsPrev) return nextPx;
  const relDiff = Math.abs(nextPx - prevPx) / prevPx;
  return relDiff < 0.18 ? prevPx : nextPx;
}

/**
 * `auto` 설명 정렬 결정: 2줄 이상·개행·번호/불릿 목록이면 `'left'`, 짧은 1줄 요약이면 `'center'`.
 * @param {'auto'|'center'|'left'} prefAlign
 * @param {string} note
 * @param {number} estimatedLines
 */
export function resolveNoteAlign(prefAlign, note, estimatedLines = 1) {
  if (prefAlign === 'center' || prefAlign === 'left') return prefAlign;
  const src = String(note ?? '');
  if (!src.trim()) return 'center';
  if (/\r?\n/.test(src)) return 'left';
  if (/^\s*(?:\d+[.)]|[-*•])\s+/m.test(src)) return 'left';
  if (estimatedLines >= 2) return 'left';
  return 'center';
}

/**
 * 패널 내부 가용 크기 `(mainW, mainH)`와 독립 배율(`titleScale`, `noteScale`) 기반으로
 * 제목·설명 글자 크기, 최대 높이 클리핑, 정렬을 계산한다(창 전체가 아니라 `mainW/mainH`만 사용).
 */
export function computeSmartTypography({
  mainW = 860,
  mainH = 540,
  snugWidget = false,
  title = '',
  note = '',
  titleScale = 100,
  noteScale = 100,
  noteAlign = 'auto',
  layoutFocus = 'balanced',
  prevTitlePx = 0,
  prevNotePx = 0,
}) {
  const safeW = Math.max(160, Number(mainW) || 860);
  const safeH = Math.max(90, Number(mainH) || 540);
  const contentW = Math.min(safeW - 36, 720);

  const focusNoteBoost = layoutFocus === 'note' ? 1.24 : layoutFocus === 'timer' ? 0.78 : 1;
  const focusClockScale = layoutFocus === 'timer' ? 1.12 : layoutFocus === 'note' ? 0.86 : 1;

  const tScale = Math.max(0.8, Math.min(1.6, (Number(titleScale) || 100) / 100));
  const nScale = Math.max(0.8, Math.min(1.8, (Number(noteScale) || 100) / 100));

  const titleMaxPx = Math.round((snugWidget ? 18 : Math.min(34, safeW * 0.036 + 10)) * tScale);
  const titleMinPx = Math.round((snugWidget ? 12 : 14) * Math.min(1.15, tScale));
  const titleAvailH = snugWidget ? 30 : Math.max(36, safeH * 0.1 * tScale);

  const hasExplicitTitleBreak = /\r?\n/.test(title);
  const singleLineBias = !hasExplicitTitleBreak && visualUnits(title) <= 34;

  const rawTitlePx = solveMaxFontSize({
    text: title || '활동 제목',
    availW: contentW,
    availH: titleAvailH,
    minPx: Math.min(titleMinPx, titleMaxPx),
    maxPx: titleMaxPx,
    lineHeightRatio: 1.28,
    preferSingleLine: singleLineBias,
    isParagraphMode: false,
  });
  const titlePx = applyHysteresis(rawTitlePx, prevTitlePx, title || '활동 제목', contentW, titleAvailH, 1.28);

  // 설명 영역 계산: 개행·목록 여부에 따라 1줄 바이어스 vs 다중줄 왼쪽 정렬 전환
  const hasNoteBreaks = /\r?\n/.test(note) || /^\s*(?:\d+[.)]|[-*•])\s+/m.test(note);
  const noteMaxBase = snugWidget ? 13 : Math.min(24, safeW * 0.022 + 9);
  const noteMaxPx = Math.round(noteMaxBase * nScale * Math.min(1.15, focusNoteBoost));
  const noteMinPx = Math.round((snugWidget ? 11 : 12.5) * Math.min(1.1, nScale));
  const rawNoteAreaH = Math.max(44, (snugWidget ? 34 : safeH * 0.24) * focusNoteBoost * Math.min(1.25, nScale));

  const notePrefSingleLine = !hasNoteBreaks && visualUnits(note) <= 36;
  const rawNotePx = solveMaxFontSize({
    text: note || '설명',
    availW: contentW,
    availH: rawNoteAreaH,
    minPx: Math.min(noteMinPx, noteMaxPx),
    maxPx: noteMaxPx,
    lineHeightRatio: 1.54,
    preferSingleLine: notePrefSingleLine,
    isParagraphMode: hasNoteBreaks,
  });
  const notePx = applyHysteresis(rawNotePx, prevNotePx, note || '설명', contentW, rawNoteAreaH, 1.54);
  const noteSim = estimateWrappedLinesKeepAll(note, contentW, notePx);
  const resolvedNoteAlign = resolveNoteAlign(noteAlign, note, noteSim.lineCount);
  const noteMaxHeightPx = roundDownNoteMaxHeight(rawNoteAreaH, notePx, 1.54);

  return {
    titlePx,
    notePx,
    noteMaxHeightPx,
    noteAlign: resolvedNoteAlign,
    noteLineCount: noteSim.lineCount,
    focusClockScale,
    clockFlexRatio: layoutFocus === 'timer' ? 1.35 : layoutFocus === 'note' ? 0.72 : 1,
  };
}
