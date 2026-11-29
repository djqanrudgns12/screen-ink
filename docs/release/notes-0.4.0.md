# 슉쇽(ShookShok) 0.4.0 릴리스 노트

- **작성 기준**: `v0.3.2` (`7883f13`) → `origin/feat/foundation` (`0c69d28`, 2026-11-29)
- **상태**: **0.4.0 확정** — 실측·고침 결과와 Windows 마지막 실기(W36·W38) 결과를 모두 반영했다. 남은 것은 게시 승인과 사람 몫([human-checklist.md](../plans/2026-11-28/human-checklist.md))뿐이다.
- **관련 문서**: [runbook-0.4.0.md](runbook-0.4.0.md) · [checklist-2.md](checklist-2.md) · [human-checklist.md](../plans/2026-11-28/human-checklist.md)

---

## 1. 자동 업데이트 섬 세 줄 (`scripts/release-mac.sh` 인자용, 각 40자 안팎)

`crates/ink-platform-macos/src/updater.rs`의 `Feed.notes`는 `scripts/release-mac.sh` 인자 최대 3개를 `latest-mac.json`에 담아, 사용자 화면 위 업데이트 알림 섬에 그대로 보여 준다. 0.4.0에서 사용자가 가장 바로 체감하는 세 가지로 확정했다.

| 순서 | 상태 | 문구 | 글자 수(공백 포함) |
|---|---|---|---:|
| **노트 1** | 확정 | `F1 스마트 캡처가 고배율·카드·캔버스 영역을 더 정확히 잡아요` | 35자 |
| **노트 2** | 확정 | `4K 그리기 복사·저장이 멈칫 없이 끝나고 바로 닫아도 남아요` | 34자 |
| **노트 3** | 확정 | `F1 확대경에서 C 키로 커서 아래 원본 색을 바로 복사해요` | 33자 |

실행 예시:

```sh
APPLE_SIGNING_IDENTITY="Shookshok Self Sign" sh scripts/release-mac.sh \
  "F1 스마트 캡처가 고배율·카드·캔버스 영역을 더 정확히 잡아요" \
  "4K 그리기 복사·저장이 멈칫 없이 끝나고 바로 닫아도 남아요" \
  "F1 확대경에서 C 키로 커서 아래 원본 색을 바로 복사해요"
```

---

## 2. 릴리스 노트 (한국어 · GitHub Releases용)

### 바뀐 점 (v0.3.2 → 0.4.0)

#### 확정된 개선 (v0.3.2 이후 반영·확인)
- **F1 스마트 캡처 영역 인식 정확도 향상**: 200% 고배율 화면, 카드·폼처럼 테두리가 겹친 영역, 대비가 옅은 캔버스 눈금에서 안쪽 조각에 걸리지 않고 바깥 영역을 한 번에 잡도록 인식 규칙을 다듬었습니다.
  - 처음 보는 새 화면 2차 100점에서 첫 강조(Top-1) **85.0%(85/100)** · 휠 두 칸 안(Top-3) **92.0%(92/100)** · 평균 경계 오차 **0.28 px**로 80% 목표를 통과했습니다(1차 96점은 고침 전 78.1% → 고침 뒤 92.7%).
  - 기존 시험 장면 287점 재생에서도 첫 강조 **94.8%(272/287)** · 휠 두 칸 안 **95.1%(273/287)**로 높아졌고(기존 적중 손실 0점, 영상 단독 96.9%, 합성 16/16), 새 장면 1·2차 Top-1 80% 검사를 자동 테스트(CI)에 고정했습니다.
  - Windows에서 Snipaste 2.11.3과 같은 370점을 나란히 비교한 결과 슉쇽 첫 강조 **94.3%(349/370)** 대 Snipaste **58.1%(215/370)**를 기록했고, Snipaste가 놓친 155점 가운데 **90.3%(140/155)**를 슉쇽이 첫 강조로 맞혔습니다.
