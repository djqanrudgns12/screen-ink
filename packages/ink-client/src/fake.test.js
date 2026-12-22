import test from 'node:test';
import assert from 'node:assert/strict';
import { createFakeClient } from './fake.js';
import { keycaps } from './index.js';

test('확정본 76칸이 행으로 나오고 Snipaste 겹침 3개를 요약한다', async () => {
  const c = createFakeClient();
  const s = await c.getState();
  assert.equal(s.shortcuts.length, 76);
  assert.ok(s.shortcuts.some((r) => r.id === 'clipboardVault'));
  assert.ok(s.shortcuts.some((r) => r.id === 'd-element'));
  assert.equal(s.conflicts.count, 3);
  assert.equal(s.conflicts.app, '다른 캡처 앱');
  assert.equal(s.settings['board.defaultTemplate'], 'white-dot');
  assert.equal(s.settings['board.autoInkColor'], true);
});

test('맥에서는 창 항상 위 칸이 빠진다', async () => {
  const s = await createFakeClient({ platform: 'macos' }).getState();
  assert.equal(s.shortcuts.length, 75);
  assert.ok(!s.shortcuts.some((r) => r.id === 'topmost'));
});

test('겹치는 키는 옛 키를 지키고 줄마다 추천을 준다, 성공은 되돌릴 수 있다', async () => {
  const c = createFakeClient();
  const bad = await c.setShortcut('active', 'Alt+1');
  assert.equal(bad.ok, false);
  assert.equal(bad.suggestions.length, 3);
  assert.equal((await c.getState()).shortcuts.find((r) => r.id === 'active').combo, 'Shift+F2');
  const good = await c.setShortcut('active', 'Ctrl+Alt+F2');
  assert.equal(good.ok, true);
  await c.undo();
  assert.equal((await c.getState()).shortcuts.find((r) => r.id === 'active').combo, 'Shift+F2');
});

test('가져오기는 미리 보기 뒤 반영, 되돌리기 한 번에 원래대로', async () => {
  const c = createFakeClient();
  const p = await c.previewImport();
  assert.equal(p.ok, true);
  assert.equal(p.changes.length, 3);
  assert.equal((await c.getState()).settings['draw.width'], 4, '미리 보기는 바꾸지 않는다');
  await c.applyImport(p.path);
  assert.equal((await c.getState()).settings['draw.width'], 8);
  await c.undo();
  const s = await c.getState();
  assert.equal(s.settings['draw.width'], 4);
  assert.equal(s.shortcuts.find((r) => r.id === 'active').combo, 'Shift+F2');
  assert.equal(s.location.portable, false);
});

test('캡처 진입은 오버레이 세션·모드 섬, 취소는 끝 섬과 idle', async () => {
  const c = createFakeClient({ frameUrl: 'frame.png' });
  const seen = [];
  c.subscribe((e) => seen.push(e));
  await c.run('capture.region');
  const ov = seen.find((e) => e.type === 'overlay').overlay;
  assert.equal(ov.kind, 'region');
  assert.equal(ov.monitors[0].frameUrl, 'frame.png');
  assert.equal((await c.getState()).mode.mode, 'capture');
  assert.equal(seen.find((e) => e.type === 'island').island.kind, 'mode');
  await c.overlayReady(ov.session);
  assert.deepEqual(c.readyLog, [ov.session]);
  await c.run('capture.cancel');
  assert.equal((await c.getState()).mode.mode, 'idle');
  assert.equal(seen.at(-1).island.kind, 'end');
});

test('고르기 흉내: 휠은 단계, 클릭은 확정, Enter는 결과 섬', async () => {
  const c = createFakeClient();
  const seen = [];
  c.subscribe((e) => seen.push(e));
  await c.run('capture.region');
  await c.captureInput({ type: 'move', x: 800, y: 500 });
  let v = seen.filter((e) => e.type === 'capture').at(-1).view;
  assert.deepEqual(v.path, ['화면', '창', '표', '2행']);
  assert.equal(v.rect.h, 40);
  await c.captureInput({ type: 'wheel', dy: -1 });
  v = seen.filter((e) => e.type === 'capture').at(-1).view;
  assert.equal(v.level, 2);
  await c.captureInput({ type: 'down', x: 800, y: 500, button: 0 });
  await c.captureInput({ type: 'up', x: 800, y: 500, button: 0 });
  assert.equal(seen.filter((e) => e.type === 'capture').at(-1).view.phase, 'confirmed');
  await c.captureInput({ type: 'key', key: 'Enter', code: 'Enter', ctrl: false, shift: false, alt: false });
  assert.equal(seen.at(-1).type, 'captureToast');
  assert.equal(seen.at(-1).toast.kind, 'copy');
  assert.equal((await c.getState()).mode.mode, 'idle');
});

test('선택 툴바 단추(command)는 키와 같은 결과', async () => {
  const c = createFakeClient();
  const seen = [];
  c.subscribe((e) => seen.push(e));
  await c.run('capture.region');
  await c.captureInput({ type: 'move', x: 800, y: 500 });
  await c.captureInput({ type: 'down', x: 800, y: 500, button: 0 });
  await c.captureInput({ type: 'up', x: 800, y: 500, button: 0 });
  await c.captureInput({ type: 'command', name: 'copy' });
  assert.equal(seen.at(-1).toast.kind, 'copy');
  await c.run('capture.region');
  await c.captureInput({ type: 'command', name: 'save' });
  assert.equal(seen.at(-1).toast.kind, 'save');
  await c.run('capture.region');
  await c.captureInput({ type: 'command', name: 'cancel' });
  assert.equal((await c.getState()).mode.mode, 'idle');
});

test('툴바 [고정]은 핀을 만들고 트레이 개수가 늘고, 모두 닫기로 0', async () => {
  const c = createFakeClient();
  await c.run('capture.region');
  await c.captureInput({ type: 'move', x: 800, y: 500 });
  await c.captureInput({ type: 'command', name: 'pin' });
  let s = await c.getState();
  assert.equal(s.mode.mode, 'idle');
  assert.equal(s.pins, 1);
  const info = await c.pinInfo(1);
  assert.equal(info.w, 720);
  assert.equal(await c.pinZoom(1, -1, 0.5, 0.5), 125);
  await c.run('pins.closeAll');
  s = await c.getState();
  assert.equal(s.pins, 0);
});

test('키캡은 Windows에서 Shift, 맥에서 기호', () => {
  assert.deepEqual(keycaps('Alt+Shift+D'), ['Alt', 'Shift', 'D']);
  assert.deepEqual(keycaps('Option+Shift+1', 'macos'), ['⌥', '⇧', '1']);
});

/** 항목 n개 InkDocument(모양만). */
const inkDoc = (n) => ({ schemaVersion: 1, pages: [{ id: 'page-1', items: Array.from({ length: n }, (_, i) => ({ id: `it-${i}`, kind: 'stroke' })) }] });

test('판서 진입: 세션이 상태보다 먼저 오고 모드 섬은 판서 · 펜 4px', async () => {
  const c = createFakeClient({ frameUrl: 'frame.png' });
  const seen = [];
  c.subscribe((e) => seen.push(e));
  await c.run('draw');
  const drawAt = seen.findIndex((e) => e.type === 'draw');
  const stateAt = seen.findIndex((e) => e.type === 'state');
  assert.ok(drawAt >= 0 && drawAt < stateAt, '세션 먼저, 상태 나중');
  const ds = seen[drawAt].draw;
  assert.equal(ds.board, false);
  assert.equal(ds.monitor.frameUrl, 'frame.png');
  assert.deepEqual(ds.initialView, { s: 1, tx: 0, ty: 0 });
  assert.equal(ds.keptCompatible, 'none');
  const s = await c.getState();
  assert.deepEqual([s.mode.mode, s.mode.session, s.mode.board, s.mode.monitorId], ['draw', ds.session, false, 0]);
  const isl = seen.at(-1).island;
  assert.deepEqual([isl.kind, isl.variant, isl.text, isl.penColor, isl.penWidth], ['mode', 'draw', '판서 · 펜', 'R', '4px']);
  await c.drawReady(ds.session, 12);
  await c.drawReady(ds.session + 1, 12);
  assert.equal(c.drawLog.filter((l) => l.type === 'ready').length, 1);
});

