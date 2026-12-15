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

test('A-10: swapBgraToRgba32와 createRawBgraImage.toRegionCanvas는 지정 영역만 변환·클램프한다', async () => {
  const mod = await import('./drawFrame.js');
  assert.equal(typeof mod.swapBgraToRgba32, 'function');

  // 3×2 BGRA 입력 (마지막 픽셀 alpha=0이어도 출력 alpha=255 고정)
  const w = 3;
  const h = 2;
  const bgra = new Uint8Array([
    10, 20, 30, 0,
    40, 50, 60, 128,
    70, 80, 90, 255,
    11, 22, 33, 0,
    44, 55, 66, 99,
    77, 88, 99, 255,
  ]);
  const dst = new Uint8ClampedArray(w * h * 4);
  mod.swapBgraToRgba32(bgra, dst, w * h);
  assert.deepEqual(Array.from(dst.slice(0, 12)), [30, 20, 10, 255, 60, 50, 40, 255, 90, 80, 70, 255]);
  assert.deepEqual(Array.from(dst.slice(12, 24)), [33, 22, 11, 255, 66, 55, 44, 255, 99, 88, 77, 255]);

  // 비정렬 오프셋 뷰에서도 정상 변환
  const unalignedParent = new ArrayBuffer(12);
  const unalignedSrc = new Uint8Array(unalignedParent, 1, 8);
  unalignedSrc.set([5, 6, 7, 1, 8, 9, 10, 2]);
  const unalignedDst = new Uint8ClampedArray(8);
  mod.swapBgraToRgba32(unalignedSrc, unalignedDst, 2);
  assert.deepEqual(Array.from(unalignedDst), [7, 6, 5, 255, 10, 9, 8, 255]);

  // toRegionCanvas: (1, 1)에서 2×1 영역만 변환하고 전체 toCanvasSource는 호출하지 않음
  const rawImg = /** @type {any} */ (mod.createRawBgraImage(bgra, w, h));
  assert.equal(typeof rawImg.toRegionCanvas, 'function');
  /** @type {Array<[number, number]>} */
  const createdSizes = [];
  /** @type {Uint8ClampedArray | null} */
  let regionPixels = null;
  const reg = rawImg.toRegionCanvas(1, 1, 5, 3, (cw, ch) => {
    createdSizes.push([cw, ch]);
    return {
      width: cw,
      height: ch,
      getContext: () => ({
        createImageData: (iw, ih) => ({ data: new Uint8ClampedArray(iw * ih * 4) }),
        putImageData: (imgData) => {
          regionPixels = new Uint8ClampedArray(imgData.data);
        },
      }),
    };
  });
  assert.ok(reg && reg.x === 1 && reg.y === 1 && reg.w === 2 && reg.h === 1);
  assert.deepEqual(createdSizes, [[2, 1]]);
  assert.deepEqual(Array.from(regionPixels ?? []), [66, 55, 44, 255, 99, 88, 77, 255]);
});

test('N-01·N-02: sampleBgraMagnifierPatch와 rawImg.samplePatch는 rawData에서 13×11 패치와 중심 RGB를 직접 읽는다', async () => {
  const mod = await import('./drawFrame.js');
  assert.equal(typeof mod.sampleBgraMagnifierPatch, 'function');

  // 4×4 BGRA 버퍼 (픽셀 (x, y): B=10+x, G=20+y, R=100+x*10+y, A=0)
  const w = 4;
  const h = 4;
  const bgra = new Uint8Array(w * h * 4);
  for (let y = 0; y < h; y++) {
    for (let x = 0; x < w; x++) {
      const i = (y * w + x) * 4;
      bgra[i] = 10 + x;
      bgra[i + 1] = 20 + y;
      bgra[i + 2] = 100 + x * 10 + y;
      bgra[i + 3] = 0;
    }
  }
  const rawImg = /** @type {any} */ (mod.createRawBgraImage(bgra, w, h));
  const outBuf = new Uint8ClampedArray(13 * 11 * 4);
  outBuf.fill(99);
  const rect = { sx: 0, sy: 0, sw: 4, sh: 4, dstCol: 6, dstRow: 5 };
  const res = rawImg.samplePatch(1, 2, rect, 13, 11, outBuf);
  assert.ok(res);
  // 중심 (1,2): R=112, G=22, B=11
  assert.deepEqual(res.rgb, [112, 22, 11]);
  assert.equal(res.patch.data, outBuf, '전달된 버퍼를 재사용한다');
  // 경계 밖 (0,0)은 0으로 지워진다
  assert.deepEqual(Array.from(outBuf.slice(0, 4)), [0, 0, 0, 0]);
  // (dstCol+1, dstRow+2) = (7, 7)은 이미지 (1, 2) 픽셀이어야 함
  const centerOff = (7 * 13 + 7) * 4;
  assert.deepEqual(Array.from(outBuf.slice(centerOff, centerOff + 4)), [112, 22, 11, 255]);
});

