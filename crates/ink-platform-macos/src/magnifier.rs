//! 실시간 확대 돋보기(M13, R-ZOOM-1·2·4 — 맥). Windows `magnifier.rs`(Magnification API)와 같은 포트(`Magnifier`).
//!
//! - 그 모니터를 덮는 활성화하지 않는 패널 하나(클릭 통과·창 공유 끔·모든 Space, 정지 패널과 같은 층) + CALayer.
//! - `SCStream`(그 디스플레이, **우리 앱 창은 모두 뺌** = R-ZOOM-4, 원래 해상도, 60 fps)의 프레임 IOSurface를
//!   층 내용으로 바로 붙이고, 원본 사각형은 `contentsRect`(정규화)로 고른다 — 확대는 창 서버(GPU)가 한다. 복사 없음.
//! - 포인터 비례 추적에서는 시스템 1× 커서가 곧 확대 핫스팟 자리이므로 스트림은 커서 없이 캡처하고 네이티브 커서를 그대로 둔다.
//! - 패널·층은 메인 스레드 전용(thread_local). 서비스는 메인 스레드에서 부른다.

use crate::coords::{Placed, RectF};
use crate::window::{overlay_level, screen_frame, SpacePolicy};
use block2::RcBlock;
use ink_app::{Frame, MagnifierFrame};
use ink_domain::geometry::PhysRect;
use ink_domain::zoom::ViewportF;
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, NSObject, ProtocolObject};
use objc2::{define_class, msg_send, AnyThread, DefinedClass, MainThreadMarker, MainThreadOnly};
use objc2_app_kit::{
    NSBackingStoreType, NSColor, NSPanel, NSView, NSWindowAnimationBehavior,
    NSWindowCollectionBehavior, NSWindowSharingType, NSWindowStyleMask,
};
use objc2_core_foundation::{CGPoint, CGRect, CGSize};
use objc2_core_media::{CMSampleBuffer, CMTime};
use objc2_foundation::{NSArray, NSError, NSObjectProtocol, NSPoint, NSRect, NSSize};
use objc2_quartz_core::{CALayer, CATransaction};
use objc2_screen_capture_kit::{
    SCContentFilter, SCRunningApplication, SCStream, SCStreamConfiguration, SCStreamDelegate,
    SCStreamOutput, SCStreamOutputType,
};
use std::cell::{Cell, RefCell};
use std::ffi::c_void;
use std::ptr::NonNull;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{mpsc, Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

/// 정지 패널과 같은 층(웹뷰 오버레이·HUD·섬 아래).
fn mag_level() -> isize {
    overlay_level() - 1
}
/// 첫 그림을 기다리는 시간.
const FIRST_FRAME_WAIT: Duration = Duration::from_millis(800);
const START_WAIT: Duration = Duration::from_secs(3);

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
    fn CFRetain(cf: CFTypeRef) -> CFTypeRef;
    fn CFRelease(cf: CFTypeRef);
}

/// 연속 원점(`ViewportF`) -> 층 `contentsRect`(정규화, 원점 왼쪽 아래).
/// 정수 반올림 없이 실수 원점을 그대로 넘겨 톱니 떨림 0을 유지한다.
pub fn contents_rect_f(monitor: PhysRect, vp: ViewportF) -> RectF {
    let (mw, mh) = (monitor.w.max(1) as f64, monitor.h.max(1) as f64);
    let k = if vp.scale.is_finite() && vp.scale >= 1.0 {
        1.0 / vp.scale
    } else {
        1.0
    };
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
    CGRect {
        origin: CGPoint { x: r.x, y: r.y },
        size: CGSize {
            width: r.w,
            height: r.h,
        },
    }
}

/// 스레드 사이로 넘기는 껍데기(SCK 객체). 넘긴 뒤에는 받는 쪽만 쓴다.
struct Hold<T>(T);
// SAFETY: 위 규칙.
unsafe impl<T> Send for Hold<T> {}

/// 소유권이 있는 `CVPixelBuffer` 래퍼 — 소비되지 않고 드롭될 때도 자동으로 `CFRelease`한다.
struct RetainedPb {
    raw: NonNull<c_void>,
    release: unsafe fn(CFTypeRef),
}

// SAFETY: retain된 `CVPixelBufferRef`를 단일 소유권으로 전달하며, 해제 함수도 스레드 안전하다.
unsafe impl Send for RetainedPb {}

unsafe fn cf_release(ptr: CFTypeRef) {
    // SAFETY: `RetainedPb`가 소유권을 쥔 CFTypeRef 해제.
    unsafe { CFRelease(ptr) };
}

impl RetainedPb {
    /// 이미 `CFRetain`된 포인터를 감싼다.
    unsafe fn from_retained(raw: CFTypeRef) -> Option<Self> {
        NonNull::new(raw as *mut c_void).map(|raw| Self {
            raw,
            release: cf_release,
        })
    }

    #[cfg(test)]
    fn from_raw_with_releaser(raw: CFTypeRef, release: unsafe fn(CFTypeRef)) -> Option<Self> {
        NonNull::new(raw as *mut c_void).map(|raw| Self { raw, release })
    }

    fn as_ptr(&self) -> CFTypeRef {
        self.raw.as_ptr().cast()
    }

    #[cfg(test)]
    fn into_raw(self) -> CFTypeRef {
        let ptr = self.as_ptr();
        std::mem::forget(self);
        ptr
    }
}

impl Drop for RetainedPb {
    fn drop(&mut self) {
        // SAFETY: 생성 시 소유권을 넘겨받은 retain 1회를 해제한다.
        unsafe { (self.release)(self.raw.as_ptr().cast()) };
    }
}

struct Panel {
    window: Retained<NSPanel>,
    root: Retained<CALayer>,
    image: Retained<CALayer>,
    metal: Option<crate::metal_magnifier::MetalRenderer>,
    /// 지금 층에 붙은 프레임(CVPixelBuffer, retain)과 마지막 뷰포트·그리기 상태를 묶어 관리한다.
    presenter: FramePresenter,
    capturable: Cell<bool>,
}

#[derive(Clone, Copy)]
struct PresentTarget {
    vp: ViewportF,
    monitor: PhysRect,
    crisp_text: bool,
}

#[derive(Default)]
struct FramePresenter {
    /// 지금 층에 붙은 프레임(CVPixelBuffer, retain) — 붙어 있는 동안 SCK 풀이 다시 쓰지 않게 쥔다
    current: Option<RetainedPb>,
    /// Metal 재렌더용 마지막 뷰포트·모니터 좌표
    last_vp: Option<(ViewportF, PhysRect)>,
    crisp_text: bool,
    dirty: bool,
    last_rendered: Option<(usize, f64, f64, f64, bool)>,
}

impl FramePresenter {
    fn current_ptr(&self) -> Option<CFTypeRef> {
        self.current.as_ref().map(RetainedPb::as_ptr)
    }

    fn set_viewport(&mut self, target: PresentTarget) {
        self.last_vp = Some((target.vp, target.monitor));
        self.crisp_text = target.crisp_text;
    }

    /// 새 프레임을 슬롯에 올리고 이전 버퍼를 반환해 호출자가 새 프레임 그리기 뒤에 놓을 수 있게 한다.
    #[must_use]
    fn stage_frame(&mut self, pb: RetainedPb) -> Option<RetainedPb> {
        self.dirty = true;
        self.current.replace(pb)
    }

