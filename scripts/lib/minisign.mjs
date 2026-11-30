/**
 * 순수 Node.js(`node:crypto`) 기반 minisign(Ed25519 + BLAKE2b-512) 서명·검증 유틸.
 * Rust `minisign-verify 0.2.5`의 `PublicKey::from_base64` / `Signature::decode` / `verify_stream`과 호환된다.
 */
import { createHash, createPrivateKey, createPublicKey, generateKeyPairSync, randomBytes, sign, verify } from 'node:crypto';

const ED25519_SPKI_PREFIX = Buffer.from('302a300506032b6570032100', 'hex');
const TRUSTED_PREFIX = 'trusted comment: ';
const UNTRUSTED_PREFIX = 'untrusted comment: ';
const ALG_PUBLIC = Buffer.from('Ed', 'latin1'); // 0x45, 0x64
const ALG_PREHASH = Buffer.from('ED', 'latin1'); // 0x45, 0x44

/**
 * 2줄 공개키 파일 텍스트 또는 1줄 base64 문자열에서 `{ keyId, key, publicKeyBase64 }`를 파싱한다.
 * @param {string} input
 */
export function decodePublicKey(input) {
  const trimmed = String(input ?? '').trim();
  if (!trimmed) throw new Error('공개키가 비어 있습니다.');
  const b64 = trimmed.startsWith(UNTRUSTED_PREFIX)
    ? (trimmed.split(/\r?\n/)[1] || '').trim()
    : trimmed;
  const raw = Buffer.from(b64, 'base64');
  if (raw.length !== 42) {
    throw new Error(`공개키 길이가 올바르지 않습니다(${raw.length}).`);
  }
  const alg = raw.subarray(0, 2).toString('latin1');
  if (alg !== 'Ed' && alg !== 'ED') {
    throw new Error(`지원하지 않는 공개키 알고리즘입니다: ${alg}`);
  }
  return {
    keyId: raw.subarray(2, 10).toString('hex'),
    keyIdBytes: Buffer.from(raw.subarray(2, 10)),
    key: Buffer.from(raw.subarray(10, 42)),
    publicKeyBase64: raw.toString('base64'),
  };
}

/**
 * 4줄 minisign 서명 문자열을 파싱한다.
 * @param {string} signatureText
 */
export function decodeSignature(signatureText) {
  const lines = String(signatureText ?? '').trim().split(/\r?\n/);
  if (lines.length < 4) {
    throw new Error('minisign 서명은 4줄 형식이어야 합니다.');
  }
  const untrustedLine = lines[0];
  if (!untrustedLine.startsWith(UNTRUSTED_PREFIX)) {
    throw new Error('minisign 서명 1행 형식이 잘못되었습니다.');
  }
  const raw = Buffer.from(lines[1].trim(), 'base64');
  const trustedLine = lines[2];
  const globalSignature = Buffer.from(lines[3].trim(), 'base64');
  if (raw.length !== 74 || !trustedLine.startsWith(TRUSTED_PREFIX) || globalSignature.length !== 64) {
    throw new Error('minisign 서명 본문 형식이 올바르지 않습니다.');
  }
  const algorithm = raw.subarray(0, 2).toString('latin1');
  if (algorithm !== 'ED' && algorithm !== 'Ed') {
    throw new Error(`알 수 없는 서명 알고리즘입니다: ${algorithm}`);
  }
  return {
    algorithm,
    isPrehashed: algorithm === 'ED',
    keyId: raw.subarray(2, 10).toString('hex'),
    signature: Buffer.from(raw.subarray(10, 74)),
    trustedComment: trustedLine.slice(TRUSTED_PREFIX.length),
    globalSignature,
  };
}

/**
 * 새 Ed25519 minisign 키쌍을 생성한다.
 * @param {string} [comment]
 */
export function generateKeyPair(comment = 'shookshok updater key') {
  const cleanComment = String(comment).replace(/[\r\n]/g, ' ').trim();
  const keyIdBytes = randomBytes(8);
  const { publicKey, privateKey } = generateKeyPairSync('ed25519');
  const spki = publicKey.export({ format: 'der', type: 'spki' });
  if (spki.length !== ED25519_SPKI_PREFIX.length + 32 || !spki.subarray(0, ED25519_SPKI_PREFIX.length).equals(ED25519_SPKI_PREFIX)) {
    throw new Error('예상치 못한 Ed25519 SPKI 형식입니다.');
  }
  const rawPub32 = spki.subarray(ED25519_SPKI_PREFIX.length);
  const pubPayload = Buffer.concat([ALG_PUBLIC, keyIdBytes, rawPub32]);
  const publicKeyBase64 = pubPayload.toString('base64');
  const publicKeyText = `${UNTRUSTED_PREFIX}${cleanComment}\n${publicKeyBase64}\n`;
  const keyId = keyIdBytes.toString('hex');
  const privateKeyPem = privateKey.export({ format: 'pem', type: 'pkcs8' }).toString();

  return {
    keyId,
    publicKeyBase64,
    publicKeyText,
    secretPayload: {
      format: 'shookshok-minisign-sk-v1',
      keyId,
      publicKeyBase64,
      privateKeyPem,
      createdAt: new Date().toISOString(),
    },
  };
}

