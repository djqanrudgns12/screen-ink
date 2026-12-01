import test from 'node:test';
import assert from 'node:assert/strict';
import {
  DEFAULT_FILENAME_TEMPLATE,
  validateFilenamePrefix,
  parseFilenameTemplate,
  buildFilenameTemplate,
  validateFilenameTemplate,
  renderFilenamePreview,
  shortenPath,
} from './template.js';

test('validates forbidden filename characters and token syntax in Korean and English', () => {
  assert.equal(validateFilenameTemplate(DEFAULT_FILENAME_TEMPLATE), null);
  assert.equal(validateFilenameTemplate('수업_{yyyy}{MM}{dd}_{n}'), null);
  assert.equal(validateFilenameTemplate('수업:1'), '\\ / : * ? " < > | 는 쓸 수 없어요');
  assert.equal(validateFilenameTemplate('a/b'), '\\ / : * ? " < > | 는 쓸 수 없어요');
  assert.equal(validateFilenameTemplate(''), '파일 이름을 써 주세요');
  assert.equal(validateFilenameTemplate('', 'en'), 'Enter a file name');
  assert.equal(validateFilenameTemplate('a/b', 'en'), 'Can\'t use \\ / : * ? " < > |');
  assert.equal(validateFilenameTemplate('{yyyy'), '중괄호 \'}\'를 닫아 주세요');
  assert.equal(validateFilenameTemplate('{year}'), '지원하지 않는 항목이에요: {year}');
  assert.equal(validateFilenameTemplate('{year}', 'en'), 'Unsupported token: {year}');
});

test('parses and builds simplified filename presets with prefix', () => {
  assert.deepEqual(parseFilenameTemplate('Shookshok_{yyyy}-{MM}-{dd}_{n}'), { preset: 'date-seq', prefix: 'Shookshok' });
  assert.deepEqual(parseFilenameTemplate('{n}'), { preset: 'seq', prefix: '' });
  assert.deepEqual(parseFilenameTemplate('수업_{yyyy}-{MM}-{dd}_{HH}-{mm}-{ss}'), { preset: 'date-time', prefix: '수업' });
  assert.deepEqual(parseFilenameTemplate('{yyyy}{MM}{dd}_{앱}'), { preset: 'custom', prefix: '' });

  assert.equal(buildFilenameTemplate('date-seq', 'Shookshok'), 'Shookshok_{yyyy}-{MM}-{dd}_{n}');
  assert.equal(buildFilenameTemplate('seq', ''), '{n}');
  assert.equal(buildFilenameTemplate('date-time', '  수학  '), '수학_{yyyy}-{MM}-{dd}_{HH}-{mm}-{ss}');

  assert.equal(validateFilenamePrefix('수학수업'), null);
  assert.equal(validateFilenamePrefix(''), null);
  assert.notEqual(validateFilenamePrefix('수학{1}'), null);
});

test('renders filename preview with date tokens and sequence', () => {
  const date = new Date(2026, 10, 25, 9, 5, 3);
  assert.equal(renderFilenamePreview('Shookshok_{yyyy}-{MM}-{dd}_{n}', date, 1), 'Shookshok_2026-11-25_1.png');
  assert.equal(renderFilenamePreview('{HH}{mm}{ss}_{n}', date, 12), '090503_12.png');
  assert.equal(renderFilenamePreview('수업_{n}', date, 2, 'jpg'), '수업_2.jpg');
  assert.equal(renderFilenamePreview('수업_{n}', date, 3, 'webp'), '수업_3.webp');
  assert.equal(renderFilenamePreview('수업_{n}', date, 4, 'unknown'), '수업_4.png');
  assert.equal(renderFilenamePreview('{앱}_{n}', date, 1), 'chrome_1.png');
});

test('shortens long folder paths from the front', () => {
  assert.equal(shortenPath('C:\\Users\\Teacher\\Pictures\\screen-ink', 24), '…\\Pictures\\screen-ink');
  assert.equal(shortenPath('short'), 'short');
});
