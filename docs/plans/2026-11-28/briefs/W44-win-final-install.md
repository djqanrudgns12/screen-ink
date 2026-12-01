# W44 — 초안의 최종 설치본(W43 빌드) 설치 실기 + Snipaste 대조 RB-06 4점

- 보내기: `sh docs/plans/2026-11-28/briefs/send-win.sh W44-win-final-install standard` · **혼자 실행**.

---

[일감 W44-win-final-install — ① 릴리스 초안에 올린 최종 Windows 설치본을 그대로 설치·실행·제거 ② Snipaste 대조에서 남은 RB-06(Windows 설정 › 디스플레이 화면) 4점 (진척 7.6·3f-snipaste)]
기준: origin/feat/foundation. 먼저 읽기: docs/qa/2026-11-29/win-install.md("최종 설치본(W39)" 절 — 같은 순서), docs/benchmark/2026-11-28-snipaste.md("미측정 13점 보충(W39)" — RB-06이 남은 까닭).
1. **최종 설치본**: `C:\agents\runs\W43-win-hit-final\upload\Shookshok_0.4.0_x64-setup.exe`(SHA-256 `fad14c62793e767e475c52a873b009c90112e0507643d24acc4c84708cb3c6b9`를 먼저 대조 — 다르면 멈추고 보고)를 현재 사용자 범위로 설치 → 실행 → 판 0.4.0 → 설치판 트레이 팝오버 ↓·Enter로 영역 찍기 → F1 한 번(Snipaste와 겹치면 설치판 설정에서만 Ctrl+Alt+F1로 바꾸고 끝에 되돌림) → Alt+1 판서 섬 둘레에서 획 한 번(섬 클릭 통과) → 제거 → 남은 파일·바로 가기·레지스트리(시험으로 생긴 것은 정리 후 0). 결과는 docs/qa/2026-11-29/win-install.md에 "초안 최종 설치본(W44)" 절.
2. **RB-06 4점**: `start ms-settings:display`로 디스플레이 설정 화면을 연다 — **보기만 하고 아무 설정도 바꾸지 않는다**(배율·해상도·방향·식별 단추 누르지 않음). 그 창에서 W30·W39와 같은 방법으로 4점(모니터 2·모니터 1·식별·디스플레이 확장)을 슉쇽·Snipaste 대조. 그림·사례 파일은 저장소에 넣지 않고 점별 판정과 새 합계만 docs/benchmark/2026-11-28-snipaste.md에 "RB-06 보충(W44)" 절·CSV 행으로. 창은 닫는다.
고치지 않는다. 커밋: 문서·CSV만, 메시지 한국어. 끝 보고: 설치본 단계 표, RB-06 4점 표와 383점 새 합계(슉쇽·Snipaste Top-1), 커밋 해시. 사용자에게 보이는 보고와 모든 출력은 한국어로 쓴다. 맡은 범위는 묻지 않고 끝내고 커밋까지 한다.
