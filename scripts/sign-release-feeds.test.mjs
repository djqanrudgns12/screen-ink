import assert from 'node:assert/strict';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { test } from 'node:test';
import { generateKeyPair, verifySignature } from './lib/minisign.mjs';
import { extractNotesFromMarkdown, extractRustPubkeys, generateWinExeFeed } from './sign-release-feeds.mjs';

test('Rust keys.rs에서 K1·K2 활성 공개키 2개를 추출한다', () => {
  const { active, revokedIds } = extractRustPubkeys();
  assert.equal(revokedIds.length, 0);
  assert.equal(active.length, 2);
  assert.equal(active[0].name, 'PUBKEY_CURRENT');
  assert.equal(active[1].name, 'PUBKEY_NEXT');
});

test('notes markdown 추출 및 피드·자산 minisign 서명 생성과 변조 감지를 수행한다', () => {
  const tmp = fs.mkdtempSync(path.join(os.tmpdir(), 'shookshok-feed-sign-'));
  try {
    const nsisPath = path.join(tmp, 'Shookshok_1.0.1_x64-setup.exe');
    const portPath = path.join(tmp, 'Shookshok_1.0.1_x64-portable.zip');
    fs.writeFileSync(nsisPath, Buffer.from('NSIS-PAYLOAD'));
    fs.writeFileSync(portPath, Buffer.from('PORTABLE-PAYLOAD'));

    const kp = generateKeyPair('test-sign-feed');
    const parsedNotes = extractNotesFromMarkdown(`
| 순서 | 상태 | 문구 | 글자 수 |
|---|---|---|---:|
| **노트 1** | 확정 | \`핵심 요약 1\` | 7 |
| **노트 2** | 확정 | \`핵심 요약 2\` | 7 |
| **노트 3** | 확정 | \`일반 수정 1\` | 7 |
`);
    assert.deepEqual(parsedNotes.notes, ['!핵심 요약 1', '!핵심 요약 2', '일반 수정 1']);

    const res = generateWinExeFeed({
      version: '1.0.1',
      releaseSeq: 5,
      nsisPath,
      portablePath: portPath,
      outDir: tmp,
      privateKeyInput: kp.secretPayload,
      pubkeys: [{ name: 'TEST', keyId: kp.keyId, publicKeyBase64: kp.publicKeyBase64 }],
      notes: parsedNotes.notes,
      notesEn: ['!Highlight 1'],
      authenticodePolicy: 'required',
    });

    assert.equal(res.feedObj.authenticode_policy, 'required');
    const feedBytes = fs.readFileSync(res.feedOut);
    const sigText = fs.readFileSync(res.sigOut, 'utf8');
    const verified = verifySignature(feedBytes, sigText, kp.publicKeyBase64);
    assert.equal(verified.trustedComment, 'shookshok|win|feed|5|1.0.1');

    const tampered = Buffer.from(feedBytes);
    tampered[5] ^= 0x01;
    assert.throws(() => verifySignature(tampered, sigText, kp.publicKeyBase64));

    const sums = fs.readFileSync(res.sumsOut, 'utf8');
    assert.match(sums, /Shookshok_1\.0\.1_x64-setup\.exe/);
    assert.match(sums, /Shookshok_1\.0\.1_x64-portable\.zip/);
    assert.match(sums, /latest-win-exe\.json\.minisig/);
  } finally {
    fs.rmSync(tmp, { recursive: true, force: true });
  }
});
