# 브랜드 — 공식 아이콘 · 앱 이름 · 개발자 표기

2026-11-26 결정(사용자)

| 항목 | 값 | 상태 |
|---|---|---|
| 공식 앱 아이콘 | 최종 시안 **22번 검은 조리개** | **반영 끝**(이 문서 1장) |
| 한글 앱 이름 | **`슉쇽`** — 한글로 쓸 수 있는 곳은 전부(앱 화면, 시작 메뉴·설치된 앱 목록, 한국어 문서) | **반영 끝**(3장) |
| 영문 표기 | **`Shookshok`** — 영어로만 쓰는 곳(앱 영어 화면·영어 스토어 설명·사이트 영어 부분·영문 병기). 2.1.7에서 옛 `ShookShok`을 바꿨다. 예외: MSIX 패키지 ID `C9149C5D.ShookShok`·winget ID `SsamUniverse.ShookShok`(이미 등록된 식별자라 바꿀 수 없다). Partner Center 예약 이름과 MSIX 표시 이름도 2.1.10부터 `슉쇽 (Shookshok)` | **반영 끝**(3장) |
| 파일·폴더 이름 | **`Shookshok`** — 실행 파일·설치 폴더·사진 폴더·설정 폴더·캡처 파일 이름 틀·내보내기 파일 | **반영 끝**(3장) |
| 앱 고유 ID | **`com.ssamuniverse.shookshok`** (가진 도메인 `ssamuniverse.com`을 거꾸로, ID는 소문자 관례) | **반영 끝**(3장). 배포 뒤에는 바꾸지 않는다 |
| 개발자 | **`찰떡쌤 · 스파크쌤`** | **반영 끝**(2장) |
| 라이선스 | **MIT 유지** | **반영 끝**(4장) |

## 1. 공식 앱 아이콘

![공식 아이콘](official/Shookshok-icon-256.png)

- **모양:** 먹색 무광 6날 카메라 조리개 원반. 날개 사이 빈 공간이 흰 만년필 펜촉 실루엣(음각)이고, 펜촉 숨구멍에만 주황 점 하나. 캡처(조리개)와 판서(펜촉)를 한 기호로 묶었다.
- **형태:** 원형. **원 바깥은 투명**(둥근 사각 타일 없음). 1024 캔버스에 지름 880px, 원 아래 옅은 그림자는 캔버스 안에서 끝난다.
- **색:** 먹색·흑연 명암 + 흰 펜촉 + 주황(`#FF6A1A` 근처) 한 점. 이 밖의 색을 더하지 않는다.
- **원본:** [`official/Shookshok-icon-1024.png`](official/Shookshok-icon-1024.png) (1024×1024 RGBA). 모든 규격은 이 파일 하나에서 만든다. 고치지 말고, 바꿀 때는 새 원본으로 통째로 갈아 끼운다.
- **선정 기준:** 6날 조리개 + 음각 펜촉 실루엣 + 주황 숨구멍 점(`#FF6A1A` 계열) 단일 원형 심볼 채택.

### 1.1 규격별 파일

다시 만들 때: `apps/screen-ink`에서 `npx tauri icon src-tauri/icons/app-icon.png -o <임시 폴더>` → 아래 파일만 `src-tauri/icons/`로 복사(android·ios 폴더는 쓰지 않음).

| 쓰는 곳 | 파일 | 크기 |
|---|---|---|
| 원본(입력) | `apps/screen-ink/src-tauri/icons/app-icon.png` | 1024 (공식 원본과 같은 파일) |
| Windows exe·설치본·작업 표시줄 | `icons/icon.ico` | 16 · 24 · 32 · 48 · 64 · 256 |
| macOS 앱 | `icons/icon.icns` | 16 ~ 1024(@2x 포함) |
| Tauri 번들 PNG | `icons/32x32.png` · `64x64.png` · `128x128.png` · `128x128@2x.png` · `icon.png` | 32 · 64 · 128 · 256 · 512 |
| Microsoft Store·MSIX 타일 | `icons/Square30x30Logo.png` … `Square310x310Logo.png`(9종) · `StoreLogo.png` | 30 ~ 310 · 50 |
| 앱 안 아이콘(`AppIcon.svelte`) | `packages/ink-ui/src/lib/icons/app-icon-32.png` · `-64` · `-128` | 보이는 크기의 2배를 고른다(16→32, 24~32→64, 56~64→128) |
| 트레이 원본 | `crates/tauri-plugin-screen-ink/assets/tray-app-32.png` | 32 (`icons/32x32.png`와 같은 파일) |
| 문서·홍보용 | `docs/brand/official/Shookshok-icon-256.png` | 256 |

