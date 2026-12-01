# PRD: F1 `Ctrl+V` 고정 · 캡처/판서 단축키 통일(안 1-B) · 툴바 실검증 툴팁 · PDF 동기화

- 작성일: 2026-11-30
- 브랜치: `feat/foundation` (격리 작업 트리 `stream/shortcuts-unify`)
- 공동 설계: Antigravity + Astra 6.2 High (`agent-bridge` 스레드 `20261130T032537-f8f7b9`)
- 선행 커밋: `01d7b5d` (`R-CAP-30` 단일 표면 캡처 동기화)

## 1. 배경 및 목표
1. **F1 플로팅 툴바 [화면에 고정] 단축키 추가 (`c-pin`)**
   - 기본값: Windows `Ctrl+V`, macOS `Cmd+V`.
   - **영역 확정 후(`Phase::Confirmed`)에만 동작**한다. 탐색(`Hover`)·드래그(`Drag`)·조정(`Adjust`) 단계 및 F2 창 찍기·F3 녹화에서는 핀을 띄우지 않는다.
   - `<textarea>`, `<input>`, `isContentEditable` 및 IME 조합(`isComposing`) 중 텍스트 붙여넣기를 침해하지 않으며, 주석 커밋 대기 중 중복 실행 및 모자이크/주석 미합성 평면 이미지 누출을 원천 차단(fail-safe)한다.
2. **F1 캡처 주석 ↔ Alt+1 그리기 도구 및 단축키 완전 통일 (안 1-B 확정 · 하드코딩 0)**
   - 기존 `TOOL_KEY_CODES` (`R/O/A/P/H/M/T/E`), `applyToolMods`, `DRAW_TOOLBAR_TOGGLE_CODE='KeyV'` 등 하드코딩을 모두 제거하고 단일 `InkEngine` + `d-*` 카탈로그(Win 67칸 / Mac 66칸)로 통합한다.
   - 기존 Alt+1 핵심 키(`P/M/T/S/D/E`, 6색 `R/Y/G/O/B/L`, 칠판 `W/K`, `d-undo`, `d-redo`, `d-wup`, `d-wdown`)는 100% 유지한다.
   - 안 1-B 신규 커스터마이징 슬롯 추가:
     - `d-line` (`1`), `d-rect` (`2`), `d-ellipse` (`3`), `d-arrow` (`4`), `d-mosaic` (`5`)
     - `d-color-white` (`Shift+W`), `d-color-black` (`Shift+K`)
     - `d-style` (`I`, 색·굵기 패널 토글), `d-toolbar` (`V`, 도구 막대 숨기기/보이기)
   - 수정키 드래그 도형(`Shift`=직선, `Ctrl/Cmd`=사각형, `Ctrl/Cmd+Shift`=화살표, `Tab`=타원, `+Alt/Option`=점선)을 F1·Alt+1·Alt+2→Alt+1·Alt+3 전 경로에서 동일하게 지원한다(기존 F1 `Tab+드래그` 타원 버그 수정 포함).
3. **활성 상태 교차 충돌 검사 · 무손실 마이그레이션 · 그룹 원자적 초기화**
   - `Catalog::analyze_for`가 단순 `scope` 일치가 아니라 **활성 상태 비트마스크 교집합**으로 충돌을 판정한다.
   - `c-last`/`c-prev`/`c-next`(도구 미선택 확정) vs 색/굵기(`d-red=R`, `d-wup=Ctrl+↑`, 도구 선택 후)는 비충돌로 허용하고, 고정 별칭(`Ctrl/Cmd+C`, `Esc`, `Tab` 타원 드래그)까지 충돌 검출에 포함한다.
   - `schemaVersion: 3` 마이그레이션 시 사용자 기존 커스텀/비움 설정을 100% 보존하고, 충돌 없는 신규 슬롯만 기본값으로 채운다.
4. **플로팅 툴바 호버 툴팁 고도화 및 실브라우저(Playwright) 전수 검수**
   - F1 `CaptureToolbar`와 Alt+1 `DrawToolbar` 모든 버튼이 `"기능명 · 현재 단축키"`를 동적으로 표시한다(복사: `Enter / Ctrl C`, 도형: `사각형 · 2 · Ctrl 끌기` 등).
   - `white-space: nowrap` + 실측 너비·뷰포트 클램핑 + 상단 여유 부족 시 자동 하단 반전(`tooltipPosition.js`)으로 어떤 화면 가장자리에서도 글자 잘림·줄바꿈이 0건임을 Playwright로 실검수한다.
5. **설정 단축키 탭 · CheatSheet · `PDF로 받기` SSOT 자동 연동**
   - `SLOT_I18N_KEYS` 중복 제거(SSOT), `ShortcutsPage.svelte` 공용 안내, `CheatSheet.svelte`, `pdf/layoutModel.js`·`renderPdf.js` 반영.
   - 기본값 8조합(`{A4, Letter} × {ko, en} × {windows, macos}`)은 반드시 **1쪽**에 수납하고, 긴 커스텀/다중 키캡 초과 시에만 묶음 비분할 **2쪽**으로 넘긴다.

## 2. 병렬 세션(`460147ed-4b91-42f1-939e-111eeeefa1d9`)과의 파트 분배
| 영역 | 상대 세션 (`460147ed`) 전담 | 본 세션 전담 (충돌 0) |
| --- | --- | --- |
| `Alt+2` 확대·추적 | `zoom.rs`, `live_zoom.rs`, `win/mac magnifier`, `zoom_hud.rs`, `ZoomHud.svelte`, `DrawZoomPage.svelte`, 좌/우클릭 고정·이동, 1.2×·0.1× | 해당 파일 일절 수정 금지 |
| `Alt+2 → Alt+1` 포커스 핸드오프 | 확대 종료·프레임/변환 전달 | `overlay.rs::focus_raw()` (`SetForegroundWindow` 반환 확인 + WebView2 `MoveFocus(PROGRAMMATIC)`) |
| `Alt+1` 캔버스·엔진 | `coords.js`, `inkEngine` 휠/우클릭 이동/`edgePush`, `DrawCanvas` WebGL2/스포이트/리사이즈 | `drawKeys.js`, `inkEngine.runAction` (`1~5`, `Shift+W/K`, `d-style`, `d-toolbar`), `DrawToolbar`, `DrawCanvas` 키·모자이크 배선 |
| 문서·요약 | 확대 섬·설정 UI | `cheatSheet.js`·`pdf/layoutModel.js` 확대 조작 줄에 좌/우클릭 고정·이동 반영 |
