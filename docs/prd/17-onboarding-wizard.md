# 17. 시작 마법사(First-Run Setup Wizard) 고도화 PRD (v2 · Studio Craft Editorial)

- **문서 상태**: **v2.0 마스터 설계서** (`1000×640` 독립 스플릿 위자드 · `settings-v6` Studio Craft 통합 · 실사용 사진 기반 · GPU 감성 모션 · 초기 1회 절대 보장)
- **작성일**: `2026-12-01` (v1 초안 기반 5대 심미·논리·가독성 전면 고도화)
- **연관 문서**: [10-design-system.md](10-design-system.md) · [12-update-and-release.md](12-update-and-release.md) · [13-function-keys.md](13-function-keys.md) · [14-settings-and-guide-renewal.md](14-settings-and-guide-renewal.md) · [17-settings-polish-v6.md](17-settings-polish-v6.md)
- **연동 시안**: [onboarding-wizard-v2/index.html](../mockups/onboarding-wizard-v2/index.html) *(v1 비교 참조: [onboarding-wizard-v1/index.html](../mockups/onboarding-wizard-v1/index.html))*

---

## 1. 배경 · v1 시안 진단 · 목표(`G1`~`G6`) · 비목표

### 1.1 현행(`FirstRunSheet.svelte`) 및 v1 초안 자기 비판
현행 앱의 첫 실행 시트([FirstRunSheet.svelte](../../packages/ink-ui/src/lib/screens/FirstRunSheet.svelte))는 `540px` 소형 다이얼로그에 `11.5~13px` 소형 글자, 아이콘 3개 나열, 읽기 전용 단축키 3개만 담아 **전체 기능 포괄성과 첫인상 완성도가 낮았다**. 이에 v1 시안(`960×620`)을 거쳐 5가지 구조적 개선점을 도출해 v2(`1000×640`)에서 근본적으로 해결한다.

| 개선 축 | 현행 (`FirstRunSheet.svelte`) | v1 초안 (`960×620`) | **v2 확정안 (`1000×640` Studio Craft Editorial)** |
|---|---|---|---|
| **시선 분산 (박스 수)** | 모달 위 카드+박스 혼재 | 카드당 박스 **8~9개** (상단 6필 + 설명카드 + 팁박스 + 3타일) | **박스 2개 원칙**: 좌측 갤러리 뷰포트 + 우측 단일 `Inset Divider` 설정 그룹 |
| **시각 위계 · 아이콘** | 단색 아이콘 3개 | 주황 영어 대문자 Eyebrow + 아이콘 부재 | **`settings-v6` 3단계 위계** (`36×36` 스퀘어클 타일 + `Paperlogy 700` 제목 + 1줄 부제) |
| **타이포그래피** | `20 / 13 / 11.5px` | `Paperlogy 600` (Bold 미포함) · 어미 혼용 | **`Paperlogy 700 Bold` + `Freesentation` + `IBM Plex Mono`** · 최소 `12px` · 어미 통일 |
| **실사진 현실감** | 실사진 0장 | 도식형 가이드 카드(`guide-*.webp`) 위주 | **실제 앱 실행 캡처(`raw/1.0.0/ko/*.png`) 전면 적용** + 16:9 풀블리드 무잘림 프레임 |
| **감성 모션** | 220ms scale 1종 | 정적 전환 위주 (`260ms` 단순 slide) | **방향성 공간 패럴랙스 + 우측 스태거 + 사진 렌즈 안착 + 브리딩 링 + SVG 체크 드로우** |
| **초기 1회 보장** | 구버전 누락·파일 복구·`readonly` 허점 | 도메인 키 설계 초안 | **3계층 Rust 상태 머신(`StartupWizardTrigger`) + `Commit-on-Open` + `INTERNAL_RUNTIME_KEYS`** |

### 1.2 목표 (`G1`~`G6`)
- **`G1` (시선 분산 0 · 스튜디오 수준의 정갈함)**: 한 카드에 불필요한 테두리 박스와 장식 배지를 걷어내고, **좌측 실사용 사진 뷰포트**와 **우측 단일 설정 그룹 + 프레임리스 키 레일**로 시선 흐름을 `좌(체감) → 우(선택) → 하단(다음)`으로 단일화한다.
- **`G2` (초기 실행 1회 절대 보장 & 업데이트 영구 비재노출)**: 최초 설치 실행(무파일·쓰기 가능) 1회만 자동 실행되며, 업데이트·재실행·설정 가져오기·전체 초기화·손상 복구·읽기 전용 환경에서는 **절대 자동 재오픈하지 않는다**.
- **`G3` (`settings-v6`와 100% 일관된 폰트 · 아이콘 · 은은한 색상)**: `Paperlogy 700/600` + `Freesentation 400/500/600` + `IBM Plex Mono 400/500/600` 폰트 스택과 `36×36` 무채색 스퀘어클 타일, `AI Slop 0%` 은은한 웜 스톤/포슬린 표면 계층을 공유한다.
- **`G4` (세련된 감성 모션 코레오그래피)**: 카드 전환, 실사진 교차, 키캡 입력, 첫 캡처 완료 순간마다 GPU 가속 기반의 절제된 물리 모션을 적용해 손에 감기는 완성도를 만든다.
- **`G5` (실사용 사진 고도화 & OS 적응형 에셋)**: 실제 수업·발표 화면 위에서 동작하는 슉쇽 캡처·판서·칠판·확대 실사진을 사용하고, 녹화·타이머·붙이기 실사 촬영 자동화 파이프라인을 포함한다.
- **`G6` (피로도 없는 핵심 편의 설정 + 인라인 단축키 + 사용 설명서 재열람 일원화)**: 카드당 핵심 설정 2~3개만 배치하고, 재열람은 `설정 › 사용 설명서` 상단 `[시작 마법사 다시 열기]`로 단일화한다.

