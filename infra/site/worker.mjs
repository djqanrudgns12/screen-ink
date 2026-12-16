// 안내 사이트 Worker:
// 1) www.shookshok.link → 대표 주소(shookshok.link) 301 영구 이동(중복 색인 방지)
// 2) 루트(/)·/en/의 ?lang=ko|en 수동 전환 시 1st-party 기능 쿠키(shookshok_lang) 저장 후 쿼리 정리 302 이동
// 3) 루트(/) 일반 브라우저 첫 방문 시 Accept-Language 최우선 + Cloudflare 국가(request.cf.country) 레퍼런스로 한/영 안내
// 4) 검색엔진 봇·curl·비내비게이션 요청은 자동 리다이렉트 없이 200 그대로 제공
export const CANONICAL_HOST = 'shookshok.link';
export const LANG_COOKIE = 'shookshok_lang';
const VARY_HEADER = 'Cookie, Accept-Language, CF-IPCountry';
const BOT_UA_RE = /bot|crawl|spider|slurp|yeti|daumoa|curl|wget|fetch|headless|lighthouse|pagespeed|preview|facebookexternalhit|kakaotalk|slackbot|discordbot|twitterbot|whatsapp|telegrambot|embedly|pingdom|uptime|monitor|python|go-http-client/i;

/** Cookie 헤더에서 지정 이름의 값을 읽는다. */
export function readCookie(cookieHeader, name) {
  if (typeof cookieHeader !== 'string' || !cookieHeader) return null;
  const parts = cookieHeader.split(';');
  for (const part of parts) {
    const idx = part.indexOf('=');
    if (idx === -1) continue;
    const key = part.slice(0, idx).trim();
    if (key === name) {
      const val = part.slice(idx + 1).trim();
      return val || null;
    }
  }
  return null;
}

/** RFC 9110 Accept-Language 헤더를 q 가중치 순으로 파싱한다. */
export function parseAcceptLanguage(header) {
  if (typeof header !== 'string' || !header.trim()) {
    return { primary: null, isPrimaryKo: false, hasKo: false };
  }
  const items = [];
  for (const raw of header.split(',')) {
    const segs = raw.trim().split(';');
    const tag = (segs[0] || '').trim().toLowerCase();
    if (!tag || tag === '*') continue;
    let q = 1;
    for (let i = 1; i < segs.length; i++) {
      const m = /^q\s*=\s*([0-9.]+)$/i.exec(segs[i].trim());
      if (m) {
        const parsed = Number(m[1]);
        q = Number.isFinite(parsed) ? Math.min(1, Math.max(0, parsed)) : 0;
      }
    }
    if (q > 0) items.push({ tag, q });
  }
  items.sort((a, b) => b.q - a.q);
  const primary = items[0] ? items[0].tag : null;
  const isKo = (t) => t === 'ko' || t.startsWith('ko-');
  return {
    primary,
    isPrimaryKo: !!primary && isKo(primary),
    hasKo: items.some((item) => isKo(item.tag)),
  };
}

/** Cloudflare CF-IPCountry 정규화 (미제공·익명 코드 XX/T1은 null). */
export function normalizeCountry(cfCountry) {
  if (typeof cfCountry !== 'string') return null;
  const code = cfCountry.trim().toUpperCase();
  if (!/^[A-Z]{2}$/.test(code) || code === 'XX' || code === 'T1') return null;
  return code;
}

/**
 * 수동 쿠키가 없는 일반 브라우저 첫 방문 시 Accept-Language 최우선 + IP 국가 레퍼런스 복합 판정.
 * @returns {{ locale: 'ko' | 'en', reason: string }}
 */
