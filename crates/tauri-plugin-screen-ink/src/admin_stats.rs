//! 관리자 전용 사용 통계 조회.
//!
//! 이 PC의 설정 폴더에 `admin-stats.json`(PostHog 개인 API 키 + 프로젝트 번호)이 있을 때만 켜진다.
//! - 키는 바이너리에 넣지 않는다. 파일이 없는 PC에서는 설정창에 탭이 보이지 않고 통신도 0건이다.
//! - 키는 화면(웹뷰)으로 돌려주지 않고, 로그·오류 문구에도 남기지 않는다.
//! - 조회 주소는 비공개 API 호스트(`us.posthog.com`)이며, 수집 주소와 다르다.

use serde::Serialize;
use serde_json::{Map, Value};
use std::path::{Path, PathBuf};
use tauri::ipc::InvokeBody;
use tauri::{AppHandle, Runtime, State};

pub const KEY_FILE_NAME: &str = "admin-stats.json";
#[cfg_attr(not(feature = "admin-stats"), allow(dead_code))]
const QUERY_HOST: &str = "https://us.posthog.com";
const MAX_SQL_BYTES: usize = 64 * 1024;
const MAX_KEY_FILE_BYTES: u64 = 16 * 1024;
#[cfg_attr(not(feature = "admin-stats"), allow(dead_code))]
const MAX_HINT_CHARS: usize = 240;

/// 설정 폴더 안 키 파일 위치(앱 시작 때 한 번 정한다).
pub struct AdminStatsState {
    key_path: PathBuf,
}

impl AdminStatsState {
    pub fn new(data_dir: &Path) -> Self {
        Self {
            key_path: data_dir.join(KEY_FILE_NAME),
        }
    }
}

/// 키 파일에서 읽은 조회 설정. `Debug`를 일부러 두지 않는다(키가 로그에 찍히지 않게).
#[cfg_attr(not(feature = "admin-stats"), allow(dead_code))]
struct QueryConfig {
    project: String,
    key: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ConfigProblem {
    Missing,
    Invalid,
}

impl ConfigProblem {
    fn code(self) -> &'static str {
        match self {
            ConfigProblem::Missing => "NOT_CONFIGURED",
            ConfigProblem::Invalid => "KEY_FILE_INVALID",
        }
    }
}

/// 키 파일 내용(JSON)을 해석한다. 프로젝트 번호는 숫자 또는 숫자 문자열, 키는 비어 있지 않은 한 줄 문자열.
fn parse_config(text: &str) -> Result<QueryConfig, ConfigProblem> {
    let value: Value = serde_json::from_str(text.trim_start_matches('\u{feff}')).map_err(|_| ConfigProblem::Invalid)?;
    let obj = value.as_object().ok_or(ConfigProblem::Invalid)?;
    let project = match obj.get("projectId") {
        Some(Value::String(s)) => s.trim().to_string(),
        Some(Value::Number(n)) => n.to_string(),
        _ => return Err(ConfigProblem::Invalid),
    };
    if project.is_empty() || project.len() > 20 || !project.bytes().all(|b| b.is_ascii_digit()) {
        return Err(ConfigProblem::Invalid);
    }
    let key = obj
        .get("personalApiKey")
        .and_then(Value::as_str)
        .map(str::trim)
        .unwrap_or_default()
        .to_string();
    if key.is_empty() || key.len() > 512 || key.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return Err(ConfigProblem::Invalid);
    }
    Ok(QueryConfig { project, key })
}

fn read_config(path: &Path) -> Result<QueryConfig, ConfigProblem> {
    let meta = std::fs::metadata(path).map_err(|_| ConfigProblem::Missing)?;
    if !meta.is_file() {
        return Err(ConfigProblem::Missing);
    }
    if meta.len() > MAX_KEY_FILE_BYTES {
        return Err(ConfigProblem::Invalid);
    }
    let text = std::fs::read_to_string(path).map_err(|_| ConfigProblem::Invalid)?;
    parse_config(&text)
}

/// 화면이 탭을 보일지 정할 때 쓰는 상태. 키 값은 담지 않는다.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AdminStatsStatus {
    /// 이 빌드에 조회 기능이 들어 있는지
    supported: bool,
    /// 키 파일이 있는지(있으면 설정창에 탭을 보인다)
    present: bool,
    /// 키 파일이 올바른지(조회 가능)
    ready: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    problem: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    project_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    key_path: Option<String>,
}

fn status_for(path: &Path) -> AdminStatsStatus {
    let supported = cfg!(feature = "admin-stats");
    match read_config(path) {
        Ok(cfg) => AdminStatsStatus {
            supported,
            present: true,
            ready: supported,
            problem: (!supported).then_some("UNSUPPORTED"),
            project_id: Some(cfg.project),
            key_path: Some(path.display().to_string()),
        },
        Err(ConfigProblem::Missing) => AdminStatsStatus {
            supported,
            present: false,
            ready: false,
            problem: Some(ConfigProblem::Missing.code()),
            project_id: None,
            key_path: None,
        },
        Err(p) => AdminStatsStatus {
            supported,
            present: true,
            ready: false,
            problem: Some(p.code()),
            project_id: None,
            key_path: Some(path.display().to_string()),
        },
    }
}

/// 조회 실패. 화면은 `code`로 안내 문구를 고른다(키·원문 응답은 담지 않는다).
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AdminStatsError {
    code: &'static str,
    retryable: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    status: Option<u16>,
    #[serde(skip_serializing_if = "Option::is_none")]
    retry_after_ms: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    hint: Option<String>,
}

