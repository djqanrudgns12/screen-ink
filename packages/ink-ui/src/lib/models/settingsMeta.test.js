import test from 'node:test';
import assert from 'node:assert/strict';
import {
  describeSettingChange,
  formatFirstRunConflict,
  formatLocationSub,
  formatSettingValue,
  formatShapeOnHoldSub,
  parseFixedSizeInput,
} from './settingsMeta.js';

test('formats setting values into short Korean and English labels', () => {
  assert.equal(formatSettingValue('general.theme', 'dark'), '어둡게');
  assert.equal(formatSettingValue('general.theme', 'system'), '기기 설정');
  assert.equal(formatSettingValue('general.theme', 'dark', 'en'), 'Dark');
  assert.equal(formatSettingValue('general.theme', 'system', 'en'), 'System');
  assert.equal(formatSettingValue('general.textScale', 'normal'), '보통 (14px)');
  assert.equal(formatSettingValue('general.textScale', 'large'), '크게 (+2px)');
  assert.equal(formatSettingValue('general.textScale', 'large', 'en'), 'Large (+2px)');
  assert.equal(formatSettingValue('draw.width', 8), '8px');
  assert.equal(formatSettingValue('draw.shapeApply', 'suggest'), '묻고 바꾸기');
  assert.equal(formatSettingValue('draw.shapeApply', 'auto'), '바로 바꾸기');
  assert.equal(formatSettingValue('draw.shapeApply', 'suggest', 'en'), 'Ask first');
  assert.equal(formatSettingValue('record.fps', 60), '60fps');
  assert.equal(formatSettingValue('draw.startZoom', 1.75), '×1.75');
  assert.equal(formatSettingValue('zoom.startScale', 1.2), '×1.2');
  assert.equal(formatSettingValue('zoom.cursorStyle', 'brackets'), '꺾쇠');
  assert.equal(formatSettingValue('zoom.cursorStyle', 'pill', 'en'), 'Pill');
  assert.equal(formatSettingValue('zoom.shareCompat', true), '켬');
  assert.equal(formatSettingValue('record.micDevice', ''), '기본 장치');
  assert.equal(formatSettingValue('record.micDevice', '', 'en'), 'System default');
  assert.equal(formatSettingValue('record.micDevice', 'USB 마이크'), 'USB 마이크');
  assert.equal(formatSettingValue('topmost.border', 0), '끔');
  assert.equal(formatSettingValue('topmost.border', 4), '4px');
  assert.equal(formatSettingValue('capture.cursor', true), '켬');
  assert.equal(formatSettingValue('capture.cursor', false, 'en'), 'Off');
  assert.equal(formatSettingValue('telemetry.enabled', true), '켬');
  assert.equal(formatSettingValue('telemetry.enabled', false, 'en'), 'Off');
});

test('describes setting and shortcut import changes', () => {
  const shortcuts = [{ id: 'active', label: '지금 창 바로 찍기' }];
  const sChange = describeSettingChange(
    { path: 'shortcuts.active', before: 'Shift+F2', after: 'Ctrl+Alt+F2' },
    shortcuts,
  );
  assert.equal(sChange.label, '지금 창 바로 찍기');
  assert.equal(sChange.isShortcut, true);
  assert.equal(sChange.beforeCombo, 'Shift+F2');
  assert.equal(sChange.afterCombo, 'Ctrl+Alt+F2');

  const vChange = describeSettingChange(
    { path: 'draw.width', before: 4, after: 8 },
    shortcuts,
  );
  assert.equal(vChange.label, '굵기');
  assert.equal(vChange.isShortcut, false);
  assert.equal(vChange.beforeText, '4px');
  assert.equal(vChange.afterText, '8px');

  const enChange = describeSettingChange(
    { path: 'capture.magnet', before: true, after: false },
    shortcuts,
    'en',
  );
  assert.equal(enChange.label, 'Snap to edges');
  assert.equal(enChange.beforeText, 'On');
  assert.equal(enChange.afterText, 'Off');
});

