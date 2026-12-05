// 첫 실행 카드 5장(R2-ONB) 및 일반 탭 점검 묶음(R2-ONB-6) 순수 모델
import { hasGlobalFKeys } from './fkeyVerify.js';

export const ONBOARDING_STEP_COUNT = 5;

export const WIZARD_STEP_COUNT = 6;

/** @type {readonly string[]} */
export const WIZARD_STEPS = Object.freeze(['welcome', 'capture', 'teach', 'tools', 'shortcuts', 'ready']);

/** @type {readonly string[]} */
export const WIZARD_KEY_SLOTS = Object.freeze(['region', 'window', 'record', 'draw', 'zoom', 'board', 'pin', 'timer']);

/** @type {readonly string[]} */
export const WIZARD_BOARD_IDS = Object.freeze(['white-dot', 'green-chalk', 'black-slate', 'paper-grid', 'blue-dot']);

/** @type {readonly string[]} */
export const WIZARD_PIN_THEMES = Object.freeze([
  'frosted-tahoe',
  'obsidian-glass',
  'butter-note',
  'studio-window',
  'sage-botanical',
  'lavender-mist',
]);

/** @type {readonly string[]} */
export const WIZARD_TIMER_FACES = Object.freeze(['aperture', 'flip', 'vernier', 'swiss']);

/**
 * 시작 마법사(6장)를 열 때 처음 보여 줄 카드 번호(0~5)를 정한다.
 * - `initialStep` 인자(URL `?step=`)가 0~5면 우선 사용
 * - 다시 열기(`replay`) 모드면 0부터 시작
 * - 그 외(예: macOS 권한 재시작 1회 복귀)는 저장된 `onboarding.step`을 0~5로 안전하게 잘라 쓴다.
 * @param {any} state
 * @param {{ initialStep?: number | null, replay?: boolean }} [opts]
 * @returns {number}
 */
export function resolveWizardInitialStep(state, opts = {}) {
  const explicit = Number(opts?.initialStep);
  if (opts?.initialStep != null && Number.isFinite(explicit)) {
    return Math.max(0, Math.min(WIZARD_STEP_COUNT - 1, Math.trunc(explicit)));
  }
  if (opts?.replay) return 0;
  const raw = Number(state?.settings?.['onboarding.step'] ?? 0);
  if (!Number.isFinite(raw)) return 0;
  return Math.max(0, Math.min(WIZARD_STEP_COUNT - 1, Math.trunc(raw)));
}

/**
 * 카드 6("준비 완료") 오른쪽에 띄울 내 설정 요약 목록(클릭 시 해당 카드로 점프).
 * @param {any} state
 * @returns {Array<{ id: string, stepIndex: number, ok: boolean, valueType: string, meta?: any }>}
 */
export function buildWizardRecap(state) {
  const s = state?.settings ?? {};
  const platform = state?.platform ?? 'windows';
  const perms = state?.permissions;
  const conflicts = Number(state?.conflicts?.count ?? 0);
  const permsOk = platform !== 'macos' || Boolean(perms?.screen && perms?.accessibility);
  return [
    {
      id: 'welcome',
      stepIndex: 0,
      ok: true,
      valueType: 'welcome',
      meta: {
        lang: s['general.lang'] ?? 'ko',
        theme: s['general.theme'] ?? 'system',
        autostart: Boolean(s['general.autostart']),
      },
    },
    {
      id: 'capture',
      stepIndex: 1,
      ok: true,
      valueType: 'capture',
      meta: {
        result: s['capture.result'] ?? 'copy',
        element: Boolean(s['capture.element']),
        recQuality: s['record.quality'] ?? 'standard',
      },
    },
    {
      id: 'teach',
      stepIndex: 2,
      ok: permsOk,
      valueType: 'teach',
      meta: {
        board: s['board.defaultTemplate'] ?? 'white-dot',
        crispText: Boolean(s['zoom.crispText']),
      },
    },
    {
      id: 'tools',
      stepIndex: 3,
      ok: true,
      valueType: 'tools',
      meta: {
        pinTheme: s['pin.theme'] ?? 'frosted-tahoe',
        timerFace: s['timer.defaultFace'] ?? 'aperture',
        timerDuration: Number(s['timer.defaultDurationSec'] ?? 300),
      },
    },
    {
      id: 'shortcuts',
      stepIndex: 4,
      ok: conflicts === 0,
      valueType: 'shortcuts',
      meta: { conflicts },
    },
  ];
}

