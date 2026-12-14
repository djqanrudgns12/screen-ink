//! 고화질 실시간 확대(Alt+2) GPU 파이프라인(WGC → DXGI Desktop Duplication → WinMagnifier 3단 폴백).
//!
//! - **Shader v3 (`ZoomShaderUniforms` 80B)**:
//!   - 1.0× 픽셀 격자 정렬 구간은 `FLAG_PASSTHROUGH` 0-LSB 패스스루.
//!   - 확대(`step <= 1.0`)는 `zoom.crispText`에 따라 `CrispV3`(4×4 위상 압축 + 구조 텐서 대각선 이방성 + 1패스 Luma-Only 대비 복원, 링잉 0 · 추가 색차 0) 또는 `StandardCubic`(Clamped Catmull-Rom)을 사용한다.
//!   - 축소(`step > 1.0`)는 축별 Area/Box 필터 + `d_max ∈ [1.0, 1.25]` sRGB↔Linear 연속 혼합.
//!   - HDR(`RGBA16F` scRGB) 입력에는 C1-연속 0.85 shoulder 톤매핑(`FLAG_HDR_TONEMAP`)을 적용한다.
//! - **3단 백엔드**: 일반 모드에서는 `WGC(borderless)` → `DXGI OutputDuplication` → `WinMagnifier` 순으로 시도하고,
//!   `zoom.shareCompat == true`일 때는 호환성 보장을 위해 `WinMagnifier`만 사용한다.

