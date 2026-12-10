// Phase B 중복 0% 코어 팩 멱등 편입 스크립트 (기존 37,051개 무손실 유지 + 2-배경 PNG 시트 출력).
// 사용:
//   node scripts/elements/pack-phase-b.mjs --export-missing-labels /tmp/phase-b-missing.jsonl
//   node scripts/elements/pack-phase-b.mjs
import { execFileSync } from 'node:child_process';
import crypto from 'node:crypto';
import fs from 'node:fs';
import { createRequire } from 'node:module';
import os from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { validateSourcesLock } from './audit-sources.mjs';
import { checkTrademark, checkPixelRgba, isClassroomSafe, sanitizeAndProcessSvg } from './build-pak-gates.mjs';
import { collectHanddrawnPack } from './generate-handdrawn-pack.mjs';
import { labelKey } from './label-key.mjs';
import { applyLabel, loadLabels } from './labels.mjs';
import { readEntryRawBytes, readPak, writePakFromItems } from './pak-io.mjs';
import {
  collect256Icons,
  collectCleanIconDeltas,
  collectGlyphsPoly,
  collectGravityIllustrations,
  collectHumaaans,
  collectIconitoFood,
  collectMarketeq,
  collectMatitaIcons,
  collectOpenDoodles,
  collectOpenPeepsFull,
  collectPajamasIllustrations,
  collectPepiconsPrint,
  collectPixelIcons,
  collectWithiconsCurated,
  TOOLS_DIR,
} from './phase-b-collectors.mjs';

const require = createRequire(path.join(TOOLS_DIR, 'package.json'));
const { Resvg } = require('@resvg/resvg-js');
const sharp = require('sharp');

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '../..');
const LOCK_PATH = path.join(ROOT, 'scripts/elements/sources.lock.json');
const OUT_DIR = path.join(ROOT, 'apps/screen-ink/src-tauri/resources/elements');
const MANIFEST_PATH = path.join(OUT_DIR, 'elements-manifest.json');
const REVIEW_DIR = process.env.ELEMENTS_REVIEW_DIR || path.join(os.tmpdir(), 'shookshok-elements-review');
const MAX_TOTAL_BYTES = 40 * 1024 * 1024;
const WARN_TOTAL_BYTES = 38 * 1024 * 1024;
const PAK_NAMES = ['emoji-3d.pak', 'emoji-vec.pak', 'graphics.pak', 'illust.pak', 'icons.pak'];

export const PHASE_B_SOURCE_IDS = new Set([
  'open-peeps-full',
  'open-doodles',
  'humaaans',
  'gravity-illustrations',
  'pajamas-illustrations',
  'matita-icons',
  'shookshok-handdrawn',
  'iconito-food',
  'glyphs-poly',
  'marketeq',
  'pepicons-print',
  'withicons-clay',
  'withicons-soft3d',
  'withicons-pastel',
  'withicons-coquette',
  'withicons-kawaii',
  'withicons-christmas',
  'withicons-halloween',
  'withicons-valentine',
  'withicons-lunar',
  'pixelarticons',
  'dinkie-icons',
  '256icons',
  'iconoir-delta',
  'mynaui-delta',
  'hugeicons-delta',
]);

function rasterizeSvgToWebp(rawSvg, targetPx, tmpDir, quality = 82) {
  const rendered = new Resvg(rawSvg, {
    fitTo: { mode: 'width', value: targetPx },
    background: 'rgba(0,0,0,0)',
    font: { loadSystemFonts: false },
  }).render();
  const gate = checkPixelRgba(rendered.pixels, rendered.width, rendered.height, false);
  if (!gate.ok) return { ok: false, reason: `raster-gate:${gate.reason}` };
  const idHash = crypto.createHash('sha1').update(rawSvg).digest('hex').slice(0, 12);
  const pngPath = path.join(tmpDir, `${idHash}-${targetPx}.png`);
  const webpPath = path.join(tmpDir, `${idHash}-${targetPx}.webp`);
  fs.writeFileSync(pngPath, rendered.asPng());
  execFileSync('cwebp', ['-quiet', '-q', String(quality), '-alpha_q', '90', '-m', '6', pngPath, '-o', webpPath]);
  const buf = fs.readFileSync(webpPath);
  fs.rmSync(pngPath, { force: true });
  fs.rmSync(webpPath, { force: true });
  return {
    ok: true,
    assetKind: 'webp',
    buf,
    w: rendered.width,
    h: rendered.height,
    recolorable: false,
    contentHash: crypto.createHash('sha256').update(buf).digest('hex'),
  };
}

