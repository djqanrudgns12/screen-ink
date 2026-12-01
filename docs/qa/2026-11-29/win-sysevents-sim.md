# Windows 0.4.0 잠금·절전 메시지 주입 시험

2026-11-29 · W47 · 진척 `2.6`·`6.3`·`6.5` 자동 중지 보조 근거

> 메시지 주입 시험 — 실제 잠금·절전·모니터 분리 실기는 사람 몫

## 환경과 절차

- 기준은 `origin/feat/foundation`의 `8e4623420170173d61d693b90b360b2f62e9d6bc`다. Windows 11 x64 빌드 26200에서 `npm.cmd ci`, `npm.cmd run app:build -- --no-bundle`, `scripts/package-portable.ps1` 순으로 실행했다. 실행 사본의 제품 판은 0.4.0이고 SHA-256은 `2B049D60525300E9A1F8B9CDF591D58A263058358CD5A7B4F1A31DFBE497308D`다.
- `C:\agents\runs\W47-win-sysevents-sim\app\Shookshok.exe`를 포터블 표식과 함께 실행했다. 시험 사본의 영역 찍기와 녹화 키는 각각 `Ctrl+Alt+F1`·`Ctrl+Alt+F3`으로 지정했다. 주 화면은 4K·200%, 오른쪽은 FHD·100%였다. FHD의 로컬 시험 HTML과 빈 메모장만 녹화 대상으로 삼았고 마이크는 껐다.
- `FindWindowExW`로 숨은 최상위 `ScreenInkSystemEvents` 창을 열거하고 `GetWindowThreadProcessId`로 시험 PID `36212`의 창 `7737310`을 골랐다. `PostMessageW`는 본시험 20건과 판서 보충 2건에서 모두 1을 반환했고, 앱 로그에 해당 사건이 모두 남았다.
- 아래의 **잠금 → 풀림**은 `WM_WTSSESSION_CHANGE (0x02B1)`에 `WTS_SESSION_LOCK (7)`, `WTS_SESSION_UNLOCK (8)`을 순서대로 보낸 것이다. `lParam`은 시험 세션 번호 `1`이었다. **절전 → 재개**는 `WM_POWERBROADCAST (0x0218)`에 `PBT_APMSUSPEND (4)`, `PBT_APMRESUMEAUTOMATIC (0x12)`를 순서대로 보낸 것이다. `lParam`은 `0`이었다.

## 경우별 결과

앱 로그 줄 번호는 일감 폴더의 `앱-실행.log` 기준이다. 각 회차 뒤 같은 PID에서 `Ctrl+Alt+F1`으로 새 캡처 화면과 안내 섬을 열고 `Esc`로 닫았다. 두 모니터에 캡처 화면이 열렸고 닫은 뒤 시험 메모장에 초점이 돌아왔다. 복구 확인은 본시험 10회 모두 통과했다.

| 경우 | 보낸 메시지 | 기대 | 실제 | 앱 로그 줄 |
| --- | --- | --- | --- | --- |
| 가-1 범위 녹화 | 잠금 → 풀림 | 약 3초 녹화 후 자동 중지·MP4 저장·재생. 풀림 뒤 안내 섬과 캡처 정상 | 226×274 범위 영상 자동 저장·재생. 풀림 뒤 캡처 정상 | 160 `system event Lock`, 163 `recording saved: 3061 ms, 41922 bytes, 94 frames`, 164 `island Result`, 166 `system event Unlock`, 173 `overlay ready` |
| 가-2 범위 녹화 | 잠금 → 풀림 | 가-1과 같음 | 같은 크기의 새 MP4 자동 저장·재생. 풀림 뒤 캡처 정상 | 200 `system event Lock`, 203 `recording saved: 3029 ms, 42478 bytes, 93 frames`, 204 `island Result`, 206 `system event Unlock`, 213 `overlay ready` |
| 나-1 창 녹화 | 절전 → 재개 | 약 3초 녹화 후 자동 중지·MP4 저장·재생. 재개 뒤 캡처 정상 | 780×474 메모장 창 영상 자동 저장·재생. 재개 뒤 캡처 정상 | 40 `system event Suspend`, 43 `recording saved: 3078 ms, 35294 bytes, 8 frames`, 44 `island Result`, 46 `system event Resume`, 52 `overlay ready` |
| 나-2 창 녹화 | 절전 → 재개 | 나-1과 같음 | 같은 크기의 새 MP4 자동 저장·재생. 재개 뒤 캡처 정상 | 80 `system event Suspend`, 83 `recording saved: 3095 ms, 35407 bytes, 8 frames`, 84 `island Result`, 86 `system event Resume`, 92 `overlay ready` |
| 다-1 판서 | 잠금 → 풀림 | `Alt+1` 판서 종료·보관. 풀림 뒤 `Alt+Shift+1`로 획 복원 | 판서 종료 후 복원 키로 다시 열림. 추가 획 없이 `Esc`로 닫았을 때 보관 로그가 남아 복원 문서에 항목이 있었음을 확인. 첫 화면 캡처에서 획은 미확인 | 227 `system event Lock`, 228 `island End`, 231 `system event Unlock`, 232 `hotkey restore`, 243 `island Result`, 250 `overlay ready` |
| 다-2 판서 | 잠금 → 풀림 | 다-1과 같음 | 판서 종료 후 ‘이전 그리기를 불러왔어요’ 확인. 포인터를 옮기고 내보낸 PNG와 이후 화면 캡처에 같은 빨간 가로 획이 표시됨 | 264 `system event Lock`, 265 `island End`, 268 `system event Unlock`, 269 `hotkey restore`, 279 `island Result`, 290 `overlay ready` |
| 라-1 확대 | 절전 → 재개 | `Alt+2` 확대 종료. 재개 때 확대가 다시 열리지 않음 | 2배 확대 창과 안내 창이 절전 주입 뒤 숨었고 재개 뒤에도 숨은 상태 | 299 `system event Suspend`, 302 `mode exit zoom`, 305 `system event Resume`, 311 `overlay ready` |
| 라-2 확대 | 절전 → 재개 | 라-1과 같음 | 확대 창과 안내 창이 절전 주입 뒤 숨었고 재개 뒤에도 숨은 상태 | 321 `system event Suspend`, 324 `mode exit zoom`, 327 `system event Resume`, 333 `overlay ready` |
| 마-1 캡처 범위 선택 | 잠금 → 풀림 | 선택 중 잠금으로 캡처 종료. 풀림 뒤 새 캡처 정상 | 확정 입력 없이 양쪽 모니터의 선택 화면과 정지 배경 창이 닫힘. 풀림 뒤 캡처 정상 | 345 `overlay ready`, 349 `system event Lock`, 351 `island End`, 353 `system event Unlock`, 359 `overlay ready` |
| 마-2 캡처 범위 선택 | 잠금 → 풀림 | 마-1과 같음 | 양쪽 모니터의 선택 화면과 정지 배경 창이 닫힘. 풀림 뒤 캡처 정상 | 371 `overlay ready`, 375 `system event Lock`, 377 `island End`, 379 `system event Unlock`, 385 `overlay ready` |

