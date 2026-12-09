// 캡처 휠 변환기 — DOM 휠 사건 → 한 단계(-1 | 0 | 1). 범위 고르기(F1)와 주석 Cmd(Ctrl)+휠 크기가 함께 쓴다. DOM 의존 0.
//
// 고치는 것(위키 PRD §6 D3): 예전 누적기는 사건마다 최대 한 칸이었지만 쿨다운·관성 처리가 없어
// 트랙패드·매직 마우스 관성 꼬리, 맥 가속 휠, Windows 고해상도 휠이 인식 사슬을 한 번에 끝까지 지나갔다.
//
// 규칙
//  1. 칸 판정은 판서와 같은 `zoomMotion.createWheelReader`(마우스 휠 칸 = discrete, 트랙패드 = 연속).
//  2. 제스처: `gestureGapMs`(180 ms) 넘게 쉬거나 방향이 바뀌면 새 제스처. 모은 양·관성 상태·칸 예산을 처음부터.
//  3. 칸 예산(토큰 통): 제스처마다 처음 `WHEEL_BURST_STEPS`(2)칸은 바로, 그 뒤로는 `WHEEL_REFILL_MS`(100 ms)에 한 칸씩 찬다.
//     빠르게 두 번 굴린 것·세게 민 것은 그대로 반응하고, 가속 휠·쓸기는 두 칸 남짓에서 멈춘다.
//  4. 마우스 휠 칸은 사건마다 한 칸(예산 안에서). 연속 입력은 `stepPx`(36 CSS px)를 모아 한 칸.
//     Windows에서 `wheelDeltaY`가 120의 정수배가 아닌 사건(고해상도 휠·정밀 터치패드)은 120을 모아 한 칸 —
//     Alt+2 `magnifier::wheel_steps`와 같은 단위라 고해상도 휠 한 칸이 2~3단계로 쪼개지지 않는다.
//  5. 관성 꼬리: 제스처가 한 칸을 넘긴 뒤 사건 크기가 `WHEEL_COAST_EVENTS`번 잇달아(각 40 ms 안) 줄면 관성으로 보고 버린다.
//     같은 크기는 세지 않는다(꾸준히 미는 손·고해상도 휠은 관성이 아니다). 크기가 직전의 1.5배 이상으로 커지면 다시 민 것.
//  6. 방향 정책: 'system'(기본, 맥 자연스러운 스크롤 설정을 따름 — DOM 방향 그대로) / 'physical'(WebKit 반전 표시를 되돌려
//     손가락·휠을 위로 = 넓히기). 2026-12-10 사용자 결정은 'system'이다(`CAPTURE_WHEEL_DIRECTION`).

import { WIN_WHEEL_NOTCH, createWheelReader } from './zoomMotion.js';

/** 캡처 휠 방향 정책(2026-12-10 결정: 맥 설정을 따른다). 'physical'로 바꾸면 자연스러운 스크롤이 켜져 있어도 위로 = 넓히기. */
export const CAPTURE_WHEEL_DIRECTION = /** @type {WheelDirection} */ ('system');
/** 트랙패드 한 칸에 모을 CSS px(bf93bb69에서 정한 감도). */
export const WHEEL_STEP_PX = 36;
/** 이보다 오래(ms) 쉬면 새 제스처. */
export const WHEEL_GESTURE_GAP_MS = 180;
/** 제스처마다 기다리지 않고 넘길 수 있는 칸 수. */
export const WHEEL_BURST_STEPS = 2;
/** 그 뒤로 한 칸 예산이 차는 시간(ms). */
export const WHEEL_REFILL_MS = 100;
/** 크기가 잇달아 이만큼 줄면 관성 꼬리. */
export const WHEEL_COAST_EVENTS = 3;
/** 관성 꼬리로 셀 사건 간격 상한(ms). 맥 관성 사건은 8~16 ms 간격. */
export const WHEEL_COAST_DT_MS = 40;
/** 관성 중 크기가 직전의 이 배수 이상이면 다시 민 것. */
export const WHEEL_REPUSH_RATIO = 1.5;

const EPS = 1e-9;

/** @typedef {'system' | 'physical'} WheelDirection */
/**
 * @typedef {{ deltaY?: number, deltaMode?: number, wheelDeltaY?: number, timeStamp?: number, webkitDirectionInvertedFromDevice?: boolean }} WheelLike
 */

/** @returns {number} */
function defaultNow() {
  return typeof performance !== 'undefined' && typeof performance.now === 'function' ? performance.now() : Date.now();
}

/**
 * Windows `wheelDeltaY`가 휠 한 칸(120)의 정수배가 아니면 그 크기(고해상도 휠·정밀 터치패드), 아니면 0.
 * @param {WheelLike} e
 */
function fineWheelUnits(e) {
  const wd = e.wheelDeltaY;
  const dy = /** @type {number} */ (e.deltaY);
  if (typeof wd !== 'number' || !Number.isFinite(wd) || wd === 0) return 0;
  if ((e.deltaMode ?? 0) !== 0 || Math.sign(wd) !== -Math.sign(dy)) return 0;
  const a = Math.abs(wd);
  return a % WIN_WHEEL_NOTCH === 0 ? 0 : a;
}

/**
 * @param {{
 *   platform?: 'windows' | 'macos' | (() => 'windows' | 'macos'),
 *   stepPx?: number,
 *   gestureGapMs?: number,
 *   direction?: WheelDirection,
 *   now?: () => number,
 * }} [opts]
 */
