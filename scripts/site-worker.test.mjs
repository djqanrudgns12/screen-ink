// infra/site/worker.mjs 시험: www는 대표 주소로 301, 나머지는 정적 파일로 넘긴다.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import worker from '../infra/site/worker.mjs';

const env = { ASSETS: { fetch: async (req) => new Response('asset:' + new URL(req.url).pathname, { status: 200 }) } };

test('www 주소는 경로·쿼리를 유지한 채 대표 주소로 301 이동한다', async () => {
  const res = await worker.fetch(new Request('https://www.shookshok.link/guides/screen-zoom/?a=1'), env);
  assert.equal(res.status, 301);
  assert.equal(res.headers.get('location'), 'https://shookshok.link/guides/screen-zoom/?a=1');
});

test('http www 주소도 https 대표 주소로 보낸다', async () => {
  const res = await worker.fetch(new Request('http://www.shookshok.link/'), env);
  assert.equal(res.headers.get('location'), 'https://shookshok.link/');
});

test('대표 주소는 정적 파일을 그대로 준다', async () => {
  const res = await worker.fetch(new Request('https://shookshok.link/privacy/'), env);
  assert.equal(res.status, 200);
  assert.equal(await res.text(), 'asset:/privacy/');
});
