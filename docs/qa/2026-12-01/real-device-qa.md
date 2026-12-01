# macOS · Windows 실기기 전수검증 보고서 (2026-12-01)

- **작성일**: 2026-12-01
- **최종 통합 기준**: `origin/feat/foundation` (`1ad9c48`) + 본 QA 수정 통합 커밋 `1a94b0521c1c6bf833880e4f66a6a2dfaffdee31`
- **계획 문서**: [PRD-실기기-전수검증-및-완성도-고도화](../../plans/2026-12-01/PRD-실기기-전수검증-및-완성도-고도화.md)
- **검증 대상(도메인 A~H)**: 10종 칠판 고도화, F1 단일 표면·주석·모자이크, F2 빠른 캡처·완료 프리뷰·탐색기 선택, Alt/⌥+5·6 클립보드 핀·7종 테마·컨텍스트 메뉴, Alt/⌥+1·2 판서·Metal/WGC 실시간 확대·복귀, F1~F12 검증·트레이 팝오버·단축키 한 장·F3 녹화·설정 6탭·업데이트 플로팅 창

---

## 1. 라운드별 검증 이력 요약

| 라운드 | 커밋 | macOS 실기기 | Windows 실기기 (Win 11 Pro 26200) | 핵심 판정 / 변화 |
|---|---|---|---|---|
| **R1** | `b6c7cac` | Retina + 외장 듀얼(서명 `.app`) | `W48` · `W48b` (3840×2160 192 DPI + 1920×1080 96 DPI, RTX 4060) | P0 2건(macOS 핀 `SIGABRT`, 메뉴 교착), P1 5건(Win `pin_fit`/`pin_zoom` 멈춤, macOS `pin_fit` 불가시, `Save As` 경합, `VK_RBUTTON` 잔류, 영문 `900×600` 잘림), P2~P3 다수 발견 |
| **R2** | `83fce8a` | 2차 서명 번들 **Pass** (`0 hotkey`, `launch 287 ms`, `CRASH 11→11`, `pin_fit`, 우클릭 `#2F80ED`, 칠판 `p95 18.0 ms`, `Opt+2` Metal `3840×2160@120Hz` `96 ms`, `F3 3.88 s`) | `W49-real-qa-r2` (239 PNG, `17D29B2C...`) | 1차 P0~P2 핵심 결함(`pin_fit`/`pin_zoom` 멈춤, `Save As` 경합, `VK_RBUTTON`, `Ctrl+,`, `Row` 1,233표본, `CheatSheet`, `ResizeObserver loop`, `F3`) 해소. 잔여 2건: `CapturePage` `900×600` 파일명 입력칸 70px 넘침 + `magnifier.rs:1365` 단위 테스트 1건 |
| **R3** | `7a75acf` (`1ad9c48` 통합) | 3차 서명 번들 **Pass** (`16.66 MiB`, `launch 284 ms`, 기동 `ThemeChange` 1회, `MeasuredFit 198×65`, `#10B981`, 칠판 `46 ms`, `F1 600×400`, `F2 3840×2160`, `CRASH 11→11`) | `W50-real-qa-r3` (`CAEB8DC4...`, `cargo test` 572/572, `27,494` 무결성 0건) | `CapturePage` 파일명 8조합 **286/286 (0px 넘침)**, `magnifier.rs` 및 `F1` 모자이크 243,200/243,200px **Pass**. 단, **설정 테마 변경 직후 핀 우클릭 `Close` 무응답** 및 **`P2-3` 슬래시 경로 탐색기 선택 2/3회** 실패로 R4 진입 |
| **R4** | `1a94b05` (`Windows` 전용 수정) | `cargo test`/`clippy` 재확인(앱 코드는 `7a75acf`와 동일, macOS 실기 결과 재사용) | **`W51-real-qa-r4` 종합 PASS** (`A61E2251...`, 15.8m, `code=0`, `dirty=0`, `cargo test` 574/574) | 전용 비-WebView2 팝업 호스트(`ShookshokPinMenuHost`)로 **테마 변경 직후 핀 `Close` 3/3 (100%)**·**`Copy HEX → Esc`·바깥 클릭** 통과, 셸 COM(`SHOpenFolderAndSelectItems` + `IShellWindows` 검증)으로 **슬래시 경로 탐색기 단일 파일 선택 3/3 (100%)** 달성 |

