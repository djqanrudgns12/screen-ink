//! Windows 지역 날짜·UTC 시각 유틸리티(업데이터 feature와 독립).
use std::time::{SystemTime, UNIX_EPOCH};
use windows_sys::Win32::System::SystemInformation::GetLocalTime;

/// 현재 사용자의 지역 날짜(`YYYY-MM-DD`)를 읽는다.
pub fn local_date() -> String {
    let mut now = unsafe { std::mem::zeroed() };
    unsafe { GetLocalTime(&mut now) };
    format!("{:04}-{:02}-{:02}", now.wYear, now.wMonth, now.wDay)
}

/// 현재 UTC Unix 타임스탬프(초).
pub fn unix_now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}
