# PRD: Alt+2 실시간 확대 커서 스타일 고도화 및 1× 커서 정규화

- 작성일: 2026-11-30
- 브랜치 기준: `feat/foundation` (`7f10804` 이후)
- 관련 파일: `zoom.rs`, `settings.rs`, `state.rs`, `live_zoom.rs`, `service.rs`, `ports.rs`, `magnifier.rs`(Win/Mac), `wgc_magnifier.rs`, `zoom_hud.rs`, `ZoomHud.svelte`, `DrawZoomPage.svelte`, `zoomHud.js`, `tokens.css`

---

## 1. 배경 및 문제 진단

1. **44 px 암전 후광의 시각적 비대함**
   - 기존 `ZoomHud.svelte`는 커서 핫스폿 위에 지름 `44 px`의 원형 후광(`background: rgba(0, 0, 0, 0.28)`, `1.5 px` 주황 테두리, `10 px` 글로우)을 덮어 그렸다.
   - 밝은 화면 위에서 커서 주변이 탁한 회색 원판으로 가려져 시야를 방해하고, 좌클릭 고정(`PanState::Locked`) 상태에서도 시각적 구분이 없었다.
2. **폴백/보조 경로에서의 OS 커서 배율 비대화**
   - Windows `WinMagnifier`(`zoom.shareCompat == true` 또는 `Smooth`/`Instant` 폴백)는 `MS_SHOWMAGNIFIEDCURSOR`가 켜져 있어 확대 배율에 비례해 커서 비트맵 자체가 거대해졌다.
   - macOS `MacMagnifier`는 `CURSOR_MAX_SCALE = 3.0`으로 커서 레이어를 최대 3배까지 확대해 그렸다.

---

## 2. 설정 스키마 및 기본값

- **설정 키**: `zoom.cursorStyle`
- **타입**: `Rule::Choice(&["brackets", "ring", "drop", "pill", "pulse"])`
- **기본값**: `"brackets"` (시안 2 · 파인더 꺾쇠)
- **스키마 버전**: `SCHEMA_VERSION = 3` 유지 (기존 `settings.json`에 `zoom.cursorStyle`이 없으면 자동으로 `"brackets"`로 채워져 100% 하위 호환)
- **즉시 반영**: 확대 중 설정 변경(`update_setting`) 시 `emit_zoom()`을 즉시 호출해 `ZoomHud`에 실시간 반영한다.

---

## 3. 커서 스타일 5종 상세 스펙

모든 표시기는 `ZoomHud` 투명 창에서 `cursorCss` 핫스폿 `(0, 0)`을 기준으로 `transform: translate3d(x, y, 0)`으로 지연 없이 배치한다(`will-change: transform`, 위치 보간 없음).

| ID | 이름(한/영) | 형태 및 크기 | 따라가기 상태 | 좌클릭 고정(`locked=true`) |
|---|---|---|---|---|
| `brackets` *(기본)* | 꺾쇠 / Brackets | `20×20 px` 네 모서리 L자 꺾쇠 (중앙 완전 개방) | 흰색 언더스트로크(`2.6 px`) + `#FF9F0A` (`1.5 px`) | `scale(0.8)` (`16 px`로 수축) |
| `ring` | 링 / Ring | `22×22 px` 완전 투명 원 | `1.5 px` `#FF9F0A` 실선 + 백/흑 이중 헤어라인 | 점선(`dashed`) + 우하단 `4 px` 주황 점 |
| `drop` | 잉크 점 / Drop | 핫스폿 개방, 우하단 `(+13, +16)` 배치 | `7 px` 주황 원점 + 흰색 테두리/그림자 | `10×10 px` 둥근 사각 흑연 칩(`#16171A`) + 중앙 `4 px` 주황 점 |
| `pill` | 배율 칩 / Pill | 핫스폿 개방, 우하단 `(+14, +17)` 배치 | 다크 아일랜드 초소형 알약 (`×1.8` 등 `scaleLabel`) | 알약 테두리 주황 강조 + 좌측 `8 px` 자물쇠 아이콘 |
| `pulse` | 펄스 / Pulse | `24×24 px` 투명 링 (`220 ms` 1회 확장·소멸) | 평시 장식 없음, 진입·배율 변경·고정 전환·스타일 전환 시 1회 펄스 | 우하단 미세 `4 px` 고정 점 |

- **접근성**:
  - `@media (prefers-reduced-motion: reduce)`: `pulse` 리플을 숨기고(`display: none`) `brackets`/`drop` 전환 트랜지션을 생략한다.
  - `@media (forced-colors: active)`: Windows 고대비 모드에서 `Highlight` / `CanvasText` / `Canvas` 시스템 색상을 사용해 대비를 보장한다(`.ink-zoom-pointer`의 1× 벡터 화살표 포함).
