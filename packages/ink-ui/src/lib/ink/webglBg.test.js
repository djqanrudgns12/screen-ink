import test from 'node:test';
import assert from 'node:assert/strict';
import { computeBgShaderParams } from './webglBg.js';

test('webgl_배경_파라미터_1배율_패스스루_및_배율변경_좌표매핑', () => {
  const doc = { w: 1920, h: 1080 };
  const tex = { w: 2880, h: 1620 };
  const out = { w: 2880, h: 1620 };

  const id = computeBgShaderParams({ s: 1, tx: 0, ty: 0 }, doc, tex, out, 1.5);
  assert.equal(id.passthrough, true, '1× 원점0 동일해상도면 무손실 패스스루');
  assert.ok(Math.abs(id.stepX - 1) < 1e-6 && Math.abs(id.stepY - 1) < 1e-6);

  // 해상도 불일치면 passthrough off
  const mismatch = computeBgShaderParams({ s: 1, tx: 0, ty: 0 }, doc, tex, { w: 1920, h: 1080 }, 1.0);
  assert.equal(mismatch.passthrough, false);

  // 2× 확대 + (-300, -150) 이동: step은 절반(0.5), 원점은 (150 * 1.5, 75 * 1.5)
  const zoomed = computeBgShaderParams({ s: 2, tx: -300, ty: -150 }, doc, tex, out, 1.5);
  assert.equal(zoomed.passthrough, false);
  assert.ok(Math.abs(zoomed.stepX - 0.5) < 1e-6);
  assert.ok(Math.abs(zoomed.stepY - 0.5) < 1e-6);
  assert.ok(Math.abs(zoomed.originX - 225) < 1e-6);
  assert.ok(Math.abs(zoomed.originY - 112.5) < 1e-6);

  // 비균일 축별 dprX / dprY(devicePixelContentBoxSize 반영)
  const nonUniform = computeBgShaderParams({ s: 1, tx: 0, ty: 0 }, doc, tex, { w: 2881, h: 1620 }, 2881 / 1920, 1620 / 1080);
  assert.equal(nonUniform.passthrough, false);
  assert.ok(Math.abs(nonUniform.stepX - 2880 / 2881) < 1e-6);
  assert.ok(Math.abs(nonUniform.stepY - 1) < 1e-6);
});
