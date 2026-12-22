// 안내 사이트 방문 통계(site/assets/site-stats.js) 시험: 값 정리·로봇/추적 거부 건너뛰기·내려받기 분류,
// 그리고 실제로 만든 비컨 본문이 통계 프록시(infra/telemetry-worker)의 사이트 규칙을 그대로 통과하는지 본다.
import assert from 'node:assert/strict';
import fs from 'node:fs';
import { test } from 'node:test';
import vm from 'node:vm';
import { handleRequest } from '../infra/telemetry-worker/src/index.mjs';

const source = fs.readFileSync(new URL('../site/assets/site-stats.js', import.meta.url), 'utf8');
const BASE = { URL, URLSearchParams, Uint8Array, Math, JSON, RegExp, Object, Array, String };

function loadModule() {
  const context = vm.createContext({ ...BASE });
  vm.runInContext(source, context);
  return context.ShookshokSiteStats;
}

// 브라우저 흉내: 비컨·클릭 수신기를 기록한다.
function runInPage({ host = 'shookshok.link', pathname = '/', search = '', referrer = '', nav = {}, is404 = false, sessionStorage, globals = {}, doc = {} } = {}) {
  const beacons = [];
  const listeners = {};
  const store = new Map();
  const context = vm.createContext({
    ...BASE,
    ...globals,
    crypto: globalThis.crypto,
    location: { hostname: host, pathname, search },
    navigator: {
      userAgent: 'Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0 Safari/537.36',
      maxTouchPoints: 0,
      sendBeacon: (url, body) => {
        beacons.push({ url, body: JSON.parse(body) });
        return true;
      },
      ...nav,
    },
    sessionStorage: sessionStorage ?? { getItem: k => store.get(k) ?? null, setItem: (k, v) => store.set(k, String(v)) },
    document: {
      referrer,
      querySelector: sel => (is404 && sel === 'script[data-page="404"]' ? {} : null),
      addEventListener: (type, fn) => {
        listeners[type] = fn;
      },
      ...doc,
    },
  });
  context.window = context;
  vm.runInContext(source, context);
  return { beacons, listeners, store };
}

// closest()만 흉내 낸 링크: ancestors는 [선택자 → 돌려줄 요소] 표
function fakeLink(href, { dl = null, ancestors = {} } = {}) {
  const a = {
    href,
    getAttribute: name => (name === 'data-dl' ? dl : null),
    closest(sel) {
      if (sel === 'a[href]') return a;
      return ancestors[sel] ?? null;
    },
  };
  return a;
}

test('경로는 폴더 주소로 맞추고, 없는 주소는 /404 하나로 묶는다', () => {
  const S = loadModule();
  assert.equal(S.normalizePath('/', false), '/');
  assert.equal(S.normalizePath('/guides/screen-zoom/', false), '/guides/screen-zoom/');
  assert.equal(S.normalizePath('/privacy', false), '/privacy/');
  assert.equal(S.normalizePath('/en/index.html', false), '/en/');
  assert.equal(S.normalizePath('/feed.xml', false), '/feed.xml');
  assert.equal(S.normalizePath('/아무/주소?x=1', true), '/404');
  assert.equal(S.normalizePath('/' + 'a'.repeat(80) + '/', false), 'other', '64자를 넘으면 원문 대신 other');
  assert.equal(S.normalizePath('/a b/', false), 'other', '허용 밖 문자');
});

test('들어온 곳은 호스트 이름만: 없으면 direct, 사이트 안이면 internal', () => {
  const S = loadModule();
  assert.equal(S.referrerHost('', 'shookshok.link'), 'direct');
  assert.equal(S.referrerHost('not a url', 'shookshok.link'), 'direct');
  assert.equal(S.referrerHost('https://shookshok.link/guides/', 'shookshok.link'), 'internal');
  assert.equal(S.referrerHost('https://www.shookshok.link/', 'shookshok.link'), 'internal');
  assert.equal(S.referrerHost('https://search.naver.com/search.naver?query=%ED%8C%90%EC%84%9C', 'shookshok.link'), 'search.naver.com');
  assert.equal(S.referrerHost('https://WWW.Google.com/', 'shookshok.link'), 'www.google.com');
});

test('utm 값은 세 가지만, 소문자·허용 문자로 정리하고 빈 값은 뺀다', () => {
  const S = loadModule();
  assert.deepEqual(
    { ...S.utmParams('?utm_source=Naver Blog&utm_medium=social&utm_campaign=<b>겨울연수</b>&utm_term=secret&email=a@b.c') },
    { utm_source: 'naver-blog', utm_medium: 'social', utm_campaign: 'b겨울연수/b' },
  );
  assert.deepEqual({ ...S.utmParams('?utm_source=%20%20') }, {});
  assert.equal(S.utmParams(`?utm_campaign=${'가'.repeat(70)}`).utm_campaign, '가'.repeat(64), '캠페인은 앞 64자');
  assert.deepEqual({ ...S.utmParams('') }, {});
});

