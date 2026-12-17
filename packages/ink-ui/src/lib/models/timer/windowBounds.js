// 다중 타이머 창 좌표 복원 · 4상태(normal / widget / maximized / fullscreen) · 자석 스냅

export const SNAP_DEBOUNCE_MS = 200;
export const PROGRAMMATIC_MOVE_LOCK_MS = 220;

/** 처음 열리는 크기. Rust `timer.rs`의 `DEFAULT_W`·`DEFAULT_H`와 같아야 한다. */
export const DEFAULT_NORMAL_BOUNDS = Object.freeze({ width: 720, height: 490 });
export const MIN_TIMER_SIZE = Object.freeze({ width: 220, height: 124 });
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
  const minW = MIN_TIMER_SIZE.width;
  const minH = MIN_TIMER_SIZE.height;
  const width0 = Math.max(minW, Math.round(rect.width));
  const height0 = Math.max(minH, Math.round(rect.height));
  if (
    !workArea ||
    !Number.isFinite(Number(workArea.width)) ||
    !Number.isFinite(Number(workArea.height))
  ) {
    return {
      x: Math.round(rect.x),
      y: Math.round(rect.y),
      width: width0,
      height: height0,
    };
  }
  const waX = Number(workArea.x ?? 0);
  const waY = Number(workArea.y ?? 0);
  const waW = Math.max(minW, Number(workArea.width));
  const waH = Math.max(minH, Number(workArea.height));

  const width = Math.min(waW, width0);
  const height = Math.min(waH, height0);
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
  if (
    !workArea ||
    !Number.isFinite(Number(workArea.width)) ||
    !Number.isFinite(Number(workArea.height))
  ) {
    return ensureRectOnScreen(rect, null);
  }
  let { x, y, width, height } = rect;
  const waX = Number(workArea.x ?? 0);
  const waY = Number(workArea.y ?? 0);
  const waR = waX + Number(workArea.width);
  const waB = waY + Number(workArea.height);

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
 * 4상태(normal / widget / maximized / fullscreen) 간 손실 없는 크기·위치·고정 복원 상태 머신.
 */
