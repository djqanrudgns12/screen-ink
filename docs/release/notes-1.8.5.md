# 슉쇽(ShookShok) 1.8.5 릴리스 노트

- **작성 기준**: `v1.8.4` (`45a3771`) → `main` (`v1.8.5`, 2026-12-02)
- **상태**: 확대 화면 공유 호환·커서 추적 안정화, 신규 설치 시작 마법사 100% 보장 및 업데이트 오탐 차단, 캡처 고대비 커서·바깥 클릭 단조 확장, 확대 커서 스피너·지연 개선, 텔레메트리·UI 경합 수정을 담은 패치 릴리스. Windows(`release-msix.yml` NSIS·Portable·`minisign` 피드 및 Store MSIX 격리 빌드)와 macOS(`Shookshok Self Sign` 고정 DR `.dmg`·`.app.zip`·`latest-mac.json`) 자산을 `release:verify --draft v1.8.5 --require-mac`로 검증한 뒤 공개한다.
- **관련 문서**: [RELEASE-RULES.md](RELEASE-RULES.md) · [notes-1.8.4.md](notes-1.8.4.md) · [notes-1.8.1.md](notes-1.8.1.md)

---

## 1. 업데이트 알림 요약 (각 40자 안팎)

`scripts/sign-release-feeds.mjs`는 아래 표의 문구를 `latest-win-exe.json`의 `notes`로 넣는다(1~2번 강조, 3~5번 변경).

| 순서 | 상태 | 문구 | 글자 수(공백 포함) |
|---|---|---|---:|
| **노트 1** | 확정 | `확대(Alt+2·⌥2) 화면 공유 호환과 커서 추적을 안정화했어요` | 35자 |
| **노트 2** | 확정 | `처음 설치할 때 시작 마법사가 빠짐없이 열리고 업데이트 오탐을 막았어요` | 40자 |
| **노트 3** | 확정 | `캡처 고대비 십자 커서와 바깥 클릭 범위 확장을 적용했어요` | 33자 |
| **노트 4** | 확정 | `확대 진입 시 커서 스피너와 숨김 섬·HUD 메모리 지연을 줄였어요` | 37자 |
| **노트 5** | 확정 | `업데이트 텔레메트리 채널 기록과 캡처·UI 경합 조건을 바로잡았어요` | 37자 |

---

## 2. 릴리스 노트 (한국어 · GitHub Releases용)

### 바뀐 점 (v1.8.4 → 1.8.5 · 캡처·확대·온보딩 안정화)

- **확대 화면 공유 호환과 커서 추적 안정화 (`Alt+2` / `⌥2`)**: Windows와 macOS에서 화면 공유 호환 모드의 보이는 그대로(WYSIWYG) 동작을 고도화하고(`zoom.shareCompat` 기본값 `true` 전환 및 1회 자동 이관·실시간 전환), macOS 확대·HUD·정지 화면에 동적 공유 보호(`NSWindowSharingReadOnly`)를 적용했습니다. 분수 주사율(fractional refresh)·정지 디바운스·OLS 데드밴드로 커서 추적을 매끄럽게 안정화하고, 판서·주석 레이어의 `cursor:none`을 제거해 하드웨어 SVG 커서를 사용합니다.
- **신규 설치 시작 마법사 100% 보장과 업데이트 오탐 차단**: `onboarding.state`와 2단계 시각 확인(렌더 + 3초 가시 확인), 3회 재시도 상한으로 처음 설치한 사용자가 시작 마법사를 놓치지 않게 했습니다. 반대로 기존 설정·업데이트·Store VFS·정책 억제(`.disable-onboarding`·`HKLM`)·저장소 I/O 잠금 환경에서는 마법사가 오탐으로 다시 열리지 않으며, NSIS 제거 시 AppData 정리 훅과 1.8.x 1회성 안내 섬을 더했습니다.
- **캡처 고대비 십자 커서와 바깥 클릭 단조 확장 (`F1` / `⌥1`)**: 확정된 캡처 영역 바깥이나 주석 레이어에서도 커서가 회색 배경에 묻히지 않도록 25×25 고대비 RGBA 십자 커서를 적용했습니다. 영역 확정 뒤 바깥쪽을 클릭하면 축소 없이 해당 지점까지 자연스럽게 넓혀 주고(`Ctrl+Z` / `⌘Z` 복원 지원), 좀비 드래그·유휴 호버 할당 0건·다중 모니터 해제 경합·저장 팝오버 바깥 클릭·창 포커스 이탈 시 포인터 캡처 해제까지 정리했습니다.
- **확대 커서 스피너 해소와 섬·HUD 지연 단축**: Windows 확대를 DirectComposition 클릭 통과 호스트로 전환해 `Alt+2` 시작 시 커서 스피너를 없애고 GPU 파이프라인을 가볍게 했습니다. 확대 시작 전에 숨김 섬 창을 미리 준비하고 롤백 가드를 두었으며, Windows Island와 Zoom HUD의 WebView2 LOW 메모리 유예 타이머를 30초로 늘려 재진입 지연을 줄였습니다.
- **텔레메트리 채널 분리와 UI·클립피 정비**: `update_action` 이벤트가 공통 앱 채널을 덮어쓰지 않고 `win-nsis` 채널로 정규화되도록 바로잡았습니다. `IslandHost`의 `data-reveal` 래치를 `morphKey` 단위로 묶어 모드 전환 중 깜빡임과 잔존 상태를 없애고, macOS 클립피 경고도 정리했습니다.

