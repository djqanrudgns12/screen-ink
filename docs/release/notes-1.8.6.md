# 슉쇽(ShookShok) 1.8.6 릴리스 노트

- **작성 기준**: `v1.8.5` → `main` (`v1.8.6`, 2026-12-03)
- **상태**: 확대 커서 지연 보정 복원, 시작 마법사·로그인 자동 실행 동기화, 핀 끌기·창별 이벤트 격리, 업데이트·통계·타이머·보안 설정, 설정 창 오류 처리, 공동 개발자 표기를 담은 패치 릴리스. Windows(`release-msix.yml` NSIS·Portable·`minisign` 피드 및 Store MSIX 격리 빌드)와 macOS(로컬 고정 자체 서명) 자산을 함께 낸다.
- **관련 문서**: [RELEASE-RULES.md](RELEASE-RULES.md) · [notes-1.8.5.md](notes-1.8.5.md)

---

## 1. 업데이트 알림 요약 (각 40자 안팎)

`scripts/sign-release-feeds.mjs`는 아래 표의 문구를 `latest-win-exe.json`의 `notes`로 넣는다(1~2번 강조, 3~5번 변경).

| 순서 | 상태 | 문구 | 글자 수(공백 포함) |
|---|---|---|---:|
| **노트 1** | 확정 | `확대 중 빠르게 움직일 때 커서 모양이 늦게 따라오던 문제를 고쳤어요` | 38자 |
| **노트 2** | 확정 | `시작 마법사가 다시 뜨거나 빠지던 문제와 자동 실행 동기화를 고쳤어요` | 38자 |
| **노트 3** | 확정 | `핀 끌기 고착과 다른 창 신호를 잘못 받던 문제를 바로잡았어요` | 34자 |
| **노트 4** | 확정 | `업데이트 파일 확인·통계 끄기·타이머 닫기를 더 안전하게 했어요` | 35자 |
| **노트 5** | 확정 | `설정 창 오류 안내를 보강하고 공동 개발자 표기를 넣었어요` | 32자 |

---

## 2. 릴리스 노트 (한국어 · GitHub Releases용)

### 바뀐 점 (v1.8.5 → 1.8.6 · 확대·마법사·핀·업데이트 안정화)

- **확대 커서 모양 지연 보정 복원 (`Alt+2` / `⌥2`)**: 빠르게 움직일 때 꺾쇠·링 커서가 실제 위치보다 뒤처지던 문제를 고쳤습니다. 이동 속도에 맞춰 보정 거리를 늘리고(표본이 늦으면 짧게), 빠르게 움직이다 멈추면 첫 정지 틱에 바로 멈춤을 확정합니다. 멈춘 커서의 떨림 제거는 그대로이고, 빠르게 움직이다 급히 멈출 때 커서 모양이 잠깐 앞에 보일 수 있습니다. 확대의 '커서 따라가기' 설정은 '마우스 따라' 하나로 통일했습니다(이전에 다른 방식을 고른 경우 자동으로 바뀝니다).
- **시작 마법사와 로그인 자동 실행 동기화**: 안내창·트레이에서 연 시작 마법사를 끝까지 마치면 완료가 저장되고, 창이 뜨기 전에 다른 설정을 바꿔도 마법사를 본 것으로 처리하지 않습니다. 설정 파일이 잠긴 채 시작하면 로그인 자동 실행·익명 통계·자동 업데이트 확인을 보류하고(쌓인 통계는 보존), 자동 실행 스위치를 빠르게 켰다 끄거나 바로 앱을 끝내도 마지막 선택이 OS에 반영됩니다. 마법사 창을 만들지 못해도 사용 중인 앱은 계속 실행됩니다.
- **클립보드 붙이기(핀)와 창별 신호 격리**: 핀을 끌다 버튼을 놓았는데 계속 따라오던 문제, 크기 조절 시작 실패 뒤 상태가 남던 문제, 닫은 핀의 배치 기록이 남던 문제를 고쳤습니다. 특정 창에 보낸 신호를 다른 창도 받던 문제를 바로잡아 타이머 '모두 닫기'·핀 서식·업데이트 창이 해당 창에만 적용됩니다.
- **업데이트·통계·타이머·보안 설정**: Windows 직접 설치판에서 내려받은 설치 파일이 손상되면 지우고 다시 받으며, 잠깐의 읽기 오류로는 지우지 않습니다. 익명 통계를 끈 직후 남은 묶음을 보내지 않고, 수업 타이머를 막 연 직후 '모두 닫기'를 해도 창이 남지 않습니다. 출시판 보안 설정에서 개발용 주소를 뺐고, Store판에서 직접 설치판으로 옮긴 사용자에게 시작 마법사가 다시 뜨지 않습니다.
- **설정 창 오류 안내와 공동 개발자 표기**: 단축키 바꾸기·설정 가져오기·모두 처음으로 등에서 통신 오류가 나면 '입력 중'에 갇히지 않고 안내를 보여 줍니다. 설정 파일이 읽기 전용이면 저장 단추를 막고, 추천 단축키 미리보기·마이크 목록·테마 미리보기·단축키 PDF의 경합을 고쳤습니다. Windows 확대의 화면 공유 호환 설명에서 다른 제품 이름을 뺐습니다. 공동 개발자 **찰떡쌤 · 스파크쌤**을 앱 정보와 라이선스에 함께 표기합니다.

