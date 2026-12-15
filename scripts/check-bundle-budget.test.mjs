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

test('extractStaticImports는 주석 안의 가짜 import를 무시하고 import와 중괄호 사이에 낀 주석이 있어도 추출한다', () => {
  const code = [
    `// import "./fake-line.js";`,
    `/* import { a } from "./fake-block.js"; */`,
    `/**`,
    ` * export * from "./fake-doc.js";`,
    ` */`,
    `import /* (pure) */ { x } from "./real.js";`,
    `import/*#__PURE__*/"./side-real.js";`,
  ].join('\n');
  assert.deepEqual(extractStaticImports(code), ['./real.js', './side-real.js']);
});

test('extractStaticImports는 문자열·템플릿·정규식 리터럴 속 import 글자와 // 기호를 주석·import로 오인하지 않는다', () => {
  const code = [
    `const s = 'import "./in-string.js"';`,
    `const t = \`export * from "./in-template.js"\`;`,
    // 축소 번들처럼 한 줄에 정규식 속 // 와 URL 문자열 뒤로 실제 import가 이어진다
    String.raw`const r=/\/\//g,u="http://x//y";import{a}from"./after-regex.js";`,
    `const n=\`a\${q?\`b\${y}\`:{k:1}.k}c\`;import"./after-template.js";`,
    `const d=w/2/h;export{e}from"./after-division.js";`,
  ].join('\n');
  assert.deepEqual(extractStaticImports(code), ['./after-regex.js', './after-template.js', './after-division.js']);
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