impl AdminStatsError {
    fn new(code: &'static str) -> Self {
        Self {
            code,
            retryable: false,
            status: None,
            retry_after_ms: None,
            hint: None,
        }
    }

    fn retryable(mut self) -> Self {
        self.retryable = true;
        self
    }

    #[cfg_attr(not(feature = "admin-stats"), allow(dead_code))]
    fn with_status(mut self, status: u16) -> Self {
        self.status = Some(status);
        self
    }
}

/// 조회문 최소 검사: 비어 있지 않고, 너무 길지 않고, SELECT로 시작한다(읽기 전용 키지만 한 번 더 막는다).
fn validate_sql(sql: &str) -> Result<(), AdminStatsError> {
    let trimmed = sql.trim_start();
    if trimmed.is_empty() || sql.len() > MAX_SQL_BYTES {
        return Err(AdminStatsError::new("BAD_QUERY"));
    }
    let head: String = trimmed.chars().take(6).collect();
    if !head.eq_ignore_ascii_case("select") {
        return Err(AdminStatsError::new("BAD_QUERY"));
    }
    Ok(())
}

/// 오류 응답 본문에서 짧은 진단 문구를 뽑는다. 키가 섞여 있으면 지운다.
#[cfg_attr(not(feature = "admin-stats"), allow(dead_code))]
fn sanitize_hint(body: &str, key: &str) -> Option<String> {
    let detail = serde_json::from_str::<Value>(body)
        .ok()
        .and_then(|v| {
            v.get("detail")
                .or_else(|| v.get("error"))
                .and_then(Value::as_str)
                .map(str::to_string)
        })
        .unwrap_or_else(|| body.to_string());
    let scrubbed = if key.is_empty() { detail } else { detail.replace(key, "[REDACTED]") };
    let collapsed = scrubbed.split_whitespace().collect::<Vec<_>>().join(" ");
    let out: String = collapsed.chars().take(MAX_HINT_CHARS).collect();
    (!out.is_empty()).then_some(out)
}

/// HTTP 상태를 오류 코드로 나눈다(성공 2xx는 부르지 않는다).
#[cfg_attr(not(feature = "admin-stats"), allow(dead_code))]
fn classify_status(status: u16, retry_after: Option<&str>, body: &str, key: &str) -> AdminStatsError {
    match status {
        401 | 403 => AdminStatsError::new("POSTHOG_ACCESS").with_status(status),
        404 => AdminStatsError::new("POSTHOG_PROJECT_NOT_FOUND").with_status(status),
        429 => {
            let mut e = AdminStatsError::new("RATE_LIMIT").with_status(status).retryable();
            e.retry_after_ms = retry_after
                .map(str::trim)
                .and_then(|s| s.parse::<u64>().ok())
                .map(|secs| secs.min(900) * 1000);
            e
        }
        400 => {
            let mut e = AdminStatsError::new("POSTHOG_QUERY_INVALID").with_status(status);
            e.hint = sanitize_hint(body, key);
            e
        }
        502..=504 => AdminStatsError::new("POSTHOG_ERROR").with_status(status).retryable(),
        _ => AdminStatsError::new("POSTHOG_ERROR").with_status(status),
    }
}

/// 성공 응답에서 화면이 쓰는 칸만 남긴다(열 정보·타이밍 등은 버린다).
#[cfg_attr(not(feature = "admin-stats"), allow(dead_code))]
fn trim_result(value: Value) -> Result<Value, AdminStatsError> {
    let Value::Object(obj) = value else {
        return Err(AdminStatsError::new("INCOMPLETE"));
    };
    let mut out = Map::new();
    for key in ["results", "is_cached", "last_refresh", "hasMore", "error", "query_status"] {
        if let Some(v) = obj.get(key) {
            out.insert(key.to_string(), v.clone());
        }
    }
    Ok(Value::Object(out))
}

#[cfg(feature = "admin-stats")]
mod http {
    use super::{classify_status, trim_result, AdminStatsError, QueryConfig, QUERY_HOST};
    use serde_json::{json, Value};
    use std::sync::{Condvar, Mutex};
    use std::time::Duration;

    /// PostHog는 프로젝트당 동시 쿼리 3개까지만 돌린다. 이 앱에서도 3개를 넘기지 않는다.
    const MAX_CONCURRENT: usize = 3;
    const MAX_RESPONSE_BYTES: usize = 16 * 1024 * 1024;

    static SLOTS: Mutex<usize> = Mutex::new(0);
    static SLOT_FREED: Condvar = Condvar::new();
    static CLIENT: Mutex<Option<reqwest::blocking::Client>> = Mutex::new(None);

    struct Slot;

    impl Slot {
        fn acquire() -> Result<Self, AdminStatsError> {
            let guard = SLOTS.lock().unwrap_or_else(|e| e.into_inner());
            let (mut guard, timeout) = SLOT_FREED
                .wait_timeout_while(guard, Duration::from_secs(90), |n| *n >= MAX_CONCURRENT)
                .unwrap_or_else(|e| e.into_inner());
            if timeout.timed_out() && *guard >= MAX_CONCURRENT {
                return Err(AdminStatsError::new("TIMEOUT").retryable());
            }
            *guard += 1;
            Ok(Slot)
        }
    }

    impl Drop for Slot {
        fn drop(&mut self) {
            let mut guard = SLOTS.lock().unwrap_or_else(|e| e.into_inner());
            *guard = guard.saturating_sub(1);
            SLOT_FREED.notify_one();
        }
    }

