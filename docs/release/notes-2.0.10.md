# 슉쇽(ShookShok) 2.0.10 릴리스 노트

- **작성 기준**: `v2.0.9` → `main` (`v2.0.10`, 2026-12-12)
- **상태**: macOS 전용 수정 판. 데스크톱·전체 화면 탭(Space)을 오가다 보면 F1이 "캡처 화면이 응답하지 않아 닫았어요"로 닫히고 F2가 반응하지 않던 결함을 고친다. Windows는 바뀐 점이 없어 2.0.9를 그대로 두고, 이 릴리스에는 직전 `latest-win-exe.json`·`latest-win-exe.json.minisig`(2.0.9)만 붙인다. Microsoft Store판은 그대로다.
- **관련 문서**: [RELEASE-RULES.md](RELEASE-RULES.md) · [notes-2.0.9.md](notes-2.0.9.md)

---

## 1. 업데이트 알림 요약

`scripts/release-mac.sh`는 아래 표를 `latest-mac.json`의 `notes`·`note_items`로 넣는다(업데이트 창에는 앞 3개).

| 순서 | 분류 | 제목 | 한 줄 설명 |
|---|---|---|---|
| **노트 1** | `fix` | `캡처 안정화` | `전체 화면 탭에서도 F1·F2가 바로 떠요` |
| **노트 2** | `fix` | `탭 전환` | `핀·판서가 다른 탭에서도 계속 보여요` |

| 순서 | 분류 | Title | Summary |
|---|---|---|---|
| **Note 1** | `fix` | `Capture on every Space` | `F1 and F2 open right away in full-screen apps` |
| **Note 2** | `fix` | `Switching Spaces` | `Pins and drawings stay visible on every Space` |

---

## 2. 릴리스 노트 (한국어 · GitHub Releases용)

### 바뀐 점 (v2.0.9 → 2.0.10)

- **맥에서 F1·F2가 다시 안정적으로 떠요 (macOS)**: 슉쇽을 오래 켜 둔 채 데스크톱과 전체 화면 앱(탭)을 오가다 보면, F1을 눌러도 캡처 화면이 보이지 않다가 "캡처 화면이 응답하지 않아 닫았어요"가 뜨고 F2도 아무 반응이 없는 것처럼 보이는 문제가 있었습니다. macOS가 슉쇽 화면을 일부 탭의 소속에서 빼 버려 데스크톱 쪽에만 뜨던 것이 원인이었습니다. 이제 캡처 화면·캡처 완료 안내·정지 화면·확대·트레이 메뉴를 띄울 때마다 지금 탭에 있는지 확인하고, 빠졌으면 그 자리에서 다시 붙입니다.
- **탭을 넘겨도 핀·판서가 따라와요 (macOS)**: 핀이나 판서·확대를 켠 채 다른 데스크톱·전체 화면 탭으로 넘기면, 같은 이유로 그 탭에서 사라진 채 남을 수 있었습니다. 이제 탭을 넘길 때 떠 있는 슉쇽 화면이 새 탭에 있는지 보고 빠진 것만 다시 붙입니다.

---

### 설치 · 업데이트 채널 안내

- **macOS (Apple Silicon)**: `Shookshok_2.0.10_aarch64.dmg` 또는 `Shookshok_2.0.10_aarch64.app.zip` (앱 내 업데이트 뒤에도 화면 기록·손쉬운 사용 권한 유지).
- **Windows (Microsoft Store · 직접 설치본 / 포터블)**: 이번 판은 Windows에서 바뀐 점이 없습니다. [v2.0.9 릴리스](https://github.com/djqanrudgns12/screen-ink/releases/tag/v2.0.9)의 `Shookshok_2.0.9_x64-setup.exe`·`Shookshok_2.0.9_x64-portable.zip`을 그대로 쓰며, Windows 앱에는 업데이트 알림이 뜨지 않습니다.

---

## 3. English Release Notes

### What's Changed (v2.0.9 → 2.0.10)

- **F1 and F2 open reliably again on Mac (macOS)**: After ShookShok had been running for a while and you moved between the desktop and full-screen apps (Spaces), F1 could show nothing and then close with "The capture screen did not respond", and F2 seemed to do nothing. macOS had dropped ShookShok's windows from some Spaces, so they only appeared on the desktop. ShookShok now checks that the capture screen, capture notice, freeze, zoom and tray menu are on the current Space each time they open, and puts them back right away if not.
- **Pins and drawings follow you across Spaces (macOS)**: A pin, drawing or zoom left open while switching to another desktop or full-screen Space could disappear there for the same reason. ShookShok now checks its open windows on every Space switch and restores only the missing ones.

---

### Install & Update Channels

- **macOS (Apple Silicon)**: `Shookshok_2.0.10_aarch64.dmg` or `Shookshok_2.0.10_aarch64.app.zip`. Screen Recording and Accessibility permissions are kept after in-app updates.
- **Windows (Microsoft Store, installer / portable)**: Nothing changed on Windows in this release. Keep using `Shookshok_2.0.9_x64-setup.exe` or `Shookshok_2.0.9_x64-portable.zip` from the [v2.0.9 release](https://github.com/djqanrudgns12/screen-ink/releases/tag/v2.0.9); the Windows app shows no update prompt.
