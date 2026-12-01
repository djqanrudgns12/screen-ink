# Microsoft Store 등록 자료 (`D4`)

- **작성·최신화**: 2026-12-01 (초안 2026-11-26)
- **대상 버전**: `1.6.0.0` (Windows Store MSIX, `MsixStore`)
- **제출 형태**: Microsoft Partner Center 각 언어(`한국어`, `English`) 칸에 그대로 복사·붙여 넣기
- **스토어 식별자 (`D1` 예약 완료)**: StoreID `9P6TXTXNCL95` · Identity `C9149C5D.ShookShok` · Publisher `CN=74815938-7ED7-44A4-A603-141D018D38FA` · 개인정보 URL `https://ink.ssamuniverse.com/privacy/`

---

## 0. Microsoft Store 공식 요구 사항 표 (Microsoft Learn 원문 확인)

2026-11-29 기준 Microsoft Learn 공식 문서 원문을 조회해 확인한 제한입니다.

| 항목 | 필수 여부 | 공식 제한·규칙 | 출처 URL |
|---|---|---|---|
| **앱 이름 (`Product name`)** | 필수(예약) | 최대 **256자** (가변 폭 글꼴 환경에서 잘리지 않게 짧게 권장) | `https://learn.microsoft.com/en-us/windows/apps/publish/publish-your-app/msix/reserve-your-apps-name` |
| **짧은 제목 (`Short title`)** | 선택 | 최대 **50자** (주로 Xbox 등 좁은 영역용) | `https://learn.microsoft.com/en-us/windows/apps/publish/publish-your-app/msix/add-and-edit-store-listing-info` |
| **짧은 설명 (`Short description`)** | 선택(권장) | 최대 **1,000자** (일부 화면에서 앞 **270자**만 노출 후 더 보기 링크 → **270자 이내 권장**) | `https://learn.microsoft.com/en-us/windows/apps/publish/publish-your-app/msix/add-and-edit-store-listing-info` |
| **설명 (`Description`)** | **필수** | 평문(plain text) 최대 **10,000자** · **HTML·코드·URL 입력 금지** | `https://learn.microsoft.com/en-us/windows/apps/publish/publish-your-app/msix/add-and-edit-store-listing-info` |
| **이번 버전의 새 기능 (`What's new in this version`)** | 업데이트 시 | **첫 제출 시에는 비워 둠** · 업데이트 제출 시 최대 **1,500자** | `https://learn.microsoft.com/en-us/windows/apps/publish/publish-your-app/msix/add-and-edit-store-listing-info` |
| **제품 기능 (`Product features`)** | 선택 | 최대 **20개** · 항목당 최대 **200자** (스토어가 글머리 기호를 자동 표시하므로 직접 넣지 않음) | `https://learn.microsoft.com/en-us/windows/apps/publish/publish-your-app/msix/add-and-edit-store-listing-info` |
| **추가 시스템 요구 사항** | 선택 | 최소·권장 각 최대 **11개** · 항목당 최대 **200자** (불릿 없이 입력) | `https://learn.microsoft.com/en-us/windows/apps/publish/publish-your-app/msix/add-and-edit-store-listing-info` |
| **검색어 (`Keywords` / `Search terms`)** | 선택 | 최대 **7개** · 항목당 최대 **40자** · 전체 고유 단어 합계 **21단어 이내** *(MSIX 안내 페이지에 수치가 없어 MSI/EXE 공식 제출 표 기준 인용 — Partner Center 제출 화면에서 재확인)* | `https://learn.microsoft.com/en-us/windows/apps/publish/publish-your-app/msi/create-app-submission` |
| **저작권·상표 (`Copyright and trademark info`)** | 선택 | 최대 **200자** | `https://learn.microsoft.com/en-us/windows/apps/publish/publish-your-app/msi/create-app-submission` |
| **추가 사용 조건 (`Additional license terms`)** | 선택 | 최대 **10,000자** | `https://learn.microsoft.com/en-us/windows/apps/publish/publish-your-app/msi/create-app-submission` |
| **인증 담당자 메모 (`Notes for certification`)** | 권장 | 최대 **2,000자** (`runFullTrust` 등 제한 기능 사유 및 시험 방법 기재) | `https://learn.microsoft.com/en-us/windows/apps/publish/publish-your-app/msi/create-app-submission` |
| **스크린숏 (`Screenshots`)** | **필수** | `.png`, **50 MB 미만**, 최소 **1장** 필수 · 데스크톱 최대 **10장**(최소 **4장** 권장, FAQ **5~8장** 권장), 데스크톱 **1366×768 px 이상 ~ 3840×2160 px(4K)**, 캡션 최대 **200자**, 핵심 요소는 **위 2/3** 배치, 언어별 업로드 | `https://learn.microsoft.com/en-us/windows/apps/publish/publish-your-app/msix/screenshots-and-images` |
| **스토어 로고 (`Store logos`)** | 권장 | `.png`, **50 MB 이하** · 앱용 **`1:1 App tile icon` 300×300 px**(강력 권장, 업로드 시 패키지 아이콘보다 우선) · **`16:9 Super hero art` 1920×1080 또는 3840×2160 px**(권장, 텍스트·앱 UI 금지) · *(`2:3 Poster` 720×1080/1440×2160 및 `1:1 Box` 1080×1080/2160×2160은 게임용이며 앱 미적용)* | `https://learn.microsoft.com/en-us/windows/apps/publish/publish-your-app/msix/screenshots-and-images` |
| **개인정보 처리방침 (`Privacy policy`)** | **조건부 필수** | `Desktop Bridge` / `Win32`(`runFullTrust`)처럼 개인정보 접근 가능 권한을 선언한 앱은 **반드시 URL 또는 본문 제출** | `https://learn.microsoft.com/en-us/windows/apps/publish/publish-your-app/msix/support-info` · `https://learn.microsoft.com/en-us/windows/apps/publish/store-policies` (§10.5) |

