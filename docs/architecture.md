# Architecture Overview

`screen-ink` (ShookShok) follows a layered Clean Architecture split across Rust workspace crates, Svelte 5 UI packages, and a minimal telemetry proxy worker.

## 1. Rust Workspace (`crates/`)

Dependencies point strictly inward (`ink-domain` ← `ink-app` ← adapters / Tauri plugin):

| Crate | Entry Path | Responsibility |
|---|---|---|
| `ink-domain` | `crates/ink-domain/src/lib.rs` | Pure domain rules: mixed-DPI geometry, recognition fusion (`recog.rs`), single-pass crop & separable Lanczos3 resampling (`image.rs`, `resample.rs`), shortcut/naming/settings schemas, package channel classification. Zero OS/Tauri dependencies. |
| `ink-app` | `crates/ink-app/src/service.rs` | Application use cases (`InkService`) and port traits (`ports.rs`) for capture, magnification, recording, shortcuts, storage, and updates. |
| `ink-store` | `crates/ink-store/src/lib.rs` | Shared `write_bytes_atomic` persistence, alternating backups, corruption recovery, and portable mode (`Shookshok.portable`) detection. |
| `ink-vision` | `crates/ink-vision/src/lib.rs` | Cancelable screen edge/flat/ladder preprocessing (`AtomicBool`), cached shared luma buffers, and 0-alloc `xycut` region detection (`recog-replay` 96.9% Top-1). |
| `ink-platform-windows` | `crates/ink-platform-windows/src/lib.rs` | Windows native adapters: WGC, DXGI/GDI capture, UIA/MSAA accessibility, Magnification API & WGC shader zoom, Media Foundation H.264 recording, `RegisterHotKey`, shell reveal, and `minisign` updater (`exe-updater`). |
| `ink-platform-macos` | `crates/ink-platform-macos/src/lib.rs` | macOS native adapters: lock-free ScreenCaptureKit snapshot, Accessibility (`AX`), Metal zero-copy magnifier, `NSPanel` overlays, `AVFoundation`, and DR-verified updater. |
| `ink-platform-fake` | `crates/ink-platform-fake/src/lib.rs` | Deterministic fake adapters, `recog-replay` / `recog-truth` CLI evaluators, and holdout scene suites (`bench/recog`). |
| `tauri-plugin-screen-ink` | `crates/tauri-plugin-screen-ink/src/lib.rs` | Tauri plugin wiring commands, async `tokio::time::sleep` timers, `spawn_blocking` I/O/dialog offload, multi-window orchestration (`overlay`, `island`, `pin`, `pinbar`, `timer`, `wizard`, `settings`), idle-suspending telemetry worker, and update scheduler. |

## 2. App Shell & Frontend (`apps/`, `packages/`)

- **`packages/ink-client/src/`**: Shared `InkClient` contract with Tauri (`tauri.js`) and dynamically imported browser-preview fake (`fake.js`), gated by runtime environment so release WebViews load zero mock data.
- **`packages/ink-ui/src/lib/`**: Svelte 5 + custom CSS tokens/`preflight.css` UI split by Tauri window (`SettingsWindow`, `OnboardingWizard`, `CaptureOverlay`, `DrawOverlay`, `PinView`, `PinToolbarWindow`, `TimerWindow`, `CheatSheet`, `UpdateFloatingWindow`) with lazy-loaded PDF export (`pdf-lib`/`fontkit`) and i18n bundles compiled from `i18n/areas/*.json`.
- **`apps/screen-ink/`**: Standalone Tauri 2 shell (`com.ssamuniverse.shookshok`) embedding `tauri-plugin-screen-ink`.

## 3. Infrastructure & Build Channels

- **`infra/telemetry-worker/`**: Stateless Cloudflare Worker proxy (`src/index.mjs`, `[env.staging]`, `waf-rules.json`, `scripts/verify-staging.mjs`) enforcing early token checks, exact `application/json` validation, bounded stream cancellation, strict ISO-8601/ephemeral ID checks, and server-side privacy overrides (`$ip: '0.0.0.0'`, `$geoip_disable: true`, `$process_person_profile: false`) with an 8.5s upstream timeout.
- **Channel isolation**: Store MSIX builds compile with `--features store-build,telemetry` (`CARGO_TARGET_DIR=target-store`, enforced automatically by `scripts/tauri.mjs` & `scripts/package-msix.ps1`). Direct Windows builds use `--features exe-updater,telemetry`.
