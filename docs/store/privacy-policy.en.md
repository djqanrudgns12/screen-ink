# ShookShok Privacy Policy

- **App Name**: ShookShok (Korean: 슉쇽)
- **Package ID**: `com.ssamuniverse.shookshok`
- **Publisher**: 찰떡쌤 (Chaltteok-ssaem; Microsoft Store publisher account)
- **Developers**: 찰떡쌤 · 스파크쌤 (Chaltteok-ssaem & Spark-ssaem)
- **Effective Date**: 2026-12-10
- **Support / Contact**: `https://github.com/djqanrudgns12/screen-ink/issues`

ShookShok is an offline-first desktop screen capture, screen drawing, live magnifier, and screen recording tool built for presenters and teachers. This Privacy Policy explains what personal data ShookShok does not collect, how captures and drawings are processed locally on your device, and how optional update checks and opt-out anonymous feature statistics operate.

---

## 1. Personal Information Collected: None

ShookShok **does not collect, store on external servers, or transmit any personally identifiable information.**

- No user accounts, sign-in, advertisements, or persistent cross-day device identifiers.
- No screenshots, drawn/typed text, window titles, personal file paths, or IP addresses are collected or transmitted.
- **Optional anonymous feature usage statistics (`telemetry.enabled`, opt-out anytime)**: Records anonymous feature counters (tool usage counts, bucketed stroke/duration ranges, app version, OS/architecture, and distribution channel) to improve app quality. You can disable this anytime in **Settings > About > Privacy & network > Manage** and inspect the exact last 20 sent payloads in the same sheet.
- External networking uses a minimal HTTPS client strictly for opt-out anonymous statistics (via our first-party proxy `https://telemetry.ssamuniverse.com/v1/batch`) and optional release metadata checks on direct editions. The embedded WebView remains restricted by a local-only Content Security Policy (`connect-src 'self' ipc: ... ink:`), and WebView2 background networking and proxy auto-detection remain disabled on Windows. As the only exception, on a computer where the developers have placed an admin key file (`admin-stats.json`) in the app's settings folder, a **Settings > Usage stats** screen appears and reads aggregated anonymous counts from the PostHog query API (`https://us.posthog.com`). Ordinary installations have no such file, so this traffic is zero; the lookup sends no user data and only receives aggregate numbers.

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
| **Clipboard Vault snapshots (`clipboard-vault/`)** | Text, link, color, and image snapshots you copy (window titles, file lists, and folders are never stored). Default retention clears non-pinned items on app exit while preserving items across app updates. Excluded app names are stored only in local `settings.json` (`clipboard.excludedApps`) and are never included in telemetry, settings exports, or diagnostic ZIP bundles | `clipboard-vault/` inside the app settings folder | None |
| **Element & sticker preferences** | Recently used and favorite element IDs only (search queries are never saved or sent) | Local WebView storage (`localStorage`, on-device only) | None |

- **Screen Recording and Accessibility permissions (macOS)** and **Windows capture APIs (Windows.Graphics.Capture / Magnification API)** are used strictly to capture the screen, detect UI element bounds, magnify the screen, and record video on your device.

---

## 3. Diagnostic Logs and Zero Window-Title Policy

To help troubleshoot issues, ShookShok writes a local diagnostic log file (`Shookshok.log`, capped at 2 MB with 1 rotated backup) on your device.

- **What is never logged**: **Window titles of other apps, on-screen text or document contents, personal file names, and your system font list** are never written to log files.
- **What is logged**: Non-identifying technical diagnostics such as launch status, mode transitions, error codes, performance timings, and monitor dimensions/DPI scales.
- **Diagnostic bundle**: Clicking `Bundle diagnostic logs` in Settings > General saves a local ZIP archive to your Downloads folder for your own review; it is never uploaded automatically.

---

## 4. Network Requests (Update Checks & Opt-Out Anonymous Feature Statistics)

All core features work offline. The only outbound HTTPS requests ShookShok can perform are **release update checks** and **opt-out anonymous feature statistics**:

