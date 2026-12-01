# 슉쇽(ShookShok) 1.7.0 릴리스 노트

- **작성 기준**: `v1.6.0` (`6af6887`) → `main` (`v1.7.0`, 2026-12-01)
- **상태**: 전역 `1.7.0` 다중 채널 정식 릴리스용. Smart Capture v3(자체 창 비식별 DOM · 2단 약한 경계 · XY-Cut 분할 · 8대 히트존 · Shift+클릭 다중 영역 합치기 · 깊이 기억 V2) 및 1.6.0 기반(8방향 핀 리사이즈 · 외부 서식 툴바 · 시작 마법사 2.0 · 설정창 v6.1) 통합.
- **관련 문서**: [RELEASE-RULES.md](RELEASE-RULES.md) · [notes-1.6.0.md](notes-1.6.0.md) · [notes-1.5.1.md](notes-1.5.1.md)

---

## 1. 업데이트 알림 요약 (각 40자 안팎)

`scripts/sign-release-feeds.mjs`는 아래 표의 문구를 `latest-win-exe.json`의 `notes`로 넣는다(1~2번 강조, 3~5번 변경).

| 순서 | 상태 | 문구 | 글자 수(공백 포함) |
|---|---|---|---:|
| **노트 1** | 확정 | `F1 스마트 캡처가 좌우 패널·카드·버튼을 96.9%로 정확히 찾아요` | 36자 |
| **노트 2** | 확정 | `Shift+클릭으로 여러 영역을 이어 잡고 Ctrl+Z로 바로 되돌려요` | 36자 |
| **노트 3** | 확정 | `슉쇽 자체 창을 찍을 때 비식별 DOM 구조로 통째·세부 영역을 잡아요` | 38자 |
| **노트 4** | 확정 | `약한 구분선·테두리·겹친 창 가림·혼합 DPI 창 경계를 정밀 보정했어요` | 39자 |
| **노트 5** | 확정 | `영어 UI 캡처 경로 배지 현지화와 휠 깊이 기억 V2를 적용했어요` | 36자 |

---

## 2. 릴리스 노트 (한국어 · GitHub Releases용)

### 바뀐 점 (v1.6.0 → 1.7.0)

- **Smart Capture v3 시각·구조 융합 엔진 (`F1`)**: 2단 약한 경계 CSR(`ΔL ≥ 6`, 1~3px 헤어라인 능선, 색차 경계, ClearType·그라데이션 거부)과 재귀 Top-Down XY-Cut 분할기, `border_ring_snap`(1~6px 외곽 테두리 컨트롤 포착), 전방 창 다중 가림 스캔라인 최대 비가림 크롭을 도입했습니다. 기준 벤치마크(287점)에서 **Top-1 96.9% · Top-3 97.6% · 경계 오차 0.57px · p95 2.3ms**를 달성하고 새 장면 블라인드 홀드아웃(96점 **Top-1 92.7% / 0.18px**, 100점 **Top-1 86.0% / 0.16px**)에서도 높은 일반화 성능을 확인했습니다.
- **슉쇽 자체 창 비식별 DOM 인식 및 8대 히트존**: 설정창·시작 마법사·클립보드 핀·교실 타이머·업데이트 팝업이 제목·글자·개인정보 없이 순수 기하 레이아웃 역할(`WindowRoot` · `SidebarPanel` · `MainPanel` · `CardGroup` · `RowItem` · `InteractiveControl`)만 전달합니다. 8px 창 테두리 림·헤더 여백·좌우 분할선·사이드바 빈 곳·본문 빈 곳·카드·행·조작 요소에 맞춰 커서 의도대로 창 전체 또는 패널·버튼을 즉시 고르며 자체 창 UIA 호출은 0회로 줄였습니다.
- **Shift+클릭 다중 영역 합치기 및 `Ctrl+Z` 되돌리기**: `F1` 영역 확정 상태에서 `Shift`를 누른 채 다른 패널·카드·컨트롤을 클릭하면 두 영역을 하나로 이어 잡으며(`Shift+드래그` 비율/자유 지정은 유지), 주석 도구를 쓰지 않는 중에는 `Ctrl+Z` / `Cmd+Z`로 직전 영역으로 바로 되돌릴 수 있습니다.
- **소스에 무관한 깊이 기억 V2 및 경계 히스테리시스**: 휠로 맞춘 의미 계층(`Leaf` · `Row` · `Card` · `Panel` · `Window`)이 `SelfDom` · `Element` · `Vision` 사이를 오갈 때도 이어지며, 경계 `2.5 × scale px` 안 미세 손떨림에는 공간 히스테리시스를 적용해 깜빡임을 막습니다. 혼합 DPI Win32 가상화 보정·소형 도구창(`WS_EX_TOOLWINDOW`) 우선 선택·포맷/영어 경로 배지(`capture.path.*`) 현지화도 함께 적용했습니다.
- **지연 촬영(`Alt+F1`) 팝오버 동시 캡처 및 1.6.0 기능 통합**: 지연 촬영 시 트레이 팝오버(`ink-popover`)와 사용자 핀·타이머·설정 창을 의도에 맞게 함께 캡처하며, 1.6.0의 8방향 핀 리사이즈·외부 서식 툴바·6단계 시작 마법사 2.0·설정창 v6.1·선택적 익명 통계·업데이터 v2를 모두 포함합니다.