function parseArgs(argv) {
  let exportMissing = null;
  for (let i = 0; i < argv.length; i++) {
    if (argv[i] === '--export-missing-labels' && argv[i + 1]) {
      exportMissing = path.resolve(argv[++i]);
    }
  }
  return { exportMissing };
}

function processCandidate(c, pakName, labels, lockMap, tmpDir, existingIds, existingHashes, missingOut, sourceStats) {
  const st = sourceStats.get(c.sourceId) || { total: 0, trademark: 0, sanitizeFail: 0, dedup: 0, excluded: 0, missing: 0, added: 0 };
  st.total++;
  sourceStats.set(c.sourceId, st);

  if (!lockMap.has(c.sourceId)) {
    throw new Error(`sources.lock.json에 미등록된 sourceId: ${c.sourceId}`);
  }
  const auditText = `${c.id} ${c.enName} ${(c.tags || []).join(' ')}`;
  if (!checkTrademark(auditText, c.sourceId)) {
    st.trademark++;
    return null;
  }
  const safe = isClassroomSafe(auditText, c.sourceId);

  let proc;
  if (c.rasterizeComplex && c.rasterWidth === 256 && Buffer.byteLength(c.rawSvg, 'utf8') > (c.rasterizeThresholdBytes || 45_000)) {
    const svgCheck = sanitizeAndProcessSvg(c.rawSvg, { wantRecolorable: false, rasterizeComplex: false, tmpDir });
    if (!svgCheck.ok) {
      st.sanitizeFail++;
      return null;
    }
    if (svgCheck.buf.length > (c.rasterizeThresholdBytes || 45_000)) {
      proc = rasterizeSvgToWebp(svgCheck.buf.toString('utf8'), 256, tmpDir, 82);
    } else {
      proc = sanitizeAndProcessSvg(svgCheck.buf.toString('utf8'), { wantRecolorable: false, rasterizeComplex: false, runPixelCheck: true, tmpDir });
    }
  } else {
    proc = sanitizeAndProcessSvg(c.rawSvg, {
      wantRecolorable: Boolean(c.wantRecolorable),
      rasterizeComplex: Boolean(c.rasterizeComplex),
      rasterizeThresholdBytes: c.rasterizeThresholdBytes ?? 24_576,
      runPixelCheck: !c.rasterizeComplex,
      tmpDir,
    });
  }

  if (!proc.ok) {
    st.sanitizeFail++;
    return null;
  }
  if (existingIds.has(c.id) || existingHashes.has(proc.contentHash)) {
    st.dedup++;
    return null;
  }

  const baseEntry = {
    id: c.id,
    offset: 0,
    len: 0,
    comp: 0,
    assetKind: proc.assetKind,
    w: proc.w,
    h: proc.h,
    recolorable: proc.recolorable,
    classroomSafe: safe,
    quality: c.quality,
    category: c.category,
    style: c.style,
    conceptId: null,
    ko: c.enName,
    en: c.enName,
    tags: c.tags,
    sourceId: c.sourceId,
    contentHash: proc.contentHash,
  };

  const labeled = applyLabel(labels, pakName, baseEntry);
  if (labeled.status === 'excluded') {
    st.excluded++;
    return null;
  }
  if (labeled.status === 'missing') {
    st.missing++;
    missingOut.push({ pak: pakName, k: labelKey(baseEntry), sourceId: c.sourceId, enName: c.enName, sampleId: c.id });
    return null;
  }

  existingIds.add(c.id);
  existingHashes.add(proc.contentHash);
  st.added++;
  return { meta: labeled.entry, rawBuf: proc.buf };
}

