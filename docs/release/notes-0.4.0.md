# 슉쇽(ShookShok) 0.4.0 릴리스 노트 (초안)

- **작성 기준**: `v0.3.2` (`7883f13`) → `origin/feat/foundation` (`e3f14f3`, 2026-11-29)
- **상태**: **초안** — 아직 합쳐지거나 재측정이 끝나지 않은 항목은 **`[확정 전]`** 표시로 자리를 두었다. 0.4.0 최종 태그(`v0.4.0`) 직전에 `[확정 전]` 줄 가운데 실제로 들어간 것만 남기고 나머지는 뺀다.
- **관련 문서**: [runbook-0.4.0.md](runbook-0.4.0.md) · [checklist-2.md](checklist-2.md) · [human-checklist.md](../plans/2026-11-28/human-checklist.md)

---

## 1. 자동 업데이트 섬 세 줄 (`scripts/release-mac.sh` 인자용, 각 40자 안팎)

`crates/ink-platform-macos/src/updater.rs`의 `Feed.notes`는 `scripts/release-mac.sh` 인자 최대 3개를 `latest-mac.json`에 담아, 사용자 화면 위 업데이트 알림 섬에 그대로 보여 준다.

| 순서 | 상태 | 문구 | 글자 수(공백 포함) |
|---|---|---|---:|
| **노트 1** | 확정 | `4K 그리기 복사·저장이 멈칫 없이 끝나고 닫아도 남아요` | 31자 |
| **노트 2** | 확정 | `트레이 메뉴에서 한글 입력 중에도 자음 키로 바로 이동해요` | 33자 |
| **노트 3** | `[확정 전]` (새 장면 2차 통과 시) | `고배율·가린 그림에서도 F1 영역 인식이 더 정확해졌어요` | 33자 |
| **노트 3 대체안** | `[확정 전]` (인식 규칙 제외 시) | `1시간 대기 뒤 첫 캡처와 배포 빌드 안정성을 다듬었어요` | 32자 |

실행 예시(최종 확정 후 사용):

```sh
APPLE_SIGNING_IDENTITY="Shookshok Self Sign" sh scripts/release-mac.sh \
  "4K 그리기 복사·저장이 멈칫 없이 끝나고 닫아도 남아요" \
  "트레이 메뉴에서 한글 입력 중에도 자음 키로 바로 이동해요" \
  "<노트 3 확정 문구>"
```

---

## 2. 릴리스 노트 (한국어 · GitHub Releases용)

### 바뀐 점 (v0.3.2 → 0.4.0)

#### 확정된 개선 (v0.3.2 이후 반영됨)
- **4K 그리기(판서) 복사·저장 멈칫 제거 및 닫기 경합 해결 (`4.7`)**: 4K 화면에서 `Ctrl+C`/`⌘C`와 `Ctrl+S`/`⌘S`의 무거운 이미지 변환·저장을 작업 스레드로 옮겨 화면 멈춤을 없앴습니다. 복사나 저장을 누른 직후 바로 `Esc`로 그리기를 닫아도 클립보드 복사와 파일 저장이 끝까지 안전하게 반영됩니다(macOS 실기 확인 완료, Windows W31 재측정은 아래 `[확정 전]` 참고).
- **트레이 메뉴 한글 입력기 첫 글자 이동 개선 (`R2-UI-TRAY`)**: Windows에서 한글 입력기가 켜진 채 트레이 메뉴를 열었을 때 입력 표시가 영문으로 바뀌어 `T`(`ㅅ`)를 눌러도 "설정"으로 이동하지 않던 문제와, 한글 조합 중 `Enter`가 바로 실행되지 않던 문제를 고쳤습니다(영문 상태 물리 키 초성 매칭 + 조합 중 `Enter` 실행).
- **Windows 1시간 대기 뒤 첫 캡처 진입 안정성 확인 (`2.2` · `R-win-regress`)**: 60분간 아무 입력 없이 둔 뒤에도 대기 메모리 작업 집합 약 239 MiB, 첫 캡처 진입 4K 120 ms · FHD 69 ms, 검은 화면 0회로 안정적으로 동작함을 확인했습니다.
- **새 장면(홀드아웃) 인식 평가 도구 추가**: 기존 시험 장면 287점 외에 새 화면 배치를 별도로 검증할 수 있는 홀드아웃 평가 도구를 갖추었습니다.

