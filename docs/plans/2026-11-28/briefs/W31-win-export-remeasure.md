# W31 — 4K 판서 복사·저장 재측정 및 F1 진입 회귀 확인 (P3, 단독)

- 보내기: `sh docs/plans/2026-11-28/briefs/send-win.sh W31-win-export-remeasure standard`
- **단독 측정**(다른 Windows 일감과 동시 실행 금지, 시작·종료 전 `C:\agents\status.ps1` 확인).

---

[일감 W31-win-export-remeasure — 4.7 고침(`r3/g3b`) 반영 뒤 4K 판서 복사·저장 UI 멈춤 재측정 및 F1 회귀 확인 (PRD-3차 §5.3, 진척 `4.7`)]
기준: `r3/g3b`가 합쳐진 `origin/feat/foundation`.
먼저 읽기: `docs/plans/2026-11-28/PRD-3차-마무리.md` §2·§5.3, `docs/benchmark/2026-11-28-windows-p3-measure.md`(W27 조건 및 `고침(G3b)` 소절), `docs/benchmark/2026-11-27-windows.md`, `bench/m1-overlay.ps1`, `bench/recog/rb20-watch.ps1`.

환경과 준비:
1. 측정 전 `C:\agents\status.ps1`로 다른 작업이 빌드·실행 중이 아닌 **단독 상태**임을 확인한다.
2. 현재 `origin/feat/foundation` 소스로 릴리스 빌드(`npm.cmd run app:build -- --no-bundle`)를 만들고, 실행 파일 및 리소스를 `C:\agents\runs\W31-win-export-remeasure\app\`에 복사한다. 기준 커밋 해시와 실행 파일 SHA-256을 기록한다.
3. `C:\agents\runs\W31-win-export-remeasure\app\`에서 `Shookshok.portable` 포터블 설정(전용 WebView2 프로필, 온보딩 완료, 자동 시작·업데이트 끔)으로 실행한다. Snipaste가 `F1`·`F3`을 쥐고 있으므로 **시험 사본의 포터블 설정에서만** 영역 캡처를 `Ctrl+Alt+F1`, 녹화를 `Ctrl+Alt+F3`으로 바꿔 쓴다(W27과 동일). `Alt+1`·`Ctrl+C`·`Ctrl+S` 등 나머지 단축키는 기본값을 유지한다.
4. 두 화면(주 4K 200% `DISPLAY2`, 오른쪽 FHD 100% `DISPLAY1`)을 개인정보가 없는 로컬 단색 격자 HTML로 덮는다. 측정 후 띄운 앱 사본·시험 창·임시 스크립트·저장 PNG·스크린숏을 모두 정리한다.

할 일:
1. (`4.7` 재측정) **4K 판서 복사·저장 UI 멈춤**
   - 주 4K 모니터(3840×2160) 위에서 그리기(`Alt+1`)에 진입해 펜으로 획 몇 개(예: 4획)를 그린다.
   - 그 상태에서 **복사(`Ctrl+C`) 10회**와 **저장(`Ctrl+S`, 시험 폴더 지정) 10회**를 각각 실행한다.
   - 매 실행 동안 앱의 모든 최상위 창에 `SendMessageTimeout(WM_NULL, 100 ms)`를 16 ms 간격으로 보내는 `bench/recog/rb20-watch.ps1` 방식으로 **UI 스레드 메시지 루프 응답 시간**(표본 수, p95, 최대, 100 ms 초과 횟수, 시간 초과·호출 실패 횟수)을 잰다.
   - 각 회차의 클립보드 복사 성공 여부·해상도(24비트 3840×2160 `CF_DIB` 확인)와 저장 PNG 생성·파일 크기(바이트·MiB)·해상도·완료 시간(ms)을 확인해 기록한다.
   - 목표: 복사 10회·저장 10회 모두 **결과 10/10 · UI 최대 ≤ 100 ms · 100 ms 초과 0회 · 시간 초과 0회 · 그 밖의 실패 0회**.

2. (회귀 확인) **모니터별 F1 캡처 진입 20회**
   - 주 4K(200%)와 오른쪽 FHD(100%) 각각에서 `Ctrl+Alt+F1`로 캡처 진입 20회(`bench/m1-overlay.ps1`·W27 방식)를 실행한다.
   - `overlay ready` 중앙값·p90·p95·최대와 검은 화면 표본 횟수를 기록한다.
   - 목표: **모니터별 `overlay ready` p95 ≤ 150 ms · 검은 화면 0회**.

3. **기록 및 정리**
   - 측정 종료 후 `C:\agents\status.ps1`로 측정 중 단독 상태가 유지됐는지 다시 확인한다.
   - 목표에 못 닿은 항목이 있으면 **코드를 고치지 말고**, 앱 로그·계측 근거와 원인 가설만 문서에 적는다.
   - 기존 클립보드/앱 환경에 영향이 없도록 임시 산출물을 정리한다.

문서: `docs/benchmark/2026-11-28-windows-p3-measure.md` 끝에 `## 다시 재기(W31)` 절을 추가한다(측정 조건·기준 커밋 해시·실행 파일 SHA-256·단독 확인, 4K 판서 복사·저장 각 10회 표, 모니터별 F1 진입 20회 표, 항목별 목표·결과·판정 요약 표).
커밋: **문서(`docs/benchmark/2026-11-28-windows-p3-measure.md`)만 커밋**한다. 임시 스크립트·결과 파일·코드는 커밋하지 않는다. 메시지 한국어.
검사: 문서만 커밋하고 코드를 바꾸지 않으므로 코드 검사는 "미실행"으로 보고한다.
끝 보고: 항목별 목표·결과·판정 표, 커밋 해시, 실행한 검사/미실행, 남은 것·사람 확인 필요.
