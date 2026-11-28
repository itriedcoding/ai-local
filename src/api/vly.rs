//! Vly AI Gateway client (OpenAI-compatible chat completions).
//!
//! Base URL: `https://integrations.vly.ai/v1/llm`
//! Auth: `Authorization: Bearer <vly deployment token>`

use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use futures_util::StreamExt;
use serde_json::{json, Value};

use super::error::ApiError;
use super::models::parse_models;
use super::sse::{SseDecoder, SsePayload};
use crate::model::ModelInfo;

/// The documented Vly gateway base for text generation.
pub const DEFAULT_BASE_URL: &str = "https://integrations.vly.ai/v1/llm";
/// Sent as `X-Vly-Version` alongside the bearer token.
pub const VLY_API_VERSION: &str = "0.1.0";

/// Base URL, overridable for local testing with `VLY_GATEWAY_URL`.
pub fn base_url() -> String {
    std::env::var("VLY_GATEWAY_URL")
        .ok()
        .map(|u| u.trim().trim_end_matches('/').to_string())
        .filter(|u| u.starts_with("http://") || u.starts_with("https://"))
        .unwrap_or_else(|| DEFAULT_BASE_URL.to_string())
}

#[derive(Clone, Debug)]
pub struct ChatTurn {
    pub role: &'static str,
    pub content: String,
}

#[derive(Clone, Debug)]
pub struct ChatRequest {
    pub model: String,
    pub messages: Vec<ChatTurn>,
    pub temperature: Option<f32>,
    pub max_tokens: Option<u32>,
    pub stream: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Usage {
    pub prompt_tokens: u32,
    pub completion_tokens: u32,
}

#[derive(Clone, Debug, PartialEq)]
pub enum StreamEvent {
    Delta(String),
    Usage(Usage),
}

pub struct VlyClient {
    http: reqwest::Client,
    key: String,
    base: String,
}

impl VlyClient {
    pub fn new(key: impl Into<String>) -> Result<Self, ApiError> {
        Self::with_base(key, base_url())
    }

    pub fn with_base(key: impl Into<String>, base: impl Into<String>) -> Result<Self, ApiError> {
        let key = key.into().trim().to_string();
        if key.is_empty() {
            return Err(ApiError::MissingKey);
        }
        let http = reqwest::Client::builder()
            .user_agent(concat!("VlyChat/", env!("CARGO_PKG_VERSION")))
            .connect_timeout(Duration::from_secs(15))
            .pool_idle_timeout(Duration::from_secs(90))
            // Generous overall budget: long answers on slow reasoning models.
            .timeout(Duration::from_secs(900))
            .build()
            .map_err(ApiError::from)?;
        Ok(Self {
            http,
            key,
            base: base.into().trim_end_matches('/').to_string(),
        })
    }

    fn endpoint(&self, path: &str) -> String {
        format!("{}{}", self.base, path)
    }

    fn auth(&self, builder: reqwest::RequestBuilder) -> reqwest::RequestBuilder {
        builder
            .header("Authorization", format!("Bearer {}", self.key))
            .header("X-Vly-Version", VLY_API_VERSION)
    }

    /// List every text-generation model this key can use.
    pub async fn list_models(&self) -> Result<Vec<ModelInfo>, ApiError> {
        let response = self
            .auth(self.http.get(self.endpoint("/models")))
            .header("Accept", "application/json")
            .send()
            .await
            .map_err(ApiError::from)?;
        let response = ensure_success(response).await?;
        let body: Value = response.json().await.map_err(|e| {
            ApiError::Protocol(format!("Model list was not valid JSON: {e}"))
        })?;
        parse_models(&body)
    }

