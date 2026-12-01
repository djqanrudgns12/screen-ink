# 17. 시작 마법사(First-Run Setup Wizard) 고도화 PRD

- **문서 상태**: **v1.0 제안서** (`초기 실행 1회 전용 · 960×620 스플릿 위자드 · 실사진 6장 카드 슬라이드`)
- **작성일**: `2026-12-01`
- **연관 문서**: [10-design-system.md](10-design-system.md) · [12-update-and-release.md](12-update-and-release.md) · [13-function-keys.md](13-function-keys.md) · [14-settings-and-guide-renewal.md](14-settings-and-guide-renewal.md)
- **연동 시안**: [onboarding-wizard-v1/index.html](../mockups/onboarding-wizard-v1/index.html)

---

## 1. 배경 · 현행 문제 진단 · 목표(`G1`~`G5`) · 비목표

### 1.1 현행 `FirstRunSheet` 구조적 한계 진단
현행 첫 실행 화면([FirstRunSheet.svelte](../../packages/ink-ui/src/lib/screens/FirstRunSheet.svelte))은 초기 MVP 시점의 5장 소형 다이얼로그(`welcome · perm/conflicts · permAx/autostart · keys · ready`)로 설계되어, 이후 확장된 슉쇽의 핵심 기능(화면 녹화, 10종 칠판, 실시간 확대 원클릭 판서, 4종 교실 타이머, 7종 클립보드 붙이기, 단축키 프리셋·충돌 추천)과 사용자 체감 기준을 충분히 담지 못한다.

| 비교 항목 | 현행 (`FirstRunSheet.svelte` · `onboarding.js`) | 목표 (`ink-wizard` v1 스플릿 위자드) |
|---|---|---|
| **창/모달 크기** | `SettingsWindow` 위에 겹쳐 뜨는 `min(540px, calc(100vw - 28px))` 소형 모달 (`FirstRunSheet.svelte:839`) | **독립 전용 창 `ink-wizard` `960 × 620 px`** (최소 `820 × 560 px`, 면적 약 **2.6배 확대**) |
| **타이포그래피** | 제목 `20px` · 부제 `13px` · 카드 본문 `11.5px` · 주석 `11px` (`FirstRunSheet.svelte:877, 958, 966, 1022`) | **히어로 `28px` · 카드 제목 `24px` · 리드 `15px` · 라벨 `14.5px` · 보조 팁 `13.5px` · 최소 캡션 `12.5px` · 키캡 `13px`(높이 `30px`)** (+`general.textScale='large'` 시 `+2px` 즉시 반영) |
| **시각 자료** | 단색 작은 아이콘 3개(`20px`)와 텍스트 나열 | **좌측 54% 실사진·실물 에셋 스테이지** (`guide-01`~`09.webp`, 칠판 `*-thumb.webp`, 타이머 실물 베젤 `.webp` 100% 재활용) |
| **기능 포괄성** | 찍기·그리기·확대 3줄 소개 + 읽기 전용 단축키 3개 | **전 기능 정독 기반 6장 큐레이션** (캡처·녹화 · 그리기·칠판·확대 · 타이머·붙이기 · 인라인 단축키 설정 · 라이브 체험) |
| **단축키 설정** | 추천 묶음 3종만 있고 개별 키 변경 시 설정창으로 강제 이탈 | **위자드 내 인라인 키 녹화** (키캡 클릭 → 즉시 입력, 충돌 감지 시 주황 경고 + 추천 3개 원클릭 적용) |
| **1회성 보장** | 열자마자 `onboarding.done=true` 저장(`lib.rs:4647`), 구버전 누락/`LoadFailedReset`/`readonly` 방어 미흡 | **7대 시나리오 진리표 기반 100% 1회성 보장** (`loaded.file.is_some()` 시 무조건 비재노출 + `INTERNAL_RUNTIME_KEYS` 편입) |
| **재열람 경로** | `GeneralPage.svelte`와 `HelpPage.svelte` 두 곳에 중복 버튼 노출 | **`설정 › 사용 설명서` 상단 `[시작 마법사 다시 열기]`로 일원화** + `⌘K` 통합 검색 색인 연동 |

