# 슉쇽(ShookShok) 1.1.0 릴리스 노트

- **작성 기준**: `v1.0.0` → `feat/settings-v5` (2026-12-01)
- **상태**: Draft 준비용. Windows `release-msix.yml` 빌드·피드 서명과 맥 서명 번들 합류, `release:verify --draft v1.1.0 --require-mac` 통과 뒤 공개한다.
- **관련 문서**: [RELEASE-RULES.md](RELEASE-RULES.md) · [docs/prd/14-settings-and-guide-renewal.md](../prd/14-settings-and-guide-renewal.md)

---

## 1. 업데이트 알림 요약 (각 40자 안팎)

`scripts/sign-release-feeds.mjs`는 아래 표의 문구를 `latest-win-exe.json`의 `notes`로 넣는다(앞 두 줄은 강조). 맥은 같은 세 줄을 `scripts/release-mac.sh` 인자로 넘겨 `latest-mac.json`의 `notes`(문자열 배열)에 담는다.

| 순서 | 상태 | 문구 | 글자 수(공백 포함) |
|---|---|---|---:|
| **노트 1** | 확정 | `설정창이 11개 탭과 큰 글자 모드로 훨씬 편해졌어요` | 28자 |
| **노트 2** | 확정 | `화면 캡처·녹화 화질과 해상도 설정이 새로 생겼어요` | 28자 |
| **노트 3** | 확정 | `실제 사진으로 보는 9가지 사용 설명서가 추가됐어요` | 27자 |

맥 실행 예시:

```sh
APPLE_SIGNING_IDENTITY="Shookshok Self Sign" sh scripts/release-mac.sh \
  "설정창이 11개 탭과 큰 글자 모드로 훨씬 편해졌어요" \
  "화면 캡처·녹화 화질과 해상도 설정이 새로 생겼어요" \
  "실제 사진으로 보는 9가지 사용 설명서가 추가됐어요"
```

---

## 2. 릴리스 노트 (한국어 · GitHub Releases용)

### 바뀐 점 (v1.0.0 → 1.1.0)

- **설정창 v5 전면 리뉴얼 (11개 탭 · 3개 영역)**: 기능(화면 캡처·화면 녹화·그리기·칠판·화면 확대·클립보드 붙이기·타이머), 공통(파일·저장·단축키·일반), 하단(사용 설명서·정보)으로 체계를 재구성하고 Studio Graphite 톤과 5단계 글자 스케일(`보통 14px` / `크게 +2px`)을 도입했습니다.
- **캡처·녹화 화질·해상도 커스터마이징**: 파일 저장 형식(PNG·JPG·WebP), 저장 화질(선명하게·균형·가볍게), 고해상도 화면 저장 크기(원본·1×), 녹화 화질·최대 해상도(원본·1080p·720p)·프레임률(30/60fps) 설정을 제공합니다.
- **실사진 기반 사용 설명서 9종 고도화**: 3×3 실사진 가이드 카드와 인페이지 상세 뷰(흐름 다이어그램·단계별 설명·팁·바로 써보기·Esc 목록 복귀) 및 빠른 문제 해결 바로가기를 제공합니다.
- **클립보드 붙이기·타이머·판서 UX 개선**: 7종 클립보드 붙이기 스타일 미리보기, 타이머 4종 시계 디자인·글꼴·배치·사운드 세부 설정(19항목), 8색 펜 스워치와 10종 칠판 실물 선택기, 그룹 접기·검색 50+ 항목 점프·강조를 적용했습니다.

---

## 3. Release Notes (English)

### What's Changed (v1.0.0 → 1.1.0)

- **Settings v5 Redesign (11 tabs across 3 sections)**: Reorganized into Features (Screen Capture, Screen Recording, Draw & Board, Zoom, Clipboard Pin, Timer), Common (Files & Storage, Shortcuts, General), and Footer (User Guide, About) with Studio Graphite surfaces and a Normal (14px) / Large (+2px) text scale toggle.
- **Image & Video Output Quality Controls**: Configure saved capture format (PNG/JPG/WebP), quality preset, HiDPI 1× scale, and recording quality, maximum resolution (Original/1080p/720p), and frame rate (30/60fps).
- **Photo-Backed User Guide (9 interactive guides)**: 3×3 illustrated card grid with in-page detail views (workflow diagram, numbered steps, tips, try-it actions, Esc to go back) plus quick troubleshooting links.
- **Pin, Timer & Draw/Board Polish**: Live 7-theme pin preview, 19 structured timer customization controls, 8-swatch pen palette, 10-template board picker, collapsible shortcut groups, and 50+ searchable settings with jump highlighting.
