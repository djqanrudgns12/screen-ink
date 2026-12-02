//! 실시간 확대 돋보기(M13, R-ZOOM-1·2·4 — 맥). Windows `magnifier.rs`(Magnification API)와 같은 포트(`Magnifier`).
//!
//! - 그 모니터를 덮는 활성화하지 않는 패널 하나(클릭 통과·창 공유 끔·모든 Space, 정지 패널과 같은 층) + CALayer.
//! - `SCStream`(그 디스플레이, **우리 앱 창은 모두 뺌** = R-ZOOM-4, 원래 해상도, 60 fps)의 프레임 IOSurface를
//!   층 내용으로 바로 붙이고, 원본 사각형은 `contentsRect`(정규화)로 고른다 — 확대는 창 서버(GPU)가 한다. 복사 없음.
//! - 커서는 Windows(`MS_SHOWMAGNIFIEDCURSOR` + 진짜 커서 숨김)처럼 **확대된 커서**를 확대 자리에 보인다: 진짜 커서는
//!   그 모니터 안에 있을 때만 숨기고, 지금 시스템 커서 그림을 층 하나로 그린다(SCK는 숨긴 커서를 찍지 않는다 —
//!   2026-11-27 실측, 그래서 스트림은 커서 없이). 뒤에 있는 앱은 공개 API로 커서를 못 숨겨서(2026-11-26 실측) 비공개 연결
//!   속성 `SetsCursorInBackground`를 켠 뒤 숨긴다. 그 함수가 없으면 진짜 커서를 그대로 두고 확대 커서는 그리지 않는다
//!   (기본 '마우스 위치대로'에서는 진짜 커서가 곧 확대 자리라 어긋나지 않는다).
//! - 패널·층은 메인 스레드 전용(thread_local). 서비스는 메인 스레드에서 부른다.

use crate::coords::{Placed, RectF};
use crate::window::{overlay_level, screen_frame, SpacePolicy};
use block2::RcBlock;
use ink_app::{Frame, MagnifierFrame};
use ink_domain::geometry::PhysRect;
use ink_domain::zoom::{FollowMode, ViewportF};
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, NSObject, ProtocolObject};
use objc2::{define_class, msg_send, AnyThread, DefinedClass, MainThreadMarker, MainThreadOnly};
use objc2_app_kit::{NSBackingStoreType, NSColor, NSCursor, NSPanel, NSView, NSWindowAnimationBehavior, NSWindowCollectionBehavior, NSWindowSharingType, NSWindowStyleMask};
use objc2_core_foundation::{CGPoint, CGRect, CGSize};
use objc2_core_media::{CMSampleBuffer, CMTime};
use objc2_foundation::{NSArray, NSError, NSObjectProtocol, NSPoint, NSRect, NSSize};
use objc2_quartz_core::{CALayer, CATransaction};
use objc2_screen_capture_kit::{SCContentFilter, SCRunningApplication, SCStream, SCStreamConfiguration, SCStreamOutput, SCStreamOutputType};
use std::cell::{Cell, RefCell};
use std::ffi::{c_char, c_void};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::time::{Duration, Instant};

/// 정지 패널과 같은 층(웹뷰 오버레이·HUD·섬 아래).
fn mag_level() -> isize {
    overlay_level() - 1
}
/// 첫 그림을 기다리는 시간.
const FIRST_FRAME_WAIT: Duration = Duration::from_millis(800);
const START_WAIT: Duration = Duration::from_secs(3);
/// 확대 커서 크기 상한(1× 고정 — 1.0배 초과 확대 시 거대한 커서로 시야를 가리지 않게).
const CURSOR_MAX_SCALE: f64 = 1.0;
/// 커서 모양(화살표·I 자 등)을 다시 읽는 틱 간격(≈ 10 Hz).
const CURSOR_SHAPE_TICKS: u32 = 6;

/// 맥 확대 커서 정책: `Pointer`·`Locked`는 네이티브 1× OS 커서를 유지하고,
/// `Smooth`/`Instant` 비고정 추적 중에만 1× 고정 크기로 확대 핫스폿에 커서 층을 그린다.
pub fn should_draw_magnified_cursor(locked: bool, follow: FollowMode) -> bool {
    !locked && follow != FollowMode::Pointer
}

type CFTypeRef = *const c_void;

#[link(name = "CoreMedia", kind = "framework")]
extern "C" {
    fn CMSampleBufferGetImageBuffer(sbuf: &CMSampleBuffer) -> CFTypeRef;
}
#[link(name = "CoreVideo", kind = "framework")]
extern "C" {
    fn CVPixelBufferGetWidth(pb: CFTypeRef) -> usize;
    fn CVPixelBufferGetHeight(pb: CFTypeRef) -> usize;
    fn CVPixelBufferGetPixelFormatType(pb: CFTypeRef) -> u32;
    fn CVPixelBufferGetBytesPerRow(pb: CFTypeRef) -> usize;
    fn CVPixelBufferGetDataSize(pb: CFTypeRef) -> usize;
    fn CVPixelBufferLockBaseAddress(pb: CFTypeRef, flags: u64) -> i32;
    fn CVPixelBufferUnlockBaseAddress(pb: CFTypeRef, flags: u64) -> i32;
    fn CVPixelBufferGetBaseAddress(pb: CFTypeRef) -> *const u8;
    fn CVPixelBufferGetIOSurface(pb: CFTypeRef) -> CFTypeRef;
}
#[link(name = "CoreFoundation", kind = "framework")]
extern "C" {
    static kCFBooleanTrue: CFTypeRef;
    fn CFRetain(cf: CFTypeRef) -> CFTypeRef;
    fn CFRelease(cf: CFTypeRef);
    fn CFStringCreateWithBytes(alloc: CFTypeRef, bytes: *const u8, len: isize, encoding: u32, external: bool) -> CFTypeRef;
}
#[link(name = "CoreGraphics", kind = "framework")]
extern "C" {
    fn CGMainDisplayID() -> u32;
    fn CGDisplayHideCursor(display: u32) -> i32;
    fn CGDisplayShowCursor(display: u32) -> i32;
}
extern "C" {
    fn dlsym(handle: *mut c_void, symbol: *const c_char) -> *mut c_void;
}
const RTLD_DEFAULT: *mut c_void = -2isize as *mut c_void;
const UTF8: u32 = 0x0800_0100;

/// 연속 원점(`ViewportF`) -> 층 `contentsRect`(정규화, 원점 왼쪽 아래).
/// 정수 반올림 없이 실수 원점을 그대로 넘겨 톱니 떨림 0을 유지한다.
pub fn contents_rect_f(monitor: PhysRect, vp: ViewportF) -> RectF {
    let (mw, mh) = (monitor.w.max(1) as f64, monitor.h.max(1) as f64);
    let k = if vp.scale.is_finite() && vp.scale >= 1.0 { 1.0 / vp.scale } else { 1.0 };
    let x = (vp.ox / mw).clamp(0.0, (1.0 - k).max(0.0));
    let top = (vp.oy / mh).clamp(0.0, (1.0 - k).max(0.0));
    RectF::new(x, (1.0 - top - k).max(0.0), k, k)
}

/// 원본 왼쪽 위(물리 px)·배율 → 층 `contentsRect`(하위 호환 래퍼).
pub fn contents_rect(monitor: PhysRect, source: PhysRect, scale: f64) -> RectF {
    contents_rect_f(
        monitor,
        ViewportF {
            ox: (source.x - monitor.x) as f64,
            oy: (source.y - monitor.y) as f64,
            scale,
        },
    )
}

fn cg(r: RectF) -> CGRect {
    CGRect { origin: CGPoint { x: r.x, y: r.y }, size: CGSize { width: r.w, height: r.h } }
}

