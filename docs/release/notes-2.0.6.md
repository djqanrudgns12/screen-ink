# 슉쇽(ShookShok) 2.0.6 릴리스 노트

- **작성 기준**: `v2.0.5` → `main` (`v2.0.6`, 2026-12-10).
- **상태**: 새 업데이트 창, Store판 앱 안 업데이트, 확대 화질, 요소 라이브러리 확장, 클립보드 보관함 미리보기를 담은 기능 릴리스. Windows(NSIS·Portable·서명 피드·Store MSIX)와 macOS 자산을 함께 낸다.
- **관련 문서**: [RELEASE-RULES.md](RELEASE-RULES.md) · [notes-2.0.5.md](notes-2.0.5.md)

---

## 1. 업데이트 알림 요약

`scripts/sign-release-feeds.mjs`는 아래 표를 `latest-win-exe.json`의 `notes`·`note_items`로 넣는다(업데이트 창에는 앞 3개).

| 순서 | 분류 | 제목 | 한 줄 설명 |
|---|---|---|---|
| **노트 1** | `feature` | `새 업데이트 창` | `내려받기·검증·적용 단계를 한눈에 보여 줘요` |
| **노트 2** | `feature` | `Store판 바로 설치` | `Store판도 앱 안에서 새 판을 바로 설치해요` |
| **노트 3** | `polish` | `확대 글자 선명도` | `분수 배율 확대에서도 글자 굵기가 고르게 보여요` |
| **노트 4** | `feature` | `요소 3천여 종 추가` | `손그림·인물·입체·픽셀 요소를 더 골라 써요` |
| **노트 5** | `polish` | `보관함 미리보기` | `크게 보기 창과 저장 폴더 열기를 더했어요` |

| 순서 | 분류 | Title | Summary |
|---|---|---|---|
| **Note 1** | `feature` | `New update window` | `See download, verify and install steps at a glance` |
| **Note 2** | `feature` | `Install Store updates in-app` | `The Store version now installs new versions in the app` |
| **Note 3** | `polish` | `Sharper zoom text` | `Text keeps an even weight at fractional zoom levels` |
| **Note 4** | `feature` | `3,000+ new elements` | `Hand-drawn, people, 3D and pixel elements to choose from` |
| **Note 5** | `polish` | `Vault preview` | `Added a large preview window and Open storage folder` |

---

## 2. 릴리스 노트 (한국어 · GitHub Releases용)

### 바뀐 점 (v2.0.5 → 2.0.6)

- **새 업데이트 창**: 확인·내려받기·검증·적용 단계와 진행률, 이번 판에서 바뀐 점을 한 창에서 보여 줍니다. 다크 모드를 지원하고, 실패하면 무엇이 잘못됐는지와 다시 시도할 길을 함께 알려 줍니다.
- **Store판 앱 안 업데이트**: Microsoft Store판도 실행 직후와 6시간마다 새 판을 확인하고, '지금 업데이트'로 앱 안에서 바로 설치합니다. 앱 안 설치가 안 되면 'Store 열기'로 이어 주고, 핀·녹화·판서 중에는 설치를 미뤄 작업을 지킵니다.
- **업데이트 알림이 놓치지 않게**: 새 판이 있으면 트레이 툴팁과 메뉴에 늘 표시합니다. '오늘은 그만'은 미룬 그 판까지만 적용되고, 자리를 비웠다 돌아오면 바로 다시 확인합니다. 설치판은 새 판을 미리 받아 두되, 데이터 요금이 붙는 연결에서는 건너뜁니다.
- **확대 글자 선명도**: 1.2·1.5배 같은 분수 배율에서 글자 획 굵기가 들쭉날쭉하던 것을 고쳤습니다. Windows 기본 확대(화면 공유 호환)는 창마다 GPU로 합성해 더 선명하고 부드럽게 움직이며, 녹화·화상회의에도 그대로 찍힙니다.
- **요소 라이브러리 확장**: 손그림·인물·입체·스티커·픽셀 요소 3,136종을 더해 4만여 종이 되었습니다. 걸러 내는 토글 없이 모든 요소를 바로 보여 주고, '칼'로 '칼럼'이 나오던 것 같은 검색 잡음을 줄였습니다.
- **클립보드 보관함 미리보기**: 카드의 눈 단추로 크게 보기 창을 열어 원본 그림과 색 값을 확인합니다. 오른쪽 클릭 메뉴가 배경에 비치지 않게 바꾸고 '저장 경로 열기'를 더했습니다. 전체 용량 제한 대신 개수로만 정리하고, 디스크 여유가 1 GB보다 적으면 저장을 멈춥니다.
- **트레이 메뉴 새 디자인**: 트레이 메뉴를 더 얇고 정돈된 모양으로 바꾸고 보관함 바로가기와 단축키 PDF를 넣었습니다. 맥은 배율이 다른 두 모니터에서도 메뉴 막대 아이콘 바로 아래에 뜹니다.
- **캡처 다듬기**: 스마트 캡처의 휠이 한 번에 한두 칸씩 또렷하게 넘어가고, 더 넓히거나 좁힐 칸이 없으면 테두리가 살짝 튕겨 알려 줍니다. 맥에서 F1 고르기 화면이 그리지 못한 채 멈추면 다시 띄우고, 그래도 안 되면 닫고 알려 줍니다. 요소 패널이 아래 안내 카드에 가려지던 것도 고쳤습니다.
- **익명 사용 통계**: 고정 식별자 없이 재방문 간격과 사용한 날 수만 보내 이용 흐름을 더 정확히 세고, 다시 보낸 기록이 두 번 세어지지 않게 했습니다.