test('formats settings location with store/portable/installed/app-bundle prefix and shortened path', () => {
  assert.equal(
    formatLocationSub({ path: 'C:\\Users\\Teacher\\AppData\\Roaming\\screen-ink\\settings.json', portable: false }, 26, undefined, 'windows', 'ko'),
    '설치판 · …\\screen-ink\\settings.json',
  );
  assert.equal(
    formatLocationSub({ path: '/Users/teacher/Library/Application Support/Shookshok/settings.json', portable: false }, 26, undefined, 'macos', 'ko'),
    '앱 번들 · …/Shookshok/settings.json',
  );
  assert.equal(
    formatLocationSub({ path: 'D:\\screen-ink\\data\\settings.json', portable: true }, 40, undefined, 'windows', 'ko'),
    '무설치판 · D:\\screen-ink\\data\\settings.json',
  );
  assert.equal(
    formatLocationSub(
      { path: 'C:\\Users\\Teacher\\AppData\\Roaming\\Shookshok\\settings.json', portable: false },
      26,
      'msix-store',
    ),
    '스토어 앱 · …\\Shookshok\\settings.json',
  );
  assert.equal(
    formatLocationSub(
      { path: 'C:\\Users\\Teacher\\AppData\\Roaming\\Shookshok\\settings.json', portable: true },
      26,
      'msix-direct',
      'windows',
      'en',
    ),
    'Store app · …\\Shookshok\\settings.json',
  );
});

test('formats first-run conflict notice for Snipaste, PowerToys, and generic conflicts', () => {
  assert.equal(formatFirstRunConflict({ count: 0, combos: [] }), null);
  assert.deepEqual(
    formatFirstRunConflict({ count: 4, app: 'Snipaste', combos: ['F1', 'F3', 'Shift+F1', 'Ctrl+F1'] }),
    { prefix: '', app: 'Snipaste', suffix: '에서 F1·F3 등 4개 사용 중', canHowto: true },
  );
  assert.deepEqual(
    formatFirstRunConflict({ count: 1, app: 'PowerToys 항상 위', combos: ['Alt+Shift+D'] }, 'windows'),
    { prefix: '', app: 'PowerToys 항상 위', suffix: '에서 Alt Shift D 키 사용 중', canHowto: true },
  );
  assert.deepEqual(
    formatFirstRunConflict({ count: 2, combos: ['F1', 'F2'] }),
    { prefix: '', app: '', suffix: '단축키 2개가 겹침', canHowto: false },
  );
  assert.deepEqual(
    formatFirstRunConflict({ count: 1, app: '카카오톡', combos: ['Alt+1'] }, 'windows'),
    { prefix: '', app: '카카오톡', suffix: '에서 Alt 1 키 사용 중', canHowto: true },
  );
  assert.deepEqual(
    formatFirstRunConflict({ count: 1, app: 'Slack', combos: ['Option+1'] }, 'macos', 'en'),
    { prefix: '', app: 'Slack', suffix: ' is using ⌥1', canHowto: true },
  );
});

test('formats shapeOnHold subtitle according to draw.shapeApply mode and OS', () => {
  assert.equal(formatShapeOnHoldSub('suggest', 'windows', 'ko'), '0.5초 멈추면 도형 변환 여부를 물어봄');
  assert.equal(formatShapeOnHoldSub(undefined, 'macos', 'en'), 'Hold 0.5s to ask first');
  assert.equal(formatShapeOnHoldSub('auto', 'windows', 'ko'), '0.5초 · Ctrl Z로 원래 선');
  assert.equal(formatShapeOnHoldSub('auto', 'macos', 'ko'), '0.5초 · ⌘Z로 원래 선');
  assert.equal(formatShapeOnHoldSub('auto', 'macos', 'en'), '0.5s · ⌘Z to revert');
});

