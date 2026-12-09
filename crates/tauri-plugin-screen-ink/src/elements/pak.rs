//! 분할 `.pak` (`SHOKELM1`) 바이너리 파서 및 지연 에셋 로더.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

pub const PAK_MAGIC: &[u8; 8] = b"SHOKELM1";
pub const HEADER_SIZE: usize = 36;
pub const SUPPORTED_FORMAT_VER: u16 = 1;
pub const COMP_STORE: u8 = 0;
pub const COMP_DEFLATE_RAW: u8 = 2;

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
    let _flags = u16::from_le_bytes([hdr[14], hdr[15]]);
    let entry_count = u32::from_le_bytes([hdr[16], hdr[17], hdr[18], hdr[19]]) as usize;
    let index_offset = u64::from_le_bytes(hdr[20..28].try_into().unwrap());
    let index_len = u32::from_le_bytes([hdr[28], hdr[29], hdr[30], hdr[31]]) as u64;
    let index_crc32 = u32::from_le_bytes([hdr[32], hdr[33], hdr[34], hdr[35]]);

    if format_ver != SUPPORTED_FORMAT_VER {
        return Err(format!("{file_name}: unsupported format_ver {format_ver}"));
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

    let mut dec = flate2::read::DeflateDecoder::new(&comp_idx[..]);
    let mut json_bytes = Vec::with_capacity(comp_idx.len().saturating_mul(3));
    dec.read_to_end(&mut json_bytes)
        .map_err(|e| format!("{file_name}: index inflate failed: {e}"))?;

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
            || !matches!(ent.comp, COMP_STORE | COMP_DEFLATE_RAW)
        {
            return Err(format!("{file_name}: corrupted entry range for {}", ent.id));
        }
    }

    Ok(LoadedPak {
        path: path.to_path_buf(),
        sources: parsed.sources,
        entries: parsed.entries,
    })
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
        other => Err(format!("unsupported compression method: {other}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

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

    fn tempfile_dir(prefix: &str) -> PathBuf {
        let p = std::env::temp_dir().join(format!("{prefix}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&p);
        std::fs::create_dir_all(&p).unwrap();
        p
    }
}
