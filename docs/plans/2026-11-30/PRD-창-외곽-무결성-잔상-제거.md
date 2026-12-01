# 슉쇽(ShookShok) 창 외곽 무결성 · 투명 테두리/잔상 제거 최종 PRD

> 한 줄 목표: **`screen-ink`의 모든 데스크톱 창(설정 창·트레이 팝오버·플로팅 섬·핀 창·오버레이·확대 HUD·녹화 프레임)과 내부 포털 모달에서 OS 라운드 경계 밖 투명 테두리 돌출, 이중 라운드 틈, 직사각 그림자 잔상, 불투명 이미지 뒤 가려진 테두리, 동적 크기 오측정 및 창 배치 패닉을 전면 제거한다.**

- **문서 상태**: **최종 PRD (승인 완료 · 구현 착수)**
- **작성일**: `2026-11-30`
- **사용자 확정 선택**:
  1. Windows Class A(`ink-settings`, `ink-popover`) 1px 외곽선: **`DWMWA_COLOR_DEFAULT` (`0xFFFF_FFFF`)** 채택 (OS 테마·고대비·활성 상태와 자동 조화)
  2. Windows 트레이 팝오버(`ink-popover`) 표면 재질: **무잔상 불투명 테마 표면 + Windows 11 네이티브 라운드(`DWMWCP_ROUND`) + 네이티브 DWM 그림자(Option `1A`)** 채택 (실제 Windows Mica/Acrylic `DWMWA_SYSTEMBACKDROP_TYPE`는 별도 후속 작업으로 분리)
- **검수 출처**: **Astra 6.2 high** (`codex-cli` · `gpt-6.2-astra` · `model_reasoning_effort="high"`, 읽기 전용 코드·의존성·스크린샷 교차 검수 완료)
- **대상 버전**: Tauri `2.12.7`, `tauri-runtime-wry 2.12.5`, Tao `0.37.3`, Wry `0.57.4`, Windows 11 25H2 (`26200`) / Windows 10 / macOS

---

## 1. 실측 원인 분석 요약

### 1.1 설정 창 (`ink-settings`)
- 업로드 스크린샷(`902×602` px, 100% DPI, 라이트 테마) 픽셀 대조 결과:
  - 바깥 1px 선(`RGB 185/173/152`)은 `tao 0.37.3`의 비장식(decorations=false)·불투명(transparent=false)·네이티브 그림자(shadow=true) 창에 Windows 11 DWM이 적용한 `r ≈ 8px` 둥근 창 클립 경계다.
  - 안쪽 호(`r = 12px` 라이트 / `r = 18px` 다크)는 `.ink-settings-win`이 스스로 적용한 CSS `border-radius: var(--ink-r-window)` + `box-shadow: var(--ink-shadow-window)`이다.
  - 두 반경의 차이로 생긴 네 모서리 초승달 틈 사이로 `body`의 불투명 배경(`--ink-bg: #EFEFEC`)과 CSS `box-shadow`가 노출되면서 "미세한 투명 테두리 돌출 / 모서리 찌꺼기"로 관측되었다.
- `Preview.svelte`가 `SettingsWindow`를 인라인 미리보기로 재사용하므로, 데스크톱 호스트 보정은 반드시 `html[data-view='settings']` 범위로 격리해야 한다.
- `.ink-sidebar` 내부에 절대 위치 `286px` 검색 팝오버(`.ink-search-popover`)가 존재하므로 `.ink-sidebar`에는 `overflow: hidden`을 추가할 수 없다.

