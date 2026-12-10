// Phase B 신규 원천 수집기(16개 그룹 · 26개 sourceId) 및 엄격한 중복·화이트리스트 게이트.
import fs from 'node:fs';
import { createRequire } from 'node:module';
import os from 'node:os';
import path from 'node:path';
import { pathToFileURL } from 'node:url';
import { labelKey } from './label-key.mjs';

export const TOOLS_DIR = process.env.ELEMENTS_TOOLS_DIR || path.join(os.tmpdir(), 'shookshok-elements-tools');
export const CACHE_DIR = process.env.ELEMENTS_CACHE_DIR || path.join(os.tmpdir(), 'shookshok-elements-cache');

const require = createRequire(path.join(TOOLS_DIR, 'package.json'));
const React = require('react');
const ReactDOMServer = require('react-dom/server');
const OpenDoodles = require('react-open-doodles');

function humanizeSlug(slug) {
  return String(slug)
    .replace(/([a-z0-9])([A-Z])/g, '$1 $2')
    .replace(/[-_]+/g, ' ')
    .replace(/\s+/g, ' ')
    .trim()
    .toLowerCase();
}

function toKebab(s) {
  return String(s)
    .replace(/([a-z0-9])([A-Z])/g, '$1-$2')
    .replace(/[^a-zA-Z0-9]+/g, '-')
    .replace(/^-|-$/g, '')
    .toLowerCase();
}

function loadIconify(pkgName) {
  const pkgPath = path.join(TOOLS_DIR, 'node_modules', pkgName, 'icons.json');
  return JSON.parse(fs.readFileSync(pkgPath, 'utf8'));
}

function iconifyBodyToSvg(data, name, icon) {
  const w = icon.width ?? data.width ?? 24;
  const h = icon.height ?? data.height ?? 24;
  return `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 ${w} ${h}" width="${w}" height="${h}">${icon.body}</svg>`;
}

// ── 1. Open Peeps 전신·착석·발표 캐릭터 36종 ─────────────────────────────────────

const HEAD_OFFSETS = {
  Bald: [50, 20],
  BangsTwo: [20, 0],
  BantuKnots: [30, 0],
  Bear: [20, 0],
  Bun: [-20, -30],
  Beanie: [20, 0],
  BunClip: [20, -70],
  BunKnots: [10, -30],
  BunTwo: [-50, -90],
  ColorMedium: [30, 0],
  CornrowsLight: [-15, 0],
  DreadsTwo: [0, -15],
  FlatTop: [50, 0],
  FlatTopLong: [50, 0],
  GrayShort: [40, 0],
  HatHip: [-30, 0],
  Hijab: [50, 20],
  LongAfro: [-100, -130],
  LongBangs: [-25, 0],
  LongCurly: [-50, -40],
  LongHair: [-50, 0],
  MediumBangs: [-50, 0],
  MediumBangsColor: [-20, 0],
  MediumBangsOne: [40, 10],
  MediumOne: [40, 10],
  MediumStraight: [40, 0],
  MediumTwo: [-20, 0],
  Mohawk: [40, 0],
  MohawkKnots: [40, 0],
  NoHairThree: [30, 0],
  NoHairTwo: [30, 0],
  Pomp: [40, 0],
  Shaved: [40, 0],
  ShavedOne: [40, 0],
  ShavedThree: [10, -20],
  ShortFive: [40, -10],
  ShortFour: [40, -10],
  ShortOne: [40, -10],
  ShortThree: [40, 0],
  ShortTwo: [40, 0],
  Turban: [40, 0],
  Twists: [40, 0],
  TwistsTwo: [40, 0],
  Wavy: [40, 0],
};

function computeSvgPathBounds(html, offsetX = 0, offsetY = 0) {
  let minX = Infinity;
  let minY = Infinity;
  let maxX = -Infinity;
  let maxY = -Infinity;
  for (const m of html.matchAll(/\bd=["']([^"']+)["']/g)) {
    const nums = m[1].match(/-?\d+(?:\.\d+)?/g);
    if (!nums) continue;
    for (let i = 0; i + 1 < nums.length; i += 2) {
      const x = Number(nums[i]) + offsetX;
      const y = Number(nums[i + 1]) + offsetY;
      if (!Number.isFinite(x) || !Number.isFinite(y)) continue;
      if (x < minX) minX = x;
      if (y < minY) minY = y;
      if (x > maxX) maxX = x;
      if (y > maxY) maxY = y;
    }
  }
  return { minX, minY, maxX, maxY };
}

function findNeckAnchor(bodyHtml, sentinelSkin) {
  let best = { minY: Infinity, neckCx: 735 };
  for (const m of bodyHtml.matchAll(/<path\b([^>]+)>/g)) {
    const attrs = m[1];
    if (!attrs.includes(sentinelSkin)) continue;
    const dm = /\bd=["']([^"']+)["']/.exec(attrs);
    if (!dm) continue;
    const nums = dm[1].match(/-?\d+(?:\.\d+)?/g)?.map(Number) || [];
    let minY = Infinity;
    for (let i = 1; i < nums.length; i += 2) {
      if (nums[i] < minY) minY = nums[i];
    }
    const topXs = [];
    for (let i = 0; i + 1 < nums.length; i += 2) {
      if (nums[i + 1] <= minY + 55) topXs.push(nums[i]);
    }
    if (minY < best.minY && topXs.length) {
      best = {
        minY,
        neckCx: topXs.reduce((a, b) => a + b, 0) / topXs.length,
      };
    }
  }
  return best;
}