---

## 2. 도메인(A~H)별 최종 실기기 검증 근거

### A. 10종 칠판 · 보드 피커 · 자동 색 추천 (`b6c7cac` ~ `7a75acf`)
- **macOS (`83fce8a`/`7a75acf`)**: `Option+3` 진입 `46 ms`, 10종 순환 및 `Shift+B` 피커, `+ 새 페이지`, `Cmd+S`, `Option+Shift+1` 직전 판서 복원(`pen latency n=19 p95=18.0 ms`) 통과.
- **Windows (`W48` / `W49`)**: `Alt+3`·`Alt+1 → Shift+B` 양쪽에서 10종 템플릿 전수 선택, 피커와 하단 툴바/상단 섬 HWND 겹침 **0건**, 클릭 뒤 잔존 툴팁 **0건**, 페이지 `1/1 → 2/2 → 1/2`. `board.autoInkColor` ON/OFF 모두 획·상단 섬·툴바 점·커서 고리 색상 일관 확인, 형광펜 왕복/단방향 알파 일관(`0.401~0.481`) 및 일반 판서(`Alt+1`) 색·굵기 비오염 확인, `Ctrl+C/S` 직후 `Esc` 단일 배치 전송(4.65~4.68ms)에서 마지막 획 및 한글 텍스트(`3840×2160` RGB 차이 0) 포함 확인.

### B. F1 영역 캡처 · 단일 표면 · 혼합 DPI (`W48b` / `W49` / `W50` + macOS R2/R3)
- **Playwright (`qa-capture-sync.mjs`, `7a75acf`)**: 60케이스 이음새 `0px`, `ResizeObserver loop = 0`.
- **Windows 혼합 DPI (`W49`, 200% 4K ↔ 100% FHD)**: 물리 좌표 `(3560,250)→(4177,390)` 횡단 캡처에서 양 WebView 및 최종 PNG 모두 `617×140`, 원본 차트 대비 **86,380px 중 차이 0px**(이음부 6px 띠 포함), `CAP-SYNC n=18 RTT p95=1.60ms`, `stale=0`, `reconcile=0`.
- **F1 모자이크(`5`, `W50`)**: 243,200px(640×380) 전부 원본의 20×20 블록 평균색과 일치, 영역 밖 차이 0px.
- **macOS (`7a75acf`)**: `F1` 선택·복사 `600×400` PNG 및 AX 요소 65개 색인 확인.

### C. F2 빠른 캡처 · 완료 프리뷰 · `Save As` 경합 · 탐색기 선택 (`W48b` ~ `W51`)
- **`Save As` 경합 (`W49` / `W50`)**: `F2` 전체 화면(`3840×2160`)의 ‘다른 위치에 저장’ 대화상자를 연 상태에서 `Shift+F2`로 다른 창(`1540×960`)을 캡처한 뒤 원래 대화상자로 저장한 PNG의 SHA-256(`869605719CD303D5E5A0CA1608B9065749185542C37E0CFA987928EF535C5EAB`)이 첫 캡처와 바이트 단위로 일치.
- **`P2-3` 슬래시(`/`) 경로 탐색기 파일 선택 (`W51` `1a94b05`, 3/3 PASS)**:
  - `reveal_path` Windows 구현을 `ink_platform_windows::shell::reveal_file`(STA COM 스레드 `SHChangeNotify(SHCNE_CREATE | SHCNF_FLUSH)` + `ILCreateFromPathW` + `SHOpenFolderAndSelectItems` + `IShellWindows` 검증 및 `SelectItem(0x1D)` 보완)로 전환.
  - 1차(콜드 오픈 `exports`, **646.14ms**), 2차(연속 재시행 `exports`, **502.25ms**), 3차(앱 재시작 + 콜드 오픈 `exports-r3`, **614.19ms**) 모두 중복 창 없이 정확한 폴더와 방금 저장한 PNG 1개만 선택됨을 확인.
- **완료 프리뷰 (`W48b` / `W49`)**: hover 일시정지(>6.14s) 및 포인터 이탈 타이머(3/5/10/15s), 이전 토스트 자기 제외 `0px`(`WDA_EXCLUDEFROMCAPTURE` 프로덕션 플래그) 확인.