### 설치 · 업데이트 채널 안내

- **Windows (Microsoft Store · 1순위)**: Microsoft Store에서 자동 업데이트됩니다(외부 업데이터 통신 0건 · 선택적 익명 통계만 프록시 전송).
- **Windows (직접 설치본 / 포터블)**: `Shookshok_1.8.5_x64-setup.exe` 또는 `Shookshok_1.8.5_x64-portable.zip` (인앱 자동 업데이트 및 `minisign` 서명·SHA-256 무결성 검증 지원).
- **macOS (Apple Silicon)**: `Shookshok_1.8.5_aarch64.dmg` 또는 `Shookshok_1.8.5_aarch64.app.zip` (기존 `Shookshok Self Sign` 사용자는 앱 내 업데이트 시 동일 DR 검증으로 화면 기록·손쉬운 사용 권한이 그대로 유지됩니다).

---

## 3. English Release Notes

### What's Changed (v1.8.4 → 1.8.5)

- **Zoom screen-share WYSIWYG and steadier cursor tracking**: Improved screen-share compatibility on Windows and macOS (`zoom.shareCompat` defaults to `true` with one-time migration and live hot-swap, dynamic `NSWindowSharingReadOnly` isolation on macOS), stabilized cursor tracking with fractional refresh, stop debounce and OLS deadband, and replaced `cursor:none` in drawing and annotation layers with hardware SVG cursors.
- **Reliable first-run wizard and zero false triggers on updates**: Added `onboarding.state`, two-step visual acknowledgment and a 3-attempt cap so first-time users reliably see the setup wizard while existing installs, updates, Store VFS, policy suppression and I/O-locked storage never falsely re-trigger it, along with an NSIS uninstall AppData cleanup hook and a one-time 1.8.x guide island.
- **High-contrast capture crosshair and click-outside expansion**: Applied a crisp 25×25 RGBA crosshair cursor over inactive areas and annotation layers, added monotonic click-outside expansion after region confirmation (with undo support), and hardened multi-monitor release races, zero-allocation idle hover, zombie drag prevention and focus-loss pointer release.
- **Eliminated Alt+2 cursor spinner and reduced island/HUD wake delay**: Switched Windows zoom to a click-through DirectComposition host to eliminate the startup spinner and lighten the GPU pipeline, pre-prepared the hidden island with rollback guards before starting zoom, and extended the WebView2 LOW memory grace timer to 30 seconds for Island and Zoom HUD.
- **Telemetry channel normalization and IslandHost reveal latch**: Kept `update_action` separate from the common app channel with `win-nsis` normalization, latched `IslandHost` `data-reveal` per `morphKey` with clean reset on mode end, and resolved macOS Clippy warnings.

### Install & Update Channels

- **Windows (Microsoft Store · recommended)**: Updates automatically through the Microsoft Store.
- **Windows (direct installer / portable)**: `Shookshok_1.8.5_x64-setup.exe` or `Shookshok_1.8.5_x64-portable.zip` (in-app updates with `minisign` signature and SHA-256 verification).
- **macOS (Apple Silicon)**: `Shookshok_1.8.5_aarch64.dmg` or `Shookshok_1.8.5_aarch64.app.zip` (existing `Shookshok Self Sign` users keep Screen Recording and Accessibility permissions through in-app updates thanks to the same designated requirement).
