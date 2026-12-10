// 38개 승인 원천(GitHub/Iconify/DiceBear/Coolshapes/Excalidraw/PhyloPic/Signature)에서 후보 항목을 수집한다.
import { execFileSync } from 'node:child_process';
import fs from 'node:fs';
import { createRequire } from 'node:module';
import os from 'node:os';
import path from 'node:path';
import { pathToFileURL } from 'node:url';
import rough from 'roughjs/bundled/rough.esm.js';

export const CACHE_DIR = process.env.ELEMENTS_CACHE_DIR || path.join(os.tmpdir(), 'shookshok-elements-cache');
export const TOOLS_DIR = process.env.ELEMENTS_TOOLS_DIR || path.join(os.tmpdir(), 'shookshok-elements-tools');
const roughGen = rough.generator();

const require = createRequire(path.join(TOOLS_DIR, 'package.json'));

function assertLockedNpmPackage(pkgName, expectedVersion) {
  if (!expectedVersion) return;
  const pkgJsonPath = path.join(TOOLS_DIR, 'node_modules', pkgName, 'package.json');
  if (!fs.existsSync(pkgJsonPath)) {
    throw new Error(`잠금 npm 패키지 누락: ${pkgName}@${expectedVersion} (${pkgJsonPath})`);
  }
  const pkg = JSON.parse(fs.readFileSync(pkgJsonPath, 'utf8'));
  if (pkg.version !== expectedVersion) {
    throw new Error(`잠금 npm 버전 불일치(${pkgName}): expected=${expectedVersion} actual=${pkg.version}`);
  }
}

function walkFiles(dir, matchRe, out = [], depth = 0) {
  if (depth > 6 || !fs.existsSync(dir)) return out;
  for (const ent of fs.readdirSync(dir, { withFileTypes: true })) {
    if (ent.name.startsWith('.')) continue;
    const full = path.join(dir, ent.name);
    if (ent.isDirectory()) walkFiles(full, matchRe, out, depth + 1);
    else if (matchRe.test(ent.name)) out.push(full);
  }
  return out;
}

function slugToWords(s) {
  return String(s || '')
    .replace(/[-_]+/g, ' ')
    .replace(/([a-z])([A-Z])/g, '$1 $2')
    .toLowerCase()
    .trim();
}

export function loadEmojibaseMaps(expectedVersion) {
  assertLockedNpmPackage('emojibase-data', expectedVersion);
  const ko = require('emojibase-data/ko/data.json');
  const en = require('emojibase-data/en/data.json');
  const byHexKo = new Map();
  const byHexEn = new Map();
  for (const e of ko) byHexKo.set(String(e.hexcode || '').toLowerCase(), e);
  for (const e of en) byHexEn.set(String(e.hexcode || '').toLowerCase(), e);
  return { koList: ko, enList: en, byHexKo, byHexEn };
}

function emojiMetaForUnicode(uniStr, fallbackName, emojibase) {
  const normHex = String(uniStr || '')
    .toLowerCase()
    .replace(/-/g, '-')
    .trim();
  const shortHex = normHex.split('-').filter((p) => p !== 'fe0f').join('-');
  const ko = emojibase.byHexKo.get(normHex) || emojibase.byHexKo.get(shortHex);
  const en = emojibase.byHexEn.get(normHex) || emojibase.byHexEn.get(shortHex);
  const koName = ko?.label || fallbackName;
  const enName = en?.label || fallbackName;
  const tags = [...(ko?.tags || []), ...(en?.tags || [])].slice(0, 12);
  const conceptId = shortHex ? `emoji:${shortHex}` : null;
  return { koName, enName, tags, conceptId };
}