test('primeDrawFrameListener는 취소·이미 소비된 세션 및 조기 반환 버퍼를 복사 없이 즉시 releaseBuffer한다', async (t) => {
  const webview = new EventTarget();
  const released = [];
  webview.releaseBuffer = (buffer) => released.push(buffer);
  globalThis.chrome = { webview };
  t.after(() => {
    delete globalThis.chrome;
  });

  const unprime = primeDrawFrameListener();
  t.after(() => unprime());

  const origSlice = Uint8Array.prototype.slice;
  let sliceCount = 0;
  Uint8Array.prototype.slice = function patchedSlice(...args) {
    sliceCount += 1;
    return origSlice.apply(this, args);
  };
  t.after(() => {
    Uint8Array.prototype.slice = origSlice;
  });

  // 1) 세션 101 시작 직후 Esc 취소(abort) -> 뒤늦게 도착한 prefetch 버퍼는 무복사 + 즉시 releaseBuffer
  const abortCtrl = new AbortController();
  const pending101 = readDrawFrame(101, abortCtrl.signal, async () => {});
  abortCtrl.abort();
  assert.equal(await pending101, null);

  const lateAbortedBuf = new Uint8Array([1, 2, 3, 255]).buffer;
  webview.dispatchEvent(
    Object.assign(new Event('sharedbufferreceived'), {
      additionalData: { session: 101, width: 1, height: 1, format: 'bgra8' },
      getBuffer: () => lateAbortedBuf,
    }),
  );
  assert.equal(sliceCount, 0, '취소된 세션의 뒤늦은 버퍼는 복사하지 않아야 한다');
  assert.deepEqual(released, [lateAbortedBuf]);

  // 2) 세션 102 정상 소비 직후 중복 도착한 버퍼도 무복사 + 즉시 releaseBuffer
  const buf102a = new Uint8Array([9, 8, 7, 255]).buffer;
  const img102 = /** @type {any} */ (
    await readDrawFrame(102, new AbortController().signal, async () => {
      webview.dispatchEvent(
        Object.assign(new Event('sharedbufferreceived'), {
          additionalData: { session: 102, width: 1, height: 1, format: 'bgra8' },
          getBuffer: () => buf102a,
        }),
      );
    })
  );
  assert.ok(img102 && img102.kind === 'raw-bgra');
  const slicesAfter102 = sliceCount;

  const buf102Dup = new Uint8Array([9, 8, 7, 255]).buffer;
  webview.dispatchEvent(
    Object.assign(new Event('sharedbufferreceived'), {
      additionalData: { session: 102, width: 1, height: 1, format: 'bgra8' },
      getBuffer: () => buf102Dup,
    }),
  );
  assert.equal(sliceCount, slicesAfter102, '이미 소비된 세션의 중복 버퍼는 복사하지 않아야 한다');
  assert.ok(released.includes(buf102Dup));

  // 3) 최신 스태시(104) 보관 중 구세션(103) 또는 비-bgra8 포맷이 오더라도 releaseBuffer 누락 없음
  const buf104 = new Uint8Array([4, 5, 6, 255]).buffer;
  const bufOlder103 = new Uint8Array([3, 3, 3, 255]).buffer;
  const bufNonBgra = new Uint8Array([7, 7, 7, 255]).buffer;
  webview.dispatchEvent(
    Object.assign(new Event('sharedbufferreceived'), {
      additionalData: { session: 104, width: 1, height: 1, format: 'bgra8' },
      getBuffer: () => buf104,
    }),
  );
  const slicesAfter104 = sliceCount;
  webview.dispatchEvent(
    Object.assign(new Event('sharedbufferreceived'), {
      additionalData: { session: 103, width: 1, height: 1, format: 'bgra8' },
      getBuffer: () => bufOlder103,
    }),
  );
  webview.dispatchEvent(
    Object.assign(new Event('sharedbufferreceived'), {
      additionalData: { session: 105, width: 1, height: 1, format: 'rgba8' },
      getBuffer: () => bufNonBgra,
    }),
  );
  assert.equal(sliceCount, slicesAfter104);
  assert.ok(released.includes(bufOlder103));
  assert.ok(released.includes(bufNonBgra));

  // 스태시된 104는 여전히 정상 소비된다
  const img104 = /** @type {any} */ (await readDrawFrame(104, new AbortController().signal, async () => {}));
  assert.deepEqual(Array.from(img104.data), [4, 5, 6, 255]);
});

