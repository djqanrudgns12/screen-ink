//! Windows 지역 날짜·UTC 시각 유틸리티(업데이터 feature와 독립).
use std::time::{SystemTime, UNIX_EPOCH};
use windows_sys::Win32::System::SystemInformation::GetLocalTime;

/// 현재 사용자의 지역 날짜(`YYYY-MM-DD`)와 다음 지역 자정(+1초)까지 남은 초를 읽는다.
pub fn local_date_and_secs_until_midnight() -> (String, u64) {
    let mut now = unsafe { std::mem::zeroed() };
    unsafe { GetLocalTime(&mut now) };
    let date = format!("{:04}-{:02}-{:02}", now.wYear, now.wMonth, now.wDay);
    let secs_today = (now.wHour as u64) * 3600 + (now.wMinute as u64) * 60 + (now.wSecond as u64);
    let secs_until = 86_400u64.saturating_sub(secs_today).max(1).saturating_add(1);
    (date, secs_until)
}

/// 현재 사용자의 지역 날짜(`YYYY-MM-DD`)를 읽는다.
pub fn local_date() -> String {
    local_date_and_secs_until_midnight().0
}

/// 현재 UTC Unix 타임스탬프(초).
pub fn unix_now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

/// OS 부팅 이후 경과 시간(초). 조회 실패 시 `None`(콜드 부팅 보수적 지연).
pub fn os_uptime_secs() -> Option<u64> {
    // SAFETY: win32 `GetTickCount64`는 OS 부팅 후 경과 밀리초(수면 포함)를 반환한다.
    let ms = unsafe { windows_sys::Win32::System::SystemInformation::GetTickCount64() };
    Some(ms / 1000)
}