    fn present_with(
        &mut self,
        sync_first: bool,
        layer_hidden: bool,
        render: impl FnOnce(CFTypeRef, PresentTarget, bool) -> bool,
    ) -> bool {
        let (Some(pb), Some((vp, monitor))) = (self.current_ptr(), self.last_vp) else {
            return false;
        };
        let key = (pb as usize, vp.ox, vp.oy, vp.scale, self.crisp_text);
        if !sync_first && !self.dirty && self.last_rendered == Some(key) && !layer_hidden {
            return false;
        }
        let use_sync = sync_first || layer_hidden;
        let target = PresentTarget {
            vp,
            monitor,
            crisp_text: self.crisp_text,
        };
        let rendered = render(pb, target, use_sync);
        if rendered {
            self.dirty = false;
            self.last_rendered = Some(key);
        } else {
            self.dirty = true;
            if use_sync {
                self.last_rendered = Some(key);
            }
        }
        true
    }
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
    /// 층의 확대 사각형을 합성하기 전의 BGRA 버퍼를 판서에 넘긴다.
    fn original_frame(&self, screen: &Placed) -> Option<Frame> {
        let Some(pb) = self.presenter.current_ptr() else {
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
                copy_rows(
                    std::slice::from_raw_parts(base, size),
                    w,
                    h,
                    CVPixelBufferGetBytesPerRow(pb),
                )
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
                    &bgra, w as u32, h as u32, target_w, target_h,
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
                log::info!(
                    "mac zoom original_frame normalized: {}x{} -> {}x{}",
                    w,
                    h,
                    target_w,
                    target_h
                );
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
        apply_iosurface_fallback_layers(self.metal.as_ref(), &self.image, pb, vp);
    }

    fn metal_hidden(&self) -> bool {
        self.metal.as_ref().is_some_and(|m| m.layer().isHidden())
    }

    fn configure_layers(
        &mut self,
        placed: &Placed,
        monitor: PhysRect,
        vp: ViewportF,
        crisp_text: bool,
    ) {
        self.presenter.set_viewport(PresentTarget {
            vp,
            monitor,
            crisp_text,
        });
        self.presenter.dirty = true;
        self.presenter.last_rendered = None;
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
            if let Some(m) = self.metal.as_mut() {
                m.configure(
                    placed.pt.w,
                    placed.pt.h,
                    placed.scale,
                    monitor.w.max(1) as u32,
                    monitor.h.max(1) as u32,
                );
                self.image.setHidden(true);
                m.layer().setHidden(false);
            } else {
                self.image.setHidden(false);
            }
        });
    }

    fn rerender_current_sync(&mut self) {
        let layer_hidden = self.metal_hidden();
        let metal = self.metal.as_ref();
        let image = &self.image;
        self.presenter
            .present_with(true, layer_hidden, |pb, target, use_sync| {
                render_with_backend(metal, image, pb, target, use_sync)
            });
    }

    fn present_tick(&mut self, sink: &Sink, now_ns: u64, target: PresentTarget) {
        let layer_hidden = self.metal_hidden();
        let metal = self.metal.as_ref();
        let image = &self.image;
        sink.pull_and_present_tick(
            now_ns,
            &mut self.presenter,
            target,
            layer_hidden,
            |pb, t, use_sync| render_with_backend(metal, image, pb, t, use_sync),
        );
    }

    fn present_fallback(&mut self, fallback: FallbackDraw) {
        let layer_hidden = self.metal_hidden();
        let metal = self.metal.as_ref();
        let image = &self.image;
        fallback.run_with(&mut self.presenter, layer_hidden, |pb, target, use_sync| {
            render_with_backend(metal, image, pb, target, use_sync)
        });
    }

    /// 첫 프레임·재개 직전 동기 프레젠트(실패 시 IOSurface CALayer 동일 트랜잭션 폴백)로 0-Flash를 보장한다(`CORE-03`).
    fn set_frame_sync(&mut self, pb: RetainedPb) {
        self.set_frame_inner(Some(pb), true);
    }

    /// 프레임 하나를 붙이고 지난 것을 놓는다(None = 비우기). 암묵 애니메이션 없이.
    fn set_frame(&mut self, pb: Option<RetainedPb>) {
        self.set_frame_inner(pb, false);
    }

    fn set_frame_inner(&mut self, pb: Option<RetainedPb>, sync_first: bool) {
        let pb_ptr = pb.as_ref().map(RetainedPb::as_ptr);
        if pb_ptr.is_none() {
            self.presenter.last_vp = None;
            self.presenter.dirty = false;
            self.presenter.last_rendered = None;
        }
        let handled_by_metal = match (pb_ptr, self.metal.as_ref(), self.presenter.last_vp) {
            (Some(p), Some(m), Some((vp, mon))) => {
                let use_sync = sync_first || m.layer().isHidden();
                // SAFETY: 호출자가 방금 retain해 넘긴 유효한 `CVPixelBufferRef`.
                let rendered = unsafe {
                    if use_sync {
                        m.render_pixel_buffer_sync(p, vp, mon, self.presenter.crisp_text)
                    } else {
                        m.render_pixel_buffer(p, vp, mon, self.presenter.crisp_text)
                    }
                };
                if rendered {
                    quiet(|| {
                        self.image.setHidden(true);
                        m.layer().setHidden(false);
                    });
                    self.presenter.dirty = false;
                    self.presenter.last_rendered = Some((
                        p as usize,
                        vp.ox,
                        vp.oy,
                        vp.scale,
                        self.presenter.crisp_text,
                    ));
                    true
                } else {
                    // 다음 서비스 틱에서 직전 최신 프레임 재제출을 보장한다(프레임 누락 방지).
                    self.presenter.dirty = true;
                    // 첫 프레임·폴백 직후에는 IOSurface 동시 트랜잭션으로 검정 0-Flash를 지킨다.
                    !use_sync
                }
            }
            _ => self.metal.is_some() && pb_ptr.is_none(),
        };
        if !handled_by_metal {
            self.apply_iosurface_fallback(pb_ptr, self.presenter.last_vp);
        }
        self.presenter.current = pb;
    }
}

fn apply_iosurface_fallback_layers(
    metal: Option<&crate::metal_magnifier::MetalRenderer>,
    image: &CALayer,
    pb: Option<CFTypeRef>,
    vp: Option<(ViewportF, PhysRect)>,
) {
    quiet(|| {
        if let Some((vp, mon)) = vp {
            let r = contents_rect_f(mon, vp);
            if r.x.is_finite() && r.y.is_finite() && r.w.is_finite() && r.h.is_finite() {
                image.setContentsRect(cg(r));
            }
        }
        // SAFETY: IOSurfaceRef는 IOSurface 객체와 무료 다리 — 층이 contents로 따로 쥔다(retain).
        unsafe {
            let surface = pb
                .map(|p| CVPixelBufferGetIOSurface(p))
                .filter(|s| !s.is_null());
            image.setContents(surface.map(|s| &*(s as *const AnyObject)));
        }
        if let Some(m) = metal {
            m.layer().setHidden(true);
        }
        image.setHidden(false);
    });
}

fn render_with_backend(
    metal: Option<&crate::metal_magnifier::MetalRenderer>,
    image: &CALayer,
    pb: CFTypeRef,
    target: PresentTarget,
    use_sync: bool,
) -> bool {
    if let Some(m) = metal {
        // SAFETY: `FramePresenter::current`가 유효한 `CVPixelBufferRef`를 retain하여 보관 중이며,
        // 이전 버퍼는 새 프레임 그리기 이후에 해제된다.
        let rendered = unsafe {
            if use_sync {
                m.render_pixel_buffer_sync(pb, target.vp, target.monitor, target.crisp_text)
            } else {
                m.render_pixel_buffer(pb, target.vp, target.monitor, target.crisp_text)
            }
        };
        if rendered {
            quiet(|| {
                image.setHidden(true);
                m.layer().setHidden(false);
            });
            true
        } else {
            if use_sync {
                apply_iosurface_fallback_layers(
                    metal,
                    image,
                    Some(pb),
                    Some((target.vp, target.monitor)),
                );
            }
            false
        }
    } else {
        apply_iosurface_fallback_layers(metal, image, Some(pb), Some((target.vp, target.monitor)));
        true
    }
}