`tauri.conf.json`의 `bundle.icon` 목록(32 · 128 · 128@2x · icns · ico)은 그대로다. 파일만 바뀌었다.

### 1.2 트레이 아이콘

![트레이 세 상태](official/tray-states.png)

왼쪽 = 밝은 작업 표시줄, 오른쪽 = 어두운 작업 표시줄. 위는 32px를 4배로 키운 것, 아래는 실제 크기 32 · 24 · 16px.

| 상태 | 그림 | 어두운 작업 표시줄 |
|---|---|---|
| 준비 | 공식 아이콘 32px 그대로 | 원 둘레에 밝은 고리(55%) — 먹색 원이 바탕에 묻히지 않게 |
| 꺼짐(단축키 잠시 끔) | 회색으로 바랜 아이콘 45% + 대각선 한 줄 | 고리 30% |
| 녹화 중 | 큰 빨간 원 + 바깥 고리(아이콘처럼 원형) | 고리가 밝은 색 |

- 코드: `crates/tauri-plugin-screen-ink/src/tray_art.rs`. 내장 PNG를 풀어 상태별로 덧그린다. 32px 한 벌을 만들고 Windows가 16·20·24로 줄인다.
- 모양만으로도 세 상태가 갈린다(색을 못 보는 사람도). 시험: `cargo test -p tauri-plugin-screen-ink tray_art`.
- macOS 트레이(단색 템플릿 16pt)는 아직 없다. 맥판 때 조리개 외곽선만 남긴 단색형을 따로 만든다.

### 1.3 쓰는 규칙

- 원 그대로 쓴다. 둥근 사각 타일 위에 다시 얹지 않는다(Windows·앱 안·문서). **예외: macOS**. macOS 26(Tahoe)은 둥근 사각이 아닌 아이콘을 회색 타일에 넣어 보여 준다고 알려져 있다 **[맥판 때 확인]**. 맥판에서는 같은 조리개를 둥근 사각에 넣은 맥 전용 원본을 따로 만들어 `icon.icns`만 그것으로 뽑는다.
- 늘이기·회전·색 바꾸기·외곽선 더하기 금지. 어두운 바탕에서 묻힐 때만 원 둘레 밝은 고리를 쓴다(트레이 규칙과 같음).
- 최소 크기 16px. 16px에서는 펜촉이 작은 점으로만 남는다. 정상이다.
- 앱 이름과 함께 놓을 때는 아이콘 왼쪽, 이름 오른쪽(트레이 메뉴·설정 창 사이드바와 같음).

### 1.4 확인한 것과 못 한 것

| 항목 | 결과 |
|---|---|
| ico 안 크기 | 16 · 24 · 32 · 48 · 64 · 256 (파일 머리 읽어 확인) |
| icns 안 크기 | 16 ~ 1024 12종 |
| 트레이 3상태 × 밝기 2 | 그림으로 확인(위 그림), 시험 3개 통과 |
| 앱 안 아이콘 | ink-ui 미리보기 트레이 메뉴·설정 창, 라이트·다크에서 불러와짐 확인 |
| 실제 Windows 작업 표시줄·트레이에 띄워 보기 | **안 함** — 다음 실제 앱 실행 때 |
| 16px 트레이 3상태 사람 눈 구분 검사(07 `0.4c`) | **안 함** |

## 2. 개발자 표기 규칙

- **저작권 줄**: **`© 2026 [찰떡 마스코트] 찰떡쌤 · [스파크 마스코트] 스파크쌤 · MIT 라이선스`** (스토어 저작권 칸: `© 2026 찰떡쌤 · 스파크쌤. MIT License.`)
- **앱 이름+버전**: `슉쇽 · v{version}` 아래 줄에 저작권 표기
- **첫 화면 / 안내**: `만든 이: [찰떡 마스코트] 찰떡쌤 · [스파크 마스코트] 스파크쌤` (영문: `Made by [찰떡] Chaltteok-ssaem · [스파크] Spark-ssaem`)
- **순서 규칙**: 항상 `찰떡쌤` → `스파크쌤` 순서로 나란히 표기한다.
- **계정에 묶인 이름은 계정 그대로 둔다**(정책 검증 대상):
  - **MSIX 게시자 표시 이름**(`msix.config.json`의 `publisherDisplayName`)은 `찰떡쌤`이다. Partner Center 계정의 게시자 표시 이름과 글자까지 같아야 Store 업로드 검증을 통과한다.
  - **IARC 연령 등급의 회사 이름**도 등록한 계정 이름 그대로 둔다.
