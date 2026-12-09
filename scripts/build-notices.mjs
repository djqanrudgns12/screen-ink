// 통합 제3자 오픈소스 · 폰트 · 유니코드 · 요소 라이브러리 라이선스 고지 생성기.
// 생성물: apps/screen-ink/src-tauri/resources/elements/THIRD-PARTY-NOTICES.txt
// 사용: node scripts/build-notices.mjs [--check]
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const OUT_PATH = path.join(ROOT, 'apps/screen-ink/src-tauri/resources/elements/THIRD-PARTY-NOTICES.txt');
const FONT_LICENSE_DIR = path.join(ROOT, 'packages/ink-ui/src/lib/fonts/LICENSES');
const ELEMENT_LICENSES_DIR = path.join(ROOT, 'scripts/elements/licenses');
const SOURCES_LOCK_PATH = path.join(ROOT, 'scripts/elements/sources.lock.json');

const UNICODE_LICENSE_V3 = `UNICODE LICENSE V3

COPYRIGHT AND PERMISSION NOTICE

Copyright (c) 1991-2026 Unicode, Inc.

NOTICE TO USER: Carefully read the following legal agreement. BY
DOWNLOADING, INSTALLING, COPYING OR OTHERWISE USING DATA FILES, AND/OR
SOFTWARE, YOU UNEQUIVOCALLY ACCEPT, AND AGREE TO BE BOUND BY, ALL OF THE
TERMS AND CONDITIONS OF THIS AGREEMENT. IF YOU DO NOT AGREE, DO NOT
DOWNLOAD, INSTALL, COPY, DISTRIBUTE OR USE THE DATA FILES OR SOFTWARE.

Permission is hereby granted, free of charge, to any person obtaining a
copy of data files and any associated documentation (the "Data Files") or
software and any associated documentation (the "Software") to deal in the
Data Files or Software without restriction, including without limitation
the rights to use, copy, modify, merge, publish, distribute, and/or sell
copies of the Data Files or Software, and to permit persons to whom the
Data Files or Software are furnished to do so, provided that either (a)
this copyright and permission notice appear with all copies of the Data
Files or Software, or (b) this copyright and permission notice appear in
associated Documentation.

THE DATA FILES AND SOFTWARE ARE PROVIDED "AS IS", WITHOUT WARRANTY OF ANY
KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF
MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT OF
THIRD PARTY RIGHTS.

IN NO EVENT SHALL THE COPYRIGHT HOLDER OR HOLDERS INCLUDED IN THIS NOTICE
BE LIABLE FOR ANY CLAIM, OR ANY SPECIAL INDIRECT OR CONSEQUENTIAL DAMAGES,
OR ANY DAMAGES WHATSOEVER RESULTING FROM LOSS OF USE, DATA OR PROFITS,
WHETHER IN AN ACTION OF CONTRACT, NEGLIGENCE OR OTHER TORTIOUS ACTION,
ARISING OUT OF OR IN CONNECTION WITH THE USE OR PERFORMANCE OF THE
DATA FILES OR SOFTWARE.

Except as contained in this notice, the name of a copyright holder shall
not be used in advertising or otherwise to promote the sale, use or other
dealings in these Data Files or Software without prior written
authorization of the copyright holder.`;

function collectCargoPackages(cargoLockText) {
  const pkgs = [];
  const blocks = cargoLockText.split(/\n\[\[package\]\]\n/);
  for (const b of blocks.slice(1)) {
    const nameMatch = /^name = "([^"]+)"/m.exec(b);
    const verMatch = /^version = "([^"]+)"/m.exec(b);
    const srcMatch = /^source = "([^"]+)"/m.exec(b);
    if (!nameMatch || !verMatch || !srcMatch) continue;
    pkgs.push({ name: nameMatch[1], version: verMatch[1] });
  }
  const unique = new Map();
  for (const p of pkgs) {
    unique.set(`${p.name}@${p.version}`, p);
  }
  return [...unique.values()].sort((a, b) => a.name.localeCompare(b.name) || a.version.localeCompare(b.version));
}