/** @type {readonly string[]} */
export const MAC_STEPS = ['welcome', 'permScreen', 'permAx', 'keys', 'ready'];

/** @type {readonly string[]} */
export const WIN_STEPS = ['welcome', 'conflicts', 'autostart', 'keys', 'ready'];

/**
 * OS별 5장 카드 id 배열을 돌려준다.
 * @param {'macos' | 'windows' | string | undefined} platform
 */
export function getOnboardingSteps(platform) {
  return platform === 'macos' ? MAC_STEPS : WIN_STEPS;
}

/**
 * 첫 실행을 열 때 시작할 카드 번호(0~4)를 결정한다(R2-ONB-3, R2-ONB-7).
 * - 맥에서 권한이 풀렸으면(revoked) 해당 권한 카드부터 다시 띄운다.
 * - 그 외에는 저장된 `onboarding.step`(0~4)을 안전하게 0~4 정수로 잘라 쓴다.
 * @param {any} state
 * @returns {number}
 */
export function resolveInitialStep(state) {
  const platform = state?.platform ?? 'windows';
  const perms = state?.permissions;
  if (platform === 'macos' && perms) {
    if (perms.screenRevoked && !perms.screen) return 1;
    if (perms.accessibilityRevoked && !perms.accessibility) return 2;
  }
  const raw = Number(state?.settings?.['onboarding.step'] ?? 0);
  if (!Number.isFinite(raw)) return 0;
  return Math.max(0, Math.min(ONBOARDING_STEP_COUNT - 1, Math.trunc(raw)));
}

/**
 * 현재 카드에서 [다음]으로 넘어갈 수 있는지 판정한다(R2-ONB-4).
 * - 맥 1번(화면 기록)·2번(손쉬운 사용)은 권한이 켜졌거나 "나중에 할게요"를 확인했을 때만 통과.
 * @param {number} stepIndex
 * @param {'macos' | 'windows' | string | undefined} platform
 * @param {{ screen?: boolean, accessibility?: boolean } | null | undefined} permissions
 * @param {boolean} [skipped=false]
 * @returns {boolean}
 */
export function canAdvanceStep(stepIndex, platform, permissions, skipped = false) {
  if (platform !== 'macos') return true;
  if (stepIndex === 1) return Boolean(skipped || permissions?.screen);
  if (stepIndex === 2) return Boolean(skipped || permissions?.accessibility);
  return true;
}

/**
 * 아래 점 표시 클릭 등으로 특정 카드 번호로 점프할 수 있는지 확인한다.
 * - 뒤로 가는 것은 항상 허용, 앞으로 가는 것은 앞선 필수 카드들이 통과 가능할 때만 허용.
 * @param {number} targetIndex
 * @param {number} currentIndex
 * @param {'macos' | 'windows' | string | undefined} platform
 * @param {{ screen?: boolean, accessibility?: boolean } | null | undefined} permissions
 * @param {boolean} [skipped=false]
 * @returns {boolean}
 */
export function canJumpToStep(targetIndex, currentIndex, platform, permissions, skipped = false) {
  if (!Number.isInteger(targetIndex) || targetIndex < 0 || targetIndex >= ONBOARDING_STEP_COUNT) {
    return false;
  }
  if (targetIndex <= currentIndex) return true;
  for (let i = 0; i < targetIndex; i += 1) {
    if (!canAdvanceStep(i, platform, permissions, skipped)) return false;
  }
  return true;
}

