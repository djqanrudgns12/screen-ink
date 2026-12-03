#!/usr/bin/env node
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const ROOT = fileURLToPath(new URL('../', import.meta.url));
const VERSION = /^(?:0|[1-9]\d*)\.(?:0|[1-9]\d*)\.(?:0|[1-9]\d*)$/;
const TAURI_CONFIG = 'apps/screen-ink/src-tauri/tauri.conf.json';
const JSON_VERSION = /^([ \t]*"version"[ \t]*:[ \t]*")([^"\r\n]*)(?=")/gm;
const TOML_VERSION = /^([ \t]*version[ \t]*=[ \t]*")([^"\r\n]*)(?=")/gm;
const FALLBACK = /((?:\?\?|\|\|)[ \t]*')(\d+\.\d+\.\d+)(?=')/g;

const SOURCE_VERSIONS = [
  ['packages/ink-client/src/fake.js', [
    ['version', /(\bversion: ')([^'\r\n]*)(?=')/g, 1],
    ['offerId', /(\bofferId: `fake:\d+:)([^:\r\n]*)(?=:)/g, 1],
    ['currentVersion', /(\bcurrentVersion: ')([^'\r\n]*)(?=')/g, 1],
    ['nextVersion', /(\bnextVersion: ')([^'\r\n]*)(?=')/g, 1],
    ['releaseUrl', /(\breleaseUrl: '[^'\r\n]*\/releases\/tag\/v)([^'\r\n]*)(?=')/g, 1],
  ]],
  ['packages/ink-client/src/fake.test.js', [
    ['initial.currentVersion', /(assert\.equal\(initial\.currentVersion, ')([^'\r\n]*)(?=')/g, 1],
    ['initial.nextVersion', /(assert\.equal\(initial\.nextVersion, ')([^'\r\n]*)(?=')/g, 1],
  ]],
  ['packages/ink-ui/src/lib/models/updatePopup.js', [['버전 기본값', FALLBACK, 2]]],
  ['packages/ink-ui/src/lib/pdf/layoutModel.js', [
    ['version', /(^[ \t]*version = ')([^'\r\n]*)(?=')/gm, 1],
    ['버전 기본값', FALLBACK, 1],
  ]],
  ['packages/ink-ui/src/lib/screens/AboutPage.svelte', [
    ['version', /(\bversion = \$state\(')([^'\r\n]*)(?=')/g, 1],
    ['버전 기본값', FALLBACK, 1],
  ]],
  ['packages/ink-ui/src/lib/screens/GeneralPage.svelte', [['버전 기본값', FALLBACK, 3]]],
  ['packages/ink-ui/src/lib/screens/SettingsWindow.svelte', [['버전 기본값', FALLBACK, 1]]],
];

function npmWorkspacePaths(root, packages) {
  const { workspaces } = JSON.parse(fs.readFileSync(path.join(root, 'package.json'), 'utf8'));
  const manifestGlobs = workspaces.map((workspace) => path.posix.join(workspace, 'package.json'));
  const directories = fs.globSync(manifestGlobs, { cwd: root })
    .map((file) => path.dirname(file).split(path.sep).join('/'));
  const lockedDirectories = Object.keys(packages)
    .filter((directory) => workspaces.some((workspace) => path.posix.matchesGlob(directory, workspace)));
  const paths = [...new Set([...directories, ...lockedDirectories])].sort();
  if (!paths.length) throw new Error('npm 워크스페이스를 찾을 수 없습니다.');
  return paths;
}

function cargoWorkspacePackages(root, manifest) {
  const workspace = /^\[workspace\][ \t]*(?:#[^\r\n]*)?\r?\n([\s\S]*?)(?=^\[|(?![\s\S]))/m.exec(manifest)?.[1];
  const members = /^[ \t]*members[ \t]*=[ \t]*\[((?:[\s,]|#[^\r\n]*\r?\n|"[^"\r\n]+"|'[^'\r\n]+')*)\]/m.exec(workspace ?? '')?.[1];
  if (!members) throw new Error('Cargo.toml에 [workspace] members가 없습니다.');

  const packages = new Set();
  for (const [, basicPath, literalPath] of members.matchAll(/#[^\r\n]*|"([^"\r\n]+)"|'([^'\r\n]+)'/g)) {
    const member = basicPath ?? literalPath;
    if (!member) continue;
    const files = fs.globSync(path.posix.join(member, 'Cargo.toml'), { cwd: root });
    if (!files.length) throw new Error(`Cargo 워크스페이스 멤버 ${member}의 Cargo.toml이 없습니다.`);
    for (const file of files) {
      const text = fs.readFileSync(path.join(root, file), 'utf8');
      const section = /^\[package\][ \t]*(?:#[^\r\n]*)?\r?\n([\s\S]*?)(?=^\[|(?![\s\S]))/m.exec(text)?.[1];
      const name = /^[ \t]*name[ \t]*=[ \t]*["']([^"'\r\n]+)["']/m.exec(section ?? '')?.[1];
      if (!name) throw new Error(`${file}에 [package] name이 없습니다.`);
      packages.add(name);
    }
  }
  if (!packages.size) throw new Error('Cargo 워크스페이스 멤버를 찾을 수 없습니다.');
  return packages;
}

function collectVersions(root, next) {
  const versions = [];
  const changes = new Map();

  function record(file, field, version) {
    if (typeof version !== 'string' || !VERSION.test(version)) {
      throw new Error(`${file} (${field})에 X.Y.Z 버전이 필요합니다. 현재 값: ${String(version)}`);
    }
    versions.push({ file, field, version });
    return next ?? version;
  }

  function replaceVersions(text, file, field, pattern, expected = 1) {
    let matches = 0;
    const updated = text.replace(pattern, (_match, prefix, version) => {
      matches += 1;
      return prefix + record(file, field, version);
    });
    if (matches !== expected) {
      throw new Error(`${file} (${field})에서 버전 ${expected}곳이 필요합니다. 발견: ${matches}곳`);
    }
    return updated;
  }

  function read(file, transform) {
    const text = fs.readFileSync(path.join(root, file), 'utf8');
    const updated = transform(text);
    if (updated !== text) changes.set(file, updated);
    return text;
  }

  function readJsonVersion(file) {
    read(file, (text) => {
      const { version } = JSON.parse(text);
      const updated = replaceVersions(text, file, 'version', JSON_VERSION);
      if (JSON.parse(updated).version !== (next ?? version) || versions.at(-1).version !== version) {
        throw new Error(`${file}의 최상위 version을 찾을 수 없습니다.`);
      }
      return updated;
    });
  }

  readJsonVersion(TAURI_CONFIG);
  read('package-lock.json', (text) => {
    const { packages } = JSON.parse(text);
    let updated = text;
    for (const workspace of npmWorkspacePaths(root, packages)) {
      readJsonVersion(`${workspace}/package.json`);
      const key = JSON.stringify(workspace).replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
      const entry = new RegExp(`(^    ${key}[ \\t]*:[ \\t]*\\{\\r?\\n)([\\s\\S]*?)(?=^    \\})`, 'm');
      if (!entry.test(updated)) throw new Error(`package-lock.json에 ${workspace} 항목이 없습니다.`);
      updated = updated.replace(entry, (_match, header, body) => (
        header + replaceVersions(body, 'package-lock.json', workspace, JSON_VERSION)
      ));
      if (versions.at(-1).version !== packages?.[workspace]?.version) {
        throw new Error(`package-lock.json에서 ${workspace} 항목의 version을 찾을 수 없습니다.`);
      }
    }
    return updated;
  });

  const cargoManifest = read('Cargo.toml', (text) => {
    const workspace = /(^\[workspace\.package\][ \t]*\r?\n)([\s\S]*?)(?=^\[|(?![\s\S]))/m;
    if (!workspace.test(text)) throw new Error('Cargo.toml에 [workspace.package]가 없습니다.');
    return text.replace(workspace, (_match, header, body) => (
      header + replaceVersions(body, 'Cargo.toml', 'workspace.package.version', TOML_VERSION)
    ));
  });

  const cargoPackages = cargoWorkspacePackages(root, cargoManifest);
  read('Cargo.lock', (text) => {
    const found = new Set();
    const sections = text.split(/^(?=\[\[package\]\][ \t]*\r?$)/m);
    const updated = sections.map((section) => {
      const name = /^name = "([^"\r\n]+)"/m.exec(section)?.[1];
      if (!cargoPackages.has(name) || /^source[ \t]*=/m.test(section)) return section;
      if (found.has(name)) throw new Error(`Cargo.lock에 ${name} 항목이 중복됐습니다.`);
      found.add(name);
      return replaceVersions(section, 'Cargo.lock', name, TOML_VERSION);
    });
    for (const name of cargoPackages) {
      if (!found.has(name)) throw new Error(`Cargo.lock에 ${name} 항목이 없습니다.`);
    }
    return updated.join('');
  });

  for (const [file, fields] of SOURCE_VERSIONS) {
    read(file, (text) => fields.reduce(
      (updated, [field, pattern, count]) => replaceVersions(updated, file, field, pattern, count),
      text,
    ));
  }

  return { versions, changes };
}

export function checkVersions({ root = ROOT, tag } = {}) {
  const { versions } = collectVersions(root);
  const reference = versions[0].version;
  const mismatches = versions.filter(({ version }) => version !== reference)
    .map(({ file, field, version }) => `${file} (${field}): ${version}`);
  if (tag !== undefined) {
    const taggedVersion = tag.replace(/^[vV]/, '');
    if (!VERSION.test(taggedVersion)) throw new Error(`릴리스 태그는 vX.Y.Z 형식이어야 합니다. 입력: ${tag}`);
    if (taggedVersion !== reference) mismatches.push(`태그 ${tag}`);
  }
  if (mismatches.length) {
    throw new Error(`버전 불일치 (${TAURI_CONFIG} 기준 v${reference}):\n  ${mismatches.join('\n  ')}`);
  }
  return reference;
}

export function bumpVersion(version, { root = ROOT } = {}) {
  if (!VERSION.test(version)) throw new Error(`새 버전은 X.Y.Z 형식이어야 합니다. 입력: ${version}`);
  // 모든 버전 자리를 읽고 검사한 뒤 변경된 파일만 쓴다.
  const { changes } = collectVersions(root, version);
  for (const [file, text] of changes) fs.writeFileSync(path.join(root, file), text);
  return [...changes.keys()];
}

const isMain = Boolean(process.argv[1]) && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url);
if (isMain) {
  try {
    const args = process.argv.slice(2);
    if (args.length !== 1) throw new Error('사용법: npm run release:bump -- X.Y.Z 또는 npm run release:check-version');
    if (args[0] === '--check') {
      console.log(`[bump-version] v${checkVersions()} 일치`);
    } else {
      const changed = bumpVersion(args[0]);
      console.log(`[bump-version] v${args[0]} 적용 (${changed.length}개 파일)`);
      for (const file of changed) console.log(`  ${file}`);
    }
  } catch (error) {
    console.error(`[bump-version] 실패: ${error.message}`);
    process.exitCode = 1;
  }
}
