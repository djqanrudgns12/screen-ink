//! Windows 키보드 감지(M-FKEY): Raw Input 장치 경로에서 USB/BLE VID·PID와 내장 키보드를 파싱한다.
//! 순수 파싱·판정 함수는 어느 OS에서나 컴파일·시험하고, Win32 Raw Input 호출은 `#[cfg(windows)]` 안에서.

use ink_domain::shortcuts::{KeyboardDevice, KeyboardEnv, Platform};

/// `VID_XXXX`·`VID&XXXXXX`(BLE HOGP) 같은 4자리 16진수 ID를 뽑는다.
fn extract_hex_id(upper: &str, prefix: &str) -> Option<u16> {
    let idx = upper.find(prefix)?;
    let rest = &upper[idx + prefix.len()..];
    let hex: String = rest.chars().take_while(|c| c.is_ascii_hexdigit()).collect();
    if hex.len() < 4 {
        return None;
    }
    // BLE는 `VID&02046D`처럼 6자리(소스 접두 2자리 + 실제 VID 4자리)인 경우가 있어 뒤 4자리를 읽는다.
    u16::from_str_radix(&hex[hex.len() - 4..], 16).ok()
}

/// Windows `RIDI_DEVICENAME` 문자열 → `KeyboardDevice`. 원격 데스크톱 가상 키보드는 제외.
pub fn parse_raw_device_name(name: &str) -> Option<KeyboardDevice> {
    let upper = name.to_ascii_uppercase();
    if upper.contains("RDP_KBD") || upper.contains("TERMINAL") {
        return None;
    }
    let vid = extract_hex_id(&upper, "VID_").or_else(|| extract_hex_id(&upper, "VID&"));
    let pid = extract_hex_id(&upper, "PID_").or_else(|| extract_hex_id(&upper, "PID&"));
    if let (Some(vid), Some(pid)) = (vid, pid) {
        if vid != 0 || pid != 0 {
            return Some(KeyboardDevice { vid, pid, built_in: false });
        }
    }
    if upper.contains("ACPI#") || upper.contains("ACPI\\") {
        return Some(KeyboardDevice { vid: 0, pid: 0, built_in: true });
    }
    None
}

/// 순수 함수: 장치 경로 목록 + 실행 앱 목록 + Logi 설치 여부 → `KeyboardEnv`.
pub fn probe_from(device_names: &[String], running_apps: &[String], logi_installed: bool) -> KeyboardEnv {
    let devices: Vec<KeyboardDevice> = device_names.iter().filter_map(|n| parse_raw_device_name(n)).collect();
    KeyboardEnv::from_scan(Platform::Win, None, &devices, running_apps, logi_installed)
}

#[cfg(windows)]
fn connected_device_names() -> Vec<String> {
    use std::ffi::c_void;
    use windows_sys::Win32::UI::Input::{GetRawInputDeviceInfoW, GetRawInputDeviceList, RAWINPUTDEVICELIST, RIDI_DEVICENAME, RIM_TYPEKEYBOARD};

    let mut count: u32 = 0;
    let size = std::mem::size_of::<RAWINPUTDEVICELIST>() as u32;
    // SAFETY: 1차 호출은 개수만 조회한다.
    let rc = unsafe { GetRawInputDeviceList(std::ptr::null_mut(), &mut count, size) };
    if rc == u32::MAX || count == 0 {
        return Vec::new();
    }
    let mut list: Vec<RAWINPUTDEVICELIST> = vec![unsafe { std::mem::zeroed() }; count as usize];
    // SAFETY: 버퍼 크기와 포인터가 일치한다.
    let got = unsafe { GetRawInputDeviceList(list.as_mut_ptr(), &mut count, size) };
    if got == u32::MAX {
        return Vec::new();
    }
    let mut out = Vec::new();
    for dev in list.into_iter().take(got as usize) {
        if dev.dwType != RIM_TYPEKEYBOARD {
            continue;
        }
        let mut len: u32 = 0;
        // SAFETY: 길이 조회 후 UTF-16 문자 수만큼 버퍼를 할당한다.
        let r1 = unsafe { GetRawInputDeviceInfoW(dev.hDevice, RIDI_DEVICENAME, std::ptr::null_mut(), &mut len) };
        if r1 == u32::MAX || len == 0 {
            continue;
        }
        let mut buf = vec![0u16; len as usize];
        let r2 = unsafe { GetRawInputDeviceInfoW(dev.hDevice, RIDI_DEVICENAME, buf.as_mut_ptr() as *mut c_void, &mut len) };
        if r2 == u32::MAX {
            continue;
        }
        let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
        if end > 0 {
            out.push(String::from_utf16_lossy(&buf[..end]));
        }
    }
    out
}

