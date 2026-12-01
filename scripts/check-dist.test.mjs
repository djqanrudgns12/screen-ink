import test from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import {
  analyzeDist,
  extractModulePreloads,
  formatDistReport,
  MODULEPRELOAD_BUDGET_BYTES,
  DIST_TOTAL_BUDGET_BYTES,
} from './check-dist.mjs';

function withTempDir(fn) {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'check-dist-test-'));
  try {
    return fn(dir);
  } finally {
    fs.rmSync(dir, { recursive: true, force: true });
  }
}

test('extractModulePreloads는 속성 순서와 따옴표, 선행 슬래시/중복을 정규화한다', () => {
  const html = `
    <html><head>
      <link rel="stylesheet" href="/assets/app.css">
      <link rel="modulepreload" crossorigin href="/assets/a.js">
      <link href="./assets/b.js?v=1#hash" rel='preload modulepreload'>
      <link rel="modulepreload" href="/assets/a.js">
    </head></html>
  `;
  assert.deepEqual(extractModulePreloads(html), ['assets/a.js', 'assets/b.js']);
});

test('analyzeDist는 깨끗한 dist에서 ok=true와 정확한 바이트 합계를 반환한다', () => {
  withTempDir((dir) => {
    const assetsDir = path.join(dir, 'assets');
    fs.mkdirSync(assetsDir, { recursive: true });
    const aBytes = Buffer.from('export const ok = 1;\n', 'utf8');
    const bBytes = Buffer.from('export const two = 2;\n', 'utf8');
    const cssBytes = Buffer.from('body { margin: 0; }\n', 'utf8');
    const htmlBytes = Buffer.from(
      '<!doctype html><head><link rel="modulepreload" href="/assets/a.js"><link rel="modulepreload" href="./assets/b.js"></head>',
      'utf8',
    );
    fs.writeFileSync(path.join(assetsDir, 'a.js'), aBytes);
    fs.writeFileSync(path.join(assetsDir, 'b.js'), bBytes);
    fs.writeFileSync(path.join(assetsDir, 'style.css'), cssBytes);
    fs.writeFileSync(path.join(dir, 'index.html'), htmlBytes);

    const res = analyzeDist(dir);
    assert.equal(res.ok, true);
    assert.deepEqual(res.forbiddenHits, []);
    assert.equal(res.modulepreloadBytes, aBytes.length + bBytes.length);
    assert.equal(res.totalBytes, aBytes.length + bBytes.length + cssBytes.length + htmlBytes.length);
    assert.deepEqual(res.warnings, []);
    assert.match(formatDistReport(res), /0건 \(통과\)/);
  });
});

test('analyzeDist는 createFakeClient 포함 시 ok=false와 파일명/건수를 보고한다', () => {
  withTempDir((dir) => {
    const assetsDir = path.join(dir, 'assets');
    fs.mkdirSync(assetsDir, { recursive: true });
    fs.writeFileSync(
      path.join(assetsDir, 'shared-client-abc.js'),
      'function createFakeClient() {} export { createFakeClient };',
      'utf8',
    );
    fs.writeFileSync(
      path.join(dir, 'index.html'),
      '<link rel="modulepreload" href="/assets/shared-client-abc.js">',
      'utf8',
    );

    const res = analyzeDist(dir);
    assert.equal(res.ok, false);
    assert.deepEqual(res.forbiddenHits, [
      { file: 'assets/shared-client-abc.js', token: 'createFakeClient', count: 2 },
    ]);
    assert.match(formatDistReport(res), /2건 검출 \(실패\)/);
  });
});

test('analyzeDist는 예산 초과 시 warnings를 추가하지만 ok=true를 유지한다', () => {
  withTempDir((dir) => {
    const assetsDir = path.join(dir, 'assets');
    fs.mkdirSync(assetsDir, { recursive: true });
    fs.writeFileSync(path.join(assetsDir, 'big.js'), Buffer.alloc(1024, 0x20));
    fs.writeFileSync(path.join(assetsDir, 'audio.wav'), Buffer.alloc(4096, 0x00));
    fs.writeFileSync(path.join(dir, 'index.html'), '<link rel="modulepreload" href="/assets/big.js">', 'utf8');

    const res = analyzeDist(dir, {
      modulepreloadBudgetBytes: 512,
      totalBudgetBytes: 2048,
    });
    assert.equal(res.ok, true);
    assert.equal(res.warnings.length, 2);
    assert.equal(MODULEPRELOAD_BUDGET_BYTES, 120 * 1024);
    assert.equal(DIST_TOTAL_BUDGET_BYTES, Math.round(6.5 * 1024 * 1024));
  });
});

test('analyzeDist는 index.html 누락 시 오류를 던진다', () => {
  withTempDir((dir) => {
    fs.writeFileSync(path.join(dir, 'empty.txt'), 'ok', 'utf8');
    assert.throws(() => analyzeDist(dir), /index\.html/);
  });
});
