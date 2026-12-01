# 15. 익명 사용 통계(전 채널 · PostHog · Cloudflare Workers · Calentask) 및 자동 업데이트 고도화 v2

> 기준선: `main` (`cbf0175`, `v1.5.0`) · 개정일: `2026-12-01`  
> 관련 저장소: `djqanrudgns12/screen-ink` (앱 · 릴리스) · `shookshok-telemetry-proxy` (Cloudflare Workers 얇은 프록시) · `djqanrudgns12/Calentask` (운영 대시보드 `/shookshok-stats`)  
> 조사 근거: `Tidy-Task-Local` (`src-tauri/src/analytics.rs`, `src-tauri/build.rs`, `scripts/release-build.mjs`, `docs/QA-PostHog-2026-09-28.md`), `Calentask` (`src/lib/tidy-stats/*`), `screen-ink` 전 계층 코드·Cargo·매니페스트 재검수, GitHub Releases 3홉 `ETag`/`304` 실측, Microsoft Store Policy `10.2`/`10.5` · 국내 개인정보보호법 교차 검증, Codex 심층 리뷰

---

## 1. 배경 · 목표 · 확정 결정 · 비목표

### 1.1 배경
`screen-ink`(`v1.5.0`) 전 채널 정식 배포 및 Microsoft Store 1차 심사(`9P6TXTXNCL95`, Submission 1 `In certification`) 진입 이후, 차기 버전(`v1.6.0` → `v1.7.0`)에서 두 축을 완성해야 한다.

1. **전 채널(Store MSIX 포함) 익명 사용 통계 + 학교 방화벽 우회 + Calentask 통합 대시보드**:
   - 현행 `crates/*/src/*.rs`에는 텔레메트리 구현 코드가 `0줄`이며([docs/prd/06-remote.md](06-remote.md) 초안만 존재), 전 채널 사용자 분포와 12대 도구별 실제 활용도를 조회할 수 없다.
   - 한국 학교망에서는 `*.posthog.com` 차단, SSL 검사 프록시(GPO 루트 CA), 공용 NAT 환경이 일반적이므로 Tidy Task의 Rust `/batch/` 방식을 이식하되 **1st-party Cloudflare Workers 프록시(`telemetry.ssamuniverse.com`)**와 `reqwest` (`native-tls` + `system-proxy`)를 결합하고, `Calentask`에 기존 `tidy-stats`와 공용 코어를 쓰는 `/shookshok-stats` 대시보드를 구축한다.
   - 동시에 Microsoft Store 심사(Policy `10.2` · `10.5`) 및 국내 개인정보보호법과 충돌하지 않도록, 별도 첫 실행 동의 팝업 없이 **전 채널 일별 회전 비식별 ID(`daily_ephemeral`)** + **Worker IP/UA 0바이트 폐기** + **매니페스트/정책/앱 내 고지 100% 일치** + **1클릭 끄기 토글** 체계를 설계한다.
2. **자동 업데이트 알림 고속화(1시간 → 15분) 및 전 계층 누락 결함 소거**:
   - 현행 Phase 1.5 업데이터는 정기 확인 주기가 `54~66분`이라 배포 직후 전파가 느리고, 코드 감사 결과 `Opening → Hidden` 팝업 증발, Windows 절전 복귀 T+0ms `Tick` 선행 발사, `GetForegroundWindow() == NULL` 차단, macOS `layer == 0` 일반 최대화 창 차단, `PollState::Checking` 무한 고착, `304` 새 후보 미복구, macOS `channel: "mac"` 불일치 등 알림 누락·지연 결함(P0 5건, P1 9건, P2 1건)이 확인됐다.

### 1.2 목표 (`G1`~`G5`)

- **`G1` (학교망 100% 통과 텔레메트리)**: Rust 백엔드 단일 워커의 `reqwest` (`native-tls` + `system-proxy`)와 Cloudflare Workers 얇은 프록시(`telemetry.ssamuniverse.com`)로 학교망 방화벽·GPO TLS 검사·프록시를 통과하며, 수신 IP·UA를 PostHog 전달 전 완전 소거한다.
- **`G2` (도구별 사용 조회 누락 0건 · 중복 0건 · 핫패스 0ms 지연)**: Rust SSOT(`InkService` + `timer`/`pins`/`update`, `try_send` 논블로킹 채널 `< 200ns`)와 WebView 전용 도구 IPC(`invoke('analytics_track')`) 하이브리드 계측으로 **12대 도구군**을 빠짐없이, 이중 집계 없이 수집한다.
- **`G3` (전 채널 · Microsoft Store 심사 완전 정합 · 동의 팝업 0개)**: `store-build`의 `exe-updater` 0바이트 격리는 유지한 채 `telemetry`만 분리 탑재하고, `daily_ephemeral` 비식별 ID + Worker IP 제거 + `<Capability Name="internetClient" />` + 투명 고지·1클릭 끄기 토글 + 비상 Fallback(`SHOOKSHOK_STORE_TELEMETRY_DEFAULT`)을 갖춘다.
- **`G4` (Calentask 통합 대시보드 · 일별 ID 수학 정합)**: `Calentask`의 `src/lib/tidy-stats/{transport,engine,server}.ts`를 `src/lib/posthog-stats/` 공용 코어로 추출하고, `daily_ephemeral` ID 특성에 맞춘 `today_dau` / `avg_dau` / `peak_dau` / `active_install_days` HogQL 계약을 적용해 `/shookshok-stats`를 구축한다.
- **`G5` (업데이트 알림 누락 0건 + 15분 고속 감지)**: P0 5건 · P1 9건 · P2 1건 결함을 모두 수정하고 정기 확인 주기를 **15분(±10%, `13.5~16.5분`)**으로 단축해 학교 NAT 50~150대 환경에서도 429 없이 신속·안정적으로 알린다.

### 1.3 비목표 및 금지 범위
- **수집 금지 데이터**: 화면 캡처/녹화/판서 내용, 텍스트/파일명/저장 경로/창 제목, 실행 중 앱 목록, 사용자 IP 주소, 계정/학교명/기기 시리얼, 오류 원문 스택.
- **미구현 예약 기능 계측 제외**: `docs/shortcuts/catalog-v1.json`의 `LATER_DRAW_KEYS`(`d-spot`, `d-check`, `d-number`) 및 미구현 기능(OCR, QR, 스크롤 캡처, 레이저 포인터, 커튼, 시스템 오디오 녹음, GIF)은 후속 범위로 두고 계측하지 않는다.
- **진행 중 Store 1차 심사 유지**: Partner Center(`9P6TXTXNCL95`)에서 현재 `In certification` 중인 Submission 1(`11/30/2026`, `v1.5.0`)은 **절대 취소하지 않는다**.

### 1.4 확정 의사결정 요약 (`2026-12-01` 사용자 확정)

| 의사결정 항목 | 확정 스펙 | 핵심 구현 제약 |
|---|---|---|
| **1. Microsoft Store MSIX 텔레메트리** | **전 채널 포함 확정** (Store MSIX · NSIS · Portable · macOS) | ① `exe-updater`는 Store에서 계속 0바이트 제외 (`store-build` + `telemetry` 허용, `store-build` + `exe-updater`는 `compile_error!`) ② 전 채널 `daily_ephemeral` 비식별 ID(KST 자정 `ephemeral_id` + `$session_id` 동시 회전) ③ Worker IP/UA 0바이트 폐기 ④ `AppxManifest` `<Capability Name="internetClient" />` + 방침/`AboutPage`/`GeneralPage`/`Notes` 동시 정합 ⑤ 1분 Fallback `SHOOKSHOK_STORE_TELEMETRY_DEFAULT=false` 구비 |
| **2. 발표/전체화면 감지 게이트** | **Option A 확정** (유지 + Fail-Open 정밀 수정) | 명백한 발표·보더리스 전체화면(`Blocked`)만 보류. `Unknown` / `NULL` 전경 / 자체 PID / 작업 표시줄 / 일반 최대화(`IsZoomed && WS_CAPTION`) / macOS `layer == 0`은 모두 `Clear`. 외부 감시 `10~15초` 단축, 보류 중 트레이·설정 배지 즉시 노출 |
| **3. 정기 업데이트 확인 주기** | **15분 (±10%, `13.5~16.5분`) 확정** | `MIN_RELAUNCH_COOLDOWN_SECS = 60s`(+ 독립 지터), `RESUME_MIN_GUARD_SECS = 300s`, `BOOT_RETRY = [15, 60, 240]`, `Checking` 95초 Watchdog. 학교 NAT 150대 기준 3홉 `~30 req/min` 미만 안전권 |

---

## 2. Part A — 전 채널 익명 사용 통계 시스템 (Tidy Task 이식 · Cloudflare Workers · Calentask)

### 2.1 전체 아키텍처

`screen-ink`는 `crates/tauri-plugin-screen-ink/src/lib.rs:55-63`에서 WebView2에 `--host-resolver-rules="MAP * ~NOTFOUND, EXCLUDE localhost, ..."`를 적용하고 `tauri.conf.json:17` CSP `connect-src`로 외부 도메인 `fetch`/`XHR`을 차단한다. 따라서 **WebView JS 직접 전송은 구조적으로 불가**하며, 모든 수집·큐잉·배치·전송은 Rust 백그라운드 단일 워커가 전담한다.

```mermaid
flowchart LR
    R["Rust SSOT (InkService / timer / pins / update)"] -->|"try_send (200ns 미만)"| Q["백그라운드 워커 + 로컬 큐 (screen-ink-analytics.json)"]
    W["WebView 전용 도구 (InkEngine / TimerWindow / PinView)"] -->|"invoke('analytics_track')"| Q
    Q -->|"120초 또는 20건 누적"| TX["reqwest (native-tls + system-proxy · 전 채널)"]
    TX -->|"POST https://telemetry.ssamuniverse.com/v1/batch"| WAF["Cloudflare WAF (메서드·경로·크기·NAT Rate Limit)"]
    WAF --> CFW["Cloudflare Worker (IP/UA 폐기 · 32KiB/50건 검증 · Secret 주입)"]
    CFW -->|"POST https://us.i.posthog.com/batch/"| PH["PostHog (personless · daily_ephemeral · 무료 월 100만 건)"]
    PH -->|"HogQL 4종 (Personal Key 서버 전용)"| CAL["Calentask (/api/shookshok-stats + SWR + force_cache)"]
    CAL -->|"Supabase 이중 인증"| UI["/shookshok-stats 4탭 대시보드"]
```

