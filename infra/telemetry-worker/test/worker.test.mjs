import test from 'node:test';
import assert from 'node:assert/strict';
import { ALLOWED_EVENTS, MAX_BODY_BYTES, PROXY_USER_AGENT, handleRequest } from '../src/index.mjs';

const VALID_ID = 'eph-2026-12-01-abcdef123456';
const BASE_URL = 'https://telemetry.ssamuniverse.com/v1/batch';
const VALID_ENV = {
  POSTHOG_PROJECT_TOKEN: 'phc_secret_test_token_value',
  POSTHOG_INGEST_URL: 'https://us.i.posthog.com/batch/',
  TELEMETRY_KILL_SWITCH: '0',
};

function makeJsonReq(bodyObj, opts = {}) {
  const {
    url = BASE_URL,
    method = 'POST',
    headers = {},
    rawBody,
  } = opts;
  return new Request(url, {
    method,
    headers: {
      'Content-Type': 'application/json',
      ...headers,
    },
    body: method === 'GET' || method === 'HEAD' ? undefined : (rawBody ?? JSON.stringify(bodyObj)),
  });
}

test('경로·쿼리스트링·메서드 화이트리스트를 엄격히 강제한다', async () => {
  let called = 0;
  const mockFetch = async () => {
    called += 1;
    return new Response('{}', { status: 200 });
  };

  const wrongPath = await handleRequest(
    makeJsonReq({ batch: [] }, { url: 'https://telemetry.ssamuniverse.com/v2/batch' }),
    VALID_ENV,
    mockFetch,
  );
  assert.equal(wrongPath.status, 404);

  const withQuery = await handleRequest(
    makeJsonReq({ batch: [] }, { url: `${BASE_URL}?debug=1` }),
    VALID_ENV,
    mockFetch,
  );
  assert.equal(withQuery.status, 404);

  const getReq = await handleRequest(new Request(BASE_URL, { method: 'GET' }), VALID_ENV, mockFetch);
  assert.equal(getReq.status, 405);
  assert.equal(getReq.headers.get('allow'), 'POST');
  assert.equal(called, 0);
});

test('Kill Switch 활성화 시 503과 Retry-After: 3600을 반환한다', async () => {
  let called = 0;
  const res = await handleRequest(
    makeJsonReq({ batch: [{ event: 'app_active', distinct_id: VALID_ID }] }),
    { ...VALID_ENV, TELEMETRY_KILL_SWITCH: '1' },
    async () => {
      called += 1;
      return new Response('{}', { status: 200 });
    },
  );
  assert.equal(res.status, 503);
  assert.equal(res.headers.get('retry-after'), '3600');
  assert.equal(called, 0);
});

test('Content-Encoding 압축 및 비-JSON Content-Type을 415로 거부한다', async () => {
  const compressed = await handleRequest(
    makeJsonReq({ batch: [{ event: 'app_active', distinct_id: VALID_ID }] }, { headers: { 'Content-Encoding': 'gzip' } }),
    VALID_ENV,
  );
  assert.equal(compressed.status, 415);

  const wrongMime = await handleRequest(
    new Request(BASE_URL, {
      method: 'POST',
      headers: { 'Content-Type': 'text/plain' },
      body: JSON.stringify({ batch: [{ event: 'app_active', distinct_id: VALID_ID }] }),
    }),
    VALID_ENV,
  );
  assert.equal(wrongMime.status, 415);
});

test('Content-Length 및 실제 스트림 32 KiB 초과 본문을 413으로 차단한다', async () => {
  const declaredTooLarge = await handleRequest(
    makeJsonReq(
      { batch: [{ event: 'app_active', distinct_id: VALID_ID }] },
      { headers: { 'Content-Length': String(MAX_BODY_BYTES + 1) } },
    ),
    VALID_ENV,
  );
  assert.equal(declaredTooLarge.status, 413);

  const oversized = 'x'.repeat(MAX_BODY_BYTES + 128);
  const stream = new ReadableStream({
    start(controller) {
      controller.enqueue(new TextEncoder().encode(oversized));
      controller.close();
    },
  });
  const streamedReq = new Request(BASE_URL, {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: stream,
    duplex: 'half',
  });
  const streamedRes = await handleRequest(streamedReq, VALID_ENV);
  assert.equal(streamedRes.status, 413);
});

