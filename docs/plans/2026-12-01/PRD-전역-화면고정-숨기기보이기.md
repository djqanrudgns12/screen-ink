# 슉쇽(ShookShok) 전역 `화면에 고정(pin)` · `고정 숨기기·보이기(pinToggle)` 구현 PRD (v2 · 검수 반영본)

> 한 줄 목표: **macOS(`⌥⇧V` · `⌥⇧H`)와 Windows(`Alt+Shift+V` · `Alt+Shift+H`, Snipaste 프리셋 `F3` · `Shift+F3`)에서 클립보드의 이미지·색상·텍스트를 즉시 화면에 고정하고, 띄워 둔 고정 항목을 포커스·Space 점프 없이 일괄 숨기기/보이기 토글하며, 기존 캡처 핀(`R-CAP-29`)의 잠재 결함까지 함께 해결한다.**

- **문서 상태**: **검수 반영 최종 PRD**
- **작성일**: `2026-12-01`
- **기준 OS**: **macOS 주력** + **Windows 1:1 크로스플랫폼 대칭**
- **로직 검수**: Claude Opus 5.5 XHigh 1차 적대적 검수(`20261130T151607-abf7b8`) + 2차 부작용 4건 코드 대조 검증 완료
- **상위 문서 연계**: [PRD.md](../../PRD.md) · [01-feature-inventory.md](../../prd/01-feature-inventory.md) · [10-design-system.md](../../prd/10-design-system.md)

---

## 1. 배경 · 기존 결함 해결 목록

현재 캡처 모드 내부의 `[화면에 고정]`(`R-CAP-29`, `c-pin`)은 양 OS에서 동작하지만, 전역 단축키 `pin`·`pinToggle`은 `catalog-v1.json`에 `later: true`로 남아 `"준비 중이에요"` 안내만 띄웠다. 이번 구현은 전역 단축키 2종을 완성하는 동시에 기존 핀 코드에 잠재된 결함 6건도 함께 해결한다.

| # | 현재 코드 위치 | 발견된 결함 | 해결 방안 |
|---|---|---|---|
| 1 | `pins.rs`, `capture.rs` | `WebviewWindow::build()` 완료 전 `close` 시 클릭만 삼키는 좀비 창 잔존 | `PinStore` 재조회 + 무조건 `close` 전달 + `PinView` `info === null` 자가 파괴 (3중 방어) |
| 2 | `lib.rs`, `pins.rs` | macOS 일반 `NSWindow` + `show()` + `set_focus()`로 Space 점프·포커스 탈취 | `Role::Pin` (`ScreenInkKeyPanel`, `PIN_LEVEL = 3`, `ALL_SPACES`) + `orderFrontRegardless` / `make_key` |
| 3 | `overlay.rs`, `bmp.rs` | `/pin/<id>`가 알파 마스크 0인 BMP로만 서빙돼 투명 PNG가 검게 뭉개짐 | `has_any_transparency` 판정 + 워커 스레드 사전 PNG 인코딩 캐시 서빙 |
| 4 | `pin.rs`, `pins.rs` | `zoom_rect`가 물리 px 기준이라 타 배율 모니터 이동 후 첫 휠에서 크기 튐 | 모든 핀 기준을 `base_logical`(100% pt/DIP)로 통일 |
| 5 | `ink-platform-macos/src/capture.rs` | macOS 정지 캡처가 `excludingApplications: [me]`로 핀 창까지 제외해 OS 비대칭 | 보이는 핀 `CGWindowID`를 `exceptingWindows`로 백그라운드 예열·포함 |
| 6 | `lib.rs` | OS `⌘W`/`Alt+F4` 닫힘 시 `cap.pins` 불일치, `pin_action` 창-id 미검증 | `WindowEvent::Destroyed` 비동기 동기화(교착 0) + 모든 핀 IPC 창 label 일치 검증 |

---

## 2. 핵심 설계 결정 (D1 ~ D10)

### D1. 비동기 클립보드 읽기 & 잠금 순서 불변식
- **잠금 순서**: 전역에서 **`Ink → PinStore`** 단방향만 허용.
- **`WindowEvent::Destroyed` 교착 방지**: 수신기는 `PinStore`만 잠가 외부 닫힘 여부를 확인하고, 외부 닫힘인 경우에만 **`std::thread::spawn` → `app.run_on_main_thread`**로 이벤트 루프 대기열에 넣어 `InkService::on_pin_window_destroyed(id)`를 호출한다.
- **`HotkeyOutcome::PinFromClipboard(PinReadTicket)`**: `on_hotkey_at("pin", pressed)`는 `Ink` 락 안에서 상태/상한/중복만 <0.1 ms로 판정하고, 락을 푼 뒤 단일 직렬 `ClipboardWorker` + 3초 워치독 스레드로 OS 클립보드 읽기 및 디코딩·PNG 사전 인코딩을 수행한다.

