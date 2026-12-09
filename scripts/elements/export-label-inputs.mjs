// 재라벨 입력 추출: pak 색인을 라벨 키 단위로 묶어 묶음별 JSONL로 쓴다.
// 사용: node scripts/elements/export-label-inputs.mjs [출력 폴더=target/relabel/input]
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { labelKey } from './label-key.mjs';
import { readPak } from './pak-io.mjs';

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '../..');
const PAK_DIR = path.join(ROOT, 'apps/screen-ink/src-tauri/resources/elements');
const OUT = path.resolve(process.argv[2] || path.join(ROOT, 'target/relabel/input'));
const BATCH = { 'emoji-3d.pak': 'emoji', 'emoji-vec.pak': 'emoji', 'graphics.pak': 'graphics', 'illust.pak': 'illust', 'icons.pak': 'icons' };

const groups = new Map();
for (const pak of Object.keys(BATCH)) {
  const { json } = readPak(path.join(PAK_DIR, pak));
  for (const e of json.entries) {
    const k = labelKey(e);
    const batch = BATCH[pak];
    const gk = `${batch}\u0000${k}`;
    let g = groups.get(gk);
    if (!g) {
      g = { batch, k, n: 0, cat: new Set(), src: new Set(), en: new Set(), ko: new Set(), tags: new Set(), ids: [] };
      groups.set(gk, g);
    }
    g.n++;
    g.cat.add(e.category);
    g.src.add(e.sourceId);
    g.en.add(e.en);
    g.ko.add(e.ko);
    for (const t of e.tags || []) if (g.tags.size < 16) g.tags.add(t);
    if (g.ids.length < 3) g.ids.push(e.id);
  }
}

fs.mkdirSync(OUT, { recursive: true });
const byBatch = new Map();
for (const g of groups.values()) {
  if (!byBatch.has(g.batch)) byBatch.set(g.batch, []);
  byBatch.get(g.batch).push({
    k: g.k,
    n: g.n,
    cat: [...g.cat],
    src: [...g.src],
    en: [...g.en].slice(0, 4),
    ko: [...g.ko].slice(0, 4),
    tags: [...g.tags],
    ids: g.ids,
  });
}
// 큰 묶음은 범주·키 순으로 정렬해 약 2,500개씩 나눈다.
const SPLIT = 2500;
for (const [batch, rows] of byBatch) {
  rows.sort((a, b) => a.cat[0].localeCompare(b.cat[0]) || a.k.localeCompare(b.k));
  const parts = Math.max(1, Math.ceil(rows.length / SPLIT));
  const size = Math.ceil(rows.length / parts);
  for (let p = 0; p < parts; p++) {
    const name = parts === 1 ? batch : `${batch}-${p + 1}`;
    const slice = rows.slice(p * size, (p + 1) * size);
    fs.writeFileSync(path.join(OUT, `${name}.jsonl`), slice.map((r) => JSON.stringify(r)).join('\n') + '\n');
    console.log(name, slice.length);
  }
}
