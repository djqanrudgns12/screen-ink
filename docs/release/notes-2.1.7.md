# 슉쇽(Shookshok) 2.1.7 릴리스 노트

- **작성 기준**: `v2.1.5` → `main` (`v2.1.7`, 2026-12-17)
- **상태**: 전 채널 판. Windows(Microsoft Store·직접 설치본·포터블)와 macOS 모두 2.1.5에서 2.1.7로 올라온다. 판서 글자 크기 기억과 크기 단추, 단축키 표 배치 수정, 한국어 macOS에서 업데이트 알림·시작 마법사가 뜨지 않던 문제 수정이 들어간다. 2.1.6은 내지 않았다.
- **관련 문서**: [RELEASE-RULES.md](RELEASE-RULES.md) · [notes-2.1.5.md](notes-2.1.5.md)

---

## 1. 업데이트 알림 요약

`scripts/sign-release-feeds.mjs`(Windows)와 `scripts/release-mac.sh`(macOS)는 아래 표를 피드의 `notes`·`note_items`로 넣는다(업데이트 창에는 앞 3개).

| 순서 | 분류 | 제목 | 한 줄 설명 |
|---|---|---|---|
| **노트 1** | `feature` | `글자 크기 기억` | `판서 글자 크기를 기억해 다음에도 그대로 써요` |
| **노트 2** | `feature` | `크기 조절 단추` | `크기 패널의 빼기·더하기 단추로 한 단계씩 맞춰요` |
| **노트 3** | `fix` | `맥 업데이트 알림` | `한국어 macOS에서도 새 판 알림과 첫 안내가 떠요` |
| **노트 4** | `fix` | `단축키 표 배치` | `긴 단축키가 이름이나 상자를 넘지 않아요` |
| **노트 5** | `polish` | `영문 이름 정리` | `영문 이름을 Shookshok으로 맞췄어요` |

| 순서 | 분류 | Title | Summary |
|---|---|---|---|
| **Note 1** | `feature` | `Text size memory` | `Drawing text keeps the size you last used` |
| **Note 2** | `feature` | `Size buttons` | `Step the size with the new minus and plus buttons` |
| **Note 3** | `fix` | `Mac update notices` | `Update and welcome notices now appear on Korean macOS` |
| **Note 4** | `fix` | `Shortcut sheet layout` | `Long shortcuts no longer spill over names or boxes` |
| **Note 5** | `polish` | `English name` | `The English name is now written Shookshok` |

---

## 2. 릴리스 노트 (한국어 · GitHub Releases용)

### 바뀐 점 (Windows·macOS v2.1.5 → 2.1.7)

- **판서 글자 크기를 기억해요**: 판서 중 T 키로 글자 도구를 고르면 펜 굵기를 그대로 물려받아 글자가 갑자기 커지던 문제를 고쳤습니다. 도구 막대·도구 키·휠·칠판 어디서 바꾸든 글자 크기를 저장해 다음 판서에도 그대로 씁니다. 칠판과 화면 판서를 오가도 펜 굵기가 서로 섞이지 않습니다.
- **크기 패널에 빼기·더하기 단추가 생겼어요**: 색·굵기 패널의 크기 줄 양옆에 단추를 달아 한 단계씩 줄이거나 키울 수 있습니다. 길게 누르면 계속 바뀝니다.
- **한국어 macOS에서도 업데이트 알림과 시작 안내가 떠요**: 한국어 macOS에서는 알림 센터가 늘 띄워 두는 투명한 시스템 창을 발표 화면으로 잘못 읽어, 새 판 알림을 계속 미루고 처음 설치할 때 시작 마법사도 띄우지 않던 문제를 고쳤습니다. 이전 판에서 알림을 받지 못했다면 설정 「정보」의 「지금 확인」을 누르면 바로 업데이트 창이 열립니다.
- **단축키 표에서 긴 키가 넘치지 않아요**: 단축키를 길게 바꿔도 키가 이름이나 상자를 침범하지 않도록 키를 먼저 재고 자리를 나눠 그립니다. 「F1 – F3」 같은 범위 표기는 실제 키가 이어질 때만 쓰고, 작은 보조 칸에서도 키가 사라지지 않습니다.
- **영문 이름을 Shookshok으로 맞췄어요**: 영어 화면·macOS 앱 이름·PDF 정보·누리집에 섞여 있던 영문 표기를 Shookshok 하나로 맞췄습니다. 설치 경로·설정·저장 파일은 그대로라 다시 설정할 것이 없습니다.
- **그 밖의 수정**: Microsoft Store판에서 설정 위치·로그 폴더를 열면 실제 파일이 있는 곳이 열립니다. 녹화 탭에서 마이크를 허용하면 안내 줄이 바로 사라지고, 클립보드 보관함의 그림 저장 창이 맥에서 화면 뒤에 숨지 않습니다.

