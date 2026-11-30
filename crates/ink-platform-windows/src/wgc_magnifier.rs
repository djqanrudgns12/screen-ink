//! 고화질 실시간 확대(Alt+2) WGC + D3D11 Flip-Model 어댑터 및 백엔드 선택기 (`WinZoomMagnifier`).
//!
//! - **전용 D3D11 장치**: F3 녹화(`gpu::shared()`)와 즉시 컨텍스트 경합이 없도록 독립 `ID3D11Device`를 쓴다.
//! - **1.0× 무손실 패스스루 + >1.0× Anti-Ringing Catmull-Rom 셰이더**:
//!   - 1.0배율에서는 `srcTex.Load`로 1:1 비트 완전 일치를 보장한다.
//!   - 확대 배율에서는 정확한 `+0.5` 픽셀 중심 매핑과 중심 2×2 최소·최대값 클램프 기반 Catmull-Rom 4×4 보간으로
//!     한글/글자 경계 링잉과 ClearType RGB 번짐 없이 선명하게 그린다(`cas_strength = 0.0`).
//! - **실수 서브픽셀 연속 원점 (`ViewportF`)**: `ZoomInput`/틱의 실수 원점을 매 프레임 Atomic/Lock-free에 가깝게 GPU 상수 버퍼에 실어
//!   정수 1px 톱니 떨림 없이 부드럽게 움직인다.
//! - **무한 거울 차단 및 테두리 검사**: 창을 보이기 전에 `SetWindowDisplayAffinity(WDA_EXCLUDEFROMCAPTURE)`와
//!   `AppCapability("graphicsCaptureWithoutBorder")` 허용을 검증하며, 실패하거나 `zoom.shareCompat == true`이면
//!   강화된 `WinMagnifier`로 투명하게 폴백한다.

use crate::magnifier::{spawn_mouse_hook, HookFn, MouseHook, WinMagnifier, ZoomHookEvent};
use ink_app::{Frame, Magnifier, MagnifierFrame, PauseOutcome};
use ink_domain::geometry::PhysRect;
use ink_domain::zoom::{FollowMode, ViewportF};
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
use windows::Win32::Graphics::Direct3D::{D3D_DRIVER_TYPE_HARDWARE, D3D11_PRIMITIVE_TOPOLOGY_TRIANGLELIST, D3D_SRV_DIMENSION_TEXTURE2D};
use windows::Win32::Graphics::Direct3D::Fxc::D3DCompile;
use windows::Win32::Graphics::Direct3D11::{
    D3D11CreateDevice, ID3D11Buffer, ID3D11Device, ID3D11DeviceContext, ID3D11PixelShader, ID3D11RenderTargetView, ID3D11ShaderResourceView, ID3D11Texture2D,
    ID3D11VertexShader, D3D11_BIND_CONSTANT_BUFFER, D3D11_BIND_SHADER_RESOURCE, D3D11_BOX, D3D11_BUFFER_DESC, D3D11_CPU_ACCESS_READ, D3D11_CPU_ACCESS_WRITE,
    D3D11_CREATE_DEVICE_BGRA_SUPPORT, D3D11_MAP_READ, D3D11_MAP_WRITE_DISCARD, D3D11_MAPPED_SUBRESOURCE, D3D11_SDK_VERSION, D3D11_SHADER_RESOURCE_VIEW_DESC,
    D3D11_SHADER_RESOURCE_VIEW_DESC_0, D3D11_TEX2D_SRV, D3D11_TEXTURE2D_DESC, D3D11_USAGE_DEFAULT, D3D11_USAGE_DYNAMIC, D3D11_USAGE_STAGING, D3D11_VIEWPORT,
};
use windows::Win32::Graphics::Dwm::DwmFlush;
use windows::Win32::Graphics::Dxgi::Common::{DXGI_ALPHA_MODE_IGNORE, DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_SAMPLE_DESC};
use windows::Win32::Graphics::Dxgi::{
    IDXGIAdapter, IDXGIDevice, IDXGIFactory2, IDXGISwapChain1, IDXGISwapChain2, DXGI_ERROR_DEVICE_RESET, DXGI_ERROR_DEVICE_REMOVED, DXGI_MWA_NO_ALT_ENTER,
    DXGI_PRESENT, DXGI_SCALING_STRETCH, DXGI_SWAP_CHAIN_DESC1, DXGI_SWAP_CHAIN_FLAG_FRAME_LATENCY_WAITABLE_OBJECT, DXGI_SWAP_EFFECT_FLIP_DISCARD,
    DXGI_USAGE_RENDER_TARGET_OUTPUT,
};
use windows::Win32::Graphics::Gdi::{EnumDisplayMonitors, GetMonitorInfoW, MonitorFromPoint, HDC, HMONITOR, MONITORINFO, MONITOR_DEFAULTTONEAREST};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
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
const WGC_CLASS: windows::core::PCWSTR = windows::core::w!("ScreenInkWgcMagnifierHost");

