// 실시간 확대 HUD 커서 이펙트의 움직임 모델(순수) — 모양·색·크기는 다루지 않는다.
//
// 왜 필요한가: 기본 '마우스 위치대로'에서 진짜 커서는 하드웨어 커서라 0프레임에 그려지지만, 이펙트는
// 틱(커서 읽기) → 메인 스레드 → 웹뷰 IPC → rAF → 브라우저 합성 → OS 합성을 거쳐 2~4프레임 늦게 보인다.
// 그래서 Rust가 커서를 읽은 벽시계 시각(`sampleT`)을 표본에 붙이고, HUD는 rAF마다 '이 프레임이 화면에
// 보일 순간'까지 최근 속도로 외삽한다(상한 있음, 멈추면 0). 표본이 프레임과 어긋나게 도착해도(틱 ≠ VSync)
// 시간에 대한 연속 함수로 그리므로 버벅임이 사라진다.
//
// HUD는 세션의 벽시계 기준과 단조 시계로 표본 나이를 구한다. 두 시계의 차가 50 ms 넘게 변하면 기준과 이력을 갱신한다.

/** 외삽 시간 상한(ms) — 이보다 멀리 내다보지 않는다(≈ 60 Hz 3프레임). */
export const PREDICT_MAX_MS = 50;
/** 외삽 거리 상한(CSS px) — 급정지 때 넘침이 이보다 커지지 않게. */
export const PREDICT_MAX_PX = 96;
const LATE_MAX_PX = 40;
/** 두 표본 사이가 이보다 길면 속도를 모르는 것으로 본다(멈췄다 다시 움직임). */
export const VELOCITY_MAX_GAP_MS = 70;
/** 저속 데드밴드 시작 속도(CSS px/s) — 이 이하에서는 외삽하지 않아 1px 톱니 튐을 차단한다. */
export const DEADBAND_LOW_PX_S = 150;
/** 저속 데드밴드 포화 속도(CSS px/s) — 이 이상에서 외삽 게인 1.0 도달. */
export const DEADBAND_HIGH_PX_S = 600;
/** 최소제곱(OLS) 속도 추정 시간 창(ms) 및 최대 표본 수. */
export const OLS_WINDOW_MS = 70;
export const OLS_MAX_SAMPLES = 4;
/** 새 표본 없이 이만큼 지나면 멈춘 것으로 보고 마지막 자리에 둔다(멈춤 표본이 늦을 때의 안전망). */
export const STALE_AFTER_MS = 60;
/** 표본 나이 허용 범위(ms) — 시계가 어긋나 음수·과대가 나와도 이 안으로. */
export const SAMPLE_AGE_MAX_MS = 120;
/** 고속 이동에서 최근 구간 속도에 주는 최대 비중. */
export const VELOCITY_BLEND = 0.75;
/** 화면 주사 간격을 모를 때(첫 프레임). */
export const DEFAULT_FRAME_MS = 1000 / 60;
/** 주사 간격 추정 범위(240 Hz ~ 30 Hz). */
export const FRAME_MS_MIN = 1000 / 240;
export const FRAME_MS_MAX = 1000 / 30;
/** rAF에서 쓴 자리가 화면에 보일 때까지의 프레임 수(rAF → 합성 → 다음 VSync). */
export const PRESENT_LEAD_FRAMES = 1;

/**
 * @typedef {{ x: number, y: number, t: number }} CursorSamplePoint
 * @typedef {{
 *   has: boolean, predict: boolean,
 *   x: number, y: number,
 *   t: number, at: number, arrived: number,
 *   vx: number, vy: number, gapMs: number,
 *   hist: CursorSamplePoint[],
 * }} CursorMotion
 *   x·y = 마지막 표본(CSS px), t = Rust 표본 시각(epoch ms), at = 단조 시계 위 표본 시각,
 *   arrived = 도착 시각(단조), vx·vy = 속도(CSS px/s). predict = 시각이 있는 표본이라 외삽할 수 있는지.
 */

/** @returns {CursorMotion} */
export function createCursorMotion() {
  return { has: false, predict: false, x: NaN, y: NaN, t: NaN, at: NaN, arrived: NaN, vx: 0, vy: 0, gapMs: 0, hist: [] };
}

