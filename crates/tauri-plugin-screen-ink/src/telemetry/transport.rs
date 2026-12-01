use super::store::QueuedEvent;

#[cfg_attr(not(any(test, feature = "telemetry")), allow(dead_code))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SendOutcome {
    Accepted,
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
        let Ok(body) = serde_json::to_vec(&serde_json::json!({ "batch": batch })) else {
            return SendOutcome::BadRequestOrTooLarge(400);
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
            SendOutcome::Accepted
        } else if status == 400 || status == 413 {
            SendOutcome::BadRequestOrTooLarge(status)
        } else {
            let retry_after_secs = resp
                .headers()
                .get(reqwest::header::RETRY_AFTER)
                .and_then(|v| v.to_str().ok())
                .and_then(|s| s.trim().parse::<u64>().ok())
                .map(|s| s.clamp(1, 86_400));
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
        SendOutcome::Accepted
    }

    fn reset_client(&mut self) {}
}