### 1.3 비목표 (의도적 제외 목록)
| 제외 영역 | 위자드 미포함 세부 항목 | 위임 메뉴 (`SettingsWindow`) |
|---|---|---|
| 화면 녹화 세부 | 비트레이트 계수, `1080p/720p` 상한, `30/60fps`, 마이크 장치 선택 | `02 화면 녹화` |
| 파일·저장 고급 | 파일명 패턴 토큰(`{yyyy}-{MM}-{dd}_{n}`), 날짜 하위 폴더, `1×` 배율, 기록 상한 | `07 파일·저장` |
| 판서·확대 고급 | 손떨림 강도, 8색 세부 굵기 슬라이더, 커서 강조 5종 타일, 공유 호환 모드 | `03 그리기·칠판`, `04 화면 확대` |
| 타이머 19키 세부 | 제목·설명 배율/정렬, 틱 9·예고 5·종료 5 음원 드롭다운 | `06 타이머` |
| 클립보드 붙이기 고급 | 종류별 테마 배정, 혼합 풀 다중 선택, 이미지 프레임, Windows 창 항상 위 | `05 클립보드 붙이기` |
| 전체 67개 단축키 | 모드 내 52개 단축키, 보조 슬롯(`last`/`active`/`delay`/`restore`) | `08 단축키` |

---

## 2. 초기 실행 1회 트리거 & 업데이트 영구 비재노출 아키텍처 (로직 극대화)

### 2.1 현행 코드 허점 감사 결과
1. **`service.rs:308-340` 구버전 누락/손상 복구 허점**: `loaded.file`이 `Some`일 때 구버전 설정 파일에 `onboarding.done` 키가 없거나 `LoadError`로 기본값 복구되면 `onboarding.done`이 `false`로 남아 업데이트/복구 후 위자드가 재팝업될 수 있다.
2. **`settings.rs:313-319` `INTERNAL_RUNTIME_KEYS` 누락**: `onboarding.*` 키가 내보내기/가져오기 제외 목록에 없어 기기 간 설정 JSON 공유 시 온보딩 상태가 오염될 수 있다.
3. **`lib.rs:4646-4649` macOS 권한 재시작 충돌**: 창을 열자마자 `onboarding.done = true`를 저장해 버려 macOS에서 화면 기록 권한을 켠 뒤 `[다시 시작해서 확인]`(`app.relaunch`)을 눌렀을 때 카드 6으로 자동 복귀할 근거가 사라진다.
4. **`readonly` 무한 팝업 위험**: 학교 공용 PC의 읽기 전용 폴더에서는 `onboarding.done = true` 저장이 실패하므로 매 실행마다 첫 실행으로 오판할 위험이 있다.

### 2.2 3계층 Rust 상태 머신 계약

#### ① 도메인 스키마 (`crates/ink-domain/src/settings.rs`)
| 키 경로 | 규칙 (`Rule`) | 기본값 | 역할 및 불변식 |
|---|---|---|---|
| `onboarding.done` | `Rule::Bool` | `false` | 최초 1회 자동 실행 완료 여부. **창 생성 직전 `true` 원자 저장(`Commit-on-Open`)**. |
| `onboarding.step` | `Rule::IntRange(0, 5)` | `0` | 마지막 탐색 카드 인덱스(0~5). 기존 `IntSet(&[0..4])` 확장. |
| `onboarding.completedAtVersion` | `Rule::Text(32)` | `""` | 최초 실행 완료 버전(진단 참고용). **업데이트 재오픈 비교 조건으로 절대 사용 금지.** |
| `onboarding.resumeOnceStep` | `Rule::IntRange(-1, 5)` | `-1` | macOS 화면 기록 권한 허용 후 `[다시 시작]` 시에만 `5` 기록 → 다음 1회 기동에서 읽고 즉시 `-1` 소거. |

