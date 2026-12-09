import test from 'node:test';
import assert from 'node:assert/strict';
import { SETTINGS_SEARCH_ITEMS, searchSettings } from './settingsSearch.js';

const TR_KO = {
  'settings.tab.capture': '화면 캡처',
  'settings.tab.recording': '화면 녹화',
  'settings.tab.draw': '그리기·칠판',
  'settings.tab.zoom': '화면 확대',
  'settings.tab.pin': '클립보드 붙이기',
  'settings.tab.clipboard': '클립보드 보관함',
  'settings.tab.timer': '타이머',
  'settings.tab.storage': '파일·저장',
  'settings.tab.shortcuts': '단축키',
  'settings.tab.general': '일반',
  'settings.tab.help': '사용 설명서',
  'settings.tab.info': '정보',
};

const TR_EN = {
  'settings.tab.capture': 'Screen Capture',
  'settings.tab.recording': 'Screen Recording',
  'settings.tab.draw': 'Draw & Board',
  'settings.tab.zoom': 'Zoom',
  'settings.tab.pin': 'Clipboard Pin',
  'settings.tab.clipboard': 'Clipboard Vault',
  'settings.tab.timer': 'Timer',
  'settings.tab.storage': 'Files & Storage',
  'settings.tab.shortcuts': 'Shortcuts',
  'settings.tab.general': 'General',
  'settings.tab.help': 'User Guide',
  'settings.tab.info': 'About',
};

test('v5 검색 사전이 34개 이상이며 12개 탭을 모두 포괄한다', () => {
  assert.ok(SETTINGS_SEARCH_ITEMS.length >= 42);
  const tabs = new Set(SETTINGS_SEARCH_ITEMS.map((item) => item.tab));
  for (const tab of ['capture', 'recording', 'draw', 'zoom', 'pin', 'clipboard', 'timer', 'storage', 'general', 'help', 'info']) {
    assert.ok(tabs.has(tab), `missing tab ${tab}`);
  }
});

test('쉬운 말과 옛 말("판서", "모서리 자석", "클립보드") 모두 해당 설정을 찾는다', () => {
  const drawOld = searchSettings('판서', { lang: 'ko', translate: (k) => TR_KO[k] });
  assert.ok(drawOld.some((r) => r.tab === 'draw'), '판서로 그리기·칠판 탭 항목 검색');

  const magnetOld = searchSettings('모서리 자석', { lang: 'ko', translate: (k) => TR_KO[k] });
  assert.equal(magnetOld[0]?.id, 'capture.magnet');

  const clipboardOld = searchSettings('클립보드', { lang: 'ko', translate: (k) => TR_KO[k] });
  assert.ok(clipboardOld.some((r) => r.id === 'general.pin' && r.tab === 'pin'));
  assert.ok(clipboardOld.some((r) => r.id === 'capture.result' && r.tab === 'capture'));
});

test('영어 낱말로도 설정을 찾고 영어 모드에서는 영어 제목을 돌려준다', () => {
  const theme = searchSettings('theme', { lang: 'en', translate: (k) => TR_EN[k] });
  assert.equal(theme[0]?.id, 'general.theme');
  assert.equal(theme[0]?.title, 'Theme');
  assert.equal(theme[0]?.tabLabel, 'General');

  const reset = searchSettings('reset', { lang: 'ko', translate: (k) => TR_KO[k] });
  assert.equal(reset[0]?.id, 'general.reset');
});

test('OS 전용 항목은 해당 OS에서만 결과에 나온다', () => {
  const macPerm = searchSettings('화면 기록', { platform: 'macos', translate: (k) => TR_KO[k] });
  assert.ok(macPerm.some((r) => r.id === 'general.checkup'));

  const winPerm = searchSettings('화면 기록', { platform: 'windows', translate: (k) => TR_KO[k] });
  assert.equal(winPerm.some((r) => r.id === 'general.checkup'), false);

  const macTopmost = searchSettings('창 항상 위', { platform: 'macos', translate: (k) => TR_KO[k] });
  assert.equal(macTopmost.some((r) => r.id === 'general.topmost'), false);

  const winTopmost = searchSettings('창 항상 위', { platform: 'windows', translate: (k) => TR_KO[k] });
  assert.ok(winTopmost.some((r) => r.id === 'general.topmost' && r.tab === 'pin'));
});

test('단축키 이름과 키 조합으로 단축키 탭 줄을 찾을 수 있다', () => {
  const shortcuts = [
    { id: 'region', label: '영역 찍기', combo: 'F1', scope: 'global' },
    { id: 'draw', label: '화면에 그리기', combo: 'Alt+1', scope: 'global' },
  ];
  const res = searchSettings('F1', { shortcuts, translate: (k) => TR_KO[k] });
  assert.equal(res[0]?.id, 'shortcut:region');
  assert.equal(res[0]?.tab, 'shortcuts');
  assert.equal(res[0]?.combo, 'F1');
});

test('빈 검색어나 공백만 있으면 빈 배열을 돌려준다', () => {
  assert.deepEqual(searchSettings(''), []);
  assert.deepEqual(searchSettings('   '), []);
});

