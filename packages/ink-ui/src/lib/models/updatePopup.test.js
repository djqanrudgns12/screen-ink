import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import {
  RETRY_COOLDOWN_MS,
  UPDATE_PANEL_SIZE,
  updatePanelFitScale,
  canOfferManualDownload,
  formatBytes,
  formatEta,
  formatReleaseDate,
  formatSpeed,
  normalizeReleaseNotes,
  normalizeUpdateState,
  resolveChannelProfile,
  resolveIncomingUpdate,
  resolveStepStates,
  resolveUpdateErrorText,
  shouldAcceptSnapshot,
  shouldAutoSwitchToStatus,
  shouldEmphasizeManualDownload,
  trackDownloadFailureCount,
} from './updatePopup.js';

test('normalizeReleaseNotes: 구조체와 레거시 배열 노트를 최대 5건 01~05 번호로 정리한다', () => {
  const structured = normalizeReleaseNotes({
    highlights: ['  첫째 주요 변경  ', '둘째 주요 변경', '셋째 초과분'],
    changes: ['첫 수정', '', '둘 수정', '셋 수정', '넷 수정'],
  });
  assert.equal(structured.highlights.length, 2);
  assert.equal(structured.changes.length, 3);
  assert.equal(structured.total, 5);
  assert.deepEqual(
    structured.highlights.map((x) => x.num),
    ['01', '02'],
  );
  assert.deepEqual(
    structured.changes.map((x) => x.num),
    ['03', '04', '05'],
  );

  const flat = normalizeReleaseNotes(['A', 'B', 'C', 'D']);
  assert.equal(flat.highlights.length, 2);
  assert.equal(flat.changes.length, 2);
  assert.equal(flat.changes[1].num, '04');

  const marked = normalizeReleaseNotes(['일반 1', '!중요 기능', '[!] 핵심 보안']);
  assert.deepEqual(marked.highlights, [
    { num: '01', text: '중요 기능' },
    { num: '02', text: '핵심 보안' },
  ]);
  assert.deepEqual(marked.changes, [{ num: '03', text: '일반 1' }]);

  const empty = normalizeReleaseNotes(null);
  assert.equal(empty.total, 0);
  assert.equal(empty.displayItems.length, 0);

  const v3 = normalizeReleaseNotes({
    highlights: ['클립보드 보관함: 최근 복사한 글을 다시 써요'],
    changes: ['요소 라이브러리: 도형을 넣어요', '타이머: 크기 조절', '녹화: 수정'],
    items: [
      { category: 'feature', title: '클립보드 보관함', summary: '최근 복사한 글을 다시 써요' },
      { category: 'feature', title: '요소 라이브러리', summary: '도형을 넣어요' },
      { category: 'polish', title: '테두리 없는 타이머', summary: '크기를 자유롭게 바꿔요' },
      { category: 'fix', title: '녹화 저장 수정', summary: '빈 파일이 남지 않아요' },
    ],
    totalCount: 5,
  });
  assert.equal(v3.displayItems.length, 3);
  assert.equal(v3.totalCount, 5);
  assert.equal(v3.displayItems[0].category, 'feature');
  assert.equal(v3.displayItems[2].title, '테두리 없는 타이머');
});

test('날짜·용량·속도·남은 시간 포맷을 일관되게 만든다', () => {
  assert.equal(formatReleaseDate('2026-12-05'), '2026.12.05');
  assert.equal(formatReleaseDate('2026.12.05'), '2026.12.05');
  assert.equal(formatReleaseDate(''), '');
  assert.equal(formatReleaseDate('invalid'), '');

  assert.equal(formatBytes(0), '');
  assert.equal(formatBytes(-10), '');
  assert.equal(formatBytes(7759462), '7.4 MB');
  assert.equal(formatBytes(512 * 1024), '512 KB');
  assert.equal(formatSpeed(3565158), '3.4 MB/s');
  assert.equal(formatSpeed(0), '');

  const tr = (k, vars) => `${k}:${vars?.s ?? vars?.m ?? ''}`;
  assert.equal(formatEta(0, tr), '');
  assert.equal(formatEta(14, tr), 'updateUi.popup.etaSeconds:14');
  assert.equal(formatEta(125, tr), 'updateUi.popup.etaMinutes:2');
});

