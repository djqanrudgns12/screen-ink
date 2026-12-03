// 판서(Alt+1) 휠 확대의 부드러운 움직임 — 실시간 확대(Alt+2)와 같은 감쇠·휠 단위. DOM 의존 0.
// 휠은 목표 배율만 옮기고, 화면은 프레임마다 목표 배율로 로그 공간 지수 감쇠한다(커서 고정점은 coords.zoomAt).
// 판서는 viewportScaleSnap으로 화면 이동이 반 물리 픽셀 이내일 때 종료한다(고정 비율 스냅의 끝 튐 방지).
//
// 원천(값·식의 단일 원천은 Rust — 바꾸면 양쪽을 함께 바꾼다. zoomMotion.test.js가 Rust 원문과 값을 대조한다):
//   crates/ink-domain/src/zoom.rs                 SCALE_ALPHA · SCALE_SNAP · MAX_DT · wheel_target() · advance_scale()
//   crates/ink-platform-macos/src/wheel.rs        POINTS_PER_NOTCH(트랙패드 40 pt = 한 칸) · 마우스 휠 사건 하나 = 한 칸 이상
//   crates/ink-platform-windows/src/magnifier.rs  WHEEL_NOTCH(120 = 한 칸)

import { DEFAULT_START_ZOOM, MAX_ZOOM, MIN_ZOOM, ZOOM_STEP, clamp } from './coords.js';

/** 목표 배율로 다가가는 감쇠: 60 Hz 한 프레임에 남은 로그 거리의 이만큼(≈ 110 ms에 95%). Rust `SCALE_ALPHA`. */
export const ZOOM_SCALE_ALPHA = 0.36;
/** 남은 로그 거리가 이보다 작으면 목표에 붙인다(0.2%). Rust `SCALE_SNAP`. */
export const ZOOM_SCALE_SNAP = 0.002;
/** 판서 확대 종료 시 허용하는 최대 화면 이동(물리 px). 배율 비율만으로 스냅하면 4K에서 수 px가 튄다. */
export const ZOOM_SNAP_PHYS_PX = 0.5;
/** 틱이 늦어도 한 번에 이 이상(초)은 진행하지 않는다. Rust `MAX_DT`. */
export const ZOOM_MAX_DT_SEC = 0.25;
/** 맥 트랙패드(연속 스크롤) 한 칸 = 40 pt(= 웹뷰 CSS px). Rust `POINTS_PER_NOTCH`. */
export const MAC_POINTS_PER_NOTCH = 40;
/** Windows 휠 한 칸(`WHEEL_DELTA`) — 웹뷰 `wheelDeltaY`도 같은 단위. Rust `WHEEL_NOTCH`. */
export const WIN_WHEEL_NOTCH = 120;
/** Windows WebView2 마우스 휠 한 칸의 deltaY(px, 기본 3줄 × 100/3). `wheelDeltaY`가 없을 때 쓴다. */
export const WIN_PX_PER_NOTCH = 100;
/**
 * 맥 WebKit·Chromium의 줄 단위(정밀하지 않은) 마우스 휠 deltaY 단위.
 * 천천히 한 칸 = 0.1줄(16.16 고정소수 6554/65536) × 40 px = 4.000244140625 px — 빠르게 굴리면 이것의 정수배가 커진다.
 * 그래서 예전 문턱(한 칸 = 40 px 누적)으로는 천천히 열 칸을 굴려야 한 단계가 올라갔다(실측 도구가 가속 없는 1줄 사건을 보내 놓쳤다).
 */
export const MAC_LINE_TICK_PX = 4.000244140625;
/** 맥 줄 단위 휠의 한 줄(px) = 가속 없는 1줄. 빠른 칸을 몇 칸으로 볼지 나눌 때 쓴다(Rust는 정수 줄 수 `DeltaAxis1`). */
export const MAC_LINE_PX = 40;
/**
 * 맥 줄 단위 휠 칸을 본 뒤 이 시간(ms) 안에 같은 방향으로 오는 사건도 휠 칸으로 본다 —
 * 빠르게 굴려 가속된 칸이 `MAC_LINE_TICK_PX`의 정수배에서 어긋나도 트랙패드(칸의 소수배)로 잘못 읽지 않게.
 */
export const MAC_LINE_TICK_STICKY_MS = 400;

const EPS = 1e-9;
const MIN_TENTHS = Math.round(MIN_ZOOM * 10);
const MAX_TENTHS = Math.round(MAX_ZOOM * 10);