test('칠판은 배경 주소 없이 흰 바탕과 쪽 표시', async () => {
  const c = createFakeClient({ frameUrl: 'frame.png' });
  const seen = [];
  c.subscribe((e) => seen.push(e));
  await c.run('board');
  const ds = seen.find((e) => e.type === 'draw').draw;
  assert.equal(ds.board, true);
  assert.equal(ds.monitor.frameUrl, undefined);
  assert.deepEqual([seen.at(-1).island.text, seen.at(-1).island.value], ['칠판 · 도트 화이트', '1 / 1']);
});

test('끝내기: 항목이 있으면 보관 + 섬, 다음 판서에서 같은 모니터로 복원', async () => {
  const c = createFakeClient();
  const seen = [];
  c.subscribe((e) => seen.push(e));
  await c.run('draw');
  let s = await c.getState();
  await c.drawFinish({ session: s.mode.session, keep: true, kept: { document: inkDoc(2) } });
  assert.equal((await c.getState()).mode.mode, 'idle');
  assert.equal(seen.at(-1).island.text, '판서를 보관했어요 · Alt+Shift+1');
  assert.equal(c.keptInk.document.pages[0].items.length, 2);

  await c.run('draw');
  const ds = seen.filter((e) => e.type === 'draw').at(-1).draw;
  assert.deepEqual([ds.hasKept, ds.keptCompatible], [true, 'same']);
  assert.equal(seen.at(-1).island.detail, 'Ctrl+Shift+R 이전 판서');
  const before = seen.length;
  const r = await c.drawRestore(ds.session);
  assert.equal(r.status, 'same');
  assert.equal(r.kept.document.pages[0].items.length, 2);
  assert.equal(seen.length, before, '불러왔어요 문구는 엔진 몫(restoreKept → drawIsland)');
  // 빈 판서로 끝내면 덮지 않고, 보관 섬도 없다
  await c.drawFinish({ session: ds.session, keep: true, kept: { document: inkDoc(0) } });
  assert.equal(seen.at(-1).island.kind, 'end');
  assert.equal(c.keptInk.document.pages[0].items.length, 2);
  // 설정을 끄면 보관하지 않고 있던 것도 지운다
  await c.updateSetting('draw.keep', false);
  await c.run('draw');
  s = await c.getState();
  await c.drawFinish({ session: s.mode.session, keep: true, kept: { document: inkDoc(3) } });
  assert.equal(c.keptInk, null);
});

test('먼저 끝난 세션(잠금·다른 모드 키)의 늦은 끝은 한 번만 조용히 보관', async () => {
  const c = createFakeClient();
  const seen = [];
  c.subscribe((e) => seen.push(e));
  await c.run('draw');
  const session = (await c.getState()).mode.session;
  c.simulateLock();
  assert.equal((await c.getState()).mode.mode, 'idle');
  await c.drawFinish({ session, keep: true, kept: { document: inkDoc(1) } });
  assert.equal(c.keptInk.document.pages[0].items.length, 1);
  assert.equal(seen.at(-1).island.kind, 'end', '잠금이면 보관 섬 없음');
  await c.drawFinish({ session, keep: true, kept: { document: inkDoc(5) } });
  assert.equal(c.keptInk.document.pages[0].items.length, 1, '두 번째 끝은 무시');
  // 판서 중 캡처 = 판서를 끝내고 캡처
  await c.run('draw');
  const drawing = (await c.getState()).mode.session;
  await c.run('capture.region');
  assert.equal((await c.getState()).mode.mode, 'capture');
  await c.drawFinish({ session: drawing, keep: true, kept: { document: inkDoc(4) } });
  assert.equal(c.keptInk.document.pages[0].items.length, 4);
});

test('직전 판서 열기: 열자마자 복원, 판서 중이면 같은 세션을 복원 표시로', async () => {
  const c = createFakeClient();
  const seen = [];
  c.subscribe((e) => seen.push(e));
  await c.run('draw.restore');
  const first = seen.filter((e) => e.type === 'draw').at(-1).draw;
  assert.equal(first.restoreOnOpen, true);
  assert.equal((await c.drawRestore(first.session)).status, 'none');
  assert.equal(seen.at(-1).island.text, '불러올 판서가 없어요');
  await c.run('draw.restore');
  const again = seen.filter((e) => e.type === 'draw').at(-1).draw;
  assert.deepEqual([again.session, again.restoreOnOpen], [first.session, true]);
});

test('내보내기는 늘 모니터 전체 원본 바이트 — 길이·크기를 검사하고 복사·저장 섬', async () => {
  const c = createFakeClient();
  const seen = [];
  c.subscribe((e) => seen.push(e));
  const full = 1920 * 1080 * 4;
  assert.equal((await c.drawExport('copy', new Uint8Array(full), { w: 1920, h: 1080 })).ok, false, '판서 중이 아니면 거절');
  await c.run('draw');
  const session = (await c.getState()).mode.session;
  assert.deepEqual(await c.drawExport('copy', new Uint8ClampedArray(full), { w: 1920, h: 1080, session }), { ok: true });
  assert.deepEqual([seen.at(-1).island.text, seen.at(-1).island.value], ['복사했어요', '1920×1080']);
  const saved = await c.drawExport('save', new ArrayBuffer(full), { w: 1920, h: 1080 });
  assert.equal(saved.ok, true);
  assert.match(saved.name, /\.png$/);
  assert.equal((await c.drawExport('save', new Uint8Array(full - 1), { w: 1920, h: 1080 })).ok, false, '길이가 틀리면 거절');
  assert.deepEqual(await c.drawExport('copy', new Uint8Array(32), { w: 4, h: 2 }), { ok: false, error: 'not monitor size' }, '확대 중 보이는 부분만은 거절');
  assert.equal((await c.getState()).mode.mode, 'draw', '내보내기는 판서를 끝내지 않는다');
});

test('판서 섬 조각과 안내, 펜 지연 기록', async () => {
  const c = createFakeClient();
  const seen = [];
  c.subscribe((e) => seen.push(e));
  await c.drawIsland({ zoom: 2 });
  assert.equal(seen.length, 0, '판서 중이 아니면 무시');
  await c.run('draw');
  await c.drawIsland({ color: 'G', zoom: 1.75, notice: '수평으로 맞췄어요' });
  const [mode, notice] = seen.slice(-2).map((e) => e.island);
  assert.deepEqual([mode.kind, mode.penColor, mode.value], ['mode', 'G', '×1.75']);
  assert.deepEqual([notice.kind, notice.text], ['info', '수평으로 맞췄어요']);
  await c.drawIsland({ tool: 'eraser', zoom: 2 });
  assert.deepEqual([seen.at(-1).island.text, seen.at(-1).island.penColor, seen.at(-1).island.value], ['판서 · 지우개', 'G', '×2.0']);
  await c.drawPenMetrics({ n: 120, p50: 7.5, p95: 13.25, max: 40 });
  assert.equal(c.drawLog.at(-1).line, 'pen latency n=120 p50=7.5 p95=13.3 max=40.0 ms');

  // 멈춤 도형 제안 → 섬 [바꾸기] → 오버레이 엔진 명령
  await c.drawIsland({ suggestion: '원으로 바꿀까요? · Enter' });
  assert.deepEqual([seen.at(-1).island.text, seen.at(-1).island.button.action], ['원으로 바꿀까요? · Enter', 'draw.acceptSuggestion']);
  await c.run('draw.acceptSuggestion');
  const cmd = seen.at(-1);
  assert.deepEqual([cmd.type, cmd.command, cmd.session], ['drawCommand', 'acceptSuggestion', (await c.getState()).mode.session]);
  await c.drawIsland({ notice: '판서를 모두 지웠어요', noticeAction: 'undo' });
  assert.equal(seen.at(-1).island.button.action, 'draw.undo');
  assert.equal(seen.at(-2).island.button, undefined, '제안 없이 오면 걷힌다');

  // 4초 물러남(idleDim)·커서 회피(avoid) 전달 + 칠판 색 점
  await c.drawIsland({ idleDim: true, avoid: true });
  assert.equal(seen.at(-1).island.idleDim, true);
  assert.equal(seen.at(-1).island.avoid, true);
  await c.drawIsland({ background: 'black', color: 'W', idleDim: false, avoid: false });
  assert.deepEqual(
    [seen.at(-1).island.variant, seen.at(-1).island.penColor, seen.at(-1).island.text, seen.at(-1).island.idleDim, seen.at(-1).island.avoid],
    ['board', 'W', '칠판 · 블랙 슬레이트', false, false],
  );
});