### 제출 전 점검 원칙

1. **실제 구현 기능 일치(Store 정책 §10.1)**: 아래 문구와 기능 목록은 0.3.2/0.4.0 기준으로 실제 구현된 기능만 적었으며, 미구현 기능(스크롤 캡처·OCR 등)은 포함하지 않았습니다.
2. **스크린숏 개인정보 0**: 학생 이름·성적·메신저·실제 업무 파일·작업 표시줄 알림·개인 바탕 화면이 노출되지 않도록 시험 HTML과 빈 메모장만 띄우고 촬영합니다(§4).
3. **게시자 표시 이름**: Partner Center 계정 등록 시 **`찰떡쌤`**으로 설정합니다(진척 `D1` 메모; 등록 후 변경 제약이 있으므로 처음부터 정확히 입력).
4. **패키지 버전**: 스토어 MSIX `AppxManifest.xml`의 네 번째 버전 자리는 반드시 `0`이어야 합니다(예: `0.4.0.0`, `scripts/package-msix.ps1` 자동 검증).

---

## 1. 기본 정보 (App properties · Availability · Store logos)

| 칸 | 값 |
|---|---|
| 게시자 표시 이름 | **`찰떡쌤`** (계정 등록 시 입력) |
| 앱 이름 (예약) | 한국어: **`슉쇽`** · 영어: **`ShookShok`** |
| 패키지 식별자 | `C9149C5D.ShookShok` (StoreID `9P6TXTXNCL95`) |
| 가격 | 무료 (`Free`) |
| 시장 | 모든 시장 (대한민국 포함) |
| 범주 / 보조 범주 | 생산성 (`Productivity`) · 보조 범주 교육 (`Education`) *(하위 범주는 제출 화면에서 선택)* |
| 개인정보 처리방침 (개인정보 접근 여부) | **개인정보 수집 없음** (`runFullTrust` 앱 요건 및 선택적 익명 기능 통계 안내를 포함한 공개 정책 URL 제출) |
| 개인정보 처리방침 URL (한국어) | `https://ink.ssamuniverse.com/privacy/` |
| 개인정보 처리방침 URL (영어) | `https://ink.ssamuniverse.com/privacy/#en` |
| 웹사이트 (`Website`) | `https://github.com/djqanrudgns12/screen-ink` |
| 지원 연락처 (`Support contact info`) | `https://github.com/djqanrudgns12/screen-ink/issues` |
| 저작권·상표 (`Copyright and trademark info`) | `© 2026 찰떡쌤. MIT License.` (26자) |
| 추가 사용 조건 (`Additional license terms`) | 비움 (MIT 라이선스는 저장소 `LICENSE` 파일 참조) |
| 시스템 요구 사항 | 최소: Windows 10 버전 2004(빌드 19041) 이상, x64, 키보드·마우스 / 권장: Windows 11, 다중·혼합 배율 모니터 지원 |
| 제품 선언 (`Product declarations`) | "접근성 지침 시험 통과" 체크 안 함 · "대체 드라이브에 설치 허용" 체크 |

