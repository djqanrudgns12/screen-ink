//! macOS 키보드·표준 기능 키(`com.apple.keyboard.fnState`) 읽기(M-FKEY, 무권한).
//!
//! - `CFPreferences`로 글로벌 `com.apple.keyboard.fnState` 읽기
//! - `IOKit`(`IOHIDDevice`·`IOHIDEventService`)로 연결된 키보드 `VendorID`·`ProductID`·`Built-In` 읽기
//! - 시스템 키보드 설정 / Logi Options+ 열기

use ink_domain::shortcuts::{KeyboardDevice, KeyboardEnv, Platform};
use std::ffi::{c_char, c_void, CStr};
use std::path::PathBuf;

type CFTypeRef = *const c_void;
type CFStringRef = *const c_void;
type CFMutableDictionaryRef = *mut c_void;
type CFAllocatorRef = *const c_void;
type CFTypeID = usize;

const CF_STRING_ENCODING_UTF8: u32 = 0x0800_0100;
const CF_NUMBER_SINT64_TYPE: isize = 4;
const KERN_SUCCESS: i32 = 0;

/// macOS 시스템 설정 › 키보드 › 키보드 단축키 › 기능 키(또는 키보드 창) 딥링크.
pub const KEYBOARD_SETTINGS_PANE: &str = "x-apple.systempreferences:com.apple.Keyboard-Settings.extension";

#[link(name = "CoreFoundation", kind = "framework")]
extern "C" {
    static kCFPreferencesAnyApplication: CFStringRef;
    fn CFPreferencesAppSynchronize(application_id: CFStringRef) -> u8;
    fn CFPreferencesCopyAppValue(key: CFStringRef, application_id: CFStringRef) -> CFTypeRef;
    fn CFStringCreateWithCString(alloc: CFAllocatorRef, c_str: *const c_char, encoding: u32) -> CFStringRef;
    fn CFStringGetCString(the_string: CFStringRef, buffer: *mut u8, buffer_size: isize, encoding: u32) -> bool;
    fn CFGetTypeID(cf: CFTypeRef) -> CFTypeID;
    fn CFBooleanGetTypeID() -> CFTypeID;
    fn CFBooleanGetValue(boolean: CFTypeRef) -> u8;
    fn CFNumberGetTypeID() -> CFTypeID;
    fn CFNumberGetValue(number: CFTypeRef, the_type: isize, value_ptr: *mut i64) -> u8;
    fn CFStringGetTypeID() -> CFTypeID;
    fn CFRelease(cf: CFTypeRef);
}

#[link(name = "IOKit", kind = "framework")]
extern "C" {
    fn IOServiceMatching(name: *const c_char) -> CFMutableDictionaryRef;
    fn IOServiceGetMatchingServices(main_port: u32, matching: CFTypeRef, existing: *mut u32) -> i32;
    fn IOIteratorNext(iterator: u32) -> u32;
    fn IORegistryEntryCreateCFProperty(entry: u32, key: CFStringRef, allocator: CFAllocatorRef, options: u32) -> CFTypeRef;
    fn IOObjectRelease(object: u32) -> i32;
}

struct CfGuard(CFTypeRef);
impl Drop for CfGuard {
    fn drop(&mut self) {
        if !self.0.is_null() {
            // SAFETY: 이 가드가 소유한 유효한 CF 객체만 해제한다.
            unsafe { CFRelease(self.0) };
        }
    }
}

struct IoGuard(u32);
impl Drop for IoGuard {
    fn drop(&mut self) {
        if self.0 != 0 {
            // SAFETY: 유효한 IOKit 객체 핸들만 해제한다.
            unsafe { IOObjectRelease(self.0) };
        }
    }
}

fn cf_str(s: &CStr) -> Option<CfGuard> {
    // SAFETY: 정적 null 종료 C 문자열.
    let ptr = unsafe { CFStringCreateWithCString(std::ptr::null(), s.as_ptr(), CF_STRING_ENCODING_UTF8) };
    (!ptr.is_null()).then_some(CfGuard(ptr))
}

