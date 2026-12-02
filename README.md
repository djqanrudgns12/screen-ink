# 슉쇽 (ShookShok)

수업·발표 화면을 단축키 한 번으로 스마트하게 캡처하고, 실시간으로 확대하거나 화면 위에 바로 판서할 수 있는 데스크톱 도구입니다.  
Windows 10/11 · macOS (Apple Silicon) · 한국어 / English · 무료 오픈소스 (MIT License).

> 공식 안내 사이트: <https://ink.ssamuniverse.com/> · Windows 설치: [Microsoft Store](https://apps.microsoft.com/detail/9p6txtxncl95) · 직접 다운로드: [GitHub Releases](https://github.com/djqanrudgns12/screen-ink/releases)

## 주요 기능

| 단축키 (Win / macOS) | 기능 |
|---|---|
| **F1** | **스마트 범위 캡처** — 커서 아래 UI 요소·창 자동 인식(UIA/MSAA/AX + 비전 융합), 휠 범위 조절, 주석·모자이크·HEX 복사·핀 고정 |
| **F2** | **가려진 창 캡처** — 다른 창에 가려진 단일 창도 투명 모서리 PNG로 깔끔하게 캡처 |
| **F3** | **화면 녹화** — 지정 범위 또는 모니터 전체를 MP4(H.264)로 녹화 (앱 오버레이 UI 자동 제외) |
| **Alt+1** / **⌥1** | **화면 위 판서** — 화면 고정, 휠 확대, 펜·형광펜·도형·글자·지우개, 직전 판서 복원(`Alt+Shift+1`) |
| **Alt+2** / **⌥2** | **실시간 확대** — 커서를 따라 1×~8× 선명 확대(WGC Shader v3 / Metal), 좌클릭 원클릭 판서 진입 · 우클릭 복귀 |
| **Alt+3** / **⌥3** | **10종 칠판 & 타이머** — 화이트보드·노트·칠판·청사진 템플릿, 배경 대비 자동 펜 색, 4종 교실 타이머 |
| **Alt+5 · 6** / **⌥5 · 6** | **클립보드 붙이기(핀)** — 8방향 리사이즈(`Shift` 자유 비율), Lanczos3 원본 보존, 외부 서식 팝업, 전역 숨기기/보이기 |
| **Alt+Shift+D** | **활성 창 항상 위 고정** (Windows) |

트레이 **캡처 더 보기**에는 모든 모니터·창 선택·고정 영역·자유형·스크롤·직전 캡처 반복·지연 캡처가 있으며(전역 단축키는 기본 미지정), 저장 해상도(원본·1×·50%·긴 변 1920px)는 **설정 › 저장 공간**과 결과 카드에서 고릅니다.

모든 전역·모드 내 단축키는 **설정 › 단축키**에서 자유롭게 변경할 수 있으며, 타 앱 충돌 감지 및 PDF 안내표 내보내기를 지원합니다. ([단축키 기본값 명세](docs/shortcuts/README.md))

## 프라이버시 및 배포 채널

- **오프라인 우선·개인정보 미수집**: 계정·로그인·광고가 없으며, 캡처·녹화·설정·창 제목은 기기 밖으로 전송되지 않습니다.
- **선택적 익명 기능 통계 (Opt-out)**: 일별 회전 비식별 ID(`daily_ephemeral`)와 IP 제거 프록시(`infra/telemetry-worker`)를 사용하며, **설정 › 일반**에서 언제든 끄거나 최근 전송 내역을 직접 열람할 수 있습니다.
- **배포 채널**:
  - **Microsoft Store** (`store-build,telemetry` — 외부 업데이터 제외, Store 자동 업데이트)
  - **직접 배포** (Windows NSIS `.exe` · Portable `.zip` `minisign` 무결성 검증 / macOS `.dmg` · `.app.zip`)

## 개발 및 검증

Tauri 2 + Rust + Svelte 5 + 커스텀 CSS 토큰 모노레포입니다. 구조 상세는 [docs/architecture.md](docs/architecture.md)를 참고하세요.

```sh
# 의존성 설치(lockfile 그대로 — OS를 바꾼 뒤에도 항상 npm ci)
npm ci

# 개발 환경 점검(도구 버전·줄 끝·생성물·포트)
npm run doctor

# 프런트엔드·i18n·에셋 검증 및 빌드
npm run i18n:check
npm test
npm run check
npm run build

# UI 단독 미리보기 (가짜 클라이언트 기반)
npm run ui:dev

# 데스크톱 앱 개발 실행
npm run app:dev

# Rust 테스트 및 정적 검사
cargo test --workspace -- --test-threads=1
cargo clippy --workspace --all-targets -- -D warnings
cargo run -p ink-platform-fake --bin recog-replay -- --no-csv
```

## 문서

- [CONTRIBUTING.md](CONTRIBUTING.md) — 맥·Windows 개발 준비, 작업 흐름(PR), PR 전 검사, 구조 규칙
- [docs/architecture.md](docs/architecture.md) — 크레이트·패키지 구조 및 IPC 경계
- [docs/shortcuts/README.md](docs/shortcuts/README.md) — 기본 단축키 및 충돌 판정 규칙
- [docs/release/RELEASE-RULES.md](docs/release/RELEASE-RULES.md) — 배포 채널 분리 및 서명 규칙
- [docs/store/msix-packaging.md](docs/store/msix-packaging.md) — Windows MSIX 패키징 안내
- [docs/store/privacy-policy.ko.md](docs/store/privacy-policy.ko.md) · [English](docs/store/privacy-policy.en.md) — 개인정보 처리방침

## 라이선스 및 코드 서명

- [MIT License](LICENSE) © 2026 찰떡쌤 · 스파크쌤 (`djqanrudgns12`)
- **Code Signing Policy**: [docs/release/signpath/policy.md](docs/release/signpath/policy.md) · <https://ink.ssamuniverse.com/code-signing/>