export function collectFluentEmoji(emojibase) {
  const out = [];
  const root = path.join(CACHE_DIR, 'fluentui-emoji/assets');
  const bench192 = path.join(CACHE_DIR, 'fluent-bench/192');
  const tmpDir = path.join(CACHE_DIR, '_tmp_fluent');
  fs.mkdirSync(tmpDir, { recursive: true });
  const folders = fs.readdirSync(root).sort();

  for (const dirName of folders) {
    const dir = path.join(root, dirName);
    if (!fs.statSync(dir).isDirectory()) continue;
    let meta = {};
    try {
      meta = JSON.parse(fs.readFileSync(path.join(dir, 'metadata.json'), 'utf8'));
    } catch {
      meta = {};
    }
    const unicode = String(meta.unicode || '').toLowerCase().trim();
    const fallbackName = meta.cldr || dirName;
    const { koName, enName, tags, conceptId } = emojiMetaForUnicode(unicode, fallbackName, emojibase);
    const groupCat = slugToWords(meta.group || 'emoji').split(' ')[0] || 'emoji';
    const slug = dirName.toLowerCase().replace(/[^a-z0-9]+/g, '-').replace(/^-|-$/g, '');

    // 1. 3D WebP (192x192 q80)
    const dir3d = path.join(dir, '3D');
    const dir3dDef = fs.existsSync(path.join(dir, 'Default/3D')) ? path.join(dir, 'Default/3D') : dir3d;
    const pngFile = fs.existsSync(dir3dDef) ? fs.readdirSync(dir3dDef).find((f) => f.endsWith('.png')) : null;
    if (pngFile) {
      const benchFile = path.join(bench192, `${slug}.webp`);
      const altBench = fs.existsSync(bench192) ? path.join(bench192, pngFile.replace(/\.png$/i, '.webp')) : '';
      let webpBuf = null;
      if (fs.existsSync(benchFile)) webpBuf = fs.readFileSync(benchFile);
      else if (altBench && fs.existsSync(altBench)) webpBuf = fs.readFileSync(altBench);
      else {
        const tmpOut = path.join(tmpDir, `${slug}.webp`);
        execFileSync('cwebp', ['-quiet', '-q', '80', '-alpha_q', '90', '-resize', '192', '192', path.join(dir3dDef, pngFile), '-o', tmpOut]);
        webpBuf = fs.readFileSync(tmpOut);
        fs.rmSync(tmpOut, { force: true });
      }
      out.push({
        id: `fluent-emoji-3d:${slug}`,
        sourceId: 'fluent-emoji-3d',
        pak: 'emoji-3d.pak',
        assetKind: 'webp',
        buf: webpBuf,
        w: 192,
        h: 192,
        recolorable: false,
        category: 'emoji',
        style: '3d',
        conceptId,
        koName,
        enName,
        tags: [...tags, groupCat, ...(meta.keywords || [])],
      });
    }

    // 2. Color SVG & Flat SVG
    for (const [sub, srcId, styleName] of [
      ['Color', 'fluent-emoji-color', 'color'],
      ['Flat', 'fluent-emoji-flat', 'flat'],
    ]) {
      const d1 = fs.existsSync(path.join(dir, `Default/${sub}`)) ? path.join(dir, `Default/${sub}`) : path.join(dir, sub);
      const svgFile = fs.existsSync(d1) ? fs.readdirSync(d1).find((f) => f.endsWith('.svg')) : null;
      if (svgFile) {
        out.push({
          id: `${srcId}:${slug}`,
          sourceId: srcId,
          pak: 'emoji-vec.pak',
          assetKind: 'svg',
          rawSvg: fs.readFileSync(path.join(d1, svgFile), 'utf8'),
          recolorable: false,
          category: 'emoji',
          style: styleName,
          conceptId,
          koName,
          enName,
          tags: [...tags, groupCat, ...(meta.keywords || [])],
        });
      }
    }
  }
  fs.rmSync(tmpDir, { recursive: true, force: true });
  return out;
}

export function collectSignaturePack() {
  const dir = path.join(CACHE_DIR, 'signature-pack');
  const manifest = JSON.parse(fs.readFileSync(path.join(dir, 'manifest.json'), 'utf8'));
  return manifest.map((m) => {
    const filePath = path.join(dir, m.file);
    if (m.ext === 'webp') {
      return {
        id: `shookshok-signature:${m.id}`,
        sourceId: 'shookshok-signature',
        pak: 'graphics.pak',
        assetKind: 'webp',
        buf: fs.readFileSync(filePath),
        w: 256,
        h: 256,
        recolorable: false,
        category: m.category,
        style: m.style,
        conceptId: null,
        koName: m.koName,
        enName: m.enName,
        tags: m.tags || [],
      };
    }
    return {
      id: `shookshok-signature:${m.id}`,
      sourceId: 'shookshok-signature',
      pak: 'graphics.pak',
      assetKind: 'svg',
      rawSvg: fs.readFileSync(filePath, 'utf8'),
      recolorable: Boolean(m.recolorable),
      category: m.category,
      style: m.style,
      conceptId: null,
      koName: m.koName,
      enName: m.enName,
      tags: m.tags || [],
      runPixelCheck: true,
    };
  });
}

export function collect3dIcons() {
  const dir = path.join(CACHE_DIR, '3dicons-webp');
  const manifest = JSON.parse(fs.readFileSync(path.join(dir, 'manifest.json'), 'utf8'));
  return manifest.map((m) => ({
    id: `3dicons:${m.id}`,
    sourceId: '3dicons',
    pak: 'graphics.pak',
    assetKind: 'webp',
    buf: fs.readFileSync(path.join(dir, m.file)),
    w: 192,
    h: 192,
    recolorable: false,
    category: '3d',
    style: '3d',
    conceptId: null,
    koName: '',
    enName: `${m.title} (${m.variant})`,
    tags: [slugToWords(m.category), m.variant, '3d'],
  }));
}