    fn client() -> Option<reqwest::blocking::Client> {
        let mut slot = CLIENT.lock().unwrap_or_else(|e| e.into_inner());
        if slot.is_none() {
            *slot = reqwest::blocking::Client::builder()
                .redirect(reqwest::redirect::Policy::none())
                .connect_timeout(Duration::from_secs(8))
                .timeout(Duration::from_secs(60))
                .user_agent("Shookshok-Admin-Stats/1")
                .build()
                .ok();
        }
        slot.clone()
    }

    /// 연결 실패 뒤에는 다음 조회에서 프록시·인증서 설정을 다시 읽도록 버린다.
    fn reset_client() {
        *CLIENT.lock().unwrap_or_else(|e| e.into_inner()) = None;
    }

    pub(super) fn post_query(cfg: &QueryConfig, sql: &str, force: bool) -> Result<Value, AdminStatsError> {
        let _slot = Slot::acquire()?;
        let Some(client) = client() else {
            return Err(AdminStatsError::new("NETWORK").retryable());
        };
        let body = json!({
            "query": {
                "kind": "HogQLQuery",
                "query": sql,
                // 날짜는 조회문에서 한 번만 자른다. 기본 7일 필터가 비교 기간을 자르지 않게 all로 둔다.
                "filters": { "dateRange": { "date_from": "all" }, "filterTestAccounts": false },
            },
            "refresh": if force { "force_blocking" } else { "blocking" },
            "name": "Shookshok in-app stats",
        });
        let url = format!("{QUERY_HOST}/api/projects/{}/query/", cfg.project);
        let resp = client
            .post(url)
            .bearer_auth(&cfg.key)
            .header(reqwest::header::CONTENT_TYPE, "application/json")
            .body(body.to_string())
            .send();
        let resp = match resp {
            Ok(r) => r,
            Err(e) => {
                reset_client();
                let code = if e.is_timeout() { "TIMEOUT" } else { "NETWORK" };
                log::warn!("admin stats query failed: {code}");
                return Err(AdminStatsError::new(code).retryable());
            }
        };
        let status = resp.status().as_u16();
        let retry_after = resp
            .headers()
            .get(reqwest::header::RETRY_AFTER)
            .and_then(|v| v.to_str().ok())
            .map(str::to_string);
        let text = match resp.text() {
            Ok(t) => t,
            Err(e) => {
                let code = if e.is_timeout() { "TIMEOUT" } else { "NETWORK" };
                log::warn!("admin stats response read failed: {code}");
                return Err(AdminStatsError::new(code).retryable());
            }
        };
        if !(200..300).contains(&status) {
            let err = classify_status(status, retry_after.as_deref(), &text, &cfg.key);
            log::warn!("admin stats query failed: code={} status={status}", err.code);
            return Err(err);
        }
        if text.len() > MAX_RESPONSE_BYTES {
            return Err(AdminStatsError::new("INCOMPLETE"));
        }
        let value: Value = serde_json::from_str(&text).map_err(|_| AdminStatsError::new("INCOMPLETE"))?;
        trim_result(value)
    }
}

fn run_query_blocking(path: &Path, sql: &str, force: bool) -> Result<Value, AdminStatsError> {
    validate_sql(sql)?;
    let cfg = read_config(path).map_err(|p| AdminStatsError::new(p.code()))?;
    #[cfg(feature = "admin-stats")]
    {
        http::post_query(&cfg, sql, force)
    }
    #[cfg(not(feature = "admin-stats"))]
    {
        let _ = (cfg, force);
        Err(AdminStatsError::new("UNSUPPORTED"))
    }
}

/// 키 파일 상태(탭을 보일지·조회 가능 여부). 파일만 읽고 통신하지 않는다.
#[tauri::command]
pub async fn admin_stats_status(state: State<'_, AdminStatsState>) -> Result<AdminStatsStatus, String> {
    let path = state.key_path.clone();
    Ok(tauri::async_runtime::spawn_blocking(move || status_for(&path))
        .await
        .unwrap_or_else(|_| status_for(Path::new(""))))
}

/// HogQL 조회 한 건. `force`면 PostHog 캐시를 무시하고 다시 집계한다.
/// 블로킹 HTTP는 비동기 런타임 밖의 전용 스레드에서 돌린다.
#[tauri::command]
pub async fn admin_stats_query(state: State<'_, AdminStatsState>, sql: String, force: Option<bool>) -> Result<Value, AdminStatsError> {
    let path = state.key_path.clone();
    let force = force.unwrap_or(false);
    let (tx, mut rx) = tauri::async_runtime::channel(1);
    let spawned = std::thread::Builder::new()
        .name("ink-admin-stats".into())
        .spawn(move || {
            let _ = tx.blocking_send(run_query_blocking(&path, &sql, force));
        });
    if spawned.is_err() {
        return Err(AdminStatsError::new("UNAVAILABLE").retryable());
    }
    rx.recv().await.unwrap_or_else(|| Err(AdminStatsError::new("UNAVAILABLE").retryable()))
}

// ───────────────────────── 보고서 저장 · 바깥 링크 열기 ─────────────────────────

