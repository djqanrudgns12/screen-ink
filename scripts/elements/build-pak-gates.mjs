// Gate 1~4: 라이선스 검증 · 상표/교실안전 필터 · SVG 보안 정제 · 픽셀/품질 게이트 · 한영 메타 보강.
import { execFileSync } from 'node:child_process';
import crypto from 'node:crypto';
import fs from 'node:fs';
import { createRequire } from 'node:module';
import os from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '../..');
const DEFAULT_TOOLS_DIR = process.env.ELEMENTS_TOOLS_DIR || path.join(os.tmpdir(), 'shookshok-elements-tools');
const require = createRequire(path.join(DEFAULT_TOOLS_DIR, 'package.json'));
const { optimize } = require('svgo');
const { Resvg } = require('@resvg/resvg-js');

const TRADEMARK_EXACT_TOKENS = new Set([
  'adobe', 'airbnb', 'amazon', 'android', 'angular', 'anthropic', 'appstore', 'atlassian',
  'auth0', 'aws', 'azure', 'behance', 'binance', 'bitcoin', 'bitbucket', 'blender',
  'bluetooth', 'bootstrap', 'chrome', 'cloudflare', 'codepen', 'coinbase', 'copilot',
  'cpp', 'css3', 'deno', 'deviantart', 'discord', 'docker', 'dribbble', 'dropbox',
  'edge', 'electron', 'ethereum', 'facebook', 'figma', 'firebase', 'firefox', 'flickr',
  'flutter', 'framer', 'gcp', 'gemini', 'git', 'github', 'gitlab', 'gmail', 'godot',
  'google', 'graphql', 'html5', 'illustrator', 'instagram', 'intellij', 'ios',
  'javascript', 'jenkins', 'jest', 'jira', 'jquery', 'kakao', 'kakaotalk', 'keras',
  'kotlin', 'kubernetes', 'laravel', 'line', 'linkedin', 'linux', 'macos', 'markdown',
  'mastercard', 'mastodon', 'medium', 'meta', 'microsoft', 'mongodb', 'mysql', 'naver',
  'netflix', 'netlify', 'nextjs', 'nodejs', 'notion', 'npm', 'nvidia', 'openai',
  'opera', 'oracle', 'patreon', 'paypal', 'photoshop', 'php', 'pinterest', 'playstation',
  'pnpm', 'postgresql', 'postman', 'premiere', 'prisma', 'python', 'pytorch', 'react',
  'reddit', 'redis', 'redux', 'rust', 'safari', 'salesforce', 'samsung', 'sass',
  'shopify', 'sketch', 'skype', 'slack', 'snapchat', 'solana', 'spotify', 'spring',
  'steam', 'stripe', 'supabase', 'svelte', 'swift', 'tailwind', 'telegram', 'tensorflow',
  'terraform', 'threads', 'tiktok', 'trello', 'twitch', 'twitter', 'typescript', 'uber',
  'ubuntu', 'unity', 'unreal', 'vercel', 'vim', 'visa', 'vscode', 'vue', 'vuejs',
  'webflow', 'wechat', 'whatsapp', 'wikipedia', 'windows', 'wordpress', 'xbox', 'yahoo',
  'yarn', 'youtube', 'zoom', 'ironman', 'batman', 'superman', 'spiderman', 'pikachu', 'mario', 'spongebob', 'mickey',
]);

const TRADEMARK_SUBSTR_RE = /\b(?:brand[-_ ]|logo[-_ ]|trademark|copyrighted|icon[-_ ]brand)\b/i;

const UNSAFE_TERMS_RE = /\b(?:gun|pistol|rifle|shotgun|machinegun|bazooka|grenade|bomb|dynamite|knife|dagger|sword|axe|spear|arrow-in-body|blood|bleeding|gore|corpse|skull|skeleton|coffin|grave|tombstone|suicide|murder|kill|hang|torture|alcohol|beer|wine|vodka|whiskey|cocktail|cigarette|smoking|cigar|vape|cannabis|marijuana|drug|syringe-blood|casino|poker|gambling|betting|nude|naked|porn|bikini|lingerie|devil|demon|satan|pentagram|swastika|nazi|kkk|middle-finger)\b/i;

const VIOLENT_GAME_ICON_RE = /\b(?:ak47|ammo|assassin|axe|bayonet|behead|blood|bomb|bowie|bullet|cannon|chainsaw|cleaver|dagger|decapitat|dynamite|execution|explosive|firearm|flamethrower|gallows|gore|grenade|guillotine|gun|halberd|handgun|impale|katana|knife|landmine|machete|minefield|missile|mortar|murder|musket|nuke|pistol|poison|revolver|rifle|rocket-launcher|shotgun|shuriken|skull|slaughter|sniper|spear|stab|submachine|suicide|sword|tomahawk|torture|warhead)\b/i;