test('결과 섬 HEX 칩과 주황 잔상 0.4초 이벤트를 흉내 낸다', async () => {
  const c = createFakeClient();
  const seen = [];
  c.subscribe((e) => seen.push(e));

  await c.run('capture.region');
  await c.captureInput({ type: 'move', x: 800, y: 500 });
  await c.captureInput({ type: 'command', name: 'copy' });

  const afterimage = seen.find((e) => e.type === 'afterimage')?.afterimage;
  assert.ok(afterimage, '복사 확정 직후 주황 잔상 이벤트가 온다');
  assert.equal(afterimage.durationMs, 400);
  assert.equal(afterimage.rect.w, 720);

  const toast = seen.at(-1).toast;
  assert.equal(toast.hex, '#FFFFFF');
  assert.equal(toast.width, 720);

  await c.run('capture.copyHex');
  assert.equal(seen.at(-1).island.kind, 'result');
  assert.equal(seen.at(-1).island.text, '#FFFFFF 복사했어요');

  // 취소에는 잔상이 뜨지 않는다
  seen.length = 0;
  await c.run('capture.region');
  await c.captureInput({ type: 'command', name: 'cancel' });
  assert.equal(seen.some((e) => e.type === 'afterimage'), false);
});

test('이어받기 흉내: 결과 섬 [판서로]는 고른 범위를 꽉 차게, 확대 중 판서는 그 배율 그대로', async () => {
  const c = createFakeClient();
  const seen = [];
  c.subscribe((e) => seen.push(e));

  // 결과 토스트 [그리기로] — 2행(720×40)을 화면 88%에: min(0.88·1920/720, 0.88·1080/40) = 2.346… → 2.34
  await c.run('capture.region');
  await c.captureInput({ type: 'move', x: 800, y: 500 });
  await c.captureInput({ type: 'command', name: 'copy' });
  const toast = seen.at(-1).toast;
  assert.equal(toast.canDraw, true);
  assert.equal(toast.drawKey, 'Ctrl+1');
  await c.run('capture.toDraw');
  const draw = seen.filter((e) => e.type === 'draw').at(-1).draw;
  assert.equal(draw.initialView.s, 2.34);
  assert.equal((await c.getState()).mode.mode, 'draw');
  assert.equal(seen.filter((e) => e.type === 'island').at(-1).island.value, '×2.34');
  // 한 번 쓰면 없다
  await c.drawFinish({ session: draw.session, keep: false });
  await c.run('capture.toDraw');
  assert.equal(seen.at(-1).island.text, '판서로 넘길 캡처가 없어요');

  // 확대 중 판서 = 가운데 확대 그대로(시작 1.2× + 휠 여덟 칸(+0.8) = ×2)
  await c.run('zoom');
  await c.zoomInput({ type: 'wheel', dy: -8 });
  await c.run('draw');
  const fromZoom = seen.filter((e) => e.type === 'draw').at(-1).draw;
  assert.deepEqual(fromZoom.initialView, { s: 2, tx: -960, ty: -540 });
  assert.equal(seen.filter((e) => e.type === 'zoom').at(-1).zoom, null, '확대는 끝난다');
  await c.drawFinish({ session: fromZoom.session, keep: false });

  // 키로 연 판서는 1×
  await c.run('draw');
  assert.deepEqual(seen.filter((e) => e.type === 'draw').at(-1).draw.initialView, { s: 1, tx: 0, ty: 0 });
});

test('온보딩 단계와 맥 권한 흉내: perm.refresh는 바뀔 때만 알리고 settings.reveal은 무시한다', async () => {
  const c = createFakeClient({
    platform: 'macos',
    permissions: { screen: false, accessibility: false, screenRevoked: true, accessibilityRevoked: false },
  });
  const seen = [];
  c.subscribe((e) => seen.push(e));

  assert.equal((await c.updateSetting('onboarding.step', 2)).ok, true);
  assert.equal((await c.updateSetting('onboarding.step', 9)).ok, false);
  assert.equal((await c.getState()).settings['onboarding.step'], 2);

  await c.run('perm.refresh');
  assert.equal(seen.filter((e) => e.type === 'state').length, 1, '권한 변화가 없으면 state를 다시 보내지 않는다');

  await c.run('perm.accessibility');
  await c.run('perm.refresh');
  let s = await c.getState();
  assert.equal(s.permissions.accessibility, true);
  assert.equal(s.permissions.screen, false);

  await c.run('perm.screen');
  await c.run('perm.refresh');
  s = await c.getState();
  assert.equal(s.permissions.screen, true);
  assert.equal(s.permissions.screenRevoked, false);

  // screenNeedsRelaunch면 app.relaunch로 켜진다
  const c2 = createFakeClient({
    platform: 'macos',
    permissions: { screen: false, accessibility: true },
    screenNeedsRelaunch: true,
  });
  await c2.run('perm.screen');
  await c2.run('perm.refresh');
  assert.equal((await c2.getState()).permissions.screen, false);
  await c2.run('app.relaunch');
  assert.equal((await c2.getState()).permissions.screen, true);

  // settings.reveal은 섬 알림 없이 조용히 무시된다
  const beforeReveal = seen.length;
  await c.run('settings.reveal');
  assert.equal(seen.length, beforeReveal);
});

test('맥 미리보기 OS 분기: 추천 키·예외 앱·경로·가져오기·섬 표기·시스템 글꼴', async () => {
  const mac = createFakeClient({ platform: 'macos', frameUrl: 'frame.png' });
  const s = await mac.getState();
  assert.equal(s.settings['output.folder'], '~/Pictures/Shookshok');
  assert.deepEqual(s.settings['capture.excluded'], [{ exe: 'Example Recorder', mode: 'exclude', auto: false }]);
  assert.equal(s.location.path, '~/Library/Application Support/Shookshok/settings.json');

  const bad = await mac.setShortcut('active', 'Ctrl+1');
  assert.equal(bad.ok, false);
  assert.ok(bad.suggestions.length > 0);
  assert.ok(bad.suggestions.every((k) => k.includes('Cmd+') || k.includes('Option+')));

  const preview = await mac.previewImport();
  assert.equal(preview.path, '~/Desktop/Shookshok-settings-2026-11-25.json');
  const activeChange = preview.changes.find((c) => c.path === 'shortcuts.active');
  assert.equal(activeChange?.after, 'Cmd+Option+F2');

  const seen = [];
  mac.subscribe((e) => seen.push(e));

  await mac.run('zoom');
  const zoomIsl = seen.filter((e) => e.type === 'island').at(-1).island;
  assert.ok(zoomIsl.hints.some((h) => h.key === '좌클릭'));
  const macNoTap = createFakeClient({ platform: 'macos', frameUrl: 'frame.png', permissions: { screen: true, accessibility: false } });
  const noTapSeen = [];
  macNoTap.subscribe((e) => noTapSeen.push(e));
  await macNoTap.run('zoom');
  assert.ok(noTapSeen.filter((e) => e.type === 'island').at(-1).island.hints.some((h) => h.key === '⌃1'));

  await mac.setHotkeysEnabled(false);
  assert.equal(seen.at(-1).island.detail, '⌥`');

  await mac.run('capture.region');
  await mac.captureInput({ type: 'command', name: 'copy' });
  const copyToast = seen.at(-1).toast;
  assert.equal(copyToast.kind, 'copy');
  assert.equal(copyToast.drawKey, 'Ctrl+1');
  assert.equal(copyToast.targetFolder, '~/Pictures/Shookshok');

  await mac.run('folder.pick');
  assert.equal((await mac.getState()).settings['output.folder'], '~/Desktop/수업자료/캡처');

  await mac.resetAll();
  assert.equal((await mac.getState()).settings['output.folder'], '~/Pictures/Shookshok');

  const fonts = await mac.systemFonts();
  assert.ok(Array.isArray(fonts) && fonts.includes('Apple SD Gothic Neo'));
});

