//! macOS 실시간 확대(`Alt+2`) Metal 제로카피 렌더러 (`CAMetalLayer` + `CVMetalTextureCache` + Shader v3).
//!
//! - 외부 `objc2-metal` 크레이트를 추가하지 않고 Apple `Metal` + `CoreVideo` + `QuartzCore` 런타임으로 직접 구동한다.
//! - GPU 명령이 실행되는 동안 `CVMetalTexture`와 원본 `CVPixelBuffer`를 `CFRetain`하고,
//!   `MTLCommandBuffer.addCompletedHandler:`에서 `CFRelease`해 SCK 풀 재사용 경쟁 조건을 차단한다.
//! - 셰이더는 `ink_domain::zoom_filter::ZoomShaderUniforms`(80B)와 1:1 동일 규격이다.

use block2::RcBlock;
use ink_domain::geometry::PhysRect;
use ink_domain::zoom::ViewportF;
use ink_domain::zoom_filter::{compute_zoom_shader_uniforms, FilterMode, ZoomShaderUniforms};
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::{class, msg_send};
use objc2_core_foundation::{CGPoint, CGRect, CGSize};
use objc2_quartz_core::CALayer;
use std::ffi::c_void;
use std::ptr;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

type CFTypeRef = *const c_void;

const MTL_PIXEL_FORMAT_BGRA8_UNORM: usize = 80;
const MTL_LOAD_ACTION_DONT_CARE: usize = 0;
const MTL_STORE_ACTION_STORE: usize = 1;
const MTL_PRIMITIVE_TYPE_TRIANGLE: usize = 3;
const MAX_IN_FLIGHT: usize = 2;

#[repr(C)]
#[derive(Clone, Copy)]
struct MTLOrigin {
    x: usize,
    y: usize,
    z: usize,
}

unsafe impl objc2::Encode for MTLOrigin {
    const ENCODING: objc2::Encoding = objc2::Encoding::Struct("?", &[usize::ENCODING, usize::ENCODING, usize::ENCODING]);
}

#[repr(C)]
#[derive(Clone, Copy)]
struct MTLSize {
    width: usize,
    height: usize,
    depth: usize,
}

unsafe impl objc2::Encode for MTLSize {
    const ENCODING: objc2::Encoding = objc2::Encoding::Struct("?", &[usize::ENCODING, usize::ENCODING, usize::ENCODING]);
}

#[repr(C)]
#[derive(Clone, Copy)]
struct MTLRegion {
    origin: MTLOrigin,
    size: MTLSize,
}

unsafe impl objc2::Encode for MTLRegion {
    const ENCODING: objc2::Encoding = objc2::Encoding::Struct("?", &[MTLOrigin::ENCODING, MTLSize::ENCODING]);
}

#[link(name = "Metal", kind = "framework")]
extern "C" {
    fn MTLCreateSystemDefaultDevice() -> *mut AnyObject;
}

#[link(name = "CoreVideo", kind = "framework")]
extern "C" {
    fn CVPixelBufferGetWidth(pb: CFTypeRef) -> usize;
    fn CVPixelBufferGetHeight(pb: CFTypeRef) -> usize;
    fn CVMetalTextureCacheCreate(
        allocator: CFTypeRef,
        cache_attributes: CFTypeRef,
        metal_device: *mut AnyObject,
        texture_attributes: CFTypeRef,
        cache_out: *mut CFTypeRef,
    ) -> i32;
    fn CVMetalTextureCacheCreateTextureFromImage(
        allocator: CFTypeRef,
        texture_cache: CFTypeRef,
        source_image: CFTypeRef,
        texture_attributes: CFTypeRef,
        pixel_format: usize,
        width: usize,
        height: usize,
        plane_index: usize,
        texture_out: *mut CFTypeRef,
    ) -> i32;
    fn CVMetalTextureGetTexture(image: CFTypeRef) -> *mut AnyObject;
    fn CVMetalTextureCacheFlush(texture_cache: CFTypeRef, options: u64);
}

#[link(name = "CoreFoundation", kind = "framework")]
extern "C" {
    fn CFRetain(cf: CFTypeRef) -> CFTypeRef;
    fn CFRelease(cf: CFTypeRef);
}

#[link(name = "CoreGraphics", kind = "framework")]
extern "C" {
    static kCGColorSpaceSRGB: *const objc2_core_foundation::CFString;
}

const MSL_SHADER: &str = r#"
#include <metal_stdlib>
using namespace metal;

struct Params {
    float2 origin;
    float2 step;
    float2 tex_size;
    float2 out_size;
    float2 valid_max;
    int2 passthrough_k;
    uint flags;
    float cas_strength;
    float _pad0;
    float _pad1;
    packed_float3 placeholder_rgb;
    float _pad2;
};

vertex float4 vs_main(uint vid [[vertex_id]]) {
    float2 p = float2(float((vid << 1u) & 2u), float(vid & 2u));
    return float4(p.x * 2.0 - 1.0, 1.0 - p.y * 2.0, 0.0, 1.0);
}

inline float3 load_px(texture2d<float, access::read> tex, int2 p, int2 max_p, uint flags) {
    int2 cp = clamp(p, int2(0), max_p);
    float3 c = tex.read(uint2(cp)).rgb;
    return (flags & 2u) != 0u ? c.bgr : c;
}

inline float luma709(float3 c) {
    return dot(c, float3(0.2126f, 0.7152f, 0.0722f));
}

inline float smoothstep01(float x) {
    float t = clamp(x, 0.0f, 1.0f);
    return t * t * (3.0f - 2.0f * t);
}

