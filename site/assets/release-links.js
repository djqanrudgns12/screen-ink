/* 슉쇽(ShookShok) 랜딩 — 최신 릴리스 내려받기 링크를 채널(Windows 설치본·휴대용·macOS)마다 고른다.
 * 브라우저에서는 `window.ShookshokReleaseLinks`, node 시험(scripts/site-release-links.test.mjs)에서는 같은 파일을 읽는다.
 *
 * - 채널마다 "그 파일이 실제로 들어 있는 가장 높은 판"을 고른다(Windows 전용·Store 전용 판이 최신이어도 맞는 파일을 가리킨다).
 * - 초안·시험판은 뺀다. 링크는 이 저장소의 릴리스 내려받기 주소만 받는다.
 * - GitHub API(로그인 없음, IP당 시간당 60회)를 아끼려고 결과를 브라우저에 30분 두고, API가 막히면(학교처럼 한 IP를 여럿이 쓸 때)
 *   마지막으로 성공한 값을 30일까지 쓴다. 저장하는 것은 공개된 릴리스 정보뿐이다(쿠키·개인정보 없음).
 * - 4초 안에 답이 없으면 HTML에 적힌 링크(릴리스 페이지)를 그대로 둔다. */
(function (root) {
  'use strict';

  var REPO = 'djqanrudgns12/screen-ink';
  var API_URL = 'https://api.github.com/repos/' + REPO + '/releases?per_page=20';
  var DOWNLOAD_PREFIX = 'https://github.com/' + REPO + '/releases/download/';
  var STORAGE_KEY = 'shookshok-release-links-v2';
  var FRESH_MS = 30 * 60 * 1000;
  var STALE_MS = 30 * 24 * 60 * 60 * 1000;
  var TIMEOUT_MS = 4000;

  /** 채널 → 자산 이름 규칙(판 번호를 첫 묶음으로). */
  var CHANNELS = {
    exe: /^Shookshok_(\d+\.\d+\.\d+)_x64-setup\.exe$/,
    zip: /^Shookshok_(\d+\.\d+\.\d+)_x64-portable\.zip$/,
    mac: /^Shookshok_(\d+\.\d+\.\d+)_aarch64\.dmg$/,
  };

  /** `1.8.10` > `1.8.9`처럼 자리별 숫자로 비교한다. */
  function compareVersions(a, b) {
    var pa = String(a).split('.').map(Number);
    var pb = String(b).split('.').map(Number);
    for (var i = 0; i < Math.max(pa.length, pb.length); i++) {
      var d = (pa[i] || 0) - (pb[i] || 0);
      if (d) return d > 0 ? 1 : -1;
    }
    return 0;
  }

  function isOurDownload(url) {
    return typeof url === 'string' && url.indexOf(DOWNLOAD_PREFIX) === 0;
  }

  /** GitHub 릴리스 목록 → { exe|zip|mac: { version, tag, url, size, date } }. */
  function pickLatest(releases) {
    var out = {};
    (Array.isArray(releases) ? releases : []).forEach(function (rel) {
      if (!rel || rel.draft || rel.prerelease) return;
      (rel.assets || []).forEach(function (asset) {
        Object.keys(CHANNELS).forEach(function (ch) {
          var m = CHANNELS[ch].exec((asset && asset.name) || '');
          if (!m || !isOurDownload(asset.browser_download_url)) return;
          var cur = out[ch];
          if (!cur || compareVersions(m[1], cur.version) > 0) {
            out[ch] = { version: m[1], tag: rel.tag_name, url: asset.browser_download_url, size: asset.size || 0, date: rel.published_at || '' };
          }
        });
      });
    });
    return out;
  }

  /** 저장해 둔 값이 이 형식인지(다른 판의 저장값·변조 방어). */
  function validPicks(picks) {
    if (!picks || typeof picks !== 'object') return false;
    var keys = Object.keys(picks);
    return keys.length > 0 && keys.every(function (ch) {
      var p = picks[ch];
      return CHANNELS[ch] && p && typeof p.version === 'string' && isOurDownload(p.url);
    });
  }

  /** 채널 중 가장 높은 판(머리말·꼬리말 표시용). */
  function newest(picks) {
    var best = null;
    Object.keys(picks || {}).forEach(function (ch) {
      var p = picks[ch];
      if (p && (!best || compareVersions(p.version, best.version) > 0)) best = p;
    });
    return best;
  }

  function formatSize(bytes) {
    var mb = Number(bytes) / (1024 * 1024);
    if (!(mb > 0)) return '';
    return (mb >= 10 ? Math.round(mb) : Math.round(mb * 10) / 10) + ' MB';
  }

  function readCache(storage) {
    try {
      var c = JSON.parse((storage && storage.getItem(STORAGE_KEY)) || 'null');
      return c && typeof c.at === 'number' && validPicks(c.picks) ? c : null;
    } catch (e) {
      return null;
    }
  }

  /**
   * 링크 정보를 얻는다. 결과 `source`: 'cache'(30분 안) · 'api' · 'stale'(API 실패, 30일 안 저장값) · 'none'.
   * @param {{ fetch: Function, storage?: Storage, now?: number, timeoutMs?: number }} env
   */
  function load(env) {
    var now = typeof env.now === 'number' ? env.now : Date.now();
    var cached = readCache(env.storage);
    if (cached && now - cached.at < FRESH_MS) return Promise.resolve({ picks: cached.picks, source: 'cache' });

    var ctrl = typeof AbortController === 'function' ? new AbortController() : null;
    var timer = null;
    // 중단 신호를 무시하는 환경에서도 반드시 제한 시간 안에 끝나게 시간 제한과 경쟁시킨다.
    var timeout = new Promise(function (_, reject) {
      timer = setTimeout(function () {
        if (ctrl) ctrl.abort();
        reject(new Error('release lookup timed out'));
      }, env.timeoutMs || TIMEOUT_MS);
    });
    var fallback = function () {
      if (cached && now - cached.at < STALE_MS) return { picks: cached.picks, source: 'stale' };
      return { picks: {}, source: 'none' };
    };
    var lookup = Promise.resolve()
      .then(function () {
        return env.fetch(API_URL, { headers: { Accept: 'application/vnd.github+json' }, signal: ctrl ? ctrl.signal : undefined });
      })
      .then(function (res) {
        if (!res || !res.ok) throw new Error('release lookup failed');
        return res.json();
      });
    return Promise.race([lookup, timeout])
      .then(function (list) {
        var picks = pickLatest(list);
        if (!validPicks(picks)) return fallback();
        try { if (env.storage) env.storage.setItem(STORAGE_KEY, JSON.stringify({ at: now, picks: picks })); } catch (e) { /* 저장 안 돼도 그만 */ }
        return { picks: picks, source: 'api' };
      })
      .catch(fallback)
      .then(function (result) {
        clearTimeout(timer);
        return result;
      });
  }

  root.ShookshokReleaseLinks = {
    API_URL: API_URL,
    STORAGE_KEY: STORAGE_KEY,
    CHANNELS: CHANNELS,
    compareVersions: compareVersions,
    pickLatest: pickLatest,
    validPicks: validPicks,
    newest: newest,
    formatSize: formatSize,
    load: load,
  };
})(typeof window !== 'undefined' ? window : globalThis);
