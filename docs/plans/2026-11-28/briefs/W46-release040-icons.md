# W46 — 트레이 아이콘 대비 고침(X10) 뒤 Windows 0.4.0 최종 배포 파일

- 보내기: X10이 합쳐진 뒤 `sh docs/plans/2026-11-28/briefs/send-win.sh W46-release040-icons standard` · **혼자 실행**.

---

[일감 W46-release040-icons — origin/feat/foundation(X10 합친 뒤)으로 릴리스 한 번 빌드 → 배포 파일 4개 + 빠른 회귀 (진척 3-REL-040·0.4c)]
기준: origin/feat/foundation. 형식은 docs/plans/2026-11-28/briefs/W43-win-hit-final.md의 3·4번과 같다.
1. 릴리스 빌드 → NSIS 설치본·포터블 ZIP·무서명 MSIX(참고)·SHA256SUMS.txt를 C:\agents\runs\W46-release040-icons\upload\ 에(이름에 0.4.0, 서명 안 함, latest-win.json·.appinstaller는 만들되 올리지 않음).
2. 빠른 회귀(포터블 사본, Snipaste와 겹치는 F1·F3은 시험 사본에서만 Ctrl+Alt+F1·Ctrl+Alt+F3, 시험 HTML·빈 메모장만): 판 0.4.0·시작 정상 → 작업 표시줄 트레이 아이콘을 평상·녹화 상태에서 스크린숏으로 찍어(작업 표시줄 영역만, 판정 뒤 지움) 아이콘 둘레 고리·빨간 점이 배경과 구별되는지(대비 수치) → 트레이 ↓·Enter → F1 범위 복사 → Alt+1 판서 섬 둘레 획 → F3 창 녹화 3초·MP4 재생.
결과: docs/qa/2026-11-29/win-visuals.md 끝 "W46 최종 회귀" 절. 고치지 않는다. 커밋: 문서만, 한국어. 끝 보고: 배포 파일 이름·크기·SHA-256, 회귀 표, 커밋 해시. 사용자에게 보이는 보고와 모든 출력은 한국어로 쓴다. 맡은 범위는 묻지 않고 끝내고 커밋까지 한다.