/// 스레드 사이로 넘기는 껍데기(SCK 객체·CVPixelBuffer 포인터). 넘긴 뒤에는 받는 쪽만 쓴다.
struct Hold<T>(T);
// SAFETY: 위 규칙.
unsafe impl<T> Send for Hold<T> {}

struct Panel {
    window: Retained<NSPanel>,
    root: Retained<CALayer>,
    image: Retained<CALayer>,
    metal: Option<crate::metal_magnifier::MetalRenderer>,
    /// 확대 커서(시스템 커서 그림)
    cursor: Retained<CALayer>,
    /// 지금 층에 붙은 프레임(CVPixelBuffer, retain) — 붙어 있는 동안 SCK 풀이 다시 쓰지 않게 쥔다
    current: Option<CFTypeRef>,
    /// Metal 재렌더용 마지막 뷰포트·모니터 좌표
    last_vp: Option<(ViewportF, PhysRect)>,
    crisp_text: bool,
    metal_dirty: bool,
    last_rendered: Option<(usize, f64, f64, f64, bool)>,
    capturable: Cell<bool>,
}

/// 프로세스 전역 공유 호환 상태 — 프리워밍 `PANEL` 생성 시점과 `set_share_compat` 간 경합 방지.
static SHARE_COMPAT: AtomicBool = AtomicBool::new(true);

fn env_force_share() -> bool {
    std::env::var("SCREEN_INK_ZOOM_SHARE").is_ok_and(|v| v == "1")
}

fn target_panel_capturable() -> bool {
    crate::share_policy::panel_capturable(SHARE_COMPAT.load(Ordering::Acquire), env_force_share())
}

/// `work` 영역(Dock/메뉴바 자동 숨김 등) 변동을 무시하고 동일 물리 디스플레이·해상도·배율인지 판정한다(`3-DRAW-MAC`).
pub fn placed_same_display(a: &Placed, b: &Placed) -> bool {
    a.display == b.display && a.phys == b.phys && (a.scale - b.scale).abs() < 1e-6
}

impl Panel {
    /// 층의 확대 사각형과 커서 층을 합성하기 전의 BGRA 버퍼를 판서에 넘긴다.
    fn original_frame(&self, screen: &Placed) -> Option<Frame> {
        let Some(pb) = self.current else {
            log::debug!("mac zoom original_frame miss: reason=no_pb");
            return None;
        };
        // SAFETY: 패널이 붙잡은 완전한 표본이다. 메인 스레드에서 빌린 동안 교체될 수 없다.
        unsafe {
            let (w, h) = (CVPixelBufferGetWidth(pb), CVPixelBufferGetHeight(pb));
            if w == 0 || h == 0 {
                log::debug!("mac zoom original_frame miss: reason=zero_size");
                return None;
            }
            if CVPixelBufferGetPixelFormatType(pb) != u32::from_be_bytes(*b"BGRA") {
                log::debug!("mac zoom original_frame miss: reason=format_mismatch");
                return None;
            }
            const READ_ONLY: u64 = 1;
            if CVPixelBufferLockBaseAddress(pb, READ_ONLY) != 0 {
                log::debug!("mac zoom original_frame miss: reason=lock_failed");
                return None;
            }
            let base = CVPixelBufferGetBaseAddress(pb);
            let size = CVPixelBufferGetDataSize(pb);
            // 잠근 동안에만 주소를 빌린다. 판서 세션은 자체 사본을 쥔다.
            let bgra = if base.is_null() || size > isize::MAX as usize {
                None
            } else {
                copy_rows(std::slice::from_raw_parts(base, size), w, h, CVPixelBufferGetBytesPerRow(pb))
            };
            CVPixelBufferUnlockBaseAddress(pb, READ_ONLY);
            let Some(bgra) = bgra else {
                log::debug!("mac zoom original_frame miss: reason=copy_rows_failed");
                return None;
            };
            let target_w = u32::try_from(screen.phys.w).ok()?;
            let target_h = u32::try_from(screen.phys.h).ok()?;
            let bgra = if w != target_w as usize || h != target_h as usize {
                let Some(norm) = ink_domain::zoom_filter::normalize_bgra_frame(
                    &bgra,
                    w as u32,
                    h as u32,
                    target_w,
                    target_h,
                ) else {
                    log::debug!(
                        "mac zoom original_frame miss: reason=normalize_failed got={}x{} expected={}x{}",
                        w,
                        h,
                        target_w,
                        target_h
                    );
                    return None;
                };
                log::info!("mac zoom original_frame normalized: {}x{} -> {}x{}", w, h, target_w, target_h);
                norm
            } else {
                bgra
            };
            Some(Frame {
                monitor_id: screen.id,
                width: target_w,
                height: target_h,
                bgra: Arc::new(bgra),
            })
        }
    }

    fn apply_colorspace(&self) {
        // SAFETY: NSWindow·CAMetalLayer 색공간과 EDR 설정을 sRGB 기본값으로 맞춘다(NEW-14).
        unsafe {
            let cs: *mut AnyObject = msg_send![objc2::class!(NSColorSpace), sRGBColorSpace];
            let _: () = msg_send![&*self.window, setColorSpace: cs];
        }
        if let Some(m) = &self.metal {
            m.apply_colorspace();
        }
    }

    fn apply_iosurface_fallback(&self, pb: Option<CFTypeRef>, vp: Option<(ViewportF, PhysRect)>) {
        quiet(|| {
            if let Some((vp, mon)) = vp {
                let r = contents_rect_f(mon, vp);
                if r.x.is_finite() && r.y.is_finite() && r.w.is_finite() && r.h.is_finite() {
                    self.image.setContentsRect(cg(r));
                }
            }
            // SAFETY: IOSurfaceRef는 IOSurface 객체와 무료 다리 — 층이 contents로 따로 쥔다(retain).
            unsafe {
                let surface = pb.map(|p| CVPixelBufferGetIOSurface(p)).filter(|s| !s.is_null());
                self.image.setContents(surface.map(|s| &*(s as *const AnyObject)));
            }
            if let Some(m) = &self.metal {
                m.layer().setHidden(true);
            }
            self.image.setHidden(false);
        });
    }

    fn configure_layers(&mut self, placed: &Placed, monitor: PhysRect, vp: ViewportF, crisp_text: bool) {
        self.last_vp = Some((vp, monitor));
        self.crisp_text = crisp_text;
        self.metal_dirty = true;
        self.last_rendered = None;
        self.apply_colorspace();
        let Some(bounds) = crate::coords::finite_rect(0.0, 0.0, placed.pt.w, placed.pt.h) else {
            return;
        };
        let full = cg(bounds);
        let r = contents_rect_f(monitor, vp);
        quiet(|| {
            self.root.setFrame(full);
            self.root.setContentsScale(placed.scale);
            self.image.setFrame(full);
            self.image.setContentsScale(placed.scale);
            if r.x.is_finite() && r.y.is_finite() && r.w.is_finite() && r.h.is_finite() {
                self.image.setContentsRect(cg(r));
            }
            self.cursor.setContentsScale(placed.scale);
            if let Some(m) = self.metal.as_mut() {
                m.configure(placed.pt.w, placed.pt.h, placed.scale, monitor.w.max(1) as u32, monitor.h.max(1) as u32);
                self.image.setHidden(true);
                m.layer().setHidden(false);
            } else {
                self.image.setHidden(false);
            }
        });
    }

    fn rerender_current(&mut self) {
        self.rerender_current_inner(false);
    }

    fn rerender_current_sync(&mut self) {
        self.rerender_current_inner(true);
    }