/// 보고서 파일 크기 상한(화면이 만든 Excel·CSV·JSON)
const MAX_REPORT_BYTES: usize = 20 * 1024 * 1024;
const MAX_REPORT_NAME_CHARS: usize = 120;
/// 원본 바이트로 보낼 때 파일 이름을 담는 머리글(퍼센트 인코딩)
const REPORT_NAME_HEADER: &str = "x-ink-name";
const REPORT_EXTS: [&str; 3] = ["xlsx", "csv", "json"];
#[cfg_attr(not(feature = "admin-stats"), allow(dead_code))]
const MAX_LINK_BYTES: usize = 2048;
/// 공식 안내 사이트(이 호스트와 그 아래 경로만 연다)
#[cfg_attr(not(feature = "admin-stats"), allow(dead_code))]
const SITE_HOST: &str = "shookshok.link";

/// 보고서 저장 결과. 취소면 `saved: false`.
#[cfg_attr(not(feature = "admin-stats"), allow(dead_code))]
#[derive(Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SavedReport {
    saved: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    path: Option<String>,
}

/// 표준 base64(끝 채움 `=` 0~2개) → 바이트. 다른 글자가 섞이면 `None`.
fn decode_base64(text: &str) -> Option<Vec<u8>> {
    let body = text.trim_end_matches('=');
    if text.len() - body.len() > 2 || body.len() % 4 == 1 {
        return None;
    }
    let mut out = Vec::with_capacity(body.len() / 4 * 3 + 2);
    let (mut acc, mut bits) = (0u32, 0u32);
    for b in body.bytes() {
        let v = match b {
            b'A'..=b'Z' => b - b'A',
            b'a'..=b'z' => b - b'a' + 26,
            b'0'..=b'9' => b - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => return None,
        };
        acc = (acc << 6) | u32::from(v);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits) as u8);
            acc &= (1 << bits) - 1;
        }
    }
    Some(out)
}

/// 요청 본문 → (파일 이름, 바이트). 원본 바이트(+ 이름 머리글) 또는 JSON `{ fileName, base64 }`.
fn report_from_body(body: &InvokeBody, name_header: Option<&str>) -> Result<(String, Vec<u8>), AdminStatsError> {
    let (name, bytes) = match body {
        InvokeBody::Raw(raw) => {
            if raw.len() > MAX_REPORT_BYTES {
                return Err(AdminStatsError::new("TOO_LARGE"));
            }
            let name = name_header.map(crate::commands::draw::percent_decode_utf8).unwrap_or_default();
            (name, raw.clone())
        }
        InvokeBody::Json(val) => {
            let encoded = val
                .get("base64")
                .and_then(Value::as_str)
                .ok_or_else(|| AdminStatsError::new("BAD_REQUEST"))?;
            if encoded.len() > MAX_REPORT_BYTES.div_ceil(3) * 4 {
                return Err(AdminStatsError::new("TOO_LARGE"));
            }
            let bytes = decode_base64(encoded).ok_or_else(|| AdminStatsError::new("BAD_REQUEST"))?;
            let name = val.get("fileName").and_then(Value::as_str).unwrap_or_default().to_string();
            (name, bytes)
        }
    };
    if bytes.is_empty() {
        return Err(AdminStatsError::new("BAD_REQUEST"));
    }
    if bytes.len() > MAX_REPORT_BYTES {
        return Err(AdminStatsError::new("TOO_LARGE"));
    }
    Ok((name, bytes))
}

/// 파일 이름에 둘 수 없는 글자: 경로 구분자·Windows 금지 문자·제어 문자·보이지 않는 방향 바꿈 문자
fn is_forbidden_name_char(c: char) -> bool {
    matches!(c, '/' | '\\' | ':' | '<' | '>' | '"' | '|' | '?' | '*')
        || c.is_control()
        || matches!(c, '\u{200B}'..='\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}' | '\u{FEFF}')
}

/// Windows 장치 이름(CON·NUL·COM1 등)인지
fn is_reserved_device_name(stem: &str) -> bool {
    let head = stem.split('.').next().unwrap_or(stem).trim_end().to_ascii_uppercase();
    let numbered = (head.starts_with("COM") || head.starts_with("LPT"))
        && head.len() == 4
        && matches!(head.as_bytes()[3], b'1'..=b'9');
    numbered || matches!(head.as_str(), "CON" | "PRN" | "AUX" | "NUL")
}

/// 화면이 준 파일 이름을 정리한다. 확장자는 xlsx·csv·json만 받는다.
/// 돌려주는 값: (정리한 이름, 소문자 확장자)
fn sanitize_report_name(name: &str) -> Result<(String, &'static str), AdminStatsError> {
    let bad = || AdminStatsError::new("BAD_FILE_NAME");
    let cleaned: String = name.chars().filter(|c| !is_forbidden_name_char(*c)).collect();
    let (stem, ext) = cleaned.trim().rsplit_once('.').ok_or_else(bad)?;
    let ext = REPORT_EXTS
        .into_iter()
        .find(|e| e.eq_ignore_ascii_case(ext.trim()))
        .ok_or_else(bad)?;
    let edge = |c: char| c == '.' || c.is_whitespace();
    let stem: String = stem.trim_matches(edge).chars().take(MAX_REPORT_NAME_CHARS).collect();
    let stem = stem.trim_end_matches(edge);
    if stem.is_empty() {
        return Err(bad());
    }
    let prefix = if is_reserved_device_name(stem) { "_" } else { "" };
    Ok((format!("{prefix}{stem}.{ext}"), ext))
}

/// 고른 경로의 확장자가 요청과 다르면 붙인다(허용한 확장자로만 쓴다).
#[cfg_attr(not(feature = "admin-stats"), allow(dead_code))]
fn with_report_ext(path: PathBuf, ext: &str) -> PathBuf {
    let same = path
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case(ext));
    if same {
        return path;
    }
    let mut s = path.into_os_string();
    s.push(".");
    s.push(ext);
    PathBuf::from(s)
}

