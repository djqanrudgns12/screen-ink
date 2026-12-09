// 5개 분할 요소 팩(.pak) + 매니페스트 + 2배경 검수 시트 생성기.
// 사용: node scripts/elements/build-pak.mjs
import crypto from 'node:crypto';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import zlib from 'node:zlib';
import {
  collect3dIcons,
  collectCoolshapes,
  collectDicebearCharacters,
  collectFluentEmoji,
  collectGitHubIllustrations,
  collectIconifyPack,
  collectSignaturePack,
  buildGameIconsAuthorMap,
  loadEmojibaseMaps,
  CACHE_DIR,
} from './build-pak-collectors.mjs';
import { validateSourcesLock } from './audit-sources.mjs';
import { applyLabel, loadLabels } from './labels.mjs';
import {
  buildKoreanTranslator,
  checkTrademark,
  isClassroomSafe,
  sanitizeAndProcessSvg,
} from './build-pak-gates.mjs';

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '../..');
const LOCK_PATH = path.join(ROOT, 'scripts/elements/sources.lock.json');
const KO_EN_PATH = path.join(ROOT, 'scripts/elements/ko-en-dict.json');
const OUT_DIR = path.join(ROOT, 'apps/screen-ink/src-tauri/resources/elements');
const REVIEW_HTML_PATH = process.env.ELEMENTS_REVIEW_HTML || path.join(os.tmpdir(), 'shookshok-elements-review/sheet.html');
const MAX_TOTAL_BYTES = 40 * 1024 * 1024;
const PAK_NAMES = ['emoji-3d.pak', 'emoji-vec.pak', 'graphics.pak', 'illust.pak', 'icons.pak'];

const CRC32_TABLE = (() => {
  const t = new Uint32Array(256);
  for (let i = 0; i < 256; i++) {
    let c = i;
    for (let j = 0; j < 8; j++) c = c & 1 ? 0xedb88320 ^ (c >>> 1) : c >>> 1;
    t[i] = c >>> 0;
  }
  return t;
})();

export function crc32(buf) {
  let c = 0xffffffff;
  for (let i = 0; i < buf.length; i++) {
    c = CRC32_TABLE[(c ^ buf[i]) & 0xff] ^ (c >>> 8);
  }
  return (c ^ 0xffffffff) >>> 0;
}

function guessCategoryFromTokens(words) {
  const s = ` ${words} `;
  if (/\b(arrow|chevron|caret|direction|pointer|triangle)\b/.test(s)) return 'arrows';
  if (/\b(book|school|study|pen|pencil|note|teacher|student|chalkboard|exam|graduation)\b/.test(s)) return 'education';
  if (/\b(science|atom|dna|microscope|flask|beaker|bio|molecule|magnet|rocket|planet)\b/.test(s)) return 'science';
  if (/\b(chart|graph|analytics|table|pie|trend|stat|bar)\b/.test(s)) return 'charts';
  if (/\b(sun|moon|cloud|rain|snow|weather|wind|lightning|storm|rainbow|tree|flower|leaf|animal|cat|dog|bird|fish)\b/.test(s)) return 'nature';
  if (/\b(user|person|people|face|smile|happy|hand|clap|heart|avatar)\b/.test(s)) return 'people';
  if (/\b(check|cross|warning|alert|question|info|star|crown|trophy|badge|award|flag)\b/.test(s)) return 'marks';
  return 'general';
}

