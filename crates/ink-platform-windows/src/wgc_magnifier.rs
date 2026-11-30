//! 고화질 실시간 확대(Alt+2) GPU 파이프라인(WGC → DXGI Desktop Duplication → WinMagnifier 3단 폴백).
//!
//! - **Shader v2 (`ZoomShaderUniforms` 80B)**:
//!   - 1.0× 픽셀 격자 정렬 구간은 `FLAG_PASSTHROUGH` 0-LSB 패스스루.
//!   - 확대(`step <= 1.0`)는 1패스 Sharp-Bilinear(링잉 0, ClearType RGB 보존).
//!   - 축소(`step > 1.0`)는 축별 Area/Box 필터 + `d_max ∈ [1.0, 1.25]` sRGB↔Linear 연속 혼합.
//!   - HDR(`RGBA16F` scRGB) 입력에는 C1-연속 0.85 shoulder 톤매핑(`FLAG_HDR_TONEMAP`)을 적용한다.
//! - **3단 백엔드**: 일반 모드에서는 `WGC(borderless)` → `DXGI OutputDuplication` → `WinMagnifier` 순으로 시도하고,
//!   `zoom.shareCompat == true`일 때는 호환성 보장을 위해 `WinMagnifier`만 사용한다.
//! - **`Smooth`/`Instant` GPU 유지**: GPU 백엔드에서 `Smooth`/`Instant` 추적 중에도 `WinMagnifier`로 강제 강등하지 않고,
//!   비고정 상태에서만 `WinCursorHider`로 시스템 커서를 숨겨 HUD가 1× 벡터 커서를 그린다.

use crate::dxgi_duplication::{create_device_for_monitor, CachedSurface, DxgiAcquire, DxgiDuplicator};
use crate::magnifier::{should_hide_system_cursor, spawn_mouse_hook, HookFn, MouseHook, WinMagnifier, ZoomHookEvent};
use crate::zoom_policy::{
    self, build_win_shader_uniforms, compute_wgc_resume_floor, needs_hud_pointer_for, qpc_to_100ns, select_win_backend, update_pending_present,
    wgc_frame_is_fresh, PrimaryGpuChoice, WinZoomBackend,
};
use ink_app::{Frame, Magnifier, MagnifierFrame, PauseOutcome};
use ink_domain::geometry::{PhysPoint, PhysRect};
use ink_domain::zoom::{FollowMode, ViewportF};
use ink_domain::zoom_filter::ZoomShaderUniforms;
use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};
use windows::core::{IInspectable, Interface, BOOL, HSTRING, PCSTR};
use windows::Foundation::TypedEventHandler;
use windows::Graphics::Capture::{Direct3D11CaptureFrame, Direct3D11CaptureFramePool, GraphicsCaptureItem, GraphicsCaptureSession};
use windows::Graphics::DirectX::DirectXPixelFormat;
use windows::Graphics::DirectX::Direct3D11::IDirect3DDevice;
use windows::Security::Authorization::AppCapabilityAccess::AppCapability;
use windows::Win32::Foundation::{CloseHandle, HANDLE, HMODULE, HWND, LPARAM, LRESULT, RECT, RPC_E_CHANGED_MODE, WAIT_OBJECT_0, WPARAM};
use windows::Win32::Graphics::Direct3D::D3D11_PRIMITIVE_TOPOLOGY_TRIANGLELIST;
use windows::Win32::Graphics::Direct3D::Fxc::D3DCompile;
use windows::Win32::Graphics::Direct3D11::{
    ID3D11Buffer, ID3D11Device, ID3D11DeviceContext, ID3D11PixelShader, ID3D11RenderTargetView, ID3D11Texture2D, ID3D11VertexShader,
    D3D11_BIND_CONSTANT_BUFFER, D3D11_BOX, D3D11_BUFFER_DESC, D3D11_CPU_ACCESS_READ, D3D11_CPU_ACCESS_WRITE, D3D11_MAP_READ,
    D3D11_MAP_WRITE_DISCARD, D3D11_MAPPED_SUBRESOURCE, D3D11_TEXTURE2D_DESC, D3D11_USAGE_DYNAMIC, D3D11_USAGE_STAGING, D3D11_VIEWPORT,
};
use windows::Win32::Graphics::Dwm::DwmFlush;
use windows::Win32::Graphics::Dxgi::Common::{
    DXGI_ALPHA_MODE_IGNORE, DXGI_FORMAT, DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_FORMAT_R16G16B16A16_FLOAT, DXGI_SAMPLE_DESC,
};
use windows::Win32::Graphics::Dxgi::{
    IDXGIAdapter, IDXGIDevice, IDXGIFactory2, IDXGISwapChain1, IDXGISwapChain2, DXGI_ERROR_DEVICE_REMOVED, DXGI_ERROR_DEVICE_RESET, DXGI_MWA_NO_ALT_ENTER,
    DXGI_PRESENT, DXGI_SCALING_STRETCH, DXGI_SWAP_CHAIN_DESC1, DXGI_SWAP_CHAIN_FLAG_FRAME_LATENCY_WAITABLE_OBJECT, DXGI_SWAP_EFFECT_FLIP_DISCARD,
    DXGI_USAGE_RENDER_TARGET_OUTPUT,
};
use windows::Win32::Graphics::Gdi::{EnumDisplayMonitors, GetMonitorInfoW, MonitorFromPoint, HDC, HMONITOR, MONITORINFO, MONITOR_DEFAULTTONEAREST};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Performance::{QueryPerformanceCounter, QueryPerformanceFrequency};
use windows::Win32::System::Threading::WaitForSingleObjectEx;
use windows::Win32::System::WinRT::Direct3D11::{CreateDirect3D11DeviceFromDXGIDevice, IDirect3DDxgiInterfaceAccess};
use windows::Win32::System::WinRT::Graphics::Capture::IGraphicsCaptureItemInterop;
use windows::Win32::System::WinRT::{RoInitialize, RoUninitialize, RO_INIT_MULTITHREADED};
use windows::Win32::UI::HiDpi::{SetThreadDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, PeekMessageW, RegisterClassExW, SetWindowDisplayAffinity, SetWindowPos, ShowWindow,
    ShowWindowAsync, TranslateMessage, HWND_TOPMOST, MSG, PM_REMOVE, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_SHOWWINDOW, SW_HIDE, SW_SHOWNOACTIVATE,
    WDA_EXCLUDEFROMCAPTURE, WNDCLASSEXW, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_POPUP,
};