export function checkTrademark(rawText, sourceId) {
  if (TRADEMARK_SUBSTR_RE.test(rawText)) return false;
  const tokens = String(rawText)
    .toLowerCase()
    .split(/[^a-z0-9]+/)
    .filter(Boolean);
  for (const t of tokens) {
    if (TRADEMARK_EXACT_TOKENS.has(t)) {
      // 'line' is geometric in general icon packs (Line, Dashed Line); block only in social/brand contexts
      if (t === 'line' && !/social|brand|chat|messenger/i.test(rawText)) continue;
      // 'meta' / 'spring' / 'rust' / 'edge' / 'zoom' are also normal words in physics/geometry/UI; check context
      if (['edge', 'zoom', 'spring', 'line', 'swift', 'frame', 'windows'].includes(t) && !/brand|logo|company|app/i.test(rawText)) continue;
      return false;
    }
  }
  if (sourceId === 'circle-flags') {
    const slug = String(rawText).trim().split(/\s+/)[0].split(':')[1] || '';
    if (!/^[a-z]{2}$/.test(slug)) return false;
  }
  return true;
}

export function isClassroomSafe(rawText, sourceId) {
  if (UNSAFE_TERMS_RE.test(rawText)) return false;
  if (sourceId === 'game-icons' && VIOLENT_GAME_ICON_RE.test(rawText)) return false;
  return true;
}

const SVGO_CONFIG = {
  multipass: false,
  plugins: [
    {
      name: 'preset-default',
      params: {
        overrides: {
          cleanupIds: false,
        },
      },
    },
    'removeScripts',
    'removeDimensions',
  ],
};