const HLSL_SHADER: &str = r#"
cbuffer Params : register(b0) {
    float2 ox_oy;
    float inv_scale;
    uint passthrough;
    float2 tex_size;
    float2 out_size;
    float cas_strength;
    float3 _pad;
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

float4 catmull_weights(float f) {
    float f2 = f * f;
    float f3 = f2 * f;
    return float4(
        -0.5 * f + f2 - 0.5 * f3,
        1.0 - 2.5 * f2 + 1.5 * f3,
        0.5 * f + 2.0 * f2 - 1.5 * f3,
        -0.5 * f2 + 0.5 * f3
    );
}

float3 load_px(int2 p, int2 max_p) {
    return srcTex.Load(int3(clamp(p, int2(0, 0), max_p), 0)).rgb;
}

float4 ps_main(VSOut i) : SV_TARGET {
    int2 max_p = int2(tex_size) - int2(1, 1);
    if (passthrough != 0u) {
        return float4(load_px(int2(i.pos.xy), max_p), 1.0);
    }
    float2 src_px = ox_oy + i.pos.xy * inv_scale;
    float2 tc = src_px - 0.5;
    int2 base = int2(floor(tc));
    float2 f = tc - float2(base);

    float4 wx = catmull_weights(f.x);
    float4 wy = catmull_weights(f.y);

    float3 c = float3(0.0, 0.0, 0.0);
    [unroll]
    for (int dy = -1; dy <= 2; dy++) {
        float3 row = float3(0.0, 0.0, 0.0);
        [unroll]
        for (int dx = -1; dx <= 2; dx++) {
            row += load_px(base + int2(dx, dy), max_p) * wx[dx + 1];
        }
        c += row * wy[dy + 1];
    }

    float3 p00 = load_px(base, max_p);
    float3 p10 = load_px(base + int2(1, 0), max_p);
    float3 p01 = load_px(base + int2(0, 1), max_p);
    float3 p11 = load_px(base + int2(1, 1), max_p);
    float3 cmin = min(min(p00, p10), min(p01, p11));
    float3 cmax = max(max(p00, p10), max(p01, p11));
    return float4(clamp(c, cmin, cmax), 1.0);
}
"#;

// ───────────── 순수 계산 (단위 테스트 대상) ─────────────

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MagnifierCBuffer {
    pub ox: f32,
    pub oy: f32,
    pub inv_scale: f32,
    pub passthrough: u32,
    pub tex_w: f32,
    pub tex_h: f32,
    pub out_w: f32,
    pub out_h: f32,
    pub cas_strength: f32,
    pub _pad: [f32; 3],
}

/// 1.0배율 + 원점 0 + 동일 해상도일 때만 1:1 무손실 패스스루를 켠다.
pub fn build_cbuffer(vp: ViewportF, tex_size: (u32, u32), out_size: (u32, u32)) -> MagnifierCBuffer {
    let scale = if vp.scale.is_finite() && vp.scale >= 1.0 { vp.scale } else { 1.0 };
    let passthrough = u32::from(
        (scale - 1.0).abs() < 1e-4
            && vp.ox.abs() < 1e-3
            && vp.oy.abs() < 1e-3
            && tex_size == out_size
            && tex_size.0 > 0
            && tex_size.1 > 0,
    );
    MagnifierCBuffer {
        ox: vp.ox as f32,
        oy: vp.oy as f32,
        inv_scale: (1.0 / scale) as f32,
        passthrough,
        tex_w: tex_size.0.max(1) as f32,
        tex_h: tex_size.1.max(1) as f32,
        out_w: out_size.0.max(1) as f32,
        out_h: out_size.1.max(1) as f32,
        cas_strength: 0.0,
        _pad: [0.0; 3],
    }
}

/// WGC 백엔드 선택 정책: 화면 공유 호환 모드가 꺼져 있고 테두리 없는 WGC가 허용될 때만 사용.
pub fn should_use_wgc(share_compat: bool, borderless_allowed: bool, wgc_supported: bool) -> bool {
    !share_compat && borderless_allowed && wgc_supported
}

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

// ───────────── WGC + D3D11 일꾼 ─────────────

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

struct WgcInitGuard {
    hwnd: Option<HWND>,
    waitable: Option<HANDLE>,
    item: Option<(GraphicsCaptureItem, i64)>,
    pool: Option<Direct3D11CaptureFramePool>,
    session: Option<GraphicsCaptureSession>,
}

impl Drop for WgcInitGuard {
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
        if let Some(h) = self.waitable.take() {
            if !h.is_invalid() {
                unsafe {
                    let _ = CloseHandle(h);
                }
            }
        }
        if let Some(hwnd) = self.hwnd.take() {
            unsafe {
                let _ = DestroyWindow(hwnd);
            }
        }
    }
}