/// 바깥 링크 허용 검사: 공식 사이트(그 아래 경로 포함)와 키 파일 프로젝트의 분석 화면
/// (`https://us.posthog.com/project/<번호>/…`)만. 그 밖은 `BAD_LINK`.
/// 기능이 꺼진 빌드에는 들어가지 않는다(조회 주소 문자열을 바이너리에 남기지 않음).
#[cfg_attr(not(feature = "admin-stats"), allow(dead_code))]
fn validate_link(url: &str, project: &str) -> Result<(), AdminStatsError> {
    let bad = || AdminStatsError::new("BAD_LINK");
    if url.is_empty() || url.len() > MAX_LINK_BYTES {
        return Err(bad());
    }
    // 보이는 ASCII만. 사용자 정보(@)·백슬래시·따옴표·꺾쇠 등은 받지 않는다.
    let odd = |b: u8| !b.is_ascii_graphic() || matches!(b, b'\\' | b'@' | b'"' | b'<' | b'>' | b'`' | b'{' | b'}' | b'|' | b'^');
    if url.bytes().any(odd) {
        return Err(bad());
    }
    let rest = url.strip_prefix("https://").ok_or_else(bad)?;
    let host_end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let (host, tail) = rest.split_at(host_end);
    let path = &tail[..tail.find(['?', '#']).unwrap_or(tail.len())];
    if path.contains("..") || path.to_ascii_lowercase().contains("%2e") {
        return Err(bad());
    }
    if host == SITE_HOST {
        return Ok(());
    }
    let analytics_host = QUERY_HOST.strip_prefix("https://").unwrap_or(QUERY_HOST);
    let id = path.strip_prefix("/project/").map(|p| p.split('/').next().unwrap_or_default());
    if host == analytics_host && !project.is_empty() && id == Some(project) {
        return Ok(());
    }
    Err(bad())
}

fn open_link_blocking(path: &Path, url: &str) -> Result<(), AdminStatsError> {
    let cfg = read_config(path).map_err(|p| AdminStatsError::new(p.code()))?;
    #[cfg(feature = "admin-stats")]
    {
        validate_link(url, &cfg.project)?;
        report::open_in_browser(url)
    }
    #[cfg(not(feature = "admin-stats"))]
    {
        let _ = (cfg, url);
        Err(AdminStatsError::new("UNSUPPORTED"))
    }
}

#[cfg(feature = "admin-stats")]
mod report {
    use super::{with_report_ext, AdminStatsError, SavedReport};
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicBool, Ordering};
    use tauri::{AppHandle, Runtime};

    /// 저장 대화상자는 한 번에 하나만 띄운다.
    static SAVING: AtomicBool = AtomicBool::new(false);

    struct SavingGuard;

    impl SavingGuard {
        fn acquire() -> Option<Self> {
            SAVING
                .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
                .ok()
                .map(|_| SavingGuard)
        }
    }

    impl Drop for SavingGuard {
        fn drop(&mut self) {
            SAVING.store(false, Ordering::Release);
        }
    }

    fn filter_label(ext: &str) -> &'static str {
        match ext {
            "xlsx" => "Excel",
            "csv" => "CSV",
            _ => "JSON",
        }
    }

    /// 저장 대화상자 → 고른 경로(취소 = `None`). 맥은 이미지 '다른 이름으로 저장'처럼 부모 창 없이 runModal로 띄운다.
    async fn pick_path<R: Runtime>(app: &AppHandle<R>, file_name: String, ext: &'static str) -> Result<Option<PathBuf>, String> {
        let label = filter_label(ext);
        #[cfg(target_os = "macos")]
        {
            let _ = app;
            tauri::async_runtime::spawn_blocking(move || {
                rfd::FileDialog::new().set_file_name(&file_name).add_filter(label, &[ext]).save_file()
            })
            .await
            .map_err(|e| e.to_string())
        }
        #[cfg(not(target_os = "macos"))]
        {
            use tauri_plugin_dialog::DialogExt;
            let dialog = app.dialog().file().add_filter(label, &[ext]).set_file_name(&file_name);
            let picked = tauri::async_runtime::spawn_blocking(move || dialog.blocking_save_file())
                .await
                .map_err(|e| e.to_string())?;
            picked.map(|p| p.into_path().map_err(|e| e.to_string())).transpose()
        }
    }

    pub(super) async fn save_with_dialog<R: Runtime>(
        app: &AppHandle<R>,
        file_name: String,
        ext: &'static str,
        bytes: Vec<u8>,
    ) -> Result<SavedReport, AdminStatsError> {
        let Some(_guard) = SavingGuard::acquire() else {
            return Err(AdminStatsError::new("BUSY"));
        };
        let picked = pick_path(app, file_name, ext).await.map_err(|e| {
            log::warn!("admin stats report dialog failed: {e}");
            AdminStatsError::new("DIALOG_FAILED")
        })?;
        let Some(path) = picked else {
            return Ok(SavedReport { saved: false, path: None });
        };
        let path = with_report_ext(path, ext);
        let target = path.clone();
        let written = tauri::async_runtime::spawn_blocking(move || ink_store::write_bytes_atomic(&target, &bytes)).await;
        if !matches!(written, Ok(Ok(()))) {
            log::warn!("admin stats report write failed");
            return Err(AdminStatsError::new("WRITE_FAILED"));
        }
        Ok(SavedReport {
            saved: true,
            path: Some(path.display().to_string()),
        })
    }

    /// 기본 브라우저로 연다(검사를 통과한 주소만 들어온다).
    pub(super) fn open_in_browser(url: &str) -> Result<(), AdminStatsError> {
        #[cfg(windows)]
        let res = std::process::Command::new("explorer").arg(url).spawn();
        #[cfg(target_os = "macos")]
        let res = std::process::Command::new("/usr/bin/open").arg(url).spawn();
        #[cfg(all(not(windows), not(target_os = "macos")))]
        let res = std::process::Command::new("xdg-open").arg(url).spawn();
        res.map(|_| ()).map_err(|e| {
            log::warn!("admin stats link open failed: {e}");
            AdminStatsError::new("OPEN_FAILED")
        })
    }
}

