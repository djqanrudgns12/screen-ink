use super::store::QueuedEvent;

pub const MAX_BATCH_BODY_BYTES: usize = 32 * 1024;
const MAX_RETRY_AFTER_SECS: u64 = 86_400;

#[cfg_attr(not(any(test, feature = "telemetry")), allow(dead_code))]
pub(super) fn encode_checked_batch(batch: &[QueuedEvent]) -> Result<Vec<u8>, u16> {
    let Ok(body) = serde_json::to_vec(&serde_json::json!({ "batch": batch })) else {
        return Err(400);
    };
    if body.len() > MAX_BATCH_BODY_BYTES {
        return Err(413);
    }
    Ok(body)
}

/// 정수 초 또는 RFC 9110 IMF-fixdate `Retry-After`를 해석해 대기 초(`1..=86400`)를 반환한다.
#[cfg_attr(not(any(test, feature = "telemetry")), allow(dead_code))]
pub(super) fn parse_retry_after_header(raw: Option<&str>, date_header: Option<&str>, local_now_unix: u64) -> Option<u64> {
    let trimmed = raw?.trim();
    if trimmed.is_empty() {
        return None;
    }
    if trimmed.bytes().all(|b| b.is_ascii_digit()) {
        return trimmed.parse::<u64>().ok().map(|s| s.clamp(1, MAX_RETRY_AFTER_SECS));
    }
    let target_unix = parse_http_date(trimmed)?;
    let ref_now = date_header.and_then(parse_http_date).unwrap_or(local_now_unix);
    Some(target_unix.saturating_sub(ref_now).clamp(1, MAX_RETRY_AFTER_SECS))
}

#[cfg_attr(not(any(test, feature = "telemetry")), allow(dead_code))]
fn parse_fixed_digits(raw: &str, expected_len: usize) -> Option<i64> {
    if raw.len() != expected_len || !raw.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    raw.parse::<i64>().ok()
}

#[cfg_attr(not(any(test, feature = "telemetry")), allow(dead_code))]
fn parse_http_date(raw: &str) -> Option<u64> {
    let (weekday, rest) = raw.trim().split_once(',')?;
    if !matches!(weekday, "Mon" | "Tue" | "Wed" | "Thu" | "Fri" | "Sat" | "Sun") {
        return None;
    }
    let mut parts = rest.split_whitespace();
    let day = parse_fixed_digits(parts.next()?, 2)?;
    let month: i64 = match parts.next()? {
        "Jan" => 1,
        "Feb" => 2,
        "Mar" => 3,
        "Apr" => 4,
        "May" => 5,
        "Jun" => 6,
        "Jul" => 7,
        "Aug" => 8,
        "Sep" => 9,
        "Oct" => 10,
        "Nov" => 11,
        "Dec" => 12,
        _ => return None,
    };
    let year = parse_fixed_digits(parts.next()?, 4)?;
    let hms = parts.next()?;
    let tz = parts.next()?;
    if parts.next().is_some() || !tz.eq_ignore_ascii_case("GMT") {
        return None;
    }
    let mut t_it = hms.split(':');
    let hour = parse_fixed_digits(t_it.next()?, 2)?;
    let min = parse_fixed_digits(t_it.next()?, 2)?;
    let sec = parse_fixed_digits(t_it.next()?, 2)?;
    if t_it.next().is_some()
        || !(1970..=9999).contains(&year)
        || !(0..=23).contains(&hour)
        || !(0..=59).contains(&min)
        || !(0..=59).contains(&sec)
    {
        return None;
    }
    let is_leap = (year % 4 == 0 && year % 100 != 0) || (year % 400 == 0);
    let max_day = match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if is_leap => 29,
        2 => 28,
        _ => return None,
    };
    if !(1..=max_day).contains(&day) {
        return None;
    }
    let y = year.checked_sub(if month <= 2 { 1 } else { 0 })?;
    let era = y.div_euclid(400);
    let yoe = y.rem_euclid(400);
    let doy = (153 * (month + if month > 2 { -3 } else { 9 }) + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era.checked_mul(146_097)?.checked_add(doe)?.checked_sub(719_468)?;
    let total = days
        .checked_mul(86_400)?
        .checked_add(hour * 3_600 + min * 60 + sec)?;
    u64::try_from(total).ok()
}

#[cfg_attr(not(any(test, feature = "telemetry")), allow(dead_code))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SendOutcome {
    Accepted {
        transmitted: bool,
    },
    BadRequestOrTooLarge(u16),
    Retryable {
        status: Option<u16>,
        retry_after_secs: Option<u64>,
    },
}

pub trait TelemetryTransport: Send {
    fn send_batch(&mut self, endpoint: &str, batch: &[QueuedEvent]) -> SendOutcome;
    fn reset_client(&mut self);
}

#[cfg(feature = "telemetry")]
pub struct HttpTransport {
    client: Option<reqwest::blocking::Client>,
}

#[cfg(feature = "telemetry")]
impl HttpTransport {
    pub fn new() -> Self {
        Self { client: None }
    }

    fn client(&mut self) -> Option<&reqwest::blocking::Client> {
        if self.client.is_none() {
            let built = reqwest::blocking::Client::builder()
                .redirect(reqwest::redirect::Policy::none())
                .connect_timeout(std::time::Duration::from_secs(8))
                .timeout(std::time::Duration::from_secs(12))
                .user_agent("Shookshok-Telemetry/1")
                .build()
                .ok()?;
            self.client = Some(built);
        }
        self.client.as_ref()
    }
}

