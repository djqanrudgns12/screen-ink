// @screen-ink/ui 공개 출구 — 디자인 토큰·아이콘·부품 15종·화면 7종·순수 모델

// 아이콘
export { ICONS, ICON_NAMES } from './icons/icons.js';
export { default as Icon } from './icons/Icon.svelte';
export { default as AppIcon } from './icons/AppIcon.svelte';

// 부품
export { default as TrayPopover } from './components/TrayPopover.svelte';
export { default as MenuRow } from './components/MenuRow.svelte';
export { default as SectionLabel } from './components/SectionLabel.svelte';
export { default as Group } from './components/Group.svelte';
export { default as Row } from './components/Row.svelte';
export { default as Keycap } from './components/Keycap.svelte';
export { default as Switch } from './components/Switch.svelte';
export { default as Segmented } from './components/Segmented.svelte';
export { default as NumberStepper } from './components/NumberStepper.svelte';
export { default as Banner } from './components/Banner.svelte';
export { default as Sheet } from './components/Sheet.svelte';
export { default as Island } from './components/Island.svelte';
export { default as SelectionFrame } from './components/SelectionFrame.svelte';
export { default as Magnifier } from './components/Magnifier.svelte';
export { default as MiniMap } from './components/MiniMap.svelte';
export { default as PinFrame } from './components/PinFrame.svelte';
export { default as CaptureToast } from './components/CaptureToast.svelte';
export { default as BoardPickerPanel } from './components/BoardPickerPanel.svelte';
export { default as MakerCredit } from './components/MakerCredit.svelte';

// 화면
export { default as TrayPopoverScreen } from './screens/TrayPopoverScreen.svelte';
export { default as SettingsWindow } from './screens/SettingsWindow.svelte';
export { default as RecordFrame } from './screens/RecordFrame.svelte';
export { default as ShortcutsPage } from './screens/ShortcutsPage.svelte';
export { default as CapturePage } from './screens/CapturePage.svelte';
export { default as RecordingPage } from './screens/RecordingPage.svelte';
export { default as DrawBoardPage } from './screens/DrawBoardPage.svelte';
export { default as ZoomPage } from './screens/ZoomPage.svelte';
export { default as PinPage } from './screens/PinPage.svelte';
export { default as ClipboardPage } from './screens/ClipboardPage.svelte';
export { default as ClipboardVaultWindow } from './screens/ClipboardVaultWindow.svelte';
export { default as TimerPage } from './screens/TimerPage.svelte';
export { default as StoragePage } from './screens/StoragePage.svelte';
export { default as GeneralPage } from './screens/GeneralPage.svelte';
export { default as AboutPage } from './screens/AboutPage.svelte';
export { default as FirstRunSheet } from './screens/FirstRunSheet.svelte';
export { default as OnboardingWizard } from './screens/OnboardingWizard.svelte';
export { default as CheatSheet } from './screens/CheatSheet.svelte';
export { default as IslandHost } from './screens/IslandHost.svelte';
export { default as CaptureToastHost } from './screens/CaptureToastHost.svelte';
export { default as CaptureOverlay } from './screens/CaptureOverlay.svelte';
export { default as DrawOverlay } from './screens/DrawOverlay.svelte';
export { default as PinView } from './screens/PinView.svelte';
export { default as PinToolbarWindow } from './screens/PinToolbarWindow.svelte';
export { default as PinResizeHandles } from './components/PinResizeHandles.svelte';
export { collectSelfLayoutBoxes, attachSelfLayoutReporter, layoutSignature } from './models/selfLayoutReporter.js';
export { default as ZoomHud } from './screens/ZoomHud.svelte';
export { default as UpdateFloatingWindow } from './screens/UpdateFloatingWindow.svelte';
export { default as TimerWindow } from './screens/TimerWindow.svelte';
export {
  formatBytes,
  formatEta,
  formatReleaseDate,
  formatSpeed,
  normalizeReleaseNotes,
  normalizeUpdateState,
  resolveChannelProfile,
  resolveStepStates,
  shouldAutoSwitchToStatus,
} from './models/updatePopup.js';

