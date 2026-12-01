/**
 * Windows 릴리스 피드(`latest-win-exe.json`, `.minisig`, `SHA256SUMS.txt`) 생성 및 이중 서명 검증기.
 *
 * 사용:
 *   node scripts/sign-release-feeds.mjs \
 *     --version 1.0.0 --release-seq 1 \
 *     --nsis dist/Shookshok_1.0.0_x64-setup.exe \
 *     --portable dist/Shookshok_1.0.0_x64-portable.zip \
 *     --out-dir dist/feeds \
 *     [--notes-file docs/release/notes-1.0.0.md] \
 *     [--key-file C:/Users/User/.tauri/shookshok-updater-k1.key] \
 *     [--authenticode-policy optional|required]
 */
import { createHash } from 'node:crypto';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { decodePublicKey, parseSecretKey, signData, verifySignature } from './lib/minisign.mjs';

const REPO_URL = 'https://github.com/djqanrudgns12/screen-ink';
const DEFAULT_RUST_KEYS_PATH = path.resolve(
  path.dirname(fileURLToPath(import.meta.url)),
  '..',
  'crates',
  'ink-platform-windows',
  'src',
  'updater',
  'keys.rs',
);

/**
 * Rust `updater/keys.rs` 소스에서 활성 공개키(`PUBKEY_CURRENT`, `PUBKEY_NEXT` 중 비폐기 키)를 추출한다.
 * @param {string} [keysRsPath]
 * @returns {{ active: Array<{ name: string, keyId: string, publicKeyBase64: string }>, revokedIds: string[] }}
 */
export function extractRustPubkeys(keysRsPath = DEFAULT_RUST_KEYS_PATH) {
  const src = fs.readFileSync(keysRsPath, 'utf8');
  const revokedMatch = /pub const REVOKED_KEY_IDS:\s*&\[&str\]\s*=\s*&\[([^\]]*)\]/s.exec(src);
  const revokedIds = [];
  if (revokedMatch) {
    for (const m of revokedMatch[1].matchAll(/"([0-9a-fA-F]+)"/g)) {
      revokedIds.push(m[1].toLowerCase());
    }
  }
  const active = [];
  for (const constName of ['PUBKEY_CURRENT', 'PUBKEY_NEXT']) {
    const m = new RegExp(`pub const ${constName}:\\s*&str\\s*=\\s*"([^"]+)"`).exec(src);
    if (m) {
      const pk = decodePublicKey(m[1]);
      if (!revokedIds.includes(pk.keyId)) {
        active.push({ name: constName, keyId: pk.keyId, publicKeyBase64: pk.publicKeyBase64 });
      }
    }
  }
  if (active.length === 0) {
    throw new Error(`활성 업데이터 공개키를 찾지 못했습니다: ${keysRsPath}`);
  }
  return { active, revokedIds };
}

/**
 * `docs/release/notes-<ver>.md`에서 한/영 요약 노트(최대 5줄)를 추출한다.
 * 섹션 1 표(`| **노트 N** | ... | \`...\` |`)와 섹션 2/3 첫 불릿을 우선 지원한다.
 * @param {string} markdown
 * @returns {{ notes: string[], notesEn: string[] }}
 */
