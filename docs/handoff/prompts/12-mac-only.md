# 12. 맥 전용 묶음 (잠금 해제 후 이 맥에서만: `7.5`·`M5`·`M11`·`M15`·`7.7`·`M-sign`·맥 빌드)

- **언제 쓰나**: Windows PC로 옮긴 뒤, 맥 실기·맥 자체 서명 빌드·맥 릴리스 초안 등 **macOS에서만 할 수 있는 남은 일**을 이 맥(`~/Desktop/Architecture/screen-ink`)에서 몰아서 마칠 때
- **누가**: 사용자(맥 화면 잠금 해제 · 권한/알림 허용 · 키체인 `.p12` 백업 · 실제 잠금/잠자기/모니터 분리 · 접근성/마이크 눈·귀 확인) + 맥 에이전트(업데이트 로그/소켓/드라이브 확인 · 맥 서명 빌드 · 문서/진척 갱신)
- **사전 조건**: 이 맥(`~/Desktop/Architecture/screen-ink`), `v0.4.0` 공개 완료 상태(2026-11-30 태그 `18db228`), 키체인에 `Shookshok Self Sign` 존재
- **사용자 승인 필요 여부**: **예** (맥 잠금 해제, 시스템 설정 변경, 스크립트 알림 허용, 실제 마이크 녹음, 키체인 백업, 외부 릴리스 게시)
- **대상 진척 id**: `7.5` (맥 `0.3.2→0.4.0` 자동 업데이트), `M5`, `M11`, `M15`, `7.7` (S13 macOS 몫), `M-sign` 보충, 최종 맥 빌드 `9683203` 트레이 실화면

```text
슉쇽(screen-ink)의 맥 전용 남은 실기·확인·빌드 절차를 이 맥에서 순서대로 진행한다.
모든 보고와 문서·커밋 메시지는 한국어로 쓴다(코드 식별자·명령·경로만 원문). 사실을 지어내지 말고 확인 못 한 값은 [미확인]으로 적는다.

[저장소 위치]
- ~/Desktop/Architecture/screen-ink 에서 시작 전 깨끗한 상태에서 git fetch origin && git checkout feat/foundation && git pull --rebase origin feat/foundation 으로 최신을 맞춘다.

[먼저 읽을 문서]
- docs/plans/2026-11-28/human-checklist.md (§3-4 M11, §3-5 M15, §4-4(맥) 7.7 S13, §6-5 M5, 부록 표)
- docs/release/runbook-0.4.0.md (§3 맥 빌드·초안, §7 게시 뒤 0.3.2→0.4.0 자동 업데이트 실기)
- docs/release/checklist-2.md (§2 macOS 서명·DR, §3 자동 업데이트, §11.2)
- docs/handoff/mac-self-sign.md (§1~§3)
- docs/qa/2026-11-29/tray-icon-legibility.md (고침(X10))

[할 일 단계]
1. [`7.5` 맥 `0.3.2 → 0.4.0` 자동 업데이트 실기 (가장 먼저 — 아직 0.3.2가 깔려 있을 때)]
   - 에이전트 몫: `/Applications/Shookshok.app` 현재 버전이 `0.3.2`인지 확인하고, 앱을 끈 뒤 아래 명령으로 5초 지연을 걸어 실행한다:
     SCREEN_INK_UPDATE_DELAY_SECS=5 /Applications/Shookshok.app/Contents/MacOS/screen-ink
     (실행 파일 이름은 `ls /Applications/Shookshok.app/Contents/MacOS/`로 먼저 확인)
   - 사용자 몫: 화면 위 `0.4.0` 새 판 알림 섬에서 `[지금 업데이트]` 클릭 → 교체 및 자동 재실행 확인 → `F1`·`F2`를 눌러 화면 기록·손쉬운 사용 권한이 풀리지 않고 유지되는지 확인(첫 캡처 때 macOS가 "화면·오디오 직접 접근"을 다시 물으면 `[허용]`).
   - 에이전트 몫: `defaults read /Applications/Shookshok.app/Contents/Info.plist CFBundleShortVersionString` 출력이 `0.4.0`인지 확인.

2. [최종 맥 빌드(`9683203` 이후 `0.4.0`) 트레이 아이콘 실화면 확인]
   - 사용자 몫: 밝은 메뉴 막대 ↔ 어두운 메뉴 막대를 오가며 평상 · 단축키 꺼짐(`` ⌥` ``) · 녹화 중(`F3`) 아이콘이 메뉴 막대 배경과 뚜렷이 구별되는지 확인(X10 고침 실화면 확인).

3. [`M5` 맥 알림 배너가 떠 있을 때 F2 창 강조 거르기]
   - 사용자 몫: 시스템 설정에서 알림이 허용된 앱의 실제 macOS 알림 배너가 오른쪽 위에 뜨는 순간(5초 이내), 그 아래 둔 텍스트 편집기 빈 창 위로 커서를 두고 `F2`를 눌러 알림 배너를 거르고 텍스트 편집기만 강조하는지 확인.

