# ShookShok Privacy Policy

- **App Name**: ShookShok (Korean: 슉쇽)
- **Package ID**: `com.ssamuniverse.shookshok`
- **Publisher**: 찰떡쌤 (ChaltteokSsam)
- **Effective Date**: 2026-11-29
- **Support / Contact**: `https://github.com/djqanrudgns12/screen-ink/issues`

ShookShok is an offline-first desktop screen capture, screen drawing, live magnifier, and screen recording tool built for presenters and teachers. This Privacy Policy explains what information ShookShok does not collect, how data is processed locally on your device, and what limited network request occurs only when update checks are enabled.

---

## 1. Personal Information Collected: None

ShookShok **does not collect, store on external servers, or transmit any personal information.**

- No user accounts, sign-in, or authentication.
- No advertisements, telemetry, usage analytics SDKs, or automatic crash reporting.
- The application binary contains no runtime HTTP client crates (`reqwest`, `ureq`, `hyper`, `tauri-plugin-http`, etc.).
- The embedded WebView is restricted by a local-only Content Security Policy (`connect-src 'self' ipc: ... ink:`). On Windows, WebView2 runs with background networking, component updates, proxy auto-detection, and external host resolution disabled.

---

## 2. Data Processed and Stored Only on Your Computer

All screen capture, annotation, drawing, magnification, and recording features run locally on your computer. Captured images, drawings, and videos never leave your device unless you manually share them.

| Category | What Is Processed / Stored | Where It Is Stored | External Transmission |
|---|---|---|---|
| **Captures, drawings, recordings, shortcut PDFs** | PNG images, MP4 screen recordings, shortcut reference PDFs | System clipboard or a local folder you choose (default: `Pictures\Shookshok` / `~/Pictures/Shookshok`) | None |
| **App settings & capture region history** | Shortcuts, display/drawing/general preferences (`settings.json`), and recent capture bounds (`capture.history` — rectangles only; no images or window titles) | Standard Windows: `%APPDATA%\Shookshok` / Portable: `data\` next to the executable / MSIX: Windows package virtualized path / macOS: Application Support | None |
| **UI element & window bounds detection** | Screen coordinates and control types under the cursor (UI Automation / MSAA on Windows; Accessibility on macOS) | Processed transiently in memory only (never written to disk or logs) | None |
| **Microphone audio (optional, off by default)** | Microphone input only when explicitly enabled by the user (`record.mic`) during screen recording | Muxed locally into your MP4 recording file | None |
| **Excluded apps list** | Executable or app names you choose to exclude (`capture.excluded`) | Local `settings.json` | None |

- **Screen Recording and Accessibility permissions (macOS)** and **Windows capture APIs (Windows.Graphics.Capture / Magnification API)** are used strictly to capture the screen, detect UI element bounds, magnify the screen, and record video on your device.

---

## 3. Diagnostic Logs and Zero Window-Title Policy

To help troubleshoot issues, ShookShok writes a local diagnostic log file (`Shookshok.log`, capped at 2 MB with 1 rotated backup) on your device.

- **What is never logged**: **Window titles of other apps, on-screen text or document contents, personal file names, and your system font list** are never written to log files.
- **What is logged**: Non-identifying technical diagnostics such as launch status, mode transitions, error codes, performance timings, and monitor dimensions/DPI scales.
- **Diagnostic bundle**: Clicking `Bundle diagnostic logs` in Settings > General saves a local ZIP archive to your Downloads folder for your own review; it is never uploaded automatically.

---

## 4. Network Requests (Optional Update Checks Only)

All core features work completely offline. The **only external network request** ShookShok can make is checking for a newer app release, depending on the distribution channel:

1. **Microsoft Store edition (Store MSIX, `MsixStore`)**
   - Updates are managed entirely by **Microsoft Store**.
   - External updater code is excluded at compile time from Store builds, so the app initiates zero external update requests.
2. **Direct-distribution editions (Windows NSIS / Portable, and macOS)**
   - Only when **Settings > General > Updates > Check for updates automatically** (`update.auto`, enabled by default) is turned on, the app automatically checks public static release metadata on launch and about every hour, and downloads signature-verified release assets when the user confirms an update:
     - Windows direct editions (NSIS / Portable): `https://github.com/djqanrudgns12/screen-ink/releases/latest/download/latest-win-exe.json` (verified with embedded minisign public keys + SHA-256)
     - macOS: `https://github.com/djqanrudgns12/screen-ink/releases/latest/download/latest-mac.json` (`/usr/bin/curl` + codesign DR verification)
   - No user ID, device ID, or usage data is sent with this request. Standard HTTPS server access logs (such as IP address and request timestamp) are governed by the hosting provider's privacy policy (e.g., GitHub).
   - **How to disable**: Automatically checks on launch and about every hour. Clicking `Check now` connects once even when off; otherwise, all automatic outbound update requests stay at zero.

---

## 5. User Control and Deletion

You have full control over all locally stored data:

- **Captures and recordings**: Delete output files directly from your save folder at any time.
- **Region history and settings**: Clear capture history in Settings > Capture & Record, reset all settings in Settings > General, or delete the settings folder.
- **Diagnostic logs**: Open the log folder from Settings > General and delete `Shookshok.log`.
- **Uninstalling**: Uninstalling the Microsoft Store (MSIX) edition removes its package-virtualized settings and cache. Deleting the portable folder removes portable data completely.

---

## 6. Children's Privacy and Policy Updates

- ShookShok does not collect personal information from users of any age.
- If we update this Privacy Policy due to regulatory, Store policy, or feature changes, we will update this document and its effective date.

---

## 7. Contact

For questions regarding this Privacy Policy or data handling in ShookShok, please open an issue in the public repository:

- **GitHub Issues**: `https://github.com/djqanrudgns12/screen-ink/issues`

---

## Source Evidence (Code & Configuration References)

This policy directly reflects the current codebase and verification records:

- WebView CSP & app identifier: `apps/screen-ink/src-tauri/tauri.conf.json`
- Windows WebView2 background networking & proxy suppression flags: `crates/tauri-plugin-screen-ink/src/lib.rs`
- Local log rotation (`Shookshok.log`, 2 MB, `KeepOne`): `apps/screen-ink/src-tauri/src/lib.rs`
- Settings schema (`update.auto`, `capture.historyMax`, `record.mic`, `annotate.font`): `crates/ink-domain/src/settings.rs`
- Update scheduler & zero-network guard when `update.auto` is disabled: `crates/tauri-plugin-screen-ink/src/update.rs`, `crates/tauri-plugin-screen-ink/src/update/windows.rs`
- Windows & macOS updaters (`latest-win-exe.json`/`latest-mac.json`, compile-time `MsixStore` isolation): `crates/ink-platform-windows/src/updater/`, `crates/ink-platform-macos/src/updater.rs`
- Local, portable, and MSIX storage path resolution: `crates/ink-store/src/lib.rs`, `crates/ink-domain/src/package.rs`
- Zero-network (`R-NET-2` / W14 measurement) & zero window-title (`R-LOG-1` canary test) verification: `docs/release/checklist-2.md`
