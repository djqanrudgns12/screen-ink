/**
 * PRD 12 §7 8대 릴리스 검증 스크립트.
 *
 * 모드:
 *   --check-version [--tag vX.Y.Z]       앱 소스·잠금 파일 버전과 선택한 태그가 일치하는지 검사
 *   --check-no-media-imports <exe|msix|zip>   Windows N 미디어 DLL 일반 가져오기 검사
 *   --check-store-pe <exe-or-msix>       Store PE/MSIX 내 외부 업데이터 문자열 0건 검사
 *   --local <dir> --tag vX.Y.Z           스테이징된 로컬 산출물 전체 검증
 *   --draft <tag> --require-mac          현재 태그의 Windows·Mac Draft 자산 검증
 *   --draft <tag> --windows-only         Windows Draft 자산과 재사용할 이전 Mac 피드 검증
 *   --live <tag>                         공개된 latest/download/ 피드 비인증 HTTP 검증
 */
import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { inflateRawSync } from 'node:zlib';
import { checkVersions } from './bump-version.mjs';
import { verifySignature } from './lib/minisign.mjs';
import { lintReleaseNotesMarkdown } from './release-notes-spec.mjs';
import { extractRustPubkeys } from './sign-release-feeds.mjs';

const REPO_URL = 'https://github.com/djqanrudgns12/screen-ink';
const DEFAULT_TELEMETRY_ENDPOINT = 'https://telemetry.ssamuniverse.com/v1/batch';
const FORBIDDEN_DEV_TRACE_STRINGS = [
  'SCREEN_INK_QA_ADDR',
  'SCREEN_INK_QA_TOKEN',
  'perf: lock',
];
const FORBIDDEN_STORE_STRINGS = [
  'latest-win-exe.json',
  'Shookshok-Updater',
  'releases/latest/download/latest-win-exe',
  ...FORBIDDEN_DEV_TRACE_STRINGS,
];
const FORBIDDEN_TELEMETRY_SECRET_STRINGS = [
  'phc_',
  'us.i.posthog.com',
  'eu.i.posthog.com',
];
const FORBIDDEN_PUBLIC_ASSET_PATTERNS = [
  /^latest-win\.json$/i,
  /\.appinstaller$/i,
  /\.msix$/i,
];
const REQUIRED_PORTABLE_ENTRIES = [
  'Shookshok.exe',
  'Shookshok.portable',
  'LICENSE',
  'elements/elements-manifest.json',
  'elements/THIRD-PARTY-NOTICES.txt',
  'elements/emoji-3d.pak',
  'elements/emoji-vec.pak',
  'elements/graphics.pak',
  'elements/illust.pak',
  'elements/icons.pak',
];

/**
 * 순수 Node.js로 ZIP 중앙 디렉터리와 엔트리 바이트 추출 기능을 제공한다(크로스플랫폼).
 * @param {Buffer} buf
 */
export function parseZipEntries(buf) {
  let eocdOffset = -1;
  const minOffset = Math.max(0, buf.length - 65557);
  for (let i = buf.length - 22; i >= minOffset; i -= 1) {
    if (buf.readUInt32LE(i) === 0x06054b50) {
      eocdOffset = i;
      break;
    }
  }
  if (eocdOffset < 0) {
    throw new Error('올바른 ZIP 파일이 아닙니다(EOCD 누락).');
  }
  let totalEntries = buf.readUInt16LE(eocdOffset + 10);
  let cdOffset = buf.readUInt32LE(eocdOffset + 16);
  // ZIP64(MakeAppx가 만드는 MSIX 포함): EOCD 값이 0xFFFF/0xFFFFFFFF이면 ZIP64 EOCD 로케이터 → ZIP64 EOCD에서 실제 값을 읽는다.
  const locatorOffset = eocdOffset - 20;
  if (locatorOffset >= 0 && buf.readUInt32LE(locatorOffset) === 0x07064b50) {
    const z64Offset = Number(buf.readBigUInt64LE(locatorOffset + 8));
    if (z64Offset + 56 > buf.length || buf.readUInt32LE(z64Offset) !== 0x06064b50) {
      throw new Error('ZIP64 끝 레코드가 손상되었습니다.');
    }
    totalEntries = Number(buf.readBigUInt64LE(z64Offset + 32));
    cdOffset = Number(buf.readBigUInt64LE(z64Offset + 48));
  }
  const entries = [];
  let ptr = cdOffset;
  for (let i = 0; i < totalEntries; i += 1) {
    if (ptr + 46 > buf.length || buf.readUInt32LE(ptr) !== 0x02014b50) {
      throw new Error('ZIP 중앙 디렉터리가 손상되었습니다.');
    }
    const method = buf.readUInt16LE(ptr + 10);
    let compressedSize = buf.readUInt32LE(ptr + 20);
    const uncompressedSize32 = buf.readUInt32LE(ptr + 24);
    const nameLen = buf.readUInt16LE(ptr + 28);
    const extraLen = buf.readUInt16LE(ptr + 30);
    const commentLen = buf.readUInt16LE(ptr + 32);
    let localHeaderOffset = buf.readUInt32LE(ptr + 42);
    const name = buf.subarray(ptr + 46, ptr + 46 + nameLen).toString('utf8');
    // ZIP64 확장 필드(0x0001): 0xFFFFFFFF인 값만 원래 크기·압축 크기·로컬 헤더 위치 순서로 들어 있다.
    let ex = ptr + 46 + nameLen;
    const exEnd = ex + extraLen;
    while (ex + 4 <= exEnd) {
      const id = buf.readUInt16LE(ex);
      const size = buf.readUInt16LE(ex + 2);
      if (id === 0x0001) {
        let p = ex + 4;
        if (uncompressedSize32 === 0xffffffff) p += 8;
        if (compressedSize === 0xffffffff) {
          compressedSize = Number(buf.readBigUInt64LE(p));
          p += 8;
        }
        if (localHeaderOffset === 0xffffffff) {
          localHeaderOffset = Number(buf.readBigUInt64LE(p));
        }
        break;
      }
      ex += 4 + size;
    }
    entries.push({ name, method, compressedSize, localHeaderOffset });
    ptr += 46 + nameLen + extraLen + commentLen;
  }
  return entries;
}