inline float4 cr_weights(float f) {
    float f2 = f * f;
    float f3 = f2 * f;
    return float4(
        -0.5f * f + f2 - 0.5f * f3,
        1.0f - 2.5f * f2 + 1.5f * f3,
        0.5f * f + 2.0f * f2 - 1.5f * f3,
        -0.5f * f2 + 0.5f * f3
    );
}

inline float3 sample_tex_bilinear(texture2d<float, access::read> tex, int2 base_i, float qx, float qy, int2 max_p, uint flags) {
    float sx = clamp(qx, 0.0f, 2.9999f);
    float sy = clamp(qy, 0.0f, 2.9999f);
    int ix0 = int(floor(sx));
    int iy0 = int(floor(sy));
    float fxp = sx - float(ix0);
    float fyp = sy - float(iy0);
    int2 p00 = base_i + int2(ix0 - 1, iy0 - 1);
    float3 c00 = load_px(tex, p00, max_p, flags);
    float3 c10 = load_px(tex, p00 + int2(1, 0), max_p, flags);
    float3 c01 = load_px(tex, p00 + int2(0, 1), max_p, flags);
    float3 c11 = load_px(tex, p00 + int2(1, 1), max_p, flags);
    return mix(mix(c00, c10, fxp), mix(c01, c11, fxp), fyp);
}

inline float3 upscale_v3(texture2d<float, access::read> tex, int2 base_i, float2 f, float2 d, int2 max_p, uint flags, float cas_strength) {
    float3 p5  = load_px(tex, base_i,               max_p, flags);
    float3 p6  = load_px(tex, base_i + int2(1, 0),  max_p, flags);
    float3 p9  = load_px(tex, base_i + int2(0, 1),  max_p, flags);
    float3 p10 = load_px(tex, base_i + int2(1, 1),  max_p, flags);
    float3 lo = min(min(p5, p6), min(p9, p10));
    float3 hi = max(max(p5, p6), max(p9, p10));
    float3 span = hi - lo;
    if (max(span.r, max(span.g, span.b)) <= 1e-6f) {
        return p5;
    }

    float3 p0  = load_px(tex, base_i + int2(-1, -1), max_p, flags);
    float3 p1  = load_px(tex, base_i + int2( 0, -1), max_p, flags);
    float3 p2  = load_px(tex, base_i + int2( 1, -1), max_p, flags);
    float3 p3  = load_px(tex, base_i + int2( 2, -1), max_p, flags);
    float3 p4  = load_px(tex, base_i + int2(-1,  0), max_p, flags);
    float3 p7  = load_px(tex, base_i + int2( 2,  0), max_p, flags);
    float3 p8  = load_px(tex, base_i + int2(-1,  1), max_p, flags);
    float3 p11 = load_px(tex, base_i + int2( 2,  1), max_p, flags);
    float3 p12 = load_px(tex, base_i + int2(-1,  2), max_p, flags);
    float3 p13 = load_px(tex, base_i + int2( 0,  2), max_p, flags);
    float3 p14 = load_px(tex, base_i + int2( 1,  2), max_p, flags);
    float3 p15 = load_px(tex, base_i + int2( 2,  2), max_p, flags);

    float4 rx = cr_weights(f.x);
    float4 ry = cr_weights(f.y);
    float3 row0 = p0  * rx.x + p1  * rx.y + p2  * rx.z + p3  * rx.w;
    float3 row1 = p4  * rx.x + p5  * rx.y + p6  * rx.z + p7  * rx.w;
    float3 row2 = p8  * rx.x + p9  * rx.y + p10 * rx.z + p11 * rx.w;
    float3 row3 = p12 * rx.x + p13 * rx.y + p14 * rx.z + p15 * rx.w;
    float3 b_cubic = clamp(row0 * ry.x + row1 * ry.y + row2 * ry.z + row3 * ry.w, lo, hi);
    if ((flags & 16u) == 0u) {
        return b_cubic;
    }

    float y5  = luma709(p5);
    float y6  = luma709(p6);
    float y9  = luma709(p9);
    float y10 = luma709(p10);
    float y_lo = min(min(y5, y6), min(y9, y10));
    float y_hi = max(max(y5, y6), max(y9, y10));
    float contrast = y_hi - y_lo;
    float edge_w = smoothstep01((contrast - 0.08f) / 0.27f);
    float photo_w = smoothstep01((contrast - 0.05f) / 0.25f);

    // 전이 폭 = 출력 1px(선형): 획 잉크량 보존 → 확대·이동 중 글자 떨림 0 (ink_domain::zoom_filter 규격)
    float ux = clamp((f.x - 0.5f) / max(d.x, 1e-5f) + 0.5f, 0.0f, 1.0f);
    float uy = clamp((f.y - 0.5f) / max(d.y, 1e-5f) + 0.5f, 0.0f, 1.0f);
    float3 b_sharp = mix(mix(p5, p6, ux), mix(p9, p10, ux), uy);
    float3 b_axis = mix(b_cubic, b_sharp, photo_w);

    float3 base_rgb = clamp(b_axis, lo, hi);
    float y1 = 0.0f, y2 = 0.0f, y4 = 0.0f, y7 = 0.0f;
    float y8 = 0.0f, y11 = 0.0f, y13 = 0.0f, y14 = 0.0f;
    bool ring_ready = false;

    if (edge_w > 0.0f) {
        y1  = luma709(p1);
        y2  = luma709(p2);
        y4  = luma709(p4);
        y7  = luma709(p7);
        y8  = luma709(p8);
        y11 = luma709(p11);
        y13 = luma709(p13);
        y14 = luma709(p14);
        ring_ready = true;

        float gx11 = 0.5f * (y6 - y4);
        float gy11 = 0.5f * (y9 - y1);
        float gx12 = 0.5f * (y7 - y5);
        float gy12 = 0.5f * (y10 - y2);
        float gx21 = 0.5f * (y10 - y8);
        float gy21 = 0.5f * (y13 - y5);
        float gx22 = 0.5f * (y11 - y9);
        float gy22 = 0.5f * (y14 - y6);

        float jxx = gx11 * gx11 + gx12 * gx12 + gx21 * gx21 + gx22 * gx22;
        float jyy = gy11 * gy11 + gy12 * gy12 + gy21 * gy21 + gy22 * gy22;
        float jxy = gx11 * gy11 + gx12 * gy12 + gx21 * gy21 + gx22 * gy22;
        float gx = 0.25f * (gx11 + gx12 + gx21 + gx22);
        float gy = 0.25f * (gy11 + gy12 + gy21 + gy22);
        float g2 = gx * gx + gy * gy;
        float len_g = sqrt(g2 + 1e-8f);
        float coh = sqrt((jxx - jyy) * (jxx - jyy) + 4.0f * jxy * jxy) / (jxx + jyy + 1e-5f);
        float denom_diag = g2 + 1e-5f;
        float diag_sin2 = (4.0f * gx * gx * gy * gy) / (denom_diag * denom_diag);
        float saddle = clamp(1.0f - 1.5f * min(abs(y5 - y10), abs(y6 - y9)) / (contrast + 1e-4f), 0.0f, 1.0f);
        float grad_gate = smoothstep01((len_g - 0.02f) / 0.10f);
        float w_diag = clamp(coh * diag_sin2 * saddle * edge_w * grad_gate, 0.0f, 0.85f);

        if (w_diag > 1e-5f) {
            float tx = -gy / len_g;
            float ty = gx / len_g;
            float qx0 = 1.0f + f.x;
            float qy0 = 1.0f + f.y;
            float3 pc = mix(mix(p5, p6, f.x), mix(p9, p10, f.x), f.y);
            float3 pp = sample_tex_bilinear(tex, base_i, qx0 + 0.45f * tx, qy0 + 0.45f * ty, max_p, flags);
            float3 pm = sample_tex_bilinear(tex, base_i, qx0 - 0.45f * tx, qy0 - 0.45f * ty, max_p, flags);
            float3 b_tan = 0.5f * pc + 0.25f * pp + 0.25f * pm;
            float3 b_diag = clamp(mix(b_cubic, b_tan, 0.65f), lo, hi);
            base_rgb = clamp(mix(b_axis, b_diag, w_diag), lo, hi);
        }
    }

    if (cas_strength <= 0.0f) {
        return base_rgb;
    }
    if (!ring_ready) {
        y1  = luma709(p1);
        y2  = luma709(p2);
        y4  = luma709(p4);
        y7  = luma709(p7);
        y8  = luma709(p8);
        y11 = luma709(p11);
        y13 = luma709(p13);
        y14 = luma709(p14);
    }
    float y_b = luma709(base_rgb);
    float y_ring = 0.125f * (y1 + y2 + y4 + y7 + y8 + y11 + y13 + y14);
    float y_mid = 0.5f * (y_lo + y_hi);
    float y_extr = y_b < y_mid ? y_lo : y_hi;
    float y_hp = clamp(y_b + (y_b - y_ring), y_lo, y_hi);
    float y_sharp = 0.5f * y_hp + 0.5f * y_extr;
    float raw_delta = cas_strength * (y_sharp - y_b);
    float d_min = min(0.0f, max(lo.r - base_rgb.r, max(lo.g - base_rgb.g, lo.b - base_rgb.b)));
    float d_max = max(0.0f, min(hi.r - base_rgb.r, min(hi.g - base_rgb.g, hi.b - base_rgb.b)));
    float delta = clamp(raw_delta, d_min, d_max);
    return clamp(base_rgb + float3(delta), lo, hi);
}

