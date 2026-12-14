//! 트레이의 최근 캡처. 픽셀과 작은 미리보기는 무손실 압축 상태로 앱 메모리에만 보관하고 필요할 때만 복원한다.
use crate::capture::LastCapture;
use crate::ports::Frame;
use crate::service::InkService;
use crate::state::RecentCaptureView;
use ink_domain::geometry::PhysRect;
use ink_domain::image::{self, FrameRef};
use std::collections::VecDeque;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const LIMIT: usize = 5;
const TTL_MS: u64 = 30 * 60 * 1000;

const KIND_MASK: u8 = 0b1100_0000;
const LEN_MASK: u8 = 0b0011_1111;
const KIND_LITERAL: u8 = 0b0000_0000;
const KIND_RLE: u8 = 0b0100_0000;
const KIND_MATCH: u8 = 0b1000_0000;
const HASH_BITS: u32 = 13;
const HASH_SIZE: usize = 1 << HASH_BITS;
const MAX_MATCH_OFFSET_PX: usize = u16::MAX as usize;

/// 순수 Rust 고속 무손실 BGRA 픽셀 버퍼(4바이트 픽셀 런 + 해시 매치 블록 코덱, 비압축 크기 이상이면 Raw 폴백).
#[derive(Clone, Debug)]
pub(crate) enum CompressedPixels {
    Empty,
    Raw(Box<[u8]>),
    BgraLz {
        raw_len: usize,
        data: Box<[u8]>,
    },
}

#[inline]
fn px_at(src: &[u8], idx: usize) -> u32 {
    let b = idx * 4;
    u32::from_le_bytes([src[b], src[b + 1], src[b + 2], src[b + 3]])
}

#[inline]
fn hash_pixel_pair(p0: u32, p1: u32) -> usize {
    let pair = ((p0 as u64) << 32) | (p1 as u64);
    (pair.wrapping_mul(0x9E37_79B9_7F4A_7C15) >> (64 - HASH_BITS)) as usize
}

#[inline]
fn push_token_len(out: &mut Vec<u8>, kind: u8, mut extra: usize) {
    if extra < 63 {
        out.push(kind | (extra as u8));
    } else {
        out.push(kind | 63);
        extra -= 63;
        while extra >= 255 {
            out.push(255);
            extra -= 255;
        }
        out.push(extra as u8);
    }
}

#[inline]
fn read_token_len(data: &[u8], pos: &mut usize, low6: u8) -> Option<usize> {
    let mut extra = low6 as usize;
    if low6 == 63 {
        loop {
            let b = *data.get(*pos)? as usize;
            *pos += 1;
            extra = extra.checked_add(b)?;
            if b < 255 {
                break;
            }
        }
    }
    Some(extra)
}

#[inline]
fn flush_literals(out: &mut Vec<u8>, src: &[u8], lit_start: usize, lit_end: usize) {
    if lit_end > lit_start {
        let count = lit_end - lit_start;
        push_token_len(out, KIND_LITERAL, count - 1);
        out.extend_from_slice(&src[lit_start * 4..lit_end * 4]);
    }
}