test('채널 프로파일과 4단계 파이프라인 상태를 정확히 판정한다', () => {
  assert.equal(resolveChannelProfile('win-exe').verifyKey, 'updateUi.popup.verify.winExe');
  assert.equal(resolveChannelProfile('win-portable').applyStepKey, 'updateUi.popup.stepApplyReveal');
  assert.equal(resolveChannelProfile('mac-app').relaunchKey, 'updateUi.popup.relaunch.macApp');
  assert.equal(normalizeUpdateState({ channel: 'mac' }).channel, 'mac-app');
  assert.equal(resolveChannelProfile('win-unpackaged').applyStepKey, 'updateUi.popup.stepApplyReveal');
  assert.equal(resolveChannelProfile('unknown').verifyKey, 'updateUi.popup.verify.generic');

  assert.deepEqual(resolveStepStates({ status: 'available' }), {
    feed: 'done',
    download: 'wait',
    verify: 'wait',
    apply: 'wait',
  });
  assert.deepEqual(resolveStepStates({ status: 'downloading' }), {
    feed: 'done',
    download: 'active',
    verify: 'wait',
    apply: 'wait',
  });
  assert.deepEqual(resolveStepStates({ status: 'verifying' }), {
    feed: 'done',
    download: 'done',
    verify: 'active',
    apply: 'wait',
  });
  assert.deepEqual(resolveStepStates({ status: 'ready' }), {
    feed: 'done',
    download: 'done',
    verify: 'done',
    apply: 'wait',
  });
  assert.deepEqual(resolveStepStates({ status: 'error', progress: { percent: 100 } }), {
    feed: 'done',
    download: 'done',
    verify: 'error',
    apply: 'wait',
  });
});

test('normalizeUpdateState와 자동 탭 전환 조건을 검증한다', () => {
  const norm = normalizeUpdateState({
    status: 'ready',
    channel: 'mac-app',
    currentVersion: 'v1.0.0',
    nextVersion: 'v1.1.0',
    releaseDate: '2026-12-05',
    sizeBytes: 9017754,
    notes: ['성능 개선'],
    progress: { percent: 150, downloadedBytes: -5 },
  });
  assert.equal(norm.currentVersion, '1.0.0');
  assert.equal(norm.nextVersion, '1.1.0');
  assert.equal(norm.progress.percent, 100);
  assert.equal(norm.progress.downloadedBytes, 0);
  assert.equal(norm.signatureState, 'verified');

  assert.equal(shouldAutoSwitchToStatus('available', 'downloading'), true);
  assert.equal(shouldAutoSwitchToStatus(null, 'downloading'), true);
  assert.equal(shouldAutoSwitchToStatus('downloading', 'downloading'), false);
  assert.equal(shouldAutoSwitchToStatus('downloading', 'verifying'), false);
  assert.equal(shouldAutoSwitchToStatus('verifying', 'ready'), false);
  assert.equal(shouldAutoSwitchToStatus('available', 'available'), false);

  assert.equal(norm.actionKind, 'install');
  const openRel = normalizeUpdateState({
    revision: 5,
    offerId: 'win:12:1.2.0:notice',
    actionKind: 'openRelease',
    status: 'available',
    channel: 'win-exe',
  });
  assert.equal(openRel.revision, 5);
  assert.equal(openRel.offerId, 'win:12:1.2.0:notice');
  assert.equal(openRel.actionKind, 'openRelease');

  assert.equal(shouldAcceptSnapshot({ revision: 5 }, { revision: 4 }), false);
  assert.equal(shouldAcceptSnapshot({ revision: 5 }, { revision: 5 }), true);
  assert.equal(shouldAcceptSnapshot({ revision: 5 }, { revision: 6 }), true);
  assert.equal(shouldAcceptSnapshot({ revision: 5 }, null), true);

  // P1 #12: 리비전 봉투 기반 철회(null) 이후 구 리비전 스냅숏이 되살아나지 않아야 한다.
  const withdrawn = resolveIncomingUpdate(5, { revision: 7, snapshot: null });
  assert.deepEqual(withdrawn, { accept: true, revision: 7, snapshot: null });
  const stalePoll = resolveIncomingUpdate(withdrawn.revision, {
    revision: 5,
    snapshot: { status: 'available', offerId: 'win:5:1.0.1:nsis' },
  });
  assert.equal(stalePoll.accept, false);
  assert.equal(stalePoll.revision, 7);
});

