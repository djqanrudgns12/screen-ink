import test from 'node:test';
import assert from 'node:assert/strict';
import {
  ONBOARDING_STEP_COUNT,
  WIZARD_BOARD_IDS,
  WIZARD_KEY_SLOTS,
  WIZARD_PIN_THEMES,
  WIZARD_STEP_COUNT,
  WIZARD_STEPS,
  WIZARD_TIMER_FACES,
  buildWizardRecap,
  canAdvanceStep,
  canJumpToStep,
  createPracticeTracker,
  getOnboardingSteps,
  resolveInitialStep,
  resolveWizardInitialStep,
  stepPracticeTracker,
  summarizeCheckup,
} from './onboarding.js';

test('맥과 Windows는 서로 다른 카드 구성을 가지지만 모두 5장이다', () => {
  const mac = getOnboardingSteps('macos');
  const win = getOnboardingSteps('windows');
  assert.equal(mac.length, ONBOARDING_STEP_COUNT);
  assert.equal(win.length, ONBOARDING_STEP_COUNT);
  assert.deepEqual([...mac], ['welcome', 'permScreen', 'permAx', 'keys', 'ready']);
  assert.deepEqual([...win], ['welcome', 'conflicts', 'autostart', 'keys', 'ready']);
});

test('시작 카드 번호는 풀린 권한을 우선하고 onboarding.step을 0~4로 제한한다', () => {
  assert.equal(
    resolveInitialStep({
      platform: 'macos',
      permissions: { screen: false, accessibility: true, screenRevoked: true, accessibilityRevoked: false },
      settings: { 'onboarding.step': 4 },
    }),
    1,
  );
  assert.equal(
    resolveInitialStep({
      platform: 'macos',
      permissions: { screen: true, accessibility: false, screenRevoked: false, accessibilityRevoked: true },
      settings: { 'onboarding.step': 4 },
    }),
    2,
  );
  assert.equal(
    resolveInitialStep({
      platform: 'macos',
      permissions: { screen: true, accessibility: true, screenRevoked: false, accessibilityRevoked: false },
      settings: { 'onboarding.step': 3 },
    }),
    3,
  );
  assert.equal(resolveInitialStep({ platform: 'windows', settings: { 'onboarding.step': 99 } }), 4);
  assert.equal(resolveInitialStep({ platform: 'windows', settings: { 'onboarding.step': -2 } }), 0);
});

test('맥 권한 카드는 권한이 켜지거나 나중에 할게요를 확인해야 다음으로 간다', () => {
  const off = { screen: false, accessibility: false };
  assert.equal(canAdvanceStep(0, 'macos', off, false), true);
  assert.equal(canAdvanceStep(1, 'macos', off, false), false);
  assert.equal(canAdvanceStep(2, 'macos', off, false), false);
  assert.equal(canAdvanceStep(1, 'macos', { screen: true, accessibility: false }, false), true);
  assert.equal(canAdvanceStep(2, 'macos', { screen: true, accessibility: false }, true), true);
  assert.equal(canAdvanceStep(1, 'windows', undefined, false), true);
});

test('점 표시 점프는 뒤로 가기는 항상 허용하고, 앞서는 필수 카드를 건너뛰지 못한다', () => {
  const onlyScreen = { screen: true, accessibility: false };
  assert.equal(canJumpToStep(0, 2, 'macos', onlyScreen, false), true);
  assert.equal(canJumpToStep(2, 1, 'macos', onlyScreen, false), true);
  assert.equal(canJumpToStep(3, 1, 'macos', onlyScreen, false), false);
  assert.equal(canJumpToStep(4, 1, 'macos', onlyScreen, true), true);
  assert.equal(canJumpToStep(5, 1, 'windows', undefined, false), false);
});

test('설정 일반 점검 요약은 맥 권한 상태와 Windows 겹침·시작 상태를 계산한다', () => {
  const macRelaunch = summarizeCheckup(
    {
      platform: 'macos',
      permissions: { screen: false, accessibility: true, screenRevoked: false, accessibilityRevoked: false },
    },
    { screenAsked: true },
  );
  assert.equal(macRelaunch.allOk, false);
  assert.equal(macRelaunch.issueCount, 1);
  assert.equal(macRelaunch.items[0].status, 'relaunch');
  assert.equal(macRelaunch.items[1].status, 'ok');

  const winWarn = summarizeCheckup({
    platform: 'windows',
    conflicts: { count: 2, app: 'Snipaste', combos: ['F1', 'F3'] },
    settings: { 'general.autostart': false },
  });
  assert.equal(winWarn.allOk, false);
  assert.equal(winWarn.issueCount, 1);
  assert.equal(winWarn.items[0].status, 'warn');
  assert.equal(winWarn.items[1].status, 'off');
});