pub(crate) fn compress_bgra(src: &[u8]) -> CompressedPixels {
    if src.is_empty() {
        return CompressedPixels::Empty;
    }
    if (src.len() & 3) != 0 {
        return CompressedPixels::Raw(src.into());
    }
    let n = src.len() / 4;
    if n < 3 {
        return CompressedPixels::Raw(src.into());
    }

    let mut out = Vec::with_capacity((src.len() / 8).clamp(64, 1 << 20));
    let mut dict = vec![u32::MAX; HASH_SIZE];
    let mut i = 0usize;
    let mut lit_start = 0usize;

    while i < n {
        let p0 = px_at(src, i);
        let mut run = 1usize;
        while i + run < n && px_at(src, i + run) == p0 {
            run += 1;
        }
        if run >= 3 {
            flush_literals(&mut out, src, lit_start, i);
            if out.len() + 16 >= src.len() {
                return CompressedPixels::Raw(src.into());
            }
            push_token_len(&mut out, KIND_RLE, run - 2);
            out.extend_from_slice(&p0.to_le_bytes());
            if i + 1 < n {
                dict[hash_pixel_pair(p0, px_at(src, i + 1))] = i as u32;
            }
            let tail = i + run - 1;
            if tail + 1 < n {
                dict[hash_pixel_pair(p0, px_at(src, tail + 1))] = tail as u32;
            }
            i += run;
            lit_start = i;
            continue;
        }

        if i + 1 < n {
            let p1 = px_at(src, i + 1);
            let h = hash_pixel_pair(p0, p1);
            let cand = dict[h] as usize;
            dict[h] = i as u32;

            if cand < i
                && i - cand <= MAX_MATCH_OFFSET_PX
                && px_at(src, cand) == p0
                && px_at(src, cand + 1) == p1
            {
                let mut mlen = 2usize;
                while i + mlen < n && px_at(src, cand + mlen) == px_at(src, i + mlen) {
                    mlen += 1;
                }
                flush_literals(&mut out, src, lit_start, i);
                if out.len() + 16 >= src.len() {
                    return CompressedPixels::Raw(src.into());
                }
                let offset_px = (i - cand) as u16;
                push_token_len(&mut out, KIND_MATCH, mlen - 2);
                out.extend_from_slice(&offset_px.to_le_bytes());
                let tail = i + mlen - 1;
                if tail + 1 < n {
                    dict[hash_pixel_pair(px_at(src, tail), px_at(src, tail + 1))] = tail as u32;
                }
                i += mlen;
                lit_start = i;
                continue;
            }
        }

        i += 1;
        // 비압축 무작위 노이즈 조기 탈출: 이미 출력 + 미플러시 리터럴이 원본 이상이면 즉시 Raw 폴백
        if (i - lit_start) >= 4096 && out.len() + (i - lit_start) * 4 + 1 >= src.len() {
            return CompressedPixels::Raw(src.into());
        }
    }

    flush_literals(&mut out, src, lit_start, n);
    if out.len() >= src.len() {
        return CompressedPixels::Raw(src.into());
    }
    out.shrink_to_fit();
    CompressedPixels::BgraLz {
        raw_len: src.len(),
        data: out.into_boxed_slice(),
    }
}

pub(crate) fn decompress_bgra(compressed: &CompressedPixels) -> Vec<u8> {
    match compressed {
        CompressedPixels::Empty => Vec::new(),
        CompressedPixels::Raw(raw) => raw.to_vec(),
        CompressedPixels::BgraLz { raw_len, data } => {
            decode_bgra_lz(*raw_len, data).expect("lossless BGRA block must decode cleanly")
        }
    }
}

fn decode_bgra_lz(raw_len: usize, data: &[u8]) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(raw_len);
    let mut pos = 0usize;
    while pos < data.len() {
        let header = data[pos];
        pos += 1;
        let kind = header & KIND_MASK;
        let low6 = header & LEN_MASK;
        match kind {
            KIND_LITERAL => {
                let count = read_token_len(data, &mut pos, low6)?.checked_add(1)?;
                let byte_len = count.checked_mul(4)?;
                let end = pos.checked_add(byte_len)?;
                if out.len().checked_add(byte_len)? > raw_len || end > data.len() {
                    return None;
                }
                out.extend_from_slice(&data[pos..end]);
                pos = end;
            }
            KIND_RLE => {
                let count = read_token_len(data, &mut pos, low6)?.checked_add(2)?;
                let byte_len = count.checked_mul(4)?;
                let end = pos.checked_add(4)?;
                if out.len().checked_add(byte_len)? > raw_len || end > data.len() {
                    return None;
                }
                let px = [data[pos], data[pos + 1], data[pos + 2], data[pos + 3]];
                pos = end;
                out.extend_from_slice(&px);
                let match_start = out.len() - 4;
                let mut remaining = byte_len - 4;
                while remaining > 0 {
                    let available = out.len() - match_start;
                    let chunk = remaining.min(available);
                    out.extend_from_within(match_start..match_start + chunk);
                    remaining -= chunk;
                }
            }
            KIND_MATCH => {
                let count = read_token_len(data, &mut pos, low6)?.checked_add(2)?;
                let copy_bytes = count.checked_mul(4)?;
                let end = pos.checked_add(2)?;
                if out.len().checked_add(copy_bytes)? > raw_len || end > data.len() {
                    return None;
                }
                let offset_px = u16::from_le_bytes([data[pos], data[pos + 1]]) as usize;
                pos = end;
                if offset_px == 0 {
                    return None;
                }
                let offset_bytes = offset_px.checked_mul(4)?;
                let match_start = out.len().checked_sub(offset_bytes)?;
                let mut remaining = copy_bytes;
                while remaining > 0 {
                    let available = out.len() - match_start;
                    let chunk = remaining.min(available);
                    out.extend_from_within(match_start..match_start + chunk);
                    remaining -= chunk;
                }
            }
            _ => return None,
        }
    }
    (out.len() == raw_len).then_some(out)
}