---

### 설치 · 업데이트 채널 안내

- **Windows (Microsoft Store · 1순위)**: Microsoft Store에서 자동 업데이트되고, 앱 안 '지금 업데이트'로 바로 설치할 수도 있습니다(Store 심사 뒤 반영).
- **Windows (직접 설치본 / 포터블)**: `Shookshok_2.1.7_x64-setup.exe` 또는 `Shookshok_2.1.7_x64-portable.zip` (인앱 자동 업데이트 및 `minisign` 서명·SHA-256 무결성 검증 지원).
- **macOS (Apple Silicon)**: `Shookshok_2.1.7_aarch64.dmg`. 이미 설치했다면 앱 안 업데이트로 바로 올라갑니다. 알림이 오지 않으면 설정 「정보」의 「지금 확인」을 눌러 주세요.

---

## 3. English Release Notes

### What's Changed (Windows · macOS v2.1.5 → 2.1.7)

- **Drawing text remembers its size**: Picking the text tool with the T key used to inherit the pen width, so text could suddenly turn huge. The text size is now saved wherever you change it (toolbar, tool keys, mouse wheel or the board) and comes back the next time you draw. Switching between the board and screen drawing no longer mixes up pen widths.
- **Minus and plus buttons in the size panel**: The size row in the color and width panel now has buttons on both sides to step the size down or up. Hold a button to keep changing it.
- **Update notices and the welcome guide now show on Korean macOS**: On macOS set to Korean, a transparent system window that Notification Center always keeps open was mistaken for a presentation, so update notices kept waiting and the welcome guide did not open on first install. If an earlier version never told you about this update, open Settings, About and click Check now to open the update window right away.
- **Long shortcuts fit on the shortcut sheet**: Keys are measured first and given their own space, so long custom shortcuts no longer run into names or boxes. Ranges such as "F1 – F3" appear only when the keys really run in order, and keys no longer vanish from small side chips.
- **One English name: Shookshok**: The English screens, the macOS app name, PDF details and the website now all spell the name Shookshok. Install locations, settings and saved files stay the same, so there is nothing to set up again.
- **Other fixes**: In the Microsoft Store version, opening the settings location or the log folder now opens the place where the files actually are. The microphone note on the Recording tab disappears as soon as you allow access, and on Mac the save dialog for clipboard vault images no longer hides behind other windows.

---

### Install & Update Channels

- **Windows (Microsoft Store)**: Updates automatically through the Microsoft Store, or install right away with Update now in the app.
- **Windows (installer / portable)**: `Shookshok_2.1.7_x64-setup.exe` or `Shookshok_2.1.7_x64-portable.zip`, with in-app updates verified by `minisign` signature and SHA-256.
- **macOS (Apple Silicon)**: `Shookshok_2.1.7_aarch64.dmg`. If Shookshok is already installed, the in-app update brings it up to date. If no notice appears, open Settings, About and click Check now.