/// 화면이 만든 보고서(xlsx·csv·json)를 저장 대화상자에서 고른 곳에 쓴다. 키 파일이 올바른 PC에서만.
/// 본문: 원본 바이트 + `x-ink-name`(퍼센트 인코딩한 파일 이름) 머리글, 또는 JSON `{ fileName, base64 }`.
#[tauri::command]
pub async fn admin_stats_save_report<R: Runtime>(
    app: AppHandle<R>,
    state: State<'_, AdminStatsState>,
    request: tauri::ipc::Request<'_>,
) -> Result<SavedReport, AdminStatsError> {
    let name_header = request.headers().get(REPORT_NAME_HEADER).and_then(|v| v.to_str().ok());
    let (raw_name, bytes) = report_from_body(request.body(), name_header)?;
    let (file_name, ext) = sanitize_report_name(&raw_name)?;
    let path = state.key_path.clone();
    tauri::async_runtime::spawn_blocking(move || read_config(&path).map(|_| ()))
        .await
        .map_err(|_| AdminStatsError::new("UNAVAILABLE").retryable())?
        .map_err(|p| AdminStatsError::new(p.code()))?;
    #[cfg(feature = "admin-stats")]
    {
        report::save_with_dialog(&app, file_name, ext, bytes).await
    }
    #[cfg(not(feature = "admin-stats"))]
    {
        let _ = (app, file_name, ext, bytes);
        Err(AdminStatsError::new("UNSUPPORTED"))
    }
}

/// 허용한 바깥 주소만 기본 브라우저로 연다(공식 사이트, 키 파일 프로젝트의 분석 화면).
#[tauri::command]
pub async fn admin_stats_open_link(state: State<'_, AdminStatsState>, url: String) -> Result<(), AdminStatsError> {
    let path = state.key_path.clone();
    tauri::async_runtime::spawn_blocking(move || open_link_blocking(&path, &url))
        .await
        .unwrap_or_else(|_| Err(AdminStatsError::new("UNAVAILABLE").retryable()))
}

#[cfg(test)]
mod tests {
    use super::*;

    const KEY: &str = "test-personal-key-123";

    #[test]
    fn parses_string_or_number_project_and_trims_bom() {
        let a = parse_config(&format!("\u{feff}{{\"projectId\":\"424242\",\"personalApiKey\":\" {KEY} \"}}")).ok().unwrap();
        assert_eq!(a.project, "424242");
        assert_eq!(a.key, KEY);
        let b = parse_config(&format!("{{\"projectId\":42,\"personalApiKey\":\"{KEY}\"}}")).ok().unwrap();
        assert_eq!(b.project, "42");
    }

    #[test]
    fn rejects_bad_key_files() {
        for text in [
            "not json",
            "[]",
            "{\"personalApiKey\":\"k\"}",
            "{\"projectId\":\"12a\",\"personalApiKey\":\"k\"}",
            "{\"projectId\":\"\",\"personalApiKey\":\"k\"}",
            "{\"projectId\":\"1\"}",
            "{\"projectId\":\"1\",\"personalApiKey\":\"   \"}",
            "{\"projectId\":\"1\",\"personalApiKey\":\"two words\"}",
        ] {
            assert_eq!(parse_config(text).err(), Some(ConfigProblem::Invalid), "{text}");
        }
    }

