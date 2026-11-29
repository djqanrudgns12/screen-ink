# 02. Microsoft Store 계정 인증·제출·설치 확인 (`D1`·`D5`·`D6`)

- **언제 쓰나**: Microsoft Partner Center 개인 개발자 계정을 등록·인증(`D1`)하고, 스토어용 `.msix` WACK 통과 및 심사 제출(`D5`), 공개 후 `winget`·학교 PC 설치(`D6`)를 순서대로 진행할 때
- **누가**: 사용자(신분증·셀카 인증·이름 예약·WACK GUI·Partner Center 제출·학교 PC 설치) + Windows 에이전트(스토어 `.msix` 포장·자료 정리·`winget` 검색·문서/진척 갱신)
- **사전 조건**: 순서 엄수 **`D1` → `D5` → `D6`**. `D4` 등록 자료·로고·스크린숏 12장(`docs/store/screenshots/{ko,en}/`) 준비 완료
- **사용자 승인 필요 여부**: **예** (신분증·셀카 본인 확인, 외부 스토어 제출, 앱 설치)
- **대상 진척 id**: `D1`, `D5`, `D6`

```text
슉쇽(screen-ink)의 Microsoft Store 등록 절차(D1 → D5 → D6)를 순서대로 진행한다.
모든 보고와 문서·커밋 메시지는 한국어로 쓴다(코드 식별자·명령·경로만 원문). 사실을 지어내지 말고 확인 못 한 값은 [미확인]으로 적는다.

[저장소 위치]
- C:\dev\screen-ink (다르면 찾아서 이동). 시작 전 깨끗한 상태에서 git fetch origin && git checkout feat/foundation && git pull --rebase origin feat/foundation 으로 최신을 맞춘다.

[먼저 읽을 문서]
- docs/plans/2026-11-28/human-checklist.md (§2-1 D1, §2-2 D5, §2-3 D6)
- docs/store/microsoft-store-listing.md (한·영 설명·제품 기능·검색어·IARC·Notes for certification·스크린숏 규격)
- docs/store/msix-packaging.md (§2~§4)
- docs/store/privacy-policy.ko.md · docs/store/privacy-policy.en.md
- docs/qa/2026-11-29/win-install.md (스크린숏 03·04 하단 도구 막대 참고 사항)

[할 일 단계 — 순서 엄수: D1 → D5 → D6]
1. [1단계 D1 — Partner Center 계정·앱 이름 예약]
   - 사용자 몫:
     * https://storedeveloper.microsoft.com/ 또는 https://partner.microsoft.com/dashboard 에서 개인 개발자(Individual, 무료) 등록.
     * 게시자 표시 이름(Publisher display name)에 정확히 `찰떡쌤` 입력(등록 후 변경이 어려움).
     * 신분증 촬영·셀카 본인 확인 완료 후 승인 대기(1~3일).
     * 승인되면 Apps and games › New app 에서 한국어 `슉쇽`, 영어 `ShookShok` 예약 후 발급된 `CN=...`(Publisher)과 Identity Name을 에이전트에게 전달한다(비밀값·개인 신분 정보는 전달하지 않는다).
   - 에이전트 몫:
     * `docs/store/microsoft-store-listing.md`의 개인정보 처리방침 URL이 로그인 없이 `200 OK`로 열리는지(`https://github.com/djqanrudgns12/screen-ink/blob/main/docs/store/privacy-policy.ko.md` 및 `https://ink.ssamuniverse.com/privacy/`) 확인한다(`feat/foundation`의 최신 변경이 `main`에 반영됐는지 함께 점검).