    /// Run a chat completion, invoking `on_event` as text arrives.
    pub async fn chat<F>(
        &self,
        request: &ChatRequest,
        cancelled: &AtomicBool,
        mut on_event: F,
    ) -> Result<Usage, ApiError>
    where
        F: FnMut(StreamEvent),
    {
        let body = build_body(request);
        let mut builder = self
            .auth(self.http.post(self.endpoint("/chat/completions")))
            .header("Content-Type", "application/json");
        builder = if request.stream {
            builder.header("Accept", "text/event-stream")
        } else {
            builder.header("Accept", "application/json")
        };

        let response = builder
            .json(&body)
            .send()
            .await
            .map_err(ApiError::from)?;
        let response = ensure_success(response).await?;

        if request.stream {
            self.consume_stream(response, cancelled, &mut on_event).await
        } else {
            let value: Value = response.json().await.map_err(|e| {
                ApiError::Protocol(format!("Response was not valid JSON: {e}"))
            })?;
            check_stream_error(&value)?;
            let usage = usage_from(&value).unwrap_or_default();
            let text = completion_text(&value);
            if text.is_empty() {
                return Err(ApiError::Protocol(
                    "The gateway returned an empty message.".into(),
                ));
            }
            on_event(StreamEvent::Delta(text));
            Ok(usage)
        }
    }

    async fn consume_stream<F>(
        &self,
        response: reqwest::Response,
        cancelled: &AtomicBool,
        on_event: &mut F,
    ) -> Result<Usage, ApiError>
    where
        F: FnMut(StreamEvent),
    {
        let mut decoder = SseDecoder::new();
        let mut usage = Usage::default();
        let mut received_text = false;
        let mut stream = response.bytes_stream();

        loop {
            if cancelled.load(Ordering::Relaxed) {
                return Err(ApiError::Cancelled);
            }
            // Short poll so cancellation is honoured even on a silent stream.
            let next = tokio::time::timeout(Duration::from_millis(250), stream.next()).await;
            let chunk = match next {
                Err(_) => continue,
                Ok(None) => break,
                Ok(Some(Err(err))) => {
                    return Err(if cancelled.load(Ordering::Relaxed) {
                        ApiError::Cancelled
                    } else {
                        ApiError::from(err)
                    })
                }
                Ok(Some(Ok(bytes))) => bytes,
            };

            for payload in decoder.feed(&chunk) {
                match payload {
                    SsePayload::Done => {
                        return Ok(usage);
                    }
                    SsePayload::Data(text) => {
                        if handle_stream_payload(&text, &mut usage, &mut received_text, on_event)? {
                            return Ok(usage);
                        }
                    }
                }
            }
        }

        for payload in decoder.finish() {
            if let SsePayload::Data(text) = payload {
                handle_stream_payload(&text, &mut usage, &mut received_text, on_event)?;
            }
        }

        if cancelled.load(Ordering::Relaxed) {
            return Err(ApiError::Cancelled);
        }
        if !received_text {
            return Err(ApiError::Protocol(
                "The stream ended before any text arrived.".into(),
            ));
        }
        Ok(usage)
    }
}

/// Returns `Ok(true)` when the stream signalled completion.
fn handle_stream_payload<F>(
    payload: &str,
    usage: &mut Usage,
    received_text: &mut bool,
    on_event: &mut F,
) -> Result<bool, ApiError>
where
    F: FnMut(StreamEvent),
{
    let value: Value = match serde_json::from_str(payload) {
        Ok(v) => v,
        // A keep-alive that is not JSON: ignore rather than fail the whole answer.
        Err(_) => return Ok(false),
    };
    check_stream_error(&value)?;

    if let Some(u) = usage_from(&value) {
        *usage = u;
    }

    let mut finished = false;
    if let Some(choices) = value.get("choices").and_then(Value::as_array) {
        for choice in choices {
            if let Some(delta) = choice.get("delta") {
                let text = content_text(delta.get("content"))
                    + &content_text(delta.get("reasoning"));
                if !text.is_empty() {
                    *received_text = true;
                    on_event(StreamEvent::Delta(text));
                }
            } else if let Some(message) = choice.get("message") {
                let text = content_text(message.get("content"));
                if !text.is_empty() {
                    *received_text = true;
                    on_event(StreamEvent::Delta(text));
                }
            }
            if choice
                .get("finish_reason")
                .map(|f| !f.is_null())
                .unwrap_or(false)
            {
                finished = true;
            }
        }
    }
    if value.get("usage").is_some() {
        on_event(StreamEvent::Usage(*usage));
    }
    Ok(finished)
}

fn check_stream_error(value: &Value) -> Result<(), ApiError> {
    let Some(err) = value.get("error") else {
        return Ok(());
    };
    if err.is_null() {
        return Ok(());
    }
    let message = err
        .get("message")
        .and_then(Value::as_str)
        .or_else(|| err.as_str())
        .unwrap_or("the gateway reported an error");
    let code = err
        .get("code")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_lowercase();
    Err(if code.contains("rate") {
        ApiError::RateLimited {
            retry_after_s: None,
            message: message.to_string(),
        }
    } else if code.contains("auth") || message.to_lowercase().contains("invalid token") {
        ApiError::InvalidKey(message.to_string())
    } else {
        ApiError::Protocol(message.to_string())
    })
}

fn content_text(content: Option<&Value>) -> String {
    match content {
        None | Some(Value::Null) => String::new(),
        Some(Value::String(s)) => s.clone(),
        Some(Value::Array(parts)) => parts
            .iter()
            .filter_map(|p| {
                p.get("text")
                    .and_then(Value::as_str)
                    .or_else(|| p.get("content").and_then(Value::as_str))
            })
            .collect::<Vec<_>>()
            .join(""),
        _ => String::new(),
    }
}

fn completion_text(value: &Value) -> String {
    value
        .get("choices")
        .and_then(Value::as_array)
        .and_then(|c| c.first())
        .map(|choice| {
            choice
                .get("message")
                .map(|m| content_text(m.get("content")))
                .unwrap_or_default()
        })
        .unwrap_or_default()
}

fn usage_from(value: &Value) -> Option<Usage> {
    let usage = value.get("usage")?;
    if usage.is_null() {
        return None;
    }
    let pick = |keys: &[&str]| -> u32 {
        keys.iter()
            .filter_map(|k| usage.get(*k))
            .find_map(|v| v.as_u64())
            .unwrap_or(0) as u32
    };
    Some(Usage {
        prompt_tokens: pick(&["prompt_tokens", "input_tokens"]),
        completion_tokens: pick(&["completion_tokens", "output_tokens"]),
    })
}

async fn ensure_success(response: reqwest::Response) -> Result<reqwest::Response, ApiError> {
    if response.status().is_success() {
        return Ok(response);
    }
    let status = response.status().as_u16();
    let retry_after = response
        .headers()
        .get("retry-after")
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.trim().parse::<u64>().ok());
    let body = response.text().await.unwrap_or_default();
    Err(ApiError::from_status(status, &body, retry_after))
}