// 순수 모델
export { eventToCombo, isEscapeOnly, isClearOnly } from './models/keyCombo.js';
export {
  ISLAND_DURATIONS,
  HINT_MAX_AUTO_SHOW,
  ISLAND_SPRING,
  createIslandState,
  getAutoDismissMs,
  pushIsland,
  dismissIsland,
  clearModeIsland,
  setIslandHover,
  setHelpOpen,
  shouldShowHintLine,
  localizeCapturePathSegment,
  formatCapturePath,
  buildCaptureIslandPatch,
  applyCaptureView,
} from './models/islandQueue.js';
export {
  MAGNIFIER_LENS,
  findMonitorForOverlay,
  clientToPhysicalPixel,
  clientToPhysical,
  physicalToClient,
  isPhysicalPointInMonitor,
  isPhysicalRectOverlappingMonitor,
  physicalRectToClient,
  resolveMonitorHighlight,
  resolveCaptureFrame,
  formatRectSize,
  clipGuideToMonitor,
  resolveMonitorGuides,
  toCapturePointerInput,
  toCaptureWheelInput,
  createWheelAccumulator,
  shouldPreventCaptureKey,
  toCaptureKeyInput,
  clientToImagePixel,
  computeSampleRect,
  buildMagnifierPatch,
  computeMagnifierPosition,
  clampByte,
  formatHex,
  formatRgb,
  formatColor,
  toggleColorFormat,
  resolveCustomSelectionKey,
  computeFixedCaptureRect,
  computeCustomBadgePosition,
} from './models/captureOverlay.js';
export { resolveTheme, applyTheme, watchSystemTheme, resolveTextScale, applyTextScale } from './models/theme.js';
export { computePopoverFit } from './models/popoverFit.js';
export {
  DEFAULT_FILENAME_PREFIX,
  DEFAULT_FILENAME_TEMPLATE,
  FILENAME_PRESETS,
  validateFilenamePrefix,
  parseFilenameTemplate,
  buildFilenameTemplate,
  validateFilenameTemplate,
  renderFilenamePreview,
  shortenPath,
} from './models/template.js';
export {
  SETTING_LABELS,
  formatSettingValue,
  describeSettingChange,
  formatShapeOnHoldSub,
  formatLocationSub,
  formatFirstRunConflict,
  parseFixedSizeInput,
} from './models/settingsMeta.js';
export {
  subjectParticle,
  formatComboReadable,
  formatConflictBanner,
  getShortcutRowDisplay,
} from './models/shortcutDisplay.js';
export { buildCheatSheetColumns } from './models/cheatSheet.js';
export { fireAndLog, formatErrorMessage, logUiError, safeCall } from './models/safeCall.js';

// 판서 엔진(순수 JS — A §2, 4.1)
export {
  INK_SCHEMA_VERSION,
  MAX_UNDO,
  INK_COLORS,
  INK_COLOR_CODES,
  INK_NOTICES,
  MARKER_OPACITY,
  InkEngine,
  createInkEngine,
  createInkDocument,
  documentOptionsFromSession,
  applyCommand,
  invertCommand,
  rescaleDocument,
  itemCount,
} from './ink/inkEngine.js';
export {
  ZOOM_STEPS,
  START_ZOOM_CHOICES,
  IDENTITY_VIEW,
  docToView,
  viewToDoc,
  docToCanvasPx,
  docRectToView,
  docSizeOf,
  physToDoc,
  docToPhys,
  docRectToPhys,
  clampView,
  zoomAt,
  nextZoomStep,
  panBy,
  centerOn,
  edgePushDelta,
  screenWidthToDoc,
  visibleDocFraction,
} from './ink/coords.js';
export { DRAW_KEY_IDS, LATER_DRAW_KEYS, buildDrawKeymap, matchDrawKey, normalizeCombo } from './ink/drawKeys.js';

