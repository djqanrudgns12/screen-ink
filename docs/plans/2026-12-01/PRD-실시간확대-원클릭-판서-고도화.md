# PRD — 실시간 확대(`Alt+2` / `⌥2`) 원클릭 판서 통합 고도화 (`R-ZOOM-DRAW`)

- **문서 ID**: `R-ZOOM-DRAW` (`ZOOM-DRAW-1` ~ `ZOOM-DRAW-6`)
- **작성일**: 2026-12-01
- **대상 플랫폼**: Windows 10/11 (`WgcMagnifier` · `WinMagnifier` 폴백) + macOS 14/15 (`MacMagnifier` / ScreenCaptureKit · `NSPanel`)
- **기준 브랜치**: `feat/foundation`
- **관련 기존 문서**:
  - `docs/plans/2026-11-30/PRD-단축키-주석-확대-통일-고도화.md`
  - `docs/plans/2026-11-30/PRD-확대-커서-스타일-고도화.md`
  - `docs/plans/2026-11-30/PRD-캡처-실시간-동기화-마스터플랜.md`
  - `docs/benchmark/zoomit-powertoys-0.94.1.md`, `docs/benchmark/icanzoomit-0.7.2.2.md`

---

## 1. 배경 · 목표 · 확정 의사결정

### 1.1 문제 정의
현재 슉쇽(`screen-ink`)의 실시간 확대(`Alt+2` / macOS `⌥2`)는 커서 추적·휠 배율 조절(`1.0× ~ 8.0×`)·좌클릭 고정·우클릭 해제를 지원한다. 그러나 확대 중에 판서(펜·형광펜·도형·글자 등 `Alt+1` 기능)를 쓰려면 사용자가 키보드로 **`Alt+1` / `⌥1`**을 별도로 눌러야 하며, 판서를 마친 뒤 다른 곳으로 확대 이동하려면 다시 `Esc` → `Alt+2`를 눌러 확대 배율과 위치를 처음부터 다시 잡아야 한다.

수업·발표·코드 리뷰·원격 회의 환경에서는 한 손으로 마우스만 쥔 채 **“확대 이동 → 필요한 자리에 바로 판서 → 판서 지우고 확대 유지한 채 옆으로 이동 → 다시 그 자리에 판서”**를 끊김 없이 반복하는 흐름이 사용자 편의성을 극대화한다.

### 1.2 핵심 목표 (One-Hand Mouse-Only Loop)
1. **원클릭 판서 진입**: `Alt+2` / `⌥2` 실시간 확대 중 **좌클릭 1회**로 현재 확대 배율·위치를 서브픽셀 오차 없이 고정하며 즉시 `Alt+1`과 100% 동일한 판서 모드(`ZoomDraw`)로 진입한다.
2. **원클릭 지우기 & 확대 이동 복귀**: `ZoomDraw` 중 **우클릭 1회**로 그려 둔 판서를 폐기(`keep: false`)하고, **확대 배율·위치를 유지한 채**(판서 중 휠 확대·이동한 값까지 승계) 실시간 확대 이동(`Following`)으로 즉시 복귀한다.
3. **무한 왕복 편의성**: 확대 이동 ↔ 좌클릭 판서 ↔ 우클릭 지우고 이동을 마우스만으로 지연·깜박임·잔상·누수 없이 수십~수백 회 반복할 수 있다.
4. **양 OS 완전 동등 설계**: Windows(WGC 기본 + `WinMagnifier` 화면공유 호환 폴백)와 macOS(ScreenCaptureKit + `NSPanel` + `CGEventTap`, 손쉬운 사용 권한 미허용 시 안전한 폴백 포함)에서 동일한 사용자 모델을 제공한다.

### 1.3 정량 목표 (SLO)
| 지표 | Windows (WGC) | Windows (`WinMagnifier` 폴백) | macOS (SCK) |
|---|---|---|---|
| 좌클릭 → `ZoomDraw` 첫 페인트 (`M-ZD-ENTER`) | p50 ≤ 25 ms, p95 ≤ 45 ms | p50 ≤ 65 ms, p95 ≤ 100 ms | p50 ≤ 45 ms, p95 ≤ 80 ms (`3-DRAW-MAC` 수정 포함) |
| 우클릭 → `LiveZoom` 이동 복귀 (`M-ZD-RETURN`) | p50 ≤ 16 ms, p95 ≤ 30 ms | p50 ≤ 25 ms, p95 ≤ 45 ms | p50 ≤ 16 ms, p95 ≤ 30 ms |
| 전환 간 비확대 바탕화면 플래시 | **0 프레임** | ≤ 1 프레임 (GDI 캡처 필수 구간) | **0 프레임** |
| 우클릭 복귀 시 잔상 잉크(Ghost Ink) | **0 프레임** | **0 프레임** | **0 프레임** |
| 우클릭 복귀 시 배경 앱 컨텍스트 메뉴 누출 | **0건** | **0건** | **0건** |
| 좌표 왕복 정밀도(`to_draw` ⇄ `from_draw`) | `< 1e-6 px` (물리 px 기준) | `< 1e-6 px` | `< 1e-6 px` |
| 100회 연속 좌↔우 왕복 후 메모리/핸들 증가 | RSS 증가 ≤ 15 MB, WebGL 컨텍스트 활성 ≤ 1 | 동일 | 동일 |

### 1.4 확정 의사결정 (2026-12-01 사용자 승인)
| 항목 | 확정 내용 | 근거 |
|---|---|---|
| **결정 1. 좌클릭 동작** | `Alt+2` / `⌥2` 중 좌클릭은 **별도 설정 없이 항상 “화면 고정 + 판서 진입(`ZoomDraw`)”**으로 통일한다. | 고정만 하고 아무것도 안 그려도 `ZoomDraw`가 기존 “고정만” 상태의 완전한 상위 집합이며(원하면 그냥 멈춰 두고 보다가 우클릭으로 해제), 설정 복잡도를 늘리지 않는다. |
| **결정 2. `ZoomDraw` 내 `Esc` 동작** | `esc = "step"` 기준 활성 요소(색 패널 → 도움말 → 활성 획 → 도형 제안 → 텍스트 → 선택)를 순서대로 정리한 뒤, **1× 배율 리셋 단계를 건너뛰고 1회 `Esc`로 확대+판서 전체를 `Idle`(녹화 중이면 `Recording`)로 종료**한다. (`esc = "exit"`는 즉시 전체 종료) | **우클릭 = 지우고 확대 이동 복귀**, **`Esc`/`Alt+2` = 전체 종료**로 역할을 선명하게 분리해 학습 비용과 오동작을 없앤다. |
| **세부 정책 A. `keptInk` 보관** | ① **우클릭 복귀**: 항상 `keep: false` (획 즉시 폐기, 기존 `Alt+1` 보관 잉크 불침범, 보관 토스트 미표시). ② **`Esc`/`Alt+2`/`X` 전체 종료**: `items >= 1 && draw.keep`이면 보관(실수 `Esc` 복구 안전망, `0`항목이면 무소음 종료). | 반복 이동 중 불필요한 보관 알림 폭주와 기존 `Alt+1` 판서 덮어쓰기를 방지하면서, 실제 판서 후 실수로 `Esc`를 눌렀을 때만 `Alt+Shift+1`로 구제한다. |
| **세부 정책 B. `LiveZoom` 중 우클릭** | `LiveZoom(Following)` 상태에서 우클릭은 배경 앱으로 통과시키지 않고 **안전하게 흡수(no-op)**한다(단, 확대 모니터 밖 다른 모니터 클릭은 그대로 통과). | 좌클릭이 판서 진입에 묶여 있는 상태에서 배경 앱 우클릭 컨텍스트 메뉴가 열리면 메뉴 항목을 클릭할 수 없는 UX 함정이 생기며, 퇴장 직후 더블 우클릭·`WM_RBUTTONUP` 누출까지 원천 차단한다. |
| **세부 정책 C. `Alt+1` / `⌥1` 호환** | `LiveZoom` 중 `Alt+1` / `⌥1`을 눌러도 동일한 `ZoomDraw(zoom_linked = true)`로 진입한다. `ZoomDraw` 중 `Alt+1` 또는 `Alt+2`를 누르면 전체 종료(`Idle`/`Recording`)한다. | 기존 단축키 습관을 100% 보존하면서 Warm Pause/Resume·우클릭 복귀 이점을 공유하고, macOS 손쉬운 사용 권한 미허용 환경의 공식 키보드 대체 진입로 역할을 한다. |
| **세부 정책 D. `ZoomDraw` 내 `W`/`K` 칠판** | `ZoomDraw` 중 `W`/`K` 또는 도구 막대 칠판 버튼으로 흰/검은 칠판 배경 전환 가능. 칠판 상태에서 우클릭하면 칠판·획을 폐기하고 원래 확대 화면의 `LiveZoom`으로 복귀한다. | 발표 중 확대 화면 위에서 잠깐 여백 스케치가 필요할 때 유용하며, 복귀 규칙의 일관성을 유지한다. |

---

## 2. 전역 코드 감사 결과 (현황 및 선행 발견 결함)

실제 저장소 전 계층을 정적 감사한 결과, 핵심 구조와 **이번 고도화에 앞서 또는 병행해 반드시 해결해야 할 기존 코드의 숨은 결함 7건**을 확인했다.

### 2.1 현행 아키텍처 심볼 매핑
| 계층 | 주요 파일 · 심볼 | 현재 동작 | 변경 요약 |
|---|---|---|---|
| 도메인 | `crates/ink-domain/src/zoom.rs` (`LiveZoomView`, `PanState`, `to_draw_transform`, `lock_view`, `unlock_view`, `step_view`) | 60Hz `step_view`, `to_draw_transform` 단방향만 존재 | `from_draw_transform`, `apply_draw_transform` 역변환·검증 추가 |
| 도메인 | `crates/ink-domain/src/mode.rs` (`Mode::Draw`, `Mode::LiveZoom`, `on_hotkey`) | `Mode::Draw { session, board, monitor_id, started_ms }` | `zoom_linked: bool` 확장, `ZoomDraw` 내 `zoom`/`draw` 키 종료 규칙 반영 |
| 앱 서비스 | `crates/ink-app/src/live_zoom.rs`, `draw.rs`, `ports.rs`, `state.rs` | `zoom_to_draw`가 `magnifier.stop()` 후 단방향 진입 | `SuspendedZoom` 보관, `pause_zoom_for_draw` / `resume_zoom_from_draw` / `end_suspended_zoom`, `Magnifier` trait 5개 메서드 추가 |
| Windows | `crates/ink-platform-windows/src/wgc_magnifier.rs`, `magnifier.rs`, `events.rs` | `MouseHookMachine` 2상태(`locked`), `WgcMagnifier` 3초 워치독, `focus_window` 단순 `SetForegroundWindow` | `HookMode` 3상태 + `swallow_left_up`/`swallow_right_up`/`220ms` 디바운스, `pause`/`hide_paused`/`resume`(clean `src_tex` + Z-order + FramePool 드레인), 워치독 pause, `focus_window` 강화 |
| macOS | `crates/ink-platform-macos/src/magnifier.rs`, `wheel.rs`, `window.rs`, `freeze.rs` | `NSPanel`(`mag_level = overlay_level - 1`), `WheelTap`, `original_frame()` 조건 불일치 미해결 | `pause`/`hide_paused`/`resume`, `reset_cursor()` 선행 순서 보장, `3-DRAW-MAC` `original_frame()` 수정, `TapMachine` 3상태 + `swallow_right_up`, 무권한 감지 |
| Tauri 플러그인 | `crates/tauri-plugin-screen-ink/src/zoom_hud.rs`, `overlay.rs`, `lib.rs` | `ZoomHudMagnifier` 래퍼, `FrameStore`, WebView2 `SharedBuffer`·메모리 레벨, `cursor_island_placement` | `ZoomHud` pause/resume 숨김·복원, `draw_ready` → `hide_paused()`, WebView2 `NORMAL` 유지, 멀티 모니터 섬 핀 고정 |
| 클라이언트/UI | `packages/ink-client/src/{index,tauri,fake}.js`, `packages/ink-ui/src/lib/ink/{inkEngine,webglBg}.js`, `screens/{DrawOverlay,ZoomHud,DrawZoomPage}.svelte`, `components/{DrawCanvas,DrawToolbar}.svelte`, `models/islandQueue.js` | `rightClick()`이 `rightClickPan` 우선, `escape()`가 `view.s > 1` 1× 리셋 우선, `webglBg.destroy()`가 컨텍스트 미해제 | `zoomLinked` 분기(`returnToZoom`, `escape` 1× 스킵), post-commit rAF `drawReady`, `edgePushCooldownMs`, `WEBGL_lose_context`, 섬 모핑·`modeUses` 보호, `ko`/`en` SSOT |

