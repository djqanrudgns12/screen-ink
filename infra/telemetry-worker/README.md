# ShookShok Telemetry Proxy (`telemetry.ssamuniverse.com`)

PostHog 프로젝트 쓰기 토큰(`POSTHOG_PROJECT_TOKEN`)을 클라이언트 바이너리에 넣지 않고, 원본 IP·User-Agent·Cookie·Referer 등 HTTP 메타데이터를 0바이트 수준으로 폐기한 뒤 화이트리스트된 익명 이벤트만 PostHog `/batch/`로 전달하는 얇은 Cloudflare Worker입니다.

## 배포 및 Secret 설정

1. Cloudflare 로그인 및 Worker Secret 등록(토큰은 저장소·설정에 절대 커밋 금지):
   ```sh
   npx wrangler login
   cd infra/telemetry-worker
   npx wrangler secret put POSTHOG_PROJECT_TOKEN
   ```
2. 프로덕션 / 스테이징 배포:
   ```sh
   # 프로덕션
   npx wrangler deploy

   # 스테이징 ([env.staging])
   npx wrangler secret put POSTHOG_PROJECT_TOKEN --env staging
   npx wrangler deploy --env staging
   ```

## 보안 · 프라이버시 필수 설정 (Cloudflare Dashboard)

- **Workers Logs / Logpush 비활성화**: `wrangler.toml`의 `[observability] enabled = false`를 유지하고, 대시보드에서 요청 본문/헤더 로깅이나 Logpush를 켜지 않습니다.
- **Custom Domain & 격리**: `workers_dev = false`, `preview_urls = false` 상태로 `telemetry.ssamuniverse.com` 커스텀 도메인에만 연결합니다.
- **WAF Custom Rule + 기관 공용 NAT 친화 Rate Limit ([`waf-rules.json`](waf-rules.json))**:
  - `uri.path ne "/v1/batch"`, `http.request.method ne "POST"`, 쿼리스트링 포함, 또는 `Content-Encoding` 헤더 포함 요청 선차단
  - 기관 공용 NAT(한 IP 뒤 다수 PC 공유)를 고려하여 **IP당 10분 600회** 수준으로 Rate Limiting 임계치를 설정합니다.

## 스테이징 무-IP/무-UA 검증 절차 (PRD 15 P2-T4 DoD)

1. 저장소 내 자동 HTTP/TCP 스테이징 자가 검증 실행:
   ```sh
   npm --prefix infra/telemetry-worker run verify:staging
   ```
   로컬 에코 업스트림 + Worker HTTP 서버를 띄워 적대적 헤더(`CF-Connecting-IP`·`X-Forwarded-For`·`User-Agent`·`Cookie`·`Origin`·`Referer`) 0바이트 차단, `$ip: "0.0.0.0"`/`$geoip_disable: true`/`$process_person_profile: false` 강제 덮어쓰기, `TELEMETRY_KILL_SWITCH=1` `503 Retry-After: 3600`, 업스트림 타임아웃 `503`을 자동 확인합니다.
2. 원격 배포 후 라이브/스테이징 스모크 확인:
   ```sh
   node infra/telemetry-worker/scripts/verify-staging.mjs --target https://telemetry.ssamuniverse.com/v1/batch --send-test-batch
   ```

## 긴급 차단 (Kill Switch)

비상 시 Cloudflare Dashboard Variables 또는 `wrangler.toml`에서 `TELEMETRY_KILL_SWITCH = "1"`로 설정해 배포하면 모든 `POST /v1/batch` 요청에 즉시 `503 Service Unavailable` + `Retry-After: 3600`을 반환하여 클라이언트가 자동으로 백오프에 들어갑니다.
