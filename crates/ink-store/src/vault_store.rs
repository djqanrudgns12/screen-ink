use crate::write_bytes_atomic;
use ink_domain::vault::{VaultHandoff, VaultImageFormat, VaultIndex};
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

const VAULT_DIR_NAME: &str = "clipboard-vault";
const INDEX_FILE: &str = "index.json";
const HANDOFF_FILE: &str = "handoff.json";
const BLOBS_DIR: &str = "blobs";
const THUMBS_DIR: &str = "thumbs";

/// 경로 순회 방어: ASCII 영숫자, `-`, `_`만 허용한다.
pub fn is_safe_entry_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 96
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

/// `<data_dir>/clipboard-vault/` 격리 저장소. 모든 디스크 I/O는 `Ink::lock()` 밖에서 호출한다.
#[derive(Clone, Debug)]
pub struct VaultStore {
    root: PathBuf,
}

impl VaultStore {
    /// 앱 데이터 폴더 아래 격리된 `clipboard-vault/` 저장소를 가리킨다.
    pub fn new(data_dir: impl AsRef<Path>) -> Self {
        Self {
            root: data_dir.as_ref().join(VAULT_DIR_NAME),
        }
    }

    /// 격리 저장소 루트 경로를 반환한다.
    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn index_path(&self) -> PathBuf {
        self.root.join(INDEX_FILE)
    }

    pub fn handoff_path(&self) -> PathBuf {
        self.root.join(HANDOFF_FILE)
    }

    pub fn blobs_dir(&self) -> PathBuf {
        self.root.join(BLOBS_DIR)
    }

    pub fn thumbs_dir(&self) -> PathBuf {
        self.root.join(THUMBS_DIR)
    }

    fn blob_path(&self, id: &str, fmt: VaultImageFormat) -> Result<PathBuf, String> {
        if !is_safe_entry_id(id) {
            return Err("invalid vault entry id".into());
        }
        Ok(self.blobs_dir().join(format!("{id}.{}", fmt.ext())))
    }

    fn thumb_path(&self, id: &str) -> Result<PathBuf, String> {
        if !is_safe_entry_id(id) {
            return Err("invalid vault entry id".into());
        }
        Ok(self.thumbs_dir().join(format!("{id}.webp")))
    }