#[cfg(feature = "telemetry")]
impl TelemetryTransport for HttpTransport {
    fn send_batch(&mut self, endpoint: &str, batch: &[QueuedEvent]) -> SendOutcome {
        if !endpoint.starts_with("https://") && cfg!(not(any(test, debug_assertions))) {
            return SendOutcome::Retryable {
                status: None,
                retry_after_secs: Some(3600),
            };
        }
        let body = match encode_checked_batch(batch) {
            Ok(b) => b,
            Err(status) => return SendOutcome::BadRequestOrTooLarge(status),
        };
        let Some(client) = self.client() else {
            return SendOutcome::Retryable {
                status: None,
                retry_after_secs: None,
            };
        };
        let resp = match client
            .post(endpoint)
            .header(reqwest::header::CONTENT_TYPE, "application/json")
            .body(body)
            .send()
        {
            Ok(r) => r,
            Err(_) => {
                return SendOutcome::Retryable {
                    status: None,
                    retry_after_secs: None,
                };
            }
        };
        let status = resp.status().as_u16();
        if (200..300).contains(&status) {
            SendOutcome::Accepted { transmitted: true }
        } else if status == 400 || status == 413 {
            SendOutcome::BadRequestOrTooLarge(status)
        } else {
            let now_unix = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |d| d.as_secs());
            let retry_raw = resp.headers().get(reqwest::header::RETRY_AFTER).and_then(|v| v.to_str().ok());
            let date_raw = resp.headers().get(reqwest::header::DATE).and_then(|v| v.to_str().ok());
            let retry_after_secs = parse_retry_after_header(retry_raw, date_raw, now_unix);
            SendOutcome::Retryable {
                status: Some(status),
                retry_after_secs,
            }
        }
    }

    fn reset_client(&mut self) {
        self.client = None;
    }
}

#[cfg(not(feature = "telemetry"))]
#[derive(Default)]
pub struct NoopTransport;

#[cfg(not(feature = "telemetry"))]
impl NoopTransport {
    pub fn new() -> Self {
        Self
    }
}

#[cfg(not(feature = "telemetry"))]
impl TelemetryTransport for NoopTransport {
    fn send_batch(&mut self, _endpoint: &str, _batch: &[QueuedEvent]) -> SendOutcome {
        SendOutcome::Accepted { transmitted: false }
    }

    fn reset_client(&mut self) {}
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Map;

    #[test]
    fn t_body_over_32kib_returns_413_without_network() {
        let mut props = Map::new();
        props.insert("source".into(), serde_json::Value::String("x".repeat(1500)));
        let oversized: Vec<QueuedEvent> = (0..30)
            .map(|i| QueuedEvent {
                uuid: String::new(),
                event: format!("ev_{i}"),
                distinct_id: "eph-2026-12-01-0123456789abcdef0123456789abcdef".into(),
                timestamp: "2026-12-01T00:00:00Z".into(),
                properties: props.clone(),
            })
            .collect();
        assert_eq!(encode_checked_batch(&oversized), Err(413));
    }

    #[test]
    fn t_retry_after_parses_int_clamped_and_http_date() {
        assert_eq!(parse_retry_after_header(Some("0"), None, 1000), Some(1));
        assert_eq!(parse_retry_after_header(Some("45"), None, 1000), Some(45));
        assert_eq!(parse_retry_after_header(Some("999999"), None, 1000), Some(86_400));
        assert_eq!(
            parse_retry_after_header(
                Some("Tue, 01 Dec 2026 00:05:00 GMT"),
                Some("Tue, 01 Dec 2026 00:02:00 GMT"),
                1_700_000_000,
            ),
            Some(180)
        );
        assert_eq!(
            parse_retry_after_header(
                Some("Tue, 01 Dec 2026 00:01:00 GMT"),
                Some("Tue, 01 Dec 2026 00:02:00 GMT"),
                1_700_000_000,
            ),
            Some(1)
        );
        assert_eq!(parse_retry_after_header(Some("garbage"), None, 1000), None);
        // 오버플로 연도, 부호 접두, 무효 요일, 잘못된 윤년·월일 경계 거부 검증
        assert_eq!(
            parse_retry_after_header(Some("Tue, 01 Dec 300000000000 00:05:00 GMT"), None, 1000),
            None
        );
        assert_eq!(
            parse_retry_after_header(Some("Tue, 01 Jan -9223372036854775808 00:05:00 GMT"), None, 1000),
            None
        );
        assert_eq!(parse_retry_after_header(Some("+45"), None, 1000), None);
        assert_eq!(
            parse_retry_after_header(Some("Tue, +1 Dec 2026 00:05:00 GMT"), None, 1000),
            None
        );
        assert_eq!(
            parse_retry_after_header(Some("Garbage, 01 Dec 2026 00:05:00 GMT"), None, 1000),
            None
        );
        assert_eq!(
            parse_retry_after_header(Some("Sat, 29 Feb 2025 00:05:00 GMT"), None, 1000),
            None
        );
        assert_eq!(
            parse_retry_after_header(Some("Thu, 29 Feb 1900 00:05:00 GMT"), None, 1000),
            None
        );
        assert_eq!(
            parse_retry_after_header(Some("Thu, 31 Apr 2026 00:05:00 GMT"), None, 1000),
            None
        );
        assert_eq!(
            parse_retry_after_header(
                Some("Thu, 29 Feb 2024 00:05:00 GMT"),
                Some("Thu, 29 Feb 2024 00:02:00 GMT"),
                1_700_000_000,
            ),
            Some(180)
        );
        assert_eq!(
            parse_retry_after_header(
                Some("Tue, 29 Feb 2000 00:05:00 GMT"),
                Some("Tue, 29 Feb 2000 00:02:00 GMT"),
                1_700_000_000,
            ),
            Some(180)
        );
    }
}