    fn rerender_current_inner(&mut self, sync_first: bool) {
        if let (Some(pb), Some((vp, mon))) = (self.current, self.last_vp) {
            if let Some(m) = self.metal.as_ref() {
                let key = (pb as usize, vp.ox, vp.oy, vp.scale, self.crisp_text);
                if !sync_first && !self.metal_dirty && self.last_rendered == Some(key) && !m.layer().isHidden() {
                    return;
                }
                let use_sync = sync_first || m.layer().isHidden();
                // SAFETY: `self.current`는 `set_frame`에서 유효한 `CVPixelBufferRef`로 retain되어 보관 중이다.
                let rendered = unsafe {
                    if use_sync {
                        m.render_pixel_buffer_sync(pb, vp, mon, self.crisp_text)
                    } else {
                        m.render_pixel_buffer(pb, vp, mon, self.crisp_text)
                    }
                };
                if rendered {
                    quiet(|| {
                        self.image.setHidden(true);
                        m.layer().setHidden(false);
                    });
                    self.metal_dirty = false;
                    self.last_rendered = Some(key);
                } else {
                    self.metal_dirty = true;
                    if use_sync {
                        self.apply_iosurface_fallback(Some(pb), Some((vp, mon)));
                    }
                }
            } else {
                self.apply_iosurface_fallback(Some(pb), Some((vp, mon)));
            }
        }
    }

    /// 첫 프레임·재개 직전 동기 프레젠트(실패 시 IOSurface CALayer 동일 트랜잭션 폴백)로 0-Flash를 보장한다(`CORE-03`).
    fn set_frame_sync(&mut self, pb: CFTypeRef) {
        self.set_frame_inner(Some(pb), true);
    }

    /// 프레임 하나를 붙이고 지난 것을 놓는다(None = 비우기). 암묵 애니메이션 없이.
    fn set_frame(&mut self, pb: Option<CFTypeRef>) {
        self.set_frame_inner(pb, false);
    }

    fn set_frame_inner(&mut self, pb: Option<CFTypeRef>, sync_first: bool) {
        if pb.is_none() {
            self.last_vp = None;
            self.metal_dirty = false;
            self.last_rendered = None;
        }
        let handled_by_metal = match (pb, self.metal.as_ref(), self.last_vp) {
            (Some(p), Some(m), Some((vp, mon))) => {
                let use_sync = sync_first || m.layer().isHidden();
                // SAFETY: 호출자가 방금 retain해 넘긴 유효한 `CVPixelBufferRef`.
                let rendered = unsafe {
                    if use_sync {
                        m.render_pixel_buffer_sync(p, vp, mon, self.crisp_text)
                    } else {
                        m.render_pixel_buffer(p, vp, mon, self.crisp_text)
                    }
                };
                if rendered {
                    quiet(|| {
                        self.image.setHidden(true);
                        m.layer().setHidden(false);
                    });
                    self.metal_dirty = false;
                    self.last_rendered = Some((p as usize, vp.ox, vp.oy, vp.scale, self.crisp_text));
                    true
                } else {
                    // 다음 서비스 틱에서 직전 최신 프레임 재제출을 보장한다(프레임 누락 방지).
                    self.metal_dirty = true;
                    // 첫 프레임·폴백 직후에는 IOSurface 동시 트랜잭션으로 검정 0-Flash를 지킨다.
                    !use_sync
                }
            }
            _ => self.metal.is_some() && pb.is_none(),
        };
        if !handled_by_metal {
            self.apply_iosurface_fallback(pb, self.last_vp);
        }
        if let Some(old) = std::mem::replace(&mut self.current, pb) {
            // SAFETY: 이전에 retain한 것을 놓는다.
            unsafe { CFRelease(old) };
        }
    }
}

/// 행 끝 여백을 건너뛰고 알파를 불투명으로 맞춘다. 줄 순서와 원본 색은 유지한다.
fn copy_rows(src: &[u8], w: usize, h: usize, stride: usize) -> Option<Vec<u8>> {
    let bytes = w.checked_mul(4)?;
    if bytes == 0 || h == 0 || stride < bytes || src.len() < stride.checked_mul(h - 1)?.checked_add(bytes)? {
        return None;
    }
    let mut out = Vec::with_capacity(bytes.checked_mul(h)?);
    for row in src.chunks(stride).take(h) {
        out.extend_from_slice(&row[..bytes]);
    }
    for pixel in out.chunks_exact_mut(4) {
        pixel[3] = 255;
    }
    Some(out)
}

thread_local! {
    static PANEL: RefCell<Option<Panel>> = const { RefCell::new(None) };
}

/// 앱 기동 후 메인 스레드 유휴 슬롯에서 `PANEL` + `CAMetalLayer(1x1)`만 미리 생성한다(`CORE-03`).
/// 창은 `orderFront`하지 않고 `drawableSize = 1x1`이므로 화면 점프·4K 100MB 상주가 없다.
pub fn prewarm_panel() {
    let Some(mtm) = MainThreadMarker::new() else {
        return;
    };
    crate::guard::objc_guard("magnifier::prewarm_panel", || {
        PANEL.with_borrow_mut(|p| {
            let _ = p.get_or_insert_with(|| make_panel(mtm));
        });
    });
}

fn quiet(f: impl FnOnce()) {
    CATransaction::begin();
    CATransaction::setDisableActions(true);
    f();
    CATransaction::commit();
}

fn make_panel(mtm: MainThreadMarker) -> Panel {
    let rect = NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(1.0, 1.0));
    let style = NSWindowStyleMask::Borderless | NSWindowStyleMask::NonactivatingPanel;
    let window = NSPanel::initWithContentRect_styleMask_backing_defer(NSPanel::alloc(mtm), rect, style, NSBackingStoreType::Buffered, false);
    // SAFETY: 우리가 Retained로 쥐고 있으니 닫아도 놓이지 않게.
    unsafe { window.setReleasedWhenClosed(false) };
    window.setOpaque(true);
    window.setBackgroundColor(Some(&NSColor::blackColor()));
    window.setHasShadow(false);
    window.setIgnoresMouseEvents(true);
    window.setHidesOnDeactivate(false);
    window.setLevel(mag_level());
    window.setCollectionBehavior(NSWindowCollectionBehavior(SpacePolicy::AllSpaces.behavior_bits()));
    // 확인용(SCREEN_INK_ZOOM_SHARE=1) 또는 `zoom.shareCompat == true`일 때 ReadOnly로 원격 화면 공유 허용
    let capturable = target_panel_capturable();
    window.setSharingType(if capturable { NSWindowSharingType::ReadOnly } else { NSWindowSharingType::None });
    window.setAnimationBehavior(NSWindowAnimationBehavior::None);
    // SAFETY: 창 색 공간을 SCK(sRGB)와 맞춘다(정지 패널과 같은 까닭 — 넘길 때 CPU 색 변환을 피한다).
    unsafe {
        let cs: *mut AnyObject = msg_send![objc2::class!(NSColorSpace), sRGBColorSpace];
        let _: () = msg_send![&*window, setColorSpace: cs];
    }
    let root = CALayer::layer();
    let image = CALayer::layer();
    let metal = match crate::metal_magnifier::MetalRenderer::new() {
        Ok(m) => Some(m),
        Err(e) => {
            log::warn!("mac zoom metal init failed, falling back to CALayer: {e}");
            None
        }
    };
    let cursor = CALayer::layer();
    cursor.setHidden(true);
    root.addSublayer(&image);
    if let Some(m) = &metal {
        root.addSublayer(m.layer());
    }
    root.addSublayer(&cursor);
    let view = NSView::initWithFrame(NSView::alloc(mtm), rect);
    view.setLayer(Some(&root));
    view.setWantsLayer(true);
    window.setContentView(Some(&view));
    Panel {
        window,
        root,
        image,
        metal,
        cursor,
        current: None,
        last_vp: None,
        crisp_text: true,
        metal_dirty: false,
        last_rendered: None,
        capturable: Cell::new(capturable),
    }
}