    #[test]
    fn status_hides_tab_without_file_and_never_exposes_key() {
        let dir = std::env::temp_dir().join(format!("ink-admin-stats-{}-{}", std::process::id(), line!()));
        std::fs::create_dir_all(&dir).unwrap();
        let state = AdminStatsState::new(&dir);

        let missing = status_for(&state.key_path);
        assert!(!missing.present && !missing.ready);
        assert_eq!(missing.problem, Some("NOT_CONFIGURED"));
        assert!(missing.key_path.is_none());

        std::fs::write(&state.key_path, "{oops").unwrap();
        let invalid = status_for(&state.key_path);
        assert!(invalid.present && !invalid.ready);
        assert_eq!(invalid.problem, Some("KEY_FILE_INVALID"));

        std::fs::write(&state.key_path, format!("{{\"projectId\":\"7\",\"personalApiKey\":\"{KEY}\"}}")).unwrap();
        let ok = status_for(&state.key_path);
        assert!(ok.present);
        assert_eq!(ok.ready, cfg!(feature = "admin-stats"));
        assert_eq!(ok.project_id.as_deref(), Some("7"));
        let json = serde_json::to_string(&ok).unwrap();
        assert!(!json.contains(KEY), "상태 응답에 키가 섞이면 안 된다: {json}");

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn query_without_key_file_fails_before_any_network() {
        let dir = std::env::temp_dir().join(format!("ink-admin-stats-{}-{}", std::process::id(), line!()));
        let err = run_query_blocking(&dir.join(KEY_FILE_NAME), "SELECT 1", false).unwrap_err();
        assert_eq!(err.code, "NOT_CONFIGURED");
    }

    #[test]
    fn validates_sql_shape() {
        assert!(validate_sql("SELECT 1").is_ok());
        assert!(validate_sql("  select count() FROM events").is_ok());
        assert_eq!(validate_sql("").unwrap_err().code, "BAD_QUERY");
        assert_eq!(validate_sql("DELETE FROM events").unwrap_err().code, "BAD_QUERY");
        assert_eq!(validate_sql(&format!("SELECT {}", "x".repeat(MAX_SQL_BYTES))).unwrap_err().code, "BAD_QUERY");
    }

    #[test]
    fn classifies_http_failures() {
        assert_eq!(classify_status(401, None, "", KEY).code, "POSTHOG_ACCESS");
        assert_eq!(classify_status(403, None, "", KEY).code, "POSTHOG_ACCESS");
        assert_eq!(classify_status(404, None, "", KEY).code, "POSTHOG_PROJECT_NOT_FOUND");
        let rl = classify_status(429, Some(" 30 "), "", KEY);
        assert_eq!((rl.code, rl.retryable, rl.retry_after_ms), ("RATE_LIMIT", true, Some(30_000)));
        assert_eq!(classify_status(429, Some("99999"), "", KEY).retry_after_ms, Some(900_000));
        assert!(classify_status(503, None, "", KEY).retryable);
        assert!(!classify_status(500, None, "", KEY).retryable);
    }

    #[test]
    fn invalid_query_hint_is_short_and_scrubs_the_key() {
        let body = format!("{{\"type\":\"validation_error\",\"detail\":\"bad   token {KEY} near\\n line 3\"}}");
        let e = classify_status(400, None, &body, KEY);
        assert_eq!(e.code, "POSTHOG_QUERY_INVALID");
        let hint = e.hint.unwrap();
        assert_eq!(hint, "bad token [REDACTED] near line 3");
        let long = classify_status(400, None, &"y".repeat(1000), KEY).hint.unwrap();
        assert_eq!(long.chars().count(), MAX_HINT_CHARS);
    }

    #[test]
    fn trims_success_payload_to_known_fields() {
        let v = serde_json::json!({
            "results": [[1, 2]],
            "is_cached": true,
            "last_refresh": "2026-12-08T00:00:00Z",
            "columns": ["a", "b"],
            "timings": [],
        });
        let out = trim_result(v).unwrap();
        assert_eq!(out.as_object().unwrap().len(), 3);
        assert!(out.get("columns").is_none());
        assert_eq!(trim_result(serde_json::json!([1])).unwrap_err().code, "INCOMPLETE");
    }

    fn name_ok(name: &str) -> (String, &'static str) {
        sanitize_report_name(name).unwrap_or_else(|e| panic!("{name} → {}", e.code))
    }

    #[test]
    fn report_name_keeps_allowed_extensions_and_strips_path_parts() {
        let plain = "Shookshok-통계-2026-12-08-7일-production.csv";
        assert_eq!(name_ok(plain), (plain.to_string(), "csv"));
        assert_eq!(name_ok("..\\..\\evil/리포트.XLSX"), ("evil리포트.xlsx".to_string(), "xlsx"));
        assert_eq!(name_ok("C:report.json").0, "Creport.json");
        assert_eq!(name_ok("a\u{0007}b\u{202E}c\nd.json").0, "abcd.json");
        assert_eq!(name_ok("  snap shot .json  ").0, "snap shot.json");
        assert_eq!(name_ok("re<po>rt|?*\".csv").0, "report.csv");
        assert_eq!(name_ok("CON.csv").0, "_CON.csv");
        assert_eq!(name_ok("com1.json").0, "_com1.json");
        assert_eq!(name_ok("COM0.csv").0, "COM0.csv");
        let long = name_ok(&format!("{}.xlsx", "가".repeat(300))).0;
        assert_eq!(long.chars().count(), MAX_REPORT_NAME_CHARS + ".xlsx".len());
    }

    #[test]
    fn report_name_rejects_other_extensions_and_empty_stems() {
        for name in ["report.exe", "report.csv.exe", "report.cmd", "report", "", ".csv", "...csv", "  .json", "report.xls", "a.cs v"] {
            assert_eq!(sanitize_report_name(name).unwrap_err().code, "BAD_FILE_NAME", "{name}");
        }
    }

    #[test]
    fn decodes_standard_base64_only() {
        assert_eq!(decode_base64("TWFu").unwrap(), b"Man");
        assert_eq!(decode_base64("TWE=").unwrap(), b"Ma");
        assert_eq!(decode_base64("TQ==").unwrap(), b"M");
        assert_eq!(decode_base64("TQ").unwrap(), b"M");
        assert_eq!(decode_base64("+/8=").unwrap(), [0xfb, 0xff]);
        for bad in ["T", "TQ===", "TQ=x", "TW Fu", "TW-u", "TW_u"] {
            assert!(decode_base64(bad).is_none(), "{bad}");
        }
    }

    #[test]
    fn report_body_accepts_raw_bytes_or_base64_json() {
        let (name, bytes) =
            report_from_body(&InvokeBody::Raw(b"a,b".to_vec()), Some("Shookshok-%ED%86%B5%EA%B3%84.csv")).unwrap();
        assert_eq!((name.as_str(), bytes.as_slice()), ("Shookshok-통계.csv", &b"a,b"[..]));

        let json = InvokeBody::Json(serde_json::json!({ "fileName": "x.json", "base64": "TWFu" }));
        let (name, bytes) = report_from_body(&json, None).unwrap();
        assert_eq!((name.as_str(), bytes.as_slice()), ("x.json", &b"Man"[..]));

        let code = |body: InvokeBody| report_from_body(&body, Some("x.csv")).unwrap_err().code;
        assert_eq!(code(InvokeBody::Raw(Vec::new())), "BAD_REQUEST");
        assert_eq!(code(InvokeBody::Raw(vec![0; MAX_REPORT_BYTES + 1])), "TOO_LARGE");
        assert_eq!(code(InvokeBody::Json(serde_json::json!({ "fileName": "x.csv" }))), "BAD_REQUEST");
        assert_eq!(code(InvokeBody::Json(serde_json::json!({ "fileName": "x.csv", "base64": "%%%%" }))), "BAD_REQUEST");
        let huge = "A".repeat(MAX_REPORT_BYTES / 3 * 4 + 8);
        assert_eq!(code(InvokeBody::Json(serde_json::json!({ "fileName": "x.csv", "base64": huge }))), "TOO_LARGE");
    }

    #[test]
    fn picked_path_always_ends_with_requested_extension() {
        let p = |s: &str| PathBuf::from(s);
        assert_eq!(with_report_ext(p("out/a.csv"), "csv"), p("out/a.csv"));
        assert_eq!(with_report_ext(p("out/a.CSV"), "csv"), p("out/a.CSV"));
        assert_eq!(with_report_ext(p("out/a"), "xlsx"), p("out/a.xlsx"));
        assert_eq!(with_report_ext(p("out/a.bat"), "json"), p("out/a.bat.json"));
    }

    const PROJECT: &str = "424242";

    #[test]
    fn allows_site_and_own_project_links() {
        for url in [
            "https://shookshok.link",
            "https://shookshok.link/",
            "https://shookshok.link/privacy/",
            "https://shookshok.link/guides/mac/?utm_source=app#top",
            "https://shookshok.link?x=1",
            "https://us.posthog.com/project/424242",
            "https://us.posthog.com/project/424242/dashboard/2442582",
            "https://us.posthog.com/project/424242?tab=x",
        ] {
            assert!(validate_link(url, PROJECT).is_ok(), "{url}");
        }
    }

    #[test]
    fn rejects_other_hosts_schemes_projects_and_tricks() {
        let long = format!("https://shookshok.link/{}", "a".repeat(MAX_LINK_BYTES));
        for url in [
            "",
            long.as_str(),
            "http://shookshok.link/",
            "HTTPS://shookshok.link/",
            "javascript:alert(1)",
            "ftp://shookshok.link/",
            "data:text/html,x",
            " https://shookshok.link/",
            "https://shookshok.link/ x",
            "https://shookshok.link/\u{AC00}",
            "https://shookshok.link.evil.example/",
            "https://www.shookshok.link/",
            "https://evil.example/shookshok.link",
            "https://shookshok.link:8443/",
            "https://user@shookshok.link/",
            "https://user:pw@shookshok.link/",
            "https://shookshok.link@evil.example/",
            "https://shookshok.link\\@evil.example/",
            "https://shookshok.link\\evil.example",
            "https://shookshok.link/../x",
            "https://us.posthog.com/",
            "https://us.posthog.com/settings",
            "https://us.posthog.com/project/999/dashboard/1",
            "https://us.posthog.com/project/4242420/",
            "https://us.posthog.com/project/424242a/",
            "https://us.posthog.com/project//424242/",
            "https://us.posthog.com/project/424242/../999/",
            "https://us.posthog.com/project/424242/%2E%2E/999",
            "https://us.posthog.com/project/424242/%2e%2e/999",
            "https://us.posthog.com:443/project/424242/",
            "https://eu.posthog.com/project/424242/",
            "https://us.posthog.com.evil.example/project/424242/",
        ] {
            assert_eq!(validate_link(url, PROJECT).unwrap_err().code, "BAD_LINK", "{url}");
        }
        // 키 파일 프로젝트 번호가 없으면 분석 화면 링크는 열지 않는다
        assert!(validate_link("https://us.posthog.com/project/424242/", "").is_err());
    }

    #[test]
    fn open_link_needs_key_file_and_checks_before_opening() {
        let dir = std::env::temp_dir().join(format!("ink-admin-stats-{}-{}", std::process::id(), line!()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join(KEY_FILE_NAME);
        let missing = open_link_blocking(&path, "https://shookshok.link/").unwrap_err();
        assert_eq!(missing.code, "NOT_CONFIGURED");

        std::fs::write(&path, format!("{{\"projectId\":\"{PROJECT}\",\"personalApiKey\":\"{KEY}\"}}")).unwrap();
        let other = open_link_blocking(&path, "https://us.posthog.com/project/1/").unwrap_err();
        // 기능이 꺼진 빌드는 주소를 보지 않고 UNSUPPORTED
        let expected = if cfg!(feature = "admin-stats") { "BAD_LINK" } else { "UNSUPPORTED" };
        assert_eq!(other.code, expected);
        let json = serde_json::to_string(&other).unwrap();
        assert!(!json.contains(KEY), "오류에 키가 섞이면 안 된다: {json}");
        #[cfg(not(feature = "admin-stats"))]
        assert_eq!(open_link_blocking(&path, "https://shookshok.link/").unwrap_err().code, "UNSUPPORTED");

        let _ = std::fs::remove_dir_all(&dir);
    }
}