### 2.2 전역 감사에서 발견한 숨은 결함 7건 (반드시 해결)
| # | 위치 (파일:줄) | 발견된 결함 | 영향 | 해결 시점 |
|---|---|---|---|---|
| **B-1** | `crates/ink-app/src/service.rs:1202` (`start_capture`), `crates/ink-app/src/capture.rs:2120` (`undo_discarded_capture`) | `end_zoom_settled()`와 `end_capture()`만 호출하고 **`end_draw_for_switch()` 누락** | 트레이 캡처·캡처 되살리기 호출 시 `Draw`/`ZoomDraw` 오버레이 및 `suspended_zoom`이 고아로 잔존 | **Phase 0** |
| **B-2** | `packages/ink-ui/src/lib/ink/webglBg.js:295-307` (`destroy()`) | 셰이더/텍스처만 삭제하고 **`WEBGL_lose_context` 미호출** + `canvas.width/height` 미초기화 (`App.svelte:245`는 `{#key drawHere.session}`로 매 좌클릭마다 새 WebGL2 컨텍스트 생성) | 좌↔우 8~16회 반복 시 WebKit/WebView2 `MAX_ACTIVE_WEBGL_CONTEXTS` 초과 → 고화질 Catmull-Rom 비활성화·2D 폴백·VRAM 스파이크 | **Phase 0** |
| **B-3** | `crates/ink-platform-macos/src/magnifier.rs:693-699`, `132-139` (`3-DRAW-MAC` 미해결 기록) | `original_frame()`이 `Placed` 전체 동치(`work` 포함 — Dock/메뉴 막대 미세 변동에도 실패)와 진단 로그 부재로 조건 불일치 시 매번 `SCScreenshotManager` 재캡처 경로(~130 ms)로 빠짐 | macOS 좌클릭 진입이 45 ms 목표를 초과하고 불필요한 34 ms `wait_hidden()` 지연 발생 | **Phase 3** |
| **B-4** | `crates/ink-platform-windows/src/wgc_magnifier.rs:1005` (`WATCHDOG = 3s`) | 60Hz 틱이 멈추면 3초 뒤 WGC 일꾼이 스스로 종료(`lost = true`) | `ZoomDraw` 중 3초 넘게 판서하면 Warm WGC 세션이 조용히 사망 → 우클릭 복귀 실패 | **Phase 2** |
| **B-5** | `crates/tauri-plugin-screen-ink/src/overlay.rs:354-377` (`visibility_changed`) | `ink-overlay`가 숨겨지는 즉시 WebView2 `SetMemoryUsageTargetLevel(LOW)` 호출 | 우클릭으로 `LiveZoom` 복귀할 때마다 V8/Skia/GPU 캐시가 강제 축출되어 다음 좌클릭 진입 지연 증가 | **Phase 2** |
| **B-6** | `crates/tauri-plugin-screen-ink/src/lib.rs:843` (`cursor_island_placement`) | `LiveZoom`/`Draw` 모드 섬도 항상 현재 커서 모니터에 배치 | 듀얼 모니터에서 커서가 보조 모니터를 스치면 확대/판서 상태 섬이 엉뚱한 모니터로 점프 | **Phase 4** |
| **B-7** | `packages/ink-ui/src/lib/models/islandQueue.js:93` (`modeUses`) | `activeMode`가 바뀔 때마다 `modeUses[modeKey]` 증가 | 단일 세션에서 좌↔우를 3번만 왕복해도 신규 사용자 단축키 힌트 3회 카운트가 즉시 소진 | **Phase 4** |

---

## 3. 아키텍처 대안 비교 및 최종 채택

### 3.1 3가지 대안 비교
| 평가 항목 | 안 A: 투명 LiveDraw (실시간 돋보기 위 투명 캔버스) | 안 B: 전환마다 Stop / Start 재생성 | **안 C: Warm Magnifier Pause/Resume + Freeze-on-Click `ZoomDraw` (채택)** |
|---|---|---|---|
| **Windows WGC 자기포획(무한 거울)** | **치명적 불가** — `ink-overlay`는 F3 녹화(`R-REC-2`)를 위해 `WDA_EXCLUDEFROMCAPTURE`를 끄고 있어 WGC가 잉크를 다시 확대 포획하는 무한 피드백 발생 | 없음 | **없음** (일시 정지 + 복귀 시 clean `src_tex` + FramePool 드레인) |
| **F3 화면 녹화(`R-REC-2`) 호환** | WGC 배제 플래그를 켜면 녹화에서 판서가 사라짐 (계약 위반) | 호환 | **100% 호환** (판서가 그대로 녹화되며 `Recording` 상태 유지) |
| **전환 속도 (좌↔우 왕복)** | 0~8 ms | **120 ~ 350 ms** (WGC/D3D11/SCStream/Hook 매번 파괴·재생성, 심한 깜박임) | **좌클릭 ≤ 25 ms(Win)/45 ms(Mac), 우클릭 ≤ 16 ms** |
| **`Alt+1` 기능 완성도** | 휠 배율 시 배경·잉크 1~3프레임 위상차, 스포이트·`Ctrl+C`/`S` 별도 합성기 필요 | 100% | **100%** (펜·형광펜·도형·점선·홀드 보정·텍스트·선택·지우개·실행취소·도구막대·스포이트·복사/저장·칠판·WebGL2 Catmull-Rom) |
| **구현 복잡도 · 유지보수성** | 극상 (이중 렌더 파이프라인) | 하 (단 UX 불합격) | **중** (기존 `DrawOverlay`·`Magnifier`·`to_draw_transform` 자산 100% 재활용) |

### 3.2 채택 근거 요약 (안 C)
1. **엔진 웜 유지(Warm Standby)**: `WgcPipeline`/`SCStream`/`WinMagnifier` 창 스레드와 `MouseHook`/`WheelTap` 스레드를 파괴하지 않고 `pause()` 상태로 유지하므로 재개(`resume`) 시 파이프라인 초기화 비용(100~300 ms)이 **0 ms**다.
2. **원본 프레임 무복사/무재캡처 재활용**: Windows `WgcMagnifier`와 macOS `MacMagnifier` 모두 `original_frame()`으로 확대·커서 합성 전의 깨끗한 원본 `Frame`을 즉시 꺼낼 수 있어, 화면을 숨기고 다시 찍을 필요 없이 `DrawOverlay`가 동일 픽셀을 `to_draw_transform`으로 서브픽셀 정밀도로 표시한다.
3. **안전한 폴백 일관성**: `original_frame()`이 `None`인 경로(Windows `WinMagnifier` 폴백 또는 일시적 프레임 미준비)에서도 동일한 `Magnifier` trait 계약을 따르며, 스레드만 웜 유지한 채 `Cmd::Hide` + `DwmFlush` → GDI `BitBlt` → `Cmd::Resume`(16 ms)로 자연스럽게 저하된다.

---

## 4. 정밀 상태 기계 · 데이터 계약 · 좌표 수학 증명

### 4.1 전체 모드 상태 기계
```mermaid
stateDiagram-v2
    [*] --> Rest: Idle 또는 Recording
    Rest --> LiveZoom: Alt+2 / ⌥2
    LiveZoom --> ZoomDraw: 좌클릭 (확대 모니터 내) 또는 Alt+1 / ⌥1
    note right of ZoomDraw
        Mode::Draw { zoom_linked: true }
        + self.zoom.suspended = Some(SuspendedZoom)
        Magnifier = Paused (Warm, 숨김)
        HookMode = Paused (LeftUp 1회 흡수)
        z-exit(Esc) 전역 단축키 해제
    end note

    ZoomDraw --> LiveZoom: 우클릭 (캔버스, keep=false, view 승계)
    note left of LiveZoom
        Magnifier.resume(updated_frame)
        HookMode = Active (RightUp 1회 흡수 + 220ms 디바운스)
        PanState = Following (120ms 재연결 블렌드)
        z-exit(Esc) 전역 단축키 재등록
    end note

    LiveZoom --> Rest: Esc / Alt+2 / 잠금·절전·디스플레이변경
    ZoomDraw --> Rest: Esc(step 정리 후 1회) / Alt+2 / Alt+1 / 닫기(X) / 잠금·절전·디스플레이변경
    ZoomDraw --> OtherMode: F1 / F2 / Shift+F1 / Shift+F2 / Alt+F1 / Alt+3 / F3(시작)
    note right of OtherMode
        end_draw_for_switch()가
        Draw + suspended_zoom 모두 정리
        (필요 시 wait_hidden 포함)
    end note
```

### 4.2 전역 입력 × 상태 전이 진리표
| 현재 상태 | 입력 / 사건 | 다음 상태 | `Magnifier` 동작 | `keptInk` · 섬 · 부수효과 |
|---|---|---|---|---|
| `LiveZoom(Following)` | **좌클릭**(확대 모니터 내) | `ZoomDraw` | `original_frame()` 취득 → `pause()` → `draw_ready`(post-commit) 시 `hide_paused()` | `z-exit` 해제, `ZoomHud` 숨김, `IslandKind::End` 없이 `ZoomDraw` 섬으로 모핑 |
| `LiveZoom(Following)` | **좌클릭**(다른 모니터) | `LiveZoom` 유지 | 변경 없음 (훅이 OS로 통과) | 보조 모니터 앱 정상 클릭 가능 |
| `LiveZoom(Following)` | **우클릭**(확대 모니터 내) | `LiveZoom` 유지 | 훅이 이벤트 흡수 (no-op) | 배경 앱 컨텍스트 메뉴 미노출 |
| `LiveZoom(Following)` | **휠 / 트랙패드** | `LiveZoom` 유지 | 배율 `1.0× ~ 8.0×` 갱신 | `1.0×`에서도 종료하지 않음 |
| `LiveZoom(Following)` | **`Alt+1` / `⌥1`** 또는 트레이 판서 | `ZoomDraw` | 좌클릭과 동일 (`pause_zoom_for_draw`) | macOS 무권한 환경 키보드 폴백 겸용 |
| `LiveZoom(Following)` | **`Esc` / `Alt+2`** | `Rest`(`Idle`/`Recording`) | `stop()` | `IslandKind::End` |
| `ZoomDraw` | **좌클릭 / 드래그 / 도구·색·글자·복사·저장** | `ZoomDraw` 유지 | `Paused` 유지 | `Alt+1`과 100% 동일 동작 |
| `ZoomDraw` | **휠 / `Space+드래그` / 가장자리 밀기** | `ZoomDraw` 유지 | `Paused` 유지 | `DrawCanvas` `view.{s, tx, ty}` 갱신 (우클릭 복귀 시 승계) |
| `ZoomDraw` | **우클릭**(캔버스, 비드래그·비스포이트) | `LiveZoom(Following)` | `resume(updated_frame)` → `overlay.hide` → FramePool 드레인 | **`keep: false`**, 기존 `keptInk` 불변, `z-exit` 재등록, `ZoomHud` 복원, `IslandKind::End` 없이 `LiveZoom` 섬으로 모핑 |
| `ZoomDraw` | **`Esc`** (`esc = "step"`) | 활성 요소 정리 → 없으면 `Rest` | 전체 종료 시 `stop()` + `suspended = None` | 1× 리셋 **건너뜀**. `items >= 1 && draw.keep`이면 보관 + 결과 섬 |
| `ZoomDraw` | **`Esc`** (`esc = "exit"`) | `Rest` | `stop()` + `suspended = None` | 즉시 전체 종료 (`items >= 1 && draw.keep` 시 보관) |
| `ZoomDraw` | **`Alt+2` / `Alt+1` / 도구막대 `X`** | `Rest` | `stop()` + `suspended = None` | 전체 종료(늦은 `drawFinish`로 보관 가능, `Alt+2` 시 재확대 금지!) |
| `ZoomDraw` | **`Alt+3`(칠판) / `F1` / `F2` / `Shift+F1` / `Shift+F2` / `Alt+F1` / `reopen_capture` / `undo_discarded_capture`** | 해당 대상 모드 | `end_draw_for_switch()` → `stop()` (미숨김 시 `wait_hidden()`) | `suspended_zoom` 잔존 0건 보장 후 대상 모드 진입 |
| `ZoomDraw` | **`Lock` / `Suspend`** | `Rest` | `stop()` + `suspended = None` | 조용히 전체 정리 |
| `ZoomDraw` | **`DisplayChange`** | `Rest` | `stop()` + `suspended = None` | `island.draw.displayChanged` 안내 |
| `ZoomDraw` → 우클릭 | `zoom.shareCompat`가 판서 중 바뀜 | `LiveZoom(Following)` | `stop()` 후 새 백엔드로 `start_frame(updated_frame)` | 설정 변경 즉시 반영, 깨짐 0건 |
| `ZoomDraw` → 우클릭 | `magnifier.resume()` 실패(DXGI 유실 등) | 1회 `start_frame` 재시도 → 실패 시 `Rest` | `stop()` → 1회 콜드 재시작 → 실패 시 정리 | 실패 시 `island.zoom.failed` 문제 섬, 좀비 훅 0건 |