export async function collectOpenPeepsFull() {
  const base = path.join(TOOLS_DIR, 'node_modules/@opeepsfun/open-peeps/build');
  const importPart = async (rel) => {
    const mod = await import(pathToFileURL(path.join(base, rel)).href);
    return mod.default;
  };

  const heads = [
    'ShortOne', 'LongHair', 'Afro', 'MediumBangs', 'Bun', 'ShortTwo', 'Wavy', 'Beanie',
    'MediumStraight', 'LongCurly', 'BunKnots', 'ShortThree', 'Bangs', 'FlatTop', 'LongBangs',
    'Pomp', 'GrayShort', 'MediumOne', 'ShortFour', 'BangsTwo', 'ColorMedium', 'Turban',
    'Hijab', 'MediumTwo', 'ShortFive', 'HatHip', 'BantuKnots', 'ColorBun', 'Twists',
    'BunTwo', 'FlatTopLong', 'MediumBangsOne', 'Shaved', 'Cornrows', 'MediumThree', 'TwistsTwo',
  ];
  const faces = [
    'Smile', 'BigSmile', 'Cute', 'Calm', 'Cheeky', 'LoveGrinTeeth',
    'Driven', 'Awe', 'Explaining', 'SmileLOL', 'SmileTeeth', 'EatingHappy',
  ];
  const skinTones = ['#F5CFA0', '#E8B892', '#D08B5B', '#AE5D29', '#F8D9C6'];
  const palette = ['#4A90E2', '#FF9F43', '#2ECC71', '#A55EEA', '#FF6B6B', '#00B894', '#FD79A8', '#FECA57'];

  const standingFiles = fs
    .readdirSync(path.join(base, 'body/standing'))
    .filter((f) => f.endsWith('.js') && f !== 'index.js')
    .sort();
  const sittingFiles = fs
    .readdirSync(path.join(base, 'body/sitting'))
    .filter((f) => f.endsWith('.js') && f !== 'index.js')
    .sort();
  const effigyBonus = ['Explaining.js', 'Computer.js'];

  const specs = [
    ...standingFiles.map((f) => ({ kind: 'standing', file: f })),
    ...sittingFiles.map((f) => ({ kind: 'sitting', file: f })),
    ...effigyBonus.map((f) => ({ kind: 'effigy', file: f })),
  ];

  const items = [];
  for (let i = 0; i < specs.length; i++) {
    const sp = specs[i];
    const name = sp.file.replace(/\.js$/, '');
    const headName = heads[i % heads.length];
    const faceName = faces[i % faces.length];
    const skin = skinTones[i % skinTones.length];
    const topCol = palette[i % palette.length];
    const jacketCol = palette[(i + 3) % palette.length];
    const pantsCol = '#334155';

    const BodyComp = await importPart(`body/${sp.kind}/${sp.file}`);
    const HeadComp = await importPart(`head/${headName}.js`);
    const FaceComp = await importPart(`face/${faceName}.js`);
    let AccComp = null;
    if (i % 5 === 1) AccComp = await importPart('accessory/Glasses.js');
    else if (i % 7 === 3) AccComp = await importPart('accessory/GlassesTwo.js');

    const headInner = ReactDOMServer.renderToStaticMarkup(
      React.createElement(HeadComp, { fill: '#1E293B', hairColor: '#2D3436' }),
    );
    const faceInner = ReactDOMServer.renderToStaticMarkup(
      React.createElement(FaceComp, { fill: '#1E293B' }),
    );
    const accInner = AccComp
      ? ReactDOMServer.renderToStaticMarkup(React.createElement(AccComp, { fill: '#1E293B' }))
      : '';

    const [hxOff, hyOff] = HEAD_OFFSETS[headName] || [0, 0];
    const renderHeadMarkup = (tx, ty) =>
      `<g transform="translate(${Math.round(tx)} ${Math.round(ty)})">`
      + `<g transform="translate(${hxOff} ${hyOff})">${headInner}</g>`
      + `<g transform="translate(189 176)">${faceInner}</g>`
      + (accInner ? `<g transform="translate(77 231)">${accInner}</g>` : '')
      + `</g>`;

    let svgMarkup = '';
    if (sp.kind === 'effigy') {
      const bodyInner = ReactDOMServer.renderToStaticMarkup(
        React.createElement(BodyComp, {
          skinColor: skin,
          topColor: topCol,
          jacketColor: jacketCol,
          outlineColor: '#1E293B',
        }),
      );
      const bBox = computeSvgPathBounds(bodyInner, 147, 639);
      const hBox = computeSvgPathBounds(headInner, 342 + hxOff, 190 + hyOff);
      const minX = Math.min(bBox.minX, hBox.minX) - 36;
      const minY = Math.min(bBox.minY, hBox.minY) - 36;
      const maxX = Math.max(bBox.maxX, hBox.maxX) + 36;
      const maxY = Math.max(bBox.maxY, hBox.maxY) + 36;
      const w = Math.max(200, Math.round(maxX - minX));
      const h = Math.max(200, Math.round(maxY - minY));
      svgMarkup = `<svg xmlns="http://www.w3.org/2000/svg" viewBox="${Math.round(minX)} ${Math.round(minY)} ${w} ${h}" width="${w}" height="${h}">`
        + `<g transform="translate(147 639)">${bodyInner}</g>`
        + renderHeadMarkup(342, 190)
        + `</svg>`;
    } else {
      const sentinelHtml = ReactDOMServer.renderToStaticMarkup(
        React.createElement(BodyComp, { skinColor: '#DEAD01' }),
      );
      const anchor = findNeckAnchor(sentinelHtml, '#DEAD01');
      const bodyInner = ReactDOMServer.renderToStaticMarkup(
        React.createElement(BodyComp, {
          skinColor: skin,
          topColor: topCol,
          jacketColor: jacketCol,
          pantsColor: pantsCol,
          shoesColor: '#F8FAFC',
          outlineColor: '#1E293B',
        }),
      );
      const headTx = anchor.neckCx - 375;
      const headTy = anchor.minY - 472;
      const bBox = computeSvgPathBounds(bodyInner, 0, 0);
      const hBox = computeSvgPathBounds(headInner, headTx + hxOff, headTy + hyOff);
      const minX = Math.min(bBox.minX, hBox.minX) - 48;
      const minY = Math.min(bBox.minY, hBox.minY) - 48;
      const maxX = Math.max(bBox.maxX, hBox.maxX) + 48;
      const maxY = Math.max(bBox.maxY, hBox.maxY) + 48;
      const w = Math.max(200, Math.round(maxX - minX));
      const h = Math.max(200, Math.round(maxY - minY));
      svgMarkup = `<svg xmlns="http://www.w3.org/2000/svg" viewBox="${Math.round(minX)} ${Math.round(minY)} ${w} ${h}" width="${w}" height="${h}">`
        + bodyInner
        + renderHeadMarkup(headTx, headTy)
        + `</svg>`;
    }

    const slug = `${sp.kind}-${toKebab(name)}`.replace(/-color(?=-|$)/g, '');
    items.push({
      id: `open-peeps-full:${slug}`,
      sourceId: 'open-peeps-full',
      enName: `${sp.kind} ${humanizeSlug(name).replace(/\bcolor\b/g, '').replace(/\s+/g, ' ').trim()}`,
      tags: ['character', 'person', sp.kind, 'open peeps'],
      category: 'characters',
      style: 'hand-drawn',
      quality: 96,
      wantRecolorable: false,
      rawSvg: svgMarkup,
    });
  }
  return items;
}