### 1.2 트레이 팝오버 (`ink-popover`)
1. **그림자 하드 클립(P1)**: `App.svelte` `.popover-shell`이 `padding: 8px`, `TrayPopover.svelte`가 `0 14px 36px`(라이트) / `0 20px 48px`(다크) 그림자를 주면서 `8px` 경계에서 그림자가 직사각형으로 잘려 회색 잔상 상자가 생긴다.
2. **가짜 유리 흐림(P3)**: 투명 WebView2 위 CSS `backdrop-filter: blur(18px)`는 HWND 뒤 OS 바탕화면을 흐리지 못한다.
3. **잘못된 크기 관찰/측정(P4)**: `App.svelte`의 `fit()`이 `ResizeObserver(shell)`로 관찰하면서 `.ink-popover-open` 애니메이션(`transform: scale(0.98)`) 도중의 `getBoundingClientRect()`를 읽어 `scale(0.98)` 축소 치수 + `16px`로 창 크기를 맞추고, 애니메이션 종료 시 재보정이 누락된다.
4. **배치 클램프 패닉 및 다중 모니터 DPI 오차(P5)**: [lib.rs](../../../crates/tauri-plugin-screen-ink/src/lib.rs)의 `place_popover_near`가 `x.clamp(left + gap, (right - ww - gap).max(left))`를 호출해 작업 영역이 `ww + 2*gap`보다 좁거나 `ww`에 가까우면 `min > max`로 Rust 패닉이 발생할 수 있다. 또한 Windows에서 `WindowEvent::Resized`·`ScaleFactorChanged` 재앵커링이 없고, `W`(HWND 전체)·`V`(`DWMWA_EXTENDED_FRAME_BOUNDS`)·`C`(클라이언트 영역) 차이를 반영하지 않았다.
5. **테마 동기화 부재(P6)**: `DWMWA_USE_IMMERSIVE_DARK_MODE` 및 WebView2 초기 `DefaultBackgroundColor`가 앱 테마와 동기화되지 않았다.

### 1.3 전체 창·모달 감사 결과
| 창 / 표면 | OS 정책 등급 | 주요 발견 사항 | 조치 |
|---|---|---|---|
| `ink-settings` | **Class A** (네이티브 프레임 + 그림자) | 8px DWM 클립 vs 12/18px CSS 라운드·그림자 충돌, 빌드 전 `visible(false)` 순서 필요, 내부 `Dialog.Portal` 5종은 OS 창 클립 내 정상 수용 | `html[data-view='settings']` 평면화 + `apply_class_a` + 테마 동기화 |
| `ink-popover` | **Class A** (Option `1A`) | `padding: 8px` 그림자 클립, `scale(0.98)` 측정 오류, `x.clamp` 패닉 위험, W/V/C 인셋 미보정 | `transparent(false).shadow(true)` + W/V/C 동적 배치 + `padding: 0` + 비변형 자연 치수·상한 스크롤(`popoverFit.js`) + macOS AppKit 라운드/그림자 |
| `ink-island` | **Class B** (투명 캔버스) | `0 14px 36px`(`3σ=54px`) 대비 `PAD_X=52`·`BOTTOM=66` 소폭 부족, `ISLAND_BOTTOM_HEIGHT=100`에서 하단 회피 시 위/아래 그림자 여백 부족, 양쪽 모두 겹칠 때 교차 면적 비교 없음 | `PAD_X=54`, `PAD_TOP=40`, `PAD_BOTTOM=68`, `Dock::Bottom` (`top: 40px`, `bottom: 68px`), 교차 면적 최소 선택 |
| `ink-pin-*` | **Class B** (투명 캔버스) | 부모 `.ink-pin`의 `inset box-shadow`가 CSS 페인팅 순서상 불투명 `<img>` 뒤에 가려짐 | `.ink-pin::after` 오버레이로 이동해 `<img>` 위 + 부모 `opacity` 상속 |
| `ink-overlay-*` | **Class B** (투명 캔버스) | `ensure_overlays` 프리워밍 `w.show()` 전에 투명 배경·Class B DWM 속성이 선행되지 않음 | `show()` 직전 및 `show_raw(true)`/`hide_windows`/시스템 복구 시 `apply_class_b` 강제 |
| `ink-zoom-hud` | **Class B** (투명 캔버스) | 프리워밍 및 표시 시 Class B DWM 속성 명시 필요 | `build()`·`show_hud()`에서 `apply_class_b` 호출 |
| `ink-rec-frame` | **Class B** (투명 캔버스) | macOS에서 `Role::Popover`를 공용해 팝오버에 그림자를 켜면 녹화 프레임에도 그림자가 생길 위험 | `Role::RecordFrame`(그림자 끔) 분리 + `app.css` 투명 명시 |
| `topmost_border.rs` | 외부 창 오버레이 | `DwmGetWindowAttribute` `HRESULT` 미확인으로 Win10/비스타일 프레임 창에도 8px 라운드 테두리 그림 | `is_win11() && hr == 0` 및 `WS_CAPTION\|WS_THICKFRAME` 검사 기반 `target_corner_radius_px` 적용 |

