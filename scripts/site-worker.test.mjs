// infra/site/worker.mjs 시험: www 301 리다이렉트, 수동 언어 쿠키, 브라우저 언어·IP 레퍼런스 하이브리드 분기, 봇/CI 보호를 검증한다.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import worker, { parseAcceptLanguage, decideLandingLocale } from '../infra/site/worker.mjs';

const env = {
  ASSETS: {
    fetch: async (req) => new Response('asset:' + new URL(req.url).pathname, {
      status: 200,
      headers: { 'Content-Type': 'text/html; charset=utf-8' },
    }),
  },
};

function makeReq(url, { headers = {}, cf } = {}) {
  const req = new Request(url, { headers });
  if (cf) Object.defineProperty(req, 'cf', { value: cf });
  return req;
}

const BROWSER = {
  'user-agent': 'Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 Chrome/131.0.0.0 Safari/537.36',
  accept: 'text/html,application/xhtml+xml,application/xml;q=0.9,*/*;q=0.8',
  'sec-fetch-mode': 'navigate',
};

test('www 주소는 경로·쿼리를 유지한 채 대표 주소로 301 이동한다', async () => {
  const res = await worker.fetch(makeReq('https://www.shookshok.link/guides/screen-zoom/?a=1'), env);
  assert.equal(res.status, 301);
  assert.equal(res.headers.get('location'), 'https://shookshok.link/guides/screen-zoom/?a=1');
});

test('http www 주소도 https 대표 주소로 보낸다', async () => {
  const res = await worker.fetch(makeReq('http://www.shookshok.link/'), env);
  assert.equal(res.status, 301);
  assert.equal(res.headers.get('location'), 'https://shookshok.link/');
});

test('대표 주소 하위 경로는 정적 파일을 그대로 준다', async () => {
  const res = await worker.fetch(makeReq('https://shookshok.link/privacy/', { headers: BROWSER, cf: { country: 'US' } }), env);
  assert.equal(res.status, 200);
  assert.equal(await res.text(), 'asset:/privacy/');
});

test('/en/ 직접 진입은 한국어 브라우저·국내 IP여도 강제 이동하지 않는다', async () => {
  const res = await worker.fetch(makeReq('https://shookshok.link/en/', {
    headers: { ...BROWSER, 'accept-language': 'ko-KR,ko;q=0.9' },
    cf: { country: 'KR' },
  }), env);
  assert.equal(res.status, 200);
  assert.equal(await res.text(), 'asset:/en/');
});

test('?lang=en·?lang=ko 수동 전환은 쿠키를 저장하고 utm 파라미터를 보존해 이동한다', async () => {
  const toEn = await worker.fetch(makeReq('https://shookshok.link/?lang=en&utm_source=youtube&utm_medium=bio', { headers: BROWSER }), env);
  assert.equal(toEn.status, 302);
  assert.equal(toEn.headers.get('location'), 'https://shookshok.link/en/?utm_source=youtube&utm_medium=bio');
  assert.match(toEn.headers.get('set-cookie') || '', /^shookshok_lang=en;.*SameSite=Lax; Secure/);
  assert.equal(toEn.headers.get('x-shookshok-lang-reason'), 'query-switch');

  const toKo = await worker.fetch(makeReq('https://shookshok.link/en/?lang=ko&utm_campaign=launch', { headers: BROWSER }), env);
  assert.equal(toKo.status, 302);
  assert.equal(toKo.headers.get('location'), 'https://shookshok.link/?utm_campaign=launch');
  assert.match(toKo.headers.get('set-cookie') || '', /^shookshok_lang=ko;/);
});

test('저장된 shookshok_lang 쿠키는 Accept-Language·IP보다 우선한다', async () => {
  const enCookieInKr = await worker.fetch(makeReq('https://shookshok.link/?utm_source=nav', {
    headers: { ...BROWSER, 'accept-language': 'ko-KR,ko;q=0.9', cookie: 'other=1; shookshok_lang=en' },
    cf: { country: 'KR' },
  }), env);
  assert.equal(enCookieInKr.status, 302);
  assert.equal(enCookieInKr.headers.get('location'), 'https://shookshok.link/en/?utm_source=nav');
  assert.equal(enCookieInKr.headers.get('x-shookshok-lang-reason'), 'cookie-en');

  const koCookieOverseas = await worker.fetch(makeReq('https://shookshok.link/', {
    headers: { ...BROWSER, 'accept-language': 'en-US,en;q=0.9', cookie: 'shookshok_lang=ko' },
    cf: { country: 'US' },
  }), env);
  assert.equal(koCookieOverseas.status, 200);
  assert.equal(koCookieOverseas.headers.get('x-shookshok-lang-reason'), 'cookie-ko');
});

test('Accept-Language q 가중치와 비와일드카드 파싱을 정확히 처리한다', () => {
  assert.deepEqual(parseAcceptLanguage('ko-KR,ko;q=0.9,en-US;q=0.8'), { primary: 'ko-kr', isPrimaryKo: true, hasKo: true });
  assert.deepEqual(parseAcceptLanguage('en-US;q=0.7,ko-KR;q=0.95'), { primary: 'ko-kr', isPrimaryKo: true, hasKo: true });
  assert.deepEqual(parseAcceptLanguage('en-US,en;q=0.9,ko;q=0.8'), { primary: 'en-us', isPrimaryKo: false, hasKo: true });
  assert.deepEqual(parseAcceptLanguage('en-US,ko;q=0'), { primary: 'en-us', isPrimaryKo: false, hasKo: false });
  assert.deepEqual(parseAcceptLanguage('*'), { primary: null, isPrimaryKo: false, hasKo: false });
});