### 2.2 Microsoft Store 심사 통과 보증 및 `10.5` · 개인정보보호법 정합 설계

#### 심사 통과 가능 근거 (Policy `10.2` vs `10.5` 분리)
- **Microsoft Store가 금지하는 것(Policy `10.2`)**: 앱이 Store를 우회해 자체 바이너리를 다운로드·설치하는 외부 업데이터. → **`store-build`에서 `exe-updater`는 계속 컴파일 제외(0바이트 유지)**한다.
- **Microsoft Store가 허용하는 것(Policy `10.5`)**: 앱 기능 통계·오류 진단을 위한 아웃바운드 통신 자체는 허용된다. 단, ① `AppxManifest`의 네트워크 권한 선언 일치, ② Partner Center · 앱 내 · 개인정보처리방침 고지 100% 일치, ③ 개인정보(기기 장기 추적 식별자 포함)의 제3자 전송 시 Policy `10.5.2` 동의·철회 요건 충족이 필수다.

#### Store 통과 + 첫 실행 동의 팝업 0개를 동시에 달성하는 5대 필수 요건

1. **`store-build` 업데이터 격리 100% 유지**:
   - Cargo에서 `store-build + exe-updater`는 계속 `compile_error!`, **`store-build + telemetry`만 허용**한다.
   - `scripts/release-verify.mjs --check-store-pe`는 Store MSIX 내부 `screen-ink.exe` / `Shookshok.exe`에 업데이터 문자열(`latest-win-exe.json`, `Shookshok-Updater`, `releases/latest/download/latest-win-exe`) **0건**을 계속 보증한다.
2. **`daily_ephemeral` 비식별 ID + 자정 `$session_id` 동시 회전 (Privacy-by-Design)**:
   - Tidy Task의 영구 `install_id` UUID는 기기를 수개월간 연결하므로 Policy `10.5.2` 및 국내 개인정보보호법(제2조 · 제22조의2 · 제28조의8 · 제58조의2) 상 개인정보로 판단될 여지가 크다.
   - 이를 원천 제거하기 위해 전 채널(Store MSIX · NSIS · Portable · macOS) 모두 **영구 `install_id`를 생성·저장하지 않고 매일 KST(`UTC+9`) `00:00`마다 OS CSPRNG(`getrandom`)로 새 랜덤 UUID를 생성해 전날 ID를 즉시 폐기하는 `daily_ephemeral` ID**만 사용한다.
   - **자정 교차 상관관계(Linkability) 완전 차단 불변식**: KST 날짜가 바뀌는 순간 `ephemeral_id`와 메모리 `$session_id`를 **동시에 회전**시켜, 어제 ID와 오늘 ID가 같은 `$session_id`로 이어지는 재식별 경로를 없앤다. (`tool_minutes`·`active_minute` 맵의 구날짜 키도 자정 회전 시 즉시 정리한다.)
   - **오프라인 큐 날짜 보존**: 네트워크 단절로 어제 생성된 이벤트가 오늘 전송될 때도 큐 항목에 저장된 어제 시점의 `distinct_id`·`timestamp`를 그대로 사용해 오늘 ID와 섞이지 않고 어제 KST 일자로 정확히 귀속된다.
   - **Worker IP/UA 0바이트 폐기**: Cloudflare Worker가 `CF-Connecting-IP`·`X-Forwarded-For`·`User-Agent`·`Cookie`를 PostHog로 전달하지 않으며, PostHog에 `$ip: "0.0.0.0"`, `$geoip_disable: true`, `$process_person_profile: false`를 강제하므로 PostHog 측에도 IP·프로필·장기 기기 추적자가 남지 않는다.