- **4K 그리기(판서) 복사·저장 멈춤 제거 및 안정화**: 4K 화면에서 `Ctrl+C`/`⌘C`와 `Ctrl+S`/`⌘S`의 무거운 그림 변환·저장을 뒤쪽 작업으로 옮겼습니다.
  - Windows 4K 재측정(각 10회)에서 복사 중 화면 멈춤이 최대 104.59 ms(100 ms 초과 4회)에서 **최대 50.17 ms**(저장 **45.05 ms**, 100 ms 초과·시간 초과 각 0회)로 크게 줄었고, 복사·저장 직후 `Esc`로 바로 그리기를 닫아도 클립보드와 파일이 끝까지 안전하게 남습니다.
  - 1초 안에 `Ctrl+S`/`⌘S`를 연속으로 두 번 눌러도 파일 이름 충돌로 저장이 실패하거나 사진 폴더로 빗나가지 않고, 같은 폴더에 번호를 붙여 두 장 모두 저장되도록 고쳤습니다(맥 4K 실기 확인).
  - 맥에서 4K 그리기를 여러 번 복사할 때 임시 메모리가 쌓이던 문제, 빈 그림으로 기존 클립보드를 비우던 문제, 내보내기 실패 시 알림이 빠지거나 클립보드·알림 반영이 어긋나던 경로도 함께 바로잡았습니다.
- **F1 확대경 `C` 키 원본 색 복사 및 확정 범위 조작 다듬기**:
  - 영역 찍기(`F1`) 확대경이 켜진 상태에서 `C` 키를 누르면 어두워진 화면이 아니라 커서 아래 **원본 화면의 색 값**(예: `#FFFFFF`)을 클립보드에 바로 복사합니다(맥 실기 확인 완료).
  - 범위를 확정한 뒤 펜·형광펜·스포이드를 골랐을 때 이동·크기 조절 커서가 그대로 남던 문제와, 화면 오른쪽·아래쪽 끝에 붙은 범위를 끝까지 줄일 때 화면 바깥 1 px 검은 띠가 생기던 문제, 손잡이를 놓은 마지막 위치가 반영되지 않던 문제를 고쳤습니다.
- **트레이 메뉴 `Esc` 닫기 뒤 빈 창 및 한글 입력 키 이동 고침**:
  - 트레이 메뉴를 `Esc`로 닫았다가 다시 열면 빈 투명 창만 뜨던 문제를 고쳐 메뉴와 키보드 초점이 정상 유지되도록 했습니다.
  - 한글 입력기가 켜진 채 트레이 메뉴를 열어도 자음·영문 물리 키로 첫 글자 이동(`T` → `ㅅ` 등)과 한글 조합 중 `Enter` 실행·`Esc` 닫기·방향키 이동이 끊기지 않게 다듬었습니다(단위 시험 통과).
- **맥 창 녹화 꺾쇠 추적 안정화 및 장시간 대기·배포 파이프라인 정비**:
  - 맥에서 창 녹화 중 대상 창을 빠르게 옮기거나 닫을 때 빨간 녹화 꺾쇠가 옛 위치로 되돌아가지 않도록 최신 위치만 묶어 반영하게 고쳤습니다.
  - Windows 60분 무입력 대기 뒤 대기 메모리 약 **238.57 MiB**, 첫 캡처 진입 4K **120 ms** · FHD **69 ms**(반복 p95 4K **79 ms** · FHD **78 ms**), 검은 화면 **0회**를 확인했습니다.
  - Windows 시나리오 카드 1차 점검에서 6개(휠 범위 이동, 탐색기 창·요소 전환, PowerPoint 쇼 위 단축키, 가려진 창 F2 캡처, 정지 확대·판서·복원, 영상 실시간 확대)를 통과했고, 릴리스 자동 빌드 CI(Windows MSIX 2종 + 맥 애드혹 DMG/ZIP)를 정상화했으며 Microsoft Store 등록 설명·개인정보 처리방침·로고 자산과 SignPath Foundation 신청·서명 정책 초안을 마련했습니다.

