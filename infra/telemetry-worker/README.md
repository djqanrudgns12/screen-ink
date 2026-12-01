# ShookShok Telemetry Proxy (`telemetry.ssamuniverse.com`)

PostHog 프로젝트 쓰기 토큰(`POSTHOG_PROJECT_TOKEN`)을 클라이언트 바이너리에 넣지 않고, 원본 IP·User-Agent·Cookie·Referer 등 HTTP 메타데이터를 0바이트 수준으로 폐기한 뒤 화이트리스트된 익명 이벤트만 PostHog `/batch/`로 전달하는 얇은 Cloudflare Worker입니다.

## 배포 및 Secret 설정

1. Cloudflare 로그인 및 Worker Secret 등록(토큰은 저장소·설정에 절대 커밋 금지):
   ```sh
   npx wrangler login
   cd infra/telemetry-worker
   npx wrangler secret put POSTHOG_PROJECT_TOKEN
   ```
2. 배포:
   ```sh
   npx wrangler deploy
   ```

## 보안 · 프라이버시 필수 설정 (Cloudflare Dashboard)

- **Workers Logs / Logpush 비활성화**: `wrangler.toml`의 `[observability] enabled = false`를 유지하고, 대시보드에서 요청 본문/헤더 로깅이나 Logpush를 켜지 않습니다.
- **Custom Domain & 격리**: `workers_dev = false`, `preview_urls = false` 상태로 `telemetry.ssamuniverse.com` 커스텀 도메인에만 연결합니다.
- **WAF Custom Rule + 기관 NAT 친화 Rate Limit**:
  - `uri.path ne "/v1/batch"` 또는 `http.request.method ne "POST"` 요청 선차단
  - 기관 공용 NAT(한 IP 뒤 다수 PC 공유)를 고려하여 **IP당 10분 600회** 수준으로 Rate Limiting 임계치를 설정합니다.

## 스테이징 무-IP/무-UA 실측 검증 절차 (Phase 2 DoD)

1. 임시 수신 검사 엔드포인트(예: 자체 echo/webhook 인스펙터) URL을 `POSTHOG_INGEST_URL` 임시 변수로 지정하고 테스트 Secret으로 배포 또는 로컬 `wrangler dev` 테스트를 실행합니다.
2. 실제 클라이언트 또는 `curl -X POST https://telemetry.ssamuniverse.com/v1/batch -H "Content-Type: application/json" -H "User-Agent: ProbeAgent" -H "Cookie: sid=secret" -H "Referer: https://example.com" ...`를 보냅니다.
3. 검사 엔드포인트에 수신된 HTTP 요청에서 다음을 확인합니다:
   - `CF-Connecting-IP`, `X-Forwarded-For`, `X-Real-IP`, `True-Client-IP`, `Cookie`, `Origin`, `Referer`, `Accept-Language` 미존재
   - `User-Agent`가 고정값 `Shookshok-Telemetry-Proxy/1`만 전송
   - 모든 이벤트 `properties`에 `"$ip": "0.0.0.0"`, `"$geoip_disable": true`, `"$process_person_profile": false` 포함
4. 확인 완료 후 `POSTHOG_INGEST_URL`을 `https://us.i.posthog.com/batch/`로 복구합니다.

## 긴급 차단 (Kill Switch)

비상 시 Cloudflare Dashboard Variables 또는 `wrangler.toml`에서 `TELEMETRY_KILL_SWITCH = "1"`로 설정해 배포하면 모든 `POST /v1/batch` 요청에 즉시 `503 Service Unavailable` + `Retry-After: 3600`을 반환하여 클라이언트가 자동으로 백오프에 들어갑니다.
