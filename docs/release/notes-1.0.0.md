# 슉쇽(ShookShok) 1.0.0 릴리스 노트

- **작성 기준**: `v0.4.0` (`18db228`) → `origin/feat/foundation` (2026-11-30)
- **상태**: Draft 준비용. Windows 인앱 업데이트 리허설과 맥 서명 번들 합류, `release:verify --draft v1.0.0 --require-mac` 통과 뒤 공개한다.
- **관련 문서**: [RELEASE-RULES.md](RELEASE-RULES.md) · [docs/prd/12-update-and-release.md](../prd/12-update-and-release.md)

---

## 1. 업데이트 알림 요약 (각 40자 안팎)

`scripts/sign-release-feeds.mjs`는 아래 표의 문구를 `latest-win-exe.json`의 `notes`로 넣는다(앞 두 줄은 강조). 맥은 같은 세 줄을 `scripts/release-mac.sh` 인자로 넘겨 `latest-mac.json`의 `notes`(문자열 배열)에 담는다.

| 순서 | 상태 | 문구 | 글자 수(공백 포함) |
|---|---|---|---:|
| **노트 1** | 확정 | `Windows 설치판도 앱 안에서 바로 업데이트돼요` | 26자 |
| **노트 2** | 확정 | `Alt+2 확대가 더 선명해지고 클릭으로 확대 위치를 고정해요` | 33자 |
| **노트 3** | 확정 | `F1 영역 조정에 자석 맞춤과 Shift 비율 고정이 생겼어요` | 32자 |

맥 실행 예시:

```sh
APPLE_SIGNING_IDENTITY="Shookshok Self Sign" sh scripts/release-mac.sh \
  "Windows 설치판도 앱 안에서 바로 업데이트돼요" \
  "Alt+2 확대가 더 선명해지고 클릭으로 확대 위치를 고정해요" \
  "F1 영역 조정에 자석 맞춤과 Shift 비율 고정이 생겼어요"
```

---

## 2. 릴리스 노트 (한국어 · GitHub Releases용)

### 바뀐 점 (v0.4.0 → 1.0.0)

- **Windows 인앱 자동 업데이트**: 설치판(NSIS `.exe`)과 포터블판이 새 판을 스스로 찾아 받습니다. 받은 파일은 minisign 서명과 SHA-256으로 검증한 뒤에만 설치하고, 적용 전에 설정을 백업합니다. Microsoft Store판은 Store가 업데이트를 맡으므로 이 기능이 빠져 있습니다.
- **업데이트 알림 창**: 새 판이 있으면 옮길 수 있는 작은 창으로 변경 내역을 보여 줍니다. "오늘은 그만"으로 하루 동안 숨길 수 있습니다.
- **Alt+2 확대 화질·조작 개선**: 시작 배율 1.2배, 휠 0.1배 단위, 좌클릭으로 확대 위치 고정·우클릭으로 추적 재개를 지원하고, 확대 커서를 5종 가운데 고를 수 있습니다.
- **Alt+1 판서 확대 조작 통일**: 판서 중에도 0.1배 단위 휠 확대와 우클릭 손 모드 전환을 쓸 수 있습니다.
- **F1 영역 조정**: 조정 도구가 화면을 가리지 않게 바뀌었고, 가로·세로로 가장자리에 붙는 자석 맞춤과 `Shift` 비율 고정이 생겼습니다.
- **F2 빠른 캡처**: 찍은 뒤 오른쪽 아래 미리보기 카드에서 바로 복사·저장·그리기 열기 등을 이어갈 수 있습니다.
- **단축키·설정**: F1 확정 뒤 `Ctrl+V` 고정, 주석·판서 단축키 통합, 설정 창 최소화 버튼을 추가했습니다.

---

## 3. Release Notes (English)

### What's Changed (v0.4.0 → 1.0.0)

- **In-app updates on Windows**: The installer and portable builds now find and install new versions themselves, verified with minisign and SHA-256, with a settings backup before applying. The Microsoft Store build leaves updates to the Store.
- **Update window**: A small movable window shows what changed, with a "Not today" option.
- **Sharper Alt+2 zoom**: 1.2x start, 0.1x wheel steps, click to lock the zoom position and right-click to resume, and five cursor styles.
- **Alt+1 drawing zoom**: The same 0.1x wheel steps and a right-click hand mode while drawing.
- **F1 region adjust**: An unobtrusive adjust layout, 2D edge snapping and Shift aspect lock.
