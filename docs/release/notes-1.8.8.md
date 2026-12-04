# 슉쇽(ShookShok) 1.8.8 릴리스 노트

- **작성 기준**: `v1.8.7` → `main` (`v1.8.8`, 2026-12-04)
- **상태**: 첫 실행 마법사·설정 창 멈춤 수정, Store판 바탕화면 바로가기, 설정 저장 안정화, 영역 캡처 확정·판서·핀 크기 조절 개선, 맥 화면 확대 정리, Windows 제거 정리를 담은 패치 릴리스. Windows(`release-msix.yml` NSIS·Portable·`minisign` 피드 및 Store MSIX 격리 빌드)와 macOS(로컬 고정 자체 서명) 자산을 함께 낸다. macOS는 1.8.6에서 바로 1.8.8로 올라간다(1.8.7은 Windows 전용 핫픽스).
- **관련 문서**: [RELEASE-RULES.md](RELEASE-RULES.md) · [notes-1.8.7.md](notes-1.8.7.md) · [notes-1.8.6.md](notes-1.8.6.md)

---

## 1. 업데이트 알림 요약 (각 40자 안팎)

`scripts/sign-release-feeds.mjs`는 아래 표의 문구를 `latest-win-exe.json`의 `notes`로 넣는다(1~2번 강조, 3~5번 변경).

| 순서 | 상태 | 문구 | 글자 수(공백 포함) |
|---|---|---|---:|
| **노트 1** | 확정 | `첫 실행 마법사와 설정 창이 응답 없음으로 멈추던 문제를 고쳤어요` | 36자 |
| **노트 2** | 확정 | `설정 파일이 깨져도 정상 백업에서 되살려 설정을 지켜요` | 30자 |
| **노트 3** | 확정 | `큰 화면에서 영역을 확정한 직후의 반응이 빨라졌어요` | 28자 |
| **노트 4** | 확정 | `판서 중 도구·쪽을 바꿔도 긋던 획과 실행 취소가 정확해요` | 32자 |
| **노트 5** | 확정 | `핀 크기 조절이 마우스를 더 부드럽게 따라와요` | 25자 |

---

## 2. 릴리스 노트 (한국어 · GitHub Releases용)

### 바뀐 점 (v1.8.7 → 1.8.8)

- **첫 실행 마법사·설정 창 멈춤 수정**: 권한·마이크·실행 중인 앱을 확인하는 동안 화면이 '응답 없음'으로 멈추던 문제를 고쳤습니다(특히 Microsoft Store판 첫 실행). 이런 확인은 이제 따로 돌고, 화면은 이미 아는 값으로 바로 그립니다.
- **설정 저장 안정화**: 설정 저장을 한곳에서 차례대로 처리합니다. 설정 파일 일부가 깨지면 정상 백업에서 되살리고, 다른 프로그램이 설정 파일을 잠근 동안에는 읽기 전용으로 열었다가 풀리면 그 사이 바꾼 값과 맞춥니다. 저장에 실패한 설정 단추는 원래 값으로 돌아갑니다.
- **영역 캡처 확정이 더 빠르게**: 4K처럼 큰 화면에서 영역을 확정한 직후 Esc·저장·핀을 눌러도 바로 반응합니다. 확정을 빠르게 거듭 눌러도 첫 확정이 한 번만 반영되고, 그리기에 실패하면 안내가 뜹니다.
- **판서 획·실행 취소 정확도**: 긋는 중에 도구 키를 누르거나 쪽을 넘기면 긋던 획을 먼저 확정하고, 실행 취소가 그 획까지 정확히 되돌립니다. 도구 키를 누르고 있어도 한 번만 바뀝니다.
- **더 부드러운 핀 크기 조절**: 핀 크기 조절을 앱이 직접 처리해 마우스를 더 매끄럽게 따라옵니다. Windows 터치·펜도 그대로 조절됩니다.
- **맥 화면 확대 정리 (macOS)**: 확대 화면을 디스플레이 주사율에 맞춰 그리고, 확대 중 화면 캡처가 끊기면 알아채고 정리합니다.
- **Microsoft Store판 바탕화면 바로가기**: Store판도 처음 실행할 때 시작 마법사 첫 장에서 바탕화면 아이콘을 만듭니다(기본 켜짐, 다음을 누르면 생성). 설정 › 일반에서도 끄고 켤 수 있고, 끄거나 직접 지운 아이콘은 다시 만들지 않습니다.
- **녹화 마이크 권한 (Windows)**: 녹화를 시작할 때 마이크 권한 확인으로 멈칫하지 않습니다. Microsoft Store판은 Windows 설정 › 마이크의 앱 목록에 슉쇽이 나와 앱별로 켜고 끌 수 있습니다.
- **Windows 제거 정리**: 직접 설치본을 제거하면 캐시와 옛 폴더까지 지웁니다. 설정·기록은 제거 화면에서 데이터 삭제를 고를 때만 지웁니다(업데이트할 때는 지우지 않음).
- **업데이트·안정성**: 업데이트 오류·만료 안내를 언어에 맞게 보여 주고, 특이한 크기·위치의 캡처에서 앱이 꺼질 수 있던 경계 오류를 막았습니다. Microsoft Store판 작업 표시줄 아이콘 뒤에 보이던 검은 판을 없앴습니다.

