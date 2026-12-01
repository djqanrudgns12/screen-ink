# 슉쇽(ShookShok) 1.8.0 릴리스 노트

- **작성 기준**: Windows `v1.7.0` (`643fd98`) / macOS 직전 실빌드 `v1.5.0` (`cbf0175`) → `main` (`v1.8.0`, 2026-12-01)
- **상태**: 전역 `1.8.0` Windows·macOS 공식 통합 정식 릴리스용. Windows(`release-msix.yml` NSIS·Portable·`minisign` 피드 및 Store MSIX 격리 빌드)와 macOS(`Shookshok Self Sign` 고정 DR `.dmg`·`.app.zip`·`latest-mac.json`) 자산을 `release:verify --draft v1.8.0 --require-mac`로 검증한 뒤 공개한다.
- **관련 문서**: [RELEASE-RULES.md](RELEASE-RULES.md) · [notes-1.7.0.md](notes-1.7.0.md) · [notes-1.6.0.md](notes-1.6.0.md) · [notes-1.5.1.md](notes-1.5.1.md) · [notes-1.5.0.md](notes-1.5.0.md)

---

## 1. 업데이트 알림 요약 (각 40자 안팎)

`scripts/sign-release-feeds.mjs`는 아래 표의 문구를 `latest-win-exe.json`의 `notes`로 넣는다(1~2번 강조, 3~5번 변경).

| 순서 | 상태 | 문구 | 글자 수(공백 포함) |
|---|---|---|---:|
| **노트 1** | 확정 | `Windows·macOS 정식 통합 1.8.0 출시 및 Win 팝업 숨김 수정` | 39자 |
| **노트 2** | 확정 | `F1 스마트 캡처 v3와 Shift+클릭 합치기·Ctrl+Z 되돌리기` | 38자 |
| **노트 3** | 확정 | `Shader v3 선명 확대와 8방향 핀 리사이즈·외부 서식 막대 적용` | 40자 |
| **노트 4** | 확정 | `6단계 시작 마법사 2.0과 설정창 v6.1을 전면 고도화했어요` | 36자 |
| **노트 5** | 확정 | `15분 자동 업데이트 v2와 선택적 익명 통계·공개 문서를 정비했어요` | 39자 |

---

## 2. 릴리스 노트 (한국어 · GitHub Releases용)

### 바뀐 점 (v1.7.0 → 1.8.0 · Windows/macOS 통합 정식판)

- **macOS(Apple Silicon) 공식 정식 통합 빌드 합류 (`v1.5.0` → `v1.8.0`) 및 업데이터 안정화**: `v1.5.0` 이후 누적된 전 기능(Shader v3 선명 확대 · 8방향 핀 리사이즈 및 외부 서식 팝업 · 시작 마법사 2.0 · 설정창 v6.1 · 15분 업데이터 v2 · 선택적 익명 통계 · Smart Capture v3)을 `Shookshok Self Sign`(동일 DR 유지) 정식 `.dmg` / `.app.zip` / `latest-mac.json`으로 통합 배포합니다. Windows 자동 업데이트 팝업 숨김 시 Win32 `SW_HIDE`를 함께 호출해 비활성 팝업 잔류를 해결했고, 플랫폼 조건부 컴파일(`ServerRateLimitHint`) 및 공개 문서·저장소 위생 정비를 반영했습니다.
- **Smart Capture v3 시각·구조 융합 엔진 (`F1`)**: 2단 약한 경계 CSR(`ΔL ≥ 6`, 1~3px 헤어라인 능선, 색차 경계, ClearType·그라데이션 거부), 재귀 Top-Down XY-Cut 분할기, `border_ring_snap`, 전방 창 다중 가림 스캔라인 크롭으로 기준 벤치마크(287점) **Top-1 96.9% · Top-3 97.6% · 경계 오차 0.57px · p95 2.3ms** 및 블라인드 홀드아웃(96점 **92.7%**, 100점 **86.0%**) 성능을 달성했습니다. 슉쇽 자체 창 비식별 DOM(8대 히트존 · UIA 0회), `Shift+클릭` 다중 영역 합치기, `Ctrl+Z` / `Cmd+Z` 영역 되돌리기, 소스 무관 깊이 기억 V2, 경계 히스테리시스, 지연 촬영(`Alt+F1`) 팝오버 동시 캡처, 영어 경로 배지 현지화를 지원합니다.
- **Shader v3 글자·UI 선명 확대 (`Alt+2` / `⌥2` · `Alt+1` / `⌥1`)**: Rust · Windows D3D11 HLSL · macOS Metal MSL · WebGL2 4대 경로를 통합한 Shader v3(4×4 위상 압축 커널 · 구조 텐서 대각선 이방성 보간 · 1패스 휘도 대비 복원)와 `설정 › 화면 확대`의 `글자 선명하게 보정` 토글을 제공합니다. BGRA 0-카피 공유 버퍼, 고배율 적응형 획 단순화(`Path2D` 캐시), 원자적 확대→판서 전환(`pause_snapshot`), D3D11/WGC 자원 누수 차단을 함께 적용했습니다.
- **클립보드 붙이기(핀) 8방향 리사이즈 & 외부 플로팅 서식 팝업 (`Alt+5` / `⌥5`)**: 이미지·텍스트·색상 핀의 8방향 리사이즈(`Shift` 자유 비율, `100%` 자석 스냅, 더블클릭/`0`·`1` 원본 복원)와 프리멀티플라이드 Lanczos3 원본 보존 파이프라인을 적용했습니다. 텍스트 선택 또는 `[Aa]` 클릭 시 본문을 1px도 가리지 않는 외부 비모달 서식 팝업(`ink-pinbar`, 글꼴 검색·`10~96px`·색상/형광펜·정렬·줄간격·50단계 Undo/Redo), 모서리 드래그 벡터 글자 스케일, `200줄 / 16,000자` 표시 확장을 지원합니다.
- **6단계 시작 마법사 2.0 · 설정창 v6.1 Studio Craft · 15분 업데이터 v2 & 선택적 익명 통계**: 최초 설치 1회만 열리는 독립 마법사(`ink-wizard`, 추천 단축키 묶음·8개 핵심 키 인라인 녹화·5초 첫 캡처 체험), 11개 전 탭 스쿼클 헤더·28종 Lucide 아이콘·정렬/구분선·저장소 통계·파일명 템플릿 개선을 반영했습니다. 15분 주기 자동 업데이트 v2(발표·녹화 중 자동 지연 유지)와 일별 회전 비식별 ID(`daily_ephemeral`)·IP 제거 프록시 기반 Opt-out 익명 통계(최근 전송 내역 투명 열람 가능)를 제공합니다.

