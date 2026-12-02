// 화면용 다국어: `t(key, params)`는 지금 언어(`locale.lang`)와 카탈로그 로드 세대(`catalogRev`)를 읽어
// 언어가 바뀌거나 지연 카탈로그가 도착하면 Svelte가 재시작 없이 즉시 다시 그린다(R-SET-0 바로 반영).
// 초기 `modulepreload` 번들 경량화를 위해 `ko.json`·`en.json`은 동적 로더로 분리한다(`core.js` 순수 계약은 별도 유지).

/** @typedef {'ko' | 'en'} Lang */
/** @typedef {'mac' | 'win'} Os */

/** @type {Record<Lang, Record<string, string>>} */
export const CATALOGS = { ko: {}, en: {} };
export const LANGS = /** @type {Lang[]} */ (['ko', 'en']);

/** @type {Record<Lang, () => Promise<Record<string, string>>>} */
const CATALOG_LOADERS = {
  ko: () => import('./ko.json').then((m) => /** @type {any} */ (m).default ?? m),
  en: () => import('./en.json').then((m) => /** @type {any} */ (m).default ?? m),
};

/** @type {Set<Lang>} */
const loadedLangs = new Set();
/** @type {Map<Lang, Promise<Record<string, string>>>} */
const inflightLoads = new Map();

let catalogRev = $state(0);
let setLangSeq = 0;

export const locale = $state({
  lang: /** @type {Lang} */ ('ko'),
  os: /** @type {Os} */ ('win'),
});

/** InkState.platform(`macos`·`windows`) 등 → `mac`·`win`(모르면 `win`). @param {unknown} v @returns {Os} */
export function normalizeOs(v) {
  const s = String(v ?? '').toLowerCase();
  return s.startsWith('mac') || s === 'darwin' ? 'mac' : 'win';
}

/** 설정 값·OS 언어 문자열 → 지원 언어(모르면 한국어). `en-US` → `en`. @param {unknown} v @returns {Lang} */
export function normalizeLang(v) {
  const s = String(v ?? '').toLowerCase();
  return s.startsWith('en') ? 'en' : 'ko';
}

/** 글 안의 `{이름}` 목록(시험·검사용). @param {unknown} s */
export function placeholders(s) {
  return [...String(s).matchAll(/\{(\w+)\}/g)].map((m) => m[1]).sort();
}

/**
 * 단일 언어 카탈로그 JSON을 비동기로 불러오고 반응형 세대 카운터를 증가시킨다.
 * @param {Lang} l
 * @returns {Promise<Record<string, string>>}
 */
function loadSingle(l) {
  if (loadedLangs.has(l)) return Promise.resolve(CATALOGS[l]);
  const existing = inflightLoads.get(l);
  if (existing) return existing;
  const p = CATALOG_LOADERS[l]()
    .then((data) => {
      CATALOGS[l] = data ?? {};
      loadedLangs.add(l);
      catalogRev += 1;
      return CATALOGS[l];
    })
    .finally(() => {
      inflightLoads.delete(l);
    });
  inflightLoads.set(l, p);
  return p;
}

/**
 * 지정한 언어의 카탈로그 JSON을 비동기로 불러오고 반응형 세대 카운터를 증가시킨다.
 * `en -> ko -> key` 폴백 불변조건을 위해 비-한국어 로드 시 `ko`가 미로드면 함께 불러온다.
 * @param {string} [lang]
 * @returns {Promise<Record<string, string>>}
 */
export function ensureLangLoaded(lang = locale.lang) {
  const l = normalizeLang(lang);
  if (l !== 'ko' && !loadedLangs.has('ko')) {
    return Promise.all([loadSingle(l), loadSingle('ko')]).then(([cat]) => cat);
  }
  return loadSingle(l);
}

export const preloadI18n = ensureLangLoaded;

/**
 * @param {string} lang
 * @param {string} key
 * @param {Record<string, string | number>} [params]
 * @param {string} [os] `mac`·`win`(또는 `macos`·`windows`) — 주면 `key~os` 변형을 먼저
 */
export function translate(lang, key, params, os) {
  const l = normalizeLang(lang);
  if (!loadedLangs.has(l) || (l !== 'ko' && !loadedLangs.has('ko'))) {
    ensureLangLoaded(l).catch(() => {});
  }
  const active = CATALOGS[l];
  const fallbackKo = CATALOGS.ko;
  const v = os ? `${key}~${normalizeOs(os)}` : null;
  const s = (v && (active[v] ?? fallbackKo[v])) ?? active[key] ?? fallbackKo[key] ?? key;
  if (!params) return s;
  return s.replace(/\{(\w+)\}/g, (m, k) => (k in params ? String(params[k]) : m));
}

/** 지금 언어·OS의 글(`key~mac`·`key~win` 변형이 있으면 그것). @param {string} key @param {Record<string, string | number>} [params] */
export function t(key, params) {
  void catalogRev;
  return translate(locale.lang, key, params, locale.os);
}

/** @param {string} lang */
export function setLang(lang) {
  const l = normalizeLang(lang);
  const seq = ++setLangSeq;
  if (loadedLangs.has(l) && (l === 'ko' || loadedLangs.has('ko'))) {
    if (locale.lang !== l) locale.lang = l;
    if (typeof document !== 'undefined') document.documentElement.lang = l;
    return;
  }
  ensureLangLoaded(l)
    .then(() => {
      if (seq !== setLangSeq) return;
      if (locale.lang !== l) locale.lang = l;
      if (typeof document !== 'undefined') document.documentElement.lang = l;
    })
    .catch(() => {});
}

/** @param {string} os */
export function setOs(os) {
  const o = normalizeOs(os);
  if (locale.os !== o) locale.os = o;
}

/** InkState에서 언어·OS를 맞춘다(창마다 상태를 받을 때). */
export function syncLang(state) {
  const v = state?.settings?.['general.lang'];
  if (v) setLang(v);
  else if (!loadedLangs.has(locale.lang) || (locale.lang !== 'ko' && !loadedLangs.has('ko'))) {
    ensureLangLoaded(locale.lang).catch(() => {});
  }
  if (state?.platform) setOs(state.platform);
  if (typeof document !== 'undefined') document.documentElement.lang = locale.lang;
}