- **`INTERNAL_RUNTIME_KEYS` 4종 편입**:
  `["onboarding.done", "onboarding.step", "onboarding.completedAtVersion", "onboarding.resumeOnceStep"]`를 `INTERNAL_RUNTIME_KEYS`에 추가한다.
  - `export_file()` 시 자동 제외되어 타 PC 설정 이식 오염을 차단한다.
  - `applyImport()` 및 `reset_all()` 시 `preserve_internal_runtime_from()`으로 현재 기기의 `onboarding.done = true`가 자동 보존된다.

#### ② 서비스 판정 열거형 (`crates/ink-app/src/service.rs`)
```rust
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StartupWizardTrigger {
    /// 신규 무파일 설치 & 쓰기 가능(최초 1회)
    FreshInstall,
    /// macOS 화면 기록 권한 후 1회 한정 재시작 복귀
    ResumeOnce(u8),
    /// 일반 재실행 · 업데이트 · 손상 복구 · 읽기 전용 -> 조용히 트레이 대기
    Silent,
}
```
- **판정 우선순위 (`InkService::new` 내 단 한 번 결정)**:
  1. `loaded.file.is_none()`인 경우:
     - `readonly == true` → `Silent` (무한 재팝업 차단)
     - `readonly == false` → **`FreshInstall`**. 즉시 `onboarding.done = true`, `onboarding.completedAtVersion = version`을 디스크에 저장한 뒤 위자드 오픈.
  2. `loaded.file.is_some()`인 경우 (정상 로드 · 구버전 마이그레이션 · `LoadFailedReset` 모두 포함):
     - `onboarding.done`이 `false`이면 **강제 `true`로 보정**하고 `!readonly`일 때 저장한다. (**업데이트 후 100% 비재노출 보증**)
     - `resume_step = onboarding.resumeOnceStep`가 `0..=5`이고 `!readonly`이면 즉시 `-1`로 초기화 저장한 뒤 `ResumeOnce(resume_step as u8)` 반환.
     - 그 외 모든 경우 → **`Silent`**.

#### ③ Tauri 창 생명주기 (`crates/tauri-plugin-screen-ink/src/lib.rs`)
- **독립 창 라벨**: `pub const WIZARD: &str = "ink-wizard";`
- **URL 분기**:
  - `FreshInstall`: `index.html?view=wizard&step=0`
  - `ResumeOnce(s)`: `index.html?view=wizard&step={s}&resume=1`
  - `HelpPage` 재열람(`wizard.open`): `index.html?view=wizard&replay=1` (초기화 없음, 기존 `ink-wizard`가 열려 있으면 포커스만 이동)
- **`SingleInstance` 연동**: 위자드가 떠 있는 동안 앱 중복 실행 시 트레이 대신 `ink-wizard`를 최상단 포커스한다.
- **안전 훅 정리**: `ink-wizard` 창이 `CloseRequested` 또는 `Destroyed`될 때 `service.set_capturing_keys(false)`를 무조건 호출해 단축키 녹화 중 강제 종료 시 전역 핫키가 잠긴 채 남지 않게 보장한다.

### 2.3 7대 시나리오 & 4대 배포 채널 검증 매트릭스

```mermaid
flowchart TD
    S["앱 시작 (InkService::new)"] --> F{"loaded.file 존재?"}
    F -- "아니오 (신규)" --> RO{"readonly?"}
    RO -- "예" --> SIL["Silent (트레이 대기)"]
    RO -- "아니오" --> FR["Commit-on-Open:\ndone=true, completedAtVersion 저장\n→ ink-wizard(카드 1) 오픈"]
    F -- "예 (기존/업데이트/손상복구)" --> FIX["onboarding.done = true 강제 보정"]
    FIX --> RS{"resumeOnceStep >= 0?"}
    RS -- "예 (macOS 권한 재시작 1회)" --> RST["resumeOnceStep = -1 즉시 소거\n→ ink-wizard(카드 6) 1회 복귀"]
    RS -- "아니오" --> SIL
    H["설정 › 사용 설명서\n[시작 마법사 다시 열기]"] --> RP["ink-wizard?replay=1\n(현재 설정·단축키 유지)"]
```

| 배포 채널 / 상황 | 설정 유지 경로 | 기동 시 `loaded.file` | 결과 |
|---|---|---|---|
| **Windows Store (MSIX)** 신규 설치 | `%LOCALAPPDATA%\Packages\...\settings.json` | `None` | **1회 자동 오픈** |
| **Windows Store (MSIX)** 업데이트 | 동일 가상 패키지 경로 보존 | `Some` | **미표시 (`Silent`)** |
| **Windows NSIS `.exe`** 인앱 업데이트 | `%APPDATA%\Shookshok\settings.json` | `Some` | **미표시 (`Silent`)** |
| **Windows Portable ZIP** 덮어쓰기 | 실행 폴더 `data\settings.json` | `Some` | **미표시 (`Silent`)** |
| **macOS `.app.zip` / `.dmg`** 교체 | `~/Library/Application Support/...` | `Some` | **미표시 (`Silent`)** |
| **macOS 화면 기록 권한 후 재시작** | `resumeOnceStep = 5` → `-1` | `Some` | **카드 6으로 1회 복귀** |
| **사용 설명서에서 다시 열기** | `wizard.open` (`replay=1`) | 무관 | **재열람 모드 오픈** |