> **개인정보 처리방침 URL 참고**: 위 GitHub 주소는 공개 저장소 `main` 브랜치 기준입니다. Partner Center 제출 전 `feat/foundation`의 `docs/store/privacy-policy.{ko,en}.md`가 `main`에 반영되어 브라우저에서 `200 OK`로 열리는지 확인합니다. (향후 `https://ink.ssamuniverse.com/` 운영 시 해당 도메인으로 교체 가능)

### 1.1 스토어 로고 및 패키지 자산 목록

| 구분 | 파일 경로 | 해상도 | 용도 |
|---|---|---:|---|
| **스토어 목록 업로드용** (`scripts/store-assets.mjs` 생성) | `docs/store/assets/store-tile-300x300.png` | 300×300 px | `1:1 App tile icon` (강력 권장, 패키지 아이콘보다 우선 표시) |
| **스토어 목록 업로드용** (`scripts/store-assets.mjs` 생성) | `docs/store/assets/store-hero-1920x1080.png` | 1920×1080 px | `16:9 Super hero art` (Windows 10/11 권장, 텍스트·UI 없음) |
| **MSIX 패키지 내장 자산** (`msix-packaging.md` 복사) | `apps/screen-ink/src-tauri/icons/StoreLogo.png` | 50×50 px | 매니페스트 `<Logo>` |
| **MSIX 패키지 내장 자산** (`msix-packaging.md` 복사) | `apps/screen-ink/src-tauri/icons/Square44x44Logo.png` | 44×44 px | 앱 목록·작업 표시줄 타일 |
| **MSIX 패키지 내장 자산** (`msix-packaging.md` 복사) | `apps/screen-ink/src-tauri/icons/Square71x71Logo.png` | 71×71 px | 시작 메뉴 작은 타일 |
| **MSIX 패키지 내장 자산** (`msix-packaging.md` 복사) | `apps/screen-ink/src-tauri/icons/Square150x150Logo.png` | 150×150 px | 시작 메뉴 중간 타일 |

---

## 2. 한국어 스토어 등록 정보 (`ko-KR`)

### 2.0 짧은 설명 (`Short description`, 94자 / 권장 270자 · 최대 1,000자)

```text
단축키 한 번으로 화면을 똑똑하게 캡처하고, 크게 확대하고, 그 위에 바로 그리는 발표·수업용 도구입니다. 계정 없이 동작하며 어떤 개인정보도 모으지 않습니다.
```

### 2.1 설명 (`Description`, 1,147자 / 최대 10,000자 · URL/HTML 없음)