test('resolveUpdateErrorText: 번역 키는 현재 언어로 변환하고 빈 값은 기본 문구로 대체한다', () => {
  const enDict = JSON.parse(readFileSync(new URL('../i18n/en.json', import.meta.url), 'utf8'));
  const trEn = (key) => enDict[key] ?? key;

  const translated = resolveUpdateErrorText({ message: 'update.error.feedExpired' }, trEn);
  assert.equal(translated, enDict['update.error.feedExpired']);
  assert.equal(/[가-힣]/.test(translated), false);

  assert.equal(resolveUpdateErrorText(null, trEn), enDict['updateUi.popup.subErrorFallback']);
  assert.equal(resolveUpdateErrorText({ message: '' }, trEn), enDict['updateUi.popup.subErrorFallback']);
  assert.equal(resolveUpdateErrorText({ message: 'Custom error' }, trEn), 'Custom error');
});

test('trackDownloadFailureCount와 브라우저 직접 받기 강조 조건을 정확히 판정한다', () => {
  assert.equal(RETRY_COOLDOWN_MS, 1500);
  const err1 = normalizeUpdateState({
    revision: 2,
    offerId: 'win:35:1.9.9:nsis',
    status: 'error',
    error: { step: 'download', message: 'net' },
    releaseUrl: 'https://github.com/djqanrudgns12/screen-ink/releases/tag/v1.9.9',
  });
  let state = trackDownloadFailureCount(null, err1);
  assert.deepEqual(state, { offerId: 'win:35:1.9.9:nsis', lastRevision: 2, count: 1 });
  assert.equal(shouldEmphasizeManualDownload(err1, state.count), false);
  assert.equal(canOfferManualDownload(err1, true), true);

  // 동일 리비전 재수신은 횟수를 늘리지 않는다
  state = trackDownloadFailureCount(state, err1);
  assert.equal(state.count, 1);

  // 재시도 중 downloading을 거쳐 새 리비전으로 다운로드 오류가 다시 나면 2회가 된다
  const dl = normalizeUpdateState({ revision: 3, offerId: 'win:35:1.9.9:nsis', status: 'downloading' });
  state = trackDownloadFailureCount(state, dl);
  assert.equal(state.count, 1);

  const err2 = normalizeUpdateState({
    revision: 4,
    offerId: 'win:35:1.9.9:nsis',
    status: 'error',
    error: { step: 'download', message: 'net' },
  });
  state = trackDownloadFailureCount(state, err2);
  assert.equal(state.count, 2);
  assert.equal(shouldEmphasizeManualDownload(err2, state.count), true);

  // apply 오류나 새 offerId는 다운로드 연속 실패 강조 대상이 아니다
  const applyErr = normalizeUpdateState({
    revision: 5,
    offerId: 'win:35:1.9.9:nsis',
    status: 'error',
    steps: { feed: 'done', download: 'done', verify: 'done', apply: 'error' },
    error: { step: 'apply', message: 'locked' },
  });
  assert.equal(shouldEmphasizeManualDownload(applyErr, state.count), false);

  const ready = normalizeUpdateState({ revision: 6, offerId: 'win:35:1.9.9:nsis', status: 'ready' });
  state = trackDownloadFailureCount(state, ready);
  assert.equal(state.count, 0);
});

test('업데이트 창이 설계 크기보다 작게 보이면 패널을 같은 비율로 줄이고, 넉넉하면 그대로 둔다', () => {
  assert.deepEqual({ ...UPDATE_PANEL_SIZE }, { width: 548, height: 304 });
  assert.equal(updatePanelFitScale(548, 304), 1);
  assert.equal(updatePanelFitScale(900, 600), 1);
  assert.equal(updatePanelFitScale(547, 303), 1, '반올림 1px 차이는 줄이지 않는다');
  // 100% 기준 548px 창에 125% 배율 화면: 보이는 영역 438×243
  const s = updatePanelFitScale(438, 243);
  assert.ok(s < 1 && 548 * s <= 438 && 304 * s <= 243, `비율 ${s}`);
  assert.ok(548 * s > 430, '필요 이상으로 줄이지 않는다');
  assert.equal(updatePanelFitScale(200, 100), 0.5, '아주 작아도 절반 아래로는 줄이지 않는다');
  assert.equal(updatePanelFitScale(0, 0), 1);
  assert.equal(updatePanelFitScale(Number.NaN, 304), 1);
});

test('Rust 업데이트 창 크기 상수가 패널 설계 크기와 같다', () => {
  const rust = readFileSync(new URL('../../../../../crates/tauri-plugin-screen-ink/src/update.rs', import.meta.url), 'utf8');
  const constant = (name) => Number(rust.match(new RegExp(`const ${name}: f64 = ([\\d.]+);`))?.[1]);
  assert.deepEqual({ width: constant('UPDATE_WINDOW_W'), height: constant('UPDATE_WINDOW_H') }, { ...UPDATE_PANEL_SIZE });
});
