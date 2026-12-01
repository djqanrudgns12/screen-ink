/**
 * 숫자 스텝퍼(− / 직접 입력 / +) 순수 계산·검증 도우미.
 * 부동소수점 오차 없이 `step` 격자와 `[min, max]` 범위를 보장한다.
 */

/**
 * `step`의 소수 자릿수를 구한다(예: `0.1` → `1`, `1` → `0`, `0.25` → `2`).
 * @param {number} step
 * @returns {number}
 */
export function decimalsForStep(step) {
  if (!Number.isFinite(step) || step <= 0) return 0;
  const s = String(step).toLowerCase();
  if (s.includes('e-')) {
    const [, exp] = s.split('e-');
    return Math.min(6, Math.max(0, Number.parseInt(exp, 10) || 0));
  }
  const dot = s.indexOf('.');
  return dot === -1 ? 0 : Math.min(6, s.length - dot - 1);
}

/**
 * 값을 `[min, max]`와 `step` 격자로 정규화한다.
 * @param {number} value
 * @param {{ min: number, max: number, step?: number, fallback?: number }} opts
 * @returns {number}
 */
export function quantizeStep(value, opts) {
  const step = Number.isFinite(opts.step) && opts.step > 0 ? opts.step : 1;
  const decimals = Math.max(decimalsForStep(step), decimalsForStep(opts.min), decimalsForStep(opts.max));
  const factor = 10 ** decimals;
  const minInt = Math.round(opts.min * factor);
  const maxInt = Math.round(opts.max * factor);
  const lo = Math.min(minInt, maxInt);
  const hi = Math.max(minInt, maxInt);
  const stepInt = Math.max(1, Math.round(step * factor));
  const raw = Number.isFinite(value) ? value : (Number.isFinite(opts.fallback) ? opts.fallback : opts.min);
  const rawInt = Math.round(raw * factor);
  const clamped = Math.min(hi, Math.max(lo, rawInt));
  const steps = Math.round((clamped - lo) / stepInt);
  const snapped = Math.min(hi, Math.max(lo, lo + steps * stepInt));
  return snapped / factor;
}

/**
 * 현재 값에서 `deltaSteps`칸만큼 증감한다(`+1` 증가, `-1` 감소).
 * @param {number} current
 * @param {number} deltaSteps
 * @param {{ min: number, max: number, step?: number, fallback?: number }} opts
 * @returns {number}
 */
export function stepValue(current, deltaSteps, opts) {
  const step = Number.isFinite(opts.step) && opts.step > 0 ? opts.step : 1;
  const base = quantizeStep(current, opts);
  const delta = Number.isFinite(deltaSteps) ? deltaSteps : 0;
  return quantizeStep(base + delta * step, opts);
}

/**
 * 사용자가 직접 입력한 문자열을 파싱해 `[min, max]`·`step` 격자로 정규화한다.
 * 앞뒤 `×`/`x` 기호와 쉼표 소수점을 허용하며, 숫자가 아니면 직전 정상값(`fallback`)으로 되돌린다.
 * @param {string} raw
 * @param {{ min: number, max: number, step?: number, fallback?: number }} opts
 * @returns {{ valid: boolean, clamped: boolean, value: number }}
 */
export function parseStepperInput(raw, opts) {
  const fallbackVal = quantizeStep(Number.isFinite(opts.fallback) ? opts.fallback : opts.min, opts);
  if (typeof raw !== 'string') {
    return { valid: false, clamped: false, value: fallbackVal };
  }
  const cleaned = raw
    .trim()
    .replace(/^[×xX]\s*/, '')
    .replace(/\s*[×xX]$/, '')
    .replace(',', '.');
  if (!/^[-+]?(?:\d+\.?\d*|\.\d+)$/.test(cleaned)) {
    return { valid: false, clamped: false, value: fallbackVal };
  }
  const num = Number(cleaned);
  if (!Number.isFinite(num)) {
    return { valid: false, clamped: false, value: fallbackVal };
  }
  const lo = Math.min(opts.min, opts.max);
  const hi = Math.max(opts.min, opts.max);
  const clamped = num < lo - 1e-9 || num > hi + 1e-9;
  const value = quantizeStep(num, opts);
  return { valid: true, clamped, value };
}

/**
 * 표시용 숫자 문자열과 접미사를 만든다.
 * @param {number} value
 * @param {{ step?: number, decimals?: number, suffix?: string }} [opts]
 * @returns {{ number: string, suffix: string, text: string }}
 */
export function formatStepperValue(value, opts = {}) {
  const step = opts.step ?? 1;
  const decimals = Number.isInteger(opts.decimals) ? opts.decimals : decimalsForStep(step);
  const suffix = opts.suffix ?? '';
  const numStr = Number.isFinite(value) ? Number(value).toFixed(decimals) : '0';
  return { number: numStr, suffix, text: `${numStr}${suffix}` };
}
