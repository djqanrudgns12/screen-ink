import test from 'node:test';
import assert from 'node:assert/strict';
import {
  createElementAssetCache,
  detectInkAssetBase,
  prepareSvgForTarget,
  quantizeRasterDim,
  resolveElementUrl,
  setElementAssetBase,
} from './elementAssetCache.js';

test('quantizeRasterDim은 1.25x 양자화와 1024px 상한을 지킨다', () => {
  assert.equal(quantizeRasterDim(10), 16);
  assert.ok(quantizeRasterDim(96) >= 96);
  assert.equal(quantizeRasterDim(4096), 1024);
});

test('prepareSvgForTarget은 currentColor 치환, preserveAspectRatio=none, 타깃 크기를 주입한다', () => {
  const src = '<svg viewBox="0 0 24 24" width="24" height="24"><path fill="currentColor" d="M0 0h24v24H0z"/></svg>';
  const out = prepareSvgForTarget(src, { recolorHex: '#2563EB', qW: 256, qH: 128 });
  assert.equal(out.includes('#2563EB'), true);
  assert.equal(out.includes('preserveAspectRatio="none"'), true);
  assert.equal(out.includes('width="256"'), true);
  assert.equal(out.includes('height="128"'), true);
});

test('resolveElementUrl은 macOS/Windows 베이스 URL과 내장 요소·사용자 SHA-256 blob을 구분한다', () => {
  setElementAssetBase('');
  assert.equal(detectInkAssetBase(), 'ink://localhost');
  assert.equal(resolveElementUrl('fluent-emoji-3d:1f680'), 'ink://localhost/el/fluent-emoji-3d%3A1f680');
  assert.equal(resolveElementUrl('user:deadbeef', 'sha256:deadbeef'), 'ink://localhost/blob/deadbeef');
  assert.equal(resolveElementUrl('fluent-emoji-3d:1f680', undefined, 'http://ink.localhost'), 'http://ink.localhost/el/fluent-emoji-3d%3A1f680');
  setElementAssetBase('http://ink.localhost/');
  assert.equal(resolveElementUrl('fluent-emoji-3d:1f680'), 'http://ink.localhost/el/fluent-emoji-3d%3A1f680');
  assert.equal(resolveElementUrl('user:deadbeef', 'sha256:deadbeef'), 'http://ink.localhost/blob/deadbeef');
  setElementAssetBase('');
});

test('LRU 퇴거 시 fallbackSourceByElement에서 닫힌 소스를 제거하고 ensureElementsDecoded 타임아웃을 처리한다', async () => {
  let closed = 0;
  let fetchCount = 0;
  const cache = createElementAssetCache({
    fetch: async (url) => {
      fetchCount += 1;
      if (url.includes('slow')) {
        await new Promise((r) => setTimeout(r, 80));
      }
      if (url.includes('fail')) {
        return { ok: false, status: 404 };
      }
      return {
        ok: true,
        blob: async () => ({ size: 100 }),
        text: async () => '<svg viewBox="0 0 24 24"><rect width="24" height="24" fill="currentColor"/></svg>',
      };
    },
    createImageBitmap: async () => ({
      width: 512,
      height: 512,
      close: () => { closed += 1; },
    }),
    decodeSvg: async () => ({
      width: 128,
      height: 128,
      close: () => { closed += 1; },
    }),
  });

  // 130개 SVG 로드 → 128개 상한으로 퇴거 발생
  for (let i = 0; i < 130; i++) {
    await cache.loadKey({ elementId: `icons:i-${i}`, assetKind: 'svg', qW: 64, qH: 64 });
  }
  assert.ok(cache.stats().entries <= 128);
  assert.ok(closed >= 2);
  // 퇴거된 i-0은 fallbackSourceByElement에서도 사라져 닫힌 객체가 반환되지 않음
  const hit0 = cache.getOrSchedule({ elementId: 'icons:i-0', assetKind: 'svg', interacting: true, targetW: 64, targetH: 64 });
  assert.equal(hit0.source, null);

  // ensureElementsDecoded 타임아웃 및 실패 처리
  const dec = await cache.ensureElementsDecoded(
    [
      { id: '1', kind: 'element', elementId: 'icons:slow', assetKind: 'svg', w: 64, h: 64 },
      { id: '2', kind: 'element', elementId: 'icons:fail', assetKind: 'svg', w: 64, h: 64 },
    ],
    { timeoutMs: 25 },
  );
  assert.equal(dec.ok, false);
  assert.ok(fetchCount >= 132);
});