#### 섬·확대·녹화 겉모습 마무리(맥·Windows 실측 뒤 고침)
- **화면 위 섬 자리**: 섬 본체가 화면(맥은 메뉴 막대) 위 14 논리 px에 오고, 녹화 섬 높이가 규격(38 논리 px 이상)에 맞습니다. 섬 그림자가 잘리지 않고, 범위를 고를 때 아래 안내와 겹치지 않습니다.
- **복사 결과 섬 한 줄**: 붙여 넣기 안내(`Ctrl+V`·`⌘V`)가 다음 줄로 넘어가지 않습니다.
- **판서·확대 섬**: 커서를 피해 비켜 간 뒤 제자리로 돌아오고, 모드 중에 8초 뒤 사라지던 것을 고쳤습니다. 맥에서 비켜 가는 범위가 실제 섬 위치와 맞습니다.
- **확대 후광**: 커서 중심과 1 물리 px 안으로 맞습니다(맥·Windows).
- **창 녹화**: 4K 화면에서 고른 창이 범위 녹화로 바뀌던 것을 고쳐, 창을 옮기거나 크기를 바꿔도 따라갑니다.
- **작은 녹화 파일 크기**: 1 MB 아래는 KB로 보입니다.
- **트레이 아이콘**: 맥 밝은 메뉴 막대에서 꺼짐·녹화 표시가 배경에 묻히던 것을 고치고(모양에 따라 다시 그림), 작은 크기에서 평상 아이콘 테두리를 더 또렷하게 했습니다.
- **섬 둘레 클릭 통과**: 섬 본체 밖 투명한 자리는 아래 창이 클릭을 받고, 판서·캡처·확대 중에는 섬 자리에서도 획을 긋거나 범위를 끌 수 있습니다.
- **붙여 넣기**: PowerPoint·한글에 붙인 그림이 원본과 크기·색이 같습니다(Windows 실측).

#### Windows 마지막 실기 확인(W36·W38, 2026-11-29)
- **트레이 메뉴**: 한국어 `T`·영어 `S`로 설정 열기 3/3, `↓`·`Enter` 3/3, `Esc`로 닫은 뒤 다시 열기 5/5. 다시 열면 지난 항목 초점이 남아 `↓`가 "끝내기"로 가던 것을 고쳐(14a4222) 설정 뒤·`Esc` 뒤 다시 열기 각 3/3에서 첫 항목으로 이동. 실제 한글 조합 입력은 시험 PC 입력기가 영문으로 남아 사람 확인으로 남김.
- **F1·검토 고침·시나리오**: 확대경 `C` 색 복사 4K·FHD 각 5/5(HEX·RGB가 확대경 값과 같고, 키를 바꾸면 새 키만 동작), 1초 안 두 번 저장 → 같은 폴더에 2장, 펜 커서 전환, 화면 끝 1 px 범위 정상, 두 모니터 경계 끌기 이음매 0 px, FHD 반복·창 고정 통과. 4K 첫 강조 100회 p95 27.8 ms·FHD 24.3 ms, 오버레이 준비 p95 69·67 ms.
- **스토어·설치**: 한·영 스토어 스크린숏 12장(1920×1080, 개인정보 0), NSIS 현재 사용자 설치·실행·제거(UAC 없음, 남은 파일 0)와 포터블 ZIP(설정이 실행 파일 옆) 통과.

### 설치 및 업데이트 안내

- **macOS (Apple Silicon)**
  - 기존 `0.3.2` 사용자: 앱을 켜 둔 뒤 자동 업데이트 알림 섬에서 **`[지금 업데이트]`**를 누르면 화면 기록·손쉬운 사용 권한을 유지한 채 `0.4.0`으로 올라갑니다. (설정 › 일반 › `[지금 확인]`으로도 바로 받을 수 있습니다.)
  - 처음 설치하는 사용자: `Shookshok_0.4.0_aarch64.dmg`를 열어 응용 프로그램 폴더로 옮긴 뒤, 자체 서명 앱 첫 실행 안내([mac-self-sign.md](../handoff/mac-self-sign.md) §3)에 따라 **시스템 설정 › 개인정보 보호 및 보안 › 그래도 열기**로 한 번 열어 주세요.