fn cf_to_bool(cf: CFTypeRef) -> Option<bool> {
    if cf.is_null() {
        return None;
    }
    // SAFETY: CFGetTypeID 후 일치하는 타입만 값을 읽는다.
    unsafe {
        let tid = CFGetTypeID(cf);
        if tid == CFBooleanGetTypeID() {
            Some(CFBooleanGetValue(cf) != 0)
        } else if tid == CFNumberGetTypeID() {
            let mut n: i64 = 0;
            if CFNumberGetValue(cf, CF_NUMBER_SINT64_TYPE, &mut n) != 0 {
                Some(n != 0)
            } else {
                None
            }
        } else {
            None
        }
    }
}

fn cf_to_i64(cf: CFTypeRef) -> Option<i64> {
    if cf.is_null() {
        return None;
    }
    // SAFETY: CFNumber 타입일 때만 i64로 읽는다.
    unsafe {
        if CFGetTypeID(cf) == CFNumberGetTypeID() {
            let mut n: i64 = 0;
            if CFNumberGetValue(cf, CF_NUMBER_SINT64_TYPE, &mut n) != 0 {
                return Some(n);
            }
        }
    }
    None
}

fn cf_to_string(cf: CFTypeRef) -> Option<String> {
    if cf.is_null() {
        return None;
    }
    // SAFETY: CFString 타입일 때만 UTF-8 버퍼로 복사한다.
    unsafe {
        if CFGetTypeID(cf) != CFStringGetTypeID() {
            return None;
        }
        let mut buf = [0u8; 256];
        if CFStringGetCString(cf, buf.as_mut_ptr(), buf.len() as isize, CF_STRING_ENCODING_UTF8) {
            let len = buf.iter().position(|&b| b == 0).unwrap_or(buf.len());
            return std::str::from_utf8(&buf[..len]).ok().map(str::to_string);
        }
    }
    None
}

fn entry_prop(entry: u32, key: &CStr) -> Option<CfGuard> {
    let key_cf = cf_str(key)?;
    // SAFETY: Create 규약 반환값은 호출자가 소유하므로 CfGuard로 해제한다.
    let val = unsafe { IORegistryEntryCreateCFProperty(entry, key_cf.0, std::ptr::null(), 0) };
    (!val.is_null()).then_some(CfGuard(val))
}

fn scan_io_class(class_name: &CStr, out: &mut Vec<KeyboardDevice>) {
    // SAFETY: IOServiceMatching이 만든 사전 소유권은 IOServiceGetMatchingServices가 가져간다.
    let matching = unsafe { IOServiceMatching(class_name.as_ptr()) };
    if matching.is_null() {
        return;
    }
    let mut iter: u32 = 0;
    let rc = unsafe { IOServiceGetMatchingServices(0, matching as CFTypeRef, &mut iter) };
    if rc != KERN_SUCCESS || iter == 0 {
        return;
    }
    let _iter_guard = IoGuard(iter);
    loop {
        let entry = unsafe { IOIteratorNext(iter) };
        if entry == 0 {
            break;
        }
        let _entry_guard = IoGuard(entry);
        let usage_page = entry_prop(entry, c"PrimaryUsagePage").and_then(|g| cf_to_i64(g.0));
        let usage = entry_prop(entry, c"PrimaryUsage").and_then(|g| cf_to_i64(g.0));
        if usage_page != Some(1) || usage != Some(6) {
            continue;
        }
        let transport = entry_prop(entry, c"Transport").and_then(|g| cf_to_string(g.0)).unwrap_or_default();
        if transport.eq_ignore_ascii_case("Virtual") {
            continue;
        }
        let built_in = entry_prop(entry, c"Built-In").and_then(|g| cf_to_bool(g.0)).unwrap_or(false);
        let vid = entry_prop(entry, c"VendorID").and_then(|g| cf_to_i64(g.0)).and_then(|n| u16::try_from(n).ok()).unwrap_or(0);
        let pid = entry_prop(entry, c"ProductID").and_then(|g| cf_to_i64(g.0)).and_then(|n| u16::try_from(n).ok()).unwrap_or(0);
        if !built_in && vid == 0 && pid == 0 {
            continue;
        }
        out.push(KeyboardDevice { vid, pid, built_in });
    }
}