inline float srgb_to_lin(float c) {
    float x = clamp(c, 0.0f, 1.0f);
    return x <= 0.04045f ? x / 12.92f : pow((x + 0.055f) / 1.055f, 2.4f);
}

inline float3 srgb_to_lin3(float3 c) {
    return float3(srgb_to_lin(c.r), srgb_to_lin(c.g), srgb_to_lin(c.b));
}

inline float lin_to_srgb(float c) {
    float x = clamp(c, 0.0f, 1.0f);
    return x <= 0.0031308f ? x * 12.92f : 1.055f * pow(x, 1.0f / 2.4f) - 0.055f;
}

inline float3 lin_to_srgb3(float3 c) {
    return float3(lin_to_srgb(c.r), lin_to_srgb(c.g), lin_to_srgb(c.b));
}

inline void axis_taps(float origin, float d, float j, thread int& i0, thread int& count, thread float w[16]) {
    for (int k = 0; k < 16; k++) w[k] = 0.0f;
    if (d <= 1.0f) {
        float t = origin + (j + 0.5f) * d - 0.5f;
        i0 = int(floor(t));
        float f = t - float(i0);
        float u = clamp((f - 0.5f) / max(d, 1e-6f) + 0.5f, 0.0f, 1.0f);
        count = 2;
        w[0] = 1.0f - u;
        w[1] = u;
    } else {
        float a = origin + j * d;
        float b = origin + (j + 1.0f) * d;
        i0 = int(floor(a));
        int i1 = max(i0, int(ceil(b)) - 1);
        count = min(16, i1 - i0 + 1);
        float sum = 0.0f;
        for (int k = 0; k < 16; k++) {
            if (k >= count) break;
            float fi = float(i0 + k);
            float ov = max(0.0f, min(b, fi + 1.0f) - max(a, fi));
            w[k] = ov;
            sum += ov;
        }
        if (sum > 0.0f) {
            for (int k = 0; k < 16; k++) {
                if (k >= count) break;
                w[k] /= sum;
            }
        } else {
            count = 1;
            w[0] = 1.0f;
        }
    }
}