- **Store 목록의 공동 표기**: 공동 표기는 게시자 칸 대신 목록의 두 칸에 쓴다(한국어·영어 목록 모두).
  - **개발자(Developed by)**: 한국어 `찰떡쌤 · 스파크쌤`, 영어 `Chaltteok-ssaem · Spark-ssaem`
  - **저작권(Copyright and trademark info)**: `© 2026 찰떡쌤 · 스파크쌤. MIT License.`
- **코드 서명 정책(SignPath)**
  - 작성자·검토자 칸에는 두 사람을 적는다.
  - 승인자(Approver) 칸에는 SignPath에서 서명 요청을 실제로 승인하는 계정 보유자만 적는다(현재 `찰떡쌤`). 다른 사람이 승인 권한을 받으면 그때 더한다.
- **마스코트 규격**: 줄 안에서는 14~20px(`packages/ink-ui/src/lib/icons/chaltteok@1x.webp`, `@2x.webp`, `spark@1x.webp`, `@2x.webp`), 첫 화면에서는 32px 사용. 찰떡쌤 아이콘은 원형 프로필(얼굴 확대) 그림을 1024px 원본에서 20px·48px로 줄인 무손실 WebP다.

## 3. 앱 이름 — 바꾼 자리(2026-11-26)

**표기 규칙(사용자):** 한글로 쓸 수 있는 곳은 **슉쇽**, 영어로만 쓰는 곳은 **Shookshok**, 파일·폴더 이름은 **Shookshok**, 앱 고유 ID는 소문자 `com.ssamuniverse.shookshok`.

이름 상수: `crates/tauri-plugin-screen-ink/src/lib.rs`의 `APP_NAME = "슉쇽"`(화면 문구), `APP_DIR = "Shookshok"`(폴더·파일 이름). Rust 화면 문구는 이 둘을 쓴다.