struct WgcPipeline {
    device: ID3D11Device,
    context: ID3D11DeviceContext,
    winrt: IDirect3DDevice,
    swapchain: IDXGISwapChain2,
    waitable: HANDLE,
    rtv: ID3D11RenderTargetView,
    vs: ID3D11VertexShader,
    ps: ID3D11PixelShader,
    cb: ID3D11Buffer,
    hwnd: HWND,
    item: GraphicsCaptureItem,
    closed_token: i64,
    closed: Arc<AtomicBool>,
    pool: Direct3D11CaptureFramePool,
    pool_size: windows::Graphics::SizeInt32,
    session: GraphicsCaptureSession,
    cached_tex: Option<(u32, u32, ID3D11Texture2D, ID3D11ShaderResourceView)>,
    staging: Option<(u32, u32, ID3D11Texture2D)>,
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

        // 전용 D3D11 장치 생성(F3 녹화 공용 장치와 분리)
        let mut device = None;
        let mut context = None;
        // SAFETY: 출력 두 개가 모두 채워지면 성공.
        unsafe {
            D3D11CreateDevice(
                None,
                D3D_DRIVER_TYPE_HARDWARE,
                HMODULE::default(),
                D3D11_CREATE_DEVICE_BGRA_SUPPORT,
                None,
                D3D11_SDK_VERSION,
                Some(&mut device),
                None,
                Some(&mut context),
            )
            .map_err(hr("D3D11CreateDevice"))?;
        }
        let device = device.ok_or("d3d11 device missing")?;
        let context = context.ok_or("d3d11 context missing")?;
        let dxgi_dev: IDXGIDevice = device.cast().map_err(hr("IDXGIDevice"))?;
        let winrt: IDirect3DDevice = unsafe { CreateDirect3D11DeviceFromDXGIDevice(&dxgi_dev) }
            .map_err(hr("CreateDirect3D11DeviceFromDXGIDevice"))?
            .cast()
            .map_err(hr("IDirect3DDevice"))?;

        // 창 등록 및 숨김 생성 + WDA_EXCLUDEFROMCAPTURE 검증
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
                windows::core::w!("screen-ink wgc magnifier"),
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
        let mut guard = WgcInitGuard {
            hwnd: Some(hwnd),
            waitable: None,
            item: None,
            pool: None,
            session: None,
        };