/**
 * @param {CursorMotion} m
 * @returns {CursorMotion}
 */
export function resetCursorMotion(m) {
  m.has = false;
  m.predict = false;
  m.x = NaN;
  m.y = NaN;
  m.t = NaN;
  m.at = NaN;
  m.arrived = NaN;
  m.vx = 0;
  m.vy = 0;
  m.gapMs = 0;
  m.hist = [];
  return m;
}

/**
 * @param {number} v
 * @param {number} lo
 * @param {number} hi
 */
function clamp(v, lo, hi) {
  return v < lo ? lo : v > hi ? hi : v;
}

/** @param {number} u */
function smoothstep01(u) {
  const t = clamp(u, 0, 1);
  return t * t * (3 - 2 * t);
}

/**
 * 최근 3~4개 표본의 시간 중심화 최소제곱(OLS) 선형 회귀로 속도(CSS px/s)를 추정한다.
 * @param {CursorSamplePoint[]} hist
 * @param {number} fallbackVx
 * @param {number} fallbackVy
 */
function fitVelocityOls(hist, fallbackVx, fallbackVy) {
  const n = hist.length;
  if (n < 2) return { vx: fallbackVx, vy: fallbackVy };
  let sumT = 0;
  let sumX = 0;
  let sumY = 0;
  for (let i = 0; i < n; i++) {
    sumT += hist[i].t;
    sumX += hist[i].x;
    sumY += hist[i].y;
  }
  const meanT = sumT / n;
  const meanX = sumX / n;
  const meanY = sumY / n;
  let denom = 0;
  let numX = 0;
  let numY = 0;
  for (let i = 0; i < n; i++) {
    const dt = hist[i].t - meanT;
    denom += dt * dt;
    numX += dt * (hist[i].x - meanX);
    numY += dt * (hist[i].y - meanY);
  }
  if (denom <= 1e-6) return { vx: fallbackVx, vy: fallbackVy };
  return {
    vx: (numX * 1000) / denom,
    vy: (numY * 1000) / denom,
  };
}

/**
 * 표본 하나를 받는다. Rust가 확정한 멈춤 표본(`x === m.x && y === m.y && sampleT > m.t`)이면 속도를 바로 0으로 한다.
 * @param {CursorMotion} m
 * @param {number} x  커서 표시 자리(CSS px)
 * @param {number} y
 * @param {number | null | undefined} sampleT  Rust가 커서를 읽은 벽시계(epoch ms). 없으면 외삽하지 않는다
 * @param {number} nowMono  도착 순간 `performance.now()`
 * @param {number} wallNow  도착 순간 벽시계(epoch ms)
 * @returns {CursorMotion}
 */
