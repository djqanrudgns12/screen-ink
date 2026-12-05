//! 트레이의 최근 캡처. 픽셀과 작은 미리보기는 앱 메모리에만 둔다.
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

pub(crate) struct RecentCapture {
    view: RecentCaptureView,
    expires_ms: u64,
    width: u32,
    height: u32,
    pixels: Arc<Vec<u8>>,
    thumb: Arc<RecentThumb>,
}

struct RecentThumb {
    id: u64,
    expires: Instant,
    w: u32,
    h: u32,
    pixels: Arc<Vec<u8>>,
}

/// 프로토콜 워커에서 서비스 잠금 없이 읽는 최근 썸네일 목록.
#[derive(Clone, Default)]
pub struct RecentThumbStore(Arc<Mutex<Vec<Arc<RecentThumb>>>>);

impl RecentThumbStore {
    pub fn bmp(&self, id: u64) -> Option<Vec<u8>> {
        let image = {
            let entries = self.0.lock().unwrap_or_else(|e| e.into_inner());
            let now = Instant::now();
            entries
                .iter()
                .find(|image| image.id == id && now < image.expires)?
                .clone()
        };
        Some(ink_domain::bmp::encode(image.w, image.h, &image.pixels))
    }
}

impl RecentCapture {
    /// 판서 바탕은 모니터 크기다. 선택한 그림만 비율을 유지해 가운데 놓는다.
    pub(crate) fn draw_frame(&self, monitor_id: u32, bounds: PhysRect) -> (Frame, PhysRect) {
        let (mw, mh) = (bounds.w as u32, bounds.h as u32);
        if (self.width, self.height) == (mw, mh) {
            return (Frame { monitor_id, width: mw, height: mh, bgra: self.pixels.clone() }, bounds);
        }
        let scaled;
        let (w, h, pixels) = if self.width > mw || self.height > mh {
            let (w, h, p) = image::thumbnail(self.width, self.height, &self.pixels, mw, mh);
            scaled = p;
            (w, h, scaled.as_slice())
        } else {
            (self.width, self.height, self.pixels.as_slice())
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
    fn publish_thumbnails(&self) {
        let entries = self.entries.iter().map(|e| e.thumb.clone()).collect();
        *self.thumbs.0.lock().unwrap_or_else(|e| e.into_inner()) = entries;
    }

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
        let recent = &mut self.cap.recent;
        recent.seq += 1;
        let id = recent.seq;
        let thumb_url = self.ports.overlay.recent_thumbnail_url(id);
        let expires_ms = now + TTL_MS;
        let px = Arc::new(px);
        recent.entries.push_front(RecentCapture {
            view: RecentCaptureView { id, captured_at, thumb_url: thumb_url.clone() },
            expires_ms,
            width: capture.w,
            height: capture.h,
            pixels: capture.bgra.clone(),
            thumb: Arc::new(RecentThumb {
                id,
                expires: self.epoch + Duration::from_millis(expires_ms),
                w,
                h,
                pixels: Arc::clone(&px),
            }),
        });
        recent.entries.truncate(LIMIT);
        recent.publish_thumbnails();
        let active_ids: Vec<u64> = self.cap.recent.entries.iter().map(|e| e.view.id).collect();
        self.ports.overlay.put_recent_thumbnail(id, w, h, px);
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
        if self.cap.last.as_ref().is_some_and(|last| !self.cap.recent.entries.iter().any(|e| Arc::ptr_eq(&e.pixels, &last.bgra))) {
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
            self.cap.recent.publish_thumbnails();
            let active_ids: Vec<u64> = self.cap.recent.entries.iter().map(|e| e.view.id).collect();
            self.ports.overlay.retain_recent_thumbnails(&active_ids);
            self.release_unlisted_result();
            self.emit_state();
        }
    }

    pub(crate) fn clear_recent(&mut self) {
        if !self.cap.recent.entries.is_empty() {
            self.cap.recent.entries.clear();
            self.cap.recent.publish_thumbnails();
            self.ports.overlay.retain_recent_thumbnails(&[]);
            self.cap.last = None;
            self.emit_state();
        }
    }
}