/**
 * @param {number} s
 */
function clampScale(s) {
  return Number.isFinite(s) ? clamp(s, MIN_ZOOM, MAX_ZOOM) : DEFAULT_START_ZOOM;
}

/**
 * 맥 줄 단위 마우스 휠 사건인지(크기가 `MAC_LINE_TICK_PX`의 정확한 정수배). 트랙패드 값(8, 12.5 …)은 정수배에서 조금 어긋난다.
 * @param {number} dy
 */
export function isMacLineTick(dy) {
  const a = Math.abs(dy);
  const k = Math.round(a / MAC_LINE_TICK_PX);
  return k >= 1 && Math.abs(a - k * MAC_LINE_TICK_PX) < 1e-6;
}

/**
 * DOM 휠 사건 → 확대 칸. 부호는 Alt+2 `ZoomInput` 규약: 음수 = 위로 굴림 = 더 확대, 양수 = 덜 확대.
 * `discrete`(마우스 휠 칸)이면 Alt+2 `ZoomInput::Wheel`처럼 사건 하나가 적어도 한 칸이고 0.1 격자에 선다.
 * 아니면(트랙패드·고해상도 휠) `ZoomInput::Scroll`처럼 칸의 소수배로 연속 배율이 된다 — 작은 델타도 버리지 않는다.
 * @param {{ deltaY: number, deltaMode?: number, wheelDeltaY?: number }} e
 * @param {'windows' | 'macos'} platform
 * @param {{ recentLineTickSign?: number }} [hint]  맥: 방금(같은 방향) 줄 단위 휠 칸을 봤으면 그 부호 — `createWheelReader`가 채운다
 * @returns {{ notches: number, discrete: boolean } | null}
 */
export function wheelNotches(e, platform, hint = {}) {
  const dy = e?.deltaY;
  if (typeof dy !== 'number' || !Number.isFinite(dy) || dy === 0) return null;
  const sign = dy < 0 ? -1 : 1;
  const mode = e.deltaMode ?? 0;
  if (mode === 1) {
    // DOM_DELTA_LINE(웹뷰 밖 엔진 대비): Windows 한 칸 = 기본 3줄, 맥은 한 줄 = 한 칸.
    const linesPerNotch = platform === 'macos' ? 1 : 3;
    return { notches: sign * Math.max(1, Math.round(Math.abs(dy) / linesPerNotch)), discrete: true };
  }
  if (mode === 2) return { notches: sign * Math.max(1, Math.round(Math.abs(dy))), discrete: true };
  if (platform === 'macos') {
    // Alt+2(CGEventTap)는 줄 단위 휠이면 정수 줄 수(천천히 한 칸 = 1)를 칸으로 쓴다 — 웹뷰에서는 고정소수 0.1줄 × 40 px로 온다.
    const sticky = hint.recentLineTickSign === sign && Math.abs(dy) >= MAC_LINE_TICK_PX - 1e-6;
    if (sticky || isMacLineTick(dy)) return { notches: sign * Math.max(1, Math.round(Math.abs(dy) / MAC_LINE_PX)), discrete: true };
    return { notches: dy / MAC_POINTS_PER_NOTCH, discrete: false };
  }
  // Windows: 웹뷰 wheelDeltaY(한 칸 = 120, 스크롤 줄 수·화면 배율과 무관)가 120의 정수배면 마우스 휠 칸(Alt+2 `wheel_steps`와 같은 단위).
  const wd = /** @type {any} */ (e).wheelDeltaY;
  if (typeof wd === 'number' && Number.isFinite(wd) && wd !== 0 && Math.sign(wd) === -sign) {
    const n = Math.abs(wd) / WIN_WHEEL_NOTCH;
    if (Number.isInteger(n)) return { notches: sign * n, discrete: true };
  }
  const n = Math.abs(dy) / WIN_PX_PER_NOTCH;
  if (n >= 0.5) return { notches: sign * Math.max(1, Math.round(n)), discrete: true };
  return { notches: dy / WIN_PX_PER_NOTCH, discrete: false };
}

/**
 * 사건 시각을 기억하는 휠 읽개: 맥 줄 단위 휠 칸 뒤 `MAC_LINE_TICK_STICKY_MS` 안의 같은 방향 사건은 휠 칸으로 읽는다.
 * 시각(`t`, ms)이 없으면 `wheelNotches`와 같다. 판서·캡처 범위·캡처 주석 휠이 모두 이것으로 칸을 판정한다.
 * @param {'windows' | 'macos' | (() => 'windows' | 'macos')} platform  고정값, 또는 화면이 나중에 플랫폼을 알게 되면 읽을 때마다 묻는 함수
 */