test('4x3 하이브리드 매트릭스: 한국어 브라우저(해외 포함) 및 국내 IP 레퍼런스를 정확히 판정한다', async () => {
  // 1. ko 최우선: KR / 해외 / 미확인 모두 한국어
  assert.deepEqual(decideLandingLocale('ko-KR,ko;q=0.9,en;q=0.8', 'KR'), { locale: 'ko', reason: 'lang-ko-geo-kr' });
  assert.deepEqual(decideLandingLocale('ko-KR,ko;q=0.9,en;q=0.8', 'US'), { locale: 'ko', reason: 'lang-ko-overseas' });
  assert.deepEqual(decideLandingLocale('ko-KR,ko;q=0.9,en;q=0.8', null), { locale: 'ko', reason: 'lang-ko-unknown-geo' });

  // 2. ko 2순위 이상 혼재: KR은 한국어, 해외/미확인은 영어
  assert.deepEqual(decideLandingLocale('en-US,en;q=0.9,ko;q=0.8', 'KR'), { locale: 'ko', reason: 'geo-kr-has-ko' });
  assert.deepEqual(decideLandingLocale('en-US,en;q=0.9,ko;q=0.8', 'US'), { locale: 'en', reason: 'lang-non-ko-geo-overseas' });
  assert.deepEqual(decideLandingLocale('en-US,en;q=0.9,ko;q=0.8', 'XX'), { locale: 'en', reason: 'lang-non-ko-unknown-geo' });

  // 3. 외국어 전용: KR 레퍼런스는 한국어, 해외/미확인은 영어
  assert.deepEqual(decideLandingLocale('en-US,en;q=0.9', 'KR'), { locale: 'ko', reason: 'geo-kr-ref' });
  assert.deepEqual(decideLandingLocale('ja,en;q=0.8', 'JP'), { locale: 'en', reason: 'lang-non-ko-geo-overseas' });
  assert.deepEqual(decideLandingLocale('de-DE,de;q=0.9', null), { locale: 'en', reason: 'lang-non-ko-unknown-geo' });

  // 4. 헤더 없음/*: KR 한국어, 해외 영어, 미확인 기본 한국어
  assert.deepEqual(decideLandingLocale('', 'KR'), { locale: 'ko', reason: 'geo-kr-no-lang' });
  assert.deepEqual(decideLandingLocale('*', 'GB'), { locale: 'en', reason: 'geo-overseas-no-lang' });
  assert.deepEqual(decideLandingLocale('', undefined), { locale: 'ko', reason: 'default-ko' });

  // 실제 fetch 응답 헤더 검증 (해외 + 한국어 브라우저 → 200, 해외 + 영어 브라우저 → 302)
  const koAbroad = await worker.fetch(makeReq('https://shookshok.link/', {
    headers: { ...BROWSER, 'accept-language': 'ko-KR,ko;q=0.9,en-US;q=0.8' },
    cf: { country: 'US' },
  }), env);
  assert.equal(koAbroad.status, 200);
  assert.equal(koAbroad.headers.get('set-cookie'), null, '자동 판정 시에는 쿠키를 발급하지 않는다');
  assert.equal(koAbroad.headers.get('cache-control'), 'private, no-store');
  assert.match(koAbroad.headers.get('vary') || '', /Accept-Language/);
  assert.equal(koAbroad.headers.get('x-shookshok-lang-reason'), 'lang-ko-overseas');

  const enAbroad = await worker.fetch(makeReq('https://shookshok.link/?utm_source=gh', {
    headers: { ...BROWSER, 'accept-language': 'en-US,en;q=0.9' },
    cf: { country: 'US' },
  }), env);
  assert.equal(enAbroad.status, 302);
  assert.equal(enAbroad.headers.get('location'), 'https://shookshok.link/en/?utm_source=gh');
  assert.equal(enAbroad.headers.get('x-shookshok-lang-reason'), 'lang-non-ko-geo-overseas');
});

test('검색엔진 봇·curl·비내비게이션 요청은 해외 IP·영어 헤더여도 루트 200을 유지한다', async () => {
  for (const ua of [
    'Mozilla/5.0 (compatible; Googlebot/2.1; +http://www.google.com/bot.html)',
    'Mozilla/5.0 (compatible; Yeti/1.1; +http://naver.me/spd)',
    'curl/8.7.1',
  ]) {
    const res = await worker.fetch(makeReq('https://shookshok.link/', {
      headers: { 'user-agent': ua, 'accept-language': 'en-US' },
      cf: { country: 'US' },
    }), env);
    assert.equal(res.status, 200, ua);
    assert.equal(res.headers.get('x-shookshok-lang-reason'), 'bypass-bot');
  }

  const nonNav = await worker.fetch(makeReq('https://shookshok.link/', {
    headers: { ...BROWSER, 'sec-fetch-mode': 'cors', 'accept-language': 'en-US' },
    cf: { country: 'US' },
  }), env);
  assert.equal(nonNav.status, 200);
  assert.equal(nonNav.headers.get('x-shookshok-lang-reason'), 'bypass-non-nav');
});