fn build_body(request: &ChatRequest) -> Value {
    let messages: Vec<Value> = request
        .messages
        .iter()
        .map(|turn| json!({ "role": turn.role, "content": turn.content }))
        .collect();
    let mut body = json!({
        "model": request.model,
        "messages": messages,
        "stream": request.stream,
    });
    if let Some(temperature) = request.temperature {
        // Two decimals is plenty and avoids float noise in requests.
        let rounded = ((temperature.clamp(0.0, 2.0) as f64) * 100.0).round() / 100.0;
        body["temperature"] = json!(rounded);
    }
    if let Some(max_tokens) = request.max_tokens {
        if max_tokens > 0 {
            body["max_tokens"] = json!(max_tokens);
        }
    }
    body
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::sync::Arc;

    #[test]
    fn request_body_only_sends_supported_parameters() {
        let req = ChatRequest {
            model: "gpt-5".into(),
            messages: vec![ChatTurn {
                role: "user",
                content: "hi".into(),
            }],
            temperature: None,
            max_tokens: None,
            stream: true,
        };
        let body = build_body(&req);
        assert_eq!(body["model"], "gpt-5");
        assert_eq!(body["stream"], true);
        assert!(body.get("temperature").is_none());
        assert!(body.get("max_tokens").is_none());

        let with = ChatRequest {
            temperature: Some(0.666),
            max_tokens: Some(512),
            ..req
        };
        let body = build_body(&with);
        assert_eq!(body["temperature"], 0.67);
        assert_eq!(body["max_tokens"], 512);
    }

    #[test]
    fn base_url_env_override_is_validated() {
        assert!(base_url().starts_with("http"));
    }

    /// Serves one canned SSE response on a local socket, then closes.
    fn serve_once(body: &'static str) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        std::thread::spawn(move || {
            if let Ok((mut socket, _)) = listener.accept() {
                let mut buf = [0u8; 4096];
                let _ = socket.read(&mut buf);
                let response = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nCache-Control: no-cache\r\nConnection: close\r\n\r\n{body}"
                );
                let _ = socket.write_all(response.as_bytes());
                let _ = socket.flush();
            }
        });
        format!("http://{addr}")
    }

    #[tokio::test]
    async fn streams_deltas_from_an_openai_compatible_response() {
        let base = serve_once(concat!(
            "data: {\"choices\":[{\"delta\":{\"role\":\"assistant\",\"content\":\"Hel\"}}]}\n\n",
            "data: {\"choices\":[{\"delta\":{\"content\":\"lo\"}}]}\n\n",
            "data: {\"choices\":[{\"delta\":{},\"finish_reason\":\"stop\"}],\"usage\":{\"prompt_tokens\":3,\"completion_tokens\":2}}\n\n",
            "data: [DONE]\n\n"
        ));
        let client = VlyClient::with_base("test-key", base).unwrap();
        let req = ChatRequest {
            model: "gpt-5".into(),
            messages: vec![ChatTurn {
                role: "user",
                content: "hi".into(),
            }],
            temperature: Some(0.2),
            max_tokens: None,
            stream: true,
        };
        let cancel = AtomicBool::new(false);
        let mut text = String::new();
        let mut usage = Usage::default();
        let result = client
            .chat(&req, &cancel, |event| match event {
                StreamEvent::Delta(d) => text.push_str(&d),
                StreamEvent::Usage(u) => usage = u,
            })
            .await;
        assert!(result.is_ok(), "stream failed: {result:?}");
        assert_eq!(text, "Hello");
        assert_eq!(usage.prompt_tokens, 3);
        assert_eq!(usage.completion_tokens, 2);
    }

    #[tokio::test]
    async fn cancellation_aborts_mid_stream() {
        // A server that sends one delta then stalls forever.
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        std::thread::spawn(move || {
            if let Ok((mut socket, _)) = listener.accept() {
                let mut buf = [0u8; 4096];
                let _ = socket.read(&mut buf);
                let _ = socket.write_all(
                    b"HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\n\r\ndata: {\"choices\":[{\"delta\":{\"content\":\"A\"}}]}\n\n",
                );
                let _ = socket.flush();
                std::thread::sleep(Duration::from_secs(3));
            }
        });
        let client = VlyClient::with_base("k", format!("http://{addr}")).unwrap();
        let req = ChatRequest {
            model: "m".into(),
            messages: vec![ChatTurn {
                role: "user",
                content: "x".into(),
            }],
            temperature: None,
            max_tokens: None,
            stream: true,
        };
        let cancel = Arc::new(AtomicBool::new(false));
        let flag = cancel.clone();
        tokio::spawn(async move {
            tokio::time::sleep(Duration::from_millis(400)).await;
            flag.store(true, Ordering::Relaxed);
        });
        let result = client.chat(&req, &cancel, |_| {}).await;
        assert!(matches!(result, Err(ApiError::Cancelled)), "got {result:?}");
    }

    /// Real network check: the public gateway must reject a bogus key with 401.
    #[tokio::test]
    #[ignore = "requires network access to integrations.vly.ai"]
    async fn live_gateway_rejects_invalid_key() {
        let client = VlyClient::new("definitely-not-a-valid-token").unwrap();
        let result = client.list_models().await;
        assert!(matches!(result, Err(ApiError::InvalidKey(_))), "got {result:?}");
    }
}