export function collectIconifyPack(cfg) {
  assertLockedNpmPackage(cfg.npmPackage, cfg.npmVersion);
  const pkgPath = path.join(TOOLS_DIR, 'node_modules', cfg.npmPackage, 'icons.json');
  const data = JSON.parse(fs.readFileSync(pkgPath, 'utf8'));
  const defW = data.width || 24;
  const defH = data.height || 24;
  const items = [];
  let names = Object.keys(data.icons || {}).sort();
  if (cfg.filterName) names = names.filter(cfg.filterName);
  if (cfg.limit && names.length > cfg.limit) names = names.slice(0, cfg.limit);

  for (const name of names) {
    const ic = data.icons[name];
    const w = ic.width || defW;
    const h = ic.height || defH;
    const rawSvg = `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 ${w} ${h}" width="${w}" height="${h}">${ic.body}</svg>`;
    const words = slugToWords(name);
    items.push({
      id: `${cfg.id}:${name}`,
      sourceId: cfg.id,
      pak: cfg.pak,
      assetKind: 'svg',
      rawSvg,
      recolorable: cfg.recolorable,
      category: cfg.categoryFor ? cfg.categoryFor(name) : cfg.category,
      style: cfg.style,
      conceptId: null,
      koName: cfg.koFor ? cfg.koFor(name) : '',
      enName: words,
      tags: words.split(' ').filter(Boolean),
      authorOverride: cfg.authorFor ? cfg.authorFor(name) : undefined,
    });
  }
  return items;
}

export async function collectCoolshapes(expectedVersion) {
  assertLockedNpmPackage('coolshapes-react', expectedVersion);
  const modPath = path.join(TOOLS_DIR, 'node_modules/coolshapes-react/dist/esm/coolshapes.js');
  // React.createElement 없는 Node 환경에서도 JSX 트리를 직접 직렬화
  const reactStub = {
    createElement(type, props, ...children) {
      if (type === Symbol.for('react.fragment') || typeof type === 'symbol') {
        return children.flat(Infinity).join('');
      }
      if (typeof type === 'function') {
        return type({ ...(props || {}), children });
      }
      const attrMap = {
        className: 'class',
        stopColor: 'stop-color',
        stopOpacity: 'stop-opacity',
        fillRule: 'fill-rule',
        clipRule: 'clip-rule',
        clipPath: 'clip-path',
        gradientUnits: 'gradientUnits',
        gradientTransform: 'gradientTransform',
        strokeWidth: 'stroke-width',
        strokeLinecap: 'stroke-linecap',
        strokeLinejoin: 'stroke-linejoin',
        fillOpacity: 'fill-opacity',
        strokeOpacity: 'stroke-opacity',
        xlinkHref: 'xlink:href',
      };
      const attrs = [];
      for (const [k, v] of Object.entries(props || {})) {
        if (k === 'key' || k === 'ref' || k === 'children' || v == null || typeof v === 'function') continue;
        if (k === 'style' && typeof v === 'object') continue;
        const attrName = attrMap[k] || k;
        attrs.push(`${attrName}="${String(v).replace(/"/g, '&quot;')}"`);
      }
      const body = children.flat(Infinity).filter((c) => c != null && c !== false && c !== true).join('');
      return `<${type}${attrs.length ? ' ' + attrs.join(' ') : ''}>${body}</${type}>`;
    },
    forwardRef(fn) { return (p) => fn(p, null); },
    Fragment: Symbol.for('react.fragment'),
    useState(init) { return [init, () => {}]; },
    useEffect() {},
    useId() { return 'cs'; },
  };
  const cjsPath = path.join(TOOLS_DIR, 'node_modules/coolshapes-react/dist/cjs/coolshapes.js');
  const code = fs.readFileSync(cjsPath, 'utf8');
  const cjsMod = { exports: {} };
  const reactObj = { default: reactStub, ...reactStub };
  const fn = new Function('exports', 'require', 'module', code);
  fn(cjsMod.exports, (id) => (id === 'react' ? reactObj : require(id)), cjsMod);
  const mod = cjsMod.exports;
  void modPath;
  void pathToFileURL;
  const shapesObj = mod.shapes || mod.default || mod;
  const items = [];
  for (const [catName, list] of Object.entries(shapesObj)) {
    if (!Array.isArray(list)) continue;
    list.forEach((Comp, idx) => {
      if (typeof Comp !== 'function') return;
      const svgRaw = String(Comp({ showNoise: false, id: `${catName}-${idx}`, size: 128 }));
      if (!svgRaw.includes('<svg')) return;
      items.push({
        id: `coolshapes:${catName.toLowerCase()}-${idx + 1}`,
        sourceId: 'coolshapes',
        pak: 'graphics.pak',
        assetKind: 'svg',
        rawSvg: svgRaw,
        recolorable: false,
        category: 'shapes',
        style: 'gradient',
        conceptId: null,
        koName: '',
        enName: `abstract ${slugToWords(catName)} ${idx + 1}`,
        tags: ['abstract', 'gradient', slugToWords(catName), '추상', '그라데이션'],
        runPixelCheck: true,
      });
    });
  }
  if (!items.length && typeof mod.Coolshape === 'function') {
    const cats = ['star', 'flower', 'ellipse', 'wheel', 'moon', 'misc', 'triangle', 'polygon', 'rectangle', 'number'];
    for (const c of cats) {
      for (let i = 0; i < 10; i++) {
        try {
          const s = String(mod.Coolshape({ type: c, index: i, noise: false, size: 128 }));
          if (s.includes('<svg')) {
            items.push({
              id: `coolshapes:${c}-${i + 1}`,
              sourceId: 'coolshapes',
              pak: 'graphics.pak',
              assetKind: 'svg',
              rawSvg: s,
              recolorable: false,
              category: 'shapes',
              style: 'gradient',
              conceptId: null,
              koName: '',
              enName: `abstract ${c} ${i + 1}`,
              tags: ['abstract', 'gradient', c, '추상', '그라데이션'],
              runPixelCheck: true,
            });
          }
        } catch {
          break;
        }
      }
    }
  }
  void modPath;
  void pathToFileURL;
  return items;
}