// ── 2. Open Doodles 32종 ──────────────────────────────────────────────────────────

export function collectOpenDoodles() {
  const palette = ['#FF6B6B', '#4ECDC4', '#FFBE0B', '#3A86FF', '#8338EC', '#FB5607'];
  const names = Object.keys(OpenDoodles).filter((k) => k.endsWith('Doodle') && k !== 'BikiniDoodle').sort();
  const items = [];
  for (let i = 0; i < names.length; i++) {
    const compName = names[i];
    const Comp = OpenDoodles[compName];
    const svg = ReactDOMServer.renderToStaticMarkup(
      React.createElement(Comp, { ink: '#1f2328', accent: palette[i % palette.length] }),
    );
    const slug = toKebab(compName.replace(/Doodle$/, ''));
    items.push({
      id: `open-doodles:${slug}`,
      sourceId: 'open-doodles',
      enName: humanizeSlug(slug),
      tags: ['doodle', 'character', 'person', 'illustration'],
      category: 'characters',
      style: 'doodle',
      quality: 96,
      wantRecolorable: false,
      rasterizeComplex: true,
      rasterizeThresholdBytes: 45_000,
      rasterWidth: 256,
      rawSvg: svg,
    });
  }
  return items;
}

// ── 3. Humaaans 36종 ─────────────────────────────────────────────────────────────

export function collectHumaaans() {
  const dir = path.join(CACHE_DIR, 'humaaans/Flat Assets/Humaaans');
  const sceneDir = path.join(CACHE_DIR, 'humaaans/Flat Assets/Single Pieces/Scene');
  const items = [];

  for (const file of fs.readdirSync(dir).filter((f) => f.endsWith('.svg')).sort()) {
    const slug = file.replace(/\.svg$/, '').toLowerCase();
    items.push({
      id: `humaaans:${slug}`,
      sourceId: 'humaaans',
      enName: `person ${humanizeSlug(slug)}`,
      tags: ['character', 'person', slug.startsWith('sitting') ? 'sitting' : 'standing'],
      category: 'characters',
      style: 'flat-illust',
      quality: 95,
      wantRecolorable: false,
      rawSvg: fs.readFileSync(path.join(dir, file), 'utf8'),
    });
  }
  for (const file of fs.readdirSync(sceneDir).filter((f) => f.endsWith('.svg')).sort()) {
    const slug = `scene-${file.replace(/\.svg$/, '').toLowerCase()}`;
    items.push({
      id: `humaaans:${slug}`,
      sourceId: 'humaaans',
      enName: humanizeSlug(slug),
      tags: ['scene', 'illustration', 'background'],
      category: 'illustration',
      style: 'flat-illust',
      quality: 95,
      wantRecolorable: false,
      rawSvg: fs.readFileSync(path.join(sceneDir, file), 'utf8'),
    });
  }
  return items;
}

// ── 4. Gravity UI Illustrations 21종 ─────────────────────────────────────────────

export function collectGravityIllustrations() {
  const dir = path.join(CACHE_DIR, 'gravity-illustrations/svgs');
  const files = fs.readdirSync(dir).filter((f) => f.endsWith('-light.svg')).sort();
  return files.map((file) => {
    const slug = file.replace(/-light\.svg$/, '').toLowerCase();
    return {
      id: `gravity-illustrations:${slug}`,
      sourceId: 'gravity-illustrations',
      enName: humanizeSlug(slug),
      tags: ['illustration', 'spot', 'modern'],
      category: 'illustration',
      style: 'flat-illust',
      quality: 94,
      wantRecolorable: false,
      rawSvg: fs.readFileSync(path.join(dir, file), 'utf8'),
    };
  });
}

// ── 5. Pajamas Illustrations 40종 ────────────────────────────────────────────────