#### `[확정 전]` 0.4.0 포함 예정 항목 (측정·합치기 결과에 따라 확정)
- **`[확정 전]` Windows 4K 그리기 복사 재측정 완료 (`4.7`, W31)**: UI 멈춤 ≤ 100 ms 최종 실측 결과 반영.
- **`[확정 전]` F1 스마트 캡처 새 장면 인식 일반화 개선 (`3-HOLDOUT` · `R2-CAP` · `7.3`, G3c/W32)**: 200% 고배율, 컨테이너 여백, 앞 창에 일부 가린 둥근 그림, 대비가 약한 캔버스 눈금에서의 첫 강조 적중률 개선. *(3차 PRD §5.3 관문 규칙에 따라 새 장면 2차 Top-1 ≥ 80%를 통과하지 못하면 인식 규칙 변경은 0.4.0에 넣지 않고 기준선만 갱신한다.)*
- **`[확정 전]` Snipaste 대조 보고서 (`3f-snipaste`, W30) 및 Windows 시나리오 카드 S1~S15 확인 (`7.2`, W28)**.
- **`[확정 전]` Windows 트레이 한글 첫 글자 이동 실기 재확인 (`R2-UI-TRAY`, W33)**.
- **`[확정 전]` 릴리스 자동 빌드 CI 정리 (`D11`, X4) 및 NSIS 설치·제거 실기 (`7.6`, W34)**.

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

#### Confirmed Improvements (Landed Since v0.3.2)
- **Non-blocking 4K draw export and safe close (`4.7`)**: Heavy RGBA-to-BGRA conversion, thumbnail generation, DIB/PNG encoding, and file saving for `Ctrl+C`/`⌘C` and `Ctrl+S`/`⌘S` in draw mode now run on a background worker thread. Even if you press `Esc` right after copying or saving, your image still lands cleanly on the clipboard or disk (verified on macOS; Windows 4K re-measurement pending in W31).
- **Korean IME first-letter jump in the tray menu (`R2-UI-TRAY`)**: Fixed an issue on Windows where opening the tray popover switched the IME indicator to Latin input and blocked jumping to Korean items (such as `T` → `ㅅ` for Settings), and ensured pressing `Enter` while composing executes the highlighted menu item.
- **Verified 1-hour idle capture stability on Windows (`2.2` · `R-win-regress`)**: Confirmed ~239 MiB working set after 60 minutes of idle, first overlay ready in 120 ms (4K) / 69 ms (FHD), and 0 black frames across 42 entries.
- **Hold-out recognition evaluation suite**: Added an independent hold-out replay harness and Windows sample scenes to guard against overfitting.

#### `[Pending confirmation]` Planned for 0.4.0 (Subject to Final Checks & Merge)
- **`[Pending confirmation]` Windows 4K draw copy re-measurement (`4.7`, W31)**: Verify UI block ≤ 100 ms across 10 runs.
- **`[Pending confirmation]` F1 smart-capture generalization improvements (`3-HOLDOUT` · `R2-CAP` · `7.3`, G3c/W32)**: Better first-highlight accuracy on 200% DPI scaling, container cards/forms, partially occluded rounded images, and low-contrast canvas elements. *(Per the P3 gate rule, if the 2nd hold-out set is below Top-1 80%, recognition rule changes will be held back from 0.4.0 and only the baseline will be updated.)*
- **`[Pending confirmation]` Snipaste comparison benchmark (`3f-snipaste`, W30) and Windows scenario cards S1–S15 (`7.2`, W28)**.
- **`[Pending confirmation]` Windows Korean tray IME verification (`R2-UI-TRAY`, W33)**.
- **`[Pending confirmation]` Release CI workflow green (`D11`, X4) and NSIS install/uninstall check (`7.6`, W34)**.

### Installation & Updating

