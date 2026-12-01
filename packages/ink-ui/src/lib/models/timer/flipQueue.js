// 스플릿 플립 시계 4-슬롯 180ms 3D 플립 상태 머신 및 코얼레싱 큐 (PRD §4.2 · §6)

export const FLIP_DURATION_MS = 180;
export const FLIP_SLOT_COUNT = 4;

/**
 * 단일 슬롯 상태를 만든다.
 * @param {string} ch
 */
function createSlot(ch = '0') {
  return {
    curr: String(ch),
    prev: String(ch),
    next: String(ch),
    flipping: false,
    pendingTarget: null,
    startedAtMs: 0,
    flipGen: 0,
  };
}

/**
 * 4-슬롯(`MM:SS`) 플립 큐 컨트롤러를 만든다.
 * - `.cc` 백분초는 대상에서 제외된다(상단 4슬롯만 플립).
 * - 동일 값 전환은 억제하고, 빠른 노브 역전(`59→58→59`)은 진행 중 플립 뒤 최신 목표만 코얼레싱하거나 즉시 안정화한다.
 * @param {string[]} [initialDigits=['0','5','0','0']]
 */
export function createFlipQueue(initialDigits = ['0', '5', '0', '0']) {
  const slots = Array.from({ length: FLIP_SLOT_COUNT }, (_, i) => createSlot(initialDigits[i] ?? '0'));

  function settleSlot(i) {
    const s = slots[i];
    if (!s) return false;
    s.curr = s.next;
    s.prev = s.next;
    s.flipping = false;
    const queued = s.pendingTarget;
    s.pendingTarget = null;
    return queued !== null && queued !== s.curr ? queued : null;
  }

  /**
   * 완료 시각이 지난 슬롯들을 순차 정산하고 대기 중인 코얼레싱 목표가 있으면 다음 플립을 시작한다.
   * @param {number} nowMs
   * @returns {boolean} 상태 변화 여부
   */
  function tick(nowMs) {
    let changed = false;
    for (let i = 0; i < slots.length; i += 1) {
      const s = slots[i];
      if (!s.flipping) continue;
      if (nowMs - s.startedAtMs >= FLIP_DURATION_MS) {
        const queuedTarget = settleSlot(i);
        changed = true;
        if (queuedTarget) {
          s.prev = s.curr;
          s.next = queuedTarget;
          s.curr = queuedTarget;
          s.flipping = true;
          s.startedAtMs = nowMs;
          s.flipGen += 1;
        }
      }
    }
    return changed;
  }

  /**
   * 목표 4자리 숫자 배열(`[m1, m2, s1, s2]`)을 반영한다.
   * @param {string[]} targetDigits
   * @param {number} nowMs
   * @param {{ immediate?: boolean }} [opts]
   * @returns {boolean} 상태 변화 여부
   */
  function updateDigits(targetDigits, nowMs, opts = {}) {
    const immediate = Boolean(opts.immediate);
    let changed = tick(nowMs);

    for (let i = 0; i < FLIP_SLOT_COUNT; i += 1) {
      const target = String(targetDigits[i] ?? '0');
      const s = slots[i];

      if (immediate) {
        if (s.curr !== target || s.flipping || s.pendingTarget !== null || s.prev !== target || s.next !== target) {
          s.curr = target;
          s.prev = target;
          s.next = target;
          s.flipping = false;
          s.pendingTarget = null;
          changed = true;
        }
        continue;
      }

      if (!s.flipping) {
        if (s.curr === target) continue; // 동값 전환 억제
        s.prev = s.curr;
        s.next = target;
        s.curr = target;
        s.flipping = true;
        s.startedAtMs = nowMs;
        s.pendingTarget = null;
        s.flipGen += 1;
        changed = true;
      } else {
        // 진행 중 역전/연속 조작 코얼레싱: 최종 목표 1개만 유지
        if (target === s.next) {
          // 이전 반동에서 현재 플립 목표로 되돌아온 경우 대기 목표 취소
          if (s.pendingTarget !== null) {
            s.pendingTarget = null;
            changed = true;
          }
        } else if (s.pendingTarget !== target) {
          s.pendingTarget = target;
          changed = true;
        }
      }
    }
    return changed;
  }

  /**
   * 일시정지·리셋·탭 전환·축소 모션 전환 시 모든 진행 중 플립을 즉시 취소하고 현재 숫자로 안정화한다.
   * @param {string[]} [targetDigits]
   */
  function cancelAll(targetDigits) {
    let changed = false;
    for (let i = 0; i < FLIP_SLOT_COUNT; i += 1) {
      const s = slots[i];
      const finalDigit = targetDigits ? String(targetDigits[i] ?? s.next) : s.next;
      if (s.flipping || s.pendingTarget !== null || s.curr !== finalDigit || s.prev !== finalDigit || s.next !== finalDigit) {
        s.curr = finalDigit;
        s.prev = finalDigit;
        s.next = finalDigit;
        s.flipping = false;
        s.pendingTarget = null;
        changed = true;
      }
    }
    return changed;
  }

  /**
   * 렌더링용 불변 스냅숏 배열을 반환한다.
   */
  function snapshot() {
    return slots.map((s) => ({ ...s }));
  }

  return {
    tick,
    updateDigits,
    cancelAll,
    snapshot,
  };
}