---

## 3. 일관된 감성 타이포그래피 & 폰트 선정 상세 계획

### 3.1 폰트 패밀리 선정 근거 (`settings-v6` 정본 완전 일치)
전체 앱(`SettingsWindow v6`, `TrayPopover`, `TimerWindow`)과 이질감 없이 고급스러운 에디토리얼 인상을 주기 위해 아래 3종 로컬 번들 폰트를 확정한다.

| 역할 | 폰트 | 웨이트 | 크기 (`normal` / `large`) | 자간 / 줄높이 | 선정 및 가독성 근거 |
|---|---|---|---|---|---|
| **카드 1 히어로 제목** | `Paperlogy` | **700 Bold** | `26px` / `28px` | `-0.025em` / `1.20` | 단정한 기하학적 자소와 안정적인 받침 구조로 첫인상 헤드라인의 힘 확보 (`Paperlogy-7Bold.woff2` 165KB 번들 편입) |
| **카드 2~6 제목 · 브랜드** | `Paperlogy` | **700 Bold** / 600 | `22px` / `24px` · `14px` | `-0.022em` / `1.22` | 우측 `36×36` 아이콘 타일과 시각적 무게 균형 (`settings-v6` `PageHeader`와 1:1 통일) |
| **라벨 · 세그먼트 · 버튼** | `Freesentation` | **500 Medium** / 600 | `14px` / `16px` | `-0.004em` / `1.36` | 네모틀 바탕의 높은 속공간 비율로 Windows ClearType 및 macOS Retina 모두에서 소형/중형 가독성이 최상급 |
| **부제 · 설명 · 캡션** | `Freesentation` | **400 Regular** | `13px` / `15px` *(최소 `12px`)* | `-0.003em` / `1.45` | 긴 한글 문장에서도 눈의 피로가 적은 중립적 산세리프 |
| **키캡 · 숫자 · 단축키** | `IBM Plex Mono` | 400 · **500** · 600 | `12.5px` / `14px` | `tabular-nums` | `F1`, `Alt+1`, `3분` 등 수치·키 조합의 고정폭 정렬 및 `⌥⌘⇧` 시스템 폴백 안정성 |

- **광학 메트릭 보정 (`fonts.css` 동일 적용)**:
  - `Freesentation`: `size-adjust: 105.15%; ascent-override: 92.43%; descent-override: 21.69%; line-gap-override: 0%;`
  - `Paperlogy` (500·600·**700**): `size-adjust: 97.2%; ascent-override: 100.89%; descent-override: 22.57%; line-gap-override: 0%;`
- **문구 톤 & 길이 규약 (`17-settings-polish-v6.md §3.1` 계승)**:
  - 카드 부제·행 설명은 **1줄 26자 이내**의 간결·정제된 문구로 작성하며, 한 화면에 중점(`·`)이 과도하게 겹치지 않게 절제한다.
  - v1의 장식용 영어 대문자 Eyebrow(`• STEP 01 · STUDIO SETUP`)는 시선 분산 요인이므로 **완전 제거**한다.

---

## 4. 시선 분산 소거 · 은은한 색상 표면 · 정밀 아이콘 (`AI Slop 0%`)

### 4.1 은은한 표면 계층 토큰 (Porcelain & Linen Light / Deep Matte Dark)
| 토큰 | 라이트 (Studio Craft) | 다크 (Obsidian Matte) | 용도 |
|---|---|---|---|
| `--ink-stage-bg` | `#E6E5DF` | `#0B0C0E` | 창 밖 스튜디오 배경 |
| `--ink-gallery-bg` | `#F3F2ED` *(웜 리넨 스톤)* | `#141519` *(딥 시네마 매트)* | 좌측 실사진 갤러리 면 |
| `--ink-panel-bg` | `#FAFAF8` *(포슬린 화이트)* | `#1B1C21` *(소프트 슬레이트)* | 우측 제어 패널 바탕 |
| `--ink-group-bg` | `#FFFFFF` | `#23242B` | 단일 설정 그룹 표면 |
| `--ink-raised` | `#F5F5F1` | `#2A2C34` | 호버·보조 타일 면 |
| `--ink-text` / `--ink-sub` | `#141416` / `#5E5E63` | `#F7F8FA` / `#9AA0AB` | 주 텍스트 / 보조 텍스트 (4.5:1 이상) |
| `--ink-divider` | `rgba(15, 23, 42, 0.065)` | `rgba(255, 255, 255, 0.075)` | **Inset Divider (`left: 16px; right: 16px`)** |
| `--ink-accent` / `--ink-accent-icon` | `#FF9F0A` / `#C46B00` | `#FF9F0A` / `#FF9F0A` | **화면당 ≤ 2곳** (선택 테두리·스위치·충돌) |

