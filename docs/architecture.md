# Architecture Overview

`screen-ink` (ShookShok) follows a layered Clean Architecture split across Rust workspace crates, Svelte 5 UI packages, and a minimal telemetry proxy worker.

## 1. Rust Workspace (`crates/`)

Dependencies point strictly inward (`ink-domain` ← `ink-app` ← adapters / Tauri plugin):

| Crate | Responsibility |
|---|---|
| `ink-domain` | Pure domain rules and state machines: geometry/mixed-DPI coordinates, recognition chain fusion (`recog`), selection, undoable strokes, Lanczos3 resampling, shortcut conflict rules, naming templates, settings schema, package channel classification. Zero OS/Tauri dependencies. |
| `ink-app` | Application use cases (`InkService`) and port traits (`ports.rs`) for capture, magnification, recording, shortcuts, storage, and updates. |
| `ink-store` | Atomic settings persistence, alternating backups, corruption recovery, and portable mode (`Shookshok.portable`) detection. |
| `ink-vision` | Screen edge/flat/ladder preprocessing for smart region detection. |
| `ink-platform-windows` | Windows native adapters: WGC, DXGI/GDI capture, UIA/MSAA accessibility, Magnification API & WGC shader zoom, Media Foundation H.264 recording, `RegisterHotKey`, COM shell reveal, and `minisign`-verified in-app updater (`exe-updater` feature). |
| `ink-platform-macos` | macOS native adapters: ScreenCaptureKit, Accessibility (`AX`), Metal zero-copy magnifier, `NSPanel` overlays, `AVFoundation`, and DR-verified updater. |
| `ink-platform-fake` | Deterministic fake adapters, `recog-replay` / `recog-truth` CLI evaluators, and holdout scene suites (`bench/recog`). |
| `tauri-plugin-screen-ink` | Tauri plugin wiring commands, events, tray icon art, multi-window orchestration (`overlay`, `island`, `pin`, `pinbar`, `timer`, `wizard`, `settings`), opt-out telemetry worker, and update scheduler. |

## 2. App Shell & Frontend (`apps/`, `packages/`)

- **`packages/ink-client`**: Shared `InkClient` contract with Tauri (`tauri.js`) and browser-preview fake (`fake.js`) implementations. UI components never call Tauri `invoke` directly.
- **`packages/ink-ui`**: Svelte 5 + Tailwind v4 design system, screens (`SettingsWindow`, `OnboardingWizard`, `CaptureOverlay`, `DrawOverlay`, `PinView`, `PinToolbarWindow`, `TimerWindow`, `CheatSheet`, `UpdateFloatingWindow`), and i18n bundles compiled from `i18n/areas/*.json`.
- **`apps/screen-ink`**: Standalone Tauri 2 shell (`com.ssamuniverse.shookshok`) embedding `tauri-plugin-screen-ink`.

## 3. Infrastructure & Build Channels

- **`infra/telemetry-worker`**: Stateless Cloudflare Worker proxy that strips client IP/UA/non-whitelisted fields before forwarding daily-ephemeral anonymous counts.
- **Channel isolation**: Store MSIX builds compile with `--features store-build,telemetry` (`store-build` + `exe-updater` fails at compile time via `compile_error!`). Direct Windows builds use `--features exe-updater,telemetry`.