/**
 * 개인키 JSON 객체 또는 문자열을 파싱한다.
 * @param {string | { keyId: string, privateKeyPem: string, publicKeyBase64?: string }} secretInput
 */
export function parseSecretKey(secretInput) {
  const parsed = typeof secretInput === 'string' ? JSON.parse(secretInput) : secretInput;
  if (!parsed || parsed.format !== 'shookshok-minisign-sk-v1' || typeof parsed.privateKeyPem !== 'string' || typeof parsed.keyId !== 'string') {
    throw new Error('지원하지 않는 업데이터 개인키 형식입니다.');
  }
  const keyIdBytes = Buffer.from(parsed.keyId, 'hex');
  if (keyIdBytes.length !== 8) {
    throw new Error('개인키 keyId 길이가 올바르지 않습니다.');
  }
  return {
    keyId: parsed.keyId.toLowerCase(),
    keyIdBytes,
    publicKeyBase64: parsed.publicKeyBase64 || '',
    privateKey: createPrivateKey(parsed.privateKeyPem),
  };
}

/**
 * 데이터에 대해 pre-hashed(`ED`) 4줄 minisign 서명을 생성한다.
 * @param {Buffer | Uint8Array} data
 * @param {string | { keyId: string, privateKeyPem: string, publicKeyBase64?: string }} secretInput
 * @param {string} trustedComment
 * @param {string} [untrustedComment]
 */
export function signData(data, secretInput, trustedComment, untrustedComment = 'signature from shookshok updater key') {
  const sk = parseSecretKey(secretInput);
  const cleanTrusted = String(trustedComment ?? '').replace(/[\r\n]/g, ' ');
  const cleanUntrusted = String(untrustedComment).replace(/[\r\n]/g, ' ');
  if (!cleanTrusted) {
    throw new Error('trusted comment는 비어 있을 수 없습니다.');
  }
  const digest = createHash('blake2b512').update(data).digest();
  const sig = sign(null, digest, sk.privateKey);
  const line2 = Buffer.concat([ALG_PREHASH, sk.keyIdBytes, sig]).toString('base64');
  const globalInput = Buffer.concat([sig, Buffer.from(cleanTrusted, 'utf8')]);
  const globalSig = sign(null, globalInput, sk.privateKey).toString('base64');

  return `${UNTRUSTED_PREFIX}${cleanUntrusted}\n${line2}\n${TRUSTED_PREFIX}${cleanTrusted}\n${globalSig}\n`;
}

/**
 * 데이터와 4줄 minisign 서명을 공개키(1줄 base64 또는 2줄 pub 텍스트)로 검증한다.
 * @param {Buffer | Uint8Array} data
 * @param {string} signatureText
 * @param {string} publicKeyInput
 */
export function verifySignature(data, signatureText, publicKeyInput) {
  const pk = decodePublicKey(publicKeyInput);
  const sig = decodeSignature(signatureText);
  if (sig.keyId !== pk.keyId) {
    throw new Error(`서명 키 ID(${sig.keyId})가 공개키(${pk.keyId})와 일치하지 않습니다.`);
  }
  const keyObj = createPublicKey({
    key: Buffer.concat([ED25519_SPKI_PREFIX, pk.key]),
    format: 'der',
    type: 'spki',
  });
  const payload = sig.isPrehashed ? createHash('blake2b512').update(data).digest() : Buffer.from(data);
  if (!verify(null, payload, keyObj, sig.signature)) {
    throw new Error('파일 또는 데이터 본문이 서명과 일치하지 않습니다.');
  }
  const globalInput = Buffer.concat([sig.signature, Buffer.from(sig.trustedComment, 'utf8')]);
  if (!verify(null, globalInput, keyObj, sig.globalSignature)) {
    throw new Error('trusted comment 전역 서명이 일치하지 않습니다.');
  }
  return {
    keyId: sig.keyId,
    trustedComment: sig.trustedComment,
  };
}