#[cfg(windows)]
fn logi_exe_candidates() -> Vec<std::path::PathBuf> {
    let mut out = Vec::new();
    for var in ["ProgramFiles", "ProgramW6432", "ProgramFiles(x86)"] {
        if let Some(base) = std::env::var_os(var) {
            let p = std::path::PathBuf::from(base);
            out.push(p.join("LogiOptionsPlus").join("logioptionsplus.exe"));
            out.push(p.join("Logitech").join("LogiOptions").join("LogiOptions.exe"));
        }
    }
    out
}

#[cfg(windows)]
pub fn logi_options_installed() -> bool {
    logi_exe_candidates().into_iter().any(|p| p.is_file())
}

#[cfg(windows)]
pub fn open_logi_options() -> bool {
    for exe in logi_exe_candidates() {
        if exe.is_file() {
            if let Err(e) = std::process::Command::new(&exe).spawn() {
                log::warn!("open logi options failed: {e}");
                return false;
            }
            return true;
        }
    }
    false
}

#[cfg(windows)]
pub fn probe(running_apps: &[String]) -> KeyboardEnv {
    probe_from(&connected_device_names(), running_apps, logi_options_installed())
}

#[cfg(test)]
mod tests {
    use super::*;
    use ink_domain::shortcuts::KeyboardVendor;

    #[test]
    fn raw_input_경로에서_usb_ble_내장_원격_키보드를_구분한다() {
        let bolt = r"\\?\HID#VID_046D&PID_C548&MI_01&Col01#7&1a2b3c&0&0000#{884b96c3-56ef-11d1-bc8c-00a0c91405dd}";
        assert_eq!(parse_raw_device_name(bolt), Some(KeyboardDevice { vid: 0x046D, pid: 0xC548, built_in: false }));

        let ble = r"\\?\HID#{00001812-0000-1000-8000-00805f9b34fb}_Dev_VID&02046d_PID&b35b_REV&0012_Col01#8&1234";
        assert_eq!(parse_raw_device_name(ble), Some(KeyboardDevice { vid: 0x046D, pid: 0xB35B, built_in: false }));

        let keychron = r"\\?\HID#VID_3434&PID_0101&MI_00#7&abc";
        assert_eq!(parse_raw_device_name(keychron), Some(KeyboardDevice { vid: 0x3434, pid: 0x0101, built_in: false }));

        let acpi = r"\\?\ACPI#PNP0303#4&1a2b3c&0#{884b96c3-56ef-11d1-bc8c-00a0c91405dd}";
        assert_eq!(parse_raw_device_name(acpi), Some(KeyboardDevice { vid: 0, pid: 0, built_in: true }));

        let rdp = r"\\?\ROOT#RDP_KBD#0000#{884b96c3-56ef-11d1-bc8c-00a0c91405dd}";
        assert_eq!(parse_raw_device_name(rdp), None);

        let env = probe_from(&[bolt.into(), acpi.into(), rdp.into()], &["logioptionsplus_agent.exe".into()], true);
        assert!(env.has_third_party);
        assert_eq!(env.vendor_hint, Some(KeyboardVendor::Logitech));
        assert!(env.logi_options_running);
        assert!(env.logi_options_installed);
        assert_eq!(env.fingerprint, "win|fn=u|dev=046d:c548,builtin");
    }
}
