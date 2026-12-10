// 분할 .pak 요소 에셋(매니페스트 · SHOKELM1 헤더 · 인덱스 CRC32 · SHA-256 · 40 MiB 예산 · 제3자 고지) 무결성 검사.
import crypto from 'node:crypto';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import zlib from 'node:zlib';

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const ELEMENTS_DIR = path.join(ROOT, 'apps/screen-ink/src-tauri/resources/elements');
const MANIFEST_PATH = path.join(ELEMENTS_DIR, 'elements-manifest.json');
const NOTICES_PATH = path.join(ELEMENTS_DIR, 'THIRD-PARTY-NOTICES.txt');
const MAX_TOTAL_BYTES = 40 * 1024 * 1024;
const EXPECTED_PAKS = ['emoji-3d.pak', 'emoji-vec.pak', 'graphics.pak', 'illust.pak', 'icons.pak'];

const CRC32_TABLE = (() => {
  const t = new Uint32Array(256);
  for (let i = 0; i < 256; i++) {
    let c = i;
    for (let j = 0; j < 8; j++) c = c & 1 ? 0xedb88320 ^ (c >>> 1) : c >>> 1;
    t[i] = c >>> 0;
  }
  return t;
})();

function crc32(buf) {
  let c = 0xffffffff;
  for (let i = 0; i < buf.length; i++) {
    c = CRC32_TABLE[(c ^ buf[i]) & 0xff] ^ (c >>> 8);
  }
  return (c ^ 0xffffffff) >>> 0;
}

function fail(msg) {
  console.error(`elements-assets FAIL: ${msg}`);
  process.exit(1);
}

if (!fs.existsSync(MANIFEST_PATH)) fail(`missing manifest: ${MANIFEST_PATH}`);
const manifest = JSON.parse(fs.readFileSync(MANIFEST_PATH, 'utf8'));
if (manifest.schema !== 'screen-ink.elements.manifest') fail(`bad manifest schema: ${manifest.schema}`);
if (manifest.formatVer !== 1) fail(`unsupported formatVer: ${manifest.formatVer}`);
if (!Array.isArray(manifest.paks) || manifest.paks.length !== EXPECTED_PAKS.length) {
  fail(`expected ${EXPECTED_PAKS.length} paks in manifest, got ${manifest.paks?.length}`);
}

let actualTotal = 0;
let actualCount = 0;

