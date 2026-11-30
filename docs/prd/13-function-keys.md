# 13. 범용 기능 키(F1–F12) 감지 · 실기 검증 · 안내 고도화

## 1. 배경 및 문제 정의

슉쇽의 기본 전역 캡처·녹화 단축키는 `F1`·`F2`·`F3`(`docs/shortcuts/defaults-v1.json`)이지만, 실제 사용자 환경에서는 다음 세 가지 마찰이 발생한다.

1. **macOS Apple 키보드에서 표준 기능 키(`com.apple.keyboard.fnState = true`)를 켠 사용자 → 거짓 경고**:
   - 기존 `shortcuts.rs` 및 `catalog-v1.json`은 시스템 설정을 읽지 않고 macOS 전역 F키에 무조건 `Level::Warn`(*“맥 키보드는 F키에 fn을 함께 눌러야 해요”*)을 부여하며, 충돌 시 대체 추천(`suggestions()`)에서도 F키 후보가 제외된다.
2. **macOS 서드파티 키보드(로지텍·키크론 등) 사용자 → OS 설정과 펌웨어 불일치**:
   - macOS의 “F1, F2 등의 키를 표준 기능 키로 사용”을 켜도 로지텍(Bolt/Unifying/Bluetooth) 등 외장 키보드는 자체 펌웨어(`Fn+Esc`) 또는 제조사 앱(`Logi Options+`) 설정이 우선해 여전히 미디어·특수 기능(밝기·음량·Easy-Switch)이 실행될 수 있다.
3. **Windows 노트북·외장 키보드 사용자 → Fn Lock 무반응 원인 불명**:
   - Windows에는 Fn Lock 상태를 조회하는 공용 OS API가 없어, Fn Lock이 미디어 모드일 때도 앱의 단축키 등록(`RegisterHotKey`)은 성공(`Ok`)으로 보인다. 사용자는 F1을 눌러도 밝기/음소거만 실행되는 원인을 알기 어렵다.

## 2. 목표 및 비목표

### 목표
- **G1. 정확한 상태 판정**: macOS 표준 기능 키가 확인된 환경에서는 거짓 `fn` 경고를 제거하고 추천 후보에 F키를 복원한다.
- **G2. 서드파티·멀티 OS 범용 검증**: macOS(Apple/로지텍/기타)와 Windows(노트북/로지텍/기타) 모두에서 **1초 실기 테스트(`F1` 직접 입력)** 로 실제 `fn` 없이 작동하는지 판별한다.
- **G3. 환경 맞춤형 즉시 해결**: 미동작 시 원인별 안내·딥링크(`시스템 설정`, `Logi Options+`) 또는 1클릭 대안 프리셋(`Fn` 없는 조합) 전환을 제공한다.
- **G4. 무권한·무침습 원칙**: 추가 OS 권한(macOS Input Monitoring, Windows 관리자 권한) 없이 읽기 전용 API만 사용하며, Microsoft Store MSIX 및 개인정보 규칙을 준수한다.

### 비목표
- HID++ 패킷 전송으로 로지텍/서드파티 펌웨어를 직접 수정하지 않는다(`Logi Options+`와 채널 독점 충돌 및 권한 증가 방지).
- 미디어·밝기 키 이벤트(`NX_SYSDEFINED`, `IOHIDManager`, `WH_KEYBOARD_LL`)를 가로채어 사용자 시스템 제어 키를 탈취하지 않는다.
- 타사 앱의 설정 DB(`settings.db` 등)를 수정하지 않는다.

## 3. 기술 타당성 판정 요약

| 접근 | 채택 여부 | 사유 |
|---|---|---|
| HID++ 직접 제어 (`0x40A0`/`0x40A2`/`0x40A3`) | 기각 | `Logi Options+`와 HID++ 채널 독점 충돌, Input Monitoring 권한 필요, 제조사 종속 |
| 미디어 키 가로채기 (`CGEventTap`/`WH_KEYBOARD_LL`) | 기각 | Easy-Switch 등 펌웨어 소비 키는 OS 미도달, 밝기 키 가로채기 불안정, 정상 시스템 키 탈취 |
| 무권한 메타데이터 감지 + 1초 F1 실기 검증 + 맞춤 안내 | **채택** | 추가 권한 0, 전 OS·전 키보드 100% 범용 동작, MSIX 호환 |

## 4. 기능 요구사항

### `R-FKEY-1`: 무권한 키보드 환경 감지 (`KeyboardEnv`)
- **macOS**:
  - `CFPreferencesCopyAppValue("com.apple.keyboard.fnState", kCFPreferencesAnyApplication)`으로 표준 기능 키 여부(`mac_fn_state`) 조회.
  - IOKit(`IOHIDDevice` / `IOHIDEventService`, `PrimaryUsagePage=1`, `PrimaryUsage=6`)에서 `VendorID`, `ProductID`, `Built-In` 읽기(`Transport == "Virtual"` 및 가상 `0:0` 제외).
  - 실행 중인 키보드 앱(`logioptionsplus`·`logioptions`·`karabiner_grabber`) 및 `Logi Options+` 설치 여부 확인.
