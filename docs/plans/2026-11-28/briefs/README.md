# 3차 브리프 상태 표 (`W20~W47` · `X1~X10` · `G1~G5` · `MQA`)

계획: [PRD-3차-마무리.md](../PRD-3차-마무리.md) §5·§6 · 진척: [docs/progress/README.md](../../../progress/README.md) (`progress.json`) · Windows 운영법: [windows-remote-setup.md](../../../handoff/windows-remote-setup.md)

---

## 1. Windows 노드 일감 (`W20`~`W47`)

| 일감 | 브리프 파일 | 상태 | 커밋 | 결과 문서 · 요약 |
|---|---|---|---|---|
| `W20` | [W20-highlight4k.md](W20-highlight4k.md) | 보냄·합침 | `ea037a5` | [2026-11-28-windows-highlight.md](../../../benchmark/2026-11-28-windows-highlight.md) — 4K 첫 강조 p95 33.1 → 29.6 ms |
| `W21` | [W21-rb20.md](W21-rb20.md) | 보냄·합침 | `3f18355` | [2026-11-27-windows-recog.md](../../../benchmark/2026-11-27-windows-recog.md) — RB-20 구간 계측·UI 스레드 픽셀 변환 원인 규명 |
| `W22` | [W22-recframe-pin.md](W22-recframe-pin.md) | 보냄·합침 | `8c0806f` | [win-recframe-pin.md](../../../qa/2026-11-28/win-recframe-pin.md) — 녹화 꺾쇠 창 추적·비정상 재실행 창 고정 해제 안내 |
| `W23` | [W23-idlemem.md](W23-idlemem.md) | 보냄·합침 | `8aab169` | [2026-11-28-windows-idle.md](../../../benchmark/2026-11-28-windows-idle.md) — 대기 메모리 791.9 → 229.7 MiB, RB-20 0/631회 |
| `W24` | [W24-win-screen-check.md](W24-win-screen-check.md) | 보냄·합침 | `cdaf56f`·`2825123` | [win-screen-check.md](../../../qa/2026-11-28/win-screen-check.md) — Windows 화면 30줄·F1 범위 손보기·F2/섬 고침 |
| `W25` | [W25-release032.md](W25-release032.md) | 보냄·합침 | `7883f13`·`dc94e64` | [checklist-2.md](../../../release/checklist-2.md) §8.4 — Windows 0.3.2 배포 산출물·해시 대조 |
| `W26` | [W26-recheck032.md](W26-recheck032.md) | 보냄·합침 | `6edb109` | [win-screen-check.md](../../../qa/2026-11-28/win-screen-check.md) — Windows 0.3.2 화면 재확인 |
| `W27` | [W27-win-measure.md](W27-win-measure.md) | 보냄·합침 | `00163f2` | [2026-11-28-windows-p3-measure.md](../../../benchmark/2026-11-28-windows-p3-measure.md) — 60분 대기·첫 진입 통과, 4K 판서 복사 미달 확인 |
| `W28` | [W28-win-scenarios.md](W28-win-scenarios.md) | 보냄·합침 | `a75f260` | [2026-11-28-win-scenarios.md](../../../benchmark/2026-11-28-win-scenarios.md) — 시나리오 카드 S1~S15 1차 판정 |
| `W29` | [W29-win-holdout.md](W29-win-holdout.md) | 보냄·합침 | `f8edf42` | [2026-11-28-holdout.md](../../../benchmark/2026-11-28-holdout.md) — 새 장면 1차 96점 수집·판정 |
| `W30` | [W30-win-snipaste.md](W30-win-snipaste.md) | 보냄·합침 | `4347da1` | [2026-11-28-snipaste.md](../../../benchmark/2026-11-28-snipaste.md) — Snipaste 2.11.3 같은 370점 대조(94.3% 대 58.1%) |
| `W31` | [W31-win-export-remeasure.md](W31-win-export-remeasure.md) | 보냄·합침 | `a6dfa3d` | [2026-11-28-windows-p3-measure.md](../../../benchmark/2026-11-28-windows-p3-measure.md) — 4K 판서 복사 최대 50.17 ms·저장 45.05 ms 통과 |
| `W32` | [W32-win-holdout2.md](W32-win-holdout2.md) | 보냄·합침 | `b43a394` | [2026-11-29-holdout2.md](../../../benchmark/2026-11-29-holdout2.md) — 새 장면 2차 100점 Top-1 85.0% 통과 |
| `W33` | [W33-win-tray-ime.md](W33-win-tray-ime.md) | `W36`에 통합(단독 미전송) | — | `W36`으로 합쳐 실행 |
| `W34` | [W34-win-store-shots.md](W34-win-store-shots.md) | `W36`에 통합(단독 미전송) | — | `W36`으로 합쳐 실행 |
| `W35` | [W35-win-capture-entry.md](W35-win-capture-entry.md) | `W36`에 통합(단독 미전송) | — | `W36`으로 합쳐 실행 |
| `W36` | [W36-win-final-check.md](W36-win-final-check.md) | 보냄·합침 | `3528f6a`·`4f8d507` | [win-install.md](../../../qa/2026-11-29/win-install.md) · [win-screen-check.md](../../../qa/2026-11-28/win-screen-check.md) · [2026-11-28-win-scenarios.md](../../../benchmark/2026-11-28-win-scenarios.md) · `docs/store/screenshots/` 12장 |
| `W37` | [W37-release040.md](W37-release040.md) | `W38`로 대체(미전송) | — | 첫 강조 재측정·트레이 확인을 묶은 `W38`로 대체 |
| `W38` | [W38-win-highlight-release.md](W38-win-highlight-release.md) | 보냄·합침 | `efddbb8`·`3ae68aa` | [2026-11-28-windows-highlight.md](../../../benchmark/2026-11-28-windows-highlight.md) · [win-screen-check.md](../../../qa/2026-11-28/win-screen-check.md) — 4K 첫 강조 p95 27.8 ms, 트레이 3/3 |
| `W39` | [W39-win-leftovers.md](W39-win-leftovers.md) | 보냄·합침 | `66c6f4b`·`640ebde` | [win-install.md](../../../qa/2026-11-29/win-install.md) · [2026-11-28-snipaste.md](../../../benchmark/2026-11-28-snipaste.md) · [win-screen-check.md](../../../qa/2026-11-28/win-screen-check.md) |
| `W40` | [W40-win-paste-visuals.md](W40-win-paste-visuals.md) | 보냄·합침 | `c702116`·`ab2c4a1` | [win-paste.md](../../../qa/2026-11-29/win-paste.md) · [win-visuals.md](../../../qa/2026-11-29/win-visuals.md) — 한글/PPT 붙여 넣기 통과, 화면 결함 5건 보고 |
| `W41` | [W41-win-visual-recheck.md](W41-win-visual-recheck.md) | 보냄·합침 | `213b974`·`d7001f0` | [win-visuals.md](../../../qa/2026-11-29/win-visuals.md) — 결함 1~5 재확인 통과 |
| `W42` | [W42-release040-final.md](W42-release040-final.md) | 보냄·합침 | `37cb9ad` | [win-visuals.md](../../../qa/2026-11-29/win-visuals.md) — 0.4.0 배포 파일·빠른 회귀 |
| `W43` | [W43-win-hit-final.md](W43-win-hit-final.md) | 보냄·합침 | `4091db0`·`71dd030`·`3fe68d6` | [win-visuals.md](../../../qa/2026-11-29/win-visuals.md) — 섬 클릭 통과·배포 파일 |
| `W44` | [W44-win-final-install.md](W44-win-final-install.md) | 보냄·합침 | `d2632d7`·`091cbf5` | [win-install.md](../../../qa/2026-11-29/win-install.md) · [2026-11-28-snipaste.md](../../../benchmark/2026-11-28-snipaste.md) — 초안 최종 설치본 실기·RB-06 보충으로 383/383 완료 |
| `W45` | [W45-win-pen-latency.md](W45-win-pen-latency.md) | 보냄·합침 | `1d2bbb4`·`6b92668` | [2026-11-29-windows-pen-latency.md](../../../benchmark/2026-11-29-windows-pen-latency.md) — 작업 PC 펜 지연 p95 4K 8.3·FHD 8.2 ms |
| `W46` | [W46-release040-icons.md](W46-release040-icons.md) | 보냄·합침 | `4725d00`·`fe9f695` | [win-visuals.md](../../../qa/2026-11-29/win-visuals.md) — 트레이 아이콘 고침 반영 최종 배포 파일·대비 실측 |
| `W47` | [W47-win-sysevents-sim.md](W47-win-sysevents-sim.md) | 보냄·합침 | `7bab0a4`·`03f1922` | [win-sysevents-sim.md](../../../qa/2026-11-29/win-sysevents-sim.md) — 잠금·절전 메시지 주입 10/10 통과 |

