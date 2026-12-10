// .pak(SHOKELM1) 색인·페이로드 읽기 및 Zstd 블록 패키징.
import crypto from 'node:crypto';
import fs from 'node:fs';
import path from 'node:path';
import zlib from 'node:zlib';
import { crc32 } from './crc32.mjs';

export const HEADER_SIZE = 36;
export const FLAG_INDEX_ZSTD = 1 << 0;
export const COMP_STORE = 0;
export const COMP_DEFLATE_RAW = 2;
export const COMP_ZSTD = 3;
export const COMP_ZSTD_BLOCK = 4;
export const ZSTD_BLOCK_SIZE = 64;
export const ZSTD_LEVEL = 19;

export function zstdCompress(buf, level = ZSTD_LEVEL) {
  return zlib.zstdCompressSync(buf, {
    params: { [zlib.constants.ZSTD_c_compressionLevel]: level },
  });
}

export function readPak(pakPath) {
  const buf = fs.readFileSync(pakPath);
  if (buf.subarray(0, 8).toString('ascii') !== 'SHOKELM1') throw new Error(`${pakPath}: magic`);
  const header = Buffer.from(buf.subarray(0, HEADER_SIZE));
  const flags = buf.readUInt16LE(14);
  if ((flags & ~FLAG_INDEX_ZSTD) !== 0) throw new Error(`${pakPath}: unsupported flags ${flags}`);
  const indexOffset = Number(buf.readBigUInt64LE(20));
  const indexLen = buf.readUInt32LE(28);
  const idx = buf.subarray(indexOffset, indexOffset + indexLen);
  if (crc32(idx) !== buf.readUInt32LE(32)) throw new Error(`${pakPath}: index crc`);
  const rawIdx = (flags & FLAG_INDEX_ZSTD) !== 0 ? zlib.zstdDecompressSync(idx) : zlib.inflateRawSync(idx);
  const json = JSON.parse(rawIdx.toString('utf8'));
  return { buf, header, json, blockCache: new Map() };
}

export function readEntryRawBytes(pak, entry) {
  const { buf, blockCache } = pak;
  const slice = buf.subarray(entry.offset, entry.offset + entry.len);
  switch (entry.comp) {
    case COMP_STORE:
      return Buffer.from(slice);
    case COMP_DEFLATE_RAW:
      return zlib.inflateRawSync(slice);
    case COMP_ZSTD:
      return zlib.zstdDecompressSync(slice);
    case COMP_ZSTD_BLOCK: {
      let block = blockCache?.get(entry.offset);
      if (!block) {
        block = zlib.zstdDecompressSync(slice);
        blockCache?.set(entry.offset, block);
      }
      const start = entry.blockOffset || 0;
      const end = start + (entry.rawLen || 0);
      if (!entry.rawLen || end > block.length) {
        throw new Error(`${entry.id}: block slice out of bounds (${start}..${end} / ${block.length})`);
      }
      return Buffer.from(block.subarray(start, end));
    }
    default:
      throw new Error(`${entry.id}: unsupported comp ${entry.comp}`);
  }
}

/**
 * 원본 버퍼가 준비된 항목 목록을 Zstd 솔리드 블록(.pak)으로 패키징한다.
 * @param {string} pakPath
 * @param {Array<{ meta: Record<string, any>, rawBuf: Buffer }>} itemsWithRawBuf
 * @param {Record<string, any> | Map<string, any>} sourcesMap
 * @param {{ blockSize?: number, zstdLevel?: number, minAppVer?: [number, number] }} [opts]
 */
export function writePakFromItems(pakPath, itemsWithRawBuf, sourcesMap, opts = {}) {
  const blockSize = opts.blockSize || ZSTD_BLOCK_SIZE;
  const zstdLevel = opts.zstdLevel || ZSTD_LEVEL;
  const minAppVer = opts.minAppVer || [2, 0];

  const byOrder = (a, b) =>
    String(a.meta.sourceId).localeCompare(String(b.meta.sourceId))
    || String(a.meta.contentHash).localeCompare(String(b.meta.contentHash))
    || String(a.meta.id).localeCompare(String(b.meta.id));

  const webps = itemsWithRawBuf.filter((it) => it.meta.assetKind === 'webp').sort(byOrder);
  const svgs = itemsWithRawBuf.filter((it) => it.meta.assetKind !== 'webp').sort(byOrder);

  let cursor = HEADER_SIZE;
  const payloadChunks = [];
  const outEntries = [];

  for (const it of webps) {
    const raw = it.rawBuf;
    payloadChunks.push(raw);
    const clean = { ...it.meta };
    delete clean.blockOffset;
    delete clean.rawLen;
    outEntries.push({
      ...clean,
      offset: cursor,
      len: raw.length,
      comp: COMP_STORE,
    });
    cursor += raw.length;
  }

  for (let i = 0; i < svgs.length; i += blockSize) {
    const slice = svgs.slice(i, i + blockSize);
    const blockRaw = Buffer.concat(slice.map((it) => it.rawBuf));
    const blockComp = zstdCompress(blockRaw, zstdLevel);
    const blockFileOffset = cursor;
    payloadChunks.push(blockComp);
    cursor += blockComp.length;

    let innerOffset = 0;
    for (const it of slice) {
      const clean = { ...it.meta };
      outEntries.push({
        ...clean,
        offset: blockFileOffset,
        len: blockComp.length,
        comp: COMP_ZSTD_BLOCK,
        blockOffset: innerOffset,
        rawLen: it.rawBuf.length,
      });
      innerOffset += it.rawBuf.length;
    }
  }

  outEntries.sort((a, b) =>
    String(a.contentHash).localeCompare(String(b.contentHash)) || String(a.id).localeCompare(String(b.id)),
  );

  const used = new Set(outEntries.map((e) => e.sourceId));
  const sources = {};
  const entriesIter = sourcesMap instanceof Map ? sourcesMap.entries() : Object.entries(sourcesMap || {});
  for (const [k, v] of entriesIter) {
    if (used.has(k)) sources[k] = v;
  }

  const indexJson = Buffer.from(JSON.stringify({ sources, entries: outEntries }), 'utf8');
  const index = zstdCompress(indexJson, zstdLevel);
  const header = Buffer.alloc(HEADER_SIZE);
  header.write('SHOKELM1', 0, 8, 'ascii');
  header.writeUInt16LE(1, 8);
  header.writeUInt16LE(minAppVer[0], 10);
  header.writeUInt16LE(minAppVer[1], 12);
  header.writeUInt16LE(FLAG_INDEX_ZSTD, 14);
  header.writeUInt32LE(outEntries.length, 16);
  header.writeBigUInt64LE(BigInt(cursor), 20);
  header.writeUInt32LE(index.length, 28);
  header.writeUInt32LE(crc32(index), 32);

  const full = Buffer.concat([header, ...payloadChunks, index]);
  fs.writeFileSync(pakPath, full);
  return {
    file: path.basename(pakPath),
    bytes: full.length,
    count: outEntries.length,
    sha256: crypto.createHash('sha256').update(full).digest('hex'),
    indexEntries: outEntries,
  };
}

/** 남길 항목만, 주어진 순서로 Zstd 블록 재압축해 새 pak을 쓴다. */
export function writePak(pakPath, pak, entries) {
  const items = entries.map((e) => ({
    meta: e,
    rawBuf: readEntryRawBytes(pak, e),
  }));
  return writePakFromItems(pakPath, items, pak.json.sources);
}
