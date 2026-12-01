# W32 — Windows 새 장면 2차(hold-out 2) 수집 + 판정 (`3-HOLDOUT`, P3-검증, 혼자)

- 보내기: `sh docs/plans/2026-11-28/briefs/send-win.sh W32-win-holdout2 complex`
- **혼자 실행**(`C:\agents\status.ps1`로 다른 일감이 없는지 확인, 앞선 Windows 일감이 끝난 뒤).

---

[일감 W32-win-holdout2 — G3c 인식 일반화 고침의 과적합 검증용 새 장면 2차(≥ 60점) 수집·판정 (PRD-3차 §2·§5.3)]
기준: `origin/feat/foundation` (G3c 인식 일반화 고침 및 `recog-replay --holdout-dir` 옵션 포함).
먼저 읽기:
- `docs/plans/2026-11-28/PRD-3차-마무리.md` §2·§5.3
- `docs/benchmark/2026-11-28-holdout.md` (1차 새 장면 결과 및 `인식 일반화 고침(G3c)` 절)
- `bench/recog/README.md` · `bench/recog/RUNBOOK-windows.md` · `bench/recog/holdout/README.md`

절대 규칙:
1. **인식 규칙 수정 금지**: `crates/ink-domain/src/recog.rs`, `crates/ink-vision/`의 규칙·점수·문턱값은 바꾸지 않는다(G3c 고침의 순수 일반화 검증만 수행).
2. **기존 기준선·1차 자료 분리**: 새 장면 2차 사례는 반드시 **`bench/recog/holdout2/`**(`ho2-*`)에만 저장한다. `bench/recog/cases/`, `bench/recog/cases/baseline.json`, `bench/recog/holdout/`은 절대 수정하지 않는다.
3. **1차·287점 페이지 재사용 금지**: `rb01.html`, `rb14.html`, `holdout-web.html`, `holdout-canvas.html`, `holdout-occluded.html`을 그대로 쓰거나 일부만 고쳐 쓰지 않는다. **완전히 새로운 시험 HTML(`bench/recog/pages/holdout2-*.html`)과 새로운 UI 배치·색·모서리 반지름·창 위치/크기**를 새로 만든다.
4. **개인정보 0**: 시험용 HTML과 시험 앱(`rb04-win32`, 제목·아이콘을 가린 빈 시험 창 등)만 띄운다. 창 제목·사용자 화면·알림·개인정보가 PNG에 들어가지 않게 `RUNBOOK-windows.md` 절차를 따르고, 모든 PNG의 창 밖 흰색 처리와 눈검수를 마친 뒤 임시 이미지를 지운다.

할 일:
1. **새 시험 HTML 작성 (`bench/recog/pages/holdout2-*.html`, 표지 + `<script type="application/json" id="layout">` 규칙 동일)**:
   - **`bench/recog/pages/holdout2-web.html`**: 1차(`holdout-web.html`의 상단 내비+3단 카드+2단 폼·표)와 완전히 다른 레이아웃 — 예: 왼쪽 세로 사이드바(모서리 반지름 6 px·선택 항목·필터 버튼), 오른쪽 2×2 대시보드 타일(모서리 반지름 8~14 px·상태 배지·알림 배너·수직 목록), 아래쪽 3열 요약 표와 2단계 검색/확인 폼, 다른 색상 팔레트(예: 남색·보라·따뜻한 회색 계통).
   - **`bench/recog/pages/holdout2-canvas.html`**: 1차(`holdout-canvas.html`)와 다른 2D 캔버스·WebGL 배치 — 예: 세로 막대 그래프(저대비 배경 눈금 영역 포함), 도넛/범례 카드, 팔레트 타일 4개, 오른쪽 위 WebGL 4분할 패널(다른 크기·색상), 하단 상태 막대.
   - **`bench/recog/pages/holdout2-occluded.html`**: 1차(`holdout-occluded.html`의 오른쪽 15% 가림)와 다른 방향의 가림 — 예: 둥근 모서리 그림 카드(반지름 18 px) + 요약 카드가 포함된 페이지에서 **왼쪽 또는 위쪽 15~20%** 를 앞 시험 창이 덮는 배치(그림 안 3점 + 가리지 않은 컨트롤 + 앞 창 컨트롤).
