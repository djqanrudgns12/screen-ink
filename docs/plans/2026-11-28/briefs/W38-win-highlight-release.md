# W38 — 4K 첫 강조 n≥100 재측정 + 트레이 다시 열기 확인 + Windows 0.4.0 배포 파일(빌드 한 번)

- 보내기: `sh docs/plans/2026-11-28/briefs/send-win.sh W38-win-highlight-release complex` · **혼자 실행**.
- W37(배포 파일만) 대신 이 일감 하나로 보낸다. 근거: W36에서 4K 단독 첫 강조 5회 중앙값 30.4 ms(관문 p95 ≤ 30 ms, n ≥ 100)라 다시 확정이 필요하고, 트레이 공통 결함 고침(14a4222)이 들어갔다.

---

[일감 W38-win-highlight-release — 0.4.0 후보(origin/feat/foundation 14a4222 이후)로 ① 4K·FHD 첫 강조 각 100회 ② 트레이 다시 열기 확인 ③ 배포 파일 — 진척 2.5·R2-UI-TRAY·3-REL-040]
기준: origin/feat/foundation. 먼저 읽기: docs/benchmark/2026-11-28-windows-highlight.md(W20 측정법·구간 정의·전후 표), docs/benchmark/2026-11-27-windows.md "M1 캡처 진입과 첫 강조", docs/qa/2026-11-28/win-screen-check.md "W36 재확인"(트레이 공통 결함), docs/plans/2026-11-28/briefs/W25-release032.md(배포 파일 형식).

준비: 릴리스 빌드 **한 번**(NSIS·포터블 ZIP·무서명 MSIX 포함). 측정과 확인은 이 빌드의 포터블 사본(C:\agents\runs\W38-win-highlight-release\app\, 포터블 설정, Snipaste와 겹치는 F1·F3은 시험 사본에서만 Ctrl+Alt+F1·Ctrl+Alt+F3)으로 한다. 혼자인지 C:\agents\status.ps1로 확인.
1. **첫 강조 재측정**(고치지 않는다 — 측정만): W20과 같은 방법·조건으로 4K·FHD 각 100회 '준비 → 첫 후보 강조'와 M1 오버레이 준비. W20 문서의 구간 표와 같은 구간으로 나눠 W20 결과와 나란히 적는다. 목표: 4K p95 ≤ 30 ms, FHD p95 ≤ 30 ms, M1 p95 ≤ 150 ms. 넘으면 가장 늘어난 구간과 그 사이 들어간 커밋 후보(git log 0.3.2..HEAD — 특히 인식 전처리 crates/ink-vision/src/prep.rs·ladder.rs 변경 de5bc31)를 원인 가설로 적는다. 결과는 docs/benchmark/2026-11-28-windows-highlight.md 끝 "0.4.0 후보 재측정(W38)" 절.
2. **트레이 다시 열기**: 한국어 화면, 트레이 팝오버에서 T → Enter(설정 열림) → 설정 닫기 → 팝오버 다시 열기 → ↓ 한 번이 **첫 항목**(영역 찍기)에 가는지 3회. Esc로 닫고 다시 열기 → ↓ 첫 항목 3회. 결과는 docs/qa/2026-11-28/win-screen-check.md "W38 재확인" 절.
3. **배포 파일**: (1) NSIS 설치본 (2) 포터블 ZIP (3) 무서명 MSIX(참고) (4) SHA256SUMS.txt를 C:\agents\runs\W38-win-highlight-release\upload\ 에 모은다. 파일 이름에 0.4.0. 서명하지 않는다. latest-win.json·.appinstaller는 만들되 올리지 않는다고 보고. 포터블 ZIP을 풀어 한 번 켜서 판 0.4.0·시작 기록 정상 확인 후 끄기.
커밋: 문서 두 곳만(코드 변경 없음). 메시지 한국어.
끝 보고: 첫 강조 표(4K·FHD p95·중앙값·n, M1 p95, W20 대비, 판정), 트레이 결과, 배포 파일 이름·크기·SHA-256, 커밋 해시. 사용자에게 보이는 보고와 모든 출력은 한국어로 쓴다. 맡은 범위는 묻지 않고 끝내고 커밋까지 한다.
