//! Windows `IDXGIOutputDuplication` 제로-카피 바탕화면 복제 및 Optimus 어댑터 매칭.
//!
//! - `find_adapter_and_output` / `create_device_for_monitor`: WGC와 DXGI가 모두 지정 모니터(`HMONITOR`)를
//!   구동하는 동일 GPU 어댑터에 D3D11 장치를 묶어 하이브리드 GPU(Optimus/iGPU+dGPU) 복제 실패·대역을 피한다.
//! - HDR 모니터(`DXGI_OUTPUT_DESC1::ColorSpace`)에서는 `DuplicateOutput1`으로 `R16G16B16A16_FLOAT` / `B8G8R8A8_UNORM`
//!   중 우선 포맷을 요청하고, 회전 디스플레이는 왜곡 방지를 위해 안전하게 폴백한다.

use crate::zoom_policy;
use windows::core::Interface;
use windows::Win32::Foundation::{HMODULE, LUID};
use windows::Win32::Graphics::Direct3D::{D3D_DRIVER_TYPE_HARDWARE, D3D_DRIVER_TYPE_UNKNOWN, D3D_SRV_DIMENSION_TEXTURE2D};
use windows::Win32::Graphics::Direct3D11::{
    D3D11CreateDevice, ID3D11Device, ID3D11DeviceContext, ID3D11ShaderResourceView, ID3D11Texture2D, D3D11_BIND_SHADER_RESOURCE,
    D3D11_CREATE_DEVICE_BGRA_SUPPORT, D3D11_SDK_VERSION, D3D11_SHADER_RESOURCE_VIEW_DESC, D3D11_SHADER_RESOURCE_VIEW_DESC_0,
    D3D11_TEX2D_SRV, D3D11_TEXTURE2D_DESC, D3D11_USAGE_DEFAULT,
};
use windows::Win32::Graphics::Dxgi::Common::{
    DXGI_FORMAT, DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_FORMAT_R16G16B16A16_FLOAT, DXGI_MODE_ROTATION_IDENTITY, DXGI_SAMPLE_DESC,
};
use windows::Win32::Graphics::Dxgi::{
    CreateDXGIFactory1, IDXGIAdapter, IDXGIAdapter1, IDXGIDevice, IDXGIFactory1, IDXGIOutput, IDXGIOutput1, IDXGIOutput5, IDXGIOutput6,
    IDXGIOutputDuplication, IDXGIResource, DXGI_ERROR_ACCESS_LOST, DXGI_ERROR_NOT_FOUND, DXGI_ERROR_UNSUPPORTED, DXGI_ERROR_WAIT_TIMEOUT,
    DXGI_OUTDUPL_FRAME_INFO, DXGI_OUTPUT_DESC,
};
use windows::Win32::Graphics::Gdi::HMONITOR;

pub(crate) struct CachedSurface {
    pub w: u32,
    pub h: u32,
    pub format: DXGI_FORMAT,
    pub tex: ID3D11Texture2D,
    pub srv: ID3D11ShaderResourceView,
}

impl CachedSurface {
    pub(crate) fn is_hdr(&self) -> bool {
        self.format == DXGI_FORMAT_R16G16B16A16_FLOAT
    }