impl Panel {
    fn apply_sharing(&self) {
        let next = target_panel_capturable();
        if self.capturable.get() != next {
            self.window.setSharingType(if next { NSWindowSharingType::ReadOnly } else { NSWindowSharingType::None });
            self.capturable.set(next);
        }
    }
}

/// SCK 표본 큐에서 프레임을 받는다. 첫 프레임은 `start`가 기다리는 채널로, 그다음은 단일 슬롯 최신 교체 후 메인 대기열로 붙인다.
/// 세대가 바뀌면(멈춤) 버린다.
struct Sink {
    excludes_self: bool,
    gen: Arc<AtomicU64>,
    mine: u64,
    paused: Arc<AtomicBool>,
    skip_next_frame: Arc<AtomicBool>,
    first: Mutex<Option<mpsc::Sender<Hold<CFTypeRef>>>>,
    latest: Arc<Mutex<Option<Hold<CFTypeRef>>>>,
    dispatch_pending: Arc<AtomicBool>,
}

impl Sink {
    fn clear_latest(&self) {
        if let Some(old) = self.latest.lock().unwrap_or_else(|e| e.into_inner()).take() {
            // SAFETY: 잔여 미처리 프레임 retain 해제(DZ-13).
            unsafe { CFRelease(old.0) };
        }
    }

    fn on_frame(&self, buf: &CMSampleBuffer) {
        if self.gen.load(Ordering::SeqCst) != self.mine || self.paused.load(Ordering::SeqCst) {
            return;
        }
        // SAFETY: SCK가 준 살아 있는 표본. 완전한 프레임만(화면이 그대로면 SCK가 이미지 없는 표본을 준다).
        // DZ-13: 빈/불완전 샘플은 스킵 플래그를 소모하지 않도록 먼저 검증한다.
        let pb = unsafe {
            if !buf.is_valid() || !crate::recorder::frame_complete(buf) {
                return;
            }
            if self.skip_next_frame.swap(false, Ordering::SeqCst) {
                return;
            }
            let pb = CMSampleBufferGetImageBuffer(buf);
            if pb.is_null() || CVPixelBufferGetIOSurface(pb).is_null() {
                return;
            }
            Hold(CFRetain(pb))
        };
        if let Some(tx) = self.first.lock().unwrap_or_else(|e| e.into_inner()).take() {
            if let Err(mpsc::SendError(pb)) = tx.send(pb) {
                // SAFETY: 받을 쪽이 없다 — retain한 것을 놓는다.
                unsafe { CFRelease(pb.0) };
            }
            return;
        }
        // 단일 슬롯 최신 교체: 아직 메인 스레드가 못 가져간 지난 프레임은 바로 해제해 대기열 적체를 막는다.
        let prev = self.latest.lock().unwrap_or_else(|e| e.into_inner()).replace(pb);
        if let Some(old) = prev {
            // SAFETY: 덮어쓴 미처리 프레임 retain 해제.
            unsafe { CFRelease(old.0) };
        }
        if self.dispatch_pending.swap(true, Ordering::SeqCst) {
            return;
        }
        let (gen, mine, paused) = (self.gen.clone(), self.mine, self.paused.clone());
        let latest = self.latest.clone();
        let flag = self.dispatch_pending.clone();
        dispatch2::DispatchQueue::main().exec_async(move || {
            flag.store(false, Ordering::SeqCst);
            let Some(pb) = latest.lock().unwrap_or_else(|e| e.into_inner()).take() else {
                return;
            };
            // DZ-09: 일시정지 중에는 메인 큐에 늦게 닿은 프레임을 패널에 덮어쓰지 않고 버린다.
            let used = gen.load(Ordering::SeqCst) == mine
                && !paused.load(Ordering::SeqCst)
                && PANEL.with_borrow_mut(|p| match p.as_mut() {
                    Some(p) => {
                        p.set_frame(Some(pb.0));
                        true
                    }
                    None => false,
                });
            if !used {
                // SAFETY: 붙이지 않았다 — retain한 것을 놓는다.
                unsafe { CFRelease(pb.0) };
            }
        });
    }
}

impl Drop for Sink {
    fn drop(&mut self) {
        if let Some(leftover) = self.latest.lock().unwrap_or_else(|e| e.into_inner()).take() {
            // SAFETY: 남은 미처리 프레임 해제.
            unsafe { CFRelease(leftover.0) };
        }
    }
}

define_class!(
    // SAFETY: NSObject는 하위 클래스 요구가 없고, Drop을 구현하지 않는다.
    #[unsafe(super(NSObject))]
    #[name = "ShookshokZoomOutput"]
    #[ivars = Sink]
    struct ZoomOutput;

    unsafe impl NSObjectProtocol for ZoomOutput {}

    unsafe impl SCStreamOutput for ZoomOutput {
        #[unsafe(method(stream:didOutputSampleBuffer:ofType:))]
        fn stream_did_output(&self, _stream: &SCStream, buf: &CMSampleBuffer, kind: SCStreamOutputType) {
            if kind == SCStreamOutputType::Screen {
                self.ivars().on_frame(buf);
            }
        }
    }
);

impl ZoomOutput {
    fn new(sink: Sink) -> Retained<Self> {
        let this = Self::alloc().set_ivars(sink);
        // SAFETY: NSObject init.
        unsafe { msg_send![super(this), init] }
    }
}

fn wait_done(f: impl FnOnce(&block2::DynBlock<dyn Fn(*mut NSError)>), wait: Duration) -> Result<(), String> {
    let (tx, rx) = mpsc::channel::<Result<(), String>>();
    let block = RcBlock::new(move |err: *mut NSError| {
        // SAFETY: SCK가 넘긴 오류 포인터는 이 호출 동안 유효하다.
        let _ = tx.send(match unsafe { err.as_ref() } {
            Some(e) => Err(format!("{}", e.code())),
            None => Ok(()),
        });
    });
    f(&block);
    rx.recv_timeout(wait).map_err(|_| "timed out".to_string())?
}

/// 뒤에 있는 앱도 커서를 숨길 수 있게 하는 비공개 연결 속성. 함수가 없거나 실패하면 false.
fn allow_background_cursor() -> bool {
    type DefaultConnection = unsafe extern "C" fn() -> i32;
    type SetProperty = unsafe extern "C" fn(i32, i32, CFTypeRef, CFTypeRef) -> i32;
    // SAFETY: 이름으로 찾은 함수만 부른다(서명은 널리 쓰이는 SkyLight 선언). 문자열은 여기서 만들고 놓는다.
    unsafe {
        let conn = dlsym(RTLD_DEFAULT, c"_CGSDefaultConnection".as_ptr());
        let set = dlsym(RTLD_DEFAULT, c"CGSSetConnectionProperty".as_ptr());
        if conn.is_null() || set.is_null() {
            return false;
        }
        let conn: DefaultConnection = std::mem::transmute::<*mut c_void, DefaultConnection>(conn);
        let set: SetProperty = std::mem::transmute::<*mut c_void, SetProperty>(set);
        let name = b"SetsCursorInBackground";
        let key = CFStringCreateWithBytes(std::ptr::null(), name.as_ptr(), name.len() as isize, UTF8, false);
        if key.is_null() {
            return false;
        }
        let cid = conn();
        let r = set(cid, cid, key, kCFBooleanTrue);
        CFRelease(key);
        r == 0
    }
}