test('권한 점검 마이크 줄은 두 OS 모두 상태를 보이고, 녹화 마이크를 켠 사람에게만 확인 필요로 센다', () => {
  const ask = summarizeCheckup({
    platform: 'macos',
    permissions: { screen: true, accessibility: true, screenRevoked: false, accessibilityRevoked: false },
    microphone: 'notDetermined',
    settings: { 'record.mic': true },
  });
  assert.equal(ask.mic.status, 'ask');
  assert.equal(ask.mic.isIssue, true);
  assert.equal(ask.issueCount, 1);
  assert.equal(ask.allOk, false);

  const offButNotWanted = summarizeCheckup({
    platform: 'macos',
    permissions: { screen: true, accessibility: true, screenRevoked: false, accessibilityRevoked: false },
    microphone: 'denied',
    settings: { 'record.mic': false },
  });
  assert.equal(offButNotWanted.mic.status, 'off');
  assert.equal(offButNotWanted.mic.isIssue, false, '녹화 마이크를 안 쓰면 문제로 세지 않는다');
  assert.equal(offButNotWanted.allOk, true);

  const winOk = summarizeCheckup({ platform: 'windows', microphone: 'granted', settings: { 'general.autostart': true, 'record.mic': true } });
  assert.equal(winOk.mic.status, 'ok');
  assert.equal(winOk.allOk, true);

  const unknown = summarizeCheckup({ platform: 'windows', settings: { 'general.autostart': true } });
  assert.equal(unknown.mic.status, 'unsupported', '상태가 없으면(구판 Rust) 줄을 숨긴다');

  const winCheckingWithNull = summarizeCheckup({
    platform: 'windows',
    microphone: null,
    settings: { 'general.autostart': true, 'record.mic': true },
  });
  assert.equal(winCheckingWithNull.mic.status, 'checking');
  assert.equal(winCheckingWithNull.checking, true);
  assert.equal(winCheckingWithNull.allOk, false, '마이크 설정이 켜져 있고 확인 중이면 모두 정상으로 표시하면 안 된다');

  const winCheckingWithSupportFlag = summarizeCheckup({
    platform: 'windows',
    recording: { micSupported: true },
    microphone: undefined,
    settings: { 'general.autostart': true, 'record.mic': true },
  });
  assert.equal(winCheckingWithSupportFlag.mic.status, 'checking');
  assert.equal(winCheckingWithSupportFlag.allOk, false);

  const winCheckingNotWanted = summarizeCheckup({
    platform: 'windows',
    microphone: null,
    settings: { 'general.autostart': true, 'record.mic': false },
  });
  assert.equal(winCheckingNotWanted.mic.status, 'checking');
  assert.equal(winCheckingNotWanted.checking, false);
  assert.equal(winCheckingNotWanted.allOk, true);

  const unsupportedExplicit = summarizeCheckup({
    platform: 'windows',
    recording: { micSupported: false },
    microphone: null,
    settings: { 'general.autostart': true, 'record.mic': true },
  });
  assert.equal(unsupportedExplicit.mic.status, 'unsupported');
  assert.equal(unsupportedExplicit.allOk, true);
});

test('첫 실행 연습 카드 추적기는 캡처 진입 뒤 결과/잔상/핀 증가 시 완료로 판정하고 취소는 미완료로 둔다', () => {
  // 1) 진입 → afterimage 이벤트로 완료
  let t = createPracticeTracker(0);
  t = stepPracticeTracker(t, { type: 'state', state: { mode: { mode: 'capture' }, pins: 0 } });
  assert.equal(t.sawCapture, true);
  assert.equal(t.completed, false);
  t = stepPracticeTracker(t, { type: 'afterimage', afterimage: { session: 1 } });
  assert.equal(t.completed, true);

  // 2) 진입 → 결과 섬(result) 이벤트로 완료
  let t2 = createPracticeTracker(0);
  t2 = stepPracticeTracker(t2, { type: 'state', state: { mode: { mode: 'capture' }, pins: 0 } });
  t2 = stepPracticeTracker(t2, { type: 'island', island: { kind: 'result', text: '복사했어요' } });
  assert.equal(t2.completed, true);

  // 3) 진입 → 취소(idle 복귀) 시 완료되지 않음
  let t3 = createPracticeTracker(0);
  t3 = stepPracticeTracker(t3, { type: 'state', state: { mode: { mode: 'capture' }, pins: 0 } });
  t3 = stepPracticeTracker(t3, { type: 'state', state: { mode: { mode: 'idle' }, pins: 0 } });
  assert.equal(t3.completed, false);
  assert.equal(t3.sawCapture, false);

  // 4) 진입 → 핀 추가로 완료
  let t4 = createPracticeTracker(1);
  t4 = stepPracticeTracker(t4, { type: 'state', state: { mode: { mode: 'capture' }, pins: 1 } });
  t4 = stepPracticeTracker(t4, { type: 'state', state: { mode: { mode: 'idle' }, pins: 2 } });
  assert.equal(t4.completed, true);

  // 5) captureToast 신규 완료 이벤트(F1·F2 공통)로 완료, 모핑·null은 무시
  let t5 = createPracticeTracker(0);
  t5 = stepPracticeTracker(t5, { type: 'captureToast', toast: null });
  assert.equal(t5.completed, false);
  t5 = stepPracticeTracker(t5, { type: 'captureToast', toast: { id: 1, morphed: true } });
  assert.equal(t5.completed, false);
  t5 = stepPracticeTracker(t5, { type: 'captureToast', toast: { id: 2, morphed: false, source: 'quickScreen' } });
  assert.equal(t5.completed, true);
});