impl CompressedPixels {
    #[cfg(test)]
    pub(crate) fn byte_len(&self) -> usize {
        match self {
            CompressedPixels::Empty => 0,
            CompressedPixels::Raw(raw) => raw.len(),
            CompressedPixels::BgraLz { data, .. } => data.len(),
        }
    }

    pub(crate) fn to_arc_vec(&self) -> Arc<Vec<u8>> {
        Arc::new(decompress_bgra(self))
    }
}

pub(crate) struct RecentCapture {
    capture_id: u64,
    view: RecentCaptureView,
    expires_ms: u64,
    width: u32,
    height: u32,
    pixels: CompressedPixels,
}

struct RecentThumb {
    id: u64,
    expires: Instant,
    w: u32,
    h: u32,
    pixels: CompressedPixels,
}

/// 프로토콜 워커에서 서비스 잠금 없이 읽는 최근 썸네일 단일 저장소.
#[derive(Clone, Default)]
pub struct RecentThumbStore(Arc<Mutex<Vec<RecentThumb>>>);

impl RecentThumbStore {
    fn put(&self, thumb: RecentThumb) {
        let mut entries = self.0.lock().unwrap_or_else(|e| e.into_inner());
        entries.retain(|item| item.id != thumb.id);
        entries.insert(0, thumb);
        entries.truncate(LIMIT);
    }

    fn retain_ids(&self, active_ids: &[u64]) {
        let mut entries = self.0.lock().unwrap_or_else(|e| e.into_inner());
        entries.retain(|item| active_ids.contains(&item.id));
    }

    fn clear(&self) {
        self.0.lock().unwrap_or_else(|e| e.into_inner()).clear();
    }

    pub fn bmp(&self, id: u64) -> Option<Vec<u8>> {
        let (w, h, compressed) = {
            let entries = self.0.lock().unwrap_or_else(|e| e.into_inner());
            let now = Instant::now();
            let entry = entries.iter().find(|image| image.id == id && now < image.expires)?;
            (entry.w, entry.h, entry.pixels.clone())
        };
        let raw = decompress_bgra(&compressed);
        Some(ink_domain::bmp::encode(w, h, &raw))
    }
}

impl RecentCapture {
    /// 판서 바탕은 모니터 크기다. 선택한 그림만 비율을 유지해 가운데 놓는다.
    pub(crate) fn draw_frame(&self, monitor_id: u32, bounds: PhysRect) -> (Frame, PhysRect) {
        let (mw, mh) = (bounds.w as u32, bounds.h as u32);
        let restored = self.pixels.to_arc_vec();
        if (self.width, self.height) == (mw, mh) {
            return (Frame { monitor_id, width: mw, height: mh, bgra: restored }, bounds);
        }
        let scaled;
        let (w, h, pixels) = if self.width > mw || self.height > mh {
            let (w, h, p) = image::thumbnail(self.width, self.height, &restored, mw, mh);
            scaled = p;
            (w, h, scaled.as_slice())
        } else {
            (self.width, self.height, restored.as_slice())
        };
        let rect = PhysRect::new(bounds.x + (bounds.w - w as i32) / 2, bounds.y + (bounds.h - h as i32) / 2, w as i32, h as i32);
        let (_, _, canvas) = image::crop(&[FrameRef { bounds: rect, w, h, bgra: pixels }], bounds);
        (Frame { monitor_id, width: mw, height: mh, bgra: Arc::new(canvas) }, rect)
    }
}

#[derive(Default)]
pub(crate) struct RecentCaptures {
    entries: VecDeque<RecentCapture>,
    seq: u64,
    thumbs: RecentThumbStore,
}

impl RecentCaptures {
    pub(crate) fn views(&self, now: u64) -> Vec<RecentCaptureView> {
        self.entries.iter().filter(|e| now < e.expires_ms).map(|e| e.view.clone()).collect()
    }

    pub(crate) fn get(&self, id: u64, now: u64) -> Option<&RecentCapture> {
        self.entries.iter().find(|e| e.view.id == id && now < e.expires_ms)
    }
}

type Thumbnail = (u32, u32, Vec<u8>);

pub(crate) struct CapturePreviews {
    preview: Thumbnail,
    tray: Thumbnail,
}