export function extractZipEntryBuffer(zipBuf, entry) {
  const lh = entry.localHeaderOffset;
  if (zipBuf.readUInt32LE(lh) !== 0x04034b50) {
    throw new Error(`ZIP 로컬 헤더 손상: ${entry.name}`);
  }
  const nameLen = zipBuf.readUInt16LE(lh + 26);
  const extraLen = zipBuf.readUInt16LE(lh + 28);
  const dataStart = lh + 30 + nameLen + extraLen;
  const compressed = zipBuf.subarray(dataStart, dataStart + entry.compressedSize);
  if (entry.method === 0) return Buffer.from(compressed);
  if (entry.method === 8) return inflateRawSync(compressed);
  throw new Error(`지원하지 않는 ZIP 압축 방식(${entry.method}): ${entry.name}`);
}

function findMatchingBytes(bytes, needles) {
  const hits = [];
  for (const needle of needles) {
    if (bytes.includes(Buffer.from(needle, 'utf8')) || bytes.includes(Buffer.from(needle, 'utf16le'))) {
      hits.push(needle);
    }
  }
  return hits;
}

function checkStoreManifest(raw, entries) {
  const manifests = entries.filter((e) => e.name.toLowerCase() === 'appxmanifest.xml');
  if (manifests.length !== 1) throw new Error('AppxManifest.xml의 Identity를 확인할 단일 매니페스트가 필요합니다.');

  // MakeAppx가 검증한 공용 템플릿에서 Package의 첫 자식인 Identity만 읽는다.
  const xml = extractZipEntryBuffer(raw, manifests[0]).toString('utf8').replace(/<!--[\s\S]*?-->/g, '');
  const identity = /^\s*(?:<\?xml\s[^?]*\?>\s*)?<Package(?:\s[^<>]*)?>\s*<Identity\s+([^<>]*?)\s*\/?>/.exec(xml);
  const attrs = identity ? [...identity[1].matchAll(/(?:^|\s+)([\w:.-]+)\s*=\s*(["'])(.*?)\2/gs)] : [];
  const names = attrs.filter(([, key]) => key === 'Name');
  const source = fs.readFileSync(new URL('../crates/ink-domain/src/package.rs', import.meta.url), 'utf8');
  const list = /pub const STORE_PACKAGE_PREFIXES:[^=]*=\s*&\[([^\]]*)\]/.exec(source);
  const prefixes = [...(list?.[1] ?? '').matchAll(/"([A-Za-z0-9.-]+_)"/g)].map((m) => m[1].toLowerCase());
  if (names.length !== 1 || !prefixes.includes(names[0][3].toLowerCase() + '_')) {
    throw new Error('AppxManifest.xml의 Identity Name이 지원하는 Store 패키지와 일치하지 않습니다.');
  }
}

function readExecutableBytes(targetPath, { verifyStoreManifest = false } = {}) {
  if (!fs.existsSync(targetPath)) {
    throw new Error(`바이너리를 찾을 수 없습니다: ${targetPath}`);
  }
  const st = fs.statSync(targetPath);
  if (st.isDirectory()) {
    const macOsDir = path.join(targetPath, 'Contents', 'MacOS');
    if (!fs.existsSync(macOsDir) || !fs.statSync(macOsDir).isDirectory()) {
      throw new Error(`실행 바이너리(.app/Contents/MacOS)를 찾지 못했습니다: ${targetPath}`);
    }
    const entries = fs
      .readdirSync(macOsDir, { withFileTypes: true })
      .filter((d) => d.isFile())
      .map((d) => d.name);
    const chosen = entries.find((n) => /^(?:screen-ink|shookshok)$/i.test(n)) || entries[0];
    if (!chosen) {
      throw new Error(`.app/Contents/MacOS 안에 실행 파일이 없습니다: ${targetPath}`);
    }
    return fs.readFileSync(path.join(macOsDir, chosen));
  }
  const raw = fs.readFileSync(targetPath);
  const lower = targetPath.toLowerCase();
  if (lower.endsWith('.msix') || lower.endsWith('.zip')) {
    const entries = parseZipEntries(raw);
    if (verifyStoreManifest && lower.endsWith('.msix')) checkStoreManifest(raw, entries);
    const exeEntry = entries.find((e) => /(?:^|\/)(?:screen-ink|shookshok)\.exe$/i.test(e.name));
    if (!exeEntry) {
      throw new Error(`MSIX/ZIP 안에서 앱 실행 파일(.exe)을 찾지 못했습니다: ${targetPath}`);
    }
    return extractZipEntryBuffer(raw, exeEntry);
  }
  return raw;
}

/** PE32/PE32+ 일반 가져오기 디렉터리만 읽는다. 지연 가져오기나 문자열 리터럴은 허용한다. */
function regularPeImports(pe) {
  if (pe.length < 64 || pe.readUInt16LE(0) !== 0x5a4d) throw new Error('잘못된 DOS 헤더');
  const nt = pe.readUInt32LE(0x3c);
  if (nt + 24 > pe.length || pe.readUInt32LE(nt) !== 0x4550) throw new Error('잘못된 PE 헤더');
  const optional = nt + 24;
  const sections = optional + pe.readUInt16LE(nt + 20);
  const count = pe.readUInt16LE(nt + 6);
  if (sections + 40 * count > pe.length) throw new Error('잘린 PE 섹션 표');
  const magic = pe.readUInt16LE(optional);
  if (magic !== 0x10b && magic !== 0x20b) throw new Error('알 수 없는 PE 형식');
  const directories = optional + (magic === 0x20b ? 112 : 96);
  if (directories > sections) throw new Error('잘린 PE 선택 헤더');
  const directoryCount = pe.readUInt32LE(directories - 4);
  if (directories + directoryCount * 8 > sections) throw new Error('잘린 PE 디렉터리 표');
  if (directoryCount < 2) return [];

  const imports = pe.readUInt32LE(directories + 8);
  const size = pe.readUInt32LE(directories + 12);
  if (!imports && !size) return [];
  // RVA를 파일 안의 범위로 바꾼다. 디스크에 저장되지 않은 가상 주소는 거부한다.
  function sectionBytes(rva) {
    for (let i = 0; i < count; i++) {
      const header = sections + 40 * i;
      const delta = rva - pe.readUInt32LE(header + 12);
      const rawSize = pe.readUInt32LE(header + 16);
      if (delta < 0 || delta >= rawSize) continue;
      const raw = pe.readUInt32LE(header + 20);
      if (raw + rawSize > pe.length) throw new Error('잘린 PE 섹션');
      return pe.subarray(raw + delta, raw + rawSize);
    }
    throw new Error('PE 가져오기 주소가 섹션 밖에 있습니다');
  }
  const table = sectionBytes(imports);
  if (size > table.length) throw new Error('잘린 PE 가져오기 표');
  const names = [];
  for (let offset = 0; offset + 20 <= size; offset += 20) {
    const descriptor = table.subarray(offset, offset + 20);
    if (descriptor.every((byte) => byte === 0)) return names;
    const name = sectionBytes(descriptor.readUInt32LE(12));
    const end = name.indexOf(0);
    if (end <= 0) throw new Error('잘못된 PE 가져오기 이름');
    names.push(name.toString('latin1', 0, end));
  }
  throw new Error('끝 표시가 없는 PE 가져오기 표');
}

function checkNoMediaImports(targetPath) {
  const imports = regularPeImports(readExecutableBytes(targetPath));
  const media = imports.filter((name) => /^(?:mfplat|mfreadwrite|mf|mfcore)\.dll$/i.test(name));
  if (media.length) throw new Error(`Windows 미디어 DLL 일반 가져오기 발견: ${media.join(', ')}`);
}

/**
 * Store EXE 또는 Store MSIX 내부 `screen-ink.exe`/`Shookshok.exe`에 외부 업데이터 문자열 및 텔레메트리 비밀값이 없는지 검사한다.
 * @param {string} targetPath
 */
export function checkStorePe(targetPath) {
  if (!fs.existsSync(targetPath)) {
    throw new Error(`Store 바이너리를 찾을 수 없습니다: ${targetPath}`);
  }
  const peBytes = readExecutableBytes(targetPath, { verifyStoreManifest: true });
  if (peBytes.length < 2 || peBytes.readUInt16LE(0) !== 0x5a4d) {
    throw new Error(`유효한 Windows PE 파일(MZ 헤더)이 아닙니다: ${targetPath}`);
  }
  const hits = findMatchingBytes(peBytes, FORBIDDEN_STORE_STRINGS);
  if (hits.length > 0) {
    throw new Error(`Store 격리 위반: ${targetPath} 안에 외부 업데이터 문자열 발견 -> ${hits.join(', ')}`);
  }
  const secretHits = findMatchingBytes(peBytes, FORBIDDEN_TELEMETRY_SECRET_STRINGS);
  if (secretHits.length > 0) {
    throw new Error(`Store 격리 위반 (텔레메트리 비밀값/직접 도메인): ${targetPath} -> ${secretHits.join(', ')}`);
  }
  return { ok: true, sizeBytes: peBytes.length };
}

function assertNoDevTraceStrings(bytes, label) {
  const hits = findMatchingBytes(bytes, FORBIDDEN_DEV_TRACE_STRINGS);
  if (hits.length > 0) {
    throw new Error(`운영 바이너리 금지 계측/QA 문자열 발견: ${label} -> ${hits.join(', ')}`);
  }
}

/**
 * 일반 릴리스 바이너리에 개발 계측(`perf-trace`) 및 `qa-harness` 문자열이 없는지 검사한다.
 * @param {string} targetPath
 */
export function checkReleaseBinary(targetPath) {
  const bytes = readExecutableBytes(targetPath);
  assertNoDevTraceStrings(bytes, targetPath);
  return { ok: true, sizeBytes: bytes.length };
}

/**
 * 텔레메트리 비밀값·PostHog 직접 도메인 비포함 및 프록시 엔드포인트 포함 여부를 검사한다.
 * @param {string} targetPath
 * @param {{ expectedEndpoint?: string, requireEndpoint?: boolean, expectedEnvironment?: string }} [opts]
 */
export function checkTelemetryBinary(targetPath, opts = {}) {
  const expectedEndpoint = opts.expectedEndpoint || DEFAULT_TELEMETRY_ENDPOINT;
  const requireEndpoint = opts.requireEndpoint !== false;
  const bytes = readExecutableBytes(targetPath);
  const secretHits = findMatchingBytes(bytes, FORBIDDEN_TELEMETRY_SECRET_STRINGS);
  if (secretHits.length > 0) {
    throw new Error(`텔레메트리 비밀값/직접 도메인 유출: ${targetPath} -> ${secretHits.join(', ')}`);
  }
  assertNoDevTraceStrings(bytes, targetPath);
  if (
    requireEndpoint &&
    !bytes.includes(Buffer.from(expectedEndpoint, 'utf8')) &&
    !bytes.includes(Buffer.from(expectedEndpoint, 'utf16le'))
  ) {
    throw new Error(`텔레메트리 프록시 엔드포인트 미포함: ${expectedEndpoint} (${targetPath})`);
  }
  if (opts.expectedEnvironment !== undefined) {
    const expected = opts.expectedEnvironment;
    if (!['production', 'test'].includes(expected) || !bytes.includes(Buffer.from(`shookshok-telemetry-env=${expected}`))) {
      throw new Error(`텔레메트리 환경 표식 미포함: ${expected} (${targetPath})`);
    }
  }
  return { ok: true, sizeBytes: bytes.length, endpoint: expectedEndpoint };
}

function sha256Hex(buf) {
  return createHash('sha256').update(buf).digest('hex');
}

function verifyWithAnyKey(bytes, sigText, pubkeys) {
  let lastErr;
  for (const pk of pubkeys) {
    try {
      return verifySignature(bytes, sigText, pk.publicKeyBase64);
    } catch (e) {
      lastErr = e;
    }
  }
  throw lastErr || new Error('일치하는 활성 공개키가 없습니다.');
}

function checkAuthenticodeStateWindows(filePath) {
  const escaped = filePath.replace(/'/g, "''");
  const script = `
    $sig = Get-AuthenticodeSignature -LiteralPath '${escaped}'
    [pscustomobject]@{
      status = [string]$sig.Status
      hasTimestamp = [bool]$sig.TimeStamperCertificate
    } | ConvertTo-Json -Compress
  `;
  const raw = execFileSync('powershell', ['-NoProfile', '-NonInteractive', '-Command', script], {
    encoding: 'utf8',
    windowsHide: true,
  });
  return JSON.parse(raw.trim());
}

/**
 * 스테이징 폴더(`--local`)에 모인 릴리스 자산을 PRD §7 규칙으로 전수 검사한다.
 */
export function verifyLocalStage({
  dir,
  tag,
  storeExe = null,
  storeMsix = null,
  requireMac = false,
  windowsOnly = false,
  expectSigned = false,
  expectUnsigned = false,
  rustKeysPath = null,
  pubkeys = null,
  allowLocalUrls = false,
  now = new Date(),
}) {
  if (requireMac && windowsOnly) {
    throw new Error('--require-mac과 --windows-only를 함께 쓸 수 없습니다.');
  }
  const version = String(tag ?? '').trim().replace(/^[vV]/, '');
  if (!/^\d+\.\d+\.\d+$/.test(version)) {
    throw new Error(`버전 태그 형식이 올바르지 않습니다(vX.Y.Z 필요): ${tag}`);
  }
  const files = fs.readdirSync(dir);
  for (const f of files) {
    if (FORBIDDEN_PUBLIC_ASSET_PATTERNS.some((re) => re.test(f))) {
      throw new Error(`공개 금지 자산이 포함되어 있습니다: ${f}`);
    }
  }

  const activePubkeys = pubkeys ?? (rustKeysPath ? extractRustPubkeys(rustKeysPath).active : extractRustPubkeys().active);

  const feedPath = path.join(dir, 'latest-win-exe.json');
  const feedSigPath = path.join(dir, 'latest-win-exe.json.minisig');
  if (!fs.existsSync(feedPath) || !fs.existsSync(feedSigPath)) {
    throw new Error('필수 피드(latest-win-exe.json / .minisig)가 누락되었습니다.');
  }
  const feedBytes = fs.readFileSync(feedPath);
  const feedSigText = fs.readFileSync(feedSigPath, 'utf8');
  const verifiedFeed = verifyWithAnyKey(feedBytes, feedSigText, activePubkeys);
  const feed = JSON.parse(feedBytes.toString('utf8'));

  if (feed.schema !== 1 || feed.product !== 'shookshok' || feed.os !== 'windows') {
    throw new Error(`latest-win-exe.json 헤더 불일치: schema=${feed.schema}, product=${feed.product}, os=${feed.os}`);
  }
  if (feed.version !== version) {
    throw new Error(`피드 version(${feed.version})과 태그(${version})가 다릅니다.`);
  }
  if (!Number.isInteger(feed.release_seq) || feed.release_seq < 1) {
    throw new Error(`release_seq가 올바르지 않습니다: ${feed.release_seq}`);
  }
  if (verifiedFeed.trustedComment !== `shookshok|win|feed|${feed.release_seq}|${version}`) {
    throw new Error(`피드 trusted comment 불일치: ${verifiedFeed.trustedComment}`);
  }
  const expiresMs = Date.parse(feed.expires_at);
  if (!Number.isFinite(expiresMs) || expiresMs <= now.getTime()) {
    throw new Error(`피드 만료 시각이 없거나 이미 만료되었습니다: ${feed.expires_at}`);
  }

  const expectedTargets = {
    'nsis-x64': `Shookshok_${version}_x64-setup.exe`,
    'portable-x64': `Shookshok_${version}_x64-portable.zip`,
  };
  const verifiedPaths = {};
  for (const [target, expectedName] of Object.entries(expectedTargets)) {
    const asset = feed.assets?.[target];
    if (!asset) {
      throw new Error(`피드 assets.${target} 항목이 누락되었습니다.`);
    }
    if (asset.filename !== expectedName) {
      throw new Error(`${target} 파일명 불일치: ${asset.filename} !== ${expectedName}`);
    }
    if (!allowLocalUrls && asset.url !== `${REPO_URL}/releases/download/v${version}/${expectedName}`) {
      throw new Error(`${target} 다운로드 URL 불일치: ${asset.url}`);
    }
    const assetFilePath = path.join(dir, expectedName);
    if (!fs.existsSync(assetFilePath)) {
      throw new Error(`필수 자산 파일이 없습니다: ${expectedName}`);
    }
    const buf = fs.readFileSync(assetFilePath);
    if (buf.length !== asset.size) {
      throw new Error(`${expectedName} 크기 불일치(${buf.length} !== ${asset.size})`);
    }
    const actualSha = sha256Hex(buf);
    if (actualSha !== String(asset.sha256).toLowerCase()) {
      throw new Error(`${expectedName} SHA-256 불일치`);
    }
    const verAsset = verifyWithAnyKey(buf, asset.signature, activePubkeys);
    const expectedComment = `shookshok|win|${target}|${version}|${expectedName}`;
    if (verAsset.trustedComment !== expectedComment) {
      throw new Error(`${expectedName} trusted comment 불일치: ${verAsset.trustedComment}`);
    }
    verifiedPaths[target] = { buf, sha256: actualSha, path: assetFilePath };
  }

  // 7. 포터블 ZIP 내부 구성(요소 팩 비어 있지 않음 및 SHOKELM1 헤더 포함) 및 금지 계측/QA 문자열 검사
  const portRawEntries = parseZipEntries(verifiedPaths['portable-x64'].buf);
  const portByName = new Map(portRawEntries.map((e) => [e.name, e]));
  for (const req of REQUIRED_PORTABLE_ENTRIES) {
    const entry = portByName.get(req);
    if (!entry) {
      throw new Error(`포터블 ZIP 안에 필수 파일(${req})이 없습니다.`);
    }
    if (req.startsWith('elements/')) {
      const entryBuf = extractZipEntryBuffer(verifiedPaths['portable-x64'].buf, entry);
      if (entryBuf.length === 0) {
        throw new Error(`포터블 ZIP 안의 필수 요소 파일(${req})이 비어 있습니다.`);
      }
      if (req.endsWith('.pak') && entryBuf.subarray(0, 8).toString('ascii') !== 'SHOKELM1') {
        throw new Error(`포터블 ZIP 안의 요소 팩(${req}) 헤더가 SHOKELM1이 아닙니다.`);
      }
    }
  }
  assertNoDevTraceStrings(verifiedPaths['nsis-x64'].buf, expectedTargets['nsis-x64']);
  const portExeEntry = portRawEntries.find((e) => e.name === 'Shookshok.exe');
  if (portExeEntry) {
    assertNoDevTraceStrings(
      extractZipEntryBuffer(verifiedPaths['portable-x64'].buf, portExeEntry),
      `${expectedTargets['portable-x64']}/Shookshok.exe`,
    );
  }

  // SHA256SUMS.txt 검사(모든 기재 파일 실존·해시 일치 및 필수 4종 포함 검증)
  const sumsPath = path.join(dir, 'SHA256SUMS.txt');
  if (!fs.existsSync(sumsPath)) {
    throw new Error('SHA256SUMS.txt가 누락되었습니다.');
  }
  const sumLines = fs
    .readFileSync(sumsPath, 'utf8')
    .split(/\r?\n/)
    .map((l) => l.trim())
    .filter(Boolean);
  const listedSumFiles = new Set();
  for (const line of sumLines) {
    const m = /^([0-9a-fA-F]{64})\s{2}(.+)$/.exec(line);
    if (!m) throw new Error(`SHA256SUMS.txt 형식 오류: ${line}`);
    if (path.basename(m[2]) !== m[2]) {
      throw new Error(`SHA256SUMS.txt 경로 이탈 오류: ${m[2]}`);
    }
    const fpath = path.join(dir, m[2]);
    if (!fs.existsSync(fpath)) {
      throw new Error(`SHA256SUMS.txt 기재 파일 누락: ${m[2]}`);
    }
    if (sha256Hex(fs.readFileSync(fpath)) !== m[1].toLowerCase()) {
      throw new Error(`SHA256SUMS.txt 해시 불일치: ${m[2]}`);
    }
    listedSumFiles.add(m[2]);
  }
  for (const reqSum of [
    expectedTargets['nsis-x64'],
    expectedTargets['portable-x64'],
    'latest-win-exe.json',
    'latest-win-exe.json.minisig',
  ]) {
    if (!listedSumFiles.has(reqSum)) {
      throw new Error(`SHA256SUMS.txt 필수 항목 누락: ${reqSum}`);
    }
  }

  // 3. Mac 피드 하위 호환(v0.4.0 파서 규격) 검사
  const macFeedPath = path.join(dir, 'latest-mac.json');
  if ((requireMac || windowsOnly) && !fs.existsSync(macFeedPath)) {
    throw new Error('latest-mac.json이 누락되었습니다.');
  }
  if (fs.existsSync(macFeedPath)) {
    const mac = JSON.parse(fs.readFileSync(macFeedPath, 'utf8'));
    if (typeof mac.version !== 'string' || !/^\d+\.\d+\.\d+$/.test(mac.version)) {
      throw new Error(`latest-mac.json version 형식 오류: ${mac.version}`);
    }
    const macUrl = String(mac.url || '');
    const validMacUrl = allowLocalUrls
      ? /^https?:\/\//i.test(macUrl)
      : macUrl.startsWith(`${REPO_URL}/releases/download/`);
    if (!validMacUrl || !macUrl.endsWith('.zip')) {
      throw new Error(`latest-mac.json url 규격 오류: ${mac.url}`);
    }
    if (!/^[0-9a-fA-F]{64}$/.test(String(mac.sha256 || ''))) {
      throw new Error('latest-mac.json sha256 형식 오류');
    }
    if (!Array.isArray(mac.notes) || !mac.notes.every((n) => typeof n === 'string')) {
      throw new Error('latest-mac.json notes는 문자열 배열(Vec<String>)이어야 구버전 맥 앱과 호환됩니다.');
    }
    if (requireMac && mac.version !== version) {
      throw new Error(`latest-mac.json version(${mac.version})과 태그(${version})가 다릅니다.`);
    }
    if (windowsOnly && mac.version.localeCompare(version, 'en', { numeric: true }) >= 0) {
      throw new Error(`Windows 전용 패치는 이전 latest-mac.json version이 필요합니다: ${mac.version}`);
    }
    const macZipName = `Shookshok_${mac.version}_aarch64.app.zip`;
    if (requireMac || windowsOnly) {
      const macZipUrlPath = `/v${mac.version}/${macZipName}`;
      if (allowLocalUrls ? !macUrl.endsWith(macZipUrlPath) : macUrl !== `${REPO_URL}/releases/download${macZipUrlPath}`) {
        throw new Error(`latest-mac.json ZIP URL 불일치: ${mac.url}`);
      }
    }
    if (requireMac) {
      const macDmgName = `Shookshok_${version}_aarch64.dmg`;
      const macZipPath = path.join(dir, macZipName);
      if (!fs.existsSync(macZipPath)) {
        throw new Error(`latest-mac.json이 가리키는 맥 번들 ZIP이 누락되었습니다: ${macZipName}`);
      }
      if (sha256Hex(fs.readFileSync(macZipPath)) !== String(mac.sha256).toLowerCase()) {
        throw new Error(`맥 번들 ZIP SHA-256 불일치: ${macZipName}`);
      }
      if (!fs.statSync(path.join(dir, macDmgName), { throwIfNoEntry: false })?.isFile()) {
        throw new Error(`필수 맥 DMG가 누락되었습니다: ${macDmgName}`);
      }
    }
  }

  // 5. Authenticode 검사 (Windows 호스트에서 요청 시)
  if ((expectSigned || expectUnsigned) && process.platform === 'win32') {
    const portTmp = fs.mkdtempSync(path.join(os.tmpdir(), 'shookshok-auth-'));
    try {
      const portEntries = parseZipEntries(verifiedPaths['portable-x64'].buf);
      const portExe = portEntries.find((e) => e.name === 'Shookshok.exe');
      const portExePath = path.join(portTmp, 'Shookshok.exe');
      fs.writeFileSync(portExePath, extractZipEntryBuffer(verifiedPaths['portable-x64'].buf, portExe));

      for (const p of [verifiedPaths['nsis-x64'].path, portExePath]) {
        const res = checkAuthenticodeStateWindows(p);
        if (expectSigned && (res.status !== 'Valid' || !res.hasTimestamp)) {
          throw new Error(`Authenticode 정식 서명 실패(${path.basename(p)}): ${JSON.stringify(res)}`);
        }
        if (expectUnsigned && res.status === 'Valid') {
          throw new Error(`무서명 다리판에 서명 파일이 섞여 있습니다(${path.basename(p)}).`);
        }
      }
    } finally {
      fs.rmSync(portTmp, { recursive: true, force: true });
    }
  }

  // 6. Store PE 격리 검사
  if (storeExe) checkStorePe(storeExe);
  if (storeMsix) checkStorePe(storeMsix);

  return { ok: true, version, releaseSeq: feed.release_seq };
}

function runDraftCheck(tag, opts) {
  const viewRaw = execFileSync('gh', ['release', 'view', tag, '--json', 'isDraft,assets'], { encoding: 'utf8' });
  const info = JSON.parse(viewRaw);
  if (!info.isDraft) {
    throw new Error(`${tag}는 이미 공개된 릴리스입니다(--draft 대상은 미공개 Draft여야 합니다).`);
  }
  const names = (info.assets || []).map((a) => a.name);
  for (const name of names) {
    if (FORBIDDEN_PUBLIC_ASSET_PATTERNS.some((re) => re.test(name))) {
      throw new Error(`Draft(${tag})에 공개 금지 자산이 포함되어 있습니다: ${name}`);
    }
  }
  const tmp = fs.mkdtempSync(path.join(os.tmpdir(), 'shookshok-draft-'));
  try {
    execFileSync('gh', ['release', 'download', tag, '--dir', tmp], { stdio: 'inherit' });
    return verifyLocalStage({ dir: tmp, tag, ...opts });
  } finally {
    fs.rmSync(tmp, { recursive: true, force: true });
  }
}

async function runLiveCheck(tag, opts) {
  const version = String(tag ?? '').trim().replace(/^[vV]/, '');
  const base = `${REPO_URL}/releases/latest/download`;
  const [feedResp, sigResp, macResp] = await Promise.all([
    fetch(`${base}/latest-win-exe.json`, { headers: { 'Cache-Control': 'no-cache' } }),
    fetch(`${base}/latest-win-exe.json.minisig`, { headers: { 'Cache-Control': 'no-cache' } }),
    fetch(`${base}/latest-mac.json`, { headers: { 'Cache-Control': 'no-cache' } }),
  ]);
  for (const [label, resp] of [
    ['latest-win-exe.json', feedResp],
    ['latest-win-exe.json.minisig', sigResp],
    ['latest-mac.json', macResp],
  ]) {
    if (!resp.ok) {
      throw new Error(`라이브 ${label} 응답 실패: HTTP ${resp.status}`);
    }
  }
  const feedBytes = Buffer.from(await feedResp.arrayBuffer());
  const sigText = await sigResp.text();
  const activePubkeys = opts.rustKeysPath ? extractRustPubkeys(opts.rustKeysPath).active : extractRustPubkeys().active;
  const verFeed = verifyWithAnyKey(feedBytes, sigText, activePubkeys);
  const feed = JSON.parse(feedBytes.toString('utf8'));
  if (feed.version !== version) {
    throw new Error(`라이브 Windows 피드 버전(${feed.version}) !== ${version}`);
  }
  if (verFeed.trustedComment !== `shookshok|win|feed|${feed.release_seq}|${version}`) {
    throw new Error(`라이브 피드 trusted comment 불일치: ${verFeed.trustedComment}`);
  }
  const mac = await macResp.json();
  if (!Array.isArray(mac.notes) || !String(mac.url || '').startsWith(`${REPO_URL}/releases/download/`)) {
    throw new Error('라이브 latest-mac.json 호환 형식 오류');
  }
  return { ok: true, version, macVersion: mac.version };
}

function parseCli(argv) {
  const flags = {};
  const bools = new Set(['check-version', 'require-mac', 'windows-only', 'expect-signed', 'expect-unsigned', 'allow-local-urls']);
  for (let i = 0; i < argv.length; i += 1) {
    const k = argv[i];
    if (!k.startsWith('--')) continue;
    const key = k.slice(2);
    if (bools.has(key)) {
      flags[key] = true;
    } else if (key === 'tag' && (!argv[i + 1] || argv[i + 1].startsWith('--'))) {
      flags.tag = '';
    } else if (i + 1 < argv.length) {
      flags[key] = argv[++i];
    }
  }
  return flags;
}

const isMain = Boolean(process.argv[1]) && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url);
if (isMain) {
  const flags = parseCli(process.argv.slice(2));
  const opts = {
    storeExe: flags['store-exe'] || null,
    storeMsix: flags['store-msix'] || null,
    requireMac: Boolean(flags['require-mac']),
    windowsOnly: Boolean(flags['windows-only']),
    expectSigned: Boolean(flags['expect-signed']),
    expectUnsigned: Boolean(flags['expect-unsigned']),
    rustKeysPath: flags['pubkeys-from-rust'] || null,
    allowLocalUrls: Boolean(flags['allow-local-urls']),
  };

  (async () => {
    if (flags['check-version']) {
      const version = checkVersions({ tag: flags.tag });
      console.log(`[release:verify] 소스 버전 v${version} 일치`);
      return;
    }
    if (flags['check-notes']) {
      const mdPath = path.resolve(flags['check-notes']);
      if (!fs.existsSync(mdPath)) {
        throw new Error(`릴리스 노트 파일을 찾지 못했습니다: ${flags['check-notes']}`);
      }
      const lint = lintReleaseNotesMarkdown(fs.readFileSync(mdPath, 'utf8'));
      if (!lint.ok) {
        throw new Error(`릴리스 노트 규격 위반:\n- ${lint.errors.join('\n- ')}`);
      }
      console.log(
        `[release:verify] 릴리스 노트 규격 통과 (${flags['check-notes']}, 항목=${lint.items.length}건, totalChanges=${lint.totalChanges})`,
      );
      return;
    }
    if (flags['check-no-media-imports']) {
      checkNoMediaImports(flags['check-no-media-imports']);
      console.log(`[release:verify] Windows 미디어 DLL 일반 가져오기 0건 (${flags['check-no-media-imports']})`);
      return;
    }
    if (flags['check-store-pe']) {
      const r = checkStorePe(flags['check-store-pe']);
      console.log(`[release:verify] Store 격리 검사 통과 (${flags['check-store-pe']}, ${r.sizeBytes} bytes)`);
      return;
    }
    if (flags['check-release-binary']) {
      const r = checkReleaseBinary(flags['check-release-binary']);
      console.log(`[release:verify] 릴리스 바이너리 계측/QA 금지 문자열 검사 통과 (${flags['check-release-binary']}, ${r.sizeBytes} bytes)`);
      return;
    }
    if (flags['check-telemetry-binary']) {
      const r = checkTelemetryBinary(flags['check-telemetry-binary'], {
        expectedEndpoint: flags['telemetry-endpoint'] || DEFAULT_TELEMETRY_ENDPOINT,
        expectedEnvironment: flags['telemetry-environment'] ?? 'production',
      });
      console.log(
        `[release:verify] 텔레메트리 바이너리 검사 통과 (${flags['check-telemetry-binary']}, ${r.sizeBytes} bytes, endpoint=${r.endpoint})`,
      );
      return;
    }
    if (flags.local) {
      checkVersions({ tag: flags.tag ?? '' });
      const r = verifyLocalStage({ dir: flags.local, tag: flags.tag, ...opts });
      console.log(`[release:verify] --local v${r.version} (seq=${r.releaseSeq}) 전체 통과`);
      return;
    }
    if (flags.draft) {
      const r = runDraftCheck(flags.draft, opts);
      console.log(`[release:verify] --draft v${r.version} 전체 통과`);
      return;
    }
    if (flags.live) {
      const r = await runLiveCheck(flags.live, opts);
      console.log(`[release:verify] --live v${r.version} (mac=${r.macVersion}) 전체 통과`);
      return;
    }
    console.error(
      '사용법: --check-version [--tag vX.Y.Z] | --check-notes <notes-md> | --check-no-media-imports <exe|msix|zip> | --check-store-pe <path> | --check-release-binary <path> | --check-telemetry-binary <path> [--telemetry-endpoint <url>] | --local <dir> --tag vX.Y.Z | --draft vX.Y.Z [--require-mac | --windows-only] | --live vX.Y.Z',
    );
    process.exit(1);
  })().catch((err) => {
    console.error(`[release:verify] 실패: ${err.message}`);
    process.exit(1);
  });
}