test('기기 종류와 보내지 않는 경우(자동화·로봇·DNT·GPC)', () => {
  const S = loadModule();
  assert.equal(S.deviceType('Mozilla/5.0 (iPhone; CPU iPhone OS 18_0 like Mac OS X) Mobile/15E148', 5), 'mobile');
  assert.equal(S.deviceType('Mozilla/5.0 (Linux; Android 15; SM-X710) AppleWebKit/537.36 Chrome/131 Safari/537.36', 5), 'tablet');
  assert.equal(S.deviceType('Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) Safari/605.1.15', 5), 'tablet', '데스크톱 모드 iPad');
  assert.equal(S.deviceType('Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) Safari/605.1.15', 0), 'desktop');
  assert.equal(S.deviceType('', 0), 'unknown');

  const chrome = 'Mozilla/5.0 (Windows NT 10.0; Win64; x64) Chrome/131.0 Safari/537.36';
  assert.equal(S.shouldSkip({ userAgent: chrome }, {}), false);
  assert.equal(S.shouldSkip({ userAgent: chrome, webdriver: true }, {}), true);
  assert.equal(S.shouldSkip({ userAgent: 'Mozilla/5.0 (compatible; Yeti/1.1; +https://naver.me/spd)' }, {}), true);
  assert.equal(S.shouldSkip({ userAgent: 'Mozilla/5.0 (compatible; Googlebot/2.1)' }, {}), true);
  assert.equal(S.shouldSkip({ userAgent: 'Mozilla/5.0 HeadlessChrome/131.0' }, {}), true);
  assert.equal(S.shouldSkip({ userAgent: chrome, doNotTrack: '1' }, {}), true);
  assert.equal(S.shouldSkip({ userAgent: chrome }, { doNotTrack: '1' }), true);
  assert.equal(S.shouldSkip({ userAgent: chrome, globalPrivacyControl: true }, {}), true);
});

test('내려받기 분류: Store·exe·zip·mac·릴리스 목록, 그 밖의 링크는 null', () => {
  const S = loadModule();
  const DL = 'https://github.com/djqanrudgns12/screen-ink/releases/download/v1.9.9';
  assert.equal(S.classifyDownload('https://apps.microsoft.com/detail/9p6txtxncl95', null), 'win-store');
  assert.equal(S.classifyDownload('https://github.com/djqanrudgns12/screen-ink/releases/latest', 'exe'), 'win-nsis');
  assert.equal(S.classifyDownload(`${DL}/Shookshok_1.9.9_x64-setup.exe`, 'exe'), 'win-nsis', 'release-links.js가 주소를 바꾼 뒤');
  assert.equal(S.classifyDownload(`${DL}/Shookshok_1.9.9_x64-portable.zip`, 'zip'), 'win-portable');
  assert.equal(S.classifyDownload('https://github.com/djqanrudgns12/screen-ink/releases/latest', 'mac'), 'mac-app');
  assert.equal(S.classifyDownload(`${DL}/Shookshok_1.9.9_aarch64.dmg`, null), 'mac-app');
  assert.equal(S.classifyDownload(`${DL}/Shookshok_1.9.9_aarch64.app.zip`, null), 'mac-app');
  assert.equal(S.classifyDownload(`${DL}/Shookshok_1.9.9_x64-setup.exe`, null), 'win-nsis');
  assert.equal(S.classifyDownload(`${DL}/Shookshok_1.9.9_x64-portable.zip`, null), 'win-portable');
  assert.equal(S.classifyDownload('https://github.com/djqanrudgns12/screen-ink/releases', null), 'releases');
  assert.equal(S.classifyDownload('https://github.com/djqanrudgns12/screen-ink', null), null);
  assert.equal(S.classifyDownload('https://github.com/djqanrudgns12/screen-ink/issues', null), null);
  assert.equal(S.classifyDownload('https://shookshok.link/#download', null), null);
  assert.equal(S.classifyDownload('', null), null);
});