test('캡처 주석 되살리기(R2-UNDO-1)와 문제 보고용 기록 묶기(R2-DIAG-1)', async () => {
  const c = createFakeClient({ platform: 'macos', frameUrl: 'frame.png' });
  const seen = [];
  c.subscribe((e) => seen.push(e));

  await c.run('capture.region');
  const s1 = seen.find((e) => e.type === 'overlay').overlay.session;
  await c.captureInput({ type: 'down', x: 100, y: 100, button: 0 });
  await c.captureInput({ type: 'move', x: 400, y: 300 });
  await c.captureInput({ type: 'up', x: 400, y: 300, button: 0 });
  const doc = { monitorId: 0, anchor: { x: 100, y: 100 }, document: { pages: [{ id: 'page-1', items: [{ id: 's1' }] }] } };
  await c.captureAnnotations(s1, 0, 1, doc);

  await c.captureInput({ type: 'command', name: 'cancel' });
  assert.equal((await c.getState()).mode.mode, 'idle');
  const undoIsland = seen.filter((e) => e.type === 'island').at(-1).island;
  assert.equal(undoIsland.text, '주석을 지웠어요');
  assert.equal(undoIsland.button?.action, 'capture.restore');
  assert.equal(undoIsland.durationMs, 5000);

  await c.run('capture.restore');
  assert.equal((await c.getState()).mode.mode, 'capture');
  const restoredOv = seen.filter((e) => e.type === 'overlay').at(-1).overlay;
  assert.deepEqual(restoredOv.restoredAnnotations, [doc]);
  assert.equal(seen.filter((e) => e.type === 'capture').at(-1).view.phase, 'confirmed');

  // 기록 묶기: 한국어/영어 이름·단축키 포함 여부·저장 섬
  const rKo = await c.exportDiagnostics({ includeShortcuts: true });
  assert.equal(rKo.ok, true);
  assert.match(rKo.name, /^Shookshok-기록-\d{4}-\d{2}-\d{2}\.zip$/);
  const diagIsl = seen.filter((e) => e.type === 'island').at(-1).island;
  assert.equal(diagIsl.text, '다운로드 폴더에 저장했어요');
  assert.equal(diagIsl.button?.action, 'diag.openFolder');

  await c.updateSetting('general.lang', 'en');
  const rEn = await c.exportDiagnostics({ includeShortcuts: false });
  assert.equal(rEn.ok, true);
  assert.match(rEn.name, /^Shookshok-logs-\d{4}-\d{2}-\d{2}\.zip$/);
  assert.deepEqual(c.diagLog.map((d) => d.includeShortcuts), [true, false]);
});

test('최근 다섯 장에서 고른 그림을 열고 찍은 지 30분이 된 항목만 비운다', async (t) => {
  t.mock.timers.enable({ apis: ['Date', 'setTimeout'], now: 60_000 });
  const c = createFakeClient();
  const events = [];
  c.subscribe((event) => events.push(event));
  assert.deepEqual((await c.getState()).recentCaptures, []);
  for (let i = 0; i < 6; i++) {
    await c.run('capture.region');
    await c.captureInput({ type: 'move', x: 700 + i * 20, y: 400 });
    await c.captureInput({ type: 'command', name: 'copy' });
    t.mock.timers.tick(1000);
  }
  const entries = (await c.getState()).recentCaptures;
  assert.deepEqual(entries.map((e) => e.id), [6, 5, 4, 3, 2]);
  assert.equal(entries[4].capturedAt, 61);
  assert.deepEqual(Object.keys(entries[4]).sort(), ['capturedAt', 'id', 'thumbUrl']);
  await c.run('capture.reopen', 2);
  const selected = events.findLast((e) => e.type === 'draw').draw;
  const selectedThumb = decodeURIComponent(entries[4].thumbUrl).match(/viewBox="[^"]+"/)[0];
  assert.ok(decodeURIComponent(selected.monitor.frameUrl).includes(selectedThumb));
  assert.equal(selected.restoreOnOpen, false);
  t.mock.timers.tick(30 * 60_000 - 5000);
  assert.deepEqual(events.findLast((e) => e.type === 'state').state.recentCaptures.map((e) => e.id), [6, 5, 4, 3]);
  await c.run('capture.reopen', 2);
  assert.equal((await c.getState()).mode.session, selected.session);
  c.simulateLock();
  assert.deepEqual((await c.getState()).recentCaptures, []);
});

test('이동형 업데이트 팝업: 상태 조회 · 설치 진행 이벤트 · 재시도 · 오늘은 그만 스누즈', async (t) => {
  t.mock.timers.enable({ apis: ['Date', 'setTimeout'], now: new Date('2026-12-05T09:00:00Z').getTime() });
  const c = createFakeClient();
  const updates = [];
  c.subscribe((e) => {
    if (e.type === 'update') updates.push(e.update);
  });

  const initial = await c.getUpdateState();
  assert.equal(initial.status, 'available');
  assert.equal(initial.revision, 1);
  assert.equal(initial.actionKind, 'install');
  assert.ok(initial.offerId);
  assert.equal(initial.currentVersion, '2.1.10');
  assert.equal(initial.nextVersion, '2.1.10');
  assert.equal(initial.notes.highlights.length, 2);

  const checkFinished = [];
  c.subscribe((e) => {
    if (e.type === 'updateCheckFinished') checkFinished.push(e.result);
  });
  await c.run('update.check', undefined, { requestId: 'req-fake-1' });
  assert.deepEqual(checkFinished, [{ requestId: 'req-fake-1', outcome: 'available' }]);
  assert.deepEqual(await c.getUpdateCheckResult('req-fake-1'), { requestId: 'req-fake-1', outcome: 'available' });

  await c.run('update.install', undefined, { offerId: initial.offerId });
  assert.equal(updates.at(-1).status, 'downloading');
  assert.equal(updates.at(-1).steps.download, 'active');

  await c.run('update.cancel', undefined, { offerId: initial.offerId });
  assert.equal((await c.getUpdateState()).status, 'available');

  await c.run('update.install', undefined, { offerId: initial.offerId });
  assert.equal(updates.at(-1).status, 'downloading');
  assert.equal(updates.at(-1).steps.download, 'active');

  t.mock.timers.tick(700);
  assert.equal(updates.at(-1).status, 'verifying');
  assert.equal(updates.at(-1).steps.verify, 'active');

  t.mock.timers.tick(300);
  assert.equal(updates.at(-1).status, 'ready');
  assert.equal(updates.at(-1).signatureState, 'verified');
  assert.equal(updates.at(-1).steps.verify, 'done');

  c.setUpdateState({ status: 'error', signatureState: 'failed', error: { step: 'download', message: 'timeout' } });
  assert.equal((await c.getUpdateState()).status, 'error');
  await c.run('update.retry');
  assert.equal(updates.at(-1).status, 'downloading');
  t.mock.timers.tick(1000);
  assert.equal((await c.getUpdateState()).status, 'ready');

  await c.run('update.snooze');
  assert.equal((await c.getState()).settings['update.snooze'], '2026-12-05');
});

