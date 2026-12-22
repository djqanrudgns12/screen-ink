import assert from 'node:assert/strict';
import fs from 'node:fs';
import { test } from 'node:test';
import vm from 'node:vm';

const source = fs.readFileSync(new URL('../site/assets/release-links.js', import.meta.url), 'utf8');

function loadModule() {
  const context = vm.createContext({ setTimeout, clearTimeout, AbortController, Promise, JSON, Date, Math, Number, String, Array, Object });
  vm.runInContext(source, context);
  return context.ShookshokReleaseLinks;
}

const DL = 'https://github.com/djqanrudgns12/screen-ink/releases/download';
const asset = (tag, name, size = 1024 * 1024 * 28) => ({ name, size, browser_download_url: `${DL}/${tag}/${name}` });
const full = (v, extra = {}) => ({
  tag_name: `v${v}`,
  published_at: `2026-12-0${v.endsWith('9') ? 4 : 3}T09:00:00Z`,
  draft: false,
  prerelease: false,
  assets: [
    asset(`v${v}`, `Shookshok_${v}_x64-setup.exe`),
    asset(`v${v}`, `Shookshok_${v}_x64-portable.zip`),
    asset(`v${v}`, `Shookshok_${v}_aarch64.dmg`, 1024 * 1024 * 14),
    asset(`v${v}`, `Shookshok_${v}_aarch64.app.zip`),
    asset(`v${v}`, 'latest-win-exe.json', 900),
  ],
  ...extra,
});

test('채널마다 그 파일이 든 가장 높은 판을 고른다(Windows 전용 판이 최신이어도 맥은 맞는 판)', () => {
  const RL = loadModule();
  const windowsOnly = { tag_name: 'v1.8.10', published_at: '2026-12-05T00:00:00Z', draft: false, prerelease: false, assets: [asset('v1.8.10', 'Shookshok_1.8.10_x64-setup.exe'), asset('v1.8.10', 'Shookshok_1.8.10_x64-portable.zip')] };
  const picks = RL.pickLatest([windowsOnly, full('1.8.9'), full('1.8.7')]);
  assert.equal(picks.exe.version, '1.8.10', '1.8.10 > 1.8.9(자리별 숫자 비교)');
  assert.equal(picks.zip.version, '1.8.10');
  assert.equal(picks.mac.version, '1.8.9', '맥 파일이 없는 최신 판은 건너뛴다');
  assert.equal(picks.mac.url, `${DL}/v1.8.9/Shookshok_1.8.9_aarch64.dmg`);
  assert.equal(RL.newest(picks).version, '1.8.10');
});

test('초안·시험판·다른 저장소 링크·이름이 다른 파일은 고르지 않는다', () => {
  const RL = loadModule();
  const draft = full('1.9.0', { draft: true });
  const pre = full('1.9.1', { prerelease: true });
  const foreign = { ...full('1.9.2'), assets: [{ name: 'Shookshok_1.9.2_x64-setup.exe', size: 1, browser_download_url: 'https://example.com/Shookshok_1.9.2_x64-setup.exe' }] };
  const picks = RL.pickLatest([draft, pre, foreign, full('1.8.9')]);
  assert.equal(picks.exe.version, '1.8.9');
  assert.equal(picks.mac.version, '1.8.9');
  assert.equal(Object.keys(RL.pickLatest([{ tag_name: 'v1', assets: [asset('v1', 'Shookshok_1.0.0_aarch64.app.zip')] }])).length, 0, 'app.zip은 DMG가 아니다');
  assert.equal(Object.keys(RL.pickLatest(null)).length, 0);
});

test('판 비교와 크기 표기', () => {
  const RL = loadModule();
  assert.equal(RL.compareVersions('1.8.10', '1.8.9'), 1);
  assert.equal(RL.compareVersions('1.9.0', '1.10.0'), -1);
  assert.equal(RL.compareVersions('2.0.0', '2.0.0'), 0);
  assert.equal(RL.formatSize(1024 * 1024 * 14.2), '14 MB');
  assert.equal(RL.formatSize(1024 * 1024 * 2.34), '2.3 MB');
  assert.equal(RL.formatSize(0), '');
});

function memoryStorage(initial = {}) {
  const map = new Map(Object.entries(initial));
  return { getItem: (k) => (map.has(k) ? map.get(k) : null), setItem: (k, v) => map.set(k, String(v)), map };
}
const okFetch = (list, calls) => async (url) => { calls.push(url); return { ok: true, json: async () => list }; };

test('30분 안 저장값은 API를 부르지 않고, 지나면 다시 받아 저장한다', async () => {
  const RL = loadModule();
  const calls = [];
  const storage = memoryStorage();
  const first = await RL.load({ fetch: okFetch([full('1.8.9')], calls), storage, now: 1_000_000 });
  assert.equal(first.source, 'api');
  assert.equal(calls.length, 1);
  assert.ok(calls[0].startsWith('https://api.github.com/repos/djqanrudgns12/screen-ink/releases'));
  const cached = await RL.load({ fetch: okFetch([], calls), storage, now: 1_000_000 + 29 * 60 * 1000 });
  assert.equal(cached.source, 'cache');
  assert.equal(calls.length, 1, '저장값이 신선하면 요청하지 않는다');
  const refreshed = await RL.load({ fetch: okFetch([full('1.8.10')], calls), storage, now: 1_000_000 + 31 * 60 * 1000 });
  assert.equal(refreshed.source, 'api');
  assert.equal(refreshed.picks.exe.version, '1.8.10');
});

