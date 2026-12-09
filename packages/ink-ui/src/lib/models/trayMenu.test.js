import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { join, dirname } from 'node:path';
import { fileURLToPath } from 'node:url';
import {
  EXTRA_CAPTURE_ACTIONS,
  TRAY_POPOVER_HEIGHT_PX,
  TRAY_POPOVER_WIDTH_LARGE_PX,
  TRAY_POPOVER_WIDTH_PX,
  TRAY_ROW_HEIGHT_PX,
  TRAY_TILES,
  compactTrayShortcut,
  findTypeaheadIndex,
  formatElapsed,
  getHangulChoseong,
  pullPopoverMenuFocus,
  resolveMenuKeyAction,
  resolvePopoverEscape,
  resolveQuickTile,
  imeChoseongOf,
  resolveTrayStatus,
  resolveTrayTiles,
  resolveTrayUpdateLine,
} from './trayMenu.js';

const HERE = dirname(fileURLToPath(import.meta.url));

test('트레이 치수와 4칸 동작 타일 명세', () => {
  assert.equal(TRAY_POPOVER_WIDTH_PX, 236);
  assert.equal(TRAY_POPOVER_WIDTH_LARGE_PX, 256);
  assert.equal(TRAY_POPOVER_HEIGHT_PX, 294);
  assert.equal(TRAY_ROW_HEIGHT_PX, 28);
  assert.equal(resolveQuickTile('screen').shortLabelKey, 'tray.tile.fullShort');
  assert.equal(resolveQuickTile('active').shortLabelKey, 'tray.tile.activeShort');
  assert.equal(resolveQuickTile('pick').shortLabelKey, 'tray.tile.windowPickShort');
  assert.equal(compactTrayShortcut('Ctrl+F1', 'windows', 7), 'Ctrl+F1');
  assert.equal(compactTrayShortcut('Ctrl+Alt+Shift+F10', 'windows', 8), 'C+A+S+F10');
  assert.equal(compactTrayShortcut('⌥⇧⌘F10', 'macos', 7), '⌥⇧⌘F10');
  assert.deepEqual(
    TRAY_TILES.map((t) => [t.id, t.icon, t.action]),
    [
      ['region', 'region', 'capture.region'],
      ['quick', 'monitor', 'capture.window'],
      ['active', 'window', 'capture.active'],
      ['record', 'record', 'record.toggle'],
    ],
  );
  assert.deepEqual(resolveTrayTiles('active').slice(1, 3).map((t) => [t.icon, t.labelKey]), [
    ['window', 'tray.tile.active'],
    ['window', 'tray.tile.active'],
  ]);
  assert.deepEqual(resolveTrayTiles('pick')[1], {
    id: 'quick',
    icon: 'window',
    labelKey: 'tray.tile.windowPick',
    action: 'capture.window',
    slotId: 'window',
  });
});

test('formatElapsed는 밀리초를 MM:SS로 포맷한다', () => {
  assert.equal(formatElapsed(0), '00:00');
  assert.equal(formatElapsed(-500), '00:00');
  assert.equal(formatElapsed(12_900), '00:12');
  assert.equal(formatElapsed(65_000), '01:05');
});

test('resolveTrayStatus는 녹화 > 맥 권한 > 꺼짐 > 겹침 > 준비됨 우선순위를 따른다', () => {
  assert.deepEqual(
    resolveTrayStatus({
      platform: 'macos',
      hotkeysEnabled: false,
      permissions: { screen: false, accessibility: true },
      conflicts: { count: 2 },
      recording: { active: true, elapsedMs: 12_000 },
    }),
    { kind: 'recording', tone: 'danger', clickable: false, elapsedMs: 12_000 },
  );

  assert.deepEqual(
    resolveTrayStatus({
      platform: 'macos',
      hotkeysEnabled: false,
      permissions: { screen: false, accessibility: true },
      conflicts: { count: 2 },
      recording: { active: false },
    }),
    { kind: 'permission', tone: 'attn', clickable: true, action: 'firstRun.open' },
  );

  // Windows에서는 권한 필드가 있어도 권한 빠짐 상태로 가지 않는다
  assert.deepEqual(
    resolveTrayStatus({
      platform: 'windows',
      hotkeysEnabled: false,
      permissions: { screen: false, accessibility: false },
      conflicts: { count: 2 },
    }),
    { kind: 'paused', tone: 'off', clickable: false },
  );

  assert.deepEqual(
    resolveTrayStatus({
      platform: 'macos',
      hotkeysEnabled: true,
      permissions: { screen: true, accessibility: true },
      conflicts: { count: 3 },
    }),
    { kind: 'conflict', tone: 'attn', clickable: true, action: 'settings.open', count: 3 },
  );

  assert.deepEqual(
    resolveTrayStatus({
      platform: 'macos',
      hotkeysEnabled: true,
      permissions: { screen: true, accessibility: true },
      conflicts: { count: 0 },
    }),
    { kind: 'ready', tone: 'ok', clickable: false },
  );
});

