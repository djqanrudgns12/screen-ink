# 슉쇽(ShookShok) 1.8.7 릴리스 노트

- **작성 기준**: `v1.8.6` → `main` (`v1.8.7`, 2026-12-03)
- **상태**: 화면 확대·판서의 휠 확대 화면 튐을 고친 Windows 핫픽스. Windows(`release-msix.yml` NSIS·Portable·`minisign` 피드 및 Store MSIX 격리 빌드) 자산만 내고, macOS는 직전 유효 `latest-mac.json`(1.8.6)을 그대로 첨부해 맥 사용자는 1.8.6에 머문다.
- **관련 문서**: [RELEASE-RULES.md](RELEASE-RULES.md) · [notes-1.8.6.md](notes-1.8.6.md)

---

## 1. 업데이트 알림 요약 (각 40자 안팎)

`scripts/sign-release-feeds.mjs`는 아래 표의 문구를 `latest-win-exe.json`의 `notes`로 넣는다(1~2번 강조, 3~4번 변경).

| 순서 | 상태 | 문구 | 글자 수(공백 포함) |
|---|---|---|---:|
| **노트 1** | 확정 | `화면 확대 중 휠로 배율을 바꿀 때 화면이 튀던 문제를 고쳤어요` | 35자 |
| **노트 2** | 확정 | `판서에서 휠로 확대·축소를 시작하고 멈출 때 튀던 화면을 고쳤어요` | 36자 |
| **노트 3** | 확정 | `보조 모니터에서도 확대 배율이 커서 위치에 정확히 고정돼요` | 32자 |
| **노트 4** | 확정 | `확대 화면을 더 부드럽게 다시 그려요` | 19자 |

---

## 2. 릴리스 노트 (한국어 · GitHub Releases용)

### 바뀐 점 (v1.8.6 → 1.8.7 · 휠 확대 화면 튐 핫픽스)

- **화면 확대 휠 배율 변경 때 튐 제거 (Windows, 화면 공유 호환 기본값)**: 휠을 한 칸 굴릴 때마다 화면이 오른쪽·아래(축소는 왼쪽·위)로 수십 px 밀렸다 돌아오던 문제를 고쳤습니다. Windows 확대기에 배율과 위치를 나눠 넣던 것을 한 번에 넣도록 바꿔, 커서 아래 지점이 1 px 이내로 고정됩니다.
- **판서 휠 확대의 시작·종료 튐 완화**: 판서에서 휠로 확대·축소를 시작하는 첫 프레임과 멈추는 마지막 프레임에 화면이 튀던 문제를 고쳤습니다.
- **보조 모니터 확대 위치 보정**: 주 모니터 왼쪽·위에 놓인 보조 모니터에서도 확대 배율이 바뀔 때 화면이 밀리지 않습니다.
- **더 부드러운 확대 화면**: 확대 화면을 합성 주기에 맞춰 다시 그려 프레임률이 올라갔습니다(측정 75~81 → 90~98 fps).

### 설치 · 업데이트 채널 안내

- **Windows (Microsoft Store · 1순위)**: Microsoft Store에서 자동 업데이트됩니다(Store 심사 뒤 반영).
- **Windows (직접 설치본 / 포터블)**: `Shookshok_1.8.7_x64-setup.exe` 또는 `Shookshok_1.8.7_x64-portable.zip` (인앱 자동 업데이트 및 `minisign` 서명·SHA-256 무결성 검증 지원).
- **macOS (Apple Silicon)**: 이번 판은 Windows 핫픽스라 macOS는 1.8.6이 그대로 최신입니다.

---

## 3. English Release Notes

### What's Changed (v1.8.6 → 1.8.7)

- **No more jumps when changing zoom with the wheel**: On Windows (screen-share compatible mode, the default), each wheel notch no longer shifts the zoomed screen by tens of pixels; scale and position are now applied in one step, keeping the point under the cursor within 1 px.
- **Smoother wheel zoom while drawing**: Fixed the jump on the first and last frame when zooming with the wheel in draw mode.
- **Accurate zoom on secondary monitors**: Monitors placed left of or above the primary display no longer shift when the zoom level changes.
- **Smoother zoomed view**: The zoomed view now redraws in step with the compositor (measured 75–81 → 90–98 fps).

---

### Install & Update Channels

- **Windows (Microsoft Store · recommended)**: Updates automatically through the Microsoft Store after certification.
- **Windows (direct installer / portable)**: `Shookshok_1.8.7_x64-setup.exe` or `Shookshok_1.8.7_x64-portable.zip` (in-app updates with `minisign` signature and SHA-256 verification).
- **macOS (Apple Silicon)**: This is a Windows hotfix; 1.8.6 remains the latest macOS build.