    pub(crate) fn ensure(
        slot: &mut Option<Self>,
        device: &ID3D11Device,
        w: u32,
        h: u32,
        format: DXGI_FORMAT,
    ) -> Result<(), String> {
        let reuse = slot
            .as_ref()
            .is_some_and(|c| c.w == w && c.h == h && c.format == format);
        if reuse {
            return Ok(());
        }
        let tdesc = D3D11_TEXTURE2D_DESC {
            Width: w,
            Height: h,
            MipLevels: 1,
            ArraySize: 1,
            Format: format,
            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            Usage: D3D11_USAGE_DEFAULT,
            BindFlags: D3D11_BIND_SHADER_RESOURCE.0 as u32,
            CPUAccessFlags: 0,
            MiscFlags: 0,
        };
        let mut tex = None;
        // SAFETY: 유효한 `ID3D11Device`와 스택 상의 `tdesc`.
        unsafe { device.CreateTexture2D(&tdesc, None, Some(&mut tex)) }.map_err(|e| format!("cached CreateTexture2D: {:#010x}", e.code().0))?;
        let tex = tex.ok_or_else(|| "cached tex missing".to_string())?;
        let srv_desc = D3D11_SHADER_RESOURCE_VIEW_DESC {
            Format: format,
            ViewDimension: D3D_SRV_DIMENSION_TEXTURE2D,
            Anonymous: D3D11_SHADER_RESOURCE_VIEW_DESC_0 {
                Texture2D: D3D11_TEX2D_SRV { MostDetailedMip: 0, MipLevels: 1 },
            },
        };
        let mut srv = None;
        // SAFETY: `tex`가 `D3D11_BIND_SHADER_RESOURCE`로 방금 생성됨.
        unsafe { device.CreateShaderResourceView(&tex, Some(&srv_desc), Some(&mut srv)) }
            .map_err(|e| format!("CreateShaderResourceView: {:#010x}", e.code().0))?;
        let srv = srv.ok_or_else(|| "srv missing".to_string())?;
        *slot = Some(Self { w, h, format, tex, srv });
        Ok(())
    }
}

pub(crate) fn find_adapter_and_output(hmon: HMONITOR) -> Result<(IDXGIAdapter1, IDXGIOutput, DXGI_OUTPUT_DESC), String> {
    // SAFETY: DXGI 1.1 열거 API.
    unsafe {
        let factory: IDXGIFactory1 = CreateDXGIFactory1().map_err(|e| format!("CreateDXGIFactory1: {:#010x}", e.code().0))?;
        let mut a_idx = 0u32;
        loop {
            let adapter = match factory.EnumAdapters1(a_idx) {
                Ok(a) => a,
                Err(e) if e.code() == DXGI_ERROR_NOT_FOUND => break,
                Err(e) => return Err(format!("EnumAdapters1({a_idx}): {:#010x}", e.code().0)),
            };
            let mut o_idx = 0u32;
            loop {
                let output = match adapter.EnumOutputs(o_idx) {
                    Ok(o) => o,
                    Err(e) if e.code() == DXGI_ERROR_NOT_FOUND => break,
                    Err(e) => return Err(format!("EnumOutputs({o_idx}): {:#010x}", e.code().0)),
                };
                let Ok(desc) = output.GetDesc() else {
                    o_idx += 1;
                    continue;
                };
                if desc.Monitor == hmon {
                    return Ok((adapter, output, desc));
                }
                o_idx += 1;
            }
            a_idx += 1;
        }
        Err("matching dxgi output for hmonitor not found".into())
    }
}

fn luid_key(luid: LUID) -> i64 {
    ((luid.HighPart as i64) << 32) | (luid.LowPart as u64 as i64)
}

pub(crate) fn adapter_luid_of_device(device: &ID3D11Device) -> Option<i64> {
    let dxgi_dev: IDXGIDevice = device.cast().ok()?;
    // SAFETY: 유효한 IDXGIDevice에서 부모 어댑터와 설명을 조회한다.
    unsafe {
        let adapter: IDXGIAdapter = dxgi_dev.GetAdapter().ok()?;
        let desc = adapter.GetDesc().ok()?;
        Some(luid_key(desc.AdapterLuid))
    }
}

pub(crate) fn adapter_luid_for_monitor(hmon: HMONITOR) -> Option<i64> {
    let (adapter, _, _) = find_adapter_and_output(hmon).ok()?;
    // SAFETY: 유효한 IDXGIAdapter1에서 어댑터 LUID를 조회한다.
    let desc = unsafe { adapter.GetDesc1() }.ok()?;
    Some(luid_key(desc.AdapterLuid))
}

pub(crate) struct MonitorDevice {
    pub device: ID3D11Device,
    pub context: ID3D11DeviceContext,
    pub output: Option<(IDXGIOutput, DXGI_OUTPUT_DESC)>,
}