test('키보드 ↑↓·Home·End·Enter·Esc 이동 및 비활성 건너뛰기', () => {
  const items = [
    { label: '영역' },
    { label: '창', disabled: true },
    { label: '전체' },
    { label: '그리기' },
  ];

  assert.deepEqual(resolveMenuKeyAction({ key: 'Escape' }, items, 0), { type: 'close' });
  assert.deepEqual(resolveMenuKeyAction({ key: 'Escape' }, items, 0, { inSubView: true }), { type: 'back' });
  assert.deepEqual(resolveMenuKeyAction({ key: 'ArrowLeft' }, items, 2, { inSubView: true }), { type: 'back' });
  assert.deepEqual(resolveMenuKeyAction({ key: 'ArrowRight' }, items, 0), { type: 'focus', index: 2 });
  assert.deepEqual(resolveMenuKeyAction({ key: 'ArrowLeft' }, items, 2), { type: 'focus', index: 0 });
  assert.deepEqual(resolveMenuKeyAction({ key: 'ArrowDown' }, items, -1), { type: 'focus', index: 0 });
  assert.deepEqual(resolveMenuKeyAction({ key: 'ArrowDown' }, items, 0), { type: 'focus', index: 2 });
  assert.deepEqual(resolveMenuKeyAction({ key: 'ArrowDown' }, items, 3), { type: 'focus', index: 0 });
  assert.deepEqual(resolveMenuKeyAction({ key: 'ArrowUp' }, items, 0), { type: 'focus', index: 3 });
  assert.deepEqual(resolveMenuKeyAction({ key: 'ArrowUp' }, items, 2), { type: 'focus', index: 0 });
  assert.deepEqual(resolveMenuKeyAction({ key: 'Home' }, items, 3), { type: 'focus', index: 0 });
  assert.deepEqual(resolveMenuKeyAction({ key: 'End' }, items, 0), { type: 'focus', index: 3 });
  assert.deepEqual(resolveMenuKeyAction({ key: 'Enter' }, items, 2), { type: 'activate', index: 2 });
  assert.deepEqual(resolveMenuKeyAction({ key: 'Enter' }, items, 1), { type: 'noop' });
  assert.deepEqual(resolveMenuKeyAction({ key: 'Enter' }, items, -1), { type: 'noop' });
  assert.deepEqual(resolveMenuKeyAction({ key: 'g', ctrlKey: true }, items, 0), { type: 'noop' });
  assert.deepEqual(resolveMenuKeyAction({ key: '영', isComposing: true }, items, 0), { type: 'noop' });
});

test('첫 글자 이동은 영어 대소문자·순환과 한글 음절·초성을 지원한다', () => {
  const koItems = [
    { label: '영역' },
    { label: '그리기' },
    { label: '칠판' },
    { label: '확대' },
    { label: '설정…' },
    { label: '끝내기' },
  ];
  assert.equal(getHangulChoseong('그'), 'ㄱ');
  assert.equal(getHangulChoseong('A'), null);

  assert.equal(findTypeaheadIndex(koItems, -1, '그'), 1);
  assert.equal(findTypeaheadIndex(koItems, -1, 'ㄱ'), 1);
  assert.equal(findTypeaheadIndex(koItems, 1, 'ㅅ'), 4);
  assert.equal(findTypeaheadIndex(koItems, 4, 'ㅇ'), 0);

  const enItems = [
    { label: 'Region' },
    { label: 'Window' },
    { label: 'Record' },
    { label: 'Settings…' },
  ];
  assert.deepEqual(resolveMenuKeyAction({ key: 'r' }, enItems, -1), { type: 'focus', index: 0 });
  assert.deepEqual(resolveMenuKeyAction({ key: 'R' }, enItems, 0), { type: 'focus', index: 2 });
  assert.deepEqual(resolveMenuKeyAction({ key: 'r' }, enItems, 2), { type: 'focus', index: 0 });
  assert.deepEqual(resolveMenuKeyAction({ key: 's' }, enItems, 0), { type: 'focus', index: 3 });
  assert.deepEqual(resolveMenuKeyAction({ key: 'z' }, enItems, 0), { type: 'noop' });
});

