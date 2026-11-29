# W33 — Windows 트레이 메뉴의 두벌식 첫 글자 이동 재확인

총괄이 X5가 통합된 포터블을 준비한 뒤 `sh docs/plans/2026-11-28/briefs/send-win.sh W33-win-tray-ime standard`로 보낸다.

---

## W26에서 관찰한 현상과 수정 근거

메모장에서 두벌식을 켜고 팝오버를 열면 글을 쓰는 칸에서 메뉴로 초점이 옮겨졌다. 입력기 표시는 `가`에서 `A`로 바뀌었고, 메뉴에서 한/영을 누른 뒤에도 `A`였다. 이어서 T와 Enter를 눌렀을 때 설정은 열리지 않았다. W26은 화면과 동작을 기록했고 DOM 키 이벤트는 기록하지 않았다. [W26 재확인 1번](../../../qa/2026-11-28/win-screen-check.md#032-재확인)

아래 값은 메뉴 모델 시험에서 재현한 입력이다. WebView2는 Chromium 기반 Edge를 사용한다. Chromium 키 표는 Windows 입력기 키를 `Process`에 대응시키며, UI Events 명세에서 `code`는 물리 위치를 나타낸다. 조합을 시작하는 키에서는 `isComposing`이 아직 거짓일 수 있고, 조합을 끝내는 키에서는 아직 참일 수 있다. [WebView2 문서](https://learn.microsoft.com/en-us/microsoft-edge/webview2/webview2-api-reference) · [Chromium 키 표](https://chromium.googlesource.com/chromium/src/+/refs/heads/main/ui/events/keycodes/dom_us_layout_data.h) · [UI Events 조합 중 키 순서](https://www.w3.org/TR/uievents/#events-composition-key-events)

| 누른 키 | 시험의 `key / code / isComposing` | 기존 처리와 수정 결과 |
|---|---|---|
| 영문 상태 T | `t / KeyT / false` | 기존에는 영문 첫 글자만 찾아 멈췄다. 이제 영문 항목이 없으면 같은 키의 초성 ㅅ으로 설정을 찾는다. |
| 한글 입력기 T | `Process / KeyT / false` 또는 `true` | 기존 `imeChoseongOf`가 두 경우 모두 ㅅ을 찾아 설정으로 초점을 옮긴다. |
| 이어서 Enter | `Enter / Enter / true` 또는 `Process / Enter / true` | 기존에는 조합 중이라 실행을 건너뛰었다. 이제 메뉴에서 Enter를 먼저 인식해 초점이 있는 활성 항목을 실행한다. |

[메뉴 모델 시험](../../../../packages/ink-ui/src/lib/models/trayMenu.test.js)

## 실기 확인

X5가 들어 있는 `origin/feat/foundation` 릴리스의 Windows 포터블을 일감 폴더에 풀어 사용한다. 결과에 빌드한 커밋과 앱 버전을 적는다. 녹화가 꺼진 상태에서 시험용 메모장을 전경에 두고 시작한다. 매회 작업 표시줄에서 팝오버를 새로 열고 메뉴 안을 클릭하지 않는다. 다음 네 항목을 **각각 3회** 확인한다.

| 번호 | 준비와 키 입력 | 통과 기준 |
|---|---|---|
| 1 | 한국어 화면에서 입력기를 영문(`A`)으로 두고 팝오버 → T → Enter | T에서 ‘설정…’에 초점이 가고 Enter 한 번에 설정 창이 전경에 열린다. |
| 2 | 한국어 화면에서 팝오버 → 한/영으로 한글 전환 → T(ㅅ) → Enter | T에서 ‘설정…’에 초점이 가고 Enter 한 번에 열린다. 한/영 전후 표시를 적는다. 계속 `A`이면 동작 결과를 기록하고 한글 조합 경로는 ‘미확인’으로 표시한다. |
| 3 | 한국어 화면에서 팝오버 → ↓ → Enter | ‘영역’에 초점이 가고 영역 찍기가 열린다. Esc로 닫는다. |
| 4 | 영어 화면에서 입력기를 영문으로 두고 팝오버 → S → Enter | ‘Settings…’에 초점이 가고 설정 창이 전경에 열린다. |

결과는 `docs/qa/2026-11-28/win-screen-check.md` 끝에 **W33 재확인** 절로 남긴다. 항목별 통과 횟수와 실제 초점·실행 결과를 적고, 결함은 입력기 표시와 재현 순서를 함께 적는다. 스크린숏은 판정 뒤 지운다. 결과 문서만 한국어 메시지로 커밋하고, 끝 보고에 판정과 커밋 해시를 적는다.