---

## 2. 아키텍처 정책 및 핵심 제약

1. **Class A (네이티브 라운드 + 네이티브 그림자 + 불투명 WebView2/AppKit 라운드)**:
   - 대상: `ink-settings`, `ink-popover`
   - Windows: `decorations(false).transparent(false).shadow(true)` + `DWMWCP_ROUND` + `DWMWA_BORDER_COLOR = DWMWA_COLOR_DEFAULT` + `DWMWA_USE_IMMERSIVE_DARK_MODE` + 불투명 테마 배경색 + 팝오버 `DWMWA_TRANSITIONS_FORCEDISABLED = TRUE`. 표시 전 적용하여 1프레임 깜빡임 제거.
   - macOS: `transparent(true).shadow(true)` + `NSWindow` 비불투명(`setOpaque: NO`, `clearColor`, `setHasShadow: YES`) + `contentView` 레이어 코너 클립(AppKit 소유 레이어 유지) + 리사이즈/배율 변경 시 `invalidateShadow()`.
2. **Class B (완전 투명 캔버스 + 그림자 없음 + CSS 3σ 투명 여백)**:
   - 대상: `ink-island`, `ink-pin-*`, `ink-overlay-*`, `ink-zoom-hud`, `ink-rec-frame`
   - Windows: `decorations(false).transparent(true).shadow(false)` + `DWMWCP_DONOTROUND` + `DWMWA_BORDER_COLOR = DWMWA_COLOR_NONE (0xFFFF_FFFE)` + `DWMWA_TRANSITIONS_FORCEDISABLED = TRUE` + `set_background_color(Some(Color(0,0,0,0)))`.
   - **금지 사항**: `DWMNCRP_DISABLED` 호출 금지(Microsoft 문서상 기존 `DwmEnableBlurBehindWindow` 투명 효과 무효화), `SetWindowLongW`로 `WS_CAPTION`/`WS_EX_LAYERED` 강제 변경 금지(`tao 0.37.3` `apply_diff`와 충돌).
3. **`R-SYS-6` 복구 & 잠금 순서**:
   - `ThemeChange` / `Resume` / `Unlock` / `DisplayChange` 수신 시 반드시 `Ink` 서비스 뮤텍스를 해제한 뒤 Class A 테마 동기화 및 Class B 전 창 복원 실행(STA 재진입·데드락 방지).

---

## 3. 완료 기준 (Acceptance Criteria)
- [ ] 설정 창(`ink-settings`) 라이트/다크 4개 모서리에서 이중 테두리·돌출 찌꺼기·그림자 쐐기 0px.
- [ ] 트레이 팝오버(`ink-popover`) 좌/우클릭 활성화 시 직사각 그림자 잔상 0px, 항목 추가·제거 및 좁은 작업 영역에서도 패닉/잘림 없이 정확한 크기·위치 유지.
- [ ] 플로팅 섬(`ink-island`) 상/하단 도킹 전환 시 그림자 3σ(`54/40/68`) 미잘림 및 `island_hit` 히트박스 정확 일치.
- [ ] 핀 창(`ink-pin-*`) 불투명 이미지 위 1px 주황 테두리 선명히 표시 및 투명도(`opacity`) 연동.
- [ ] `Preview.svelte` 및 `.ink-search-popover` 기존 디자인 100% 보존.
- [ ] Rust (`--workspace`, `ink-platform-windows`, `clippy -D warnings`) 및 UI (`vitest`, `svelte-check`, `i18n:check`, `build`) 전 항목 통과 + Astra 6.2 high 사후 diff 검수 완료.
