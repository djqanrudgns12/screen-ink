# 슉쇽(ShookShok) 2.1.5 릴리스 노트

- **작성 기준**: `v2.0.10` → `main` (`v2.1.5`, 2026-12-16)
- **상태**: 전 채널 판. Windows(Microsoft Store·직접 설치본·포터블)는 2.0.9에서, macOS는 2.0.10에서 2.1.5로 올라온다. 확대·판서·캡처 전환을 한곳에서 다루도록 내부를 크게 정리했고, 캡처마다 파일 형식을 따로 정하는 설정과 새 단축키 표 PDF가 들어간다.
- **관련 문서**: [RELEASE-RULES.md](RELEASE-RULES.md) · [notes-2.0.10.md](notes-2.0.10.md) · [notes-2.0.9.md](notes-2.0.9.md)

---

## 1. 업데이트 알림 요약

`scripts/sign-release-feeds.mjs`(Windows)와 `scripts/release-mac.sh`(macOS)는 아래 표를 피드의 `notes`·`note_items`로 넣는다(업데이트 창에는 앞 3개).

| 순서 | 분류 | 제목 | 한 줄 설명 |
|---|---|---|---|
| **노트 1** | `feature` | `캡처별 저장 형식` | `영역·빠른 캡처마다 형식과 화질을 따로 정해요` |
| **노트 2** | `feature` | `새 단축키 표` | `자주 쓰는 키가 한눈에 보이는 PDF로 바꿨어요` |
| **노트 3** | `fix` | `확대·판서 전환` | `확대 중 판서·캡처로 넘어가도 입력이 막히지 않아요` |
| **노트 4** | `fix` | `저장 창 안정화` | `저장 창이 뒤로 숨거나 저장 뒤 멈추지 않아요` |
| **노트 5** | `speed` | `가벼워진 앱` | `가끔 쓰는 창은 처음 쓸 때 열어 메모리를 아껴요` |

| 순서 | 분류 | Title | Summary |
|---|---|---|---|
| **Note 1** | `feature` | `Per-capture format` | `Set file format and quality for area and quick captures` |
| **Note 2** | `feature` | `New shortcut sheet` | `A redesigned PDF that puts everyday keys first` |
| **Note 3** | `fix` | `Zoom to drawing` | `Drawing or capturing from zoom no longer blocks input` |
| **Note 4** | `fix` | `Save dialogs` | `Save dialogs no longer hide or freeze the app` |
| **Note 5** | `speed` | `Lighter app` | `Rarely used windows open only when first needed` |

---

## 2. 릴리스 노트 (한국어 · GitHub Releases용)

### 바뀐 점 (Windows v2.0.9 · macOS v2.0.10 → 2.1.5)

- **캡처마다 파일 형식·화질을 따로 정해요**: 설정 「화면 캡처」 탭의 결과(F1)와 빠른 캡처에 「이미지 파일 저장 시」 줄이 생겼습니다. 기본값이면 지금처럼 「파일·저장」 탭의 형식을 따르고, 직접 설정을 고르면 형식(PNG·JPG·WebP)·화질(선명하게·균형·가볍게)·해상도(원본·1×·50%·1920px)를 캡처 종류마다 따로 고를 수 있습니다. 클립보드 복사는 늘 원본 화질 그대로입니다.
- **새 단축키 표 PDF**: 매일 쓰는 키를 별표와 강조색으로 앞세우고, 타이머·클립보드 보관함·화면 고정 핀·스티커 단축키까지 한 장에 담은 새 단축키 표로 바꿨습니다(A4·US Letter 가로, 한국어·영어).
- **확대·판서·캡처 전환이 매끄러워요**: 화면 확대 중 클릭해 판서로 넘어가거나, 판서 중 F1로 캡처한 뒤 돌아올 때 입력이 잠기거나 첫 획이 빠지던 문제를 고쳤습니다. 모드를 오가는 길을 한곳으로 모아 어느 순서로 바꿔도 원래 화면으로 돌아옵니다.
- **저장 창이 숨거나 앱이 멈추지 않아요**: 판서 중 단축키 표 PDF 저장, 설정 내보내기·가져오기, 저장 폴더 고르기 창이 판서 화면이나 설정 창 뒤에 깔리지 않게 했습니다. 맥에서는 확대를 쓴 뒤 PDF를 저장하면 보이지 않는 화면이 남아 클릭이 먹지 않던 문제를 고쳤습니다.
- **더 가벼워졌어요**: 클립보드 보관함·핀 도구 막대·녹화 범위 창처럼 가끔 쓰는 창은 처음 쓸 때 만들고, 최근 캡처는 화면 복귀를 기다리게 하지 않도록 뒤에서 압축합니다.

---

### 설치 · 업데이트 채널 안내

- **Windows (Microsoft Store · 1순위)**: Microsoft Store에서 자동 업데이트되고, 앱 안 '지금 업데이트'로 바로 설치할 수도 있습니다(Store 심사 뒤 반영).
- **Windows (직접 설치본 / 포터블)**: `Shookshok_2.1.5_x64-setup.exe` 또는 `Shookshok_2.1.5_x64-portable.zip` (인앱 자동 업데이트 및 `minisign` 서명·SHA-256 무결성 검증 지원).
- **macOS (Apple Silicon)**: `Shookshok_2.1.5_aarch64.dmg`. 이미 설치했다면 앱 안 업데이트로 바로 올라갑니다.

---

## 3. English Release Notes

### What's Changed (Windows v2.0.9 · macOS v2.0.10 → 2.1.5)

- **Choose the file format for each kind of capture**: The Screen Capture tab in Settings now has a "When saving image files" row in the Result (F1) and Quick capture sections. Leave it on Default to follow the Files & Storage tab as before, or pick Custom to set the format (PNG, JPG, WebP), quality and resolution separately for each. Copying to the clipboard always keeps the original quality.
- **New shortcut sheet PDF**: The shortcut sheet now puts everyday keys first with a star and highlight, and fits the timer, clipboard vault, pinned images and stickers on one page (A4 and US Letter landscape, Korean and English).
- **Smoother switching between zoom, drawing and capture**: Clicking to draw while zoomed in, or capturing with F1 while drawing and coming back, could lock input or drop the first stroke. Mode changes now go through one path, so you return to where you were in any order.
- **Save dialogs no longer hide or freeze the app**: Saving the shortcut sheet PDF while drawing, exporting or importing settings, and choosing a save folder now open in front of the drawing screen or the Settings window. On Mac, saving a PDF after using zoom could leave an invisible layer that blocked clicks; that is fixed.
- **Lighter on memory**: Rarely used windows such as the clipboard vault, the pin toolbar and the recording frame are created the first time you use them, and recent captures are compressed in the background so returning to the screen never waits for it.

---

### Install & Update Channels

- **Windows (Microsoft Store)**: Updates automatically through the Microsoft Store, or install right away with Update now in the app.
- **Windows (installer / portable)**: `Shookshok_2.1.5_x64-setup.exe` or `Shookshok_2.1.5_x64-portable.zip`, with in-app updates verified by `minisign` signature and SHA-256.
- **macOS (Apple Silicon)**: `Shookshok_2.1.5_aarch64.dmg`. If ShookShok is already installed, the in-app update brings it up to date.
