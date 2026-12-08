import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { test } from 'node:test';
import { fileURLToPath } from 'node:url';
import { generateKeyPair, signData } from './lib/minisign.mjs';
import { checkReleaseBinary, checkStorePe, checkTelemetryBinary, parseZipEntries, verifyLocalStage } from './release-verify.mjs';
import { generateWinExeFeed } from './sign-release-feeds.mjs';

test('release-verify: 소스의 버전을 검사하고 태그가 다르면 스테이징 검사 전에 중단한다', () => {
  const script = fileURLToPath(new URL('./release-verify.mjs', import.meta.url));
  const config = new URL('../apps/screen-ink/src-tauri/tauri.conf.json', import.meta.url);
  const { version } = JSON.parse(fs.readFileSync(config, 'utf8'));
  const wrongTag = `v${Number(version.split('.')[0]) + 1}.0.0`;
  const verify = (...args) => spawnSync(process.execPath, [script, ...args], { encoding: 'utf8' });

  const matching = verify('--check-version', '--tag', `v${version}`);
  assert.equal(matching.status, 0, matching.stderr);
  assert.ok(matching.stdout.includes(`v${version}`));

  const mismatched = verify('--check-version', '--tag', wrongTag);
  assert.equal(mismatched.status, 1, mismatched.stderr);
  assert.match(mismatched.stderr, /버전 불일치/);
  assert.ok(mismatched.stderr.includes(wrongTag));

  const staging = verify('--local', '없는-스테이징-폴더', '--tag', wrongTag);
  assert.equal(staging.status, 1, staging.stderr);
  assert.match(staging.stderr, /버전 불일치/);
});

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

// PE32/PE32+의 일반 가져오기와 지연 가져오기가 같은 섹션에 있는 작은 이미지.
function makeImportPe(regular, delayed, plus = true) {
  const pe = Buffer.alloc(1024);
  const nt = 0x40;
  const optional = nt + 24;
  const directories = optional + (plus ? 112 : 96);
  const section = directories + 16 * 8;
  pe.write('MZ');
  pe.writeUInt32LE(nt, 0x3c);
  pe.write('PE', nt);
  pe.writeUInt16LE(1, nt + 6);
  pe.writeUInt16LE(section - optional, nt + 20);
  pe.writeUInt16LE(plus ? 0x20b : 0x10b, optional);
  pe.writeUInt32LE(16, directories - 4);
  pe.writeUInt32LE(0x1000, directories + 8);
  pe.writeUInt32LE(40, directories + 12);
  pe.writeUInt32LE(0x1040, directories + 13 * 8);
  pe.writeUInt32LE(64, directories + 13 * 8 + 4);
  pe.writeUInt32LE(512, section + 8);
  pe.writeUInt32LE(0x1000, section + 12);
  pe.writeUInt32LE(512, section + 16);
  pe.writeUInt32LE(512, section + 20);
  pe.writeUInt32LE(0x1100, 512 + 12);
  pe.writeUInt32LE(1, 576);
  pe.writeUInt32LE(0x1140, 576 + 4);
  pe.write(regular, 768);
  pe.write(delayed, 832);
  return pe;
}

test('Windows N 검사에서 일반 가져오기만 차단하고 손상된 PE는 거부한다', (t) => {
  const tmp = fs.mkdtempSync(path.join(os.tmpdir(), 'media-imports-'));
  t.after(() => fs.rmSync(tmp, { recursive: true, force: true }));
  const script = fileURLToPath(new URL('./release-verify.mjs', import.meta.url));
  function check(filename, data) {
    const target = path.join(tmp, filename);
    fs.writeFileSync(target, data);
    return spawnSync(process.execPath, [script, '--check-no-media-imports', target], { encoding: 'utf8' });
  }
  const good = makeImportPe('KERNEL32.dll', 'mfplat.dll');
  const clean = check('portable.zip', makeMinimalZip([['Shookshok.exe', good]]));
  assert.equal(clean.status, 0, clean.stderr);
  for (const dll of ['MFPLAT.dll', 'mfreadwrite.dll', 'mf.dll']) {
    const bad = makeImportPe(dll, 'USER32.dll', false);
    const result = check('store.msix', makeMinimalZip([['screen-ink.exe', bad]]));
    assert.equal(result.status, 1);
    assert.ok(result.stderr.includes(dll), result.stderr);
  }
  good.writeUInt32LE(0x3000, 512 + 12);
  assert.equal(check('broken.exe', good).status, 1);
  assert.equal(check('truncated.exe', good.subarray(0, 100)).status, 1);
});

