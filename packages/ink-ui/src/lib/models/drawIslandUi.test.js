import test from 'node:test';
import assert from 'node:assert/strict';
import { existsSync, readFileSync } from 'node:fs';
import { dirname, relative, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import * as drawIslandUi from './drawIslandUi.js';
import * as drawUi from './drawUi.js';
import * as inkPalette from '../ink/inkPalette.js';
import * as inkEngine from '../ink/inkEngine.js';
import * as canvasRender from '../ink/canvasRender.js';

const THIS_DIR = dirname(fileURLToPath(import.meta.url));
const LIB_DIR = resolve(THIS_DIR, '..');
const ENGINE_FILES = ['ink/inkEngine.js', 'ink/canvasRender.js'];

// 정적(import/export … from) · 부수 효과(import '…') · 동적(import('…'), JSDoc 타입 import 포함) 경로를 모두 센다.
const IMPORT_PATTERNS = [
  /\b(?:import|export)\b[^'"`;]*?\bfrom\s*['"]([^'"]+)['"]/g,
  /\bimport\s*['"]([^'"]+)['"]/g,
  /\bimport\s*\(\s*['"]([^'"]+)['"]\s*\)/g,
];

/**
 * 진입 파일에서 상대 경로 import를 따라 닿는 모든 소스 파일(lib 기준 상대 경로)을 모은다.
 * 패키지 이름 import와 .js·.svelte가 아닌 자산은 따라가지 않는다.
 * @param {string} entry lib 기준 상대 경로
 */
function importClosure(entry) {
  const seen = new Set();
  const stack = [resolve(LIB_DIR, entry)];
  while (stack.length > 0) {
    const file = /** @type {string} */ (stack.pop());
    const rel = relative(LIB_DIR, file).replace(/\\/g, '/');
    if (seen.has(rel)) continue;
    seen.add(rel);
    const src = readFileSync(file, 'utf8');
    for (const re of IMPORT_PATTERNS) {
      for (const m of src.matchAll(re)) {
        const spec = m[1];
        if (!spec.startsWith('.') || !/\.(?:js|svelte)$/.test(spec)) continue;
        const target = resolve(dirname(file), spec);
        assert.ok(existsSync(target), `${rel} → ${spec} 파일이 있어야 함`);
        stack.push(target);
      }
    }
  }
  return seen;
}

test('import 폐포 수집기는 판서 캔버스 컴포넌트에서 엔진·렌더러를 찾아낸다(대조군)', () => {
  const closure = importClosure('components/DrawCanvas.svelte');
  for (const engine of ENGINE_FILES) {
    assert.ok(closure.has(engine), `DrawCanvas.svelte 폐포에 ${engine}가 있어야 함`);
  }
});

test('섬 창 모델·컴포넌트와 공용 팔레트의 import 폐포에는 판서 엔진·렌더러가 없다', () => {
  for (const entry of ['models/drawIslandUi.js', 'components/Island.svelte', 'screens/IslandHost.svelte', 'ink/inkPalette.js']) {
    const closure = importClosure(entry);
    for (const engine of ENGINE_FILES) {
      assert.equal(closure.has(engine), false, `${entry} 폐포에 ${engine}가 들어오면 안 됨: ${[...closure].join(', ')}`);
    }
  }
  const islandSrc = readFileSync(resolve(LIB_DIR, 'components/Island.svelte'), 'utf8');
  const hostSrc = readFileSync(resolve(LIB_DIR, 'screens/IslandHost.svelte'), 'utf8');
  for (const src of [islandSrc, hostSrc]) {
    assert.match(src, /from '\.\.\/models\/drawIslandUi\.js'/);
    assert.equal(/models\/drawUi\.js/.test(src), false);
  }
});

test('drawUi.js는 drawIslandUi.js의 모든 심볼을 같은 값 그대로 다시 내보낸다', () => {
  const names = Object.keys(drawIslandUi);
  assert.ok(names.length > 0);
  for (const name of names) {
    assert.ok(name in drawUi, `drawUi.js에 ${name}가 있어야 함`);
    assert.equal(/** @type {any} */ (drawUi)[name], /** @type {any} */ (drawIslandUi)[name], `${name}는 같은 바인딩이어야 함`);
  }
  // 섬 창이 쓰는 대표 함수는 옮긴 뒤에도 같은 결과를 낸다.
  assert.deepEqual(drawIslandUi.getDrawPaletteSwatches(true, 'en'), drawUi.getDrawPaletteSwatches(true, 'en'));
  assert.equal(drawIslandUi.shouldExpandDrawPalette('R', 'K', 'board'), true);
  assert.equal(drawIslandUi.resolveDrawIdleDim({ autoIdleDim: true, hovering: true }), false);
  assert.equal(drawIslandUi.shouldAvoidIsland({ x: 10, y: 10 }, { x: 30, y: 30, w: 100, h: 40 }), true);
  assert.deepEqual(drawIslandUi.formatBoardIslandMeta({ text: '칠판', detail: '흰색', value: '1 / 2' }), {
    dotBeforeDetail: true,
    dotBeforeValue: true,
    combined: '칠판 · 흰색 · 1 / 2',
  });
});

test('엔진·렌더러는 공용 팔레트 심볼을 같은 값 그대로 다시 내보낸다', () => {
  assert.equal(inkEngine.INK_COLORS, inkPalette.INK_COLORS);
  assert.equal(inkEngine.INK_COLOR_CODES, inkPalette.INK_COLOR_CODES);
  assert.equal(inkEngine.MARKER_OPACITY, inkPalette.MARKER_OPACITY);
  assert.equal(inkPalette.MARKER_OPACITY, 0.38);
  assert.equal(canvasRender.BOARD_COLORS, inkPalette.BOARD_COLORS);
  assert.equal(canvasRender.resolveInkColor, inkPalette.resolveInkColor);
  assert.equal(inkPalette.BOARD_COLORS.white, inkPalette.BOARD_COLORS['white-dot']);
  assert.equal(inkPalette.BOARD_COLORS.black, inkPalette.BOARD_COLORS['black-slate']);
  assert.equal(drawIslandUi.DRAW_PEN_SWATCHES.find((s) => s.code === 'B')?.hex, inkEngine.INK_COLORS.B);
});