```text
슉쇽은 교실에서 화면을 보여 주며 수업하거나 발표하는 분들을 위해 만든 가벼운 데스크톱 도구입니다. 작업 표시줄에 조용히 상주하다가 단축키 한 번이면 화면을 똑똑하게 캡처하고, 필요한 곳을 실시간으로 확대하며, 그 위에 바로 그릴 수 있습니다.

■ 똑똑한 범위 캡처와 화면 주석 (F1)
F1을 누르고 마우스를 올리면 커서 아래의 표, 그림, 단추, 창을 알아서 찾아 강조합니다. 마우스 휠로 더 큰 묶음이나 더 작은 요소로 범위를 쉽게 오갈 수 있고, 직접 드래그할 때는 창과 화면 경계에 자동으로 맞춰집니다. 범위를 정한 뒤에는 바로 복사·저장하거나, 사각형·화살표·펜·형광펜·모자이크·글자 도구로 표시하고 화면 위에 고정(핀)해 둘 수 있습니다. 단색 영역을 잡으면 색 코드(HEX)도 바로 복사할 수 있습니다.

■ 가려진 창 캡처와 화면 녹화 (F2 · F3)
F2를 누르면 다른 창에 일부 가려진 창도 그 창만 깨끗하게 캡처합니다. F3을 누르면 고른 범위나 모니터 전체를 MP4 영상으로 녹화하며, 녹화 중 안내 막대와 테두리 표시는 결과 영상에 찍히지 않습니다.

■ 화면 위 그리기 · 실시간 확대 · 10종 칠판 · 교실 타이머 (Alt+1 · Alt+2 · Alt+3)
프레젠테이션 중에도 Alt+1로 화면을 멈추고 펜·형광펜·도형·글자로 바로 설명할 수 있으며, 마우스 휠로 원하는 곳을 선명하게 확대할 수 있습니다. Alt+2는 움직이는 화면과 영상을 커서에 맞춰 실시간으로 확대하고 클릭 한 번으로 바로 판서로 이어갑니다. Alt+3은 화이트보드·바둑판·줄노트·녹색/검정 칠판·청사진 등 10종 칠판을 열어 배경 명도에 맞는 펜 색을 자동으로 골라 주며, 4종 디자인 교실 타이머와 7종 클립보드 붙이기 테마(Alt+5·6), 창 항상 위 고정(Alt+Shift+D)도 함께 지원합니다.

■ 학교·교실 컴퓨터와 맞춤 화질에 맞춘 설계
설정창에서 캡처 파일 형식(PNG·JPG·WebP)·화질·HiDPI 1× 저장과 녹화 화질·해상도(원본·1080p·720p)를 자유롭게 정할 수 있습니다. 전역 단축키와 모드 안 단축키를 모두 원하는 키로 바꿀 수 있고, 다른 프로그램과 키가 겹치면 미리 알려 주며 단축키 안내표 PDF 저장과 실사진 사용 설명서 9종도 제공합니다. 한국어와 영어를 재시작 없이 바로 전환할 수 있으며, 배율이 서로 다른 듀얼 모니터에서도 정확하게 동작합니다.

■ 개인정보를 모으지 않는 무료 오픈소스
계정 로그인이나 광고가 전혀 없습니다. 캡처한 그림과 녹화 영상은 사용자의 컴퓨터와 클립보드에만 남으며, 진단 기록 파일에도 다른 앱의 창 제목이나 개인 파일 이름을 남기지 않습니다. 품질 개선을 위한 익명 도구 사용 횟수 통계는 설정에서 언제든 끄거나 최근 전송 내역 20건을 직접 확인할 수 있습니다. MIT 라이선스로 공개된 무료 오픈소스 프로그램입니다.
```

### 2.2 제품 기능 (`Product features`, 18개 / 최대 20개 · 항목당 200자 이내 · 글머리 기호 없음)

```text
F1 한 번으로 커서 아래 표·그림·단추·창을 자동 인식하고 휠로 범위 크기 조절
직접 드래그 시 창과 화면 경계에 자동 맞춤 및 방향키 1px 미세 조정
캡처 확정 뒤 사각형·타원·화살표·펜·형광펜·모자이크·글자 주석과 화면에 고정(핀)
7종 클립보드 붙이기 테마와 전역 핀 숨기기·보이기(Alt+5·Alt+6) 지원
캡처 형식(PNG·JPG·WebP)·화질·1× 배율 및 녹화 화질·해상도(1080p/720p)·프레임률 설정
단색 영역을 캡처하면 결과 안내에서 HEX 색 코드 원클릭 복사
F2로 가려진 창까지 투명 모서리 PNG로 캡처하고 결과 카드에서 즉시 재저장·복사
F3으로 지정 범위 또는 모니터 전체를 MP4(H.264)로 녹화(안내 UI 미노출)
Alt+1 화면 위 그리기 모드에서 마우스 휠 확대와 직전 그리기 다시 열기(Alt+Shift+1)
Alt+2 움직이는 화면·영상을 커서를 따라 실시간 선명 확대(최대 8배) 및 클릭 판서 전환
Alt+3 10종 실물 질감 칠판(화이트보드·노트·칠판·청사진)과 자동 고대비 펜 색상 추천
4종 디자인 교실 타이머(어퍼처·플립·버니어·스위스)와 정밀 알림음·다중 창 지원
Alt+Shift+D로 지금 보고 있는 창을 항상 맨 위에 고정(Windows)
11개 탭 설정창과 큰 글자 모드(+2px)·50개 이상 설정 검색·실사진 사용 설명서 9종
전역·모드 안 단축키 맞춤 설정, 겹침 경고 및 단축키 요약 PDF 저장
배율이 서로 다른 듀얼 모니터(예: 4K 200% + FHD 100%) 정확 지원
한국어·영어 즉시 전환 및 밝게·어둡게·기기 설정 테마 자동 반영
계정·광고·개인정보 수집 없음(익명 사용 통계는 설정에서 언제든 끄기 및 전송 내역 확인 가능)
```

