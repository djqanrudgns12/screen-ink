//! E-1: `qa-harness` 로컬 루프백 TCP JSON 제어/조회 골격.
//!
//! `qa-harness` 기능이 꺼진 일반 빌드에서는 `lib.rs`에서 모듈 자체가 제외된다.

#![cfg_attr(not(feature = "qa-harness"), allow(dead_code))]

pub(crate) mod server;

/// 환경 변수(`SCREEN_INK_QA_ADDR`, `SCREEN_INK_QA_TOKEN`)가 모두 있을 때만 서버를 띄운다.
#[cfg(feature = "qa-harness")]
pub(crate) fn start_from_env<R: tauri::Runtime>(app: &tauri::AppHandle<R>) {
    server::start_from_env(app);
}