function collectNpmDependencies(rootDir) {
  const manifests = [
    path.join(rootDir, 'package.json'),
    path.join(rootDir, 'packages/ink-ui/package.json'),
    path.join(rootDir, 'packages/ink-client/package.json'),
    path.join(rootDir, 'apps/screen-ink/package.json'),
  ];
  const deps = new Map();
  for (const m of manifests) {
    if (!fs.existsSync(m)) continue;
    const j = JSON.parse(fs.readFileSync(m, 'utf8'));
    for (const grp of ['dependencies', 'devDependencies']) {
      for (const [name, ver] of Object.entries(j[grp] || {})) {
        if (name.startsWith('@screen-ink/')) continue;
        deps.set(name, String(ver));
      }
    }
  }
  return [...deps.entries()].sort(([a], [b]) => a.localeCompare(b));
}

export function generateNoticesText(rootDir = ROOT) {
  const lock = JSON.parse(fs.readFileSync(path.join(rootDir, 'scripts/elements/sources.lock.json'), 'utf8'));
  const lines = [];
  const pushSep = (title) => {
    lines.push('================================================================================');
    lines.push(title);
    lines.push('================================================================================');
    lines.push('');
  };

  lines.push('ShookShok (screen-ink) - Third-Party Software, Font & Asset Notices');
  lines.push('');
  lines.push('Important Archive & License Notice (CC BY 4.0 Section 2(a)(5)(C) & 3(a)(1)(B)):');
  lines.push('- The bundled element archive files (*.pak) use an unencrypted, openly documented');
  lines.push('  binary format (SHOKELM1: raw stored WebP images and standard raw-deflate SVG/JSON)');
  lines.push('  without DRM or technological protection measures.');
  lines.push('- Elements licensed under CC BY 4.0 / CC BY 3.0 remain governed strictly by their');
  lines.push('  respective Creative Commons licenses, independent of application or store EULAs.');
  lines.push('- Modifications made by ShookShok for compatibility, quality, and offline size');
  lines.push('  are documented per asset pack below.');
  lines.push('');

  pushSep('1. BUNDLED FONTS (SIL OPEN FONT LICENSE 1.1)');
  const fontFiles = fs.readdirSync(FONT_LICENSE_DIR).filter((f) => f.endsWith('.txt')).sort();
  for (const f of fontFiles) {
    lines.push(`--- ${f} ---`);
    lines.push(fs.readFileSync(path.join(FONT_LICENSE_DIR, f), 'utf8').trim());
    lines.push('');
  }

  pushSep('2. UNICODE CLDR & SEARCH DATA (UNICODE LICENSE V3 / MIT)');
  lines.push(UNICODE_LICENSE_V3);
  lines.push('');
  for (const d of lock.searchDictionaries || []) {
    lines.push(`- ${d.name} (${d.npmPackage}@${d.npmVersion})`);
    lines.push(`  SPDX: ${d.spdx} | Author: ${d.author}`);
    lines.push(`  Source: ${d.sourceUrl}`);
  }
  lines.push('');

  pushSep('3. ELEMENTS LIBRARY ASSET PACKS');
  lines.push('Creative Commons Attribution 4.0 International: https://creativecommons.org/licenses/by/4.0/');
  lines.push('Creative Commons Attribution 3.0 Unported:      https://creativecommons.org/licenses/by/3.0/');
  lines.push('CC0 1.0 Universal Public Domain Dedication:    https://creativecommons.org/publicdomain/zero/1.0/');
  lines.push('');
  for (const src of lock.approved || []) {
    lines.push(`* ${src.name} [${src.id}]`);
    lines.push(`  Archive: ${src.pak} | License: ${src.spdx} | User Output Attribution Required: ${src.requiresUserAttribution ? 'Yes' : 'No'}`);
    lines.push(`  Copyright / Rights Holder: Copyright (c) ${src.author}`);
    lines.push(`  Source: ${src.sourceUrl}`);
    lines.push(`  Pinned Revision: ${src.commitSha || `${src.npmPackage}@${src.npmVersion}`}`);
    lines.push(`  Modifications: ${src.modifiedNote}`);
    lines.push('');
  }

  pushSep('4. CORE RUNTIME ICON & UI LIBRARIES');
  lines.push('- Lucide Icons (ISC License) - Copyright (c) Lucide Contributors / Cole Bemis');
  lines.push('  https://github.com/lucide-icons/lucide');
  lines.push('- Svelte 5, bits-ui, pdf-lib, Tauri Framework (MIT / Apache-2.0)');
  lines.push('');
  lines.push('JavaScript Workspace Packages:');
  for (const [name, ver] of collectNpmDependencies(rootDir)) {
    lines.push(`  - ${name}: ${ver}`);
  }
  lines.push('');

  pushSep('5. RUST CRATE DEPENDENCIES (Cargo.lock)');
  const cargoLock = fs.readFileSync(path.join(rootDir, 'Cargo.lock'), 'utf8');
  for (const c of collectCargoPackages(cargoLock)) {
    lines.push(`  - ${c.name} ${c.version}`);
  }
  lines.push('');

  const licenseDir = path.join(rootDir, 'scripts/elements/licenses');
  const readLic = (name) => fs.readFileSync(path.join(licenseDir, name), 'utf8').trim();
  const bySpdx = (spdx) =>
    [...(lock.approved || []), ...(lock.searchDictionaries || [])].filter((x) => String(x.spdx || '').includes(spdx));

  pushSep('6. FULL OPEN-SOURCE LICENSE TEXTS & UPSTREAM NOTICES');
  lines.push('--- MIT LICENSE ---');
  lines.push('Applies to ShookShok (screen-ink) and the following bundled libraries/asset packs:');
  for (const x of bySpdx('MIT')) {
    lines.push(`Copyright (c) ${x.author} — ${x.name} (${x.sourceUrl})`);
  }
  lines.push('Copyright (c) Svelte Contributors, bits-ui contributors, pdf-lib authors');
  lines.push('');
  lines.push(readLic('MIT.txt'));
  lines.push('');

  lines.push('--- ISC LICENSE ---');
  for (const x of bySpdx('ISC')) {
    lines.push(`Copyright (c) ${x.author} — ${x.name} (${x.sourceUrl})`);
  }
  lines.push('');
  lines.push(readLic('ISC.txt'));
  lines.push('');

  lines.push('--- BSD-3-CLAUSE LICENSE ---');
  for (const x of bySpdx('BSD-3-Clause')) {
    lines.push(`Copyright (c) ${x.author} — ${x.name} (${x.sourceUrl})`);
  }
  lines.push('');
  lines.push(readLic('BSD-3-Clause.txt'));
  lines.push('');

  lines.push('--- APACHE LICENSE, VERSION 2.0 ---');
  lines.push('Applies to Apache-2.0 dependencies (Tauri Framework, Apache-2.0 Rust crates) and asset packs:');
  for (const x of bySpdx('Apache-2.0')) {
    lines.push(`Copyright (c) ${x.author} — ${x.name} (${x.sourceUrl})`);
  }
  lines.push('Apache-2.0 NOTICE: Modifications and attribution notices documented per pack in Section 3 are preserved.');
  lines.push('');
  lines.push(readLic('Apache-2.0.txt'));
  lines.push('');

  lines.push('--- PASTELKI ASSETS ADDITIONAL NOTICE ---');
  lines.push(readLic('pastelki-NOTICE.md'));
  lines.push('');

  void ELEMENT_LICENSES_DIR;
  return `${lines.join('\n').replace(/\r\n/g, '\n').trimEnd()}\n`;
}

if (process.argv[1] && fileURLToPath(import.meta.url) === path.resolve(process.argv[1])) {
  const want = generateNoticesText(ROOT);
  const checkOnly = process.argv.includes('--check');
  if (checkOnly) {
    if (!fs.existsSync(OUT_PATH)) {
      console.error(`고지 파일 없음: ${path.relative(ROOT, OUT_PATH)} — node scripts/build-notices.mjs`);
      process.exit(1);
    }
    const have = fs.readFileSync(OUT_PATH, 'utf8');
    if (have !== want) {
      console.error(`고지 파일이 최신 상태가 아닙니다: ${path.relative(ROOT, OUT_PATH)} — node scripts/build-notices.mjs`);
      process.exit(1);
    }
    console.log(`notices OK (${Buffer.byteLength(want, 'utf8')} bytes)`);
  } else {
    fs.mkdirSync(path.dirname(OUT_PATH), { recursive: true });
    fs.writeFileSync(OUT_PATH, want, 'utf8');
    console.log(`Generated ${path.relative(ROOT, OUT_PATH)} (${Buffer.byteLength(want, 'utf8')} bytes)`);
  }
}