/// macOS 전역 설정 `com.apple.keyboard.fnState` ("F1, F2 등의 키를 표준 기능 키로 사용").
/// 값이 설정된 적 없으면 macOS 기본값 `false`를 돌려준다.
pub fn mac_fn_state() -> Option<bool> {
    let key = cf_str(c"com.apple.keyboard.fnState")?;
    // SAFETY: 글로벌 도메인 동기화 후 값을 읽고 CFRelease로 해제한다.
    unsafe {
        CFPreferencesAppSynchronize(kCFPreferencesAnyApplication);
        let val = CFPreferencesCopyAppValue(key.0, kCFPreferencesAnyApplication);
        if val.is_null() {
            return Some(false);
        }
        let _guard = CfGuard(val);
        Some(cf_to_bool(val).unwrap_or(false))
    }
}

/// 현재 연결된 물리 키보드 목록(HID Keyboard UsagePage=1, Usage=6).
pub fn connected_keyboards() -> Vec<KeyboardDevice> {
    let mut out = Vec::new();
    scan_io_class(c"IOHIDDevice", &mut out);
    scan_io_class(c"IOHIDEventService", &mut out);
    out.sort_by_key(|d| (d.vid, d.pid, d.built_in));
    out.dedup();
    out
}

fn app_exists(bundle_name: &str) -> bool {
    let sys = PathBuf::from("/Applications").join(bundle_name);
    if sys.exists() {
        return true;
    }
    std::env::var_os("HOME").map(|h| PathBuf::from(h).join("Applications").join(bundle_name).exists()).unwrap_or(false)
}

/// Logi Options+ 또는 Logi Options 설치 여부.
pub fn logi_options_installed() -> bool {
    app_exists("logioptionsplus.app") || app_exists("Logi Options.app")
}

/// 시스템 설정 › 키보드 설정 칸을 연다.
pub fn open_keyboard_settings() {
    if let Err(e) = std::process::Command::new("/usr/bin/open").arg(KEYBOARD_SETTINGS_PANE).spawn() {
        log::warn!("open keyboard settings failed: {e}");
    }
}

/// 설치된 Logi Options+ 또는 Logi Options 앱을 연다.
pub fn open_logi_options() -> bool {
    let cmd = if app_exists("logioptionsplus.app") {
        std::process::Command::new("/usr/bin/open").args(["-b", "com.logi.optionsplus"]).spawn()
    } else if app_exists("Logi Options.app") {
        std::process::Command::new("/usr/bin/open").args(["-a", "Logi Options"]).spawn()
    } else {
        return false;
    };
    match cmd {
        Ok(_) => true,
        Err(e) => {
            log::warn!("open logi options failed: {e}");
            false
        }
    }
}

/// macOS 키보드·fnState 종합 스캔.
pub fn probe(running_apps: &[String]) -> KeyboardEnv {
    let fn_state = mac_fn_state();
    let devices = connected_keyboards();
    KeyboardEnv::from_scan(Platform::Mac, fn_state, &devices, running_apps, logi_options_installed())
}

#[cfg(test)]
mod tests {
    #[test]
    fn 이_맥의_기능_키_상태와_키보드_스캔이_안전하게_동작한다() {
        let fn_state = super::mac_fn_state();
        assert!(fn_state.is_some());
        let devs = super::connected_keyboards();
        for d in &devs {
            assert!(d.built_in || d.vid != 0 || d.pid != 0);
        }
        let env = super::probe(&[]);
        assert!(env.fingerprint.starts_with("mac|fn="), "{}", env.fingerprint);
    }
}
