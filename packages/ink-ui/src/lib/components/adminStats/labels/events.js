// 36종 이벤트와 이벤트 분류의 이름표(화면·내보내기 공용). 번역이 없으면 원래 값을 그대로 돌려준다.
import { label } from '../format.js';

/**
 * 이벤트 이름 → 이름표. 예: 'capture_completed' → '스마트 캡처 완료'
 * @param {string} name
 * @returns {string}
 */
export function eventLabel(name) {
  return label('event', name);
}

/**
 * 이벤트 분류 → 이름표. 예: 'live_zoom' → '실시간 확대'
 * @param {string} category
 * @returns {string}
 */
export function eventCategoryLabel(category) {
  return label('eventCat', category);
}
