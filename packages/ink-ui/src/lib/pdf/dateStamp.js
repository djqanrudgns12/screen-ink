// 이 컴퓨터 시간대의 오늘 날짜 YYYY-MM-DD(파일 이름·PDF 메타).
// layoutModel.js와 분리해 download.js의 정적 번들 체인 크기를 가볍게 유지한다.

/**
 * 이 컴퓨터 시간대의 오늘 날짜 `YYYY-MM-DD`(세계 표준시 아님).
 * @param {Date} [now]
 * @returns {string}
 */
export function localDateStamp(now = new Date()) {
  const p = (/** @type {number} */ n) => String(n).padStart(2, '0');
  return `${now.getFullYear()}-${p(now.getMonth() + 1)}-${p(now.getDate())}`;
}