/**
 * 설정 › 일반 › 점검 묶음의 항목과 한 줄 요약 상태를 만든다(R2-ONB-6).
 * @param {any} state
 * @param {{ screenAsked?: boolean }} [opts]
 */
/**
 * 녹화 마이크 권한 항목(맥·Windows 공통). 녹화 마이크를 켠 사람에게만 "확인 필요"로 센다.
 * status: ok(허용됨) · ask(아직 안 물음 → [허용 요청]) · off(꺼짐 → [열기]) · checking(권한 확인 중) · unsupported(이 OS에서 못 씀)
 * @param {any} state
 */
export function summarizeMicItem(state) {
  const raw = state?.microphone;
  const supportedFlag = state?.recording?.micSupported;
  /** @type {'ok' | 'ask' | 'off' | 'checking' | 'unsupported'} */
  const status = raw === 'granted'
    ? 'ok'
    : raw === 'notDetermined'
      ? 'ask'
      : raw === 'denied'
        ? 'off'
        : raw === 'unsupported' || supportedFlag === false
          ? 'unsupported'
          : supportedFlag === true || raw === null
            ? 'checking'
            : 'unsupported';
  const wanted = Boolean(state?.settings?.['record.mic']);
  return {
    id: 'mic',
    status,
    wanted,
    action: 'perm.microphone',
    isChecking: wanted && status === 'checking',
    isIssue: wanted && (status === 'ask' || status === 'off'),
  };
}

/**
 * 기능 키(F1~F3) 점검 항목 — 전역 F키를 하나라도 쓰고 있고 keyboard 상태가 내려온 경우 표시.
 * macOS 미검증·미디어 기본만 경고 이슈(issueCount)로 세고, Windows 미검증은 중립 안내로 둔다.
 * @param {any} state
 */
export function summarizeFkeyItem(state) {
  const kb = state?.keyboard;
  if (!kb || !hasGlobalFKeys(state?.shortcuts)) {
    return { id: 'fkey', visible: false, status: 'hidden', fkeyStatus: 'unknown', isIssue: false, isLogitech: false };
  }
  const fkeyStatus = kb.fkeyStatus ?? 'unknown';
  const isLogitech = kb.vendorHint === 'logitech';
  if (fkeyStatus === 'standardConfirmed') {
    return { id: 'fkey', visible: true, status: 'ok', fkeyStatus, isIssue: false, isLogitech };
  }
  if (fkeyStatus === 'macMediaDefault' || fkeyStatus === 'macThirdPartyUnverified') {
    return { id: 'fkey', visible: true, status: 'attn', fkeyStatus, isIssue: true, isLogitech };
  }
  return { id: 'fkey', visible: true, status: 'unknown', fkeyStatus, isIssue: false, isLogitech };
}

