# W42 — Windows 0.4.0 최종 배포 파일(겉모습 고침 반영) + 빠른 회귀 확인

- 보내기: `sh docs/plans/2026-11-28/briefs/send-win.sh W42-release040-final standard` · **혼자 실행**.
- W38의 배포 파일 뒤에 섬·후광·창 녹화 고침(c8ad73c·0566090·b238baa·547de30)이 들어가 다시 만든다.

---

[일감 W42-release040-final — origin/feat/foundation(547de30 이후) 릴리스 한 번 빌드 → 배포 파일 4개 + 빠른 회귀 확인 (진척 3-REL-040)]
기준: origin/feat/foundation. 형식은 docs/plans/2026-11-28/briefs/W38-win-highlight-release.md의 3번(배포 파일)과 같다.
1. 릴리스 빌드 한 번 → (1) NSIS 설치본 (2) 포터블 ZIP (3) 무서명 MSIX(참고) (4) SHA256SUMS.txt를 C:\agents\runs\W42-release040-final\upload\ 에. 파일 이름에 0.4.0. 서명 안 함. latest-win.json·.appinstaller는 만들되 올리지 않음.
2. 빠른 회귀(포터블 사본, Snipaste와 겹치는 F1·F3은 시험 사본에서만 Ctrl+Alt+F1·Ctrl+Alt+F3, 시험 내용은 시험 HTML·빈 메모장만): 판 0.4.0·시작 정상·단축키 등록 실패 0 → F1 범위 복사 1회(결과 섬 한 줄) → Alt+1 판서 진입·복사 1회·닫기 → Alt+2 확대 ×2·닫기 → F3 창 녹화 3초(창으로 시작)·멈춤·MP4 재생 → 트레이 팝오버 ↓·Enter. `SCREEN_INK_QA_CAPTURABLE=1` 사본으로 결과 섬 그림자 아래·옆이 잘리지 않는지(섬 창 가장자리에 그림자 경계선 없음)와 F1 범위 고르기 첫 화면에서 섬이 아래 안내 알약과 겹치지 않는지 1회씩.
결과: docs/qa/2026-11-29/win-visuals.md 끝에 "W42 최종 회귀" 절. 고치지 않는다(결함은 재현 순서와 함께).
커밋: 문서만. 메시지 한국어. 끝 보고: 배포 파일 이름·크기·SHA-256, 회귀 표, 커밋 해시. 사용자에게 보이는 보고와 모든 출력은 한국어로 쓴다. 맡은 범위는 묻지 않고 끝내고 커밋까지 한다.