test('F2 빠른 캡처 모드·전용 폴더·인플레이스 모핑·토스트 끔 설정', async () => {
  const c = createFakeClient({ frameUrl: 'frame.png' });
  const events = [];
  c.subscribe((e) => events.push(e));

  // 기본 F2(screen + copy)
  await c.run('capture.window');
  assert.equal((await c.getState()).mode.mode, 'idle');
  let toast = events.findLast((e) => e.type === 'captureToast').toast;
  assert.deepEqual([toast.source, toast.kind, toast.width, toast.height, toast.morphed], ['quickScreen', 'copy', 1920, 1080, false]);

  // [파일로 저장] 인플레이스 전환
  await c.run('capture.saveLast');
  toast = events.findLast((e) => e.type === 'captureToast').toast;
  assert.deepEqual([toast.kind, toast.morphed], ['save', true]);

  // [다른 위치…] 저장 시 다이얼로그 일시 정지 이벤트 발행 + 기본 폴더 미변경
  await c.run('folder.pickQuick');
  assert.equal((await c.getState()).settings['capture.quickFolder'], 'D:\\빠른캡처');
  await c.run('capture.saveLastAs');
  const dialogs = events.filter((e) => e.type === 'captureToastDialog').map((e) => e.open);
  assert.deepEqual(dialogs, [true, false]);
  assert.equal((await c.getState()).settings['capture.quickFolder'], 'D:\\빠른캡처');

  // F2 active + both -> 전용 폴더 사용 + [클립보드에 복사] morph 테스트
  await c.updateSetting('capture.quickMode', 'active');
  await c.updateSetting('capture.quickResult', 'save');
  await c.run('capture.window');
  toast = events.findLast((e) => e.type === 'captureToast').toast;
  assert.deepEqual([toast.source, toast.kind, toast.width, toast.height, toast.targetFolder], ['activeWindow', 'save', 1440, 820, 'D:\\빠른캡처']);
  await c.run('capture.copyLast');
  toast = events.findLast((e) => e.type === 'captureToast').toast;
  assert.deepEqual([toast.kind, toast.morphed], ['both', true]);

  // F2 pick -> 창 고르기 오버레이 진입
  await c.updateSetting('capture.quickMode', 'pick');
  await c.run('capture.window');
  assert.equal((await c.getState()).mode.mode, 'capture');
  await c.run('capture.cancel');

  // 전용 폴더 초기화 및 toastDuration=off
  await c.run('folder.resetQuick');
  assert.equal((await c.getState()).settings['capture.quickFolder'], '');
  await c.updateSetting('capture.toastDuration', 'off');
  const prevCount = events.filter((e) => e.type === 'captureToast').length;
  await c.updateSetting('capture.quickMode', 'screen');
  await c.run('capture.window');
  assert.equal(events.filter((e) => e.type === 'captureToast').length, prevCount);
});

test('칠판 세션 동기 필드와 선예약 티켓(drawExportReserve→Esc→drawExport)을 지원한다', async () => {
  const c = createFakeClient();
  const events = [];
  c.subscribe((e) => events.push(e));
  await c.updateSetting('board.defaultTemplate', 'blue-dot');
  await c.updateSetting('board.autoInkColor', true);
  await c.run('board');
  const drawEv = events.findLast((e) => e.type === 'draw').draw;
  assert.equal(drawEv.boardTemplate, 'blue-dot');
  assert.equal(drawEv.autoInkColor, true);
  assert.equal(drawEv.initialDrawColor, 'R');
  const islandEv = events.findLast((e) => e.type === 'island').island;
  assert.equal(islandEv.text, '칠판 · 네이비 도트');
  assert.equal(islandEv.penHex, '#FFFFFF');

  const rsv1 = await c.drawExportReserve('copy', 1920, 1080, drawEv.session);
  const rsv2 = await c.drawExportReserve('copy', 1920, 1080, drawEv.session);
  assert.equal(rsv1.ok, true);
  assert.equal(rsv2.ok, true);

  await c.drawFinish({ session: drawEv.session, action: 'exit', keep: false });
  const rgba = new Uint8Array(1920 * 1080 * 4);
  const stale = await c.drawExport('copy', rgba, { w: 1920, h: 1080, session: drawEv.session, ticket: rsv1.ticket });
  assert.equal(stale.ok, false);
  assert.equal(stale.error, 'superseded');
  const ok = await c.drawExport('copy', rgba, { w: 1920, h: 1080, session: drawEv.session, ticket: rsv2.ticket });
  assert.equal(ok.ok, true);
});

test('익명 사용 통계 미리보기 기록 및 옵트아웃 시 즉시 폐기', async () => {
  const c = createFakeClient({ channel: 'msix-store' });
  let snap = await c.getTelemetryPreview();
  assert.equal(snap.enabled, true);
  assert.equal(snap.channel, 'win-store');
  assert.equal(snap.items.length, 0);

  await c.analyticsTrack('ui_surface_opened', { surface: 'settings_tab', key: 'general' });
  await c.analyticsTrack('onboarding_step', { step: '1' });
  snap = await c.getTelemetryPreview();
  assert.equal(snap.items.length, 2);
  assert.equal(snap.items[0].event, 'onboarding_step');

  await c.updateSetting('telemetry.enabled', false);
  await c.analyticsTrack('ui_surface_opened', { surface: 'help_card', key: 'capture' });
  snap = await c.getTelemetryPreview();
  assert.equal(snap.enabled, false);
  assert.equal(snap.items.length, 0);
});

test('관리자 통계: 기본은 키 파일 없음, 조회는 NOT_CONFIGURED로 거부하고 바꾼 응답을 돌려준다', async () => {
  const c = createFakeClient();
  const st = await c.adminStatsStatus();
  assert.equal(st.present, false);
  assert.equal(st.ready, false);
  await assert.rejects(c.adminStatsQuery('SELECT 1'), (e) => e.code === 'NOT_CONFIGURED');

  /** @type {Array<[string, boolean]>} */
  const calls = [];
  c.setAdminStats({
    status: { supported: true, present: true, ready: true, projectId: '1' },
    query: async (sql, force) => {
      calls.push([sql, force]);
      return { results: [[1]] };
    },
  });
  assert.equal((await c.adminStatsStatus()).ready, true);
  assert.deepEqual(await c.adminStatsQuery('SELECT 1', true), { results: [[1]] });
  assert.deepEqual(calls, [['SELECT 1', true]]);
});

test('관리자 통계 내보내기·링크: 저장했다고 치고 이름·크기와 주소만 기록한다', async () => {
  const c = createFakeClient();
  const res = await c.adminStatsSaveReport('리포트.xlsx', new Uint8Array([1, 2, 3]));
  assert.equal(res.saved, true);
  assert.match(String(res.path), /리포트\.xlsx$/);
  await c.adminStatsSaveReport('a.csv', 'TWFu');
  assert.deepEqual(c.adminStatsReports, [
    { fileName: '리포트.xlsx', bytes: 3 },
    { fileName: 'a.csv', bytes: 3 },
  ]);

  c.setAdminStats({ saveReport: async () => ({ saved: false }) });
  assert.deepEqual(await c.adminStatsSaveReport('b.json', new Uint8Array([1])), { saved: false });
  assert.equal(c.adminStatsReports.length, 2);

  await c.adminStatsOpenLink('https://shookshok.link/');
  assert.deepEqual(c.adminStatsLinks, ['https://shookshok.link/']);
});