- **Windows**:
  - `GetRawInputDeviceList` + `GetRawInputDeviceInfoW(RIDI_DEVICENAME)`(`RIM_TYPEKEYBOARD`)에서 USB `VID_XXXX&PID_YYYY`, BLE `VID&..._PID&...`, `ACPI#` 내장 키보드 파싱(`RDP_KBD` 제외).
  - 실행 중인 `logioptionsplus_agent.exe` / `LogiOptionsPlus` 설치 여부 확인.
- **결정적 지문(`fingerprint`)**: `{os}|fn={1|0|u}|dev={정렬된 장치 토큰}` (최대 128자 이내).

### `R-FKEY-2`: 통합 상태 모델 (`FKeyStatus`) 및 지문 영속화
- `StandardConfirmed`: 현재 키보드 지문에서 F1 실기 검증을 통과했거나, macOS `fnState == true`이면서 서드파티 키보드 없이 Apple 키보드만 연결된 경우.
- `MacMediaDefault`: macOS `fnState == false` (또는 미설정).
- `MacThirdPartyUnverified`: macOS `fnState == true`이지만 로지텍 등 서드파티 키보드가 연결되어 실기 검증 전인 상태(권장안).
- `Unknown`: Windows 등 OS에서 Fn Lock을 알 수 없고 실기 검증 전인 상태.
- 사용자가 1초 실기 검증을 통과하면 `keyboard.fkeyVerified`에 현재 `fingerprint`를 저장한다(Undo 스택에 넣지 않음). 키보드를 교체하거나 macOS `fnState`가 바뀌면 지문이 달라져 자동으로 재점검 상태로 돌아간다.

### `R-FKEY-3`: 판정 · 경고 · 추천 로직 고도화
- `FKeyStatus::StandardConfirmed`일 때:
  - 전역 F키에 대한 `shortcut.rule.macFkey` 경고와 `catalog-v1.json`의 정적 `mac / F1~12` 경고를 억제한다.
  - `suggestions()`에서 F키가 정상 `Level::Ok` 후보로 복원된다.
  - `Cmd+F1`, `Ctrl+F1~F3` 등 수식키 조합 시스템 예약 검사는 그대로 유지한다.
- `FKeyStatus::MacThirdPartyUnverified`일 때:
  - 이중 경고를 막기 위해 정적 `mac / F1~12` 경고를 대신해 제조사별 안내(`shortcut.rule.macFkeyLogitech` 또는 `shortcut.rule.macFkeyThirdParty`)를 1건만 표시한다.

### `R-FKEY-4`: 범용 “1초 F1 실기 자가 진단”
- 온보딩(`FirstRunSheet`), 설정 › 단축키(`ShortcutsPage`), 설정 › 일반 › 점검(`GeneralPage`)에 배치.
- `shortcutCapture(true)` 완료를 `await`한 뒤 캡처 단계 `keydown` 리스너를 등록해 OS 전역 F1이 먼저 발동하지 않게 한다.
- `Fn` 동시 눌림(`getModifierState('Fn')`)·수식키 동시 눌림은 안내 후 재시도, 미디어 키 코드는 즉시 실패, `4.5초` 무응답 시 타임아웃 안내, `Esc`는 취소.
- 통과 시 `fkey.verify` 액션으로 즉시 `StandardConfirmed` 반영.

### `R-FKEY-5`: 환경별 맞춤 해결 액션
- **공통 1클릭 탈출구**: `[Fn 없이 쓰는 키로 바꾸기]` → `lefthand` 프리셋(`Win: Alt+Q/W/E`, `Mac: Ctrl+Option+Q/W/E`) 적용.
- **로지텍 감지**: `Fn + Esc` 전환 안내 + `Logi Options+` 표준 기능 키 설정 안내 + `[Logi Options+ 열기]`(설치 시) + Easy-Switch 모델 안내.
- **macOS Apple 미디어 모드**: `[시스템 설정 열기]` (`x-apple.systempreferences:com.apple.Keyboard-Settings.extension`).
- **Windows**: `Fn + Esc` / `Fn + Caps Lock` / 제조사 앱 안내.

### `R-FKEY-6`: 문구 및 치트시트 PDF 동적 동기화
- `StandardConfirmed`일 때 온보딩 `keys` 카드는 확인 문구 표시, PDF 치트시트는 `fn` 주의 팁 대신 일반 커스터마이즈 팁(`pdf.tipStandard`) 사용.
