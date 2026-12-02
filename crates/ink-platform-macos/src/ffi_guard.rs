//! FFI 경계 패닉 방벽(B-16 · C2-03).
//!
//! `extern "C"` 콜백이 Rust 패닉을 CoreFoundation/CoreGraphics 경계 너머로 던지면 UB/중단이 되므로,
//! 모든 FFI 진입점을 [`ffi_guard!`]로 감싸 패닉을 포착·기록하고 안전한 기본값을 돌려준다.

use std::any::Any;

/// 패닉 페이로드에서 민감 정보 없는 짧은 설명만 추출해 로그에 남긴다.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub(crate) fn log_panic(name: &str, payload: &(dyn Any + Send)) {
    let msg = if let Some(s) = payload.downcast_ref::<&str>() {
        *s
    } else if let Some(s) = payload.downcast_ref::<String>() {
        s.as_str()
    } else {
        "non-string panic payload"
    };
    log::error!("ffi_guard[{name}]: panic caught across FFI boundary: {msg}");
}

/// FFI 콜백 최외곽 패닉 가드. 패닉 시 오류를 기록하고 `$fallback`을 반환한다.
#[cfg_attr(not(target_os = "macos"), allow(unused_macros))]
macro_rules! ffi_guard {
    ($name:literal, $fallback:expr, $body:block) => {{
        match ::std::panic::catch_unwind(::std::panic::AssertUnwindSafe(|| $body)) {
            Ok(v) => v,
            Err(payload) => {
                $crate::ffi_guard::log_panic($name, &*payload);
                $fallback
            }
        }
    }};
}

#[cfg(test)]
mod tests {
    extern "C" fn panicking_c_cb(should_panic: i32) -> i32 {
        ffi_guard!("test_c_cb", -7, {
            if should_panic == 1 {
                panic!("boom str");
            }
            if should_panic == 2 {
                panic!("boom string: {}", 99);
            }
            77
        })
    }

    #[test]
    fn ffi_가드는_정상값은_그대로_패닉은_기본값을_반환한다() {
        assert_eq!(panicking_c_cb(0), 77);
        assert_eq!(panicking_c_cb(1), -7);
        assert_eq!(panicking_c_cb(2), -7);
    }
}