use crate::dxgi_duplication::{
    adapter_luid_for_monitor, adapter_luid_of_device, create_device_for_monitor, CachedSurface, DxgiAcquire, DxgiDuplicator,
};
use crate::magnifier::{recover_mouse_hook, spawn_mouse_hook, HookFn, MouseHook, WinMagnifier, ZoomHookEvent, ZoomWindow};
use crate::zoom_policy::{
    self, build_win_shader_uniforms_v3, compute_wgc_resume_floor, qpc_to_100ns, select_win_backend, update_pending_present, wgc_frame_is_fresh,
    PrimaryGpuChoice, WinZoomBackend,
};
use ink_app::{Frame, Magnifier, MagnifierFrame, PauseOutcome};
use ink_domain::geometry::{PhysPoint, PhysRect};
use ink_domain::zoom::ViewportF;
use ink_domain::zoom_filter::ZoomShaderUniforms;
use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicU8, Ordering};
use std::sync::{mpsc, Arc, Mutex, OnceLock};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};
use windows::core::{IInspectable, Interface, BOOL, HSTRING, PCSTR};
use windows::Foundation::TypedEventHandler;
use windows::Graphics::Capture::{Direct3D11CaptureFrame, Direct3D11CaptureFramePool, GraphicsCaptureItem, GraphicsCaptureSession};
use windows::Graphics::DirectX::DirectXPixelFormat;
use windows::Graphics::DirectX::Direct3D11::IDirect3DDevice;
use windows::Security::Authorization::AppCapabilityAccess::AppCapability;
use windows::Win32::Foundation::{CloseHandle, COLORREF, HANDLE, HMODULE, HWND, LPARAM, LRESULT, RECT, RPC_E_CHANGED_MODE, WAIT_FAILED, WAIT_OBJECT_0, WAIT_TIMEOUT, WPARAM};
use windows::Win32::Graphics::Direct3D::D3D11_PRIMITIVE_TOPOLOGY_TRIANGLELIST;
use windows::Win32::Graphics::Direct3D::Fxc::{D3DCompile, D3DCOMPILE_OPTIMIZATION_LEVEL3};
use windows::Win32::Graphics::Direct3D11::{
    ID3D11Buffer, ID3D11Device, ID3D11DeviceContext, ID3D11PixelShader, ID3D11RenderTargetView, ID3D11Texture2D, ID3D11VertexShader,
    D3D11_BIND_CONSTANT_BUFFER, D3D11_BOX, D3D11_BUFFER_DESC, D3D11_CPU_ACCESS_READ, D3D11_CPU_ACCESS_WRITE, D3D11_MAP_READ,
    D3D11_MAP_WRITE_DISCARD, D3D11_MAPPED_SUBRESOURCE, D3D11_TEXTURE2D_DESC, D3D11_USAGE_DYNAMIC, D3D11_USAGE_STAGING, D3D11_VIEWPORT,
};
use windows::Win32::Graphics::DirectComposition::{DCompositionCreateDevice, IDCompositionDevice, IDCompositionTarget, IDCompositionVisual};
use windows::Win32::Graphics::Dwm::DwmFlush;
use windows::Win32::Graphics::Dxgi::Common::{
    DXGI_ALPHA_MODE_IGNORE, DXGI_FORMAT, DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_FORMAT_R16G16B16A16_FLOAT, DXGI_SAMPLE_DESC,
};
use windows::Win32::Graphics::Dxgi::{
    IDXGIAdapter, IDXGIDevice, IDXGIFactory2, IDXGISwapChain1, IDXGISwapChain2, DXGI_ERROR_DEVICE_REMOVED, DXGI_ERROR_DEVICE_RESET,
    DXGI_PRESENT, DXGI_SCALING_STRETCH, DXGI_SWAP_CHAIN_DESC1, DXGI_SWAP_CHAIN_FLAG_FRAME_LATENCY_WAITABLE_OBJECT, DXGI_SWAP_EFFECT_FLIP_DISCARD,
    DXGI_USAGE_RENDER_TARGET_OUTPUT,
};
use windows::Win32::Graphics::Gdi::{
    EnumDisplayMonitors, GetMonitorInfoW, MonitorFromPoint, HDC, HMONITOR, MONITORINFO, MONITOR_DEFAULTTONEAREST, MONITOR_DEFAULTTOPRIMARY,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Performance::{QueryPerformanceCounter, QueryPerformanceFrequency};
use windows::Win32::System::Threading::{SetEvent, WaitForSingleObjectEx, INFINITE};
use windows::Win32::System::WinRT::Direct3D11::{CreateDirect3D11DeviceFromDXGIDevice, IDirect3DDxgiInterfaceAccess};
use windows::Win32::System::WinRT::Graphics::Capture::IGraphicsCaptureItemInterop;
use windows::Win32::System::WinRT::{RoInitialize, RoUninitialize, RO_INIT_MULTITHREADED};
use windows::Win32::UI::HiDpi::{
    AreDpiAwarenessContextsEqual, GetWindowDpiAwarenessContext, SetThreadDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, LoadCursorW, MsgWaitForMultipleObjectsEx, PeekMessageW, RegisterClassExW,
    SetLayeredWindowAttributes, SetWindowDisplayAffinity, SetWindowPos, ShowWindow, TranslateMessage, HWND_TOPMOST, IDC_ARROW,
    LWA_ALPHA, MSG, MSG_WAIT_FOR_MULTIPLE_OBJECTS_EX_FLAGS, MWMO_INPUTAVAILABLE, PM_REMOVE, QS_ALLINPUT, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE,
    SWP_NOZORDER, SWP_SHOWWINDOW, SW_HIDE, WDA_EXCLUDEFROMCAPTURE, WNDCLASSEXW, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_NOREDIRECTIONBITMAP,
    WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_POPUP,
};

const FIRST_FRAME_WAIT: Duration = Duration::from_millis(800);
const CMD_WAIT: Duration = Duration::from_millis(1200);
const READBACK_WAIT: Duration = Duration::from_millis(250);
const WATCHDOG: Duration = Duration::from_secs(3);
const IDLE_WAKE_MS: u32 = 250;
const PAUSED_WAKE_MS: u32 = 500;
const WARM_SHRINK_GRACE: Duration = Duration::from_secs(15);
const RESUME_FRESH_DEADLINE: Duration = Duration::from_millis(200);
const WGC_CLASS: windows::core::PCWSTR = windows::core::w!("ScreenInkWgcMagnifierHost");

const HLSL_SHADER: &str = r#"
cbuffer Params : register(b0) {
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
    float3 placeholder_rgb;
    float _pad2;
};

Texture2D<float4> srcTex : register(t0);

struct VSOut {
    float4 pos : SV_POSITION;
};

VSOut vs_main(uint vid : SV_VertexID) {
    VSOut o;
    float2 p = float2((vid << 1) & 2, vid & 2);
    o.pos = float4(p.x * 2.0 - 1.0, 1.0 - p.y * 2.0, 0.0, 1.0);
    return o;
}

float srgb_to_lin(float c) {
    float x = clamp(c, 0.0, 1.0);
    if (x <= 0.04045) return x / 12.92;
    return pow(max((x + 0.055) / 1.055, 0.0), 2.4);
}

float3 srgb_to_lin3(float3 c) {
    return float3(srgb_to_lin(c.r), srgb_to_lin(c.g), srgb_to_lin(c.b));
}

float lin_to_srgb(float c) {
    float x = clamp(c, 0.0, 1.0);
    if (x <= 0.0031308) return x * 12.92;
    return 1.055 * pow(max(x, 0.0031308), 1.0 / 2.4) - 0.055;
}

float3 lin_to_srgb3(float3 c) {
    return float3(lin_to_srgb(c.r), lin_to_srgb(c.g), lin_to_srgb(c.b));
}

float3 hdr_scrgb_to_srgb(float3 c) {
    float3 lin = max(c, float3(0.0, 0.0, 0.0));
    float peak = max(lin.r, max(lin.g, lin.b));
    if (peak > 0.85) {
        float t = (peak - 0.85) / 0.15;
        float mapped = 0.85 + 0.15 * t / (1.0 + t);
        lin *= mapped / peak;
    }
    return lin_to_srgb3(lin);
}

float3 load_px(int2 p, int2 max_p) {
    float3 c = srcTex.Load(int3(clamp(p, int2(0, 0), max_p), 0)).rgb;
    if ((flags & 2u) != 0u) c = c.bgr;
    if ((flags & 4u) != 0u) c = hdr_scrgb_to_srgb(c);
    return c;
}

float luma709(float3 c) {
    return dot(c, float3(0.2126, 0.7152, 0.0722));
}

float smoothstep01(float x) {
    float t = clamp(x, 0.0, 1.0);
    return t * t * (3.0 - 2.0 * t);
}

float4 cr_weights(float f) {
    float f2 = f * f;
    float f3 = f2 * f;
    return float4(
        -0.5 * f + f2 - 0.5 * f3,
        1.0 - 2.5 * f2 + 1.5 * f3,
        0.5 * f + 2.0 * f2 - 1.5 * f3,
        -0.5 * f2 + 0.5 * f3
    );
}

float3 sample_tex_bilinear(int2 base_i, float qx, float qy, int2 max_p) {
    float sx = clamp(qx, 0.0, 2.9999);
    float sy = clamp(qy, 0.0, 2.9999);
    int ix0 = int(floor(sx));
    int iy0 = int(floor(sy));
    float fxp = sx - float(ix0);
    float fyp = sy - float(iy0);
    int2 o = base_i + int2(ix0 - 1, iy0 - 1);
    float3 c00 = load_px(o, max_p);
    float3 c10 = load_px(o + int2(1, 0), max_p);
    float3 c01 = load_px(o + int2(0, 1), max_p);
    float3 c11 = load_px(o + int2(1, 1), max_p);
    return lerp(lerp(c00, c10, fxp), lerp(c01, c11, fxp), fyp);
}

float3 upscale_v3(int2 base_i, float2 f, float2 d, int2 max_p) {
    // 중심 2x2 4텍셀을 먼저 읽어 균일 영역(데스크톱 ~80%)은 0-LSB 동일값으로 즉시 반환한다.
    float3 p5  = load_px(base_i, max_p);
    float3 p6  = load_px(base_i + int2(1, 0), max_p);
    float3 p9  = load_px(base_i + int2(0, 1), max_p);
    float3 p10 = load_px(base_i + int2(1, 1), max_p);
    float3 lo = min(min(p5, p6), min(p9, p10));
    float3 hi = max(max(p5, p6), max(p9, p10));
    float3 span = hi - lo;
    if (max(span.r, max(span.g, span.b)) <= 1e-6) {
        return p5;
    }

    float3 p0  = load_px(base_i + int2(-1, -1), max_p);
    float3 p1  = load_px(base_i + int2( 0, -1), max_p);
    float3 p2  = load_px(base_i + int2( 1, -1), max_p);
    float3 p3  = load_px(base_i + int2( 2, -1), max_p);
    float3 p4  = load_px(base_i + int2(-1,  0), max_p);
    float3 p7  = load_px(base_i + int2( 2,  0), max_p);
    float3 p8  = load_px(base_i + int2(-1,  1), max_p);
    float3 p11 = load_px(base_i + int2( 2,  1), max_p);
    float3 p12 = load_px(base_i + int2(-1,  2), max_p);
    float3 p13 = load_px(base_i + int2( 0,  2), max_p);
    float3 p14 = load_px(base_i + int2( 1,  2), max_p);
    float3 p15 = load_px(base_i + int2( 2,  2), max_p);

    float4 rx = cr_weights(f.x);
    float4 ry = cr_weights(f.y);
    float3 row0 = p0 * rx.x + p1 * rx.y + p2 * rx.z + p3 * rx.w;
    float3 row1 = p4 * rx.x + p5 * rx.y + p6 * rx.z + p7 * rx.w;
    float3 row2 = p8 * rx.x + p9 * rx.y + p10 * rx.z + p11 * rx.w;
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
    float edge_w = smoothstep01((contrast - 0.08) / 0.27);
    float photo_w = smoothstep01((contrast - 0.05) / 0.25);

    // 전이 폭 = 출력 1px(선형): 획 잉크량 보존 → 확대·이동 중 글자 떨림 0 (ink_domain::zoom_filter 규격)
    float ux = clamp((f.x - 0.5) / max(d.x, 1e-5) + 0.5, 0.0, 1.0);
    float uy = clamp((f.y - 0.5) / max(d.y, 1e-5) + 0.5, 0.0, 1.0);
    float3 b_sharp = lerp(lerp(p5, p6, ux), lerp(p9, p10, ux), uy);
    float3 b_axis = lerp(b_cubic, b_sharp, photo_w);

    float3 base_rgb = clamp(b_axis, lo, hi);
    float y1 = 0.0, y2 = 0.0, y4 = 0.0, y7 = 0.0, y8 = 0.0, y11 = 0.0, y13 = 0.0, y14 = 0.0;
    bool ring_loaded = false;
    if (edge_w > 0.0) {
        y1  = luma709(p1);
        y2  = luma709(p2);
        y4  = luma709(p4);
        y7  = luma709(p7);
        y8  = luma709(p8);
        y11 = luma709(p11);
        y13 = luma709(p13);
        y14 = luma709(p14);
        ring_loaded = true;

        float gx11 = 0.5 * (y6 - y4);
        float gy11 = 0.5 * (y9 - y1);
        float gx12 = 0.5 * (y7 - y5);
        float gy12 = 0.5 * (y10 - y2);
        float gx21 = 0.5 * (y10 - y8);
        float gy21 = 0.5 * (y13 - y5);
        float gx22 = 0.5 * (y11 - y9);
        float gy22 = 0.5 * (y14 - y6);

        float jxx = gx11 * gx11 + gx12 * gx12 + gx21 * gx21 + gx22 * gx22;
        float jyy = gy11 * gy11 + gy12 * gy12 + gy21 * gy21 + gy22 * gy22;
        float jxy = gx11 * gy11 + gx12 * gy12 + gx21 * gy21 + gx22 * gy22;
        float gx = 0.25 * (gx11 + gx12 + gx21 + gx22);
        float gy = 0.25 * (gy11 + gy12 + gy21 + gy22);
        float g2 = gx * gx + gy * gy;
        float len_g = sqrt(g2 + 1e-8);
        float coh = sqrt((jxx - jyy) * (jxx - jyy) + 4.0 * jxy * jxy) / (jxx + jyy + 1e-5);
        float denom_diag = g2 + 1e-5;
        float diag_sin2 = (4.0 * gx * gx * gy * gy) / (denom_diag * denom_diag);
        float saddle = clamp(1.0 - 1.5 * min(abs(y5 - y10), abs(y6 - y9)) / (contrast + 1e-4), 0.0, 1.0);
        float grad_gate = smoothstep01((len_g - 0.02) / 0.10);
        float w_diag = clamp(coh * diag_sin2 * saddle * edge_w * grad_gate, 0.0, 0.85);

        if (w_diag > 1e-5) {
            float tx = -gy / len_g;
            float ty = gx / len_g;
            float qx0 = 1.0 + f.x;
            float qy0 = 1.0 + f.y;
            float3 pc = lerp(lerp(p5, p6, f.x), lerp(p9, p10, f.x), f.y);
            float3 pp = sample_tex_bilinear(base_i, qx0 + 0.45 * tx, qy0 + 0.45 * ty, max_p);
            float3 pm = sample_tex_bilinear(base_i, qx0 - 0.45 * tx, qy0 - 0.45 * ty, max_p);
            float3 b_tan = 0.5 * pc + 0.25 * pp + 0.25 * pm;
            float3 b_diag = clamp(lerp(b_cubic, b_tan, 0.65), lo, hi);
            base_rgb = clamp(lerp(b_axis, b_diag, w_diag), lo, hi);
        }
    }

    if (cas_strength <= 0.0) {
        return base_rgb;
    }
    if (!ring_loaded) {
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
    float y_ring = 0.125 * (y1 + y2 + y4 + y7 + y8 + y11 + y13 + y14);
    float y_mid = 0.5 * (y_lo + y_hi);
    float y_extr = y_b < y_mid ? y_lo : y_hi;
    float y_hp = clamp(y_b + (y_b - y_ring), y_lo, y_hi);
    float y_sharp = 0.5 * y_hp + 0.5 * y_extr;
    float raw_delta = cas_strength * (y_sharp - y_b);
    float d_min = min(0.0, max(lo.r - base_rgb.r, max(lo.g - base_rgb.g, lo.b - base_rgb.b)));
    float d_max = max(0.0, min(hi.r - base_rgb.r, min(hi.g - base_rgb.g, hi.b - base_rgb.b)));
    float delta = clamp(raw_delta, d_min, d_max);
    return clamp(base_rgb + float3(delta, delta, delta), lo, hi);
}

void axis_taps(float axis_origin, float d, float j, out int i0, out int count, out float w[16]) {
    for (int k = 0; k < 16; k++) w[k] = 0.0;
    if (d <= 1.0) {
        float t = axis_origin + (j + 0.5) * d - 0.5;
        i0 = int(floor(t));
        float f = t - float(i0);
        float u = clamp((f - 0.5) / max(d, 1e-6) + 0.5, 0.0, 1.0);
        count = 2;
        w[0] = 1.0 - u;
        w[1] = u;
    } else {
        float a = axis_origin + j * d;
        float b = axis_origin + (j + 1.0) * d;
        i0 = int(floor(a));
        int i1 = max(i0, int(ceil(b)) - 1);
        count = min(16, i1 - i0 + 1);
        float sum = 0.0;
        [loop]
        for (int k = 0; k < 16; k++) {
            if (k >= count) break;
            float fi = float(i0 + k);
            float ov = max(0.0, min(b, fi + 1.0) - max(a, fi));
            w[k] = ov;
            sum += ov;
        }
        if (sum > 0.0) {
            [loop]
            for (int k = 0; k < 16; k++) {
                if (k >= count) break;
                w[k] /= sum;
            }
        } else {
            count = 1;
            w[0] = 1.0;
        }
    }
}

float4 ps_main(VSOut i) : SV_TARGET {
    int2 max_p = int2(valid_max);
    int2 out_px = int2(floor(i.pos.xy));
    if ((flags & 1u) != 0u) {
        return float4(load_px(out_px + passthrough_k, max_p), 1.0);
    }
    float2 out_f = float2(out_px);
    float2 sx0 = origin + out_f * step;
    float2 sx1 = sx0 + step;
    if (sx1.x < 0.0 || sx1.y < 0.0 || sx0.x > valid_max.x + 1.0 || sx0.y > valid_max.y + 1.0) {
        return float4(placeholder_rgb, 1.0);
    }
    if (step.x <= 1.0 && step.y <= 1.0) {
        float2 t = origin + (out_f + 0.5) * step - 0.5;
        int2 b = int2(floor(t));
        float2 f = t - float2(b);
        if ((flags & 48u) != 0u) {
            return float4(upscale_v3(b, f, step, max_p), 1.0);
        }
        float2 u = clamp((f - 0.5) / max(step, float2(1e-6, 1e-6)) + 0.5, 0.0, 1.0);
        float3 c00 = load_px(b, max_p);
        float3 c10 = load_px(b + int2(1, 0), max_p);
        float3 c01 = load_px(b + int2(0, 1), max_p);
        float3 c11 = load_px(b + int2(1, 1), max_p);
        return float4(lerp(lerp(c00, c10, u.x), lerp(c01, c11, u.x), u.y), 1.0);
    }

    int ix0, nx, iy0, ny;
    float wx[16];
    float wy[16];
    axis_taps(origin.x, step.x, out_f.x, ix0, nx, wx);
    axis_taps(origin.y, step.y, out_f.y, iy0, ny, wy);
    float d_max = max(step.x, step.y);
    float lin_blend = clamp((d_max - 1.0) / 0.25, 0.0, 1.0);
    float3 srgb_acc = float3(0.0, 0.0, 0.0);
    float3 lin_acc = float3(0.0, 0.0, 0.0);
    [loop]
    for (int dy = 0; dy < 16; dy++) {
        if (dy >= ny) break;
        float wvy = wy[dy];
        if (wvy <= 0.0) continue;
        [loop]
        for (int dx = 0; dx < 16; dx++) {
            if (dx >= nx) break;
            float wv = wx[dx] * wvy;
            if (wv <= 0.0) continue;
            float3 c = load_px(int2(ix0 + dx, iy0 + dy), max_p);
            srgb_acc += c * wv;
            lin_acc += srgb_to_lin3(c) * wv;
        }
    }
    return float4(lerp(srgb_acc, lin_to_srgb3(lin_acc), lin_blend), 1.0);
}
"#;

/// 멈춤 감시 상태(하트비트와 실제 렌더 시각을 분리해 정적 화면에서 오탐을 막는다).
#[derive(Clone, Copy, Debug)]
pub struct WatchdogState {
    pub last_heartbeat: Instant,
    pub last_present: Instant,
}

impl WatchdogState {
    pub fn new(now: Instant) -> Self {
        Self { last_heartbeat: now, last_present: now }
    }

    pub fn beat(&mut self, now: Instant) {
        self.last_heartbeat = now;
    }

    pub fn presented(&mut self, now: Instant) {
        self.last_present = now;
    }

    pub fn timed_out(&self, now: Instant, limit: Duration) -> bool {
        now.saturating_duration_since(self.last_heartbeat) > limit
    }
}

enum Cmd {
    Stop,
    ReadFrame { reply: mpsc::Sender<Option<Frame>> },
    Pause { reply: mpsc::Sender<Result<(), String>> },
    PauseSnapshot { monitor_id: u32, reply: mpsc::Sender<Option<Frame>> },
    HidePaused { reply: mpsc::Sender<()> },
    ResumeVisual { vp: ViewportF, crisp_text: bool, overlay_hwnd: isize, reply: mpsc::Sender<Result<(), String>> },
    FinishResume { vp: ViewportF, crisp_text: bool, reply: mpsc::Sender<Result<u32, String>> },
}

struct WakeEvent(HANDLE);

// SAFETY: Win32 Auto-Reset Event 핸들은 스레드 간 SetEvent/WaitForSingleObjectEx 공유가 안전하며,
// 마지막 `Arc<WakeEvent>` 소유자가 `Drop`될 때 단 1회 `CloseHandle`된다.
unsafe impl Send for WakeEvent {}
unsafe impl Sync for WakeEvent {}

impl WakeEvent {
    fn new() -> Self {
        #[link(name = "kernel32")]
        extern "system" {
            fn CreateEventW(
                lp_event_attributes: *const c_void,
                b_manual_reset: i32,
                b_initial_state: i32,
                lp_name: *const u16,
            ) -> *mut c_void;
        }
        let h = unsafe { CreateEventW(std::ptr::null(), 0, 0, std::ptr::null()) };
        Self(HANDLE(h))
    }

    fn signal(&self) {
        if !self.0.is_invalid() {
            unsafe {
                let _ = SetEvent(self.0);
            }
        }
    }

    /// 메시지 큐를 비우면서 대기하고, 이벤트 신호를 받으면 `true`를 반환한다.
    fn wait(&self, timeout_ms: u32) -> bool {
        if self.0.is_invalid() {
            let _ = pump_thread_messages();
            if timeout_ms != INFINITE {
                std::thread::sleep(Duration::from_millis(timeout_ms as u64));
            }
            return false;
        }
        let deadline = (timeout_ms != INFINITE).then(|| Instant::now() + Duration::from_millis(timeout_ms as u64));
        let _ = pump_thread_messages();
        let handles = [self.0];
        let mut empty_wakes = 0u32;
        loop {
            let rem_ms = match deadline {
                None => INFINITE,
                Some(dl) => {
                    let rem = dl.saturating_duration_since(Instant::now());
                    if rem.is_zero() {
                        return false;
                    }
                    let ms = rem.as_millis().min((INFINITE - 1) as u128) as u32;
                    ms.max(1)
                }
            };
            let flags = if empty_wakes >= 2 {
                MSG_WAIT_FOR_MULTIPLE_OBJECTS_EX_FLAGS(0)
            } else {
                MWMO_INPUTAVAILABLE
            };
            // SAFETY: HWND를 소유한 스레드에서 auto-reset 이벤트와 메시지 큐를 함께 대기하며,
            // 메시지 도착 후에는 초기 `deadline` 기준으로 잔여 시간만 재계산한다.
            let r = unsafe { MsgWaitForMultipleObjectsEx(Some(&handles), rem_ms, QS_ALLINPUT, flags) };
            if r == WAIT_OBJECT_0 || r == WAIT_TIMEOUT || r == WAIT_FAILED {
                return r == WAIT_OBJECT_0;
            }
            if pump_thread_messages() > 0 {
                empty_wakes = 0;
            } else {
                empty_wakes = empty_wakes.saturating_add(1);
            }
        }
    }
}

impl Drop for WakeEvent {
    fn drop(&mut self) {
        if !self.0.is_invalid() {
            unsafe {
                let _ = CloseHandle(self.0);
            }
            self.0 = HANDLE::default();
        }
    }
}

struct SharedState {
    window: Arc<ZoomWindow>,
    viewport: Mutex<(ViewportF, Instant)>,
    cmds: Mutex<Vec<Cmd>>,
    crisp_text: AtomicBool,
    wake: Arc<WakeEvent>,
    lost: AtomicBool,
    stop: AtomicBool,
}

impl SharedState {
    fn new(vp: ViewportF, crisp_text: bool) -> Self {
        Self {
            window: Arc::default(),
            viewport: Mutex::new((vp, Instant::now())),
            cmds: Mutex::new(Vec::new()),
            crisp_text: AtomicBool::new(crisp_text),
            wake: Arc::new(WakeEvent::new()),
            lost: AtomicBool::new(false),
            stop: AtomicBool::new(false),
        }
    }

    /// 종료 요청과 실제 표시 호출을 직렬화한다. 확인 쪽은 이 잠금을 기다리지 않는다.
    fn show(&self, presenter: &GpuPresenter, behind: isize) {
        self.window.show(presenter.hwnd.0 as isize, &self.stop, || presenter.show_behind(behind));
    }

    fn set_viewport(&self, vp: ViewportF) {
        let changed = {
            let mut g = self.viewport.lock().unwrap_or_else(|e| e.into_inner());
            let c = vp_differs(Some(g.0), vp);
            *g = (vp, Instant::now());
            c
        };
        if changed {
            self.wake.signal();
        }
    }

    fn set_crisp_text(&self, crisp: bool) {
        let prev = self.crisp_text.swap(crisp, Ordering::SeqCst);
        if prev != crisp {
            self.wake.signal();
        }
    }

    fn crisp_text(&self) -> bool {
        self.crisp_text.load(Ordering::SeqCst)
    }

    fn latest(&self) -> (ViewportF, Instant) {
        *self.viewport.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn push_cmd(&self, c: Cmd) {
        self.cmds.lock().unwrap_or_else(|e| e.into_inner()).push(c);
        self.wake.signal();
    }

    fn drain_cmds(&self) -> Vec<Cmd> {
        std::mem::take(&mut *self.cmds.lock().unwrap_or_else(|e| e.into_inner()))
    }
}

fn hr(what: &str) -> impl Fn(windows::core::Error) -> String + '_ {
    move |e| format!("{what}: {:#010x}", e.code().0)
}

fn qpc_freq() -> i64 {
    static QPC_FREQ: std::sync::atomic::AtomicI64 = std::sync::atomic::AtomicI64::new(0);
    let cached = QPC_FREQ.load(Ordering::Relaxed);
    if cached > 0 {
        return cached;
    }
    let mut f = 0i64;
    // SAFETY: QPC 주파수는 WinXP 이후 항상 성공하며 양수 상수를 돌려준다.
    let ok = unsafe { QueryPerformanceFrequency(&mut f) };
    debug_assert!(ok.is_ok());
    let freq = f.max(1);
    QPC_FREQ.store(freq, Ordering::Relaxed);
    freq
}

fn qpc_now() -> i64 {
    let mut c = 0i64;
    // SAFETY: QPC 카운터는 WinXP 이후 항상 성공한다.
    let ok = unsafe { QueryPerformanceCounter(&mut c) };
    debug_assert!(ok.is_ok());
    c
}

/// `0 = 미조회`, `1 = 미지원 확정`, `2 = 지원 확정`(일시 WinRT 오류는 캐시하지 않고 다음 세션에서 재시도).
static WGC_SUPPORTED_CACHE: AtomicU8 = AtomicU8::new(0);
/// `0 = 미조회`, `1 = 거부됨`, `2 = 허용됨`(허용은 프로세스 수명 동안 캐시해 매 진입 WinRT IPC 제거).
static BORDERLESS_CACHE: AtomicU8 = AtomicU8::new(0);

fn resolve_wgc_supported(
    cache: &AtomicU8,
    probe: impl FnOnce() -> Result<bool, ()>,
) -> bool {
    match cache.load(Ordering::Acquire) {
        1 => return false,
        2 => return true,
        _ => {}
    }
    match probe() {
        Ok(supported) => {
            cache.store(if supported { 2 } else { 1 }, Ordering::Release);
            supported
        }
        Err(()) => false,
    }
}

fn wgc_supported() -> bool {
    resolve_wgc_supported(&WGC_SUPPORTED_CACHE, || {
        GraphicsCaptureSession::IsSupported().map_err(|_| ())
    })
}

fn borderless_allowed() -> bool {
    if BORDERLESS_CACHE.load(Ordering::Acquire) == 2 {
        return true;
    }
    let allowed = match AppCapability::Create(&HSTRING::from("graphicsCaptureWithoutBorder")).and_then(|c| c.CheckAccess()) {
        Ok(s) => s.0 == 4,
        Err(_) => false,
    };
    BORDERLESS_CACHE.store(if allowed { 2 } else { 1 }, Ordering::Release);
    allowed
}

fn find_primary_hmonitor() -> Option<HMONITOR> {
    let pt = windows::Win32::Foundation::POINT { x: 0, y: 0 };
    // SAFETY: 기본 모니터 핸들 질의.
    let h = unsafe { MonitorFromPoint(pt, MONITOR_DEFAULTTOPRIMARY) };
    (!h.is_invalid()).then_some(h)
}

fn find_hmonitor(target: PhysRect) -> Option<HMONITOR> {
    struct Probe {
        target: PhysRect,
        found: Option<HMONITOR>,
    }
    unsafe extern "system" fn cb(h: HMONITOR, _dc: HDC, _r: *mut RECT, data: LPARAM) -> BOOL {
        ffi_guard!("find_hmonitor_cb", BOOL(0), {
            let state = &mut *(data.0 as *mut Probe);
            let mut info: MONITORINFO = std::mem::zeroed();
            info.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
            if GetMonitorInfoW(h, &mut info).as_bool() {
                let r = info.rcMonitor;
                if r.left == state.target.x && r.top == state.target.y && (r.right - r.left) == state.target.w && (r.bottom - r.top) == state.target.h {
                    state.found = Some(h);
                    return BOOL(0);
                }
            }
            BOOL(1)
        })
    }
    let mut probe = Probe { target, found: None };
    // SAFETY: 이 호출 동안만 `probe`를 사용한다.
    unsafe {
        let _ = EnumDisplayMonitors(None, None, Some(cb), LPARAM(&mut probe as *mut Probe as isize));
    }
    if probe.found.is_some() {
        return probe.found;
    }
    let pt = windows::Win32::Foundation::POINT {
        x: target.x + target.w / 2,
        y: target.y + target.h / 2,
    };
    // SAFETY: 좌표로 가장 가까운 모니터 핸들을 질의한다.
    let h = unsafe { MonitorFromPoint(pt, MONITOR_DEFAULTTONEAREST) };
    (!h.is_invalid()).then_some(h)
}

pub use crate::magnifier::{
    clamp_refresh_hz, refresh_period_from_hz, refresh_period_from_rational, swapchain_wait_budget_ms, RefreshCache, RefreshSource,
    RefreshTiming, REFRESH_MAX_HZ, REFRESH_MIN_HZ,
};

static REFRESH_CACHE: RefreshCache = RefreshCache::new();

/// 디스플레이 세대가 유지되는 동안 캐시된 모니터 정밀 주사 주기를 반환한다.
pub fn cached_refresh_period(monitor: PhysRect) -> RefreshTiming {
    REFRESH_CACHE.get_or_query(monitor, monitor_refresh_period)
}

/// 디스플레이 구성 변경이나 절전 복귀 시 주사율 캐시를 무효화한다.
pub fn invalidate_refresh_cache() {
    REFRESH_CACHE.invalidate();
}

fn wide_z_eq(a: &[u16], b: &[u16]) -> bool {
    let al = a.iter().position(|&c| c == 0).unwrap_or(a.len());
    let bl = b.iter().position(|&c| c == 0).unwrap_or(b.len());
    a[..al] == b[..bl]
}

fn query_display_config_timing(gdi_device: &[u16; 32]) -> Option<RefreshTiming> {
    use windows_sys::Win32::Devices::Display::{
        DisplayConfigGetDeviceInfo, GetDisplayConfigBufferSizes, QueryDisplayConfig, DISPLAYCONFIG_DEVICE_INFO_GET_SOURCE_NAME,
        DISPLAYCONFIG_DEVICE_INFO_HEADER, DISPLAYCONFIG_MODE_INFO, DISPLAYCONFIG_PATH_INFO, DISPLAYCONFIG_SOURCE_DEVICE_NAME,
        QDC_ONLY_ACTIVE_PATHS,
    };
    const ERROR_INSUFFICIENT_BUFFER: u32 = 122;
    unsafe {
        for _ in 0..3 {
            let mut path_count = 0u32;
            let mut mode_count = 0u32;
            if GetDisplayConfigBufferSizes(QDC_ONLY_ACTIVE_PATHS, &mut path_count, &mut mode_count) != 0
                || path_count == 0
                || mode_count == 0
            {
                return None;
            }
            let mut paths = vec![std::mem::zeroed::<DISPLAYCONFIG_PATH_INFO>(); path_count as usize];
            let mut modes = vec![std::mem::zeroed::<DISPLAYCONFIG_MODE_INFO>(); mode_count as usize];
            let rc = QueryDisplayConfig(
                QDC_ONLY_ACTIVE_PATHS,
                &mut path_count,
                paths.as_mut_ptr(),
                &mut mode_count,
                modes.as_mut_ptr(),
                std::ptr::null_mut(),
            );
            if rc == ERROR_INSUFFICIENT_BUFFER {
                continue;
            }
            if rc != 0 {
                return None;
            }
            paths.truncate(path_count as usize);
            for path in &paths {
                let mut src_name = DISPLAYCONFIG_SOURCE_DEVICE_NAME {
                    header: DISPLAYCONFIG_DEVICE_INFO_HEADER {
                        r#type: DISPLAYCONFIG_DEVICE_INFO_GET_SOURCE_NAME,
                        size: std::mem::size_of::<DISPLAYCONFIG_SOURCE_DEVICE_NAME>() as u32,
                        adapterId: path.sourceInfo.adapterId,
                        id: path.sourceInfo.id,
                    },
                    viewGdiDeviceName: [0u16; 32],
                };
                if DisplayConfigGetDeviceInfo(&mut src_name.header) == 0 && wide_z_eq(&src_name.viewGdiDeviceName, gdi_device) {
                    let rate = path.targetInfo.refreshRate;
                    if let Some(period) = refresh_period_from_rational(rate.Numerator, rate.Denominator) {
                        return Some(RefreshTiming {
                            period,
                            source: RefreshSource::QueryDisplayConfig {
                                num: rate.Numerator,
                                den: rate.Denominator,
                            },
                        });
                    }
                }
            }
            return None;
        }
        None
    }
}

/// 지정 모니터의 정밀 주사 주기(`QueryDisplayConfig` 분수 주사율 우선, 실패 시 `EnumDisplaySettingsW` 폴백)를 반환한다.
pub fn monitor_refresh_period(monitor: PhysRect) -> RefreshTiming {
    let fallback = RefreshTiming {
        period: Duration::from_nanos(16_666_667),
        source: RefreshSource::Default,
    };
    let Some(hm) = find_hmonitor(monitor) else {
        return fallback;
    };
    unsafe {
        let mut info: windows_sys::Win32::Graphics::Gdi::MONITORINFOEXW = std::mem::zeroed();
        info.monitorInfo.cbSize = std::mem::size_of::<windows_sys::Win32::Graphics::Gdi::MONITORINFOEXW>() as u32;
        if windows_sys::Win32::Graphics::Gdi::GetMonitorInfoW(hm.0 as _, &mut info as *mut _ as *mut _) == 0 {
            return fallback;
        }
        if let Some(qdc) = query_display_config_timing(&info.szDevice) {
            return qdc;
        }
        let mut dm: windows_sys::Win32::Graphics::Gdi::DEVMODEW = std::mem::zeroed();
        dm.dmSize = std::mem::size_of::<windows_sys::Win32::Graphics::Gdi::DEVMODEW>() as u16;
        if windows_sys::Win32::Graphics::Gdi::EnumDisplaySettingsW(
            info.szDevice.as_ptr(),
            windows_sys::Win32::Graphics::Gdi::ENUM_CURRENT_SETTINGS,
            &mut dm,
        ) == 0
        {
            return fallback;
        }
        let hz = clamp_refresh_hz(dm.dmDisplayFrequency);
        RefreshTiming {
            period: refresh_period_from_hz(hz),
            source: RefreshSource::DevMode { hz },
        }
    }
}

/// 지정 모니터의 현재 주사율(Hz)을 조회한다. 조회 실패 시 60을 돌려준다.
pub fn monitor_refresh_hz(monitor: PhysRect) -> u32 {
    let Some(hm) = find_hmonitor(monitor) else {
        return 60;
    };
    unsafe {
        let mut info: windows_sys::Win32::Graphics::Gdi::MONITORINFOEXW = std::mem::zeroed();
        info.monitorInfo.cbSize = std::mem::size_of::<windows_sys::Win32::Graphics::Gdi::MONITORINFOEXW>() as u32;
        if windows_sys::Win32::Graphics::Gdi::GetMonitorInfoW(hm.0 as _, &mut info as *mut _ as *mut _) == 0 {
            return 60;
        }
        let mut dm: windows_sys::Win32::Graphics::Gdi::DEVMODEW = std::mem::zeroed();
        dm.dmSize = std::mem::size_of::<windows_sys::Win32::Graphics::Gdi::DEVMODEW>() as u16;
        if windows_sys::Win32::Graphics::Gdi::EnumDisplaySettingsW(
            info.szDevice.as_ptr(),
            windows_sys::Win32::Graphics::Gdi::ENUM_CURRENT_SETTINGS,
            &mut dm,
        ) == 0
        {
            return 60;
        }
        clamp_refresh_hz(dm.dmDisplayFrequency)
    }
}

unsafe extern "system" fn wgc_host_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    // SAFETY: 기본 창 절차.
    ffi_guard!("wgc_host_proc", unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }, {
        unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
    })
}

struct RoGuard(bool);

impl Drop for RoGuard {
    fn drop(&mut self) {
        if self.0 {
            // SAFETY: 이 스레드에서 성공적으로 연 RoInitialize와 1:1 짝을 이룬다(WinRT 객체 해제 뒤 실행).
            unsafe { RoUninitialize() };
        }
    }
}

struct HostInitGuard {
    hwnd: Option<HWND>,
    waitable: Option<HANDLE>,
}

impl Drop for HostInitGuard {
    fn drop(&mut self) {
        if let Some(h) = self.waitable.take().filter(|h| !h.is_invalid()) {
            unsafe {
                let _ = CloseHandle(h);
            }
        }
        if let Some(hwnd) = self.hwnd.take() {
            crate::events::record_capture_excluded(hwnd.0 as isize, false);
            unsafe {
                let _ = DestroyWindow(hwnd);
            }
        }
    }
}