export function collectDicebearCharacters(expectedVersions = {}) {
  const { createAvatar } = require('@dicebear/core');
  const SEEDS = [
    'Mina', 'Joon', 'Seo', 'Hana', 'Minho', 'Yuna', 'Tae', 'Sora',
    'Kaito', 'Lina', 'Leo', 'Maya', 'Noah', 'Aria', 'Liam', 'Chloe',
  ];
  const STYLES = [
    { pkg: '@dicebear/open-peeps', styleKey: 'open-peeps', srcId: 'dicebear-open-peeps', count: 16 },
    { pkg: '@dicebear/lorelei', styleKey: 'lorelei', srcId: 'dicebear-permissive', count: 14 },
    { pkg: '@dicebear/notionists', styleKey: 'notionists', srcId: 'dicebear-permissive', count: 14 },
    { pkg: '@dicebear/pixel-art', styleKey: 'pixel-art', srcId: 'dicebear-permissive', count: 14 },
    { pkg: '@dicebear/thumbs', styleKey: 'thumbs', srcId: 'dicebear-permissive', count: 14 },
    { pkg: '@dicebear/adventurer', styleKey: 'adventurer', srcId: 'dicebear-ccby', count: 12 },
    { pkg: '@dicebear/micah', styleKey: 'micah', srcId: 'dicebear-ccby', count: 12 },
    { pkg: '@dicebear/dylan', styleKey: 'dylan', srcId: 'dicebear-ccby', count: 12 },
    { pkg: '@dicebear/croodles', styleKey: 'croodles', srcId: 'dicebear-ccby', count: 12 },
    { pkg: '@dicebear/fun-emoji', styleKey: 'fun-emoji', srcId: 'dicebear-ccby', count: 12 },
    { pkg: '@dicebear/big-ears', styleKey: 'big-ears', srcId: 'dicebear-ccby', count: 12 },
    { pkg: '@dicebear/personas', styleKey: 'personas', srcId: 'dicebear-ccby', count: 12 },
    { pkg: '@dicebear/miniavs', styleKey: 'miniavs', srcId: 'dicebear-ccby', count: 12 },
  ];
  const items = [];
  for (const st of STYLES) {
    assertLockedNpmPackage(st.pkg, expectedVersions[st.srcId]);
    const mod = require(st.pkg);
    const seeds = SEEDS.slice(0, st.count);
    for (const seed of seeds) {
      const svg = createAvatar(mod, { seed, size: 128 }).toString();
      items.push({
        id: `${st.srcId}:${st.styleKey}-${seed.toLowerCase()}`,
        sourceId: st.srcId,
        pak: 'illust.pak',
        assetKind: 'svg',
        rawSvg: svg,
        recolorable: false,
        category: 'characters',
        style: st.styleKey,
        conceptId: `char:${seed.toLowerCase()}`,
        koName: '',
        enName: `${slugToWords(st.styleKey)} character ${seed}`,
        tags: ['character', 'avatar', 'person', 'portrait', st.styleKey, '캐릭터', '인물', '아바타'],
      });
    }
  }
  return items;
}

export function collectNaiveIcons() {
  const items = [];
  for (const f of walkFiles(path.join(CACHE_DIR, 'naive-icons/svg'), /\.svg$/i).sort()) {
    const base = path.basename(f, '.svg');
    items.push({
      id: `naive-icons:${base}`,
      sourceId: 'naive-icons',
      pak: 'illust.pak',
      assetKind: 'svg',
      rawSvg: fs.readFileSync(f, 'utf8'),
      recolorable: false,
      category: 'hand-drawn',
      style: 'naive',
      conceptId: null,
      koName: '',
      enName: slugToWords(base),
      tags: ['hand-drawn', 'naive', 'illustration', '손그림', '일러스트', ...slugToWords(base).split(' ')],
    });
  }
  return items;
}