        // 무한 거울 방지: 창을 보이기 전에 반드시 WDA_EXCLUDEFROMCAPTURE 적용 검증
        unsafe { SetWindowDisplayAffinity(hwnd, WDA_EXCLUDEFROMCAPTURE) }.map_err(hr("WDA_EXCLUDEFROMCAPTURE failed"))?;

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
            ByteWidth: std::mem::size_of::<MagnifierCBuffer>() as u32,
            Usage: D3D11_USAGE_DYNAMIC,
            BindFlags: D3D11_BIND_CONSTANT_BUFFER.0 as u32,
            CPUAccessFlags: D3D11_CPU_ACCESS_WRITE.0 as u32,
            MiscFlags: 0,
            StructureByteStride: 0,
        };
        let mut cb = None;
        unsafe { device.CreateBuffer(&cb_desc, None, Some(&mut cb)) }.map_err(hr("CreateBuffer"))?;
        let cb = cb.ok_or("cb missing")?;

        // WGC 모니터 캡처 항목·Closed 감시·프레임 풀·세션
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
        let _ = session.SetIsCursorCaptureEnabled(false);
        session.StartCapture().map_err(hr("StartCapture"))?;

        // 소유권 이관
        guard.item = None;
        guard.session = None;
        guard.pool = None;
        guard.waitable = None;
        guard.hwnd = None;

        Ok(Self {
            device,
            context,
            winrt,
            swapchain,
            waitable,
            rtv,
            vs,
            ps,
            cb,
            hwnd,
            item,
            closed_token,
            closed,
            pool,
            pool_size: size,
            session,
            cached_tex: None,
            staging: None,
        })
    }

    fn drain_latest_frame(&mut self) -> Result<bool, String> {
        let mut latest: Option<Direct3D11CaptureFrame> = None;
        loop {
            match self.pool.TryGetNextFrame() {
                Ok(f) => {
                    if let Some(prev) = latest.replace(f) {
                        let _ = prev.Close();
                    }
                }
                Err(e) if e.code().0 == 0 => break,
                Err(e) => {
                    if let Some(prev) = latest {
                        let _ = prev.Close();
                    }
                    return Err(format!("TryGetNextFrame: {:#010x}", e.code().0));
                }
            }
        }
        let Some(frame) = latest else {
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
        let need_new = self.cached_tex.as_ref().map_or(true, |(w, h, _, _)| *w != cw || *h != ch);
        if need_new {
            let tdesc = D3D11_TEXTURE2D_DESC {
                Width: cw,
                Height: ch,
                MipLevels: 1,
                ArraySize: 1,
                Format: DXGI_FORMAT_B8G8R8A8_UNORM,
                SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                Usage: D3D11_USAGE_DEFAULT,
                BindFlags: D3D11_BIND_SHADER_RESOURCE.0 as u32,
                CPUAccessFlags: 0,
                MiscFlags: 0,
            };
            let mut tex = None;
            unsafe { self.device.CreateTexture2D(&tdesc, None, Some(&mut tex)) }.map_err(hr("cached CreateTexture2D"))?;
            let tex = tex.ok_or("cached tex missing")?;
            let srv_desc = D3D11_SHADER_RESOURCE_VIEW_DESC {
                Format: DXGI_FORMAT_B8G8R8A8_UNORM,
                ViewDimension: D3D_SRV_DIMENSION_TEXTURE2D,
                Anonymous: D3D11_SHADER_RESOURCE_VIEW_DESC_0 {
                    Texture2D: D3D11_TEX2D_SRV { MostDetailedMip: 0, MipLevels: 1 },
                },
            };
            let mut srv = None;
            unsafe { self.device.CreateShaderResourceView(&tex, Some(&srv_desc), Some(&mut srv)) }.map_err(hr("CreateShaderResourceView"))?;
            let srv = srv.ok_or("srv missing")?;
            self.cached_tex = Some((cw, ch, tex, srv));
        }
        let Some((_, _, dst, _)) = &self.cached_tex else { return Ok(cs) };
        let bx = D3D11_BOX { left: 0, top: 0, front: 0, right: cw, bottom: ch, back: 1 };
        unsafe {
            self.context.CopySubresourceRegion(dst, 0, 0, 0, 0, &src, 0, Some(&bx));
        }
        Ok(cs)
    }

    fn render(&self, vp: ViewportF, out_w: u32, out_h: u32) -> Result<(), windows::core::Error> {
        let Some((tw, th, _, ref srv)) = self.cached_tex else {
            return Ok(());
        };
        let params = build_cbuffer(vp, (tw, th), (out_w, out_h));
        unsafe {
            let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
            self.context.Map(&self.cb, 0, D3D11_MAP_WRITE_DISCARD, 0, Some(&mut mapped))?;
            std::ptr::copy_nonoverlapping(&params as *const MagnifierCBuffer, mapped.pData as *mut MagnifierCBuffer, 1);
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
            let srvs = [Some(srv.clone())];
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
        let (w, h, tex, _) = self.cached_tex.as_ref()?.clone();
        let need_new = self.staging.as_ref().map_or(true, |(sw, sh, _)| *sw != w || *sh != h);
        if need_new {
            let desc = D3D11_TEXTURE2D_DESC {
                Width: w,
                Height: h,
                MipLevels: 1,
                ArraySize: 1,
                Format: DXGI_FORMAT_B8G8R8A8_UNORM,
                SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                Usage: D3D11_USAGE_STAGING,
                BindFlags: 0,
                CPUAccessFlags: D3D11_CPU_ACCESS_READ.0 as u32,
                MiscFlags: 0,
            };
            let mut st = None;
            unsafe { self.device.CreateTexture2D(&desc, None, Some(&mut st)) }.ok()?;
            self.staging = Some((w, h, st?));
        }
        let staging = self.staging.as_ref()?.2.clone();
        let mut out = vec![0u8; (w as usize) * (h as usize) * 4];
        unsafe {
            self.context.CopyResource(&staging, &tex);
            let mut m = D3D11_MAPPED_SUBRESOURCE::default();
            self.context.Map(&staging, 0, D3D11_MAP_READ, 0, Some(&mut m)).ok()?;
            let row_bytes = (w as usize) * 4;
            for y in 0..(h as usize) {
                let src = std::slice::from_raw_parts((m.pData as *const u8).add(y * m.RowPitch as usize), row_bytes);
                let dst = &mut out[y * row_bytes..(y + 1) * row_bytes];
                dst.copy_from_slice(src);
                for px in dst.chunks_exact_mut(4) {
                    px[3] = 255;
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

    fn show(&self, monitor: PhysRect) {
        self.show_behind(monitor, 0);
    }

    fn show_behind(&self, monitor: PhysRect, overlay_hwnd: isize) {
        unsafe {
            let after = if overlay_hwnd != 0 { HWND(overlay_hwnd as *mut c_void) } else { HWND_TOPMOST };
            let _ = ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
            let _ = SetWindowPos(
                self.hwnd,
                Some(after),
                monitor.x,
                monitor.y,
                monitor.w.max(1),
                monitor.h.max(1),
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
        let _ = self.item.RemoveClosed(self.closed_token);
        unsafe {
            let _ = self.session.Close();
            let _ = self.pool.Close();
            if !self.waitable.is_invalid() {
                let _ = CloseHandle(self.waitable);
            }
            let _ = DestroyWindow(self.hwnd);
        }
        drop(self.winrt);
    }

    fn hide_and_close(self) {
        self.hide();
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

struct WgcLive {
    shared: Arc<SharedState>,
    hwnd: isize,
    hide_rx: mpsc::Receiver<()>,
    done_rx: mpsc::Receiver<()>,
    join: Option<JoinHandle<()>>,
}

/// WGC + D3D11 돋보기. 초기화·렌더 실패 시 `start_frame`이 `Err`를 돌려 폴백하게 한다.
pub struct WgcMagnifier {
    live: Option<WgcLive>,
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

    pub fn start_with(&mut self, monitor: PhysRect, vp: ViewportF) -> Result<(), String> {
        self.stop();
        if monitor.is_empty() {
            return Err("empty monitor".into());
        }
        let shared = Arc::new(SharedState {
            viewport: Mutex::new((vp, Instant::now())),
            cmds: Mutex::new(Vec::new()),
            lost: AtomicBool::new(false),
            stop: AtomicBool::new(false),
        });
        let (init_tx, init_rx) = mpsc::channel::<Result<isize, String>>();
        let (hide_tx, hide_rx) = mpsc::channel::<()>();
        let (done_tx, done_rx) = mpsc::channel::<()>();
        let s = shared.clone();
        let join = std::thread::Builder::new()
            .name("ink-wgc-magnifier".into())
            .spawn(move || run_wgc_worker(monitor, vp, s, init_tx, hide_tx, done_tx))
            .map_err(|e| format!("wgc magnifier thread: {e}"))?;
        match init_rx.recv_timeout(FIRST_FRAME_WAIT + CMD_WAIT) {
            Ok(Ok(hwnd)) => {
                self.live = Some(WgcLive {
                    shared,
                    hwnd,
                    hide_rx,
                    done_rx,
                    join: Some(join),
                });
                Ok(())
            }
            Ok(Err(e)) => {
                shared.stop.store(true, Ordering::SeqCst);
                let _ = join.join();
                Err(e)
            }
            Err(_) => {
                shared.stop.store(true, Ordering::SeqCst);
                shared.push_cmd(Cmd::Stop);
                drop(join);
                Err("wgc magnifier start timed out".into())
            }
        }
    }

    pub fn update_vp(&mut self, vp: ViewportF) -> Result<(), String> {
        let Some(live) = &self.live else {
            return Err("wgc magnifier not active".into());
        };
        if live.shared.lost.load(Ordering::SeqCst) {
            self.stop();
            return Err("wgc magnifier lost".into());
        }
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
        rx.recv_timeout(CMD_WAIT).map_err(|_| "wgc pause timed out".to_string())?
    }

    pub fn hide_paused(&mut self) {
        let Some(live) = self.live.as_ref() else { return };
        let (tx, rx) = mpsc::channel();
        live.shared.push_cmd(Cmd::HidePaused { reply: tx });
        let _ = rx.recv_timeout(Duration::from_millis(200));
    }

    pub fn resume_visual(&mut self, vp: ViewportF, overlay_hwnd: isize) -> Result<(), String> {
        let live = self.live.as_ref().ok_or("wgc magnifier not active")?;
        if live.shared.lost.load(Ordering::SeqCst) {
            return Err("wgc magnifier lost".into());
        }
        let (tx, rx) = mpsc::channel();
        live.shared.push_cmd(Cmd::ResumeVisual { vp, overlay_hwnd, reply: tx });
        rx.recv_timeout(CMD_WAIT).map_err(|_| "wgc resume visual timed out".to_string())?
    }

    pub fn finish_resume(&mut self, vp: ViewportF) -> Result<u32, String> {
        let live = self.live.as_ref().ok_or("wgc magnifier not active")?;
        if live.shared.lost.load(Ordering::SeqCst) {
            return Err("wgc magnifier lost".into());
        }
        let (tx, rx) = mpsc::channel();
        live.shared.push_cmd(Cmd::FinishResume { vp, reply: tx });
        rx.recv_timeout(CMD_WAIT).map_err(|_| "wgc finish resume timed out".to_string())?
    }

    pub fn stop(&mut self) {
        let Some(mut live) = self.live.take() else { return };
        live.shared.stop.store(true, Ordering::SeqCst);
        live.shared.push_cmd(Cmd::Stop);
        // 창 숨김만 짧게(50 ms) 기다리고, 일꾼이 Present/Close에 걸려 있으면 비동기로 창을 숨긴 뒤 별도 스레드에서 회수한다.
        if live.hide_rx.recv_timeout(Duration::from_millis(50)).is_err() && live.hwnd != 0 {
            // SAFETY: 비동기 숨김은 일꾼 메시지 큐에 의존하지 않아 UI 스레드를 막지 않는다.
            unsafe {
                let _ = ShowWindowAsync(HWND(live.hwnd as *mut c_void), SW_HIDE);
            }
        }
        let _ = unsafe { DwmFlush() };
        if let Some(j) = live.join.take() {
            if live.done_rx.recv_timeout(Duration::from_millis(50)).is_ok() {
                let _ = j.join();
            } else {
                let _ = std::thread::Builder::new().name("ink-wgc-cleanup".into()).spawn(move || {
                    let _ = j.join();
                });
            }
        }
    }
}

impl Drop for WgcMagnifier {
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
    let deadline = Instant::now() + FIRST_FRAME_WAIT;
    let mut got_first = false;
    while Instant::now() < deadline && !shared.stop.load(Ordering::SeqCst) {
        match pipe.drain_latest_frame() {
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
    if !pipe.waitable.is_invalid() && unsafe { WaitForSingleObjectEx(pipe.waitable, 32, false) } != WAIT_OBJECT_0 {
        pipe.hide_and_close();
        let _ = init_tx.send(Err("wgc swapchain wait timed out".into()));
        let _ = hide_tx.send(());
        let _ = done_tx.send(());
        return;
    }
    if let Err(e) = pipe.render(initial_vp, out_w, out_h) {
        pipe.hide_and_close();
        let _ = init_tx.send(Err(format!("wgc initial render failed: {:#010x}", e.code().0)));
        let _ = hide_tx.send(());
        let _ = done_tx.send(());
        return;
    }
    pipe.show(monitor);
    let _ = init_tx.send(Ok(pipe.hwnd.0 as isize));

    let mut rendered_vp: Option<ViewportF> = Some(initial_vp);
    let mut paused = false;
    let mut msg = MSG::default();
    'worker: loop {
        if shared.stop.load(Ordering::SeqCst) || pipe.closed.load(Ordering::SeqCst) {
            if pipe.closed.load(Ordering::SeqCst) && !shared.stop.load(Ordering::SeqCst) {
                log::warn!("wgc magnifier capture item closed");
                shared.lost.store(true, Ordering::SeqCst);
            }
            break;
        }
        unsafe {
            while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
        for cmd in shared.drain_cmds() {
            match cmd {
                Cmd::Stop => break 'worker,
                Cmd::ReadFrame { reply } => {
                    let f = pipe.read_original_frame(0);
                    let _ = reply.send(f);
                }
                Cmd::Pause { reply } => {
                    paused = true;
                    let _ = reply.send(Ok(()));
                }
                Cmd::HidePaused { reply } => {
                    pipe.hide();
                    let _ = reply.send(());
                }
                Cmd::ResumeVisual { vp, overlay_hwnd, reply } => {
                    shared.set_viewport(vp);
                    if !pipe.waitable.is_invalid() {
                        let _ = unsafe { WaitForSingleObjectEx(pipe.waitable, 32, false) };
                    }
                    let res = match pipe.render(vp, out_w, out_h) {
                        Ok(()) => {
                            rendered_vp = Some(vp);
                            pipe.show_behind(monitor, overlay_hwnd);
                            Ok(())
                        }
                        Err(e) => {
                            if e.code() == DXGI_ERROR_DEVICE_REMOVED || e.code() == DXGI_ERROR_DEVICE_RESET {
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
                        let _ = f.Close();
                        drained += 1;
                    }
                    shared.set_viewport(vp);
                    pipe.show(monitor);
                    paused = false;
                    let _ = reply.send(Ok(drained));
                }
            }
        }

        // ZoomDraw 일시 정지 중에는 3초 워치독을 중단하고 깨끗한 cached_tex/화면 프레임을 보존한다(P0-3).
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

        let new_tex = match pipe.drain_latest_frame() {
            Ok(changed) => changed,
            Err(e) => {
                log::warn!("wgc magnifier frame error: {e}");
                shared.lost.store(true, Ordering::SeqCst);
                break;
            }
        };
        let vp_changed = rendered_vp.map_or(true, |prev| {
            (prev.ox - vp.ox).abs() > 1e-4 || (prev.oy - vp.oy).abs() > 1e-4 || (prev.scale - vp.scale).abs() > 1e-5
        });

        if new_tex || vp_changed {
            if !pipe.waitable.is_invalid() && unsafe { WaitForSingleObjectEx(pipe.waitable, 32, false) } != WAIT_OBJECT_0 {
                continue;
            }
            match pipe.render(vp, out_w, out_h) {
                Ok(()) => rendered_vp = Some(vp),
                Err(e) if e.code() == DXGI_ERROR_DEVICE_REMOVED || e.code() == DXGI_ERROR_DEVICE_RESET => {
                    log::warn!("wgc magnifier device lost: {:#010x}", e.code().0);
                    shared.lost.store(true, Ordering::SeqCst);
                    break;
                }
                Err(e) => {
                    log::warn!("wgc magnifier present failed: {:#010x}", e.code().0);
                }
            }
        } else {
            // 유휴 구간에서는 waitable 세마포어를 소모하지 않고 잠깐 쉰다(Present와 1:1 짝 유지).
            std::thread::sleep(IDLE_SLEEP);
        }
    }

    pipe.hide();
    let _ = hide_tx.send(());
    pipe.close();
    let _ = done_tx.send(());
}

// ───────────── 통합 돋보기 (WGC 우선 + WinMagnifier 폴백 + 공용 마우스 훅) ─────────────

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ActiveBackend {
    None,
    Wgc,
    Win,
}

/// 앱이 사용하는 Windows 돋보기: 기본 고화질 `WgcMagnifier`, 공유 호환(`zoom.shareCompat`) 또는 실패 시 `WinMagnifier`.
pub struct WinZoomMagnifier {
    on_hook: HookFn,
    share_compat: bool,
    exclude: Vec<isize>,
    wgc: WgcMagnifier,
    win: WinMagnifier,
    hook: Option<MouseHook>,
    session: Arc<AtomicU64>,
    active: ActiveBackend,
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
            win: WinMagnifier::new_headless(),
            hook: None,
            session: Arc::new(AtomicU64::new(0)),
            active: ActiveBackend::None,
            monitor_id: 0,
            last_monitor: PhysRect::new(0, 0, 0, 0),
            zorder_dirty: false,
        }
    }

    pub fn prewarm(&mut self) {
        // 폴백용 WC_MAGNIFIER만 백그라운드로 미리 예열한다.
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
        match self.active {
            ActiveBackend::Win => self.win.needs_hud_pointer(locked, follow),
            ActiveBackend::Wgc | ActiveBackend::None => false,
        }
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
        let try_wgc = frame.follow == FollowMode::Pointer
            && should_use_wgc(self.share_compat, borderless_allowed(), GraphicsCaptureSession::IsSupported().unwrap_or(false));
        if try_wgc {
            match self.wgc.start_with(monitor, frame.viewport) {
                Ok(()) => {
                    self.active = ActiveBackend::Wgc;
                    self.hook = spawn_mouse_hook(monitor, self.session.clone(), self.on_hook.clone());
                    log::info!("live zoom started with WGC high-quality backend");
                    return Ok(());
                }
                Err(e) => {
                    log::info!("wgc zoom fallback to WinMagnifier: {e}");
                }
            }
        }
        self.win.set_exclude(self.exclude.clone());
        self.win.start_frame(monitor, frame)?;
        self.active = ActiveBackend::Win;
        self.hook = spawn_mouse_hook(monitor, self.session.clone(), self.on_hook.clone());
        Ok(())
    }

    fn update(&mut self, source: PhysRect, scale: f64) -> Result<(), String> {
        match self.active {
            ActiveBackend::Wgc => self.wgc.update_vp(ViewportF {
                ox: (source.x - self.last_monitor.x) as f64,
                oy: (source.y - self.last_monitor.y) as f64,
                scale,
            }),
            ActiveBackend::Win => self.win.update(source, scale),
            ActiveBackend::None => Err("magnifier not active".into()),
        }
    }

    fn update_frame(&mut self, frame: MagnifierFrame) -> Result<(), String> {
        self.session.store(frame.session, Ordering::SeqCst);
        match self.active {
            ActiveBackend::Wgc => {
                // Smooth/Instant는 확대 커서를 그려야 하므로 WinMagnifier로 자동 전환해 커서 불일치를 막는다.
                if frame.follow != FollowMode::Pointer {
                    self.wgc.stop();
                    self.win.set_exclude(self.exclude.clone());
                    self.win.start_frame(self.last_monitor, frame)?;
                    self.active = ActiveBackend::Win;
                    self.zorder_dirty = true;
                    return Ok(());
                }
                self.wgc.update_vp(frame.viewport)
            }
            ActiveBackend::Win => self.win.update_frame(frame),
            ActiveBackend::None => Err("magnifier not active".into()),
        }
    }

    fn stop(&mut self) {
        self.stop_hook();
        match self.active {
            ActiveBackend::Wgc => self.wgc.stop(),
            ActiveBackend::Win => self.win.stop(),
            ActiveBackend::None => {}
        }
        self.active = ActiveBackend::None;
        self.zorder_dirty = false;
    }

    fn wait_hidden(&mut self) {
        // stop() 직후 active는 None으로 지워지므로, 백엔드와 무관하게 DWM 합성 한 번을 기다린다.
        let _ = unsafe { DwmFlush() };
    }

    fn original_frame(&self) -> Option<Frame> {
        match self.active {
            ActiveBackend::Wgc => {
                let mut f = self.wgc.original_frame()?;
                f.monitor_id = self.monitor_id;
                Some(f)
            }
            ActiveBackend::Win | ActiveBackend::None => None,
        }
    }

    fn pause(&mut self) -> Result<PauseOutcome, String> {
        if let Some(h) = &self.hook {
            h.set_transitioning();
        }
        match self.active {
            ActiveBackend::Wgc => {
                self.wgc.pause()?;
                Ok(PauseOutcome::FrozenBackdrop)
            }
            ActiveBackend::Win => self.win.pause(),
            ActiveBackend::None => Err("magnifier not active".into()),
        }
    }

    fn hide_paused(&mut self) {
        if self.active == ActiveBackend::Wgc {
            self.wgc.hide_paused();
        }
    }

    fn mark_draw_visible(&mut self) {
        if let Some(h) = &self.hook {
            h.mark_draw_visible();
        }
    }

    fn resume_frame(&mut self, frame: MagnifierFrame, overlay_hint: Option<isize>) -> Result<(), String> {
        self.session.store(frame.session, Ordering::SeqCst);
        match self.active {
            ActiveBackend::Wgc => {
                if frame.follow != FollowMode::Pointer {
                    return Err("follow mode changed".into());
                }
                self.wgc.resume_visual(frame.viewport, overlay_hint.unwrap_or(0))?;
                if let Some(h) = &self.hook {
                    h.arm_return_from_draw();
                }
                Ok(())
            }
            ActiveBackend::Win => {
                self.win.resume_frame(frame, overlay_hint)?;
                if let Some(h) = &self.hook {
                    h.arm_return_from_draw();
                }
                Ok(())
            }
            ActiveBackend::None => Err("magnifier not active".into()),
        }
    }

    fn finish_resume(&mut self, frame: MagnifierFrame) {
        match self.active {
            ActiveBackend::Wgc => match self.wgc.finish_resume(frame.viewport) {
                Ok(drained) => log::debug!("zoom_draw wgc resume drained={drained}"),
                Err(e) => log::warn!("wgc finish_resume failed: {e}"),
            },
            ActiveBackend::Win => self.win.finish_resume(frame),
            ActiveBackend::None => {}
        }
    }

    fn supports_click_draw(&self) -> bool {
        self.active == ActiveBackend::None || self.hook.is_some()
    }
}

impl WinZoomMagnifier {
    /// 서비스가 `monitor_id`를 넘길 때 `original_frame()`의 `monitor_id`를 맞추기 위한 보조.
    pub fn set_monitor_id(&mut self, id: u32) {
        self.monitor_id = id;
    }

    /// WGC -> WinMagnifier 전환으로 새 호스트 창이 떴는지 1회 소비한다.
    pub fn take_zorder_dirty(&mut self) -> bool {
        std::mem::take(&mut self.zorder_dirty)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 상수_버퍼는_1배율_원점0_동일해상도에서만_패스스루_및_cas0() {
        let cb1 = build_cbuffer(ViewportF { ox: 0.0, oy: 0.0, scale: 1.0 }, (1920, 1080), (1920, 1080));
        assert_eq!(cb1.passthrough, 1);
        assert_eq!(cb1.cas_strength, 0.0);
        assert_eq!(cb1.inv_scale, 1.0);

        let cb_zoom = build_cbuffer(ViewportF { ox: 10.5, oy: 20.25, scale: 1.2 }, (1920, 1080), (1920, 1080));
        assert_eq!(cb_zoom.passthrough, 0);
        assert_eq!(cb_zoom.cas_strength, 0.0);
        assert!((cb_zoom.inv_scale - (1.0f32 / 1.2)).abs() < 1e-6);
        assert_eq!((cb_zoom.ox, cb_zoom.oy), (10.5, 20.25));

        let cb_shifted = build_cbuffer(ViewportF { ox: 1.0, oy: 0.0, scale: 1.0 }, (1920, 1080), (1920, 1080));
        assert_eq!(cb_shifted.passthrough, 0);
    }

    #[test]
    fn 백엔드_선택_공유호환이나_권한없음이면_win_폴백() {
        assert!(should_use_wgc(false, true, true));
        assert!(!should_use_wgc(true, true, true));
        assert!(!should_use_wgc(false, false, true));
        assert!(!should_use_wgc(false, true, false));
    }

    #[test]
    fn 감시_하트비트는_정적_화면과_서비스_멈춤을_구분한다() {
        let t0 = Instant::now();
        let mut wd = WatchdogState::new(t0);
        // 5초 동안 렌더(present)가 없어도 하트비트가 갱신되면 정상
        let t_later = t0 + Duration::from_secs(5);
        wd.beat(t_later);
        assert!(!wd.timed_out(t_later + Duration::from_millis(500), WATCHDOG));
        // 하트비트 끊기면 WATCHDOG 초과
        assert!(wd.timed_out(t_later + Duration::from_secs(4), WATCHDOG));
    }

    #[test]
    fn hud_포인터_요청은_win_백엔드에서만_비고정_smooth_instant일때_true() {
        let mut z = WinZoomMagnifier::new(|_| {});
        assert_eq!(z.active, ActiveBackend::None);
        assert!(!z.needs_hud_pointer(false, FollowMode::Smooth));

        z.active = ActiveBackend::Wgc;
        assert!(!z.needs_hud_pointer(false, FollowMode::Pointer));
        assert!(!z.needs_hud_pointer(false, FollowMode::Smooth));

        z.active = ActiveBackend::Win;
        assert!(!z.needs_hud_pointer(false, FollowMode::Pointer));
        assert!(z.needs_hud_pointer(false, FollowMode::Smooth));
        assert!(z.needs_hud_pointer(false, FollowMode::Instant));
        assert!(!z.needs_hud_pointer(true, FollowMode::Smooth));
        assert!(!z.needs_hud_pointer(true, FollowMode::Instant));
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
}