### 1.2 목표 (`G1`~`G5`)
- **`G1` (1분 스튜디오 셋업 콘셉트)**: 단순 설명서 나열이 아니라 *"실사진을 보며 내 수업·업무 환경에 딱 맞는 핵심 설정과 단축키를 1분 안에 맞추는 사용 마법사"* 경험을 제공한다.
- **`G2` (초기 실행 1회 절대 보장 & 업데이트 비재노출)**: 앱을 최초 설치해 처음 켠 1회만 자동으로 열린다. 이후 버전 업데이트(NSIS 인앱·Store MSIX·Portable·macOS 교체), 설정 가져오기, 전체 초기화, 읽기 전용 환경에서는 **절대 자동 재오픈하지 않는다**.
- **`G3` (재열람 경로 일원화)**: 사용자가 원할 때 다시 보고 싶으면 `설정 › 사용 설명서` 상단 전용 배너/버튼에서 언제든 **재열람 모드(`replayMode`)**로 열어 현재 설정과 단축키를 그대로 점검할 수 있다.
- **`G4` (피로도 제로 · 고효율 큐레이션)**: 100여 개의 전체 설정 중 첫날 체감 편의성이 가장 큰 설정만 **카드당 2~3개**로 엄선한다. 모든 항목에 합리적 기본값이 적용되어 있어 `Enter` 연타만으로 10초 내 통과할 수도, 원하는 카드만 눌러 설정할 수도 있다.
- **`G5` (Studio Editorial Split-Deck 심미성)**: Pinterest·Raycast·CleanShot X·Apple Setup Assistant의 에디토리얼 스플릿 카드 감성을 슉쇽 `Studio Graphite v5` 토큰(`Paperlogy`·`Freesentation`·`IBM Plex Mono`, 주황 잉크 화면당 ≤ 3곳)과 실사진으로 결합한다.

### 1.3 비목표 (의도적 제외 목록)
피로도 증가와 인지 과부하를 막기 위해 아래 항목은 시작 마법사에서 의도적으로 제외하고 `SettingsWindow` 11뷰에 위임한다.

| 제외 영역 | 위자드 미포함 항목 | 위임 대상 메뉴 |
|---|---|---|
| 화면 녹화 세부 | 비트레이트 계수, `1080p/720p` 상한, `30/60fps`, 마이크 장치 드롭다운 | `02 화면 녹화` |
| 파일 이름·저장 규칙 | 파일명 템플릿(`{yyyy}-{MM}-{dd}_{n}`), 날짜 하위 폴더, 1× 배율, 최근 기록 상한 | `07 파일·저장` |
| 그리기·확대 고급 | 떨림 보정 강도, 8색 세부 슬라이더, 커서 강조 5종 타일, 공유 호환 모드 | `03 그리기·칠판`, `04 화면 확대` |
| 타이머 19키 세부 | 제목/설명 배율, 정렬, 틱 9종·예고 5종·종료 5종 음원 드롭다운 | `06 타이머` |
| 클립보드 붙이기 고급 | 종류별 테마 매핑, 혼합 풀 다중 체크, 이미지 프레임, Windows 창 항상 위 테두리 | `05 클립보드 붙이기` |
| 단축키 전체 67종 | 모드 안 단축키 52종, 개별 `last`/`active`/`delay`/`restore` 슬롯 | `08 단축키` |

---

## 2. 초기 실행 1회 트리거 & 업데이트 영구 비재노출 아키텍처

