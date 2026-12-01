# 슉쇽(ShookShok) 1.5.0 릴리스 노트

- **작성 기준**: `v1.0.0` (`139415f`) → `main` (`v1.5.0`, 2026-12-01)
- **상태**: 전역 `1.5.0` 다중 채널 정식 릴리스용. Windows(`release-msix.yml` NSIS·Portable·minisign 피드 및 Store MSIX 격리 빌드)와 macOS(`Shookshok Self Sign` 고정 DR) 자산을 `release:verify --draft v1.5.0 --require-mac`로 검증한 뒤 공개한다.
- **관련 문서**: [RELEASE-RULES.md](RELEASE-RULES.md) · [notes-1.0.0.md](notes-1.0.0.md) · [notes-1.1.0.md](notes-1.1.0.md)

---

## 1. 업데이트 알림 요약 (각 40자 안팎)

`scripts/sign-release-feeds.mjs`는 아래 표의 문구를 `latest-win-exe.json`의 `notes`로 넣는다(1~2번 강조, 3~5번 변경). 맥은 같은 다섯 줄을 `scripts/release-mac.sh` 인자로 넘겨 `latest-mac.json`의 `notes`(문자열 배열)에 담는다.

| 순서 | 상태 | 문구 | 글자 수(공백 포함) |
|---|---|---|---:|
| **노트 1** | 확정 | `10종 칠판 템플릿과 스마트 고대비 자동 색상이 생겼어요` | 29자 |
| **노트 2** | 확정 | `4종 디자인 교실 타이머와 7종 클립보드 붙이기 테마를 추가했어요` | 34자 |
| **노트 3** | 확정 | `설정창 v5(11개 탭·큰 글자)와 실사진 사용 설명서 9종이 개편됐어요` | 37자 |
| **노트 4** | 확정 | `캡처(PNG·JPG·WebP)·녹화 화질·해상도와 확대 화질을 개선했어요` | 35자 |
| **노트 5** | 확정 | `발표 중 방해 없는 1시간 주기 스마트 자동 업데이트를 적용했어요` | 33자 |

맥 실행 예시:

```sh
APPLE_SIGNING_IDENTITY="Shookshok Self Sign" sh scripts/release-mac.sh \
  "10종 칠판 템플릿과 스마트 고대비 자동 색상이 생겼어요" \
  "4종 디자인 교실 타이머와 7종 클립보드 붙이기 테마를 추가했어요" \
  "설정창 v5(11개 탭·큰 글자)와 실사진 사용 설명서 9종이 개편됐어요" \
  "캡처(PNG·JPG·WebP)·녹화 화질·해상도와 확대 화질을 개선했어요" \
  "발표 중 방해 없는 1시간 주기 스마트 자동 업데이트를 적용했어요"
```

---

## 2. 릴리스 노트 (한국어 · GitHub Releases용)

### 바뀐 점 (v1.0.0 → 1.5.0)

