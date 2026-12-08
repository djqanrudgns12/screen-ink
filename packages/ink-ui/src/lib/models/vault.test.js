import assert from 'node:assert/strict';
import test from 'node:test';
import {
  entryMetaLabel,
  filterVaultEntries,
  formatVaultBytes,
  highlightTokens,
  moveGridIndex,
  paginateEntries,
} from './vault.js';

const SAMPLE = [
  { id: '1', kind: 'text', pinned: true, preview: 'Hello World snippet', text: 'Hello World snippet' },
  { id: '2', kind: 'url', pinned: false, preview: 'https://shookshok.kr/guide', text: 'https://shookshok.kr/guide' },
  { id: '3', kind: 'color', pinned: false, preview: '#FF6B2B', text: '#FF6B2B', color: { hex: '#FF6B2B', rgb: 'rgb(255, 107, 43)' } },
  { id: '4', kind: 'image', pinned: false, preview: '1920×1080', image: { width: 1920, height: 1080, format: 'webp' } },
];

test('vault view model: 유형 필터와 검색어를 함께 적용한다', () => {
  assert.equal(filterVaultEntries(SAMPLE, { kind: 'all' }).length, 4);
  assert.deepEqual(filterVaultEntries(SAMPLE, { kind: 'pinned' }).map((x) => x.id), ['1']);
  assert.deepEqual(filterVaultEntries(SAMPLE, { kind: 'text' }).map((x) => x.id), ['1', '2']);
  assert.deepEqual(filterVaultEntries(SAMPLE, { kind: 'image' }).map((x) => x.id), ['4']);
  assert.deepEqual(filterVaultEntries(SAMPLE, { kind: 'color', query: '255, 107' }).map((x) => x.id), ['3']);
  assert.deepEqual(filterVaultEntries(SAMPLE, { kind: 'all', query: 'shookshok' }).map((x) => x.id), ['2']);
});

test('vault view model: 페이지네이션 경계를 안전하게 보정한다', () => {
  const items = Array.from({ length: 14 }, (_, i) => ({ id: `${i + 1}` }));
  const p0 = paginateEntries(items, 0, 8);
  assert.equal(p0.items.length, 8);
  assert.equal(p0.totalPages, 2);
  assert.equal(p0.start, 1);
  assert.equal(p0.end, 8);

  const p1 = paginateEntries(items, 99, 8);
  assert.equal(p1.page, 1);
  assert.equal(p1.items.length, 6);
  assert.equal(p1.start, 9);
  assert.equal(p1.end, 14);

  const empty = paginateEntries([], 0, 9);
  assert.equal(empty.totalPages, 1);
  assert.equal(empty.start, 0);
  assert.equal(empty.end, 0);
});

test('vault view model: highlightTokens는 HTML 문자열을 만들지 않고 대소문자 무시 분할한다', () => {
  const tokens = highlightTokens('Copy <script>alert(1)</script> Text', '<script>');
  assert.deepEqual(tokens, [
    { text: 'Copy ', hit: false },
    { text: '<script>', hit: true },
    { text: 'alert(1)</script> Text', hit: false },
  ]);
  assert.deepEqual(highlightTokens('abc', ''), [{ text: 'abc', hit: false }]);
});

test('vault view model: 용량 포맷과 메타 문자열을 반환한다', () => {
  assert.equal(formatVaultBytes(512), '512 B');
  assert.equal(formatVaultBytes(1024 * 12), '12.0 KB');
  assert.equal(formatVaultBytes(262_144_000), '250 MB');
  assert.equal(entryMetaLabel(SAMPLE[3], (k) => k), '1920×1080 · WEBP');
});

test('vault view model: 그리드 방향키 이동 및 페이지 넘김 경계를 계산한다', () => {
  assert.deepEqual(moveGridIndex(0, 2, 8, 'ArrowRight'), { nextIndex: 1, pageDelta: 0 });
  assert.deepEqual(moveGridIndex(7, 2, 8, 'ArrowRight'), { nextIndex: 0, pageDelta: 1 });
  assert.deepEqual(moveGridIndex(0, 2, 8, 'ArrowLeft'), { nextIndex: 7, pageDelta: -1 });
  assert.deepEqual(moveGridIndex(1, 2, 8, 'ArrowDown'), { nextIndex: 3, pageDelta: 0 });
  assert.deepEqual(moveGridIndex(3, 2, 8, 'ArrowUp'), { nextIndex: 1, pageDelta: 0 });
});