struct StagingSurface {
    w: u32,
    h: u32,
    format: DXGI_FORMAT,
    tex: ID3D11Texture2D,
}

/// WGC·DXGI 백엔드가 공용으로 쓰는 D3D11 DirectComposition 렌더·프레젠트 표면 + Shader v3 파이프라인.
struct GpuPresenter {
    monitor: PhysRect,
    adapter_luid: Option<i64>,
    device: ID3D11Device,
    context: ID3D11DeviceContext,
    winrt_device: Option<IDirect3DDevice>,
    swapchain: IDXGISwapChain2,
    waitable: HANDLE,
    rtv: Option<ID3D11RenderTargetView>,
    vs: ID3D11VertexShader,
    ps: ID3D11PixelShader,
    cb: Option<ID3D11Buffer>,
    dcomp_device: Option<IDCompositionDevice>,
    dcomp_target: Option<IDCompositionTarget>,
    dcomp_visual: Option<IDCompositionVisual>,
    buf_w: u32,
    buf_h: u32,
    buffers_full: bool,
    hwnd: HWND,
    cached: Option<CachedSurface>,
    staging: Option<StagingSurface>,
}

impl GpuPresenter {
    fn create(monitor: PhysRect, device: ID3D11Device, context: ID3D11DeviceContext) -> Result<Self, String> {
        let inst: HMODULE = unsafe { GetModuleHandleW(None) }.map_err(hr("GetModuleHandleW"))?;
        let wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(wgc_host_proc),
            hInstance: inst.into(),
            // 심층 방어: 어느 경로로 커서가 평가되더라도 워커 스레드 초기값 IDC_WAIT가 노출되지 않게 한다.
            hCursor: unsafe { LoadCursorW(None, IDC_ARROW) }.unwrap_or_default(),
            lpszClassName: WGC_CLASS,
            ..Default::default()
        };
        unsafe { RegisterClassExW(&wc) };

        let mw = monitor.w.max(1) as u32;
        let mh = monitor.h.max(1) as u32;
        // SAFETY: 숨긴(비활성·GDI 리디렉션리스·레이어드 클릭통과·최상위) DirectComposition 호스트 창 생성.
        let hwnd = unsafe {
            CreateWindowExW(
                WS_EX_TOPMOST | WS_EX_NOREDIRECTIONBITMAP | WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
                WGC_CLASS,
                windows::core::w!("screen-ink gpu magnifier"),
                WS_POPUP,
                monitor.x,
                monitor.y,
                monitor.w.max(1),
                monitor.h.max(1),
                None,
                None,
                Some(inst.into()),
                None,
            )
        }
        .map_err(hr("CreateWindowExW"))?;
        let mut guard = HostInitGuard { hwnd: Some(hwnd), waitable: None };

        // 혼합 DPI 1:1 물리 픽셀 및 1.0× 0-LSB 패스스루 보장을 위해 PMv2 문맥을 검증한다.
        let dpi_ctx = unsafe { GetWindowDpiAwarenessContext(hwnd) };
        if !unsafe { AreDpiAwarenessContextsEqual(dpi_ctx, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2).as_bool() } {
            log::warn!("gpu presenter window is not Per-Monitor v2 DPI aware");
        }

        // WS_EX_LAYERED 창 표시 계약 가드(WS_EX_NOREDIRECTIONBITMAP 창이므로 GDI 리디렉션 비트맵 할당 없음).
        unsafe { SetLayeredWindowAttributes(hwnd, COLORREF(0), 255, LWA_ALPHA) }.map_err(hr("SetLayeredWindowAttributes"))?;

        // 무한 거울 방지: 창을 보이기 전에 반드시 WDA_EXCLUDEFROMCAPTURE 검증
        unsafe { SetWindowDisplayAffinity(hwnd, WDA_EXCLUDEFROMCAPTURE) }.map_err(hr("WDA_EXCLUDEFROMCAPTURE failed"))?;
        crate::events::record_capture_excluded(hwnd.0 as isize, true);

        let adapter_luid = adapter_luid_of_device(&device);
        let dxgi_dev: IDXGIDevice = device.cast().map_err(hr("IDXGIDevice"))?;
        let adapter: IDXGIAdapter = unsafe { dxgi_dev.GetAdapter() }.map_err(hr("GetAdapter"))?;
        let factory: IDXGIFactory2 = unsafe { adapter.GetParent() }.map_err(hr("GetParent"))?;
        let sc_desc = DXGI_SWAP_CHAIN_DESC1 {
            Width: mw,
            Height: mh,
            Format: DXGI_FORMAT_B8G8R8A8_UNORM,
            Stereo: BOOL(0),
            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
            BufferCount: 2,
            Scaling: DXGI_SCALING_STRETCH,
            SwapEffect: DXGI_SWAP_EFFECT_FLIP_DISCARD,
            AlphaMode: DXGI_ALPHA_MODE_IGNORE,
            Flags: DXGI_SWAP_CHAIN_FLAG_FRAME_LATENCY_WAITABLE_OBJECT.0 as u32,
        };
        let sc1: IDXGISwapChain1 =
            unsafe { factory.CreateSwapChainForComposition(&device, &sc_desc, None) }.map_err(hr("CreateSwapChainForComposition"))?;
        let swapchain: IDXGISwapChain2 = sc1.cast().map_err(hr("IDXGISwapChain2"))?;
        unsafe { swapchain.SetMaximumFrameLatency(1) }.map_err(hr("SetMaximumFrameLatency"))?;
        let waitable = unsafe { swapchain.GetFrameLatencyWaitableObject() };
        guard.waitable = Some(waitable);

        let backbuf: ID3D11Texture2D = unsafe { swapchain.GetBuffer(0) }.map_err(hr("GetBuffer"))?;
        let mut rtv = None;
        unsafe { device.CreateRenderTargetView(&backbuf, None, Some(&mut rtv)) }.map_err(hr("CreateRenderTargetView"))?;
        let rtv = rtv.ok_or("RTV missing")?;

        let (vs_bytes, ps_bytes, shader_ms) = cached_shader_blobs_timed()?;
        let mut vs = None;
        let mut ps = None;
        unsafe {
            device
                .CreateVertexShader(vs_bytes, None, Some(&mut vs))
                .map_err(hr("CreateVertexShader"))?;
            device
                .CreatePixelShader(ps_bytes, None, Some(&mut ps))
                .map_err(hr("CreatePixelShader"))?;
        }
        let vs = vs.ok_or("vs missing")?;
        let ps = ps.ok_or("ps missing")?;

        let cb_desc = D3D11_BUFFER_DESC {
            ByteWidth: std::mem::size_of::<ZoomShaderUniforms>() as u32,
            Usage: D3D11_USAGE_DYNAMIC,
            BindFlags: D3D11_BIND_CONSTANT_BUFFER.0 as u32,
            CPUAccessFlags: D3D11_CPU_ACCESS_WRITE.0 as u32,
            MiscFlags: 0,
            StructureByteStride: 0,
        };
        let mut cb = None;
        unsafe { device.CreateBuffer(&cb_desc, None, Some(&mut cb)) }.map_err(hr("CreateBuffer"))?;
        let cb = cb.ok_or("cb missing")?;

        let dcomp_device: IDCompositionDevice = unsafe { DCompositionCreateDevice(&dxgi_dev) }.map_err(hr("DCompositionCreateDevice"))?;
        let dcomp_target = unsafe { dcomp_device.CreateTargetForHwnd(hwnd, true) }.map_err(hr("CreateTargetForHwnd"))?;
        let dcomp_visual = unsafe { dcomp_device.CreateVisual() }.map_err(hr("CreateVisual"))?;
        unsafe {
            dcomp_visual.SetContent(&swapchain).map_err(hr("dcomp SetContent"))?;
            dcomp_target.SetRoot(&dcomp_visual).map_err(hr("dcomp SetRoot"))?;
            if let Err(e) = dcomp_device.Commit().and_then(|()| dcomp_device.WaitForCommitCompletion()) {
                let _ = dcomp_target.SetRoot(None);
                let _ = dcomp_device.Commit();
                return Err(hr("dcomp Commit")(e));
            }
        }

        guard.waitable = None;
        guard.hwnd = None;
        log::debug!("gpu presenter created (shader={shader_ms:.1}ms, buf={mw}x{mh})");

        Ok(Self {
            monitor,
            adapter_luid,
            device,
            context,
            winrt_device: None,
            swapchain,
            waitable,
            rtv: Some(rtv),
            vs,
            ps,
            cb: Some(cb),
            dcomp_device: Some(dcomp_device),
            dcomp_target: Some(dcomp_target),
            dcomp_visual: Some(dcomp_visual),
            buf_w: mw,
            buf_h: mh,
            buffers_full: mw > 1 || mh > 1,
            hwnd,
            cached: None,
            staging: None,
        })
    }

    fn is_device_healthy(&self) -> bool {
        if unsafe { self.device.GetDeviceRemovedReason() }.is_err() {
            return false;
        }
        match self.dcomp_device.as_ref() {
            Some(dcomp) => unsafe { dcomp.CheckDeviceState() }.is_ok_and(|valid| valid.as_bool()),
            None => false,
        }
    }

    fn winrt_device(&mut self) -> Result<IDirect3DDevice, String> {
        if let Some(ref d) = self.winrt_device {
            return Ok(d.clone());
        }
        let dxgi_dev: IDXGIDevice = self.device.cast().map_err(hr("IDXGIDevice"))?;
        let winrt: IDirect3DDevice = unsafe { CreateDirect3D11DeviceFromDXGIDevice(&dxgi_dev) }
            .map_err(hr("CreateDirect3D11DeviceFromDXGIDevice"))?
            .cast()
            .map_err(hr("IDirect3DDevice"))?;
        self.winrt_device = Some(winrt.clone());
        Ok(winrt)
    }

    fn resize_swapchain(&mut self, w: u32, h: u32) -> Result<(), String> {
        if self.buf_w == w && self.buf_h == h && self.rtv.is_some() {
            return Ok(());
        }
        unsafe {
            self.context.OMSetRenderTargets(None, None);
        }
        self.rtv = None;
        unsafe {
            self.context.Flush();
            self.swapchain
                .ResizeBuffers(2, w, h, DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_SWAP_CHAIN_FLAG_FRAME_LATENCY_WAITABLE_OBJECT)
                .map_err(hr("ResizeBuffers"))?;
            let backbuf: ID3D11Texture2D = self.swapchain.GetBuffer(0).map_err(hr("GetBuffer(resize)"))?;
            let mut rtv = None;
            self.device
                .CreateRenderTargetView(&backbuf, None, Some(&mut rtv))
                .map_err(hr("CreateRenderTargetView(resize)"))?;
            self.rtv = Some(rtv.ok_or("RTV missing after resize")?);
        }
        self.buf_w = w;
        self.buf_h = h;
        Ok(())
    }

    /// 유휴 웜 대기 중 풀해상도 백버퍼 VRAM을 1×1로 축소 회수한다(모니터 슬롯 키는 유지).
    fn shrink_buffers(&mut self) -> Result<(), String> {
        if !self.buffers_full {
            return Ok(());
        }
        self.hide();
        self.clear_session_surfaces();
        self.resize_swapchain(1, 1)?;
        self.buffers_full = false;
        Ok(())
    }

    /// 축소된 1×1 백버퍼를 현재 대상 모니터 해상도로 복원한다.
    fn ensure_full_buffers(&mut self) -> Result<(), String> {
        let mw = self.monitor.w.max(1) as u32;
        let mh = self.monitor.h.max(1) as u32;
        self.resize_swapchain(mw, mh)?;
        self.buffers_full = mw > 1 || mh > 1;
        Ok(())
    }

    /// 같은 GPU 어댑터의 다른 모니터(또는 1×1 프리워밍 표면)에 맞춰 창 위치·스왑체인 크기만 재조정한다.
    fn reconfigure(&mut self, monitor: PhysRect) -> Result<(), String> {
        if self.monitor == monitor {
            return self.ensure_full_buffers();
        }
        let mw = monitor.w.max(1) as u32;
        let mh = monitor.h.max(1) as u32;
        unsafe {
            let _ = ShowWindow(self.hwnd, SW_HIDE);
            SetWindowPos(
                self.hwnd,
                Some(HWND_TOPMOST),
                monitor.x,
                monitor.y,
                monitor.w.max(1),
                monitor.h.max(1),
                SWP_NOACTIVATE | SWP_NOZORDER,
            )
            .map_err(hr("SetWindowPos(reconfigure)"))?;
        }
        self.resize_swapchain(mw, mh)?;
        self.monitor = monitor;
        self.buffers_full = mw > 1 || mh > 1;
        Ok(())
    }

    fn wait_swapchain(&self, timeout_ms: u32) -> bool {
        if self.waitable.is_invalid() {
            return true;
        }
        unsafe { WaitForSingleObjectEx(self.waitable, timeout_ms, false) == WAIT_OBJECT_0 }
    }

    fn render(&self, vp: ViewportF, out_w: u32, out_h: u32, crisp_text: bool, sync_interval: u32) -> Result<(), windows::core::Error> {
        let (Some(ref surf), Some(ref cb)) = (&self.cached, &self.cb) else {
            return Ok(());
        };
        if self.rtv.is_none() {
            return Ok(());
        }
        let mw = self.monitor.w.max(1) as u32;
        let mh = self.monitor.h.max(1) as u32;
        let uniforms = build_win_shader_uniforms_v3(vp, (surf.w, surf.h), (surf.w, surf.h), (out_w, out_h), (mw, mh), surf.is_hdr(), crisp_text);
        unsafe {
            let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
            self.context.Map(cb, 0, D3D11_MAP_WRITE_DISCARD, 0, Some(&mut mapped))?;
            std::ptr::copy_nonoverlapping(&uniforms as *const ZoomShaderUniforms, mapped.pData as *mut ZoomShaderUniforms, 1);
            self.context.Unmap(cb, 0);

            let vp_d3d = D3D11_VIEWPORT {
                TopLeftX: 0.0,
                TopLeftY: 0.0,
                Width: out_w as f32,
                Height: out_h as f32,
                MinDepth: 0.0,
                MaxDepth: 1.0,
            };
            let srvs = [Some(surf.srv.clone())];
            self.context.OMSetRenderTargets(Some(std::slice::from_ref(&self.rtv)), None);
            self.context.RSSetViewports(Some(&[vp_d3d]));
            self.context.IASetPrimitiveTopology(D3D11_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
            self.context.VSSetShader(&self.vs, None);
            self.context.PSSetShader(&self.ps, None);
            self.context.PSSetShaderResources(0, Some(&srvs));
            self.context.PSSetConstantBuffers(0, Some(std::slice::from_ref(&self.cb)));
            self.context.Draw(3, 0);
            self.swapchain.Present(sync_interval, DXGI_PRESENT(0)).ok()?;
        }
        Ok(())
    }

    fn read_original_frame(&mut self, monitor_id_hint: u32) -> Option<Frame> {
        let (w, h, format, tex) = {
            let c = self.cached.as_ref()?;
            (c.w, c.h, c.format, c.tex.clone())
        };
        let need_new = self
            .staging
            .as_ref()
            .map_or(true, |s| s.w != w || s.h != h || s.format != format);
        if need_new {
            let desc = D3D11_TEXTURE2D_DESC {
                Width: w,
                Height: h,
                MipLevels: 1,
                ArraySize: 1,
                Format: format,
                SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                Usage: D3D11_USAGE_STAGING,
                BindFlags: 0,
                CPUAccessFlags: D3D11_CPU_ACCESS_READ.0 as u32,
                MiscFlags: 0,
            };
            let mut st = None;
            unsafe { self.device.CreateTexture2D(&desc, None, Some(&mut st)) }.ok()?;
            self.staging = Some(StagingSurface { w, h, format, tex: st? });
        }
        let staging = self.staging.as_ref()?.tex.clone();
        let mut out = vec![0u8; (w as usize) * (h as usize) * 4];
        unsafe {
            self.context.CopyResource(&staging, &tex);
            let mut m = D3D11_MAPPED_SUBRESOURCE::default();
            self.context.Map(&staging, 0, D3D11_MAP_READ, 0, Some(&mut m)).ok()?;
            let row_bytes = (w as usize) * 4;
            if format == DXGI_FORMAT_R16G16B16A16_FLOAT {
                let src_row_bytes = (w as usize) * 8;
                for y in 0..(h as usize) {
                    let src = std::slice::from_raw_parts((m.pData as *const u8).add(y * m.RowPitch as usize), src_row_bytes);
                    let dst = &mut out[y * row_bytes..(y + 1) * row_bytes];
                    for (px_in, px_out) in src.chunks_exact(8).zip(dst.chunks_exact_mut(4)) {
                        let r = zoom_policy::f16_to_f32(u16::from_le_bytes([px_in[0], px_in[1]]));
                        let g = zoom_policy::f16_to_f32(u16::from_le_bytes([px_in[2], px_in[3]]));
                        let b = zoom_policy::f16_to_f32(u16::from_le_bytes([px_in[4], px_in[5]]));
                        let rgb = zoom_policy::hdr_scrgb_to_srgb_u8(r, g, b);
                        px_out[0] = rgb[2];
                        px_out[1] = rgb[1];
                        px_out[2] = rgb[0];
                        px_out[3] = 255;
                    }
                }
            } else {
                for y in 0..(h as usize) {
                    let src = std::slice::from_raw_parts((m.pData as *const u8).add(y * m.RowPitch as usize), row_bytes);
                    let dst = &mut out[y * row_bytes..(y + 1) * row_bytes];
                    dst.copy_from_slice(src);
                    for px in dst.chunks_exact_mut(4) {
                        px[3] = 255;
                    }
                }
            }
            self.context.Unmap(&staging, 0);
        }
        Some(Frame {
            monitor_id: monitor_id_hint,
            width: w,
            height: h,
            bgra: Arc::new(out),
        })
    }

    #[cfg(test)]
    fn show(&self) {
        self.show_behind(0);
    }

    fn show_behind(&self, overlay_hwnd: isize) {
        unsafe {
            let after = if overlay_hwnd != 0 { HWND(overlay_hwnd as *mut c_void) } else { HWND_TOPMOST };
            let _ = SetWindowPos(
                self.hwnd,
                Some(after),
                self.monitor.x,
                self.monitor.y,
                self.monitor.w.max(1),
                self.monitor.h.max(1),
                SWP_NOACTIVATE | SWP_SHOWWINDOW | SWP_NOMOVE | SWP_NOSIZE,
            );
        }
    }

    fn hide(&self) {
        unsafe {
            let _ = ShowWindow(self.hwnd, SW_HIDE);
            let _ = DwmFlush();
        }
    }

    fn cleanup(&mut self) {
        self.cached = None;
        self.staging = None;
        self.winrt_device = None;
        if self.rtv.is_some() || self.dcomp_device.is_some() || !self.hwnd.0.is_null() {
            unsafe {
                self.context.OMSetRenderTargets(None, None);
                self.context.PSSetShaderResources(0, Some(&[None]));
                self.context.Flush();
            }
        }
        self.rtv = None;
        self.cb = None;
        // DestroyWindow 호출 전 반드시 DirectComposition 트리를 분리·커밋·해제한다.
        if let Some(ref target) = self.dcomp_target {
            if let Err(e) = unsafe { target.SetRoot(None) } {
                log::debug!("dcomp SetRoot(None) failed during cleanup: {e}");
            }
        }
        if let Some(ref dev) = self.dcomp_device {
            if let Err(e) = unsafe { dev.Commit() } {
                log::debug!("dcomp Commit() failed during cleanup: {e}");
            }
        }
        self.dcomp_visual = None;
        self.dcomp_target = None;
        self.dcomp_device = None;
        unsafe {
            if !self.waitable.is_invalid() {
                let _ = CloseHandle(self.waitable);
                self.waitable = HANDLE::default();
            }
            if !self.hwnd.is_invalid() && !self.hwnd.0.is_null() {
                crate::events::record_capture_excluded(self.hwnd.0 as isize, false);
                let _ = DestroyWindow(self.hwnd);
                self.hwnd = HWND::default();
            }
        }
    }

    fn clear_session_surfaces(&mut self) {
        self.cached = None;
        self.staging = None;
        // PS 슬롯 0 SRV를 언바인딩·Flush해 4K(~33MB) CachedSurface VRAM을 세션 종료 즉시 회수한다.
        unsafe {
            self.context.PSSetShaderResources(0, Some(&[None]));
            self.context.Flush();
        }
    }

    fn close(mut self) {
        self.cleanup();
    }
}

impl Drop for GpuPresenter {
    fn drop(&mut self) {
        self.cleanup();
    }
}

