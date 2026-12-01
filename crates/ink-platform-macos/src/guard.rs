//! macOS Objective-C 예외 포착 계측 가드(`NEW-03`).
//!
//! `objc2::exception::catch`로 `NSInvalidArgumentException` · `CALayerInvalidGeometry` 등
//! AppKit/QuartzCore 예외가 Rust unwinding 경계(`__rust_foreign_exception` → `SIGABRT`)로 새는 것을 막고
//! 예외 이름과 사유를 구조화 로그로 남긴다.

use std::panic::AssertUnwindSafe;

/// AppKit / CoreAnimation 경계 호출을 감싸 Objective-C 예외를 로그로 포착하고 `None`을 반환한다.
pub fn objc_guard<T>(site: &'static str, f: impl FnOnce() -> T) -> Option<T> {
    match objc2::exception::catch(AssertUnwindSafe(f)) {
        Ok(val) => Some(val),
        Err(Some(exc)) => {
            log::error!("objc exception caught at {site}: {exc:?}");
            None
        }
        Err(None) => {
            log::error!("objc nil exception caught at {site}");
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use objc2::rc::Retained;
    use objc2_foundation::NSObject;

    #[test]
    fn objc_guard는_정상_반환과_objc_예외_포착을_안전하게_처리한다() {
        assert_eq!(objc_guard("ok_case", || 42), Some(42));
        let obj = NSObject::new();
        let exc: Retained<objc2::exception::Exception> = unsafe { Retained::cast_unchecked(obj) };
        let caught: Option<()> = objc_guard("throw_case", move || objc2::exception::throw(exc));
        assert_eq!(caught, None);
    }
}
