import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { test } from 'node:test';
import { generateKeyPair } from './lib/minisign.mjs';
import { checkStorePe, verifyLocalStage } from './release-verify.mjs';
import { generateWinExeFeed } from './sign-release-feeds.mjs';

function makeMinimalZip(entries) {
  // PowerShell .NET ZipFile 또는 Node/Python 없이도 쓸 수 있게 테스트에서는 정식 ZIP 생성(node zlib stored 방식)
  const localParts = [];
  const cdParts = [];
  let offset = 0;

  // CRC32 table
  const crcTable = new Uint32Array(256);
  for (let n = 0; n < 256; n += 1) {
    let c = n;
    for (let k = 0; k < 8; k += 1) {
      c = c & 1 ? 0xedb88320 ^ (c >>> 1) : c >>> 1;
    }
    crcTable[n] = c >>> 0;
  }
  const crc32 = (b) => {
    let c = 0xffffffff;
    for (let i = 0; i < b.length; i += 1) c = crcTable[(c ^ b[i]) & 0xff] ^ (c >>> 8);
    return (c ^ 0xffffffff) >>> 0;
  };

  for (const [name, data] of entries) {
    const nameBuf = Buffer.from(name, 'utf8');
    const crc = crc32(data);
    const lh = Buffer.alloc(30 + nameBuf.length);
    lh.writeUInt32LE(0x04034b50, 0);
    lh.writeUInt16LE(20, 4);
    lh.writeUInt32LE(crc, 14);
    lh.writeUInt32LE(data.length, 18);
    lh.writeUInt32LE(data.length, 22);
    lh.writeUInt16LE(nameBuf.length, 26);
    nameBuf.copy(lh, 30);

    const cd = Buffer.alloc(46 + nameBuf.length);
    cd.writeUInt32LE(0x02014b50, 0);
    cd.writeUInt16LE(20, 4);
    cd.writeUInt16LE(20, 6);
    cd.writeUInt32LE(crc, 16);
    cd.writeUInt32LE(data.length, 20);
    cd.writeUInt32LE(data.length, 24);
    cd.writeUInt16LE(nameBuf.length, 28);
    cd.writeUInt32LE(offset, 42);
    nameBuf.copy(cd, 46);

    localParts.push(lh, data);
    cdParts.push(cd);
    offset += lh.length + data.length;
  }
  const cdBuf = Buffer.concat(cdParts);
  const eocd = Buffer.alloc(22);
  eocd.writeUInt32LE(0x06054b50, 0);
  eocd.writeUInt16LE(entries.length, 8);
  eocd.writeUInt16LE(entries.length, 10);
  eocd.writeUInt32LE(cdBuf.length, 12);
  eocd.writeUInt32LE(offset, 16);
  return Buffer.concat([...localParts, cdBuf, eocd]);
}

function makeFakePe(extraText = '') {
  const header = Buffer.alloc(128);
  header.writeUInt16LE(0x5a4d, 0);
  return Buffer.concat([header, Buffer.from(extraText, 'utf8')]);
}

test('release-verify: 정상 스테이징 통과 및 금지 파일·서명 변조·누락·Store 격리 위반 차단', () => {
  const tmp = fs.mkdtempSync(path.join(os.tmpdir(), 'shookshok-verify-'));
  try {
    const nsis = path.join(tmp, 'Shookshok_1.0.1_x64-setup.exe');
    const portable = path.join(tmp, 'Shookshok_1.0.1_x64-portable.zip');
    fs.writeFileSync(nsis, makeFakePe('clean-nsis'));
    fs.writeFileSync(
      portable,
      makeMinimalZip([
        ['Shookshok.exe', makeFakePe('clean-portable')],
        ['Shookshok.portable', Buffer.alloc(0)],
        ['LICENSE', Buffer.from('MIT')],
      ]),
    );

    const kp = generateKeyPair('verify-test');
    const pubkeys = [{ name: 'TEST', keyId: kp.keyId, publicKeyBase64: kp.publicKeyBase64 }];
    generateWinExeFeed({
      version: '1.0.1',
      releaseSeq: 2,
      nsisPath: nsis,
      portablePath: portable,
      outDir: tmp,
      privateKeyInput: kp.secretPayload,
      pubkeys,
    });

    const storeClean = path.join(tmp, 'store-clean.exe');
    fs.writeFileSync(storeClean, makeFakePe('Microsoft Store clean binary'));
    assert.equal(checkStorePe(storeClean).ok, true);

    const storeDirty = path.join(tmp, 'store-dirty.exe');
    fs.writeFileSync(storeDirty, makeFakePe('https://github.com/djqanrudgns12/screen-ink/releases/latest/download/latest-win-exe.json'));
    assert.throws(() => checkStorePe(storeDirty), /Store 격리 위반/);

    const ok = verifyLocalStage({ dir: tmp, tag: 'v1.0.1', storeExe: storeClean, pubkeys });
    assert.equal(ok.ok, true);

    // 1. latest-win.json 혼입 차단
    fs.writeFileSync(path.join(tmp, 'latest-win.json'), '{}');
    assert.throws(() => verifyLocalStage({ dir: tmp, tag: 'v1.0.1', pubkeys }), /공개 금지 자산/);
    fs.unlinkSync(path.join(tmp, 'latest-win.json'));

    // 2. 서명 변조 차단
    const sigPath = path.join(tmp, 'latest-win-exe.json.minisig');
    const origSig = fs.readFileSync(sigPath, 'utf8');
    fs.writeFileSync(sigPath, origSig.replace('feed|2|1.0.1', 'feed|1|1.0.1'));
    assert.throws(() => verifyLocalStage({ dir: tmp, tag: 'v1.0.1', pubkeys }));
    fs.writeFileSync(sigPath, origSig);

    // 3. Shookshok.portable 누락 차단
    fs.writeFileSync(
      portable,
      makeMinimalZip([
        ['Shookshok.exe', makeFakePe('clean-portable')],
        ['LICENSE', Buffer.from('MIT')],
      ]),
    );
    generateWinExeFeed({
      version: '1.0.1',
      releaseSeq: 2,
      nsisPath: nsis,
      portablePath: portable,
      outDir: tmp,
      privateKeyInput: kp.secretPayload,
      pubkeys,
    });
    assert.throws(() => verifyLocalStage({ dir: tmp, tag: 'v1.0.1', pubkeys }), /Shookshok\.portable/);
  } finally {
    fs.rmSync(tmp, { recursive: true, force: true });
  }
});

// 미사용 경고 방지용 참조
void execFileSync;
