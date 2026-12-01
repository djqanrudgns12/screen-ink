# G4a — 스토어 등록 자료 + Windows 스크린숏·설치 브리프 (Antigravity 네온 오케스트레이션)

- 보내기: `agent-bridge ask --from claude --to antigravity --tier complex --cwd <저장소> --wait 11400 - < 이 파일의 --- 아래`
- 맡는 진척: `D4`, `7.6`(브리프만). 병렬 묶음(G3c·G4b·G4c·X4·X5)과 파일이 겹치지 않는다.

---

[일감 G4a-store — Microsoft Store 등록 자료 마무리(설명·개인정보 처리방침·로고·스크린숏 목록) + Windows 스크린숏·설치/제거 실기 브리프 W34 (PRD-3차 §5.4, 진척 D4·7.6)]
사용자에게 보이는 보고와 모든 출력은 한국어로 쓴다(커밋 메시지·주석·문서 포함, 코드 식별자·명령·경로만 원문). 맡은 범위는 묻지 않고 끝내고, 자기 브랜치에 커밋·푸시까지 한다. 착오 없이: 수치·해시·URL을 지어내지 않는다(모두 파일·명령 출력·원문에서 옮긴다).

작업 폴더: /Users/bodyking/Desktop/Architecture/screen-ink 에서
  git fetch origin && git worktree add ../screen-ink-wt/g4a -b r3/g4a origin/feat/foundation
그 worktree 안에서만 일하고 `git push -u origin r3/g4a`. feat/foundation에 직접 푸시하지 않는다. docs/progress/progress.json은 고치지 않는다. 스토어 제출·계정 작업·외부 게시는 하지 않는다(사람 몫).

고칠 수 있는 파일: `docs/store/microsoft-store-listing.md`, 새 `docs/store/privacy-policy.ko.md`·`privacy-policy.en.md`, 새 `docs/store/assets/`(로고 PNG와 만드는 스크립트), 새 `scripts/store-assets.mjs`(또는 .py), 새 브리프 `docs/plans/2026-11-28/briefs/W34-win-store-shots.md`. **고치지 않는 것**: `docs/store/msix-packaging.md`·`.github/workflows/`(X4), 앱 코드, `apps/screen-ink/src-tauri/icons/` 원본.

먼저 읽기: docs/plans/2026-11-28/PRD-3차-마무리.md §5.4·§10, docs/store/microsoft-store-listing.md·msix-packaging.md, docs/PRD.md(제품 설명), docs/prd/04-screens.md, README.md, 앱이 실제로 보내는 통신(업데이트 확인 latest-*.json, 그 밖은 없음 — docs/release/checklist-2.md의 R-NET-2 기록으로 확인).

할 일:
1. 등록 설명(한국어·영어): Microsoft Store 공식 요구(제목·짧은 설명·설명 길이 제한, 기능 목록 개수, 검색어 개수, 스크린숏 크기·개수, 로고 크기)를 Microsoft Learn 원문에서 확인하고 출처 URL을 적는다(확인 못 하면 [미확인]). 그 제한에 맞게 microsoft-store-listing.md를 고친다. 게시자 표시 이름은 "찰떡쌤"(진척 D1 메모).
2. 개인정보 처리방침(한·영): 앱이 모으는 것(없음 — 캡처·녹화는 사용자 컴퓨터에만), 보내는 것(업데이트 확인 요청만, 끌 수 있음), 기록 파일에 창 제목을 남기지 않음, 문의처는 저장소 Issues. 실제 코드·설정과 다르게 쓰지 않는다(근거 파일을 문서 끝에 적는다). 공개 저장소의 파일 주소를 개인정보 처리방침 URL로 쓴다고 listing에 적는다.
3. 로고: 원본 아이콘에서 스토어 제출용 크기(공식 문서 기준)를 만드는 스크립트와 결과 PNG. MSIX 패키지 자산(msix-packaging.md에 이미 있는 것)과 겹치면 만들지 않고 그 위치를 적는다.
4. 스크린숏 목록: 4~6장(한국어·영어 각각) — 장면, 띄울 시험 내용(개인정보 없는 시험 HTML·메모장 빈 문서만), 화면 크기, 찍는 순서.
5. 브리프 W34(보내지 않는다 — 총괄이 Windows 대기열에서 보낸다, `send-win.sh W34-win-store-shots standard` 형식, W24 형식 본보기): ① 위 목록대로 Windows 실제 화면 스크린숏(공식 크기로 잘라 `docs/store/screenshots/`에, 개인정보 0 확인) ② 7.6 NSIS 설치본 설치 → 실행 → 시작 메뉴·바탕 화면 바로 가기 → 제거 → 남은 파일·레지스트리 확인, 포터블 ZIP 풀기 → 실행 → 설정이 실행 파일 옆에 생김 → 폴더 지우기(시험 PC에서만, 결과는 docs/release/checklist-2.md가 아닌 새 `docs/qa/2026-11-29/win-install.md`).
검사: 문서·자산만이라 코드 검사 미실행. 스크립트는 한 번 돌려 결과 파일 크기를 확인한다.
커밋: 한국어 메시지, 끝에 빈 줄 뒤 `Co-Authored-By: Gemini (antigravity) <noreply@google.com>`. force·--no-verify 금지. idea-v1.html·idea-v2.html·prototype-v1.html·research/는 넣지 않는다.
시간: 3시간 안.
끝 보고: 공식 요구 표(항목·제한·출처), 바꾼·만든 파일, 로고 목록(크기), 스크린숏 목록, W34 브리프, 사람이 할 일, 브랜치·커밋 해시, 미실행.
