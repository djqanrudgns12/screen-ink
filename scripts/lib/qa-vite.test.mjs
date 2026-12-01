import assert from 'node:assert/strict';
import http from 'node:http';
import { test } from 'node:test';
import { findFreePort, waitForHttp } from './qa-vite.mjs';

test('findFreePort는 유효한 비-0 포트를 반환한다', async () => {
  const port = await findFreePort();
  assert.equal(Number.isInteger(port), true);
  assert.equal(port > 0 && port <= 65535, true);
});

test('waitForHttp는 2xx 응답을 기다리고 타임아웃 시 오류를 던진다', async () => {
  let ready = false;
  const server = http.createServer((_req, res) => {
    res.statusCode = ready ? 200 : 503;
    res.end(ready ? 'ok' : 'starting');
  });

  await new Promise((resolve) => server.listen(0, '127.0.0.1', resolve));
  try {
    const addr = server.address();
    const url = `http://127.0.0.1:${addr.port}/health`;
    const timer = setTimeout(() => {
      ready = true;
    }, 60);
    try {
      await waitForHttp(url, 2000, 20);
    } finally {
      clearTimeout(timer);
    }

    ready = false;
    await assert.rejects(() => waitForHttp(url, 80, 20), /응답 시간 초과/);
  } finally {
    await new Promise((resolve) => server.close(resolve));
  }
});