fragment float4 ps_main(
    float4 pos [[position]],
    texture2d<float, access::read> srcTex [[texture(0)]],
    constant Params& p [[buffer(0)]]
) {
    int2 max_p = int2(p.valid_max);
    int2 out_px = int2(floor(pos.xy));
    if ((p.flags & 1u) != 0u) {
        return float4(load_px(srcTex, out_px + p.passthrough_k, max_p, p.flags), 1.0f);
    }
    float2 out_f = float2(out_px);
    float2 sx0 = p.origin + out_f * p.step;
    float2 sx1 = sx0 + p.step;
    if (sx1.x < 0.0f || sx1.y < 0.0f || sx0.x > p.valid_max.x + 1.0f || sx0.y > p.valid_max.y + 1.0f) {
        return float4(float3(p.placeholder_rgb), 1.0f);
    }
    if (p.step.x <= 1.0f && p.step.y <= 1.0f) {
        float2 t = p.origin + (out_f + 0.5f) * p.step - 0.5f;
        int2 base = int2(floor(t));
        float2 f = t - float2(base);
        if ((p.flags & 48u) != 0u) {
            return float4(upscale_v3(srcTex, base, f, p.step, max_p, p.flags, p.cas_strength), 1.0f);
        }
        float2 u = clamp((f - 0.5f) / max(p.step, float2(1e-6f)) + 0.5f, 0.0f, 1.0f);
        float3 c00 = load_px(srcTex, base, max_p, p.flags);
        float3 c10 = load_px(srcTex, base + int2(1, 0), max_p, p.flags);
        float3 c01 = load_px(srcTex, base + int2(0, 1), max_p, p.flags);
        float3 c11 = load_px(srcTex, base + int2(1, 1), max_p, p.flags);
        float3 rgb = mix(mix(c00, c10, u.x), mix(c01, c11, u.x), u.y);
        return float4(rgb, 1.0f);
    }

    int ix0, nx, iy0, ny;
    float wx[16];
    float wy[16];
    axis_taps(p.origin.x, p.step.x, out_f.x, ix0, nx, wx);
    axis_taps(p.origin.y, p.step.y, out_f.y, iy0, ny, wy);
    float d_max = max(p.step.x, p.step.y);
    float lin_blend = clamp((d_max - 1.0f) / 0.25f, 0.0f, 1.0f);
    float3 srgb_acc = float3(0.0f);
    float3 lin_acc = float3(0.0f);
    for (int dy = 0; dy < 16; dy++) {
        if (dy >= ny) break;
        float wvy = wy[dy];
        if (wvy <= 0.0f) continue;
        for (int dx = 0; dx < 16; dx++) {
            if (dx >= nx) break;
            float wv = wx[dx] * wvy;
            if (wv <= 0.0f) continue;
            float3 c = load_px(srcTex, int2(ix0 + dx, iy0 + dy), max_p, p.flags);
            srgb_acc += c * wv;
            lin_acc += srgb_to_lin3(c) * wv;
        }
    }
    return float4(mix(srgb_acc, lin_to_srgb3(lin_acc), lin_blend), 1.0f);
}
"#;

/// ObjC completion block에 얹어 GPU 실행 완료까지 `CVPixelBuffer`와 `CVMetalTexture` 수명을 유지한다.
struct InFlightHold {
    pb: CFTypeRef,
    cv_tex: CFTypeRef,
    counter: Arc<AtomicUsize>,
}
unsafe impl Send for InFlightHold {}
impl Drop for InFlightHold {
    fn drop(&mut self) {
        // SAFETY: 제출 시 retain한 참조들을 GPU 완료 또는 실패 시 1:1 해제한다.
        unsafe {
            if !self.cv_tex.is_null() {
                CFRelease(self.cv_tex);
            }
            if !self.pb.is_null() {
                CFRelease(self.pb);
            }
        }
        self.counter.fetch_sub(1, Ordering::SeqCst);
    }
}

struct CompiledPipeline {
    device: Retained<AnyObject>,
    pipeline: Retained<AnyObject>,
}

// SAFETY: MTLDevice와 MTLRenderPipelineState는 Metal 런타임에서 불변 공유 객체로 스레드 안전하다.
unsafe impl Send for CompiledPipeline {}
unsafe impl Sync for CompiledPipeline {}

static COMPILED_PIPELINE: Mutex<Option<&'static CompiledPipeline>> = Mutex::new(None);

fn cache_or_try_init<T>(
    slot: &Mutex<Option<&'static T>>,
    init: impl FnOnce() -> Result<T, String>,
) -> Result<&'static T, String> {
    let mut guard = slot.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(cached) = *guard {
        return Ok(cached);
    }
    let built = init()?;
    let leaked: &'static T = Box::leak(Box::new(built));
    *guard = Some(leaked);
    Ok(leaked)
}

