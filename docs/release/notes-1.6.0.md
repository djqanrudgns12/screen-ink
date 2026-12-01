# 슉쇽(ShookShok) 1.6.0 릴리스 노트

- **작성 기준**: `v1.5.1` (`a67f8c0`) → `main` (`v1.6.0`, 2026-12-01)
- **상태**: 전역 `1.6.0` 다중 채널 정식 릴리스용. Windows(`release-msix.yml` NSIS·Portable·minisign 피드 및 Store MSIX 격리 빌드)와 macOS(`Shookshok Self Sign` 고정 DR 피드) 자산을 `release:verify --draft v1.6.0 --require-mac`로 검증한 뒤 공개한다.
- **관련 문서**: [RELEASE-RULES.md](RELEASE-RULES.md) · [notes-1.5.1.md](notes-1.5.1.md) · [notes-1.5.0.md](notes-1.5.0.md)

---

## 1. 업데이트 알림 요약 (각 40자 안팎)

`scripts/sign-release-feeds.mjs`는 아래 표의 문구를 `latest-win-exe.json`의 `notes`로 넣는다(1~2번 강조, 3~5번 변경).

| 순서 | 상태 | 문구 | 글자 수(공백 포함) |
|---|---|---|---:|
| **노트 1** | 확정 | `클립보드 핀을 8방향 드래그로 자유롭게 확대·축소할 수 있어요` | 33자 |
| **노트 2** | 확정 | `텍스트 핀 밖으로 뜨는 플로팅 서식 도구막대가 생겼어요` | 30자 |
| **노트 3** | 확정 | `최초 실행 1회만 열리는 6단계 시작 마법사를 새로 만들었어요` | 34자 |
| **노트 4** | 확정 | `실사진 가이드·인라인 단축키 설정·5초 첫 캡처 체험을 지원해요` | 35자 |
| **노트 5** | 확정 | `설정창 전 탭 아이콘·정렬·문구와 화질 보존을 고도화했어요` | 34자 |

---

## 2. 릴리스 노트 (한국어 · GitHub Releases용)

### 바뀐 점 (v1.5.1 → 1.6.0)

- **클립보드 붙이기 8방향 자유 리사이즈 (`Alt+5` / `Option+5`)**: 이미지·텍스트·색상 핀 모두 상·하·좌·우·대각선 8방향 핸들을 지원합니다. 기본 비율 고정 상태에서 드래그 중 `Shift` 키를 누르면 즉시 자유 비율 늘리기로 전환되며, 핸들 위에 커서를 올리면 조작 힌트가 은은하게 표시됩니다. `100%` 원본 크기 근처에서는 자석 스냅(±5pt)이 걸리고, 핸들 더블클릭 또는 `0`·`1` 키로 언제든 원본 크기로 되돌릴 수 있습니다.
- **원본 이미지 화질 보존 5원칙 적용**: 축소 표시 시 `120ms` 디바운스 후 프리멀티플라이드 알파 기반 2단계 Lanczos3 리샘플링 캐시(`/pin/<id>?dw=&dh=&rev=`)를 사용해 계단·번짐 없이 선명하게 보여 주고, 복사(`Ctrl+C`)·저장(`Ctrl+S`)·원본 복원에는 손대지 않은 무손실 원본 버퍼를 사용합니다.
- **텍스트 핀 외부 비모달 플로팅 서식 팝업 (`ink-pinbar`)**: 텍스트 블록을 드래그해 선택하거나 상단 `[Aa]` 버튼을 누르면 노트 본문을 1px도 가리지 않도록 노트 카드 바깥쪽(하단 우선 4방향 자동 캐스케이드)에 비활성화 서식 팝업이 열립니다. 선택 구간 또는 카드 전체에 대해 글꼴(프리셋 + 시스템 글꼴 검색), 글자 크기(`10~96px`), 굵게/기울임/밑줄/취소선, 글자색/형광펜, 정렬, 줄간격을 조절할 수 있으며 50단계 실행 취소·다시 실행과 서식 지우기·선택 복사를 지원합니다.
- **모서리·변 리사이즈 분리 및 스마트 벡터 글자 스케일**: 텍스트 핀은 네 변 드래그 시 상자 크기만 조절하고, 네 모서리 드래그 시에는 상자 너비와 함께 벡터 `font-size`를 비례 확대·축소합니다(`Shift` 조합 시 상자 크기만 변경). 최대 표시 본문도 `200줄 / 16,000자`로 확장했습니다.
- **6단계 시작 마법사 2.0 (최초 설치 1회 실행 보장)**: 처음 설치해 켰을 때만 열리는 `1000×640` 독립 마법사 창(`ink-wizard`)을 도입했습니다. 언어·테마·글자 크기·자동 실행부터 캡처/녹화·판서/칠판/확대·붙이기/타이머 기본 설정과 추천 단축키 묶음(`발표용 기본`·`캡처 중심`·`한 손으로(왼손)`), 8개 핵심 단축키 인라인 직접 녹화, 5초 첫 캡처 체험까지 한 번에 마칠 수 있습니다. 업데이트·손상 복구·읽기 전용 환경에서는 자동으로 다시 뜨지 않으며, 언제든 `설정 › 사용 설명서 › [시작 마법사 다시 열기]`에서 다시 열 수 있습니다.
- **설정창 v6.1 Studio Craft 전면 고도화**: 11개 전 탭에 스쿼클 아이콘 타일과 Paperlogy 700 제목, 28종 Lucide 섹션 아이콘, 고정 `X=16px` 2줄 정렬과 16px 인셋 구분선, 인라인 `<kbd>` 키캡, 단축키 탭 세그먼트 pill 통일, 전 탭 함/음체 문구 정제, 모달 중앙 정렬 서브픽셀 선명화, 저장소 통계 및 파일명 템플릿 개선을 반영했습니다.
- **15분 주기 자동 업데이트 v2 및 선택적 익명 통계**: 자동 업데이트 확인 주기를 15분으로 단축하고 새 버전 안내 시 설정에서 바로 업데이터를 열 수 있으며, `일반` 탭에서 익명 사용 통계 수집 여부를 선택하고 실제 전송 payload를 미리 확인할 수 있습니다(Microsoft Store 빌드 제외).