test('receive에서 getBuffer가 undefined를 돌려주거나 예외를 던져도 releaseBuffer를 부르지 않고 null로 끝난다', async (t) => {
  const webview = new EventTarget();
  const released = [];
  webview.releaseBuffer = (buffer) => released.push(buffer);
  globalThis.chrome = { webview };
  t.after(() => {
    delete globalThis.chrome;
  });

  // 1) getBuffer()가 undefined 반환
  const p1 = readDrawFrame(201, new AbortController().signal, async () => {
    webview.dispatchEvent(
      Object.assign(new Event('sharedbufferreceived'), {
        additionalData: { session: 201, width: 1, height: 1, format: 'bgra8' },
        getBuffer: () => undefined,
      }),
    );
  });
  assert.equal(await p1, null);
  assert.equal(released.length, 0);

  // 2) getBuffer()가 예외를 던짐
  const p2 = readDrawFrame(202, new AbortController().signal, async () => {
    webview.dispatchEvent(
      Object.assign(new Event('sharedbufferreceived'), {
        additionalData: { session: 202, width: 1, height: 1, format: 'bgra8' },
        getBuffer: () => {
          throw new Error('buffer unavailable');
        },
      }),
    );
  });
  assert.equal(await p2, null);
  assert.equal(released.length, 0);
});

test('readDrawFrame은 request() 완료 시점부터 공유 버퍼 대기 시한을 재고 request() 실패 시 즉시 null로 폴백한다', async (t) => {
  const webview = new EventTarget();
  const released = [];
  webview.releaseBuffer = (buffer) => released.push(buffer);
  globalThis.chrome = { webview };
  t.after(() => {
    delete globalThis.chrome;
  });

  // 1) request()가 거부되면 1초 타이머를 기다리지 않고 즉시 null 반환
  const t0 = Date.now();
  const failed = await readDrawFrame(301, new AbortController().signal, async () => {
    throw new Error('ipc failed');
  });
  const elapsedReject = Date.now() - t0;
  assert.equal(failed, null);
  assert.ok(elapsedReject < 300, `request 실패 시 즉시 폴백해야 함 (경과: ${elapsedReject}ms)`);

  // 2) 느린 환경에서 request() 완료까지 1050ms가 걸린 직후 공유 버퍼가 도착해도 버퍼를 버리지 않고 수신해야 함
  const slowBuf = new Uint8Array([9, 8, 7, 255]).buffer;
  const slowImg = /** @type {any} */ (
    await readDrawFrame(302, new AbortController().signal, async () => {
      await new Promise((r) => setTimeout(r, 1050));
      setTimeout(() => {
        webview.dispatchEvent(
          Object.assign(new Event('sharedbufferreceived'), {
            additionalData: { session: 302, width: 1, height: 1, format: 'bgra8' },
            getBuffer: () => slowBuf,
          }),
        );
      }, 20);
    })
  );
  assert.ok(slowImg && slowImg.kind === 'raw-bgra', '느린 request() 완료 직후 도착한 공유 버퍼가 유지되어야 함');
  assert.deepEqual(Array.from(slowImg.data), [9, 8, 7, 255]);
  assert.deepEqual(released, [slowBuf]);
});