test('배치 길이 0건·51건 및 잘못된 JSON 구조를 400으로 거부한다', async () => {
  const emptyBatch = await handleRequest(makeJsonReq({ batch: [] }), VALID_ENV);
  assert.equal(emptyBatch.status, 400);

  const items51 = Array.from({ length: 51 }, () => ({ event: 'app_active', distinct_id: VALID_ID }));
  const overBatch = await handleRequest(makeJsonReq({ batch: items51 }), VALID_ENV);
  assert.equal(overBatch.status, 400);

  const badJson = await handleRequest(makeJsonReq(null, { rawBody: '{not json' }), VALID_ENV);
  assert.equal(badJson.status, 400);
});

test('미허용 이벤트·PII 속성 키·불량 distinct_id를 드롭하고 유효 이벤트만 전달한다', async () => {
  let upstreamPayload = null;
  const res = await handleRequest(
    makeJsonReq({
      batch: [
        { event: 'rogue_keylogger_event', distinct_id: VALID_ID, properties: { text: 'secret' } },
        { event: 'app_active', distinct_id: 'short' },
        {
          event: 'capture_completed',
          distinct_id: VALID_ID,
          timestamp: '2026-12-01T03:00:00Z',
          properties: {
            schema_version: 99,
            app_version: '1.7.0',
            os: 'windows',
            channel: 'win-store',
            output: 'copy',
            window_title: 'Confidential.docx',
            user_email: 'teacher@school.kr',
            file_path: 'C:\\Users\\Secret\\shot.png',
            nested: { a: 1 },
            $ip: '203.0.113.42',
            $geoip_disable: false,
            $process_person_profile: true,
          },
        },
      ],
    }),
    VALID_ENV,
    async (req) => {
      upstreamPayload = await req.json();
      return new Response(JSON.stringify({ status: 1 }), { status: 200 });
    },
  );

  assert.equal(res.status, 202);
  const body = await res.json();
  assert.deepEqual(body, { ok: true, accepted: 1 });
  assert.equal(upstreamPayload.api_key, VALID_ENV.POSTHOG_PROJECT_TOKEN);
  assert.equal(upstreamPayload.batch.length, 1);

  const sent = upstreamPayload.batch[0];
  assert.equal(sent.event, 'capture_completed');
  assert.equal(sent.distinct_id, VALID_ID);
  assert.equal(sent.properties.window_title, undefined);
  assert.equal(sent.properties.user_email, undefined);
  assert.equal(sent.properties.file_path, undefined);
  assert.equal(sent.properties.nested, undefined);
  assert.equal(sent.properties.$ip, '0.0.0.0');
  assert.equal(sent.properties.$geoip_disable, true);
  assert.equal(sent.properties.$process_person_profile, false);
  assert.equal(sent.properties.schema_version, 1);
  assert.equal(sent.properties.output, 'copy');
});

test('유효한 이벤트가 하나도 남지 않으면 400을 반환하고 업스트림을 호출하지 않는다', async () => {
  let called = 0;
  const res = await handleRequest(
    makeJsonReq({
      batch: [{ event: 'unknown_event', distinct_id: VALID_ID }],
    }),
    VALID_ENV,
    async () => {
      called += 1;
      return new Response('{}', { status: 200 });
    },
  );
  assert.equal(res.status, 400);
  assert.equal(called, 0);
});