/// 커서 화소(실수 물리 px)가 확대 화면에서 놓이는 자리(연속 원점 `ViewportF` 기준).
pub fn magnified_point_f(monitor: PhysRect, vp: ViewportF, cursor: (f64, f64)) -> (f64, f64) {
    let ox = monitor.x as f64 + vp.ox;
    let oy = monitor.y as f64 + vp.oy;
    (
        monitor.x as f64 + (cursor.0 + 0.5 - ox) * vp.scale - 0.5,
        monitor.y as f64 + (cursor.1 + 0.5 - oy) * vp.scale - 0.5,
    )
}

/// 커서 화소(실수 물리 px)가 확대 화면에서 놓이는 자리 — 하위 호환 래퍼.
pub fn magnified_point(monitor: PhysRect, source: PhysRect, scale: f64, cursor: (f64, f64)) -> (f64, f64) {
    magnified_point_f(
        monitor,
        ViewportF {
            ox: (source.x - monitor.x) as f64,
            oy: (source.y - monitor.y) as f64,
            scale,
        },
        cursor,
    )
}

/// 지금 시스템 커서 그림·핫스팟·크기(포인트). Apple이 `currentSystemCursor`를 nil로 바꾸면 None.
struct Shape {
    image: Retained<objc2_core_graphics::CGImage>,
    hot: (f64, f64),
    size: (f64, f64),
}

fn cursor_shape() -> Option<Shape> {
    #[allow(deprecated)]
    let c = NSCursor::currentSystemCursor()?;
    let image = c.image();
    let size = image.size();
    if size.width <= 0.0 || size.height <= 0.0 {
        return None;
    }
    let hot = c.hotSpot();
    let mut rect = NSRect::new(NSPoint::new(0.0, 0.0), size);
    // SAFETY: 제안 사각형은 이 호출 동안만 쓰인다.
    let cg = unsafe { image.CGImageForProposedRect_context_hints(&mut rect, None, None) }?;
    Some(Shape { image: cg, hot: (hot.x, hot.y), size: (size.width, size.height) })
}

fn system_set_cursor_hidden(hidden: bool) -> bool {
    // SAFETY: 숨김·보임은 CursorHideLease의 hidden 상태 변화와 1:1 짝을 맞춘다.
    let rc = unsafe {
        if hidden {
            CGDisplayHideCursor(CGMainDisplayID())
        } else {
            CGDisplayShowCursor(CGMainDisplayID())
        }
    };
    rc == 0
}

fn system_show_cursor() {
    // SAFETY: Drop 시 hidden == true인 1회 숨김을 반드시 되돌린다.
    unsafe {
        let _ = CGDisplayShowCursor(CGMainDisplayID());
    }
}

/// 진짜 커서 숨김/표시 카운트 짝을 보장하는 RAII 임대 가드(`NEW-12`).
struct CursorHideLease {
    hidden: bool,
    on_drop_show: fn(),
}

impl CursorHideLease {
    fn new() -> Self {
        Self { hidden: false, on_drop_show: system_show_cursor }
    }

    #[cfg(test)]
    fn with_drop_hook(on_drop_show: fn()) -> Self {
        Self { hidden: false, on_drop_show }
    }

    fn is_hidden(&self) -> bool {
        self.hidden
    }

    fn sync_with<F: FnOnce(bool) -> bool>(&mut self, want_hidden: bool, apply: F) {
        if want_hidden != self.hidden && apply(want_hidden) {
            self.hidden = want_hidden;
        }
    }

    fn show_with<F: FnOnce(bool) -> bool>(&mut self, apply: F) {
        self.sync_with(false, apply);
    }
}

impl Drop for CursorHideLease {
    fn drop(&mut self) {
        if self.hidden {
            (self.on_drop_show)();
            self.hidden = false;
        }
    }
}

fn resolve_want_cursor_hidden(allowed: bool, locked: bool, follow: FollowMode, inside: bool, shape_ready: bool) -> bool {
    should_draw_magnified_cursor(locked, follow) && allowed && inside && shape_ready
}

/// 진짜 커서: 그 모니터 안이고 커서 모양 준비가 끝난 뒤에만 숨기고 확대 커서를 그린다(`DZ-08`/`NEW-12`).
struct CursorState {
    allowed: bool,
    lease: CursorHideLease,
    ticks: u32,
    shape: Option<Shape>,
}

impl CursorState {
    fn sync(&mut self, placed: &Placed, monitor: PhysRect, vp: ViewportF, locked: bool, follow: FollowMode) {
        if !should_draw_magnified_cursor(locked, follow) {
            self.restore();
            return;
        }
        if !self.allowed {
            return;
        }
        // DZ-08: cursor_shape() 확보를 숨김보다 먼저 수행해 None일 때 OS 커서까지 사라지지 않게 한다.
        if self.ticks % CURSOR_SHAPE_TICKS == 0 || self.shape.is_none() {
            self.shape = cursor_shape();
        }
        self.ticks = self.ticks.wrapping_add(1);
        // 틱 커서(정수 물리 px)를 쓰면 확대 커서가 배율만큼 계단처럼 튄다 → 실수 좌표를 읽는다
        let (x, y, c, inside) = {
            let (x, y) = crate::display::cursor_pt();
            // 실수 물리 px(그 화면 기준) — 정수로 자르지 않아 확대 커서가 화소 단위로 튀지 않는다
            let c = (placed.phys.x as f64 + (x - placed.pt.x) * placed.scale, placed.phys.y as f64 + (y - placed.pt.y) * placed.scale);
            let inside = x >= placed.pt.x && x < placed.pt.right() && y >= placed.pt.y && y < placed.pt.bottom();
            (x, y, c, inside)
        };
        let _ = (x, y);
        let want_hidden = resolve_want_cursor_hidden(self.allowed, locked, follow, inside, self.shape.is_some());
        self.lease.sync_with(want_hidden, system_set_cursor_hidden);
        let (qx, qy) = magnified_point_f(monitor, vp, c);
        PANEL.with_borrow(|p| {
            let Some(p) = p.as_ref() else { return };
            quiet(|| match (&self.shape, self.lease.is_hidden()) {
                (Some(shape), true) => {
                    let k = CURSOR_MAX_SCALE;
                    let (w, h) = (shape.size.0 * k, shape.size.1 * k);
                    // 확대 자리(물리 px) → 이 화면 포인트(왼쪽 위 원점) → 층(왼쪽 아래 원점)
                    let left = (qx - monitor.x as f64) / placed.scale - shape.hot.0 * k;
                    let top = (qy - monitor.y as f64) / placed.scale - shape.hot.1 * k;
                    if let Some(cr) = crate::coords::finite_rect(left, placed.pt.h - top - h, w, h) {
                        // SAFETY: CGImage는 CALayer 내용으로 받는 CF 형식이다(무료 다리).
                        unsafe { p.cursor.setContents(Some(&*(&*shape.image as *const objc2_core_graphics::CGImage as *const AnyObject))) };
                        p.cursor.setFrame(cg(cr));
                        p.cursor.setHidden(false);
                    } else {
                        p.cursor.setHidden(true);
                    }
                }
                _ => p.cursor.setHidden(true),
            });
        });
    }

    fn restore(&mut self) {
        self.lease.show_with(system_set_cursor_hidden);
        PANEL.with_borrow(|p| {
            if let Some(p) = p.as_ref() {
                quiet(|| p.cursor.setHidden(true));
            }
        });
    }
}

struct Live {
    stream: Hold<Retained<SCStream>>,
    output: Hold<Retained<ZoomOutput>>,
    monitor: PhysRect,
    placed: Placed,
    cursor: CursorState,
    paused: Arc<AtomicBool>,
    skip_next_frame: Arc<AtomicBool>,
    wheel: Option<crate::wheel::WheelTap>,
}

type InputFn = Arc<dyn Fn(ink_app::ZoomInput) + Send + Sync>;

