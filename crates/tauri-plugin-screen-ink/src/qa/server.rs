//! 루프백 전용 줄 단위 JSON TCP 하네스 서버.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::sync::Arc;
use std::time::Duration;

pub(crate) const ENV_ADDR: &str = "SCREEN_INK_QA_ADDR";
pub(crate) const ENV_TOKEN: &str = "SCREEN_INK_QA_TOKEN";
const MAX_LINE_BYTES: usize = 16 * 1024;
const SOCKET_TIMEOUT: Duration = Duration::from_secs(5);

pub(crate) type WindowLabelsFn = Arc<dyn Fn() -> Vec<String> + Send + Sync>;

/// 루프백 IP(`127.0.0.1:포트` 또는 `[::1]:포트`)만 허용한다.
pub(crate) fn validate_loopback_addr(raw: &str) -> Result<SocketAddr, &'static str> {
    let addr: SocketAddr = raw.trim().parse().map_err(|_| "invalid_addr")?;
    if !addr.ip().is_loopback() {
        return Err("non_loopback");
    }
    Ok(addr)
}

pub(crate) fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (&x, &y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

/// JSON 요청 한 줄을 해석한다. 토큰 불일치나 파싱 실패 시 `None`을 돌려줘 연결을 끊게 한다.
pub(crate) fn dispatch_line(
    line: &str,
    expected_token: &str,
    windows: &WindowLabelsFn,
) -> Option<serde_json::Value> {
    let v: serde_json::Value = serde_json::from_str(line.trim()).ok()?;
    let token = v.get("token").and_then(|t| t.as_str())?;
    if !constant_time_eq(token.as_bytes(), expected_token.as_bytes()) {
        return None;
    }
    let cmd = v.get("cmd").and_then(|c| c.as_str()).unwrap_or("");
    match cmd {
        "ping" => Some(serde_json::json!({ "ok": true, "pong": true })),
        "stats" => {
            let mut labels = windows();
            labels.sort();
            let perf = perf_stats_payload();
            Some(serde_json::json!({
                "ok": true,
                "perf": perf,
                "windowCount": labels.len(),
                "windows": labels,
            }))
        }
        "lostpointercapture"
        | "DisplayLost"
        | "inject"
        | "inject_lostpointercapture"
        | "inject_display_lost" => Some(serde_json::json!({
            "ok": false,
            "error": "not_implemented",
        })),
        _ => Some(serde_json::json!({
            "ok": false,
            "error": "unknown_cmd",
        })),
    }
}

#[cfg(any(feature = "perf-trace", test))]
fn perf_stats_payload() -> serde_json::Value {
    crate::perf::stats_json()
}

#[cfg(not(any(feature = "perf-trace", test)))]
fn perf_stats_payload() -> serde_json::Value {
    serde_json::Value::Null
}

pub(crate) fn handle_connection(stream: TcpStream, token: &str, windows: &WindowLabelsFn) {
    let _ = stream.set_read_timeout(Some(SOCKET_TIMEOUT));
    let _ = stream.set_write_timeout(Some(SOCKET_TIMEOUT));
    let Ok(mut writer) = stream.try_clone() else {
        return;
    };
    let mut reader = BufReader::new(stream);
    let mut line = String::new();
    let Ok(read_bytes) = (&mut reader).take((MAX_LINE_BYTES + 1) as u64).read_line(&mut line) else {
        return;
    };
    if read_bytes == 0 || read_bytes > MAX_LINE_BYTES || line.trim().is_empty() {
        return;
    }
    let Some(resp) = dispatch_line(&line, token, windows) else {
        // 토큰 불일치 또는 잘못된 JSON → 아무 응답 없이 연결을 끊는다.
        return;
    };
    let mut out = serde_json::to_vec(&resp).unwrap_or_default();
    out.push(b'\n');
    let _ = writer.write_all(&out);
    let _ = writer.flush();
}

pub(crate) fn spawn_server(
    addr: SocketAddr,
    token: String,
    windows: WindowLabelsFn,
) -> std::io::Result<SocketAddr> {
    let listener = TcpListener::bind(addr)?;
    let bound = listener.local_addr()?;
    let token = Arc::new(token);
    std::thread::Builder::new()
        .name("shookshok-qa-server".into())
        .spawn(move || {
            for incoming in listener.incoming() {
                let Ok(stream) = incoming else {
                    break;
                };
                let tok = token.clone();
                let wins = windows.clone();
                let _ = std::thread::Builder::new()
                    .name("shookshok-qa-conn".into())
                    .spawn(move || handle_connection(stream, &tok, &wins));
            }
        })?;
    Ok(bound)
}

#[cfg(feature = "qa-harness")]
pub(crate) fn start_from_env<R: tauri::Runtime>(app: &tauri::AppHandle<R>) {
    use tauri::Manager;
    let addr_raw = match std::env::var(ENV_ADDR) {
        Ok(v) if !v.trim().is_empty() => v,
        _ => return,
    };
    let token = match std::env::var(ENV_TOKEN) {
        Ok(v) if !v.is_empty() => v,
        _ => return,
    };
    let addr = match validate_loopback_addr(&addr_raw) {
        Ok(a) => a,
        Err(reason) => {
            log::warn!("qa-harness: refused bind address ({reason}); loopback only");
            return;
        }
    };
    let handle = app.clone();
    let windows: WindowLabelsFn = Arc::new(move || {
        let mut labels: Vec<String> = handle.webview_windows().keys().cloned().collect();
        labels.sort();
        labels
    });
    match spawn_server(addr, token, windows) {
        Ok(bound) => log::info!("qa-harness: listening on loopback port {}", bound.port()),
        Err(e) => log::warn!("qa-harness: failed to bind listener: {e}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};

    fn test_windows() -> WindowLabelsFn {
        Arc::new(|| vec!["ink-popover".to_string(), "ink-island".to_string()])
    }

    #[test]
    fn 루프백_이외의_바인드_주소는_거부한다() {
        assert!(validate_loopback_addr("127.0.0.1:0").is_ok());
        assert!(validate_loopback_addr("127.0.0.1:9123").is_ok());
        assert!(validate_loopback_addr("[::1]:0").is_ok());
        assert!(validate_loopback_addr("[::1]:9123").is_ok());

        assert_eq!(validate_loopback_addr("0.0.0.0:9123"), Err("non_loopback"));
        assert_eq!(validate_loopback_addr("192.168.0.10:9123"), Err("non_loopback"));
        assert_eq!(validate_loopback_addr("[::]:9123"), Err("non_loopback"));
        assert_eq!(validate_loopback_addr("localhost:9123"), Err("invalid_addr"));
        assert_eq!(validate_loopback_addr(""), Err("invalid_addr"));
    }

    #[test]
    fn qa_서버는_토큰_불일치를_끊고_ping_stats_미구현_주입을_응답한다() {
        let addr = validate_loopback_addr("127.0.0.1:0").unwrap();
        let bound = spawn_server(addr, "secret-qa-token".into(), test_windows()).unwrap();

        // 1. 토큰 불일치 → 응답 없이 연결 끊김
        {
            let mut s = TcpStream::connect(bound).unwrap();
            s.write_all(b"{\"token\":\"wrong\",\"cmd\":\"ping\"}\n").unwrap();
            s.flush().unwrap();
            let mut buf = Vec::new();
            s.read_to_end(&mut buf).unwrap();
            assert!(buf.is_empty(), "토큰 불일치 시 응답이 없어야 한다: {buf:?}");
        }

        // 2. 토큰 누락 → 응답 없이 연결 끊김
        {
            let mut s = TcpStream::connect(bound).unwrap();
            s.write_all(b"{\"cmd\":\"stats\"}\n").unwrap();
            s.flush().unwrap();
            let mut buf = Vec::new();
            s.read_to_end(&mut buf).unwrap();
            assert!(buf.is_empty());
        }

        // 3. 올바른 토큰 + ping
        {
            let mut s = TcpStream::connect(bound).unwrap();
            s.write_all(b"{\"token\":\"secret-qa-token\",\"cmd\":\"ping\"}\n").unwrap();
            s.flush().unwrap();
            let mut resp = String::new();
            s.read_to_string(&mut resp).unwrap();
            let v: serde_json::Value = serde_json::from_str(resp.trim()).unwrap();
            assert_eq!(v["ok"], true);
            assert_eq!(v["pong"], true);
        }

        // 4. 올바른 토큰 + stats
        {
            let mut s = TcpStream::connect(bound).unwrap();
            s.write_all(b"{\"token\":\"secret-qa-token\",\"cmd\":\"stats\"}\n").unwrap();
            s.flush().unwrap();
            let mut resp = String::new();
            s.read_to_string(&mut resp).unwrap();
            let v: serde_json::Value = serde_json::from_str(resp.trim()).unwrap();
            assert_eq!(v["ok"], true);
            assert_eq!(v["windowCount"], 2);
            assert_eq!(v["windows"], serde_json::json!(["ink-island", "ink-popover"]));
            assert!(v["perf"]["lock"].is_object());
            assert!(v["perf"]["watchdog"].is_object());
            assert!(v["perf"]["ipc"].is_array());
            assert!(v["perf"]["zoom"].is_object());
        }

        // 5. 강제 주입 자리표시자 → not_implemented
        for cmd in ["lostpointercapture", "DisplayLost"] {
            let mut s = TcpStream::connect(bound).unwrap();
            let req = serde_json::json!({ "token": "secret-qa-token", "cmd": cmd }).to_string();
            s.write_all(req.as_bytes()).unwrap();
            s.write_all(b"\n").unwrap();
            s.flush().unwrap();
            let mut resp = String::new();
            s.read_to_string(&mut resp).unwrap();
            let v: serde_json::Value = serde_json::from_str(resp.trim()).unwrap();
            assert_eq!(v["ok"], false);
            assert_eq!(v["error"], "not_implemented");
        }
    }
}