### 설치 · 업데이트 채널 안내

- **Windows (Microsoft Store · 1순위)**: Microsoft Store에서 자동 업데이트됩니다(앱 내 외부 통신 없음).
- **Windows (직접 설치본 / 포터블)**: `Shookshok_1.6.0_x64-setup.exe` 또는 `Shookshok_1.6.0_x64-portable.zip` (인앱 자동 업데이트 및 `minisign` 서명·SHA-256 무결성 검증 지원).

---

## 3. Release Notes (English)

### What's Changed (v1.5.1 → 1.6.0)

- **8-direction resize & lossless Lanczos3 pipeline (`Alt+5` / `Option+5`)**: Resize pinned images, text notes, and color swatches from all 4 edges and 4 corners with aspect lock, live `Shift` free-aspect toggle, `100%` magnetic snap (±5pt), double-click or `0`/`1` reset, and premultiplied Lanczos3 preview scaling while keeping lossless originals intact for copy and save.
- **External floating formatting popup (`ink-pinbar`)**: Drag-selecting text or clicking `[Aa]` opens an external non-activating formatting popup (`Below → Above → Right → Left → Docked`) so 0% of note text is covered, supporting system font search, size (`10–96px`), styling, alignment, line spacing, and 50-step Undo/Redo.
- **6-step First-Run Setup Wizard (`ink-wizard`, true once-per-install)**: Opens automatically only when no prior config exists (never re-triggering on updates, recovery, or read-only storage) with real screenshots, instant language/theme/text-size setup, preset layouts (`Presenter`, `Capture first`, `One-handed (left)`), inline 8-key recording, a 5-second live capture demo, and one-click reopening under `Settings › User Guide`.
- **Vector corner font scaling & expanded text capacity**: Dragging text card corners smoothly scales vector typography (`Shift` keeps box-only), and text pins display up to `200 lines / 16,000 chars` with selectable copy.
- **Settings Window v6.1 Studio Craft & storage polish**: Introduces squircle PageHeader tiles with Paperlogy Bold titles, 28 Lucide section icons, fixed 2-line row alignment with 16px inset dividers, inline `<kbd>` keycaps, storage usage stats, filename template improvements, and sharper centered modals.

### Download & Update Channels

- **Windows (Microsoft Store — Recommended)**: Managed and updated automatically by Microsoft Store (zero outbound updater requests).
- **Windows (Direct Installer / Portable)**: `Shookshok_1.6.0_x64-setup.exe` or `Shookshok_1.6.0_x64-portable.zip` (supports in-app updates verified with `minisign` + SHA-256).