### 4.3 3-State 원자적 훅 상태 기계 (`HookMode`)
Windows `MouseHookMachine`(`wgc_magnifier.rs` / `magnifier.rs`)과 macOS `TapMachine`(`wheel.rs`)은 스레드 안전·무잠금(`AtomicU8` + `AtomicBool` + `AtomicU64`) 3-상태 기계를 공유한다.

| `HookMode` 값 | 상태 | `Wheel` | `LeftDown` | `LeftUp` | `RightDown` | `RightUp` | `Esc` (Mac) |
|---|---|---|---|---|---|---|---|
| `0 = Active` | `LiveZoom` 활성 | 확대 모니터 내 가로채기 → `ZoomInput::Wheel` | 확대 모니터 내 가로채기 → `HookMode = Transitioning`, `swallow_left_up = true`, `ZoomInput::EnterDraw` 발송 | `swallow_left_up`이면 1회 흡수 후 `false`, 아니면 통과 | 확대 모니터 내 **흡수**(no-op) | `swallow_right_up`이면 1회 흡수 후 `false`; 또는 확대 모니터 내 흡수 | `ZoomInput::Exit` |
| `1 = Transitioning` | 좌클릭 직후 ~ `show_draw()` 완료(약 3~10 ms; 500 ms 안전 타임아웃) | 확대 모니터 내 흡수 | 확대 모니터 내 흡수 (배경 앱 클릭 누출 차단) | `swallow_left_up`이면 1회 흡수 후 `false` | 확대 모니터 내 흡수 | 흡수 | 흡수 |
| `2 = Paused` | `ZoomDraw` 표시 중 | **모두 통과** (`DrawOverlay`로 전달) | **모두 통과** (`DrawCanvas` 획 시작) | **`swallow_left_up == true`면 정확히 1회 흡수 후 `false`**, 이후 모두 통과 | **모두 통과** (`DrawCanvas` 우클릭 복귀) | **모두 통과** | **모두 통과** (`DrawOverlay`로 전달) |

- **핵심 불변식 (`WM_RBUTTONUP → WM_CONTEXTMENU` 누출 차단)**:
  - `DrawOverlay`가 `pointerdown(button === 2)`에서 `drawFinish(ReturnToZoom)`을 호출하면, Rust는 **`overlay.hide(session)`를 부르기 전에** 훅에 `arm_return_from_draw()`를 실행한다:
    1. `swallow_right_up.store(true, SeqCst)` — 곧 도착할 `WM_RBUTTONUP` / `kCGEventRightMouseUp`을 반드시 삼킨다.
    2. `right_debounce_until_ms.store(now_ms + 220, SeqCst)` — 220 ms 내의 실수 더블 우클릭도 흡수한다.
    3. `hook_mode.store(Active, SeqCst)` — `LiveZoom` 입력 수락 재개.
  - 그 직후 `overlay.hide(session)`을 호출하므로, 사용자가 40~150 ms 뒤에 우클릭 손가락을 떼더라도 `WM_RBUTTONUP`은 훅에서 깔끔히 소멸되고 배경 앱(Explorer, Chrome, PowerPoint, VS Code)에 컨텍스트 메뉴가 **단 1회도 뜨지 않는다**.
  - **macOS 무권한 폴백(`WheelTap == None`)**: `DrawSession.defer_right_click_up = true`를 내려 `DrawOverlay`가 `pointerdown(button === 2)`를 표시해 두고 `pointerup(button === 2)`에서 `returnToZoom`을 발송(자신이 `rightMouseUp`을 소비한 뒤 `orderOut`)하므로 권한이 꺼져 있어도 컨텍스트 메뉴가 누출되지 않는다.

### 4.4 Rust / JS 데이터 계약 명세

#### (1) `crates/ink-domain/src/zoom.rs`
```rust
/// 판서 변환 `(s, tx, ty)`(문서 논리 px 기준)를 실시간 확대 연속 뷰포트 `ViewportF`(모니터 내부 물리 px)로 역변환한다.
pub fn from_draw_transform(
    monitor_bounds: PhysRect,
    monitor_scale: f64,
    s: f64,
    tx: f64,
    ty: f64,
) -> ViewportF

/// 판서 종료 시 전달된 최종 뷰를 `LiveZoomView`에 반영하고,
/// 진행 중이던 배율 목표를 일치시킨 뒤 `Following` + 120 ms 재연결 블렌드로 복귀 준비한다.
pub fn apply_draw_transform_and_resume(
    view: &mut LiveZoomView,
    monitor_scale: f64,
    s: f64,
    tx: f64,
    ty: f64,
)
```

#### (2) `crates/ink-domain/src/mode.rs`
```rust
Mode::Draw {
    session: u64,
    board: bool,
    monitor_id: u32,
    started_ms: u64,
    /// `Alt+2` 실시간 확대에서 진입해 우클릭으로 확대 이동 복귀가 가능한 연동 세션 여부.
    zoom_linked: bool,
}
```

#### (3) `crates/ink-app/src/ports.rs` (`Magnifier` trait 확장 — 기본 구현 제공으로 하위 호환)
```rust
pub trait Magnifier: Send {
    // 기존 start / start_frame / update / update_frame / original_frame / stop / wait_hidden 유지
    fn pause(&mut self) -> Result<PauseOutcome, String> {
        self.stop();
        Ok(PauseOutcome::StoppedFallback)
    }
    /// `DrawOverlay` 첫 페인트 커밋(`draw_ready`) 직후 일시 정지 배경 창을 숨긴다.
    fn hide_paused(&mut self) {}
    /// 일시 정지된 돋보기를 지정된 뷰포트로 즉시 재개한다.
    /// `overlay_hwnd_hint`(Win)로 `SetWindowPos(mag, overlay)` Z-순서 배치를 지원한다.
    fn resume_frame(&mut self, frame: MagnifierFrame, overlay_hint: Option<isize>) -> Result<(), String> {
        let _ = (frame, overlay_hint);
        Err("resume not supported".into())
    }
    /// `overlay.hide()` 직후 호출 — WGC FramePool 드레인·커서 동기화·훅 재활성화 마무리.
    fn finish_resume(&mut self, frame: MagnifierFrame) {
        let _ = frame;
    }
    /// `show_draw()` 완료 직후 `HookMode::Transitioning → Paused` 전환.
    fn mark_draw_visible(&mut self) {}
    /// 좌클릭 가로채기 훅이 실제로 활성인지(macOS 손쉬운 사용 권한 미허용 시 false).
    fn supports_click_draw(&self) -> bool { true }
}

pub enum PauseOutcome {
    /// 돋보기 창을 화면에 동결 유지(Zero-Flicker 2단계 숨김 대기).
    FrozenBackdrop,
    /// `WinMagnifier` 폴백 등: `pause()` 단계에서 이미 숨김 완료(스레드는 Warm 유지).
    HiddenWarm,
    /// Warm pause 미지원: 기존 stop 폴백.
    StoppedFallback,
}
```

#### (4) `crates/ink-app/src/live_zoom.rs` · `state.rs` · `draw.rs`
- `ZoomInput`: 기존 `Lock`/`Unlock`을 유지(하위 호환·직접 호출 단위 테스트)하되, `EnterDraw { session: Option<u64>, cursor: Option<PhysPoint> }` 추가(또는 `Lock`이 `LiveZoom`에서 `pause_zoom_for_draw`를 호출하도록 단일 진입로 매핑 — `ZoomInput::Lock`의 의미를 “고정+판서 진입”으로 통합하고 `ZoomCommand::EnterDraw`로 명시화).
- `SuspendedZoom` (`crates/ink-app/src/live_zoom.rs`):
  ```rust
  pub(crate) struct SuspendedZoom {
      pub zoom_session: u64,
      pub monitor_id: u32,
      pub monitor_scale: f64,
      pub view: LiveZoomView,
      pub layout_fingerprint: String,
      pub share_compat: bool,
      pub backdrop_visible: bool,
      pub paused_at: Instant,
  }
  ```
- `DrawSession` (`crates/ink-app/src/state.rs`):
  - `zoom_linked: bool` (`#[serde(default)]`) — UI가 `ZoomDraw` 전용 우클릭·`Esc`·도구 막대·섬 동작을 활성화.
  - `defer_right_click_up: bool` (`#[serde(default)]`) — macOS 무권한(`!supports_click_draw()`) 시 `pointerup`에서 우클릭 복귀를 발송.
- `DrawFinish` (`crates/ink-app/src/draw.rs`):
  ```rust
  #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
  #[serde(rename_all = "camelCase")]
  pub enum DrawFinishAction {
      #[default]
      Exit,
      ReturnToZoom,
  }

  pub struct DrawFinish {
      pub session: u64,
      #[serde(default)]
      pub action: DrawFinishAction,
      #[serde(default)]
      pub keep: bool,
      #[serde(default)]
      pub kept: Option<KeptPayload>,
      /// `ReturnToZoom` 시 현재 `DrawCanvas` 뷰 변환(휠 확대·팬 승계용).
      #[serde(default)]
      pub view: Option<DrawViewTransform>,
  }
  ```
- `IslandEvent` (`crates/ink-app/src/state.rs`):
  - `monitor_id: Option<u32>` (`#[serde(default, skip_serializing_if = "Option::is_none")]`) — `LiveZoom` 및 `Draw` 모드 섬이 생성된 모니터에 핀 고정되도록 추가.

### 4.5 좌표 양방향 변환 수학 증명 (`to_draw_transform` ⇄ `from_draw_transform`)
모니터 `M`의 물리 사각형을 `(m.x, m.y, m.w, m.h)`, DPI 배율을 `ms > 0`, 확대 배율을 `s ∈ [1.0, 8.0]`, 모니터 내부 연속 원본 원점을 `(ox, oy)`라 하면:

