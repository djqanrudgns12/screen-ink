// 기존 5개 .pak 자산을 무손실 유지한 채 Zstd 블록 압축 전환 + naive-icons 복구 + excalidraw roughjs 업그레이드 + 시그니처 가중치 재배치.
// 사용: node scripts/elements/repack-pak.mjs
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { CACHE_DIR, collectNaiveIcons, excalidrawItemToSvg } from './build-pak-collectors.mjs';
import { checkTrademark, isClassroomSafe, sanitizeAndProcessSvg } from './build-pak-gates.mjs';
import { validateSourcesLock } from './audit-sources.mjs';
import { applyLabel, loadLabels } from './labels.mjs';
import { readEntryRawBytes, readPak, writePakFromItems } from './pak-io.mjs';

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '../..');
const LOCK_PATH = path.join(ROOT, 'scripts/elements/sources.lock.json');
const OUT_DIR = path.join(ROOT, 'apps/screen-ink/src-tauri/resources/elements');
const MANIFEST_PATH = path.join(OUT_DIR, 'elements-manifest.json');
const REVIEW_HTML_PATH =
  process.env.ELEMENTS_REVIEW_HTML || path.join(os.tmpdir(), 'shookshok-elements-review/phase-a-sheet.html');
const MAX_TOTAL_BYTES = 40 * 1024 * 1024;
const PAK_NAMES = ['emoji-3d.pak', 'emoji-vec.pak', 'graphics.pak', 'illust.pak', 'icons.pak'];

const EX_ALLOW_PACK_RE =
  /\b(?:flowchart|diagram|uml|math|geometry|chart|data|education|stick|arrow|shape|circuit|biology|chemistry|physics|speech|mindmap|ui|wireframe)\b/i;
const EX_BLOCK_PACK_RE =
  /\b(?:aws|azure|gcp|google|cloud|kubernetes|docker|brand|logo|social|apple|android|microsoft|cisco|oracle|salesforce|sap|vmware|redhat|adobe|figma)\b/i;

function buildUpgradedExcalidrawMap(tmpDir) {
  const metaPath = path.join(CACHE_DIR, 'excalidraw-libraries/libraries.json');
  if (!fs.existsSync(metaPath)) {
    throw new Error(`excalidraw-libraries 캐시 누락: ${metaPath}`);
  }
  const exLibMeta = JSON.parse(fs.readFileSync(metaPath, 'utf8'));
  const upgraded = new Map();
  for (const pack of (Array.isArray(exLibMeta) ? exLibMeta : []).slice(0, 140)) {
    const desc = `${pack.name || ''} ${pack.description || ''} ${pack.source || ''}`;
    if (!EX_ALLOW_PACK_RE.test(desc) || EX_BLOCK_PACK_RE.test(desc)) continue;
    const libFile = path.join(CACHE_DIR, 'excalidraw-libraries/libraries', pack.source || '');
    if (!fs.existsSync(libFile)) continue;
    try {
      const parsed = JSON.parse(fs.readFileSync(libFile, 'utf8'));
      const libItems = parsed.libraryItems || [];
      for (let i = 0; i < Math.min(libItems.length, 25); i++) {
        const els = libItems[i]?.elements || libItems[i];
        if (!Array.isArray(els) || !els.length) continue;
        const svg = excalidrawItemToSvg(els, i + 1);
        if (!svg) continue;
        const proc = sanitizeAndProcessSvg(svg, { wantRecolorable: false, rasterizeComplex: false, tmpDir });
        if (!proc.ok) continue;
        const packSlug = (pack.id || pack.name || 'pack').toLowerCase().replace(/[^a-z0-9]+/g, '-');
        upgraded.set(`excalidraw-diagrams:${packSlug}-${i + 1}`, proc);
      }
    } catch {
      /* 손상된 라이브러리 팩은 건너뛴다 */
    }
  }
  return upgraded;
}