const PAJAMAS_FILES = [
  'add-user-sm.svg',
  'catalog-sm.svg',
  'chart-bar-sm.svg',
  'chat-sm.svg',
  'cloud-check-sm.svg',
  'cloud-user-sm.svg',
  'empty-todos-all-done-md.svg',
  'empty-todos-md.svg',
  'group-new.svg',
  'milestone-sm.svg',
  'package-sm.svg',
  'purchase-success-md.svg',
  'rocket-launch-md.svg',
  'schedule-md.svg',
  'search-sm.svg',
  'secure-sm.svg',
  'service-desk-sm.svg',
  'status/status-alert-md.svg',
  'status/status-fail-md.svg',
  'status/status-new-md.svg',
  'status/status-nothing-md.svg',
  'status/status-settings-md.svg',
  'status/status-success-md.svg',
  'success-sm.svg',
  'train-sm.svg',
  'empty-state/empty-access-md.svg',
  'empty-state/empty-activity-md.svg',
  'empty-state/empty-catalog-md.svg',
  'empty-state/empty-chart-md.svg',
  'empty-state/empty-cloud-md.svg',
  'empty-state/empty-friends-md.svg',
  'empty-state/empty-geo-md.svg',
  'empty-state/empty-groups-md.svg',
  'empty-state/empty-key-md.svg',
  'empty-state/empty-labels-starred-md.svg',
  'empty-state/empty-piechart-md.svg',
  'empty-state/empty-private-md.svg',
  'empty-state/empty-radar-md.svg',
  'empty-state/empty-schedule-md.svg',
  'empty-state/empty-search-md.svg',
];

export function collectPajamasIllustrations() {
  const base = path.join(CACHE_DIR, 'gitlab-svgs/illustrations');
  const items = [];
  for (const rel of PAJAMAS_FILES) {
    const full = path.join(base, rel);
    if (!fs.existsSync(full)) throw new Error(`pajamas 파일 누락: ${rel}`);
    const slug = path.basename(rel, '.svg').replace(/-(?:sm|md|lg)$/, '').toLowerCase();
    const rawSvg = fs.readFileSync(full, 'utf8')
      .replace(/var\([^,)]+,\s*([^)]+)\)/g, (_, fb) => fb.trim())
      .replace(/#([0-9a-fA-F]{6})ff\b/gi, '#$1');
    items.push({
      id: `pajamas-illustrations:${slug}`,
      sourceId: 'pajamas-illustrations',
      enName: humanizeSlug(slug),
      tags: ['illustration', 'spot', 'pastel'],
      category: 'illustration',
      style: 'flat-illust',
      quality: 93,
      wantRecolorable: false,
      rawSvg,
    });
  }
  return items;
}

// ── 6. Matita Icons 연필 스케치 ──────────────────────────────────────────────────

const MATITA_SKIP = new Set([
  'matita', 'x', 'plus', 'minus', 'hash', 'at-sign', 'slash', 'bold', 'italic', 'underline',
  'type', 'code', 'braces', 'terminal', 'square-terminal', 'bot', 'command',
  'git-commit', 'git-commit-vertical', 'git-merge', 'git-pull-request', 'git-branch',
  'gluten-free', 'pork-free', 'vegan',
  'alpha', 'alpha-capital', 'beta', 'beta-capital', 'chi', 'chi-capital',
  'delta', 'delta-capital', 'epsilon', 'epsilon-capital', 'eta', 'eta-capital',
  'gamma', 'gamma-capital', 'iota', 'iota-capital', 'kappa', 'kappa-capital',
  'lambda', 'lambda-capital', 'mu', 'mu-capital', 'nu', 'nu-capital',
  'omega', 'omega-capital', 'omicron', 'omicron-capital', 'phi', 'phi-capital',
  'pi', 'pi-capital', 'psi', 'psi-capital', 'rho', 'rho-capital',
  'sigma', 'sigma-capital', 'tau', 'tau-capital', 'theta', 'theta-capital',
  'upsilon', 'upsilon-capital', 'xi', 'xi-capital', 'zeta', 'zeta-capital',
]);

export async function collectMatitaIcons() {
  const matitaDir = path.join(CACHE_DIR, 'matita-icons/src');
  const { DEFS, drawIcon } = await import(pathToFileURL(path.join(matitaDir, 'sketchify.js')).href);
  const { toSvgInner } = await import(pathToFileURL(path.join(matitaDir, 'render.js')).href);

  const items = [];
  for (const name of Object.keys(DEFS)) {
    if (MATITA_SKIP.has(name)) continue;
    const icon = drawIcon(name);
    const inner = toSvgInner(icon, { strokeWidth: 1.7, pencil: true, rough: 0.4 });
    const rawSvg = `<svg xmlns="http://www.w3.org/2000/svg" viewBox="-2 -2 28 28" width="28" height="28" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round">${inner}</svg>`;
    items.push({
      id: `matita-icons:${name}`,
      sourceId: 'matita-icons',
      enName: humanizeSlug(name),
      tags: ['pencil', 'hand-drawn', 'doodle'],
      category: 'hand-drawn',
      style: 'sketch',
      quality: 92,
      wantRecolorable: true,
      rawSvg,
    });
  }
  return items;
}

// ── 7~10. Iconito · Glyphs Poly · Marketeq · Pepicons Print ──────────────────────

export function collectIconitoFood() {
  const data = loadIconify('@iconify-json/iconito');
  return Object.entries(data.icons).map(([slug, icon]) => ({
    id: `iconito-food:${slug}`,
    sourceId: 'iconito-food',
    enName: humanizeSlug(slug),
    tags: ['food', 'drink', 'illustration'],
    category: 'nature',
    style: 'color',
    quality: 94,
    wantRecolorable: false,
    rawSvg: iconifyBodyToSvg(data, slug, icon),
  }));
}

