# 슉쇽(ShookShok) 1.5.1 릴리스 노트

- **작성 기준**: `v1.5.0` (`cbf0175`) → `main` (`v1.5.1`, 2026-12-01)
- **상태**: 전역 `1.5.1` 다중 채널 정식 릴리스용. Windows(`release-msix.yml` NSIS·Portable·minisign 피드 및 Store MSIX 격리 빌드)와 macOS(`Shookshok Self Sign` 고정 DR 피드) 자산을 `release:verify --draft v1.5.1 --require-mac`로 검증한 뒤 공개한다.
- **관련 문서**: [RELEASE-RULES.md](RELEASE-RULES.md) · [notes-1.5.0.md](notes-1.5.0.md)

---

## 1. 업데이트 알림 요약 (각 40자 안팎)

`scripts/sign-release-feeds.mjs`는 아래 표의 문구를 `latest-win-exe.json`의 `notes`로 넣는다(1~2번 강조, 3~5번 변경).

| 순서 | 상태 | 문구 | 글자 수(공백 포함) |
|---|---|---|---:|
| **노트 1** | 확정 | `Shader v3로 글자·도표 확대 시 계단 현상을 대폭 줄였어요` | 33자 |
| **노트 2** | 확정 | `화면 확대 설정에 글자 선명하게 보정 토글을 추가했어요` | 30자 |
| **노트 3** | 확정 | `판서 후 확대(Alt+1)에서 고배율 펜 획과 대각선 선명도를 높였어요` | 37자 |
| **노트 4** | 확정 | `BGRA 0-카피 공유 버퍼와 이벤트 드리븐 렌더로 지연·CPU를 줄였어요` | 37자 |
| **노트 5** | 확정 | `D3D11/WGC·SharedBuffer 자원 누수를 막아 장시간 사용이 안정적이에요` | 39자 |

---

## 2. 릴리스 노트 (한국어 · GitHub Releases용)

### 바뀐 점 (v1.5.0 → 1.5.1)

- **Shader v3 글자·UI 확대 화질 근본 개선 (`Alt+2` · `Alt+1`)**: Rust CPU 참조·Windows D3D11 HLSL·macOS Metal MSL·WebGL2 GLSL ES 3.00 4대 경로를 통합한 Shader v3를 도입했습니다. 4×4 위상 압축 커널, 구조 텐서 기반 대각선 이방성 보간, 링잉·색 번짐 없는 1패스 휘도 대비 복원으로 1.2×~4× 비정수 배율에서도 작은 글자·세선 계단을 대폭 줄였습니다.
- **화면 확대 `글자 선명하게 보정` 토글 추가**: 설정 › 화면 확대에서 `선명`(Shader v3, 기본 켜짐)과 `표준`(Cubic)을 즉시 전환할 수 있으며, 실행 중인 `Alt+2` 실시간 확대와 `Alt+1` 판서 배경 모두에 실시간으로 반영됩니다.
- **판서 후 확대(`Alt+1`) 고배율 획·백그라운드 안정화**: 확대 배율과 DPR을 반영한 적응형 획 단순화(`effEps`)와 코너·필압 변곡점 보호(Ramer-Douglas-Peucker), 확정 획 `Path2D` 캐시, 화면 밖 항목 컬링을 적용했습니다. 실시간 확대 중 클릭 판서 전환 시 스냅샷을 원자적으로 고정(`pause_snapshot`)해 프레임 어긋남을 막았습니다.
- **BGRA 0-카피 공유 버퍼 및 이벤트 드리븐 GPU 최적화**: 캡처 `SharedBuffer`의 CPU RGBA 변환을 없애고 `bgra8` 그대로 WebGL2 `texImage2D`와 텍스처 스위즐로 직결해 `Alt+1` 초기 지연을 줄였으며, `RawBgraImage` 지연 캔버스 변환과 O(1) 배열 스포이드도 함께 지원합니다. Windows WGC/DXGI는 이벤트 기반 깨우기·주사율 연동 틱·DXBC 바이트코드 캐싱(`OnceLock`)과 `GpuPresenter` 재사용을 적용해 CPU 점유와 깜빡임을 줄였습니다.
- **D3D11/WGC·SharedBuffer·창 핸들 누수 차단**: D3D11 리소스와 이벤트 핸들 정리, 0×0 리사이즈 방어, 창 상주 없는 셰이더 웜업을 적용해 장시간 사용 시 메모리·핸들 누수를 차단했습니다.

### 설치 · 업데이트 채널 안내

- **Windows (Microsoft Store · 1순위)**: Microsoft Store에서 자동 업데이트됩니다(앱 내 외부 통신 없음).
- **Windows (직접 설치본 / 포터블)**: `Shookshok_1.5.1_x64-setup.exe` 또는 `Shookshok_1.5.1_x64-portable.zip` (인앱 자동 업데이트 및 `minisign` 서명·SHA-256 무결성 검증 지원).

---

## 3. Release Notes (English)

### What's Changed (v1.5.0 → 1.5.1)

- **Shader v3 crisp text & UI magnification (`Alt+2` · `Alt+1`)**: Unifies Rust, D3D11 HLSL, Metal MSL, and WebGL2 GLSL ES 3.00 under Shader v3 with 4×4 phase-compressed filtering, structure-tensor diagonal anti-aliasing, and zero-ringing, zero-chroma single-pass luma restoration across fractional zoom scales.
- **New `Crisp text sharpening` setting toggle**: Switch cleanly between Crisp (Shader v3, default on) and Standard (Cubic) under Settings › Magnification, synced live to both `Alt+2` live zoom and `Alt+1` screen drawing.
- **Sharper high-zoom strokes & atomic zoom-to-draw handoff (`Alt+1`)**: Adds zoom-adaptive stroke simplification with corner and pressure protection, `Path2D` stroke caching, off-screen item culling, and atomic `pause_snapshot` handoff from live zoom to drawing.
- **Zero-copy `bgra8` SharedBuffer & event-driven GPU pipeline**: Uploads raw BGRA frames straight to WebGL2 with GPU swizzling and lazy 2D fallback/O(1) eyedropper, alongside event-driven WGC wakeup, monitor-Hz ticks, cached DXBC shaders, and reusable GPU presenters.
- **Resource & handle leak fixes**: Cleans up D3D11/event handles, guards zero-sized captures, and replaces eager `WC_MAGNIFIER` host creation with lightweight shader prewarming.

### Download & Update Channels

- **Windows (Microsoft Store — Recommended)**: Managed and updated automatically by Microsoft Store (zero outbound updater requests).
- **Windows (Direct Installer / Portable)**: `Shookshok_1.5.1_x64-setup.exe` or `Shookshok_1.5.1_x64-portable.zip` (supports in-app updates verified with `minisign` + SHA-256).