- **정변환 (`LiveZoom → ZoomDraw`, `zoom.rs:467`)**:
  $$s' = s, \quad tx = -\frac{ox}{ms}\cdot s, \quad ty = -\frac{oy}{ms}\cdot s$$
  판서 문서 크기(논리 px)는 $(W_d, H_d) = (m.w / ms, m.h / ms)$이며 화면 CSS 좌표 $(x_{css}, y_{css}) = (x_d \cdot s + tx, y_d \cdot s + ty)$이다. 따라서 화면 좌상단 $(0, 0)$에 대응하는 문서 점은 $x_d = -tx/s = ox/ms$, 즉 물리 원본 픽셀 $x_d \cdot ms = ox$와 정확히 일치한다.
- **역변환 (`ZoomDraw → LiveZoom`, 신규 `from_draw_transform`)**:
  $$s_{z} = \text{clamp}(s, 1.0, 8.0)$$
  $$w_f = \frac{m.w}{s_z}, \quad h_f = \frac{m.h}{s_z}$$
  $$ox_{z} = \text{clamp}\!\left(-\frac{tx}{s_z}\cdot ms,\; 0,\; \max(0, m.w - w_f)\right)$$
  $$oy_{z} = \text{clamp}\!\left(-\frac{ty}{s_z}\cdot ms,\; 0,\; \max(0, m.h - h_f)\right)$$
- **항등 정리**: 유효한 임의의 `LiveZoomView`에 대해 `from_draw_transform(to_draw_transform(v))`를 적용하면:
  - $ox \in [0, m.w - m.w/s]$이므로 클램프가 무변형(no-op)이며,
  - $|ox_z - ox| < 10^{-9}\text{ px}$, $|oy_z - oy| < 10^{-9}\text{ px}$, $|s_z - s| < 10^{-12}$가 성립한다.
- **특수 경계 증명**:
  - `s = 1.0`: $w_f = m.w \implies \max(0, m.w - w_f) = 0 \implies (ox_z, oy_z) = (0, 0)$ (부동소수 `-0.0` 방지를 위해 `0.0` 정규화).
  - **음수 가상 원점 모니터**(예: 좌측 보조 모니터 `m.x = -1920, m.y = -320`): `ox, oy`가 모니터 로컬 좌표이므로 가상 원점 부호와 무관하게 100% 동일.
  - **분수 DPI (`1.25`, `1.5`, `1.75`, `2.5`)**: 정변환의 `/ ms`와 역변환의 `* ms`가 정확히 상쇄되며 `WebGL2` 배경 셰이더(`computeBgShaderParams`)의 `originX = (-tx / s) * (texW / docW) = (-tx / s) * ms = ox`와 픽셀 단위로 일치한다.

---

## 5. OS별 저수준 파이프라인 & 타이밍 시퀀스

### 5.1 Windows WGC — 좌클릭 진입(Zero-Flicker) & 우클릭 복귀(Zero-Flash + Zero-Ghost-Ink)
```mermaid
sequenceDiagram
    participant Hook as WH_MOUSE_LL (Hook Thread)
    participant Svc as InkService (Main Thread)
    participant WGC as WgcMagnifier (Render Thread)
    participant Ov as ink-overlay (WebView2)

    Note over Hook,Ov: [1] 좌클릭 진입 (LiveZoom → ZoomDraw)
    Hook->>Hook: LeftDown(확대 모니터) → HookMode=Transitioning, swallow_left_up=true (동기)
    Hook->>Svc: ZoomInput::EnterDraw(session, cursor)
    Svc->>Svc: unregister_zoom_keys() (Esc 해제), ZoomHud.hide()
    Svc->>WGC: original_frame() (D3D11 스테이징 복사, ~3-6ms)
    Svc->>WGC: pause() → 워치독 정지, 마지막 확대 SwapChain 프레임 화면에 동결 유지
    Svc->>Ov: show_draw(ds, frame) → HWND_TOPMOST(WGC 위) + focus_window(강화) + SharedBuffer 게시
    Svc->>Hook: mark_draw_visible() → HookMode=Paused (단, swallow_left_up 유지)
    Svc->>Svc: ZoomDraw 모드 섬 전송 (IslandKind::End 없이 모핑)
    Ov->>Ov: WebGL2 배경 첫 페인트(to_draw_transform) → 1 post-commit rAF 대기
    Ov->>Svc: draw_ready(session)
    Svc->>WGC: hide_paused() → ShowWindow(mag_hwnd, SW_HIDE) (오버레이 뒤에서 숨김 = 0 플래시)

    Note over Hook,Ov: [2] 우클릭 복귀 (ZoomDraw → LiveZoom)
    Ov->>Svc: draw_finish(session, action=ReturnToZoom, keep=false, view={s,tx,ty})
    Svc->>Svc: apply_draw_transform_and_resume(view) (Following + 120ms 블렌드)
    Svc->>WGC: resume_frame(updated_frame, Some(overlay_hwnd))
    WGC->>WGC: 깨끗한 동결 src_tex를 새 viewport로 1회 렌더 → SetWindowPos(mag_hwnd, overlay_hwnd, SHOWNA)
    Svc->>Hook: arm_return_from_draw() → swallow_right_up=true, debounce=220ms, HookMode=Active
    Svc->>Ov: overlay.hide(session) → SW_HIDE (아래의 깨끗한 확대 WGC 즉시 노출 = 0 플래시 · 0 잔상)
    Svc->>WGC: finish_resume() → DwmFlush(1 VSync) → 대기 중 WGC FramePool 전량 드레인 → 실시간 수신 재개 + 워치독 리셋
    Svc->>Svc: register_zoom_keys() (Esc 재등록), ZoomHud.show(updated_frame), LiveZoom 섬 모핑
    Hook->>Hook: 50ms 뒤 WM_RBUTTONUP 도착 → swallow_right_up으로 깔끔히 흡수 (컨텍스트 메뉴 0건)
```

### 5.2 Windows `WinMagnifier` 폴백 (`zoom.shareCompat == true` 또는 `Smooth`/`Instant`)
- **진입 (`pause`)**: `WinMagnifier`는 `original_frame() == None`이므로 `pause()`에서 `WC_MAGNIFIER` 호스트 스레드·창·`MouseHook`을 유지한 채 `Cmd::Hide` + `DwmFlush()`로 화면만 비운다(`PauseOutcome::HiddenWarm`). 이어 `screen.capture`가 GDI `BitBlt(SRCCOPY | CAPTUREBLT)`로 깨끗한 원본을 캡처하고 `show_draw()`를 띄운다.
- **복귀 (`resume_frame`)**: `overlay.hide(session)` 후 `Cmd::Resume(updated_frame)`으로 `MagSetWindowSource` + `MagSetWindowTransform` + `ShowWindow(SW_SHOWNA)` 실행(스레드/창 재생성 0회, ~16 ms).
- **포커스 강화 (`crates/ink-platform-windows/src/events.rs:focus_window`)**:
  - `WH_MOUSE_LL` 진입은 `RegisterHotKey`와 달리 Windows Foreground Lock 제한에 걸릴 수 있다.
  - 1차 `SetForegroundWindow(hwnd)` 실패 시: `fg = GetForegroundWindow()`, `!IsHungAppWindow(fg)` 확인 후 `AttachThreadInput(my_tid, fg_tid, TRUE)` → `BringWindowToTop(hwnd)` + `SetForegroundWindow(hwnd)` → `AttachThreadInput(..., FALSE)` 실행, 이어 `WebView2` 컨트롤러에 `MoveFocus(COREWEBVIEW2_MOVE_FOCUS_REASON_PROGRAMMATIC)` 호출.
- **WebView2 메모리 레벨 유지 (`crates/tauri-plugin-screen-ink/src/overlay.rs:354`)**:
  - `ZoomDraw` → `LiveZoom`으로 `ink-overlay`를 숨길 때는 `keep_warm_overlay` 플래그를 세워 `SetMemoryUsageTargetLevel(LOW)` 강등을 유예한다. `LiveZoom`이 `Idle`/`Recording`으로 완전히 종료될 때 `LOW`로 복귀시켜 유휴 메모리(`R-PERF`)와 왕복 응답성을 동시에 달성한다.

### 5.3 macOS (`MacMagnifier` · ScreenCaptureKit · `NSPanel` · `CGEventTap`)
- **Z-Order 이점 (검증 완료)**:
  - `mag_level()` = `overlay_level() - 1` (`CGShieldingWindowLevel() - 1`)
  - `ink-overlay-<id>` = `overlay_level()` (`CGShieldingWindowLevel()`)
  - `ink-island` = `island_level()` (`overlay_level() + 1`)
  - 즉 `MacMagnifier` `NSPanel`이 이미 `ink-overlay` 정확히 1층 아래에 존재한다.
- **좌클릭 진입 (`pause` → `draw_ready` → `hide_paused`)**:
  1. `original_frame()` 취득 (아래 `3-DRAW-MAC` 수정 포함 → `SCScreenshotManager` 호출 0회!).
  2. `MacMagnifier::pause()`: `p.cursor.setHidden(true)` + `live.cursor.restore()`(OS 커서 복구), `WheelTap` `HookMode::Transitioning`, `SCStream` 샘플 전달만 일시 중지(스트림은 웜 유지, `NSPanel`은 `overlay_level() - 1`에 동결 유지 → `PauseOutcome::FrozenBackdrop`).
  3. `show_draw()`: `ink-overlay`가 `NonactivatingPanel` + `make_key()` + `NSTextInputContext` 활성화로 `overlay_level()`(위층)에 표시 (전체 화면 Space 비이탈, 한글 IME 안전).
  4. `draw_ready`(post-commit rAF) → `MacMagnifier::hide_paused()`가 `p.window.orderOut(None)` 실행 (0 플래시!).
- **우클릭 복귀 (`resume_frame` → `overlay.hide` → `finish_resume`) — `reset_cursor()` 순서 엄수**:
  1. `MacMagnifier::resume_frame(updated_frame, None)`: `p.image.setContentsRect(cg(r))` + `CATransaction::flush()` + `p.window.orderFrontRegardless()` (여전히 `overlay_level() - 1`, 오버레이 뒤쪽!).
  2. `WheelTap::arm_return_from_draw()` (`swallow_right_up = true`, 220 ms 디바운스, `HookMode::Active`).
  3. `overlay.hide(session)`: **`window::reset_cursor()`**를 `ink-overlay`가 커서 아래 있는 상태에서 먼저 실행해 WebKit `cursor: none` 투명 커서 잔류 버그를 방지한 뒤 `orderOut(None)` 실행 → 아래의 `MacMagnifier` 즉시 노출 (0 플래시!).
  4. `MacMagnifier::finish_resume(updated_frame)`: `excludes_self == true`면 즉시 스트림 전달 재개(우리 앱 제외 필터로 잔상 0건), `excludes_self == false`면 1프레임 드레인 후 재개; 마지막으로 `live.cursor.sync(...)` 실행(`reset_cursor()` 이후이므로 커서 충돌 0건!).
- **`3-DRAW-MAC` `original_frame()` 조건 불일치 근본 수정**:
  - `magnifier.rs:695`의 `screen_of(live.monitor) != Some(&live.placed)` 비교를 `work` 영역 변동을 무시하는 `(display, phys, scale)` 동치 비교로 완화.
  - `magnifier.rs:132-155` 각 실패 분기(`excludes_self`, `screen_mismatch`, `no_pb`, `size_mismatch`, `format_mismatch`, `lock_failed`, `copy_rows_failed`)에 단일 줄 진단 로그(`log::debug!("mac zoom original_frame miss: reason=...")`) 추가.
  - 앱 초기 캐시 시 `shareable_me()`가 `None`이었던 경우 `open_stream` 직전 1회 강제 갱신해 `excludes_self == true` 확보.
