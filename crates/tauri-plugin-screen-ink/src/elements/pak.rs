//! 분할 `.pak` (`SHOKELM1`) 바이너리 파서 및 지연 에셋 로더.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

pub const PAK_MAGIC: &[u8; 8] = b"SHOKELM1";
pub const HEADER_SIZE: usize = 36;
pub const SUPPORTED_FORMAT_VER: u16 = 1;
pub const FLAG_INDEX_ZSTD: u16 = 1 << 0;
pub const COMP_STORE: u8 = 0;
pub const COMP_DEFLATE_RAW: u8 = 2;
pub const COMP_ZSTD: u8 = 3;
pub const COMP_ZSTD_BLOCK: u8 = 4;
const MAX_DECOMPRESSED_INDEX_BYTES: usize = 64 * 1024 * 1024;
const MAX_DECOMPRESSED_PAYLOAD_BYTES: usize = 16 * 1024 * 1024;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PakSourceMeta {
    pub id: String,
    pub name: String,
    pub spdx: String,
    pub tier: String,
    pub requires_user_attribution: bool,
    pub author: String,
    pub source_url: String,
    pub modified_note: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PakIndexEntry {
    pub id: String,
    pub offset: u64,
    pub len: u32,
    pub comp: u8,
    #[serde(default)]
    pub block_offset: u32,
    #[serde(default)]
    pub raw_len: u32,
    pub asset_kind: String,
    pub w: u32,
    pub h: u32,
    pub recolorable: bool,
    pub classroom_safe: bool,
    pub quality: u8,
    pub category: String,
    pub style: String,
    pub concept_id: Option<String>,
    pub ko: String,
    pub en: String,
    pub tags: Vec<String>,
    /// 같은 대상을 부르는 다른 이름(이름과 같은 급으로 검색). 옛 팩에는 없다.
    #[serde(default)]
    pub aliases: Vec<String>,
    pub source_id: String,
    #[serde(default)]
    pub author: Option<String>,
    #[serde(default)]
    pub spdx: Option<String>,
    pub content_hash: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct PakIndexJson {
    sources: HashMap<String, PakSourceMeta>,
    entries: Vec<PakIndexEntry>,
}

#[derive(Debug, Clone)]
pub struct LoadedPak {
    pub path: PathBuf,
    pub sources: HashMap<String, PakSourceMeta>,
    pub entries: Vec<PakIndexEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PakHealthReport {
    pub file_name: String,
    pub ok: bool,
    pub count: usize,
    pub reason: Option<String>,
}

pub fn current_app_major_minor() -> (u16, u16) {
    let mut parts = env!("CARGO_PKG_VERSION").split('.');
    let major = parts.next().and_then(|s| s.parse::<u16>().ok()).unwrap_or(1);
    let minor = parts.next().and_then(|s| s.parse::<u16>().ok()).unwrap_or(9);
    (major, minor)
}

fn decompress_zstd_limited(raw: &[u8], max_bytes: usize) -> Result<Vec<u8>, String> {
    let dec = ruzstd::decoding::StreamingDecoder::new(raw)
        .map_err(|e| format!("zstd init failed: {e}"))?;
    let mut limited = dec.take((max_bytes as u64).saturating_add(1));
    let mut out = Vec::with_capacity(raw.len().saturating_mul(3).min(max_bytes));
    limited
        .read_to_end(&mut out)
        .map_err(|e| format!("zstd decompress failed: {e}"))?;
    if out.len() > max_bytes {
        return Err(format!("zstd output exceeds limit ({max_bytes} bytes)"));
    }
    Ok(out)
}

pub fn load_pak_index(path: &Path) -> Result<LoadedPak, String> {
    let file_name = path
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("unknown.pak")
        .to_string();
    let mut f = File::open(path).map_err(|e| format!("{file_name}: open failed: {e}"))?;
    let file_len = f.metadata().map_err(|e| e.to_string())?.len();
    if file_len < HEADER_SIZE as u64 {
        return Err(format!("{file_name}: file too small ({file_len} bytes)"));
    }

    let mut hdr = [0u8; HEADER_SIZE];
    f.read_exact(&mut hdr).map_err(|e| format!("{file_name}: header read failed: {e}"))?;
    if &hdr[0..8] != PAK_MAGIC {
        return Err(format!("{file_name}: invalid magic"));
    }

    let format_ver = u16::from_le_bytes([hdr[8], hdr[9]]);
    let min_major = u16::from_le_bytes([hdr[10], hdr[11]]);
    let min_minor = u16::from_le_bytes([hdr[12], hdr[13]]);
    let flags = u16::from_le_bytes([hdr[14], hdr[15]]);
    let entry_count = u32::from_le_bytes([hdr[16], hdr[17], hdr[18], hdr[19]]) as usize;
    let index_offset = u64::from_le_bytes(hdr[20..28].try_into().unwrap());
    let index_len = u32::from_le_bytes([hdr[28], hdr[29], hdr[30], hdr[31]]) as u64;
    let index_crc32 = u32::from_le_bytes([hdr[32], hdr[33], hdr[34], hdr[35]]);

    if format_ver != SUPPORTED_FORMAT_VER {
        return Err(format!("{file_name}: unsupported format_ver {format_ver}"));
    }
    if flags & !FLAG_INDEX_ZSTD != 0 {
        return Err(format!("{file_name}: unsupported header flags {flags:#x}"));
    }
    let app_ver = current_app_major_minor();
    if (min_major, min_minor) > app_ver {
        return Err(format!(
            "{file_name}: requires app {min_major}.{min_minor}, running {}.{}",
            app_ver.0, app_ver.1
        ));
    }
    if index_offset < HEADER_SIZE as u64
        || index_len == 0
        || index_len > 32 * 1024 * 1024
        || index_offset.saturating_add(index_len) > file_len
    {
        return Err(format!("{file_name}: invalid index bounds"));
    }

    f.seek(SeekFrom::Start(index_offset))
        .map_err(|e| format!("{file_name}: seek index failed: {e}"))?;
    let mut comp_idx = vec![0u8; index_len as usize];
    f.read_exact(&mut comp_idx)
        .map_err(|e| format!("{file_name}: read index failed: {e}"))?;

    let actual_crc = crc32fast::hash(&comp_idx);
    if actual_crc != index_crc32 {
        return Err(format!(
            "{file_name}: index CRC32 mismatch (expected {index_crc32:#x}, got {actual_crc:#x})"
        ));
    }

    let json_bytes = if flags & FLAG_INDEX_ZSTD != 0 {
        decompress_zstd_limited(&comp_idx, MAX_DECOMPRESSED_INDEX_BYTES)
            .map_err(|e| format!("{file_name}: index zstd failed: {e}"))?
    } else {
        let dec = flate2::read::DeflateDecoder::new(&comp_idx[..]);
        let mut limited = dec.take((MAX_DECOMPRESSED_INDEX_BYTES as u64).saturating_add(1));
        let mut out = Vec::with_capacity(comp_idx.len().saturating_mul(3));
        limited
            .read_to_end(&mut out)
            .map_err(|e| format!("{file_name}: index inflate failed: {e}"))?;
        if out.len() > MAX_DECOMPRESSED_INDEX_BYTES {
            return Err(format!("{file_name}: index exceeds max size"));
        }
        out
    };

    let parsed: PakIndexJson = serde_json::from_slice(&json_bytes)
        .map_err(|e| format!("{file_name}: index json failed: {e}"))?;
    if parsed.entries.len() != entry_count {
        return Err(format!(
            "{file_name}: entry count mismatch (hdr={entry_count}, json={})",
            parsed.entries.len()
        ));
    }

    for ent in &parsed.entries {
        if ent.offset < HEADER_SIZE as u64
            || ent.offset.saturating_add(ent.len as u64) > index_offset
            || !matches!(ent.comp, COMP_STORE | COMP_DEFLATE_RAW | COMP_ZSTD | COMP_ZSTD_BLOCK)
        {
            return Err(format!("{file_name}: corrupted entry range for {}", ent.id));
        }
        if ent.comp == COMP_ZSTD_BLOCK
            && (ent.raw_len == 0
                || ent.raw_len as usize > MAX_DECOMPRESSED_PAYLOAD_BYTES
                || ent.block_offset.checked_add(ent.raw_len).is_none())
        {
            return Err(format!("{file_name}: corrupted block slice for {}", ent.id));
        }
    }

    Ok(LoadedPak {
        path: path.to_path_buf(),
        sources: parsed.sources,
        entries: parsed.entries,
    })
}

pub fn read_pak_block(path: &Path, offset: u64, len: u32) -> Result<Vec<u8>, String> {
    let mut f = File::open(path).map_err(|e| e.to_string())?;
    f.seek(SeekFrom::Start(offset)).map_err(|e| e.to_string())?;
    let mut raw = vec![0u8; len as usize];
    f.read_exact(&mut raw).map_err(|e| e.to_string())?;
    decompress_zstd_limited(&raw, MAX_DECOMPRESSED_PAYLOAD_BYTES)
}

pub fn read_pak_payload(path: &Path, offset: u64, len: u32, comp: u8) -> Result<Vec<u8>, String> {
    let mut f = File::open(path).map_err(|e| e.to_string())?;
    f.seek(SeekFrom::Start(offset)).map_err(|e| e.to_string())?;
    let mut raw = vec![0u8; len as usize];
    f.read_exact(&mut raw).map_err(|e| e.to_string())?;
    match comp {
        COMP_STORE => Ok(raw),
        COMP_DEFLATE_RAW => {
            let mut dec = flate2::read::DeflateDecoder::new(&raw[..]);
            let mut out = Vec::with_capacity(raw.len().saturating_mul(2));
            dec.read_to_end(&mut out).map_err(|e| e.to_string())?;
            Ok(out)
        }
        COMP_ZSTD => decompress_zstd_limited(&raw, MAX_DECOMPRESSED_PAYLOAD_BYTES),
        other => Err(format!("unsupported compression method: {other}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn read_pak_entry_payload(
        path: &Path,
        offset: u64,
        len: u32,
        comp: u8,
        block_offset: u32,
        raw_len: u32,
    ) -> Result<Vec<u8>, String> {
        if comp == COMP_ZSTD_BLOCK {
            let block = read_pak_block(path, offset, len)?;
            let start = block_offset as usize;
            let end = start
                .checked_add(raw_len as usize)
                .ok_or_else(|| "block slice overflow".to_string())?;
            if end > block.len() {
                return Err(format!("entry out of block bounds: {end} > {}", block.len()));
            }
            return Ok(block[start..end].to_vec());
        }
        read_pak_payload(path, offset, len, comp)
    }

    fn build_test_pak(dir: &Path, name: &str, mut tweak_header: impl FnMut(&mut [u8])) -> PathBuf {
        let payload = b"<svg viewBox=\"0 0 24 24\"/>";
        let mut enc = flate2::write::DeflateEncoder::new(Vec::new(), flate2::Compression::best());
        enc.write_all(payload).unwrap();
        let stored = enc.finish().unwrap();
        let index_offset = (HEADER_SIZE + stored.len()) as u64;

        let idx_json = serde_json::json!({
            "sources": {
                "test-pack": {
                    "id": "test-pack",
                    "name": "Test Pack",
                    "spdx": "CC0-1.0",
                    "tier": "1A",
                    "requiresUserAttribution": false,
                    "author": "Tester",
                    "sourceUrl": "https://example.com",
                    "modifiedNote": "none"
                }
            },
            "entries": [{
                "id": "test-pack:star",
                "offset": HEADER_SIZE,
                "len": stored.len(),
                "comp": COMP_DEFLATE_RAW,
                "assetKind": "svg",
                "w": 24,
                "h": 24,
                "recolorable": true,
                "classroomSafe": true,
                "quality": 90,
                "category": "marks",
                "style": "line",
                "conceptId": null,
                "ko": "별",
                "en": "star",
                "tags": ["star", "별"],
                "sourceId": "test-pack",
                "contentHash": "abc"
            }]
        })
        .to_string();

        let mut idx_enc = flate2::write::DeflateEncoder::new(Vec::new(), flate2::Compression::best());
        idx_enc.write_all(idx_json.as_bytes()).unwrap();
        let comp_idx = idx_enc.finish().unwrap();
        let idx_crc = crc32fast::hash(&comp_idx);

        let mut buf = vec![0u8; HEADER_SIZE];
        buf[0..8].copy_from_slice(PAK_MAGIC);
        buf[8..10].copy_from_slice(&1u16.to_le_bytes());
        buf[10..12].copy_from_slice(&1u16.to_le_bytes());
        buf[12..14].copy_from_slice(&9u16.to_le_bytes());
        buf[16..20].copy_from_slice(&1u32.to_le_bytes());
        buf[20..28].copy_from_slice(&index_offset.to_le_bytes());
        buf[28..32].copy_from_slice(&(comp_idx.len() as u32).to_le_bytes());
        buf[32..36].copy_from_slice(&idx_crc.to_le_bytes());
        tweak_header(&mut buf);

        let p = dir.join(name);
        let mut out = File::create(&p).unwrap();
        out.write_all(&buf).unwrap();
        out.write_all(&stored).unwrap();
        out.write_all(&comp_idx).unwrap();
        p
    }

    #[test]
    fn pak_정상_로드_및_crc_손상_및_미래버전_degraded를_검증한다() {
        let dir = tempfile_dir("pak_test");
        let good = build_test_pak(&dir, "good.pak", |_| {});
        let loaded = load_pak_index(&good).expect("good pak");
        assert_eq!(loaded.entries.len(), 1);
        let bytes = read_pak_payload(&good, loaded.entries[0].offset, loaded.entries[0].len, loaded.entries[0].comp).unwrap();
        assert_eq!(bytes, b"<svg viewBox=\"0 0 24 24\"/>");

        // 미래 format_ver
        let future = build_test_pak(&dir, "future.pak", |h| h[8..10].copy_from_slice(&99u16.to_le_bytes()));
        assert!(load_pak_index(&future).unwrap_err().contains("unsupported format_ver"));

        // CRC32 변조
        let bad_crc = build_test_pak(&dir, "badcrc.pak", |h| h[32] ^= 0xff);
        assert!(load_pak_index(&bad_crc).unwrap_err().contains("CRC32 mismatch"));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn zstd_인덱스_단일_블록_및_경계오류_지원여부를_검증한다() {
        let dir = tempfile_dir("pak_zstd_test");
        const BLOCK_Z: &[u8] = &[
            0x28, 0xb5, 0x2f, 0xfd, 0x20, 0x56, 0x0d, 0x02, 0x00, 0xb2, 0x03, 0x0d, 0x11, 0xa0,
            0xed, 0xf4, 0x1d, 0x75, 0x09, 0xaa, 0xbe, 0x79, 0xdc, 0x55, 0xc0, 0x78, 0x92, 0xaa,
            0x58, 0x03, 0x47, 0xc1, 0x07, 0x56, 0xd9, 0xcd, 0xbe, 0x16, 0x65, 0xd9, 0x4f, 0xac,
            0xdd, 0x6a, 0x73, 0x74, 0xc5, 0x57, 0x1c, 0xa0, 0x64, 0x9c, 0x8c, 0x87, 0x07, 0x65,
            0xd9, 0x50, 0x4c, 0x0b, 0x5e, 0xc1, 0x67, 0x02, 0x03, 0x00, 0x59, 0x05, 0x41, 0xe5,
            0x1a, 0xb6, 0x37, 0xf1,
        ];
        const SINGLE_Z: &[u8] = &[
            0x28, 0xb5, 0x2f, 0xfd, 0x20, 0x1a, 0xd1, 0x00, 0x00, 0x3c, 0x73, 0x76, 0x67, 0x20,
            0x76, 0x69, 0x65, 0x77, 0x42, 0x6f, 0x78, 0x3d, 0x22, 0x30, 0x20, 0x30, 0x20, 0x32,
            0x34, 0x20, 0x32, 0x34, 0x22, 0x2f, 0x3e,
        ];
        const IDX_Z: &[u8] = &[
            0x28, 0xb5, 0x2f, 0xfd, 0x60, 0x6b, 0x03, 0x7d, 0x0d, 0x00, 0x46, 0x5a, 0x50, 0x2f,
            0x70, 0x4d, 0xd2, 0x01, 0xa9, 0xaa, 0xaa, 0xa2, 0xcf, 0x65, 0xfa, 0x87, 0x23, 0x45,
            0x23, 0xdb, 0x9b, 0x25, 0x52, 0x3b, 0x92, 0xbd, 0xc9, 0xa6, 0x36, 0x69, 0x44, 0x92,
            0xbd, 0xe0, 0x7f, 0xd1, 0xc3, 0xd0, 0x1f, 0x81, 0x3e, 0x4c, 0xfc, 0xad, 0xc1, 0x3f,
            0x9f, 0xb9, 0xaa, 0xba, 0x27, 0x42, 0x00, 0x41, 0x00, 0x41, 0x00, 0x11, 0x4a, 0x5d,
            0xad, 0xe7, 0xb2, 0x5b, 0x91, 0xfe, 0xc1, 0xd6, 0x15, 0xa5, 0xc5, 0x6e, 0x84, 0xb8,
            0x3c, 0xc1, 0x1b, 0x5b, 0x65, 0xb1, 0xf1, 0x79, 0x04, 0xe7, 0xfa, 0xb8, 0xad, 0x9f,
            0x6f, 0x04, 0x9c, 0x80, 0x26, 0x21, 0x01, 0x03, 0xa2, 0x18, 0x02, 0xa0, 0x79, 0x25,
            0xae, 0xdf, 0x69, 0xbd, 0xa7, 0x1e, 0x6a, 0x16, 0xb6, 0xa8, 0x80, 0xe6, 0xed, 0x67,
            0xe8, 0x79, 0x59, 0xac, 0x20, 0x3f, 0x23, 0xcf, 0xe6, 0xc1, 0xc2, 0xa0, 0xa3, 0xe8,
            0xa9, 0x09, 0xb2, 0x27, 0x81, 0x81, 0xfe, 0xad, 0x7b, 0x3e, 0x13, 0x7d, 0x2f, 0x47,
            0x11, 0x7c, 0x2a, 0x85, 0x9e, 0xb7, 0xc5, 0x7e, 0xfb, 0xcc, 0x64, 0xbe, 0x0f, 0xbe,
            0xeb, 0xb7, 0xa1, 0x03, 0xb4, 0x2d, 0x6a, 0x10, 0x9c, 0x9e, 0x9f, 0x20, 0x13, 0x58,
            0x47, 0x4d, 0x0b, 0x63, 0x07, 0x06, 0x94, 0xa9, 0x6e, 0xe9, 0x7a, 0x17, 0x27, 0xf2,
            0x71, 0x03, 0xfb, 0x9a, 0xbb, 0x7e, 0x1d, 0xa6, 0xf9, 0x79, 0xb6, 0xc4, 0x35, 0x5d,
            0x8f, 0x89, 0xb0, 0xb2, 0xbd, 0xd8, 0xb3, 0x39, 0xd0, 0x63, 0xba, 0xb9, 0x55, 0x59,
            0x44, 0x2b, 0x62, 0x82, 0x30, 0x32, 0x2f, 0xc7, 0x9e, 0x5b, 0xc5, 0xd6, 0xaf, 0xa3,
            0xac, 0x08, 0x1d, 0x64, 0x1b, 0xa5, 0x27, 0x81, 0x44, 0x7f, 0x79, 0xbe, 0x72, 0xc1,
            0xaf, 0x31, 0xf4, 0x32, 0xaf, 0xe7, 0x23, 0x69, 0xb8, 0xac, 0x18, 0x99, 0x8a, 0xcc,
            0x27, 0x1b, 0x1d, 0x22, 0x20, 0x1c, 0xcd, 0xa4, 0x60, 0xd2, 0x38, 0xce, 0xba, 0xca,
            0x6b, 0x2c, 0x59, 0xc7, 0x62, 0x63, 0x1e, 0x1f, 0x23, 0x8f, 0xd3, 0x3c, 0x8f, 0x04,
            0x5e, 0x3a, 0x33, 0x77, 0xa4, 0xeb, 0x25, 0x5e, 0x0a, 0xfd, 0xb6, 0x1f, 0x64, 0x0b,
            0x15, 0x95, 0xd5, 0xcf, 0xc7, 0xd5, 0x7c, 0xfd, 0xdb, 0xe7, 0x35, 0x42, 0x44, 0xae,
            0x87, 0x96, 0xa7, 0x73, 0xd5, 0xd3, 0x43, 0x0b, 0x4d, 0x2d, 0x7b, 0x0f, 0x2b, 0x20,
            0x70, 0x24, 0x18, 0xa3, 0xa9, 0x1e, 0x6e, 0x80, 0x40, 0x25, 0x50, 0x02, 0xe1, 0x09,
            0xe8, 0x41, 0x42, 0x1b, 0x6b, 0x92, 0x62, 0x6c, 0xb2, 0xe2, 0x87, 0x79, 0xee, 0xc6,
            0x0e, 0x71, 0x4d, 0x5f, 0x9c, 0x85, 0x40, 0x5a, 0x20, 0x08, 0xb0, 0xb9, 0x29, 0x11,
            0xb3, 0x26, 0x41, 0x58, 0xd0, 0x8a, 0xaf, 0x98, 0x66, 0x30, 0x3e, 0x73, 0x9c, 0x69,
            0x0e, 0xc6, 0x22, 0x69, 0x7a, 0x3a, 0x62, 0x08, 0x21, 0x81, 0xe8, 0x1b, 0xa5, 0x9f,
            0x06, 0x3d, 0x6e, 0xc9, 0x15, 0xa3, 0xb2, 0x47, 0x42, 0x30, 0x18, 0x9a, 0x95, 0x18,
            0x70, 0x83, 0xe0, 0x3a, 0xaf, 0x08, 0x3a, 0x2a, 0x13, 0xae, 0x9c, 0xc1, 0x00, 0x61,
            0x1d, 0xb5, 0x6e, 0x19, 0x04, 0xa6, 0x09,
        ];

        let index_offset = (HEADER_SIZE + BLOCK_Z.len() + SINGLE_Z.len()) as u64;
        let idx_crc = crc32fast::hash(IDX_Z);
        let mut hdr = vec![0u8; HEADER_SIZE];
        hdr[0..8].copy_from_slice(PAK_MAGIC);
        hdr[8..10].copy_from_slice(&1u16.to_le_bytes());
        hdr[10..12].copy_from_slice(&2u16.to_le_bytes());
        hdr[12..14].copy_from_slice(&0u16.to_le_bytes());
        hdr[14..16].copy_from_slice(&FLAG_INDEX_ZSTD.to_le_bytes());
        hdr[16..20].copy_from_slice(&3u32.to_le_bytes());
        hdr[20..28].copy_from_slice(&index_offset.to_le_bytes());
        hdr[28..32].copy_from_slice(&(IDX_Z.len() as u32).to_le_bytes());
        hdr[32..36].copy_from_slice(&idx_crc.to_le_bytes());

        let zpak = dir.join("zstd.pak");
        {
            let mut f = File::create(&zpak).unwrap();
            f.write_all(&hdr).unwrap();
            f.write_all(BLOCK_Z).unwrap();
            f.write_all(SINGLE_Z).unwrap();
            f.write_all(IDX_Z).unwrap();
        }

        let loaded = load_pak_index(&zpak).expect("zstd pak");
        assert_eq!(loaded.entries.len(), 3);
        let e0 = &loaded.entries[0];
        let e1 = &loaded.entries[1];
        let e2 = &loaded.entries[2];
        assert_eq!(
            read_pak_entry_payload(&zpak, e0.offset, e0.len, e0.comp, e0.block_offset, e0.raw_len).unwrap(),
            b"<svg viewBox=\"0 0 24 24\"/>"
        );
        assert_eq!(
            read_pak_entry_payload(&zpak, e1.offset, e1.len, e1.comp, e1.block_offset, e1.raw_len).unwrap(),
            b"<svg viewBox=\"0 0 16 16\"><circle cx=\"8\" cy=\"8\" r=\"6\"/></svg>"
        );
        assert_eq!(
            read_pak_entry_payload(&zpak, e2.offset, e2.len, e2.comp, e2.block_offset, e2.raw_len).unwrap(),
            b"<svg viewBox=\"0 0 24 24\"/>"
        );
        // 블록 슬라이싱 범위 초과 에러
        assert!(read_pak_entry_payload(&zpak, e0.offset, e0.len, e0.comp, 50, 999)
            .unwrap_err()
            .contains("out of block bounds"));

        // 미지원 헤더 플래그 거부
        let bad_flag = dir.join("badflag.pak");
        {
            let mut h2 = hdr.clone();
            h2[14..16].copy_from_slice(&0x0080u16.to_le_bytes());
            let mut f = File::create(&bad_flag).unwrap();
            f.write_all(&h2).unwrap();
            f.write_all(BLOCK_Z).unwrap();
            f.write_all(SINGLE_Z).unwrap();
            f.write_all(IDX_Z).unwrap();
        }
        assert!(load_pak_index(&bad_flag).unwrap_err().contains("unsupported header flags"));

        let _ = std::fs::remove_dir_all(&dir);
    }

    fn tempfile_dir(prefix: &str) -> PathBuf {
        let p = std::env::temp_dir().join(format!("{prefix}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&p);
        std::fs::create_dir_all(&p).unwrap();
        p
    }
}
