# 슉쇽(ShookShok) Microsoft Store 흥행 고도화 (ASO) 전략서

- **작성일**: 2026-11-30
- **대상 제품**: `슉쇽 (ShookShok)` · Product ID `9P6TXTXNCL95` · Package ID `com.ssamuniverse.shookshok`
- **대상 버전**: `1.0.0` (`1.0.0.0` Store MSIX)
- **브랜드·정책 준수 기준**: [docs/brand/README.md](../brand/README.md) · [docs/prd/10-design-system.md](../prd/10-design-system.md) · [Microsoft Store 정책 10.1](https://learn.microsoft.com/en-us/windows/apps/publish/store-policies)

---

## §1. 시장·경쟁·불만·검색어·증거 조사

### 1.1 경쟁 지형 (Microsoft Store 실조회 12개 앱)

2026-11-30 Aside 브라우저로 `apps.microsoft.com` (`ko-KR` / `en-US`) 검색 결과와 각 앱 상세 페이지를 직접 조회해 정리했다. (확인되지 않은 수치는 `미확인`으로 표기.)

| # | 앱 이름 (Store URL) | 제목 구성 | 짧은 설명 / 설명 첫 문장 | 스크린숏 첫 3장 문구·구도 | 가격·광고·인앱결제(IAP) | 평점 · 후기 수 |
|---:|---|---|---|---|---|---|
| 1 | **Snipaste** (`9p1wxpkb68kx`) | 순수 브랜드명 | "Snip & Paste, a new way to boost your productivity!" | 1장만 등록(단축키·화면 고정 데모). 상단 2/3 집중 없이 단일 기능 시연 컷 | 무료 + **PRO 인앱 구입** (단축키 커스터마이즈 등 유료 잠금) | **4.5** · 468개 |
| 2 | **ShareX** (`9nblggh4z1sp`) | 순수 브랜드명 | "ShareX is a free and open source program that lets you capture or record any area of your screen and share it with a single press of a key." | 1~3장 모두 캡처 워크플로우·편집기·설정 UI 원화면(텍스트 배너 없음, 개발자/파워유저 지향) | **무료** · 오픈소스 · 광고/IAP 없음 | **4.4** · 533개 |
| 3 | **Snipping Tool / 캡처 및 스케치** (`9mz95kl8mr0l`) | 순수 기능명 (OS 기본 앱) | "Capture images easily with the new Snipping Tool app on Windows 11." | ① "Capture your screen with ease." ② "Record your screen with audio." ③ "Edit and annotate your screenshots." — **흰/밝은 배경 + 깔끔한 UI + 짧은 동사형 헤드라인** | **무료** (OS 내장) · Windows 11 AI 기능 강조 | **4.0** · 16.6K개 |
| 4 | **Screen Marker and Recorder** (`9n0fw68w0dfw`) | 기능 결합형 제목 | "The most popular annotation tool for Windows. Take notes or draw over any application." *(설명 본문에 🥇·최상급 문구 사용)* | ① 앱 로고 카드 ② "The most popular annotation tool for Windows!" ③ "Many tools!" — 큰 문구 + 툴바 확대 컷 | **무료** · 일부 환경 Media Feature Pack 필요 | **4.4** · 38개 |
| 5 | **Screenshot HD** (`9p22whgtqlg5`) | 일반명 + 수식어 | "Screenshot made simple - Capture screen seamlessly with Snipping Tool!" | 4장(alt 텍스트 없음). 캡처·편집·OCR 결과 카드 나열 | 무료 진입 + **구독($4.99/년) / 평생권($9.99)** — 미결제 시 횟수·워터마크·고해상도 제한 | **4.6** · 1.25K개 |
| 6 | **Screenshot - Screen Capture & OCR** (`9pf2mk4h77f6`) | 키워드 결합형 제목 | "Capture screenshots, scroll long pages, extract text with OCR, annotate and record your screen." | 5장. 스크롤 캡처·OCR·주석·녹화 화면 컷 | 무료 진입 + **월/연 구독·영구 회원권 IAP** (긴 스크린숏 제한) | **4.2** · 3.41K개 |
| 7 | **ScreenToGif** (`9n3sqk8pds8g`) | 순수 브랜드명 | "Screen, webcam, and sketch board recorder with an integrated editor." | 7장(① 통합 UI ② 녹화기 ③ 녹화 중). 순수 앱 UI 화면 | **무료** · 오픈소스 · 광고/IAP 없음 | **4.9** · 111개 |
| 8 | **Beam Lecture Tool** (`9nhzn7ptnp0h`) | 브랜드 + 용도 | "Beam(빔)은 강의·발표·수업을 위한 올인원 화면 도구입니다." | 1장만 등록(트레이·통합 기능 안내) | **무료** · (광고/IAP 표기 미확인) | 미확인 (표기 없음) |
| 9 | **화면 판서 프로그램 - SHARA** (`9nsbk9j07hs4`) | 키워드 + 브랜드 | "어떤 화면 위에든 바로 쓰고 그리는 화면 판서 프로그램." | 6장. 판서·휠 메뉴·커서 강조·확대·화이트보드 기능별 데모 | 무료 시작(14일 Pro 체험) + **SHARA Pro 인앱 구입** | 미확인 (표기 없음) |
| 10 | **준샷(ZunShot) - 스크롤 캡처·OCR 화면 캡처** (`9p3rk3qcbz79`) | 브랜드 + 핵심 기능 키워드 | "화면을 캡처해 바로 주석·모자이크를 넣고 저장하는 가벼운 캡처 도구." | ① "준샷 — 캡처부터 편집까지 한 번에" ② 영역·창·주석 ③ 스크롤 캡처 (기능별 1줄 캡션 + 실제 UI) | 무료 진입 + **주 7장 주석 워터마크 제한** · Pro 월 $2.99 / 연 $14.99 / 영구 $26.99 | 미확인 (표기 없음) |
| 11 | **Microsoft PowerToys** (`xp89dcgq3k6vld`) | 브랜드명 (대형 유틸 묶음) | "Microsoft PowerToys is a set of utilities for power users..." | 6장. 모듈별 기능 카드(FancyZones, Color Picker, ZoomIt 포함) | **무료** · 오픈소스 | **4.4** · 3.64K개 |
| 12 | **Sysinternals Suite** (`9p7knl5rwt25`) | 브랜드명 (IT 도구 묶음) | "Sysinternals Suite is a bundle of the Sysinternals utilities..." *(ZoomIt 포함)* | 1장(단순 목록/브랜드 컷) | **무료** | **4.4** · 180개 |

#### 경쟁 지형 핵심 발견
1. **한국어 Store 검색 지형의 빈틈**: `"화면 판서"` 검색 시 관련 없는 메모·문서 앱이 상위에 섞여 나오고, `"화면 확대"` 검색 시 실제 커서 라이브 줌 도구는 거의 노출되지 않는다. 반면 `"화면 판서 프로그램 - SHARA"`처럼 한국어 용도 키워드를 설명과 메타에 정교하게 넣은 앱만 자동완성에 뜬다.
2. **유료 장벽(Paywall) 피로감**: 상위 검색 앱 상당수(`Screenshot HD`, `Screenshot & OCR`, `준샷`, `SHARA`, `Snipaste PRO`)가 무료로 설치를 유도한 뒤 **주석 횟수 제한·워터마크·단축키 변경·고해상도·확대 기능**을 구독/IAP로 잠근다.
3. **고전 도구의 분절화**: 교사들이 많이 쓰는 도구는 **캡처(`Snipaste`/`PicPick`)**와 **확대·판서(`ZoomIt`)**가 분리돼 있거나(`ZoomIt`은 Sysinternals/PowerToys 대형 묶음 안에 들어가 단독 설치가 번거로움), **화면 확대와 스마트 캡처를 한 단축키 가족(`F1~F3`, `Alt+1~3`)으로 묶은 완전 무료 앱**이 비어 있다.

---

### 1.2 불만 채굴 → 슉쇽 차별점 매핑

웹 검색(Reddit `r/Windows11`·`r/sharex`·`r/windowsapps`, 교사 커뮤니티·리뷰 종합)과 Store 상세 페이지의 제한 사항에서 반복 확인된 불만을 슉쇽의 실측 근거와 연결했다.

| 반복 불만 (사용자 고통) | 경쟁 환경 출처 | 슉쇽의 실제 해결 | 저장소 근거 경로 |
|---|---|---|---|
| **구독·워터마크·PRO 기능 잠금** (단축키 변경, 도형/주석 횟수 제한, 워터마크 삽입) | `Screenshot HD` ($4.99/yr), `준샷` (주 7장 후 워터마크), `Epic Pen` (도형·텍스트 Pro 잠금), `Snipaste` (단축키 커스터마이즈 등 PRO) | **모든 기능 100% 영구 무료·MIT 오픈소스·광고 0·워터마크 0**. 전역·모드 안 단축키 59개 전부 무료 맞춤 설정 | [README.md](../../README.md) · [LICENSE](../../LICENSE) · [docs/shortcuts/README.md](../shortcuts/README.md) |
| **계정 로그인·학교망 차단·개인정보 우려** | `Microsoft Whiteboard` (조직 계정/테넌트 로그인 오류·클라우드 의존), 다수 캡처 앱의 외부 업로드·텔레메트리 | **로그인·계정·광고·통계 0건**. Store MSIX판은 외부 업데이터 코드까지 컴파일 제외해 **외부 네트워크 통신 0건**, 로그에 타 앱 창 제목 비기록 | [docs/store/privacy-policy.ko.md](privacy-policy.ko.md) · [docs/benchmark/2026-11-30-school-pc.md](../benchmark/2026-11-30-school-pc.md) (`S14`) |
| **캡처 지연(0.5~2초)·무거움·학교 저사양 PC 렉** | Windows `Snipping Tool` 오버레이 지연·프로세스 멈춤(`Win+Shift+S`), 웹 래퍼 기반 화이트보드 지연 | 네이티브 Rust + Windows.Graphics.Capture / Magnification API. 학교 PC 표준 계정 실측 **시작 735 ms**, `F1` 진입 **59 ms(p50)**, 10분 대기 CPU **0%**, `Alt+2` **30 fps** | [docs/benchmark/2026-11-30-school-pc.md](../benchmark/2026-11-30-school-pc.md) (`M1`·`M2`·`M3`·`M6`) |
| **혼합 배율(4K + FHD) 듀얼 모니터 흐림·위치 밀림** | `Snipping Tool`·`ShareX`·일부 오버레이의 다중 모니터 100%+150%/200% 배율 경계 밀림·왜곡 | 물리 픽셀 단위 `SelectionFrame` 정합(`R-CAP-30`)으로 4K(200%)+FHD(100%) 경계 드래그 **이음매 0 px** 실측 | [docs/release/notes-0.4.0.md](../release/notes-0.4.0.md) (`S4`·`S10`) · [docs/prd/10-design-system.md](../prd/10-design-system.md) |
| **UI 요소 자동 인식 부정확** (표·카드·웹 요소 안쪽 조각만 잡히거나 창 전체가 잡힘) | 기존 캡처 도구의 웹/캔버스/고배율 UI 경계 누락 | 자체 스마트 캡처 엔진으로 새 화면 2차 100점 **Top-1 85.0% · Top-3 92.0% · 경계 오차 0.28 px**, 287점 **94.8%**, 370점 대조 **94.3% vs 58.1%** | [docs/release/notes-0.4.0.md](../release/notes-0.4.0.md) · [docs/benchmark/2026-11-28-snipaste.md](../benchmark/2026-11-28-snipaste.md) · [docs/benchmark/2026-11-29-holdout2.md](../benchmark/2026-11-29-holdout2.md) |
| **수업 중 여러 앱(캡처+확대+판서+칠판) 번갈아 켜는 번거로움 및 단축키 충돌** | 교사들이 캡처·판서·칠판을 별도 프로그램 2~3개로 조합해 사용하며 키 충돌 발생 | `F1~F3`(캡처·녹화) + `Alt+1~3`(판서·실시간 확대·칠판) + `Alt+Shift+D`(창 고정)를 한 앱에 통합, 타 앱 단축키 충돌 감지·PDF 치트시트 제공 | [docs/shortcuts/README.md](../shortcuts/README.md) · [docs/release/notes-1.0.0.md](../release/notes-1.0.0.md) |
| **학교·공용 PC 관리자 권한(UAC) 설치 불가** | 일반 설치기에서 관리자 암호 요구로 교실 PC 설치 좌절 | Store MSIX는 **사용자 단위(per-user) 설치**라 관리자 권한 없이 설치되며 제거 시 데이터까지 깔끔히 정리됨 *(Store 차단 PC용 포터블/NSIS `currentUser`도 별도 제공)* | [docs/prd/11-distribution.md](../prd/11-distribution.md) (`§3`) · [docs/store/privacy-policy.ko.md](privacy-policy.ko.md) (`§5`) |

---

### 1.3 검색어 조사 (ko 30개 · en 30개)

출처 구분: `Store 자동완성` (2026-11-30 Aside 실측), `웹/커뮤니티` (교사 검색어·웹 검색), `스토어 제목/기능` (경쟁 앱 메타).
의도 구분: `도구형` (바로 설치하려는 실사용 키워드), `정보형` (방법·추천을 찾는 탐색 키워드).
※ Microsoft Store 정책 10.1.3에 따라 "무료", "free" 등 가격 용어는 최종 Store 검색어(Keywords) 7칸에서는 제외한다.

#### 한국어 후보 30개 (`ko-KR`)

| # | 검색어 | 출처 | 의도 | 경쟁 강도 | 비고 / 채택 |
|---:|---|---|---|---|---|
| 1 | `화면 캡처` | Store 자동완성 (`화면 `) | 도구형 | 상 | **채택 (핵심 1)** |
| 2 | `화면 판서` | 웹/커뮤니티 (`판서` 자동완성 포함) | 도구형 | 중 | **채택 (핵심 2)** |
| 3 | `화면 확대` | Store 자동완성 (`확대`) | 도구형 | 하 | **채택 (핵심 3 — 블루오션)** |
| 4 | `스크린샷` | Store 자동완성 (`스크린`) | 도구형 | 상 | **채택 (핵심 4)** |
| 5 | `화면 그리기` | 경쟁 앱 기능어·커뮤니티 | 도구형 | 중 | **채택 (핵심 5)** |
| 6 | `화면 녹화` | Store 자동완성 (`화면 `) | 도구형 | 상 | **채택 (핵심 6)** |
| 7 | `수업 발표 칠판` *(또는 `전자칠판`)* | 교사 커뮤니티 결합 구문 | 도구형 | 하 | **채택 후보 7 (`발표 칠판` 조합)** |
| 8 | `캡처 도구` | Store 자동완성 (`캡처`) | 도구형 | 상 | 본문·기능문 반영 |
| 9 | `캡처 및 스케치` | Store 자동완성 (`캡처`) | 도구형 | 상 | Windows 기본 앱 연상어(키워드 제외) |
| 10 | `판서 프로그램` | 웹/커뮤니티·Store 제목(`SHARA`) | 도구형 | 중 | 제목/설명 첫 줄 반영 |
| 11 | `화면 펜` | Store 제목(`Steampen-화면펜`) | 도구형 | 하 | 본문/설명 반영 |
| 12 | `돋보기` | Store 설명(`Beam`·`SHARA`) | 도구형 | 중 | 본문 반영("돋보기·확대") |
| 13 | `화이트보드` | Store 검색어 | 도구형 | 상 | 본문 반영("칠판·화이트보드") |
| 14 | `칠판` | 경쟁 앱 기능어 | 도구형 | 중 | 위 #7 구문에 포함 |
| 15 | `발표 도구` | 교사/발표자 검색어 | 도구형 | 하 | 설명·기능 반영 |
| 16 | `수업 도구` | 교사 커뮤니티 | 도구형 | 하 | 설명 반영 |
| 17 | `화면 주석` | 경쟁 앱(`화면 주석 도구`) | 도구형 | 하 | 설명 반영 |
| 18 | `영역 캡처` | 경쟁 앱 기능어 | 도구형 | 중 | 제품 기능 반영 |
| 19 | `창 캡처` | 경쟁 앱 기능어 | 도구형 | 중 | 제품 기능 반영 |
| 20 | `창 항상 위` | PowerToys 등 유틸 검색 | 도구형 | 하 | 제품 기능 반영 |
| 21 | `모자이크 캡처` | 실무 캡처 니즈 | 도구형 | 하 | 제품 기능 반영 |
| 22 | `확대기` | Store 자동완성 (`확대 기`) | 도구형 | 중 | 본문 참고 |
| 23 | `확대경` | Store 자동완성 (`확대 경`) | 도구형 | 중 | F1 확대경 기능 설명 |
| 24 | `동영상 녹화` | Store 자동완성·검색 | 도구형 | 상 | F3 MP4 설명 |
| 25 | `수업 캡처` | 교사 커뮤니티 | 도구형 | 하 | 설명 반영 |
| 26 | `화면 확대 프로그램` | 교사 커뮤니티·웹 검색 | 정보형 | 하 | 블로그/홍보글 타깃 |
| 27 | `무료 화면 판서 추천` | 교사 커뮤니티 | 정보형 | 하 | 홍보글·사이트 SEO 타깃(스토어 키워드 금지) |
| 28 | `듀얼 모니터 캡처` | Reddit/한국 웹 불편 검색 | 정보형 | 하 | 불만 대응 문구 반영 |
| 29 | `강의 화면 필기` | 강사 커뮤니티 | 도구형 | 하 | 설명 장면 반영 |
| 30 | `단축키 캡처` | 파워유저/직장인 검색 | 도구형 | 중 | 짧은 설명·기능 반영 |

#### 영어 후보 30개 (`en-US`)

| # | 검색어 | 출처 | 의도 | 경쟁 강도 | 비고 / 채택 |
|---:|---|---|---|---|---|
| 1 | `screen capture` | Store 검색/경쟁 제목 | 도구형 | 상 | **채택 (핵심 1)** |
| 2 | `screenshot` | Store 자동완성 (`screenshot`) | 도구형 | 상 | **채택 (핵심 2)** |
| 3 | `screen annotation` | Store 검색·경쟁 제목 | 도구형 | 중 | **채택 (핵심 3)** |
| 4 | `screen zoom` | 발표/확대 도구 검색 | 도구형 | 하 | **채택 (핵심 4)** |
| 5 | `whiteboard` | Store 자동완성 (`whiteboard`) | 도구형 | 상 | **채택 (핵심 5)** |
| 6 | `screen recorder` | Store 자동완성·상위 앱 | 도구형 | 상 | **채택 (핵심 6)** |
| 7 | `presentation draw` | 발표자·교사 용도 결합 | 도구형 | 하 | **채택 (핵심 7)** |
| 8 | `snipping tool` | Store 제목·기능어 | 도구형 | 상 | 설명/기능 반영 |
| 9 | `screen draw` | 경쟁 앱 설명어 | 도구형 | 중 | 본문 반영 |
| 10 | `screen marker` | Store 제목(`Screen Marker`) | 도구형 | 중 | 참고 |
| 11 | `magnifier` | 발표자 확대 기능어 | 도구형 | 중 | 설명/기능 반영 |
| 12 | `draw on screen` | 웹 검색·유튜브 튜토리얼 | 도구형 | 중 | 짧은 설명 반영 |
| 13 | `screen pen` | 경쟁 앱 제목(`Steampen`) | 도구형 | 중 | 참고 |
| 14 | `live zoom` | 발표/줌 기능어 | 도구형 | 하 | 기능 반영 |
| 15 | `pin screenshot` | 생산성 캡처 니즈 | 도구형 | 하 | 제품 기능 반영 |
| 16 | `always on top` | PowerToys 기능어 | 도구형 | 중 | 제품 기능 반영 |
| 17 | `color picker` | 디자이너/개발자 검색 | 도구형 | 상 | 제품 기능 반영(C 키 HEX 복사) |
| 18 | `blur screenshot` | 개인정보 가림(모자이크) | 도구형 | 중 | 제품 기능 반영 |
| 19 | `window capture` | 가려진 창 캡처(F2) | 도구형 | 중 | 제품 기능 반영 |
| 20 | `teaching tool` | 교사/강사 검색 | 도구형 | 하 | 설명 반영 |
| 21 | `lecture tool` | Store 제목(`Beam Lecture Tool`) | 도구형 | 하 | 참고 |
| 22 | `offline screenshot` | 보안/오프라인 니즈 | 도구형 | 하 | 설명 반영 |
| 23 | `screen highlighter` | 발표 형광펜 니즈 | 도구형 | 하 | 기능 반영 |
| 24 | `region capture` | 영역 캡처 니즈 | 도구형 | 중 | 기능 반영 |
| 25 | `zoom presentation` | 발표 확대 검색 | 정보형 | 하 | 홍보글·설명 반영 |
| 26 | `annotate screen windows` | 웹 검색 롱테일 | 정보형 | 하 | 홍보/문서 타깃 |
| 27 | `best screen draw app` | 비교/추천 검색 | 정보형 | 중 | 홍보글 타깃 |
| 28 | `dual monitor screenshot` | 다중/혼합 DPI 검색 | 정보형 | 하 | 설명/불만 해소 문구 |
| 29 | `hotkey screenshot` | 단축키 중심 사용자 | 도구형 | 중 | 제품 기능 반영 |
| 30 | `classroom whiteboard` | 교실 전자칠판 검색 | 도구형 | 중 | 설명 장면 반영 |

---

### 1.4 슉쇽의 증거 자산 (저장소 실측·공식 사실만 사용)

| 주장 항목 | 검증된 실측 수치·사실 | 저장소 근거 경로 | 원고 반영 가능 여부 |
|---|---|---|---|
| **스마트 캡처(F1) 정확도** | 새 화면 2차 100점 **Top-1 85.0% · Top-3 92.0% · 평균 경계 오차 0.28 px** / 기존 287점 **94.8%** / 370점 실측 비교 **94.3% vs 58.1%** | `docs/release/notes-0.4.0.md`, `docs/benchmark/2026-11-29-holdout2.md`, `docs/benchmark/2026-11-28-snipaste.md` | 가능 *(타사명 제외하고 자체 실측 "85~94%대" 또는 사실 서술)* |
| **4K 판서 복사·저장 멈춤 감소** | 4K 화면 UI 멈춤 최대 104.59 ms → 복사 **50.17 ms**, 저장 **45.05 ms** (100 ms 초과·시간 초과 0회) | `docs/release/notes-0.4.0.md` §2 | 가능 ("4K 환경에서도 멈춤 없이 복사·저장") |
| **초경량 설치·패키지 크기** | GitHub `v0.4.0` 실측 `Shookshok_0.4.0_x64-setup.exe` **5,306,293 bytes (약 5.1 MB)**, Store MSIX(`0.3.2.0` CI) **6,650,158 bytes (약 6.3 MB)** *(※ `1.0.1 setup.exe 5.9MB`는 현 시점 저장소·릴리스에 없어 `미확인`)* | `gh release view v0.4.0`, `docs/store/msix-packaging.md` | 가능 ("약 6 MB대 가벼운 설치" 또는 "가벼운 데스크톱 앱" — 확정 전 `1.0.0.0` MSIX 실제 바이트는 미확인) |
| **학교 PC 표준 계정 기동·반응 속도** | 앱 시작 중앙값 **735 ms**, `F1` 진입 **59 ms(p50)**·77 ms(p95), `Alt+1` **95 ms(p50)**, `Alt+2` 확대 **52 ms(p50)**·60초 **30 fps**, 10분 대기 CPU **0%**(평균 0.044%) | `docs/benchmark/2026-11-30-school-pc.md` | 가능 ("1초 내외 빠른 실행, 대기 중 CPU 0% 수준") |
| **듀얼 모니터·혼합 배율 정합** | 4K(200%) + FHD(100%) 조합에서 경계 드래그 이음매 **0 px**, 1 px 단위 미세 조정 | `docs/release/notes-0.4.0.md`, `docs/benchmark/2026-11-28-win-scenarios.md` | 가능 |
| **오프라인·개인정보 0·통신 0** | 계정·로그인·광고·통계·외부 HTTP 클라이언트 없음. Store판은 **외부 통신 0건**, 로그에 창 제목·글자·파일명 비기록 | `docs/store/privacy-policy.ko.md`, `https://ink.ssamuniverse.com/privacy/` | 가능 (핵심 차별화) |
| **관리자 권한 없는 사용자 단위 설치** | Store MSIX는 **사용자별 설치**로 관리자 권한 불필요, 제거 시 앱 데이터까지 함께 삭제 | `docs/prd/11-distribution.md` §3, `docs/store/privacy-policy.ko.md` §5 | 가능 (단, "학교 Store 차단 PC" 예외는 과장하지 않음) |
| **MIT 오픈소스 & 59개 맞춤 단축키** | MIT 라이선스(`찰떡쌤`), 전역 16·모드 43 총 **59개 단축키** 자유 재지정·충돌 알림·PDF 저장 | `LICENSE`, `docs/brand/README.md`, `docs/shortcuts/README.md` | 가능 |
| **최소 Windows 버전** | `MinVersion="10.0.19041.0"` (**Windows 10 버전 2004 / 빌드 19041 이상**, x64) | `apps/screen-ink/src-tauri/packaging/msix/AppxManifest.template.xml` | 가능 (시스템 요구 사항 정본) |

---

## §2. ASO 전략

### 2.1 포지셔닝 한 줄 (후보 3개 비교 및 최종 선정)

| 구분 | 한국어 후보 (`ko-KR`) | 영어 후보 (`en-US`) | 평가 |
|---|---|---|---|
| **후보 1 (수업·단축키 직관형)** | **수업과 발표를 끊지 않는 단축키 하나로 스마트 캡처·화면 판서·실시간 확대를 끝내는 무료 오프라인 도구** | **Capture smartly, draw over any screen, and zoom live with one shortcut—free and offline for teachers and presenters.** | **선정** — 대상(교사·발표자), 해결 문제(흐름 안 끊김), 차별점(3모드 통합 + 무료·오프라인)이 한 문장에 균형 있게 담김 |
| **후보 2 (성능·정확도 강조형)** | 표와 버튼을 한 번에 잡는 스마트 캡처부터 4K 판서·8배 확대까지, 로그인 없이 0.1초 만에 여는 화면 도구 | Instant smart capture, crisp 4K on-screen drawing, and 8x live zoom with zero accounts or telemetry. | 기술력은 강하나 첫 인상에서 "누가 언제 쓰는지(수업·발표)"가 다소 약함 |
| **후보 3 (가벼움·무결점 강조형)** | 광고·구독·로그인 없이 학교 PC에서도 가볍게 쓰는 올인원 화면 캡처·판서·칠판 앱 | A lightweight, ad-free screen capture, annotation, and whiteboard utility built for classrooms and live demos. | 차별점(무료·오프라인)은 강하나 "스마트 캡처"만의 뾰족한 기능이 흐림 |

- **최종 선정 포지셔닝 한 줄**
  - **ko**: `수업과 발표 흐름을 끊지 않고 단축키 하나로 스마트 캡처·화면 판서·실시간 확대를 끝내는 무료 오프라인 도구.`
  - **en**: `Capture smartly, draw over any screen, and zoom live with a single shortcut—free, offline, and built for teachers and presenters.`
- **선정 이유**: 경쟁 앱들이 "단순 캡처 + 구독" 혹은 "판서 전용 + 유료 잠금"에 갇혀 있는 동안, 교사·강사·발표자는 수업 중 **캡처·판서·확대·칠판**을 한 흐름으로 쓰고 싶어 한다. 이 한 줄은 대상(교사·발표자), 행위(흐름을 끊지 않는 단축키 1회 실행), 차별점(스마트 캡처+판서+확대 통합, 무료·오프라인)을 첫눈에 각인시킨다.

### 2.2 대상별 메시지 지도 (5대 타깃)

| 대상 | 아픈 점 (Pain Point) | 슉쇽 해결 장면 | 핵심 메시지 문구 |
|---|---|---|---|
| **1. 교사 (대면·원격)** | 교과서·웹 화면 위에서 확대하고 판서하려면 앱을 여러 개 켜야 하고, 학교 PC는 관리자 권한·로그인 제한으로 막힘 | `Alt+2`로 작은 글씨를 실시간 확대하고 `Alt+1`로 바로 밑줄 필기, `Alt+3` 빈 칠판으로 풀이 이어가기. 관리자 권한·로그인 없이 실행 | "교실 PC에서도 로그인 없이 바로 켜고, 자료 위에 그대로 확대·판서하세요." |
| **2. 학원·온라인 강사** | 문제집 표·그림을 자를 때마다 마우스로 일일이 영역 맞추느라 시간 지체, 녹화 시 도구 막대가 영상에 찍힘 | `F1`만 누르면 표·그림 경계를 자동 인식해 한 번에 캡처, `F3` 녹화 시 안내 막대·테두리는 영상에 안 찍힘 | "문제·표 경계는 F1이 알아서 잡고, F3 녹화는 깔끔한 강의 화면만 남깁니다." |
| **3. 발표자·회의 진행자** | 화면 공유 중 마우스 커서만 흔들다 청중 시선을 놓치고, 4K 모니터+노트북 혼합 배율에서 화면이 흐려지거나 창이 가려짐 | `Alt+1`로 슬라이드를 멈추고 화살표·형광펜 강조, `Alt+Shift+D`로 핵심 자료 창을 항상 맨 위에 고정, 혼합 배율 0 px 오차 | "공유 화면을 멈추고 핵심만 짚어 주고, 필요한 창은 항상 맨 위에 고정하세요." |
| **4. 튜토리얼·유튜브 제작자** | 민감 정보(계정명·이메일)를 따로 편집기로 옮겨 모자이크하느라 제작 시간 두 배 소요, 워터마크·구독 압박 | `F1` 캡처 직후 그 자리에서 모자이크·번호 강조 대신 깔끔한 도형·화살표·텍스트 주석 완료, `F2`로 가려진 창만 투명 모서리 캡처 | "캡처부터 모자이크·화살표 주석, 깔끔한 MP4 녹화까지 워터마크 없이 한 번에." |
| **5. 일반 직장인 캡처** | 메신저에 붙일 표·에러 창 하나 찍으려다 `Win+Shift+S`가 버벅이거나, 다른 창에 가려진 창을 다시 끌어올려야 함 | `F1` + 휠로 표/버튼 정밀 선택 후 바로 `Ctrl+V`, `F2`로 뒤에 가려진 창도 통째로 복사, 단색은 HEX 코드 즉시 복사 | "표·버튼을 알아서 잡는 F1 한 번이면, 자르고 다듬을 필요 없이 바로 붙여 넣습니다." |

### 2.3 핵심 약속 3개 (모든 문안·스크린숏 1~3장 일관 반복)

모든 문안(짧은 설명, 설명 첫 3줄, 제품 기능 상단)과 스크린숏 1~3장은 반드시 아래 순서와 약속을 유지한다.

1. **약속 ① (즉각 통합 워크플로우)**: `단축키 한 번에 스마트 캡처·화면 판서·실시간 확대까지, 수업과 발표 흐름이 끊기지 않습니다.`
2. **약속 ② (지능형 자동 경계 인식)**: `표·그림·버튼·창을 알아서 잡는 F1 스마트 캡처와 4K·듀얼 모니터에서도 또렷한 선명도.`
3. **약속 ③ (신뢰·제로 정책)**: `100% 무료·광고 없음·로그인 없음·Store판 외부 통신 0건의 오픈소스 앱.`

### 2.4 검색 최적화 규칙 & 키워드 7개 배치표

Microsoft Store 정책 10.1.3(최대 7개, 항목당 ≤40자, 전체 고유 단어 ≤21개, 가격어·타사명 금지)을 준수해 고른 최종 7개 키워드:

- **ko-KR (7개 / 고유 단어 10개 ≤ 21)**:
  `화면 캡처`, `화면 판서`, `화면 확대`, `스크린샷`, `화면 그리기`, `화면 녹화`, `발표 칠판`
- **en-US (7개 / 고유 단어 12개 ≤ 21)**:
  `screen capture`, `screenshot`, `screen annotation`, `screen zoom`, `whiteboard`, `screen recorder`, `presentation draw`

#### 키워드 자연 배치 지도

| 키워드 (ko / en) | 짧은 설명 첫 문장 | 설명 첫 3줄 | 제품 기능(상단) | 스크린숏 캡션 (1~5장) |
|---|---|---|---|---|
| `화면 캡처` / `screen capture` | O | O | #1, #4 | #1, #4 |
| `화면 판서` / `screen annotation` | O | O | #2 | #2 |
| `화면 확대` / `screen zoom` | O | O | #3 | #3 |
| `스크린샷` / `screenshot` | (본문 자연 병기) | O | #1, #4 | #4 |
| `화면 그리기` / `presentation draw` | — | (장면 문단) | #2 | #2 |
| `화면 녹화` / `screen recorder` | — | O | #5 | (안내/기능) |
| `발표 칠판` / `whiteboard` | — | (단축키 문단) | #6 | #5 |

### 2.5 제목 판단 (예약 이름 유지 vs 키워드 결합 이름 추가 예약)

현재 예약된 이름은 `슉쇽 (ShookShok)`이다. Store 검색 노출을 높이기 위해 키워드를 붙인 이름(예: `슉쇽 - 화면 캡처·판서·확대` / `ShookShok - Screen Capture & Annotation`)을 추가로 예약할지 검토한 결과:

| 판단 기준 | 현행 유지 (`슉쇽 (ShookShok)`) | 키워드 결합형 추가 예약 |
|---|---|---|
| **Store 정책 10.1.1 적합성** | **완전 안전.** 정책 10.1.1은 *"제품 제목은 고유해야 하며 마케팅 문구나 불필요한 키워드(extraneous use of keywords)를 포함할 수 없다"*고 명시함 | **반려 리스크 존재.** 실제로 `준샷(ZunShot) - 스크롤 캡처·OCR`·`화면 판서 프로그램 - SHARA`처럼 1~2개 기능 부제를 통과한 사례가 있으나, 심사자 판단에 따라 10.1.1 반려 사유가 될 수 있음 |
| **검색 노출 가중치** | 초기 브랜드 인지도가 낮을 때는 "화면 캡처" 등 일반 검색어에서 순수 브랜드명이 불리할 수 있음 | 제목 토큰 일치 가중치로 초기 검색 유입에 유리(`Screenshot - Screen Capture & OCR` 등이 쓰는 전술) |
| **브랜드 통일성** | `docs/brand/README.md`의 원칙(`슉쇽` / `ShookShok`)·MSIX 표시 이름과 100% 일치 | Store 목록 이름과 실제 설치 후 시작 메뉴 앱 이름(`슉쇽`)이 달라져 사용자 혼동 가능 |

- **추천**: **1차 제출(Submission 1)은 이미 예약된 `슉쇽 (ShookShok)`으로 깔끔하게 심사를 통과시키는 것을 권장한다.** 공개 후 한국어/영어 검색 유입이 부족하다고 판단되면, 1.1.0 업데이트 시점에 짧은 기능 부제 1개만 붙인 영문/한글 보조 이름(예: `슉쇽 - 화면 캡처·판서` 수준으로 절제) 추가 예약을 검토하는 것이 가장 안전하다. *(직접 이름 변경/예약은 금지 사항이므로 사용자 결정 항목으로 남긴다.)*

### 2.6 제품 페이지 실험(A/B) 설계 2건 (Partner Center 계획)

Microsoft Learn 공식 문서 확인 결과, Partner Center의 **Product page experiments**는 현재 **로고(300×300 / 포스터)** 와 **스크린숏(최대 10장)** 변형(Variant)만 공식 지원한다. (텍스트 필드인 짧은 설명 A/B는 실험 도구가 직접 지원하지 않으므로 버전별 순차 측정으로 분리.)

1. **실험 1 — 첫 스크린숏 후킹 장면 대결 (`ko-KR` 우선)**
   - **가설**: 한국어 교사·일반 사용자는 "표·버튼 자동 인식(F1)"보다 "수업 화면 위에 직접 펜으로 푸는 판서(Alt+1)"를 1번 스크린숏으로 볼 때 설치 전환율(Install conversion rate)이 더 높을 것이다.
   - **대조군(A, 50%)**: 1번 `01-smart-capture.png` (F1 자동 인식) → 2번 `02-screen-draw.png` → 3번 `03-live-zoom.png`
   - **실험군(B, 50%)**: 1번 `02-screen-draw.png` (Alt+1 화면 판서) → 2번 `01-smart-capture.png` → 3번 `03-live-zoom.png`
   - **핵심 지표**: Store 제품 페이지 방문 → 설치(Acquire/Install) 전환율
   - **기간/종료 기준**: 트래픽 분배 50:50, 최소 14일 이상 또는 각 변형당 페이지 조회 1,000회 도달 시 통계적 유의성 확인 후 승자 확정.

2. **실험 2 — 앱 타일 아이콘 시각 대비(배지형 vs 투명 원형) 또는 1번 캡션 띠 스타일 (`en-US` 우선)**
   - **가설**: 밝은/어두운 스토어 검색 카드 배경 모두에서 먹색 원형 아이콘 단독(`300×300` 투명 PNG)보다 미세한 밝은 고리/다크 카드 바탕을 둔 300×300 타일이 클릭률과 설치 전환율을 높일 것이다. *(또는 1번 스크린숏의 다크 아일랜드 문구 띠 유무 대조)*
   - **대조군(A, 50%)**: 현행 `docs/store/assets/store-tile-300x300.png` (투명 배경 원형 조리개)
   - **실험군(B, 50%)**: 다크 아일랜드 라운드 사각 바탕(`#141416`) 위에 공식 조리개 심볼을 얹은 300×300 타일 변형 *(단, 브랜드 가이드 `1.3`의 Windows 투명 원칙과 충돌하지 않는 선에서 Store 검색 목록 전용 A/B 검증용으로만 시험)*
   - **핵심 지표**: 페이지 방문 대비 설치 전환율 및 검색 노출 후 상세 진입(간접 관찰)
   - **기간/종료 기준**: 50:50 분배, 최소 14~21일 운영.

*(참고: 짧은 설명 A안 vs B안은 Store 실험 도구 비지원 항목이므로, 1.0.0 출시 3주 후 1.0.1 업데이트에서 B안으로 교체해 전후 2주간 전환율을 비교하는 순차 테스트를 권장한다.)*

### 2.7 다국어 확장 판단 (ko · en 이후 우선순위)

| 언어 | 기대 효과 | 현지화 비용 | 추천 및 근거 |
|---|---|---|---|
| **1순위: `ja-JP` (일본어)** | 일본 Windows PC 점유율과 교육·원격근무 도구 수요가 매우 높으며, `Snipaste` 등 외산 도구 사용자가 많음. 무료·무광고·오프라인·4K 고배율 대응 소구가 강하게 먹힘 | **낮음~중간.** 현재 앱 UI 언어는 `ko`/`en` 2종이지만, Store 설명·스크린숏 캡션만 먼저 `ja-JP`로 제공해도 검색 노출 가능(향후 앱 UI에 `ja` 추가 시 시너지 극대화) | **강력 추천 (1.1.0 우선 확장)** — Store 설명에 "앱 인터페이스는 영어/한국어 지원" 명시 필수(정책 10.1) |
| **2순위: `zh-TW` (번체 중국어)** | 대만 교육·유튜브 튜토리얼 시장에서 화면 캡처·판서 수요가 높고 Store 유입이 꾸준함 | **낮음.** Store 목록 텍스트만 번역 시 수 시간 내 반영 가능 | **추천 (2차 확장)** |
| **3순위: `de-DE` / `es-ES`** | 유럽·중남미 무료 오픈소스 유틸리티 수요 | **중간.** 지원 문의 언어 다양화 부담 | 사용자 수 1만 돌파 후 검토 |

---

## §3. Store 목록 최종 원고 (A안[최종] + B안[대안])

> **Microsoft Learn 원문 정책 준수 확인**: Store `Description` 필드는 평문 최대 10,000자이며 **HTML, 코드, URL 직접 입력을 금지**하고 URL은 전용 필드(개인정보·웹 사이트·지원)에 넣도록 권고한다. 따라서 설명 본문 끝에는 raw URL 대신 Store 추가 정보 영역 안내 문구를 넣었다. 또한 **이모지·장식 기호·타사명·미구현 기능**은 일절 쓰지 않았다.

### 3.1 한국어 (`ko-KR`, 기본)

#### ① 짧은 설명 (`Short description`, 최대 1,000자 · 권장 270자 이내)

- **A안 (최종 · 115자 / 270자 이내)**
```text
수업과 발표 중 단축키 하나로 화면 캡처, 화면 판서, 실시간 확대를 바로 쓰는 무료 오프라인 도구입니다. F1 스마트 캡처가 표와 버튼을 알아서 잡아 주고, 광고·로그인·외부 통신 없이 가볍게 동작합니다.
```
- **B안 (대안 · 105자 / 270자 이내)**
```text
교사와 발표자를 위한 올인원 화면 캡처·화면 판서·실시간 확대 도구. 단축키 한 번으로 표와 창을 자동 인식해 자르고, 멈춘 화면 위 필기와 8배 확대까지 광고·로그인 없이 무료로 쓰세요.
```

#### ② 설명 (`Description`, 목표 1,500~2,500자 · 최대 10,000자 · 이모지/URL 없음)

- **A안 (최종 · 1,715자)**
```text
수업과 발표 흐름을 끊지 않고, 단축키 하나로 화면 캡처·화면 판서·실시간 확대를 끝내세요.
표·그림·버튼을 알아서 잡는 F1 스마트 캡처와 4K·듀얼 모니터에서도 또렷한 화면을 제공합니다.
광고, 계정 로그인, 외부 통신 없이 무료로 쓰는 오픈소스 화면 도구입니다.

이럴 때 써 보세요

• 교실 대면·원격 수업에서
교과서 PDF나 웹 화면의 작은 글씨를 Alt+2로 8배까지 실시간 확대해 보여 주고, Alt+1로 화면을 멈춘 채 펜과 형광펜으로 바로 밑줄을 긋습니다. 빈 칠판이 필요할 때는 Alt+3으로 흰색·검정 여러 쪽 칠판을 꺼내 풀이를 이어 갑니다.

• 학원·온라인 강의 준비할 때
문제집 표나 그래프를 일일이 마우스로 끌지 않아도 F1 한 번이면 경계를 알아서 잡아 줍니다. F3으로 영역이나 모니터를 골라 MP4 영상으로 녹화할 때 안내 막대와 테두리는 영상에 찍히지 않아 깔끔합니다.

• 발표·화상 회의 진행할 때
공유 화면 위에서 Alt+1로 핵심 수치를 짚어 주고, Alt+Shift+D로 중요한 참고 창을 다른 창 맨 위에 고정해 두세요. 4K 200%와 FHD 100%처럼 배율이 다른 듀얼 모니터를 넘나들어도 경계 밀림이나 흐림 없이 또렷합니다.

• 튜토리얼·안내 자료 만들 때
캡처한 영역 위에서 곧바로 화살표·도형·글자·모자이크로 민감 정보를 가리고 복사할 수 있습니다. 다른 창에 일부 가려진 창도 F2 한 번으로 그 창만 둥근 모서리 그대로 깨끗하게 저장합니다.

• 매일 쓰는 빠른 스크린샷이 필요할 때
작업 표시줄에 조용히 대기하다가 F1과 마우스 휠만으로 원하는 묶음을 골라 클립보드에 바로 복사합니다. 단색 영역을 잡으면 HEX 색상 코드도 클릭 한 번에 복사됩니다.

단축키 한눈에

• F1: 스마트 영역 캡처 (표·버튼·창 자동 인식, 휠로 범위 조절, 방향키 1px 이동)
• F2: 가려진 창까지 깨끗하게 단일 창 캡처
• F3: 지정 영역 또는 전체 모니터 MP4 화면 녹화
• Alt+1: 화면 고정 후 판서·도형·글자 필기 및 휠 확대
• Alt+2: 움직이는 화면·영상을 커서 따라 1배~8배 실시간 확대
• Alt+3: 흰색·검정 다중 페이지 칠판 모드
• Alt+Shift+D: 현재 창을 항상 맨 위에 고정

믿고 쓰는 이유

• 완전 무료 오픈소스(MIT): 유료 구독, 기능 잠금, 워터마크가 없습니다.
• 광고·로그인·외부 통신 0: Microsoft Store 버전은 외부 업데이트 요청조차 보내지 않는 완전 오프라인으로 동작하며, 진단 로그에도 다른 앱의 창 제목이나 파일 이름을 남기지 않습니다.
• 학교·공용 PC 친화적: 관리자 권한 없이 사용자 단위로 설치되며, 제거 시 앱 데이터도 깔끔히 정리됩니다. 전역·모드 안 단축키 59개를 전부 원하는 키로 바꾸고 충돌 알림도 받을 수 있습니다.

1.0.0에서 새로워진 점

• Alt+2 실시간 확대가 시작 배율 1.2배·휠 0.1배 단위로 더 정밀해졌고, 클릭으로 화면 고정·우클릭으로 추적 재개가 가능합니다.
• Alt+1 판서 중에도 0.1배 단위 휠 확대와 우클릭 손 모드 전환을 통일했습니다.
• F1 영역 조정 도구가 화면을 가리지 않도록 다듬고, 가로·세로 자석 맞춤과 Shift 비율 고정을 더했습니다.
• F2 빠른 캡처 직후 오른쪽 아래 미리보기 카드에서 바로 복사·저장·고정할 수 있습니다.

자세한 안내와 개인정보 처리방침, 문의는 아래 스토어 추가 정보의 웹 사이트 및 지원 링크에서 확인할 수 있습니다.
```

- **B안 (대안 — 실용·빠른 캡처 우선 구조 · 1,523자)**
```text
F1 한 번으로 표와 버튼을 알아서 잡는 스마트 캡처부터 Alt+1 화면 판서, Alt+2 실시간 확대까지 한 앱에 담았습니다.
4K·혼합 배율 듀얼 모니터에서도 흐림이나 버벅임 없이 또렷하게 동작합니다.
광고, 로그인, 워터마크, 외부 통신이 없는 무료 오픈소스 데스크톱 도구입니다.

주요 활용 장면

• 빠르고 정확한 스크린샷이 필요한 업무 환경: F1을 누르고 커서를 올리면 웹페이지 카드, 표, 단추 경계를 자동 감지합니다. 휠로 상위 묶음을 넓히거나 1px 단위 방향키로 다듬은 뒤, 화살표·도형·글자·모자이크를 넣어 바로 복사하세요. 직전 범위나 최근 캡처 기록도 한 번에 다시 부를 수 있고, 단색을 고르면 HEX 색 코드를 곧바로 복사해 디자인·문서 작업에도 유용합니다.
• 학생·청중에게 화면을 보여 주는 수업과 발표: Alt+1로 화면을 멈추고 펜·형광펜·도형으로 설명하거나, Alt+2로 작은 글씨와 움직이는 영상을 최대 8배까지 선명하게 확대합니다. Alt+3으로 흰색·검정 여러 쪽 빈 칠판도 즉시 열어 풀이를 이어 가세요. Alt+Shift+1을 누르면 직전에 그리던 판서도 그대로 다시 불러와 수업을 끊김 없이 계속할 수 있습니다.
• 강의 영상과 깔끔한 창 캡처: F2는 다른 창 뒤에 가려진 창도 그 창만 둥근 투명 모서리로 깨끗하게 잡아내고, F3은 녹화 안내 창과 테두리를 결과 영상에서 제외한 채 MP4(H.264)로 저장합니다. Alt+Shift+D를 누르면 참고 자료 창을 항상 맨 위에 고정해 둘 수 있어 발표 중 창 전환 부담이 줄어듭니다.

핵심 단축키 요약

• F1: 스마트 캡처 및 주석 · F2: 단일 창 캡처 · F3: MP4 화면 녹화
• Alt+1: 화면 위 판서 · Alt+2: 실시간 화면 확대 · Alt+3: 다중 페이지 칠판
• Alt+Shift+D: 창 항상 위 고정 · Alt+Shift+1: 직전 판서 다시 열기 · Alt+` : 단축키 켜기·끄기

가볍고 안전한 설계

• 모든 기능이 조건 없이 무료이며 MIT 라이선스로 공개되어 있습니다.
• 계정 생성과 광고가 없고, Store 배포판은 외부 네트워크 통신을 전혀 하지 않으며 진단 로그에 다른 앱의 창 제목이나 파일 이름을 남기지 않아 학교·기관 PC에서도 안심하고 쓸 수 있습니다.
• 59개 단축키를 모두 재지정할 수 있고 다른 앱과의 키 겹침을 미리 알려 주며, 단축키 안내표를 PDF 한 장으로 내보낼 수 있습니다. 한국어와 영어를 재시작 없이 즉시 전환하며, 밝게·어둡게·시스템 테마를 자동으로 따릅니다. 또한 관리자 권한 없이 사용자 단위로 깔끔히 설치됩니다.

1.0.0 주요 개선 사항

• Alt+2 확대 시작 배율 1.2배, 0.1배 정밀 휠 조절, 클릭 고정·우클릭 추적 재개 및 5종 커서 지원
• Alt+1 판서 0.1배 확대 및 우클릭 손 이동 통일
• F1 영역 조정 자석 맞춤 및 Shift 비율 고정, F2 오른쪽 아래 미리보기 카드 추가

웹 사이트, 개인정보 처리방침, 문제 제보 링크는 아래 스토어 추가 정보 섹션에서 확인하세요.
```

#### ③ 제품 기능 (`Product features`, 8개 · 각 200자 이내 · 글머리 기호 없음 · 동사형 효익 한 줄)

- **A안 (최종 8개 — Partner Center 반영본)**
```text
F1 스마트 화면 캡처로 커서 아래 표·그림·단추·창 경계를 자동 인식하고 휠로 범위를 조절하세요
캡처 영역에 사각형·화살표·펜·형광펜·모자이크·글자 주석을 넣고 화면 위에 고정하거나 HEX 색을 복사하세요
Alt+1 화면 판서로 공유 화면을 멈추고 펜·도형으로 필기하며 0.1배 단위로 세밀하게 확대하세요
Alt+2 실시간 화면 확대로 움직이는 영상과 작은 글씨를 커서 따라 최대 8배까지 선명하게 키우고 클릭으로 고정하세요
F2 창 캡처로 다른 창에 가려진 창도 둥근 투명 모서리 그대로 찍고 미리보기 카드에서 바로 복사·저장하세요
F3 화면 녹화로 고른 범위나 모니터를 안내 창 노출 없이 깔끔한 MP4 영상으로 저장하세요
Alt+3 발표 칠판으로 흰색·검정 여러 쪽을 넘기며 판서하고 Alt+Shift+D로 중요한 창을 맨 위에 고정하세요
전역·모드 안 단축키 59개를 자유롭게 바꾸고, 광고·로그인·외부 통신 0건의 무료 앱을 4K·듀얼 모니터에서 쓰세요
```
- **B안 (대안 — 기능 요약형 8개)** *(A/B 대조용)*
  1. `F1 한 번으로 웹·문서·앱의 표와 단추를 알아서 찾아 캡처하고 즉시 복사·저장하세요`
  2. `캡처 직후 모자이크로 민감 정보를 가리고 화살표·도형·글자 주석을 더해 공유하세요`
  3. `Alt+1 화면 판서로 슬라이드와 교과서 위에 바로 필기하고 휠로 확대하세요`
  4. `Alt+2 실시간 확대로 움직이는 화면을 커서에 맞춰 1배~8배까지 또렷하게 보여 주세요`
  5. `F2로 가려진 창까지 깨끗하게 찍고 F3으로 안내 막대 없이 MP4 화면을 녹화하세요`
  6. `Alt+3 흰색·검정 다중 페이지 칠판과 Alt+Shift+D 창 맨 위 고정으로 발표를 이어 가세요`
  7. `59개 단축키를 내 손에 맞게 바꾸고 단축키 안내표를 PDF 한 장으로 저장하세요`
  8. `계정·광고·수집 없이 완전 오프라인으로 동작해 학교와 회사 PC에서도 가볍게 쓰세요`

#### ④ 새로운 기능 (`What's new in this version`, 사용자 언어 4줄 · `notes-1.0.0.md` 기준)
*(참고: Microsoft Learn 가이드는 첫 제출 시 공란을 권장하므로 Partner Center 입력 시 칸 활성 여부에 따라 반영한다.)*

```text
• Alt+2 실시간 확대가 시작 배율 1.2배와 0.1배 휠 조절로 더 정밀해졌고, 클릭으로 화면 고정·우클릭으로 추적 재개 및 5종 커서 선택을 지원합니다.
• Alt+1 화면 판서에서도 0.1배 휠 확대와 우클릭 손 모드 이동을 똑같이 쓸 수 있습니다.
• F1 영역 조정 도구가 화면을 가리지 않게 다듬어졌고, 가로·세로 자석 맞춤과 Shift 비율 고정이 추가되었습니다.
• F2 빠른 창 캡처 뒤 오른쪽 아래 미리보기 카드에서 바로 복사·저장·고정할 수 있고, F1 확정 뒤 Ctrl+V 고정과 설정 창 최소화 버튼을 더했습니다.
```

#### ⑤ 검색어 (`Keywords`, 7개 · 각 ≤40자 · 가격어/타사명 금지)
`화면 캡처`, `화면 판서`, `화면 확대`, `스크린샷`, `화면 그리기`, `화면 녹화`, `발표 칠판`

#### ⑥ 추가 정보·시스템 요구 사항
- **저작권**: `© 2026 찰떡쌤`
- **추가 시스템 요구 사항 (최소)**: `Windows 10 버전 2004(빌드 19041) 이상, 64비트(x64), 키보드 및 마우스`
- **추가 시스템 요구 사항 (권장)**: `Windows 11, 4K 고해상도 및 다중·혼합 배율 모니터 지원`
- **개인정보 처리방침 URL**: `https://ink.ssamuniverse.com/privacy/`
- **웹 사이트**: `https://ink.ssamuniverse.com/`
- **지원 연락처**: `https://github.com/djqanrudgns12/screen-ink/issues`

---

### 3.2 영어 (`en-US`)

#### ① Short description (≤270 chars)

- **A안 (최종 · 181 chars)**
```text
Capture smartly, annotate over any screen, and zoom live with one shortcut for classes and presentations. Works offline with zero ads, zero logins, and free open-source reliability.
```
- **B안 (대안 · 185 chars)**
```text
All-in-one smart screen capture, screen annotation, and 8x live zoom built for teachers and presenters. Enjoy instant UI detection, crisp 4K drawing, and zero ads or accounts—100% free.
```

#### ② Description (1,500~2,500 chars · plain text · no emojis/URLs)

- **A안 (최종 · 2,477 chars)**
```text
Capture smartly, draw over any screen, and zoom live with a single shortcut—without breaking your class or presentation flow.
Press F1 to snap to tables, images, and buttons automatically with crisp clarity across 4K and mixed-DPI dual monitors.
ShookShok is free, open-source software with zero ads, zero logins, and zero outbound telemetry.

Built for Every Screen Workflow

• Classroom & Online Teaching: Zoom up to 8x around your cursor with Alt+2 so students read small text effortlessly. Press Alt+1 to freeze the screen and annotate with pens and highlighters, or open a multi-page white or dark whiteboard with Alt+3.
• Course & Video Creation: Stop dragging boxes around charts and problem sets—F1 detects content boundaries for you. Recording with F3 saves MP4 videos while hiding ShookShok's own frame and bar.
• Presentations & Meetings: Pause live slides with Alt+1 to draw arrows and callouts, and keep reference windows pinned on top with Alt+Shift+D. Mixed-DPI setups (such as 4K 200% plus 1080p 100%) stay sharp with zero seam.
• Tutorials & Docs: Add arrows, shapes, text, or mosaic blur right after selecting an area. Press F2 to capture a partially covered window cleanly with transparent rounded corners.
• Everyday Screenshots: Sitting quietly in your tray, ShookShok responds instantly to F1 and wheel adjustments, and copies HEX color codes from solid areas in one click.

Core Shortcuts at a Glance

• F1: Smart capture (auto-detects UI elements, wheel scope, 1px nudge)
• F2: Clean single-window capture, even when covered
• F3: Region or monitor MP4 screen recording
• Alt+1: Freeze screen to draw, highlight, and zoom
• Alt+2: Live 1x–8x cursor magnification
• Alt+3: Multi-page white or dark whiteboard
• Alt+Shift+D: Pin or unpin the active window on top

Why People Trust ShookShok

• Free & Open Source (MIT): No paid tiers, watermarks, or paywalls.
• Zero Ads, Accounts, or Telemetry: The Store build omits external update checks for true offline use and never logs other apps' window titles.
• Per-User & Customizable: Installs without admin prompts and lets you remap all 59 shortcuts with conflict alerts and PDF cheat-sheet export.

What's New in 1.0.0

• Alt+2 starts at 1.2x with 0.1x steps, click-to-freeze, and 5 cursor styles.
• Alt+1 adds 0.1x wheel zoom and right-click hand panning.
• F1 adds 2D edge snapping and Shift ratio lock; F2 adds a preview card.

Visit the website, privacy policy, and support links in the Store listing info below.
```

- **B안 (대안 · 1,938 chars)**
```text
ShookShok brings smart screen capture, instant on-screen annotation, and live cursor magnification together under one consistent shortcut family.
Designed for teachers, presenters, and power users, it works cleanly across 4K and mixed-DPI dual monitors with zero ads, zero accounts, and zero outbound tracking.

Where ShookShok Shines

• Smart Screenshots Without Tedious Cropping: Press F1 and hover to highlight tables, buttons, images, or panels automatically. Scroll the mouse wheel to step between inner elements and full containers, add mosaic blur or arrows, and copy straight to your clipboard.
• Interactive Lessons & Clear Presentations: Press Alt+1 to freeze the display and annotate with pens, highlighters, shapes, and text. Press Alt+2 to magnify moving videos and tiny text live up to 8x, or press Alt+3 for a multi-page whiteboard.
• Clean Window Shots & Distraction-Free Recordings: F2 captures a target window even if other apps overlap it, and F3 records MP4 videos while hiding ShookShok's own overlay UI.

Essential Shortcuts

• F1: Smart capture & annotate · F2: Window capture · F3: MP4 screen recorder
• Alt+1: Screen draw · Alt+2: Live zoom · Alt+3: Whiteboard
• Alt+Shift+D: Always on top · Alt+Shift+1: Reopen last drawing

Private, Lightweight & Always Free

• 100% free under the MIT License—no Pro upgrades, watermarks, or usage caps.
• Completely offline in the Microsoft Store build with zero telemetry and zero window-title logging.
• Customize all 59 global and in-mode shortcuts with instant conflict alerts and exportable PDF guides.

Highlights in 1.0.0

• 1.2x starting zoom, 0.1x precision wheel steps, click-to-freeze, and 5 cursor styles in Alt+2.
• Unified 0.1x zoom and right-click hand pan in Alt+1 drawing mode.
• 2D edge snapping and Shift aspect lock in F1 adjust mode, plus an instant F2 preview card.

See the website, privacy policy, and GitHub support links in the listing details below.
```

#### ③ Product features (8 items · ≤200 chars each · no bullets · verb-led)

- **A안 (최종 8개 — Partner Center 반영본)**
```text
Capture tables, images, buttons, and windows automatically with F1 and resize scope with the scroll wheel
Annotate captures immediately with arrows, shapes, highlighter, mosaic blur, or text, pin on top, or copy HEX colors
Freeze any screen with Alt+1 to draw crisp annotations and zoom smoothly in 0.1x wheel steps with right-click pan
Magnify live videos and tiny text up to 8x around your cursor with Alt+2, starting at 1.2x with click-to-freeze
Capture any window cleanly with F2—even covered areas—and copy, save, or pin straight from the preview card
Record regions or monitors to MP4 with F3 while keeping ShookShok's own overlay UI out of the video
Open a multi-page white or dark whiteboard with Alt+3 and pin key reference windows on top with Alt+Shift+D
Customize all 59 shortcuts with conflict alerts and work offline with zero ads or logins across 4K mixed-DPI monitors
```
- **B안 (대안 8개)**
  1. `Detect tables, buttons, and panels automatically under your cursor with F1 smart capture`
  2. `Hide sensitive data with mosaic blur and add arrows, shapes, or pin captures on top`
  3. `Freeze live slides with Alt+1 to annotate directly and pan or zoom with precision`
  4. `Zoom live videos and dense text up to 8x around your pointer using Alt+2`
  5. `Grab clean single-window PNGs with F2 or record distraction-free MP4 videos with F3`
  6. `Open a multi-page whiteboard via Alt+3 or pin any window on top with Alt+Shift+D`
  7. `Remap all 59 shortcuts freely with conflict warnings and one-click PDF cheat-sheet export`
  8. `Install per user with zero ads, zero subscriptions, and zero external network traffic`

#### ④ What's new in this version (en-US)
```text
• Alt+2 live zoom now starts at 1.2x with 0.1x wheel steps, click-to-freeze, right-click tracking resume, and 5 cursor styles.
• Alt+1 screen drawing now supports unified 0.1x wheel zoom and right-click hand panning.
• F1 region adjustment features a non-intrusive layout, 2D edge snapping, and Shift aspect lock.
• F2 quick capture adds a bottom-right preview card for instant copy, save, or pin, alongside Ctrl+V pin after F1 and a Settings minimize button.
```

#### ⑤ Keywords (7 terms · ≤40 chars each · no pricing/competitor terms)
`screen capture`, `screenshot`, `screen annotation`, `screen zoom`, `whiteboard`, `screen recorder`, `presentation draw`

#### ⑥ Additional Info & System Requirements
- **Copyright**: `© 2026 찰떡쌤`
- **Additional System Requirements (Minimum)**: `Windows 10 version 2004 (Build 19041) or later, 64-bit (x64), keyboard and mouse`
- **Additional System Requirements (Recommended)**: `Windows 11, 4K HiDPI and multi-monitor mixed-DPI setups supported`
- **Privacy Policy URL**: `https://ink.ssamuniverse.com/privacy/`
- **Website**: `https://ink.ssamuniverse.com/`
- **Support Contact**: `https://github.com/djqanrudgns12/screen-ink/issues`

---

## §4. 공개 뒤 성장 계획

### 4.1 인앱 평점 요청 시점 설계 (구현 없음 · 제안서)
- **기본 원칙**: 수업이나 발표 중에는 절대로 팝업을 띄우지 않는다(전체 화면 오버레이 모드, 녹화 중, `SHQueryUserNotificationState` 발표 상태 시 완전 억제).
- **발동 조건 (3가지 모두 충족 시 1회만)**:
  1. 설치 후 **최소 7일** 경과
  2. 성공적인 완료 동작(캡처 복사/저장, 판서 완료, 녹화 저장) 누적 **20회 이상**
  3. 사용자가 `Esc`로 모드를 마친 뒤 **유휴 상태(설정 창을 열었거나 트레이 팝오버를 연 직후)** 일 때만 작은 배너/섬으로 조용히 표시(`"슉쇽이 수업에 도움이 되셨나요? 스토어 리뷰 남기기 | 나중에 | 다시 묻지 않기"`).
- **Store판 한정**: Store 리뷰 링크(`ms-windows-store://review/?ProductId=9P6TXTXNCL95`) 호출은 사용자가 클릭할 때만 열리며, 거절 시 `settings.json`에 영구 기록해 두 번 다시 묻지 않는다. *(단, Store판의 "통신 0" 철학을 유지하기 위해 외부 리뷰 API 조회는 하지 않고 단순 로컬 횟수 기반 1회 안내만 수행.)*

### 4.2 홈페이지(`site/index.html`) Microsoft Store 배지 배치 제안 (수정 없음)
현재 `site/index.html`은 `<main>` 안에 `<h1>` → `<p class="muted">Windows · macOS · 무료 오픈소스(MIT)</p>` → `<div class="card"><ul>...</ul></div>` 구조를 가진다.
- **권장 배치 위치**: `<div class="card">` **바로 위(또는 카드 내 첫 번째 `<li>` 위 CTA 행)** 에 Microsoft 공식 배지(`Get it from Microsoft` / `Microsoft Store에서 받기`) 버튼 블록을 배치한다.
- **이유**: Store가 공식 서명된 Windows 1순위 배포 채널이므로, 방문자가 `GitHub Releases`(무서명 exe 경고 가능)보다 **Microsoft Store 공식 서명 설치**를 먼저 클릭하도록 시각적 우선순위를 부여한다. 아래 `<p class="muted">`의 무서명 안내 문구도 "Windows 공식 서명판은 Microsoft Store에서 받을 수 있으며, Store 차단 환경에서는 GitHub Releases의 NSIS/포터블판을 이용하세요"로 자연스럽게 이어진다.

### 4.3 교사 커뮤니티 소개 글 초안 2편 (한국어)

#### 초안 1 — 초·중·고 교사 커뮤니티용 (인디스쿨·학교 에듀테크 게시판 결)
```text
제목: [무료/오픈소스] 교실 PC에서 로그인·광고 없이 바로 쓰는 화면 캡처+판서+확대 도구 '슉쇽' (MS Store 출시)

선생님들 안녕하세요! 수업할 때 캡처 프로그램 따로, 확대·판서 프로그램 따로 켜느라 번거로우셨던 적 많으시죠?
현직 교사가 수업 흐름 안 끊기게 쓰려고 직접 만든 무료 오픈소스 화면 도구 '슉쇽(ShookShok)'을 소개합니다.

[수업 중 딱 필요한 기능만 단축키 한 손에]
• F1 (스마트 캡처): 교과서 PDF나 웹페이지 표·그림 위에 마우스만 대면 경계를 알아서 잡아 줍니다. 휠로 범위 넓히고 바로 복사하거나 모자이크·화살표 넣기도 됩니다.
• Alt+1 (화면 판서): 지금 띄운 화면을 그대로 멈추고 펜·형광펜·도형으로 바로 밑줄 긋고 설명할 수 있습니다.
• Alt+2 (실시간 확대): 움직이는 영상이나 작은 글씨를 커서 따라 최대 8배까지 확대하고, 클릭하면 그 자리에 고정됩니다.
• Alt+3 (칠판) / F2 (창 캡처) / F3 (MP4 녹화): 흰색·검정 여러 쪽 칠판과 깔끔한 녹화까지 한 번에 됩니다.

[교실 PC에서 안심하고 쓰는 이유]
1. 100% 무료·광고 없음·워터마크 없음 (MIT 오픈소스)
2. 계정 로그인 없고, Microsoft Store 버전은 외부 인터넷 통신을 아예 하지 않아 학교망에서도 깔끔합니다.
3. 관리자 권한 없이 사용자 계정에 설치되고(약 6MB대), 듀얼 모니터 배율이 달라도 흐려지지 않습니다.

Microsoft Store에서 '슉쇽'을 검색하시면 바로 설치하실 수 있습니다. 써 보시고 불편한 점은 언제든 의견 주세요!
```

#### 초안 2 — 온라인 강사·학원·발표자 커뮤니티용 (강의/PT 생산성 팁 결)
```text
제목: 강의·화상회의 중 화면 확대, 판서, 스마트 캡처를 단축키 하나로 해결하는 무료 앱 '슉쇽'

온라인 강의 녹화나 Zoom/Teams 화면 공유를 할 때, 작은 코드나 표 글씨가 안 보여서 답답하고, 캡처 후 모자이크하고 판서하느라 툴을 여러 개 띄워 두시는 분들을 위해 가벼운 Windows 도구를 공유합니다.

'슉쇽(ShookShok)'은 트레이에 가볍게 떠 있다가 단축키 한 번으로 바로 반응합니다.
• F1 스마트 캡처: 웹·문서·앱의 카드와 표를 자동으로 인식해 1px 오차 없이 자르고, 그 자리에서 모자이크·화살표 주석 후 복사·화면 고정(핀)까지 끝냅니다.
• Alt+2 실시간 확대 & Alt+1 판서: 영상이 재생되는 중에도 커서 주변을 부드럽게 확대(클릭 시 화면 고정)하고, Alt+1로 화면을 세워 판서와 0.1배 단위 정밀 확대가 가능합니다.
• F3 깔끔한 MP4 녹화: 녹화 중 띄워 둔 안내 막대나 테두리는 결과 영상에 찍히지 않습니다.
• 59개 단축키 자유 변경: 기존에 쓰시던 단축키가 있다면 설정에서 모두 바꿀 수 있고 충돌 알림도 해 줍니다.

구독이나 워터마크, 계정 강제가 전혀 없는 무료 오픈소스(MIT) 앱입니다. Microsoft Store에서 '슉쇽'으로 받아 보실 수 있습니다.
```

### 4.4 출시 후 성과 지표 확인 주기
| 주기 | 확인 지표 (Partner Center Acquisition & Analytics) | 목표 및 판단 기준 |
|---|---|---|
| **출시 후 1~2주 (주 2회)** | 노출(Impressions), 페이지 방문(Page views), 설치 전환율(Conversion rate), 충돌·오류 보고 | 전환율 기준선(baseline) 확보, 크래시 0건 유지, 초기 리뷰 피드백 분류 |
| **출시 후 3~6주 (주 1회)** | 검색 유입 키워드 비중(ko/en), 실험 1(첫 스크린숏 A/B) 전환율 차이 | 실험 1 승자 확정 반영 → 실험 2(타일/캡션 변형) 시작 |
| **분기별 (1.1.0 릴리스 주기)** | 언어별(ko/en/ja) 설치 비중, 제거율/평점 추이 | `ja-JP` 등 다국어 확장 및 설명 B안 순차 테스트 반영 |