test('수신 요청의 IP·UA·Cookie·Origin·Referer 헤더를 업스트림에 0바이트도 전달하지 않는다', async () => {
  let capturedReq = null;
  const res = await handleRequest(
    makeJsonReq(
      { batch: [{ event: 'tool_active_minute', distinct_id: VALID_ID, properties: { tool_id: 'draw' } }] },
      {
        headers: {
          'CF-Connecting-IP': '198.51.100.77',
          'X-Forwarded-For': '198.51.100.77',
          'X-Real-IP': '198.51.100.77',
          'True-Client-IP': '198.51.100.77',
          'User-Agent': 'Mozilla/5.0 (Windows NT 10.0) IdentifyingBrowser/1.0',
          Cookie: 'session=topsecret',
          Origin: 'tauri://localhost',
          Referer: 'https://private.school.kr/grades',
          'Accept-Language': 'ko-KR,ko;q=0.9',
        },
      },
    ),
    VALID_ENV,
    async (req) => {
      capturedReq = req;
      return new Response('{}', { status: 200 });
    },
  );

  assert.equal(res.status, 202);
  assert.ok(capturedReq);
  assert.equal(capturedReq.url, VALID_ENV.POSTHOG_INGEST_URL);
  assert.equal(capturedReq.headers.get('user-agent'), PROXY_USER_AGENT);
  assert.equal(capturedReq.headers.get('content-type'), 'application/json');
  for (const h of [
    'cf-connecting-ip',
    'x-forwarded-for',
    'x-real-ip',
    'true-client-ip',
    'cookie',
    'origin',
    'referer',
    'accept-language',
  ]) {
    assert.equal(capturedReq.headers.get(h), null, `${h} must not be forwarded`);
  }
});

test('응답 본문에 Secret 토큰이 절대 노출되지 않고 배열 속성 상한이 동작한다', async () => {
  let upstreamPayload = null;
  const res = await handleRequest(
    makeJsonReq({
      batch: [
        {
          event: 'draw_session_finished',
          distinct_id: VALID_ID,
          properties: {
            tools_used: ['pen', 'marker'],
            shapes_used: Array.from({ length: 20 }, () => 'line'),
          },
        },
      ],
    }),
    VALID_ENV,
    async (req) => {
      upstreamPayload = await req.json();
      return new Response(JSON.stringify({ leaked: VALID_ENV.POSTHOG_PROJECT_TOKEN }), { status: 200 });
    },
  );

  assert.equal(res.status, 202);
  const text = await res.text();
  assert.equal(text.includes(VALID_ENV.POSTHOG_PROJECT_TOKEN), false);
  assert.deepEqual(upstreamPayload.batch[0].properties.tools_used, ['pen', 'marker']);
  assert.equal(upstreamPayload.batch[0].properties.shapes_used, undefined);
});

test('POSTHOG_PROJECT_TOKEN 미설정 시 503을 반환한다', async () => {
  const res = await handleRequest(
    makeJsonReq({ batch: [{ event: 'app_started', distinct_id: VALID_ID, properties: { autostart: false } }] }),
    { TELEMETRY_KILL_SWITCH: '0' },
  );
  assert.equal(res.status, 503);
  assert.equal(res.headers.get('retry-after'), '3600');
});

test('업스트림 429·500·400·네트워크 예외를 안전하게 매핑한다', async () => {
  const reqPayload = { batch: [{ event: 'app_active', distinct_id: VALID_ID }] };

  const res429 = await handleRequest(makeJsonReq(reqPayload), VALID_ENV, async () => {
    return new Response('rate limited', { status: 429, headers: { 'Retry-After': '45' } });
  });
  assert.equal(res429.status, 503);
  assert.equal(res429.headers.get('retry-after'), '45');

  const res500 = await handleRequest(makeJsonReq(reqPayload), VALID_ENV, async () => {
    return new Response('oops', { status: 500 });
  });
  assert.equal(res500.status, 503);
  assert.equal(res500.headers.get('retry-after'), '120');

  const res400 = await handleRequest(makeJsonReq(reqPayload), VALID_ENV, async () => {
    return new Response('bad batch', { status: 400 });
  });
  assert.equal(res400.status, 400);

  const resErr = await handleRequest(makeJsonReq(reqPayload), VALID_ENV, async () => {
    throw new Error('network down');
  });
  assert.equal(resErr.status, 503);
  assert.equal(resErr.headers.get('retry-after'), '120');
});