fn compile_pipeline() -> Result<CompiledPipeline, String> {
    // SAFETY: Metal 공식 ObjC·C API로 기본 장치 + MSL 셰이더 + 렌더 파이프라인을 1회 컴파일한다.
    unsafe {
        let dev_ptr = MTLCreateSystemDefaultDevice();
        let device = Retained::from_raw(dev_ptr).ok_or_else(|| "MTLCreateSystemDefaultDevice returned nil".to_string())?;

        let ns_src = objc2_foundation::NSString::from_str(MSL_SHADER);
        let mut err: *mut objc2_foundation::NSError = ptr::null_mut();
        let lib_ptr: *mut AnyObject = msg_send![&*device, newLibraryWithSource: &*ns_src, options: ptr::null::<AnyObject>(), error: &mut err];
        let library = match Retained::from_raw(lib_ptr) {
            Some(l) => l,
            None => {
                let msg = err.as_ref().map(|e| format!("{:?}", e)).unwrap_or_else(|| "unknown".into());
                return Err(format!("metal compile failed: {msg}"));
            }
        };

        let vs_name = objc2_foundation::NSString::from_str("vs_main");
        let ps_name = objc2_foundation::NSString::from_str("ps_main");
        let vs_ptr: *mut AnyObject = msg_send![&*library, newFunctionWithName: &*vs_name];
        let ps_ptr: *mut AnyObject = msg_send![&*library, newFunctionWithName: &*ps_name];
        let vs = Retained::from_raw(vs_ptr).ok_or("vs_main missing")?;
        let ps = Retained::from_raw(ps_ptr).ok_or("ps_main missing")?;

        let desc_cls = class!(MTLRenderPipelineDescriptor);
        let desc_alloc: *mut AnyObject = msg_send![desc_cls, alloc];
        let desc_ptr: *mut AnyObject = msg_send![desc_alloc, init];
        let desc = Retained::from_raw(desc_ptr).ok_or("MTLRenderPipelineDescriptor init failed")?;
        let _: () = msg_send![&*desc, setVertexFunction: &*vs];
        let _: () = msg_send![&*desc, setFragmentFunction: &*ps];
        let attachments: *mut AnyObject = msg_send![&*desc, colorAttachments];
        let att0: *mut AnyObject = msg_send![attachments, objectAtIndexedSubscript: 0usize];
        let _: () = msg_send![att0, setPixelFormat: MTL_PIXEL_FORMAT_BGRA8_UNORM];

        let mut p_err: *mut objc2_foundation::NSError = ptr::null_mut();
        let pipe_ptr: *mut AnyObject = msg_send![&*device, newRenderPipelineStateWithDescriptor: &*desc, error: &mut p_err];
        let pipeline = match Retained::from_raw(pipe_ptr) {
            Some(p) => p,
            None => {
                let msg = p_err.as_ref().map(|e| format!("{:?}", e)).unwrap_or_else(|| "unknown".into());
                return Err(format!("metal pipeline failed: {msg}"));
            }
        };
        Ok(CompiledPipeline { device, pipeline })
    }
}

fn compiled_pipeline() -> Result<&'static CompiledPipeline, String> {
    cache_or_try_init(&COMPILED_PIPELINE, compile_pipeline)
}

/// 앱 기동 직후 백그라운드 스레드에서 `MTLDevice` + MSL + `MTLRenderPipelineState`를 사전 컴파일한다(`CORE-03`).
pub fn prewarm_pipeline() -> Result<(), String> {
    compiled_pipeline().map(|_| ())
}

pub struct MetalRenderer {
    _device: Retained<AnyObject>,
    queue: Retained<AnyObject>,
    pipeline: Retained<AnyObject>,
    layer: Retained<CALayer>,
    tex_cache: CFTypeRef,
    in_flight: Arc<AtomicUsize>,
    drawable_size: (u32, u32),
}

struct ResetPresents(*mut AnyObject);

impl Drop for ResetPresents {
    fn drop(&mut self) {
        if !self.0.is_null() {
            // SAFETY: nextDrawable 이전에 켠 presentsWithTransaction을 모든 경로에서 반드시 비동기로 되돌린다.
            unsafe {
                let _: () = msg_send![self.0, setPresentsWithTransaction: false];
            }
        }
    }
}

impl MetalRenderer {
    /// 기본 Metal 장치 + CVMetalTextureCache + Shader v3 파이프라인 + `CAMetalLayer`를 만든다.
    pub fn new() -> Result<Self, String> {
        let compiled = compiled_pipeline()?;
        let device = compiled.device.clone();
        let pipeline = compiled.pipeline.clone();
        // SAFETY: Metal/CoreVideo/Foundation 공식 ObjC·C API. 실패 시 모두 정리하고 Err.
        unsafe {
            let queue_ptr: *mut AnyObject = msg_send![&*device, newCommandQueue];
            let queue = Retained::from_raw(queue_ptr).ok_or_else(|| "newCommandQueue failed".to_string())?;

            let mut tex_cache: CFTypeRef = ptr::null();
            let cv_ret = CVMetalTextureCacheCreate(ptr::null(), ptr::null(), &*device as *const AnyObject as *mut AnyObject, ptr::null(), &mut tex_cache);
            if cv_ret != 0 || tex_cache.is_null() {
                return Err(format!("CVMetalTextureCacheCreate failed: {cv_ret}"));
            }

            let layer_cls = class!(CAMetalLayer);
            let raw_alloc: *mut AnyObject = msg_send![layer_cls, alloc];
            let raw_layer: *mut AnyObject = msg_send![raw_alloc, init];
            let Some(layer) = Retained::from_raw(raw_layer as *mut CALayer) else {
                CFRelease(tex_cache);
                return Err("CAMetalLayer::init failed".into());
            };
            let lobj = (&*layer as *const CALayer as *const AnyObject) as *mut AnyObject;
            let _: () = msg_send![lobj, setDevice: &*device];
            let _: () = msg_send![lobj, setPixelFormat: MTL_PIXEL_FORMAT_BGRA8_UNORM];
            let _: () = msg_send![lobj, setFramebufferOnly: true];
            let _: () = msg_send![lobj, setPresentsWithTransaction: false];
            // CORE-03: 예열 시 4K 드로어블 풀(100MB+) 상주를 막기 위해 1x1로 초기화한다.
            let _: () = msg_send![lobj, setDrawableSize: CGSize { width: 1.0, height: 1.0 }];
            // NEW-08: 드로어블 3개 상한 및 nextDrawable 무차단(nil 즉시 스킵).
            let max_sel = objc2::sel!(setMaximumDrawableCount:);
            let has_max: bool = msg_send![lobj, respondsToSelector: max_sel];
            if has_max {
                let _: () = msg_send![lobj, setMaximumDrawableCount: 3usize];
            }
            let timeout_sel = objc2::sel!(setAllowsNextDrawableTimeout:);
            let has_timeout: bool = msg_send![lobj, respondsToSelector: timeout_sel];
            if has_timeout {
                let _: () = msg_send![lobj, setAllowsNextDrawableTimeout: false];
            }
            Self::apply_colorspace_on_layer(lobj);

            Ok(Self {
                _device: device,
                queue,
                pipeline,
                layer,
                tex_cache,
                in_flight: Arc::new(AtomicUsize::new(0)),
                drawable_size: (1, 1),
            })
        }
    }