export function collectGitHubIllustrations() {
  const items = [];

  // 1. Pastelki
  const pRoot = path.join(CACHE_DIR, 'pastelki-assets');
  const pCat = JSON.parse(fs.readFileSync(path.join(pRoot, 'catalog.json'), 'utf8'));
  for (const row of pCat.items || []) {
    const f = path.join(pRoot, row.file || '');
    if (!fs.existsSync(f)) continue;
    const enName = row.title?.en || slugToWords(row.slug);
    items.push({
      id: `pastelki:${row.slug}`,
      sourceId: 'pastelki',
      pak: 'illust.pak',
      assetKind: 'svg',
      rawSvg: fs.readFileSync(f, 'utf8'),
      recolorable: false,
      category: 'illustration',
      style: 'pastel',
      conceptId: null,
      koName: '',
      enName,
      tags: ['illustration', 'pastel', row.color || '', ...(enName.split(/\s+/))],
      runPixelCheck: true,
    });
  }

  // 2. Illlustrations (130 SVG)
  const illRoot = path.join(CACHE_DIR, 'illlustrations/content/illlustrations');
  for (const f of walkFiles(illRoot, /\.svg$/i).sort()) {
    const base = path.basename(f, '.svg');
    items.push({
      id: `illlustrations:${base}`,
      sourceId: 'illlustrations',
      pak: 'illust.pak',
      assetKind: 'svg',
      rawSvg: fs.readFileSync(f, 'utf8'),
      recolorable: false,
      category: 'illustration',
      style: 'scene',
      conceptId: null,
      koName: '',
      enName: slugToWords(base.replace(/^\d+-/, '')),
      tags: ['illustration', 'scene', '일러스트'],
      runPixelCheck: true,
      allowOpaqueBg: true,
    });
  }

  // 3. Flowbite Illustrations (prefer light variant + 3d)
  const fbRoot = path.join(CACHE_DIR, 'flowbite-illustrations/src');
  for (const f of walkFiles(fbRoot, /\.svg$/i).sort()) {
    if (/\/dark\//i.test(f)) continue;
    const base = path.basename(f, '.svg').replace(/-light$/, '');
    items.push({
      id: `flowbite-illustrations:${base}`,
      sourceId: 'flowbite-illustrations',
      pak: 'illust.pak',
      assetKind: 'svg',
      rawSvg: fs.readFileSync(f, 'utf8'),
      recolorable: false,
      category: 'illustration',
      style: 'flat-illust',
      conceptId: null,
      koName: '',
      enName: slugToWords(base),
      tags: ['illustration', 'scene', '교육', '일러스트'],
      runPixelCheck: true,
    });
  }

  // 4. Doodle Icons & Naive Icons
  for (const f of walkFiles(path.join(CACHE_DIR, 'doodle-icons/icons'), /\.svg$/i).sort()) {
    const base = path.basename(f, '.svg');
    items.push({
      id: `doodle-icons:${base}`,
      sourceId: 'doodle-icons',
      pak: 'illust.pak',
      assetKind: 'svg',
      rawSvg: fs.readFileSync(f, 'utf8'),
      recolorable: true,
      category: 'hand-drawn',
      style: 'doodle',
      conceptId: null,
      koName: '',
      enName: slugToWords(base),
      tags: ['doodle', 'hand-drawn', '손그림', ...slugToWords(base).split(' ')],
    });
  }
  for (const c of collectNaiveIcons()) {
    items.push(c);
  }

  // 5. Kits Library (curated educational/object SVG props)
  const kitSvgs = walkFiles(path.join(CACHE_DIR, 'kits-library-assets/kits'), /\.svg$/i)
    .filter((f) => !/example-worlds|horror|weapon|zombie|grave/i.test(f))
    .sort()
    .slice(0, 350);
  for (const f of kitSvgs) {
    const kit = path.basename(path.dirname(f));
    const base = path.basename(f, '.svg');
    const slug = `${kit}-${base}`.toLowerCase().replace(/[^a-z0-9]+/g, '-');
    items.push({
      id: `kits-library:${slug}`,
      sourceId: 'kits-library',
      pak: 'illust.pak',
      assetKind: 'svg',
      rawSvg: fs.readFileSync(f, 'utf8'),
      recolorable: false,
      category: 'illustration',
      style: 'isometric',
      conceptId: null,
      koName: '',
      enName: slugToWords(base),
      tags: ['3d', 'object', slugToWords(kit)],
      runPixelCheck: true,
    });
  }

  // 6. Bioicons (STRICTLY cc-0, mit, bsd, cc-by-3.0, cc-by-4.0 ONLY; NEVER cc-by-sa!)
  const bioRoot = path.join(CACHE_DIR, 'bioicons/static/icons');
  const bioMeta = new Map();
  try {
    for (const r of JSON.parse(fs.readFileSync(path.join(bioRoot, 'icons.json'), 'utf8'))) {
      bioMeta.set(`${r.license}:${r.name}`, r);
    }
  } catch { /* ignore */ }
  const BIO_LICENSES = [
    ['cc-0', 'bioicons-cc0', 'CC0-1.0'],
    ['mit', 'bioicons-mit', 'MIT'],
    ['bsd', 'bioicons-bsd', 'BSD-3-Clause'],
    ['cc-by-3.0', 'bioicons-ccby', 'CC-BY-3.0'],
    ['cc-by-4.0', 'bioicons-ccby', 'CC-BY-4.0'],
  ];
  let bioCcByCount = 0;
  for (const [folder, srcId, spdx] of BIO_LICENSES) {
    for (const f of walkFiles(path.join(bioRoot, folder), /\.svg$/i).sort()) {
      if (srcId === 'bioicons-ccby') {
        if (bioCcByCount >= 1000) continue;
        bioCcByCount++;
      }
      const cat = path.basename(path.dirname(f));
      const base = path.basename(f, '.svg');
      const m = bioMeta.get(`${folder}:${base}`) || bioMeta.get(`${folder}:${base.replace(/_/g, ' ')}`);
      items.push({
        id: `${srcId}:${folder}-${base}`.toLowerCase().replace(/[^a-z0-9:-]+/g, '-'),
        sourceId: srcId,
        pak: 'illust.pak',
        assetKind: 'svg',
        rawSvg: fs.readFileSync(f, 'utf8'),
        recolorable: false,
        category: 'science',
        style: 'bio',
        conceptId: null,
        koName: '',
        enName: slugToWords(base),
        tags: ['science', 'biology', '과학', '생물', slugToWords(cat)],
        authorOverride: m?.author || undefined,
        spdxOverride: spdx,
      });
    }
  }

  // 7. PhyloPic CC0 curated silhouettes
  const phyloIdxPath = path.join(CACHE_DIR, 'phylopic/index.json');
  if (fs.existsSync(phyloIdxPath)) {
    for (const p of JSON.parse(fs.readFileSync(phyloIdxPath, 'utf8'))) {
      if (!/publicdomain\/zero\/1\.0|cc0/i.test(String(p.license || ''))) continue;
      const sf = path.join(CACHE_DIR, 'phylopic/svg', p.file);
      if (!fs.existsSync(sf)) continue;
      items.push({
        id: `phylopic-curated:${p.uuid}`,
        sourceId: 'phylopic-curated',
        pak: 'illust.pak',
        assetKind: 'svg',
        rawSvg: fs.readFileSync(sf, 'utf8'),
        recolorable: true,
        category: 'nature',
        style: 'silhouette',
        conceptId: null,
        koName: '',
        enName: p.title,
        tags: ['animal', 'nature', 'biology', 'silhouette', '동물', '생물'],
        authorOverride: p.attribution || undefined,
      });
    }
  }

  // 8. Kenney UI & Icons (curated PNG assets converted to 192px WebP, up to 180 items)
  const kRoot = path.join(CACHE_DIR, 'kenney');
  const kTmp = path.join(CACHE_DIR, '_tmp_kenney');
  fs.mkdirSync(kTmp, { recursive: true });
  const kFiles = walkFiles(kRoot, /\.png$/i)
    .filter((f) => /(?:^|\/)(?:icons|ui|2d\/.*\/UI|cursor|board)/i.test(f) && !/tilesheet|spritesheet|sheet|font/i.test(f))
    .sort()
    .slice(0, 180);
  for (let i = 0; i < kFiles.length; i++) {
    const f = kFiles[i];
    const parent = path.basename(path.dirname(f));
    const base = path.basename(f, '.png');
    const slug = `${parent}-${base}-${i}`.toLowerCase().replace(/[^a-z0-9]+/g, '-');
    const tmpWebp = path.join(kTmp, `${slug}.webp`);
    try {
      const pngBuf = fs.readFileSync(f);
      const origW = pngBuf.length >= 24 && pngBuf.toString('ascii', 12, 16) === 'IHDR' ? pngBuf.readUInt32BE(16) : 192;
      const origH = pngBuf.length >= 24 && pngBuf.toString('ascii', 12, 16) === 'IHDR' ? pngBuf.readUInt32BE(20) : 192;
      const ratio = Math.max(origW, origH) / Math.max(1, Math.min(origW, origH));
      if (ratio > 5.0 || origW < 16 || origH < 16) continue;
      const outW = 192;
      const outH = Math.max(1, Math.round((192 * origH) / Math.max(1, origW)));
      execFileSync('cwebp', ['-quiet', '-q', '80', '-alpha_q', '90', '-resize', '192', '0', f, '-o', tmpWebp]);
      const buf = fs.readFileSync(tmpWebp);
      fs.rmSync(tmpWebp, { force: true });
      items.push({
        id: `kenney-cc0:${slug}`,
        sourceId: 'kenney-cc0',
        pak: 'illust.pak',
        assetKind: 'webp',
        buf,
        w: outW,
        h: outH,
        recolorable: false,
        category: 'ui-game',
        style: 'game-ui',
        conceptId: null,
        koName: '',
        enName: slugToWords(base),
        tags: ['ui', 'cursor', 'board', 'game', '버튼'],
      });
    } catch { /* skip malformed png */ }
  }
  fs.rmSync(kTmp, { recursive: true, force: true });

  // 9. Excalidraw non-trademark diagram shapes
  const exLibMeta = JSON.parse(fs.readFileSync(path.join(CACHE_DIR, 'excalidraw-libraries/libraries.json'), 'utf8'));
  const EX_ALLOW_PACK_RE = /\b(?:flowchart|diagram|uml|math|geometry|chart|data|education|stick|arrow|shape|circuit|biology|chemistry|physics|speech|mindmap|ui|wireframe)\b/i;
  const EX_BLOCK_PACK_RE = /\b(?:aws|azure|gcp|google|cloud|kubernetes|docker|brand|logo|social|apple|android|microsoft|cisco|oracle|salesforce|sap|vmware|redhat|adobe|figma)\b/i;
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
        const svg = excalidrawItemToSvg(els);
        if (!svg) continue;
        const packSlug = (pack.id || pack.name || 'pack').toLowerCase().replace(/[^a-z0-9]+/g, '-');
        const itemTitle = libItems[i]?.name || `${pack.name} ${i + 1}`;
        items.push({
          id: `excalidraw-diagrams:${packSlug}-${i + 1}`,
          sourceId: 'excalidraw-diagrams',
          pak: 'illust.pak',
          assetKind: 'svg',
          rawSvg: svg,
          recolorable: false,
          category: 'diagrams',
          style: 'sketch',
          conceptId: null,
          koName: '',
          enName: slugToWords(itemTitle),
          tags: ['diagram', 'flowchart', '다이어그램', '도식', ...slugToWords(pack.name).split(' ')],
        });
      }
    } catch { /* skip malformed */ }
  }

  return items;
}

