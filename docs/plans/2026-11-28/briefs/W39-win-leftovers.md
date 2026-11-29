# W39 — 0.4.0 최종 설치본 실기 + Snipaste 미측정 13점 + 트레이 한글 입력기 상태

- 보내기: `sh docs/plans/2026-11-28/briefs/send-win.sh W39-win-leftovers complex` · **혼자 실행**.
- 사람 몫으로 넘기던 것 중 에이전트가 할 수 있는 것만 모았다. 관리자 승인(UAC)·비밀번호·물리 조작이 필요한 것(S11~S14, 배율 바꾸기, MSIX 서명 설치)은 하지 않는다.

---

[일감 W39-win-leftovers — ① W38이 만든 0.4.0 최종 설치본 실기 ② Snipaste 대조 미측정 13점(RB-06·07·08·17) ③ 트레이 팝오버 안의 한글 입력기 상태 근거 — 진척 7.6·3f-snipaste·R2-UI-TRAY]
기준: origin/feat/foundation. 먼저 읽기: docs/qa/2026-11-29/win-install.md(W36 설치 기록), docs/benchmark/2026-11-28-snipaste.md(W30 — 미실행 13점과 까닭), bench/recog/RUNBOOK-windows.md, docs/qa/2026-11-28/win-screen-check.md("W36 재확인"·"W38 재확인").

1. **최종 설치본**: `C:\agents\runs\W38-win-highlight-release\upload\Shookshok_0.4.0_x64-setup.exe`(SHA-256 `4a2a8661a679f52460b3ce9ff03258393352a33cef789b69ff5054593d565efe` 먼저 대조)를 현재 사용자 범위로 설치 → 실행 → 판 0.4.0(로그·설정 화면) → **설치판 트레이 아이콘 클릭으로 팝오버가 열리고 ↓·Enter로 영역 찍기**(W36에서 못 본 것) → F1 한 번(Snipaste와 겹치면 설치판 설정에서만 Ctrl+Alt+F1로 바꾸고 끝에 되돌림) → 제거 → 남은 파일·바로 가기·레지스트리 0. 결과는 docs/qa/2026-11-29/win-install.md에 "최종 설치본(W39)" 절.
2. **Snipaste 미측정 13점**: W30이 개인정보 노출 우려로 뺀 RB-06(Windows 설정 › 디스플레이 화면 — **설정은 바꾸지 않는다**)·RB-07(PowerPoint 빈 새 문서)·RB-08(Excel 빈 새 문서)·RB-17(시작 메뉴 검색 — 검색어는 "메모장" 같은 앱 이름만)를 W30과 같은 방법으로 대조한다. **그림·사례 파일은 저장소에 넣지 않는다**(계정 이름·최근 파일이 보일 수 있다) — 측정 뒤 스크린숏·임시 사례를 지우고, 점 이름별 판정(슉쇽 Top-1·Snipaste 적중)과 합계 수치만 docs/benchmark/2026-11-28-snipaste.md에 "미측정 13점 보충(W39)" 절과 CSV 행으로 남긴다. Office가 없거나 로그인 창이 뜨면 그 점은 미실행과 까닭.
3. **트레이 한글 입력기 상태**: 메모장에서 두벌식 한글(가) 상태를 Win32 IMM(ImmGetOpenStatus·ImmGetConversionStatus)으로 확인 → 트레이 팝오버를 연다 → 팝오버의 초점 창 HWND에서 같은 API로 입력기 열림·변환 상태를 읽는다 → SendInput으로 VK_HANGUL을 보낸 뒤 다시 읽는다. (a) 팝오버 안에서 입력기가 꺼져 영문으로만 들어오면 그 근거(API 값)를 적고, 이미 통과한 영문 키 T→ㅅ 이동(W36 3/3)이 한국어 사용자 경로임을 기록한다. (b) 한글 조합이 켜지면 T → Enter로 설정 열기 3회와 조합 중 Esc·↓ 3회를 한다. 결과는 win-screen-check.md "W39 한글 입력기" 절.
고치기: 없음(측정·확인만). Windows 전용 결함이 보이면 재현 순서만 적는다.
커밋: 문서·CSV만. 메시지 한국어.
끝 보고: ① 설치본 단계별 결과 ② 13점 판정 표와 W30 합계에 더한 새 합계(슉쇽·Snipaste Top-1) ③ 입력기 상태 API 값과 판정(a/b) ④ 커밋 해시. 사용자에게 보이는 보고와 모든 출력은 한국어로 쓴다. 맡은 범위는 묻지 않고 끝내고 커밋까지 한다.