function stripDangerousSvg(svg) {
  let out = String(svg || '').trim();
  if (!out.includes('<svg')) return null;
  out = out
    .replace(/<\?xml[\s\S]*?\?>/gi, '')
    .replace(/<!DOCTYPE[\s\S]*?>/gi, '')
    .replace(/<script\b[\s\S]*?(?:<\/script>|\/?>)/gi, '')
    .replace(/<foreignObject\b[\s\S]*?(?:<\/foreignObject>|\/?>)/gi, '')
    .replace(/<(?:iframe|object|embed)\b[\s\S]*?(?:<\/(?:iframe|object|embed)>|\/?>)/gi, '')
    .replace(/<text\b[\s\S]*?<\/text>/gi, '')
    .replace(/<tspan\b[\s\S]*?<\/tspan>/gi, '')
    .replace(/<animate(?:Transform|Motion|Color)?\b[\s\S]*?(?:\/>|<\/animate(?:Transform|Motion|Color)?>)/gi, '')
    .replace(/<set\b[\s\S]*?(?:\/>|<\/set>)/gi, '')
    .replace(/\s+on[a-z]+\s*=\s*(?:"[^"]*"|'[^']*'|[^\s>]+)/gi, '')
    .replace(/\s+(?:xlink:)?href\s*=\s*(?:"\s*(?:https?:|javascript:|vbscript:|data:(?!image\/png|image\/webp))[^"]*"|'\s*(?:https?:|javascript:|vbscript:|data:(?!image\/png|image\/webp))[^']*'|[^\s>]*(?:javascript:|https?:)[^\s>]*)/gi, '')
    .replace(/javascript\s*:/gi, 'blocked:')
    .replace(/url\(\s*['"]?\s*https?:[^)]+\)/gi, 'none');

  if (/\s+xmlns=/.test(out) === false) {
    out = out.replace(/<svg\b/i, '<svg xmlns="http://www.w3.org/2000/svg"');
  }
  return out;
}

function ensureSvgViewBoxAndDims(svg) {
  const openMatch = /<svg\b([^>]*)>/i.exec(svg);
  if (!openMatch) return null;
  const attrs = openMatch[1];
  const vbMatch = /\bviewBox\s*=\s*["']([^"']+)["']/i.exec(attrs);
  const wMatch = /\bwidth\s*=\s*["']([0-9.]+)(?:px)?["']/i.exec(attrs);
  const hMatch = /\bheight\s*=\s*["']([0-9.]+)(?:px)?["']/i.exec(attrs);

  let vbW = 128;
  let vbH = 128;
  let vbStr = null;
  if (vbMatch) {
    const nums = vbMatch[1].trim().split(/[\s,]+/).map(Number);
    if (nums.length === 4 && nums[2] > 0 && nums[3] > 0) {
      vbW = nums[2];
      vbH = nums[3];
      vbStr = nums.join(' ');
    }
  }
  if (!vbStr) {
    vbW = Number(wMatch?.[1]) || 128;
    vbH = Number(hMatch?.[1]) || 128;
    vbStr = `0 0 ${vbW} ${vbH}`;
  }
  const cleanAttrs = attrs
    .replace(/\s+(?:viewBox|width|height)\s*=\s*(?:"[^"]*"|'[^']*')/gi, '')
    .trim();
  const normSvg = svg.replace(/<svg\b([^>]*)>/i, `<svg ${cleanAttrs} viewBox="${vbStr}" width="${Math.round(vbW)}" height="${Math.round(vbH)}">`);
  return { svg: normSvg, w: Math.round(vbW), h: Math.round(vbH) };
}

export function normalizeRecolorableSvg(svg, wantRecolorable) {
  if (!wantRecolorable) return { svg, recolorable: false };
  if (/currentColor/i.test(svg)) return { svg, recolorable: true };
  // 단색 검정 계열만 currentColor로 치환
  let s = svg
    .replace(/\bfill\s*=\s*["'](?:#000(?:000)?|black|#111827|#0f172a|#1e293b|#333(?:333)?|#222(?:222)?)["']/gi, 'fill="currentColor"')
    .replace(/\bstroke\s*=\s*["'](?:#000(?:000)?|black|#111827|#0f172a|#1e293b|#333(?:333)?|#222(?:222)?)["']/gi, 'stroke="currentColor"');
  if (!/currentColor/i.test(s) && !/\bfill\s*=/.test(s)) {
    s = s.replace(/<svg\b/i, '<svg fill="currentColor"');
  }
  return { svg: s, recolorable: /currentColor/i.test(s) };
}

export function hasComplexFilter(svg) {
  return /<filter\b|<fe(?:GaussianBlur|DropShadow|Turbulence|DisplacementMap|Blend|Composite)\b|mix-blend-mode\s*:/i.test(svg);
}

export function checkPixelRgba(rgba, w, h, allowOpaqueBg = false) {
  if (!rgba || rgba.length < w * h * 4 || w < 8 || h < 8) return { ok: false, reason: 'tiny' };
  const aspect = Math.max(w, h) / Math.max(1, Math.min(w, h));
  if (aspect > 5.0) return { ok: false, reason: `extreme-aspect(${aspect.toFixed(1)})` };

  const total = w * h;
  let nonEmpty = 0;
  let fullOpaque = 0;
  for (let i = 3; i < rgba.length; i += 4) {
    const a = rgba[i];
    if (a > 8) nonEmpty++;
    if (a >= 250) fullOpaque++;
  }
  const alphaRatio = nonEmpty / total;
  const opaqueRatio = fullOpaque / total;
  if (alphaRatio < 0.01) return { ok: false, reason: `blank(${alphaRatio.toFixed(3)})` };
  if (!allowOpaqueBg && opaqueRatio > 0.96) return { ok: false, reason: `opaque-bg(${opaqueRatio.toFixed(3)})` };
  return { ok: true, alphaRatio, opaqueRatio, aspect };
}

export function sanitizeAndProcessSvg(rawSvg, opts = {}) {
  const {
    wantRecolorable = false,
    rasterizeComplex = false,
    rasterizeThresholdBytes = 24_576,
    allowOpaqueBg = false,
    skipSvgo = false,
    forceSvgoThresholdBytes = 32_768,
    runPixelCheck = false,
    tmpDir = '/tmp',
  } = opts;
  const stripped = stripDangerousSvg(rawSvg);
  if (!stripped) return { ok: false, reason: 'invalid-svg' };

  const preNorm = ensureSvgViewBoxAndDims(stripped);
  if (!preNorm) return { ok: false, reason: 'no-svg-root' };

  // 복잡 <filter> · 임베디드 <image> · 대용량 SVG는 긴 변 192px 투명 WebP로 래스터화해 용량과 WebView 렌더링 안정성 확보
  const shouldRasterize = rasterizeComplex && (hasComplexFilter(stripped) || stripped.length > rasterizeThresholdBytes || /<image\b/i.test(stripped));
  if (shouldRasterize) {
    try {
      const fitTo = preNorm.h > preNorm.w ? { mode: 'height', value: 192 } : { mode: 'width', value: 192 };
      const rendered = new Resvg(stripped, {
        fitTo,
        background: 'rgba(0,0,0,0)',
        font: { loadSystemFonts: false },
      }).render();
      const px = rendered.pixels;
      const rw = rendered.width;
      const rh = rendered.height;
      const gate = checkPixelRgba(px, rw, rh, allowOpaqueBg);
      if (!gate.ok) return { ok: false, reason: `raster-gate:${gate.reason}` };
      const idHash = crypto.createHash('sha1').update(stripped).digest('hex').slice(0, 12);
      const pngPath = path.join(tmpDir, `${idHash}.png`);
      const webpPath = path.join(tmpDir, `${idHash}.webp`);
      fs.writeFileSync(pngPath, rendered.asPng());
      execFileSync('cwebp', ['-quiet', '-q', '78', '-alpha_q', '88', '-m', '6', pngPath, '-o', webpPath]);
      const buf = fs.readFileSync(webpPath);
      fs.rmSync(pngPath, { force: true });
      fs.rmSync(webpPath, { force: true });
      return { ok: true, assetKind: 'webp', buf, w: rw, h: rh, recolorable: false, contentHash: crypto.createHash('sha256').update(buf).digest('hex') };
    } catch (err) {
      return { ok: false, reason: `complex-raster-err:${err.message}` };
    }
  }

  const needSvgo =
    (!skipSvgo && stripped.length < 65_536 && (stripped.length >= 3072 || /<!--|<metadata|<title|<desc|<style/i.test(stripped))) ||
    (forceSvgoThresholdBytes > 0 && stripped.length > forceSvgoThresholdBytes && stripped.length < 96_000);
  let optimized = stripped;
  if (needSvgo) {
    try {
      optimized = optimize(stripped, SVGO_CONFIG).data;
    } catch {
      optimized = stripped;
    }
  }
  const normalized = ensureSvgViewBoxAndDims(optimized);
  if (!normalized) return { ok: false, reason: 'no-svg-root' };
  if (normalized.w / Math.max(1, normalized.h) > 5 || normalized.h / Math.max(1, normalized.w) > 5) {
    return { ok: false, reason: 'aspect-ratio' };
  }
  if (!/<(?:path|circle|rect|polygon|polyline|ellipse|line)\b/i.test(normalized.svg)) {
    return { ok: false, reason: 'no-geometry' };
  }
  const recolored = normalizeRecolorableSvg(normalized.svg, wantRecolorable);

  if (runPixelCheck) {
    try {
      const rendered = new Resvg(recolored.svg, {
        fitTo: { mode: 'width', value: 64 },
        background: 'rgba(0,0,0,0)',
        font: { loadSystemFonts: false },
      }).render();
      const gate = checkPixelRgba(rendered.pixels, rendered.width, rendered.height, allowOpaqueBg);
      if (!gate.ok) return { ok: false, reason: `svg-pixel-gate:${gate.reason}` };
    } catch {
      return { ok: false, reason: 'resvg-fail' };
    }
  }

  const buf = Buffer.from(recolored.svg, 'utf8');
  return {
    ok: true,
    assetKind: 'svg',
    buf,
    w: normalized.w,
    h: normalized.h,
    recolorable: recolored.recolorable,
    contentHash: crypto.createHash('sha256').update(buf).digest('hex'),
  };
}

export function buildKoreanTranslator(koEnDict, emojibaseKo, emojibaseEn) {
  const dict = new Map();
  for (const [k, vals] of Object.entries(koEnDict || {})) {
    dict.set(k.toLowerCase(), Array.isArray(vals) ? vals : [vals]);
  }

  // Emojibase EN -> KO 토큰 보강 (1단어 영어 태그를 한국어 라벨/태그로 연결)
  const enByHex = new Map();
  for (const e of emojibaseEn || []) enByHex.set(e.hexcode, e);
  for (const k of emojibaseKo || []) {
    const en = enByHex.get(k.hexcode);
    if (!en || !k.label) continue;
    const enWords = String(en.label || '').toLowerCase().split(/[^a-z]+/).filter((w) => w.length >= 3);
    if (enWords.length === 1) {
      const prev = dict.get(enWords[0]) || [];
      if (!prev.includes(k.label)) dict.set(enWords[0], [...prev, k.label]);
    }
    if (Array.isArray(k.tags) && Array.isArray(en.tags)) {
      const limit = Math.min(k.tags.length, en.tags.length, 3);
      for (let i = 0; i < limit; i++) {
        const ew = String(en.tags[i] || '').toLowerCase();
        const kw = String(k.tags[i] || '').trim();
        if (/^[a-z]{3,}$/.test(ew) && kw && !dict.has(ew)) {
          dict.set(ew, [kw]);
        }
      }
    }
  }

  return function translateTokens(enName, extraWords = []) {
    const rawTokens = `${enName} ${extraWords.join(' ')}`
      .toLowerCase()
      .split(/[^a-z0-9]+/)
      .filter(Boolean);
    const koSet = new Set();
    for (const tk of rawTokens) {
      const hit = dict.get(tk) || (tk.endsWith('s') && dict.get(tk.slice(0, -1))) || null;
      if (hit) {
        for (const h of hit) koSet.add(h);
      }
    }
    return [...koSet];
  };
}
