# W47 — 잠금·절전 사건 메시지 주입으로 자동 멈춤·저장 확인(2.6·6.3·6.5 보조)

- 보내기: `sh docs/plans/2026-11-28/briefs/send-win.sh W47-win-sysevents-sim standard` · **혼자 실행**.
- 실제 잠금(비밀번호로 풀어야 함)·절전(깨우기)·모니터 분리는 하지 않는다 — 앱의 사건 창에 OS가 보내는 것과 같은 메시지를 보내 앱 처리만 확인한다. 실제 사건 실기는 사람 몫으로 남는다.

---

[일감 W47-win-sysevents-sim — 0.4.0 최종판 포터블에서 WM_WTSSESSION_CHANGE(잠금·풀림)·WM_POWERBROADCAST(절전·재개) 메시지 주입 → 녹화 자동 멈춤·저장, 판서·확대·캡처 끝남 확인 (진척 2.6·6.3·6.5 보조)]
기준: origin/feat/foundation. 먼저 읽기: crates/ink-platform-windows/src/events.rs(사건 창 클래스 `ScreenInkSystemEvents`, 처리하는 메시지·값: WM_WTSSESSION_CHANGE 0x02B1 — WTS_SESSION_LOCK 7·UNLOCK 8, WM_POWERBROADCAST 0x0218 — PBT_APMSUSPEND 4·PBT_APMRESUMEAUTOMATIC 0x12), crates/ink-app/src/record.rs(StopReason::Lock·Suspend), draw.rs·live_zoom.rs·service.rs의 on_system_event, docs/plans/2026-11-28/human-checklist.md "3-1 2.6"(기대 동작).
1. 릴리스 빌드 → 포터블 사본(Snipaste와 겹치는 F1·F3은 시험 사본에서만 Ctrl+Alt+F1·Ctrl+Alt+F3, 시험 HTML·빈 메모장만). 앱 PID의 `ScreenInkSystemEvents` 창을 FindWindowEx로 찾고(같은 클래스가 여럿이면 PID로 고름) PostMessage로 보낸다.
2. 경우(각 2회): (a) 범위 녹화 3초 → LOCK → 녹화가 멈추고 MP4 저장(로그의 멈춤 까닭·파일 재생) → UNLOCK → 안내 섬/상태 정상 (b) 창 녹화 3초 → PBT_APMSUSPEND → 멈춤·저장 → PBT_APMRESUMEAUTOMATIC (c) Alt+1 판서 중 LOCK → 판서 끝(보관) → UNLOCK 뒤 Alt+Shift+1로 복원 (d) Alt+2 확대 중 SUSPEND → 확대 끝 (e) F1 고르기 중 LOCK → 캡처 끝. 각 경우 뒤 앱이 계속 정상(F1 한 번 열고 닫기).
3. 결과 docs/qa/2026-11-29/win-sysevents-sim.md(새): 경우별 표(보낸 메시지·기대·실제·로그 줄), "메시지 주입 시험 — 실제 잠금·절전·모니터 분리 실기는 사람 몫" 명시.
고치지 않는다(결함은 재현 순서와 함께). 커밋: 문서만, 한국어. 끝 보고: 경우별 표, 결함, 커밋 해시. 사용자에게 보이는 보고와 모든 출력은 한국어로 쓴다. 맡은 범위는 묻지 않고 끝내고 커밋까지 한다.
