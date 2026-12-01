import { test } from 'node:test';
import assert from 'node:assert/strict';
import { parseInlineKbd } from './inlineKbd.js';

test('parseInlineKbd splits bracket and backtick keycaps cleanly', () => {
  assert.deepEqual(parseInlineKbd(''), []);
  assert.deepEqual(parseInlineKbd(null), []);
  assert.deepEqual(parseInlineKbd('일반 설명 문장'), [
    { kind: 'text', text: '일반 설명 문장' },
  ]);

  assert.deepEqual(parseInlineKbd('캡처 중 [[`]] 키로 전환'), [
    { kind: 'text', text: '캡처 중 ' },
    { kind: 'kbd', text: '`' },
    { kind: 'text', text: ' 키로 전환' },
  ]);

  assert.deepEqual(parseInlineKbd('[[Shift+Scroll]] 화면 확대 · [[F2]] 즉시 캡처'), [
    { kind: 'kbd', text: 'Shift+Scroll' },
    { kind: 'text', text: ' 화면 확대 · ' },
    { kind: 'kbd', text: 'F2' },
    { kind: 'text', text: ' 즉시 캡처' },
  ]);

  assert.deepEqual(parseInlineKbd('`F4` 빠른 검색'), [
    { kind: 'kbd', text: 'F4' },
    { kind: 'text', text: ' 빠른 검색' },
  ]);
});
