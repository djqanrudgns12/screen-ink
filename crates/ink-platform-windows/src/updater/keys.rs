//! `screen-ink` 전용 minisign(Ed25519 + BLAKE2b-512) 공개키 상수 및 검증기.
//! - 현재 키(K1)와 예비 키(K2) 2개를 내장해 키 교체 시 끊김을 방지한다.
//! - 폐기 목록(`revoked_key_ids`)에 들어간 키는 즉시 차단한다.
use minisign_verify::{PublicKey, Signature};
use std::fs::File;
use std::io::Read;
use std::path::Path;

/// 현재 운영 배포 서명 공개키(K1, keyId: `a023ba84d6fbca32`).
pub const PUBKEY_CURRENT: &str = "RWSgI7qE1vvKMkJzM2eHLbv5dRvGZyJlIpDRUZEwElT7/IEcENV6gBWi";

/// 예비/다음 배포 서명 공개키(K2, keyId: `7ac1456361772b3b` — 개인키는 오프라인 전용).
pub const PUBKEY_NEXT: &str = "RWR6wUVjYXcrOxuAjzdSlYiRIQkJMDHCbfC7JpBLcAGZisIRbU0NFP5G";

/// 폐기된 키 ID(16자리 소문자 hex). 유출·교체 시 새 판에서 여기에 추가해 차단한다.
pub const REVOKED_KEY_IDS: &[&str] = &[];

#[derive(Clone)]
struct KeyEntry {
    key_id: String,
    key: PublicKey,
}

#[derive(Clone)]
pub struct TrustedKeySet {
    entries: Vec<KeyEntry>,
    revoked_ids: Vec<String>,
}

fn decode_key_id_from_base64(b64: &str) -> Result<String, String> {
    let raw = decode_b64_bytes(b64.trim())?;
    if raw.len() < 10 {
        return Err("minisign 키/서명 바이트 길이가 부족해요".into());
    }
    Ok(bytes_to_hex(&raw[2..10]))
}

fn decode_signature_key_id(sig_text: &str) -> Result<String, String> {
    let mut lines = sig_text.lines();
    let _untrusted = lines.next().ok_or_else(|| "서명 1행이 비어 있어요".to_string())?;
    let line2 = lines.next().ok_or_else(|| "서명 2행이 비어 있어요".to_string())?;
    decode_key_id_from_base64(line2)
}

fn bytes_to_hex(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        use std::fmt::Write;
        let _ = write!(out, "{b:02x}");
    }
    out
}

fn decode_b64_bytes(input: &str) -> Result<Vec<u8>, String> {
    let clean: Vec<u8> = input.bytes().filter(|b| !b.is_ascii_whitespace()).collect();
    if clean.len() % 4 != 0 {
        return Err("base64 길이가 올바르지 않아요".into());
    }
    let mut out = Vec::with_capacity(clean.len() * 3 / 4);
    for chunk in clean.chunks_exact(4) {
        let mut vals = [0u8; 4];
        let mut pad = 0usize;
        for (i, &b) in chunk.iter().enumerate() {
            if b == b'=' {
                if i < 2 {
                    return Err("base64 패딩 위치가 잘못됐어요".into());
                }
                pad += 1;
                vals[i] = 0;
            } else {
                if pad > 0 {
                    return Err("base64 패딩 뒤에 문자가 있어요".into());
                }
                vals[i] = match b {
                    b'A'..=b'Z' => b - b'A',
                    b'a'..=b'z' => b - b'a' + 26,
                    b'0'..=b'9' => b - b'0' + 52,
                    b'+' => 62,
                    b'/' => 63,
                    _ => return Err("유효하지 않은 base64 문자예요".into()),
                };
            }
        }
        out.push((vals[0] << 2) | (vals[1] >> 4));
        if pad < 2 {
            out.push((vals[1] << 4) | (vals[2] >> 2));
        }
        if pad == 0 {
            out.push((vals[2] << 6) | vals[3]);
        }
    }
    Ok(out)
}

impl TrustedKeySet {
    /// 프로덕션 내장 공개키(K1·K2) 및 폐기 목록을 불러온다.
    pub fn builtin() -> Self {
        Self::from_base64(&[PUBKEY_CURRENT, PUBKEY_NEXT], REVOKED_KEY_IDS).expect("builtin updater public keys must be valid")
    }

    pub fn from_base64(pubkeys: &[&str], revoked_ids: &[&str]) -> Result<Self, String> {
        let mut entries = Vec::with_capacity(pubkeys.len());
        for raw in pubkeys {
            let trimmed = raw.trim();
            let key_id = decode_key_id_from_base64(trimmed)?;
            let key = PublicKey::from_base64(trimmed).map_err(|e| format!("공개키 파싱 오류: {e}"))?;
            entries.push(KeyEntry { key_id, key });
        }
        if entries.is_empty() {
            return Err("신뢰할 공개키가 비어 있어요".into());
        }
        let revoked_ids = revoked_ids.iter().map(|s| s.trim().to_ascii_lowercase()).collect();
        Ok(Self { entries, revoked_ids })
    }

    fn select_entry(&self, sig_text: &str) -> Result<(&KeyEntry, Signature), String> {
        let sig_key_id = decode_signature_key_id(sig_text)?;
        if self.revoked_ids.iter().any(|r| r == &sig_key_id) {
            return Err(format!("폐기된 업데이터 서명 키예요({sig_key_id})"));
        }
        let sig = Signature::decode(sig_text).map_err(|e| format!("서명 형식 오류: {e}"))?;
        let entry = self
            .entries
            .iter()
            .find(|e| e.key_id == sig_key_id)
            .ok_or_else(|| format!("등록되지 않은 업데이터 서명 키예요({sig_key_id})"))?;
        Ok((entry, sig))
    }

    /// 바이트 버퍼의 서명과 `trusted comment` 조건을 검증한다.
    pub fn verify_bytes<F>(&self, data: &[u8], sig_text: &str, check_comment: F) -> Result<String, String>
    where
        F: FnOnce(&str) -> Result<(), String>,
    {
        let (entry, sig) = self.select_entry(sig_text)?;
        entry.key.verify(data, &sig, false).map_err(|e| format!("피드 서명이 일치하지 않아요: {e}"))?;
        let comment = sig.trusted_comment();
        check_comment(comment)?;
        Ok(comment.to_string())
    }

    /// 대용량 파일을 스트리밍으로 해시·검증하고 `trusted comment`가 기대값과 정확히 일치하는지 확인한다.
    pub fn verify_file_stream(&self, path: &Path, sig_text: &str, expected_comment: &str) -> Result<String, String> {
        let (entry, sig) = self.select_entry(sig_text)?;
        if sig.trusted_comment() != expected_comment {
            return Err("서명의 대상 정보(trusted comment)가 요청한 파일과 달라요".into());
        }
        let mut verifier = entry.key.verify_stream(&sig).map_err(|e| format!("스트림 서명 초기화 실패: {e}"))?;
        let mut file = File::open(path).map_err(|e| format!("서명 확인용 파일 열기 실패: {e}"))?;
        let mut buf = [0u8; 64 * 1024];
        loop {
            let n = file.read(&mut buf).map_err(|e| format!("서명 확인용 파일 읽기 실패: {e}"))?;
            if n == 0 {
                break;
            }
            verifier.update(&buf[..n]);
        }
        verifier.finalize().map_err(|e| format!("설치 파일 minisign 서명이 맞지 않아요: {e}"))?;
        Ok(entry.key_id.clone())
    }
}