test('신규 승격·분리 메뉴(타이머·녹화·저장·글자 크기·지연 촬영)를 정확히 찾는다', () => {
  const textScale = searchSettings('글자 크기', { lang: 'ko', translate: (k) => TR_KO[k] });
  assert.equal(textScale[0]?.id, 'general.textScale');
  assert.equal(textScale[0]?.tab, 'general');

  const delay = searchSettings('지연 촬영', { lang: 'ko', translate: (k) => TR_KO[k] });
  assert.equal(delay[0]?.id, 'capture.delay');
  assert.equal(delay[0]?.tab, 'capture');

  const recCursor = searchSettings('녹화 커서', { lang: 'ko', translate: (k) => TR_KO[k] });
  assert.ok(recCursor.some((r) => r.id === 'record.cursor' && r.tab === 'recording'));

  const hist = searchSettings('보관 개수', { lang: 'ko', translate: (k) => TR_KO[k] });
  assert.ok(hist.some((r) => r.id === 'capture.historyMax' && r.tab === 'storage'));

  const fmt = searchSettings('WebP', { lang: 'ko', translate: (k) => TR_KO[k] });
  assert.ok(fmt.some((r) => r.id === 'output.format' && r.tab === 'storage'));

  const timerFace = searchSettings('어퍼처', { lang: 'ko', translate: (k) => TR_KO[k] });
  assert.ok(timerFace.some((r) => r.id === 'timer.defaultFace' && r.tab === 'timer'));

  const winShare = searchSettings('화면 공유 호환', { platform: 'windows', lang: 'ko', translate: (k) => TR_KO[k] });
  assert.equal(winShare[0]?.id, 'zoom.shareCompat');
  assert.equal(winShare[0]?.tab, 'zoom');

  const macShare = searchSettings('화면 공유 호환', { platform: 'macos', lang: 'ko', translate: (k) => TR_KO[k] });
  assert.equal(macShare[0]?.id, 'zoom.shareCompat');
  assert.equal(macShare[0]?.tab, 'zoom');

  const hiddenFont = searchSettings('annotate.font', { lang: 'ko', translate: (k) => TR_KO[k] });
  assert.equal(hiddenFont.some((r) => r.id === 'annotate.font'), false);

  const telKo = searchSettings('텔레메트리', { lang: 'ko', translate: (k) => TR_KO[k] });
  assert.equal(telKo[0]?.id, 'telemetry.enabled');
  assert.equal(telKo[0]?.tab, 'info');

  const telEn = searchSettings('telemetry', { lang: 'en', translate: (k) => TR_EN[k] });
  assert.equal(telEn[0]?.id, 'telemetry.enabled');
  assert.equal(telEn[0]?.tab, 'info');
  assert.equal(telEn[0]?.tabLabel, 'About');
});

test('사용 설명서 9종 및 문제 해결 검색 지원', () => {
  const pinGuide = searchSettings('사용 설명서 타이머', { lang: 'ko', translate: (k) => TR_KO[k] });
  assert.ok(pinGuide.some((r) => r.id === 'help:timer' && r.tab === 'help'));

  const fixGuide = searchSettings('문제 해결', { lang: 'ko', translate: (k) => TR_KO[k] });
  assert.ok(fixGuide.some((r) => r.id === 'help:troubleshoot' && r.tab === 'help'));
});

test('저장 해상도(1920·50%·Original size)와 고정 영역 검색을 지원한다', () => {
  const r1920 = searchSettings('1920', { lang: 'ko', translate: (k) => TR_KO[k] });
  assert.equal(r1920[0]?.id, 'output.scaleMode');
  assert.equal(r1920[0]?.tab, 'storage');

  const r50 = searchSettings('50%', { lang: 'ko', translate: (k) => TR_KO[k] });
  assert.equal(r50[0]?.id, 'output.scaleMode');

  const rOrig = searchSettings('Original size', { lang: 'en', translate: (k) => TR_EN[k] });
  assert.equal(rOrig[0]?.id, 'output.scaleMode');

  const rFixed = searchSettings('고정', { lang: 'ko', translate: (k) => TR_KO[k] });
  assert.ok(rFixed.some((r) => r.id === 'capture.fixedWidth' && r.tab === 'capture'));

  // 번역 키 미해소 시에도 lang='en'이면 'Shortcuts' 영문 탭 라벨 폴백 보장
  const rShortcutEnFallback = searchSettings('capture', {
    lang: 'en',
    shortcuts: [{ id: 'capture.region', label: 'Capture region', combo: 'F1' }],
  });
  const hitEn = rShortcutEnFallback.find((r) => r.id === 'shortcut:capture.region');
  assert.ok(hitEn);
  assert.equal(hitEn.tabLabel, 'Shortcuts');

  // 빠른 캡처 검색은 Ctrl+F1·F2·중립 이름 모두에서 찾는다
  for (const q of ['Ctrl+F1', 'F2', '빠른 캡처']) {
    const hits = searchSettings(q, { lang: 'ko', translate: (k) => TR_KO[k] });
    assert.ok(hits.some((r) => r.id === 'capture.quickMode'), `${q} 검색에 capture.quickMode 누락`);
  }

  const vaultKo = searchSettings('보관함', { lang: 'ko', translate: (k) => TR_KO[k] });
  assert.ok(vaultKo.some((r) => r.tab === 'clipboard' && r.id === 'clipboard.enabled'));

  const secretKo = searchSettings('비밀번호', { lang: 'ko', translate: (k) => TR_KO[k] });
  assert.ok(secretKo.some((r) => r.tab === 'clipboard' && r.id === 'clipboard.ignoreConcealed'));
});
