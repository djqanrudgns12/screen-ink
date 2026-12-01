# W40 — 한글·PowerPoint 붙여 넣기(3e-paste) + 캡처 제외 창 겉모습 판정(4.8·5.5·6.4·7.7)

- 보내기: `sh docs/plans/2026-11-28/briefs/send-win.sh W40-win-paste-visuals complex` · **혼자 실행**.
- 캡처 제외 창(섬·확대 HUD·위치 지도·녹화 꺾쇠)은 시험용 변수 `SCREEN_INK_QA_CAPTURABLE=1`(284a327)로 띄운 사본에서만 찍힌다.

---

[일감 W40-win-paste-visuals — ① 3e-paste: 슉쇽으로 복사한 그림을 PowerPoint·한글에 붙여 넣어 크기·색 확인 ② 캡처 제외 창 겉모습을 시험용 변수로 찍어 규격 대조 (진척 3e-paste·4.8·5.5·6.4·7.7)]
기준: origin/feat/foundation(284a327 이후). 먼저 읽기: docs/plans/2026-11-28/human-checklist.md의 `3e-paste`·`4.8`·`5.5`·`6.4`·`7.7` 줄(절차·기대값; `check-paste.ps1` 언급이 있으면 그 스크립트를 쓴다), docs/prd/04-screens.md(섬·HUD·위치 지도·꺾쇠 규격), docs/qa/2026-11-28/screen-checklist.md, docs/qa/2026-11-28/win-screen-check.md.

준비: 릴리스 빌드 한 번 → 포터블 사본 둘: (A) 보통 사본, (B) 같은 사본을 **환경 변수 `SCREEN_INK_QA_CAPTURABLE=1`로 실행**(시작 로그에 `QA: … stays capturable`이 보여야 함). Snipaste와 겹치는 F1·F3은 시험 사본에서만 Ctrl+Alt+F1·Ctrl+Alt+F3. 띄울 내용은 개인정보 없는 시험 HTML(bench/recog/pages)·빈 메모장만.
1. **3e-paste**(사본 A): 색 견본이 있는 시험 HTML에서 F1로 알려진 크기 범위(예: 400×300 물리 px)를 복사 → (a) PowerPoint 빈 새 프레젠테이션에 Ctrl+V → COM으로 붙은 그림의 원래 픽셀 크기(PictureFormat/Export 후 PNG 크기)와 견본 화소 색을 원본과 비교 (b) 한글(HWP)이 깔려 있으면 같은 방법(HwpFrame.HwpObject COM 또는 붙인 뒤 그림 내보내기), 없으면 미실행과 까닭. 4K 200%·FHD 100% 각 1회. 판서(Alt+1) 복사 그림도 PowerPoint에 1회. 문서·프레젠테이션은 저장하지 않고 닫는다. 결과는 docs/qa/2026-11-29/win-paste.md(새).
2. **겉모습**(사본 B, 스크린숏 판정 뒤 지움): (a) F1 복사 뒤 결과 섬 (b) Alt+1 판서 섬·펜 색 고리·위치 지도(MiniMap)·칠판 미리 보기(4.8) (c) Alt+2 실시간 확대의 확대 섬(HUD)·44 px 후광·112×70 위치 지도(5.5) (d) F3 녹화 중 녹화 섬·빨간 네 귀 꺾쇠(6.4·7.7 S11). 4K·FHD 각각. 각 요소의 크기(물리 px)·위치(화면 가장자리·범위와의 거리)·색(hex)·잘림·겹침을 규격과 대조해 통과/결함. 결과는 docs/qa/2026-11-29/win-visuals.md(새) — 스크린숏은 넣지 않고 수치만.
3. 사본 B를 끄고, 시험용 변수가 다른 실행에 남지 않았는지(새 셸에서 변수 없음) 확인.
고치기: 없음(측정·확인만). 결함은 재현 순서와 함께 적는다.
커밋: 문서만. 메시지 한국어.
끝 보고: 붙여 넣기 표(앱·배율·원본 크기→붙은 크기·색 차), 겉모습 표(요소·규격·측정·판정), 결함 목록, 커밋 해시. 사용자에게 보이는 보고와 모든 출력은 한국어로 쓴다. 맡은 범위는 묻지 않고 끝내고 커밋까지 한다.
