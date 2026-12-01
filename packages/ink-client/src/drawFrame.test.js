import { test } from 'node:test';
import assert from 'node:assert/strict';
import { primeDrawFrameListener, readDrawFrame } from './drawFrame.js';

test('세션이 끝난 뒤 비트맵이 도착해도 공유 버퍼와 비트맵을 한 번씩 놓는다', async (t) => {
  const webview = new EventTarget();
  const released = [];
  webview.releaseBuffer = (buffer) => released.push(buffer);
  const decoding = Promise.withResolvers();
  const close = t.mock.fn();
  // 이 파일의 독립된 노드 프로세스에 웹뷰 이벤트와 비트맵 해석 완료 시점을 재현한다.
  globalThis.chrome = { webview };
  globalThis.ImageData = class {};
  globalThis.createImageBitmap = () => decoding.promise;
  t.after(() => {
    delete globalThis.chrome;
    delete globalThis.ImageData;
    delete globalThis.createImageBitmap;
  });

  const controller = new AbortController();
  const pending = readDrawFrame(2, controller.signal, async () => {});
  const buffer = new ArrayBuffer(4);
  const getBuffer = t.mock.fn(() => buffer);
  for (const session of [1, 2]) {
    const event = Object.assign(new Event('sharedbufferreceived'), { additionalData: { session, width: 1, height: 1 }, getBuffer });
    webview.dispatchEvent(event);
  }
  controller.abort();
  assert.equal(await pending, null);
  assert.equal(getBuffer.mock.callCount(), 1);
  decoding.resolve({ close });
  await decoding.promise;
  assert.deepEqual(released, [buffer]);
  assert.equal(close.mock.callCount(), 1);
});

test('bgra8 공유 버퍼는 createImageBitmap 없이 즉시 복사·해제하고 지연 2D RGBA(alpha=255) 변환을 제공한다', async (t) => {
  const webview = new EventTarget();
  const released = [];
  webview.releaseBuffer = (buffer) => released.push(buffer);
  globalThis.chrome = { webview };
  t.after(() => {
    delete globalThis.chrome;
  });

  const controller = new AbortController();
  const pending = readDrawFrame(7, controller.signal, async () => {});
  // BGRA: [B=10, G=20, R=30, A=0] -> GDI BitBlt alpha=0 케이스
  const buffer = new Uint8Array([10, 20, 30, 0]).buffer;
  webview.dispatchEvent(
    Object.assign(new Event('sharedbufferreceived'), {
      additionalData: { session: 7, width: 1, height: 1, format: 'bgra8' },
      getBuffer: () => buffer,
    }),
  );

  const img = /** @type {any} */ (await pending);
  assert.ok(img && img.kind === 'raw-bgra');
  assert.equal(img.width, 1);
  assert.equal(img.height, 1);
  assert.deepEqual(Array.from(img.data), [10, 20, 30, 0]);
  assert.deepEqual(released, [buffer]);

  let putData = null;
  const fakeCtx = {
    createImageData: (w, h) => ({ data: new Uint8ClampedArray(w * h * 4) }),
    putImageData: (d) => {
      putData = d.data;
    },
  };
  const fakeCanvas = { width: 1, height: 1, getContext: () => fakeCtx };
  const c1 = img.toCanvasSource(() => fakeCanvas);
  const c2 = img.toCanvasSource(() => {
    throw new Error('should use cache');
  });
  assert.equal(c1, fakeCanvas);
  assert.equal(c2, fakeCanvas);
  assert.deepEqual(Array.from(putData), [30, 20, 10, 255]);
  img.close();
  assert.equal(fakeCanvas.width, 0);
});

test('DZ-14-B: bgra8 크기 불일치·오버플로·음수 크기는 거부한다', async (t) => {
  const webview = new EventTarget();
  const released = [];
  webview.releaseBuffer = (buffer) => released.push(buffer);
  globalThis.chrome = { webview };
  t.after(() => {
    delete globalThis.chrome;
  });

  // 2×2 bgra8는 최소 16바이트 필요 — 8바이트 버퍼는 거부되어야 함
  const controller = new AbortController();
  const pending = readDrawFrame(9, controller.signal, async () => {});
  const smallBuf = new Uint8Array(8).buffer;
  webview.dispatchEvent(
    Object.assign(new Event('sharedbufferreceived'), {
      additionalData: { session: 9, width: 2, height: 2, format: 'bgra8' },
      getBuffer: () => smallBuf,
    }),
  );
  assert.equal(await pending, null);
  assert.deepEqual(released, [smallBuf]);

  // createRawBgraImage.toCanvasSource도 버퍼 길이 부족 시 null 반환
  const { createRawBgraImage } = await import('./drawFrame.js');
  const bad = createRawBgraImage(new Uint8Array(4), 2, 2);
  assert.equal(bad.toCanvasSource(() => {
    throw new Error('should not allocate canvas for truncated raw-bgra');
  }), null);
});

test('primeDrawFrameListener는 선행 푸시된 bgra8 프레임을 즉시 복사·해제하고 readDrawFrame에서 0-IPC로 소비한다', async (t) => {
  const webview = new EventTarget();
  const released = [];
  webview.releaseBuffer = (buffer) => released.push(buffer);
  globalThis.chrome = { webview };
  t.after(() => {
    delete globalThis.chrome;
  });

  const unprime = primeDrawFrameListener();
  t.after(() => unprime());

  // 1) readDrawFrame 호출 전에 도착한 세션 42 프레임이 즉시 복사·releaseBuffer된다
  const earlyBuf = new Uint8Array([11, 22, 33, 255]).buffer;
  webview.dispatchEvent(
    Object.assign(new Event('sharedbufferreceived'), {
      additionalData: { session: 42, width: 1, height: 1, format: 'bgra8' },
      getBuffer: () => earlyBuf,
    }),
  );
  assert.deepEqual(released, [earlyBuf]);

  const request = t.mock.fn(async () => {});
  const img = /** @type {any} */ (await readDrawFrame(42, new AbortController().signal, request));
  assert.equal(request.mock.callCount(), 0, '스태시된 프레임은 IPC request 없이 즉시 소비');
  assert.ok(img && img.kind === 'raw-bgra');
  assert.deepEqual(Array.from(img.data), [11, 22, 33, 255]);

  // 2) 이전 세션(43)의 남은 스태시는 새 세션(44) 진입 시 폐기되고 request()를 정상 호출한다
  const staleBuf = new Uint8Array([1, 2, 3, 255]).buffer;
  webview.dispatchEvent(
    Object.assign(new Event('sharedbufferreceived'), {
      additionalData: { session: 43, width: 1, height: 1, format: 'bgra8' },
      getBuffer: () => staleBuf,
    }),
  );
  const freshBuf = new Uint8Array([44, 55, 66, 255]).buffer;
  const req44 = t.mock.fn(async () => {
    webview.dispatchEvent(
      Object.assign(new Event('sharedbufferreceived'), {
        additionalData: { session: 44, width: 1, height: 1, format: 'bgra8' },
        getBuffer: () => freshBuf,
      }),
    );
  });
  const img44 = /** @type {any} */ (await readDrawFrame(44, new AbortController().signal, req44));
  assert.equal(req44.mock.callCount(), 1);
  assert.deepEqual(Array.from(img44.data), [44, 55, 66, 255]);
  // 활성 세션(44) 수신 중 prime 리스너가 중복 releaseBuffer하지 않았는지 확인
  assert.equal(released.filter((b) => b === freshBuf).length, 1);
});