export function createWheelStepper(opts = {}) {
  const platformOf = typeof opts.platform === 'function' ? opts.platform : () => opts.platform ?? 'windows';
  const reader = createWheelReader(() => (platformOf() === 'macos' ? 'macos' : 'windows'));
  const stepPx = opts.stepPx ?? WHEEL_STEP_PX;
  const gestureGapMs = opts.gestureGapMs ?? WHEEL_GESTURE_GAP_MS;
  const direction = opts.direction ?? CAPTURE_WHEEL_DIRECTION;
  const now = opts.now ?? defaultNow;

  /** 지금 제스처의 방향(0 = 없음) */
  let gSign = 0;
  /** 지금 제스처에서 넘긴 칸 수 */
  let gSteps = 0;
  /** 마지막 사건 시각(ms, 없으면 NaN) */
  let lastTs = Number.NaN;
  /** 칸 예산 */
  let tokens = WHEEL_BURST_STEPS;
  let tokensAt = 0;
  /** 연속 입력으로 모은 양: CSS px / Windows 휠 단위(120 = 한 칸) */
  let accPx = 0;
  let accUnits = 0;
  /** 관성 판정 */
  let prevMag = 0;
  let prevTs = 0;
  let shrinking = 0;
  let coasting = false;

  /** @param {number} sign @param {number} ts */
  function newGesture(sign, ts) {
    gSign = sign;
    gSteps = 0;
    tokens = WHEEL_BURST_STEPS;
    tokensAt = ts;
    accPx = 0;
    accUnits = 0;
    prevMag = 0;
    prevTs = ts;
    shrinking = 0;
    coasting = false;
  }

  /** @param {number} ts */
  function refill(ts) {
    tokens = Math.min(WHEEL_BURST_STEPS, tokens + Math.max(0, ts - tokensAt) / WHEEL_REFILL_MS);
    tokensAt = ts;
  }

  /**
   * 예산이 있으면 한 칸을 쓴다.
   * @param {number} sign
   * @returns {-1 | 0 | 1}
   */
  function spend(sign) {
    if (tokens < 1 - EPS) return 0;
    tokens -= 1;
    gSteps += 1;
    return sign < 0 ? -1 : 1;
  }

  /**
   * 연속 입력 사건의 관성 판정. 관성 꼬리면 true(버린다).
   * @param {number} mag
   * @param {number} ts
   */
  function coastGate(mag, ts) {
    if (gSteps > 0) {
      if (coasting) {
        if (mag > prevMag && mag >= prevMag * WHEEL_REPUSH_RATIO) {
          coasting = false;
          shrinking = 0;
          accPx = 0;
          accUnits = 0;
        }
      } else if (mag < prevMag && ts - prevTs <= WHEEL_COAST_DT_MS) {
        shrinking += 1;
        if (shrinking >= WHEEL_COAST_EVENTS) {
          coasting = true;
          accPx = 0;
          accUnits = 0;
        }
      } else if (mag > prevMag || ts - prevTs > WHEEL_COAST_DT_MS) {
        shrinking = 0;
      }
    }
    prevMag = mag;
    prevTs = ts;
    return coasting;
  }

  return {
    /**
     * @param {WheelLike | null | undefined} event
     * @returns {-1 | 0 | 1}  -1 = 넓히기(위로), 1 = 좁히기
     */
    push(event) {
      if (!event || typeof event.deltaY !== 'number' || !Number.isFinite(event.deltaY) || event.deltaY === 0) return 0;
      const ts = typeof event.timeStamp === 'number' && Number.isFinite(event.timeStamp) && event.timeStamp > 0 ? event.timeStamp : now();
      const w = reader.read(/** @type {{ deltaY: number, deltaMode?: number, wheelDeltaY?: number }} */ (event), ts);
      if (!w || !Number.isFinite(w.notches) || w.notches === 0) return 0;
      let sign = w.notches < 0 ? -1 : 1;
      if (direction === 'physical' && event.webkitDirectionInvertedFromDevice === true) sign = -sign;

      if (Number.isNaN(lastTs) || ts < lastTs || ts - lastTs > gestureGapMs || sign !== gSign) newGesture(sign, ts);
      lastTs = ts;
      refill(ts);

      const units = platformOf() === 'macos' ? 0 : fineWheelUnits(event);
      if (w.discrete && units === 0) {
        // 마우스 휠 칸: 사건마다 한 칸(예산 안에서). 관성 판정과 모은 양은 버린다
        coasting = false;
        shrinking = 0;
        prevMag = 0;
        accPx = 0;
        accUnits = 0;
        return spend(sign);
      }

      if (coastGate(Math.abs(event.deltaY), ts)) return 0;
      // 모은 것이 예산을 기다리는 동안 칸 여러 개로 쌓이지 않게: 한 칸을 넘기면 남은 것은 한 칸 미만만 남긴다
      if (units > 0) {
        accUnits += units;
        if (accUnits + EPS < WIN_WHEEL_NOTCH) return 0;
        const d = spend(sign);
        if (d) accUnits = accUnits - WIN_WHEEL_NOTCH >= WIN_WHEEL_NOTCH - EPS ? 0 : accUnits - WIN_WHEEL_NOTCH;
        return d;
      }
      accPx += Math.abs(event.deltaY);
      if (accPx + EPS < stepPx) return 0;
      const d = spend(sign);
      if (d) accPx = accPx - stepPx >= stepPx - EPS ? 0 : accPx - stepPx;
      return d;
    },
    reset() {
      gSign = 0;
      gSteps = 0;
      lastTs = Number.NaN;
      tokens = WHEEL_BURST_STEPS;
      tokensAt = 0;
      accPx = 0;
      accUnits = 0;
      prevMag = 0;
      prevTs = 0;
      shrinking = 0;
      coasting = false;
    },
  };
}