### 2.3 이번 버전의 새 기능 (`What's new in this version`, 1.6.0.0 업데이트 시 붙여 넣기용)

```text
1.6.0 주요 업데이트 내용입니다.

- 클립보드 핀 8방향 자유 리사이즈: Alt+5로 띄운 이미지·텍스트·색상 핀의 네 변과 모서리를 끌어 크기를 자유롭게 조절할 수 있습니다. 기본 비율 고정에 더해 드래그 중 Shift 키로 자유 비율 늘리기, 100% 자석 스냅, 테두리 더블클릭 또는 0/1 키 복원을 지원합니다.
- 원본 이미지 화질 보존 파이프라인: 축소 표시에는 Lanczos3 고품질 리샘플링을 적용하면서도 원본 무손실 버퍼를 그대로 보존해 복사·저장 시 화질 저하를 막습니다.
- 텍스트 핀 외부 플로팅 서식 팝업: 텍스트 블록을 선택하거나 [Aa] 버튼을 누르면 노트 본문을 가리지 않고 카드 바깥쪽으로 독립 서식 팝업이 열려 글꼴·글자 크기(10~96px)·굵게·기울임·밑줄·취소선·글자색·형광펜·정렬·줄간격을 50단계 실행 취소와 함께 편집할 수 있습니다.
- 모서리 연동 벡터 글자 크기: 텍스트 핀 모서리를 드래그하면 카드 크기와 함께 글자 크기도 선명하게 비례 조절됩니다.
- 6단계 시작 마법사 2.0: 처음 설치 시 1회만 열리는 시작 마법사 창에서 실사진을 보며 언어·테마·캡처·판서/칠판/확대·붙이기/타이머 기본값과 단축키 묶음·8개 핵심 키를 바로 맞추고 5초 첫 캡처 체험까지 완료할 수 있습니다(설정 › 사용 설명서에서 언제든 다시 열기 지원, 업데이트 시 자동 재표시 없음).
- 설정창 v6.1 Studio Craft 및 저장소·Shader v3 개선: 11개 전 탭에 스쿼클 페이지 헤더와 Lucide 섹션 아이콘, 2줄 고정 정렬과 인셋 구분선, 간결한 안내 문구, 저장 공간 통계·파일명 템플릿 개선을 적용하고 1.5.1의 Shader v3 선명 확대도 그대로 이어집니다.
```

### 2.4 검색어 (`Keywords`, 7개 / 각 40자 이내 / 전체 고유 단어 8개 ≤ 21개)

`화면 캡처` · `스크린샷` · `캡처 도구` · `화면 그리기` · `화면 확대` · `칠판` · `발표 도구`

---

## 3. English Store Listing (`en-US`)

### 3.0 Short description (156 chars / recommended ≤ 270 · max 1,000)

```text
Smart screen capture, live magnification, and on-screen drawing built for teachers and presenters. Core features work offline with no accounts and no personal data collected.
```

### 3.1 Description (2,123 chars / max 10,000 · plain text, no URLs/HTML)

```text
ShookShok is a lightweight desktop tool built for teachers and presenters who share their screen. Sitting quietly in the notification area, it lets you capture smart UI regions, zoom into live content, and draw directly over your screen with quick keyboard shortcuts.

■ Smart Region Capture and Annotations (F1)
Press F1 and hover over any window to highlight tables, images, buttons, or panels under your cursor. Scroll the mouse wheel to step up to parent containers or down to smaller elements, or drag freely with automatic edge snapping and 1px arrow-key nudging. After selecting an area, copy or save it right away, add shapes, arrows, pen, highlighter, mosaic blur, or text annotations, or pin the capture floating above other windows. Single-color selections also offer one-click HEX color copying.

■ Window Capture and Screen Recording (F2 · F3)
Press F2 to capture a single window cleanly—even parts covered by other windows—with transparent rounded corners. Press F3 to record a selected area or an entire monitor as an MP4 video while keeping ShookShok's own recording frame and status pill excluded from the video.

■ Screen Drawing, Live Magnifier, 10-Style Whiteboard & Classroom Timer (Alt+1 · Alt+2 · Alt+3)
Press Alt+1 during any presentation to freeze the monitor, draw with pens, highlighters, shapes, and text, and zoom in crisply with the mouse wheel. Press Alt+2 to magnify moving screens and videos live around your cursor and transition straight into screen drawing in one click. Press Alt+3 to open 10 realistic whiteboard, grid/ruled paper, green/black chalkboard, and blueprint surfaces with smart auto-contrast ink suggestions, alongside 4 classroom timer faces, 7 clipboard pin themes (Alt+5/6), and always-on-top pinning (Alt+Shift+D).

■ Built for Classrooms, Custom Quality & Multi-Monitor Setups
Choose capture formats (PNG, JPG, WebP), compression quality, 1x HiDPI scale, and recording resolution/FPS directly in Settings. Customize all global and in-mode shortcuts with conflict detection, export a printable PDF cheat sheet, switch between Korean and English instantly, use the large-text UI toggle and 9 illustrated guides, and work accurately across mixed-DPI dual monitors.

■ Private, Offline-First, and Open Source
ShookShok has no accounts and no ads. Captures and recordings stay on your clipboard or local folder, diagnostic logs never record window titles or personal file names, and optional anonymous feature usage counters can be disabled or inspected anytime in Settings. The project is free open-source software under the MIT License.
```

