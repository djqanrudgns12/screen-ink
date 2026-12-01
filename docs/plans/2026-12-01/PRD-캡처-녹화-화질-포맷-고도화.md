# 슉쇽(ShookShok) 캡처·녹화 화질 및 출력 포맷(PNG·JPG·WebP) 고도화 PRD

> 한 줄 목표: **F1·F2·핀·판서의 정지 이미지 무손실 원본 품질을 훼손하지 않으면서, 저장 시점과 설정창 모두에서 초보자도 직관적으로 이해할 수 있는 형식(`PNG`/`JPG`/`WebP`)·화질 3단계(`선명하게`/`보통`/`가볍게`)·고해상도 크기(`원본`/`화면 보기 크기`)·F3 녹화 화질/해상도 커스터마이징을 제공한다.**

- **문서 상태**: **최종 고도화 정본 (v1.2 · Codex 교차 검수 9건 전수 검증·반영 완료)**
- **작성일**: `2026-12-01`
- **상위·연계 문서**: [PRD.md](../../PRD.md) (`R-OUT-1~3`, `R-REC-1~3`, `R-NET-2`) · [settings-renewal-proposal.md](../2026-11-30/settings-renewal-proposal.md) (그래파이트 v4) · [PRD-F2-빠른캡처-프리뷰팝업-고도화.md](../2026-11-30/PRD-F2-빠른캡처-프리뷰팝업-고도화.md) (시안 C 토스트) · [03-architecture.md](../../prd/03-architecture.md) · [05-crud.md](../../prd/05-crud.md)

---

## 1. 핵심 제품 결정 (`D1` ~ `D8`)

| 결정 ID | 항목 | 확정 규칙 | 근거 및 트레이드오프 |
|---|---|---|---|
| **D1** | **기본값 무손실 유지 + PNG 파일 압축 자동 최적화** | 기본 저장 형식은 **`PNG`** 로 유지하되, **파일 저장 시에만** `png 0.18.1` 압축 레벨을 `Compression::Fast` → **`Compression::Balanced`** 로 상향한다. 클립보드 복사 PNG는 100 ms 이내 체감 속도를 위해 `Compression::Fast`를 유지한다. | 현재 `Compression::Fast`(`FdeflateUltraFast`)는 속도는 최상이나 파일 크기가 큼. `Balanced`(`flate2` 기본 레벨)로 전환하면 설정 복잡도 0으로 화질 손실 0%의 파일 용량 절감을 얻는다(대표 캡처셋 실측 수치는 Phase 1 벤치마크에서 확정). |
| **D2** | **초보자 3단계 화질 프리셋 & PNG 역설 차단** | 화질 설정(`output.quality`)은 숫자 슬라이더(1~100) 대신 **`sharp`(선명하게) · `balanced`(보통, 추천) · `compact`(가볍게)** 3단계로 단순화한다. 단, **`PNG` 선택 시 화질 행은 비활성(흐리게) + *"PNG는 선택한 크기에서 화질 손실 없이 저장돼요"* 안내**를 표시한다. | 만약 `PNG`에 `가볍게 → Fast`를 연결하면 `Balanced`보다 **오히려 용량이 커지는 역설**이 발생함. PNG는 항상 무손실 `Balanced`로 통일하고, 손실 압축(JPG/WebP) 선택 시에만 3단계 화질을 연다. |
| **D3** | **JPG 텍스트 선명도 보호(`4:4:4`) & 둥근 모서리 흰색 합성** | JPG 인코딩은 순수 Rust `jpeg-encoder`를 사용하며, **`sharp`(Q92) · `balanced`(Q85)는 `SamplingFactor::R_4_4_4`** 로 글자 색 번짐(ringing)을 막고, **`compact`(Q75)만 `R_4_2_0`** 을 사용한다. 투명 알파가 있는 그림(F2 둥근 창 모서리·알파 핀)은 JPG 저장 전 **`#FFFFFF` 흰색 바탕 알파 합성(`flatten_alpha_white`)** 을 수행한다. | ShareX/Reddit/Dev 커뮤니티 실증: 기본 `4:2:0` 크로마 서브샘플링은 10~14px UI 폰트·코드 캡처에 심각한 색 번짐 유발. 또한 알파 채널을 그대로 버리면 둥근 모서리 바깥 픽셀(`[0,0,0,0]`)이 검은 귀로 찍히므로 흰 바탕 합성이 필수. |
| **D4** | **고해상도 저장 크기 OS 공통 일반화 (`output.scaleMode`)** | `settings-renewal-proposal.md`의 `output.macScale`을 OS 공통 **`output.scaleMode` (`"native"` / `"logical1x"`)** 로 일반화한다. macOS Retina(2×)뿐 아니라 **Windows 125~200% 4K HiDPI**에서도 `"logical1x"` 선택 시 논리 1× 크기로 축소 저장한다. 유효 원본 배율(`source_scale`)은 반드시 **캡처 픽셀 생성 시점**에 기록(F1 정지 프레임 교차 모니터, F2 macOS 창 캡처 `actual/logical` 비율 및 폴백 화면 배율 각각 산정)하며, 혼합 DPI 횡단(`spans_mixed_dpi`)·`source_scale <= 1.01`·출처 미상 클립보드 핀(`scale_known == false`)은 원본(`native`)을 유지한다. | 토스트가 뜬 모니터 배율로 뒤늦게 나누면 1× 이미지까지 이중 축소되는 오작동을 막고, 교탁 FHD(100%) + 4K 전자칠판(150~200%)·MacBook Retina(200%) 환경에서 양 OS 공통 1× 축소를 정확히 보장. |
| **D5** | **저장 시점 3중 선택 (네이티브 저장 창 한계 우회)** | 로컬 `rfd 0.17.2` 소스 실측(`src/backend/macos/file_dialog/panel_ffi.rs:107-121`) 결과 macOS `NSSavePanel`은 복수 필터 시 포맷 드롭다운을 생성하지 않고 `setAllowedFileTypes`로 병합한다. Windows 저장 창도 화질 프리셋을 넣을 수 없다. 따라서 ① **완료 프리뷰 카드(`CaptureToast`) 내부 인플레이스 저장 옵션 뷰**, ② **F1 확정 툴바(`[저장 ▾]`) 팝오버**, ③ **OS Save As 확장자 자동 감지(`.png`/`.jpg`/`.jpeg`/`.webp`)** 3중 경로를 제공한다. | OS 네이티브 다이얼로그 제약과 `ink-capture-toast` 고정 창 크기(`484×194px`)·`.focusable(false)` 제약(`B-02`)을 동시에 회피하면서 1클릭 일회성 포맷 변경을 실현. |
| **D6** | **클립보드 무손실 분리 & 강제 자동 변환 배제** | *"이미지 형식·화질 설정은 파일 저장에만 적용되며, 클립보드 복사는 항상 100% 원본 무손실"* 원칙을 고수한다. ShareX의 *"일정 용량 초과 시 자동 JPG 변환(`ImageSizeLimit`)"* 은 Reddit 등에서 사용자 혼동 1순위 원인이므로 도입하지 않는다. | 복사→붙여넣기(HWP·PPT·Slack·Figma) 시 글자 선명도 100% 보장, 사용자가 예측하지 못한 확장자 변경 0건. |
| **D7** | **F3 화면 녹화 화질 3단계 + 최대 해상도** | `record.quality` (`"high"` / `"standard"` / `"compact"`)는 `recording::bitrate` 계수 `0.12 / 0.08 / 0.05`(상한 16 Mbps)에 연결하고, `record.maxResolution` (`"original"` / `"1080p"` / `"720p"`)은 종횡비 유지·세로 회전·짝수 정렬 다운스케일링을 적용한다(Windows `Scaler` GPU 블릿+축소 폴백 · macOS `SCStreamConfiguration`). 확정된 출력 크기 `(vw, vh)`는 인코더·비트레이트·실시간 통계·디스크 용량 경고에 공통 적용하며, 양쪽 OS 녹화기가 모두 소비할 때 UI를 노출한다. | Screen Studio UX 차용: 생소한 비트레이트 숫자 대신 직관적 3단계 + `bytes_per_minute()` 기반 **"약 N MB/분 추정"** 을 함께 표시. |
| **D8** | **크레이트·라이선스·MSRV 단계적 정책 (`MIT` 준수)** | **Phase 1~3**: 순수 Rust(`png 0.18.1` + `jpeg-encoder`)로 C 컴파일러 의존성 없이 PNG+JPG를 먼저 완성한다. 단, 저장소 `Cargo.toml:18`의 **`rust-version = "1.80"` 준수를 위해 `jpeg-encoder 0.7.1`(Rust 1.87 요구) 대신 1.80 호환 `0.6.x` 계열을 검증·고정(또는 MSRV 상향 명시)하며, `0.6.1`/`0.7.1` 모두 포함된 `IJG` 조건을 MIT/Apache-2.0과 함께 `About`에 고지**한다. **Phase 4**: WebP는 `webp 0.3.1`(`default-features = false`로 `img`/`image` 크레이트 유입 차단, `libwebp-sys`: MIT + Google `libwebp` **BSD-3-Clause**)로 도입하고 `COPYING` 고지를 추가한다. **`zenwebp`(AGPL-3.0)는 영구 제외**, `image-webp`(무손실 전용)는 용량 절감 목적에 부적합해 보류한다. | MIT 프로젝트 라이선스·MSRV 1.80·바이너리 비대화·Store PE 격리(`R-NET-2`) 리스크를 사전에 차단. |

### `settings-renewal-proposal.md` (그래파이트 v4)와의 정합 대조표

| v4 초안 키 (`2026-11-30`) | 본 PRD 확정 키 (`2026-12-01`) | 동기화 필요 사항 (`v4` 문서·UI 동반 갱신) |
|---|---|---|
| `output.format` (`png`/`jpg`) | `output.format` (`"png"` / `"jpg"` / *(Phase 4)* `"webp"`) | 기본값 `"png"` 유지, Phase 4에서 `"webp"` 선택지 확장 |
| `output.jpegQuality` (`92`/`85`/`75`) | **`output.quality`** (`"sharp"` / `"balanced"` / `"compact"`) | `v4` 초안의 숫자 키를 공용 화질 키로 교체(JPG 92/85/75, WebP 90/82/70 매핑) |
| `output.macScale` (`2x`/`1x`) | **`output.scaleMode`** (`"native"` / `"logical1x"`) | `v4`의 macOS 전용 노출 규칙을 Windows 4K HiDPI 포함 양 OS 공통으로 갱신 |
| `output.dateSubfolder` (`bool`) | `output.dateSubfolder` (`bool`, 기본 `false`) | 그대로 계승 (`YYYY-MM-DD` 하위 폴더 자동 생성) |
| `record.quality`, `record.maxResolution` | `record.quality` (`"high"`/`"standard"`/`"compact"`), `record.maxResolution` (`"original"`/`"1080p"`/`"720p"`) | 라벨·설명 표기 일치 + Phase 3 OS 녹화기 구현 시점과 UI 노출 동기화 |