export function pushCursorSample(m, x, y, sampleT, nowMono, wallNow) {
  if (!Number.isFinite(x) || !Number.isFinite(y)) return resetCursorMotion(m);
  const timed = typeof sampleT === 'number' && Number.isFinite(sampleT) && sampleT > 0;
  if (!timed) {
    m.has = true;
    m.predict = false;
    m.x = x;
    m.y = y;
    m.t = NaN;
    m.at = nowMono;
    m.arrived = nowMono;
    m.vx = 0;
    m.vy = 0;
    m.gapMs = 0;
    m.hist = [];
    return m;
  }
  const tSample = /** @type {number} */ (sampleT);
  // 같은 커서 표본 시각에 미니맵·설정만 바뀐 재전송이면 현재 움직임·속도를 훼손하지 않는다.
  if (m.has && m.predict && x === m.x && y === m.y && tSample === m.t) {
    return m;
  }
  const age = Number.isFinite(wallNow) ? clamp(wallNow - tSample, 0, SAMPLE_AGE_MAX_MS) : 0;
  if (x === m.x && y === m.y && tSample > m.t) {
    // 멈춤 시각은 이동 이력에 넣지 않아 일찍 온 멈춤 뒤에도 구간 속도를 복구한다.
    m.vx = 0;
    m.vy = 0;
    m.t = tSample;
    m.at = nowMono - age;
    m.arrived = nowMono;
    return m;
  }
  let vx = 0;
  let vy = 0;
  /** @type {CursorSamplePoint[]} */
  let hist = m.hist;
  const prev = hist[hist.length - 1];
  const dt = prev ? tSample - prev.t : Infinity;
  if (prev && tSample >= m.t && dt >= 0.5 && dt <= VELOCITY_MAX_GAP_MS) {
    const segVx = ((x - prev.x) * 1000) / dt;
    const segVy = ((y - prev.y) * 1000) / dt;
    const segSpeed = Math.hypot(segVx, segVy);
    const dot = m.vx * segVx + m.vy * segVy;
    m.gapMs = m.gapMs > 0 ? m.gapMs + 0.25 * (dt - m.gapMs) : dt;
    if (dot < 0 || segSpeed < Math.hypot(m.vx, m.vy) * 0.5) {
      // 방향 반전 또는 급감속에서 이전 방향의 관성을 버린다.
      hist = [prev, { x, y, t: tSample }];
      vx = segVx;
      vy = segVy;
    } else {
      hist.push({ x, y, t: tSample });
      while (hist.length > 2 && (hist.length > OLS_MAX_SAMPLES || tSample - hist[0].t > OLS_WINDOW_MS)) {
        hist.shift();
      }
      const fit = fitVelocityOls(hist, segVx, segVy);
      const w = VELOCITY_BLEND * smoothstep01((segSpeed - DEADBAND_HIGH_PX_S) / DEADBAND_HIGH_PX_S);
      vx = fit.vx + w * (segVx - fit.vx);
      vy = fit.vy + w * (segVy - fit.vy);
    }
    // ±1 px 범위에서 오가는 입력은 고주사율에서 순간 속도만 커진다.
    // 최근 이동들이 모두 현재 위치의 두 픽셀 안이면 보정을 시작하지 않는다.
    if (hist.every((p) => Math.abs(p.x - x) <= 2 && Math.abs(p.y - y) <= 2)) {
      vx = 0;
      vy = 0;
    }
  } else if (prev && tSample >= m.t && dt >= 0 && dt < 0.5) {
    vx = m.vx;
    vy = m.vy;
  } else {
    hist = [{ x, y, t: tSample }];
    m.gapMs = 0;
  }
  m.has = true;
  m.predict = true;
  m.x = x;
  m.y = y;
  m.t = tSample;
  m.at = nowMono - age;
  m.arrived = nowMono;
  m.vx = Number.isFinite(vx) ? vx : 0;
  m.vy = Number.isFinite(vy) ? vy : 0;
  m.hist = hist;
  return m;
}

/**
 * 지금(`nowMono`, rAF 시각) 그린 것이 `leadMs` 뒤 화면에 보일 때의 커서 자리.
 * 시각 없는 표본·멈춤·저속(≤ 150 px/s)·오래된 표본은 받은 자리 그대로(0 px 차이).
 * @param {CursorMotion} m
 * @param {number} nowMono
 * @param {number} leadMs
 * @param {number} [frameMs]
 * @returns {{x: number, y: number} | null}
 */
export function predictCursor(m, nowMono, leadMs, frameMs = DEFAULT_FRAME_MS) {
  if (!m.has) return null;
  if (!m.predict || (m.vx === 0 && m.vy === 0) || !(nowMono - m.arrived <= STALE_AFTER_MS)) {
    return { x: m.x, y: m.y };
  }
  const speed = Math.hypot(m.vx, m.vy);
  const gain = smoothstep01((speed - DEADBAND_LOW_PX_S) / (DEADBAND_HIGH_PX_S - DEADBAND_LOW_PX_S));
  if (gain <= 0) {
    return { x: m.x, y: m.y };
  }
  const lead = Number.isFinite(leadMs) && leadMs > 0 ? leadMs : 0;
  const effFrame = Number.isFinite(frameMs) && frameMs > 0 ? frameMs : DEFAULT_FRAME_MS;
  const maxMs = Math.min(PREDICT_MAX_MS, effFrame * 2.5);
  const h = clamp(nowMono + lead - m.at, 0, maxMs);
  let dx = (m.vx * gain * h) / 1000;
  let dy = (m.vy * gain * h) / 1000;
  const d = Math.hypot(dx, dy);
  const late = nowMono - m.arrived > 1.25 * Math.max(m.gapMs, effFrame) + 2;
  const maxPx = late ? LATE_MAX_PX : clamp(speed * maxMs / 1000, LATE_MAX_PX, PREDICT_MAX_PX);
  if (d > maxPx) {
    const k = maxPx / d;
    dx *= k;
    dy *= k;
  }
  return { x: m.x + dx, y: m.y + dy };
}