impl CapturePreviews {
    pub(crate) fn new(w: u32, h: u32, pixels: &[u8]) -> Self {
        let preview = image::thumbnail(w, h, pixels, 560, 360);
        let tray = image::thumbnail(preview.0, preview.1, &preview.2, 96, 96);
        Self { preview, tray }
    }
}

impl InkService {
    pub(crate) fn remember_capture(&mut self, capture: &LastCapture) -> String {
        self.remember_thumbnail(
            capture,
            image::thumbnail(capture.w, capture.h, &capture.bgra, 96, 96),
        )
    }

    fn remember_thumbnail(&mut self, capture: &LastCapture, (w, h, px): Thumbnail) -> String {
        let now = self.clock_ms();
        let captured_at = self.ports.clock.unix();
        let compressed_full = compress_bgra(&capture.bgra);
        let compressed_thumb = compress_bgra(&px);
        let recent = &mut self.cap.recent;
        recent.seq += 1;
        let id = recent.seq;
        let thumb_url = self.ports.overlay.recent_thumbnail_url(id);
        let expires_ms = now + TTL_MS;
        recent.entries.push_front(RecentCapture {
            capture_id: capture.id,
            view: RecentCaptureView { id, captured_at, thumb_url: thumb_url.clone() },
            expires_ms,
            width: capture.w,
            height: capture.h,
            pixels: compressed_full,
        });
        recent.entries.truncate(LIMIT);
        recent.thumbs.put(RecentThumb {
            id,
            expires: self.epoch + Duration::from_millis(expires_ms),
            w,
            h,
            pixels: compressed_thumb,
        });
        let active_ids: Vec<u64> = self.cap.recent.entries.iter().map(|e| e.view.id).collect();
        self.cap.recent.thumbs.retain_ids(&active_ids);
        self.ports.overlay.put_recent_thumbnail(id, w, h, Arc::new(px));
        self.ports.overlay.retain_recent_thumbnails(&active_ids);
        self.release_unlisted_result();
        thumb_url
    }

    /// 원본 이미지에서 `560×360` 프리뷰 썸네일을 1회만 만들고, 최근 캡처용 `96×96` 썸네일은 축소본에서 파생한다.
    pub(crate) fn remember_capture_and_preview(&mut self, capture: &LastCapture) -> String {
        self.remember_prepared_capture(
            capture,
            CapturePreviews::new(capture.w, capture.h, &capture.bgra),
        )
    }

    pub(crate) fn remember_prepared_capture(
        &mut self,
        capture: &LastCapture,
        previews: CapturePreviews,
    ) -> String {
        let (pw, ph, preview_px) = previews.preview;
        let recent_thumb = self.remember_thumbnail(capture, previews.tray);
        self.ports.overlay.thumbnail(pw, ph, preview_px).unwrap_or(recent_thumb)
    }

    fn release_unlisted_result(&mut self) {
        if self.cap.last.as_ref().is_some_and(|last| !self.cap.recent.entries.iter().any(|e| e.capture_id == last.id)) {
            self.cap.last = None;
        }
    }

    pub fn recent_thumb_store(&self) -> RecentThumbStore {
        self.cap.recent.thumbs.clone()
    }

    pub fn recent_thumbnail(&self, id: u64) -> Option<Vec<u8>> {
        self.cap.recent.thumbs.bmp(id)
    }

    pub(crate) fn expire_recent(&mut self, now: u64) {
        if self.cap.recent.entries.back().is_some_and(|e| now >= e.expires_ms) {
            self.cap.recent.entries.retain(|e| now < e.expires_ms);
            let active_ids: Vec<u64> = self.cap.recent.entries.iter().map(|e| e.view.id).collect();
            self.cap.recent.thumbs.retain_ids(&active_ids);
            self.ports.overlay.retain_recent_thumbnails(&active_ids);
            self.release_unlisted_result();
            self.emit_state();
        }
    }