---

## 2. Codex 브리지 일감 (`X1`~`X10`)

| 일감 | 브리프 파일 | 상태 | 커밋 | 결과 문서 · 요약 |
|---|---|---|---|---|
| `X1` | [X1-recog.md](X1-recog.md) | 보냄·합침 | `e9b2d50`·`1603602` | [2026-11-28-recog-replay.md](../../../benchmark/2026-11-28-recog-replay.md) — 287점 Top-1 90.9%·Top-3 93.7% |
| `X2` | *(직접 위임 · 파일 없음)* | 보냄·합침 | `f0ab8c6` | 맥 판서 진입 97~121 ms·확대에서 126~141 ms |
| `X3` | [X3-island-defects.md](X3-island-defects.md) | 보냄·합침 | `56cb99f` | 캡처 섬 범위 회피·F2 앱 이름 표시 |
| `X4` | [X4-release-ci.md](X4-release-ci.md) | 보냄·합침 | `9c9c87c`·`a2f9309`·`8950a61` | [signpath/README.md](../../../release/signpath/README.md) · [policy.md](../../../release/signpath/policy.md) · [msix-packaging.md](../../../store/msix-packaging.md) — 릴리스 CI 초록 |
| `X5` | [X5-tray-ime.md](X5-tray-ime.md) | 보냄·합침 | `ffcdd7b` | 트레이 영문 키 한글 초성·조합 중 Enter + `W33` 브리프 |
| `X6` | [X6-capture-entry-color.md](X6-capture-entry-color.md) | `X6b`로 대체 | — | S1 진입 정의 유지(사용자 결정 `a584d84`)로 `X6b`로 재발행 |
| `X6b` | [X6b-color-copy-fixes.md](X6b-color-copy-fixes.md) | 보냄·합침 | `7ca9275` | 확대경 `C` 원본 색 복사 + 검토 결함 C3·C4·P5 고침 |
| `X7` | *(직접 위임 · 파일 없음)* | 보냄·합침 | `c8ad73c` | F3 선택 창 전달·Windows 확대 후광 커서 맞춤 |
| `X8` | *(직접 위임 · 파일 없음)* | 보냄·합침 | `0566090` | 맥 확대 후광 커서 맞춤·1 MB 미만 KB 표기 |
| `X9` | *(직접 위임 · 파일 없음)* | 보냄·합침 | `13a63f0` | 섬 투명 여백·덮개 모드 마우스 클릭 통과 |
| `X10` | *(직접 위임 · 파일 없음)* | 보냄·합침 | `9683203` | [tray-icon-legibility.md](../../../qa/2026-11-29/tray-icon-legibility.md) (`고침(X10)`, 18조합 전부 통과) |