test('PRD §2.4 및 시작 마법사 38개 표준 이벤트 화이트리스트가 누락 없이 등록되어 있다', () => {
  assert.equal(ALLOWED_EVENTS.size, 38);
  for (const name of ['active_minute', 'tool_active_minute', 'app_error', 'capture_completed', 'board_session_finished', 'update_action', 'onboarding_decision', 'onboarding_state']) {
    assert.equal(ALLOWED_EVENTS.has(name), true);
  }
});

test('update_action은 공통 channel과 update_channel 속성을 모두 보존해 전달한다', async () => {
  let forwarded = null;
  const res = await handleRequest(
    makeJsonReq({
      batch: [
        {
          event: 'update_action',
          distinct_id: VALID_ID,
          properties: {
            channel: 'win-nsis',
            update_channel: 'win-portable',
            action: 'install_started',
          },
        },
      ],
    }),
    VALID_ENV,
    async (req) => {
      forwarded = await req.json();
      return new Response('{}', { status: 200 });
    },
  );
  assert.equal(res.status, 202);
  assert.equal(forwarded.batch[0].properties.channel, 'win-nsis');
  assert.equal(forwarded.batch[0].properties.update_channel, 'win-portable');
  assert.equal(forwarded.batch[0].properties.action, 'install_started');
});

test('정확한 media-type·Content-Length·토큰 선검증 및 IP/제어문자/비ISO timestamp 차단이 동작한다', async () => {
  // application/json-patch+json 거부, charset 파라미터 허용
  const patchType = await handleRequest(
    new Request(BASE_URL, {
      method: 'POST',
      headers: { 'Content-Type': 'application/json-patch+json' },
      body: JSON.stringify({ batch: [{ event: 'app_active', distinct_id: VALID_ID }] }),
    }),
    VALID_ENV,
  );
  assert.equal(patchType.status, 415);

  // 잘못된 Content-Length ('0', '1e2', '-1') -> 400
  for (const badLen of ['0', '1e2', '-1']) {
    const resBadLen = await handleRequest(
      makeJsonReq(
        { batch: [{ event: 'app_active', distinct_id: VALID_ID }] },
        { headers: { 'Content-Length': badLen } },
      ),
      VALID_ENV,
    );
    assert.equal(resBadLen.status, 400, `Content-Length=${badLen} must return 400`);
  }

  // 토큰 미설정 시 본문을 읽지 않고 스트림 취소 후 503 반환
  let pulled = false;
  let cancelled = false;
  const unreadStream = new ReadableStream({
    pull() {
      pulled = true;
    },
    cancel() {
      cancelled = true;
    },
  });
  const missingTokenRes = await handleRequest(
    new Request(BASE_URL, {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: unreadStream,
      duplex: 'half',
    }),
    { TELEMETRY_KILL_SWITCH: '0' },
  );
  assert.equal(missingTokenRes.status, 503);
  assert.equal(cancelled, true);
  assert.equal(pulled, false);

  // IP 리터럴 distinct_id 드롭, Rust 32-hex eph ID 허용, 비ISO timestamp·제어문자 필터링
  const rustId = 'eph-2026-12-01-0123456789abcdef0123456789abcdef';
  let upstreamPayload = null;
  let sawAbortSignal = false;
  const res = await handleRequest(
    new Request(BASE_URL, {
      method: 'POST',
      headers: { 'Content-Type': 'application/json; charset=utf-8' },
      body: JSON.stringify({
        batch: [
          { event: 'app_active', distinct_id: '192.168.10.20' },
          { event: 'app_active', distinct_id: '2001:0db8::1' },
          {
            event: 'draw_session_finished',
            distinct_id: rustId,
            timestamp: 'invalid-date-string',
            properties: {
              source: 'tray\x00bad',
              tools_used: ['pen', 'bad\nline'],
              zoom_used: true,
            },
          },
        ],
      }),
    }),
    VALID_ENV,
    async (req) => {
      sawAbortSignal = req.signal instanceof AbortSignal;
      upstreamPayload = await req.json();
      return new Response('{}', { status: 200 });
    },
  );
  assert.equal(res.status, 202);
  assert.equal(sawAbortSignal, true);
  assert.equal(upstreamPayload.batch.length, 1);
  assert.equal(upstreamPayload.batch[0].distinct_id, rustId);
  assert.equal(upstreamPayload.batch[0].timestamp, undefined);
  assert.equal(upstreamPayload.batch[0].properties.source, undefined);
  assert.equal(upstreamPayload.batch[0].properties.tools_used, undefined);
  assert.equal(upstreamPayload.batch[0].properties.zoom_used, true);
});