function makeFakePe(extraText = '') {
  const header = Buffer.alloc(128);
  header.writeUInt16LE(0x5a4d, 0);
  return Buffer.concat([header, Buffer.from(extraText, 'utf8')]);
}

function makePortableZip(exeText = 'clean-portable', opts = {}) {
  const { includePortableMarker = true, excludeName = null, overrideEntry = null } = opts;
  const entries = [
    ['Shookshok.exe', makeFakePe(exeText)],
    ...(includePortableMarker ? [['Shookshok.portable', Buffer.alloc(0)]] : []),
    ['LICENSE', Buffer.from('MIT')],
    ['elements/elements-manifest.json', Buffer.from('{}')],
    ['elements/THIRD-PARTY-NOTICES.txt', Buffer.from('notices')],
    ['elements/emoji-3d.pak', Buffer.from('SHOKELM1\0\0\0\0')],
    ['elements/emoji-vec.pak', Buffer.from('SHOKELM1\0\0\0\0')],
    ['elements/graphics.pak', Buffer.from('SHOKELM1\0\0\0\0')],
    ['elements/illust.pak', Buffer.from('SHOKELM1\0\0\0\0')],
    ['elements/icons.pak', Buffer.from('SHOKELM1\0\0\0\0')],
  ]
    .filter(([name]) => name !== excludeName)
    .map(([name, buf]) => (overrideEntry && overrideEntry[0] === name ? [name, overrideEntry[1]] : [name, buf]));
  return makeMinimalZip(entries);
}

test('release-verify: 정상 스테이징 통과 및 금지 파일·서명 변조·누락·Store 격리 위반 차단', () => {
  const tmp = fs.mkdtempSync(path.join(os.tmpdir(), 'shookshok-verify-'));
  try {
    const nsis = path.join(tmp, 'Shookshok_1.0.1_x64-setup.exe');
    const portable = path.join(tmp, 'Shookshok_1.0.1_x64-portable.zip');
    fs.writeFileSync(nsis, makeFakePe('clean-nsis'));
    fs.writeFileSync(portable, makePortableZip('clean-portable'));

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

    const rebuildWinFeed = () =>
      generateWinExeFeed({
        version: '1.0.1',
        releaseSeq: 2,
        nsisPath: nsis,
        portablePath: portable,
        outDir: tmp,
        privateKeyInput: kp.secretPayload,
        pubkeys,
      });

    // 3. Shookshok.portable 누락 차단
    fs.writeFileSync(portable, makePortableZip('clean-portable', { includePortableMarker: false }));
    rebuildWinFeed();
    assert.throws(() => verifyLocalStage({ dir: tmp, tag: 'v1.0.1', pubkeys }), /Shookshok\.portable/);

    // 4. elements 팩 누락 · 0바이트 · 헤더 불량 차단
    fs.writeFileSync(portable, makePortableZip('clean-portable', { excludeName: 'elements/emoji-3d.pak' }));
    rebuildWinFeed();
    assert.throws(() => verifyLocalStage({ dir: tmp, tag: 'v1.0.1', pubkeys }), /elements\/emoji-3d\.pak/);

    fs.writeFileSync(portable, makePortableZip('clean-portable', { overrideEntry: ['elements/emoji-3d.pak', Buffer.alloc(0)] }));
    rebuildWinFeed();
    assert.throws(() => verifyLocalStage({ dir: tmp, tag: 'v1.0.1', pubkeys }), /비어 있습니다/);

    fs.writeFileSync(portable, makePortableZip('clean-portable', { overrideEntry: ['elements/emoji-3d.pak', Buffer.from('BADMAGIC')] }));
    rebuildWinFeed();
    assert.throws(() => verifyLocalStage({ dir: tmp, tag: 'v1.0.1', pubkeys }), /SHOKELM1/);
  } finally {
    fs.rmSync(tmp, { recursive: true, force: true });
  }
});