| 자리 | 전 | 후 |
|---|---|---|
| `tauri.conf.json` `productName` | `screen-ink` | `Shookshok` — 실행 파일 `Shookshok.exe`, 설치 폴더, 설치 파일 이름, 맥 `Shookshok.app` |
| 같은 파일 `identifier` | `kr.screenink.desktop` | `com.ssamuniverse.shookshok` |
| 시작 메뉴·설치된 앱 목록 이름 | `screen-ink` | **슉쇽** — 스토어판(MSIX)은 패키지 표시 이름 `슉쇽`(MSIX 흐름이 매니페스트에 넣는다). 맥은 `Info.plist`의 `CFBundleDisplayName = 슉쇽`(Dock·Launchpad). **NSIS 설치본만 아직 `Shookshok`** — Tauri NSIS에 바로가기 이름 칸이 없어 설치 후크로 바꿔야 하고, 실제 설치로 시험한 뒤 넣는다 |
| `apps/screen-ink/index.html` 제목 · 로그 파일 이름 · 시작 실패 문구 | `screen-ink` | `슉쇽` · `Shookshok` · `슉쇽을 시작하지 못했어요` |
| 트레이 풍선말 · 팝오버 창 제목 · 트레이 메뉴 머리 · `aria-label` | `screen-ink`, `screen-ink 메뉴` | `슉쇽`, `슉쇽 메뉴` |
| 설정 창 제목 · 사이드바 브랜드 · 파일 대화상자 필터 | `screen-ink 설정`, `screen-ink` | `슉쇽 설정`, `슉쇽` |
| 설정 › 정보 | 버전 · 오픈소스 고지 | + `만든 이: [찰떡] 찰떡쌤 · [스파크] 스파크쌤` · `라이선스 MIT` 줄, 맨 아래 `슉쇽 · v버전` + `© 2026 [찰떡] 찰떡쌤 · [스파크] 스파크쌤 · MIT 라이선스` |
| 첫 실행 안내 | `screen-ink가 준비됐어요` | `슉쇽이 준비됐어요` + `만든 이: [찰떡] 찰떡쌤 · [스파크] 스파크쌤` |
| 기본 저장 폴더 | `사진\screen-ink` | `사진\Shookshok` |
| 설정 폴더 | `%APPDATA%\screen-ink` | `%APPDATA%\Shookshok`. **새 폴더가 없고 옛 폴더가 있으면 시작할 때 한 번 옮긴다**(Windows는 폴더 이름 대소문자를 가리지 않아 `shookshok`과 같은 폴더) |
| 포터블 표시 파일 | `screen-ink.portable` | `Shookshok.portable`. 옛 이름도 포터블로 본다 |
| 파일 이름 기본 틀 · 이름이 비면 쓰는 이름 | `screen-ink_{yyyy}…`, `screen-ink` | `Shookshok_{yyyy}…`, `Shookshok` |
| 설정 내보내기 파일 · `"app"` 칸 | `screen-ink-settings-날짜.json`, `screen-ink` | `Shookshok-settings-날짜.json`, `shookshok`(파일 안의 식별 값이라 ID처럼 소문자. 가져오기는 이 칸을 보지 않아 옛 파일도 그대로 읽힌다) |
| 오류 문구 | `이 파일은 screen-ink 설정이 아니에요` | `이 파일은 슉쇽 설정이 아니에요` |
| 섬·오버레이·핀 창 제목(안 보임) · 로그 문장 | `screen-ink island` 등 | `Shookshok island` 등 |
| 안내 사이트(`site/`) | `screen-ink`, 주황 점 | 한국어 `슉쇽`·영어 `Shookshok`, 제목·바닥 `슉쇽 Shookshok`, 앱 아이콘(`site/icon.png`, 파비콘 겸) |
| 스토어 등록 자료 | 앱 이름 미정, `© 2026 screen-ink contributors` | 한국어 `슉쇽`·영어 `Shookshok`, `© 2026 찰떡쌤 · 스파크쌤. MIT License.` |
| `LICENSE` · `README.md` 제목 | `djqanrudgns12`, `screen-ink (가칭)` | `찰떡쌤 · 스파크쌤`, `슉쇽 (Shookshok)` |
| 브랜드 그림 파일 | `shookshok-icon-*.png` | `docs/brand/official/Shookshok-icon-1024.png` · `-256.png` |

그대로 둔 것(사용자에게 안 보임): 저장소·폴더 이름 `screen-ink`, 크레이트 `tauri-plugin-screen-ink`·`ink-*`, npm `@screen-ink/*`, 플러그인 이름과 명령 `plugin:screen-ink|…`, 이벤트 `screen-ink://…`, 트레이 ID, 스레드 이름. GitHub 주소(`djqanrudgns12/screen-ink`)도 그대로.

ID를 바꾸면서 달라지는 것: Tauri가 ID로 정하는 폴더(로그 `%LOCALAPPDATA%\com.ssamuniverse.shookshok\logs`, WebView2 데이터)가 새로 생긴다. 예전 폴더의 웹뷰 데이터는 쓰지 않는다(설정은 위처럼 옮김).

## 4. 라이선스 — MIT 유지

- 공개 오픈소스 저장소 및 코드 서명 정책과의 호환을 위해 MIT 라이선스를 유지한다.
- 저작권 표기는 **`© 2026 [찰떡] 찰떡쌤 · [스파크] 스파크쌤 · MIT 라이선스`** 형식으로 통일한다(`LICENSE` 및 스토어 메타데이터 포함).

## 5. 남은 일

- 실제 앱에서 이름·아이콘·정보 페이지 확인(트레이 풍선말, 설치 폴더 이름).
- 맥판: 둥근 사각 아이콘 원본, 트레이 단색 템플릿.
- Partner Center 예약 이름은 `슉쇽 (Shookshok)`이다(2026-12-22 표기 변경). MSIX 표시 이름(`msix.config.json`의 `displayName`)은 예약 이름과 글자 하나까지 같아야 제출된다.
- NSIS 설치본의 시작 메뉴·설치된 앱 이름을 `슉쇽`으로(설치 후크, 실제 설치로 시험).
