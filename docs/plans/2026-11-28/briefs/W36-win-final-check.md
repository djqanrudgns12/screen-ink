# W36 — Windows 마지막 확인 묶음(빌드 한 번): W33 트레이 + W35 F1 색 복사 + W34 스토어 스크린숏·설치 + 검토 고침 확인 + W28 남은 카드

- 보내기: X6b·G4d가 합쳐진 뒤 `sh docs/plans/2026-11-28/briefs/send-win.sh W36-win-final-check complex` · **혼자 실행**(status.ps1 확인).
- 따로 보내던 W33·W34·W35를 하나로 묶어 빌드를 한 번만 한다.

---

[일감 W36-win-final-check — 0.4.0 전 Windows 마지막 실기 묶음: 같은 릴리스 사본 하나로 ① W33 ② W35 ③ 검토 고침 확인 ④ W28 남은 카드 ⑤ W34 (진척 R2-UI-TRAY·7.2·D4·7.6)]
기준: origin/feat/foundation(X6b·G4d 합친 뒤).
먼저 읽기(실행 시점의 origin/feat/foundation 판): docs/plans/2026-11-28/briefs/W33-win-tray-ime.md, W35-win-capture-entry.md, W34-win-store-shots.md, docs/qa/2026-11-29/pre-040-review.md(고침 표), docs/benchmark/2026-11-28-win-scenarios.md(W28 결과와 남은 카드), docs/benchmark/README.md §6.

준비: 릴리스 빌드 **한 번**(NSIS·포터블 ZIP 포함) → 포터블 사본을 C:\agents\runs\W36-win-final-check\app\ 에서 포터블 설정(Snipaste와 겹치는 F1·F3은 시험 사본에서만 Ctrl+Alt+F1·Ctrl+Alt+F3). 시험 내용은 개인정보 없는 시험 HTML·빈 메모장만. 스크린숏은 판정 뒤 지운다(스토어용 12장만 남김).

차례(앞 단계가 막혀도 다음 단계는 한다):
1. **W33 트레이 한글**: W33 브리프의 네 항목 각 3회 + 검토 고침 C1(팝오버를 Esc로 닫은 뒤 다시 열면 메뉴가 보이고 키가 먹음, 5회)·C7(한글 조합 중 Esc·↓가 먹음). 결과는 docs/qa/2026-11-28/win-screen-check.md에 "W36 재확인" 절.
2. **W35 F1**: W35 브리프대로 S5(C 색 복사 — 클립보드 글자 = 확대경 값, Shift 형식)·S1(새 정의: 진입 때 모니터 전체, 움직이면 단추) 각 5회, 4K·FHD. 결과는 docs/benchmark/2026-11-28-win-scenarios.md에 "W36 재확인" 절.
3. **검토 고침 확인**: C2(판서에서 1초 안에 Ctrl+S 두 번 → 같은 폴더에 PNG 2개), C3(범위 확정 → 펜 고르기 → 커서가 펜 모양), C4(화면 오른쪽 끝에 붙은 범위의 왼쪽 변을 끝까지 → 1 px 이상 화면 안 범위, 복사 그림 검은 띠 없음). 결과는 pre-040-review.md 고침 표 아래 "Windows 확인(W36)" 줄들.
4. **W28 남은 카드**: S4 마우스로 두 모니터 경계를 넘는 끌기(이음매 0 px), S10 FHD 단추 확정·확대 반복, S15 창 고정(고정·풀기). 결과는 win-scenarios.md "W36 재확인" 절.
5. **W34**: W34 브리프대로 스토어 스크린숏 12장(`docs/store/screenshots/{ko,en}/`)과 7.6 NSIS 설치·실행·제거·포터블 ZIP 실기(`docs/qa/2026-11-29/win-install.md`). 설치·제거는 이 시험 PC의 현재 사용자 범위에서만, 끝나면 원상 복구.
고치기: Windows 전용 코드(crates/ink-platform-windows, cfg(windows))의 결함만 고친다. 공통 코드 결함은 고치지 말고 결과 문서에 "공통 결함"으로 재현 순서와 함께 적는다.
검사: 고친 것이 있으면 cargo test -p ink-platform-windows + clippy -D warnings, 없으면 미실행.
커밋: 문서·스크린숏(+Windows 고침). 메시지 한국어.
끝 보고: 단계별 통과/결함/미실행 표, 스토어 스크린숏 파일 목록(크기), 설치·제거 결과, 공통 결함 목록, 커밋 해시, 검사 결과. 사용자에게 보이는 보고와 모든 출력은 한국어로 쓴다. 맡은 범위는 묻지 않고 끝내고 커밋까지 한다.