export function summarizeCheckup(state, { screenAsked = false } = {}) {
  const platform = state?.platform ?? 'windows';
  const mic = summarizeMicItem(state);
  const micIssue = mic.isIssue ? 1 : 0;
  const fkey = summarizeFkeyItem(state);
  const fkeyIssue = fkey.isIssue ? 1 : 0;
  if (platform === 'macos') {
    const perms = state?.permissions ?? {
      screen: true,
      accessibility: true,
      screenRevoked: false,
      accessibilityRevoked: false,
    };
    /** @type {'ok' | 'revoked' | 'relaunch' | 'missing'} */
    const screenStatus = perms.screen
      ? 'ok'
      : perms.screenRevoked
        ? 'revoked'
        : screenAsked
          ? 'relaunch'
          : 'missing';
    /** @type {'ok' | 'revoked' | 'missing'} */
    const axStatus = perms.accessibility
      ? 'ok'
      : perms.accessibilityRevoked
        ? 'revoked'
        : 'missing';

    const items = [
      {
        id: 'screen',
        status: screenStatus,
        action: 'perm.screen',
        canRelaunch: !perms.screen,
      },
      {
        id: 'accessibility',
        status: axStatus,
        action: 'perm.accessibility',
        canRelaunch: false,
      },
    ];
    const checking = Boolean(mic.isChecking);
    const issueCount = items.filter((item) => item.status !== 'ok').length + micIssue + fkeyIssue;
    return {
      platform: 'macos',
      items,
      mic,
      fkey,
      issueCount,
      checking,
      allOk: issueCount === 0 && !checking,
    };
  }

  const conflicts = state?.conflicts ?? { count: 0, app: undefined, combos: [] };
  const conflictCount = Number(conflicts.count ?? 0);
  const autostart = Boolean(state?.settings?.['general.autostart']);
  const autostartNotice = String(state?.autostartNotice ?? '');
  const items = [
    {
      id: 'conflicts',
      status: conflictCount > 0 ? 'warn' : 'ok',
      count: conflictCount,
      app: conflicts.app || '',
      combos: Array.isArray(conflicts.combos) ? conflicts.combos : [],
    },
    {
      id: 'autostart',
      status: autostartNotice ? 'warn' : autostart ? 'ok' : 'off',
      enabled: autostart,
      notice: autostartNotice,
    },
  ];
  const checking = Boolean(mic.isChecking);
  const issueCount = (conflictCount > 0 ? 1 : 0) + (autostartNotice ? 1 : 0) + micIssue + fkeyIssue;
  return {
    platform: 'windows',
    items,
    mic,
    fkey,
    issueCount,
    checking,
    allOk: issueCount === 0 && !checking,
  };
}

/**
 * 첫 실행 ⑤ 연습 카드의 캡처 완료 감지 상태(R2-ONB-9)를 만든다.
 * @param {number} [initialPins=0]
 */
export function createPracticeTracker(initialPins = 0) {
  return {
    sawCapture: false,
    completed: false,
    pins: Number(initialPins) || 0,
  };
}

/**
 * 클라이언트 구독 이벤트(`state` · `island` · `afterimage` · `captureToast`)로 연습 캡처 완료를 판정한다.
 * - 캡처 진입(`mode === 'capture'`) 뒤 `afterimage`·`captureToast`(모핑 제외)·결과 섬(`island.kind === 'result'`)이 오거나
 *   핀 개수(`pins`)가 늘어나면 완료로 본다.
 * - F2 빠른 캡처(`Idle → captureToast`)도 완료로 본다.
 * - 캡처 진입 뒤 아무 결과 없이 `idle` 등으로 돌아오면 취소로 보고 대기 상태를 푼다.
 * @param {{ sawCapture: boolean, completed: boolean, pins: number }} tracker
 * @param {{ type: string, state?: any, island?: any, toast?: any }} event
 */
export function stepPracticeTracker(tracker, event) {
  if (!tracker || tracker.completed || !event) return tracker;

  if (event.type === 'afterimage') {
    return { ...tracker, sawCapture: false, completed: true };
  }

  if (event.type === 'captureToast') {
    if (event.toast && !event.toast.morphed) {
      return { ...tracker, sawCapture: false, completed: true };
    }
    return tracker;
  }

  if (event.type === 'island') {
    if (tracker.sawCapture && event.island?.kind === 'result') {
      return { ...tracker, sawCapture: false, completed: true };
    }
    return tracker;
  }

  if (event.type === 'state' && event.state) {
    const nextPins = Number(event.state.pins ?? tracker.pins) || 0;
    const modeName = event.state.mode?.mode;
    if (modeName === 'capture') {
      return { ...tracker, sawCapture: true, pins: nextPins };
    }
    if (tracker.sawCapture) {
      const pinned = nextPins > tracker.pins;
      return { ...tracker, sawCapture: false, completed: pinned, pins: nextPins };
    }
    return { ...tracker, pins: nextPins };
  }

  return tracker;
}