test('저장 폴더 통계(getStorageStats)와 영역 기록 개수(historyCount)를 반환·갱신한다', async () => {
  const c = createFakeClient();
  const s0 = await c.getState();
  assert.equal(s0.defaultOutputFolder, 'C:\\Users\\…\\Pictures\\Shookshok');
  assert.equal(s0.historyCount, 3);
  const st0 = await c.getStorageStats();
  assert.equal(st0.folder, s0.defaultOutputFolder);
  assert.equal(st0.imageCount, 12);
  assert.equal(st0.exists, true);

  await c.run('capture.history.clear');
  assert.equal((await c.getState()).historyCount, 0);
});

test('핀 8방향 리사이즈·100% 원복·선택 복사·외부 서식 툴바 이벤트 왕복을 지원한다', async () => {
  const c = createFakeClient();
  const events = [];
  c.subscribe((e) => events.push(e));
  await c.run('capture.region');
  await c.captureInput({ type: 'move', x: 800, y: 500 });
  await c.captureInput({ type: 'command', name: 'pin' });

  assert.deepEqual(await c.pinResizeStart(1, 'se'), { ok: true, direct: false });
  assert.deepEqual(await c.pinResizeStart(999, 'se'), { ok: false, direct: false });
  const step = await c.pinResizeStep(1, false);
  assert.ok(step.w > 720);
  assert.equal(step.aspectFree, false);
  const end = await c.pinResizeEnd(1);
  assert.equal(end.zoom, 100);
  const reset = await c.pinResetSize(1);
  assert.equal(reset.w, 720);

  const seq = await c.pinToolbarOpen(1, { mode: 'selection', hasSelection: true, format: { bold: false } });
  assert.ok(seq > 0);
  assert.equal(events.findLast((e) => e.type === 'pinToolbarOpen').payload.mode, 'selection');
  await c.pinToolbarCommand(seq, { type: 'bold' });
  assert.equal(events.findLast((e) => e.type === 'pinToolbarCmd').cmd.type, 'bold');
  await c.pinToolbarSetFocusable(seq, true);
  assert.equal(events.findLast((e) => e.type === 'pinToolbarState').focusBorrowed, true);
  await c.pinToolbarClose(1);
  assert.equal(events.findLast((e) => e.type === 'pinToolbarState').open, false);
});

test('저장 해상도 target_size 규칙(half·max1920·4:1 긴 띠·logical1x)과 모핑 크기 갱신', async () => {
  const c = createFakeClient();
  const events = [];
  c.subscribe((e) => events.push(e));

  // half: 1px 최소 보존, 1920x1080 → 960x540
  await c.updateSetting('output.scaleMode', 'half');
  await c.updateSetting('capture.result', 'save');
  await c.run('capture.desktop');
  let toast = events.findLast((e) => e.type === 'captureToast').toast;
  assert.deepEqual([toast.width, toast.height, toast.scaleMode], [960, 540, 'half']);

  // max1920: 1920x1080은 그대로, 4:1 초과 긴 띠 스크롤은 짧은 변 기준
  await c.updateSetting('output.scaleMode', 'max1920');
  await c.run('capture.scroll');
  let ov = events.findLast((e) => e.type === 'overlay').overlay;
  await c.captureInput({ type: 'finishCustom', session: ov.session, points: [{ x: 100, y: 100 }, { x: 499, y: 899 }] });
  await c.run('capture.scrollFinish');
  toast = events.findLast((e) => e.type === 'captureToast').toast;
  // 400 x (800*3=2400) -> 비율 6:1 (>4:1), 짧은 변 400 <= 1920 이므로 축소 없이 유지
  assert.deepEqual([toast.width, toast.height, toast.source], [400, 2400, 'scroll']);

  // logical1x: copy에서는 원본 크기, saveLastWith(half)로 모핑하면 절반 크기
  await c.updateSetting('capture.result', 'copy');
  await c.updateSetting('output.scaleMode', 'native');
  await c.run('capture.fixed');
  ov = events.findLast((e) => e.type === 'overlay').overlay;
  await c.captureInput({ type: 'finishCustom', session: ov.session, points: [{ x: 500, y: 400 }] });
  toast = events.findLast((e) => e.type === 'captureToast').toast;
  assert.deepEqual([toast.kind, toast.width, toast.height], ['copy', 640, 480]);
  await c.saveLastWith(toast.id, { format: 'png', quality: 'balanced', scaleMode: 'half' }, false);
  toast = events.findLast((e) => e.type === 'captureToast').toast;
  assert.deepEqual([toast.kind, toast.morphed, toast.width, toast.height, toast.scaleMode], ['save', true, 320, 240, 'half']);
});

test('캡처별 「이미지 파일 저장 시」: 영역·빠른 캡처는 각자 직접 설정, 빈 항목·꺼짐은 파일·저장 값', async () => {
  const c = createFakeClient();
  const events = [];
  c.subscribe((e) => events.push(e));
  const lastToast = () => events.findLast((e) => e.type === 'captureToast').toast;
  for (const [k, v] of [
    ['output.format', 'png'],
    ['output.scaleMode', 'native'],
    ['capture.quickResult', 'save'],
    ['capture.quickOutputCustom', true],
    ['capture.quickFormat', 'webp'],
    ['capture.outputCustom', true],
    ['capture.format', 'jpg'],
  ]) {
    await c.updateSetting(k, v);
  }

  // 빠른 캡처(화면 전체): 빠른 캡처 묶음(WebP), 비운 해상도는 파일·저장 값(원본)
  await c.run('capture.window');
  let toast = lastToast();
  assert.deepEqual([toast.kind, toast.source, toast.format, toast.scaleMode], ['save', 'quickScreen', 'webp', 'native']);

  // 영역 캡처 저장: 영역 묶음(JPG)
  await c.run('capture.region');
  await c.captureInput({ type: 'move', x: 800, y: 500 });
  await c.captureInput({ type: 'down', x: 800, y: 500, button: 0 });
  await c.captureInput({ type: 'up', x: 800, y: 500, button: 0 });
  await c.captureInput({ type: 'command', name: 'save' });
  toast = lastToast();
  assert.deepEqual([toast.source, toast.format], ['region', 'jpg']);

  // 빠른 캡처 묶음을 끄면 파일·저장 값(PNG)
  await c.updateSetting('capture.quickOutputCustom', false);
  await c.run('capture.window');
  assert.equal(lastToast().format, 'png');
});

test('고정 영역 설정 검증·자유형 최소 안내·스크롤 진행 섬 [완료]/[취소]', async () => {
  const c = createFakeClient();
  const events = [];
  c.subscribe((e) => events.push(e));

  assert.equal((await c.updateSetting('capture.fixedWidth', 0)).ok, false);
  assert.equal((await c.updateSetting('capture.fixedWidth', 9000)).ok, false);
  assert.equal((await c.updateSetting('capture.fixedWidth', 640.5)).ok, false);
  assert.equal((await c.updateSetting('capture.fixedWidth', 800)).ok, true);
  assert.equal((await c.getState()).settings['capture.fixedWidth'], 800);

  // 자유형: 3점 미만이면 안내 섬, 오버레이 유지
  await c.run('capture.freehand');
  const fhOv = events.findLast((e) => e.type === 'overlay').overlay;
  await c.captureInput({ type: 'finishCustom', session: fhOv.session, points: [{ x: 100, y: 100 }, { x: 120, y: 120 }] });
  assert.equal(events.at(-1).island.text, '모양을 조금 더 크게 그려 주세요');
  assert.equal((await c.getState()).mode.mode, 'capture');
  await c.captureInput({
    type: 'finishCustom',
    session: fhOv.session,
    points: [{ x: 100, y: 100 }, { x: 300, y: 100 }, { x: 200, y: 250 }],
  });
  assert.equal((await c.getState()).mode.mode, 'idle');
  assert.equal(events.at(-1).toast.source, 'freehand');

  // 스크롤: 최소 미만 안내 후 정상 드래그 -> 취소 시 결과 토스트 없음
  await c.run('capture.scroll');
  const scOv = events.findLast((e) => e.type === 'overlay').overlay;
  await c.captureInput({ type: 'finishCustom', session: scOv.session, points: [{ x: 100, y: 100 }, { x: 120, y: 140 }] });
  assert.equal(events.at(-1).island.text, '스크롤할 영역을 조금 더 크게 골라 주세요');
  assert.equal((await c.getState()).mode.mode, 'capture');
  await c.captureInput({ type: 'finishCustom', session: scOv.session, points: [{ x: 100, y: 100 }, { x: 300, y: 399 }] });
  const scrollIsl = events.findLast((e) => e.type === 'island').island;
  assert.equal(scrollIsl.variant, 'scroll');
  assert.equal(scrollIsl.button.action, 'capture.scrollFinish');
  assert.equal(scrollIsl.secondaryButton.action, 'capture.scrollCancel');
  const toastCountBeforeCancel = events.filter((e) => e.type === 'captureToast').length;
  await c.run('capture.scrollCancel');
  assert.equal(events.at(-1).island.kind, 'end');
  assert.equal(events.filter((e) => e.type === 'captureToast').length, toastCountBeforeCancel);
});