struct WgcCaptureSession {
    winrt: IDirect3DDevice,
    item: GraphicsCaptureItem,
    closed_token: i64,
    closed: Arc<AtomicBool>,
    pool: Direct3D11CaptureFramePool,
    frame_arrived_token: i64,
    pool_size: windows::Graphics::SizeInt32,
    session: GraphicsCaptureSession,
}

struct WgcSessionGuard {
    item: Option<(GraphicsCaptureItem, i64)>,
    pool_arrived: Option<(Direct3D11CaptureFramePool, i64)>,
    pool: Option<Direct3D11CaptureFramePool>,
    session: Option<GraphicsCaptureSession>,
}

impl Drop for WgcSessionGuard {
    fn drop(&mut self) {
        if let Some((item, tok)) = self.item.take() {
            let _ = item.RemoveClosed(tok);
        }
        if let Some((pool, tok)) = self.pool_arrived.take() {
            let _ = pool.RemoveFrameArrived(tok);
        }
        if let Some(s) = self.session.take() {
            let _ = s.Close();
        }
        if let Some(p) = self.pool.take() {
            let _ = p.Close();
        }
    }
}

impl WgcCaptureSession {
    fn open(monitor: PhysRect, winrt: IDirect3DDevice, wake: Arc<WakeEvent>) -> Result<Self, String> {
        if !wgc_supported() {
            return Err("wgc capture unsupported".into());
        }
        if !borderless_allowed() {
            return Err("wgc borderless denied".into());
        }
        let hmon = find_hmonitor(monitor).ok_or("hmonitor not found")?;

        let mut guard = WgcSessionGuard {
            item: None,
            pool_arrived: None,
            pool: None,
            session: None,
        };

        let interop = windows::core::factory::<GraphicsCaptureItem, IGraphicsCaptureItemInterop>().map_err(hr("interop"))?;
        let item: GraphicsCaptureItem = unsafe { interop.CreateForMonitor(hmon) }.map_err(hr("CreateForMonitor"))?;
        let closed = Arc::new(AtomicBool::new(false));
        let closed_flag = closed.clone();
        let closed_wake = wake.clone();
        let closed_token = item
            .Closed(&TypedEventHandler::<GraphicsCaptureItem, IInspectable>::new(move |_, _| {
                closed_flag.store(true, Ordering::SeqCst);
                closed_wake.signal();
                Ok(())
            }))
            .map_err(hr("GraphicsCaptureItem::Closed"))?;
        guard.item = Some((item.clone(), closed_token));
        let size = item.Size().map_err(hr("Size"))?;
        let pool = Direct3D11CaptureFramePool::CreateFreeThreaded(&winrt, DirectXPixelFormat::B8G8R8A8UIntNormalized, 2, size).map_err(hr("FramePool"))?;
        guard.pool = Some(pool.clone());
        let arrived_wake = wake;
        let frame_arrived_token = pool
            .FrameArrived(&TypedEventHandler::<Direct3D11CaptureFramePool, IInspectable>::new(move |_, _| {
                arrived_wake.signal();
                Ok(())
            }))
            .map_err(hr("FrameArrived"))?;
        guard.pool_arrived = Some((pool.clone(), frame_arrived_token));
        let session = pool.CreateCaptureSession(&item).map_err(hr("Session"))?;
        guard.session = Some(session.clone());
        session.SetIsBorderRequired(false).map_err(hr("SetIsBorderRequired"))?;
        if let Err(e) = session.SetIsCursorCaptureEnabled(false) {
            log::warn!("wgc SetIsCursorCaptureEnabled(false) failed: {:#010x}", e.code().0);
        }
        session.StartCapture().map_err(hr("StartCapture"))?;

        guard.item = None;
        guard.pool_arrived = None;
        guard.session = None;
        guard.pool = None;

        Ok(Self {
            winrt,
            item,
            closed_token,
            closed,
            pool,
            frame_arrived_token,
            pool_size: size,
            session,
        })
    }

    fn drain_latest_frame(&mut self, presenter: &mut GpuPresenter, min_ts_100ns: i64, qpf: i64, last_ts: &mut Option<(i64, i64)>) -> Result<bool, String> {
        let mut latest: Option<(Direct3D11CaptureFrame, i64)> = None;
        loop {
            match self.pool.TryGetNextFrame() {
                Ok(f) => {
                    let ts = f.SystemRelativeTime().map(|t| t.Duration).unwrap_or(0);
                    *last_ts = Some((ts, qpc_to_100ns(qpc_now(), qpf)));
                    if min_ts_100ns > 0 && !wgc_frame_is_fresh(ts, min_ts_100ns) {
                        let _ = f.Close();
                        continue;
                    }
                    if let Some((prev, _)) = latest.replace((f, ts)) {
                        let _ = prev.Close();
                    }
                }
                Err(e) if e.code().0 == 0 => break,
                Err(e) => {
                    if let Some((prev, _)) = latest {
                        let _ = prev.Close();
                    }
                    return Err(format!("TryGetNextFrame: {:#010x}", e.code().0));
                }
            }
        }
        let Some((frame, _)) = latest else {
            return Ok(false);
        };
        let cs_res = Self::copy_frame(presenter, &frame);
        let _ = frame.Close();
        let (cs, copied) = cs_res?;
        if cs.Width > 0 && cs.Height > 0 && (cs.Width != self.pool_size.Width || cs.Height != self.pool_size.Height) {
            self.pool
                .Recreate(&self.winrt, DirectXPixelFormat::B8G8R8A8UIntNormalized, 2, cs)
                .map_err(hr("FramePool::Recreate"))?;
            self.pool_size = cs;
        }
        Ok(copied)
    }

    fn copy_frame(presenter: &mut GpuPresenter, frame: &Direct3D11CaptureFrame) -> Result<(windows::Graphics::SizeInt32, bool), String> {
        let cs = frame.ContentSize().map_err(hr("ContentSize"))?;
        let surface = frame.Surface().map_err(hr("Surface"))?;
        let access: IDirect3DDxgiInterfaceAccess = surface.cast().map_err(hr("cast"))?;
        let src: ID3D11Texture2D = unsafe { access.GetInterface() }.map_err(hr("GetInterface"))?;
        let mut desc = D3D11_TEXTURE2D_DESC::default();
        unsafe { src.GetDesc(&mut desc) };
        let cw = (cs.Width.max(0) as u32).min(desc.Width);
        let ch = (cs.Height.max(0) as u32).min(desc.Height);
        if cw == 0 || ch == 0 {
            return Ok((cs, false));
        }
        CachedSurface::ensure(&mut presenter.cached, &presenter.device, cw, ch, DXGI_FORMAT_B8G8R8A8_UNORM)?;
        let Some(ref dst) = presenter.cached else { return Ok((cs, false)) };
        let bx = D3D11_BOX { left: 0, top: 0, front: 0, right: cw, bottom: ch, back: 1 };
        unsafe {
            presenter.context.CopySubresourceRegion(&dst.tex, 0, 0, 0, 0, &src, 0, Some(&bx));
        }
        Ok((cs, true))
    }

    fn close(self) {
        let _ = self.item.RemoveClosed(self.closed_token);
        let _ = self.pool.RemoveFrameArrived(self.frame_arrived_token);
        let _ = self.session.Close();
        let _ = self.pool.Close();
        drop(self.winrt);
    }
}

struct DxgiPipeline {
    presenter: GpuPresenter,
    dupl: DxgiDuplicator,
}

impl DxgiPipeline {
    fn create(monitor: PhysRect) -> Result<Self, String> {
        let hmon = find_hmonitor(monitor).ok_or("hmonitor not found")?;
        let mon_dev = create_device_for_monitor(hmon)?;
        let (output, desc) = mon_dev.output.ok_or_else(|| "dxgi matching output not found".to_string())?;
        let dupl = DxgiDuplicator::create(mon_dev.device.clone(), mon_dev.context.clone(), output, desc)?;
        let presenter = GpuPresenter::create(monitor, mon_dev.device, mon_dev.context)?;
        Ok(Self { presenter, dupl })
    }

    fn close(self) {
        drop(self.dupl);
        self.presenter.close();
    }

    fn hide_and_close(self) {
        self.presenter.hide();
        self.close();
    }
}

type ShaderBlobs = Result<(Vec<u8>, Vec<u8>), String>;
static SHADER_BLOBS: OnceLock<ShaderBlobs> = OnceLock::new();

fn cached_shader_blobs_timed() -> Result<(&'static [u8], &'static [u8], f64), String> {
    let t = Instant::now();
    let res = SHADER_BLOBS.get_or_init(|| {
        let vs_blob = compile_shader("vs_main", "vs_5_0")?;
        let ps_blob = compile_shader("ps_main", "ps_5_0")?;
        Ok((blob_bytes(&vs_blob).to_vec(), blob_bytes(&ps_blob).to_vec()))
    });
    match res {
        Ok((vs, ps)) => Ok((vs.as_slice(), ps.as_slice(), t.elapsed().as_secs_f64() * 1000.0)),
        Err(e) => Err(e.clone()),
    }
}

/// 앱 시작 시 백그라운드에서 HLSL SM5 셰이더를 1회 사전 컴파일해 첫 `Alt+2` 진입 지연을 없앤다.
pub fn prewarm_shader_blobs() {
    if SHADER_BLOBS.get().is_some() {
        return;
    }
    let _ = std::thread::Builder::new().name("ink-shader-prewarm".into()).spawn(|| {
        let t = Instant::now();
        match cached_shader_blobs_timed() {
            Ok((vs, ps, _)) => log::debug!("hlsl shader v3 prewarmed ({:.1}ms, vs={}B, ps={}B)", t.elapsed().as_secs_f64() * 1000.0, vs.len(), ps.len()),
            Err(e) => log::warn!("hlsl shader prewarm failed: {e}"),
        }
    });
}

fn compile_shader(entry: &str, target: &str) -> Result<windows::Win32::Graphics::Direct3D::ID3DBlob, String> {
    let mut blob = None;
    let mut errs = None;
    let entry_c = std::ffi::CString::new(entry).unwrap();
    let target_c = std::ffi::CString::new(target).unwrap();
    // SAFETY: 정적 HLSL 바이트와 null 종료 문자열.
    let res = unsafe {
        D3DCompile(
            HLSL_SHADER.as_ptr() as *const c_void,
            HLSL_SHADER.len(),
            PCSTR::null(),
            None,
            None,
            PCSTR(entry_c.as_ptr() as *const u8),
            PCSTR(target_c.as_ptr() as *const u8),
            D3DCOMPILE_OPTIMIZATION_LEVEL3,
            0,
            &mut blob,
            Some(&mut errs),
        )
    };
    if let Err(e) = res {
        let msg = errs
            .map(|b| String::from_utf8_lossy(blob_bytes(&b)).into_owned())
            .unwrap_or_else(|| format!("{:#010x}", e.code().0));
        return Err(format!("D3DCompile({entry}): {msg}"));
    }
    blob.ok_or_else(|| "shader blob missing".into())
}

fn blob_bytes(b: &windows::Win32::Graphics::Direct3D::ID3DBlob) -> &[u8] {
    // SAFETY: ID3DBlob은 생성 동안 버퍼 포인터와 크기가 유효하다.
    unsafe { std::slice::from_raw_parts(b.GetBufferPointer() as *const u8, b.GetBufferSize()) }
}

fn pump_thread_messages() -> u32 {
    let mut msg = MSG::default();
    let mut count = 0u32;
    // SAFETY: 현재 스레드 창 메시지 펌프.
    unsafe {
        while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
            count = count.saturating_add(1);
        }
    }
    count
}

fn vp_differs(rendered_vp: Option<ViewportF>, vp: ViewportF) -> bool {
    rendered_vp.map_or(true, |prev| {
        (prev.ox - vp.ox).abs() > 1e-4 || (prev.oy - vp.oy).abs() > 1e-4 || (prev.scale - vp.scale).abs() > 1e-5
    })
}

fn is_device_lost(e: &windows::core::Error) -> bool {
    e.code() == DXGI_ERROR_DEVICE_REMOVED || e.code() == DXGI_ERROR_DEVICE_RESET
}

/// 시간 초과 뒤에도 같은 작업자의 숨김 응답을 다시 기다릴 수 있다.
#[derive(Default)]
enum GpuHide {
    #[default]
    Done,
    Waiting { window: Arc<ZoomWindow>, reply: mpsc::Receiver<()>, deadline: Instant },
}

impl GpuHide {
    fn waiting(window: Arc<ZoomWindow>, reply: mpsc::Receiver<()>) -> Self {
        Self::Waiting {
            window,
            reply,
            deadline: Instant::now() + crate::magnifier::SHOW_TIMEOUT,
        }
    }

    fn confirm(&mut self, budget: Duration) -> Result<(), String> {
        self.confirm_with(budget, || {
            // 작업자가 DwmFlush까지 응답하지 못한 경우에도 메인 대기는 두 프레임으로 제한한다.
            std::thread::sleep(Duration::from_nanos(1_000_000_000u64.div_ceil(crate::magnifier::REFRESH_MIN_HZ as u64)) * 2);
            Ok(())
        })
    }

    fn confirm_with(
        &mut self,
        budget: Duration,
        flush: impl FnOnce() -> windows::core::Result<()>,
    ) -> Result<(), String> {
        let Self::Waiting {
            window,
            reply,
            deadline,
        } = self
        else {
            return Ok(());
        };
        let remaining = deadline.saturating_duration_since(Instant::now());
        match reply.recv_timeout(budget.min(remaining)) {
            Ok(()) => {} // 작업자가 숨김·합성을 마쳤다.
            Err(e) => {
                let expired = Instant::now() >= *deadline;
                let can_check = e == mpsc::RecvTimeoutError::Disconnected || expired;
                if !can_check || !window.hidden() {
                    if expired { window.request_hide(); }
                    return Err(format!("{}: GPU hide unconfirmed: {e}", ink_app::ZOOM_HIDE_PENDING));
                }
                if let Err(e) = flush() {
                    log::debug!("GPU window hidden, composition wait failed: {e}");
                }
            }
        }
        *self = Self::Done;
        Ok(())
    }

    fn stopping(window: Arc<ZoomWindow>, reply: mpsc::Receiver<()>) -> Self {
        let mut hide = Self::waiting(window.clone(), reply);
        if hide.confirm(Duration::from_millis(50)).is_err() {
            window.request_hide();
        }
        hide
    }
}

struct GpuWorkerLive {
    shared: Arc<SharedState>,
    hide_rx: mpsc::Receiver<()>,
    done_rx: mpsc::Receiver<()>,
    join: Option<JoinHandle<()>>,
    label: &'static str,
}

impl GpuWorkerLive {
    fn start(
        hide: &mut GpuHide,
        label: &'static str,
        thread_name: &'static str,
        vp: ViewportF,
        crisp_text: bool,
        spawn: impl FnOnce(Arc<SharedState>, mpsc::Sender<Result<(), String>>, mpsc::Sender<()>, mpsc::Sender<()>) + Send + 'static,
    ) -> Result<Self, String> {
        let shared = Arc::new(SharedState::new(vp, crisp_text));
        let (init_tx, init_rx) = mpsc::channel::<Result<(), String>>();
        let (hide_tx, hide_rx) = mpsc::channel::<()>();
        let (done_tx, done_rx) = mpsc::channel::<()>();
        let s = shared.clone();
        let join = std::thread::Builder::new()
            .name(thread_name.into())
            .spawn(move || spawn(s, init_tx, hide_tx, done_tx))
            .map_err(|e| format!("{label} thread: {e}"))?;
        match init_rx.recv_timeout(FIRST_FRAME_WAIT + CMD_WAIT) {
            Ok(Ok(())) => Ok(Self {
                shared,
                hide_rx,
                done_rx,
                join: Some(join),
                label,
            }),
            Ok(Err(e)) => {
                shared.stop.store(true, Ordering::SeqCst);
                shared.wake.signal();
                if join.is_finished() { let _ = join.join(); }
                Err(e)
            }
            Err(_) => {
                shared.stop.store(true, Ordering::SeqCst);
                shared.push_cmd(Cmd::Stop);
                *hide = GpuHide::stopping(shared.window.clone(), hide_rx);
                drop(join);
                Err(format!("{label} start timed out"))
            }
        }
    }

    fn update_frame(&self, vp: ViewportF, crisp_text: bool) -> Result<(), String> {
        if self.shared.lost.load(Ordering::SeqCst) {
            return Err(format!("{} lost", self.label));
        }
        self.shared.set_crisp_text(crisp_text);
        self.shared.set_viewport(vp);
        Ok(())
    }

    fn original_frame(&self) -> Option<Frame> {
        if self.shared.lost.load(Ordering::SeqCst) {
            return None;
        }
        let (tx, rx) = mpsc::channel();
        self.shared.push_cmd(Cmd::ReadFrame { reply: tx });
        rx.recv_timeout(READBACK_WAIT).ok().flatten()
    }

    fn pause(&self) -> Result<(), String> {
        if self.shared.lost.load(Ordering::SeqCst) {
            return Err(format!("{} lost", self.label));
        }
        let (tx, rx) = mpsc::channel();
        self.shared.push_cmd(Cmd::Pause { reply: tx });
        rx.recv_timeout(CMD_WAIT).map_err(|_| format!("{} pause timed out", self.label))?
    }

    fn pause_snapshot(&self, monitor_id: u32) -> (Option<Frame>, Result<(), String>) {
        if self.shared.lost.load(Ordering::SeqCst) {
            return (None, Err(format!("{} lost", self.label)));
        }
        let (tx, rx) = mpsc::channel();
        self.shared.push_cmd(Cmd::PauseSnapshot { monitor_id, reply: tx });
        match rx.recv_timeout(CMD_WAIT) {
            Ok(frame) => (frame, Ok(())),
            Err(_) => (None, Err(format!("{} pause_snapshot timed out", self.label))),
        }
    }

    fn request_hide(&self) -> GpuHide {
        let (tx, rx) = mpsc::channel();
        self.shared.push_cmd(Cmd::HidePaused { reply: tx });
        GpuHide::waiting(self.shared.window.clone(), rx)
    }

    fn resume_visual(&self, vp: ViewportF, crisp_text: bool, overlay_hwnd: isize) -> Result<(), String> {
        if self.shared.lost.load(Ordering::SeqCst) {
            return Err(format!("{} lost", self.label));
        }
        let (tx, rx) = mpsc::channel();
        self.shared.push_cmd(Cmd::ResumeVisual { vp, crisp_text, overlay_hwnd, reply: tx });
        rx.recv_timeout(CMD_WAIT).map_err(|_| format!("{} resume visual timed out", self.label))?
    }

    fn finish_resume(&self, vp: ViewportF, crisp_text: bool) -> Result<u32, String> {
        if self.shared.lost.load(Ordering::SeqCst) {
            return Err(format!("{} lost", self.label));
        }
        let (tx, rx) = mpsc::channel();
        self.shared.push_cmd(Cmd::FinishResume { vp, crisp_text, reply: tx });
        rx.recv_timeout(CMD_WAIT).map_err(|_| format!("{} finish resume timed out", self.label))?
    }

    fn stop(mut self) -> GpuHide {
        self.shared.stop.store(true, Ordering::SeqCst);
        self.shared.push_cmd(Cmd::Stop);
        let hide = GpuHide::stopping(self.shared.window.clone(), self.hide_rx);
        if let Some(j) = self.join.take() {
            if self.done_rx.recv_timeout(Duration::from_millis(50)).is_ok() && j.is_finished() {
                let _ = j.join();
            } else {
                let _ = std::thread::Builder::new().name("ink-gpu-cleanup".into()).spawn(move || {
                    let _ = j.join();
                });
            }
        }
        hide
    }
}

enum WgcHostCmd {
    Prewarm,
    Start {
        monitor: PhysRect,
        vp: ViewportF,
        shared: Arc<SharedState>,
        init_tx: mpsc::Sender<Result<(), String>>,
        hide_tx: mpsc::Sender<()>,
        done_tx: mpsc::Sender<()>,
    },
    Shutdown,
}

struct WgcWarmHost {
    host_tx: mpsc::Sender<WgcHostCmd>,
    host_wake: Arc<WakeEvent>,
    join: Option<JoinHandle<()>>,
}

impl WgcWarmHost {
    fn spawn() -> Result<Self, String> {
        let (host_tx, host_rx) = mpsc::channel::<WgcHostCmd>();
        let host_wake = Arc::new(WakeEvent::new());
        let wake_worker = host_wake.clone();
        let join = std::thread::Builder::new()
            .name("ink-wgc-magnifier".into())
            .spawn(move || run_wgc_host_loop(host_rx, wake_worker))
            .map_err(|e| format!("wgc magnifier thread: {e}"))?;
        Ok(Self {
            host_tx,
            host_wake,
            join: Some(join),
        })
    }