export function extractNotesFromMarkdown(markdown) {
  const clean = (s) =>
    String(s ?? '')
      .replace(/\*\*/g, '')
      .replace(/`/g, '')
      .trim();

  const notes = [];
  const tableRows = [...markdown.matchAll(/^\|\s*\*\*노트\s*\d+\*\*[^|]*\|\s*[^|]*\|\s*`([^`]+)`/gm)];
  for (const m of tableRows) {
    const line = clean(m[1]);
    if (line && notes.length < 5) {
      notes.push(notes.length < 2 ? `!${line}` : line);
    }
  }

  const koSectionMatch = /###\s*바뀐 점[^\n]*\n([\s\S]*?)(?:\n---|\n##\s|$)/.exec(markdown);
  if (notes.length === 0 && koSectionMatch) {
    for (const m of koSectionMatch[1].matchAll(/^-\s+\*\*([^*]+)\*\*/gm)) {
      const line = clean(m[1]);
      if (line && notes.length < 5) {
        notes.push(notes.length < 2 ? `!${line}` : line);
      }
    }
  }

  const notesEn = [];
  const enSectionMatch = /###\s*What's Changed[^\n]*\n([\s\S]*?)(?:\n---|\n##\s|$)/.exec(markdown);
  if (enSectionMatch) {
    for (const m of enSectionMatch[1].matchAll(/^-\s+\*\*([^*]+)\*\*/gm)) {
      const line = clean(m[1]);
      if (line && notesEn.length < 5) {
        notesEn.push(notesEn.length < 2 ? `!${line}` : line);
      }
    }
  }

  return { notes, notesEn };
}

function sha256Buffer(buf) {
  return createHash('sha256').update(buf).digest('hex');
}

function parseVersionArg(raw) {
  const clean = String(raw ?? '').trim().replace(/^[vV]/, '');
  if (!/^\d+\.\d+\.\d+$/.test(clean)) {
    throw new Error(`유효한 X.Y.Z 버전 형식이 아닙니다: ${raw}`);
  }
  return clean;
}

/**
 * Windows 정적 피드(`latest-win-exe.json`), 동반 서명(`.minisig`), `SHA256SUMS.txt`를 생성하고 검증한다.
 */
export function generateWinExeFeed({
  version: rawVersion,
  releaseSeq,
  nsisPath,
  portablePath,
  outDir,
  privateKeyInput,
  rustKeysPath = DEFAULT_RUST_KEYS_PATH,
  pubkeys = null,
  notes = null,
  notesEn = null,
  notesFile = null,
  authenticodePolicy = 'optional',
  minInappVersion = '0.5.0',
  expiresDays = 180,
  nowDate = new Date(),
  urlBase = `${REPO_URL}/releases/download`,
  extraChecksumPaths = [],
}) {
  const version = parseVersionArg(rawVersion);
  const seq = Number(releaseSeq);
  if (!Number.isInteger(seq) || seq < 1) {
    throw new Error(`releaseSeq는 1 이상 정수여야 합니다: ${releaseSeq}`);
  }
  if (authenticodePolicy !== 'optional' && authenticodePolicy !== 'required') {
    throw new Error(`authenticodePolicy는 optional 또는 required여야 합니다: ${authenticodePolicy}`);
  }

  const sk = parseSecretKey(privateKeyInput);
  const activePubkeys = pubkeys ?? extractRustPubkeys(rustKeysPath).active;
  const matchingPub = activePubkeys.find((k) => k.keyId === sk.keyId);
  if (!matchingPub) {
    throw new Error(
      `서명 개인키(${sk.keyId})가 내장된 활성 공개키 목록(${activePubkeys.map((k) => k.keyId).join(', ')})에 없습니다.`,
    );
  }

  let resolvedNotes = Array.isArray(notes) && notes.length > 0 ? notes : null;
  let resolvedNotesEn = Array.isArray(notesEn) && notesEn.length > 0 ? notesEn : null;
  if ((!resolvedNotes || !resolvedNotesEn) && notesFile && fs.existsSync(notesFile)) {
    const parsed = extractNotesFromMarkdown(fs.readFileSync(notesFile, 'utf8'));
    if (!resolvedNotes && parsed.notes.length > 0) resolvedNotes = parsed.notes;
    if (!resolvedNotesEn && parsed.notesEn.length > 0) resolvedNotesEn = parsed.notesEn;
  }
  if (!resolvedNotes) {
    resolvedNotes = [`!슉쇽 v${version} 업데이트`];
  }
  if (!resolvedNotesEn) {
    resolvedNotesEn = [`!ShookShok v${version} update`];
  }

  const nsisBytes = fs.readFileSync(nsisPath);
  const nsisFilename = path.basename(nsisPath);
  const nsisSha = sha256Buffer(nsisBytes);
  const nsisTrusted = `shookshok|win|nsis-x64|${version}|${nsisFilename}`;
  const nsisSig = signData(nsisBytes, privateKeyInput, nsisTrusted);

  const portableBytes = fs.readFileSync(portablePath);
  const portableFilename = path.basename(portablePath);
  const portableSha = sha256Buffer(portableBytes);
  const portableTrusted = `shookshok|win|portable-x64|${version}|${portableFilename}`;
  const portableSig = signData(portableBytes, privateKeyInput, portableTrusted);

  const baseClean = String(urlBase).replace(/\/+$/, '');
  const assetUrl = (filename) =>
    baseClean.includes('{version}')
      ? `${baseClean.replace('{version}', version)}/${filename}`
      : `${baseClean}/v${version}/${filename}`;

  const pubIso = nowDate.toISOString().replace(/\.\d{3}Z$/, 'Z');
  const expDate = new Date(nowDate.getTime() + Number(expiresDays) * 86_400_000);
  const expIso = expDate.toISOString().replace(/\.\d{3}Z$/, 'Z');

  const feedObj = {
    schema: 1,
    product: 'shookshok',
    os: 'windows',
    release_seq: seq,
    version,
    pub_date: pubIso,
    expires_at: expIso,
    min_inapp_version: String(minInappVersion),
    authenticode_policy: authenticodePolicy,
    notes: resolvedNotes,
    notes_en: resolvedNotesEn,
    release_url: `${REPO_URL}/releases/tag/v${version}`,
    assets: {
      'nsis-x64': {
        filename: nsisFilename,
        url: assetUrl(nsisFilename),
        size: nsisBytes.length,
        sha256: nsisSha,
        signature: nsisSig,
      },
      'portable-x64': {
        filename: portableFilename,
        url: assetUrl(portableFilename),
        size: portableBytes.length,
        sha256: portableSha,
        signature: portableSig,
      },
    },
  };

  const feedJsonText = `${JSON.stringify(feedObj, null, 2)}\n`;
  const feedBytes = Buffer.from(feedJsonText, 'utf8');
  const feedTrusted = `shookshok|win|feed|${seq}|${version}`;
  const feedSig = signData(feedBytes, privateKeyInput, feedTrusted);

  // 자체 교차 검증(서명 <-> 내장 공개키)
  const feedVer = verifySignature(feedBytes, feedSig, matchingPub.publicKeyBase64);
  const nsisVer = verifySignature(nsisBytes, nsisSig, matchingPub.publicKeyBase64);
  const portVer = verifySignature(portableBytes, portableSig, matchingPub.publicKeyBase64);
  if (feedVer.trustedComment !== feedTrusted || nsisVer.trustedComment !== nsisTrusted || portVer.trustedComment !== portableTrusted) {
    throw new Error('생성된 minisign trusted comment 자체 검증에 실패했습니다.');
  }

  fs.mkdirSync(outDir, { recursive: true });
  const feedOut = path.join(outDir, 'latest-win-exe.json');
  const sigOut = path.join(outDir, 'latest-win-exe.json.minisig');
  fs.writeFileSync(feedOut, feedBytes);
  fs.writeFileSync(sigOut, feedSig, 'utf8');

  const checksumEntries = [
    { filename: nsisFilename, sha256: nsisSha },
    { filename: portableFilename, sha256: portableSha },
    { filename: 'latest-win-exe.json', sha256: sha256Buffer(feedBytes) },
    { filename: 'latest-win-exe.json.minisig', sha256: sha256Buffer(Buffer.from(feedSig, 'utf8')) },
  ];
  for (const extra of extraChecksumPaths) {
    if (extra && fs.existsSync(extra)) {
      checksumEntries.push({
        filename: path.basename(extra),
        sha256: sha256Buffer(fs.readFileSync(extra)),
      });
    }
  }
  const sumsText = checksumEntries.map((e) => `${e.sha256}  ${e.filename}\n`).join('');
  const sumsOut = path.join(outDir, 'SHA256SUMS.txt');
  fs.writeFileSync(sumsOut, sumsText, 'utf8');

  return {
    version,
    releaseSeq: seq,
    keyId: sk.keyId,
    feedOut,
    sigOut,
    sumsOut,
    feedObj,
  };
}

function parseArgs(argv) {
  const args = {};
  const extra = [];
  for (let i = 0; i < argv.length; i += 1) {
    const cur = argv[i];
    if (cur === '--extra' && i + 1 < argv.length) {
      extra.push(argv[++i]);
      continue;
    }
    if (cur.startsWith('--') && i + 1 < argv.length) {
      args[cur.slice(2)] = argv[++i];
    }
  }
  return { args, extra };
}

const isMain = Boolean(process.argv[1]) && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url);
if (isMain) {
  const { args, extra } = parseArgs(process.argv.slice(2));
  const rawKey = args['key-file']
    ? fs.readFileSync(args['key-file'], 'utf8')
    : process.env.SHOOKSHOK_UPDATER_PRIVATE_KEY;
  if (!rawKey) {
    console.error('오류: --key-file 또는 SHOOKSHOK_UPDATER_PRIVATE_KEY 환경 변수가 필요합니다.');
    process.exit(1);
  }
  const res = generateWinExeFeed({
    version: args.version,
    releaseSeq: Number(args['release-seq']),
    nsisPath: args.nsis,
    portablePath: args.portable,
    outDir: args['out-dir'],
    privateKeyInput: rawKey,
    rustKeysPath: args['pubkeys-from-rust'] || DEFAULT_RUST_KEYS_PATH,
    notesFile: args['notes-file'] || null,
    authenticodePolicy: args['authenticode-policy'] || 'optional',
    minInappVersion: args['min-inapp-version'] || '0.5.0',
    expiresDays: args['expires-days'] ? Number(args['expires-days']) : 180,
    urlBase: args['url-base'] || `${REPO_URL}/releases/download`,
    extraChecksumPaths: extra,
  });
  console.log(
    `[release:feeds] v${res.version} (seq=${res.releaseSeq}, keyId=${res.keyId}) 생성·검증 완료 -> ${res.outDir ?? path.dirname(res.feedOut)}`,
  );
}