### 다시 알림
- 화면 확대의 **화면 공유 호환**은 기본으로 켜져 있어, 확대 중 녹화(`F3`)·화상회의 화면 공유에 확대 화면이 그대로 찍힙니다. 끄려면 설정 › 화면 확대에서 '화면 공유 호환 모드'를 끄세요.

### 설치 · 업데이트 채널 안내

- **Windows (Microsoft Store · 1순위)**: Microsoft Store에서 자동 업데이트됩니다(외부 업데이터 통신 0건 · 선택적 익명 통계만 프록시 전송).
- **Windows (직접 설치본 / 포터블)**: `Shookshok_1.8.6_x64-setup.exe` 또는 `Shookshok_1.8.6_x64-portable.zip` (인앱 자동 업데이트 및 `minisign` 서명·SHA-256 무결성 검증 지원).
- **macOS (Apple Silicon)**: `Shookshok_1.8.6_aarch64.dmg` 또는 `Shookshok_1.8.6_aarch64.app.zip` (기존 `Shookshok Self Sign` 사용자는 앱 내 업데이트 시 동일 DR 검증으로 화면 기록·손쉬운 사용 권한이 그대로 유지됩니다).

---

## 3. English Release Notes

### What's Changed (v1.8.5 → 1.8.6)

- **Restored cursor lead compensation in zoom**: Fixed the brackets/ring cursor lagging behind fast movement while zoomed (`Alt+2` / `⌥2`) with speed-proportional compensation and an immediate stop on the first idle tick after fast motion, while keeping the stationary cursor jitter-free. Zoom now always follows the pointer; the old follow-mode setting was removed and migrates automatically.
- **Reliable setup wizard and login-autostart sync**: Completing the setup wizard opened from the island or tray is now recorded, changing settings before the wizard renders no longer marks it as seen, a locked settings file at startup holds autostart, telemetry and update checks (keeping queued telemetry), and the last autostart choice reaches the OS even when toggled quickly or right before quitting.
- **Pin drag fixes and per-window event isolation**: Fixed pins that kept following the cursor after release, stale resize state and leftover layout records, and stopped events meant for one window from reaching others, so timer close-all, pin styles and the update window affect only their target.
- **Safer updates, telemetry, timers and security settings**: The direct installer re-downloads a corrupted installer but keeps it on transient read errors, no telemetry is sent after you turn it off, timers opened just before close-all no longer linger, the release CSP no longer allows the dev server, and users moving from the Store to the direct installer are recognized.
- **Clearer settings errors and co-developer credit**: Settings actions no longer get stuck on network errors, read-only settings disable saving, several preview and list races were fixed, product names were removed from the screen-share description, and the app now credits co-developers Chaltteok-ssaem and Spark-ssaem.

### Install & Update Channels

- **Windows (Microsoft Store · recommended)**: Updates automatically through the Microsoft Store.
- **Windows (direct installer / portable)**: `Shookshok_1.8.6_x64-setup.exe` or `Shookshok_1.8.6_x64-portable.zip` (in-app updates with `minisign` signature and SHA-256 verification).
- **macOS (Apple Silicon)**: `Shookshok_1.8.6_aarch64.dmg` or `Shookshok_1.8.6_aarch64.app.zip` (existing `Shookshok Self Sign` users keep Screen Recording and Accessibility permissions through in-app updates thanks to the same designated requirement).