---

## 2. 전역 코드베이스 실측 진단

### 2-1. 현재 캡처·녹화 경로별 출력 및 화질 현황 (전 저장 진입점 목록)

| 진입 경로 | 호출 체인 | 현재 출력 포맷·압축 | 원본 해상도·배율/알파 현황 |
|---|---|---|---|
| **F1** 영역/요소/주석 저장 | `CaptureOverlay` → [capture.rs](../../../crates/ink-app/src/capture.rs#L1282-L1376) `finish_with` → `save_image_to_folder` | **동기** `save_png` (`Compression::Fast`) | 정지 프레임 모니터 교차 배율 추출 가능, 주석 완료 시 `PendingCommit` 경유 |
| **F2** 빠른 캡처 (`screen`/`active`/`pick`) | [quick.rs](../../../crates/ink-app/src/quick.rs#L68-L118) / [window_capture.rs](../../../crates/ink-app/src/window_capture.rs#L198-L293) `deliver_window` | **동기** `save_png` (`Compression::Fast`), 창 둥근 귀만 RGBA | macOS `window_shot` 실제 반환 크기와 논리 크기 차이 존재(`actual/logical`) |
| **Shift+F1** / **Alt+F1** | [quick.rs](../../../crates/ink-app/src/quick.rs#L52-L65) / `tick_delay` → `finish_with` | **동기** `save_png` (`Compression::Fast`) | 물리 px, sRGB 8-bit |
| **Shift+F2** 활성 창 | [window_capture.rs](../../../crates/ink-app/src/window_capture.rs#L118-L143) → `deliver_window` | **동기** `save_png` (`Compression::Fast`), 창 둥근 귀만 RGBA | macOS 직접 창 캡처 vs 화면 잘라내기 폴백 경로 분기 |
| **캡처 핀 / 클립보드 핀** 저장 | [capture.rs](../../../crates/ink-app/src/capture.rs#L1994-L2018) `pin_save` (웹뷰 `pin_action` + [lib.rs](../../../crates/tauri-plugin-screen-ink/src/lib.rs#L3767) 트레이 메뉴 양쪽 진입) | **동기** `save_png_preserving_alpha` (`ports.rs` 기본 구현 경유) | 클립보드 핀은 출처 배율 미상(`scale_known=false`) + 전 픽셀 반투명 가능 |
| **Alt+1 / Alt+3** 판서·칠판 저장 | [draw.rs](../../../crates/ink-app/src/draw.rs#L1008-L1120) `begin_draw_export` → 비동기 [lib.rs](../../../crates/tauri-plugin-screen-ink/src/lib.rs#L2090-L2118) `run_export_blocking` & 동기/테스트 [draw.rs](../../../crates/ink-app/src/draw.rs#L1101-L1120) `finish_draw_export` | PNG (`Compression::Fast`) | 모니터 물리 px (`DrawSaveTarget` [draw.rs:165](../../../crates/ink-app/src/draw.rs#L165)에 옵션 미탑재) |
| **완료 카드** `[파일로 저장]` · `[다른 위치…]` | [capture.rs](../../../crates/ink-app/src/capture.rs#L2029-L2132) `save_last` / `save_last_to_path` · [lib.rs](../../../crates/tauri-plugin-screen-ink/src/lib.rs#L3211-L3245) `save_last_as` | **동기** `Ink` 락 내부 인코딩 (`Compression::Fast`) | `LastCapture.bgra` (`Arc<Vec<u8>>`), Save As는 창 종료 후 `cap.last` 재조회 |
| **F3** 화면 녹화 | [record.rs](../../../crates/ink-app/src/record.rs#L231-L267) → `WinRecorder` / `MacRecorder` | MP4 (H.264 + AAC 128kbps), `w×h×fps×0.08` (1~16 Mbps) | 짝수 보정 물리 px, Windows `Fitter`·`Scaler` 폴백 시 크롭 위험 |

### 2-2. `.png` 하드코딩 및 숨은 연결 결함 전수 목록

1. **파일 확장자·인코더 하드코딩 지점**:
   - [adapters.rs](../../../crates/tauri-plugin-screen-ink/src/adapters.rs#L12-L31) (`encode_png`), [adapters.rs](../../../crates/tauri-plugin-screen-ink/src/adapters.rs#L198-L254) (`write_unique_checked` 내부 `.png` 3곳, `save_png_to_path` 기본 확장자 `.png`)
   - [capture.rs](../../../crates/ink-app/src/capture.rs#L2075-L2092) (`last_save_suggestion`의 `format!("{stem}.png")`, `save_last_to_path`), [capture.rs](../../../crates/ink-app/src/capture.rs#L2179) (`save_image_to_folder`)
   - [lib.rs](../../../crates/tauri-plugin-screen-ink/src/lib.rs#L2115-L2117) (`run_export_blocking`), [draw.rs](../../../crates/ink-app/src/draw.rs#L1101-L1120) (`finish_draw_export`), [lib.rs](../../../crates/tauri-plugin-screen-ink/src/lib.rs#L3228) (`save_last_as`의 `.add_filter("PNG", &["png"])`)
   - [template.js](../../../packages/ink-ui/src/lib/models/template.js#L36) (`renderFilenamePreview`의 `` `${name}.png` ``)
   - 테스트/목업: [ink-platform-fake/src/lib.rs](../../../crates/ink-platform-fake/src/lib.rs#L452-L479), [packages/ink-client/src/fake.js](../../../packages/ink-client/src/fake.js#L299)
2. **기존 코드의 숨은 연결 결함 (이번 고도화에서 반드시 함께 해소)**:
   - **알파 보존 누락(저장+복사 양쪽)**: [ports.rs](../../../crates/ink-app/src/ports.rs#L292-L314)에 `set_image_preserving_alpha`와 `save_png_preserving_alpha`가 있으나 [adapters.rs](../../../crates/tauri-plugin-screen-ink/src/adapters.rs#L113-L259)의 `TauriClipboard`·`TauriFiles`가 둘 다 오버라이드하지 않아 기본 구현으로 떨어지고, `encode_png`는 `has_mixed_alpha`만 검사해 **전 픽셀 반투명 클립보드 핀**의 알파가 파일 저장·클립보드 복사 모두에서 제거될 수 있음.
   - **Save As 대상 스냅숏 누락 (`B-15`)**: [lib.rs](../../../crates/tauri-plugin-screen-ink/src/lib.rs#L3211-L3245)의 `save_last_as`가 파일 창 열기 전에는 A의 추천 파일명만 읽고, 사용자가 폴더를 고른 뒤 `save_last_to_path`가 그때의 `cap.last`를 다시 읽어 새 F2 캡처 B를 A의 파일명으로 저장할 수 있음.
   - **메인 스레드 동기 인코딩 + 토스트/핀 경합 (`B-08`)**: F1 직접 저장, F2 `save`/`both`, `pin_save`, `capture.saveLast`가 모두 메인 스레드에서 동기 인코딩을 수행하며, 토스트 `dismiss` 애니메이션 중 `hidden`([lib.rs:3343](../../../crates/tauri-plugin-screen-ink/src/lib.rs#L3343))·`pause`·`acceptToast`([CaptureToastHost.svelte:128](../../../packages/ink-ui/src/lib/screens/CaptureToastHost.svelte#L128))에 카드 ID/세대 구분이 없어 닫힌 카드 부활·새 카드 지우기·늦은 핀 저장의 `cap.last` 오염 위험이 있음.
   - **저장 시점 배율 미확정 (`B-06`)**: [capture.rs](../../../crates/ink-app/src/capture.rs#L248-L262)의 `LastCapture`에 픽셀 생성 시점의 `source_scale`, `scale_known`, `spans_mixed_dpi`가 없어 저장 시점 `1×` 판정이 불가능함.
   - **Windows `Fitter`·`Scaler` 크롭 버그 (`B-01`)**: [windows/recorder.rs](../../../crates/ink-platform-windows/src/recorder.rs#L717-L743)의 `Fitter::copy`는 `crop`이 `Some`일 때 `CopySubresourceRegion`으로 `min(w, vw)`만큼 자르고, `!no_scaler` GPU 폴백 분기마저 동일하게 좌상단을 자르므로 `maxResolution` 축소 시 4K의 좌상단만 녹화될 위험이 있음.
   - **경로 길이 계산 불일치 (`B-14`)**: [naming.rs](../../../crates/ink-domain/src/naming.rs#L154-L185)의 `fit_path`가 UTF-16 단위가 아닌 `chars()`를 세고 `" (99)"`만 예약하지만, [adapters.rs](../../../crates/tauri-plugin-screen-ink/src/adapters.rs#L198-L230)는 `" (9999)"`까지 시도하며 긴 폴더에서도 줄기 8자를 강제로 남김.

---

## 3. 기능·비기능 요구사항 명세

### 3-1. 출력 포맷·화질 요구사항 (`R-OUT-4` ~ `R-OUT-7`)

| ID | 우선 | 요구사항 | 정량 합격 기준 |
|---|---|---|---|
| **R-OUT-4** | P0 | **다중 이미지 형식 & 품질 프리셋**: 파일 저장 시 `output.format` (`png` / `jpg` / Phase 4 `webp`)과 `output.quality` (`sharp` / `balanced` / `compact`)를 지원한다. PNG는 항상 무손실 `Balanced` 압축을 쓰며, JPG는 `sharp=92 (4:4:4)`, `balanced=85 (4:4:4)`, `compact=75 (4:2:0)`으로 인코딩한다. EXIF·XMP·창 제목 등 메타데이터는 모든 포맷에서 0바이트를 유지한다(`R-OUT-3`, `R-LOG-1`). | PNG 무손실 왕복 픽셀 오차 `0` 및 `Compression::Fast` 대비 파일 크기 감소(대표 캡처셋 벤치마크 기록), JPG `4:4:4`에서 12px UI 텍스트 색 번짐 판별 테스트 통과, 메타데이터 청크 0건 |
| **R-OUT-5** | P0 | **투명 알파 안전 처리 & 클립보드 분리**: JPG처럼 알파를 지원하지 않는 포맷으로 저장 시 알파가 유효한 입력(`has_alpha == true`)의 투명·반투명 픽셀(F2 둥근 창 모서리·알파 핀)은 흰색(`#FFFFFF`) 바탕에 straight-alpha 합성 후 저장한다. 클립보드 복사(`Ctrl+C`·`Enter`·더블클릭·핀 복사)는 설정과 무관하게 항상 원본 무손실(`DIB`/`TIFF` + `Fast` PNG, 전체 반투명 핀 포함 `has_any_transparency` 보존)을 유지한다. | JPG 저장 시 F2 둥근 모서리 외곽 RGB가 `(255,255,255)` (검은 귀 `0건`), 전 픽셀 반투명 핀의 PNG 파일 저장 및 클립보드 복사 모두 알파 보존 |
| **R-OUT-6** | P0 | **고해상도 `1×` 축소 저장 & 날짜 폴더**: `output.scaleMode == "logical1x"`이고 `scale_known == true && !spans_mixed_dpi && source_scale > 1.01`일 때, premultiplied alpha 기반으로 `round(w/scale) × round(h/scale)` 크기로 고품질 다운스케일 저장한다. `output.dateSubfolder == true`이면 대상 폴더 아래 `YYYY-MM-DD` 하위 폴더를 생성하되 UTF-16 기준 Windows 260자 한도(` (9999)`+NUL 포함)를 넘지 않도록 처리한다. | 2× 3840×2160 캡처 → `1920×1080` 저장, 둥근 모서리 반투명 경계 흰/회색 띠(halo) 오차 `≤ 1/255`, UTF-16 경로 초과 `0건`, 날짜 폴더 권한 실패 시 사진 폴더 안전 폴백 |
| **R-OUT-7** | P0 | **저장 시점 일회성 포맷·화질 선택**: ① 완료 프리뷰 카드(`CaptureToast`) 인플레이스 저장 옵션 뷰, ② F1 툴바 `[저장 ▾]` 팝오버(`flushAnnotText`+입력 배리어+`commit_plain` 포함), ③ `[다른 위치…]` 저장 창 확장자(`.png`/`.jpg`/`.jpeg`/`.webp`) 자동 감지로 기본 설정을 바꾸지 않고 이번 저장만 다른 포맷/화질로 저장한다. Save As는 다이얼로그 열기 전 티켓을 스냅숏하고 사용자가 확인한 최종 경로·포맷에만 안전하게 쓴다. | 일회성 저장 후 `output.format`/`output.quality` 불변, 토스트 카드 내 전환 시 팝업 잘림 `0 px`, Save As 도중 새 F2 캡처 발생 시에도 원래 스냅숏 이미지 저장 |

### 3-2. F3 녹화 화질·해상도 요구사항 (`R-REC-4` ~ `R-REC-5`)

| ID | 우선 | 요구사항 | 정량 합격 기준 |
|---|---|---|---|
| **R-REC-4** | P0 | **녹화 화질 3단계 (`record.quality`)**: `high`(계수 `0.12`), `standard`(기본 `0.08`), `compact`(`0.05`)로 목표 비트레이트를 산출하고(`1~16 Mbps` 클램프), 설정 UI에 `recording::bytes_per_minute()` 기반 추정 MB/분을 실시간 표기한다. | `bitrate_for(1920,1080,30, High/Standard/Compact)`가 각각 `7.46 / 4.98 / 3.11 Mbps`로 정확히 계산되고 단위 테스트 통과 |
| **R-REC-5** | P0 | **최대 녹화 해상도 (`record.maxResolution`)**: `original` / `1080p` / `720p` 중 선택 시 가로형은 `1920×1080`/`1280×720`, 세로형(`h > w`)은 `1080×1920`/`720×1280` 경계 상자 내에서 종횡비를 유지해 짝수 정렬 다운스케일링한다(확대 금지, `< 540×960`·`< 16px` 극소 입력은 비율 왜곡 금지 패딩/명시 오류). 확정된 출력 크기를 인코더·비트레이트·통계·용량 경고에 동일 적용한다. | 4K(3840×2160) 모니터에서 `1080p` 선택 시 `1920×1080` 전체 화면 축소(좌상단 크롭 버그 `0건`), 세로 창 `1080×1920` 녹화 시 종횡비 왜곡 `0`, `< 16px` 왜곡 `0` |

### 3-3. 성능 · 자원 · 프라이버시 예산
- **캡처 진입(M1) · 실시간 동기화(`R-CAP-30`) 무영향**: 저장 인코딩은 캡처 완료 후 백그라운드 워커에서 수행해 M1(`p50 ≤ 80ms`)과 오버레이 프레임에 영향 0.
- **전 경로 비동기 저장 & 스냅숏 격리**: Phase 1부터 F1 직접 저장, F2 `save`/`both`, `pin_save`(웹뷰+메뉴), `capture.saveLast`/`saveLastWith`, Save As, `run_export_blocking` 모두 픽셀 다운스케일·인코딩·원자적 디스크 I/O를 `spawn_blocking` 워커에서 실행하고, UI 연속 클릭은 워커 투입 전 합쳐(coalesce) 중복 파일 생성을 막는다. `LastCapture.bgra`는 `Arc::clone`으로 O(1) 참조만 넘겨 불필요한 33 MB(4K) 복사를 피한다.
- **네트워크 0 (`R-NET-2`) & 개인정보 (`R-LOG-1`)**: 신규 크레이트는 100% 오프라인 이미지 코덱만 사용(`winhttp`/`reqwest` 0). 로그에는 파일명·폴더명 대신 **포맷·화질 토큰·해상도·소요 ms·바이트 수**만 기록(예: `saved jpg/balanced 1920x1080 -> 184220 bytes in 19 ms`).

---

## 4. 초보자 친화 UX · 카피 · 저장 시점 인터랙션 명세

### 4-1. 설정 스키마 (`crates/ink-domain/src/settings.rs`)

| 경로 | 검증 규칙 (`Rule`) | 기본값 | v3 하위 호환 |
|---|---|---|---|
| `output.format` | `Choice(&["png", "jpg"])` *(Phase 4: `"webp"` 추가)* | `"png"` | 기존 설정 파일에 없으면 `"png"` 자동 채움 |
| `output.quality` | `Choice(&["sharp", "balanced", "compact"])` | `"balanced"` | 기존 설정 파일에 없으면 `"balanced"` |
| `output.scaleMode` | `Choice(&["native", "logical1x"])` | `"native"` | 기존 설정 파일에 없으면 `"native"` |
| `output.dateSubfolder` | `Bool` | `false` | 기존 설정 파일에 없으면 `false` |
| `record.quality` | `Choice(&["high", "standard", "compact"])` | `"standard"` | 기존 설정 파일에 없으면 `"standard"` *(Phase 3에서 UI 노출)* |
| `record.maxResolution` | `Choice(&["original", "1080p", "720p"])` | `"original"` | 기존 설정 파일에 없으면 `"original"` *(Phase 3에서 UI 노출)* |

### 4-2. 초보자 친화적 한/영 문구표 (AI Slop 0 · 해요체 1문장 26자 내외)

| 설정 항목 | 한국어 라벨 & 선택지 | 한국어 부제 (설명) | 영어 라벨 & 선택지 |
|---|---|---|---|
| `output.format` | **이미지 파일 형식**<br>`PNG (선명함)` · `JPG (가벼움)` *(P4: `WebP`)* | 파일 저장에만 적용돼요 · 복사는 항상 원본 화질 | **Image format**<br>`PNG (Crisp)` · `JPG (Small)` *(P4: `WebP`)* |
| `output.quality` *(JPG/WebP)* | **↳ 저장 화질**<br>`선명하게` · `보통 (추천)` · `가볍게` | `JPG`는 글자가 번지지 않게 선명도를 지켜요 | **↳ Save quality**<br>`Sharp` · `Balanced` · `Compact` |
| `output.quality` *(PNG일 때)* | **↳ 저장 화질** *(흐리게·비활성)* | `PNG`는 선택한 크기에서 화질 손실 없이 저장돼요 | **↳ Save quality** *(disabled)* |
| `output.scaleMode` | **고해상도 화면 저장 크기**<br>`원본 선명도` · `화면 보기 크기` | 고배율 화면에서 용량과 크기를 줄여 저장할 수 있어요 | **HiDPI save size**<br>`Original` · `Standard (1×)` |
| `output.dateSubfolder` | **날짜별 폴더에 정리** (`Switch`) | 오늘 날짜(`2026-12-01`) 폴더를 자동으로 만들어요 | **Organize by date** (`Switch`) |
| `record.quality` *(Phase 3)* | **영상 화질**<br>`선명하게` · `보통` · `가볍게` + `약 37 MB/분 추정` | 숫자가 높을수록 선명하고 파일이 커져요 *(1080p 기준)* | **Video quality**<br>`High` · `Standard` · `Compact` + `~37 MB/min est.` |
| `record.maxResolution` *(Phase 3)* | **최대 녹화 크기**<br>`원본` · `FHD (1080p)` · `HD (720p)` | 큰 화면을 줄여서 용량과 CPU 사용량을 낮춰요 | **Max resolution**<br>`Original` · `1080p` · `720p` |

> **투명 모서리 안내**: F2 창 캡처 사용자 또는 `output.format == "jpg"` 선택 시 보조 줄에 `투명 모서리는 흰색으로 채워져요`를 간결히 표기한다.

### 4-3. 저장 시점 인터랙션 3종 (설정창 밖에서도 즉시 변경)

#### A. 완료 프리뷰 카드(`CaptureToast`, `420 × 118 px`) 내부 인플레이스 저장 옵션 뷰
네이티브 창(`484×194px`) 바깥으로 팝오버가 잘리지 않도록(`B-02`), 카드 내부를 3행 컴팩트 옵션 패널로 **제자리 전환(in-place toggle)** 한다.
- **진입 & 폭 예산 (`234px` 우측 열)**:
  - 복사 완료 상태 3행: `[파일로 저장 ▾]` (분할 알약 `~96px`) + `[다른 위치…]` (`~64px`) + `[✎]` (`28px`) + `gap 12px` = **`200px ≤ 234px`** (영어: `[Save file ▾] ~88px` + `[Save as…] ~72px` + `28px` + `12px` = **`200px ≤ 234px`**) → 한 줄 완벽 수용!
- **인플레이스 옵션 뷰 레이아웃 (`420 × 118 px` 전체 폭 `396px` 활용)**:
  ```text
  ┌────────────────────────────────────────────────────────────────────────────┐
  │  [←] 이번 저장 형식 · 화질                                                 │  1행: 22px
  │  형식   ( PNG · 깨짐 없음 )  ( JPG · 가볍게 )                              │  2행: 30px
  │  화질   [ 선명하게 ]  [ 보통 ]  [ 가볍게 ]   │  크기  [원본] [1×]  [ 저장 ]  │  3행: 30px
  └────────────────────────────────────────────────────────────────────────────┘
  ```
- **포커스·타이머·경합 안전장치 (`lib.rs` `.focusable(false)` 대응)**:
  - `ink-capture-toast`는 평상시 다른 창의 포커스를 뺏지 않기 위해 `.focusable(false)`([lib.rs:1170](../../../crates/tauri-plugin-screen-ink/src/lib.rs#L1170))로 생성된다. 따라서 인플레이스 옵션 뷰 진입 시 **① `captureToast.pause(card_id)`로 타이머 정지 + ② 사용자가 옵션 뷰를 열었을 때만 임시로 `set_focusable(true)` 및 웹뷰 포커스 획득 → ③ `[저장]` / `[←]` / `Esc`로 빠져나올 때 `set_focusable(false)` 복귀(이전 활성 창 포커스 방해 최소화)** 를 명시적으로 설계한다.
  - 저장 클릭 시 UI는 표시 중인 `card_id` + `SaveImageOpts`를 전달하고, **닫기(`dismiss`)가 시작된 즉시 UI에서 해당 `card_id`를 무효화**해 뒤늦은 모핑이 닫힌 카드를 부활시키지 못하게 한다(`B-08`).

#### B. F1 확정 툴바 (`CaptureToolbar`) `[저장 ▾]` 팝오버
- 기존 `CaptureToolbar`의 `save` 버튼은 **1클릭 시 설정값 그대로 즉시 저장**(속도 저하 0).
- `save` 버튼 우측의 작은 `▾` 트리거를 누르면 [captureToolbar.js](../../../packages/ink-ui/src/lib/models/captureToolbar.js#L325)의 `placeToolOptions` 배치 엔진을 재사용해 툴바 위/아래에 작은 저장 옵션 팝오버를 띄운다(`ColorWidthPanel`과 상호 배타).
- `[저장 ▾]` 확정 저장은 반드시 기존 **`flushAnnotText()` + 2프레임 입력 배리어**([CaptureOverlay.svelte:940-965](../../../packages/ink-ui/src/lib/screens/CaptureOverlay.svelte#L940-L965))를 통과해야 하며, 주석이 1개 이상일 때는 `PendingCommit`에, `items == 0`으로 돌아가 `commit_plain`으로 분기될 때([capture.rs:2508-2510](../../../crates/ink-app/src/capture.rs#L2508-L2510))도 선택한 `SaveImageOpts`가 유실 없이 전달되어야 한다(`B-07`).

#### C. `[다른 위치…]` OS 저장 창 (`save_last_as`)
- 다이얼로그를 열기 **직전**에 `SaveAsTicket { capture_id, bgra: Arc<Vec<u8>>, width, height, has_alpha, source_scale, scale_known, spans_mixed_dpi, default_opts }`를 고정한다(`B-15`).
- `last_save_suggestion`이 현재 설정된 `output.format` 확장자(`.png` 또는 `.jpg`)를 기본 파일명으로 제안한다.
- Windows `IFileSaveDialog`에는 `PNG (*.png)`, `JPEG (*.jpg)` 2개 필터(선택한 기본 포맷을 첫 번째로)를 등록하고, macOS `NSSavePanel`은 `add_filter("Image", &["png", "jpg"])` + 기본 파일명 확장자로 제안한다.
- 사용자가 최종 확인한 경로의 확장자(`.jpg`/`.jpeg`/`.png`/`.webp`)를 우선 판별해 그 포맷으로 인코딩하되, 확장자가 이미지 형식이 아닐 때만 설정 기본 확장자를 문자열 뒤에 붙이고, 저장 실패 시 기존 파일을 손상시키지 않는 원자적 임시 파일 교체로 기록한다(`B-09`).

---

## 5. 추가 편의 옵션 검토 및 채택/제외 보고

과도한 기능 비대화를 피하고 초보자에게 즉각적 효용이 있는 항목만 엄선했습니다. (Codex 검수 의견을 반영해 토스트 카드 내 기본값 승격 버튼은 1차 핵심 범위에서 후순위로 분리했습니다.)

### 5-1. 채택한 추가 편의 옵션 (핵심 4종 + 후순위 1종 = 총 5종)

| # | 편의 옵션 | 우선 | 사용자 체감 이득 | 과도하지 않은 이유 & 설계 위치 |
|---|---|---|---|---|
| **1** | **저장 완료 후 실측 파일 크기 배지** (`SavedFile.bytes`) | **P0 (1차 포함)** | 방금 저장한 PNG vs JPG 용량 차이(`예: 1.8 MB` vs `184 KB`)를 토스트 카드 메타 줄에서 즉시 확인 → 화질 선택 감각을 스스로 학습 | 가짜 사전 예측 숫자가 아닌 실제 디스크 기록 후 `bytes` 표시(`size_label()` 재사용), 카드 조작 0개 증가 |
| **2** | **날짜별 하위 폴더 자동 정리** (`output.dateSubfolder`) | **P0 (1차 포함)** | 수업·업무 캡처가 한 폴더에 수천 장 섞이지 않고 `2026-12-01/` 폴더별로 자동 정돈 | 설정창 스위치 1개(기본 꺼짐), `naming` 로직과 분리해 기존 파일명 템플릿 호환 |
| **3** | **고해상도 `1×` 축소의 Windows HiDPI 공통 지원** | **P0 (1차 포함)** | 맥 Retina뿐 아니라 Windows 4K(150~200%) 노트북/전자칠판에서도 문서 붙여넣기 적정 해상도·용량으로 1클릭 축소 | 플랫폼 분기 대신 `scale_known && source_scale > 1.01` 조건으로 동작하므로 UI·도메인 코드가 오히려 단순해짐 |
| **4** | **PNG 파일 저장 자동 `Balanced` 압축 최적화** | **P0 (1차 포함)** | 별도 옵션 조작 없이도 기본 PNG 저장 용량을 화질 손실 0%로 자동 경량화 | 사용자 UI 노출 0개, 클립보드 복사는 `Fast` 유지로 체감 속도 손실 없음 |
| **5** | **토스트 내 "이 형식을 기본값으로" 1클릭 승격** | **P1 (후순위 · Phase 2.5)** | 우연히 일회성으로 JPG 저장을 쓰다 마음에 들면 설정창 없이 기본값 전환 | **Codex 검수 반영**: 초기 `420×118px` 인플레이스 뷰의 단순성과 3행 여백을 지키기 위해 1차 출하에서 빼고, 실사용 피드백 확인 후 후속 패치로 배치 |

### 5-2. 의도적으로 제외한 과도한 옵션 (4종)

| 제외 항목 | 제외 이유 |
|---|---|
| `AVIF` · `HEIC` · `BMP` · `TIFF` · `GIF` 남발 | `AVIF`/`HEIC`는 인코딩이 너무 느리고(초~수초) 앱/웹 호환·코덱 특허 이슈가 크며, 초보자에게 선택 피로만 가중 |
| `JPEG Q 1~100` 숫자 슬라이더 · `4:4:4`/`4:2:0` · `Mbps` 수동 입력 | 초보자가 `Q78` vs `Q84` 차이를 알기 어렵고, 실수로 `Q30` 등을 고르면 앱 화질이 나빠 보임 |
| ShareX식 *"N KB 초과 시 자동 JPG 변환"* | 사용자 의도와 다른 확장자로 저장되어 *"설정이 고장 났다"* 는 혼동을 유발(Reddit 최다 불만) |
| 클립보드 복사 손실 압축(JPG 복사) | Windows/macOS 클립보드 표준이 DIB/TIFF/PNG이며, 붙여넣기 시 글자 깨짐만 발생 |

---

## 6. Phase 0 ~ Phase 4 우선순위 · 작업 효율 마스터 로드맵

### 6-1. 효율 극대화 전략 (Codex 검수 반영 개정)
1. **순수 도메인 계약 선고정 (Phase 0)**: Rust와 Svelte가 공유하는 설정 키·`SaveImageOpts`·`SavedFile.bytes`·`CaptureToastEvent.savedBytes` 계약을 먼저 고정해 백엔드와 UI의 병렬 개발을 가능하게 한다.
2. **비동기 저장 워커 + 전 저장 진입점 Phase 1 통합**: JPG·`Balanced` PNG를 켜는 Phase 1에서 **F1 직접 저장·F2 저장·핀(웹뷰+메뉴)·토스트·Save As 티켓·판서(비동기+동기)** 전부를 `spawn_blocking` 워커 및 공통 인코더로 한 번에 통합해 메인 스레드 블로킹·저장 레이스(`B-08`, `B-15`)를 초기 단계에서 원천 차단한다.
3. **녹화 UI는 Phase 3에 동기화 노출**: F3 녹화 설정(`record.quality`, `record.maxResolution`)은 Windows `WinRecorder`와 macOS `MacRecorder` 양쪽이 실제로 소비하는 Phase 3 완료 시점에 맞춰 설정창에 노출한다.
4. **WebP (`libwebp-sys`)는 Phase 4 격리**: C 컴파일러와 `BSD-3-Clause` 고지가 필요한 WebP를 마지막 단계로 분리해 Phase 1~3 출하 리스크를 최소화한다.

### 6-2. 단계별 상세 계획 & 수정 파일 목록 (누락 파일 보완 완료)

| Phase | 목표 & 병렬 가능성 | 대상 파일 | 완료 관문 (Gate) |
|---|---|---|---|
| **Phase 0**<br>도메인 계약 & 설정 스키마 | - `ImageFormat`, `ImageQuality`, `ScaleMode`, `SaveImageOpts`, `SaveAsTicket` 정의<br>- `settings.rs` 6키(`output.*` 4개, `record.*` 2개) 추가 및 v3 호환<br>- `recording::bitrate_for`, `fit_max_resolution`(세로 회전·짝수·극소 가드) 순수 함수<br>- `image::flatten_alpha_white`, `image::downscale_premul` 순수 픽셀 함수<br>- `naming::fit_path` UTF-16 + ` (9999)` + NUL 예산 보정<br>- `SavedFile { name, path, fell_back, bytes: u64 }` 확장 (양 OS 녹화기·페이크 생성자 포함) | - [settings.rs](../../../crates/ink-domain/src/settings.rs)<br>- [image.rs](../../../crates/ink-domain/src/image.rs)<br>- [recording.rs](../../../crates/ink-domain/src/recording.rs)<br>- [naming.rs](../../../crates/ink-domain/src/naming.rs)<br>- [ports.rs](../../../crates/ink-app/src/ports.rs)<br>- [state.rs](../../../crates/ink-app/src/state.rs)<br>- [windows/recorder.rs](../../../crates/ink-platform-windows/src/recorder.rs)<br>- [macos/recorder.rs](../../../crates/ink-platform-macos/src/recorder.rs)<br>- [ink-platform-fake/src/lib.rs](../../../crates/ink-platform-fake/src/lib.rs) | **G0**: `cargo test -p ink-domain` 및 `cargo check --workspace` 통과 (알파 평탄화, premul 경계 오차 `≤1`, UTF-16 260자 경계, 세로/극소 해상도 짝수 정렬, v3 구버전 설정 경고 0) |
| **Phase 1**<br>순수 Rust PNG·JPG 인코더 · 비동기 워커 · 전 진입점 배선 | - `Cargo.toml` / `tauri-plugin-screen-ink`에 `jpeg-encoder` (`0.6.x` MSRV 1.80 호환 확인) 추가 + dev `opt-level = 3` (`flate2`·`miniz_oxide`·`crc32fast`·`jpeg-encoder`)<br>- `adapters.rs`: `encode_image(w, h, bgra, opts)` (`Balanced` PNG / `4:4:4`·`4:2:0` JPG), `TauriClipboard::set_image_preserving_alpha` + `TauriFiles::save_image_preserving_alpha` (`has_any_transparency`), 날짜 폴더, 문자열 확장자 추가, 임시 파일 원자적 교체<br>- `LastCapture`에 `source_scale`, `scale_known`, `spans_mixed_dpi`, `has_alpha`, `saved_bytes` 기록(F1 정지 프레임 + macOS `window_shot` 실/논리 비율 + 클립보드 핀 미상 보존)<br>- `PendingCommit` + `commit_plain`에 `SaveImageOpts` 보존(`B-07`), `DrawSaveTarget` [draw.rs:165](../../../crates/ink-app/src/draw.rs#L165) 확장(`run_export_blocking` + `finish_draw_export` 동기화)<br>- **전 저장 진입점 비동기 `spawn_blocking` 워커 + 세대 가드 + Save As 티켓 스냅숏 (`B-08`, `B-15`)**: F1, F2(`deliver_window`), 핀(웹뷰+메뉴), `saveLast`, `saveLastWith`, `saveLastAs` | - [Cargo.toml](../../../Cargo.toml)<br>- [crates/tauri-plugin-screen-ink/Cargo.toml](../../../crates/tauri-plugin-screen-ink/Cargo.toml)<br>- [adapters.rs](../../../crates/tauri-plugin-screen-ink/src/adapters.rs)<br>- [capture.rs](../../../crates/ink-app/src/capture.rs)<br>- [window_capture.rs](../../../crates/ink-app/src/window_capture.rs)<br>- [macos/window_shot.rs](../../../crates/ink-platform-macos/src/window_shot.rs)<br>- [draw.rs](../../../crates/ink-app/src/draw.rs)<br>- [lib.rs](../../../crates/tauri-plugin-screen-ink/src/lib.rs)<br>- [ink-platform-fake/src/lib.rs](../../../crates/ink-platform-fake/src/lib.rs) | **G1**: `cargo test --workspace` 통과 (PNG 무손실 & Fast 대비 용량 절감 벤치마크, JPG `FF D8 FF` + `4:4:4` + 흰색 귀 합성, Save As 스냅숏 경합, 토스트 닫기/새 캡처/중복 클릭 경합, F1/F2/핀/판서 전 경로 테스트) |
| **Phase 2**<br>초보자 UX · 토스트 인플레이스 · 툴바 팝오버 *(Phase 1과 병렬 가능)* | - `ink-client` IPC 타입·전송·이벤트(`saveLastWith`, `captureToast.pause`/`hidden(cardId)`, `savedBytes`) 및 `fake.js` 모크 연결 + `capabilities/default.json` 권한 갱신<br>- `CapturePage.svelte`에 `output.*` 4개 설정 UI(PNG 선택 시 화질 비활성) 배치 + `settings-renewal-proposal.md` 키 정합<br>- `CaptureToast.svelte` / `CaptureToastHost.svelte`: 인플레이스 옵션 뷰, `.focusable(false)` 토글 포커스 관리, 닫힘 즉시 카드 ID 무효화, 연속 클릭 coalesce, 실측 용량 표시<br>- `CaptureToolbar.svelte` / `CaptureOverlay.svelte`: `[저장 ▾]` 팝오버 + `flushAnnotText`·입력 배리어·`commit_plain` 옵션 전달<br>- `SettingsWindow.svelte`([L776](../../../packages/ink-ui/src/lib/screens/SettingsWindow.svelte#L776)) `About` 오픈소스 고지(`jpeg-encoder` + `IJG`), `about.{ko,en}.json`, `Preview.svelte`, `template.js`, `settingsMeta.js`, `settingsSearch.js`, `i18n(ko/en)` & `i18n-build.mjs` 생성 번들 갱신 | - [index.js](../../../packages/ink-client/src/index.js) · [tauri.js](../../../packages/ink-client/src/tauri.js) · [hub.js](../../../packages/ink-client/src/hub.js) · [fake.js](../../../packages/ink-client/src/fake.js)<br>- [default.json](../../../apps/screen-ink/src-tauri/capabilities/default.json)<br>- [CapturePage.svelte](../../../packages/ink-ui/src/lib/screens/CapturePage.svelte)<br>- [SettingsWindow.svelte](../../../packages/ink-ui/src/lib/screens/SettingsWindow.svelte)<br>- [Preview.svelte](../../../packages/ink-ui/src/preview/Preview.svelte)<br>- [CaptureToast.svelte](../../../packages/ink-ui/src/lib/components/CaptureToast.svelte) · [CaptureToastHost.svelte](../../../packages/ink-ui/src/lib/screens/CaptureToastHost.svelte)<br>- [CaptureToolbar.svelte](../../../packages/ink-ui/src/lib/components/CaptureToolbar.svelte) · [CaptureOverlay.svelte](../../../packages/ink-ui/src/lib/screens/CaptureOverlay.svelte)<br>- [captureToast.js](../../../packages/ink-ui/src/lib/models/captureToast.js) · [captureToolbar.js](../../../packages/ink-ui/src/lib/models/captureToolbar.js)<br>- [template.js](../../../packages/ink-ui/src/lib/models/template.js) · [settingsMeta.js](../../../packages/ink-ui/src/lib/models/settingsMeta.js) · [settingsSearch.js](../../../packages/ink-ui/src/lib/models/settingsSearch.js)<br>- `packages/ink-ui/src/lib/i18n/{areas/*.json,ko.json,en.json}` ([i18n-build.mjs](../../../scripts/i18n-build.mjs)) | **G2**: `npm run i18n:check && npm test && npm run check && npm run build` 0오류, `Preview.svelte` / `aside-qa` 다크·라이트·`900×600`·`forced-colors`·토스트 포커스 토글 통과 |
| **Phase 3**<br>F3 녹화 화질·해상도 양 OS 완성 + 녹화 설정 UI 노출 | - `WinRecorder::Fitter` / `Scaler`: 원본 범위와 목표 `(vw, vh)` 분리, GPU 스케일러 실패 시에도 좌상단 크롭 금지(CPU/비율 축소 폴백 또는 명시 오류) (`B-01`)<br>- `MacRecorder` `filter_for` & `open_stream`: 소스 좌표 유지 + `fit_max_resolution` 세로 회전·짝수·극소 가드(`B-12`)<br>- `record.rs`: 확정된 출력 `(vw, vh)`를 인코더·비트레이트·통계·디스크 용량 경고에 공통 적용<br>- `CapturePage.svelte`에 `record.quality` (추정 MB/분 배지 포함) · `record.maxResolution` 노출<br>- Windows / macOS 실기 QA (4K PNG/JPG, 혼합 DPI, F2 둥근 창, F3 세로·울트라와이드·창 리사이즈·1080p/720p) | - [record.rs](../../../crates/ink-app/src/record.rs)<br>- [windows/recorder.rs](../../../crates/ink-platform-windows/src/recorder.rs)<br>- [macos/recorder.rs](../../../crates/ink-platform-macos/src/recorder.rs)<br>- [CapturePage.svelte](../../../packages/ink-ui/src/lib/screens/CapturePage.svelte) (`record.*` UI 활성화)<br>- `packages/ink-ui/src/lib/i18n/*` | **G3**: `cargo test --workspace` + Windows/macOS 실기 캡처·녹화 체크리스트(`SIM-1`~`SIM-10`) 전수 통과 |
| **Phase 4**<br>WebP 확장 (선택 분리) | - `webp 0.3.1` (`default-features = false`, `libwebp-sys`) 도입 및 Windows MSVC / macOS Clang / CI 빌드 검증<br>- `encode_image`에 `WebP` (손실 Q90/82/70 + 알파 보존, `16383px` 상한 초과 시 사용자 확인 경로 일관 폴백 `B-10`) 추가<br>- 설정창·인플레이스 옵션·Save As 필터에 `WebP` 노출 및 `About` 고지(`libwebp` BSD-3-Clause) 추가<br>- `release-verify.mjs --check-store-pe <exe>` + `R-NET-2` PE import / CSP 감사 | - [Cargo.toml](../../../Cargo.toml)<br>- [adapters.rs](../../../crates/tauri-plugin-screen-ink/src/adapters.rs)<br>- [SettingsWindow.svelte](../../../packages/ink-ui/src/lib/screens/SettingsWindow.svelte)<br>- [about.ko.json](../../../packages/ink-ui/src/lib/i18n/areas/about.ko.json) · [about.en.json](../../../packages/ink-ui/src/lib/i18n/areas/about.en.json) | **G4**: 양 OS Release 빌드 + WebP 손실/알파 왕복 테스트 + `--check-store-pe` & `R-NET-2` 독립 관문 통과 |

---

## 7. 버그 디버깅 마스터 플랜 (`B-01` ~ `B-16`: 치명 · 중대 · 중간 · 소형)

전역 코드베이스 실측 및 Codex 교차 검수를 통해 도출한 **치명 4건 · 중대 7건 · 중간 3건 · 소형 2건 (총 16건)** 의 사전 방어·디버깅 계획입니다.

### 7-1. 치명 버그 (`Critical`)

| ID | 대상 파일·위치 | 원인 (Root Cause) | 재현 시나리오 | 수정·방어 설계 | 회귀 테스트 / 진단 기준 |
|---|---|---|---|---|---|
| **B-01** | [windows/recorder.rs:346-360](../../../crates/ink-platform-windows/src/recorder.rs#L346-L360), [717-743](../../../crates/ink-platform-windows/src/recorder.rs#L717-L743) | `Fitter`와 `Scaler`가 분리된 상태에서 `Fitter::copy`가 `crop = Some`일 때 `CopySubresourceRegion`으로 `min(w, vw)`만 자르고, GPU 스케일러 실패/폴백(`!no_scaler` 분기)마저 좌상단만 크롭함. | 4K 모니터에서 `maxResolution = "1080p"`로 F3 녹화 실행 (또는 GPU 스케일러 실패 상황) | WGC 원본 크기/크롭 사각형과 인코더 출력 `(vw, vh)`를 분리하고, `(w != vw \|\| h != vh)`일 때 `Scaler::blt(src_rect → dst_rect)`를 사용하며 GPU 폴백에서도 전체 범위를 축소하거나 명시 오류를 반환(좌상단 크롭 금지). | `Fitter` 테스트: `3840×2160` 4사분면 텍스처 → `1920×1080` 변환 시 우하단 사분면 색상 존재, 폴백 시에도 크롭 0건 |
| **B-02** | [lib.rs:1161-1175](../../../crates/tauri-plugin-screen-ink/src/lib.rs#L1161-L1175) (`CAPTURE_TOAST`), [CaptureToastHost.svelte:72-98](../../../packages/ink-ui/src/lib/screens/CaptureToastHost.svelte#L72-L98) | `ink-capture-toast` 창이 `484×194px` 고정 + 클릭 통과 + **`.focusable(false)`** 설정됨. 외부 팝오버는 잘리고, 제자리 뷰도 포커스 제어 없이는 `Tab`/`Enter`/`Esc`가 안 먹힘. | 완료 프리뷰 카드에서 형식 변경 메뉴 열기 및 키보드 조작 시도 | **카드 외부 팝오버 금지**(`420×118px` 인플레이스 뷰 전환). 옵션 뷰 진입 시에만 임시로 `set_focusable(true)` + 웹뷰 포커스, 종료 시 `set_focusable(false)` 복귀. | `CaptureToast` `scrollHeight ≤ 118`, `scrollWidth ≤ 420`, 옵션 열림 상태에서 `Tab`/`Enter`/`Esc` 동작 확인 |
| **B-03** | `rfd 0.17.2` (`src/backend/macos/file_dialog/panel_ffi.rs:107-121`), [lib.rs:3228](../../../crates/tauri-plugin-screen-ink/src/lib.rs#L3228) | macOS `NSSavePanel`에서 `rfd`의 `add_filters`가 모든 필터 확장자를 `setAllowedFileTypes` 하나로 합칠 뿐 OS 포맷 드롭다운을 만들지 않음. | macOS `[다른 위치…]` 클릭 시 PNG/JPG 선택 드롭다운을 기대함 | macOS는 `add_filter("Image", &["png", "jpg"])`로 확장자 입력을 허용하되 제안 파일명 확장자를 `output.format`에 맞추고, 실제 포맷 선택은 **인앱(토스트/툴바)** 과 **파일명 끝 확장자 감지**로 처리. | macOS 테스트: `foo.jpg` 입력 → JPEG, `foo` 입력 → 설정 기본 확장자 자동 부착 |
| **B-15** | [lib.rs:3211-3245](../../../crates/tauri-plugin-screen-ink/src/lib.rs#L3211-L3245), [capture.rs:2075-2132](../../../crates/ink-app/src/capture.rs#L2075-L2132) | **`Save As` 대상 스냅숏 누락 레이스**: 파일 창 열기 전에는 A의 추천 파일명(`last_save_suggestion`)만 읽고, 블로킹 창이 닫힌 뒤 `save_last_to_path`가 그때의 `cap.last`를 재조회함. 그사이 F2 캡처 B가 발생하면 **A의 이름으로 B가 저장**됨. | `[다른 위치…]` 창이 열린 상태에서 2초 지연 캡처/다른 단축키로 F2 B 촬영 후 `[저장]` 클릭 | 파일 창을 열기 **직전**에 `SaveAsTicket { capture_id, bgra: Arc::clone, dims, has_alpha, scale 메타, default_opts }`를 발급해 잠그고, 창 종료 후 선택 경로를 해당 티켓에만 적용(토스트 저장 요청도 표시 중인 `capture_id` 전달). | 통합 테스트(`SIM-9`): 티켓 A 발급 → `LastCapture`를 B로 교체 → 티켓 A 경로 저장 실행 시 A 픽셀이 기록됨 |

### 7-2. 중대 버그 (`Major`)

| ID | 대상 파일·위치 | 원인 | 재현 시나리오 | 수정·방어 설계 | 회귀 테스트 |
|---|---|---|---|---|---|
| **B-04** | [image.rs](../../../crates/ink-domain/src/image.rs), [adapters.rs](../../../crates/tauri-plugin-screen-ink/src/adapters.rs) | F2 창 캡처 둥근 모서리 바깥 픽셀은 RGB가 어둡고 알파만 `0`임. JPG 저장 시 알파만 버리면 **네 귀에 검은 삼각형** 발생. | `output.format = "jpg"` 상태에서 F2 창 캡처 저장 | `has_alpha == true`인 JPG 저장 시 `flatten_alpha_white(bgra)`로 `#FFFFFF` 흰색 바탕 straight-alpha 합성 후 RGB 인코딩. | 단위 테스트: 모서리 `[0,0,0,0]` 둥근 창 → `flatten_alpha_white` 후 RGB `[255,255,255]` |
| **B-05** | [image.rs:104-133](../../../crates/ink-domain/src/image.rs#L104-L133) | 기존 `thumbnail()`은 straight-alpha 단순 평균이라 투명 `[0,0,0,0]`과 흰색 `[255,255,255,255]` 축소 시 **회색/검은 테두리(halo)** 발생. | 2× Retina F2 둥근 창을 `logical1x` + `PNG`로 축소 저장 | `downscale_premul(w, h, bgra, dst_w, dst_h)` 신설: `rgb * a` 누적 후 `sum_rgb / sum_a` 복원으로 투명 픽셀 오염 0 차단. | 단위 테스트: `[0,0,0,0]` + `[255,255,255,255]` 축소 시 RGB `255` 유지 |
| **B-06** | [capture.rs:248-262](../../../crates/ink-app/src/capture.rs#L248-L262), [window_shot.rs:131](../../../crates/ink-platform-macos/src/window_shot.rs#L131), [adapters.rs:113-131](../../../crates/tauri-plugin-screen-ink/src/adapters.rs#L113-L131) | ① `LastCapture`에 픽셀 생성 시점 배율이 없어 토스트 모니터 배율로 뒤늦게 나누면 `1×`가 이중 축소되거나 혼합 DPI가 왜곡됨. ② `TauriClipboard::set_image_preserving_alpha` 미구현 및 `encode_png` `has_mixed_alpha` 체크로 전 픽셀 반투명 핀 알파 누락. | 100%+150% 혼합 DPI F1 캡처 / macOS 창 캡처 폴백 / 전체 반투명 클립보드 핀 복사·저장 | 픽셀 생성 시점(F1 프레임 교차, macOS 창 실제/논리 비율 및 폴백 화면 배율, 클립보드 핀 `scale_known=false`)에 배율 확정. `TauriClipboard`/`TauriFiles` 모두 `has_any_transparency` 보존 오버라이드. | 통합 테스트: 혼합 DPI·미상 클립보드 핀 `native` 유지, 전 픽셀 `alpha=128` 핀 파일 저장·클립보드 복사 알파 보존 |
| **B-07** | [capture.rs:2352-2357](../../../crates/ink-app/src/capture.rs#L2352-L2357), [2486-2510](../../../crates/ink-app/src/capture.rs#L2486-L2510), [CaptureOverlay.svelte:940-965](../../../packages/ink-ui/src/lib/screens/CaptureOverlay.svelte#L940-L965) | F1 `[저장 ▾]` 확정 시 `PendingCommit`에 옵션이 없으면 기본값으로 덮임. 또한 `flushAnnotText`+입력 배리어를 건너뛰거나, `items == 0`이라 `commit_plain`으로 되돌아갈 때 옵션이 유실될 수 있음. | F1 텍스트/펜 편집 중 바로 `[저장 ▾]` `JPG 가볍게` 클릭, 또는 주석 취소 후 `items == 0` 상태 저장 | 툴바 `[저장 ▾]` 저장은 기존 `flushAnnotText`+배리어를 동일하게 통과하고, `PendingCommit.save_opts` 및 `commit_plain` 분기 양쪽에 `Option<SaveImageOpts>` 보존. | `ink-platform-fake` + 오버레이 테스트: 주석 `N>0` & `N=0` 회귀 모두 `SaveWith(Jpg, Compact)` 정상 반영 |
| **B-08** | [lib.rs:3343](../../../crates/tauri-plugin-screen-ink/src/lib.rs#L3343), [3468](../../../crates/tauri-plugin-screen-ink/src/lib.rs#L3468), [3767](../../../crates/tauri-plugin-screen-ink/src/lib.rs#L3767), [capture.rs:1259](../../../crates/ink-app/src/capture.rs#L1259), [CaptureToastHost.svelte:128](../../../packages/ink-ui/src/lib/screens/CaptureToastHost.svelte#L128) | ① 전 경로 동기 인코딩 시 UI 프리즈. ② 토스트 `dismiss` 애니메이션 중 저장 완료가 도착하면 `acceptToast`가 닫기 타이머를 취소해 **닫힌 카드 부활**. ③ ID 없는 `hidden`/`pause`가 새 카드를 지움. ④ 연속 클릭 시 중복 파일 생성 및 늦은 핀 저장의 `cap.last` 오염. | 저장 직후 100ms 내 X 닫기 클릭 / 더블클릭 / 저장 중 새 F2·핀 저장 | Phase 1부터 전 저장 경로 `spawn_blocking` 분리 + UI 클릭 coalesce(진행 중 중복 투입 차단) + `dismiss` 시작 즉시 UI `card_id` 무효화 + `hidden(card_id)`/`pause(card_id)`·활성 카드 세대 검사(단, 파일 기록과 `saved_bytes` 갱신은 카드 표시 여부와 독립 커밋). | 경합 테스트(`SIM-6`, `SIM-10`): 닫기 중 저장 완료 시 카드 미부활+파일 정상 저장, 연속 클릭 시 파일 1개만 생성 |
| **B-09** | [adapters.rs:242-254](../../../crates/tauri-plugin-screen-ink/src/adapters.rs#L242-L254) | ① Save As에서 `photo.jpg` 입력 시 내용은 PNG로 써져 파일 깨짐. ② `my.report.v2` 입력 시 확장자 미부착(`set_extension`은 `.v2` 삭제). ③ `fs::write` 직접 덮어쓰기로 실패 시 기존 파일 손상. | Save As에서 `회의.2026.12` 또는 `.jpg` 입력 | 이미지 확장자(`png`/`jpg`/`jpeg`/`webp`)만 포맷으로 채택, 그 외엔 `format!("{path}.{ext}")` 문자열 부착. **같은 폴더 임시 파일 기록 후 원자적 교체**, 인코딩 실패/폴백 시 사용자 확인 경로와 포맷 불일치 쓰기 금지. | `adapters.rs` 테스트: `a.jpg` → JPEG, `my.report.v2` → `my.report.v2.png`, 실패 시 기존 파일 무손상 |
| **B-16** | [Cargo.toml:18](../../../Cargo.toml#L18), [release-verify.mjs:119](../../../scripts/release-verify.mjs#L119), [PRD.md:204](../../PRD.md#L204) | ① `Cargo.toml`은 `rust-version = "1.80"`인데 `jpeg-encoder 0.7.1`은 Rust 1.87 요구. ② `jpeg-encoder` `IJG` 조건 고지 누락 위험. ③ `webp 0.3.1` 기본 `img` 기능은 `image` 크레이트 전체를 끌어옴. ④ `--check-store-pe`는 PE 경로 인수가 필요하며 업데이터 문자열 3종만 검사해 `R-NET-2` 전체를 대신할 수 없음. | 1.80 툴체인 빌드 실패 / Store PE 네트워크 검사 착각 | `jpeg-encoder`는 Rust 1.80 호환(`0.6.x`) 검증·고정(또는 MSRV 정책 합의), `webp`는 `default-features = false` 적용, `About`에 `IJG`+`BSD-3-Clause` 고지 수록. **`R-NET-2`(의존성·CSP·PE import 감사)를 `--check-store-pe <path>`와 별도 독립 관문으로 실행**. | `cargo +1.80 check` (또는 CI MSRV 검증), `cargo tree -e normal`에 `reqwest`/`image` 미존재 확인 |

### 7-3. 중간 · 소형 버그 (`Medium` · `Minor`)

| ID | 대상 파일·위치 | 원인 | 수정·방어 설계 |
|---|---|---|---|
| **B-10** | [adapters.rs](../../../crates/tauri-plugin-screen-ink/src/adapters.rs) | JPEG(`65,535 px`)·WebP(`16,383 px`) 상한 초과 또는 `0×0`에서 인코더 에러 가능. | `0×0`은 `Err("empty image")` 반환. 상한 초과 시 자동 저장 경로는 PNG 안전 폴백+경고 로그, **Save As(명시 확장자 경로)는 사용자 확인 확장자 없이 묵시적 다른 포맷 덮어쓰기 금지**(명시 오류 안내). |
| **B-11** | [draw.rs:165](../../../crates/ink-app/src/draw.rs#L165), [1101-1120](../../../crates/ink-app/src/draw.rs#L1101-L1120), [lib.rs:2090-2118](../../../crates/tauri-plugin-screen-ink/src/lib.rs#L2090-L2118) | `DrawSaveTarget`이 `folder`/`stem`만 담아 판서 저장이 PNG로 고정될 위험. 비동기 `run_export_blocking`과 동기/테스트 `finish_draw_export` 양쪽 동작 불일치 가능. | `DrawSaveTarget`에 `opts: SaveImageOpts` 및 `scale` 메타를 스냅숏하고 `run_export_blocking`·`finish_draw_export` 모두 동일 저장 포트 사용. |
| **B-12** | [macos/recorder.rs:451-580](../../../crates/ink-platform-macos/src/recorder.rs#L451-L580), [record.rs:231-267](../../../crates/ink-app/src/record.rs#L231-L267) | 세로 창(`1080×1920`)을 단순히 `1920×1080` 상자에 맞추면 `607×1080` **홀수 폭**·극심한 축소가 생기고, 각 축 개별 `max(16)` 클램프 시 세로/초광폭 종횡비가 찌그러짐. | `fit_max_resolution(w, h, cap)`에서 세로 입력(`h > w`)은 경계 상자를 회전(`1080×1920`/`720×1280`)하고 `& !1` 짝수 정렬 적용. 짝수 정렬 후 `< 16px` 극소 입력은 개별 축 클램프 대신 **비율 유지 패딩 또는 명시 오류** 처리. 인수 조건에 `<540×960`, 세로/21:9, 비영(0) 원점 영역, 창 크기 변경 포함. |
| **B-13** | [Cargo.toml:46-52](../../../Cargo.toml#L46-L52) | `png`·`fdeflate`만 dev `opt-level = 3`이 적용돼 `flate2`·`miniz_oxide`·`jpeg-encoder`가 개발 빌드에서 극도로 느림. | `[profile.dev.package.*]`에 `flate2`, `miniz_oxide`, `crc32fast`, `jpeg-encoder` `opt-level = 3` 추가. |
| **B-14** | [naming.rs:154-185](../../../crates/ink-domain/src/naming.rs#L154-L185), [adapters.rs:198-230](../../../crates/tauri-plugin-screen-ink/src/adapters.rs#L198-L230) | `fit_path`가 UTF-16 대신 `chars()`를 세고 `" (99)"`만 예약하지만 실제 쓰기는 `" (9999)"`까지 시도하며, 긴 폴더에서도 줄기 8자를 강제해 Windows `MAX_PATH`(260 UTF-16, NUL 포함) 초과 가능. | `dateSubfolder` 결합은 `resolve_save_dir`로 기본/폴백 폴더 일관 처리. `fit_path`가 **UTF-16 코드 유닛** 기준으로 `폴더 + 날짜 + / + stem + " (9999)." + ext + NUL <= 260`을 계산하고, 남은 줄기가 1자 미만이면 사진 폴더 폴백 또는 명시 오류 반환. |

---

## 8. 사소한 디테일 마감 (Micro-Polish) 체크리스트 16항목

1. **전역 저장 파일 중복/확장자 일관성**: `write_unique_checked(dir, stem, ext, bytes)`로 확장자 일반화(`a.jpg`, `a (2).jpg`), `naming::fit_path`에 실제 확장자 길이와 UTF-16 예산 전달.
2. **투명 알파 정확 판정(저장+복사)**: `adapters.rs`의 `encode_png_with`와 `TauriClipboard::set_image_preserving_alpha` 모두 `has_mixed_alpha` 대신 `has_any_transparency` (`px[3] < 255`) 적용.
3. **단일 `1×` 모니터·미상 핀 무손실 패스스루**: `output.scaleMode == "logical1x"`여도 `scale_known == false || spans_mixed_dpi || source_scale <= 1.01`이면 리샘플링 생략(CPU·메모리 0).
4. **F2 둥근 모서리 + `logical1x` + `JPG` 파이프라인 순서 고정**: 반드시 **`downscale_premul` → `flatten_alpha_white` → `JPEG encode`** 순서를 지킨다.
5. **토스트 인플레이스 뷰 포커스 & 키보드 접근성**: 옵션 뷰 열림 시 임시 `set_focusable(true)` + 웹뷰 포커스, `Tab` 순환·`Enter` 저장·`Esc` 옵션 뷰 복귀(`e.stopPropagation()`), 닫을 때 `set_focusable(false)` 복귀.
6. **토스트 타이머 & 카드 세대 동기화**: `captureToast.pause(card_id)` / `hidden(card_id)`로 세대 불일치 차단, 옵션 닫기 후 최소 `1,500ms` 여운 보장(`computeResumeMs`).
7. **토스트 실측 용량 포맷**: `recording::size_label(bytes)` 재사용 (`384 B`, `184.2 KB`, `2.4 MB`), 파일명 부분만 `text-overflow: ellipsis` 적용.
8. **다국어(한/영) 폭 검증**: 토스트 우측 열(`234px`)에서 영어 `[Save file ▾]` + `[Save as…]` + `[✎]`가 넘치지 않게 `captureToast.test.js`로 자동 검증.
9. **접근성 테마 대응**: `forced-colors: active`, `prefers-reduced-motion: reduce`, `prefers-reduced-transparency: reduce`에서 옵션 칩·팝오버 선택 테두리 명확히 구분.
10. **설정창 `Ctrl+Z` 되돌리기**: 신규 6개 설정 키 모두 `InkService::update_setting`의 `Undo::Setting` 스택 연계.
11. **설정 내보내기/가져오기 diff (`settingsMeta.js`)**: `SETTING_LABEL_KEYS`, `VALUE_KEY_MAPS`, `formatSettingValue`에 6개 키의 한/영 라벨·값 변환 등록.
12. **설정 검색 (`settingsSearch.js`)**: `"화질"`, `"PNG"`, `"JPG"`, `"WebP"`, `"용량"`, `"압축"`, `"해상도"`, `"1080p"`, `"날짜 폴더"`, `"Retina"`, `"quality"`, `"format"` 키워드 등록.
13. **파일명 미리보기 (`template.js`)**: `CapturePage`가 현재 `output.format` 확장자를 `renderFilenamePreview(draftTemplate, { ext })`에 넘겨 실시간 반영.
14. **핀 컨텍스트·웹뷰 양쪽 저장 일관성**: `pin_save`는 웹뷰 `pin_action`과 트레이 메뉴 양쪽 모두 동일 비동기 파이프라인을 타고, 알파 핀(`has_alpha`)의 `JPG` 저장 시 흰 바탕 합성 적용, 늦은 핀 저장의 `cap.last` 오염 차단.
15. **트레이/로그 진단 (`R-LOG-1`)**: 인코딩 실패·폴백 로그에 파일 경로·파일명을 절대 남기지 않고 에러 종류·해상도·포맷·소요 ms만 기록.
16. **Store PE · 네트워크 · 라이선스 고지**: `scripts/release-verify.mjs --check-store-pe <exe>`와 별도 `R-NET-2` 의존성/CSP/PE import 검증 통과, `About` 화면에 `jpeg-encoder` (`MIT/Apache-2.0` + `IJG`) 및 Phase 4 `libwebp` (`BSD-3-Clause`) 고지 추가.

---

## 9. 자체 엔드투엔드 시뮬레이션 (`SIM-1` ~ `SIM-10`)

| 시나리오 | 입력 · 조건 | 내부 실행 흐름 & 검증 포인트 | 기대 결과 |
|---|---|---|---|
| **SIM-1**<br>F1 캡처 → 복사 후 JPG 일회성 저장 | `output.format=png`, F1 `Enter`(복사) → 토스트 `[PNG ▾]` → `JPG · 보통` → `[저장]` | ① 복사: 원본 무손실 클립보드. ② 옵션 열림: `set_focusable(true)` + `pause(card_id)`. ③ 워커: `R_4_4_4` Q85 JPEG 저장, `card_id` 일치 확인 후 `morphed=true` + `savedBytes`. ④ 기본 설정 `"png"` 불변. | 클립보드=원본 무손실, 파일=선명한 JPG(4:4:4), 다음 캡처=PNG |
| **SIM-2**<br>F2 둥근 창 + Retina 2× + `logical1x` + JPG | macOS 2× Retina(또는 Windows 200% 4K), `format=jpg`, `scaleMode=logical1x`, F2 활성 창 | ① 픽셀 생성 시 실제 `source_scale=2.0` 기록. ② `downscale_premul` 1/2 축소. ③ `flatten_alpha_white` 귀 `#FFFFFF` 합성. ④ `4:4:4` JPEG 인코딩. | 1× 해상도, 검은 테두리 0, 모서리 바깥 순백(`#FFFFFF`) |
| **SIM-3**<br>혼합 DPI(100%+150%) 횡단 F1 캡처 + `logical1x` | 두 모니터 경계에 걸친 선택, `scaleMode=logical1x` | `spans_mixed_dpi == true` 감지 → `scaleMode` 축소 생략하고 물리 px 원본 크기 저장(`B-06`). | 두 모니터 어느 쪽도 흐려지거나 잘리지 않음 |
| **SIM-4**<br>F1 주석(모자이크+펜) + 툴바 `[저장 ▾]` `JPG 가볍게` | 텍스트 입력 중/펜 2개 그린 상태에서 툴바 `[저장 ▾]` → `JPG · 가볍게` | `flushAnnotText` + 배리어 통과 → `PendingCommit`에 옵션 보존(`items==0`이면 `commit_plain` 전달) → `R_4_2_0` Q75 JPG 비동기 저장(`B-07`). | 주석 포함 `JPG` 생성, 입력 유실 0, UI 프리즈 0 |
| **SIM-5**<br>`[다른 위치…]` Save As 점 포함 파일명 & 확장자 변경 | 기본 `output.format=png`, Save As에 `수업.1차.jpg` 또는 `수업.1차` 입력 | ① `수업.1차.jpg` → `.jpg` 감지 JPEG 인코딩. ② `수업.1차` → `.png` 문자열 추가 후 PNG 인코딩. 임시 파일→원자적 교체(`B-09`). | 내용·확장자 100% 일치, `.1차` 손실 0 |
| **SIM-6**<br>비동기 저장 중 연속 F2 캡처 경합 | 4K PNG `Balanced` 저장 워커 실행 중 50ms 시점에 새 F2 캡처 B 실행 | 1차 티켓 `capture_id=1`, F2 B가 `capture_id=2` 토스트 표시. 1차 완료 도착 시 `active_card_id != 1`이므로 토스트 덮어쓰기 없이 파일만 완료(`B-08`). | 1차 파일 정상 저장 + 2차 토스트 카드 무손상 |
| **SIM-7**<br>F3 4K·세로 녹화 (`maxResolution=1080p`, `quality=compact`) | Windows 3840×2160 가로 및 1080×1920 세로 창 | ① 가로→`1920×1080`, 세로→회전 상자 `1080×1920` 짝수 정렬(`B-12`). ② `WinRecorder` GPU `Scaler::blt`/축소 폴백으로 전체 축소(`B-01`). ③ 확정 크기로 비트레이트·용량 경고 일치. | 좌상단 크롭 0, 세로 비율 왜곡 0 |
| **SIM-8**<br>날짜 폴더 + UTF-16 260자 초과 + 읽기 전용 폴백 | `dateSubfolder=true`, 한글/이모지 긴 폴더(UTF-16 225단위) 또는 권한 오류 | ① `fit_path`가 날짜+` (9999).webp`+NUL 포함 UTF-16 260자 내로 절단(`B-14`). ② 권한/예산 부족 시 `pictures_dir/YYYY-MM-DD` 안전 폴백. | 경로 초과 오류 0, 데이터 유실 0 |
| **SIM-9**<br>Save As 창 열린 상태에서 새 F2 캡처 발생 (`B-15`) | 캡처 A에서 `[다른 위치…]` 클릭 후 대화상자 열린 동안 F2 캡처 B 발생 → A 경로 확정 | 대화상자 전 발급한 `SaveAsTicket(capture_id=A, Arc<bgra_A>)`로 저장 수행, 최신 `cap.last`(B)는 건드리지 않음. | A 이름으로 A 이미지 정확히 저장 |
| **SIM-10**<br>토스트 닫기(`dismiss`) 애니메이션 중 저장 완료 + 연속 클릭 (`B-08`) | `[파일로 저장]` 연속 2클릭 후 50ms 뒤 `X` 닫기 클릭 → 150ms 뒤 저장 완료 | ① 2번째 클릭은 coalesce로 무시(파일 1개만 생성). ② 닫기 시작 즉시 UI `card_id` 무효화. ③ 저장 완료 도착 시 파일·메타만 반영하고 닫힌 카드는 부활시키지 않음. | 중복 파일 0, 닫힌 토스트 부활 0, 파일 정상 기록 |

---

## 10. 검수 이력 및 최종 인수 관문

### 10-1. 교차 검수 이력
- **Claude 검수 상태**: `agent-bridge` 확인(`20261130T152516-f327bb`) 기준 등록된 Claude 계정 3개(`max`, `pro`, `dhrcjswh29`) 모두 `12. 2. 19:00`까지 사용 한도에 도달해 호출 불가.
- **Codex 독립 교차 검수 완료 (`20261130T154456-550739` / 답장 `20261130T155009-d47be4`, cwd `/Users/bodyking/Desktop/Architecture/screen-ink`)**:
  - Codex가 코드베이스·`settings-renewal-proposal.md`·`rfd`·`release-verify.mjs` 대조 후 P0 3건·P1 6건(총 9건)을 지적했고, 본 v1.2에서 전수 코드 대조 후 아래 사항을 반영 완료:
    1. `[P0]` Save As 티켓 스냅숏 누락 레이스 추가 (`B-15`, `SIM-9`).
    2. `[P0]` 토스트 닫기(`dismiss`/`hidden`)·모핑·연속 클릭 coalesce 레이스 보강 (`B-08`, `SIM-10`).
    3. `[P0]` 비동기 저장 워커 및 전 7+ 진입점(`F1`, `F2`, 핀 웹뷰+메뉴, `Save As`, `run_export_blocking`+`finish_draw_export`)을 **Phase 1**로 전진 배치하고 `record.*` UI는 Phase 3에 동기화 노출.
    4. `[P1]` `source_scale`의 픽셀 생성 시점 확정(F1·macOS `window_shot`·클립보드 핀 `scale_known=false`) 및 `TauriClipboard::set_image_preserving_alpha` 오버라이드 추가 (`B-06`).
    5. `[P1]` Windows `Scaler` 폴백 크롭 차단(`B-01`), 세로 영상 회전 상자·`<16px` 왜곡 방지·인수 조건 확장(`B-12`).
    6. `[P1]` UTF-16 + ` (9999)` + NUL 경로 예산(`B-14`) 및 Save As 임시 파일 원자적 교체·경로/포맷 일관성(`B-09`, `B-10`).
    7. `[P1]` `PendingCommit`(`capture.rs:2352`)·`DrawSaveTarget`(`draw.rs:165`)·Save As 필터(`lib.rs:3228`) 라인 정정, `flushAnnotText`+배리어+`commit_plain` 경로 포함(`B-07`), Phase 0·2 누락 파일(`Windows/MacRecorder`, `ink-client`, `Preview.svelte`, `SettingsWindow.svelte`, `about.*.json`, `i18n-build.mjs`, `capabilities/default.json`) 보완.
    8. `[P1]` 토스트 `.focusable(false)` 포커스 토글 설계(`4-3`, `8-#5`), PNG 안내 문구 개선(`D2`), 미실측 `20~35%` 수치 합격 기준 제외(`D1`), 편의 옵션 #5("기본값 승격") P1 후순위 조정(`5-1`).
    9. `[P1]` `Cargo.toml` MSRV 1.80 vs `jpeg-encoder 0.7.1`(Rust 1.87) 충돌·`IJG` 고지·`webp` `default-features = false`·`--check-store-pe` 한계 및 `R-NET-2` 독립 관문 신설 (`B-16`), 깨진 `rfd` 상대 링크 제거.

### 10-2. 구현 후 최종 인수 관문
1. `cargo test --workspace` — 도메인·어댑터·페이크 통합·회귀 테스트(`B-01`~`B-16`) 100% 통과
2. `npm run i18n:check && npm test && npm run check && npm run build` — 프론트엔드/다국어 0오류
3. `scripts/release-verify.mjs --check-store-pe <exe>` + `R-NET-2` 독립 감사(MSRV, `Cargo.lock` 비네트워크·비`image` 크레이트, CSP, PE imports, `About` 라이선스 고지)
4. Windows 11 (혼합 DPI + WGC) & macOS Sequoia (Retina 2× + SCK) 실기 QA 10대 시나리오(`SIM-1`~`SIM-10`) 통과