const GLYPHS_TEXT_OR_SYM = /^(?:[a-z0-9]|ampersand|asterisk|at-sign|backslash|braces|brackets|comma|dash|divide|dollar|dot|equal|exclamation|greater-than|hashtag|hyphen|less-than|minus|parentheses|percent|period|plus|question|quotes|semicolon|slash|tilde|underscore)(?:-\d+)?$/;

const GLYPHS_NOISE_RE = /^(?:align|angle|border|caret|chevron|ellipsis|distribute|flip|box-layout|comment-(?:asterisk|remove)|globe-(?:africa|americas|asia|east|europe|north|oceania|south)|globe-stand-(?:east|middle)|eye-1-slash|cross-christian|center-focus)/;

export function collectGlyphsPoly() {
  const data = loadIconify('@iconify-json/glyphs-poly');
  const seenBase = new Set();
  const items = [];
  for (const slug of Object.keys(data.icons).sort()) {
    if (GLYPHS_TEXT_OR_SYM.test(slug) || GLYPHS_NOISE_RE.test(slug)) continue;
    if (/-(alt|line-end|line-start|bracket-end|bracket-start|\d+)$/.test(slug)) continue;
    const base = slug.replace(/-\d+$/, '');
    if (seenBase.has(base)) continue;
    seenBase.add(base);
    items.push({
      id: `glyphs-poly:${slug}`,
      sourceId: 'glyphs-poly',
      enName: humanizeSlug(slug),
      tags: ['poly', 'geometric'],
      category: 'graphics',
      style: 'color',
      quality: 90,
      wantRecolorable: false,
      rawSvg: iconifyBodyToSvg(data, slug, data.icons[slug]),
    });
  }
  return items;
}

const MARKETEQ_NOISE_RE = /(?:-(?:alt|left|right)$|scroll-bar|sign-(?:square|circle)|allert|contrass|couldron|hastag|lattern|bikecycle|handphone|compact-disk-disable|floppy-disk-alert|cart-(?:add|remove)|date-alt|done-collection|delete-collection|add-collection|add-playlist)/i;

export function collectMarketeq() {
  const data = loadIconify('@iconify-json/marketeq');
  const items = [];
  for (const slug of Object.keys(data.icons).sort()) {
    if (/^(?:2k|4k|8k|hd|sd|3d|ui|ux|ai|vr|ar)(?:-\d+)?$/i.test(slug)) continue;
    if (/-\d+$/.test(slug) || MARKETEQ_NOISE_RE.test(slug)) continue;
    items.push({
      id: `marketeq:${slug}`,
      sourceId: 'marketeq',
      enName: humanizeSlug(slug),
      tags: ['pastel', 'presentation', 'graphics'],
      category: 'graphics',
      style: 'pastel',
      quality: 91,
      wantRecolorable: false,
      rawSvg: iconifyBodyToSvg(data, slug, data.icons[slug]),
    });
  }
  return items;
}

export function collectPepiconsPrint() {
  const data = loadIconify('@iconify-json/pepicons-print');
  const items = [];
  for (const slug of Object.keys(data.icons).sort()) {
    if (/-(circle|filled|off)$/.test(slug)) continue;
    if (/^(?:letter|number|digit)-/.test(slug)) continue;
    items.push({
      id: `pepicons-print:${slug}`,
      sourceId: 'pepicons-print',
      enName: humanizeSlug(slug),
      tags: ['print', 'retro', 'offset'],
      category: 'graphics',
      style: 'print',
      quality: 91,
      wantRecolorable: true,
      rawSvg: iconifyBodyToSvg(data, slug, data.icons[slug]),
    });
  }
  return items;
}

// ── 11. Withicons 9개 테마 엄선 화이트리스트 ──────────────────────────────────────