function writePakFile(pakPath, entriesWithPayload, sourceMap) {
  // 결정론적 정렬: contentHash 오름차순, 동률 시 id 오름차순
  const sorted = [...entriesWithPayload].sort((a, b) =>
    a.contentHash.localeCompare(b.contentHash) || a.id.localeCompare(b.id),
  );
  const HEADER_SIZE = 36;
  let cursor = HEADER_SIZE;
  const payloadChunks = [];
  const indexEntries = [];

  for (const item of sorted) {
    const raw = item.buf;
    const comp = item.assetKind === 'webp' ? 0 : 2;
    const stored = comp === 2 ? zlib.deflateRawSync(raw, { level: 9 }) : raw;
    payloadChunks.push(stored);
    indexEntries.push({
      id: item.id,
      offset: cursor,
      len: stored.length,
      comp,
      assetKind: item.assetKind,
      w: item.w,
      h: item.h,
      recolorable: item.recolorable,
      classroomSafe: item.classroomSafe,
      quality: item.quality,
      category: item.category,
      style: item.style,
      conceptId: item.conceptId || null,
      ko: item.koName,
      en: item.enName,
      tags: item.tags,
      ...(item.aliases?.length ? { aliases: item.aliases } : {}),
      sourceId: item.sourceId,
      ...(item.authorOverride ? { author: item.authorOverride } : {}),
      ...(item.spdxOverride ? { spdx: item.spdxOverride } : {}),
      contentHash: item.contentHash,
    });
    cursor += stored.length;
  }

  const usedSourceIds = new Set(indexEntries.map((e) => e.sourceId));
  const packedSources = {};
  for (const sid of usedSourceIds) {
    if (sourceMap.has(sid)) packedSources[sid] = sourceMap.get(sid);
  }

  const indexJson = Buffer.from(JSON.stringify({ sources: packedSources, entries: indexEntries }), 'utf8');
  const compressedIndex = zlib.deflateRawSync(indexJson, { level: 9 });
  const indexOffset = cursor;
  const indexLen = compressedIndex.length;
  const indexCrc = crc32(compressedIndex);

  const header = Buffer.alloc(HEADER_SIZE);
  header.write('SHOKELM1', 0, 8, 'ascii');
  header.writeUInt16LE(1, 8); // format_ver
  header.writeUInt16LE(1, 10); // min_app_ver_major
  header.writeUInt16LE(9, 12); // min_app_ver_minor
  header.writeUInt16LE(0, 14); // flags
  header.writeUInt32LE(indexEntries.length, 16);
  header.writeBigUInt64LE(BigInt(indexOffset), 20);
  header.writeUInt32LE(indexLen, 28);
  header.writeUInt32LE(indexCrc, 32);

  const fullBuf = Buffer.concat([header, ...payloadChunks, compressedIndex]);
  fs.writeFileSync(pakPath, fullBuf);
  return {
    file: path.basename(pakPath),
    bytes: fullBuf.length,
    count: indexEntries.length,
    sha256: crypto.createHash('sha256').update(fullBuf).digest('hex'),
    indexEntries,
  };
}

function writeReviewSheet(pakBuckets) {
  fs.mkdirSync(path.dirname(REVIEW_HTML_PATH), { recursive: true });
  const sections = [];
  for (const pakName of PAK_NAMES) {
    const list = (pakBuckets.get(pakName) || []).slice(0, 45);
    const cards = list.map((it) => {
      const mime = it.assetKind === 'webp' ? 'image/webp' : 'image/svg+xml';
      const dataUrl = `data:${mime};base64,${it.buf.toString('base64')}`;
      return `<div class="card">
        <div class="pair">
          <div class="bg light"><img src="${dataUrl}" alt="${it.enName}"/></div>
          <div class="bg dark"><img src="${dataUrl}" alt="${it.enName}"/></div>
        </div>
        <div class="meta"><b>${it.koName || it.enName}</b><span>${it.sourceId} (${it.recolorable ? 'recolor' : it.assetKind})</span></div>
      </div>`;
    }).join('\n');
    sections.push(`<section><h2>${pakName} (${(pakBuckets.get(pakName) || []).length} items · sample ${list.length})</h2><div class="grid">${cards}</div></section>`);
  }
  const html = `<!doctype html><html lang="ko"><head><meta charset="utf-8"><title>ShookShok Elements 2-Background Review</title>
<style>
  body { font-family: system-ui, sans-serif; margin: 24px; background: #f1f5f9; color: #0f172a; }
  h2 { margin: 28px 0 12px; }
  .grid { display: grid; grid-template-columns: repeat(auto-fill, minmax(170px, 1fr)); gap: 10px; }
  .card { background: #fff; border: 1px solid #cbd5e1; border-radius: 8px; padding: 8px; font-size: 11px; }
  .pair { display: flex; gap: 6px; margin-bottom: 6px; }
  .bg { flex: 1; height: 64px; display: flex; align-items: center; justify-content: center; border-radius: 6px; overflow: hidden; }
  .bg.light { background: #f8fafc; border: 1px solid #e2e8f0; color: #0f172a; }
  .bg.dark { background: #0f172a; border: 1px solid #334155; color: #f8fafc; }
  .bg img { max-width: 54px; max-height: 54px; object-fit: contain; }
  .meta b { display: block; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .meta span { color: #64748b; font-size: 10px; }
</style></head><body><h1>ShookShok Elements Library Quality Sheet</h1>${sections.join('\n')}</body></html>`;
  fs.writeFileSync(REVIEW_HTML_PATH, html, 'utf8');
}