    fn shutdown(mut self) {
        let _ = self.host_tx.send(WgcHostCmd::Shutdown);
        self.host_wake.signal();
        if let Some(j) = self.join.take() {
            let _ = std::thread::Builder::new().name("ink-wgc-shutdown".into()).spawn(move || {
                let _ = j.join();
            });
        }
    }
}

impl Drop for WgcWarmHost {
    fn drop(&mut self) {
        let _ = self.host_tx.send(WgcHostCmd::Shutdown);
        self.host_wake.signal();
        if let Some(j) = self.join.take() {
            let _ = std::thread::Builder::new().name("ink-wgc-shutdown".into()).spawn(move || {
                let _ = j.join();
            });
        }
    }
}

struct WgcActiveHandle {
    shared: Arc<SharedState>,
    hide_rx: mpsc::Receiver<()>,
    done_rx: mpsc::Receiver<()>,
}

/// WGC + D3D11 Shader v3 돋보기(동일 어댑터 Warm `GpuPresenter` 재사용, 세션 종료 시 WGC 캡처 즉시 해제).
pub struct WgcMagnifier {
    hide: GpuHide,
    host: Option<WgcWarmHost>,
    live: Option<WgcActiveHandle>,
}

impl Default for WgcMagnifier {
    fn default() -> Self {
        Self::new()
    }
}

impl WgcMagnifier {
    pub fn new() -> Self {
        Self { host: None, live: None, hide: GpuHide::Done }
    }

    pub fn is_active(&self) -> bool {
        self.live.is_some()
    }

    pub fn is_lost(&self) -> bool {
        self.live.as_ref().is_some_and(|l| l.shared.lost.load(Ordering::SeqCst))
    }

    /// 앱 시작 직후 비차단으로 WGC 영속 워커·D3D11 장치·1×1 숨김 스왑체인·WinRT 장치를 예열한다.
    pub fn prewarm(&mut self) {
        if self.live.is_some() {
            return;
        }
        if self.host.is_none() {
            match WgcWarmHost::spawn() {
                Ok(h) => self.host = Some(h),
                Err(e) => {
                    log::debug!("wgc prewarm host spawn skipped: {e}");
                    return;
                }
            }
        }
        if let Some(host) = self.host.as_ref() {
            let _ = host.host_tx.send(WgcHostCmd::Prewarm);
            host.host_wake.signal();
        }
    }

    pub fn release_warm(&mut self) {
        self.stop();
        if let Some(h) = self.host.take() {
            h.shutdown();
        }
    }

    pub fn start_with(&mut self, monitor: PhysRect, vp: ViewportF, crisp_text: bool) -> Result<(), String> {
        self.stop();
        self.hide.confirm(Duration::from_millis(200)).inspect_err(|e| log::warn!("WGC zoom start: {e}"))?;
        if monitor.is_empty() {
            return Err("empty monitor".into());
        }
        if self.host.is_none() {
            self.host = Some(WgcWarmHost::spawn()?);
        }
        let shared = Arc::new(SharedState::new(vp, crisp_text));
        let make_cmd = |init_tx, hide_tx, done_tx| WgcHostCmd::Start {
            monitor,
            vp,
            shared: shared.clone(),
            init_tx,
            hide_tx,
            done_tx,
        };
        let send_to = |host: &WgcWarmHost, cmd| {
            let ok = host.host_tx.send(cmd).is_ok();
            host.host_wake.signal();
            ok
        };

        let (mut init_tx, mut init_rx) = mpsc::channel::<Result<(), String>>();
        let (mut hide_tx, mut hide_rx) = mpsc::channel::<()>();
        let (mut done_tx, mut done_rx) = mpsc::channel::<()>();
        let sent = self
            .host
            .as_ref()
            .is_some_and(|host| send_to(host, make_cmd(init_tx, hide_tx, done_tx)));
        if !sent {
            // NEW-06: 기존 웜 호스트 스레드가 종료됐으면 새로 띄운 웜 호스트를 유지하고 즉시 Start를 재전송한다.
            let new_host = WgcWarmHost::spawn()?;
            (init_tx, init_rx) = mpsc::channel();
            (hide_tx, hide_rx) = mpsc::channel();
            (done_tx, done_rx) = mpsc::channel();
            let resent = send_to(&new_host, make_cmd(init_tx, hide_tx, done_tx));
            self.host = Some(new_host);
            if !resent {
                return Err("wgc warm worker start resend failed".into());
            }
        }

        match init_rx.recv_timeout(FIRST_FRAME_WAIT + CMD_WAIT) {
            Ok(Ok(())) => {
                self.live = Some(WgcActiveHandle {
                    shared,
                    hide_rx,
                    done_rx,
                });
                Ok(())
            }
            Ok(Err(e)) => {
                shared.stop.store(true, Ordering::SeqCst);
                shared.wake.signal();
                if done_rx.recv_timeout(Duration::from_millis(200)).is_err() {
                    self.host = None;
                }
                Err(e)
            }
            Err(_) => {
                shared.stop.store(true, Ordering::SeqCst);
                shared.push_cmd(Cmd::Stop);
                self.hide = GpuHide::stopping(shared.window.clone(), hide_rx);
                if let Some(h) = self.host.take() {
                    h.shutdown();
                }
                Err("wgc magnifier start timed out".into())
            }
        }
    }

    pub fn update_vp(&mut self, vp: ViewportF, crisp_text: bool) -> Result<(), String> {
        let Some(live) = &self.live else {
            return Err("wgc magnifier not active".into());
        };
        if live.shared.lost.load(Ordering::SeqCst) {
            self.stop();
            return Err("wgc magnifier lost".into());
        }
        live.shared.set_crisp_text(crisp_text);
        live.shared.set_viewport(vp);
        Ok(())
    }

    pub fn original_frame(&self) -> Option<Frame> {
        let live = self.live.as_ref()?;
        if live.shared.lost.load(Ordering::SeqCst) {
            return None;
        }
        let (tx, rx) = mpsc::channel();
        live.shared.push_cmd(Cmd::ReadFrame { reply: tx });
        rx.recv_timeout(READBACK_WAIT).ok().flatten()
    }

    pub fn pause(&mut self) -> Result<(), String> {
        let live = self.live.as_ref().ok_or("wgc magnifier not active")?;
        if live.shared.lost.load(Ordering::SeqCst) {
            return Err("wgc magnifier lost".into());
        }
        let (tx, rx) = mpsc::channel();
        live.shared.push_cmd(Cmd::Pause { reply: tx });
        rx.recv_timeout(CMD_WAIT).map_err(|_| "wgc magnifier pause timed out".to_string())?
    }

    pub fn pause_snapshot(&mut self, monitor_id: u32) -> (Option<Frame>, Result<(), String>) {
        let Some(live) = self.live.as_ref() else {
            return (None, Err("wgc magnifier not active".into()));
        };
        if live.shared.lost.load(Ordering::SeqCst) {
            return (None, Err("wgc magnifier lost".into()));
        }
        let (tx, rx) = mpsc::channel();
        live.shared.push_cmd(Cmd::PauseSnapshot { monitor_id, reply: tx });
        match rx.recv_timeout(CMD_WAIT) {
            Ok(frame) => (frame, Ok(())),
            Err(_) => (None, Err("wgc magnifier pause_snapshot timed out".into())),
        }
    }

    pub fn hide_paused(&mut self) {
        if let Some(live) = &self.live {
            let (tx, rx) = mpsc::channel();
            live.shared.push_cmd(Cmd::HidePaused { reply: tx });
            self.hide = GpuHide::waiting(live.shared.window.clone(), rx);
        }
    }

    pub fn resume_visual(&mut self, vp: ViewportF, crisp_text: bool, overlay_hwnd: isize) -> Result<(), String> {
        let live = self.live.as_ref().ok_or("wgc magnifier not active")?;
        if live.shared.lost.load(Ordering::SeqCst) {
            return Err("wgc magnifier lost".into());
        }
        let (tx, rx) = mpsc::channel();
        live.shared.push_cmd(Cmd::ResumeVisual { vp, crisp_text, overlay_hwnd, reply: tx });
        rx.recv_timeout(CMD_WAIT).map_err(|_| "wgc magnifier resume visual timed out".to_string())?
    }

    pub fn finish_resume(&mut self, vp: ViewportF, crisp_text: bool) -> Result<u32, String> {
        let live = self.live.as_ref().ok_or("wgc magnifier not active")?;
        if live.shared.lost.load(Ordering::SeqCst) {
            return Err("wgc magnifier lost".into());
        }
        let (tx, rx) = mpsc::channel();
        live.shared.push_cmd(Cmd::FinishResume { vp, crisp_text, reply: tx });
        rx.recv_timeout(CMD_WAIT).map_err(|_| "wgc magnifier finish resume timed out".to_string())?
    }

    pub fn stop(&mut self) {
        if let Some(live) = self.live.take() {
            live.shared.stop.store(true, Ordering::SeqCst);
            live.shared.push_cmd(Cmd::Stop);
            self.hide = GpuHide::stopping(live.shared.window.clone(), live.hide_rx);
            if live.done_rx.recv_timeout(Duration::from_millis(200)).is_err() {
                if let Some(h) = self.host.take() {
                    h.shutdown();
                }
            }
        }
    }
}

impl Drop for WgcMagnifier {
    fn drop(&mut self) {
        self.release_warm();
    }
}

/// DXGI OutputDuplication + D3D11 Shader v3 돋보기(WGC borderless 거부 환경 폴백).
pub struct DxgiMagnifier {
    hide: GpuHide,
    live: Option<GpuWorkerLive>,
}

impl Default for DxgiMagnifier {
    fn default() -> Self {
        Self::new()
    }
}

impl DxgiMagnifier {
    pub fn new() -> Self {
        Self { live: None, hide: GpuHide::Done }
    }

    pub fn is_lost(&self) -> bool {
        self.live.as_ref().is_some_and(|l| l.shared.lost.load(Ordering::SeqCst))
    }

    pub fn start_with(&mut self, monitor: PhysRect, vp: ViewportF, crisp_text: bool) -> Result<(), String> {
        self.stop();
        self.hide.confirm(Duration::from_millis(200)).inspect_err(|e| log::warn!("DXGI zoom start: {e}"))?;
        if monitor.is_empty() {
            return Err("empty monitor".into());
        }
        let live = GpuWorkerLive::start(&mut self.hide, "dxgi magnifier", "ink-dxgi-magnifier", vp, crisp_text, move |s, init_tx, hide_tx, done_tx| {
            run_dxgi_worker(monitor, vp, s, init_tx, hide_tx, done_tx);
        })?;
        self.live = Some(live);
        Ok(())
    }

    pub fn update_vp(&mut self, vp: ViewportF, crisp_text: bool) -> Result<(), String> {
        let Some(live) = &self.live else {
            return Err("dxgi magnifier not active".into());
        };
        if let Err(e) = live.update_frame(vp, crisp_text) {
            self.stop();
            return Err(e);
        }
        Ok(())
    }

    pub fn original_frame(&self) -> Option<Frame> {
        self.live.as_ref()?.original_frame()
    }

    pub fn pause(&mut self) -> Result<(), String> {
        self.live.as_ref().ok_or("dxgi magnifier not active")?.pause()
    }

    pub fn pause_snapshot(&mut self, monitor_id: u32) -> (Option<Frame>, Result<(), String>) {
        let Some(live) = self.live.as_ref() else {
            return (None, Err("dxgi magnifier not active".into()));
        };
        live.pause_snapshot(monitor_id)
    }

    pub fn hide_paused(&mut self) {
        if let Some(live) = &self.live {
            self.hide = live.request_hide();
        }
    }

    pub fn resume_visual(&mut self, vp: ViewportF, crisp_text: bool, overlay_hwnd: isize) -> Result<(), String> {
        self.live.as_ref().ok_or("dxgi magnifier not active")?.resume_visual(vp, crisp_text, overlay_hwnd)
    }

    pub fn finish_resume(&mut self, vp: ViewportF, crisp_text: bool) -> Result<u32, String> {
        self.live.as_ref().ok_or("dxgi magnifier not active")?.finish_resume(vp, crisp_text)
    }

    pub fn stop(&mut self) {
        if let Some(live) = self.live.take() {
            self.hide = live.stop();
        }
    }
}

impl Drop for DxgiMagnifier {
    fn drop(&mut self) {
        self.stop();
    }
}

fn run_wgc_host_loop(host_rx: mpsc::Receiver<WgcHostCmd>, host_wake: Arc<WakeEvent>) {
    // SAFETY: 영속 워커 스레드 시작 시 1회 DPI 문맥·WinRT 아파트를 초기화하고,
    // `cached_presenter`가 모두 drop된 뒤 `_ro`가 drop되어 WinRT 수명을 맞춘다.
    let _ro = unsafe {
        if SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2).is_invalid() {
            log::warn!("wgc warm worker SetThreadDpiAwarenessContext(PMv2) failed");
        }
        match RoInitialize(RO_INIT_MULTITHREADED) {
            Ok(()) => RoGuard(true),
            Err(e) if e.code() == RPC_E_CHANGED_MODE => RoGuard(false),
            Err(e) => {
                log::warn!("wgc warm worker RoInitialize failed: {:#010x}", e.code().0);
                return;
            }
        }
    };
    let mut warm_presenter: Option<(PhysRect, GpuPresenter)> = None;
    let mut shrink_deadline: Option<Instant> = None;
    loop {
        match host_rx.try_recv() {
            Ok(WgcHostCmd::Prewarm) => {
                if warm_presenter.is_none() {
                    let t_pw = Instant::now();
                    let supported = wgc_supported();
                    let borderless = borderless_allowed();
                    if supported && borderless {
                        if let Some(hmon) = find_primary_hmonitor() {
                            if let Ok(mon_dev) = create_device_for_monitor(hmon) {
                                let stub = PhysRect::new(0, 0, 1, 1);
                                if let Ok(mut p) = GpuPresenter::create(stub, mon_dev.device, mon_dev.context) {
                                    let _ = p.winrt_device();
                                    log::debug!(
                                        "wgc presenter prewarmed ({:.1}ms, luid={:?})",
                                        t_pw.elapsed().as_secs_f64() * 1000.0,
                                        p.adapter_luid
                                    );
                                    warm_presenter = Some((stub, p));
                                }
                            }
                        }
                    }
                }
            }
            Ok(WgcHostCmd::Start {
                monitor,
                vp,
                shared,
                init_tx,
                hide_tx,
                done_tx,
            }) => {
                shrink_deadline = None;
                run_wgc_session(&mut warm_presenter, monitor, vp, shared, init_tx, hide_tx, done_tx);
                if warm_presenter.as_ref().is_some_and(|(_, p)| p.buffers_full) {
                    shrink_deadline = Some(Instant::now() + WARM_SHRINK_GRACE);
                }
            }
            Ok(WgcHostCmd::Shutdown) => break,
            Err(mpsc::TryRecvError::Disconnected) => break,
            Err(mpsc::TryRecvError::Empty) => {
                let wait_ms = match shrink_deadline {
                    Some(dl) => {
                        let rem = dl.saturating_duration_since(Instant::now());
                        if rem.is_zero() {
                            shrink_deadline = None;
                            if let Some((mon, mut p)) = warm_presenter.take() {
                                if let Err(e) = p.shrink_buffers() {
                                    log::debug!("wgc warm shrink failed, dropping presenter: {e}");
                                    p.close();
                                } else {
                                    warm_presenter = Some((mon, p));
                                }
                            }
                            INFINITE
                        } else {
                            (rem.as_millis().min((INFINITE - 1) as u128) as u32).max(1)
                        }
                    }
                    None => INFINITE,
                };
                host_wake.wait(wait_ms);
            }
        }
    }
    drop(warm_presenter);
}

