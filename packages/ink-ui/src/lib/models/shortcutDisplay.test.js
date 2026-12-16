import test from 'node:test';
import assert from 'node:assert/strict';
import {
  defaultSlotCombo,
  formatComboReadable,
  formatConflictBanner,
  formatDefaultsNoticeList,
  getShortcutRowDisplay,
  modifierKeyLabel,
  primaryShortcut,
  subjectParticle,
} from './shortcutDisplay.js';

test('selects Korean subject particle 이/가 for Hangul endings and 가 for English', () => {
  assert.equal(subjectParticle('Snipaste'), '가');
  assert.equal(subjectParticle('PowerToys'), '가');
  assert.equal(subjectParticle('PowerToys 항상 위'), '가');
  assert.equal(subjectParticle('카카오톡'), '이');
  assert.equal(subjectParticle('반디캠'), '이');
  assert.equal(subjectParticle('탐색기'), '가');
  assert.equal(subjectParticle('메모장 '), '이');
});

test('formats readable combos for Windows and macOS', () => {
  assert.equal(formatComboReadable('Alt+Shift+D', 'windows'), 'Alt Shift D');
  assert.equal(formatComboReadable('Option+Shift+D', 'macos'), '⌥⇧D');
  assert.equal(formatComboReadable('Cmd+1', 'macos'), '⌘1');
  assert.equal(formatComboReadable('F1', 'windows'), 'F1');
});

test('resolves OS-specific default slot combos, modifier labels, and primary shortcuts', () => {
  assert.equal(defaultSlotCombo('d-undo', 'windows'), 'Ctrl+Z');
  assert.equal(defaultSlotCombo('d-undo', 'macos'), 'Cmd+Z');
  assert.equal(defaultSlotCombo('board', 'windows'), 'Ctrl+4');
  assert.equal(defaultSlotCombo('board', 'macos'), 'Ctrl+4');
  assert.equal(defaultSlotCombo('topmost', 'windows'), 'Alt+1');
  assert.equal(defaultSlotCombo('topmost', 'macos'), '');
  assert.equal(defaultSlotCombo('unknown-slot', 'windows'), '');

  assert.equal(modifierKeyLabel('primary', 'macos'), '⌘');
  assert.equal(modifierKeyLabel('primary', 'windows'), 'Ctrl');
  assert.equal(modifierKeyLabel('alt', 'macos'), '⌥');
  assert.equal(modifierKeyLabel('alt', 'windows'), 'Alt');
  assert.equal(modifierKeyLabel('shift', 'macos'), '⇧');
  assert.equal(modifierKeyLabel('Shift', 'windows'), 'Shift');
  assert.equal(modifierKeyLabel('Tab', 'macos'), 'Tab');

  assert.equal(primaryShortcut(',', 'macos'), 'Cmd+,');
  assert.equal(primaryShortcut(',', 'windows'), 'Ctrl+,');
  assert.equal(primaryShortcut('', 'macos'), '');
});

test('formats conflict banner for F-key sets, PowerToys single/multiple combos, macOS, and unknown app', () => {
  assert.equal(formatConflictBanner({ count: 0, combos: [] }), null);

  // F04 Snipaste F-key group
  assert.deepEqual(
    formatConflictBanner(
      { count: 4, app: 'Snipaste', combos: ['F1', 'F3', 'Shift+F1', 'Ctrl+F1'] },
      'windows',
    ),
    { lead: 'Snipaste', message: '에서 F1·F3 등 4개 사용 중' },
  );

  // Single F-key
  assert.deepEqual(
    formatConflictBanner({ count: 1, app: 'Snipaste', combos: ['F1'] }, 'windows', 'en'),
    { lead: 'Snipaste', message: ' is using F1' },
  );

  // 수식키가 붙은 F키만 겹치면 마지막 키(F1)만이 아니라 조합 그대로 보인다(Windows 실기: Ctrl+F1 선점이 'F1 사용 중'으로 읽힘)
  assert.deepEqual(
    formatConflictBanner({ count: 1, app: '화면 도구', combos: ['Ctrl+F1'] }),
    { lead: '화면 도구', message: '에서 Ctrl F1 키 사용 중' },
  );

  // PowerToys Always On Top (Alt+Shift+D) on Windows
  assert.deepEqual(
    formatConflictBanner(
      { count: 1, app: 'PowerToys 항상 위', combos: ['Alt+Shift+D'] },
      'windows',
    ),
    { lead: 'PowerToys 항상 위', message: '에서 Alt Shift D 키 사용 중' },
  );

  // Non-F-key multiple combos (up to 2 + 외 n개) on Windows and macOS
  assert.deepEqual(
    formatConflictBanner(
      { count: 3, app: '카카오톡', combos: ['Alt+Shift+D', 'Alt+1', 'Alt+2'] },
      'windows',
    ),
    { lead: '카카오톡', message: '에서 Alt Shift D · Alt 1 외 1개 사용 중' },
  );
  assert.deepEqual(
    formatConflictBanner(
      { count: 3, app: '카카오톡', combos: ['Option+Shift+D', 'Option+1', 'Option+2'] },
      'macos',
    ),
    { lead: '카카오톡', message: '에서 ⌥⇧D · ⌥1 외 1개 사용 중' },
  );

  // Two non-F-key combos
  assert.deepEqual(
    formatConflictBanner(
      { count: 2, app: 'PowerToys 항상 위', combos: ['Alt+Shift+D', 'F1'] },
      'windows',
    ),
    { lead: 'PowerToys 항상 위', message: '에서 Alt Shift D · F1 키 사용 중' },
  );

  // Unknown/multiple apps
  assert.deepEqual(
    formatConflictBanner({ count: 2, combos: ['F1', 'Alt+Shift+D'] }, 'windows', 'en'),
    { lead: '', message: '2 shortcuts conflict' },
  );
});