4. [`M11` 맥 시스템 사건(잠금·잠자기·모니터 분리) + 지역 시각]
   - 사용자 몫:
     ① `⌃⌘Q` 화면 잠금 → 암호 입력 해제 → `F1`·`⌥1` 정상 확인
     ② Apple 메뉴 › 잠자기 → 10초 뒤 깨우기 → `F1`·`⌥1` 정상 확인
     ③ 외장 모니터 케이블 분리(3초) → `F1` → 재연결(2초) → `F1` 정상 확인
     ④ 설정 › 단축키 › `[PDF로 받기]` 저장 → 파일명·본문 날짜(`YYYY-MM-DD`)가 KST 현재 날짜(오전 9시 이전 포함)와 일치하는지 확인.

5. [`M15` 맥 F3 녹화 잠금·잠자기 자동 중지 + 마이크 싱크]
   - 사용자 몫:
     ① `F3` 녹화 섬 마이크 아이콘 **켬** → 1초 카운터 또는 손뼉에 맞춰 `"하나, 둘, 셋, 짝"` 15초 녹화 → `F3` 중지 → QuickTime Player로 영상·소리 싱크 눈·귀 확인.
     ② `F3` 5초 녹화 중 `⌃⌘Q` 잠금 및 Apple 메뉴 › 잠자기를 각각 시험해 자동 중지·MP4 저장 및 재생 확인.
   - 에이전트 몫: `Shookshok.log` 자동 중지 로그 및 `ffprobe` 오디오/비디오 스트림 보조 확인.

6. [`7.7(S13)` 맥 동작·투명도 줄이기]
   - 사용자 몫: 시스템 설정 › 손쉬운 사용 › 디스플레이에서 **`동작 줄이기`**, **`투명도 줄이기`**를 켠 뒤 메뉴 막대 팝오버·설정 창·`F1` 툴바·`⌥2` 확대 섬을 눈 확인 → 확인 후 **두 설정을 반드시 끔으로 원복**.

7. [`M-sign` 인증서 백업 및 받는 맥 안내 그림 1장]
   - 사용자 몫: 키체인 `Shookshok Self Sign`의 `.p12`(암호 설정)가 안전한 개인 백업(Bitwarden `ops` 등)에 보관돼 있는지 확인(대화·저장소 업로드 절대 금지) + 받는 맥의 `시스템 설정 › 개인정보 보호 및 보안 › 그래도 열기` 스크린숏 1장(개인정보 0, `site/support/`용).

8. [참고 — 맥 빌드·서명·릴리스 명령 (다음 맥 판을 낼 때만 사용)]
   - 키체인/DR 확인: `security find-identity -v -p codesigning` · `cat target/mac-dr.txt`
   - 서명 빌드: `APPLE_SIGNING_IDENTITY="Shookshok Self Sign" sh scripts/mac-build-dmg.sh`
   - 서명 검증: `codesign --verify --deep --strict target/release/bundle/macos/Shookshok.app` · `codesign -dr - target/release/bundle/macos/Shookshok.app`
   - 초안 업로드: `APPLE_SIGNING_IDENTITY="Shookshok Self Sign" sh scripts/release-mac.sh "<노트1>" "<노트2>" "<노트3>"`

[기대값]
- `7.5`: `0.3.2 → 0.4.0` 자동 업데이트 뒤 버전 `0.4.0`, 화면 기록·손쉬운 사용 권한 유지.
- `9683203` 트레이: 밝은/어두운 메뉴 막대에서 3상태 명확히 구별.
- `M5`: 알림 배너를 거르고 뒤 창만 주황 테두리 강조.
- `M11`: 잠금·잠자기·모니터 분리 뒤 `F1`·`⌥1` 즉시 정상, PDF 날짜 KST 일치.
- `M15`: 오디오·비디오 싱크 체감 오차 없음, 잠금·잠자기 시 자동 중지 및 MP4 재생.
- `7.7(S13 맥)`: 동작·투명도 줄이기에서도 글자·테두리 깨짐 0.

[결과를 적을 문서와 진척 id]
- `docs/release/checklist-2.md` (§2·§3·§9.1·§11.2)
- `docs/progress/progress.json` (`7.5`, `M5`, `M11`, `M15`, 그리고 Windows `S13`까지 끝났다면 `7.7` → `done`) 갱신 후 `npm run progress` 및 `npm run progress -- --check` 실행.

[되돌리기]
- 시스템 설정 › 손쉬운 사용 › 디스플레이 `동작 줄이기`·`투명도 줄이기` 끔.
- 녹화 섬 마이크 아이콘 기본값(**끔**) 복구, 외장 모니터 재연결.
- 시험용 PDF·MP4 파일 삭제.

[커밋·푸시 규칙]
- 한국어 커밋 메시지, 내가 수정한 파일만 `git add <파일>`(`-A` 금지). MP4·`.p12`·개인정보 파일 커밋 절대 금지.
- `--force`·`--no-verify` 금지, `CARGO_TARGET_DIR` 변경 금지. 확인·문서 갱신 뒤 `feat/foundation`에 커밋·푸시.

[끝 보고 형식]
- 항목별(`7.5`, `9683203` 트레이, `M5`, `M11`, `M15`, `7.7(S13 맥)`, `M-sign`) 판정·수치
- 갱신한 문서·진척 id, 실행한 검사 / 미실행 검사
- 시스템 설정 원복 및 시험 파일 정리 확인, 커밋·푸시 해시
```