    unsafe fn apply_colorspace_on_layer(lobj: *mut AnyObject) {
        if let Some(cs_name) = kCGColorSpaceSRGB.as_ref() {
            if let Some(cs) = objc2_core_graphics::CGColorSpace::with_name(Some(cs_name)) {
                let cs_ptr: *const objc2_core_graphics::CGColorSpace = &*cs;
                let _: () = msg_send![lobj, setColorspace: cs_ptr];
            }
        }
        let edr_sel = objc2::sel!(setWantsExtendedDynamicRangeContent:);
        let has_edr: bool = msg_send![lobj, respondsToSelector: edr_sel];
        if has_edr {
            let _: () = msg_send![lobj, setWantsExtendedDynamicRangeContent: false];
        }
    }

    /// 디스플레이 변경·절전 복귀 시 `CAMetalLayer` 색공간과 EDR 설정을 재적용한다(`NEW-14`).
    pub fn apply_colorspace(&self) {
        // SAFETY: CAMetalLayer 공개 속성.
        unsafe {
            let lobj = (&*self.layer as *const CALayer as *const AnyObject) as *mut AnyObject;
            Self::apply_colorspace_on_layer(lobj);
        }
    }

    pub fn layer(&self) -> &CALayer {
        &self.layer
    }

    pub fn drawable_size(&self) -> (u32, u32) {
        self.drawable_size
    }

    /// 레이어 프레임(포인트), backing scale, 물리 픽셀 drawableSize를 맞춘다.
    pub fn configure(&mut self, pt_w: f64, pt_h: f64, scale: f64, phys_w: u32, phys_h: u32) {
        let Some(bounds) = crate::coords::finite_rect(0.0, 0.0, pt_w, pt_h) else {
            return;
        };
        let s = if scale.is_finite() && scale > 0.0 { scale } else { 1.0 };
        let (pw, ph) = (phys_w.max(1), phys_h.max(1));
        self.drawable_size = (pw, ph);
        self.layer.setFrame(CGRect {
            origin: CGPoint { x: bounds.x, y: bounds.y },
            size: CGSize { width: bounds.w, height: bounds.h },
        });
        self.layer.setContentsScale(s);
        self.apply_colorspace();
        // SAFETY: CAMetalLayer.setDrawableSize 공개 속성.
        unsafe {
            let lobj = (&*self.layer as *const CALayer as *const AnyObject) as *mut AnyObject;
            let _: () = msg_send![lobj, setDrawableSize: CGSize { width: pw as f64, height: ph as f64 }];
        }
    }

    /// `CVPixelBuffer`(IOSurface)를 제로카피 `MTLTexture`로 바인딩해 비동기 프레젠트한다.
    ///
    /// # Safety
    /// `pb`는 null이거나 유효한 retain된 `CVPixelBufferRef`여야 한다.
    pub(crate) unsafe fn render_pixel_buffer(&self, pb: CFTypeRef, vp: ViewportF, monitor: PhysRect, crisp_text: bool) -> bool {
        self.render_pixel_buffer_inner(pb, vp, monitor, crisp_text, false)
    }

    /// 첫 프레임·재개 직전 `CATransaction` 안에 동기 커밋해 0-Flash를 보장한다(`CORE-03`/`DZ-13`).
    ///
    /// # Safety
    /// `pb`는 null이거나 유효한 retain된 `CVPixelBufferRef`여야 한다.
    pub(crate) unsafe fn render_pixel_buffer_sync(&self, pb: CFTypeRef, vp: ViewportF, monitor: PhysRect, crisp_text: bool) -> bool {
        self.render_pixel_buffer_inner(pb, vp, monitor, crisp_text, true)
    }

