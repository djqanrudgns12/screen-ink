// 안내 사이트 방문 지표의 값 이름표. 표에 없는 값은 원래 값을 그대로 보여 준다.
import { label } from '../format.js';

/** 공식 안내 사이트 주소 */
export const SITE_URL = 'https://shookshok.link';

/** 페이지 경로 → 이름(예: '/guides/mac/' → 사용 안내 · Mac 설치) */
export function sitePathLabel(/** @type {string} */ path) {
  return label('sitePage', path);
}

/** 유입 호스트 → 이름(예: 'search.naver.com' → 네이버 검색) */
export function siteReferrerLabel(/** @type {string} */ host) {
  return label('siteRef', host);
}

/** 기기 구분 → 이름 */
export function siteDeviceLabel(/** @type {string} */ d) {
  return label('siteDevice', d);
}

/** 내려받기 대상 → 이름(예: 'win-store' → Microsoft Store) */
export function siteTargetLabel(/** @type {string} */ t) {
  return label('siteTarget', t);
}

/** 내려받기 단추 위치 → 이름 */
export function sitePlacementLabel(/** @type {string} */ p) {
  return label('sitePlacement', p);
}