export function decideLandingLocale(acceptLanguage, cfCountry) {
  const lang = parseAcceptLanguage(acceptLanguage);
  const country = normalizeCountry(cfCountry);

  if (lang.isPrimaryKo) {
    if (country === 'KR') return { locale: 'ko', reason: 'lang-ko-geo-kr' };
    if (country) return { locale: 'ko', reason: 'lang-ko-overseas' };
    return { locale: 'ko', reason: 'lang-ko-unknown-geo' };
  }
  if (country === 'KR') {
    if (lang.hasKo) return { locale: 'ko', reason: 'geo-kr-has-ko' };
    if (lang.primary) return { locale: 'ko', reason: 'geo-kr-ref' };
    return { locale: 'ko', reason: 'geo-kr-no-lang' };
  }
  if (country !== null) {
    return lang.primary
      ? { locale: 'en', reason: 'lang-non-ko-geo-overseas' }
      : { locale: 'en', reason: 'geo-overseas-no-lang' };
  }
  return lang.primary
    ? { locale: 'en', reason: 'lang-non-ko-unknown-geo' }
    : { locale: 'ko', reason: 'default-ko' };
}

/** 봇·curl·비내비게이션 요청은 자동 분기에서 제외한다. */
export function isBotOrNonNavigate(headers) {
  const ua = headers.get('user-agent') || '';
  if (BOT_UA_RE.test(ua)) return 'bypass-bot';
  const sfm = headers.get('sec-fetch-mode');
  if (sfm && sfm.toLowerCase() !== 'navigate') return 'bypass-non-nav';
  const accept = headers.get('accept');
  if (accept && !/\btext\/html\b|\*\/\*/i.test(accept)) return 'bypass-non-html';
  return null;
}

function redirectResponse(location, reason, extraHeaders = {}) {
  const headers = new Headers({
    Location: location,
    'Cache-Control': 'private, no-store',
    Vary: VARY_HEADER,
    'X-Shookshok-Lang-Reason': reason,
    ...extraHeaders,
  });
  return new Response(null, { status: 302, headers });
}

function withRootHeaders(assetResponse, reason, noStore) {
  const out = new Response(assetResponse.body, assetResponse);
  out.headers.set('Vary', VARY_HEADER);
  out.headers.set('X-Shookshok-Lang-Reason', reason);
  if (noStore) out.headers.set('Cache-Control', 'private, no-store');
  return out;
}

export default {
  async fetch(request, env) {
    const url = new URL(request.url);
    if (url.hostname === `www.${CANONICAL_HOST}`) {
      url.hostname = CANONICAL_HOST;
      url.protocol = 'https:';
      return Response.redirect(url.toString(), 301);
    }

    const isGet = request.method === 'GET' || request.method === 'HEAD';
    if (isGet && (url.pathname === '/' || url.pathname === '/en/')) {
      const langParam = (url.searchParams.get('lang') || '').toLowerCase();
      if (langParam === 'ko' || langParam === 'en') {
        const dest = new URL(url.toString());
        dest.pathname = langParam === 'en' ? '/en/' : '/';
        dest.searchParams.delete('lang');
        const secure = url.protocol === 'https:' ? '; Secure' : '';
        return redirectResponse(dest.toString(), 'query-switch', {
          'Set-Cookie': `${LANG_COOKIE}=${langParam}; Path=/; Max-Age=31536000; SameSite=Lax${secure}`,
        });
      }
    }

    if (!isGet || url.pathname !== '/') {
      return env.ASSETS.fetch(request);
    }

    const bypass = isBotOrNonNavigate(request.headers);
    if (bypass) {
      return withRootHeaders(await env.ASSETS.fetch(request), bypass, false);
    }

    const saved = (readCookie(request.headers.get('cookie'), LANG_COOKIE) || '').toLowerCase();
    if (saved === 'en') {
      const dest = new URL(url.toString());
      dest.pathname = '/en/';
      return redirectResponse(dest.toString(), 'cookie-en');
    }
    if (saved === 'ko') {
      return withRootHeaders(await env.ASSETS.fetch(request), 'cookie-ko', true);
    }

    const cfCountry = request.cf && request.cf.country;
    const decision = decideLandingLocale(request.headers.get('accept-language'), cfCountry);
    if (decision.locale === 'en') {
      const dest = new URL(url.toString());
      dest.pathname = '/en/';
      return redirectResponse(dest.toString(), decision.reason);
    }
    return withRootHeaders(await env.ASSETS.fetch(request), decision.reason, true);
  },
};
