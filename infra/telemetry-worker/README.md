# Shookshok Telemetry Proxy (`telemetry.ssamuniverse.com`)

PostHog 프로젝트 쓰기 토큰(`POSTHOG_PROJECT_TOKEN`)을 클라이언트 바이너리에 넣지 않고, 원본 IP·User-Agent·Cookie·Referer 등 HTTP 메타데이터를 0바이트 수준으로 폐기한 뒤 화이트리스트된 익명 이벤트만 PostHog `/batch/`로 전달하는 프로덕션 단독 Cloudflare Worker입니다.

## 배포 · 검증 · 롤백 (프로덕션 단독 운영)

앱이 통계 사건이나 속성을 추가하면 아래 Worker 시험을 통과한 뒤 Worker를 먼저 배포합니다. 앱 릴리스는 새 허용 목록이 운영 프록시에 반영된 뒤 진행합니다.

1. Cloudflare 로그인 및 Worker Secret 등록(토큰은 저장소·설정에 절대 커밋 금지):
   ```sh
   cd infra/telemetry-worker
   npx --yes wrangler@4.170.0 login
   npx --yes wrangler@4.170.0 secret list   # 등록 키 이름만 확인
   npx --yes wrangler@4.170.0 secret put POSTHOG_PROJECT_TOKEN
   ```
2. 프로덕션 배포 및 비상 롤백:
   ```sh
   cd infra/telemetry-worker
   npm run deploy:prod    # wrangler deploy (keep_vars = true 적용)
   npm run rollback:prod  # 이상 시 직전 버전 즉시 복구
   ```

## 보안 · 프라이버시 필수 설정 (Cloudflare Free 기준)

- **Workers Logs / Logpush 비활성화**: `wrangler.toml`의 `[observability] enabled = false`를 유지하고, 대시보드에서 요청 본문/헤더 로깅이나 Logpush를 켜지 않습니다.
- **Custom Domain & 격리**: `workers_dev = false`, `preview_urls = false` 상태로 `telemetry.ssamuniverse.com` 커스텀 도메인에만 연결합니다.
- **Bot Fight Mode `Off` 유지**: Cloudflare Free 요금제의 `Bot Fight Mode`는 WAF Skip 예외를 지원하지 않으므로, 데스크톱 HTTP 클라이언트(`Shookshok-Telemetry/1`) 오차단을 막기 위해 꺼 둡니다.
- **WAF Custom Rule + Free Rate Limit ([`waf-rules.json`](waf-rules.json))**:
  - Custom Rules (Expression Editor): `uri.path ne "/v1/batch"`, `http.request.method ne "POST"`, 쿼리스트링 포함, 또는 `any(lower(http.request.headers.names[*])[*] eq "content-encoding")` 요청 선차단
  - Rate Limiting (Free 한도): 기관 공용 NAT(동일 IP 다수 PC)를 고려해 **IP당 10초 30회 · 차단 10초**로 설정합니다. (Pro는 60초, Business는 600초 주기로 환산 적용)

## 로컬 E2E 및 프로덕션 배포 검증 절차

1. 로컬 HTTP/TCP E2E 자가 검증 (외부 네트워크 미접속):
   ```sh
   npm --prefix infra/telemetry-worker run verify:staging
   ```
   로컬 에코 업스트림 + Worker HTTP 서버를 띄워 적대적 헤더(`CF-Connecting-IP`·`X-Forwarded-For`·`User-Agent`·`Cookie`·`Origin`·`Referer`) 0바이트 차단, `$ip: "0.0.0.0"`/`$geoip_disable: true`/`$process_person_profile: false` 강제 덮어쓰기, `TELEMETRY_KILL_SWITCH=1` `503 Retry-After: 3600`, 업스트림 타임아웃 `503`, v2 엄격 Content-Type(`415`)을 자동 확인합니다.
2. 원격 프로덕션 무해 배포 확인 (PostHog 이벤트 미기록, 구버전 `400` vs v2 `415` 판별 포함):
   ```sh
   npm --prefix infra/telemetry-worker run verify:prod
   ```
3. 실제 PostHog 왕복 스모크 (최초 1회 또는 변경 후 확인, 테스트 이벤트 1건 기록됨):
   ```sh
   node infra/telemetry-worker/scripts/verify-staging.mjs --target https://telemetry.ssamuniverse.com/v1/batch --send-test-batch
   ```