function roughOpsToPathD(ops) {
  let d = '';
  for (const op of ops || []) {
    const a = op.data;
    if (op.op === 'move') d += `M${a[0].toFixed(1)} ${a[1].toFixed(1)} `;
    else if (op.op === 'lineTo') d += `L${a[0].toFixed(1)} ${a[1].toFixed(1)} `;
    else if (op.op === 'bcurveTo') {
      d += `C${a[0].toFixed(1)} ${a[1].toFixed(1)},${a[2].toFixed(1)} ${a[3].toFixed(1)},${a[4].toFixed(1)} ${a[5].toFixed(1)} `;
    }
  }
  return d.trim();
}

function roughDrawableToSvg(drawable, stroke, fill, sw) {
  const parts = [];
  for (const set of drawable?.sets || []) {
    const d = roughOpsToPathD(set.ops);
    if (!d) continue;
    if (set.type === 'fillPath') {
      parts.push(`<path d="${d}" fill="${fill}" stroke="none"/>`);
    } else if (set.type === 'fillSketch') {
      parts.push(`<path d="${d}" fill="none" stroke="${fill}" stroke-width="${Math.max(1, sw * 0.6).toFixed(1)}" stroke-linecap="round"/>`);
    } else {
      parts.push(`<path d="${d}" fill="none" stroke="${stroke}" stroke-width="${sw}" stroke-linecap="round" stroke-linejoin="round"/>`);
    }
  }
  return parts;
}

