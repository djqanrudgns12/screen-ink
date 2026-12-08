//! 관리자 전용 사용 통계 조회.
//!
//! 이 PC의 설정 폴더에 `admin-stats.json`(PostHog 개인 API 키 + 프로젝트 번호)이 있을 때만 켜진다.
//! - 키는 바이너리에 넣지 않는다. 파일이 없는 PC에서는 설정창에 탭이 보이지 않고 통신도 0건이다.
//! - 키는 화면(웹뷰)으로 돌려주지 않고, 로그·오류 문구에도 남기지 않는다.
//! - 조회 주소는 비공개 API 호스트(`us.posthog.com`)이며, 수집 주소와 다르다.

use serde::Serialize;
use serde_json::{Map, Value};
use std::path::{Path, PathBuf};
use tauri::State;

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

#[cfg(test)]
mod tests {
    use super::*;

    const KEY: &str = "test-personal-key-123";

    #[test]
    fn parses_string_or_number_project_and_trims_bom() {
        let a = parse_config(&format!("\u{feff}{{\"projectId\":\"780610\",\"personalApiKey\":\" {KEY} \"}}")).ok().unwrap();
        assert_eq!(a.project, "780610");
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
}