### 4.2 시선 분산 소거 5대 규칙
1. **상단 진행 레일**: 6개의 텍스트 알약 대신 **6개 얇은 세그먼트 바**(`4px` 높이, 현재 카드만 `36px` 먹색 확장 + 호버 툴팁 + 좌측 `"1 / 6 · 반가워요"` 단일 레이블)로 시각 잡음을 80% 줄인다.
2. **좌측 단일 뷰포트**: 탭 + 실사진 + 설명박스 + 팁박스 **4중 박스 적층을 폐지**하고, `[슬림 세그먼트] → [16:9 실사용 사진 프레임] → [프레임리스 1줄 캡션]`만 남긴다.
3. **우측 단일 그룹**: `36×36` 스퀘어클 헤더 타일(`--ink-tile-bg`, `--ink-tile-shadow`) + `Paperlogy 700 22px` 제목 + 1줄 부제 아래, **단 하나의 `Inset Divider` 설정 그룹**만 둔다.
4. **프레임리스 인라인 키 레일**: 카드 2~4 하단 단축키 3종은 별도 카드/상자 없이 **얇은 상단 구분선 위의 투명 3열 키 레일**로 배치해 박스 중첩을 0건으로 유지한다.
5. **AI Slop 0% 정밀 아이콘 매핑**:
   - 카드 1: 공식 `AppIcon` (`24px`) · 카드 2: `region` (커스텀) · 카드 3: `draw` (커스텀) · 카드 4: `timer` (커스텀) · 카드 5: `shortcuts` (커스텀) · 카드 6: `shield-check` (Lucide 24px 1.65px).
   - 원색 무지개 아이콘 타일·이모지·스파클·장식용 그라데이션 배너를 전면 금지한다.

---

## 5. 감성 모션 & 마이크로 인터랙션 세부 스펙 (Motion Choreography)

모든 애니메이션은 GPU 합성 속성(`transform`, `opacity`, `stroke-dashoffset`)만 사용하고, `prefers-reduced-motion: reduce`에서는 즉시 상태 전환 또는 `120ms` 투명도 페이드로 안전 대체한다.

| # | 모션 장면 | 타이밍 · 커브 (`svelte/motion` / CSS) | 동작 세부 사양 | 줄임 모드 |
|---|---|---|---|---|
| **M1** | **카드 공간 패럴랙스 전환** | `360ms cubic-bezier(0.22, 1, 0.36, 1)` | 좌측 갤러리는 `translateX(±20px)` + 미세 투명도, 우측 패널은 `translateX(±32px)`로 미세한 시차(parallax)를 두고 미끄러짐 | `120ms` 페이드만 |
| **M2** | **우측 콘텐츠 순차 안착 (Stagger)** | 헤더 `0ms` · 그룹 `+40ms` · 키 레일 `+80ms` (`260ms ease-out`) | 카드 전환 시 우측 3요소가 `translateY(6px → 0)`으로 물 흐르듯 안착해 눈이 자연스럽게 위→아래로 흐름 | 스태거 없음 |
| **M3** | **실사용 사진 크로스페이드 & 렌즈 안착** | `300ms cubic-bezier(0.2, 0.8, 0.2, 1)` | 좌측 서브탭 전환 시 새 사진이 `opacity 0→1`, `scale(1.022 → 1)`로 카메라 렌즈 초점이 맞듯 선명하게 안착 | 즉시 교체 |
| **M4** | **진행 레일 & 세그먼트 슬라이딩** | `220ms cubic-bezier(0.25, 0.9, 0.35, 1)` | 상단 6칸 진행 바 폭(`16px ↔ 36px`)과 세그먼트 활성 알약이 부드럽게 신축·이동 | 즉시 전환 |
| **M5** | **물리 키캡 인터랙션** | 누름 `60ms` · 대기 `1.6s` 브리딩 · 오류 `180ms` 흔들림 | 클릭 시 `translateY(1px)` 눌림, 녹화 대기 시 주황 포커스 링 호흡(`opacity 1↔0.45`), 충돌 시 `±3px` 좌우 진동 | 고정 테두리 + 문구 |
| **M6** | **테마 · 글자 크기 실시간 전환** | `220ms ease` (`background-color`, `color`, `border-color`) | 카드 1에서 라이트/다크·글자 크기 클릭 시 창 전체 표면이 부드럽게 전환 | 즉시 전환 |
| **M7** | **첫 캡처 완료 SVG 체크 드로우** | `420ms cubic-bezier(0.16, 1, 0.3, 1)` | 카드 6 연습 완료 시 원형 배지 + 체크 패스(`stroke-dashoffset`)가 그려지며 축하 카드 등장 | 즉시 체크 표시 |

---

## 6. 실사용 사진 고도화 & OS 적응형 에셋 파이프라인

### 6.1 카드별 실사용 사진 매핑 (16:9 풀블리드 무잘림)
실제 슉쇽 v1.0.0 이상 동작 화면([docs/store/raw/1.0.0/ko/](../store/raw/1.0.0/ko/))을 중심으로, 16:9 프레임 안에 **상단 다크 섬·모자이크·돋보기·하단 플로팅 툴바가 1px도 잘리지 않도록** 배치한다.