- **10종 칠판 템플릿 · 스마트 고대비 자동 색상 (`Alt+3`)**: 화이트보드 3종(도트·그리드·슬림 프레임), 종이 노트 2종(바둑판·줄노트), 녹색·검정 칠판(4종), 블루프린트 1종 등 총 10종 실물 질감 칠판을 제공합니다. 모든 디스플레이 비율·해상도에 맞게 선명하게 렌더링되며, 선택한 칠판 배경 명도에 맞춰 시인성이 높은 펜·텍스트 색상을 자동 추천·선택합니다. 최근 사용한 4개 템플릿과 라이트/다크 빠른 전환도 지원합니다.
- **교실 타이머 4종 시계 · 정밀 오디오 · 다중 창**: 어퍼처·스플릿 플립·버니어·스위스 4종 시계 디자인과 정밀 Lookahead 사운드 엔진(틱·경고·종료음 선택)을 도입했습니다. 다중 타이머 창 오디오 소유권 정리, 캡처·녹화 화면 제외 전환, 제목·메모 글자 크기 배율 등 19개 세부 설정을 제공합니다.
- **클립보드 붙이기 7종 테마 · 전역 토글 (`Alt/⌥+5·6`)**: 7종 테마(서리 유리·버터 노트·세이지·라벤더·스튜디오 창 등)와 단일/랜덤 혼합/콘텐츠별(텍스트·이미지·HEX 색) 자동 테마 적용을 지원합니다. 클립보드 즉시 붙이기와 전역 핀 숨기기·보이기(`Alt/⌥+6`)를 추가하고 다중 모니터 이동·크래시·실측 크기 계산 안정성을 강화했습니다.
- **설정창 v5 전면 리뉴얼(11개 탭) 및 실사진 사용 설명서 9종**: 기능·공통·정보 3개 영역과 Studio Graphite 디자인, `보통(14px)` / `크게(+2px)` 글자 크기 전환, 50+ 항목 실시간 검색과 점프 강조를 적용했습니다. 실제 화면 사진 기반의 9가지 인터랙티브 사용 설명서(흐름 다이어그램·팁·바로 써보기)를 제공합니다.
- **캡처·녹화 화질/해상도 커스터마이징**: 캡처 파일 저장 형식(`PNG`·`JPG`·`WebP`), 저장 화질(선명하게·균형·가볍게), 고해상도 1× 저장과 날짜별 하위 폴더 정리, 녹화 화질·최대 해상도(원본·1080p·720p)·프레임률(30/60fps) 선택을 지원합니다. 토스트 카드 안에서 일회성 포맷·배율을 바꿔 바로 저장할 수도 있습니다.
- **확대(`Alt+1`/`Alt+2`) 화질 근본 개선 및 원클릭 판서 연동**: Shader v2 선명도 필터, macOS Metal 제로카피·Windows WGC/DXGI 3단 백엔드로 배율별 선명도를 높였고, 실시간 확대(`Alt+2`) 중 한 번 클릭으로 바로 판서로 이어가는 파이프라인을 구현했습니다.
- **스마트 자동 업데이터(Phase 1.5) 및 양 OS 실기기 QA**: 실행 시 및 약 1시간 간격 자동 확인, 발표·녹화 중 팝업 지연(PresentationProbe), 전송 취소/요청 식별자 정합성, 표준 기능 키(`F1~F12`) 감지 및 Windows/macOS 실기기 안정화를 반영했습니다.

### 설치 · 업데이트 채널 안내

- **Windows (Microsoft Store · 1순위)**: Microsoft Store에서 자동 업데이트됩니다(앱 내 외부 통신 없음).
- **Windows (직접 설치본 / 포터블)**: `Shookshok_1.5.0_x64-setup.exe` 또는 `Shookshok_1.5.0_x64-portable.zip` (인앱 자동 업데이트 및 `minisign` 서명·SHA-256 무결성 검증 지원).
- **macOS (Apple Silicon)**: `Shookshok_1.5.0_aarch64.dmg` (기존 `Shookshok Self Sign` 사용자는 앱 내 업데이트 시 화면 기록·손쉬운 사용 권한이 그대로 유지됩니다).

---

## 3. Release Notes (English)

### What's Changed (v1.0.0 → 1.5.0)

- **10-template whiteboard with smart auto-contrast ink**: Opens realistic whiteboard, ruled/grid paper, green/black chalkboard, and blueprint surfaces (`Alt+3`) scaled cleanly for every resolution with auto-selected readable ink colors.
- **4-face classroom timer & 7-theme clipboard pinning**: Adds Aperture, Split-Flip, Vernier, and Swiss timers with lookahead audio and capture exclusion, plus 7 live-styled pin themes (`Alt/⌥+5·6`) with crash-free sizing.
- **Settings v5 redesign (11 tabs, large text) & 9 photo guides**: Studio Graphite 3-section navigation, Normal/Large text scale, searchable 50+ settings, and 9 interactive photo-backed feature guides.
- **Capture (PNG/JPG/WebP), recording quality & sharper zoom**: Configure capture formats, quality presets, HiDPI 1× export, recording resolution/FPS, Shader v2 / Metal / WGC-DXGI crisp zoom, and one-click draw handoff.
- **Presentation-aware hourly auto-updater & cross-OS polish**: Checks updates hourly and defers popups while presenting or recording, adds transfer cancellation and standard F-key verification, and fixes macOS/Windows real-device edge cases.

### Download & Update Channels

- **Windows (Microsoft Store — Recommended)**: Managed and updated automatically by Microsoft Store (zero outbound updater requests).
- **Windows (Direct Installer / Portable)**: `Shookshok_1.5.0_x64-setup.exe` or `Shookshok_1.5.0_x64-portable.zip` (supports in-app updates verified with `minisign` + SHA-256).
- **macOS (Apple Silicon)**: `Shookshok_1.5.0_aarch64.dmg` (preserves Screen Recording and Accessibility permissions when updating in-app over existing `Shookshok Self Sign` builds).
