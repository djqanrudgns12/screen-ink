// .pak(SHOKELM1) 색인 읽기·다시 쓰기. 데이터 조각은 바이트 그대로 옮긴다.
import crypto from 'node:crypto';
import fs from 'node:fs';
import path from 'node:path';
import zlib from 'node:zlib';
import { crc32 } from './crc32.mjs';

export const HEADER_SIZE = 36;

export function readPak(pakPath) {
  const buf = fs.readFileSync(pakPath);
  if (buf.subarray(0, 8).toString('ascii') !== 'SHOKELM1') throw new Error(`${pakPath}: magic`);
  const header = Buffer.from(buf.subarray(0, HEADER_SIZE));
  const indexOffset = Number(buf.readBigUInt64LE(20));
  const indexLen = buf.readUInt32LE(28);
  const idx = buf.subarray(indexOffset, indexOffset + indexLen);
  if (crc32(idx) !== buf.readUInt32LE(32)) throw new Error(`${pakPath}: index crc`);
  const json = JSON.parse(zlib.inflateRawSync(idx).toString('utf8'));
  return { buf, header, json };
}

/** 남길 항목만, 주어진 순서로 데이터 조각을 다시 배치해 새 pak을 쓴다. */
export function writePak(pakPath, { buf, header, json }, entries) {
  let cursor = HEADER_SIZE;
  const chunks = [];
  const outEntries = [];
  for (const e of entries) {
    const chunk = buf.subarray(e.offset, e.offset + e.len);
    chunks.push(chunk);
    outEntries.push({ ...e, offset: cursor });
    cursor += chunk.length;
  }
  const used = new Set(outEntries.map((e) => e.sourceId));
  const sources = {};
  for (const [k, v] of Object.entries(json.sources)) if (used.has(k)) sources[k] = v;
  const index = zlib.deflateRawSync(Buffer.from(JSON.stringify({ sources, entries: outEntries }), 'utf8'), { level: 9 });
  const h = Buffer.from(header);
  h.writeUInt32LE(outEntries.length, 16);
  h.writeBigUInt64LE(BigInt(cursor), 20);
  h.writeUInt32LE(index.length, 28);
  h.writeUInt32LE(crc32(index), 32);
  const full = Buffer.concat([h, ...chunks, index]);
  fs.writeFileSync(pakPath, full);
  return {
    file: path.basename(pakPath),
    bytes: full.length,
    count: outEntries.length,
    sha256: crypto.createHash('sha256').update(full).digest('hex'),
  };
}