fn run_wgc_session(
    warm_slot: &mut Option<(PhysRect, GpuPresenter)>,
    monitor: PhysRect,
    initial_vp: ViewportF,
    shared: Arc<SharedState>,
    init_tx: mpsc::Sender<Result<(), String>>,
    hide_tx: mpsc::Sender<()>,
    done_tx: mpsc::Sender<()>,
) {
    let t_start = Instant::now();
    let mut warm_reused = false;
    let mut adapter_ms = 0.0f64;
    let mut presenter_ms = 0.0f64;
    let mut shader_ms = 0.0f64;

    let target_hmon = find_hmonitor(monitor);
    let target_luid = target_hmon.and_then(adapter_luid_for_monitor);
    let reused = match warm_slot.take() {
        Some((_, p)) if !p.is_device_healthy() => {
            log::debug!("wgc warm presenter device unhealthy/lost, recreating");
            p.close();
            None
        }
        Some((prev_mon, mut p)) if prev_mon == monitor => {
            let t_pr = Instant::now();
            match p.ensure_full_buffers() {
                Ok(()) => {
                    presenter_ms = t_pr.elapsed().as_secs_f64() * 1000.0;
                    p.clear_session_surfaces();
                    Some(p)
                }
                Err(e) => {
                    log::debug!("wgc warm presenter ensure_full_buffers failed, recreating: {e}");
                    p.close();
                    None
                }
            }
        }
        Some((_, mut p)) if target_luid.is_some() && p.adapter_luid == target_luid => {
            let t_pr = Instant::now();
            match p.reconfigure(monitor) {
                Ok(()) => {
                    presenter_ms = t_pr.elapsed().as_secs_f64() * 1000.0;
                    p.clear_session_surfaces();
                    Some(p)
                }
                Err(e) => {
                    log::debug!("wgc warm presenter reconfigure failed, recreating: {e}");
                    p.close();
                    None
                }
            }
        }
        other => {
            drop(other);
            None
        }
    };
    let mut presenter = if let Some(p) = reused {
        warm_reused = true;
        p
    } else {
        let t_ad = Instant::now();
        let hmon = match target_hmon {
            Some(h) => h,
            None => {
                let _ = init_tx.send(Err("hmonitor not found".into()));
                let _ = hide_tx.send(());
                let _ = done_tx.send(());
                return;
            }
        };
        let mon_dev = match create_device_for_monitor(hmon) {
            Ok(d) => d,
            Err(e) => {
                let _ = init_tx.send(Err(e));
                let _ = hide_tx.send(());
                let _ = done_tx.send(());
                return;
            }
        };
        adapter_ms = t_ad.elapsed().as_secs_f64() * 1000.0;
        let t_sh = Instant::now();
        if cached_shader_blobs_timed().is_ok() {
            shader_ms = t_sh.elapsed().as_secs_f64() * 1000.0;
        }
        let t_pr = Instant::now();
        let p = match GpuPresenter::create(monitor, mon_dev.device, mon_dev.context) {
            Ok(p) => p,
            Err(e) => {
                let _ = init_tx.send(Err(e));
                let _ = hide_tx.send(());
                let _ = done_tx.send(());
                return;
            }
        };
        presenter_ms = t_pr.elapsed().as_secs_f64() * 1000.0;
        p
    };

    let t_cap = Instant::now();
    let winrt = match presenter.winrt_device() {
        Ok(d) => d,
        Err(e) => {
            presenter.close();
            let _ = init_tx.send(Err(e));
            let _ = hide_tx.send(());
            let _ = done_tx.send(());
            return;
        }
    };
    let mut cap = match WgcCaptureSession::open(monitor, winrt, shared.wake.clone()) {
        Ok(c) => c,
        Err(e) => {
            presenter.close();
            let _ = init_tx.send(Err(e));
            let _ = hide_tx.send(());
            let _ = done_tx.send(());
            return;
        }
    };
    let capture_init_ms = t_cap.elapsed().as_secs_f64() * 1000.0;

    let qpf = qpc_freq();
    let mut last_frame_ts: Option<(i64, i64)> = None;
    let t_first = Instant::now();
    let deadline = t_first + FIRST_FRAME_WAIT;
    let mut got_first = false;
    while Instant::now() < deadline && !shared.stop.load(Ordering::SeqCst) {
        match cap.drain_latest_frame(&mut presenter, 0, qpf, &mut last_frame_ts) {
            Ok(true) => {
                got_first = true;
                break;
            }
            Ok(false) => {
                shared.wake.wait(4);
            }
            Err(e) => {
                presenter.hide();
                cap.close();
                presenter.close();
                let _ = init_tx.send(Err(e));
                let _ = hide_tx.send(());
                let _ = done_tx.send(());
                return;
            }
        }
    }
    let first_frame_ms = t_first.elapsed().as_secs_f64() * 1000.0;
    if !got_first {
        presenter.hide();
        cap.close();
        presenter.close();
        let _ = init_tx.send(Err("wgc first frame timed out".into()));
        let _ = hide_tx.send(());
        let _ = done_tx.send(());
        return;
    }

    let out_w = monitor.w.max(1) as u32;
    let out_h = monitor.h.max(1) as u32;
    let swapchain_wait_ms = swapchain_wait_budget_ms(cached_refresh_period(monitor).period);
    let t_present = Instant::now();
    if !presenter.wait_swapchain(swapchain_wait_ms) {
        presenter.hide();
        cap.close();
        presenter.close();
        let _ = init_tx.send(Err("wgc swapchain wait timed out".into()));
        let _ = hide_tx.send(());
        let _ = done_tx.send(());
        return;
    }
    let init_crisp = shared.crisp_text();
    if let Err(e) = presenter.render(initial_vp, out_w, out_h, init_crisp, 0) {
        presenter.hide();
        cap.close();
        presenter.close();
        let _ = init_tx.send(Err(format!("wgc initial render failed: {:#010x}", e.code().0)));
        let _ = hide_tx.send(());
        let _ = done_tx.send(());
        return;
    }
    shared.show(&presenter, 0);
    let present_ms = t_present.elapsed().as_secs_f64() * 1000.0;
    log::info!(
        "wgc zoom start (warm={warm_reused}, adapter={adapter_ms:.1}ms, shader={shader_ms:.1}ms, presenter={presenter_ms:.1}ms, capture={capture_init_ms:.1}ms, first={first_frame_ms:.1}ms, present={present_ms:.1}ms, total={:.1}ms)",
        t_start.elapsed().as_secs_f64() * 1000.0
    );
    let _ = init_tx.send(Ok(()));

    let mut rendered_vp: Option<ViewportF> = Some(initial_vp);
    let mut rendered_crisp = init_crisp;
    let mut pending_present = false;
    let mut resume_floor: Option<(i64, Instant)> = None;
    let mut paused = false;
    let mut wgc_frames_total = 1u64;
    let mut wgc_presents_total = 1u64;
    let mut wgc_frames_1x = u64::from((initial_vp.scale - 1.0).abs() <= 1e-4);
    let mut wgc_presents_1x = wgc_frames_1x;
    'worker: loop {
        if shared.stop.load(Ordering::SeqCst) || cap.closed.load(Ordering::SeqCst) {
            if cap.closed.load(Ordering::SeqCst) && !shared.stop.load(Ordering::SeqCst) {
                log::warn!("wgc magnifier capture item closed");
                shared.lost.store(true, Ordering::SeqCst);
            }
            break;
        }
        pump_thread_messages();
        for cmd in shared.drain_cmds() {
            match cmd {
                Cmd::Stop => break 'worker,
                Cmd::ReadFrame { reply } => {
                    let _ = reply.send(presenter.read_original_frame(0));
                }
                Cmd::Pause { reply } => {
                    sync_presenter_before_pause(
                        paused,
                        &shared,
                        &mut presenter,
                        out_w,
                        out_h,
                        swapchain_wait_ms,
                        &mut rendered_vp,
                        &mut rendered_crisp,
                        &mut pending_present,
                    );
                    paused = true;
                    let _ = reply.send(Ok(()));
                }
                Cmd::PauseSnapshot { monitor_id, reply } => {
                    sync_presenter_before_pause(
                        paused,
                        &shared,
                        &mut presenter,
                        out_w,
                        out_h,
                        swapchain_wait_ms,
                        &mut rendered_vp,
                        &mut rendered_crisp,
                        &mut pending_present,
                    );
                    paused = true;
                    let _ = reply.send(presenter.read_original_frame(monitor_id));
                }
                Cmd::HidePaused { reply } => {
                    presenter.hide();
                    let _ = reply.send(());
                }
                Cmd::ResumeVisual { vp, crisp_text, overlay_hwnd, reply } => {
                    shared.set_crisp_text(crisp_text);
                    shared.set_viewport(vp);
                    let _ = presenter.wait_swapchain(swapchain_wait_ms);
                    let res = match presenter.render(vp, out_w, out_h, crisp_text, 0) {
                        Ok(()) => {
                            rendered_vp = Some(vp);
                            rendered_crisp = crisp_text;
                            pending_present = false;
                            shared.show(&presenter, overlay_hwnd);
                            Ok(())
                        }
                        Err(e) => {
                            if is_device_lost(&e) {
                                log::warn!("wgc resume device lost: {:#010x}", e.code().0);
                                shared.lost.store(true, Ordering::SeqCst);
                            }
                            Err(format!("wgc resume render failed: {:#010x}", e.code().0))
                        }
                    };
                    let _ = reply.send(res);
                }
                Cmd::FinishResume { vp, crisp_text, reply } => {
                    unsafe {
                        let _ = DwmFlush();
                    }
                    let mut drained = 0u32;
                    while let Ok(f) = cap.pool.TryGetNextFrame() {
                        let ts = f.SystemRelativeTime().map(|t| t.Duration).unwrap_or(0);
                        last_frame_ts = Some((ts, qpc_to_100ns(qpc_now(), qpf)));
                        let _ = f.Close();
                        drained += 1;
                    }
                    let floor = compute_wgc_resume_floor(last_frame_ts, qpc_to_100ns(qpc_now(), qpf));
                    resume_floor = Some((floor, Instant::now() + RESUME_FRESH_DEADLINE));
                    shared.set_crisp_text(crisp_text);
                    shared.set_viewport(vp);
                    shared.show(&presenter, 0);
                    paused = false;
                    let _ = reply.send(Ok(drained));
                }
            }
        }

        if paused {
            shared.wake.wait(PAUSED_WAKE_MS);
            continue;
        }

        let (vp, heartbeat) = shared.latest();
        let crisp = shared.crisp_text();
        if heartbeat.elapsed() > WATCHDOG {
            log::warn!("wgc magnifier watchdog: no heartbeat for {} ms", heartbeat.elapsed().as_millis());
            shared.lost.store(true, Ordering::SeqCst);
            break;
        }

        let min_ts = match resume_floor {
            Some((floor, dl)) if Instant::now() < dl => floor,
            Some(_) => {
                resume_floor = None;
                0
            }
            None => 0,
        };
        let new_tex = match cap.drain_latest_frame(&mut presenter, min_ts, qpf, &mut last_frame_ts) {
            Ok(changed) => {
                if changed {
                    resume_floor = None;
                    wgc_frames_total += 1;
                    if (vp.scale - 1.0).abs() <= 1e-4 {
                        wgc_frames_1x += 1;
                    }
                }
                changed
            }
            Err(e) => {
                log::warn!("wgc magnifier frame error: {e}");
                shared.lost.store(true, Ordering::SeqCst);
                break;
            }
        };
        let vp_changed = vp_differs(rendered_vp, vp) || crisp != rendered_crisp;
        pending_present = update_pending_present(pending_present, new_tex, vp_changed, false);

        if pending_present {
            if !presenter.wait_swapchain(swapchain_wait_ms) {
                continue;
            }
            let min_ts_post = match resume_floor {
                Some((floor, dl)) if Instant::now() < dl => floor,
                Some(_) => {
                    resume_floor = None;
                    0
                }
                None => 0,
            };
            match cap.drain_latest_frame(&mut presenter, min_ts_post, qpf, &mut last_frame_ts) {
                Ok(true) => {
                    resume_floor = None;
                    wgc_frames_total += 1;
                    if (vp.scale - 1.0).abs() <= 1e-4 {
                        wgc_frames_1x += 1;
                    }
                }
                Ok(false) => {}
                Err(e) => {
                    log::warn!("wgc magnifier frame error: {e}");
                    shared.lost.store(true, Ordering::SeqCst);
                    break;
                }
            }
            let (vp, _) = shared.latest();
            let crisp = shared.crisp_text();
            match presenter.render(vp, out_w, out_h, crisp, 1) {
                Ok(()) => {
                    rendered_vp = Some(vp);
                    rendered_crisp = crisp;
                    pending_present = update_pending_present(pending_present, false, false, true);
                    wgc_presents_total += 1;
                    if (vp.scale - 1.0).abs() <= 1e-4 {
                        wgc_presents_1x += 1;
                    }
                }
                Err(e) if is_device_lost(&e) => {
                    log::warn!("wgc magnifier device lost: {:#010x}", e.code().0);
                    shared.lost.store(true, Ordering::SeqCst);
                    break;
                }
                Err(e) => {
                    log::warn!("wgc magnifier present failed: {:#010x}", e.code().0);
                }
            }
        } else {
            shared.wake.wait(IDLE_WAKE_MS);
        }
    }

    presenter.hide();
    let _ = hide_tx.send(());
    log::debug!(
        "wgc zoom stats: frames_total={wgc_frames_total}, presents_total={wgc_presents_total}, frames_1x={wgc_frames_1x}, presents_1x={wgc_presents_1x}"
    );
    cap.close();
    presenter.clear_session_surfaces();
    if shared.lost.load(Ordering::SeqCst) {
        presenter.close();
    } else {
        *warm_slot = Some((monitor, presenter));
    }
    let _ = done_tx.send(());
}

fn sync_pause_viewport_state<R>(
    paused: bool,
    rendered_vp: &mut Option<ViewportF>,
    rendered_crisp: &mut bool,
    pending_present: &mut bool,
    latest_vp: ViewportF,
    latest_crisp: bool,
    render_latest: R,
) -> Option<ViewportF>
where
    R: FnOnce(ViewportF, bool) -> bool,
{
    if paused || (!vp_differs(*rendered_vp, latest_vp) && *rendered_crisp == latest_crisp) {
        *pending_present = false;
        return None;
    }
    if render_latest(latest_vp, latest_crisp) {
        *rendered_vp = Some(latest_vp);
        *rendered_crisp = latest_crisp;
        *pending_present = false;
        None
    } else {
        *pending_present = false;
        *rendered_vp
    }
}

#[allow(clippy::too_many_arguments)]
fn sync_presenter_before_pause(
    paused: bool,
    shared: &SharedState,
    presenter: &mut GpuPresenter,
    out_w: u32,
    out_h: u32,
    swapchain_wait_ms: u32,
    rendered_vp: &mut Option<ViewportF>,
    rendered_crisp: &mut bool,
    pending_present: &mut bool,
) {
    let (latest_vp, _) = shared.latest();
    let latest_crisp = shared.crisp_text();
    let fallback = sync_pause_viewport_state(
        paused,
        rendered_vp,
        rendered_crisp,
        pending_present,
        latest_vp,
        latest_crisp,
        |vp, crisp| presenter.wait_swapchain(swapchain_wait_ms) && presenter.render(vp, out_w, out_h, crisp, 0).is_ok(),
    );
    if let Some(actual_vp) = fallback {
        shared.set_viewport(actual_vp);
    }
}

fn run_dxgi_worker(
    monitor: PhysRect,
    initial_vp: ViewportF,
    shared: Arc<SharedState>,
    init_tx: mpsc::Sender<Result<(), String>>,
    hide_tx: mpsc::Sender<()>,
    done_tx: mpsc::Sender<()>,
) {
    // SAFETY: Per-Monitor DPI v2 설정.
    unsafe {
        if SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2).is_invalid() {
            log::warn!("dxgi worker SetThreadDpiAwarenessContext(PMv2) failed");
        }
    }
    let mut pipe = match DxgiPipeline::create(monitor) {
        Ok(p) => p,
        Err(e) => {
            let _ = init_tx.send(Err(e));
            let _ = hide_tx.send(());
            let _ = done_tx.send(());
            return;
        }
    };

    let deadline = Instant::now() + FIRST_FRAME_WAIT;
    let mut got_first = false;
    while Instant::now() < deadline && !shared.stop.load(Ordering::SeqCst) {
        match pipe.dupl.acquire_into(32, 0, &mut pipe.presenter.cached) {
            Ok(DxgiAcquire::Updated { is_hdr }) => {
                log::info!("dxgi zoom acquired first frame (hdr={is_hdr})");
                got_first = true;
                break;
            }
            Ok(DxgiAcquire::Timeout) => {}
            Ok(DxgiAcquire::AccessLost) => {
                if pipe.dupl.recreate().is_err() {
                    break;
                }
            }
            Err(e) => {
                pipe.hide_and_close();
                let _ = init_tx.send(Err(e));
                let _ = hide_tx.send(());
                let _ = done_tx.send(());
                return;
            }
        }
    }
    if !got_first {
        pipe.hide_and_close();
        let _ = init_tx.send(Err("dxgi first frame timed out".into()));
        let _ = hide_tx.send(());
        let _ = done_tx.send(());
        return;
    }

    let out_w = monitor.w.max(1) as u32;
    let out_h = monitor.h.max(1) as u32;
    let swapchain_wait_ms = swapchain_wait_budget_ms(cached_refresh_period(monitor).period);
    if !pipe.presenter.wait_swapchain(swapchain_wait_ms) {
        pipe.hide_and_close();
        let _ = init_tx.send(Err("dxgi swapchain wait timed out".into()));
        let _ = hide_tx.send(());
        let _ = done_tx.send(());
        return;
    }
    let init_crisp = shared.crisp_text();
    if let Err(e) = pipe.presenter.render(initial_vp, out_w, out_h, init_crisp, 0) {
        pipe.hide_and_close();
        let _ = init_tx.send(Err(format!("dxgi initial render failed: {:#010x}", e.code().0)));
        let _ = hide_tx.send(());
        let _ = done_tx.send(());
        return;
    }
    shared.show(&pipe.presenter, 0);
    let _ = init_tx.send(Ok(()));

    let mut rendered_vp: Option<ViewportF> = Some(initial_vp);
    let mut rendered_crisp = init_crisp;
    let mut pending_present = false;
    let mut resume_floor: Option<(i64, Instant)> = None;
    let mut paused = false;
    'worker: loop {
        if shared.stop.load(Ordering::SeqCst) {
            break;
        }
        pump_thread_messages();
        for cmd in shared.drain_cmds() {
            match cmd {
                Cmd::Stop => break 'worker,
                Cmd::ReadFrame { reply } => {
                    let _ = reply.send(pipe.presenter.read_original_frame(0));
                }
                Cmd::Pause { reply } => {
                    sync_presenter_before_pause(
                        paused,
                        &shared,
                        &mut pipe.presenter,
                        out_w,
                        out_h,
                        swapchain_wait_ms,
                        &mut rendered_vp,
                        &mut rendered_crisp,
                        &mut pending_present,
                    );
                    paused = true;
                    let _ = reply.send(Ok(()));
                }
                Cmd::PauseSnapshot { monitor_id, reply } => {
                    sync_presenter_before_pause(
                        paused,
                        &shared,
                        &mut pipe.presenter,
                        out_w,
                        out_h,
                        swapchain_wait_ms,
                        &mut rendered_vp,
                        &mut rendered_crisp,
                        &mut pending_present,
                    );
                    paused = true;
                    let _ = reply.send(pipe.presenter.read_original_frame(monitor_id));
                }
                Cmd::HidePaused { reply } => {
                    pipe.presenter.hide();
                    let _ = reply.send(());
                }
                Cmd::ResumeVisual { vp, crisp_text, overlay_hwnd, reply } => {
                    shared.set_crisp_text(crisp_text);
                    shared.set_viewport(vp);
                    let _ = pipe.presenter.wait_swapchain(swapchain_wait_ms);
                    let res = match pipe.presenter.render(vp, out_w, out_h, crisp_text, 0) {
                        Ok(()) => {
                            rendered_vp = Some(vp);
                            rendered_crisp = crisp_text;
                            pending_present = false;
                            shared.show(&pipe.presenter, overlay_hwnd);
                            Ok(())
                        }
                        Err(e) => {
                            if is_device_lost(&e) {
                                log::warn!("dxgi resume device lost: {:#010x}", e.code().0);
                                shared.lost.store(true, Ordering::SeqCst);
                            }
                            Err(format!("dxgi resume render failed: {:#010x}", e.code().0))
                        }
                    };
                    let _ = reply.send(res);
                }
                Cmd::FinishResume { vp, crisp_text, reply } => {
                    unsafe {
                        let _ = DwmFlush();
                    }
                    pipe.dupl.drain_stale();
                    resume_floor = Some((qpc_now(), Instant::now() + RESUME_FRESH_DEADLINE));
                    shared.set_crisp_text(crisp_text);
                    shared.set_viewport(vp);
                    shared.show(&pipe.presenter, 0);
                    paused = false;
                    let _ = reply.send(Ok(0));
                }
            }
        }

        if paused {
            shared.wake.wait(PAUSED_WAKE_MS);
            continue;
        }

        let (vp, heartbeat) = shared.latest();
        let crisp = shared.crisp_text();
        if heartbeat.elapsed() > WATCHDOG {
            log::warn!("dxgi magnifier watchdog: no heartbeat for {} ms", heartbeat.elapsed().as_millis());
            shared.lost.store(true, Ordering::SeqCst);
            break;
        }

        let min_qpc = match resume_floor {
            Some((q, dl)) if Instant::now() < dl => q,
            Some(_) => {
                resume_floor = None;
                0
            }
            None => 0,
        };
        let vp_changed = vp_differs(rendered_vp, vp) || crisp != rendered_crisp;
        let acquire_timeout = if (vp_changed || pending_present) && min_qpc == 0 { 0 } else { 8 };
        let new_tex = match pipe.dupl.acquire_into(acquire_timeout, min_qpc, &mut pipe.presenter.cached) {
            Ok(DxgiAcquire::Updated { .. }) => {
                resume_floor = None;
                true
            }
            Ok(DxgiAcquire::Timeout) => false,
            Ok(DxgiAcquire::AccessLost) => {
                if let Err(e) = pipe.dupl.recreate() {
                    log::warn!("dxgi access lost recreate failed: {e}");
                    shared.lost.store(true, Ordering::SeqCst);
                    break;
                }
                false
            }
            Err(e) => {
                log::warn!("dxgi frame error: {e}");
                shared.lost.store(true, Ordering::SeqCst);
                break;
            }
        };
        pending_present = update_pending_present(pending_present, new_tex, vp_changed, false);

        if pending_present {
            if !pipe.presenter.wait_swapchain(swapchain_wait_ms) {
                continue;
            }
            let (vp, _) = shared.latest();
            let crisp = shared.crisp_text();
            match pipe.presenter.render(vp, out_w, out_h, crisp, 1) {
                Ok(()) => {
                    rendered_vp = Some(vp);
                    rendered_crisp = crisp;
                    pending_present = update_pending_present(pending_present, false, false, true);
                }
                Err(e) if is_device_lost(&e) => {
                    log::warn!("dxgi magnifier device lost: {:#010x}", e.code().0);
                    shared.lost.store(true, Ordering::SeqCst);
                    break;
                }
                Err(e) => {
                    log::warn!("dxgi magnifier present failed: {:#010x}", e.code().0);
                }
            }
        } else {
            shared.wake.wait(4);
        }
    }

    pipe.presenter.hide();
    let _ = hide_tx.send(());
    pipe.close();
    let _ = done_tx.send(());
}

// ───────────── 통합 돋보기 (WGC -> DXGI -> WinMagnifier + 공용 마우스 훅) ─────────────

/// 앱이 사용하는 Windows 돋보기: 3단 자동 선택(`WGC` → `DXGI Duplication` → `WinMagnifier`).
pub struct WinZoomMagnifier {
    on_hook: HookFn,
    share_compat: bool,
    exclude: Vec<isize>,
    wgc: WgcMagnifier,
    dxgi: DxgiMagnifier,
    win: WinMagnifier,
    hook: Option<MouseHook>,
    session: Arc<AtomicU64>,
    active: WinZoomBackend,
    hook_recreate_tried: bool,
    monitor_id: u32,
    last_monitor: PhysRect,
    zorder_dirty: bool,
}

impl WinZoomMagnifier {
    pub fn new(on_hook: impl Fn(ZoomHookEvent) + Send + Sync + 'static) -> Self {
        Self {
            on_hook: Arc::new(on_hook),
            share_compat: false,
            exclude: Vec::new(),
            wgc: WgcMagnifier::new(),
            dxgi: DxgiMagnifier::new(),
            win: WinMagnifier::new_headless(),
            hook: None,
            session: Arc::new(AtomicU64::new(0)),
            active: WinZoomBackend::None,
            hook_recreate_tried: false,
            monitor_id: 0,
            last_monitor: PhysRect::new(0, 0, 0, 0),
            zorder_dirty: false,
        }
    }

    pub fn prewarm_win(&mut self) {
        self.win.prewarm();
    }

    /// 앱 시작 시 셰이더 바이트코드와 WGC 영속 워커·D3D11 장치를 비차단 예열한다(`zoom.shareCompat` 시 스킵).
    pub fn prewarm_gpu(&mut self) {
        if self.share_compat {
            return;
        }
        prewarm_shader_blobs();
        self.wgc.prewarm();
    }