/** makeMinimalZip 결과를 MakeAppx(MSIX)처럼 ZIP64 레코드로 바꾼다: 크기·위치는 0xFFFFFFFF + 확장 필드, 끝에 ZIP64 EOCD·로케이터. */
function toZip64(zip) {
  const entries = parseZipEntries(zip);
  const eocdAt = zip.length - 22;
  const cdStart = zip.readUInt32LE(eocdAt + 16);
  const locals = zip.subarray(0, cdStart);
  const cds = [];
  let ptr = cdStart;
  for (const e of entries) {
    const nameLen = zip.readUInt16LE(ptr + 28);
    const head = Buffer.from(zip.subarray(ptr, ptr + 46));
    const uncompressed = head.readUInt32LE(24);
    head.writeUInt32LE(0xffffffff, 20);
    head.writeUInt32LE(0xffffffff, 24);
    head.writeUInt32LE(0xffffffff, 42);
    head.writeUInt16LE(4 + 24, 30);
    const extra = Buffer.alloc(4 + 24);
    extra.writeUInt16LE(0x0001, 0);
    extra.writeUInt16LE(24, 2);
    extra.writeBigUInt64LE(BigInt(uncompressed), 4);
    extra.writeBigUInt64LE(BigInt(e.compressedSize), 12);
    extra.writeBigUInt64LE(BigInt(e.localHeaderOffset), 20);
    cds.push(head, zip.subarray(ptr + 46, ptr + 46 + nameLen), extra);
    ptr += 46 + nameLen;
  }
  const cd = Buffer.concat(cds);
  const z64 = Buffer.alloc(56);
  z64.writeUInt32LE(0x06064b50, 0);
  z64.writeBigUInt64LE(44n, 4);
  z64.writeUInt16LE(45, 12);
  z64.writeUInt16LE(45, 14);
  z64.writeBigUInt64LE(BigInt(entries.length), 24);
  z64.writeBigUInt64LE(BigInt(entries.length), 32);
  z64.writeBigUInt64LE(BigInt(cd.length), 40);
  z64.writeBigUInt64LE(BigInt(locals.length), 48);
  const loc = Buffer.alloc(20);
  loc.writeUInt32LE(0x07064b50, 0);
  loc.writeBigUInt64LE(BigInt(locals.length + cd.length), 8);
  loc.writeUInt32LE(1, 16);
  const eocd = Buffer.alloc(22);
  eocd.writeUInt32LE(0x06054b50, 0);
  eocd.writeUInt16LE(0xffff, 8);
  eocd.writeUInt16LE(0xffff, 10);
  eocd.writeUInt32LE(0xffffffff, 12);
  eocd.writeUInt32LE(0xffffffff, 16);
  return Buffer.concat([locals, cd, z64, loc, eocd]);
}

test('release-verify: ZIP64 MSIX 안의 Store 실행 파일도 격리 검사한다', () => {
  const tmp = fs.mkdtempSync(path.join(os.tmpdir(), 'shookshok-zip64-'));
  try {
    const manifest = ['AppxManifest.xml', Buffer.from(
      '<Package xmlns="http://schemas.microsoft.com/appx/manifest/foundation/windows10"><Identity Name="C9149C5D.ShookShok"/></Package>',
    )];
    const clean = path.join(tmp, 'clean_store.msix');
    fs.writeFileSync(clean, toZip64(makeMinimalZip([manifest, ['screen-ink.exe', makeFakePe('store clean')]])));
    assert.deepEqual(parseZipEntries(fs.readFileSync(clean)).map((e) => e.name), ['AppxManifest.xml', 'screen-ink.exe']);
    assert.equal(checkStorePe(clean).ok, true);

    for (const xml of [null, '<Package/>', '<Package><Identity Name="Unknown.App"/></Package>',
      '<Package><!-- <Identity Name="C9149C5D.ShookShok"/> --><Identity Name="Wrong"/></Package>']) {
      const entries = [['screen-ink.exe', makeFakePe('store clean')]];
      if (xml) entries.push(['AppxManifest.xml', Buffer.from(xml)]);
      fs.writeFileSync(clean, makeMinimalZip(entries));
      assert.throws(() => checkStorePe(clean), /AppxManifest.xml.*Identity/);
    }

    const dirty = path.join(tmp, 'dirty_store.msix');
    fs.writeFileSync(dirty, toZip64(makeMinimalZip([manifest, ['screen-ink.exe', makeFakePe('latest-win-exe.json')]])));
    assert.throws(() => checkStorePe(dirty), /Store 격리 위반/);

    const dirtySecret = path.join(tmp, 'dirty_secret_store.msix');
    fs.writeFileSync(dirtySecret, toZip64(makeMinimalZip([manifest, ['screen-ink.exe', makeFakePe('phc_leak_token')]])));
    assert.throws(() => checkStorePe(dirtySecret), /텔레메트리 비밀값/);
  } finally {
    fs.rmSync(tmp, { recursive: true, force: true });
  }
});