export function createWindowModeTracker() {
  let state = {
    windowMode: /** @type {'normal'|'widget'|'maximized'|'fullscreen'} */ ('normal'),
    preExpandMode: /** @type {'normal'|'widget'} */ ('normal'),
    widgetMode: false,
    maximized: false,
    fullscreen: false,
    alwaysOnTop: false,
    modeBeforeFullscreen: /** @type {'normal'|'widget'|'shrunk-snug'|'maximized'} */ ('normal'),
    normalBounds: { x: 120, y: 80, width: DEFAULT_NORMAL_BOUNDS.width, height: DEFAULT_NORMAL_BOUNDS.height },
    widgetBounds: { x: 120, y: 80, width: WIDGET_FORM_PRESETS.compact.width, height: WIDGET_FORM_PRESETS.compact.height },
    settingsBeforeFullscreen: false,
    pinnedBeforeWidget: false,
    pinnedBeforeFullscreen: false,
    widgetPreset: 'compact',
  };

  function syncLegacyFlags() {
    state.widgetMode = state.windowMode === 'widget';
    state.maximized = state.windowMode === 'maximized';
    state.fullscreen = state.windowMode === 'fullscreen';
  }

  return {
    get state() {
      return { ...state };
    },
    recordBounds(rect, isSnugNow = false) {
      if (state.windowMode === 'maximized' || state.windowMode === 'fullscreen') return;
      const nextRect = {
        x: rect.x,
        y: rect.y,
        width: rect.width,
        height: rect.height,
        ...(Number.isFinite(rect.physX) && Number.isFinite(rect.physY)
          ? { physX: Math.round(rect.physX), physY: Math.round(rect.physY) }
          : {}),
      };
      if (state.windowMode === 'widget' || isSnugNow) {
        state.widgetBounds = nextRect;
      } else {
        state.normalBounds = nextRect;
      }
    },
    applyNativeMode({ mode, preExpandMode, x, y, width, height, alwaysOnTop }) {
      if (mode === 'normal' || mode === 'widget' || mode === 'maximized' || mode === 'fullscreen') {
        state.windowMode = mode;
      }
      if (preExpandMode === 'normal' || preExpandMode === 'widget') {
        state.preExpandMode = preExpandMode;
      }
      if (typeof alwaysOnTop === 'boolean') {
        state.alwaysOnTop = alwaysOnTop;
      }
      if (state.windowMode === 'normal' && Number.isFinite(width) && Number.isFinite(height)) {
        state.normalBounds = { x, y, width, height };
      } else if (state.windowMode === 'widget' && Number.isFinite(width) && Number.isFinite(height)) {
        state.widgetBounds = { x, y, width, height };
      }
      syncLegacyFlags();
    },
    enterWidget(preset = state.widgetPreset) {
      if (state.windowMode === 'widget') return null;
      const dim = WIDGET_FORM_PRESETS[preset] ?? WIDGET_FORM_PRESETS.compact;
      if (state.windowMode === 'normal') {
        state.pinnedBeforeWidget = state.alwaysOnTop;
      }
      state.windowMode = 'widget';
      state.preExpandMode = 'widget';
      state.widgetPreset = dim.id;
      syncLegacyFlags();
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
      if (state.windowMode !== 'widget' && state.preExpandMode !== 'widget') return null;
      state.windowMode = 'normal';
      state.preExpandMode = 'normal';
      syncLegacyFlags();
      return {
        target: { ...state.normalBounds },
        setAlwaysOnTop: state.pinnedBeforeWidget,
      };
    },
    enterMaximized({ settingsOpen = false } = {}) {
      if (state.windowMode === 'maximized') return null;
      if (state.windowMode === 'normal' || state.windowMode === 'widget') {
        state.preExpandMode = state.windowMode;
      } else if (state.windowMode === 'fullscreen') {
        state.alwaysOnTop = state.pinnedBeforeFullscreen;
      }
      state.settingsBeforeFullscreen = Boolean(settingsOpen);
      state.windowMode = 'maximized';
      syncLegacyFlags();
      return { targetMode: 'maximized', alwaysOnTop: state.alwaysOnTop };
    },
    exitMaximized() {
      if (state.windowMode !== 'maximized') return null;
      const restoreMode = state.preExpandMode === 'widget' ? 'widget' : 'normal';
      state.windowMode = restoreMode;
      syncLegacyFlags();
      return {
        targetMode: restoreMode,
        target: restoreMode === 'widget' ? { ...state.widgetBounds } : { ...state.normalBounds },
        alwaysOnTop: state.alwaysOnTop,
      };
    },
    enterFullscreen({ settingsOpen, isShrunkSnug = false } = {}) {
      if (state.windowMode === 'fullscreen') return;
      state.settingsBeforeFullscreen = Boolean(settingsOpen);
      state.pinnedBeforeFullscreen = state.alwaysOnTop;
      if (state.windowMode === 'widget') {
        state.preExpandMode = 'widget';
        state.modeBeforeFullscreen = 'widget';
      } else if (state.windowMode === 'maximized') {
        state.modeBeforeFullscreen = 'maximized';
      } else {
        state.preExpandMode = 'normal';
        state.modeBeforeFullscreen = isShrunkSnug ? 'shrunk-snug' : 'normal';
      }
      state.windowMode = 'fullscreen';
      syncLegacyFlags();
    },
    exitFullscreen() {
      if (state.windowMode !== 'fullscreen') return null;
      const prevMode = state.modeBeforeFullscreen;
      const restoreSettings = state.settingsBeforeFullscreen;
      state.alwaysOnTop = state.pinnedBeforeFullscreen;
      if (prevMode === 'widget') {
        state.windowMode = 'widget';
        state.preExpandMode = 'widget';
        syncLegacyFlags();
        return {
          targetMode: 'widget',
          target: { ...state.widgetBounds },
          restoreSettings,
          restoreAlwaysOnTop: true,
        };
      }
      if (prevMode === 'maximized') {
        state.windowMode = 'maximized';
        syncLegacyFlags();
        return {
          targetMode: 'maximized',
          target: { ...state.normalBounds },
          restoreSettings,
          restoreAlwaysOnTop: state.alwaysOnTop,
        };
      }
      if (prevMode === 'shrunk-snug') {
        state.windowMode = 'normal';
        state.preExpandMode = 'normal';
        syncLegacyFlags();
        return {
          targetMode: 'normal',
          target: { ...state.widgetBounds },
          restoreSettings,
          restoreAlwaysOnTop: state.alwaysOnTop,
        };
      }
      state.windowMode = 'normal';
      state.preExpandMode = 'normal';
      syncLegacyFlags();
      return {
        targetMode: 'normal',
        target: { ...state.normalBounds },
        restoreSettings,
        restoreAlwaysOnTop: state.alwaysOnTop,
      };
    },
    setAlwaysOnTop(flag) {
      state.alwaysOnTop = Boolean(flag);
      if (state.windowMode !== 'fullscreen') {
        state.pinnedBeforeFullscreen = state.alwaysOnTop;
      }
    },
  };
}