- **손쉬운 사용 권한 미허용 시 Graceful Fallback**:
  - `WheelTap::start()`가 `None`을 반환하면 `MacMagnifier::supports_click_draw() == false`.
  - `LiveZoom` 섬 문구가 자동으로 `"휠 배율 · ⌥1 판서 · Esc 종료"`(또는 권한 안내)로 전환되어 거짓 안내(“좌클릭 판서”)를 방지한다.
  - `⌥1`로 `ZoomDraw` 진입 시 `DrawSession.defer_right_click_up = true`가 전달되어, 우클릭 `pointerup`에서 안전하게 `LiveZoom`으로 복귀한다.
- **`CGEventTap` 타임아웃 방어**:
  - `WheelTap` 콜백은 100% 무잠금(원자 변수 + 메인 큐 비동기 발송)을 유지하고, `kCGEventTapDisabledByTimeout` / `kCGEventTapDisabledByUserInput` 수신 시 즉시 `CGEventTapEnable(tap, true)`로 자가 복구한다.

---

## 6. 사소한 디테일 · 마감도(Craft & Polish) 세부 설계

사용자가 체감하는 “손에 착 감기는 완성도”를 결정하는 9가지 미세 마감 사양이다.

### D-1. Zero-Flicker 2단계 숨김 & M4 계측 분리
- `DrawCanvas.svelte`의 `onFirstPaint`는 캔버스 드로우 직후 동기 호출된다. 이 시점에 곧바로 `hide_paused()`를 부르면 WebView 컴포지터가 스왑하기 전 1프레임 비확대 바탕화면이 비칠 수 있다.
- **설계**:
  - 첫 `paint()` 시점에 `paintMs`를 기록(M4 계측 정확도 유지)하되, `client.drawReady(session, ...)` 호출은 `requestAnimationFrame(() => requestAnimationFrame(...))` 1-프레임 컴포지터 커밋 확인 뒤 전송한다(실제 추가 지연 ≤ 8~16 ms, 사용자에게는 이미 동결된 동일 화면이 보이므로 체감 지연 0 ms).
  - 안전장치: `draw_ready`가 400 ms 내 도착하지 않으면(예: WebView 예외) Rust 타이머/틱에서 자동으로 `hide_paused()`를 강제 호출해 배경 창 고착을 방지한다.

### D-2. `ZoomDraw` 우클릭 상황별 정밀 진리표
| 현재 `DrawOverlay` 내부 상태 | 우클릭 위치 | 확정 동작 | 이유 |
|---|---|---|---|
| 기본(대기/펜/형광펜/도형/지우개/선택/1× 포함) | 캔버스 위 | **즉시 `returnToZoom(view)` (`keep: false`)** | 핵심 1-클릭 루프. `rightClickPan` 설정 무시 |
| 획/도형/마키 드래그 중 (`this.gesture != null`, 좌버튼 눌림) | 캔버스 위 | **무시(no-op)** | 선을 긋다가 실수로 우클릭을 스쳤을 때 작업 전체가 날아가는 사고 방지 |
| 스포이트 활성 (`eyedropperActive == true`) | 캔버스 위 | **스포이트만 취소** (`ZoomDraw` 유지) | 스포이트 취소 관례 유지 |
| 텍스트 입력 중 (`editing != null`) | `<textarea>` 밖 캔버스 | 텍스트 입력 취소 후 **`returnToZoom(view)`** | 즉시 확대 이동 복귀 |
| 텍스트 입력 중 (`editing != null`) | `<textarea>` 안 | 기본 컨텍스트 메뉴 억제, **`returnToZoom` 미실행** (텍스트 편집 보호) | 글자 수정 중 실수 폐기 방지 |
| 도구 막대 / 색·굵기 패널 / 도움말 카드 위 (`isUiTarget`) | UI 요소 위 | `preventDefault()` + `stopPropagation()` (**무시**) | 버튼 클릭 중 실수 복귀 방지 |
| 배경이 `W`/`K` 칠판인 상태 | 캔버스 위 | 칠판·획 폐기 후 **`returnToZoom(view)`** (실시간 화면 복귀) | 일관된 우클릭 복귀 |
| 진입 직후 `data-ready="false"` (T < 15 ms) | 오버레이 루트 | 루트 컨테이너 가드로 **`returnToZoom(initialView)`** 즉시 처리 | 초고속 좌→우 연타 시 먹통 방지 |

### D-3. `ZoomDraw` `Esc` 단계별 진리표
- `draw.esc == "step"` (기본):
  1. `stylePanelOpen` 열림 → 패널 닫기
  2. `helpOpen` 열림 → 도움말 닫기
  3. `eyedropperActive` 활성 → 스포이트 취소
  4. `engine.cancelGesture()` (드래그 중 획 취소)
  5. `engine.dropSuggestion()` (홀드 도형 제안 닫기)
  6. `engine.editing` (텍스트 입력 중 — **한글 IME `isComposing` 중이면 조합 취소에 맡기고 이중 소비 금지**) → 텍스트 확정/닫기
  7. `engine.selection.length > 0` → 선택 해제
  8. `engine.tool === 'pan'` → 팬 해제
  9. **(`view.s > 1` 1× 리셋 단계는 `zoomLinked == true`일 때 건너뜀!)**
  10. **확대+판서 전체 종료 (`action: 'exit'`, `keep: true`) → `Idle`/`Recording`**
- `draw.esc == "exit"`: 1회 즉시 전체 종료 (`Idle`/`Recording`).

### D-4. 상태 섬(Island) 무끊김 스프링 모핑 · `modeUses` 보호 · 멀티 모니터 핀 고정
- `LiveZoom → ZoomDraw` 및 `ZoomDraw → LiveZoom` 전환 시 **`IslandKind::End`를 발행하지 않는다**. 새 `IslandKind::Mode` 이벤트를 직접 전송해 `IslandHost.svelte`가 기존 알약 창을 닫지 않고 크기·문구만 부드럽게 스프링 모핑하도록 한다(`App.svelte`의 120 ms 숨김 타이머 미발동).
- `islandQueue.js`: `ZoomDraw`(`mode: "zoom-draw"`)와 `LiveZoom`(`mode: "zoom"`) 사이의 왕복은 동일 확대 세션 내 전환이므로 `modeUses`를 매 왕복마다 증가시키지 않고 **세션 진입 1회만** 카운트한다(단축키 힌트 3회 노출 기회 보호).
- `lib.rs` `show_island`: `IslandEvent.monitor_id`가 `Some(id)`이면 커서 위치가 아닌 해당 모니터의 `work_area`에 섬을 고정 배치한다.

### D-5. 진입 직후 가장자리 밀기(`edgePush`) 억제
- 사용자가 `LiveZoom`에서 화면 가장자리 근처(예: `x = 1916`)를 좌클릭해 `ZoomDraw`에 진입하면, `DrawCanvas`가 열리자마자 가장자리 자동 팬이 작동해 화면이 흘러갈 수 있다.
- **설계**: `zoomLinked == true` 진입 시 `DrawCanvas`는 `edgePushCooldownMs = EDGE_PUSH_SUPPRESS_MS`와 `initialCursor`를 초기 적용해 사용자가 의도적으로 가장자리로 다시 밀기 전까지 자동 스크롤을 억제한다.

### D-6. `ZoomHud` 커서·미니맵 비겹침 & 복귀 동기화
- `ZoomHudMagnifier::pause()`는 즉시 `ink-zoom-hud` 창을 숨겨 `DrawCanvas`의 브러시 링 커서와 확대 커서(괄호/링/드롭 등)가 이중으로 겹치지 않게 한다.
- `ZoomHudMagnifier::finish_resume(frame)`은 `ZoomDraw`에서 갱신된 `viewport`·`scale`로 `MiniMap`과 커서 후광을 즉시 동기화해 재표시한다.

### D-7. `DrawOverlay` 언마운트 멱등 가드 & 도구 막대 마감
- `DrawOverlay.svelte`의 `returnToZoom(view)`는 호출 즉시 `finished = true`를 설정한 뒤 `client.drawFinish({ session, action: 'returnToZoom', keep: false, view })`를 1회만 전송한다. 언마운트 `$effect` 정리 함수의 `finish()`가 중복 `drawFinish(keep: true)`를 보내지 않는다.
- `DrawToolbar.svelte`: `ZoomDraw` 상태일 때 닫기(`X`) 버튼 툴팁을 `"확대·그리기 닫기 (Esc)"`로 표시해 우클릭(이동 복귀)과 닫기(전체 종료)의 차이를 명확히 한다.

### D-8. 100회 반복 자원 무누수 마감
- `webglBg.js:destroy()`: `webglcontextlost` 리스너를 먼저 제거한 뒤 `gl.getExtension('WEBGL_lose_context')?.loseContext()`를 호출하고 `canvas.width = 0; canvas.height = 0;`으로 GPU 백킹 버퍼와 WebGL2 컨텍스트 슬롯을 즉시 반납한다.
- `DrawCanvas.svelte` 언마운트: `bgBitmap?.close()` 및 2D 캔버스(`inkCanvas`, `liveCanvas`) 크기 `0×0` 초기화.
- `FrameStore`: `overlay.hide(session)` 및 `ReturnToZoom` 직후 이전 세션 프레임 즉시 제거(4K 기준 33 MB/회 누적 0).
- `macOS`: `Panel::set_frame`과 `original_frame()`의 `CVPixelBuffer` `CFRetain`/`CFRelease` 쌍을 단위 테스트·계측으로 검증.

### D-9. i18n · 단축키 한 장 PDF · 설정 UI SSOT 전수 갱신 목록 (`ko` + `en`)
| 파일 | 키 / 항목 | 변경 전 | 변경 후 (`ko` / `en`) |
|---|---|---|---|
| `packages/ink-ui/src/lib/i18n/areas/island.{ko,en}.json` | `island.zoom.detailFollowing` | `휠 배율 · 좌클릭 고정` | `휠 배율 · 좌클릭 판서 · Esc 종료` / `Wheel zoom · Left-click draw · Esc exit` |
| `island.{ko,en}.json` | `island.zoom.detailNoTap` (신규) | — | `휠 배율 · {drawKey} 판서 · Esc 종료` / `Wheel zoom · {drawKey} draw · Esc exit` |
| `island.{ko,en}.json` | `island.draw.detailZoomLinked` (신규) | — | `우클릭 지우고 이동 · 휠 배율 · Esc 종료` / `Right-click clear & move · Wheel zoom · Esc exit` |
| `island.{ko,en}.json` | `island.zoom.detailLocked` | `화면 고정됨 · 휠 배율 · 우클릭 이동` | 레거시 호환 유지(테스트) 또는 deprecated 주석 정리 |
| `draw-ui.{ko,en}.json` | `draw.action.closeZoomDraw` (신규) | — | `확대·그리기 닫기` / `Close zoom & draw` |
| `help.{ko,en}.json` | `help.zoom.d3` 등 확대 안내 | `확대 중 그리기 (Alt+1)` | `좌클릭 즉시 판서 · 우클릭 지우고 확대 이동` 반영 |
| `shortcuts.{ko,en}.json` & `models/cheatSheet.js` & `pdf/layoutModel.js` | `확대 중` 행 | 좌클릭 고정 / 우클릭 해제 | `좌클릭: 고정 + 판서` / `우클릭: 지우고 이동` / `Esc: 전체 종료` 반영 |
| `screens/DrawZoomPage.svelte` & `page.{ko,en}.json` | 확대 설명 부제 | 기존 고정 설명 | 원클릭 판서·우클릭 복귀 동작 요약 반영 |

---

## 7. 자체 시뮬레이션 검증 매트릭스 (18개 시나리오)

구현 전 설계 결함을 전수 소거하기 위해 아래 18개 시나리오를 코드 경로 단위로 시뮬레이션했으며, 모든 시나리오는 Phase 1~5 자동·실기 테스트로 1:1 승격된다.