test('release-verify: 텔레메트리 바이너리 검사는 프록시 엔드포인트를 확인하고 비밀값/직접 도메인을 차단한다', () => {
  const tmp = fs.mkdtempSync(path.join(os.tmpdir(), 'shookshok-tele-bin-'));
  try {
    const endpoint = 'https://telemetry.ssamuniverse.com/v1/batch';
    const cleanExe = path.join(tmp, 'clean.exe');
    fs.writeFileSync(cleanExe, makeFakePe(endpoint));
    assert.equal(checkTelemetryBinary(cleanExe).ok, true);

    const cleanMsix = path.join(tmp, 'clean.msix');
    fs.writeFileSync(cleanMsix, toZip64(makeMinimalZip([['screen-ink.exe', makeFakePe(endpoint)]])));
    assert.equal(checkTelemetryBinary(cleanMsix).ok, true);

    const appDir = path.join(tmp, 'Shookshok.app');
    fs.mkdirSync(path.join(appDir, 'Contents', 'MacOS'), { recursive: true });
    fs.writeFileSync(path.join(appDir, 'Contents', 'MacOS', 'Shookshok'), Buffer.from(`macho ${endpoint}`, 'utf8'));
    assert.equal(checkTelemetryBinary(appDir).ok, true);

    const secretLeak = path.join(tmp, 'secret.exe');
    fs.writeFileSync(secretLeak, makeFakePe(`${endpoint} phc_1234567890`));
    assert.throws(() => checkTelemetryBinary(secretLeak), /텔레메트리 비밀값/);

    const directHostUtf16 = path.join(tmp, 'utf16-direct.exe');
    fs.writeFileSync(
      directHostUtf16,
      Buffer.concat([makeFakePe(endpoint), Buffer.from('eu.i.posthog.com', 'utf16le')]),
    );
    assert.throws(() => checkTelemetryBinary(directHostUtf16), /텔레메트리 비밀값/);

    const missingEndpoint = path.join(tmp, 'missing-endpoint.exe');
    fs.writeFileSync(missingEndpoint, makeFakePe('no endpoint here'));
    assert.throws(() => checkTelemetryBinary(missingEndpoint), /프록시 엔드포인트 미포함/);
  } finally {
    fs.rmSync(tmp, { recursive: true, force: true });
  }
});

