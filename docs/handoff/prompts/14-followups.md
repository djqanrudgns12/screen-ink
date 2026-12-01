# 14. 알려진 한계 및 후속 개발 (`R2-CAP` 남은 변 · 관찰 항목 묶음)

- **언제 쓰나**: `v0.4.0` 출시 뒤 알려진 한계로 남긴 **가린 둥근 그림(`R2-CAP`)**과 각 QA·벤치 보고서에서 모인 **관찰 항목들**을 후속 개발로 다룰 때
- **누가**: Windows 에이전트(및 맥 관찰 항목은 맥 에이전트) + 제품 계약 변경 시 사용자 결정
- **사전 조건**: 급한 사람 몫·배포 이후 또는 별도 개선 작업 브랜치에서 착수
- **사용자 승인 필요 여부**: **경우에 따라 예** (`R2-CAP-2` 제품 계약 변경이나 OS 설정/권한 관련 변경은 사용자 결정 필요; 일반 버그/스크립트 개선은 자율 진행)
- **대상 진척 id**: `R2-CAP` (및 관찰 후속 항목)

```text
v0.4.0 이후 알려진 한계(R2-CAP 남은 변)와 보고서 관찰 항목들을 후속 개발로 다룬다.
모든 보고와 문서·커밋 메시지는 한국어로 쓴다(코드 식별자·명령·경로만 원문). 사실을 지어내지 말고 확인 못 한 값은 [미확인]으로 적는다.

[저장소 위치]
- C:\dev\screen-ink (맥 전용 관찰 항목은 ~/Desktop/Architecture/screen-ink). 시작 전 깨끗한 상태에서 git fetch origin && git checkout feat/foundation && git pull --rebase origin feat/foundation 으로 최신을 맞춘다.

[먼저 읽을 문서 — 근거]
- docs/release/notes-0.4.0.md (§4 알려진 한계)
- docs/benchmark/2026-11-28-holdout.md (§"#12 둥근 그림 오른쪽 가림" 및 마지막 §"가림 경계 3변 V 후보 복구")
- docs/benchmark/2026-11-29-holdout2.md (§"가림 장면", §"미적중 관찰")
- docs/plans/2026-11-28/PRD-3차-마무리.md (§11 "관찰(고칠 일 후보)")
- docs/qa/2026-11-29/win-sysevents-sim.md (§"관찰 차이와 남은 확인")
- docs/benchmark/2026-11-29-windows-pen-latency.md (4K max 209.2 ms 관찰)
- crates/ink-domain/src/recog.rs · crates/ink-vision/src/ladder.rs · crates/ink-vision/tests/cap_cases.rs

[후속 과제 1 — `R2-CAP` 가린 둥근 그림의 남은 변 어긋남 (가장 주의할 과제)]
- 현재 사실:
  * 합성 16/16(`crates/ink-vision/tests/cap_cases.rs`)은 통과하나, 실제 가림 장면에서 앞 창이 둥근 그림의 오른쪽(`ho-occluded` 5/8) 또는 왼쪽(`ho2-occluded` 6/9)을 덮으면 가림선은 넘지 않지만 보이는 그림의 나머지 변 대신 여백이나 뒤 창 전체가 잡힌다.
  * 원인 단서 2가지:
    1) `R2-CAP-2` 계약(`NodeKind::Vision`과 `query_with_occluders` 결과에서 `touches_occluder_edge == 0`): 앞 창 경계에 닿는 3변 V 후보를 그대로 허용하면 `ho-occluded`는 오르지만 `cap_cases.rs` 16종의 계약을 깨뜨린다.
    2) 수집 스냅숏에서 Chrome UIA `Document`·`Image` 좌표가 실제 화면 대비 크게 어긋나 있다(1차 `ho-occluded` `(+220, +199)`, 2차 `ho2-occluded` `(+473, +187)`).
- 진행 규칙 (**과적합 절대 주의**):
  1) 먼저 Windows Chrome UIA 좌표가 왜 어긋나는지(`crates/ink-platform-windows/src/uia.rs` 등) 원인을 계측한다.
  2) `R2-CAP-2` 제품 계약을 완화하거나 예외를 두어야 할 때는 **임의로 고치지 말고 사용자에게 계약 변경 결정을 요청**한다.
  3) 어떤 수정이든 아래 **회귀 + 일반화 관문 6개**를 모두 통과해야만 채택한다:
     * 기존 287점 손실 0(Top-1 ≥ 94.8%, Top-3 ≥ 95.1%)
     * 합성 `crates/ink-vision/tests/cap_cases.rs` 16/16 통과
     * G3(`--vision-only --filter RB-01,RB-03 --min-top1 80`) 통과
     * 1차 홀드아웃(`--holdout --min-top1 80`, 현재 92.7%) 유지
     * 2차 홀드아웃(`--holdout-dir bench/recog/holdout2 --min-top1 80`, 현재 85.0%) 유지
     * 이번 수정에 쓰지 않은 **3차 새 장면(≥ 60점)**을 새로 수집해 Top-1 ≥ 80% 통과

[후속 과제 2 — 관찰 항목 묶음 (독립 작업 가능)]
1. **벤치 스크립트 프로세스·로그 기본값 보완 (`bench/m1-overlay.ps1`, `bench/m6-zoom.ps1`)**:
   - 현재 `Get-Process screen-ink`와 `$env:LOCALAPPDATA\kr.screenink.desktop\logs\screen-ink.log`만 확인하므로, 포터블 `Shookshok.exe` 및 `com.ssamuniverse.shookshok` 기본 로그 경로도 함께 인식하도록 개선한다.
2. **W47 관찰 2건 확인 (`docs/qa/2026-11-29/win-sysevents-sim.md`)**:
   - `Alt+Shift+1` 판서 복원 직후 첫 화면 프레임에서 획이 지연 없이 그려지는지, 녹화 종료 섬의 `'화면 잠김'`·`'절전 전환'` 사유 문구가 실제 표시·접근성에서 읽히는지 확인 및 필요 시 보완.
3. **W45 4K 판서 펜 지연 스파이크 조사 (`docs/benchmark/2026-11-29-windows-pen-latency.md`)**:
   - p95는 8.3 ms(목표 ≤ 50 ms)이나 4K 2,909표본 중 1회 max 209.2 ms가 나왔다. `penMetrics.js` / `draw.rs`에서 이상치 상위 표본 구간을 계측해 원인을 찾는다.
4. **2차 홀드아웃 미적중 단서 (`docs/benchmark/2026-11-29-holdout2.md`)**:
   - 같은 웹 문서에서 200%(76.0%)가 100%(88.0%)보다 12%p 낮은 이유, 알림 배너 왼쪽 색 띠 안쪽 경계(4~8 px) 쏠림, Win32 목록 첫 행(정답 폭 720 px vs 보이는 목록 폭 ~400 px) 정답 기준 및 Snipaste 미실행 13점 정리.
5. **맥 관찰 항목 3건 (맥 세션에서 진행, `PRD-3차-마무리.md` §11)**:
   - 다른 앱이 `Option+1`을 가로채면 단축키가 조용히 멈추는 현상 감지/안내
   - 맥 `⌥2` 확대 → `⌥1` 판서 전환 시 확대 원본 이어받기(`frame reused`) 조건 불일치 해소
   - 맥 대기 합산 RSS 1,003 MiB(WebKit 9개) 절감 방안 검토

[기대값]
- 각 후속 과제는 착수 전 기준선 수치를 먼저 기록하고, 수정 뒤 기존 대표 검사 + 해당 관문 통과를 수치로 증명한다.

[결과를 적을 문서와 진척 id]
- 과제별 새 벤치마크/QA 보고서(`docs/benchmark/<날짜>-...md` 또는 `docs/qa/<날짜>/...md`)
- `R2-CAP` 해결 시 `docs/progress/progress.json` (`R2-CAP` → `done`) 갱신 후 `npm run progress` 및 `npm run progress -- --check` 실행.

[되돌리기]
- 6개 인식 관문 중 하나라도 떨어지거나 과적합이 보이면 해당 인식 규칙 변경은 즉시 `git revert` 또는 폐기하고 기준선을 지킨다.

[커밋·푸시 규칙]
- 한국어 커밋 메시지, 작업한 범위 파일만 `git add <파일>`(`-A` 금지).
- `--force`·`--no-verify` 금지, `CARGO_TARGET_DIR` 변경 금지. 푸시 권한 유무에 따라 푸시 또는 커밋만 하고 보고.

[끝 보고 형식]
- 선택한 후속 과제와 수정 전/후 비교 수치 표
- 인식 수정 시 6개 관문 결과 + 새 3차 홀드아웃 결과
- 실행한 검사 / 미실행 검사, 커밋·푸시 해시, 남은 결정 사항
```