| ID | 시나리오 | 핵심 위험 | 설계 방어 및 검증 통과 조건 |
|---|---|---|---|
| **S01** | 정상 1회 루프 (`Alt+2` → 휠 `2.4×` → 좌클릭 → 펜 2획 → 우클릭 → `Esc`) | 기본 흐름·픽셀 점프 | `to_draw`/`from_draw` 오차 `< 1e-6 px`, 우클릭 후 `scale == 2.4`, `keptInk == None` |
| **S02** | 5회 연속 이동→판서→이동 루프 | 상태 잔류·섬 깜박임 | 매 회 `IslandKind::End` 0회, `modeUses` 1회만 증가, 이전 획 잔존 0건 |
| **S03** | `ZoomDraw` 내 휠 `2.0×→4.5×` 확대 + `Space` 팬 후 우클릭 | 확대/위치 초기화 | `DrawFinish.view` 역변환으로 `LiveZoom`이 `4.5×` 및 팬 위치 그대로 복귀 |
| **S04** | `LiveZoom`에서 `1.0×`로 축소 → 좌클릭 → 판서 → 우클릭 | 1.0× 우클릭이 `Idle`로 종료되는 버그 | `zoomLinked == true`는 `1.0×`에서도 `returnToZoom` → `LiveZoom(1.0×)` 복귀 |
| **S05** | `LiveZoom` 좌클릭을 **500 ms 길게 누른 채** 유지 후 뗌 | 지연된 `LeftUp`이 `DrawCanvas`나 바탕화면으로 누출 | `swallow_left_up`이 `Paused` 상태에서도 1회 `LeftUp`을 정확히 흡수 |
| **S06** | 50 ms 고속 더블 좌클릭 | 2번째 클릭이 오버레이 표시 전 배경 앱에 누출 | `HookMode::Transitioning`이 `show_draw()` 완료 전 클릭을 흡수 |
| **S07** | 좌클릭 후 **8 ms 미만**(`draw_ready` 전) 즉시 우클릭 | `hide_paused()` 미호출 상태에서 `resume` 꼬임 | `DrawOverlay` 루트 가드 발동 + Rust `backdrop_visible == true` 분기 즉시 재개(0 ms) |
| **S08** | 우클릭 복귀 직후 150 ms 내 **연속 더블 우클릭** + `WM_RBUTTONUP` 지연 도착 | 배경 앱(Chrome/PPT/바탕화면) 컨텍스트 메뉴 팝업 | `arm_return_from_draw()`의 `swallow_right_up` + `220 ms` 디바운스 + `LiveZoom` 우클릭 흡수로 0건 |
| **S09** | `ZoomDraw` 상태에서 **5초 이상** 판서 후 우클릭 | Windows `WgcMagnifier` 3초 `WATCHDOG` 자살 | `paused == true` 중 워치독 중단 + `Cmd::Resume` 시 하트비트 초기화로 100% 복귀 |
| **S10** | `ZoomDraw` 중 `Ctrl+C`/`S` 내보내기 및 `W`/`K` 칠판 전환 후 우클릭 | 내보내기 토스트 후 섬 소실, 칠판 잔류 | 결과 토스트 종료 후 `ZoomDraw` 섬 복원, 우클릭 시 칠판 폐기 & 실시간 화면 복귀 |
| **S11** | `ZoomDraw` 중 `T` 텍스트 + 한글 IME 조합 중 `Esc` 1회, 확정 후 `Esc` 1회 | IME `Esc`가 전체 종료까지 연쇄 발생 | 조합 중 `Esc`는 IME만 처리, 이후 `Esc`는 텍스트 닫기 → 다음 `Esc` 1회로 전체 종료(1× 리셋 스킵) |
| **S12** | `ZoomDraw` 중 `F1`/`F2`/`Shift+F1`/`Alt+3`/`Alt+1`/`Alt+2`/트레이 캡처 | `suspended_zoom` 고아화, 캡처에 돋보기 찍힘 | `end_draw_for_switch()`(`service.rs:1202`·`capture.rs:2120` 포함)가 `Draw + suspended_zoom` 완전 정리(+ 미숨김 시 `wait_hidden`) |
| **S13** | `F3` 화면 녹화 중 `Alt+2` → 좌클릭 판서 → 우클릭 → `Esc` | 녹화 중단 또는 판서 미녹화 | `rest_mode() == Recording` 유지, `ink-overlay` 녹화 포함(`R-REC-2`), 녹화 종료 안 됨 |
| **S14** | 듀얼 혼합 DPI(4K 200% 주모니터 + FHD 100% 음수 원점 보조모니터) | 좌표 어긋남, 보조 모니터 클릭 차단, 섬 점프 | 양방향 오차 `< 1e-6 px`, 보조 모니터 클릭 통과, 섬은 확대 모니터 `monitor_id` 핀 고정 |
| **S15** | Windows `zoom.shareCompat == true` 폴백 및 `ZoomDraw` 중 설정창에서 토글 | 잘못된 백엔드 `resume` 패닉 | `SuspendedZoom.share_compat` 비교 → 변경 감지 시 `stop()` + 새 백엔드 `start_frame` |
| **S16** | macOS 전체 화면 앱 Space(Keynote/Chrome) 위 `⌥2` ↔ `ZoomDraw` | Space 이탈, WebKit `cursor: none` 커서 실종 | `NonactivatingPanel` + `make_key`로 Space 유지, `reset_cursor()` → `orderOut` → `cursor.sync` 순서로 커서 정상 |
| **S17** | macOS 손쉬운 사용 권한 미허용 (`WheelTap == None`) | 좌클릭 무반응인데 섬이 좌클릭 안내, 우클릭 시 컨텍스트 메뉴 누출 | `supports_click_draw() == false` 감지 → 섬 `"⌥1 판서"`, `defer_right_click_up = true`로 `pointerup` 복귀 |
| **S18** | 100회 고속 좌↔우 Soak + `ZoomDraw` 중 절전/잠금/디스플레이 변경/DXGI 유실 | WebGL2 컨텍스트 고갈, VRAM/RAM 누수, 좀비 훅 | `WEBGL_lose_context` + `FrameStore::clear` + `SharedBuffer` 해제(RSS ≤ +15 MB), 시스템 사건 시 100% 정리, DXGI 유실 시 1회 콜드 복구 |

---

## 8. 작업 효율 최우선 Phase 분할 마스터플랜

의존성을 최소화하고 **Phase 1 완료 직후 Phase 2(Win)·Phase 3(Mac)·Phase 4(UI)를 병렬 진행**할 수 있도록 6개 Phase로 분할한다.

```mermaid
flowchart LR
    P0["Phase 0: 선행 결함 수정 · 공용 계약 고정 (ZOOM-DRAW-1)"]
    P1["Phase 1: 도메인 역변환 · 코어 상태기계 · Fake 통합시험 (ZOOM-DRAW-2)"]
    P2["Phase 2: Windows WGC·WinMag·Hook·Focus (ZOOM-DRAW-3)"]
    P3["Phase 3: macOS SCK·NSPanel·WheelTap·3-DRAW-MAC (ZOOM-DRAW-4)"]
    P4["Phase 4: UI·InkEngine·섬 모핑·i18n·PDF (ZOOM-DRAW-5)"]
    P5["Phase 5: 100회 Soak · 계층별 디버깅 · 양 OS 실기 관문 (ZOOM-DRAW-6)"]

    P0 --> P1
    P1 --> P2
    P1 --> P3
    P1 --> P4
    P2 --> P5
    P3 --> P5
    P4 --> P5
```

### Phase 0 — 선행 결함 제거 및 공용 계약 고정 (`ZOOM-DRAW-1`, 예상 0.5일)
- **목적**: 기존 숨은 결함(B-1, B-2)을 먼저 소거하고, 이후 3개 병렬 트랙(Win/Mac/UI)이 깨지지 않도록 Rust↔JS 공용 타입 계약을 확정한다.
- **수정 대상**:
  - `crates/ink-app/src/service.rs` (`start_capture`에 `end_draw_for_switch()` 추가)
  - `crates/ink-app/src/capture.rs` (`undo_discarded_capture`에 `end_draw_for_switch()` 추가)
  - `packages/ink-ui/src/lib/ink/webglBg.js` (`destroy()`에 `WEBGL_lose_context` + 캔버스 `0×0` 초기화)
  - `crates/ink-domain/src/mode.rs` (`Mode::Draw.zoom_linked`)
  - `crates/ink-app/src/ports.rs` (`Magnifier` trait 5개 메서드 + `PauseOutcome` 기본 구현)
  - `crates/ink-app/src/state.rs` (`DrawSession.{zoom_linked, defer_right_click_up}`, `IslandEvent.monitor_id`)
  - `crates/ink-app/src/draw.rs` (`DrawFinishAction`, `DrawFinish.{action, view}`)
  - `packages/ink-client/src/{index,tauri,fake}.js` (타입·메서드 시그니처 동기화)
- **검증 및 완료 관문**:
  - `cargo check --workspace` 및 `npm test` (기존 전 테스트 100% 통과, 컴파일 깨짐 0건).
  - `webglBg` 단위 테스트: 20회 생성·파괴 시 `loseContext` 20회 호출 검증.

### Phase 1 — 도메인 역변환 수학 · 코어 상태기계 · Fake 통합 검증 (`ZOOM-DRAW-2`, 예상 1.0일)
- **목적**: 플랫폼 의존 없이 `ink-domain` + `ink-app` + `ink-platform-fake`만으로 전체 상태 전이·좌표 왕복·예외 복구를 100% 자동 검증한다.
- **수정 대상**:
  - `crates/ink-domain/src/zoom.rs` (`from_draw_transform`, `apply_draw_transform_and_resume`, `ZoomCommand::EnterDraw`, `on_zoom_hotkey` 정리)
  - `crates/ink-app/src/live_zoom.rs` (`SuspendedZoom`, `pause_zoom_for_draw`, `resume_zoom_from_draw`, `end_suspended_zoom`, `z-exit` 해제/재등록, `shareCompat` 변경 감지, `resume` 실패 1회 콜드 재시작)
  - `crates/ink-app/src/draw.rs` (`begin_draw_with` 연동 플래그·`IslandKind::End` 억제, `draw_ready` → `hide_paused()` 및 400 ms 안전 가드, `draw_finish(ReturnToZoom)` 분기, `on_draw_hotkey`에서 `ZoomDraw` + `Alt+2`/`Alt+1` 전체 종료, `end_draw_for_switch` / `draw_on_system_event`의 `suspended_zoom` 정리)
  - `crates/ink-platform-fake/src/lib.rs` (`FakeMagnifier`의 `pause`/`hide_paused`/`resume_frame`/`finish_resume`/`supports_click_draw` 및 실패 주입 스위치)
  - `crates/ink-platform-fake/tests/{live_zoom.rs, handoff.rs}` + 신규 `tests/zoom_draw.rs`
- **검증 및 완료 관문**:
  - `cargo test -p ink-domain -p ink-app -p ink-platform-fake` 전량 통과.
  - S01~S04, S12, S13, S15(`shareCompat` 토글 및 `resume` 실패 복구), S18(시스템 이벤트) Fake 통합 테스트 100% 통과.
  - `from_draw_transform(to_draw_transform(v))` 프로퍼티/격자 테스트(1.0×~8.0×, DPI `1.0/1.25/1.5/1.75/2.0/3.0`, 음수 원점) 오차 `< 1e-9` 통과.