pub(crate) fn create_device_for_monitor(hmon: HMONITOR) -> Result<MonitorDevice, String> {
    let matched = find_adapter_and_output(hmon).ok();
    let (mut device, mut context) = (None, None);
    if let Some((adapter, output, desc)) = matched {
        let adapter_base: IDXGIAdapter = adapter.cast().map_err(|e| format!("IDXGIAdapter: {:#010x}", e.code().0))?;
        // SAFETY: 지정 어댑터 넘길 때는 반드시 `D3D_DRIVER_TYPE_UNKNOWN`.
        let res = unsafe {
            D3D11CreateDevice(
                &adapter_base,
                D3D_DRIVER_TYPE_UNKNOWN,
                HMODULE::default(),
                D3D11_CREATE_DEVICE_BGRA_SUPPORT,
                None,
                D3D11_SDK_VERSION,
                Some(&mut device),
                None,
                Some(&mut context),
            )
        };
        if let (Ok(()), Some(d), Some(c)) = (res, device, context) {
            return Ok(MonitorDevice {
                device: d,
                context: c,
                output: Some((output, desc)),
            });
        }
        device = None;
        context = None;
    }
    // SAFETY: 기본 하드웨어 어댑터 fallback.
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
    }
    .map_err(|e| format!("D3D11CreateDevice: {:#010x}", e.code().0))?;
    Ok(MonitorDevice {
        device: device.ok_or_else(|| "d3d11 device missing".to_string())?,
        context: context.ok_or_else(|| "d3d11 context missing".to_string())?,
        output: None,
    })
}

struct FrameReleaseGuard<'a>(&'a IDXGIOutputDuplication);

impl Drop for FrameReleaseGuard<'_> {
    fn drop(&mut self) {
        // SAFETY: `AcquireNextFrame` 성공 직후에만 생성되어 1:1 짝으로 `ReleaseFrame`을 호출한다.
        unsafe {
            let _ = self.0.ReleaseFrame();
        }
    }
}

pub(crate) enum DxgiAcquire {
    Updated { is_hdr: bool },
    Timeout,
    AccessLost,
}

fn open_duplication(output: &IDXGIOutput, device: &ID3D11Device, hdr_preferred: bool) -> Result<IDXGIOutputDuplication, String> {
    if let Ok(out5) = output.cast::<IDXGIOutput5>() {
        let hdr_formats = [DXGI_FORMAT_R16G16B16A16_FLOAT, DXGI_FORMAT_B8G8R8A8_UNORM];
        let sdr_formats = [DXGI_FORMAT_B8G8R8A8_UNORM];
        let formats: &[DXGI_FORMAT] = if hdr_preferred { &hdr_formats } else { &sdr_formats };
        // SAFETY: 동일 모니터 어댑터에서 만든 `ID3D11Device`.
        match unsafe { out5.DuplicateOutput1(device, 0, formats) } {
            Ok(d) => return Ok(d),
            Err(e) if e.code() == DXGI_ERROR_UNSUPPORTED => {}
            Err(e) => return Err(format!("DuplicateOutput1: {:#010x}", e.code().0)),
        }
    }
    let out1: IDXGIOutput1 = output.cast().map_err(|e| format!("IDXGIOutput1: {:#010x}", e.code().0))?;
    // SAFETY: DXGI 1.2 기본 복제 경로 fallback.
    unsafe { out1.DuplicateOutput(device) }.map_err(|e| format!("DuplicateOutput: {:#010x}", e.code().0))
}

pub(crate) struct DxgiDuplicator {
    output: IDXGIOutput,
    dupl: Option<IDXGIOutputDuplication>,
    device: ID3D11Device,
    context: ID3D11DeviceContext,
    hdr_preferred: bool,
}

impl DxgiDuplicator {
    pub(crate) fn create(
        device: ID3D11Device,
        context: ID3D11DeviceContext,
        output: IDXGIOutput,
        desc: DXGI_OUTPUT_DESC,
    ) -> Result<Self, String> {
        if desc.Rotation != DXGI_MODE_ROTATION_IDENTITY {
            return Err("dxgi rotated display unsupported".into());
        }
        // SAFETY: DXGIOutput6 지원 시 HDR 색공간 확인.
        let hdr_preferred = output
            .cast::<IDXGIOutput6>()
            .ok()
            .and_then(|o6| unsafe { o6.GetDesc1() }.ok())
            .is_some_and(|d1| zoom_policy::is_hdr_color_space(d1.ColorSpace.0));
        let dupl = open_duplication(&output, &device, hdr_preferred)?;
        Ok(Self {
            output,
            dupl: Some(dupl),
            device,
            context,
            hdr_preferred,
        })
    }