    /// 인덱스를 읽고, 없거나 손상되었으면 기본값과 경고 문구를 반환한다.
    pub fn load_index_with_warning(&self) -> (VaultIndex, Option<String>) {
        let path = self.index_path();
        let raw = match fs::read(&path) {
            Ok(bytes) => bytes,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                return (VaultIndex::default(), None);
            }
            Err(e) => {
                return (
                    VaultIndex::default(),
                    Some(format!("vault index read failed: {e}")),
                );
            }
        };
        match serde_json::from_slice::<VaultIndex>(&raw) {
            Ok(idx) => (idx, None),
            Err(e) => (
                VaultIndex::default(),
                Some(format!("vault index corrupt json: {e}")),
            ),
        }
    }

    /// 인덱스를 읽는다(미존재·손상 시 안전 기본값 폴백).
    pub fn load_index(&self) -> VaultIndex {
        self.load_index_with_warning().0
    }

    /// 인덱스를 임시 파일 + `sync_all`로 원자 교체한다.
    pub fn save_index(&self, index: &VaultIndex) -> Result<(), String> {
        let bytes = serde_json::to_vec_pretty(index).map_err(|e| format!("serialize vault index: {e}"))?;
        write_bytes_atomic(&self.index_path(), &bytes)
    }

    /// 이미지 압축 본문(`blobs/<id>.<ext>`)을 원자 기록한다.
    pub fn write_blob(&self, id: &str, fmt: VaultImageFormat, bytes: &[u8]) -> Result<(), String> {
        let path = self.blob_path(id, fmt)?;
        write_bytes_atomic(&path, bytes)
    }

    /// 이미지 압축 본문을 읽는다.
    pub fn read_blob(&self, id: &str, fmt: VaultImageFormat) -> Option<Vec<u8>> {
        let path = self.blob_path(id, fmt).ok()?;
        fs::read(path).ok()
    }

    /// 목록 썸네일(`thumbs/<id>.webp`)을 원자 기록한다.
    pub fn write_thumb(&self, id: &str, bytes: &[u8]) -> Result<(), String> {
        let path = self.thumb_path(id)?;
        write_bytes_atomic(&path, bytes)
    }

    /// 목록 썸네일을 읽는다.
    pub fn read_thumb(&self, id: &str) -> Option<Vec<u8>> {
        let path = self.thumb_path(id).ok()?;
        fs::read(path).ok()
    }

    /// 단일 항목과 연결된 `blobs/` 및 `thumbs/` 파일을 삭제한다(없어도 오류 아님).
    pub fn remove_entry_files(&self, id: &str) {
        if !is_safe_entry_id(id) {
            return;
        }
        for fmt in [VaultImageFormat::Webp, VaultImageFormat::Png] {
            if let Ok(p) = self.blob_path(id, fmt) {
                let _ = fs::remove_file(p);
            }
        }
        if let Ok(t) = self.thumb_path(id) {
            let _ = fs::remove_file(t);
        }
    }

    /// `index.json`에 없는 고아 `blobs/`·`thumbs/` 파일을 정리하고 삭제된 파일 수를 반환한다.
    pub fn gc_orphans(&self, index: &VaultIndex) -> usize {
        let live: HashSet<&str> = index
            .entries
            .iter()
            .filter(|e| e.image.is_some())
            .map(|e| e.id.as_str())
            .collect();

        let mut removed = 0usize;
        for dir in [self.blobs_dir(), self.thumbs_dir()] {
            let Ok(read_dir) = fs::read_dir(&dir) else {
                continue;
            };
            for item in read_dir.flatten() {
                let path = item.path();
                if !path.is_file() {
                    continue;
                }
                let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("");
                if (stem.is_empty() || !live.contains(stem)) && fs::remove_file(&path).is_ok() {
                    removed += 1;
                }
            }
        }
        removed
    }

    /// 업데이트/재시작 직전 `handoff.json`을 원자 기록한다.
    pub fn write_handoff(&self, handoff: &VaultHandoff) -> Result<(), String> {
        let bytes =
            serde_json::to_vec_pretty(handoff).map_err(|e| format!("serialize vault handoff: {e}"))?;
        write_bytes_atomic(&self.handoff_path(), &bytes)
    }

    /// `handoff.json`이 존재하는지만 확인한다(소비하지 않음).
    pub fn has_handoff(&self) -> bool {
        self.handoff_path().is_file()
    }

    /// `handoff.json`을 읽고 즉시 파일에서 제거한다.
    pub fn take_handoff(&self) -> Option<VaultHandoff> {
        let path = self.handoff_path();
        let bytes = fs::read(&path).ok()?;
        let _ = fs::remove_file(&path);
        serde_json::from_slice::<VaultHandoff>(&bytes).ok()
    }

    /// `handoff.json`을 지운다(롤백 등).
    pub fn clear_handoff(&self) {
        let _ = fs::remove_file(self.handoff_path());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ink_domain::vault::{prepare_image_entry, prepare_text_entry, HandoffReason};

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "shookshok-vault-store-{name}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn 인덱스_원자_저장과_손상_폴백을_검증한다() {
        let dir = temp_dir("index");
        let store = VaultStore::new(&dir);
        assert_eq!(store.load_index(), VaultIndex::default());

        let mut idx = VaultIndex {
            last_app_version: "1.0.0".into(),
            clean_exit: false,
            ..Default::default()
        };
        idx.entries
            .push(prepare_text_entry("item_1".into(), "hello vault", 123).unwrap());
        store.save_index(&idx).unwrap();
        assert_eq!(store.load_index(), idx);

        // 손상 JSON 시 패닉 없이 안전 기본값 폴백
        fs::write(store.index_path(), b"{broken-json").unwrap();
        let (fallback, warn) = store.load_index_with_warning();
        assert!(warn.is_some());
        assert_eq!(fallback, VaultIndex::default());

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn 이미지_blob_thumb_정리와_고아_파일_gc_및_경로순회_차단을_검증한다() {
        let dir = temp_dir("blobs");
        let store = VaultStore::new(&dir);

        assert!(store.write_blob("../evil", VaultImageFormat::Webp, b"x").is_err());
        assert!(store.write_thumb("a/b", b"x").is_err());
        assert!(store.read_blob("..", VaultImageFormat::Png).is_none());

        let mut idx = VaultIndex::default();
        idx.entries.push(prepare_image_entry(
            "live-1".into(),
            "abc".repeat(20),
            100,
            80,
            VaultImageFormat::Webp,
            false,
            10,
            5,
            1000,
        ));
        store.write_blob("live-1", VaultImageFormat::Webp, b"webpdata").unwrap();
        store.write_thumb("live-1", b"thumbdata").unwrap();
        store.write_blob("orphan-2", VaultImageFormat::Png, b"old").unwrap();
        store.write_thumb("orphan-2", b"oldthumb").unwrap();

        assert_eq!(
            store.read_blob("live-1", VaultImageFormat::Webp).as_deref(),
            Some(b"webpdata".as_slice())
        );
        assert_eq!(
            store.read_thumb("live-1").as_deref(),
            Some(b"thumbdata".as_slice())
        );

        let cleaned = store.gc_orphans(&idx);
        assert_eq!(cleaned, 2);
        assert!(store.read_blob("live-1", VaultImageFormat::Webp).is_some());
        assert!(store.read_blob("orphan-2", VaultImageFormat::Png).is_none());

        store.remove_entry_files("live-1");
        assert!(store.read_blob("live-1", VaultImageFormat::Webp).is_none());
        assert!(store.read_thumb("live-1").is_none());

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn 핸드오프_원자_기록과_단회_소비를_검증한다() {
        let dir = temp_dir("handoff");
        let store = VaultStore::new(&dir);
        assert!(!store.has_handoff());
        assert!(store.take_handoff().is_none());

        let h = VaultHandoff {
            reason: HandoffReason::Update,
            from_version: "0.9.5".into(),
            written_at: 9999,
        };
        store.write_handoff(&h).unwrap();
        assert!(store.has_handoff());
        assert_eq!(store.take_handoff(), Some(h));
        assert!(!store.has_handoff());
        assert!(store.take_handoff().is_none());

        let _ = fs::remove_dir_all(&dir);
    }
}
