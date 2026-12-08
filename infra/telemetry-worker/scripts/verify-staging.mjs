#!/usr/bin/env node
/**
 * Telemetry Worker HTTP/TCP 스테이징 E2E 및 원격 스모크 검증기 (PRD 15 P2-T4).
 *
 * 사용법:
 *   node infra/telemetry-worker/scripts/verify-staging.mjs --self-test
 *   node infra/telemetry-worker/scripts/verify-staging.mjs --target https://telemetry.ssamuniverse.com/v1/batch [--send-test-batch]
 */
import assert from 'node:assert/strict';
import http from 'node:http';
import { pathToFileURL } from 'node:url';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { handleRequest } from '../src/index.mjs';

const SECRET_TOKEN = 'phc_staging_secret_do_not_leak_9876';
const VALID_ID = 'eph-2026-12-01-0123456789abcdef0123456789abcdef';

async function listenHttp(server) {
  await new Promise((resolve) => server.listen(0, '127.0.0.1', resolve));
  const addr = server.address();
  return `http://127.0.0.1:${addr.port}`;
}

async function closeHttp(server) {
  await new Promise((resolve) => server.close(resolve));
}

async function readIncomingBody(req) {
  const chunks = [];
  for await (const ch of req) {
    chunks.push(ch);
  }
  return Buffer.concat(chunks);
}

