// PDF 생성용 내장 TTF 글꼴 및 공식 앱 아이콘 로더 (네트워크 요청 없음 — 로컬 파일/번들 에셋만 사용)

const PDF_FONT_URLS = {
  display: new URL('../fonts/pdf/Paperlogy-6SemiBold.ttf', import.meta.url),
  body: new URL('../fonts/pdf/Freesentation-4Regular.ttf', import.meta.url),
  bodyBold: new URL('../fonts/pdf/Freesentation-6SemiBold.ttf', import.meta.url),
  mono: new URL('../fonts/pdf/IBMPlexMono-Medium.ttf', import.meta.url),
  symbols: new URL('../fonts/pdf/Pretendard-Symbols.ttf', import.meta.url),
};

const PDF_FONT_NAMES = {
  display: 'Paperlogy-6SemiBold.ttf',
  body: 'Freesentation-4Regular.ttf',
  bodyBold: 'Freesentation-6SemiBold.ttf',
  mono: 'IBMPlexMono-Medium.ttf',
  symbols: 'Pretendard-Symbols.ttf',
};

const PDF_APP_ICON_URL = new URL('../icons/app-icon-128.png', import.meta.url);

/** @type {Promise<Record<keyof typeof PDF_FONT_URLS, Uint8Array>> | null} */
let cachedFontsPromise = null;

/** @type {Promise<Uint8Array | null> | null} */
let cachedIconPromise = null;

/**
 * PDF 임베딩용 글꼴이 WOFF2가 아닌 TrueType/OpenType 바이트인지 확인한다.
 * fontkit에 WOFF2를 넘기면 TTFSubset 단계에서 예외 후 내부 큐가 고착되는 문제를 원천 차단한다.
 * @param {Uint8Array} bytes
 * @param {string} filename
 */
export function assertTrueTypeBytes(bytes, filename) {
  if (!(bytes instanceof Uint8Array) || bytes.length < 12) {
    throw new Error(`PDF 글꼴 바이트가 비정상입니다: ${filename}`);
  }
  const tag =
    ((bytes[0] << 24) | (bytes[1] << 16) | (bytes[2] << 8) | bytes[3]) >>> 0;
  if (tag === 0x774f4632 || tag === 0x774f4646) {
    throw new Error(`PDF 글꼴이 WOFF/WOFF2 형식입니다(TTF 필요): ${filename}`);
  }
  const validSfnt = tag === 0x00010000 || tag === 0x74727565 || tag === 0x4f54544f;
  if (!validSfnt) {
    throw new Error(`알 수 없는 PDF 글꼴 헤더(0x${tag.toString(16)}): ${filename}`);
  }
  return bytes;
}

/**
 * 바이트 배열이 유효한 PNG 이미지인지 시그니처로 확인한다.
 * @param {Uint8Array} bytes
 * @returns {boolean}
 */
export function isPngBytes(bytes) {
  if (!(bytes instanceof Uint8Array) || bytes.length < 24) return false;
  return (
    bytes[0] === 0x89 &&
    bytes[1] === 0x50 &&
    bytes[2] === 0x4e &&
    bytes[3] === 0x47 &&
    bytes[4] === 0x0d &&
    bytes[5] === 0x0a &&
    bytes[6] === 0x1a &&
    bytes[7] === 0x0a
  );
}

async function readBinaryAsset(url, label) {
  if (url.protocol === 'file:' && typeof process !== 'undefined' && process.versions?.node) {
    const [{ readFile }, { fileURLToPath }] = await Promise.all([
      import(/* @vite-ignore */ 'node:fs/promises'),
      import(/* @vite-ignore */ 'node:url'),
    ]);
    const buf = await readFile(fileURLToPath(url));
    return new Uint8Array(buf.buffer, buf.byteOffset, buf.byteLength);
  }
  const res = await fetch(url.href);
  if (!res.ok) {
    throw new Error(`PDF 에셋 로드 실패: ${label} (${res.status})`);
  }
  return new Uint8Array(await res.arrayBuffer());
}

async function readFontAsset(role) {
  const filename = PDF_FONT_NAMES[role];
  const bytes = await readBinaryAsset(PDF_FONT_URLS[role], filename);
  return assertTrueTypeBytes(bytes, filename);
}

/**
 * 5종 TTF 부분 집합 바이트를 로드해 메모리에 캐시한다.
 * @returns {Promise<{ display: Uint8Array, body: Uint8Array, bodyBold: Uint8Array, mono: Uint8Array, symbols: Uint8Array }>}
 */
export function loadPdfFonts() {
  if (!cachedFontsPromise) {
    cachedFontsPromise = (async () => {
      const entries = await Promise.all(
        Object.keys(PDF_FONT_URLS).map(async (role) => [role, await readFontAsset(role)]),
      );
      return Object.fromEntries(entries);
    })().catch((err) => {
      cachedFontsPromise = null;
      throw err;
    });
  }
  return cachedFontsPromise;
}

/**
 * PDF 마스트헤드용 공식 앱 아이콘 PNG 바이트를 로드해 캐시한다.
 * 실패하거나 PNG 형식이 아니면 예외를 던지지 않고 `null`을 반환해 벡터 폴백 아이콘으로 대체할 수 있게 한다.
 * @returns {Promise<Uint8Array | null>}
 */
export function loadPdfAppIcon() {
  if (!cachedIconPromise) {
    cachedIconPromise = (async () => {
      try {
        const bytes = await readBinaryAsset(PDF_APP_ICON_URL, 'app-icon-128.png');
        return isPngBytes(bytes) ? bytes : null;
      } catch {
        return null;
      }
    })();
  }
  return cachedIconPromise;
}
