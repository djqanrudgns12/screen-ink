// 검색 정보 시험: RSS 본문, 사이트 이름, 화면 FAQ와 구조화 데이터의 일치를 실제 페이지로 검증한다.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { existsSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { articleHtml, collectPages, feedXml, sitemapXml, stampModified } from './site-seo.mjs';

const pages = collectPages();
const guides = pages.filter((p) => p.path.startsWith('/guides/'));
const site = (path) => fileURLToPath(new URL(`../site${path}`, import.meta.url));
const nodesOf = (p) => [...p.html.matchAll(/<script type="application\/ld\+json">([\s\S]*?)<\/script>/g)]
  .flatMap((m) => { const d = JSON.parse(m[1]); return d['@graph'] ?? [d]; });
// 단축키 표기(<span>Ctrl</span> <span>1</span> ↔ Ctrl+1)와 띄어쓰기 차이는 같은 글로 본다.
const flat = (s) => s.replace(/<[^>]+>/g, '').replace(/&amp;/g, '&').replace(/&lt;/g, '<').replace(/&gt;/g, '>').replace(/&nbsp;/g, '').replace(/[\s+]/g, '');

test('RSS 본문은 읽을거리만 남기고 주소를 절대 주소로 바꾼다', () => {
  const html = `<main id="main"><ol class="g-crumbs"><li>길</li></ol><h1>제목 <em>강조</em></h1>
    <div aria-hidden="true"><p>장식<br>그림</p><img src="/x.png" alt="장식"></div>
    <img src="/a.webp" alt="화면"><img src="/b.webp" alt="">
    <details><summary>질문</summary><div><p><span class="kc">Ctrl</span> <span class="kc">1</span> <a class="link" href="../b/">링크</a></p></div></details>
    <div class="g-hero__cta"><a href="/">받기</a></div><button>복사</button></main>`;
  const out = articleHtml(html, 'https://shookshok.link/guides/a/');
  assert.match(out, /<h1>제목 <em>강조<\/em><\/h1>/);
  assert.match(out, /<h3>질문<\/h3>\s*<p>Ctrl 1 <a href="https:\/\/shookshok\.link\/guides\/b\/">링크<\/a><\/p>/);
  assert.match(out, /<img src="https:\/\/shookshok\.link\/a\.webp" alt="화면">/);
  for (const gone of ['길', '장식', 'b.webp', '받기', '복사', 'class=']) assert.ok(!out.includes(gone), gone);
});

test('RSS는 안내 본문 전체를 싣고 네이버 한도(10MB)보다 작다', () => {
  const xml = feedXml(pages);
  assert.ok(Buffer.byteLength(xml) < 10 * 1024 * 1024);
  const items = [...xml.matchAll(/<item>([\s\S]*?)<\/item>/g)].map((m) => m[1]);
  assert.equal(items.length, guides.length + 1);
  for (const p of guides) {
    const body = items.find((i) => i.includes(`<link>${p.loc}</link>`)).match(/<!\[CDATA\[([\s\S]*?)\]\]>/)[1];
    for (const m of p.html.match(/<main[\s\S]*<\/main>/)[0].matchAll(/<h[13]\b[^>]*>([\s\S]*?)<\/h[13]>/g)) {
      assert.ok(flat(body).includes(flat(m[1])), `${p.path}: ${flat(m[1])}`);
    }
    assert.doesNotMatch(body, /(?:href|src)="(?!https?:|mailto:)/, p.path);
  }
});

test('화면에 보이는 FAQ와 FAQPage 구조화 데이터가 같다', () => {
  for (const p of pages) {
    const faq = nodesOf(p).find((n) => n['@type'] === 'FAQPage');
    if (!faq) continue;
    const shown = [...p.html.matchAll(/<summary>([\s\S]*?)<\/summary>\s*<div[^>]*>([\s\S]*?)<\/div>\s*<\/details>/g)].map((m) => [flat(m[1]), flat(m[2])]);
    for (const q of faq.mainEntity) {
      const hit = shown.find(([name]) => name === flat(q.name));
      assert.ok(hit, `${p.path}: 화면에 없는 질문 — ${q.name}`);
      assert.equal(hit[1], flat(q.acceptedAnswer.text), `${p.path}: ${q.name}`);
    }
  }
});

test('사이트 이름은 홈 구조화 데이터·og:site_name·안내 페이지가 같다', () => {
  const home = pages.find((p) => p.path === '/');
  const nodes = nodesOf(home);
  const web = nodes.find((n) => n['@type'] === 'WebSite');
  const org = nodes.find((n) => n['@type'] === 'Organization');
  assert.equal(web.name, '슉쇽');
  assert.ok(web.alternateName.includes('Shookshok') && web.alternateName.at(-1) === 'shookshok.link');
  assert.ok(org.name === web.name && org.url === web.url && org.sameAs.length > 0);
  assert.match(home.html.match(/<h1[\s\S]*?<\/h1>/)[0], /슉쇽/);
  for (const p of [home, ...guides]) assert.ok(p.html.includes('<meta property="og:site_name" content="슉쇽">'), p.path);
});

test('안내 페이지마다 제목·설명·대표 그림이 고유하고 그림 파일이 있다', () => {
  for (const key of ['title', 'description']) assert.equal(new Set(pages.map((p) => p[key])).size, pages.length, key);
  const images = guides.map((p) => p.html.match(/<meta property="og:image" content="https:\/\/shookshok\.link([^"]+)"/)[1]);
  assert.equal(new Set(images).size, guides.length);
  for (const i of images) assert.ok(existsSync(site(i)), i);
});

test('수정일은 마지막 커밋 날짜로 맞추고 사이트맵에 모든 쪽이 들어간다', () => {
  assert.equal(stampModified('{"datePublished":"2026-12-05","dateModified":"2026-12-05"}', '2026-12-22T21:00:00+09:00'), '{"datePublished":"2026-12-05","dateModified":"2026-12-22"}');
  const xml = sitemapXml(pages);
  for (const p of pages) assert.ok(xml.includes(`<loc>${p.loc}</loc>`), p.path);
});