export async function runSelfTest() {
  const upstreamCaptured = [];
  let upstreamMode = 'ok';
  let killSwitch = '0';
  let upstreamTimeoutMs;

  const upstreamServer = http.createServer(async (req, res) => {
    const rawBody = await readIncomingBody(req);
    upstreamCaptured.push({
      method: req.method,
      url: req.url,
      headers: { ...req.headers },
      bodyText: rawBody.toString('utf8'),
    });

    if (upstreamMode === 'hang') {
      const timer = setTimeout(() => {
        if (!res.writableEnded) {
          res.statusCode = 200;
          res.end('{}');
        }
      }, 2000);
      req.on('close', () => clearTimeout(timer));
      return;
    }

    if (upstreamMode === 'auth-fail') {
      res.statusCode = 401;
      res.setHeader('Content-Type', 'application/json');
      res.end(JSON.stringify({ error: 'invalid_token' }));
      return;
    }

    res.statusCode = 200;
    res.setHeader('Content-Type', 'application/json');
    res.end(JSON.stringify({ status: 1, leakedTokenEcho: SECRET_TOKEN }));
  });

  const upstreamBase = await listenHttp(upstreamServer);

  const workerServer = http.createServer(async (req, res) => {
    const bodyBuf = await readIncomingBody(req);
    const fullUrl = `http://127.0.0.1${req.url}`;
    const init = {
      method: req.method,
      headers: req.headers,
    };
    if (req.method !== 'GET' && req.method !== 'HEAD') {
      init.body = bodyBuf;
    }
    const webReq = new Request(fullUrl, init);
    const webRes = await handleRequest(
      webReq,
      {
        POSTHOG_PROJECT_TOKEN: SECRET_TOKEN,
        POSTHOG_INGEST_URL: `${upstreamBase}/batch/`,
        TELEMETRY_ALLOW_LOCAL_INGEST: '1',
        TELEMETRY_KILL_SWITCH: killSwitch,
      },
      fetch,
      upstreamTimeoutMs ? { upstreamTimeoutMs } : undefined,
    );
    res.statusCode = webRes.status;
    webRes.headers.forEach((v, k) => res.setHeader(k, v));
    const outBuf = Buffer.from(await webRes.arrayBuffer());
    res.end(outBuf);
  });

  const workerBase = await listenHttp(workerServer);
  const endpoint = `${workerBase}/v1/batch`;

  try {
    // 1. 프라이버시 경계·헤더 스트리핑·Secret 비노출 실제 HTTP 왕복 검증
    const res1 = await fetch(endpoint, {
      method: 'POST',
      headers: {
        'Content-Type': 'application/json; charset=utf-8',
        'CF-Connecting-IP': '198.51.100.9',
        'X-Forwarded-For': '198.51.100.9',
        'X-Real-IP': '198.51.100.9',
        'True-Client-IP': '198.51.100.9',
        'User-Agent': 'SensitiveHostUA/9.9',
        Cookie: 'session=secret',
        Origin: 'tauri://localhost',
        Referer: 'https://internal.example.invalid/doc',
        'Accept-Language': 'ko-KR',
      },
      body: JSON.stringify({
        batch: [
          {
            event: 'app_active',
            distinct_id: VALID_ID,
            timestamp: '2026-12-01T09:00:00Z',
            properties: {
              app_version: '1.8.1',
              os: 'macos',
              channel: 'mac-app',
              environment: 'staging',
              $ip: '203.0.113.10',
              window_title: 'PrivateTitle',
            },
          },
        ],
      }),
    });
    assert.equal(res1.status, 202);
    const body1 = await res1.text();
    assert.equal(body1.includes(SECRET_TOKEN), false, '응답에 Secret 토큰이 노출되면 안 됩니다.');
    assert.equal(upstreamCaptured.length, 1);

    const up = upstreamCaptured[0];
    assert.equal(up.headers['user-agent'], 'Shookshok-Telemetry-Proxy/1');
    for (const forbidden of [
      'cf-connecting-ip',
      'x-forwarded-for',
      'x-real-ip',
      'true-client-ip',
      'cookie',
      'origin',
      'referer',
    ]) {
      assert.equal(up.headers[forbidden], undefined, `${forbidden} 헤더가 전달되면 안 됩니다.`);
    }
    const wiredLang = up.headers['accept-language'];
    assert.equal(
      wiredLang === undefined || wiredLang === '*',
      true,
      `수신 Accept-Language가 전달되면 안 됩니다: ${wiredLang}`,
    );
    const upJson = JSON.parse(up.bodyText);
    assert.equal(upJson.api_key, SECRET_TOKEN);
    assert.equal(upJson.batch[0].properties.$ip, '0.0.0.0');
    assert.equal(upJson.batch[0].properties.$geoip_disable, true);
    assert.equal(upJson.batch[0].properties.$process_person_profile, false);
    assert.equal(upJson.batch[0].properties.schema_version, 1);
    assert.equal(upJson.batch[0].properties.window_title, undefined);

    // 2. Kill Switch 활성 시 업스트림 0건 + 503 Retry-After: 3600
    killSwitch = '1';
    const killRes = await fetch(endpoint, {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ batch: [{ event: 'app_active', distinct_id: VALID_ID }] }),
    });
    assert.equal(killRes.status, 503);
    assert.equal(killRes.headers.get('retry-after'), '3600');
    assert.equal(upstreamCaptured.length, 1);
    killSwitch = '0';

    // 3. 경로·메서드·압축·크기 가드
    assert.equal((await fetch(endpoint, { method: 'GET' })).status, 405);
    assert.equal((await fetch(`${endpoint}?debug=1`, { method: 'POST', body: '{}' })).status, 404);
    assert.equal(
      (
        await fetch(endpoint, {
          method: 'POST',
          headers: { 'Content-Type': 'application/json', 'Content-Encoding': 'gzip' },
          body: '{}',
        })
      ).status,
      415,
    );
    assert.equal(
      (
        await fetch(endpoint, {
          method: 'POST',
          headers: { 'Content-Type': 'application/json' },
          body: 'x'.repeat(33 * 1024),
        })
      ).status,
      413,
    );

    // 4. 업스트림 401 -> 503 + Retry-After: 3600
    upstreamMode = 'auth-fail';
    const authRes = await fetch(endpoint, {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ batch: [{ event: 'app_active', distinct_id: VALID_ID }] }),
    });
    assert.equal(authRes.status, 503);
    assert.equal(authRes.headers.get('retry-after'), '3600');

    // 5. 업스트림 행 -> AbortController 타임아웃 즉시 503 Retry-After: 120
    upstreamMode = 'hang';
    upstreamTimeoutMs = 60;
    const t0 = Date.now();
    const hangRes = await fetch(endpoint, {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ batch: [{ event: 'app_active', distinct_id: VALID_ID }] }),
    });
    const elapsed = Date.now() - t0;
    assert.equal(hangRes.status, 503);
    assert.equal(hangRes.headers.get('retry-after'), '120');
    assert.equal(elapsed < 800, true, `타임아웃 응답 지연: ${elapsed}ms`);

    // 6. 원격 스모크 함수 자체 검증 (구버전 400 vs v2 415 판별 포함, 업스트림 호출 없음)
    upstreamMode = 'ok';
    upstreamTimeoutMs = 8500;
    killSwitch = '0';
    await runRemoteSmoke(endpoint, { sendTestBatch: false });

    console.log('[verify-staging] --self-test 전체 통과 (HTTP 프라이버시/KillSwitch/WAF 경계/401/타임아웃/v2 판별)');
  } finally {
    await closeHttp(workerServer);
    await closeHttp(upstreamServer);
  }
}