3. **MSIX 매니페스트 `<Capability Name="internetClient" />` 선언 (XML 네임스페이스 주의)**:
   - [AppxManifest.template.xml](file:///c:/Users/User/Desktop/vibecoding/screen-ink/apps/screen-ink/src-tauri/packaging/msix/AppxManifest.template.xml#L67-L71)의 `<Capabilities>` 블록에 반드시 **기본 네임스페이스**로 추가한다(`MakeAppx` 스키마상 `<uap:Capability>`가 아님):
     ```xml
     <Capabilities>
       <Capability Name="internetClient" />
       <uap11:Capability Name="graphicsCaptureWithoutBorder" />
       <uap11:Capability Name="graphicsCaptureProgrammatic" />
       <rescap:Capability Name="runFullTrust" />
     </Capabilities>
     ```
4. **고지 4종 100% 일치 + `Notes for certification` 영문 템플릿**:
   - Store 심사 리젝의 가장 흔한 원인은 "매니페스트/앱/방침/Partner Center 간 설명 불일치"다. 출시 전 아래 4곳을 동일 사실로 동시 개정한다:
     - `site/privacy/index.html` (+ `origin/gh-pages` 동기화), `docs/store/privacy-policy.{ko,en}.md`: 전송 항목(일별 임시 ID, 앱 버전·OS·채널, 12대 도구 사용 횟수·활동 분, 정해진 오류 코드), 미수집 항목(캡처/필기/녹화/텍스트/파일명/창 제목/IP/장기 기기 ID), Proxy 경유 및 IP 즉시 폐기, 설정에서 1클릭 비활성화 방법 명시.
     - Partner Center **Privacy Policy URL / Properties** 설문 갱신.
     - 앱 내 `AboutPage.svelte` + `GeneralPage.svelte` (`telemetry.enabled` 토글).
     - `docs/store/microsoft-store-listing.md` **`Notes for certification` (심사자 제출용 영문 초안)**:
       > *"This update preserves the Store-only update model (Policy 10.2): external self-updater code and URLs are completely excluded at compile time via `--features store-build`. The `internetClient` capability is used exclusively for optional, anonymous, non-personal feature usage counts (`https://telemetry.ssamuniverse.com/v1/batch`) to prioritize tool reliability. No persistent device/installation IDs, user accounts, IP addresses, screen contents, keystrokes, window titles, or file paths are collected or retained: the app rotates a daily random ephemeral ID at local midnight, and our first-party proxy strips all client IP/User-Agent headers before forwarding aggregated personless events. Users can view recently queued items and disable anonymous statistics at any time with one click in Settings > General > Privacy, and the full disclosure is detailed in our Privacy Policy."*
5. **심사 보수 해석 대비 1분 비상 Fallback 보험 (`SHOOKSHOK_STORE_TELEMETRY_DEFAULT`)**:
   - 1차 제출(`v1.7.0`)은 첫 실행 동의 팝업 없이 전 채널 `telemetry.enabled` 기본값 `true` + 설정 1클릭 끄기 토글로 제출한다.
   - 만약 Microsoft Store 심사자가 Policy `10.5.2`를 엄격 적용해 "일별 회전 ID·프록시 IP 제거여도 제3자(PostHog) 전달은 사전 opt-in이 필요하다"며 1회 보완 요청을 내릴 경우, 코드 재설계 없이 `build.rs` 컴파일 타임 상수 **`SHOOKSHOK_STORE_TELEMETRY_DEFAULT`**(기본 `true` → Store 빌드만 `false` 전환)를 내려 `store-build` 첫 실행의 `telemetry.enabled` 기본값을 `false`로 바꾸고 `FirstRunSheet` 1단계 하단에 비차단 선택 스위치(기본 OFF) 또는 `Settings > General > Privacy` opt-in 안내만 켜서 즉시 재심사 통과할 수 있게 설계한다.
   - **제출 일정 원칙**: 현재 `In certification` 중인 `v1.5.0` Submission 1은 절대 취소하지 않고 먼저 통과·`Publish now`로 1차 스토어 출시를 확정한다. 그다음 `v1.6.0`(업데이터 보완) → `v1.7.0`(텔레메트리 탑재) 순으로 기승인 앱 업데이트 심사를 진행한다.

#### 앱 내 UI 삽입 위치 (`v5 Studio Graphite` 11뷰 고정 제약 준수 — 12번째 탭 추가 금지)
1. **`packages/ink-ui/src/lib/screens/AboutPage.svelte:200-205`** (`about.privacy` 카드):
   - 현행 낡은 배지 키 `settings.info.connectTag`(`"2차"` / `"v2"`, `settings.ko.json:45`, `settings.en.json:45`)를 실시간 상태로 교체:
     - `telemetry.enabled == true` → `익명 통계 켜짐` (`Privacy active`)
     - `telemetry.enabled == false` → `외부 전송 꺼짐` (`Telemetry off`)
   - 하단에 수집/비수집 요약 1줄 및 개인정보처리방침 링크(`https://ink.ssamuniverse.com/privacy/`) 배치.
2. **`packages/ink-ui/src/lib/screens/GeneralPage.svelte`** (`general.data` L663과 `general.update` L665 사이):
   - `general.privacy` 섹션 추가:
     - `telemetry.enabled` 스위치 (`data-setting-id="telemetry.enabled"`): 1클릭 끄기/켜기 토글(끄면 즉시 `generation += 1`, 대기 큐·당일 `ephemeral_id`·`$session_id` 즉시 폐기).
     - 요약 설명: *"사용한 도구 종류와 빈도만 일별 임시 번호로 익명 집계하며, 화면·필기·파일명·IP는 모으지 않아요."*
     - 투명성 버튼 `[최근 보낸 항목 보기]`: `invoke('get_telemetry_preview')`로 최근 대기/전송 50건을 사람이 읽는 요약 표 모달로 출력.
3. **`packages/ink-ui/src/lib/models/settingsSearch.js` & `crates/ink-domain/src/settings.rs`**:
   - `settingsSearch.js` `09 일반`(`L585`)·`11 정보`(`L687`)에 `telemetry.enabled`, `익명 통계`, `개인정보`, `보낸 항목` 검색 키워드 등록.
   - `crates/ink-domain/src/settings.rs`에 `telemetry.enabled` (bool) 등록. 설정 파일 백업/내보내기/초기화 시 런타임 큐와 충돌하지 않도록 텔레메트리 큐/일별 ID는 별도 파일(`screen-ink-analytics.json`)에 분리하고, `lib.rs:2889` `diag::sanitize_settings_for_diag`가 진단 ZIP에 `ephemeral_id` 등 어떠한 식별자도 담지 않도록 확인한다.

#### 문구 일괄 동기화 대상 (15개 경로)
- UI i18n (`areas/*.json` 수정 후 `npm run i18n`): `packages/ink-ui/src/lib/i18n/areas/{about,settings,update-ui}.{ko,en}.json`
- 정적 사이트 (`origin/gh-pages` 동시 반영): `site/privacy/index.html`, `site/index.html`, `site/code-signing/index.html`
- Store/마케팅 문서: `docs/store/privacy-policy.{ko,en}.md`, `docs/store/microsoft-store-listing.md`, `docs/store/aso-strategy.md`, `docs/store/art/caption-template/{presets.json,template.html}`, `docs/store/screenshot-shotlist.md`
- 규약/PRD 문서: `AGENTS.md`, `docs/release/RELEASE-RULES.md`, `docs/release/checklist-2.md`, `docs/prd/06-remote.md`(본 PRD 대체 명시), `docs/prd/12-update-and-release.md`, `docs/prd/14-settings-and-guide-renewal.md`, `README.md`

---

### 2.3 Cargo Feature 그래프 · 무지연 Rust 엔진 · Tidy Task 7대 결함 보완

#### 1. 검증된 Cargo Feature 매트릭스 (현행 `Cargo.toml` 정합)
현행 [apps/screen-ink/src-tauri/Cargo.toml](file:///c:/Users/User/Desktop/vibecoding/screen-ink/apps/screen-ink/src-tauri/Cargo.toml), [crates/tauri-plugin-screen-ink/Cargo.toml](file:///c:/Users/User/Desktop/vibecoding/screen-ink/crates/tauri-plugin-screen-ink/Cargo.toml), [crates/ink-platform-windows/Cargo.toml](file:///c:/Users/User/Desktop/vibecoding/screen-ink/crates/ink-platform-windows/Cargo.toml) 기준:
- `crates/tauri-plugin-screen-ink/Cargo.toml`:
  - `telemetry = ["dep:reqwest", "dep:getrandom"]`
  - `reqwest = { version = "0.13", default-features = false, features = ["blocking", "json", "native-tls", "system-proxy"], optional = true }`
  - `getrandom = { version = "0.3", optional = true }`
  - **크로스플랫폼 이점**: `ink-platform-windows`의 `exe-updater`에 의존하지 않고 `tauri-plugin-screen-ink`가 직접 소유하므로 **Windows Store(`store-build,telemetry`) · Windows Direct(`exe-updater,telemetry`) · macOS(`telemetry`) 전 채널이 단일 HTTP 스택**(Win `schannel` + Mac `Secure Transport`, 시스템 프록시)을 공유한다.
- `apps/screen-ink/src-tauri/Cargo.toml`:
  - `telemetry = ["tauri-plugin-screen-ink/telemetry"]` 추가.
- `crates/tauri-plugin-screen-ink/src/lib.rs:11-12`:
  - `#[cfg(all(feature = "store-build", feature = "exe-updater"))] compile_error!(...)` 유지 (`store-build` + `telemetry`는 허용).
- **릴리스 빌드 feature 조합**:
  - Store MSIX (`.github/workflows/release-msix.yml`, `CARGO_TARGET_DIR=target-store`): `--no-bundle --features store-build,telemetry`
  - Windows NSIS / Portable (`.github/workflows/release-msix.yml`): `--features exe-updater,telemetry` (SignPath 활성 시 `exe-updater,require-authenticode,telemetry`)
  - macOS ([scripts/mac-build-dmg.sh:44](file:///c:/Users/User/Desktop/vibecoding/screen-ink/scripts/mac-build-dmg.sh#L44)): `npm run app:build -- --bundles app,dmg --features telemetry`

#### 2. 핫패스 무지연(`M1` 예산 보호) 아키텍처 & Tauri 권한
- **`crates/ink-app/src/ports.rs`**: `pub trait TelemetrySink: Send + Sync` (`fn record(&self, ev: TelemetryEvent)`), 기본 구현 `NoopTelemetry`를 추가해 `ink-platform-fake` 및 기존 단위 테스트 0 영향.
- **`crates/tauri-plugin-screen-ink/src/telemetry/{mod.rs, schema.rs, store.rs, worker.rs, transport.rs}`**:
  - `NativeTelemetry::record()`는 bounded `std::sync::mpsc::SyncSender<TelemetryCmd>` (capacity `512`)에 **`try_send()`만 수행** → `InkService` 핫패스 오버헤드 `< 200ns` (`M1 ≤ 50~80ms` 캡처 진입 지연 0ms, 락/파일 I/O 경합 0). 포화 시 조용히 드롭(앱 멈춤 절대 금지).
  - 백그라운드 단일 스레드(`ink-telemetry`)만 상태 파일·큐·HTTP를 소유.
- **`crates/tauri-plugin-screen-ink/build.rs`**: `COMMANDS` 배열(`L1-47`)에 `"analytics_track"`, `"get_telemetry_preview"` 등록 → `cargo check -p tauri-plugin-screen-ink` 실행으로 `permissions/autogenerated/commands/*`, `default.toml`, `reference.md`, `schemas/schema.json` 자동 재생성(`AGENTS.md` §1 준수).
- **`packages/ink-client/src/{tauri,fake,index}.js`**: `trackAnalytics(event, payload)`, `getTelemetryPreview()` 추가.

#### 3. Tidy Task `analytics.rs` 이식 시 보완할 7대 결함

| # | Tidy Task 현행 한계 (`근거`) | `screen-ink` 보완 설계 |
|---|---|---|
| **1** | **`system-proxy` 누락 & `Client` 영구 고정** (`Tidy Cargo.toml:24`, `analytics.rs:490`) | `reqwest`에 `native-tls` + `system-proxy` + `connect_timeout(8s)` + `timeout(12s)` + `redirect::Policy::none()` 명시. 백오프 실패 후 재시도마다 `Client` 재생성으로 동적 OS 프록시·GPO 루트 CA 반영. |
| **2** | **WebView DOM 중심 활동 감지** (`src/main.js:161`) | **네이티브-퍼스트 SSOT**: `screen-ink`는 설정 창 없이 전역 단축키(F1/F2/F3/Alt+1~6)로 하루 종일 쓰므로 Rust `InkService`·`timer`/`pins`/`update`가 직접 이벤트 발행, WebView는 JS 전용 도구만 IPC 전달. |
| **3** | **고정 `app_data_dir` & 매 이벤트 동기 쓰기** (`analytics.rs:441, 577`) | [ink-store/src/lib.rs](file:///c:/Users/User/Desktop/vibecoding/screen-ink/crates/ink-store/src/lib.rs#L30-L114)의 `resolve_dir_for()`(포터블 `exe_dir/data/`)와 공개 헬퍼 `pub fn is_writable_dir()` 연동. `sync_all()` 포함 원자 저장을 백그라운드 워커가 **5초 디바운스 + 배치 직전/직후 + 종료**에만 수행. |
| **4** | **영구 `install_id` UUID & 자정 세션 교차** (`analytics.rs:22-36`) | **전 채널 `daily_ephemeral` ID** 채택. KST(`UTC+9`) 날짜 변경 시 `ephemeral_id`와 `$session_id`를 **동시 회전**, 오프라인 큐 항목은 생성 시점의 `distinct_id`·`timestamp` 유지. |
| **5** | **`4xx` Head-of-Line 블로킹** (`analytics.rs:539`) | `400`/`413` 응답 시 해당 배치를 절반 분할 1회 재시도 후 여전히 `400`/`413`이면 불량 배치 폐기. `429`/`5xx`/네트워크 오류만 `Retry-After` + 지터 지수 백오프(최대 15분). |
| **6** | **종료 flush 부재 & 실질 옵트아웃 부재** (`lib.rs:383`, `analytics.rs:280`) | `RunEvent::ExitRequested`/트레이 종료 시 `Condvar` 깨우기 + 최대 **250ms** bounded flush(`join` 금지, 잔여 큐는 다음 실행 전송). `telemetry.enabled = false` 시 `generation += 1` + 큐·ID·세션 즉시 삭제. |
| **7** | **15초 전송 주기 & 5.6.0 누락 사고** (`analytics.rs:12`, `QA-PostHog-2026-09-28.md`) | ① 전송 주기를 **120초(2분) 또는 큐 20건 누적 시 + 첫 활성 30초 후 1회**로 완화(CF Free 10만/일 안정권) ② **4중 CI/릴리스 가드**: `TELEMETRY_REQUIRE_CONFIG=1`(릴리스 워크플로·`release-mac.sh` 강제) 시 `TELEMETRY_ENDPOINT` 검증 실패하면 `build.rs` 중단(일반 PR `ci.yml`은 비차단), `store-build`+`exe-updater` `compile_error!`, `scripts/release-verify.mjs`에 `--check-telemetry-binary` 추가(전 채널 엔드포인트 + 고정 `tool_active_minute` 문자열 확인, `phc_`·`posthog.com` 0건 확인; LLVM 최적화 `match` 문자열 검사 금지, JS 이벤트는 번들 검사), `live_telemetry_smoke` 실수신 검증. |

---

### 2.4 `screen-ink` 전 도구 · 기능 이벤트 완전 카탈로그 (누락 0건 · 중복 0건 SSOT)

#### 공통 속성 및 자동 라이프사이클 지표
- **공통 속성 (전 이벤트 고정)**: `schema_version: 1`, `app_version`, `os` (`windows|macos`), `arch` (`x86_64|aarch64`), `channel` (`win-nsis|win-portable|win-store|mac-app`), `environment` (`production|test`), `$process_person_profile: false`, `$geoip_disable: true`, `$ip: "0.0.0.0"`, (세션 활성 시) `$session_id` (메모리 UUID, 30분 무활동 및 KST 자정 시 동시 회전).
- **자동 라이프사이클 / 활동 지표**:
  - `app_version_seen` (설정/로컬 상태의 `last_version != app_version`일 때 1회)
  - `app_started` (프로세스 기동 1회 — 자동 시작만으로 활성 사용자 미집계)
  - `session_started` (첫 실제 도구/UI 활동 또는 30분 유휴 후 활동)
  - `app_active` (KST 일별 1회 보조 지표)
  - `active_minute` (앱 전체 UTC 분별 1회 — **일별 활성 DAU 및 활동 분 정본**)
  - `tool_active_minute` (`properties.tool_id` × UTC 분별 1회 — **12대 도구군별 활성/사용시간 정본**)
  - `app_error` (`area`: `capture|record|draw|zoom|pin|timer|hotkey|update|settings|storage`, `code`: 고정 enum — 원문/경로/스택 금지, **`activity()` 미호출**)

#### 12대 도구군 (`tool_id`) & 세부 기능 이벤트 전수 표

| `tool_id` | 발생 이벤트명 | 핵심 속성 (허용 enum / 범위 제한 숫자만) | 단일 진실 원천 (SSOT) `file:line` | 중복 방지 계약 |
|---|---|---|---|---|
| **`capture_region`** | `capture_started` | `kind`: `region\|delay`, `source`: `hotkey\|tray\|onboarding\|help` | `ink-app/src/service.rs:1238`, `quick.rs:121, 179` | `on_hotkey`와 `run()`에서 중복 발행 금지; `delay` 만료 재진입 시 `kind=delay` 구분 |
| | `capture_completed` | `kind`: `region\|delay`, `output`: `copy\|save\|quick_save\|pin`, `format`: `png\|jpg\|webp`, `scale_1x`: bool, `override_used`: bool, `annotated`: bool, `mosaic_used`: bool, `smart_pick`: `auto\|manual\|full\|last\|history`, `level_moves`: `0\|1\|2_3\|4p`, `magnet_off`: bool | `ink-app/src/capture.rs:3404` → `1504` / `2267` | `capture_commit_annotated` 경유 시에도 최종 `finish_with_opts` / `pin_rect`에서 **1회만** 발행; 마우스 이동당 미집계 |
| | `capture_cancelled` | `after_ms_bucket`: `<1s\|1_5s\|5s+`, `had_annot`: bool | `ink-app/src/capture.rs:3238` | `cancel_capture` 단일 지점 |
| | `capture_restored` | `—` | `ink-app/src/capture.rs:3290` | 5초 복구 섬 클릭 단일 지점 |
| | `capture_color_picked` | `action`: `copy_pixel\|toggle_format`, `format`: `hex\|rgb` | `capture.rs:2878`, `CaptureOverlay.svelte` | WASD 이동당 미집계, `C` 복사·`Shift` 전환만 |
| **`capture_quick`** | `capture_quick_completed` | `mode`: `screen\|active\|pick\|last_range`, `fallback`: `wgc\|printwindow\|bitblt\|none`, `blocked`: bool | `quick.rs:52, 68`, `window_capture.rs:128, 154, 250` | `trigger_quick_capture`·단축키 모두 `deliver_window`/`finish`에서 1회 수렴 |
| **`capture_annotate`** | `capture_annot_used` | `tools`: 9종(`line\|rect\|ellipse\|arrow\|pen\|marker\|mosaic\|text\|eraser`), `undo_count`: `0..=999`, `style_changed`: bool, `eyedropper_used`: bool | `capture.rs:3126, 3162, 3204, 3472` + `CaptureOverlay.svelte` | 도구 클릭마다 보내지 않고 **캡처 커밋/취소 시 1회 요약** (실획/모자이크 0건 구분) |
| **`capture_toast`** | `capture_toast_action` | `action`: `save_last\|save_as\|copy_last\|open_folder\|copy_hex\|to_draw\|reopen`, `override_used`: bool | `capture.rs:2497, 2673, 2720, 2918`, `lib.rs:4165-4205`, `draw.rs:854, 889` | `saveLastAs`는 파일 대화상자 완료(`complete_image_save`) 시만 |
| **`record`** | `record_started` | `target`: `monitor\|region\|window`, `fps`: `30\|60`, `quality`: `high\|standard\|compact`, `max_res`: `original\|1080p\|720p`, `mic`: bool, `cursor`: bool | `ink-app/src/record.rs:231` | `start_recording` 단일 지점 |
| | `record_finished` | `duration_bucket`: `<1m\|1_5m\|5_15m\|15m+`, `stop_reason`: `user\|lock\|suspend\|display\|window_closed\|stalled` | `ink-app/src/record.rs:402` | `finish_recording` 단일 지점 |
| | `record_discarded` | `—` | `ink-app/src/record.rs:454` | `discard_recording` 단일 지점 |
| | `record_recovered` | `action`: `save\|delete` | `ink-app/src/record.rs:592` | `recover_leftovers` 단일 지점 |
| **`draw`** | `draw_session_finished` | `source`: `key\|zoom\|capture\|recent\|restore`, `duration_bucket`, `strokes_bucket`: `0\|1_5\|6_20\|21+`, `tools_used`: (`pen\|marker\|text\|select\|eraser\|pan`), `shapes_used`: (`line\|rect\|ellipse\|arrow`), `modifier_shape_used`: bool, `dashed_used`: bool, `shape_corrected_auto`: count, `shape_suggest_accepted`: count, `shape_suggest_rejected`: count, `eyedropper_used`: bool, `style_panel_used`: bool, `zoom_used`: bool, `clear_used`: bool, `undo_redo_used`: bool, `toolbar_toggled`: bool, `cheatsheet_opened`: bool, `kept`: bool, `return_to_zoom`: bool | `draw.rs:904, 1143, 1230` + `inkEngine.js:1197, 1221, 1876, 1901, 2226` | 획마다 IPC 금지. `DrawOverlay.finish()` → `draw_finish` 시 **JS 엔진 사용 요약 1회 통합 전달** (`tool_active_minute`은 세션 활성 분 기준) |
| | `draw_exported` | `action`: `copy\|save` | `ink-app/src/draw.rs:1359, 1383` | `complete_draw_export_*` 최종 성공 시만 |
| | `draw_restored` | `kind`: `hotkey\|in_session` | `ink-app/src/draw.rs:904, 1230` | `restoreOnOpen` 자동 복원과 `d-restore` 이중 집계 차단 |
| **`board`** | `board_session_finished` | `template`: 10종(`white-dot`~`wood-chalk`), `picker_opened`: bool, `switched_templates`: count, `pages_count`: count, `pinned_default`: bool, `returned_to_screen`: bool | `draw.rs:904, 1143` + `inkEngine.js:1307, 1358, 1374` + `BoardPickerPanel.svelte` | `kind == Board` 세션 종료 시 1회 요약 |
| **`live_zoom`** | `live_zoom_finished` | `duration_bucket`, `start_scale_bucket`, `max_scale_bucket`: `1_2x\|2_3x\|3_5x\|5x+`, `zoom_draw_used`: bool, `lock_used`: bool, `cursor_style`: enum, `minimap_on`: bool | `ink-app/src/live_zoom.rs:399, 207, 473, 561, 612` | 휠 틱마다 미집계, `end_zoom` 종료 시 1회 요약 |
| **`pin`** | `pin_created` | `source`: `clipboard\|capture`, `kind`: `image\|color\|text`, `theme`: 7종 enum, `frame`: `auto\|theme\|none` | `ink-app/src/capture.rs:1804, 2267` | `commit_clipboard_pin` / `pin_rect` 단일 지점 |
| | `pin_action` | `action`: `copy\|copy_rgb\|save\|zoom\|opacity\|hide_all\|toggle_vis\|close\|close_all` | `capture.rs:2061, 2094, 2352, 2368, 2383, 2434, 2443`, `pins.rs:647`, `PinView.svelte:300-304` | `zoom`/`opacity`는 창별 10초 스로틀 집계 |
| **`topmost`** | `topmost_action` | `action`: `pin\|unpin\|unpin_all`, `source`: `hotkey\|tray\|settings` | `ink-app/src/topmost.rs:102, 153` | Windows 전용 (`toggle_candidate`, `unpin_all`) |
| **`timer`** | `timer_window_action` | `action`: `open\|new\|close_all\|capture_exclude_on\|capture_exclude_off` | `tauri-plugin-screen-ink/src/timer.rs:381, 397, 403, 480` | 플러그인 직접 핸들러 |
| | `timer_run_action` | `action`: `started\|paused\|resumed\|completed\|reset\|lap`, `mode`: `countdown\|stopwatch`, `face`: `aperture\|flip\|vernier\|swiss`, `layout`: `normal\|widget\|fullscreen`, `always_on_top`: bool, `sound_on`: bool | `TimerWindow.svelte` 전이 함수 IPC | `completed`는 **비활동 이벤트**(`activity()` 미호출); `(window_id, run_id)` 중복 방지 |
| **`system_ui`** | `hotkeys_paused_toggled` | `enabled`: bool | `ink-app/src/service.rs:1032` | `set_hotkeys_enabled` 단일 지점 |
| | `shortcut_changed` | `kind`: `single\|preset\|reset_group\|fkey_verify` | `ink-app/src/service.rs:634, 871, 932` | 프리셋 적용 시 `preset` 1회만 |
| | `shortcut_pdf_exported` | `—` | `tauri-plugin-screen-ink/src/lib.rs:3215` | `save_pdf` 완료 시 |
| | `settings_action` | `action`: `updated\|undo\|export\|import\|reset_all\|clear_recent\|storage_stats_viewed\|diag_zip`, `setting_key`: 허용 enum (값 원문 제외) | `service.rs:1539, 1608, 1676, 1708, 1736`, `lib.rs:3130`, `StoragePage.svelte` | 경로·제외 앱 이름 등 PII 값 전송 금지 |
| | `onboarding_step` | `step`: `1..=5\|completed\|practice_capture` | `FirstRunSheet.svelte` | 단계당 1회 |
| | `ui_surface_opened` | `surface`: `tray\|settings_tab\|help_card\|settings_search\|cheatsheet`, `key`: 탭/카드 enum | `lib.rs` 트레이, `SettingsWindow`, `HelpPage`, `CheatSheet` | 60초 스로틀 IPC (`settings_tab` 연타 방지) |
| | `update_action` | `action`: `popup_shown\|install_started\|install_succeeded\|install_failed\|snoozed\|release_notes`, `channel`: `win-exe\|win-portable\|mac-app`, `error_code`: 고정 enum | `update.rs:594-629`, `windows.rs:117` | `popup_shown`·`install_failed`는 **`activity()` 미호출** |

---

### 2.5 Cloudflare Workers 얇은 프록시 (`telemetry.ssamuniverse.com`) 상세 설계

1. **배포 및 격리 (`wrangler.toml`)**:
   - 독립 프로젝트(예: `infra/telemetry-worker/` 또는 별도 리포), Custom Domain **`telemetry.ssamuniverse.com`**만 연결, `workers_dev = false`, `preview_urls = false`.
   - PostHog Project API Key(`phc_...`)는 **Cloudflare Worker Secret (`POSTHOG_PROJECT_TOKEN`)**에만 저장하고 클라이언트 바이너리에는 일절 넣지 않는다.
2. **엔드포인트 및 입력 화이트리스트**:
   - **`POST /v1/batch` 단일 경로만 허용**. `GET`, `OPTIONS`, 다른 경로, 쿼리스트링 포함 시 `404`/`405` 즉시 거부.
   - `Content-Type: application/json` 필수, `Content-Encoding` 압축 거부, 본문 크기 상한 **`32 KiB`**(`Content-Length` 선검사 + 실제 읽은 바이트 이중 확인), `batch` 길이 `1..=50`, 알 수 없는 이벤트명·속성 키 드롭.
3. **IP · 메타데이터 완전 차단 (Privacy Boundary)**:
   - 업스트림(`https://us.i.posthog.com/batch/`) 호출 시 새 `Request` 생성 — 수신 요청의 **`CF-Connecting-IP`, `X-Forwarded-For`, `X-Real-IP`, `True-Client-IP`, `User-Agent`, `Cookie`, `Origin`, `Referer`, `Accept-Language` 일절 미복사**.
   - 고정 `User-Agent: Shookshok-Telemetry-Proxy/1` 전송, 각 이벤트 `properties`에 **`$ip: "0.0.0.0"`, `$geoip_disable: true`, `$process_person_profile: false`를 서버 측에서 강제 덮어쓰기** 후 `api_key` 주입.
   - Cloudflare 대시보드에서 **Workers Logs 본문/헤더 저장 및 Logpush 비활성화**.
   - **스테이징 검증 필수**: 운영 전환 전 임시 수신 검사 서버로 업스트림을 지정해 원본 IP·UA 미전달을 실측 확인한다.
4. **무료 한도(100,000 req/day) 보호 & 긴급 차단**:
   - Worker 진입 전 **Cloudflare WAF Custom Rule / Rate Limiting**으로 비정상 경로·메서드·크기 차단 + 학교 공용 NAT(150대) 수용을 위한 IP당 `10분 600회` 임계치 적용.
   - 긴급 차단용 `TELEMETRY_KILL_SWITCH = "1"` (활성 시 `503 Retry-After: 3600` 반환으로 클라이언트 백오프 유도).
   - 클라이언트 120초/20건 배치로 교사/학생 **1,000대 동시 하루 8시간 가동 시에도 일 ~48,000 req 이하**로 무료 한도 내 유지.

---

### 2.6 Calentask 운영 대시보드 확장 설계 (`djqanrudgns12/Calentask`)

#### 1. `daily_ephemeral` ID 수학 교정 (핵심 로직 보완)
- **주의할 함정**: `daily_ephemeral` ID는 매일 바뀌므로 7/30/90일 전체 구간에 `uniqExact(distinct_id)`를 그대로 실행하면 **1대가 30일간 매일 1번씩 켜지면 `30대`로 부풀려진다**.
- **정확한 대시보드 지표 계약**:
  - `todayDau`: 오늘(KST) `uniqExact(distinct_id)` (`event = 'active_minute'`) — **당일 고유 활성 설치 수** (오차 0).
  - `avgDau`: 기간 내 일별 DAU의 평균 (`avg(day_dau)`) + `prevAvgDau` (이전 동일 기간 일평균 DAU 대비 증감률 `%` 계산).
  - `peakDau`: 기간 내 하루 최대 활성 대수 (`max(day_dau)`).
  - `activeInstallDays`: 일별 DAU 합계 (**화면 라벨: `"누적 활성 대·일"`**, 절대 `"기간 고유 설치 수"`로 오표기 금지).
  - `minutes` / `sessions` / `versionUpdates` / `errorInstallDays`: `countIf(...)` 기반 정확 집계.

#### 2. 공용 모듈 추출 + 신규 파일 + HogQL 4종 명세
1. **공용 코어 리팩터링 (`src/lib/posthog-stats/`)**:
   - 기존 `src/lib/tidy-stats/{transport.ts, engine.ts, server.ts}`의 `runQuery`, `createStatsEngine` (SWR + `force_cache` + L1 LRU `64` + `computeLimit(2)`), `requireStatsUser` (Supabase `auth.getUser()` + `TIDY_STATS_ALLOWED_USER_IDS` + `public.users.username === 'rudgnswh12'` 이중 인증)를 `src/lib/posthog-stats/`로 추출해 `tidy-stats`와 `shookshok-stats`가 공유.
2. **신규 파일 (`Calentask`)**:
   - `src/lib/shookshok-stats/model.ts`: `PERIODS = [1, 7, 30, 90]`, `SHOOKSHOK_TOOL_NAMES` (12대 도구군 한글 라벨), 채널(`win-nsis|win-portable|win-store|mac-app`)·OS·오류 코드 라벨, `assembleStats` (`summary` + `daily` + `breakdown` + `toolDetails`).
   - `src/lib/shookshok-stats/queries.ts`: PostHog `DateTime64`의 `Decimal overflow` 회피용 `toDateTime(now())`, `toTimeZone(timestamp, 'Asia/Seoul')`, `properties.environment = 'production' AND {filters}`, `filters: { dateRange: { date_from: 'all' }, filterTestAccounts: true }`, `BREAKDOWN_LIMIT = 1000` 계약 엄수:
     - `summary`: 일별 DAU 서브쿼리(`avg`, `max`, `sum`) + `today_dau` + 이전 기간 `prev_avg_dau` + `minutes` + `sessions` + `app_version_seen` + `app_error` + `max(timestamp)`.
     - `daily`: KST 일별 `dau`, `minutes`, `sessions`, `events` (`LIMIT 90`).
     - `breakdown`: `active_minute` 버전 분포 + `active_minute` 채널×OS 분포(`concat(channel, ':', os)`) + `tool_active_minute` 12대 도구군 분포 + `app_error` 코드 분포 (`GROUP BY 1, 2 LIMIT 1000`, 약 ~120행 고정).
     - `toolDetails`: 영역별 세부 드릴다운 전용 쿼리(캡처 모드/포맷/스마트인식, 주석 9종, 판서 도형·0.5초 보정, 칠판 10종, 확대→판서 전환율, 핀 3종·테마 7종, 타이머 4종 페이스·모드, 녹화 길이·화질, 업데이트 전환율) — 단일 `breakdown` 쿼리 행 수 폭발 방지.
   - `src/lib/shookshok-stats/server.ts`, `src/app/api/shookshok-stats/route.ts`, `src/app/shookshok-stats/page.tsx`, `src/components/shookshok-stats/{ShookshokStatsDashboard.tsx, useShookshokStats.ts}`.
   - 메뉴 연결(`src/app/page.tsx`, `MobileSidebar.tsx`, `CalendarClient.tsx`): **데이터 센터 → Tidy task 통계 바로 아래 `슉쇽 통계`** (`viewMode: 'shookshok_stats'`).
   - 검증 스크립트 & 문서: `scripts/verify-shookshok-stats.ts`, `tests/shookshok-stats.test.ts`, `docs/Shookshok-통계.md`.
   - **불변식 5종 (`verify-shookshok-stats.ts`)**: `sum(daily.minutes) === summary.minutes`, `sum(daily.dau) === summary.activeInstallDays`, `max(daily.dau) === summary.peakDau`, `sum(versions.minutes) === summary.minutes`, `sum(channels.minutes) === summary.minutes` + `force_cache` + 1/7/30/90일·버전·채널 필터 검증.
3. **Vercel 환경변수**:
   - 기존 `POSTHOG_PERSONAL_API_KEY`, `TIDY_STATS_ALLOWED_USER_IDS` 재사용 + **`SHOOKSHOK_POSTHOG_PROJECT_ID`** 추가(필요 시 `SHOOKSHOK_POSTHOG_PERSONAL_API_KEY` 선택적 우선 적용).

---

## 3. Part B — 자동 업데이트 로직 전면 보완 & 15분 고속 알림 설계 (`vNext`)

### 3.1 전 계층 결함 목록 및 수정 계약 (P0 5건 · P1 9건 · P2 1건)

| ID | 심각도 | 결함 및 알림 누락/지연 원인 (`file:line`) | 수정 계약 |
|---|---|---|---|
| **UPD-P0-1** | **P0** | **`Opening → Hidden` 팝업 영구 유실 함정**: 메인 스레드 `open_window_with_focus`에서 `probe.probe() != Clear`·온보딩·단축키캡처 차단 시 `GateUpdate`(단 `presentation` 없음) + `ShowWindowResult(false)` 송신 (`update.rs:420-435`). `Opening` 중 `can_probe_for_offer == false`(`coordinator.rs:554`)이고 `scheduler.rs:1122`가 `locked\|\|busy`만 처리한 뒤 `ShowWindowResult(false)`(`L1549`)가 **`PopupState::Hidden`으로 덮어 `ExternalProbeTick` 영구 정지**. | `CoordMsg::ShowWindowResult` / `Event::ShowWindowResult`에 `blocked_gate: Option<GateSnapshot>` 탑재(창 생성 후 표시 직전에도 티켓·게이트 재확인). `blocked_gate` 존재 시 `Deferred` + `schedule_external_probe_if_needed()` 전이. 단순 창 표시 실패는 15초 유한 재시도(최대 3회). `GateChanged`의 `Opening` 가드에 `onboarding \|\| shortcut_capture` 추가. |
| **UPD-P0-2** | **P0** | **Windows 절전 복귀 T+0ms `Tick` 선행 발사 → 1시간 침묵**: Windows QPC `Instant`가 절전 중 진행되어 복귀 시 `coordinator.rs:524-533`이 `ResumeOrUnlock`(`L535`)보다 먼저 만료 `Tick` 발사 → Wi-Fi 미연결 T+0ms 실패 → `Periodic`은 `is_boot_chain() == false`(`scheduler.rs:65`)라 54~66분 뒤로 연기. | `coordinator.rs:524-537`에서 **`for msg in msgs`를 `Event::Tick`보다 먼저 처리**. `ResumeOrUnlock`이 만료된 `Waiting` 마감도 `now + resume_delay`로 재조정. `Resume`/`Unlock`/`AutoEnabled`를 `BOOT_RETRY_DELAYS_SECS`에 편입 + `Periodic` 일시 오류 1회 단기 재시도(`60s`). |
| **UPD-P0-3** | **P0** | **Windows `GetForegroundWindow() == NULL` → `Unknown` 차단 및 오탐**: 바탕화면 유휴·부팅/잠금해제·창 전환 직후 정상적으로 `NULL` 반환 시 `package.rs:291`이 `None → Unknown`을 돌려 `scheduler.rs:753`이 차단. 자체 PID·작업표시줄·일반 최대화 창(`IsZoomed + WS_CAPTION`)도 `Blocked` 오판. | `hwnd == NULL`, `MonitorFromWindow == NULL`, 자체 PID, `Progman`/`WorkerW`/`Shell_TrayWnd`/`Shell_SecondaryTrayWnd`, `IsZoomed && WS_CAPTION` 창은 모두 `Clear`. `QUNS_BUSY(2)`는 `foreground_covers_monitor_state()`와 교차 확인(복제 디스플레이 오탐 방지). |
| **UPD-P0-4** | **P0** | **macOS `classify_presentation` 일반 최대화·배경 창 `Unknown` 영구 차단**: `ink-platform-macos/src/windows.rs:180-186`에서 Dock 자동 숨김·보조 모니터 최대화 창(`layer == 0, y == 25..38pt`) 및 배경 창까지 `saw_ambiguous → Unknown`으로 영구 차단. | `layer == 0 && notched_or_menubar`의 `saw_ambiguous → Unknown` 분기 삭제. 메뉴바를 덮는 `full_height` (`y <= d.y + 2`) 또는 전용 발표 레이어(`layer > 0`)만 `Blocked`. |
| **UPD-P0-5** | **P0** | **`PollState::Checking` 무한 고착**: `Effect::RunCheck`/`StartDownload`가 `.spawn().ok()`로 스레드 실패를 삼키고(`coordinator.rs:922, 945`), `next_deadline`이 `Checking => None`(`scheduler.rs:1000`)이라 워커 패닉·행 시 영구 마비. | `spawn` 실패 즉시 `Error` 회신, 워커 RAII `Drop` 가드로 비정상 종료 시 자동 `Error` 보고, `Checking` **95초 Watchdog** 추가(초과 시 취소 + `manual_waiters` `Failed` + `Waiting`/`Backoff` 복구). |
| **UPD-P1-1** | **P1** | **검증된 `304 NotModified`의 새 후보 미복구**: Windows 워커가 서명 검증 후 ETag 캐시했으나(`mod.rs:348`) `release_seq` 저장 실패로 후보가 폐기되면(`coordinator.rs:646`) 다음 `304` 때 `scheduler.rs:1303`이 새 후보를 복구 못 함. | `CheckOutcome::NotModified`도 검증된 `offer: Option<Offer>`를 실어 `Fresh`와 후보 채택/철회 헬퍼 공유(`promote_on_304` 유지). |
| **UPD-P1-2** | **P1** | **`ResumeOrUnlock` 잠금 갱신 데드코드 + `WTS_SESSION_UNLOCK` `OpenInputDesktop` 50~300ms 레이스**: `can_probe_for_offer`가 `locked == true`면 `false`(`coordinator.rs:549, 622`)라 잠금이 안 풀리고, `Unlock` 직후 일시 `NULL` 시 `locked = true` 고착. | `is_unlock == true` 시 `locked_or_secure = false` 선반영(불일치 시 2~3초 단발 재확인), `is_unlock == false`도 프로브 전 `os_locked_or_secure()` 선갱신. |
| **UPD-P1-3** | **P1** | **양 OS `Instant` 절전 괴리 · 백오프/자정 드리프트**: Windows QPC(절전 진행) vs macOS `mach_absolute_time`(절전 정지) 차이로 Mac에서 `server_backoff` 및 `midnight_at_mono_ms`가 절전 시간만큼 뒤로 밀림(`scheduler.rs:449, 938`, `coordinator.rs:478, 512`). | `Condvar::wait_timeout` **60초 상한** 캡핑 + 매 기상 시 `wall_delta > mono_delta + 30s`면 합성 `ResumeOrUnlock` 발행 + `server_backoff_remaining_secs`에 `retry_not_before_unix` 만료 판정 추가 + `ResumeOrUnlock`에서 `Backoff` 재평가 + `MidnightOrTimeJump` 직전 게이트 재조회 및 지역 날짜·TZ 변동 감지. |
| **UPD-P1-4** | **P1** | **Windows Modern Standby(S0ix)·모니터 켜짐 누락**: `ink-platform-windows/src/events.rs:53-60, 94`가 `PBT_APMRESUMEAUTOMATIC`만 처리. | `RegisterPowerSettingNotification(hwnd, &GUID_CONSOLE_DISPLAY_STATE, ...)` 등록(`prev_display_state` 추적해 초기 등록 직후 알림 무시, `Some(0\|2) → 1` 전환 시만 `Resume`) + `PBT_APMRESUMESUSPEND` 추가. |
| **UPD-P1-5** | **P1** | **`SetAutoEnabled(true)` 중 진행 중 `ManualCheck` 덮어쓰기**: `scheduler.rs:1209-1229`가 `Checking`을 `Waiting(3s)`로 덮어 수동 결과 유실 + `AutoDisabled` 해제 시 게이트 미갱신. | `matches!(core.poll, PollState::Checking { .. })`이면 유지, `AutoDisabled` 복귀 시 게이트 선갱신. |
| **UPD-P1-6** | **P1** | **`502/503/504` 5분 봉쇄 · `403` 제한 증거 · 캡티브 포털 HTML 비재시도 · 좁은 1~5초 지터 · 설치 전 `Retry-After` 누락**: `fetch.rs:168-183`, `macos/updater.rs:440`, `windows.rs:332`, `scheduler.rs:1464`. | 무 `Retry-After` `502/504`는 일반 `Transport(retryable: true)`; `429`/`503`/제한 증거 `403`은 지수 백오프 + 서버 대기 뒤 `10~60s` 지터; `text/html`/`<html` 응답(캡티브 포털)은 `Transport(retryable: true)` 재시도; `verify_ready_before_apply`도 `conditional = true` + `Retry-After` 전파. |
| **UPD-P1-7** | **P1** | **`Open` 상태 중 상위 버전 도착 시 창은 열린 채 `Deferred`로 역행**: `scheduler.rs:826-845, 885-906`. | `PopupState::Open`에서 새 후보 도착 시 `PublishSnapshot` 반영 후 `PopupState::Open { offer: new_id }` 유지. |
| **UPD-P1-8** | **P1** | **공통 재실행 쿨다운 클러스터링 & 약한 난수 시드**: `scheduler.rs:442` `base_ms.max(rem_ms)`로 다수 PC 동시 재집결 + `coordinator.rs:433` 시드 `unix_secs ^ pid`. | `rem_ms + independent_jitter`로 분산 + `RandomState::new()` CSPRNG 시드 사용. |
| **UPD-P1-9** | **P1** | **UI/클라이언트 결함 4종**: ① `coordinator.rs:1550` `"mac"` vs `updatePopup.js:39` `"mac-app"` 불일치(macOS 팝업에 Windows `"minisign · SHA-256"` 문구 표시) ② `AboutPage.svelte:116-132` 없는 `s.update` 참조 + 초기 상태 미조회 ③ UI `[지금 확인]` 20초 타임아웃 vs 백엔드 60~90초(`GeneralPage.svelte:141`, `AboutPage.svelte:98`) ④ `UpdateFloatingWindow.svelte:380` 비포커스 `Esc`, `update.rs:440` 재사용 `emit` 순서·`center()` 누락, macOS `MoveToActiveSpace` 미설정. | ① `"mac-app"` 통일 + JS `'mac'` 정규화 ② `AboutPage`/`GeneralPage` 마운트 시 `whenUpdateReady()` + `getUpdateState()` + `[업데이트 열기]` 연결 ③ 백엔드 개별 HTTP `15s`(연결 `8s`, 전체 `35s`) · UI `40s` 정합 ④ `<svelte:window onkeydown>` 이동, `emit` 선행 + 오프스크린 `center()`, macOS `MoveToActiveSpace` + 비활성화 표시 실패 시 자동 경로 트레이 폴백. |
| **UPD-P2-1** | **P2** | **macOS `FetchMode::Full` 매번 전체 JSON 다운로드**: `scheduler.rs:1097`, `ink-platform-macos/src/updater.rs:466`. | 메모리 전용 `(url, tag, etag)` + 6h TTL 조건부 `304` 캐시 도입(수동은 `Full` 유지, 보안은 `stage()`의 `DR`+`Info.plist`+`SHA-256` 그대로 유지). |

### 3.2 발표/전체화면 게이트 (`PresentationProbe`) 확정 스펙 (Option A: Fail-Open 정밀 수정)
- **핵심 불변식**: **"명백한 전체화면/발표(`Blocked`)만 보류하고, 불확실(`Unknown`/API 실패/`NULL` 전경/일반 최대화/자체 PID)은 모두 `Clear`(Fail-Open)"**. 보류 중에도 트레이 배지와 설정 화면(`AboutPage`/`GeneralPage`)에는 새 버전을 즉시 표시한다.
- **Windows (`crates/ink-platform-windows/src/package.rs:247-311`)**:
  - `QUNS_NOT_PRESENT(1)`, `QUNS_RUNNING_D3D_FULL_SCREEN(3)`, `QUNS_PRESENTATION_MODE(4)` → `Blocked`.
  - `QUNS_BUSY(2)` 또는 `5..=7` → `foreground_covers_monitor_state()` 교차 확인.
  - `foreground_covers_monitor_state()`: `hwnd == NULL` → `Clear`, `MonitorFromWindow == NULL` → `Clear`, `GetWindowThreadProcessId == current_pid` → `Clear`, `Progman`/`WorkerW`/`Shell_TrayWnd`/`Shell_SecondaryTrayWnd` → `Clear`, `IsZoomed(hwnd) != 0 && (GWL_STYLE & WS_CAPTION) != 0` → `Clear`, 순수 보더리스 전체 모니터 덮음만 `Blocked`.
- **macOS (`crates/ink-platform-macos/src/windows.rs:159-194`)**:
  - `saw_ambiguous -> Unknown` 분기 완전 제거. 메뉴바를 덮는 `full_height` (`w.bounds.y <= d.y + 2.0 && w_bottom >= d_bottom - 2.0`) 또는 `w.layer > 0 && notched_or_menubar`만 `Blocked`.

### 3.3 고속 알림 파라미터 튜닝표 & 학교 NAT(50~150대) 수학적 요청 예산

#### 실측 근거 (`v1.5.0` 공개 피드 3홉 실측)
- Windows JSON (`2,483 B`): `github.com/latest` (`302`) → `github.com/v1.5.0` (`302`) → `release-assets.githubusercontent.com` (`200` / `If-None-Match` 시 **`304 Not Modified`, 0 B**).
- **`reqwest 0.13.5` (`tower-http 0.6.11`)**: 교차 호스트 302에서 `If-None-Match` 유지 → `304` 시 `.minisig` 2홉 생략(**5홉 → 3홉**). `schannel 0.1.30`은 학교망 CRL 차단에서도 정상 통과. `api.github.com`(60/hr 제한) 미사용.

#### 확정 파라미터 튜닝표
| 파라미터 | 현행 (`scheduler.rs`) | **확정 (`vNext`)** | 비고 |
|---|---|---|---|
| **정기 확인 주기 (`Periodic`)** | `54~66분` (`L421`) | **`13.5~16.5분` (평균 15분 ±10%)** | 반 교시 내 발견(**5분 미만 금지**) |
| **일반 재실행 시작 지연** (`uptime ≥ 180s`) | `3~8초` (`L431`) | **`2~5초`** | 실행 직후 체감 즉시성 |
| **콜드 부팅 시작 지연** (`uptime < 180s`) | `15~45초` (`L429`) | **`15~60초`** | 150대 동시 부팅 버스트 33% 분산 |
| **`MIN_RELAUNCH_COOLDOWN_SECS`** | `180초` (`L11`) | **`60초` (+ 독립 지터)** | 최근 **시도** 기준 쿨다운 + 재집결 방지 |
| **`RESUME_MIN_GUARD_SECS`** | `900초` (`L13`) | **`300초` (5분)** | 한국 학교 **10분 쉬는 시간** 잠금/복귀 포착 |
| **절전 복귀 / 잠금 해제 지연** | `10~20초` (`L1171`) | **`10~25초`** | Wi-Fi/DHCP/프록시 재연결 안정화 |
| **`BOOT_RETRY_DELAYS_SECS`** | `[30, 120, 600]` (`Startup`만) | **`[15, 60, 240]` (±20%)** (`Startup`/`Resume`/`Unlock`/`Auto` + `Periodic` 1회 `60s`) | 부팅·복귀 오프라인/캡티브 포털 15초~1분 회복 |
| **`external_probe` 주기** | `15~30초` (`L811`) | **`10~15초`** | 슬라이드쇼 종료 직후 즉시 표시 |
| **`SERVER_BACKOFF_FALLBACK_CAP_SECS`** | `300초` (`502..504` 포함) | **`120초`** (`429`/`503` 전용; 무 헤더 `502/504`는 일반 오류) | 프록시 일시 오류 봉쇄 제거 |
| **`Checking` Watchdog 상한** | 없음 | **`95초`** (HTTP 개별 `15s` / UI 안전 타이머 `40s`) | 무한 `Checking` 고착 차단 |

#### 학교 공용 NAT (50 ~ 150대) 수학적 요청 예산
| 평균 주기 ($T$) | 논리 확인 / 시간 (50~150대) | `304`/Mac 총 HTTP req/시간 (3홉) | Win `200` 피크 HTTP req/시간 (5홉) | 150대 `github.com` 분당 평균 (304) | 판정 |
|---|---|---|---|---|---|
| 현재 **60분** | 50 ~ 150 | 150 ~ 450 | 250 ~ 750 | 5.0 rpm | 알림 너무 느림 |
| **20분** | 150 ~ 450 | 450 ~ 1,350 | 750 ~ 2,250 | 15.0 rpm | 초보수 대안 |
| **15분 (확정)** | **200 ~ 600** | **600 ~ 1,800** | **1,000 ~ 3,000** | **20.0 rpm (0.33 rps)** | **속도·안전 최적 균형** |
| **10분** | 300 ~ 900 | 900 ~ 2,700 | 1,500 ~ 4,500 | 30.0 rpm (0.50 rps) | 동시 재시작 버스트 주의 |

- *문구 동기화 주의*: 정기 주기를 `1시간 → 15분`으로 변경할 때 `packages/ink-ui/src/lib/i18n/areas/update-ui.{ko,en}.json`(`updateUi.autoSub`), `site/privacy/index.html`, `docs/store/privacy-policy.{ko,en}.md`의 `"약 1시간마다"` 표기도 함께 갱신한다.

### 3.4 구체적 구현 세목 (`file:symbol` 변경 명세)
- [crates/ink-platform-windows/Cargo.toml](file:///c:/Users/User/Desktop/vibecoding/screen-ink/crates/ink-platform-windows/Cargo.toml): `windows-sys` features에 **`"Win32_System_Power"`** 추가 (`RegisterPowerSettingNotification`, `UnregisterPowerSettingNotification`, `POWERBROADCAST_SETTING`, `GUID_CONSOLE_DISPLAY_STATE`).
- [crates/ink-platform-windows/src/events.rs](file:///c:/Users/User/Desktop/vibecoding/screen-ink/crates/ink-platform-windows/src/events.rs): `PBT_APMRESUMESUSPEND = 0x7`, `PBT_POWERSETTINGCHANGE = 0x8013` 추가, `prev_display_state: Option<u32>` 추적해 등록 직후 초기 알림 무시하고 `Some(0 | 2) → 1` 전환 시만 `SystemEvent::Resume` 발행, 종료 시 핸들 해제.
- [crates/tauri-plugin-screen-ink/src/update/scheduler.rs](file:///c:/Users/User/Desktop/vibecoding/screen-ink/crates/tauri-plugin-screen-ink/src/update/scheduler.rs):
  - `Event::ShowWindowResult { ticket, shown, blocked_gate: Option<GateSnapshot> }` 시그니처 확장.
  - `CheckOutcome::NotModified { release_seq, offer: Option<Offer>, http_status }` 시그니처 확장(`Fresh`와 후보 반영/철회 헬퍼 공유).
  - 단위 테스트 13종 추가(`t30`~`t42`): `t30_opening_presentation_block_defers_with_probe`, `t31_resume_arriving_after_sleep_beats_expired_tick`, `t32_not_modified_304_recovers_offer_after_seq_save_failure`, `t33_checking_watchdog_recovers_stuck_worker`, `t34_set_auto_enabled_preserves_inflight_manual_check`, `t35_open_popup_updates_to_newer_version_without_deferring`, `t36_captive_portal_html_triggers_boot_retry`, `t37_502_without_retry_after_does_not_block_manual_check`, `t38_relaunch_cooldown_adds_independent_jitter`, `t39_mac_sleep_expires_server_backoff_by_unix_clock`, `t40_resume_reschedules_boot_offline_backoff`, `t41_unlock_open_input_desktop_race_recovers`, `t42_periodic_15m_bounds_and_resume_300s_guard`.

---

## 4. 최적 우선순위 기반 Phase 0 ~ Phase 4 실행 계획 및 검증 매트릭스

### 4.1 의존성 그래프 및 우선순위 원칙

```mermaid
flowchart TD
    P0["Phase 0: v1.5.0 Store Submission 1 승인·게시 + PostHog/DNS 준비"] --> P1["Phase 1 (v1.6.0): 업데이터 P0/P1 전면 보완 + 15분 주기 + Option A 게이트"]
    P0 --> P2["Phase 2 (인프라): Cloudflare Worker 프록시 + IP/UA 0바이트 스테이징 검증"]
    P1 --> P3["Phase 3 (v1.7.0): 전 채널 Rust 텔레메트리 + 12대 도구 SSOT + UI/MSIX/문서 + CI 가드"]
    P2 --> P3
    P2 --> P4["Phase 4 (병렬): Calentask 공용 posthog-stats + /shookshok-stats 4탭 대시보드"]
    P3 --> P4QA["최종 통합 QA: v1.7.0 전 채널 배포 + Calentask production 실수신 불변식 검증"]
    P4 --> P4QA
```

- **왜 Phase 1(`v1.6.0` 업데이터)이 최우선인가**: 외부 인프라 의존성이 `0`이어서 즉시 착수할 수 있고, 무엇보다 `v1.6.0`이 먼저 배포되어야 이후 **`v1.7.0`(텔레메트리 탑재판)을 냈을 때 기존 전 사용자에게 15분 내 누락 없이 전파**되어 첫날부터 수집률이 극대화된다.
- **왜 Phase 2(Worker)가 Phase 3·4의 공통 선행인가**: Worker 엔드포인트와 PostHog 스모크 데이터가 먼저 열려 있어야 Phase 3의 `live_telemetry_smoke`와 Phase 4의 실제 HogQL 검증을 블로킹 없이 진행할 수 있으며, Phase 3 후반과 Phase 4는 **병렬**로 달릴 수 있다.

---

### 4.2 Phase별 세부 작업 패키지 & 완료 기준 (DoD)

#### Phase 0 — 무코드 사전 준비 (Store Submission 1 보호 + 계정/인프라 세팅)
- **P0-T1**: Partner Center(`9P6TXTXNCL95`) `v1.5.0` Submission 1 `In certification` 통과 대기 → **`Publish now`** 클릭으로 1차 스토어 출시 확정(진행 중 심사 취소 금지).
- **P0-T2**: PostHog `ShookShok` 프로젝트 생성 (`SHOOKSHOK_POSTHOG_PROJECT_ID`, Ingestion `phc_` 토큰, Personal API Key `Query: Read` 발급), Cloudflare DNS에 `telemetry.ssamuniverse.com` 준비.

#### Phase 1 — `v1.6.0`: 자동 업데이트 P0/P1 전면 보완 + 15분 고속화 + Fail-Open 게이트 (`screen-ink`)
- **P1-T1 (`scheduler.rs` · `coordinator.rs` · `update.rs`)**: `UPD-P0-1`, `UPD-P0-2`, `UPD-P0-5`, `UPD-P1-1`, `UPD-P1-2`, `UPD-P1-3`, `UPD-P1-5`, `UPD-P1-7`, `UPD-P1-8` 수정 + `15분(±10%)`, `60s`, `300s`, `[15, 60, 240]`, `10~15s`, `95s` Watchdog 적용.
- **P1-T2 (OS 어댑터 `package.rs` · `events.rs` · `windows/Cargo.toml` · `macos/windows.rs` · `macos/updater.rs` · `fetch.rs` · `windows.rs`)**: `UPD-P0-3`, `UPD-P0-4`, `UPD-P1-4`(`Win32_System_Power` + `GUID_CONSOLE_DISPLAY_STATE`), `UPD-P1-6`(HTTP `15s`, 캡티브 HTML/`502` 재시도), `UPD-P2-1`(Mac ETag/304) 적용.
- **P1-T3 (UI/i18n/문서)**: `UPD-P1-9` (`"mac-app"`, `AboutPage`, `GeneralPage` `40s`, `<svelte:window>` Esc, `update.rs` 재사용 창 순서 + `MoveToActiveSpace`) + `update-ui.{ko,en}.json` & `site/privacy`의 `"15분"` 갱신.
- **P1-T4 (회귀 테스트 & `v1.6.0` 전 채널 릴리스)**: `scheduler.rs` `t30`~`t42` 추가 → `cargo test --workspace -- --test-threads=1` + 양 OS `clippy -D warnings` + `npm run i18n:check && npm test && npm run check && npm run build` → `v1.6.0` 태그 배포 + Mac 서명 합류 + Store `v1.6.0.0` 제출(파이프라인 1회 검증).

#### Phase 2 — `shookshok-telemetry-proxy`: Cloudflare Workers 얇은 프록시 구축
- **P2-T1**: `POST /v1/batch` 전용 Worker + `wrangler.toml` (`workers_dev = false`, `preview_urls = false`, `telemetry.ssamuniverse.com`).
- **P2-T2**: `32 KiB`/50건/허용 스키마 화이트리스트, 압축 거부, 수신 IP/UA/Cookie 헤더 0바이트 폐기, `$ip: "0.0.0.0"`/`$geoip_disable: true`/`$process_person_profile: false` + `POSTHOG_PROJECT_TOKEN` Secret 주입.
- **P2-T3**: Cloudflare WAF Custom Rule + NAT 친화 Rate Limit (`10분 600회`), Workers Logs/Logpush 비활성화, `TELEMETRY_KILL_SWITCH` 환경변수 탑재.
- **P2-T4 (스테이징 검증 DoD)**: 임시 검사 엔드포인트에서 `CF-Connecting-IP`·`X-Forwarded-For`·`User-Agent` 미전달 실측 0건 확인 후 운영 PostHog 연결 + `TELEMETRY_KILL_SWITCH=1` `503 Retry-After` 확인.

#### Phase 3 — `v1.7.0`: 전 채널 익명 텔레메트리 + 12대 도구군 SSOT + UI/MSIX/문서 + 4중 CI 가드 (`screen-ink`)
- **P3-T1 (`ink-app/ports.rs`, `ink-store`, `tauri-plugin-screen-ink/telemetry/*`)**: `telemetry` Cargo feature (`reqwest native-tls + system-proxy`, `getrandom`), `TelemetrySink` (`try_send` `<200ns`), `daily_ephemeral` + KST 자정 `$session_id` 동시 회전, `ink_store::is_writable_dir`, 5초 디바운스 `sync_all()` 저장, `400/413` 절반 분할 폐기, 120초/20건 배치, `250ms` 종료 flush.
- **P3-T2 (12대 도구군 전수 계측 & 권한)**: §2.4 표 기준 Rust SSOT 훅 + WebView 전용 도구 `invoke('analytics_track')` 연결, `build.rs` `COMMANDS` 추가 및 `cargo check -p tauri-plugin-screen-ink`로 권한 파일 자동 재생성.
- **P3-T3 (`GeneralPage`, `AboutPage`, `settingsSearch`, `ink-client`, `FirstRunSheet` fallback)**: `telemetry.enabled` 토글 + `[최근 보낸 항목 보기]` 모달 + `AboutPage` 실시간 배지 + `SHOOKSHOK_STORE_TELEMETRY_DEFAULT` 조건부 fallback 훅 + `areas/*.json` → `npm run i18n`.
- **P3-T4 (Store 매니페스트 · 문서 15종 · 4중 CI 가드)**:
  - `AppxManifest.template.xml` `<Capability Name="internetClient" />` 추가.
  - `release-msix.yml`: Store `--features store-build,telemetry`, Direct `--features exe-updater,telemetry`, `scripts/mac-build-dmg.sh`: `--features telemetry`, 릴리스 빌드 시 `TELEMETRY_REQUIRE_CONFIG=1`.
  - `scripts/release-verify.mjs`: `--check-store-pe`(업데이터 0건 + `phc_` 0건) + `--check-telemetry-binary`(전 채널 엔드포인트 + `tool_active_minute` 내장 확인, `phc_`·`posthog.com` 0건).
  - `site/`(`gh-pages`) · `docs/store/` · `Notes for certification` · `AGENTS.md` 등 15개 파일 문구 동기화.
- **P3-T5 (DoD & `v1.7.0` 전 채널 출시)**: `telemetry` 단위 테스트 20종 통과 → `live_telemetry_smoke` (`environment=test`) Worker 경유 PostHog 실수신 확인 → `v1.7.0` 태그 배포(Win + Mac) + Store `v1.7.0.0` 심사 제출.

#### Phase 4 — `Calentask` 운영 대시보드 `/shookshok-stats` 구축 *(Phase 3 후반과 병렬 가능)*
- **P4-T1**: `src/lib/posthog-stats/` 공용 코어 추출(`transport`, `engine`, `server` 이중 인증) 및 기존 `tidy-stats` 회귀 테스트 통과 확인.
- **P4-T2**: `src/lib/shookshok-stats/{model.ts, queries.ts, server.ts}` + `/api/shookshok-stats` 구현 (`today_dau`, `avg_dau`, `peak_dau`, `active_install_days`, 12대 도구, `toolDetails` 4번째 쿼리).
- **P4-T3**: `/shookshok-stats` 페이지 + 4탭 UI(`전체 요약` · `도구별 사용` · `버전·채널 현황` · `수집 점검`) + `MobileSidebar` (`Tidy task 통계` 아래 `슉쇽 통계`) + `docs/Shookshok-통계.md`.
- **P4-T4 (DoD)**: Vercel 환경변수 `SHOOKSHOK_POSTHOG_PROJECT_ID` 등록 → `npx tsx scripts/verify-shookshok-stats.ts` 5대 불변식·`force_cache`·1/7/30/90일·필터 검증 통과 → `tests/shookshok-stats.test.ts` 통과 → `v1.7.0` 출시 직후 `environment=production` 실데이터 대시보드 QA 완료.
