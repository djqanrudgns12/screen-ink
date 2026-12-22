// 안내 사이트 방문 통계(익명): 페이지 조회와 내려받기 단추 누름만 슉쇽 통계 프록시(telemetry.ssamuniverse.com)로 보낸다.
// - 쿠키·localStorage를 쓰지 않는다. 방문 구분은 탭을 닫으면 사라지는 sessionStorage 임시 ID 하나뿐이다.
// - 주소의 쿼리·해시, 입력값, 화면 내용은 보내지 않는다. 유입 출처는 호스트 이름만, 캠페인은 utm_* 세 값만 보낸다.
// - 자동화 브라우저·검색 로봇, 추적 거부(DNT)·GPC 신호를 켠 브라우저는 아무것도 보내지 않는다.
// - 프록시는 IP를 0.0.0.0으로 지우고 위치 추정·사용자 프로필을 끈 채 PostHog에 넘긴다(infra/telemetry-worker).
(function (root) {
  'use strict';

  var ENDPOINT = 'https://telemetry.ssamuniverse.com/v1/batch';
  var SITE_HOSTS = ['shookshok.link', 'www.shookshok.link'];
  var VISIT_KEY = 'shookshok-site-visit';
  var VISIT_RE = /^site-[A-Za-z0-9]{20}$/;
  var ALNUM = 'ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789';
  var BOT_RE = /bot|crawl|spider|slurp|headless|lighthouse|pagespeed|preview|facebookexternalhit|embedly|yeti|daumoa|pingdom|uptime|monitor|phantom|puppeteer|playwright|selenium/i;
  // 워커(SITE_VALUE_RE)와 같은 허용 문자. 옛 브라우저가 \p{…}를 몰라도 스크립트 전체가 멈추지 않게 실행 중에 만든다.
  var VALUE_RE = (function () {
    try { return new RegExp('^[\\p{L}\\p{N}/_.:+-]{1,64}$', 'u'); } catch (e) { return /^[A-Za-z0-9/_.:+-]{1,64}$/; }
  })();
  var KNOWN_SECTIONS = { download: 'download', faq: 'faq', privacy: 'privacy', guides: 'guides', top: 'hero' };

  function clean(value) {
    if (typeof value !== 'string') return null;
    var v = value.trim();
    return v && VALUE_RE.test(v) ? v : null;
  }

  // 페이지 주소 → 집계용 경로. 없는 주소는 모두 '/404'로 묶어 아무 주소나 쌓이지 않게 한다.
  function normalizePath(pathname, is404) {
    if (is404) return '/404';
    var p = typeof pathname === 'string' && pathname.charAt(0) === '/' ? pathname : '/';
    p = p.replace(/\/index\.html$/, '/').replace(/\/{2,}/g, '/');
    var last = p.slice(p.lastIndexOf('/') + 1);
    if (last && last.indexOf('.') === -1) p += '/';
    return clean(p) || 'other';
  }

  // 들어온 곳: 없으면 'direct', 이 사이트 안이면 'internal', 그 밖에는 호스트 이름만.
  function referrerHost(referrer, ownHost) {
    if (!referrer) return 'direct';
    var host;
    try { host = new URL(referrer).hostname.toLowerCase(); } catch (e) { return 'direct'; }
    if (!host) return 'direct';
    if (host === ownHost || SITE_HOSTS.indexOf(host) !== -1) return 'internal';
    return clean(host) || 'other';
  }

  function utmValue(raw) {
    if (typeof raw !== 'string') return null;
    var v = raw.trim().toLowerCase().replace(/\s+/g, '-');
    try { v = v.replace(new RegExp('[^\\p{L}\\p{N}/_.:+-]', 'gu'), ''); } catch (e) { v = v.replace(/[^a-z0-9/_.:+-]/g, ''); }
    // 캠페인 이름은 앞 64자만 써도 구분되므로 자른다(경로·호스트는 자르지 않고 other로 묶는다).
    return clean(Array.from(v).slice(0, 64).join(''));
  }

  function utmParams(search) {
    var out = {};
    var params;
    try { params = new URLSearchParams(search || ''); } catch (e) { return out; }
    ['utm_source', 'utm_medium', 'utm_campaign'].forEach(function (k) {
      var v = utmValue(params.get(k));
      if (v) out[k] = v;
    });
    return out;
  }

  function deviceType(ua, maxTouchPoints) {
    ua = ua || '';
    if (/iPad|Tablet|PlayBook|Silk/i.test(ua) || (/Macintosh/.test(ua) && maxTouchPoints > 1) || (/Android/i.test(ua) && !/Mobile/i.test(ua))) return 'tablet';
    if (/Mobi|iPhone|iPod|Android|Windows Phone/i.test(ua)) return 'mobile';
    return ua ? 'desktop' : 'unknown';
  }

  // 보내지 말아야 할 때 true: 자동화·로봇, 추적 거부(DNT), GPC.
  function shouldSkip(nav, win) {
    nav = nav || {};
    win = win || {};
    if (nav.webdriver === true) return true;
    if (BOT_RE.test(nav.userAgent || '')) return true;
    if (nav.doNotTrack === '1' || nav.doNotTrack === 'yes' || win.doNotTrack === '1' || nav.msDoNotTrack === '1') return true;
    if (nav.globalPrivacyControl === true) return true;
    return false;
  }

  // 내려받기 링크면 종류를, 아니면 null. release-links.js가 주소를 실제 파일로 바꿔도 data-dl로 가린다.
  function classifyDownload(href, dl) {
    var url;
    try { url = new URL(href || ''); } catch (e) { return null; }
    var host = url.hostname.toLowerCase();
    var path = url.pathname.toLowerCase();
    if (host === 'apps.microsoft.com') return 'win-store';
    if (dl === 'exe') return 'win-nsis';
    if (dl === 'zip') return 'win-portable';
    if (dl === 'mac') return 'mac-app';
    if (host !== 'github.com' || path.indexOf('/djqanrudgns12/screen-ink/releases') !== 0) return null;
    if (/\.dmg$|\.app\.zip$/.test(path)) return 'mac-app';
    if (/\.exe$/.test(path)) return 'win-nsis';
    if (/\.zip$/.test(path)) return 'win-portable';
    return 'releases';
  }

  // 단추가 놓인 곳: 상단 메뉴·바닥글·알려진 구역 이름, 그 밖의 본문은 'body'.
  function placementOf(el) {
    if (!el || typeof el.closest !== 'function') return 'other';
    if (el.closest('[data-nav], .nav, .g-nav')) return 'nav';
    if (el.closest('footer')) return 'footer';
    var section = el.closest('section[id]');
    if (section && KNOWN_SECTIONS[section.id]) return KNOWN_SECTIONS[section.id];
    if (el.closest('main')) return 'body';
    return 'other';
  }

  function randomId(cryptoObj) {
    var s = 'site-';
    var bytes = null;
    try {
      if (cryptoObj && cryptoObj.getRandomValues) bytes = cryptoObj.getRandomValues(new Uint8Array(20));
    } catch (e) { bytes = null; }
    for (var i = 0; i < 20; i++) {
      var n = bytes ? bytes[i] : Math.floor(Math.random() * 256);
      s += ALNUM.charAt(n % ALNUM.length);
    }
    return s;
  }

  function visitId(storage, cryptoObj) {
    try {
      var saved = storage && storage.getItem(VISIT_KEY);
      if (saved && VISIT_RE.test(saved)) return saved;
    } catch (e) { /* 저장소를 막아 둔 브라우저: 이 페이지에서만 쓰는 ID */ }
    var id = randomId(cryptoObj);
    try { if (storage) storage.setItem(VISIT_KEY, id); } catch (e) { /* 저장 안 돼도 그만 */ }
    return id;
  }

  function payload(event, distinctId, props) {
    return JSON.stringify({ batch: [{ event: event, distinct_id: distinctId, properties: props }] });
  }

  root.ShookshokSiteStats = {
    ENDPOINT: ENDPOINT,
    normalizePath: normalizePath,
    referrerHost: referrerHost,
    utmParams: utmParams,
    deviceType: deviceType,
    shouldSkip: shouldSkip,
    classifyDownload: classifyDownload,
    placementOf: placementOf,
    visitId: visitId,
    payload: payload,
  };

  // 여기부터는 실제 사이트에서만 돈다(시험 환경·로컬 미리보기·다른 주소에서는 보내지 않음).
  var doc = root.document;
  var loc = root.location;
  var nav = root.navigator;
  if (!doc || !loc || !nav || SITE_HOSTS.indexOf(loc.hostname) === -1) return;
  if (shouldSkip(nav, root)) return;

  // 주소창에 입력하는 동안 Chrome이 미리 그려 둔 페이지는 아직 방문이 아니다(열리지 않고 버려질 수 있다). 실제로 열릴 때 시작한다.
  if (doc.prerendering) doc.addEventListener('prerenderingchange', start, { once: true });
  else start();

  function start() {
    var storage = null;
    try { storage = root.sessionStorage; } catch (e) { storage = null; }
    var distinctId = visitId(storage, root.crypto);
    var device = deviceType(nav.userAgent, nav.maxTouchPoints || 0);
    var is404 = !!doc.querySelector('script[data-page="404"]');
    var path = normalizePath(loc.pathname, is404);

    // fetch의 keepalive를 아는 브라우저인지. 모르면 페이지를 떠날 때 요청이 끊길 수 있어 sendBeacon을 쓴다.
    var canKeepAlive = typeof root.fetch === 'function' && !!root.Request && 'keepalive' in root.Request.prototype;

    function send(event, props) {
      var body = payload(event, distinctId, props);
      // sendBeacon을 먼저 쓰지 않는다: 비콘(ping) 요청을 통째로 막는 브라우저가 있고, 막혀도 true를 돌려줘 예비 경로가 돌지 않는다.
      // referrerPolicy를 'no-referrer'로 두면 Safari가 Origin을 null로 보내 통계 프록시가 415로 거절한다. strict-origin은 사이트 주소만 보낸다.
      if (canKeepAlive) {
        try {
          root.fetch(ENDPOINT, { method: 'POST', body: body, headers: { 'Content-Type': 'text/plain' }, mode: 'no-cors', credentials: 'omit', keepalive: true, referrerPolicy: 'strict-origin' }).catch(function () {});
          return;
        } catch (e) { /* 아래 sendBeacon으로 */ }
      }
      try {
        if (nav.sendBeacon) nav.sendBeacon(ENDPOINT, body);
      } catch (e) { /* 통계는 실패해도 사이트에 영향 없음 */ }
    }

    var view = { path: path, referrer_host: referrerHost(doc.referrer, loc.hostname), device: device };
    var utm = utmParams(loc.search);
    Object.keys(utm).forEach(function (k) { view[k] = utm[k]; });
    send('site_pageview', view);

    function onClick(event) {
      if (event.type === 'auxclick' && event.button !== 1) return;
      var a = event.target && event.target.closest ? event.target.closest('a[href]') : null;
      if (!a) return;
      var target = classifyDownload(a.href, a.getAttribute('data-dl'));
      if (!target) return;
      send('site_download_click', { path: path, target: target, placement: placementOf(a), device: device });
    }
    doc.addEventListener('click', onClick, true);
    doc.addEventListener('auxclick', onClick, true);
  }
})(typeof window !== 'undefined' ? window : globalThis);