export const WITHICONS_CURATED_SLUGS = {
  'withicons-clay': [
    'apple', 'atom', 'award', 'backpack', 'bell', 'book', 'book-open', 'bookmark', 'brain', 'calculator',
    'calendar', 'camera', 'clipboard-pen', 'clock', 'compass', 'crown', 'dices', 'dumbbell', 'eraser', 'flag',
    'flame', 'flask-conical', 'flower', 'folder-open', 'gem', 'gift', 'globe', 'graduation-cap', 'guitar', 'headphones',
    'heart', 'hourglass', 'key', 'lamp', 'leaf', 'lightbulb', 'lock', 'magnet', 'map', 'medal',
    'megaphone', 'microscope', 'moon', 'mountain', 'music-note', 'notebook-pen', 'palette', 'paperclip', 'pencil', 'pencil-ruler',
    'pin', 'pizza', 'potted-plant', 'rocket', 'ruler', 'scale', 'scissors', 'shield-check', 'sparkles', 'star',
    'stethoscope', 'sun', 'target', 'telescope', 'thermometer', 'thumbs-up', 'timer', 'trophy', 'umbrella', 'wand-sparkles',
  ],
  'withicons-soft3d': [
    'alarm-clock', 'anchor', 'banana', 'battery-charging', 'bike', 'binoculars', 'bird', 'briefcase', 'bug', 'building-2',
    'bus', 'cake', 'car', 'carrot', 'cat', 'chart-bar', 'chart-pie', 'cherry', 'cloud-sun', 'coffee',
    'coins', 'cookie', 'croissant', 'cup-soda', 'dog', 'donut', 'door-open', 'droplet', 'egg', 'fish',
    'flag-checkered', 'folder-tree', 'footprints', 'gamepad', 'glasses', 'grape', 'hammer', 'hand-heart', 'home', 'ice-cream',
    'kite', 'laptop', 'luggage', 'mail', 'map-pin', 'milk', 'music-2', 'paintbrush', 'piano', 'printer',
    'rainbow', 'sailboat', 'sandwich', 'school', 'ship', 'shopping-bag', 'smile', 'snowflake', 'speaker', 'train',
  ],
  'withicons-pastel': [
    'address-book', 'alarm-clock-check', 'avatar-penguin', 'balloon', 'bell-ring', 'bird', 'book-marked', 'book-open-check',
    'book-open-text', 'bookmark-check', 'burger', 'butterfly', 'cactus', 'cake', 'calendar-days', 'calendar-heart',
    'candy', 'cat', 'chart-donut', 'choco-strawberry', 'clipboard-check', 'clock-check', 'cloud-moon', 'cloud-rain',
    'cloud-snow', 'cloud-sun-rain', 'clover', 'coffee', 'cookie', 'crown', 'cup-soda', 'dog',
    'feather', 'film', 'fish', 'flower', 'gift-stack', 'headphones', 'heart-balloon', 'highlighter',
    'image-sparkles', 'list-music', 'mail-open', 'mic-vocal', 'milk', 'moon-star', 'north-star', 'notebook',
    'palm-tree', 'rabbit', 'rainbow', 'rose', 'smile-plus', 'sparkles', 'stamp', 'sun-moon',
    'sunrise', 'sunset', 'teapot', 'teddy-bear', 'ticket', 'trees', 'wind', 'zap',
    'avatar-bear', 'avatar-bunny', 'avatar-cat', 'banana', 'cherry', 'pizza',
  ],
  'withicons-kawaii': [
    'avatar-alien', 'avatar-baby', 'avatar-bear', 'avatar-boy', 'avatar-bunny', 'avatar-cat', 'avatar-dino',
    'avatar-dog', 'avatar-fox', 'avatar-frog', 'avatar-ghost', 'avatar-girl', 'avatar-koala', 'avatar-man',
    'avatar-man-afro', 'avatar-man-beard', 'avatar-man-cap', 'avatar-man-turban', 'avatar-monster', 'avatar-monster-fluffy',
    'avatar-older-man', 'avatar-older-woman', 'avatar-owl', 'avatar-panda', 'avatar-penguin', 'avatar-person',
    'avatar-person-glasses', 'avatar-person-headphones', 'avatar-person-wheelchair', 'avatar-robot', 'avatar-teen',
    'avatar-tiger', 'avatar-unicorn', 'avatar-woman', 'avatar-woman-bob', 'avatar-woman-braids', 'avatar-woman-bun',
    'avatar-woman-curly', 'avatar-woman-hijab', 'banana', 'black-cat', 'book-open-check', 'burger', 'cake',
    'candy', 'candy-cane', 'cat', 'certificate', 'cherry', 'choco-strawberry', 'cloud-sun', 'coffee',
    'cookie', 'crown', 'dog', 'flower', 'heart', 'heart-balloon', 'ice-cream', 'milk',
    'moon-star', 'music-2', 'pizza', 'rainbow', 'smile', 'smile-plus', 'sparkles', 'star',
    'teddy-bear', 'tooth-crown',
  ],
  'withicons-coquette': [
    'alarm-clock', 'balloon', 'bell-ring', 'book-marked', 'bookmark-check', 'butterfly', 'cake', 'calendar-heart',
    'camera', 'cherry', 'chocolate-box', 'cloud-moon', 'clover', 'coffee', 'cookie', 'crown',
    'cup-soda', 'cupid-bow', 'feather', 'flower', 'gem', 'gift', 'gift-stack', 'hand-heart',
    'heart', 'heart-balloon', 'heart-gift', 'heart-handshake', 'heart-pair', 'heart-plus', 'heart-pulse',
    'ice-cream', 'image-sparkles', 'key', 'lamp', 'lollipop', 'love-letter', 'love-lock', 'love-scroll',
    'mail-check', 'mail-open', 'mails', 'message-circle-heart', 'moon-star', 'music-2', 'north-star',
    'notebook-pen', 'palette', 'peacock-feather', 'rainbow', 'ring-box', 'rose', 'rose-bouquet',
    'smile-plus', 'sparkles', 'stamp', 'star', 'sun-moon', 'teddy-bear', 'text-sparkles',
  ],
  'withicons-christmas': [
    'christmas-tree', 'christmas-candle', 'santa-hat', 'reindeer', 'sleigh', 'snowman', 'snow-globe', 'snowflake',
    'jingle-bells', 'candy-cane', 'gift-stack', 'heart-gift', 'tree-pine', 'mountain-snow', 'cloud-snow',
    'thermometer-snowflake', 'star', 'bell', 'cookie', 'coffee',
  ],
  'withicons-halloween': [
    'jack-o-lantern', 'ghost', 'witch-hat', 'black-cat', 'bat', 'spider', 'spider-web', 'broom',
    'cauldron', 'candy', 'candy-bucket', 'candy-corn', 'avatar-ghost', 'avatar-owl', 'cloud-moon',
    'moon', 'moon-star', 'red-lantern', 'sky-lantern', 'candy-cane',
  ],
  'withicons-valentine': [
    'love-letter', 'love-scroll', 'love-lock', 'rose', 'rose-bouquet', 'chocolate-box', 'ring-box', 'cupid-bow',
    'heart-balloon', 'heart-gift', 'heart-handshake', 'heart-pair', 'heart-plus', 'calendar-heart',
    'message-circle-heart', 'user-heart', 'flower', 'balloon', 'gift', 'sparkler',
  ],
  'withicons-lunar': [
    'dragon-head', 'red-lantern', 'sky-lantern', 'red-envelope', 'chinese-knot', 'paper-fan', 'fan', 'lunar-drum',
    'lucky-coin', 'gold-ingot', 'firecracker', 'firecracker-string', 'teapot', 'marigold', 'alpana',
    'hand-coins', 'drumstick', 'moon', 'moon-star', 'flower',
  ],
};