function collectValidatedNaiveIcons(labels, tmpDir, existingIds, existingHashes) {
  const candidates = collectNaiveIcons();
  if (!candidates.length) {
    throw new Error(`naive-icons 캐시 누락 또는 비어 있음 (${path.join(CACHE_DIR, 'naive-icons/svg')})`);
  }
  const accepted = [];
  const stats = { total: candidates.length, trademarkDropped: 0, sanitizeFailed: 0, excluded: 0, missingLabel: 0, dedup: 0 };
  for (const c of candidates) {
    const auditText = `${c.id} ${c.enName} ${(c.tags || []).join(' ')}`;
    if (!checkTrademark(auditText, c.sourceId)) {
      stats.trademarkDropped++;
      continue;
    }
    const safe = isClassroomSafe(auditText, c.sourceId);
    const proc = sanitizeAndProcessSvg(c.rawSvg, {
      wantRecolorable: false,
      rasterizeComplex: false,
      runPixelCheck: true,
      tmpDir,
    });
    if (!proc.ok) {
      stats.sanitizeFailed++;
      continue;
    }
    if (existingIds.has(c.id) || existingHashes.has(proc.contentHash)) {
      stats.dedup++;
      continue;
    }
    const baseEntry = {
      id: c.id,
      offset: 0,
      len: 0,
      comp: 0,
      assetKind: proc.assetKind,
      w: proc.w,
      h: proc.h,
      recolorable: false,
      classroomSafe: safe,
      quality: 95,
      category: 'hand-drawn',
      style: 'naive',
      conceptId: null,
      ko: c.koName || c.enName,
      en: c.enName,
      tags: c.tags,
      sourceId: c.sourceId,
      contentHash: proc.contentHash,
    };
    const labeled = applyLabel(labels, 'illust.pak', baseEntry);
    if (labeled.status === 'missing') {
      stats.missingLabel++;
      throw new Error(`naive-icons 라벨 누락: ${c.id} (illust-*.jsonl 확인 필요)`);
    }
    if (!labeled.entry) {
      stats.excluded++;
      continue;
    }
    existingIds.add(c.id);
    existingHashes.add(proc.contentHash);
    accepted.push({
      meta: {
        ...labeled.entry,
        recolorable: false,
        category: 'hand-drawn',
        style: 'naive',
        quality: 95,
      },
      rawBuf: proc.buf,
    });
  }
  return { accepted, stats };
}

function writeReviewSheet(reviewSamples) {
  fs.mkdirSync(path.dirname(REVIEW_HTML_PATH), { recursive: true });
  const sections = [];
  for (const [title, list] of reviewSamples) {
    const cards = list
      .slice(0, 60)
      .map(({ meta, rawBuf }) => {
        const mime = meta.assetKind === 'webp' ? 'image/webp' : 'image/svg+xml';
        const dataUrl = `data:${mime};base64,${rawBuf.toString('base64')}`;
        return `<div class="card">
          <div class="pair">
            <div class="bg light"><img src="${dataUrl}" alt="${meta.en}"/></div>
            <div class="bg dark"><img src="${dataUrl}" alt="${meta.en}"/></div>
          </div>
          <div class="meta"><b>${meta.ko || meta.en}</b><span>${meta.sourceId} (${meta.style})</span></div>
        </div>`;
      })
      .join('\n');
    sections.push(`<section><h2>${title} (${list.length}개 · 미리보기 ${Math.min(60, list.length)}개)</h2><div class="grid">${cards}</div></section>`);
  }
  const html = `<!doctype html><html lang="ko"><head><meta charset="utf-8"><title>ShookShok Elements Phase A Quality Sheet</title>
<style>
  body { font-family: system-ui, sans-serif; margin: 24px; background: #f1f5f9; color: #0f172a; }
  .grid { display: grid; grid-template-columns: repeat(auto-fill, minmax(170px, 1fr)); gap: 10px; }
  .card { background: #fff; border: 1px solid #cbd5e1; border-radius: 8px; padding: 8px; font-size: 11px; }
  .pair { display: flex; gap: 6px; margin-bottom: 6px; }
  .bg { flex: 1; height: 64px; display: flex; align-items: center; justify-content: center; border-radius: 6px; overflow: hidden; }
  .bg.light { background: #ffffff; border: 1px solid #e2e8f0; color: #0f172a; }
  .bg.dark { background: #18191b; border: 1px solid #334155; color: #f8fafc; }
  .bg img { max-width: 54px; max-height: 54px; object-fit: contain; }
  .meta b { display: block; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .meta span { color: #64748b; font-size: 10px; }
</style></head><body><h1>ShookShok Phase A 요소 검수 시트</h1>${sections.join('\n')}</body></html>`;
  fs.writeFileSync(REVIEW_HTML_PATH, html, 'utf8');
}

