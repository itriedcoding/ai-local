//! Error taxonomy for gateway calls, with messages written for humans.

use std::fmt;

#[derive(Debug, Clone, PartialEq)]
pub enum ApiError {
    /// No API key is stored yet.
    MissingKey,
    /// 401 – the key was rejected.
    InvalidKey(String),
    /// 402/403 – the key is valid but not allowed to use this model or has no credit.
    Forbidden(String),
    /// 404 – the model does not exist or is no longer available.
    ModelUnavailable(String),
    /// 429 – rate limited, with an optional server-provided delay.
    RateLimited { retry_after_s: Option<u64>, message: String },
    /// Transport-level failure (DNS, TLS, reset, offline).
    Network(String),
    /// The request or stream timed out.
    Timeout,
    /// 5xx from the gateway.
    Server(u16, String),
    /// The response could not be understood.
    Protocol(String),
    /// The user stopped the generation.
    Cancelled,
}

impl ApiError {
    pub fn from_status(status: u16, body: &str, retry_after_s: Option<u64>) -> Self {
        let detail = extract_message(body);
        match status {
            401 => ApiError::InvalidKey(detail),
            402 => ApiError::Forbidden(if detail.is_empty() {
                "Insufficient credit on this Vly deployment.".to_string()
            } else {
                detail
            }),
            403 => ApiError::Forbidden(detail),
            404 => ApiError::ModelUnavailable(detail),
            429 => ApiError::RateLimited {
                retry_after_s,
                message: detail,
            },
            408 | 504 => ApiError::Timeout,
            s if (500..600).contains(&s) => ApiError::Server(s, detail),
            s => ApiError::Protocol(format!("HTTP {s}: {detail}")),
        }
    }

    /// Short headline shown in the chat.
    pub fn title(&self) -> String {
        match self {
            ApiError::MissingKey => "No API key".into(),
            ApiError::InvalidKey(_) => "API key rejected".into(),
            ApiError::Forbidden(_) => "Access denied".into(),
            ApiError::ModelUnavailable(_) => "Model unavailable".into(),
            ApiError::RateLimited { .. } => "Rate limited".into(),
            ApiError::Network(_) => "Connection failed".into(),
            ApiError::Timeout => "Request timed out".into(),
            ApiError::Server(status, _) => format!("Gateway error {status}"),
            ApiError::Protocol(_) => "Unexpected response".into(),
            ApiError::Cancelled => "Stopped".into(),
        }
    }

    /// Actionable explanation plus any server detail.
    pub fn detail(&self) -> String {
        match self {
            ApiError::MissingKey => {
                "Add your Vly API key in Settings to start chatting.".into()
            }
            ApiError::InvalidKey(d) => join_detail(
                "The Vly gateway rejected this API key. Check that it is a deployment token from vly.ai and paste it again.",
                d,
            ),
            ApiError::Forbidden(d) => join_detail(
                "This key is not allowed to use the selected model, or the deployment is out of credit.",
                d,
            ),
            ApiError::ModelUnavailable(d) => join_detail(
                "The selected model is no longer available. Refresh the model list and pick another one.",
                d,
            ),
            ApiError::RateLimited {
                retry_after_s,
                message,
            } => {
                let mut s = "The gateway is rate limiting requests.".to_string();
                if let Some(secs) = retry_after_s {
                    s.push_str(&format!(" Retry in {secs}s."));
                }
                join_detail(&s, message)
            }
            ApiError::Network(d) => join_detail(
                "Could not reach the Vly gateway. Check your internet connection, then try again.",
                d,
            ),
            ApiError::Timeout => {
                "The gateway did not answer in time. Try again, or pick a faster model.".into()
            }
            ApiError::Server(status, d) => join_detail(
                &format!("The Vly gateway returned HTTP {status}."),
                d,
            ),
            ApiError::Protocol(d) => join_detail("Could not parse the gateway response.", d),
            ApiError::Cancelled => "Generation stopped.".into(),
        }
    }
}

fn join_detail(head: &str, detail: &str) -> String {
    if detail.trim().is_empty() {
        head.to_string()
    } else {
        format!("{head}\n\nServer said: {}", truncate(detail.trim(), 400))
    }
}

fn truncate(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        s.to_string()
    } else {
        let cut: String = s.chars().take(max).collect();
        format!("{cut}…")
    }
}

/// Pull `error.message` (or a plain string body) out of a gateway error payload.
pub fn extract_message(body: &str) -> String {
    let trimmed = body.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    if let Ok(value) = serde_json::from_str::<serde_json::Value>(trimmed) {
        if let Some(msg) = value
            .get("error")
            .and_then(|e| e.get("message"))
            .and_then(|m| m.as_str())
        {
            return msg.to_string();
        }
        if let Some(msg) = value.get("error").and_then(|e| e.as_str()) {
            return msg.to_string();
        }
        if let Some(msg) = value.get("message").and_then(|m| m.as_str()) {
            return msg.to_string();
        }
    }
    truncate(trimmed, 300)
}

impl From<reqwest::Error> for ApiError {
    fn from(err: reqwest::Error) -> Self {
        if err.is_timeout() {
            ApiError::Timeout
        } else if err.is_connect() {
            ApiError::Network("Could not open a connection to integrations.vly.ai.".into())
        } else if err.is_decode() {
            ApiError::Protocol(err.to_string())
        } else if err.is_request() {
            ApiError::Network(err.to_string())
        } else {
            ApiError::Network(err.to_string())
        }
    }
}

impl fmt::Display for ApiError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.title(), self.detail())
    }
}

impl std::error::Error for ApiError {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn statuses_map_to_expected_variants() {
        assert!(matches!(
            ApiError::from_status(401, r#"{"error":{"message":"Invalid token"}}"#, None),
            ApiError::InvalidKey(m) if m == "Invalid token"
        ));
        assert!(matches!(
            ApiError::from_status(404, r#"{"error":{"message":"No such model"}}"#, None),
            ApiError::ModelUnavailable(_)
        ));
        assert!(matches!(
            ApiError::from_status(429, "{}", Some(12)),
            ApiError::RateLimited { retry_after_s: Some(12), .. }
        ));
        assert!(matches!(ApiError::from_status(503, "{}", None), ApiError::Server(503, _)));
        assert!(matches!(ApiError::from_status(402, "{}", None), ApiError::Forbidden(_)));
    }

    #[test]
    fn messages_extract_from_plain_text_and_objects() {
        assert_eq!(extract_message("boom"), "boom");
        assert_eq!(extract_message(r#"{"message":"nope"}"#), "nope");
        assert_eq!(extract_message(r#"{"error":"bad"}"#), "bad");
        assert_eq!(extract_message(""), "");
    }
}