export async function runRemoteSmoke(targetUrl, { sendTestBatch = false } = {}) {
  const url = new URL(targetUrl);
  const appUa = { 'User-Agent': 'Shookshok-Telemetry/1' };

  const getRes = await fetch(url, { method: 'GET', headers: appUa });
  await getRes.arrayBuffer();
  assert.equal(getRes.status === 403 || getRes.status === 405, true, `GET 차단 기대, 실제 HTTP ${getRes.status}`);

  const wrongPath = new URL('/v2/batch', url.origin);
  const pathRes = await fetch(wrongPath, {
    method: 'POST',
    headers: { ...appUa, 'Content-Type': 'application/json' },
    body: '{}',
  });
  await pathRes.arrayBuffer();
  assert.equal(pathRes.status === 403 || pathRes.status === 404, true, `잘못된 경로 차단 기대, 실제 HTTP ${pathRes.status}`);

  const gzipRes = await fetch(url, {
    method: 'POST',
    headers: { ...appUa, 'Content-Type': 'application/json', 'Content-Encoding': 'gzip' },
    body: '{}',
  });
  await gzipRes.arrayBuffer();
  assert.equal(gzipRes.status === 403 || gzipRes.status === 415, true, `압축 차단 기대, 실제 HTTP ${gzipRes.status}`);

  // 403 착시 방지: 앱 UA로 Worker까지 도달하고 Secret/KillSwitch 가드를 통과해 415가 반환되는지 확인
  const textPlainRes = await fetch(url, {
    method: 'POST',
    headers: { ...appUa, 'Content-Type': 'text/plain' },
    body: '{}',
  });
  const textPlainBody = await textPlainRes.json().catch(() => ({}));
  assert.equal(textPlainRes.status, 415, `text/plain 415 기대, 실제 HTTP ${textPlainRes.status}`);
  assert.equal(textPlainBody.error, 'unsupported_media_type');

  // 구버전(400 invalid_batch) vs 신버전 v2(415 unsupported_media_type) 판별
  const evilMediaRes = await fetch(url, {
    method: 'POST',
    headers: { ...appUa, 'Content-Type': 'application/json-evil' },
    body: '{}',
  });
  const evilMediaBody = await evilMediaRes.json().catch(() => ({}));
  assert.equal(
    evilMediaRes.status,
    415,
    `v2 엄격 Content-Type 415 기대(400이면 구버전), 실제 HTTP ${evilMediaRes.status} (${evilMediaBody.error ?? ''})`,
  );
  assert.equal(evilMediaBody.error, 'unsupported_media_type');

  // 안내 사이트 경로 판별(PostHog 기록 없음): 공식 Origin의 text/plain(sendBeacon)은 415가 아니라 본문 검사(400)까지 가야 한다.
  const siteProbeRes = await fetch(url, {
    method: 'POST',
    headers: {
      'User-Agent': 'Mozilla/5.0 (verify-staging site probe)',
      'Content-Type': 'text/plain;charset=UTF-8',
      Origin: 'https://shookshok.link',
    },
    body: '{}',
  });
  const siteProbeBody = await siteProbeRes.json().catch(() => ({}));
  assert.equal(
    siteProbeRes.status,
    400,
    `사이트 경로 400 기대(415면 사이트 경로 미배포), 실제 HTTP ${siteProbeRes.status} (${siteProbeBody.error ?? ''})`,
  );
  assert.equal(siteProbeBody.error, 'invalid_batch');

  if (sendTestBatch) {
    const postRes = await fetch(url, {
      method: 'POST',
      headers: { ...appUa, 'Content-Type': 'application/json' },
      body: JSON.stringify({
        batch: [
          {
            event: 'app_active',
            distinct_id: VALID_ID,
            timestamp: new Date().toISOString().replace(/\.\d{3}Z$/, 'Z'),
            properties: {
              environment: 'test',
              channel: 'win-nsis',
              app_version: '1.8.1',
            },
          },
        ],
      }),
    });
    assert.equal(postRes.status, 202, `테스트 배치 202 기대, 실제 HTTP ${postRes.status}`);
  }

  console.log(`[verify-staging] --target ${targetUrl} 통과 (sendTestBatch=${sendTestBatch})`);
}

const isMain = Boolean(process.argv[1]) && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url);
if (isMain) {
  const args = process.argv.slice(2);
  if (args.includes('--self-test')) {
    await runSelfTest();
  } else {
    const idx = args.indexOf('--target');
    const target = idx >= 0 ? args[idx + 1] : '';
    if (!target) {
      console.error('사용법: verify-staging.mjs --self-test | --target <url> [--send-test-batch]');
      process.exit(2);
    }
    await runRemoteSmoke(target, { sendTestBatch: args.includes('--send-test-batch') });
  }
}

void pathToFileURL;
