import test from 'node:test';
import assert from 'node:assert/strict';
import { lintCatalogs, newViolations, buildCatalogs } from './i18n-build.mjs';

const cat = (ko, en) => ({ ko, en });

test('제품_이름이_문구_값에_있으면_실패', () => {
  const v = lintCatalogs(cat({ a: 'Discord 공유', b: '줌잇처럼', c: 'Snipaste', d: 'ok' }, { a: 'x', b: 'ZoomIt style', c: 'y', d: 'z' }));
  assert.deepEqual(v, ['이름 en:b', '이름 ko:a', '이름 ko:b', '이름 ko:c']);
});

test('Zoom은 한국어 값에서만 제품 이름으로 본다(영어 문구에서는 기능 이름)', () => {
  assert.deepEqual(lintCatalogs(cat({ a: 'Zoom 호환' }, { a: 'Zoom' })), ['이름 ko:a']);
  assert.deepEqual(lintCatalogs(cat({ a: '확대' }, { a: 'Live Zoom' })), []);
});

test('키 이름은 검사하지 않고 값만 본다', () => {
  assert.deepEqual(lintCatalogs(cat({ 'x.discordHint': '안내' }, { 'x.discordHint': 'hint' })), []);
});

test('언어_키_대칭이_깨지면_실패', () => {
  assert.deepEqual(lintCatalogs(cat({ a: '가', onlyKo: '나' }, { a: 'a', onlyEn: 'b' })), ['대칭 en:onlyKo', '대칭 ko:onlyEn']);
});

test('~mac_~win은_짝이나_기본_키가_있어야_한다', () => {
  assert.deepEqual(lintCatalogs(cat({ 'a~mac': '가' }, { 'a~mac': 'a' })), ['짝 en:a~mac', '짝 ko:a~mac']);
  assert.deepEqual(lintCatalogs(cat({ 'a~mac': '가', a: '기본' }, { 'a~mac': 'a', a: 'b' })), []);
  assert.deepEqual(lintCatalogs(cat({ 'a~mac': '가', 'a~win': '나' }, { 'a~mac': 'a', 'a~win': 'b' })), []);
});

test('기준 목록에 있는 위반은 통과하고 새 위반만 실패로 센다', () => {
  const r = newViolations(['이름 ko:a', '이름 ko:b'], ['이름 ko:a', '이름 ko:old']);
  assert.deepEqual(r, { fresh: ['이름 ko:b'], stale: ['이름 ko:old'] });
});

test('지금 문구 데이터에는 기준 밖 위반이 없다', () => {
  const { out } = buildCatalogs();
  assert.deepEqual(newViolations(lintCatalogs(out), []).fresh, []);
});
