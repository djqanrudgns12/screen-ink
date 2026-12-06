import test from 'node:test';
import assert from 'node:assert/strict';
import { translate } from '../i18n/core.js';
import {
  TOAST_LEAVE_GRACE_MS,
  TOAST_MORPH_MS,
  buildCaptureToastView,
  computeResumeMs,
  formatFileBytes,
  resolveToastDurationMs,
} from './captureToast.js';

const baseEvent = (overrides = {}) => ({
  id: 1,
  kind: 'copy',
  source: 'quickScreen',
  width: 1920,
  height: 1080,
  thumbUrl: 'ink://thumb/1',
  targetFolder: 'C:\\Users\\Teacher\\Pictures\\Shookshok',
  fellBackPictures: false,
  occludedIncluded: false,
  morphed: false,
  canDraw: true,
  drawKey: 'Alt+1',
  duration: '5s',
  ...overrides,
});

test('복사 완료 상태: 주황 저장 버튼 + 다른 위치 + 그리기 버튼 + 5초 타이머', () => {
  const v = buildCaptureToastView(baseEvent(), { lang: 'ko', os: 'windows' });
  assert.equal(v.title, translate('ko', 'captureToast.title.copied'));
  assert.equal(v.subLead, translate('ko', 'captureToast.sub.askSave'));
  assert.equal(v.sizeLabel, '1920×1080');
  assert.deepEqual(v.primary, {
    label: translate('ko', 'captureToast.action.save'),
    action: 'capture.saveLast',
    tone: 'amber',
  });
  assert.deepEqual(v.secondary, {
    label: translate('ko', 'captureToast.action.saveAs'),
    action: 'capture.saveLastAs',
  });
  assert.equal(v.drawAction?.action, 'capture.toDraw');
  assert.match(v.drawAction?.title ?? '', /Alt 1/);
  assert.equal(v.durationMs, 5000);
  assert.equal(v.showProgress, true);
});

test('저장 완료 상태: OS별 열기 문구 + 주황 복사 제안', () => {
  const win = buildCaptureToastView(
    baseEvent({ kind: 'save', savedName: 'shot_01.png', savedPath: 'D:\\shot_01.png' }),
    { lang: 'ko', os: 'windows' },
  );
  assert.equal(win.title, translate('ko', 'captureToast.title.saved'));
  assert.equal(win.primary.tone, 'amber');
  assert.equal(win.primary.action, 'capture.copyLast');
  assert.equal(win.secondary.label, translate('ko', 'captureToast.action.reveal', {}, 'windows'));

  const mac = buildCaptureToastView(
    baseEvent({ kind: 'save', savedName: 'shot_01.png', drawKey: 'Option+1' }),
    { lang: 'ko', os: 'macos' },
  );
  assert.equal(mac.secondary.label, translate('ko', 'captureToast.action.reveal', {}, 'macos'));
  assert.match(mac.drawAction?.title ?? '', /⌥1/);
});

test('둘 다 완료 및 인플레이스 모핑 상태: 흰 반전 열기 버튼·2.5초 종료', () => {
  const both = buildCaptureToastView(
    baseEvent({ kind: 'both', savedName: 'shot_02.png', occludedIncluded: true, hex: '#FF9F0A' }),
    { lang: 'en', os: 'windows' },
  );
  assert.equal(both.title, translate('en', 'captureToast.title.both'));
  assert.equal(both.primary.tone, 'light');
  assert.equal(both.primary.action, 'capture.openLastSaved');
  assert.equal(both.secondary.action, 'capture.saveLastAs');
  assert.equal(both.occludedNote, translate('en', 'captureToast.sub.occluded'));
  assert.deepEqual(both.hexChip, { label: '#FF9F0A', action: 'capture.copyHex' });

  const morphed = buildCaptureToastView(
    baseEvent({ kind: 'save', morphed: true, savedName: 'shot_02.png', canDraw: false }),
    { lang: 'ko', os: 'windows' },
  );
  assert.equal(morphed.primary.tone, 'light');
  assert.equal(morphed.primary.action, 'capture.openLastSaved');
  assert.equal(morphed.secondary, null);
  assert.equal(morphed.drawAction, null);
  assert.equal(morphed.durationMs, TOAST_MORPH_MS);
});

test('유지 시간(stay/off/ms)과 호버 이탈 최소 1.5초 유예 계산', () => {
  assert.equal(resolveToastDurationMs(baseEvent({ duration: 'stay', morphed: true })), null);
  assert.equal(resolveToastDurationMs(baseEvent({ duration: 'off' })), 0);
  assert.equal(resolveToastDurationMs(baseEvent({ duration: '15s' })), 15000);
  assert.equal(computeResumeMs(400, 5000), TOAST_LEAVE_GRACE_MS);
  assert.equal(computeResumeMs(3200, 5000), 3200);
  assert.equal(computeResumeMs(null, null), null);
});

test('포맷 분할·실측 파일 크기·옵션 기본값 계산', () => {
  assert.equal(formatFileBytes(512), '512 B');
  assert.equal(formatFileBytes(3816), '3.7 KB');
  assert.equal(formatFileBytes(18 * 1_048_576 + 300_000), '18 MB');
  assert.equal(formatFileBytes(null), '');

  const copyView = buildCaptureToastView(
    baseEvent({ format: 'webp', quality: 'compact', scaleMode: 'logical1x', canScale1x: true }),
    { lang: 'ko', os: 'windows' },
  );
  assert.equal(copyView.showFormatSplit, true);
  assert.equal(copyView.canScale1x, true);
  assert.deepEqual(copyView.defaultOpts, { format: 'webp', quality: 'compact', scaleMode: 'logical1x' });
  assert.equal(copyView.savedSizeLabel, '');

  const saveView = buildCaptureToastView(
    baseEvent({
      kind: 'save',
      savedName: 'shot_01.jpg',
      savedBytes: 145_408,
      format: 'jpg',
      quality: 'sharp',
      scaleMode: 'native',
    }),
    { lang: 'ko', os: 'windows' },
  );
  assert.equal(saveView.showFormatSplit, false);
  assert.equal(saveView.savedSizeLabel, '142.0 KB');
  assert.equal(saveView.savedFormatTag, 'JPG');
});

test('저장 해상도 기본값은 아는 값만 넘기고 모르는 값은 원본으로', () => {
  for (const scaleMode of ['logical1x', 'half', 'max1920']) {
    const view = buildCaptureToastView(baseEvent({ scaleMode }), { lang: 'ko', os: 'windows' });
    assert.equal(view.defaultOpts.scaleMode, scaleMode);
  }
  for (const scaleMode of [undefined, 'bogus', 2]) {
    const view = buildCaptureToastView(baseEvent({ scaleMode }), { lang: 'ko', os: 'windows' });
    assert.equal(view.defaultOpts.scaleMode, 'native', String(scaleMode));
  }
});

test('미저장 상태(다른 이름으로 저장 취소·실패): 저장·다른 위치 단추로 다시 저장할 수 있다', () => {
  const v = buildCaptureToastView(baseEvent({ kind: 'unsaved' }), { lang: 'ko', os: 'macos' });
  assert.equal(v.title, translate('ko', 'captureToast.title.unsaved'));
  assert.notEqual(v.title, translate('ko', 'captureToast.title.copied'), '복사하지 않았으니 복사 완료라고 하지 않는다');
  assert.equal(v.primary.action, 'capture.saveLast');
  assert.equal(v.secondary?.action, 'capture.saveLastAs');
  assert.equal(v.showFormatSplit, true);
});