### D2. 클립보드 콘텐츠 판정 규칙 (macOS · Windows)
1. **엄격한 클립보드 전용**: 빈 보드/미지원 형식일 때 `cap.last`로 묵시적 폴백 금지.
2. **비밀/일시 항목 차단**: macOS `ConcealedType`/`TransientType`, Windows `ExcludeClipboardContentFromMonitorProcessing`/`CanIncludeInClipboardHistory=0` 차단.
3. **macOS 권한 사전 확인**: `NSPasteboard.accessBehavior` 조회로 거부 상태면 블로킹 없이 즉시 안내.
4. **파일 URL / `CF_HDROP` 2갈래**: `com.apple.icns` 동반이거나 다중/비이미지 파일/폴더는 텍스트·TIFF 폴백 없이 `UnsupportedFile` 안내; 단일 로컬 이미지 파일(≤ 64 MiB)만 작업 스레드에서 로드; iCloud 미다운로드/원격 볼륨은 `RemoteFile` 안내.
5. **이미지 디코딩·색공간·상한**:
   - macOS: `availableTypeFromArray:`(`png`→`tiff`→`jpeg`→`heic`→`gif`), 압축 ≤ 64 MiB / 비압축 ≤ 160 MiB, `ImageIO` `CopyPropertiesAtIndex` 선검사(`1..=16384`, `≤ 36MP`), `CreateThumbnailAtIndex(WithTransform)` EXIF 회전 반영, 항상 `kCGColorSpaceSRGB` 정규화 + `has_any_transparency`.
   - Windows: RAII `CloseClipboard`로 바이트 복사 즉시 해제 후 디코딩, `"PNG"` → `CF_DIBV5` → `CF_DIB`, `BITMAPINFOHEADER` 32bpp `BI_RGB` 알파 무시, `biSize >= 108` + `AlphaMask != 0`일 때만 알파 인정.
   - `changeCount` / `GetClipboardSequenceNumber()` 기반 `Weak` 캐시.
6. **텍스트·색상**: 읽기 단계에서 최대 `64 KiB` UTF-8 안전 절단, 색상(`#RGB`/`#RRGGBB`/`#RGBA`/`#RRGGBBAA`/`rgb()`/`rgba()`) vs 평문 텍스트(표시 4,000자/30줄 상한, 복사는 전체 원본). HTML 리치 렌더 금지.

### D3. 투명 이미지 서빙 · 메모리 예산
- `has_any_transparency(bgra)` + `encode_png_preserving_alpha` + 워커 사전 인코딩 캐시.
- 상한: `MAX_PINS = 20`, `MAX_TOTAL_PIN_PIXELS = 48_000_000` (≈ 192 MiB BGRA).
- 클립보드 핀은 `remember_capture`에 등록하지 않는다.

### D4. `pinToggle` (`⌥⇧H`) 상태 기계 & 모드 매트릭스
- `InkService.cap.pins`가 SSOT.
- `pins.is_empty()` → 안내 섬; 보이는 핀 ≥ 1 → 전체 숨김; 보이는 핀 == 0 → 전체 보임(`rescue` + 포커스 비탈취).
- 숨김 중 새 핀 생성 시 새 핀만 `visible = true` (개별 보호는 다음 전체 보이기 토글 전까지 유효).
- `Capture`/`Draw` 중 조용히 `Ignored`, `LiveZoom` 중 모드 유지 + `deferred_show` 보류(최종 `Idle`/`Recording` 복귀 시 일괄 표시).

### D5. macOS `Role::Pin` · Windows 대칭 · 캡처 포함 대칭성
- macOS: `ScreenInkKeyPanel`, `PIN_LEVEL = 3`, `ALL_SPACES`, `.focused(false)`, `.accept_first_mouse(true)`, `orderFrontRegardless` / `orderOut` / `make_key`.
- Windows: `WS_EX_TOOLWINDOW`, `SW_SHOWNOACTIVATE` / `SW_HIDE`.
- macOS 정지 캡처 `exceptingWindows`에 보이는 핀 창 포함.

### D6. 논리 단위 `base_logical` · 초소형 여백 틀 · 2계층 DOM
- `base_logical` 기준 줌 + 초거대 이미지 비율 정규화 + 초소형 `MIN_PIN_FRAME_PT = 36.0` 여백 틀.
- 2계층 `PinView.svelte`(`.ink-pin-stage` + `.ink-pin-chrome`) 및 텍스트 실측 `pin_fit` 1회성 경합 방지.

### D7~D10. 트레이 · 단축키 원본 · PDF · i18n
- 트레이 본 줄 = `pins.toggleVisibility`, 우측 버튼 = `pins.closeAll`.
- `shortcut-picker.html` + `extract-shortcut-data.mjs` + `catalog-v1.json` + `layoutModel.js` + `areas/*.json` 일관 갱신.