test('누른 위치: 상단 메뉴·바닥글·알려진 구역, 나머지 본문은 body', () => {
  const S = loadModule();
  const at = ancestors => fakeLink('https://apps.microsoft.com/detail/9p6txtxncl95', { ancestors });
  assert.equal(S.placementOf(at({ '[data-nav], .nav, .g-nav': {} })), 'nav');
  assert.equal(S.placementOf(at({ footer: {} })), 'footer');
  assert.equal(S.placementOf(at({ 'section[id]': { id: 'top' }, main: {} })), 'hero');
  assert.equal(S.placementOf(at({ 'section[id]': { id: 'download' }, main: {} })), 'download');
  assert.equal(S.placementOf(at({ 'section[id]': { id: 'faq' }, main: {} })), 'faq');
  assert.equal(S.placementOf(at({ 'section[id]': { id: 'capture' }, main: {} })), 'body');
  assert.equal(S.placementOf(at({ main: {} })), 'body');
  assert.equal(S.placementOf(at({})), 'other');
  assert.equal(S.placementOf(null), 'other');
});

test('방문 ID: 탭 안에서는 같은 값, 워커 distinct_id 규칙에 맞고, 저장소가 막혀도 동작', () => {
  const S = loadModule();
  const store = new Map();
  const storage = { getItem: k => store.get(k) ?? null, setItem: (k, v) => store.set(k, v) };
  const id = S.visitId(storage, globalThis.crypto);
  assert.match(id, /^site-[A-Za-z0-9]{20}$/);
  assert.match(id, /^[a-zA-Z0-9_-]{8,128}$/, '워커 DISTINCT_ID_RE');
  assert.equal(S.visitId(storage, globalThis.crypto), id);
  const blocked = { getItem() { throw new Error('SecurityError'); }, setItem() { throw new Error('SecurityError'); } };
  assert.match(S.visitId(blocked, globalThis.crypto), /^site-[A-Za-z0-9]{20}$/);
  store.set('shookshok-site-visit', 'evil value');
  assert.notEqual(S.visitId(storage, globalThis.crypto), 'evil value', '형식이 틀린 저장값은 버린다');
});

test('실제 사이트에서만 보낸다: 다른 주소·DNT·자동화 브라우저는 0건', () => {
  for (const host of ['localhost', '127.0.0.1', 'shookshok-site.example.workers.dev', 'evil.example']) {
    assert.equal(runInPage({ host }).beacons.length, 0, host);
  }
  assert.equal(runInPage({ nav: { doNotTrack: '1' } }).beacons.length, 0);
  assert.equal(runInPage({ nav: { globalPrivacyControl: true } }).beacons.length, 0);
  assert.equal(runInPage({ nav: { webdriver: true } }).beacons.length, 0);
  const { beacons, listeners } = runInPage({ nav: { webdriver: true } });
  assert.equal(beacons.length + Object.keys(listeners).length, 0, '클릭 수신기도 달지 않는다');
});

test('조회 비컨·내려받기 비컨이 통계 프록시 사이트 규칙을 값 손실 없이 통과한다', async () => {
  const page = runInPage({
    pathname: '/guides/screen-capture/',
    search: '?utm_source=band&utm_medium=social&utm_campaign=겨울연수',
    referrer: 'https://search.naver.com/search.naver?query=%ED%99%94%EB%A9%B4',
  });
  assert.equal(page.beacons.length, 1);
  const view = page.beacons[0];
  assert.equal(view.url, 'https://telemetry.ssamuniverse.com/v1/batch');
  const ev = view.body.batch[0];
  assert.equal(ev.event, 'site_pageview');
  assert.deepEqual(ev.properties, {
    path: '/guides/screen-capture/',
    referrer_host: 'search.naver.com',
    device: 'desktop',
    utm_source: 'band',
    utm_medium: 'social',
    utm_campaign: '겨울연수',
  });

  // 내려받기 링크 클릭(가운데 클릭 포함), 일반 링크·오른쪽 클릭은 보내지 않는다.
  const store = fakeLink('https://apps.microsoft.com/detail/9p6txtxncl95', { ancestors: { 'section[id]': { id: 'top' }, main: {} } });
  page.listeners.click({ type: 'click', target: store });
  page.listeners.auxclick({ type: 'auxclick', button: 1, target: fakeLink('https://github.com/djqanrudgns12/screen-ink/releases', { ancestors: { footer: {} } }) });
  page.listeners.auxclick({ type: 'auxclick', button: 2, target: store });
  page.listeners.click({ type: 'click', target: fakeLink('https://shookshok.link/guides/') });
  page.listeners.click({ type: 'click', target: { closest: () => null } });
  assert.equal(page.beacons.length, 3);
  assert.deepEqual(page.beacons[1].body.batch[0].properties, { path: '/guides/screen-capture/', target: 'win-store', placement: 'hero', device: 'desktop' });
  assert.deepEqual(page.beacons[2].body.batch[0].properties, { path: '/guides/screen-capture/', target: 'releases', placement: 'footer', device: 'desktop' });
  const ids = new Set(page.beacons.map(b => b.body.batch[0].distinct_id));
  assert.equal(ids.size, 1, '한 탭의 조회·클릭은 같은 방문 ID');

  for (const beacon of page.beacons) {
    let forwarded = null;
    const res = await handleRequest(
      new Request(beacon.url, {
        method: 'POST',
        headers: { 'Content-Type': 'text/plain;charset=UTF-8', Origin: 'https://shookshok.link' },
        body: JSON.stringify(beacon.body),
      }),
      { POSTHOG_PROJECT_TOKEN: 'phc_test_token', POSTHOG_INGEST_URL: 'https://us.i.posthog.com/batch/', TELEMETRY_KILL_SWITCH: '0' },
      async req => {
        forwarded = await req.json();
        return new Response('{}', { status: 200 });
      },
    );
    assert.equal(res.status, 202);
    const out = forwarded.batch[0];
    const sent = beacon.body.batch[0];
    assert.equal(out.event, sent.event);
    assert.equal(out.distinct_id, sent.distinct_id);
    for (const [k, v] of Object.entries(sent.properties)) assert.equal(out.properties[k], v, `${sent.event}.${k}가 프록시에서 빠지면 안 된다`);
    assert.equal(out.properties.$ip, '0.0.0.0');
    assert.equal(out.properties.environment, 'production');
  }
});