export function excalidrawItemToSvg(elements, seedBase = 1) {
  let minX = Infinity, minY = Infinity, maxX = -Infinity, maxY = -Infinity;
  const primitives = [];
  let seq = 0;
  for (const el of elements) {
    if (!el || el.isDeleted) continue;
    seq += 1;
    const x = Number(el.x) || 0;
    const y = Number(el.y) || 0;
    const w = Number(el.width) || 0;
    const h = Number(el.height) || 0;
    const stroke = el.strokeColor && el.strokeColor !== 'transparent' ? el.strokeColor : '#1e293b';
    const fill = el.backgroundColor && el.backgroundColor !== 'transparent' ? el.backgroundColor : 'none';
    const sw = Math.max(1, Number(el.strokeWidth) || 2);
    const seed = Math.abs((Number(el.seed) || 0) || (seedBase * 131 + seq * 37)) % 100_000 + 1;
    const roughOpts = {
      seed,
      roughness: Math.max(0.9, Math.min(1.6, Number(el.roughness) || 1.25)),
      bowing: 1.0,
      strokeWidth: sw,
      ...(fill !== 'none' ? { fill, fillStyle: 'solid' } : {}),
    };

    if (el.type === 'rectangle' || el.type === 'diamond') {
      if (Math.abs(w) < 1 && Math.abs(h) < 1) continue;
      minX = Math.min(minX, x, x + w); minY = Math.min(minY, y, y + h);
      maxX = Math.max(maxX, x, x + w); maxY = Math.max(maxY, y, y + h);
      const drawable = el.type === 'rectangle'
        ? roughGen.rectangle(x, y, w, h, roughOpts)
        : roughGen.polygon([[x + w / 2, y], [x + w, y + h / 2], [x + w / 2, y + h], [x, y + h / 2]], roughOpts);
      primitives.push(...roughDrawableToSvg(drawable, stroke, fill, sw));
    } else if (el.type === 'ellipse') {
      if (Math.abs(w) < 1 && Math.abs(h) < 1) continue;
      minX = Math.min(minX, x, x + w); minY = Math.min(minY, y, y + h);
      maxX = Math.max(maxX, x, x + w); maxY = Math.max(maxY, y, y + h);
      const drawable = roughGen.ellipse(x + w / 2, y + h / 2, Math.max(2, Math.abs(w)), Math.max(2, Math.abs(h)), roughOpts);
      primitives.push(...roughDrawableToSvg(drawable, stroke, fill, sw));
    } else if ((el.type === 'line' || el.type === 'arrow' || el.type === 'freedraw') && Array.isArray(el.points) && el.points.length >= 2) {
      const absPts = el.points.map(([px, py]) => {
        const ax = x + px, ay = y + py;
        minX = Math.min(minX, ax); minY = Math.min(minY, ay);
        maxX = Math.max(maxX, ax); maxY = Math.max(maxY, ay);
        return [ax, ay];
      });
      if (el.type === 'freedraw') {
        const pts = absPts.map(([ax, ay]) => `${ax.toFixed(1)},${ay.toFixed(1)}`);
        primitives.push(`<polyline points="${pts.join(' ')}" fill="none" stroke="${stroke}" stroke-width="${sw}" stroke-linecap="round" stroke-linejoin="round"/>`);
      } else {
        const lineOpts = { seed, roughness: 1.15, bowing: 1.0, strokeWidth: sw };
        const drawable = absPts.length === 2
          ? roughGen.line(absPts[0][0], absPts[0][1], absPts[1][0], absPts[1][1], lineOpts)
          : roughGen.linearPath(absPts, lineOpts);
        primitives.push(...roughDrawableToSvg(drawable, stroke, 'none', sw));
        if (el.type === 'arrow' && el.endArrowhead !== null) {
          const [p0, p1] = [absPts[absPts.length - 2], absPts[absPts.length - 1]];
          const ang = Math.atan2(p1[1] - p0[1], p1[0] - p0[0]);
          const segLen = Math.hypot(p1[0] - p0[0], p1[1] - p0[1]);
          const headLen = Math.max(7, Math.min(16, segLen * 0.35));
          for (const side of [-0.45, 0.45]) {
            const hx = p1[0] - Math.cos(ang + side) * headLen;
            const hy = p1[1] - Math.sin(ang + side) * headLen;
            minX = Math.min(minX, hx); minY = Math.min(minY, hy);
            maxX = Math.max(maxX, hx); maxY = Math.max(maxY, hy);
            const hd = roughGen.line(p1[0], p1[1], hx, hy, { seed: seed + 7, roughness: 0.9, strokeWidth: sw });
            primitives.push(...roughDrawableToSvg(hd, stroke, 'none', sw));
          }
        }
      }
    }
  }
  if (!primitives.length || !Number.isFinite(minX)) return null;
  const pad = 10;
  const vw = Math.max(24, maxX - minX + pad * 2);
  const vh = Math.max(24, maxY - minY + pad * 2);
  if (vw / vh > 4.5 || vh / vw > 4.5) return null;
  return `<svg xmlns="http://www.w3.org/2000/svg" viewBox="${(minX - pad).toFixed(1)} ${(minY - pad).toFixed(1)} ${vw.toFixed(1)} ${vh.toFixed(1)}" width="${Math.round(vw)}" height="${Math.round(vh)}">${primitives.join('')}</svg>`;
}

export function buildGameIconsAuthorMap() {
  const map = new Map();
  const root = path.join(CACHE_DIR, 'game-icons');
  if (!fs.existsSync(root)) return map;
  for (const authorEnt of fs.readdirSync(root, { withFileTypes: true })) {
    if (!authorEnt.isDirectory() || authorEnt.name.startsWith('.')) continue;
    const authorDir = path.join(root, authorEnt.name);
    for (const f of fs.readdirSync(authorDir)) {
      if (f.endsWith('.svg')) {
        map.set(path.basename(f, '.svg'), authorEnt.name);
      }
    }
  }
  return map;
}