test('기능 키 점검 요약은 전역 F키와 키보드 상태에 따라 표시·이슈 수를 계산한다', () => {
  const f1Rows = [{ id: 'region', scope: 'global', combo: 'F1' }];
  const noF1Rows = [{ id: 'region', scope: 'global', combo: 'Option+Q' }];

  const macUnverified = summarizeCheckup({
    platform: 'macos',
    permissions: { screen: true, accessibility: true, screenRevoked: false, accessibilityRevoked: false },
    keyboard: { fkeyStatus: 'macThirdPartyUnverified', vendorHint: 'logitech' },
    shortcuts: f1Rows,
  });
  assert.equal(macUnverified.fkey.visible, true);
  assert.equal(macUnverified.fkey.status, 'attn');
  assert.equal(macUnverified.fkey.isLogitech, true);
  assert.equal(macUnverified.issueCount, 1);

  const macConfirmed = summarizeCheckup({
    platform: 'macos',
    permissions: { screen: true, accessibility: true, screenRevoked: false, accessibilityRevoked: false },
    keyboard: { fkeyStatus: 'standardConfirmed' },
    shortcuts: f1Rows,
  });
  assert.equal(macConfirmed.fkey.visible, true);
  assert.equal(macConfirmed.fkey.status, 'ok');
  assert.equal(macConfirmed.issueCount, 0);

  const macNoFkey = summarizeCheckup({
    platform: 'macos',
    permissions: { screen: true, accessibility: true, screenRevoked: false, accessibilityRevoked: false },
    keyboard: { fkeyStatus: 'macMediaDefault' },
    shortcuts: noF1Rows,
  });
  assert.equal(macNoFkey.fkey.visible, false);
  assert.equal(macNoFkey.issueCount, 0);

  const winUnknown = summarizeCheckup({
    platform: 'windows',
    keyboard: { fkeyStatus: 'unknown' },
    shortcuts: f1Rows,
    settings: { 'general.autostart': true },
  });
  assert.equal(winUnknown.fkey.visible, true);
  assert.equal(winUnknown.fkey.status, 'unknown');
  assert.equal(winUnknown.issueCount, 0);
});

test('시작 마법사 6장 구성·초기 단계 해석·내 설정 요약 모델이 정확하다', () => {
  assert.equal(WIZARD_STEP_COUNT, 6);
  assert.deepEqual([...WIZARD_STEPS], ['welcome', 'capture', 'teach', 'tools', 'shortcuts', 'ready']);
  assert.equal(WIZARD_KEY_SLOTS.length, 8);
  assert.equal(WIZARD_BOARD_IDS.length, 5);
  assert.equal(WIZARD_PIN_THEMES.length, 6);
  assert.equal(WIZARD_TIMER_FACES.length, 4);

  assert.equal(resolveWizardInitialStep({ settings: { 'onboarding.step': 4 } }, { initialStep: 2 }), 2);
  assert.equal(resolveWizardInitialStep({ settings: { 'onboarding.step': 4 } }, { replay: true }), 0);
  assert.equal(resolveWizardInitialStep({ settings: { 'onboarding.step': 4 } }), 4);
  assert.equal(resolveWizardInitialStep({ settings: { 'onboarding.step': 99 } }), 5);
  assert.equal(resolveWizardInitialStep({ settings: { 'onboarding.step': -5 } }), 0);

  const recap = buildWizardRecap({
    platform: 'windows',
    conflicts: { count: 1 },
    settings: {
      'general.lang': 'ko',
      'general.theme': 'dark',
      'general.autostart': true,
      'capture.result': 'save',
      'capture.element': true,
      'record.quality': 'high',
      'board.defaultTemplate': 'black-slate',
      'zoom.crispText': true,
      'pin.theme': 'butter-note',
      'timer.defaultFace': 'flip',
      'timer.defaultDurationSec': 180,
    },
  });
  assert.equal(recap.length, 5);
  assert.equal(recap[0].stepIndex, 0);
  assert.equal(recap[4].ok, false);
  assert.equal(recap[4].meta.conflicts, 1);
});