test('tray 카탈로그에 금지 용어가 없다', () => {
  const ko = JSON.parse(readFileSync(join(HERE, '..', 'i18n', 'areas', 'tray.ko.json'), 'utf8'));
  const en = JSON.parse(readFileSync(join(HERE, '..', 'i18n', 'areas', 'tray.en.json'), 'utf8'));
  const bannedKo = ['트레이', '판서', '실시간 확대', '직전', '클립보드', '보안 화면'];
  for (const [k, v] of Object.entries(ko)) {
    for (const word of bannedKo) {
      assert.ok(!v.includes(word), `tray.ko.json[${k}]에 금지어 '${word}' 포함: ${v}`);
    }
  }
  const bannedEn = ['tray', 'overlay', 'clipboard'];
  for (const [k, v] of Object.entries(en)) {
    for (const word of bannedEn) {
      assert.ok(!v.toLowerCase().includes(word), `tray.en.json[${k}]에 금지어 '${word}' 포함: ${v}`);
    }
  }
});

test('한글 입력기가 켜진 채 자음 키(Process)를 누르면 두벌식 초성으로 첫 글자 이동', () => {
  const items = [{ label: '영역 찍기' }, { label: '그리기' }, { label: '설정…' }, { label: '끝내기' }];
  assert.equal(imeChoseongOf({ key: 'Process', code: 'KeyT' }), 'ㅅ');
  assert.equal(imeChoseongOf({ key: 'Process', code: 'KeyR', shiftKey: true }), 'ㄲ');
  assert.equal(imeChoseongOf({ key: 't', code: 'KeyT' }), null, '조합 아님 = 보통 첫 글자');
  assert.deepEqual(resolveMenuKeyAction({ key: 'Process', code: 'KeyT' }, items, 0), { type: 'focus', index: 2 });
  assert.deepEqual(resolveMenuKeyAction({ key: 'ㄱ', code: 'KeyR', isComposing: true }, items, 0), { type: 'focus', index: 1 });
  assert.deepEqual(resolveMenuKeyAction({ key: 'Process', code: 'Digit1' }, items, 0), { type: 'noop' }, '자음 키가 아니면 그대로');
});

test('영문 상태에서 T를 누르면 한국어 설정에 초점이 가고 Enter로 실행한다', () => {
  const items = [{ label: '영역' }, { label: '설정…' }];
  const focus = resolveMenuKeyAction({ key: 't', code: 'KeyT', isComposing: false }, items, -1);
  assert.deepEqual(focus, { type: 'focus', index: 1 });
  assert.deepEqual(resolveMenuKeyAction({ key: 'Enter' }, items, focus.index), { type: 'activate', index: 1 });
});

test('한글 조합으로 설정에 이동한 뒤 조합을 끝내는 Enter 한 번으로 실행한다', () => {
  const items = [{ label: '영역' }, { label: '설정…' }];
  const focus = resolveMenuKeyAction({ key: 'Process', code: 'KeyT', isComposing: true }, items, -1);
  assert.deepEqual(focus, { type: 'focus', index: 1 });
  for (const event of [
    { key: 'Enter', code: 'Enter', isComposing: true },
    { key: 'Process', code: 'Enter', isComposing: true },
    { key: 'Process', code: 'NumpadEnter', isComposing: false },
  ]) {
    assert.deepEqual(resolveMenuKeyAction(event, items, focus.index), { type: 'activate', index: 1 });
    assert.deepEqual(resolveMenuKeyAction(event, items, -1), { type: 'noop' });
    assert.deepEqual(resolveMenuKeyAction(event, [{ label: '설정…', disabled: true }], 0), { type: 'noop' });
  }
});

test('영어 첫 글자와 초성이 모두 맞으면 영어 항목으로 이동한다', () => {
  const items = [{ label: '설정…' }, { label: 'Tools' }];
  assert.deepEqual(resolveMenuKeyAction({ key: 't', code: 'KeyT' }, items, -1), { type: 'focus', index: 1 });
});

test('대문자 T도 물리 키로 찾고 Shift를 눌렀을 때만 된소리로 이동한다', () => {
  const items = [{ label: '설정…' }, { label: '쓰기' }];
  assert.deepEqual(resolveMenuKeyAction({ key: 'T', code: 'KeyT', shiftKey: false }, items, -1), { type: 'focus', index: 0 });
  assert.deepEqual(resolveMenuKeyAction({ key: 'T', code: 'KeyT', shiftKey: true }, items, -1), { type: 'focus', index: 1 });
});