- **macOS (Apple Silicon)**: Existing `0.3.2` users can update in-app via the update notification island (`Update now`), preserving Screen Recording and Accessibility permissions. For fresh installs from `Shookshok_0.4.0_aarch64.dmg`, allow the self-signed app once under **System Settings › Privacy & Security › Open Anyway**.
- **Windows (x64)**: Choose `Shookshok_0.4.0_x64-setup.exe` (per-user NSIS installer, no admin rights required) or `Shookshok_0.4.0_x64-portable.zip` (stores settings in a local `data\` folder). Windows binaries are currently unsigned, so SmartScreen may show a warning on first launch.

---

## 4. 알려진 한계 (Known Limitations)

### 한국어
- **macOS 미공증(자체 서명)**: Apple Developer 공증을 받지 않은 자체 서명 앱이므로 처음 설치한 PC에서는 시스템 설정 › 개인정보 보호 및 보안에서 **[그래도 열기]**를 한 번 눌러야 합니다([mac-self-sign.md](../handoff/mac-self-sign.md) §3). 업데이트 직후 첫 화면 캡처/녹화 때 macOS가 "화면·오디오 직접 접근" 확인 창을 한 번 더 띄우면 **[허용]**을 선택해 주세요.
- **Windows 직접 배포 무서명 상태**: SignPath Foundation 무료 서명 신청(`D11`) 및 Microsoft Store 등록(`D1`·`D5`)이 사람 몫 단계로 남아 있어, `0.4.0`의 Windows 설치본·포터블 ZIP은 무서명 상태로 제공됩니다(SmartScreen 경고가 뜰 수 있으며, 학교 PC 정책에 따라 차단 시 포터블 ZIP 사용).
- **새 장면 인식 1차 평가 결과**: 기존 287점 재생은 Top-1 **90.9%**·Top-3 **93.7%**로 관문을 통과했으나, 새 장면 1차(96점)는 **78.1%**로 80% 목표에 1.9%p 못 미쳤습니다(특히 앞 창에 일부 가린 둥근 그림 3점과 200% 고배율 일부). `[확정 전]` 2차 개선 결과가 관문을 통과하지 못하면 해당 규칙 변경 없이 안정성 중심으로 `0.4.0`을 내보냅니다.
- **사람 실기·외부 환경 확인 대기 항목**: 실제 화면 잠금·절전·외부 모니터 분리, 125%·150% 디스플레이 배율 전환, 관리자 권한 작업 관리자 캡처(RB-13), 한글/PowerPoint 실제 붙여 넣기(`3e-paste`), 학교 PC 벤치(`7.1`·`4.2`), OS 동작/투명도 줄이기(`S13`), 맥 캡처 제외 창(섬·확대 후광·녹화 꺾쇠) 눈 확인은 [human-checklist.md](../plans/2026-11-28/human-checklist.md)에서 별도 진행합니다.

### English
- **macOS self-signed (not notarized)**: On first install, approve the app once in **System Settings › Privacy & Security › Open Anyway**. After an in-place update, macOS may prompt once to confirm direct screen/audio capture access on the first capture.
- **Unsigned Windows binaries**: SignPath Foundation code signing (`D11`) and Microsoft Store submission (`D1`·`D5`) are still awaiting manual registration/verification, so Windows `0.4.0` artifacts are distributed unsigned and may trigger SmartScreen warnings.
- **Smart-capture hold-out evaluation**: While the 287-point baseline replay passes at Top-1 **90.9%** / Top-3 **93.7%**, the first 96-point hold-out set scored **78.1%** (below the 80% target, mainly on partially occluded rounded images and 200% DPI scenes). `[Pending confirmation]` improvements will only ship in `0.4.0` if they pass the 2nd hold-out gate.
- **Manual environment checks remaining**: Real lock/sleep/monitor-unplug events, 125%/150% DPI scaling, elevated Task Manager capture (`RB-13`), HWP/PowerPoint paste checks, school PC benchmarks, OS reduced-motion/transparency checks, and visual inspection of capture-excluded macOS overlays are tracked in [human-checklist.md](../plans/2026-11-28/human-checklist.md).

---

## 5. 참고: `v0.3.2..e3f14f3` 커밋 근거 (확정분)

| 커밋 | 내용 요약 | 관련 진척 id |
|---|---|---|
| `dc94e64` | `0.3.2` 게시·맥 자동 업데이트 `0.3.1 → 0.3.2` 통과, P2 관문 통과 기록 | `3-REL-032` |
| `2a84be7` | 트레이 팝오버 한글 입력기 자음 첫 글자 이동(물리 키 → 두벌식 초성) + Windows 0.3.2 재확인 반영 | `R2-UI-TRAY` |
| `00163f2` · `22bb5ce` | Windows 60분 무입력 대기(작업 집합 `238.57 MiB`)·대기 뒤 첫 진입(`4K 120 ms`·`FHD 69 ms`, 검은 화면 0/42)·4K 판서 복사(`104.59 ms` 미달) 실측 기록 | `2.2` · `R-win-regress` · `4.7` |
| `8915561` · `34dcb82` · `fdd3327` · `c18396f` | 판서 복사·저장 작업 스레드 분리 + 닫은 뒤 늦은 결과 반영 + 맥 4K 실기 확인 | `4.7` |
| `b8894bc` · `f8edf42` · `d226216` | 새 장면(hold-out) 인식 평가 도구, 1차 96점 수집(Top-1 78.1%), 맥 재생 대조 및 원인 가설 | `3-HOLDOUT` · `3f-docs` · `R2-CAP` |
| `ffcdd7b` · `e3f14f3` | 트레이 영문 상태 `T`→`ㅅ` 초성 매칭 및 한글 조합 중 `Enter` 실행 보강(시험 12/12 통과) | `R2-UI-TRAY` |