const FIRST_FRAME_WAIT: Duration = Duration::from_millis(800);
const CMD_WAIT: Duration = Duration::from_millis(1200);
const READBACK_WAIT: Duration = Duration::from_millis(250);
const WATCHDOG: Duration = Duration::from_secs(3);
const IDLE_SLEEP: Duration = Duration::from_millis(8);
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
    HidePaused { reply: mpsc::Sender<()> },
    ResumeVisual { vp: ViewportF, overlay_hwnd: isize, reply: mpsc::Sender<Result<(), String>> },
    FinishResume { vp: ViewportF, reply: mpsc::Sender<Result<u32, String>> },
}

struct SharedState {
    viewport: Mutex<(ViewportF, Instant)>,
    cmds: Mutex<Vec<Cmd>>,
    lost: AtomicBool,
    stop: AtomicBool,
}

impl SharedState {
    fn new(vp: ViewportF) -> Self {
        Self {
            viewport: Mutex::new((vp, Instant::now())),
            cmds: Mutex::new(Vec::new()),
            lost: AtomicBool::new(false),
            stop: AtomicBool::new(false),
        }
    }

    fn set_viewport(&self, vp: ViewportF) {
        *self.viewport.lock().unwrap_or_else(|e| e.into_inner()) = (vp, Instant::now());
    }

    fn latest(&self) -> (ViewportF, Instant) {
        *self.viewport.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn push_cmd(&self, c: Cmd) {
        self.cmds.lock().unwrap_or_else(|e| e.into_inner()).push(c);
    }

    fn drain_cmds(&self) -> Vec<Cmd> {
        std::mem::take(&mut *self.cmds.lock().unwrap_or_else(|e| e.into_inner()))
    }
}

fn hr(what: &str) -> impl Fn(windows::core::Error) -> String + '_ {
    move |e| format!("{what}: {:#010x}", e.code().0)
}

fn qpc_freq() -> i64 {
    let mut f = 0i64;
    // SAFETY: QPC 주파수 질의.
    let _ = unsafe { QueryPerformanceFrequency(&mut f) };
    f.max(1)
}

fn qpc_now() -> i64 {
    let mut c = 0i64;
    // SAFETY: QPC 카운터 질의.
    let _ = unsafe { QueryPerformanceCounter(&mut c) };
    c
}

fn borderless_allowed() -> bool {
    match AppCapability::Create(&HSTRING::from("graphicsCaptureWithoutBorder")).and_then(|c| c.CheckAccess()) {
        Ok(s) => s.0 == 4,
        Err(_) => false,
    }
}