    pub(crate) fn acquire_into(
        &self,
        timeout_ms: u32,
        min_present_qpc: i64,
        dst_slot: &mut Option<CachedSurface>,
    ) -> Result<DxgiAcquire, String> {
        let Some(dupl) = &self.dupl else {
            return Ok(DxgiAcquire::AccessLost);
        };
        let mut info = DXGI_OUTDUPL_FRAME_INFO::default();
        let mut res: Option<IDXGIResource> = None;
        // SAFETY: 유효한 `IDXGIOutputDuplication`에서 다음 데스크톱 프레임 획득.
        let acq = unsafe { dupl.AcquireNextFrame(timeout_ms, &mut info, &mut res) };
        match acq {
            Err(e) if e.code() == DXGI_ERROR_WAIT_TIMEOUT => return Ok(DxgiAcquire::Timeout),
            Err(e) if e.code() == DXGI_ERROR_ACCESS_LOST => return Ok(DxgiAcquire::AccessLost),
            Err(e) => return Err(format!("AcquireNextFrame: {:#010x}", e.code().0)),
            Ok(()) => {}
        }
        let _guard = FrameReleaseGuard(dupl);
        if !zoom_policy::dxgi_frame_is_fresh(info.LastPresentTime, min_present_qpc) {
            return Ok(DxgiAcquire::Timeout);
        }
        let Some(resource) = res else {
            return Ok(DxgiAcquire::Timeout);
        };
        let src: ID3D11Texture2D = resource.cast().map_err(|e| format!("dxgi frame cast: {:#010x}", e.code().0))?;
        let mut sdesc = D3D11_TEXTURE2D_DESC::default();
        // SAFETY: `src`는 방금 획득한 데스크톱 리소스.
        unsafe { src.GetDesc(&mut sdesc) };
        if sdesc.Width == 0 || sdesc.Height == 0 {
            return Ok(DxgiAcquire::Timeout);
        }
        if sdesc.Format != DXGI_FORMAT_B8G8R8A8_UNORM && sdesc.Format != DXGI_FORMAT_R16G16B16A16_FLOAT {
            return Err(format!("dxgi unsupported format: {}", sdesc.Format.0));
        }
        CachedSurface::ensure(dst_slot, &self.device, sdesc.Width, sdesc.Height, sdesc.Format)?;
        let Some(dst) = dst_slot.as_ref() else {
            return Ok(DxgiAcquire::Timeout);
        };
        // SAFETY: 동일 장치, 동일 크기·포맷 텍스처 간 GPU 내부 복사(잠금 구간 안).
        unsafe { self.context.CopyResource(&dst.tex, &src) };
        Ok(DxgiAcquire::Updated {
            is_hdr: sdesc.Format == DXGI_FORMAT_R16G16B16A16_FLOAT,
        })
    }

    pub(crate) fn drain_stale(&self) {
        let Some(dupl) = &self.dupl else { return };
        for _ in 0..4 {
            let mut info = DXGI_OUTDUPL_FRAME_INFO::default();
            let mut res: Option<IDXGIResource> = None;
            // SAFETY: 잔여 큐 비우기(타임아웃 0).
            match unsafe { dupl.AcquireNextFrame(0, &mut info, &mut res) } {
                Ok(()) => {
                    let _guard = FrameReleaseGuard(dupl);
                }
                Err(_) => break,
            }
        }
    }

    pub(crate) fn recreate(&mut self) -> Result<(), String> {
        // 기존 IDXGIOutputDuplication을 먼저 해제해야 DXGI가 중복 세션 오류를 내지 않는다.
        self.dupl = None;
        let mut last_err = String::from("dxgi recreate failed");
        for attempt in 0..3 {
            if attempt > 0 {
                std::thread::sleep(std::time::Duration::from_millis(50));
            }
            match open_duplication(&self.output, &self.device, self.hdr_preferred) {
                Ok(d) => {
                    self.dupl = Some(d);
                    return Ok(());
                }
                Err(e) => last_err = e,
            }
        }
        Err(last_err)
    }
}