### 3.2 Product features (17 items / max 20 · ≤ 200 chars each · no bullets)

```text
Press F1 to automatically detect tables, images, buttons, and windows under the cursor
Scroll the mouse wheel to widen or narrow the detected capture area
Snap manually dragged selections to window edges and nudge by 1px with arrow keys
Annotate captures with rectangles, ellipses, arrows, pen, highlighter, mosaic, and text
Pin captured regions on top with 7 customizable themes and global show/hide (Alt+5/6)
Customize capture format (PNG/JPG/WebP), quality, HiDPI 1x scale, and MP4 resolution/FPS
Copy single-color regions as HEX codes in one click from the preview toast
Press F2 to capture a clean window PNG including occluded areas and rounded corners
Press F3 to record a region or monitor as MP4 (H.264) without recording ShookShok UI
Press Alt+1 to draw on the frozen screen with crisp zoom and restore the last drawing
Press Alt+2 for sharp 1x to 8x live magnification following your cursor with click-to-draw
Press Alt+3 for 10 realistic board templates with smart auto-contrast ink color selection
Launch 4 classroom timer faces with precision lookahead audio and capture exclusion
Press Alt+Shift+D to pin or unpin the active window always on top on Windows
Explore 11-tab Settings with large text mode, full search, and 9 photo-backed user guides
Customize shortcuts with conflict warnings and export a reference PDF across mixed-DPI displays
Works offline with no accounts, no ads, and inspectable opt-out anonymous feature counters in Settings
```

### 3.3 What's new in this version (1.6.0.0 submission text)

```text
What's new in ShookShok 1.6.0:

- 8-direction resize for clipboard pins (Alt+5): Resize pinned images, text notes, and color swatches from any edge or corner with default aspect-ratio lock, live Shift free-aspect stretching, 100% magnetic snapping, and double-click or 0/1 key reset.
- Lossless image quality preservation: Applies Lanczos3 downsampling for crisp scaled previews while keeping the original lossless image buffer untouched for copy and save actions.
- External floating formatting toolbar for text pins: Select any text range or click [Aa] to open a companion formatting popup outside the note card without covering your text—adjust font family, size (10-96px), bold, italic, underline, strikethrough, colors, highlight, alignment, and line height with 50-step Undo/Redo.
- Corner vector font scaling: Dragging a text note corner smoothly scales text size along with the card while keeping characters sharp.
- 6-step First-Run Setup Wizard: Configure language, theme, capture/recording, drawing/whiteboard/zoom, pins/timers, preset layouts, and inline 8-key shortcuts with a 5-second capture demo on first install (reopen anytime in Settings › User Guide without popping back up on updates).
- Settings Window v6.1 Studio Craft, storage & Shader v3 enhancements: Brings squircle page headers, Lucide section icons, aligned 2-line rows with inset dividers, concise copy, storage usage stats, and filename template improvements alongside 1.5.1's Shader v3 crisp magnification.
```

### 3.4 Keywords (7 terms / max 40 chars each / 9 unique words ≤ 21)

`screen capture` · `screenshot` · `snipping tool` · `screen draw` · `magnifier` · `whiteboard` · `presentation`

---

## 4. 스크린숏 목록 (한국어 6장 · 영어 6장)

### 공통 규격 및 개인정보 보호 원칙

