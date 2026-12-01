# 슉쇽(ShookShok) 1.8.1 릴리스 노트

- **작성 기준**: `v1.8.0` (`af5ddf2`) → `main` (`v1.8.1`, 2026-12-01)
- **상태**: 전역 `1.8.1` 전수 최적화·코어/확대/판서/타이머 안정화·텔레메트리 보강 정식 패치 릴리스. Windows(`release-msix.yml` NSIS·Portable·`minisign` 피드 및 Store MSIX 격리 빌드)와 macOS(`Shookshok Self Sign` 고정 DR `.dmg`·`.app.zip`·`latest-mac.json`) 자산을 `release:verify --draft v1.8.1 --require-mac`로 검증한 뒤 공개한다.
- **관련 문서**: [RELEASE-RULES.md](RELEASE-RULES.md) · [notes-1.8.0.md](notes-1.8.0.md) · [notes-1.7.0.md](notes-1.7.0.md) · [notes-1.6.0.md](notes-1.6.0.md) · [notes-1.5.1.md](notes-1.5.1.md) · [notes-1.5.0.md](notes-1.5.0.md)

---

## 1. 업데이트 알림 요약 (각 40자 안팎)

`scripts/sign-release-feeds.mjs`는 아래 표의 문구를 `latest-win-exe.json`의 `notes`로 넣는다(1~2번 강조, 3~5번 변경).

| 순서 | 상태 | 문구 | 글자 수(공백 포함) |
|---|---|---|---:|
| **노트 1** | 확정 | `프런트 번들 분할·Tailwind 제거로 초기 구동과 CSS를 대폭 경량화` | 37자 |
| **노트 2** | 확정 | `F1 교착·지연 Esc·혼합 DPI와 캡처·녹화·핀 안정성 보강` | 33자 |
| **노트 3** | 확정 | `Metal/WGC 선명 확대 0-Flash 예열과 판서·칠판 응답 속도 개선` | 38자 |
| **노트 4** | 확정 | `타이머·트레이 테마·핀 생명주기 등 UX 마감 18건과 누수 문제를 해결` | 38자 |
| **노트 5** | 확정 | `익명 통계 32KiB 사전 차단·재시도 해석과 프록시 보안을 강화했어요` | 38자 |

---

## 2. 릴리스 노트 (한국어 · GitHub Releases용)

### 바뀐 점 (v1.8.0 → 1.8.1 · 전수 최적화 및 안정화)

- **프런트엔드 번들 분할 및 Tailwind v4 완전 제거**: 진입 청크를 `2.5MB → 17.4KB`로 분할하고 `@tailwindcss/vite`·`tailwindcss` 의존성을 제거해 자체 `preflight.css` 및 토큰 체계로 일원화했습니다(CSS 번들 `-10KB` 절감, Playwright 25개 화면 픽셀 동일성·반응형 검증 완료).
- **코어 캡처·지연 Esc·혼합 DPI 안정화 (`F1` · `F2` · `F3`)**: `F1` 멀티스레드 교착 해소, 지연 촬영 중 전역 `Esc` 전용 임시 칸(`__delay_cancel__`) 분리, 좌표·`SpacePolicy`·`PendingOp` 에폭 가드·`CursorHideLease` 단일 원천(SSOT) 구축, macOS 혼합 DPI 정합화 및 주석/모자이크/멀티모니터·녹화 안정성을 보강했습니다.
- **선명 확대 0-Flash 예열 및 판서·칠판 성능 개선 (`Alt+2` / `⌥2` · `Alt+1` / `⌥1` · `Alt+3` / `⌥3`)**: Metal 분리 예열·0-Flash·`TapMachine` 짝 불변식과 Windows WGC 웜호스트 유지로 확대 전환 깜빡임을 없애고, 비동기 BMP32·`RevealGate`·칠판 프리로드 및 판서 도구·글꼴·내보내기 버그를 수정했습니다.
- **생명주기·타이머·트레이 UX 마감 18건 및 Rust 핫패스 최적화**: 프리웜·`TrayAppearanceChange` 테마 분리·타이머·핀 생명주기 등 마감 18건을 개선하고, `ink-vision`/`ink-domain`/`tauri-plugin-screen-ink`의 전처리·리샘플링·이미지 크롭 병목을 줄였습니다.
- **익명 통계(Opt-Out) 전송 계층 및 프록시 보안 강화**: Rust 전송기(`transport.rs`)에 32KiB 사전 크기 차단과 `Date` 보정 RFC 9110 `Retry-After` 파서를 추가하고, Cloudflare 프로덕션 프록시 v2(8.5초 타임아웃·엄격한 JSON/ID 검증·엣지 WAF `content-encoding`/쿼리 선차단)를 적용했습니다.