2. **새 장면 2차 ≥ 60점(권장 75~100점) 수집 (`bench/recog/holdout2/`, 사례 ID `ho2-*`)**:
   - `ho2-web`: FHD 100% (`DISPLAY1`) 비최대화 Chrome에서 `holdout2-web.html` 수집 + `recog-truth` 자동 정답 (`recog-window` 사용).
   - `ho2-4k`: 주 4K 200% (`DISPLAY2`) 비최대화 Chrome에서 `holdout2-web.html`을 1차(`727, 293, 2218×1469`)와 다른 위치·크기로 띄워 수집 + `recog-truth` 자동 정답.
   - `ho2-canvas`: `holdout2-canvas.html`을 비최대화 Chrome(100% 또는 200%)에 띄워 수집 + `recog-truth` 자동 정답.
   - `ho2-occluded`: 앱 사본을 `SCREEN_INK_CASE_DIR="$PWD\bench\recog\holdout2"`로 띄워 앞 시험 창이 뒤 둥근 그림 카드의 **왼쪽 또는 위쪽**을 가린 두 창 겹침·Z-순서를 함께 수집(다른 모든 창 최소화·흰 시험 배경 확인). 앞 창 경계에서 잘린 보이는 그림 영역을 정답으로 검증하고 앞 창 컨트롤도 점에 포함.
   - `ho2-win32`: `rb04-win32.exe --dpi pmv2`를 1차(`4482, 224, 1080×742`)와 다른 위치·크기(예: 주 4K 200% 또는 FHD 다른 자리)로 띄워 `recog-window` 수집 + `rb04-win32 merge` 자동 정답 병합.
   - 필요하면 `bench/recog/holdout2/README.md`를 추가해 1차·287점과 분리된 2차 검증 세트임을 명시한다.
3. **새 장면 2차 판정 실행 (`--holdout-dir` 사용)**:
   - `cargo run -p ink-platform-fake --bin recog-replay -- --holdout-dir bench/recog/holdout2` (자동으로 `bench/results/recog-holdout2.csv` 생성)
   - `cargo run -p ink-platform-fake --bin recog-replay -- --holdout-dir bench/recog/holdout2 --min-top1 80` (목표 **Top-1 ≥ 80%**, 미달 시에도 규칙을 고치지 않고 결과·실패 가설만 기록)
   - `cargo test -p ink-platform-fake --test replay` (기존 287점 기준선 회귀 유지 확인)
4. **보고서 작성**: `docs/benchmark/2026-11-29-holdout2.md` — 수집 조건, 페이지/배치 차별점(1차 미재사용 확인), 사례별(총 점 수 ≥ 60, Top-1, Top-3, 경계 오차 px) 표, Top-1 ≥ 80% 판정, 가림 장면 관찰, 미달 점(있다면) 원인 분석.

고치기 및 커밋 범위:
- **커밋 범위**: `bench/recog/holdout2/*` (`*.json`, `*.png`, 필요 시 `README.md`), 새 시험 HTML(`bench/recog/pages/holdout2-*.html`), `bench/results/recog-holdout2.csv`, `docs/benchmark/2026-11-29-holdout2.md`.
- 인식 엔진(`crates/ink-domain/src/recog.rs`, `crates/ink-vision/`), `bench/recog/cases/`, `baseline.json`, `bench/recog/holdout/`, 공통/맥 코드는 건드리지 않는다.

끝 보고 형식:
- 새 장면 2차 총 점 수(≥ 60점 여부)와 사례별 Top-1·Top-3·경계 오차 표
- Top-1 ≥ 80% 관문 판정 및 가림 장면·200%·캔버스 관찰
- 커밋 해시
- 실행한 검사 결과(안 돌린 것은 "미실행")