test('release-verify: expires_at NaN·SHA256SUMS 누락·--require-mac 정합성을 검증한다', async (t) => {
  const tmp = fs.mkdtempSync(path.join(os.tmpdir(), 'shookshok-verify-strict-'));
  try {
    const nsis = path.join(tmp, 'Shookshok_1.0.1_x64-setup.exe');
    const portable = path.join(tmp, 'Shookshok_1.0.1_x64-portable.zip');
    fs.writeFileSync(nsis, makeFakePe('clean-nsis'));
    fs.writeFileSync(portable, makePortableZip('clean-portable'));

    const kp = generateKeyPair('verify-strict');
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

    // 1. requireMac 누락 차단
    assert.throws(() => verifyLocalStage({ dir: tmp, tag: 'v1.0.1', pubkeys, requireMac: true }), /latest-mac\.json/);
    const verifyWindows = () => verifyLocalStage({ dir: tmp, tag: 'v1.0.1', pubkeys, windowsOnly: true });
    assert.throws(verifyWindows, /latest-mac\.json/);

    // 2. 현재 판의 macOS 자산 이름과 ZIP 해시를 검증한다.
    const macDmgName = 'Shookshok_1.0.1_aarch64.dmg';
    const macZipName = 'Shookshok_1.0.1_aarch64.app.zip';
    const macZipBuf = makeMinimalZip([['Shookshok.app/Contents/Info.plist', Buffer.from('<plist/>')]]);
    fs.writeFileSync(path.join(tmp, macZipName), macZipBuf);
    const macSha = createHash('sha256').update(macZipBuf).digest('hex');
    const macFeedPath = path.join(tmp, 'latest-mac.json');
    const macFeed = {
      version: '1.0.1',
      url: `https://github.com/djqanrudgns12/screen-ink/releases/download/v1.0.1/${macZipName}`,
      sha256: macSha,
      notes: ['!테스트 노트'],
    };
    fs.writeFileSync(macFeedPath, JSON.stringify(macFeed));
    const verifyMac = () => verifyLocalStage({ dir: tmp, tag: 'v1.0.1', pubkeys, requireMac: true });
    await t.test('다른 이름의 DMG만 있으면 차단한다', () => {
      fs.writeFileSync(path.join(tmp, 'Shookshok_1.0.0_aarch64.dmg'), 'old dmg');
      assert.throws(verifyMac, /Shookshok_1\.0\.1_aarch64\.dmg/);
    });
    fs.writeFileSync(path.join(tmp, macDmgName), 'current dmg');
    await t.test('이전 맥 피드는 Windows 전용 패치에만 허용한다', () => {
      fs.unlinkSync(path.join(tmp, macDmgName));
      fs.unlinkSync(path.join(tmp, macZipName));
      fs.writeFileSync(macFeedPath, JSON.stringify({
        ...macFeed,
        version: '1.0.0',
        url: macFeed.url.replaceAll('1.0.1', '1.0.0'),
      }));
      assert.throws(verifyMac, /latest-mac\.json.*version/);
      assert.equal(verifyWindows().ok, true);
    });
    fs.writeFileSync(path.join(tmp, macDmgName), 'current dmg');
    fs.writeFileSync(path.join(tmp, macZipName), macZipBuf);
    await t.test('현재 버전으로 표기해도 이전 태그를 가리키는 URL은 차단한다', () => {
      fs.writeFileSync(macFeedPath, JSON.stringify({ ...macFeed, url: macFeed.url.replace('/v1.0.1/', '/v1.0.0/') }));
      assert.throws(verifyMac, /latest-mac\.json.*URL/);
    });
    await t.test('현재 태그에 있어도 다른 이름의 ZIP을 피드에 쓸 수 없다', () => {
      fs.writeFileSync(path.join(tmp, 'mac.zip'), macZipBuf);
      fs.writeFileSync(macFeedPath, JSON.stringify({ ...macFeed, url: macFeed.url.replace(macZipName, 'mac.zip') }));
      assert.throws(verifyMac, /latest-mac\.json.*URL/);
    });
    fs.writeFileSync(macFeedPath, JSON.stringify(macFeed));
    assert.throws(verifyWindows, /이전 latest-mac\.json version/);
    assert.equal(verifyLocalStage({ dir: tmp, tag: 'v1.0.1', pubkeys, requireMac: true }).ok, true);

    fs.writeFileSync(path.join(tmp, macZipName), Buffer.from('tampered-zip'));
    assert.throws(() => verifyLocalStage({ dir: tmp, tag: 'v1.0.1', pubkeys, requireMac: true }), /SHA-256 불일치/);
    fs.unlinkSync(path.join(tmp, macZipName));
    assert.throws(verifyMac, /맥 번들 ZIP이 누락/);
    fs.unlinkSync(macFeedPath);

    // 3. SHA256SUMS.txt 누락 파일 기재 차단 및 필수 항목 누락 차단
    const sumsPath = path.join(tmp, 'SHA256SUMS.txt');
    const origSums = fs.readFileSync(sumsPath, 'utf8');
    fs.writeFileSync(sumsPath, `${origSums}${'0'.repeat(64)}  ghost-file.zip\n`);
    assert.throws(() => verifyLocalStage({ dir: tmp, tag: 'v1.0.1', pubkeys }), /기재 파일 누락/);
    fs.writeFileSync(sumsPath, origSums.split('\n').slice(1).join('\n'));
    assert.throws(() => verifyLocalStage({ dir: tmp, tag: 'v1.0.1', pubkeys }), /필수 항목 누락/);
    fs.writeFileSync(sumsPath, origSums);

    // 4. expires_at NaN 우회 차단 (유효 minisign 재서명 후 Date.parse NaN 검증)
    const feedPath = path.join(tmp, 'latest-win-exe.json');
    const sigPath = path.join(tmp, 'latest-win-exe.json.minisig');
    const badFeed = JSON.parse(fs.readFileSync(feedPath, 'utf8'));
    badFeed.expires_at = 'not-a-date';
    const badBytes = Buffer.from(JSON.stringify(badFeed, null, 2));
    fs.writeFileSync(feedPath, badBytes);
    fs.writeFileSync(sigPath, signData(badBytes, kp.secretPayload, 'shookshok|win|feed|2|1.0.1'), 'utf8');
    assert.throws(() => verifyLocalStage({ dir: tmp, tag: 'v1.0.1', pubkeys }), /만료/);
  } finally {
    fs.rmSync(tmp, { recursive: true, force: true });
  }
});