### 설치 · 업데이트 채널 안내

- **Windows (Microsoft Store · 1순위)**: Microsoft Store에서 자동 업데이트됩니다(앱 내 외부 통신 없음).
- **Windows (직접 설치본 / 포터블)**: `Shookshok_1.8.0_x64-setup.exe` 또는 `Shookshok_1.8.0_x64-portable.zip` (인앱 자동 업데이트 및 `minisign` 서명·SHA-256 무결성 검증 지원).
- **macOS (Apple Silicon)**: `Shookshok_1.8.0_aarch64.dmg` 또는 `Shookshok_1.8.0_aarch64.app.zip` (기존 `Shookshok Self Sign` 사용자는 앱 내 업데이트 시 동일 DR 검증으로 화면 기록·손쉬운 사용 권한이 그대로 유지됩니다).

---

## 3. Release Notes (English)

### What's Changed (v1.7.0 → 1.8.0 · Unified Release)

- **Unified Windows & macOS 1.8.0 Release & Updater Popup Fix**: Brings macOS Apple Silicon builds (`v1.5.0` → `v1.8.0`) onto full parity with Windows under the same `Shookshok Self Sign` designated requirement (`.dmg` / `.app.zip` / `latest-mac.json`), alongside a Win32 `SW_HIDE` fix for non-activating updater popup dismissal, platform-gated `ServerRateLimitHint` cleanup, and repository/documentation polish.
- **Smart Capture v3 (96.9% Top-1), Shift+Click Union & Ctrl+Z Undo**: Combines dual weak-edge CSR, recursive top-down `XY-Cut` splitting, `border_ring_snap`, and multi-occluder scanline cropping—reaching 96.9% Top-1 / 97.6% Top-3 / 0.57px error (p95 2.3ms) and strong blind holdouts—plus privacy-safe SelfDOM 8-zone snapping (zero UIA overhead), `Shift+Click` multi-region union, `Ctrl+Z`/`Cmd+Z` rect undo, cross-source `LevelIntent v2`, hysteresis, and localized `capture.path.*` breadcrumbs.
- **Shader v3 Crisp Zoom Across Both OS & 8-Direction Pin Resize / Formatting Bar**: Unifies Rust, D3D11 HLSL, Metal MSL, and WebGL2 under Shader v3 with the `Crisp text sharpening` toggle, zero-copy `bgra8` SharedBuffer, atomic zoom-to-draw handoff, and D3D11/WGC leak fixes; adds 8-direction lossless Lanczos3 pin resizing, corner vector font scaling, `200 lines / 16,000 chars` capacity, and the external non-activating `ink-pinbar` formatting popup.
- **6-Step Setup Wizard 2.0 & Settings Window v6.1 Studio Craft**: Launches a true once-per-install `ink-wizard` with real photo guides, preset layouts, inline 8-key recording, and a 5-second live capture demo; upgrades all 11 settings tabs with squircle headers, 28 Lucide icons, 2-line alignment, storage stats, and improved filename templates.
- **15-Minute Smart Updater v2, Opt-Out Anonymous Telemetry & Repo Polish**: Accelerates update checks to every 15 minutes while respecting active presentations/recordings, and pairs privacy-preserving daily rotating telemetry (`daily_ephemeral` + IP-stripping proxy, opt-out with transparent payload preview; excluded from Microsoft Store builds) with cleaner public docs.

### Download & Update Channels

- **Windows (Microsoft Store — Recommended)**: Managed and updated automatically by Microsoft Store (zero outbound updater requests).
- **Windows (Direct Installer / Portable)**: `Shookshok_1.8.0_x64-setup.exe` or `Shookshok_1.8.0_x64-portable.zip` (supports in-app updates verified with `minisign` + SHA-256).
- **macOS (Apple Silicon)**: `Shookshok_1.8.0_aarch64.dmg` or `Shookshok_1.8.0_aarch64.app.zip` (preserves Screen Recording and Accessibility permissions when updating in-app over existing `Shookshok Self Sign` builds).
