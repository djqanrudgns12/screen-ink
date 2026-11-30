// 시계 4종 기하 계산: 어퍼처 진행각 · 버니어 레일 오프셋 · 스위스 핸드 각도 · 노브 다이얼 (PRD §2~3)

/**
 * 0..1 진행 비율을 12시 방향 기준 시계 방향 각도(0..360)로 바꾼다.
 * @param {number} ratio
 */
export function progressToDegrees(ratio) {
  const clamped = Math.max(0, Math.min(1, Number(ratio) || 0));
  return clamped * 360;
}

/**
 * 어퍼처(Aperture) SVG 원호(`stroke-dasharray` / `stroke-dashoffset`) 수치를 계산한다.
 * @param {number} radius
 * @param {number} ratio  남은 비율(카운트다운) 또는 초 단위 주기 비율(스톱워치)
 */
export function computeApertureArc(radius, ratio) {
  const r = Math.max(1, Number(radius) || 100);
  const circumference = 2 * Math.PI * r;
  const clamped = Math.max(0, Math.min(1, Number(ratio) || 0));
  return {
    circumference,
    dashOffset: circumference * (1 - clamped),
    indicatorDeg: clamped * 360,
  };
}

/**
 * 스위스(Swiss) 아날로그 크로노그래프 바늘 각도를 계산한다.
 * - `stepMode === false`: 부드러운 연속 스윕
 * - `stepMode === true`: 정초 1초 단위 틱 스텝(1/5초 크로노 미세 진동 포함)
 * @param {{
 *   mode: 'countdown'|'stopwatch',
 *   remainingMs: number,
 *   elapsedMs: number,
 *   totalMs: number,
 *   stepMode?: boolean,
 * }} params
 */
export function computeSwissHandAngles(params) {
  const isCountdown = params.mode === 'countdown';
  const rawSec = isCountdown
    ? Math.max(0, Number(params.remainingMs) || 0) / 1000
    : Math.max(0, Number(params.elapsedMs) || 0) / 1000;
  const stepMode = Boolean(params.stepMode);

  const quantizedSec = stepMode
    ? (isCountdown ? Math.ceil(rawSec) : Math.floor(rawSec))
    : rawSec;

  const secondMod = ((quantizedSec % 60) + 60) % 60;
  const secondDeg = (secondMod / 60) * 360;

  // 30분 서브다이얼: 30분 = 360도 회전
  const minutesFloat = rawSec / 60;
  const minuteDeg = ((minutesFloat % 30) / 30) * 360;

  // 1/5초(200ms) 크로노그래프 미세 서브다이얼
  const fifthStep = isCountdown
    ? Math.ceil((Math.max(0, Number(params.remainingMs) || 0) % 1000) / 200)
    : Math.floor((Math.max(0, Number(params.elapsedMs) || 0) % 1000) / 200);
  const tenthDeg = ((fifthStep % 5) / 5) * 360;

  return {
    secondDeg,
    minuteDeg,
    tenthDeg,
  };
}

/**
 * 버니어(Vernier) 정밀 선형 눈금자의 수평 오프셋(px)을 계산한다.
 * - 카운트다운: 남은 시간 진행에 따라 눈금이 좌우로 부드럽게 흐름
 * - 중앙 고정 앰버 헤어라인 아래로 매 초 12px(1눈금) 간격이 일정하게 지나간다.
 * @param {{
 *   mode: 'countdown'|'stopwatch',
 *   remainingMs: number,
 *   elapsedMs: number,
 *   pxPerSec?: number,
 *   periodPx?: number,
 * }} params
 */
export function computeVernierTrack(params) {
  const pxPerSec = Number(params.pxPerSec) || 12;
  const periodPx = Number(params.periodPx) || 600;
  const rawSec = params.mode === 'countdown'
    ? Math.max(0, Number(params.remainingMs) || 0) / 1000
    : Math.max(0, Number(params.elapsedMs) || 0) / 1000;

  const direction = params.mode === 'countdown' ? -1 : 1;
  const rawOffset = direction * rawSec * pxPerSec;
  // 배경 WebP 레일 텍스처 타일링을 위해 periodPx 내 래핑 유지
  const railShiftPx = ((rawOffset % periodPx) + periodPx) % periodPx;
  const minorShiftPx = ((rawOffset % (pxPerSec * 10)) + pxPerSec * 10) % (pxPerSec * 10);

  return {
    rawOffsetPx: rawOffset,
    railShiftPx,
    minorShiftPx,
    centerSeconds: Math.round(rawSec),
  };
}

/**
 * 중심 좌표 `(cx, cy)` 기준 포인터 두 점의 각도 차이(-180..+180)를 구해 노브 조절 초 단위를 계산한다.
 * @param {{ x: number, y: number }} prev
 * @param {{ x: number, y: number }} next
 * @param {{ cx: number, cy: number }} center
 */
export function knobAngleDeltaDeg(prev, next, center) {
  const a0 = Math.atan2(prev.y - center.y, prev.x - center.x);
  const a1 = Math.atan2(next.y - center.y, next.x - center.x);
  let diff = ((a1 - a0) * 180) / Math.PI;
  if (diff > 180) diff -= 360;
  if (diff < -180) diff += 360;
  return diff;
}