function main() {
  const lock = JSON.parse(fs.readFileSync(LOCK_PATH, 'utf8'));
  const lockErrors = validateSourcesLock(lock);
  if (lockErrors.length) {
    throw new Error(`sources.lock 검증 실패:\n${lockErrors.join('\n')}`);
  }
  const naiveLockSrc = (lock.approved || []).find((s) => s.id === 'naive-icons');
  if (!naiveLockSrc) throw new Error('sources.lock.json에 naive-icons 항목이 없습니다.');

  const labels = loadLabels();
  const tmpDir = fs.mkdtempSync(path.join(os.tmpdir(), 'shookshok-repack-'));
  try {
    const exUpgraded = buildUpgradedExcalidrawMap(tmpDir);
    const loadedPaks = new Map();
    const existingIds = new Set();
    const existingHashes = new Set();

    for (const pakName of PAK_NAMES) {
      const pak = readPak(path.join(OUT_DIR, pakName));
      const items = pak.json.entries.map((e) => {
        existingIds.add(e.id);
        existingHashes.add(e.contentHash);
        return { meta: { ...e }, rawBuf: readEntryRawBytes(pak, e) };
      });
      loadedPaks.set(pakName, { origBytes: fs.statSync(path.join(OUT_DIR, pakName)).size, origCount: items.length, sources: { ...pak.json.sources }, items });
    }

    // 1. shookshok-signature 품질 재배치 (기존 83종 보존, 상단 독점만 해제)
    let sigSvgAdj = 0;
    let sigWebpAdj = 0;
    for (const it of loadedPaks.get('graphics.pak').items) {
      if (it.meta.sourceId !== 'shookshok-signature') continue;
      if (it.meta.assetKind === 'svg') {
        it.meta.quality = 72;
        sigSvgAdj++;
      } else {
        it.meta.quality = 88;
        sigWebpAdj++;
      }
    }

    // 2. excalidraw-diagrams 120종 roughjs 손그림 업그레이드 (ID·라벨 100% 유지)
    let exReplaced = 0;
    const exPreview = [];
    for (const it of loadedPaks.get('illust.pak').items) {
      if (it.meta.sourceId !== 'excalidraw-diagrams') continue;
      const next = exUpgraded.get(it.meta.id);
      if (next && !existingHashes.has(next.contentHash)) {
        existingHashes.delete(it.meta.contentHash);
        existingHashes.add(next.contentHash);
        it.rawBuf = next.buf;
        it.meta.w = next.w;
        it.meta.h = next.h;
        it.meta.recolorable = next.recolorable;
        it.meta.contentHash = next.contentHash;
        exReplaced++;
      }
      exPreview.push(it);
    }

    // 3. 누락됐던 naive-icons 편입
    const illustData = loadedPaks.get('illust.pak');
    const { accepted: naiveItems, stats: naiveStats } = collectValidatedNaiveIcons(
      labels,
      tmpDir,
      existingIds,
      existingHashes,
    );
    illustData.sources['naive-icons'] = {
      id: naiveLockSrc.id,
      name: naiveLockSrc.name,
      spdx: naiveLockSrc.spdx,
      tier: naiveLockSrc.tier,
      requiresUserAttribution: Boolean(naiveLockSrc.requiresUserAttribution),
      author: naiveLockSrc.author,
      sourceUrl: naiveLockSrc.sourceUrl,
      modifiedNote: naiveLockSrc.modifiedNote,
    };
    illustData.items.push(...naiveItems);

    // 4. 5개 .pak 모두 Zstd 솔리드 블록 압축으로 기록 및 manifest 갱신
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
      console.log(
        `  - ${pakName}: ${p.origCount} -> ${res.count} items | ${(p.origBytes / 1048576).toFixed(2)} -> ${(res.bytes / 1048576).toFixed(2)} MiB`,
      );
    }

    if (totalBytes > MAX_TOTAL_BYTES) {
      throw new Error(`전체 요소 .pak 용량 초과: ${(totalBytes / 1048576).toFixed(2)} MiB > 40.00 MiB`);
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
    writeReviewSheet([
      ['Naive Icons (신규 복구 손그림)', naiveItems],
      ['Excalidraw (roughjs 손그림 업그레이드)', exPreview],
    ]);

    console.log(
      `DONE repack-pak: ${origTotalCount} -> ${totalCount} items | ${(origTotalBytes / 1048576).toFixed(2)} -> ${(totalBytes / 1048576).toFixed(2)} MiB (여유 ${((MAX_TOTAL_BYTES - totalBytes) / 1048576).toFixed(2)} MiB)`,
    );
    console.log(`  signature adjusted: svg=${sigSvgAdj}, webp=${sigWebpAdj} | excalidraw upgraded=${exReplaced}/120`);
    console.log('  naive-icons stats:', JSON.stringify(naiveStats), `added=${naiveItems.length}`);
    console.log('  review sheet:', REVIEW_HTML_PATH);
  } finally {
    fs.rmSync(tmpDir, { recursive: true, force: true });
  }
}

if (process.argv[1] && fileURLToPath(import.meta.url) === path.resolve(process.argv[1])) {
  main();
}