### D. 클립보드 핀 · 7종 테마 · 리플로 · 우클릭 메뉴 (`7a75acf` / `W51`)
- **macOS (`7a75acf` = `1ad9c48` `TaoPanel`)**: `Option+5` 텍스트 핀(`stage=MeasuredFit css=198x65 -> 198x65 show=true`), `Option+6` 숨김/표시, `#10B981` 색상 핀 우클릭 복사(`MENU_CLIP=#10B981`), `Esc` 파괴 반복에서 `DiagnosticReports` 신규 크래시 **0건** (`CRASH_BEFORE=11`, `CRASH_AFTER=11`).
- **Windows (`W50` + `W51`)**:
  - `pin_fit`/`pin_zoom`/`pin_reflow` async 전환 후 텍스트 핀 `MeasuredFit`(`120×105`, `show=true`), 일반 마우스 휠 확대·축소(`480×248→600×310→720×372→600×310→480×248` / `240×210→300×263→360×315→300×263→240×210`), 테마 전환 리플로(`frosted-tahoe ↔ studio-window`, `240×210 ↔ 242×214px`) 모두 응답 정지 0건(`WM_NULL` 최대 `W50 9.36ms` / `W51 1.597ms`, `IsHungAppWindow=false` 전 회차 0건).
  - **W51 핀 우클릭 메뉴 (`1a94b05`, 3/3 PASS)**: 설정 창(`Settings`)이 전경인 상태에서 테마 변경(`frosted-tahoe ↔ studio-window`) 직후 **사전 좌클릭 없이 곧바로** 텍스트 핀 우클릭 시 비-WebView2 전용 호스트(`ShookshokPinMenuHost`)로 `#32768` 메뉴가 열리며 3개 새 앱 세션(`PID 8228 / 12820 / 19324`) 모두 `Close` `MF_HILITE=true`(state `128`), 클릭 후 대상 텍스트 핀 HWND만 파괴·색상 핀 유지 **3/3 (100%)** 통과. 또한 사전 좌클릭 없이 `Copy HEX`(`#6A4DB8`) 선택 후 추가 클릭 없이 `Esc`로 닫힘(포커스 복원) 및 메뉴 바깥 클릭 시 메뉴 소멸·설정 전경 유지 확인.

### E. Alt+1/2 실시간 확대 · 원클릭 판서 · 우클릭 복귀 (`W49` / `W50` + macOS R2)
- **macOS (`83fce8a`)**: `Option+2` Metal zero-copy 확대(`drawable=3840x2160 hz=120`, `first frame 96 ms`) + 미니맵 확인.
- **Windows (`W50`)**: `Alt+2` → 좌클릭 판서 → 우클릭 복귀(`zoom_draw return: total=39.3ms warm=true scale=1.20`) → `Esc` 종료 전 단계에서 `GetAsyncKeyState(VK_RBUTTON)` 상위 비트 **0** 확인.

### F·G·H. F키 · 트레이 · 일반 판서 · F3 녹화 · 설정 창 · 치트시트 (`7a75acf` / `W49` / `W50`)
- **트레이 `Ctrl+,` / `⌘,` (`W50` / `W49`)**: 팝오버 전경 상태에서 `Ctrl+,` 입력 뒤 517ms 이내 설정 창 열림 확인; `POPOVER` macOS `.accept_first_mouse(true)` 반영.
- **F1~F3 검증 (`W49`)**: `FKeyVerifyCard`에서 실제 F2/F3 구분 및 F1 통과, 외부 점유 프로세스 충돌 배지 1건(가로 넘침 `0px`) 확인.
- **일반 판서(`Alt+1`) & `F3` 녹화 (`W49` / `W50` / macOS R2)**: 선/사각형/타원/화살표(`1~4`), 텍스트, 지우개, `Ctrl+Z`, `E` 전체 지우기, ‘방금 다시 열기’ 통과; `F3` H.264 MP4 녹화(Windows `1200×740@30` 3.000s 90f, macOS `800×528@30` 3.88s) 후 테스트 MP4 삭제.
- **설정 창 & 치트시트 (`W49` / `W50` + Playwright `7a75acf`)**:
  - `qa-board-visuals.mjs` Chromium+WebKit `totalFindings=0`, `consoleErrorCount=0`.
  - `CapturePage` `File name` 기본값(`Shookshok_{yyyy}{MM}{dd}_{HH}{mm}{ss}`): `560×440`/`900×600` × `ko/en` × `light/dark` 8조합 모두 **286/286 (0px 넘침)** 실측(`W50`).
  - `Row` 설명 1,233개 요소 넘침 `0건`, 48개 탭 조건(131개 스크롤 뷰포트) 통과, `CheatSheet` 중앙 열 한/영 잘림 `0건`, `UpdateFloatingWindow` 344×516px 노출, `ResizeObserver loop` **0건**(`W49`·`W50`·`W51`).

