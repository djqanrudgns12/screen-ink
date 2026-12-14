//! screen-ink 유스케이스 층(03 §3). 운영체제·Tauri는 포트(trait)로만 만난다.
//! UI의 `InkClient` 명령 하나 = `InkService` 메서드 하나.

pub mod capture;
mod capture_extra;
pub use capture_extra::{
    ScrollFrameOutcome, ScrollStitcher, MAX_SCROLL_HEIGHT, MAX_SCROLL_PIXELS, MAX_SCROLL_SKIPS, MAX_SCROLL_STEPS, MIN_SCROLL_H_PT, MIN_SCROLL_W_PT,
    SCROLL_CURSOR_SLOP, SCROLL_SETTLE_MS,
};
pub mod case;
pub mod draw;
pub mod live_zoom;
pub mod lock_guard;
pub(crate) mod mode_coordinator;
pub mod package;
pub mod pending;
pub mod ports;
pub mod presentation;
mod quick;
mod recent;
pub mod record;
pub use record::DeferredRecordEffects;
pub mod runtime_sync;
pub mod service;
pub mod shutdown;
pub mod state;
pub mod topmost;
pub mod update;
pub mod vision;
mod window_capture;

pub use pending::{PendingOp, Resolve};
pub use ports::{BorderStyle, PinError, WindowPinner};
pub use ports::{
    AutostartControl, Clipboard, ClipboardPinRead, Clock, ElementSource, FileSink, Frame, HotkeyError, HotkeyRegistry, LoadOutcome, Loaded, MonitorProbe, NoPins, NoVision, NoopAutostart, NoopUpdater,
    Notifier, OverlayHost, PackageRuntime, PinHost, PinOpenKind, PinOpenSpec, PinReadTicket, Ports, PersistHook, ReadyUpdate, SaveRequest, SavedFile, ScreenSource, SettingsStore, StoreAck, StoreError, StoreLocation, SystemEvent, STORE_NOTICE_READ_IO,
    SystemProbe, UnpackagedRuntime, Updater, VisionSource, WindowCatalog, NO_ACCESSIBILITY_PERMISSION, NO_SCREEN_PERMISSION,
};
pub use ports::{EnvRefresh, EnvRefresher, EnvSnapshot, NoEnvRefresher};
pub use ports::{MicAccess, NoRecorder, RecStartOpts, RecStats, Recorder, WindowShot, REC_ENCODER_FAILED, REC_MEDIA_FEATURE_PACK_MISSING, REC_UNSUPPORTED, REC_WINDOW_CLOSED, WINDOW_PROTECTED};
pub use quick::Delay;
pub use recent::RecentThumbStore;
pub use capture::{CaptureInput, ImageSaveTicket, PendingSaveAs, PinTextUpdate, SaveSeqSpec, SaveTicketKind};
pub use draw::{
    prepare_draw_export, DrawCaptureKind, DrawCaptureReply, DrawCaptureReplyHeader, DrawCaptureRequest, DrawExportMeta, DrawExportReservation, DrawExportTicket,
    DrawExported, DrawFinish, DrawFinishAction, DrawIslandPatch, DrawRestoreResult, DrawSaveAsRequest, DrawSaveTarget, ExportAction, KeptInk, KeptPayload, PenSample,
    PreparedDrawExport, RESULT_ISLAND_TO_DRAW,
};
pub use ink_domain::mode::DrawKind;
pub use vision::VisionEngine;
pub use package::{AutostartSync, PendingUpdateRecord, UpdateRecord, UpdateRecordStep};
pub use service::{
    ApplyImportStep, HotkeyOutcome, ImportPreview, InkService, OnboardingReason, PendingApplyImport, PendingResetAll, PendingResetShortcutGroup, PendingSetShortcut, PendingSettingUpdate,
    PendingUndo, ResetAllStep, ResetShortcutGroupStep, ScreenScrollPort, SetShortcutStep, SettingUpdateStep, StartupContext, StartupWizardDecision, StartupWizardTrigger, UndoStep, WindowLayoutSave,
    WizardAttemptResult, ACTION_FKEY_OPEN_LOGI, ACTION_FKEY_OPEN_SETTINGS, ACTION_FKEY_RESET, ACTION_FKEY_VERIFY, ACTION_PERM_AX, ACTION_PERM_MIC, ACTION_PERM_REFRESH, ACTION_PERM_SCREEN,
    ACTION_DEFAULTS_NOTICE_KEEP, ACTION_DEFAULTS_NOTICE_SWITCH, ACTION_SETTINGS_OPEN_SHORTCUTS, ACTION_WINDOW_NOTICE_KEEP, ACTION_WINDOW_NOTICE_SWITCH, DEFAULTS_NOTICE_ISLAND_MS, DELAY_CANCEL_SLOT, MAX_WIZARD_ATTEMPTS, PAUSE_SLOT, WINDOW_KEY_NOTICE_ISLAND_MS,
};
pub use state::{
    CaptureToastEvent, CaptureToastKind, CaptureToastSource, CaptureView, ConflictSummary, DrawSession, DrawViewTransform, InkState, IslandButton, IslandEvent, IslandHint, IslandKind,
    IslandStage, KeptCompat, KeyboardState, DefaultsNoticeChange, DefaultsNoticeView, OverlayMonitor, OverlaySession, PreviewResult, RowStatus, SetShortcutResult, ShortcutRow, UpdateResult, WindowKeyNoticeView,
};
pub use live_zoom::{ZoomHandoff, ZoomInput};
pub use ports::{
    after_ms_bucket, duration_bucket_secs, scale_bucket, strokes_bucket, Magnifier, MagnifierFrame, NoMagnifier, NoopTelemetry, PauseOutcome, TelemetryEvent, TelemetrySink,
    ZoomInputGate, ZOOM_HIDE_PENDING, ZOOM_UNSUPPORTED,
};
pub use state::{LiveZoomState, MicStatus};