2. [2단계 D5 — 스토어용 MSIX 빌드 · WACK · 인증 제출]
   - 에이전트 몫:
     * 사용자가 전달한 `<예약 Identity>`와 `CN=<발급값>`으로 스토어용 무서명 `.msix`를 빌드·검증한다(저장소 밖 경로 사용):
       powershell -NoProfile -ExecutionPolicy Bypass -File scripts/package-msix.ps1 -Channel store -OutDir C:\dev\out\store -PackageName "<예약 Identity>" -Publisher "CN=<발급값>" -Verify
     * 제출용 자산 목록(`docs/store/assets/store-tile-300x300.png`, `docs/store/assets/store-hero-1920x1080.png`, `docs/store/screenshots/{ko,en}/01~06.png`)과 `docs/store/microsoft-store-listing.md` §2·§3·§5(IARC)·§6(`Notes for certification`) 입력 문구를 정리해 둔다.
     * 참고: `docs/qa/2026-11-29/win-install.md`에 기록된 대로 `03-screen-draw.png`·`04-whiteboard.png`는 하단 도구 막대가 화면 위 2/3를 벗어나므로 제출 때 포함 여부를 사용자가 결정하도록 알린다.
   - 사용자 몫:
     * Windows 시작 메뉴에서 `Windows App Certification Kit`(WACK) 실행 → `Validate a Windows app` → 생성된 `.msix` 선택 → 기본 테스트 `PASSED` 확인(실패 항목이 있으면 로그 경로를 에이전트에게 전달).
     * Partner Center 새 제출 화면에서 GitHub Variables(`STORE_PACKAGE_NAME`, `STORE_PUBLISHER`) 반영 여부 확인 후 메타데이터·스크린숏·로고·IARC·`Notes for certification`을 입력하고 `[Submit to the Store]` 클릭.

3. [3단계 D6 — 공개 후 winget 및 학교 PC 허용 확인]
   - 사용자 몫: 스토어 공개 후 받은 `StoreID`(예: `9N...`)로 일반 Windows PC와 학교 PC에서 각각 설치·실행을 확인한다:
     winget search --source msstore ShookShok
     winget install <StoreID> --source msstore
     설치된 슉쇽을 실행해 `F1`·`Alt+1` 동작 확인.
   - 에이전트 몫: 일반 PC에서의 `winget search` 출력·설치·실행 결과를 확인하고 문서와 진척에 반영한다.

[기대값]
- D1: Partner Center 계정 `Verified`, `슉쇽`/`ShookShok` 예약 완료, `CN=...` 및 `StoreID` 확보.
- D5: WACK 로컬 검증 `PASSED`, Partner Center 인증 심사 `Passed` 및 Microsoft Store 공개.
- D6: 일반 PC 및 학교 PC에서 Microsoft Store 서명 앱으로 경고 없이 설치 및 `F1`·`Alt+1` 정상 실행.

[결과를 적을 문서와 진척 id]
- `docs/store/microsoft-store-listing.md` (§0·§1·§7에 예약 Identity·`StoreID`·`CN=...` 요약 기록 — 개인 신분 정보 0)
- `docs/release/checklist-2.md` §8.2
- `docs/progress/progress.json` (`D1`, `D5`, `D6`) 갱신 후 `npm run progress` 및 `npm run progress -- --check` 실행.

[되돌리기]
- D1: 앱 이름 예약은 제출 전이면 Partner Center에서 취소 가능(계정 자체는 영구 계정이므로 신중히 입력).
- D5: 심사 통과 후 비공개 전환은 Partner Center에서 `Hidden` 또는 `Stop selling/acquisition`.
- D6: `winget uninstall <StoreID>` 또는 Windows 설정 › 앱 › 설치된 앱에서 `슉쇽` 제거.

[커밋·푸시 규칙]
- 한국어 커밋 메시지, 내가 수정한 문서만 `git add <파일>`(`-A` 금지). 개인정보·인증 토큰 커밋 금지.
- `--force`·`--no-verify` 금지, `CARGO_TARGET_DIR` 변경 금지. 푸시 권한 유무에 따라 푸시 또는 커밋만 하고 보고.

[끝 보고 형식]
- 단계별(`D1`·`D5`·`D6`) 진행 결과 및 현재 상태(완료/대기/막힘)
- WACK 판정 및 `winget` 실행 결과
- 갱신한 문서·진척 id
- 실행한 검사 / 미실행 검사
- 커밋·푸시 해시, 남은 일
```