/**
 * 다음 프레임에도 그릴 것이 있는지(외삽 중). 멈춤·저속·오래됨·시각 없음이면 rAF를 멈춘다.
 * @param {CursorMotion} m
 * @param {number} nowMono
 */
export function cursorMotionActive(m, nowMono) {
  return (
    m.has &&
    m.predict &&
    Math.hypot(m.vx, m.vy) > DEADBAND_LOW_PX_S &&
    nowMono - m.arrived <= STALE_AFTER_MS
  );
}

/**
 * 분수 CSS px 이동으로 인한 합성 레이어 쌍선형 번짐·반짝임을 막기 위해 장치 물리 픽셀 격자에 스냅한다.
 * @param {number} v
 * @param {number} [dpr=1]
 */
export function snapToDevicePixel(v, dpr = 1) {
  if (!Number.isFinite(v)) return v;
  const scale = Number.isFinite(dpr) && dpr > 0 ? dpr : 1;
  return Math.round(v * scale) / scale;
}

/**
 * rAF 간격으로 화면 주사 간격을 따라간다(건너뛴 프레임은 무시).
 * @param {number} prev
 * @param {number} dt
 */
export function nextFrameMs(prev, dt) {
  const base = Number.isFinite(prev) && prev > 0 ? prev : DEFAULT_FRAME_MS;
  if (!Number.isFinite(dt) || dt < FRAME_MS_MIN * 0.75 || dt > base * 1.6) return base;
  return clamp(base + (dt - base) * 0.2, FRAME_MS_MIN, FRAME_MS_MAX);
}

/**
 * 외삽한 자리를 HUD 창 안으로 가둔다. 표본 자체가 창 밖이면(창 크기 갱신 전 등) 표본 쪽까지는 허용해
 * 외삽이 없을 때의 자리를 절대 바꾸지 않는다.
 * @param {{x: number, y: number}} p  외삽한 자리
 * @param {{x: number, y: number}} sample  마지막 표본 자리
 * @param {number} width
 * @param {number} height
 */
export function clampPredicted(p, sample, width, height) {
  if (!(width > 0) || !(height > 0)) return p;
  return {
    x: clamp(p.x, Math.min(0, sample.x), Math.max(width, sample.x)),
    y: clamp(p.y, Math.min(0, sample.y), Math.max(height, sample.y)),
  };
}

/**
 * 모니터 논리 px로 외삽한 자리를 현재 HUD 웹뷰의 CSS px로 옮긴다.
 * @param {{x: number, y: number}} predicted
 * @param {{x: number, y: number}} sample
 * @param {number} width HUD 너비(CSS px)
 * @param {number} height HUD 높이(CSS px)
 * @param {number | undefined} monitorScale
 * @param {number} dpr
 */
export function projectHudCursor(predicted, sample, width, height, monitorScale, dpr) {
  const ratio = (monitorScale ?? dpr) / dpr;
  const p = clampPredicted(predicted, sample, width / ratio, height / ratio);
  return { x: snapToDevicePixel(p.x * ratio, dpr), y: snapToDevicePixel(p.y * ratio, dpr) };
}

/**
 * 위치 지도 사각형이 같은지(값 비교).
 * @param {{x: number, y: number, w: number, h: number} | null | undefined} a
 * @param {{x: number, y: number, w: number, h: number} | null | undefined} b
 */
export function sameViewport(a, b) {
  if (a === b) return true;
  if (!a || !b) return false;
  return a.x === b.x && a.y === b.y && a.w === b.w && a.h === b.h;
}