test('computes calm row display for warn vs conflict vs recording rows', () => {
  const warnRow = { status: 'warn', reason: '도움말(거의 모든 앱)' };

  // Idle warn row: no dot, no bottom warning, reason only in hoverSub
  assert.deepEqual(getShortcutRowDisplay(warnRow, { isRecording: false, bannerApp: 'Snipaste' }), {
    dotStatus: '',
    sub: '',
    hoverSub: '도움말(거의 모든 앱)',
    note: '',
    error: '',
    warning: '',
    suggestions: [],
  });

  // Recording warn row: recording prompt in sub (includes ⌫ clear hint), reason in note
  assert.deepEqual(getShortcutRowDisplay(warnRow, { isRecording: true, bannerApp: 'Snipaste' }), {
    dotStatus: '',
    sub: '새 키 입력 · Esc 취소 · ⌫ 비우기',
    hoverSub: '',
    note: '도움말(거의 모든 앱)',
    error: '',
    warning: '',
    suggestions: [],
  });

  assert.equal(
    getShortcutRowDisplay(warnRow, { isRecording: true, lang: 'en' }).sub,
    'Press a new key · Esc cancel · ⌫ clear',
  );

  // Conflict row covered by top banner: dot only, no duplicate bottom text
  const snipConflict = { status: 'conflict', owner: 'Snipaste', reason: 'Snipaste가 먼저 쓰고 있어요' };
  assert.deepEqual(getShortcutRowDisplay(snipConflict, { isRecording: false, bannerApp: 'Snipaste' }), {
    dotStatus: 'attn',
    sub: '',
    hoverSub: '',
    note: '',
    error: '',
    warning: '',
    suggestions: [],
  });

  // Conflict row NOT covered by single-app banner: dot + bottom reason
  assert.deepEqual(getShortcutRowDisplay(snipConflict, { isRecording: false, bannerApp: '' }), {
    dotStatus: 'attn',
    sub: '',
    hoverSub: '',
    note: '',
    error: '',
    warning: 'Snipaste가 먼저 쓰고 있어요',
    suggestions: [],
  });

  // Recording error feedback takes precedence over warn hover/note
  assert.deepEqual(
    getShortcutRowDisplay(warnRow, {
      isRecording: true,
      feedback: { error: '이미 쓰고 있어요', suggestions: ['Ctrl+Alt+1'] },
    }),
    {
      dotStatus: '',
      sub: '새 키 입력 · Esc 취소 · ⌫ 비우기',
      hoverSub: '',
      note: '',
      error: '이미 쓰고 있어요',
      warning: '',
      suggestions: ['Ctrl+Alt+1'],
    },
  );
});

test('formatDefaultsNoticeList: 바뀌는 칸만 "이름 옛 키 → 새 키"로, 맥은 기호 표기', () => {
  const notice = {
    changes: [
      { id: 'draw', currentCombo: 'Alt+1', recommendedCombo: 'Ctrl+1' },
      { id: 'clipboardVault', currentCombo: 'Alt+V', recommendedCombo: 'Alt+2' },
    ],
  };
  assert.equal(formatDefaultsNoticeList(notice, 'windows', 'ko'), '그리기 Alt+1 → Ctrl+1 · 클립보드 보관함 Alt+V → Alt+2');
  assert.equal(
    formatDefaultsNoticeList({ changes: [{ id: 'draw', currentCombo: 'Option+1', recommendedCombo: 'Ctrl+1' }] }, 'macos', 'ko'),
    '그리기 ⌥1 → ⌃1',
  );
  assert.equal(formatDefaultsNoticeList(notice, 'windows', 'en'), 'Draw Alt+1 → Ctrl+1 · Clipboard Vault Alt+V → Alt+2');
  assert.equal(formatDefaultsNoticeList(null), '');
  assert.equal(formatDefaultsNoticeList({ changes: [] }), '');
});

test('defaultSlotCombo는 기본 단축키 2판 값(Ctrl+1~4 · Alt+1~4)을 준다', () => {
  assert.equal(defaultSlotCombo('draw', 'windows'), 'Ctrl+1');
  assert.equal(defaultSlotCombo('board', 'windows'), 'Ctrl+4');
  assert.equal(defaultSlotCombo('topmost', 'windows'), 'Alt+1');
  assert.equal(defaultSlotCombo('pinToggle', 'windows'), 'Alt+4');
  assert.equal(defaultSlotCombo('draw', 'macos'), 'Ctrl+1');
  assert.equal(defaultSlotCombo('clipboardVault', 'macos'), 'Option+2');
  assert.equal(defaultSlotCombo('topmost', 'macos'), '');
});