test('지연 캡처 카운트다운 섬 진행(3→2→1→region)과 재호출 취소', async (t) => {
  t.mock.timers.enable({ apis: ['setInterval', 'setTimeout', 'Date'], now: 10_000 });
  const c = createFakeClient();
  const events = [];
  c.subscribe((e) => events.push(e));

  await c.run('capture.delay');
  assert.deepEqual(
    [events.at(-1).island.variant, events.at(-1).island.countdown],
    ['delay', 3],
  );
  t.mock.timers.tick(1000);
  assert.equal(events.at(-1).island.countdown, 2);
  t.mock.timers.tick(1000);
  assert.equal(events.at(-1).island.countdown, 1);
  t.mock.timers.tick(1000);
  // 마이크로태스크 처리 대기 후 region 오버레이 진입 확인
  await Promise.resolve();
  assert.equal((await c.getState()).mode.mode, 'capture');
  assert.equal(events.findLast((e) => e.type === 'overlay').overlay.kind, 'region');
  await c.run('capture.cancel');

  // 카운트다운 중 재호출 시 취소
  await c.run('capture.delay');
  assert.equal(events.at(-1).island.variant, 'delay');
  await c.run('capture.delay');
  assert.equal(events.at(-1).island.kind, 'info');
  assert.equal(events.at(-1).island.text, '지연 캡처를 취소했어요');
});

test('Windows 기본 창 캡처는 Ctrl+F1(macOS는 F2)이며 1회 전환 알림 액션을 지원한다', async () => {
  const winDefault = await createFakeClient({ platform: 'windows' }).getState();
  const macDefault = await createFakeClient({ platform: 'macos' }).getState();
  assert.equal(winDefault.shortcuts.find((r) => r.id === 'window')?.combo, 'Ctrl+F1');
  assert.equal(macDefault.shortcuts.find((r) => r.id === 'window')?.combo, 'F2');
  assert.equal(winDefault.windowKeyNotice, null);

  // [Ctrl+F1으로 바꾸기] 전환 성공 + 배너 해제
  const notice = { currentCombo: 'F2', recommendedCombo: 'Ctrl+F1', conflictBlocked: false };
  const cSwitch = createFakeClient({ platform: 'windows', windowKeyNotice: notice });
  await cSwitch.setShortcut('window', 'F2');
  assert.equal((await cSwitch.getState()).windowKeyNotice?.recommendedCombo, 'Ctrl+F1');
  await cSwitch.run('shortcut.windowNotice.switch');
  const afterSwitch = await cSwitch.getState();
  assert.equal(afterSwitch.shortcuts.find((r) => r.id === 'window')?.combo, 'Ctrl+F1');
  assert.equal(afterSwitch.windowKeyNotice, null);

  // [F2 그대로 쓰기] 유지 + 결과 섬
  const cKeep = createFakeClient({ platform: 'windows', windowKeyNotice: notice });
  await cKeep.setShortcut('window', 'F2');
  const keepEvents = [];
  cKeep.subscribe((e) => keepEvents.push(e));
  await cKeep.run('shortcut.windowNotice.keep');
  const afterKeep = await cKeep.getState();
  assert.equal(afterKeep.shortcuts.find((r) => r.id === 'window')?.combo, 'F2');
  assert.equal(afterKeep.windowKeyNotice, null);
  assert.equal(keepEvents.at(-1).island.text, '빠른 캡처는 F2로 유지할게요');

  await cKeep.run('settings.openShortcuts');
});

test('기본 단축키 2판: 새 설치는 Ctrl+1~4 · Alt+1~4이고, 기존 사용자 질문은 옛 키 칸만 바꾸거나 그대로 둔다', async () => {
  const win = await createFakeClient({ platform: 'windows' }).getState();
  const combo = (st, id) => st.shortcuts.find((r) => r.id === id)?.combo;
  assert.deepEqual(
    ['draw', 'zoom', 'timer', 'board', 'topmost', 'clipboardVault', 'pin', 'pinToggle'].map((id) => combo(win, id)),
    ['Ctrl+1', 'Ctrl+2', 'Ctrl+3', 'Ctrl+4', 'Alt+1', 'Alt+2', 'Alt+3', 'Alt+4'],
  );
  assert.equal(win.defaultsNotice, null);
  const mac = await createFakeClient({ platform: 'macos' }).getState();
  assert.deepEqual(
    ['draw', 'zoom', 'timer', 'board', 'clipboardVault', 'pin', 'pinToggle'].map((id) => combo(mac, id)),
    ['Ctrl+1', 'Ctrl+2', 'Ctrl+3', 'Ctrl+4', 'Option+2', 'Option+3', 'Option+4'],
  );

  const notice = {
    changes: [
      { id: 'draw', currentCombo: 'Alt+1', recommendedCombo: 'Ctrl+1' },
      { id: 'topmost', currentCombo: 'Alt+Shift+D', recommendedCombo: 'Alt+1' },
    ],
  };
  // [새 키로 바꾸기] → 옛 키 칸만 새 키로, 배너 사라짐, 되돌리기 가능
  const cSwitch = createFakeClient({ platform: 'windows', defaultsNotice: notice });
  assert.equal(combo(await cSwitch.getState(), 'draw'), 'Alt+1');
  assert.equal((await cSwitch.getState()).defaultsNotice?.changes.length, 2);
  await cSwitch.run('shortcut.defaultsNotice.switch');
  const afterSwitch = await cSwitch.getState();
  assert.equal(combo(afterSwitch, 'draw'), 'Ctrl+1');
  assert.equal(combo(afterSwitch, 'topmost'), 'Alt+1');
  assert.equal(afterSwitch.defaultsNotice, null);

  // [지금 키 유지] → 키는 그대로, 배너 사라짐
  const cKeep = createFakeClient({ platform: 'windows', defaultsNotice: notice });
  await cKeep.run('shortcut.defaultsNotice.keep');
  const afterKeep = await cKeep.getState();
  assert.equal(combo(afterKeep, 'draw'), 'Alt+1');
  assert.equal(combo(afterKeep, 'topmost'), 'Alt+Shift+D');
  assert.equal(afterKeep.defaultsNotice, null);

  // 사용자가 직접 바꾼 칸은 질문 목록에서 빠진다
  const cCustom = createFakeClient({ platform: 'windows', defaultsNotice: notice });
  await cCustom.setShortcut('draw', 'Alt+Shift+Q');
  assert.deepEqual((await cCustom.getState()).defaultsNotice?.changes.map((c) => c.id), ['topmost']);
});