- **파일 형식·해상도**: `.png`, **1920×1080 px** (16:9, 공식 최소 1366×768 이상 · 50 MB 미만).
- **구도 원칙**: Store 화면 하단 1/3에 제목·오버레이가 겹칠 수 있으므로, **핵심 UI(강조 영역·도구 막대·설정 창 본문)는 화면 위쪽 2/3(Y = 0~720 px) 안에 들어가게 배치**합니다.
- **개인정보 0 원칙**:
  - 띄우는 시험 내용: 저장소의 개인정보 없는 로컬 시험 HTML(`bench/recog/pages/rb01.html`, `bench/recog/pages/rb14.html`) 및 Windows 메모장 빈 문서(또는 예시 2줄 `"가나다 Abc 123"` / `"Hello ShookShok 123"`)만 사용합니다.
  - 작업 표시줄 자동 숨김 또는 깔끔한 상태 유지(알림 배지·개인 파일·계정명 `rudgn`/`rudgnswh12`·브라우저 북마크·실제 주소창 노출 금지).
  - 앱 내 언어 전환(**설정 › 일반 › 언어**: `한국어` / `English`)으로 한국어 6장 → 영어 6장 순서로 촬영합니다.

### 촬영 목록 및 순서 (`docs/store/screenshots/{ko,en}/`)

| 순서 | 파일명 | 화면 크기 | 띄울 시험 내용 | 장면 및 핵심 시각 요소 | 캡션 (한국어, 200자 이내) | Caption (English, ≤ 200 chars) |
|---:|---|---|---|---|---|---|
| 1 | `01-smart-capture.png` | 1920×1080 | `bench/recog/pages/rb01.html` (브라우저 F11 전체 화면 또는 100% 깔끔한 창) | **F1 스마트 캡처**: 표 또는 카드 위에 커서를 올려 주황 1.5 px 테두리 + 네 귀 꺾쇠 + 확대경이 보임 | `F1을 누르고 마우스를 올리면 표·그림·단추를 알아서 찾아 강조합니다.` | `Press F1 and hover to automatically highlight tables, images, and buttons.` |
| 2 | `02-capture-annotate.png` | 1920×1080 | `bench/recog/pages/rb01.html` | **F1 캡처 확정 + 주석 도구 막대**: 카드/표 영역을 확정한 뒤 범위 안에 사각형·화살표·형광펜 주석을 그리고 아래에 유리 알약 툴바가 보임 | `캡처한 범위 위에 도형·화살표·형광펜·모자이크를 바로 표시하고 복사합니다.` | `Annotate selected captures with shapes, arrows, highlighter, and mosaic blur.` |
| 3 | `03-screen-draw.png` | 1920×1080 | `bench/recog/pages/rb14.html` | **Alt+1 화면 위 그리기 + 휠 확대**: 차트·도표 화면을 휠로 1.75배 확대하고 빨간 펜·화살표로 강조한 상태와 아래 그리기 막대 | `수업 자료 위에서 Alt+1로 화면을 멈추고 확대하며 바로 필기할 수 있습니다.` | `Freeze the screen with Alt+1, zoom in with the wheel, and draw right on top.` |
| 4 | `04-whiteboard.png` | 1920×1080 | 배경 없음 (Alt+3 칠판 자체가 전체 화면) | **Alt+3 칠판 + 색·굵기 패널**: 흰색 또는 검은색 칠판에 도형·펜·예시 텍스트(`물의 순환 예시` / `Water Cycle Example`)와 하단 도구 막대·색 패널 | `Alt+3으로 빈 칠판을 열어 여러 쪽을 오가며 깔끔하게 판서할 수 있습니다.` | `Open a multi-page white or dark board with Alt+3 for clean explanations.` |
| 5 | `05-live-zoom.png` | 1920×1080 | `bench/recog/pages/rb01.html` + 메모장 예시 1줄 | **Alt+2 실시간 확대**: 움직이는 화면의 표·글자 부분을 2배로 선명하게 실시간 확대한 화면 *(참고: `ink-zoom-hud`·`ink-island`는 캡처 제외 창이므로 확대된 화면 대비와 선명도 중심으로 촬영)* | `Alt+2로 움직이는 화면과 영상을 커서에 맞춰 최대 8배까지 실시간 확대합니다.` | `Magnify live screens and videos up to 8x following your cursor with Alt+2.` |
| 6 | `06-settings-shortcuts.png` | 1920×1080 | 단색 배경(예: `#f3f4f6` HTML 전체 화면) 위 설정 창(900×600) 중앙 위쪽 배치 | **설정 › 단축키 (900×600)**: 사이드바와 전역·화면 안 단축키 59칸 목록이 깔끔하게 보임 | `59개 단축키를 원하는 키로 바꾸고 겹침을 바로 확인하며 PDF로도 저장합니다.` | `Customize all 59 shortcuts with conflict detection and export a PDF guide.` |