- **Windows (x64)**
  - **설치본 (`Shookshok_0.4.0_x64-setup.exe`)**: 관리자 권한 없이 현재 사용자 계정에 바로 설치됩니다.
  - **포터블 (`Shookshok_0.4.0_x64-portable.zip`)**: 압축을 푼 폴더 안 `data\`에만 설정을 저장하므로 학교·공용 PC에서 흔적을 남기지 않고 쓸 수 있습니다.
  - *(안내)* Windows 파일은 아직 코드 서명 전이므로 첫 실행 시 SmartScreen 경고가 뜰 수 있습니다.

---

## 3. Release Notes (English · for GitHub Releases)

### What's Changed (v0.3.2 → 0.4.0)

#### Confirmed Improvements (Landed & Verified Since v0.3.2)
- **More accurate F1 smart-capture recognition**: Improved element boundary detection on 200% DPI screens, nested cards/forms, and low-contrast canvas grids so the first highlight selects the whole target instead of inner fragments.
  - Passed the 2nd unseen 100-point hold-out suite at **85.0% Top-1 (85/100)**, **92.0% Top-3 (92/100)**, and **0.28 px** mean edge error (≥ 80% target; 1st 96-point set improved from 78.1% to 92.7%).
  - Accuracy on the existing 287-point benchmark rose to **94.8% Top-1 (272/287)** and **95.1% Top-3 (273/287)** with 0 regressions (vision-only 96.9%, synthetic 16/16), and both hold-out sets are now guarded at ≥ 80% Top-1 in CI.
  - In a side-by-side Windows comparison against Snipaste 2.11.3 across the same 370 points, ShookShok hit **94.3% Top-1 (349/370)** vs. Snipaste's **58.1% (215/370)**, catching **90.3% (140/155)** of points Snipaste missed.
- **Smooth 4K draw copy/save and safer concurrent saving**: Heavy 4K image conversion, encoding, and file writing for `Ctrl+C`/`⌘C` and `Ctrl+S`/`⌘S` now run in the background.
  - Windows 4K re-measurement (10 runs each) cut peak UI stall from 104.59 ms to **50.17 ms** for copy and **45.05 ms** for save, with 0 stalls over 100 ms and 0 timeouts. Pressing `Esc` right after copying or saving still finishes cleanly.
  - Fixed rapid double-`Ctrl+S`/`⌘S` saves within the same second so both files save safely with numbered names in the chosen folder instead of failing or falling back to Pictures (verified on macOS 4K).
  - Fixed macOS memory accumulation on repeated 4K copies, prevented empty-image failures from clearing the existing clipboard, and unified error/clipboard notification paths.
- **Copy original color with `C` in the F1 magnifier & selection fixes**:
  - Pressing `C` while the F1 magnifier is visible copies the original pixel color under the cursor (e.g., `#FFFFFF`) directly to the clipboard without exiting capture (verified on macOS).
  - Fixed move/resize cursors sticking after picking an annotation tool or eyedropper, prevented 1 px off-screen strips when shrinking a selection against the right/bottom screen edge, and ensured releasing a handle applies the final cursor position.
- **Tray menu `Esc` reopen and Korean IME fixes**:
  - Fixed an issue where closing the tray menu with `Esc` left an empty transparent window on reopen.
  - Fixed Korean IME physical-key initial-consonant jumps (`T` → `ㅅ`) and allowed `Enter`, `Esc`, and arrow keys to work reliably while composing (unit tests passing).
- **macOS window-recording tracking, idle stability, and release pipeline**:
  - Coalesced macOS window-recording frame updates so rapid window moves or closing cannot revert the recording brackets to stale positions.
  - Verified Windows 60-minute idle memory at **238.57 MiB**, first capture ready in **120 ms (4K)** / **69 ms (FHD)** (repeat p95 **79 ms / 78 ms**), and **0 black frames**.
  - Passed 6 Windows scenario cards in the first pass, restored green Release CI for Windows MSIX (Store/direct) and macOS ad-hoc DMG/ZIP, and prepared Microsoft Store listing/privacy/logo assets and SignPath Foundation materials.