### 설치 · 업데이트 채널 안내

- **Windows (Microsoft Store · 1순위)**: Microsoft Store에서 자동 업데이트됩니다(외부 업데이터 통신 0건 · 선택적 익명 통계만 프록시 전송).
- **Windows (직접 설치본 / 포터블)**: `Shookshok_1.8.1_x64-setup.exe` 또는 `Shookshok_1.8.1_x64-portable.zip` (인앱 자동 업데이트 및 `minisign` 서명·SHA-256 무결성 검증 지원).
- **macOS (Apple Silicon)**: `Shookshok_1.8.1_aarch64.dmg` 또는 `Shookshok_1.8.1_aarch64.app.zip` (기존 `Shookshok Self Sign` 사용자는 앱 내 업데이트 시 동일 DR 검증으로 화면 기록·손쉬운 사용 권한이 그대로 유지됩니다).

---

## 3. Release Notes (English)

### What's Changed (v1.8.0 → 1.8.1 · Full-Stack Optimization & Stability)

- **Bundle Splitting & Tailwind v4 Removal**: Splits the UI entry chunk (`2.5MB → 17.4KB`) and replaces Tailwind v4 with standalone `preflight.css` and CSS tokens (`-10KB` CSS bundle, verified pixel-identical across 25 Playwright views).
- **Capture Core, Delayed Esc & Mixed-DPI Reliability**: Resolves `F1` multi-thread deadlocks, isolates delay-cancel `Esc`, unifies geometry/`SpacePolicy`/`PendingOp` epoch guards/`CursorHideLease` SSOT, and hardens annotations, mosaic, multi-monitor, and recording flows.
- **0-Flash Zoom Warmup & Faster Draw/Board Pipelines**: Adds Metal split pre-warm, 0-flash handoff, `TapMachine` pairing invariants, Windows WGC warm host reuse, async BMP32, `RevealGate`, whiteboard preloading, and font/export fixes.
- **18 Lifecycle/Timer/Tray Fixes & Rust Hot-Path Tuning**: Separates `TrayAppearanceChange` theme tracking, fixes timer/pin lifecycle edge cases, and eliminates bottlenecks across `ink-vision`, `ink-domain`, and `tauri-plugin-screen-ink`.
- **Hardened Opt-Out Telemetry Transport & Proxy v2**: Adds 32KiB pre-send encoding checks and RFC 9110 `Retry-After` parsing in `transport.rs`, paired with our deployed Cloudflare Proxy v2 (`8.5s` upstream timeout, strict validation, and edge WAF filtering).

### Download & Update Channels

- **Windows (Microsoft Store — Recommended)**: Managed and updated automatically by Microsoft Store (zero outbound updater requests).
- **Windows (Direct Installer / Portable)**: `Shookshok_1.8.1_x64-setup.exe` or `Shookshok_1.8.1_x64-portable.zip` (supports in-app updates verified with `minisign` + SHA-256).
- **macOS (Apple Silicon)**: `Shookshok_1.8.1_aarch64.dmg` or `Shookshok_1.8.1_aarch64.app.zip` (preserves Screen Recording and Accessibility permissions when updating in-app over existing `Shookshok Self Sign` builds).