    unsafe fn render_pixel_buffer_inner(&self, pb: CFTypeRef, vp: ViewportF, monitor: PhysRect, crisp_text: bool, sync_transaction: bool) -> bool {
        if pb.is_null() {
            return false;
        }
        // GPU 큐 적체 상한(2프레임) 초과 시 최신 상태만 기다린다.
        if !sync_transaction && self.in_flight.load(Ordering::SeqCst) >= MAX_IN_FLIGHT {
            return false;
        }
        // SAFETY: CoreVideo + Metal API. `InFlightHold`가 완료 핸들러 실행까지 `pb`/`cv_tex`를 보유하며,
        // `autoreleasepool`이 프레임마다 `CAMetalDrawable`·임시 인코더를 즉시 반환한다.
        objc2::rc::autoreleasepool(|_| unsafe {
            let cap_w = CVPixelBufferGetWidth(pb) as u32;
            let cap_h = CVPixelBufferGetHeight(pb) as u32;
            if cap_w == 0 || cap_h == 0 {
                return false;
            }
            let mut cv_tex: CFTypeRef = ptr::null();
            let cv_ret = CVMetalTextureCacheCreateTextureFromImage(
                ptr::null(),
                self.tex_cache,
                pb,
                ptr::null(),
                MTL_PIXEL_FORMAT_BGRA8_UNORM,
                cap_w as usize,
                cap_h as usize,
                0,
                &mut cv_tex,
            );
            if cv_ret != 0 || cv_tex.is_null() {
                return false;
            }
            let src_tex = CVMetalTextureGetTexture(cv_tex);
            if src_tex.is_null() {
                CFRelease(cv_tex);
                return false;
            }

            let lobj = (&*self.layer as *const CALayer as *const AnyObject) as *mut AnyObject;
            // CORE-03: presentsWithTransaction은 반드시 nextDrawable 이전에 켜야 첫 프레임 동기 합성이 보장된다.
            let _reset_presents = if sync_transaction {
                let _: () = msg_send![lobj, setPresentsWithTransaction: true];
                ResetPresents(lobj)
            } else {
                ResetPresents(ptr::null_mut())
            };
            let drawable: *mut AnyObject = msg_send![lobj, nextDrawable];
            if drawable.is_null() {
                CFRelease(cv_tex);
                return false;
            }
            let dst_tex: *mut AnyObject = msg_send![drawable, texture];
            if dst_tex.is_null() {
                CFRelease(cv_tex);
                return false;
            }

            let cmd_buf: *mut AnyObject = msg_send![&*self.queue, commandBuffer];
            if cmd_buf.is_null() {
                CFRelease(cv_tex);
                return false;
            }

            let uniforms = compute_zoom_shader_uniforms(
                vp,
                (cap_w, cap_h),
                (cap_w, cap_h),
                self.drawable_size,
                (monitor.w.max(1) as u32, monitor.h.max(1) as u32),
                FilterMode::from_crisp_setting(crisp_text),
                // Luma RCAS 기본 강도 0: 켜면 분수 배율에서 획 잉크량이 흔들린다(zoom_filter 모듈 설명).
                0.0,
                false,
                false,
            );
            if !self.encode_pass(cmd_buf, dst_tex, src_tex, &uniforms) {
                CFRelease(cv_tex);
                return false;
            }

            CFRetain(pb);
            self.in_flight.fetch_add(1, Ordering::SeqCst);
            let hold = std::sync::Mutex::new(Some(InFlightHold {
                pb,
                cv_tex,
                counter: self.in_flight.clone(),
            }));
            let block = RcBlock::new(move |_buf: *mut AnyObject| {
                if let Ok(mut g) = hold.lock() {
                    drop(g.take());
                }
            });
            let _: () = msg_send![cmd_buf, addCompletedHandler: &*block];
            if sync_transaction {
                let _: () = msg_send![cmd_buf, commit];
                let _: () = msg_send![cmd_buf, waitUntilScheduled];
                let _: () = msg_send![drawable, present];
            } else {
                let _: () = msg_send![cmd_buf, presentDrawable: drawable];
                let _: () = msg_send![cmd_buf, commit];
            }
            CVMetalTextureCacheFlush(self.tex_cache, 0);
            true
        })
    }

    unsafe fn encode_pass(&self, cmd_buf: *mut AnyObject, dst_tex: *mut AnyObject, src_tex: *mut AnyObject, uniforms: &ZoomShaderUniforms) -> bool {
        let pass_cls = class!(MTLRenderPassDescriptor);
        let rp: *mut AnyObject = msg_send![pass_cls, renderPassDescriptor];
        if rp.is_null() {
            return false;
        }
        let attachments: *mut AnyObject = msg_send![rp, colorAttachments];
        let att0: *mut AnyObject = msg_send![attachments, objectAtIndexedSubscript: 0usize];
        let _: () = msg_send![att0, setTexture: dst_tex];
        let _: () = msg_send![att0, setLoadAction: MTL_LOAD_ACTION_DONT_CARE];
        let _: () = msg_send![att0, setStoreAction: MTL_STORE_ACTION_STORE];

        let enc: *mut AnyObject = msg_send![cmd_buf, renderCommandEncoderWithDescriptor: rp];
        if enc.is_null() {
            return false;
        }
        let _: () = msg_send![enc, setRenderPipelineState: &*self.pipeline];
        let _: () = msg_send![enc, setFragmentTexture: src_tex, atIndex: 0usize];
        let _: () = msg_send![
            enc,
            setFragmentBytes: (uniforms as *const ZoomShaderUniforms) as *const c_void,
            length: std::mem::size_of::<ZoomShaderUniforms>(),
            atIndex: 0usize
        ];
        let _: () = msg_send![enc, drawPrimitives: MTL_PRIMITIVE_TYPE_TRIANGLE, vertexStart: 0usize, vertexCount: 3usize];
        let _: () = msg_send![enc, endEncoding];
        true
    }

    /// 오프스크린 `MTLTexture`에 Shader v3를 실행하고 RGBA8 bytes로 readback한다(Metal GPU 테스트 전용).
    #[doc(hidden)]
    pub fn render_offscreen_for_test(&self, src_bgra: &[u8], tex_w: u32, tex_h: u32, out_w: u32, out_h: u32, vp: ViewportF) -> Result<Vec<u8>, String> {
        self.render_offscreen_for_test_with_mode(src_bgra, tex_w, tex_h, out_w, out_h, vp, FilterMode::SharpBilinear, 0.0)
    }