/// 행 끝 여백을 건너뛰고 알파를 불투명으로 맞춘다. 줄 순서와 원본 색은 유지한다.
fn copy_rows(src: &[u8], w: usize, h: usize, stride: usize) -> Option<Vec<u8>> {
    let bytes = w.checked_mul(4)?;
    if bytes == 0
        || h == 0
        || stride < bytes
        || src.len() < stride.checked_mul(h - 1)?.checked_add(bytes)?
    {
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
    let window = NSPanel::initWithContentRect_styleMask_backing_defer(
        NSPanel::alloc(mtm),
        rect,
        style,
        NSBackingStoreType::Buffered,
        false,
    );
    // SAFETY: 우리가 Retained로 쥐고 있으니 닫아도 놓이지 않게.
    unsafe { window.setReleasedWhenClosed(false) };
    window.setOpaque(true);
    window.setBackgroundColor(Some(&NSColor::blackColor()));
    window.setHasShadow(false);
    window.setIgnoresMouseEvents(true);
    window.setHidesOnDeactivate(false);
    window.setLevel(mag_level());
    window.setCollectionBehavior(NSWindowCollectionBehavior(
        SpacePolicy::AllSpaces.behavior_bits(),
    ));
    // 확인용(SCREEN_INK_ZOOM_SHARE=1) 또는 `zoom.shareCompat == true`일 때 ReadOnly로 원격 화면 공유 허용
    let capturable = target_panel_capturable();
    window.setSharingType(if capturable {
        NSWindowSharingType::ReadOnly
    } else {
        NSWindowSharingType::None
    });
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
    root.addSublayer(&image);
    if let Some(m) = &metal {
        root.addSublayer(m.layer());
    }
    let view = NSView::initWithFrame(NSView::alloc(mtm), rect);
    view.setLayer(Some(&root));
    view.setWantsLayer(true);
    window.setContentView(Some(&view));
    crate::cover::register(objc2::rc::Retained::as_ptr(&window) as *mut std::ffi::c_void, "magnifier");
    Panel {
        window,
        root,
        image,
        metal,
        presenter: FramePresenter::default(),
        capturable: Cell::new(capturable),
    }
}

impl Panel {
    fn ns_window(&self) -> *mut std::ffi::c_void {
        objc2::rc::Retained::as_ptr(&self.window) as *mut std::ffi::c_void
    }

    /// 화면에 올린다: 의도를 먼저 적고(덮개 감시가 내리지 않게), 모든 Space 소속이 빠졌으면 다시 끼운다.
    fn show(&self) {
        crate::cover::set_intent(self.ns_window(), true);
        self.window.orderFrontRegardless();
        let _ = crate::space_join::repair_after_front(self.ns_window());
    }

    /// 화면에서 내린다(그림은 두므로 그대로 다시 올릴 수 있다). 이 뒤에 떠 있으면 덮개 감시가 내린다.
    fn hide(&self) {
        crate::cover::set_intent(self.ns_window(), false);
        self.window.orderOut(None);
    }

    fn apply_sharing(&self) {
        let next = target_panel_capturable();
        if self.capturable.get() != next {
            self.window.setSharingType(if next {
                NSWindowSharingType::ReadOnly
            } else {
                NSWindowSharingType::None
            });
            self.capturable.set(next);
        }
    }
}

fn monotonic_ns() -> u64 {
    static START: OnceLock<Instant> = OnceLock::new();
    let d = START.get_or_init(Instant::now).elapsed();
    u64::try_from(d.as_nanos()).unwrap_or(u64::MAX)
}

fn should_dispatch_fallback(now_ns: u64, last_tick_ns: u64, frame_period_ns: u64) -> bool {
    frame_period_ns > 0 && now_ns.saturating_sub(last_tick_ns) > frame_period_ns.saturating_mul(2)
}

/// SCK 표본 큐에서 프레임을 받는다. 첫 프레임은 `start`가 기다리는 채널로, 그다음은 단일 슬롯 최신 교체만 수행하고
/// 틱이 2프레임 넘게 늦을 때만 메인 대기열로 폴백 그리기를 붙인다. 세대가 바뀌면 버린다.
struct Sink {
    excludes_self: bool,
    gen: Arc<AtomicU64>,
    mine: u64,
    paused: Arc<AtomicBool>,
    skip_next_frame: Arc<AtomicBool>,
    first: Mutex<Option<mpsc::Sender<Result<RetainedPb, String>>>>,
    latest: Arc<Mutex<Option<RetainedPb>>>,
    dispatch_pending: Arc<AtomicBool>,
    last_tick_ns: Arc<AtomicU64>,
    frame_period_ns: u64,
    health: Arc<StreamHealth>,
}

struct FallbackDraw {
    gen: Arc<AtomicU64>,
    mine: u64,
    paused: Arc<AtomicBool>,
    latest: Arc<Mutex<Option<RetainedPb>>>,
    dispatch_pending: Arc<AtomicBool>,
}

impl FallbackDraw {
    fn run_with(
        self,
        presenter: &mut FramePresenter,
        layer_hidden: bool,
        render: impl FnOnce(CFTypeRef, PresentTarget, bool) -> bool,
    ) -> bool {
        self.dispatch_pending.store(false, Ordering::SeqCst);
        let Some(pb) = self.latest.lock().unwrap_or_else(|e| e.into_inner()).take() else {
            return false;
        };
        // 일시정지 중이거나 세대가 바뀌었으면 늦게 닿은 프레임을 버린다.
        if self.gen.load(Ordering::SeqCst) != self.mine || self.paused.load(Ordering::SeqCst) {
            return false;
        }
        let old = presenter.stage_frame(pb);
        let drew = presenter.present_with(false, layer_hidden, render);
        drop(old);
        drew
    }

    fn run_on_panel(self) {
        let mut pending = Some(self);
        let handled = PANEL.with_borrow_mut(|p| {
            if let Some(p) = p.as_mut() {
                if let Some(fb) = pending.take() {
                    p.present_fallback(fb);
                }
                true
            } else {
                false
            }
        });
        if !handled {
            if let Some(fb) = pending {
                fb.dispatch_pending.store(false, Ordering::SeqCst);
                let _ = fb.latest.lock().unwrap_or_else(|e| e.into_inner()).take();
            }
        }
    }
}

impl Sink {
    fn clear_latest(&self) {
        let _ = self.latest.lock().unwrap_or_else(|e| e.into_inner()).take();
    }

    fn take_latest(&self) -> Option<RetainedPb> {
        self.latest.lock().unwrap_or_else(|e| e.into_inner()).take()
    }

    fn on_stream_stopped(&self, code: Option<isize>) {
        if let Some(msg) = self.health.record_stopped(&self.gen, self.mine, code) {
            if let Some(tx) = self.first.lock().unwrap_or_else(|e| e.into_inner()).take() {
                let _ = tx.send(Err(msg));
            }
        }
    }

    fn ingest_frame(&self, pb: RetainedPb, now_ns: u64) -> Option<FallbackDraw> {
        if let Some(tx) = self.first.lock().unwrap_or_else(|e| e.into_inner()).take() {
            let _ = tx.send(Ok(pb));
            return None;
        }
        // 단일 슬롯 최신 교체: 틱이 가져가기 전 지난 프레임은 drop으로 자동 해제된다.
        let _ = self
            .latest
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .replace(pb);
        let last_tick = self.last_tick_ns.load(Ordering::Acquire);
        if !should_dispatch_fallback(now_ns, last_tick, self.frame_period_ns) {
            return None;
        }
        if self.dispatch_pending.swap(true, Ordering::SeqCst) {
            return None;
        }
        Some(FallbackDraw {
            gen: self.gen.clone(),
            mine: self.mine,
            paused: self.paused.clone(),
            latest: self.latest.clone(),
            dispatch_pending: self.dispatch_pending.clone(),
        })
    }

    fn pull_and_present_tick(
        &self,
        now_ns: u64,
        presenter: &mut FramePresenter,
        target: PresentTarget,
        layer_hidden: bool,
        render: impl FnOnce(CFTypeRef, PresentTarget, bool) -> bool,
    ) -> bool {
        self.last_tick_ns.store(now_ns, Ordering::Release);
        let old = self.take_latest().and_then(|pb| presenter.stage_frame(pb));
        presenter.set_viewport(target);
        let drew = presenter.present_with(false, layer_hidden, render);
        drop(old);
        drew
    }

    fn on_frame(&self, buf: &CMSampleBuffer) {
        if self.gen.load(Ordering::SeqCst) != self.mine || self.paused.load(Ordering::SeqCst) {
            return;
        }
        // SAFETY: SCK가 준 살아 있는 표본. 완전한 프레임만(화면이 그대로면 SCK가 이미지 없는 표본을 준다).
        // 빈/불완전 샘플은 스킵 플래그를 소모하지 않도록 먼저 검증한다.
        let Some(pb) = (unsafe {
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
            RetainedPb::from_retained(CFRetain(pb))
        }) else {
            return;
        };
        if let Some(fallback) = self.ingest_frame(pb, monotonic_ns()) {
            dispatch2::DispatchQueue::main().exec_async(move || fallback.run_on_panel());
        }
    }
}

impl Drop for Sink {
    fn drop(&mut self) {
        self.clear_latest();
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
        fn stream_did_output(
            &self,
            _stream: &SCStream,
            buf: &CMSampleBuffer,
            kind: SCStreamOutputType,
        ) {
            if kind == SCStreamOutputType::Screen {
                self.ivars().on_frame(buf);
            }
        }
    }

    unsafe impl SCStreamDelegate for ZoomOutput {
        #[unsafe(method(stream:didStopWithError:))]
        fn stream_did_stop(&self, _stream: &SCStream, error: &NSError) {
            self.ivars().on_stream_stopped(Some(error.code()));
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

fn wait_done(
    f: impl FnOnce(&block2::DynBlock<dyn Fn(*mut NSError)>),
    wait: Duration,
) -> Result<(), String> {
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

struct Live {
    stream: Hold<Retained<SCStream>>,
    output: Hold<Retained<ZoomOutput>>,
    monitor: PhysRect,
    placed: Placed,
    paused: Arc<AtomicBool>,
    skip_next_frame: Arc<AtomicBool>,
    last_tick_ns: Arc<AtomicU64>,
    health: Arc<StreamHealth>,
    wheel: Option<crate::wheel::WheelTap>,
}

type InputFn = Arc<dyn Fn(ink_app::ZoomInput) + Send + Sync>;

fn stop_completion_holding<T: Send + 'static>(keep: T) -> RcBlock<dyn Fn(*mut NSError)> {
    let keep = Mutex::new(Some(keep));
    RcBlock::new(move |_err: *mut NSError| {
        let _ = keep.lock().unwrap_or_else(|e| e.into_inner()).take();
    })
}

fn detach_and_stop_stream(stream: &SCStream, output: Retained<ZoomOutput>) {
    // SAFETY: `output`을 스트림 출력에서 먼저 분리한 뒤 비동기 중지를 요청한다.
    // ScreenCaptureKit 헤더에는 표본·델리게이트 콜백 디스패치 중 `output`을 강하게 쥔다는 보장이 없으므로,
    // 중지 완료 블록이 `Retained<ZoomOutput>`을 붙잡아 중지 완료 콜백이 실행되거나 블록이 해제될 때까지 수명을 유지한다.
    // 호출 전에 `gen`을 증가시켰고 `ZoomOutput`의 ivar(`Sink`)는 스레드 안전한 필드만 가지므로
    // 완료 큐에서 해제해도 안전하다.
    unsafe {
        let _ = stream.removeStreamOutput_type_error(
            ProtocolObject::from_ref(&*output),
            SCStreamOutputType::Screen,
        );
        let done = stop_completion_holding(Hold(output));
        stream.stopCaptureWithCompletionHandler(Some(&done));
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct ZoomRates {
    stream_hz: i32,
    tick_hz: f64,
    frame_period_ns: u64,
}

impl ZoomRates {
    /// 디스플레이 모드 주사율(`CGDisplayMode`)과 화면 최대 주사율(`NSScreen`)로부터
    /// 스트림 캡처 주사율(60~120 Hz)과 틱·숨김 대기 주사율(30~240 Hz)을 계산한다.
    fn from_display_rates(mode_hz: Option<f64>, screen_max: Option<f64>) -> Self {
        let stream_hz = mode_hz
            .filter(|hz| hz.is_finite() && *hz > 1.0)
            .map_or(60, |hz| hz.clamp(60.0, 120.0).round() as i32);
        let tick_hz = crate::vsync::pick_refresh_hz(screen_max, mode_hz);
        let tick_hz = if tick_hz.is_finite() && tick_hz > 1.0 {
            tick_hz.clamp(30.0, 240.0)
        } else {
            60.0
        };
        let frame_period_ns = (1e9 / tick_hz).round() as u64;
        Self {
            stream_hz,
            tick_hz,
            frame_period_ns,
        }
    }

    fn for_display(display: u32) -> Self {
        Self::from_display_rates(
            crate::display::mode_refresh_hz(display),
            crate::display::screen_max_fps(display),
        )
    }
}

/// 패널 숨김 반영 대기 시간: 주사율에 비례해 최대 2프레임+2ms(최대 34 ms)만 기다린다.
fn wait_hidden_duration(hz: f64) -> Duration {
    let eff = if hz.is_finite() && hz > 1.0 {
        hz.clamp(30.0, 240.0)
    } else {
        60.0
    };
    let ms = ((2000.0 / eff).ceil() as u64).saturating_add(2).min(34);
    Duration::from_millis(ms)
}

/// 스트림 중지 오류 상태.
struct StreamHealth {
    lost: AtomicBool,
    reason: Mutex<Option<String>>,
}

impl StreamHealth {
    fn new() -> Self {
        Self {
            lost: AtomicBool::new(false),
            reason: Mutex::new(None),
        }
    }

    fn record_stopped(&self, gen: &AtomicU64, mine: u64, code: Option<isize>) -> Option<String> {
        if gen.load(Ordering::Acquire) != mine {
            return None;
        }
        let msg = match code {
            Some(c) => format!("zoom stream stopped (code {c})"),
            None => "zoom stream stopped".to_string(),
        };
        *self.reason.lock().unwrap_or_else(|e| e.into_inner()) = Some(msg.clone());
        self.lost.store(true, Ordering::Release);
        Some(msg)
    }

    fn check_ok(&self) -> Result<(), String> {
        if !self.lost.load(Ordering::Acquire) {
            return Ok(());
        }
        Err(self
            .reason
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
            .unwrap_or_else(|| "zoom stream stopped".to_string()))
    }
}

/// `Magnifier`(맥). `on_input`(휠 칸·트랙패드·클릭·Esc)은 가로채기 스레드에서 불린다(잠금 없이 메인 대기열로만 넘길 것).
pub struct MacMagnifier {
    live: Option<Live>,
    gen: Arc<AtomicU64>,
    session: Arc<AtomicU64>,
    locked: Arc<AtomicBool>,
    crisp_text: bool,
    panel_shown: bool,
    last_display_hz: f64,
    pending_hide_wait_hz: Option<f64>,
    on_input: InputFn,
}

/// 가로챈 사건 → 서비스 입력.
pub fn to_input(ev: crate::wheel::TapEvent) -> ink_app::ZoomInput {
    match ev {
        crate::wheel::TapEvent::Notches {
            dy,
            session,
            cursor,
        } => ink_app::ZoomInput::Wheel {
            dy,
            session: Some(session),
            cursor: Some(cursor),
        },
        crate::wheel::TapEvent::Scroll {
            notches,
            session,
            cursor,
        } => ink_app::ZoomInput::Scroll {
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
        crate::wheel::TapEvent::Escape { session } => ink_app::ZoomInput::Exit {
            session: Some(session),
        },
        crate::wheel::TapEvent::TransitionTimedOut { session } => {
            ink_app::ZoomInput::TransitionTimedOut {
                session: Some(session),
            }
        }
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
            panel_shown: false,
            last_display_hz: 60.0,
            pending_hide_wait_hz: None,
            on_input: Arc::new(on_input),
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn open_stream(
        &self,
        monitor: PhysRect,
        display: u32,
        rates: ZoomRates,
        mine: u64,
        paused: Arc<AtomicBool>,
        skip_next_frame: Arc<AtomicBool>,
        last_tick_ns: Arc<AtomicU64>,
        health: Arc<StreamHealth>,
        first: mpsc::Sender<Result<RetainedPb, String>>,
    ) -> Result<(Retained<SCStream>, Retained<ZoomOutput>), String> {
        let display_id = display;
        // 자기 앱 제외 목록 확보 실패 시 빈 필터로 피드백 루프를 열지 않고 즉시 실패로 반환한다.
        let (display, me) = crate::capture::shareable_display_and_me(display_id)?;
        let output = ZoomOutput::new(Sink {
            excludes_self: true,
            gen: self.gen.clone(),
            mine,
            paused,
            skip_next_frame,
            first: Mutex::new(Some(first)),
            latest: Arc::new(Mutex::new(None)),
            dispatch_pending: Arc::new(AtomicBool::new(false)),
            last_tick_ns,
            frame_period_ns: rates.frame_period_ns,
            health,
        });
        // SAFETY: 필터·설정·스트림은 만든 뒤 SCK에 넘긴다. 표본 큐는 직렬.
        // 성공 시 `Live`가 `output` 수명을 유지하고, 실패·중지 시 `gen`을 올린 뒤 `detach_and_stop_stream`으로 중지 완료까지 수명을 연장한다.
        let stream = unsafe {
            let apps: Retained<NSArray<SCRunningApplication>> =
                NSArray::from_retained_slice(std::slice::from_ref(&me));
            let filter = SCContentFilter::initWithDisplay_excludingApplications_exceptingWindows(
                SCContentFilter::alloc(),
                &display,
                &apps,
                &NSArray::new(),
            );
            let config = SCStreamConfiguration::new();
            config.setCaptureResolution(objc2_screen_capture_kit::SCCaptureResolutionType::Best);
            config.setWidth(monitor.w.max(2) as usize);
            config.setHeight(monitor.h.max(2) as usize);
            config.setMinimumFrameInterval(CMTime::new(1, rates.stream_hz));
            // 포인터 비례 추적에서는 시스템 1× 커서를 그대로 쓰므로 스트림은 커서 없이 캡처한다
            config.setShowsCursor(false);
            config.setPixelFormat(u32::from_be_bytes(*b"BGRA"));
            config.setColorSpaceName(objc2_core_graphics::kCGColorSpaceSRGB);
            config.setQueueDepth(5);
            let delegate = ProtocolObject::<dyn SCStreamDelegate>::from_ref(&*output);
            let stream = SCStream::initWithFilter_configuration_delegate(
                SCStream::alloc(),
                &filter,
                &config,
                Some(delegate),
            );
            let queue = dispatch2::DispatchQueue::new("kr.shookshok.zoom", None);
            stream
                .addStreamOutput_type_sampleHandlerQueue_error(
                    ProtocolObject::from_ref(&*output),
                    SCStreamOutputType::Screen,
                    Some(&queue),
                )
                .map_err(|e| format!("stream output: {}", e.code()))?;
            stream
        };
        // SAFETY: 직전에 초기화하고 출력 핸들러를 연결한 살아 있는 스트림.
        if let Err(e) = wait_done(
            |b| unsafe { stream.startCaptureWithCompletionHandler(Some(b)) },
            START_WAIT,
        ) {
            self.gen.fetch_add(1, Ordering::SeqCst);
            detach_and_stop_stream(&stream, output);
            return Err(format!("zoom stream did not start: {e}"));
        }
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
        let last_tick_ns = Arc::new(AtomicU64::new(monotonic_ns()));
        let health = Arc::new(StreamHealth::new());
        let rates = ZoomRates::for_display(placed.display);
        let (tx, rx) = mpsc::channel();
        let (stream, output) = self.open_stream(
            monitor,
            placed.display,
            rates,
            mine,
            paused.clone(),
            skip_next_frame.clone(),
            last_tick_ns.clone(),
            health.clone(),
            tx,
        )?;
        let first = match rx.recv_timeout(FIRST_FRAME_WAIT) {
            Ok(Ok(pb)) => pb,
            Ok(Err(msg)) => {
                self.gen.fetch_add(1, Ordering::SeqCst);
                detach_and_stop_stream(&stream, output);
                return Err(msg);
            }
            Err(_) => {
                self.gen.fetch_add(1, Ordering::SeqCst);
                detach_and_stop_stream(&stream, output);
                return Err("zoom first frame timed out".into());
            }
        };
        let streamed = t.elapsed();
        let mut metal_info: Option<(u32, u32)> = None;
        let mut first = Some(first);
        if crate::guard::objc_guard("magnifier::show_panel", || {
            PANEL.with_borrow_mut(|p| {
                let p = p.get_or_insert_with(|| make_panel(mtm));
                p.window.setFrame_display(frame, false);
                p.configure_layers(&placed, monitor, frame_req.viewport, frame_req.crisp_text);
                metal_info = p.metal.as_ref().map(|m| m.drawable_size());
                if let Some(pb) = first.take() {
                    p.set_frame_sync(pb);
                }
                p.apply_sharing();
                CATransaction::flush();
                p.show();
            });
        })
        .is_none()
        {
            self.gen.fetch_add(1, Ordering::SeqCst);
            detach_and_stop_stream(&stream, output);
            return Err("zoom panel objc exception".into());
        }
        last_tick_ns.store(monotonic_ns(), Ordering::Release);
        self.last_display_hz = rates.tick_hz;
        self.panel_shown = true;
        self.pending_hide_wait_hz = None;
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
            "mac zoom metal: active={} scale={:.2} drawable={}x{} stream_hz={} tick_hz={:.0} excludes_self={}",
            metal_info.is_some(),
            placed.scale,
            dw,
            dh,
            rates.stream_hz,
            rates.tick_hz,
            true
        );
        log::info!(
            "zoom started: first frame {:.0} ms, shown {:.0} ms (wheel tap {})",
            streamed.as_secs_f64() * 1000.0,
            t.elapsed().as_secs_f64() * 1000.0,
            if wheel.is_some() { "on" } else { "off" }
        );
        self.live = Some(Live {
            stream: Hold(stream),
            output: Hold(output),
            monitor,
            placed,
            paused,
            skip_next_frame,
            last_tick_ns,
            health,
            wheel,
        });
        Ok(())
    }

    fn update(&mut self, source: PhysRect, scale: f64) -> Result<(), String> {
        let Some(live) = self.live.as_ref() else {
            return Err("zoom not running".into());
        };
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
            crisp_text: self.crisp_text,
        };
        ink_app::Magnifier::update_frame(self, frame)
    }

    fn update_frame(&mut self, frame: MagnifierFrame) -> Result<(), String> {
        let Some(live) = self.live.as_mut() else {
            return Err("zoom not running".into());
        };
        live.health.check_ok()?;
        self.session.store(frame.session, Ordering::SeqCst);
        self.locked.store(frame.locked, Ordering::SeqCst);
        self.crisp_text = frame.crisp_text;
        let target = PresentTarget {
            vp: frame.viewport,
            monitor: live.monitor,
            crisp_text: frame.crisp_text,
        };
        let now_ns = monotonic_ns();
        let sink = live.output.0.ivars();
        let drawn = PANEL.with_borrow_mut(|p| {
            if let Some(p) = p.as_mut() {
                p.present_tick(sink, now_ns, target);
                true
            } else {
                false
            }
        });
        if !drawn {
            let _ = sink.take_latest();
            live.last_tick_ns.store(now_ns, Ordering::Release);
        }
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
        if let Some(w) = &live.wheel {
            w.set_transitioning();
        }
        Ok(ink_app::PauseOutcome::FrozenBackdrop)
    }

    fn hide_paused(&mut self) {
        PANEL.with_borrow(|p| {
            if let Some(p) = p.as_ref() {
                p.hide();
            }
        });
        if self.panel_shown {
            self.panel_shown = false;
            self.pending_hide_wait_hz = Some(self.last_display_hz);
        }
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

    fn resume_frame(
        &mut self,
        frame: MagnifierFrame,
        _overlay_hint: Option<isize>,
    ) -> Result<(), String> {
        let Some(live) = self.live.as_mut() else {
            return Err("zoom not running".into());
        };
        live.health.check_ok()?;
        self.session.store(frame.session, Ordering::SeqCst);
        self.locked.store(frame.locked, Ordering::SeqCst);
        self.crisp_text = frame.crisp_text;
        let r = contents_rect_f(live.monitor, frame.viewport);
        let guarded = crate::guard::objc_guard("magnifier::resume_frame", || {
            PANEL.with_borrow_mut(|p| {
                if let Some(p) = p.as_mut() {
                    p.apply_colorspace();
                    p.presenter.set_viewport(PresentTarget {
                        vp: frame.viewport,
                        monitor: live.monitor,
                        crisp_text: frame.crisp_text,
                    });
                    p.presenter.dirty = true;
                    if p.metal.is_some() {
                        p.rerender_current_sync();
                    } else {
                        quiet(|| p.image.setContentsRect(cg(r)));
                    }
                    p.apply_sharing();
                    CATransaction::flush();
                    p.show();
                }
            });
        });
        if guarded.is_none() {
            return Err("zoom resume panel objc exception".into());
        }
        live.last_tick_ns.store(monotonic_ns(), Ordering::Release);
        self.panel_shown = true;
        self.pending_hide_wait_hz = None;
        if let Some(w) = &live.wheel {
            w.arm_return_from_draw();
        }
        Ok(())
    }

    fn finish_resume(&mut self, _frame: MagnifierFrame) -> Result<(), String> {
        let Some(live) = self.live.as_mut() else {
            return Err("zoom not running".into());
        };
        live.health.check_ok()?;
        live.output.0.ivars().clear_latest();
        live.last_tick_ns.store(monotonic_ns(), Ordering::Release);
        if !live.output.0.ivars().excludes_self {
            live.skip_next_frame.store(true, Ordering::SeqCst);
        } else {
            live.skip_next_frame.store(false, Ordering::SeqCst);
        }
        live.paused.store(false, Ordering::SeqCst);
        Ok(())
    }

    fn supports_click_draw(&self) -> bool {
        self.live
            .as_ref()
            .is_none_or(|l| l.wheel.as_ref().is_some_and(|w| w.is_enabled()))
    }

    fn stop(&mut self) {
        self.session.store(0, Ordering::SeqCst);
        let Some(live) = self.live.take() else {
            // 돌고 있지 않아도 패널이 떠 있으면 내린다(끝낼 때 확대 그림이 화면에 남지 않게).
            PANEL.with_borrow(|p| {
                if let Some(p) = p.as_ref() {
                    p.hide();
                }
            });
            return;
        };
        self.gen.fetch_add(1, Ordering::SeqCst);
        PANEL.with_borrow_mut(|p| {
            if let Some(p) = p.as_mut() {
                p.hide();
                p.set_frame(None);
            }
        });
        if self.panel_shown {
            self.panel_shown = false;
            self.pending_hide_wait_hz = Some(self.last_display_hz);
        }
        detach_and_stop_stream(&live.stream.0, live.output.0);
        // 휠 탭은 live와 함께 놓인다(Drop = 실행 고리 멈춤)
    }

    fn wait_hidden(&mut self) -> Result<(), String> {
        if let Some(hz) = self.pending_hide_wait_hz.take() {
            CATransaction::flush();
            std::thread::sleep(wait_hidden_duration(hz));
        }
        Ok(())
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
        assert_eq!(
            copy_rows(&rows, 2, 2, 10).unwrap(),
            [1, 2, 3, 255, 4, 5, 6, 255, 8, 9, 10, 255, 12, 13, 14, 255]
        );
        assert!(copy_rows(&rows[..17], 2, 2, 10).is_none());
        assert!(copy_rows(&rows, 2, 2, 7).is_none());
    }

    #[test]
    fn 원본_사각형은_아래에서_잰_정규화_사각형() {
        let mon = PhysRect::new(0, 0, 3840, 2160);
        // 2배: 가운데 1920×1080
        assert_eq!(
            contents_rect(mon, PhysRect::new(960, 540, 1920, 1080), 2.0),
            RectF::new(0.25, 0.25, 0.5, 0.5)
        );
        // 왼쪽 위 1/4 = 층 좌표로는 위쪽(y 0.5부터)
        assert_eq!(
            contents_rect(mon, PhysRect::new(0, 0, 1920, 1080), 2.0),
            RectF::new(0.0, 0.5, 0.5, 0.5)
        );
        // 오른쪽 모니터(3840,0 1920×1080)의 오른쪽 아래 1/4
        let right = PhysRect::new(3840, 0, 1920, 1080);
        assert_eq!(
            contents_rect(right, PhysRect::new(3840 + 960, 540, 960, 540), 2.0),
            RectF::new(0.5, 0.0, 0.5, 0.5)
        );
        // 나누어떨어지지 않는 배율: 크기는 올린 원본이 아니라 1/배율(가로·세로 같은 배율)
        let r = contents_rect(mon, PhysRect::new(0, 0, 1763, 992), 2.18);
        assert!(
            (r.w - 1.0 / 2.18).abs() < 1e-12 && (r.h - 1.0 / 2.18).abs() < 1e-12,
            "{r:?}"
        );
        // 1×: 그림 전체
        assert_eq!(contents_rect(mon, mon, 1.0), RectF::new(0.0, 0.0, 1.0, 1.0));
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
    fn 채널에_남은_프레임_버퍼도_드롭시_해제된다() {
        use std::sync::atomic::AtomicUsize;

        static DROPS: AtomicUsize = AtomicUsize::new(0);
        unsafe fn fake_release(_ptr: CFTypeRef) {
            DROPS.fetch_add(1, Ordering::SeqCst);
        }

        DROPS.store(0, Ordering::SeqCst);
        let dummy = 1usize as CFTypeRef;
        let (tx, rx) = mpsc::channel::<RetainedPb>();
        let pb = RetainedPb::from_raw_with_releaser(dummy, fake_release).unwrap();
        tx.send(pb).unwrap();
        drop(tx);
        drop(rx);
        assert_eq!(
            DROPS.load(Ordering::SeqCst),
            1,
            "미수신 프레임 버퍼는 채널 드롭 시 1회 해제되어야 한다"
        );
    }

    #[test]
    fn 프레임_슬롯_교체와_소유권_이전시_중복_누수없이_해제된다() {
        use std::sync::atomic::AtomicUsize;

        static DROPS: AtomicUsize = AtomicUsize::new(0);
        unsafe fn fake_release(_ptr: CFTypeRef) {
            DROPS.fetch_add(1, Ordering::SeqCst);
        }

        DROPS.store(0, Ordering::SeqCst);
        let a = RetainedPb::from_raw_with_releaser(1usize as CFTypeRef, fake_release).unwrap();
        let b = RetainedPb::from_raw_with_releaser(2usize as CFTypeRef, fake_release).unwrap();
        let mut slot = Some(a);
        // 이전 버퍼는 교체 즉시 해제되어야 한다.
        let _ = slot.replace(b);
        assert_eq!(DROPS.load(Ordering::SeqCst), 1);

        // into_raw로 소유권을 넘기면 Drop에서 해제되지 않는다.
        let raw = slot.take().unwrap().into_raw();
        assert_eq!(raw, 2usize as CFTypeRef);
        assert_eq!(DROPS.load(Ordering::SeqCst), 1);
        // SAFETY: 테스트용 가짜 해제 함수.
        unsafe { fake_release(raw) };
        assert_eq!(DROPS.load(Ordering::SeqCst), 2);
    }

    fn make_test_sink(
        frame_period_ns: u64,
        last_tick_ns: u64,
    ) -> (Sink, mpsc::Receiver<Result<RetainedPb, String>>) {
        let (tx, rx) = mpsc::channel();
        let sink = Sink {
            excludes_self: true,
            gen: Arc::new(AtomicU64::new(1)),
            mine: 1,
            paused: Arc::new(AtomicBool::new(false)),
            skip_next_frame: Arc::new(AtomicBool::new(false)),
            first: Mutex::new(Some(tx)),
            latest: Arc::new(Mutex::new(None)),
            dispatch_pending: Arc::new(AtomicBool::new(false)),
            last_tick_ns: Arc::new(AtomicU64::new(last_tick_ns)),
            frame_period_ns,
            health: Arc::new(StreamHealth::new()),
        };
        (sink, rx)
    }

    fn test_target(ox: f64) -> PresentTarget {
        PresentTarget {
            vp: ViewportF {
                ox,
                oy: 20.0,
                scale: 2.0,
            },
            monitor: PhysRect::new(0, 0, 1920, 1080),
            crisp_text: true,
        }
    }

    #[test]
    fn 스트림_중지_완료_블록이_실행될_때까지_출력_객체_수명을_유지한다() {
        use std::sync::atomic::AtomicUsize;

        static DROPS: AtomicUsize = AtomicUsize::new(0);
        unsafe fn fake_release(_ptr: CFTypeRef) {
            DROPS.fetch_add(1, Ordering::SeqCst);
        }

        DROPS.store(0, Ordering::SeqCst);
        let (sink1, _rx1) = make_test_sink(16_666_667, 0);
        *sink1.latest.lock().unwrap() =
            RetainedPb::from_raw_with_releaser(101usize as CFTypeRef, fake_release);
        let output1 = ZoomOutput::new(sink1);
        let done1 = stop_completion_holding(Hold(output1));
        assert_eq!(
            DROPS.load(Ordering::SeqCst),
            0,
            "완료 콜백 전에는 출력 객체가 해제되면 안 된다"
        );
        done1.call((std::ptr::null_mut(),));
        assert_eq!(
            DROPS.load(Ordering::SeqCst),
            1,
            "완료 콜백이 실행되면 붙잡은 출력 객체를 해제해야 한다"
        );
        done1.call((std::ptr::null_mut(),));
        drop(done1);
        assert_eq!(
            DROPS.load(Ordering::SeqCst),
            1,
            "중복 호출이나 블록 해제 시 중복 해제되면 안 된다"
        );

        let (sink2, _rx2) = make_test_sink(16_666_667, 0);
        *sink2.latest.lock().unwrap() =
            RetainedPb::from_raw_with_releaser(102usize as CFTypeRef, fake_release);
        let output2 = ZoomOutput::new(sink2);
        let done2 = stop_completion_holding(Hold(output2));
        assert_eq!(DROPS.load(Ordering::SeqCst), 1);
        drop(done2);
        assert_eq!(
            DROPS.load(Ordering::SeqCst),
            2,
            "콜백이 불리지 않고 블록이 해제돼도 출력 객체는 누수 없이 해제되어야 한다"
        );
    }

    #[test]
    fn 내장_고주사율_화면에서도_스트림은_60hz이고_틱_주기와_숨김대기는_120hz를_쓴다() {
        // 내장 고주사율 화면: 모드 주사율은 비어 있고(None), 화면 최대 주사율만 120 Hz로 보고된다.
        let builtin = ZoomRates::from_display_rates(None, Some(120.0));
        assert_eq!(builtin.stream_hz, 60);
        assert_eq!(builtin.tick_hz, 120.0);
        assert_eq!(builtin.frame_period_ns, 8_333_333);
        assert!(wait_hidden_duration(builtin.tick_hz) <= Duration::from_millis(20));

        // 두 인자(mode_hz, screen_max)가 뒤바뀌면 아래 단언이 실패한다.
        let mixed = ZoomRates::from_display_rates(Some(60.0), Some(120.0));
        assert_eq!(mixed.stream_hz, 60);
        assert_eq!(mixed.tick_hz, 120.0);

        let mode_only_120 = ZoomRates::from_display_rates(Some(120.0), None);
        assert_eq!(mode_only_120.stream_hz, 120);
        assert_eq!(mode_only_120.tick_hz, 120.0);
        assert_eq!(mode_only_120.frame_period_ns, 8_333_333);

        let external_144 = ZoomRates::from_display_rates(Some(144.0), Some(144.0));
        assert_eq!(external_144.stream_hz, 120);
        assert_eq!(external_144.tick_hz, 144.0);

        let fallback = ZoomRates::from_display_rates(Some(f64::NAN), Some(f64::NAN));
        assert_eq!(fallback.stream_hz, 60);
        assert_eq!(fallback.tick_hz, 60.0);
        assert_eq!(fallback.frame_period_ns, 16_666_667);

        let unknown = ZoomRates::for_display(u32::MAX);
        assert_eq!(unknown.stream_hz, 60);
        assert_eq!(unknown.tick_hz, 60.0);
        assert_eq!(unknown.frame_period_ns, 16_666_667);
    }

    #[test]
    fn 패널_그리기는_틱당_최대_1회() {
        use std::sync::atomic::AtomicUsize;

        static DROPS: AtomicUsize = AtomicUsize::new(0);
        unsafe fn fake_release(_ptr: CFTypeRef) {
            DROPS.fetch_add(1, Ordering::SeqCst);
        }

        DROPS.store(0, Ordering::SeqCst);
        let frame_ns = 16_666_667u64;
        let (sink, rx) = make_test_sink(frame_ns, 0);
        let mut presenter = FramePresenter::default();
        let mut draws = 0u32;

        // 첫 프레임은 start 대기자에게 전달되고, 이후 프레임만 최신 슬롯에 쌓인다.
        let f0 = RetainedPb::from_raw_with_releaser(10usize as CFTypeRef, fake_release).unwrap();
        assert!(sink.ingest_frame(f0, 0).is_none());
        let first = rx.recv().unwrap().unwrap();
        let _ = presenter.stage_frame(first);

        // 한 틱 구간(8 ms~14 ms) 안에 스트림 프레임이 두 번 도착하고 틱이 도는 경우
        let f1 = RetainedPb::from_raw_with_releaser(11usize as CFTypeRef, fake_release).unwrap();
        if let Some(fb) = sink.ingest_frame(f1, 8_000_000) {
            fb.run_with(&mut presenter, false, |_, _, _| {
                draws += 1;
                true
            });
        }
        let f2 = RetainedPb::from_raw_with_releaser(12usize as CFTypeRef, fake_release).unwrap();
        if let Some(fb) = sink.ingest_frame(f2, 14_000_000) {
            fb.run_with(&mut presenter, false, |_, _, _| {
                draws += 1;
                true
            });
        }
        assert_eq!(
            DROPS.load(Ordering::SeqCst),
            1,
            "덮어써진 중간 프레임은 즉시 해제되어야 한다"
        );

        sink.pull_and_present_tick(
            16_000_000,
            &mut presenter,
            test_target(12.0),
            false,
            |pb, _, _| {
                assert_eq!(pb, 12usize as CFTypeRef);
                draws += 1;
                true
            },
        );
        assert!(
            draws <= 1,
            "한 틱 주기 안에서 패널 그리기는 최대 1회여야 한다 (실제: {draws}회)"
        );
        assert_eq!(draws, 1);

        // 다음 틱에서 새 프레임도 없고 뷰포트 변화도 없으면 0회
        let drew_again = sink.pull_and_present_tick(
            32_000_000,
            &mut presenter,
            test_target(12.0),
            false,
            |_, _, _| {
                draws += 1;
                true
            },
        );
        assert!(!drew_again);
        assert_eq!(draws, 1);
    }

    #[test]
    fn 틱이_2프레임_넘게_늦으면_폴백_그리기를_예약한다() {
        unsafe fn noop_release(_ptr: CFTypeRef) {}

        let frame_ns = 8_333_333u64; // 120 Hz
        let (sink, rx) = make_test_sink(frame_ns, 100_000_000);
        let mut presenter = FramePresenter::default();

        let f0 = RetainedPb::from_raw_with_releaser(20usize as CFTypeRef, noop_release).unwrap();
        assert!(sink.ingest_frame(f0, 100_000_000).is_none());
        let _ = presenter.stage_frame(rx.recv().unwrap().unwrap());
        presenter.set_viewport(test_target(10.0));

        let f1 = RetainedPb::from_raw_with_releaser(21usize as CFTypeRef, noop_release).unwrap();
        assert!(
            sink.ingest_frame(f1, 108_000_000).is_none(),
            "정상 틱 간격 안에서는 폴백 디스패치를 예약하지 않아야 한다"
        );
        let f2 = RetainedPb::from_raw_with_releaser(22usize as CFTypeRef, noop_release).unwrap();
        assert!(
            sink.ingest_frame(f2, 116_000_000).is_none(),
            "2프레임 경계 안에서는 폴백 디스패치를 예약하지 않아야 한다"
        );
        let f3 = RetainedPb::from_raw_with_releaser(23usize as CFTypeRef, noop_release).unwrap();
        let fallback = sink
            .ingest_frame(f3, 120_000_000)
            .expect("2프레임을 넘게 틱이 늦으면 폴백 디스패치를 예약해야 한다");

        // 이미 폴백이 예약된 동안 도착한 새 프레임은 중복 예약을 추가하지 않고 슬롯만 교체한다.
        let f4 = RetainedPb::from_raw_with_releaser(24usize as CFTypeRef, noop_release).unwrap();
        assert!(sink.ingest_frame(f4, 122_000_000).is_none());

        let mut draws = 0u32;
        assert!(fallback.run_with(&mut presenter, false, |pb, _, _| {
            assert_eq!(pb, 24usize as CFTypeRef);
            draws += 1;
            true
        }));
        assert_eq!(draws, 1);

        // 폴백이 예약되었더라도 틱이 먼저 프레임을 소비했다면 폴백은 아무것도 그리지 않는다.
        let f5 = RetainedPb::from_raw_with_releaser(25usize as CFTypeRef, noop_release).unwrap();
        let late_fallback = sink.ingest_frame(f5, 140_000_000).unwrap();
        sink.pull_and_present_tick(
            141_000_000,
            &mut presenter,
            test_target(14.0),
            false,
            |pb, _, _| {
                assert_eq!(pb, 25usize as CFTypeRef);
                draws += 1;
                true
            },
        );
        assert!(!late_fallback.run_with(&mut presenter, false, |_, _, _| {
            draws += 1;
            true
        }));
        assert_eq!(draws, 2);
    }

    #[test]
    fn 새_프레임_그리기_전에는_이전_픽셀_버퍼를_놓지_않는다() {
        use std::sync::atomic::AtomicUsize;

        static DROPS: AtomicUsize = AtomicUsize::new(0);
        unsafe fn fake_release(_ptr: CFTypeRef) {
            DROPS.fetch_add(1, Ordering::SeqCst);
        }

        DROPS.store(0, Ordering::SeqCst);
        let (sink, rx) = make_test_sink(16_666_667, 0);
        let mut presenter = FramePresenter::default();

        let f0 = RetainedPb::from_raw_with_releaser(30usize as CFTypeRef, fake_release).unwrap();
        assert!(sink.ingest_frame(f0, 0).is_none());
        let _ = presenter.stage_frame(rx.recv().unwrap().unwrap());
        presenter.set_viewport(test_target(0.0));

        // 틱 경로: render 호출 중에는 이전 버퍼가 살아 있어야 하고, 반환 뒤 해제된다.
        let f1 = RetainedPb::from_raw_with_releaser(31usize as CFTypeRef, fake_release).unwrap();
        assert!(sink.ingest_frame(f1, 10_000_000).is_none());
        sink.pull_and_present_tick(
            16_000_000,
            &mut presenter,
            test_target(4.0),
            false,
            |pb, _, _| {
                assert_eq!(pb, 31usize as CFTypeRef);
                assert_eq!(
                    DROPS.load(Ordering::SeqCst),
                    0,
                    "새 프레임 그리기 중에는 이전 버퍼를 해제하면 안 된다"
                );
                true
            },
        );
        assert_eq!(DROPS.load(Ordering::SeqCst), 1);

        // 폴백 경로에서도 동일하게 그리기 뒤 해제된다.
        let f2 = RetainedPb::from_raw_with_releaser(32usize as CFTypeRef, fake_release).unwrap();
        let fallback = sink.ingest_frame(f2, 60_000_000).unwrap();
        assert!(fallback.run_with(&mut presenter, false, |pb, _, _| {
            assert_eq!(pb, 32usize as CFTypeRef);
            assert_eq!(
                DROPS.load(Ordering::SeqCst),
                1,
                "폴백 그리기 중에는 직전 버퍼를 해제하면 안 된다"
            );
            true
        }));
        assert_eq!(DROPS.load(Ordering::SeqCst), 2);
    }

    #[test]
    fn 숨긴_패널이_없으면_wait_hidden은_기다리지_않는다() {
        use ink_app::Magnifier;

        let mut mag = MacMagnifier::new(|_| {});
        let t0 = Instant::now();
        mag.wait_hidden().unwrap();
        let elapsed = t0.elapsed();
        assert!(
            elapsed < Duration::from_millis(15),
            "표시한 패널이 없으면 wait_hidden은 대기하지 않아야 한다 (실제: {elapsed:?})"
        );
    }

    #[test]
    fn wait_hidden_대기시간은_120hz에서_20ms_이하이다() {
        assert!(
            wait_hidden_duration(120.0) <= Duration::from_millis(20),
            "120 Hz wait_hidden은 20 ms 이하여야 한다 (실제: {:?})",
            wait_hidden_duration(120.0)
        );
        assert!(wait_hidden_duration(144.0) <= Duration::from_millis(20));
        assert_eq!(wait_hidden_duration(60.0), Duration::from_millis(34));
        assert_eq!(wait_hidden_duration(30.0), Duration::from_millis(34));
        assert_eq!(wait_hidden_duration(0.0), Duration::from_millis(34));
        assert_eq!(wait_hidden_duration(f64::NAN), Duration::from_millis(34));
    }

    #[test]
    fn 패널을_숨긴_뒤_첫_wait_hidden만_대기하고_두번째는_즉시_반환한다() {
        use ink_app::Magnifier;

        let mut mag = MacMagnifier::new(|_| {});
        mag.panel_shown = true;
        mag.last_display_hz = 120.0;
        mag.pending_hide_wait_hz = Some(120.0);

        let t0 = Instant::now();
        mag.wait_hidden().unwrap();
        let first = t0.elapsed();
        assert!(
            first >= Duration::from_millis(15),
            "120 Hz 첫 wait_hidden은 15 ms 이상 대기해야 한다 (실제: {first:?})"
        );
        // 상한은 실제 시계로 재지 않는다(공유 CI 실행기는 sleep이 수십 ms 늦게 깬다) — 계산값은 위 시험이 고정한다.
        assert!(mag.pending_hide_wait_hz.is_none(), "첫 대기가 예약을 소비해야 한다");

        let t1 = Instant::now();
        mag.wait_hidden().unwrap();
        let second = t1.elapsed();
        assert!(
            second < wait_hidden_duration(120.0),
            "두 번째 wait_hidden은 대기하지 않아야 한다 (실제: {second:?})"
        );
    }

    #[test]
    fn 판서_일시정지중_스트림이_끊기면_재개_검사가_실패한다() {
        let (sink, _rx) = make_test_sink(16_666_667, 0);
        sink.paused.store(true, Ordering::SeqCst);
        assert!(sink.health.check_ok().is_ok());

        sink.on_stream_stopped(Some(-3802));
        let err = sink
            .health
            .check_ok()
            .expect_err("일시정지 중 스트림이 끊겼으면 재개 전 상태 검사에서 실패해야 한다");
        assert!(err.contains("-3802"), "오류 코드가 남아야 한다: {err}");
    }

    #[test]
    fn 스트림_중지_오류가_오면_update_frame이_오류를_돌려준다() {
        let gen = AtomicU64::new(3);
        let health = StreamHealth::new();
        // 구세대 스트림 중지는 무시되어야 한다.
        assert_eq!(health.record_stopped(&gen, 2, Some(-3801)), None);
        assert!(health.check_ok().is_ok());

        // 현재 세대 스트림이 오류로 멈추면 이후 검사에서 Err를 반환해야 한다.
        let msg = health.record_stopped(&gen, 3, Some(-3801));
        assert!(msg.is_some(), "현재 세대 스트림 오류는 기록되어야 한다");
        let err = health.check_ok().unwrap_err();
        assert!(
            err.contains("-3801"),
            "오류 코드가 메시지에 포함되어야 한다: {err}"
        );
    }
}
