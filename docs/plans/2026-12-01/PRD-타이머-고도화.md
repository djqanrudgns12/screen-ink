# PRD v2: 슉쇽(ShookShok) 타이머 4종 고도화 — 물리 모션 · 초정밀 오디오 싱크 · 에셋 정밀 규격 · Tidy Task 전수 통합

- 작성일: 2026-12-01
- 브랜치 기준: `feat/foundation` (`5c86383` 이후)
- 상태: **v2 최종 완결 (Astra 6.2 xhigh 정밀 검수 P0·P1·P2 전건 + `screen-ink` / `Tidy-Task-Local` 원문 교차 검증 반영)**
- 확정 시계 페이스 4종: **어퍼처(`aperture`)** · **스플릿 플립(`flip`)** · **버니어(`vernier`)** · **스위스(`swiss`)**
- 시안 기준물: [timer-v2 비교 갤러리](file:///Users/bodyking/Desktop/Architecture/screen-ink/docs/mockups/timer-v2/index.html) · [벤치마크 제안서](file:///Users/bodyking/Desktop/Architecture/screen-ink/docs/plans/2026-12-01/timer-benchmark-proposal.md)
- 영향 파일 전체:
  - Rust 도메인/앱: `crates/ink-domain/src/settings.rs`, `crates/ink-domain/src/shortcuts.rs`, `crates/ink-app/src/service.rs`, `crates/ink-app/src/state.rs`, `crates/ink-app/src/ports.rs`
  - 단축키 카탈로그·생성: `docs/shortcuts/catalog-v1.json`, `docs/shortcuts/catalog-en-v1.json`, `docs/shortcuts/defaults-v1.json`, `docs/shortcuts/shortcut-picker.html`
  - Tauri 플러그인/플랫폼/권한/앱 진입: `crates/tauri-plugin-screen-ink/src/timer.rs` *(신규)*, `crates/tauri-plugin-screen-ink/src/lib.rs`, `crates/ink-platform-macos/src/capture.rs`, `crates/ink-platform-macos/src/recorder.rs`, `crates/ink-platform-macos/src/window.rs`, `crates/ink-platform-windows/src/events.rs`, `apps/screen-ink/src-tauri/tauri.conf.json`, `apps/screen-ink/src-tauri/capabilities/default.json`, `apps/screen-ink/src/App.svelte`, `apps/screen-ink/vite.config.js`
  - 클라이언트 계약/가짜 어댑터: `packages/ink-client/src/index.js`, `packages/ink-client/src/tauri.js`, `packages/ink-client/src/fake.js`
  - 프런트엔드 순수 모델 (`packages/ink-ui/src/lib/models/timer/`): `engine.js`, `alarmPlan.js`, `audioScheduler.js`, `soundLibrary.js`, `geometry.js`, `flipQueue.js`, `smartLayout.js`, `fontMetrics.js`, `timerDisplayPreferences.js`, `windowBounds.js`
  - 프런트엔드 UI/컴포넌트 (`packages/ink-ui/src/lib/`): `screens/TimerWindow.svelte` *(신규)*, `components/timer/TimerShell.svelte`, `TimerSettingsPanel.svelte`, `WidgetDisplayPopover.svelte`, `TimerResizeHandles.svelte`, `LapTimeline.svelte`, `faces/{ApertureFace,SplitFlapFace,VernierFace,SwissFace}.svelte`, `screens/TrayPopoverScreen.svelte`, `screens/SettingsWindow.svelte`
  - 에셋/음원/스크립트: `packages/ink-ui/src/lib/assets/timer/*`, `apps/screen-ink/public/audio/timer/*` (+ `LICENSE.txt`), `scripts/build-timer-assets.mjs`, `scripts/check-timer-assets.mjs`, `scripts/prepare-timer-sounds.mjs`

---

## 1. 배경 및 벤치마킹 감사 요약

### 1.1 제품 목표
교사·발표자·강사가 수업·발표·작업 중 단축키(`⌥4` / `Alt+4`)나 트레이에서 즉시 띄워, **항상 위 · 판서/칠판 공존 · 창별 캡처/녹화 제외 제어**를 지원받으며 **4종의 고품질 macOS 산업 디자인 시계(어퍼처 · 스플릿 플립 · 버니어 · 스위스)**를 하나의 통합 멀티탭 창에서 매끄럽게 사용하는 독립 타이머 시스템을 구현한다.

### 1.2 Tidy Task Toolkit v6.1.0 (`c3061fe`) 감사 & 슉쇽 고도화 5대 과제
`Tidy-Task-Local`의 단조 시계 연산(`engine.js`), 경고/종료 상태 기계(`alarmPlan.js`), 무진동 분리 레이아웃(`layout.js`), 200px 캔버스 숫자 실측(`fontMetrics.js`), 다중 모니터 DPI 보정(`windowBounds.js`), 8방향 리사이즈(`TimerResizeHandles.svelte`)를 계승하되 다음 5가지를 고도화한다:

1. **초기 시계 고정 → 통합 멀티탭 전환**: 상단 탭으로 **진행 중인 시간·제목·설명·폰트·배율·사운드 설정을 잃지 않고 4종 페이스를 즉시 전환**한다.
2. **스플릿 플립 4-레이어 3D 기계식 물리 확정**: 단일 사양(**4개의 독립 1자리 슬롯, 총 `180ms` = 상단 낙하 `80ms` + 하단 착지 `100ms`, 고속 스크럽 Coalescing 큐**)으로 통일해 반쪽 클립 오차와 연타 깨짐을 없앤다.
3. **Single Master Clock + Lookahead 원샷 오디오 스케줄러**: Tidy Task `audio.js`의 `source.loop=true` 박자 어긋남과, 원본 `clock-closeup`(`tick-t01.wav`, 11.694초 연속 녹음)의 매초 원샷 중첩 문제를 모두 해결한다.
4. **에셋 픽셀·외곽 알파 정밀 정규화**: `timer-v2/assets/` 6종 실측에서 드러난 어퍼처 라이트/다크 외경 차이, 버니어 종횡비 차이(`4.68:1` vs `8.21:1`), 플립 섀시 실제 베이 높이(`23.4%~75.4%`), 스위스 베젤 원 밖 불투명 잔여 픽셀(`(700,804)`)을 빌드·CI 파이프라인에서 100% 해결한다.
5. **캡처·녹화 제외 비대칭(macOS SCK) & 단축키·라우팅·권한 연결**: `screen-ink` 실제 코드베이스의 macOS 화면 캡처(`excludingApplications`), 녹화(`excludingWindows: []`), `catalog-v1.json`의 `later: true`, `capabilities/default.json` 창 권한 누락을 빠짐없이 해결한다.

---

## 2. 확정 4종 시계 페이스 & 통합 멀티탭 UI/UX 아키텍처

### 2.1 확정 4종 시계 페이스 명세
모든 페이스는 **카운트다운(최대 60분 `3,600,000ms`)** 및 **스톱워치(무제한 + `1/100초` + 랩 타임라인)** 양모드를 지원한다. (시간 설정/드래그는 Tidy `engine.js` 계약을 따라 **준비/일시정지 상태에서는 `set`**, 실행 중 직접 변경이 필요한 증감 도크/노브/휠은 **`adjust`**를 사용한다. **실행 중 원형 베젤/버니어 레일 드래그는 잠금(`canDragDial === false`)**을 원칙으로 해 실행 중 오터치를 방지한다.)

| ID | 탭명 | 디자인 컨셉 | 고유 인터랙션 · 시간 조작 계약 | 스톱워치 표현 & 1시간+ 처리 |
|---|---|---|---|---|
| `aperture` | **어퍼처** | 라이카·브라운 아노다이즈드 베젤 + 광학 아크 + 중앙 대형 숫자 | 베젤 포인터 드래그(`set`, `0↔360°` 클램프, 1분/`Shift` 10초 스냅), 중앙 클릭 빠른 입력 | 60초 순환 아크 + `MM:SS.cc` / `H:MM:SS.cc` (`--num-run-dynamic` 자동 확장) |
| `flip` | **스플릿 플립** | Braun × TE 알루미늄 섀시 + **4개의 독립 1자리 3D 플립 슬롯(`M1 M2 : S1 S2`)** | 우측 오렌지 노브 클릭(`adjust +1분`)/우클릭(`-1분`)/휠(`±10초`), 빈 섀시 클릭 무반응, 카드 클릭 빠른 입력 | 분/초 4슬롯은 3D 플립하고 **`.cc` 1/100초는 플립 큐에서 제외**해 별도 하단 탭러 배지에 부드럽게 갱신. **1시간 이상 경과 시 분 배지 앞/상단 `H` 시간 슬롯 동적 확장** |
| `vernier` | **버니어** | Apple Studio × Leica 수평 CNC 눈금자 레일 + 대형 상단 숫자 | 레일 트랙 좌우 드래그(`set`, 드래그 중 **30↔60분 눈금 스케일 고정**, `pointerup` 후 재계산), 숫자 클릭 빠른 입력 | 60초 순환 트랙 포인터 + 상단 `MM:SS.cc` / `H:MM:SS.cc` (`--num-run-dynamic`) |
| `swiss` | **스위스** | Mondaine × Braun BC02 티타늄 베젤 + 바통 인덱스 + 6시 디지털 창 | 바통 핸드 드래그(`set`, `advanceAngle` 0↔60분 경계 보존, 키보드 `Home/End/Arrow`), 6시 창 클릭 빠른 입력 | 60초 바통 초침(연속 또는 `timer.swissStepMode` 1초 스텝) + 6시 창 `MM:SS.cc` |

### 2.2 통합 셸 & 상태 전환 상태 기계
- **상단 타이틀바 (`46px`)**: 좌측 macOS 신호등 + 상태 필(`준비됨/진행 중/마감 예고/일시정지/완료`) | 중앙 **4종 시계 탭** | 우측 액션(`테마`, `항상 위 Pin`, `캡처/녹화 제외`, `위젯`, `전체화면`, `설정`).
- **제목 + 바로 밑 설명 (`timer-header-block`)**: 3열 중앙 그리드 제목(`maxlength="40"`) 바로 아래 활동 설명(`maxlength="1000"`) 고정. 비어 있고 포커스 없을 때는 `+ 설명 추가` 필로 접힘.
- **스톱워치 전환·랩 보존 규칙**:
  - 카운트다운↔스톱워치 모드 전환은 **확인 없이 현재 실행이 사라지지 않도록** 진행 중/랩 존재 시 안전 확인(`ask`) 또는 스톱워치 전환 시 카운트다운 `initialMs`를 세션 메모리에 보존해 복귀 시 되살린다.
  - 첫 랩 생성 시 사용자가 수동으로 닫아 두지 않았다면(`!lapsManuallyClosed`) 랩 타임라인 패널(`252px`)을 자동 펼치며, 실행 중/랩이 있는 상태에서 초기화(`reset`)·닫기(`close`) 시 확인 다이얼로그(`ask` / `compactConfirm`)를 띄운다.
- **경고 · 완료 상태 시각 표현**:
  - **경고 발동 조건**: `!stopwatch && phase === 'running' && warningEnabled && 0 < remainingMs <= warningLeadSeconds * 1000`.
  - **공통 시각 표현**: 상태점 점멸 주기 `0.9s`, 위젯 모드 테두리 강조(`inset 0 0 0 2px`, 라이트/다크 혼합색), 각 페이스별 앰버 강조(어퍼처 아크/숫자, 플립 숫자, 버니어 포인터/숫자, 스위스 6시 디지털 창/바늘). `prefers-reduced-motion: reduce`에서는 점멸·호흡을 끄고 정적 앰버 림/숫자 색만 유지한다.

---

## 3. 실구현 에셋 정밀 감사 및 프로덕션 파이프라인

### 3.1 `timer-v2/assets/` 6종 실측 좌표 감사 & 수정 규격
*(기준: 원본 PNG 좌상단 `(0,0)` 픽셀 좌표 및 알파 채널 실측)*

| 에셋 | 실측 치수 · 실제 보이는 물체/웰/슬롯 좌표 | 결함 진단 & 리마스터/코드 계약 |
|---|---|---|
| **`01-aperture-bezel-light.png`**<br>**`01-aperture-bezel-dark.png`** | 둘 다 `840×840`, 중앙 `(420,420)` **완전 불투명** (light `RGBA(237,235,231,255)`, dark `RGBA(24,28,27,255)`). 그러나 `y=420`에서 알파 `≥128` 외경은 light **`x=115..725` (`610px`)**, dark **`x=21..819` (`798px`)**로 외경이 23% 다름 | **조치**: 두 에셋의 기존 중앙 웰을 그대로 살리고, `build-timer-assets.mjs`에서 외경 **`808px / 840px (x=16..824)`**, 내경 **`624px`**로 동일 정규화한 뒤 아크(`r=109/300`)와 숫자를 위에 그린다. |
| **`02-flap-chassis.png`** | `960×418` (`trim 936×394`). `y=208` 기준 어두운 카드 베이는 좌 **`x=99..432` (`10.3%..45.0%`)**, 우 **`x=478..811` (`49.8%..84.5%`)**. 내부 카드 `x=280,650` 기준 실제 어두운 높이 대역은 **`y=98..314` (`23.4%..75.1%`)**. 우측 노브 시각 영역은 **`x=897..945, y=147..265` (`93.4%..98.4%, 35.2%..63.4%`)** | **조치**: 카드 마스크/클립을 실제 베이 **`top: 23.4%, height: 51.7%`**(또는 좌우 금속 립을 안쪽으로 다듬어 확장) 기준으로 정확히 맞춘다. 우측 노브 터치/포인터 히트 영역은 시각 영역+8px 패딩(`x >= 889px`)으로 제한하고 **빈 금속 섀시 클릭은 아무 동작도 하지 않게** 격리한다. |
| **`03-vernier-rail-light.png`**<br>**`03-vernier-rail-dark.png`** | light `960×205` (`4.68:1`, 슬롯 끝 ≈ `x=52..900`), dark `960×117` (`8.21:1`, `y=53` 슬롯 `x=68..888` ≈ `7.1%..92.5%`)로 종횡비와 슬롯 폭이 불일치 | **조치**: 두 레일 모두 **`1200×180 @2x` (`6.67:1`)** 통일 규격으로 리마스터하고, CSS `right` 혼동을 없앤 단일 좌표 계약 `{ xStartPct: 7.4, xEndPct: 90.8, centerYPct: 50.0 }`으로 SVG 눈금·앰버 채움·포인터·드래그 판정을 1:1 통일한다. (포인터 헤드는 `left: calc(xStartPct + f * (xEndPct - xStartPct))%` + `transform: translate3d(-50%, -50%, 0)`로 포인터 자체 폭 `translateX(%)` 오차 0 보장.) |
| **`04-swiss-bezel.png`** | `840×840`, `trim 807×808+16+16`. 하단 16행(`y=824..840`) 평균 알파는 `0.0000`이지만, 원 바깥 `(700, 804)`에 불투명 접촉 그림자 `RGBA(237,237,237,255)` 잔존(하단 36행 평균 `0.2712`) | **조치**: 중심 `(419.5, 420.0)` 반경 `r = 403px` + `1.2px` 안티앨리어싱 페더 원형 마스크로 원 밖 잔여 픽셀을 100% 절삭. 다크/라이트 그림자는 CSS `filter: drop-shadow(...)`로 분리. |

### 3.2 자동 빌드 및 CI 검증 (`scripts/build-timer-assets.mjs`, `check-timer-assets.mjs`)
- **출력 형식**: `packages/ink-ui/src/lib/assets/timer/*.webp` (`@2x`, WebP Q92 / Alpha Q98), 총 용량 **`<= 550KB`**.
- **CI 정밀 검증 게이트** (결함 원본은 실패, 리마스터본만 통과하도록 설계):
  1. **기하 쌍 일치**: `aperture` 라이트/다크 외경(`alpha >= 128` 수평/수직 스팬) 오차 `<= 1px`, 중심 오차 `<= 0.5px`; `vernier` 라이트/다크 픽셀 치수 `1200×180` 완전 일치.
  2. **원 밖 잔여 알파 전수 검사** *(하단 16행 평균 금지)*: 원형 베젤(`aperture`, `swiss`)은 의도한 원(`r = 404.2px`) **바깥의 모든 픽셀**에 대해 `maxAlpha <= 2` AND 불투명/반투명 잔여 픽셀 수(`alpha > 4`) `=== 0` 검사!
  3. **좌표 계약 무결성**: `flap` 베이와 `vernier` 슬롯 지정 좌표에 투명 뚫림 없음 확인.

---

## 4. 필수 물리 · 모션 애니메이션 상세 설계

모든 애니메이션은 GPU 합성(`transform`, `opacity`, `stroke-dashoffset`)만 변조하며, `prefers-reduced-motion: reduce` 시 3D `rotateX`·바늘 오버슈트·호흡 펄스를 끄고 **`80ms` 부드러운 `opacity` 크로스페이드**로 대체한다.

### 4.1 스플릿 플립 (`SplitFlapFace`) — 단일 확정 물리 사양 (`180ms`, 4-슬롯)
1. **4개의 독립 1자리 디지트 슬롯 (`M1 M2`, `S1 S2`)**:
   - 분/초 두 베이 내부에 각각 십의 자리·일의 자리 1자리 플립 카드를 독립 배치한다. (`05:10 → 05:09`는 `M` 정지 + `S1`, `S2` 2슬롯 동시 플립; `01:00 → 00:59`는 바뀐 `M2`, `S1`, `S2` 3슬롯을 동일 `rAF` 프레임에 출발시킨다.)
2. **4-레이어 동일 글리프 상자 + 중앙 힌지 정렬 (125%/150% DPI 배율 무어긋남)**:
   - 상반부(`static-top`, `flap-top`)와 하반부(`static-bottom`, `flap-bottom`) 4장은 **동일한 전고 글리프 상자(`height: 200%`, `line-height: calc(var(--tk-num-ink) * 1em)`, 동일 `shift`)**를 갖는다.
   - 상반부는 `clip-path: inset(0 0 50% 0)` 또는 `top: 0`의 `50%` 클립 컨테이너, 하반부는 **`transform: translateY(-50%)`**(부모의 50% 이동이 아닌 자식 전고 박스를 `-50%` 위로 올림)로 정확히 동일한 힌지 경계를 기준으로 상하 반쪽을 자른다.
   - **2px 중앙 힌지 틈**은 숫자 클립 좌표를 밀지 않고 별도의 `position: absolute; top: 50%; transform: translateY(-50%); pointer-events: none` 오버레이 바(어두운 2px 틈 + 미세 상하 0.5px 반사선)로 그려, 홀수 픽셀 높이나 Windows `125%`/`150%` 디스플레이 배율에서도 숫자 힌지 선이 `0.5px`도 어긋나지 않는다.
3. **단일 확정 2단계 180ms 물리 커브 (`perspective: 900px`, `backface-visibility: hidden`)**:
   - **Phase A (상단 낙하, `0 ~ 80ms`)**: `flap-top[prev]`가 `transform-origin: 50% 100%`에서 `rotateX(0deg → -90deg)`, `cubic-bezier(0.37, 0.01, 0.94, 0.35)`. 그늘 오버레이 `opacity: 0 → 0.45`.
   - **Phase B (하단 착지, `80 ~ 180ms`)**: `flap-bottom[next]`가 `transform-origin: 50% 0%`에서 `rotateX(90deg → 0deg)`, `cubic-bezier(0.16, 0.92, 0.32, 1.0)`. `static-bottom[prev]`의 그림자 감쇠 및 착지 반사 감쇠.
   - **단일 사운드-플립 정렬**: 정각 `T_boundary`에 Phase A를 시작한다. 기본 시계음은 `T_boundary` 정각(힌지 이탈 피크)에 맞추고, 플립 전용 선택 옵션인 **기계식 착지 탁!음(`flip-clack`)**을 켠 경우 **`T_boundary + 180ms` (하단 완전 착지 프레임)**에 맞춰 각각 독립 측정·보정한다.
4. **고속 연타 · 역전 · 취소 상태 머신 (`flipQueue.js`)**:
   - **Generation 토큰 무효화**: 모든 슬롯은 `flipGen` 카운터를 가진다. `pause`, `adjust`, `reset`, 탭 이탈, `prefers-reduced-motion` 전환 시 `flipGen++` 후 **진행 중인 Web Animations API(`el.getAnimations().forEach(a => a.cancel())`)를 즉시 취소**하고 엔진의 현재 숫자로 정적 상태를 확정한다(이전 완료 콜백이 늦게 돌아와 이전 숫자가 되살아나는 버그 원천 차단!).
   - **연속 스크럽 Coalescing & 동값 억제**: 이벤트 간격 `< 180ms` 연속 연타 중에는 즉시 정적 스냅으로 목표 숫자를 표시하고, 입력 정지 `90ms` 뒤 `renderedDigit !== targetDigit`일 때만 `1회` 플립을 실행한다(`59→58→59` 역전이나 이미 최종값이 화면에 떴을 때 중복 플립 0회).

### 4.2 어퍼처 · 버니어 · 스위스 모션 & 인터랙션
- **어퍼처**: `rAF` 60/120fps 연속 광학 아크(`stroke-dashoffset`), 1분 스냅/`Shift` 10초 스냅 베젤 드래그(`ResizeObserver` 발생 시 진행 중 드래그 안전 취소), 마감 예고 시 1초 호흡 링.
- **버니어**: GPU `translate3d(-50%, -50%, 0)` 슬라이더 포인터, 드래그 중 30/60분 눈금 스케일 락(끝난 후 자동 갱신), `180ms` 스케일 크로스페이드.
- **스위스**: 연속 스위프(기본) 및 스위스 철도 `1초` 스텝(`timer.swissStepMode`: 정각 `60ms` 급가속 회전 + `0.6°` 탄성 오버슈트 댐핑), 키보드 `Home/End/ArrowLeft/ArrowRight/ArrowUp/ArrowDown` 조작(±1분), 정지 중 값 변경 시 `160ms` 큐빅 아웃(`1 - (1 - t)^3`) 보간.

---

## 5. 디테일한 시계음 & 시각-청각 초정밀 싱크로율 아키텍처 (`audioScheduler.js`)

### 5.1 정확한 정수 초 경계 수식 & 절전/백그라운드 완료 판정
1. **정수 초 경계 공식 (P0 버그 수정 반영)**:
   - **카운트다운 (`rem > 0`)**:
     ```js
     // 예: rem = 1000.5ms → ceil(1.0005)=2 → nextBoundaryRemMs = 1000ms (0.5ms 뒤!)
     // 예: rem = 1000.0ms → ceil(1.0)=1 → nextBoundaryRemMs = 0ms (1000ms 뒤 = 종료!)
     const nextBoundaryRemMs = (Math.ceil(rem / 1000) - 1) * 1000;
     const msUntilBoundary = rem - nextBoundaryRemMs;
     const boundaryPerf = nowPerf + msUntilBoundary;
     ```
     (`rem <= 0`이면 즉시 완료(`completed`) 상태로 전이하며 추가 틱 경계를 계산하지 않는다.)
   - **스톱워치 (`elapsed >= 0`)**:
     ```js
     // 예: elapsed = 999.5ms → floor(0.9995)=0 → nextBoundaryElapsedMs = 1000ms (0.5ms 뒤!)
     const nextBoundaryElapsedMs = (Math.floor(elapsed / 1000) + 1) * 1000;
     const msUntilBoundary = nextBoundaryElapsedMs - elapsed;
     const boundaryPerf = nowPerf + msUntilBoundary;
     ```
2. **절전 · 최소화 · 백그라운드 완료 기준 (Single Deadline Truth)**:
   - 모든 실행 세션은 단조 시각 기준 **`deadlinePerfMs = anchorPerf + remainingMs`**를 진실의 원천으로 삼는다.
   - OS 절전 시간 정책: **절전 시간도 실제 경과 시간에 포함**한다 (`service.rs`의 `SystemEvent::Suspend/Resume` 이벤트 수신 및 `visibilitychange` 복귀 시 즉시 `sampleTimer` 재계산).
   - **최소화/백그라운드 감시**: `rAF` 비활성 중에는 `250ms setInterval` + **다음 종료/예고/틱 경계 직전 단일 `setTimeout` 알람**을 보조로 가동한다.
   - **만료 후 복귀 유예 정책**: 절전/슬립에서 복귀했을 때 이미 `deadlinePerfMs`가 지났다면, 지난 틱·예고음은 전량 폐기하고 **초과 시간이 `<= 30초` 이내이면 종료 알림음만 1회 재생**하며 `30초` 초과 시에는 무음으로 완료 배너만 표시한다(수 시간 뒤 노트북을 열었을 때 갑작스러운 알람 방지).

### 5.2 시계 변환(`getOutputTimestamp`) · 동적 Lookahead 창 · 세대별 노드 취소
1. **이중 시계 브리지 (`perfToAudioTime`)**:
   - **기본 경로 (`ctx.getOutputTimestamp()` 유효, `contextTime > 0 && performanceTime > 0`)**:
     `whenAudio = ts.contextTime + (targetPerfMs - ts.performanceTime) / 1000`
     *(W3C 명세상 `getOutputTimestamp()`에 이미 출력 지연이 반영돼 있으므로 **`outputLatency`를 중복 차감하지 않는다.**)*
   - **Fallback 경로 (미지원 WebView 또는 `(0,0)` 반환 직후, 오디오 장치 변경 시 재보정)**:
     `whenAudio = ctx.currentTime + (targetPerfMs - performance.now()) / 1000 - clamp(ctx.baseLatency ?? 0.01, 0, 0.06)`
2. **동적 Lookahead 창 (`lookaheadMs`)**:
   - 고정 `150ms`는 latency+호출지연+어택 합산 시 부족할 수 있으므로 **`lookaheadMs = Math.max(250, latencyMs + attackMaxMs + 100)`** 로 동적 산정하고, 스케줄러 주기는 `25ms`로 유지한다.
   - `whenAudio < ctx.currentTime - 0.03` 인 과거 경계는 폐기한다.
3. **예약 키 `(sessionId, runId, generation, role, boundary)` & 세대 취소**:
   - 예약된 모든 `AudioBufferSourceNode`와 `voiceGain`을 `Map<string, ScheduledNode>`에 보관한다.
   - `pause`, `adjust`, `reset`, `close`, 음원·페이스 변경 시 **`generation++`** 하고, 이전 세대 노드(활성 틱, 미래 예고, **진행 중인 예고음**, 미래 종료음)를 `gain.linearRampToValueAtTime(0, now + 0.005)` → `source.stop(now + 0.008)` → `disconnect()`로 즉시 정리한다.
   - 비동기 `decodeAudioData()`가 끝난 뒤에도 `token !== currentDecodeGen`이면 폐기해 **늦게 도착한 디코딩/미리듣기가 현재 스케줄을 덮어쓰는 경쟁 조건을 차단**한다.
   - **실행 중 시간 차감 즉시 종료 (`TimerApp.svelte:335`)**: `adjust`로 `remainingMs`가 0이 되어 곧바로 `completed`가 되면, 기존 틱/예고를 즉시 취소하고 `endEnabled === true`일 때 종료음 1회만 울린다.

### 5.3 기본 시계음 트림(`prepare-timer-sounds.mjs`) & 다중 창 오디오 정책
1. **P0 음원 1타격(Single-Shot) 트림 빌드**:
   - Tidy Task의 `clock-closeup` (`tick-t01.wav`, **11.694초** 연속 12타)처럼 긴 루프 WAV를 그대로 원샷 예약하면 12개가 중첩된다.
   - `scripts/prepare-timer-sounds.mjs`가 빌드 시 `tick` 역할 WAV를 **첫 번째 유효 타격(`80ms ~ 220ms`, `10ms` 페이드아웃)으로 자동 추출·정규화**하고, 각 파일의 `{ url, role, durationMs, attackOffsetMs, isLoopSafe }`를 `soundManifest.json`에 기록한다.
   - `warning` 및 `end`는 역할별 표준 길이(`warning`: loop-safe 1s 단위, `end`: 자연 감쇠 끝까지)를 유지한다.
   - **역할별 음원 허용 목록**: `settings.rs`에서도 `Text(64)` 임의 문자열 대신 `soundLibrary` 카탈로그 기반 허용 목록(`isSoundId`)과 동일한 규칙으로 검증해 잘못된 ID가 저장되지 않게 한다.
2. **예고 지속 시간 변환 계약**:
   - Rust 설정 `timer.warningDurationSec: IntSet(&[0, 2, 5, 10, 20])` 에서 **`0`은 프런트 `alarmPlan` 어댑터에서 반드시 `null` ("종료 시까지 계속")로 변환**한다. `timer.warningLeadSec`는 `prefs.warningLeadSeconds`로 명시 매핑한다.
3. **오디오 활성화 & 음량/음소거 & 다중 창 정책**:
   - `AudioContext.resume()`는 반드시 `시작/미리듣기/노브` 사용자 제스처 핸들러에서 호출하며, 오디오 장치 오류 시 **타이머 시작 자체는 차단하지 않고** UI 상태 배지에 무음/장치 오류 안내만 띄운다. (무의미한 `4초 무음 샘플` 핵은 사용하지 않는다.)
   - **마스터 게인(`volume / 100`)** 및 **음소거(`muted`)**는 틱·경고·종료뿐 아니라 **미리듣기·노브 조작 피드백에도 동일 적용**한다.
   - **다중 창 동시 실행 기본 정책**:
     - **배경 틱**: 포커스된(또는 가장 최근 활성화된) 타이머 창 1개만 틱을 출력한다(서로 다른 박자의 다중 틱 혼선 방지).
     - **종료 알림**: 동시(`500ms` 이내) 여러 창이 완료되어도 **가청 종료음은 1회만** 재생하고, 각 창은 완료 배너/시각 강조를 독립 표시한다.

---

## 6. Tidy Task 전수 로직 · 폰트 메트릭 · 창/패널 정합성

1. **제목 · 설명 독립 구조 & 강화 한국어 줄바꿈 방지**:
   - `resolveWidgetHeadline`, `resolveNoteAlign`, `visualUnits`, `estimateWrappedLinesKeepAll`, `minCpl`, Anti-Orphan Guard(1줄 유지 바이어스), 14단계 이진 탐색, `18%` 타이핑 히스테리시스, `round(down, var(--note-max-h), 1.54em)` 클리핑.
   - **IME 한글 조합 가드**: 제목·설명·전역 키 핸들러 최상단에 `if (e.isComposing || e.keyCode === 229) return;` 필수 적용.
   - **편집 종료 키**: 제목은 `Enter` / `Escape` 시 `blur()`, 설명은 `Escape` 또는 `Ctrl/Cmd+Enter` 시 `blur()` (일반 `Enter`는 줄바꿈), 하위 팝업(`WidgetDisplayPopover`, 선택 상자)이 먼저 소비한 `Escape` (`e.defaultPrevented`)는 상위로 전파하지 않는다.
2. **글꼴 실측 메트릭 (`fontMetrics.js`)**:
   - 번들 폰트(`IBM Plex Mono`, `Paperlogy`, `Freesentation`) 및 `SF Pro`의 실제 rendering weight **600 SemiBold**와 측정 weight(`NUMERAL_WEIGHT = 600`)를 1:1 일치시킨다.
   - 스톱워치 `59:59.99 → 1:00:00.00 → 10:00:00.00` 전환 시 **`mainRunUnits` (`--num-run-dynamic`)**를 숫자·콜론 수로 실시간 재계산하고 `.cc` 폭 여유를 예약한다.
3. **창 상태 머신 · 다중 창 설정 동기화 · 리사이즈 · 위젯**:
   - **진동 방지**: `winW/winH`만 `classifyTimerSurface`, `mainW/mainH`만 `computeSmartTypography`에 입력; `compact-controls`는 `surface.compactControls || (!surface.snugWidget && (mainW || 900) < 680)`.
   - **위젯 팝오버 풀시트 조건**: `(mainW || winW || 340) < 320 || (mainH || winH || 240) < 280`.
   - **이동/리사이즈 잠금**: 스냅 `200ms` 디바운스 + `programmaticMoveLock` **`220ms` 타이머 해제**(OS 지연 `onMoved` 피드백 루프 방지) + `windowBounds.js` 2-pass `setPosition + setSize` + `ensureWindowOnScreen`.
   - **전체화면 복원 3경로**: `modeBeforeFullscreen` (`'normal' | 'widget' | 'shrunk-snug'`)과 `settingsBeforeFullscreen`, `pinnedBeforeWidget`을 구분 저장해, 명시적 위젯(`widgetMode`)과 창을 줄여서 된 위젯(`shrunk-snug`)의 복원 크기·핀·설정 열림 상태를 정확히 되돌린다.
   - **8방향 리사이즈 (`TimerResizeHandles.svelte`)**: 모서리 `5px` 드래그 임계값, 같은 모서리 `340ms`·`14px` 이내 두 탭, 뒤따르는 브라우저 `dblclick` 120ms 중복 억제까지 완전 계승.
   - **다중 창 설정 동기화 (`settingsRevision`)**: `InkState` 및 `update_setting` 응답/이벤트/fake 어댑터에 단조 증가 `settingsRevision`을 추가하고, 창마다 `lastRevision` 비교 + `pendingDisplayPatch` 병합(저장 지연 중 늦은 이전 revision 응답으로 새 로컬 조작이 덮어씌워지는 역전 차단)을 구현한다. 저장 실패·읽기 전용(`readonly`) 시 해당 창에는 임시 적용 + 비차단 오류 배너 표시, `before-quit`·`update-prepare` 시 `flushPatch` 및 `audio.dispose()`.
   - **`dab8efd` 유령 창 방지**: `TimerWindow.svelte` 루트에 `svelte:boundary` 필수, 준비 전 `show()` 금지.

---

## 7. `screen-ink` 실제 아키텍처 정합성 (P0 · P1 결함 해결 계약)

### 7.1 캡처 · 녹화 제외 (창별 `requested vs effective` 계약)
1. **macOS (`capture.rs` & `recorder.rs`)**:
   - `capture.rs:131`은 `excludingApplications: [me]` + `exceptingWindows: [PIN_WINDOW_IDS]`(옵트인 포함 방식)이고, `recorder.rs:458`은 `excludingWindows: []`(옵트아웃 제외 방식)이다. 또한 Apple 문서상 `NSWindowSharingNone`은 SCK 캡처 방지를 보장하지 않는다.
   - **해결**:
     - `crates/ink-app`이 활성 타이머 창들의 `{ label, native_window_id, exclude_from_capture }` 목록을 관리한다.
     - 자체 화면 캡처(`F1`)는 `exclude_from_capture == false`인 타이머 `window_id`를 `exceptingWindows`에 추가해 캡처에 포함하고, `exclude_from_capture == true`인 타이머는 누락 없이 제외한다.
     - 녹화(`F3`)는 **`exclude_from_capture == true`인 타이머 `window_id`를 `excludingWindows` 목록에 동적 반영**한다(녹화 도중 타이머 생성·토글·닫기 시 `SCStream` 필터 갱신 또는 현재 녹화 상태 경고).
     - `NSWindow.setSharingType(.none/.readOnly)`는 보조 동기화로 호출하되, UI에는 **"자체 캡처·녹화 제외 적용(macOS 외부 화면공유 앱은 제외 불가 가능)"** 처럼 플랫폼 실효 범위를 정확히 안내한다.
2. **Windows (`events.rs:212`)**:
   - 기존 `events::exclude_from_capture(hwnd, bool)` 양방향 호출의 반환 `bool`을 확인해 `requested`와 `effective`를 상태에 기록하고 실패 시 UI 배너로 알린다.

### 7.2 단축키 · 라우팅 · 창 권한 · IPC (`InkClient`)
1. **단축키 활성화 (`catalog-v1.json`, `defaults-v1.json`, `lib.rs:2067`)**:
   - `defaults-v1.json:77`의 `timer`(`Alt+4` / `Option+4`)가 `catalog-v1.json:177`에서 `"later": true`로 잠겨 있어 현재 `HotkeyOutcome::Start("timer") → not_ready`로 빠진다.
   - `catalog-v1.json`, `catalog-en-v1.json`에서 `"later": false`로 해제하고 `service.rs`·`lib.rs` 핫키 분기를 **`timer.open` 액션과 동일 핸들러**로 연결한다. (`shortcut-picker.html` 및 Rust `shortcuts.rs` 카탈로그 무결성 테스트 동시 통과 필수; 사용자 재지정·해제·macOS Option 문자 입력 경고·타 앱 키 선점 시 트레이 fallback 지원.)
2. **웹뷰 라우팅 & Tauri Capabilities**:
   - `apps/screen-ink/src/App.svelte`에 `view === 'timer'` 분기를 추가해 `TimerWindow.svelte`를 마운트하고(`ink-timer-{id}` 라벨),
   - `apps/screen-ink/src-tauri/capabilities/default.json`의 `windows` 배열에 **`"ink-timer-*"`**와 필요한 창 명령 권한(`allow-set-position`, `allow-set-min-size`, `allow-set-fullscreen`, `allow-set-always-on-top`, `allow-unmaximize`, `allow-maximize`, `allow-start-resize-dragging`)을 추가한다.
3. **`InkClient` 명령 계약 (`open` / `new` / `closeAll`)**:
   - `timer.open`: 이미 열린 타이머 창이 있으면 가장 최근 창을 **복원·포커스**하고, 없을 때만 기본 창 1개를 연다(단축키 `⌥4`·트레이 클릭 동일).
   - `timer.new`: 기존 창과 겹치지 않는 계단식 좌표에 새 독립 세션 창을 연다(`timer.defaultFace`를 초기 탭으로 사용, 열린 창의 현재 탭은 창별 메모리로 유지).
   - `timer.setCaptureExclude(windowLabel, bool)`: 호출 창 자신의 라벨만 검증·변경.
   - `timer.closeAll`: 실행 중 세션·랩 보유 창이 있으면 일괄 확인 후 오디오/리스너를 정리하며 종료.

### 7.3 `settings.rs` 평평한 점 경로 · CSP · 음원 번들 · `R-LOG-1` 프라이버시
- **음원 경로 & CSP (`vite.config.js`, `tauri.conf.json`)**:
  - `apps/screen-ink/vite.config.js`에 별도 `packages/ink-ui/public` 복사 설정이 없으므로, 음원 WAV 및 `LICENSE.txt`는 **`apps/screen-ink/public/audio/timer/`** (또는 Vite static asset import)로 배치해 dev/빌드 양쪽에서 `'self'` 출처(`fetch()` → `connect-src 'self'`)로 404 없이 디코딩되게 한다.
- **`settings.rs` 경로 규칙**:
  - `timer.defaultFace` (`aperture | flip | vernier | swiss`), `timer.defaultDurationSec` (`1..3600`), `timer.fontId` (`mono | paperlogy | freesentation | system`), `timer.titleScale` (`80..160`), `timer.noteScale` (`80..180`), `timer.noteAlign` (`auto | center | left`), `timer.layoutFocus` (`balanced | note | timer`), `timer.volume` (`0..100`), `timer.muted` (`Bool`), `timer.tickEnabled`, `timer.warningEnabled`, `timer.endEnabled`, `timer.tickSound` / `warningSound` / `endSound` (역할별 허용 목록 `Choice` 또는 `soundLibrary` 동기 검증), `timer.warningLeadSec` (`5,10,20,30,60`), `timer.warningDurationSec` (`0,2,5,10,20` — `0`은 어댑터에서 `null`로 변환), `timer.swissStepMode`, `timer.excludeFromCapture`.
- **`R-LOG-1` 개인정보 감사 확장**:
  - 제목(`title`), 설명(`note`), 남은 시간, 랩 기록, 창 물리 좌표(`widgetBounds`)는 설정 JSON은 물론 **`main.js`의 `console.error` / `error` / `unhandledrejection` → `ui_log` → 진단 ZIP 경로에도 절대 직렬화되지 않도록** 오류 보고에서 텍스트 내용을 마스킹·제외한다.

---

## 8. Phase 0~5 구현 로드맵 · 수락 기준(AC) · 테스트 매트릭스

| Phase | 산출물 | 객관적 완료 · 수락 기준 (측정 조건 포함) |
|---|---|---|
| **0. 에셋 · 음원 빌드** | `build-timer-assets.mjs`, `check-timer-assets.mjs`, `prepare-timer-sounds.mjs` | ① `aperture`/`vernier` 외경·종횡비 오차 `<= 0.5px`; ② `swiss` 원 밖 `maxAlpha <= 2`; ③ `clock-closeup` 등 `tick` WAV 1타격 트림 + `attackOffsetMs` 산출; ④ 1분 틱 재생 시 매초 타격 `1회`만 발생(중첩 0). |
| **1. Rust 도메인 · 창 · 캡처** | `settings.rs`, `catalog-v1.json`, `service.rs`, `timer.rs`, `capture.rs`, `recorder.rs`, `default.json` | ① `⌥4`/`Alt+4` 단축키·트레이 동일 `open`, `new` 독립 생성; ② `settingsRevision` 다중 창 동기화·역전 방지 테스트 통과; ③ **타이머 A 제외 + B 유지 상태에서 F1 캡처 이미지 & F3 녹화 프레임에 A 부재, B/판서 존재 확인**. |
| **2. 순수 JS 모델** | `packages/ink-ui/src/lib/models/timer/*` | Vitest: ① `rem=1000.5ms`/`elapsed=999.5ms` → 다음 경계 `0.5ms` 검증; ② 절전 복귀 `<= 30s` 종료음 1회 / `> 30s` 무음 완료 & 지난 틱 폐기; ③ `flipQueue` `59→58→59` 역전/취소/동값 억제; ④ `warningDurationSec=0 → null` 변환. |
| **3. 4종 페이스 + 셸 UI** | `App.svelte`, `TimerWindow.svelte`, 4종 `Face.svelte`, `WidgetDisplayPopover`, `TimerResizeHandles` | ① 4종 탭 전환 시 시간·제목·설명·폰트·배율 무손실 보존; ② `180ms` 4-레이어 플립 힌지 정렬(`125%/150%` 배율 포함); ③ 한국어 1줄 유지·3줄 목록 좌정렬·IME 조합 중 `Esc/Enter` 안전; ④ `svelte:boundary` 오류 복구 확인. |
| **4. 패키징 · `R-LOG-1`** | `vite.config.js`, `apps/screen-ink/public/audio/timer/`, `main.js` | ① macOS·Windows 패키징 앱에서 WebP & WAV 디코딩 성공; ② 제목·설명에 고유 토큰 입력 후 강제 예외 유발 → 설정 파일·`ui_log`·진단 ZIP 검색 결과 `0건`. |
| **5. 실기 E2E & 싱크 계측** | Windows `tauri-driver` + macOS 실기 스모크/WebDriver | ① Lookahead 계산 오차 `<= ±8ms`; ② **60Hz/120Hz 지정 디스플레이 + 기본 오디오 장치에서 초당 플립 착지 프레임 vs 가청 어택 실측 `N>=30` p95 `<= ±15ms`** 기록. |

---

## 9. P0~P3 디버깅 플레이북 & Micro-Polish 체크리스트

- **P0. 타이머 창이 안 보이는데 화면 클릭을 삼킴**: 투명 웹뷰 예외 + `svelte:boundary` 누락. 준비 전 `show()` 금지 및 경계 오류 카드 노출.
- **P0. macOS에서 `excludeFromCapture=false`인데 F1 캡처에 안 나옴 / `true`인데 F3 녹화에 찍힘**: `capture.rs` `exceptingWindows` 누락 또는 `recorder.rs` `excludingWindows` 미갱신.
- **P0. `Option+4` 눌렀는데 "아직 준비되지 않았어요" 뜸**: `catalog-v1.json` `"later": true` 또는 `lib.rs` `HotkeyOutcome::Start` 미연결.
- **P0. 초 경계 한 박자 누락(`1000.5ms`) / 시계음 12중첩**: 경계식 `(ceil(rem/1000)-1)*1000` 미적용 또는 미트림 긴 WAV(`11.694s`) 원샷 사용.
- **P1. 플립 힌지 `0.5px` 쪼개짐 / 스크럽 후 숫자 복귀**: 하단 반쪽 `translateY(-50%)`와 `2px` 힌지 오버레이 분리, `flipGen` 및 `getAnimations().cancel()` 확인.
- **P1. 창 전환 뒤 위치 어긋남 또는 드로어 떨림**: `programmaticMoveLock` 220ms 잠금, `applyTimerWindowBounds` 2-pass 적용, `classifyTimerSurface`에 `mainW` 혼입 여부 확인.
- **Micro-Polish**: 노브 우클릭 컨텍스트 차단(`preventDefault`), 빈 금속 섀시 클릭 무반응, 터치(전자칠판) 환경 위젯 필 상시 `0.78` 표시.

---

## 10. 교차 검수 반영 이력 (Astra 6.2 xhigh + `screen-ink` / `Tidy-Task-Local` 원문 대조)

| 출처 · 등급 | 원문 대조에서 확인한 핵심 사실 | PRD v2 반영 내역 |
|---|---|---|
| **Astra P0 · macOS 캡처/녹화** | `capture.rs:131`(`excludingApplications:[me]` + `exceptingWindows`), `recorder.rs:458`(`excludingWindows:[]`), Apple `NSWindowSharingNone` 한계 | §7.1 창별 `requested vs effective` 계약 및 F1 옵트인·F3 옵트아웃 동적 필터 명시 |
| **Astra P0 · 단축키/라우팅/권한** | `defaults-v1.json:77`(`Alt+4`/`Option+4`), `catalog-v1.json:177`(`later:true`), `lib.rs:2071`, `App.svelte`, `capabilities/default.json` | §7.2 `later:false` 해제, `App.svelte` `?view=timer`, `capabilities` `"ink-timer-*"` 및 창 권한 추가 |
| **Astra P0 · 초 경계 & 절전** | `1000.5ms` 경계 버그 직접 검증, `engine.js`, `service.rs:1509` 절전 이벤트 | §5.1 `(ceil(rem/1000)-1)*1000` / `(floor(elapsed/1000)+1)*1000`, `deadlinePerfMs` 및 `30s` 유예 규칙 |
| **Astra P0 · 기본 WAV 11.69s & 경고 `0`** | `clock-closeup`(`11.694s`), `alarmPlan.js:20-29` (`0 → 0초`, `null → 계속`) | §5.3 1타격 트림 빌드 + `warningDurationSec=0 → null` 명시 어댑터 |
| **Astra P1 · 플립 단일 사양** | 4-슬롯 180ms(`80+100ms`), `.cc` 제외, `125%/150%` 힌지 보정, `flipGen` 취소 | §2.1 & §4.1 단일 확정 사양으로 통일 및 Coalescing 역전 차단 |
| **Astra P1 · 오디오 시계 & 다중 창** | `getOutputTimestamp()` 이중 차감 금지, 동적 Lookahead, 세대별 노드 취소, 다중 창 1틱/1종료음 | §5.2 ~ §5.3 구체 수식 및 정책 명문화 |
| **Astra P1 · 에셋 픽셀 재검증** | `01-aperture` 웰 불투명+외경 차이, `02-flap-chassis` `y=98..314` 실측, `03-vernier` 좌표 통일, `04-swiss` `(700,804)` 불투명 잔여물 | §3.1~3.2 실측 수치 정정 및 `maxAlpha <= 2` CI 전수 검사로 강화 |
| **Astra P1 · `settingsRevision` & CSP/Vite/`R-LOG-1`** | `InkState` revision 부재, `vite.config.js` `publicDir` 누락, `main.js:8` `ui_log` 수집 | §6.4 & §7.3 `settingsRevision`, `apps/screen-ink/public/audio/timer/`, `ui_log` 마스킹 반영 |
| **Astra P2 · Tidy 원문 보존** | `TimerApp.svelte:260,324,335,431,494,816,945,1044,1200`, `toolkit.css:1965`, `AnalogTimer.svelte:87` | §2.2, §4.2, §6.1~6.4 IME/키보드/리사이즈/경고 림/`--num-run-dynamic`/복원 3경로 전수 반영 |