test('formats update.auto and annotate.font metadata labels and values', () => {
  const upd = describeSettingChange({ path: 'update.auto', before: true, after: false }, [], 'ko');
  assert.equal(upd.label, '자동으로 새 판 확인');
  assert.equal(upd.beforeText, '켬');
  assert.equal(upd.afterText, '끔');

  const fontChange = describeSettingChange(
    { path: 'annotate.font', before: '', after: JSON.stringify({ f: 'Paperlogy', w: 600 }) },
    [],
    'ko',
  );
  assert.equal(fontChange.label, '주석 글꼴');
  assert.equal(fontChange.beforeText, '비움');
  assert.equal(fontChange.afterText, 'Paperlogy SB');

  assert.equal(formatSettingValue('capture.quickMode', 'screen', 'ko'), '화면 전체');
  assert.equal(formatSettingValue('capture.quickMode', 'active', 'en'), 'Active window');
  assert.equal(formatSettingValue('capture.quickResult', 'both', 'ko'), '복사+저장');
  assert.equal(formatSettingValue('capture.toastDuration', 'stay', 'ko'), '직접 닫기');
  assert.equal(formatSettingValue('capture.toastDuration', '5s', 'en'), '5s');
  assert.equal(formatSettingValue('capture.quickFolder', '', 'ko'), '기본 저장 폴더와 같음');
  assert.equal(formatSettingValue('capture.quickFolder', 'D:\\Fast\\Shots', 'ko'), 'D:\\Fast\\Shots');

  assert.equal(formatSettingValue('pin.themeMode', 'mix-sequential', 'ko'), '순차 혼합');
  assert.equal(formatSettingValue('pin.theme', 'butter-note', 'ko'), '버터 노트');
  assert.equal(formatSettingValue('pin.theme', 'studio-window', 'en'), 'Studio Window');
  assert.equal(formatSettingValue('pin.imageFrame', 'theme', 'ko'), '노트 프레임');
  assert.equal(formatSettingValue('pin.mixPool', ['frosted-tahoe', 'butter-note'], 'ko'), '2개');
  assert.equal(
    formatSettingValue('pin.kindThemes', { text: 'butter-note', image: 'studio-window', color: 'frosted-tahoe' }, 'ko'),
    '버터 노트 / 스튜디오 윈도우 / 프로스티드 타호',
  );
  const pinChange = describeSettingChange(
    { path: 'pin.theme', before: 'frosted-tahoe', after: 'butter-note' },
    [],
    'ko',
  );
  assert.equal(pinChange.label, '붙이기 기본 디자인');
  assert.equal(pinChange.beforeText, '프로스티드 타호');
  assert.equal(pinChange.afterText, '버터 노트');
});

test('고정 영역 크기 입력 검증(parseFixedSizeInput)이 정수만 허용하고 잘못된 값은 되돌린다', () => {
  assert.deepEqual(parseFixedSizeInput('800', 640), { ok: true, value: 800 });
  assert.deepEqual(parseFixedSizeInput(' 1 ', 640), { ok: true, value: 1 });
  assert.deepEqual(parseFixedSizeInput('8192', 480), { ok: true, value: 8192 });
  assert.deepEqual(parseFixedSizeInput('0', 640), { ok: false, value: 640 });
  assert.deepEqual(parseFixedSizeInput('9000', 640), { ok: false, value: 640 });
  assert.deepEqual(parseFixedSizeInput('640.5', 640), { ok: false, value: 640 });
  assert.deepEqual(parseFixedSizeInput('', 640), { ok: false, value: 640 });
  assert.deepEqual(parseFixedSizeInput('1e3', 640), { ok: false, value: 640 });
  assert.deepEqual(parseFixedSizeInput('abc', 480), { ok: false, value: 480 });
  assert.equal(formatSettingValue('capture.fixedWidth', 640), '640px');
});

test('캡처별 「이미지 파일 저장 시」 키는 이름과 값을 파일·저장 탭 표시로 보여 준다', () => {
  assert.equal(formatSettingValue('capture.outputCustom', true), '직접 설정');
  assert.equal(formatSettingValue('capture.quickOutputCustom', false), '기본값');
  assert.equal(formatSettingValue('capture.outputCustom', true, 'en'), 'Custom');
  assert.equal(formatSettingValue('capture.format', 'jpg'), 'JPG');
  assert.equal(formatSettingValue('capture.quickQuality', 'sharp'), '선명하게');
  assert.equal(formatSettingValue('capture.scaleMode', 'max1920'), formatSettingValue('output.scaleMode', 'max1920'));
  assert.equal(formatSettingValue('capture.quickScaleMode', ''), '파일·저장 설정과 같음');
  assert.equal(formatSettingValue('capture.format', '', 'en'), 'Same as Files & Storage setting');

  const change = describeSettingChange({ path: 'capture.quickFormat', before: '', after: 'webp' }, []);
  assert.equal(change.label, '빠른 캡처 파일 형식');
  assert.equal(change.beforeText, '파일·저장 설정과 같음');
  assert.equal(change.afterText, 'WebP');
});