`ffprobe`로 H.264 영상과 컨테이너 길이를 확인했고, `ffmpeg -xerror`로 영상 전체를 오류 없이 디코딩했다. `ffplay`는 아래 네 파일 모두 재생 창을 표시하고 끝에서 자동 종료했다. 종료 코드 0, 오류 출력 0건이었다.

| 회차 | MP4 | 컨테이너 길이 |
| --- | --- | --- |
| 가-1 | `Shookshok_20261129_221956.mp4` | 3.100초 |
| 가-2 | `Shookshok_20261129_222027.mp4` | 3.067초 |
| 나-1 | `Shookshok_20261129_221812.mp4` | 3.100초 |
| 나-2 | `Shookshok_20261129_221856.mp4` | 3.133초 |

## 관찰 차이와 남은 확인

- **판서 복원 직후 획 표시.** `Alt+1`로 짧은 빨간 획을 긋고 잠금 → 풀림을 주입한 뒤 `Alt+Shift+1`을 누르면, 두 회차의 첫 화면 캡처에서 획을 확인하지 못했다. 다-2는 포인터를 움직이고 `Ctrl+S`로 내보낸 뒤 화면과 PNG에서 같은 획을 확인했다. 보충 1회에서는 잠금 전·복원 후 PNG의 시험 영역을 대조해 빨간 획 66화소의 위치가 모두 일치했다(로그 402–407줄, 401·415줄에 내보내기 결과). 사용자 화면의 그리기 지연 여부는 현장 눈 확인이 필요하다. 판서 데이터 유실은 재현되지 않았다.
- **녹화 중지 사유 문구.** `system event Lock` 또는 `system event Suspend`와 바로 뒤 저장 로그로 네 회차의 중지 사유를 확인했다. 결과 섬 발행은 `island Result`로 확인했고, 가-2에서 녹화 테두리가 닫힌 뒤 안내 창이 보였다가 숨는 것도 관찰했다. 녹화 종료 섬의 ‘화면 잠김’·‘절전 전환’ 문구는 접근성 채증에서 읽지 못했다. 재현 순서는 녹화를 시작해 3초 뒤 잠금 또는 절전을 주입하고, 풀림·재개를 보내기 전 결과 섬 본문을 보는 것이다.
- **미실행.** 실제 잠금·절전·모니터 분리, UAC 보안 데스크톱, 미완성 녹화 복구, Windows 기본 미디어 플레이어, 실제 마이크, `cargo test`·`cargo clippy`·`npm test`. 실제 사건 실기는 [사람 확인표 3장](../../plans/2026-11-28/human-checklist.md#3-1-26--windows-systemevents-잠금절전모니터-분리--uac-보안-데스크톱)에 남긴다.

시험 앱·HTML·메모장과 재생 창을 모두 닫았다. 임시 화면 PNG와 준비 녹화는 지웠다. 메시지 주입 기록, 앱 로그, 재생 결과와 본시험 MP4 네 개는 일감 폴더에 있다.
