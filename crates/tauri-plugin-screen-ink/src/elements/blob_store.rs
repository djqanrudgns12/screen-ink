//! 사용자 추가 이미지(SHA-256 중복 제거) 메모리 Blob 저장소.
//! 최대 단일 항목 4 MiB, 전체 예산 64 MiB(LRU 퇴거).

use sha2::{Digest, Sha256};
use std::collections::{HashMap, VecDeque};
use std::sync::Mutex;

const MAX_ITEM_BYTES: usize = 4 * 1024 * 1024;
const MAX_TOTAL_BYTES: usize = 64 * 1024 * 1024;

struct BlobEntry {
    content_type: String,
    bytes: Vec<u8>,
}

#[derive(Default)]
struct BlobState {
    entries: HashMap<String, BlobEntry>,
    order: VecDeque<String>,
    total_bytes: usize,
}

#[derive(Default)]
pub struct ElementBlobStore {
    inner: Mutex<BlobState>,
}

impl ElementBlobStore {
    pub fn put(&self, bytes: &[u8], content_type: &str) -> Result<String, String> {
        if bytes.is_empty() {
            return Err("empty blob".into());
        }
        if bytes.len() > MAX_ITEM_BYTES {
            return Err(format!("blob too large ({} > {} bytes)", bytes.len(), MAX_ITEM_BYTES));
        }
        let mime = match content_type.split(';').next().unwrap_or("").trim().to_ascii_lowercase().as_str() {
            "image/webp" => "image/webp",
            "image/png" => "image/png",
            other => return Err(format!("unsupported blob content-type: {other}")),
        };
        let digest = Sha256::digest(bytes);
        let hash_hex = hex_encode(&digest);

        let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        if guard.entries.contains_key(&hash_hex) {
            touch_lru(&mut guard.order, &hash_hex);
            return Ok(format!("sha256:{hash_hex}"));
        }

        while guard.total_bytes + bytes.len() > MAX_TOTAL_BYTES {
            let Some(oldest) = guard.order.pop_front() else { break };
            if let Some(removed) = guard.entries.remove(&oldest) {
                guard.total_bytes = guard.total_bytes.saturating_sub(removed.bytes.len());
            }
        }

        guard.total_bytes += bytes.len();
        guard.entries.insert(
            hash_hex.clone(),
            BlobEntry {
                content_type: mime.to_string(),
                bytes: bytes.to_vec(),
            },
        );
        guard.order.push_back(hash_hex.clone());
        Ok(format!("sha256:{hash_hex}"))
    }

    pub fn get(&self, sha_or_ref: &str) -> Option<(String, Vec<u8>)> {
        let key = sha_or_ref.strip_prefix("sha256:").unwrap_or(sha_or_ref);
        let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        let (ct, bytes) = {
            let ent = guard.entries.get(key)?;
            (ent.content_type.clone(), ent.bytes.clone())
        };
        touch_lru(&mut guard.order, key);
        Some((ct, bytes))
    }

    pub fn clear(&self) {
        let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        guard.entries.clear();
        guard.order.clear();
        guard.total_bytes = 0;
    }

    #[cfg(test)]
    pub fn stats(&self) -> (usize, usize) {
        let guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        (guard.entries.len(), guard.total_bytes)
    }
}

fn touch_lru(order: &mut VecDeque<String>, key: &str) {
    if let Some(pos) = order.iter().position(|x| x == key) {
        order.remove(pos);
        order.push_back(key.to_string());
    }
}

fn hex_encode(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut s = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        s.push(HEX[(b >> 4) as usize] as char);
        s.push(HEX[(b & 0xf) as usize] as char);
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blob_중복제거_및_64mib_lru_예산과_clear를_검증한다() {
        let store = ElementBlobStore::default();
        let ref1 = store.put(b"RIFFwebp123", "image/webp").expect("put 1");
        let ref2 = store.put(b"RIFFwebp123", "image/webp").expect("dup put");
        assert_eq!(ref1, ref2);
        assert!(store.put(b"<svg></svg>", "image/svg+xml").is_err(), "SVG 업로드는 거부해야 함");
        assert_eq!(store.stats().0, 1);
        assert!(store.get(&ref1).is_some());

        // 2 MiB 청크 35개 = 70 MiB -> 64 MiB 상한으로 오래된 항목 퇴거
        for i in 0..35u8 {
            let mut chunk = vec![i; 2 * 1024 * 1024];
            chunk[0] = i;
            chunk[1] = i.wrapping_add(17);
            store.put(&chunk, "image/png").expect("put chunk");
        }
        let (count, bytes) = store.stats();
        assert!(bytes <= MAX_TOTAL_BYTES, "bytes={bytes}");
        assert!(count <= 32);

        store.clear();
        assert_eq!(store.stats(), (0, 0));
    }
}