### 설치 · 업데이트 채널 안내

- **Windows (Microsoft Store · 1순위)**: Microsoft Store에서 자동 업데이트됩니다(Store 심사 뒤 반영, 외부 업데이터 통신 0건 · 선택적 익명 통계만 프록시 전송).
- **Windows (직접 설치본 / 포터블)**: `Shookshok_1.8.8_x64-setup.exe` 또는 `Shookshok_1.8.8_x64-portable.zip` (인앱 자동 업데이트 및 `minisign` 서명·SHA-256 무결성 검증 지원).
- **macOS (Apple Silicon)**: `Shookshok_1.8.8_aarch64.dmg` 또는 `Shookshok_1.8.8_aarch64.app.zip` (기존 `Shookshok Self Sign` 사용자는 앱 내 업데이트 시 동일 DR 검증으로 화면 기록·손쉬운 사용 권한이 그대로 유지됩니다).

---

## 3. English Release Notes

### What's Changed (v1.8.7 → 1.8.8)

- **First-run wizard and settings no longer freeze**: Fixed the "Not Responding" freeze while checking permissions, the microphone and running apps (notably on the first run of the Microsoft Store build). These checks now run separately and the window draws right away with known values.
- **Settings recover from a damaged file**: Settings are saved in one place, in order. A damaged part of the settings file is restored from a healthy backup, and while another program locks the file the app opens read-only and reconciles your changes once it is released.
- **Faster response right after confirming a region**: On large displays such as 4K, Esc, Save and Pin respond immediately after you confirm a region; rapid repeated confirms apply only once, and a failed render shows a notice.
- **Accurate strokes and undo while drawing**: Pressing a tool key or turning the page mid-stroke now commits that stroke first, and undo removes it correctly. Holding a tool key switches only once.
- **Smoother pin resizing**: Pin resizing is handled directly by the app and follows the mouse more smoothly; touch and pen on Windows still work.
- **Cleaner zoom on macOS**: The zoomed view redraws in step with the display refresh rate and cleans up if screen capture stops during zoom.
- **Desktop shortcut for the Microsoft Store build**: On first run, the first page of the setup wizard now adds a ShookShok icon to your desktop (on by default, created when you continue). You can also turn it off or on in Settings › General; once you turn it off or delete it, it is not recreated.
- **Recording microphone permission (Windows)**: Starting a recording no longer stalls on the microphone permission check. The Microsoft Store build now appears in Windows Settings › Microphone so you can allow it per app.
- **Cleaner uninstall on Windows**: Uninstalling the direct installer removes caches and old folders too; settings and history are removed only when you choose to delete data (never during updates).
- **Updates and stability**: Update errors and expiry notices follow your language, and a boundary bug that could close the app on unusual capture sizes or positions is fixed. The black plate behind the Microsoft Store build's taskbar icon is gone.

---

### Install & Update Channels

- **Windows (Microsoft Store · recommended)**: Updates automatically through the Microsoft Store after certification.
- **Windows (direct installer / portable)**: `Shookshok_1.8.8_x64-setup.exe` or `Shookshok_1.8.8_x64-portable.zip` (in-app updates with `minisign` signature and SHA-256 verification).
- **macOS (Apple Silicon)**: `Shookshok_1.8.8_aarch64.dmg` or `Shookshok_1.8.8_aarch64.app.zip` (existing `Shookshok Self Sign` users keep Screen Recording and Accessibility permissions through in-app updates thanks to the same designated requirement).