---

## 3. Antigravity 브리지 일감 (`G1`~`G5`)

| 일감 | 브리프 파일 | 상태 | 커밋 | 결과 문서 · 요약 |
|---|---|---|---|---|
| `G1` | [G1-checklist.md](G1-checklist.md) | 보냄·합침 | `fa6a21b` | [screen-checklist.md](../../../qa/2026-11-28/screen-checklist.md) — 24개 id·30줄 화면 점검표 |
| `G2` | [G2-ui-defects.md](G2-ui-defects.md) | 보냄·합침 | `2f21df7` | 2단계 공통 화면 결함 4묶음(배지·색 패널·F2 모양·칠판 쪽 넘기기) |
| `G3a` | [G3a-win-measure.md](G3a-win-measure.md) | 보냄·합침 | `21e6953`·`22bb5ce` | [2026-11-28-windows-p3-measure.md](../../../benchmark/2026-11-28-windows-p3-measure.md) — W27 오케스트레이션·4K 복사 미달 가설 |
| `G3m` | [G3m-p3-prep.md](G3m-p3-prep.md) | 보냄·합침 | `b8894bc` | 새 장면 재생 도구(`--holdout`) + `W28`~`W30` 브리프 |
| `G3b` | [G3b-export-holdout.md](G3b-export-holdout.md) | 보냄·합침 | `8915561`·`fdd3327`·`d226216` | 4.7 작업 스레드 분리 + `W31` 브리프 + 1차 새 장면 미달 가설 |
| `G3c` | [G3c-remeasure-recog.md](G3c-remeasure-recog.md) | 보냄·합침 | `2f3a85e`·`978b460`·`803a295` | [2026-11-28-holdout.md](../../../benchmark/2026-11-28-holdout.md) — 인식 일반화 287점 94.8%·1차 92.7% + `W32` 브리프 |
| `G3d` | [G3d-holdout2-snipaste.md](G3d-holdout2-snipaste.md) | 보냄·합침 | `28396a4` | [2026-11-29-holdout2.md](../../../benchmark/2026-11-29-holdout2.md) — 새 장면 2차 최종 판정·CI Top-1 80% 고정 |
| `G4a` | [G4a-store.md](G4a-store.md) | 보냄·합침 | `cb1b247` | [microsoft-store-listing.md](../../../store/microsoft-store-listing.md) · [privacy-policy.ko.md](../../../store/privacy-policy.ko.md) · [privacy-policy.en.md](../../../store/privacy-policy.en.md) · [assets/README.md](../../../store/assets/README.md) |
| `G4b` | [G4b-human-release.md](G4b-human-release.md) | 보냄·합침 | `9f7ee51` | [human-checklist.md](../human-checklist.md) · [checklist-2.md](../../../release/checklist-2.md) · [notes-0.4.0.md](../../../release/notes-0.4.0.md) · [runbook-0.4.0.md](../../../release/runbook-0.4.0.md) |
| `G4c` | [G4c-review.md](G4c-review.md) | 보냄·합침 | `432d64c` | [pre-040-review.md](../../../qa/2026-11-29/pre-040-review.md) — 0.4.0 전 변경 검토(확정 결함 8건·가능성 6건) |
| `G4d` | [G4d-review-fixes.md](G4d-review-fixes.md) | 보냄·합침 | `288c63e`·`45d6051`·`c45cf8e`·`4eba929`·`9660c6f`·`f428d80`·`dae2b18` | [pre-040-review.md](../../../qa/2026-11-29/pre-040-review.md) — 검토 결함 고침 반영 |
| `G4e` | *(직접 위임 · 파일 없음)* | 보냄·합침 | `74a924c` | [notes-0.4.0.md](../../../release/notes-0.4.0.md) · [runbook-0.4.0.md](../../../release/runbook-0.4.0.md) — 0.4.0 노트 확정·관문 표 갱신 |
| `G4f` | *(직접 위임 · 파일 없음)* | 보냄·합침 | `b238baa` | W40 Windows 섬 결함 1~3 고침 |
| `G4g` | *(직접 위임 · 파일 없음)* | 보냄·합침 | `547de30` | 맥 겉모습 결함 A·B·D·F 고침·결함 E 확인 |
| `G4h` | *(직접 위임 · 파일 없음)* | 보냄·합침 | `4c22181` | [tray-icon-legibility.md](../../../qa/2026-11-29/tray-icon-legibility.md) — 트레이 아이콘 대비·색차 계산 판정 |
| `G5a` | *(직접 위임 · 파일 없음)* | 진행 중(`r3/g5a`) | *(이 커밋)* | [2026-11-30-windows-handoff.md](../../../handoff/2026-11-30-windows-handoff.md) · [handoff/README.md](../../../handoff/README.md) · [docs/README.md](../../../README.md) · 이 문서 |
| 프롬프트 묶음 | *(Codex 별도 일감)* | 진행 중 | [미확인] | [docs/handoff/prompts/README.md](../../../handoff/prompts/README.md) (`00`~`14`) |

