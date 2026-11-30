# 슉쇽(ShookShok) 문서 지도 (`docs/`)

> 어디서든 현재 상태와 다음 할 일을 찾으려면 먼저 **[handoff/2026-11-30-windows-handoff.md](handoff/2026-11-30-windows-handoff.md)** 와 **[progress/README.md](progress/README.md)** 를 연다.

## 1. 지금 기준 문서 (바로 열 곳)

| 문서 | 설명 |
|---|---|
| [handoff/2026-11-30-windows-handoff.md](handoff/2026-11-30-windows-handoff.md) | **Windows 이어 작업 인수인계 본문** (v0.4.0 게시 뒤 현황·환경·남은 일·알려진 한계·다음 판 순서) |
| [handoff/prompts/README.md](handoff/prompts/README.md) | 남은 작업별 실행 프롬프트 목록(`00`~`14`) |
| [progress/README.md](progress/README.md) | 전체·플랫폼별·3차 단계별 진척도 (원본 [progress.json](progress/progress.json)에서 자동 생성) |
| [plans/2026-11-28/human-checklist.md](plans/2026-11-28/human-checklist.md) | 사람 몫 체크리스트 따라 하기 절차서 및 남은 항목 부록 표 |
| [plans/2026-11-30/PRD-4차-실기-서명-배포.md](plans/2026-11-30/PRD-4차-실기-서명-배포.md) | **4차 실기·서명·배포 계획(PRD v4.0)** (Store 3주 보류 대체 전략·SignPath 서명·3기기 실행 순서·예상 소요시간) |
| [plans/2026-11-28/PRD-3차-마무리.md](plans/2026-11-28/PRD-3차-마무리.md) | 3차 마무리 계획(목표치·결정·단계별 관문·진행 기록) |
| [release/notes-0.4.0.md](release/notes-0.4.0.md) | 0.4.0 한·영 릴리스 노트, 업데이트 섬 3줄, 알려진 한계 |
| [release/runbook-0.4.0.md](release/runbook-0.4.0.md) | 0.4.0 릴리스 절차서(관문 표·판 번호 3파일·빌드·게시·되돌리기) |
| [release/checklist-2.md](release/checklist-2.md) | 릴리스 점검표 2차판(품질·통신 0·로그 카나리아·MSIX/NSIS·서명 표) |
| [plans/2026-11-28/briefs/README.md](plans/2026-11-28/briefs/README.md) | 3차 브리프(`W20~W47`·`X1~X10`·`G1~G5`·`MQA`) 상태·커밋·결과 문서 표 |

## 2. 폴더별 용도

| 폴더 / 파일 | 용도 | 지금 기준 대표 문서 |
|---|---|---|
| `docs/handoff/` | 인수인계 문서·실행 프롬프트·서명/원격 운영법 | [handoff/README.md](handoff/README.md) |
| `docs/progress/` | 기능·단계별 진척 원본과 자동 생성 보고서 | [progress/README.md](progress/README.md) · [progress/progress.json](progress/progress.json) |
| `docs/plans/` | 1~4차 실행 계획, 사람 몫 절차서, 일감 브리프 | `2026-11-30/` ([PRD-4차-실기-서명-배포.md](plans/2026-11-30/PRD-4차-실기-서명-배포.md)), `2026-11-28/` ([PRD-3차-마무리.md](plans/2026-11-28/PRD-3차-마무리.md), [human-checklist.md](plans/2026-11-28/human-checklist.md)) |
| `docs/prd/` | 1차 구현 계약·세부 명세 11권(`01`~`11`) | [01-feature-inventory.md](prd/01-feature-inventory.md) ~ [11-distribution.md](prd/11-distribution.md) |
| `docs/release/` | 릴리스 노트·절차서·점검표·SignPath 신청 자료 | [notes-0.4.0.md](release/notes-0.4.0.md) · [runbook-0.4.0.md](release/runbook-0.4.0.md) · [signpath/README.md](release/signpath/README.md) |
| `docs/store/` | Microsoft Store 등록 자료·개인정보 처리방침·MSIX 안내·스크린숏·로고 | [microsoft-store-listing.md](store/microsoft-store-listing.md) · [msix-packaging.md](store/msix-packaging.md) · [assets/README.md](store/assets/README.md) |
| `docs/qa/` | 날짜별 QA 점검·실기·코드 검토 보고서 | `2026-11-29/` ([win-visuals.md](qa/2026-11-29/win-visuals.md), [mac-visuals.md](qa/2026-11-29/mac-visuals.md), [win-install.md](qa/2026-11-29/win-install.md), [pre-040-review.md](qa/2026-11-29/pre-040-review.md)) |
| `docs/benchmark/` | 경쟁 앱 분석·성능·인식·Snipaste 대조·펜 지연 실측 | [benchmark/README.md](benchmark/README.md) · [2026-11-28-snipaste.md](benchmark/2026-11-28-snipaste.md) · [2026-11-29-holdout2.md](benchmark/2026-11-29-holdout2.md) |
| `docs/brand/` | 공식 앱 아이콘·트레이 4상태 원본·브랜드 표기 규칙 | [brand/README.md](brand/README.md) |
| `docs/shortcuts/` | 단축키 확정본 v1(`defaults-v1.json` · 카탈로그 · 입력표) | [shortcuts/README.md](shortcuts/README.md) |
| `docs/mockups/` | UI 시안 HTML·렌더 PNG (`v2/`, `v3/`, `png/`) | [screen-ink-mockups.html](mockups/screen-ink-mockups.html) |
| `docs/research/` | 초기 오픈소스 벤치마크·기술 조사 4편 | [04-oss-benchmark.md](research/04-oss-benchmark.md) |
| 루트 단독 문서 | 1차 마스터 PRD, 초기 Windows 환경 준비, 초기 아이디어 | [PRD.md](PRD.md) · [WINDOWS-SETUP.md](WINDOWS-SETUP.md) |

## 3. 옛 문서 (역사 기록 보관용)

아래 경로는 당시 결정·설계 맥락을 확인하는 참고용이며, 현재 진척·절차 판단은 **1절의 기준 문서**를 따른다.

- [아이디어-고도화-1차.md](아이디어-고도화-1차.md) — 2026-11-24 PRD 전 초기 아이디어
- [handoff/2026-11-25-mac-windows.md](handoff/2026-11-25-mac-windows.md) · [handoff/2026-11-26-mac-handoff.md](handoff/2026-11-26-mac-handoff.md) · [handoff/mac-first-session-prompt.md](handoff/mac-first-session-prompt.md) — 11-25/26 당시 맥·Windows 인수인계
- [plans/work-streams.md](plans/work-streams.md) · `docs/plans/2026-11-26/` ([index.md](plans/2026-11-26/index.md)) · `docs/plans/2026-11-27/` ([PRD-2차-고도화.md](plans/2026-11-27/PRD-2차-고도화.md), [남은-작업-단계별.md](plans/2026-11-27/남은-작업-단계별.md)) — 1·2차 병렬 작업 계획·회고
- `docs/qa/2026-11-27/` ([qa/2026-11-27/README.md](qa/2026-11-27/README.md)) · `docs/qa/2026-11-28/` — 2차·3차 P2 시점 QA 기록(0.4.0 최종 수치는 `docs/qa/2026-11-29/` 우선)