fn find_hmonitor(target: PhysRect) -> Option<HMONITOR> {
    struct Probe {
        target: PhysRect,
        found: Option<HMONITOR>,
    }
    unsafe extern "system" fn cb(h: HMONITOR, _dc: HDC, _r: *mut RECT, data: LPARAM) -> BOOL {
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

unsafe extern "system" fn wgc_host_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    // SAFETY: 기본 창 절차.
    unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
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

/// WGC·DXGI 백엔드가 공용으로 쓰는 D3D11 Flip-Model 렌더·프레젠트 표면 + Shader v2 파이프라인.
struct GpuPresenter {
    monitor: PhysRect,
    device: ID3D11Device,
    context: ID3D11DeviceContext,
    swapchain: IDXGISwapChain2,
    waitable: HANDLE,
    rtv: ID3D11RenderTargetView,
    vs: ID3D11VertexShader,
    ps: ID3D11PixelShader,
    cb: ID3D11Buffer,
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
            lpszClassName: WGC_CLASS,
            ..Default::default()
        };
        unsafe { RegisterClassExW(&wc) };

        let mw = monitor.w.max(1) as u32;
        let mh = monitor.h.max(1) as u32;
        // SAFETY: 숨긴(비활성·클릭통과·최상위) 호스트 창 생성.
        let hwnd = unsafe {
            CreateWindowExW(
                WS_EX_TOPMOST | WS_EX_TRANSPARENT | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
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

        // 무한 거울 방지: 창을 보이기 전에 반드시 WDA_EXCLUDEFROMCAPTURE 검증
        unsafe { SetWindowDisplayAffinity(hwnd, WDA_EXCLUDEFROMCAPTURE) }.map_err(hr("WDA_EXCLUDEFROMCAPTURE failed"))?;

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
        let sc1: IDXGISwapChain1 = unsafe { factory.CreateSwapChainForHwnd(&device, hwnd, &sc_desc, None, None) }.map_err(hr("CreateSwapChainForHwnd"))?;
        let _ = unsafe { factory.MakeWindowAssociation(hwnd, DXGI_MWA_NO_ALT_ENTER) };
        let swapchain: IDXGISwapChain2 = sc1.cast().map_err(hr("IDXGISwapChain2"))?;
        unsafe { swapchain.SetMaximumFrameLatency(1) }.map_err(hr("SetMaximumFrameLatency"))?;
        let waitable = unsafe { swapchain.GetFrameLatencyWaitableObject() };
        guard.waitable = Some(waitable);

        let backbuf: ID3D11Texture2D = unsafe { swapchain.GetBuffer(0) }.map_err(hr("GetBuffer"))?;
        let mut rtv = None;
        unsafe { device.CreateRenderTargetView(&backbuf, None, Some(&mut rtv)) }.map_err(hr("CreateRenderTargetView"))?;
        let rtv = rtv.ok_or("RTV missing")?;

        let vs_blob = compile_shader("vs_main", "vs_5_0")?;
        let ps_blob = compile_shader("ps_main", "ps_5_0")?;
        let mut vs = None;
        let mut ps = None;
        unsafe {
            device
                .CreateVertexShader(blob_bytes(&vs_blob), None, Some(&mut vs))
                .map_err(hr("CreateVertexShader"))?;
            device
                .CreatePixelShader(blob_bytes(&ps_blob), None, Some(&mut ps))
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

        guard.waitable = None;
        guard.hwnd = None;

        Ok(Self {
            monitor,
            device,
            context,
            swapchain,
            waitable,
            rtv,
            vs,
            ps,
            cb,
            hwnd,
            cached: None,
            staging: None,
        })
    }

    fn wait_swapchain(&self, timeout_ms: u32) -> bool {
        if self.waitable.is_invalid() {
            return true;
        }
        unsafe { WaitForSingleObjectEx(self.waitable, timeout_ms, false) == WAIT_OBJECT_0 }
    }

    fn render(&self, vp: ViewportF, out_w: u32, out_h: u32) -> Result<(), windows::core::Error> {
        let Some(ref surf) = self.cached else {
            return Ok(());
        };
        let mw = self.monitor.w.max(1) as u32;
        let mh = self.monitor.h.max(1) as u32;
        let uniforms = build_win_shader_uniforms(vp, (mw, mh), (surf.w, surf.h), (out_w, out_h), (mw, mh), surf.is_hdr());
        unsafe {
            let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
            self.context.Map(&self.cb, 0, D3D11_MAP_WRITE_DISCARD, 0, Some(&mut mapped))?;
            std::ptr::copy_nonoverlapping(&uniforms as *const ZoomShaderUniforms, mapped.pData as *mut ZoomShaderUniforms, 1);
            self.context.Unmap(&self.cb, 0);

            let vp_d3d = D3D11_VIEWPORT {
                TopLeftX: 0.0,
                TopLeftY: 0.0,
                Width: out_w as f32,
                Height: out_h as f32,
                MinDepth: 0.0,
                MaxDepth: 1.0,
            };
            let rtvs = [Some(self.rtv.clone())];
            let srvs = [Some(surf.srv.clone())];
            let cbs = [Some(self.cb.clone())];
            self.context.OMSetRenderTargets(Some(&rtvs), None);
            self.context.RSSetViewports(Some(&[vp_d3d]));
            self.context.IASetPrimitiveTopology(D3D11_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
            self.context.VSSetShader(&self.vs, None);
            self.context.PSSetShader(&self.ps, None);
            self.context.PSSetShaderResources(0, Some(&srvs));
            self.context.PSSetConstantBuffers(0, Some(&cbs));
            self.context.Draw(3, 0);
            self.swapchain.Present(1, DXGI_PRESENT(0)).ok()?;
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

    fn show(&self) {
        self.show_behind(0);
    }

    fn show_behind(&self, overlay_hwnd: isize) {
        unsafe {
            let after = if overlay_hwnd != 0 { HWND(overlay_hwnd as *mut c_void) } else { HWND_TOPMOST };
            let _ = ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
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
        }
    }

    fn close(self) {
        unsafe {
            if !self.waitable.is_invalid() {
                let _ = CloseHandle(self.waitable);
            }
            let _ = DestroyWindow(self.hwnd);
        }
    }
}

struct WgcPipeline {
    presenter: GpuPresenter,
    winrt: IDirect3DDevice,
    item: GraphicsCaptureItem,
    closed_token: i64,
    closed: Arc<AtomicBool>,
    pool: Direct3D11CaptureFramePool,
    pool_size: windows::Graphics::SizeInt32,
    session: GraphicsCaptureSession,
}

struct WgcSessionGuard {
    item: Option<(GraphicsCaptureItem, i64)>,
    pool: Option<Direct3D11CaptureFramePool>,
    session: Option<GraphicsCaptureSession>,
}

impl Drop for WgcSessionGuard {
    fn drop(&mut self) {
        if let Some((item, tok)) = self.item.take() {
            let _ = item.RemoveClosed(tok);
        }
        if let Some(s) = self.session.take() {
            let _ = s.Close();
        }
        if let Some(p) = self.pool.take() {
            let _ = p.Close();
        }
    }
}

impl WgcPipeline {
    fn create(monitor: PhysRect) -> Result<Self, String> {
        if !GraphicsCaptureSession::IsSupported().unwrap_or(false) {
            return Err("wgc capture unsupported".into());
        }
        if !borderless_allowed() {
            return Err("wgc borderless denied".into());
        }
        let hmon = find_hmonitor(monitor).ok_or("hmonitor not found")?;
        let (device, context, _) = create_device_for_monitor(hmon)?;
        let dxgi_dev: IDXGIDevice = device.cast().map_err(hr("IDXGIDevice"))?;
        let winrt: IDirect3DDevice = unsafe { CreateDirect3D11DeviceFromDXGIDevice(&dxgi_dev) }
            .map_err(hr("CreateDirect3D11DeviceFromDXGIDevice"))?
            .cast()
            .map_err(hr("IDirect3DDevice"))?;

        let presenter = GpuPresenter::create(monitor, device, context)?;
        let mut guard = WgcSessionGuard {
            item: None,
            pool: None,
            session: None,
        };

        let interop = windows::core::factory::<GraphicsCaptureItem, IGraphicsCaptureItemInterop>().map_err(hr("interop"))?;
        let item: GraphicsCaptureItem = unsafe { interop.CreateForMonitor(hmon) }.map_err(hr("CreateForMonitor"))?;
        let closed = Arc::new(AtomicBool::new(false));
        let closed_flag = closed.clone();
        let closed_token = item
            .Closed(&TypedEventHandler::<GraphicsCaptureItem, IInspectable>::new(move |_, _| {
                closed_flag.store(true, Ordering::SeqCst);
                Ok(())
            }))
            .map_err(hr("GraphicsCaptureItem::Closed"))?;
        guard.item = Some((item.clone(), closed_token));
        let size = item.Size().map_err(hr("Size"))?;
        let pool = Direct3D11CaptureFramePool::CreateFreeThreaded(&winrt, DirectXPixelFormat::B8G8R8A8UIntNormalized, 2, size).map_err(hr("FramePool"))?;
        guard.pool = Some(pool.clone());
        let session = pool.CreateCaptureSession(&item).map_err(hr("Session"))?;
        guard.session = Some(session.clone());
        session.SetIsBorderRequired(false).map_err(hr("SetIsBorderRequired"))?;
        if let Err(e) = session.SetIsCursorCaptureEnabled(false) {
            log::warn!("wgc SetIsCursorCaptureEnabled(false) failed: {:#010x}", e.code().0);
        }
        session.StartCapture().map_err(hr("StartCapture"))?;

        guard.item = None;
        guard.session = None;
        guard.pool = None;

        Ok(Self {
            presenter,
            winrt,
            item,
            closed_token,
            closed,
            pool,
            pool_size: size,
            session,
        })
    }

    fn drain_latest_frame(&mut self, min_ts_100ns: i64, qpf: i64, last_ts: &mut Option<(i64, i64)>) -> Result<bool, String> {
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
        let cs_res = self.copy_frame(&frame);
        let _ = frame.Close();
        let cs = cs_res?;
        if cs.Width > 0 && cs.Height > 0 && (cs.Width != self.pool_size.Width || cs.Height != self.pool_size.Height) {
            self.pool
                .Recreate(&self.winrt, DirectXPixelFormat::B8G8R8A8UIntNormalized, 2, cs)
                .map_err(hr("FramePool::Recreate"))?;
            self.pool_size = cs;
        }
        Ok(true)
    }

    fn copy_frame(&mut self, frame: &Direct3D11CaptureFrame) -> Result<windows::Graphics::SizeInt32, String> {
        let cs = frame.ContentSize().map_err(hr("ContentSize"))?;
        let surface = frame.Surface().map_err(hr("Surface"))?;
        let access: IDirect3DDxgiInterfaceAccess = surface.cast().map_err(hr("cast"))?;
        let src: ID3D11Texture2D = unsafe { access.GetInterface() }.map_err(hr("GetInterface"))?;
        let mut desc = D3D11_TEXTURE2D_DESC::default();
        unsafe { src.GetDesc(&mut desc) };
        let cw = (cs.Width.max(0) as u32).min(desc.Width);
        let ch = (cs.Height.max(0) as u32).min(desc.Height);
        if cw == 0 || ch == 0 {
            return Ok(cs);
        }
        CachedSurface::ensure(&mut self.presenter.cached, &self.presenter.device, cw, ch, DXGI_FORMAT_B8G8R8A8_UNORM)?;
        let Some(ref dst) = self.presenter.cached else { return Ok(cs) };
        let bx = D3D11_BOX { left: 0, top: 0, front: 0, right: cw, bottom: ch, back: 1 };
        unsafe {
            self.presenter.context.CopySubresourceRegion(&dst.tex, 0, 0, 0, 0, &src, 0, Some(&bx));
        }
        Ok(cs)
    }

    fn close(self) {
        let _ = self.item.RemoveClosed(self.closed_token);
        unsafe {
            let _ = self.session.Close();
            let _ = self.pool.Close();
        }
        self.presenter.close();
        drop(self.winrt);
    }

    fn hide_and_close(self) {
        self.presenter.hide();
        self.close();
    }
}

struct DxgiPipeline {
    presenter: GpuPresenter,
    dupl: DxgiDuplicator,
}

impl DxgiPipeline {
    fn create(monitor: PhysRect) -> Result<Self, String> {
        let hmon = find_hmonitor(monitor).ok_or("hmonitor not found")?;
        let (device, context, matched) = create_device_for_monitor(hmon)?;
        let (output, desc) = matched.ok_or_else(|| "dxgi matching output not found".to_string())?;
        let dupl = DxgiDuplicator::create(device.clone(), context.clone(), output, desc)?;
        let presenter = GpuPresenter::create(monitor, device, context)?;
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
            0,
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

fn pump_thread_messages() {
    let mut msg = MSG::default();
    // SAFETY: 현재 스레드 창 메시지 펌프.
    unsafe {
        while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}

fn vp_differs(rendered_vp: Option<ViewportF>, vp: ViewportF) -> bool {
    rendered_vp.map_or(true, |prev| {
        (prev.ox - vp.ox).abs() > 1e-4 || (prev.oy - vp.oy).abs() > 1e-4 || (prev.scale - vp.scale).abs() > 1e-5
    })
}

fn is_device_lost(e: &windows::core::Error) -> bool {
    e.code() == DXGI_ERROR_DEVICE_REMOVED || e.code() == DXGI_ERROR_DEVICE_RESET
}

struct GpuWorkerLive {
    shared: Arc<SharedState>,
    hwnd: isize,
    hide_rx: mpsc::Receiver<()>,
    done_rx: mpsc::Receiver<()>,
    join: Option<JoinHandle<()>>,
    label: &'static str,
}

impl GpuWorkerLive {
    fn start(
        label: &'static str,
        thread_name: &'static str,
        vp: ViewportF,
        spawn: impl FnOnce(Arc<SharedState>, mpsc::Sender<Result<isize, String>>, mpsc::Sender<()>, mpsc::Sender<()>) + Send + 'static,
    ) -> Result<Self, String> {
        let shared = Arc::new(SharedState::new(vp));
        let (init_tx, init_rx) = mpsc::channel::<Result<isize, String>>();
        let (hide_tx, hide_rx) = mpsc::channel::<()>();
        let (done_tx, done_rx) = mpsc::channel::<()>();
        let s = shared.clone();
        let join = std::thread::Builder::new()
            .name(thread_name.into())
            .spawn(move || spawn(s, init_tx, hide_tx, done_tx))
            .map_err(|e| format!("{label} thread: {e}"))?;
        match init_rx.recv_timeout(FIRST_FRAME_WAIT + CMD_WAIT) {
            Ok(Ok(hwnd)) => Ok(Self {
                shared,
                hwnd,
                hide_rx,
                done_rx,
                join: Some(join),
                label,
            }),
            Ok(Err(e)) => {
                shared.stop.store(true, Ordering::SeqCst);
                let _ = join.join();
                Err(e)
            }
            Err(_) => {
                shared.stop.store(true, Ordering::SeqCst);
                shared.push_cmd(Cmd::Stop);
                drop(join);
                Err(format!("{label} start timed out"))
            }
        }
    }

    fn update_vp(&self, vp: ViewportF) -> Result<(), String> {
        if self.shared.lost.load(Ordering::SeqCst) {
            return Err(format!("{} lost", self.label));
        }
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

    fn hide_paused(&self) {
        let (tx, rx) = mpsc::channel();
        self.shared.push_cmd(Cmd::HidePaused { reply: tx });
        let _ = rx.recv_timeout(Duration::from_millis(200));
    }

    fn resume_visual(&self, vp: ViewportF, overlay_hwnd: isize) -> Result<(), String> {
        if self.shared.lost.load(Ordering::SeqCst) {
            return Err(format!("{} lost", self.label));
        }
        let (tx, rx) = mpsc::channel();
        self.shared.push_cmd(Cmd::ResumeVisual { vp, overlay_hwnd, reply: tx });
        rx.recv_timeout(CMD_WAIT).map_err(|_| format!("{} resume visual timed out", self.label))?
    }

    fn finish_resume(&self, vp: ViewportF) -> Result<u32, String> {
        if self.shared.lost.load(Ordering::SeqCst) {
            return Err(format!("{} lost", self.label));
        }
        let (tx, rx) = mpsc::channel();
        self.shared.push_cmd(Cmd::FinishResume { vp, reply: tx });
        rx.recv_timeout(CMD_WAIT).map_err(|_| format!("{} finish resume timed out", self.label))?
    }

    fn stop(mut self) {
        self.shared.stop.store(true, Ordering::SeqCst);
        self.shared.push_cmd(Cmd::Stop);
        if self.hide_rx.recv_timeout(Duration::from_millis(50)).is_err() && self.hwnd != 0 {
            // SAFETY: 비동기 숨김은 일꾼 메시지 큐에 의존하지 않아 UI 스레드를 막지 않는다.
            unsafe {
                let _ = ShowWindowAsync(HWND(self.hwnd as *mut c_void), SW_HIDE);
            }
        }
        let _ = unsafe { DwmFlush() };
        if let Some(j) = self.join.take() {
            if self.done_rx.recv_timeout(Duration::from_millis(50)).is_ok() {
                let _ = j.join();
            } else {
                let _ = std::thread::Builder::new().name("ink-gpu-cleanup".into()).spawn(move || {
                    let _ = j.join();
                });
            }
        }
    }
}

/// WGC + D3D11 Shader v2 돋보기.
pub struct WgcMagnifier {
    live: Option<GpuWorkerLive>,
}

impl Default for WgcMagnifier {
    fn default() -> Self {
        Self::new()
    }
}

impl WgcMagnifier {
    pub fn new() -> Self {
        Self { live: None }
    }

    pub fn is_active(&self) -> bool {
        self.live.is_some()
    }

    pub fn is_lost(&self) -> bool {
        self.live.as_ref().is_some_and(|l| l.shared.lost.load(Ordering::SeqCst))
    }

    pub fn start_with(&mut self, monitor: PhysRect, vp: ViewportF) -> Result<(), String> {
        self.stop();
        if monitor.is_empty() {
            return Err("empty monitor".into());
        }
        let live = GpuWorkerLive::start("wgc magnifier", "ink-wgc-magnifier", vp, move |s, init_tx, hide_tx, done_tx| {
            run_wgc_worker(monitor, vp, s, init_tx, hide_tx, done_tx);
        })?;
        self.live = Some(live);
        Ok(())
    }

    pub fn update_vp(&mut self, vp: ViewportF) -> Result<(), String> {
        let Some(live) = &self.live else {
            return Err("wgc magnifier not active".into());
        };
        if let Err(e) = live.update_vp(vp) {
            self.stop();
            return Err(e);
        }
        Ok(())
    }

    pub fn original_frame(&self) -> Option<Frame> {
        self.live.as_ref()?.original_frame()
    }

    pub fn pause(&mut self) -> Result<(), String> {
        self.live.as_ref().ok_or("wgc magnifier not active")?.pause()
    }

    pub fn hide_paused(&mut self) {
        if let Some(l) = self.live.as_ref() {
            l.hide_paused();
        }
    }

    pub fn resume_visual(&mut self, vp: ViewportF, overlay_hwnd: isize) -> Result<(), String> {
        self.live.as_ref().ok_or("wgc magnifier not active")?.resume_visual(vp, overlay_hwnd)
    }

    pub fn finish_resume(&mut self, vp: ViewportF) -> Result<u32, String> {
        self.live.as_ref().ok_or("wgc magnifier not active")?.finish_resume(vp)
    }

    pub fn stop(&mut self) {
        if let Some(live) = self.live.take() {
            live.stop();
        }
    }
}

impl Drop for WgcMagnifier {
    fn drop(&mut self) {
        self.stop();
    }
}

/// DXGI OutputDuplication + D3D11 Shader v2 돋보기(WGC borderless 거부 환경 폴백).
pub struct DxgiMagnifier {
    live: Option<GpuWorkerLive>,
}

impl Default for DxgiMagnifier {
    fn default() -> Self {
        Self::new()
    }
}

impl DxgiMagnifier {
    pub fn new() -> Self {
        Self { live: None }
    }

    pub fn is_lost(&self) -> bool {
        self.live.as_ref().is_some_and(|l| l.shared.lost.load(Ordering::SeqCst))
    }

    pub fn start_with(&mut self, monitor: PhysRect, vp: ViewportF) -> Result<(), String> {
        self.stop();
        if monitor.is_empty() {
            return Err("empty monitor".into());
        }
        let live = GpuWorkerLive::start("dxgi magnifier", "ink-dxgi-magnifier", vp, move |s, init_tx, hide_tx, done_tx| {
            run_dxgi_worker(monitor, vp, s, init_tx, hide_tx, done_tx);
        })?;
        self.live = Some(live);
        Ok(())
    }

    pub fn update_vp(&mut self, vp: ViewportF) -> Result<(), String> {
        let Some(live) = &self.live else {
            return Err("dxgi magnifier not active".into());
        };
        if let Err(e) = live.update_vp(vp) {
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

    pub fn hide_paused(&mut self) {
        if let Some(l) = self.live.as_ref() {
            l.hide_paused();
        }
    }

    pub fn resume_visual(&mut self, vp: ViewportF, overlay_hwnd: isize) -> Result<(), String> {
        self.live.as_ref().ok_or("dxgi magnifier not active")?.resume_visual(vp, overlay_hwnd)
    }

    pub fn finish_resume(&mut self, vp: ViewportF) -> Result<u32, String> {
        self.live.as_ref().ok_or("dxgi magnifier not active")?.finish_resume(vp)
    }

    pub fn stop(&mut self) {
        if let Some(live) = self.live.take() {
            live.stop();
        }
    }
}

impl Drop for DxgiMagnifier {
    fn drop(&mut self) {
        self.stop();
    }
}

fn run_wgc_worker(
    monitor: PhysRect,
    initial_vp: ViewportF,
    shared: Arc<SharedState>,
    init_tx: mpsc::Sender<Result<isize, String>>,
    hide_tx: mpsc::Sender<()>,
    done_tx: mpsc::Sender<()>,
) {
    // SAFETY: 스레드 시작 시 DPI 문맥·WinRT 아파트를 초기화하고, `_ro`가 `pipe`보다 나중에 drop되어 WinRT 짝을 맞춘다.
    let _ro = unsafe {
        let _ = SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        match RoInitialize(RO_INIT_MULTITHREADED) {
            Ok(()) => RoGuard(true),
            Err(e) if e.code() == RPC_E_CHANGED_MODE => RoGuard(false),
            Err(e) => {
                let _ = init_tx.send(Err(format!("RoInitialize: {:#010x}", e.code().0)));
                let _ = hide_tx.send(());
                let _ = done_tx.send(());
                return;
            }
        }
    };
    let mut pipe = match WgcPipeline::create(monitor) {
        Ok(p) => p,
        Err(e) => {
            let _ = init_tx.send(Err(e));
            let _ = hide_tx.send(());
            let _ = done_tx.send(());
            return;
        }
    };
    let qpf = qpc_freq();
    let mut last_frame_ts: Option<(i64, i64)> = None;
    let deadline = Instant::now() + FIRST_FRAME_WAIT;
    let mut got_first = false;
    while Instant::now() < deadline && !shared.stop.load(Ordering::SeqCst) {
        match pipe.drain_latest_frame(0, qpf, &mut last_frame_ts) {
            Ok(true) => {
                got_first = true;
                break;
            }
            Ok(false) => std::thread::sleep(Duration::from_millis(2)),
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
        let _ = init_tx.send(Err("wgc first frame timed out".into()));
        let _ = hide_tx.send(());
        let _ = done_tx.send(());
        return;
    }

    let out_w = monitor.w.max(1) as u32;
    let out_h = monitor.h.max(1) as u32;
    if !pipe.presenter.wait_swapchain(32) {
        pipe.hide_and_close();
        let _ = init_tx.send(Err("wgc swapchain wait timed out".into()));
        let _ = hide_tx.send(());
        let _ = done_tx.send(());
        return;
    }
    if let Err(e) = pipe.presenter.render(initial_vp, out_w, out_h) {
        pipe.hide_and_close();
        let _ = init_tx.send(Err(format!("wgc initial render failed: {:#010x}", e.code().0)));
        let _ = hide_tx.send(());
        let _ = done_tx.send(());
        return;
    }
    pipe.presenter.show();
    let _ = init_tx.send(Ok(pipe.presenter.hwnd.0 as isize));

    let mut rendered_vp: Option<ViewportF> = Some(initial_vp);
    let mut pending_present = false;
    let mut resume_floor: Option<(i64, Instant)> = None;
    let mut paused = false;
    'worker: loop {
        if shared.stop.load(Ordering::SeqCst) || pipe.closed.load(Ordering::SeqCst) {
            if pipe.closed.load(Ordering::SeqCst) && !shared.stop.load(Ordering::SeqCst) {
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
                    let _ = reply.send(pipe.presenter.read_original_frame(0));
                }
                Cmd::Pause { reply } => {
                    paused = true;
                    let _ = reply.send(Ok(()));
                }
                Cmd::HidePaused { reply } => {
                    pipe.presenter.hide();
                    let _ = reply.send(());
                }
                Cmd::ResumeVisual { vp, overlay_hwnd, reply } => {
                    shared.set_viewport(vp);
                    let _ = pipe.presenter.wait_swapchain(32);
                    let res = match pipe.presenter.render(vp, out_w, out_h) {
                        Ok(()) => {
                            rendered_vp = Some(vp);
                            pending_present = false;
                            pipe.presenter.show_behind(overlay_hwnd);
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
                Cmd::FinishResume { vp, reply } => {
                    unsafe {
                        let _ = DwmFlush();
                    }
                    let mut drained = 0u32;
                    while let Ok(f) = pipe.pool.TryGetNextFrame() {
                        let ts = f.SystemRelativeTime().map(|t| t.Duration).unwrap_or(0);
                        last_frame_ts = Some((ts, qpc_to_100ns(qpc_now(), qpf)));
                        let _ = f.Close();
                        drained += 1;
                    }
                    let floor = compute_wgc_resume_floor(last_frame_ts, qpc_to_100ns(qpc_now(), qpf));
                    resume_floor = Some((floor, Instant::now() + RESUME_FRESH_DEADLINE));
                    shared.set_viewport(vp);
                    pipe.presenter.show();
                    paused = false;
                    let _ = reply.send(Ok(drained));
                }
            }
        }

        if paused {
            std::thread::sleep(IDLE_SLEEP);
            continue;
        }

        let (vp, heartbeat) = shared.latest();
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
        let new_tex = match pipe.drain_latest_frame(min_ts, qpf, &mut last_frame_ts) {
            Ok(changed) => {
                if changed {
                    resume_floor = None;
                }
                changed
            }
            Err(e) => {
                log::warn!("wgc magnifier frame error: {e}");
                shared.lost.store(true, Ordering::SeqCst);
                break;
            }
        };
        let vp_changed = vp_differs(rendered_vp, vp);
        pending_present = update_pending_present(pending_present, new_tex, vp_changed, false);

        if pending_present {
            if !pipe.presenter.wait_swapchain(32) {
                continue;
            }
            match pipe.presenter.render(vp, out_w, out_h) {
                Ok(()) => {
                    rendered_vp = Some(vp);
                    pending_present = update_pending_present(pending_present, false, false, true);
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
            std::thread::sleep(IDLE_SLEEP);
        }
    }

    pipe.presenter.hide();
    let _ = hide_tx.send(());
    pipe.close();
    let _ = done_tx.send(());
}

fn run_dxgi_worker(
    monitor: PhysRect,
    initial_vp: ViewportF,
    shared: Arc<SharedState>,
    init_tx: mpsc::Sender<Result<isize, String>>,
    hide_tx: mpsc::Sender<()>,
    done_tx: mpsc::Sender<()>,
) {
    // SAFETY: Per-Monitor DPI v2 설정.
    unsafe {
        let _ = SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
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
    if !pipe.presenter.wait_swapchain(32) {
        pipe.hide_and_close();
        let _ = init_tx.send(Err("dxgi swapchain wait timed out".into()));
        let _ = hide_tx.send(());
        let _ = done_tx.send(());
        return;
    }
    if let Err(e) = pipe.presenter.render(initial_vp, out_w, out_h) {
        pipe.hide_and_close();
        let _ = init_tx.send(Err(format!("dxgi initial render failed: {:#010x}", e.code().0)));
        let _ = hide_tx.send(());
        let _ = done_tx.send(());
        return;
    }
    pipe.presenter.show();
    let _ = init_tx.send(Ok(pipe.presenter.hwnd.0 as isize));

    let mut rendered_vp: Option<ViewportF> = Some(initial_vp);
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
                    paused = true;
                    let _ = reply.send(Ok(()));
                }
                Cmd::HidePaused { reply } => {
                    pipe.presenter.hide();
                    let _ = reply.send(());
                }
                Cmd::ResumeVisual { vp, overlay_hwnd, reply } => {
                    shared.set_viewport(vp);
                    let _ = pipe.presenter.wait_swapchain(32);
                    let res = match pipe.presenter.render(vp, out_w, out_h) {
                        Ok(()) => {
                            rendered_vp = Some(vp);
                            pending_present = false;
                            pipe.presenter.show_behind(overlay_hwnd);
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
                Cmd::FinishResume { vp, reply } => {
                    unsafe {
                        let _ = DwmFlush();
                    }
                    pipe.dupl.drain_stale();
                    resume_floor = Some((qpc_now(), Instant::now() + RESUME_FRESH_DEADLINE));
                    shared.set_viewport(vp);
                    pipe.presenter.show();
                    paused = false;
                    let _ = reply.send(Ok(0));
                }
            }
        }

        if paused {
            std::thread::sleep(IDLE_SLEEP);
            continue;
        }

        let (vp, heartbeat) = shared.latest();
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
        let new_tex = match pipe.dupl.acquire_into(8, min_qpc, &mut pipe.presenter.cached) {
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
        let vp_changed = vp_differs(rendered_vp, vp);
        pending_present = update_pending_present(pending_present, new_tex, vp_changed, false);

        if pending_present {
            if !pipe.presenter.wait_swapchain(32) {
                continue;
            }
            match pipe.presenter.render(vp, out_w, out_h) {
                Ok(()) => {
                    rendered_vp = Some(vp);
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
            std::thread::sleep(IDLE_SLEEP);
        }
    }

    pipe.presenter.hide();
    let _ = hide_tx.send(());
    pipe.close();
    let _ = done_tx.send(());
}

// ───────────── GPU 백엔드용 시스템 커서 숨김 (`Smooth`/`Instant`) ─────────────

#[derive(Default)]
struct WinCursorHider {
    inited: bool,
    hidden: bool,
}

impl WinCursorHider {
    fn sync(&mut self, monitor: PhysRect, locked: bool, follow: FollowMode) {
        let want_hide = should_hide_system_cursor(locked, follow) && {
            let mut pt = windows_sys::Win32::Foundation::POINT { x: 0, y: 0 };
            // SAFETY: 출력 점 질의.
            let inside_pt = unsafe { windows_sys::Win32::UI::WindowsAndMessaging::GetCursorPos(&mut pt) != 0 };
            inside_pt && monitor.contains(PhysPoint { x: pt.x, y: pt.y })
        };
        if want_hide == self.hidden {
            return;
        }
        if want_hide {
            if !self.inited {
                // SAFETY: Magnification 커서 숨김 API 짝 초기화.
                if unsafe { windows_sys::Win32::UI::Magnification::MagInitialize() } == 0 {
                    return;
                }
                self.inited = true;
            }
            // SAFETY: 비고정 `Smooth`/`Instant` 중에만 원래 커서를 숨기고 HUD 벡터 커서를 쓴다.
            unsafe {
                let _ = windows_sys::Win32::UI::Magnification::MagShowSystemCursor(0);
            }
            self.hidden = true;
        } else {
            self.restore();
        }
    }

    fn restore(&mut self) {
        if self.hidden {
            // SAFETY: `sync`에서 숨긴 커서를 즉시 복구한다.
            unsafe {
                let _ = windows_sys::Win32::UI::Magnification::MagShowSystemCursor(1);
            }
            self.hidden = false;
        }
        if self.inited {
            // SAFETY: `MagInitialize`와 1:1 짝 해제.
            unsafe {
                let _ = windows_sys::Win32::UI::Magnification::MagUninitialize();
            }
            self.inited = false;
        }
    }
}

impl Drop for WinCursorHider {
    fn drop(&mut self) {
        self.restore();
    }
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
    cursor_hider: WinCursorHider,
    hook: Option<MouseHook>,
    session: Arc<AtomicU64>,
    active: WinZoomBackend,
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
            cursor_hider: WinCursorHider::default(),
            hook: None,
            session: Arc::new(AtomicU64::new(0)),
            active: WinZoomBackend::None,
            monitor_id: 0,
            last_monitor: PhysRect::new(0, 0, 0, 0),
            zorder_dirty: false,
        }
    }

    pub fn prewarm(&mut self) {
        self.win.prewarm();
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

    fn start_win_fallback(&mut self, monitor: PhysRect, frame: MagnifierFrame) -> Result<(), String> {
        self.cursor_hider.restore();
        self.win.set_exclude(self.exclude.clone());
        self.win.start_frame(monitor, frame)?;
        self.active = WinZoomBackend::Win;
        Ok(())
    }

    fn fallback_from_gpu(&mut self, frame: MagnifierFrame, reason: &str) -> Result<(), String> {
        log::info!("gpu zoom fallback ({reason})");
        self.cursor_hider.restore();
        match self.active {
            WinZoomBackend::Wgc => {
                self.wgc.stop();
                if self.dxgi.start_with(self.last_monitor, frame.viewport).is_ok() {
                    self.active = WinZoomBackend::Dxgi;
                    self.cursor_hider.sync(self.last_monitor, frame.locked, frame.follow);
                    self.zorder_dirty = true;
                    return Ok(());
                }
            }
            WinZoomBackend::Dxgi => {
                self.dxgi.stop();
            }
            WinZoomBackend::Win | WinZoomBackend::None => {}
        }
        self.start_win_fallback(self.last_monitor, frame)?;
        self.zorder_dirty = true;
        Ok(())
    }
}

impl Drop for WinZoomMagnifier {
    fn drop(&mut self) {
        self.stop();
    }
}

impl Magnifier for WinZoomMagnifier {
    fn set_share_compat(&mut self, compat: bool) {
        self.share_compat = compat;
    }

    fn needs_hud_pointer(&self, locked: bool, follow: FollowMode) -> bool {
        if self.active == WinZoomBackend::Win {
            return self.win.needs_hud_pointer(locked, follow);
        }
        needs_hud_pointer_for(self.active, locked, follow)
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
        };
        self.start_frame(monitor, frame)
    }

    fn start_frame(&mut self, monitor: PhysRect, frame: MagnifierFrame) -> Result<(), String> {
        self.stop();
        self.monitor_id = frame.monitor_id;
        self.last_monitor = monitor;
        self.session.store(frame.session, Ordering::SeqCst);

        let choice = select_win_backend(
            self.share_compat,
            borderless_allowed(),
            GraphicsCaptureSession::IsSupported().unwrap_or(false),
            true,
        );
        if choice == PrimaryGpuChoice::Wgc {
            match self.wgc.start_with(monitor, frame.viewport) {
                Ok(()) => {
                    self.active = WinZoomBackend::Wgc;
                    self.cursor_hider.sync(monitor, frame.locked, frame.follow);
                    self.hook = spawn_mouse_hook(monitor, self.session.clone(), self.on_hook.clone());
                    log::info!("live zoom started with WGC Shader v2 backend");
                    return Ok(());
                }
                Err(e) => log::info!("wgc zoom fallback to DXGI: {e}"),
            }
        }
        if choice != PrimaryGpuChoice::Win {
            match self.dxgi.start_with(monitor, frame.viewport) {
                Ok(()) => {
                    self.active = WinZoomBackend::Dxgi;
                    self.cursor_hider.sync(monitor, frame.locked, frame.follow);
                    self.hook = spawn_mouse_hook(monitor, self.session.clone(), self.on_hook.clone());
                    log::info!("live zoom started with DXGI Desktop Duplication Shader v2 backend");
                    return Ok(());
                }
                Err(e) => log::info!("dxgi zoom fallback to WinMagnifier: {e}"),
            }
        }
        self.start_win_fallback(monitor, frame)?;
        self.hook = spawn_mouse_hook(monitor, self.session.clone(), self.on_hook.clone());
        Ok(())
    }

    fn update(&mut self, source: PhysRect, scale: f64) -> Result<(), String> {
        let vp = ViewportF {
            ox: (source.x - self.last_monitor.x) as f64,
            oy: (source.y - self.last_monitor.y) as f64,
            scale,
        };
        match self.active {
            WinZoomBackend::Wgc => self.wgc.update_vp(vp),
            WinZoomBackend::Dxgi => self.dxgi.update_vp(vp),
            WinZoomBackend::Win => self.win.update(source, scale),
            WinZoomBackend::None => Err("magnifier not active".into()),
        }
    }

    fn update_frame(&mut self, frame: MagnifierFrame) -> Result<(), String> {
        self.session.store(frame.session, Ordering::SeqCst);
        match self.active {
            WinZoomBackend::Wgc => {
                if let Err(e) = self.wgc.update_vp(frame.viewport) {
                    return self.fallback_from_gpu(frame, &e);
                }
                self.cursor_hider.sync(self.last_monitor, frame.locked, frame.follow);
                Ok(())
            }
            WinZoomBackend::Dxgi => {
                if let Err(e) = self.dxgi.update_vp(frame.viewport) {
                    return self.fallback_from_gpu(frame, &e);
                }
                self.cursor_hider.sync(self.last_monitor, frame.locked, frame.follow);
                Ok(())
            }
            WinZoomBackend::Win => self.win.update_frame(frame),
            WinZoomBackend::None => Err("magnifier not active".into()),
        }
    }

    fn stop(&mut self) {
        self.stop_hook();
        self.cursor_hider.restore();
        match self.active {
            WinZoomBackend::Wgc => self.wgc.stop(),
            WinZoomBackend::Dxgi => self.dxgi.stop(),
            WinZoomBackend::Win => self.win.stop(),
            WinZoomBackend::None => {}
        }
        self.active = WinZoomBackend::None;
        self.zorder_dirty = false;
    }

    fn wait_hidden(&mut self) {
        let _ = unsafe { DwmFlush() };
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
        self.cursor_hider.restore();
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

    fn hide_paused(&mut self) {
        match self.active {
            WinZoomBackend::Wgc => self.wgc.hide_paused(),
            WinZoomBackend::Dxgi => self.dxgi.hide_paused(),
            WinZoomBackend::Win | WinZoomBackend::None => {}
        }
    }

    fn mark_draw_visible(&mut self) {
        if let Some(h) = &self.hook {
            h.mark_draw_visible();
        }
    }

    fn resume_frame(&mut self, frame: MagnifierFrame, overlay_hint: Option<isize>) -> Result<(), String> {
        self.session.store(frame.session, Ordering::SeqCst);
        let hint = overlay_hint.unwrap_or(0);
        match self.active {
            WinZoomBackend::Wgc => {
                self.wgc.resume_visual(frame.viewport, hint)?;
                if let Some(h) = &self.hook {
                    h.arm_return_from_draw();
                }
                Ok(())
            }
            WinZoomBackend::Dxgi => {
                self.dxgi.resume_visual(frame.viewport, hint)?;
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

    fn finish_resume(&mut self, frame: MagnifierFrame) {
        match self.active {
            WinZoomBackend::Wgc => {
                match self.wgc.finish_resume(frame.viewport) {
                    Ok(drained) => log::debug!("zoom_draw wgc resume drained={drained}"),
                    Err(e) => log::warn!("wgc finish_resume failed: {e}"),
                }
                self.cursor_hider.sync(self.last_monitor, frame.locked, frame.follow);
            }
            WinZoomBackend::Dxgi => {
                match self.dxgi.finish_resume(frame.viewport) {
                    Ok(drained) => log::debug!("zoom_draw dxgi resume drained={drained}"),
                    Err(e) => log::warn!("dxgi finish_resume failed: {e}"),
                }
                self.cursor_hider.sync(self.last_monitor, frame.locked, frame.follow);
            }
            WinZoomBackend::Win => self.win.finish_resume(frame),
            WinZoomBackend::None => {}
        }
    }

    fn supports_click_draw(&self) -> bool {
        self.active == WinZoomBackend::None || self.hook.is_some()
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
    use ink_domain::zoom_filter::{FLAG_HDR_TONEMAP, FLAG_PASSTHROUGH};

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
    fn hud_포인터_요청은_gpu와_win_모두_비고정_smooth_instant일때_true() {
        let mut z = WinZoomMagnifier::new(|_| {});
        assert_eq!(z.active, WinZoomBackend::None);
        assert!(!z.needs_hud_pointer(false, FollowMode::Smooth));

        for active in [WinZoomBackend::Wgc, WinZoomBackend::Dxgi, WinZoomBackend::Win] {
            z.active = active;
            assert!(!z.needs_hud_pointer(false, FollowMode::Pointer));
            assert!(z.needs_hud_pointer(false, FollowMode::Smooth));
            assert!(z.needs_hud_pointer(false, FollowMode::Instant));
            assert!(!z.needs_hud_pointer(true, FollowMode::Smooth));
            assert!(!z.needs_hud_pointer(true, FollowMode::Instant));
        }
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
}