test('영어 첫 글자와 두벌식 초성에 맞는 활성 항목이 없으면 움직이지 않는다', () => {
  const items = [{ label: '영역' }, { label: '설정…', disabled: true }];
  assert.deepEqual(resolveMenuKeyAction({ key: 't', code: 'KeyT' }, items, 0), { type: 'noop' });
  assert.deepEqual(resolveMenuKeyAction({ key: 'g', code: 'KeyG' }, items, 0), { type: 'noop' });
});

test('C1: trigger 없는 영구 팝오버는 Esc 뒤 다시 열어도 항목과 메뉴 초점이 유지된다', () => {
  const svelteSource = readFileSync(join(HERE, '..', 'components', 'TrayPopover.svelte'), 'utf8');
  assert.match(svelteSource, /resolvePopoverEscape\s*\(/, 'TrayPopover.svelte가 resolvePopoverEscape로 trigger 유무에 따른 open 상태를 판단해야 한다');
  assert.match(svelteSource, /pullPopoverMenuFocus\s*\(/, 'TrayPopover.svelte가 pullPopoverMenuFocus로 다시 열릴 때 초점을 메뉴로 되돌려야 한다');

  assert.deepEqual(
    resolvePopoverEscape({ hasTrigger: false, open: true }),
    { open: true, notifyOpenChange: false, shouldResetFocus: true },
  );
  assert.deepEqual(
    resolvePopoverEscape({ hasTrigger: true, open: true }),
    { open: false, notifyOpenChange: true, shouldResetFocus: false },
  );

  // Esc → 창 숨김 → 다시 보임(focus) → 메뉴로 초점 이동 및 항목 조작 시뮬레이션
  const items = [{ label: '영역' }, { label: '창' }];
  const esc = resolveMenuKeyAction({ key: 'Escape', code: 'Escape' }, items, 0);
  assert.deepEqual(esc, { type: 'close' });
  const afterEsc = resolvePopoverEscape({ hasTrigger: false, open: true });
  assert.equal(afterEsc.open, true);

  let focusedOnMenu = 0;
  const itemNode = { id: 'item-0' };
  const menuEl = {
    contains: (node) => node === menuEl || node === itemNode,
    focus: () => { focusedOnMenu += 1; },
  };
  // 닫힐 때 항목 초점이 풀린 뒤 다시 열려 window focus가 오면 menuEl로 초점이 간다
  assert.equal(pullPopoverMenuFocus(menuEl, null), true);
  assert.equal(focusedOnMenu, 1);
  // 이미 메뉴 안 항목에 초점이 있으면 다시 덮지 않는다
  assert.equal(pullPopoverMenuFocus(menuEl, itemNode), false);
  assert.equal(focusedOnMenu, 1);
  // 다시 열림(reset): 지난번에 누른 항목(예: 설정…)에 남은 초점도 컨테이너로 되돌린다(W36 공통 결함)
  assert.equal(pullPopoverMenuFocus(menuEl, itemNode, { reset: true }), true);
  assert.equal(focusedOnMenu, 2);
  // 이미 컨테이너에 있으면 다시 부르지 않는다
  assert.equal(pullPopoverMenuFocus(menuEl, menuEl, { reset: true }), false);
  assert.equal(focusedOnMenu, 2);
  // 메뉴 항목은 그대로 남아 ArrowDown으로 첫 항목 이동 가능
  assert.deepEqual(resolveMenuKeyAction({ key: 'ArrowDown', code: 'ArrowDown' }, items, -1), { type: 'focus', index: 0 });
});

test('C7: 한글 IME 조합 중에도 Escape·방향키·Home·End가 동작한다', () => {
  const items = [{ label: '영역' }, { label: '창', disabled: true }, { label: '전체' }, { label: '설정…' }];

  for (const ev of [
    { key: 'Escape', code: 'Escape', isComposing: true },
    { key: 'Process', code: 'Escape', isComposing: true },
    { key: 'Process', code: 'Escape', isComposing: false },
  ]) {
    assert.deepEqual(resolveMenuKeyAction(ev, items, 0), { type: 'close' });
  }

  assert.deepEqual(resolveMenuKeyAction({ key: 'ArrowDown', code: 'ArrowDown', isComposing: true }, items, -1), { type: 'focus', index: 0 });
  assert.deepEqual(resolveMenuKeyAction({ key: 'Process', code: 'ArrowDown', isComposing: true }, items, 0), { type: 'focus', index: 2 });
  assert.deepEqual(resolveMenuKeyAction({ key: 'Process', code: 'ArrowUp', isComposing: true }, items, 0), { type: 'focus', index: 3 });
  assert.deepEqual(resolveMenuKeyAction({ key: 'Process', code: 'Home', isComposing: true }, items, 3), { type: 'focus', index: 0 });
  assert.deepEqual(resolveMenuKeyAction({ key: 'Process', code: 'End', isComposing: true }, items, 0), { type: 'focus', index: 3 });
  // 일반 조합 문자는 여전히 noop 회귀 없음
  assert.deepEqual(resolveMenuKeyAction({ key: '영', isComposing: true }, items, 0), { type: 'noop' });
});

test('P2: 트레이 팝오버에서 Mod+, 단축키는 settings 동작을 반환한다', () => {
  const items = [{ label: '영역' }, { label: '창' }];
  assert.deepEqual(resolveMenuKeyAction({ key: ',', code: 'Comma', ctrlKey: true }, items, -1), { type: 'settings' });
  assert.deepEqual(resolveMenuKeyAction({ key: ',', code: 'Comma', metaKey: true }, items, 0), { type: 'settings' });
  assert.deepEqual(resolveMenuKeyAction({ key: ',', code: 'Comma' }, items, 0), { type: 'noop' });
});

test('트레이 캡처 더 보기 7항목이 고유 ID·아이콘·i18n 키를 가진다', () => {
  const ko = JSON.parse(readFileSync(join(HERE, '..', 'i18n', 'areas', 'tray.ko.json'), 'utf8'));
  const en = JSON.parse(readFileSync(join(HERE, '..', 'i18n', 'areas', 'tray.en.json'), 'utf8'));
  assert.equal(EXTRA_CAPTURE_ACTIONS.length, 7);
  assert.equal(new Set(EXTRA_CAPTURE_ACTIONS.map((a) => a.id)).size, 7);
  assert.equal(new Set(EXTRA_CAPTURE_ACTIONS.map((a) => a.icon)).size, 7);
  for (const { id } of EXTRA_CAPTURE_ACTIONS) {
    assert.ok(ko[`tray.capture.${id}`], `tray.ko.json에 tray.capture.${id} 없음`);
    assert.ok(en[`tray.capture.${id}`], `tray.en.json에 tray.capture.${id} 없음`);
  }
});

test('트레이 새 버전 줄은 진행 중인 업데이트 스냅샷에서만 보이고 앞 v를 떼어 보여 준다', () => {
  for (const status of ['available', 'downloading', 'verifying', 'ready', 'applying', 'error']) {
    assert.deepEqual(resolveTrayUpdateLine({ status, nextVersion: 'v2.0.6' }), { version: '2.0.6', status });
  }
  assert.deepEqual(resolveTrayUpdateLine({ status: 'available', nextVersion: ' 2.1.0 ' }), { version: '2.1.0', status: 'available' });
  assert.equal(resolveTrayUpdateLine(null), null);
  assert.equal(resolveTrayUpdateLine(undefined), null);
  assert.equal(resolveTrayUpdateLine({ status: 'available', nextVersion: '' }), null);
  assert.equal(resolveTrayUpdateLine({ status: 'available', nextVersion: 'v' }), null);
  assert.equal(resolveTrayUpdateLine({ status: 'available' }), null);
  assert.equal(resolveTrayUpdateLine({ status: 'idle', nextVersion: '2.0.6' }), null);
  assert.equal(resolveTrayUpdateLine({ status: 'latest', nextVersion: '2.0.6' }), null);
  assert.equal(resolveTrayUpdateLine({ status: 'checking', nextVersion: '2.0.6' }), null);
  // Store는 대상 판을 알려 주지 않을 수 있다: 후보는 보이고 판은 비운다. 다른 채널은 그대로 숨긴다.
  assert.deepEqual(resolveTrayUpdateLine({ status: 'available', channel: 'win-store', nextVersion: '—' }), {
    version: '',
    status: 'available',
  });
  assert.equal(resolveTrayUpdateLine({ status: 'available', channel: 'mac', nextVersion: '—' }), null);
  assert.equal(resolveTrayUpdateLine({ status: 'latest', channel: 'win-store', nextVersion: '—' }), null);
});

test('트레이 새 버전 줄 문구 키가 두 언어에 있고 자리표시자 version을 쓴다', () => {
  const ko = JSON.parse(readFileSync(join(HERE, '..', 'i18n', 'areas', 'tray.ko.json'), 'utf8'));
  const en = JSON.parse(readFileSync(join(HERE, '..', 'i18n', 'areas', 'tray.en.json'), 'utf8'));
  for (const dict of [ko, en]) {
    assert.ok(dict['tray.update.line']?.includes('{version}'));
    assert.ok(dict['tray.update.action']);
  }
});