    /// 현재 `share_compat` 상태에서 `ink-zoom-hud`를 `WDA_NONE`(공유 허용)으로 열어도 안전한지 반환한다.
    pub fn hud_share_safe(&self) -> bool {
        crate::zoom_policy::hud_capturable_for(self.share_compat, self.active, self.win.filter_applied())
    }

    pub fn set_exclude(&mut self, hwnds: Vec<isize>) {
        self.exclude = hwnds.clone();
        self.win.set_exclude(hwnds);
    }

    fn stop_hook(&mut self) {
        if let Some(h) = self.hook.take() {
            h.stop();
        }
    }

    fn wait_gpu_hidden(&mut self) -> Result<(), String> {
        let budget = Duration::from_millis(200);
        let start = Instant::now();
        self.wgc.hide.confirm(budget)?;
        self.dxgi.hide.confirm(budget.saturating_sub(start.elapsed()))
    }

    fn start_win_fallback(&mut self, monitor: PhysRect, frame: MagnifierFrame) -> Result<(), String> {
        self.win.set_exclude(self.exclude.clone());
        self.win.start_frame(monitor, frame)?;
        self.active = WinZoomBackend::Win;
        Ok(())
    }

    fn fallback_from_gpu(&mut self, frame: MagnifierFrame, reason: &str) -> Result<(), String> {
        log::info!("gpu zoom fallback ({reason})");
        let previous = self.active;
        match previous {
            WinZoomBackend::Wgc => self.wgc.stop(),
            WinZoomBackend::Dxgi => self.dxgi.stop(),
            WinZoomBackend::Win | WinZoomBackend::None => {}
        }
        self.active = WinZoomBackend::None;
        let result = self.wait_gpu_hidden().and_then(|()| {
            if previous == WinZoomBackend::Wgc {
                if self.dxgi.start_with(self.last_monitor, frame.viewport, frame.crisp_text).is_ok() {
                    self.active = WinZoomBackend::Dxgi;
                    return Ok(());
                }
                self.wait_gpu_hidden()?;
            }
            self.start_win_fallback(self.last_monitor, frame)
        });
        self.zorder_dirty = result.is_ok();
        if result.is_err() { self.stop_hook(); }
        result
    }
}

impl Drop for WinZoomMagnifier {
    fn drop(&mut self) {
        self.wgc.release_warm();
        self.stop();
    }
}

impl Magnifier for WinZoomMagnifier {
    fn set_share_compat(&mut self, compat: bool) {
        self.share_compat = compat;
        // 유휴 상태에서만 웜 호스트를 정리한다(활성/일시정지 중인 세션 중 설정 변경 시 라이브 세션 보존).
        if compat && self.active == WinZoomBackend::None {
            self.wgc.release_warm();
        }
    }

    fn prewarm(&mut self) {
        // WinMagnifier는 양 모드 상시 예열(~4MB RAM, VRAM 0MB)해 첫 진입 및 GPU 폴백 0.9s 지연을 막는다.
        self.win.prewarm();
        self.prewarm_gpu();
    }

    fn reconfigure_share_compat(&mut self, monitor: PhysRect, frame: MagnifierFrame, compat: bool) -> Result<(), String> {
        self.set_share_compat(compat);
        let already_matches = match self.active {
            WinZoomBackend::Win => compat,
            WinZoomBackend::Wgc | WinZoomBackend::Dxgi => !compat,
            WinZoomBackend::None => return Ok(()),
        };
        if already_matches {
            return Ok(());
        }
        self.start_frame(monitor, frame)?;
        self.zorder_dirty = true;
        Ok(())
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
            crisp_text: true,
        };
        self.start_frame(monitor, frame)
    }

    fn start_frame(&mut self, monitor: PhysRect, frame: MagnifierFrame) -> Result<(), String> {
        self.stop();
        self.wait_gpu_hidden()?;
        self.monitor_id = frame.monitor_id;
        self.last_monitor = monitor;
        self.session.store(frame.session, Ordering::SeqCst);

        let choice = select_win_backend(self.share_compat, borderless_allowed(), wgc_supported(), true);
        if choice != PrimaryGpuChoice::Win {
            self.win.wait_hidden().map_err(|e| format!("{}: {e}", ink_app::ZOOM_HIDE_PENDING))?;
        }
        if choice == PrimaryGpuChoice::Wgc {
            match self.wgc.start_with(monitor, frame.viewport, frame.crisp_text) {
                Ok(()) => {
                    self.active = WinZoomBackend::Wgc;
                    self.hook_recreate_tried = false;
                    self.hook = spawn_mouse_hook(monitor, self.session.clone(), self.on_hook.clone(), 0);
                    log::info!("live zoom started with WGC Shader v3 backend (crisp={})", frame.crisp_text);
                    return Ok(());
                }
                Err(e) => {
                    self.wait_gpu_hidden()?;
                    log::info!("wgc zoom fallback to DXGI: {e}");
                }
            }
        }
        if choice != PrimaryGpuChoice::Win {
            self.wgc.release_warm();
            match self.dxgi.start_with(monitor, frame.viewport, frame.crisp_text) {
                Ok(()) => {
                    self.active = WinZoomBackend::Dxgi;
                    self.hook_recreate_tried = false;
                    self.hook = spawn_mouse_hook(monitor, self.session.clone(), self.on_hook.clone(), 0);
                    log::info!("live zoom started with DXGI Desktop Duplication Shader v3 backend (crisp={})", frame.crisp_text);
                    return Ok(());
                }
                Err(e) => {
                    self.wait_gpu_hidden()?;
                    log::info!("dxgi zoom fallback to WinMagnifier: {e}");
                }
            }
        } else {
            self.wgc.release_warm();
        }
        self.start_win_fallback(monitor, frame)?;

        self.hook_recreate_tried = false;
        self.hook = spawn_mouse_hook(monitor, self.session.clone(), self.on_hook.clone(), 0);
        Ok(())
    }

    fn update(&mut self, source: PhysRect, scale: f64) -> Result<(), String> {
        let vp = ViewportF {
            ox: (source.x - self.last_monitor.x) as f64,
            oy: (source.y - self.last_monitor.y) as f64,
            scale,
        };
        match self.active {
            WinZoomBackend::Wgc => self.wgc.update_vp(vp, true),
            WinZoomBackend::Dxgi => self.dxgi.update_vp(vp, true),
            WinZoomBackend::Win => self.win.update(source, scale),
            WinZoomBackend::None => Err("magnifier not active".into()),
        }
    }

    fn update_frame(&mut self, frame: MagnifierFrame) -> Result<(), String> {
        self.session.store(frame.session, Ordering::SeqCst);
        let tick_cursor = ink_app::live_zoom::current_tick_cursor();
        if self.active != WinZoomBackend::None {
            recover_mouse_hook(&mut self.hook, &mut self.hook_recreate_tried, self.last_monitor, &self.session, &self.on_hook);
        }
        if let Some(h) = self.hook.as_mut() {
            if let Some(pt) = tick_cursor {
                h.check_health(pt);
            } else {
                let mut pt = windows_sys::Win32::Foundation::POINT { x: 0, y: 0 };
                // SAFETY: 틱 문맥 밖 호출 시에만 커서 위치를 읽는다.
                if unsafe { windows_sys::Win32::UI::WindowsAndMessaging::GetCursorPos(&mut pt) } != 0 {
                    h.check_health(PhysPoint { x: pt.x, y: pt.y });
                }
            }
        }
        match self.active {
            WinZoomBackend::Wgc => {
                if let Err(e) = self.wgc.update_vp(frame.viewport, frame.crisp_text) {
                    return self.fallback_from_gpu(frame, &e);
                }
                Ok(())
            }
            WinZoomBackend::Dxgi => {
                if let Err(e) = self.dxgi.update_vp(frame.viewport, frame.crisp_text) {
                    return self.fallback_from_gpu(frame, &e);
                }
                Ok(())
            }
            WinZoomBackend::Win => self.win.update_frame(frame),
            WinZoomBackend::None => Err("magnifier not active".into()),
        }
    }

    fn stop(&mut self) {
        self.stop_hook();
        let prev = self.active;
        match prev {
            WinZoomBackend::Wgc => {
                if self.share_compat {
                    self.wgc.release_warm();
                } else {
                    self.wgc.stop();
                }
            }
            WinZoomBackend::Dxgi => self.dxgi.stop(),
            WinZoomBackend::Win => self.win.stop(),
            WinZoomBackend::None => {}
        }
        self.active = WinZoomBackend::None;
        self.zorder_dirty = false;
    }

    fn wait_hidden(&mut self) -> Result<(), String> {
        self.win.wait_hidden()?;
        self.wait_gpu_hidden()
    }

    fn original_frame(&self) -> Option<Frame> {
        let mut f = match self.active {
            WinZoomBackend::Wgc => self.wgc.original_frame()?,
            WinZoomBackend::Dxgi => self.dxgi.original_frame()?,
            WinZoomBackend::Win | WinZoomBackend::None => return None,
        };
        f.monitor_id = self.monitor_id;
        Some(f)
    }

    fn pause(&mut self) -> Result<PauseOutcome, String> {
        if let Some(h) = &self.hook {
            h.set_transitioning();
        }
        match self.active {
            WinZoomBackend::Wgc => {
                self.wgc.pause()?;
                Ok(PauseOutcome::FrozenBackdrop)
            }
            WinZoomBackend::Dxgi => {
                self.dxgi.pause()?;
                Ok(PauseOutcome::FrozenBackdrop)
            }
            WinZoomBackend::Win => self.win.pause(),
            WinZoomBackend::None => Err("magnifier not active".into()),
        }
    }

    fn pause_snapshot(&mut self) -> (Option<Frame>, Result<PauseOutcome, String>) {
        if let Some(h) = &self.hook {
            h.set_transitioning();
        }
        match self.active {
            WinZoomBackend::Wgc => {
                let (frame, res) = self.wgc.pause_snapshot(self.monitor_id);
                (frame, res.map(|()| PauseOutcome::FrozenBackdrop))
            }
            WinZoomBackend::Dxgi => {
                let (frame, res) = self.dxgi.pause_snapshot(self.monitor_id);
                (frame, res.map(|()| PauseOutcome::FrozenBackdrop))
            }
            WinZoomBackend::Win => {
                match self.win.freeze(true) {
                    Ok(true) => {
                        // SAFETY: WDA_EXCLUDEFROMCAPTURE 전환 후 DWM 1프레임 합성을 기다려 클린 캡처를 확보한다.
                        let cap = unsafe { DwmFlush() }.map_err(|e| e.to_string())
                            .and_then(|()| crate::screen::capture_monitor(self.last_monitor));
                        // 캡처 성공·실패와 무관하게 즉시 WDA_NONE으로 되돌려 원격에 동결 확대 화면이 유지되게 한다.
                        self.win.set_exclude_affinity(false);
                        match cap {
                            Ok(bgra) if self.last_monitor.w > 0 && self.last_monitor.h > 0 => (
                                Some(Frame {
                                    monitor_id: self.monitor_id,
                                    width: self.last_monitor.w as u32,
                                    height: self.last_monitor.h as u32,
                                    bgra: Arc::new(bgra),
                                }),
                                Ok(PauseOutcome::FrozenBackdrop),
                            ),
                            Ok(_) | Err(_) => {
                                self.win.hide_paused_backdrop();
                                (None, Ok(PauseOutcome::HiddenWarm))
                            }
                        }
                    }
                    Ok(false) => (None, Ok(PauseOutcome::HiddenWarm)),
                    Err(error) => (None, Err(error)),
                }
            }
            WinZoomBackend::None => (None, Err("magnifier not active".into())),
        }
    }

    fn hide_paused(&mut self) {
        match self.active {
            WinZoomBackend::Wgc => self.wgc.hide_paused(),
            WinZoomBackend::Dxgi => self.dxgi.hide_paused(),
            WinZoomBackend::Win => self.win.hide_paused_backdrop(),
            WinZoomBackend::None => {}
        }
    }

    fn mark_draw_visible(&mut self) {
        if let Some(h) = &self.hook {
            h.mark_draw_visible();
        }
    }

    fn cancel_transition(&mut self) {
        if let Some(h) = &self.hook {
            h.cancel_transition();
        }
    }

    fn resume_frame(&mut self, frame: MagnifierFrame, overlay_hint: Option<isize>) -> Result<(), String> {
        self.session.store(frame.session, Ordering::SeqCst);
        let hint = overlay_hint.unwrap_or(0);
        match self.active {
            WinZoomBackend::Wgc => {
                self.wgc.resume_visual(frame.viewport, frame.crisp_text, hint)?;
                if let Some(h) = &self.hook {
                    h.arm_return_from_draw();
                }
                Ok(())
            }
            WinZoomBackend::Dxgi => {
                self.dxgi.resume_visual(frame.viewport, frame.crisp_text, hint)?;
                if let Some(h) = &self.hook {
                    h.arm_return_from_draw();
                }
                Ok(())
            }
            WinZoomBackend::Win => {
                self.win.resume_frame(frame, overlay_hint)?;
                if let Some(h) = &self.hook {
                    h.arm_return_from_draw();
                }
                Ok(())
            }
            WinZoomBackend::None => Err("magnifier not active".into()),
        }
    }

    fn finish_resume(&mut self, frame: MagnifierFrame) -> Result<(), String> {
        match self.active {
            WinZoomBackend::Wgc => {
                let drained = self.wgc.finish_resume(frame.viewport, frame.crisp_text)?;
                log::debug!("zoom_draw wgc resume drained={drained}");
                Ok(())
            }
            WinZoomBackend::Dxgi => {
                let drained = self.dxgi.finish_resume(frame.viewport, frame.crisp_text)?;
                log::debug!("zoom_draw dxgi resume drained={drained}");
                Ok(())
            }
            WinZoomBackend::Win => self.win.finish_resume(frame),
            WinZoomBackend::None => Err("magnifier not active".into()),
        }
    }

    fn supports_click_draw(&self) -> bool {
        self.active == WinZoomBackend::None || self.hook.as_ref().is_some_and(MouseHook::alive)
    }

    fn refresh_display_profile(&mut self) {
        invalidate_refresh_cache();
    }
}

impl WinZoomMagnifier {
    /// 서비스가 `monitor_id`를 넘길 때 `original_frame()`의 `monitor_id`를 맞추기 위한 보조.
    pub fn set_monitor_id(&mut self, id: u32) {
        self.monitor_id = id;
    }