test('release-verify: perf-trace 및 qa-harness 금지 문자열을 Store PE·일반 릴리스·스테이징에서 차단한다', () => {
  const tmp = fs.mkdtempSync(path.join(os.tmpdir(), 'shookshok-qa-guard-'));
  try {
    const endpoint = 'https://telemetry.ssamuniverse.com/v1/batch';
    const cleanBin = path.join(tmp, 'clean.exe');
    fs.writeFileSync(cleanBin, makeFakePe(endpoint));
    assert.equal(checkReleaseBinary(cleanBin).ok, true);
    assert.equal(checkStorePe(cleanBin).ok, true);
    assert.equal(checkTelemetryBinary(cleanBin).ok, true);

    for (const needle of ['SCREEN_INK_QA_ADDR', 'SCREEN_INK_QA_TOKEN', 'perf: lock']) {
      const dirtyUtf8 = path.join(tmp, `dirty-utf8-${needle.replace(/[^a-z0-9]/gi, '_')}.exe`);
      fs.writeFileSync(dirtyUtf8, makeFakePe(`${endpoint} ${needle}`));
      assert.throws(() => checkStorePe(dirtyUtf8), /Store 격리 위반/);
      assert.throws(() => checkTelemetryBinary(dirtyUtf8), /금지 계측\/QA 문자열/);
      assert.throws(() => checkReleaseBinary(dirtyUtf8), /금지 계측\/QA 문자열/);

      const dirtyUtf16 = path.join(tmp, `dirty-utf16-${needle.replace(/[^a-z0-9]/gi, '_')}.exe`);
      fs.writeFileSync(dirtyUtf16, Buffer.concat([makeFakePe(endpoint), Buffer.from(needle, 'utf16le')]));
      assert.throws(() => checkReleaseBinary(dirtyUtf16), /금지 계측\/QA 문자열/);
    }

    // verifyLocalStage 내 포터블 Shookshok.exe 혼입 차단 확인
    const nsis = path.join(tmp, 'Shookshok_1.0.1_x64-setup.exe');
    const portable = path.join(tmp, 'Shookshok_1.0.1_x64-portable.zip');
    fs.writeFileSync(nsis, makeFakePe('clean-nsis'));
    fs.writeFileSync(portable, makePortableZip('perf: lock leaked'));
    const kp = generateKeyPair('qa-guard');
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
    assert.throws(() => verifyLocalStage({ dir: tmp, tag: 'v1.0.1', pubkeys }), /금지 계측\/QA 문자열/);
  } finally {
    fs.rmSync(tmp, { recursive: true, force: true });
  }
});