## 재전송 중복 제거 (`uuid`)

- 업스트림이 `UPSTREAM_TIMEOUT_MS`(8.5초) 안에 답하지 않으면 Worker는 `503 Retry-After: 120`을 돌려주지만, PostHog는 이미 묶음을 저장했을 수 있다. 앱은 그 묶음을 그대로 다시 보낸다.
- 앱(2.0.5 다음 판부터)은 이벤트를 큐에 넣을 때 무작위 UUID v4를 한 번 뽑아 `uuid`로 싣고, 재전송에도 같은 값을 쓴다. Worker는 소문자 UUID v4 형식일 때만 그대로 넘기고, 형식이 다르거나 없으면 버려 PostHog가 새로 매기게 한다. PostHog는 `uuid`·이벤트 이름·`distinct_id`·UTC 날짜가 같은 이벤트를 백그라운드 병합으로 한 건으로 합친다(보통 몇 분 안, 병합 전까지는 두 건으로 세며 PostHog도 완전 보장은 하지 않는다). 앱은 재전송 때 `timestamp`도 바꾸지 않으므로 보통 이 조건을 맞춘다(PostHog가 기기 시계를 보정해 UTC 날짜가 갈리는 드문 경우는 합쳐지지 않을 수 있다).
- 사이트 이벤트에는 `uuid`를 붙이지 않는다. 이벤트마다 새로 뽑는 값이라 날짜·이벤트 사이를 잇지 않는다.

## 안내 사이트(shookshok.link) 방문 경로

- 같은 `POST /v1/batch`에서 **`Origin: https://shookshok.link`(또는 `www`) + `Content-Type: text/plain`**일 때만 열린다. 브라우저 `fetch`(keepalive·`no-cors`, 모르는 브라우저는 `navigator.sendBeacon`)의 단순 요청이라 CORS 사전 요청(OPTIONS — WAF가 막는 메서드)이 생기지 않는다. 비콘 요청을 통째로 막는 브라우저가 있어 `fetch`를 먼저 쓰며, `referrerPolicy`는 `strict-origin`이어야 한다(`no-referrer`면 Safari가 `Origin: null`을 보내 `415`). 보내는 쪽은 [`site/assets/site-stats.js`](../../site/assets/site-stats.js).
- 통과 이벤트·속성: `site_pageview`(`path`·`referrer_host`·`utm_source`·`utm_medium`·`utm_campaign`·`device`), `site_download_click`(`path`·`target`·`placement`·`device`). 값은 문자·숫자·`/_.:+-` 64자 이하만 받고(공백·`@`·`?`·`&`·`=` 불가) 나머지는 버린다.
- `environment`는 `production`으로 고정, 브라우저 `timestamp`는 버리고 수신 시각을 쓴다. `$ip: '0.0.0.0'`·GeoIP 끔·프로필 생성 차단은 앱과 같다. Kill Switch도 똑같이 적용된다.
- 앱 경로(`application/json`)는 `site_*`를 받지 않고, 공식 Origin이 아닌 `text/plain`은 계속 `415`다(`verify:prod`의 v2 판별 유지). `verify:prod`는 사이트 경로가 `400 invalid_batch`(본문 검사 단계)까지 가는지도 확인한다 — `415`면 사이트 경로가 배포되지 않은 것이다.
- 집계는 Calentask 슉쇽 통계의 **사이트 유입** 탭(앱 지표 쿼리에서는 `site_*`를 뺀다).

## 긴급 차단 (Kill Switch)

비상 시 Cloudflare Dashboard → Workers & Pages → `shookshok-telemetry-proxy` → Settings → Variables에 `TELEMETRY_KILL_SWITCH = "1"`을 추가하면 모든 `POST /v1/batch` 요청에 즉시 `503 Service Unavailable` + `Retry-After: 3600`을 반환해 클라이언트가 자동으로 백오프에 들어갑니다. (`wrangler.toml`에 `keep_vars = true`가 적용돼 있어 이후 `wrangler deploy`를 실행해도 대시보드에 설정한 Kill Switch가 덮어써지지 않습니다.)