#### Island, zoom and recording polish (fixed after Mac/Windows measurements)
- **Top island placement**: island body sits 14 logical px below the screen top (menu bar on Mac); recording island meets the 38 px minimum height; shadows are no longer clipped and the island no longer overlaps the selection hint.
- **One-line copy result**: the paste hint (`Ctrl+V` / `⌘V`) no longer wraps.
- **Draw and zoom islands** return after stepping aside and no longer disappear after 8 seconds; the Mac avoid zone matches the real island.
- **Zoom halo** stays within 1 physical px of the cursor (Mac and Windows).
- **Window recording** on a 4K display now records the chosen window and follows it when moved or resized.
- **Small recordings** show sizes under 1 MB in KB.
- **Tray icon**: Off and recording marks no longer vanish on a light Mac menu bar (redrawn when the appearance changes), and the idle ring is crisper at small sizes.
- **Clicks pass around islands**: the transparent area around an island passes clicks to the window below, and you can draw or drag a capture range under the island during draw, capture and zoom.
- **Paste** into PowerPoint and Hangul keeps exact size and color (measured on Windows).

#### Final Windows Verification (W36·W38, 2026-11-29)
- **Tray menu**: Korean `T` / English `S` open Settings 3/3, `↓`·`Enter` 3/3, reopen after `Esc` 5/5; stale focus on reopen fixed (14a4222), first item reached 3/3 after Settings and after `Esc`. Real Korean IME composition left for a human check.
- **F1, review fixes, scenarios**: loupe `C` color copy 5/5 on 4K and FHD (HEX/RGB match, remapped key honored), two saves within a second → two files, pen cursor, 1 px edge clamp, cross-monitor drag 0 px seam, FHD repeat and pin pass. First highlight p95 27.8 ms (4K) / 24.3 ms (FHD) over 100 runs.
- **Store & install**: 12 store screenshots (1920×1080, no personal data), per-user NSIS install/run/uninstall (no UAC, nothing left) and portable ZIP pass.

### Installation & Updating