### 설치 · 업데이트 채널 안내

- **Windows (Microsoft Store · 1순위)**: Microsoft Store에서 자동 업데이트됩니다(앱 내 외부 통신 없음).
- **Windows (직접 설치본 / 포터블)**: `Shookshok_1.7.0_x64-setup.exe` 또는 `Shookshok_1.7.0_x64-portable.zip` (인앱 자동 업데이트 및 `minisign` 서명·SHA-256 무결성 검증 지원).

---

## 3. Release Notes (English)

### What's Changed (v1.6.0 → 1.7.0)

- **Smart Capture v3 Vision & Structural Engine (`F1`)**: Introduces dual weak-edge CSR detection (low-contrast steps, 1-3px hairlines, chroma transitions, gradient/ClearType rejection), recursive top-down `XY-Cut` panel splitting, `border_ring_snap` for outlined controls, and multi-occluder scanline cropping—reaching **96.9% Top-1 / 97.6% Top-3 / 0.57px edge error (p95 2.3ms)** on 287 benchmark points and strong generalization on unseen blind holdouts (92.7% Top-1 / 0.18px and 86.0% Top-1 / 0.16px).
- **Shift+Click Multi-Region Union & `Ctrl+Z` Rect Undo**: Hold `Shift` and click additional panels, cards, or controls after confirming a capture selection to merge them into a bounding region (while preserving `Shift+Drag`), and press `Ctrl+Z` / `Cmd+Z` to step back to the previous selection rectangle.
- **Privacy-Safe SelfDOM Recognition & 8 Hit-Zones**: ShookShok windows (Settings, Setup Wizard, Pins, Timers, Updater) publish anonymous semantic geometry boxes—zero titles, text, or PII—eliminating UIA overhead on self windows and snapping cleanly across window rims, headers, splitters, sidebars, cards, rows, and toggles.
- **Low-Contrast Boundaries, Mixed-DPI & Occlusion Precision**: Improves hairline split panels, 1px bordered Win32 controls, mixed-DPI virtualization normalization, small tool-window handling, and partial occlusion recovery across overlapping windows.
- **Cross-Source LevelIntent v2, Hysteresis & English Path Breadcrumbs**: Preserves wheel-selected semantic depth across SelfDOM/Accessibility/Vision boundaries with `2.5 * scale` boundary hysteresis and localizes all capture island breadcrumb labels (`capture.path.*`) in English UI alongside 1.6.0's pin resizing, Setup Wizard 2.0, and Settings v6.1.

### Download & Update Channels

- **Windows (Microsoft Store — Recommended)**: Managed and updated automatically by Microsoft Store (zero outbound updater requests).
- **Windows (Direct Installer / Portable)**: `Shookshok_1.7.0_x64-setup.exe` or `Shookshok_1.7.0_x64-portable.zip` (supports in-app updates verified with `minisign` + SHA-256).