test('API가 막히면(한도·시간 초과) 30일 안 저장값, 없으면 빈 값(HTML 링크 그대로)', async () => {
  const RL = loadModule();
  const storage = memoryStorage();
  await RL.load({ fetch: okFetch([full('1.8.9')], []), storage, now: 0 });
  const limited = async () => ({ ok: false, status: 403, json: async () => ({}) });
  const stale = await RL.load({ fetch: limited, storage, now: 2 * 24 * 60 * 60 * 1000 });
  assert.equal(stale.source, 'stale');
  assert.equal(stale.picks.mac.version, '1.8.9');
  const expired = await RL.load({ fetch: limited, storage, now: 31 * 24 * 60 * 60 * 1000 });
  assert.equal(expired.source, 'none');
  const hanging = () => new Promise((resolve, reject) => setTimeout(() => reject(new Error('aborted')), 50));
  const none = await RL.load({ fetch: hanging, storage: memoryStorage(), now: 0, timeoutMs: 10 });
  assert.equal(none.source, 'none');
  assert.equal(Object.keys(none.picks).length, 0);
  const neverSettles = () => new Promise(() => {});
  const capped = await RL.load({ fetch: neverSettles, storage, now: 2 * 24 * 60 * 60 * 1000, timeoutMs: 20 });
  assert.equal(capped.source, 'stale', '중단 신호를 무시하는 요청도 제한 시간 안에 끝난다');
});

test('변조된 저장값(다른 주소)은 쓰지 않는다', async () => {
  const RL = loadModule();
  const bad = JSON.stringify({ at: 0, picks: { exe: { version: '9.9.9', url: 'https://evil.example/x.exe' } } });
  const storage = memoryStorage({ [RL.STORAGE_KEY]: bad });
  const calls = [];
  const res = await RL.load({ fetch: okFetch([full('1.8.9')], calls), storage, now: 1 });
  assert.equal(res.source, 'api');
  assert.equal(calls.length, 1);
  assert.equal(res.picks.exe.version, '1.8.9');
});

test('휴대폰·태블릿만 큰 내려받기 단추를 감춘다(데스크톱·Windows 태블릿은 그대로)', () => {
  const html = fs.readFileSync(new URL('../site/index.html', import.meta.url), 'utf8');
  const inline = html.match(/<script>(document\.documentElement\.classList\.add\('js'\);[\s\S]*?)<\/script>/);
  assert.ok(inline && inline[1].includes("classList.add('handheld')"), '머리말 판별 스크립트');
  const handheld = (userAgent, maxTouchPoints = 0, userAgentData) => {
    const added = [];
    const context = vm.createContext({
      navigator: { userAgent, maxTouchPoints, userAgentData },
      document: { documentElement: { classList: { add: (c) => added.push(c) } } },
    });
    vm.runInContext(inline[1], context);
    return added.includes('handheld');
  };
  const IPHONE = 'Mozilla/5.0 (iPhone; CPU iPhone OS 18_1 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/18.1 Mobile/15E148 Safari/604.1';
  const IPAD = 'Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/18.1 Safari/605.1.15';
  const ANDROID_TAB = 'Mozilla/5.0 (Linux; Android 14; SM-X710) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36';
  const WIN = 'Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36';
  assert.equal(handheld(IPHONE, 5), true);
  assert.equal(handheld(IPAD, 5), true, '데스크톱 표시로 들어오는 iPad');
  assert.equal(handheld(ANDROID_TAB, 10), true);
  assert.equal(handheld('x', 0, { mobile: true }), true);
  assert.equal(handheld(IPAD, 0), false, 'Mac(터치 없음)');
  assert.equal(handheld(WIN, 0), false);
  assert.equal(handheld(WIN, 10, { mobile: false }), false, '터치 Windows 노트북·태블릿');
  assert.match(html, /<div class="handheld-note">[\s\S]*?data-share-link/);
});