/// `Magnifier`(맥). `on_input`(휠 칸·트랙패드·클릭·Esc)은 가로채기 스레드에서 불린다(잠금 없이 메인 대기열로만 넘길 것).
pub struct MacMagnifier {
    live: Option<Live>,
    gen: Arc<AtomicU64>,
    session: Arc<AtomicU64>,
    locked: Arc<AtomicBool>,
    crisp_text: bool,
    on_input: InputFn,
}

/// 가로챈 사건 → 서비스 입력.
pub fn to_input(ev: crate::wheel::TapEvent) -> ink_app::ZoomInput {
    match ev {
        crate::wheel::TapEvent::Notches { dy, session, cursor } => ink_app::ZoomInput::Wheel {
            dy,
            session: Some(session),
            cursor: Some(cursor),
        },
        crate::wheel::TapEvent::Scroll { notches, session, cursor } => ink_app::ZoomInput::Scroll {
            notches,
            session: Some(session),
            cursor: Some(cursor),
        },
        crate::wheel::TapEvent::Lock { session, cursor } => ink_app::ZoomInput::Lock {
            session: Some(session),
            cursor: Some(cursor),
        },
        crate::wheel::TapEvent::Unlock { session, cursor } => ink_app::ZoomInput::Unlock {
            session: Some(session),
            cursor: Some(cursor),
        },
        crate::wheel::TapEvent::Escape { session } => ink_app::ZoomInput::Exit { session: Some(session) },
        crate::wheel::TapEvent::TransitionTimedOut { session } => ink_app::ZoomInput::TransitionTimedOut { session: Some(session) },
    }
}

impl MacMagnifier {
    pub fn new(on_input: impl Fn(ink_app::ZoomInput) + Send + Sync + 'static) -> Self {
        MacMagnifier {
            live: None,
            gen: Arc::new(AtomicU64::new(0)),
            session: Arc::new(AtomicU64::new(0)),
            locked: Arc::new(AtomicBool::new(false)),
            crisp_text: true,
            on_input: Arc::new(on_input),
        }
    }

    fn open_stream(
        &self,
        monitor: PhysRect,
        display: u32,
        mine: u64,
        paused: Arc<AtomicBool>,
        skip_next_frame: Arc<AtomicBool>,
        first: mpsc::Sender<Hold<CFTypeRef>>,
    ) -> Result<(Retained<SCStream>, Retained<ZoomOutput>), String> {
        let display_id = display;
        let display = crate::capture::shareable_display(display_id)?;
        // P0-MAC-SELF: 자기 앱 제외 목록 확보 실패 시 빈 필터로 피드백 루프를 열지 않고 실패로 반환한다.
        let me = crate::capture::shareable_me()
            .or_else(crate::capture::shareable_me)
            .ok_or_else(|| "zoom: cannot exclude self application from capture".to_string())?;
        let hz = crate::display::refresh_hz(display_id).clamp(60.0, 120.0).round() as i32;
        let output = ZoomOutput::new(Sink {
            excludes_self: true,
            gen: self.gen.clone(),
            mine,
            paused,
            skip_next_frame,
            first: Mutex::new(Some(first)),
            latest: Arc::new(Mutex::new(None)),
            dispatch_pending: Arc::new(AtomicBool::new(false)),
        });
        // SAFETY: 필터·설정·스트림은 만든 뒤 SCK에 넘긴다. 표본 큐는 직렬.
        let stream = unsafe {
            let apps: Retained<NSArray<SCRunningApplication>> = NSArray::from_retained_slice(std::slice::from_ref(&me));
            let filter = SCContentFilter::initWithDisplay_excludingApplications_exceptingWindows(SCContentFilter::alloc(), &display, &apps, &NSArray::new());
            let config = SCStreamConfiguration::new();
            config.setCaptureResolution(objc2_screen_capture_kit::SCCaptureResolutionType::Best);
            config.setWidth(monitor.w.max(2) as usize);
            config.setHeight(monitor.h.max(2) as usize);
            config.setMinimumFrameInterval(CMTime::new(1, hz));
            // 커서는 우리가 그린다(숨긴 커서는 SCK가 찍지 않는다)
            config.setShowsCursor(false);
            config.setPixelFormat(u32::from_be_bytes(*b"BGRA"));
            config.setColorSpaceName(objc2_core_graphics::kCGColorSpaceSRGB);
            config.setQueueDepth(5);
            let stream = SCStream::initWithFilter_configuration_delegate(SCStream::alloc(), &filter, &config, None);
            let queue = dispatch2::DispatchQueue::new("kr.shookshok.zoom", None);
            stream
                .addStreamOutput_type_sampleHandlerQueue_error(ProtocolObject::from_ref(&*output), SCStreamOutputType::Screen, Some(&queue))
                .map_err(|e| format!("stream output: {}", e.code()))?;
            stream
        };
        // SAFETY: 살아 있는 스트림.
        wait_done(|b| unsafe { stream.startCaptureWithCompletionHandler(Some(b)) }, START_WAIT).map_err(|e| format!("zoom stream did not start: {e}"))?;
        Ok((stream, output))
    }
}

impl ink_app::Magnifier for MacMagnifier {
    fn set_share_compat(&mut self, compat: bool) {
        SHARE_COMPAT.store(compat, Ordering::Release);
        if MainThreadMarker::new().is_none() {
            return;
        }
        crate::guard::objc_guard("magnifier::set_share_compat", || {
            PANEL.with_borrow(|p| {
                if let Some(p) = p.as_ref() {
                    p.apply_sharing();
                }
            });
        });
    }

    fn start(&mut self, monitor: PhysRect, source: PhysRect, scale: f64) -> Result<(), String> {
        let frame = MagnifierFrame {
            session: 0,
            monitor_id: 0,
            source,
            viewport: ViewportF {
                ox: (source.x - monitor.x) as f64,
                oy: (source.y - monitor.y) as f64,
                scale,
            },
            locked: false,
            follow: FollowMode::Pointer,
            crisp_text: self.crisp_text,
        };
        ink_app::Magnifier::start_frame(self, monitor, frame)
    }