async function renderContactSheetPng(outPath, title, sections) {
  const cols = 4;
  const cellW = 240;
  const cellH = 112;
  const pad = 16;
  const headerH = 40;
  const secHeaderH = 28;
  const thumb = 72;

  const nonEmpty = sections.filter(([, arr]) => arr.length > 0);
  let totalH = headerH + pad;
  for (const [, arr] of nonEmpty) {
    const rows = Math.ceil(arr.length / cols);
    totalH += secHeaderH + rows * cellH + 12;
  }
  const width = pad * 2 + cols * cellW;
  const composites = [];

  let y = headerH + pad;
  for (const [secTitle, arr] of nonEmpty) {
    const labelSvg = `<svg xmlns="http://www.w3.org/2000/svg" width="${width - pad * 2}" height="${secHeaderH}">`
      + `<text x="4" y="20" font-family="sans-serif" font-size="14" font-weight="bold" fill="#0f172a">${secTitle.replace(/&/g, '&amp;')}</text>`
      + `</svg>`;
    composites.push({ input: Buffer.from(labelSvg), left: pad, top: y });
    y += secHeaderH;

    for (let i = 0; i < arr.length; i++) {
      const col = i % cols;
      const row = Math.floor(i / cols);
      const x = pad + col * cellW;
      const cy = y + row * cellH;
      const item = arr[i];

      const cardBg = `<svg xmlns="http://www.w3.org/2000/svg" width="${cellW - 8}" height="${cellH - 8}">`
        + `<rect x="0" y="0" width="${cellW - 8}" height="${cellH - 8}" rx="8" fill="#f8fafc" stroke="#cbd5e1"/>`
        + `<rect x="8" y="8" width="98" height="78" rx="6" fill="#ffffff" stroke="#e2e8f0"/>`
        + `<rect x="114" y="8" width="110" height="78" rx="6" fill="#1e3a2f" stroke="#334155"/>`
        + `<text x="10" y="99" font-family="monospace" font-size="10" fill="#334155">${String(item.meta.id).slice(0, 34).replace(/&/g, '&amp;')}</text>`
        + `</svg>`;
      composites.push({ input: Buffer.from(cardBg), left: x, top: cy });

      try {
        let lightPng;
        let darkPng;
        if (item.meta.assetKind === 'webp') {
          lightPng = await sharp(item.rawBuf).resize(thumb, thumb, { fit: 'contain', background: { r: 0, g: 0, b: 0, alpha: 0 } }).png().toBuffer();
          darkPng = lightPng;
        } else {
          const rawSvg = item.rawBuf.toString('utf8');
          const svgLight = rawSvg.replace(/currentColor/gi, '#1e293b');
          const svgDark = rawSvg.replace(/currentColor/gi, '#f8fafc');
          lightPng = await sharp(
            new Resvg(svgLight, { fitTo: { mode: 'width', value: thumb * 2 }, background: 'rgba(0,0,0,0)', font: { loadSystemFonts: false } }).render().asPng(),
          ).resize(thumb, thumb, { fit: 'contain', background: { r: 0, g: 0, b: 0, alpha: 0 } }).png().toBuffer();
          darkPng = await sharp(
            new Resvg(svgDark, { fitTo: { mode: 'width', value: thumb * 2 }, background: 'rgba(0,0,0,0)', font: { loadSystemFonts: false } }).render().asPng(),
          ).resize(thumb, thumb, { fit: 'contain', background: { r: 0, g: 0, b: 0, alpha: 0 } }).png().toBuffer();
        }
        composites.push({ input: lightPng, left: x + 21, top: cy + 11 });
        composites.push({ input: darkPng, left: x + 133, top: cy + 11 });
      } catch {
        /* 실패 시 빈 카드 유지 */
      }
    }
    y += Math.ceil(arr.length / cols) * cellH + 12;
  }

  const titleSvg = `<svg xmlns="http://www.w3.org/2000/svg" width="${width}" height="${headerH}">`
    + `<text x="16" y="28" font-family="sans-serif" font-size="18" font-weight="bold" fill="#0f172a">${title}</text>`
    + `</svg>`;
  composites.unshift({ input: Buffer.from(titleSvg), left: 0, top: 0 });

  await sharp({
    create: { width, height: Math.max(200, totalH), channels: 4, background: { r: 241, g: 245, b: 249, alpha: 1 } },
  })
    .composite(composites)
    .png()
    .toFile(outPath);
}