### Phase 2 — Windows 저수준 파이프라인 (`ZOOM-DRAW-3`, 예상 1.5일, Phase 3·4와 병렬 가능)
- **목적**: Windows WGC(0-플래시·0-잔상)와 `WinMagnifier` 폴백, 3-State `MouseHookMachine`, 포커스 강화, `ZoomHud` 연동, WebView2 메모리 유지를 완성한다.
- **수정 대상**:
  - `crates/ink-platform-windows/src/wgc_magnifier.rs` (`Cmd::Pause`, `Cmd::HidePaused`, `Cmd::Resume`, `Cmd::FinishResume`, `paused` 시 워치독 정지 + 하트비트 리셋, 동결 `src_tex` 새 뷰포트 렌더 + `SetWindowPos(mag, overlay)`, `DwmFlush` + `FramePool` 전량 드레인, `AutoMagnifier` 라우팅)
  - `crates/ink-platform-windows/src/magnifier.rs` (`WinMagnifier` `Cmd::Hide`/`Cmd::Resume` 웜 유지, `MouseHookMachine` 3-State + `swallow_left_up` + `swallow_right_up` + `220 ms` 디바운스 + `Transitioning` 500 ms 안전 타임아웃)
  - `crates/ink-platform-windows/src/events.rs` (`focus_window` `IsHungAppWindow` 가드 + `AttachThreadInput` + `BringWindowToTop` 강화)
  - `crates/tauri-plugin-screen-ink/src/zoom_hud.rs` (`ZoomHudMagnifier`의 `pause`/`hide_paused`/`resume_frame`/`finish_resume`/`mark_draw_visible` 래핑)
  - `crates/tauri-plugin-screen-ink/src/overlay.rs` (`overlay_hwnd_of(monitor)`, WebView2 `MoveFocus`, `keep_warm_overlay` 메모리 레벨 유지)
- **검증 및 완료 관문**:
  - `MouseHookMachine` 순수 상태기계 단위 테스트(S05, S06, S08 시퀀스 100% 통과).
  - Windows 빌드(`cargo test -p ink-platform-windows -p tauri-plugin-screen-ink`) 통과.

### Phase 3 — macOS 저수준 파이프라인 & `3-DRAW-MAC` 수정 (`ZOOM-DRAW-4`, 예상 1.5일, Phase 2·4와 병렬 가능)
- **목적**: macOS `MacMagnifier` Warm Pause/Resume, `reset_cursor()` 순서 보장, `3-DRAW-MAC` `original_frame()` 조건 불일치 해결, `WheelTap` 3-State·타임아웃 복구·무권한 감지를 완성한다.
- **수정 대상**:
  - `crates/ink-platform-macos/src/magnifier.rs` (`pause`/`hide_paused`/`resume_frame`/`finish_resume`/`mark_draw_visible`/`supports_click_draw`, `original_frame()` `Placed` 비교 완화 + 진단 로그 + `shareable_me()` 재시도)
  - `crates/ink-platform-macos/src/wheel.rs` (`TapMachine` 3-State + `swallow_left_up` + `swallow_right_up` + `220 ms` 디바운스 + `kCGEventTapDisabledByTimeout` 즉시 재활성화)
  - `crates/tauri-plugin-screen-ink/src/overlay.rs` (macOS `hide()` 시 `reset_cursor()` → `orderOut` 순서 보장 확인 및 `ZoomHudMagnifier` macOS 래핑 연동)
- **검증 및 완료 관문**:
  - `cargo test -p ink-platform-macos -p tauri-plugin-screen-ink` 통과.
  - `TapMachine` 상태기계 단위 테스트 + `original_frame()` `CVPixelBuffer` retain/release 균형 단위 테스트 통과.

### Phase 4 — UI · `InkEngine` · 섬 모핑 · i18n · PDF 마감 (`ZOOM-DRAW-5`, 예상 1.0일, Phase 2·3과 병렬 가능)
- **목적**: `DrawOverlay`·`DrawCanvas`·`InkEngine`·`IslandHost`·도구 막대·i18n·PDF·설정 페이지를 사소한 디테일(D-1 ~ D-9)까지 완벽히 마감한다.
- **수정 대상**:
  - `packages/ink-ui/src/lib/ink/inkEngine.js` (`config.zoomLinked`, `rightClick()` → `{ type: 'returnToZoom', view }`, `escape()` `view.s > 1` 1× 리셋 스킵)
  - `packages/ink-ui/src/lib/screens/DrawOverlay.svelte` (`returnToZoom` 핸들러, `finished` 멱등 가드, `deferRightClickUp` `pointerup` 폴백, 로딩 중 우클릭 루트 가드, `Esc` 한글 IME `isComposing` 가드, `DrawToolbar` 닫기 툴팁)
  - `packages/ink-ui/src/lib/components/DrawCanvas.svelte` (post-commit rAF `drawReady`, 진입 `edgePushCooldownMs`, 언마운트 `bgBitmap?.close()` + 2D 캔버스 `0×0` 해제)
  - `packages/ink-ui/src/lib/components/DrawToolbar.svelte` (`zoomLinked` 닫기 툴팁 분기)
  - `packages/ink-ui/src/lib/models/islandQueue.js` + `crates/tauri-plugin-screen-ink/src/lib.rs` (세션 단위 `modeUses` 카운트, `IslandEvent.monitor_id` 핀 고정)
  - `packages/ink-ui/src/lib/i18n/areas/{island,draw-ui,help,shortcuts,page}.{ko,en}.json`
  - `packages/ink-ui/src/lib/models/cheatSheet.js`, `packages/ink-ui/src/lib/pdf/layoutModel.js`, `packages/ink-ui/src/lib/screens/DrawZoomPage.svelte`
- **검증 및 완료 관문**:
  - JS 단위 테스트(`inkEngine`, `islandQueue`, `cheatSheet`, `pdf/layoutModel`, `i18n` 키 쌍 일치 검사) 100% 통과.
  - 가짜 클라이언트(`apps/screen-ink` dev/preview)에서 S01~S11 인터랙션 검증 통과.

### Phase 5 — 통합 자동화 · 100회 Soak · 양 OS 실기 검수 (`ZOOM-DRAW-6`, 예상 1.0일)
- **목적**: 전 계층 통합 후 치명적~사소한 버그 체크리스트(§9) 전수 검수, 100회 Soak 프로파일링, Windows·macOS 실기 관문을 통과한다.
- **검증 항목**:
  - 전체 Rust 워크스페이스 + JS 테스트 + 타입/빌드 1회 대표 통과.
  - Windows 실기(WGC 144Hz/4K + 듀얼 200%/100% 혼합 DPI + `shareCompat` 폴백 + F3 녹화 + 100회 왕복).
  - macOS 실기(Retina + 외장 모니터 + 전체 화면 Space + 한글 IME + 손쉬운 사용 권한 ON/OFF + `3-DRAW-MAC` `reused=true` 확인 + 100회 왕복).

---

## 9. 치명적 버그 → 자잘한 버그 계층별 디버깅 · 검수 플레이북

### 9.1 심각도별 32개 버그 카탈로그 & 예방·디버깅표

#### P0 — 치명적 (사용 불능 · 시스템 입력 마비 · 무한 루프 · 크래시)
| ID | 버그 증상 | 근본 원인 | 예방 설계 | 재현 및 디버깅 포인트 |
|---|---|---|---|---|
| **P0-1** | Windows에서 우클릭 복귀 시 **배경 앱 컨텍스트 메뉴**가 매번 팝업 | `DrawOverlay`가 `pointerdown(2)`에 숨겨져 40~100 ms 뒤 `WM_RBUTTONUP`이 배경 앱에 도달 | `arm_return_from_draw()` (`swallow_right_up=true` + `220 ms` 디바운스) + `LiveZoom` 우클릭 흡수 | Explorer/Chrome/PPT 위에서 10회 연속 우클릭, `WM_RBUTTONUP` 흡수 로그 확인 |
| **P0-2** | Windows WGC 복귀 직후 **그렸던 잉크가 1~2프레임 확대 잔상(Ghost Ink)** | `ink-overlay`는 캡처 제외가 아니어서 WGC 큐에 잉크 프레임이 쌓임 | 동결 `src_tex` 선렌더 + `SetWindowPos(mag, overlay)` → `overlay.hide` → `DwmFlush` → `FramePool` 전량 드레인 | 빨간 굵은 획을 화면 중앙에 그린 뒤 우클릭(고속 화면녹화/60fps 프레임 스텝 검수) |
| **P0-3** | `ZoomDraw`에서 3초 넘게 판서 후 우클릭하면 **확대가 꺼지거나 멈춤** | `WgcMagnifier` `WATCHDOG = 3s` 타임아웃 자살 | `paused == true` 시 워치독 정지 + `Cmd::Resume` 하트비트 리셋 | 좌클릭 후 5초 대기 뒤 우클릭 → `wgc lost` 로그 0건 확인 |
| **P0-4** | `HookMode::Transitioning`이 풀리지 않아 **마우스 클릭 먹통** | `show_draw()` 실패 경로에서 `mark_draw_visible()` 누락 | 실패 분기에서 즉시 `HookMode::Active` 또는 `stop()` 복구 + 훅 내부 500 ms 안전 타임아웃 | `show_draw()` 에러 주입 테스트(Fake + Win/Mac) |
| **P0-5** | 좌↔우 10~20회 반복 후 **WebGL2 검은 화면 또는 2D 저화질 강등** | `webglBg.js:destroy()`가 `WEBGL_lose_context` 미호출 → 컨텍스트 한도 초과 | `destroy()`에서 `loseContext()` + `canvas.width/height = 0` | 100회 Soak 중 콘솔 `Too many active WebGL contexts` 0건 + `glBg != null` 확인 |
| **P0-6** | `ZoomDraw` 중 `F1`/트레이 캡처/절전/잠금/모니터 해제 시 **좀비 돋보기·훅 잔존** | `service.rs:1202`·`capture.rs:2120` `end_draw_for_switch()` 누락 또는 `suspended_zoom` 미정리 | 모든 전환/시스템 이벤트 단일 헬퍼 `end_suspended_zoom()` 호출 강제 | `ZoomDraw` 중 트레이 캡처·`F1`·`Lock`·디스플레이 해상도 변경 시 프로세스 훅·창 0건 |
| **P0-7** | macOS `CGEventTap`이 **일정 시간 뒤 무반응** | 콜백 내 잠금/블로킹으로 OS가 `kCGEventTapDisabledByTimeout` 비활성화 | 콜백 100% 무잠금 유지 + 타임아웃 시 즉시 `CGEventTapEnable` 재활성화 | 100회 고속 휠+클릭 부하 테스트에서 탭 재활성화 카운트·입력 손실 0건 |