const WITHICONS_STYLE_META = {
  'withicons-clay': { style: '3d', category: 'graphics', quality: 94, rasterize: true },
  'withicons-soft3d': { style: '3d', category: 'graphics', quality: 94, rasterize: true },
  'withicons-pastel': { style: 'pastel', category: 'watercolor', quality: 93, rasterize: false },
  'withicons-kawaii': { style: 'sticker', category: 'stamps', quality: 93, rasterize: false },
  'withicons-coquette': { style: 'pastel', category: 'watercolor', quality: 92, rasterize: false },
  'withicons-christmas': { style: 'color', category: 'decoration', quality: 91, rasterize: true },
  'withicons-halloween': { style: 'color', category: 'decoration', quality: 91, rasterize: true },
  'withicons-valentine': { style: 'color', category: 'decoration', quality: 91, rasterize: true },
  'withicons-lunar': { style: 'color', category: 'decoration', quality: 91, rasterize: true },
};

export function collectWithiconsCurated() {
  const items = [];
  for (const [sourceId, slugs] of Object.entries(WITHICONS_CURATED_SLUGS)) {
    if (slugs.length > 80) {
      throw new Error(`WITHICONS_CURATED_SLUGS[${sourceId}] 상한(80) 초과: ${slugs.length}`);
    }
    const pkgName = `@iconify-json/${sourceId}`;
    const data = loadIconify(pkgName);
    const meta = WITHICONS_STYLE_META[sourceId];
    for (const slug of slugs) {
      const icon = data.icons[slug];
      if (!icon) continue;
      items.push({
        id: `${sourceId}:${slug}`,
        sourceId,
        enName: humanizeSlug(slug),
        tags: [meta.style, meta.category],
        category: meta.category,
        style: meta.style,
        quality: meta.quality,
        wantRecolorable: false,
        rasterizeComplex: meta.rasterize,
        rasterizeThresholdBytes: meta.rasterize ? 1 : 0,
        rasterWidth: 192,
        rawSvg: iconifyBodyToSvg(data, slug, icon),
      });
    }
  }
  return items;
}

// ── 12. Pixelarticons & Dinkie Icons ─────────────────────────────────────────────

const PIXEL_SKIP_RE = /(?:^4g$|^4k|^5g$|^ac$|^hd$|-sharp$|-align-|justify|distribute|^a-arrow-|^ai-|android|apple|mac|bluesky|mastodon|discord|github|gitlab|twitter|youtube|ab-testing|backburger|avatar-(?:circle|square)-(?:minus|plus|x)|briefcase-(?:account|delete|download|minus|upload)|calendar-(?:alert|export|import|multiple|sort|week|weekend)|chart-(?:add|delete|minus)|cellular-signal-off)/i;

const DINKIE_SKIP_RE = /(?:adobe-|alipay|android|anyway|apple|app-store|bluesky|google|wechat|mahjong|zerowidthjoiner|vomiting|cursing|dagger|doge|joker|bo-blog|notifacation|ejectsymbol|cancellation-stroke|double-triangle|die-face\d|file-(?:font|graphics|otf)|-small$|-filled$|-outlined$|-\d+$)/i;

export function collectPixelIcons() {
  const pxData = loadIconify('@iconify-json/pixelarticons');
  const dkData = loadIconify('@iconify-json/dinkie-icons');
  const pxItems = [];
  const usedKeys = new Set();

  for (const slug of Object.keys(pxData.icons).sort()) {
    if (PIXEL_SKIP_RE.test(slug) || /-\d+$/.test(slug) || /-(?:box|multiple|alt)$/.test(slug)) continue;
    const lk = labelKey({ id: `pixelarticons:${slug}` });
    if (!lk || lk.length < 2 || usedKeys.has(lk)) continue;
    if (pxItems.length >= 200) break;
    usedKeys.add(lk);
    pxItems.push({
      id: `pixelarticons:${slug}`,
      sourceId: 'pixelarticons',
      enName: humanizeSlug(slug),
      tags: ['pixel', 'retro'],
      category: 'icons',
      style: 'pixel',
      quality: 86,
      wantRecolorable: true,
      rawSvg: iconifyBodyToSvg(pxData, slug, pxData.icons[slug]),
    });
  }

  const dkItems = [];
  for (const slug of Object.keys(dkData.icons).sort()) {
    if (DINKIE_SKIP_RE.test(slug)) continue;
    const lk = labelKey({ id: `dinkie-icons:${slug}` });
    if (!lk || lk.length < 2 || usedKeys.has(lk)) continue;
    if (dkItems.length >= 130) break;
    usedKeys.add(lk);
    dkItems.push({
      id: `dinkie-icons:${slug}`,
      sourceId: 'dinkie-icons',
      enName: humanizeSlug(slug),
      tags: ['pixel', 'bitmap'],
      category: 'icons',
      style: 'pixel',
      quality: 86,
      wantRecolorable: true,
      rawSvg: iconifyBodyToSvg(dkData, slug, dkData.icons[slug]),
    });
  }

  return [...pxItems, ...dkItems];
}

// ── 13. 256ICONS (CC0-1.0) ───────────────────────────────────────────────────────

function walkSvgs(dir) {
  const out = [];
  for (const ent of fs.readdirSync(dir, { withFileTypes: true })) {
    const p = path.join(dir, ent.name);
    if (ent.isDirectory()) out.push(...walkSvgs(p));
    else if (ent.name.endsWith('.svg')) out.push(p);
  }
  return out;
}

