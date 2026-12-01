import test from 'node:test';
import assert from 'node:assert/strict';
import {
  BOARD_TEMPLATES,
  BOARD_TEMPLATE_IDS,
  DARK_BOARD_IDS,
  DEFAULT_BOARD_ID,
  LIGHT_BOARD_IDS,
  boardToneOf,
  cycleBoardByTone,
  getBoardTemplate,
  isBoardBackground,
  isDarkBoard,
  isLightBoard,
  normalizeBackgroundId,
  normalizeBoardTemplateId,
  updateRecentBoardTemplates,
} from './boardTemplates.js';

test('확정 10종 카탈로그는 라이트 5 : 다크 5 대칭이며 전략 6·2·2 구성을 가진다', () => {
  assert.equal(BOARD_TEMPLATES.length, 10);
  assert.equal(LIGHT_BOARD_IDS.length, 5);
  assert.equal(DARK_BOARD_IDS.length, 5);
  assert.equal(new Set(BOARD_TEMPLATE_IDS).size, 10);
  assert.equal(DEFAULT_BOARD_ID, 'white-dot');

  const counts = { 'vector-over-material': 0, 'nine-slice-frame': 0, 'aspect-bucket-master': 0 };
  for (const t of BOARD_TEMPLATES) counts[t.strategy]++;
  assert.deepEqual(counts, { 'vector-over-material': 6, 'nine-slice-frame': 2, 'aspect-bucket-master': 2 });
});

test('레거시 ID 및 알 수 없는 ID 정규화', () => {
  assert.equal(normalizeBackgroundId('frame'), 'frame');
  assert.equal(normalizeBackgroundId('white'), 'white-dot');
  assert.equal(normalizeBackgroundId('black'), 'black-slate');
  assert.equal(normalizeBackgroundId('blue-grid'), 'white-dot');
  assert.equal(normalizeBoardTemplateId('frame'), 'white-dot');
  assert.equal(isBoardBackground('frame'), false);
  assert.equal(isBoardBackground('green-chalk'), true);
  assert.equal(isLightBoard('paper-ruled'), true);
  assert.equal(isDarkBoard('blue-dot'), true);
  assert.equal(boardToneOf('frame'), 'frame');
  assert.equal(getBoardTemplate('white')?.id, 'white-dot');
});

test('W/K 키 5:5 인덱스 순환과 최근 사용 4종 정규화', () => {
  let curL = 'white-dot';
  const visitedL = [curL];
  for (let i = 0; i < 5; i++) {
    const step = cycleBoardByTone(curL, 'light');
    curL = step.id;
    visitedL.push(curL);
    assert.equal(step.total, 5);
  }
  assert.deepEqual(visitedL, [...LIGHT_BOARD_IDS, 'white-dot']);

  let curD = 'green-chalk';
  const visitedD = [curD];
  for (let i = 0; i < 5; i++) {
    const step = cycleBoardByTone(curD, 'dark');
    curD = step.id;
    visitedD.push(curD);
    assert.equal(step.total, 5);
  }
  assert.deepEqual(visitedD, [...DARK_BOARD_IDS, 'green-chalk']);

  // 다른 톤에서 넘어오면 preferredId 우선 진입
  assert.equal(cycleBoardByTone('white-dot', 'dark', 'blue-dot').id, 'blue-dot');
  assert.equal(cycleBoardByTone('frame', 'light', 'paper-grid').id, 'paper-grid');

  // 최근 보드 4개 상한 + 중복 제거 + 레거시 정규화
  assert.deepEqual(
    updateRecentBoardTemplates('white, green-chalk, black, paper-dot, blue-dot', 'paper-grid'),
    ['paper-grid', 'white-dot', 'green-chalk', 'black-slate'],
  );
});
