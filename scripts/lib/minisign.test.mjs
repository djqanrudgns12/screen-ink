import assert from 'node:assert/strict';
import test from 'node:test';
import { decodePublicKey, generateKeyPair, signData, verifySignature } from './minisign.mjs';

test('minisign 키쌍 생성·서명·검증이 왕복 동작한다', () => {
  const pair = generateKeyPair('shookshok-test-k1');
  const decoded = decodePublicKey(pair.publicKeyText);
  assert.equal(decoded.keyId, pair.keyId);
  assert.equal(decoded.publicKeyBase64, pair.publicKeyBase64);

  const payload = Buffer.from('hello shookshok updater payload');
  const comment = 'shookshok|win|nsis-x64|1.0.1|Shookshok_1.0.1_x64-setup.exe';
  const sig = signData(payload, pair.secretPayload, comment);

  const verified = verifySignature(payload, sig, pair.publicKeyBase64);
  assert.equal(verified.keyId, pair.keyId);
  assert.equal(verified.trustedComment, comment);
});

test('본문이나 trusted comment 또는 키가 다르면 검증을 거부한다', () => {
  const k1 = generateKeyPair('k1');
  const k2 = generateKeyPair('k2');
  const payload = Buffer.from('original-bytes');
  const comment = 'shookshok|win|feed|1|1.0.1';
  const sig = signData(payload, k1.secretPayload, comment);

  assert.throws(() => verifySignature(Buffer.from('tampered-bytes'), sig, k1.publicKeyBase64));
  assert.throws(() => verifySignature(payload, sig.replace(comment, 'shookshok|win|feed|1|1.0.0'), k1.publicKeyBase64));
  assert.throws(() => verifySignature(payload, sig, k2.publicKeyBase64));
});