export function collect256Icons() {
  const dir = path.join(CACHE_DIR, '256icons/icons');
  const seen = new Set();
  const items = [];
  for (const file of walkSvgs(dir).sort()) {
    const rawName = path.basename(file, '.svg');
    const slug = rawName.replace(/^\d+-/, '').toLowerCase();
    if (!slug || seen.has(slug)) continue;
    seen.add(slug);
    items.push({
      id: `256icons:${slug}`,
      sourceId: '256icons',
      enName: humanizeSlug(slug),
      tags: ['line', 'minimal'],
      category: 'icons',
      style: 'line',
      quality: 87,
      wantRecolorable: true,
      rawSvg: fs.readFileSync(file, 'utf8'),
    });
  }
  return items;
}

// ── 14. Iconoir · MynaUI · Hugeicons 미중복 차분 엄선 ────────────────────────────

const DELTA_NOISE_RE = /(?:^|-)((?:square|circle|solid|off|slash|alt|horizontal|vertical|dashed|filled|outline|twotone|bulk|stroke|sharp|rounded|diamond|hexagon|octagon|waves|frame|tag|box|in|out|xmark|dot|snooze|window|one|two|three|four|five|six|seven|eight|nine|up2|\d{1,2})|3d|2k|4k|8k|hd|sd|1st|2nd|3rd|4th|45deg|2x2)$|^ai-|^border-|^align-|^arrange-|^chevron-|^arrow-(?:down|up|left|right)-|^corner-|^fat-corner-|^git-|^clock\d+$/i;
const DELTA_TECH_NOISE_RE = /(?:adobe|after-effects|illustrator|indesign|lightroom|photoshop|premiere|figma|github|gitlab|slack|discord|google|apple|android|linux|windows|react|vue|angular|svelte|nextjs|docker|kubernetes|aws|gcp|azure|vscode|terminal|api|sdk|sql|json|html|css|xml|yaml|webhook|oauth|token|jwt|wifi|bluetooth|usb|ethernet|server|cpu|gpu|hard-drive|asana|linear|notion|trello|jira|codepen|facebook|mastodon|twitch|framer|bitcoin|ethereum|crypto|nft|blockchain|dns|format|bin-|bubble-|date-|calendar-(?:rotate|xmark)|card-(?:no|lock|reader)|carousel|advertis|al-aqsa|allah|adzan|amie|ammo|db-|body-part-|chat-gpt|^mac-)/i;
const DELTA_PREFERRED_RE = /(?:book|school|study|board|math|pencil|pen|paint|brush|art|music|piano|guitar|violin|drum|flute|science|chem|atom|dna|molecule|cell|microscope|telescope|magnet|planet|moon|sun|star|cloud|rain|snow|wind|flower|tree|leaf|plant|seed|animal|bird|cat|dog|fish|bee|butterfly|jellyfish|ant|whale|turtle|food|fruit|apple|apricot|avocado|banana|berry|bread|cake|candy|carrot|cheese|cherry|cookie|corn|egg|grape|lemon|milk|mushroom|orange|peach|pear|pie|pizza|tea|coffee|watermelon|apron|shirt|hat|shoe|glasses|bag|clock|watch|bell|flag|trophy|medal|crown|heart|gift|balloon|ribbon|puzzle|dice|chess|kite|camp|tent|mountain|river|ocean|island|volcano|pyramid|castle|bridge|train|bus|bike|boat|plane|rocket|astronaut|camera|film|lamp|bulb|mirror|key|compass|map|globe|ruler|scale|scissors|hammer|wrench|battery|recycle|basketball|archery|fishing|kitchen|rocking-horse|skipping-rope|emoji|ecology|birthday)/i;

export function collectCleanIconDeltas(existingIconLabelKeys) {
  const seen = new Set(existingIconLabelKeys);
  const sources = [
    { sourceId: 'iconoir-delta', pkg: '@iconify-json/iconoir', cap: 95 },
    { sourceId: 'mynaui-delta', pkg: '@iconify-json/mynaui', cap: 85 },
    { sourceId: 'hugeicons-delta', pkg: '@iconify-json/hugeicons', cap: 110 },
  ];
  const out = [];
  for (const { sourceId, pkg, cap } of sources) {
    const data = loadIconify(pkg);
    const preferred = [];
    const others = [];
    for (const slug of Object.keys(data.icons).sort()) {
      if (DELTA_NOISE_RE.test(slug) || DELTA_TECH_NOISE_RE.test(slug)) continue;
      if (slug.length <= 2 || /^\d/.test(slug)) continue;
      const lk = labelKey({ id: `${sourceId}:${slug}` });
      if (!lk || lk.length < 3 || seen.has(lk)) continue;
      seen.add(lk);
      if (DELTA_PREFERRED_RE.test(slug)) preferred.push(slug);
      else others.push(slug);
    }
    const step = Math.max(1, Math.floor(others.length / Math.max(1, cap - preferred.length)));
    const sampledOthers = preferred.length < cap
      ? others.filter((_, idx) => idx % step === 0).slice(0, cap - preferred.length)
      : [];
    const selected = [...preferred.slice(0, cap), ...sampledOthers].slice(0, cap);
    for (const slug of selected) {
      out.push({
        id: `${sourceId}:${slug}`,
        sourceId,
        enName: humanizeSlug(slug),
        tags: ['line', 'minimal'],
        category: 'icons',
        style: 'line',
        quality: 86,
        wantRecolorable: true,
        rawSvg: iconifyBodyToSvg(data, slug, data.icons[slug]),
      });
    }
  }
  return out;
}