test('비콘을 막는 브라우저에서도 빠지지 않게 fetch를 먼저 쓰고, keepalive를 모르거나 fetch가 던지면 비콘을 한 번만 쓴다', () => {
  const withKeepAlive = class {
    get keepalive() {
      return false;
    }
  };
  const run = (fetchImpl, Request = withKeepAlive) => {
    const calls = [];
    const { beacons } = runInPage({
      globals: {
        Request,
        fetch: (url, init) => {
          calls.push({ url, init });
          return fetchImpl();
        },
      },
    });
    return { calls, beacons };
  };
  const ok = run(() => Promise.resolve());
  assert.deepEqual([ok.calls.length, ok.beacons.length], [1, 0]);
  assert.equal(ok.calls[0].url, 'https://telemetry.ssamuniverse.com/v1/batch');
  // 사전 요청(OPTIONS)이 없는 단순 요청이어야 하고 쿠키를 싣지 않는다. no-referrer면 Safari가 Origin을 null로 보내 프록시가 거절한다.
  const { method, headers, mode, credentials, keepalive, referrerPolicy } = ok.calls[0].init;
  assert.deepEqual([method, headers['Content-Type'], mode, credentials, keepalive, referrerPolicy], ['POST', 'text/plain', 'no-cors', 'omit', true, 'strict-origin']);
  assert.equal(JSON.parse(ok.calls[0].init.body).batch[0].event, 'site_pageview');
  const old = run(() => Promise.resolve(), class {});
  assert.deepEqual([old.calls.length, old.beacons.length], [0, 1]);
  const thrown = run(() => {
    throw new Error('blocked');
  });
  assert.equal(thrown.beacons.length, 1);
  const rejected = run(() => Promise.reject(new TypeError('Failed to fetch')));
  assert.equal(rejected.beacons.length, 0, '막힌 요청을 다시 보내 두 번 세지 않는다');
});

test('릴리스 목록으로 가는 "macOS용 받기" 단추는 모두 data-dl="mac"을 달아 맥 내려받기로 센다', () => {
  const root = new URL('../site/', import.meta.url);
  let found = 0;
  for (const rel of fs.readdirSync(root, { recursive: true }).map(String).filter(f => f.endsWith('.html'))) {
    const html = fs.readFileSync(new URL(rel.split('\\').join('/'), root), 'utf8');
    for (const [tag] of html.matchAll(/<a\b[^>]*releases\/latest"[^>]*>\s*macOS용 받기/g)) {
      found += 1;
      assert.match(tag, /data-dl="mac"/, rel);
    }
  }
  assert.ok(found >= 19, `단추를 ${found}개만 찾았다`);
});

test('Chrome이 미리 그려 둔 페이지는 실제로 열릴 때만 한 번 센다', () => {
  const { beacons, listeners } = runInPage({ doc: { prerendering: true } });
  assert.equal(beacons.length, 0);
  assert.equal(listeners.click, undefined);
  listeners.prerenderingchange();
  assert.equal(beacons.length, 1);
  assert.equal(beacons[0].body.batch[0].event, 'site_pageview');
  assert.equal(typeof listeners.click, 'function');
});

test('404 페이지는 실제 주소 대신 /404로 보낸다', () => {
  const { beacons } = runInPage({ pathname: '/wp-admin/setup.php', is404: true });
  assert.equal(beacons[0].body.batch[0].properties.path, '/404');
  assert.equal(beacons[0].body.batch[0].properties.referrer_host, 'direct');
});