---

## 4. 총괄 맥 실기 (`MQA`)

| 일감 | 내용 | 상태 | 커밋 | 결과 문서 · 요약 |
|---|---|---|---|---|
| `MQA1` | 맥 캡처 제외 창 겉모습 1차 실측 | 완료·합침 | `be92970` | [mac-visuals.md](../../../qa/2026-11-29/mac-visuals.md) — 결함 A~H 발견 |
| `MQA2` | 맥 0.4.0 최종 후보 겉모습·창 녹화 재확인 | 완료·합침 | `44cc120` | [mac-visuals.md](../../../qa/2026-11-29/mac-visuals.md) — A~H 통과, 새 결함 I 발견 |
| `MQA3` | 맥 섬 클릭 통과(`X9`)·통신 0·로그 카나리아 | 1차 막힘(`128569e`) → 완료·합침 | `7764e31`·`a35e3f9` | [mac-visuals.md](../../../qa/2026-11-29/mac-visuals.md) · [checklist-2.md](../../../release/checklist-2.md) |

---

## 5. 보내기·합치기 절차 참고

- **Windows 일감 보내기**: `sh docs/plans/2026-11-28/briefs/send-win.sh <일감> <등급>`
- **Windows 합치기**: `win-agent fetch <일감>` → `git cherry-pick refs/remotes/win/<일감>` → `scripts/check-windows.sh` + 바뀐 크레이트 시험 → 푸시 → Windows 정리(`worktree`·브랜치·예약 작업, [windows-remote-setup.md](../../../handoff/windows-remote-setup.md) §3).
- **브리지(`r3/<일감>`) 합치기**: `git fetch` → diff 검토 → 바뀐 범위 검사 → `feat/foundation`에 합침 → worktree 정리.
- **합칠 때마다**: `docs/progress/progress.json`의 `status`·`note`를 갱신하고 `npm run progress`를 실행한다.