test('업스트림 401/403은 503과 Retry-After: 3600을 반환하고 HTTP-date Retry-After를 해석한다', async () => {
  const reqPayload = { batch: [{ event: 'app_active', distinct_id: VALID_ID }] };

  for (const status of [401, 403]) {
    const authFail = await handleRequest(makeJsonReq(reqPayload), VALID_ENV, async () => {
      return new Response('unauthorized', { status });
    });
    assert.equal(authFail.status, 503);
    assert.equal(authFail.headers.get('retry-after'), '3600');
  }

  const futureDate = new Date(Date.now() + 300_000).toUTCString();
  const dateRetry = await handleRequest(makeJsonReq(reqPayload), VALID_ENV, async () => {
    return new Response('busy', { status: 503, headers: { 'Retry-After': futureDate } });
  });
  assert.equal(dateRetry.status, 503);
  const secs = Number(dateRetry.headers.get('retry-after'));
  assert.equal(secs >= 250 && secs <= 310, true, `unexpected parsed Retry-After seconds: ${secs}`);
});

test('업스트림 타임아웃(opts.upstreamTimeoutMs) 및 TELEMETRY_ALLOW_LOCAL_INGEST 가드가 동작한다', async () => {
  const reqPayload = { batch: [{ event: 'app_active', distinct_id: VALID_ID }] };

  let signalAborted = false;
  const timeoutRes = await handleRequest(
    makeJsonReq(reqPayload),
    VALID_ENV,
    (req) =>
      new Promise((_resolve, reject) => {
        req.signal.addEventListener(
          'abort',
          () => {
            signalAborted = true;
            reject(new DOMException('Aborted', 'AbortError'));
          },
          { once: true },
        );
      }),
    { upstreamTimeoutMs: 40 },
  );
  assert.equal(timeoutRes.status, 503);
  assert.equal(timeoutRes.headers.get('retry-after'), '120');
  assert.equal(signalAborted, true);

  let seenUrlDefault = '';
  const localHttpUrl = 'http://127.0.0.1:18080/batch/';
  await handleRequest(
    makeJsonReq(reqPayload),
    { ...VALID_ENV, POSTHOG_INGEST_URL: localHttpUrl },
    async (req) => {
      seenUrlDefault = req.url;
      return new Response('{}', { status: 200 });
    },
  );
  assert.equal(seenUrlDefault, 'https://us.i.posthog.com/batch/');

  let seenUrlAllowed = '';
  await handleRequest(
    makeJsonReq(reqPayload),
    { ...VALID_ENV, POSTHOG_INGEST_URL: localHttpUrl, TELEMETRY_ALLOW_LOCAL_INGEST: '1' },
    async (req) => {
      seenUrlAllowed = req.url;
      return new Response('{}', { status: 200 });
    },
  );
  assert.equal(seenUrlAllowed, localHttpUrl);

  for (const invalidUrl of [
    'https://[invalid',
    'http://127.0.0.1:99999/batch/',
    'https://user:pass@evil.example/batch/',
    'http://127.0.0.2:18080/batch/',
  ]) {
    let seenUrlFallback = '';
    const fallbackRes = await handleRequest(
      makeJsonReq(reqPayload),
      { ...VALID_ENV, POSTHOG_INGEST_URL: invalidUrl, TELEMETRY_ALLOW_LOCAL_INGEST: '1' },
      async (req) => {
        seenUrlFallback = req.url;
        return new Response('{}', { status: 200 });
      },
    );
    assert.equal(fallbackRes.status, 202);
    assert.equal(seenUrlFallback, 'https://us.i.posthog.com/batch/');
  }
});
