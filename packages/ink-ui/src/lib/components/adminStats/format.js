// 관리자 통계 화면 공용 표시 도우미. 언어(locale.lang)는 부를 때마다 읽으므로 템플릿에서 쓰면 언어 전환을 따라간다.
import { t, locale } from '../../i18n/index.svelte.js';
import { TOOL_IDS } from '../../models/adminStats.js';

const tag = () => (locale.lang === 'en' ? 'en-US' : 'ko-KR');

/** 도구 id → 아이콘 이름 */
export const TOOL_ICONS = Object.freeze(
  /** @type {Record<string, string>} */ ({
    capture_region: 'region',
    capture_quick: 'window',
    capture_annotate: 'pen',
    capture_toast: 'image',
    draw: 'draw',
    board: 'board',
    live_zoom: 'zoom',
    pin: 'pin',
    topmost: 'window-top',
    timer: 'timer',
    record: 'record',
    system_ui: 'settings',
  }),
);

/** 버전·항목 비중 막대 색(앞에서부터 차례로) */
export const SHARE_COLORS = Object.freeze([
  'var(--ink-accent)',
  'var(--ink-accent-icon)',
  'var(--ink-ok)',
  'var(--ink-guide)',
  'var(--ink-sub)',
  'var(--ink-line-2)',
]);

/** 숫자 → 1,234 (없으면 —) */
export function num(/** @type {number | null | undefined} */ v) {
  return v === null || v === undefined || !Number.isFinite(v) ? '—' : new Intl.NumberFormat(tag()).format(v);
}

/** 비율(0~1이 아니라 part/total) → 정수 % 문자열(total 0이면 —) */
export function pct(/** @type {number} */ part, /** @type {number} */ total) {
  return total > 0 ? `${Math.round((part / total) * 100)}%` : '—';
}

/** 소수 첫째 자리까지 % (total 0이면 —) */
export function pct1(/** @type {number} */ part, /** @type {number} */ total) {
  return total > 0 ? `${Math.round((part / total) * 1000) / 10}%` : '—';
}

/** 'snake_case'·'kebab-case' → camelCase (i18n 키 조각용: 키에는 밑줄·하이픈을 못 쓴다) */
export function camel(/** @type {string} */ s) {
  return String(s).replace(/[-_.:/]+([a-zA-Z0-9])/g, (_, c) => c.toUpperCase());
}

/** 아무 값 → i18n 키 한 조각(영문·숫자만, 비면 'root'). 예: '/guides/mac/' → 'GuidesMac', 'www.google.com' → 'wwwGoogleCom' */
export function keyPart(/** @type {string} */ s) {
  return camel(s).replace(/[^a-zA-Z0-9]/g, '') || 'root';
}

/**
 * 값 이름표: `adminStats.<ns>.<keyPart(raw)>`가 있으면 번역, 없으면 원래 값.
 * 예: label('event', 'capture_completed'), label('sitePage', '/guides/mac/')
 */
export function label(/** @type {string} */ ns, /** @type {string} */ raw) {
  return tOr(`adminStats.${ns}.${keyPart(raw)}`, String(raw));
}

/** i18n 키가 있으면 번역, 없으면 fallback(보통 원래 값) */
export function tOr(/** @type {string} */ key, /** @type {string} */ fallback, /** @type {Record<string, string | number>} */ params = {}) {
  const out = t(key, params);
  return out === key ? fallback : out;
}

/** YYYY-MM-DD(한국 날짜) → 12월 8일 / Dec 8 */
export function day(/** @type {string} */ ymd) {
  const d = new Date(`${String(ymd).slice(0, 10)}T00:00:00Z`);
  if (Number.isNaN(d.getTime())) return String(ymd);
  return new Intl.DateTimeFormat(tag(), { timeZone: 'UTC', month: 'short', day: 'numeric' }).format(d);
}

/** YYYY-MM-DD → 12/8 (그래프 축) */
export function shortDay(/** @type {string} */ ymd) {
  return `${Number(String(ymd).slice(5, 7))}/${Number(String(ymd).slice(8, 10))}`;
}

/** ISO 시각 → 한국 날짜 YYYY-MM-DD */
export function kstDate(/** @type {string} */ iso) {
  const ms = Date.parse(iso);
  return Number.isFinite(ms) ? new Date(ms + 9 * 3600_000).toISOString().slice(0, 10) : String(iso).slice(0, 10);
}

/** 시각(ISO, 시간대 없는 값은 이 PC 시각으로 읽음) → 12월 8일 오후 2:40 (없으면 '관측 기록 없음') */
export function time(/** @type {string | null | undefined} */ iso) {
  const d = new Date(String(iso ?? '').replace(' ', 'T'));
  if (!iso || Number.isNaN(d.getTime())) return t('adminStats.health.none');
  return new Intl.DateTimeFormat(tag(), {
    timeZone: 'Asia/Seoul',
    month: 'short',
    day: 'numeric',
    hour: 'numeric',
    minute: '2-digit',
  }).format(d);
}

/** 도구 id → 이름(모르는 id는 그대로) */
export function toolName(/** @type {string} */ id) {
  return TOOL_IDS.includes(id) ? t(`adminStats.tool.${camel(id)}`) : id;
}

/** 배포 채널 → 이름(모르는 값은 그대로) */
export function channelLabel(/** @type {string} */ c) {
  return tOr(`adminStats.channel.${camel(c)}`, c);
}

/** 아키텍처 → 이름 */
export function archLabel(/** @type {string} */ a) {
  if (a === 'x86_64') return t('adminStats.arch.x64');
  if (a === 'aarch64') return t('adminStats.arch.arm64');
  if (a === 'x64') return t('adminStats.arch.x64Legacy');
  if (a === 'unknown') return t('adminStats.arch.unknown');
  return a;
}

/** OS → 이름 */
export function osLabel(/** @type {string} */ o) {
  return o === 'windows' || o === 'macos' ? t(`adminStats.os.${o}`) : o;
}