test('설치 도움말은 접힌 인라인 안내를 열고 설치하기에서만 EXE를 받는다', () => {
  const html = fs.readFileSync(new URL('../site/index.html', import.meta.url), 'utf8');
  const help = html.match(/<details\b([^>]*class="install-help"[^>]*)>([\s\S]*?)<\/details>/);
  assert.ok(help, '히어로에 브라우저 기본 펼침 안내가 있다');
  assert.doesNotMatch(help[1], /\bopen(?:\s|=|$)/, '처음에는 접혀 있다');
  const summary = help[2].match(/<summary\b[^>]*>([\s\S]*?)<\/summary>/);
  assert.ok(summary);
  assert.equal(summary[1].replace(/<[^>]+>/g, '').trim(), '설치가 안 되시나요?');
  assert.doesNotMatch(summary[1], /<a\b|data-dl=/, '도움말을 여는 동작은 다운로드하지 않는다');
  const installer = help[2].match(/<a\b([^>]*data-dl="exe"[^>]*)>([\s\S]*?)<\/a>/);
  assert.ok(installer, '펼친 안내 안에 EXE 설치 단추가 있다');
  assert.equal(installer[2].replace(/<[^>]+>/g, '').trim(), '설치하기');
  const exeLinks = [...html.matchAll(/<a\b([^>]*\bdata-dl="exe"[^>]*)>/g)]
    .map((m) => (m[1].match(/\bhref="([^"]*)"/) || [])[1]);
  assert.equal(exeLinks.length, 2, '안내 설치 단추와 기존 하단 EXE 링크');
  assert.ok(exeLinks.every((href) => href && href === exeLinks[0]), '같은 최신 채널과 기본 주소를 쓴다');
});

test('영문 랜딩도 동일한 키노트 계약(handheld·인라인 설치 안내·EXE 링크 2개)을 지킨다', () => {
  const html = fs.readFileSync(new URL('../site/en/index.html', import.meta.url), 'utf8');
  assert.match(html, /classList\.add\('handheld'\)/, '영문 페이지에도 handheld 판별 스크립트가 있다');
  const help = html.match(/<details\b([^>]*class="install-help"[^>]*)>([\s\S]*?)<\/details>/);
  assert.ok(help, '영문 히어로에 접힌 설치 안내가 있다');
  assert.doesNotMatch(help[1], /\bopen(?:\s|=|$)/);
  const summary = help[2].match(/<summary\b[^>]*>([\s\S]*?)<\/summary>/);
  assert.equal(summary[1].replace(/<[^>]+>/g, '').trim(), 'Having trouble installing?');
  const installer = help[2].match(/<a\b([^>]*data-dl="exe"[^>]*)>([\s\S]*?)<\/a>/);
  assert.ok(installer);
  assert.equal(installer[2].replace(/<[^>]+>/g, '').trim(), 'Install .exe');
  const exeLinks = [...html.matchAll(/<a\b([^>]*\bdata-dl="exe"[^>]*)>/g)]
    .map((m) => (m[1].match(/\bhref="([^"]*)"/) || [])[1]);
  assert.equal(exeLinks.length, 2);
  assert.ok(exeLinks.every((href) => href && href === exeLinks[0]));
});

test('한/영 랜딩 모두 브랜드 락업·언어 스위처·소통 창구·JSON-LD FAQ 일치를 갖는다', () => {
  // 한국어 홈에만 이름 표기 안내(검색 사이트가 '슉쇽'을 다른 말로 고치는 문제)가 한 문항 더 있다.
  for (const [rel, faqCount] of [['../site/index.html', 9], ['../site/en/index.html', 8]]) {
    const html = fs.readFileSync(new URL(rel, import.meta.url), 'utf8');
    assert.match(html, /class="lang-seg"[\s\S]*href="\/\?lang=ko"[\s\S]*href="\/en\/\?lang=en"/, `${rel}: 상단 KO/EN 스위처`);
    assert.match(html, /mailto:sccoding12@gmail\.com/, `${rel}: 공동 문의 이메일 링크`);
    assert.match(html, /data-copy-email="sccoding12@gmail\.com"/, `${rel}: 공동 이메일 복사 버튼`);
    assert.match(html, /https:\/\/www\.youtube\.com\/channel\/UCjv6N0MMoHqUd_5Ze8AE_9w/, `${rel}: 찰떡쌤 YouTube`);
    assert.match(html, /https:\/\/www\.instagram\.com\/chaltteokteacher\//, `${rel}: 찰떡쌤 Instagram`);
    assert.match(html, /https:\/\/open\.kakao\.com\/o\/glkl2vZi/, `${rel}: 스파크쌤 공식 오픈채팅`);
    assert.match(html, /https:\/\/www\.youtube\.com\/@%EC%8A%A4%ED%8C%8C%ED%81%AC%EC%8C%A4-i6r/, `${rel}: 스파크쌤 YouTube`);

    const ldRaw = html.match(/<script type="application\/ld\+json">([\s\S]*?)<\/script>/);
    assert.ok(ldRaw, `${rel}: JSON-LD 존재`);
    const ld = JSON.parse(ldRaw[1]);
    const faqNode = ld['@graph'].find((n) => n['@type'] === 'FAQPage');
    assert.ok(faqNode && faqNode.mainEntity.length === faqCount, `${rel}: FAQPage ${faqCount}문항`);
    const faqBlock = html.match(/<div class="faq__list">[\s\S]*?<\/div>\s*<\/div>\s*<\/section>/);
    assert.ok(faqBlock, `${rel}: FAQ 목록 영역`);
    const domSummaries = [...faqBlock[0].matchAll(/<summary>([\s\S]*?)<\/summary>/g)]
      .map((m) => m[1].replace(/&amp;/g, '&').trim());
    assert.deepEqual(domSummaries, faqNode.mainEntity.map((q) => q.name), `${rel}: DOM FAQ 질문과 JSON-LD 100% 일치`);
  }
});
