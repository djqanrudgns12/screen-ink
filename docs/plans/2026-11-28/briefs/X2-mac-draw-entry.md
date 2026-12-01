# X2 — 맥 판서 진입 ≤ 150 ms (`3-DRAW-MAC`, P1)

- 보내기: 브리지 `codex` `deep`(Astra high), 자기 worktree. 실기 측정은 총괄이 설치판으로 한다(Codex는 코드·시험까지).

---

[일감 X2-mac-draw-entry — 맥 판서 진입 p95 ≤ 150 ms(평소·확대에서 넘어올 때) (PRD-3차 §5.1, 진척 `3-DRAW-MAC`·`5.3`)]
사용자에게 보이는 보고와 모든 출력은 한국어로 쓴다(커밋 메시지·주석·문서 포함, 코드 식별자·명령·경로만 원문). 맡은 범위는 묻지 않고 끝내고, 자기 브랜치에 커밋·푸시까지 한다.

작업 폴더(꼭 따로): 저장소 /Users/bodyking/Desktop/Architecture/screen-ink 에서
  git fetch origin && git worktree add ../screen-ink-wt/x2-mac-draw -b r3/x2-mac-draw origin/feat/foundation
그 worktree 안에서만 고친다. 끝나면 `git push -u origin r3/x2-mac-draw`. feat/foundation에 직접 푸시하지 않는다. 앱을 띄우거나 키·마우스를 보내지 않는다(실기는 총괄이 한다).

맥 실측(2026-11-28, 0.3.1 서명판, 4K 200% 주 화면, 앱 기록 `mode enter draw` 줄):
- 평소 Option+1: 130~153 ms(n=11) — 대부분 `ui paint` 81~88 ms, capture 36~46 ms.
- 확대(Option+2) 중 Option+1: 169~190 ms(n=12) — `hide` 41~51 ms(돋보기 숨김 + 화면 갱신 기다림, crates/ink-app/src/live_zoom.rs `end_zoom_settled`), capture 26~37 ms, `ui paint` 83~97 ms.
- 정지 배경은 사용자 프로토콜로 4K BMP를 통째로 넘긴다(crates/tauri-plugin-screen-ink/src/overlay.rs `serve` → `ink_domain::bmp::encode`, 맥 주소 `frame_url`). Windows는 W16에서 공유 메모리로 바꿔 4K 판서 123 ms가 됐다(docs/benchmark/2026-11-27-windows.md M4 절).

할 일:
A. 확대에서 넘어올 때: 맥 돋보기(crates/ink-platform-macos/src/magnifier.rs, SCStream 우리 앱 제외)가 이미 받는 최신 화면을 판서 배경으로 넘겨 숨김 기다림과 다시 찍기를 건너뛴다(확대 배율이 아닌 원래 화면 프레임이어야 한다 — 우리 앱 창·커서가 안 들어가는지 확인). 포트에 새 메서드가 필요하면 기본 구현을 두어 Windows·가짜 구현은 그대로 둔다.
B. 평소 진입의 `ui paint`: 웹 화면이 4K BMP를 받아 그리는 시간을 줄인다. 후보: 배경을 웹 화면이 아니라 맥 네이티브 정지 층(crates/ink-platform-macos/src/freeze.rs, 캡처에서 이미 씀) 위에 두고 웹 화면은 투명하게 획만 그리기 / 디코딩이 싼 형식·크기로 넘기기 / 첫 그림을 기다리지 않고 보여 주기. 판서 안 휠 확대·복사·저장(원본은 Rust가 합성)·칠판이 그대로 되는지 시험으로 지킨다. 화면 품질(흐림·어긋남)을 깎지 않는다.
완료 기준: 바뀐 경로의 단위 시험 + 기존 시험 통과, 기록 줄(`mode enter draw … (from zoom, …)`)에 새 경로가 보이게(예: `frame reused`). 실측 목표(총괄이 잼): 평소·확대에서 넘어올 때 모두 p95 ≤ 150 ms.
고칠 범위: crates/ink-platform-macos/src/magnifier.rs·freeze.rs·window.rs, crates/ink-app/src/live_zoom.rs·draw.rs·ports.rs(기본 구현만 추가), crates/tauri-plugin-screen-ink/src/overlay.rs의 **맥·공통 부분만**(cfg(windows) `post_draw_frame`은 Windows W23이 고치는 중 — 건드리지 않는다), packages/ink-ui/src/lib/components/DrawCanvas.svelte(맥 경로). 고치지 않는 곳: crates/ink-platform-windows.
검사(이 맥의 자원 규칙): /Users/bodyking/.local/bin/resource-guard run --profile test --wait-seconds 600 -- bash -c 'export PATH=/opt/homebrew/opt/rustup/bin:$PATH; cargo test -p ink-app -p ink-platform-macos -p tauri-plugin-screen-ink -- --test-threads=1' · 같은 방식으로 clippy -D warnings(같은 크레이트) · npm test(화면을 고쳤으면, packages/ink-ui) · sh scripts/check-windows.sh(Windows 교차 확인). 반환값 75는 자원 대기.
커밋: 한국어 메시지, 끝에 빈 줄 뒤 `Co-Authored-By: Codex <noreply@openai.com>`. force·--no-verify 금지.
끝 보고: A·B 각각 바꾼 것과 줄어들 것으로 보는 구간, 시험 결과, 브랜치·커밋 해시, 총괄이 실측할 때 볼 기록 줄.
