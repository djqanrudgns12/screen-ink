import assert from 'node:assert/strict';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { test } from 'node:test';
import { fileURLToPath } from 'node:url';
import { bumpVersion, checkVersions } from './bump-version.mjs';

const root = fileURLToPath(new URL('../', import.meta.url));
const tauriConf = 'apps/screen-ink/src-tauri/tauri.conf.json';
const packageFile = 'apps/screen-ink/package.json';
const pdfModel = 'packages/ink-ui/src/lib/pdf/layoutModel.js';
const versionFiles = [
  'Cargo.toml', 'Cargo.lock', 'package-lock.json', packageFile, tauriConf,
  'packages/ink-client/package.json', 'packages/ink-client/src/fake.js',
  'packages/ink-client/src/fake.test.js', 'packages/ink-ui/package.json',
  'packages/ink-ui/src/lib/models/updatePopup.js', pdfModel,
  'packages/ink-ui/src/lib/screens/AboutPage.svelte',
  'packages/ink-ui/src/lib/screens/GeneralPage.svelte',
  'packages/ink-ui/src/lib/screens/SettingsWindow.svelte',
];
const current = JSON.parse(fs.readFileSync(path.join(root, tauriConf), 'utf8')).version;
const next = `${Number(current.split('.')[0]) + 1}.4321.9876`;

function copyVersionFiles(t) {
  const fixture = fs.mkdtempSync(path.join(os.tmpdir(), 'screen-ink-versions-'));
  t.after(() => fs.rmSync(fixture, { recursive: true, force: true }));
  const manifests = ['package.json', 'apps/screen-ink/src-tauri/Cargo.toml', ...fs.globSync('crates/*/Cargo.toml', { cwd: root })];
  for (const file of [...versionFiles, ...manifests]) {
    const target = path.join(fixture, file);
    fs.mkdirSync(path.dirname(target), { recursive: true });
    fs.copyFileSync(path.join(root, file), target);
  }
  return fixture;
}

test('앱 버전이 적힌 14개 파일을 올리고 외부 의존성 버전과 릴리스 노트는 보존한다', (t) => {
  const fixture = copyVersionFiles(t);
  const cargoLock = path.join(fixture, 'Cargo.lock');
  const npmLock = path.join(fixture, 'package-lock.json');
  const notes = path.join(fixture, 'docs', 'release', `notes-${current}.md`);
  const notesText = `릴리스 ${current}\n`;
  const externalCrate = `\n[[package]]\nname = "external-crate"\nversion = "${current}"\nsource = "registry+https://github.com/rust-lang/crates.io-index"\n`;

  fs.mkdirSync(path.dirname(notes), { recursive: true });
  fs.writeFileSync(notes, notesText);
  fs.appendFileSync(cargoLock, externalCrate);
  const lock = JSON.parse(fs.readFileSync(npmLock, 'utf8'));
  lock.packages['node_modules/external-package'] = { version: current };
  fs.writeFileSync(npmLock, `${JSON.stringify(lock, null, 2)}\n`);
  const original = new Map(versionFiles.map((file) => [file, fs.readFileSync(path.join(fixture, file), 'utf8')]));

  assert.equal(checkVersions({ root: fixture }), current);
  assert.deepEqual(bumpVersion(next, { root: fixture }).sort(), versionFiles.toSorted());
  assert.equal(checkVersions({ root: fixture }), next);

  for (const [file, content] of original) {
    const updated = fs.readFileSync(path.join(fixture, file), 'utf8');
    assert.equal(updated.replaceAll(next, current), content, file);
  }
  assert.ok(fs.readFileSync(cargoLock, 'utf8').endsWith(externalCrate));
  assert.equal(JSON.parse(fs.readFileSync(npmLock, 'utf8')).packages['node_modules/external-package'].version, current);
  assert.equal(fs.readFileSync(notes, 'utf8'), notesText);
  assert.deepEqual(bumpVersion(next, { root: fixture }), []);
});

test('버전 검사는 어긋난 파일을 모두 알리고 파일을 수정하지 않는다', (t) => {
  const fixture = copyVersionFiles(t);
  const manifest = path.join(fixture, packageFile);
  const model = path.join(fixture, pdfModel);
  const changedManifest = fs.readFileSync(manifest, 'utf8').replace(current, next);
  const changedModel = fs.readFileSync(model, 'utf8').replace(current, next);
  fs.writeFileSync(manifest, changedManifest);
  fs.writeFileSync(model, changedModel);

  assert.throws(() => checkVersions({ root: fixture }), (error) => {
    assert.match(error.message, /버전 불일치/);
    assert.ok(error.message.includes(packageFile));
    assert.ok(error.message.includes(pdfModel));
    return true;
  });
  assert.equal(fs.readFileSync(manifest, 'utf8'), changedManifest);
  assert.equal(fs.readFileSync(model, 'utf8'), changedModel);
});

test('새 Cargo와 npm 워크스페이스의 버전도 검사하고 올린다', (t) => {
  const fixture = copyVersionFiles(t);
  const cargoManifest = path.join(fixture, 'Cargo.toml');
  const cargoLock = path.join(fixture, 'Cargo.lock');
  const npmLock = path.join(fixture, 'package-lock.json');
  const newCrate = path.join(fixture, 'crates', 'new-member', 'Cargo.toml');
  const newPackage = 'packages/new.member';
  const npmManifest = path.join(fixture, newPackage, 'package.json');
  const crateName = 'new-workspace-crate';

  fs.mkdirSync(path.dirname(newCrate), { recursive: true });
  fs.writeFileSync(newCrate, `[package]\nname = "${crateName}"\nversion.workspace = true\n`);
  const manifest = fs.readFileSync(cargoManifest, 'utf8');
  fs.writeFileSync(cargoManifest, manifest.replace('members = [', 'members = [\n  "crates/new-member",'));
  fs.appendFileSync(cargoLock, `\n[[package]]\nname = "${crateName}"\nversion = "${next}"\n`);
  fs.mkdirSync(path.dirname(npmManifest), { recursive: true });
  fs.writeFileSync(npmManifest, `${JSON.stringify({ name: 'new-workspace-package', version: next }, null, 2)}\n`);
  const lock = JSON.parse(fs.readFileSync(npmLock, 'utf8'));
  lock.packages[newPackage] = { version: next };
  fs.writeFileSync(npmLock, `${JSON.stringify(lock, null, 2)}\n`);

  assert.throws(() => checkVersions({ root: fixture }), (error) => {
    assert.match(error.message, /버전 불일치/);
    assert.ok(error.message.includes(`Cargo.lock (${crateName})`));
    assert.ok(error.message.includes(`${newPackage}/package.json`));
    assert.ok(error.message.includes(`package-lock.json (${newPackage})`));
    return true;
  });
  bumpVersion(next, { root: fixture });
  assert.equal(checkVersions({ root: fixture }), next);
});

test('버전 자리가 빠졌거나 입력 형식이 틀리면 파일을 쓰기 전에 중단한다', (t) => {
  const fixture = copyVersionFiles(t);
  const manifest = path.join(fixture, packageFile);
  const before = fs.readFileSync(manifest, 'utf8');

  assert.throws(() => bumpVersion('1.2', { root: fixture }), /X\.Y\.Z/);
  fs.unlinkSync(path.join(fixture, pdfModel));
  // Windows는 오류 문구의 경로 구분자가 `\\`라 슬래시로 맞춰 비교한다.
  assert.throws(() => bumpVersion(next, { root: fixture }), (error) => error.message.replaceAll('\\', '/').includes(pdfModel));
  assert.equal(fs.readFileSync(manifest, 'utf8'), before);
});
