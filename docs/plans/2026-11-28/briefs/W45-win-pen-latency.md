# W45 — 판서 펜 지연(M5·G5) 작업 PC 대리 측정

- 보내기: `sh docs/plans/2026-11-28/briefs/send-win.sh W45-win-pen-latency standard` · **혼자 실행**.
- 학교 PC(전자칠판) 측정(4.2 G5)은 사람 몫으로 남는다. 이 일감은 같은 방법을 작업 PC에서 돌려 기준값을 남긴다.

---

[일감 W45-win-pen-latency — 0.4.0 최종판으로 판서 펜 지연(M5) 4K·FHD 대리 측정 (진척 4.2 보조)]
기준: origin/feat/foundation. 먼저 읽기: docs/plans/2026-11-28/human-checklist.md "5-2. 4.2"(G5 측정법·목표), docs/benchmark/2026-11-27-windows.md(M5·`draw_pen_metrics` 로그 형식), crates/ink-app의 `draw_pen_metrics`(펜 표본 로그).
1. 릴리스 빌드 한 번 → 포터블 사본(시험 HTML·빈 메모장만, 혼자 실행 확인).
2. 4K·FHD 각각 Alt+1 판서 → SendInput 마우스로 획 200개 이상(짧은 직선·곡선 섞어, 사람 속도에 가깝게 8~16 ms 간격 이동) → 앱 로그의 펜 지연 표본(입력 → 그려짐)을 모아 중앙값·p95·최대·n. 목표는 human-checklist의 G5 목표값과 비교.
3. 결과는 docs/benchmark/2026-11-29-windows-pen-latency.md(새): 조건(판 해시·모니터·입력 장치=마우스 주입, 펜/전자칠판 아님), 표, "학교 PC 전자칠판 측정은 남음" 명시.
고치지 않는다. 커밋: 문서만. 메시지 한국어. 끝 보고: 4K·FHD 표(중앙값·p95·최대·n), 커밋 해시. 사용자에게 보이는 보고와 모든 출력은 한국어로 쓴다. 맡은 범위는 묻지 않고 끝내고 커밋까지 한다.