- **macOS (Apple Silicon)**: Existing `0.3.2` users can update in-app via the update notification island (`Update now`), preserving Screen Recording and Accessibility permissions. For fresh installs from `Shookshok_0.4.0_aarch64.dmg`, allow the self-signed app once under **System Settings › Privacy & Security › Open Anyway**.
- **Windows (x64)**: Choose `Shookshok_0.4.0_x64-setup.exe` (per-user NSIS installer, no admin rights required) or `Shookshok_0.4.0_x64-portable.zip` (stores settings in a local `data\` folder). Windows binaries are currently unsigned, so SmartScreen may show a warning on first launch.

---

## 4. 알려진 한계 (Known Limitations)

### 한국어
- **앞 창에 가린 둥근 그림의 남은 변 어긋남 (`R2-CAP`)**: 앞 창이 둥근 그림의 오른쪽(1차 5/8점) 또는 왼쪽(2차 6/9점) 일부를 덮고 있을 때 가림 경계선 안쪽을 침범하지는 않지만, 그림의 나머지 변이 정확히 잡히지 않고 바깥 여백이나 뒤 창 전체가 강조되는 한계가 남아 있습니다. 앞 창 경계에 닿는 가짜 후보를 막는 가림 규칙(`R2-CAP-2`)을 깨지 않으면서 바로 고치기 어렵고 브라우저 접근성 좌표 어긋남과도 맞물려 있어 `0.4.0`의 알려진 한계로 둡니다.
- **Snipaste 대조 미실행 13점 (`3f-snipaste`)**: 전체 383점(기존 287점 + 1차 새 장면 96점) 가운데 같은 점 대조는 370점에서 실행했고, 13점(디스플레이 설정 4점, 파워포인트 편집 4점, 엑셀 4점, 시작 메뉴 검색 1점)은 기존 사용자 창 보존 및 노출 확인 제약으로 대조하지 못했습니다(관리자 권한 창 `RB-13`은 사람 승인 필요). 또한 Win32 목록 첫 행 1점은 보이는 목록 폭(약 400 px)보다 긴 행 정답(720 px) 자료 한계로 미적중이 남습니다.
- **macOS 미공증(자체 서명)**: Apple Developer 공증을 받지 않은 자체 서명 앱이므로 처음 설치한 PC에서는 **시스템 설정 › 개인정보 보호 및 보안 › [그래도 열기]**를 한 번 눌러야 합니다([mac-self-sign.md](../handoff/mac-self-sign.md) §3). 업데이트 직후 첫 화면 캡처/녹화 때 macOS가 "화면·오디오 직접 접근" 확인 창을 한 번 더 띄우면 **[허용]**을 선택해 주세요.
- **사람 몫 대기 항목 (SignPath 서명 · 스토어 등록 · 배율/환경 실기)**:
  - **Windows 무서명 배포**: SignPath Foundation 무료 코드 서명 제출(`D11`, 신청서·서명 정책 초안 완료)과 Microsoft Store 개발자 계정 신분증 인증·등록 제출(`D1`·`D5`)이 사람 몫으로 남아 있어 `0.4.0` Windows 설치본·포터블 ZIP은 무서명 상태로 배포됩니다(SmartScreen 경고가 뜰 수 있으며, 학교 PC 정책상 차단 시 포터블 ZIP 사용).
  - **실기·환경 확인 대기**: 125%·150% 디스플레이 배율 전환(`3b-dpi`·S10), 실제 화면 잠금·절전·외부 모니터 분리(`2.6`·`6.3`·`6.5`·S12), 관리자 권한 작업 관리자 캡처·고정 및 UAC 보안 데스크톱(`RB-13`·`6.5.1`·S11·S13), 순수 표준 계정(S15), 한글/PowerPoint 실제 붙여 넣기(`3e-paste`·`M6`), 학교 PC 벤치·하루 사용(`7.1`·`4.2`·S14), OS 동작·투명도 줄이기(`7.7` S13), 맥 캡처 제외 창(섬·확대 후광·녹화 꺾쇠)·전체 화면 Claude 앱 눈 확인은 [human-checklist.md](../plans/2026-11-28/human-checklist.md)에서 별도 진행합니다.

### English
- **Remaining edges on partially occluded rounded images (`R2-CAP`)**: When a front window covers the right side (1st hold-out 5/8) or left side (2nd hold-out 6/9) of a rounded image, highlights respect the occlusion line without bleeding onto the front window, but the remaining edges of the image can miss and fall back to outer padding or the full rear window. Fixing this without breaking the occlusion-edge contract (`R2-CAP-2`) is deferred as a known limitation in `0.4.0`.
- **13 unmeasured points in the Snipaste comparison (`3f-snipaste`)**: Out of 383 total points (287 baseline + 96 1st hold-out), 370 were compared head-to-head and 13 could not be run without disturbing existing user windows or exposing live desktop content (Display Settings 4, PowerPoint Edit 4, Excel 4, Start Menu Search 1; elevated Task Manager `RB-13` requires manual approval). One Win32 list-row point also remains missed because the recorded row width (720 px) exceeds the visible viewport (~400 px).
- **macOS self-signed (not notarized)**: On first install, approve the app once in **System Settings › Privacy & Security › Open Anyway**. After an in-place update, macOS may prompt once to confirm direct screen/audio capture access on the first capture.
- **Manual steps and environment checks remaining (SignPath · Store · DPI/real-world)**:
  - **Unsigned Windows binaries**: SignPath Foundation submission (`D11`, application and policy drafts ready) and Microsoft Store developer ID verification/submission (`D1`·`D5`) remain manual steps, so Windows `0.4.0` artifacts ship unsigned and may trigger SmartScreen warnings.
  - **Manual environment checks**: 125%/150% DPI scaling (`3b-dpi`·S10), real lock/sleep/monitor-unplug events (S12), elevated windows & UAC secure desktop (`RB-13`·S11·S13), pure standard user account (S15), HWP/PowerPoint paste checks (`3e-paste`·`M6`), school PC benchmarks & full-day network use (`7.1`·`4.2`·S14), OS reduced-motion/transparency checks (S13), and visual inspection of capture-excluded macOS overlays and fullscreen Claude are tracked in [human-checklist.md](../plans/2026-11-28/human-checklist.md).

---

## 5. 참고: `v0.3.2..0c69d28` 커밋 근거

| 커밋 | 내용 요약 | 관련 진척 id |
|---|---|---|
| `dc94e64` | `0.3.2` 게시·맥 자동 업데이트 `0.3.1 → 0.3.2` 통과, P2 관문 통과 기록 | `3-REL-032` |
| `2a84be7` · `ffcdd7b` · `e3f14f3` | 트레이 팝오버 한글 입력기 자음 첫 글자 이동(영문 상태 `T`→`ㅅ`)·조합 중 `Enter` 실행 | `R2-UI-TRAY` |
| `00163f2` · `22bb5ce` | Windows 60분 대기(작업 집합 `238.57 MiB`)·대기 뒤 첫 진입(`4K 120 ms`·`FHD 69 ms`, 검은 화면 0/42)·4K 판서 복사 미달 기록 | `2.2` · `R-win-regress` · `4.7` |
| `8915561` · `34dcb82` · `fdd3327` · `c18396f` · `a6dfa3d` | 판서 복사·저장 작업 스레드 분리 + 닫은 뒤 결과 반영 + 맥 실기 및 Windows W31 재측정 통과(복사 최대 `50.17 ms`·저장 `45.05 ms`, F1 p95 `79`·`78 ms`) | `4.7` |
| `b8894bc` · `f8edf42` · `d226216` · `2f3a85e` · `978b460` | 새 장면 1차 96점(78.1%) 수집·진단 및 인식 일반화 고침(G3c): 기존 287점 Top-1 `94.8%`·Top-3 `95.1%`, G3 `96.9%`, 1차 `92.7%` | `3-RECOG` · `3-HOLDOUT` · `3f-docs` · `R2-CAP` |
| `b43a394` · `28396a4` | 새 장면 2차 100점(W32) Top-1 `85.0%`·Top-3 `92.0%`·경계 `0.28 px` 통과 및 CI Top-1 80% 기준선 고정 | `3-HOLDOUT` · `7.3` |
| `4347da1` | Windows Snipaste 2.11.3 같은 370점 대조(슉쇽 `94.3%` 대 Snipaste `58.1%`, 미적중 중 `90.3%` 적중) 및 D1~D22 판정 | `3f-snipaste` |
| `a75f260` · `a584d84` · `7ca9275` | Windows 시나리오 카드 S1~S15 1차 판정(통과 6), S1 정의 확정, 확대경 `C` 원본 색 복사 연결 및 확정 범위 조작 고침(C3·C4·P5) | `7.2` |
| `cb1b247` · `9c9c87c` · `8950a61` · `a2f9309` | Microsoft Store 등록 자료·개인정보 처리방침·로고 자산, 릴리스 CI 초록(`46239975257`), SignPath 신청·서명 정책 초안 | `D4` · `D11` |
| `9f7ee51` · `432d64c` | 사람 몫 절차서·릴리스 점검표 현행화·0.4.0 준비 초안 및 0.4.0 전 변경 검토(`G4c`) | `7.5` · `3-REL-040` |
| `4e0cf03` | 판 번호 `0.3.2` → `0.4.0` 올림(`tauri.conf.json` · `apps/screen-ink/package.json` · `package-lock.json`) | `3-REL-040` |
| `288c63e` · `45d6051` · `c45cf8e` · `4eba929` · `9660c6f` · `f428d80` · `dae2b18` · `e18921f` | `G4d` 검토 결함 고침(트레이 `Esc` 빈 창·IME 조합 중 `Esc`/방향키·동시 저장 TOCTOU·맥 `autoreleasepool`·창 녹화 추적 큐·오류 섬/버퍼 검사) 및 0.4.0 후보 맥 실기 확인 | `R2-UI-TRAY` · `4.7` · `7.2` |
| `0c69d28` | 3·4단계 진척 갱신(`docs/progress/progress.json` · `docs/progress/README.md`) | `3-HOLDOUT` · `7.3` · `3f-snipaste` |
