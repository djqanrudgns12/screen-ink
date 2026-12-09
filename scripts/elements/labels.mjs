// 사람이 단 요소 라벨(labels/*.jsonl)을 읽어 팩 색인 항목에 적용한다.
// 팩 이름 → 라벨 묶음: emoji-3d·emoji-vec → emoji-*, graphics → graphics-*, illust → illust-*, icons → icons-*.
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { labelKey } from './label-key.mjs';

const LABEL_DIR = path.join(path.dirname(fileURLToPath(import.meta.url)), 'labels');
const PAK_BATCH = { 'emoji-3d.pak': 'emoji', 'emoji-vec.pak': 'emoji', 'graphics.pak': 'graphics', 'illust.pak': 'illust', 'icons.pak': 'icons' };

/** @returns {Map<string, Map<string, any>>} 묶음 → 라벨 키 → 라벨 */
export function loadLabels(dir = LABEL_DIR) {
  const out = new Map();
  if (!fs.existsSync(dir)) return out;
  for (const f of fs.readdirSync(dir).filter((n) => n.endsWith('.jsonl')).sort()) {
    const batch = f.replace(/(-\d+)?\.jsonl$/, '');
    if (!out.has(batch)) out.set(batch, new Map());
    const m = out.get(batch);
    for (const line of fs.readFileSync(path.join(dir, f), 'utf8').split('\n')) {
      if (!line.trim()) continue;
      const r = JSON.parse(line);
      m.set(r.k, r);
    }
  }
  return out;
}

const uniq = (xs) => [...new Set(xs.map((x) => String(x).trim()).filter(Boolean))];

/**
 * 색인 항목 하나에 라벨을 적용한다.
 * @returns {{ entry: object | null, status: 'labeled' | 'missing' | 'excluded' }}
 *   entry가 null이면 팩에서 뺀다(그림 없는 글자·알 수 없는 조각).
 */
export function applyLabel(labels, pakName, entry) {
  const m = labels.get(PAK_BATCH[pakName]);
  const r = m?.get(labelKey(entry));
  if (!r) return { entry, status: 'missing' };
  if (r.x === 'text' || r.x === 'unclear') return { entry: null, status: 'excluded' };
  const aliases = uniq([...(r.ako ?? []), ...(r.aen ?? [])]).filter((a) => a !== r.ko && a !== r.en);
  const keywords = uniq([...(r.kko ?? []), ...(r.ken ?? [])]);
  return {
    entry: {
      ...entry,
      ko: r.ko,
      en: r.en,
      aliases,
      tags: keywords,
      classroomSafe: r.x !== 'unsafe',
    },
    status: 'labeled',
  };
}