function writeReviewHtml(sections) {
  fs.mkdirSync(REVIEW_DIR, { recursive: true });
  const parts = [];
  for (const [title, items] of sections) {
    if (!items.length) continue;
    const cards = items.map((it) => {
      const uri = it.meta.assetKind === 'webp'
        ? `data:image/webp;base64,${it.rawBuf.toString('base64')}`
        : `data:image/svg+xml;utf8,${encodeURIComponent(it.rawBuf.toString('utf8').replace(/currentColor/gi, '#1e293b'))}`;
      const darkUri = it.meta.assetKind === 'webp'
        ? uri
        : `data:image/svg+xml;utf8,${encodeURIComponent(it.rawBuf.toString('utf8').replace(/currentColor/gi, '#f8fafc'))}`;
      return `<div class="card"><div class="bgs"><div class="bg light"><img src="${uri}"/></div><div class="bg dark"><img src="${darkUri}"/></div></div><div class="meta"><b>${it.meta.id}</b><span>${it.meta.ko} · ${it.meta.style} · ${it.meta.assetKind}</span></div></div>`;
    });
    parts.push(`<section><h2>${title} (${items.length})</h2><div class="grid">${cards.join('')}</div></section>`);
  }
  const html = `<!doctype html><html lang="ko"><head><meta charset="utf-8"><title>ShookShok Phase B 검수 시트</title><style>body{font-family:system-ui,sans-serif;margin:20px;background:#f8fafc;color:#0f172a}.grid{display:grid;grid-template-columns:repeat(auto-fill,minmax(220px,1fr));gap:10px}.card{border:1px solid #cbd5e1;border-radius:8px;padding:8px;background:#fff}.bgs{display:flex;gap:6px}.bg{flex:1;height:70px;display:flex;align-items:center;justify-content:center;border-radius:6px}.bg.light{background:#fff;border:1px solid #e2e8f0}.bg.dark{background:#1e3a2f}.bg img{max-width:58px;max-height:58px;object-fit:contain}.meta{margin-top:6px;font-size:11px}.meta b{display:block;overflow:hidden;text-overflow:ellipsis;white-space:nowrap}</style></head><body><h1>ShookShok Phase B 2-배경 검수 시트</h1>${parts.join('\n')}</body></html>`;
  fs.writeFileSync(path.join(REVIEW_DIR, 'phase-b-sheet.html'), html, 'utf8');
}