test('클립보드 보관함 가짜 클라이언트 명령(list·copy·pin·delete·pause·clear·openSettings)이 동작한다', async () => {
  const c = createFakeClient();
  const events = [];
  c.subscribe((e) => events.push(e));

  const init = await c.vaultList();
  assert.equal(init.entries.length, 14);
  const target = init.entries.find((e) => !e.pinned);
  assert.ok(target);

  await c.vaultCopy(target.id, true);
  const pinned = await c.vaultTogglePin(target.id);
  assert.equal(pinned.entries.find((e) => e.id === target.id)?.pinned, true);

  const paused = await c.vaultPause('15m');
  assert.equal(paused.paused, true);
  const resumed = await c.vaultPause('resume');
  assert.equal(resumed.paused, false);

  const deleted = await c.vaultDelete(target.id);
  assert.equal(deleted.entries.some((e) => e.id === target.id), false);

  const clearedUnpinned = await c.vaultClear(false);
  assert.ok(clearedUnpinned.entries.length >= 1);
  assert.ok(clearedUnpinned.entries.every((e) => e.pinned));

  const clearedAll = await c.vaultClear(true);
  assert.equal(clearedAll.entries.length, 0);

  await c.vaultOpenSettings();
  assert.ok(events.some((e) => e.type === 'settingsTab' && e.tab === 'clipboard'));
});

test('확대 판서 복귀(returnToZoom) 시 배율뿐 아니라 팬 위치(tx·ty)도 승계한다', async () => {
  const c = createFakeClient({ frameUrl: 'frame.png' });
  const seen = [];
  c.subscribe((e) => seen.push(e));

  await c.run('zoom');
  await c.zoomInput({ type: 'wheel', dy: -8 }); // 1.2 -> 2.0
  await c.zoomInput({ type: 'lock' });

  const firstDraw = seen.findLast((e) => e.type === 'draw').draw;
  assert.equal(firstDraw.zoomLinked, true);
  assert.deepEqual(firstDraw.initialView, { s: 2, tx: -960, ty: -540 });

  // 판서 중 배율 2.5× 및 팬 이동(tx = -600, ty = -300 -> ox = 240, oy = 120) 후 확대 복귀
  await c.drawFinish({
    session: firstDraw.session,
    action: 'returnToZoom',
    keep: false,
    view: { s: 2.5, tx: -600, ty: -300 },
  });

  assert.equal((await c.getState()).mode.mode, 'liveZoom');
  const resumedZoom = seen.findLast((e) => e.type === 'zoom').zoom;
  assert.equal(resumedZoom.scale, 2.5);
  assert.equal(Math.abs(resumedZoom.viewport.x - 240 / 1920) < 1e-9, true);
  assert.equal(Math.abs(resumedZoom.viewport.y - 120 / 1080) < 1e-9, true);

  // 다시 확대 판서로 잠그면 복귀한 tx·ty가 그대로 이어진다
  await c.zoomInput({ type: 'lock' });
  const secondDraw = seen.findLast((e) => e.type === 'draw').draw;
  assert.deepEqual(secondDraw.initialView, { s: 2.5, tx: -600, ty: -300 });
});

test('판서 중 영역 캡처(F1) 완료 및 취소 후 재개 시 drawRestore가 resume 스냅샷을 돌려준다', async () => {
  const c = createFakeClient({ frameUrl: 'frame.png' });
  const seen = [];
  c.subscribe((e) => seen.push(e));

  await c.run('draw');
  const firstSession = (await c.getState()).mode.session;

  const req1 = c.simulateDrawCapture('region');
  assert.ok(req1);
  assert.equal(seen.findLast((e) => e.type === 'drawCaptureRequest')?.seq, req1.seq);

  const resumePayload = {
    view: { s: 1.8, tx: -320, ty: -180 },
    tool: 'highlighter',
    color: 'Y',
    document: inkDoc(3),
  };
  await c.drawCaptureReady(
    {
      seq: req1.seq,
      session: firstSession,
      ok: true,
      w: 1920,
      h: 1080,
      zoomed: true,
      board: false,
      format: 'rgba',
      resume: resumePayload,
    },
    new Uint8Array(16),
  );
  assert.equal((await c.getState()).mode.mode, 'capture');

  // 일시 중단된 이전 판서 세션의 언마운트 drawFinish는 보관 판서를 덮어쓰지 않고 무시된다
  await c.drawFinish({ session: firstSession, keep: false, kept: { document: inkDoc(0) } });

  // 1) 캡처 복사 완료 직후 판서 재개
  await c.captureInput({ type: 'command', name: 'copy' });
  assert.equal((await c.getState()).mode.mode, 'draw');
  const resumedDraw1 = seen.findLast((e) => e.type === 'draw').draw;
  assert.equal(resumedDraw1.resumeOnOpen, true);
  assert.deepEqual(resumedDraw1.initialView, { s: 1.8, tx: -320, ty: -180 });

  const restored1 = await c.drawRestore(resumedDraw1.session);
  assert.equal(restored1.status, 'none');
  assert.deepEqual(restored1.resume, resumePayload);

  // 한 번 소비한 뒤 재호출하면 일반 보관 복원 경로로 돌아간다
  const afterConsume = await c.drawRestore(resumedDraw1.session);
  assert.equal(afterConsume.resume, undefined);

  // 2) 판서 중 다시 캡처 진입 후 취소(capture.cancel)해도 판서로 재개된다
  const req2 = c.simulateDrawCapture('region');
  await c.drawCaptureReady(
    {
      seq: req2.seq,
      session: resumedDraw1.session,
      ok: true,
      w: 1920,
      h: 1080,
      format: 'rgba',
      resume: resumePayload,
    },
    new Uint8Array(16),
  );
  assert.equal((await c.getState()).mode.mode, 'capture');
  await c.run('capture.cancel');
  assert.equal((await c.getState()).mode.mode, 'draw');
  const resumedDraw2 = seen.findLast((e) => e.type === 'draw').draw;
  assert.equal(resumedDraw2.resumeOnOpen, true);
  const restored2 = await c.drawRestore(resumedDraw2.session);
  assert.deepEqual(restored2.resume, resumePayload);
});

test('고배율 모니터(scale: 1.5) 시나리오에서 확대 판서 진입 및 복귀 좌표가 논리·물리 배율에 맞게 변환된다', async () => {
  const c = createFakeClient({ scale: 1.5, frameUrl: 'frame.png' });
  const seen = [];
  c.subscribe((e) => seen.push(e));

  await c.run('zoom');
  await c.zoomInput({ type: 'wheel', dy: -8 }); // 1.2 -> 2.0 (ox = 480, oy = 270 물리 px)
  const z0 = seen.findLast((e) => e.type === 'zoom').zoom;
  assert.equal(z0.monitorScale, 1.5);
  assert.deepEqual(z0.cursorCss, { x: 640, y: 360 });

  await c.zoomInput({ type: 'lock' });
  const drawEv = seen.findLast((e) => e.type === 'draw').draw;
  assert.equal(drawEv.monitor.scale, 1.5);
  assert.equal(drawEv.layoutFingerprint, '0,0,1920,1080@150');
  // tx = -(480 / 1.5) * 2 = -640, ty = -(270 / 1.5) * 2 = -360
  assert.deepEqual(drawEv.initialView, { s: 2, tx: -640, ty: -360 });

  // 논리 좌표 기준으로 팬(tx = -300, ty = -150, s = 2 -> 물리 ox = 225, oy = 112.5) 후 확대 복귀
  await c.drawFinish({
    session: drawEv.session,
    action: 'returnToZoom',
    keep: false,
    view: { s: 2, tx: -300, ty: -150 },
  });
  const z1 = seen.findLast((e) => e.type === 'zoom').zoom;
  assert.equal(z1.scale, 2);
  assert.equal(Math.abs(z1.viewport.x - 225 / 1920) < 1e-9, true);
  assert.equal(Math.abs(z1.viewport.y - 112.5 / 1080) < 1e-9, true);
});