    fn start_frame(&mut self, monitor: PhysRect, frame_req: MagnifierFrame) -> Result<(), String> {
        let mtm = MainThreadMarker::new().ok_or("magnifier must start on the main thread")?;
        ink_app::Magnifier::stop(self);
        if !crate::permissions::screen() {
            return Err(ink_app::NO_SCREEN_PERMISSION.into());
        }
        self.session.store(frame_req.session, Ordering::SeqCst);
        self.locked.store(frame_req.locked, Ordering::SeqCst);
        self.crisp_text = frame_req.crisp_text;
        let t = Instant::now();
        let space = crate::space();
        let placed = *space.screen_of(monitor).ok_or("monitor not in space")?;
        let frame = screen_frame(mtm, &placed).ok_or("no screen frame")?;
        let mine = self.gen.fetch_add(1, Ordering::SeqCst) + 1;
        let paused = Arc::new(AtomicBool::new(false));
        let skip_next_frame = Arc::new(AtomicBool::new(false));
        let (tx, rx) = mpsc::channel();
        let (stream, output) = self.open_stream(monitor, placed.display, mine, paused.clone(), skip_next_frame.clone(), tx)?;
        let Ok(first) = rx.recv_timeout(FIRST_FRAME_WAIT) else {
            self.gen.fetch_add(1, Ordering::SeqCst);
            // SAFETY: 살아 있는 스트림을 멈춘다(실패 길).
            unsafe { stream.stopCaptureWithCompletionHandler(None) };
            return Err("zoom first frame timed out".into());
        };
        let streamed = t.elapsed();
        let hz = crate::display::refresh_hz(placed.display);
        let mut metal_info: Option<(u32, u32)> = None;
        if crate::guard::objc_guard("magnifier::show_panel", || {
            PANEL.with_borrow_mut(|p| {
                let p = p.get_or_insert_with(|| make_panel(mtm));
                p.window.setFrame_display(frame, false);
                p.configure_layers(&placed, monitor, frame_req.viewport, frame_req.crisp_text);
                metal_info = p.metal.as_ref().map(|m| m.drawable_size());
                p.set_frame_sync(first.0);
                p.apply_sharing();
                CATransaction::flush();
                p.window.orderFrontRegardless();
            });
        })
        .is_none()
        {
            self.gen.fetch_add(1, Ordering::SeqCst);
            unsafe { stream.stopCaptureWithCompletionHandler(None) };
            return Err("zoom panel objc exception".into());
        }
        let mut cursor = CursorState { allowed: allow_background_cursor(), lease: CursorHideLease::new(), ticks: 0, shape: None };
        cursor.sync(&placed, monitor, frame_req.viewport, frame_req.locked, frame_req.follow);
        let cb = self.on_input.clone();
        let active_session = self.session.clone();
        let wheel = crate::wheel::start(monitor, self.session.clone(), move |ev| {
            if let crate::wheel::TapEvent::Escape { session } = ev {
                if active_session.load(Ordering::SeqCst) != session {
                    return;
                }
            }
            cb(to_input(ev));
        });
        let (dw, dh) = metal_info.unwrap_or((monitor.w.max(1) as u32, monitor.h.max(1) as u32));
        log::info!(
            "mac zoom metal: active={} scale={:.2} drawable={}x{} hz={:.0} excludes_self={}",
            metal_info.is_some(),
            placed.scale,
            dw,
            dh,
            hz,
            true
        );
        log::info!(
            "zoom started: first frame {:.0} ms, shown {:.0} ms (cursor hide {}, wheel tap {})",
            streamed.as_secs_f64() * 1000.0,
            t.elapsed().as_secs_f64() * 1000.0,
            if cursor.allowed { "on" } else { "off" },
            if wheel.is_some() { "on" } else { "off" }
        );
        self.live = Some(Live { stream: Hold(stream), output: Hold(output), monitor, placed, cursor, paused, skip_next_frame, wheel });
        Ok(())
    }

    fn update(&mut self, source: PhysRect, scale: f64) -> Result<(), String> {
        let Some(live) = self.live.as_ref() else { return Err("zoom not running".into()) };
        let frame = MagnifierFrame {
            session: self.session.load(Ordering::SeqCst),
            monitor_id: 0,
            source,
            viewport: ViewportF {
                ox: (source.x - live.monitor.x) as f64,
                oy: (source.y - live.monitor.y) as f64,
                scale,
            },
            locked: self.locked.load(Ordering::SeqCst),
            follow: FollowMode::Pointer,
            crisp_text: self.crisp_text,
        };
        ink_app::Magnifier::update_frame(self, frame)
    }

    fn update_frame(&mut self, frame: MagnifierFrame) -> Result<(), String> {
        let Some(live) = self.live.as_mut() else { return Err("zoom not running".into()) };
        self.session.store(frame.session, Ordering::SeqCst);
        self.locked.store(frame.locked, Ordering::SeqCst);
        self.crisp_text = frame.crisp_text;
        let r = contents_rect_f(live.monitor, frame.viewport);
        PANEL.with_borrow_mut(|p| {
            if let Some(p) = p.as_mut() {
                p.last_vp = Some((frame.viewport, live.monitor));
                p.crisp_text = frame.crisp_text;
                if p.metal.is_some() {
                    p.rerender_current();
                } else {
                    quiet(|| p.image.setContentsRect(cg(r)));
                }
            }
        });
        live.cursor.sync(&live.placed, live.monitor, frame.viewport, frame.locked, frame.follow);
        Ok(())
    }

    fn original_frame(&self) -> Option<Frame> {
        let live = self.live.as_ref()?;
        if !live.output.0.ivars().excludes_self {
            log::debug!("mac zoom original_frame miss: reason=excludes_self_false");
            return None;
        }
        let refreshed = crate::refresh_space();
        let cur = refreshed.screen_of(live.monitor);
        if !cur.is_some_and(|c| placed_same_display(c, &live.placed)) {
            log::debug!("mac zoom original_frame miss: reason=screen_mismatch");
            return None;
        }
        PANEL.with_borrow(|p| p.as_ref()?.original_frame(&live.placed))
    }

    fn pause(&mut self) -> Result<ink_app::PauseOutcome, String> {
        let Some(live) = self.live.as_mut() else {
            return Err("zoom not running".into());
        };
        live.paused.store(true, Ordering::SeqCst);
        live.output.0.ivars().clear_latest();
        live.cursor.restore();
        if let Some(w) = &live.wheel {
            w.set_transitioning();
        }
        Ok(ink_app::PauseOutcome::FrozenBackdrop)
    }

    fn hide_paused(&mut self) {
        PANEL.with_borrow(|p| {
            if let Some(p) = p.as_ref() {
                p.window.orderOut(None);
            }
        });
    }

    fn mark_draw_visible(&mut self) {
        if let Some(w) = self.live.as_ref().and_then(|l| l.wheel.as_ref()) {
            w.mark_draw_visible();
        }
    }

    fn cancel_transition(&mut self) {
        if let Some(w) = self.live.as_ref().and_then(|l| l.wheel.as_ref()) {
            w.cancel_transition();
        }
    }

    fn refresh_display_profile(&mut self) {
        if MainThreadMarker::new().is_none() {
            return;
        }
        crate::guard::objc_guard("magnifier::refresh_display_profile", || {
            PANEL.with_borrow(|p| {
                if let Some(p) = p.as_ref() {
                    quiet(|| p.apply_colorspace());
                }
            });
        });
    }

    fn resume_frame(&mut self, frame: MagnifierFrame, _overlay_hint: Option<isize>) -> Result<(), String> {
        let Some(live) = self.live.as_mut() else {
            return Err("zoom not running".into());
        };
        self.session.store(frame.session, Ordering::SeqCst);
        self.locked.store(frame.locked, Ordering::SeqCst);
        self.crisp_text = frame.crisp_text;
        let r = contents_rect_f(live.monitor, frame.viewport);
        let guarded = crate::guard::objc_guard("magnifier::resume_frame", || {
            PANEL.with_borrow_mut(|p| {
                if let Some(p) = p.as_mut() {
                    p.apply_colorspace();
                    p.last_vp = Some((frame.viewport, live.monitor));
                    p.crisp_text = frame.crisp_text;
                    p.metal_dirty = true;
                    if p.metal.is_some() {
                        p.rerender_current_sync();
                    } else {
                        quiet(|| p.image.setContentsRect(cg(r)));
                    }
                    p.apply_sharing();
                    CATransaction::flush();
                    p.window.orderFrontRegardless();
                }
            });
        });
        if guarded.is_none() {
            return Err("zoom resume panel objc exception".into());
        }
        if let Some(w) = &live.wheel {
            w.arm_return_from_draw();
        }
        Ok(())
    }

    fn finish_resume(&mut self, frame: MagnifierFrame) -> Result<(), String> {
        let Some(live) = self.live.as_mut() else {
            return Err("zoom not running".into());
        };
        live.output.0.ivars().clear_latest();
        if !live.output.0.ivars().excludes_self {
            live.skip_next_frame.store(true, Ordering::SeqCst);
        } else {
            live.skip_next_frame.store(false, Ordering::SeqCst);
        }
        live.paused.store(false, Ordering::SeqCst);
        live.cursor.sync(&live.placed, live.monitor, frame.viewport, frame.locked, frame.follow);
        Ok(())
    }