### 2.1 현행 백엔드 트리거 허점 분석 (`settings.rs` · `service.rs` · `lib.rs`)
1. **구버전 파일/부분 설정 로드 시 재팝업 위험**: `InkService::new`([service.rs:308-340](../../crates/ink-app/src/service.rs#L308-L340))는 `loaded.file`이 `Some`일 때 `onboarding.done` 키가 파일에 없으면 기본값 `false`를 유지한다. 구버전이나 수동 편집 파일에서 업데이트 직후 위자드가 다시 뜰 위험이 있다.
2. **파일 손상 복구 시 재팝업 위험**: `LoadError` 분기([service.rs:334-337](../../crates/ink-app/src/service.rs#L334-L337))가 `Settings::defaults(platform)`로 복구하면서 `onboarding.done = false`가 되어 기존 사용자의 업데이트/재실행 시 첫 실행 마법사가 다시 뜰 수 있다.
3. **`INTERNAL_RUNTIME_KEYS` 누락**: `settings.rs:313-319`의 `INTERNAL_RUNTIME_KEYS`에 `onboarding.*` 키가 빠져 있어 `export_file` 시 기기 종속 온보딩 이력이 설정 JSON에 섞여 나간다. (현재는 `reset_all`에만 `onboarding.done` 수동 보존 코드가 존재함: `service.rs:1750-1756`).
4. **macOS 권한 재시작 충돌**: `lib.rs:4646-4648`이 창을 띄우자마자 `onboarding.done = true`를 기록하므로, macOS에서 화면 기록 권한을 켠 뒤 `[다시 시작해서 확인]`(`app.relaunch`)을 눌렀을 때 위자드 마지막 단계로 자동 복귀할 일회성 플래그가 없다.
5. **읽기 전용(`readonly`) 반복 팝업 위험**: 저장 폴더에 쓸 수 없는 환경에서는 `onboarding.done = true` 저장이 실패해 매번 `is_first_run() == true`가 될 수 있다.

### 2.2 도메인 스키마 계약 (`crates/ink-domain/src/settings.rs`)

| 키 경로 | 타입 / 규칙 | 기본값 | 용도 및 불변식 |
|---|---|---|---|
| `onboarding.done` | `Rule::Bool` | `false` | 최초 실행 1회 자동 오픈 완료 플래그. **오픈 즉시 `true` 저장(`Commit-on-Open`)**. |
| `onboarding.step` | `Rule::IntRange(0, 5)` | `0` | 현재 카드 인덱스(0~5). 기존 `IntSet(&[0..4])`에서 6장 체계로 확장. |
| `onboarding.completedAtVersion` | `Rule::Text(32)` | `""` | 최초 완료 당시 앱 버전 문자열(진단·지원 참고 전용). **절대 버전 비교로 위자드를 재오픈하지 않는다.** |
| `onboarding.resumeOnceStep` | `Rule::IntRange(-1, 5)` | `-1` | macOS 화면 기록 권한 부여 후 `[다시 시작해서 확인]` 클릭 시에만 `5` 기록 → 다음 기동 시 1회 읽고 즉시 `-1`로 초기화. |

- **`INTERNAL_RUNTIME_KEYS` 편입 필수**: 위 4개 키(`onboarding.done`, `onboarding.step`, `onboarding.completedAtVersion`, `onboarding.resumeOnceStep`)를 모두 `INTERNAL_RUNTIME_KEYS`에 포함한다.
  - **효과 1**: `settings.export` 내보내기 JSON에서 기기 종속 온보딩 상태가 제외된다.
  - **효과 2**: `settings.import` 가져오기 및 `reset_all()` 실행 시 `preserve_internal_runtime_from`에 의해 현재 PC의 `onboarding.done = true`가 자동 보존된다.

### 2.3 7대 실행 시나리오 진리표 & 상태 흐름

```mermaid
flowchart TD
    A["앱 시작 (InkService::new)"] --> B{"설정 파일 존재?\n(loaded.file.is_some())"}
    B -- "아니오 (신규 설치)" --> C{"읽기 전용?\n(readonly == true)"}
    C -- "예" --> Z["트레이 조용히 실행\n(무한 재팝업 차단)"]
    C -- "아니오" --> D["first_run = true\nonboarding.done = true\ncompletedAtVersion = version\n디스크 즉시 저장"]
    D --> E["독립 창 ink-wizard 자동 오픈\n(카드 1 ~ 6)"]
    B -- "예 (기존 설치 / 업데이트 / 복구)" --> F["onboarding.done 강제 true 보정\n(누락·손상 복구 포함)"]
    F --> G{"onboarding.resumeOnceStep >= 0 ?"}
    G -- "예 (macOS 권한 재시작 1회)" --> H["resumeOnceStep = -1 즉시 저장\nink-wizard 카드 6으로 1회 복귀"]
    G -- "아니오" --> Z2["트레이 조용히 실행\n(업데이트·재실행 재오픈 0건)"]
    U["사용 설명서 › [시작 마법사 다시 열기]"] --> R["ink-wizard 재열람 모드(replay=1)\n현재 설정·단축키 그대로 카드 1부터 탐색"]
```

| # | 시나리오 | `loaded.file` | 기동 시 동작 | 디스크 기록 | 비고 |
|---|---|---|---|---|---|
| **1** | **신규 설치 최초 실행** | `None` (`!readonly`) | **`ink-wizard` 자동 오픈 (카드 1)** | 창 열기 직전 `onboarding.done=true`, `completedAtVersion=version` 저장 | 중간 `X` 종료·강제 종료해도 다음 실행 시 재오픈 0 |
| **2** | **일반 재실행 / 자동 시작** | `Some` (`done=true`) | 트레이만 조용히 시작 | 없음 | — |
| **3** | **앱 업데이트 (전 채널)** *(NSIS · Store MSIX · Portable `data\` · macOS)* | `Some` (`done` 유무 무관) | **위자드 미표시** (트레이만 시작) | 파일에 `done=true`가 없으면 `true` 보정 저장 | **버전 비교 재팝업 로직 완전 금지** |
| **4** | **macOS 권한 후 재시작 (`app.relaunch`)** | `Some` (`resumeOnceStep=5`) | **`ink-wizard` 카드 6(1회 복귀)** | 부팅 즉시 `resumeOnceStep=-1` 초기화 저장 | 권한 카드에서 `[다시 시작해서 확인]` 누른 경우에만 1회 동작 |
| **5** | **설정 파일 손상 복구 (`LoadFailedReset`)** | `Some` (파싱 실패) | 위자드 미표시 + 기존 복구 배너만 표시 | 기본값 복구 시에도 `done=true` 강제 유지 | 기존 사용자에게 마법사 재노출 방지 |
| **6** | **읽기 전용 저장소 (`readonly`)** | `None` 또는 `Some` | 자동 오픈 억제 (트레이 팝오버만) | 쓰기 불가 | 학교 잠금 폴더·읽기 전용 USB 무한 루프 차단 |
| **7** | **사용 설명서에서 재열람** | 무관 | **`ink-wizard?replay=1` 오픈** | 설정값은 변경 시에만 실시간 반영 (`done` 유지) | `HelpPage` 상단 전용 버튼에서만 진입 |

---

## 3. 창 아키텍처 · 크기 규격 · 타이포그래피 스케일

### 3.1 독립 창(`ink-wizard`) vs 내부 모달 비교 및 결정
- **결정: 최초 실행 및 재열람 모두 독립 전용 창 `ink-wizard` (`index.html?view=wizard`)를 기본 채택**한다.
  - **장점 1 (속도·집중)**: 앱 첫 기동 시 11개 탭 전체를 품은 무거운 `ink-settings` 창을 뒤에 깔지 않고, `960×620` 전용 창만 띄워 초기 체감 속도와 스튜디오 몰입도를 높인다.
  - **장점 2 (종료 흐름 자연스러움)**: 마법사를 닫거나 완료하면 설정창이 남지 않고 바로 트레이/메뉴 막대로 안착해 *"단축키를 누르면 나타나는 도구"* 콘셉트를 직관적으로 체감시킨다.
  - **컴포넌트 공유**: UI 구현체는 `@screen-ink/ui`의 `<OnboardingWizard />` 단일 컴포넌트로 두고, Tauri 창 규격은 `960 × 620 px`(작업 영역의 92% 상한 클램프, 최소 `820 × 560 px`, 다중 모니터·125%/150% DPI 대응)로 고정한다.

### 3.2 레이아웃 골격 (`960 × 620 px`)
- **상단 크롬 (`54px`)**: 좌측 공식 앱 아이콘(`24px`) + `슉쇽 시작 마법사` 타이틀 + 중앙 6단계 스텝 필(`1 시작` · `2 캡처·녹화` · `3 판서·확대` · `4 타이머·붙이기` · `5 단축키` · `6 준비 끝`, 완료 단계 체크 표시 및 클릭 이동) + 우측 `[나중에 설정창에서]`(재열람 시 숨김) + `✕` 닫기.
- **본문 스플릿 스테이지 (`502px`)**:
  - **좌측 실사진 스테이지 (`516px`, `53.75%`)**: `padding: 20px` 내부에 실사진 16:9 쇼케이스 + 라이브 프리뷰 배지 + 실전 1줄 팁을 담는다. 카드 배경은 설정 패널보다 한 톤 차분한 `--ink-stage-inset` (`#F0EFEA` / `#15161A`)을 사용해 시선 대비를 만든다.
  - **우측 설정·가이드 패널 (`444px`, `46.25%`)**: `padding: 22px 26px`, 카드 제목 + 1줄 설명 + 엄선된 핵심 설정 2~3개 + 인라인 단축키 칩을 배치한다. 모든 카드가 `502px` 안에 스크롤 없이 들어오는 것을 기본 목표로 하되, `general.textScale='large'`(`+2px`)를 위해 안전한 내부 스크롤(`overflow-y: auto`)을 허용한다.
- **하단 액션 독 (`64px`)**: 좌측 키보드 힌트(`← → 이동 · Enter 다음 · Esc 닫기`), 우측 `[이전]` + `[다음 →]` (카드 6: `[완료하고 트레이로]` + `[지금 첫 캡처 해 보기]`).

### 3.3 타이포그래피 & 대비 규격 (`Studio Graphite v5` 확장)
| 역할 | 글꼴 | 보통 (`normal`) | 크게 (`large`, `+2px`) | 행간 · 비고 |
|---|---|---|---|---|
| 카드 1 히어로 제목 | `Paperlogy` 600 | `28px` | `30px` | `-0.02em`, `line-height: 1.2` |
| 카드 2~6 제목 | `Paperlogy` 600 | `23px` | `25px` | `-0.015em`, `line-height: 1.25` |
| 리드 설명문 | `Freesentation` 400 | `14.5px` | `16.5px` | `line-height: 1.48`, `--ink-sub` |
| 설정 라벨 · 세그먼트 | `Freesentation` 600 | `14px` | `16px` | `word-break: keep-all` |
| 실전 팁 · 보조 설명 | `Freesentation` 400 | `13px` | `15px` | 최소 본문 `13px` 이상 보장 |
| 스텝 필 · 작은 배지 | `Freesentation` / `IBM Plex Mono` | `12px` | `14px` | 최소 텍스트 `12px` 하한 |
| 인라인 단축키 키캡 | `IBM Plex Mono` 500 | `12.5px` (높이 `28~30px`) | `14px` (높이 `32px`) | 클릭 시 녹화 대기 주황 링 |

---

## 4. 6장 카드 슬라이드 위자드 상세 명세 (전 기능 정독 기반)

### 4.1 전체 기능 선별 매트릭스 (핵심만 담고 피로도 차단)

| 카드 | Step ID | 다루는 슉쇽 기능 | 위자드 내 직접 설정 항목 (연결 키) | 인라인 단축키 설정 |
|---|---|---|---|---|
| **1** | `welcome` | 슉쇽 전체 정체성(캡처·녹화·판서·확대·타이머·붙이기) | `general.lang` · `general.theme` · `general.textScale` · `general.autostart` | — |
| **2** | `capture-record` | 찍기 3종(`F1`/`F2`), 주석·모자이크·캡처 붙이기, 화면 녹화(`F3`) | `capture.result` · `capture.quickMode` · `output.format` (`png`/`jpg`) · `capture.toastDuration` (`5s`/`off`) | `region` · `window` · `record` |
| **3** | `teach-stage` | 화면 정지 판서(`Alt+1`/`⌥1`), 10종 칠판(`Alt+3`/`⌥3`), 실시간 확대(`Alt+2`/`⌥2`) | `board.defaultTemplate` (대표 5종 실물 피커 + 자동 펜 색 안내) · `draw.shapeApply` · `draw.color` | `draw` · `zoom` · `board` |
| **4** | `studio-tools` | 교실 타이머 4종(`Alt+4`/`⌥4`), 클립보드 붙이기 7종(`Alt+5`/`⌥5`·`Alt+6`/`⌥6`) | `timer.defaultFace` (실물 베젤 4종) · `timer.defaultDurationSec` · `pin.theme` / `pin.themeMode` | `timer` · `pin` · `pinToggle` |
| **5** | `shortcuts` | 전역 단축키 충돌 감지, 3대 추천 프리셋, macOS Fn 키 점검, `?` 한 장 요약 | 추천 프리셋(`presentation`/`snipaste`/`lefthand`), macOS `F1~F3` 점검 | **핵심 8종 전역 단축키 인라인 녹화** |
| **6** | `ready` | macOS 권한 2종(조건부), 5초 라이브 첫 캡처 체험, 내 설정 요약 | macOS `perm.screen` · `perm.accessibility` (`resumeOnceStep=5`) | 요약 리캡 내 6종 키 확인 |

### 4.2 카드별 상세 설계

#### 카드 1 (`welcome`) · 반가워요, 슉쇽이에요
- **콘셉트**: 첫인상을 결정하는 *Studio Bento Showcase*.
- **좌측 스테이지**: Pinterest 스타일 2×2 실사진 벤토 콜라주(`guide-01-capture.webp`, `guide-04-draw.webp`, `guide-06-zoom.webp`, `guide-08-timer.webp`) 상단에 공식 앱 아이콘(`Shookshok-icon-256.png`)과 `"만든 이: 찰떡쌤 · 계정 없음 · 개인정보 수집 0"` 신뢰 배지를 배치. 각 타일은 마우스를 올리면 해당 기능의 한 줄 요약이 강조된다.
- **우측 설정·가이드**:
  1. **언어 (`general.lang`)**: `한국어` | `English` (누르는 즉시 마법사 전체 언어 전환)
  2. **화면 스타일 (`general.theme`)**: `시스템 따라` | `라이트` | `다크` (누르는 즉시 마법사 전체 테마 전환)
  3. **글자 크기 (`general.textScale`)**: `보통 (14px)` | `크게 (16px)` (누르는 즉시 `+2px` 실시간 확대 확인)
  4. **컴퓨터 켤 때 자동 준비 (`general.autostart`)**: 스위치 1개 (작업 표시줄/메뉴 막대 상주 설명 포함)

#### 카드 2 (`capture-record`) · 스마트 캡처 & 화면 녹화
- **좌측 스테이지**: 상단 3단 비주얼 탭(`[1. 범위 캡처]` `guide-01-capture.webp` · `[2. 표시·붙이기]` `guide-02-annotate.webp` · `[3. 화면 녹화]` `guide-03-record.webp`) 전환 + 하단 실전 팁 배너(*"커서 아래 표·버튼 자동 인식 · 휠로 범위 넓히기 · Alt/⌥로 미세 맞춤 · 녹화 중에도 판서·확대 겹쳐 설명 가능"*).
- **우측 설정·가이드**:
  1. **범위 확정 후 기본 동작 (`capture.result`)**: `클립보드 복사` | `파일 저장` | `복사 + 저장`
  2. **F2 빠른 캡처 대상 (`capture.quickMode`)**: `전체 화면` | `지금 쓰는 창` | `직접 창 고르기`
  3. **저장 파일 형식 & 완료 프리뷰**: `PNG 무손실` / `JPG 가볍게` (`output.format`) + `완료 프리뷰 카드` 토글 (`capture.toastDuration`: `5s` ↔ `off`)
  4. **인라인 단축키 설정(3종)**: `범위 캡처(F1)` · `빠른 캡처(F2)` · `화면 녹화(F3)` — 키캡을 클릭하면 바로 원하는 키로 녹화 변경.

#### 카드 3 (`teach-stage`) · 그리기 · 10종 칠판 · 실시간 확대
- **좌측 스테이지**: 3단 비주얼 탭(`[1. 화면 위 판서]` `guide-04-draw.webp` · `[2. 10종 칠판]` `guide-05-board.webp` · `[3. 실시간 확대]` `guide-06-zoom.webp`) + 좌측 하단 **라이브 칠판·펜 미리보기 바**(우측에서 선택한 칠판 썸네일과 펜 색상이 즉시 반영됨) + 실전 팁(*"확대 중 좌클릭 → 바로 그리기 · 우클릭 → 확대 복귀 · 칠판에서 W(흰)/K(어두운) 즉시 전환"*).
- **우측 설정·가이드**:
  1. **기본 칠판 대표 5선 (`board.defaultTemplate`)**: 실물 `.webp` 썸네일 5종(`white-dot` 도트 화이트 · `paper-grid` 모눈 노트 · `green-wood` 원목 칠판 · `black-slate` 블랙 슬레이트 · `blue-dot` 네이비 도트). 어두운 칠판 선택 시 `board.autoInkColor` 자동 고대비 펜 색 추천 안내 표시. *(나머지 5종은 설정 › 그리기·칠판에서 선택)*
  2. **0.5초 멈춤 도형 보정 (`draw.shapeApply`)**: `물어보고 바꾸기` | `바로 도형으로`
  3. **처음 펜 색 (`draw.color`)**: 6색 퀵 스워치(`R`, `Y`, `G`, `O`, `B`, `K`)
  4. **인라인 단축키 설정(3종)**: `화면에 그리기` · `실시간 확대` · `칠판 열기`

#### 카드 4 (`studio-tools`) · 교실 타이머 & 클립보드 붙이기
- **좌측 스테이지**: 2단 비주얼 탭(`[1. 교실 타이머 4종]` `guide-08-timer.webp` · `[2. 클립보드 붙이기 7종]` `guide-07-pin.webp`) + 하단 **선택 스타일 라이브 프리뷰 스트립**(선택한 타이머 실물 베젤 또는 노트 테마 색상 카드를 미리 표시) + 실전 팁(*"참고 이미지·문장·색상코드를 복사한 뒤 붙이기 키를 누르면 다른 창 위에 스티커처럼 떠 있어요"*).
- **우측 설정·가이드**:
  1. **기본 타이머 시계 (`timer.defaultFace`) + 기본 시간 (`timer.defaultDurationSec`)**: 실물 베젤 `.webp` 4종(`aperture` 어퍼처 · `flip` 스플릿 플립 · `vernier` 버니어 · `swiss` 스위스) 2×2 타일 + 기본 시간 칩(`3분` · `5분` · `10분`)
  2. **클립보드 붙이기 디자인 (`pin.theme` / `pin.themeMode`)**: 대표 4칩(`01 프로스티드 타호` · `02 옵시디언` · `03 버터 노트` · `파스텔 4종 순차 혼합`) — 혼합 모드 선택 시 `pin.themeMode='mix-sequential'` + `pin.mixPool=pastel4` 자동 적용
  3. **인라인 단축키 설정(3종)**: `타이머` · `클립보드 붙이기` · `붙인 항목 숨기기·보이기`

#### 카드 5 (`shortcuts`) · 내 손에 맞는 단축키 설정
- **좌측 스테이지**:
  1. **실시간 키 충돌 진단 배너**: 겹침이 0건이면 초록 상태 카드(`모든 단축키를 바로 쓸 수 있어요`), 다른 앱(예: Snipaste, PowerToys, 바탕화면 앱)과 겹치면 주황 경고 카드(앱명·겹친 키 목록·`[끄는 법]` 안내).
  2. **추천 단축키 묶음 3종 (`presets.json` 기반)**: `발표용 기본 (추천)` · `Snipaste 습관 (F3=붙이기)` · `한 손으로 왼손 (Alt+Q/W/E)` — 클릭 시 바뀔 키 목록 diff를 미리 보여 주고 `[적용]` / `[되돌리기]` 지원.
  3. **(macOS 전용) `F1~F3` 표준 기능 키 1초 점검 카드** + **모드 안 `?` 단축키 한 장 안내**.
- **우측 설정·가이드**:
  - **핵심 전역 단축키 8종 인라인 편집기**: `범위 캡처`, `빠른 캡처`, `화면 녹화`, `화면에 그리기`, `실시간 확대`, `칠판 열기`, `타이머`, `클립보드 붙이기`.
  - 아무 행의 키캡을 누르면 즉시 녹화 대기(`키를 누르세요 · Esc 취소 · Backspace 비우기`) 상태가 되며, 겹침 발생 시 흔들림 피드백 + 추천 키 3개를 원클릭 버튼으로 제시한다.

#### 카드 6 (`ready`) · 준비 끝! 바로 첫 캡처를 해 볼까요?
- **좌측 스테이지**:
  - **(macOS 권한 미허용 시 상단 우선 배치)** `화면 기록` + `손쉬운 사용` 2-in-1 권한 점검 카드(1초 주기 자동 감시, `[켜러 가기]` + `[다시 시작해서 확인]` — 클릭 시 `onboarding.resumeOnceStep = 5` 저장 후 재실행).
  - **(공통)** **5초 라이브 첫 캡처 체험 카드**(`createPracticeTracker` 계승): 코너 꺾쇠가 들어간 샘플 타겟 박스를 `F1` 또는 `[바로 찍어 보기]`로 캡처하면 즉시 초록 축하 카드로 전환되고, 다음 써 볼 키(`그리기`, `확대`, `칠판`)를 띄워 준다.
- **우측 설정·가이드**:
  - **내 스튜디오 설정 요약 리캡 카드**: 1~5단계에서 설정한 핵심 값(테마·글자·자동실행 / 캡처 동작·형식 / 기본 칠판·타이머·노트 / 확정된 핵심 단축키 6개)을 한눈에 요약(클릭 시 해당 카드로 바로 점프 수정 가능).
  - **재열람 안내 배지**: *"이 마법사는 처음 한 번만 열려요. 다시 보려면 **설정 › 사용 설명서**에서 언제든 열 수 있어요."*
  - 하단 주 CTA: **`[ 지금 첫 캡처 해 보기 ]`** (창 닫고 즉시 `capture.region` 실행) & 보조 CTA **`[ 완료하고 트레이로 ]`**.

---

## 5. 인라인 단축키 녹화 & 충돌 해결 계약
- **IPC 재활용**: 기존 `SettingsPage`/`ShortcutsPage`에서 검증된 3대 API를 그대로 재사용한다.
  1. `client.shortcutCapture(true | false)`: 키 녹화 대기 중 전역 핫키 훅이 내 입력을 가로채지 않도록 일시 일시정지.
  2. `client.previewShortcut(id, combo)`: 변경 전 OS·다른 앱·내부 슬롯 간 충돌 여부를 사전 점검.
  3. `client.setShortcut(id, combo)`: 실제 핫키 재등록 및 저장. 실패 시 사유(`reason`)와 추천 대체 키 최대 3개(`suggestions`) 반환.
- **추천 묶음 적용**: `packages/ink-ui/src/lib/shortcuts/presets.js`의 `planPresetApplyOrder()`와 `applyPreset()`을 그대로 호출해 순환 자리바꿈(`F3↔F4` 등) 시에도 임시 충돌 없이 안전하게 일괄 변경한다.

---

## 6. 사용 설명서(`HelpPage`) 재열람 일원화 & `GeneralPage` 정리
- **진입점 일원화**:
  - `HelpPage.svelte` 헤더 우측의 `[시작 마법사 다시 열기]`(기존 `general.startup.reviewBtn`)를 공식 재열람 경로로 유지·강조한다.
  - `GeneralPage.svelte`의 `general.startup.firstRun` 중복 행은 제거(또는 `사용 설명서로 이동` 딥링크로 단순화)하여 *"다시 열람은 사용 설명서에서"* 원칙을 코드와 UI 모두에서 일치시킨다.
  - `settingsSearch.js`의 `⌘K` 검색 색인에서 `'시작 마법사'`, `'초기 설정'`, `'온보딩'` 검색 시 `help` 탭 상단의 재열람 버튼으로 정확히 이동하도록 갱신한다.
- **재열람 모드(`replay = true`) 동작 차이**:
  - 카드 1~6 제한 없이 상단 스텝 필로 자유 이동 가능.
  - `onboarding.done` 상태는 이미 `true`이며 변경하지 않는다.
  - 상단에 `"재열람 모드 · 바꾼 설정은 바로 저장돼요"` 안내 칩을 표시하고, 카드 6 우측 상단에 `[닫기]`를 명확히 제공한다.

---

## 7. 에셋 재활용 & 번들 용량 예산
- 본 마법사는 신규 대형 이미지를 추가하지 않고 기존 앱 번들 자산을 100% 재활용한다:
  - 실사진 9종: `packages/ink-ui/src/lib/assets/guides/guide-01`~`09.webp` (이미 번들 내장, 기기 추가 용량 **0 KB**)
  - 칠판 썸네일 5종: `packages/ink-ui/src/lib/assets/boards/*-thumb.webp` (이미 번들 내장, 추가 **0 KB**)
  - 타이머 베젤 4종: `packages/ink-ui/src/lib/assets/timer/*.webp` (이미 번들 내장, 추가 **0 KB**)
  - 공식 앱 아이콘: `Shookshok-icon-256.png` (이미 번들 내장, 추가 **0 KB**)
- 모든 `<img>`에 `loading="lazy"`를 사용하지 않는다(`14-settings-and-guide-renewal.md §4.3 D-P2-8` 계승).

---

## 8. 구현 로드맵 (Phase 0~3)

| 단계 | 작업 내용 | 주요 대상 파일 |
|---|---|---|
| **Phase 0 (백엔드 1회성 보장)** | `settings.rs`에 `completedAtVersion`·`resumeOnceStep` 추가 및 `INTERNAL_RUNTIME_KEYS` 4종 편입, `service.rs` 구버전·손상복구 시 `done=true` 강제 보정, `lib.rs` `ink-wizard` 창 생성 및 `readonly` 억제 | `crates/ink-domain/src/settings.rs`, `crates/ink-app/src/service.rs`, `crates/tauri-plugin-screen-ink/src/lib.rs` |
| **Phase 1 (창 셸 & 상태 모델)** | `onboarding.js` 6장 스텝 모델 및 `resumeOnceStep` 처리, `apps/screen-ink/src/App.svelte`에 `view === 'wizard'` 분기 추가, `960×620` 창 레이아웃·테마·글자크기 즉시 연동 | `packages/ink-ui/src/lib/models/onboarding.js`, `apps/screen-ink/src/App.svelte` |
| **Phase 2 (6장 카드 UI & 단축키)** | `OnboardingWizard.svelte` 6장 스플릿 UI, 카드 1~4 핵심 설정 바인딩, 카드 5 프리셋·인라인 단축키 녹화기 연동, 카드 6 라이브 체험 & 설정 리캡, `onboarding.{ko,en}.json` 문구 완성 | `packages/ink-ui/src/lib/screens/OnboardingWizard.svelte`, `packages/ink-ui/src/lib/i18n/areas/onboarding.{ko,en}.json` |
| **Phase 3 (재열람 일원화 & QA)** | `HelpPage.svelte` 재열람 버튼 일원화, `GeneralPage.svelte` 중복 정리, `settingsSearch.js` 갱신, Windows(100%/125%/150% DPI) + macOS(권한 재시작 포함) 실기기·Playwright 검증 | `HelpPage.svelte`, `GeneralPage.svelte`, `settingsSearch.js` |

---

## 9. 인터랙티브 시안 & 시각 검증 결과

### 9.1 시안 산출물 및 2× Retina 렌더링 목록
- **인터랙티브 프로토타입**: [docs/mockups/onboarding-wizard-v1/index.html](../mockups/onboarding-wizard-v1/index.html)
- **Playwright 렌더·검증 스크립트**: [docs/mockups/onboarding-wizard-v1/render-pngs.mjs](../mockups/onboarding-wizard-v1/render-pngs.mjs)
- **한눈에 보기 시트 (8컷 2× Retina)**: [contact-sheet.png](../mockups/onboarding-wizard-v1/png/contact-sheet.png)
- **카드별 정식 PNG (11종)**:
  - `01-welcome.png` · `02-capture-record.png` · `03-teach-stage.png` · `04-studio-tools.png` · `05-shortcuts.png` · `06-ready.png`
  - 변형 검수: `dark-01-welcome.png` · `dark-04-studio-tools.png` · `dark-05-shortcuts.png` · `mac-06-ready.png` · `large-02-capture.png`

### 9.2 자동·시각 검증 통과 결과 (`node docs/mockups/onboarding-wizard-v1/render-pngs.mjs`)
- **번들 폰트 3종 로드 완료**: `Freesentation`, `Paperlogy`, `IBM Plex Mono`
- **콘솔/페이지 에러**: `0`건 · **깨진 이미지**: `0`건
- **가로 오버플로**: `0`건 (`960×620` 위자드 프레임 및 `1040×700` 뷰포트 전수)
- **일반 배율 세로 클리핑**: `0`건 (6장 전 카드 스크롤 없이 한 화면 완주, `large +2px` 모드 정상 대응)
- **시각 육안 검수**: 라이트/다크 스튜디오 대비, 실사진 9종·칠판 5종·타이머 베젤 4종 무결점 확인 완료.