| 카드 | 탭 / 슬롯 | 사용 에셋 (v2 시안) | 포컬 포인트 · 보여 주는 실제 가치 |
|---|---|---|---|
| **1** | 비대칭 3컷 갤러리 | `01-smart-capture.png` (상단 와이드) + `02-screen-draw.png` + `03-live-zoom.png` | 스마트 영역 인식 돋보기 + 수학 그래프 실시간 판서 + 실시간 확대 `×2.5` 다크 섬을 한눈에 전달 |
| **2** | 탭 1: 스마트 캡처 | `01-smart-capture.png` | 표 행 자동 인식 + 주황 코너 꺾쇠 + 픽셀 돋보기 + `#FFFFFF` 색상 복사 힌트 |
| **2** | 탭 2: 표시 · 붙이기 | `04-quick-capture-card.png` | 모자이크 개인정보 가림 + 빨간 화살표 + 하단 캡처 주석 플로팅 툴바 |
| **2** | 탭 3: 화면 녹화 | `guide-03-record.webp` *(실사 촬영 교체 대상 #1)* | 빨간 점선 녹화 영역 + 상단 다크 경과/중지 섬 + 분당 예상 용량 |
| **3** | 탭 1: 화면 위 판서 | `02-screen-draw.png` | 화면 멈춤 위 수식·형광펜·화살표 판서 + 하단 투명 유리 툴바 + 우측 하단 미니맵 |
| **3** | 탭 2: 10종 칠판 | `05-whiteboard.png` | 깨끗한 칠판 + 상단 다크 섬(`W·K 바탕`) + 하단 판서 툴바 |
| **3** | 탭 3: 실시간 확대 | `03-live-zoom.png` | 움직이는 표를 `×2.5`로 확대한 상태 + `Alt+1` 멈추고 그리기 다크 섬 + 우측 하단 위치 지도 |
| **4** | 탭 1: 교실 타이머 | `guide-08-timer.webp` *(실사 촬영 교체 대상 #2)* | 어퍼처·플립·버니어·스위스 4종 실물 시계 페이스 |
| **4** | 탭 2: 클립보드 붙이기 | `guide-07-pin.webp` *(실사 촬영 교체 대상 #3)* | 타호·옵시디언·버터·스튜디오 등 7종 노트 디자인 |

### 6.2 실사 촬영 자동화 파이프라인 세부 계획 (`scripts/capture-wizard-photos.mjs`)
Phase 2 구현 전에 `guide-03/07/08` 및 영문(`en`)·macOS(`mac`) 변형까지 실제 앱 창 캡처로 통일한다.
1. **촬영 대상 8종 × OS 2종 × 언어 2종**:
   - `raw/1.0.0/{ko,en}/01~05`의 5종은 기존 실제 실행 스크린샷을 `1280×720` WebP(`cwebp -q 86 -m 6`)로 경량 리사이즈해 번들(`packages/ink-ui/src/lib/assets/wizard/`).
   - 미보유 3종(**화면 녹화 중 Red Frame + Island**, **타이머 어퍼처/플립 실제 데스크톱 위젯**, **클립보드 붙이기 버터 노트 + 스튜디오 창 실제 떠 있는 화면**)은 `docs/store/capture` 데모 HTML 위에 실제 Tauri/Playwright 컴포넌트를 띄워 동일 규격(`1280×720`, 개인정보 0%)으로 촬영한다.
2. **번들 용량 & 성능 예산**:
   - WebP `q=86` 기준 장당 `35~55 KB`, 8장 합계 `≤ 420 KB` (모바일/데스크톱 인스톨러 증가 `0.4 MB` 미만).
   - `<OnboardingWizard>` 마운트 시 8장의 URL을 `new Image().decode()`로 백그라운드 프리로드해 탭/카드 전환 지연 `0ms` 달성 (`loading="lazy"` 절대 금지).

---

## 7. 6장 카드 상세 명세 & 인터랙티브 로직 (1000 × 640 px)

### 7.1 창 골격 및 비율 (`1000 × 640 px`)
- **상단 크롬 (`52px`)**: 공식 아이콘(`20px`) + `슉쇽` + `1 / 6 · 반가워요` 현재 위치 레이블 | 중앙 **6칸 아키텍처 진행 레일** | 우측 `[건너뛰기]`(재열람 시 숨김) + `✕`.
- **본문 스플릿 (`526px`)**:
  - **좌측 갤러리 (`532px`, `padding: 20px 22px`)**: 16:9 실사용 사진(`488×274px`) 중심의 여유로운 여백.
  - **우측 Studio Craft 패널 (`468px`, `padding: 20px 26px 16px`)**: `36×36` 스퀘어클 타일 헤더 + 단일 `Inset Divider` 그룹 + 하단 프레임리스 키 레일.
- **하단 독 (`62px`)**: 좌측 키보드 내비 힌트(`← → 이동 · Enter 다음 · Esc 닫기`) · 우측 `[← 이전]` + `[다음 →]`.

### 7.2 카드별 기능·설정·가이드 요약
1. **카드 1 · 반가워요, 슉쇽이에요 (`welcome`)**:
   - 좌측: 비대칭 3컷 실사용 사진 갤러리(스마트 캡처 · 화면 판서 · 실시간 확대) + 하단 1줄(`"만든 이 찰떡쌤 · 계정 없음 · 인터넷 없이 내 PC에서만 동작"`).
   - 우측: 단일 그룹 4행 — `언어(한국어/English)`, `화면 테마(시스템/라이트/다크)`, `글자 크기(보통 14px/크게 16px)`, `컴퓨터 켤 때 자동 준비(토글)`. 클릭 즉시 창 전체 반영.
2. **카드 2 · 스마트 캡처 & 화면 녹화 (`capture-record`)**:
   - 좌측: 3탭(`범위 캡처` · `표시·붙이기` · `화면 녹화`) 16:9 실사진 + 선택 설정 연동 1줄 캡션.
   - 우측: 단일 그룹 3행 — `확정 시 기본 동작(복사/저장/둘 다)`, `F2 빠른 캡처 대상(전체/지금 창/창 고르기)`, `저장 형식·완료 프리뷰(PNG/JPG + 토글)` + 하단 프레임리스 키 레일(`범위 캡처`, `빠른 캡처`, `화면 녹화`).
3. **카드 3 · 그리기 · 칠판 · 실시간 확대 (`teach-stage`)**:
   - 좌측: 3탭(`화면 위 판서` · `10종 칠판` · `실시간 확대`) 16:9 실사진 + 선택 칠판·펜 색 라이브 인디케이터 1줄.
   - 우측: 단일 그룹 3행 — `기본 칠판 대표 5선(도트 화이트·모눈·원목·슬레이트·네이비 도트, 자동 고대비 펜 포함)`, `0.5초 정지 도형 보정(묻고/바로)`, `기본 펜 색(6색)` + 하단 프레임리스 키 레일(`그리기`, `실시간 확대`, `칠판`).
4. **카드 4 · 타이머 & 클립보드 붙이기 (`studio-tools`)**:
   - 좌측: 2탭(`교실 타이머 4종` · `클립보드 붙이기 7종`) 16:9 실사진 + 선택 시계·노트 프리뷰 칩 1줄.
   - 우측: 단일 그룹 2행 — `기본 타이머 시계(4종 베젤) & 기본 시간(3·5·10분)`, `붙이기 노트 스타일(타호·옵시디언·버터·파스텔 4종 혼합)` + 하단 프레임리스 키 레일(`타이머`, `붙이기`, `숨기기`).
5. **카드 5 · 내 손에 맞는 단축키 (`shortcuts`)**:
   - 좌측: 실시간 충돌 상태 배너(0겹침 초록 / 충돌 시 앱명·겹친 키·`[겹침 피하기]`) + 단일 그룹 **추천 묶음 3종(`발표용 기본` · `캡처 중심` · `한 손으로(왼손)`)** + (macOS) `F1~F3` 안내 / `?` 한 장 요약.
   - 우측: **핵심 전역 단축키 8종 인라인 녹화 그룹** (클릭 시 브리딩 링 대기, `Esc` 취소, `Backspace` 비우기, 충돌 시 180ms 흔들림 + 추천 키 3개 원클릭).
6. **카드 6 · 준비 끝! 첫 캡처 체험 (`ready`)**:
   - 좌측: (macOS 권한 미허용 시 상단 2-in-1 권한 점검 카드 + `[다시 시작]`) + **5초 첫 캡처 체험 카드**(완료 시 SVG 체크 패스 드로우 애니메이션 + 다음 써 볼 키 칩).
   - 우측: **클릭 점프 가능한 내 설정 요약 그룹**(각 행 클릭 시 해당 카드로 바로 되돌아가 수정 가능) + 프레임리스 1회성/사용 설명서 재열람 안내 + 최종 CTA(`[완료하고 트레이로]`, `[지금 첫 캡처 해 보기]`).

### 7.3 인터랙티브 안전 로직 강화
- **인라인 키 녹화 훅 생명주기**: 카드 2~5에서 키캡을 눌러 녹화 대기에 진입하면 `client.shortcutCapture(true)`를 호출하고, ① 키 확정, ② `Esc` 취소, ③ 다른 카드로 이동, ④ 창 포커스 상실(`blur`), ⑤ 창 닫기 중 어느 하나라도 발생하면 **즉시 `client.shortcutCapture(false)`를 복구**한다.
- **재열람 경로 일원화**: `HelpPage.svelte` 상단 우측 `[시작 마법사 다시 열기]`를 유일한 공식 진입점으로 두고(`GeneralPage` 중복 버튼 제거), `settingsSearch.js`의 `⌘K` 검색 결과도 `help` 탭 상단 버튼으로 안내한다.
- **소형 화면·고배율 클램프**: `1366×768 @ 125%` 등 가용 작업 영역(`availWidth`, `availHeight`)이 `1000×640`보다 좁으면 작업 영역의 **92% 이내**로 창 크기를 자동 축소하고(`min 820×560`), 우측 패널은 안전 스크롤을 허용한다.

---

## 8. 단계별 상세 구현 계획 (Phase 0~4)

| Phase | 작업 목표 | 수정/생성 파일 | 완료 기준 (Definition of Done) |
|---|---|---|---|
| **Phase 0** | **1회성 보장 & 백엔드 상태 머신** | `crates/ink-domain/src/settings.rs`, `crates/ink-app/src/service.rs`, `crates/tauri-plugin-screen-ink/src/lib.rs` | `StartupWizardTrigger` 단위 테스트(신규/업데이트/손상복구/macOS 재시작/`readonly`/`export`·`import`·`reset_all` 7케이스) 100% 통과 |
| **Phase 1** | **폰트 · 디자인 토큰 · 독립 창 셸** | `packages/ink-ui/src/lib/fonts/Paperlogy-7Bold.woff2`, `fonts.css`, `tokens.css`, `apps/screen-ink/src/App.svelte`, `onboarding.js` | `view === 'wizard'` 독립 창(`1000×640`, 작업영역 92% 클램프) 기동 및 테마/글자크기 즉시 반영 |
| **Phase 2** | **실사진 번들링 & 6장 위자드 구현** | `scripts/capture-wizard-photos.mjs`, `packages/ink-ui/src/lib/assets/wizard/*`, `OnboardingWizard.svelte`, `onboarding.{ko,en}.json` | 6장 카드·감성 모션·인라인 단축키 8종·프리셋 스왑·`shortcutCapture` 안전 복구·macOS 권한 폴링 완동작 |
| **Phase 3** | **사용 설명서 재열람 일원화 & 검색** | `HelpPage.svelte`, `GeneralPage.svelte`, `settingsSearch.js` | `HelpPage`에서만 재열람 진입, `⌘K` 검색 연결, 기존 `FirstRunSheet.svelte` 제거 및 `npm run i18n:check` 통과 |
| **Phase 4** | **전 채널·양 OS 통합 검증** | `cargo test --workspace -- --test-threads=1`, `cargo clippy`, `npm test`, `npm run check`, `npm run build` | Windows(100%/125%/150% DPI) + macOS(권한 재시작 포함) 실기기 스크린샷 및 업데이트 비재노출 시나리오 통과 |

---

## 9. v2 인터랙티브 시안 & Playwright 정량·시각 검증 결과

### 9.1 시안 산출물 및 2× Retina 렌더링 목록
- **v2 인터랙티브 프로토타입**: [docs/mockups/onboarding-wizard-v2/index.html](../mockups/onboarding-wizard-v2/index.html) *(v1 비교본: [onboarding-wizard-v1/index.html](../mockups/onboarding-wizard-v1/index.html))*
- **v2 렌더·검증 스크립트**: [docs/mockups/onboarding-wizard-v2/render-pngs.mjs](../mockups/onboarding-wizard-v2/render-pngs.mjs)
- **한눈에 보기 시트 (8컷 2× Retina)**: [contact-sheet.png](../mockups/onboarding-wizard-v2/png/contact-sheet.png)
- **개별 검증 PNG (12종)**:
  - 라이트/기본: `01-welcome.png`, `02-capture-record.png`, `03-teach-stage.png`, `04-studio-tools.png`, `05-shortcuts.png`, `06-ready.png`, `06-ready-done.png`
  - 다크/macOS/큰 글씨: `dark-01-welcome.png`, `dark-02-capture.png`, `dark-04-studio-tools.png`, `mac-06-ready.png`, `large-02-capture.png`

### 9.2 자동·시각 검증 통과 결과 (`node docs/mockups/onboarding-wizard-v2/render-pngs.mjs`)
- **번들 폰트 전 웨이트 로드 완료**: `Freesentation:400/500/600`, `Paperlogy:600/700`, `IBM Plex Mono:500`
- **콘솔/페이지 에러**: `0`건 · **깨진 이미지**: `0`건
- **가로 오버플로**: `0`건 (`1000×640` 위자드 프레임 및 `1080×720` 뷰포트 전수)
- **일반 배율 세로 클리핑**: `0`건 (`.wiz-panel > * { flex: none; }` 강제 상태로 6장 전 카드 스크롤·잘림 0)
- **시각 육안 검수**: 라이트(`#F3F2ED` / `#FAFAF8`) · 다크(`#141519` / `#1B1C21`) 은은한 대비, 16:9 실사용 사진(`raw/1.0.0/ko/*.png`) 무잘림 풀블리드, 프레임리스 키 레일 세퍼레이터, 카드 6 완료 상태 균형 확인 완료.