    #[doc(hidden)]
    #[allow(clippy::too_many_arguments)]
    pub fn render_offscreen_for_test_with_mode(
        &self,
        src_bgra: &[u8],
        tex_w: u32,
        tex_h: u32,
        out_w: u32,
        out_h: u32,
        vp: ViewportF,
        filter: FilterMode,
        cas_strength: f32,
    ) -> Result<Vec<u8>, String> {
        objc2::rc::autoreleasepool(|_| unsafe {
            let td_cls = class!(MTLTextureDescriptor);
            let src_desc: *mut AnyObject = msg_send![
                td_cls,
                texture2DDescriptorWithPixelFormat: MTL_PIXEL_FORMAT_BGRA8_UNORM,
                width: tex_w as usize,
                height: tex_h as usize,
                mipmapped: false
            ];
            let src_tex_ptr: *mut AnyObject = msg_send![&*self._device, newTextureWithDescriptor: src_desc];
            let src_tex = Retained::from_raw(src_tex_ptr).ok_or("src texture failed")?;
            let src_region = MTLRegion {
                origin: MTLOrigin { x: 0, y: 0, z: 0 },
                size: MTLSize {
                    width: tex_w as usize,
                    height: tex_h as usize,
                    depth: 1,
                },
            };
            let _: () = msg_send![
                &*src_tex,
                replaceRegion: src_region,
                mipmapLevel: 0usize,
                withBytes: src_bgra.as_ptr() as *const c_void,
                bytesPerRow: (tex_w as usize) * 4
            ];

            let dst_desc: *mut AnyObject = msg_send![
                td_cls,
                texture2DDescriptorWithPixelFormat: MTL_PIXEL_FORMAT_BGRA8_UNORM,
                width: out_w as usize,
                height: out_h as usize,
                mipmapped: false
            ];
            // shaderRead(1) | renderTarget(4) = 5, storageModeShared = 0
            let _: () = msg_send![dst_desc, setUsage: 5usize];
            let _: () = msg_send![dst_desc, setStorageMode: 0usize];
            let dst_tex_ptr: *mut AnyObject = msg_send![&*self._device, newTextureWithDescriptor: dst_desc];
            let dst_tex = Retained::from_raw(dst_tex_ptr).ok_or("dst texture failed")?;

            let cmd_buf: *mut AnyObject = msg_send![&*self.queue, commandBuffer];
            if cmd_buf.is_null() {
                return Err("commandBuffer nil".into());
            }
            let uniforms = compute_zoom_shader_uniforms(
                vp,
                (tex_w, tex_h),
                (tex_w, tex_h),
                (out_w, out_h),
                (tex_w, tex_h),
                filter,
                cas_strength,
                false,
                false,
            );
            if !self.encode_pass(
                cmd_buf,
                (&*dst_tex as *const AnyObject) as *mut AnyObject,
                (&*src_tex as *const AnyObject) as *mut AnyObject,
                &uniforms,
            ) {
                return Err("encode_pass failed".into());
            }
            let _: () = msg_send![cmd_buf, commit];
            let _: () = msg_send![cmd_buf, waitUntilCompleted];

            let mut out_bgra = vec![0u8; (out_w as usize) * (out_h as usize) * 4];
            let dst_region = MTLRegion {
                origin: MTLOrigin { x: 0, y: 0, z: 0 },
                size: MTLSize {
                    width: out_w as usize,
                    height: out_h as usize,
                    depth: 1,
                },
            };
            let _: () = msg_send![
                &*dst_tex,
                getBytes: out_bgra.as_mut_ptr() as *mut c_void,
                bytesPerRow: (out_w as usize) * 4,
                fromRegion: dst_region,
                mipmapLevel: 0usize
            ];
            // BGRA8 -> RGBA8 변환해 cpu_reference_render_rgba8(swizzle_bgra=true) 출력과 직접 비교
            let mut out_rgba = vec![0u8; out_bgra.len()];
            for (s, d) in out_bgra.chunks_exact(4).zip(out_rgba.chunks_exact_mut(4)) {
                d[0] = s[2];
                d[1] = s[1];
                d[2] = s[0];
                d[3] = 255;
            }
            Ok(out_rgba)
        })
    }
}

impl Drop for MetalRenderer {
    fn drop(&mut self) {
        if !self.tex_cache.is_null() {
            // SAFETY: new()에서 소유한 CVMetalTextureCacheRef를 1회 해제한다.
            unsafe { CFRelease(self.tex_cache) };
            self.tex_cache = ptr::null();
        }
    }
}

#[cfg(test)]
mod retry_cache_tests {
    use super::cache_or_try_init;
    use std::sync::Mutex;

    #[test]
    fn 일시_초기화_실패는_캐시되지_않고_다음_호출에서_재시도해_성공을_고정한다() {
        let slot: Mutex<Option<&'static u32>> = Mutex::new(None);
        let mut attempts = 0u32;
        let first = cache_or_try_init(&slot, || {
            attempts += 1;
            Err("transient device unavailable".into())
        });
        assert!(first.is_err());
        assert_eq!(attempts, 1);

        let second = cache_or_try_init(&slot, || {
            attempts += 1;
            Ok(42)
        });
        assert_eq!(second.copied(), Ok(42));
        assert_eq!(attempts, 2);

        let third = cache_or_try_init(&slot, || {
            attempts += 1;
            Ok(99)
        });
        assert_eq!(third.copied(), Ok(42));
        assert_eq!(attempts, 2);
    }
}
