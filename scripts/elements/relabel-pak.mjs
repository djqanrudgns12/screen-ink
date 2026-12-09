// 팩 데이터는 그대로 두고 색인만 사람이 단 라벨로 다시 쓴다(제외 항목은 데이터째 뺀다).
// 사용: node scripts/elements/relabel-pak.mjs [--check]   (--check: 쓰지 않고 집계만)
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { applyLabel, loadLabels } from './labels.mjs';
import { readPak, writePak } from './pak-io.mjs';

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '../..');
const OUT_DIR = path.join(ROOT, 'apps/screen-ink/src-tauri/resources/elements');
const PAK_NAMES = ['emoji-3d.pak', 'emoji-vec.pak', 'graphics.pak', 'illust.pak', 'icons.pak'];
const check = process.argv.includes('--check');

const labels = loadLabels();
const manifestPath = path.join(OUT_DIR, 'elements-manifest.json');
const manifest = JSON.parse(fs.readFileSync(manifestPath, 'utf8'));
let missingTotal = 0;
const rows = [];
for (const pakName of PAK_NAMES) {
  const pakPath = path.join(OUT_DIR, pakName);
  const pak = readPak(pakPath);
  const kept = [];
  const stat = { labeled: 0, missing: 0, excluded: 0, unsafe: 0 };
  for (const e of pak.json.entries) {
    const { entry, status } = applyLabel(labels, pakName, e);
    stat[status]++;
    if (entry) {
      if (!entry.classroomSafe) stat.unsafe++;
      kept.push(entry);
    }
  }
  missingTotal += stat.missing;
  rows.push(`${pakName}: 라벨 ${stat.labeled} · 라벨 없음 ${stat.missing} · 제외 ${stat.excluded} · 교실 안전 아님 ${stat.unsafe} → ${kept.length}개`);
  if (!check) {
    const res = writePak(pakPath, pak, kept);
    const m = manifest.paks.find((p) => p.file === pakName);
    Object.assign(m, { sha256: res.sha256, bytes: res.bytes, count: res.count });
  }
}
console.log(rows.join('\n'));
if (!check) {
  manifest.totalBytes = manifest.paks.reduce((a, p) => a + p.bytes, 0);
  manifest.totalCount = manifest.paks.reduce((a, p) => a + p.count, 0);
  fs.writeFileSync(manifestPath, JSON.stringify(manifest, null, 2) + '\n');
  console.log(`매니페스트: ${manifest.totalCount}개, ${(manifest.totalBytes / 1048576).toFixed(2)} MiB`);
}
if (missingTotal) console.log(`라벨 없는 항목 ${missingTotal}개는 옛 라벨을 유지했다.`);