---

## 3. 자동 검증 결과 요약

| 검사 | 커밋 기준 | 결과 |
|---|---|---|
| `cargo test --workspace -- --test-threads=1` (macOS) | `1a94b05` (직접 실행) | 통과 (실패 0) |
| `cargo test --workspace` (Windows `W51`) | `1a94b05` (직접 실행) | **574 passed, 0 failed, 12 ignored** (`shell::tests` 2건 포함) |
| `cargo clippy --workspace --all-targets -- -D warnings` | `1a94b05` (macOS & Win 직접) | 통과 (오류 0) |
| `sh scripts/check-windows.sh` (`--locked --target x86_64-pc-windows-msvc`) | `1a94b05` (직접 실행) | 통과 (`check`·`clippy` 오류 0) |
| `npm.cmd run build` & `cargo build --release --features tauri/custom-protocol` (Win `W51`) | `1a94b05` (직접 실행) | 통과 (exe `A61E2251...FF77`) |
| `node scripts/check-board-assets.mjs` (29 files, 1238.2 KiB) | `7a75acf` (재사용, JS/에셋 미변경) | 통과 |
| `node scripts/check-timer-assets.mjs` (167.4 KB) | `7a75acf` (재사용, JS/에셋 미변경) | 통과 |
| `npm run i18n:check` (1824 keys), `npm test`, `npm run check`, `npm run build` | `7a75acf` (재사용, JS 미변경) | 통과 |
| `qa-settings-responsive.mjs`, `qa-capture-sync.mjs` (60 cases, 0px), `qa-board-visuals.mjs` (Chromium+WebKit 0건) | `7a75acf` (재사용, UI 미변경) | 통과 |

---

## 4. 설계 계약 · OS 제약 · 미실행 항목

1. **`d-mosaic` (`5`) 동작 계약**: `inkEngine.test.js` 및 `captureAnnotate.test.js`가 명시한 대로 모자이크 도구(`5`)는 **F1 캡처 주석 전용**이며, 일반 판서(`Alt+1`/`Alt+3`)에서는 의도적 no-op이다(W50에서 F1 모자이크 243,200/243,200px 픽셀 검증 완료).
2. **Windows `WDA_EXCLUDEFROMCAPTURE` (`affinity = 17`)**: `ink-island`, `ink-capture-toast`, `ink-popover`, `ink-zoom-hud`는 프로덕션 보안/이중비침 방지 플래그로 데스크톱 화면 캡처에서 제외된다. 따라서 표시 중인 외곽선 픽셀은 OS 레벨에서 캡처되지 않으며, 닫힌 직후 배경 잔상 0px 및 창 사각형/DOM 응답/메시지 지연으로 검증했다.
3. **종료 무결성 (`W51` 기준)**: 사용자 Roaming/Local 경로·Python/pip·레지스트리 `27,500`개 항목 전후 차이 **0건**, 클립보드 4포맷 바이트 일치 복원, QA 프로세스·Explorer·디버그 리스너·임시 파일·소스 사본 잔류 **0건**.
4. **본 QA 미실행 범위**: 업데이트 플로팅 창 실제 다운로드·재시작 적용, Windows 125%/150% 시스템 배율 수동 실기, 학교 PC 듀얼 FHD 실측, PresentMon/ETW 프레임 시간 정밀 프로파일링, `1a94b05` 기준 macOS 번들 재빌드(Windows 전용 변경으로 `7a75acf` 서명 번들 3차 결과 유효).