async function main() {
  const lock = JSON.parse(fs.readFileSync(LOCK_PATH, 'utf8'));
  const lockErrors = validateSourcesLock(lock);
  if (lockErrors.length) {
    throw new Error(`sources.lock 검증 실패:\n${lockErrors.join('\n')}`);
  }
  const koEnDict = JSON.parse(fs.readFileSync(KO_EN_PATH, 'utf8'));
  const dictVer = (id) => (lock.searchDictionaries || []).find((d) => d.id === id)?.npmVersion;
  const approvedVer = (id) => (lock.approved || []).find((s) => s.id === id)?.npmVersion;
  const emojibase = loadEmojibaseMaps(dictVer('emojibase-data'));
  const translateTokens = buildKoreanTranslator(koEnDict, emojibase.koList, emojibase.enList);
  const gameAuthors = buildGameIconsAuthorMap();
  const allowedSpdx = new Set(lock.allowedSpdx || []);
  const forbiddenSpdx = new Set(lock.forbiddenSpdx || []);
  const collectLockedIconify = (cfg) => collectIconifyPack({ ...cfg, npmVersion: approvedVer(cfg.id) });

  const sourceMap = new Map();
  for (const s of lock.approved) {
    sourceMap.set(s.id, {
      id: s.id,
      name: s.name,
      spdx: s.spdx,
      tier: s.tier,
      requiresUserAttribution: Boolean(s.requiresUserAttribution),
      author: s.author,
      sourceUrl: s.sourceUrl,
      modifiedNote: s.modifiedNote,
    });
  }

  const tmpDir = path.join(CACHE_DIR, '_tmp_gates');
  fs.mkdirSync(tmpDir, { recursive: true });

  console.log('1) Collecting candidates across verified sources...');
  const candidates = [
    ...collectFluentEmoji(emojibase),
    ...collectSignaturePack(),
    ...collect3dIcons(),
    ...(await collectCoolshapes(approvedVer('coolshapes'))),
    ...collectDicebearCharacters({
      'dicebear-open-peeps': approvedVer('dicebear-open-peeps'),
      'dicebear-permissive': approvedVer('dicebear-permissive'),
      'dicebear-ccby': approvedVer('dicebear-ccby'),
    }),
    ...collectGitHubIllustrations(),
    // Iconify emoji + graphics + illust + monochrome icons
    ...collectLockedIconify({ id: 'noto-emoji', npmPackage: '@iconify-json/noto', pak: 'emoji-vec.pak', recolorable: false, category: 'emoji', style: 'noto', filterName: (n) => !/^flag-|^regional-indicator/.test(n), limit: 1400 }),
    ...collectLockedIconify({ id: 'fluent-color', npmPackage: '@iconify-json/fluent-color', pak: 'graphics.pak', recolorable: false, category: 'graphics', style: 'fluent-color', filterName: (n) => /-(24|32|48)$/.test(n) || !/-\d+$/.test(n) }),
    ...collectLockedIconify({ id: 'flat-color-icons', npmPackage: '@iconify-json/flat-color-icons', pak: 'graphics.pak', recolorable: false, category: 'graphics', style: 'flat-color' }),
    ...collectLockedIconify({ id: 'icon-park', npmPackage: '@iconify-json/icon-park', pak: 'graphics.pak', recolorable: false, category: 'graphics', style: 'icon-park' }),
    ...collectLockedIconify({ id: 'meteocons', npmPackage: '@iconify-json/meteocons', pak: 'graphics.pak', recolorable: false, category: 'nature', style: 'weather', filterName: (n) => !n.endsWith('-fill') || !n.includes('-dust') }),
    ...collectLockedIconify({ id: 'circle-flags', npmPackage: '@iconify-json/circle-flags', pak: 'graphics.pak', recolorable: false, category: 'flags', style: 'flag', filterName: (n) => /^[a-z]{2}$/.test(n) }),
    ...collectLockedIconify({ id: 'lets-icons', npmPackage: '@iconify-json/lets-icons', pak: 'graphics.pak', recolorable: false, category: 'graphics', style: 'duotone', filterName: (n) => n.includes('duotone') || n.includes('fill') }),
    ...collectLockedIconify({ id: 'healthicons', npmPackage: '@iconify-json/healthicons', pak: 'illust.pak', recolorable: true, category: 'medical', style: 'outline', filterName: (n) => n.endsWith('-outline') && !n.includes('-24px') }),
    ...collectLockedIconify({ id: 'maki', npmPackage: '@iconify-json/maki', pak: 'illust.pak', recolorable: true, category: 'maps', style: 'map' }),
    ...collectLockedIconify({ id: 'temaki', npmPackage: '@iconify-json/temaki', pak: 'illust.pak', recolorable: true, category: 'maps', style: 'map' }),
    ...collectLockedIconify({ id: 'font-gis', npmPackage: '@iconify-json/gis', pak: 'illust.pak', recolorable: true, category: 'maps', style: 'map' }),
    ...collectLockedIconify({ id: 'game-icons', npmPackage: '@iconify-json/game-icons', pak: 'illust.pak', recolorable: true, category: 'education', style: 'crest', authorFor: (n) => gameAuthors.get(n) || 'Game Icons Contributors', limit: 900 }),
    ...collectLockedIconify({ id: 'mingcute', npmPackage: '@iconify-json/mingcute', pak: 'icons.pak', recolorable: true, category: 'icons', style: 'line', filterName: (n) => n.endsWith('-line') || n.endsWith('-fill') }),
    ...collectLockedIconify({ id: 'phosphor', npmPackage: '@iconify-json/ph', pak: 'icons.pak', recolorable: true, category: 'icons', style: 'duotone', filterName: (n) => n.endsWith('-duotone') || n.endsWith('-fill') || !/-(bold|thin|light|duotone|fill)$/.test(n) }),
    ...collectLockedIconify({ id: 'tabler', npmPackage: '@iconify-json/tabler', pak: 'icons.pak', recolorable: true, category: 'icons', style: 'outline', filterName: (n) => !n.startsWith('brand-') && !n.endsWith('-filled') }),
    ...collectLockedIconify({ id: 'lucide', npmPackage: '@iconify-json/lucide', pak: 'icons.pak', recolorable: true, category: 'icons', style: 'outline' }),
    ...collectLockedIconify({ id: 'lucide-lab', npmPackage: '@iconify-json/lucide-lab', pak: 'icons.pak', recolorable: true, category: 'icons', style: 'outline' }),
    ...collectLockedIconify({ id: 'solar', npmPackage: '@iconify-json/solar', pak: 'icons.pak', recolorable: true, category: 'icons', style: 'bold-duotone', filterName: (n) => n.endsWith('-bold-duotone') || n.endsWith('-linear') }),
  ];

  console.log(`2) Running Gate 1~4 on ${candidates.length} candidates...`);
  const stats = { accepted: 0, droppedLicense: 0, droppedTrademark: 0, droppedUnsafe: 0, droppedSanitize: 0, droppedDedup: 0, droppedQuality: 0 };
  const byContentHash = new Map();
  const tierRank = { '1A': 3, '1B': 2, '2': 1 };
  const PRE_OPTIMIZED_SOURCES = new Set([
    'fluent-emoji-color', 'fluent-emoji-flat', 'noto-emoji', 'fluent-color',
    'flat-color-icons', 'icon-park', 'meteocons', 'circle-flags', 'lets-icons',
    'healthicons', 'maki', 'temaki', 'font-gis', 'game-icons',
    'mingcute', 'phosphor', 'tabler', 'lucide', 'lucide-lab', 'solar',
  ]);
  const RASTERIZE_COMPLEX_SOURCES = new Set([
    'coolshapes', 'illlustrations', 'flowbite-illustrations', 'kits-library', 'pastelki',
    'bioicons-cc0', 'bioicons-mit', 'bioicons-bsd', 'bioicons-ccby', 'fluent-emoji-color',
  ]);

  for (let ci = 0; ci < candidates.length; ci++) {
    const c = candidates[ci];
    if (ci > 0 && ci % 2500 === 0) {
      console.log(`  ... processed ${ci}/${candidates.length} candidates (${c.sourceId})`);
    }
    const src = sourceMap.get(c.sourceId);
    const effSpdx = c.spdxOverride || src?.spdx || '';
    if (
      !src ||
      !allowedSpdx.has(effSpdx) ||
      forbiddenSpdx.has(effSpdx) ||
      /(?:^|-)(?:SA|NC|ND|GPL|AGPL|LGPL)(?:-|$)/i.test(effSpdx)
    ) {
      stats.droppedLicense++;
      continue;
    }
    const auditText = `${c.id} ${c.enName} ${(c.tags || []).join(' ')} ${c.authorOverride || ''}`;
    if (!checkTrademark(auditText, c.sourceId)) {
      stats.droppedTrademark++;
      continue;
    }
    const safe = isClassroomSafe(auditText, c.sourceId);
    if (!safe && (c.sourceId === 'game-icons' || c.sourceId === 'kits-library' || c.sourceId.startsWith('bioicons'))) {
      stats.droppedUnsafe++;
      continue;
    }

    let processed;
    if (c.assetKind === 'webp') {
      processed = {
        ok: true,
        assetKind: 'webp',
        buf: c.buf,
        w: c.w || 192,
        h: c.h || 192,
        recolorable: false,
        contentHash: crypto.createHash('sha256').update(c.buf).digest('hex'),
      };
    } else {
      processed = sanitizeAndProcessSvg(c.rawSvg, {
        wantRecolorable: c.recolorable,
        rasterizeComplex: RASTERIZE_COMPLEX_SOURCES.has(c.sourceId),
        rasterizeThresholdBytes: c.sourceId.startsWith('bioicons')
          ? 10_240
          : c.sourceId === 'fluent-emoji-color'
            ? 48_000
            : 24_576,
        forceSvgoThresholdBytes: c.sourceId.startsWith('bioicons') ? 6_144 : 32_768,
        allowOpaqueBg: Boolean(c.allowOpaqueBg),
        skipSvgo: PRE_OPTIMIZED_SOURCES.has(c.sourceId) || c.sourceId.startsWith('bioicons'),
        runPixelCheck: Boolean(c.runPixelCheck),
        tmpDir,
      });
    }
    if (!processed.ok) {
      stats.droppedSanitize++;
      continue;
    }

    // 한국어 토큰 보강
    const koHits = translateTokens(c.enName, c.tags || []);
    const koName = (c.koName && c.koName.trim()) || koHits.slice(0, 2).join(' ') || c.enName;
    const category = c.category === 'graphics' || c.category === 'icons'
      ? guessCategoryFromTokens(`${c.enName} ${(c.tags || []).join(' ')}`)
      : c.category;

    const tagSet = new Set(
      [...(c.tags || []), ...koHits]
        .map((t) => String(t).trim().toLowerCase())
        .filter((t) => t.length >= 1 && t.length <= 32),
    );
    const quality = Math.min(100, 62 + (tierRank[src.tier] || 1) * 5 + (koHits.length || c.koName ? 12 : 0) + (tagSet.size >= 3 ? 6 : 0) + (processed.buf.length > 90 ? 5 : -10));
    if (quality < 60) {
      stats.droppedQuality++;
      continue;
    }

    const finalItem = {
      id: c.id,
      pak: c.pak,
      sourceId: c.sourceId,
      tierRank: tierRank[src.tier] || 1,
      assetKind: processed.assetKind,
      buf: processed.buf,
      w: processed.w,
      h: processed.h,
      recolorable: processed.recolorable,
      classroomSafe: safe,
      quality,
      category,
      style: c.style,
      conceptId: c.conceptId || null,
      koName,
      enName: c.enName,
      tags: [...tagSet].slice(0, 12),
      authorOverride: c.authorOverride,
      spdxOverride: c.spdxOverride,
      contentHash: processed.contentHash,
    };

    const prev = byContentHash.get(finalItem.contentHash);
    if (prev) {
      stats.droppedDedup++;
      if (finalItem.tierRank > prev.tierRank || (finalItem.tierRank === prev.tierRank && finalItem.quality > prev.quality)) {
        byContentHash.set(finalItem.contentHash, finalItem);
      }
    } else {
      byContentHash.set(finalItem.contentHash, finalItem);
    }
  }
  fs.rmSync(tmpDir, { recursive: true, force: true });

  const pakBuckets = new Map(PAK_NAMES.map((p) => [p, []]));
  for (const it of byContentHash.values()) {
    stats.accepted++;
    pakBuckets.get(it.pak)?.push(it);
  }

  fs.mkdirSync(OUT_DIR, { recursive: true });
  const manifestPaks = [];
  let totalBytes = 0;
  let totalCount = 0;

  // 사람이 단 라벨(labels/*.jsonl)이 자동 번역 이름보다 앞선다. 글자뿐·알 수 없는 항목은 뺀다.
  const labels = loadLabels();
  for (const pakName of PAK_NAMES) {
    const labeled = [];
    for (const it of pakBuckets.get(pakName) || []) {
      const { entry } = applyLabel(labels, pakName, { ...it, ko: it.koName, en: it.enName });
      if (!entry) continue;
      labeled.push({ ...it, koName: entry.ko, enName: entry.en, tags: entry.tags, aliases: entry.aliases ?? [], classroomSafe: entry.classroomSafe });
    }
    pakBuckets.set(pakName, labeled);
  }

  for (const pakName of PAK_NAMES) {
    const items = pakBuckets.get(pakName) || [];
    const res = writePakFile(path.join(OUT_DIR, pakName), items, sourceMap);
    totalBytes += res.bytes;
    totalCount += res.count;
    manifestPaks.push({
      file: res.file,
      sha256: res.sha256,
      bytes: res.bytes,
      count: res.count,
      formatVer: 1,
      minAppVer: '1.9.0',
    });
    console.log(`  - ${res.file}: ${res.count} items, ${(res.bytes / (1024 * 1024)).toFixed(2)} MiB`);
  }

  if (totalBytes > MAX_TOTAL_BYTES) {
    throw new Error(`전체 요소 .pak 용량 예산 초과: ${(totalBytes / (1024 * 1024)).toFixed(2)} MiB > 40.00 MiB`);
  }

  const manifest = {
    schema: 'screen-ink.elements.manifest',
    formatVer: 1,
    minAppVer: '1.9.0',
    totalBytes,
    totalCount,
    paks: manifestPaks,
  };
  fs.writeFileSync(path.join(OUT_DIR, 'elements-manifest.json'), JSON.stringify(manifest, null, 2) + '\n');
  writeReviewSheet(pakBuckets);

  console.log(`DONE build-pak: total=${totalCount} items, ${(totalBytes / (1024 * 1024)).toFixed(2)} MiB <= 40.00 MiB`);
  console.log('Gate stats:', JSON.stringify(stats));
}

if (process.argv[1] && fileURLToPath(import.meta.url) === path.resolve(process.argv[1])) {
  await main();
}