1. **Update checks**
   - **Microsoft Store edition (`MsixStore`)**: Updates are managed solely by **Microsoft Store**. External updater code is excluded at compile time from Store builds, so the app initiates zero external update requests.
   - **Direct-distribution editions (Windows NSIS / Portable, and macOS)**: Only when **Settings > General > Updates > Check for updates automatically** (`update.auto`, enabled by default) is turned on does the app check public static release metadata on launch and about every 15 minutes, and download signature-verified release assets when the user confirms an update:
     - Windows direct editions (NSIS / Portable): `https://github.com/djqanrudgns12/screen-ink/releases/latest/download/latest-win-exe.json` (verified with embedded minisign public keys + SHA-256)
     - macOS: `https://github.com/djqanrudgns12/screen-ink/releases/latest/download/latest-mac.json` (`/usr/bin/curl` + codesign DR verification)
     - No user ID, device ID, or usage data is sent with update checks. With automatic checks off and no manual `Check now` click, background updater traffic stays at zero.
2. **Anonymous feature usage statistics (all editions, opt-out anytime)**
   - **What is sent**: Strictly non-identifying usage events (event name, tool or element pack category `pack_kind`, mode, bucketed counts/durations, app version, OS/arch, and distribution channel `win-store` / `win-nsis` / `win-portable` / `mac-app`). Element search queries and individual element IDs are never sent.
   - App versions with daily summaries report once per day of use and once per day the app runs, including when it stays open overnight. Each summary includes the gap since the previous such day (capped at 91), the number of such days in the last 28 days, and the length of the recorded history. Usage also includes days used in the last 7 days, an installation-age range, and whether the app was used exactly 1, 2, 3, 7, 14, 30, 60, or 90 days after installation. The first report indicates a new installation, upgrade, or collection restart. The list of dates stays on the device. The identifier changes daily at midnight in Korea. Turning collection off erases the local statistics history.
   - After delivery problems the app also reports ranges for dropped event counts by category and days until delivery resumed.
   - **Daily ephemeral ID (no cross-day tracking)**: Uses a random ID rotated daily at midnight KST without a persistent device ID. Screenshots, text content, window titles, file names, and IP addresses are never sent or stored.
   - **First-party IP-stripping proxy**: Events are posted to `https://telemetry.ssamuniverse.com/v1/batch` (Cloudflare Worker), which overwrites client IP (`$ip: '0.0.0.0'`), sets `$geoip_disable: true` and `$process_person_profile: false`, and strips any non-whitelisted properties before forwarding strictly anonymous counts to PostHog.
   - **How to disable & inspect**: Turning off **Settings > About > Privacy & network > Manage** (`telemetry.enabled`) immediately purges any queued local events and reduces telemetry network requests to zero. You can inspect the exact last 20 transmitted payloads anytime in the same sheet.

---

## 5. User Control and Deletion

You have full control over all locally stored data:

- **Captures and recordings**: Delete output files directly from your save folder at any time.
- **Region history and settings**: Clear capture history in Settings > Capture & Record, reset all settings in Settings > General, or delete the settings folder.
- **Clipboard Vault**: Delete individual items, click `Clear all`, adjust retention, or turn off background capture anytime in Settings > Clipboard Vault.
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
- Settings schema (`update.auto`, `telemetry.enabled`, `capture.historyMax`, `record.mic`, `annotate.font`): `crates/ink-domain/src/settings.rs`
- Anonymous feature telemetry client queue, daily KST ID, and IP-stripping proxy: `crates/tauri-plugin-screen-ink/src/telemetry/`, `infra/telemetry-worker/`
- Update scheduler & zero-network guard when `update.auto` is disabled: `crates/tauri-plugin-screen-ink/src/update.rs`, `crates/tauri-plugin-screen-ink/src/update/windows.rs`
- Windows & macOS updaters (`latest-win-exe.json`/`latest-mac.json`, compile-time `MsixStore` isolation): `crates/ink-platform-windows/src/updater/`, `crates/ink-platform-macos/src/updater.rs`
- Local, portable, and MSIX storage path resolution: `crates/ink-store/src/lib.rs`, `crates/ink-domain/src/package.rs`
- Telemetry allowlist, IP/PII stripping & zero window-title log verification: `infra/telemetry-worker/test/worker.test.mjs`, `crates/tauri-plugin-screen-ink/src/lib.rs`