// 판서 렌더러(4.2) — DrawCanvas + 2D 그리기 순수 함수 + M5 펜 지연 계측
export { default as DrawCanvas } from './components/DrawCanvas.svelte';
export { SUGGEST_TIMEOUT_MS, DEFAULT_MOSAIC_BLOCK } from './ink/inkEngine.js';
export {
  BOARD_COLORS,
  resolveInkColor,
  drawBackground,
  drawItem,
  renderItems,
  bakeItem,
  renderActive,
  renderDocument,
  createCanvasTextMeasurer,
} from './ink/canvasRender.js';
export { createPenLatencyMeter, summarizeLatency } from './ink/penMetrics.js';
export { CAPTURE_WHEEL_DIRECTION, createWheelStepper } from './ink/wheelStepper.js';
export {
  ZOOM_CURSOR_STYLES,
  DEFAULT_ZOOM_CURSOR_STYLE,
  BRACKETS_SIZE,
  RING_SIZE,
  PULSE_SIZE,
  HALO_SIZE,
  MINIMAP_MARGIN,
  isLiveZoomMode,
  normalizeCursorStyle,
  applyZoomEvent,
  cursorAnchor,
  cursorBadgeFlip,
  haloBox,
  shouldTriggerZoomPulse,
  showMinimap,
} from './models/zoomHud.js';
export {
  DRAW_PALETTE_EXPAND_MS,
  DRAW_IDLE_DIM_MS,
  DRAW_IDLE_OPACITY,
  ISLAND_AVOID_MARGIN_PX,
  DRAW_MINIMAP_MARGIN_PX,
  DRAW_PEN_SWATCHES,
  BOARD_EXTRA_SWATCHES,
  BOARD_PEN_SWATCHES,
  isDrawIslandVariant,
  getDrawPaletteSwatches,
  shouldExpandDrawPalette,
  resolveDrawIdleDim,
  shouldAvoidIsland,
  estimateTopIslandRect,
  formatBoardIslandMeta,
  formatBoardIslandText,
  computeCursorRing,
  sessionCursorToCss,
  normalizeMinimapViewport,
  drawMinimapState,
  buildBoardPreviewSamples,
} from './models/drawUi.js';

// 다국어(R2-I18N): 지금 언어·OS의 글 t(), 상태에서 맞추기 syncLang, 지연 로드 ensureLangLoaded
export { ensureLangLoaded, locale, preloadI18n, setLang, setOs, syncLang, t, translate } from './i18n/index.svelte.js';

// 2차(R2): 색·굵기 패널·팔레트·굵기 모델, 사용 설명서·첫 실행·설정 찾기·트레이 모델(판서·바깥에서 같이 쓴다)
export { default as ColorWidthPanel } from './components/ColorWidthPanel.svelte';
export { default as HelpPage } from './screens/HelpPage.svelte';
export * as palette from './models/palette.js';
export * as inkSize from './models/inkSize.js';
export * as onboarding from './models/onboarding.js';
export * as settingsSearch from './models/settingsSearch.js';
export * as vault from './models/vault.js';
export * as trayMenu from './models/trayMenu.js';
export {
  TOAST_DURATION_MS,
  TOAST_MORPH_MS,
  TOAST_LEAVE_GRACE_MS,
  TOAST_EXIT_MS,
  TOAST_PAD,
  resolveToastDurationMs,
  computeResumeMs,
  buildCaptureToastView,
} from './models/captureToast.js';
export * as timerEngine from './models/timer/engine.js';
export * as timerAlarmPlan from './models/timer/alarmPlan.js';
export * as timerSoundLibrary from './models/timer/soundLibrary.js';
export * as timerAudioScheduler from './models/timer/audioScheduler.js';
export * as timerGeometry from './models/timer/geometry.js';
export * as timerFlipQueue from './models/timer/flipQueue.js';
export * as timerDisplayPreferences from './models/timer/timerDisplayPreferences.js';
export * as timerFontMetrics from './models/timer/fontMetrics.js';
export * as timerSmartLayout from './models/timer/smartLayout.js';
export * as timerWindowBounds from './models/timer/windowBounds.js';