for (const pakName of EXPECTED_PAKS) {
  const meta = manifest.paks.find((p) => p.file === pakName);
  if (!meta) fail(`manifest missing entry for ${pakName}`);
  const pakPath = path.join(ELEMENTS_DIR, pakName);
  if (!fs.existsSync(pakPath)) fail(`missing pak file: ${pakPath}`);
  const buf = fs.readFileSync(pakPath);
  if (buf.length < 36) fail(`${pakName} too small (${buf.length} bytes)`);
  if (buf.length !== meta.bytes) fail(`${pakName} size mismatch: actual=${buf.length} manifest=${meta.bytes}`);

  const sha = crypto.createHash('sha256').update(buf).digest('hex');
  if (sha !== meta.sha256) fail(`${pakName} sha256 mismatch`);

  const magic = buf.subarray(0, 8).toString('ascii');
  if (magic !== 'SHOKELM1') fail(`${pakName} bad magic: ${magic}`);
  const ver = buf.readUInt16LE(8);
  if (ver !== 1) fail(`${pakName} bad header ver: ${ver}`);
  const flags = buf.readUInt16LE(14);
  if ((flags & ~1) !== 0) fail(`${pakName} unsupported header flags: 0x${flags.toString(16)}`);

  const entryCount = buf.readUInt32LE(16);
  const indexOffset = Number(buf.readBigUInt64LE(20));
  const indexLen = buf.readUInt32LE(28);
  const indexCrc = buf.readUInt32LE(32);

  if (indexOffset < 36 || indexOffset + indexLen > buf.length) {
    fail(`${pakName} invalid index bounds: offset=${indexOffset} len=${indexLen} size=${buf.length}`);
  }
  const indexSlice = buf.subarray(indexOffset, indexOffset + indexLen);
  if (crc32(indexSlice) !== indexCrc) fail(`${pakName} index CRC32 mismatch`);

  const rawIdx = (flags & 1) !== 0 ? zlib.zstdDecompressSync(indexSlice) : zlib.inflateRawSync(indexSlice);
  const indexObj = JSON.parse(rawIdx.toString('utf8'));
  if (!Array.isArray(indexObj.entries) || indexObj.entries.length !== entryCount) {
    fail(`${pakName} header/index entry count mismatch`);
  }
  if (entryCount !== meta.count) fail(`${pakName} manifest count mismatch`);
  if (entryCount === 0) fail(`${pakName} contains 0 entries`);

  for (const ent of indexObj.entries) {
    if (![0, 2, 3, 4].includes(ent.comp)) fail(`${pakName} unsupported entry comp=${ent.comp} (${ent.id})`);
    if (ent.offset < 36 || ent.offset + ent.len > indexOffset) {
      fail(`${pakName} corrupted entry offset/len (${ent.id})`);
    }
    if (ent.comp === 4 && (!Number.isInteger(ent.rawLen) || ent.rawLen <= 0 || !Number.isInteger(ent.blockOffset) || ent.blockOffset < 0)) {
      fail(`${pakName} invalid block slice (${ent.id})`);
    }
  }

  const sampleIndices = [...new Set([0, Math.floor(entryCount / 2), entryCount - 1])];
  for (const si of sampleIndices) {
    const ent = indexObj.entries[si];
    const chunk = buf.subarray(ent.offset, ent.offset + ent.len);
    let payload;
    if (ent.comp === 0) payload = chunk;
    else if (ent.comp === 2) payload = zlib.inflateRawSync(chunk);
    else if (ent.comp === 3) payload = zlib.zstdDecompressSync(chunk);
    else {
      const blk = zlib.zstdDecompressSync(chunk);
      if (ent.blockOffset + ent.rawLen > blk.length) fail(`${pakName} sample slice out of bounds (${ent.id})`);
      payload = blk.subarray(ent.blockOffset, ent.blockOffset + ent.rawLen);
    }
    if (!payload || payload.length === 0) fail(`${pakName} empty decoded payload (${ent.id})`);
    if (ent.assetKind === 'svg' && !payload.toString('utf8').includes('<svg')) {
      fail(`${pakName} decoded svg missing <svg (${ent.id})`);
    }
    if (ent.assetKind === 'webp' && payload.subarray(0, 4).toString('ascii') !== 'RIFF') {
      fail(`${pakName} decoded webp missing RIFF (${ent.id})`);
    }
  }

  actualTotal += buf.length;
  actualCount += entryCount;
}

if (actualTotal !== manifest.totalBytes || actualCount !== manifest.totalCount) {
  fail(`manifest totals mismatch: actual=(${actualCount}, ${actualTotal}) manifest=(${manifest.totalCount}, ${manifest.totalBytes})`);
}
if (actualTotal > MAX_TOTAL_BYTES) {
  fail(`total .pak size ${(actualTotal / (1024 * 1024)).toFixed(2)} MiB exceeds 40.00 MiB budget`);
}

if (!fs.existsSync(NOTICES_PATH)) fail(`missing notices file: ${NOTICES_PATH}`);
const notices = fs.readFileSync(NOTICES_PATH, 'utf8');
for (const marker of ['MIT LICENSE', 'ISC LICENSE', 'BSD-3-CLAUSE LICENSE', 'APACHE LICENSE, VERSION 2.0']) {
  if (!notices.includes(marker)) fail(`notices missing full license section: ${marker}`);
}

console.log(`elements-assets OK: 5 paks, ${actualCount} items, ${(actualTotal / (1024 * 1024)).toFixed(2)} MiB <= 40.00 MiB, notices=${Buffer.byteLength(notices)}B`);
