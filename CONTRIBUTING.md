# 기여 안내

맥·Windows 어느 쪽에서 작업해도 다른 OS에서 그대로 빌드·실행되게 하는 규칙입니다.

## 1. 준비
- **공통**: Rust(`rustup`; 판은 `rust-toolchain.toml`이 자동 선택), Node **22.23.5**(`.nvmrc` — `fnm`/`nvm` 사용 권장, npm 10.9.9), Git.
- **macOS**: Xcode Command Line Tools. Windows 대상 사전 검사를 하려면 `rustup target add x86_64-pc-windows-msvc`, `cargo install --locked cargo-xwin`.
- **Windows**: Visual Studio Build Tools(C++), WebView2 런타임. 저장소는 짧은 경로(예: `C:\dev\screen-ink`)에 두고 `git config --global core.longpaths true`. PowerShell 5.1에서는 `npm` 대신 `npm.cmd`를 씁니다(`--` 뒤 인자 보존).

## 2. 매번 하는 순서
```sh
git pull --ff-only
npm ci            # node_modules를 lockfile 그대로. OS를 바꿨으면 node_modules를 지우고 다시
npm run doctor    # 도구 버전·줄 끝·생성물·포트 점검(✗가 있으면 먼저 고친다)
npm run app:dev   # 데스크톱 앱 개발 실행(포트 1420이 비어 있어야 함)
```
- 의존성을 추가·변경할 때만 `npm install <패키지>`(Node 22의 npm으로). 그 밖에는 `package-lock.json`을 바꾸지 않습니다.
- 줄 끝은 모든 텍스트 파일이 LF입니다(`.gitattributes`). 편집기는 `.editorconfig`를 따릅니다.

## 3. 작업 흐름
- `main`에 바로 push하지 않습니다. **작업 브랜치 → push → PR**로 올리고, CI의 `rust`·`windows`·`macos`·`ui` 잡이 모두 통과한 뒤 머지합니다(한쪽 OS에서만 컴파일되는 코드가 다른 OS에서 깨지는 것을 막는 유일한 관문).
- 문서만 바뀐 PR(`*.md`·`docs/`, 단축키 표 원본 `docs/shortcuts/`는 제외)은 CI가 네 잡을 '건너뜀'으로 통과시켜 바로 머지할 수 있습니다. 코드가 하나라도 섞이면 전체를 검사합니다.
- PR이 여러 개면 하나씩 머지하지 않고 통합 브랜치에 묶음별 머지 커밋으로 합쳐 PR 하나로 올립니다. "최신 `main` 기준" 규칙 때문에 하나씩 머지하면 나머지 PR의 CI를 매번 다시 돌려야 하기 때문입니다. 머지는 머지 커밋으로 합니다(스쿼시하면 묶음별로 되돌릴 수 없음).
- push 전 검사:
  - 공통: `npm run i18n:check`, `npm test`, `npm run check`, 바꾼 크레이트 `cargo test -p <크레이트> -- --test-threads=1`, `cargo clippy --workspace --all-targets -- -D warnings`
  - macOS: `bash scripts/check-windows.sh`(Windows 대상 clippy, `cargo-xwin`이 있어야 플러그인까지)
  - Windows: macOS 대상은 로컬 검사가 안 되므로 PR의 `macos` 잡 결과를 확인합니다.
- 생성물은 원본을 고친 뒤 명령으로 만듭니다: i18n은 `areas/*.json` → `npm run i18n`, 명령·권한은 `cargo check -p tauri-plugin-screen-ink`, 단축키는 `shortcut-picker.html` → `npm run shortcuts:data`(검사만: `npm run shortcuts:check`).
- 건드리지 않습니다: `patches/tao/*`, `target/mac-dr.txt`, 릴리스 불변 규칙([AGENTS.md](AGENTS.md) §3, [RELEASE-RULES](docs/release/RELEASE-RULES.md)).

## 4. 구조 규칙
- 의존은 안쪽으로: `ink-domain`(규칙) ← `ink-app`(유스케이스·포트) ← 플랫폼 어댑터·`tauri-plugin-screen-ink`(조립·IPC). 도메인·앱 크레이트에 Tauri·OS 크레이트 의존을 새로 넣지 않습니다.
- OS 분기(`cfg(windows)`·`cfg(target_os = "macos")`)는 `ink-platform-*`와 플러그인 조립 코드에만 둡니다. 화면(UI)은 OS 이름 대신 호스트가 주는 능력값을 씁니다.
- 새 업무 규칙은 플러그인이 아니라 `ink-app`(순수 함수·상태 기계)에 두고, 플러그인은 창·IPC·OS 연결만 합니다.
- 특정 창에만 보내는 이벤트는 `emit_to(라벨, …)`를 씁니다(창 객체의 `emit`은 모든 창에 방송).
- 가짜 클라이언트(`packages/ink-client/src/fake.js`)를 바꾸면 실제 앱 규칙과 같은 동작인지 시험으로 확인합니다.
- 새 함수 150줄, 새 파일 1,000줄(Svelte 500줄)을 넘기면 나눌 수 있는지 먼저 봅니다.

## 5. 큰 리팩토링 PR
- 기준 커밋을 PR 설명에 적고, **파일 이동 커밋과 동작 변경 커밋을 나눕니다**(이동 전후 경로표 포함).
- 충돌이 몰리는 파일: `crates/ink-app/src/service.rs`·`capture.rs`, `crates/tauri-plugin-screen-ink/src/setup.rs`. 이 파일들의 대량 이동은 미리 알려 주세요.
- 지켜야 할 계약: IPC 명령 이름·이벤트·순서, 설정 JSON(기존 파일·백업·누락 필드), Windows 한정 권한 `permissions/draw-frame.toml`, Store 격리 빌드.
- 확인: CI 4잡 통과, `cargo test --workspace -- --test-threads=1`(가짜 플랫폼 통합 시험 포함), Windows `exe-updater`·Store 두 기능 조합 clippy, 바꾸지 않은 동작은 전후가 같을 것. 실행한 시험과 못 한 실기 확인을 적어 주세요.
