import test from 'node:test';
import assert from 'node:assert/strict';
import { classifyFKeyTestEvent, getFKeyGuidance, hasGlobalFKeys, pickTestFKey } from './fkeyVerify.js';

test('hasGlobalFKeys와 pickTestFKey는 전역 F키 유무와 대표 키를 고른다', () => {
  assert.equal(hasGlobalFKeys([]), false);
  assert.equal(
    hasGlobalFKeys([
      { id: 'region', scope: 'global', combo: 'Option+Q' },
      { id: 'd-mosaic', scope: 'draw', combo: 'F1' },
    ]),
    false,
  );
  assert.equal(
    hasGlobalFKeys([
      { id: 'region', scope: 'global', combo: 'Option+Q' },
      { id: 'window', scope: 'global', combo: 'F2' },
    ]),
    true,
  );
  assert.equal(
    pickTestFKey([
      { id: 'region', scope: 'global', combo: 'Option+Q' },
      { id: 'window', scope: 'global', combo: 'F2' },
      { id: 'record', scope: 'global', combo: 'F3' },
    ]),
    'F2',
  );
  assert.equal(pickTestFKey([{ id: 'region', scope: 'global', combo: 'F1' }]), 'F1');
});

test('classifyFKeyTestEvent는 통과·Fn 동시 눌림·수식키·미디어 키·취소·기타 키를 구분한다', () => {
  assert.deepEqual(classifyFKeyTestEvent({ code: 'F1', key: 'F1' }, 'F1'), { kind: 'pass', key: 'F1' });
  assert.deepEqual(
    classifyFKeyTestEvent({ code: 'F1', key: 'F1', getModifierState: (m) => m === 'Fn' }, 'F1'),
    { kind: 'fnHeld', key: 'F1' },
  );
  assert.deepEqual(classifyFKeyTestEvent({ code: 'F1', key: 'F1', shiftKey: true }, 'F1'), {
    kind: 'modifierHeld',
    key: 'F1',
  });
  assert.deepEqual(classifyFKeyTestEvent({ code: 'AudioVolumeMute', key: 'AudioVolumeMute' }, 'F1'), {
    kind: 'media',
    key: 'AudioVolumeMute',
  });
  assert.deepEqual(classifyFKeyTestEvent({ code: 'BrightnessDown', key: 'BrightnessDown' }, 'F1'), {
    kind: 'media',
    key: 'BrightnessDown',
  });
  assert.deepEqual(classifyFKeyTestEvent({ code: 'Escape', key: 'Escape' }, 'F1'), { kind: 'cancel' });
  assert.deepEqual(classifyFKeyTestEvent({ code: 'ShiftLeft', key: 'Shift' }, 'F1'), { kind: 'ignore' });
  assert.deepEqual(classifyFKeyTestEvent({ code: 'KeyA', key: 'a' }, 'F1'), { kind: 'other', key: 'a' });
});

test('getFKeyGuidance는 OS·제조사·검증 상태별 안내와 버튼을 만든다', () => {
  const f1Rows = [{ id: 'region', scope: 'global', combo: 'F1' }];
  const noF1Rows = [{ id: 'region', scope: 'global', combo: 'Option+Q' }];

  // StandardConfirmed 또는 F키 없으면 안내 숨김
  assert.equal(
    getFKeyGuidance({ fkeyStatus: 'standardConfirmed', logiOptionsInstalled: false }, 'macos', f1Rows).shouldPrompt,
    false,
  );
  assert.equal(
    getFKeyGuidance({ fkeyStatus: 'macMediaDefault', logiOptionsInstalled: false }, 'macos', noF1Rows).shouldPrompt,
    false,
  );

  // macOS + Logitech 미검증
  const macLogi = getFKeyGuidance(
    {
      fkeyStatus: 'macThirdPartyUnverified',
      vendorHint: 'logitech',
      logiOptionsInstalled: true,
      logiOptionsRunning: true,
    },
    'macos',
    f1Rows,
  );
  assert.equal(macLogi.shouldPrompt, true);
  assert.equal(macLogi.isLogitech, true);
  assert.equal(macLogi.bannerKey, 'fkey.banner.macLogitech');
  assert.equal(macLogi.canOpenLogiApp, true);
  assert.equal(macLogi.canOpenMacSettings, true);
  assert.deepEqual(macLogi.guideKeys, [
    'fkey.guide.logitechFnEsc',
    'fkey.guide.logitechApp',
    'fkey.guide.logitechEasySwitch',
    'fkey.guide.presetHint',
  ]);

  // macOS + Apple 미디어 기본
  const macApple = getFKeyGuidance(
    { fkeyStatus: 'macMediaDefault', hasApple: true, logiOptionsInstalled: false },
    'macos',
    f1Rows,
  );
  assert.equal(macApple.bannerKey, 'fkey.banner.macMedia');
  assert.deepEqual(macApple.guideKeys, ['fkey.guide.macSettings', 'fkey.guide.presetHint']);

  // Windows 일반 (로지텍 마우스만 있어 Logi Options+가 설치·실행 중이어도 키보드 오탐 없음)
  const win = getFKeyGuidance(
    { fkeyStatus: 'unknown', logiOptionsInstalled: true, logiOptionsRunning: true },
    'windows',
    f1Rows,
  );
  assert.equal(win.shouldPrompt, true);
  assert.equal(win.isLogitech, false);
  assert.equal(win.canOpenLogiApp, false);
  assert.equal(win.canOpenMacSettings, false);
  assert.deepEqual(win.guideKeys, ['fkey.guide.winFnLock', 'fkey.guide.presetHint']);
});