export function createWheelReader(platform) {
  const platformOf = typeof platform === 'function' ? platform : () => platform;
  let tickAt = Number.NEGATIVE_INFINITY;
  let tickSign = 0;
  return {
    /**
     * @param {{ deltaY: number, deltaMode?: number, wheelDeltaY?: number }} e
     * @param {number} [t]
     */
    read(e, t) {
      const platform = platformOf() === 'macos' ? 'macos' : 'windows';
      const timed = typeof t === 'number' && Number.isFinite(t);
      const recent = platform === 'macos' && timed && t >= tickAt && t - tickAt <= MAC_LINE_TICK_STICKY_MS;
      const w = wheelNotches(e, platform, { recentLineTickSign: recent ? tickSign : 0 });
      if (!w || platform !== 'macos') return w;
      if (w.discrete && timed && (e.deltaMode ?? 0) === 0) {
        tickAt = /** @type {number} */ (t);
        tickSign = Math.sign(w.notches);
      } else if (!w.discrete) {
        tickAt = Number.NEGATIVE_INFINITY;
        tickSign = 0;
      }
      return w;
    },
  };
}

/**
 * 휠 `notches`칸 뒤의 목표 배율(Rust `wheel_target`). 한 칸 = 정확히 0.1×(1.0× ~ 8.0×).
 * `snap`(마우스 휠 칸)이면 0.1 격자 위에 서고, 아니면 `0.1 × notches`만큼 연속으로 옮긴다.
 * @param {number} current  지금 목표 배율(애니메이션 중이면 화면 배율이 아니라 목표)
 * @param {number} notches  음수 = 더 확대
 * @param {boolean} snap
 */
export function wheelTargetScale(current, notches, snap) {
  const cur = clampScale(current);
  if (!Number.isFinite(notches) || notches === 0) return cur;
  if (snap) {
    const tenths = cur * 10;
    const n = Math.max(1, Math.round(Math.abs(notches)));
    const next = notches < 0 ? Math.floor(tenths + 1e-6) + n : Math.ceil(tenths - 1e-6) - n;
    return clamp(Math.round(next), MIN_TENTHS, MAX_TENTHS) / 10;
  }
  return clampScale(cur - notches * ZOOM_STEP);
}

/**
 * 다음 프레임 배율: Rust `advance_scale`과 같은 로그 공간 지수 감쇠, 프레임 빈도와 무관.
 * 판서는 이번 프레임 진행 전의 거리가 충분히 작을 때만 목표에 붙여 끝 튐을 제한한다.
 * @param {number} scale  지금 화면 배율
 * @param {number} target  목표 배율
 * @param {number} dtSec  지난 프레임과의 간격(초)
 * @param {number} [snap] 로그 거리 종료 문턱. 판서는 화면 크기에 맞춰 더 작게 준다.
 */
export function advanceScale(scale, target, dtSec, snap = ZOOM_SCALE_SNAP) {
  if (Math.abs(scale - target) < EPS) return target;
  const now = Math.log(scale);
  const goal = Math.log(target);
  if (Math.abs(goal - now) < snap) return target;
  const dt = Number.isFinite(dtSec) ? clamp(dtSec, 0, ZOOM_MAX_DT_SEC) : 0;
  const a = 1 - Math.pow(1 - ZOOM_SCALE_ALPHA, dt * 60);
  const l = now + (goal - now) * a;
  // 프레임 진행 뒤 남은 거리로 판정하면 이번 프레임 이동 + 잔여 거리를 합쳐 문턱보다 크게 튄다.
  return Math.exp(l);
}

/**
 * 고정점에서 가장 먼 화면 모서리도 반 물리 픽셀 이내일 때만 목표에 붙인다.
 * @param {{ w: number, h: number }} viewport
 * @param {{ x: number, y: number }} pivot
 * @param {number} pixelRatio
 */
export function viewportScaleSnap(viewport, pivot, pixelRatio) {
  const radius = Math.hypot(
    Math.max(Math.abs(pivot.x), Math.abs(viewport.w - pivot.x)),
    Math.max(Math.abs(pivot.y), Math.abs(viewport.h - pivot.y)),
  ) * Math.max(1, pixelRatio);
  return Math.min(ZOOM_SCALE_SNAP, Math.log1p(ZOOM_SNAP_PHYS_PX / Math.max(1, radius)));
}
