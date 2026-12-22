#!/usr/bin/env node
// 안내 사이트(site/)의 검색 등록 파일을 페이지에서 만든다: sitemap.xml(구글·네이버 제출용), feed.xml(네이버 RSS 제출용).
// 각 페이지의 <link rel="canonical">·<title>·description·hreflang을 읽고, 날짜는 그 파일의 마지막 git 커밋 날짜를 쓴다.
//   node scripts/site-seo.mjs              → 두 파일을 다시 쓴다(배포 워크플로가 올리기 직전에 돌린다)
//   node scripts/site-seo.mjs --stamp      → 위에 더해, 안내 페이지 JSON-LD의 dateModified를 마지막 커밋 날짜로 맞춘다(배포 워크플로 전용. 저장소에는 커밋하지 않는다)
//   node scripts/site-seo.mjs --urls       → 사이트맵의 주소만 한 줄씩 출력(IndexNow 알림용)
import { readFileSync, writeFileSync, readdirSync, statSync } from 'node:fs';
import { join, relative, sep } from 'node:path';
import { execFileSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';

const ROOT = fileURLToPath(new URL('..', import.meta.url));
const SITE = join(ROOT, 'site');
const ORIGIN = 'https://shookshok.link';

function walk(dir) {
  return readdirSync(dir).flatMap((name) => {
    const p = join(dir, name);
    if (statSync(p).isDirectory()) return name === 'assets' ? [] : walk(p);
    return name === 'index.html' ? [p] : [];
  });
}

const pick = (html, re) => { const m = html.match(re); return m ? m[1].trim() : ''; };
const unesc = (s) => s.replace(/&amp;/g, '&').replace(/&lt;/g, '<').replace(/&gt;/g, '>').replace(/&quot;/g, '"');
const esc = (s) => s.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;').replace(/"/g, '&quot;');

function gitDate(file, first = false) {
  try {
    const args = first
      ? ['log', '--diff-filter=A', '--follow', '--format=%cI', '--', file]
      : ['log', '-1', '--format=%cI', '--', file];
    const out = execFileSync('git', args, { cwd: ROOT, encoding: 'utf8' }).trim().split('\n').filter(Boolean);
    return first ? out[out.length - 1] : out[0];
  } catch { return ''; }
}

export function collectPages() {
  const today = new Date().toISOString();
  return walk(SITE).map((file) => {
    const html = readFileSync(file, 'utf8');
    if (/<meta\s+name="robots"\s+content="[^"]*noindex/i.test(html)) return null;
    const rel = relative(SITE, file).split(sep).join('/');
    const path = '/' + rel.replace(/index\.html$/, '');
    const loc = pick(html, /<link rel="canonical" href="([^"]+)"/) || ORIGIN + path;
    const alternates = [...html.matchAll(/<link rel="alternate" hreflang="([^"]+)" href="([^"]+)"/g)].map((m) => ({ lang: m[1], href: m[2] }));
    return {
      file, path, loc, html,
      title: unesc(pick(html, /<title>([\s\S]*?)<\/title>/)).replace(/\s*\|\s*슉쇽$/, ''),
      description: unesc(pick(html, /<meta name="description" content="([^"]*)"/)),
      lang: pick(html, /<html lang="([^"]+)"/) || 'ko',
      modified: gitDate(file) || today,
      published: gitDate(file, true) || today,
      alternates,
    };
  }).filter(Boolean).sort((a, b) => (a.path === '/' ? -1 : b.path === '/' ? 1 : a.path.localeCompare(b.path)));
}

export function sitemapXml(pages) {
  const urls = pages.map((p) => {
    const alts = p.alternates.map((a) => `\n    <xhtml:link rel="alternate" hreflang="${esc(a.lang)}" href="${esc(a.href)}"/>`).join('');
    return `  <url>\n    <loc>${esc(p.loc)}</loc>\n    <lastmod>${p.modified.slice(0, 10)}</lastmod>${alts}\n  </url>`;
  }).join('\n');
  return `<?xml version="1.0" encoding="UTF-8"?>\n<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9" xmlns:xhtml="http://www.w3.org/1999/xhtml">\n${urls}\n</urlset>\n`;
}

const VOID = new Set(['img', 'br', 'hr', 'input', 'meta', 'link', 'source', 'wbr']);
const DROP_TAGS = new Set(['script', 'style', 'svg', 'nav', 'button', 'form', 'video', 'canvas', 'template', 'dialog']);
const DROP_CLASS = /(?:^|\s)(?:g-crumbs|g-cta|g-hero__cta|hero__cta|install-help|mac-only)(?:\s|$)/;
const KEEP = new Set(['h1', 'h2', 'h3', 'h4', 'p', 'ul', 'ol', 'li', 'table', 'thead', 'tbody', 'tr', 'th', 'td', 'caption', 'figure', 'figcaption', 'img', 'a', 'strong', 'em', 'b', 'code', 'br']);
const attr = (raw, name) => { const m = raw.match(new RegExp(`(?:^|\\s)${name}="([^"]*)"`)); return m ? m[1] : ''; };