---

## 5. 연령 등급 (IARC 설문 답안)

| 질문 갈래 | 답 |
|---|---|
| 폭력·공포·성적 내용·욕설·약물·도박 | 없음 |
| 사용자끼리 대화·콘텐츠 공유 | 없음 |
| 사용자 위치 공유 | 없음 |
| 디지털 상품 구매 | 없음 |
| 제한 없는 인터넷 접근(브라우저 기능) | 없음 |
| 개인정보 수집 | 없음 |

예상 등급: **전체 이용가** (GRAC 전체 · PEGI 3 · ESRB Everyone). 실제 등급은 IARC 설문 제출 후 부여됩니다.

---

## 6. 인증 담당자에게 남기는 말 (`Notes for certification`, 영어, 최대 2,000자)

```text
ShookShok is an offline-first Win32 desktop app (Tauri 2 + WebView2) packaged as MSIX for presenters and teachers. It declares internetClient, runFullTrust, graphicsCaptureWithoutBorder, graphicsCaptureProgrammatic, and windows.startupTask (ShookshokStartup) because it:
1. Registers user-customizable global hotkeys (RegisterHotKey) such as F1/F2/F3 and Alt+1/2/3/Alt+Shift+D;
2. Captures monitors/windows via Windows.Graphics.Capture and Magnification API and renders topmost overlay windows;
3. Reads window bounds and UI Automation / MSAA element bounds under the cursor (rectangles and control types only; no text or window titles are stored or logged);
4. Uses internetClient solely for optional anonymous feature usage statistics.

Privacy & Network Behavior:
- No user accounts, ads, screenshots, text, or window titles collected.
- Opt-out anonymous feature telemetry posts non-identifying tool counts/buckets to our IP-stripping proxy (https://telemetry.ssamuniverse.com/v1/batch) using a random ID rotated daily at midnight KST. Users can disable it or inspect the exact last 20 payloads in Settings > General.
- WebView2 remains locked to a local-only CSP with background networking disabled.
- The Store MSIX build compiles with --features store-build,telemetry (excluding external updater code and making zero external update requests; verified by --check-store-pe and --check-telemetry-binary).

How to test:
1. Launch ShookShok (tray icon + first-run onboarding sheet).
2. Press F1 to capture/annotate, F2 for window capture, Alt+1 to draw, Alt+2 to zoom, Alt+3 for whiteboard. Press Esc to exit.
3. Open Settings from tray > General to toggle Anonymous usage statistics or click View recently sent items.
```

---

## 7. 확인 필요 / 사람 몫 체크리스트 (`D1` · `D4` · `D5` · `D6`)

- **계정·예약 (`D1`)**: Partner Center 개발자 계정 신분증 인증 완료, 게시자 표시 이름 **`찰떡쌤`** 설정, 앱 이름 한국어 `슉쇽` · 영어 `ShookShok` 예약.
- **개인정보 처리방침 URL 공개 확인**: `feat/foundation`을 `main`에 병합한 뒤 `privacy-policy.ko.md` / `privacy-policy.en.md` GitHub URL이 로그인 없이 열리는지 확인.
- **패키징·로컬 인증 시험 (`D5`)**: Partner Center에서 발급된 `Publisher`(`CN=...`)와 `PackageName`을 `scripts/package-msix.ps1 -Channel store -Verify`에 전달해 무서명 `.msix` 빌드 및 **WACK(Windows App Certification Kit)** 실행.
- **제출 화면 확인**: `Productivity` / `Education` 하위 범주 선택, 검색어(Keywords) 7개 입력 시 한도 재확인, 제한 기능(`runFullTrust`) 승인 사유 입력란 노출 시 §6 문구 입력.
- **최종 제출 및 설치 확인 (`D5` · `D6`)**: 스크린숏(§4, W34 산출물)과 로고(`docs/store/assets/store-tile-300x300.png`, `store-hero-1920x1080.png`) 업로드 후 제출, 통과 후 `winget install <StoreID> --source msstore` 실기 확인.