---

### 설치 · 업데이트 채널 안내

- **Windows (Microsoft Store · 1순위)**: Microsoft Store에서 자동 업데이트되고, 앱 안 '지금 업데이트'로 바로 설치할 수도 있습니다(Store 심사 뒤 반영, 외부 업데이터 통신 0건 · 선택적 익명 통계만 프록시 전송).
- **Windows (직접 설치본 / 포터블)**: `Shookshok_2.0.6_x64-setup.exe` 또는 `Shookshok_2.0.6_x64-portable.zip` (인앱 자동 업데이트 및 `minisign` 서명·SHA-256 무결성 검증 지원).
- **macOS (Apple Silicon)**: `Shookshok_2.0.6_aarch64.dmg` 또는 `Shookshok_2.0.6_aarch64.app.zip` (앱 내 업데이트 뒤에도 화면 기록·손쉬운 사용 권한 유지).

---

## 3. English Release Notes

### What's Changed (v2.0.5 → 2.0.6)

- **New update window**: Shows the check, download, verify and install steps, progress and what changed in this version in one window. Supports dark mode, and when something fails it tells you what went wrong and how to retry.
- **Install Store updates in-app**: The Microsoft Store version now checks for updates at launch and every six hours, and installs them in the app with Update now. If that fails, Open Store takes you there, and installs wait while pins, recordings or drawing are in progress.
- **Update notices you won't miss**: New versions always show in the tray tooltip and menu. Not today only applies to that version, and the app checks again as soon as you come back. The installer version downloads new versions ahead of time, except on metered connections.
- **Sharper zoom text**: Fixed uneven stroke weight at fractional zoom levels such as 1.2x and 1.5x. The default Windows zoom (screen-sharing compatible) now composites each window on the GPU, so it looks sharper, moves more smoothly and still shows up in recordings and video calls.
- **More elements**: Added 3,136 hand-drawn, people, 3D, sticker and pixel elements for over 40,000 in total. All elements show without filter toggles, and searches return fewer unrelated results.
- **Clipboard Vault preview**: Open a large preview from the eye button on a card to see the original image and color values. The right-click menu is now opaque, and Open storage folder was added. The vault now trims by item count instead of total size, and stops saving when less than 1 GB of disk space is free.
- **Redesigned tray menu**: A slimmer, tidier tray menu with shortcuts to the vault and the shortcut PDF. On Mac it opens right under the menu bar icon even across two monitors with different scaling.
- **Capture polish**: The smart capture wheel now steps one or two levels at a time, and the outline bounces when there is nothing wider or narrower to select. On Mac, if the F1 selection screen stalls, it is shown again and closed with a notice if it still does not respond. The element panel is no longer hidden behind the hint card.
- **Anonymous usage stats**: Sends only return intervals and days of use without a fixed identifier for more accurate counts, and resent records are no longer counted twice.

---

### Install & Update Channels

- **Windows (Microsoft Store)**: Updates automatically through the Microsoft Store, or install right away with Update now in the app.
- **Windows (installer / portable)**: `Shookshok_2.0.6_x64-setup.exe` or `Shookshok_2.0.6_x64-portable.zip`, with in-app updates verified by `minisign` signature and SHA-256.
- **macOS (Apple Silicon)**: `Shookshok_2.0.6_aarch64.dmg` or `Shookshok_2.0.6_aarch64.app.zip`. Screen Recording and Accessibility permissions are kept after in-app updates.