async function main() {
  const { exportMissing } = parseArgs(process.argv.slice(2));
  const lock = JSON.parse(fs.readFileSync(LOCK_PATH, 'utf8'));
  const lockErrors = validateSourcesLock(lock);
  if (lockErrors.length) {
    throw new Error(`sources.lock 검증 실패:\n${lockErrors.join('\n')}`);
  }
  const lockMap = new Map((lock.approved || []).map((s) => [s.id, s]));
  const labels = loadLabels();
  const tmpDir = fs.mkdtempSync(path.join(os.tmpdir(), 'shookshok-phaseb-'));

  try {
    const loadedPaks = new Map();
    const existingIds = new Set();
    const existingHashes = new Set();
    const existingIconLabelKeys = new Set();

    for (const pakName of PAK_NAMES) {
      const pak = readPak(path.join(OUT_DIR, pakName));
      const keptEntries = pak.json.entries.filter((e) => !PHASE_B_SOURCE_IDS.has(e.sourceId));
      const keptSources = {};
      for (const [sid, meta] of Object.entries(pak.json.sources || {})) {
        if (!PHASE_B_SOURCE_IDS.has(sid)) keptSources[sid] = meta;
      }
      const items = keptEntries.map((e) => {
        existingIds.add(e.id);
        existingHashes.add(e.contentHash);
        if (pakName === 'icons.pak') existingIconLabelKeys.add(labelKey(e));
        return { meta: { ...e }, rawBuf: readEntryRawBytes(pak, e) };
      });
      loadedPaks.set(pakName, {
        origBytes: fs.statSync(path.join(OUT_DIR, pakName)).size,
        origCount: pak.json.entries.length,
        sources: keptSources,
        items,
      });
    }

    const illustCandidates = [
      ...(await collectOpenPeepsFull()),
      ...collectOpenDoodles(),
      ...collectHumaaans(),
      ...collectGravityIllustrations(),
      ...collectPajamasIllustrations(),
      ...(await collectMatitaIcons()),
      ...collectHanddrawnPack(),
    ];
    const graphicsCandidates = [
      ...collectIconitoFood(),
      ...collectGlyphsPoly(),
      ...collectMarketeq(),
      ...collectPepiconsPrint(),
      ...collectWithiconsCurated(),
    ];
    const iconsCandidates = [
      ...collectPixelIcons(),
      ...collect256Icons(),
      ...collectCleanIconDeltas(existingIconLabelKeys),
    ];

    const missingOut = [];
    const sourceStats = new Map();
    const addedBySource = new Map();

    const processGroup = (pakName, candidates) => {
      const pakObj = loadedPaks.get(pakName);
      for (const c of candidates) {
        const res = processCandidate(c, pakName, labels, lockMap, tmpDir, existingIds, existingHashes, missingOut, sourceStats);
        if (!res) continue;
        const srcMeta = lockMap.get(c.sourceId);
        if (!pakObj.sources[c.sourceId]) {
          pakObj.sources[c.sourceId] = {
            id: srcMeta.id,
            name: srcMeta.name,
            spdx: srcMeta.spdx,
            tier: srcMeta.tier,
            requiresUserAttribution: Boolean(srcMeta.requiresUserAttribution),
            author: srcMeta.author,
            sourceUrl: srcMeta.sourceUrl,
            modifiedNote: srcMeta.modifiedNote,
          };
        }
        pakObj.items.push(res);
        if (!addedBySource.has(c.sourceId)) addedBySource.set(c.sourceId, []);
        addedBySource.get(c.sourceId).push(res);
      }
    };

    processGroup('illust.pak', illustCandidates);
    processGroup('graphics.pak', graphicsCandidates);
    processGroup('icons.pak', iconsCandidates);

    console.log('=== Phase B 원천별 수집 결과 ===');
    for (const [sid, st] of [...sourceStats.entries()].sort((a, b) => a[0].localeCompare(b[0]))) {
      console.log(`  ${sid}: total=${st.total} added=${st.added} missing=${st.missing} excluded=${st.excluded} dedup=${st.dedup} tm=${st.trademark} fail=${st.sanitizeFail}`);
    }

    if (exportMissing) {
      const uniq = new Map();
      for (const row of missingOut) {
        const key = `${row.pak}\t${row.k}`;
        if (!uniq.has(key)) uniq.set(key, row);
      }
      fs.mkdirSync(path.dirname(exportMissing), { recursive: true });
      fs.writeFileSync(exportMissing, [...uniq.values()].map((r) => JSON.stringify(r)).join('\n') + '\n', 'utf8');
      console.log(`EXPORT missing labels: totalRows=${missingOut.length}, uniqueKeys=${uniq.size} -> ${exportMissing}`);
      return;
    }

    if (missingOut.length > 0) {
      throw new Error(`누락 라벨이 ${missingOut.length}건 남아 있습니다. --export-missing-labels로 확인 후 labels/*.jsonl을 채우세요.`);
    }

    const manifestPaks = [];
    let totalBytes = 0;
    let totalCount = 0;
    let origTotalBytes = 0;
    let origTotalCount = 0;

    for (const pakName of PAK_NAMES) {
      const p = loadedPaks.get(pakName);
      origTotalBytes += p.origBytes;
      origTotalCount += p.origCount;
      const res = writePakFromItems(path.join(OUT_DIR, pakName), p.items, p.sources, { minAppVer: [2, 0] });
      totalBytes += res.bytes;
      totalCount += res.count;
      manifestPaks.push({
        file: res.file,
        sha256: res.sha256,
        bytes: res.bytes,
        count: res.count,
        formatVer: 1,
        minAppVer: '2.0.0',
      });
      console.log(`  - ${pakName}: ${p.origCount} -> ${res.count} items | ${(p.origBytes / 1048576).toFixed(2)} -> ${(res.bytes / 1048576).toFixed(2)} MiB`);
    }

    if (totalBytes > MAX_TOTAL_BYTES) {
      throw new Error(`전체 .pak 용량 초과: ${(totalBytes / 1048576).toFixed(2)} MiB > 40.00 MiB`);
    }
    if (totalBytes > WARN_TOTAL_BYTES) {
      console.warn(`WARN: 전체 .pak 용량이 38.00 MiB를 초과했습니다 (${(totalBytes / 1048576).toFixed(2)} MiB)`);
    }

    const manifest = {
      schema: 'screen-ink.elements.manifest',
      formatVer: 1,
      minAppVer: '2.0.0',
      totalBytes,
      totalCount,
      paks: manifestPaks,
    };
    fs.writeFileSync(MANIFEST_PATH, JSON.stringify(manifest, null, 2) + '\n');

    fs.mkdirSync(REVIEW_DIR, { recursive: true });
    const pick = (sid, n = 8) => (addedBySource.get(sid) || []).slice(0, n);
    const allPick = (sid, n = 12) => {
      const arr = addedBySource.get(sid) || [];
      if (arr.length <= n) return arr;
      const step = Math.max(1, Math.floor(arr.length / n));
      return Array.from({ length: n }, (_, i) => arr[Math.min(arr.length - 1, i * step)]);
    };

    await renderContactSheetPng(path.join(REVIEW_DIR, 'sheet-illust.png'), 'Phase B Illust 2-Background Sheet', [
      ['Open Peeps Full (standing/sitting)', allPick('open-peeps-full', 12)],
      ['Open Doodles', allPick('open-doodles', 8)],
      ['Humaaans', allPick('humaaans', 8)],
      ['Gravity & Pajamas Illustrations', [...pick('gravity-illustrations', 4), ...pick('pajamas-illustrations', 4)]],
      ['Matita Sketch Icons', allPick('matita-icons', 8)],
      ['ShookShok Hand-Drawn Brushes (Markers / Arrows / Frames)', allPick('shookshok-handdrawn', 12)],
    ]);

    await renderContactSheetPng(path.join(REVIEW_DIR, 'sheet-graphics.png'), 'Phase B Graphics 2-Background Sheet', [
      ['Iconito Food', allPick('iconito-food', 8)],
      ['Glyphs Poly & Marketeq & Pepicons', [...pick('glyphs-poly', 4), ...pick('marketeq', 4), ...pick('pepicons-print', 4)]],
      ['Withicons Clay & Soft3D (WebP)', [...pick('withicons-clay', 6), ...pick('withicons-soft3d', 6)]],
      ['Withicons Pastel / Kawaii / Coquette', [...pick('withicons-pastel', 4), ...pick('withicons-kawaii', 4), ...pick('withicons-coquette', 4)]],
      ['Withicons Seasonal (Xmas / Hallo / Val / Lunar)', [...pick('withicons-christmas', 2), ...pick('withicons-halloween', 2), ...pick('withicons-valentine', 2), ...pick('withicons-lunar', 2)]],
    ]);

    await renderContactSheetPng(path.join(REVIEW_DIR, 'sheet-icons.png'), 'Phase B Icons 2-Background Sheet', [
      ['Pixelarticons & Dinkie Icons', [...allPick('pixelarticons', 6), ...allPick('dinkie-icons', 6)]],
      ['256ICONS (CC0)', allPick('256icons', 8)],
      ['Clean Deltas (Iconoir / MynaUI / Hugeicons)', [...pick('iconoir-delta', 4), ...pick('mynaui-delta', 4), ...pick('hugeicons-delta', 4)]],
    ]);

    writeReviewHtml([
      ['Open Peeps Full', pick('open-peeps-full', 36)],
      ['Open Doodles', pick('open-doodles', 32)],
      ['Humaaans', pick('humaaans', 36)],
      ['ShookShok Hand-Drawn', pick('shookshok-handdrawn', 56)],
      ['Matita Icons', pick('matita-icons', 24)],
      ['Withicons', [...pick('withicons-clay', 12), ...pick('withicons-kawaii', 12), ...pick('withicons-pastel', 12)]],
    ]);

    console.log(
      `DONE pack-phase-b: ${origTotalCount} -> ${totalCount} items | ${(origTotalBytes / 1048576).toFixed(2)} -> ${(totalBytes / 1048576).toFixed(2)} MiB (여유 ${((MAX_TOTAL_BYTES - totalBytes) / 1048576).toFixed(2)} MiB)`,
    );
    console.log(`  Review PNGs & HTML written to: ${REVIEW_DIR}`);
  } finally {
    fs.rmSync(tmpDir, { recursive: true, force: true });
  }
}

if (process.argv[1] && fileURLToPath(import.meta.url) === path.resolve(process.argv[1])) {
  main().catch((err) => {
    console.error(err);
    process.exit(1);
  });
}