    /// GPU → 폴백 전환으로 새 호스트 창이 떴는지 1회 소비한다.
    pub fn take_zorder_dirty(&mut self) -> bool {
        std::mem::take(&mut self.zorder_dirty)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::zoom_policy::build_win_shader_uniforms;
    use ink_domain::zoom_filter::{FLAG_CRISP_TEXT, FLAG_FILTER_STANDARD_CUBIC, FLAG_HDR_TONEMAP, FLAG_PASSTHROUGH};

    #[test]
    fn 상수_버퍼_v3는_crisp_text_설정에_따라_플래그를_전환한다() {
        let u_crisp = build_win_shader_uniforms_v3(
            ViewportF { ox: 0.0, oy: 0.0, scale: 1.5 },
            (1920, 1080),
            (1920, 1080),
            (1920, 1080),
            (1920, 1080),
            false,
            true,
        );
        assert_ne!(u_crisp.flags & FLAG_CRISP_TEXT, 0);
        assert_eq!(u_crisp.flags & FLAG_FILTER_STANDARD_CUBIC, 0);

        let u_std = build_win_shader_uniforms_v3(
            ViewportF { ox: 0.0, oy: 0.0, scale: 1.5 },
            (1920, 1080),
            (1920, 1080),
            (1920, 1080),
            (1920, 1080),
            false,
            false,
        );
        assert_eq!(u_std.flags & FLAG_CRISP_TEXT, 0);
        assert_ne!(u_std.flags & FLAG_FILTER_STANDARD_CUBIC, 0);
    }

    #[test]
    fn 상수_버퍼는_1배율_원점0_동일해상도에서만_패스스루_및_cas0() {
        let u1 = build_win_shader_uniforms(ViewportF { ox: 0.0, oy: 0.0, scale: 1.0 }, (1920, 1080), (1920, 1080), (1920, 1080), (1920, 1080), false);
        assert_ne!(u1.flags & FLAG_PASSTHROUGH, 0);
        assert_eq!(u1.cas_strength, 0.0);
        assert_eq!(u1.step, [1.0, 1.0]);

        let u_zoom = build_win_shader_uniforms(ViewportF { ox: 10.5, oy: 20.25, scale: 1.2 }, (1920, 1080), (1920, 1080), (1920, 1080), (1920, 1080), true);
        assert_eq!(u_zoom.flags & FLAG_PASSTHROUGH, 0);
        assert_ne!(u_zoom.flags & FLAG_HDR_TONEMAP, 0);
        assert_eq!(u_zoom.cas_strength, 0.0);
        assert_eq!(u_zoom.origin, [10.5, 20.25]);

        let u_crop = build_win_shader_uniforms(ViewportF { ox: 0.0, oy: 0.0, scale: 1.0 }, (3840, 2160), (3840, 2160), (3839, 2160), (3840, 2160), false);
        assert_eq!(u_crop.flags & FLAG_PASSTHROUGH, 0);
    }

    #[test]
    fn 백엔드_선택_공유호환이나_권한없음이면_3단_폴백() {
        assert_eq!(select_win_backend(true, true, true, true), PrimaryGpuChoice::Win);
        assert_eq!(select_win_backend(false, true, true, true), PrimaryGpuChoice::Wgc);
        assert_eq!(select_win_backend(false, false, true, true), PrimaryGpuChoice::Dxgi);
        assert_eq!(select_win_backend(false, false, false, false), PrimaryGpuChoice::Win);
    }

    #[test]
    fn 감시_하트비트는_정적_화면과_서비스_멈춤을_구분한다() {
        let t0 = Instant::now();
        let mut wd = WatchdogState::new(t0);
        let t_later = t0 + Duration::from_secs(5);
        wd.beat(t_later);
        assert!(!wd.timed_out(t_later + Duration::from_millis(500), WATCHDOG));
        assert!(wd.timed_out(t_later + Duration::from_secs(4), WATCHDOG));
    }

    #[test]
    fn zorder_더티_플래그는_한_번만_소비되고_stop에서_초기화된다() {
        let mut z = WinZoomMagnifier::new(|_| {});
        assert!(!z.take_zorder_dirty());

        z.zorder_dirty = true;
        assert!(z.take_zorder_dirty());
        assert!(!z.take_zorder_dirty());

        z.zorder_dirty = true;
        z.stop();
        assert!(!z.take_zorder_dirty());
    }

    #[test]
    fn hlsl_셰이더_v2는_fxc로_오류없이_컴파일된다() {
        let vs = compile_shader("vs_main", "vs_5_0").expect("vs_5_0 compile");
        let ps = compile_shader("ps_main", "ps_5_0").expect("ps_5_0 compile");
        assert!(!blob_bytes(&vs).is_empty());
        assert!(!blob_bytes(&ps).is_empty());
    }

    #[test]
    fn 숨김_응답_뒤_합성이_계속_실패해도_다음_요청은_진행한다() {
        for _ in 0..3 {
            let (tx, rx) = mpsc::channel();
            let mut hide = GpuHide::waiting(ZoomWindow::with_handle(0), rx);
            assert!(hide
                .confirm_with(Duration::ZERO, || panic!("응답 전 합성"))
                .is_err());
            tx.send(()).unwrap();
            hide.confirm_with(Duration::ZERO, || {
                Err(windows::core::Error::from_hresult(
                    windows::Win32::Foundation::E_FAIL,
                ))
            })
            .unwrap();
            hide.confirm_with(Duration::ZERO, || panic!("이미 숨긴 창을 다시 기다림"))
                .unwrap();
        }
    }

    #[test]
    fn 작업자가_응답_없이_종료해도_남은_창이_없으면_진행한다() {
        let (tx, rx) = mpsc::channel();
        let mut hide = GpuHide::waiting(ZoomWindow::with_handle(0), rx);
        drop(tx);
        hide.confirm_with(Duration::ZERO, || Ok(())).unwrap();
        assert!(matches!(hide, GpuHide::Done));
    }

    #[test]
    fn 확대회귀_작업자가_살아도_기한이_지나고_창이_사라졌으면_진행한다() {
        use windows::Win32::UI::WindowsAndMessaging::{CreateWindowExW, DestroyWindow, HWND_MESSAGE, WINDOW_EX_STYLE, WINDOW_STYLE};
        let dead_hwnd = unsafe {
            let h = CreateWindowExW(
                WINDOW_EX_STYLE(0),
                windows::core::w!("STATIC"),
                windows::core::PCWSTR::null(),
                WINDOW_STYLE(0),
                0, 0, 0, 0,
                Some(HWND_MESSAGE),
                None,
                None,
                None,
            ).unwrap();
            DestroyWindow(h).unwrap();
            h.0 as isize
        };
        let (_held, rx) = mpsc::channel();
        let mut hide = GpuHide::waiting(ZoomWindow::with_handle(dead_hwnd), rx);
        if let GpuHide::Waiting { deadline, .. } = &mut hide {
            *deadline = Instant::now();
        }
        hide.confirm_with(Duration::ZERO, || Ok(())).unwrap();
        assert!(matches!(hide, GpuHide::Done));
    }

    #[test]
    fn 확대회귀_시작_응답_시간초과에도_숨김_응답을_보존한다() {
        let (commands, host_rx) = mpsc::channel();
        let (release, worker) = mpsc::channel();
        let join = std::thread::spawn(move || {
            let WgcHostCmd::Start { init_tx, hide_tx, .. } = host_rx.recv().unwrap() else { panic!() };
            worker.recv_timeout(Duration::from_secs(5)).unwrap();
            drop(init_tx);
            hide_tx.send(()).unwrap();
        });
        let mut zoom = WgcMagnifier::new();
        zoom.host = Some(WgcWarmHost { host_tx: commands, host_wake: Arc::new(WakeEvent::new()), join: None });
        let vp = ViewportF { ox: 0.0, oy: 0.0, scale: 2.0 };
        assert!(zoom.start_with(PhysRect::new(0, 0, 30, 30), vp, true).is_err());
        let early = zoom.hide.confirm_with(Duration::ZERO, || Ok(()));
        release.send(()).unwrap();
        join.join().unwrap();
        assert!(early.is_err());
        zoom.hide.confirm_with(Duration::ZERO, || Ok(())).unwrap();
    }

    #[test]
    fn 확대회귀_dxgi_표시_중_시간초과는_진행_중인_표시를_숨김으로_판정하지_않는다() {
        let mut hide = GpuHide::Done;
        let (release, worker) = mpsc::channel();
        let (finished, completed) = mpsc::channel();
        let start = GpuWorkerLive::start(&mut hide, "DXGI", "dxgi-test", ViewportF::default(), true,
            move |shared, init, hidden, _done| {
                shared.window.show(0, &shared.stop, || {
                    worker.recv_timeout(Duration::from_secs(5)).unwrap();
                });
                drop(init);
                hidden.send(()).unwrap();
                finished.send(()).unwrap();
            });
        assert!(start.is_err());
        let GpuHide::Waiting { deadline, .. } = &mut hide else { panic!("숨김 응답 유실") };
        *deadline = Instant::now();
        assert!(hide.confirm_with(Duration::ZERO, || panic!("표시 중인 창")).is_err());
        release.send(()).unwrap();
        // 기한이 지난 뒤에도 뒤늦게 도착한 숨김 응답을 소비할 수 있다.
        completed.recv_timeout(Duration::from_secs(1)).unwrap();
        hide.confirm_with(Duration::ZERO, || panic!("이미 도착한 숨김 응답")).unwrap();
    }

    #[test]
    fn 확대회귀_공유_호환_전환은_이전_gpu_숨김부터_확인한다() {
        let mut z = WinZoomMagnifier::new(|_| {});
        let (_held, rx) = mpsc::channel();
        z.wgc.hide = GpuHide::waiting(ZoomWindow::with_handle(0), rx);
        z.set_share_compat(true);
        let mon = PhysRect::new(0, 0, 30, 30);
        assert!(z.start(mon, mon, 2.0).unwrap_err().contains("GPU hide unconfirmed"));
    }

    struct DpiContextGuard(windows::Win32::UI::HiDpi::DPI_AWARENESS_CONTEXT);

    impl DpiContextGuard {
        fn enter_pmv2() -> Self {
            // SAFETY: 테스트 스레드에 일시적으로 PMv2 문맥을 적용하고 종료 시 원복한다.
            let prev = unsafe { SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
            Self(prev)
        }
    }

    impl Drop for DpiContextGuard {
        fn drop(&mut self) {
            if !self.0.is_invalid() {
                unsafe {
                    let _ = SetThreadDpiAwarenessContext(self.0);
                }
            }
        }
    }

    fn create_test_d3d11_device() -> Result<(ID3D11Device, ID3D11DeviceContext), String> {
        use windows::Win32::Graphics::Direct3D::{D3D_DRIVER_TYPE_HARDWARE, D3D_DRIVER_TYPE_WARP};
        use windows::Win32::Graphics::Direct3D11::{D3D11CreateDevice, D3D11_CREATE_DEVICE_BGRA_SUPPORT, D3D11_SDK_VERSION};

        for driver in [D3D_DRIVER_TYPE_HARDWARE, D3D_DRIVER_TYPE_WARP] {
            let mut dev = None;
            let mut ctx = None;
            let res = unsafe {
                D3D11CreateDevice(
                    None,
                    driver,
                    HMODULE::default(),
                    D3D11_CREATE_DEVICE_BGRA_SUPPORT,
                    None,
                    D3D11_SDK_VERSION,
                    Some(&mut dev),
                    None,
                    Some(&mut ctx),
                )
            };
            if res.is_ok() {
                if let (Some(d), Some(c)) = (dev, ctx) {
                    return Ok((d, c));
                }
            }
        }
        Err("failed to create D3D11 test device".into())
    }

    #[test]
    #[ignore = "실제 Windows 화면·GPU 세션 필요"]
    fn dcomp_호스트_창은_noredir_layered_transparent로_windowfrompoint를_통과한다() {
        use windows::Win32::Foundation::POINT;
        use windows::Win32::UI::WindowsAndMessaging::{GetWindowLongW, IsWindowVisible, WindowFromPoint, GWL_EXSTYLE};

        let _dpi = DpiContextGuard::enter_pmv2();
        let (dev, ctx) = create_test_d3d11_device().expect("test D3D11 device");
        let mon = PhysRect::new(0, 0, 640, 480);
        let p = GpuPresenter::create(mon, dev, ctx).expect("GpuPresenter::create");

        assert!(p.is_device_healthy(), "newly created DComp presenter must be healthy");
        let ex_style = unsafe { GetWindowLongW(p.hwnd, GWL_EXSTYLE) } as u32;
        for required in [
            WS_EX_TOPMOST.0,
            WS_EX_NOREDIRECTIONBITMAP.0,
            WS_EX_LAYERED.0,
            WS_EX_TRANSPARENT.0,
            WS_EX_TOOLWINDOW.0,
            WS_EX_NOACTIVATE.0,
        ] {
            assert_ne!(ex_style & required, 0, "missing ex_style bit {required:#x} (got {ex_style:#x})");
        }
        let win_dpi = unsafe { GetWindowDpiAwarenessContext(p.hwnd) };
        assert!(
            unsafe { AreDpiAwarenessContextsEqual(win_dpi, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2).as_bool() },
            "presenter window must be PMv2 DPI aware"
        );

        p.show();
        assert!(unsafe { IsWindowVisible(p.hwnd).as_bool() });
        let hit = unsafe { WindowFromPoint(POINT { x: mon.x + mon.w / 2, y: mon.y + mon.h / 2 }) };
        assert_ne!(hit, p.hwnd, "click-through host must never capture WindowFromPoint");

        let (_held, rx) = mpsc::channel();
        let mut hide = GpuHide::waiting(ZoomWindow::with_handle(p.hwnd.0 as isize), rx);
        if let GpuHide::Waiting { deadline, .. } = &mut hide {
            *deadline = Instant::now();
        }
        assert!(hide.confirm(Duration::ZERO).is_err());
        let until = Instant::now() + Duration::from_secs(1);
        while unsafe { IsWindowVisible(p.hwnd).as_bool() } && Instant::now() < until {
            pump_thread_messages();
            std::thread::yield_now();
        }
        assert!(!unsafe { IsWindowVisible(p.hwnd).as_bool() }, "만료 뒤 숨김 재요청");
        hide.confirm(Duration::ZERO).unwrap();
        p.close();
    }

    #[test]
    #[ignore = "실제 Windows 화면·GPU 세션 필요"]
    fn 호스트_창_클래스_기본_커서는_idc_arrow로_등록된다() {
        use windows::Win32::UI::WindowsAndMessaging::{GetClassLongPtrW, GCLP_HCURSOR};

        let _dpi = DpiContextGuard::enter_pmv2();
        let (dev, ctx) = create_test_d3d11_device().expect("test D3D11 device");
        let p = GpuPresenter::create(PhysRect::new(0, 0, 320, 240), dev, ctx).expect("GpuPresenter::create");
        let cls_cursor = unsafe { GetClassLongPtrW(p.hwnd, GCLP_HCURSOR) };
        let arrow = unsafe { LoadCursorW(None, IDC_ARROW) }.expect("IDC_ARROW");
        assert_ne!(cls_cursor, 0, "WNDCLASSEXW.hCursor must not be NULL");
        assert_eq!(cls_cursor, arrow.0 as usize);
        p.close();
    }

    #[test]
    fn wake_event는_메시지를_소진하고_이벤트_신호에만_깨어난다() {
        use windows::Win32::System::Threading::GetCurrentThreadId;
        use windows::Win32::UI::WindowsAndMessaging::{PostThreadMessageW, PM_NOREMOVE, WM_APP};

        let wake = Arc::new(WakeEvent::new());
        assert!(!wake.0.is_invalid(), "대기 이벤트 생성 실패");
        let tid = unsafe { GetCurrentThreadId() };
        // 메시지 큐 생성 보장 후 테스트 메시지 게시.
        let mut msg = MSG::default();
        unsafe {
            let _ = PeekMessageW(&mut msg, None, 0, 0, PM_NOREMOVE);
            PostThreadMessageW(tid, WM_APP, WPARAM(1), LPARAM(2)).expect("PostThreadMessageW");
        }

        assert!(!wake.wait(10), "창 메시지는 이벤트 신호가 아니다");
        let still_queued =
            unsafe { PeekMessageW(&mut msg, None, WM_APP, WM_APP, PM_NOREMOVE).as_bool() };
        assert!(
            !still_queued,
            "대기 함수가 큐에 게시된 창 메시지를 소진해야 한다"
        );

        let signaler = Arc::clone(&wake);
        let signal_thread = std::thread::spawn(move || signaler.signal());
        // 스케줄링 지연을 허용하고, 신호가 누락돼도 시험이 멈추지 않게 한다.
        assert!(
            wake.wait(10_000),
            "다른 스레드의 이벤트 신호로 깨어나야 한다"
        );
        signal_thread.join().expect("이벤트 신호 스레드 종료");
    }

    #[test]
    #[ignore = "실제 Windows 화면·GPU 세션 필요"]
    fn opt2_유휴_버퍼_축소와_전체_해상도_복원_및_타모니터_재구성이_성공한다() {
        let _dpi = DpiContextGuard::enter_pmv2();
        let (dev, ctx) = create_test_d3d11_device().expect("test D3D11 device");
        let mon = PhysRect::new(0, 0, 1920, 1080);
        let mut p = GpuPresenter::create(mon, dev, ctx).expect("GpuPresenter::create");
        assert!(p.buffers_full);
        assert_eq!((p.buf_w, p.buf_h), (1920, 1080));

        CachedSurface::ensure(&mut p.cached, &p.device, 1920, 1080, DXGI_FORMAT_B8G8R8A8_UNORM).expect("CachedSurface::ensure");
        assert!(p.wait_swapchain(200));
        p.render(ViewportF { ox: 0.0, oy: 0.0, scale: 1.0 }, 1920, 1080, true, 0).expect("initial render");

        p.clear_session_surfaces();
        assert!(p.cached.is_none());
        assert!(p.staging.is_none());

        p.shrink_buffers().expect("shrink_buffers");
        assert!(!p.buffers_full);
        assert_eq!((p.buf_w, p.buf_h), (1, 1));
        assert_eq!(p.monitor, mon, "shrink_buffers must keep warm slot monitor key intact");

        p.ensure_full_buffers().expect("ensure_full_buffers");
        assert!(p.buffers_full);
        assert_eq!((p.buf_w, p.buf_h), (1920, 1080));
        assert!(p.rtv.is_some());

        CachedSurface::ensure(&mut p.cached, &p.device, 1920, 1080, DXGI_FORMAT_B8G8R8A8_UNORM).expect("CachedSurface::ensure 2");
        assert!(p.wait_swapchain(200));
        p.render(ViewportF { ox: 100.0, oy: 50.0, scale: 2.0 }, 1920, 1080, false, 0).expect("render after restore");

        // 축소 상태에서 동일 해상도의 다른 모니터로 reconfigure해도 1x1에 머물지 않고 전체 해상도로 복구되는지 확인.
        p.shrink_buffers().expect("shrink_buffers 2");
        let mon2 = PhysRect::new(1920, 0, 1920, 1080);
        p.reconfigure(mon2).expect("reconfigure after shrink");
        assert!(p.buffers_full);
        assert_eq!((p.buf_w, p.buf_h), (1920, 1080));
        assert_eq!(p.monitor, mon2);
        p.close();
    }

    #[test]
    #[ignore = "실제 Windows 화면·GPU 세션 필요"]
    fn opt5_share_compat_게이트는_예열을_건너뛰고_활성_세션은_보존한다() {
        let mut z = WinZoomMagnifier::new(|_| {});
        z.set_share_compat(true);
        z.prewarm();
        assert!(z.wgc.host.is_none(), "prewarm must skip WGC warm host when share_compat is true");
        assert!(z.win.is_prewarmed(), "WinMagnifier must stay prewarmed in both modes");

        // 활성 세션 중에는 set_share_compat(true)로 웜 호스트를 강제 해제하지 않는다.
        z.wgc.host = WgcWarmHost::spawn().ok();
        assert!(z.wgc.host.is_some());
        z.active = WinZoomBackend::Wgc;
        z.set_share_compat(true);
        assert!(z.wgc.host.is_some(), "active WGC session must not be torn down mid-session");

        // 유휴 상태에서는 즉시 웜 호스트를 해제한다.
        z.active = WinZoomBackend::None;
        z.set_share_compat(true);
        assert!(z.wgc.host.is_none(), "idle warm WGC host must be released when share_compat becomes true");
        assert!(!z.hud_share_safe(), "hud_share_safe must be false when inactive");
    }

    #[test]
    #[ignore = "실제 Windows 화면·GPU 세션 필요"]
    fn dcomp_cleanup과_drop은_예외없이_트리를_해제하고_창을_파괴한다() {
        use windows::Win32::UI::WindowsAndMessaging::IsWindow;

        let _dpi = DpiContextGuard::enter_pmv2();
        let (dev, ctx) = create_test_d3d11_device().expect("test D3D11 device");
        let mut p = GpuPresenter::create(PhysRect::new(0, 0, 640, 480), dev, ctx).expect("GpuPresenter::create");
        CachedSurface::ensure(&mut p.cached, &p.device, 640, 480, DXGI_FORMAT_B8G8R8A8_UNORM).expect("CachedSurface");
        assert!(p.wait_swapchain(200));
        p.render(ViewportF { ox: 0.0, oy: 0.0, scale: 1.0 }, 640, 480, true, 0).expect("render");

        let orig_hwnd = p.hwnd;
        assert!(unsafe { IsWindow(Some(orig_hwnd)).as_bool() });
        p.cleanup();
        assert!(p.dcomp_device.is_none());
        assert!(p.dcomp_target.is_none());
        assert!(p.dcomp_visual.is_none());
        assert!(p.rtv.is_none());
        assert!(p.cb.is_none());
        assert!(p.waitable.is_invalid());
        assert!(p.hwnd.0.is_null());
        assert!(!unsafe { IsWindow(Some(orig_hwnd)).as_bool() });
        drop(p);
    }

    #[test]
    fn 분수_주사율_계산은_143_98과_59_94_hz를_정확히_환산하고_0분모는_폴백한다() {
        assert_eq!(refresh_period_from_rational(0, 1000), None);
        assert_eq!(refresh_period_from_rational(60, 0), None);

        let p143 = refresh_period_from_rational(143_980, 1000).expect("143.98 Hz");
        // 1e9 / 143.98 ≈ 6_945_409 ns (정수 143Hz 6_993_006 ns와 47.6 µs/틱 차이 제거)
        assert!((p143.as_nanos() as i64 - 6_945_409).abs() <= 2);

        let p59 = refresh_period_from_rational(60_000, 1001).expect("59.94 Hz");
        assert!((p59.as_nanos() as i64 - 16_683_333).abs() <= 2);

        // 하한 24 Hz · 상한 240 Hz clamp
        let p_low = refresh_period_from_rational(10, 1).expect("clamped 24 Hz");
        assert_eq!(p_low, Duration::from_nanos(41_666_667));
        let p_hi = refresh_period_from_rational(360, 1).expect("clamped 240 Hz");
        assert_eq!(p_hi, Duration::from_nanos(4_166_667));
    }

    #[test]
    fn 종료가_훅_작업자의_반환을_기다리지_않는다() {
        let mut durations = Vec::new();
        for _ in 0..5 {
            let (release, worker) = mpsc::channel::<()>();
            let mut zoom = WinZoomMagnifier::new(|_| {});
            zoom.active = WinZoomBackend::Win;
            let check_hide = zoom.win.simulate_showing();
            zoom.hook = Some(MouseHook::with_worker(std::thread::spawn(move || {
                let _ = worker.recv_timeout(Duration::from_secs(2));
            })));
            let start = Instant::now();
            zoom.stop();
            durations.push(start.elapsed());
            check_hide();
            assert!(release.send(()).is_ok(), "종료 호출이 작업자보다 먼저 반환해야 한다");
        }
        durations.sort_unstable();
        assert!(durations[2] <= Duration::from_millis(2), "{durations:?}");
    }

    #[test]
    fn fallback_실패시_훅과_활성_백엔드_정리() {
        let mut z = WinZoomMagnifier::new(|_| {});
        // 빈 모니터 범위이므로 실제 포인터 입력을 받지 않는다.
        z.hook = spawn_mouse_hook(PhysRect::new(0, 0, 0, 0), z.session.clone(), z.on_hook.clone(), 0);
        let retired = z.hook.as_ref().unwrap().retired_flag();
        assert!(z.hook.as_ref().unwrap().alive());
        z.active = WinZoomBackend::Dxgi;
        z.last_monitor = PhysRect::new(0, 0, 0, 0);
        z.zorder_dirty = true;
        let res = z.fallback_from_gpu(
            MagnifierFrame {
                session: 1,
                monitor_id: 0,
                source: PhysRect::new(0, 0, 100, 100),
                viewport: ViewportF {
                    ox: 0.0,
                    oy: 0.0,
                    scale: 1.0,
                },
                locked: false,
                crisp_text: true,
            },
            "test-fail",
        );
        assert!(res.is_err());
        assert_eq!(z.active, WinZoomBackend::None);
        assert!(z.hook.is_none());
        let deadline = Instant::now() + Duration::from_secs(2);
        while !retired.load(Ordering::Acquire) && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(retired.load(Ordering::Acquire), "설치된 훅의 작업자가 언훅한 뒤 종료해야 한다");
        assert!(!z.zorder_dirty);
    }

    #[test]
    fn 일시정지_스냅샷은_미반영_최신_뷰포트를_즉시_동기화한다() {
        let old_vp = ViewportF { ox: 100.0, oy: 80.0, scale: 2.0 };
        let latest_vp = ViewportF { ox: 124.5, oy: 92.0, scale: 2.0 };
        let mut rendered_vp = Some(old_vp);
        let mut rendered_crisp = true;
        let mut pending_present = true;
        let mut render_calls = Vec::new();

        let fallback = sync_pause_viewport_state(
            false,
            &mut rendered_vp,
            &mut rendered_crisp,
            &mut pending_present,
            latest_vp,
            true,
            |vp, crisp| {
                render_calls.push((vp, crisp));
                true
            },
        );
        assert_eq!(fallback, None);
        assert_eq!(render_calls, vec![(latest_vp, true)]);
        assert_eq!(rendered_vp, Some(latest_vp));
        assert!(!pending_present);
    }

    #[test]
    fn 일시_wgc_지원_조회_실패는_캐시되지_않고_다음_세션에서_성공을_고정한다() {
        let cache = AtomicU8::new(0);
        let mut calls = 0usize;
        assert!(!resolve_wgc_supported(&cache, || {
            calls += 1;
            Err(())
        }));
        assert_eq!(calls, 1);
        assert!(resolve_wgc_supported(&cache, || {
            calls += 1;
            Ok(true)
        }));
        assert_eq!(calls, 2);
        assert!(resolve_wgc_supported(&cache, || {
            calls += 1;
            Ok(false)
        }));
        assert_eq!(calls, 2);
    }
}