    fn supports_click_draw(&self) -> bool {
        self.live.as_ref().map_or(true, |l| l.wheel.as_ref().is_some_and(|w| w.is_enabled()))
    }

    fn stop(&mut self) {
        self.session.store(0, Ordering::SeqCst);
        let Some(mut live) = self.live.take() else { return };
        self.gen.fetch_add(1, Ordering::SeqCst);
        live.cursor.restore();
        PANEL.with_borrow_mut(|p| {
            if let Some(p) = p.as_mut() {
                p.window.orderOut(None);
                p.set_frame(None);
            }
        });
        // SAFETY: 살아 있는 스트림을 멈춘다(완료를 기다리지 않는다 — 세대가 바뀌어 늦은 프레임은 버려진다).
        unsafe { live.stream.0.stopCaptureWithCompletionHandler(None) };
        // 휠 탭은 live와 함께 놓인다(Drop = 실행 고리 멈춤)
    }

    fn wait_hidden(&mut self) {
        // 패널을 내린 것을 창 서버로 보내고 화면 갱신 한 번(60 Hz ≈ 17 ms)의 두 배를 기다린다
        CATransaction::flush();
        std::thread::sleep(Duration::from_millis(34));
    }
}

impl Drop for MacMagnifier {
    fn drop(&mut self) {
        ink_app::Magnifier::stop(self);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 판서_원본은_행_여백을_빼고_색을_보존하며_알파를_불투명하게_한다() {
        let rows = [1, 2, 3, 0, 4, 5, 6, 7, 99, 99, 8, 9, 10, 11, 12, 13, 14, 15];
        assert_eq!(copy_rows(&rows, 2, 2, 10).unwrap(), [1, 2, 3, 255, 4, 5, 6, 255, 8, 9, 10, 255, 12, 13, 14, 255]);
        assert!(copy_rows(&rows[..17], 2, 2, 10).is_none());
        assert!(copy_rows(&rows, 2, 2, 7).is_none());
    }

    #[test]
    fn 원본_사각형은_아래에서_잰_정규화_사각형() {
        let mon = PhysRect::new(0, 0, 3840, 2160);
        // 2배: 가운데 1920×1080
        assert_eq!(contents_rect(mon, PhysRect::new(960, 540, 1920, 1080), 2.0), RectF::new(0.25, 0.25, 0.5, 0.5));
        // 왼쪽 위 1/4 = 층 좌표로는 위쪽(y 0.5부터)
        assert_eq!(contents_rect(mon, PhysRect::new(0, 0, 1920, 1080), 2.0), RectF::new(0.0, 0.5, 0.5, 0.5));
        // 오른쪽 모니터(3840,0 1920×1080)의 오른쪽 아래 1/4
        let right = PhysRect::new(3840, 0, 1920, 1080);
        assert_eq!(contents_rect(right, PhysRect::new(3840 + 960, 540, 960, 540), 2.0), RectF::new(0.5, 0.0, 0.5, 0.5));
        // 나누어떨어지지 않는 배율: 크기는 올린 원본이 아니라 1/배율(가로·세로 같은 배율)
        let r = contents_rect(mon, PhysRect::new(0, 0, 1763, 992), 2.18);
        assert!((r.w - 1.0 / 2.18).abs() < 1e-12 && (r.h - 1.0 / 2.18).abs() < 1e-12, "{r:?}");
        // 1×: 그림 전체
        assert_eq!(contents_rect(mon, mon, 1.0), RectF::new(0.0, 0.0, 1.0, 1.0));
    }

    #[test]
    fn 확대_커서_자리는_커서_화소_가운데를_맞춘다() {
        let mon = PhysRect::new(0, 0, 3840, 2160);
        // 1×: 제자리
        assert_eq!(magnified_point(mon, mon, 1.0, (100.0, 200.0)), (100.0, 200.0));
        // 2×, 원본 왼쪽 위(960, 540): (1000, 600) 화소 → (40.5×2 − 0.5, 60.5×2 − 0.5)
        assert_eq!(magnified_point(mon, PhysRect::new(960, 540, 1920, 1080), 2.0, (1000.0, 600.0)), (80.5, 120.5));
        // 오른쪽 모니터도 그 모니터 기준
        let right = PhysRect::new(3840, 0, 1920, 1080);
        assert_eq!(magnified_point(right, PhysRect::new(3840, 0, 960, 540), 2.0, (3840.0, 0.0)), (3840.5, 0.5));
    }

    #[test]
    fn 커서_레이어는_1배_고정이며_비고정_smooth_instant에서만_그린다() {
        assert_eq!(CURSOR_MAX_SCALE, 1.0);
        assert!(!should_draw_magnified_cursor(false, FollowMode::Pointer));
        assert!(!should_draw_magnified_cursor(true, FollowMode::Pointer));
        assert!(should_draw_magnified_cursor(false, FollowMode::Smooth));
        assert!(!should_draw_magnified_cursor(true, FollowMode::Smooth));
        assert!(should_draw_magnified_cursor(false, FollowMode::Instant));
        assert!(!should_draw_magnified_cursor(true, FollowMode::Instant));
    }

    #[test]
    fn placed_동치_비교는_work_변동을_무시한다() {
        let a = Placed {
            display: 1,
            id: 0,
            pt: RectF::new(0.0, 0.0, 1440.0, 900.0),
            phys: PhysRect::new(0, 0, 2880, 1800),
            work: PhysRect::new(0, 50, 2880, 1750),
            scale: 2.0,
            primary: true,
        };
        let b = Placed {
            work: PhysRect::new(0, 50, 2880, 1650),
            ..a
        };
        let c = Placed {
            phys: PhysRect::new(0, 0, 1920, 1080),
            ..a
        };
        assert!(placed_same_display(&a, &b));
        assert!(!placed_same_display(&a, &c));
    }

    #[test]
    fn cursor_hide_lease는_drop시_짝을_맞춰_복구하고_shape_없으면_숨기지_않는다() {
        use std::sync::atomic::{AtomicUsize, Ordering};
        static DROP_RESTORE_COUNT: AtomicUsize = AtomicUsize::new(0);
        fn count_restore() {
            DROP_RESTORE_COUNT.fetch_add(1, Ordering::SeqCst);
        }

        DROP_RESTORE_COUNT.store(0, Ordering::SeqCst);
        // 1) shape가 없으면(inside 여도) 시스템 커서를 숨기지 않는다(DZ-08).
        assert!(!resolve_want_cursor_hidden(true, false, FollowMode::Smooth, true, false));
        assert!(resolve_want_cursor_hidden(true, false, FollowMode::Smooth, true, true));

        // 2) 숨김 상태로 Drop되면 정확히 1회 복구 콜백 호출(NEW-12).
        {
            let mut lease = CursorHideLease::with_drop_hook(count_restore);
            lease.sync_with(true, |_| true);
            assert!(lease.is_hidden());
        }
        assert_eq!(DROP_RESTORE_COUNT.load(Ordering::SeqCst), 1);

        // 3) 이미 show로 풀렸으면 Drop 시 중복 복구하지 않는다.
        {
            let mut lease = CursorHideLease::with_drop_hook(count_restore);
            lease.sync_with(true, |_| true);
            lease.show_with(|h| {
                assert!(!h);
                true
            });
            assert!(!lease.is_hidden());
        }
        assert_eq!(DROP_RESTORE_COUNT.load(Ordering::SeqCst), 1);

        // 4) hide 시스템 호출이 실패하면 hidden 상태를 올리지 않으므로 Drop 복구도 없다.
        {
            let mut lease = CursorHideLease::with_drop_hook(count_restore);
            lease.sync_with(true, |_| false);
            assert!(!lease.is_hidden());
        }
        assert_eq!(DROP_RESTORE_COUNT.load(Ordering::SeqCst), 1);
    }
}