- **경계 반전 & 수명주기 보강**:
  - **화면 가장자리 반전(`cursorBadgeFlip`)**: 커서가 뷰포트 오른쪽·아래 경계 근처에 있을 때 `drop`, `pill`(잠금 여부에 따라 폭 보정), `pulse` 잠금점이 화면 밖으로 잘리지 않도록 `data-flip-x`/`data-flip-y`로 안쪽(`right: 8px` / `bottom: 8px`)으로 뒤집는다.
  - **`pulse` 수명주기 정리**: `onanimationend` 및 스타일 전환·종료 시 `pulseActive`를 해제해 완료된 펄스 DOM 노드가 잔류하지 않도록 한다.
  - **실시간 설정 되돌리기·가져오기·초기화 동기화**: 확대 중 `undo()`, `apply_import()`, `reset_all()` 시 `emit_zoom()`(`service.rs` · `fake.js`)을 즉시 호출해 HUD 커서 스타일과 미니맵 상태가 어긋나지 않게 한다.
  - **Windows WGC → `WinMagnifier` Z-order 복원**: `WinZoomMagnifier::update_frame()`에서 `Smooth`/`Instant` 전환으로 새 `WinMagnifier` 호스트 창이 생성될 때 `zorder_dirty`를 세우고, `win::HudMagnifier`가 `show_hud()`를 1회 다시 호출해 `ZoomHud`가 돋보기 창 위로 유지되게 한다.

---

## 4. OS / 백엔드별 1× 커서 정책 매트릭스

OS 하드웨어 커서를 숨기고 WebView로 전면 대체하면 60 Hz IPC 지연과 문맥 커서(I-beam 등) 소실이 발생하므로, **1× OS 커서 유지**를 기본으로 삼고 예외 경로만 1× 벡터/레이어 커서로 정규화한다.

| 플랫폼 · 백엔드 | 조건 | OS 시스템 커서 | 추가 포인터 출력 |
|---|---|---|---|
| Windows `WgcMagnifier` | `Pointer` / `Locked` | **유지 (1×)** | 없음 (`render_pointer = false`) |
| Windows `WinMagnifier` | `Pointer` / `Locked` | **유지 (1×)** (`MS_SHOWMAGNIFIEDCURSOR` 영구 제거) | 없음 (`render_pointer = false`) |
| Windows `WinMagnifier` | `Smooth` / `Instant` (비고정) | 숨김 (`MagShowSystemCursor(0)`) | `ZoomHud` 1× 벡터 화살표 (`render_pointer = true`) |
| macOS `MacMagnifier` | `Pointer` / `Locked` | **유지 (1×)** | 없음 (`CURSOR_MAX_SCALE = 1.0`) |
| macOS `MacMagnifier` | `Smooth` / `Instant` (비고정) | 숨김 (`CGDisplayHideCursor`) | `CALayer` 1× 시스템 커서 (`CURSOR_MAX_SCALE = 1.0`, `render_pointer = false`) |

- `ink_app::ports::Magnifier::needs_hud_pointer(&self, locked: bool, follow: FollowMode) -> bool`로 백엔드가 HUD 포인터 필요 여부를 서비스에 선언하고, `LiveZoomState.render_pointer`로 `ZoomHud`에 전달한다.

---

## 5. 설정 UI · 검색 · 메타 사양

- **위치**: 설정 › 그리기·확대 › `확대` 섹션 내 `커서 따라가기(zoom.follow)` 바로 아래 배치.
- **컨트롤**: `Row` (`stackOnNarrow={true}`) 안에 **34×24 px 실시간 미니 미리보기 칩**(`ink-zoom-cursor-preview`, 1× 커서 팁 기준 정렬 보정) + **5칸 `Segmented`** (`꺾쇠 · 링 · 잉크 점 · 배율 칩 · 펄스`).
- **보조 문구**: 선택된 스타일에 맞춰 동적으로 변경(`page.draw.zoomCursorStyleSub.<style>`).
- **반응형**: `560×440` 극한 소형 창에서도 `.ink-zoom-cursor-picker`의 `flex-wrap: wrap`으로 가로 넘침(`scrollWidth <= clientWidth`) 0건을 유지한다.
- **검색 · 메타**: `settingsMeta.js`와 `settingsSearch.js`에 `zoom.cursorStyle`을 등록해 `"커서 모양"`, `"후광"`, `"꺾쇠"`, `"brackets"` 등의 키워드로 즉시 검색·표시되게 한다.

---

## 6. 검증 기준

1. `npm run i18n && npm run i18n:check`: 카탈로그 누락/불일치 0건.
2. `npm test` · `npm run check` · `npm run build`: `@screen-ink/client`, `@screen-ink/ui`, `@screen-ink/app` 단위 테스트·타입 검사·번들 빌드 통과.
3. `cargo test -p ink-domain -p ink-app -p ink-platform-fake -p ink-platform-windows`: 순수 정책·설정 마이그레이션·상태 전이·Windows 어댑터 테스트 통과.
4. `cargo clippy --workspace --all-targets -- -D warnings`: 경고 0건.
5. `node scripts/qa-settings-responsive.mjs`: 9개 뷰포트 × 6개 탭(ko/light) 및 경계 뷰포트(en/dark)에서 가로 넘침·겹침 0건.