#### P1 — 중대 (핵심 UX 훼손 · 입력 누락 · 프레임 플래시 · 오작동)
| ID | 버그 증상 | 근본 원인 | 예방 설계 | 재현 및 디버깅 포인트 |
|---|---|---|---|---|
| **P1-1** | `ZoomDraw` 진입 직후 **키보드 단축키(`P/R/Ctrl+Z/Esc`)가 배경 앱으로 전달** | `WH_MOUSE_LL` 경로에서 Windows Foreground Lock이 `SetForegroundWindow` 거부 | `focus_window` `IsHungAppWindow`+`AttachThreadInput`+`WebView2::MoveFocus` | 메모장/VS Code 포커스 상태에서 `Alt+2` → 좌클릭 → 마우스 안 움직이고 즉시 `R`·`Esc` 입력 |
| **P1-2** | `ZoomDraw`에서 `Esc` 눌렀는데 **활성 획/텍스트 취소가 안 되고 통째로 꺼짐** | `LiveZoom` 전역 `z-exit`(`Esc`) 단축키 미해제 | `pause_zoom_for_draw()`에서 `unregister_zoom_keys()`, 복귀 시 `register_zoom_keys()` | `ZoomDraw` 중 `T` 텍스트 입력 상태에서 `Esc` 1회 → 텍스트만 닫히는지 확인 |
| **P1-3** | `ZoomDraw`에서 `Esc` 눌렀는데 **종료 안 되고 1.0×로 축소됨** | `inkEngine.js:2163` `if (this.view.s > 1 + EPS) setView(IDENTITY)` | `this.config.zoomLinked`일 때 1× 리셋 분기 건너뜀 | 3.0× `ZoomDraw` 대기 상태에서 `Esc` 1회 → 즉시 `Idle` 종료 |
| **P1-4** | `ZoomDraw`에서 **우클릭했는데 확대 복귀 대신 팬(손바닥) 모드로 전환** | `inkEngine.js:1449` `rightClickPan` 우선 실행 | `this.config.zoomLinked`가 `rightClickPan`보다 우선해 `returnToZoom` 반환 | 설정 `draw.rightClickPan = true` 상태에서 2.5× `ZoomDraw` 우클릭 → 즉시 `LiveZoom` 복귀 |
| **P1-5** | 좌클릭 진입 또는 우클릭 복귀 순간 **1프레임 비확대 바탕화면 번쩍임** | `draw_ready`가 컴포지터 커밋 전 `hide_paused()` 호출, 또는 복귀 시 오버레이를 먼저 숨김 | 진입: post-commit 1-rAF 후 `hide_paused()`, 복귀: 돋보기 선표시(`overlay_level-1` / `SetWindowPos(mag, overlay)`) → `overlay.hide` | 60/144fps 화면 녹화 프레임 단위 검수 (비확대 프레임 0장) |
| **P1-6** | `ZoomDraw` 중 `Alt+2`를 눌렀는데 **종료 안 되고 확대가 재시작됨** | `draw.rs:610` `drawing && slot == "zoom"` 분기가 새 `LiveZoom`을 시작 | `Mode::Draw { zoom_linked: true, .. }` + `ZOOM_SLOT`은 `end_draw(Hotkey)` + `end_suspended_zoom()` | `ZoomDraw` 중 `Alt+2` → 즉시 `Idle` |
| **P1-7** | macOS `ZoomDraw` → `LiveZoom` 복귀 후 **마우스 커서가 투명하게 실종** | WebKit `cursor: none` 해제(`reset_cursor`)와 `MacMagnifier::cursor.sync` 순서 역전 | `resume_frame`(시각) → `overlay.hide`(`reset_cursor` 선행) → `finish_resume`(`cursor.sync`) | macOS `Pointer`/`Smooth` 양 모드에서 10회 왕복 후 커서 가시성 확인 |
| **P1-8** | macOS 좌클릭 진입이 **130 ms 이상 지연** | `3-DRAW-MAC` `original_frame()` 조건 불일치로 `SCScreenshotManager` 재캡처 | `Placed` `(display, phys, scale)` 비교 완화 + `shareable_me()` 재시도 + 실패 사유 로그 | macOS 실기 로그 `zoom_draw enter ... reused=true` 및 `total <= 45 ms` 확인 |
| **P1-9** | `ZoomDraw` 중 설정에서 `zoom.shareCompat` 변경 후 우클릭 시 **화면 깨짐/무반응** | 멈춘 백엔드와 현재 설정 불일치 | `SuspendedZoom.share_compat` 대조 → 불일치 시 `stop()` + 새 백엔드 콜드 시작 | 듀얼 모니터 설정창에서 `shareCompat` 토글 후 우클릭 복귀 |

#### P2 — 자잘하지만 체감 품질을 좌우하는 버그
| ID | 버그 증상 | 근본 원인 | 예방 설계 |
|---|---|---|---|
| **P2-1** | `LiveZoom`에서 `1.0×`로 줄인 뒤 좌클릭→우클릭 시 `Idle`로 나감 | `1.0×` 우클릭을 일반 `Alt+1` 종료로 오판 | `zoomLinked == true`는 배율 무관 항상 `returnToZoom` |
| **P2-2** | `ZoomDraw` 중 휠로 확대/축소 후 우클릭 시 **옛날 배율로 튐** | `DrawFinish`에 현재 `view` 미전달 | `DrawFinish.view` 전달 + `apply_draw_transform_and_resume` |
| **P2-3** | 좌클릭 500 ms 홀드 후 릴리즈 시 **엉뚱한 `pointerup` 발생** | `HookMode::Paused`에서 잔여 `LeftUp` 통과 | `swallow_left_up`은 `Paused`에서도 1회 흡수 |
| **P2-4** | 좌클릭 직후 8 ms 내 우클릭 시 **무시되거나 갇힘** | `data-ready="false"`에서 `DrawCanvas` 히트테스트 차단 | `DrawOverlay` 루트 우클릭 가드 + `backdrop_visible` 즉시 복귀 |
| **P2-5** | 모니터 가장자리 좌클릭 진입 시 **화면이 저절로 밀려 스크롤됨** | `DrawCanvas` `edgePush`가 첫 프레임부터 작동 | 진입 시 `edgePushCooldownMs = EDGE_PUSH_SUPPRESS_MS` 적용 |
| **P2-6** | `DrawOverlay` 언마운트 시 **`drawFinish`가 2번 전송**되어 `keptInk` 오염 | `returnToZoom` 후 `$effect` 클린업이 `finish(keep=true)` 재호출 | `returnToZoom` 첫 줄에서 `finished = true` 설정 |
| **P2-7** | 획을 긋는 도중 실수로 우클릭을 눌러 **판서 전체가 증발** | `this.gesture` 중 우클릭 처리 미차단 | `inkEngine.pointerDown` 라인 1413 유지 (`if (this.gesture && button !== 0) return`) |
| **P2-8** | macOS 손쉬운 사용 권한이 꺼져 있는데 섬에 **“좌클릭 판서”** 표시 | `WheelTap == None` 상태를 섬에 미전달 | `supports_click_draw() == false` 시 `island.zoom.detailNoTap` 표시 |
| **P2-9** | 듀얼 모니터에서 보조 모니터 클릭 시 **주모니터가 갑자기 `ZoomDraw` 진입** 또는 **섬이 보조 모니터로 점프** | 모니터 경계 미검사 / `cursor_island_placement` 커서 기준 배치 | 훅은 `monitor.contains(cursor)`만 가로채기, 섬은 `IslandEvent.monitor_id` 핀 고정 |
| **P2-10** | `ZoomDraw`에서 `T` 한글 입력 조합 중 `Esc`가 **확대까지 같이 종료** | `KeyboardEvent.isComposing` / `keyCode === 229` 미가드 | IME 조합 중 `Esc`는 `DrawOverlay` 키 핸들러가 조기 반환 |

#### P3 — 시각·문구·성능 미세 마감
| ID | 항목 | 예방 설계 |
|---|---|---|
| **P3-1** | 좌↔우 전환마다 섬이 사라졌다 120 ms 뒤 다시 뜸 | 전환 시 `IslandKind::End` 미발행 → 스프링 모핑 |
| **P3-2** | 3회 왕복만으로 신규 사용자 힌트가 사라짐 | `islandQueue`에서 `zoom`↔`zoom-draw` 왕복은 세션당 1회만 `modeUses` 증가 |
| **P3-3** | `ZoomDraw` 중 `ZoomHud` 브러시 링과 확대 커서 이중 겹침 | `ZoomHudMagnifier::pause()` 즉시 숨김, `finish_resume()` 즉시 복원 |
| **P3-4** | Windows 우클릭마다 WebView2 `LOW` 메모리 강등으로 다음 좌클릭이 버벅임 | `LiveZoom` 활성 동안 `keep_warm_overlay`로 `NORMAL` 유지, `Idle` 종료 시 `LOW` 복귀 |
| **P3-5** | 도구 막대 `X` 툴팁이 우클릭과 혼동됨 | `ZoomDraw` 시 `"확대·그리기 닫기 (Esc)"` 전용 툴팁 표시 |
| **P3-6** | 단축키 한 장 PDF·도움말·설정 페이지에 옛 문구(“좌클릭 고정”) 잔존 | §6 D-9 전수 갱신표 + `ko`/`en` 키 정합성 테스트 |

### 9.2 진단 계측 로그 규약 (`R-LOG-1` 준수)
창 제목·사용자 입력 텍스트·화면 이미지·좌표 이력은 **절대 기록하지 않는다**. 수치·상태 플래그·소요 시간만 단일 줄로 기록한다:
- 진입: `log::info!("zoom_draw enter: total={:.1}ms frame={:.1}ms show={:.1}ms reused={} backend={} focus_ok={}", ...)`
- 복귀: `log::info!("zoom_draw return: total={:.1}ms resume={:.1}ms drain_frames={} scale={:.2}", ...)`
- 종료: `log::info!("zoom_draw exit: why={:?} kept={} items={}", ...)`
- macOS 원본 미스(debug): `log::debug!("mac zoom original_frame miss: reason={}", ...)`

### 9.3 자동 테스트 & 실기 검증 매트릭스
| 계층 | 실행 명령 | 커버 범위 |
|---|---|---|
| Rust 도메인·앱·Fake | `cargo test -p ink-domain -p ink-app -p ink-platform-fake` | `from_draw_transform` 수학 정밀도, 상태기계 전이(S01~S04, S12, S13, S15, S18), `keptInk` 정책, `z-exit` 등록/해제 |
| Rust 플랫폼 단위 | `cargo test -p ink-platform-windows` (Win) / `cargo test -p ink-platform-macos` (Mac) | `MouseHookMachine` / `TapMachine` 3-State(S05, S06, S08), `CVPixelBuffer` retain/release, `copy_rows` |
| JS 단위·모델·i18n | `npm test` (`packages/ink-ui`, `packages/ink-client`) | `inkEngine` (`zoomLinked` `rightClick`/`escape`), `webglBg` (`loseContext` 20회), `islandQueue` (`modeUses`), `ko`/`en` 키 동치 |
| Windows 실기 관문 | 릴리스/디버그 번들 수동 + 100회 매크로 Soak | WGC 144Hz/4K, `shareCompat` 폴백, 혼합 DPI(200%+100%, 음수 원점), F3 녹화 병행, 컨텍스트 메뉴 0건, RSS ≤ +15 MB |
| macOS 실기 관문 | `.app` 번들 수동 + 100회 Soak | Retina + 외장 모니터, 전체 화면 Space, 한글 IME, 손쉬운 사용 권한 ON/OFF, `reused=true` & ≤ 45 ms, 커서 정상 복구 |

### 9.4 디버깅 에스컬레이션 규칙
- 동일 현상이 2회 이상 재현되면 추측 수정을 중단하고 §9.2 계측 로그(`zoom_draw enter/return`, `orig_miss_reason`, 훅 상태 전이 카운터)를 먼저 수집한다.
- 동일 접근이 3회 실패하면 원인을 재분류한다(예: Windows WGC `src_tex` 선렌더가 특정 드라이버에서 플리커를 내면 `overlay.hide` → `DwmFlush` → 1프레임 드레인 폴백으로 안전 격하).

---

## 10. 범위 밖 (Non-Goals) & 2단계 로드맵

### 10.1 이번 PRD 범위 밖 (명확한 경계)
- **실시간 동영상 위 투명 LiveDraw**: Windows WGC 자기포획 및 F3 녹화 계약(`R-REC-2`)과 충돌하므로 1단계에 포함하지 않는다.
- **좌클릭 누른 채 드래그 즉시 첫 획 시작 (Click-and-Drag Instant Stroke)**: 진입 순간 10~25 ms 구간의 마우스 궤적 버퍼링·재주입 및 “단순 고정 의도 vs 즉시 획 의도” 구분 임계값 설계가 별도로 필요하므로 1단계는 “좌클릭 = 즉시 고정+판서 준비, 다음 드래그 = 획”으로 명쾌하게 마감한다.
- **판서 잉크를 유지한 채 확대 이동 후 복귀 (Sticky Zoom Ink)**: 사용자 요구는 “우클릭 시 지운 내용 사라지고 이동”이므로 1단계는 항상 폐기 복귀(`keep: false`)다.

### 10.2 향후 2단계 확장 후보
1. **Click-and-Drag 궤적 이어받기(옵션)**: `HookMode::Transitioning` 동안 훅이 물리 포인터 샘플을 링 버퍼(최대 32점)에 적재하고, 좌클릭이 8px 이상 드래그로 이어지면 `DrawCanvas` 첫 획으로 자동 시드.
2. **Shift+우클릭 잉크 유지 이동(고급 사용자용)**: 일반 우클릭은 즉시 지우고 이동, `Shift+우클릭`은 잉크를 문서 좌표에 유지한 채 이동할 수 있는 파워유저 단축 확장.