/** 페이지 <main>에서 읽을거리만 남긴 HTML(RSS 본문용). 링크·그림은 절대 주소로 바꾸고, 화면 장식·단추·이동 경로는 뺀다. */
export function articleHtml(html, loc) {
  const main = html.match(/<main\b[^>]*>([\s\S]*?)<\/main>/);
  if (!main) return '';
  const out = [];
  const stack = []; // { tag, close } — close: 닫을 때 내보낼 글자, null이면 이 요소부터 통째로 버리는 중
  let dropped = 0;
  for (const [token, comment, slash, name, raw] of main[1].matchAll(/(<!--[\s\S]*?-->)|<(\/?)([a-zA-Z][\w-]*)((?:"[^"]*"|'[^']*'|[^>"'])*)>|[^<]+/g)) {
    if (comment) continue;
    if (!name) { if (!dropped) out.push(token); continue; }
    const tag = name.toLowerCase();
    if (slash) {
      while (stack.length) {
        const top = stack.pop();
        if (top.close === null) dropped -= 1; else if (!dropped) out.push(top.close);
        if (top.tag === tag) break;
      }
      continue;
    }
    const isVoid = VOID.has(tag) || raw.trimEnd().endsWith('/');
    if (dropped || DROP_TAGS.has(tag) || attr(raw, 'aria-hidden') === 'true' || DROP_CLASS.test(attr(raw, 'class'))) {
      if (!isVoid) { stack.push({ tag, close: null }); dropped += 1; }
      continue;
    }
    if (tag === 'img') {
      if (attr(raw, 'alt')) out.push(`<img src="${new URL(attr(raw, 'src'), loc).href}" alt="${attr(raw, 'alt')}">`);
    } else if (tag === 'summary') {
      out.push('<h3>'); stack.push({ tag, close: '</h3>' }); // 접힌 질문도 소제목으로 편다
    } else if (KEEP.has(tag)) {
      const href = tag === 'a' ? attr(raw, 'href') : '';
      out.push(href ? `<a href="${new URL(href, loc).href}">` : `<${tag}>`);
      if (!isVoid) stack.push({ tag, close: `</${tag}>` });
    } else if (!isVoid) {
      stack.push({ tag, close: /^(?:div|section|article|header|details)$/.test(tag) ? '\n' : '' });
    }
  }
  return out.join('').replace(/[ \t]+/g, ' ').replace(/\s*\n\s*/g, '\n').trim();
}

/** 안내 페이지 JSON-LD의 dateModified를 마지막 커밋 날짜로 맞춘 HTML. */
export function stampModified(html, modified) {
  return html.replace(/("dateModified":")\d{4}-\d{2}-\d{2}(")/g, `$1${modified.slice(0, 10)}$2`);
}

export function feedXml(pages) {
  // 한국어 안내 글만 싣는다(개인정보·지원·서명 정책 같은 공지성 문서는 뺀다).
  // 본문은 요약이 아니라 전체를 싣는다: 네이버 서치어드바이저 RSS 안내의 '본문 전체 공개' 권장.
  const items = pages
    .filter((p) => p.lang === 'ko' && (p.path === '/' || p.path.startsWith('/guides/')))
    .sort((a, b) => b.published.localeCompare(a.published))
    .map((p) => `    <item>\n      <title>${esc(p.title)}</title>\n      <link>${esc(p.loc)}</link>\n      <guid isPermaLink="true">${esc(p.loc)}</guid>\n      <description><![CDATA[${(articleHtml(p.html, p.loc) || esc(p.description)).replaceAll(']]>', ']]&gt;')}]]></description>\n      <pubDate>${new Date(p.published).toUTCString()}</pubDate>\n    </item>`)
    .join('\n');
  const latest = pages.reduce((m, p) => (p.modified > m ? p.modified : m), '');
  return `<?xml version="1.0" encoding="UTF-8"?>\n<rss version="2.0" xmlns:atom="http://www.w3.org/2005/Atom">\n  <channel>\n    <title>슉쇽 Shookshok — 화면 판서·캡처·확대 안내</title>\n    <link>${ORIGIN}/</link>\n    <atom:link href="${ORIGIN}/feed.xml" rel="self" type="application/rss+xml"/>\n    <description>무료 화면 판서·캡처·확대·녹화 프로그램 슉쇽의 사용 안내와 소식.</description>\n    <language>ko</language>\n    <lastBuildDate>${new Date(latest || Date.now()).toUTCString()}</lastBuildDate>\n${items}\n  </channel>\n</rss>\n`;
}

if (process.argv[1] && fileURLToPath(import.meta.url) === process.argv[1]) {
  const pages = collectPages();
  if (process.argv.includes('--urls')) {
    process.stdout.write(pages.map((p) => p.loc).join('\n') + '\n');
  } else {
    writeFileSync(join(SITE, 'sitemap.xml'), sitemapXml(pages));
    writeFileSync(join(SITE, 'feed.xml'), feedXml(pages));
    if (process.argv.includes('--stamp')) {
      for (const p of pages) {
        const next = stampModified(p.html, p.modified);
        if (next !== p.html) writeFileSync(p.file, next);
      }
    }
    console.log(`sitemap.xml·feed.xml: 페이지 ${pages.length}개`);
  }
}
