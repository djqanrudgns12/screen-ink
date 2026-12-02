// 다중 타이머 창 좌표 복원 · 2-pass 배치 · 스냅 잠금 · 전체화면 복원 3경로 (PRD §6.3)

export const SNAP_DEBOUNCE_MS = 200;
export const PROGRAMMATIC_MOVE_LOCK_MS = 220;

export const DEFAULT_NORMAL_BOUNDS = Object.freeze({ width: 920, height: 620 });
export const WIDGET_FORM_PRESETS = Object.freeze({
  bar: { id: 'bar', label: '가로 막대', labelKey: 'timer.widgetPreset.bar', width: 340, height: 148 },
  pill: { id: 'pill', label: '슬림 알약', labelKey: 'timer.widgetPreset.pill', width: 280, height: 140 },
  compact: { id: 'compact', label: '컴팩트 카드', labelKey: 'timer.widgetPreset.compact', width: 320, height: 220 },
  square: { id: 'square', label: '정사각 다이얼', labelKey: 'timer.widgetPreset.square', width: 290, height: 290 },
});

/**
 * 창 사각형이 작업 영역 밖으로 벗어나지 않도록 안전 클램핑한다.
 */
export function ensureRectOnScreen(rect, workArea) {
  const minW = 220;
  const minH = 140;
  const waX = Number(workArea?.x ?? 0);
  const waY = Number(workArea?.y ?? 0);
  const waW = Math.max(minW, Number(workArea?.width ?? 1440));
  const waH = Math.max(minH, Number(workArea?.height ?? 900));

  const width = Math.max(minW, Math.min(waW, Math.round(rect.width)));
  const height = Math.max(minH, Math.min(waH, Math.round(rect.height)));
  const maxX = waX + waW - width;
  const maxY = waY + waH - height;
  const x = Math.max(waX, Math.min(maxX, Math.round(rect.x)));
  const y = Math.max(waY, Math.min(maxY, Math.round(rect.y)));
  return { x, y, width, height };
}

/**
 * 다른 타이머 창이나 화면 가장자리에 가까운 경우 부드럽게 자석 스냅한다(12px 임계값).
 */
export function snapWindowPosition(rect, workArea, otherRects = [], threshold = 12) {
  let { x, y, width, height } = rect;
  const waX = Number(workArea?.x ?? 0);
  const waY = Number(workArea?.y ?? 0);
  const waR = waX + Number(workArea?.width ?? 1440);
  const waB = waY + Number(workArea?.height ?? 900);

  if (Math.abs(x - waX) <= threshold) x = waX;
  else if (Math.abs(x + width - waR) <= threshold) x = waR - width;

  if (Math.abs(y - waY) <= threshold) y = waY;
  else if (Math.abs(y + height - waB) <= threshold) y = waB - height;

  for (const o of otherRects) {
    const ox = Number(o.x);
    const oy = Number(o.y);
    const ow = Number(o.width);
    const oh = Number(o.height);
    const yNear = y + height >= oy - 32 && y <= oy + oh + 32;
    const xNear = x + width >= ox - 32 && x <= ox + ow + 32;
    if (yNear) {
      if (Math.abs(x - (ox + ow)) <= threshold) x = ox + ow;
      else if (Math.abs(x + width - ox) <= threshold) x = ox - width;
    }
    if (xNear) {
      if (Math.abs(y - (oy + oh)) <= threshold) y = oy + oh;
      else if (Math.abs(y + height - oy) <= threshold) y = oy - height;
    }
  }
  return ensureRectOnScreen({ x, y, width, height }, workArea);
}

/**
 * 전체화면 ↔ 위젯 ↔ 창 축소 위젯('shrunk-snug') 간 3경로 복원 상태 머신(PRD §6.3).
 */
export function createWindowModeTracker() {
  let state = {
    widgetMode: false,
    fullscreen: false,
    alwaysOnTop: false,
    modeBeforeFullscreen: /** @type {'normal'|'widget'|'shrunk-snug'} */ ('normal'),
    normalBounds: { x: 120, y: 80, width: DEFAULT_NORMAL_BOUNDS.width, height: DEFAULT_NORMAL_BOUNDS.height },
    widgetBounds: { x: 120, y: 80, width: WIDGET_FORM_PRESETS.compact.width, height: WIDGET_FORM_PRESETS.compact.height },
    settingsBeforeFullscreen: false,
    pinnedBeforeWidget: false,
    widgetPreset: 'compact',
  };

  return {
    get state() {
      return { ...state };
    },
    recordBounds(rect, isSnugNow = false) {
      if (state.fullscreen) return;
      const nextRect = {
        x: rect.x,
        y: rect.y,
        width: rect.width,
        height: rect.height,
        ...(Number.isFinite(rect.physX) && Number.isFinite(rect.physY)
          ? { physX: Math.round(rect.physX), physY: Math.round(rect.physY) }
          : {}),
      };
      if (state.widgetMode || isSnugNow) {
        state.widgetBounds = nextRect;
      } else {
        state.normalBounds = nextRect;
      }
    },
    enterWidget(preset = state.widgetPreset) {
      if (state.widgetMode) return null;
      const dim = WIDGET_FORM_PRESETS[preset] ?? WIDGET_FORM_PRESETS.compact;
      state.pinnedBeforeWidget = state.alwaysOnTop;
      state.widgetMode = true;
      state.widgetPreset = dim.id;
      const target = {
        x: state.normalBounds.x,
        y: state.normalBounds.y,
        width: dim.width,
        height: dim.height,
        ...(Number.isFinite(state.normalBounds.physX) && Number.isFinite(state.normalBounds.physY)
          ? { physX: Math.round(state.normalBounds.physX), physY: Math.round(state.normalBounds.physY) }
          : {}),
      };
      state.widgetBounds = target;
      return { target, setAlwaysOnTop: true };
    },
    exitWidget() {
      if (!state.widgetMode) return null;
      state.widgetMode = false;
      return {
        target: { ...state.normalBounds },
        setAlwaysOnTop: state.pinnedBeforeWidget,
      };
    },
    enterFullscreen({ settingsOpen, isShrunkSnug }) {
      if (state.fullscreen) return;
      state.settingsBeforeFullscreen = Boolean(settingsOpen);
      state.modeBeforeFullscreen = state.widgetMode
        ? 'widget'
        : isShrunkSnug
          ? 'shrunk-snug'
          : 'normal';
      state.fullscreen = true;
    },
    exitFullscreen() {
      if (!state.fullscreen) return null;
      state.fullscreen = false;
      const prevMode = state.modeBeforeFullscreen;
      const restoreSettings = state.settingsBeforeFullscreen;
      if (prevMode === 'widget') {
        state.widgetMode = true;
        return {
          target: { ...state.widgetBounds },
          restoreSettings,
          restoreAlwaysOnTop: true,
        };
      }
      if (prevMode === 'shrunk-snug') {
        state.widgetMode = false;
        return {
          target: { ...state.widgetBounds },
          restoreSettings,
          restoreAlwaysOnTop: state.alwaysOnTop,
        };
      }
      state.widgetMode = false;
      return {
        target: { ...state.normalBounds },
        restoreSettings,
        restoreAlwaysOnTop: state.alwaysOnTop,
      };
    },
    setAlwaysOnTop(flag) {
      state.alwaysOnTop = Boolean(flag);
    },
  };
}