    pub(crate) fn clear_recent(&mut self) {
        if !self.cap.recent.entries.is_empty() {
            self.cap.recent.entries.clear();
            self.cap.recent.thumbs.clear();
            self.ports.overlay.retain_recent_thumbnails(&[]);
            self.cap.last = None;
            self.emit_state();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 단색_bgra_프레임은_바이트_단위로_100퍼센트_무손실_복원된다() {
        let w = 640usize;
        let h = 360usize;
        let mut src = Vec::with_capacity(w * h * 4);
        for _ in 0..(w * h) {
            src.extend_from_slice(&[242, 118, 44, 255]);
        }
        let compressed = compress_bgra(&src);
        assert!(compressed.byte_len() * 100 < src.len(), "단색 프레임 고배율 압축");
        assert_eq!(decompress_bgra(&compressed), src);
    }

    #[test]
    fn ui_창_패턴_bgra_프레임은_5배_이상_메모리를_절감하고_완벽히_일치한다() {
        let w = 1024usize;
        let h = 640usize;
        let mut src = Vec::with_capacity(w * h * 4);
        for y in 0..h {
            for x in 0..w {
                let px = if y < 36 {
                    // 상단 제목 표시줄 + 우측 창 조절 버튼
                    if x > w - 120 && (x % 40) < 16 && (10..26).contains(&y) {
                        [90, 90, 220, 255]
                    } else {
                        [42, 38, 35, 255]
                    }
                } else if x < 220 {
                    // 좌측 탐색 사이드바 + 메뉴 줄 패턴
                    if (y % 32) >= 10 && (y % 32) < 22 && (24..180).contains(&x) && (x % 9 != 0) {
                        [185, 180, 175, 255]
                    } else {
                        [246, 245, 243, 255]
                    }
                } else if (80..920).contains(&x) && (72..580).contains(&y) {
                    // 본문 카드 테두리 + 텍스트 단락 줄무늬
                    if x == 80 || x == 919 || y == 72 || y == 579 {
                        [216, 214, 210, 255]
                    } else if (y % 28) >= 8 && (y % 28) < 16 && (108..780).contains(&x) && ((x * 7 + y / 28) % 11 != 0) {
                        [52, 50, 48, 255]
                    } else {
                        [255, 255, 255, 255]
                    }
                } else {
                    [236, 235, 232, 255]
                };
                src.extend_from_slice(&px);
            }
        }
        let compressed = compress_bgra(&src);
        assert!(
            compressed.byte_len() * 5 <= src.len(),
            "UI 창 패턴은 최소 5배 이상 절감되어야 한다 (원본 {}B, 압축 {}B)",
            src.len(),
            compressed.byte_len()
        );
        assert_eq!(decompress_bgra(&compressed), src);
    }

    #[test]
    fn 그라데이션과_무작위_노이즈_bgra_프레임도_100퍼센트_무손실_복원된다() {
        let w = 320usize;
        let h = 200usize;

        // 1) 2D 연속 그라데이션 + 주기적 대각선 반복 패턴
        let mut gradient = Vec::with_capacity(w * h * 4);
        for y in 0..h {
            for x in 0..w {
                gradient.push(((x * 255) / w) as u8);
                gradient.push(((y * 255) / h) as u8);
                gradient.push((((x + y) * 255) / (w + h)) as u8);
                gradient.push(255);
            }
        }
        let comp_grad = compress_bgra(&gradient);
        assert!(comp_grad.byte_len() <= gradient.len());
        assert_eq!(decompress_bgra(&comp_grad), gradient);

        // 2) 의사 무작위 노이즈(SplitMix64): 비압축 크기 초과 없이 Raw 폴백으로 100% 일치
        let mut state = 0x1234_5678_9ABC_DEF0u64;
        let mut noise = Vec::with_capacity(w * h * 4);
        for _ in 0..(w * h) {
            state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
            let mut z = state;
            z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
            z ^= z >> 31;
            noise.extend_from_slice(&(z as u32).to_le_bytes());
        }
        let comp_noise = compress_bgra(&noise);
        assert_eq!(comp_noise.byte_len(), noise.len(), "무작위 노이즈는 부풀림 없이 Raw 폴백");
        assert_eq!(decompress_bgra(&comp_noise), noise);

        // 3) 빈 슬라이스 및 비정렬 길이 방어 검증
        assert!(decompress_bgra(&compress_bgra(&[])).is_empty());
        assert_eq!(decompress_bgra(&compress_bgra(&[1, 2, 3, 4, 5])), vec![1, 2, 3, 4, 5]);
    }

    #[test]
    fn 썸네일_단일_저장소는_압축_보관_뒤_온디맨드_bmp를_복원하고_만료_정리한다() {
        let store = RecentThumbStore::default();
        let px = [40, 120, 220, 255].repeat(16 * 16);
        store.put(RecentThumb {
            id: 7,
            expires: Instant::now() + Duration::from_secs(60),
            w: 16,
            h: 16,
            pixels: compress_bgra(&px),
        });
        let expected_bmp = ink_domain::bmp::encode(16, 16, &px);
        assert_eq!(store.bmp(7), Some(expected_bmp));
        store.retain_ids(&[]);
        assert_eq!(store.bmp(7), None);
    }
}
