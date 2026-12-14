import test from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { analyzeBundleBudget, extractStaticImports } from './check-bundle-budget.mjs';

function withTempDist(assets, fn) {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'bundle-budget-test-'));
  const assetsDir = path.join(dir, 'assets');
  fs.mkdirSync(assetsDir, { recursive: true });
  try {
    for (const [name, content] of Object.entries(assets)) {
      fs.writeFileSync(path.join(assetsDir, name), content);
    }
    return fn(dir);
  } finally {
    fs.rmSync(dir, { recursive: true, force: true });
  }
}

test('extractStaticImports는 정적 import·re-export만 추출하고 동적 import()는 무시한다', () => {
  const code = [
    `import{a as e,b as t}from"./vendor-svelte-abc.js";`,
    `import "./side-effect-123.js";`,
    `export { x } from './drawIslandUi-xyz.js';`,
    `const lazy = () => import("./DrawOverlay-999.js");`,
  ].join('\n');
  assert.deepEqual(extractStaticImports(code), [
    './vendor-svelte-abc.js',
    './side-effect-123.js',
    './drawIslandUi-xyz.js',
  ]);
});

test('analyzeBundleBudget는 IslandHost가 경량 UI만 정적 import하고 판서 엔진이 별도 청크에 격리돼 있으면 통과한다', () => {
  withTempDist(
    {
      'IslandHost-aaa111.js': `import{x}from"./vendor-svelte-111.js";import{y}from"./drawIslandUi-222.js";console.log(x,y);`,
      'vendor-svelte-111.js': `export const x = 1;`,
      'drawIslandUi-222.js': `export const y = () => import("./DrawOverlay-333.js");`,
      'DrawOverlay-333.js': `export class E { hydrateResumeState() {} restoreKept() {} }`,
    },
    (distDir) => {
      const res = analyzeBundleBudget(distDir);
      assert.equal(res.ok, true);
      assert.deepEqual(res.chunkViolations, []);
      assert.deepEqual(res.signatureViolations, []);
      assert.deepEqual(res.engineHostChunks, ['DrawOverlay-333.js']);
      assert.equal(res.staticChunks.length, 3);
    },
  );
});

test('analyzeBundleBudget는 IslandHost 정적 체인에 inkEngine 식별자나 판서 청크가 유입되면 즉시 실패한다', () => {
  withTempDist(
    {
      'IslandHost-aaa111.js': `import{u}from"./drawUi-222.js";console.log(u);`,
      'drawUi-222.js': `import{e}from"./captureToolbar-444.js";export const u = e;`,
      'captureToolbar-444.js': `export const e = { hydrateResumeState() {}, boardUserPenColor: 'R' };`,
    },
    (distDir) => {
      const res = analyzeBundleBudget(distDir);
      assert.equal(res.ok, false);
      assert.equal(res.chunkViolations.length, 1);
      assert.equal(res.chunkViolations[0].chunk, 'captureToolbar-444.js');
      assert.ok(res.signatureViolations.length >= 1);
      assert.deepEqual(res.signatureViolations[0].chain, [
        'assets/IslandHost-aaa111.js',
        'assets/drawUi-222.js',
        'assets/captureToolbar-444.js',
      ]);
    },
  );
});
