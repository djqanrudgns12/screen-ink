import test from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { spawnSync } from 'node:child_process';

const SCRIPT = path.resolve(import.meta.dirname, 'mac-build-dmg.sh');
const REQUIRED_FILES = [
  'elements-manifest.json',
  'THIRD-PARTY-NOTICES.txt',
  'emoji-3d.pak',
  'emoji-vec.pak',
  'graphics.pak',
  'icons.pak',
  'illust.pak',
];

function makeBundle(files) {
  const root = fs.mkdtempSync(path.join(os.tmpdir(), 'shookshok-mac-dmg-test-'));
  const app = path.join(root, 'Shookshok.app');
  const elemDir = path.join(app, 'Contents', 'Resources', 'elements');
  fs.mkdirSync(elemDir, { recursive: true });
  for (const [name, content] of files) {
    fs.writeFileSync(path.join(elemDir, name), content);
  }
  return { root, app };
}

function runVerify(appPath) {
  return spawnSync('sh', [SCRIPT, '--verify-elements', appPath], {
    encoding: 'utf8',
  });
}

test(
  'mac-build-dmg.sh --verify-elements는 필수 요소 7개가 모두 비어있지 않을 때만 통과한다',
  { skip: process.platform === 'win32' },
  () => {
    const okBundle = makeBundle(REQUIRED_FILES.map((name) => [name, 'non-empty']));
    try {
      const res = runVerify(okBundle.app);
      assert.equal(res.status, 0, `expected exit 0, got ${res.status}: ${res.stderr}`);
    } finally {
      fs.rmSync(okBundle.root, { recursive: true, force: true });
    }

    for (const missing of REQUIRED_FILES) {
      const partial = makeBundle(
        REQUIRED_FILES.filter((name) => name !== missing).map((name) => [name, 'non-empty']),
      );
      try {
        const res = runVerify(partial.app);
        assert.notEqual(res.status, 0, `${missing} 누락 시 실패해야 한다`);
        assert.match(res.stderr, new RegExp(missing.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')));
      } finally {
        fs.rmSync(partial.root, { recursive: true, force: true });
      }
    }

    const zeroFile = makeBundle(
      REQUIRED_FILES.map((name) => [name, name === 'icons.pak' ? '' : 'non-empty']),
    );
    try {
      const res = runVerify(zeroFile.app);
      assert.notEqual(res.status, 0, '크기 0 파일이 있으면 실패해야 한다');
      assert.match(res.stderr, /icons\.pak/);
    } finally {
      fs.rmSync(zeroFile.root, { recursive: true, force: true });
    }
  },
);
